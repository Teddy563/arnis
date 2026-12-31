//! Patriarchal Cathedral, Bucharest (Catedrala Patriarhala, Q1514860) at one block per metre, x east, y up, z south.
//!
//! Triconch Wallachian church of 1655-58 (Constantin Serban), Brancovenesc facades, restored several times. The plan is
//! the OSM outline (way 232296927, 67 nodes, metres east/south of the area centroid): an open pillared porch on the
//! west (8 columns across, 4 on each side, on a 1.7 m plinth, mosaic frieze above), a wide pronaos/nave block carrying
//! three drums (main tower 17 m at the drum top, two flanking towers 14 m, OSM building:parts), then the south and
//! north conchs and the altar apse to the east. Three low domes sit on the porch roof. Walls are cream plaster with
//! white stone trim, roofs and domes grey-silver tin, crosses gold.
//!
//! Sources: OSM (ODbL) outline and building:parts; ro/en Wikipedia; Commons photos of the porch and the three-drum group
//! for massing and colour. Heights: eave 11 m (nave block) / 9 m (conchs) / 8 m (altar), porch 9 m, main cross top
//! about 26 m (est.). The bell tower (way 381822404) is not part of the model.
//!
//! Everything is placed straight into the world grid: each cell is tested in the real east/south frame (outline, round
//! towers) and in the church frame turned 6.5 degrees (walls, bays), so no resampling and the domes stay round.

use super::kit::*;

pub const LAT: f64 = 44.4245608;
pub const LON: f64 = 26.0979322;
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 232296927),
    ("way", 1175993299),
    ("way", 1175993301),
    ("way", 1175993304),
    ("way", 1175993305),
    ("way", 1175993306),
    ("way", 1175993307),
    ("way", 1175993308),
    ("way", 1175993309),
    ("way", 1175993310),
    ("way", 1175993311),
    ("way", 1177202541),
    ("way", 1177202568),
    ("way", 1177208929),
    ("way", 1177208930),
];
/// Model XZ of the outline centroid (cell corner), see `OX`/`OZ`.
pub const ANCHOR_X: f64 = (OX - 1) as f64;
pub const ANCHOR_Z: f64 = OZ as f64;
pub const GROUND_Y: i32 = 0;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
pub const SUPPRESS_HALF_X: f64 = 24.0;
pub const SUPPRESS_HALF_Z: f64 = 14.0;
pub const REACH_M: i32 = 26;
pub const HEIGHT: i32 = 28;

const OX: i32 = 22;
const OZ: i32 = 14;
/// The long axis points 6.5 degrees north of east.
const TURN_DEG: f64 = -6.5;

const WALL: Block = SMOOTH_SANDSTONE;
const TRIM: Block = QUARTZ_BLOCK;
const ROOF: Block = SMOOTH_STONE;
const ROOF_SLAB: Block = SMOOTH_STONE_SLAB;
const DOME: Block = POLISHED_ANDESITE;
const DARK: Block = TINTED_GLASS;
const GOLD: Block = GOLD_BLOCK;
const ICON: Block = YELLOW_TERRACOTTA;

