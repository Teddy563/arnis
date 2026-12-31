//! Catedrala Mitropolitana Ortodoxa Timisoara (Timisoara, Q1261597) at one block per metre, x east, y up, z south.
//!
//! Neo-Moldavian cathedral by Ion Traianescu (1936-1946): a red and yellow-orange brick body on a stone socle, a deep
//! entrance portico with six columns, a front bell tower (40 m) between two octagonal towers (30 m), a nave, a crossing
//! carrying four 3 x 3 corner turrets and the central tower (square base, round drum, slim ogee glazed-tile helmet,
//! lantern, cross: 90.5 m), a choir and a round apse with its own domed tower (30 m). That is nine towers plus four
//! pinnacles (ro.wikipedia counts "9 (13)", en.wikipedia 11). Roofs are glazed tiles: large green lozenges with yellow joints and
//! red-brown centres (round roofs: yellow rings and red-brown dashes). Round parts (drum, helmet, lantern, apse, altar
//! tower) are drawn after the turn straight into the world grid, so their profiles of revolution stay clean.
//!
//! Sources: Wikipedia "Timisoara Orthodox Cathedral" (63 x 32 m, 90.5 m maximum height = 83 m dome + 7 m cross),
//! ro.wikipedia "Catedrala Mitropolitana din Timisoara" (main tower 83.7 m plus a 6.9 m cross = 90.6 m, bicoloured
//! brick, 210 niches, 3590 glazed discs, tiles from Jimbolia). The two heights agree once the cross is counted (83.7 +
//! 6.9 = 90.6), so the model uses 90.5 m; the OSM part heights (max 80 m) stop at the lantern. The OSM outline (way
//! 194450516) is 61.8 x 25.4 m along its axis; the quoted 32 m width counts the entrance steps and the side wings
//! outside it, the model keeps to the outline. Part footprints and heights come from the 24 OSM building:part ways.
//!
//! The model is built square (x along the axis: entrance at x = 0, altar toward +x), then turned by `kit::turn` onto the
//! outline's axis, 109.7 degrees east toward south: the entrance faces north-north-east, along the axis to Piata
//! Victoriei and the Opera, the apse points south-south-west.

use super::kit::*;
use std::collections::BTreeSet;
use std::f64::consts::TAU;

/// Point on the ground the model anchor is pinned to: centroid of the OSM outline (way 194450516).
pub const LAT: f64 = 45.7506356;
pub const LON: f64 = 21.2242106;
/// OSM elements the model replaces besides those tagged `wikidata=Q1261597`: the 24 building:part ways.
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 1575804463),
    ("way", 1575804464),
    ("way", 1575804462),
    ("way", 1575804461),
    ("way", 1575804460),
    ("way", 1575804458),
    ("way", 1575804456),
    ("way", 1575804451),
    ("way", 1575804459),
    ("way", 1575804455),
    ("way", 1575790507),
    ("way", 1575794318),
    ("way", 1575804457),
    ("way", 1575790511),
    ("way", 1575804452),
    ("way", 1575790509),
    ("way", 1575804454),
    ("way", 1575804453),
    ("way", 1575794320),
    ("way", 1575790510),
    ("way", 1575790506),
    ("way", 1575790505),
    ("way", 1575790508),
    ("way", 1575804450),
];
/// Model XZ that lands on (`LAT`, `LON`); `build` checks it.
pub const ANCHOR_X: f64 = (ANCH.0 - 1) as f64;
pub const ANCHOR_Z: f64 = ANCH.1 as f64;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = GY;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 22.0;
pub const SUPPRESS_HALF_Z: f64 = 40.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 44;
pub const HEIGHT: i32 = 91;

