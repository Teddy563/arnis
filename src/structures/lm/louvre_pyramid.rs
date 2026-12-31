//! Louvre Pyramid (Pyramide du Louvre, Paris) at one block per metre, x east, y up, z south.
//! Clear glass shell over a stainless steel frame, 35 m square base, 21.6 m high, rotated 20.7 degrees.

use super::kit::*;

pub const LAT: f64 = 48.8610605;
pub const LON: f64 = 2.335765;
pub const OSM_IDS: &[(&str, u64)] = &[];
pub const ANCHOR_X: f64 = 18.5;
pub const ANCHOR_Z: f64 = 19.5;
pub const GROUND_Y: i32 = 0;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
pub const SUPPRESS_HALF_X: f64 = 23.0;
pub const SUPPRESS_HALF_Z: f64 = 23.0;
pub const REACH_M: i32 = 25;
pub const HEIGHT: i32 = 23;

/// Rotation of the pyramid's square axes from east toward south (deg), matching the OSM outline.
const TURN_DEG: f64 = 20.7;
/// Model centre cell (local (0,0) lands here).
const C: f64 = 25.0;
/// Half base width in metres (35.4 m base after Pei / the Louvre; the OSM 37 m includes the kerb).
const HALF: f64 = 17.7;
/// Top layer (apex block layer); the finial sits one above.
const APEX_Y: i32 = 21;

/// Outer half-width of the glass shell at layer y: 1:1 inset, 17.7 m at the foot, under 1 m at the apex.
fn half_width(y: i32) -> f64 {
    HALF * (1.0 - f64::from(y - 1) / 21.0)
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    for x in 0..51 {
        for z in 0..51 {
            let (dx, dz) = (f64::from(x) + 0.5 - C, f64::from(z) + 0.5 - C);
            let (u, v) = (c * dx + s * dz, -s * dx + c * dz);
            let (au, av) = (u.abs(), v.abs());
            let m = au.max(av);
            // floor slab with a 1 m stone kerb
            if m <= HALF {
                g.set(
                    x,
                    0,
                    z,
                    b(if m > HALF - 1.0 {
                        CUT_SANDSTONE
                    } else {
                        POLISHED_ANDESITE
                    }),
                );
            }
            for y in 1..=APEX_Y {
                let w = half_width(y);
                if m > w || m <= w - 1.8 {
                    continue;
                }
                // entrance: 3 m wide, 3 m high opening in the foot of the -u face
                if u < 0.0 && av <= 1.5 && y <= 3 && au > av {
                    continue;
                }
                let ridge = (au - av).abs() < 0.75;
                let band = y == 1 || y == 7 || y == 14 || y == APEX_Y;
                let spine = (au < 0.6 && v.abs() > u.abs()) || (av < 0.6 && u.abs() > v.abs());
                g.set(
                    x,
                    y,
                    z,
                    b(if ridge || band || spine {
                        IRON_BLOCK
                    } else {
                        GLASS
                    }),
                );
            }
            if m < 0.8 {
                g.set(x, APEX_Y + 1, z, b(IRON_BLOCK));
            }
        }
    }
    finish(&g)
}
