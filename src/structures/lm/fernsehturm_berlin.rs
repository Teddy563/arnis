//! Berliner Fernsehturm (Berlin, Q151356) at one block per metre, x east, y up, z south.
//!
//! 368 m: a tapering concrete shaft that flares into a hyperbolic foot, the 32 m stainless-steel
//! sphere (centre 213.8 m; observation deck 203.8 m and Telecafe 207.5 m behind a glass band), the
//! upper cone and the antenna mast with red and white bands. Rotationally symmetric, so no bearing.
//! Dimensions: de.wikipedia "Berliner Fernsehturm" (368.03 m; shaft 16 m at the base, 9 m under the
//! sphere; sphere 32 m, centre 213.78 m; deck 203.78 m, Telecafe 207.53 m; visible foot 32 m wide)
//! and the OSM parts (sphere way 326772329, shaft 397891642 / 96880470, antenna 230818931 ..304987176).
//! The foot is 30 m wide so it stays inside the mapped outline (way 556435241, r 15.2 m).
//! The untagged pavilion wings (parts 2175370xx) are left to the generator.

use super::kit::*;

/// Point on the ground the model anchor is pinned to: centre of the mapped outline.
pub const LAT: f64 = 52.520820;
pub const LON: f64 = 13.409421;
/// OSM elements the model replaces besides those tagged `wikidata=Q151356`: sphere, shaft and antenna parts.
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 326772329),
    ("way", 397891642),
    ("way", 96880470),
    ("way", 230818931),
    ("way", 96880477),
    ("way", 304987172),
    ("way", 304987173),
    ("way", 304987174),
    ("way", 304987176),
];
/// Model XZ that lands on (`LAT`, `LON`): the tower axis.
pub const ANCHOR_X: f64 = 17.5;
pub const ANCHOR_Z: f64 = 17.5;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides (the pavilion wings stay).
pub const SUPPRESS_HALF_X: f64 = 3.0;
pub const SUPPRESS_HALF_Z: f64 = 3.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 17;
pub const HEIGHT: i32 = TOTAL_H;

/// Total height (m).
const TOTAL_H: i32 = 368;
/// Axis cell and grid width.
const C: i32 = 17;
const CX: f64 = C as f64 + 0.5;
/// Foot: radius at the ground, height where it meets the shaft, shaft radius there.
const FOOT_R: f64 = 15.0;
const FOOT_H: f64 = 20.0;
const SHAFT_R0: f64 = 8.0;
/// Shaft radius under the sphere and the height it is reached (sphere bottom).
const SHAFT_R1: f64 = 4.5;
const SPHERE_BOTTOM: f64 = 197.8;
/// Sphere: radius, centre height.
const SPHERE_R: f64 = 16.0;
const SPHERE_H: f64 = 213.8;
/// Observation deck and Telecafe floors, and the glass band between them.
const DECK_FLOOR: i32 = 203;
const CAFE_FLOOR: i32 = 207;
const BAND_BOTTOM: i32 = 204;
const BAND_TOP: i32 = 210;
/// Upper shaft above the sphere (height range) and mast sections.
const CONE_BOTTOM: i32 = 226;
const CONE_TOP: i32 = 250;
const MAST_WIDE_TOP: i32 = 264;
const MAST_WHITE_TOP: i32 = 285;

/// Layer of a height above ground.
fn ly(h: i32) -> i32 {
    h + GROUND_Y
}

/// Horizontal distance of a cell centre from the axis.
fn dist(x: i32, z: i32) -> f64 {
    let (dx, dz) = (f64::from(x) + 0.5 - CX, f64::from(z) + 0.5 - CX);
    dx.hypot(dz)
}

/// Fills a disc of radius `r` on one layer.
fn disc(g: &mut Grid, y: i32, r: f64, blk: impl Fn(i32, i32) -> Part) {
    let n = r.ceil() as i32 + 1;
    for z in C - n..=C + n {
        for x in C - n..=C + n {
            if dist(x, z) <= r {
                g.set(x, y, z, blk(x, z));
            }
        }
    }
}

/// Shaft concrete: one light grey block, no per-column mixing.
fn concrete(_x: i32, _y: i32, _z: i32) -> Part {
    b(LIGHT_GRAY_CONCRETE)
}

/// Shaft radius at a height (m): flared foot, then a taper to the sphere.
fn shaft_r(h: i32) -> f64 {
    let hf = f64::from(h);
    if hf < FOOT_H {
        SHAFT_R0 + (FOOT_R - SHAFT_R0) * (1.0 - hf / FOOT_H).powi(2)
    } else {
        let t = ((hf - FOOT_H) / (SPHERE_BOTTOM - FOOT_H)).min(1.0);
        SHAFT_R0 + (SHAFT_R1 - SHAFT_R0) * t
    }
}

