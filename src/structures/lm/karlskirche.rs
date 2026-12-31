//! Karlskirche (Vienna, Q408847), x east, y up, z south.
//!
//! Johann Bernhard and Joseph Emanuel Fischer von Erlach, 1716-1737 (de/en Wikipedia): a six-column
//! temple portico with pediment, two relief columns after Trajan's Column with gilt eagles and small
//! lanterns, two side pavilions with through arches and copper caps, and the oval patina-green dome
//! (25 m across) on a high windowed drum with its lantern. Plan and heights follow the OSM way 8097149
//! and its building:part ways (columns 51 m, pavilions 35 m, lantern 70 m); proportions after the
//! Commons photo "Karlskirche Abendsonne 1".
//!
//! The model is a function of (a, w, h): a along the front (east-north-east), w from the front toward
//! the choir, origin at the dome axis. It is sampled on the world grid, so round parts stay round and
//! the window rhythm is not smeared by the 26.6 degree turn.

use super::kit::*;

/// Dome axis (OSM ways 1007821713 and 1007821717).
pub const LAT: f64 = 48.1982707;
pub const LON: f64 = 16.3718744;
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 460596449),
    ("way", 1007821708),
    ("way", 1007821709),
    ("way", 1007821711),
    ("way", 1007821712),
    ("way", 1007821713),
    ("way", 1007821714),
    ("way", 1007821715),
    ("way", 1007821716),
    ("way", 1007821717),
    ("way", 1007821718),
    ("way", 1007821719),
    ("way", 1007821720),
    ("way", 1007821721),
    ("way", 1007821722),
    ("way", 1007821723),
    ("way", 1007821724),
    ("way", 1007821725),
    ("way", 1008209208),
    ("way", 1023582201),
    ("way", 1023582202),
];
/// Model XZ that lands on (`LAT`, `LON`).
pub const ANCHOR_X: f64 = 46.0;
pub const ANCHOR_Z: f64 = 48.0;
pub const GROUND_Y: i32 = 2;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
pub const SUPPRESS_HALF_X: f64 = 34.0;
pub const SUPPRESS_HALF_Z: f64 = 38.0;
pub const REACH_M: i32 = 55;
pub const HEIGHT: i32 = 73;

const TURN_DEG: f64 = -26.6;
const WALL: Block = SMOOTH_SANDSTONE;
const WHITE: Block = SMOOTH_QUARTZ;
const BASE: Block = CUT_SANDSTONE;
const RELIEF: Block = QUARTZ_BRICKS;
const RAIL: Block = DIORITE_WALL;
const COPPER: Block = WAXED_OXIDIZED_COPPER;
const RIB: Block = WAXED_OXIDIZED_CUT_COPPER;
const GOLD: Block = GOLD_BLOCK;
const GLASS: Block = GRAY_STAINED_GLASS;
const DARK: Block = POLISHED_DEEPSLATE;
/// Middle of the front between the two relief columns.
const MID: f64 = 0.6;

fn aw(x: i32, z: i32) -> (f64, f64) {
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    let (dx, dz) = (f64::from(x) + 0.5 - ANCHOR_X, f64::from(z) + 0.5 - ANCHOR_Z);
    (c * dx + s * dz, -s * dx + c * dz)
}

fn step(da: f64, dw: f64) -> Dir {
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    let (x, z) = (c * da - s * dw, s * da + c * dw);
    if x.abs() > z.abs() {
        if x > 0.0 {
            Dir::E
        } else {
            Dir::W
        }
    } else if z > 0.0 {
        Dir::S
    } else {
        Dir::N
    }
}

fn arch(d: f64, h: i32, r: f64, spring: i32) -> bool {
    d < r && (h <= spring || f64::from(h - spring) <= (r * r - d * d).sqrt() + 0.35)
}

