//! El Castillo / Temple of Kukulcán (Chichén Itzá, Q1128327) at one block per metre, x east, y up, z south.
//!
//! The Maya step pyramid: nine square terraces (55.3 m base, 24 m to the top platform, 30 m with the
//! temple, en Wikipedia), a stairway in the middle of each face with balustrades, the plumed-serpent
//! heads at the foot of the north (front) stair, and the square temple with its columned north door.
//! Terrace set-backs, stair width and temple size are estimates. OSM: multipolygon 3370923 (traced
//! edges run 24 degrees from east toward south), so the square body is built axis-aligned with the
//! north stair on -z and turned by 24 degrees about the pyramid centre.

use super::kit::*;

/// Pyramid centre (OSM relation 3370923).
pub const LAT: f64 = 20.682989;
pub const LON: f64 = -88.568644;
pub const OSM_IDS: &[(&str, u64)] = &[];
pub const ANCHOR_X: f64 = 38.0;
pub const ANCHOR_Z: f64 = 38.0;
pub const GROUND_Y: i32 = 0;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
pub const SUPPRESS_HALF_X: f64 = 40.0;
pub const SUPPRESS_HALF_Z: f64 = 40.0;
pub const REACH_M: i32 = 46;
pub const HEIGHT: i32 = 30;

const TURN_DEG: f64 = 24.0;
/// Pyramid centre cell in the square frame.
const CX: i32 = 40;
const CZ: i32 = 40;

/// Terraces 1 (lowest) to 9: wall heights add up to 24 m, half-widths shrink from 27 (55 m base).
const TERR_H: [i32; 9] = [3, 3, 3, 3, 3, 3, 2, 2, 2];
const TERR_HW: [i32; 9] = [27, 25, 23, 21, 19, 16, 14, 12, 10];
/// Stair: columns from `STAIR_FOOT` cells out of the centre in to the platform edge, 9 wide.
const STAIR_FOOT: i32 = 30;
const STAIR_COLS: i32 = 21;
const TOP: i32 = 24;

// Weathered grey limestone: mid-grey terraces with a lighter ledge, pale steps, darker balustrades,
// a deepslate temple.
const WALL: Block = ANDESITE;
const COURSE: Block = STONE;
const STEP: Block = POLISHED_DIORITE;
const RAIL: Block = POLISHED_ANDESITE;
const RAIL_CAP: Block = POLISHED_ANDESITE_SLAB;
const TEMPLE: Block = DEEPSLATE_BRICKS;
const FRIEZE: Block = POLISHED_DEEPSLATE;
const TEMPLE_TOP: Block = STONE_BRICKS;

fn face_cell(dir: i32, off: i32, lat: i32) -> (i32, i32) {
    match dir {
        0 => (CX + lat, CZ - off),
        1 => (CX + off, CZ + lat),
        2 => (CX - lat, CZ + off),
        _ => (CX - off, CZ - lat),
    }
}

/// Top layer of the stair column `j` (0 at the foot, `STAIR_COLS - 1` at the platform edge).
fn stair_top(j: i32) -> i32 {
    j * (TOP - 1) / (STAIR_COLS - 1)
}

fn terraces(g: &mut Grid) {
    let mut y = 0;
    for k in 0..9 {
        let (h, hw) = (TERR_H[k], TERR_HW[k]);
        g.fill(
            (CX - hw, CX + hw),
            (y, y + h - 1),
            (CZ - hw, CZ + hw),
            b(WALL),
        );
        // the rim of every terrace top is a darker cut-stone course
        for x in CX - hw..=CX + hw {
            for z in CZ - hw..=CZ + hw {
                let rim = x == CX - hw || x == CX + hw || z == CZ - hw || z == CZ + hw;
                if rim {
                    g.set(x, y + h - 1, z, b(COURSE));
                }
            }
        }
        y += h;
    }
}

