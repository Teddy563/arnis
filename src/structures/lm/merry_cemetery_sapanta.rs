//! Merry Cemetery (Cimitirul Vesel), Sapanta, Maramures (Q965491) at one block per metre, x east, y up, z south.
//!
//! About 800 painted oak crosses with blue panels and verse epitaphs (en Wikipedia), begun by Stan Ioan Patras in 1935.
//! The model is the OSM cemetery polygon (way 43450039, 5346 m2): crosses in regular rows (pitch 2 m across, 3 m along,
//! each row shifted one cell) around a 3 m clearing at the church and 3.2 m clear along the footway from the east gate
//! (way 71293510); the 2.5 m cross is an oak post, a blue panel and a brown roof cap. About 700 stand, fewer than the
//! real 800, so the field reads a little thinner than the real one.
//!
//! The church (way 269632659, 41 x 15 m outline, altar east): Commons photos show a brick-brown two-storey body on
//! a white ground floor with dark timber eaves, a steep green hipped roof, and a tall central tower: square brick shaft,
//! timber belfry with a wide overhang, four small blue corner turrets and a green spire with a cross. Heights are
//! estimates from the photos (eave 9 m, ridge 15 m, tower about 50 m); no source gives them. Ticket kiosk way 269632658.
//! Sources: OSM (ODbL), en Wikipedia, Wikimedia Commons.
//!
//! Crosses and church are placed straight into the world grid, tested per cell in the real east/south frame. The model
//! is built "on terrain": crosses stand singly on the sloping ground, the church footing runs down to it.

use super::kit::*;
use std::f64::consts::TAU;

pub const LAT: f64 = 47.9713852;
pub const LON: f64 = 23.6946932;
pub const OSM_IDS: &[(&str, u64)] = &[("way", 269632659), ("way", 269632658)];
/// Model XZ of the cemetery centroid (cell corner), see `OX`/`OZ`.
pub const ANCHOR_X: f64 = (OX - 1) as f64;
pub const ANCHOR_Z: f64 = OZ as f64;
pub const GROUND_Y: i32 = GY;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
pub const SUPPRESS_HALF_X: f64 = 64.0;
pub const SUPPRESS_HALF_Z: f64 = 26.0;
pub const REACH_M: i32 = 66;
pub const HEIGHT: i32 = 49;

const OX: i32 = 64;
const OZ: i32 = 28;
/// Ground layer: three foundation layers below it carry the church and kiosk down to the terrain.
const GY: i32 = 3;
const EAVE: i32 = GY + 9;

const BRICKS: Block = BRICK;
const ROOF: Block = DARK_PRISMARINE;

const CEMETERY: &[(f64, f64)] = &[
    (60.0, -24.0),
    (-61.0, -20.0),
    (-59.0, 25.0),
    (39.0, 20.0),
    (61.0, 21.0),
    (61.0, 2.0),
];
/// Church outline, metres east/south of the cemetery anchor.
const CHURCH_C: (f64, f64) = (16.2, -12.4);
const CHURCH_REL: &[(f64, f64)] = &[
    (-19.0, 9.0),
    (16.0, 5.0),
    (18.0, 5.0),
    (20.0, 3.0),
    (21.0, 2.0),
    (21.0, 0.0),
    (22.0, -1.0),
    (21.0, -3.0),
    (21.0, -5.0),
    (19.0, -6.0),
    (17.0, -8.0),
    (14.0, -8.0),
    (-20.0, -6.0),
];
/// Tower centre, 4 m west of the church centre.
const TOWER: (f64, f64) = (12.2, -12.9);
/// Kiosk centre and size.
const KIOSK: (f64, f64, f64, f64) = (57.5, -2.3, 4.2, 3.4);

fn church() -> Vec<(f64, f64)> {
    CHURCH_REL
        .iter()
        .map(|p| (p.0 + CHURCH_C.0, p.1 + CHURCH_C.1))
        .collect()
}

