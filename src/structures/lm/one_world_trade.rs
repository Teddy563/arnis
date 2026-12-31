//! One World Trade Center (Q11245), x east, y up, z south.
//!
//! 541.3 m (Skidmore, Owings & Merrill, 2014): a square base 65 m wide and 56 m high behind glass
//! fins, over it eight tall triangles of glass, four upright on the sides of the base and four
//! leaning in over its corners, so the plan goes from the square through an octagon to a square
//! turned by 45 degrees at 417 m; then the round antenna platform and the 124 m spire with its rings.
//!
//! Drawn in world blocks like the Empire State Building (see there).
//! Sources: en Wikipedia (heights, base), OSM way 713565776 and its building:parts (plan, bearing).

use super::empire_state::{hash, season, walls, Blocks, Turned, Wall};
use super::kit::*;

pub const LAT: f64 = 40.7129992;
pub const LON: f64 = -74.0131894;
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 713565776),
    ("way", 241029247),
    ("way", 241029248),
    ("way", 241029253),
    ("way", 783285127),
    ("way", 783285128),
    ("way", 783285129),
    ("way", 783285130),
    ("way", 1574259853),
    ("way", 1580024532),
];
pub const ANCHOR_X: f64 = 52.0;
pub const ANCHOR_Z: f64 = 52.0;
pub const GROUND_Y: i32 = 2;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
pub const SUPPRESS_HALF_X: f64 = 46.0;
pub const SUPPRESS_HALF_Z: f64 = 46.0;
pub const REACH_M: i32 = 52;
pub const HEIGHT: i32 = 541;

const TURN_DEG: f64 = 27.35;
/// Half the side of the base in metres; the corners of the top square stand over its middles.
const HALF: f64 = 32.55;
const BASE_TOP: i32 = 56;
const ROOF: i32 = 417;
const R: i32 = 38;

const STEEL: Block = IRON_BLOCK;
const GLASS_: Block = LIGHT_BLUE_STAINED_GLASS;
const LINE: Block = POLISHED_DEEPSLATE;
const FLOOR: Block = SMOOTH_STONE;
const LAMP: Block = GLOWSTONE;

/// How far (u, v) lies inside each of the three kinds of sides at layer `h`, metres: the two
/// upright pairs and the leaning ones.
fn margins(u: f64, v: f64, h: i32) -> [f64; 3] {
    let f = f64::from((h - BASE_TOP).max(0)) / f64::from(ROOF - BASE_TOP);
    let lean = HALF * (2.0 - f);
    [
        HALF - u.abs(),
        HALF - v.abs(),
        (lean - u.abs() - v.abs()) * std::f64::consts::FRAC_1_SQRT_2,
    ]
}

fn inside(u: f64, v: f64, h: i32) -> bool {
    margins(u, v, h).iter().all(|&m| m >= 0.0)
}

/// One block of the glass fins and the lobby of the base.
fn base_block(w: Wall, h: i32) -> Option<Block> {
    let fin = w.bay.rem_euclid(3) == 0;
    match w.depth {
        _ if h >= BASE_TOP - 2 => Some(if w.depth <= 1 { STEEL } else { FLOOR }),
        0 | 1 if w.corner || (w.depth == 0 && fin) => Some(STEEL),
        // Up-lights in the slots between the fins.
        0 if h % 8 == 3 && w.bay.rem_euclid(3) == 1 => Some(LIGHT),
        0 => None,
        1 if h == 0 || h == 14 || (h > 14 && h % 8 == 6) => Some(LINE),
        1 => Some(if h < 14 {
            GLASS
        } else {
            LIGHT_GRAY_STAINED_GLASS
        }),
        2 if h % 8 == 6 => Some(if w.bay.rem_euclid(4) == 0 {
            LAMP
        } else {
            FLOOR
        }),
        3 if h % 8 == 6 => Some(FLOOR),
        4 => Some(FLOOR),
        _ => None,
    }
}

