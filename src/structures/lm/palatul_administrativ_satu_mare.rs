//! Palatul Administrativ, Satu Mare (Q4683475) at one block per metre: the brutalist seat of the county and
//! the town by Nicolae Porumbescu, 1972-1984, 15 floors, 97 m (ro.wikipedia; OpenStreetMap height 97).
//!
//! Exposed concrete in deep relief: a tall slab to the north, two lower ones leaning toward it behind, the
//! belfry-like crown over their meeting point with its belt of fins and slanted head; at its foot a raised bar
//! on pillars, three tiers of finned offices on the diagonal and the council wing with its great lean-to roof.
//! Plan, bearing (11.5 degrees, east toward south) and the parts' heights: OpenStreetMap relation 21772891 and
//! its parts (ODbL). Storeys, reliefs, tiers and the crown are measured on an aerial and two street photographs
//! against those (est.).
//!
//! Frame: x runs along the long walls from the west end, z from the square in the north to the boulevard;
//! layer 0 is the pavement, set flush.

use super::facade::*;
use super::kit::*;
use std::collections::BTreeSet;

pub const LAT: f64 = 47.788_74;
pub const LON: f64 = 22.873_20;
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 1_311_579_962),
    ("relation", 21_772_891),
    ("way", 1_511_882_974),
    ("way", 1_511_882_975),
    ("way", 1_511_882_976),
    ("way", 1_511_882_977),
    ("way", 1_511_882_978),
    ("way", 1_511_882_979),
    ("way", 1_578_899_661),
    ("way", 1_578_899_662),
];
pub const ANCHOR_X: f64 = 46.0;
pub const ANCHOR_Z: f64 = 52.0;
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Reaches into the open square: a building there, in the added footprints alone, stands on no map or photograph.
pub const SUPPRESS_HALF_X: f64 = 17.0;
pub const SUPPRESS_HALF_Z: f64 = 46.0;
pub const REACH_M: i32 = 70;
pub const HEIGHT: i32 = 107;

const TURN_DEG: f64 = 11.5;
/// Frame origin: the mapped point lies this far in.
const PIVOT: (f64, f64) = (43.0, 57.0);
const SIDE_X: i32 = 84;
const SIDE_Z: i32 = 90;

const CONCRETE: Block = SMOOTH_STONE;
const PALE: Block = POLISHED_DIORITE;
const PALE_STAIRS: Block = POLISHED_DIORITE_STAIRS;
const PALE_SLAB: Block = POLISHED_DIORITE_SLAB;
const SHADE: Block = POLISHED_ANDESITE;
const PLASTER: Block = SMOOTH_QUARTZ;
const PLASTER_STAIRS: Block = SMOOTH_QUARTZ_STAIRS;
const GLASS_DARK: Block = GRAY_STAINED_GLASS;
const SHEET: Block = SMOOTH_STONE;
const SHEET_SLAB: Block = SMOOTH_STONE_SLAB;
const FLOOR: Block = LIGHT_GRAY_TERRACOTTA;

/// Storey height of the tower and the layer its first office floor starts in.
const STOREY: i32 = 4;
const FIRST: i32 = 13;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Part_ {
    /// North slab, west slab, east slab of the tower.
    North,
    West,
    East,
    /// The box that stands out of the west slab half way up.
    Box,
    /// The raised bar, its end block, the three tiers, the wedge behind them, the council wing, its hall.
    Bar,
    End,
    Tier(i32),
    Wedge,
    Hall,
    Council,
}

/// Distance out from the upper tier's front, toward the square, and along it.
fn diagonal(u: f64, v: f64) -> (f64, f64) {
    let (a, c) = (u - 21.7, v + 31.5);
    (-0.594 * a - 0.805 * c, -0.805 * a + 0.594 * c)
}

