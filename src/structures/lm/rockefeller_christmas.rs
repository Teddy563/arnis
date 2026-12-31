//! Rockefeller Center at Christmas (placed only with `--christmas on`): the sunken rink with its
//! lit edge, Paul Manship's gilded Prometheus and the fountain wall, the great tree, the flag
//! poles and the two rows of herald angels in the Channel Gardens. One block per metre, in the
//! frame of `rockefeller_30` (u to Fifth Avenue, v to 49th Street, turned 29 degrees). Places
//! from OpenStreetMap: the rink (way 66755319), Channel Gardens (way 159028631), the Prometheus
//! and tree nodes. Nothing is built west of u 20, where Rockefeller Plaza runs.

use super::kit::*;

const TURN_DEG: f64 = 29.0;
const PIVOT_UV: (f64, f64) = (48.0, -14.0);
const OU: i32 = 0;
const OV: i32 = 50;

pub const LAT: f64 = 40.758_641;
pub const LON: f64 = -73.978_422;
pub const ANCHOR_X: f64 = 27.0;
pub const ANCHOR_Z: f64 = 28.0;
/// The plaza is layer 5; the rink lies 5 m under it.
pub const GROUND_Y: i32 = 5;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
pub const SUPPRESS_HALF_X: f64 = 8.0;
pub const SUPPRESS_HALF_Z: f64 = 8.0;
pub const REACH_M: i32 = 90;
pub const HEIGHT: i32 = 32;
pub const OSM_IDS: &[(&str, u64)] = &[];

const G: i32 = GROUND_Y;
const WALL: Block = SMOOTH_SANDSTONE;
/// Pit: u range and v range, walls on the outer cells.
const PIT: (i32, i32, i32, i32) = (31, 63, -35, 6);
/// Ice, inclusive.
const ICE: (i32, i32, i32, i32) = (40, 57, -31, 3);
/// The tree's trunk.
const TREE_UV: (f64, f64) = (27.0, -14.0);
/// Layers of boughs above the plaza, and their radius at the foot.
const BOUGHS: (i32, i32) = (3, 23);
const RADIUS: f64 = 7.5;

fn put(g: &mut Grid, u: i32, y: i32, v: i32, block: Block) {
    g.set(u + OU, y, v + OV, b(block));
}

fn hash(a: i32, b: i32, c: i32) -> u32 {
    let mut h = (a as u32).wrapping_mul(0x9E37_79B1)
        ^ (b as u32).wrapping_mul(0x85EB_CA77)
        ^ (c as u32).wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^ (h >> 13)
}

fn pit(g: &mut Grid) {
    let (u0, u1, v0, v1) = PIT;
    for u in u0..=u1 {
        for v in v0..=v1 {
            let ice = (ICE.0..=ICE.1).contains(&u) && (ICE.2..=ICE.3).contains(&v);
            let lip = !ice
                && (ICE.0 - 1..=ICE.1 + 1).contains(&u)
                && (ICE.2 - 1..=ICE.3 + 1).contains(&v);
            put(
                g,
                u,
                0,
                v,
                if ice {
                    PACKED_ICE
                } else if lip {
                    GLOWSTONE
                } else if (u + v).rem_euclid(2) == 0 {
                    POLISHED_ANDESITE
                } else {
                    STONE_BRICKS
                },
            );
            // Rail round the ice, open toward the stairs.
            if lip && !(u == ICE.1 + 1 && (-17..=-11).contains(&v)) {
                g.set(u + OU, 1, v + OV, Part::Joined(SPRUCE_FENCE));
            }
            let outer = u == u0 || u == u1 || v == v0 || v == v1;
            let inner = !outer && (u == u0 + 1 || u == u1 - 1 || v == v0 + 1 || v == v1 - 1);
            let t = if u == u0 || u == u1 || u == u0 + 1 || u == u1 - 1 {
                v
            } else {
                u
            };
            let window = t.rem_euclid(5) >= 2;
            if outer {
                for y in 0..=G {
                    let lamp = window && (2..=3).contains(&y);
                    put(
                        g,
                        u,
                        y,
                        v,
                        if y == G {
                            QUARTZ_BLOCK
                        } else if lamp {
                            GLOWSTONE
                        } else {
                            WALL
                        },
                    );
                }
                // Parapet with a lantern on every fifth post.
                g.set(u + OU, G + 1, v + OV, Part::Joined(SPRUCE_FENCE));
                if (u + v).rem_euclid(5) == 0 {
                    put(g, u, G + 2, v, LANTERN);
                }
            } else if inner {
                // Shop windows of the concourse, with piers and a lintel.
                for y in 1..G {
                    let block = if window && y < 4 {
                        ORANGE_STAINED_GLASS
                    } else {
                        WALL
                    };
                    put(g, u, y, v, block);
                }
                put(g, u, G, v, SMOOTH_QUARTZ);
            }
        }
    }
    // Stairs down from the Channel Gardens.
    for i in 0..5 {
        for v in -17..=-11 {
            let u = u1 - 1 - i;
            for y in 1..G - i {
                put(g, u, y, v, STONE_BRICKS);
            }
            g.set(
                u + OU,
                G - i,
                v + OV,
                stair(SMOOTH_SANDSTONE_STAIRS, Dir::E),
            );
            for y in G - i + 1..=G + 2 {
                g.clear(u + OU, y, v + OV);
            }
        }
    }
    // A few skaters.
    for (u, v, coat) in [
        (45, -24, RED_WOOL),
        (50, -18, BLUE_WOOL),
        (46, -6, LIME_WOOL),
        (53, -27, YELLOW_WOOL),
        (52, -3, WHITE_WOOL),
        (44, -15, CYAN_CONCRETE),
    ] {
        put(g, u, 1, v, BLACK_WOOL);
        put(g, u, 2, v, coat);
        put(g, u, 3, v, WHITE_TERRACOTTA);
    }
}

