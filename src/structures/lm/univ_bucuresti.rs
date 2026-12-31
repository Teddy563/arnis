//! University of Bucharest main building, Palatul Universitatii (Bucharest, Q608338), at one block per
//! metre, x east, y up, z south.
//!
//! The neoclassical university palace (Alexandru Orascu, 1857-69; side wings by Nicolae Ghika-Budesti,
//! 1912-26; the bombed central body rebuilt 1969-71) on Bd. Regina Elisabeta, Piata Universitatii. OSM
//! maps it as one `building=university` (way 129316956, about 199 x 62 m, 4 levels) made of five
//! `building:part` ways: the central body with its front risalits (1449453132), the east block
//! (1449453134), the west wing (1449453131), the north range on Strada Edgar Quinet (1496454436) and the
//! east wing on Bd. Nicolae Balcescu (1449453133). Those polygons, turned into the square frame, are
//! rasterised here, so the courtyards between the ranges stay open.
//!
//! Long facade on the boulevard (toward +z in the square frame): a 2 m stone plinth, a rusticated
//! ground floor, two upper floors with calcite pilasters, string courses and recessed windows, a
//! corbelled cornice and a steep slate mansard with a flat deck and dormers. On the central body the
//! hexastyle portico (21 m wide, colossal columns on the rusticated base, entablature and a plain
//! pediment; the 1944 bombing took the sculpted tympanum) stands in the risalit. Statues in front on
//! the pavement are left to the generator.
//!
//! Sizes: the outline is measured from OSM. Heights are estimates, no source gives metres: Wikipedia
//! (ro) says six storeys counting the high basement and the attic floors, OSM says 4 levels; eaves at
//! 24 m (central body), 21 m (wings), 19 m (north range), mansard decks 4-5 m above, pediment peak
//! about 31 m.
//!
//! Bearing: the long axis of the outline is 165.2 degrees (east toward south), i.e. the facade runs
//! 14.8 degrees north of east; the model is built square and turned -14.8 degrees by `kit::turn`. The
//! north range and east wing are about 5 degrees off that axis in OSM and show as stepped edges.

use super::kit::*;
use std::collections::VecDeque;

/// Point on the ground the model anchor is pinned to: centroid of the mapped outline (way 129316956).
pub const LAT: f64 = 44.4356094;
pub const LON: f64 = 26.1008942;
/// OSM elements the model replaces besides those tagged `wikidata=Q608338`: the building and its parts.
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 129316956),
    ("way", 1449453131),
    ("way", 1449453132),
    ("way", 1449453133),
    ("way", 1449453134),
    ("way", 1496454436),
];
/// Model XZ that lands on (`LAT`, `LON`); the test `anchor_is_where_the_pivot_lands` checks it.
pub const ANCHOR_X: f64 = ANCH.0 as f64;
pub const ANCHOR_Z: f64 = ANCH.1 as f64;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides: only the
/// mapped parts (listed above) go, so the neighbours across the streets stay.
pub const SUPPRESS_HALF_X: f64 = 3.0;
pub const SUPPRESS_HALF_Z: f64 = 3.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 110;
pub const HEIGHT: i32 = 31;

/// Model cell of the pivot after the turn (measured, see the test).
const ANCH: (i32, i32) = (107, 56);
/// Clockwise turn (degrees, east toward south) of the square model onto the real bearing.
const TURN_DEG: f64 = -14.8;
/// Pivot of the turn: the outline centroid in the square frame (x = u + 131.2, z = v + 52.2 metres).
const PIVOT: (f64, f64) = (115.596, 41.929);
const NX: i32 = 212;
const NZ: i32 = 76;

