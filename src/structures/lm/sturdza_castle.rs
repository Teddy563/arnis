//! Castelul Sturdza, Miclăușeni (Iași county), at one block per metre: the neo-Gothic manor that Iulius
//! Reinecke and I. Grigsberg built for George Sturdza, 1880-1904, in its park.
//!
//! Light ashlar under grey stone reliefs, crenellated wings round three tall gables with crocketed
//! pinnacles, corbelled round turrets, slate roofs, an arcaded porch with a terrace at the north-east.
//! Plan: OpenStreetMap way 170142097 (ODbL), about 39 by 30 m; its walls lie 2.8 degrees off the grid and are
//! drawn square to it (at most a metre at the ends). The outline leaves the porch undivided. Heights are
//! estimates measured on photographs of the west, south and north fronts against the mapped widths: parapets
//! 12 m, gables 18 m, the pinnacles over them 23 m, the round turret 19 m.
//!
//! x east, z south, layer 0 the ground set flush.

use super::facade::*;
use super::kit::*;

pub const LAT: f64 = 47.096_56;
pub const LON: f64 = 26.923_37;
pub const OSM_IDS: &[(&str, u64)] = &[("way", 170_142_097)];
pub const ANCHOR_X: f64 = 20.0;
pub const ANCHOR_Z: f64 = 22.0;
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
pub const SUPPRESS_HALF_X: f64 = 3.0;
pub const SUPPRESS_HALF_Z: f64 = 3.0;
pub const REACH_M: i32 = 28;
pub const HEIGHT: i32 = 23;

const WALL: Block = BONE_BLOCK;
const SMOOTH_ST: Block = SMOOTH_QUARTZ_STAIRS;
const SMOOTH_SL: Block = SMOOTH_QUARTZ_SLAB;
const RELIEF: Block = ANDESITE;
const RELIEF_SLAB: Block = ANDESITE_SLAB;
const RELIEF_STAIRS: Block = ANDESITE_STAIRS;
const PANES: Block = BROWN_STAINED_GLASS;
/// The windows' brown frames.
const WOOD_STAIRS: Block = SPRUCE_STAIRS;
const WOOD_SLAB: Block = SPRUCE_SLAB;
const SLATE: Block = STONE_BRICKS;
const SLATE_STAIRS: Block = STONE_BRICK_STAIRS;
const SLATE_SLAB: Block = STONE_BRICK_SLAB;
const FLOOR: Block = SPRUCE_PLANKS;

const SIDE_X: i32 = 48;
const SIDE_Z: i32 = 38;
/// The belt between the floors, and the ceiling of the upper one.
const BELT: i32 = 5;
const UPPER: i32 = 11;

/// One walled part of the plan: x and z spans, its last wall layer, whether merlons stand on it.
struct Wing {
    x: (i32, i32),
    z: (i32, i32),
    top: i32,
    merlons: bool,
}

const WINGS: [Wing; 9] = [
    // The low wing to the north, its stepped corner.
    Wing {
        x: (11, 16),
        z: (5, 12),
        top: 8,
        merlons: true,
    },
    // West gable, entrance gable, the tower bay behind it, south gable.
    Wing {
        x: (7, 16),
        z: (13, 23),
        top: 12,
        merlons: true,
    },
    Wing {
        x: (8, 14),
        z: (24, 29),
        top: 9,
        merlons: true,
    },
    Wing {
        x: (13, 16),
        z: (24, 27),
        top: 14,
        merlons: true,
    },
    Wing {
        x: (16, 24),
        z: (24, 34),
        top: 12,
        merlons: true,
    },
    // The body under the great roof, the bay beside the south gable, the south wing, the east end.
    Wing {
        x: (17, 37),
        z: (14, 24),
        top: 12,
        merlons: true,
    },
    Wing {
        x: (25, 31),
        z: (24, 27),
        top: 12,
        merlons: true,
    },
    Wing {
        x: (32, 41),
        z: (18, 24),
        top: 11,
        merlons: true,
    },
    Wing {
        x: (38, 41),
        z: (17, 24),
        top: 11,
        merlons: true,
    },
];

