//! Reök-palota (Szeged, Hungary, Q1248789) at one block per metre, x east, y up, z south.
//!
//! The Art Nouveau corner palace Ede Magyar built for Iván Reök in 1906-1907 at the corner of
//! Tisza Lajos körút 56 and Kölcsey utca: undulating white walls, irises with green leaves,
//! pale green striped panels under a wavy zinc cornice, green wrought iron, and a parabolic
//! crown with a dark bird on its top over the round corner.
//!
//! Plan: OSM way 110311806 gives the outline, 22.4 m on Kölcsey utca and 38.8 m on the
//! boulevard, turned 30.3 degrees (east toward south), with the corner between them cut.
//! Heights are estimates from the photographs against the 4.3 m shop arches (no published
//! figure found): balcony 6 m, second floor 10 m, cornice 17 m, crown 21 m.
//! Wikimedia Commons pictures show both street fronts and the corner; the courtyard under its
//! 2007 glass roof and the garden side are not in them and are drawn plain.
//!
//! The house is described in its own frame, `u` along Kölcsey utca and `v` along the boulevard
//! from the corner, and drawn straight onto the world grid. The street fronts are drawn in flat panels, a bay or a window axis
//! each: the wall steps only between them, always beside a pier, so it stays a closed plane with
//! single windows set back in it.

use super::kit::*;
use std::f64::consts::FRAC_PI_2;

/// The middle of the outline's frame.
pub const LAT: f64 = 46.251_504_9;
pub const LON: f64 = 20.145_377_6;
pub const OSM_IDS: &[(&str, u64)] = &[("way", 110_311_806)];
pub const ANCHOR_X: f64 = 24.0;
pub const ANCHOR_Z: f64 = 27.0;
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
pub const SUPPRESS_HALF_X: f64 = 9.0;
pub const SUPPRESS_HALF_Z: f64 = 9.0;
pub const REACH_M: i32 = 26;
pub const HEIGHT: i32 = 25;

/// Fronts on Kölcsey utca and the boulevard, corner radius (m), bearing of `u`.
const W: f64 = 22.4;
const L: f64 = 38.8;
const R: f64 = 4.3;
const TURN: f64 = 30.3;
/// Half the length of the round corner along the wall; `s` counts from its middle.
const HALF: f64 = FRAC_PI_2 * R / 2.0;
/// Width of a wing, and the courtyard's far side.
const WING: f64 = 12.0;
const WING_N: f64 = 11.0;
const COURT_S: f64 = 28.0;

const FLOOR1: i32 = 6;
const FLOOR2: i32 = 11;
const CORNICE: i32 = 17;
const TOP: i32 = 25;

const WALL: Block = SMOOTH_QUARTZ;
const WALL_ST: Block = SMOOTH_QUARTZ_STAIRS;
const WALL_SLAB: Block = SMOOTH_QUARTZ_SLAB;
const BASE: Block = POLISHED_GRANITE;
const MINT: Block = PRISMARINE_BRICKS;
const IRON: Block = WAXED_OXIDIZED_COPPER_GRATE;
const CANOPY_SLAB: Block = DARK_PRISMARINE_SLAB;
/// The irises: a course of half blocks.
const IRIS: Block = LIGHT_BLUE_TERRACOTTA;
const IRIS_SLAB: Block = PURPUR_SLAB;
const ZINC: Block = SMOOTH_STONE;
const ZINC_SLAB: Block = SMOOTH_STONE_SLAB;
const ROOF: Block = POLISHED_DEEPSLATE;
const ROOF_SLAB: Block = POLISHED_DEEPSLATE_SLAB;
const PANE: Block = GRAY_STAINED_GLASS;
const SHUTTER: Block = WHITE_CONCRETE;
const JOINERY: Block = DARK_OAK_PLANKS;
const FLOOR: Block = SPRUCE_PLANKS;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Corner,
    /// One window axis with shutters.
    Strip,
    /// Oriel, balcony, canopy and shell gable.
    Risalit,
    /// Three windows, the middle ones with balconies.
    Group,
    /// The entrance with its great arch and gable.
    Centre,
    /// Kölcsey utca: a wide window in a green field over a pair, over a double arch.
    Wide,
    /// Kölcsey utca: the last bay, one axis under a gable of its own.
    End,
}