fn tower(g: &mut Blocks, t: &Turned) {
    for h in BASE_TOP..ROOF {
        let floor = h % 4 == 0;
        for x in -R..=R {
            for z in -R..=R {
                let (u, v) = t.uv(x, z);
                if !inside(u, v, h) {
                    continue;
                }
                let m = margins(u, v, h);
                let open = |dx: i32, dz: i32, dh: i32| {
                    let (a, bb) = t.uv(x + dx, z + dz);
                    !inside(a, bb, h + dh)
                };
                let skin = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .iter()
                    .any(|&(dx, dz)| open(dx, dz, 0));
                let near = m[0].min(m[1]).min(m[2]);
                let part = if h >= ROOF - 2 {
                    if skin {
                        STEEL
                    } else {
                        FLOOR
                    }
                } else if skin || open(0, 0, 1) {
                    // The eight steel arrises, where a leaning side meets an upright one.
                    let upright = m[0].min(m[1]);
                    let edge = m[2] < 1.8 && upright < 1.8 || m[0] < 1.35 && m[1] < 1.35;
                    let vents = (ROOF - 14..ROOF - 2).contains(&h);
                    match () {
                        _ if edge => STEEL,
                        _ if vents => {
                            if h % 2 == 0 {
                                STEEL
                            } else {
                                LINE
                            }
                        }
                        _ if floor => LINE,
                        _ => GLASS_,
                    }
                } else if near < 5.5 && floor {
                    let side = if m[2] <= near {
                        2
                    } else if m[1] <= near {
                        1
                    } else {
                        0
                    };
                    let along = if side == 0 { z } else { x };
                    let on = hash(
                        along.div_euclid(7),
                        h / 4,
                        side * 4 + i32::from(u > 0.0) * 2 + i32::from(v > 0.0),
                    ) < 0.5;
                    let deep = (2.0..3.4).contains(&near);
                    if on && deep && along.rem_euclid(7) == 3 {
                        LAMP
                    } else {
                        FLOOR
                    }
                } else if (5.5..7.2).contains(&near) {
                    FLOOR
                } else {
                    continue;
                };
                g.set(x, h, z, b(part));
            }
        }
    }
}

/// The antenna platform: two steel rings on posts, stays to the spire, and the spire.
fn top(g: &mut Blocks, festive: bool) {
    for x in -18i32..=18 {
        for z in -18i32..=18 {
            let r = f64::from(x * x + z * z).sqrt();
            let ring = (15.2..16.9).contains(&r);
            let post = ring && (x + z).rem_euclid(5) == 0;
            for h in ROOF..427 {
                let part = match h {
                    417..=419 | 424..=426 if ring => b(STEEL),
                    420..=423 if post => b(LINE),
                    420..=423 if ring => Part::Joined(IRON_BARS),
                    _ if r <= 3.5 => b(if h % 3 == 0 { LINE } else { STEEL }),
                    419 if ((13.6..15.2).contains(&r) || r <= 4.6)
                        && (x + z).rem_euclid(3) == 0 =>
                    {
                        b(LIGHT)
                    }
                    _ => continue,
                };
                g.add(x, h, z, part);
            }
        }
    }
    // Stays from the ring, three layers up for every block in.
    for i in 0..13 {
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            for h in 427 + 3 * i..=430 + 3 * i {
                g.add((15 - i) * dx, h, (15 - i) * dz, Part::Joined(IRON_BARS));
            }
        }
    }
    for h in 427..HEIGHT {
        for x in -3i32..=3 {
            for z in -3i32..=3 {
                let r = f64::from(x * x + z * z).sqrt();
                let collar = h < 520 && (h - 427) % 16 == 15;
                let radius = match h {
                    427..=474 => 1.5,
                    475..=519 => 1.0,
                    _ => 0.0,
                };
                let color = match (festive, (h - 427) / 16 % 2) {
                    (true, 0) => RED_CONCRETE,
                    (true, _) => LIME_CONCRETE,
                    _ => STEEL,
                };
                let part = if collar && r <= radius + 1.3 {
                    if r == 0.0 {
                        SEA_LANTERN
                    } else {
                        STEEL
                    }
                } else if h == HEIGHT - 1 && r == 0.0 {
                    SEA_LANTERN
                } else if r <= radius {
                    if h < 520 {
                        color
                    } else {
                        STEEL
                    }
                } else if h < 520 && r <= radius + 1.0 && h % 3 == 0 {
                    LIGHT
                } else {
                    continue;
                };
                g.add(x, h, z, b(part));
            }
        }
    }
}

pub fn build() -> PalettizedSchematic {
    let t = Turned::new(TURN_DEG);
    let mut g = Blocks::default();
    for (&(x, z), &w) in &walls(&t, &|u, v| inside(u, v, 0), R) {
        g.set(x, -2, z, b(FLOOR));
        g.set(x, -1, z, b(FLOOR));
        for h in 0..BASE_TOP {
            if let Some(p) = base_block(w, h) {
                g.set(x, h, z, b(p));
            }
        }
    }
    tower(&mut g, &t);
    top(&mut g, season());
    let mut model = g.to_model(ANCHOR_X, GROUND_Y);
    drop_floating(&mut model, GROUND_Y, 40);
    finish(&model)
}