/// Last wall layer over a cell of the plan; 0 outside.
fn wall_top(x: i32, z: i32) -> i32 {
    let inside = |w: &&Wing| (w.x.0..=w.x.1).contains(&x) && (w.z.0..=w.z.1).contains(&z);
    WINGS
        .iter()
        .filter(inside)
        .map(|w| w.top)
        .max()
        .unwrap_or(0)
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    shell(&mut g);
    roofs(&mut g);
    west_gable(&mut g);
    entrance_gable(&mut g);
    south_gable(&mut g);
    south_wing(&mut g);
    north_front(&mut g);
    low_wing(&mut g);
    porch(&mut g);
    chimneys(&mut g);
    drop_floating(&mut g, 0, 40);
    finish(&g)
}

fn shell(g: &mut Grid) {
    for x in 0..SIDE_X {
        for z in 0..SIDE_Z {
            let top = wall_top(x, z);
            if top == 0 {
                continue;
            }
            g.set(x, 0, z, b(WALL));
            for y in 1..=top {
                let skin = Dir::ALL
                    .iter()
                    .any(|d| wall_top(x + d.step().0, z + d.step().1) < y);
                let part = if skin {
                    WALL
                } else if y == BELT || y == UPPER {
                    FLOOR
                } else if (x == 17 || x == 32 || z == 24 && x > 16)
                    && !(z % 7 == 5 && y % 6 < 3 || x % 7 == 6 && y % 6 < 3)
                {
                    WALL
                } else if (y == BELT - 1 || y == UPPER - 1) && x % 6 == 2 && z % 5 == 4 {
                    GLOWSTONE
                } else {
                    continue;
                };
                g.set(x, y, z, b(part));
            }
        }
    }
    // Merlons two apart on the crenellated wings, a corbel table under their parapets.
    for x in 0..SIDE_X {
        for z in 0..SIDE_Z {
            let top = wall_top(x, z);
            let high = |d: Dir| wall_top(x + d.step().0, z + d.step().1);
            let crowned = WINGS.iter().any(|w| {
                w.merlons
                    && w.top == top
                    && (w.x.0..=w.x.1).contains(&x)
                    && (w.z.0..=w.z.1).contains(&z)
            });
            if top == 0 || !crowned || Dir::ALL.iter().any(|&d| high(d) > top) {
                continue;
            }
            let open: Vec<Dir> = Dir::ALL.into_iter().filter(|&d| high(d) < top).collect();
            if open.is_empty() {
                continue;
            }
            let along = if open.iter().any(|d| d.step().0 == 0) {
                x
            } else {
                z
            };
            if along.rem_euclid(2) == 0 || open.len() > 1 {
                g.set(x, top + 1, z, b(WALL));
            }
            for d in open {
                let (dx, dz) = d.step();
                // The three gables carry their own arcades.
                let gabled = d == Dir::W && x == 7 || d == Dir::S && (z == 34 || z == 29);
                if !gabled && g.get(x + dx, top - 1, z + dz).is_none() {
                    g.set(x + dx, top - 1, z + dz, hung(SMOOTH_ST, d.back()));
                }
            }
        }
    }
}

/// A pitched roof: its rectangle, the layer of its lowest course, which sides (west, east, north, south) slope.
struct Pitch {
    x: (i32, i32),
    z: (i32, i32),
    base: i32,
    slopes: [bool; 4],
}