/// What stands on a cell: the part, its first and its last-plus-one height, from the parts' mapped outlines
/// (u, v: metres from the mapped point along the frame).
fn part(x: i32, z: i32) -> Option<(Part_, i32, f64)> {
    let (u, v) = (f64::from(x) + 0.5 - PIVOT.0, f64::from(z) + 0.5 - PIVOT.1);
    let within = |a: f64, b: f64, c: f64, d: f64| u >= a && u < b && v >= c && v < d;
    if within(-15.0, 2.0, -17.0, 5.0) {
        return Some((Part_::North, 1, 74.0 + 10.0 * (5.0 - v) / 22.0));
    }
    if within(-38.0, -15.0, 5.0, 25.0) {
        return Some((Part_::West, 1, 61.0 + 10.0 * (v - 5.0) / 20.0));
    }
    if within(-41.0, -38.0, 10.0, 20.0) {
        return Some((Part_::Box, 37, 53.0));
    }
    if within(-15.0, 10.0, 5.0, 25.0) {
        return Some((Part_::East, 1, 65.0 + 8.0 * ((u + 2.0) / 12.0).max(0.0)));
    }
    if within(21.0, 38.0, -31.0, -11.0) {
        return Some((Part_::Hall, 1, 15.0 + 11.0 * (v + 31.0) / 20.0));
    }
    if within(22.0, 38.0, -55.0, -31.0) {
        let saw = (v + 55.0) / 6.0;
        return Some((Part_::Council, 1, 11.0 + saw.floor() + 3.0 * saw.fract()));
    }
    let (n, _) = diagonal(u, v);
    if n > 0.0 && n <= 17.0 && (-1.0..22.0).contains(&u) && v < -12.0 {
        let tier = i32::from(n <= 8.5);
        return Some((Part_::Tier(tier), 1, if tier == 1 { 10.0 } else { 6.0 }));
    }
    if n <= 0.0
        && (2.0..21.0).contains(&u)
        && v < 5.0
        && (u - 9.3) + (v - 4.5) * 1.05 <= 1.0 + (21.0 - u) * 0.0
    {
        return Some((Part_::Tier(2), 1, 14.0));
    }
    if (9.0..35.5).contains(&u)
        && (-11.5..15.5).contains(&v)
        && (u - 9.6) * 0.945 + (v - 15.4) <= 0.0
    {
        return Some((Part_::Wedge, 1, 16.0));
    }
    if within(-39.5, -31.0, -31.0, -14.0) {
        return Some((Part_::End, if v < -20.0 { 6 } else { 1 }, 14.0));
    }
    if within(-39.0, -1.0, -27.5, -14.0) {
        return Some((Part_::Bar, if v < -20.0 { 6 } else { 1 }, 12.0));
    }
    None
}

fn within(y: i32, from: i32, to: i32) -> bool {
    (from..=to).contains(&y)
}

fn solid(x: i32, y: i32, z: i32) -> bool {
    part(x, z).is_some_and(|(_, from, top)| y >= from && y < top.floor() as i32)
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    shell(&mut g);
    undercroft(&mut g);
    entrance(&mut g);
    end_block(&mut g);
    council(&mut g);
    crown(&mut g);
    let mut t = Turned::new(&g, TURN_DEG, PIVOT);
    debug_assert!(t.anchor == (ANCHOR_X, ANCHOR_Z), "anchor {:?}", t.anchor);
    let top = |u: f64, v: f64| {
        let (x, z) = (u.floor() as i32, v.floor() as i32);
        // Within a cell the slope runs on, so the roof planes come out even.
        part(x, z).map(|(_, _, h)| (h + 0.5, h.floor() as i32))
    };
    t.roof(
        (0.0, f64::from(SIDE_X), 0.0, f64::from(SIDE_Z)),
        SHEET,
        SHEET_SLAB,
        PALE,
        &top,
    );
    mast(&mut t);
    let mut out = t.grid;
    tie_small(&mut out, 0, 60);
    drop_floating(&mut out, 0, 80);
    finish(&out)
}

