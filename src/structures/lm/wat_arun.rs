//! Wat Arun, the Temple of Dawn (Bangkok, Q724970), at one block per metre.
//!
//! Real: the central prang of Wat Arun Ratchawararam on the west bank of the Chao Phraya, raised to its
//! present form under Rama II-III (finished 1851), restored 2013-17 (lime plaster, brighter than before).
//! Height 67 m (th.wikipedia, "สูง 67 เมตร"; en.wikipedia quotes 66.8-86 m, a popular figure is 82 m: DOUBT).
//! Three terraces (the model builds the lower one the OSM stupa part maps, 55 m, and the 40 m second one),
//! four satellite prangs at the corners, four mondop gates on the axes (5-tier prasat roofs), a crown cone
//! with a trident. OSM: central prang way 23482275 (34 x 34 m), terrace way 1020893594 (55 x 55 m), corner
//! prangs 1148151954-7 (8.3 m), mondops 1148151950-3. Whole complex turned 18.6 degrees from the grid.
//!
//! Frame: origin on the corner point between the four centre cells (everything mirrors i -> -1-i), +x toward
//! the river (front), +z to the right of the front. Cell sizes are even so the centre stays a cell corner.

use super::kit::*;

pub const LAT: f64 = 13.74370;
pub const LON: f64 = 100.48892;
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 23482275),
    ("way", 1020893594),
    ("way", 1148151950),
    ("way", 1148151951),
    ("way", 1148151952),
    ("way", 1148151953),
    ("way", 1148151954),
    ("way", 1148151955),
    ("way", 1148151956),
    ("way", 1148151957),
];
pub const ANCHOR_X: f64 = ANCH.0 as f64;
pub const ANCHOR_Z: f64 = ANCH.1 as f64;
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 1;
pub const SUPPRESS_HALF_X: f64 = 38.0;
pub const SUPPRESS_HALF_Z: f64 = 38.0;
pub const REACH_M: i32 = 8;
pub const HEIGHT: i32 = 68;

/// Where the prang centre lands after the turn (checked in `build`).
const ANCH: (i32, i32) = (37, 37);
/// Clockwise from east toward south: the front (river side) faces compass 71.4, 18.6 degrees north of east.
const TURN_DEG: f64 = -18.6;
/// Grid offset of the local frame before the turn.
const C: i32 = 40;

const WHITE: Block = SMOOTH_QUARTZ;
const LEDGE: Block = SMOOTH_QUARTZ_SLAB;
const DARK: Block = DEEPSLATE_TILES;
const FLOOR: Block = LIGHT_GRAY_CONCRETE;
const EDGE: Block = STONE_BRICKS;
const STEP: Block = SMOOTH_STONE;
const GREEN: Block = GREEN_STAINED_HARDENED_CLAY;
/// Porcelain accent rows, one per band, cycling.
const ACCENT: [Block; 4] = [
    CYAN_TERRACOTTA,
    LIGHT_BLUE_TERRACOTTA,
    ORANGE_TERRACOTTA,
    GREEN,
];

fn p(g: &mut Grid, x: i32, y: i32, z: i32, part: Part) {
    g.set(x + C, y, z + C, part);
}

/// Quarter turns clockwise (east toward south) about the centre corner, on cell indices.
fn rot(k: usize, x: i32, z: i32) -> (i32, i32) {
    match k % 4 {
        0 => (x, z),
        1 => (-z - 1, x),
        2 => (-x - 1, -z - 1),
        _ => (z, -x - 1),
    }
}

fn rot_dir(d: Dir, k: usize) -> Dir {
    let mut d = d;
    for _ in 0..k % 4 {
        d = match d {
            Dir::N => Dir::E,
            Dir::E => Dir::S,
            Dir::S => Dir::W,
            Dir::W => Dir::N,
        };
    }
    d
}

/// Distance of the cell centre from the centre corner along one axis.
fn ad(i: i32) -> f64 {
    (f64::from(i) + 0.5).abs()
}

/// One stepped course of the prang: layers y0..=y1, half-width `hw`, rounded (octagon) or indented corners.
#[derive(Clone, Copy)]
struct Band {
    y0: i32,
    y1: i32,
    hw: i32,
    round: bool,
}

const fn band(y0: i32, y1: i32, hw: i32, round: bool) -> Band {
    Band { y0, y1, hw, round }
}

