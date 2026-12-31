//! Lanes the map leaves out: from a house far from any way over the open land to the nearest one.
//!
//! Every house looks for its way by the same costs over the same ground, whatever the others do:
//! lanes through one gap go on as one, or touching side by side. A lane, and all that bends it, lies within
//! 2 × `FAR` blocks of its house: pieces of a job built apart draw the same one.

use super::plots::{Way, Ways};
use super::*;
use crate::ground_generation::ground_noise;
use crate::land_cover::coord_hash;
use crate::osm_parser::ProcessedWay;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// A house this near to a way, in blocks, gets its path from its own yard.
const NEAR: f64 = 20.0;
/// The most a lane may cost, in blocks of level open ground.
const FAR: i32 = 110;
/// The cost of a block of level ground.
const STEP: i32 = 10;
/// Blocks of open ground between the end of a lane and the walls: the yard with its gate.
const YARD: i32 = 5;
/// Cells of a lane from one bend to the next.
const BEND: usize = 5;

/// What the map holds, cell by cell.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Land {
    Open,
    Field,
    /// Walls, water, sports grounds, graves, and the block beside them.
    Shut,
    Fence,
    Road,
}

/// Neighbours, the far side of `k` at `7 - k`.
const ROUND: [(i32, i32); 8] = [
    (-1, -1),
    (0, -1),
    (1, -1),
    (-1, 0),
    (1, 0),
    (-1, 1),
    (0, 1),
    (1, 1),
];

struct Map {
    x0: i32,
    z0: i32,
    w: i32,
    h: i32,
    land: Vec<Land>,
}

impl Map {
    fn at(&self, x: i32, z: i32) -> Option<usize> {
        let (a, b) = (x - self.x0, z - self.z0);
        ((0..self.w).contains(&a) && (0..self.h).contains(&b)).then(|| (b * self.w + a) as usize)
    }

    fn cell(&self, i: usize) -> (i32, i32) {
        (self.x0 + i as i32 % self.w, self.z0 + i as i32 / self.w)
    }

    fn set(&mut self, x: i32, z: i32, r: i32, land: Land) {
        for dz in -r..=r {
            for dx in -r..=r {
                if let Some(i) = self.at(x + dx, z + dz) {
                    self.land[i] = land;
                }
            }
        }
    }

    fn line(&mut self, nodes: &[ProcessedNode], r: i32, land: Land) {
        for w in nodes.windows(2) {
            for (x, _, z) in bresenham_line(w[0].x, 0, w[0].z, w[1].x, 0, w[1].z) {
                self.set(x, z, r, land);
            }
        }
    }

    fn collect(elements: &[ProcessedElement], bbox: &XZBBox, scale: f64) -> Self {
        let (w, h) = (
            bbox.max_x() - bbox.min_x() + 1,
            bbox.max_z() - bbox.min_z() + 1,
        );
        let mut map = Self {
            x0: bbox.min_x(),
            z0: bbox.min_z(),
            w,
            h,
            land: vec![Land::Open; w as usize * h as usize],
        };
        let tag = |t: &HashMap<String, String>, k: &str| t.get(k).cloned().unwrap_or_default();
        let field = |t: &HashMap<String, String>| {
            matches!(&*tag(t, "landuse"), "farmland" | "orchard" | "vineyard")
        };
        let mut fill = |pick: &dyn Fn(&HashMap<String, String>) -> bool, r: i32, land: Land| {
            let mut rows = Vec::new();
            landuse::area_spans(
                elements,
                bbox,
                |t, _| pick(t),
                |a, b, z| rows.push((a, b, z)),
            );
            for (a, b, z) in rows {
                (a..=b).for_each(|x| map.set(x, z, r, land));
            }
        };
        fill(&field, 0, Land::Field);
        fill(&|t| !field(t) && yards::built_on(t), 1, Land::Shut);
        let blocks = |m: f64| (m * scale).round() as i32;
        let mut roads = Vec::new();
        for e in elements {
            let ProcessedElement::Way(way) = e else {
                continue;
            };
            let t = &way.tags;
            let ground = ["bridge", "tunnel"]
                .iter()
                .all(|k| t.get(*k).is_none_or(|v| v == "no"));
            let motorway = matches!(
                &*tag(t, "highway"),
                "motorway" | "motorway_link" | "trunk" | "trunk_link"
            );
            if plots::way_kind(t).is_some() && ground && !motorway {
                roads.push(way);
            } else if t.contains_key("waterway") && tag(t, "tunnel").is_empty() {
                map.line(&way.nodes, blocks(2.0), Land::Shut);
            } else if t.contains_key("railway") || motorway {
                map.line(&way.nodes, blocks(4.0), Land::Shut);
            } else if t.get("barrier").is_some_and(|b| b != "kerb" && b != "no") {
                map.line(&way.nodes, 0, Land::Fence);
            }
        }
        // Over fences and streams, which a road crosses; never through a house.
        roads.iter().for_each(|w| map.line(&w.nodes, 0, Land::Road));
        let mut rows = Vec::new();
        landuse::area_spans(
            elements,
            bbox,
            |t, _| t.contains_key("building") || t.contains_key("building:part"),
            |a, b, z| rows.push((a, b, z)),
        );
        for (a, b, z) in rows {
            (a..=b).for_each(|x| map.set(x, z, 1, Land::Shut));
        }
        map
    }