/// One relief cell of the tower's window fronts, four metres square: `a` along the wall, `y` up it.
/// Returns whether the wall opens there and what stands a metre out of it.
fn relief(a: i32, y: i32) -> (bool, Option<Part>) {
    let (c, r) = (a.rem_euclid(4), (y - FIRST).rem_euclid(STOREY));
    match (c, r) {
        // Upright fins between the bays, cut back over every sill.
        (0, 1..=3) => (false, Some(b(PALE))),
        // The sill panel stands out, its underside slanted.
        (_, 0) => (false, Some(Part::Slab(PALE_SLAB, true))),
        (_, 1 | 2) => (true, None),
        _ => (false, None),
    }
}

fn shell(g: &mut Grid) {
    let mut glass: BTreeSet<(i32, i32, i32, Dir)> = BTreeSet::new();
    for x in 0..SIDE_X {
        for z in 0..SIDE_Z {
            let Some((kind, from, top)) = part(x, z) else {
                continue;
            };
            g.set(x, 0, z, b(SHADE));
            for y in from..top.floor() as i32 {
                let out = Dir::ALL
                    .into_iter()
                    .find(|d| !solid(x + d.step().0, y, z + d.step().1));
                let near =
                    (-2..=2).any(|dx: i32| (-2..=2).any(|dz: i32| !solid(x + dx, y, z + dz)));
                let tower = matches!(kind, Part_::North | Part_::West | Part_::East | Part_::Box);
                let wall = if tower { CONCRETE } else { PLASTER };
                if let Some(out) = out {
                    g.set(x, y, z, b(wall));
                    let a = if out.step().0 == 0 { x } else { z };
                    let (ox, oz) = (x + out.step().0, z + out.step().1);
                    if tower {
                        let last = top.floor() as i32 - 6;
                        if y < FIRST {
                            // The foot of the slabs, where nothing is built against it: two rows of wide windows.
                            if a.rem_euclid(4) != 0 && (within(y, 2, 4) || within(y, 7, 9)) {
                                glass.insert((x, y, z, out));
                            }
                            continue;
                        }
                        if y >= last && kind != Part_::Box {
                            continue;
                        }
                        let (open, relief) = if out == Dir::N || out == Dir::S {
                            relief(a, y)
                        } else {
                            flank(kind, a, y)
                        };
                        if open {
                            glass.insert((x, y, z, out));
                        }
                        if let Some(p) = relief {
                            if g.get(ox, y, oz).is_none() && !solid(ox, y, oz) {
                                g.set(ox, y, oz, p);
                            }
                        }
                    } else {
                        offices(g, &mut glass, kind, (x, y, z), out);
                    }
                } else if near {
                    g.set(x, y, z, b(wall));
                } else if y >= from
                    && ((y - FIRST).rem_euclid(STOREY) == 0
                        || y == from
                        || y + 1 == top.floor() as i32)
                {
                    g.set(x, y, z, b(FLOOR));
                } else if (y - FIRST).rem_euclid(STOREY) == 3
                    && x.rem_euclid(7) == 3
                    && z.rem_euclid(7) == 3
                    && solid(x, y + 1, z)
                {
                    g.set(x, y, z, b(SEA_LANTERN));
                } else if x.rem_euclid(9) == 0
                    && (z.rem_euclid(5) != 2 || (y - FIRST).rem_euclid(STOREY) == 3)
                {
                    g.set(x, y, z, b(PLASTER));
                }
            }
        }
    }
    for (x, y, z, out) in glass {
        let (dx, dz) = out.step();
        if g.get(x - dx, y, z - dz).is_some() {
            g.clear(x, y, z);
            g.set(x - dx, y, z - dz, b(GLASS_DARK));
        }
    }
    head_of_the_slab(g);
}

/// The flanks are blank but for one stack of loggias, a slab at every floor.
fn flank(kind: Part_, a: i32, y: i32) -> (bool, Option<Part>) {
    let from = if kind == Part_::North { 56 } else { 74 };
    let r = (y - FIRST).rem_euclid(STOREY);
    if !(from..from + 4).contains(&a) {
        // A row of slits beside the loggias.
        return (a == from - 3 && r == 2, None);
    }
    match r {
        0 => (false, Some(Part::Slab(PALE_SLAB, true))),
        1 => (true, Some(Part::Joined(ANDESITE_WALL))),
        2 => (true, None),
        _ => (false, None),
    }
}