/// Slate in stair courses on every pitch, the highest one winning where they meet.
fn roofs(g: &mut Grid) {
    let pitches = [
        Pitch {
            x: (8, 21),
            z: (13, 23),
            base: 12,
            slopes: [false, true, true, true],
        },
        Pitch {
            x: (15, 24),
            z: (15, 23),
            base: 12,
            slopes: [false, false, true, true],
        },
        Pitch {
            x: (16, 24),
            z: (18, 33),
            base: 12,
            slopes: [true, true, true, false],
        },
        Pitch {
            x: (8, 14),
            z: (24, 28),
            base: 9,
            slopes: [true, true, false, false],
        },
        Pitch {
            x: (18, 36),
            z: (15, 23),
            base: 12,
            slopes: [true, true, true, true],
        },
        Pitch {
            x: (26, 30),
            z: (22, 26),
            base: 12,
            slopes: [true, true, false, true],
        },
        Pitch {
            x: (31, 40),
            z: (18, 23),
            base: 11,
            slopes: [false, true, true, true],
        },
        Pitch {
            x: (12, 15),
            z: (6, 13),
            base: 8,
            slopes: [true, true, true, false],
        },
    ];
    let height = |x: i32, z: i32| {
        pitches
            .iter()
            .filter(|p| (p.x.0..=p.x.1).contains(&x) && (p.z.0..=p.z.1).contains(&z))
            .map(|p| {
                let sides = [x - p.x.0, p.x.1 - x, z - p.z.0, p.z.1 - z];
                p.base
                    + sides
                        .iter()
                        .zip(p.slopes)
                        .filter(|(_, s)| *s)
                        .map(|(d, _)| *d)
                        .min()
                        .unwrap_or(0)
            })
            .max()
    };
    for x in 0..SIDE_X {
        for z in 0..SIDE_Z {
            let Some(h) = height(x, z) else { continue };
            if z < 15 && x > 16 {
                continue;
            }
            if h <= wall_top(x, z) && g.get(x, h + 1, z).is_some() {
                continue;
            }
            let up = Dir::ALL
                .into_iter()
                .find(|d| height(x + d.step().0, z + d.step().1).is_some_and(|n| n > h));
            let part = match up {
                Some(d) => stair(SLATE_STAIRS, d),
                None => Part::Slab(SLATE_SLAB, false),
            };
            g.set(x, h, z, part);
            for y in [h - 1, h - 2] {
                if y >= wall_top(x, z) && g.get(x, y, z).is_none() {
                    g.set(x, y, z, b(SLATE));
                }
            }
        }
    }
    // Iron cresting on the great ridge, the flagstaff over it.
    for x in 22..=32 {
        g.set(x, 16, 19, b(SLATE));
        g.set(x, 17, 19, Part::Joined(IRON_BARS));
    }
    for y in 18..=20 {
        g.set(27, y, 19, Part::Joined(IRON_BARS));
    }
}

/// A tall window: glass a metre back under brown tracery on a brown sill; its arch, in the wall's own
/// plane, a pale stair in each corner under one fine grey line.
fn lancet(f: &Face, g: &mut Grid, a: (i32, i32), y: (i32, i32)) {
    f.window(g, a, y, 1, PANES, Head::Arch, SMOOTH_ST);
    for aa in a.0..=a.1 {
        f.put(g, aa, y.0, 0, Part::Slab(WOOD_SLAB, false));
        if y.1 - y.0 >= 2 {
            let head = if a.0 == a.1 {
                Part::Slab(WOOD_SLAB, true)
            } else {
                hung(
                    WOOD_STAIRS,
                    if aa == a.0 { f.along.back() } else { f.along },
                )
            };
            f.put(g, aa, y.1, -1, head);
            // Whatever stands behind the tracery stays dark, but for a floor there.
            if ![BELT, UPPER].contains(&y.1) {
                f.put(g, aa, y.1, -2, b(PANES));
            }
        }
        f.put(g, aa, y.1 + 1, -1, b(WALL));
        f.put(g, aa, y.1 + 1, 0, Part::Slab(RELIEF_SLAB, false));
    }
}

/// A round relief `size` metres across in the wall's plane, its upper left corner at (a, top).
fn medallion(f: &Face, g: &mut Grid, a: i32, top: i32, size: i32) {
    for i in 0..size {
        for k in 0..size {
            let rim = i == 0 || k == 0 || i == size - 1 || k == size - 1;
            let corner = (i == 0 || i == size - 1) && (k == 0 || k == size - 1);
            if corner {
                continue;
            }
            let heart = 2 * i + 1 == size && 2 * k + 1 == size;
            f.put(
                g,
                a + k,
                top - i,
                0,
                b(if heart {
                    CHISELED_STONE_BRICKS
                } else if rim {
                    RELIEF
                } else {
                    POLISHED_ANDESITE
                }),
            );
        }
    }
}