    /// For every cell a lane may start at what it costs to the nearest road, and the neighbour
    /// it goes on to, as its place in `ROUND`.
    /// Only by the roads in `boxes`, beyond which no lane comes from.
    fn costs(&self, level: impl Fn(i32, i32) -> i32, boxes: &[[i32; 4]]) -> Vec<(i32, u8)> {
        let mut cost = vec![(i32::MAX, 0u8); self.land.len()];
        let mut ground = vec![i32::MIN; self.land.len()];
        let mut height = |i: usize| {
            if ground[i] == i32::MIN {
                let (x, z) = self.cell(i);
                ground[i] = level(x, z);
            }
            ground[i]
        };
        let mut queue = BinaryHeap::new();
        for &[x0, z0, x1, z1] in boxes {
            for z in z0.max(self.z0)..=z1.min(self.z0 + self.h - 1) {
                for x in x0.max(self.x0)..=x1.min(self.x0 + self.w - 1) {
                    let i = self.at(x, z).expect("inside the map");
                    if self.land[i] == Land::Road && cost[i].0 != 0 {
                        cost[i].0 = 0;
                        queue.push(Reverse((0, i)));
                    }
                }
            }
        }
        while let Some(Reverse((far, i))) = queue.pop() {
            if far > cost[i].0 {
                continue;
            }
            let (x, z) = self.cell(i);
            for (k, (dx, dz)) in ROUND.into_iter().enumerate() {
                let Some(n) = self.at(x + dx, z + dz) else {
                    continue;
                };
                let slanting = dx != 0 && dz != 0;
                let on = match self.land[n] {
                    Land::Open => STEP,
                    Land::Field => 2 * STEP,
                    // Square through it, where a gate can stand.
                    Land::Fence if !slanting => 15 * STEP,
                    _ => continue,
                };
                if cost[n].0 <= far + on {
                    continue;
                }
                let climb = (height(n) - height(i)).abs();
                let bend = (ground_noise(x + dx, z + dz, 12, 0x1A4E) * 3.0) as i32;
                let on = (on + bend) * if slanting { 14 } else { 10 } / 10
                    + [0, STEP / 2, 12 * STEP, 40 * STEP][climb.min(3) as usize];
                if far + on < cost[n].0 && far + on <= FAR * STEP {
                    cost[n] = (far + on, 7 - k as u8);
                    queue.push(Reverse((far + on, n)));
                }
            }
        }
        cost
    }
}

/// Whether people live or meet in a building of a village, so that a lane leads there. The
/// paved paths of a suburb come from its yards.
fn lived_in(e: &ProcessedElement, look: &Regional, area: f64) -> bool {
    let kind = e.tags().get("building").map_or("", String::as_str);
    matches!(look.place, Place::Village | Place::Informal)
        && !matches!(
            kind,
            "garage" | "garages" | "carport" | "shed" | "roof" | "hut" | "greenhouse" | "service"
        )
        && !matches!(
            kind,
            "kiosk" | "toilets" | "outbuilding" | "transformer_tower" | "ruins"
        )
        && !is_farm_building(kind)
        && area >= yards::SHED_M2
}