/// Part polygons from OSM in the square frame (x along the long axis, z toward the boulevard), m:
/// central body, east block, west wing, north range, east wing.
const ZONE_POLYS: [&[(f64, f64)]; 5] = [
    &[
        (128.4, 68.4),
        (128.4, 65.6),
        (128.3, 44.1),
        (125.2, 44.0),
        (125.2, 41.8),
        (105.5, 41.8),
        (105.5, 54.1),
        (72.9, 54.1),
        (72.8, 53.2),
        (70.9, 53.2),
        (70.9, 45.5),
        (59.7, 45.5),
        (59.8, 53.2),
        (57.5, 53.2),
        (57.5, 54.0),
        (54.7, 54.0),
        (50.8, 54.0),
        (50.4, 65.7),
        (54.7, 65.7),
        (58.0, 65.8),
        (58.0, 68.4),
        (65.8, 68.4),
        (73.6, 68.4),
        (73.6, 65.7),
        (106.2, 65.7),
        (106.2, 68.5),
        (117.3, 68.4),
    ],
    &[
        (128.4, 65.6),
        (128.3, 44.1),
        (154.8, 44.0),
        (154.8, 37.0),
        (174.1, 37.1),
        (174.2, 49.6),
        (174.4, 68.4),
        (165.4, 68.4),
        (156.6, 68.4),
        (156.6, 65.5),
    ],
    &[
        (12.2, 68.4),
        (11.7, 68.3),
        (11.3, 68.0),
        (5.1, 62.7),
        (4.9, 62.3),
        (4.7, 61.9),
        (11.3, 23.7),
        (11.6, 23.0),
        (12.0, 22.1),
        (12.6, 21.6),
        (13.4, 21.0),
        (14.1, 20.6),
        (15.0, 20.5),
        (58.8, 17.1),
        (59.4, 31.6),
        (59.5, 33.9),
        (53.3, 34.4),
        (53.5, 37.5),
        (30.3, 38.7),
        (28.1, 40.8),
        (27.0, 48.4),
        (29.4, 50.8),
        (50.1, 50.6),
        (50.0, 54.0),
        (50.8, 54.0),
        (50.4, 65.7),
        (50.4, 68.4),
        (29.5, 68.5),
    ],
    &[
        (58.6, 16.0),
        (58.8, 17.1),
        (59.4, 31.6),
        (73.4, 30.4),
        (78.3, 30.1),
        (78.6, 35.1),
        (82.0, 34.9),
        (82.2, 37.6),
        (103.3, 35.8),
        (102.8, 28.2),
        (111.4, 27.6),
        (111.1, 23.7),
        (125.6, 22.6),
        (125.9, 26.6),
        (131.2, 26.1),
        (131.9, 33.5),
        (152.1, 31.7),
        (152.0, 29.1),
        (160.1, 28.6),
        (158.3, 9.6),
        (131.7, 11.6),
        (131.5, 9.2),
        (117.5, 10.4),
        (103.2, 11.6),
        (103.4, 13.7),
        (76.5, 15.8),
        (76.4, 14.6),
    ],
    &[
        (160.1, 28.6),
        (158.3, 9.6),
        (158.2, 8.0),
        (172.1, 7.0),
        (172.2, 8.5),
        (196.3, 6.7),
        (197.2, 7.0),
        (198.4, 7.5),
        (199.3, 8.2),
        (200.1, 9.1),
        (200.6, 10.0),
        (201.0, 11.1),
        (203.9, 37.6),
        (203.6, 38.3),
        (204.1, 39.3),
        (204.3, 40.4),
        (204.3, 41.4),
        (203.9, 42.4),
        (203.5, 43.2),
        (202.9, 43.8),
        (202.2, 44.4),
        (201.4, 44.7),
        (194.4, 64.4),
        (194.5, 65.7),
        (194.2, 66.9),
        (193.6, 67.7),
        (192.5, 68.4),
        (191.1, 68.5),
        (189.8, 68.0),
        (189.0, 67.4),
        (188.5, 68.4),
        (180.4, 68.4),
        (179.8, 51.3),
        (179.9, 49.4),
        (180.4, 47.7),
        (181.5, 45.8),
        (182.9, 44.3),
        (184.4, 43.3),
        (186.1, 42.7),
        (185.6, 29.4),
        (182.0, 27.0),
    ],
];

