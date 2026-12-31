//! St Vitus Cathedral (Prague Castle, Q5949) at one block per metre, x east, y up, z south.
//!
//! The cathedral is designed square in its own frame (u along the nave from the west front to the
//! choir, v across it to the south, h up) inside the OSM outline (way 1568419039, 125 x 60 m, long
//! axis 20.6 degrees north of east) and turned onto that axis at the end. Real figures: length
//! 124 m, width 60 m at the transept, main (south) tower 102.8 m with its green copper baroque
//! helm, twin west towers 82 m, nave vault 33 m, steep roofs (Wikipedia, Wikidata Q5949, the
//! cathedral's own pages at katedralasvatehovita.cz).

use std::collections::HashMap;

use super::kit::*;

/// Point on the ground the model anchor is pinned to: the site point the OSM frame is measured from.
pub const LAT: f64 = 50.090833;
pub const LON: f64 = 14.400556;
/// OSM elements the model replaces besides those tagged `wikidata=Q5949`: the transept roof, the
/// crossing fleche and the stair turret, all untagged building:part ways.
pub const OSM_IDS: &[(&str, u64)] = &[("way", 279536188), ("way", 243800050), ("way", 462765676)];
/// Model XZ that lands on (`LAT`, `LON`).
pub const ANCHOR_X: f64 = 63.0;
pub const ANCHOR_Z: f64 = 42.0;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 45.0;
pub const SUPPRESS_HALF_Z: f64 = 45.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 67;
pub const HEIGHT: i32 = 103;

/// Turn of the nave axis from east towards south (the choir points east-north-east).
const TURN_DEG: f64 = -20.6;
/// Cell offsets that keep every design cell non-negative, and the layer of height 0.
const UO: i32 = 66;
const VO: i32 = 40;
const GY: i32 = 1;

// Plan, in design cells (u from the site point along the axis, v across, 0 at the site point).
/// Row of the nave axis (the vessel covers `AX - 7 ..= AX + 7`).
const AX: i32 = -4;
/// First cell of the nave behind the west front, and the centre of the apse circles.
const NAVE_U0: i32 = -49;
const CU: i32 = 45;
/// Transept cells in u, the ends of its arms, and the south end where the Golden Gate porch begins.
const TRANSEPT_U: (i32, i32) = (-5, 8);
const TRANSEPT_V: (i32, i32) = (-28, 23);
/// South tower: cells in u and v.
const STOWER_U: (i32, i32) = (-25, -6);
const STOWER_V: (i32, i32) = (4, 23);
/// West towers: cells in u, and in v for the north and the south tower.
const WTOWER_U: (i32, i32) = (-59, -50);
const WTOWER_V: [(i32, i32); 2] = [(-20, -11), (2, 11)];
/// Golden Gate porch cells.
const GATE_U: (i32, i32) = (-7, 8);
const GATE_V: (i32, i32) = (24, 28);

// Heights, as the index of the highest cell.
const VESSEL_WALL: i32 = 39;
const VESSEL_EAVE: i32 = 40;
const RIDGE: i32 = 54;
const WTOWER_SHAFT: i32 = 56;
const WTOWER_TOP: i32 = 81;
const FRONT_PEAK: i32 = 58;
const STOWER_SHAFT: i32 = 44;
const TOP: i32 = 102;

// Palette: grey stone, dark roof tiles, green copper, gilding.
const WALL: Block = POLISHED_ANDESITE;
const WALL_ALT: Block = ANDESITE;
const PLINTH: Block = STONE_BRICKS;
const TRIM: Block = POLISHED_ANDESITE_STAIRS;
const SLAB: Block = POLISHED_ANDESITE_SLAB;
const TILE: Block = DEEPSLATE_TILES;
const TILE_STAIRS: Block = DEEPSLATE_TILE_STAIRS;
const LEAD: Block = POLISHED_DEEPSLATE;
const COPPER: Block = WAXED_OXIDIZED_COPPER;
const COPPER_STAIRS: Block = WAXED_OXIDIZED_CUT_COPPER_STAIRS;
const GLASS_DARK: Block = TINTED_GLASS;
const RAIL: Block = ANDESITE_WALL;

