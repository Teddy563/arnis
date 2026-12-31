//! Barsana Monastery wooden church, Maramures (Biserica Manastirii Barsana) (Q12736183).
//! Built square in its own frame (x east, z south), turned onto the real axis.

use super::kit::*;

pub const LAT: f64 = 47.7929312;
pub const LON: f64 = 24.0928002;
pub const OSM_IDS: &[(&str, u64)] = &[("way", 349144854)];
pub const ANCHOR_X: f64 = 17.0;
pub const ANCHOR_Z: f64 = 7.0;
pub const GROUND_Y: i32 = 0;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 2;
pub const SUPPRESS_HALF_X: f64 = 14.0;
pub const SUPPRESS_HALF_Z: f64 = 9.0;
pub const REACH_M: i32 = 14;
pub const HEIGHT: i32 = 57;

use std::collections::{HashMap, HashSet};

// Frame: origin = outline centroid; x east, z south; cell (x, z) covers [x, x+1) x [z, z+1).
// The outline is shifted 0.5 m south so the nave is 13 cells wide with the axis on cell z = 1.
const OFF_X: i32 = 16;
const OFF_Z: i32 = 6;
const OUTLINE: [(f64, f64); 9] = [
    (-14.2, -4.9),
    (3.3, -4.9),
    (7.5, -3.7),
    (9.5, -1.2),
    (9.8, 2.4),
    (8.2, 5.3),
    (4.1, 7.1),
    (4.1, 7.7),
    (-14.2, 7.7),
];
const TX: i32 = -12; // tower axis cell
const TZ: i32 = 1;

const WALL: Block = SPRUCE_PLANKS;
const COURSE: Block = OAK_PLANKS;
const ROOF: Block = DARK_OAK_PLANKS;

type Mask = HashSet<(i32, i32)>;

fn inside(x: i32, z: i32) -> bool {
    let (px, pz) = (x as f64 + 0.5, z as f64 + 0.5);
    let mut c = false;
    for i in 0..OUTLINE.len() {
        let (x0, z0) = OUTLINE[i];
        let (x1, z1) = OUTLINE[(i + 1) % OUTLINE.len()];
        if (z0 > pz) != (z1 > pz) && px < x0 + (pz - z0) / (z1 - z0) * (x1 - x0) {
            c = !c;
        }
    }
    c
}

fn outline_mask() -> Mask {
    let mut m = Mask::new();
    for x in -15..=11 {
        for z in -7..=9 {
            if inside(x, z) {
                m.insert((x, z));
            }
        }
    }
    m
}

fn rect(x0: i32, x1: i32, z0: i32, z1: i32) -> Mask {
    (x0..=x1)
        .flat_map(|x| (z0..=z1).map(move |z| (x, z)))
        .collect()
}

const N4: [Dir; 4] = Dir::ALL;

/// Erosion depth of every cell: 0 on the rim, growing inward.
fn depths(m: &Mask) -> HashMap<(i32, i32), i32> {
    let mut out = HashMap::new();
    let mut cur = m.clone();
    let mut d = 0;
    while !cur.is_empty() {
        let next: Mask = cur
            .iter()
            .filter(|&&(x, z)| {
                N4.iter().all(|k| {
                    let (dx, dz) = k.step();
                    cur.contains(&(x + dx, z + dz))
                })
            })
            .copied()
            .collect();
        for &c in &cur {
            if !next.contains(&c) {
                out.insert(c, d);
            }
        }
        cur = next;
        d += 1;
    }
    out
}