/// Storey lines of a zone (m above ground): ground floor top `g1`, first floor top `g2`, eave `e`,
/// mansard rows `r` (the deck is `r` above the eave).
struct Zone {
    g1: i32,
    g2: i32,
    e: i32,
    r: i32,
}
const ZONES: [Zone; 5] = [
    Zone {
        g1: 7,
        g2: 15,
        e: 24,
        r: 5,
    },
    Zone {
        g1: 6,
        g2: 13,
        e: 21,
        r: 4,
    },
    Zone {
        g1: 6,
        g2: 13,
        e: 21,
        r: 4,
    },
    Zone {
        g1: 5,
        g2: 11,
        e: 19,
        r: 4,
    },
    Zone {
        g1: 6,
        g2: 13,
        e: 21,
        r: 4,
    },
];

/// Portico of the central body: cells x PORCH_X0..=PORCH_X1, the two rows PORCH_Z.0..=PORCH_Z.1 of the risalit.
const PORCH_X0: i32 = 107;
const PORCH_X1: i32 = 127;
const PORCH_Z: (i32, i32) = (66, 67);
/// Six columns across the front, and the pediment rise (m) over the 21 m width.
const COLUMNS: [i32; 6] = [107, 111, 115, 119, 123, 127];
const PEDIMENT_RISE: f64 = 4.0;
/// Window bay period (m) and the offset of the window and pilaster in it.
const BAY: i32 = 6;
/// Cells either side along a facade that must run straight for a pilaster or window (curved ends stay plain).
const STRAIGHT: i32 = 3;

const PLINTH: Block = STONE_BRICKS;
const WALL: Block = SMOOTH_SANDSTONE;
const RUSTIC_A: Block = SANDSTONE;
const RUSTIC_B: Block = CUT_SANDSTONE;
const TRIM: Block = CALCITE;
const ROOF: Block = DEEPSLATE_TILES;

/// The footprint of the square model: which cells are inside, their zone and the distance to the edge.
struct Plan {
    zone: Vec<Option<u8>>,
    /// Inside the walls proper (the portico strip is left out).
    solid: Vec<bool>,
    /// Chebyshev distance to the nearest cell that is not `solid`, 1 on the edge.
    dist: Vec<i32>,
}

fn idx(x: i32, z: i32) -> Option<usize> {
    (x >= 0 && z >= 0 && x < NX && z < NZ).then(|| (z * NX + x) as usize)
}

fn inside(poly: &[(f64, f64)], px: f64, pz: f64) -> bool {
    let mut res = false;
    for i in 0..poly.len() {
        let (x1, z1) = poly[i];
        let (x2, z2) = poly[(i + 1) % poly.len()];
        if (z1 > pz) != (z2 > pz) && px < (x2 - x1) * (pz - z1) / (z2 - z1) + x1 {
            res = !res;
        }
    }
    res
}

fn in_porch(x: i32, z: i32) -> bool {
    (PORCH_X0..=PORCH_X1).contains(&x) && (PORCH_Z.0..=PORCH_Z.1).contains(&z)
}

fn plan() -> Plan {
    let n = (NX * NZ) as usize;
    let mut zone = vec![None; n];
    for z in 0..NZ {
        for x in 0..NX {
            let (px, pz) = (f64::from(x) + 0.5, f64::from(z) + 0.5);
            zone[(z * NX + x) as usize] = ZONE_POLYS
                .iter()
                .position(|p| inside(p, px, pz))
                .map(|i| i as u8);
        }
    }
    let solid: Vec<bool> = (0..n)
        .map(|i| {
            zone[i].is_some() && !(zone[i] == Some(0) && in_porch((i as i32) % NX, (i as i32) / NX))
        })
        .collect();
    let mut dist = vec![i32::MAX; n];
    let mut q = VecDeque::new();
    for i in 0..n {
        if !solid[i] {
            dist[i] = 0;
            q.push_back(i);
        }
    }
    while let Some(i) = q.pop_front() {
        let (x, z) = ((i as i32) % NX, (i as i32) / NX);
        for dz in -1..=1 {
            for dx in -1..=1 {
                if let Some(j) = idx(x + dx, z + dz) {
                    if dist[j] == i32::MAX {
                        dist[j] = dist[i] + 1;
                        q.push_back(j);
                    }
                }
            }
        }
    }
    Plan { zone, solid, dist }
}

