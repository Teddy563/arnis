//! Gara Fetești (Fetești-Gară, Ialomița county) at one block per metre: the passenger building of 1887 on the
//! Bucharest-Constanța line (LMI IL-II-m-A-14121.01), brick over rusticated yellow plaster, with the red
//! steel and glass hall, bridges and stair towers that a later rebuilding set over and beside it.
//!
//! Plan: OpenStreetMap way 303765070 (ODbL), 70 by 15 m; its walls lie 2.2 degrees off the grid and are drawn
//! square to it (about a metre at the ends). Heights are estimates measured on the one free photograph of the
//! square front against that length: wings 10 m, centre 13 m, glass vault 17 m. The platform side has no free
//! photograph: it repeats the square front without its projections, with a canopy (est.). The tracks and
//! platforms stay the map's.
//!
//! x east, z south toward the square, layer 0 the ground set flush.

use super::facade::*;
use super::kit::*;

pub const LAT: f64 = 44.416_98;
pub const LON: f64 = 27.821_70;
pub const OSM_IDS: &[(&str, u64)] = &[("way", 303_765_070)];
pub const ANCHOR_X: f64 = 30.2;
pub const ANCHOR_Z: f64 = 7.9;
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
pub const SUPPRESS_HALF_X: f64 = 3.0;
pub const SUPPRESS_HALF_Z: f64 = 3.0;
pub const REACH_M: i32 = 43;
pub const HEIGHT: i32 = 18;

const BRICKWORK: Block = TERRACOTTA;
const PLASTER: Block = CUT_SANDSTONE;
const TRIM: Block = SMOOTH_SANDSTONE;
const TRIM_STAIRS: Block = SMOOTH_SANDSTONE_STAIRS;
const TRIM_SLAB: Block = SMOOTH_SANDSTONE_SLAB;
const STEEL: Block = RED_CONCRETE;
const GLASS_DARK: Block = GRAY_STAINED_GLASS;
const GLASS_HALL: Block = LIGHT_GRAY_STAINED_GLASS;
const DOOR_FRAME: Block = DARK_OAK_PLANKS;
const FLOOR: Block = POLISHED_ANDESITE;

/// The building's box: 71 by 15 m, two metres in from the grid's north edge for the canopy.
const LAST_X: i32 = 70;
const NORTH: i32 = 2;
const SOUTH: i32 = 16;
const MID: i32 = 35;
/// The belt between the storeys, the cornice of the wings, that of the centre.
const BELT: i32 = 5;
const CORNICE: i32 = 10;
const CENTRE_TOP: i32 = 13;
/// The old building's ends, its projecting end bays, the glass hall over the middle.
const HOUSE: (i32, i32) = (13, 57);
const HALL: (i32, i32) = (27, 43);
/// The open ways through under the bridges.
const WAYS: [(i32, i32); 2] = [(6, 12), (58, 64)];

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    house(&mut g);
    for f in [front(), platform_side()] {
        windows(&f, &mut g);
    }
    centre(&mut g);
    canopy(&mut g);
    glass_hall(&mut g);
    for (way, tower) in [(WAYS[0], (0, 5)), (WAYS[1], (65, LAST_X))] {
        bridge(&mut g, way);
        stair_tower(&mut g, tower);
    }
    finish(&g)
}

fn front() -> Face {
    Face {
        x: 0,
        z: SOUTH,
        along: Dir::E,
        out: Dir::S,
    }
}

fn platform_side() -> Face {
    Face {
        x: 0,
        z: NORTH,
        along: Dir::E,
        out: Dir::N,
    }
}

