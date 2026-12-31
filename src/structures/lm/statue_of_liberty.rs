//! Statue of Liberty (Q9202), x east, y up, z south.
//!
//! 93 m from the ground to the tip of the torch (Bartholdi, Eiffel, Hunt, 1886): the eleven points
//! of Fort Wood, Hunt's granite pedestal to 47 m with its portals, shields and loggias, and the
//! 46 m copper figure, facing south-east down the harbour: the torch in the raised right hand,
//! the tablet on the left arm, seven rays on the crown.
//!
//! Drawn in world blocks like the Empire State Building (see there). The figure is drawn a little
//! wider than the map's scale, so that it keeps a face and the folds of the robe.
//! Sources: en Wikipedia and nps.gov (heights, sizes of head, arm and tablet), OSM way 32965412
//! and its building:parts (fort, pedestal plan, bearing).

use super::empire_state::{bay_at, hash, walls, Blocks, Turned, Wall, K};
use super::kit::*;

pub const LAT: f64 = 40.689253;
pub const LON: f64 = -74.0445318;
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 32965412),
    ("way", 229651143),
    ("way", 229651144),
    ("way", 229651145),
    ("way", 229651146),
    ("way", 229651147),
    ("way", 433053921),
];
pub const ANCHOR_X: f64 = 54.0;
pub const ANCHOR_Z: f64 = 54.0;
pub const GROUND_Y: i32 = 2;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
pub const SUPPRESS_HALF_X: f64 = 20.0;
pub const SUPPRESS_HALF_Z: f64 = 20.0;
pub const REACH_M: i32 = 54;
pub const HEIGHT: i32 = 93;

/// u points where the statue looks, v to its right hand.
const TURN_DEG: f64 = 57.0;
/// The top of the pedestal, where the figure stands.
const HEEL: i32 = 47;

/// The outline of Fort Wood in metres from the pedestal's middle.
const FORT: &[(f64, f64)] = &[
    (-39.9, 3.5),
    (-48.6, -10.3),
    (-34.1, -18.7),
    (-36.5, -33.0),
    (-25.1, -30.6),
    (-20.3, -33.9),
    (-18.0, -45.0),
    (-5.4, -37.9),
    (8.7, -46.8),
    (17.3, -33.0),
    (31.0, -35.3),
    (28.4, -19.8),
    (44.4, -17.1),
    (36.9, -3.5),
    (47.9, 12.8),
    (32.9, 18.6),
    (27.9, 44.1),
    (2.1, 38.4),
    (-10.0, 49.8),
    (-20.5, 33.6),
    (-35.7, 35.4),
    (-32.0, 20.1),
    (-48.2, 16.2),
];

const GRANITE: Block = BONE_BLOCK;
const COURSE: Block = POLISHED_DIORITE;
const TRIM: Block = QUARTZ_BRICKS;
const WALL: Block = STONE_BRICKS;
const FLOOR: Block = SMOOTH_STONE;
const LAMP: Block = GLOWSTONE;
// Under warm lamps the bluer prismarine reads as pale verdigris, copper itself as grass green.
const COPPER: Block = PRISMARINE_BRICKS;
const FOLD: Block = WAXED_OXIDIZED_CUT_COPPER;
const SHADE: Block = DARK_PRISMARINE;

