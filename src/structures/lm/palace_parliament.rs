//! Palace of the Parliament / Casa Poporului (Bucharest, Q164150), x east, y up, z south.
//!
//! Real: about 270 m (front, N-S) x 240 m (E-W), 84 m above ground, cream Ruschita marble; architect
//! Anca Petrescu, 1984-1997. Sources: Wikipedia (en, ro), Wikidata Q164150, OSM relation 2230391 (outline,
//! two courtyards) and the building:part ways 283976783 (58 m) and 232360843 (86 m); facade rhythm and
//! storey heights read from Commons photos of the east and north fronts, fitted to the 84 m.
//!
//! Drawn at the size the One World map shows it: the map is 0.81 blocks per metre across the ground here and
//! one per metre upwards. A model at one cell per metre would lose or double every fifth column of its
//! windows on the way, so the building is laid out in map blocks (u east, v south) and `spread` stretches
//! it back to metres so that the placement returns exactly these blocks. The 3.6 degree turn is two shears
//! whose one-cell steps fall on pilasters, never inside a window.
//!
//! Tiers (m): lower body 35 to the main cornice all round; corner pavilions and their oblique arms carry a
//! set-back arched attic to 47; the C-shaped upper wing 55, its two east end blocks 59; the tall block 84
//! between corner towers of 88. East front from the axis outwards: portico of giant columns with the balcony
//! terrace, stair and carriage ramps, three deep arches, a pier, four deep arches, two flat bays, the
//! oblique arm, the pavilion.

use super::kit::*;
use std::collections::HashMap;

/// Point on the ground the model anchor is pinned to: the OSM outline centroid.
pub const LAT: f64 = 44.427432;
pub const LON: f64 = 26.0871924;
/// OSM elements the model replaces besides those tagged `wikidata=Q164150`: the two building:parts.
pub const OSM_IDS: &[(&str, u64)] = &[("way", 283976783), ("way", 232360843)];
/// Model XZ that lands on (`LAT`, `LON`).
pub const ANCHOR_X: f64 = 112.0;
pub const ANCHOR_Z: f64 = 160.0;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 145.0;
pub const SUPPRESS_HALF_Z: f64 = 155.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 200;
pub const HEIGHT: i32 = 99;

/// Map blocks per metre across the ground, as the placement measures them at `LAT` in the One World.
const MAP_SCALE: f64 = 0.81;
/// Tangent of the outline's bearing, 3.6 degrees clockwise from east.
const TURN: f64 = 0.0629;
/// The outline centroid in the layout frame; it is pinned to `LAT`/`LON`.
const PIVOT: (i32, i32) = (87, 124);
/// Layout extent (blocks) and the building axis: it runs between cells 117 and 118 in v.
const W: i32 = 200;
const D: i32 = 240;
const AXIS: i32 = 118;

// Tier heights above ground (m).
const BODY: i32 = 35;
const ATTIC: i32 = 47;
const WING: i32 = 55;
const WING_END: i32 = 59;
const TALL: i32 = 84;
const TOWER: i32 = 88;
const PORCH: i32 = 27;
/// Rows carrying a floor inside.
const FLOORS: [i32; 13] = [0, 6, 13, 18, 24, 34, 39, 43, 47, 51, 55, 63, 70];

type Rect = (i32, i32, i32, i32);
/// Corner pavilions: u0, u1, v0, v1 (ends open), NE, SE, NW, SW.
const PAVILIONS: [Rect; 4] = [
    (171, 193, 6, 28),
    (171, 193, 208, 230),
    (8, 32, 6, 30),
    (8, 32, 204, 228),
];
/// The C-shaped upper wing.
const WINGS: [Rect; 5] = [
    (70, 147, 40, 59),
    (50, 85, 45, 63),
    (50, 77, 45, 97),
    (131, 150, 40, 203),
    (50, 147, 184, 203),
];
const WING_ENDS: [Rect; 2] = [(145, 167, 44, 66), (145, 167, 170, 192)];
const TALL_BLOCK: Rect = (131, 149, 75, 161);
const TOWERS: [Rect; 2] = [(131, 153, 75, 90), (131, 153, 146, 161)];
/// The lower body: the main block, its strips west of it and the south frontispiece.
const BODIES: [Rect; 4] = [
    (34, 170, 34, 206),
    (30, 34, 142, 206),
    (30, 34, 90, 142),
    (88, 116, 206, 212),
];
const WEST_PORCH: Rect = (10, 30, 90, 142);
/// Glazed roof over the great hall between the courtyards.
const HALL: Rect = (104, 126, 108, 128);

/// Northern and southern courtyards (OSM inner rings 167231786 and 178309073), metres in the square frame.
const COURT_N: &[(f64, f64)] = &[
    (93.1, 88.6),
    (93.0, 113.2),
    (100.4, 113.6),
    (103.8, 116.0),
    (105.0, 119.7),
    (133.6, 119.8),
    (135.0, 115.3),
    (138.5, 113.5),
    (143.9, 113.0),
    (144.8, 80.7),
    (141.9, 80.6),
    (141.0, 86.4),
    (139.6, 92.0),
    (137.4, 97.0),
    (133.2, 101.8),
    (127.8, 104.9),
    (120.1, 106.3),
    (113.0, 105.5),
    (106.9, 102.3),
    (101.5, 97.3),
    (98.1, 92.0),
    (96.6, 87.6),
    (96.0, 81.9),
    (93.1, 82.0),
];
const COURT_S: &[(f64, f64)] = &[
    (82.9, 216.2),
    (82.9, 184.2),
    (91.3, 184.1),
    (91.3, 173.1),
    (98.0, 172.9),
    (101.4, 171.1),
    (104.4, 168.2),
    (133.3, 167.7),
    (137.4, 171.7),
    (140.0, 172.7),
    (144.9, 172.7),
    (145.0, 183.0),
    (152.7, 182.9),
    (153.0, 216.9),
    (145.0, 216.9),
    (145.0, 209.5),
    (135.6, 209.4),
    (135.4, 196.4),
    (133.4, 193.1),
    (129.0, 192.2),
    (106.6, 192.4),
    (102.2, 194.2),
    (100.4, 197.5),
    (100.4, 209.8),
    (92.3, 210.0),
    (92.4, 216.0),
];