impl Plan {
    fn is_solid(&self, x: i32, z: i32) -> bool {
        idx(x, z).is_some_and(|i| self.solid[i])
    }

    fn d(&self, x: i32, z: i32) -> i32 {
        idx(x, z).map_or(0, |i| if self.solid[i] { self.dist[i] } else { 0 })
    }

    /// Directions in which the cell borders open ground.
    fn open_sides(&self, x: i32, z: i32) -> Vec<Dir> {
        Dir::ALL
            .iter()
            .copied()
            .filter(|dir| {
                let (dx, dz) = dir.step();
                !self.is_solid(x + dx, z + dz)
            })
            .collect()
    }

    /// The direction toward the roof ridge: the neighbour furthest from the edge.
    fn inward(&self, x: i32, z: i32) -> Dir {
        let mut best = (self.d(x, z) - 1, Dir::S);
        for dir in Dir::ALL {
            let (dx, dz) = dir.step();
            let d = self.d(x + dx, z + dz);
            if d > best.0 {
                best = (d, dir);
            }
        }
        best.1
    }
}

/// Position along a facade, in the bay period.
fn bay(side: Dir, x: i32, z: i32) -> i32 {
    match side {
        Dir::N | Dir::S => x.rem_euclid(BAY),
        _ => z.rem_euclid(BAY),
    }
}

/// Window rows of a zone: the ground floor has tall ones, the upper floors a pane under the course.
fn window_row(zn: &Zone, t: i32) -> bool {
    let top = zn.e - 1;
    (2..=zn.g1 - 2).contains(&t)
        || (zn.g1 + 2..=zn.g2 - 3).contains(&t)
        || (zn.g2 + 2..=top - 3).contains(&t)
}

/// The single open side of a facade cell when the wall runs straight for `STRAIGHT` cells each way
/// (so the curved west and east ends, and wall steps, get no pilasters or windows).
fn straight_side(plan: &Plan, x: i32, z: i32) -> Option<Dir> {
    let sides = plan.open_sides(x, z);
    if sides.len() != 1 || plan.d(x, z) != 1 {
        return None;
    }
    let side = sides[0];
    let (ax, az) = match side {
        Dir::N | Dir::S => (1, 0),
        _ => (0, 1),
    };
    (-STRAIGHT..=STRAIGHT)
        .all(|k| {
            plan.d(x + ax * k, z + az * k) == 1 && plan.open_sides(x + ax * k, z + az * k) == [side]
        })
        .then_some(side)
}

/// Window bay position: the two middle cells of the bay are the opening, the outer two the wall beside it.
fn window_cell(side: Dir, x: i32, z: i32) -> bool {
    matches!(bay(side, x, z), 2 | 3)
}

/// Whether the facade cell is a 2 m wide window opening at this height.
fn is_window(plan: &Plan, zn: &Zone, x: i32, z: i32, t: i32) -> bool {
    straight_side(plan, x, z).is_some_and(|side| window_cell(side, x, z)) && window_row(zn, t)
}

/// One wall column, d = 1 facade, d = 2 backing, with floors inside.
fn wall_column(g: &mut Grid, plan: &Plan, x: i32, z: i32, zn: &Zone) {
    let d = plan.d(x, z);
    for t in 0..zn.e {
        let y = GROUND_Y + t;
        let part = if d == 1 {
            facade_cell(plan, zn, x, z, t)
        } else if d == 2 {
            // backing wall; behind a window it carries the glass
            let behind = Dir::ALL.iter().any(|dir| {
                let (dx, dz) = dir.step();
                let (nx, nz) = (x + dx, z + dz);
                plan.d(nx, nz) == 1
                    && !plan.is_solid(nx + dx, nz + dz)
                    && is_window(plan, zn, nx, nz, t)
            });
            if behind {
                Part::Joined(GRAY_STAINED_GLASS_PANE)
            } else if t <= 1 {
                b(PLINTH)
            } else {
                b(WALL)
            }
        } else {
            // interior: floors at the storey lines, the rest hollow
            if t == 1 || t == zn.g1 || t == zn.g2 || t == zn.e - 1 {
                b(SMOOTH_STONE)
            } else {
                continue;
            }
        };
        if let Part::Block(AIR) = part {
            continue;
        }
        g.set(x, y, z, part);
    }
}

