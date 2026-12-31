//! Biserica Neagra (the Black Church), Brasov, Q910124, at one block per metre, x east, y up, z south.
//! Gothic hall church (c. 1383-1477, blackened by the 1689 fire).
//!
//! Real size: 89 m long, 38 m wide over the transept, walls and vaults 21 m, nave roof ridge 42 m, choir roof ridge
//! 38 m, west tower 65 m (ro.wikipedia "Biserica Neagra din Brasov"; OSM building:parts: nave 41 m, choir 37 m, bell
//! tower 56.5 m). The model keeps to the mapped outline (OSM way 866090450: 81 x 26 m, tower and nave 51 m, then the
//! 17 m wide choir with its polygonal apse), so the 38 m transept width and the last 7 m of length are not drawn.
//! Parts: the south-west tower (16 m base, stepped 12 m belfry, gallery with four corner turrets, octagonal drum, steep
//! dark spire with a gilt finial), the lower unfinished north tower stump, the four-bay hall with buttresses and tall
//! lancets under a very steep dark tile roof, and the choir with its seven-faced apse and hipped roof.
//! Built square in its own frame (long axis along +x, tower at the west end), then turned onto the outline's bearing.

use super::kit::*;
use std::collections::HashMap;

/// Point on the ground the model anchor is pinned to: the centroid of the outline (OSM way 866090450).
pub const LAT: f64 = 45.6410563;
pub const LON: f64 = 25.5883238;
/// OSM elements the model replaces besides those tagged `wikidata=Q910124`: nave, choir and apse parts, bell tower.
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 866090448),
    ("way", 866090447),
    ("way", 866090446),
    ("way", 1552524394),
];
/// Model XZ that lands on (`LAT`, `LON`) (the turn pivot, checked by the test).
pub const ANCHOR_X: f64 = 52.0;
pub const ANCHOR_Z: f64 = 17.0;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 2;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides (the parts are in `OSM_IDS`).
pub const SUPPRESS_HALF_X: f64 = 2.0;
pub const SUPPRESS_HALF_Z: f64 = 2.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 46;
pub const HEIGHT: i32 = 65;

/// Bearing (degrees clockwise from east toward south) of the model's +x axis: the outline's main axis (161.7 deg is
/// the same line as -18.3 deg; the tower end is the west end, the apse points east-north-east).
const TURN_DEG: f64 = -18.8;
/// The outline centroid in the square frame, where the turn is pivoted.
const PIVOT: (f64, f64) = (49.3, 11.8);
/// Foundation layers below the ground layer; the top one is the floor.
const G: i32 = 2;

type P = (f64, f64);

/// The mapped outline in the square frame (x, z corner coordinates, m): tower and nave rectangle, then the narrower
/// choir with its apse, going down the west side first.
const OUTLINE: [P; 16] = [
    (0.1, 0.0),
    (0.0, 15.5),
    (0.0, 25.7),
    (51.2, 25.7),
    (51.3, 22.0),
    (73.2, 22.0),
    (76.8, 21.1),
    (79.7, 18.7),
    (81.2, 15.3),
    (81.3, 11.6),
    (79.8, 8.2),
    (76.9, 5.8),
    (73.3, 4.7),
    (51.3, 4.8),
    (51.3, 0.0),
    (9.7, 0.0),
];

/// Nave: top layer of the walls, first roof layer, ridge layer (layers above the floor).
const NAVE_WALL: i32 = 20;
const NAVE_EAVE: i32 = 21;
const NAVE_RIDGE: i32 = 41;
/// Choir: the same, the ridge at 38 m.
const CHOIR_WALL: i32 = 19;
const CHOIR_EAVE: i32 = 20;
const CHOIR_RIDGE: i32 = 37;
/// First choir column; the nave roof ends in gable walls at `GABLE_W` (tower side) and `GABLE_E`.
const CHOIR_X: i32 = 51;
const GABLE_W: i32 = 16;
const GABLE_E: i32 = 50;

