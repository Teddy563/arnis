//! Cetatea Oradea (Oradea Fortress, Nagyváradi vár, Wikidata Q12723866) at one block per metre, x east, y up, z south.
//!
//! Real: Vauban-style star fortress (five bastions, pentagonal plan) built 1570s-1618 by Italian engineers (Domenico da
//! Bologna, Giovanni Maria Bernardoni) for the Habsburgs, around the older episcopal citadel; later barracks and museum.
//! Brick-faced earth ramparts with a dry, grassed moat and a pentagonal inner court framed by the two-storey Princely
//! Palace (Palatul Princiar) whose wings are plastered ochre or bare brick under steep red tile roofs
//! (ro/en Wikipedia, Wikidata; Commons photos "Cetatea Oradea.jpg", "Fortress of Oradea.jpg", drone top view
//! "File:Cetatea Oradea ... aerial" series). Wall height ~9 m here is an estimate (est.).
//!
//! Plan: built in the world frame (no turn) straight from OSM: way 190653999 (the star outline, 385 x 334 m, 63 nodes) and
//! way 190653953 (the palace ring, a closed C-shaped polygon: courtyard and the east gap stay open). The wall is the
//! outermost 3.5 m of the outline: brick, stone footing, string course, parapet, cream sandstone quoins at the convex
//! corners; four 3 m gates where mapped footways meet the wall. The palace is a hollow two-storey shell with window bays
//! and a hipped tile roof whose height follows the distance to the nearest wall (ridge along the medial axis).

use super::kit::*;

/// Outline centroid (OSM way 190653999); the metre frame below is east/south of it.
pub const LAT: f64 = 47.0516509;
pub const LON: f64 = 21.9427128;
pub const OSM_IDS: &[(&str, u64)] = &[("way", 190653999), ("way", 190653953)];

const OX: i32 = 215;
const OZ: i32 = 170;
pub const ANCHOR_X: f64 = OX as f64;
pub const ANCHOR_Z: f64 = OZ as f64;
/// Layer of the first block above the ground (layers below are footings).
pub const GROUND_Y: i32 = 2;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Only the two mapped ways above are replaced; the other mapped buildings inside the walls stay.
pub const SUPPRESS_HALF_X: f64 = 2.0;
pub const SUPPRESS_HALF_Z: f64 = 2.0;
pub const REACH_M: i32 = 235;
pub const HEIGHT: i32 = 17;

type P = (f64, f64);

/// Star outline (m east, south of the centroid), OSM way 190653999.
const OUT: &[P] = &[
    (-128.6, 2.2),
    (-129.8, -7.1),
    (-133.5, -11.2),
    (-139.2, -11.6),
    (-201.5, 73.0),
    (-111.5, 94.2),
    (-106.2, 90.1),
    (-104.5, 83.2),
    (-113.1, 75.9),
    (-106.6, 65.3),
    (-19.1, 118.6),
    (-22.8, 124.7),
    (-30.1, 125.5),
    (-36.6, 130.0),
    (-39.4, 135.3),
    (-2.1, 175.2),
    (45.5, 130.8),
    (41.4, 125.5),
    (25.6, 128.0),
    (22.8, 118.6),
    (100.7, 80.5),
    (117.6, 72.2),
    (119.6, 75.9),
    (107.8, 86.9),
    (107.4, 92.2),
    (109.1, 95.8),
    (112.2, 99.9),
    (210.3, 85.2),
    (150.5, 7.2),
    (145.4, 2.1),
    (138.4, 3.2),
    (134.2, 18.5),
    (121.7, 22.6),
    (116.8, 19.3),
    (107.7, -19.4),
    (95.2, -73.0),
    (101.7, -74.3),
    (108.2, -63.3),
    (114.8, -62.0),
    (118.4, -66.5),
    (121.3, -134.9),
    (53.7, -119.8),
    (53.7, -115.8),
    (59.0, -110.5),
    (54.1, -101.1),
    (-54.9, -118.6),
    (-57.3, -127.6),
    (-49.6, -130.8),
    (-46.4, -134.1),
    (-51.7, -140.6),
    (-102.6, -162.1),
    (-107.1, -105.2),
    (-105.4, -99.5),
    (-101.4, -98.3),
    (-97.7, -101.1),
    (-93.6, -104.8),
    (-84.7, -98.8),
    (-85.9, -94.8),
    (-101.3, -43.3),
    (-105.1, -33.2),
    (-117.2, 3.5),
    (-128.6, 2.2),
];

