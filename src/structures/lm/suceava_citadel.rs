//! Suceava Citadel, Cetatea de Scaun a Sucevei (Q4463736), at one block per metre, x east, z south.
//!
//! Ruined princely seat of Moldavia (Petru I Musat 1375-91, Stephen the Great's outer wall and bastions
//! after 1476, north wall fallen 1684, restored 1961-70 and 2011-15). Real sizes (ro Wikipedia): Musatin
//! fort 36 x 40 m, walls 1.5-2 m thick, square towers 4 m; Stephen's wall 3.5 m thick; no roofs.
//! Heights are estimates: fort walls 10 m (east range 11 m), towers 12-13 m, outer wall 7 m, bastions 9 m.
//! The plan follows the OSM ways listed in `OSM_IDS` (fort polygon way 346471912, tower relations, guard
//! rooms, powder store, wall strips) and the castle outline way 233236934 (7723 m2), all in world axes
//! (no turn). Restored upper courses are the light andesite band, the old rubble is cobblestone and
//! mossy brick. The court, the ditch and the footway loop stay open; no ground plate.

use super::kit::*;

/// Outline centroid (OSM way 233236934).
pub const LAT: f64 = 47.6448645;
pub const LON: f64 = 26.2703363;
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 346471912),
    ("relation", 5164224),
    ("relation", 5164223),
    ("relation", 5164220),
    ("relation", 5164222),
    ("relation", 5164226),
    ("relation", 5164225),
    ("way", 346471918),
    ("relation", 5164221),
    ("way", 346471913),
    ("way", 688267832),
    ("way", 346471919),
    ("way", 346471911),
    ("way", 346471914),
    ("way", 346471915),
    ("way", 346471916),
    ("way", 346471917),
];
pub const ANCHOR_X: f64 = 72.0;
pub const ANCHOR_Z: f64 = 52.0;
/// Layers 0 and 1 are the footing in the ground; layer 2 is the first one above it.
pub const GROUND_Y: i32 = 2;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 2;
pub const SUPPRESS_HALF_X: f64 = 66.0;
pub const SUPPRESS_HALF_Z: f64 = 50.0;
pub const REACH_M: i32 = 70;
pub const HEIGHT: i32 = 14;

const G: i32 = GROUND_Y;

/// Castle outline (OSM way 233236934), metres east, south of the anchor.
const O: [(f64, f64); 43] = [
    (-32.0, -33.0),
    (-44.0, -31.0),
    (-53.0, -24.0),
    (-58.0, -10.0),
    (-63.0, -6.0),
    (-61.0, 1.0),
    (-55.0, 3.0),
    (-52.0, 15.0),
    (-45.0, 28.0),
    (-46.0, 32.0),
    (-43.0, 34.0),
    (-39.0, 35.0),
    (-31.0, 39.0),
    (-28.0, 44.0),
    (-26.0, 47.0),
    (-20.0, 46.0),
    (-18.0, 42.0),
    (4.0, 40.0),
    (13.0, 43.0),
    (20.0, 38.0),
    (39.0, 28.0),
    (47.0, 29.0),
    (50.0, 21.0),
    (50.0, 6.0),
    (57.0, 4.0),
    (60.0, -2.0),
    (57.0, -6.0),
    (51.0, -8.0),
    (51.0, -19.0),
    (53.0, -24.0),
    (55.0, -28.0),
    (54.0, -31.0),
    (51.0, -33.0),
    (48.0, -34.0),
    (44.0, -34.0),
    (46.0, -37.0),
    (46.0, -40.0),
    (43.0, -42.0),
    (26.0, -41.0),
    (22.0, -44.0),
    (16.0, -43.0),
    (10.0, -38.0),
    (-31.0, -29.0),
];
/// Musatin fort ring (OSM way 346471912), its own vertices moved by the centroid offset (-10.1, -5.7):
/// the west range, the south range and the east range round the open court; the north wall is gone.
const F: [(f64, f64); 20] = [
    (-31.1, -29.7),
    (-31.1, -26.7),
    (-30.1, -22.7),
    (-28.1, -15.7),
    (-26.1, -6.7),
    (-23.1, 8.3),
    (-22.1, 11.3),
    (-19.1, 10.3),
    (-8.1, 8.3),
    (-6.1, 8.3),
    (1.9, 7.3),
    (14.9, 4.3),
    (17.9, -0.7),
    (14.9, -13.7),
    (6.9, -12.7),
    (7.9, -3.7),
    (-14.1, -0.7),
    (-19.1, -24.7),
    (-20.1, -26.7),
    (-21.1, -31.7),
];
/// Rectangular ruined towers (OSM relations): centre, size, height in metres.
const TOWERS: [(f64, f64, f64, f64, i32); 6] = [
    (-2.2, 9.9, 7.0, 7.8, 12),    // prison tower 5164224
    (-21.7, 11.8, 8.8, 8.9, 13),  // 5164220
    (-26.5, -10.6, 9.0, 7.1, 12), // 5164222
    (-27.9, -24.5, 5.8, 8.3, 12), // 5164225
    (14.9, -13.7, 4.0, 4.0, 13),  // north-east corner tower of the fort
    (18.3, 2.9, 9.1, 8.1, 11),    // gate tower 5164223 (own function)
];
/// Low roofless ruins: guard rooms and the powder store, centre and size.
const ROOMS: [(f64, f64, f64, f64); 5] = [
    (9.8, -18.5, 11.1, 8.4),
    (19.5, -17.9, 9.1, 7.4),
    (17.1, -18.1, 7.4, 5.8),
    (33.5, -34.7, 14.4, 6.3),
    (44.5, -0.3, 12.0, 6.4),
];

