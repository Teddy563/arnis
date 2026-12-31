//! Castelul Bran (Bran Castle, Bran, Q390275) at one block per metre, x east, y up, z south.
//!
//! Sources: OSM relation 3300200 (outer outline 47.7 x 27.4 m on a 42.5 degree axis, courtyard hole,
//! building:part ways for the west round tower, the south round tower, the main block, the square
//! tower and the east wing, with their roof:shape/roof:height tags); en.wikipedia.org/wiki/Bran_Castle
//! (castle on a steep rock above the Bran pass, white rendered walls, red tile roofs, towers, wooden
//! galleries around a small courtyard); bran-castle.com. Storey heights are not published, so eaves
//! (about 10 to 20 m above the courtyard) and roofs are estimated from photographs and the OSM roof tags.
//!
//! The model is built in its own square frame (long axis along +x) from the OSM polygons rotated by
//! the outline axis, then turned onto its real bearing with `kit::turn`. Walls are one white plaster
//! block on a stone base; roofs are clean brick planes (blocks and slabs) and the round towers' cones
//! are drawn after the turn in the world grid. Ground floor sits on the rock top; a crag of stone,
//! andesite and tuff goes down `ROCK` layers inside the outline.

use super::kit::*;
use std::collections::HashMap;

/// Point on the ground the model anchor is pinned to (OSM site point; the outline centroid is 4.8 m west, 7.6 m north of it).
pub const LAT: f64 = 45.515000;
pub const LON: f64 = 25.367100;
/// OSM elements the model replaces besides those tagged `wikidata=Q390275`.
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 179351361),
    ("way", 244093205),
    ("way", 394381215),
    ("way", 394381218),
    ("way", 394381222),
    ("way", 394381225),
    ("way", 394381228),
];
/// Model XZ that lands on (`LAT`, `LON`).
pub const ANCHOR_X: f64 = 27.0;
pub const ANCHOR_Z: f64 = 31.0;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 8;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 0.0;
pub const SUPPRESS_HALF_Z: f64 = 0.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 32;
pub const HEIGHT: i32 = 30;

/// Rock layers under the ground floor.
const ROCK: i32 = GROUND_Y;
/// Bearing of the outline's long axis (degrees from east toward south).
const AXIS_DEG: f64 = 42.5;
/// World (east, south) metres from the anchor of the OSM outline, `m_east_south` of relation 3300200.
const OUTER: &[(f64, f64)] = &[
    (15.0, 8.6),
    (24.0, -3.0),
    (19.9, -6.3),
    (20.7, -7.1),
    (5.8, -20.1),
    (6.1, -20.6),
    (0.1, -25.6),
    (-0.2, -25.1),
    (-4.7, -29.1),
    (-8.6, -26.5),
    (-17.1, -20.9),
    (-18.1, -21.1),
    (-19.9, -21.3),
    (-21.8, -20.8),
    (-23.3, -19.8),
    (-24.5, -18.3),
    (-25.1, -16.5),
    (-25.1, -14.6),
    (-24.5, -13.0),
    (-24.2, -12.1),
    (-23.5, -10.9),
    (-15.7, -3.0),
    (-5.1, 0.8),
    (-5.4, 0.9),
    (-5.9, 1.4),
    (-6.2, 1.9),
    (-6.4, 2.5),
    (-6.5, 3.1),
    (-6.4, 3.7),
    (-5.6, 4.8),
    (-4.6, 5.4),
    (4.7, 10.7),
    (7.6, 7.3),
    (9.5, 5.0),
    (10.3, 5.5),
    (10.5, 5.6),
];
/// The courtyard (inner ring of the relation).
const COURT: &[(f64, f64)] = &[
    (-8.2, -17.0),
    (-1.3, -11.6),
    (0.6, -10.0),
    (4.4, -7.3),
    (0.5, -2.3),
    (-11.6, -7.1),
    (-9.6, -10.5),
    (-13.7, -14.3),
    (-13.7, -15.6),
];
/// Main residential block (building:part 394381222) and the square tower (394381225), east wing (394381228).
const MAIN: &[(f64, f64)] = &[
    (-1.4, -11.5),
    (5.8, -20.1),
    (0.1, -25.6),
    (-0.2, -25.1),
    (-7.5, -16.4),
];
const SQUARE_TOWER: &[(f64, f64)] = &[(-0.5, -21.3), (1.8, -24.1), (4.5, -21.9), (2.2, -19.1)];
const EAST_WING: &[(f64, f64)] = &[(24.0, -3.0), (19.9, -6.3), (10.5, 5.6), (15.0, 8.6)];
/// West round tower (394381215) and south round tower (394381218): centre and radius, world metres.
const WEST_TOWER: (f64, f64, f64) = (-19.4, -15.9, 5.8);
const SOUTH_TOWER: (f64, f64, f64) = (-3.9, 2.9, 2.8);
/// Entrance gate in the south-east wall.
const GATE: (f64, f64) = (0.1, 8.0);