/// Palace ring (OSM way 190653953).
const PAL: &[P] = &[
    (3.3, 50.7),
    (47.7, 21.1),
    (63.1, 16.8),
    (72.4, 31.5),
    (14.3, 68.6),
    (17.5, 73.4),
    (1.6, 86.5),
    (-13.4, 72.6),
    (-7.7, 65.3),
    (-60.6, 25.8),
    (-44.8, -12.4),
    (-36.6, -32.3),
    (-31.3, -56.4),
    (-19.5, -53.9),
    (7.9, -53.9),
    (35.0, -53.9),
    (55.4, -57.6),
    (57.0, -45.0),
    (43.1, -41.7),
    (51.7, -9.3),
    (40.2, -6.2),
    (30.9, -38.0),
    (8.7, -37.7),
    (-16.3, -37.2),
    (-25.7, -6.1),
    (-33.8, 20.1),
];

/// Mapped footways meeting the wall: gate position on the wall (m).
const GATES: [P; 4] = [
    (-101.0, -43.0),
    (145.0, 2.0),
    (54.0, -120.0),
    (113.0, -133.0),
];

const WALL_W: f64 = 3.5;
const PAL_SHELL: f64 = 2.0;
const PAL_EAVES: i32 = 9;

fn inside(poly: &[P], px: f64, pz: f64) -> bool {
    let mut c = false;
    let n = poly.len();
    for i in 0..n {
        let (x0, z0) = poly[i];
        let (x1, z1) = poly[(i + 1) % n];
        if (z0 > pz) != (z1 > pz) && px < x0 + (pz - z0) / (z1 - z0) * (x1 - x0) {
            c = !c;
        }
    }
    c
}

/// Distance to the nearest edge, that edge's index and the position along it (m).
fn nearest(poly: &[P], px: f64, pz: f64) -> (f64, usize, f64) {
    let n = poly.len();
    let mut best = (f64::MAX, 0, 0.0);
    for i in 0..n {
        let (x0, z0) = poly[i];
        let (x1, z1) = poly[(i + 1) % n];
        let (dx, dz) = (x1 - x0, z1 - z0);
        let l2 = (dx * dx + dz * dz).max(1e-9);
        let t = (((px - x0) * dx + (pz - z0) * dz) / l2).clamp(0.0, 1.0);
        let d = (px - x0 - t * dx).hypot(pz - z0 - t * dz);
        if d < best.0 {
            best = (d, i, t * l2.sqrt());
        }
    }
    best
}

fn cell(x: i32, z: i32) -> P {
    (f64::from(x) + 0.5, f64::from(z) + 0.5)
}

fn set(g: &mut Grid, mx: i32, y: i32, mz: i32, p: Part) {
    g.set(mx + OX, y, mz + OZ, p);
}

/// Convex vertices of the star (outline winding is resolved from the signed area).
fn convex_vertices() -> Vec<P> {
    let n = OUT.len() - 1;
    let area: f64 = (0..n)
        .map(|i| OUT[i].0 * OUT[(i + 1) % n].1 - OUT[(i + 1) % n].0 * OUT[i].1)
        .sum();
    let mut v = Vec::new();
    for i in 0..n {
        let (a, p, c) = (OUT[(i + n - 1) % n], OUT[i], OUT[(i + 1) % n]);
        let cross = (p.0 - a.0) * (c.1 - p.1) - (p.1 - a.1) * (c.0 - p.0);
        let (u, w) = ((a.0 - p.0, a.1 - p.1), (c.0 - p.0, c.1 - p.1));
        let ang = ((u.0 * w.0 + u.1 * w.1) / (u.0.hypot(u.1) * w.0.hypot(w.1)))
            .acos()
            .to_degrees();
        if cross * area > 0.0 && ang < 150.0 {
            v.push(p);
        }
    }
    v
}

/// Gate frame in wall terms: (along offset, across offset) of a point from the gate centre, along the wall tangent.
fn gate_at(x: f64, z: f64) -> Option<f64> {
    for &(gx, gz) in &GATES {
        let (_, i, _) = nearest(OUT, gx, gz);
        let (a, c) = (OUT[i], OUT[(i + 1) % OUT.len()]);
        let l = (c.0 - a.0).hypot(c.1 - a.1);
        let (ux, uz) = ((c.0 - a.0) / l, (c.1 - a.1) / l);
        let (dx, dz) = (x - gx, z - gz);
        let along = (dx * ux + dz * uz).abs();
        let across = (-dx * uz + dz * ux).abs();
        if across <= WALL_W + 1.5 && along <= 2.6 {
            return Some(along);
        }
    }
    None
}