/// Body blocks `(a0, a1, w0, w1, eaves)` of the nave, vestibule, choir and links (OSM outline).
const BLOCKS: [(f64, f64, f64, f64, i32); 8] = [
    (-19.0, 20.5, -8.0, 7.5, 21),
    (-13.6, 14.8, -26.2, -7.0, 22),
    (-12.0, 13.4, 7.0, 14.0, 21),
    (-15.4, 17.0, 13.6, 31.4, 24),
    (-5.0, 6.0, 21.7, 31.6, 27),
    // links behind the columns to the pavilions
    (-20.6, -13.0, -23.0, -15.4, 13),
    (14.0, 21.8, -23.0, -15.4, 13),
    (-19.0, 20.5, -16.0, -7.5, 14),
];

/// Highest wall standing over the point (a, w), 0 outside the body.
fn eaves(a: f64, w: f64) -> i32 {
    BLOCKS
        .iter()
        .filter(|r| a >= r.0 && a < r.1 && w >= r.2 && w < r.3)
        .map(|r| r.4)
        .max()
        .unwrap_or(0)
}

/// The nave, choir and links: pilasters, two rows of recessed windows, cornices, balustrade, roof.
fn body(a: f64, w: f64, h: i32) -> Option<Part> {
    let top = eaves(a, w);
    let open = |da: f64, dw: f64| eaves(a + da, w + dw) < h.min(top.max(1));
    // relief in front of the walls
    if top < h {
        for (da, dw) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
            let near = eaves(a + da, w + dw);
            if near >= h && (h == near || h == 14) {
                return Some(hung(SMOOTH_QUARTZ_STAIRS, step(da, dw)));
            }
        }
        if top > 0 && h == top + 1 {
            let edge = [(1.2, 0.0), (-1.2, 0.0), (0.0, 1.2), (0.0, -1.2)]
                .iter()
                .any(|&(x, y)| eaves(a + x, w + y) < top);
            if edge {
                let post = (a - MID).rem_euclid(5.0) < 1.1
                    && (w.rem_euclid(5.0) < 1.1
                        || eaves(a, w - 1.2) < top
                        || eaves(a, w + 1.2) < top);
                return Some(if post { b(WHITE) } else { Part::Joined(RAIL) });
            }
            return Some(b(COPPER));
        }
        if top > 0 && h == top + 2 {
            let edge = [(1.2, 0.0), (-1.2, 0.0), (0.0, 1.2), (0.0, -1.2)]
                .iter()
                .any(|&(x, y)| eaves(a + x, w + y) < top);
            let post = (a - MID).rem_euclid(5.0) < 1.1
                && (w.rem_euclid(5.0) < 1.1 || eaves(a, w - 1.2) < top || eaves(a, w + 1.2) < top);
            if edge && post {
                return Some(Part::Joined(RAIL));
            }
            // low copper roof, set back from the balustrade
            let inset = [(2.6, 0.0), (-2.6, 0.0), (0.0, 2.6), (0.0, -2.6)]
                .iter()
                .all(|&(x, y)| eaves(a + x, w + y) >= top);
            return inset.then(|| b(COPPER));
        }
        if top > 0 && h == top + 3 {
            let inset = [(5.0, 0.0), (-5.0, 0.0), (0.0, 5.0), (0.0, -5.0)]
                .iter()
                .all(|&(x, y)| eaves(a + x, w + y) >= top);
            return inset.then(|| b(COPPER));
        }
        return None;
    }
    if h <= 2 {
        return Some(b(BASE));
    }
    // face direction and distance behind it
    let mut face = None;
    for depth in 0..3 {
        let k = 1.05 * f64::from(depth + 1);
        let fw = open(0.0, -k) || open(0.0, k);
        let fa = open(-k, 0.0) || open(k, 0.0);
        if fw || fa {
            face = Some((depth, fw, fa));
            break;
        }
    }
    let Some((depth, fw, fa)) = face else {
        return Some(b(DARK));
    };
    if fw && fa && depth == 0 {
        return Some(b(WHITE));
    }
    let s = if fw { a - MID } else { w };
    let t = (s + 2.5).rem_euclid(5.0);
    let d = (t - 2.5).abs();
    let window = d < 1.05
        && (arch(d, h, 1.05, 11) && h >= 5 || (top >= 21 && arch(d, h, 1.05, 19) && h >= 17));
    if window {
        return match depth {
            0 => None,
            1 => Some(b(GLASS)),
            _ => Some(b(if h % 6 == 1 { GLOWSTONE } else { DARK })),
        };
    }
    let trim = h == 14
        || h >= top - 1
        || (d > 2.0 && h > 3)
        || (d < 1.7 && (h == 4 || h == 13 || h == 16));
    Some(b(if trim { WHITE } else { WALL }))
}