/// Bays from the far end of a front to the corner, each with the widths of its flat panels.
const BOULEVARD: [(Kind, &[i32]); 6] = [
    (Kind::Risalit, &[3]),
    (Kind::Group, &[4, 3]),
    (Kind::Centre, &[7]),
    (Kind::Group, &[4, 3]),
    (Kind::Risalit, &[3]),
    (Kind::Strip, &[3]),
];
const KOLCSEY: [(Kind, &[i32]); 4] = [
    (Kind::End, &[5]),
    (Kind::Wide, &[5]),
    (Kind::Risalit, &[3]),
    (Kind::Strip, &[3]),
];

/// What a front asks for at one cell.
enum Ask {
    Put(Part),
    Air,
    /// Nothing special: wall if the cell lies in it.
    Rest,
    /// Leave what is there.
    Skip,
}
use Ask::{Air, Put, Rest, Skip};

fn sincos() -> (f64, f64) {
    TURN.to_radians().sin_cos()
}

fn to_frame(x: i32, z: i32) -> (f64, f64) {
    let (s, c) = sincos();
    let (e, n) = (f64::from(x) + 0.5 - ANCHOR_X, f64::from(z) + 0.5 - ANCHOR_Z);
    (W / 2.0 + e * c + n * s, L / 2.0 - e * s + n * c)
}

fn to_cell(u: f64, v: f64) -> (i32, i32) {
    let (s, c) = sincos();
    let (a, d) = (u - W / 2.0, v - L / 2.0);
    (
        (ANCHOR_X + a * c - d * s).floor() as i32,
        (ANCHOR_Z + a * s + d * c).floor() as i32,
    )
}

/// Distance out from the street wall and the place along it, `s` positive on the boulevard.
fn street(u: f64, v: f64) -> (f64, f64) {
    let (p, q) = (R - u, R - v);
    if p > 0.0 && q > 0.0 {
        (p.hypot(q) - R, (p.atan2(q) - FRAC_PI_2 / 2.0) * R)
    } else if -u > -v {
        (-u, v - R + HALF)
    } else {
        (-v, -(u - R + HALF))
    }
}

/// One step of the facade: the wall's front cell, the way out of the wall, and where it stands.
#[derive(Clone, Copy)]
struct Line {
    x: i32,
    z: i32,
    out: Dir,
    s: f64,
}

impl Line {
    /// The cell `k` blocks out of the wall's front cell (negative: behind it).
    fn at(&self, k: i32) -> (i32, i32) {
        let (dx, dz) = self.out.step();
        (self.x + dx * k, self.z + dz * k)
    }
}

/// The facade steps from the far end of Kölcsey utca round the corner to the end of the boulevard:
/// world columns where the wall looks north, world rows where it looks west.
fn lines() -> Vec<Line> {
    // Past this place on the corner the wall looks more west than north.
    let turn = (45.0 - TURN).to_radians() * R + 0.4;
    let mut all = Vec::new();
    let mut add = |x: i32, z: i32, out: Dir| {
        let (dx, dz) = out.step();
        let ((u, v), (a, c)) = (to_frame(x, z), to_frame(x + dx, z + dz));
        let ((o0, s0), (o1, s1)) = (street(u, v), street(a, c));
        if o0 > 0.0 || o1 <= 0.0 {
            return;
        }
        let s = s0 + (s1 - s0) * o0 / (o0 - o1);
        let (north, end) = (s < turn, if s > 0.0 { L - R + HALF } else { W - R + HALF });
        if north == (out == Dir::N) && s.abs() <= end {
            all.push(Line { x, z, out, s });
        }
    };
    for z in 0..=54 {
        for x in 0..=48 {
            add(x, z, Dir::N);
            add(x, z, Dir::W);
        }
    }
    all.sort_by(|a, c| a.s.total_cmp(&c.s));
    all
}