fn inside(poly: &[(f64, f64)], e: f64, s: f64) -> bool {
    let mut c = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let ((xi, zi), (xj, zj)) = (poly[i], poly[j]);
        if (zi > s) != (zj > s) && e < (xj - xi) * (s - zi) / (zj - zi) + xi {
            c = !c;
        }
        j = i;
    }
    c
}

fn edge_dist(poly: &[(f64, f64)], e: f64, s: f64) -> f64 {
    let mut best = f64::MAX;
    for i in 0..poly.len() {
        let (a, b2) = (poly[i], poly[(i + 1) % poly.len()]);
        let (dx, dz) = (b2.0 - a.0, b2.1 - a.1);
        let t = (((e - a.0) * dx + (s - a.1) * dz) / (dx * dx + dz * dz)).clamp(0.0, 1.0);
        best = best.min((e - a.0 - t * dx).hypot(s - a.1 - t * dz));
    }
    best
}

/// Footway (way 71293510) z at east position x.
fn path_z(x: f64) -> f64 {
    if x <= 3.0 {
        10.0 - 5.0 * (x + 56.0) / 59.0
    } else if x <= 12.0 {
        5.0 - 3.0 * (x - 3.0) / 9.0
    } else {
        2.0
    }
}

fn es(x: i32, z: i32) -> (f64, f64) {
    (f64::from(x - OX) + 0.5, f64::from(z - OZ) + 0.5)
}

fn crosses(g: &mut Grid, ch: &[(f64, f64)]) {
    for row in -11i32..=11 {
        let z = row * 2;
        for k in -25..=25 {
            let x = k * 3 + (row.rem_euclid(3));
            let (e, s) = (f64::from(x) + 0.5, f64::from(z) + 0.5);
            if !inside(CEMETERY, e, s) || edge_dist(CEMETERY, e, s) < 2.0 {
                continue;
            }
            if inside(ch, e, s) || edge_dist(ch, e, s) < 3.5 {
                continue;
            }
            if (s - path_z(e)).abs() < 2.6
                || (e - KIOSK.0).abs() < 5.0 && (s - KIOSK.1).abs() < 4.0
                || e > 57.0
            {
                continue;
            }
            let (cx, cz) = (x + OX, z + OZ);
            g.set(cx, GY, cz, b(DARK_OAK_FENCE));
            g.set(cx, GY + 1, cz, b(LIGHT_BLUE_CONCRETE));
            g.set(cx, GY + 2, cz, Part::Slab(OAK_SLAB, false));
        }
    }
}

fn church_body(g: &mut Grid, ch: &[(f64, f64)]) {
    let (sn, cs) = (-6.5f64).to_radians().sin_cos();
    for x in 0..=2 * OX {
        for z in 0..=2 * OZ {
            let (e, s) = es(x, z);
            if !inside(ch, e, s) {
                continue;
            }
            let d = edge_dist(ch, e, s);
            let a = (e - CHURCH_C.0) * cs - (s - CHURCH_C.1) * sn;
            for y in 0..GY {
                g.set(x, y, z, b(STONE_BRICKS));
            }
            if d < 1.0 {
                g.set(x, GY + 4, z, Part::Slab(DARK_OAK_SLAB, false));
                g.set(x, EAVE, z, b(DARK_OAK_PLANKS));
                continue;
            }
            let skin = d < 2.0;
            for y in GY..=EAVE {
                let h = y - GY;
                let win = skin && (5..=7).contains(&h) && (a.floor() as i32).rem_euclid(4) == 1;
                g.set(
                    x,
                    y,
                    z,
                    b(if h < 4 {
                        WHITE_CONCRETE
                    } else if win {
                        TINTED_GLASS
                    } else {
                        BRICKS
                    }),
                );
            }
            let lift = ((d - 1.0) * 0.9).floor().clamp(0.0, 6.0) as i32;
            for y in EAVE + 1..=EAVE + 1 + lift {
                g.set(x, y, z, b(ROOF));
            }
        }
    }
}