/// Eave heights above the ground floor (m) and roof slopes (layers per block of run).
const EAVE_RING: i32 = 10;
const EAVE_MAIN: i32 = 14;
const EAVE_WING: i32 = 12;
const EAVE_WEST: i32 = 17;
const EAVE_SOUTH: i32 = 13;
const EAVE_SQUARE: i32 = 22;
const SLOPE: f64 = 1.3;
const SLOPE_SQUARE: f64 = 3.0;
/// Roof run (blocks) after which a pitched roof levels off into its ridge.
const RIDGE_RUN: f64 = 4.0;
/// Cone height per block of tower radius.
const CONE_RATIO: f64 = 2.2;
/// Wall plaster and roof tile.
const PLASTER: Block = CALCITE;
const TILE: Block = BRICK;

type Pt = (f64, f64);

fn seg_dist(p: Pt, a: Pt, b: Pt) -> f64 {
    let (dx, dz) = (b.0 - a.0, b.1 - a.1);
    let l2 = dx * dx + dz * dz;
    let t = if l2 > 0.0 {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dz) / l2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dz)
}

/// Distance from `p` to the polygon's edges.
fn edge_dist(poly: &[Pt], p: Pt) -> f64 {
    (0..poly.len())
        .map(|i| seg_dist(p, poly[i], poly[(i + 1) % poly.len()]))
        .fold(f64::MAX, f64::min)
}

fn inside(poly: &[Pt], p: Pt) -> bool {
    let mut c = false;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        if (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0 {
            c = !c;
        }
    }
    c
}

fn hash(u: i32, v: i32, salt: i32) -> u32 {
    let mut h =
        (u.wrapping_mul(73856093) ^ v.wrapping_mul(19349663) ^ salt.wrapping_mul(83492791)) as u32;
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1e995);
    h ^ (h >> 15)
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Kind {
    Ring,
    Main,
    Wing,
    West,
    South,
    Square,
}

/// One building column in the model frame.
#[derive(Clone, Copy)]
struct Col {
    kind: Kind,
    eave: i32,
    /// Top roof layer (relative to the ground floor layer); the eave layer for the round towers.
    top: i32,
    skin: bool,
    /// Angle around a round tower (radians) and distance from its axis, for the windows.
    ang: f64,
    run: f64,
    /// Whether a roof is drawn in the frame (the round towers get cones after the turn).
    roofed: bool,
}

struct Frame {
    off: Pt,
    c: f64,
    s: f64,
}

impl Frame {
    fn fwd(&self, p: Pt) -> Pt {
        (
            self.c * p.0 + self.s * p.1 + self.off.0,
            -self.s * p.0 + self.c * p.1 + self.off.1,
        )
    }
}

/// Crag stone in lumps of about 3 blocks.
fn rock_block(u: i32, y: i32, v: i32) -> Block {
    match hash(u.div_euclid(3), v.div_euclid(3), y.div_euclid(2) + 7) % 10 {
        0..=4 => STONE,
        5..=6 => ANDESITE,
        7..=8 => TUFF,
        _ => COBBLESTONE,
    }
}

/// Small irregular windows: two tall, spaced, shifted by floor. `w` runs along the wall.
fn window(w: i32, rel: i32, salt: i32, density: u32) -> bool {
    let floor = rel.div_euclid(4);
    if floor < 1 || w.rem_euclid(2) != 0 {
        return false;
    }
    let h = hash(w, floor, salt);
    if !h.is_multiple_of(density) {
        return false;
    }
    let base = floor * 4 + 1 + ((h >> 8) & 1) as i32;
    rel == base || rel == base + 1
}

/// Solid roof column: full blocks up to `height` layers above the eave (rounded, so the courses
/// run in clean bands along a diagonal plane).
fn roof_col(g: &mut Grid, y_of: &impl Fn(i32) -> i32, u: i32, v: i32, eave: i32, height: f64) {
    for k in 1..=height.round() as i32 {
        g.set(u, y_of(eave + k), v, b(TILE));
    }
}

