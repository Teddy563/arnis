//! Stavropoleos Monastery church (Bucharest, Q3119683) at one block per metre, x east, y up, z south.
//!
//! The 1724 Brancovan church of the Stavropoleos monastery: a small trefoil church (OSM way 78444014,
//! about 18 x 14 m with the porch) whose west front is a carved stone porch (pridvor) with four free
//! columns, two engaged piers, three front and two side arches, and a painted band of medallions on the
//! wall behind. The naos has a north and a south apse and a polygonal east apse under one low red-brown
//! hipped roof, with a single round tower (OSM building:part: drum 13 m, top 16 m) carrying a pointed
//! dark roof and a gilded finial.
//!
//! Sources: OSM ways 78444014 (outline), 1181459357 / 1472434282 (walls 5 m, hipped roof 5 to 7 m),
//! 1182111119 / 1182205439 (tower drum 13 m, roof to 16 m), 1181448704..1181448715 (column positions);
//! Wikipedia "Stavropoleos Church" for the description. The cloister buildings south and west are not
//! part of the tagged element and are left to the generator.
//!
//! The outline's long axis runs 7.3 degrees south of east, the porch on the west end. The model is
//! built square, long axis along +x, then turned 7.3 degrees by `kit::turn`.

use super::kit::*;

/// Point on the ground the model anchor is pinned to (centroid of the church outline).
pub const LAT: f64 = 44.4317881;
pub const LON: f64 = 26.0988393;
/// OSM elements the model replaces besides those tagged `wikidata=Q3119683`: the church's building
/// parts (walls, hipped roof, tower drum, dome, pyramidal roof, porch plinth).
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 1181459357),
    ("way", 1472434282),
    ("way", 1182111118),
    ("way", 1182111119),
    ("way", 1182205439),
    ("way", 1181448716),
];
/// Model XZ (cell of the outline centroid) that lands on (`LAT`, `LON`); `build` checks it.
pub const ANCHOR_X: f64 = ANCH.0 as f64;
pub const ANCHOR_Z: f64 = ANCH.1 as f64;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 11.0;
pub const SUPPRESS_HALF_Z: f64 = 9.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 11;
pub const HEIGHT: i32 = 16;

/// Model cell holding the outline centroid after the turn (checked in `build`).
const ANCH: (i32, i32) = (11, 8);
/// Clockwise turn (degrees, east toward south) of the square model onto the real bearing.
const TURN_DEG: f64 = 7.3;
/// Square frame: cell (i, j) covers u in [i - OX, i + 1 - OX], v in [j - OZ, j + 1 - OZ] metres from
/// the outline centroid, u along the long axis (porch at -u), v toward the south side.
const OX: f64 = 10.6;
const OZ: f64 = 7.5;
/// Mapped outline in (u, v) metres (OSM way 78444014 turned back by 7.3 degrees, column bumps dropped).
const OUTLINE: [(f64, f64); 18] = [
    (-9.6, -4.6),
    (-2.8, -4.5),
    (-1.2, -6.4),
    (1.4, -6.7),
    (3.9, -4.1),
    (5.4, -4.1),
    (5.3, -3.2),
    (7.4, -2.1),
    (8.2, -0.7),
    (8.2, 1.7),
    (5.5, 3.6),
    (5.4, 4.6),
    (3.9, 4.6),
    (2.7, 6.7),
    (1.4, 7.2),
    (-1.0, 7.0),
    (-2.8, 5.0),
    (-9.5, 5.2),
];
/// Cell column i of the porch front (carved columns) and of the church's west wall.
const FRONT_I: i32 = 1;
const WALL_I: i32 = 3;
/// Rows j of the four porch columns (3 m apart, first and last at the side bays).
const COLUMN_J: [i32; 4] = [3, 6, 9, 12];
/// First row j of the west door (two cells wide, in the middle bay).
const DOOR_J: i32 = 7;
/// Tower centre (u, v) and drum radius, m (OSM drum 4.5 m across).
const TOWER_UV: (f64, f64) = (0.6, 0.2);
const DRUM_R: f64 = 2.1;
/// Wall top and drum top layers (5 m and 13 m above the floor, from OSM).
const WALL_TOP: i32 = 5;
const DRUM_TOP: i32 = 12;
/// Light plaster of the walls and drum, and dark grey sheet metal of the roof.
const PLASTER: Block = SMOOTH_SANDSTONE;
const ROOF: Block = GRAY_CONCRETE;