/// The low fronts: tall fins every third metre, glass between them, a sill course.
fn offices(
    g: &mut Grid,
    glass: &mut BTreeSet<(i32, i32, i32, Dir)>,
    kind: Part_,
    (x, y, z): (i32, i32, i32),
    out: Dir,
) {
    let (ox, oz) = (x + out.step().0, z + out.step().1);
    let (u, v) = (f64::from(x) + 0.5 - PIVOT.0, f64::from(z) + 0.5 - PIVOT.1);
    let (a, rows, foot) = match kind {
        Part_::Tier(t) => (
            diagonal(u, v).1.floor() as i32,
            [(2, 4), (7, 8), (11, 12)][t as usize],
            [1, 6, 10][t as usize],
        ),
        Part_::Bar if out == Dir::N => (x, (8, 10), 6),
        Part_::Bar | Part_::Wedge => (if out.step().0 == 0 { x } else { z }, (8, 10), 1),
        Part_::Hall if out != Dir::W => (if out.step().0 == 0 { x } else { z }, (4, 6), 1),
        _ => return,
    };
    let fin = a.rem_euclid(3) == 0;
    if fin && y >= foot && !solid(ox, y, oz) && kind != Part_::Hall {
        g.set(ox, y, oz, b(PLASTER));
        return;
    }
    if !fin && (rows.0..=rows.1).contains(&y) {
        glass.insert((x, y, z, out));
    }
    if !fin && kind == Part_::Wedge && (3..=5).contains(&y) {
        glass.insert((x, y, z, out));
    }
    if !fin && y == rows.0 - 1 && !solid(ox, y, oz) && matches!(kind, Part_::Bar | Part_::Wedge) {
        g.set(ox, y, oz, hung(PLASTER_STAIRS, out.back()));
    }
}

/// The north slab's head: a loggia of four fins two storeys high under a plain cornice, a flared course of
/// brackets at its foot.
fn head_of_the_slab(g: &mut Grid) {
    let f = Face {
        x: 0,
        z: 40,
        along: Dir::E,
        out: Dir::N,
    };
    for a in 28..=44 {
        for y in 70..=77 {
            f.clear(g, a, y, 1);
            if (a - 28) % 4 == 0 {
                f.put(g, a, y, 0, b(PALE));
                f.put(g, a, y, 1, b(PALE));
            } else {
                f.clear(g, a, y, 0);
                f.clear(g, a, y, -1);
                f.put(g, a, y, -2, b(SHADE));
            }
        }
        for y in 78..=82 {
            f.put(g, a, y, 0, b(CONCRETE));
            f.put(g, a, y, 1, b(CONCRETE));
        }
        for y in FIRST + 7..FIRST + 9 {
            f.put(
                g,
                a,
                y,
                1,
                if a % 4 == 0 {
                    b(PALE)
                } else {
                    hung(PALE_STAIRS, Dir::S)
                },
            );
        }
    }
    // The lit clock panel in the cornice.
    f.fill(g, (33, 39), (80, 81), 1, b(BLACK_CONCRETE));
    f.fill(g, (34, 38), (80, 80), 1, b(SEA_LANTERN));
}

/// Under the raised bar: pillars, the glazed entrance hall set back.
fn undercroft(g: &mut Grid) {
    for x in (6..42).step_by(6) {
        for z in [31, 35] {
            for y in 1..=5 {
                if g.get(x, y, z).is_none() {
                    g.set(x, y, z, b(PLASTER));
                }
            }
            g.set(x, 0, z, b(SHADE));
        }
    }
    for x in 3..42 {
        for z in 26..38 {
            if part(x, z).is_some() {
                g.set(x, 0, z, b(SHADE));
            }
        }
    }
}

fn entrance(g: &mut Grid) {
    let f = Face {
        x: 0,
        z: 37,
        along: Dir::E,
        out: Dir::N,
    };
    for a in 14..=40 {
        if a % 4 == 0 {
            f.fill(g, (a, a), (1, 5), 0, b(SHADE));
        } else {
            f.window(g, (a, a), (1, 4), 1, GLASS_DARK, Head::Flat, PLASTER_STAIRS);
        }
    }
    for (a, left) in [(25, true), (26, false), (29, true), (30, false)] {
        f.door(g, a, 1, 1, left);
    }
}

