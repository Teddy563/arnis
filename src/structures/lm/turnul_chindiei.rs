//! Turnul Chindiei (Târgoviște) (Q3312702) at one block per metre, x east, y up, z south.
//! 27 m (ro.wikipedia), 9 m shaft (OSM ring 8.8 m): orange-buff brick cylinder on a ~10 m tall faceted stone truncated pyramid
//! (square, ~12.5 m at the foot narrowing to the 9 m shaft, warm grey-beige) set on a ~2 m brick plinth (ro.wikipedia citing
//! Adevarul 2011 and Constantinescu 1965). Narrow pointed-arch windows, two small iron balconies (restoration 1847-51).
//! NO cone roof today (Commons: "Chindia Tower 2026.jpg", "Chindia-tower-wide.jpg", "Turnul Chindiei - panoramio.jpg"): the top is a
//! flat open terrace behind a crenellated parapet (~16 pale-capped merlons) on a brick corbel-arch frieze; the small terrace exit
//! hut (1847-51 "coronament si balustrade crenelate") is hidden behind the parapet and not modelled.
//! Radially symmetric shaft: drawn directly on the world grid, no turn; openings on the compass axes.
//! Sources: en/ro Wikipedia, Wikidata Q3312702, Wikimedia Commons Category:Chindia Tower, OSM way 267363951.

use super::kit::*;
use std::f64::consts::PI;

pub const LAT: f64 = 44.9323648;
pub const LON: f64 = 25.458174;
pub const OSM_IDS: &[(&str, u64)] = &[];
pub const ANCHOR_X: f64 = 10.5;
pub const ANCHOR_Z: f64 = 10.5;
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
pub const SUPPRESS_HALF_X: f64 = 7.0;
pub const SUPPRESS_HALF_Z: f64 = 7.0;
pub const REACH_M: i32 = 7;
pub const HEIGHT: i32 = 27;

const C: i32 = 10;
/// Shaft radius (8.8 m across as OSM), terrace radius.
const SHAFT_R: f64 = 4.4;
const GALLERY_R: f64 = 5.0;
/// Layers: plinth y1..2, pyramid y3..12, shaft y13..24, terrace floor 25, parapet 26, merlons 27.
const PLINTH_TOP: i32 = 2;
const PYR_TOP: i32 = 12;
const SHAFT_TOP: i32 = 24;
const FLOOR: i32 = 25;

fn polar(x: i32, z: i32) -> (f64, f64, f64) {
    let (dx, dz) = ((x - C) as f64, (z - C) as f64);
    (dx.hypot(dz), dx, dz)
}

fn outward(dx: f64, dz: f64) -> Dir {
    if dx.abs() >= dz.abs() {
        if dx > 0.0 {
            Dir::E
        } else {
            Dir::W
        }
    } else if dz > 0.0 {
        Dir::S
    } else {
        Dir::N
    }
}

/// Offset sideways from the nearest compass axis (cells) for a cell, and its distance along it.
fn axis_off(dx: f64, dz: f64) -> (f64, f64) {
    if dx.abs() >= dz.abs() {
        (dz.abs(), dx.abs())
    } else {
        (dx.abs(), dz.abs())
    }
}

fn disc(g: &mut Grid, y: i32, r_in: f64, r_out: f64, p: Part) {
    for x in 0..=2 * C {
        for z in 0..=2 * C {
            let (d, _, _) = polar(x, z);
            if d > r_in && d <= r_out {
                g.set(x, y, z, p);
            }
        }
    }
}

fn sector(dx: f64, dz: f64, n: f64) -> i32 {
    ((dz.atan2(dx) + PI) / (2.0 * PI) * n).floor() as i32
}