const BANDS: [Band; 12] = [
    band(10, 12, 17, true),
    band(13, 15, 16, true),
    band(16, 18, 15, true),
    band(19, 21, 14, true),
    band(22, 25, 12, false),
    band(26, 28, 11, false),
    band(29, 31, 10, false),
    band(32, 35, 9, false),
    band(36, 38, 8, false),
    band(39, 41, 7, false),
    band(42, 45, 6, false),
    band(46, 49, 5, false),
];

/// Whether the cell (x, z) is part of the band's plan: a square with rounded or indented corners and a
/// shallow bay bulging out of the middle of every face.
fn inside(b: &Band, x: i32, z: i32) -> bool {
    let (dx, dz) = (ad(x), ad(z));
    let h = f64::from(b.hw);
    if dx < h && dz < h {
        if b.round {
            return dx + dz <= 2.0 * h - 6.0;
        }
        if dx > h - 2.0 && dz > h - 2.0 {
            // corner: only the diagonal bead stays
            return dx < h - 1.0 && dz < h - 1.0;
        }
        return true;
    }
    let pw = if b.hw >= 11 { 3.0 } else { 2.0 };
    (dx < h + 1.0 && dz < pw && dx >= h) || (dz < h + 1.0 && dx < pw && dz >= h)
}

fn exposed(b: &Band, x: i32, z: i32) -> bool {
    !(inside(b, x + 1, z) && inside(b, x - 1, z) && inside(b, x, z + 1) && inside(b, x, z - 1))
}

fn main_prang(g: &mut Grid) {
    for (i, bd) in BANDS.iter().enumerate() {
        let accent = ACCENT[i % 4];
        let reach = bd.hw + 1;
        let niche = bd.y1 - bd.y0 >= 3 && bd.hw < 14;
        let nw = if bd.hw >= 9 { 2.0 } else { 1.0 };
        let h = f64::from(bd.hw);
        for x in -reach..reach {
            for z in -reach..reach {
                if !inside(bd, x, z) {
                    continue;
                }
                let (dx, dz) = (ad(x), ad(z));
                for y in bd.y0..=bd.y1 {
                    let mut part = b(WHITE);
                    if y == bd.y1 && exposed(bd, x, z) {
                        part = b(accent);
                    }
                    if niche && y > bd.y0 && y < bd.y1 {
                        let face = (dz < nw && dx > h - 2.0) || (dx < nw && dz > h - 2.0);
                        if face {
                            let depth = dx.max(dz);
                            if depth > h - 1.0 {
                                continue;
                            }
                            part = b(DARK);
                        }
                    }
                    p(g, x, y, z, part);
                }
                // ledge on the cells the next band leaves free
                if BANDS.get(i + 1).is_some_and(|n| !inside(n, x, z)) {
                    p(g, x, bd.y1 + 1, z, Part::Slab(LEDGE, false));
                }
            }
        }
    }
    // base niches for the four Indra / Erawan figures: deep dark recess with a pale figure and a gold head
    for k in 0..4 {
        for y in 14..=17 {
            for v in -2..2 {
                for u in 13..=18 {
                    let (x, z) = rot(k, u, v);
                    g.cells.remove(&(x + C, y, z + C));
                }
                let (x, z) = rot(k, 12, v);
                p(g, x, y, z, b(DARK));
            }
        }
        for v in -1..1 {
            let (x, z) = rot(k, 13, v);
            p(g, x, 14, z, b(WHITE));
            p(g, x, 15, z, b(WHITE));
            p(g, x, 16, z, b(GOLD_BLOCK));
        }
    }
}

/// Terrace block with a brick rim; `top` is the top layer.
fn slab_box(g: &mut Grid, lo: i32, hi: i32, y0: i32, y1: i32) {
    for x in lo..=hi {
        for z in lo..=hi {
            let rim = x == lo || x == hi || z == lo || z == hi;
            for y in y0..=y1 {
                p(g, x, y, z, b(if rim && y >= 1 { EDGE } else { FLOOR }));
            }
        }
    }
}

fn terraces(g: &mut Grid) {
    slab_box(g, -28, 27, 0, 3);
    slab_box(g, -20, 19, 4, 9);
    for k in 0..4 {
        let d = rot_dir(Dir::W, k);
        // lower stairs, 4 wide, climbing toward the prang
        for (u, y) in [(28, 3), (29, 2), (30, 1)] {
            for v in -2..2 {
                let (x, z) = rot(k, u, v);
                for yy in 0..y {
                    p(g, x, yy, z, b(EDGE));
                }
                p(g, x, y, z, stair(STEP, d));
            }
        }
        // second-terrace stairs, 6 wide, running through the mondop
        for (n, u) in (20..=25).enumerate() {
            let y = 9 - n as i32;
            for v in -3..3 {
                let (x, z) = rot(k, u, v);
                for yy in 4..y {
                    p(g, x, yy, z, b(EDGE));
                }
                p(g, x, y, z, stair(STEP, d));
            }
        }
    }
}

