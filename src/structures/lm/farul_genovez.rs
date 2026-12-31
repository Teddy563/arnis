//! Farul Genovez (Genoese Lighthouse, Constanța) (Q12728147) at one block per metre, x east, y up, z south.
//!
//! Small lighthouse (about 8 m above its terrace) on the seafront promenade, built about 1858-1861 by Artin Aslan on the
//! site of a legendary Genoese tower: a two-step pedestal, a square body up to 3.5 m, an octagonal prism, a bracketed
//! cornice and a dark metal lantern with a conical cap. Sources: ro.wikipedia "Farul Genovez din Constanța" (about 8 m,
//! body to 3.5 m, octagon above), en.wikipedia "Genoese Lighthouse", OSM way 233094996 (diamond ring, edges at 41.6 and
//! 131.6 degrees east toward south). Dimensions of the steps, the octagon and the lantern are estimates; the wall colour
//! (cream) and the dark lantern are estimated too (no photo could be fetched).
//!
//! At one block per metre a 3 m square turned by 42 degrees rasterises into ragged staircases, so the body is kept axis
//! aligned (the octagon, symmetric every 45 degrees, is the same either way). The door faces the sea (east).

use super::kit::*;

/// Way centroid (OSM way 233094996).
pub const LAT: f64 = 44.1721417;
pub const LON: f64 = 28.66466;
pub const OSM_IDS: &[(&str, u64)] = &[];
/// Anchor = centre of cell (7, 7).
pub const ANCHOR_X: f64 = 7.5;
pub const ANCHOR_Z: f64 = 7.5;
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 2;
pub const SUPPRESS_HALF_X: f64 = 3.5;
pub const SUPPRESS_HALF_Z: f64 = 3.5;
pub const REACH_M: i32 = 4;
/// Top layer 10 (finial) + 1 - GROUND_Y.
pub const HEIGHT: i32 = 10;

const C: i32 = 7;

fn ring(dx: i32, dz: i32) -> i32 {
    dx.abs().max(dz.abs())
}

/// Octagon at one block per metre: a plus shape (the 3 x 3 square without its corners).
fn plus(dx: i32, dz: i32) -> bool {
    dx.abs() + dz.abs() <= 1
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    for dx in -2..=2 {
        for dz in -2..=2 {
            let (x, z) = (C + dx, C + dz);
            let r = ring(dx, dz);
            // Foundation (y 0), bottom pedestal step (y 1, 4-5 m square), top step ring of slabs (y 2).
            g.set(x, 0, z, b(SMOOTH_STONE));
            g.set(x, 1, z, b(SMOOTH_STONE));
            if r == 2 && !(dx.abs() == 2 && dz.abs() == 2) {
                g.set(x, 2, z, b(SMOOTH_STONE_SLAB));
            }
            // Cornice y 7: 3 x 3 stone core, slab corbels one block out (not on the corners).
            if r <= 1 {
                g.set(x, 7, z, b(SMOOTH_STONE));
            } else if !(dx.abs() == 2 && dz.abs() == 2) {
                g.set(x, 7, z, b(SMOOTH_STONE_SLAB));
            }
        }
    }
    for dx in -1..=1 {
        for dz in -1..=1 {
            let (x, z) = (C + dx, C + dz);
            // Square body 3 x 3 m, y 2-4, cream stone.
            for y in 2..=4 {
                g.set(x, y, z, b(SMOOTH_SANDSTONE));
            }
            // Octagonal prism y 5-6.
            if plus(dx, dz) {
                for y in 5..=6 {
                    g.set(x, y, z, b(SMOOTH_SANDSTONE));
                }
            }
            // Cap y 9: plus of dark stone, corners as slabs; finial y 10.
            g.set(
                x,
                9,
                z,
                if plus(dx, dz) {
                    b(POLISHED_BLACKSTONE)
                } else {
                    b(POLISHED_BLACKSTONE_SLAB)
                },
            );
            // Lantern y 8: lit core, glass faces, iron corner posts.
            let blk = if dx == 0 && dz == 0 {
                b(SEA_LANTERN)
            } else if plus(dx, dz) {
                b(GLASS)
            } else {
                b(IRON_BARS)
            };
            g.set(x, 8, z, blk);
        }
    }
    // Door on the sea (east) face, 1 x 2 dark, and slits on the other faces.
    g.set(C + 1, 2, C, b(BLACKSTONE));
    g.set(C + 1, 3, C, b(BLACKSTONE));
    g.set(C, 3, C - 1, b(BLACKSTONE));
    g.set(C, 3, C + 1, b(BLACKSTONE));
    g.set(C - 1, 3, C, b(BLACKSTONE));
    g.set(C, 10, C, b(POLISHED_BLACKSTONE));
    finish(&g)
}
