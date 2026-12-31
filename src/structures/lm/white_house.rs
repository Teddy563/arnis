//! White House (Washington, D.C., Q35525) at one block per metre, x east, y up, z south. The north
//! front (North Portico, Pennsylvania Avenue) is at -z; the OSM outline is axis-aligned (0.1 deg).
//!
//! Real figures: Aquia Creek sandstone painted white; Executive Residence 168 x 85 ft (about 51 x 26 m;
//! OSM outline 52 x 27 m), south front of three levels (rusticated ground floor, State Floor, Second
//! Floor) behind a balustraded parapet, hip roof with eight chimneys (OSM parts: 18 m parapet, 21 m
//! roof, 23 m chimneys), the semicircular South Portico (bow) with Ionic columns and the Truman
//! Balcony, the North Portico (1829-30) with Ionic columns and a pediment, Jefferson's low colonnade to
//! the West Wing (Wikipedia "White House", whitehouse.gov, OSM building:parts). West Wing, colonnade
//! and Oval Office heights follow the OSM tags (7 m, mansard 10 m; est.). North portico: four columns
//! across the front and two more on each side as mapped in OSM (est.). The East Wing was demolished in
//! 2025 and OSM maps a construction site there, so it is left out. Lawns, fences and trees belong to
//! the generator.
//!
//! Frame: model x = site east + 115, model z = site south + 26 (site point = LAT/LON), layer = metre
//! above the ground + 2. All site coordinates below are metres east / south of LAT/LON.

use super::kit::*;

pub const LAT: f64 = 38.8977;
pub const LON: f64 = -77.0365;
/// The West Colonnade, the West Wing relation and its parts, and the main house's big parts (portico,
/// bow, roofs; the small chimney and column parts fall inside the suppression box).
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 238241017),
    ("relation", 19761232),
    ("way", 257920197),
    ("way", 257920184),
    ("way", 257920201),
    ("way", 257920192),
    ("way", 257920193),
    ("way", 1445440857),
    ("way", 257920178),
    ("way", 257920179),
    ("way", 257920180),
    ("way", 257920181),
    ("way", 238241023),
    ("way", 257920156),
    ("way", 257920203),
    ("way", 257920173),
    ("way", 257920202),
    ("way", 257920185),
    ("way", 257920182),
    ("way", 257920157),
];
pub const ANCHOR_X: f64 = 115.0;
pub const ANCHOR_Z: f64 = 26.0;
pub const GROUND_Y: i32 = 2;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
pub const SUPPRESS_HALF_X: f64 = 30.0;
pub const SUPPRESS_HALF_Z: f64 = 30.0;
pub const REACH_M: i32 = 120;
pub const HEIGHT: i32 = TOP + 1;

const OX: i32 = 115;
const OZ: i32 = 26;
/// Top layer above the ground: chimney caps.
const TOP: i32 = 23;

// Layers (metres above ground): ground floor 0-3 (floor surface at 4), State Floor 4-9, Second
// Floor 10-14, cornice 15, balustrade 16-18.
const FLOOR1: i32 = 4;
const CORNICE: i32 = 15;
const PARAPET: i32 = 16;

// Main block cells (site coordinates, inclusive).
const MX0: i32 = -30;
const MX1: i32 = 21;
const MZ0: i32 = -11;
const MZ1: i32 = 15;

const WALL: Block = SMOOTH_QUARTZ;
const TRIM: Block = QUARTZ_BLOCK;
const RUST: Block = QUARTZ_BRICKS;
const GLAZING: Block = GRAY_STAINED_GLASS;

fn y(v: i32) -> i32 {
    v + GROUND_Y
}

/// Fill a box in site coordinates and metres above ground.
fn f(g: &mut Grid, x: (i32, i32), h: (i32, i32), z: (i32, i32), p: Part) {
    g.fill(
        (x.0 + OX, x.1 + OX),
        (y(h.0), y(h.1)),
        (z.0 + OZ, z.1 + OZ),
        p,
    );
}

fn s(g: &mut Grid, x: i32, h: i32, z: i32, p: Part) {
    g.set(x + OX, y(h), z + OZ, p);
}

fn clr(g: &mut Grid, x: i32, h: i32, z: i32) {
    g.clear(x + OX, y(h), z + OZ);
}