const WALL: Block = SMOOTH_SANDSTONE;
const RUSTIC: Block = CUT_SANDSTONE;
/// Light accents: ledges, bases and the caps of cornices and balustrades. All else is cream.
const TRIM: Block = SMOOTH_QUARTZ;
const LAMP: Block = GLOWSTONE;
const RAIL: Part = Part::Joined(SANDSTONE_WALL);
const SLAB_TOP: Part = Part::Slab(SMOOTH_QUARTZ_SLAB, true);
const SLAB_LOW: Part = Part::Slab(SMOOTH_QUARTZ_SLAB, false);

fn inside(poly: &[(f64, f64)], u: i32, v: i32) -> bool {
    // Metres in the square frame of the OSM survey, whose axis is v = 145.
    let p = (
        (f64::from(u) + 0.5 - 3.0) / 0.8105,
        (f64::from(v - AXIS) + 0.5) / 0.8105 + 145.0,
    );
    let mut hit = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (a, q) = (poly[i], poly[j]);
        if (a.1 > p.1) != (q.1 > p.1) && p.0 < (q.0 - a.0) * (p.1 - a.1) / (q.1 - a.1) + a.0 {
            hit = !hit;
        }
        j = i;
    }
    hit
}

fn within(r: Rect, u: i32, v: i32) -> bool {
    (r.0..r.1).contains(&u) && (r.2..r.3).contains(&v)
}

/// An oblique wall: its outermost cells have `u + s * v == c`, and the outside lies on side `out` of that line.
struct Oblique {
    s: i32,
    c: i32,
    out: i32,
    /// First and last cell column (u).
    u: (i32, i32),
}

const fn oblique(s: i32, c: i32, out: i32, u: (i32, i32)) -> Oblique {
    Oblique { s, c, out, u }
}

/// Outer and inner oblique walls of the four arms, NE, SE, NW, SW, and the box each arm lies in.
const OBLIQUES: [Oblique; 8] = [
    oblique(1, 212, 1, (170, 184)),
    oblique(1, 187, -1, (153, 170)),
    oblique(-1, -23, 1, (170, 184)),
    oblique(-1, -51, -1, (154, 170)),
    oblique(-1, 13, 1, (32, 46)),
    oblique(-1, -13, -1, (17, 33)),
    oblique(1, 250, 1, (32, 44)),
    oblique(1, 221, -1, (17, 29)),
];
const ARMS: [Rect; 4] = [
    (153, 185, 17, 44),
    (154, 185, 192, 219),
    (17, 47, 17, 47),
    (17, 45, 191, 220),
];

fn in_arm(i: usize, u: i32, v: i32) -> bool {
    within(ARMS[i], u, v)
        && OBLIQUES[2 * i..2 * i + 2]
            .iter()
            .all(|o| (u + o.s * v - o.c) * o.out <= 0)
}

/// Whether the cell is one of the wall cells of an oblique wall.
fn on_oblique(u: i32, v: i32) -> bool {
    (0..4).any(|i| in_arm(i, u, v))
        && OBLIQUES.iter().any(|o| {
            (o.u.0..=o.u.1).contains(&u) && (-3..=0).contains(&((u + o.s * v - o.c) * o.out))
        })
}

/// Height above ground of the stepped mass at every cell; 0 outside and in the courtyards.
struct Field(Vec<i32>);

impl Field {
    fn build() -> Field {
        let raw = Field((0..W * D).map(|i| Self::raw(i / D, i % D)).collect());
        // The attic stands one cell behind the main cornice.
        let open = |u: i32, v: i32| (-1..=1).any(|a| (-1..=1).any(|b| raw.at(u + a, v + b) == 0));
        Field(
            (0..W * D)
                .map(|i| {
                    if raw.0[i as usize] == ATTIC && open(i / D, i % D) {
                        BODY
                    } else {
                        raw.0[i as usize]
                    }
                })
                .collect(),
        )
    }

    fn raw(u: i32, v: i32) -> i32 {
        if inside(COURT_N, u, v) || inside(COURT_S, u, v) {
            return 0;
        }
        let any = |rects: &[Rect]| rects.iter().any(|&r| within(r, u, v));
        if any(&TOWERS) {
            TOWER
        } else if within(TALL_BLOCK, u, v) {
            TALL
        } else if any(&WING_ENDS) {
            WING_END
        } else if any(&WINGS) {
            WING
        } else if any(&PAVILIONS) || (0..4).any(|i| in_arm(i, u, v)) {
            ATTIC
        } else if any(&BODIES) {
            BODY
        } else if within(WEST_PORCH, u, v) {
            PORCH
        } else {
            0
        }
    }

    fn at(&self, u: i32, v: i32) -> i32 {
        if (0..W).contains(&u) && (0..D).contains(&v) {
            self.0[(u * D + v) as usize]
        } else {
            0
        }
    }

    /// Lowest height in the square of half side `k` round every cell.
    fn lowest(&self, k: i32) -> Vec<i32> {
        let pass = |src: Field, du: i32, dv: i32| -> Field {
            Field(
                (0..W * D)
                    .map(|i| {
                        (-k..=k)
                            .map(|t| src.at(i / D + du * t, i % D + dv * t))
                            .min()
                            .unwrap_or(0)
                    })
                    .collect(),
            )
        };
        pass(pass(Field(self.0.clone()), 1, 0), 0, 1).0
    }
}

/// Part a cell column plays in its bay.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Role {
    /// Rusticated corner.
    End,
    /// Pilaster or column.
    Pil,
    /// Wall beside the window, inside the big arch; the sign says on which side its jamb is.
    Side(i32),
    /// Window; the sign says on which side its jamb is, 0 for the middle.
    Win(i32),
    /// Slit window of a tower.
    Slit,
}

/// The bay rhythm of a straight wall `len` cells long, symmetric about its middle.
fn role(p: i32, len: i32) -> Role {
    let q = p.min(len - 1 - p);
    let side = if p <= len - 1 - p { -1 } else { 1 };
    if len == 15 {
        // A corner tower's front: a three-wide window between slits.
        return match q {
            2 | 5 => Role::Pil,
            3 => Role::Slit,
            6 => Role::Win(side),
            7 => Role::Win(0),
            _ => Role::End,
        };
    }
    if len < 7 {
        return match len {
            4 | 6 if q == len / 2 - 1 => Role::Win(side),
            5 if q == 2 => Role::Win(0),
            _ => Role::End,
        };
    }
    // Pavilions and end blocks: three wide bays between double pilasters; elsewhere bays of five.
    let six = matches!(len, 20 | 22 | 24);
    let (bay, over) = if six { (6, 2) } else { (5, 1) };
    let mut n = (len - over) / bay;
    if (len - over - n * bay) % 2 != 0 {
        n -= 1;
    }
    let k = p - (len - over - n * bay) / 2;
    if k < 0 || k >= n * bay + over {
        return Role::End;
    }
    match if six { (k + 5) % 6 } else { k % 5 } {
        1 => Role::Side(-1),
        2 => Role::Win(-1),
        3 => Role::Win(1),
        4 => Role::Side(1),
        _ => Role::Pil,
    }
}

