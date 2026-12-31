//! Which street runs beside a block, and whether houses stand around it.

use crate::osm_parser::{ProcessedElement, ProcessedMemberRole::Outer};
use fnv::{FnvHashMap, FnvHashSet, FnvHasher};
use std::hash::{Hash, Hasher};

const CELL: i32 = 16;
/// Furthest a street tree stands from the middle of its street, in metres.
const REACH_M: f64 = 16.0;

struct Segment {
    a: (f64, f64),
    b: (f64, f64),
    street: u64,
}

impl Segment {
    fn distance2(&self, x: f64, z: f64) -> f64 {
        let (dx, dz) = (self.b.0 - self.a.0, self.b.1 - self.a.1);
        let len2 = dx * dx + dz * dz;
        let t = if len2 > 0.0 {
            (((x - self.a.0) * dx + (z - self.a.1) * dz) / len2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (x - self.a.0 - t * dx).powi(2) + (z - self.a.1 - t * dz).powi(2)
    }
}

pub struct Streets {
    reach: f64,
    segments: Vec<Segment>,
    /// Segments within reach of each lattice cell.
    by_cell: FnvHashMap<(i32, i32), Vec<u32>>,
    /// Lattice cells with a building in them.
    built: FnvHashSet<(i32, i32)>,
    /// Houses with gardens, and blocks of flats, by the lattice cell of their middle.
    houses: FnvHashMap<(i32, i32), (u8, u8)>,
    graveyards: Vec<Vec<[(i32, i32); 2]>>,
}

/// Longest side of a house nobody tagged, in metres.
const HOUSE_M: f64 = 26.0;
/// A block of flats has at least so many floors.
const FLATS_LEVELS: f64 = 4.0;
/// Houses within some 40 blocks that make a place one of gardens.
const FEW_HOUSES: u32 = 3;

/// Whether a building is a house with a garden (true), a block of flats (false) or neither.
fn is_house(e: &ProcessedElement, side: f64) -> Option<bool> {
    let tags = e.tags();
    let number = |k: &str| {
        let v = tags.get(k)?.trim_end_matches('m').trim();
        v.parse::<f64>().ok()
    };
    let levels = number("building:levels").or_else(|| number("height").map(|h| h / 3.2));
    if levels.is_some_and(|l| l >= FLATS_LEVELS) {
        return Some(false);
    }
    match tags.get("building").map(String::as_str) {
        Some("apartments" | "dormitory") => Some(false),
        Some(
            "house" | "detached" | "semidetached_house" | "bungalow" | "farm" | "farmhouse"
            | "cabin" | "hut",
        ) => Some(true),
        Some("yes" | "residential" | "terrace") if side <= HOUSE_M => Some(true),
        _ => None,
    }
}

impl Streets {
    pub fn build(elements: &[ProcessedElement], scale: f64) -> Streets {
        let reach = REACH_M * scale;
        let mut s = Streets {
            reach,
            segments: Vec::new(),
            by_cell: FnvHashMap::default(),
            built: FnvHashSet::default(),
            houses: FnvHashMap::default(),
            graveyards: Vec::new(),
        };
        for e in elements {
            let tags = e.tags();
            if crate::element_processing::cemetery::is_cemetery(tags) {
                let edges = |w: &crate::osm_parser::ProcessedWay| -> Vec<_> {
                    let ends = |p: &[crate::osm_parser::ProcessedNode]| {
                        [(p[0].x, p[0].z), (p[1].x, p[1].z)]
                    };
                    w.nodes.windows(2).map(ends).collect()
                };
                match e {
                    ProcessedElement::Way(way) => s.graveyards.push(edges(way)),
                    // One outline may come in several ways.
                    ProcessedElement::Relation(rel) => {
                        let outer = rel.members.iter().filter(|m| m.role == Outer);
                        s.graveyards
                            .push(outer.flat_map(|m| edges(&m.way)).collect());
                    }
                    ProcessedElement::Node(_) => {}
                }
            }
            if tags.contains_key("building") {
                for n in e.nodes() {
                    s.built.insert((n.x.div_euclid(CELL), n.z.div_euclid(CELL)));
                }
                let span = |v: fn(&crate::osm_parser::ProcessedNode) -> i32| {
                    Some((e.nodes().map(v).min()?, e.nodes().map(v).max()?))
                };
                if let (Some(x), Some(z)) = (span(|n| n.x), span(|n| n.z)) {
                    let side = f64::from((x.1 - x.0).max(z.1 - z.0)) / scale;
                    if let Some(house) = is_house(e, side) {
                        let at = |v: (i32, i32)| ((v.0 + v.1) / 2).div_euclid(CELL);
                        let n = s.houses.entry((at(x), at(z))).or_default();
                        let n = if house { &mut n.0 } else { &mut n.1 };
                        *n = n.saturating_add(1);
                    }
                }
            }
            let (ProcessedElement::Way(way), Some(kind)) = (e, tags.get("highway")) else {
                continue;
            };
            let kind = kind.trim_end_matches("_link");
            if !matches!(
                kind,
                "trunk"
                    | "primary"
                    | "secondary"
                    | "tertiary"
                    | "unclassified"
                    | "residential"
                    | "living_street"
                    | "pedestrian"
            ) || tags.contains_key("tunnel")
            {
                continue;
            }
            // Parts of one street share its name, so its trees keep one kind to the end.
            let street = tags.get("name").map_or(way.id, |name| {
                let mut h = FnvHasher::default();
                name.hash(&mut h);
                h.finish()
            });
            for w in way.nodes.windows(2) {
                let id = s.segments.len() as u32;
                let seg = Segment {
                    a: (f64::from(w[0].x), f64::from(w[0].z)),
                    b: (f64::from(w[1].x), f64::from(w[1].z)),
                    street,
                };
                let cell = |v: f64| (v as i32).div_euclid(CELL);
                let half = f64::from(CELL) / 2.0;
                for cx in cell(seg.a.0.min(seg.b.0) - reach)..=cell(seg.a.0.max(seg.b.0) + reach) {
                    for cz in
                        cell(seg.a.1.min(seg.b.1) - reach)..=cell(seg.a.1.max(seg.b.1) + reach)
                    {
                        let mid = |c: i32| f64::from(c * CELL) + half;
                        let near = reach + half * 1.5;
                        if seg.distance2(mid(cx), mid(cz)) <= near * near {
                            s.by_cell.entry((cx, cz)).or_default().push(id);
                        }
                    }
                }
                s.segments.push(seg);
            }
        }
        s
    }

    /// The nearest street within reach of a street tree, as a number of its own.
    pub fn beside(&self, x: i32, z: i32) -> Option<u64> {
        self.nearest(x, z).map(|s| s.street)
    }

    fn nearest(&self, x: i32, z: i32) -> Option<&Segment> {
        let (fx, fz) = (f64::from(x), f64::from(z));
        self.by_cell
            .get(&(x.div_euclid(CELL), z.div_euclid(CELL)))?
            .iter()
            .map(|&i| &self.segments[i as usize])
            .map(|s| (s.distance2(fx, fz), s))
            .filter(|s| s.0 <= self.reach * self.reach)
            .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.street.cmp(&b.1.street)))
            .map(|s| s.1)
    }

