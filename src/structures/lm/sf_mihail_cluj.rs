//! St Michael's Church (Cluj-Napoca, Q923595) on Piata Unirii at one block per metre, x east, y up, z south.
//! Gothic hall church (14th-15th c.) with a neo-Gothic tower (1837-1862).
//!
//! Real size: about 70 m long overall (nave c. 50 m, apse c. 20 x 10 m), 24 m wide nave, three aisles of equal
//! height with walls c. 20 m, tower 76 m (80 m with the gilded cross), the tallest in Transylvania (en.wikipedia
//! "St. Michael's Church, Cluj-Napoca"; ro.wikipedia "Biserica Sfantul Mihail din Cluj-Napoca"; welcometoromania.ro
//! gives wall height 20 m). The model keeps to the mapped outline (OSM relation 12141980, c. 72 x 45 m with the tower
//! and buttresses; its tag height=25 is not the ridge: the walls here are 20 m and the ridge 34 m).
//! Parts: the hall (29 m wide over the walls) with stepped buttresses, tall lancets and a single steep tiled
//! roof, its west gable with the portal and the great window, the narrower chancel with its five-faced apse and
//! lower roof, and the north tower: square shaft with lancets, clocks and a portal, belfry with louvred openings,
//! gables, four corner pinnacles, an octagonal lantern, a steep stone spire and the gilt cross.
//! Built square in its own frame (long axis along +x, apse at the east end, tower on the north side), then turned
//! onto the outline's bearing. The Matthias Corvinus statue group in front is not part of it.

use super::kit::*;
use std::collections::HashMap;

/// Point on the ground the model anchor is pinned to: the centroid of the outline (OSM relation 12141980).
pub const LAT: f64 = 46.7699589;
pub const LON: f64 = 23.5895880;
/// OSM elements the model replaces besides those tagged `wikidata=Q923595`: none (the church is one relation).
pub const OSM_IDS: &[(&str, u64)] = &[];
/// Model XZ that lands on (`LAT`, `LON`) (the turn pivot, checked by the test).
pub const ANCHOR_X: f64 = 40.0;
pub const ANCHOR_Z: f64 = 29.0;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 2;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides (none else is mapped here).
pub const SUPPRESS_HALF_X: f64 = 2.0;
pub const SUPPRESS_HALF_Z: f64 = 2.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 40;
pub const HEIGHT: i32 = 80;

/// Bearing (degrees clockwise from east toward south) of the model's +x axis: the long axis of the outline
/// (walls of the hall run -13 deg, the apse points east-north-east).
const TURN_DEG: f64 = -13.5;
/// The outline centroid in the square frame, where the turn is pivoted.
const PIVOT: (f64, f64) = (37.07, 26.67);
/// Foundation layers below the ground layer; the top one is the floor.
const G: i32 = 2;

type P = (f64, f64);

/// The hall, chancel and apse wall lines in the square frame (x, z corner coordinates, m), the west side first.
const HALL: [P; 15] = [
    (3.0, 14.0),
    (3.0, 43.0),
    (46.6, 43.0),
    (55.0, 41.0),
    (57.1, 38.8),
    (58.2, 36.2),
    (65.5, 36.2),
    (68.8, 34.3),
    (70.3, 30.3),
    (69.3, 26.5),
    (65.8, 24.4),
    (59.0, 24.4),
    (55.5, 17.7),
    (50.4, 17.7),
    (47.4, 14.0),
];
/// Top wall layer of each edge: the hall 20 m, the chancel and apse 17 m.
const EDGE_TOP: [i32; 15] = [20, 20, 20, 17, 17, 17, 17, 17, 17, 17, 17, 17, 20, 20, 20];
/// Roof: ridge layer over the hall, and rise per metre of run (about 42 deg).
const RIDGE: i32 = 34;
const SLOPE: f64 = 0.95;
/// Buttress spacing along a wall, window bays.
const BAY: f64 = 8.8;