/// One facade cell from outside in: two layers proud of the wall, the wall, two layers behind it.
#[derive(Clone, Copy)]
struct Cell {
    far: Option<Part>,
    out: Option<Part>,
    wall: Option<Part>,
    back: Option<Part>,
    deep: Option<Part>,
}

fn solid(p: Part) -> Cell {
    Cell {
        far: None,
        out: None,
        wall: Some(p),
        back: Some(b(WALL)),
        deep: Some(b(WALL)),
    }
}

/// Along-wall direction of increasing position on a wall facing `d`.
fn plus(d: Dir) -> Dir {
    if matches!(d, Dir::E | Dir::W) {
        Dir::S
    } else {
        Dir::E
    }
}

/// The haunch of an arch whose jamb lies on side `s`.
fn haunch(d: Dir, s: i32) -> Part {
    hung(
        SMOOTH_SANDSTONE_STAIRS,
        if s > 0 { plus(d) } else { plus(d).back() },
    )
}

/// A bracket under a projecting course.
fn bracket(d: Dir) -> Part {
    hung(SMOOTH_SANDSTONE_STAIRS, d.back())
}

/// A window one deep in the wall; `arch` rounds its head on this row.
fn window(c: &mut Cell, d: Dir, s: i32, arch: bool) {
    c.wall = (arch && s != 0).then(|| haunch(d, s));
    c.back = Some(b(GLASS));
    c.deep = None;
}

/// Row `k` of a deep arch `n` rows high over the whole bay, with a round-headed window two deep inside it.
fn deep_arch(c: &mut Cell, d: Dir, ro: Role, k: i32, n: i32) {
    match ro {
        Role::Side(s) if k < n - 1 => c.wall = (k == n - 2).then(|| haunch(d, s)),
        Role::Win(s) => {
            c.wall = None;
            if k < n - 1 {
                c.back = (k == n - 2 && s != 0).then(|| haunch(d, s));
                c.deep = Some(b(GLASS));
            }
        }
        _ => {}
    }
}

/// The four rows of a bracketed cornice whose highest row is `top`; `reach` 2 lets it stand two cells out.
fn cornice(c: &mut Cell, d: Dir, p: i32, r: i32, top: i32, reach: i32) {
    let even = p.rem_euclid(2) == 0;
    c.wall = Some(b(WALL));
    match top - r {
        3 => c.out = even.then(|| bracket(d)),
        2 => {
            c.out = Some(b(WALL));
            c.far = (reach > 1 && even).then(|| bracket(d));
        }
        1 => {
            c.out = Some(b(WALL));
            c.far = (reach > 1).then_some(SLAB_TOP);
        }
        _ => c.out = Some(SLAB_LOW),
    }
}

/// The lower body, rows 0 to 34: rusticated basement, giant order over two storeys with balconies, deep
/// arches, a row of small windows between brackets, the main cornice.
fn body(ro: Role, d: Dir, p: i32, r: i32) -> Cell {
    let mut c = solid(b(if r < 6 || ro == Role::End && r % 4 < 2 {
        RUSTIC
    } else {
        WALL
    }));
    let pil = ro == Role::Pil;
    let win = matches!(ro, Role::Win(_));
    let bay = win || matches!(ro, Role::Side(_));
    match r {
        0..=1 => c.out = pil.then_some(b(RUSTIC)),
        2..=5 => {
            if let Role::Win(s) = ro {
                window(&mut c, d, s, r == 5);
            } else if ro == Role::Slit && r > 2 {
                window(&mut c, d, 0, false);
            } else if pil && r == 2 {
                c.out = Some(b(LANTERN));
            } else if pil && r == 5 {
                c.out = Some(bracket(d));
            }
        }
        6 => {
            c.wall = Some(b(TRIM));
            c.out = Some(if pil || bay { b(TRIM) } else { SLAB_TOP });
        }
        7..=16 => {
            if r == 13 && win {
                c.wall = Some(b(CHISELED_SANDSTONE));
                c.out = Some(SLAB_LOW);
            } else if win || ro == Role::Slit && r != 13 {
                window(&mut c, d, 0, false);
            }
            if pil {
                c.out = Some(b(if r == 7 { TRIM } else { WALL }));
            } else if bay && r == 7 {
                c.out = Some(RAIL);
            }
        }
        17 => c.out = pil.then_some(b(CHISELED_QUARTZ_BLOCK)),
        18 => {
            c.wall = Some(b(TRIM));
            c.out = Some(if pil { b(TRIM) } else { SLAB_TOP });
        }
        19..=23 => {
            deep_arch(&mut c, d, ro, r - 19, 5);
            if ro == Role::Slit && r < 22 {
                window(&mut c, d, 0, false);
            }
            if pil {
                c.wall = Some(b(if r == 21 {
                    CHISELED_QUARTZ_BLOCK
                } else {
                    RUSTIC
                }));
                c.out = (r == 19).then_some(b(LANTERN));
            }
        }
        24 => {
            c.out = Some(if win {
                b(CHISELED_QUARTZ_BLOCK)
            } else {
                SLAB_TOP
            });
        }
        25..=29 => {
            if matches!(ro, Role::Side(_) | Role::Slit) && (26..=28).contains(&r) {
                window(&mut c, d, 0, false);
            } else if pil || win {
                c.out = match r {
                    29 => Some(bracket(d)),
                    25 => Some(SLAB_LOW),
                    _ if pil => Some(b(WALL)),
                    _ => None,
                };
            }
        }
        30 if win => c.wall = Some(b(CHISELED_SANDSTONE)),
        30 => {}
        _ => cornice(&mut c, d, p, r, BODY - 1, 2),
    }
    c
}