fn facade_cell(plan: &Plan, zn: &Zone, x: i32, z: i32, t: i32) -> Part {
    let straight = straight_side(plan, x, z);
    let p = straight.map_or(1, |side| bay(side, x, z));
    if t <= 1 {
        return b(PLINTH);
    }
    if t == zn.e - 1 {
        // corbelled cornice: upside-down stairs under the eave
        return match straight {
            Some(side) => hung(SMOOTH_QUARTZ_STAIRS, side.back()),
            None => b(TRIM),
        };
    }
    if t == zn.g1 || t == zn.g2 {
        return b(TRIM);
    }
    if is_window(plan, zn, x, z, t) {
        // doorway in the loggia behind the portico
        if z == PORCH_Z.0 - 1 && (116..=117).contains(&x) && (3..=zn.g1 + 4).contains(&t) {
            return b(DARK_OAK_PLANKS);
        }
        return b(AIR);
    }
    // arched ground-floor windows: stair chamfers on the wall cells beside the top row of the opening
    if let Some(side) = straight {
        if t == zn.g1 - 2 && matches!(p, 1 | 4) {
            let (left, right) = if matches!(side, Dir::N | Dir::S) {
                (Dir::W, Dir::E)
            } else {
                (Dir::N, Dir::S)
            };
            return hung(SMOOTH_SANDSTONE_STAIRS, if p == 1 { left } else { right });
        }
        if t == zn.g1 - 1 && window_cell(side, x, z) {
            return b(TRIM); // keystone course over the arch
        }
    }
    if t < zn.g1 {
        return b(if t % 2 == 0 { RUSTIC_A } else { RUSTIC_B });
    }
    if straight.is_some() && matches!(p, 0 | 5) {
        return b(TRIM); // pilaster
    }
    b(WALL)
}

/// Steep slate mansard at 45 degrees, a flat deck inside it and dormers over the window bays.
fn roof_column(g: &mut Grid, plan: &Plan, x: i32, z: i32, zn: &Zone) {
    let i = plan.d(x, z) - 1;
    let base = GROUND_Y + zn.e;
    if i >= zn.r {
        g.set(x, base + zn.r - 1, z, b(ROOF));
        return;
    }
    for k in 0..i {
        g.set(x, base + k, z, b(ROOF));
    }
    g.set(
        x,
        base + i,
        z,
        stair(DEEPSLATE_TILE_STAIRS, plan.inward(x, z)),
    );
    // dormer in the window bays of the first row
    let sides = plan.open_sides(x, z);
    if i == 0 && straight_side(plan, x, z).is_some_and(|side| window_cell(side, x, z)) {
        let side = sides[0];
        g.set(x, base, z, b(TRIM));
        g.set(x, base + 1, z, Part::Joined(GRAY_STAINED_GLASS_PANE));
        g.set(x, base + 2, z, stair(SMOOTH_SANDSTONE_STAIRS, side.back()));
    }
}

