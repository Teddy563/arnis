//! 30 Rockefeller Plaza (Q680614) at one block per metre, x east, y up, z south.
//!
//! The RCA (later GE, Comcast) Building, Raymond Hood and others, 1933: 260 m (259 m to the
//! Top of the Rock deck, Wikipedia), a thin limestone slab with stepped setbacks, unbroken
//! vertical piers, window strips with dark spandrels. The stepped plan is the OpenStreetMap
//! building:part polygons (relation 2100681), in the frame turned 29 degrees about the building:
//! u runs east-southeast to the plaza, v south-southwest to 49th Street, in metres from
//! 40.75874 N 73.97900 W. The entrance is on the east (plaza) face.

use super::kit::*;

const TURN_DEG: f64 = 29.0;
/// Frame point (u, v) pinned to `LAT`, `LON`.
const PIVOT_UV: (f64, f64) = (-70.0, -14.5);
const OU: i32 = 160;
const OV: i32 = 55;

pub const LAT: f64 = 40.759_159;
pub const LON: f64 = -73.979_643;
pub const ANCHOR_X: f64 = 85.0;
pub const ANCHOR_Z: f64 = 61.0;
pub const GROUND_Y: i32 = 0;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
pub const SUPPRESS_HALF_X: f64 = 40.0;
pub const SUPPRESS_HALF_Z: f64 = 25.0;
pub const REACH_M: i32 = 105;
pub const HEIGHT: i32 = 266;
pub const OSM_IDS: &[(&str, u64)] = &[
    ("relation", 2_100_681),
    ("way", 487_519_790),
    ("way", 771_918_436),
    ("way", 145_341_256),
    ("way", 145_341_259),
    ("way", 145_341_264),
    ("way", 145_341_265),
    ("way", 145_341_266),
    ("way", 145_341_268),
    ("way", 145_341_275),
    ("way", 145_341_276),
    ("way", 145_341_279),
    ("way", 145_341_282),
    ("way", 145_341_286),
    ("way", 145_341_288),
    ("way", 145_341_294),
];

const STONE: Block = SMOOTH_SANDSTONE;
const TRIM: Block = QUARTZ_BLOCK;
/// Warm ivory that stays warm in blue dusk, with a vertical grain.
const PIER: Block = BONE_BLOCK;
const SPANDREL: Block = POLISHED_DEEPSLATE;
const GLASS: Block = GRAY_STAINED_GLASS;

type Ring = &'static [(f64, f64)];

/// Plan of each height in metres; a cell takes the highest ring over it.
const TIERS: &[(i32, Ring)] = &[
    (
        10,
        &[
            (-132.2, 13.6),
            (8.9, 14.8),
            (8.7, 2.3),
            (10.6, 2.3),
            (10.7, -30.0),
            (8.8, -30.0),
            (8.9, -42.8),
            (-131.0, -43.8),
            (-131.2, -37.1),
            (-152.1, -37.1),
            (-152.1, 9.1),
            (-132.3, 9.2),
        ],
    ),
    (
        20,
        &[
            (-126.4, -38.7),
            (-126.5, 9.2),
            (-54.2, 9.8),
            (-4.3, 10.2),
            (-4.4, 1.9),
            (-28.7, 1.8),
            (-72.2, 1.8),
            (-72.2, -4.2),
            (-89.7, -4.2),
            (-89.7, -23.5),
            (-72.2, -23.5),
            (-72.2, -29.4),
            (-4.4, -29.4),
            (-4.4, -38.5),
        ],
    ),
    (
        40,
        &[
            (-126.4, -38.7),
            (-126.5, 9.2),
            (-54.2, 9.8),
            (-28.8, 10.0),
            (-28.7, 1.8),
            (-72.2, 1.8),
            (-72.2, -4.2),
            (-89.7, -4.2),
            (-89.7, -23.5),
            (-72.2, -23.5),
            (-72.2, -29.4),
            (-28.7, -29.4),
            (-28.7, -38.5),
        ],
    ),
    // West annex on Sixth Avenue (way 145341294).
    (
        70,
        &[
            (-152.1, -37.1),
            (-131.2, -37.1),
            (-131.2, -38.7),
            (-126.4, -38.7),
            (-126.5, 9.2),
            (-152.1, 9.1),
        ],
    ),
    (
        125,
        &[
            (-89.7, -4.2),
            (-72.2, -4.2),
            (-72.2, 1.8),
            (-4.4, 1.9),
            (1.3, 1.8),
            (1.3, -4.2),
            (10.6, -4.2),
            (10.7, -23.4),
            (1.3, -23.4),
            (1.3, -29.4),
            (-72.2, -29.4),
            (-72.2, -23.5),
            (-89.7, -23.5),
        ],
    ),
    (
        133,
        &[
            (-4.4, 1.9),
            (-4.4, -4.2),
            (10.6, -4.2),
            (10.7, -23.4),
            (-4.4, -23.4),
            (-4.4, -29.4),
            (-72.2, -29.4),
            (-72.2, -23.5),
            (-89.7, -23.5),
            (-89.7, -4.2),
            (-72.2, -4.2),
            (-72.2, 1.8),
        ],
    ),
    (
        190,
        &[
            (-28.7, 1.8),
            (-11.4, 1.9),
            (-11.4, -4.2),
            (8.2, -4.1),
            (8.2, -23.4),
            (-11.5, -23.4),
            (-11.6, -29.4),
            (-72.2, -29.4),
            (-72.2, -23.5),
            (-89.7, -23.5),
            (-89.7, -4.2),
            (-72.2, -4.2),
            (-72.2, 1.8),
        ],
    ),
    (
        235,
        &[
            (-4.4, -23.4),
            (-19.6, -23.4),
            (-19.6, -29.4),
            (-72.2, -29.4),
            (-72.2, -23.5),
            (-89.7, -23.5),
            (-89.7, -4.2),
            (-72.2, -4.2),
            (-72.2, 1.8),
            (-19.8, 1.8),
            (-19.7, -4.2),
            (5.9, -4.2),
            (5.9, -23.4),
        ],
    ),
    (
        256,
        &[(-69.1, -4.2), (-69.1, -23.5), (1.3, -23.4), (1.3, -4.2)],
    ),
];