/// The bay of each line and the line's step from the bay's middle. Moves the lines of each flat
/// panel onto one plane, the mean of the mapped wall behind them.
fn bays(all: &mut [Line]) -> Vec<(Kind, i32)> {
    let mid = (0..all.len())
        .min_by(|&i, &j| all[i].s.abs().total_cmp(&all[j].s.abs()))
        .unwrap_or(0);
    let mut out: Vec<(Kind, i32)> = (0..all.len())
        .map(|i| (Kind::Corner, i as i32 - mid as i32))
        .collect();
    for (front, forward) in [(&BOULEVARD[..], false), (&KOLCSEY[..], true)] {
        let mut order: Vec<usize> = (0..all.len())
            .filter(|&i| all[i].s.abs() > HALF && (all[i].s < 0.0) == forward)
            .collect();
        if !forward {
            order.reverse();
        }
        let mut from = 0;
        for &(kind, panels) in front {
            let n: i32 = panels.iter().sum();
            let mut k = 0;
            for &wide in panels {
                let to = (from + wide as usize).min(order.len());
                let panel = &order[from.min(to)..to];
                let mean = |f: fn(&Line) -> i32| {
                    let sum: i32 = panel.iter().map(|&i| f(&all[i])).sum();
                    (f64::from(sum) / panel.len().max(1) as f64).round() as i32
                };
                let (x, z) = (mean(|l| l.x), mean(|l| l.z));
                for &i in panel {
                    if all[i].out == Dir::W {
                        all[i].x = x;
                    } else {
                        all[i].z = z;
                    }
                    out[i] = (kind, k - n / 2);
                    k += 1;
                }
                from = to;
            }
        }
        for &i in &order[from..] {
            out[i] = (Kind::Strip, 1);
        }
    }
    out
}

/// A window set back by one in the wall whose face stands at `face`.
fn window(k: i32, face: i32) -> Ask {
    if k == face - 1 {
        Put(b(PANE))
    } else {
        Air
    }
}

/// A shop doorway: dark brown joinery with glass, set back by one.
fn shop(k: i32, face: i32, y: i32) -> Ask {
    if k == face - 1 {
        Put(b(if y == 1 || y == 4 { JOINERY } else { PANE }))
    } else {
        Air
    }
}

/// The irises under the cornice, single flowers with wall between them.
fn iris(i: i32, k: i32, y: i32) -> Option<Ask> {
    (k == 0 && y == 16 && i % 2 == 0).then(|| Put(b(IRIS)))
}

fn corner(i: i32, k: i32, y: i32, inward: Dir) -> Ask {
    let a = i.abs();
    if k <= 0 && (1..=4).contains(&y) && (a == 0 || a == 2) {
        return shop(k, 0, y);
    }
    // Iris capitals on the round columns.
    if k == 0 && y == 4 && (a == 1 || a == 3) {
        return Put(Part::Slab(IRIS_SLAB, true));
    }
    if k <= 0 && (a == 0 && (7..=9).contains(&y) || a == 2 && matches!(y, 7..=9 | 12..=14)) {
        return window(k, 0);
    }
    // The little oriel with its canopy.
    if a <= 1 && k == 1 {
        match y {
            FLOOR2 => return Put(hung(WALL_ST, inward)),
            13 | 14 if a == 1 => return Put(b(PANE)),
            12..=15 => return Put(b(WALL)),
            _ => {}
        }
    }
    if y == 16 && a <= 1 && (1..=2).contains(&k) {
        return Put(Part::Slab(CANOPY_SLAB, a == 0));
    }
    // Three green panels in the crown.
    if k == 0 && a % 2 == 0 && (17..=19 - a / 2).contains(&y) {
        return Put(b(MINT));
    }
    if y > CORNICE {
        Skip
    } else {
        Rest
    }
}