/// Temple portico: steps, six columns, inscription, pediment with its relief and figures.
fn portico(a: f64, w: f64, h: i32) -> Option<Part> {
    let x = (a - MID).abs();
    // steps up to the floor at h = 3
    if x < 10.6 && (-38.0..-32.0).contains(&w) {
        let half = (((w + 38.0).floor() as i32) + 1).clamp(1, 6);
        let full = half / 2;
        return if h <= full {
            Some(b(BASE))
        } else if h == full + 1 && half % 2 == 1 {
            Some(stair(SMOOTH_SANDSTONE_STAIRS, step(0.0, 1.0)))
        } else {
            None
        };
    }
    if !(-33.2..-26.0).contains(&w) || x > 11.0 {
        return None;
    }
    if h <= 3 {
        return (x < 10.4 && w >= -32.0).then(|| b(BASE));
    }
    // columns: six in front, two more behind the outer ones
    let col = [-9.0, -5.4, -1.8, 1.8, 5.4, 9.0]
        .iter()
        .any(|c| (a - MID - c).abs() < 0.62);
    let row = (-32.0..-30.8).contains(&w) || ((-28.6..-27.4).contains(&w) && x > 8.0);
    if h <= 13 {
        if col && row {
            return Some(if h == 4 || h == 13 {
                b(WHITE)
            } else {
                b(QUARTZ_PILLAR)
            });
        }
        return None;
    }
    if w < -32.0 {
        return (h == 16 && x < 10.4).then(|| hung(SMOOTH_QUARTZ_STAIRS, step(0.0, 1.0)));
    }
    match h {
        14 => (x < 10.0).then(|| b(WHITE)),
        // the inscription frieze
        15 => (x < 10.0).then(|| {
            b(if x < 8.5 && (x * 1.4) as i32 % 2 == 0 {
                CHISELED_QUARTZ_BLOCK
            } else {
                WALL
            })
        }),
        16 => (x < 10.4).then(|| b(WHITE)),
        17..=21 => {
            let half = 10.4 - f64::from(h - 17) * 2.2;
            if x >= half {
                return None;
            }
            let rim = x >= half - 1.8;
            if w < -30.8 && !rim {
                return None;
            }
            // relief in the tympanum
            Some(b(if rim {
                WHITE
            } else if w < -29.8 && (x as i32 + h) % 2 == 0 {
                RELIEF
            } else {
                WALL
            }))
        }
        22 => (x < 1.0 && w < -30.0).then(|| b(WHITE)),
        23 => (x < 0.7 && w < -30.0).then_some(Part::Joined(RAIL)),
        24 => (x < 0.7 && w < -30.0).then(|| b(END_ROD)),
        _ => None,
    }
}

/// Attic behind the pediment with its four allegories, and the two angels beside the steps.
fn figures(a: f64, w: f64, h: i32) -> Option<Part> {
    let x = (a - MID).abs();
    if (-26.2..-25.0).contains(&w) && ((x - 5.0).abs() < 0.6 || (x - 9.0).abs() < 0.6) {
        return match h {
            23 => Some(b(WHITE)),
            24 => Some(Part::Joined(RAIL)),
            25 => Some(b(END_ROD)),
            _ => None,
        };
    }
    let r = (x - 11.4).hypot(w + 34.5);
    match h {
        1..=4 if r < 1.5 => Some(b(BASE)),
        5 | 6 if r < 1.1 => Some(b(WHITE)),
        7 if r < 1.6 && r > 0.5 && (w + 34.5).abs() < 0.6 => Some(b(WHITE)),
        7 if r < 0.8 => Some(b(WHITE)),
        8 if r < 0.8 => Some(Part::Joined(RAIL)),
        _ => None,
    }
}

