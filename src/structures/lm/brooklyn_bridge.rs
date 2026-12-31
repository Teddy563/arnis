//! Brooklyn Bridge (Q125006) at one block per metre, x east, y up, z south.
//!
//! Real size (en.wikipedia "Brooklyn Bridge", Wikidata Q125006, NPS/ASCE pages, OSM): hybrid cable-stayed / suspension bridge,
//! opened 1883 (John A. Roebling). Main span 486.3 m between the tower centres, two side spans of 280 m, deck 25.9 m wide with
//! two roadways either side of a raised promenade (5.5 m above the roadways), stiffening trusses 10 m deep, four main cables
//! 0.4 m thick, about 400 diagonal stays fanning from the towers. Towers: two gothic masonry towers, 84.8 m above mean water,
//! 43 m across the bridge and 17 m along it, each with two pointed arches 10.3 m wide and 36 m tall over the roadways, the top
//! 48 m above the arch floor. Anchorages: trapezoidal blocks 39 x 36 m at the base, about 27 m high. Total length with the
//! approach viaducts about 1.8 km.
//!
//! The model uses the bridge frame `s` along (from Manhattan, north-west, to Brooklyn, south-east; metres from mid-span),
//! `v` across (positive to the south-west). Each model cell is drawn from its own (`s`, `v`), so nothing is resampled after
//! the 46.4 degree bearing. Cables, stays and suspenders are lines of cells laid in the same frame.
//!
//! Heights: the generated map is flat, the deck is level with the OSM deck over the river (top block = layer `DECK_Y`, 13 over `GROUND_Y`) and the
//! water top block is 22 layers under it. The towers are true size above the deck (arch floor to top 48 m) and stand in the
//! water down to a footing 5 layers under the water top.

use super::kit::*;

pub const LAT: f64 = 40.705667;
pub const LON: f64 = -73.996333;
/// The two stone pylons the generator would otherwise keep; the deck, promenade and outline carry the QID.
pub const OSM_IDS: &[(&str, u64)] = &[("way", 317_352_708), ("way", 1_255_363_983)];
/// Model cell (continuous) of the mid-span point on the deck centre line.
pub const ANCHOR_X: f64 = CX as f64;
pub const ANCHOR_Z: f64 = CZ as f64;
/// The generator buries every column whose lowest block is at or under `GROUND_Y + 2` down to the terrain with stone, so the
/// layer is set 13 under the deck: the deck, trusses and cables hang free and the streets under the approaches stay open,
/// while the towers, anchorages and piers (whose lowest block is under it) carry down to the ground.
pub const GROUND_Y: i32 = 16;
/// The deck's top block (layer `DECK_Y`) meets the ground level at the anchor, which is the OSM deck over the river.
pub const GROUND_OFFSET: i32 = -14;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
pub const SUPPRESS_HALF_X: f64 = 20.0;
pub const SUPPRESS_HALF_Z: f64 = 20.0;
pub const REACH_M: i32 = 750;
/// Top cable layer 80 + 1 - `GROUND_Y`.
pub const HEIGHT: i32 = 65;

const CX: i32 = 424;
const CZ: i32 = 445;
/// Grid cells scanned per axis.
const NX: i32 = 940;
const NZ: i32 = 990;
/// Bearing of the bridge axis: 46.4 degrees east toward south.
const BEARING_DEG: f64 = 46.4;

/// Tower centres along the bridge (m from mid-span): Manhattan, Brooklyn.
const TOWER_N: f64 = -245.6;
const TOWER_S: f64 = 241.2;
/// Anchorage centres (Manhattan -569..-530, Brooklyn +524..+563).
const ANCH_N: f64 = -549.5;
const ANCH_S: f64 = 543.5;
/// Ends of the deck: the Manhattan anchorage's far face (-570.5) to where the Brooklyn street takes over.
const DECK_N: f64 = -572.0;
const DECK_S: f64 = 690.0;
/// Deck centre line across the bridge (OSM outline is v -15.2..+14.5).
const V0: f64 = -0.6;