/// Adds the lanes to the ways of the map.
pub fn add(
    elements: &mut Vec<ProcessedElement>,
    scale: f64,
    level: impl Fn(i32, i32) -> i32,
) -> usize {
    if scale < 0.7 {
        return 0;
    }
    let ways = Ways::collect(elements);
    struct House {
        id: u64,
        cells: [i32; 4],
        area: f64,
        typed: bool,
        far: bool,
        at: usize,
    }
    let mut houses: Vec<House> = Vec::new();
    for (at, e) in elements.iter().enumerate() {
        let tags = e.tags();
        if tags.contains_key("building:part") || is_underground_building(tags) {
            continue;
        }
        let Some(look) = super::of(tags, 0) else {
            continue;
        };
        let rings = levels_around::rings(e);
        let m2 = rings.iter().map(|r| ring_area_blocks(r)).sum::<f64>() / (scale * scale);
        let Some((x0, z0, x1, z1)) = extent(e).filter(|_| lived_in(e, &look, m2)) else {
            continue;
        };
        let ring: Vec<(f64, f64)> = (rings.concat().iter())
            .map(|n| (f64::from(n.x), f64::from(n.z)))
            .collect();
        let near = |kind| ways.nearest(&ring, kind, NEAR, 0).is_some();
        houses.push(House {
            id: plots::built_as(e),
            cells: [x0, z0, x1, z1],
            area: m2,
            typed: tags
                .get("building")
                .is_some_and(|b| matches!(&**b, "house" | "detached" | "farm" | "residential")),
            far: !near(Way::Street) && !near(Way::Lane),
            at,
        });
    }
    // What stands close behind a much larger house belongs to it.
    let gap = |a: &House, b: &House| {
        let one = |k: usize| (a.cells[k] - b.cells[k + 2]).max(b.cells[k] - a.cells[k + 2]);
        one(0).max(one(1))
    };
    let lonely: Vec<&House> = (houses.iter().filter(|h| h.far))
        .filter(|h| {
            h.typed
                || !houses
                    .iter()
                    .any(|o| o.area > 1.5 * h.area && gap(h, o) <= 14)
        })
        .collect();
    let bounds = lonely.iter().map(|h| h.cells).reduce(|a, b| {
        let (lo, hi) = (i32::min, i32::max);
        [
            lo(a[0], b[0]),
            lo(a[1], b[1]),
            hi(a[2], b[2]),
            hi(a[3], b[3]),
        ]
    });
    let bbox = bounds.and_then(|[x0, z0, x1, z1]| {
        XZBBox::rect_from_min_max(x0 - FAR, z0 - FAR, x1 + FAR, z1 + FAR).ok()
    });
    let Some(bbox) = bbox else {
        return 0;
    };
    let map = Map::collect(elements, &bbox, scale);
    // Twice as far as a lane goes, so that ways beside it cost the same with every house.
    let around: Vec<[i32; 4]> = (lonely.iter().map(|h| h.cells))
        .map(|[x0, z0, x1, z1]| [x0 - 2 * FAR, z0 - 2 * FAR, x1 + 2 * FAR, z1 + 2 * FAR])
        .collect();
    let costs = map.costs(level, &around);
    let mut lanes = Vec::new();
    for h in lonely {
        let mut own: FnvHashSet<(i32, i32)> = FnvHashSet::default();
        landuse::area_spans(
            std::slice::from_ref(&elements[h.at]),
            &bbox,
            |_, _| true,
            |a, b, z| own.extend((a..=b).map(|x| (x, z))),
        );
        let off = |(x, z): (i32, i32), r: i32| {
            !(-r..=r).any(|a| (-r..=r).any(|b| own.contains(&(x + a, z + b))))
        };
        let [x0, z0, x1, z1] = h.cells;
        let start = (z0 - 2..=z1 + 2)
            .flat_map(|z| (x0 - 2..=x1 + 2).map(move |x| (x, z)))
            .filter(|&c| !off(c, 2) && off(c, 1))
            .filter_map(|(x, z)| Some((costs[map.at(x, z)?].0, z, x)))
            .filter(|c| c.0 < i32::MAX)
            .min();
        let Some((_, z, x)) = start else { continue };
        let mut way = vec![(x, z)];
        let mut i = map.at(x, z);
        while let Some(k) = i.filter(|&k| costs[k].0 > 0) {
            let ((x, z), d) = (map.cell(k), ROUND[usize::from(costs[k].1)]);
            way.push((x + d.0, z + d.1));
            i = map.at(x + d.0, z + d.1);
        }
        way.reverse();
        // The yard with its gate lies between the lane and the door.
        while way.last().is_some_and(|&c| !off(c, YARD)) {
            way.pop();
        }
        // Counted from the road, so that lanes that run together bend at the same places.
        let last = way.len().saturating_sub(1);
        let nodes: Vec<ProcessedNode> = (way.iter().enumerate())
            .filter(|(n, _)| n % BEND == 0 || *n == last)
            .map(|(_, &(x, z))| ProcessedNode {
                id: h.id ^ 0x1A4E_0000_0000_0000 ^ coord_hash(x, z) >> 20,
                tags: Default::default(),
                x,
                z,
            })
            .collect();
        if nodes.len() >= 2 {
            lanes.push(ProcessedElement::Way(ProcessedWay {
                id: h.id ^ 0x1A4E_0000_0000_0000,
                nodes,
                tags: HashMap::from([("highway".to_string(), "path".to_string())]),
            }));
        }
    }
    // Before the mapped ways, which are drawn over them.
    let first = elements
        .iter()
        .position(|e| e.tags().contains_key("highway") && !e.tags().contains_key("building"))
        .unwrap_or(elements.len());
    let added = lanes.len();
    elements.splice(first..first, lanes);
    added
}

