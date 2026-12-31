//! Petrin Lookout Tower, Prague (Q12256): 1891 riveted-steel lattice tower after the Eiffel Tower,
//! 58.7 m plus antenna. Open lattice: four tapering legs on stone feet, arches and X-bracing between
//! them, covered gallery at 20 m, upper gallery at 36 m, cabin and top platform at 51 m. Rust-brown steel.
//! Built straight in the world grid, one block per metre (the 3 degree turn of the real octagon is not modelled).

use super::kit::*;

pub const LAT: f64 = 50.0835108;
pub const LON: f64 = 14.3950738;
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 7645353),
    ("way", 456174848),
    ("way", 467431211),
    ("way", 467431208),
    ("way", 453258654),
    ("way", 453258656),
    ("way", 27337091),
];
pub const ANCHOR_X: f64 = 15.5;
pub const ANCHOR_Z: f64 = 15.5;
pub const GROUND_Y: i32 = 0;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 1;
pub const SUPPRESS_HALF_X: f64 = 15.0;
pub const SUPPRESS_HALF_Z: f64 = 15.0;
pub const REACH_M: i32 = 16;
pub const HEIGHT: i32 = 64;

const OFF: i32 = 15;
const STEEL: Block = TERRACOTTA;
const BEAM: Block = NETHER_BRICK_FENCE;
const DECK: Block = BROWN_TERRACOTTA;

/// Leg centre offset from the axis at height y: Eiffel-style concave taper, 8 m at the foot, 1 m at the top.
fn h(y: i32) -> i32 {
    (1.0 + 7.0 * (1.0 - f64::from(y) / 51.0).powf(1.7)).round() as i32
}

fn set(g: &mut Grid, x: i32, y: i32, z: i32, p: Part) {
    g.set(x + OFF, y, z + OFF, p);
}

fn beam(g: &mut Grid, x: i32, y: i32, z: i32) {
    set(g, x, y, z, Part::Joined(BEAM));
}

/// Beam cell on face `f` (0..4): `a` runs along the face from -h to +h, `d` is the face offset.
fn face(f: usize, a: i32, d: i32) -> (i32, i32) {
    match f {
        0 => (a, -d),
        1 => (d, a),
        2 => (-a, d),
        _ => (-d, -a),
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    // stone feet 3 x 3 x 2 under the four legs
    for (sx, sz) in [(-1, -1), (1, -1), (1, 1), (-1, 1)] {
        for dx in -1..=1 {
            for dz in -1..=1 {
                for y in 0..=1 {
                    set(
                        &mut g,
                        sx * 8 + dx,
                        y,
                        sz * 8 + dz,
                        b(if dx == 0 && dz == 0 {
                            POLISHED_ANDESITE
                        } else {
                            STONE_BRICKS
                        }),
                    );
                }
            }
        }
    }
    // legs: 2 x 2 below y 20, 1 x 1 above; every inward step is filled so the column stays face-connected
    for (sx, sz) in [(-1, -1), (1, -1), (1, 1), (-1, 1)] {
        let mut prev = h(2);
        for y in 2..=50 {
            let cur = h(y);
            let thick = if y < 20 { 1 } else { 0 };
            for hh in cur.min(prev)..=cur.max(prev) {
                for (ex, ez) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    if (ex > 0 || ez > 0) && thick == 0 {
                        continue;
                    }
                    for (qx, qz) in [(hh, cur), (cur, hh), (prev, prev)] {
                        set(&mut g, sx * (qx + ex), y, sz * (qz + ez), b(STEEL));
                    }
                }
            }
            prev = cur;
        }
    }
    // arches between the legs (y 2 at the legs, y 12 at the middle) and ring beams at y 12 and 28
    for f in 0..4 {
        let mut prev_y = 2;
        for a in -h(2)..=h(2) {
            let t = f64::from(a) / f64::from(h(2));
            let y = (12.0 - 10.0 * t * t).round() as i32;
            for yy in y.min(prev_y)..=y.max(prev_y) {
                let (x, z) = face(f, a, h(yy.max(2)));
                set(&mut g, x, yy, z, b(STEEL));
            }
            prev_y = y;
        }
        for ry in [12, 28] {
            for a in -h(ry)..=h(ry) {
                let (x, z) = face(f, a, h(ry));
                beam(&mut g, x, ry, z);
            }
        }
        // X-bracing in the bays 12-20, 20-28, 28-36, 36-50
        for &(y0, y1) in &[(12, 20), (20, 28), (28, 36), (36, 50)] {
            for flip in [1, -1] {
                let mut prev = flip * -h(y0);
                for y in y0..=y1 {
                    let t = f64::from(y - y0) / f64::from(y1 - y0);
                    let cur = (f64::from(flip * -h(y0)) * (1.0 - t) + f64::from(flip * h(y1)) * t)
                        .round() as i32;
                    for a in cur.min(prev)..=cur.max(prev) {
                        let (x, z) = face(f, a, h(y));
                        beam(&mut g, x, y, z);
                    }
                    prev = cur;
                }
            }
        }
    }
    // lower gallery y 20: 3 m deck ring round the legs, rail y 21, roof ring y 24 on posts
    for x in -6i32..=6 {
        for z in -6i32..=6 {
            let m = x.abs().max(z.abs());
            if m >= 3 {
                set(&mut g, x, 20, z, b(DECK));
                if m == 6 {
                    beam(&mut g, x, 21, z);
                    for y in 22..=23 {
                        if x.abs() == 6 && z.abs() == 6 {
                            set(&mut g, x, y, z, b(STEEL));
                        }
                    }
                    if x.abs() == 6 && z.abs() == 6 {
                        set(&mut g, x, 24, z, b(STEEL));
                    }
                }
            }
        }
    }
    // roof ring on the four corner posts: slabs over the walkway
    for x in -6i32..=6 {
        for z in -6i32..=6 {
            if x.abs().max(z.abs()) >= 5 && (x.abs() == 6 || z.abs() == 6) {
                set(&mut g, x, 24, z, b(STEEL));
            }
        }
    }
    // upper gallery y 36
    for x in -4i32..=4 {
        for z in -4i32..=4 {
            let m = x.abs().max(z.abs());
            if m >= 2 {
                set(&mut g, x, 36, z, b(DECK));
                if m == 4 {
                    beam(&mut g, x, 37, z);
                }
            }
        }
    }
    // top platform y 51, rail y 52, glazed cabin y 52..55, roof y 56, cap and antenna
    for x in -3i32..=3 {
        for z in -3i32..=3 {
            let m = x.abs().max(z.abs());
            set(&mut g, x, 51, z, b(DECK));
            if m == 3 {
                beam(&mut g, x, 52, z);
            }
            if m == 2 {
                for y in 52..=55 {
                    set(
                        &mut g,
                        x,
                        y,
                        z,
                        b(if y == 52 || y == 55 {
                            STEEL
                        } else {
                            BLACK_STAINED_GLASS
                        }),
                    );
                }
            }
            if m <= 3 {
                set(&mut g, x, 56, z, b(STEEL));
            }
        }
    }
    for x in -1i32..=1 {
        for z in -1i32..=1 {
            set(&mut g, x, 57, z, b(STEEL));
        }
    }
    set(&mut g, 0, 58, 0, b(STEEL));
    for y in 59..=63 {
        set(&mut g, 0, y, 0, b(LIGHTNING_ROD));
    }
    finish(&g)
}