fn inside(ring: Ring, u: f64, v: f64) -> bool {
    let mut odd = false;
    for i in 0..ring.len() {
        let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
        if (a.1 > v) != (b.1 > v) && u < a.0 + (v - a.1) / (b.1 - a.1) * (b.0 - a.0) {
            odd = !odd;
        }
    }
    odd
}

/// Height over the frame cell (u, v), 0 outside the building.
fn height(u: i32, v: i32) -> i32 {
    let (cu, cv) = (f64::from(u) + 0.5, f64::from(v) + 0.5);
    TIERS
        .iter()
        .filter(|(_, r)| inside(r, cu, cv))
        .map(|&(h, _)| h)
        .max()
        .unwrap_or(0)
}

fn hash(a: i32, b: i32, c: i32) -> u32 {
    let mut h = (a as u32).wrapping_mul(0x9E37_79B1)
        ^ (b as u32).wrapping_mul(0x85EB_CA77)
        ^ (c as u32).wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^ (h >> 13)
}

fn put(g: &mut Grid, u: i32, y: i32, v: i32, block: Block) {
    g.set(u + OU, y, v + OV, b(block));
}

/// Piers 2 m wide every 5 m.
fn is_pier(t: i32) -> bool {
    t.rem_euclid(5) < 2
}

fn facade(g: &mut Grid, h: &dyn Fn(i32, i32) -> i32, u: i32, v: i32) {
    let top = h(u, v);
    for y in 0..top {
        let open = |du: i32, dv: i32| h(u + du, v + dv) <= y;
        // Depth behind the face, and whether the face looks along v (north or south).
        let found = (1..=3).find_map(|d| {
            let ns = open(0, d) || open(0, -d);
            let ew = open(d, 0) || open(-d, 0);
            (ns || ew).then_some((d, ns, ew))
        });
        let roof = y == top - 1;
        if roof {
            let edge = matches!(found, Some((1, _, _)));
            put(g, u, y, v, if edge { TRIM } else { STONE });
            continue;
        }
        let Some((depth, ns, ew)) = found else {
            continue;
        };
        let t = if ns { u } else { v };
        let corner = ns && ew;
        if y == 0 {
            put(g, u, y, v, POLISHED_BLACKSTONE);
        } else if corner || is_pier(t) || y >= top - 4 {
            // Pier, quoin or the parapet band.
            put(g, u, y, v, PIER);
        } else if y == 8 {
            // Belt course over the shop floors.
            put(g, u, y, v, TRIM);
        } else {
            let spandrel = if y < 8 { y == 7 } else { y % 4 == 0 };
            match depth {
                1 => {
                    // The reveal: open, so the piers stand proud; a sill closes its foot.
                    if y == 9 {
                        put(g, u, y, v, TRIM);
                    }
                }
                2 => put(g, u, y, v, if spandrel { SPANDREL } else { GLASS }),
                _ => {
                    if spandrel {
                        put(g, u, y, v, STONE);
                    } else if y < 8 {
                        if y == 1 && t.rem_euclid(5) == 3 {
                            put(g, u, y, v, SEA_LANTERN);
                        }
                    } else if y % 4 == 1 && hash(u, v, y) % 100 < 30 {
                        put(g, u, y, v, GLOWSTONE);
                    }
                }
            }
        }
    }
}

