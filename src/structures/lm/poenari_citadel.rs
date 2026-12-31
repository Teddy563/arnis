//! Poenari Citadel (Cetatea Poenari, Romania, Q1013551) as the ruin it is, one block per metre.
//!
//! Real: a 15th century fortress on a rock ridge above the Arges gorge. Plan elongated (OSM way 256169771,
//! 63 x 23 m, axis 18.4 degrees north of east), walls 2-3 m thick of stone and brick, five towers (four
//! round, one prismatic), courtyard in the middle. Earthquakes and the 1913 landslide broke it: wall
//! heights now 2-8 m, the west round tower about 12 m, the prismatic tower about 11 m (heights est.).
//!
//! The model is only the walls and towers on the OSM outline: every column carries a footing layer, so
//! the terrain placement (`on_terrain`) carries each standing part down to the ground under it. The
//! courtyard, the tourist stairs and the paths stay open. No roofs, no rock base.
//!
//! Frame: the walls are built square (long axis +x) and turned by -18.4 degrees; the round towers are
//! drawn straight into the turned grid at their mapped positions.

use super::kit::*;

pub const LAT: f64 = 45.3539028;
pub const LON: f64 = 24.6352379;
pub const OSM_IDS: &[(&str, u64)] = &[("way", 1482941419), ("way", 1482941420)];

const OX: i32 = 60;
const OZ: i32 = 40;
const SHIFT: i32 = 8;
/// Anchor after the turn and the shift (checked in `build`).
pub const ANCHOR_X: f64 = 55.0;
pub const ANCHOR_Z: f64 = 33.0;
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
pub const SUPPRESS_HALF_X: f64 = 36.0;
pub const SUPPRESS_HALF_Z: f64 = 26.0;
pub const REACH_M: i32 = 40;
pub const HEIGHT: i32 = 17;

const DEG: f64 = -18.4;

const STONE_MAIN: Block = STONE_BRICKS;
const PATCH: Block = ANDESITE;
const BANDS: Block = BRICK;
const FOOT: Block = COBBLESTONE;

/// OSM outline, metres east/south of the anchor.
const POLY: [(f64, f64); 38] = [
    (-27.0, 19.0),
    (-28.0, 14.0),
    (-31.0, 13.0),
    (-32.0, 12.0),
    (-33.0, 10.0),
    (-33.0, 7.0),
    (-30.0, 6.0),
    (-28.0, 6.0),
    (-26.0, 6.0),
    (-27.0, 4.0),
    (-20.0, 1.0),
    (-20.0, 3.0),
    (-1.0, -5.0),
    (8.0, -12.0),
    (7.0, -13.0),
    (8.0, -15.0),
    (9.0, -16.0),
    (14.0, -19.0),
    (18.0, -19.0),
    (21.0, -16.0),
    (23.0, -13.0),
    (24.0, -14.0),
    (27.0, -7.0),
    (28.0, -6.0),
    (29.0, -3.0),
    (29.0, -1.0),
    (27.0, 1.0),
    (25.0, 2.0),
    (23.0, 1.0),
    (21.0, 0.0),
    (20.0, -2.0),
    (6.0, 3.0),
    (6.0, 6.0),
    (5.0, 7.0),
    (3.0, 8.0),
    (1.0, 8.0),
    (-1.0, 7.0),
    (-25.0, 18.0),
];

/// Breaks in the wall (world metres, radius): the gate in the south-east, two collapses.
const GAPS: [(f64, f64, f64); 3] = [(16.0, 1.0, 1.9), (-9.0, 10.7, 2.2), (-10.0, -1.2, 2.2)];

fn to_world(u: f64, v: f64) -> (f64, f64) {
    let (s, c) = DEG.to_radians().sin_cos();
    (c * u - s * v, s * u + c * v)
}

fn inside(x: f64, z: f64) -> bool {
    let mut inside = false;
    for i in 0..POLY.len() {
        let ((x1, z1), (x2, z2)) = (POLY[i], POLY[(i + 1) % POLY.len()]);
        if (z1 > z) != (z2 > z) && x < x1 + (z - z1) / (z2 - z1) * (x2 - x1) {
            inside = !inside;
        }
    }
    inside
}