/// Mondop gate: two white piers with dark Buddha recesses, a 5-tier prasat roof over the stair passage.
fn mondops(g: &mut Grid) {
    for k in 0..4 {
        let set = |g: &mut Grid, u: i32, y: i32, v: i32, part: Part| {
            let (x, z) = rot(k, u, v);
            p(g, x, y, z, part);
        };
        for u in 22..=26 {
            for y in 4..=9 {
                for v in (-6..=-4).chain(3..=5) {
                    set(g, u, y, v, b(WHITE));
                }
            }
        }
        for y in 5..=7 {
            for v in [-5, 4] {
                set(g, 26, y, v, b(DARK));
            }
        }
        // accent course under the roof
        for u in 22..=26 {
            for v in (-6..=-4).chain(3..=5) {
                set(g, u, 9, v, b(CYAN_TERRACOTTA));
            }
        }
        let lo = [22, 23, 23, 24, 24];
        let hi = [26, 26, 25, 25, 24];
        for i in 0..5 {
            let mat = if i % 2 == 0 { ORANGE_TERRACOTTA } else { GREEN };
            for u in lo[i]..=hi[i] {
                for v in -(6 - i as i32)..=(5 - i as i32) {
                    set(g, u, 10 + i as i32, v, b(mat));
                }
            }
        }
        for y in 15..=16 {
            for v in -1..=0 {
                set(g, 24, y, v, b(GOLD_BLOCK));
            }
        }
    }
}

/// Band layers and width of a corner prang: (y0, y1, width).
const CORNER: [(i32, i32, i32); 5] = [(4, 8, 9), (9, 13, 7), (14, 18, 5), (19, 23, 5), (24, 27, 3)];
/// Centre cells of the four satellite prangs.
const CORNER_CELLS: [(i32, i32); 4] = [(21, 21), (21, -22), (-22, 21), (-22, -22)];

fn corner_prangs(g: &mut Grid) {
    for (cx, cz) in CORNER_CELLS {
        for (i, &(y0, y1, w)) in CORNER.iter().enumerate() {
            let h = (w - 1) / 2;
            let accent = ACCENT[(i + 2) % 4];
            for x in cx - h..=cx + h {
                for z in cz - h..=cz + h {
                    let edge = (x - cx).abs() == h || (z - cz).abs() == h;
                    for y in y0..=y1 {
                        let part = if y == y1 && edge { b(accent) } else { b(WHITE) };
                        p(g, x, y, z, part);
                    }
                    // ledge on the cells the next band leaves free
                    if let Some(&(_, _, w2)) = CORNER.get(i + 1) {
                        let h2 = (w2 - 1) / 2;
                        if (x - cx).abs() > h2 || (z - cz).abs() > h2 {
                            p(g, x, y1 + 1, z, Part::Slab(LEDGE, false));
                        }
                    }
                }
            }
            // small dark recess on each face of the 7-wide band
            if w == 7 {
                for y in y0 + 1..=y0 + 2 {
                    for (dx, dz) in [(h, 0), (-h, 0), (0, h), (0, -h)] {
                        p(g, cx + dx, y, cz + dz, b(DARK));
                    }
                }
            }
        }
    }
}

/// World position of a local point (metres from the centre corner) after the turn.
fn world(anchor: (f64, f64), u: f64, v: f64) -> (f64, f64) {
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    (anchor.0 + c * u - s * v, anchor.1 + s * u + c * v)
}

/// Fills a disc about a world point; cell centres within `r`.
fn disc(g: &mut Grid, cx: f64, cz: f64, r: f64, y: i32, f: &dyn Fn(f64) -> Part) {
    let n = r.ceil() as i32 + 1;
    let (ix, iz) = (cx.floor() as i32, cz.floor() as i32);
    for x in ix - n..=ix + n {
        for z in iz - n..=iz + n {
            let d = (f64::from(x) + 0.5 - cx).hypot(f64::from(z) + 0.5 - cz);
            if d <= r {
                g.set(x, y, z, f(d));
            }
        }
    }
}