/// The old building: walls, floors, the flat roof behind its parapet, lamps in the rooms.
fn house(g: &mut Grid) {
    for x in HOUSE.0..=HOUSE.1 {
        for z in NORTH..=SOUTH {
            g.set(x, 0, z, b(FLOOR));
            let edge = (x - HOUSE.0).min(HOUSE.1 - x).min(z - NORTH).min(SOUTH - z);
            let cross = [20, 30, 40, 50].contains(&x);
            for y in 1..=CORNICE {
                let part = if edge < 2 {
                    match y {
                        1..BELT => PLASTER,
                        BELT | CORNICE => TRIM,
                        _ => BRICKWORK,
                    }
                } else if y == BELT && !(31..=39).contains(&x) || y == CORNICE - 1 {
                    FLOOR
                } else if cross && y < CORNICE - 1 && (z % 7 > 1 || y % 5 > 2) {
                    TRIM
                } else if (y == BELT - 1 || y == CORNICE - 2)
                    && x % 5 == 0
                    && z == 9
                    && !cross
                    && !(31..=39).contains(&x)
                {
                    SEA_LANTERN
                } else {
                    continue;
                };
                g.set(x, y, z, b(part));
            }
        }
    }
}

/// An arched window with a pale surround: sill, head and a glass pane one metre back.
fn arched(f: &Face, g: &mut Grid, a: i32, y: (i32, i32), surround: bool) {
    f.window(g, (a, a), y, 1, GLASS_DARK, Head::Flat, TRIM_STAIRS);
    if surround {
        f.put(g, a, y.0 - 1, 0, b(TRIM));
    }
    f.put(g, a, y.1 + 1, 0, b(TRIM));
}

/// Wings of four windows and the projecting end bays with their yellow panels, on either long side.
fn windows(f: &Face, g: &mut Grid) {
    for a in [22, 24, 27, 29, 41, 43, 46, 48] {
        arched(f, g, a, (2, 3), false);
        arched(f, g, a, (6, 8), false);
    }
    let square = f.out == Dir::S;
    for (from, to) in [(HOUSE.0, 20), (50, HOUSE.1)] {
        let mid = [from + 2, from + 5];
        let d = i32::from(square);
        if square {
            for a in from..=to {
                for y in 1..=CORNICE {
                    let part = match y {
                        1..BELT => PLASTER,
                        BELT | CORNICE => TRIM,
                        _ => BRICKWORK,
                    };
                    f.put(g, a, y, 1, b(part));
                }
                f.put(g, a, 0, 1, b(FLOOR));
            }
        }
        for a in mid {
            for side in [a - 1, a, a + 1] {
                f.fill(g, (side, side), (BELT + 1, 9), d, b(TRIM));
            }
            for y in [(2, 3), (6, 8)] {
                for yy in y.0..=y.1 {
                    f.clear(g, a, yy, d);
                    f.clear(g, a, yy, 0);
                    f.put(g, a, yy, -1, b(GLASS_DARK));
                }
            }
            f.put(g, a, 4, d, b(TRIM));
        }
    }
    // A thin shadow line of slabs under the wings' cornice.
    for a in 21..=49 {
        if !(31..=39).contains(&a) || !square {
            f.put(g, a, CORNICE, 1, Part::Slab(TRIM_SLAB, false));
        }
    }
}

