//! Welcome to Fabulous Las Vegas sign (Q175665) at one block per metre, x east, y up, z south.
//!
//! Betty Willis, 1959; 7.6 m (25 ft) high on two poles (en Wikipedia). Built 9 m so it reads from the
//! street: two slim posts, a white diamond cabinet 12 m wide with yellow bulbs on its edge, red
//! 'Welcome' circles, red 'Fabulous', blue 'Las Vegas' and 'Nevada' bands, red star on top. One block is
//! 1 m, so the lettering is a coloured band per line. OSM only has a node (direction 175, front to
//! the south), so the sign is built in world axes. It stands in the median of South Las Vegas
//! Boulevard and covers no road.

use super::kit::*;

pub const LAT: f64 = 36.0820593;
pub const LON: f64 = -115.1727735;
pub const OSM_IDS: &[(&str, u64)] = &[];
/// Cell centre of the sign, so the poles sit at +-2.5 m.
pub const ANCHOR_X: f64 = 6.0;
pub const ANCHOR_Z: f64 = 2.5;
pub const GROUND_Y: i32 = 0;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
pub const SUPPRESS_HALF_X: f64 = 7.0;
pub const SUPPRESS_HALF_Z: f64 = 3.0;
pub const REACH_M: i32 = 7;
pub const HEIGHT: i32 = 9;

/// Rows y 1..5 of the white diamond cabinet: `n` = cells either side of x 6 (cells `6 - n..=5 + n`).
const DIAMOND: [(i32, i32); 5] = [(1, 2), (2, 4), (3, 6), (4, 4), (5, 2)];
/// Pole cells and the cabinet plane.
const POLES: [i32; 2] = [3, 8];
const PLANE: i32 = 2;

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    // slim posts, 2 m visible below the cabinet
    for &x in &POLES {
        for y in 0..=1 {
            g.set(x, y, PLANE, b(LIGHT_GRAY_CONCRETE));
        }
    }
    // diamond: white face, yellow bulbs on the two edge cells of each row, lettering as colour bands
    for &(y, n) in &DIAMOND {
        for x in 6 - n..=5 + n {
            let edge = x == 6 - n || x == 5 + n;
            let blk = if edge {
                YELLOW_CONCRETE
            } else {
                match y {
                    5 => {
                        if x % 2 == 0 {
                            RED_CONCRETE
                        } else {
                            WHITE_CONCRETE
                        }
                    } // 'Welcome' circles
                    4 => RED_CONCRETE,                          // 'Fabulous'
                    3 if (2..=9).contains(&x) => BLUE_CONCRETE, // 'Las Vegas'
                    2 if (4..=7).contains(&x) => BLUE_CONCRETE, // 'Nevada'
                    _ => WHITE_CONCRETE,
                }
            };
            g.set(x, y, PLANE, b(blk));
        }
    }
    // eight-point star on top: plus-shaped body, widest at y 7
    for (y, n) in [(6, 2), (7, 3), (8, 1)] {
        for x in 6 - n..=5 + n {
            g.set(x, y, PLANE, b(RED_CONCRETE));
        }
    }
    finish(&g)
}