/// Tower: cell ranges of the 13 x 13 m shaft (north of the hall, centre cell 36, 7) and its layers.
const T_X0: i32 = 30;
const T_X1: i32 = 42;
const T_Z0: i32 = 1;
const T_Z1: i32 = 13;
const TC: P = (36.5, 7.5);
/// Shaft top (the belfry floor), gallery floor, lantern top, last spire layer, top of the cross.
const SHAFT_TOP: i32 = 35;
const GALLERY: i32 = 45;
/// Octagonal stage (r 4.4) from the gallery up, its cornice layer, then the spire (r 3.9 at the foot, to a point).
const STAGE_TOP: i32 = 53;
const SPIRE_TOP: i32 = 75;
const CROSS_TOP: i32 = 79;

/// Height of the clock-face centres above the floor.
const CLOCK_H: f64 = 29.0;

/// One cell of a clock dial (dx across, dy up from its centre): wide gold rim, black face, and gold hands.
fn clock_face(dx: f64, dy: f64, r: f64) -> Part {
    let hand_v = dx.abs() < 0.9 && (-0.5..1.9).contains(&dy);
    let hand_h = dy.abs() < 0.9 && (-0.5..1.5).contains(&dx);
    if r > 2.6 || hand_v || hand_h {
        b(GOLD_BLOCK)
    } else {
        b(BLACK_CONCRETE)
    }
}

/// Model layer of height `h` above the floor.
fn y(h: i32) -> i32 {
    G + h
}

/// Light grey-beige stone: one wall block, with a warmer sandstone course every tenth layer (same on every column).
fn stone(_x: i32, h: i32, _z: i32) -> Block {
    if h % 10 == 9 {
        SMOOTH_SANDSTONE
    } else {
        POLISHED_DIORITE
    }
}

/// Roof tiles: red-brown brick in one plane colour.
fn tile(_x: i32, _h: i32, _z: i32) -> Block {
    BRICK
}

fn seg_dist(p: P, a: P, b: P) -> f64 {
    let (dx, dz) = (b.0 - a.0, b.1 - a.1);
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dz) / (dx * dx + dz * dz)).clamp(0.0, 1.0);
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dz)
}

fn edge(i: usize) -> (P, P) {
    (HALL[i], HALL[(i + 1) % HALL.len()])
}

fn len(i: usize) -> f64 {
    let (a, b) = edge(i);
    (b.0 - a.0).hypot(b.1 - a.1)
}

/// Distance to the nearest wall line, and which edge it is.
fn nearest(p: P) -> (f64, usize) {
    let mut best = (f64::MAX, 0);
    for i in 0..HALL.len() {
        let (a, b) = edge(i);
        let d = seg_dist(p, a, b);
        if d < best.0 {
            best = (d, i);
        }
    }
    best
}