/// Deck surface layer (top block).
const DECK_Y: i32 = 29;
/// Street level under the approaches (BEFORE run: 20 under the deck, 3 over the river surface).
const STREET_Y: i32 = DECK_Y - 20;
/// Top block of the water.
const WATER_TOP: i32 = DECK_Y - 22;
/// Bottom layer of the tower footings.
const FOOT_Y: i32 = WATER_TOP - 5;
/// Top layer of the tower masonry (arch floor + 48 m).
const TOWER_TOP: i32 = DECK_Y + 48;
/// Cable base layer on the saddles (the cable is two layers thick).
const SADDLE_Y: i32 = TOWER_TOP + 2;
/// Promenade surface layer.
const PROM_Y: i32 = DECK_Y + 5;

/// Span of open water under the deck along the bridge (s), and the width kept wet across it.
const RIVER: (f64, f64) = (-362.0, 226.0);
const RIVER_W: f64 = 14.0;

/// Across positions (from the deck centre line) of the four main cable planes.
const CABLE_V: [f64; 4] = [-12.9, -4.3, 4.3, 12.9];

fn bearing() -> (f64, f64) {
    BEARING_DEG.to_radians().sin_cos()
}

/// Bridge frame (along, across) of a continuous model position.
fn to_frame(x: f64, z: f64) -> (f64, f64) {
    let (sn, cs) = bearing();
    let (dx, dz) = (x - f64::from(CX), z - f64::from(CZ));
    (dx * cs + dz * sn, -dx * sn + dz * cs)
}

/// Continuous model position of a bridge-frame point.
fn to_xz(s: f64, v: f64) -> (f64, f64) {
    let (sn, cs) = bearing();
    (
        f64::from(CX) + s * cs - v * sn,
        f64::from(CZ) + s * sn + v * cs,
    )
}

fn set_empty(g: &mut Grid, x: i32, y: i32, z: i32, p: Part) {
    if g.get(x, y, z).is_none() {
        g.set(x, y, z, p);
    }
}

/// Half width of a pointed (two-centred) arch at height `h` above its floor, or none above the apex.
/// `hw` is the half width of the opening, `top` the apex height.
fn arch_half(h: f64, hw: f64, top: f64) -> Option<f64> {
    if h < 0.0 || h > top {
        return None;
    }
    let r = hw * 2.0;
    let spring = top - (r * r - (r - hw) * (r - hw)).sqrt();
    if h <= spring {
        return Some(hw);
    }
    let d = h - spring;
    Some((r * r - d * d).max(0.0).sqrt() - (r - hw))
}

/// Lays a face-connected run of cube cells (`t` x `t` x `t`) between two continuous positions (x, z) at layers y.
fn line(
    g: &mut Grid,
    a: (f64, f64, i32),
    b2: (f64, f64, i32),
    t: i32,
    part: Part,
    only_empty: bool,
) {
    let len = ((b2.0 - a.0).powi(2) + (b2.1 - a.1).powi(2) + f64::from(b2.2 - a.2).powi(2)).sqrt();
    let steps = (len * 2.0).ceil().max(1.0) as i32;
    let mut last: Option<(i32, i32, i32)> = None;
    for i in 0..=steps {
        let f = f64::from(i) / f64::from(steps);
        let c = (
            (a.0 + (b2.0 - a.0) * f).floor() as i32,
            (f64::from(a.2) + f64::from(b2.2 - a.2) * f).round() as i32,
            (a.1 + (b2.1 - a.1) * f).floor() as i32,
        );
        let mut cur = last.unwrap_or(c);
        loop {
            for dx in 0..t {
                for dy in 0..t {
                    for dz in 0..t {
                        if only_empty {
                            set_empty(g, cur.0 + dx, cur.1 + dy, cur.2 + dz, part);
                        } else {
                            g.set(cur.0 + dx, cur.1 + dy, cur.2 + dz, part);
                        }
                    }
                }
            }
            if cur == c {
                break;
            }
            if cur.0 != c.0 {
                cur.0 += (c.0 - cur.0).signum();
            } else if cur.1 != c.1 {
                cur.1 += (c.1 - cur.1).signum();
            } else {
                cur.2 += (c.2 - cur.2).signum();
            }
        }
        last = Some(c);
    }
}

fn bars() -> Part {
    Part::Joined(IRON_BARS)
}

/// One model cell: its position and its frame coordinates (`w` across the deck centre line).
struct Cell {
    x: i32,
    z: i32,
    s: f64,
    w: f64,
}

fn in_tower(s: f64) -> bool {
    (s - TOWER_N).abs() <= 10.5 || (s - TOWER_S).abs() <= 10.5
}