/// Tower rectangle (cells): 16 x 16 in the south-west corner; the unfinished north tower stump 16 x 10 beside it.
const TOWER_X1: i32 = 15;
const TOWER_Z0: i32 = 10;
const TOWER_Z1: i32 = 25;
const STUMP_Z1: i32 = 9;
/// Top layer of the stump: level with the nave eave, so it reads as a broken-off base.
const STUMP_TOP: i32 = 20;
/// Tower layers: shaft top, gallery floor (top of the belfry), top of the drum, first spire layer, spire cap, finial.
const SHAFT_TOP: i32 = 30;
const GALLERY: i32 = 44;
const DRUM_TOP: i32 = 51;
const SPIRE_BASE: i32 = 52;
const SPIRE_TOP: i32 = 61;
const FINIAL_TOP: i32 = 64;
/// Tower centre in cell-corner coordinates.
const TOWER_C: P = (8.0, 18.0);

/// Model layer of height `h` above the floor.
fn y(h: i32) -> i32 {
    G + h
}

fn hash(x: i32, y: i32, z: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(73_856_093)
        ^ (y as u32).wrapping_mul(19_349_663)
        ^ (z as u32).wrapping_mul(83_492_791);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^ (h >> 15)
}

/// Wall stone: grey stone bricks with large, sparse patches of darker soot (deepslate) and andesite, a little more
/// soot higher up. The patches are 5 m blocks, so they survive the turn as soft stains, not speckle.
fn stone(x: i32, h: i32, z: i32) -> Block {
    match (hash(x / 5, h / 5, z / 5) % 100) as i32 - h / 12 {
        i32::MIN..=7 => DEEPSLATE_BRICKS,
        8..=21 => ANDESITE,
        _ => STONE_BRICKS,
    }
}

fn seg_dist(p: P, a: P, b: P) -> f64 {
    let (dx, dz) = (b.0 - a.0, b.1 - a.1);
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dz) / (dx * dx + dz * dz)).clamp(0.0, 1.0);
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dz)
}

/// Distance to the nearest outline edge among `edges`, and which edge it is.
fn nearest(p: P, edges: std::ops::Range<usize>) -> (f64, usize) {
    let mut best = (f64::MAX, 0);
    for i in edges {
        let d = seg_dist(p, OUTLINE[i], OUTLINE[(i + 1) % OUTLINE.len()]);
        if d < best.0 {
            best = (d, i);
        }
    }
    best
}