    /// Blocks along the street from (x, z) to the next tree of its row, which has one every
    /// `every` blocks, on both sides alike; `None` away from streets. Follows from the place,
    /// not from where the street was cut, so every job puts them alike.
    pub fn off_step(&self, x: i32, z: i32, every: f64) -> Option<i32> {
        let s = self.nearest(x, z)?;
        let (dx, dz) = ((s.b.0 - s.a.0).abs(), (s.b.1 - s.a.1).abs());
        let (along, share) = if dx >= dz {
            (x, dx / dx.hypot(dz).max(1.0))
        } else {
            (z, dz / dx.hypot(dz).max(1.0))
        };
        let every = ((every * share).round() as i32).max(1);
        let past = (along + (s.street % 64) as i32).rem_euclid(every);
        Some(if past > every / 2 { past - every } else { past })
    }

    /// Whether (x, z) lies among houses with gardens, no block of flats between them.
    pub fn among_houses(&self, x: i32, z: i32) -> bool {
        let (cx, cz) = (x.div_euclid(CELL), z.div_euclid(CELL));
        let (mut houses, mut flats) = (0, 0);
        for c in (-2..=2).flat_map(|dx| (-2..=2).map(move |dz| (cx + dx, cz + dz))) {
            if let Some(&(h, f)) = self.houses.get(&c) {
                houses += u32::from(h);
                flats += u32::from(f);
            }
        }
        houses >= FEW_HOUSES && flats == 0
    }

