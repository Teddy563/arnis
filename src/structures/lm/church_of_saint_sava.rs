//! Church of Saint Sava (Belgrade) (Q330385) at one block per metre, x east, y up, z south.

use super::kit::*;

pub const LAT: f64 = 44.79804;
pub const LON: f64 = 20.46918;
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 1150700475),
    ("way", 1150667354),
    ("way", 629587848),
    ("way", 629587847),
    ("way", 629585691),
    ("way", 1150700476),
    ("way", 1150667352),
];
pub const ANCHOR_X: f64 = 46.0;
pub const ANCHOR_Z: f64 = 41.0;
pub const GROUND_Y: i32 = 0;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 1;
pub const SUPPRESS_HALF_X: f64 = 48.0;
pub const SUPPRESS_HALF_Z: f64 = 44.0;
pub const REACH_M: i32 = 6;
pub const HEIGHT: i32 = 79;

use std::collections::HashMap;

// Local frame: origin = dome centre; +x toward the altar (east), +z south. Offset so all cells >= 0.
const OX: i32 = 50;
const OZ: i32 = 46;
const WALL: Block = QUARTZ_BLOCK;
const TRIM: Block = POLISHED_GRANITE;
const ROOF: Block = WAXED_OXIDIZED_COPPER;
const GLASS: Block = BLACK_STAINED_GLASS;
const GOLD: Block = GOLD_BLOCK;
const STONE: Block = SMOOTH_STONE;
const DOME_R: f64 = 17.5;

/// One plan cell: top surface in half blocks, wall top (eave), roof block, part kind.
#[derive(Clone, Copy)]
struct Cell {
    y2: i32,
    eave: i32,
    roof: Block,
    kind: u8,
}

const ARM: u8 = 1;
const TOWER: u8 = 2;
const PORCH: u8 = 3;
const PORTAL: u8 = 4;
const APSE: u8 = 5;
const SQUARE: u8 = 6;

fn put(m: &mut HashMap<(i32, i32), Cell>, x: i32, z: i32, c: Cell) {
    if m.get(&(x, z)).is_none_or(|o| o.y2 < c.y2) {
        m.insert((x, z), c);
    }
}

/// The church as a height field (Greek cross, central square, 4 corner towers, narthexes, apse).
fn plan() -> HashMap<(i32, i32), Cell> {
    let mut m = HashMap::new();
    // central square 50 x 50, flat terrace at y 41 under the drum
    for x in -25..=24 {
        for z in -25..=24 {
            put(
                &mut m,
                x,
                z,
                Cell {
                    y2: 82,
                    eave: 41,
                    roof: WALL,
                    kind: SQUARE,
                },
            );
        }
    }
    // E-W arm (34 wide, x -31..38) and N-S arm (x -17..16, z -28..27): gable roofs, eave 30, ridge 38
    for x in -31..=38 {
        for z in -17..=16 {
            let d = (16.5 - (f64::from(z) + 0.5).abs()) as i32;
            put(
                &mut m,
                x,
                z,
                Cell {
                    y2: 60 + d.min(16),
                    eave: 30,
                    roof: ROOF,
                    kind: ARM,
                },
            );
        }
    }
    for z in -28..=27 {
        for x in -17..=16 {
            let d = (16.5 - (f64::from(x) + 0.5).abs()) as i32;
            put(
                &mut m,
                x,
                z,
                Cell {
                    y2: 60 + d.min(16),
                    eave: 30,
                    roof: ROOF,
                    kind: ARM,
                },
            );
        }
    }
    // narthexes W, N, S (9 m deep, 32 wide, flat roof y 14) and the west portal (16 wide, y 16)
    for z in -16..=15 {
        for x in -40..=-32 {
            put(
                &mut m,
                x,
                z,
                Cell {
                    y2: 28,
                    eave: 14,
                    roof: WALL,
                    kind: PORCH,
                },
            );
        }
        for x in -43..=-41 {
            if (-8..=7).contains(&z) {
                put(
                    &mut m,
                    x,
                    z,
                    Cell {
                        y2: 32,
                        eave: 16,
                        roof: WALL,
                        kind: PORTAL,
                    },
                );
            }
        }
    }
    for x in -16..=15 {
        for z in (-37..=-29).chain(28..=36) {
            put(
                &mut m,
                x,
                z,
                Cell {
                    y2: 28,
                    eave: 14,
                    roof: WALL,
                    kind: PORCH,
                },
            );
        }
    }
    // four bell towers 11 x 11, walls to 44, stepped copper cap to 49 (est.)
    for (cx, cz) in [(22.5, 22.5), (22.5, -22.5), (-22.5, 22.5), (-22.5, -22.5)] {
        for x in -30..=30 {
            for z in -30..=30 {
                let c = (f64::from(x) + 0.5 - cx)
                    .abs()
                    .max((f64::from(z) + 0.5 - cz).abs());
                if c <= 5.5 {
                    let t = 44 + (5.5 - c) as i32;
                    put(
                        &mut m,
                        x,
                        z,
                        Cell {
                            y2: 2 * t,
                            eave: 44,
                            roof: ROOF,
                            kind: TOWER,
                        },
                    );
                }
            }
        }
    }
    // altar apse: half-ellipsoid semi-dome, 9.4 deep x 34 wide, rim 22, top 33
    for x in 38..=48 {
        for z in -18..=17 {
            let (u, w) = (
                (f64::from(x) + 0.5 - 38.0) / 9.4,
                (f64::from(z) + 0.5) / 17.2,
            );
            let r2 = u * u + w * w;
            if r2 < 1.0 {
                put(
                    &mut m,
                    x,
                    z,
                    Cell {
                        y2: (2.0 * (22.0 + 11.0 * (1.0 - r2).sqrt())).round() as i32,
                        eave: 22,
                        roof: ROOF,
                        kind: APSE,
                    },
                );
            }
        }
    }
    m
}

