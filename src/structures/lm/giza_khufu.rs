//! Great Pyramid of Giza (Pyramid of Khufu, Q37200) at one block per metre, x east, y up, z south.
//!
//! Sources: en Wikipedia "Great Pyramid of Giza" (height today 138.5 m, original 146.6 m, base 230.3 m,
//! slope 51 deg 50' 40", seked 5 1/2 palms = rise/run 1.2727), Wikidata Q37200, OSM way 4420397
//! (axis-aligned outline, about 5 m smaller than the real base).
//!
//! Hollow shell, stripped core masonry: every cell is a one-block tread, so the faces step by 1 or 2
//! layers per metre of run (true average slope 51.8 deg, no stairs or slabs). Flat ~12 m top platform
//! (capstone lost), a few courses of white Tura casing left at the north base, one dark entrance recess.
//! Darker 2-layer courses every 7 layers as large-period texture (same idea as the Khafre module).

use super::kit::*;

pub const LAT: f64 = 29.97917;
pub const LON: f64 = 31.13421;
/// OSM elements the model replaces besides those tagged `wikidata=Q37200`.
pub const OSM_IDS: &[(&str, u64)] = &[];
/// Model XZ that lands on (`LAT`, `LON`): the centre of cell (C, C).
pub const ANCHOR_X: f64 = 118.5;
pub const ANCHOR_Z: f64 = 118.5;
/// Layers 0 and 1 are the dug-in foundation; layer 2 is the first one at ground level.
pub const GROUND_Y: i32 = 2;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 117.0;
pub const SUPPRESS_HALF_Z: f64 = 117.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y`.
pub const REACH_M: i32 = 120;
pub const HEIGHT: i32 = 139;

/// Centre cell of the pyramid.
const C: i32 = 118;
/// Base half-width (m), slope (rise/run) and surviving height (m).
const HW0: f64 = 115.15;
const SLOPE: f64 = 1.2727;
const TOP: f64 = 138.5;
/// Vertical thickness of the shell on flat treads and spacing of the dark course bands, in layers.
const SHELL: i32 = 2;
const BAND: i32 = 7;
/// Casing remnant on the north face: courses and half width.
const CASING_COURSES: i32 = 3;
const CASING_HALF: i32 = 40;

/// Height (layers above ground) of the stepped core at `k` cells from the axis: 1 block of run per tread.
fn surface(k: i32) -> i32 {
    (((HW0 - k as f64) * SLOPE).min(TOP)).floor() as i32
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    let (stone, band) = (b(SANDSTONE), b(BIRCH_PLANKS));
    let r = HW0 as i32; // 115
    let top_of = |dx: i32, dz: i32| GROUND_Y + surface(dx.abs().max(dz.abs()));
    for dx in -r..=r {
        for dz in -r..=r {
            let (x, z) = (C + dx, C + dz);
            let top = top_of(dx, dz); // highest layer of the column
                                      // foundation and floor slab (no pit under the base)
            for y in 0..=GROUND_Y {
                g.set(x, y, z, stone);
            }
            let low = top_of(dx + 1, dz)
                .min(top_of(dx - 1, dz))
                .min(top_of(dx, dz + 1))
                .min(top_of(dx, dz - 1));
            for y in (low.min(top) - SHELL + 1).max(GROUND_Y + 1)..=top {
                let rel = y - GROUND_Y;
                g.set(x, y, z, if rel % BAND >= BAND - 2 { band } else { stone });
            }
        }
    }
    // casing remnant (white Tura limestone), north face (negative z), flush with the face
    for dx in -CASING_HALF..=CASING_HALF {
        for dz in -r..=-(r - 6) {
            let k = dz.abs();
            if k < dx.abs() {
                continue;
            }
            let top = GROUND_Y + surface(k);
            for y in (GROUND_Y + 1)..=top.min(GROUND_Y + CASING_COURSES) {
                g.set(C + dx, y, C + dz, b(QUARTZ_BLOCK));
            }
        }
    }
    // entrance, 17 m up on the north face, about 7 m east of the axis: one dark recess
    let k = (0..=r).find(|&k| surface(k) <= 17).unwrap_or(r);
    let top = GROUND_Y + surface(k);
    g.set(C + 7, top, C - k, b(BLACKSTONE));
    finish(&g)
}