/// The two relief columns with their pedestals, gilt eagles and lanterns.
fn column(a: f64, w: f64, h: i32) -> Option<Part> {
    let ca = if a < MID { -17.1 } else { 18.4 };
    let (da, dw) = (a - ca, w + 25.2);
    let r = da.hypot(dw);
    let sq = da.abs().max(dw.abs());
    match h {
        1..=2 => (sq < 3.0).then(|| b(BASE)),
        3..=8 => (sq < 2.5).then(|| b(if h == 8 || sq < 1.6 { WHITE } else { BASE })),
        9 => (sq < 2.8).then(|| b(WHITE)),
        10 => (r < 2.6).then(|| b(WHITE)),
        11..=37 => {
            // the spiral relief: a band winding once every 5 m
            let turn = dw.atan2(da) / std::f64::consts::TAU;
            let phase = (f64::from(h) / 4.0 + turn).rem_euclid(1.0);
            (r < 2.05).then(|| {
                b(if phase < 0.28 {
                    BASE
                } else if phase < 0.65 {
                    RELIEF
                } else {
                    WHITE
                })
            })
        }
        38 => (r < 2.4).then(|| b(WHITE)),
        39 => (sq < 2.7).then(|| b(WHITE)),
        // gilt eagles at the four corners of the platform
        40 => {
            if sq < 3.0 && da.abs() > 1.5 && dw.abs() > 1.5 {
                Some(b(GOLD))
            } else {
                (sq < 2.0).then(|| b(WHITE))
            }
        }
        41 => {
            if sq < 3.0 && da.abs() > 2.0 && dw.abs() > 2.0 {
                Some(b(GOLD))
            } else {
                (sq < 2.6).then_some(Part::Joined(RAIL))
            }
        }
        // lantern: a lamp behind four openings
        42..=45 => {
            if r < 0.8 {
                Some(b(GLOWSTONE))
            } else {
                (r < 1.8 && (h == 45 || (da.abs() > 0.6 && dw.abs() > 0.6))).then(|| b(WHITE))
            }
        }
        46 => (r < 2.1).then(|| b(RIB)),
        47 => (r < 1.8).then(|| b(COPPER)),
        48 => (r < 1.3).then(|| b(COPPER)),
        49 => (r < 0.8).then(|| b(GOLD)),
        50 => (r < 0.8).then(|| b(END_ROD)),
        _ => None,
    }
}