/// The fountain wall against the west side of the pit, its basin, the zodiac ring and Prometheus.
fn prometheus(g: &mut Grid) {
    const VC: i32 = -14;
    for v in VC - 10..=VC + 10 {
        for y in 1..=G {
            put(g, 31, y, v, POLISHED_BLACKSTONE);
            put(
                g,
                32,
                y,
                v,
                if y == G - 1 {
                    GOLD_BLOCK
                } else {
                    POLISHED_BLACKSTONE
                },
            );
        }
        put(g, 32, G, v, QUARTZ_BLOCK);
        // Basin with its rim, lamps under the water.
        for u in 33..=38 {
            let rim = u == 38 || (v - VC).abs() == 10;
            if rim {
                put(g, u, 1, v, POLISHED_GRANITE);
            } else {
                put(g, u, 1, v, WATER);
                if u == 37 && v.rem_euclid(3) == 0 {
                    put(g, u, 0, v, SEA_LANTERN);
                }
            }
        }
        // Jets before the wall.
        if (v - VC).abs() >= 7 && (v - VC).abs() <= 9 && v % 2 == 0 {
            for y in 2..=3 {
                put(g, 34, y, v, WHITE_STAINED_GLASS);
            }
        }
    }
    // The ring, standing in the basin behind the figure.
    for dv in -5i32..=5 {
        for y in 0..=11 {
            let d = f64::from(dv).hypot(f64::from(y - 5));
            if (4.3..=5.4).contains(&d) {
                // Bronze with the gilded zodiac signs.
                put(
                    g,
                    33,
                    y,
                    VC + dv,
                    if (dv + y).rem_euclid(4) == 0 {
                        GOLD_BLOCK
                    } else {
                        POLISHED_BLACKSTONE_BRICKS
                    },
                );
            }
        }
    }
    // The mountain under him.
    for u in 34..=36 {
        for dv in -3i32..=3 {
            for y in 1..=(3 - dv.abs().max(1) + 1) {
                put(g, u, y, VC + dv, BROWN_TERRACOTTA);
            }
        }
    }
    // Prometheus flying, head to the north, the fire held up in his right hand.
    let body: &[(i32, i32)] = &[
        (6, 3),
        (5, 3),
        (4, 3),
        (4, 4),
        (3, 4),
        (2, 4),
        (2, 5),
        (1, 4),
        (1, 5),
        (0, 4),
        (0, 5),
        (-1, 5),
        (-1, 6),
        (-2, 5),
        (-2, 6),
        (-3, 7),
        (-3, 8),
        (-4, 7),
        // legs, arms and the cloth
        (5, 2),
        (4, 2),
        (1, 3),
        (0, 3),
        (-2, 4),
        (2, 6),
        (3, 6),
        (-3, 6),
        (-4, 6),
        (-5, 8),
        (-5, 9),
    ];
    for &(dv, y) in body {
        for u in 34..=35 {
            put(g, u, y, VC + dv, GOLD_BLOCK);
        }
    }
    // Flood lamps in the basin, on the gilding.
    for dv in [-6, -2, 2, 6] {
        put(g, 37, 1, VC + dv, GLOWSTONE);
    }
    for (dv, y) in [(-5, 10), (-6, 10), (-5, 11)] {
        put(g, 35, y, VC + dv, SHROOMLIGHT);
    }
}