/// A grey relief on the wall: rows from the top, `#` stone, `o` its carved heart.
fn relief(f: &Face, g: &mut Grid, a: i32, top: i32, rows: &[&str]) {
    for (i, row) in rows.iter().enumerate() {
        for (k, ch) in row.chars().enumerate() {
            let part = match ch {
                '#' => b(RELIEF),
                'o' => b(CHISELED_STONE_BRICKS),
                _ => continue,
            };
            f.put(g, a + k as i32, top - i as i32, 0, part);
        }
    }
}

/// A slender pinnacle: a square shaft, four crockets round its shoulder, a thin spike.
fn pinnacle(g: &mut Grid, (x, z): (i32, i32), foot: i32, tip: i32) {
    let shoulder = tip - 4;
    for y in foot..=tip {
        g.set(
            x,
            y,
            z,
            match y - shoulder {
                4 => b(END_ROD),
                1..=3 => Part::Joined(PALE_OAK_FENCE),
                _ => b(WALL),
            },
        );
    }
    for d in Dir::ALL {
        let (cx, cz) = (x + d.step().0, z + d.step().1);
        if g.get(cx, shoulder, cz).is_none() {
            g.set(cx, shoulder, cz, Part::Joined(PALE_OAK_FENCE));
        }
    }
}

/// A round turret three metres across, corbelled out of a corner, with a slit and a crown of merlons.
fn turret(g: &mut Grid, (x, z): (i32, i32), foot: i32, top: i32) {
    for (dx, dz) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] {
        for y in foot..=top {
            g.set(x + dx, y, z + dz, b(WALL));
        }
    }
    for d in Dir::ALL {
        let (dx, dz) = d.step();
        if g.get(x + dx, foot - 1, z + dz).is_none() {
            g.set(x + dx, foot - 1, z + dz, hung(SMOOTH_ST, d.back()));
        }
        if g.get(x + 2 * dx, top - 2, z + 2 * dz).is_none() {
            g.set(x + dx, top - 2, z + dz, b(BLACK_STAINED_GLASS));
        }
        // The crown stands out on its corbels.
        g.set(x + dx, top + 1, z + dz, Part::Joined(PALE_OAK_FENCE));
    }
    for (dx, dz) in [(1, 1), (1, -1), (-1, 1), (-1, -1)] {
        if g.get(x + dx, top, z + dz).is_none() {
            g.set(x + dx, top, z + dz, Part::Slab(SMOOTH_SL, true));
        }
    }
}

/// The upright of a gable `half` metres to each side of `c`: wall up to the rake, a coping with a
/// stepped arcade under it, the pinnacle on its point.
fn gable(f: &Face, g: &mut Grid, c: i32, half: i32, eave: i32, tip: i32) {
    for a in c - half..=c + half {
        let rake = eave + half + 1 - (a - c).abs();
        f.fill(g, (a, a), (eave, rake), 0, b(WALL));
        f.put(
            g,
            a,
            rake,
            0,
            if a == c {
                b(WALL)
            } else {
                stair(SMOOTH_ST, if a < c { f.along } else { f.along.back() })
            },
        );
        if a != c {
            // Corbels follow the rake, every other one.
            f.put(
                g,
                a,
                rake - 1,
                1,
                if (a - c) % 2 == 0 {
                    hung(SMOOTH_ST, f.out.back())
                } else {
                    Part::Slab(SMOOTH_SL, true)
                },
            );
        }
    }
    let point = f.cell(c, 0);
    pinnacle(g, point, eave + half + 1, tip);
}

