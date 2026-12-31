//! Jefferson Memorial (Washington, D.C., Tidal Basin, Q326183) at one block per metre, x east, y up, z south.
//!
//! John Russell Pope's Pantheon-inspired rotunda (dedicated 1943) of white Vermont (Danby) marble. It faces north
//! toward the Tidal Basin and the White House, so no turn is needed: the whole model is built north-up.
//! Everything except the portico is a body of revolution about the centre cell boundary, drawn straight into the grid.
//!
//! Real figures: 26 Ionic columns in the circular colonnade, building about 165 ft (50 m) across; portico with a
//! triangular pediment (Wikipedia "Jefferson Memorial"); bronze statue 19 ft (5.8 m) by Rudulph Evans (same page);
//! a shallow dome. OSM building parts (ways 248460xxx, mapped from imagery) give the rest: colonnade centres on a
//! ring of radius about 22 m, columns topping out 16.5 m above the ground (plinth 4 m, so shaft and capital about
//! 12.5 m), peristyle entablature and roof to 24 m, rotunda wall 37.5 m across to 29 m, dome 34.4 m across rising to
//! 39 m, plinth of three tiers 58 m across, 8 columns across the front of the portico. Chamber radius, wall openings,
//! pedestal height and the pediment rise are estimates (est.).

use super::kit::*;

/// Ground point the model centre is pinned to: the centre of the OSM rotunda and plinth parts.
pub const LAT: f64 = 38.881_395;
pub const LON: f64 = -77.036_558;
/// OSM building parts of the memorial (columns, portico, rotunda, dome, plinth tiers).
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 66418912),
    ("way", 248460766),
    ("way", 248460781),
    ("way", 248460682),
    ("way", 248460774),
    ("way", 1491844988),
    ("way", 248460767),
    ("way", 248460770),
    ("way", 248460688),
    ("way", 248460689),
    ("way", 248460786),
    ("way", 248460718),
    ("way", 248460737),
    ("way", 248460705),
    ("way", 248460756),
    ("way", 248460753),
    ("way", 248460706),
    ("way", 248460727),
    ("way", 248460745),
    ("way", 248460693),
    ("way", 248460694),
    ("way", 248460707),
    ("way", 248460708),
    ("way", 248460691),
    ("way", 248460747),
    ("way", 248460695),
    ("way", 248460704),
    ("way", 248460754),
    ("way", 248460711),
    ("way", 248460692),
    ("way", 248460751),
    ("way", 248460702),
    ("way", 248460710),
    ("way", 248460715),
    ("way", 248460723),
    ("way", 248460701),
    ("way", 248460732),
    ("way", 248460696),
    ("way", 248460698),
    ("way", 248460699),
    ("way", 248460742),
    ("way", 248460697),
    ("way", 248460700),
    ("way", 248460703),
    ("way", 248460709),
];
/// Model XZ of the centre (a cell boundary, so the rings are exactly symmetric).
pub const ANCHOR_X: f64 = 35.0;
pub const ANCHOR_Z: f64 = 35.0;
/// Two layers of footing under the lowest tier; layer `GROUND_Y` is the first one above the ground.
pub const GROUND_Y: i32 = 2;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
pub const SUPPRESS_HALF_X: f64 = 36.0;
pub const SUPPRESS_HALF_Z: f64 = 36.0;
pub const REACH_M: i32 = 36;
pub const HEIGHT: i32 = TOP + 1 - GROUND_Y;

/// Model centre (cell boundary) in the grid.
const C: i32 = 35;
const G: i32 = GROUND_Y;
/// Top layer of the dome.
const TOP: i32 = G + 38;

/// Ring of the colonnade (m, centre of the columns) and of the walls.
const RING_R: f64 = 22.0;
const WALL_OUT: f64 = 18.75;
const WALL_IN: f64 = 14.5;
const DOME_R: f64 = 17.2;
const DOME_RISE: f64 = 10.0;
const SPRING: i32 = G + 29;
const SLOTS: i32 = 33;

const WHITE: Block = QUARTZ_BLOCK;
const TRIM: Block = SMOOTH_QUARTZ;
const COLUMN: Block = QUARTZ_PILLAR;
const BASE: Block = SMOOTH_STONE;
const DOME: Block = SMOOTH_STONE;
const PEDESTAL: Block = POLISHED_ANDESITE;
const BRONZE: Block = WAXED_EXPOSED_COPPER;

/// Radius of a cell centre from the model centre.
fn rad(x: i32, z: i32) -> f64 {
    (f64::from(x) + 0.5 - f64::from(C)).hypot(f64::from(z) + 0.5 - f64::from(C))
}

/// Visits every cell of the square around the centre.
fn each(mut f: impl FnMut(i32, i32)) {
    for z in 0..=2 * C {
        for x in 0..=2 * C {
            f(x, z);
        }
    }
}