/// Flag poles, drawn after the turn so the cloth stays joined: (u, v, foot, colour).
fn poles() -> Vec<(i32, i32, i32, Block)> {
    const COLOURS: [Block; 5] = [RED_WOOL, BLUE_WOOL, GREEN_WOOL, YELLOW_WOOL, CYAN_CONCRETE];
    let rink = [37, 45, 53, 60]
        .into_iter()
        .flat_map(|u| [(u, PIT.2), (u, PIT.3)]);
    let mut out: Vec<_> = rink
        .enumerate()
        .map(|(i, (u, v))| (u, v, G + 1, COLOURS[i % 5]))
        .collect();
    out.extend([
        (69, -18, G + 1, RED_WOOL),
        (69, -10, G + 1, GREEN_WOOL),
        (125, -18, G + 1, BLUE_WOOL),
        (125, -10, G + 1, RED_WOOL),
    ]);
    out
}

fn pole(g: &mut Grid, x: i32, z: i32, foot: i32, colour: Block) {
    for y in foot..=foot + 7 {
        g.set(x, y, z, Part::Joined(SPRUCE_FENCE));
    }
    g.set(x, foot + 8, z, b(GOLD_BLOCK));
    for d in 1..=3 {
        for y in foot + 5..=foot + 7 {
            g.set(x + d, y, z, b(if d == 2 { WHITE_WOOL } else { colour }));
        }
    }
}

/// A herald angel of wire and light raising a long trumpet toward the middle walk.
fn angel(g: &mut Grid, u: i32, v: i32, toward: i32) {
    let foot = G + 1;
    for du in -1..=1 {
        for dv in -1..=1 {
            put(g, u + du, foot, v + dv, QUARTZ_BLOCK);
        }
    }
    // Robe, waist, breast, head with a halo.
    for (du, dv) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] {
        put(g, u + du, foot + 1, v + dv, SEA_LANTERN);
        put(g, u + du, foot + 2, v + dv, WHITE_STAINED_GLASS);
    }
    for y in 3..=5 {
        put(g, u, foot + y, v, SEA_LANTERN);
    }
    put(g, u, foot + 6, v, GLOWSTONE);
    put(g, u, foot + 7, v, GOLD_BLOCK);
    // Wings, spread along the walk.
    for (du, y) in [(1, 4), (1, 5), (2, 5), (2, 6), (2, 7)] {
        put(g, u + du, foot + y, v, WHITE_STAINED_GLASS);
        put(g, u - du, foot + y, v, WHITE_STAINED_GLASS);
    }
    // Trumpet.
    for (dv, y) in [(1, 5), (1, 6), (2, 6), (2, 7), (3, 7), (3, 8)] {
        put(g, u, foot + y, v + toward * dv, GOLD_BLOCK);
    }
}

fn gardens(g: &mut Grid) {
    // The walk, which also carries everything that stands on it.
    for u in 68..=126 {
        for v in -18..=-10 {
            let edge = v == -18 || v == -10;
            put(
                g,
                u,
                G,
                v,
                if edge {
                    QUARTZ_BLOCK
                } else {
                    POLISHED_ANDESITE
                },
            );
        }
    }
    for u in [74, 88, 102, 116] {
        angel(g, u, -19 + 1, 1);
        angel(g, u, -10, -1);
    }
    // Clipped firs with lights down the middle of the walk.
    for u in [81, 95, 109, 122] {
        for du in -1i32..=1 {
            for dv in -1i32..=1 {
                put(
                    g,
                    u + du,
                    G + 1,
                    -14 + dv,
                    if du == 0 && dv == 0 {
                        SPRUCE_LOG
                    } else {
                        SPRUCE_LEAVES
                    },
                );
            }
        }
        for y in 2..=4 {
            put(
                g,
                u,
                G + y,
                -14,
                if y == 3 { SPRUCE_LOG } else { SPRUCE_LEAVES },
            );
        }
        for (du, dv) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            put(
                g,
                u + du,
                G + 2,
                -14 + dv,
                if du == 0 { GLOWSTONE } else { SPRUCE_LEAVES },
            );
        }
        put(g, u, G + 5, -14, SEA_LANTERN);
    }
}