/// The attic of the pavilions and arms: wide arched windows between pilasters.
fn attic(ro: Role, d: Dir, p: i32, r: i32) -> Cell {
    let mut c = solid(b(WALL));
    let k = r - BODY;
    match k {
        0..=1 => c.wall = Some(b(RUSTIC)),
        2..=7 => match ro {
            Role::Side(s) if k < 7 => window(&mut c, d, s, k == 6),
            Role::Win(_) => window(&mut c, d, 0, false),
            Role::Pil => {
                c.wall = Some(b(if k == 7 {
                    CHISELED_QUARTZ_BLOCK
                } else {
                    RUSTIC
                }))
            }
            _ => {}
        },
        _ => cornice(&mut c, d, p, r, ATTIC - 1, 1),
    }
    c
}

/// The upper wing and its end blocks from row 35: rows of small windows, a round-headed row in deep arches,
/// heavy brackets and the cornice under `top`. The tall block shows the same rows below its own.
fn wing(ro: Role, d: Dir, p: i32, r: i32, top: i32, reach: i32) -> Cell {
    let mut c = solid(b(if ro == Role::End && r % 4 < 2 {
        RUSTIC
    } else {
        WALL
    }));
    let pil = ro == Role::Pil;
    let win = matches!(ro, Role::Win(_));
    let arch = top - 8;
    if r >= top - 4 {
        cornice(&mut c, d, p, r, top - 1, reach);
    } else if r >= arch {
        deep_arch(&mut c, d, ro, r - arch, 4);
        if ro == Role::Slit && r < arch + 3 {
            window(&mut c, d, 0, false);
        }
        if pil {
            c.out = match r - arch {
                2 => Some(bracket(d)),
                3 => Some(b(WALL)),
                _ => None,
            };
        }
    } else if r == arch - 1 {
        c.wall = Some(b(TRIM));
        c.out = Some(SLAB_TOP);
    } else {
        let k = (r - BODY - 1).rem_euclid(4);
        if r > BODY && k < 2 {
            if win || ro == Role::Slit {
                window(&mut c, d, 0, false);
            }
        } else if win && r > BODY {
            c.out = Some(if k == 3 { SLAB_TOP } else { SLAB_LOW });
        }
        if pil {
            c.out = Some(b(if r == BODY { RUSTIC } else { WALL }));
        }
    }
    c
}

/// The tall block above the wing's cornice line: tall round-headed windows, a row of square ones, a bracketed
/// course, the crowning arcade and the top cornice.
#[allow(clippy::some_filter)]
fn crown(ro: Role, d: Dir, p: i32, r: i32, top: i32) -> Cell {
    let mut c = solid(b(if ro == Role::End && r % 4 < 2 {
        RUSTIC
    } else {
        WALL
    }));
    let pil = ro == Role::Pil;
    match r {
        55..=68 => match ro {
            Role::Win(s) if (57..=62).contains(&r) => window(&mut c, d, s, r == 62),
            Role::Win(_) if (65..=67).contains(&r) => window(&mut c, d, 0, false),
            Role::Win(_) => {
                c.out = Some(if r == 63 || r == 68 {
                    SLAB_LOW
                } else {
                    SLAB_TOP
                })
                .filter(|_| r > 55)
            }
            Role::Slit if matches!(r, 57..=60 | 65..=67) => window(&mut c, d, 0, false),
            Role::Pil => {
                c.out = Some(b(match r {
                    55 => RUSTIC,
                    68 => CHISELED_QUARTZ_BLOCK,
                    _ => WALL,
                }))
            }
            _ => {}
        },
        69 => c.out = (p.rem_euclid(2) == 0).then(|| bracket(d)),
        70 => {
            c.out = Some(b(TRIM));
        }
        71 => c.out = pil.then_some(b(LANTERN)),
        72..=78 => {
            deep_arch(&mut c, d, ro, r - 72, 7);
            if ro == Role::Slit && r < 77 {
                window(&mut c, d, 0, false);
            }
            if pil {
                c.wall = Some(b(if r == 76 {
                    CHISELED_QUARTZ_BLOCK
                } else {
                    RUSTIC
                }));
            }
        }
        _ if r >= top - 4 => cornice(&mut c, d, p, r, top - 1, 2),
        79 => c.out = matches!(ro, Role::Win(_)).then_some(b(CHISELED_QUARTZ_BLOCK)),
        80 => {
            c.wall = Some(b(TRIM));
            c.out = Some(SLAB_TOP);
        }
        _ => {}
    }
    c
}

/// The west porch: tall arches between columns under an entablature.
fn porch(ro: Role, d: Dir, p: i32, r: i32) -> Cell {
    let mut c = solid(b(if r < 2 || ro == Role::End && r % 4 < 2 {
        RUSTIC
    } else {
        WALL
    }));
    let pil = ro == Role::Pil;
    match r {
        0..=1 => c.out = pil.then_some(b(RUSTIC)),
        2..=17 => match ro {
            Role::Side(s) if r < 17 => window(&mut c, d, s, r == 16),
            Role::Win(_) => window(&mut c, d, 0, false),
            Role::Pil => c.out = Some(b(if r == 17 { CHISELED_QUARTZ_BLOCK } else { WALL })),
            _ => {}
        },
        18 => {
            c.wall = Some(b(TRIM));
            c.out = Some(b(TRIM));
        }
        19 if pil => c.out = Some(b(LANTERN)),
        20..=21 if matches!(ro, Role::Win(_)) => c.wall = Some(b(CHISELED_SANDSTONE)),
        19..=22 => {}
        _ => cornice(&mut c, d, p, r, PORCH - 1, 1),
    }
    c
}

/// The facade cell at row `r` of a wall that rises to `top`.
fn facade(ro: Role, d: Dir, p: i32, r: i32, top: i32) -> Cell {
    match top {
        PORCH => porch(ro, d, p, r),
        _ if r < BODY => body(ro, d, p, r),
        ATTIC => attic(ro, d, p, r),
        TALL | TOWER if r >= WING => crown(ro, d, p, r, top),
        TALL | TOWER => wing(ro, d, p, r, WING, 1),
        _ => wing(ro, d, p, r, top, 2),
    }
}

/// A straight stretch of wall: same height, same foot.
struct Run {
    d: Dir,
    at: (i32, i32),
    len: i32,
    foot: i32,
    top: i32,
}

impl Run {
    /// The cell at position `p`, `out` cells out of the wall.
    fn cell(&self, p: i32, out: i32) -> (i32, i32) {
        let ((ax, az), (dx, dz)) = (plus(self.d).step(), self.d.step());
        (self.at.0 + ax * p + dx * out, self.at.1 + az * p + dz * out)
    }
}

