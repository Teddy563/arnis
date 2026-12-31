//! Itsukushima Shrine Great Torii (O-torii), Miyajima (Q97940130), at one block per metre.
//!
//! Camphor-wood gate in the sea, vermilion, present gate of 1875 (Wikipedia, OSM way 555763409: 16.6 m
//! high, area 115 m2). Real sizes: kasagi (top beam) about 24 m long, main pillars about 10.9 m apart
//! and 3 m thick (circumference about 10 m), 14 m high, four ryobu legs about 1.6 m thick in front of
//! and behind them, nuki tie beam about 17.5 m long, shimaki below the kasagi. Pillar and beam heights
//! are Wikipedia/shrine figures, the cross sections are estimates. The lintel runs 131.2 degrees from
//! east toward south (OSM axis); the gate is the same from both sides.
//!
//! Every shape is sampled straight onto the world grid by frame coordinates (a along the lintel, b along
//! the passage, metres from the anchor), so round pillars stay round and beams stay straight at the
//! turn. The feet stand in the sea bed, about two blocks of water wet them; no plate, no water.

use super::kit::*;

pub const LAT: f64 = 34.2972991;
pub const LON: f64 = 132.3181351;
pub const OSM_IDS: &[(&str, u64)] = &[];
pub const ANCHOR_X: f64 = 16.0;
pub const ANCHOR_Z: f64 = 16.0;
/// Layer 0 is the foot, dug one block into the sea bed (offset -1).
pub const GROUND_Y: i32 = 0;
pub const GROUND_OFFSET: i32 = -1;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
pub const SUPPRESS_HALF_X: f64 = 14.0;
pub const SUPPRESS_HALF_Z: f64 = 14.0;
pub const REACH_M: i32 = 18;
pub const HEIGHT: i32 = 17;

const TURN_DEG: f64 = -48.8;
const VERMILION: Block = RED_CONCRETE;
const BLACK: Block = BLACK_CONCRETE;
const FEET: Block = BLACKSTONE;

/// Pillar axis offset from the anchor along the lintel, and the layers.
const PX: f64 = 5.45;
const PILLAR_TOP: i32 = 12;
const SHIMAKI: i32 = 13;
const KASAGI: i32 = 14;

/// Colour of a pillar or leg layer: dark in the water, black cap of the main pillar under the beam.
fn post(y: i32, cap: bool) -> Block {
    if y <= 1 {
        FEET
    } else if cap {
        BLACK
    } else {
        VERMILION
    }
}

/// The block of the gate at a frame point `(a, b)` and layer `y`, if any.
fn gate(a: f64, b: f64, y: i32) -> Option<Block> {
    let (x, ay, by) = (a.abs(), a.abs(), b.abs());
    // main pillars: discs tapering from 3.2 m at the foot to 2.7 m at the top
    if y <= PILLAR_TOP {
        let r = 1.6 - 0.25 * f64::from(y) / f64::from(PILLAR_TOP);
        if f64::hypot(x - PX, b) <= r {
            return Some(post(y, y == PILLAR_TOP));
        }
        // ryobu legs, 1.6 m, 2.8 m in front of and behind each pillar, 6 m high, tied to it at the top
        if y <= 5 && f64::hypot(x - PX, by - 2.8) <= 1.0 {
            return Some(post(y, false));
        }
        if y == 5 && (x - PX).abs() <= 0.7 && by <= 2.8 {
            return Some(VERMILION);
        }
        // lower rail between the pillars at the leg tie level
        if y == 5 && x < PX && by <= 0.9 {
            return Some(VERMILION);
        }
        // nuki through the pillars, 8.7 m out each side
        if y == 9 && x <= 8.7 && by <= 0.9 {
            return Some(VERMILION);
        }
        // plaque between the nuki and the shimaki, gold lettering in its middle
        if (10..=12).contains(&y) && ay <= 0.9 && by <= 0.5 {
            return Some(if y == 11 { GOLD_BLOCK } else { BLACK });
        }
    }
    // shimaki
    if y == SHIMAKI && ay <= 10.5 && by <= 1.0 {
        return Some(VERMILION);
    }
    // kasagi: red underside and faces, black end plates, black gabled cap, tips curving up
    if ay <= 12.1 && by <= 1.5 {
        if y == KASAGI {
            return Some(if ay > 11.0 { BLACK } else { VERMILION });
        }
        if y == KASAGI + 1 {
            return Some(BLACK);
        }
        if y == KASAGI + 2 && ay > 9.5 && by <= 1.0 {
            return Some(BLACK);
        }
    }
    None
}

pub fn build() -> PalettizedSchematic {
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    let mut g = Grid::default();
    for x in 0..=2 * ANCHOR_X as i32 {
        for z in 0..=2 * ANCHOR_Z as i32 {
            let (dx, dz) = (f64::from(x) + 0.5 - ANCHOR_X, f64::from(z) + 0.5 - ANCHOR_Z);
            // world offset to frame: the inverse of the turn
            let (a, b) = (c * dx + s * dz, -s * dx + c * dz);
            for y in 0..HEIGHT {
                if let Some(blk) = gate(a, b, y) {
                    g.set(x, y, z, super::kit::b(blk));
                }
            }
        }
    }
    finish(&g)
}
