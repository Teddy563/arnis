//! Pyramid of the Sun (Piramide del Sol, Teotihuacan, Mexico) (Q29238) at one block per metre.
//! Square pyramid, base 225 m, height 65 m, top platform 28.5 m square, stairway on the west face.
//! Rotated 15.5 degrees from east toward south (grid aligned to Avenue of the Dead).

use super::kit::*;

pub const LAT: f64 = 19.6924073;
pub const LON: f64 = -98.8435408;
pub const OSM_IDS: &[(&str, u64)] = &[
    ("relation", 3373276),
    ("relation", 3373275),
    ("relation", 3373277),
    ("relation", 3373278),
    ("way", 251373327),
    ("relation", 3373258),
    ("relation", 3373262),
    ("relation", 3373268),
    ("relation", 3373263),
    ("relation", 3373265),
    ("relation", 3373261),
    ("relation", 3373264),
    ("relation", 3373259),
    ("relation", 3373271),
    ("relation", 3373270),
    ("relation", 3373272),
    ("relation", 3373267),
];
pub const ANCHOR_X: f64 = 139.0;
pub const ANCHOR_Z: f64 = 140.0;
pub const GROUND_Y: i32 = 0;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 1;
pub const SUPPRESS_HALF_X: f64 = 140.0;
pub const SUPPRESS_HALF_Z: f64 = 140.0;
pub const REACH_M: i32 = 140;
pub const HEIGHT: i32 = 66;

const BASE_HALF: f64 = 112.5;
const TOP_HALF: f64 = 14.25;
const COS: f64 = 0.9636;
const SIN: f64 = 0.2672;

// Five tiers of 13 m, each a talud (wall leaning in), with a 4 m tread where the next tier steps back.
// Half-width goes 112.5 at the foot to 14.25 at the top (225 m base, 28.5 m summit).
const TIER_H: i32 = 13;
const LEDGE: f64 = 6.0;
/// Layers of leaning talud per tier; the 3 above are the vertical tablero.
const SLOPE_H: i32 = 10;
const TALUD: f64 = (BASE_HALF - TOP_HALF - 4.0 * LEDGE) / 5.0;

/// Half-width of the tier wall at layer `y` (1..=65, centre of the layer).
fn half_width(y: f64) -> f64 {
    let k = (((y - 0.5) / f64::from(TIER_H)).floor()).clamp(0.0, 4.0);
    let start = BASE_HALF - k * (TALUD + LEDGE);
    start - TALUD * (y - 0.5 - k * f64::from(TIER_H)).min(f64::from(SLOPE_H)) / f64::from(SLOPE_H)
}

/// Straight ramp line of the west stairway (foot to summit edge).
fn stair_edge(y: f64) -> f64 {
    BASE_HALF - (BASE_HALF - TOP_HALF) * y / 65.0
}

// Rotate a world cell centre (x,z) into pyramid-frame (u,v).
fn frame(x: f64, z: f64) -> (f64, f64) {
    (COS * x + SIN * z, -SIN * x + COS * z)
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    let cx = 140.0;
    let cz = 140.0;
    let r = (BASE_HALF + 30.0).ceil() as i32;

    // Floor slab: pyramid footprint + Adosada area, y=0
    for x in (cx as i32 - r)..=(cx as i32 + r) {
        for z in (cz as i32 - r)..=(cz as i32 + r) {
            let (u, v) = frame(x as f64 + 0.5 - cx, z as f64 + 0.5 - cz);
            if u.abs() <= BASE_HALF && v.abs() <= BASE_HALF {
                g.set(x, 0, z, b(ANDESITE));
            } else if (-124.5..=-112.5).contains(&u) && v.abs() <= 20.0 {
                g.set(x, 0, z, b(SMOOTH_SANDSTONE));
            }
        }
    }

    // Body shell: ring 8 thick per layer, y=1..62. Grey andesite talud, darker vertical tablero, brown course
    // on the top layer of each tier (the tread).
    for y in 1..=62 {
        let w = half_width(f64::from(y));
        let in_tier = (y - 1) % TIER_H;
        let blk = if in_tier == TIER_H - 1 {
            GRANITE
        } else if in_tier >= SLOPE_H {
            COBBLESTONE
        } else {
            ANDESITE
        };
        for x in (cx as i32 - r)..=(cx as i32 + r) {
            for z in (cz as i32 - r)..=(cz as i32 + r) {
                let (u, v) = frame(x as f64 + 0.5 - cx, z as f64 + 0.5 - cz);
                if u.abs() <= w && v.abs() <= w && (u.abs() >= w - 8.0 || v.abs() >= w - 8.0) {
                    g.set(x, y, z, b(blk));
                }
            }
        }
    }

    // Summit: solid 3 layers inside the talud outline, plaster-pale top
    for y in 63..=65 {
        let w = half_width(y as f64);
        for x in (cx as i32 - r)..=(cx as i32 + r) {
            for z in (cz as i32 - r)..=(cz as i32 + r) {
                let (u, v) = frame(x as f64 + 0.5 - cx, z as f64 + 0.5 - cz);
                if u.abs() <= w && v.abs() <= w {
                    g.set(
                        x,
                        y,
                        z,
                        b(if y == 65 { SMOOTH_SANDSTONE } else { ANDESITE }),
                    );
                }
            }
        }
    }

    // West stairway: 20 m wide ramp of pale full-block steps cutting through the tiers, 2 m parapets
    // each side. The tier walls in front of the ramp are cleared first.
    let sc = |x: i32, z: i32| frame(x as f64 + 0.5 - cx, z as f64 + 0.5 - cz);
    for y in 1..=65 {
        let ws = stair_edge(f64::from(y));
        for x in (cx as i32 - r)..=(cx as i32 + r) {
            for z in (cz as i32 - r)..=(cz as i32 + r) {
                let (u, v) = sc(x, z);
                if v.abs() > 12.0 || u > -(ws - 4.0) {
                    continue;
                }
                if u < -ws {
                    g.clear(x, y, z);
                } else if v.abs() <= 10.0 {
                    g.set(x, y, z, b(SMOOTH_SANDSTONE));
                } else {
                    g.set(x, y, z, b(POLISHED_ANDESITE));
                    if y < 65 {
                        g.set(x, y + 1, z, b(POLISHED_ANDESITE));
                    }
                }
            }
        }
    }

    // Adosada platform (est.): 12 m deep, 40 m wide, 3 m high, tread terraces in front of the stair
    for x in (cx as i32 - r)..=(cx as i32 + r) {
        for z in (cz as i32 - r)..=(cz as i32 + r) {
            let (u, v) = frame(x as f64 + 0.5 - cx, z as f64 + 0.5 - cz);
            if (-124.5..-112.5).contains(&u) && v.abs() <= 20.0 {
                let h = if v.abs() <= 10.0 {
                    1 + ((u + 124.5) / 4.0) as i32
                } else {
                    3
                };
                for y in 1..=h.min(3) {
                    g.set(
                        x,
                        y,
                        z,
                        b(if y == h.min(3) {
                            SMOOTH_SANDSTONE
                        } else {
                            ANDESITE
                        }),
                    );
                }
            }
        }
    }

    finish(&g)
}