const FORT_TOP: i32 = G + 10;
const EAST_TOP: i32 = G + 11;
const OUTER_TOP: i32 = G + 6;
const BASTION_TOP: i32 = G + 9;

/// Inside test, distance to the boundary, and the distance along the nearest edge.
fn poly(p: &[(f64, f64)], u: f64, v: f64) -> (bool, f64, f64) {
    let n = p.len();
    let (mut inside, mut best) = (false, (f64::MAX, 0.0));
    for i in 0..n {
        let ((x1, z1), (x2, z2)) = (p[i], p[(i + 1) % n]);
        if (z1 > v) != (z2 > v) && u < (x2 - x1) * (v - z1) / (z2 - z1) + x1 {
            inside = !inside;
        }
        let (ex, ez) = (x2 - x1, z2 - z1);
        let len2 = ex * ex + ez * ez;
        let t = (((u - x1) * ex + (v - z1) * ez) / len2).clamp(0.0, 1.0);
        let d = f64::hypot(u - (x1 + t * ex), v - (z1 + t * ez));
        if d < best.0 {
            best = (d, t * len2.sqrt());
        }
    }
    (inside, best.0, best.1)
}

fn hh(a: i32, b: i32, c: i32) -> u32 {
    let mut h = (a as u32).wrapping_mul(73_856_093)
        ^ (b as u32).wrapping_mul(19_349_663)
        ^ (c as u32).wrapping_mul(83_492_791);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^ (h >> 15)
}

/// Rubble stone: brick with large patches (6 x 3 x 6) of cobblestone, andesite and a little moss low down.
fn stone(x: i32, y: i32, z: i32) -> Block {
    if y < G {
        return COBBLESTONE;
    }
    match hh(x.div_euclid(6), y.div_euclid(3), z.div_euclid(6)) % 8 {
        0 => COBBLESTONE,
        1 => ANDESITE,
        2 if y < G + 4 => MOSSY_STONE_BRICKS,
        _ => STONE_BRICKS,
    }
}

/// A wall column up to `top`. Where the crown is whole, its last three courses are the light restored band.
fn column(g: &mut Grid, x: i32, z: i32, top: i32, whole: bool) {
    for y in 0..=top {
        let blk = if whole && y >= top - 2 && y > G + 3 {
            POLISHED_ANDESITE
        } else {
            stone(x, y, z)
        };
        g.set(x, y, z, b(blk));
    }
}