/// Cone roof on a round tower, drawn in the (turned) world grid around centre `c`.
fn cone(g: &mut Grid, y_of: &impl Fn(i32) -> i32, c: Pt, r: f64, eave: i32) {
    let h_cone = r * CONE_RATIO;
    let reach = r + 0.4;
    let y_eave = y_of(eave);
    let (x0, x1) = (
        (c.0 - reach - 1.0).floor() as i32,
        (c.0 + reach + 1.0).ceil() as i32,
    );
    let (z0, z1) = (
        (c.1 - reach - 1.0).floor() as i32,
        (c.1 + reach + 1.0).ceil() as i32,
    );
    for z in z0..=z1 {
        for x in x0..=x1 {
            let d = (f64::from(x) + 0.5 - c.0).hypot(f64::from(z) + 0.5 - c.1);
            if d > reach || g.get(x, y_eave, z).is_none() {
                continue;
            }
            let height = h_cone * (1.0 - d / (r + 0.8));
            if height < 0.5 {
                continue;
            }
            for k in 1..=height.round().max(1.0) as i32 {
                g.set(x, y_eave + k, z, b(TILE));
            }
        }
    }
}

pub fn build() -> PalettizedSchematic {
    let (s, c) = AXIS_DEG.to_radians().sin_cos();
    let raw = Frame {
        off: (0.0, 0.0),
        c,
        s,
    };
    let loc = |pts: &[Pt]| -> Vec<Pt> { pts.iter().map(|&p| raw.fwd(p)).collect() };
    let outer0 = loc(OUTER);
    let min_u = outer0.iter().map(|p| p.0).fold(f64::MAX, f64::min);
    let min_v = outer0.iter().map(|p| p.1).fold(f64::MAX, f64::min);
    let max_u = outer0.iter().map(|p| p.0).fold(f64::MIN, f64::max);
    let max_v = outer0.iter().map(|p| p.1).fold(f64::MIN, f64::max);
    let fr = Frame {
        off: (4.0 - min_u, 4.0 - min_v),
        c,
        s,
    };
    let tf = |pts: &[Pt]| -> Vec<Pt> { pts.iter().map(|&p| fr.fwd(p)).collect() };
    let (outer, court, main, sq, wing) = (
        tf(OUTER),
        tf(COURT),
        tf(MAIN),
        tf(SQUARE_TOWER),
        tf(EAST_WING),
    );
    let west = (fr.fwd((WEST_TOWER.0, WEST_TOWER.1)), WEST_TOWER.2);
    let south = (fr.fwd((SOUTH_TOWER.0, SOUTH_TOWER.1)), SOUTH_TOWER.2);
    let gate = fr.fwd(GATE);
    let pivot = fr.fwd((0.0, 0.0));
    let (nu, nv) = ((max_u - min_u + 8.0) as i32, (max_v - min_v + 8.0) as i32);

    // Columns: classify every cell of the outline outside the courtyard.
    let mut cols: HashMap<(i32, i32), Col> = HashMap::new();
    let mut court_cells: Vec<(i32, i32, f64)> = Vec::new();
    for v in 0..nv {
        for u in 0..nu {
            let p = (f64::from(u) + 0.5, f64::from(v) + 0.5);
            if !inside(&outer, p) {
                continue;
            }
            let d_out = edge_dist(&outer, p);
            if inside(&court, p) {
                court_cells.push((u, v, edge_dist(&court, p)));
                continue;
            }
            let d_wall = d_out.min(edge_dist(&court, p));
            let (rw, rs) = (
                (p.0 - west.0 .0).hypot(p.1 - west.0 .1),
                (p.0 - south.0 .0).hypot(p.1 - south.0 .1),
            );
            let new = |kind, eave, skin, ang, run, roofed| Col {
                kind,
                eave,
                top: eave,
                skin,
                ang,
                run,
                roofed,
            };
            let col = if inside(&sq, p) {
                new(
                    Kind::Square,
                    EAVE_SQUARE,
                    edge_dist(&sq, p).min(d_wall) < 2.0,
                    0.0,
                    0.0,
                    true,
                )
            } else if rw <= west.1 {
                new(
                    Kind::West,
                    EAVE_WEST,
                    west.1 - rw < 2.0 || d_out < 2.0,
                    (p.1 - west.0 .1).atan2(p.0 - west.0 .0),
                    rw,
                    false,
                )
            } else if rs <= south.1 {
                new(
                    Kind::South,
                    EAVE_SOUTH,
                    south.1 - rs < 2.0 || d_out < 2.0,
                    (p.1 - south.0 .1).atan2(p.0 - south.0 .0),
                    rs,
                    false,
                )
            } else if inside(&main, p) {
                new(
                    Kind::Main,
                    EAVE_MAIN,
                    d_wall.min(edge_dist(&main, p)) < 2.0,
                    0.0,
                    0.0,
                    true,
                )
            } else if inside(&wing, p) {
                new(
                    Kind::Wing,
                    EAVE_WING,
                    d_wall.min(edge_dist(&wing, p)) < 2.0,
                    0.0,
                    0.0,
                    true,
                )
            } else {
                new(Kind::Ring, EAVE_RING, d_wall < 2.0, 0.0, 0.0, true)
            };
            cols.insert((u, v), col);
        }
    }
    // Roof planes: height from the analytic distance to the roof's edges (outline, courtyard, the
    // neighbouring parts' outlines), so every roof is a clean plane rising from its eaves to a ridge.
    let roof_h = |kind: Kind, p: Pt| -> f64 {
        let round = [(west.0, west.1), (south.0, south.1)]
            .iter()
            .map(|&(m, r)| ((p.0 - m.0).hypot(p.1 - m.1) - r).abs())
            .fold(f64::MAX, f64::min);
        let d = [&outer, &court, &main, &wing, &sq]
            .iter()
            .map(|poly| edge_dist(poly, p))
            .fold(round, f64::min);
        let run = (d - 0.5).max(0.0);
        if kind == Kind::Square {
            1.0 + run * SLOPE_SQUARE
        } else {
            1.0 + run.min(RIDGE_RUN) * SLOPE
        }
    };
    for (&(u, v), c) in cols.iter_mut() {
        if c.roofed {
            let h = roof_h(c.kind, (f64::from(u) + 0.5, f64::from(v) + 0.5));
            c.top = c.eave + h.round() as i32;
        }
    }

    let mut g = Grid::default();
    let y_of = |rel: i32| ROCK + rel;

    // Crag under the ground floor: stone lumps, narrowing downward and ragged, inside the outline.
    for v in 0..nv {
        for u in 0..nu {
            let p = (f64::from(u) + 0.5, f64::from(v) + 0.5);
            if !inside(&outer, p) {
                continue;
            }
            let d = edge_dist(&outer, p);
            for k in 0..ROCK {
                let from_top = ROCK - 1 - k;
                let ragged =
                    f64::from(hash(u.div_euclid(2), v.div_euclid(2), 3) % 100) / 100.0 * 1.4;
                let need = if from_top == 0 {
                    0.0
                } else {
                    f64::from(from_top) * 0.5 + ragged * f64::from(from_top.min(4)) / 4.0
                };
                if d >= need {
                    g.set(u, k, v, b(rock_block(u, k, v)));
                }
            }
            g.set(
                u,
                y_of(0),
                v,
                b(if hash(u, v, 1).is_multiple_of(3) {
                    STONE_BRICKS
                } else {
                    SMOOTH_STONE
                }),
            );
        }
    }

    // Courtyard: cobbles and wooden galleries (two storeys of planks, rails and posts) all round.
    let (mut cu, mut cv, mut cn) = (0.0, 0.0, 0.0);
    for &(u, v, _) in &court_cells {
        cu += f64::from(u);
        cv += f64::from(v);
        cn += 1.0;
    }
    let (cu, cv) = (cu / cn, cv / cn);
    for &(u, v, dc) in &court_cells {
        g.set(
            u,
            y_of(0),
            v,
            b(match hash(u, v, 2) % 6 {
                0 | 1 => COBBLESTONE,
                2 => GRAVEL,
                3 => STONE_BRICKS,
                _ => SMOOTH_STONE,
            }),
        );
        if dc < 2.0 {
            let free = dc >= 1.0;
            for f in [4, 8] {
                g.set(u, y_of(f), v, b(DARK_OAK_PLANKS));
                if free {
                    g.set(u, y_of(f + 1), v, Part::Joined(DARK_OAK_FENCE));
                }
            }
            if free && (u + v) % 3 == 0 {
                for rel in 1..=9 {
                    g.set(u, y_of(rel), v, b(DARK_OAK_LOG));
                }
            }
        }
    }
    let (wu, wv) = (cu.round() as i32, cv.round() as i32 + 1);
    for du in -1..=1 {
        for dv in -1..=1 {
            if (du, dv) != (0, 0) {
                g.set(wu + du, y_of(1), wv + dv, Part::Joined(COBBLESTONE_WALL));
            }
        }
    }
    g.set(wu, y_of(1), wv, b(COBBLESTONE));

    // Walls (one plaster block on a stone base, small dark windows), floors and roofs.
    let mut sorted: Vec<(i32, i32)> = cols.keys().copied().collect();
    sorted.sort();
    for (u, v) in sorted {
        let col = cols[&(u, v)];
        // A side is a facade where the neighbour column is missing or lower than this layer.
        let lower =
            |du: i32, dv: i32, rel: i32| cols.get(&(u + du, v + dv)).is_none_or(|c| c.top < rel);
        let base = if matches!(col.kind, Kind::West | Kind::South) {
            3
        } else {
            2
        };
        for rel in 1..=col.eave {
            let y = y_of(rel);
            let (ev, eu) = (
                lower(0, 1, rel) || lower(0, -1, rel),
                lower(1, 0, rel) || lower(-1, 0, rel),
            );
            if col.skin || ev || eu {
                let round = matches!(col.kind, Kind::West | Kind::South);
                let win = if round {
                    window((col.ang * col.run / 1.8).round() as i32, rel, 31, 3)
                } else if ev != eu {
                    window(if ev { u } else { v }, rel, 17 + i32::from(ev), 2)
                } else {
                    false
                };
                let block = if rel <= base {
                    STONE_BRICKS
                } else if win && (ev || eu) && rel + 1 < col.eave {
                    BLACK_STAINED_GLASS
                } else {
                    PLASTER
                };
                g.set(u, y, v, b(block));
            } else if rel % 4 == 0 && rel < col.eave {
                g.set(u, y, v, b(OAK_PLANKS));
            } else if rel == col.eave {
                g.set(u, y, v, b(SMOOTH_STONE));
            }
        }
    }
    // Entrance gate: a 3 wide, 4 high opening through the wall.
    for rel in 2..=5 {
        for v in 0..nv {
            for u in 0..nu {
                let p = (f64::from(u) + 0.5, f64::from(v) + 0.5);
                let near = (p.0 - gate.0).hypot(p.1 - gate.1) < 2.4;
                if near
                    && cols.get(&(u, v)).is_some_and(|c| c.skin)
                    && !(rel == 5 && (p.0 - gate.0).hypot(p.1 - gate.1) > 1.4)
                {
                    g.clear(u, y_of(rel - 1), v);
                }
            }
        }
    }

    let (mut turned, anchor) = turn(&g, AXIS_DEG, pivot);
    assert!(
        (anchor.0 - ANCHOR_X).abs() < 0.01 && (anchor.1 - ANCHOR_Z).abs() < 0.01,
        "anchor {anchor:?}"
    );
    // Roof planes in the world grid, from the frame's analytic heights at each cell centre (no resampling).
    let cells: Vec<(i32, i32)> = turned
        .cells
        .keys()
        .map(|&(x, _, z)| (x, z))
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    for (x, z) in cells {
        let (dx, dz) = (f64::from(x) + 0.5 - anchor.0, f64::from(z) + 0.5 - anchor.1);
        let p = (c * dx + s * dz + pivot.0, -s * dx + c * dz + pivot.1);
        let Some(col) = cols
            .get(&(p.0.floor() as i32, p.1.floor() as i32))
            .filter(|c| c.roofed)
        else {
            continue;
        };
        if turned.get(x, y_of(col.eave), z).is_some() {
            roof_col(&mut turned, &y_of, x, z, col.eave, roof_h(col.kind, p));
        }
    }
    // Cones on the round towers, in the world grid at the turned tower centres.
    let to_world = |p: Pt| {
        let (a, b2) = (p.0 - pivot.0, p.1 - pivot.1);
        (anchor.0 + c * a - s * b2, anchor.1 + s * a + c * b2)
    };
    cone(&mut turned, &y_of, to_world(west.0), west.1, EAVE_WEST);
    cone(&mut turned, &y_of, to_world(south.0), south.1, EAVE_SOUTH);
    finish(&turned)
}
