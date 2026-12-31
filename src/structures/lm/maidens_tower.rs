//! Maiden's Tower (Kiz Kulesi, Q848397), Istanbul, at one block per metre, x east, y up, z south.
//!
//! A stone lighthouse tower on a low rock islet at the southern entrance of the Bosphorus, rebuilt in 1763 and restored
//! 2021-23. Plan: the OSM deck polygon (way 103821246, 1223 m2) as a 3 m stone plinth; the main hall (way 103821245,
//! 18.2 x 8.9 m, long axis 81 deg, cream plaster, red tile gable), the east wing (way 398210642, 18.5 x 7.6 m, stone, red
//! tile gable) and the 7 x 7 m tower shaft (way 398210643) with its gallery (way 398303494, 8.2 x 8 m), the round upper
//! drum, the grey lead dome with a small top gallery and the flagpole (OSM node: 33 m). Commons photos show the stone shaft
//! (warm grey, dark timber tie courses), cream upper drum, lead-grey dome, orange-red tiles; they also show lower roofs than
//! the OSM tags (hall ridge 15 m, wing 10 m), so the model uses ridge 9 m and 8 m above the deck. Tower: gallery 12 m
//! above the deck, dome top 22 m (about 23 m real), pole to 30 m.
//!
//! Sources: OSM (ODbL), Wikipedia (en), Wikimedia Commons photos. Every part is tested per world cell in a rotated
//! rectangle frame, so the 9 degree tilt of the wings costs no resampling and the drum and dome stay round. Water, seabed
//! and the rock outside the deck are left to the generator; the deck is 3 m (y 0..2, top at y 2).

use super::kit::*;
use std::f64::consts::TAU;

pub const LAT: f64 = 41.0210884;
pub const LON: f64 = 29.0041167;
pub const OSM_IDS: &[(&str, u64)] = &[
    ("relation", 4429796),
    ("way", 103821245),
    ("way", 398210642),
    ("way", 398210643),
    ("way", 398219280),
    ("way", 398303494),
    ("way", 398303495),
    ("way", 398303919),
];
/// Model XZ of the deck centroid (cell corner), see `OX`/`OZ`.
pub const ANCHOR_X: f64 = (OX - 1) as f64;
pub const ANCHOR_Z: f64 = OZ as f64;
pub const GROUND_Y: i32 = 0;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
pub const SUPPRESS_HALF_X: f64 = 24.0;
pub const SUPPRESS_HALF_Z: f64 = 24.0;
pub const REACH_M: i32 = 28;
pub const HEIGHT: i32 = 35;

const OX: i32 = 21;
const OZ: i32 = 22;
/// Deck top layer; buildings start at the next one.
const DECK: i32 = 2;
const B: i32 = DECK + 1;

const PLASTER: Block = SMOOTH_SANDSTONE;
const STONE: Block = STONE_BRICKS;
const TIMBER: Block = DARK_OAK_PLANKS;
const TILE: Block = BRICK;
const TILE_SLAB: Block = BRICK_SLAB;
const LEAD: Block = POLISHED_ANDESITE;
const DARK: Block = TINTED_GLASS;

/// Deck outline (way 103821246), metres east/south of the anchor.
const DECK_POLY: &[(f64, f64)] = &[
    (-18.0, -15.0),
    (-18.0, 14.0),
    (-15.0, 17.0),
    (-12.0, 19.0),
    (22.0, 13.0),
    (19.0, -4.0),
    (17.0, -7.0),
    (15.0, -10.0),
    (9.0, -20.0),
    (-17.0, -16.0),
];

fn inside(poly: &[(f64, f64)], e: f64, s: f64) -> bool {
    let mut c = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let ((xi, zi), (xj, zj)) = (poly[i], poly[j]);
        if (zi > s) != (zj > s) && e < (xj - xi) * (s - zi) / (zj - zi) + xi {
            c = !c;
        }
        j = i;
    }
    c
}

fn es(x: i32, z: i32) -> (f64, f64) {
    (f64::from(x - OX) + 0.5, f64::from(z - OZ) + 0.5)
}

/// A rectangle: centre, long-axis bearing (degrees east toward south), length, width.
#[derive(Clone, Copy)]
struct Rect {
    c: (f64, f64),
    axis: f64,
    len: f64,
    wid: f64,
}

impl Rect {
    /// (along, across) metres from the centre if the point is inside.
    fn at(&self, e: f64, s: f64) -> Option<(f64, f64)> {
        let (sn, cs) = self.axis.to_radians().sin_cos();
        let (de, ds) = (e - self.c.0, s - self.c.1);
        let (a, c) = (de * cs + ds * sn, -de * sn + ds * cs);
        (a.abs() <= self.len / 2.0 && c.abs() <= self.wid / 2.0).then_some((a, c))
    }
}

const HALL: Rect = Rect {
    c: (-4.4, -2.5),
    axis: 80.9,
    len: 18.2,
    wid: 8.9,
};
const WING: Rect = Rect {
    c: (3.6, -3.7),
    axis: 79.9,
    len: 18.5,
    wid: 7.6,
};
const SHAFT: Rect = Rect {
    c: (-2.3, 3.3),
    axis: 81.4,
    len: 7.0,
    wid: 6.8,
};
const GALLERY: Rect = Rect {
    c: (-2.3, 3.3),
    axis: 81.4,
    len: 8.2,
    wid: 8.0,
};
/// Centre of the round drum and dome.
const TC: (f64, f64) = (-2.3, 3.3);

