//! How the houses round a building stand: how close, how large, of what kind and how high the map
//! says they are. The part of town and the guessed storeys go by this.

use super::*;

/// How far round a building its neighbours are asked, in metres.
const REACH_M: f64 = 60.0;
/// A neighbour counts only where it lies whole within this many blocks of the farthest wall of
/// the building asking. Pieces of a One World built apart see 96 blocks past their own land, and
/// a house 16 blocks out still sets its fence there.
const SEEN_BLOCKS: i32 = 80;
/// Houses with less between them make a closed front, in metres.
const GAP_M: f64 = 3.0;
/// Smaller outlines are sheds, in square metres.
const LEAST_M2: f64 = 40.0;

/// A building of the map.
pub(super) struct Lot {
    /// West, north, east and south.
    pub extent: (i32, i32, i32, i32),
    pub area_m2: f64,
    /// Share of its walls with another building within `GAP_M`.
    pub closed: f64,
    /// Typed as a house, or as flats.
    pub house: bool,
    pub flats: bool,
    pub levels: Option<f64>,
}

impl Lot {
    pub fn middle(&self) -> (i32, i32) {
        let (x0, z0, x1, z1) = self.extent;
        (x0.midpoint(x1), z0.midpoint(z1))
    }
}

/// What stands round one building, itself left out.
#[derive(Clone, Debug, Default)]
pub(super) struct Around {
    /// Built share of the land, 0 to 1, with the building's own.
    pub built: f64,
    pub lots: usize,
    /// Mean of their closed walls, the building's own among them.
    pub closed: f64,
    pub houses: usize,
    pub flats: usize,
    /// Middle one of their footprints and the building's own.
    pub area_m2: f64,
    /// Distance in metres, footprint and storeys of those with mapped ones.
    pub levels: Vec<(f64, f64, f64)>,
}

impl Around {
    /// The storeys mapped nearby from the lowest up, each with its weight: the nearer and the
    /// more alike in size count for more.
    pub fn known(&self, area_m2: f64) -> Vec<(f64, f64)> {
        let mut known: Vec<(f64, f64)> = self
            .levels
            .iter()
            .map(|&(metres, area, levels)| {
                let unlike = (area_m2.max(1.0) / area).ln() / 0.7;
                (levels, (-unlike * unlike / 2.0 - metres / 40.0).exp())
            })
            .collect();
        known.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        known
    }
}

/// The value at `share` of the whole weight; `of` sorted by value.
pub(super) fn at_share(of: &[(f64, f64)], share: f64) -> Option<f64> {
    let mut left = share * of.iter().map(|v| v.1).sum::<f64>();
    of.iter()
        .find(|v| {
            left -= v.1;
            left <= 0.0
        })
        .or(of.last())
        .map(|v| v.0)
}

pub(super) struct Fabric {
    pub lots: Vec<Lot>,
    grid: FnvHashMap<(i32, i32), Vec<u32>>,
    land: BuiltLand,
    scale: f64,
}

impl Fabric {
    /// The lots of `elements`, and which element is which lot.
    pub fn new(
        elements: &[ProcessedElement],
        seen: &XZBBox,
        scale: f64,
        levels_of: impl Fn(&HashMap<String, String>) -> Option<f64>,
    ) -> (Self, FnvHashMap<usize, u32>) {
        let counts = |tags: &HashMap<String, String>| {
            tags.contains_key("building")
                && !tags.contains_key("building:part")
                && !is_underground_building(tags)
                && !is_town_wall(tags)
        };
        let mut land = BuiltLand::new(seen);
        let mut walls = CoordinateBitmap::new(seen);
        landuse::area_spans(
            elements,
            seen,
            |tags, _| counts(tags) && !is_accessory_building(&tags["building"]),
            |x0, x1, z| {
                land.add_span(x0, x1, z);
                (x0..=x1).for_each(|x| walls.set(x, z));
            },
        );
        let mut fabric = Self {
            lots: Vec::new(),
            grid: FnvHashMap::default(),
            land,
            scale,
        };
        let mut index = FnvHashMap::default();
        for (i, e) in elements.iter().enumerate() {
            let tags = e.tags();
            if !counts(tags) || is_accessory_building(&tags["building"]) {
                continue;
            }
            let rings = levels_around::rings(e);
            let area_m2 = covered(e) / (scale * scale);
            let Some(extent) = extent(e).filter(|_| area_m2 >= LEAST_M2) else {
                continue;
            };
            let kind = untaken_type(&tags["building"], tags);
            let lot = Lot {
                extent,
                area_m2,
                closed: closed(&rings, &walls, scale),
                house: matches!(
                    kind,
                    "house" | "detached" | "semidetached_house" | "terrace" | "bungalow" | "villa"
                ),
                flats: matches!(kind, "apartments" | "dormitory"),
                levels: levels_of(tags),
            };
            let (x, z) = lot.middle();
            let at = fabric.lots.len() as u32;
            fabric.grid.entry(Self::cell(x, z)).or_default().push(at);
            fabric.lots.push(lot);
            index.insert(i, at);
        }
        (fabric, index)
    }