#[cfg(test)]
mod tests {
    use super::*;

    fn way(id: u64, tags: &[(&str, &str)], at: &[(i32, i32)]) -> ProcessedElement {
        let ring = at.len() > 2;
        let node = |(k, &(x, z)): (usize, &(i32, i32))| ProcessedNode {
            id: id * 100 + if ring { k % (at.len() - 1) } else { k } as u64,
            tags: Default::default(),
            x,
            z,
        };
        ProcessedElement::Way(ProcessedWay {
            id,
            nodes: at.iter().enumerate().map(node).collect(),
            tags: (tags.iter().map(|(k, v)| (k.to_string(), v.to_string()))).collect(),
        })
    }

    fn building(id: u64, tag: &str, (x, z): (i32, i32)) -> ProcessedElement {
        let ring = [(x, z), (x + 11, z), (x + 11, z + 9), (x, z + 9), (x, z)];
        way(id, &[("building", "house"), (TAG, tag)], &ring)
    }

    /// The cells of the lanes added to a map with a road along z = 0.
    fn lanes(mut map: Vec<ProcessedElement>) -> Vec<Vec<(i32, i32)>> {
        map.push(way(
            1,
            &[("highway", "residential")],
            &[(-200, 0), (300, 0)],
        ));
        let mapped = map.len();
        let added = add(&mut map, 1.0, |_, _| 0);
        assert_eq!(map.len(), mapped + added);
        let lane = |e: &ProcessedElement| match e {
            ProcessedElement::Way(w) if w.id != 1 && w.tags.contains_key("highway") => Some(
                (w.nodes.windows(2))
                    .flat_map(|w| bresenham_line(w[0].x, 0, w[0].z, w[1].x, 0, w[1].z))
                    .map(|c| (c.0, c.2))
                    .collect(),
            ),
            _ => None,
        };
        map.iter().filter_map(lane).collect()
    }

    const VILLAGE: &str = "0 4 2 0 ro";

    #[test]
    fn a_far_farm_gets_a_lane_round_the_pond_and_a_near_one_none() {
        let pond = [(30, 25), (90, 25), (90, 40), (30, 40), (30, 25)];
        let found = lanes(vec![
            building(50, VILLAGE, (50, 60)),
            building(51, VILLAGE, (120, 12)),
            way(60, &[("natural", "water")], &pond),
        ]);
        assert_eq!(found.len(), 1);
        let lane = &found[0];
        assert_eq!(lane[0].1, 0, "it starts on the road");
        let &(x, z) = lane.last().unwrap();
        assert!((40..=71).contains(&x) && (50..=79).contains(&z), "{x} {z}");
        for &(x, z) in lane {
            assert!(
                !(30..=90).contains(&x) || !(25..=40).contains(&z),
                "{x} {z}"
            );
        }
    }

    #[test]
    fn lanes_through_one_gap_go_on_together() {
        let pond = |id, x0, x1| {
            let ring = [(x0, 25), (x1, 25), (x1, 40), (x0, 40), (x0, 25)];
            way(id, &[("natural", "water")], &ring)
        };
        // One way through between two long ponds.
        let found = lanes(vec![
            building(50, VILLAGE, (50, 70)),
            building(51, VILLAGE, (75, 70)),
            pond(60, -100, 63),
            pond(61, 69, 230),
        ]);
        // A path is three wide: lanes up to three apart touch.
        let off = |c: &(i32, i32)| {
            let to = |o: &(i32, i32)| (o.0 - c.0).abs().max((o.1 - c.1).abs());
            found[0].iter().map(to).min().unwrap()
        };
        let below: Vec<_> = found[1].iter().filter(|c| c.1 < 25).map(off).collect();
        assert!(
            below.len() > 20 && below.iter().all(|&d| d <= 3),
            "{below:?}"
        );
    }

    #[test]
    fn a_lane_is_the_same_whatever_lies_far_off() {
        let house = || building(50, VILLAGE, (50, 70));
        let alone = lanes(vec![house()]);
        let more = lanes(vec![house(), building(52, VILLAGE, (-120, 70))]);
        assert!(more.contains(&alone[0]));
        let city = building(50, "0 1 2 1 ro", (50, 70));
        assert!(lanes(vec![city]).is_empty());
    }
}
