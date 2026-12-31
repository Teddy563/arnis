//! Gloriette in the Schoenbrunn palace park (Vienna, Q873139), x east, y up, z south.
//!
//! The colonnade of 1775 by Johann Ferdinand Hetzendorf von Hohenberg on the hill above the palace
//! (de Wikipedia "Gloriette (Wien)": 84.3 m long, 135.3 m with the stairs, 14.6 m wide, 25.95 m
//! high): eleven arches, the three middle ones glazed (the cafe), two open wings of four arches
//! with paired columns, a flat viewing roof behind a balustrade with urns, the inscription attic
//! crowned by the imperial eagle, and a long flight of steps at each end. Masses follow the OSM way
//! 22893165 and its building:part ways (wings 15 m, centre 19 m). Proportions after the Commons photo
//! "Gloriette Schoenbrunn, 2013-10-16".
//!
//! The long axis runs 19.9 degrees east toward south; the front (-w) looks down to the palace. The
//! model is a function of (a, w, h) sampled on the world grid, so arches are not smeared by a turn.

use super::kit::*;

/// Middle of the OSM outline, on the axis of the wings.
pub const LAT: f64 = 48.1782672;
pub const LON: f64 = 16.3087267;
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 807556544),
    ("way", 807556545),
    ("way", 807556546),
    ("way", 807556547),
    ("way", 807556548),
    ("way", 807556549),
    ("way", 807556550),
];
/// Model XZ that lands on (`LAT`, `LON`).
pub const ANCHOR_X: f64 = 70.0;
pub const ANCHOR_Z: f64 = 40.0;
pub const GROUND_Y: i32 = 2;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
pub const SUPPRESS_HALF_X: f64 = 66.0;
pub const SUPPRESS_HALF_Z: f64 = 32.0;
pub const REACH_M: i32 = 75;
pub const HEIGHT: i32 = 27;

const TURN_DEG: f64 = 19.9;
const STONE: Block = SMOOTH_SANDSTONE;
const WHITE: Block = SMOOTH_QUARTZ;
const BASE: Block = CUT_SANDSTONE;
const RAIL: Block = DIORITE_WALL;
const EAGLE: Block = POLISHED_BLACKSTONE;
const GLASS: Block = GRAY_STAINED_GLASS;

/// Floor of the colonnade above the ground (m).
const FLOOR: i32 = 3;
/// Half length of the building without the stairs, and of the middle block.
const END: f64 = 42.0;
const MID: f64 = 13.7;
/// Half depth of the wings.
const WING: f64 = 3.4;

/// (a along the front, w away from the palace) of the centre of the world cell (x, z).
fn aw(x: i32, z: i32) -> (f64, f64) {
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    let (dx, dz) = (f64::from(x) + 0.5 - ANCHOR_X, f64::from(z) + 0.5 - ANCHOR_Z);
    (c * dx + s * dz, -s * dx + c * dz)
}

/// The world step closest to the (a, w) direction.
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

/// Whether (distance from the arch axis, height) lies inside a round-headed opening.
fn arch(d: f64, h: i32, r: f64, spring: i32) -> bool {
    d < r && (h <= spring || f64::from(h - spring) <= (r * r - d * d).sqrt() + 0.35)
}

/// The colonnade floor, the front steps and the end flights.
fn ground(a: f64, w: f64, h: i32) -> Option<Part> {
    let x = a.abs();
    // terrace under the whole building
    let under = (x <= END && (-WING - 1.0..=WING + 0.6).contains(&w))
        || (x <= MID && (-6.8..=3.4).contains(&w));
    if under {
        return match h.cmp(&FLOOR) {
            std::cmp::Ordering::Less => Some(b(BASE)),
            std::cmp::Ordering::Equal => Some(b(if x.rem_euclid(4.0) < 2.0 {
                WHITE
            } else {
                STONE
            })),
            _ => None,
        };
    }
    // front steps, narrowing toward the top
    if x <= MID && (-13.8..-6.8).contains(&w) {
        let half = ((w + 13.8).floor() as i32 + 1).min(2 * FLOOR);
        let rail = x > MID - 1.2 || (x - 6.5).abs() < 0.6;
        return steps(h, half, rail, step(0.0, 1.0));
    }
    // end flights: one half block down every 3.9 m
    if x > END && x <= 65.5 && (-WING..=WING).contains(&w) {
        let half = ((65.5 - x) / 23.5 * f64::from(2 * FLOOR))
            .ceil()
            .clamp(1.0, f64::from(2 * FLOOR)) as i32;
        let rail = w.abs() > WING - 1.2;
        return steps(h, half, rail, step(if a > 0.0 { -1.0 } else { 1.0 }, 0.0));
    }
    None
}