fn runs(f: &Field) -> Vec<Run> {
    let mut out = Vec::new();
    for d in Dir::ALL {
        let ((ax, az), (dx, dz)) = (plus(d).step(), d.step());
        let key = |u: i32, v: i32| {
            let (h, n) = (f.at(u, v), f.at(u + dx, v + dz));
            (n < h && !on_oblique(u, v)).then_some((h, n))
        };
        for i in 0..W * D {
            let (u, v) = (i / D, i % D);
            let k = key(u, v);
            if k.is_none() || key(u - ax, v - az) == k {
                continue;
            }
            let len = (1..W + D)
                .find(|&t| key(u + ax * t, v + az * t) != k)
                .unwrap_or(1);
            let (top, foot) = k.unwrap_or((0, 0));
            out.push(Run {
                d,
                at: (u, v),
                len,
                foot,
                top,
            });
        }
    }
    out
}

/// Solid shell, roof decks and floors, before the facades are cut into it.
fn mass(g: &mut Grid, f: &Field) {
    let (two, six, seven) = (f.lowest(2), f.lowest(6), f.lowest(7));
    for i in 0..W * D {
        let (u, v, i) = (i / D, i % D, i as usize);
        let h = f.0[i];
        if h == 0 {
            continue;
        }
        g.set(u, GROUND_Y - 1, v, b(RUSTIC));
        for r in 0..h {
            // One lamp in ten is out, so the windows are not all alike.
            let lamp = r > 0 && u % 5 == 2 && v % 5 == 2 && (u / 5 * 7 + v / 5 * 3 + r) % 10 < 9;
            let part = if r == h - 1 {
                if u % 10 == 0 || v % 10 == 0 {
                    RUSTIC
                } else {
                    WALL
                }
            } else if r >= two[i] {
                WALL
            } else if FLOORS.contains(&r) && (r == 0 || r + 3 < h) {
                if lamp {
                    LAMP
                } else {
                    WALL
                }
            } else if r >= seven[i] && r < six[i] {
                // A partition seven cells in closes the lit rooms off from the core.
                WALL
            } else {
                continue;
            };
            g.set(u, GROUND_Y + r, v, b(part));
        }
    }
}

/// Rows with an unseen light before every window: with the lanterns on pedestals, ledges and terraces they
/// wash the stone in warm light at night, as the real floodlights do.
const FLOODS: [i32; 3] = [27, 47, 61];

/// Cuts the facade of a straight wall into the shell and lights it from the terrace at its foot.
fn front(g: &mut Grid, f: &Field, run: &Run) {
    for p in 0..run.len {
        let ro = role(p, run.len);
        for r in run.foot..run.top {
            let c = facade(ro, run.d, p, r, run.top);
            for (k, part) in [(0, c.wall), (-1, c.back), (-2, c.deep)] {
                let (u, v) = run.cell(p, k);
                match part {
                    Some(q) => g.set(u, GROUND_Y + r, v, q),
                    None => g.clear(u, GROUND_Y + r, v),
                }
            }
            for (k, part) in [(1, c.out), (2, c.far)] {
                let (u, v) = run.cell(p, k);
                if let Some(q) = part.filter(|_| f.at(u, v) <= r) {
                    g.set(u, GROUND_Y + r, v, q);
                }
            }
        }
        let (u, v) = run.cell(p, 1);
        if run.foot > 0 && ro == Role::Pil {
            g.set(u, GROUND_Y + run.foot, v, b(LANTERN));
        }
        if ro == Role::Pil && is_loggia(run, p) && f.at(u, v) == 0 {
            [11, 18]
                .into_iter()
                .for_each(|r| g.set(u, GROUND_Y + r, v, b(LIGHT)));
        }
        if matches!(ro, Role::Win(s) if s <= 0) {
            for r in FLOODS
                .into_iter()
                .filter(|&r| r >= f.at(u, v) && r < run.top)
            {
                if g.get(u, GROUND_Y + r, v).is_none() {
                    g.set(u, GROUND_Y + r, v, b(LIGHT));
                }
            }
        }
    }
}

/// Carries the courses that stand proud of both walls of an outer corner round it. A course is one part six
/// cells long on both walls, so pilasters stay as they are.
fn corners(g: &mut Grid, f: &Field) {
    let course = |g: &Grid, u: i32, y: i32, v: i32, (du, dv): (i32, i32)| {
        let a = g.get(u, y, v)?;
        let long = (1..6).all(|k| g.get(u - k * du, y, v - k * dv) == Some(a));
        (long && matches!(a, Part::Block(WALL | TRIM | RUSTIC) | Part::Slab(..))).then_some(a)
    };
    // The courses stand up to two cells out: the diagonal cell, then its two neighbours, then the outermost.
    for _ in 0..3 {
        let mut add = Vec::new();
        for i in 0..W * D {
            let (u, v) = (i / D, i % D);
            for (du, dv) in [(1, 1), (1, -1), (-1, 1), (-1, -1)] {
                if (0..=2).all(|k| f.at(u - k * du, v - k * dv) <= f.at(u, v)) {
                    continue;
                }
                for y in GROUND_Y + f.at(u, v)..GROUND_Y + TOWER {
                    let a = course(g, u - du, y, v, (du, 0));
                    if a.is_some()
                        && a == course(g, u, y, v - dv, (0, dv))
                        && g.get(u, y, v).is_none()
                    {
                        add.extend(a.map(|p| ((u, y, v), p)));
                    }
                }
            }
        }
        for ((u, y, v), p) in add {
            g.set(u, y, v, p);
        }
    }
}

/// Balustrade on every roof edge: piers over the pilasters, a rail between.
fn balustrade(g: &mut Grid, r: &Run) {
    for p in 0..r.len {
        let (u, v) = r.cell(p, 0);
        let y = GROUND_Y + r.top;
        if role(p, r.len) == Role::Pil || p == 0 || p == r.len - 1 {
            g.set(u, y, v, b(TRIM));
            g.set(u, y + 1, v, SLAB_LOW);
        } else {
            g.set(u, y, v, RAIL);
        }
    }
}