fn tower_centre(s: f64) -> f64 {
    if (s - TOWER_N).abs() < (s - TOWER_S).abs() {
        TOWER_N
    } else {
        TOWER_S
    }
}

fn in_anchorage(s: f64) -> bool {
    (s - ANCH_N).abs() <= 21.0 || (s - ANCH_S).abs() <= 21.0
}

/// Half widths (along, across) of the tower body at a layer: three stepped tiers, wider footing.
fn tower_half(y: i32) -> (f64, f64) {
    let dy = y - DECK_Y;
    if dy < 0 {
        (9.0, 21.5)
    } else if dy < 28 {
        (8.5, 21.0)
    } else {
        (7.9, 20.0)
    }
}

/// Masonry (block, or none when open) of the tower at a point: `ds` along from the tower centre, `wt` across from its axis.
fn tower_block(ds: f64, wt: f64, y: i32) -> Option<Block> {
    let dy = y - DECK_Y;
    let (hs, hw) = tower_half(y);
    // corbel and cornice courses widen the head
    let (hs, hw) = match y - (TOWER_TOP - 3) {
        0 => (hs + 0.5, hw + 0.5),
        1..=3 => (hs + 1.2, hw + 1.2),
        _ => (hs, hw),
    };
    if ds.abs() > hs || wt.abs() > hw {
        return None;
    }
    let mut frame = false;
    if dy >= 0 {
        let h = f64::from(dy);
        for ca in [-8.6, 8.6] {
            if arch_half(h, 5.15, 36.0).is_some_and(|half| (wt - ca).abs() <= half) {
                return None;
            }
            frame |= arch_half(h - 0.5, 5.15 + 1.4, 36.0 + 1.4)
                .is_some_and(|half| (wt - ca).abs() <= half)
                && ds.abs() >= hs - 1.6;
        }
        // promenade slot through the centre pier
        if wt.abs() <= 2.4 && dy <= 11 {
            return None;
        }
    }
    let band = matches!(dy, 37 | 38 | 45 | 46) || y == TOWER_TOP - 3 || y == TOWER_TOP;
    Some(if y <= WATER_TOP + 1 {
        SMOOTH_STONE
    } else if frame || band {
        POLISHED_DIORITE
    } else {
        SMOOTH_STONE
    })
}

/// Tower masonry for one cell, hollow inside (a shell about 3 cells thick); returns whether the column has masonry.
fn tower(g: &mut Grid, c: &Cell) -> bool {
    let ds = c.s - tower_centre(c.s);
    let wt = c.w + V0 + 0.9; // tower axis at v = -0.9
    let mut any = false;
    for y in FOOT_Y..=TOWER_TOP {
        let Some(block) = tower_block(ds, wt, y) else {
            continue;
        };
        let deep = y > FOOT_Y + 1
            && y < TOWER_TOP - 4
            && [(1.3, 0.0), (-1.3, 0.0), (0.0, 1.3), (0.0, -1.3)]
                .iter()
                .all(|&(a, w)| tower_block(ds + a, wt + w, y).is_some())
            && [-1, 1]
                .iter()
                .all(|&d| tower_block(ds, wt, y + d).is_some());
        if deep {
            continue;
        }
        g.set(c.x, y, c.z, b(block));
        any = true;
    }
    if any {
        // parapet ring and saddle housings above the head
        let (hs, hw) = (tower_half(TOWER_TOP).0 + 1.2, tower_half(TOWER_TOP).1 + 1.2);
        if ds.abs() <= hs && wt.abs() <= hw && (ds.abs() > hs - 1.0 || wt.abs() > hw - 1.0) {
            g.set(c.x, TOWER_TOP + 1, c.z, b(POLISHED_DIORITE));
        }
        for cw in CABLE_V {
            if ds.abs() <= 3.0 && (c.w - cw).abs() <= 1.6 {
                g.set(c.x, TOWER_TOP + 1, c.z, b(SMOOTH_STONE));
            }
        }
    }
    any
}

