//! Supertree Grove (Gardens by the Bay, Singapore) (Q120450702) at one block per metre.

use super::kit::*;

pub const LAT: f64 = 1.2819464;
pub const LON: f64 = 103.8639361;
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 572839876),
    ("way", 572839877),
    ("way", 572839878),
    ("way", 572839879),
    ("way", 572839880),
    ("way", 572839881),
    ("way", 681693634),
    ("way", 681693635),
    ("way", 681693636),
    ("way", 681693637),
    ("way", 172288952),
    ("way", 681695792),
    ("way", 681695793),
    ("way", 681695794),
    ("way", 172288948),
    ("way", 572839866),
    ("way", 572839867),
    ("way", 572839868),
    ("way", 572839869),
    ("way", 572839870),
    ("way", 681695804),
    ("way", 681695806),
    ("way", 681695808),
    ("way", 681695810),
    ("way", 172288958),
    ("way", 572839871),
    ("way", 572839872),
    ("way", 572839873),
    ("way", 572839874),
    ("way", 572839875),
    ("way", 172288950),
    ("way", 681695799),
    ("way", 681695800),
    ("way", 681695801),
    ("way", 681695802),
    ("way", 172288953),
    ("way", 681695795),
    ("way", 681695796),
    ("way", 681695797),
    ("way", 681695798),
    ("way", 172288955),
    ("way", 681695783),
    ("way", 681695784),
    ("way", 681695785),
    ("way", 681695786),
    ("way", 172288975),
    ("way", 681695787),
    ("way", 681695788),
    ("way", 681695789),
    ("way", 681695790),
    ("way", 172288959),
    ("way", 681695775),
    ("way", 681695776),
    ("way", 681695777),
    ("way", 681695778),
    ("way", 172288947),
    ("way", 687915906),
];
pub const ANCHOR_X: f64 = 79.5;
pub const ANCHOR_Z: f64 = 90.5;
pub const GROUND_Y: i32 = 0;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 2;
pub const SUPPRESS_HALF_X: f64 = 70.0;
pub const SUPPRESS_HALF_Z: f64 = 80.0;
pub const REACH_M: i32 = 8;
pub const HEIGHT: i32 = 50;

const OX: i32 = 80;
const OZ: i32 = 90;
const TAU: f64 = std::f64::consts::TAU;

fn hash2(a: i32, b: i32) -> u32 {
    let mut h = (a as u32).wrapping_mul(73856093) ^ (b as u32).wrapping_mul(19349663);
    h ^= h >> 13;
    h = h.wrapping_mul(1274126177);
    h ^ (h >> 16)
}

/// Visits every block column within radius `r` of (cx, cz): (x, z, distance, angle 0..1).
fn each(cx: f64, cz: f64, r: f64, mut f: impl FnMut(i32, i32, f64, f64)) {
    let n = r.ceil() as i32 + 1;
    for x in (cx.floor() as i32 - n)..=(cx.floor() as i32 + n) {
        for z in (cz.floor() as i32 - n)..=(cz.floor() as i32 + n) {
            let (dx, dz) = (x as f64 + 0.5 - cx, z as f64 + 0.5 - cz);
            let d = dx.hypot(dz);
            if d <= r {
                f(x, z, d, (dz.atan2(dx) / TAU).rem_euclid(1.0));
            }
        }
    }
}