/// The tall centre to the square: three doorways in stone, three bays of arched windows, the clock, the
/// bracketed cornice.
fn centre(g: &mut Grid) {
    let f = front();
    for a in 31..=39 {
        g.set(a, 0, SOUTH + 1, b(FLOOR));
        for d in [1, 0, -1] {
            for y in 1..=CENTRE_TOP {
                let corner = a == 31 || a == 39;
                let part = match y {
                    1..=BELT => TRIM,
                    CENTRE_TOP => TRIM,
                    _ if corner => PLASTER,
                    _ => BRICKWORK,
                };
                f.put(g, a, y, d, b(part));
            }
        }
        f.put(g, a, CENTRE_TOP - 1, 2, hung(TRIM_STAIRS, Dir::N));
        f.put(g, a, CENTRE_TOP, 2, Part::Slab(TRIM_SLAB, true));
        // The side returns stand over the wings' roof.
        for z in SOUTH - 4..SOUTH - 1 {
            if a == 31 || a == 39 {
                for y in CORNICE + 1..=CENTRE_TOP {
                    g.set(a, y, z, b(if y == CENTRE_TOP { TRIM } else { BRICKWORK }));
                }
            }
        }
    }
    for a in [33, 35, 37] {
        // Yellow panel through both upper floors, the windows in it.
        f.fill(g, (a, a), (6, 12), 1, b(TRIM));
        for (y0, y1) in [(6, 7), (10, 11)] {
            for y in y0..=y1 {
                f.clear(g, a, y, 1);
                f.clear(g, a, y, 0);
                f.put(g, a, y, -1, b(GLASS_DARK));
            }
        }
        // Doorway: a wooden door under a fanlight.
        for y in 1..=3 {
            f.clear(g, a, y, 1);
            f.clear(g, a, y, 0);
        }
        f.put(g, a, 3, -1, b(GLASS_DARK));
        f.put(g, a, 4, 1, b(DOOR_FRAME));
        f.door(g, a, 1, 1, a != 37);
    }
    f.put(g, 35, 9, 1, b(WHITE_CONCRETE));
    // The name board over the doors, without its lettering.
    f.fill(g, (34, 36), (5, 5), 2, b(BLUE_CONCRETE));
}

/// The platform side's doors under a flat canopy on brackets.
fn canopy(g: &mut Grid) {
    let f = platform_side();
    for a in [33, 35, 37] {
        f.fill(g, (a - 1, a + 1), (4, 4), 0, b(TRIM));
        f.window(g, (a, a), (1, 3), 1, GLASS_DARK, Head::Flat, TRIM_STAIRS);
        f.door(g, a, 1, 1, a != 37);
        arched(&f, g, a, (6, 8), false);
    }
    for a in 21..=49 {
        for d in 1..=2 {
            f.put(g, a, BELT, d, Part::Slab(SMOOTH_STONE_SLAB, false));
        }
        if a % 4 == 1 {
            f.put(g, a, BELT - 1, 1, hung(TRIM_STAIRS, Dir::S));
        }
    }
}

/// The glass hall that stands over the old roof, and the barrel vault across it from the square to the tracks.
fn glass_hall(g: &mut Grid) {
    let (z0, z1) = (NORTH + 2, SOUTH - 3);
    for x in HALL.0..=HALL.1 {
        for z in z0..=z1 {
            let post = (x - HALL.0) % 4 == 0;
            let edge = x == HALL.0 || x == HALL.1 || z == z0 || z == z1;
            if edge {
                for y in CORNICE + 1..=14 {
                    let steel = y == 14
                        || if z == z0 || z == z1 {
                            post
                        } else {
                            (z - z0) % 3 == 0
                        };
                    if g.get(x, y, z).is_none() {
                        g.set(x, y, z, b(if steel { STEEL } else { GLASS_HALL }));
                    }
                }
            } else {
                g.set(x, 14, z, b(TRIM));
            }
        }
    }
    // The vault: nine metres wide, three and a half high, red ribs, a glazed fan at both ends.
    let crown = [18, 18, 17, 16, 15];
    for z in z0..=z1 {
        for x in MID - 4..=MID + 4 {
            let half = (x - MID).unsigned_abs() as usize;
            let top = crown[half];
            let end = z == z0 || z == z1;
            if !end && half < 4 {
                g.clear(x, 14, z);
            }
            let rib = end || (z - z0) % 3 == 0;
            for y in 14..=top {
                let shell = y == top || half == 3 && y == 15 || half == 4;
                if shell {
                    g.set(
                        x,
                        y,
                        z,
                        b(if rib || half == 4 { STEEL } else { GLASS_HALL }),
                    );
                } else if end {
                    g.set(x, y, z, b(if y == 14 { STEEL } else { GLASS_HALL }));
                }
            }
        }
    }
    // The old roof under the vault is open to the hall below it.
    for x in 32..=38 {
        for z in z0 + 1..z1 {
            g.clear(x, CORNICE - 1, z);
            g.clear(x, CORNICE, z);
        }
    }
}