fn fortress_wall(g: &mut Grid) {
    let quoins = convex_vertices();
    for mz in -170..180 {
        for mx in -210..216 {
            let (px, pz) = cell(mx, mz);
            if !inside(OUT, px, pz) {
                continue;
            }
            let (d, _, _) = nearest(OUT, px, pz);
            if d >= WALL_W {
                continue;
            }
            let outer = d < 1.6;
            let gate = gate_at(px, pz);
            // Footing and the gate roadway at ground level.
            let floor = if gate.is_some() {
                ANDESITE
            } else {
                STONE_BRICKS
            };
            set(g, mx, GROUND_Y - 1, mz, b(floor));
            set(g, mx, GROUND_Y - 2, mz, b(STONE_BRICKS));
            let near_quoin = outer && quoins.iter().any(|q| (q.0 - px).hypot(q.1 - pz) < 2.4);
            let top = if outer { GROUND_Y + 8 } else { GROUND_Y + 6 };
            for y in GROUND_Y..=top {
                let dy = y - GROUND_Y;
                if let Some(along) = gate {
                    if dy <= 3 && along <= 1.5 {
                        continue;
                    }
                    if dy <= 4 && along > 1.5 {
                        set(g, mx, y, mz, b(CUT_SANDSTONE));
                        continue;
                    }
                    if dy == 4 {
                        set(g, mx, y, mz, b(CUT_SANDSTONE));
                        continue;
                    }
                }
                let blk = if gate.is_some() && dy == 4 || near_quoin && dy % 2 == 0 {
                    CUT_SANDSTONE
                } else if outer && dy < 2 || outer && dy == 6 {
                    STONE_BRICKS
                } else {
                    BRICK
                };
                set(g, mx, y, mz, b(blk));
            }
            let slab = if outer {
                Part::Slab(BRICK_SLAB, false)
            } else {
                Part::Slab(SMOOTH_STONE_SLAB, false)
            };
            set(g, mx, top + 1, mz, slab);
        }
    }
}

/// Plaster wings (south, ochre) or bare brick wings (north), picked by the edge's side of the court.
fn wing_block(i: usize) -> Block {
    let (a, c) = (PAL[i], PAL[(i + 1) % PAL.len()]);
    if (a.1 + c.1) / 2.0 > 10.0 {
        SMOOTH_SANDSTONE
    } else {
        BRICK
    }
}

fn palace(g: &mut Grid) {
    let n = PAL.len();
    let mut rows: Vec<(i32, i32, f64, usize, f64)> = Vec::new();
    for mz in -70..95 {
        for mx in -70..80 {
            let (px, pz) = cell(mx, mz);
            if inside(PAL, px, pz) {
                let (d, i, t) = nearest(PAL, px, pz);
                rows.push((mx, mz, d, i, t));
            }
        }
    }
    let roof_y = |d: f64| GROUND_Y + PAL_EAVES + (d * 0.62) as i32;
    let mut height: std::collections::HashMap<(i32, i32), i32> = std::collections::HashMap::new();
    for &(mx, mz, d, _, _) in &rows {
        height.insert((mx, mz), roof_y(d));
    }
    for &(mx, mz, d, i, t) in &rows {
        set(g, mx, GROUND_Y - 1, mz, b(SMOOTH_STONE));
        set(g, mx, GROUND_Y - 2, mz, b(STONE_BRICKS));
        if d < PAL_SHELL {
            let blk = wing_block(i);
            let win = (t.rem_euclid(4.6)) > 1.2 && t.rem_euclid(4.6) < 3.4 && d > 0.2;
            for y in GROUND_Y..GROUND_Y + PAL_EAVES {
                let dy = y - GROUND_Y;
                let row_win = matches!(dy, 1..=3 | 5..=7);
                if win && row_win && d > 1.0 {
                    set(g, mx, y, mz, b(TINTED_GLASS));
                } else if win && row_win {
                    // recess: leave the outer row open
                } else if dy == 0 {
                    set(g, mx, y, mz, b(STONE_BRICKS));
                } else if dy == 4 {
                    set(
                        g,
                        mx,
                        y,
                        mz,
                        b(if blk == BRICK { BRICK } else { CUT_SANDSTONE }),
                    );
                } else {
                    set(g, mx, y, mz, b(blk));
                }
            }
        }
        // Storey floor and ceiling.
        if d >= PAL_SHELL {
            set(g, mx, GROUND_Y + 4, mz, b(DARK_OAK_PLANKS));
            set(g, mx, GROUND_Y + PAL_EAVES, mz, b(DARK_OAK_PLANKS));
        } else {
            let eave = if wing_block(i) == BRICK {
                BRICK
            } else {
                CUT_SANDSTONE
            };
            set(g, mx, GROUND_Y + PAL_EAVES, mz, b(eave));
        }
        // Hipped tile roof: fill from the lowest neighbouring surface up to this one.
        let top = height[&(mx, mz)];
        let low = [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .iter()
            .map(|(dx, dz)| {
                *height
                    .get(&(mx + dx, mz + dz))
                    .unwrap_or(&(GROUND_Y + PAL_EAVES))
            })
            .min()
            .unwrap_or(top)
            .min(top);
        for y in (low.max(GROUND_Y + PAL_EAVES + 1) - 1)..=top {
            if y > GROUND_Y + PAL_EAVES {
                set(g, mx, y, mz, b(RED_TERRACOTTA));
            }
        }
    }
    let _ = n;
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    fortress_wall(&mut g);
    palace(&mut g);
    finish(&g)
}