/// World cell of the pivot after the turn (checked in `build`).
const ANCH: (i32, i32) = (18, 39);
const GY: i32 = 2;
/// Clockwise turn (degrees, east toward south) of the square model onto the outline's axis.
const TURN_DEG: f64 = 109.7;
/// Outline centroid in the square frame (x along the axis, z across), corner coordinates.
const PIVOT: (f64, f64) = (37.607, 12.072);
/// Cells stay this far inside the mapped outline (m).
const MARGIN: f64 = 0.5;
/// Source-frame x where the round apse begins.
const APSE_X: f64 = 54.0;
/// Mapped outline in the square frame (x along the axis from the entrance, z across), m.
const OUTLINE: &[(f64, f64)] = &[
    (49.5, 0.5),
    (49.5, 2.1),
    (53.8, 2.1),
    (53.7, 4.5),
    (54.8, 4.4),
    (56.1, 4.7),
    (57.6, 5.0),
    (58.7, 5.7),
    (59.9, 6.6),
    (60.9, 7.9),
    (61.7, 9.3),
    (62.2, 10.7),
    (62.4, 12.1),
    (62.4, 13.5),
    (62.1, 14.8),
    (61.6, 16.2),
    (60.8, 17.4),
    (60.0, 18.4),
    (59.1, 19.1),
    (57.9, 19.9),
    (56.6, 20.3),
    (55.1, 20.7),
    (53.7, 20.7),
    (53.8, 22.1),
    (49.7, 22.2),
    (49.9, 25.3),
    (23.9, 25.9),
    (23.9, 24.1),
    (14.7, 24.2),
    (14.7, 25.0),
    (14.0, 25.7),
    (9.1, 25.8),
    (8.5, 25.1),
    (8.5, 21.7),
    (0.8, 22.0),
    (0.7, 16.9),
    (0.7, 9.7),
    (0.7, 4.8),
    (8.3, 4.6),
    (8.3, 1.3),
    (8.9, 0.6),
    (13.7, 0.5),
    (14.2, 1.3),
    (14.2, 2.2),
    (23.8, 2.0),
    (23.8, 0.7),
    (27.5, 0.7),
    (47.1, 0.5),
];

// Materials.
const WALL: Block = BRICK;
const BAND: Block = SMOOTH_SANDSTONE;
const STONE: Block = STONE_BRICKS;
const FRAME: Block = CALCITE;

/// Sets a cell `h` metres above the ground layer.
fn put(g: &mut Grid, x: i32, h: i32, z: i32, p: Part) {
    g.set(x, GY + h, z, p);
}

/// Period (cells) of the glazed-tile lozenges.
const TILE_PERIOD: i32 = 12;

/// Glazed roof tile: large green lozenges bounded by yellow joints, a red-brown cell at each centre.
fn tile(a: i32, h: i32) -> Part {
    let d1 = (a + h).rem_euclid(TILE_PERIOD);
    let d2 = (a - h).rem_euclid(TILE_PERIOD);
    let half = TILE_PERIOD / 2;
    b(if d1 == 0 || d2 == 0 {
        YELLOW_TERRACOTTA
    } else if d1 == half && d2 == half {
        RED_TERRACOTTA
    } else {
        GREEN_STAINED_HARDENED_CLAY
    })
}

/// Tile of a round roof: green with a yellow ring every 7 layers and a ring of red-brown dashes midway.
fn round_tile(cx: f64, cz: f64, x: i32, z: i32, h: i32) -> Part {
    let ang = (f64::from(z) + 0.5 - cz).atan2(f64::from(x) + 0.5 - cx);
    let sector = (ang / TAU * 24.0).floor() as i32;
    b(match h.rem_euclid(7) {
        0 => YELLOW_TERRACOTTA,
        3 if (sector / 3).rem_euclid(2) == 0 => RED_TERRACOTTA,
        _ => GREEN_STAINED_HARDENED_CLAY,
    })
}

/// Brick body, solid from the foundation to `top` (exclusive); the skin is dressed by `dress` afterwards.
fn body(g: &mut Grid, x: (i32, i32), z: (i32, i32), top: i32) {
    g.fill(x, (0, GY + top - 1), z, b(WALL));
}

/// Flat roof tile layer at height `h` over the box.
fn flat_roof(g: &mut Grid, x: (i32, i32), z: (i32, i32), h: i32) {
    for xx in x.0..=x.1 {
        for zz in z.0..=z.1 {
            put(g, xx, h, zz, tile(xx + zz, h));
        }
    }
}