/// Outline (way 232296927), metres east/south of the anchor.
const OUTLINE: &[(f64, f64)] = &[
    (-16.9, 9.6),
    (-15.9, 9.5),
    (-13.5, 9.2),
    (-12.5, 9.1),
    (-11.4, 9.0),
    (-10.4, 8.9),
    (-6.3, 8.5),
    (0.4, 7.8),
    (0.1, 4.9),
    (2.3, 4.6),
    (2.5, 5.4),
    (3.2, 6.8),
    (4.4, 8.0),
    (5.9, 8.7),
    (7.6, 8.9),
    (9.2, 8.4),
    (10.4, 7.7),
    (11.3, 6.6),
    (11.9, 5.2),
    (12.1, 3.4),
    (16.9, 2.8),
    (18.4, 2.5),
    (19.7, 1.7),
    (20.7, 0.5),
    (21.3, -0.9),
    (21.4, -2.4),
    (20.9, -3.8),
    (20.1, -5.1),
    (18.9, -5.9),
    (17.4, -6.5),
    (15.9, -6.5),
    (14.5, -6.3),
    (11.0, -5.9),
    (10.9, -6.3),
    (10.5, -7.7),
    (9.6, -8.9),
    (8.4, -9.8),
    (7.1, -10.3),
    (5.4, -10.3),
    (3.8, -9.8),
    (2.5, -8.8),
    (1.6, -7.4),
    (1.2, -5.8),
    (1.1, -4.8),
    (-1.0, -4.5),
    (-1.1, -5.5),
    (-1.4, -7.7),
    (-8.1, -6.9),
    (-12.1, -6.4),
    (-13.1, -6.3),
    (-14.4, -6.1),
    (-15.5, -6.0),
    (-17.6, -5.8),
    (-18.0, -5.7),
    (-18.6, -5.7),
    (-18.3, -2.5),
    (-18.2, -1.9),
    (-18.1, -0.9),
    (-17.9, 0.4),
    (-17.8, 1.4),
    (-17.6, 2.7),
    (-17.5, 3.7),
    (-17.4, 4.8),
    (-17.3, 5.8),
    (-17.2, 6.4),
    (-17.0, 8.6),
];

#[allow(clippy::needless_range_loop)]
fn inside(e: f64, s: f64) -> bool {
    let mut c = false;
    let mut j = OUTLINE.len() - 1;
    for i in 0..OUTLINE.len() {
        let ((xi, zi), (xj, zj)) = (OUTLINE[i], OUTLINE[j]);
        if (zi > s) != (zj > s) && e < (xj - xi) * (s - zi) / (zj - zi) + xi {
            c = !c;
        }
        j = i;
    }
    c
}

/// Distance from (e, s) to the outline.
fn edge_dist(e: f64, s: f64) -> f64 {
    let mut best = f64::MAX;
    for i in 0..OUTLINE.len() {
        let (a, b2) = (OUTLINE[i], OUTLINE[(i + 1) % OUTLINE.len()]);
        let (dx, dz) = (b2.0 - a.0, b2.1 - a.1);
        let t = (((e - a.0) * dx + (s - a.1) * dz) / (dx * dx + dz * dz)).clamp(0.0, 1.0);
        best = best.min((e - a.0 - t * dx).hypot(s - a.1 - t * dz));
    }
    best
}

/// Church frame: u along the long axis (east end positive), v across (south positive).
fn uv(e: f64, s: f64) -> (f64, f64) {
    let (sn, c) = (-TURN_DEG).to_radians().sin_cos();
    (c * e - sn * s, sn * e + c * s)
}

/// Church frame back to metres east/south.
fn es_of(u: f64, v: f64) -> (f64, f64) {
    let (sn, c) = (-TURN_DEG).to_radians().sin_cos();
    (c * u + sn * v, -sn * u + c * v)
}

/// Cell centre in metres east/south of the anchor.
fn es(x: i32, z: i32) -> (f64, f64) {
    (f64::from(x - OX) + 0.5, f64::from(z - OZ) + 0.5)
}

/// Cell holding the point (e, s).
fn cell(e: f64, s: f64) -> (i32, i32) {
    (
        (e + f64::from(OX)).floor() as i32,
        (s + f64::from(OZ)).floor() as i32,
    )
}

const PORCH_U: f64 = -11.0;
/// Church-frame x of the nave block's east wall (the outline's walls are at about -17.85 and -0.5).
const BLOCK_E: f64 = -0.5;
const EAVE_W: i32 = 11;
const EAVE_C: i32 = 9;
const EAVE_E: i32 = 8;

fn cells() -> Vec<(i32, i32)> {
    let mut v = Vec::new();
    for x in 0..=(2 * OX) {
        for z in 0..=(2 * OZ) {
            let (e, s) = es(x, z);
            if inside(e, s) {
                v.push((x, z));
            }
        }
    }
    v
}

