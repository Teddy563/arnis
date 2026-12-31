//! Motherland Monument (Mother Ukraine, Kyiv) (Q142917) at one block per metre, x east, y up, z south.
//!
//! Stainless-steel statue (62 m) on a 40 m stepped pedestal, 102 m in all; drawn directly in a
//! world-aligned frame (no kit::turn): the statue faces EAST (+x, towards the Dnipro), so the
//! sword arm (her right) is on the south side (+z) and the shield (left) on the north side (-z).
//! Sources: en/uk Wikipedia (102 m, statue 62 m, sword 16 m, shield 13 x 8 m, trident 4.5 x 7.5 m,
//! faces east), OSM statue parts (positions).

use super::kit::*;

pub const LAT: f64 = 50.4265505;
pub const LON: f64 = 30.5630663;
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 1421908587),
    ("way", 1421908588),
    ("way", 1421908589),
    ("way", 1421908590),
    ("way", 1421908591),
    ("way", 1421908592),
    ("way", 1421908593),
    ("way", 1421908594),
    ("way", 1421908595),
    ("way", 1421908596),
    ("way", 1421908597),
    ("way", 1421908598),
    ("way", 1421908599),
    ("way", 1421908600),
    ("way", 1421908601),
    ("way", 1421908602),
    ("way", 1421908603),
    ("way", 1421908604),
    ("way", 1421908605),
    ("way", 1421908606),
    ("way", 1421908607),
    ("way", 1421908608),
    ("way", 1421908609),
    ("way", 1421908610),
    ("way", 1421908611),
    ("way", 1421908612),
    ("way", 1421908640),
    ("way", 1421908641),
    ("way", 1421908642),
    ("way", 1421908643),
    ("way", 1421908644),
    ("way", 1421908645),
    ("way", 1421908646),
    ("way", 1421908647),
    ("way", 1421908648),
    ("way", 1421908649),
    ("way", 1421908650),
    ("way", 1421908651),
    ("way", 1421908652),
    ("way", 1421908653),
    ("way", 1421908654),
    ("way", 1421908655),
    ("way", 1421908656),
    ("way", 1421908657),
    ("way", 1421908658),
    ("way", 1421908659),
    ("way", 1421908660),
    ("way", 1421908661),
    ("way", 1421908662),
    ("way", 1421908663),
    ("way", 1421908664),
    ("way", 1421908665),
    ("way", 1421908666),
    ("way", 1421908667),
    ("way", 1421908668),
    ("way", 1421908669),
    ("way", 1421908679),
    ("way", 1421908680),
    ("way", 1421908681),
    ("way", 1421908682),
    ("way", 1421908683),
    ("way", 1421908684),
    ("way", 1421908685),
    ("way", 1421908686),
];
pub const ANCHOR_X: f64 = 24.0;
pub const ANCHOR_Z: f64 = 24.0;
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 2;
pub const SUPPRESS_HALF_X: f64 = 19.0;
pub const SUPPRESS_HALF_Z: f64 = 19.0;
pub const REACH_M: i32 = 36;
pub const HEIGHT: i32 = 103;

/// Grid margin so every cell index is >= 0 (pedestal radius 15, shield to z -13).
const OX: i32 = 24;
const OZ: i32 = 24;
/// Layer 0 is the foundation under the ground; the pedestal stands from layer G (= GROUND_Y).
const G: i32 = 1;

const PED: Block = STONE_BRICKS;
const PED_FOOT: Block = POLISHED_ANDESITE;
const PED_TRIM: Block = SMOOTH_STONE;
const HEM: Block = LIGHT_GRAY_CONCRETE;
const STEEL: Block = IRON_BLOCK;
const RIM: Block = SMOOTH_STONE;
const TRIDENT: Block = GOLD_BLOCK;

/// Set one cell at statue-frame (x east, y up from the pedestal foot, z south).
fn s(g: &mut Grid, x: i32, y: i32, z: i32, blk: Block) {
    g.set(OX + x, G + y, OZ + z, Part::Block(blk));
}

/// Solid disc of radius r at height y.
fn disc(g: &mut Grid, y: i32, r: f64, blk: Block) {
    let ri = r.ceil() as i32;
    for x in -ri..=ri {
        for z in -ri..=ri {
            if ((x * x + z * z) as f64) <= r * r {
                s(g, x, y, z, blk);
            }
        }
    }
}

/// Solid elliptical slice centred at (cx, cz): half axes ax (x) and az (z).
fn ellipse(g: &mut Grid, y: i32, cx: f64, cz: f64, ax: f64, az: f64, blk: Block) {
    let (ix, iz) = (ax.ceil() as i32 + 1, az.ceil() as i32 + 1);
    for x in (cx as i32 - ix)..=(cx as i32 + ix) {
        for z in (cz as i32 - iz)..=(cz as i32 + iz) {
            let (u, v) = ((x as f64 - cx) / ax, (z as f64 - cz) / az);
            if u * u + v * v <= 1.0 {
                s(g, x, y, z, blk);
            }
        }
    }
}

