//! Palatul Victoria / Victoria Palace (Bucharest, Q1677897) at one block per metre, x east, y up, z south.
//!
//! Seat of the Romanian Government, Piata Victoriei 1. Duiliu Marcu's essentialised-classical palace,
//! begun 1937, finished 1952 (en/ro Wikipedia): a long front with a colonnade of slim piers over an
//! arcaded ground level, two recessed top floors, end pavilions with relief panels, travertine cladding
//! (first Carrara marble, re-clad in travertine after the 1944 bombing). Behind the front block three
//! wings run back and enclose two courtyards, each with a lower inner block.
//!
//! Dimensions and heights come from the OSM building parts (the way tagged Q1677897 plus the
//! `building:part` ways listed in `OSM_IDS`): about 97 m along the front and 66 m deep with the
//! porte-cochere; the colonnade is 20 m, the front wall 23 m, the main body 30 m, the roof blocks 33 and
//! 34 m, the courtyard blocks 14 m, the porte-cochere 9 m. The front faces west-north-west onto
//! Piata Victoriei; its line runs 85.8 degrees east toward south (4.2 degrees off north-south).
//! The model is built square, front toward +z (v), front line along +x (u), then turned 85.8 degrees
//! by `kit::turn` about the outline centroid.

use super::kit::*;

/// Outline centroid (OSM way 23554419) the anchor is pinned to.
pub const LAT: f64 = 44.452824;
pub const LON: f64 = 26.087382;
/// OSM elements the model replaces besides those tagged `wikidata=Q1677897` (the building:part ways).
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 1516914665),
    ("way", 1516952164),
    ("way", 1516952165),
    ("way", 1516977740),
    ("way", 1516977741),
    ("way", 1516977742),
    ("way", 1516977743),
    ("way", 1516977744),
    ("way", 1516977745),
    ("way", 1516977746),
    ("way", 1516977747),
    ("way", 1516914666),
    ("way", 1516914667),
    ("way", 1516914668),
    ("way", 1516914669),
    ("way", 1516952163),
    ("way", 1517384034),
    ("way", 1517384035),
    ("way", 1517384036),
    ("way", 1517384037),
    ("way", 1517169340),
    ("way", 1517169341),
    ("way", 1517169342),
    ("way", 1517169343),
    ("way", 1517169344),
    ("way", 1517169345),
    ("way", 1517169346),
    ("way", 1517169347),
    ("way", 1517169348),
    ("way", 1517169349),
    ("way", 1517169350),
    ("way", 1517169351),
    ("way", 1517169352),
    ("way", 1517169353),
    ("way", 1517169354),
    ("way", 1517169355),
    ("way", 1517169356),
];
/// Model XZ that lands on (`LAT`, `LON`).
pub const ANCHOR_X: f64 = 32.0;
pub const ANCHOR_Z: f64 = 50.0;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 2;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 40.0;
pub const SUPPRESS_HALF_Z: f64 = 52.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 60;
pub const HEIGHT: i32 = 42;

/// Clockwise turn (degrees, east toward south) of the square model onto the real front line.
const TURN_DEG: f64 = 85.8;
/// Square frame: model x = u + OX, z = v + OZ; u along the front (north to south), v toward the front.
const OX: i32 = 50;
const OZ: i32 = 38;

const TRAVERTINE: Block = SMOOTH_SANDSTONE;
const TRIM: Block = CUT_SANDSTONE;
const BASE: Block = CUT_SANDSTONE;
const ROOF: Block = SMOOTH_STONE;