/// Wall top (exclusive) of a cell outside the porch; porch cells have 0.
fn wall_top(e: f64, s: f64) -> i32 {
    if !inside(e, s) {
        return 0;
    }
    let (u, _) = uv(e, s);
    if u < PORCH_U {
        0
    } else if u < BLOCK_E {
        EAVE_W
    } else if e > 12.0 {
        EAVE_E
    } else {
        EAVE_C
    }
}

/// Roof height in half blocks above the ground: flat over the nave block, a stepped half-dome mound elsewhere.
fn roof_half(e: f64, s: f64, hw: i32) -> i32 {
    let lift = if hw == EAVE_W {
        0
    } else {
        ((edge_dist(e, s) * 0.8).floor() as i32).clamp(0, 4)
    };
    2 * hw + 1 + lift
}

fn skin_cell(g: &mut Grid, x: i32, z: i32, hw: i32) {
    let (e, s) = es(x, z);
    let (u, v) = uv(e, s);
    // coordinate along the facade: u on the long walls, v on the west face, angle elsewhere
    let along = if hw == EAVE_W {
        if (7.7 - v.abs()) < 1.2 {
            u
        } else {
            v
        }
    } else {
        (s + 1.0).atan2(e - 7.0) * 6.0
    };
    let bay = (along.floor() as i32).rem_euclid(4);
    let win = bay == 2;
    for y in 0..hw {
        let p = if y <= 1 || y == hw - 1 || y == 6 {
            TRIM
        } else if win && ((3..=5).contains(&y) || (hw == EAVE_W && (7..=9).contains(&y))) {
            DARK
        } else {
            WALL
        };
        g.set(x, y, z, b(p));
    }
}

fn body(g: &mut Grid, all: &[(i32, i32)]) {
    for &(x, z) in all {
        let (e, s) = es(x, z);
        let hw = wall_top(e, s);
        if hw == 0 {
            continue;
        }
        let skin = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(dx, dz)| {
            let (e2, s2) = es(x + dx, z + dz);
            wall_top(e2, s2) < hw
        });
        if skin {
            skin_cell(g, x, z, hw);
        } else {
            for y in 0..hw {
                g.set(x, y, z, b(WALL));
            }
        }
        let h2 = roof_half(e, s, hw);
        for y in hw..h2 / 2 {
            g.set(x, y, z, b(ROOF));
        }
        if h2 % 2 == 1 {
            g.set(x, h2 / 2, z, Part::Slab(ROOF_SLAB, false));
        }
    }
}

fn porch(g: &mut Grid, all: &[(i32, i32)]) {
    let mut col = std::collections::HashSet::new();
    let mut add = |u: f64, v: f64| {
        let (e, s) = es_of(u, v);
        col.insert(cell(e, s));
    };
    for k in 0..8 {
        add(-17.2, -7.0 + 2.0 * f64::from(k));
    }
    for k in 0..4 {
        let u = -17.2 + 1.9 * f64::from(k);
        add(u, -7.0);
        add(u, 7.0);
    }
    for &(x, z) in all {
        let (e, s) = es(x, z);
        let (u, v) = uv(e, s);
        if u >= PORCH_U {
            continue;
        }
        let ring = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(dx, dz)| {
            let (e2, s2) = es(x + dx, z + dz);
            !inside(e2, s2)
        });
        for y in 0..=1 {
            g.set(x, y, z, b(TRIM));
        }
        if col.contains(&(x, z)) {
            for y in 2..=5 {
                g.set(x, y, z, b(TRIM));
            }
        }
        g.set(x, 6, z, b(if ring { TRIM } else { WALL }));
        g.set(x, 7, z, b(WALL));
        if ring {
            let along = if u < -16.5 { v } else { u };
            let panel = (along.floor() as i32).rem_euclid(3) != 0;
            for y in 8..=9 {
                g.set(x, y, z, b(if panel { ICON } else { WALL }));
            }
            g.set(x, 10, z, b(TRIM));
        } else {
            g.set(x, 8, z, Part::Slab(ROOF_SLAB, false));
        }
    }
    // dark door and two flanking niches on the nave's west wall, seen through the arcade
    for &vc in &[-4.5f64, 0.0, 4.5] {
        for dv in -1..=0 {
            let (e, s) = es_of(-10.5, vc + f64::from(dv) + 0.5);
            let (x, z) = cell(e, s);
            let top = if vc == 0.0 { 4 } else { 3 };
            for y in 2..=top {
                g.set(x, y, z, b(DARK));
            }
        }
    }
}