fn west_gable(g: &mut Grid) {
    let f = Face {
        x: 7,
        z: 0,
        along: Dir::S,
        out: Dir::W,
    };
    gable(&f, g, 18, 5, 12, 23);
    for y in [(2, 5), (8, 11)] {
        lancet(&f, g, (16, 17), y);
        lancet(&f, g, (19, 20), y);
    }
    for a in [17, 19] {
        lancet(&f, g, (a, a), (14, 15));
    }
    // The two carved shields beside the upper windows.
    for a in [14, 22] {
        f.fill(g, (a, a), (9, 10), 0, b(RELIEF));
    }
    for z in [12, 24] {
        pinnacle(g, (7, z), 9, 18);
        g.set(
            7,
            8,
            z,
            hung(SMOOTH_ST, if z == 12 { Dir::S } else { Dir::N }),
        );
    }
    // Steps up to the side doors in the corners.
    let side = Face {
        x: 0,
        z: 13,
        along: Dir::E,
        out: Dir::N,
    };
    side.door(g, 9, 1, 1, true);
    side.put(g, 9, 3, 1, Part::Slab(RELIEF_SLAB, false));
}

/// The way in: the portal under three windows and the coat of arms between two pinnacles.
fn entrance_gable(g: &mut Grid) {
    let f = Face {
        x: 0,
        z: 29,
        along: Dir::E,
        out: Dir::S,
    };
    gable(&f, g, 11, 3, 9, 16);
    // Three lights between columns under the coat of arms.
    for a in [9, 11, 13] {
        lancet(&f, g, (a, a), (7, 9));
    }
    relief(&f, g, 10, 12, &[".#.", "#o#"]);
    // The portal: a timber door under traceried glass, thin columns, a pointed gable over it.
    f.window(g, (10, 12), (1, 4), 1, PANES, Head::Arch, SMOOTH_ST);
    f.fill(g, (10, 12), (1, 2), -1, b(SPRUCE_PLANKS));
    f.fill(g, (10, 12), (4, 4), -1, b(SPRUCE_PLANKS));
    f.door(g, 11, 1, 1, true);
    for a in [9, 13] {
        f.fill(g, (a, a), (1, 4), 1, Part::Joined(PALE_OAK_FENCE));
    }
    for (a, p) in [
        (9, stair(SMOOTH_ST, Dir::E)),
        (10, b(WALL)),
        (11, b(WALL)),
        (12, b(WALL)),
        (13, stair(SMOOTH_ST, Dir::W)),
    ] {
        f.put(g, a, 5, 1, p);
    }
    for (a, p) in [
        (10, stair(SMOOTH_ST, Dir::E)),
        (11, b(WALL)),
        (12, stair(SMOOTH_ST, Dir::W)),
    ] {
        f.put(g, a, 6, 1, p);
    }
    f.put(g, 11, 7, 1, Part::Joined(PALE_OAK_FENCE));
    for x in [8, 14] {
        pinnacle(g, (x, 30), 7, 14);
        g.set(x, 6, 30, hung(SMOOTH_ST, Dir::N));
    }
    let w = Face {
        x: 8,
        z: 0,
        along: Dir::S,
        out: Dir::W,
    };
    lancet(&w, g, (26, 27), (2, 4));
    lancet(&w, g, (26, 27), (6, 7));
    // The tower bay over the entrance and the tall round turret on its corner.
    let t = Face {
        x: 0,
        z: 27,
        along: Dir::E,
        out: Dir::S,
    };
    t.window(g, (15, 15), (12, 13), 1, PANES, Head::Flat, RELIEF_STAIRS);
    turret(g, (13, 27), 11, 18);
}