fn strip(i: i32, k: i32, y: i32) -> Ask {
    if i == 0 && k <= 0 {
        match y {
            1..=4 => return shop(k, 0, y),
            7..=9 | 12..=14 => return if k == -1 { Put(b(SHUTTER)) } else { Air },
            10 | FLOOR2 if k == 0 => return Put(b(MINT)),
            _ => {}
        }
    }
    iris(i, k, y).unwrap_or(Rest)
}

fn risalit(i: i32, k: i32, y: i32, inward: Dir) -> Ask {
    if i == 0 && k <= 0 {
        match y {
            1..=4 => return shop(k, 0, y),
            7..=9 => return window(k, 1),
            12..=14 => return window(k, 0),
            _ => {}
        }
    }
    match (k, y) {
        // Oriel on a corbel; its roof is the balcony above, a canopy over that.
        (1, FLOOR1) => Put(hung(WALL_ST, inward)),
        (1, 7..=9) if i == 0 => Air,
        (1, 7..=FLOOR2) => Put(b(WALL)),
        (1, 12) => Put(b(IRON)),
        (1..=2, 15) => Put(Part::Slab(CANOPY_SLAB, i == 0)),
        // The shell, its ears a little higher than its middle.
        (-2..=1, 16..=18) if k < 1 || y >= 17 => Put(b(WALL)),
        (-2..=1, 19) if i != 0 => Put(Part::Slab(WALL_SLAB, false)),
        (-2..=1, 19..) => Air,
        _ => Rest,
    }
}

fn group(i: i32, k: i32, y: i32, up: Dir) -> Ask {
    let a = i.abs();
    // Two shops, each under an arch two steps wide.
    if matches!(a, 1 | 2) && k <= 0 && (1..=4).contains(&y) {
        let away = if (a == 2) == (i > 0) { up } else { up.back() };
        return if k == 0 && y == 4 {
            Put(hung(WALL_ST, away))
        } else {
            shop(k, 0, y)
        };
    }
    if a % 2 == 0 && k <= 0 {
        match y {
            7..=9 | 12..=14 => return window(k, 0),
            _ => {}
        }
    }
    match (k, y) {
        // The balconies stay on the middle panel, steps -1 and 0.
        (1, FLOOR1 | FLOOR2) if matches!(i, -1 | 0) => Put(Part::Slab(WALL_SLAB, true)),
        (1, 7 | 12) if matches!(i, -1 | 0) => Put(b(IRON)),
        _ => iris(i, k, y).unwrap_or(Rest),
    }
}

/// Top of the entrance gable, in half blocks, at each step from its middle: one soft curve with
/// round shoulders.
const GABLE: [i32; 4] = [42, 41, 39, 36];

fn centre(i: i32, k: i32, y: i32, up: Dir) -> Ask {
    let a = i.abs();
    let away = if i > 0 { up } else { up.back() };
    // Two arched doorways, a pillar between them, in a wall one block proud.
    if matches!(a, 1 | 2) && k <= 1 {
        match y {
            1..=4 => return shop(k, 1, y),
            5 if k == 1 => return Put(hung(WALL_ST, if a == 2 { away } else { away.back() })),
            5 => return Put(b(if k == 0 { JOINERY } else { WALL })),
            _ => {}
        }
    }
    if y >= 16 {
        let h = GABLE[a as usize];
        return match k {
            2.. => Rest,
            1 if y == 18 && a == 1 => Put(b(MINT)),
            _ if 2 * y <= h => Put(b(WALL)),
            _ if 2 * y == h + 1 => Put(Part::Slab(WALL_SLAB, false)),
            _ => Air,
        };
    }
    if k <= 0 {
        match y {
            7..=9 | 12..=14 if a % 2 == 0 => return window(k, 0),
            _ => {}
        }
        return Rest;
    }
    match (k, y) {
        (1, 1) => Put(b(BASE)),
        (1, 2..=FLOOR1) => Put(b(WALL)),
        // The great arch over both upper floors.
        (1, _) if a == 3 => Put(b(WALL)),
        (1, 15) if a == 2 => Put(hung(WALL_ST, away)),
        (2, FLOOR1) if a == 2 => Put(Part::Slab(WALL_SLAB, true)),
        (1, 7) if a == 2 => Put(b(IRON)),
        (1, FLOOR2) if a <= 1 => Put(b(WALL)),
        (1, 12) if a == 0 => Put(b(IRON)),
        (1, 12) if a == 1 => Put(Part::Slab(WALL_SLAB, false)),
        (1..=2, 15) if a <= 1 => Put(Part::Slab(CANOPY_SLAB, a == 0)),
        _ => Air,
    }
}

