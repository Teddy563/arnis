//! Cetatea Neamț (Târgu Neamț, Q2388225) at one block per metre, x east, y up, z south.
//!
//! Moldavian fortress of Petru Mușat (1395) with Stephen the Great's outer north wall and bastions
//! (1475-76), restored 2007-09. The Mușatin fort is an irregular quadrilateral (sides 38.5 / 47 / 37.5 /
//! 40 m, walls 3 m thick, 18 to 22 m high) with four corner towers built into the wall line, an east and
//! a west range and a south range round the courtyard, no rooms on the north side; the pointed Gothic
//! gate is in the north-east tower. Sources: en/ro Wikipedia, OSM way 264721095 (castle area, 3239 m2).
//! Tower height and cap shape (four-sided dark shingle) and the range heights are estimates.
//!
//! Every shape is sampled straight onto the world grid by frame coordinates (north up, metres from
//! the outline centroid) turned by 8.2 degrees, so nothing is resampled twice. The outer yard north of
//! the fort stays open: only its walls and bastions are built.

use super::kit::*;
use std::f64::consts::TAU;

/// Outline centroid (OSM way 264721095).
pub const LAT: f64 = 47.2144293;
pub const LON: f64 = 26.3434301;
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 264725146),
    ("way", 264725149),
    ("way", 264725150),
    ("way", 264725151),
    ("way", 264725148),
    ("way", 264725147),
];
pub const ANCHOR_X: f64 = 62.0;
pub const ANCHOR_Z: f64 = 62.0;
/// Layers 0 and 1 are the rock footing under walls and towers; the courtyard floor is layer 2.
pub const GROUND_Y: i32 = 2;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 2;
pub const SUPPRESS_HALF_X: f64 = 24.0;
pub const SUPPRESS_HALF_Z: f64 = 44.0;
pub const REACH_M: i32 = 50;
pub const HEIGHT: i32 = 34;

const TURN_DEG: f64 = 8.2;
const G: i32 = GROUND_Y;

/// Mușatin fort outline (outer faces, metres east, south of the anchor, north up), from the OSM tower
/// and wall-strip ways 264725146-51: the north tower pair and wall, the east, south and west ranges.
const F: [(f64, f64); 15] = [
    (-20.4, -12.2),
    (-11.4, -11.2),
    (7.4, -9.4),
    (18.0, -8.1),
    (17.7, 2.8),
    (15.2, 15.2),
    (8.7, 32.8),
    (3.2, 43.5),
    (-0.7, 44.2),
    (-24.2, 28.2),
    (-26.4, 29.9),
    (-31.4, 27.9),
    (-27.3, 17.5),
    (-25.4, 12.7),
    (-22.3, -3.9),
];
/// Corner towers: centre and half width (the NW and NE ones are the OSM tower ways 264725148 / 264725147).
const TOWERS: [(f64, f64, f64); 4] = [
    (-16.8, -7.2, 4.8),
    (12.4, -3.4, 5.6),
    (-28.0, 26.0, 4.0),
    (2.0, 40.0, 4.0),
];
/// Castle area outline (OSM way 264721095).
const O: [(f64, f64); 47] = [
    (3.0, 44.0),
    (9.0, 33.0),
    (15.0, 15.0),
    (18.0, 3.0),
    (29.0, 5.0),
    (31.0, 2.0),
    (33.0, 0.0),
    (33.0, -2.0),
    (31.0, -5.0),
    (30.0, -6.0),
    (30.0, -11.0),
    (31.0, -15.0),
    (31.0, -19.0),
    (33.0, -21.0),
    (34.0, -24.0),
    (34.0, -27.0),
    (32.0, -29.0),
    (30.0, -30.0),
    (28.0, -31.0),
    (25.0, -30.0),
    (24.0, -28.0),
    (12.0, -29.0),
    (11.0, -32.0),
    (7.0, -34.0),
    (5.0, -34.0),
    (2.0, -33.0),
    (1.0, -31.0),
    (-11.0, -33.0),
    (-12.0, -35.0),
    (-13.0, -36.0),
    (-16.0, -37.0),
    (-20.0, -36.0),
    (-23.0, -33.0),
    (-24.0, -30.0),
    (-23.0, -25.0),
    (-20.0, -22.0),
    (-18.0, -21.0),
    (-20.0, -12.0),
    (-22.0, -4.0),
    (-25.0, 13.0),
    (-27.0, 18.0),
    (-28.0, 20.0),
    (-31.0, 28.0),
    (-26.0, 30.0),
    (-24.0, 28.0),
    (-1.0, 44.0),
    (3.0, 44.0),
];
/// Bastion x positions on Stephen's north wall; radius in metres.
const BASTION_X: [f64; 4] = [-15.0, 5.0, 18.0, 31.0];
const BASTION_R: f64 = 4.5;