/// Roadway, underside beam, rails and promenade girder for one cell of the deck.
fn deck(g: &mut Grid, c: &Cell) {
    let aw = c.w.abs();
    let approach = c.s > ANCH_S + 21.0;
    let half = if approach { 13.4 } else { 14.0 };
    if aw > half {
        return;
    }
    let (x, z) = (c.x, c.z);
    let block = if aw <= 2.6 {
        LIGHT_GRAY_CONCRETE
    } else {
        GRAY_CONCRETE
    };
    set_empty(g, x, DECK_Y, z, b(block));
    // outer rail: bars under a two-cell top rail
    if aw >= half - 1.5 {
        set_empty(g, x, DECK_Y + 1, z, bars());
        set_empty(g, x, DECK_Y + 2, z, b(LIGHT_GRAY_CONCRETE));
    }
    // raised promenade on the centre line
    if !approach && c.s > ANCH_N - 21.0 {
        if aw <= 2.0 {
            let post = c.s.rem_euclid(8.0) < 1.6;
            for y in DECK_Y + 1..PROM_Y {
                if aw >= 1.0 && (post || y == PROM_Y - 1) {
                    set_empty(g, x, y, z, b(LIGHT_GRAY_CONCRETE));
                }
            }
            set_empty(g, x, PROM_Y, z, b(SMOOTH_SANDSTONE));
        } else if aw <= 2.7 {
            set_empty(g, x, PROM_Y, z, b(LIGHT_GRAY_CONCRETE));
            set_empty(g, x, PROM_Y + 1, z, bars());
        }
    }
}

/// Stiffening trusses under the deck edges: chords, posts and diagonals, 10 m deep.
fn truss(g: &mut Grid, c: &Cell) {
    if c.s < ANCH_N + 21.0 || c.s > ANCH_S - 21.0 || in_tower(c.s) {
        return;
    }
    let aw = c.w.abs();
    if !(12.3..=14.0).contains(&aw) {
        return;
    }
    let bottom = DECK_Y - 10;
    let ph = c.s.rem_euclid(12.0);
    let tri = (ph - 6.0).abs() / 6.0; // 1 at the posts, 0 mid-bay
    for y in bottom..DECK_Y {
        let h = f64::from(y - bottom) / 8.0;
        let diag = (h - tri).abs() <= 0.15;
        if y <= bottom + 1 || diag {
            set_empty(g, c.x, y, c.z, b(SMOOTH_SANDSTONE));
        }
    }
}

/// Whether the anchorage masonry holds a point: a trapezoid with the roadway and promenade portals cut through it.
fn anchorage_solid(ds: f64, wt: f64, y: i32) -> bool {
    let top = DECK_Y + 27;
    let f = f64::from((y - DECK_Y).max(0)) / 27.0;
    let (mut hs, mut hw) = (19.5 - 3.0 * f, 18.0 - 4.0 * f);
    if y >= top - 2 {
        hs += 1.0;
        hw += 1.0;
    }
    if ds.abs() > hs || wt.abs() > hw {
        return false;
    }
    let dy = y - DECK_Y;
    if dy < 0 {
        return true;
    }
    let h = f64::from(dy);
    let portal = [-8.4, 8.4]
        .iter()
        .any(|&ca| arch_half(h, 5.0, 12.0).is_some_and(|half| (wt - ca).abs() <= half))
        || (wt.abs() <= 2.4 && dy <= 11);
    !portal
}

/// Anchorage block, hollow inside; returns whether the column has masonry.
fn anchorage(g: &mut Grid, c: &Cell) -> bool {
    let ac = if (c.s - ANCH_N).abs() < (c.s - ANCH_S).abs() {
        ANCH_N
    } else {
        ANCH_S
    };
    let ds = c.s - ac;
    let wt = c.w + V0 + 0.9;
    let top = DECK_Y + 27;
    let mut any = false;
    for y in STREET_Y..=top {
        if !anchorage_solid(ds, wt, y) {
            continue;
        }
        let deep = y > STREET_Y + 2
            && y < top - 3
            && [(1.3, 0.0), (-1.3, 0.0), (0.0, 1.3), (0.0, -1.3)]
                .iter()
                .all(|&(a, w)| anchorage_solid(ds + a, wt + w, y))
            && [-1, 1].iter().all(|&d| anchorage_solid(ds, wt, y + d));
        if deep {
            continue;
        }
        let dy = y - DECK_Y;
        let block = if y == top || y == top - 2 || dy == 14 {
            POLISHED_DIORITE
        } else {
            SMOOTH_STONE
        };
        g.set(c.x, y, c.z, b(block));
        any = true;
    }
    any
}