/// The park front's great gable: two tall windows over the medallion of the horseman.
fn south_gable(g: &mut Grid) {
    let f = Face {
        x: 0,
        z: 34,
        along: Dir::E,
        out: Dir::S,
    };
    gable(&f, g, 20, 4, 12, 23);
    for a in [17, 22] {
        lancet(&f, g, (a, a + 1), (9, 12));
        lancet(&f, g, (a, a + 1), (2, 4));
    }
    // No grey line where the medallion comes down between the lower windows.
    for a in [17, 18, 22, 23] {
        f.put(g, a, 5, 0, b(WALL));
    }
    medallion(&f, g, 18, 9, 5);
    for a in [19, 21] {
        f.window(g, (a, a), (14, 15), 1, PANES, Head::Flat, SMOOTH_ST);
        f.put(g, a, 14, 0, Part::Slab(WOOD_SLAB, false));
    }
    for x in [15, 25] {
        pinnacle(g, (x, 34), 9, 20);
        g.set(
            x,
            8,
            34,
            hung(SMOOTH_ST, if x == 15 { Dir::E } else { Dir::W }),
        );
    }
    for (x, out) in [(16, Dir::W), (24, Dir::E)] {
        let s = Face {
            x,
            z: 0,
            along: Dir::S,
            out,
        };
        lancet(&s, g, (30, 31), (8, 11));
        lancet(&s, g, (30, 31), (2, 5));
    }
}

/// The long side to the park, east of the great gable.
fn south_wing(g: &mut Grid) {
    let near = Face {
        x: 0,
        z: 27,
        along: Dir::E,
        out: Dir::S,
    };
    let far = Face {
        x: 0,
        z: 24,
        along: Dir::E,
        out: Dir::S,
    };
    for (f, a) in [(&near, 26), (&near, 29), (&far, 34), (&far, 38)] {
        lancet(f, g, (a, a + 1), (7, 9));
        lancet(f, g, (a, a + 1), (2, 5));
    }
    far.fill(g, (36, 37), (8, 9), 0, b(CHISELED_QUARTZ_BLOCK));
    for at in [(32, 25), (42, 24)] {
        pinnacle(g, at, 7, 17);
        g.set(
            at.0,
            6,
            at.1,
            hung(SMOOTH_ST, if at.0 == 32 { Dir::N } else { Dir::W }),
        );
    }
}

/// The north front: four windows with reliefs between them, the balcony dormer, turrets at both ends.
fn north_front(g: &mut Grid) {
    let f = Face {
        x: 0,
        z: 14,
        along: Dir::E,
        out: Dir::N,
    };
    for a in [19, 23, 30, 34] {
        lancet(&f, g, (a, a + 1), (7, 10));
    }
    for a in [19, 22, 25, 29, 32, 35] {
        lancet(&f, g, (a, a), (2, 4));
    }
    for a in [21, 32] {
        f.fill(g, (a, a + 1), (8, 9), 0, b(CHISELED_QUARTZ_BLOCK));
    }
    medallion(&f, g, 25, 10, 5);
    // The dormer rises through the parapet between two piers, its door on an iron balcony.
    for a in 25..=29 {
        f.fill(g, (a, a), (11, 14), 0, b(WALL));
        f.fill(g, (a, a), (12, 14), -1, b(WALL));
        f.clear(g, a, 11, 1);
    }
    f.window(g, (27, 27), (12, 14), 1, PANES, Head::Flat, RELIEF_STAIRS);
    f.put(g, 26, 15, 0, stair(SMOOTH_ST, Dir::E));
    f.put(g, 27, 15, 0, b(WALL));
    f.put(g, 28, 15, 0, stair(SMOOTH_ST, Dir::W));
    f.put(g, 27, 16, 0, Part::Joined(PALE_OAK_FENCE));
    for a in [25, 29] {
        f.put(g, a, 15, 0, b(WALL));
        f.put(g, a, 16, 0, Part::Joined(PALE_OAK_FENCE));
    }
    f.balcony(g, (26, 28), 12, SMOOTH_QUARTZ_SLAB, IRON_BARS);
    turret(g, (37, 14), 9, 14);
    turret(g, (17, 14), 9, 14);
    // The set-back end wall over the terrace.
    let e = Face {
        x: 0,
        z: 17,
        along: Dir::E,
        out: Dir::N,
    };
    lancet(&e, g, (40, 40), (7, 9));
}