/// The hexastyle portico in the risalit: rusticated base, six columns, entablature, plain pediment.
fn portico(g: &mut Grid, zn: &Zone) {
    let (zb, zf) = PORCH_Z;
    for x in PORCH_X0..=PORCH_X1 {
        g.set(x, GROUND_Y - 1, zb, b(PLINTH));
        g.set(x, GROUND_Y - 1, zf, b(PLINTH));
        for z in [zb, zf] {
            for t in 0..zn.g1 {
                let blk = if t <= 1 {
                    PLINTH
                } else if t % 2 == 0 {
                    RUSTIC_A
                } else {
                    RUSTIC_B
                };
                g.set(x, GROUND_Y + t, z, b(blk));
            }
            g.set(x, GROUND_Y + zn.g1, z, b(TRIM));
            // entablature: architrave, frieze, cornice
            g.set(x, GROUND_Y + zn.e - 1, z, b(SMOOTH_QUARTZ));
            g.set(x, GROUND_Y + zn.e, z, b(WALL));
            let cornice = if z == zf {
                hung(SMOOTH_QUARTZ_STAIRS, Dir::N)
            } else {
                b(WALL)
            };
            g.set(x, GROUND_Y + zn.e + 1, z, cornice);
        }
        // balustrade between the columns, open in the middle bay
        if !COLUMNS.contains(&x) && !(115..=119).contains(&x) {
            g.set(x, GROUND_Y + zn.g1 + 1, zf, Part::Joined(DIORITE_WALL));
        }
    }
    for &x in &COLUMNS {
        g.set(x, GROUND_Y + zn.g1 + 1, zf, b(SMOOTH_QUARTZ));
        for t in zn.g1 + 2..zn.e - 2 {
            g.set(x, GROUND_Y + t, zf, b(QUARTZ_PILLAR));
        }
        g.set(x, GROUND_Y + zn.e - 2, zf, b(CHISELED_QUARTZ_BLOCK));
    }
}

fn model() -> Grid {
    let plan = plan();
    let mut g = Grid::default();
    for z in 0..NZ {
        for x in 0..NX {
            let Some(i) = idx(x, z) else { continue };
            let Some(zi) = plan.zone[i] else { continue };
            let zn = &ZONES[zi as usize];
            g.set(x, GROUND_Y - 1, z, b(PLINTH));
            if !plan.solid[i] {
                continue;
            }
            wall_column(&mut g, &plan, x, z, zn);
            roof_column(&mut g, &plan, x, z, zn);
        }
    }
    portico(&mut g, &ZONES[0]);
    g
}

/// Plain triangular pediment over the entablature, drawn straight into the world grid so its slope
/// is not resampled by the turn: plain tympanum under a calcite cornice cap, the
/// 4 m rise over 21 m resolved in half blocks (slabs).
fn pediment(world: &mut Grid, anchor: (f64, f64)) {
    let zn = &ZONES[0];
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    let mid = f64::from(PORCH_X0 + PORCH_X1 + 1) / 2.0;
    let half = f64::from(PORCH_X1 - PORCH_X0 + 1) / 2.0;
    let t0 = GROUND_Y + zn.e + 2;
    for z in 0..NZ + 80 {
        for x in 0..NX + 80 {
            let (dx, dz) = (f64::from(x) + 0.5 - anchor.0, f64::from(z) + 0.5 - anchor.1);
            let (u, v) = (c * dx + s * dz + PIVOT.0, -s * dx + c * dz + PIVOT.1);
            let (zb, zf) = (f64::from(PORCH_Z.0), f64::from(PORCH_Z.1 + 1));
            if u < f64::from(PORCH_X0) || u >= f64::from(PORCH_X1 + 1) || v < zb || v >= zf {
                continue;
            }
            let half_blocks = (2.0 * PEDIMENT_RISE * (1.0 - (u - mid).abs() / half)).round() as i32;
            let full = half_blocks / 2;
            // tympanum fill under the cap; the cap is a full block, plus a slab on odd steps
            for t in 0..full {
                world.set(x, t0 + t, z, b(WALL));
            }
            world.set(x, t0 + full, z, b(TRIM));
            if half_blocks % 2 == 1 {
                world.set(x, t0 + full + 1, z, Part::Slab(SMOOTH_QUARTZ_SLAB, false));
            }
        }
    }
}

pub fn build() -> PalettizedSchematic {
    let (mut world, anchor) = turn(&model(), TURN_DEG, PIVOT);
    pediment(&mut world, anchor);
    finish(&world)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchor_is_where_the_pivot_lands() {
        let (_, anchor) = turn(&model(), TURN_DEG, PIVOT);
        assert_eq!((anchor.0.round() as i32, anchor.1.round() as i32), ANCH);
    }
}