/// The oblique walls of the arms: three bays each. A layer is two diagonal lines of cells thick, so it is
/// closed; stairs become blocks, since none turns 45 degrees.
fn obliques(g: &mut Grid, f: &Field) {
    let square = |q: Option<Part>| match q {
        Some(Part::Stair(..)) => Some(b(WALL)),
        other => other,
    };
    for o in &OBLIQUES {
        for (foot, top, inset) in [(0, BODY, 0), (BODY, ATTIC, 2)] {
            for u in o.u.0..=o.u.1 {
                let len = o.u.1 - o.u.0 + 1;
                let ro = match (u - o.u.0 - len / 2).rem_euclid(5) {
                    0 => Role::Win(0),
                    1 | 4 => Role::Side(0),
                    _ => Role::Pil,
                };
                let v_at = |line: i32| (o.c - (inset + line) * o.out - u) * o.s;
                for r in foot..top {
                    let c = facade(ro, Dir::E, u, r, top);
                    for (line, part) in [c.wall, c.wall, c.back, c.back, c.deep]
                        .into_iter()
                        .enumerate()
                    {
                        let v = v_at(line as i32);
                        if f.at(u, v) <= r {
                            continue;
                        }
                        match square(part) {
                            Some(q) => g.set(u, GROUND_Y + r, v, q),
                            None => g.clear(u, GROUND_Y + r, v),
                        }
                    }
                    let v = v_at(-1);
                    if let Some(q) = square(c.out).filter(|_| f.at(u, v) <= r) {
                        g.set(u, GROUND_Y + r, v, q);
                    }
                }
                for v in [v_at(0), v_at(1)] {
                    if f.at(u, v) == top {
                        g.set(
                            u,
                            GROUND_Y + top,
                            v,
                            if ro == Role::Pil { b(TRIM) } else { RAIL },
                        );
                    }
                }
                if foot > 0 && ro == Role::Pil && f.at(u, v_at(-1)) == foot {
                    g.set(u, GROUND_Y + foot, v_at(-1), b(LANTERN));
                }
            }
        }
    }
}

/// Opens cell `p` of a wall into a loggia behind the arches of rows 7 to 23: two-deep columns, a glazed back
/// wall four cells in and lamps in its ceiling.
fn loggia(g: &mut Grid, run: &Run, p: i32) {
    const DEEP: i32 = 4;
    let ro = role(p, run.len);
    let win = matches!(ro, Role::Win(_));
    let pil = ro == Role::Pil;
    for r in 6..=24 {
        for k in -1..=DEEP + 1 {
            let part = match (r, k) {
                (6 | 24, -1) | (7, -1) if !pil || r != 7 => continue,
                (6, _) => Some(TRIM),
                (24, 3) if win => Some(LAMP),
                (24, _) => Some(WALL),
                (7, 0 | 1) if pil => Some(TRIM),
                (17 | 18, 0 | 1) if pil => Some(CHISELED_QUARTZ_BLOCK),
                (_, 0 | 1) if pil => Some(WALL),
                (_, DEEP) => Some(match r {
                    7..=12 | 14..=16 | 19..=22 if win => GLASS,
                    _ if pil => WALL,
                    _ => WALL,
                }),
                (_, 5) if !win => Some(WALL),
                _ => None,
            };
            let (u, v) = run.cell(p, -k);
            match (part, ro) {
                (None, Role::Side(_)) if r == 23 && (0..2).contains(&k) => {
                    g.set(u, GROUND_Y + r, v, b(WALL))
                }
                (None, Role::Side(s)) if r == 22 && (0..2).contains(&k) => {
                    g.set(u, GROUND_Y + r, v, haunch(run.d, s))
                }
                (Some(q), _) => g.set(u, GROUND_Y + r, v, b(q)),
                (None, _) => g.clear(u, GROUND_Y + r, v),
            }
        }
    }
}

/// Whether cell `p` of the wall belongs to a loggia: on the east front two groups of arches either side, the
/// south frontispiece, the middle and flanks of the north front.
fn is_loggia(run: &Run, p: i32) -> bool {
    let a = (2 * p + 1 - run.len).abs() / 2;
    run.foot == 0
        && run.top == BODY
        && match (run.d, run.at) {
            (Dir::E, (169, _)) => matches!(a, 12..=27 | 42..=62),
            (Dir::S, (_, 211)) => a <= 12,
            (Dir::N, (_, 34)) => run.len > 60 && matches!(a, 0..=8 | 17..=33),
            _ => false,
        }
}

/// Sets a cell on both sides of the axis.
fn pair(g: &mut Grid, a: i32, u: i32, r: i32, p: Part) {
    g.set(u, GROUND_Y + r, AXIS + a, p);
    g.set(u, GROUND_Y + r, AXIS - 1 - a, p);
}