    /// Whether (x, z) lies in a cemetery or a churchyard with graves.
    pub fn in_graveyard(&self, x: i32, z: i32) -> bool {
        let crosses = |&&[a, b]: &&[(i32, i32); 2]| {
            let side = i64::from(b.0 - a.0) * i64::from(z - a.1)
                - i64::from(x - a.0) * i64::from(b.1 - a.1);
            (a.1 > z) != (b.1 > z) && (side > 0) == (b.1 > a.1)
        };
        let holds = |r: &Vec<_>| r.iter().filter(crosses).count() % 2 == 1;
        self.graveyards.iter().any(holds)
    }

    /// Whether buildings stand within some 30 blocks.
    pub fn in_town(&self, x: i32, z: i32) -> bool {
        let (cx, cz) = (x.div_euclid(CELL), z.div_euclid(CELL));
        (-2..=2).any(|dx| (-2..=2).any(|dz| self.built.contains(&(cx + dx, cz + dz))))
    }

    /// Puts a building at (x, z).
    #[cfg(test)]
    pub fn settle(&mut self, x: i32, z: i32) {
        self.built.insert((x.div_euclid(CELL), z.div_euclid(CELL)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::osm_parser::{ProcessedNode, ProcessedWay};

    fn way(id: u64, tags: &[(&str, &str)], nodes: &[(i32, i32)]) -> ProcessedElement {
        ProcessedElement::Way(ProcessedWay {
            id,
            tags: tags.iter().map(|t| (t.0.into(), t.1.into())).collect(),
            nodes: nodes
                .iter()
                .map(|&(x, z)| ProcessedNode {
                    id: 0,
                    tags: Default::default(),
                    x,
                    z,
                })
                .collect(),
        })
    }

    // A street cut off somewhere else by the next job keeps its trees where they were.
    #[test]
    fn a_row_keeps_its_step_wherever_the_street_is_cut() {
        let street = |from: i32| {
            let ends = [(from, 0), (200, 0)];
            Streets::build(&[way(1, &[("highway", "residential")], &ends)], 1.0)
        };
        let row = |s: &Streets, z| {
            (60..180)
                .filter(|&x| s.off_step(x, z, 8.0) == Some(0))
                .collect::<Vec<_>>()
        };
        let whole = row(&street(0), 6);
        assert_eq!(whole.len(), 15);
        assert!(whole.windows(2).all(|w| w[1] - w[0] == 8));
        assert_eq!(whole, row(&street(37), 6));
        assert_eq!(whole, row(&street(0), -6));
        assert!(street(0).off_step(whole[0], 60, 8.0) != Some(0));
    }

    #[test]
    fn a_graveyard_holds_its_inside() {
        let ring = [(0, 0), (40, 0), (40, 30), (20, 10), (0, 30), (0, 0)];
        let s = Streets::build(&[way(1, &[("landuse", "cemetery")], &ring)], 1.0);
        let held = [(5, 5), (35, 20), (5, 20), (20, 20), (50, 5), (-3, 5)];
        let held = held.map(|(x, z)| s.in_graveyard(x, z));
        assert_eq!(held, [true, true, true, false, false, false]);
    }

    #[test]
    fn gardens_lie_among_houses_and_not_among_flats() {
        let square = |id, x: i32, tags: &[(&str, &str)]| {
            way(id, tags, &[(x, 0), (x + 10, 0), (x + 10, 10), (x, 10)])
        };
        let house = |id, x| square(id, x, &[("building", "yes")]);
        let village = [house(1, 0), house(2, 20), house(3, 40)];
        assert!(Streets::build(&village, 1.0).among_houses(24, 20));
        assert!(!Streets::build(&village, 1.0).among_houses(24, 200));
        assert!(!Streets::build(&village[..2], 1.0).among_houses(24, 20));
        let slab = square(4, 30, &[("building", "yes"), ("building:levels", "5")]);
        let estate = [house(1, 0), house(2, 20), house(3, 40), slab];
        assert!(!Streets::build(&estate, 1.0).among_houses(24, 20));
    }
}