/// The OSM outline of the cathedral (way 1568419039) in the design frame, metres from the site point.
const OUTLINE: [(f64, f64); 175] = [
    (-59.3, 11.9),
    (-58.3, -17.0),
    (-59.1, -19.3),
    (-56.1, -19.9),
    (-56.5, -22.0),
    (-53.7, -22.9),
    (-52.9, -21.8),
    (-53.5, -20.2),
    (-52.0, -21.6),
    (-48.4, -20.1),
    (-49.4, -21.8),
    (-48.5, -22.7),
    (-47.0, -22.1),
    (-48.7, -23.9),
    (-47.4, -26.3),
    (-44.7, -24.5),
    (-39.6, -24.4),
    (-39.5, -25.5),
    (-37.7, -25.7),
    (-36.9, -25.0),
    (-37.5, -24.4),
    (-32.4, -24.0),
    (-32.3, -25.5),
    (-30.3, -25.6),
    (-30.2, -24.3),
    (-25.7, -24.0),
    (-25.1, -25.7),
    (-23.8, -25.3),
    (-24.4, -27.3),
    (-23.0, -28.5),
    (-15.4, -28.6),
    (-15.5, -26.4),
    (-11.9, -26.5),
    (-12.2, -27.5),
    (-9.4, -27.1),
    (-8.2, -29.8),
    (-4.1, -30.3),
    (-4.1, -26.8),
    (7.3, -26.8),
    (7.2, -30.1),
    (9.9, -30.1),
    (12.3, -28.1),
    (17.2, -28.4),
    (17.2, -26.3),
    (22.0, -26.2),
    (22.2, -28.5),
    (24.5, -28.6),
    (24.5, -27.6),
    (27.5, -26.8),
    (27.4, -25.8),
    (29.2, -25.8),
    (29.1, -28.4),
    (31.6, -28.3),
    (31.6, -25.8),
    (33.3, -25.7),
    (33.2, -26.8),
    (38.4, -25.1),
    (39.6, -25.7),
    (40.0, -24.8),
    (42.4, -24.9),
    (42.7, -25.8),
    (45.8, -24.3),
    (45.4, -22.5),
    (49.5, -25.0),
    (49.6, -24.0),
    (54.1, -23.1),
    (53.0, -22.2),
    (54.3, -19.4),
    (57.3, -21.4),
    (56.3, -17.8),
    (59.1, -17.3),
    (59.7, -18.5),
    (60.9, -17.7),
    (60.0, -16.7),
    (63.2, -13.2),
    (61.9, -13.2),
    (61.2, -10.5),
    (65.1, -10.0),
    (64.5, -8.4),
    (62.2, -7.9),
    (64.2, -6.1),
    (65.5, -6.6),
    (66.0, -5.2),
    (64.8, -5.0),
    (64.6, -2.1),
    (66.0, -1.4),
    (65.4, -0.2),
    (64.2, -0.8),
    (62.3, 1.2),
    (64.7, 3.4),
    (61.2, 3.7),
    (61.7, 6.2),
    (63.4, 6.6),
    (62.9, 8.4),
    (61.5, 8.1),
    (59.9, 10.0),
    (60.7, 11.2),
    (59.2, 12.1),
    (58.6, 10.9),
    (56.1, 11.1),
    (57.7, 12.8),
    (57.0, 14.7),
    (55.0, 14.4),
    (54.2, 12.8),
    (52.9, 15.0),
    (53.8, 16.1),
    (52.4, 17.3),
    (51.4, 16.1),
    (49.0, 16.9),
    (48.9, 18.4),
    (47.2, 18.2),
    (47.3, 16.5),
    (45.2, 15.4),
    (45.4, 17.4),
    (44.0, 19.0),
    (41.9, 17.1),
    (39.1, 17.0),
    (36.8, 18.9),
    (35.1, 17.4),
    (31.7, 17.1),
    (31.5, 19.2),
    (29.7, 20.5),
    (27.8, 19.2),
    (27.7, 16.8),
    (24.4, 16.7),
    (23.7, 21.8),
    (21.0, 21.1),
    (21.7, 19.2),
    (16.7, 19.0),
    (17.3, 23.4),
    (11.9, 24.1),
    (12.0, 23.3),
    (10.6, 23.2),
    (11.0, 24.0),
    (9.5, 24.3),
    (9.3, 29.0),
    (-0.1, 28.2),
    (-0.7, 29.0),
    (-4.0, 28.3),
    (-7.0, 29.2),
    (-7.0, 24.4),
    (-16.3, 24.4),
    (-16.1, 28.3),
    (-19.0, 29.2),
    (-20.1, 28.4),
    (-19.2, 25.5),
    (-20.5, 24.4),
    (-25.2, 25.0),
    (-26.1, 24.2),
    (-26.0, 22.1),
    (-24.9, 21.5),
    (-25.6, 17.2),
    (-30.2, 17.1),
    (-30.1, 18.8),
    (-31.0, 17.9),
    (-32.5, 18.5),
    (-32.8, 17.3),
    (-37.5, 17.1),
    (-36.7, 17.9),
    (-37.5, 18.7),
    (-39.8, 18.5),
    (-39.9, 17.1),
    (-44.9, 17.0),
    (-46.2, 18.9),
    (-47.3, 18.7),
    (-48.7, 16.5),
    (-47.1, 14.9),
    (-48.4, 15.4),
    (-49.3, 14.5),
    (-48.8, 12.1),
    (-53.6, 12.0),
    (-53.1, 14.6),
    (-55.9, 15.2),
    (-56.2, 12.0),
    (-58.4, 12.7),
];

/// Whether the cell lies inside the mapped footprint.
#[allow(clippy::needless_range_loop)]
fn inside(u: i32, v: i32) -> bool {
    let (x, y) = (f64::from(u) + 0.5, f64::from(v) + 0.5);
    let mut c = false;
    let mut j = OUTLINE.len() - 1;
    for i in 0..OUTLINE.len() {
        let ((xi, yi), (xj, yj)) = (OUTLINE[i], OUTLINE[j]);
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            c = !c;
        }
        j = i;
    }
    c
}

fn hash(a: i32, b: i32, c: i32) -> u32 {
    let mut h = (a as u32).wrapping_mul(0x9E37_79B1)
        ^ (b as u32).wrapping_mul(0x85EB_CA6B)
        ^ (c as u32).wrapping_mul(0xC2B2_AE35);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^ (h >> 13)
}

/// A wall block: smooth grey stone with a few darker ones, a brick plinth.
fn stone(u: i32, h: i32, v: i32) -> Part {
    if h < 2 {
        b(PLINTH)
    } else if hash(u, h, v).is_multiple_of(7) {
        b(WALL_ALT)
    } else {
        b(WALL)
    }
}

/// How a column ends at its top.
#[derive(Clone, Copy, PartialEq)]
enum Cap {
    /// Stone to the top.
    Flat,
    /// Roof ridge.
    Ridge,
    /// Roof slope rising towards the direction.
    Roof(Dir),
    /// Stone gable edge rising towards the direction.
    Gable(Dir),
}

/// A column of the building: stone up to `wall`, roof tiles above it up to `top`.
#[derive(Clone, Copy)]
struct Col {
    wall: i32,
    top: i32,
    cap: Cap,
}

/// The massing: walls and roofs as columns inside the outline, merged by height so roofs meet in valleys.
#[derive(Default)]
struct Massing {
    cols: HashMap<(i32, i32), Col>,
}

impl Massing {
    fn add(&mut self, u: i32, v: i32, wall: i32, top: i32, cap: Cap) {
        if !inside(u, v) {
            return;
        }
        let col = self.cols.entry((u, v)).or_insert(Col { wall, top, cap });
        if top > col.top {
            col.top = top;
            col.cap = cap;
        }
        col.wall = col.wall.max(wall);
        if col.wall > col.top {
            col.top = col.wall;
            col.cap = Cap::Flat;
        }
    }

    fn flat(&mut self, u: i32, v: i32, h: i32) {
        self.add(u, v, h, h, Cap::Flat);
    }
}

/// The design frame: u, h, v cells mapped onto a grid.
struct Model {
    g: Grid,
}

impl Model {
    fn set(&mut self, u: i32, h: i32, v: i32, part: Part) {
        self.g.set(u + UO, h + GY, v + VO, part);
    }