#[allow(clippy::needless_range_loop)]
fn in_fort(x: f64, z: f64) -> bool {
    let mut inside = false;
    let mut j = FORT.len() - 1;
    for i in 0..FORT.len() {
        let ((xi, zi), (xj, zj)) = (FORT[i], FORT[j]);
        if (zi > z) != (zj > z) && x < (xj - xi) * (z - zi) / (zj - zi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// The star: a sloping stone wall with a cordon and a parapet round a lawn.
fn fort(g: &mut Blocks) {
    let inside = |x: i32, z: i32| in_fort(f64::from(x) / K, f64::from(z) / K);
    for x in -40i32..=40 {
        for z in -40i32..=40 {
            if !inside(x, z) {
                continue;
            }
            g.set(x, -2, z, b(WALL));
            g.set(x, -1, z, b(WALL));
            let rim = |n: i32| {
                (-n..=n).any(|i| (-n..=n).any(|j| i.abs() + j.abs() <= n && !inside(x + i, z + j)))
            };
            let paved = x.abs().max(z.abs()) <= 18;
            for h in 0..=10 {
                let part = match h {
                    0..=7 if rim(1) => WALL,
                    8 if rim(1) => COURSE,
                    9 if rim(1) => WALL,
                    10 if rim(1) && (x + z).rem_euclid(4) != 0 => WALL,
                    8 => FLOOR,
                    9 if paved => FLOOR,
                    9 => GRASS_BLOCK,
                    10 if rim(2) && (x + 2 * z).rem_euclid(7) == 0 => LIGHT,
                    _ => continue,
                };
                g.set(x, h, z, b(part));
            }
        }
    }
}

/// Half the pedestal's side in metres at a layer.
fn half(h: i32) -> f64 {
    match h {
        ..=12 => 19.9,
        13..=16 => 12.6,
        17..=25 => 9.3,
        26 | 27 => 8.6,
        45.. => 8.8,
        _ => 7.9,
    }
}

/// One block of a side of the pedestal, `d` steps from its middle.
fn side(w: Wall, d: i32, h: i32) -> Option<Block> {
    let solid = Some(if w.depth <= 1 { GRANITE } else { FLOOR });
    match h {
        10..=16 => Some(match h {
            12 | 16 => TRIM,
            _ if h % 2 == 0 => COURSE,
            _ => GRANITE,
        }),
        // The portals.
        17..=22 if d <= 1 && w.depth <= 1 => None,
        17..=22 if d <= 1 && w.depth == 2 => Some(if h == 21 { LAMP } else { SHADE_WALL }),
        17..=23 if d == 2 && w.depth == 0 => Some(TRIM),
        23 if w.depth == 0 => Some(TRIM),
        // The shields of the states.
        24 if w.depth == 0 => Some(if w.bay.rem_euclid(2) == 0 {
            CHISELED_QUARTZ_BLOCK
        } else {
            COURSE
        }),
        17..=22 if w.depth == 0 && h % 2 == 1 => Some(COURSE),
        25 | 27 if w.depth == 0 => Some(TRIM),
        // The loggia: three openings between square columns, lit from its ceiling.
        29..=40 if d <= 2 && w.depth == 0 => (d == 1).then_some(QUARTZ_PILLAR),
        29 if d <= 2 && w.depth == 1 => Some(TRIM),
        39 if d <= 2 && w.depth == 1 => (d != 1).then_some(LIGHT),
        30 if d == 0 && w.depth == 1 => Some(LIGHT),
        30..=40 if d <= 2 && w.depth == 1 => None,
        30..=40 if d <= 2 && w.depth == 2 => {
            Some(if d == 1 { GRANITE } else { GRAY_STAINED_GLASS })
        }
        32 | 37 if d <= 2 && w.depth == 3 => Some(LAMP),
        41 if w.depth == 0 => Some(TRIM),
        43 if w.depth == 0 && d % 2 == 0 && d <= 4 => Some(SHADE_WALL),
        28..=44 if w.depth == 0 && w.corner => Some(if h % 2 == 0 { COURSE } else { GRANITE }),
        45 | 46 => Some(if w.depth == 0 { TRIM } else { FLOOR }),
        _ => solid,
    }
}
const SHADE_WALL: Block = GRAY_CONCRETE;

fn pedestal(g: &mut Blocks, t: &Turned) {
    for h in 10..HEEL {
        let r = half(h);
        let plan = move |u: f64, v: f64| u.abs() <= r && v.abs() <= r;
        let above = half(h + 1);
        for (&(x, z), &w) in &walls(t, &plan, 28) {
            let d =
                (w.bay - bay_at(t, r * f64::from(w.out.0), r * f64::from(w.out.1), w.out)).abs();
            if let Some(p) = side(w, d, h) {
                g.set(x, h, z, b(p));
            }
            // A parapet and lamps on every ledge.
            let (u, v) = t.uv(x, z);
            if u.abs().max(v.abs()) > above + 1.0 || h + 1 == HEEL {
                if w.depth == 0 {
                    g.set(
                        x,
                        h + 1,
                        z,
                        if h + 1 == HEEL {
                            Part::Joined(STONE_BRICK_WALL)
                        } else {
                            b(GRANITE)
                        },
                    );
                } else if u.abs().max(v.abs()) < above + 2.4
                    && (x + z).rem_euclid(3) == 0
                    && h + 1 < HEEL
                {
                    // The upper one stays when snow takes the cell over the ledge.
                    g.set(x, h + 1, z, b(LIGHT));
                    g.set(x, h + 2, z, b(LIGHT));
                }
            }
        }
    }
}

/// Blocks per metre across the figure.
const FK: f64 = 1.0;

/// How far to the right the torch is held, metres.
const ARM: f64 = 7.0;

/// The half-widths of the robe to the side and to the front, by metres over the heel.
const ROBE: &[(f64, f64, f64)] = &[
    (0.0, 5.7, 5.2),
    (1.5, 5.4, 4.9),
    (8.0, 4.9, 4.4),
    (16.0, 4.9, 4.2),
    (20.0, 5.0, 4.0),
    (24.0, 4.6, 3.4),
    (26.5, 4.3, 2.9),
    (27.6, 3.2, 2.2),
    (28.2, 1.5, 1.5),
    (29.5, 1.4, 1.4),
];

/// Distance to the line a-b at its nearest point, and how far along that is.
fn to_line(p: [f64; 3], a: [f64; 3], z: [f64; 3]) -> (f64, f64) {
    let ab = [z[0] - a[0], z[1] - a[1], z[2] - a[2]];
    let ap = [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let s = (dot(ap, ab) / dot(ab, ab)).clamp(0.0, 1.0);
    let q = [ap[0] - s * ab[0], ap[1] - s * ab[1], ap[2] - s * ab[2]];
    (dot(q, q).sqrt(), s)
}

/// The copper at (f, r, y) metres: f to the front, r to the statue's right, y over the heel.
fn copper(f: f64, r: f64, y: f64) -> Option<Block> {
    let p = [f, r, y];
    // Torch: cup, gallery and handle.
    let (tf, tr) = (f - 0.6, r - ARM);
    let torch = tf.hypot(tr);
    if (38.0..43.0).contains(&y)
        && torch
            <= if y < 41.0 {
                1.0
            } else if y < 42.0 {
                1.7
            } else {
                2.5
            }
    {
        return Some(if y >= 42.0 { FOLD } else { COPPER });
    }
    // The raised right arm and the sleeve hanging from it.
    for (a, z, r0, r1) in [
        ([0.0, 3.4, 25.3], [0.3, 5.9, 30.5], 2.3, 1.6),
        ([0.3, 5.9, 30.5], [0.6, ARM, 38.5], 1.5, 1.0),
        // The left arm under the tablet.
        ([0.0, -3.9, 25.8], [1.0, -5.0, 20.5], 1.7, 1.5),
        ([1.0, -5.0, 20.5], [3.6, -3.0, 20.0], 1.4, 1.1),
    ] {
        let (d, s) = to_line(p, a, z);
        if d <= r0 + (r1 - r0) * s {
            return Some(COPPER);
        }
    }
    // The tablet, turned a little to the left and leaning back.
    let (af, ar) = (f - 4.0 + (y - 23.0) * 0.12, r + 3.6);
    if (af * 0.87 - ar * 0.5).abs() <= 0.62
        && (af * 0.5 + ar * 0.87).abs() <= 2.3
        && (y - 23.2).abs() <= 3.7
    {
        return Some(FOLD);
    }
    // Head, hair and diadem.
    if (f / 2.3).powi(2) + (r / 2.0).powi(2) + ((y - 31.4) / 3.0).powi(2) <= 1.0 {
        return Some(COPPER);
    }
    if ((f + 1.5) / 1.4).powi(2) + (r / 1.5).powi(2) + ((y - 30.4) / 1.6).powi(2) <= 1.0 {
        return Some(FOLD);
    }
    if (33.0..34.0).contains(&y) && ((f - 0.2) / 2.9).hypot(r / 2.9) <= 1.0 {
        return Some(FOLD);
    }
    // The robe, its folds falling straight to the hem and swept to the left over the waist.
    let i = ROBE.iter().rposition(|k| k.0 <= y)?;
    let (k0, k1) = (ROBE[i], *ROBE.get(i + 1)?);
    let s = (y - k0.0) / (k1.0 - k0.0);
    let (side, front) = (k0.1 + (k1.1 - k0.1) * s, k0.2 + (k1.2 - k0.2) * s);
    let sweep = if y > 9.0 { (y - 9.0) * 0.16 } else { 0.0 };
    let wave = (8.0 * r.atan2(f) + sweep).sin();
    let depth = if y < 26.5 { 0.15 } else { 0.0 };
    let out = (f / front).hypot(r / side);
    if out > 1.0 + depth * wave {
        return None;
    }
    Some(match wave {
        w if depth > 0.0 && w < -0.6 => SHADE,
        w if depth > 0.0 && w < -0.1 => FOLD,
        _ => COPPER,
    })
}

fn figure(g: &mut Blocks) {
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    let place = |x: i32, z: i32| {
        let (x, z) = (f64::from(x) / FK, f64::from(z) / FK);
        (c * x + s * z, -s * x + c * z)
    };
    let at = |x: i32, h: i32, z: i32| {
        let (f, r) = place(x, z);
        copper(f, r, f64::from(h - HEEL) + 0.5)
    };
    for x in -13i32..=13 {
        for z in -13i32..=13 {
            for h in HEEL..HEIGHT {
                if let Some(p) = at(x, h, z) {
                    g.set(x, h, z, b(p));
                }
            }
        }
    }
    // Seven rays in a fan over the diadem.
    for i in -3i32..=3 {
        let a = f64::from(i) * 26f64.to_radians();
        let mut last: Option<(i32, i32, i32)> = None;
        for step in 10..=26 {
            let d = f64::from(step) * 0.2;
            let (f, r) = (0.8, d * a.sin() * FK);
            let x = (c * f - s * r).round() as i32;
            let z = (s * f + c * r).round() as i32;
            let h = HEEL + (33.2 + d * a.cos()).round() as i32;
            // Whole faces between the blocks of a ray.
            if let Some((lx, lh, lz)) = last {
                if (lx != x) as i32 + (lz != z) as i32 + (lh != h) as i32 > 1 {
                    g.add(lx, h, lz, b(COPPER));
                    if lx != x && lz != z {
                        g.add(x, h, lz, b(COPPER));
                    }
                }
            }
            g.add(x, h, z, b(COPPER));
            last = Some((x, h, z));
        }
        // A lamp in front of the foot of every ray and one behind its tip.
        if let Some((x, h, z)) = last {
            let (fx, fz) = if c.abs() > s.abs() {
                (c.signum() as i32, 0)
            } else {
                (0, s.signum() as i32)
            };
            g.add(x + fx, h, z + fz, b(LIGHT));
            g.add(x - fx, h, z - fz, b(LIGHT));
        }
    }
    // The flame.
    let gold = Block::drawn("ochre_froglight").unwrap_or(SEA_LANTERN);
    for x in -12i32..=12 {
        for z in -12i32..=12 {
            let (f, r) = place(x, z);
            let d = (f - 0.6).hypot(r - ARM) * FK;
            for h in HEEL + 43..HEIGHT {
                let y = h - HEEL - 43;
                if d <= [1.5, 1.5, 0.75][y as usize] {
                    g.set(
                        x,
                        h,
                        z,
                        b(if (x + z + y).rem_euclid(2) == 0 {
                            gold
                        } else {
                            GOLD_BLOCK
                        }),
                    );
                } else if y == 0 && (1.6..2.7).contains(&d) && at(x, h - 1, z).is_some() {
                    g.set(x, h, z, Part::Joined(IRON_BARS));
                }
            }
        }
    }
    // Hidden floodlights over the copper.
    for x in -14i32..=14 {
        for z in -14i32..=14 {
            for h in HEEL..HEIGHT - 3 {
                let beside = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .iter()
                    .any(|&(dx, dz)| at(x + dx, h, z + dz).is_some());
                if beside && hash(x, h, z) < 0.08 {
                    g.add(x, h, z, b(LIGHT));
                }
            }
        }
    }
}

pub fn build() -> PalettizedSchematic {
    let t = Turned::new(TURN_DEG);
    let mut g = Blocks::default();
    fort(&mut g);
    pedestal(&mut g, &t);
    figure(&mut g);
    let mut model = g.to_model(ANCHOR_X, GROUND_Y);
    drop_floating(&mut model, GROUND_Y, 40);
    finish(&model)
}