/// Tube of 2 x 2 x 2 cubes along a straight line (arms).
fn tube(g: &mut Grid, a: (i32, i32, i32), b: (i32, i32, i32), blk: Block) {
    let n = (b.0 - a.0)
        .abs()
        .max((b.1 - a.1).abs())
        .max((b.2 - a.2).abs())
        .max(1);
    for i in 0..=n {
        let t = i as f64 / n as f64;
        let p = |u: i32, v: i32| (u as f64 + (v - u) as f64 * t).round() as i32;
        let (x, y, z) = (p(a.0, b.0), p(a.1, b.1), p(a.2, b.2));
        for dx in 0..2 {
            for dy in 0..2 {
                for dz in 0..2 {
                    s(g, x + dx, y + dy, z + dz, blk);
                }
            }
        }
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    // Foundation layer below the ground (kept inside the pedestal outline).
    disc(&mut g, -1, 14.5, PED_FOOT);
    pedestal(&mut g);
    robe(&mut g);
    torso_and_head(&mut g);
    sword_arm(&mut g);
    shield_arm(&mut g);
    finish(&g)
}

/// Pedestal y 0..39: stepped cone (r 15 -> 11) to y 25, trim ring, then the hem (r 10 -> 7).
fn pedestal(g: &mut Grid) {
    for y in 0..=25 {
        let r = 15.0 - (y / 5) as f64 * 0.8;
        disc(g, y, r, if y < 2 { PED_FOOT } else { PED });
    }
    disc(g, 26, 11.5, PED_TRIM);
    for y in 27..=39 {
        let r = 10.0 - 3.0 * (y - 27) as f64 / 12.0;
        disc(g, y, r, HEM);
    }
}

/// Chiton y 40..62: r 7 -> 3.4, with 12 soft pleats (smooth, not per-column noise).
fn robe(g: &mut Grid) {
    for y in 40..=62 {
        let t = (y - 40) as f64 / 22.0;
        let base = 7.6 - 3.8 * t;
        let amp = 0.9 * (1.0 - 0.6 * t);
        let ri = (base + amp).ceil() as i32;
        for x in -ri..=ri {
            for z in -ri..=ri {
                let th = (z as f64).atan2(x as f64);
                let r = base + amp * (12.0 * th).cos();
                if ((x * x + z * z) as f64) <= r * r {
                    s(g, x, y, z, STEEL);
                }
            }
        }
    }
}

/// Torso y 63..76 (shoulders along z), neck, head with the hair mass behind it (-x).
fn torso_and_head(g: &mut Grid) {
    for y in 63..=76 {
        let t = (y - 63) as f64 / 13.0;
        let az = 3.2 + 2.6 * t.powf(1.4); // shoulder line runs north-south
        let ax = 2.6 + 0.6 * t; // depth east-west
        ellipse(g, y, 0.0, 0.0, ax, az, STEEL);
    }
    for y in 77..=78 {
        ellipse(g, y, 0.0, 0.0, 1.5, 1.5, STEEL);
    }
    // Head y 79..86 (3.6 m deep, 4.2 m wide), round.
    for y in 79..=86 {
        let t = (y as f64 - 82.5) / 4.0;
        let k = (1.0 - t * t).max(0.0).sqrt();
        ellipse(g, y, 0.5, 0.0, 2.2 * k + 0.3, 2.2 * k + 0.3, STEEL);
        // Hair: heavy mass behind the head, down onto the shoulders.
        ellipse(g, y - 1, -1.6, 0.0, 1.9 * k + 0.3, 2.5 * k + 0.3, STEEL);
    }
    for y in 81..=83 {
        s(g, 3, y, 0, STEEL); // nose ridge on the east face
    }
}

/// Right arm (south, +z): raised, holding the 16 m sword upright; point at the global top.
fn sword_arm(g: &mut Grid) {
    tube(g, (0, 72, 4), (1, 80, 8), STEEL); // upper arm, up and slightly forward
    tube(g, (1, 80, 8), (2, 86, 8), STEEL); // forearm to the fist
                                            // Blade y 87..102 at x 2..3, z 7..9 narrowing to a point (the 102nd layer).
    for y in 87..=102 {
        let w = if y < 95 {
            3
        } else if y < 100 {
            2
        } else {
            1
        };
        for dz in 0..w {
            s(g, 2, y, 7 + dz, STEEL);
            if y < 100 {
                s(g, 3, y, 7 + dz, STEEL);
            }
        }
    }
    for dz in 5..=11 {
        s(g, 2, 87, dz, RIM); // cross guard, 7 m
    }
}

/// Left arm (north, -z) holding the shield: 8 m wide (z) x 13 m tall, face to the east, gold trident.
fn shield_arm(g: &mut Grid) {
    tube(g, (0, 71, -5), (1, 66, -8), STEEL);
    let (zw, y0, y1) = (-14..=-7, 61, 73);
    for z in zw.clone() {
        for y in y0..=y1 {
            let edge = z == -14 || z == -7 || y == y0 || y == y1;
            s(g, 2, y, z, if edge { RIM } else { STEEL });
            s(g, 3, y, z, if edge { RIM } else { STEEL });
        }
    }
    // Trident relief (gold), 4.5 m wide x 7.5 m tall, centred on the shield, one block proud.
    let zc = -10;
    for v in 0..8 {
        let mut us: Vec<i32> = vec![];
        match v {
            0 | 1 => us.push(0),
            2 => us.extend(-2..=2),
            3 => us.extend([-2, -1, 0, 1, 2]),
            4 | 5 => us.extend([-2, 0, 2]),
            _ => us.extend([-2, 0, 2]),
        }
        if v == 7 {
            us = vec![0];
        }
        for u in us {
            s(g, 4, 63 + v + 1, zc + u, TRIDENT);
        }
    }
}