/// One Supertree: pad, planted trunk with steel ribs, steel core, radial-rib canopy with a planted rim.
/// `pts` are (y_end_exclusive, canopy diameter) steps; the canopy starts at `th` and tops out at the last y.
#[allow(clippy::too_many_arguments)]
fn tree(
    g: &mut Grid,
    de: f64,
    ds: f64,
    trunk_dia: f64,
    th: i32,
    pts: &[(i32, f64)],
    pad_dia: f64,
    deck: bool,
) {
    let (cx, cz) = (OX as f64 + 0.5 + de, OZ as f64 + 0.5 + ds);
    let top = pts.last().unwrap().0 - 1;
    let rtop = pts.last().unwrap().1 / 2.0;
    let tr = (trunk_dia / 2.0).min(0.5 * rtop).max(2.0);
    each(cx, cz, pad_dia / 2.0, |x, z, _, _| {
        g.set(x, 0, z, b(GRASS_BLOCK))
    });
    // trunk: slight flare toward the canopy, 12 facets, 4 steel ribs, planted panels 5 m high
    for y in 0..th {
        let r = tr * (0.8 + 0.2 * y as f64 / th as f64);
        each(cx, cz, r, |x, z, d, a| {
            let sec = (a * 12.0) as i32;
            let row = y / 5;
            let blk = if d > r - 1.2 && sec % 3 == 0 && ((a * 12.0).fract() < 0.25) {
                DEEPSLATE_TILES
            } else {
                match hash2(sec, row) % 9 {
                    0 | 1 => FLOWERING_AZALEA_LEAVES,
                    2 => ORANGE_TERRACOTTA,
                    3..=5 => JUNGLE_LEAVES,
                    _ => MOSS_BLOCK,
                }
            };
            g.set(x, y, z, b(blk));
        });
    }
    // canopy profile R(y): monotone widening from the trunk top
    let mut prof = vec![];
    let mut cur = tr;
    let mut prev = th;
    for &(ye, dia) in pts {
        let rr = (dia / 2.0).max(cur);
        for y in prev..ye {
            let t = (y - prev + 1) as f64 / (ye - prev) as f64;
            prof.push(cur + (rr - cur) * t);
        }
        cur = rr;
        prev = ye;
    }
    let ncore = (0.45 * tr).max(1.5);
    let spokes = if rtop < 9.0 {
        12
    } else if rtop < 14.0 {
        16
    } else {
        24
    };
    let rim_y = top - if rtop > 12.0 { 4 } else { 3 };
    for y in th..=top {
        let i = (y - th) as usize;
        let ro = prof[i];
        let ri = if i == 0 || y == top {
            ncore
        } else {
            prof[i - 1]
        };
        each(cx, cz, ncore, |x, z, _, _| {
            g.set(x, y, z, b(DEEPSLATE_TILES))
        });
        for k in 0..spokes {
            let a = (k as f64 + 0.5) / spokes as f64 * TAU;
            let mut r = (ri - 0.6).max(0.0);
            while r <= ro - 0.2 {
                let (x, z) = (
                    (cx + r * a.cos()).floor() as i32,
                    (cz + r * a.sin()).floor() as i32,
                );
                g.set(x, y, z, b(POLISHED_BLACKSTONE));
                r += 0.15;
            }
        }
        if y >= rim_y {
            each(cx, cz, ro, |x, z, d, a| {
                if d > ro - 1.5 {
                    let sec = (a * 16.0) as i32;
                    let blk = match hash2(sec, y / 3) % 7 {
                        0 => FLOWERING_AZALEA_LEAVES,
                        1 | 2 => MOSS_BLOCK,
                        _ => JUNGLE_LEAVES,
                    };
                    g.set(x, y, z, b(blk));
                }
            });
        }
        if y == top {
            each(cx, cz, ro * 0.6, |x, z, d, _| {
                if d > ro * 0.6 - 1.0 {
                    g.set(x, y, z, b(POLISHED_BLACKSTONE));
                }
            });
        }
    }
    if deck {
        // observatory roof deck inside the rim, tied to the core by the spokes of its ring
        let y = top - 3;
        each(cx, cz, prof[(y - th) as usize] - 1.5, |x, z, d, _| {
            if d > ncore + 2.0 {
                g.set(x, y, z, b(DEEPSLATE_TILES));
            }
        });
    }
}