/// Hip roof: the rectangle shrinks by one cell per `rise` layers from `h0`; solid tile.
fn hip_roof(g: &mut Grid, x: (i32, i32), z: (i32, i32), h0: i32, rise: i32) {
    let mut k = 0;
    while x.0 + k <= x.1 - k && z.0 + k <= z.1 - k {
        let (x0, x1, z0, z1) = (x.0 + k, x.1 - k, z.0 + k, z.1 - k);
        for h in h0 + k * rise..h0 + (k + 1) * rise {
            for xx in x0..=x1 {
                for zz in z0..=z1 {
                    let north_south = zz == z0 || zz == z1;
                    put(g, xx, h, zz, tile(if north_south { xx } else { zz }, h));
                }
            }
        }
        k += 1;
    }
}

/// Gabled roof, ridge along x, one cell of rise per cell across; tiled on top, brick gable ends.
fn gable_roof(g: &mut Grid, x: (i32, i32), z: (i32, i32), eave: i32) {
    let n = z.1 - z.0 + 1;
    for zz in z.0..=z.1 {
        let i = zz - z.0;
        let top = eave + i.min(n - 1 - i);
        for xx in x.0..=x.1 {
            for h in eave..top {
                put(g, xx, h, zz, b(WALL));
            }
            put(g, xx, top, zz, tile(xx, top));
        }
    }
}

/// Cells whose centre is within `r` of (`cx`, `cz`) on heights `h`, as chosen by `f` (`None` leaves the cell).
fn disc(
    g: &mut Grid,
    cx: f64,
    cz: f64,
    r: f64,
    h: (i32, i32),
    f: &dyn Fn(i32, i32, i32) -> Option<Part>,
) {
    let (x0, x1) = ((cx - r).floor() as i32, (cx + r).ceil() as i32);
    let (z0, z1) = ((cz - r).floor() as i32, (cz + r).ceil() as i32);
    for hh in h.0..=h.1 {
        for xx in x0..=x1 {
            for zz in z0..=z1 {
                let (dx, dz) = (f64::from(xx) + 0.5 - cx, f64::from(zz) + 0.5 - cz);
                if dx.hypot(dz) <= r {
                    if let Some(p) = f(xx, hh, zz) {
                        put(g, xx, hh, zz, p);
                    }
                }
            }
        }
    }
}

/// Which horizontal neighbours of the cell are empty: north, east, south, west.
fn open_sides(g: &Grid, x: i32, y: i32, z: i32) -> [bool; 4] {
    Dir::ALL.map(|d| {
        let (dx, dz) = d.step();
        g.get(x + dx, y, z + dz).is_none()
    })
}

/// Window layout of a wall: bays of `bay` cells, windows on cells `win.0..=win.1` of each bay, `rows` tall.
struct Dress {
    x: (i32, i32),
    z: (i32, i32),
    eave: i32,
    bay: i32,
    win: (i32, i32),
    rows: i32,
}