fn disc(g: &mut Grid, c: (f64, f64), r: f64, y: i32, f: &dyn Fn(f64, f64, f64) -> Part) {
    let n = r.ceil() as i32 + 1;
    for dx in -n..=n {
        for dz in -n..=n {
            let (px, pz) = (c.0.floor() as i32 + dx, c.1.floor() as i32 + dz);
            let (ex, ez) = (f64::from(px) + 0.5 - c.0, f64::from(pz) + 0.5 - c.1);
            let d = ex.hypot(ez);
            if d <= r {
                g.set(px, y, pz, f(d, ex, ez));
            }
        }
    }
}

fn tower(g: &mut Grid) {
    let c = (
        (TOWER.0 + f64::from(OX)).floor() + 0.5,
        (TOWER.1 + f64::from(OZ)).floor() + 0.5,
    );
    let sq = |g: &mut Grid, half: i32, y: i32, p: Part| {
        for dx in -half..=half {
            for dz in -half..=half {
                g.set(c.0.floor() as i32 + dx, y, c.1.floor() as i32 + dz, p);
            }
        }
    };
    // brick shaft 7 x 7 with slit windows, from the roof up
    for y in EAVE - 2..GY + 24 {
        for dx in -3i32..=3 {
            for dz in -3i32..=3 {
                let skin = dx.abs() == 3 || dz.abs() == 3;
                let win = skin && (dx == 0 || dz == 0) && (y - GY) % 6 == 4;
                g.set(
                    c.0.floor() as i32 + dx,
                    y,
                    c.1.floor() as i32 + dz,
                    b(if win { TINTED_GLASS } else { BRICKS }),
                );
            }
        }
    }
    // dark timber belfry 5 x 5 under a wide overhang
    for y in GY + 24..GY + 29 {
        for dx in -2i32..=2 {
            for dz in -2i32..=2 {
                let open = dx.abs() == 2 && dz.abs() == 2;
                g.set(
                    c.0.floor() as i32 + dx,
                    y,
                    c.1.floor() as i32 + dz,
                    b(if open { DARK_OAK_PLANKS } else { OAK_PLANKS }),
                );
            }
        }
    }
    sq(g, 4, GY + 29, b(DARK_OAK_PLANKS));
    // four blue corner turrets and the green spire
    for (dx, dz) in [(-3, -3), (3, -3), (-3, 3), (3, 3)] {
        for y in GY + 30..GY + 33 {
            g.set(
                c.0.floor() as i32 + dx,
                y,
                c.1.floor() as i32 + dz,
                b(BLUE_CONCRETE),
            );
        }
        g.set(
            c.0.floor() as i32 + dx,
            GY + 33,
            c.1.floor() as i32 + dz,
            b(BLUE_CONCRETE),
        );
    }
    for i in 0..15 {
        let r = (2.9 * (1.0 - f64::from(i) / 15.0)).max(0.5);
        disc(g, c, r, GY + 30 + i, &|_, _, _| b(ROOF));
    }
    for i in 0..4 {
        g.set(
            c.0.floor() as i32,
            GY + 45 + i,
            c.1.floor() as i32,
            Part::Joined(IRON_BARS),
        );
    }
    for dx in [-1, 1] {
        g.set(
            c.0.floor() as i32 + dx,
            GY + 47,
            c.1.floor() as i32,
            Part::Joined(IRON_BARS),
        );
    }
    let _ = TAU;
}

fn kiosk(g: &mut Grid) {
    for x in 0..=2 * OX {
        for z in 0..=2 * OZ {
            let (e, s) = es(x, z);
            if (e - KIOSK.0).abs() > KIOSK.2 / 2.0 || (s - KIOSK.1).abs() > KIOSK.3 / 2.0 {
                continue;
            }
            g.set(x, GY - 1, z, b(STONE_BRICKS));
            for y in GY..GY + 3 {
                g.set(x, y, z, b(SMOOTH_SANDSTONE));
            }
            g.set(x, GY + 3, z, b(DARK_OAK_PLANKS));
        }
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    let ch = church();
    crosses(&mut g, &ch);
    church_body(&mut g, &ch);
    tower(&mut g);
    kiosk(&mut g);
    finish(&g)
}