/// Window centres (u, v) on the outline of the naos, apses and east apse.
const WINDOWS: [(f64, f64); 11] = [
    (0.1, -6.6),
    (2.7, -5.4),
    (-2.0, -5.5),
    (0.2, 7.0),
    (3.3, 5.7),
    (-1.9, 6.0),
    (8.2, 0.5),
    (7.8, -1.4),
    (6.85, 2.65),
    (4.6, -4.1),
    (4.6, 4.6),
];

const CELLS_I: std::ops::Range<i32> = 0..21;
const CELLS_J: std::ops::Range<i32> = 0..17;

fn centre(i: i32, j: i32) -> (f64, f64) {
    (f64::from(i) + 0.5 - OX, f64::from(j) + 0.5 - OZ)
}

/// Whether the point is inside the mapped outline.
fn inside(p: (f64, f64)) -> bool {
    let mut c = false;
    for k in 0..OUTLINE.len() {
        let (a, e) = (OUTLINE[k], OUTLINE[(k + 1) % OUTLINE.len()]);
        if (a.1 > p.1) != (e.1 > p.1) && p.0 < a.0 + (p.1 - a.1) / (e.1 - a.1) * (e.0 - a.0) {
            c = !c;
        }
    }
    c
}

/// Distance from the point to the outline.
fn edge_dist(p: (f64, f64)) -> f64 {
    let mut best = f64::MAX;
    for k in 0..OUTLINE.len() {
        let (a, e) = (OUTLINE[k], OUTLINE[(k + 1) % OUTLINE.len()]);
        let (dx, dz) = (e.0 - a.0, e.1 - a.1);
        let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dz) / (dx * dx + dz * dz)).clamp(0.0, 1.0);
        best = best.min((p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dz));
    }
    best
}

fn in_cell(i: i32, j: i32) -> bool {
    inside(centre(i, j))
}

/// Whether the cell is part of the porch (open, in front of the west wall).
fn porch(i: i32, j: i32) -> bool {
    i < WALL_I && in_cell(i, j)
}