/// Foundation disc, the flared foot and the tapering shaft up into the sphere.
fn shaft(g: &mut Grid) {
    disc(g, 0, FOOT_R, |_, _| b(STONE));
    for h in 0..=(SPHERE_BOTTOM as i32 + 4) {
        let y = ly(h);
        disc(g, y, shaft_r(h), |x, z| concrete(x, y, z));
    }
    // Dark entrance slot at the foot, facing south.
    for y in ly(0)..ly(4) {
        for x in C - 1..=C {
            g.clear(x, y, C + (shaft_r(0) as i32) - 1);
        }
    }
}

/// Stainless-steel panel tone on the sphere: bright steel with a thin triangular facet grid
/// (rows offset by half a panel, so the joints read as triangles).
fn panel(x: i32, y: i32, z: i32) -> Part {
    let (dx, dz) = (f64::from(x) + 0.5 - CX, f64::from(z) + 0.5 - CX);
    let row = y.div_euclid(4);
    let az = (dz.atan2(dx).to_degrees() + 360.0) / 15.0 + if row % 2 == 0 { 0.0 } else { 0.5 };
    let edge = az.fract() < 0.12 || y.rem_euclid(4) == 0;
    b(if edge { SMOOTH_STONE } else { IRON_BLOCK })
}

/// The sphere: a two-thick steel shell with the glass band, two floors and a hollow inside.
fn sphere(g: &mut Grid) {
    let cy = SPHERE_H;
    for h in (SPHERE_H - SPHERE_R) as i32..=(SPHERE_H + SPHERE_R) as i32 {
        let y = ly(h);
        let dy = f64::from(h) + 0.5 - cy;
        let r2 = SPHERE_R * SPHERE_R - dy * dy;
        if r2 < 0.0 {
            continue;
        }
        let ro = r2.sqrt();
        let ri = (ro - 1.6).max(0.0);
        let n = ro.ceil() as i32 + 1;
        for z in C - n..=C + n {
            for x in C - n..=C + n {
                let d = dist(x, z);
                if d > ro {
                    continue;
                }
                let glass = (BAND_BOTTOM..BAND_TOP).contains(&h) && d > ro - 1.2;
                if glass {
                    let blk = if h < CAFE_FLOOR {
                        TINTED_GLASS
                    } else {
                        LIGHT_GRAY_STAINED_GLASS
                    };
                    g.set(x, y, z, b(blk));
                } else if d > ri || ri < 1.0 || !(DECK_FLOOR..=BAND_TOP).contains(&h) {
                    g.set(x, y, z, panel(x, y, z));
                } else if h == DECK_FLOOR || h == CAFE_FLOOR {
                    g.set(x, y, z, b(SMOOTH_STONE));
                }
            }
        }
    }
    // Ceiling of the restaurant so the hollow is closed above the band.
    let ct = ly(BAND_TOP);
    for z in C - 15..=C + 15 {
        for x in C - 15..=C + 15 {
            if g.get(x, ct, z).is_none() && dist(x, z) < 14.0 {
                g.set(x, ct, z, b(SMOOTH_STONE));
            }
        }
    }
}

/// Upper shaft above the sphere and the antenna mast with red and white bands.
fn mast(g: &mut Grid) {
    for h in CONE_BOTTOM..CONE_TOP {
        let t = f64::from(h - CONE_BOTTOM) / f64::from(CONE_TOP - CONE_BOTTOM);
        let y = ly(h);
        disc(g, y, 4.5 - 1.5 * t, |x, z| concrete(x, y, z));
    }
    for h in CONE_TOP..TOTAL_H {
        let y = ly(h);
        let (r, band) = if h < MAST_WIDE_TOP {
            (2.8, false)
        } else if h < MAST_WHITE_TOP {
            (1.7, false)
        } else if h < 307 {
            (1.5, true)
        } else if h < 332 {
            (1.0, true)
        } else {
            (0.6, true)
        };
        let red = band && ((h - MAST_WHITE_TOP) / 7) % 2 == 1 || h >= TOTAL_H - 4;
        let blk = if red { RED_CONCRETE } else { WHITE_CONCRETE };
        disc(g, y, r, |_, _| b(blk));
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    shaft(&mut g);
    sphere(&mut g);
    mast(&mut g);
    finish(&g)
}
