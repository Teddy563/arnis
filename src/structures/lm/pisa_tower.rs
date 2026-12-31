//! Leaning Tower of Pisa (Pisa, Q39054) at one block per metre, x east, y up, z south.
//!
//! Eight round storeys on a plinth (the OSM footprint, 16.4 m): a ground floor with a blind arcade of 15 arches,
//! six open loggias (real: 30 arches each; at 1 m cells only a 2-cell rhythm of 21 columns fits), a dark
//! recessed gallery behind them, and the narrower belfry with 16 arched openings and bells.
//! Layer centres follow a slightly curved axis leaning south, 3.9 m at the top (3.97 degrees overall).
//! Dimensions: 55.86 m low side, base diameter 15.48 m (Wikipedia, Wikidata Q39054).

use super::kit::*;
use std::f64::consts::PI;

/// Point on the ground the model anchor is pinned to (tower base centre, OSM relation 12982355 bounds centre, matches Wikidata P625).
pub const LAT: f64 = 43.723007;
pub const LON: f64 = 10.396632;
/// OSM elements the model replaces besides those tagged `wikidata=Q39054`.
/// The terrace railings, mapped as `barrier=fence` ways with min_height 48 and 55.8 m: drawn as walls they floated
/// as rings beside the leaning model.
pub const OSM_IDS: &[(&str, u64)] = &[("way", 252151269), ("way", 265415661), ("way", 252151275)];
/// Model XZ that lands on (`LAT`, `LON`).
pub const ANCHOR_X: f64 = CX;
pub const ANCHOR_Z: f64 = CZ;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 0;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 11.0;
pub const SUPPRESS_HALF_Z: f64 = 12.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 14;
pub const HEIGHT: i32 = 56;

/// Base centre of the tower in model coordinates.
const CX: f64 = 12.0;
const CZ: f64 = 12.0;
/// Top offset of the axis to the south (+z): tan(3.97 degrees) x 55.86 m = 3.9 m (Wikipedia).
const TOP_OFFSET: f64 = 3.9;
/// The upper storeys were built to correct the lean, so the axis is a shallow banana:
/// offset = TOP_OFFSET * (1.15 t - 0.15 t^2) with t the height fraction (slope 4.6 deg at the base, 3.4 deg at the top).
const TOTAL_H: f64 = 56.0;

// Layer plan (height above ground).
const GROUND_TOP: i32 = 2; // ground floor wall starts
const GROUND_CORNICE: i32 = 10;
const LOGGIA_BASE: i32 = 11;
const LOGGIA_H: i32 = 6;
const BELFRY_BASE: i32 = LOGGIA_BASE + 6 * LOGGIA_H; // 47

// Radii (m).
const R_GROUND: f64 = 7.7;
const R_COLUMN_OUT: f64 = 7.3;
const R_CORE_OUT: f64 = 4.9;
const R_CORE_IN: f64 = 3.8;
const R_BELFRY: f64 = 5.9;
const R_BELFRY_IN: f64 = 4.4;

/// Circle centre of layer `h`, on the curved leaning axis.
fn centre(h: i32) -> (f64, f64) {
    let t = (h as f64 + 0.5) / TOTAL_H;
    (CX, CZ + TOP_OFFSET * (1.15 * t - 0.15 * t * t))
}

/// Calls `f(r, bin fraction of n, x, z)` for every cell of layer `h` within `rmax` of the sheared centre.
fn layer(g: &mut Grid, h: i32, rmax: f64, n: f64, f: impl Fn(f64, f64, i32, i32) -> Option<Part>) {
    let (cx, cz) = centre(h);
    let reach = rmax.ceil() as i32 + 1;
    for x in (cx as i32 - reach)..=(cx as i32 + reach) {
        for z in (cz as i32 - reach)..=(cz as i32 + reach) {
            let (dx, dz) = (x as f64 + 0.5 - cx, z as f64 + 0.5 - cz);
            let r = dx.hypot(dz);
            if r > rmax {
                continue;
            }
            let u = (dz.atan2(dx) / (2.0 * PI) + 0.5) * n;
            if let Some(p) = f(r, u - u.floor(), x, z) {
                g.set(x, h, z, p);
            }
        }
    }
}

/// Cream-white marble: smooth quartz and quartz bricks with a thin sandstone band every sixth row.
fn marble(h: i32) -> Part {
    match h % 6 {
        3 => b(SMOOTH_SANDSTONE),
        2 | 5 => b(QUARTZ_BRICKS),
        _ => b(SMOOTH_QUARTZ),
    }
}

/// Stepped plinth under the tower.
fn plinth(g: &mut Grid) {
    layer(g, 0, 8.2, 1.0, |_, _, _, _| Some(b(STONE_BRICKS)));
    layer(g, 1, 8.0, 1.0, |r, _, _, _| {
        Some(if r > 7.8 {
            Part::Slab(STONE_BRICK_SLAB, false)
        } else {
            b(SMOOTH_STONE)
        })
    });
}

/// Ground floor: thick wall with 15 blind arches between engaged columns.
fn ground_floor(g: &mut Grid) {
    for h in GROUND_TOP..GROUND_CORNICE {
        layer(g, h, R_GROUND, 15.0, |r, f, _, _| {
            if r < 4.4 {
                return None;
            }
            let column = !(0.2..=0.8).contains(&f);
            let recess_wall = r < R_GROUND - 1.0;
            if column || recess_wall {
                if column && r > 6.8 && h < GROUND_CORNICE - 1 {
                    return Some(b(QUARTZ_PILLAR));
                }
                return Some(marble(h));
            }
            // Arch recess: head of the blind arch.
            if h == GROUND_CORNICE - 2 {
                return Some(Part::Slab(SMOOTH_QUARTZ_SLAB, true));
            }
            None
        });
    }
    // Cornice and floor over the ground storey, with a projecting slab ring.
    layer(g, GROUND_CORNICE, 8.6, 1.0, |r, _, _, _| {
        if r < 4.0 {
            None
        } else if r <= R_GROUND {
            Some(b(SMOOTH_QUARTZ))
        } else {
            Some(Part::Slab(SMOOTH_QUARTZ_SLAB, false))
        }
    });
}