/// Cells of the church walls: the outline ring east of the porch plus the west wall behind it.
fn is_wall(i: i32, j: i32) -> bool {
    if i < WALL_I || !in_cell(i, j) {
        return false;
    }
    i == WALL_I
        || [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .iter()
            .any(|&(di, dj)| !in_cell(i + di, j + dj))
}

/// Floor and foundation: stone bricks under the walls, polished andesite inside, smooth stone in the porch.
fn floor(g: &mut Grid) {
    for i in CELLS_I {
        for j in CELLS_J {
            if !in_cell(i, j) {
                continue;
            }
            let blk = if porch(i, j) {
                SMOOTH_STONE
            } else if is_wall(i, j) {
                STONE_BRICKS
            } else {
                POLISHED_ANDESITE
            };
            g.set(i, 0, j, b(blk));
        }
    }
}

/// Painted frieze under the cornice: roundels of saints in red, light blue and gold on white,
/// in a regular six-cell period.
fn medallion(i: i32, j: i32) -> Part {
    b(match (i + j).rem_euclid(6) {
        0 => RED_TERRACOTTA,
        2 => LIGHT_BLUE_TERRACOTTA,
        4 => YELLOW_TERRACOTTA,
        _ => WHITE_TERRACOTTA,
    })
}

/// Distance of the cell centre to the nearest mapped outline corner east of the porch.
fn corner_dist(i: i32, j: i32) -> f64 {
    let c = centre(i, j);
    OUTLINE
        .iter()
        .filter(|p| p.0 > -7.0)
        .map(|p| (c.0 - p.0).hypot(c.1 - p.1))
        .fold(f64::MAX, f64::min)
}

/// The walls: stone plinth, a red brick belt, plaster with sandstone corner pilasters, the painted
/// frieze on the top course and a sandstone cornice slab; the porch back wall is plain plaster
/// with the frieze, flanked by carved piers.
fn walls(g: &mut Grid) {
    let mut ring = Vec::new();
    for i in CELLS_I {
        for j in CELLS_J {
            if !is_wall(i, j) {
                continue;
            }
            let back = i == WALL_I && in_cell(i - 1, j);
            let pier = back && (j == COLUMN_J[0] || j == COLUMN_J[3]);
            let pilaster = !back && corner_dist(i, j) < 0.95;
            let plain = if pilaster || pier {
                CUT_SANDSTONE
            } else {
                PLASTER
            };
            g.set(i, 1, j, b(STONE_BRICKS));
            g.set(
                i,
                2,
                j,
                b(if pilaster || pier {
                    CUT_SANDSTONE
                } else {
                    BRICK
                }),
            );
            g.set(i, 3, j, b(plain));
            g.set(i, 4, j, b(plain));
            g.set(
                i,
                WALL_TOP,
                j,
                if pier {
                    b(CHISELED_SANDSTONE)
                } else {
                    medallion(i, j)
                },
            );
            if !back {
                ring.push((i, j));
            }
        }
    }
    windows(g, &ring);
}

/// A few small, narrow dark openings (two tall) between the brick belt and the frieze.
fn windows(g: &mut Grid, ring: &[(i32, i32)]) {
    for &(u, v) in &WINDOWS {
        let near = ring.iter().min_by(|a, c| {
            let (pa, pc) = (centre(a.0, a.1), centre(c.0, c.1));
            (pa.0 - u)
                .hypot(pa.1 - v)
                .total_cmp(&(pc.0 - u).hypot(pc.1 - v))
        });
        if let Some(&(i, j)) = near {
            g.set(i, 3, j, b(TINTED_GLASS));
            g.set(i, 4, j, b(TINTED_GLASS));
        }
    }
}

/// The porch (pridvor): four slender carved columns 4 m tall (base block, thin shaft, carved
/// capital), arches springing as hung stairs, a carved beam, balustrades between the columns
/// (the middle bay open for the door), two side openings and the west door with its portal.
fn porch_front(g: &mut Grid) {
    let (j0, j1) = (COLUMN_J[0], COLUMN_J[3]);
    for &j in &COLUMN_J {
        g.set(FRONT_I, 1, j, b(CUT_SANDSTONE));
        g.set(FRONT_I, 2, j, Part::Joined(SANDSTONE_WALL));
        g.set(FRONT_I, 3, j, Part::Joined(SANDSTONE_WALL));
        g.set(FRONT_I, 4, j, b(CHISELED_SANDSTONE));
    }
    for &j in &COLUMN_J[..3] {
        g.set(FRONT_I, 4, j + 1, hung(SMOOTH_SANDSTONE_STAIRS, Dir::N));
        g.set(FRONT_I, 4, j + 2, hung(SMOOTH_SANDSTONE_STAIRS, Dir::S));
    }
    // carved stone balustrade in the side front bays
    for &j in &[COLUMN_J[0], COLUMN_J[2]] {
        for k in 1..=2 {
            g.set(FRONT_I, 1, j + k, b(CUT_SANDSTONE));
            g.set(FRONT_I, 2, j + k, Part::Joined(SANDSTONE_WALL));
        }
    }
    for j in j0..=j1 {
        g.set(FRONT_I, 5, j, b(CHISELED_SANDSTONE));
    }
    // side openings: balustrade, lintel and beam up to the corner columns
    for j in [j0, j1] {
        g.set(FRONT_I + 1, 1, j, b(CUT_SANDSTONE));
        g.set(FRONT_I + 1, 2, j, Part::Joined(SANDSTONE_WALL));
        g.set(FRONT_I + 1, 4, j, b(CUT_SANDSTONE));
        g.set(FRONT_I + 1, 5, j, b(CHISELED_SANDSTONE));
    }
    // west door: dark oak leaf in a carved portal under a hung-stair arch
    for k in 0..2 {
        for y in 1..=3 {
            g.set(WALL_I, y, DOOR_J + k, b(DARK_OAK_PLANKS));
        }
    }
    for y in 1..=3 {
        g.set(WALL_I, y, DOOR_J - 1, b(CUT_SANDSTONE));
        g.set(WALL_I, y, DOOR_J + 2, b(CUT_SANDSTONE));
    }
    g.set(WALL_I, 4, DOOR_J - 1, b(CHISELED_SANDSTONE));
    g.set(WALL_I, 4, DOOR_J + 2, b(CHISELED_SANDSTONE));
    g.set(WALL_I, 4, DOOR_J, hung(SMOOTH_SANDSTONE_STAIRS, Dir::N));
    g.set(WALL_I, 4, DOOR_J + 1, hung(SMOOTH_SANDSTONE_STAIRS, Dir::S));
}

/// One continuous dark-grey sheet-metal hipped roof over the trefoil plan: a first course
/// from the eaves (6 m) over body, apses and porch, a second (7 m) from 1.4 m in; a sandstone
/// cornice slab runs round the wall tops.
fn roof(g: &mut Grid) {
    for i in CELLS_I {
        for j in CELLS_J {
            let c = centre(i, j);
            if !inside(c) {
                continue;
            }
            g.set(
                i,
                WALL_TOP + 1,
                j,
                if is_wall(i, j) {
                    Part::Slab(CUT_SANDSTONE_SLAB, false)
                } else {
                    b(ROOF)
                },
            );
            if i >= WALL_I && edge_dist(c) >= 1.4 {
                g.set(i, WALL_TOP + 2, j, b(ROOF));
            }
        }
    }
}

/// Whether the point is inside the regular octagon (flat sides facing the compass points) of apothem `r`
/// around the tower axis.
fn octagon(p: (f64, f64), r: f64) -> bool {
    let (x, y) = (p.0 - TOWER_UV.0, p.1 - TOWER_UV.1);
    let d = std::f64::consts::FRAC_1_SQRT_2;
    x.abs().max(y.abs()) <= r && (x.abs() + y.abs()) * d <= r
}

/// Sets the cells inside the octagon of apothem `r` (a one-metre shell when `hollow`).
fn drum_layer(g: &mut Grid, r: f64, y: i32, part: Part, hollow: bool) {
    for i in CELLS_I {
        for j in CELLS_J {
            let c = centre(i, j);
            if octagon(c, r) && (!hollow || !octagon(c, r - 0.9)) {
                g.set(i, y, j, part);
            }
        }
    }
}

/// The tower: slender octagonal drum with eight narrow dark windows, a carved cornice, a dark
/// pointed cap and a small gilded cross.
fn tower(g: &mut Grid) {
    let (tu, tv) = TOWER_UV;
    for y in WALL_TOP + 3..DRUM_TOP {
        drum_layer(g, DRUM_R, y, b(PLASTER), true);
    }
    // narrow windows on each of the eight faces, two tall, over the roof
    for k in 0..8 {
        let a = f64::from(k) * std::f64::consts::FRAC_PI_4;
        let (pu, pv) = (tu + (DRUM_R - 0.4) * a.cos(), tv + (DRUM_R - 0.4) * a.sin());
        let (i, j) = ((pu + OX).floor() as i32, (pv + OZ).floor() as i32);
        for y in [9, 10] {
            g.set(i, y, j, b(TINTED_GLASS));
        }
    }
    drum_layer(g, DRUM_R + 0.6, DRUM_TOP, b(CUT_SANDSTONE), false);
    drum_layer(g, DRUM_R - 0.3, DRUM_TOP + 1, b(CHISELED_SANDSTONE), false);
    // pointed cap, convex profile of full blocks
    for (k, r) in [1.5, 0.8].into_iter().enumerate() {
        drum_layer(g, r, DRUM_TOP + 2 + k as i32, b(DEEPSLATE_TILES), false);
    }
    let (ci, cj) = ((tu + OX).floor() as i32, (tv + OZ).floor() as i32);
    g.set(ci, DRUM_TOP + 4, cj, b(GOLD_BLOCK));
}

/// Pivot of the turn: the outline centroid moved back so that after the turn, which lands the pivot on a
/// cell corner, the centroid sits at the centre of cell `ANCH`.
fn pivot() -> (f64, f64) {
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    (OX - (c * 0.5 + s * 0.5), OZ - (-s * 0.5 + c * 0.5))
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    floor(&mut g);
    walls(&mut g);
    porch_front(&mut g);
    roof(&mut g);
    tower(&mut g);
    let (world, anchor) = turn(&g, TURN_DEG, pivot());
    debug_assert_eq!(
        (anchor.0.round() as i32, anchor.1.round() as i32),
        ANCH,
        "pivot moved: update ANCH"
    );
    finish(&world)
}