/// Dresses the exposed brick skin of the box: stone socle, yellow courses, windows with sills and lintels, a frieze
/// of glazed discs under the eaves, light corner pilasters.
fn dress(g: &mut Grid, d: &Dress) {
    for h in 0..d.eave {
        for x in d.x.0..=d.x.1 {
            for z in d.z.0..=d.z.1 {
                let y = GY + h;
                if g.get(x, y, z) != Some(b(WALL)) {
                    continue;
                }
                let o = open_sides(g, x, y, z);
                let ns = o[0] || o[2];
                let ew = o[1] || o[3];
                if !ns && !ew {
                    continue;
                }
                let t = if ns && ew {
                    x + z
                } else if ns {
                    x
                } else {
                    z
                };
                let in_win = (d.win.0..=d.win.1).contains(&t.rem_euclid(d.bay));
                let mut tier = None;
                let mut base = 4;
                while base + d.rows + 2 <= d.eave - 3 {
                    if h >= base - 1 && h <= base + d.rows {
                        tier = Some(h - base);
                    }
                    base += 8;
                }
                let p = if h < 2 {
                    b(if (t + h).rem_euclid(3) == 0 {
                        ANDESITE
                    } else {
                        STONE
                    })
                } else if h == d.eave - 1 {
                    b(BAND)
                } else if h == d.eave - 2 {
                    b(if t % 2 == 0 { CYAN_TERRACOTTA } else { WALL })
                } else if ns && ew {
                    b(BAND)
                } else if let Some(k) = tier.filter(|_| in_win) {
                    if k < 0 || k == d.rows {
                        b(FRAME)
                    } else if (t + h).rem_euclid(5) == 0 {
                        b(LIGHT_BLUE_STAINED_GLASS)
                    } else {
                        b(TINTED_GLASS)
                    }
                } else if h % 6 == 5 {
                    b(BAND)
                } else {
                    b(WALL)
                };
                g.set(x, y, z, p);
            }
        }
    }
}

/// Round shaft: brick disc with `n` windows round it on the given height ranges, cornice on top.
fn round_shaft(
    g: &mut Grid,
    c: (f64, f64),
    r: f64,
    h: (i32, i32),
    n: f64,
    win: &[(i32, i32)],
    keep: &dyn Fn(i32, i32) -> bool,
) {
    let f = |x: i32, hh: i32, z: i32| -> Option<Part> {
        if !keep(x, z) {
            return None;
        }
        let (dx, dz) = (f64::from(x) + 0.5 - c.0, f64::from(z) + 0.5 - c.1);
        let s = (dz.atan2(dx) / TAU * n).rem_euclid(1.0);
        let skin = dx.hypot(dz) > r - 1.0;
        Some(if skin && hh < 2 {
            b(STONE)
        } else if skin && (0.3..0.7).contains(&s) && win.iter().any(|&(a, e)| hh >= a && hh <= e) {
            b(if (hh + x).rem_euclid(4) == 0 {
                LIGHT_BLUE_STAINED_GLASS
            } else {
                TINTED_GLASS
            })
        } else if hh == h.1 {
            b(BAND)
        } else if skin && hh == h.1 - 1 {
            b(if ((s * 4.0) as i32) % 2 == 0 {
                CYAN_TERRACOTTA
            } else {
                WALL
            })
        } else if skin && s < 0.12 {
            b(BAND)
        } else {
            b(WALL)
        })
    };
    disc(g, c.0, c.1, r, h, &f);
}

/// Gold cross standing `tall` cells up from `h` at (`x`, `z`), arms along z (`along_x` false) or along x.
/// Shaft and arms are two cells thick: a one-cell post can fall between the cell centres when the model is turned.
fn cross(g: &mut Grid, x: i32, z: i32, h: i32, tall: i32, along_x: bool) {
    let gold = b(GOLD_BLOCK);
    for i in 0..tall {
        for (dx, dz) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            put(g, x + dx, h + i, z + dz, gold);
        }
    }
    let arm = h + tall * 2 / 3;
    let span = if tall >= 6 { 2 } else { 1 };
    let at = |d: i32, t: i32| {
        if along_x {
            (x + d, z + t)
        } else {
            (x + t, z + d)
        }
    };
    for d in -span..=span + 1 {
        for t in 0..2 {
            let (xx, zz) = at(d, t);
            put(g, xx, arm, zz, gold);
        }
    }
    if tall >= 6 {
        for d in [-2, 3] {
            for t in 0..2 {
                let (xx, zz) = at(d, t);
                put(g, xx, arm + 1, zz, gold);
            }
        }
    }
}