/// Solid masses `(u0, u1, v0, v1, height m)`: the 23 m front wall, the 30 m body and wings, the 20 m
/// end pavilions and end strips, and the 14 m courtyard blocks.
const MASSES: [(f64, f64, f64, f64, i32); 14] = [
    (-43.0, 43.7, 5.5, 11.4, 23),
    (-43.0, 43.7, -4.6, 5.5, 30),
    (-43.0, -27.7, -36.5, -4.6, 30),
    (-6.1, 6.8, -32.9, -4.6, 30),
    (26.8, 43.7, -36.5, -4.6, 30),
    (-46.4, -43.0, -36.2, 17.5, 20),
    (43.7, 47.0, -36.7, 17.5, 20),
    (-46.4, -36.0, 11.4, 17.5, 20),
    (34.1, 47.0, 11.4, 17.5, 20),
    (-36.0, 34.1, 11.4, 12.9, 20),
    (-27.7, -6.1, -29.6, -18.2, 14),
    (-27.7, -24.5, -18.2, -4.6, 14),
    (-9.6, -6.1, -18.2, -4.6, 14),
    (-27.7, -6.1, -29.6, -29.0, 14),
];
/// The second courtyard's U block, same shape.
const MASSES2: [(f64, f64, f64, f64, i32); 4] = [
    (6.8, 26.8, -29.7, -18.5, 14),
    (6.8, 9.1, -18.5, -5.8, 14),
    (23.9, 26.8, -18.5, -5.8, 14),
    (6.8, 26.8, -29.7, -29.0, 14),
];
/// Roof blocks above the 30 m body: the two wing towers, the middle one, the 34 m central block.
const PENTHOUSES: [(f64, f64, f64, f64, i32); 4] = [
    (-36.3, -27.7, -21.9, 4.8, 33),
    (27.4, 35.9, -22.8, 3.9, 33),
    (-5.1, 6.3, -16.1, -2.5, 33),
    (-9.3, 9.9, -2.5, 2.9, 34),
];
/// Centres (u) of the 17 slim piers of the front colonnade (OSM ways 1517169340-56), at v 14.3 to 15.8.
const PIERS: [f64; 17] = [
    -31.1, -27.1, -23.3, -19.8, -16.0, -12.5, -8.7, -4.9, -1.2, 2.5, 6.5, 10.3, 13.8, 17.5, 21.4,
    25.0, 29.4,
];
/// Colonnade: u range of the front and v range of its piers; entablature height (m).
const COL_U: (f64, f64) = (-36.0, 34.1);
const COL_H: i32 = 20;
/// Porte-cochere (OSM way 1516914666): u and v range, 9 m high, front pillars (u) at v 29.
const PORCH: (f64, f64, f64, f64) = (-9.0, 6.8, 17.5, 29.7);
const PORCH_PILLARS: [f64; 4] = [-8.5, -4.4, 1.3, 6.2];

fn in_rect(r: (f64, f64, f64, f64), x: i32, z: i32) -> bool {
    let (u, v) = (f64::from(x - OX) + 0.5, f64::from(z - OZ) + 0.5);
    u >= r.0 && u < r.1 && v >= r.2 && v < r.3
}

/// Cells (x, z) whose centre is inside the rectangle, in the square frame.
fn cells(r: (f64, f64, f64, f64)) -> Vec<(i32, i32)> {
    let mut out = Vec::new();
    for x in (OX + r.0.floor() as i32 - 1)..=(OX + r.1.ceil() as i32 + 1) {
        for z in (OZ + r.2.floor() as i32 - 1)..=(OZ + r.3.ceil() as i32 + 1) {
            if in_rect(r, x, z) {
                out.push((x, z));
            }
        }
    }
    out
}

fn gy(h: i32) -> i32 {
    GROUND_Y + h
}

/// Fills the solid masses (all stories in travertine) and the foundation under every column.
fn masses(g: &mut Grid) {
    for &(u0, u1, v0, v1, h) in MASSES.iter().chain(MASSES2.iter()).chain(PENTHOUSES.iter()) {
        for (x, z) in cells((u0, u1, v0, v1)) {
            for y in GROUND_Y + 1..=gy(h) {
                g.set(x, y, z, b(TRAVERTINE));
            }
        }
    }
}