const WALL: Block = STONE_BRICKS;
const BAND: Block = ANDESITE;
const QUOIN: Block = SMOOTH_SANDSTONE;
const FOOT: Block = COBBLESTONE;
const CAP: Block = DARK_OAK_PLANKS;
const CAP_SLAB: Block = DARK_OAK_SLAB;
const GLASSY: Block = TINTED_GLASS;

/// Layer of the top of the fort walls, the towers, Stephen's wall, the ranges.
const FORT_TOP: i32 = G + 18;
const TOWER_TOP: i32 = G + 26;
const OUTER_TOP: i32 = G + 15;
const SOUTH_TOP: i32 = G + 6;

/// World position of a frame point and back.
struct Fr {
    c: f64,
    s: f64,
}

impl Fr {
    fn new() -> Fr {
        let (s, c) = TURN_DEG.to_radians().sin_cos();
        Fr { c, s }
    }

    fn frame(&self, x: i32, z: i32) -> (f64, f64) {
        let (dx, dz) = (f64::from(x) + 0.5 - ANCHOR_X, f64::from(z) + 0.5 - ANCHOR_Z);
        (self.c * dx + self.s * dz, -self.s * dx + self.c * dz)
    }
}

/// Inside test, distance to the boundary, nearest edge and the distance along it from its start.
fn poly(p: &[(f64, f64)], u: f64, v: f64) -> (bool, f64, usize, f64) {
    let n = p.len();
    let (mut inside, mut best) = (false, (f64::MAX, 0usize, 0.0));
    for i in 0..n {
        let ((x1, z1), (x2, z2)) = (p[i], p[(i + 1) % n]);
        if (z1 > v) != (z2 > v) && u < (x2 - x1) * (v - z1) / (z2 - z1) + x1 {
            inside = !inside;
        }
        let (ex, ez) = (x2 - x1, z2 - z1);
        let len2 = ex * ex + ez * ez;
        if len2 == 0.0 {
            continue;
        }
        let t = (((u - x1) * ex + (v - z1) * ez) / len2).clamp(0.0, 1.0);
        let d = f64::hypot(u - (x1 + t * ex), v - (z1 + t * ez));
        if d < best.0 {
            best = (d, i, t * len2.sqrt());
        }
    }
    (inside, best.0, best.1, best.2)
}

/// Stone course by layer: andesite band every fourth row above a two-row plinth.
fn stone(y: i32) -> Block {
    if y < G {
        FOOT
    } else if y < G + 2 || (y - G) % 4 == 3 {
        BAND
    } else {
        WALL
    }
}

/// Fills `y0..=y1` of a cell with the stone courses.
fn column(g: &mut Grid, x: i32, z: i32, y1: i32) {
    for y in 0..=y1 {
        g.set(x, y, z, b(stone(y)));
    }
}

/// Merlon layer on top of a wall cell: two on, two off along the wall.
fn merlon(g: &mut Grid, x: i32, z: i32, top: i32, s: f64) {
    if (s / 2.0).floor() as i32 % 2 == 0 {
        g.set(x, top + 1, z, b(WALL));
    }
}

fn towers(g: &mut Grid, x: i32, z: i32, u: f64, v: f64) -> bool {
    for (k, &(cx, cz, hw)) in TOWERS.iter().enumerate() {
        let (du, dv) = (u - cx, v - cz);
        if du.abs() > hw || dv.abs() > hw {
            continue;
        }
        let quoin = du.abs() > hw - 1.0 && dv.abs() > hw - 1.0;
        // the pointed Gothic gate of the north-east tower: 4 wide, 5 high, facing east to the bridge
        let gate = k == 1 && (-4.5..-0.5).contains(&v);
        for y in 0..=TOWER_TOP {
            let h = y - G;
            if gate && ((0..=3).contains(&h) || (h == 4 && (-3.5..-1.5).contains(&v))) {
                continue;
            }
            let blk = if y >= G + 2 && quoin { QUOIN } else { stone(y) };
            g.set(x, y, z, b(blk));
        }
        if gate && du > hw - 1.0 {
            // trim stones above the arch
            g.set(x, G + 5, z, b(QUOIN));
        }
        g.set(x, TOWER_TOP, z, b(BAND));
        // four-sided dark shingle cap with a metre of overhang
        for k2 in 0..7 {
            let half = hw + 0.8 - f64::from(k2) * (hw + 0.8) / 7.0;
            if du.abs() <= half && dv.abs() <= half {
                g.set(x, TOWER_TOP + 1 + k2, z, b(CAP));
            }
        }
        return true;
    }
    false
}

/// Slits in the upper third of the fort wall.
fn slit(y: i32, s: f64) -> bool {
    (G + 13..=G + 15).contains(&y) && (s as i32) % 7 == 3
}