fn inside(p: P) -> bool {
    let mut odd = false;
    for i in 0..OUTLINE.len() {
        let (a, b) = (OUTLINE[i], OUTLINE[(i + 1) % OUTLINE.len()]);
        if (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0 {
            odd = !odd;
        }
    }
    odd
}

/// Buttress stations and window centres along outline edge `i` (points on the edge) and the lancet half width.
fn edge_features(i: usize) -> (Vec<P>, Vec<P>, f64) {
    let row = |z: f64, xs: &[f64]| xs.iter().map(|&x| (x, z)).collect::<Vec<P>>();
    let (a, b) = (OUTLINE[i], OUTLINE[(i + 1) % OUTLINE.len()]);
    match i {
        // Nave south and north walls: four bays.
        2 => (
            row(25.7, &[17.0, 26.0, 35.0, 44.0, 51.0]),
            row(25.7, &[21.5, 30.5, 39.5, 47.5]),
            1.5,
        ),
        14 => (
            row(0.0, &[17.0, 26.0, 35.0, 44.0, 51.0]),
            row(0.0, &[21.5, 30.5, 39.5, 47.5]),
            1.5,
        ),
        // Choir sides: three bays.
        4 => (
            row(22.0, &[52.0, 59.0, 66.0, 73.0]),
            row(22.0, &[55.5, 62.5, 69.5]),
            1.5,
        ),
        12 => (
            row(4.8, &[52.0, 59.0, 66.0, 73.0]),
            row(4.8, &[55.5, 62.5, 69.5]),
            1.5,
        ),
        // The nave's end walls beside the choir: a buttress at each end.
        3 | 13 => (vec![a, b], vec![], 0.0),
        // Apse: a buttress at every corner, a lancet in every face.
        5..=11 => (
            vec![a, b],
            vec![((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0)],
            1.0,
        ),
        _ => (vec![], vec![], 0.0),
    }
}

/// Position along edge `i`, from its first vertex, of the foot of point `p`.
fn along(i: usize, p: P) -> f64 {
    let (a, b) = (OUTLINE[i], OUTLINE[(i + 1) % OUTLINE.len()]);
    ((p.0 - a.0) * (b.0 - a.0) + (p.1 - a.1) * (b.1 - a.1)) / (b.0 - a.0).hypot(b.1 - a.1)
}

/// The axis direction from outline edge `i` toward the inside (the inside is on the left of the walk, z south).
fn inward(i: usize) -> Dir {
    let (a, b) = (OUTLINE[i], OUTLINE[(i + 1) % OUTLINE.len()]);
    let (nx, nz) = (b.1 - a.1, a.0 - b.0);
    if nx.abs() >= nz.abs() {
        if nx > 0.0 {
            Dir::E
        } else {
            Dir::W
        }
    } else if nz > 0.0 {
        Dir::S
    } else {
        Dir::N
    }
}

/// A roof surface given as the top layer per column: a smooth dark shell of full tiles two thick down to the lower
/// neighbours (or to `base` on the rim), tile stairs only along the eave when `eave_stairs`. Columns for which
/// `stone_below` holds are gable wall stone below the tile skin.
fn roof(
    g: &mut Grid,
    tops: &HashMap<(i32, i32), i32>,
    base: i32,
    eave_stairs: bool,
    stone_below: &dyn Fn(i32) -> bool,
) {
    for (&(x, z), &t) in tops {
        let nb: Vec<(Dir, Option<i32>)> = Dir::ALL
            .iter()
            .map(|d| {
                let (dx, dz) = d.step();
                (*d, tops.get(&(x + dx, z + dz)).copied())
            })
            .collect();
        let lo = if nb.iter().any(|(_, n)| n.is_none()) {
            base
        } else {
            nb.iter()
                .filter_map(|(_, n)| *n)
                .min()
                .unwrap_or(t)
                .min(t - 1)
                .max(base)
        };
        let up = nb
            .iter()
            .filter_map(|(d, n)| n.map(|n| (*d, n - t)))
            .filter(|(_, diff)| *diff >= 1)
            .max_by_key(|(_, diff)| *diff);
        for h in lo..=t {
            let part = if stone_below(x) && h <= t - 2 {
                b(stone(x, h, z))
            } else if let (true, true, Some((d, _))) = (eave_stairs, h == t && t <= base, up) {
                stair(DEEPSLATE_TILE_STAIRS, d)
            } else {
                b(DEEPSLATE_TILES)
            };
            g.set(x, y(h), z, part);
        }
    }
}

/// Foundation, floor, walls, buttresses, lancets and ceilings of the nave and choir (x from `GABLE_W`).
fn hall(g: &mut Grid) {
    for x in 0..82 {
        for z in 0..26 {
            let c = (f64::from(x) + 0.5, f64::from(z) + 0.5);
            if !inside(c) {
                continue;
            }
            g.set(x, 0, z, b(COBBLESTONE));
            g.set(x, 1, z, b(POLISHED_ANDESITE));
            if x < GABLE_W {
                continue;
            }
            let (wall_top, eave) = if x >= CHOIR_X {
                (CHOIR_WALL, CHOIR_EAVE)
            } else {
                (NAVE_WALL, NAVE_EAVE)
            };
            let (d, e) = nearest(c, 0..OUTLINE.len());
            let (stations, wins, whw) = edge_features(e);
            let s = along(e, c);
            if d < 2.0 {
                // Buttress at a station, in two steps with a stair cap against the wall.
                if stations.iter().any(|&p| (s - along(e, p)).abs() < 1.0) {
                    let top = if d < 1.0 { wall_top - 9 } else { wall_top - 3 };
                    for h in 0..top {
                        let blk = if h < 2 { ANDESITE } else { stone(x, h, z) };
                        g.set(x, y(h), z, b(blk));
                    }
                    g.set(x, y(top), z, stair(STONE_BRICK_STAIRS, inward(e)));
                }
                continue;
            }
            g.set(x, y(eave), z, b(STONE_BRICKS));
            if d >= 4.0 {
                continue;
            }
            // Wall two thick; lancets 13 m tall with a narrow pointed head, glass in the inner layer.
            let top_win = wall_top - 3;
            for h in 0..=wall_top {
                let in_window = (6..=top_win).contains(&h)
                    && wins.iter().any(|&p| {
                        (s - along(e, p)).abs() < if h <= top_win - 3 { whw } else { 0.6 }
                    });
                let part = if in_window {
                    if d < 3.0 {
                        continue; // the outer layer stays open: a reveal
                    }
                    Part::Joined(GLASS_PANE)
                } else if h < 2 {
                    b(ANDESITE)
                } else if h == wall_top || (h == 12 && d < 3.0) {
                    b(POLISHED_ANDESITE)
                } else {
                    b(stone(x, h, z))
                };
                g.set(x, y(h), z, part);
            }
        }
    }
}

/// The nave roof (gable along x, ridge 42 m) with its gable walls, and the choir roof with the apse hip.
fn roofs(g: &mut Grid) {
    let mut nave = HashMap::new();
    let slope = f64::from(NAVE_RIDGE - NAVE_EAVE) / 11.3;
    for x in GABLE_W..=GABLE_E {
        for z in 0..26 {
            let zc = f64::from(z) + 0.5;
            let dz = zc.min(25.7 - zc);
            if dz >= 1.5 {
                nave.insert(
                    (x, z),
                    (NAVE_EAVE + ((dz - 1.0) * slope).round() as i32).min(NAVE_RIDGE),
                );
            }
        }
    }
    roof(g, &nave, NAVE_EAVE, true, &|x| x == GABLE_W || x == GABLE_E);
    // The east gable also closes the nave over the choir mouth.
    for z in 0..26 {
        if inside((f64::from(GABLE_E) + 0.5, f64::from(z) + 0.5)) {
            for h in 0..NAVE_EAVE {
                if g.get(GABLE_E, y(h), z).is_none() {
                    g.set(GABLE_E, y(h), z, b(stone(GABLE_E, h, z)));
                }
            }
        }
    }
    let mut choir = HashMap::new();
    let slope = f64::from(CHOIR_RIDGE - CHOIR_EAVE) / 7.5;
    for x in CHOIR_X..82 {
        for z in 0..26 {
            let c = (f64::from(x) + 0.5, f64::from(z) + 0.5);
            if inside(c) {
                let (d, _) = nearest(c, 4..13);
                if d >= 1.5 {
                    choir.insert(
                        (x, z),
                        (CHOIR_EAVE + ((d - 1.0) * slope).round() as i32).min(CHOIR_RIDGE),
                    );
                }
            }
        }
    }
    roof(g, &choir, CHOIR_EAVE, true, &|_| false);
}

/// Distance in an octagon (flat sides on the axes) from the tower centre.
fn octagon(x: i32, z: i32) -> f64 {
    let (dx, dz) = (
        (f64::from(x) + 0.5 - TOWER_C.0).abs(),
        (f64::from(z) + 0.5 - TOWER_C.1).abs(),
    );
    dx.max(dz).max((dx + dz) * std::f64::consts::FRAC_1_SQRT_2)
}

/// For a cell of the rectangle `x0..=x1`, `z0..=z1`: its depth below the nearest face (0 on the face), the face
/// (0 west, 1 north, 2 east, 3 south) and the position along that face.
fn side(x: i32, z: i32, x0: i32, x1: i32, z0: i32, z1: i32) -> (i32, u8, i32) {
    let d = [(x - x0, 0u8), (z - z0, 1), (x1 - x, 2), (z1 - z, 3)];
    let &(k, f) = d.iter().min_by_key(|(k, _)| *k).unwrap_or(&(0, 0));
    (k, f, if f % 2 == 0 { z - z0 } else { x - x0 })
}

/// A lancet on the tower shaft: two cells wide, 15 m tall, two to a face (west and south faces only).
fn tower_lancet(f: u8, p: i32, h: i32) -> bool {
    (f == 0 || f == 3) && ((2..=3).contains(&p) || (12..=13).contains(&p)) && (8..=22).contains(&h)
}

/// The south-west tower: 16 m shaft with lancets, west portal and clocks, 12 m belfry, gallery, turrets, drum, spire.
fn tower(g: &mut Grid) {
    let x1 = TOWER_X1;
    for x in 0..=x1 {
        for z in TOWER_Z0..=TOWER_Z1 {
            let (k, f, p) = side(x, z, 0, x1, TOWER_Z0, TOWER_Z1);
            let flank = (1..=14).contains(&p);
            // Shaft: 3 m walls (hollow inside), plinth, string course, ledge on top.
            for h in 0..=SHAFT_TOP {
                if k >= 3 && h < SHAFT_TOP {
                    continue;
                }
                let lancet = flank && tower_lancet(f, p, h);
                let portal = flank && f == 0 && (6..=9).contains(&p) && (1..=8).contains(&h);
                let arch = flank && f == 0 && (7..=8).contains(&p) && (9..=10).contains(&h);
                let part = if k == 0 && (lancet || portal || arch) {
                    continue; // recess
                } else if k == 1 && lancet && h >= 12 {
                    Part::Joined(GLASS_PANE)
                } else if k == 1 && portal {
                    b(DARK_OAK_PLANKS)
                } else if h == SHAFT_TOP && k == 0 {
                    Part::Slab(POLISHED_ANDESITE, false)
                } else if h < 2 || (h == 14 && k == 0) {
                    b(ANDESITE)
                } else if h == SHAFT_TOP {
                    b(POLISHED_ANDESITE)
                } else {
                    b(stone(x, h, z))
                };
                g.set(x, y(h), z, part);
            }
            // Belfry: 12 m square, 2 m walls, a louvred opening on every face.
            let (kb, fb, pb) = side(x, z, 2, x1 - 2, TOWER_Z0 + 2, TOWER_Z1 - 2);
            if (2..=3).contains(&k) {
                for h in SHAFT_TOP + 1..GALLERY {
                    // Clock faces (west and south) sit on the belfry wall above the balcony, between two narrow openings.
                    let clock_face = fb == 0 || fb == 3;
                    let dot = (f64::from(pb) - 5.5).hypot(f64::from(h) - 37.0);
                    let open = if clock_face {
                        [1, 2, 9, 10].contains(&pb)
                    } else {
                        (4..=7).contains(&pb)
                    } && (34..=41).contains(&h);
                    let part = match (open, kb) {
                        (true, 0) => continue,
                        (true, _) => Part::Joined(IRON_BARS),
                        _ if clock_face && kb == 0 && dot < 3.0 => b(if dot < 2.2 {
                            WHITE_TERRACOTTA
                        } else {
                            GOLD_BLOCK
                        }),
                        _ => b(stone(x, h, z)),
                    };
                    g.set(x, y(h), z, part);
                }
            }
            // Gallery on a 14 m ring: floor and corbels.
            if k >= 1 {
                g.set(x, y(GALLERY), z, b(POLISHED_ANDESITE));
            }
            if k == 1 {
                let dir = [Dir::E, Dir::S, Dir::W, Dir::N][usize::from(f)];
                g.set(x, y(GALLERY - 1), z, hung(ANDESITE_STAIRS, dir));
            }
        }
    }
    gallery(g);
}

/// Parapet, four corner turrets, the octagonal drum with louvred openings, the spire and its finial.
fn gallery(g: &mut Grid) {
    let (x1, z0, z1) = (TOWER_X1, TOWER_Z0, TOWER_Z1);
    let turret = |x: i32, z: i32| (x <= 3 || x >= x1 - 3) && (z <= z0 + 3 || z >= z1 - 3);
    for x in 1..x1 {
        for z in z0 + 1..z1 {
            if (x == 1 || x == x1 - 1 || z == z0 + 1 || z == z1 - 1) && !turret(x, z) {
                g.set(x, y(GALLERY + 1), z, Part::Joined(STONE_BRICK_WALL));
                g.set(x, y(GALLERY + 2), z, Part::Joined(STONE_BRICK_WALL));
            }
        }
    }
    // Turrets: 3 x 3 stone shafts, a small tiled pyramid and a post.
    for &(cx, cz) in &[(2, z0 + 2), (x1 - 2, z0 + 2), (2, z1 - 2), (x1 - 2, z1 - 2)] {
        let mut tops = HashMap::new();
        for dx in -1..=1 {
            for dz in -1..=1 {
                for h in GALLERY + 1..=GALLERY + 7 {
                    g.set(cx + dx, y(h), cz + dz, b(stone(cx + dx, h, cz + dz)));
                }
                tops.insert(
                    (cx + dx, cz + dz),
                    GALLERY + 8 + i32::from(dx == 0 && dz == 0),
                );
            }
        }
        roof(g, &tops, GALLERY + 8, false, &|_| false);
        g.set(cx, y(GALLERY + 9), cz, Part::Joined(DEEPSLATE_TILE_WALL));
        g.set(cx, y(GALLERY + 10), cz, Part::Joined(DEEPSLATE_TILE_WALL));
    }
    // Drum: octagon with 1.5 m walls and bars in the openings, closed on top; the spire roof starts above it.
    let mut spire = HashMap::new();
    for x in 0..=x1 {
        for z in z0..=z1 {
            let r = octagon(x, z);
            if r <= 5.7 {
                let (dx, dz) = (
                    f64::from(x) + 0.5 - TOWER_C.0,
                    f64::from(z) + 0.5 - TOWER_C.1,
                );
                let opening = (dx.abs() < 1.1 || dz.abs() < 1.1) && dx.abs().max(dz.abs()) > 3.0;
                for h in GALLERY + 1..=DRUM_TOP {
                    if r < 4.2 && h < DRUM_TOP {
                        continue;
                    }
                    let part = if opening && (GALLERY + 3..=GALLERY + 6).contains(&h) {
                        Part::Joined(IRON_BARS)
                    } else {
                        b(stone(x, h, z))
                    };
                    g.set(x, y(h), z, part);
                }
            }
            if r <= 6.3 {
                spire.insert(
                    (x, z),
                    (SPIRE_BASE + ((6.3 - r) * 1.75).round() as i32).min(SPIRE_TOP),
                );
            }
        }
    }
    roof(g, &spire, SPIRE_BASE, false, &|_| false);
    // Finial on the top tile: gilt ball, chain, gilt ball.
    g.set(8, y(SPIRE_TOP + 1), 18, b(GOLD_BLOCK));
    g.set(8, y(SPIRE_TOP + 2), 18, b(CHAIN_Y));
    g.set(8, y(FINIAL_TOP), 18, b(GOLD_BLOCK));
}

/// The unfinished north tower: a low stump (the nave eave height) with lancets and a flat stone cap, no roof.
fn stump(g: &mut Grid) {
    let x1 = TOWER_X1;
    for x in 0..=x1 {
        for z in 0..=STUMP_Z1 {
            let (k, f, p) = side(x, z, 0, x1, 0, STUMP_Z1);
            for h in 0..=STUMP_TOP {
                if k >= 2 && h < STUMP_TOP {
                    continue;
                }
                let lancet = (f == 0 && [2, 3, 6, 7].contains(&p)
                    || f == 1 && [3, 4, 11, 12].contains(&p))
                    && (6..=15).contains(&h);
                let part = if k == 0 && lancet {
                    continue;
                } else if k == 1 && lancet && h >= 9 {
                    Part::Joined(GLASS_PANE)
                } else if h < 2 {
                    b(ANDESITE)
                } else if h == STUMP_TOP {
                    Part::Slab(POLISHED_ANDESITE, false)
                } else {
                    b(stone(x, h, z))
                };
                g.set(x, y(h), z, part);
            }
        }
    }
}

fn square() -> Grid {
    let mut g = Grid::default();
    hall(&mut g);
    roofs(&mut g);
    tower(&mut g);
    stump(&mut g);
    g
}

fn turned() -> (Grid, (f64, f64)) {
    turn(&square(), TURN_DEG, PIVOT)
}

pub fn build() -> PalettizedSchematic {
    let (g, anchor) = turned();
    debug_assert_eq!(
        anchor,
        (ANCHOR_X, ANCHOR_Z),
        "turn pivot landed elsewhere: update ANCHOR_X/Z"
    );
    finish(&g)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchor_matches_turn() {
        let (g, (ax, az)) = turned();
        let (mut xmax, mut zmax, mut ymax) = (0, 0, 0);
        for &(x, y, z) in g.cells.keys() {
            xmax = xmax.max(x);
            zmax = zmax.max(z);
            ymax = ymax.max(y);
        }
        eprintln!(
            "BISERICA anchor {ax} {az} size {xmax} {zmax} top {ymax} cells {}",
            g.cells.len()
        );
        assert_eq!((ANCHOR_X, ANCHOR_Z), (ax, az));
        assert_eq!(HEIGHT, ymax + 1 - GROUND_Y);
    }
}
