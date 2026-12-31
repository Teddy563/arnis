//! Cetatea Râșnov (Râșnov Citadel, Rosenauer Bauernburg, Wikidata Q3656045) at one block per metre, x east, y up, z south.
//!
//! Real: the peasant fortress on the limestone hill south of Râșnov town (Brașov County). First stone works 14th c., first
//! mention 1335, restored 1955-56 and 2010 (en/ro Wikipedia, Wikidata). Stone and brick curtain walls about 5 m high (south
//! wall up to 1.5 m thick) with a timber gallery and a tile roof over the wall walk; 8 rectangular towers and one polygonal
//! tower on the main ring, an outer court on the east with two barbicans (the only way in), and inside more than 30 small
//! tile-roofed houses, the school, the priest's house, a bell tower, the ruined hilltop chapel (1650) and the deep well under
//! a little roof. OSM relation 20659881 (outer ring 255 x 111 m) and its tower, chapel and well ways; tower heights are est.
//!
//! Plan: built directly in the world frame (x east, z south, no turn) from the OSM wall ring: the ring is rasterised, and the
//! wall is the three outermost rows of cells (two of stone, one inner gallery row on posts with the tile roof over the walk).
//! Towers (stone below, plastered timber storey above, hipped tile roof) and the gate barbican sit on their OSM footprints;
//! the houses are gabled boxes along the inside of the wall with ridges parallel to it. Rock footings (y 0..13) under every
//! wall, tower and house column let the generator carry the model down the slope (placed with `on_terrain`); the court floor
//! is left to the terrain.

use super::kit::*;
use std::collections::{HashMap, HashSet, VecDeque};

/// Centroid of the OSM wall relation.
pub const LAT: f64 = 45.5905963;
pub const LON: f64 = 25.4689097;
/// OSM elements the model replaces besides those tagged `wikidata=Q3656045` (buildings, tower and wall strips in the crop).
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 1510513199),
    ("relation", 20659880),
    ("way", 1510513195),
    ("way", 1510513189),
    ("way", 1510513187),
    ("way", 1510513186),
    ("way", 1510513194),
    ("way", 1510513203),
    ("way", 1330349322),
    ("way", 270538810),
    ("way", 1510513192),
    ("way", 1510513200),
    ("way", 1510513181),
    ("way", 1510513201),
    ("way", 270538809),
    ("way", 1510513205),
    ("way", 270538808),
    ("way", 1510513190),
    ("way", 345890397),
    ("way", 1510513172),
    ("way", 1510513266),
    ("way", 1510513174),
    ("way", 1510513256),
    ("way", 1510513208),
    ("way", 1510513209),
    ("way", 345890398),
    ("way", 1510513210),
    ("way", 1510513253),
    ("way", 1510513207),
    ("way", 1510513263),
    ("way", 1510513211),
    ("way", 1510389180),
    ("way", 345890400),
    ("way", 1510513250),
    ("way", 1510513212),
    ("way", 1510513217),
    ("way", 1510513221),
    ("way", 1510513218),
    ("way", 1510513245),
    ("way", 1510513259),
    ("way", 270532746),
    ("way", 270532747),
    ("way", 1510513243),
    ("way", 1510513219),
    ("way", 270538806),
    ("way", 1510513220),
    ("way", 270538805),
    ("way", 270538804),
    ("way", 345890403),
    ("way", 1510389179),
    ("way", 1330349321),
    ("way", 270532745),
    ("way", 270538801),
    ("way", 345890399),
    ("way", 1510513234),
    ("way", 1510513222),
    ("way", 270538800),
    ("way", 1510513232),
    ("way", 1510513223),
    ("way", 1510513233),
    ("way", 1510513224),
    ("way", 270532743),
    ("way", 1510513230),
    ("way", 270532751),
    ("way", 1510513231),
    ("relation", 20659882),
    ("way", 345890401),
    ("way", 345890402),
    ("way", 1510389178),
    ("way", 1510389177),
];

/// Model cell of the anchor (world 0,0); the east/south metre frame of the ring below starts here.
pub const ANCHOR_X: f64 = 102.0;
pub const ANCHOR_Z: f64 = 60.0;
/// Model layer at ground level (layers below are rock footings dug down to the slope) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 14;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 165.0;
pub const SUPPRESS_HALF_Z: f64 = 60.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 165;
pub const HEIGHT: i32 = 16;