/// Broken crown: blocks of 4 x 4 cells lowered by 1 or 3, the rest whole.
fn crown(x: i32, z: i32, base: i32) -> (i32, bool) {
    match hh(x.div_euclid(4), 7, z.div_euclid(4)) % 6 {
        0 => (base - 3, false),
        1 => (base - 1, false),
        _ => (base, true),
    }
}

/// Footing under a hollow ruin so no pit is dug.
fn footing(g: &mut Grid, x: i32, z: i32) {
    for y in 0..G {
        g.set(x, y, z, b(COBBLESTONE));
    }
}

/// Rectangular roofless shell, `thick` metres thick. Returns true if the cell is inside the rectangle.
#[allow(clippy::too_many_arguments)]
fn shell(
    g: &mut Grid,
    x: i32,
    z: i32,
    u: f64,
    v: f64,
    r: (f64, f64, f64, f64),
    thick: f64,
    top: i32,
    slit: bool,
) -> bool {
    let (du, dv) = (u - r.0, v - r.1);
    let edge = (r.2 / 2.0 - du.abs()).min(r.3 / 2.0 - dv.abs());
    if edge < 0.0 {
        return false;
    }
    if edge >= thick {
        footing(g, x, z);
        if thick > 1.5 && top > G + 8 && !hh(x.div_euclid(3), 5, z.div_euclid(3)).is_multiple_of(3)
        {
            // a surviving floor ledge half way up
            g.set(x, G + 6, z, b(COBBLESTONE));
        }
        return true;
    }
    let (t, whole) = crown(x, z, top);
    let corner = (r.2 / 2.0 - du.abs()) < 1.5 && (r.3 / 2.0 - dv.abs()) < 1.5;
    for y in 0..=t {
        if slit
            && (G + 5..=G + 6).contains(&y)
            && ((du.abs() < 1.0 && r.3 / 2.0 - dv.abs() < 2.0)
                || (dv.abs() < 1.0 && r.2 / 2.0 - du.abs() < 2.0))
        {
            continue;
        }
        let light = thick > 1.5 && ((corner && y > G) || (whole && y >= t - 2 && y > G + 3));
        g.set(
            x,
            y,
            z,
            b(if light {
                POLISHED_ANDESITE
            } else {
                stone(x, y, z)
            }),
        );
    }
    true
}

/// Gate tower: solid, 3 m wide arched passage east to west.
fn gate(g: &mut Grid, x: i32, z: i32, u: f64, v: f64) -> bool {
    let (cx, cz, w, d, top) = TOWERS[5];
    let (du, dv) = (u - cx, v - cz);
    if du.abs() > w / 2.0 || dv.abs() > d / 2.0 {
        return false;
    }
    let (t, whole) = crown(x, z, G + top);
    let corner = du.abs() > w / 2.0 - 1.5 && dv.abs() > d / 2.0 - 1.5;
    for y in 0..=t {
        if y >= G && dv.abs() <= 1.5 && (y < G + 3 || (y == G + 3 && dv.abs() < 0.5)) {
            continue;
        }
        let light = (corner && y > G) || (whole && y >= t - 2);
        g.set(
            x,
            y,
            z,
            b(if light {
                POLISHED_ANDESITE
            } else {
                stone(x, y, z)
            }),
        );
    }
    true
}

/// Rounded bastion (ellipse) of Stephen's wall or the Neboisa tower: shell with a broken crown.
fn round(g: &mut Grid, x: i32, z: i32, u: f64, v: f64, c: (f64, f64, f64, f64), top: i32) -> bool {
    let (du, dv) = ((u - c.0) / (c.2 / 2.0), (v - c.1) / (c.3 / 2.0));
    let r = du.hypot(dv);
    if r > 1.0 {
        return false;
    }
    let rin = 1.0 - 2.0 / (c.2.min(c.3) / 2.0);
    if r < rin {
        footing(g, x, z);
        if !hh(x.div_euclid(3), 5, z.div_euclid(3)).is_multiple_of(3) {
            g.set(x, G + 5, z, b(COBBLESTONE));
        }
        return true;
    }
    let (t, whole) = crown(x, z, top);
    column(g, x, z, t, whole);
    true
}