/// Square turret of `side` 3 or 4 cells from layer `from` to `shaft`: brick shaft with slit windows and a band,
/// tile pyramid, gold finial.
fn turret(g: &mut Grid, x0: i32, z0: i32, side: i32, from: i32, shaft: i32) {
    let (x, z) = ((x0, x0 + side - 1), (z0, z0 + side - 1));
    g.fill(x, (GY + from, GY + shaft - 1), z, b(WALL));
    if from > 0 {
        for xx in x.0..=x.1 {
            for zz in z.0..=z.1 {
                let edge = xx == x.0 || xx == x.1 || zz == z.0 || zz == z.1;
                let corner = (xx == x.0 || xx == x.1) && (zz == z.0 || zz == z.1);
                if !edge {
                    continue;
                }
                put(g, xx, shaft - 1, zz, b(BAND));
                put(
                    g,
                    xx,
                    shaft - 2,
                    zz,
                    b(if corner { WALL } else { CYAN_TERRACOTTA }),
                );
                if !corner {
                    put(g, xx, shaft - 4, zz, b(TINTED_GLASS));
                    put(g, xx, shaft - 5, zz, b(TINTED_GLASS));
                } else {
                    put(g, xx, from, zz, b(BAND));
                }
            }
        }
    }
    hip_roof(g, x, z, shaft, 2);
    let tip = shaft + 4;
    let (c0, c1) = (side / 2 - 1 + i32::from(side == 3), side / 2);
    for h in tip..tip + 3 {
        for xx in c0..=c1 {
            for zz in c0..=c1 {
                put(g, x0 + xx, h, z0 + zz, b(GOLD_BLOCK));
            }
        }
    }
}

/// Octagonal tower on the box: brick shaft to `shaft`, then a tile spire with one cell of inset per two layers.
fn octa_tower(g: &mut Grid, x: (i32, i32), z: (i32, i32), shaft: i32) {
    let layer = |g: &mut Grid, h: i32, k: i32, roof: bool| {
        let (x0, x1, z0, z1) = (x.0 + k, x.1 - k, z.0 + k, z.1 - k);
        for xx in x0..=x1 {
            for zz in z0..=z1 {
                // chamfer the four corners
                if k == 0 && (xx == x0 || xx == x1) && (zz == z0 || zz == z1) {
                    continue;
                }
                let p = if roof {
                    tile(if xx == x0 || xx == x1 { zz } else { xx }, h)
                } else {
                    b(WALL)
                };
                put(g, xx, h, zz, p);
            }
        }
    };
    for h in -GY..shaft {
        layer(g, h, 0, false);
    }
    let (mut k, mut h) = (0, shaft);
    while x.0 + k <= x.1 - k && z.0 + k <= z.1 - k {
        for _ in 0..2 {
            layer(g, h, k, true);
            h += 1;
        }
        k += 1;
    }
}