fn wide(i: i32, k: i32, y: i32, up: Dir) -> Ask {
    let a = i.abs();
    if k == 0 && a == 1 && y == 4 {
        return Put(hung(WALL_ST, if i > 0 { up } else { up.back() }));
    }
    if k <= 0 && a <= 1 {
        match y {
            1..=4 => return shop(k, 0, y),
            7..=9 if a == 1 => return window(k, 0),
            12..=14 if a == 0 => return window(k, 0),
            12..=14 if a == 1 && k == 0 => return Put(b(MINT)),
            _ => {}
        }
    }
    iris(i, k, y).unwrap_or(Rest)
}

fn end(i: i32, k: i32, y: i32) -> Ask {
    if i == 0 && k <= 0 {
        match y {
            1..=4 => return shop(k, 0, y),
            7..=9 | 12..=14 => return window(k, 0),
            _ => {}
        }
    }
    // Its own low gable, a curve of half blocks.
    let h = [38, 37, 35][i.unsigned_abs().min(2) as usize];
    match (k, y) {
        (-2..=0, 16..) if 2 * y <= h => Put(b(WALL)),
        (-2..=0, 16..) if 2 * y == h + 1 => Put(Part::Slab(WALL_SLAB, false)),
        (-2..=0, 16..) => Air,
        _ => iris(i, k, y).unwrap_or(Rest),
    }
}

/// Rise of the roof over the cornice: hipped wings round the courtyard, a cap over the corner.
fn roof_height(u: f64, v: f64) -> f64 {
    let (o, _) = street(u, v);
    let wing = [u.min(WING - u), v.min(WING_N - v), (v - COURT_S).min(L - v)]
        .into_iter()
        .fold(f64::MIN, f64::max);
    let pitched = f64::from(CORNICE) + 0.8 * wing.min(-o).max(0.0);
    let cap = 19.2 - 0.5 * (u - R).hypot(v - R);
    if u.max(v) < R + 2.5 {
        pitched.max(cap)
    } else {
        pitched
    }
}

fn in_court(u: f64, v: f64) -> bool {
    u > WING && u < W - 1.4 && v > WING_N && v < COURT_S
}

/// Plain rear and courtyard windows, 4 m apart.
fn rear_window(t: f64, y: i32) -> bool {
    ((t + 0.7).rem_euclid(4.0)) < 1.4 && matches!(y, 2..=4 | 7..=9 | 12..=14)
}