const OX: i32 = 102;
const OZ: i32 = 60;

const RING: [(f64, f64); 60] = [
    (-75.6, 20.6),
    (-67.0, 18.4),
    (-62.8, 15.2),
    (-58.4, 12.6),
    (-53.6, 9.7),
    (-49.3, 6.8),
    (-41.5, 4.2),
    (-36.2, 4.0),
    (-31.4, 1.9),
    (-21.7, 7.5),
    (-11.8, 13.1),
    (-4.6, 15.5),
    (9.6, 18.3),
    (27.2, 26.0),
    (36.5, 29.9),
    (40.5, 36.6),
    (46.0, 53.0),
    (47.7, 58.6),
    (68.5, 54.2),
    (86.0, 47.9),
    (109.6, 33.7),
    (130.4, 21.3),
    (155.3, 8.8),
    (161.4, 3.9),
    (161.2, -5.4),
    (155.4, -14.4),
    (150.0, -28.8),
    (141.6, -38.9),
    (135.7, -44.1),
    (120.2, -47.3),
    (83.2, -49.2),
    (59.0, -51.9),
    (51.5, -54.6),
    (46.3, -54.9),
    (38.5, -44.1),
    (30.8, -38.7),
    (24.3, -33.9),
    (20.0, -37.6),
    (15.8, -39.4),
    (7.8, -39.2),
    (-4.3, -34.6),
    (-10.4, -31.2),
    (-19.9, -29.1),
    (-35.6, -28.6),
    (-42.3, -31.3),
    (-41.9, -27.8),
    (-54.9, -26.0),
    (-62.7, -20.8),
    (-70.9, -13.6),
    (-76.1, -11.4),
    (-83.5, 0.9),
    (-89.3, 4.8),
    (-89.7, 14.4),
    (-94.1, 13.8),
    (-95.0, 20.8),
    (-92.2, 26.4),
    (-85.9, 30.2),
    (-81.8, 32.0),
    (-79.9, 25.4),
    (-74.4, 24.6),
];

/// Cell origin of a w x d footprint centred on a metre point.
fn rect(cx: f64, cz: f64, w: i32, d: i32) -> (i32, i32) {
    (
        (cx - f64::from(w) / 2.0).round() as i32 + OX,
        (cz - f64::from(d) / 2.0).round() as i32 + OZ,
    )
}

fn hash(x: i32, y: i32, z: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(73856093)
        ^ (y as u32).wrapping_mul(19349663)
        ^ (z as u32).wrapping_mul(83492791);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1e995);
    h ^ (h >> 15)
}

/// Rock under the buildings: large patches of stone, andesite and a little cobble.
fn rock(x: i32, y: i32, z: i32) -> Part {
    b(
        if hash(x.div_euclid(9), y.div_euclid(7), z.div_euclid(9)).is_multiple_of(4) {
            ANDESITE
        } else {
            SMOOTH_STONE
        },
    )
}

/// Rough limestone masonry: one block, a few big cracked patches.
fn masonry(x: i32, y: i32, z: i32) -> Part {
    b(
        if hash(x.div_euclid(6), y.div_euclid(4), z.div_euclid(6)).is_multiple_of(4) {
            CUT_SANDSTONE
        } else {
            SMOOTH_STONE
        },
    )
}

fn foot(g: &mut Grid, x: i32, z: i32) {
    for y in 0..GROUND_Y {
        g.set(x, y, z, rock(x, y, z));
    }
}

/// The 3 m wall: two stone rows and a gallery row; `top` is the layer of the wall walk floor.
const WALK: i32 = GROUND_Y + 4;

fn in_poly(px: f64, pz: f64) -> bool {
    let mut inside = false;
    let n = RING.len();
    for i in 0..n {
        let (x0, z0) = RING[i];
        let (x1, z1) = RING[(i + 1) % n];
        if (z0 > pz) != (z1 > pz) && px < x0 + (pz - z0) / (z1 - z0) * (x1 - x0) {
            inside = !inside;
        }
    }
    inside
}