/// True when the cell centre (x, z) lies inside the outline, at least `m` metres from its edge.
fn inside(x: f64, z: f64, m: f64) -> bool {
    let n = OUTLINE.len();
    let mut within = false;
    let mut near = f64::MAX;
    for i in 0..n {
        let (a, c) = (OUTLINE[i], OUTLINE[(i + 1) % n]);
        if (a.1 > z) != (c.1 > z) && x < a.0 + (z - a.1) / (c.1 - a.1) * (c.0 - a.0) {
            within = !within;
        }
        let (ex, ez) = (c.0 - a.0, c.1 - a.1);
        let len2 = ex * ex + ez * ez;
        let t = if len2 > 0.0 {
            (((x - a.0) * ex + (z - a.1) * ez) / len2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        near = near.min((x - a.0 - t * ex).hypot(z - a.1 - t * ez));
    }
    within && near >= m
}

// --- parts ------------------------------------------------------------------------------------------------------

/// Entrance portico: steps, six marble columns on pedestals, a stone entablature with a flat tiled roof.
fn portico(g: &mut Grid) {
    g.fill((1, 4), (0, GY), (5, 20), b(STONE));
    g.fill((1, 2), (GY + 1, GY + 1), (5, 20), b(STONE));
    for z in [5, 8, 11, 14, 17, 20] {
        put(g, 2, 2, z, b(POLISHED_ANDESITE));
        put(g, 2, 3, z, b(POLISHED_ANDESITE));
        for h in 4..=11 {
            put(
                g,
                2,
                h,
                z,
                b(if h == 11 {
                    CHISELED_QUARTZ_BLOCK
                } else {
                    QUARTZ_PILLAR
                }),
            );
        }
    }
    g.fill((1, 4), (GY + 12, GY + 12), (5, 20), b(BAND));
    g.fill((1, 4), (GY + 13, GY + 13), (5, 20), b(WALL));
    flat_roof(g, (1, 4), (5, 20), 14);
}

/// Front bell tower: brick shaft and a steep hipped tile roof with a cross.
fn front_tower(g: &mut Grid) {
    body(g, (5, 16), (8, 17), 30);
    hip_roof(g, (5, 16), (8, 17), 30, 2);
    cross(g, 10, 12, 40, 5, false);
}

/// Portal cut into the front face (x = 5) and the arched mosaic panel over it.
fn portal(g: &mut Grid) {
    for z in 10..=15 {
        for h in 0..=7 {
            g.clear(5, GY + h, z);
            put(g, 6, h, z, b(DARK_OAK_PLANKS));
        }
        put(g, 5, 8, z, b(FRAME));
    }
    for z in [9, 16] {
        for h in 0..=9 {
            put(g, 5, h, z, b(FRAME));
        }
    }
    for z in 9..=16 {
        put(g, 5, 9, z, b(FRAME));
    }
    // mosaic: blue field, gold figure with halo and raised hands, framed in white stone
    for z in 9..=16 {
        for h in 10..=20 {
            let edge = z == 9 || z == 16 || h == 10 || h == 20;
            let figure = ((z == 12 || z == 13) && (12..=18).contains(&h))
                || ((z == 11 || z == 14) && (15..=16).contains(&h))
                || ((z == 12 || z == 13) && h == 19);
            put(
                g,
                5,
                h,
                z,
                b(if edge {
                    FRAME
                } else if figure {
                    GOLD_BLOCK
                } else {
                    BLUE_TERRACOTTA
                }),
            );
        }
    }
}

/// Octagonal front towers, the 20 m links to the front tower and the low side aisles.
fn front(g: &mut Grid) {
    for z in [(1, 5), (20, 24)] {
        octa_tower(g, (9, 14), z, 22);
        cross(g, 11, (z.0 + z.1) / 2, 28, 5, false);
    }
    for z in [(6, 7), (18, 19)] {
        body(g, (9, 14), z, 20);
        flat_roof(g, (9, 14), z, 20);
    }
    for z in [(2, 4), (21, 23)] {
        body(g, (15, 23), z, 10);
        flat_roof(g, (15, 23), z, 10);
    }
}

/// Nave: brick walls and a 45 degree gable roof with the ridge along the axis.
fn nave(g: &mut Grid) {
    body(g, (13, 29), (5, 20), 20);
    gable_roof(g, (13, 29), (5, 20), 20);
}

/// Crossing: low body and the square tower with four small turrets (the round drum and helmet come after the turn).
fn crossing(g: &mut Grid) {
    body(g, (26, 45), (2, 23), 23);
    flat_roof(g, (26, 45), (2, 23), 23);
    body(g, (28, 43), (5, 20), 30);
    flat_roof(g, (28, 43), (5, 20), 30);
    for (x, z) in [(28, 5), (41, 5), (28, 18), (41, 18)] {
        turret(g, x, z, 3, 30, 36);
    }
}

/// Four turrets at the corners of the crossing.
fn turrets(g: &mut Grid) {
    for x in [24, 46] {
        for z in [1, 21] {
            turret(g, x, z, 4, 0, 28);
        }
    }
}

/// Choir and round apse (half cylinder, half cone); the altar tower comes after the turn.
fn rear(g: &mut Grid) {
    body(g, (46, 53), (3, 22), 12);
    flat_roof(g, (46, 53), (3, 22), 12);
    let c = (53.5, 13.0);
    disc(g, c.0, c.1, 7.6, (-GY, 11), &|x, _, _| {
        (x >= 54).then(|| b(WALL))
    });
    for h in 12..18 {
        let r = 7.6 - 0.5 * f64::from(h - 12);
        disc(g, c.0, c.1, r, (h, h), &|x, hh, z| {
            (x >= 54).then(|| round_tile(c.0, c.1, x, z, hh))
        });
    }
}

/// Radius (m) of the central helmet `i` layers above the drum eaves: a slim ogee that flares a metre past the drum,
/// bulges in the lower third and runs up to the lantern.
fn helmet_radius(i: i32) -> f64 {
    const PROFILE: [(i32, f64); 14] = [
        (0, 6.0),
        (1, 6.5),
        (2, 6.7),
        (4, 6.5),
        (6, 6.1),
        (8, 5.6),
        (10, 5.0),
        (12, 4.4),
        (14, 3.8),
        (16, 3.2),
        (18, 2.7),
        (21, 2.2),
        (24, 1.8),
        (27, 1.5),
    ];
    let k = PROFILE
        .iter()
        .rposition(|&(h, _)| h <= i)
        .unwrap_or(0)
        .min(PROFILE.len() - 2);
    let ((h0, r0), (h1, r1)) = (PROFILE[k], PROFILE[k + 1]);
    r0 + (r1 - r0) * f64::from(i - h0) / f64::from(h1 - h0)
}

/// Where a point of the square frame (corner coordinates) lands in the turned world grid.
fn to_world(anchor: (f64, f64), p: (f64, f64)) -> (f64, f64) {
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    let (a, d) = (p.0 - PIVOT.0, p.1 - PIVOT.1);
    (anchor.0 + c * a - s * d, anchor.1 + s * a + c * d)
}

/// Where a cell centre of the turned world grid lies in the square frame.
fn to_src(anchor: (f64, f64), x: i32, z: i32) -> (f64, f64) {
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    let (a, d) = (f64::from(x) + 0.5 - anchor.0, f64::from(z) + 0.5 - anchor.1);
    (c * a + s * d + PIVOT.0, -s * a + c * d + PIVOT.1)
}

/// Everything round, drawn straight into the turned grid so it keeps a clean profile of revolution: the central
/// drum, helmet, lantern, cupola and cross, and the altar tower with its dome.
fn rotund(g: &mut Grid, anchor: (f64, f64)) {
    let snap = |p: (f64, f64)| {
        let w = to_world(anchor, p);
        (w.0.floor() + 0.5, w.1.floor() + 0.5)
    };
    // apse: the coarse pre-turn half cylinder and cone go, then both are drawn again in the world grid
    g.cells
        .retain(|&(x, _, z), _| to_src(anchor, x, z).0 < APSE_X);
    let ap = to_world(anchor, (53.5, 13.0));
    let in_apse = |x: i32, z: i32| to_src(anchor, x, z).0 >= APSE_X;
    round_shaft(g, ap, 7.6, (-GY, 11), 14.0, &[(3, 8)], &in_apse);
    for h in 12..18 {
        let r = 7.6 - 0.5 * f64::from(h - 12);
        disc(g, ap.0, ap.1, r, (h, h), &|x, hh, z| {
            in_apse(x, z).then(|| round_tile(ap.0, ap.1, x, z, hh))
        });
    }
    // central tower on a cell centre so the profile is symmetric about one cell
    let c = snap((36.0, 13.0));
    round_shaft(g, c, 5.7, (31, 46), 16.0, &[(35, 42)], &|_, _| true);
    for i in 0..28 {
        let r = helmet_radius(i);
        disc(g, c.0, c.1, r, (47 + i, 47 + i), &|x, hh, z| {
            Some(round_tile(c.0, c.1, x, z, hh))
        });
    }
    // lantern: posts and glass; cupola; cross
    disc(g, c.0, c.1, 1.7, (75, 79), &|x, h, z| {
        Some(b(if h == 75 || h == 79 || (x + z) % 2 == 0 {
            BAND
        } else {
            TINTED_GLASS
        }))
    });
    for h in 80..=83 {
        let r = (2.2 - 0.5 * f64::from(h - 80)).max(0.8);
        disc(g, c.0, c.1, r, (h, h), &|x, hh, z| {
            Some(if hh == 83 {
                b(GOLD_BLOCK)
            } else {
                round_tile(c.0, c.1, x, z, hh)
            })
        });
    }
    cross(g, c.0 as i32, c.1 as i32, 84, 7, true);
    // altar tower over the apse
    let a = snap((53.5, 13.0));
    round_shaft(g, a, 4.8, (12, 21), 8.0, &[(15, 19)], &|_, _| true);
    for h in 22..=28 {
        let t = f64::from(h - 22) / 7.5;
        let r = 4.9 * (1.0 - t * t).sqrt();
        disc(g, a.0, a.1, r.max(1.0), (h, h), &|x, hh, z| {
            Some(round_tile(a.0, a.1, x, z, hh))
        });
    }
    put(g, a.0 as i32, 29, a.1 as i32, b(GOLD_BLOCK));
    cross(g, a.0 as i32, a.1 as i32, 30, 5, true);
}

/// Dresses every brick wall.
fn dress_all(g: &mut Grid) {
    let d = |x, z, eave, bay, win, rows| Dress {
        x,
        z,
        eave,
        bay,
        win,
        rows,
    };
    dress(g, &d((13, 29), (5, 20), 20, 5, (1, 3), 5));
    dress(g, &d((5, 16), (8, 17), 30, 4, (1, 2), 5));
    dress(g, &d((9, 14), (1, 5), 22, 3, (1, 1), 4));
    dress(g, &d((9, 14), (20, 24), 22, 3, (1, 1), 4));
    dress(g, &d((9, 14), (6, 7), 20, 4, (1, 2), 5));
    dress(g, &d((9, 14), (18, 19), 20, 4, (1, 2), 5));
    dress(g, &d((15, 23), (2, 4), 10, 4, (1, 2), 3));
    dress(g, &d((15, 23), (21, 23), 10, 4, (1, 2), 3));
    dress(g, &d((26, 45), (2, 23), 23, 5, (1, 3), 5));
    dress(g, &d((28, 43), (5, 20), 30, 5, (1, 3), 5));
    dress(g, &d((24, 49), (1, 24), 28, 4, (1, 1), 4));
    dress(g, &d((46, 53), (3, 22), 12, 4, (1, 2), 3));
    dress(g, &d((54, 62), (5, 21), 12, 4, (1, 2), 3));
}

/// Drops every cell outside the outline, at every height, so nothing hangs over the streets.
fn clip(g: &mut Grid) {
    g.cells
        .retain(|&(x, _, z), _| inside(f64::from(x) + 0.5, f64::from(z) + 0.5, MARGIN));
}

/// Hollows the solid model: a cell whose whole 3 x 3 x 3 neighbourhood is filled goes, leaving a shell two thick;
/// the foundation and the floor layer stay.
fn hollow(g: &mut Grid) {
    let keys: BTreeSet<(i32, i32, i32)> = g.cells.keys().copied().collect();
    let inner: Vec<(i32, i32, i32)> = keys
        .iter()
        .copied()
        .filter(|&(x, y, z)| {
            y > GY + 1
                && (-1..=1).all(|dy| {
                    (-1..=1).all(|dx| (-1..=1).all(|dz| keys.contains(&(x + dx, y + dy, z + dz))))
                })
        })
        .collect();
    for (x, y, z) in inner {
        g.clear(x, y, z);
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    nave(&mut g);
    crossing(&mut g);
    front_tower(&mut g);
    front(&mut g);
    rear(&mut g);
    turrets(&mut g);
    portico(&mut g);
    dress_all(&mut g);
    portal(&mut g);
    clip(&mut g);
    let (mut world, anchor) = turn(&g, TURN_DEG, PIVOT);
    debug_assert_eq!(
        (anchor.0.round() as i32, anchor.1.round() as i32),
        ANCH,
        "pivot moved: update ANCH"
    );
    rotund(&mut world, anchor);
    hollow(&mut world);
    finish(&world)
}