/// Fills the oriented box (local metres u, v about the centre corner) in the world grid.
fn obox(g: &mut Grid, anchor: (f64, f64), u: (f64, f64), v: (f64, f64), y: (i32, i32), part: Part) {
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    let (wx, wz) = world(anchor, (u.0 + u.1) / 2.0, (v.0 + v.1) / 2.0);
    let n = ((u.1 - u.0).hypot(v.1 - v.0) / 2.0).ceil() as i32 + 1;
    for x in wx.floor() as i32 - n..=wx.floor() as i32 + n {
        for z in wz.floor() as i32 - n..=wz.floor() as i32 + n {
            let (a, d) = (f64::from(x) + 0.5 - anchor.0, f64::from(z) + 0.5 - anchor.1);
            let (lu, lv) = (c * a + s * d, -s * a + c * d);
            if lu >= u.0 && lu <= u.1 && lv >= v.0 && lv <= v.1 {
                for yy in y.0..=y.1 {
                    g.set(x, yy, z, part);
                }
            }
        }
    }
}

/// Main crown radius at layer y (50..=63): convex ogive with two collars.
fn crown_r(y: i32) -> f64 {
    let t = f64::from(y - 50) / 13.0;
    let base = 0.8 + 3.2 * (1.0 - t.powf(1.9)).powf(0.9);
    let bump = if (53..=54).contains(&y) {
        0.8
    } else if (58..=59).contains(&y) {
        0.6
    } else {
        0.0
    };
    base + bump
}

fn crowns(g: &mut Grid, anchor: (f64, f64)) {
    // ledge round the foot of the main crown
    let mut ring: Vec<(i32, i32)> = Vec::new();
    for x in (anchor.0 as i32 - 8)..=(anchor.0 as i32 + 8) {
        for z in (anchor.1 as i32 - 8)..=(anchor.1 as i32 + 8) {
            let d = (f64::from(x) + 0.5 - anchor.0).hypot(f64::from(z) + 0.5 - anchor.1);
            if d > crown_r(50) && g.get(x, 49, z).is_some() {
                ring.push((x, z));
            }
        }
    }
    for (x, z) in ring {
        g.set(x, 50, z, Part::Slab(LEDGE, false));
    }
    for y in 50..=63 {
        let r = crown_r(y);
        let collar = r - (crown_r_base(y)) > 0.1;
        let rr = crown_r_base(y);
        disc(g, anchor.0, anchor.1, r, y, &|d| {
            if collar && d > rr + 0.1 {
                b(LIGHT_BLUE_TERRACOTTA)
            } else {
                b(WHITE)
            }
        });
    }
    // trident: shaft, cross bar, three prongs (local u forward, v across the front)
    obox(g, anchor, (-1.0, 1.0), (-1.0, 1.0), (64, 65), b(GOLD_BLOCK));
    obox(g, anchor, (-1.0, 1.0), (-3.5, 3.5), (66, 66), b(GOLD_BLOCK));
    obox(g, anchor, (-1.0, 1.0), (-1.0, 1.0), (67, 68), b(GOLD_BLOCK));
    obox(
        g,
        anchor,
        (-0.5, 0.5),
        (-3.5, -2.5),
        (67, 67),
        b(GOLD_BLOCK),
    );
    obox(g, anchor, (-0.5, 0.5), (2.5, 3.5), (67, 67), b(GOLD_BLOCK));

    // satellite crowns: small ogive on the 3-wide shaft, gold spike
    for (cx, cz) in CORNER_CELLS {
        let (wx, wz) = world(anchor, f64::from(cx) + 0.5, f64::from(cz) + 0.5);
        for y in 28..=33 {
            let t = f64::from(y - 28) / 6.0;
            let r = 0.5 + 1.0 * (1.0 - t.powf(1.8)).powf(0.9);
            disc(g, wx, wz, r, y, &|_| b(WHITE));
        }
        let (sx, sz) = (wx.floor() as i32, wz.floor() as i32);
        for y in 34..=35 {
            g.set(sx, y, sz, b(GOLD_BLOCK));
        }
    }
}

fn crown_r_base(y: i32) -> f64 {
    let t = f64::from(y - 50) / 13.0;
    0.8 + 3.2 * (1.0 - t.powf(1.9)).powf(0.9)
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    terraces(&mut g);
    mondops(&mut g);
    corner_prangs(&mut g);
    main_prang(&mut g);
    let (mut world_grid, anchor) = turn(&g, TURN_DEG, (f64::from(C), f64::from(C)));
    debug_assert_eq!(
        (anchor.0.round() as i32, anchor.1.round() as i32),
        ANCH,
        "pivot moved: update ANCH"
    );
    crowns(&mut world_grid, anchor);
    finish(&world_grid)
}