/// Wall detail: ground-floor and upper window recesses with dark glass, belt courses on every exposed face.
fn facades(g: &mut Grid) {
    let keys: Vec<(i32, i32, i32)> = g.cells.keys().copied().collect();
    let air = |g: &Grid, x, y, z| g.get(x, y, z).is_none();
    let mut edits: Vec<((i32, i32, i32), Option<Part>)> = Vec::new();
    for &(x, y, z) in &keys {
        if g.get(x, y, z) != Some(b(TRAVERTINE)) || y <= GROUND_Y {
            continue;
        }
        let h = y - GROUND_Y;
        let top = air(g, x, y + 1, z);
        for (dx, dz) in [(0, 1), (0, -1), (1, 0), (-1, 0)] {
            if !air(g, x + dx, y, z + dz) {
                continue;
            }
            // position along the face
            let along = if dx == 0 { x - OX } else { z - OZ };
            let storey = if h <= 6 {
                (1..=4).contains(&h)
            } else {
                h >= 9 && (2..=5).contains(&(h % 7))
            };
            let window = storey && !top && (along.rem_euclid(4) == 1 || along.rem_euclid(4) == 2);
            let (bx, bz) = (x - dx, z - dz);
            if window && g.get(bx, y, bz).is_some() {
                edits.push(((x, y, z), None));
                edits.push(((bx, y, bz), Some(b(TINTED_GLASS))));
            } else if h % 7 == 0 {
                edits.push(((x, y, z), Some(b(TRIM))));
            }
            break;
        }
    }
    for (c, p) in edits {
        match p {
            Some(p) => g.set(c.0, c.1, c.2, p),
            None => g.clear(c.0, c.1, c.2),
        }
    }
}

/// Roofs: a parapet ring in trim stone and a grey roof one layer lower.
fn roofs(g: &mut Grid) {
    let keys: Vec<(i32, i32, i32)> = g.cells.keys().copied().collect();
    let mut clear = Vec::new();
    for &(x, y, z) in &keys {
        if g.get(x, y + 1, z).is_some()
            || g.get(x, y, z) != Some(b(TRAVERTINE))
            || y <= GROUND_Y + 8
        {
            continue;
        }
        let edge = [(0, 1), (0, -1), (1, 0), (-1, 0)]
            .iter()
            .any(|&(dx, dz)| g.get(x + dx, y, z + dz).is_none());
        if edge {
            g.set(x, y, z, b(TRIM));
        } else {
            clear.push((x, y, z));
        }
    }
    for (x, y, z) in clear {
        g.clear(x, y, z);
        g.set(x, y - 1, z, b(ROOF));
    }
}

/// The long colonnade: floor and steps, slim piers with capitals, entablature, mezzanine ledge.
fn colonnade(g: &mut Grid) {
    let (u0, u1) = COL_U;
    // loggia floor one block above the ground and the front step
    for (x, z) in cells((u0, u1, 12.9, 16.7)) {
        g.set(x, gy(1), z, b(POLISHED_ANDESITE));
    }
    for (x, z) in cells((u0, u1, 16.7, 17.5)) {
        g.set(x, gy(1), z, stair(POLISHED_ANDESITE, Dir::N));
    }
    // mezzanine ledge with a bar rail, 7 m up between the wall and the piers
    for (x, z) in cells((u0, u1, 12.9, 14.3)) {
        g.set(x, gy(7), z, Part::Slab(TRIM, false));
    }
    for (x, z) in cells((u0, u1, 13.9, 14.3)) {
        g.set(x, gy(8), z, Part::Joined(IRON_BARS));
    }
    // piers (1 wide, 2 deep) with a base and capital course
    for &pu in &PIERS {
        for (x, z) in cells((pu - 0.5, pu + 0.5, 14.3, 16.3)) {
            for y in gy(2)..=gy(COL_H - 2) {
                g.set(x, y, z, b(TRAVERTINE));
            }
            g.set(x, gy(2), z, b(TRIM));
            g.set(x, gy(COL_H - 2), z, b(TRIM));
        }
    }
    // dark glazing wall behind the piers so the slim piers read against it
    for (x, z) in cells((u0, u1, 12.0, 12.9)) {
        for y in gy(3)..=gy(COL_H - 3) {
            if (y - GROUND_Y) % 7 != 0 {
                g.set(x, y, z, b(TINTED_GLASS));
            }
        }
    }
    // entablature: a deep beam and a stepped cornice over the whole colonnade
    for (x, z) in cells((u0, u1, 11.4, 16.3)) {
        g.set(x, gy(COL_H - 1), z, b(TRIM));
        g.set(x, gy(COL_H), z, b(TRAVERTINE));
    }
    for (x, z) in cells((u0, u1, 15.3, 16.3)) {
        g.set(x, gy(COL_H), z, Part::Slab(TRIM, false));
    }
    for (x, z) in cells((u0, u1, 11.4, 15.3)) {
        g.set(x, gy(COL_H), z, Part::Slab(ROOF, false));
    }
}