/// Stepped hip roof: one stair per cell rising a block per cell inward, flat top after `cap` steps.
fn hip(g: &mut Grid, m: &Mask, y0: i32, cap: i32) {
    let dep = depths(m);
    for (&(x, z), &d) in &dep {
        let d = d.min(cap + 1);
        for y in y0..y0 + d.min(cap) {
            g.set(sx(x), y, sz(z), b(ROOF));
        }
        if d > cap {
            g.set(sx(x), y0 + cap, sz(z), b(ROOF));
            continue;
        }
        let y = y0 + d;
        let up = N4
            .iter()
            .filter_map(|&k| {
                let (dx, dz) = k.step();
                dep.get(&(x + dx, z + dz)).map(|&e| (e, k))
            })
            .max_by_key(|&(e, _)| e);
        match up {
            Some((e, k)) if e > d => g.set(sx(x), y, sz(z), stair(ROOF, k)),
            _ => g.set(sx(x), y, sz(z), Part::Slab(ROOF, false)),
        }
    }
}

fn sx(x: i32) -> i32 {
    x + OFF_X
}
fn sz(z: i32) -> i32 {
    z + OFF_Z
}

fn rim(m: &Mask) -> Vec<(i32, i32)> {
    let mut v: Vec<_> = m
        .iter()
        .filter(|&&(x, z)| {
            N4.iter().any(|k| {
                let (dx, dz) = k.step();
                !m.contains(&(x + dx, z + dz))
            })
        })
        .copied()
        .collect();
    v.sort();
    v
}

fn body(g: &mut Grid, m: &Mask) {
    for &(x, z) in m {
        g.set(sx(x), 0, sz(z), b(STONE_BRICKS));
    }
    for (x, z) in rim(m) {
        for y in 1..=6 {
            let blk = if y == 3 || y == 6 { COURSE } else { WALL };
            g.set(sx(x), y, sz(z), b(blk));
        }
    }
    // dark window bays, 2 wide x 2 high, on the straight long walls and the apse
    let bays = [-12, -7, -2, 3];
    for z in [-5, 7] {
        for x0 in bays {
            if x0 == -12 {
                continue; // tower foot
            }
            for x in x0..=x0 + 1 {
                for y in 3..=4 {
                    if m.contains(&(x, z)) {
                        g.set(sx(x), y, sz(z), b(BLACK_STAINED_GLASS));
                    }
                }
            }
        }
    }
    // lower roof tier: skirt eaves y 7 rising to y 10 under the clerestory
    hip(g, m, 7, 3);
}

fn clerestory(g: &mut Grid) {
    let m = rect(-8, 1, -2, 4);
    for (x, z) in rim(&m) {
        for y in 11..=13 {
            g.set(sx(x), y, sz(z), b(WALL));
        }
        if (x + z).rem_euclid(3) == 0 && x != -8 && x != 1 {
            for y in 12..=13 {
                g.set(sx(x), y, sz(z), b(BLACK_STAINED_GLASS));
            }
        }
    }
    // upper tier: steep shingle roof, eaves one cell past the clerestory walls, 45 degrees, ridge along x
    hip(g, &rect(-9, 2, -3, 5), 14, 6);
}

fn cupola(g: &mut Grid) {
    // 3 x 3 plus-shaped lantern on the clerestory ridge, tiny spire and cross
    let (cx, cz) = (-3, 1);
    for y in 19..=21 {
        for (dx, dz) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] {
            let blk = if y == 20 && (dx, dz) != (0, 0) {
                BLACK_STAINED_GLASS
            } else {
                WALL
            };
            g.set(sx(cx + dx), y, sz(cz + dz), b(blk));
        }
    }
    for (dx, dz) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] {
        g.set(sx(cx + dx), 22, sz(cz + dz), b(ROOF));
    }
    g.set(sx(cx), 23, sz(cz), b(ROOF));
    for y in 24..=26 {
        g.set(sx(cx), y, sz(cz), b(GOLD_BLOCK));
    }
    g.set(sx(cx), 25, sz(cz - 1), b(GOLD_BLOCK));
    g.set(sx(cx), 25, sz(cz + 1), b(GOLD_BLOCK));
}