/// Cells inside the ring, with their depth (rows from the outside, 0 = outermost).
fn ring_depth() -> HashMap<(i32, i32), i32> {
    let mut inside = HashSet::new();
    for x in -100..170 {
        for z in -60..65 {
            if in_poly(f64::from(x) + 0.5, f64::from(z) + 0.5) {
                inside.insert((x + OX, z + OZ));
            }
        }
    }
    let nbr = |(x, z): (i32, i32)| [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)];
    let mut depth = HashMap::new();
    let mut queue = VecDeque::new();
    for &c in &inside {
        if nbr(c).iter().any(|n| !inside.contains(n)) {
            depth.insert(c, 0);
            queue.push_back(c);
        }
    }
    while let Some(c) = queue.pop_front() {
        let d = depth[&c];
        for n in nbr(c) {
            if inside.contains(&n) && !depth.contains_key(&n) {
                depth.insert(n, d + 1);
                queue.push_back(n);
            }
        }
    }
    depth
}

fn wall(g: &mut Grid, depth: &HashMap<(i32, i32), i32>) {
    for (&(x, z), &d) in depth {
        if d > 2 {
            continue;
        }
        foot(g, x, z);
        let top = if d == 0 {
            GROUND_Y + 6
        } else if d == 1 {
            GROUND_Y + 4
        } else {
            GROUND_Y + 3
        };
        for y in GROUND_Y..=top {
            // Slits in the outer row at walk height.
            if d == 0 && y == GROUND_Y + 5 && (x + z).rem_euclid(5) == 0 {
                continue;
            }
            g.set(x, y, z, masonry(x, y, z));
        }
        match d {
            0 => {
                g.set(x, GROUND_Y + 7, z, b(BRICK));
                g.set(x, GROUND_Y + 8, z, Part::Slab(BRICK_SLAB, false));
            }
            1 => g.set(x, GROUND_Y + 7, z, b(BRICK)),
            _ => {
                g.set(x, WALK, z, b(DARK_OAK_PLANKS));
                g.set(x, GROUND_Y + 7, z, Part::Slab(BRICK_SLAB, false));
                if (x + z).rem_euclid(3) == 0 {
                    g.set(x, WALK + 1, z, b(DARK_OAK_FENCE));
                    g.set(x, WALK + 2, z, b(DARK_OAK_FENCE));
                }
            }
        }
    }
}

/// Hipped tile roof over the footprint (mask decides which cells belong), starting at layer `y`.
fn roof(
    g: &mut Grid,
    y: i32,
    in_mask: &dyn Fn(i32, i32, i32) -> bool,
    w: i32,
    d: i32,
    x0: i32,
    z0: i32,
) {
    let mut k = 0;
    loop {
        let inset = k * 2 / 3;
        if w - 2 * inset <= 0 || d - 2 * inset <= 0 || k >= 6 {
            break;
        }
        for i in 0..w {
            for j in 0..d {
                if in_mask(i, j, inset) {
                    g.set(x0 + i, y + k, z0 + j, b(BRICK));
                }
            }
        }
        k += 1;
    }
}