/// Whether the wall cell at (x, z) of kind k gets a dark window bay at height y.
fn window(k: u8, along: i32, y: i32) -> bool {
    match k {
        ARM => along.rem_euclid(9) >= 3 && along.rem_euclid(9) <= 5 && (14..=24).contains(&y),
        TOWER => along.rem_euclid(11) >= 4 && along.rem_euclid(11) <= 6 && (34..=42).contains(&y),
        PORCH => along.rem_euclid(6) >= 2 && along.rem_euclid(6) <= 3 && (4..=9).contains(&y),
        APSE => along.rem_euclid(7) >= 2 && along.rem_euclid(7) <= 4 && (9..=17).contains(&y),
        _ => false,
    }
}

fn body(g: &mut Grid) {
    let m = plan();
    let n4 = [(1, 0), (-1, 0), (0, 1), (0, -1)];
    for (&(x, z), c) in &m {
        let (gx, gz) = (OX + x, OZ + z);
        g.set(gx, 0, gz, b(STONE));
        let ext: Vec<bool> = n4
            .iter()
            .map(|&(dx, dz)| !m.contains_key(&(x + dx, z + dz)))
            .collect();
        let exterior = ext.iter().any(|&e| e);
        let lo = n4
            .iter()
            .map(|&(dx, dz)| {
                m.get(&(x + dx, z + dz))
                    .map_or(1, |n| (n.y2 / 2 - 1).max(1))
            })
            .min()
            .unwrap();
        let full = c.y2 / 2;
        let odd = c.y2 % 2 == 1;
        let top = if odd { full } else { full - 1 };
        // along-wall coordinate for window bays (skip corner cells)
        let along = match (ext[0] || ext[1], ext[2] || ext[3]) {
            (true, false) => Some(z),
            (false, true) => Some(x),
            _ => None,
        };
        for y in lo.min(top)..=top {
            let part = if y == top {
                if odd {
                    Part::Slab(c.roof, false)
                } else {
                    b(c.roof)
                }
            } else if exterior && y == c.eave - 1 && c.eave >= 22 {
                b(TRIM)
            } else if exterior || y < c.eave {
                b(WALL)
            } else {
                b(c.roof)
            };
            let part = match (part, along) {
                (Part::Block(WALL), Some(a))
                    if exterior && y < c.eave - 1 && window(c.kind, a, y) =>
                {
                    b(GLASS)
                }
                (p, _) => p,
            };
            g.set(gx, y, gz, part);
        }
        // west portal: tall dark arch
        if c.kind == PORTAL && x == -43 && (-4..=3).contains(&z) {
            for y in 1..=12 {
                g.set(gx, y, gz, b(GLASS));
            }
        }
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    body(&mut g);
    let (mut w, (ax, az)) = turn(&g, -9.4, (OX as f64, OZ as f64));
    // drum, dome, lantern, cross: profiles of revolution about the turned dome centre
    let (px, pz) = (ax.floor() as i32, az.floor() as i32);
    let rr = DOME_R.ceil() as i32 + 2;
    for x in px - rr..=px + rr {
        for z in pz - rr..=pz + rr {
            let (dx, dz) = (f64::from(x) + 0.5 - ax, f64::from(z) + 0.5 - az);
            let d = dx.hypot(dz);
            let ang = (dz.atan2(dx) / std::f64::consts::TAU).rem_euclid(1.0);
            // red granite cornice ring at the foot of the drum
            if d <= DOME_R + 1.0 && d > DOME_R {
                w.set(x, 41, z, b(TRIM));
            }
            // drum y 41..49: wall ring 2 thick, 16 dark windows
            for y in 41..=49 {
                if d <= DOME_R && d > DOME_R - 2.0 {
                    let win = (44..=47).contains(&y)
                        && (ang * 16.0).fract() > 0.3
                        && (ang * 16.0).fract() < 0.7;
                    w.set(x, y, z, b(if win { GLASS } else { WALL }));
                }
            }
            // dome shell above y 50: sphere r 17.5, 1.8 thick
            for y in 50..=67 {
                let r3 = (d * d + (f64::from(y) + 0.5 - 50.0).powi(2)).sqrt();
                if r3 <= DOME_R && r3 > DOME_R - 1.8 {
                    w.set(x, y, z, b(ROOF));
                }
            }
            // lantern
            if d <= 1.6 {
                w.set(x, 67, z, b(ROOF));
                w.set(x, 68, z, b(ROOF));
            }
        }
    }
    // gold Serbian cross, 10 m: shaft, main bar, lower bar
    for y in 69..=78 {
        w.set(px, y, pz, b(GOLD));
    }
    for dz in -2..=2 {
        w.set(px, 75, pz + dz, b(GOLD));
    }
    for dz in [-1, 1] {
        w.set(px, 72, pz + dz, b(GOLD));
    }
    finish(&w)
}