/// Brick plinth (square, 13 m) and the faceted stone truncated pyramid, 13 m at the foot to 9 m, with sandstone quoins.
fn base(g: &mut Grid) {
    let sq = |g: &mut Grid, y: i32, hw: i32, face: Block, quoin: Block| {
        for x in C - hw..=C + hw {
            for z in C - hw..=C + hw {
                let edge = (x - C).abs() == hw || (z - C).abs() == hw;
                let corner = (x - C).abs() == hw && (z - C).abs() == hw;
                let blk = if corner || edge && (x + z) % 2 == 0 {
                    quoin
                } else {
                    face
                };
                g.set(x, y, z, b(blk));
            }
        }
    };
    for y in 0..=PLINTH_TOP {
        for x in C - 6..=C + 6 {
            for z in C - 6..=C + 6 {
                g.set(x, y, z, b(BRICK));
            }
        }
    }
    for y in PLINTH_TOP + 1..=PYR_TOP {
        let i = (y - PLINTH_TOP - 1) as f64; // 0..9
        let hw = (6.0 - 2.0 * i / 9.0).round() as i32;
        sq(g, y, hw, CUT_SANDSTONE, SMOOTH_SANDSTONE);
    }
    // cornice course where the round shaft meets the pyramid
    disc(
        g,
        PYR_TOP + 1,
        SHAFT_R - 0.8,
        SHAFT_R + 0.4,
        b(CUT_SANDSTONE),
    );
}

/// Orange-buff brick shaft (the plaster was stripped in 1961-64).
fn shaft(g: &mut Grid) {
    for y in PYR_TOP + 1..=SHAFT_TOP {
        disc(g, y, -1.0, SHAFT_R, b(BRICK));
    }
}

/// Narrow pointed-arch window on the axes: 1 wide, 4 tall .
fn window(g: &mut Grid, y0: i32, h: i32, axes: &[Dir]) {
    for x in 0..=2 * C {
        for z in 0..=2 * C {
            let (d, dx, dz) = polar(x, z);
            if d <= 2.5 || d > SHAFT_R {
                continue;
            }
            let (off, _) = axis_off(dx, dz);
            let dir = outward(dx, dz);
            if !axes.contains(&dir) {
                continue;
            }
            let outer = d > SHAFT_R - 1.0;
            if off <= 0.0 {
                for y in y0..y0 + h {
                    if outer {
                        g.clear(x, y, z);
                    } else {
                        g.set(x, y, z, b(BLACK_STAINED_GLASS));
                    }
                }
            }
        }
    }
}

/// Small wrought-iron balcony on a brick corbel: slab floor 1.2 m out, iron-bar rail.
fn balcony(g: &mut Grid, y: i32, dir: Dir) {
    for x in 0..=2 * C {
        for z in 0..=2 * C {
            let (d, dx, dz) = polar(x, z);
            if d <= SHAFT_R || d > SHAFT_R + 1.4 || outward(dx, dz) != dir {
                continue;
            }
            if axis_off(dx, dz).0 > 1.0 {
                continue;
            }
            g.set(x, y, z, Part::Slab(BRICK_SLAB, false));
            if d > SHAFT_R + 0.7 {
                g.set(x, y + 1, z, Part::Joined(IRON_BARS));
                g.set(x, y - 1, z, hung(BRICK_STAIRS, outward(dx, dz)));
            }
        }
    }
}

/// Brick corbel-arch frieze, open terrace, crenellated parapet (16 pale-capped merlons) -- no roof.
fn crown(g: &mut Grid) {
    // frieze: alternating corbels (16 arches) on the ring just outside the shaft
    for x in 0..=2 * C {
        for z in 0..=2 * C {
            let (d, dx, dz) = polar(x, z);
            if d > SHAFT_R && d <= GALLERY_R {
                if sector(dx, dz, 32.0) % 2 == 0 {
                    g.set(x, SHAFT_TOP, z, b(BRICK));
                } else {
                    g.set(x, SHAFT_TOP, z, Part::Slab(BRICK_SLAB, true));
                }
            }
        }
    }
    disc(g, FLOOR, -1.0, GALLERY_R, b(BRICK));
    for x in 0..=2 * C {
        for z in 0..=2 * C {
            let (d, dx, dz) = polar(x, z);
            if d > GALLERY_R - 1.0 && d <= GALLERY_R {
                g.set(x, FLOOR + 1, z, b(BRICK));
                if sector(dx, dz, 32.0) % 2 == 0 {
                    g.set(x, FLOOR + 2, z, b(SMOOTH_SANDSTONE));
                }
            }
        }
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    base(&mut g);
    shaft(&mut g);
    window(&mut g, 15, 4, &[Dir::N, Dir::E, Dir::S, Dir::W]);
    window(&mut g, 20, 4, &[Dir::N, Dir::E, Dir::S, Dir::W]);
    balcony(&mut g, 19, Dir::S);
    balcony(&mut g, 19, Dir::E);
    crown(&mut g);
    g.cells.retain(|_, p| !matches!(p, Part::Block(AIR)));
    finish(&g)
}
