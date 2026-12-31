//! Sfinxul și Babele (Q3623938) on the Bucegi plateau, about 2,200 m, at one block per metre,
//! x east, y up, z south. Two natural conglomerate formations, about 237 m apart (positions from
//! the en/ro Wikipedia coordinates, good to 30-50 m, est.), built as separate rock parts so each
//! stands on its own ground (`lm!(on_terrain ...)`):
//! - the Sphinx: one block about 12 m x 7 m, 8 m high (ro/en Wikipedia: 8 m x 12 m), a long
//!   "body" at 4-5 m with a head block rising to 8 m and a brow, nose and chin in profile. Face
//!   direction is not documented; est.: it looks south-west, seen in profile from the Babele side
//!   (folklore sources only say the face shows from the east/north-east; the 1936 and modern
//!   photos show it from the side).
//! - the Babele ("old women"): six mushroom rocks, 5-9 m high with caps 6-10 m wide on stems
//!   2-4 m thick (est. from photos; Baba Mare about 9 m, Baba Mica about 6 m), in a 40 x 30 m group.
//!
//! Palette: warm grey-beige conglomerate: stone with large buff (dripstone) and brown (coarse dirt)
//! patches and two buff courses; no per-column dithering. Every rock has a footing (y 0..4) of its own
//! rock under its lowest layer, which the terrain placement carries down to the ground.

use std::f64::consts::PI;

use super::kit::*;

/// Midpoint of the two groups (45.4074, 25.4707).
pub const LAT: f64 = 45.4074;
pub const LON: f64 = 25.4707;
pub const OSM_IDS: &[(&str, u64)] = &[];
/// Anchor cell (the midpoint) in the model frame.
const AX: i32 = 100;
const AZ: i32 = 160;
pub const ANCHOR_X: f64 = AX as f64;
pub const ANCHOR_Z: f64 = AZ as f64;
/// Footing layers 0..4 below the rock's lowest layer.
pub const GROUND_Y: i32 = 5;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
pub const SUPPRESS_HALF_X: f64 = 1.0;
pub const SUPPRESS_HALF_Z: f64 = 1.0;
pub const REACH_M: i32 = 140;
/// Baba Mare: layers 5..13, top layer 13.
pub const HEIGHT: i32 = 9;

/// Sphinx (45.40851 N, 25.47020 E, SummitPost) and Babele centre (Wikipedia coordinates) relative to
/// the anchor (m east, south).
const SPHINX_AT: (i32, i32) = (-39, -124);
const BABELE_AT: (i32, i32) = (70, 91);
/// Sphinx body length (u, tail to nose) and the direction the head faces (deg clockwise from east
/// toward south; 135 = south-west, est.: no source gives the facing).
const SPHINX_LEN: f64 = 12.0;
const SPHINX_TURN_DEG: f64 = 135.0;

/// Top of the Sphinx (layers above the ground layer) at distance `u` m from the tail: back 4.5 m,
/// a steep rise behind the neck to the 8 m head block (Commons photos: the back of the head slopes up
/// to a flat cap).
fn sphinx_top(u: f64) -> f64 {
    let ramp =
        |a: f64, b: f64, ya: f64, yb: f64| ya + (yb - ya) * ((u - a) / (b - a)).clamp(0.0, 1.0);
    if u < 6.0 {
        ramp(0.0, 2.0, 3.0, 4.5)
    } else {
        ramp(6.0, 8.0, 4.5, 8.0)
    }
}

/// Front limit (u) of the face at layer `t`, from the profile photos: undercut chin pedestal at the
/// base, chin, mouth, nose about 1 m proud, an eye hollow, then a brow lip overhanging it by ~1.5 m.
fn sphinx_front(t: i32) -> f64 {
    match t {
        0 => 10.0,
        1 | 2 => 10.9,
        3 => 10.4,
        4 | 5 => 11.4,
        6 => 10.3,
        _ => 11.8,
    }
}

/// Half-width of the block across (v) at distance `u`: a 7 m body, narrower head and face.
fn sphinx_half_width(u: f64) -> f64 {
    if u < 6.0 {
        3.5
    } else if u < 9.5 {
        3.5 - 0.5 * (u - 6.0) / 3.5
    } else {
        3.0 - 0.8 * ((u - 9.5) / 2.3).clamp(0.0, 1.0)
    }
}