/// A step column `half` half blocks high.
fn steps(h: i32, half: i32, rail: bool, up: Dir) -> Option<Part> {
    let full = half / 2;
    if rail {
        let top = (half + 1) / 2;
        return if h <= top {
            Some(b(STONE))
        } else if h == top + 1 {
            Some(Part::Joined(RAIL))
        } else {
            None
        };
    }
    if h < full || (h == full && half % 2 == 1) {
        Some(b(STONE))
    } else if h == full {
        Some(b(WHITE))
    } else if h == full + 1 && half % 2 == 1 {
        Some(stair(SMOOTH_QUARTZ_STAIRS, up))
    } else {
        None
    }
}

/// The urn standing in a niche, `d` metres from its middle.
fn urn(h: i32, d: f64) -> Option<Part> {
    match h {
        5 if d < 0.6 => Some(b(WHITE)),
        6 if d < 0.6 => Some(Part::Joined(RAIL)),
        7 if d < 0.6 => Some(b(END_ROD)),
        _ => None,
    }
}

/// The two open wings: four arches on paired columns, entablature, balustrade and urns.
fn wing(a: f64, w: f64, h: i32) -> Option<Part> {
    let x = a.abs();
    let face = w.abs() > WING - 1.2;
    let out = w.abs() > WING && w.abs() <= WING + 1.0;
    let end_pier = x > 37.6;
    // four arches between 15.6 and 37.6
    let t = (x - 15.6).rem_euclid(5.5);
    let d = (t - 2.75).abs();
    if out {
        let inner = if w < 0.0 {
            step(0.0, 1.0)
        } else {
            step(0.0, -1.0)
        };
        return (h == 13).then(|| hung(SMOOTH_QUARTZ_STAIRS, inner));
    }
    if w.abs() > WING {
        return None;
    }
    let open = (15.6..37.6).contains(&x) && arch(d, h, 2.0, 9);
    match h {
        _ if h <= FLOOR => None,
        4..=11 if end_pier => {
            if face && (5..=8).contains(&h) && (x - 39.8).abs() < 1.1 {
                urn(h, (x - 39.8).abs())
            } else if x > END {
                None
            } else {
                Some(b(if h == 9 { WHITE } else { STONE }))
            }
        }
        4 if open && face => Some(Part::Joined(RAIL)),
        4..=12 if open => None,
        4..=8 => {
            // columns: front and back row only, the walk between them stays open
            let col = d > 2.0 || x < 15.6;
            if col && (face || x < 15.6) {
                Some(b(if h == 4 || h == 8 {
                    WHITE
                } else {
                    QUARTZ_PILLAR
                }))
            } else {
                None
            }
        }
        9..=11 => Some(b(
            if d < 2.9 && h == 11 && d < 0.6 || d < 2.9 && d > 2.0 && h == 9 {
                WHITE
            } else {
                STONE
            },
        )),
        12 => Some(b(STONE)),
        13 => Some(b(WHITE)),
        14 if face => {
            if d > 2.2 || x > 37.6 {
                Some(b(WHITE))
            } else {
                Some(Part::Joined(RAIL))
            }
        }
        // urns over every pair of columns
        15 if face && (d > 2.4 || (x - 40.5).abs() < 0.8) => Some(Part::Joined(RAIL)),
        16 if face && (d > 2.4 || (x - 40.5).abs() < 0.8) => {
            Some(Part::Slab(SMOOTH_QUARTZ_SLAB, false))
        }
        _ => None,
    }
}