    fn cell(x: i32, z: i32) -> (i32, i32) {
        (x.div_euclid(SEEN_BLOCKS), z.div_euclid(SEEN_BLOCKS))
    }

    /// The lots whose middle lies within `reach` blocks, `SEEN_BLOCKS` at most, of a box's.
    pub fn within(&self, box_: (i32, i32, i32, i32), reach: f64) -> impl Iterator<Item = &Lot> {
        let (x, z) = (box_.0.midpoint(box_.2), box_.1.midpoint(box_.3));
        let (cx, cz) = Self::cell(x, z);
        (cx - 1..=cx + 1)
            .flat_map(move |cx| (cz - 1..=cz + 1).map(move |cz| (cx, cz)))
            .filter_map(|at| self.grid.get(&at))
            .flatten()
            .map(|&i| &self.lots[i as usize])
            .filter(move |lot| {
                let (lx, lz) = lot.middle();
                f64::from(lx - x).hypot(f64::from(lz - z)) <= reach
            })
    }

    /// `own` is the building's lot, where it has one.
    pub fn around(&self, (x0, z0, x1, z1): (i32, i32, i32, i32), own: Option<u32>) -> Around {
        let (x, z) = (x0.midpoint(x1), z0.midpoint(z1));
        let half = (x1 - x0).max(z1 - z0) / 2 + 1;
        let whole = SEEN_BLOCKS - half;
        let reach = (REACH_M * self.scale).min(f64::from(whole));
        let cells = (reach.min(DENSITY_REACH_M * self.scale) / f64::from(BuiltLand::CELL)) as i32;
        let mut out = Around {
            built: self.land.share(x, z, cells.max(2)),
            ..Default::default()
        };
        let (cx, cz) = Self::cell(x, z);
        let mut near: Vec<u32> = (cx - 1..=cx + 1)
            .flat_map(|cx| (cz - 1..=cz + 1).map(move |cz| (cx, cz)))
            .filter_map(|at| self.grid.get(&at))
            .flatten()
            .copied()
            .filter(|&i| {
                let lot = &self.lots[i as usize];
                let (lx, lz) = lot.middle();
                let (w, n, e, s) = lot.extent;
                let edge = GAP_M.ceil() as i32 + 1;
                Some(i) != own
                    && f64::from(lx - x).hypot(f64::from(lz - z)) <= reach
                    && (x - w).max(z - n).max(e - x).max(s - z) + edge <= whole
            })
            .collect();
        near.sort_unstable();
        let mut areas: Vec<f64> = Vec::new();
        let mut closed = 0.0;
        for &i in near.iter().chain(&own) {
            let lot = &self.lots[i as usize];
            areas.push(lot.area_m2);
            closed += lot.closed;
            if Some(i) == own {
                continue;
            }
            out.houses += usize::from(lot.house);
            out.flats += usize::from(lot.flats);
            if let Some(levels) = lot.levels {
                let (lx, lz) = lot.middle();
                let metres = f64::from(lx - x).hypot(f64::from(lz - z)) / self.scale;
                out.levels.push((metres, lot.area_m2, levels));
            }
        }
        out.lots = near.len();
        if !areas.is_empty() {
            areas.sort_by(f64::total_cmp);
            out.closed = closed / areas.len() as f64;
            out.area_m2 = areas[(areas.len() - 1) / 2];
        }
        // The order of the map must not show.
        out.levels.sort_by(|a, b| {
            a.0.total_cmp(&b.0)
                .then(a.1.total_cmp(&b.1))
                .then(a.2.total_cmp(&b.2))
        });
        out
    }
}

/// Share of an outline with another building within `GAP_M` outside it.
fn closed(rings: &[&[ProcessedNode]], walls: &CoordinateBitmap, scale: f64) -> f64 {
    let own: Vec<Vec<(f64, f64)>> = rings
        .iter()
        .map(|r| r.iter().map(|n| (f64::from(n.z), f64::from(n.x))).collect())
        .collect();
    let mine = |x: f64, z: f64| {
        own.iter()
            .any(|r| crate::osm_parser::point_in_ring(z, x, r))
    };
    let gap = (GAP_M * scale).ceil() as i32 + 1;
    let (mut hits, mut all) = (0u32, 0u32);
    for w in rings.iter().flat_map(|r| r.windows(2)) {
        let (ax, az) = (f64::from(w[0].x), f64::from(w[0].z));
        let (dx, dz) = (f64::from(w[1].x) - ax, f64::from(w[1].z) - az);
        let len = dx.hypot(dz);
        if len < 1.0 {
            continue;
        }
        let (mut nx, mut nz) = (-dz / len, dx / len);
        let steps = (len / 2.0).ceil() as i32;
        for i in 0..steps {
            let t = (f64::from(i) + 0.5) / f64::from(steps);
            let (x, z) = (ax + dx * t, az + dz * t);
            if mine(x + nx * 0.6, z + nz * 0.6) {
                (nx, nz) = (-nx, -nz);
            }
            all += 1;
            // The first block outside may still be the building's own wall, rounded.
            hits += u32::from((2..=gap).any(|d| {
                let (x, z) = (x + nx * f64::from(d), z + nz * f64::from(d));
                walls.contains(x.round() as i32, z.round() as i32) && !mine(x, z)
            }));
        }
    }
    f64::from(hits) / f64::from(all.max(1))
}