    fn clear(&mut self, u: i32, h: i32, v: i32) {
        self.g.clear(u + UO, h + GY, v + VO);
    }

    fn get(&self, u: i32, h: i32, v: i32) -> Option<Part> {
        self.g.get(u + UO, h + GY, v + VO)
    }
}

/// Direction a roof rises in, from the cell towards the line or point it climbs to.
fn towards(du: i32, dv: i32) -> Dir {
    if du.abs() >= dv.abs() {
        if du > 0 {
            Dir::E
        } else {
            Dir::W
        }
    } else if dv > 0 {
        Dir::S
    } else {
        Dir::N
    }
}

// ---------------------------------------------------------------------------------------------
// Massing: walls and roofs
// ---------------------------------------------------------------------------------------------

/// Stone wall top and roof top of the long body at distance `d` from the axis (or the apse centre):
/// the steep roof of the vessel, the lean-to of the inner aisle, the lower roof of the outer chapels.
fn zone(d: i32) -> Option<(i32, i32)> {
    match d {
        0..=7 => Some((VESSEL_WALL, VESSEL_EAVE + 2 * (7 - d))),
        8..=13 => {
            let top = 30 - (d - 8);
            Some((top - 2, top))
        }
        14..=23 => {
            let top = 21 - (d - 14) / 2;
            Some((top - 2, top))
        }
        _ => None,
    }
}

/// Nave, choir and the round east end with its ambulatory and chapel ring.
fn body(ms: &mut Massing) {
    for u in NAVE_U0..=CU + 23 {
        for v in -27..=20 {
            let (d, up) = if u <= CU {
                let dv = v - AX;
                (dv.abs(), if dv > 0 { Dir::N } else { Dir::S })
            } else {
                let (du, dv) = (u - CU, v - AX);
                (
                    f64::from(du * du + dv * dv).sqrt().round() as i32,
                    towards(-du, -dv),
                )
            };
            if let Some((wall, top)) = zone(d) {
                let cap = if d == 0 { Cap::Ridge } else { Cap::Roof(up) };
                ms.add(u, v, wall, top, cap);
            }
        }
    }
}

/// The transept: a steep gable across the nave with stone gable walls at the ends of the arms.
fn transept(ms: &mut Massing) {
    for u in TRANSEPT_U.0..=TRANSEPT_U.1 {
        let dt = if u < 1 {
            1 - u
        } else if u > 2 {
            u - 2
        } else {
            0
        };
        let top = RIDGE - 2 * dt;
        let up = if u < 1 { Dir::E } else { Dir::W };
        let north = (-40..0).find(|&v| inside(u, v)).unwrap_or(TRANSEPT_V.0);
        for v in north.max(TRANSEPT_V.0)..=TRANSEPT_V.1 {
            if v == north || v == TRANSEPT_V.1 {
                let cap = if dt == 0 { Cap::Flat } else { Cap::Gable(up) };
                ms.add(u, v, top - 1, top, cap);
            } else if dt == 0 {
                ms.add(u, v, VESSEL_WALL, top, Cap::Ridge);
            } else {
                ms.add(u, v, VESSEL_WALL, top, Cap::Roof(up));
            }
        }
    }
}

/// The west front: two tower shafts and the gabled facade between them.
fn front(ms: &mut Massing) {
    for u in WTOWER_U.0..=WTOWER_U.1 {
        for (v0, v1) in WTOWER_V {
            for v in v0..=v1 {
                ms.flat(u, v, WTOWER_SHAFT);
            }
        }
        for v in WTOWER_V[0].1 + 1..WTOWER_V[1].0 {
            let off = v + 4;
            let top = FRONT_PEAK - 2 * off.abs() + 1;
            let up = if off < 0 { Dir::S } else { Dir::N };
            let cap = if off == 0 { Cap::Flat } else { Cap::Gable(up) };
            ms.add(u, v, top - 1, top, cap);
        }
    }
}

/// The south tower shaft and the Golden Gate porch against the transept.
fn south_parts(ms: &mut Massing) {
    for u in STOWER_U.0..=STOWER_U.1 {
        for v in STOWER_V.0..=STOWER_V.1 {
            ms.flat(u, v, STOWER_SHAFT);
        }
    }
    for u in GATE_U.0..=GATE_U.1 {
        let off = (f64::from(u) + 0.5 - 1.0).abs();
        let top = (27.0 - 1.4 * off).round() as i32;
        let up = if f64::from(u) + 0.5 < 1.0 {
            Dir::E
        } else {
            Dir::W
        };
        for v in GATE_V.0..=GATE_V.1 {
            let cap = if off < 1.0 { Cap::Flat } else { Cap::Gable(up) };
            ms.add(u, v, top - 1, top.max(17), cap);
        }
    }
}

/// Roof tile of a south-facing slope: dark slate with diamonds of green copper (the patterned roof).
fn roof_stair(u: i32, top: i32, cap: Cap) -> Part {
    let Cap::Roof(d) = cap else { return b(LEAD) };
    if d == Dir::N && top >= 36 {
        let (a, c) = ((u + top / 2).rem_euclid(6), (u - top / 2).rem_euclid(6));
        if a == 0 || c == 0 {
            return stair(COPPER_STAIRS, d);
        }
    }
    stair(TILE_STAIRS, d)
}