/// Wall material by layer: rusticated ground floor, then smooth ashlar with string courses.
fn wall_at(h: i32) -> Block {
    match h {
        i32::MIN..=-1 => SMOOTH_STONE,
        0..=2 => {
            if h % 2 == 0 {
                RUST
            } else {
                WALL
            }
        }
        3 | 10 | 15 => TRIM,
        _ => WALL,
    }
}

/// Wall courses for the box, from the foundation up to `top`.
fn walls(g: &mut Grid, x: (i32, i32), z: (i32, i32), top: i32) {
    for h in -2..=top {
        f(g, x, (h, h), z, b(wall_at(h)));
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Face {
    N,
    S,
    W,
    E,
}

/// A recessed window in the main block: the outer wall cell is removed, glass sits one cell in.
/// `a` is the lower of the `w` cells along the face.
fn window(g: &mut Grid, face: Face, a: i32, w: i32, h0: i32, h1: i32) {
    for k in 0..w {
        for h in h0..=h1 {
            let (ox, oz, gx, gz) = match face {
                Face::N => (a + k, MZ0, a + k, MZ0 + 1),
                Face::S => (a + k, MZ1, a + k, MZ1 - 1),
                Face::W => (MX0, a + k, MX0 + 1, a + k),
                Face::E => (MX1, a + k, MX1 - 1, a + k),
            };
            clr(g, ox, h, oz);
            s(g, gx, h, gz, b(GLAZING));
        }
    }
}

/// Hood over a two-cell window: a tent on some, a slab on the others.
fn hood(g: &mut Grid, face: Face, a: i32, h: i32, tent: bool) {
    for k in 0..2 {
        let (x, z) = if face == Face::N {
            (a + k, MZ0)
        } else {
            (a + k, MZ1)
        };
        let part = if tent {
            stair(QUARTZ_STAIRS, if k == 0 { Dir::E } else { Dir::W })
        } else {
            Part::Slab(SMOOTH_QUARTZ_SLAB, false)
        };
        s(g, x, h, z, part);
    }
}

/// Lower cells of `n` two-cell windows spread evenly over the cells x0..=x1.
fn bays(x0: i32, x1: i32, n: i32) -> Vec<i32> {
    let pitch = f64::from(x1 - x0 + 1) / f64::from(n);
    (0..n)
        .map(|k| (f64::from(x0) + pitch * (f64::from(k) + 0.5) - 1.0).round() as i32)
        .collect()
}

fn in_ellipse(x: i32, z: i32, cx: f64, cz: f64, rx: f64, rz: f64) -> bool {
    let dx = (f64::from(x) + 0.5 - cx) / rx;
    let dz = (f64::from(z) + 0.5 - cz) / rz;
    dx * dx + dz * dz <= 1.0
}

/// Direction of the uphill side (tall back) from the nearest edge.
fn uphill(dw: i32, de: i32, dn: i32, ds: i32) -> Dir {
    let m = dw.min(de).min(dn).min(ds);
    if dn == m {
        Dir::S
    } else if ds == m {
        Dir::N
    } else if dw == m {
        Dir::E
    } else {
        Dir::W
    }
}

/// Hip roof: every `per` cells inward the surface rises one layer (stair on the first cell of a step,
/// blocks behind it), `levels` steps, then a flat top.
#[allow(clippy::too_many_arguments)]
fn hip_roof(
    g: &mut Grid,
    x: (i32, i32),
    z: (i32, i32),
    base: i32,
    per: i32,
    levels: i32,
    full: Block,
    st: Block,
) {
    for xx in x.0..=x.1 {
        for zz in z.0..=z.1 {
            let (dw, de, dn, ds) = (xx - x.0, x.1 - xx, zz - z.0, z.1 - zz);
            let d = dw.min(de).min(dn).min(ds);
            let lvl = (d / per).min(levels);
            if lvl > 0 {
                f(g, (xx, xx), (base, base + lvl - 1), (zz, zz), b(full));
            }
            let top = if lvl == levels || d % per != 0 {
                b(full)
            } else {
                stair(st, uphill(dw, de, dn, ds))
            };
            s(g, xx, base + lvl, zz, top);
        }
    }
}

/// An Ionic column: plinth, pillar shaft and a capital of hung-stair volutes at layer `top`.
fn ionic(g: &mut Grid, x: i32, z: i32, base: i32, top: i32) {
    f(
        g,
        (x - 1, x + 1),
        (base, base),
        (z - 1, z + 1),
        Part::Slab(SMOOTH_QUARTZ_SLAB, false),
    );
    f(g, (x, x), (base, base), (z, z), b(TRIM));
    f(g, (x, x), (base + 1, top - 1), (z, z), b(QUARTZ_PILLAR));
    f(g, (x, x), (top, top), (z, z), b(TRIM));
    for (dx, dz, dir) in [
        (1, 0, Dir::W),
        (-1, 0, Dir::E),
        (0, 1, Dir::N),
        (0, -1, Dir::S),
    ] {
        s(g, x + dx, top, z + dz, hung(QUARTZ_STAIRS, dir));
    }
}

/// The main block: walls, windows, cornice, balustrade, hip roof and chimneys.
fn main_house(g: &mut Grid) {
    walls(g, (MX0, MX1), (MZ0, MZ1), CORNICE);
    // Cornice: hung stairs one cell proud of every wall.
    for x in MX0 - 1..=MX1 + 1 {
        s(g, x, CORNICE, MZ0 - 1, hung(QUARTZ_STAIRS, Dir::S));
        s(g, x, CORNICE, MZ1 + 1, hung(QUARTZ_STAIRS, Dir::N));
    }
    for z in MZ0..=MZ1 {
        s(g, MX0 - 1, CORNICE, z, hung(QUARTZ_STAIRS, Dir::E));
        s(g, MX1 + 1, CORNICE, z, hung(QUARTZ_STAIRS, Dir::W));
    }
    // Balustrade on the outer ring: two wall courses and a coping slab.
    for x in MX0..=MX1 {
        for z in MZ0..=MZ1 {
            if x == MX0 || x == MX1 || z == MZ0 || z == MZ1 {
                f(
                    g,
                    (x, x),
                    (PARAPET, PARAPET + 1),
                    (z, z),
                    Part::Joined(DIORITE_WALL),
                );
                s(g, x, PARAPET + 2, z, Part::Slab(SMOOTH_QUARTZ_SLAB, false));
            } else {
                s(g, x, PARAPET, z, b(TRIM));
            }
        }
    }
    // Low hip roof behind the balustrade (OSM part: 18 to 21 m).
    hip_roof(
        g,
        (-27, 18),
        (-7, 12),
        PARAPET + 1,
        3,
        3,
        DEEPSLATE_TILES,
        DEEPSLATE_TILE_STAIRS,
    );
    // Chimneys (OSM parts, 23 m).
    for (cx, cz) in [
        (-17.5_f64, -5.8_f64),
        (-11.4, -5.8),
        (2.1, -5.7),
        (7.7, -5.8),
        (-17.5, 9.0),
        (-9.5, 9.0),
        (-0.3, 9.1),
        (7.5, 9.1),
    ] {
        let (x, z) = (cx.round() as i32, cz.round() as i32);
        f(
            g,
            (x - 1, x),
            (PARAPET + 1, TOP - 1),
            (z - 1, z),
            b(QUARTZ_BRICKS),
        );
        f(
            g,
            (x - 1, x),
            (TOP, TOP),
            (z - 1, z),
            Part::Slab(SMOOTH_QUARTZ_SLAB, false),
        );
    }

    // North flanks (5 bays each); the portico bays are cut in `north_portico`.
    for (x0, x1) in [(MX0, -13), (4, MX1)] {
        for (i, a) in bays(x0, x1, 5).into_iter().enumerate() {
            window(g, Face::N, a, 2, 1, 2);
            window(g, Face::N, a, 2, FLOOR1 + 1, FLOOR1 + 4);
            window(g, Face::N, a, 2, 11, 13);
            hood(g, Face::N, a, FLOOR1 + 5, i % 2 == 0);
        }
    }
    // South flanks (4 bays each) beside the bow.
    for (x0, x1) in [(MX0, -15), (6, MX1)] {
        for (i, a) in bays(x0, x1, 4).into_iter().enumerate() {
            window(g, Face::S, a, 2, 1, 2);
            window(g, Face::S, a, 2, FLOOR1 + 1, FLOOR1 + 4);
            window(g, Face::S, a, 2, 11, 13);
            hood(g, Face::S, a, FLOOR1 + 5, i % 2 == 1);
        }
    }
    // End walls; the west one meets the colonnade at z 0..6.
    for a in [-9, -4, 8, 12] {
        for face in [Face::W, Face::E] {
            window(g, face, a, 2, 1, 2);
            window(g, face, a, 2, FLOOR1 + 1, FLOOR1 + 4);
            window(g, face, a, 2, 11, 13);
        }
    }
}

/// North Portico: raised porch, four Ionic columns in front and two on each side, entablature and
/// pediment, entrance door and flanking windows in the wall behind.
fn north_portico(g: &mut Grid) {
    let (px0, px1, pz0) = (-12, 3, -24);
    for h in -2..FLOOR1 {
        f(
            g,
            (px0, px1),
            (h, h),
            (pz0, MZ0 - 1),
            b(if h == FLOOR1 - 1 { TRIM } else { wall_at(h) }),
        );
    }
    // Entablature (frieze + cornice).
    f(g, (px0, px1), (14, 14), (pz0, MZ0 - 1), b(WALL));
    f(g, (px0, px1), (15, 15), (pz0, MZ0 - 1), b(TRIM));
    // Gable: a stair step every second cell, rising to the ridge; the front row is the raking cornice
    // and the tympanum sits one cell back.
    for i in 0..8 {
        let lvl = i / 2;
        for (x, d_in) in [(px0 + i, Dir::E), (px1 - i, Dir::W)] {
            for z in pz0..=MZ0 - 1 {
                let top: Part = if i % 2 == 0 {
                    stair(QUARTZ_STAIRS, d_in)
                } else {
                    b(TRIM)
                };
                if z == pz0 {
                    s(g, x, PARAPET + lvl, z, top);
                    s(g, x, PARAPET, z, b(TRIM));
                } else {
                    f(g, (x, x), (PARAPET, PARAPET + lvl - 1), (z, z), b(WALL));
                    s(g, x, PARAPET + lvl, z, top);
                }
            }
        }
    }
    // Front steps up to the porch (three treads, stairs rising to the south).
    for x in -9..=0 {
        clr(g, x, 3, pz0);
        clr(g, x, 2, pz0);
        clr(g, x, 3, pz0 + 1);
        s(g, x, 1, pz0, stair(QUARTZ_STAIRS, Dir::S));
        s(g, x, 2, pz0 + 1, stair(QUARTZ_STAIRS, Dir::S));
    }
    // Round window in the tympanum.
    for (x, h) in [(-5, 17), (-4, 17), (-5, 18), (-4, 18)] {
        s(g, x, h, pz0 + 1, b(GLAZING));
    }
    for (x, z) in [
        (-11, -22),
        (-7, -22),
        (-2, -22),
        (2, -22),
        (-11, -19),
        (2, -19),
        (-11, -16),
        (2, -16),
    ] {
        ionic(g, x, z, FLOOR1, 13);
    }
    // Wall behind: central door and two windows per floor.
    for (a, h0) in [(-9, FLOOR1 + 1), (-5, FLOOR1), (-1, FLOOR1 + 1)] {
        window(g, Face::N, a, 2, h0, FLOOR1 + 4);
        window(g, Face::N, a, 2, 11, 13);
    }
}

/// South Portico: bow wall, loggia with six Ionic columns, Truman Balcony and the bow's roof cap.
fn south_portico(g: &mut Grid) {
    let (cx, cz) = (-4.5, 16.0);
    let rim = |x: i32, z: i32| in_ellipse(x, z, cx, cz, 10.0, 7.0);
    let wall = |x: i32, z: i32| in_ellipse(x, z, cx, cz, 6.4, 4.4);
    let bal = |x: i32, z: i32| in_ellipse(x, z, cx, cz, 8.4, 5.8);
    for x in -16..=8 {
        for z in MZ1 + 1..=24 {
            if rim(x, z) {
                // Rusticated ground-floor base and loggia floor.
                for h in -2..FLOOR1 {
                    s(
                        g,
                        x,
                        h,
                        z,
                        b(if h == FLOOR1 - 1 { TRIM } else { wall_at(h) }),
                    );
                }
                // Ceiling band and cornice course.
                s(g, x, 14, z, b(WALL));
                s(g, x, CORNICE, z, b(TRIM));
                let edge = !rim(x - 1, z) || !rim(x + 1, z) || !rim(x, z + 1);
                if edge {
                    s(g, x, PARAPET, z, Part::Joined(DIORITE_WALL));
                    s(g, x, PARAPET + 1, z, Part::Joined(DIORITE_WALL));
                    s(g, x, PARAPET + 2, z, Part::Slab(SMOOTH_QUARTZ_SLAB, false));
                } else {
                    s(g, x, PARAPET, z, b(TRIM));
                }
            }
            if wall(x, z) {
                for h in FLOOR1..=13 {
                    s(g, x, h, z, b(if h == 10 { TRIM } else { WALL }));
                }
            }
            // Truman Balcony: floor and rail between the bow wall and the columns.
            if bal(x, z) && !wall(x, z) {
                s(g, x, 10, z, b(TRIM));
                if !bal(x, z + 1) || !bal(x - 1, z) || !bal(x + 1, z) {
                    s(g, x, 11, z, Part::Joined(DIORITE_WALL));
                }
            }
        }
    }
    // Bow windows (flush glass): State Floor and Second Floor.
    for deg in [30.0_f64, 60.0, 90.0, 120.0, 150.0] {
        let t = deg.to_radians();
        let x = (cx + 6.4 * t.cos() * 0.97).floor() as i32;
        let z = (cz + 4.4 * t.sin() * 0.97).floor() as i32;
        for h in FLOOR1 + 1..=FLOOR1 + 4 {
            s(g, x, h, z, b(GLAZING));
        }
        for h in 11..=13 {
            s(g, x, h, z, b(GLAZING));
        }
    }
    // Six Ionic columns on the arc.
    for k in 0..6 {
        let t = (15.0 + 30.0 * f64::from(k)).to_radians();
        let x = (cx + 9.0 * t.cos()).floor() as i32;
        let z = (cz + 6.0 * t.sin()).floor() as i32;
        ionic(g, x, z, FLOOR1, 13);
    }
    // Roof cap over the bow: shrinking ellipses (OSM pyramid part, 21 m).
    for (h, rx, rz) in [
        (PARAPET + 1, 5.6, 3.6),
        (PARAPET + 2, 4.8, 3.0),
        (PARAPET + 3, 3.8, 2.3),
        (PARAPET + 4, 2.6, 1.5),
    ] {
        for x in -16..=8 {
            for z in MZ1 + 1..=24 {
                if in_ellipse(x, z, cx, cz, rx, rz) {
                    s(g, x, h, z, b(DEEPSLATE_TILES));
                }
            }
        }
    }
}

/// West Colonnade: 7 m deep, open columns on the north side (Rose Garden), glazed back wall to the south.
fn west_colonnade(g: &mut Grid) {
    let (x0, x1) = (-69, MX0 - 1);
    for z in 0..=6 {
        f(g, (x0, x1), (-2, -1), (z, z), b(SMOOTH_STONE));
        f(g, (x0, x1), (0, 0), (z, z), b(TRIM));
    }
    f(g, (x0, x1), (1, 4), (6, 6), b(WALL));
    let mut x = x0 + 2;
    while x < x1 - 1 {
        f(g, (x, x + 1), (1, 3), (6, 6), b(GLAZING));
        x += 5;
    }
    f(g, (x0, x1), (5, 5), (0, 6), b(TRIM));
    f(
        g,
        (x0, x1),
        (6, 6),
        (0, 0),
        Part::Slab(SMOOTH_QUARTZ_SLAB, false),
    );
    f(
        g,
        (x0, x1),
        (6, 6),
        (6, 6),
        Part::Slab(SMOOTH_QUARTZ_SLAB, false),
    );
    let mut x = x0 + 1;
    while x <= x1 {
        f(g, (x, x), (1, 4), (0, 0), b(QUARTZ_PILLAR));
        x += 3;
    }
    for x in x0..=x1 {
        s(g, x, 5, -1, hung(QUARTZ_STAIRS, Dir::S));
    }
    f(g, (x0, x0), (1, 4), (0, 0), b(TRIM));
    f(g, (x1, x1), (1, 4), (0, 0), b(TRIM));
}

/// A window cell column in a plain wall: outer cell cleared, glass one cell in.
fn pane(g: &mut Grid, x: i32, z: i32, gx: i32, gz: i32, h0: i32, h1: i32) {
    for h in h0..=h1 {
        clr(g, x, h, z);
        s(g, gx, h, gz, b(GLAZING));
    }
}

/// The Oval Office block (hall and curved bay) between the colonnade and the West Wing.
fn oval_block(g: &mut Grid) {
    let (x0, x1, z0, z1) = (-81, -70, 0, 36);
    let (cx, cz) = (-75.5, 36.0);
    let bay = |x: i32, z: i32| z > z1 && in_ellipse(x, z, cx, cz, 5.8, 5.2);
    walls(g, (x0, x1), (z0, z1), 6);
    f(g, (x0, x1), (7, 7), (z0, z1), b(TRIM));
    for x in x0..=x1 {
        for z in z1 + 1..=41 {
            if bay(x, z) {
                walls(g, (x, x), (z, z), 6);
                s(g, x, 7, z, b(TRIM));
                if !bay(x, z + 1) || !bay(x - 1, z) || !bay(x + 1, z) {
                    s(g, x, 8, z, Part::Joined(DIORITE_WALL));
                }
            }
        }
    }
    // Parapet on the block.
    for x in x0..=x1 {
        for z in z0..=z1 {
            if x == x0 || x == x1 || z == z0 {
                s(g, x, 8, z, Part::Joined(DIORITE_WALL));
            }
        }
    }
    for x in x0..=x1 {
        if bay(x, z1 + 1) || x == x0 || x == x1 {
            continue;
        }
        s(g, x, 8, z1, Part::Joined(DIORITE_WALL));
    }
    // Windows along both long faces.
    for z in [4, 9, 14, 19, 24, 29] {
        for k in 0..2 {
            pane(g, x0, z + k, x0 + 1, z + k, 2, 4);
            pane(g, x1, z + k, x1 - 1, z + k, 2, 4);
        }
    }
    // Bay windows (flush glass).
    for deg in [20.0_f64, 55.0, 90.0, 125.0, 160.0] {
        let t = deg.to_radians();
        let x = (cx + 5.8 * 0.97 * t.cos()).floor() as i32;
        let z = (cz + 5.2 * 0.97 * t.sin()).floor() as i32;
        for h in 2..=4 {
            s(g, x, h, z, b(GLAZING));
        }
    }
}

/// West Wing proper: two floors under a mansard roof, entrance porch on the Rose Garden side.
fn west_wing(g: &mut Grid) {
    let (x0, x1, z0, z1) = (-113, -84, 10, 39);
    walls(g, (x0, x1), (z0, z1), 6);
    hip_roof(
        g,
        (x0, x1),
        (z0, z1),
        7,
        1,
        2,
        DEEPSLATE_TILES,
        DEEPSLATE_TILE_STAIRS,
    );
    let mut x = x0 + 2;
    while x < x1 - 1 {
        for k in 0..2 {
            for (h0, h1) in [(1, 2), (4, 5)] {
                pane(g, x + k, z0, x + k, z0 + 1, h0, h1);
                pane(g, x + k, z1, x + k, z1 - 1, h0, h1);
            }
        }
        x += 4;
    }
    for z in [14, 19, 24, 29, 34] {
        for (h0, h1) in [(1, 2), (4, 5)] {
            pane(g, x0, z, x0 + 1, z, h0, h1);
        }
    }
    // Entrance porch: slab roof on four columns (OSM part, 4-6 m).
    f(g, (-103, -94), (-2, -1), (4, 9), b(SMOOTH_STONE));
    f(g, (-103, -94), (0, 0), (4, 9), b(TRIM));
    f(g, (-103, -94), (4, 4), (4, 9), b(TRIM));
    f(
        g,
        (-103, -94),
        (5, 5),
        (4, 9),
        Part::Slab(SMOOTH_QUARTZ_SLAB, false),
    );
    for x in [-103, -100, -98, -95] {
        f(g, (x, x), (1, 3), (4, 4), b(QUARTZ_PILLAR));
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    main_house(&mut g);
    north_portico(&mut g);
    south_portico(&mut g);
    west_colonnade(&mut g);
    oval_block(&mut g);
    west_wing(&mut g);
    finish(&g)
}