/// One open loggia: columns on a ring, arch heads, recessed gallery and the core wall behind.
fn loggia(g: &mut Grid, base: i32) {
    for l in 0..LOGGIA_H {
        let h = base + l;
        if l == LOGGIA_H - 1 {
            // Floor, spandrel band and the projecting cornice.
            layer(g, h, 8.4, 1.0, |r, _, _, _| {
                if r < R_CORE_IN {
                    None
                } else if r <= R_COLUMN_OUT {
                    Some(marble(h))
                } else {
                    Some(Part::Slab(SMOOTH_QUARTZ_SLAB, false))
                }
            });
            continue;
        }
        let cols = column_cells(h, 21, 6.8);
        layer(g, h, R_COLUMN_OUT, 1.0, |r, _, x, z| {
            if cols.contains(&(x, z)) {
                return Some(if l == 4 {
                    b(POLISHED_DIORITE)
                } else {
                    b(QUARTZ_PILLAR)
                });
            }
            if (R_CORE_IN..=R_CORE_OUT).contains(&r) {
                // Dark gallery wall: grey inside the marble, deepslate on the face seen through the arcade.
                return Some(b(if r > 4.4 {
                    POLISHED_DEEPSLATE
                } else {
                    POLISHED_ANDESITE
                }));
            }
            if (6.3..=7.3).contains(&r) {
                return (l == 4).then_some(Part::Slab(SMOOTH_QUARTZ_SLAB, true));
            }
            None
        });
    }
}

/// Cells holding the `n` columns of a ring of radius `r` on layer `h`.
fn column_cells(h: i32, n: i32, r: f64) -> std::collections::HashSet<(i32, i32)> {
    let (cx, cz) = centre(h);
    (0..n)
        .map(|k| {
            let a = (k as f64 + 0.5) / n as f64 * 2.0 * PI;
            (
                (cx + r * a.cos()).floor() as i32,
                (cz + r * a.sin()).floor() as i32,
            )
        })
        .collect()
}

/// Belfry: narrower drum with 16 arched openings, a terrace with parapet ringing it on the top gallery floor,
/// bells inside and a terrace roof. Every ring is centred on the leaning axis of its own layer.
fn belfry(g: &mut Grid) {
    let h0 = BELFRY_BASE;
    // Floor of the belfry terrace, sitting directly on the top gallery cornice (layer h0 - 1).
    layer(g, h0, 7.2, 1.0, |r, _, _, _| {
        (r >= 3.8).then(|| b(SMOOTH_QUARTZ))
    });
    // Parapet of the terrace around the drum.
    layer(g, h0 + 1, 7.2, 1.0, |r, _, _, _| {
        (r > R_BELFRY + 0.6).then_some(Part::Slab(SMOOTH_QUARTZ_SLAB, false))
    });
    // Drum wall, 16 piers and openings; the opening rises over three layers under a slab arch head.
    for h in h0 + 1..h0 + 7 {
        let l = h - h0;
        layer(g, h, R_BELFRY, 16.0, |r, f, _, _| {
            if r < R_BELFRY_IN {
                return None;
            }
            if (0.22..0.78).contains(&f) {
                return match l {
                    2..=4 => None,
                    5 => Some(Part::Slab(POLISHED_DIORITE_SLAB, true)),
                    _ => Some(marble(h)),
                };
            }
            Some(if l != 6 { b(QUARTZ_PILLAR) } else { marble(h) })
        });
    }
    // Cornice and roof terrace with a low parapet ring.
    layer(g, h0 + 7, 6.6, 1.0, |r, _, _, _| {
        if r <= 5.9 {
            Some(b(SMOOTH_QUARTZ))
        } else {
            Some(Part::Slab(SMOOTH_QUARTZ_SLAB, false))
        }
    });
    layer(g, h0 + 8, 5.9, 1.0, |r, _, _, _| {
        (r >= 5.0).then_some(Part::Slab(SMOOTH_QUARTZ_SLAB, false))
    });
    layer(g, h0 + 8, 2.0, 1.0, |_, _, _, _| Some(b(POLISHED_ANDESITE)));
    bells(g, h0);
}

/// Seven bronze bells on a ring behind the openings, each a straight stack hung from the roof slab.
fn bells(g: &mut Grid, h0: i32) {
    let (cx, cz) = centre(h0 + 7);
    for k in 0..7 {
        let a = k as f64 / 7.0 * 2.0 * PI + 0.4;
        let (x, z) = (
            (cx + 3.2 * a.cos()).floor() as i32,
            (cz + 3.2 * a.sin()).floor() as i32,
        );
        for (dh, part) in [
            (6, CHAIN_Y),
            (5, CHAIN_Y),
            (4, WAXED_EXPOSED_COPPER),
            (3, WAXED_EXPOSED_COPPER),
        ] {
            g.set(x, h0 + dh, z, b(part));
        }
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    plinth(&mut g);
    ground_floor(&mut g);
    for i in 0..6 {
        loggia(&mut g, LOGGIA_BASE + i * LOGGIA_H);
    }
    belfry(&mut g);
    finish(&g)
}