/// Blocks of building in each square of `CELL` by `CELL`: a [`CoarseMask`] takes every square an
/// outline touches as full, which makes a row of villas half built.
struct BuiltLand {
    cells: Vec<u16>,
    min: (i32, i32),
    size: (i32, i32),
}

impl BuiltLand {
    const CELL: i32 = 4;

    fn new(seen: &XZBBox) -> Self {
        let cell = |v: i32| v.div_euclid(Self::CELL);
        let min = (cell(seen.min_x()), cell(seen.min_z()));
        let size = (
            cell(seen.max_x()) - min.0 + 1,
            cell(seen.max_z()) - min.1 + 1,
        );
        Self {
            cells: vec![0; size.0 as usize * size.1 as usize],
            min,
            size,
        }
    }

    fn at(&self, x: i32, z: i32) -> Option<usize> {
        let (cx, cz) = (
            x.div_euclid(Self::CELL) - self.min.0,
            z.div_euclid(Self::CELL) - self.min.1,
        );
        ((0..self.size.0).contains(&cx) && (0..self.size.1).contains(&cz))
            .then(|| cz as usize * self.size.0 as usize + cx as usize)
    }

    fn add_span(&mut self, x0: i32, x1: i32, z: i32) {
        let mut x = x0;
        while x <= x1 {
            let end = (x.div_euclid(Self::CELL) * Self::CELL + Self::CELL - 1).min(x1);
            if let Some(i) = self.at(x, z) {
                self.cells[i] = self.cells[i].saturating_add((end - x + 1) as u16);
            }
            x = end + 1;
        }
    }

    /// The built share of the square of `reach` cells to every side.
    fn share(&self, x: i32, z: i32, reach: i32) -> f64 {
        let full = (Self::CELL * Self::CELL) as u16;
        let built: u32 = (-reach..=reach)
            .flat_map(|dz| (-reach..=reach).map(move |dx| (dx, dz)))
            .filter_map(|(dx, dz)| self.at(x + dx * Self::CELL, z + dz * Self::CELL))
            // Outlines mapped over each other count once.
            .map(|i| u32::from(self.cells[i].min(full)))
            .sum();
        f64::from(built) / f64::from((2 * reach + 1).pow(2) * i32::from(full))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(id: u64, (x, z): (i32, i32), (w, d): (i32, i32), levels: &str) -> ProcessedElement {
        let ring = [(x, z), (x + w, z), (x + w, z + d), (x, z + d), (x, z)];
        let nodes = ring.iter().enumerate().map(|(i, &(x, z))| ProcessedNode {
            id: id * 10 + i as u64,
            tags: Default::default(),
            x,
            z,
        });
        let tags = [("building", "yes"), ("building:levels", levels)];
        ProcessedElement::Way(ProcessedWay {
            id,
            nodes: nodes.collect(),
            tags: tags.iter().map(|&(k, v)| (k.into(), v.into())).collect(),
        })
    }

    /// A terrace of three, none sharing a corner on the map, and a villa in its garden.
    #[test]
    fn a_closed_front_and_a_garden() {
        let town = [
            block(1, (0, 0), (9, 12), "2"),
            block(2, (11, 0), (9, 12), "3"),
            block(3, (22, 0), (9, 12), ""),
            block(4, (50, 0), (12, 12), "9"),
        ];
        let seen = XZBBox::rect_from_min_max(-128, -128, 200, 200).unwrap();
        let (fabric, lots) = Fabric::new(&town, &seen, 1.0, levels_around::mapped_levels);
        let closed: Vec<f64> = fabric.lots.iter().map(|l| l.closed).collect();
        // Both long sides of the middle one, one of the outer ones.
        assert!(closed[1] > 0.4 && closed[1] < 0.75, "{closed:?}");
        assert!(closed[0] > 0.2 && closed[0] < 0.45, "{closed:?}");
        assert_eq!(closed[3], 0.0);

        let own = lots.get(&2).copied();
        let around = fabric.around(fabric.lots[2].extent, own);
        assert_eq!(around.lots, 3);
        let known = around.known(fabric.lots[2].area_m2);
        assert_eq!(at_share(&known, 0.5), Some(3.0), "the next door one");
        assert_eq!(at_share(&[], 0.5), None);

        // Exactly the built land counts, not every square an outline touches.
        let own = 3.0 * 10.0 * 13.0 + 13.0 * 13.0;
        let reach = 2 * (DENSITY_REACH_M as i32 / BuiltLand::CELL) + 1;
        let square = f64::from((reach * BuiltLand::CELL).pow(2));
        let share = fabric.land.share(30, 6, reach / 2);
        assert!((share - own / square).abs() < 0.005, "{share}");
    }
}