/// Cell-centre snapped world point for a real (e, s) position.
fn snap(e: f64, s: f64) -> (f64, f64) {
    (
        (e + f64::from(OX)).floor() + 0.5,
        (s + f64::from(OZ)).floor() + 0.5,
    )
}

/// Disc of radius `r` (cells) around world point `c` at layer `y`.
fn disc(g: &mut Grid, c: (f64, f64), r: f64, y: i32, f: &dyn Fn(f64, f64, f64) -> Part) {
    let n = r.ceil() as i32 + 1;
    for dx in -n..=n {
        for dz in -n..=n {
            let (px, pz) = (c.0.floor() as i32 + dx, c.1.floor() as i32 + dz);
            let (ex, ez) = (f64::from(px) + 0.5 - c.0, f64::from(pz) + 0.5 - c.1);
            let d = ex.hypot(ez);
            if d <= r {
                g.set(px, y, pz, f(d, ex, ez));
            }
        }
    }
}

fn cross(g: &mut Grid, c: (f64, f64), y: i32, h: i32) {
    let (x, z) = (c.0.floor() as i32, c.1.floor() as i32);
    for i in 0..h {
        g.set(x, y + i, z, b(GOLD));
    }
    for dx in [-1, 1] {
        g.set(x + dx, y + h - 2, z, b(GOLD));
    }
}

/// Drum of eight pilasters with a tall window between each pair, then a cornice, cap and cross.
#[allow(clippy::too_many_arguments)]
fn tower(
    g: &mut Grid,
    e: f64,
    s: f64,
    r: f64,
    y0: i32,
    y1: i32,
    win: (i32, i32),
    cap: &[f64],
    cross_h: i32,
) {
    let c = snap(e, s);
    for y in y0..y1 {
        disc(g, c, r, y, &|d, ex, ez| {
            let t = (ez.atan2(ex) / std::f64::consts::TAU * 8.0).rem_euclid(1.0);
            if d < r - 1.0 {
                b(WALL)
            } else if !(0.14..=0.86).contains(&t) {
                b(TRIM)
            } else if (win.0..=win.1).contains(&y) && (0.3..=0.7).contains(&t) {
                b(DARK)
            } else {
                b(WALL)
            }
        });
    }
    disc(g, c, r + 0.4, y1, &|_, _, _| b(TRIM));
    let mut y = y1 + 1;
    for &cr in cap {
        disc(g, c, cr, y, &|_, _, _| b(DOME));
        y += 1;
    }
    cross(g, c, y, cross_h);
}

fn towers(g: &mut Grid) {
    // main tower: drum top at 17 (OSM), grey cap, lantern, 4 m cross; up to about 26
    tower(
        g,
        -4.0,
        0.3,
        3.15,
        10,
        17,
        (12, 15),
        &[3.0, 2.7, 2.2, 1.5, 0.8, 0.5],
        4,
    );
    // flanking towers (OSM 14 m)
    tower(g, -8.6, 6.6, 2.05, 10, 14, (11, 12), &[1.7, 1.2, 0.5], 3);
    tower(g, -9.9, -4.7, 2.05, 10, 14, (11, 12), &[1.7, 1.2, 0.5], 3);
    // three low domes on the porch roof
    for &(e, s) in &[(-14.3, 1.6), (-14.9, -3.2), (-13.9, 6.3)] {
        let c = snap(e, s);
        disc(g, c, 1.7, 9, &|_, _, _| b(WALL));
        disc(g, c, 1.7, 10, &|_, _, _| b(TRIM));
        for (i, r) in [1.5, 0.9].iter().enumerate() {
            disc(g, c, *r, 11 + i as i32, &|_, _, _| b(DOME));
        }
        cross(g, c, 13, 3);
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    let all = cells();
    body(&mut g, &all);
    porch(&mut g, &all);
    towers(&mut g);
    finish(&g)
}