/// The house behind its street fronts, and the round balcony.
fn body(u: f64, v: f64, y: i32) -> Option<Part> {
    let (o, s) = street(u, v);
    if u > W || v > L {
        return None;
    }
    if o > 0.0 {
        // The great round balcony on its flaring underside.
        let reach = 2.3 * ((5.4 - s.abs()) / 1.4).clamp(0.0, 1.0);
        return match y {
            5 if o <= reach - 0.9 => Some(b(WALL)),
            FLOOR1 if o <= reach => Some(b(WALL)),
            7 if o <= reach && o > reach - 1.3 => Some(b(IRON)),
            _ => None,
        };
    }
    if y == 0 {
        return Some(b(if in_court(u, v) {
            POLISHED_DIORITE
        } else {
            POLISHED_ANDESITE
        }));
    }
    let yf = f64::from(y);
    if in_court(u, v) {
        let edge = (u - WING).min(W - 1.4 - u).min(v - WING_N).min(COURT_S - v);
        let h = 15.4 + 0.35 * edge;
        return (yf <= h && yf > h - 1.4).then(|| b(LIGHT_GRAY_STAINED_GLASS));
    }
    let hr = roof_height(u, v);
    if y > CORNICE {
        if yf <= hr {
            let closed = u > W - 1.6 || v > L - 1.6 || u.max(v) < 9.0;
            return (closed || yf > hr - 2.0).then(|| b(ROOF));
        }
        return (yf - 0.5 <= hr).then_some(Part::Slab(ROOF_SLAB, false));
    }
    // The straight fronts are walled panel by panel in `grid`; here only the round corner.
    if o > -1.4 && s.abs() < HALF + 0.6 {
        return Some(b(if y == 1 { BASE } else { WALL }));
    }
    // Garden and yard walls and the walls round the courtyard.
    let court = [u - WING, W - 1.4 - u, v - WING_N, COURT_S - v]
        .into_iter()
        .fold(f64::MAX, f64::min);
    if u > W - 1.4 || v > L - 1.4 {
        let garden = v > L - 1.4 && u > 11.0 && u < W - 2.0 && rear_window(u, y);
        let yard = u > W - 1.4 && v > 3.0 && v < L - 2.0 && rear_window(v, y);
        if garden || yard {
            return Some(b(PANE));
        }
        return Some(b(WALL));
    }
    if court > -1.4 {
        let t = if v > WING_N && v < COURT_S { v } else { u };
        // A doorway from the shops to the courtyard.
        if t == v && (v - 19.5).abs() < 1.0 && y <= 3 {
            return None;
        }
        return Some(b(if rear_window(t, y) { PANE } else { WALL }));
    }
    match y {
        FLOOR1 | FLOOR2 => {
            let lamp = u.rem_euclid(6.0) < 1.0 && v.rem_euclid(6.0) < 1.0;
            Some(b(if lamp { SHROOMLIGHT } else { FLOOR }))
        }
        CORNICE => Some(b(ROOF)),
        _ => None,
    }
}

/// A door in front cell `k` of a line, its way in and out kept free.
fn door(g: &mut Grid, l: &Line, k: i32) {
    let (dx, dz) = l.out.step();
    for y in 1..=2 {
        for j in k - 2..=2 {
            g.clear(l.x + dx * j, y, l.z + dz * j);
        }
        g.set(
            l.x + dx * k,
            y,
            l.z + dz * k,
            Part::Door(l.out.back(), true, y == 2),
        );
    }
}

/// The floors run on to the panels that stand out over the mapped line.
fn floor_at(y: i32) -> Option<Block> {
    match y {
        0 => Some(POLISHED_ANDESITE),
        FLOOR1 | FLOOR2 => Some(FLOOR),
        CORNICE => Some(ROOF),
        _ => None,
    }
}