/// Portico of the east front: giant columns before a deep recess, frieze and projecting cornice, the balcony
/// terrace, the stair on the axis and the two carriage ramps along the facade.
fn portico(g: &mut Grid) {
    /// First cell before the front, and the back wall of the recess.
    const FACE: i32 = 170;
    const BACK: i32 = 163;
    for a in 0..=14 {
        for u in BACK - 1..=FACE + 4 {
            for r in 7..=36 {
                if r <= 27 || u >= FACE || r > 34 && u == FACE - 1 {
                    g.clear(u, GROUND_Y + r, AXIS + a);
                    g.clear(u, GROUND_Y + r, AXIS - 1 - a);
                }
            }
        }
        // Back wall: tall doors, square windows and round heads on the pitch of the front.
        let win = matches!(a % 5, 0 | 4) && a < 14;
        for r in 7..=27 {
            let glass = win && matches!(r, 7..=13 | 15..=17 | 20..=24);
            pair(g, a, BACK, r, b(if glass { GLASS } else { WALL }));
            if win && r == 24 {
                let s = if a % 5 == 4 { -1 } else { 1 };
                g.set(BACK + 1, GROUND_Y + r, AXIS + a, haunch(Dir::E, s));
                g.set(BACK + 1, GROUND_Y + r, AXIS - 1 - a, haunch(Dir::E, -s));
            }
        }
        for r in [14, 19, 25] {
            pair(g, a, BACK + 1, r, SLAB_LOW);
        }
        // Coffered ceiling with lamps, frieze and cornice.
        for u in BACK..=FACE + 2 {
            pair(g, a, u, 6, b(TRIM));
            pair(
                g,
                a,
                u,
                28,
                b(if (u - BACK) % 3 == 2 && a % 5 == 0 {
                    LAMP
                } else {
                    TRIM
                }),
            );
        }
        for u in FACE - 1..=FACE + 2 {
            for r in 29..=34 {
                let panel = r == 30 && u == FACE + 2 && a % 3 != 2;
                pair(
                    g,
                    a,
                    u,
                    r,
                    b(if panel {
                        CHISELED_SANDSTONE
                    } else if r == 29 {
                        TRIM
                    } else {
                        WALL
                    }),
                );
            }
        }
        if a % 2 == 0 {
            pair(g, a, FACE + 3, 32, bracket(Dir::E));
        }
        pair(g, a, FACE + 3, 33, b(WALL));
        pair(g, a, FACE + 4, 33, SLAB_TOP);
        pair(g, a, FACE + 3, 34, SLAB_LOW);
        pair(
            g,
            a,
            FACE + 2,
            35,
            if a % 5 == 2 || a == 14 { b(TRIM) } else { RAIL },
        );
        // Giant columns, two cells thick, with bases and capitals.
        if matches!(a, 7 | 8 | 12 | 13) {
            for u in FACE + 1..=FACE + 2 {
                for r in 7..=27 {
                    pair(
                        g,
                        a,
                        u,
                        r,
                        b(match r {
                            7 | 27 => TRIM,
                            25 | 26 => CHISELED_QUARTZ_BLOCK,
                            // Fluted shafts.
                            _ => QUARTZ_PILLAR,
                        }),
                    );
                }
            }
            pair(g, a, FACE + 3, 26, bracket(Dir::E));
            pair(g, a, FACE, 26, bracket(Dir::W));
            pair(g, a, FACE + 3, 7, SLAB_LOW);
        }
        if matches!(a, 7 | 13) {
            for r in [13, 20] {
                pair(g, a, FACE + 3, r, b(LIGHT));
            }
        }
    }
    // The recess is deeper than the loggias beside it.
    for u in BACK - 1..=BACK + 2 {
        for r in 7..=27 {
            pair(g, 15, u, r, b(WALL));
        }
    }
    // Terrace at row 6 over a rusticated base with doors in it.
    for a in 0..=16 {
        for u in FACE..=FACE + 6 {
            for r in 0..=6 {
                let door = matches!(a, 9 | 10) && (1..=4).contains(&r);
                let part = match r {
                    6 => b(TRIM),
                    _ if door && u == FACE + 5 => b(GLASS),
                    _ if door => {
                        g.clear(u, GROUND_Y + r, AXIS + a);
                        g.clear(u, GROUND_Y + r, AXIS - 1 - a);
                        continue;
                    }
                    _ => b(if r % 2 == 0 { RUSTIC } else { WALL }),
                };
                pair(g, a, u, r, part);
            }
        }
        if a > 5 {
            let pier = a % 5 == 1;
            pair(g, a, FACE + 6, 7, if pier { b(TRIM) } else { RAIL });
            if pier {
                pair(g, a, FACE + 6, 8, b(LANTERN));
            }
        }
    }
    // Stair on the axis, down to the drive.
    for a in 0..=5 {
        for i in 0..6 {
            for r in 0..6 - i {
                pair(g, a, FACE + 7 + i, r, b(if a == 5 { TRIM } else { RUSTIC }));
            }
            if a < 5 {
                pair(
                    g,
                    a,
                    FACE + 7 + i,
                    5 - i,
                    stair(SMOOTH_SANDSTONE_STAIRS, Dir::W),
                );
            } else {
                pair(g, a, FACE + 7 + i, 6 - i, SLAB_LOW);
            }
        }
    }
    // Carriage ramps: from the terrace half a block down every two cells.
    for a in 17..=43 {
        let halves = 14 - (a - 15) / 2;
        let (full, odd) = (halves / 2, halves % 2 == 1);
        for u in FACE..=FACE + 6 {
            let rail = u == FACE + 6;
            for r in 0..full {
                pair(
                    g,
                    a,
                    u,
                    r,
                    b(if rail && r % 2 == 1 { WALL } else { RUSTIC }),
                );
            }
            if odd {
                pair(
                    g,
                    a,
                    u,
                    full,
                    if rail {
                        b(RUSTIC)
                    } else {
                        Part::Slab(CUT_SANDSTONE_SLAB, false)
                    },
                );
            }
            if rail {
                let top = full + i32::from(odd);
                pair(g, a, u, top, if a % 5 == 1 { b(TRIM) } else { RAIL });
                if a % 5 == 1 {
                    pair(g, a, u, top + 1, b(LANTERN));
                }
            }
        }
    }
}

/// Low roofs behind the balustrades, the glazed roof of the great hall, masts and the flag.
fn roofs(g: &mut Grid, f: &Field) {
    let low = [3, 5, 7].map(|k| f.lowest(k));
    let (u0, u1, v0, v1) = HALL;
    for i in 0..W * D {
        let (u, v, i) = (i / D, i % D, i as usize);
        let h = f.0[i];
        let beside_higher = (-2..=2).any(|a| (-2..=2).any(|b| f.at(u + a, v + b) > h));
        if h == 0 || beside_higher || within((u0 - 2, u1 + 2, v0 - 2, v1 + 2), u, v) {
            continue;
        }
        let steps = low.iter().take_while(|l| l[i] == h).count() as i32;
        // Full blocks, so that snow can lie on them.
        for k in 0..if h == ATTIC { steps } else { 0 } {
            g.set(u, GROUND_Y + h + k, v, b(WALL));
        }
    }
    for u in u0..u1 {
        for v in v0..v1 {
            let k = (u - u0).min(u1 - 1 - u).min(v - v0).min(v1 - 1 - v).min(6);
            let rib = k == 0 || (u - u0) % 7 == 0 || (v - v0) % 6 == 0;
            for r in (k - 1).max(0)..=k {
                g.set(u, GROUND_Y + BODY + r, v, b(if rib { TRIM } else { GLASS }));
            }
            g.set(
                u,
                GROUND_Y + BODY - 1,
                v,
                b(if u % 4 == 1 && v % 4 == 1 { LAMP } else { WALL }),
            );
        }
    }
    let mut mast = |u: i32, v: i32, n: i32, part: Part| {
        for r in 0..n {
            g.set(u, GROUND_Y + TALL + r, v, part);
        }
    };
    for (u, v, n) in [(140, 96, 8), (142, 137, 9), (138, 107, 6)] {
        mast(u, v, n, Part::Joined(IRON_BARS));
    }
    // The tricolour hangs along the front, blue at the pole.
    mast(145, AXIS - 3, 15, b(QUARTZ_PILLAR));
    for (i, blk) in [BLUE_WOOL, YELLOW_WOOL, RED_WOOL].into_iter().enumerate() {
        g.fill(
            (145, 145),
            (GROUND_Y + TALL + 10, GROUND_Y + TALL + 13),
            (AXIS - 2 + 2 * i as i32, AXIS - 1 + 2 * i as i32),
            b(blk),
        );
    }
    g.set(146, GROUND_Y + TALL + 11, AXIS + 1, b(LIGHT));
}