/// Approach viaduct piers beyond the Brooklyn anchorage; returns whether the column has a pier.
fn approach(g: &mut Grid, c: &Cell) -> bool {
    if c.s <= ANCH_S + 21.0 || c.s > DECK_S - 4.0 {
        return false;
    }
    let k = (c.s - (ANCH_S + 33.0)).rem_euclid(24.0);
    if k < 4.0 && ((c.w.abs() - 9.0).abs() <= 1.8 || c.w.abs() <= 1.6) {
        for y in STREET_Y..DECK_Y - 1 {
            g.set(c.x, y, c.z, b(SMOOTH_STONE));
        }
        return true;
    }
    false
}

/// Water under the deck over the river (the model clears its columns, so it puts the water back).
fn water(g: &mut Grid, c: &Cell) {
    if c.s < RIVER.0 || c.s > RIVER.1 || c.w.abs() > RIVER_W {
        return;
    }
    set_empty(g, c.x, WATER_TOP, c.z, b(WATER));
}

/// Lower face (layer) of the main cable at `s`: a parabola over the main span, shallow sags down to the anchorages.
fn cable_y(s: f64) -> f64 {
    let top = f64::from(SADDLE_Y);
    let low = f64::from(DECK_Y + 2);
    let end = f64::from(DECK_Y + 22);
    if s < TOWER_N {
        let t = (s - TOWER_N) / (ANCH_N + 21.0 - TOWER_N);
        top + (end - top) * t - 7.0 * 4.0 * t * (1.0 - t)
    } else if s > TOWER_S {
        let t = (s - TOWER_S) / (ANCH_S - 21.0 - TOWER_S);
        top + (end - top) * t - 7.0 * 4.0 * t * (1.0 - t)
    } else {
        let (mid, half) = ((TOWER_N + TOWER_S) / 2.0, (TOWER_S - TOWER_N) / 2.0);
        low + (top - low) * ((s - mid) / half).powi(2)
    }
}

/// Main cables, 2 x 2 cells, from anchorage to anchorage over the saddles.
fn cables(g: &mut Grid) {
    for w in CABLE_V {
        let mut prev: Option<(f64, f64, i32)> = None;
        let mut s = ANCH_N + 21.0;
        while s <= ANCH_S - 21.0 {
            let (x, z) = to_xz(s, V0 + w);
            let p = (x - 1.0, z - 1.0, cable_y(s).round() as i32);
            if let Some(q) = prev {
                line(g, q, p, 2, b(SMOOTH_SANDSTONE), false);
            }
            prev = Some(p);
            s += 1.0;
        }
    }
}

/// Vertical suspenders over the main span.
fn suspenders(g: &mut Grid) {
    for w in CABLE_V {
        let mut s = TOWER_N + 8.0;
        while s <= TOWER_S - 8.0 {
            let (x, z) = to_xz(s, V0 + w);
            let (x, z) = (x.floor() as i32, z.floor() as i32);
            for y in DECK_Y + 3..cable_y(s).round() as i32 {
                set_empty(g, x, y, z, bars());
            }
            s += 16.0;
        }
    }
}

/// Diagonal stays fanning from each tower head to the deck, in the four cable planes.
fn stays(g: &mut Grid) {
    for tc in [TOWER_N, TOWER_S] {
        for w in CABLE_V {
            for dir in [-1.0, 1.0] {
                let (x0, z0) = to_xz(tc + 8.5 * dir, V0 + w);
                let a = (x0 - 0.5, z0 - 0.5, TOWER_TOP);
                let mut d = 24.0;
                while d <= 108.0 {
                    let (x1, z1) = to_xz(tc + (8.5 + d) * dir, V0 + w);
                    line(g, a, (x1 - 0.5, z1 - 0.5, DECK_Y + 3), 1, bars(), true);
                    d += 12.0;
                }
            }
        }
    }
}

