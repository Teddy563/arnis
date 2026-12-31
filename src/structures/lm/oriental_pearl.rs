//! Oriental Pearl Tower (Shanghai, Q223207) at one block per metre, x east, y up, z south.
//!
//! 468 m: three 9 m concrete columns rising from three inclined 7 m legs, strung with glass
//! "pearls": the 50 m lower sphere (centre ~93 m), two spheres on the axis and three on the columns, the 45 m upper
//! sphere (centre 263 m), a small sphere, the 16 m space module (350 m) and a steel-banded mast.
//! Dimensions: Wikipedia / Wikidata (468 m; 50 m, 45 m and 16 m spheres). The tower is three-fold
//! symmetric; the OSM outline (way 40778038) is a 24 m core with three 6 m wide arms to ~58 m at bearings
//! 20.5, 140.5 and 260.5 deg, and the legs and pads lie along those arms.

use super::kit::*;

/// Point on the ground the model anchor is pinned to: the tower axis.
pub const LAT: f64 = 31.241894;
pub const LON: f64 = 121.495262;
/// OSM elements the model replaces besides those tagged `wikidata=Q223207`.
pub const OSM_IDS: &[(&str, u64)] = &[];
/// Model XZ that lands on (`LAT`, `LON`): the axis.
pub const ANCHOR_X: f64 = 62.0;
pub const ANCHOR_Z: f64 = 62.0;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 2;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 60.0;
pub const SUPPRESS_HALF_Z: f64 = 60.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 60;
pub const HEIGHT: i32 = TOTAL_H;

/// Total height (m), the antenna tip.
const TOTAL_H: i32 = 468;
/// Tower axis in model cells.
const C: i32 = 62;
/// Plinth radius, and the three-fold bearings (degrees clockwise from north) of the columns and legs, read off the OSM footprint.
const PLINTH_R: f64 = 24.0;
/// Half width of the paved pad under each leg, and how far it runs from the axis.
const PAD_HALF: f64 = 3.0;
const PAD_LEN: f64 = 57.0;
const BEARINGS: [f64; 3] = [20.5, 140.5, 260.5];
/// Columns: distance from the axis, radius, and where the inclined legs meet them.
const COL_AT: f64 = 11.0;
const COL_R: f64 = 4.5;
const LEG_BASE_AT: f64 = 54.0;
const LEG_R: f64 = 4.2;
const LEG_TOP: i32 = 62;
/// Spheres: (centre height, radius) in metres above ground.
const LOWER: (i32, f64) = (93, 25.0);
const AXIS_A: (i32, f64) = (140, 9.0);
const AXIS_B: (i32, f64) = (210, 9.0);
/// Three small pearls, one on each column.
const ON_COLUMN: (i32, f64) = (175, 8.0);
const UPPER: (i32, f64) = (263, 22.5);
const SMALL: (i32, f64) = (312, 5.5);
const MODULE: (i32, f64) = (350, 8.0);
/// Central shaft radius and top of the columns.
const SHAFT_R: f64 = 3.0;
const COL_TOP: i32 = 252;

const CONCRETE: Block = WHITE_CONCRETE;
const JOINT: Block = LIGHT_GRAY_CONCRETE;
const SHELL: Block = WHITE_CONCRETE;
const GLASS: Block = MAGENTA_CONCRETE;
const GLASS_LINE: Block = PINK_CONCRETE;
const STEEL: Block = LIGHT_GRAY_CONCRETE;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Lower,
    Upper,
    Steel,
    Head,
}

fn at(g: &mut Grid, x: i32, h: i32, z: i32, part: Part) {
    g.set(x, h + GROUND_Y, z, part);
}

/// Solid round shaft slice of radius `r` about (`cx`, `cz`) at height `h`.
fn disc(g: &mut Grid, cx: f64, cz: f64, r: f64, h: i32, part: Part) {
    let n = r.ceil() as i32 + 1;
    for dx in -n..=n {
        for dz in -n..=n {
            let (x, z) = (cx.round() as i32 + dx, cz.round() as i32 + dz);
            let (ex, ez) = (x as f64 - cx, z as f64 - cz);
            if ex * ex + ez * ez <= r * r {
                at(g, x, h, z, part);
            }
        }
    }
}

/// Concrete shaft with a pale joint ring every 12 m.
fn shaft(g: &mut Grid, cx: f64, cz: f64, r: f64, h0: i32, h1: i32) {
    for h in h0..=h1 {
        let block = if h % 12 == 0 { JOINT } else { CONCRETE };
        disc(g, cx, cz, r, h, b(block));
    }
}

/// Offset (x east, z south) of a compass bearing at distance `d` from the axis.
fn polar(bearing: f64, d: f64) -> (f64, f64) {
    let a = bearing.to_radians();
    (C as f64 + d * a.sin(), C as f64 - d * a.cos())
}

/// Whether the offset from the axis lies on a pad under one of the three legs.
fn on_pad(dx: f64, dz: f64) -> bool {
    BEARINGS.iter().any(|bearing| {
        let a = bearing.to_radians();
        let (ux, uz) = (a.sin(), -a.cos());
        let along = dx * ux + dz * uz;
        let across = (dx * uz - dz * ux).abs();
        (0.0..=PAD_LEN).contains(&along) && across <= PAD_HALF
    })
}