/// The low service wing: paired small windows, square corner turrets taller than its parapet.
fn low_wing(g: &mut Grid) {
    let w = Face {
        x: 11,
        z: 0,
        along: Dir::S,
        out: Dir::W,
    };
    for a in [6, 8, 10] {
        lancet(&w, g, (a, a), (2, 3));
        lancet(&w, g, (a, a), (5, 6));
    }
    let n = Face {
        x: 0,
        z: 5,
        along: Dir::E,
        out: Dir::N,
    };
    for a in [13, 15] {
        lancet(&n, g, (a, a), (2, 3));
        lancet(&n, g, (a, a), (5, 6));
    }
    let e = Face {
        x: 16,
        z: 0,
        along: Dir::S,
        out: Dir::E,
    };
    for a in [7, 10] {
        lancet(&e, g, (a, a), (2, 3));
        lancet(&e, g, (a, a), (5, 6));
    }
    for (x, z, top) in [(11, 5, 11), (16, 5, 11), (11, 12, 12)] {
        for y in 9..=top {
            g.set(x, y, z, b(WALL));
        }
        g.set(x, top + 1, z, Part::Joined(PALE_OAK_FENCE));
    }
}

/// The arcaded porch round the north-east corner, one storey, a crenellated terrace on top.
fn porch(g: &mut Grid) {
    let inside = |x: i32, z: i32| {
        (38..=44).contains(&x) && (14..=16).contains(&z)
            || (42..=44).contains(&x) && (14..=23).contains(&z)
    };
    let edge = |x: i32, z: i32| {
        inside(x, z)
            && Dir::ALL.iter().any(|d| {
                let (nx, nz) = (x + d.step().0, z + d.step().1);
                !inside(nx, nz) && wall_top(nx, nz) == 0
            })
    };
    for x in 37..=45 {
        for z in 13..=24 {
            if !inside(x, z) {
                continue;
            }
            g.set(x, 0, z, b(POLISHED_ANDESITE));
            g.set(x, 6, z, b(WALL));
            if edge(x, z) {
                let pier = [
                    (38, 14),
                    (41, 14),
                    (44, 14),
                    (44, 17),
                    (44, 20),
                    (44, 23),
                    (42, 23),
                ]
                .contains(&(x, z));
                for y in 1..=5 {
                    if pier {
                        g.set(x, y, z, b(WALL));
                    }
                }
                if (x + z) % 2 == 0 {
                    g.set(x, 7, z, b(WALL));
                }
            }
        }
    }
    // Pointed heads: hung stairs either side of each pier.
    for x in 37..=45 {
        for z in 13..=24 {
            if edge(x, z) && g.get(x, 5, z).is_none() {
                if let Some(d) = Dir::ALL.into_iter().find(|d| {
                    matches!(
                        g.get(x + d.step().0, 3, z + d.step().1),
                        Some(Part::Block(_))
                    )
                }) {
                    g.set(x, 5, z, hung(SMOOTH_ST, d));
                }
            }
        }
    }
    for at in [(44, 14), (44, 23)] {
        pinnacle(g, at, 7, 12);
    }
    g.set(40, 5, 15, Part::Block(LANTERN));
    g.set(43, 5, 19, Part::Block(LANTERN));
    let d = Face {
        x: 0,
        z: 17,
        along: Dir::E,
        out: Dir::N,
    };
    d.door(g, 40, 1, 1, true);
    lancet(&d, g, (38, 38), (2, 3));
    let e = Face {
        x: 41,
        z: 0,
        along: Dir::S,
        out: Dir::E,
    };
    lancet(&e, g, (20, 21), (8, 10));
    for a in [18, 21] {
        lancet(&e, g, (a, a + 1), (2, 4));
    }
}

/// Battlemented chimney stacks on the great roof.
fn chimneys(g: &mut Grid) {
    for (x, z) in [(22, 17), (32, 17), (27, 21), (35, 20)] {
        for y in 12..=17 {
            g.set(x, y, z, b(WALL));
            g.set(x + 1, y, z, b(WALL));
        }
        for dx in 0..=1 {
            g.set(x + dx, 18, z, Part::Joined(PALE_OAK_FENCE));
        }
    }
}