fn skyway(g: &mut Grid, trunks: &[(f64, f64, f64)]) {
    let pts: [(f64, f64); 10] = [
        (-23.0, 40.4),
        (-28.0, 34.0),
        (-35.0, 20.0),
        (-37.0, 3.0),
        (-33.0, -15.0),
        (-25.0, -29.0),
        (-12.0, -42.0),
        (5.0, -47.0),
        (18.0, -44.0),
        (25.5, -41.9),
    ];
    let inside = |x: f64, z: f64| {
        trunks
            .iter()
            .any(|&(tx, tz, r)| (x - tx).hypot(z - tz) < r - 0.5)
    };
    for i in 0..pts.len() - 1 {
        let (x0, z0) = pts[i];
        let (x1, z1) = pts[i + 1];
        let (dx, dz) = (x1 - x0, z1 - z0);
        let len = dx.hypot(dz);
        let steps = (len * 3.0).ceil() as i32;
        let (px, pz) = (-dz / len, dx / len);
        for s in 0..=steps {
            let t = s as f64 / steps as f64;
            for w in [-1.0, -0.5, 0.0, 0.5, 1.0] {
                let (fx, fz) = (x0 + dx * t + px * w, z0 + dz * t + pz * w);
                if inside(fx, fz) {
                    continue;
                }
                let (x, z) = (
                    OX + (fx + 0.5).floor() as i32,
                    OZ + (fz + 0.5).floor() as i32,
                );
                g.set(x, 21, z, b(DEEPSLATE_TILES));
            }
            for w in [-1.5, 1.5] {
                let (fx, fz) = (x0 + dx * t + px * w, z0 + dz * t + pz * w);
                if inside(fx, fz) {
                    continue;
                }
                g.set(
                    OX + (fx + 0.5).floor() as i32,
                    22,
                    OZ + (fz + 0.5).floor() as i32,
                    b(IRON_BARS),
                );
            }
        }
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    // (de, ds, trunk dia, trunk height, canopy steps, pad dia, observatory deck)
    #[allow(clippy::type_complexity)]
    let t: [(f64, f64, f64, i32, &[(i32, f64)], f64, bool); 11] = [
        (
            0.0,
            0.0,
            14.0,
            35,
            &[(38, 18.0), (43, 23.0), (47, 25.5), (50, 27.8)],
            18.0,
            true,
        ),
        (
            21.3,
            32.3,
            6.3,
            30,
            &[(33, 4.9), (36, 6.9), (41, 8.2)],
            9.8,
            false,
        ),
        (
            43.0,
            -5.8,
            7.0,
            30,
            &[(33, 9.0), (36, 10.5), (41, 11.9)],
            14.4,
            false,
        ),
        (
            -23.0,
            40.4,
            9.4,
            30,
            &[(33, 12.1), (36, 14.7), (40, 15.8)],
            16.7,
            false,
        ),
        (
            -52.2,
            -5.7,
            8.7,
            30,
            &[(33, 7.2), (36, 8.3), (41, 9.4)],
            10.8,
            false,
        ),
        (
            25.5,
            -41.9,
            9.5,
            30,
            &[(33, 12.3), (36, 14.7), (41, 16.0), (45, 16.9)],
            16.9,
            false,
        ),
        (
            -38.3,
            -39.0,
            7.7,
            30,
            &[(33, 9.9), (36, 12.0), (41, 12.9)],
            14.8,
            false,
        ),
        (
            -10.7,
            -54.0,
            5.6,
            30,
            &[(33, 7.2), (36, 8.8), (41, 9.5)],
            10.8,
            false,
        ),
        (
            53.1,
            21.8,
            5.3,
            30,
            &[(33, 6.8), (36, 8.2), (41, 8.9)],
            10.4,
            false,
        ),
        (
            60.1,
            -27.1,
            7.0,
            30,
            &[(33, 8.0), (36, 9.8), (41, 10.5)],
            12.2,
            false,
        ),
        (-30.5, 71.0, 4.3, 30, &[(33, 5.5), (36, 6.0)], 9.0, false),
    ];
    for &(de, ds, td, th, pts, pad, deck) in &t {
        tree(&mut g, de, ds, td, th, pts, pad, deck);
    }
    let trunks = [(-23.0, 40.4, 4.0), (25.5, -41.9, 4.0)];
    skyway(&mut g, &trunks);
    finish(&g)
}