/// A glazed bridge at first-floor height between the house and a stair tower, the way under it open.
fn bridge(g: &mut Grid, (x0, x1): (i32, i32)) {
    for x in x0..=x1 {
        for z in NORTH..=SOUTH {
            g.set(x, 0, z, b(FLOOR));
            g.set(x, BELT, z, b(STEEL));
            g.set(x, CORNICE, z, b(TRIM));
            if z == NORTH || z == SOUTH {
                let (a, half) = (x - x0, (x1 - x0) / 2);
                for y in BELT + 1..CORNICE {
                    // The truss: a post in the middle, a tie falling from its head to either side.
                    let tie = (a - half).abs() == CORNICE - y;
                    g.set(
                        x,
                        y,
                        z,
                        b(if a == half || tie { STEEL } else { GLASS_HALL }),
                    );
                }
            }
        }
    }
    g.set((x0 + x1) / 2, BELT - 1, (NORTH + SOUTH) / 2, b(SEA_LANTERN));
}

/// A stair tower: plastered foot, two storeys of glass between red posts.
fn stair_tower(g: &mut Grid, (x0, x1): (i32, i32)) {
    for x in x0..=x1 {
        for z in NORTH..=SOUTH {
            g.set(x, 0, z, b(FLOOR));
            g.set(
                x,
                BELT,
                z,
                b(if z == NORTH || z == SOUTH || x == x0 || x == x1 {
                    STEEL
                } else {
                    FLOOR
                }),
            );
            g.set(x, 13, z, b(TRIM));
            let (a, c) = (x - x0, z - NORTH);
            let edge = x == x0 || x == x1 || z == NORTH || z == SOUTH;
            if !edge {
                continue;
            }
            let inner = if x0 == 0 { x == x1 } else { x == x0 };
            let post = if z == NORTH || z == SOUTH {
                a == 0 || x == x1
            } else {
                c % 5 == 0 || c == SOUTH - NORTH
            };
            for y in 1..=12 {
                let part = match y {
                    1..BELT => PLASTER,
                    BELT => continue,
                    CORNICE | 12 => STEEL,
                    // Open to the bridge beside it.
                    _ if inner && y < CORNICE && !post => continue,
                    _ if post => STEEL,
                    _ => GLASS_HALL,
                };
                g.set(x, y, z, b(part));
            }
        }
    }
    let f = front();
    let mid = x0 + 2;
    f.window(
        g,
        (mid, mid + 1),
        (2, 3),
        0,
        GLASS_DARK,
        Head::Flat,
        TRIM_STAIRS,
    );
    f.fill(g, (mid, mid + 1), (2, 3), 0, b(GLASS_DARK));
    // The way in from the passage under the bridge, stairs up inside.
    let (door_x, out) = if x0 == 0 { (x1, Dir::E) } else { (x0, Dir::W) };
    let side = Face {
        x: door_x,
        z: 0,
        along: Dir::S,
        out,
    };
    side.door(g, 9, 1, 0, true);
    for (i, z) in (4..=8).enumerate() {
        let y = 1 + i as i32;
        g.set(mid, y, z, stair(STONE_BRICK_STAIRS, Dir::S));
        g.set(mid + 1, y, z, stair(STONE_BRICK_STAIRS, Dir::S));
        for up in 1..=3 {
            if y + up <= BELT && y + up > 1 {
                g.clear(mid, y + up, z);
                g.clear(mid + 1, y + up, z);
            }
        }
        for under in 1..y {
            g.set(mid, under, z, b(STONE_BRICKS));
            g.set(mid + 1, under, z, b(STONE_BRICKS));
        }
    }
    g.set(mid, 4, 13, b(SEA_LANTERN));
    g.set(mid, 12, 9, b(SEA_LANTERN));
}
