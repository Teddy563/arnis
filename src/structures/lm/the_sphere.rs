//! Sphere (Las Vegas) (Q60749353) at one block per metre, x east, y up, z south.

use super::kit::*;

/// Point on the ground the model anchor is pinned to.
pub const LAT: f64 = 36.1212384;
pub const LON: f64 = -115.1621008;
/// OSM elements the model replaces besides those tagged `wikidata=Q60749353`.
pub const OSM_IDS: &[(&str, u64)] = &[];
/// Model XZ that lands on (`LAT`, `LON`).
pub const ANCHOR_X: f64 = 90.5;
pub const ANCHOR_Z: f64 = 90.5;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 2;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 90.0;
pub const SUPPRESS_HALF_Z: f64 = 90.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 88;
pub const HEIGHT: i32 = 112;

/// Model centre of the sphere in plan (cells 0..179).
const CX: f64 = 90.0;
const CZ: f64 = 90.0;
/// Sphere radius (m) and centre height in model layers: 33.5 m above ground layer 2, so the top is 112 m.
const R: f64 = 78.5;
const CENTRE_Y: f64 = 2.0 + 33.5;
/// Shell thickness (cells) and height of the black band where the sphere meets the ground.
const THICK: f64 = 2.0;
const BAND_TOP: i32 = GROUND_Y + 3;
/// Outer radius (m) of the low plinth ring around the sphere's foot.
const RING_R: f64 = 75.0;

fn radius(x: usize, z: usize) -> f64 {
    let dx = x as f64 + 0.5 - CX;
    let dz = z as f64 + 0.5 - CZ;
    (dx * dx + dz * dz).sqrt()
}

/// Dark LED skin: a spherical cap (profile of revolution) cut at the ground layer.
fn build_shell(g: &mut Grid) {
    let (dark, black) = (b(GRAY_CONCRETE), b(BLACK_CONCRETE));
    for x in 0..180 {
        for z in 0..180 {
            let d = radius(x, z);
            if d > R {
                continue;
            }
            for y in GROUND_Y..=(CENTRE_Y + R) as i32 {
                let dy = y as f64 + 0.5 - CENTRE_Y;
                let dist = (d * d + dy * dy).sqrt();
                if (R - THICK..=R).contains(&dist) {
                    g.set(
                        x as i32,
                        y,
                        z as i32,
                        if y < BAND_TOP { black } else { dark },
                    );
                }
            }
        }
    }
}

/// Foundation, solid floor slab inside the shell (no open pit) and the light plinth ring outside it.
fn build_base(g: &mut Grid) {
    let foot = (R * R - (CENTRE_Y - GROUND_Y as f64 - 0.5).powi(2)).sqrt();
    for x in 0..180 {
        for z in 0..180 {
            let d = radius(x, z);
            if d > RING_R {
                continue;
            }
            g.set(x as i32, 0, z as i32, b(GRAY_CONCRETE));
            g.set(x as i32, 1, z as i32, b(GRAY_CONCRETE));
            if d <= foot - 1.0 {
                g.set(x as i32, GROUND_Y, z as i32, b(GRAY_CONCRETE));
            } else if d > foot {
                g.set(x as i32, GROUND_Y, z as i32, b(LIGHT_GRAY_CONCRETE));
                g.set(x as i32, GROUND_Y + 1, z as i32, b(LIGHT_GRAY_CONCRETE));
            }
        }
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    build_base(&mut g);
    build_shell(&mut g);
    finish(&g)
}