/// The Sphinx rasterised straight into the world frame (no grid turn): each cell is tested against
/// the rotated profile, so the outline stays smooth. Centre of the model at (cx, cz).
fn sphinx(g: &mut Grid, cx: i32, cz: i32) {
    let th = SPHINX_TURN_DEG.to_radians();
    let (dx, dz) = (th.cos(), th.sin());
    for z in -14..=14 {
        for x in -14..=14 {
            let (px, pz) = (f64::from(x) + 0.5, f64::from(z) + 0.5);
            let u = px * dx + pz * dz + SPHINX_LEN / 2.0;
            let v = (-px * dz + pz * dx).abs();
            if !(0.0..SPHINX_LEN).contains(&u) {
                continue;
            }
            let hw = sphinx_half_width(u);
            if v > hw {
                continue;
            }
            // Rounded flanks: the top drops by up to 1.5 m over the outer 40 % of the half-width.
            let e = ((v / hw - 0.6) / 0.4).max(0.0);
            let top = (sphinx_top(u) - 1.5 * e * e).round() as i32;
            let (wx, wz) = (cx + x, cz + z);
            for t in 0..top.max(2) {
                if u > sphinx_front(t) {
                    continue;
                }
                let y = GROUND_Y + t;
                let p = rock(y, f64::from(wx), f64::from(wz), t == top - 1);
                g.set(wx, y, wz, p);
                if t == 0 {
                    for fy in 0..GROUND_Y {
                        g.set(wx, fy, wz, p);
                    }
                }
            }
        }
    }
}

/// A Babele rock: centre offset from the group centre (m), height, cap radius, stem radius (m), seed.
type Baba = (i32, i32, i32, f64, f64, f64);
const BABELE: [Baba; 6] = [
    (0, 0, 9, 5.0, 1.8, 0.3),   // Baba Mare
    (-14, 6, 6, 3.5, 1.3, 1.1), // Baba Mica
    (12, -8, 7, 4.0, 1.6, 2.0),
    (8, 10, 5, 3.0, 1.2, 2.9),
    (-10, -9, 8, 4.5, 1.7, 3.7),
    (19, 4, 6, 3.2, 1.3, 4.6),
];

/// Conglomerate colour: Bucegi conglomerate is warm grey-beige. Stone base, large buff patches
/// (dripstone) and smaller brown ones (coarse dirt) from low-frequency fields in world position
/// (no per-column dithering), plus two buff courses on the Babele (y 7, 11).
fn rock(y: i32, px: f64, pz: f64, top: bool) -> Part {
    if top {
        return b(STONE);
    }
    let buff = (px * 0.31 + 1.3).sin() + (pz * 0.27 - 0.4).sin() + ((px + pz) * 0.19).sin();
    let brown = (px * 0.23 - 2.1).sin() + (pz * 0.29 + 0.8).sin() + ((px - pz) * 0.17).sin();
    match y {
        7 | 11 => b(DRIPSTONE_BLOCK),
        _ if brown > 1.25 => b(COARSE_DIRT),
        _ if buff > 0.0 => b(DRIPSTONE_BLOCK),
        _ => b(STONE),
    }
}

/// Radius (m) of a Babele rock at layer `t` (0 = lowest) of `h`: stem flaring at the base, then a
/// cap with a sloped underside, widest in the middle and rounded on top.
fn baba_radius(t: i32, h: i32, cap: f64, stem: f64) -> f64 {
    let cap_layers = (h / 2).max(3);
    let t0 = h - cap_layers;
    if t < t0 {
        let u = 1.0 - f64::from(t) / f64::from(t0.max(1));
        return stem * (1.0 + 0.35 * u * u);
    }
    let k = t - t0;
    let f = match k {
        0 => 0.62,
        1 => 0.9,
        _ if k == cap_layers - 1 => 0.72,
        _ => 1.0,
    };
    cap * f
}

/// One Babele rock at (cx, cz) in the model frame, footing y 0..4 under its lowest layer.
fn baba(g: &mut Grid, cx: i32, cz: i32, h: i32, cap: f64, stem: f64, seed: f64) {
    let reach = (cap * 1.2).ceil() as i32 + 1;
    for dz in -reach..=reach {
        for dx in -reach..=reach {
            let (fx, fz) = (f64::from(dx), f64::from(dz));
            let r = fx.hypot(fz);
            let th = fz.atan2(fx);
            // Smooth lumpiness of the outline (low harmonics only).
            let wob = 1.0 + 0.10 * (2.0 * th + seed).sin() + 0.07 * (3.0 * th + 2.0 * seed).sin();
            for t in 0..h {
                if r > baba_radius(t, h, cap, stem) * wob {
                    continue;
                }
                let y = GROUND_Y + t;
                let (px, pz) = (f64::from(cx + dx), f64::from(cz + dz));
                let p = rock(y, px, pz, t == h - 1);
                g.set(cx + dx, y, cz + dz, p);
                if t == 0 {
                    for fy in 0..GROUND_Y {
                        g.set(cx + dx, fy, cz + dz, p);
                    }
                }
            }
        }
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();

    // The Sphinx at its mapped position.
    sphinx(&mut g, AX + SPHINX_AT.0, AZ + SPHINX_AT.1);

    // The Babele group, each rock its own part.
    let (bx, bz) = (AX + BABELE_AT.0, AZ + BABELE_AT.1);
    for &(dx, dz, h, cap, stem, seed) in &BABELE {
        baba(&mut g, bx + dx, bz + dz, h, cap, stem, seed * PI / 3.0);
    }
    finish(&g)
}