fn layout() -> (Grid, Vec<Run>) {
    let f = Field::build();
    let mut g = Grid::default();
    mass(&mut g, &f);
    let runs = runs(&f);
    for run in &runs {
        front(&mut g, &f, run);
    }
    corners(&mut g, &f);
    obliques(&mut g, &f);
    for run in &runs {
        balustrade(&mut g, run);
        for p in (0..run.len).filter(|&p| is_loggia(run, p)) {
            loggia(&mut g, run, p);
        }
    }
    portico(&mut g);
    roofs(&mut g, &f);
    (g, runs)
}

/// Layout lines where the turn steps one cell sideways: every 1 / `TURN` cells from the pivot, moved so the
/// step falls beside a pilaster and not in a window. `cost[i]` weighs a step before `i`.
fn steps(cost: &mut [i32], pivot: i32) -> Vec<i32> {
    let n = cost.len() as i32;
    let mut out = Vec::new();
    for x in (-20..20).map(|k| (f64::from(pivot) + (f64::from(k) + 0.5) / TURN).round() as i32) {
        if x > 4 && x < n - 4 {
            let near = (x - 14).max(1)..(x + 15).min(n);
            let best = near
                .min_by_key(|&i| 10 * cost[i as usize] + 30 * (i - x).abs())
                .unwrap_or(x);
            (best - 5..=best + 5)
                .filter(|i| (0..n).contains(i))
                .for_each(|i| cost[i as usize] += 100);
            out.push(best);
        }
    }
    out
}

/// Turns the layout by two shears and stretches it to metres: every model cell takes the layout cell that
/// the map shows there.
fn spread(g: &Grid, runs: &[Run]) -> Grid {
    let mut cost = (vec![0; W as usize + 1], vec![0; D as usize + 1]);
    for run in runs {
        for p in 1..run.len {
            let shut = |p: i32| matches!(role(p, run.len), Role::Pil | Role::End);
            if !shut(p - 1) && !shut(p) {
                let (u, v) = run.cell(p, 0);
                let (line, i) = if matches!(run.d, Dir::E | Dir::W) {
                    (&mut cost.1, v)
                } else {
                    (&mut cost.0, u)
                };
                line[i as usize] += run.top - run.foot;
            }
        }
    }
    // The portico stays in one piece.
    cost.1[(AXIS - 14) as usize..=(AXIS + 14) as usize]
        .iter_mut()
        .for_each(|c| *c += 1000);
    let (su, sv) = (steps(&mut cost.0, PIVOT.0), steps(&mut cost.1, PIVOT.1));
    let shift = |s: &[i32], i: i32, pivot: i32| {
        s.iter().filter(|&&x| x <= i).count() as i32
            - s.iter().filter(|&&x| x <= pivot).count() as i32
    };
    let to = |u: i32, v: i32| (u - shift(&sv, v, PIVOT.1), v + shift(&su, u, PIVOT.0));
    let mut turned = Grid::default();
    for (&(u, y, v), &p) in &g.cells {
        let (x, z) = to(u, v);
        turned.set(x, y, z, p);
    }
    // Where a step in u crosses one in v, one column stays empty: it takes its neighbour's.
    for &a in &su {
        for &c in &sv {
            let (x, z) = to(a - 1, c);
            for y in 0..GROUND_Y + HEIGHT {
                if let Some(p) = turned
                    .get(x, y, z)
                    .filter(|_| turned.get(x + 1, y, z).is_none())
                {
                    turned.set(x + 1, y, z, p);
                }
            }
        }
    }
    tie_small(&mut turned, GROUND_Y, 40);
    drop_floating(&mut turned, GROUND_Y, 40);
    let mut map: HashMap<(i32, i32), Vec<(i32, Part)>> = HashMap::new();
    for (&(x, y, z), &p) in &turned.cells {
        map.entry((x, z)).or_default().push((y, p));
    }
    let shown = |m: i32, anchor: f64, pivot: i32| {
        ((f64::from(m) + 0.5 - anchor) * MAP_SCALE).floor() as i32 + pivot
    };
    let mut out = Grid::default();
    for x in 0..2 * W {
        for z in 0..2 * D {
            for &(y, p) in map
                .get(&(shown(x, ANCHOR_X, PIVOT.0), shown(z, ANCHOR_Z, PIVOT.1)))
                .into_iter()
                .flatten()
            {
                out.set(x, y, z, p);
            }
        }
    }
    out
}

pub fn build() -> PalettizedSchematic {
    let (g, runs) = layout();
    finish(&spread(&g, &runs))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Checks the constants that depend on the model's extent, and that the map's scale gives back whole
    /// layout columns: no two model columns shown in one block differ.
    #[test]
    fn constants_match_model() {
        let (g, runs) = layout();
        let m = spread(&g, &runs);
        let top = m.cells.keys().map(|c| c.1).max().unwrap_or(0);
        assert_eq!(top + 1 - GROUND_Y, HEIGHT);
        let reach = m
            .cells
            .keys()
            .map(|c| (f64::from(c.0) - ANCHOR_X).hypot(f64::from(c.2) - ANCHOR_Z))
            .fold(0.0, f64::max);
        assert!(reach <= f64::from(REACH_M), "reach {reach}");
        let mut seen: HashMap<(i32, i32, i32), Part> = HashMap::new();
        for (&(x, y, z), &p) in &m.cells {
            let at = |m: i32, a: f64| ((f64::from(m) + 0.5 - a) * MAP_SCALE).floor() as i32;
            assert_eq!(
                *seen
                    .entry((at(x, ANCHOR_X), y, at(z, ANCHOR_Z)))
                    .or_insert(p),
                p
            );
        }
        assert!(
            seen.len() >= g.cells.len(),
            "the edge of the model is cut off"
        );
    }
}
