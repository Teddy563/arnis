//! Pyramids of Khafre (Q208358) and Menkaure with its three queens' pyramids, one block per metre,
//! x east, y up, z south. Khafre's centre is cell (343, 108); every part is axis-aligned.
//!
//! Sources: en Wikipedia "Pyramid of Khafre" (base 215.5 m, height today 136.4 m, slope 53 deg 8' =
//! rise/run 4/3, Tura casing on the top third, pink granite lowest course), "Pyramid of Menkaure"
//! (base 102.2 x 104.6 m, height 61 m, slope 1.25, red Aswan granite lowest courses, Vyse breach on
//! the north face), Wikidata, OSM ways 4420396 (Khafre), 4420398 (Menkaure), 25416060/67/93 (queens).
//!
//! Hollow shells. Faces are full blocks plus slabs at the true slope (smooth); the bare core is drawn
//! as regular terraces (one course of `period` m) so it reads as stepped masonry, not as noise.

use super::kit::*;

pub const LAT: f64 = 29.97599;
pub const LON: f64 = 31.130737;
/// Menkaure and the queens carry no Khafre wikidata tag; Khafre's way is hidden by the QID match.
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 4420398),
    ("way", 25416060),
    ("way", 25416067),
    ("way", 25416093),
];
/// Centre of Khafre's cell (343, 108).
pub const ANCHOR_X: f64 = 343.5;
pub const ANCHOR_Z: f64 = 108.5;
/// Layers 0..3 are the dug-in foundation under Khafre; Menkaure and the queens stand 1 m lower.
pub const GROUND_Y: i32 = 3;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Box around Khafre only (also the ground sampling box); the mortuary temple 163 m east stays OSM.
pub const SUPPRESS_HALF_X: f64 = 108.0;
pub const SUPPRESS_HALF_Z: f64 = 108.0;
pub const REACH_M: i32 = 610;
pub const HEIGHT: i32 = 137;

const CORE: Block = CUT_SANDSTONE;
const CORE_SLAB: Block = CUT_SANDSTONE_SLAB;
/// Vertical thickness of the shell on flat treads, in layers (smooth faces come out 3 cells thick).
const SHELL: i32 = 2;

/// One pyramid: centre cell, half base (m), slope (rise/run), surviving height, ground layer.
struct Pyr {
    cx: i32,
    cz: i32,
    hx: f64,
    hz: f64,
    slope: f64,
    cap: f64,
    gy: i32,
    /// Terrace height of the bare core (m).
    period: i32,
    /// Smooth red/pink granite below this surface height (m), 0 for none.
    granite: f64,
    /// Smooth pale limestone casing from this surface height up (m), 0 for none.
    casing: f64,
    /// Vyse breach on the north face.
    breach: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Core,
    Granite,
    Casing,
    Platform,
    Breach,
}

struct Col {
    top: i32,
    slab: bool,
    kind: Kind,
}

fn col(p: &Pyr, dx: i32, dz: i32) -> Option<Col> {
    let e = (p.hx - dx.abs() as f64).min(p.hz - dz.abs() as f64);
    if e <= 0.0 {
        return None;
    }
    let h = (e * p.slope).min(p.cap);
    let hs = (h * 2.0).round() / 2.0;
    let smooth = |kind| {
        let full = hs.floor() as i32;
        Col {
            top: p.gy + full - 1,
            slab: hs - hs.floor() > 0.25,
            kind,
        }
    };
    if h >= p.cap - 1e-9 {
        return Some(smooth(if p.casing > 0.0 {
            Kind::Casing
        } else {
            Kind::Platform
        }));
    }
    if hs < p.granite {
        return Some(smooth(Kind::Granite));
    }
    if p.casing > 0.0 && h >= p.casing {
        return Some(smooth(Kind::Casing));
    }
    let full = (h / p.period as f64).floor() as i32 * p.period;
    let mut c = Col {
        top: p.gy + full - 1,
        slab: false,
        kind: Kind::Core,
    };
    // Vyse breach: a V-shaped trench in the north face, widest at the top
    if p.breach && dz < 0 && dz.abs() as f64 >= dx.abs() as f64 && h > 30.0 {
        let half = 7.5 * (h - 30.0) / (p.cap - 30.0);
        if (dx.abs() as f64) <= half {
            c.top -= 5;
            c.kind = Kind::Breach;
        }
    }
    Some(c)
}