/// Stone tower on an arbitrary cell set (plastered timber storey, hipped tile roof). `h` = total height above the ground layer.
fn tower_set(g: &mut Grid, cells: &HashSet<(i32, i32)>, h: i32) {
    let nbr = |(x, z): (i32, i32)| [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)];
    // Depth from the outline (0 = outermost cell).
    let mut depth: HashMap<(i32, i32), i32> = HashMap::new();
    let mut queue = VecDeque::new();
    for &c in cells {
        if nbr(c).iter().any(|n| !cells.contains(n)) {
            depth.insert(c, 0);
            queue.push_back(c);
        }
    }
    while let Some(c) = queue.pop_front() {
        let d = depth[&c];
        for n in nbr(c) {
            if cells.contains(&n) && !depth.contains_key(&n) {
                depth.insert(n, d + 1);
                queue.push_back(n);
            }
        }
    }
    let maxd = depth.values().copied().max().unwrap_or(0);
    let layers = (0..6).take_while(|k| k * 2 / 3 <= maxd).count() as i32;
    let eave = GROUND_Y + h - layers;
    for &(x, z) in cells {
        foot(g, x, z);
        let edge = depth[&(x, z)] == 0;
        let corner = edge && nbr((x, z)).iter().filter(|n| !cells.contains(n)).count() >= 2;
        for y in GROUND_Y..eave {
            let m = if y < eave - 5 {
                if corner && y % 4 == 3 {
                    b(CUT_SANDSTONE)
                } else {
                    masonry(x, y, z)
                }
            } else if y == eave - 5 {
                b(DARK_OAK_PLANKS)
            } else {
                b(SMOOTH_SANDSTONE)
            };
            g.set(x, y, z, m);
        }
        g.set(x, eave, z, b(BRICK));
        if edge {
            if (x + z).rem_euclid(4) == 1 {
                g.set(x, eave - 3, z, b(TINTED_GLASS));
            }
            if (x + z).rem_euclid(5) == 2 {
                g.set(x, eave - 9, z, b(BLACK_TERRACOTTA));
            }
        }
        for n in nbr((x, z)) {
            if !cells.contains(&n) {
                g.set(n.0, eave, n.1, Part::Slab(BRICK_SLAB, false));
            }
        }
    }
    for k in 0..layers {
        let inset = k * 2 / 3;
        for (&(x, z), &d) in &depth {
            if d >= inset {
                g.set(x, eave + 1 + k, z, b(BRICK));
            }
        }
    }
}

/// Cells of a polygon in the metre frame, shifted to model cells.
fn poly_cells(pts: &[(f64, f64)]) -> HashSet<(i32, i32)> {
    let mut out = HashSet::new();
    for x in -120..180 {
        for z in -70..70 {
            let (px, pz) = (f64::from(x) + 0.5, f64::from(z) + 0.5);
            let mut inside = false;
            for i in 0..pts.len() {
                let (x0, z0) = pts[i];
                let (x1, z1) = pts[(i + 1) % pts.len()];
                if (z0 > pz) != (z1 > pz) && px < x0 + (pz - z0) / (z1 - z0) * (x1 - x0) {
                    inside = !inside;
                }
            }
            if inside {
                out.insert((x + OX, z + OZ));
            }
        }
    }
    out
}

/// Stone tower on a w x d (optionally chamfered) footprint centred on a metre point.
fn tower(g: &mut Grid, cx: f64, cz: f64, w: i32, d: i32, h: i32, poly: bool) {
    let (x0, z0) = rect(cx, cz, w, d);
    let (ax, az) = (f64::from(w) / 2.0, f64::from(d) / 2.0);
    let mut cells = HashSet::new();
    for i in 0..w {
        for j in 0..d {
            let (u, v) = (
                (f64::from(i) + 0.5 - ax) / ax,
                (f64::from(j) + 0.5 - az) / az,
            );
            if !poly || u.abs().powf(2.6) + v.abs().powf(2.6) <= 1.0 {
                cells.insert((x0 + i, z0 + j));
            }
        }
    }
    tower_set(g, &cells, h);
}

/// Gate barbican: stone block with a plastered top, a passage east-west through the middle and a hipped roof.
fn barbican(g: &mut Grid, cx: f64, cz: f64, w: i32, d: i32, h: i32) {
    tower(g, cx, cz, w, d, h, false);
    let (x0, z0) = rect(cx, cz, w, d);
    let mid = z0 + d / 2;
    for x in x0 - 1..=x0 + w {
        for dz in -1..=1 {
            for y in GROUND_Y..GROUND_Y + 4 {
                g.clear(x, y, mid + dz);
            }
        }
        for (dz, back) in [(-1, Dir::N), (1, Dir::S)] {
            g.set(x, GROUND_Y + 3, mid + dz, hung(STONE_BRICK_STAIRS, back));
        }
        g.set(x, GROUND_Y + 3, mid, b(DARK_OAK_PLANKS));
    }
    // Gate leaves standing open against the inner jambs.
    for dz in [-2, 2] {
        for x in [x0 + 1, x0 + w - 2] {
            for y in GROUND_Y..GROUND_Y + 3 {
                g.set(x, y, mid + dz, b(DARK_OAK_PLANKS));
            }
        }
    }
}