/// Relief panels on the end pavilions' fronts (the OSM ends carry the war-lost reliefs).
fn end_panels(g: &mut Grid) {
    for (u0, u1) in [(-44.5, -38.5), (36.5, 44.5)] {
        for (x, z) in cells((u0, u1, 17.0, 17.5)) {
            for y in gy(5)..=gy(16) {
                g.set(x, y, z, b(CHISELED_SANDSTONE));
            }
        }
    }
}

/// The porte-cochere: front pillars and a 9 m roof with parapet; the driveway passes open beneath it.
fn porch(g: &mut Grid) {
    let (u0, u1, v0, v1) = PORCH;
    for (x, z) in cells((u0, u1, v0, v1)) {
        g.set(x, gy(8), z, b(TRIM));
    }
    for (x, z) in cells((u0, u1, v0, v1)) {
        let edge = [(0, 1), (0, -1), (1, 0), (-1, 0)].iter().any(|&(dx, dz)| {
            let (qx, qz) = (x + dx, z + dz);
            !in_rect(PORCH, qx, qz)
        });
        if edge {
            g.set(x, gy(9), z, b(TRAVERTINE));
        } else {
            g.set(x, gy(8), z, b(ROOF));
        }
    }
    for &pu in &PORCH_PILLARS {
        for v in [28.5, 22.5] {
            for (x, z) in cells((pu - 0.5, pu + 0.5, v - 0.5, v + 0.5)) {
                for y in gy(1)..=gy(7) {
                    g.set(x, y, z, b(QUARTZ_PILLAR));
                }
            }
        }
    }
}

/// A flagpole on the central block, with the Romanian tricolour.
fn flagpole(g: &mut Grid) {
    let (x, z) = (OX, OZ);
    for y in gy(34)..=gy(40) {
        g.set(x, y, z, Part::Joined(ANDESITE_WALL));
    }
    g.set(x, gy(41), z, b(GOLD_BLOCK));
    for (i, c) in [BLUE_WOOL, YELLOW_WOOL, RED_WOOL].into_iter().enumerate() {
        for k in 0..2 {
            g.set(x + 1 + i as i32, gy(39) + k, z, b(c));
        }
    }
}

/// Plinth stone under every covered column from the ground layer down to y 0.
fn foundation(g: &mut Grid) {
    let cols: std::collections::BTreeSet<(i32, i32)> =
        g.cells.keys().map(|&(x, _, z)| (x, z)).collect();
    for (x, z) in cols {
        if in_rect(PORCH, x, z)
            && !g
                .cells
                .keys()
                .any(|&(qx, qy, qz)| qx == x && qz == z && qy <= gy(7))
        {
            continue;
        }
        for y in 0..=GROUND_Y {
            if g.get(x, y, z).is_none() {
                g.set(x, y, z, b(BASE));
            }
        }
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    masses(&mut g);
    // courtyard floors: the holes of the U blocks
    for r in [(-24.5, -9.6, -18.2, -4.6), (9.1, 23.9, -18.5, -5.8)] {
        for (x, z) in cells(r) {
            g.set(x, GROUND_Y, z, b(BASE));
        }
    }
    facades(&mut g);
    colonnade(&mut g);
    end_panels(&mut g);
    roofs(&mut g);
    porch(&mut g);
    flagpole(&mut g);
    foundation(&mut g);
    let (g, _anchor) = turn(&g, TURN_DEG, (f64::from(OX), f64::from(OZ)));
    finish(&g)
}