fn stairs(g: &mut Grid) {
    for dir in 0..4 {
        for j in 0..STAIR_COLS {
            let off = STAIR_FOOT - j;
            let top = stair_top(j);
            for lat in -4..=4 {
                let (x, z) = face_cell(dir, off, lat);
                for y in 0..=top {
                    g.set(x, y, z, b(STEP));
                }
            }
            // balustrades: two wide, a metre above the steps, slab-capped
            for side in [-1, 1] {
                for w in 5..=6 {
                    let (x, z) = face_cell(dir, off, side * w);
                    for y in 0..=top + 1 {
                        g.set(x, y, z, b(RAIL));
                    }
                    g.set(x, top + 2, z, Part::Slab(RAIL_CAP, false));
                }
            }
        }
    }
}

/// Plumed-serpent heads at the foot of the north balustrades, mouths forward.
fn serpent_heads(g: &mut Grid) {
    for side in [-1, 1] {
        for off in [STAIR_FOOT + 1, STAIR_FOOT + 2] {
            for w in 5..=6 {
                let (x, z) = face_cell(0, off, side * w);
                g.set(x, 0, z, b(RAIL));
                g.set(x, 1, z, b(RAIL));
                if off == STAIR_FOOT + 1 {
                    g.set(x, 2, z, Part::Slab(RAIL_CAP, false));
                }
            }
        }
        // eyes on the outer faces, a tongue at the snout
        let (x, z) = face_cell(0, STAIR_FOOT + 1, side * 6);
        g.set(x, 1, z, b(BLACKSTONE));
        let (x, z) = face_cell(0, STAIR_FOOT + 3, side * 5);
        g.set(x, 0, z, b(RED_SANDSTONE));
        let (x, z) = face_cell(0, STAIR_FOOT + 3, side * 6);
        g.set(x, 0, z, b(RED_SANDSTONE));
    }
}

/// Temple: 13 x 13, walls two thick, frieze, recessed roof band; north door 4 wide with two columns,
/// the other doors 2 x 3. Doors open the outer course only, a dark course behind.
fn temple(g: &mut Grid) {
    let hw = 6;
    for x in CX - hw..=CX + hw {
        for z in CZ - hw..=CZ + hw {
            let (dx, dz) = ((x - CX).abs(), (z - CZ).abs());
            let d = dx.max(dz);
            if d == hw || d == hw - 1 {
                for y in TOP..TOP + 4 {
                    g.set(x, y, z, b(TEMPLE));
                }
                g.set(x, TOP + 4, z, b(FRIEZE));
            } else {
                g.set(x, TOP + 4, z, b(TEMPLE));
            }
        }
    }
    for x in CX - 5..=CX + 5 {
        for z in CZ - 5..=CZ + 5 {
            g.set(x, TOP + 5, z, b(TEMPLE_TOP));
        }
    }
    // doors, one per face: (lateral half range, height)
    for dir in 0..4 {
        let (lo, hi, h) = if dir == 0 { (-2, 1, 4) } else { (-1, 0, 3) };
        for lat in lo..=hi {
            for y in TOP..TOP + h {
                let (x, z) = face_cell(dir, hw, lat);
                let (ix, iz) = face_cell(dir, hw - 1, lat);
                let column = dir == 0 && (lat == lo || lat == hi);
                g.set(x, y, z, if column { b(STEP) } else { b(AIR) });
                g.set(ix, y, iz, b(BLACKSTONE));
            }
        }
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    terraces(&mut g);
    stairs(&mut g);
    serpent_heads(&mut g);
    temple(&mut g);
    g.cells.retain(|_, p| !matches!(p, Part::Block(AIR)));
    let (world, anchor) = turn(&g, TURN_DEG, (f64::from(CX) + 0.5, f64::from(CZ) + 0.5));
    debug_assert_eq!(
        anchor,
        (ANCHOR_X, ANCHOR_Z),
        "anchor moved: update ANCHOR_X/Z"
    );
    finish(&world)
}
