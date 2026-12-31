//! Tropaeum Traiani (Adamclisi, Q932599), the 1977 reconstruction of the Roman victory monument of
//! AD 109, at one block per metre. Round, so no turn: everything is drawn straight on the world grid.
//!
//! From the ground: three circular steps (outer diameter 35.5 m, the OSM circle of way 228772727), a
//! cylindrical drum of 28 m (est.; ICR gives 27 m) with a frieze of 54 metopes (modelled as 27
//! two-cell niches) under a cornice, a crown of 28 merlons (each shows a prisoner relief on its
//! face), a truncated cone roof in concentric rows of stone scales, a hexagonal superstructure and
//! the bifacial trophy (10.75 m, armour with four round shields, faces east and west, est.).
//! Overall height about 40 m (RRI). Heights above the ground are estimates from photographs.

use super::kit::*;
use std::f64::consts::TAU;

pub const LAT: f64 = 44.1023244;
pub const LON: f64 = 27.9553818;
/// The OSM way is hidden by the wikidata match; only the water tap node nearby, irrelevant.
pub const OSM_IDS: &[(&str, u64)] = &[];
pub const ANCHOR_X: f64 = C as f64 + 0.5;
/// fpcheck puts the best overlap (0.986, shift 0 0) at the cell edge in z, half a block off the centre.
pub const ANCHOR_Z: f64 = C as f64;
pub const GROUND_Y: i32 = 3;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
pub const SUPPRESS_HALF_X: f64 = 20.0;
pub const SUPPRESS_HALF_Z: f64 = 20.0;
pub const REACH_M: i32 = 19;
/// Trophy top layer 42 (a slab), so 43 - 3.
pub const HEIGHT: i32 = 40;

/// Centre cell of the monument.
const C: i32 = 20;

/// Layer of the first step (ground level); `h` metres above the ground is layer `G + h`.
const G: i32 = GROUND_Y;

/// Cells of the disc `lo < d <= hi` around the centre, d the distance of the cell from the centre cell.
fn cells(lo: f64, hi: f64) -> impl Iterator<Item = (i32, i32, f64)> {
    (0..=2 * C).flat_map(move |x| {
        (0..=2 * C).filter_map(move |z| {
            let (dx, dz) = (f64::from(x - C), f64::from(z - C));
            let d = (dx * dx + dz * dz).sqrt();
            (d > lo && d <= hi).then_some((x, z, d))
        })
    })
}

fn disc(g: &mut Grid, y: i32, r: f64, part: Part) {
    for (x, z, _) in cells(-1.0, r) {
        g.set(x, y, z, part);
    }
}

/// Fraction (0..1) of the angular period `n` per turn at which cell (x, z) lies, `shift` in periods.
fn phase(x: i32, z: i32, n: f64, shift: f64) -> f64 {
    let a = f64::from(z - C).atan2(f64::from(x - C));
    (a / TAU * n + shift).rem_euclid(1.0)
}

fn drum(g: &mut Grid) {
    let wall = b(SMOOTH_SANDSTONE);
    let trim = b(CUT_SANDSTONE);
    // footing (three layers under the steps) and the three circular steps
    for y in 0..G {
        disc(g, y, 17.6, wall);
    }
    for (i, r) in [17.6, 16.4, 15.2].into_iter().enumerate() {
        disc(g, G + i as i32, r, wall);
    }
    // plain drum wall, 28 m across, h 3..8 (layers 6..10)
    for y in G + 3..G + 8 {
        disc(g, y, 14.0, wall);
    }
    // frieze of the metopes, h 8..10, flush: 27 two-cell pilasters of smooth stone between cut-stone panels
    for y in G + 8..G + 10 {
        for (x, z, _) in cells(-1.0, 14.0) {
            g.set(
                x,
                y,
                z,
                if phase(x, z, 27.0, 0.0) < 0.6 {
                    wall
                } else {
                    trim
                },
            );
        }
    }
    // cornice, h 10..11: one continuous ring
    disc(g, G + 10, 15.0, trim);
    // crown of 28 merlons, h 11..13, clean two-cell blocks on one ring
    for y in G + 11..G + 13 {
        for (x, z, _) in cells(12.6, 14.4) {
            if phase(x, z, 28.0, 0.0) < 0.66 {
                g.set(x, y, z, wall);
            }
        }
    }
}

/// Cone roof, h 11..26 (layers 14..28), radius 12.2 at the foot to 5.5 at the top: smooth pale rings
/// two layers high, each stepping in by about one cell, the upper layer of every ring cut stone (the
/// 1977 stone scales). Full blocks only, no protruding single cells.
fn cone(g: &mut Grid) {
    for i in 0..15 {
        let row = f64::from(i / 2);
        let r = 12.2 - row * 0.95;
        let blk = if i % 2 == 1 {
            CUT_SANDSTONE
        } else {
            SMOOTH_SANDSTONE
        };
        disc(g, G + 11 + i, r, b(blk));
    }
}

/// Regular hexagon (pointed along x) of circumradius `r` around the centre.
fn hex(g: &mut Grid, y: i32, r: f64, part: Part) {
    let k = 3.0_f64.sqrt();
    for x in 0..=2 * C {
        for z in 0..=2 * C {
            let (ax, az) = (f64::from(x - C).abs(), f64::from(z - C).abs());
            if az <= r * k / 2.0 && k * ax + az <= r * k {
                g.set(x, y, z, part);
            }
        }
    }
}

/// Bifacial trophy (flat faces east and west), layers 32..42 (10.75 m): a plinth, a trunk of
/// cuirass and skirt with the shoulders, a helmet with a crest, and four round shields (two on each
/// face) flanking the skirt.
fn trophy(g: &mut Grid) {
    let base = G + 29;
    let body = b(SMOOTH_SANDSTONE);
    let shield = b(CUT_SANDSTONE);
    let bar = |g: &mut Grid,
               v: i32,
               zs: std::ops::RangeInclusive<i32>,
               xs: std::ops::RangeInclusive<i32>,
               p: Part| {
        for z in zs {
            for x in xs.clone() {
                g.set(C + x, base + v, C + z, p);
            }
        }
    };
    for v in 0..2 {
        bar(g, v, -5..=5, -2..=2, body);
    }
    for v in 2..5 {
        bar(g, v, -1..=1, -1..=1, body);
    }
    bar(g, 5, -1..=1, -1..=1, body);
    bar(g, 6, -3..=3, -1..=1, body);
    bar(g, 7, -2..=2, -1..=1, body);
    for v in 8..10 {
        bar(g, v, -1..=1, -1..=1, body);
    }
    g.set(C, base + 10, C, Part::Slab(CUT_SANDSTONE_SLAB, false));
    // shields: round discs of 4 cells across, v 1..4, z 2..5 on each side
    for sign in [-1, 1] {
        for dz in 0..4 {
            for dv in 0..4 {
                let (a, c) = (f64::from(dz) - 1.5, f64::from(dv) - 1.5);
                if a * a + c * c <= 2.8 {
                    let z = C + sign * (2 + dz);
                    for x in -1..=1 {
                        g.set(C + x, base + 1 + dv, z, shield);
                    }
                }
            }
        }
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    drum(&mut g);
    cone(&mut g);
    // hexagonal superstructure, h 26..29, a cut-stone first course
    for y in G + 26..G + 29 {
        hex(
            &mut g,
            y,
            5.0,
            if y == G + 26 {
                b(CUT_SANDSTONE)
            } else {
                b(SMOOTH_SANDSTONE)
            },
        );
    }
    trophy(&mut g);
    finish(&g)
}