/// Finials on the pier heads of every setback and lamps on the ledges under the higher walls.
fn crown(g: &mut Grid, h: &dyn Fn(i32, i32) -> i32, u: i32, v: i32) {
    let top = h(u, v);
    if top < 40 {
        return;
    }
    let low = |du: i32, dv: i32| h(u + du, v + dv) < top;
    let ns = low(0, 1) || low(0, -1);
    let ew = low(1, 0) || low(-1, 0);
    if ns || ew {
        let t = if ns { u } else { v };
        if (ns && ew) || is_pier(t) {
            put(g, u, top, v, PIER);
            put(g, u, top + 1, v, PIER);
            if t.rem_euclid(5) == 0 || (ns && ew) {
                put(g, u, top + 2, v, TRIM);
            }
        } else if top == 256 {
            // Glass guard of the observation deck.
            put(g, u, top, v, LIGHT_BLUE_STAINED_GLASS);
            put(g, u, top + 1, v, LIGHT_BLUE_STAINED_GLASS);
        }
        return;
    }
    // Up-lights at the foot of a wall that rises from this ledge.
    let under = [(2, 0), (-2, 0), (0, 2), (0, -2)]
        .iter()
        .any(|&(du, dv)| h(u + du, v + dv) >= top + 8);
    if under && (u + v).rem_euclid(5) == 0 {
        put(g, u, top - 1, v, GLOWSTONE);
    }
}

/// The house on the deck with the lift heads, set back from the guard.
fn deck_house(g: &mut Grid) {
    for (u0, u1, v0, v1, y1) in [(-52, -12, -18, -10, 262), (-40, -26, -16, -12, 265)] {
        for u in u0..=u1 {
            for v in v0..=v1 {
                let edge = u == u0 || u == u1 || v == v0 || v == v1;
                for y in 256..=y1 {
                    let block = if y == y1 {
                        TRIM
                    } else if !edge {
                        continue;
                    } else if (y == 258 || y == 259) && !is_pier(u + v) {
                        GLASS
                    } else {
                        STONE
                    };
                    put(g, u, y, v, block);
                }
                if !edge && (u + v).rem_euclid(4) == 0 && u < u1 - 1 && v < v1 - 1 {
                    put(g, u, y1 - 1, v, SEA_LANTERN);
                }
            }
        }
    }
}

/// The plaza entrance on the east face: three tall doorways, the gilded relief over them and a
/// lit canopy.
fn entrance(g: &mut Grid, h: &dyn Fn(i32, i32) -> i32) {
    for v in -22..=-6 {
        // The front cell of this row.
        let Some(u) = (-10..=12).rev().find(|&u| h(u, v) > 0) else {
            continue;
        };
        let k = v + 22; // 0..=16
        let jamb = k % 6 == 0 || k == 16;
        for y in 1..=15 {
            let (a, b2) = if jamb {
                (if y == 15 { TRIM } else { PIER }, None)
            } else if y <= 5 {
                (AIR, Some(if y == 5 { GOLD_BLOCK } else { GLASS }))
            } else if y == 7 {
                (GOLD_BLOCK, None)
            } else if (9..=13).contains(&y) {
                // Wisdom: a gilded figure with spread rays over the middle door.
                let (dk, dy) = ((k - 8).abs(), y - 11);
                let gold =
                    (dk <= 1 && dy <= 2) || (dy == dk - 3 && dk <= 5) || (dk % 6 == 3 && dy == 0);
                (if gold { GOLD_BLOCK } else { TRIM }, None)
            } else {
                (TRIM, None)
            };
            match b2 {
                Some(inner) => {
                    g.clear(u + OU, y, v + OV);
                    put(g, u - 1, y, v, inner);
                    put(
                        g,
                        u - 2,
                        y,
                        v,
                        if y == 1 && k % 6 == 3 {
                            SEA_LANTERN
                        } else {
                            STONE
                        },
                    );
                }
                None => put(g, u, y, v, a),
            }
        }
        // Canopy.
        put(
            g,
            u + 1,
            6,
            v,
            if k % 2 == 1 { GLOWSTONE } else { GOLD_BLOCK },
        );
        // Lamps on the canopy that light the relief.
        if k % 4 == 2 {
            put(g, u + 1, 7, v, LANTERN);
        }
    }
}

fn square() -> Grid {
    let mut g = Grid::default();
    let (u0, u1, v0, v1) = (-156, 16, -48, 20);
    let w = (u1 - u0 + 1) as usize;
    let map: Vec<i32> = (v0..=v1)
        .flat_map(|v| (u0..=u1).map(move |u| height(u, v)))
        .collect();
    let h = move |u: i32, v: i32| {
        if u < u0 || u > u1 || v < v0 || v > v1 {
            0
        } else {
            map[(v - v0) as usize * w + (u - u0) as usize]
        }
    };
    for u in u0..=u1 {
        for v in v0..=v1 {
            facade(&mut g, &h, u, v);
            crown(&mut g, &h, u, v);
        }
    }
    deck_house(&mut g);
    entrance(&mut g, &h);
    g
}

fn turned() -> (Grid, (f64, f64)) {
    let pivot = (PIVOT_UV.0 + f64::from(OU), PIVOT_UV.1 + f64::from(OV));
    let (mut world, anchor) = turn(&square(), TURN_DEG, pivot);
    // The turn leaves one-cell posts diagonal.
    tie_small(&mut world, 0, 12);
    drop_floating(&mut world, 0, 12);
    (world, anchor)
}

pub fn build() -> PalettizedSchematic {
    let (world, anchor) = turned();
    debug_assert_eq!(anchor, (ANCHOR_X, ANCHOR_Z), "update ANCHOR_X/Z");
    finish(&world)
}