/// Footing, the three circular tiers, the chamber floor, the portico platform and the north flight.
fn plinth(g: &mut Grid) {
    each(|x, z| {
        let r = rad(x, z);
        if r <= 29.0 {
            g.fill((x, x), (0, G + 1), (z, z), b(BASE));
        }
        if r <= 27.5 {
            g.set(x, G + 2, z, b(WHITE));
        }
        if r <= 26.0 {
            g.set(x, G + 3, z, b(TRIM));
        }
    });
    // Portico platform (floor at 4 m) and its treads.
    g.fill((C - 17, C + 16), (0, G + 3), (C - 27, C - 12), b(WHITE));
    g.fill((C - 17, C + 16), (G + 3, G + 3), (C - 27, C - 12), b(TRIM));
    // North flight: the mapped plaza in front stands 3 m, so the treads rise from 3 m to 3.5 m to the 4 m floor.
    g.fill((C - 17, C + 16), (0, G + 2), (C - 30, C - 29), b(BASE));
    g.fill((C - 17, C + 16), (0, G + 2), (C - 28, C - 28), b(WHITE));
    g.fill(
        (C - 17, C + 16),
        (G + 3, G + 3),
        (C - 28, C - 28),
        Part::Slab(SMOOTH_QUARTZ_SLAB, false),
    );
    g.fill((C - 17, C + 16), (G + 3, G + 3), (C - 27, C - 27), b(WHITE));
}

/// One Ionic column: base, shaft, flared capital with volutes, abacus. `px`, `pz` are the centre in cell units.
fn column(g: &mut Grid, px: f64, pz: f64) {
    let (ux, uz) = (px.round() as i32 - 1, pz.round() as i32 - 1);
    let y = G + 4;
    g.fill(
        (ux - 1, ux + 2),
        (y, y),
        (uz - 1, uz + 2),
        Part::Slab(SMOOTH_QUARTZ_SLAB, false),
    );
    g.fill((ux, ux + 1), (y, y), (uz, uz + 1), b(TRIM));
    g.fill((ux, ux + 1), (y + 1, G + 14), (uz, uz + 1), b(COLUMN));
    g.fill((ux, ux + 1), (G + 15, G + 15), (uz, uz + 1), b(TRIM));
    for d in Dir::ALL {
        let (dx, dz) = d.step();
        for t in 0..2 {
            let (sx, sz) = if dx != 0 {
                (ux + if dx > 0 { 2 } else { -1 }, uz + t)
            } else {
                (ux + t, uz + if dz > 0 { 2 } else { -1 })
            };
            g.set(sx, G + 15, sz, hung(SMOOTH_QUARTZ_STAIRS, d.back()));
        }
    }
    g.fill(
        (ux - 1, ux + 2),
        (G + 16, G + 16),
        (uz - 1, uz + 2),
        Part::Slab(SMOOTH_QUARTZ_SLAB, false),
    );
    g.fill((ux, ux + 1), (G + 16, G + 16), (uz, uz + 1), b(TRIM));
}

/// The 26-column ring (33 slots, the seven on the portico side left out) and the portico columns.
fn colonnade(g: &mut Grid) {
    let step = std::f64::consts::TAU / f64::from(SLOTS);
    for i in 4..=SLOTS - 4 {
        let a = f64::from(i) * step;
        column(
            g,
            f64::from(C) + RING_R * a.sin(),
            f64::from(C) - RING_R * a.cos(),
        );
    }
    // Portico: 8 across the front, 2 more behind each end column (the third pair is the ring's slot 4).
    for k in 0..8 {
        column(
            g,
            f64::from(C) + (f64::from(k) - 3.5) * 3.9,
            f64::from(C) - 25.5,
        );
    }
    for s in [-1.0, 1.0] {
        column(g, f64::from(C) + s * 13.65, f64::from(C) - 21.1);
    }
}