fn fort(g: &mut Grid, x: i32, z: i32, u: f64, v: f64) -> bool {
    let (inside, dq, s) = poly(&F, u, v);
    if !inside {
        return false;
    }
    let east = u > 5.0 && v < 0.5;
    if dq <= 1.8 {
        let (t, whole) = crown(x, z, if east { EAST_TOP } else { FORT_TOP });
        for y in 0..=t {
            if (G + 5..=G + 6).contains(&y) && t > G + 7 && (3..=4).contains(&((s as i32) % 8)) {
                continue;
            }
            let blk = if whole && y >= t - 2 && y > G + 3 {
                POLISHED_ANDESITE
            } else {
                stone(x, y, z)
            };
            g.set(x, y, z, b(blk));
        }
        return true;
    }
    footing(g, x, z);
    if east {
        if dq <= 3.6 && !hh(x.div_euclid(3), 9, z.div_euclid(3)).is_multiple_of(5) {
            // corbel ledges of the two upper storeys of the east range
            g.set(x, G + 3, z, b(COBBLESTONE));
            g.set(x, G + 7, z, b(COBBLESTONE));
        }
    } else {
        // fallen cross walls of the west and south ranges
        let cross = if u < -17.0 {
            (v + 18.0).abs() < 0.6 || (v + 4.0).abs() < 0.6
        } else {
            (u + 5.0).abs() < 0.6 || (u - 5.0).abs() < 0.6
        };
        if cross {
            let (t, _) = crown(x, z, G + 5);
            column(g, x, z, t, false);
        }
    }
    true
}

fn outer(g: &mut Grid, x: i32, z: i32, u: f64, v: f64) {
    let (inside, d, s) = poly(&O, u, v);
    if !inside || d > 3.0 {
        return;
    }
    let top = if hh(x.div_euclid(6), 3, z.div_euclid(6)).is_multiple_of(9) {
        OUTER_TOP - 3
    } else {
        OUTER_TOP
    };
    column(g, x, z, top, false);
    if d <= 1.2 && top == OUTER_TOP && (s / 2.0).floor() as i32 % 2 == 0 {
        g.set(x, top + 1, z, b(STONE_BRICKS));
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    for x in 0..=2 * ANCHOR_X as i32 {
        for z in 0..=2 * ANCHOR_Z as i32 {
            let u = f64::from(x) + 0.5 - ANCHOR_X;
            let v = f64::from(z) + 0.5 - ANCHOR_Z;
            if !poly(&O, u, v).0 {
                continue;
            }
            if gate(&mut g, x, z, u, v) {
                continue;
            }
            if TOWERS[..5].iter().any(|&(cx, cz, w, d, h)| {
                shell(&mut g, x, z, u, v, (cx, cz, w, d), 2.0, G + h, true)
            }) {
                continue;
            }
            // bastion on the north wall (rel 5164226) and the Neboisa round tower
            if round(&mut g, x, z, u, v, (13.9, -35.3, 15.7, 9.8), BASTION_TOP)
                || round(&mut g, x, z, u, v, (-57.0, -4.0, 9.0, 9.0), BASTION_TOP)
            {
                continue;
            }
            if fort(&mut g, x, z, u, v) {
                continue;
            }
            let in_room = ROOMS.iter().any(|&(cx, cz, w, d)| {
                let (du, dv) = (u - cx, v - cz);
                // doorway in the south wall of each room
                if du.abs() < 1.0 && dv > d / 2.0 - 1.0 && dv <= d / 2.0 {
                    return false;
                }
                shell(&mut g, x, z, u, v, (cx, cz, w, d), 1.0, G + 4, false)
            });
            if !in_room {
                outer(&mut g, x, z, u, v);
            }
        }
    }
    finish(&g)
}