/// One world cell of the fort: towers, walls, buttresses, ranges, Stephen's wall.
fn fort(g: &mut Grid, x: i32, z: i32, u: f64, v: f64) {
    if towers(g, x, z, u, v) {
        return;
    }
    let (inq, dq, eq, sq) = poly(&F, u, v);
    if inq && dq <= 3.0 {
        column(g, x, z, FORT_TOP);
        if dq <= 1.0 {
            for y in G + 13..=G + 15 {
                if slit(y, sq) {
                    g.set(x, y, z, b(GLASSY));
                }
            }
            merlon(g, x, z, FORT_TOP, sq);
        }
        return;
    }
    if inq {
        // ranges: east and west two storeys under a shed roof, south one storey with a flat terrace
        let depth = dq - 3.0;
        match face(eq) {
            'E' | 'W' if depth <= 6.0 => {
                let h2 = ((9.0 - 2.0 * depth / 6.0) * 2.0).round() as i32;
                column(g, x, z, G + h2 / 2 - 1);
                if h2 % 2 == 1 {
                    g.set(x, G + h2 / 2, z, Part::Slab(CAP_SLAB, false));
                } else {
                    g.set(x, G + h2 / 2 - 1, z, b(CAP));
                }
            }
            'S' if depth <= 6.0 => {
                column(g, x, z, SOUTH_TOP);
                g.set(x, SOUTH_TOP, z, b(BAND));
            }
            _ => {}
        }
        return;
    }
    // outside the fort: buttresses on the east and west walls, then Stephen's walls
    if dq <= 1.2
        && matches!(face(eq), 'E' | 'W')
        && (sq as i32) % 6 < 2
        && sq > 4.0
        && sq < poly_len(eq) - 4.0
    {
        column(g, x, z, G + 14);
        return;
    }
    let (ino, dob, _, so) = poly(&O, u, v);
    if ino && dob <= 3.0 && v < 6.0 {
        column(g, x, z, OUTER_TOP);
        if dob <= 1.0 {
            merlon(g, x, z, OUTER_TOP, so);
        }
    }
}

fn poly_len(e: usize) -> f64 {
    let ((x1, z1), (x2, z2)) = (F[e], F[(e + 1) % F.len()]);
    f64::hypot(x2 - x1, z2 - z1)
}

/// Which way an edge of the fort faces, 'N', 'E', 'S' or 'W', from its outward normal.
fn face(e: usize) -> char {
    let ((x1, z1), (x2, z2)) = (F[e], F[(e + 1) % F.len()]);
    let (cx, cz) = (
        F.iter().map(|p| p.0).sum::<f64>() / F.len() as f64,
        F.iter().map(|p| p.1).sum::<f64>() / F.len() as f64,
    );
    let (mut nx, mut nz) = (-(z2 - z1), x2 - x1);
    if nx * ((x1 + x2) / 2.0 - cx) + nz * ((z1 + z2) / 2.0 - cz) < 0.0 {
        (nx, nz) = (-nx, -nz);
    }
    if nx.abs() > nz.abs() {
        if nx > 0.0 {
            'E'
        } else {
            'W'
        }
    } else if nz > 0.0 {
        'S'
    } else {
        'N'
    }
}

/// Centres of the bastions: three metres inside the outline's north edge at each bastion x.
fn bastion_centres() -> Vec<(f64, f64)> {
    BASTION_X
        .iter()
        .map(|&bx| {
            let mut zb = -40.0;
            while zb < 0.0 && !poly(&O, bx, zb).0 {
                zb += 0.5;
            }
            (bx, zb + 3.0)
        })
        .collect()
}

/// Round bastions on Stephen's north wall, full stone with a merlon ring.
fn bastions(g: &mut Grid, cs: &[(f64, f64)], x: i32, z: i32, u: f64, v: f64) {
    for c in cs {
        let (du, dv) = (u - c.0, v - c.1);
        let d = du.hypot(dv);
        if d <= BASTION_R && dv < 3.5 {
            column(g, x, z, G + 18);
            if d > BASTION_R - 1.4 && (dv.atan2(du).rem_euclid(TAU) / TAU * 14.0) as i32 % 2 == 0 {
                g.set(x, G + 19, z, b(WALL));
            }
        }
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    let fr = Fr::new();
    let cs = bastion_centres();
    for x in 0..=2 * ANCHOR_X as i32 {
        for z in 0..=2 * ANCHOR_Z as i32 {
            let (u, v) = fr.frame(x, z);
            if u < -40.0 || u > 42.0 || v < -44.0 || v > 50.0 {
                continue;
            }
            fort(&mut g, x, z, u, v);
            bastions(&mut g, &cs, x, z, u, v);
        }
    }
    finish(&g)
}