/// The tree, drawn after the turn about its trunk at world cell (cx, cz) so that it stays round.
fn tree(g: &mut Grid, cx: i32, cz: i32) {
    for y in G..G + BOUGHS.0 + BOUGHS.1 {
        for dx in -1..=1 {
            for dz in -1..=1 {
                g.set(cx + dx, y, cz + dz, b(SPRUCE_LOG));
            }
        }
    }
    for i in 0..BOUGHS.1 {
        let y = G + BOUGHS.0 + i;
        let t = f64::from(i) / f64::from(BOUGHS.1);
        // Tiers of three layers, each widest at its foot.
        let droop = [1.0, 0.9, 0.8][(i % 3) as usize];
        let reach = (RADIUS * (1.0 - t) + 0.8) * droop + 0.3;
        let n = reach.ceil() as i32;
        for dx in -n..=n {
            for dz in -n..=n {
                let d = f64::from(dx).hypot(f64::from(dz));
                if d > reach {
                    continue;
                }
                let outer = d > reach - 1.3;
                let h = hash(dx, y, dz) % 100;
                let block = if !outer {
                    if dx.abs() <= 1 && dz.abs() <= 1 {
                        continue;
                    }
                    SPRUCE_LEAVES
                } else {
                    match h {
                        0..=7 => GLOWSTONE,
                        8..=11 => SHROOMLIGHT,
                        12..=15 => SEA_LANTERN,
                        16..=19 => REDSTONE_BLOCK,
                        20..=22 => BLUE_CONCRETE,
                        23..=25 => GOLD_BLOCK,
                        _ => SPRUCE_LEAVES,
                    }
                };
                g.set(cx + dx, y, cz + dz, b(block));
            }
        }
    }
    let top = G + BOUGHS.0 + BOUGHS.1;
    g.set(cx, top, cz, b(SPRUCE_LEAVES));
    // The star, its arms in the plane that faces the plaza (turned 29 degrees from north-south).
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    let mid = top + 3;
    g.set(cx, top + 1, cz, b(GOLD_BLOCK));
    for a in -2i32..=2 {
        for y in -2i32..=2 {
            if a != 0 && y != 0 && (a.abs() != 1 || y.abs() != 1) {
                continue;
            }
            // Fill the step of the turned arm so it stays joined.
            let (x0, z0) = (
                (-s * f64::from(a)).round() as i32,
                (c * f64::from(a)).round() as i32,
            );
            let block = if a == 0 && y == 0 {
                SEA_LANTERN
            } else {
                GLOWSTONE
            };
            g.set(cx + x0, mid + y, cz + z0, b(block));
            if a.abs() == 2 {
                g.set(cx + x0, mid + y, cz + z0 - a.signum(), b(block));
            }
        }
    }
}

fn square() -> Grid {
    let mut g = Grid::default();
    pit(&mut g);
    prometheus(&mut g);
    gardens(&mut g);
    g
}

fn turned() -> (Grid, (f64, f64)) {
    let pivot = (PIVOT_UV.0 + f64::from(OU), PIVOT_UV.1 + f64::from(OV));
    let (mut world, anchor) = turn(&square(), TURN_DEG, pivot);
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    let (du, dv) = (TREE_UV.0 - PIVOT_UV.0, TREE_UV.1 - PIVOT_UV.1);
    let cx = (anchor.0 + c * du - s * dv).floor() as i32;
    let cz = (anchor.1 + s * du + c * dv).floor() as i32;
    tree(&mut world, cx, cz);
    for (u, v, foot, colour) in poles() {
        let (du, dv) = (
            f64::from(u) + 0.5 - PIVOT_UV.0,
            f64::from(v) + 0.5 - PIVOT_UV.1,
        );
        let (x, z) = (
            (anchor.0 + c * du - s * dv).floor() as i32,
            (anchor.1 + s * du + c * dv).floor() as i32,
        );
        // The turned parapet may round to the next cell: stand the pole on it.
        let held = (-1..=1).flat_map(|dx| (-1..=1).map(move |dz| (x + dx, z + dz)));
        let (x, z) = held
            .into_iter()
            .find(|&(x, z)| world.get(x, foot - 1, z).is_some())
            .unwrap_or((x, z));
        pole(&mut world, x, z, foot, colour);
    }
    tie_small(&mut world, G, 40);
    drop_floating(&mut world, G, 6);
    (world, anchor)
}

pub fn build() -> PalettizedSchematic {
    let (world, anchor) = turned();
    debug_assert_eq!(anchor, (ANCHOR_X, ANCHOR_Z), "update ANCHOR_X/Z");
    finish(&world)
}