/// The bar's western end: a cage of tall fins standing over its roof.
fn end_block(g: &mut Grid) {
    for (f, from, to) in [
        (
            Face {
                x: 0,
                z: 26,
                along: Dir::E,
                out: Dir::N,
            },
            4,
            11,
        ),
        (
            Face {
                x: 4,
                z: 0,
                along: Dir::S,
                out: Dir::W,
            },
            27,
            42,
        ),
    ] {
        for a in from..=to {
            if (a - from) % 3 == 0 {
                f.fill(g, (a, a), (6, 15), 0, b(PLASTER));
                f.fill(g, (a, a), (6, 15), 1, b(PLASTER));
            } else {
                f.window(
                    g,
                    (a, a),
                    (8, 11),
                    1,
                    GLASS_DARK,
                    Head::Flat,
                    PLASTER_STAIRS,
                );
            }
        }
    }
    for (x, z) in [(5, 28), (10, 28), (5, 34), (10, 34)] {
        for y in 0..=5 {
            g.set(x, y, z, b(PLASTER));
        }
    }
    for x in 7..=8 {
        for z in 30..=33 {
            for y in 13..=18 {
                g.set(x, y, z, b(PALE));
            }
        }
    }
}

/// The council wing: band windows and balconies on its north end, a blank west wall with the coat of arms.
fn council(g: &mut Grid) {
    let n = Face {
        x: 0,
        z: 2,
        along: Dir::E,
        out: Dir::N,
    };
    for (y0, y1) in [(2, 3), (5, 6), (9, 9)] {
        n.window(
            g,
            (67, 78),
            (y0, y1),
            2,
            GLASS_DARK,
            Head::Flat,
            PLASTER_STAIRS,
        );
        for a in (67..=78).step_by(4) {
            n.fill(g, (a, a), (y0, y1), 0, b(PLASTER));
            n.fill(g, (a, a), (y0, y1), -1, b(PLASTER));
        }
        n.fill(
            g,
            (66, 79),
            (y0 - 1, y0 - 1),
            1,
            Part::Slab(SMOOTH_QUARTZ_SLAB, true),
        );
    }
    let e = Face {
        x: 80,
        z: 0,
        along: Dir::S,
        out: Dir::E,
    };
    for c in (5..=43).step_by(4) {
        for (y0, y1) in [(3, 4), (7, 8)] {
            e.window(
                g,
                (c, c + 1),
                (y0, y1),
                1,
                GLASS_DARK,
                Head::Flat,
                PLASTER_STAIRS,
            );
        }
    }
    let w = Face {
        x: 65,
        z: 0,
        along: Dir::S,
        out: Dir::W,
    };
    for (i, row) in ["bbbrr", "bbyrr", "rryyb", ".ryb."].iter().enumerate() {
        for (k, ch) in row.chars().enumerate() {
            let block = match ch {
                'b' => BLUE_TERRACOTTA,
                'r' => RED_TERRACOTTA,
                'y' => YELLOW_TERRACOTTA,
                _ => continue,
            };
            w.put(g, 7 + k as i32, 10 - i as i32, 0, b(block));
        }
    }
    let door = Face {
        x: 0,
        z: 2,
        along: Dir::E,
        out: Dir::N,
    };
    door.put(g, 73, 3, 0, b(PLASTER));
    door.door(g, 73, 1, 1, true);
    door.put(g, 73, 0, -1, b(SHADE));
}