fn solid(kind: Kind, rel: i32, p: &Pyr) -> Part {
    match kind {
        Kind::Granite => b(POLISHED_GRANITE),
        Kind::Casing => b(SMOOTH_QUARTZ),
        Kind::Breach => b(if rel % 5 == 0 {
            STONE_BRICKS
        } else {
            SANDSTONE
        }),
        // every 4th course a darker full-course band
        Kind::Core if (rel / p.period) % 4 == 3 => b(SANDSTONE),
        _ => b(CORE),
    }
}

fn slab(kind: Kind) -> Part {
    match kind {
        Kind::Granite => Part::Slab(POLISHED_GRANITE_SLAB, false),
        Kind::Casing => Part::Slab(SMOOTH_QUARTZ_SLAB, false),
        _ => Part::Slab(CORE_SLAB, false),
    }
}

fn pyramid(g: &mut Grid, p: &Pyr) {
    let (rx, rz) = (p.hx as i32 + 1, p.hz as i32 + 1);
    let top_of = |dx: i32, dz: i32| col(p, dx, dz).map_or(p.gy, |c| c.top.max(p.gy));
    for dx in -rx..=rx {
        for dz in -rz..=rz {
            let Some(c) = col(p, dx, dz) else { continue };
            let (x, z) = (p.cx + dx, p.cz + dz);
            // foundation and floor: no pit under the base
            for y in 0..p.gy {
                g.set(x, y, z, b(CORE));
            }
            g.set(
                x,
                p.gy,
                z,
                if c.kind == Kind::Granite {
                    b(POLISHED_GRANITE)
                } else {
                    b(CORE)
                },
            );
            let low = top_of(dx + 1, dz)
                .min(top_of(dx - 1, dz))
                .min(top_of(dx, dz + 1))
                .min(top_of(dx, dz - 1));
            let bottom = (low.min(c.top) - SHELL + 1).max(p.gy + 1);
            for y in bottom..=c.top {
                g.set(x, y, z, solid(c.kind, y - p.gy, p));
            }
            if c.slab && c.top >= p.gy - 1 {
                g.set(x, c.top + 1, z, slab(c.kind));
            }
        }
    }
}

/// A dark 1 x 2 recess in the north face, `rel` m above the ground layer, on the axis.
fn entrance(g: &mut Grid, p: &Pyr, rel: i32) {
    let y = p.gy + rel;
    let k = (0..=p.hz as i32)
        .rev()
        .find(|&k| col(p, 0, -k).is_some_and(|c| c.top > y));
    if let Some(k) = k {
        g.set(p.cx, y, p.cz - k, b(BLACKSTONE));
        g.set(p.cx, y + 1, p.cz - k, b(BLACKSTONE));
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    let khafre = Pyr {
        cx: 343,
        cz: 108,
        hx: 107.65,
        hz: 107.65,
        slope: 4.0 / 3.0,
        cap: 136.4,
        gy: GROUND_Y,
        period: 6,
        granite: 1.5,
        casing: 90.0,
        breach: false,
    };
    pyramid(&mut g, &khafre);
    entrance(&mut g, &khafre, 11);
    let menkaure = Pyr {
        cx: 104,
        cz: 495,
        hx: 51.1,
        hz: 52.3,
        slope: 1.25,
        cap: 61.0,
        gy: GROUND_Y - 1,
        period: 5,
        granite: 9.5,
        casing: 0.0,
        breach: true,
    };
    pyramid(&mut g, &menkaure);
    entrance(&mut g, &menkaure, 4);
    // queens' pyramids G3a (granite lower courses), G3b, G3c (ruined cores), half bases from the OSM outlines
    for (cx, cz, hx, hz, granite) in [
        (108, 594, 17.25, 17.5, 6.0),
        (61, 593, 15.8, 15.65, 0.0),
        (16, 595, 14.9, 14.0, 0.0),
    ] {
        pyramid(
            &mut g,
            &Pyr {
                cx,
                cz,
                hx,
                hz,
                slope: 1.28,
                cap: 21.2,
                gy: GROUND_Y - 1,
                period: 4,
                granite,
                casing: 0.0,
                breach: false,
            },
        );
    }
    finish(&g)
}