/// Lays the massing out as blocks: stone, roof tiles, and the stair or ridge on top.
fn materialize(m: &mut Model, ms: &Massing) {
    for (&(u, v), col) in &ms.cols {
        m.set(u, -1, v, b(PLINTH));
        for h in 0..=col.wall {
            m.set(u, h, v, stone(u, h, v));
        }
        let gable = matches!(col.cap, Cap::Gable(_));
        for h in col.wall + 1..col.top {
            m.set(u, h, v, if gable { stone(u, h, v) } else { b(TILE) });
        }
        if col.top > col.wall {
            let part = match col.cap {
                Cap::Flat => stone(u, col.top, v),
                Cap::Ridge => b(LEAD),
                Cap::Roof(_) => roof_stair(u, col.top, col.cap),
                Cap::Gable(d) => stair(TRIM, d),
            };
            m.set(u, col.top, v, part);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Shapes and openings
// ---------------------------------------------------------------------------------------------

/// One layer of a square or chamfered section centred on `(cx, cz)` (cell-edge coordinates):
/// `half` is the half width, `corner` how far the diagonal reaches (>= 2 is a plain square).
fn section(m: &mut Model, (cx, cz): (f64, f64), half: f64, corner: f64, h: i32, part: Part) {
    let r = half.ceil() as i32 + 1;
    for u in cx.floor() as i32 - r..=cx.ceil() as i32 + r {
        for v in cz.floor() as i32 - r..=cz.ceil() as i32 + r {
            let (x, z) = (
                (f64::from(u) + 0.5 - cx).abs(),
                (f64::from(v) + 0.5 - cz).abs(),
            );
            if x <= half && z <= half && x + z <= half * corner {
                m.set(u, h, v, part);
            }
        }
    }
}

/// One round layer of radius `r` centred on `(cx, cz)`.
fn disc(m: &mut Model, (cx, cz): (f64, f64), r: f64, h: i32, part: Part) {
    let n = r.ceil() as i32 + 1;
    for u in cx.floor() as i32 - n..=cx.ceil() as i32 + n {
        for v in cz.floor() as i32 - n..=cz.ceil() as i32 + n {
            let (x, z) = (f64::from(u) + 0.5 - cx, f64::from(v) + 0.5 - cz);
            if x * x + z * z <= r * r {
                m.set(u, h, v, part);
            }
        }
    }
}

/// Walks inward from `start` along `step` at layer `h`, clears `depth` cells from the first solid
/// one and puts `fill` in the cell behind them.
fn punch(
    m: &mut Model,
    start: (i32, i32),
    step: (i32, i32),
    h: i32,
    depth: i32,
    fill: Option<Part>,
) {
    let (mut u, mut v) = start;
    for _ in 0..64 {
        if m.get(u, h, v).is_some() {
            for k in 0..depth {
                m.clear(u + step.0 * k, h, v + step.1 * k);
            }
            if let Some(f) = fill {
                let (fu, fv) = (u + step.0 * depth, v + step.1 * depth);
                if m.get(fu, h, fv).is_some() {
                    m.set(fu, h, fv, f);
                }
            }
            return;
        }
        u += step.0;
        v += step.1;
    }
}

/// A pointed window `w` cells wide along `lat`, from layer `h0` to `h1`, cut into the first wall met
/// walking from `start` along `step`, glazed one cell deeper.
fn lancet(
    m: &mut Model,
    start: (i32, i32),
    step: (i32, i32),
    lat: (i32, i32),
    w: i32,
    (h0, h1): (i32, i32),
    fill: Part,
) {
    let at = |k: i32| (start.0 + lat.0 * k, start.1 + lat.1 * k);
    for k in 0..w {
        for h in h0..=h1 {
            punch(m, at(k), step, h, 1, Some(fill));
        }
    }
    if w >= 3 {
        for k in 1..w - 1 {
            punch(m, at(k), step, h1 + 1, 1, Some(fill));
        }
    }
    if w >= 5 {
        for k in 2..w - 2 {
            punch(m, at(k), step, h1 + 2, 1, Some(fill));
        }
    }
}

/// A window on a radial wall of the apse, `w` cells wide, at the polar angle `ang`.
fn polar_window(m: &mut Model, ang: f64, (h0, h1): (i32, i32), fill: Part) {
    let ray = |a: f64, h: i32| {
        let mut r = 34.0;
        while r > 2.0 {
            let (u, v) = (
                CU + (r * a.cos()).round() as i32,
                AX + (r * a.sin()).round() as i32,
            );
            if m.get(u, h, v).is_some() {
                return Some((u, v, r));
            }
            r -= 0.5;
        }
        None
    };
    let mut cuts = Vec::new();
    for h in h0..=h1 {
        for da in [-0.1_f64, 0.0, 0.1] {
            if let Some((u, v, r)) = ray(ang + da, h) {
                let inner = (
                    CU + ((r - 1.2) * (ang + da).cos()).round() as i32,
                    AX + ((r - 1.2) * (ang + da).sin()).round() as i32,
                );
                cuts.push((u, h, v, inner));
            }
        }
    }
    for (u, h, v, (iu, iv)) in cuts {
        m.clear(u, h, v);
        if m.get(iu, h, iv).is_some() {
            m.set(iu, h, iv, fill);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Sides: piers, flying buttresses and windows
// ---------------------------------------------------------------------------------------------

/// A buttress pier of three by three cells at `(uc, vc)` with a slender pinnacle on top.
fn pier(m: &mut Model, uc: i32, vc: i32) {
    for u in uc - 1..=uc + 1 {
        for v in vc - 1..=vc + 1 {
            if !inside(u, v) {
                continue;
            }
            let top = if u == uc && v == vc { 38 } else { 33 };
            for h in -1..=top {
                m.set(u, h, v, stone(u, h, v));
            }
        }
    }
    if inside(uc, vc) {
        m.set(uc, 39, vc, stair(TRIM, Dir::N));
        m.set(uc, 39, vc, b(WALL));
        m.set(uc, 40, vc, Part::Slab(SLAB, false));
        m.set(uc, 41, vc, b(LIGHTNING_ROD));
    }
}

/// A flying buttress from the pier at `from` up to the clerestory wall at `to`: two cells thick,
/// rising from `h0` to `h1` with a stair on top of every step.
fn flyer(m: &mut Model, from: (f64, f64), to: (f64, f64), (h0, h1): (i32, i32)) {
    let len = ((to.0 - from.0).powi(2) + (to.1 - from.1).powi(2)).sqrt();
    let steps = (len * 2.0).ceil() as i32;
    let toward = towards(
        (to.0 - from.0).round() as i32 * 4,
        (to.1 - from.1).round() as i32 * 4,
    );
    let (mut last, mut prev_h) = ((i32::MIN, i32::MIN), -1);
    for k in 0..=steps {
        let t = f64::from(k) / f64::from(steps);
        let cell = (
            (from.0 + (to.0 - from.0) * t).floor() as i32,
            (from.1 + (to.1 - from.1) * t).floor() as i32,
        );
        if cell == last {
            continue;
        }
        last = cell;
        let h = h0 + (f64::from(h1 - h0) * t).round() as i32;
        m.set(cell.0, h - 1, cell.1, b(WALL));
        m.set(
            cell.0,
            h,
            cell.1,
            if h != prev_h {
                stair(TRIM, toward)
            } else {
                b(WALL)
            },
        );
        prev_h = h;
    }
}

/// Whether bay `u` lies where a side wall is free of the transept and the south tower.
fn bay_free(u: i32, south: bool) -> bool {
    !(TRANSEPT_U.0 - 2..=TRANSEPT_U.1 + 2).contains(&u)
        && !(south && (STOWER_U.0 - 3..=STOWER_U.1 + 1).contains(&u))
}

/// Piers with flyers along the straight nave and choir, with clerestory and chapel windows between.
fn straight_sides(m: &mut Model) {
    let mut bays: Vec<i32> = vec![-45, -37, -29, -21, -13];
    bays.extend([13, 21, 29, 37]);
    for uc in bays {
        for sgn in [-1, 1] {
            let south = sgn > 0;
            if !bay_free(uc, south) {
                continue;
            }
            let vp = AX + sgn * 19;
            pier(m, uc, vp);
            flyer(
                m,
                (f64::from(uc) + 0.5, f64::from(vp) + 0.5),
                (f64::from(uc) + 0.5, f64::from(AX + sgn * 8) + 0.5),
                (33, 37),
            );
            for w in [uc + 3, uc + 4, uc + 5] {
                let _ = w;
            }
            let start_v = AX + sgn * 34;
            let step = (0, -sgn);
            let glass = b(GLASS_DARK);
            lancet(m, (uc + 3, start_v), step, (1, 0), 3, (31, 37), glass);
            lancet(m, (uc + 3, start_v), step, (1, 0), 3, (6, 13), glass);
            // The inner aisle's own window, where its wall steps up between the roofs.
            lancet(m, (uc + 3, start_v), step, (1, 0), 3, (22, 24), glass);
        }
    }
}

/// Piers, flyers and windows round the apse.
fn apse_sides(m: &mut Model) {
    let polar = |r: f64, a: f64| {
        (
            f64::from(CU) + 0.5 + r * a.cos(),
            f64::from(AX) + 0.5 + r * a.sin(),
        )
    };
    let step = 30.0_f64.to_radians();
    for k in -3..=3 {
        let ang = f64::from(k) * step;
        let mut r = 19.0;
        let (mut pu, mut pv) = polar(r, ang);
        while !inside(pu.floor() as i32, pv.floor() as i32) && r > 14.0 {
            r -= 1.0;
            (pu, pv) = polar(r, ang);
        }
        pier(m, pu.floor() as i32, pv.floor() as i32);
        flyer(m, (pu, pv), polar(8.0, ang), (33, 37));
    }
    for k in -3..3 {
        let ang = (f64::from(k) + 0.5) * step;
        polar_window(m, ang, (31, 37), b(GLASS_DARK));
        polar_window(m, ang, (22, 24), b(GLASS_DARK));
        polar_window(m, ang, (6, 13), b(GLASS_DARK));
    }
}

// ---------------------------------------------------------------------------------------------
// Transept ends and the Golden Gate
// ---------------------------------------------------------------------------------------------

/// A pointed arch opening in the south face, `half` cells either side of `centre`, springing at `spring`.
fn arch_south(m: &mut Model, centre: i32, half: i32, spring: i32, depth: i32) {
    let start_v = GATE_V.1 + 6;
    for lat in centre - half..=centre + half {
        for h in 0..=spring {
            punch(m, (lat, start_v), (0, -1), h, depth, None);
        }
    }
    for k in 1..=half {
        let w = half - k;
        for lat in centre - w..=centre + w {
            punch(m, (lat, start_v), (0, -1), spring + k, depth, None);
        }
        for side in [centre - w - 1, centre + w + 1] {
            let d = if side < centre { Dir::E } else { Dir::W };
            let v = (GATE_V.0..=GATE_V.1 + 1)
                .rev()
                .find(|&v| m.get(side, spring + k, v).is_some());
            if let Some(v) = v {
                m.set(side, spring + k, v, hung(TRIM, d));
            }
        }
    }
}

/// The Golden Gate: three pointed arches in a porch with a mosaic gable, dark doors, gilded tympana.
fn golden_gate(m: &mut Model) {
    for (centre, half, spring) in [(0, 3, 9), (-5, 1, 6), (6, 1, 6)] {
        arch_south(m, centre, half, spring, 3);
        for lat in centre - half..=centre + half {
            for h in 0..=spring.max(6) - 2 {
                if h < 5 {
                    m.set(lat, h, GATE_V.1 - 3, b(DARK_OAK_PLANKS));
                }
            }
        }
    }
    // Gold mosaic above the main arch and in the gable, flecked with green and red.
    for u in -4..=5 {
        for h in 14..=24 {
            if (u as f64 + 0.5 - 1.0).abs() * 1.4 + f64::from(h - 14) < 12.0 {
                let v = (GATE_V.0..=GATE_V.1 + 1)
                    .rev()
                    .find(|&v| m.get(u, h, v).is_some());
                if let Some(v) = v {
                    let pick = hash(u, h, 7) % 9;
                    let tile = match pick {
                        0 => b(COPPER),
                        1 => b(RED_TERRACOTTA),
                        2 | 3 => b(YELLOW_TERRACOTTA),
                        _ => b(GOLD_BLOCK),
                    };
                    m.set(u, h, v, tile);
                }
            }
        }
    }
    // Cornice course under the gable and corner pinnacles.
    for u in GATE_U.0..=GATE_U.1 {
        let v = (GATE_V.0..=GATE_V.1 + 1)
            .rev()
            .find(|&v| m.get(u, 16, v).is_some());
        if let Some(v) = v {
            m.set(u, 16, v + 1, hung(TRIM, Dir::N));
        }
    }
    for u in [GATE_U.0, GATE_U.1] {
        for h in 17..=24 {
            m.set(u, h, GATE_V.1, b(WALL));
        }
        m.set(u, 25, GATE_V.1, b(LIGHTNING_ROD));
    }
}

/// Windows high in the two transept gables, above the porch on the south.
fn transept_ends(m: &mut Model) {
    let glass = b(GLASS_DARK);
    for (start_v, step) in [(-34, (0, 1)), (36, (0, -1))] {
        for u0 in [-3, 0, 3] {
            lancet(m, (u0, start_v), step, (1, 0), 2, (30, 40), glass);
        }
        lancet(m, (-4, start_v), step, (1, 0), 11, (44, 44), glass);
    }
}

// ---------------------------------------------------------------------------------------------
// West front
// ---------------------------------------------------------------------------------------------

/// Pointed portal in the west face: recess, dark doors, tympanum.
fn west_portal(m: &mut Model, centre: i32, half: i32, spring: i32) {
    let start = WTOWER_U.0 - 5;
    for lat in centre - half..=centre + half {
        for h in 0..=spring {
            punch(m, (start, lat), (1, 0), h, 2, None);
        }
    }
    for k in 1..=half {
        let w = half - k;
        for lat in centre - w..=centre + w {
            punch(m, (start, lat), (1, 0), spring + k, 2, None);
        }
    }
    for lat in centre - half..=centre + half {
        for h in 0..spring - 2 {
            m.set(WTOWER_U.0 + 2, h, lat, b(DARK_OAK_PLANKS));
        }
        for h in spring - 2..=spring {
            m.set(WTOWER_U.0 + 2, h, lat, b(POLISHED_DIORITE));
        }
    }
}

/// A rose window in the west face, centred on the axis: ring, spokes and stained glass.
fn west_rose(m: &mut Model, ch: i32, radius: f64) {
    let start = WTOWER_U.0 - 5;
    let c = f64::from(AX) + 0.5;
    let r = radius.ceil() as i32 + 1;
    for dv in -r..=r {
        for dh in -r..=r {
            let (x, y) = (f64::from(dv) + 0.5 - 0.5, f64::from(dh));
            let dist = (x * x + y * y).sqrt();
            if dist > radius + 0.4 {
                continue;
            }
            let v = (c - 0.5).floor() as i32 + dv;
            let h = ch + dh;
            if dist > radius - 1.0 {
                punch(m, (start, v), (1, 0), h, 0, None);
                continue;
            }
            let ang = y.atan2(x).to_degrees().rem_euclid(360.0);
            let spoke = (ang + 15.0).rem_euclid(30.0) < 8.0 && dist > 1.4;
            let sector = ((ang + 15.0) / 30.0) as i32 % 12;
            let glass = if spoke {
                b(POLISHED_DIORITE)
            } else if dist < 1.6 {
                b(YELLOW_STAINED_GLASS)
            } else if dist < radius * 0.6 {
                b(if sector % 2 == 0 {
                    RED_STAINED_GLASS
                } else {
                    BLUE_STAINED_GLASS
                })
            } else {
                b(if sector % 2 == 0 {
                    BLUE_STAINED_GLASS
                } else {
                    LIGHT_BLUE_STAINED_GLASS
                })
            };
            punch(m, (start, v), (1, 0), h, 1, Some(glass));
        }
    }
}

/// One west tower: belfry stage, balustrade, corner pinnacles and the pierced stone spire.
fn west_tower(m: &mut Model, (v0, v1): (i32, i32)) {
    let c = (
        f64::from(WTOWER_U.0 + WTOWER_U.1 + 1) / 2.0,
        f64::from(v0 + v1 + 1) / 2.0,
    );
    let half = f64::from(WTOWER_U.1 - WTOWER_U.0 + 1) / 2.0;
    let north = v1 < AX;
    // Windows on the west face and the outer face, then the louvred belfry.
    let glass = b(GLASS_DARK);
    let bars = Part::Joined(IRON_BARS);
    let outer_start = if north {
        (WTOWER_U.0 + 2, -34)
    } else {
        (WTOWER_U.0 + 2, 34)
    };
    let outer_step = if north { (0, 1) } else { (0, -1) };
    for (a, z) in [(8, 17), (24, 33), (38, 46)] {
        lancet(
            m,
            (WTOWER_U.0 - 5, v0 + 3),
            (1, 0),
            (0, 1),
            2,
            (a, z),
            glass,
        );
        lancet(
            m,
            (WTOWER_U.0 - 5, v1 - 4),
            (1, 0),
            (0, 1),
            2,
            (a, z),
            glass,
        );
        lancet(m, outer_start, outer_step, (1, 0), 2, (a, z), glass);
        lancet(
            m,
            (outer_start.0 + 5, outer_start.1),
            outer_step,
            (1, 0),
            2,
            (a, z),
            glass,
        );
    }
    lancet(
        m,
        (WTOWER_U.0 - 5, v0 + 2),
        (1, 0),
        (0, 1),
        6,
        (49, 55),
        bars,
    );
    lancet(m, outer_start, outer_step, (1, 0), 6, (49, 55), bars);
    // String course, then the upper stage set back by one cell, with balustrade and pinnacles.
    for u in WTOWER_U.0..=WTOWER_U.1 {
        for v in v0..=v1 {
            let edge = u == WTOWER_U.0 || u == WTOWER_U.1 || v == v0 || v == v1;
            if edge && inside(u, v) {
                m.set(
                    u,
                    WTOWER_SHAFT + 1,
                    v,
                    hung(TRIM, towards(u - WTOWER_U.0 - 5, 0)),
                );
                m.set(u, WTOWER_SHAFT + 1, v, b(WALL));
            }
        }
    }
    for h in WTOWER_SHAFT + 2..=WTOWER_SHAFT + 3 {
        section(m, c, half - 1.0, 9.0, h, b(WALL));
    }
    for u in WTOWER_U.0..=WTOWER_U.1 {
        for v in v0..=v1 {
            let edge = u == WTOWER_U.0 || u == WTOWER_U.1 || v == v0 || v == v1;
            let corner = (u == WTOWER_U.0 || u == WTOWER_U.1) && (v == v0 || v == v1);
            if edge && inside(u, v) {
                if corner {
                    for h in WTOWER_SHAFT + 2..=WTOWER_SHAFT + 7 {
                        m.set(u, h, v, b(WALL));
                    }
                    m.set(u, WTOWER_SHAFT + 8, v, b(LIGHTNING_ROD));
                } else {
                    m.set(u, WTOWER_SHAFT + 2, v, Part::Joined(RAIL));
                }
            }
        }
    }
    // Octagonal spire, a stone needle from the balustrade to the top.
    let base = WTOWER_SHAFT + 4;
    for h in base..=WTOWER_TOP {
        let t = f64::from(h - base) / f64::from(WTOWER_TOP - base);
        let r = 3.6 * (1.0 - t).powf(0.9) + 0.6;
        let band = (h - base) % 6 == 5;
        section(
            m,
            c,
            r,
            1.45,
            h,
            if band {
                b(STONE_BRICKS)
            } else {
                stone(h, h, h)
            },
        );
    }
    // The gilded tip starts on the needle's top layer, so it sits on the stone and not above a gap.
    for dh in -1..2 {
        section(m, c, 0.5, 9.0, WTOWER_TOP + 1 + dh, b(GOLD_BLOCK));
    }
    smooth(m, base, WTOWER_TOP);
}

/// Turns the exposed top edge of every tapering step between layers `h0` and `h1` into a stair that
/// climbs towards the next layer, so a spire reads as a slope and not a stack of terraces.
fn smooth(m: &mut Model, h0: i32, h1: i32) {
    let mut edits = Vec::new();
    for (&(x, y, z), part) in &m.g.cells {
        let h = y - GY;
        if !(h0..h1).contains(&h) || !matches!(part, Part::Block(_)) {
            continue;
        }
        let (u, v) = (x - UO, z - VO);
        if m.get(u, h + 1, v).is_some() {
            continue;
        }
        let next: Vec<Dir> = Dir::ALL
            .iter()
            .copied()
            .filter(|d| {
                let (dx, dz) = d.step();
                m.get(u + dx, h + 1, v + dz).is_some()
            })
            .collect();
        if next.len() == 1 {
            edits.push((u, h, v, next[0]));
        }
    }
    for (u, h, v, d) in edits {
        m.set(u, h, v, stair(TRIM, d));
    }
}

/// The west facade: three portals, the rose window, the gallery band and the twin towers.
fn west_front(m: &mut Model) {
    let axis_v = AX - 1;
    west_portal(m, axis_v - 1, 2, 9);
    west_portal(m, axis_v - 7, 1, 6);
    west_portal(m, axis_v + 6, 1, 6);
    west_rose(m, 36, 5.0);
    // Gallery band under the gable and tracery windows beside the rose.
    for v in WTOWER_V[0].1 + 1..WTOWER_V[1].0 {
        if let Some(h) = (0..60).rev().find(|&h| m.get(WTOWER_U.0, h, v).is_some()) {
            let _ = h;
        }
        m.set(WTOWER_U.0 - 1, 20, v, hung(TRIM, Dir::E));
        m.set(WTOWER_U.0 - 1, 28, v, hung(TRIM, Dir::E));
    }
    for t in WTOWER_V {
        west_tower(m, t);
    }
}

// ---------------------------------------------------------------------------------------------
// South tower with the baroque helm
// ---------------------------------------------------------------------------------------------

/// The Great South Tower: Gothic shaft, Renaissance gallery and stage, baroque green copper helm.
fn south_tower(m: &mut Model) {
    let c = (
        f64::from(STOWER_U.0 + STOWER_U.1 + 1) / 2.0,
        f64::from(STOWER_V.0 + STOWER_V.1 + 1) / 2.0,
    );
    let glass = b(GLASS_DARK);
    let bars = Part::Joined(IRON_BARS);
    // Lancets on the south and west faces, string courses and corner buttress lines.
    for (a, z) in [(10, 19), (24, 33)] {
        for u0 in [STOWER_U.0 + 3, STOWER_U.0 + 14] {
            lancet(m, (u0, STOWER_V.1 + 8), (0, -1), (1, 0), 3, (a, z), glass);
        }
        lancet(
            m,
            (STOWER_U.0 - 6, STOWER_V.0 + 12),
            (1, 0),
            (0, 1),
            3,
            (a, z),
            glass,
        );
    }
    for h in [14, 30, STOWER_SHAFT - 1] {
        for u in STOWER_U.0..=STOWER_U.1 {
            for v in STOWER_V.0..=STOWER_V.1 {
                if (u == STOWER_U.0 || u == STOWER_U.1 || v == STOWER_V.0 || v == STOWER_V.1)
                    && m.get(u, h, v).is_some()
                {
                    m.set(u, h, v, b(STONE_BRICKS));
                }
            }
        }
    }
    // Stage two: an octagonal-cornered belfry set in by one cell, louvred openings on three faces.
    for h in STOWER_SHAFT + 1..=57 {
        section(m, c, 9.0, 1.6, h, stone(h, h, h));
    }
    for (u0, v0, step, lat) in [
        (STOWER_U.0 + 7, STOWER_V.1 + 8, (0, -1), (1, 0)),
        (STOWER_U.0 - 6, STOWER_V.0 + 7, (1, 0), (0, 1)),
    ] {
        lancet(m, (u0, v0), step, lat, 5, (47, 55), bars);
    }
    // Renaissance gallery: corbelled platform, balustrade, corner pinnacles.
    section(m, c, 10.0, 9.0, 58, b(WALL));
    section(m, c, 10.0, 9.0, 59, b(WALL));
    let edge = |u: i32, v: i32| {
        let (x, z) = (
            (f64::from(u) + 0.5 - c.0).abs(),
            (f64::from(v) + 0.5 - c.1).abs(),
        );
        x > 9.0 || z > 9.0
    };
    for u in STOWER_U.0..=STOWER_U.1 {
        for v in STOWER_V.0..=STOWER_V.1 {
            if edge(u, v) && inside(u, v) {
                let corner =
                    (u == STOWER_U.0 || u == STOWER_U.1) && (v == STOWER_V.0 || v == STOWER_V.1);
                if corner {
                    for h in 60..=64 {
                        m.set(u, h, v, b(WALL));
                    }
                    m.set(u, 65, v, b(LIGHTNING_ROD));
                } else {
                    m.set(u, 60, v, Part::Joined(RAIL));
                }
            }
        }
    }
    // Octagonal lantern stage with round-headed dark arches and a clock face on the south.
    for h in 60..=70 {
        section(m, c, 6.5, 1.55, h, stone(h, h, h));
    }
    for h in [60, 66, 70] {
        section(m, c, 6.5, 1.55, h, b(STONE_BRICKS));
    }
    for (du, dv) in [(0.0, 6.5), (0.0, -6.5), (6.5, 0.0), (-6.5, 0.0)] {
        for h in 62..=68 {
            for o in [-1.0, 0.0] {
                let (x, z) = if du == 0.0 {
                    (c.0 + o + 0.5 - 0.5, c.1 + dv)
                } else {
                    (c.0 + du, c.1 + o)
                };
                let (u, v) = ((x - 0.5).floor() as i32 + 1, (z - 0.5).floor() as i32 + 1);
                let w = if du == 0.0 {
                    (u, if dv > 0.0 { v - 1 } else { v })
                } else {
                    (if du > 0.0 { u - 1 } else { u }, v)
                };
                if m.get(w.0, h, w.1).is_some() {
                    m.set(
                        w.0,
                        h,
                        w.1,
                        if h == 62 && dv > 0.0 {
                            b(GOLD_BLOCK)
                        } else {
                            glass
                        },
                    );
                }
            }
        }
    }
    // Cornice ring under the helm.
    section(m, c, 7.5, 1.6, 71, Part::Slab(SLAB, false));
    section(m, c, 7.0, 1.6, 72, b(WALL));
    helm(m, c);
}

/// The baroque helm in green copper: a swelling hood, a pierced lantern, a small onion and the cross.
fn helm(m: &mut Model, c: (f64, f64)) {
    const HOOD: [f64; 12] = [7.4, 7.9, 8.0, 7.8, 7.3, 6.6, 5.7, 4.8, 4.0, 3.5, 3.2, 3.1];
    for (i, r) in HOOD.iter().enumerate() {
        disc(m, c, *r, 73 + i as i32, b(COPPER));
    }
    // Gilded band at the foot of the hood.
    disc(m, c, 8.0, 74, b(GOLD_BLOCK));
    disc(m, c, 7.3, 74, b(COPPER));
    // Lantern: four gilded posts, dark glass between them, a gold cornice.
    for h in 85..=92 {
        section(m, c, 3.0, 9.0, h, b(GLASS_DARK));
        for (dx, dz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let (u, v) = (
                (c.0 + dx * 2.5 - 0.5).round() as i32,
                (c.1 + dz * 2.5 - 0.5).round() as i32,
            );
            m.set(u, h, v, b(GOLD_BLOCK));
        }
    }
    for h in 85..=92 {
        section(m, c, 2.0, 9.0, h, b(COPPER));
    }
    section(m, c, 4.0, 9.0, 93, b(GOLD_BLOCK));
    // Small onion dome above the lantern.
    const ONION: [f64; 9] = [3.8, 4.2, 4.2, 3.8, 3.2, 2.5, 1.8, 1.2, 0.8];
    for (i, r) in ONION.iter().enumerate() {
        disc(m, c, *r, 94 + i as i32, b(COPPER));
    }
    // Ball and cross, gilded.
    let (u, v) = ((c.0 - 0.5).floor() as i32, (c.1 - 0.5).floor() as i32);
    for du in 0..2 {
        for dv in 0..2 {
            for h in 103 - 3..=TOP - 1 {
                m.set(u + du, h, v + dv, b(GOLD_BLOCK));
            }
        }
    }
    for du in -1..=2 {
        m.set(u + du, TOP - 2, v, b(GOLD_BLOCK));
    }
    m.set(u, TOP, v, b(GOLD_BLOCK));
}

/// The flèche over the crossing: stone lantern, then a slim copper spire to 80 m.
fn fleche(m: &mut Model) {
    let c = (2.0, f64::from(AX) + 0.5);
    for h in RIDGE - 2..=RIDGE + 7 {
        section(m, c, 2.0, 9.0, h, stone(h, h, 0));
    }
    for h in RIDGE + 8..=79 {
        let t = f64::from(h - RIDGE - 8) / f64::from(79 - RIDGE - 8);
        let r = (1.9 * (1.0 - t)).max(0.5);
        section(m, c, r, 9.0, h, b(COPPER));
    }
    section(m, c, 0.5, 9.0, 80, b(GOLD_BLOCK));
    smooth(m, RIDGE + 8, 79);
}

// ---------------------------------------------------------------------------------------------
// Finish
// ---------------------------------------------------------------------------------------------

/// Removes cells buried at least two deep in solid blocks, leaving a thick shell.
fn hollow(g: &mut Grid) {
    let solid = |g: &Grid, x: i32, y: i32, z: i32| matches!(g.get(x, y, z), Some(Part::Block(_)));
    let mut gone = Vec::new();
    for (&(x, y, z), part) in &g.cells {
        if !matches!(part, Part::Block(_)) {
            continue;
        }
        let deep = [
            (1, 0, 0),
            (-1, 0, 0),
            (0, 1, 0),
            (0, -1, 0),
            (0, 0, 1),
            (0, 0, -1),
        ]
        .iter()
        .all(|&(dx, dy, dz)| {
            solid(g, x + dx, y + dy, z + dz) && solid(g, x + 2 * dx, y + 2 * dy, z + 2 * dz)
        });
        if deep {
            gone.push((x, y, z));
        }
    }
    let mut removed = std::collections::HashMap::new();
    for (x, y, z) in gone {
        if let Some(p) = g.get(x, y, z) {
            removed.insert((x, y, z), p);
        }
        g.clear(x, y, z);
    }
    // A wall or tier set in from the edge of the mass below sat on cells the hollowing took: give them back.
    restore_under_floating(g, &removed, GY);
}

pub fn build() -> PalettizedSchematic {
    let mut ms = Massing::default();
    body(&mut ms);
    transept(&mut ms);
    front(&mut ms);
    south_parts(&mut ms);
    let mut m = Model { g: Grid::default() };
    materialize(&mut m, &ms);
    straight_sides(&mut m);
    apse_sides(&mut m);
    transept_ends(&mut m);
    golden_gate(&mut m);
    west_front(&mut m);
    south_tower(&mut m);
    fleche(&mut m);
    hollow(&mut m.g);
    let (mut g, anchor) = turn(&m.g, TURN_DEG, (f64::from(UO), f64::from(VO)));
    // Flyers and thin ribs the turn left touching the rest only at an edge: bridge each such group.
    tie_small(&mut g, GY, 60);
    eprintln!("ANCHOR {anchor:?}");
    finish(&g)
}