/// The crown over the meeting of the slabs: a flaring shaft, the belt of fins round its lookout, the head
/// cut slantwise from east to west.
fn crown(g: &mut Grid) {
    // Shaft: x 29..43, z 62..75.
    let (x0, x1, z0, z1) = (29, 43, 62, 75);
    let mut ring = |y: i32, grow: i32, lo: i32, put: &dyn Fn(i32, i32, bool) -> Option<Part>| {
        for x in x0 - grow..=x1 + grow {
            for z in z0 - grow..=z1 + grow {
                let edge = x <= x0 - grow + 1
                    || x >= x1 + grow - 1
                    || z <= z0 - grow + 1
                    || z >= z1 + grow - 1;
                let outer = x == x0 - grow || x == x1 + grow || z == z0 - grow || z == z1 + grow;
                if y >= lo && edge {
                    if let Some(p) = put(x, z, outer) {
                        g.set(x, y, z, p);
                    }
                }
            }
        }
    };
    for y in 58..=70 {
        ring(y, 0, 58, &|_, _, _| Some(b(CONCRETE)));
    }
    for (y, grow) in [(71, 1), (72, 1), (73, 2), (74, 2)] {
        ring(y, grow, 58, &|_, _, _| Some(b(CONCRETE)));
        ring(y, grow - 1, 58, &|_, _, _| Some(b(CONCRETE)));
    }
    // The lookout: glass set back behind paired fins, a sill and a lintel course.
    for y in 75..=81 {
        ring(y, 2, 58, &|x, z, outer| {
            let a = if x == x0 - 2 || x == x1 + 2 { z } else { x };
            let fin = a.rem_euclid(3) == 0;
            match (y, outer) {
                (75 | 81, _) => Some(b(PALE)),
                (_, true) => fin.then_some(b(PALE)),
                (78, false) => Some(b(SHADE)),
                (_, false) => Some(b(GLASS_DARK)),
            }
        });
    }
    // Fins standing out of the belt's corners, slanted heads.
    for (x, z) in [(x0 - 3, 64), (x0 - 3, 72), (x1 + 3, 64), (x1 + 3, 72)] {
        for y in 73..=85 {
            g.set(x, y, z, b(PALE));
            if y > 80 && y < 85 {
                g.set(if x < x0 { x + 1 } else { x - 1 }, y, z, b(PALE));
            }
        }
    }
    // Floors, so nothing hangs free inside.
    for x in x0 - 1..=x1 + 1 {
        for z in z0 - 1..=z1 + 1 {
            for y in [75, 82] {
                g.set(x, y, z, b(CONCRETE));
            }
        }
    }
    for (x, z) in [(33, 66), (39, 66), (33, 71), (39, 71)] {
        g.set(x, 81, z, b(SEA_LANTERN));
    }
    // The head, a tall wedge: its roof falls from 97 m in the east to 82 m in the west.
    for x in x0 + 1..=x1 {
        let top = 97 - ((x1 - x) * 15 + 6) / 13;
        for z in z0 + 1..=z1 - 1 {
            for y in 82..=top {
                let edge = x <= x0 + 2 || x >= x1 - 1 || z <= z0 + 2 || z >= z1 - 2 || y >= top - 2;
                if edge {
                    g.set(x, y, z, b(if y == top { PALE } else { CONCRETE }));
                }
            }
        }
        // Deep slots in the head's sides.
        if (39..=40).contains(&x) {
            for y in 89..=92 {
                for z in [z0 + 1, z1 - 1] {
                    g.clear(x, y, z);
                    g.set(x, y, if z < 70 { z + 1 } else { z - 1 }, b(BLACK_CONCRETE));
                }
            }
        }
    }
}

/// The lattice mast on the crown's low side, red and white.
fn mast(t: &mut Turned) {
    let (x, z) = t.world_cell(33.5, 69.0);
    for y in 86..=107 {
        let part = match y {
            ..=95 => b(PALE),
            96..=104 if (y / 2) % 2 == 0 => b(RED_CONCRETE),
            96..=104 => b(WHITE_CONCRETE),
            _ => Part::Joined(IRON_BARS),
        };
        t.grid.set(x, y, z, part);
        if y <= 92 {
            t.grid.set(x + 1, y, z, b(PALE));
            t.grid.set(x, y, z + 1, b(PALE));
            t.grid.set(x + 1, y, z + 1, b(PALE));
        }
    }
}