/// Round plinth with a pad under each leg: two foundation layers below ground and a slab course at ground level.
fn plinth(g: &mut Grid) {
    let n = PAD_LEN as i32 + 1;
    for dx in -n..=n {
        for dz in -n..=n {
            let d = ((dx * dx + dz * dz) as f64).sqrt();
            if d > PLINTH_R && !on_pad(dx as f64, dz as f64) {
                continue;
            }
            let (x, z) = (C + dx, C + dz);
            let edge = d > PLINTH_R - 1.5 && !on_pad(dx as f64, dz as f64);
            let top = if edge {
                b(POLISHED_ANDESITE)
            } else if d > PLINTH_R - 4.0 {
                b(SMOOTH_STONE)
            } else {
                Part::Slab(SMOOTH_STONE_SLAB, false)
            };
            g.set(x, 0, z, b(STONE_BRICKS));
            g.set(x, 1, z, b(STONE_BRICKS));
            g.set(x, 2, z, top);
        }
    }
}

/// Three inclined legs from the plinth edge up into the columns.
fn legs(g: &mut Grid) {
    for bearing in BEARINGS {
        for h in 1..=LEG_TOP {
            let t = h as f64 / LEG_TOP as f64;
            let (x, z) = polar(bearing, LEG_BASE_AT + (COL_AT - LEG_BASE_AT) * t);
            let block = if h % 12 == 0 { JOINT } else { CONCRETE };
            disc(g, x, z, LEG_R, h, b(block));
        }
        let (x, z) = polar(
            bearing,
            LEG_BASE_AT + (COL_AT - LEG_BASE_AT) * (22.0 / LEG_TOP as f64),
        );
        pearl_at(
            g,
            (x.round() as i32, z.round() as i32),
            (22, 6.5),
            Kind::Steel,
        );
    }
}

/// Three vertical columns and the slim central shaft.
fn columns(g: &mut Grid) {
    for bearing in BEARINGS {
        let (x, z) = polar(bearing, COL_AT);
        shaft(g, x, z, COL_R, 1, COL_TOP);
    }
    shaft(g, C as f64, C as f64, SHAFT_R, 1, MODULE.0 - 8);
}

/// A pearl centred on the tower axis.
fn pearl(g: &mut Grid, sphere: (i32, f64), kind: Kind) {
    pearl_at(g, (C, C), sphere, kind);
}

/// A pearl centred on model cell (`cx`, `cz`): a hollow shell, a floor at the equator of the big ones.
fn pearl_at(g: &mut Grid, (cx, cz): (i32, i32), (hc, r): (i32, f64), kind: Kind) {
    let n = r.ceil() as i32 + 1;
    for dy in -n..=n {
        for dx in -n..=n {
            for dz in -n..=n {
                let d = ((dx * dx + dy * dy + dz * dz) as f64).sqrt();
                let (x, h, z) = (cx + dx, hc + dy, cz + dz);
                if d <= r && d > r - 1.3 {
                    at(g, x, h, z, b(pearl_skin(dy, r, kind)));
                } else if dy == 0 && d <= r - 1.3 && r > 12.0 {
                    at(g, x, h, z, b(SMOOTH_QUARTZ));
                }
            }
        }
    }
}

/// Colour by height only (flat tones, horizontal bands): cream-grey steel shell with a magenta glass
/// belt (lower sphere) or cap (upper sphere), pink lines marking the triangulated glazing.
fn pearl_skin(dy: i32, r: f64, kind: Kind) -> Block {
    let f = dy as f64 / r;
    match kind {
        Kind::Steel => STEEL,
        Kind::Lower => {
            if (0.12..0.60).contains(&f) {
                if dy % 4 == 0 {
                    GLASS_LINE
                } else {
                    GLASS
                }
            } else if (f + 0.30).abs() < 0.04 {
                GLASS_LINE
            } else {
                SHELL
            }
        }
        Kind::Upper => {
            if f >= 0.28 {
                if dy % 4 == 0 {
                    GLASS_LINE
                } else {
                    GLASS
                }
            } else if f >= 0.2 {
                GRAY_CONCRETE
            } else if f >= -0.15 {
                WHITE_CONCRETE
            } else {
                SHELL
            }
        }
        Kind::Head => {
            if (dy + 40) / 3 % 2 == 0 {
                RED_CONCRETE
            } else {
                WHITE_CONCRETE
            }
        }
    }
}

/// Mast above the space module: dark grey steel, a thin spire and one small red band.
fn mast(g: &mut Grid) {
    let top = MODULE.0 + MODULE.1 as i32;
    for h in (top - 1)..=385 {
        disc(g, C as f64, C as f64, 2.5, h, b(GRAY_CONCRETE));
    }
    for h in 386..=420 {
        let block = if (410..=413).contains(&h) {
            RED_CONCRETE
        } else {
            GRAY_CONCRETE
        };
        disc(g, C as f64, C as f64, 1.5, h, b(block));
    }
    for h in 421..TOTAL_H {
        at(g, C, h, C, b(IRON_BARS));
    }
    at(g, C, TOTAL_H - 1, C, b(LIGHTNING_ROD));
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    plinth(&mut g);
    for (sphere, kind) in [
        (LOWER, Kind::Lower),
        (AXIS_A, Kind::Steel),
        (AXIS_B, Kind::Steel),
        (UPPER, Kind::Upper),
        (SMALL, Kind::Upper),
        (MODULE, Kind::Head),
    ] {
        pearl(&mut g, sphere, kind);
    }
    for bearing in BEARINGS {
        let (x, z) = polar(bearing, COL_AT);
        pearl_at(
            &mut g,
            (x.round() as i32, z.round() as i32),
            ON_COLUMN,
            Kind::Steel,
        );
    }
    legs(&mut g);
    columns(&mut g);
    mast(&mut g);
    finish(&g)
}