/// The two side pavilions: through arch, clock storey, open top and curved copper cap.
fn pavilion(a: f64, w: f64, h: i32) -> Option<Part> {
    let ca = if a < MID { -26.5 } else { 27.8 };
    let (da, dw) = (a - ca, w + 19.7);
    let (hx, hw) = (6.2, 4.5);
    let (x, y) = (da.abs(), dw.abs());
    let inward = if x / hx >= y / hw {
        step(-da.signum(), 0.0)
    } else {
        step(0.0, -dw.signum())
    };
    // cornices one cell out
    if x >= hx || y >= hw {
        let near = x < hx + 1.0 && y < hw + 1.0;
        return (near && (h == 14 || h == 24)).then(|| hung(SMOOTH_QUARTZ_STAIRS, inward));
    }
    let front = y > hw - 1.2;
    let side = x > hx - 1.2;
    let corner = x > hx - 1.7 && y > hw - 1.7;
    match h {
        1..=2 => {
            if arch(x, h, 2.6, 8) {
                None
            } else {
                Some(b(BASE))
            }
        }
        3..=13 => {
            // the passage runs front to back
            if arch(x, h, 2.6, 8) {
                return None;
            }
            if side && y < 1.0 && (5..=10).contains(&h) {
                return None;
            }
            if side && y < 1.0 {
                return Some(b(WHITE));
            }
            let pil = (x - 3.9).abs() < 0.6 || corner;
            Some(b(if pil || h == 13 || arch(x, h, 3.6, 8) && front {
                WHITE
            } else {
                WALL
            }))
        }
        14..=23 => {
            let t = if front { x } else { y };
            let window = arch(t, h, 1.4, 20) && h >= 17;
            if window && (front || side) {
                let depth = if front { hw - y } else { hx - x };
                if depth < 1.1 {
                    return None;
                }
                return Some(b(GLASS));
            }
            // clock under the curved gable
            if front && (21..=23).contains(&h) && x < 1.6 {
                let face = (x * x + f64::from((h - 22) * (h - 22))).sqrt();
                return Some(b(if face < 0.6 { GOLD } else { BLACK_CONCRETE }));
            }
            Some(b(if corner || h == 15 || h == 23 || (front && window) {
                WHITE
            } else {
                WALL
            }))
        }
        24 => Some(b(WHITE)),
        25..=28 => {
            // the open bell storey with scrolls
            let inset = 1.4 + f64::from(h - 25) * 0.15;
            if x < hx - inset && y < hw - inset {
                if arch(x.min(y), h, 1.3, 26) {
                    let core = x < hx - inset - 1.3 && y < hw - inset - 1.3;
                    return core.then(|| b(GLOWSTONE));
                }
                return Some(b(if h == 28 { WHITE } else { WALL }));
            }
            if corner && h == 25 {
                return Some(b(WHITE));
            }
            (corner && h == 26).then_some(Part::Joined(RAIL))
        }
        29..=33 => {
            let k = [(5.4, 4.2), (5.0, 3.8), (3.8, 2.9), (2.4, 2.0), (1.4, 1.2)][(h - 29) as usize];
            (x < k.0 && y < k.1).then(|| b(if h == 29 { RIB } else { COPPER }))
        }
        34 => (x < 0.8 && y < 0.8).then(|| b(WHITE)),
        35 => (x < 0.6 && y < 0.6).then(|| b(END_ROD)),
        _ => None,
    }
}

/// The oval drum, dome, lantern and cross.
fn dome(a: f64, w: f64, h: i32) -> Option<Part> {
    if h < 22 {
        return None;
    }
    let (da, dw) = (a - MID, w);
    let (ra, rw) = (12.8, 14.2);
    let q = (da / ra).hypot(dw / rw);
    let r = da.hypot(dw);
    let th = (dw / rw).atan2(da / ra).to_degrees();
    // eight bays of 45 degrees, windows on the axes, column pairs between
    let off = (th + 22.5).rem_euclid(45.0) - 22.5;
    let arc = off.abs().to_radians() * 13.4;
    let pier = arc > 3.4;
    let inward = step(-da, -dw);
    match h {
        22..=24 => (q < 1.14).then(|| b(if h == 24 { WHITE } else { WALL })),
        25..=37 => {
            if pier && (1.0..1.17).contains(&q) && (arc - 4.6).abs() < 0.75 {
                return Some(b(if h == 25 || h >= 36 {
                    WHITE
                } else {
                    QUARTZ_PILLAR
                }));
            }
            if (1.0..1.1).contains(&q) && h == 37 {
                return Some(hung(SMOOTH_QUARTZ_STAIRS, inward));
            }
            if q >= 1.0 {
                return None;
            }
            let window = arch(arc, h, 2.0, 32) && h >= 27;
            if window {
                return match q {
                    q if q > 0.91 => None,
                    q if q > 0.82 => Some(b(if arc < 0.55 || h == 31 {
                        LIGHT_GRAY_STAINED_GLASS
                    } else {
                        GLASS
                    })),
                    _ => (q > 0.74 && h % 5 == 3).then(|| b(GLOWSTONE)),
                };
            }
            if q < 0.82 {
                return None;
            }
            Some(b(if arch(arc, h, 2.8, 32) && h >= 27 || h == 36 {
                WHITE
            } else {
                WALL
            }))
        }
        38 => (q < 1.19 && q > 0.8).then(|| b(WHITE)),
        39..=41 => {
            if pier && (0.98..1.12).contains(&q) && (arc - 4.6).abs() < 0.75 {
                return Some(match h {
                    39 => b(WHITE),
                    40 => Part::Joined(RAIL),
                    _ => b(END_ROD),
                });
            }
            (q < 0.98 && q > 0.8).then(|| b(if h == 41 { WHITE } else { WALL }))
        }
        42..=57 => {
            let k = f64::from(h - 42) / 16.6;
            let out = 0.97 * (1.0 - k * k).max(0.0).sqrt();
            // oval windows with white frames on the four axes
            let axis = (th + 45.0).rem_euclid(90.0) - 45.0;
            let lu = axis.abs().to_radians() * 12.0;
            let oval = (lu / 2.3).hypot(f64::from(h - 46) / 2.8);
            if oval <= 1.0 && q < out + 0.09 && q > out - 0.2 {
                return Some(b(if oval > 0.55 { WHITE } else { GLASS }));
            }
            let inner = out - if h >= 53 { 0.45 } else { 0.17 };
            if q > out || (q < inner && h < 57) {
                return None;
            }
            let rib = (th.rem_euclid(22.5) - 11.25).abs() > 9.6;
            Some(b(if rib { RIB } else { COPPER }))
        }
        58 => (r < 4.2).then(|| b(WHITE)),
        59..=63 => {
            if r < 1.2 {
                return Some(b(GLOWSTONE));
            }
            if r < 2.7 {
                let glass = (r > 1.8) && (60..=62).contains(&h);
                let post = (da.atan2(dw).to_degrees().rem_euclid(45.0) - 22.5).abs() < 9.0;
                return if glass && !post { None } else { Some(b(WHITE)) };
            }
            (r < 3.8 && h == 59).then_some(Part::Joined(RAIL))
        }
        64 => (r < 3.4).then(|| b(RIB)),
        65 => (r < 2.8).then(|| b(COPPER)),
        66 => (r < 2.0).then(|| b(COPPER)),
        67 => (r < 1.3).then(|| b(COPPER)),
        68 => (r < 0.8).then(|| b(COPPER)),
        69 => (r < 1.2).then(|| b(GOLD)),
        70 => (r < 0.75).then(|| b(GOLD)),
        71 => (da.abs() < 1.7 && dw.abs() < 0.75).then(|| b(GOLD)),
        72 => (r < 0.75).then(|| b(GOLD)),
        _ => None,
    }
}