/// Fills the corner-only contacts the bearing leaves between diagonal neighbours so every part stays face-connected.
fn mend(g: &mut Grid) {
    let cells: Vec<_> = g.cells.iter().map(|(&k, &p)| (k, p)).collect();
    for ((x, y, z), p) in cells {
        for (a, c) in [(1, 0), (0, 1), (1, 1)] {
            for sgn in [-1, 1] {
                let (d1, d2) = match (a, c) {
                    (1, 0) => ((1, 0, 0), (0, sgn, 0)),
                    (0, 1) => ((0, 1, 0), (0, 0, sgn)),
                    _ => ((1, 0, 0), (0, 0, sgn)),
                };
                let (u, v) = (
                    (x + d1.0, y + d1.1, z + d1.2),
                    (x + d2.0, y + d2.1, z + d2.2),
                );
                let diag = (x + d1.0 + d2.0, y + d1.1 + d2.1, z + d1.2 + d2.2);
                if g.get(diag.0, diag.1, diag.2).is_some()
                    && g.get(u.0, u.1, u.2).is_none()
                    && g.get(v.0, v.1, v.2).is_none()
                {
                    g.set(v.0, v.1, v.2, p);
                }
            }
        }
    }
}

/// Joins floating pieces to the rest: each piece reaches along a short straight run of cells to the nearest grounded block.
fn attach(g: &mut Grid) {
    use std::collections::{HashMap, HashSet, VecDeque};
    const N6: [(i32, i32, i32); 6] = [
        (1, 0, 0),
        (-1, 0, 0),
        (0, 1, 0),
        (0, -1, 0),
        (0, 0, 1),
        (0, 0, -1),
    ];
    for _ in 0..6 {
        let mut ground: HashSet<(i32, i32, i32)> = g
            .cells
            .keys()
            .filter(|k| k.1 <= GROUND_Y)
            .copied()
            .collect();
        let mut q: VecDeque<_> = ground.iter().copied().collect();
        while let Some((x, y, z)) = q.pop_front() {
            for (a, c, d) in N6 {
                let n = (x + a, y + c, z + d);
                if g.cells.contains_key(&n) && ground.insert(n) {
                    q.push_back(n);
                }
            }
        }
        let mut comp: HashMap<(i32, i32, i32), usize> = HashMap::new();
        let mut comps: Vec<Vec<(i32, i32, i32)>> = Vec::new();
        for &k in g.cells.keys() {
            if ground.contains(&k) || comp.contains_key(&k) {
                continue;
            }
            let id = comps.len();
            let mut cells = vec![k];
            comp.insert(k, id);
            let mut i = 0;
            while i < cells.len() {
                let (x, y, z) = cells[i];
                i += 1;
                for (a, c, d) in N6 {
                    let n = (x + a, y + c, z + d);
                    if g.cells.contains_key(&n)
                        && !ground.contains(&n)
                        && comp.insert(n, id).is_none()
                    {
                        cells.push(n);
                    }
                }
            }
            comps.push(cells);
        }
        if comps.is_empty() {
            return;
        }
        for cells in comps {
            #[allow(clippy::type_complexity)]
            let mut best: Option<(i32, Vec<(i32, i32, i32)>, Part)> = None;
            for &(x, y, z) in &cells {
                for (a, c, d) in N6 {
                    for len in 1..=14 {
                        let end = (x + a * (len + 1), y + c * (len + 1), z + d * (len + 1));
                        if ground.contains(&end) {
                            if best.as_ref().is_none_or(|b| len < b.0) {
                                let run = (1..=len)
                                    .map(|i| (x + a * i, y + c * i, z + d * i))
                                    .collect();
                                best = Some((len, run, g.cells[&(x, y, z)]));
                            }
                            break;
                        }
                        if g.cells
                            .contains_key(&(x + a * len, y + c * len, z + d * len))
                        {
                            break;
                        }
                    }
                }
            }
            if let Some((_, run, p)) = best {
                for (x, y, z) in run {
                    g.set(x, y, z, p);
                }
            }
        }
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    for z in 0..NZ {
        for x in 0..NX {
            let (s, v) = to_frame(f64::from(x) + 0.5, f64::from(z) + 0.5);
            let c = Cell { x, z, s, w: v - V0 };
            if c.w.abs() > 23.0 || !(DECK_N..=DECK_S).contains(&s) {
                continue;
            }
            if in_tower(s) {
                tower(&mut g, &c);
            }
            if in_anchorage(s) {
                anchorage(&mut g, &c);
            }
            if (DECK_N..=DECK_S).contains(&s) {
                deck(&mut g, &c);
                truss(&mut g, &c);
                approach(&mut g, &c);
                water(&mut g, &c);
            }
        }
    }
    cables(&mut g);
    suspenders(&mut g);
    stays(&mut g);
    mend(&mut g);
    attach(&mut g);
    finish(&g)
}