/// Roofless chapel ruin: shell walls of varying height, taller end walls, window gaps.
fn ruin_shell(g: &mut Grid, cx: f64, cz: f64, w: i32, d: i32, hmax: i32, windows: bool) {
    let (x0, z0) = rect(cx, cz, w, d);
    for i in 0..w {
        for j in 0..d {
            let (x, z) = (x0 + i, z0 + j);
            foot(g, x, z);
            let edge = i == 0 || i == w - 1 || j == 0 || j == d - 1;
            if !edge {
                continue;
            }
            let end = (j == 0 || j == d - 1) && w <= d || (i == 0 || i == w - 1) && w > d;
            let along = if w <= d { j } else { i };
            let hh = (hmax - 2 + (hash(x / 3, 0, z / 3) % 3) as i32 + i32::from(end)).min(hmax);
            for y in GROUND_Y..GROUND_Y + hh {
                let gap =
                    windows && (GROUND_Y + 2..=GROUND_Y + 4).contains(&y) && along % 4 == 2 && !end;
                if gap {
                    continue;
                }
                g.set(
                    x,
                    y,
                    z,
                    b(if hash(x, y, z).is_multiple_of(4) {
                        CRACKED_STONE_BRICKS
                    } else {
                        STONE_BRICKS
                    }),
                );
            }
        }
    }
}

fn well(g: &mut Grid, cx: f64, cz: f64) {
    let (x0, z0) = rect(cx, cz, 2, 2);
    for i in 0..2 {
        for j in 0..2 {
            foot(g, x0 + i, z0 + j);
            for y in GROUND_Y..GROUND_Y + 2 {
                g.set(x0 + i, y, z0 + j, b(STONE_BRICKS));
            }
        }
    }
    g.set(x0, GROUND_Y + 2, z0, b(DARK_OAK_LOG));
    g.set(x0 + 1, GROUND_Y + 2, z0 + 1, b(DARK_OAK_LOG));
    for i in -1..=2 {
        for j in -1..=2 {
            let corner = (i == -1 || i == 2) && (j == -1 || j == 2);
            if !corner {
                g.set(x0 + i, GROUND_Y + 3, z0 + j, Part::Slab(BRICK_SLAB, false));
            }
        }
    }
    g.set(x0, GROUND_Y + 4, z0, b(BRICK));
    g.set(x0 + 1, GROUND_Y + 4, z0, b(BRICK));
    g.set(x0, GROUND_Y + 4, z0 + 1, b(BRICK));
    g.set(x0 + 1, GROUND_Y + 4, z0 + 1, b(BRICK));
    g.set(x0, GROUND_Y + 5, z0, Part::Slab(BRICK_SLAB, false));
    g.set(x0 + 1, GROUND_Y + 5, z0 + 1, Part::Slab(BRICK_SLAB, false));
}

/// Bell tower: stone shaft, open timber belfry, pyramid tile roof (16 m).
fn bell_tower(g: &mut Grid, cx: f64, cz: f64) {
    let (x0, z0) = rect(cx, cz, 4, 4);
    for i in 0..4 {
        for j in 0..4 {
            let (x, z) = (x0 + i, z0 + j);
            foot(g, x, z);
            for y in GROUND_Y..GROUND_Y + 9 {
                g.set(
                    x,
                    y,
                    z,
                    if y == GROUND_Y + 8 {
                        b(DARK_OAK_PLANKS)
                    } else {
                        masonry(x, y, z)
                    },
                );
            }
            let corner = (i == 0 || i == 3) && (j == 0 || j == 3);
            for y in GROUND_Y + 9..GROUND_Y + 12 {
                if corner {
                    g.set(x, y, z, b(DARK_OAK_LOG));
                } else if y == GROUND_Y + 9 {
                    g.set(x, y, z, b(DARK_OAK_PLANKS));
                } else if i > 0 && i < 3 && j > 0 && j < 3 {
                    continue;
                } else if y == GROUND_Y + 11 {
                    g.set(x, y, z, b(DARK_OAK_PLANKS));
                }
            }
        }
    }
    g.set(x0 + 1, GROUND_Y + 10, z0 + 1, b(IRON_BARS));
    let m = |i: i32, j: i32, inset: i32| i >= inset && j >= inset && i < 4 - inset && j < 4 - inset;
    for i in -1..=4 {
        for j in -1..=4 {
            if !m(i, j, 0) {
                g.set(x0 + i, GROUND_Y + 12, z0 + j, Part::Slab(BRICK_SLAB, false));
            }
        }
    }
    roof(g, GROUND_Y + 12, &m, 4, 4, x0, z0);
    g.set(x0 + 1, GROUND_Y + 15, z0 + 1, b(DARK_OAK_FENCE));
}