fn grid() -> Grid {
    let mut g = Grid::default();
    for z in 0..=54 {
        for x in 0..=48 {
            let (u, v) = to_frame(x, z);
            for y in 0..TOP {
                if let Some(p) = body(u, v, y) {
                    g.set(x, y, z, p);
                }
            }
        }
    }
    let mut all = lines();
    let kinds = bays(&mut all);
    // First every panel's plain wall, so that no panel cuts into its neighbour's side.
    let straight: Vec<usize> = (0..all.len())
        .filter(|&i| kinds[i].0 != Kind::Corner)
        .collect();
    for &i in &straight {
        for k in 1..=4 {
            let (x, z) = all[i].at(k);
            for y in 0..TOP {
                g.clear(x, y, z);
            }
        }
    }
    for &i in &straight {
        for k in -4..=0 {
            let (x, z) = all[i].at(k);
            for y in 0..=CORNICE {
                // The ends of the long bays are walled deeper, down to the plane of the next bay.
                let deep = if matches!(kinds[i], (Kind::Group | Kind::Centre, 3 | -3)) {
                    -4
                } else {
                    -2
                };
                if k >= deep && y < CORNICE {
                    g.set(
                        x,
                        y,
                        z,
                        b(match y {
                            0 => POLISHED_ANDESITE,
                            1 => BASE,
                            _ => WALL,
                        }),
                    );
                } else if let Some(blk) = floor_at(y) {
                    g.cells.entry((x, y, z)).or_insert(b(blk));
                }
            }
        }
    }
    for (l, &(kind, i)) in all.iter().zip(&kinds) {
        let inward = l.out.back();
        let up = if l.out == Dir::W { Dir::N } else { Dir::W };
        for k in -2..=3 {
            let (x, z) = l.at(k);
            for y in 1..TOP {
                let ask = match kind {
                    Kind::Corner => corner(i, k, y, inward),
                    Kind::Strip => strip(i, k, y),
                    Kind::Risalit => risalit(i, k, y, inward),
                    Kind::Group => group(i, k, y, up),
                    Kind::Centre => centre(i, k, y, up),
                    Kind::Wide => wide(i, k, y, up),
                    Kind::End => end(i, k, y),
                };
                match ask {
                    Put(p) => g.set(x, y, z, p),
                    Air if k <= 0 => g.clear(x, y, z),
                    // The zinc cornice flows up and down by half blocks over each bay.
                    Rest if y == CORNICE
                        && matches!(kind, Kind::Strip | Kind::Group | Kind::Wide) =>
                    {
                        let high = kind == Kind::Group && matches!(i, -1 | 0);
                        match k {
                            ..=0 => g.set(x, y, z, b(ZINC)),
                            1 => g.set(x, y, z, Part::Slab(ZINC_SLAB, high)),
                            2 if high => g.set(x, y, z, Part::Slab(ZINC_SLAB, true)),
                            _ => {}
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    // The crown over the corner: one parabola in half blocks, the dark bird on its top.
    for z in 0..=54 {
        for x in 0..=48 {
            let (u, v) = to_frame(x, z);
            let (o, s) = street(u, v);
            if o > 0.0 || o < -2.4 || s.abs() > HALF + 0.3 {
                continue;
            }
            let h = ((21.6 - 0.3 * s * s) * 2.0).round() as i32;
            for y in CORNICE..=h / 2 {
                g.cells.entry((x, y, z)).or_insert(b(WALL));
            }
            if s.abs() < 1.3 {
                g.set(x, h / 2 + 1, z, Part::Slab(POLISHED_BLACKSTONE_SLAB, false));
            } else if h % 2 == 1 {
                g.set(x, h / 2 + 1, z, Part::Slab(WALL_SLAB, false));
            }
        }
    }
    for (l, &(kind, i)) in all.iter().zip(&kinds) {
        match (kind, i) {
            (Kind::Corner, 0) => door(&mut g, l, -1),
            (Kind::Centre, -2 | 1) => door(&mut g, l, 0),
            _ => {}
        }
    }
    // Chimneys at the ridges, and the star on the corner roof.
    for (u, v) in [(6.0, 17.0), (6.0, 30.0), (14.5, 5.5), (17.0, 33.4)] {
        let (x, z) = to_cell(u, v);
        for y in CORNICE + 1..=23 {
            for dx in 0..=1 {
                g.set(x + dx, y, z, b(BRICK));
            }
        }
    }
    let (x, z) = to_cell(R + 1.5, R + 1.5);
    for y in 19..=TOP {
        g.set(
            x,
            y,
            z,
            if y < 22 {
                b(ROOF)
            } else {
                Part::Joined(IRON_BARS)
            },
        );
    }
    drop_floating(&mut g, GROUND_Y, 40);
    g
}

pub fn build() -> PalettizedSchematic {
    finish(&grid())
}
