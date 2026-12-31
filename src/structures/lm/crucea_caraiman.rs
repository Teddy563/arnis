//! Crucea Eroilor Neamului (Heroes' Cross, Caraiman) (Wikidata Q3656151) at one block per metre, x east, y up, z south.

use super::kit::*;

/// Point on the ground the model anchor is pinned to: the pedestal's OSM outline centroid, which the shaft centre stands over
/// (Wikidata P625 for the cross, 45.415989 25.497472, is 3 m SW of it).
pub const LAT: f64 = 45.4160144;
pub const LON: f64 = 25.4974969;
/// OSM elements the model replaces besides those tagged `wikidata=Q3656151`.
pub const OSM_IDS: &[(&str, u64)] = &[];
/// Model XZ (shaft centre) that lands on (`LAT`, `LON`).
pub const ANCHOR_X: f64 = 8.5;
pub const ANCHOR_Z: f64 = 9.5;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 5;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 9.0;
pub const SUPPRESS_HALF_Z: f64 = 9.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 12;
pub const HEIGHT: i32 = 39;

const STONE: Block = STONE_BRICKS;
const PLINTH: Block = ANDESITE;
const STEEL: Block = LIGHT_GRAY_CONCRETE;
const LAMP: Block = SEA_LANTERN;

/// Model cell of the shaft centre (anchor = its middle).
const CENTRE: i32 = 10;
/// Shaft base (pedestal top) and shaft top layers.
const SHAFT_BASE: i32 = GROUND_Y + 7;
const SHAFT_TOP: i32 = GROUND_Y + HEIGHT - 1;
/// Crossbar layers (3 high, top 8 m under the shaft top).
const BAR_Y: i32 = SHAFT_TOP - 10;
/// Arm length beyond the 3-wide shaft on each side.
const ARM: i32 = 7;

/// Pedestal in the world frame: 9 (E-W) x 11 (N-S) cells around the centre cell (0, 0), as the OSM outline
/// (11.8 x 9.8 m, long wall bearing 86.5 deg); the valley face and its door look east, +x.
fn pedestal() -> Grid {
    let mut g = Grid::default();
    let y0 = GROUND_Y;
    let (x, z) = ((-4, 4), (-5, 5));
    g.fill(x, (0, y0 - 1), z, b(ANDESITE)); // footing, carried down to the rock
    g.fill((5, 5), (y0, y0), z, b(PLINTH)); // plinth step in front of the valley face (the outline is tight)
    g.fill(x, (y0, y0), z, b(PLINTH));
    g.fill(x, (y0 + 1, y0 + 1), z, b(PLINTH));
    g.fill(x, (y0 + 2, y0 + 5), z, b(STONE)); // ashlar body
    g.fill(x, (y0 + 6, y0 + 6), z, b(PLINTH)); // cornice course
    g.fill(x, (y0 + 7, y0 + 7), z, Part::Slab(STONE_BRICK_SLAB, false)); // capping slab, top at 7.5 m
                                                                         // Door of the old generator room on the valley face: dark recess with a lintel.
    g.fill(
        (4, 4),
        (y0 + 2, y0 + 4),
        (-1, 1),
        b(POLISHED_BLACKSTONE_BRICKS),
    );
    g.fill((4, 4), (y0 + 5, y0 + 5), (-2, 2), b(PLINTH));
    // Quoins at the four corners, every other course of the body.
    for y in [y0 + 3, y0 + 5] {
        for (qx, qz) in [(-4, -5), (4, -5), (-4, 5), (4, 5)] {
            g.set(qx, y, qz, b(PLINTH));
        }
    }
    g
}

/// Whether a lattice member has steel at `t` along it, `w` across its face and `d` in depth (each 0..3).
/// Four continuous chords at the corners, a ring tie every 6th cell and a brace node (the crossing
/// of the two diagonals) on each face midway between ties, so it reads as riveted truss with an open core.
fn lattice(t: i32, w: i32, d: i32) -> bool {
    let chord = w != 1 && d != 1;
    let tie = t % 6 == 0 && !(w == 1 && d == 1);
    let brace = t % 6 == 3 && (w == 1) != (d == 1);
    chord || tie || brace
}

/// Draws the cross into the world grid around the shaft centre cell (cx, cz): arms run north-south and
/// the face looks east. Drawn after the turn so the thin members do not alias.
fn cross(g: &mut Grid, cx: i32, cz: i32) {
    let steel = b(STEEL);
    for y in SHAFT_BASE..=SHAFT_TOP {
        let t = y - SHAFT_BASE;
        let junction = (BAR_Y..BAR_Y + 3).contains(&y);
        for (w, d) in (0..3).flat_map(|w| (0..3).map(move |d| (w, d))) {
            if lattice(t, w, d) || y == SHAFT_TOP || junction {
                g.set(cx - 1 + d, y, cz - 1 + w, steel);
            }
        }
    }
    // Arms: x depth d, y width w, along z from cz - 8 to cz + 8, closed at the ends.
    let len = 2 * ARM + 3;
    for t in 0..len {
        for (w, d) in (0..3).flat_map(|w| (0..3).map(move |d| (w, d))) {
            if lattice(t, w, d) || t == 0 || t == len - 1 {
                g.set(cx - 1 + d, BAR_Y + w, cz - ARM - 1 + t, steel);
            }
        }
    }
    // Light bulbs (300 x 500 W in the real cross): sparse lamps in the valley (east) face centre.
    for y in (SHAFT_BASE + 8..SHAFT_TOP).step_by(8) {
        g.set(cx + 1, y, cz, b(LAMP));
    }
    for z in (cz - ARM - 1..=cz + ARM + 1).step_by(8) {
        g.set(cx + 1, BAR_Y + 1, z, b(LAMP));
    }
    g.set(cx + 1, BAR_Y + 1, cz + ARM + 1, b(LAMP));
    g.set(cx, SHAFT_TOP, cz, b(LAMP));
}

pub fn build() -> PalettizedSchematic {
    let mut local = pedestal();
    cross(&mut local, 0, 0);
    // Shift so every cell is at x, z >= 0; the shaft centre cell (0, 0) lands on (CENTRE, CENTRE).
    let mut g = Grid::default();
    for (&(x, y, z), &p) in &local.cells {
        g.set(x + CENTRE, y, z + CENTRE, p);
    }
    finish(&g)
}