/// Small gabled house; `along_x` puts the ridge along x. Plastered walls, timber corners, tile roof.
fn house(g: &mut Grid, x0: i32, z0: i32, len: i32, wid: i32, along_x: bool) {
    let (nx, nz) = if along_x { (len, wid) } else { (wid, len) };
    for i in 0..nx {
        for j in 0..nz {
            let (x, z) = (x0 + i, z0 + j);
            g.set(x, GROUND_Y - 1, z, rock(x, GROUND_Y - 1, z));
            let corner = (i == 0 || i == nx - 1) && (j == 0 || j == nz - 1);
            for y in GROUND_Y..GROUND_Y + 3 {
                g.set(
                    x,
                    y,
                    z,
                    if corner {
                        b(DARK_OAK_LOG)
                    } else {
                        b(SMOOTH_SANDSTONE)
                    },
                );
            }
        }
    }
    // Door and one window on the long south or west face.
    let mid = len / 2;
    let (dx, dz) = if along_x {
        (x0 + mid, z0 + wid - 1)
    } else {
        (x0, z0 + mid)
    };
    g.set(dx, GROUND_Y, dz, b(DARK_OAK_PLANKS));
    g.set(dx, GROUND_Y + 1, dz, b(DARK_OAK_PLANKS));
    if len >= 6 {
        let (wx, wz) = if along_x {
            (x0 + 1, z0 + wid - 1)
        } else {
            (x0, z0 + 1)
        };
        g.set(wx, GROUND_Y + 1, wz, b(TINTED_GLASS));
        let (wx, wz) = if along_x {
            (x0 + len - 2, z0 + wid - 1)
        } else {
            (x0, z0 + len - 2)
        };
        g.set(wx, GROUND_Y + 1, wz, b(TINTED_GLASS));
    }
    // Roof across the short axis, one cell of eave all round, filled under to the wall top.
    let cross = wid + 2;
    for a in -1..len + 1 {
        for c in 0..cross {
            let rise = c.min(cross - 1 - c);
            let ridge = cross % 2 == 1 && c == cross / 2;
            let y = GROUND_Y + 3 + rise;
            let (x, z) = if along_x {
                (x0 + a, z0 - 1 + c)
            } else {
                (x0 - 1 + c, z0 + a)
            };
            let part = if ridge {
                b(BRICK)
            } else {
                let back = match (along_x, c < cross / 2) {
                    (true, true) => Dir::S,
                    (true, false) => Dir::N,
                    (false, true) => Dir::E,
                    (false, false) => Dir::W,
                };
                stair(BRICK_STAIRS, back)
            };
            g.set(x, y, z, part);
            if (0..len).contains(&a) && (1..cross - 1).contains(&c) {
                for yy in GROUND_Y + 3..y {
                    g.set(x, yy, z, b(SMOOTH_SANDSTONE));
                }
            }
        }
    }
}