/// The middle block: three glazed arches, the lit hall, the attic and the eagle.
fn middle(a: f64, w: f64, h: i32) -> Option<Part> {
    let x = a.abs();
    let front = -6.8;
    let rear = 3.4;
    // relief outside the faces
    if w < front && w >= front - 1.0 {
        let inner = step(0.0, 1.0);
        return match h {
            16 | 21 => Some(hung(SMOOTH_QUARTZ_STAIRS, inner)),
            _ => None,
        };
    }
    if w > rear && w <= rear + 1.0 {
        return (h == 16 || h == 21).then(|| hung(SMOOTH_QUARTZ_STAIRS, step(0.0, -1.0)));
    }
    if !(front..=rear).contains(&w) || h <= FLOOR {
        return None;
    }
    let wall = w < front + 1.2 || w > rear - 1.2;
    let side = x > MID - 1.2;
    // three arches, axes at -6, 0, 6
    let d = if x < 3.0 { x } else { (x - 6.0).abs() };
    let open = x < 9.0 && arch(d, h, 2.3, 11);
    if h <= 14 {
        if open && wall {
            // the glass sits one block behind the face, with white mullions
            let pane = if w < 0.0 {
                w > front + 0.9
            } else {
                w < rear - 0.9
            };
            if !pane {
                return None;
            }
            return Some(b(if d < 0.55 || h == 11 || h == 7 {
                LIGHT_GRAY_STAINED_GLASS
            } else {
                GLASS
            }));
        }
        if open {
            return None;
        }
        if wall || side {
            // niches in the outer piers
            if w < front + 1.2 && (x - 11.6).abs() < 1.1 && (5..=8).contains(&h) {
                return urn(h, (x - 11.6).abs());
            }
            // paired columns between and beside the windows
            if x < 9.6 && d > 2.3 && h <= 10 {
                return Some(b(if h == 4 || h == 10 {
                    WHITE
                } else {
                    QUARTZ_PILLAR
                }));
            }
            return Some(b(if h == 11 && x >= 9.0 { WHITE } else { STONE }));
        }
        // hanging lamps of the cafe
        return (h == 14 && d < 0.8 && (w + 1.5).abs() < 1.0).then(|| b(GLOWSTONE));
    }
    match h {
        15 => Some(b(STONE)),
        16 => Some(b(WHITE)),
        17..=20 if wall || side => {
            // inscription: a white tablet with gilt letters
            if w < 0.0 && x < 8.0 && (18..=19).contains(&h) {
                Some(b(if h == 19 && ((x * 1.3) as i32) % 2 == 0 {
                    GOLD_BLOCK
                } else {
                    WHITE
                }))
            } else {
                Some(b(STONE))
            }
        }
        20 => Some(b(STONE)),
        21 => Some(b(WHITE)),
        _ => None,
    }
}

/// The sculpture on the attic: two seated figures with trophies, the globe and the spread eagle.
fn crown(a: f64, w: f64, h: i32) -> Option<Part> {
    let x = a.abs();
    let line = (-5.6..-3.9).contains(&w);
    if !line {
        // urns at the attic corners
        let corner = (x - 12.8).abs() < 0.8 && ((w + 6.0).abs() < 0.8 || (w - 2.6).abs() < 0.8);
        return match h {
            22 if corner => Some(Part::Joined(RAIL)),
            23 if corner => Some(Part::Slab(SMOOTH_QUARTZ_SLAB, false)),
            _ => None,
        };
    }
    match h {
        22 if x < 9.5 => Some(b(WHITE)),
        23 if (5.0..8.5).contains(&x) => Some(b(WHITE)),
        24 if (5.8..6.9).contains(&x) => Some(b(WHITE)),
        23 if x < 1.6 => Some(b(GOLD_BLOCK)),
        24 if x < 1.1 => Some(b(EAGLE)),
        // wings raised
        25 if x < 2.8 => Some(b(EAGLE)),
        26 if x > 1.8 && x < 2.8 => Some(b(EAGLE)),
        26 if x < 0.6 => Some(b(GOLD_BLOCK)),
        _ => None,
    }
}

/// White trophy groups where the end flights meet the terrace.
fn trophy(a: f64, w: f64, h: i32) -> Option<Part> {
    let r = (a.abs() - 47.0).hypot(w + 4.6);
    let (limit, part) = match h {
        1..=4 => (2.0, b(BASE)),
        5 | 6 => (1.8, b(WHITE)),
        7 => (1.2, b(WHITE)),
        8 => (0.8, Part::Joined(RAIL)),
        9 => (0.8, b(END_ROD)),
        _ => return None,
    };
    (r < limit).then_some(part)
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    for x in 0..=140 {
        for z in 0..=80 {
            let (a, w) = aw(x, z);
            for h in -GROUND_Y..HEIGHT {
                let hh = h.max(0);
                let upper = if h <= 0 {
                    None
                } else if a.abs() <= MID {
                    if h >= 22 {
                        crown(a, w, h)
                    } else {
                        middle(a, w, h)
                    }
                } else if a.abs() <= END {
                    wing(a, w, h)
                } else {
                    None
                };
                let part = upper
                    .or_else(|| trophy(a, w, hh))
                    .or_else(|| ground(a, w, hh));
                // below ground only what stands on the ground has a footing
                let part = if h <= 0 { part.map(|_| b(BASE)) } else { part };
                if let Some(part) = part {
                    g.set(x, GROUND_Y + h, z, part);
                }
            }
        }
    }
    finish(&g)
}