fn inside(p: P) -> bool {
    let mut odd = false;
    for i in 0..HALL.len() {
        let (a, b) = edge(i);
        if (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0 {
            odd = !odd;
        }
    }
    odd
}

/// Position along edge `i` (m from its first vertex) of the foot of `p`, kept on the edge.
fn along(i: usize, p: P) -> f64 {
    let (a, b) = edge(i);
    let l = len(i);
    (((p.0 - a.0) * (b.0 - a.0) + (p.1 - a.1) * (b.1 - a.1)) / l).clamp(0.0, l)
}

/// The axis direction from edge `i` toward the inside (the inside is on the left of the walk, z south).
fn inward(i: usize) -> Dir {
    let (a, b) = edge(i);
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

/// Number of bays along edge `i` (three on the west front, so the portal takes the middle one).
fn bays(i: usize) -> usize {
    if i == 0 {
        3
    } else {
        ((len(i) / BAY).round() as usize).max(1)
    }
}

/// Half width of a lancet in its top rows: a 1-cell point, then a narrower row, then the full width.
fn lancet_hw(h: i32, top: i32, hw: f64) -> f64 {
    match top - h {
        0 => 0.6,
        1 => hw.min(1.1),
        _ => hw,
    }
}

/// Whether `s` (position along a wall) is in a lancet of an edge: windows at bay centres, none on short faces.
fn in_window(e: usize, s: f64, h: i32) -> bool {
    let l = len(e);
    if l < 3.5 {
        return false;
    }
    let n = bays(e);
    let top = EDGE_TOP[e] - 4;
    let (bottom, hw) = (
        if EDGE_TOP[e] > 17 { 5 } else { 4 },
        if l < 6.0 { 1.0 } else { 1.5 },
    );
    (bottom..=top).contains(&h)
        && (0..n).any(|k| {
            let centre = (k as f64 + 0.5) * l / n as f64;
            !(e == 0 && k == 1) && (s - centre).abs() < lancet_hw(h, top, hw)
        })
}

/// Inside the block of cells the tower stands on (and its buttress stubs), where the hall adds nothing.
fn in_tower(x: i32, z: i32) -> bool {
    (T_X0 - 1..=T_X1 + 1).contains(&x) && (T_Z0 - 1..=T_Z1).contains(&z)
}

/// Foundation, floor, walls, buttresses and windows of the hall, chancel and apse.
fn hall(g: &mut Grid) {
    for x in 0..76 {
        for z in 0..48 {
            let c = (f64::from(x) + 0.5, f64::from(z) + 0.5);
            let (d, e) = nearest(c);
            if inside(c) {
                g.set(x, 0, z, b(COBBLESTONE));
                g.set(
                    x,
                    1,
                    z,
                    b(if (x + z) % 7 == 0 {
                        STONE_BRICKS
                    } else {
                        SMOOTH_STONE
                    }),
                );
                if d < 2.0 {
                    wall_cell(g, x, z, d, e, along(e, c));
                }
            } else if d < 1.75 && !in_tower(x, z) {
                let s = along(e, c);
                let l = len(e);
                let n = bays(e);
                if (0..=n).any(|k| (s - l * k as f64 / n as f64).abs() < 0.85) {
                    buttress(g, x, z, d, e);
                }
            }
        }
    }
}

/// One two-thick wall column (d = distance to the wall line, outer layer d < 1): plinth, courses, lancets, cornice.
fn wall_cell(g: &mut Grid, x: i32, z: i32, d: f64, e: usize, s: f64) {
    let top = EDGE_TOP[e];
    for h in 0..=top {
        let part = if in_window(e, s, h) {
            if d < 1.0 {
                continue; // reveal
            }
            Part::Joined(GLASS_PANE)
        } else if h < 2 {
            b(SMOOTH_STONE)
        } else if h == top {
            if d < 1.0 {
                Part::Slab(SMOOTH_STONE_SLAB, false)
            } else {
                b(SMOOTH_STONE)
            }
        } else if d < 1.0 && (h == 4 || h == top - 1) {
            b(SMOOTH_STONE)
        } else {
            b(stone(x, h, z))
        };
        g.set(x, y(h), z, part);
    }
}

/// A buttress cell outside the wall: tall against the wall, lower out front, stair caps leaning on the wall.
fn buttress(g: &mut Grid, x: i32, z: i32, d: f64, e: usize) {
    let top = EDGE_TOP[e] - if d < 0.9 { 3 } else { 9 };
    g.set(x, 0, z, b(COBBLESTONE));
    g.set(x, 1, z, b(SMOOTH_STONE));
    for h in 0..top {
        g.set(
            x,
            y(h),
            z,
            b(if h < 2 { SMOOTH_STONE } else { stone(x, h, z) }),
        );
    }
    g.set(x, y(top), z, stair(STONE_BRICK_STAIRS, inward(e)));
}

/// A roof surface given as the surface height in half metres per column: a shell of full tiles below the
/// surface (down to the lower neighbours, or to `base` on the rim) plus a bottom slab on odd half steps.
/// Gable columns are stone. Full blocks and slabs only, so a turned roof stays clean.
fn roof(
    g: &mut Grid,
    tops: &HashMap<(i32, i32), i32>,
    base: &HashMap<(i32, i32), i32>,
    gable: &dyn Fn(i32, i32) -> bool,
) {
    for (&(x, z), &s2) in tops {
        let t = s2.div_euclid(2);
        let nb: Vec<Option<i32>> = Dir::ALL
            .iter()
            .map(|d| {
                let (dx, dz) = d.step();
                tops.get(&(x + dx, z + dz)).map(|n| n.div_euclid(2))
            })
            .collect();
        let bs = base[&(x, z)];
        let lo = if nb.iter().any(Option::is_none) {
            bs
        } else {
            nb.iter()
                .flatten()
                .copied()
                .min()
                .unwrap_or(t)
                .min(t - 1)
                .max(bs)
        };
        let gab = gable(x, z);
        for h in lo..=t {
            let part = if gab {
                b(stone(x, h, z))
            } else {
                b(tile(x, h, z))
            };
            g.set(x, y(h), z, part);
        }
        if s2 % 2 != 0 {
            let part = if gab {
                Part::Slab(STONE_BRICK_SLAB, false)
            } else {
                Part::Slab(BRICK_SLAB, false)
            };
            g.set(x, y(t + 1), z, part);
        }
    }
}

/// The single hall roof with hipped east end, lower over the chancel and apse: the top of each column is the
/// lowest of `wall top + 1 + slope * distance` over the wall lines (the west front stays a gable).
#[allow(clippy::needless_range_loop)]
fn roofs(g: &mut Grid) {
    let mut tops = HashMap::new();
    let mut base = HashMap::new();
    for x in 0..76 {
        for z in 0..48 {
            let c = (f64::from(x) + 0.5, f64::from(z) + 0.5);
            if !inside(c) {
                continue;
            }
            let mut t = f64::from(RIDGE);
            for i in 1..HALL.len() {
                let (a, bb) = edge(i);
                t = t.min(f64::from(EDGE_TOP[i] + 1) + SLOPE * seg_dist(c, a, bb));
            }
            let (_, e) = nearest(c);
            let s2 = (t * 2.0).round() as i32;
            tops.insert((x, z), s2);
            base.insert((x, z), (EDGE_TOP[e] + 1).min(s2.div_euclid(2)));
        }
    }
    let gable = |x: i32, z: i32| {
        let (a, bb) = edge(0);
        seg_dist((f64::from(x) + 0.5, f64::from(z) + 0.5), a, bb) < 2.0
    };
    roof(g, &tops, &base, &gable);
}

/// West front: pointed portal in the middle bay and the great lancet window in the gable above it.
fn west_front(g: &mut Grid) {
    let zc = (HALL[0].1 + HALL[1].1) / 2.0;
    for x in 3..5 {
        for z in 0..48 {
            let dz = (f64::from(z) + 0.5 - zc).abs();
            // Portal: 5 m wide, 9 m tall, narrowing in the top rows; doors in the inner layer.
            for h in 1..=9 {
                let hw = if h == 9 {
                    0.6
                } else if h == 8 {
                    1.6
                } else {
                    2.5
                };
                if dz < hw {
                    if x == 3 {
                        g.clear(x, y(h), z);
                    } else if h <= 6 {
                        g.set(x, y(h), z, b(DARK_OAK_PLANKS));
                    } else {
                        g.set(x, y(h), z, Part::Joined(GLASS_PANE));
                    }
                }
            }
            // Great window: 4 m wide from 13 m up to the pointed head at 28 m.
            for h in 13..=28 {
                let hw = if h == 28 {
                    0.6
                } else if h == 27 {
                    1.1
                } else if h == 26 {
                    1.6
                } else {
                    2.1
                };
                if dz < hw {
                    if x == 3 {
                        g.clear(x, y(h), z);
                    } else {
                        g.set(x, y(h), z, Part::Joined(GLASS_PANE));
                    }
                }
            }
        }
    }
}

/// For a cell of the tower square: depth below the nearest face (0 on the face), the face (0 west, 1 north, 2 east,
/// 3 south), the position along that face from its first corner (m, cell centre) and the face length.
fn side(x: i32, z: i32) -> (i32, u8, f64, f64) {
    let d = [(x - T_X0, 0u8), (z - T_Z0, 1), (T_X1 - x, 2), (T_Z1 - z, 3)];
    let &(k, f) = d.iter().min_by_key(|(k, _)| *k).unwrap_or(&(0, 0));
    if f % 2 == 0 {
        (k, f, f64::from(z - T_Z0) + 0.5, f64::from(T_Z1 - T_Z0 + 1))
    } else {
        (k, f, f64::from(x - T_X0) + 0.5, f64::from(T_X1 - T_X0 + 1))
    }
}

/// Tower shaft, belfry and gallery: walls two thick, hollow, floors at the shaft top and the gallery.
fn tower_body(g: &mut Grid) {
    for x in T_X0..=T_X1 {
        for z in T_Z0..=T_Z1 {
            let (k, f, p, l) = side(x, z);
            g.set(x, 0, z, b(COBBLESTONE));
            g.set(x, 1, z, b(SMOOTH_STONE));
            let mid = (p - l / 2.0).abs();
            for h in 0..=GALLERY {
                if k >= 2 && h != SHAFT_TOP && h != GALLERY {
                    continue;
                }
                let part = if h == SHAFT_TOP && k == 0 {
                    Part::Slab(SMOOTH_STONE_SLAB, false)
                } else if h == SHAFT_TOP || h == GALLERY {
                    b(SMOOTH_STONE)
                } else if h < SHAFT_TOP {
                    match shaft_cell(x, z, h, k, f, p, l, mid) {
                        Some(part) => part,
                        None => continue,
                    }
                } else {
                    // Belfry: a pointed louvred opening in each face.
                    let top = 43;
                    let open = (37..=top).contains(&h) && mid < lancet_hw(h, top, 2.1);
                    match (open, k) {
                        (true, 0) => continue,
                        (true, _) => Part::Joined(IRON_BARS),
                        _ => b(stone(x, h, z)),
                    }
                };
                g.set(x, y(h), z, part);
            }
        }
    }
}

/// One shaft cell (None = recess): plinth, courses, quoins, lancets, the west portal and the clocks.
#[allow(clippy::too_many_arguments)]
fn shaft_cell(x: i32, z: i32, h: i32, k: i32, f: u8, p: f64, l: f64, mid: f64) -> Option<Part> {
    let free = f != 3; // the south face stands against the hall and its roof
    let lancet = free
        && (8..=22).contains(&h)
        && [0.27, 0.73]
            .iter()
            .any(|r| (p - l * r).abs() < lancet_hw(h, 22, 1.5));
    let portal = f == 0
        && (1..=9).contains(&h)
        && mid
            < if h == 9 {
                0.6
            } else if h == 8 {
                1.1
            } else {
                1.6
            };
    let dot = mid.hypot(f64::from(h) - CLOCK_H);
    let clock = free && k == 0 && dot < 3.6;
    Some(if k == 0 && (lancet || portal) {
        return None;
    } else if clock {
        clock_face(p - l / 2.0, f64::from(h) - CLOCK_H, dot)
    } else if k == 1 && lancet {
        Part::Joined(GLASS_PANE)
    } else if k == 1 && portal {
        if h <= 6 {
            b(DARK_OAK_PLANKS)
        } else {
            Part::Joined(GLASS_PANE)
        }
    } else if h < 2
        || (k == 0 && (h == 14 || h == 24))
        || (k == 0 && (p < 1.0 || p > l - 1.0) && h % 2 == 0)
    {
        b(SMOOTH_STONE) // plinth, string courses, quoins
    } else {
        b(stone(x, h, z))
    })
}

/// Buttress stubs at the tower corners: 2 cells wide, 1 out, up to 30 m, stair caps leaning on the shaft.
fn tower_buttresses(g: &mut Grid) {
    let mut cells: Vec<(i32, i32, Dir)> = Vec::new();
    for z in [T_Z0, T_Z0 + 1, T_Z1 - 1, T_Z1] {
        cells.push((T_X0 - 1, z, Dir::E));
        cells.push((T_X1 + 1, z, Dir::W));
    }
    for x in [T_X0, T_X0 + 1, T_X1 - 1, T_X1] {
        cells.push((x, T_Z0 - 1, Dir::S));
    }
    for (x, z, d) in cells {
        g.set(x, 0, z, b(COBBLESTONE));
        g.set(x, 1, z, b(SMOOTH_STONE));
        for h in 0..30 {
            g.set(
                x,
                y(h),
                z,
                b(if h < 2 { SMOOTH_STONE } else { stone(x, h, z) }),
            );
        }
        g.set(x, y(30), z, stair(STONE_BRICK_STAIRS, d));
    }
}

/// Gables over the four belfry faces (square frame, turned with the rest).
fn tower_gables(g: &mut Grid) {
    for x in T_X0..=T_X1 {
        for z in T_Z0..=T_Z1 {
            let (k, _, p, l) = side(x, z);
            let mid = (p - l / 2.0).abs();
            if k < 2 {
                for (i, h) in (GALLERY + 1..=GALLERY + 5).enumerate() {
                    if mid < 3.6 - i as f64 * 0.9 {
                        g.set(x, y(h), z, b(stone(x, h, z)));
                    }
                }
            }
        }
    }
}

/// World position (continuous cell coordinates) of a point of the square frame after the turn about the pivot.
fn to_world(anchor: P, u: f64, v: f64) -> P {
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    let (a, d) = (u - PIVOT.0, v - PIVOT.1);
    (anchor.0 + c * a - s * d, anchor.1 + s * a + c * d)
}

/// Square-frame point under a world point (continuous cell coordinates).
fn from_world(anchor: P, x: f64, z: f64) -> P {
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    let (a, d) = (x - anchor.0, z - anchor.1);
    (c * a + s * d + PIVOT.0, -s * a + c * d + PIVOT.1)
}

/// Pinnacles, the octagonal stage with its louvred openings, the spire and the cross, drawn straight into the
/// turned world grid around the turned tower centre so the round parts are not resampled.
fn tower_top_world(g: &mut Grid, anchor: P) {
    let (cx, cz) = to_world(anchor, TC.0, TC.1);
    // Corner pinnacles: 3 x 3 stone shaft with a slab cap, then a slim spike.
    for (u, v) in [
        (T_X0 as f64 + 1.5, T_Z0 as f64 + 1.5),
        (T_X1 as f64 - 0.5, T_Z0 as f64 + 1.5),
        (T_X0 as f64 + 1.5, T_Z1 as f64 - 0.5),
        (T_X1 as f64 - 0.5, T_Z1 as f64 - 0.5),
    ] {
        let (px, pz) = to_world(anchor, u, v);
        let (px, pz) = (px.floor() as i32, pz.floor() as i32);
        for dx in -1..=1 {
            for dz in -1..=1 {
                for h in GALLERY + 1..=GALLERY + 7 {
                    g.set(px + dx, y(h), pz + dz, b(stone(px + dx, h, pz + dz)));
                }
                g.set(
                    px + dx,
                    y(GALLERY + 8),
                    pz + dz,
                    Part::Slab(SMOOTH_STONE_SLAB, false),
                );
            }
        }
        for h in GALLERY + 8..=GALLERY + 11 {
            g.set(px, y(h), pz, b(stone(px, h, pz)));
        }
        g.set(px, y(GALLERY + 12), pz, Part::Joined(STONE_BRICK_WALL));
        g.set(px, y(GALLERY + 13), pz, Part::Joined(STONE_BRICK_WALL));
    }
    // Octagonal stage, spire: cells by the octagon distance in the tower's own frame.
    let reach = 7;
    let (ix, iz) = (cx.floor() as i32, cz.floor() as i32);
    for x in ix - reach..=ix + reach {
        for z in iz - reach..=iz + reach {
            let (u, v) = from_world(anchor, f64::from(x) + 0.5, f64::from(z) + 0.5);
            let (dx, dz) = (u - TC.0, v - TC.1);
            let r = dx
                .abs()
                .max(dz.abs())
                .max((dx.abs() + dz.abs()) * std::f64::consts::FRAC_1_SQRT_2);
            let (across, depth) = if dx.abs() > dz.abs() {
                (dz.abs(), dx.abs())
            } else {
                (dx.abs(), dz.abs())
            };
            for h in GALLERY + 1..=SPIRE_TOP {
                let part = if h <= STAGE_TOP {
                    if r > 4.4 || (r < 3.2 && h < STAGE_TOP) {
                        continue;
                    }
                    let open = (GALLERY + 3..=GALLERY + 7).contains(&h)
                        && depth > 3.2
                        && across < lancet_hw(h, GALLERY + 7, 1.0);
                    if open {
                        Part::Joined(IRON_BARS)
                    } else {
                        b(stone(x, h, z))
                    }
                } else if h == STAGE_TOP + 1 {
                    if r > 4.9 {
                        continue;
                    }
                    b(SMOOTH_STONE)
                } else {
                    // Clean octagonal steps: five radii, four or five layers each.
                    const STEPS: [f64; 5] = [3.9, 3.1, 2.3, 1.5, 0.8];
                    let k = ((h - STAGE_TOP - 2) / 4).min(4) as usize;
                    if r > STEPS[k] {
                        continue;
                    }
                    b(if (h - STAGE_TOP) % 7 == 0 {
                        SMOOTH_STONE
                    } else {
                        stone(x, h, z)
                    })
                };
                g.set(x, y(h), z, part);
            }
        }
    }
    // Gilded cross on the point.
    let (cx, cz) = (cx.floor() as i32, cz.floor() as i32);
    for h in SPIRE_TOP + 1..=CROSS_TOP {
        g.set(cx, y(h), cz, b(GOLD_BLOCK));
    }
    g.set(cx - 1, y(CROSS_TOP - 1), cz, b(GOLD_BLOCK));
    g.set(cx + 1, y(CROSS_TOP - 1), cz, b(GOLD_BLOCK));
}

fn square() -> Grid {
    let mut g = Grid::default();
    hall(&mut g);
    roofs(&mut g);
    west_front(&mut g);
    tower_body(&mut g);
    tower_buttresses(&mut g);
    tower_gables(&mut g);
    g
}

fn turned() -> (Grid, (f64, f64)) {
    let (mut g, anchor) = turn(&square(), TURN_DEG, PIVOT);
    tower_top_world(&mut g, anchor);
    (g, anchor)
}

pub fn build() -> PalettizedSchematic {
    let (g, _) = turned();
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
        let reach = g
            .cells
            .keys()
            .map(|&(x, _, z)| (f64::from(x) + 0.5 - ax).hypot(f64::from(z) + 0.5 - az))
            .fold(0.0, f64::max);
        eprintln!(
            "MIHAIL anchor {ax} {az} size {xmax} {zmax} top {ymax} reach {reach} cells {}",
            g.cells.len()
        );
        assert_eq!((ANCHOR_X, ANCHOR_Z), (ax, az));
        assert_eq!(HEIGHT, ymax + 1 - GROUND_Y);
        assert!(f64::from(REACH_M) >= reach);
    }
}