/// Distance to the outline and the arc length (m) of the nearest point along it.
fn edge_pos(x: f64, z: f64) -> (f64, f64) {
    let (mut d, mut arc, mut run) = (f64::MAX, 0.0, 0.0);
    for i in 0..POLY.len() {
        let ((x1, z1), (x2, z2)) = (POLY[i], POLY[(i + 1) % POLY.len()]);
        let (dx, dz) = (x2 - x1, z2 - z1);
        let len = dx.hypot(dz);
        let t = (((x - x1) * dx + (z - z1) * dz) / (len * len)).clamp(0.0, 1.0);
        let dd = (x - x1 - t * dx).hypot(z - z1 - t * dz);
        if dd < d {
            (d, arc) = (dd, run + t * len);
        }
        run += len;
    }
    (d, arc)
}

fn in_gap(x: f64, z: f64) -> bool {
    GAPS.iter().any(|&(gx, gz, r)| (x - gx).hypot(z - gz) < r)
}

/// Broken wall top along the wall: 6-8 m in the south-west falling to 3-5 m in the north-east, slow
/// waves and a few deeper breaks; the same for every cell across the wall thickness.
fn wall_top(x: f64, arc: f64) -> i32 {
    let t = ((x + 15.0) / 30.0).clamp(0.0, 1.0);
    let base = 6.6 - 2.8 * t * t * (3.0 - 2.0 * t);
    let wave = 0.9 * (0.33 * arc).sin() + 0.5 * (0.71 * arc + 1.0).sin();
    let dip = -2.5 * ((0.19 * arc + 0.5).sin() - 0.55).max(0.0) / 0.45;
    (base + wave + dip).round().clamp(2.0, 8.0) as i32
}

fn stone(u: i32, y: i32, v: i32) -> Block {
    // large regular patches of darker rubble, 6 x 6 cells and 2 courses
    if (u.div_euclid(6) + 2 * v.div_euclid(6)).rem_euclid(5) == 0 && y.div_euclid(2) % 2 == 1 {
        PATCH
    } else {
        STONE_MAIN
    }
}

fn walls(g: &mut Grid) {
    for u in -50..=50 {
        for v in -30..=30 {
            let (x, z) = to_world(f64::from(u), f64::from(v));
            if !inside(x, z) || in_gap(x, z) {
                continue;
            }
            let (d, arc) = edge_pos(x, z);
            if d > 1.25 {
                continue;
            }
            g.set(u + OX, 0, v + OZ, b(FOOT));
            for y in 1..=wall_top(x, arc) {
                g.set(u + OX, y, v + OZ, b(stone(u, y, v)));
            }
        }
    }
}

/// Rock apron: one draped layer of bare rock round and inside the outline (up to `APRON` m outside the wall).
/// Draped columns follow the terrain on their own and the placement clears every tree above them, so the
/// ruin stands in a clearing on exposed ridge-top rock instead of in the forest. The model cannot clear
/// trees on columns it does not have; the placement code (landmarks.rs) is not part of this module.
const APRON: f64 = 12.0;

fn apron(g: &mut Grid) {
    for u in -58..=58 {
        for v in -36..=36 {
            let (x, z) = to_world(f64::from(u), f64::from(v));
            let (d, _) = edge_pos(x, z);
            if (!inside(x, z) && d > APRON) || g.cells.contains_key(&(u + OX, 0, v + OZ)) {
                continue;
            }
            let patch = (u.div_euclid(5) + 3 * v.div_euclid(5)).rem_euclid(4) == 0;
            g.set(u + OX, 1, v + OZ, b(if patch { ANDESITE } else { STONE }));
        }
    }
}