/// Entablature, stepped roof of the peristyle, rotunda wall with its cornice and the four openings.
fn rotunda(g: &mut Grid) {
    each(|x, z| {
        let r = rad(x, z);
        if (18.0..=24.6).contains(&r) {
            g.set(x, G + 17, z, b(WHITE));
            g.set(x, G + 18, z, b(TRIM));
            if r <= 24.0 {
                g.set(x, G + 19, z, b(WHITE));
            } else {
                g.set(x, G + 19, z, Part::Slab(SMOOTH_QUARTZ_SLAB, false));
            }
        }
        // Peristyle roof: a gentle slope from the cornice up to the wall, full blocks and slabs.
        if (18.0..=24.2).contains(&r) {
            let h = f64::from(G + 20) + 4.0 * (24.2 - r) / 5.2;
            let n = h.floor() as i32;
            for y in G + 20..n {
                g.set(x, y, z, b(WHITE));
            }
            if h - f64::from(n) >= 0.5 {
                g.set(x, n, z, Part::Slab(SMOOTH_QUARTZ_SLAB, false));
            }
        }
        // Rotunda wall from the floor to the cornice, hollow inside.
        if (WALL_IN..=WALL_OUT).contains(&r) {
            g.fill((x, x), (G + 4, G + 28), (z, z), b(WHITE));
        }
        if (WALL_IN..=WALL_OUT + 0.6).contains(&r) {
            g.set(x, G + 26, z, b(TRIM));
            g.set(x, G + 28, z, b(WHITE));
        }
        if (WALL_IN..=WALL_OUT + 1.1).contains(&r) {
            g.set(x, G + 27, z, b(TRIM));
        }
        // Flat ledge at the foot of the dome and an inner base course.
        if (DOME_R..=WALL_OUT + 0.6).contains(&r) {
            g.set(x, G + 28, z, b(TRIM));
        }
        if (WALL_IN..WALL_IN + 1.0).contains(&r) {
            g.fill((x, x), (G + 4, G + 5), (z, z), b(TRIM));
        }
    });
    // Four openings, 9 m wide and 12 m high; the north one is the entrance. The floor stays.
    each(|x, z| {
        let (dx, dz) = (
            f64::from(x) + 0.5 - f64::from(C),
            f64::from(z) + 0.5 - f64::from(C),
        );
        let r = dx.hypot(dz);
        if (WALL_IN - 0.5..=WALL_OUT + 1.5).contains(&r) && dx.abs().min(dz.abs()) <= 4.5 {
            for y in G + 4..=G + 15 {
                g.clear(x, y, z);
            }
        }
    });
}

/// Outer dome (a shallow spherical cap, 34.4 m across rising 10 m) and its inner skin.
fn dome(g: &mut Grid) {
    let ro = (DOME_R * DOME_R + DOME_RISE * DOME_RISE) / (2.0 * DOME_RISE);
    let ri_rise = 8.5;
    let ri = (WALL_IN * WALL_IN + ri_rise * ri_rise) / (2.0 * ri_rise);
    each(|x, z| {
        let r = rad(x, z);
        if r > DOME_R {
            return;
        }
        let ho = f64::from(SPRING) + (ro * ro - r * r).sqrt() - (ro * ro - DOME_R * DOME_R).sqrt();
        let hi = if r < WALL_IN {
            f64::from(SPRING) + (ri * ri - r * r).sqrt() - (ri * ri - WALL_IN * WALL_IN).sqrt()
        } else {
            f64::from(SPRING)
        };
        let n = ho.floor() as i32;
        let lo = (hi.ceil() as i32).min(n - 2).max(SPRING);
        for y in lo..n {
            // Inner skin in white with concentric bands every 3 m of radius.
            let skin = y == lo && r < WALL_IN;
            let blk = if skin {
                if (r / 3.0) as i32 % 2 == 0 {
                    WHITE
                } else {
                    TRIM
                }
            } else {
                DOME
            };
            g.set(x, y, z, b(blk));
        }
        if ho - f64::from(n) >= 0.5 {
            g.set(x, n, z, Part::Slab(SMOOTH_STONE_SLAB, false));
        }
    });
}

/// Pedestal and the bronze Jefferson, 5.8 m (6 cells), facing north.
fn statue(g: &mut Grid) {
    let y = G + 4;
    g.fill((C - 3, C + 2), (y, y + 2), (C - 3, C + 2), b(PEDESTAL));
    g.fill(
        (C - 3, C + 2),
        (y + 3, y + 3),
        (C - 3, C + 2),
        Part::Slab(POLISHED_ANDESITE_SLAB, false),
    );
    let s = y + 3;
    // Cloak, legs and chest, shoulders, head; a hand at the front.
    g.fill((C - 2, C + 1), (s, s + 4), (C - 1, C), b(BRONZE));
    g.fill((C - 1, C), (s + 5, s + 5), (C - 1, C), b(BRONZE));
    g.set(C - 2, s + 2, C - 2, b(BRONZE));
}

/// Portico entablature, the gable roof and the recessed tympanum with its raking frame.
fn portico(g: &mut Grid) {
    let (x0, x1) = (C - 17, C + 16);
    for z in C - 28..=C - 8 {
        for x in x0..=x1 {
            if rad(x, z) < 18.0 {
                continue;
            }
            for y in G + 17..=G + 19 {
                g.set(x, y, z, b(if y == G + 18 { TRIM } else { WHITE }));
            }
            let dx = (f64::from(x) + 0.5 - f64::from(C)).abs();
            let top = f64::from(G + 20) + 5.8 * (1.0 - dx / 17.5);
            let n = top.floor() as i32;
            let front = z == C - 28;
            for y in G + 20..n {
                if front && f64::from(y) < top - 1.6 {
                    continue; // recessed tympanum: the front row keeps only the frame
                }
                g.set(x, y, z, b(if front { TRIM } else { WHITE }));
            }
            if top - f64::from(n) >= 0.5 {
                g.set(x, n, z, Part::Slab(SMOOTH_QUARTZ_SLAB, false));
            }
        }
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    plinth(&mut g);
    colonnade(&mut g);
    rotunda(&mut g);
    portico(&mut g);
    dome(&mut g);
    statue(&mut g);
    finish(&g)
}