fn tower(g: &mut Grid) {
    // square stage 5 x 5, y 1..17, hollow
    let base = rect(TX - 2, TX + 2, TZ - 2, TZ + 2);
    for &(x, z) in &base {
        for y in 1..=17 {
            g.clear(sx(x), y, sz(z));
        }
    }
    for (x, z) in rim(&base) {
        for y in 1..=17 {
            g.set(sx(x), y, sz(z), b(WALL));
        }
    }
    // west door (3 wide, 3 high, dark) and two small windows high up on the long faces
    for z in TZ - 1..=TZ + 1 {
        for y in 1..=3 {
            g.set(sx(TX - 2), y, sz(z), b(BLACK_STAINED_GLASS));
        }
    }
    for y in [9, 13] {
        g.set(sx(TX), y, sz(TZ - 2), b(BLACK_STAINED_GLASS));
        g.set(sx(TX), y, sz(TZ + 2), b(BLACK_STAINED_GLASS));
        g.set(sx(TX - 2), y, sz(TZ), b(BLACK_STAINED_GLASS));
    }
    // gallery 7 x 7 at y 18 with a rail, four corner turrets
    for x in TX - 3..=TX + 3 {
        for z in TZ - 3..=TZ + 3 {
            g.set(sx(x), 18, sz(z), b(WALL));
            let edge = x == TX - 3 || x == TX + 3 || z == TZ - 3 || z == TZ + 3;
            let corner = (x == TX - 3 || x == TX + 3) && (z == TZ - 3 || z == TZ + 3);
            if edge && !corner {
                g.set(sx(x), 19, sz(z), Part::Joined(IRON_BARS));
            }
            if corner {
                for y in 19..=22 {
                    g.set(sx(x), y, sz(z), b(WALL));
                }
                g.set(sx(x), 23, sz(z), b(WALL));
                g.set(sx(x), 24, sz(z), Part::Slab(SPRUCE_SLAB, false));
            }
        }
    }
    // octagonal belfry 5 across flats, y 19..30, louvred openings on the four faces
    let oct: Mask = rect(TX - 2, TX + 2, TZ - 2, TZ + 2)
        .into_iter()
        .filter(|&(x, z)| (x - TX).abs() + (z - TZ).abs() <= 3)
        .collect();
    let rim8 = rim(&oct);
    for y in 19..=30 {
        for &(x, z) in &rim8 {
            let (dx, dz) = (x - TX, z - TZ);
            let face = (dx.abs() == 2 && dz.abs() <= 1) || (dz.abs() == 2 && dx.abs() <= 1);
            let blk = if face && dx.abs().min(dz.abs()) == 0 && (23..=27).contains(&y) {
                BLACK_STAINED_GLASS
            } else {
                WALL
            };
            g.set(sx(x), y, sz(z), b(blk));
        }
    }
    for &(x, z) in &oct {
        g.set(sx(x), 31, sz(z), b(WALL));
    }
    // spire: profile of revolution, radius 2.5 -> 0.4 over y 32..52
    for y in 32..=52 {
        let t = (y - 32) as f64 / 21.0;
        let r = 2.6 * (1.0 - t) + 0.4 * t;
        for x in TX - 3..=TX + 3 {
            for z in TZ - 3..=TZ + 3 {
                let d = f64::from(x - TX).hypot(f64::from(z - TZ));
                if d <= r {
                    g.set(sx(x), y, sz(z), b(WALL));
                }
            }
        }
    }
    // cross, 5 m, arms across the west face
    for y in 53..=56 {
        g.set(sx(TX), y, sz(TZ), b(GOLD_BLOCK));
    }
    for z in [TZ - 1, TZ + 1] {
        g.set(sx(TX), 55, sz(z), b(GOLD_BLOCK));
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    let m = outline_mask();
    body(&mut g, &m);
    clerestory(&mut g);
    cupola(&mut g);
    tower(&mut g);
    let (t, _a) = turn(&g, -1.8, (OFF_X as f64, OFF_Z as f64));
    finish(&t)
}