/// The small cupola over the high altar end.
fn cupola(a: f64, w: f64, h: i32) -> Option<Part> {
    let r = (a - MID).hypot(w - 26.7);
    match h {
        28..=30 => (r < 2.2).then(|| b(WHITE)),
        31 => (r < 2.5).then(|| b(RIB)),
        32 => (r < 1.6).then(|| b(COPPER)),
        33 => (r < 0.8).then(|| b(GOLD)),
        _ => None,
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    for x in 0..=100 {
        for z in 0..=100 {
            let (a, w) = aw(x, z);
            if !(-36.0..=38.0).contains(&a) || !(-39.0..=34.0).contains(&w) {
                continue;
            }
            // foundation under whatever stands on the ground
            let foot = |a: f64, w: f64| {
                portico(a, w, 1)
                    .or_else(|| column(a, w, 1))
                    .or_else(|| figures(a, w, 1))
                    .is_some()
                    || eaves(a, w) > 0
                    || pavilion(a, w, 1).is_some()
                    || ((a - MID).abs() < 9.4 && (-32.0..-26.0).contains(&w))
            };
            if foot(a, w) {
                for y in 0..=GROUND_Y {
                    g.set(x, y, z, b(BASE));
                }
            }
            for h in 1..HEIGHT {
                let part = dome(a, w, h)
                    .or_else(|| column(a, w, h))
                    .or_else(|| portico(a, w, h))
                    .or_else(|| figures(a, w, h))
                    .or_else(|| {
                        if (a - MID).abs() > 20.3 && w < -14.0 {
                            pavilion(a, w, h)
                        } else {
                            None
                        }
                    })
                    .or_else(|| cupola(a, w, h))
                    .or_else(|| body(a, w, h));
                if let Some(part) = part {
                    g.set(x, GROUND_Y + h, z, part);
                }
            }
        }
    }
    drop_floating(&mut g, GROUND_Y, 12);
    finish(&g)
}