fn houses(g: &mut Grid, depth: &HashMap<(i32, i32), i32>) {
    // Cells already used (towers, chapel, ruin, bell tower, well) as metre boxes: x0, x1, z0, z1.
    let keep: [(f64, f64, f64, f64); 12] = [
        (-13.0, -5.0, -31.0, -24.0),
        (-71.0, -64.0, -16.0, -9.0),
        (-90.0, -82.0, 1.0, 9.0),
        (31.0, 43.0, -13.0, -3.0),
        (26.0, 34.0, 19.0, 28.0),
        (19.0, 30.0, -45.0, -34.0),
        (-56.0, -39.0, 3.0, 14.0),
        (37.0, 50.0, 18.0, 38.0),
        (-88.0, -78.0, 24.0, 33.0),
        (3.0, 14.0, -24.0, -8.0),
        (-64.0, -58.0, -13.0, -7.0),
        (-14.0, -4.0, -5.0, 5.0),
    ];
    let blocked = |x: f64, z: f64| {
        keep.iter()
            .any(|&(a, c, e, f)| x >= a - 1.0 && x <= c + 1.0 && z >= e - 1.0 && z <= f + 1.0)
            || (-4.0..=4.0).contains(&(x - 0.0)) && (4.0..=12.0).contains(&z)
    };
    let mut used: HashSet<(i32, i32)> = HashSet::new();
    let n = RING.len();
    let mut count = 0;
    for pass in 0..2 {
        for e in 0..n {
            let (xa, za) = RING[e];
            let (xb, zb) = RING[(e + 1) % n];
            let (dx, dz) = (xb - xa, zb - za);
            let elen = dx.hypot(dz);
            if elen < 8.0 {
                continue;
            }
            let along_x = dx.abs() >= dz.abs();
            let mut t = 3.0;
            while t < elen - 3.0 {
                let h = hash(e as i32, t as i32, pass);
                let len = 5 + (h % 4) as i32;
                let wid = 4 + (h / 7 % 2) as i32;
                let step = f64::from(len) + 2.0;
                let (px, pz) = (xa + dx * t / elen, za + dz * t / elen);
                // Try the inward side at the depth of this pass.
                let (nxn, nzn) = (-dz / elen, dx / elen);
                for sgn in [1.0, -1.0] {
                    let off = 6.5 + f64::from(wid) / 2.0 + f64::from(pass) * 9.0;
                    let (cx, cz) = (px + nxn * sgn * off, pz + nzn * sgn * off);
                    let (nx, nz) = if along_x { (len, wid) } else { (wid, len) };
                    let (x0, z0) = rect(cx, cz, nx, nz);
                    let cells: Vec<(i32, i32)> = (x0 - 1..x0 + nx + 1)
                        .flat_map(|x| (z0 - 1..z0 + nz + 1).map(move |z| (x, z)))
                        .collect();
                    let inside_ok = cells.iter().all(|c| depth.get(c).is_some_and(|&d| d >= 5));
                    let free = cells.iter().all(|c| !used.contains(c));
                    if inside_ok
                        && free
                        && !blocked(cx, cz)
                        && !blocked(cx - f64::from(nx) / 2.0, cz - f64::from(nz) / 2.0)
                        && !blocked(cx + f64::from(nx) / 2.0, cz + f64::from(nz) / 2.0)
                    {
                        for &(x, z) in &cells {
                            used.insert((x, z));
                        }
                        house(g, x0, z0, len, wid, along_x);
                        count += 1;
                        break;
                    }
                }
                t += step;
            }
        }
    }
    debug_assert!(count > 0);
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    let depth = ring_depth();
    wall(&mut g, &depth);
    tower(&mut g, 36.9, -8.0, 10, 8, 14, true);
    tower(&mut g, 29.8, 23.5, 7, 6, 12, false);
    tower(&mut g, 24.3, -39.7, 8, 8, 14, false);
    // Turul triunghiular: OSM way 270532745.
    tower_set(
        &mut g,
        &poly_cells(&[(-41.5, 4.2), (-53.6, 9.7), (-46.6, 10.5)]),
        13,
    );
    tower(&mut g, -83.5, 28.6, 7, 4, 10, false);
    // Turnul Bathory: OSM way 340191743 (est. 12 m).
    tower_set(
        &mut g,
        &poly_cells(&[(152.0, -5.2), (161.3, -5.4), (161.4, 3.9), (152.2, 4.1)]),
        12,
    );
    // Further rectangular wall towers on the north and west walls (est. 6 x 6 m, 11-12 m).
    tower(&mut g, -9.3, -27.9, 6, 6, 12, false);
    tower(&mut g, -67.5, -12.9, 6, 6, 11, false);
    tower(&mut g, -86.0, 5.0, 6, 6, 11, false);
    barbican(&mut g, 43.0, 28.2, 10, 15, 10);
    ruin_shell(&mut g, 8.3, -15.8, 9, 14, 6, true);
    ruin_shell(&mut g, -0.5, 7.9, 5, 7, 3, false);
    well(&mut g, -61.7, -10.1);
    bell_tower(&mut g, -9.0, 0.0);
    houses(&mut g, &depth);
    finish(&g)
}