fn deck(g: &mut Grid) {
    for x in 0..=2 * OX + 4 {
        for z in 0..=2 * OZ {
            let (e, s) = es(x, z);
            if !inside(DECK_POLY, e, s) {
                continue;
            }
            let edge = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(dx, dz)| {
                let (e2, s2) = es(x + dx, z + dz);
                !inside(DECK_POLY, e2, s2)
            });
            for y in 0..DECK {
                g.set(x, y, z, b(ANDESITE));
            }
            g.set(x, DECK, z, b(if edge { STONE } else { POLISHED_ANDESITE }));
        }
    }
}

/// A gabled house: walls `wall_h` metres, ridge `ridge_h` metres above the deck, gable ends in wall material.
fn house(g: &mut Grid, r: Rect, wall_h: i32, ridge_h: i32, wall: Block) {
    let yw = B + wall_h;
    for x in 0..=2 * OX + 4 {
        for z in 0..=2 * OZ {
            let (e, s) = es(x, z);
            let Some((a, c)) = r.at(e, s) else { continue };
            let skin = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(dx, dz)| {
                let (e2, s2) = es(x + dx, z + dz);
                r.at(e2, s2).is_none()
            });
            for y in B..yw {
                let win = skin
                    && (y == B + 1 || y == B + 2)
                    && (a.rem_euclid(4.0) as i32 == 1)
                    && c.abs() > r.wid / 2.0 - 1.2;
                g.set(
                    x,
                    y,
                    z,
                    b(if win {
                        DARK
                    } else if skin && y == yw - 1 {
                        STONE
                    } else {
                        wall
                    }),
                );
            }
            // roof: half-block steps up to the ridge over the centre line
            let k = 1.0 - c.abs() / (r.wid / 2.0);
            let h2 = 2 * yw + 1 + (f64::from(2 * (ridge_h - wall_h)) * k).round() as i32;
            let gable = a.abs() >= r.len / 2.0 - 1.0;
            let mat = if gable { wall } else { TILE };
            for y in yw..h2 / 2 {
                g.set(x, y, z, b(mat));
            }
            if h2 % 2 == 1 {
                g.set(
                    x,
                    h2 / 2,
                    z,
                    Part::Slab(if gable { CUT_SANDSTONE_SLAB } else { TILE_SLAB }, false),
                );
            }
        }
    }
}

fn tower(g: &mut Grid) {
    let top_shaft = B + 11; // gallery floor layer
    for x in 0..=2 * OX + 4 {
        for z in 0..=2 * OZ {
            let (e, s) = es(x, z);
            if let Some((a, c)) = SHAFT.at(e, s) {
                let skin = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(dx, dz)| {
                    let (e2, s2) = es(x + dx, z + dz);
                    SHAFT.at(e2, s2).is_none()
                });
                for y in B..top_shaft {
                    let band = y == B + 4 || y == B + 8 || y == top_shaft - 1;
                    let slit = (y == B + 2 || y == B + 6 || y == B + 10)
                        && (a.abs() < 0.7 || c.abs() < 0.7);
                    let post = a.abs() > 2.7 && c.abs() > 2.7;
                    g.set(
                        x,
                        y,
                        z,
                        b(if skin && (band || post) {
                            TIMBER
                        } else if skin && slit {
                            DARK
                        } else {
                            STONE
                        }),
                    );
                }
            }
            if GALLERY.at(e, s).is_some() {
                g.set(x, top_shaft, z, b(SMOOTH_STONE));
                let rim = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(dx, dz)| {
                    let (e2, s2) = es(x + dx, z + dz);
                    GALLERY.at(e2, s2).is_none()
                });
                if rim {
                    g.set(x, top_shaft + 1, z, Part::Joined(IRON_BARS));
                }
            }
        }
    }
    // round parts, drawn straight into the world grid around the snapped centre
    let c = (
        (f64::from(OX) + TC.0).floor() + 0.5,
        (f64::from(OZ) + TC.1).floor() + 0.5,
    );
    let disc = |g: &mut Grid, r: f64, y: i32, f: &dyn Fn(f64, f64, f64) -> Part| {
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
    };
    // upper drum, cream, four dark windows
    for y in top_shaft + 1..top_shaft + 6 {
        disc(g, 2.8, y, &|d, ex, ez| {
            let t = (ez.atan2(ex) / TAU * 4.0 + 0.5).rem_euclid(1.0);
            let win =
                d > 1.8 && (y == top_shaft + 3 || y == top_shaft + 4) && (0.44..0.56).contains(&t);
            b(if win { DARK } else { PLASTER })
        });
    }
    let y0 = top_shaft + 6;
    disc(g, 3.2, y0, &|_, _, _| b(SMOOTH_QUARTZ));
    // lead dome, then the small top gallery and the flagpole
    for (i, r) in [3.0, 3.0, 2.6, 1.9, 1.2].iter().enumerate() {
        disc(g, *r, y0 + 1 + i as i32, &|_, _, _| b(LEAD));
    }
    let yg = y0 + 6;
    disc(g, 1.7, yg, &|_, _, _| b(SMOOTH_STONE));
    disc(g, 1.7, yg + 1, &|d, _, _| {
        if d > 0.9 {
            Part::Joined(IRON_BARS)
        } else {
            b(LEAD)
        }
    });
    for i in 0..8 {
        g.set(
            c.0.floor() as i32,
            yg + 1 + i,
            c.1.floor() as i32,
            Part::Joined(IRON_BARS),
        );
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    deck(&mut g);
    house(&mut g, HALL, 5, 9, PLASTER);
    house(&mut g, WING, 4, 8, STONE);
    tower(&mut g);
    finish(&g)
}