/// Prismatic tower, 6 x 7 m, about 11 m, hollow, merlon-cut top, the north-west corner fallen to 8 m.
fn prismatic(g: &mut Grid) {
    let (u0, u1, v0, v1) = (3, 8, -10, -4);
    for u in u0..=u1 {
        for v in v0..=v1 {
            if !(u == u0 || u == u1 || v == v0 || v == v1) {
                g.cells.remove(&(u + OX, 0, v + OZ));
                for y in 1..=14 {
                    g.cells.remove(&(u + OX, y, v + OZ));
                }
                continue;
            }
            let top = if u <= u0 + 1 && v <= v0 + 2 { 8 } else { 11 };
            g.set(u + OX, 0, v + OZ, b(FOOT));
            for y in 1..=top {
                if y == top && (u + v).rem_euclid(2) == 1 {
                    continue;
                }
                g.set(u + OX, y, v + OZ, b(stone(u, y, v)));
            }
            for y in top + 1..=14 {
                g.cells.remove(&(u + OX, y, v + OZ));
            }
        }
    }
}

/// Round tower about the world point (cx, cz): wall `thick` m, broken top between `lo` and `hi`.
#[allow(clippy::too_many_arguments)]
fn round_tower(
    g: &mut Grid,
    org: (i32, i32),
    (cx, cz): (i32, i32),
    r: f64,
    thick: f64,
    lo: f64,
    hi: f64,
    phase: f64,
) {
    for dx in -6..=6 {
        for dz in -6..=6 {
            let d = f64::from(dx).hypot(f64::from(dz));
            let (x, z) = (org.0 + cx + dx, org.1 + cz + dz);
            if d > r {
                continue;
            }
            if d < r - thick {
                for y in 0..=hi.ceil() as i32 {
                    g.clear(x, y, z);
                }
                continue;
            }
            let a = f64::from(dz).atan2(f64::from(dx));
            let top = (lo + (hi - lo) * (0.5 + 0.5 * (a - phase).cos()) + 0.7 * (3.0 * a).sin())
                .round()
                .clamp(lo, hi) as i32;
            g.set(x, 0, z, b(FOOT));
            for y in 1..=top {
                if y == top && top as f64 >= hi - 0.5 && (x + z).rem_euclid(2) == 1 {
                    continue;
                }
                g.set(x, y, z, b(if y % 4 == 3 { BANDS } else { stone(x, y, z) }));
            }
            for y in top + 1..=hi.ceil() as i32 {
                g.clear(x, y, z);
            }
        }
    }
}

/// Drops every cell that is not face-connected to a footing layer cell (turn resampling leaves crumbs).
fn prune(g: &mut Grid) {
    let mut seen: std::collections::HashSet<(i32, i32, i32)> =
        g.cells.keys().filter(|k| k.1 == 0).copied().collect();
    let mut stack: Vec<_> = seen.iter().copied().collect();
    while let Some((x, y, z)) = stack.pop() {
        for (dx, dy, dz) in [
            (1, 0, 0),
            (-1, 0, 0),
            (0, 1, 0),
            (0, -1, 0),
            (0, 0, 1),
            (0, 0, -1),
        ] {
            let n = (x + dx, y + dy, z + dz);
            if g.cells.contains_key(&n) && seen.insert(n) {
                stack.push(n);
            }
        }
    }
    g.cells.retain(|k, _| seen.contains(k));
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    walls(&mut g);
    apron(&mut g);
    prismatic(&mut g);
    let (turned, (ax, az)) = turn(&g, DEG, (f64::from(OX) + 0.5, f64::from(OZ) + 0.5));
    assert_eq!(
        (ax + f64::from(SHIFT), az),
        (ANCHOR_X, ANCHOR_Z),
        "pivot moved: update ANCHOR_X/Z"
    );
    let mut w = Grid::default();
    for (&(x, y, z), &p) in &turned.cells {
        w.set(x + SHIFT, y, z, p);
    }
    let org = (ax as i32 + SHIFT, az as i32);
    round_tower(&mut w, org, (-29, 8), 4.2, 2.0, 12.0, 17.0, 0.6);
    round_tower(&mut w, org, (22, -14), 3.4, 1.8, 4.0, 9.0, -0.4);
    round_tower(&mut w, org, (27, -3), 3.0, 1.6, 2.0, 4.0, 1.2);
    round_tower(&mut w, org, (-4, 6), 3.0, 1.6, 2.0, 4.0, 2.0);
    prune(&mut w);
    finish(&w)
}
