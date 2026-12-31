//! Biertan fortified church (Biserica fortificata din Biertan, Romania, Q16743875), one block per metre.
//!
//! Real: late Gothic three-aisle hall church (1486-1524) with one big tiled gable roof over nave and
//! choir, a choir with a defensive storey, the clock tower, mausoleum, Catholic, town-hall and gate
//! towers, a wooden bell tower, an inner ring wall and the outer ring 3 on the south and east.
//! Sizes: OSM church 43.9 x 29.7 m incl. porches; en/ro Wikipedia church length 45 m, height 16 m.
//! Tower heights are estimates (no source). Roofs: ceramic tile read as red-brown.
//!
//! Frame: origin = church centroid, +x east along the church axis, +z south, offset (OX, OZ); built
//! square, then turned 354.8 degrees (axis 5.2 degrees north of east) about the origin.

use std::collections::HashSet;

use super::kit::*;

pub const LAT: f64 = 46.1351834;
pub const LON: f64 = 24.5213813;

pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 248435811),  // church
    ("way", 248435813),  // Turnul Primariei
    ("way", 248435800),  // Turnul Catolicilor
    ("way", 248435782),  // Turnul Orologiului
    ("way", 1178730832), // bell tower
    ("way", 248435827),  // Turnul Mausoleu
    ("way", 248435812),  // Turnul de Poarta
    ("way", 248435820),  // west tower-like building
    ("way", 248435810),  // north building
    ("way", 248435779),  // Muzeu Biertan
    ("way", 248435774),  // covered stairway
];

const OX: i32 = 70;
const OZ: i32 = 85;
pub const GROUND_Y: i32 = 3;
pub const ANCHOR_X: f64 = 59.0;
pub const ANCHOR_Z: f64 = 75.0;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 2;
pub const SUPPRESS_HALF_X: f64 = 62.0;
pub const SUPPRESS_HALF_Z: f64 = 70.0;
pub const REACH_M: i32 = 70;
pub const HEIGHT: i32 = 20;

const WALL: Block = SMOOTH_SANDSTONE;
const TRIM: Block = STONE_BRICKS;
const ROOF: Block = BRICK;
const ROOF_SLAB: Block = BRICK_SLAB;
const WOOD: Block = DARK_OAK_PLANKS;
const GLASS: Block = BLACK_STAINED_GLASS;
const ROCK: Block = STONE_BRICKS;

type Plan = HashSet<(i32, i32)>;

fn set(g: &mut Grid, x: i32, y: i32, z: i32, p: Part) {
    g.set(x + OX, y, z + OZ, p);
}

fn fill(g: &mut Grid, x: (i32, i32), y: (i32, i32), z: (i32, i32), p: Part) {
    for xx in x.0..=x.1 {
        for yy in y.0..=y.1 {
            for zz in z.0..=z.1 {
                set(g, xx, yy, zz, p);
            }
        }
    }
}

fn rect(x0: i32, x1: i32, z0: i32, z1: i32) -> Plan {
    (x0..=x1)
        .flat_map(|x| (z0..=z1).map(move |z| (x, z)))
        .collect()
}

fn dilate(p: &Plan, n: i32) -> Plan {
    let mut o = Plan::new();
    for &(x, z) in p {
        for dx in -n..=n {
            for dz in -n..=n {
                o.insert((x + dx, z + dz));
            }
        }
    }
    o
}

fn edge(p: &Plan, x: i32, z: i32) -> bool {
    [(1, 0), (-1, 0), (0, 1), (0, -1)]
        .iter()
        .any(|&(dx, dz)| !p.contains(&(x + dx, z + dz)))
}

/// Rock footing y 0..2 under the whole plan.
fn footing(g: &mut Grid, p: &Plan) {
    for &(x, z) in p {
        fill(g, (x, x), (0, GROUND_Y - 1), (z, z), b(ROCK));
    }
}

/// Hollow wall shell on the plan outline, layers y0..=y1.
fn shell(g: &mut Grid, p: &Plan, y0: i32, y1: i32, blk: Block) {
    for &(x, z) in p {
        if edge(p, x, z) {
            fill(g, (x, x), (y0, y1), (z, z), b(blk));
        }
    }
}

/// Solid roof over `p` starting at layer `ye`: top = ye + rise * d, d = steps to the plan edge
/// (Chebyshev, or only along z when `gable`). Full blocks plus a bottom slab for a half step.
/// Only cells with x >= xmin are drawn (the plan may be longer than the roof).
fn roof(g: &mut Grid, p: &Plan, ye: i32, rise: f64, gable: bool, xmin: i32) {
    let (bx0, bx1) = (
        p.iter().map(|c| c.0).min().unwrap() - 1,
        p.iter().map(|c| c.0).max().unwrap() + 1,
    );
    let (bz0, bz1) = (
        p.iter().map(|c| c.1).min().unwrap() - 1,
        p.iter().map(|c| c.1).max().unwrap() + 1,
    );
    let outside: Vec<(i32, i32)> = (bx0..=bx1)
        .flat_map(|x| (bz0..=bz1).map(move |z| (x, z)))
        .filter(|c| !p.contains(c))
        .collect();
    for &(x, z) in p {
        if x < xmin {
            continue;
        }
        let d = if gable {
            let mut n = 1;
            while p.contains(&(x, z - n)) && p.contains(&(x, z + n)) {
                n += 1;
            }
            n
        } else {
            outside
                .iter()
                .map(|&(ox, oz)| (ox - x).abs().max((oz - z).abs()))
                .min()
                .unwrap_or(1)
        };
        let top = rise * f64::from(d);
        let n = top.floor() as i32;
        if n >= 1 {
            fill(g, (x, x), (ye, ye + n - 1), (z, z), b(ROOF));
        }
        if top - f64::from(n) >= 0.5 {
            set(g, x, ye + n, z, Part::Slab(ROOF_SLAB, false));
        }
    }
}

/// Plain tower or house: footing, hollow shell to `wall_top`, slits, hip roof with overhang.
#[allow(clippy::too_many_arguments)]
fn tower(g: &mut Grid, x0: i32, x1: i32, z0: i32, z1: i32, wall_top: i32, rise: f64, mat: Block) {
    let p = rect(x0, x1, z0, z1);
    footing(g, &p);
    shell(g, &p, GROUND_Y, wall_top, mat);
    // trim course at the foot of the wall and slits on every face
    let (cx, cz) = ((x0 + x1) / 2, (z0 + z1) / 2);
    let ys = (wall_top - 4, wall_top - 2);
    for (x, z) in [(cx, z0), (cx, z1), (x0, cz), (x1, cz)] {
        fill(g, (x, x), ys, (z, z), b(GLASS));
    }
    roof(g, &dilate(&p, 1), wall_top + 1, rise, false, i32::MIN);
}

fn hall(g: &mut Grid) {
    let p = rect(-16, 12, -12, 12);
    footing(g, &p);
    shell(g, &p, GROUND_Y, 11, WALL);
    // trim band under the eaves
    for &(x, z) in &p {
        if edge(&p, x, z) {
            set(g, x, 11, z, b(TRIM));
        }
    }
    // buttresses every 5 m on the long sides, stepped top
    for bx in [-14, -9, -4, 1, 6, 11] {
        for z in [-13, 13] {
            fill(g, (bx, bx), (GROUND_Y, 9), (z, z), b(TRIM));
            set(g, bx, 10, z, Part::Slab(STONE_BRICK_SLAB, false));
        }
        // tall windows in the gap after each buttress
        if bx < 11 {
            for z in [-12, 12] {
                fill(g, (bx + 2, bx + 3), (5, 9), (z, z), b(GLASS));
            }
        }
    }
    // west gable: tall window
    fill(g, (-16, -16), (5, 10), (-1, 1), b(GLASS));
    roof(g, &rect(-16, 12, -13, 13), 12, 0.5, true, i32::MIN);
}

fn choir(g: &mut Grid) {
    let mut p = rect(13, 23, -7, 7);
    for x in 24..=28 {
        let hw = 7 - ((x - 23) * 4 + 2) / 5;
        for z in -hw..=hw {
            p.insert((x, z));
        }
    }
    footing(g, &p);
    shell(g, &p, GROUND_Y, 13, WALL);
    // trim course between church storey and defensive storey, battlement slits
    for &(x, z) in &p {
        if edge(&p, x, z) {
            set(g, x, 10, z, b(TRIM));
            if (x + z).rem_euclid(3) == 0 && !(x == 13) {
                set(g, x, 12, z, b(GLASS));
            }
        }
    }
    // tall windows on the church storey
    for x in [16, 19, 22] {
        for z in [-7, 7] {
            fill(g, (x, x + 1), (5, 8), (z, z), b(GLASS));
        }
    }
    for z in [-1, 1] {
        fill(g, (28, 28), (5, 8), (z, z), b(GLASS));
    }
    // buttresses on the apse corners
    for (ax, az) in [(23, -8), (23, 8), (28, -4), (28, 4)] {
        fill(g, (ax, ax), (GROUND_Y, 9), (az, az), b(TRIM));
    }
    // merlons on the parapet
    for &(x, z) in &p {
        if edge(&p, x, z) && (x + z).rem_euclid(2) == 0 {
            set(g, x, 14, z, b(TRIM));
        }
    }
    // roof: the plan runs 10 cells further west so only the east end is hipped
    let mut ext = dilate(&p, 1);
    for x in 3..=12 {
        for z in -8..=8 {
            ext.insert((x, z));
        }
    }
    roof(g, &ext, 14, 0.5, false, 13);
}

fn porches(g: &mut Grid) {
    for (z0, z1) in [(-15, -13), (13, 15)] {
        let p = rect(-11, -7, z0, z1);
        footing(g, &p);
        shell(g, &p, GROUND_Y, 6, WALL);
        let door = if z0 < 0 { z1 } else { z0 };
        let _ = door;
        roof(g, &dilate(&p, 1), 7, 0.67, false, i32::MIN);
    }
}

fn clock_tower(g: &mut Grid) {
    let p = rect(0, 7, -36, -29);
    footing(g, &p);
    shell(g, &p, GROUND_Y, 17, WALL);
    for y in [8, 13] {
        for &(x, z) in &p {
            if edge(&p, x, z) {
                set(g, x, y, z, b(TRIM));
            }
        }
    }
    for (x, z) in [(3, -36), (4, -29), (0, -33), (7, -32)] {
        fill(g, (x, x), (10, 12), (z, z), b(GLASS));
    }
    // wooden gallery, overhanging one cell, with a plank parapet
    let gp = dilate(&p, 1);
    for &(x, z) in &gp {
        set(g, x, 17, z, b(WOOD));
        if edge(&gp, x, z) {
            set(g, x, 18, z, b(WOOD));
        }
    }
    roof(g, &p, 18, 1.2, false, i32::MIN);
}

fn poarta(g: &mut Grid) {
    let (x0, x1, z0, z1) = (-40, -34, 28, 34);
    tower(g, x0, x1, z0, z1, 13, 1.0, WALL);
    // arched gate passage west-east, 3 wide
    for x in x0..=x1 {
        for z in 30..=32 {
            for y in GROUND_Y..=(GROUND_Y + 3) {
                g.cells.remove(&(x + OX, y, z + OZ));
            }
        }
        g.cells.remove(&(x + OX, GROUND_Y + 4, 31 + OZ));
    }
}

fn bell_tower(g: &mut Grid) {
    let p = rect(19, 22, -33, -29);
    footing(g, &p);
    for &(x, z) in &p {
        if edge(&p, x, z) {
            let post = (x == 19 || x == 22) && (z == -33 || z == -29);
            fill(
                g,
                (x, x),
                (GROUND_Y, 9),
                (z, z),
                b(if post { WOOD } else { SPRUCE_PLANKS }),
            );
        }
    }
    roof(g, &dilate(&p, 1), 10, 1.0, false, i32::MIN);
}

fn wall_line(g: &mut Grid, pts: &[(i32, i32)], top: i32, merlons: bool) {
    for w in pts.windows(2) {
        let ((x0, z0), (x1, z1)) = (w[0], w[1]);
        let (dx, dz) = (x1 - x0, z1 - z0);
        let steps = f64::from(dx * dx + dz * dz).sqrt().ceil() as i32;
        for i in 0..=steps {
            let t = f64::from(i) / f64::from(steps);
            let x = x0 + (f64::from(dx) * t).round() as i32;
            let z = z0 + (f64::from(dz) * t).round() as i32;
            for (ox, oz) in [(0, 0), (1, 0), (0, 1)] {
                fill(
                    g,
                    (x + ox, x + ox),
                    (0, GROUND_Y - 1),
                    (z + oz, z + oz),
                    b(ROCK),
                );
                fill(
                    g,
                    (x + ox, x + ox),
                    (GROUND_Y, top - 1),
                    (z + oz, z + oz),
                    b(WALL),
                );
                if !merlons || i % 2 == 0 {
                    set(g, x + ox, top, z + oz, b(TRIM));
                }
            }
        }
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    hall(&mut g);
    choir(&mut g);
    porches(&mut g);
    clock_tower(&mut g);
    tower(&mut g, 26, 33, -26, -19, 13, 0.9, WALL); // Turnul Mausoleu
    tower(&mut g, -4, 3, 23, 30, 12, 0.9, WALL); // Turnul Catolicilor
    tower(&mut g, -30, -21, -14, -5, 14, 1.0, WALL); // Turnul Primariei
    poarta(&mut g);
    bell_tower(&mut g);
    tower(&mut g, 12, 27, -45, -35, 7, 0.6, WALL); // north building
    tower(&mut g, 18, 29, 12, 16, 6, 0.6, WALL); // museum
    tower(&mut g, -57, -48, 5, 13, 7, 0.7, WALL); // west building
    tower(&mut g, -17, -5, -73, -62, 5, 0.6, WALL); // covered stairway
                                                    // inner ring (ring 1)
    wall_line(
        &mut g,
        &[
            (-21, -5),
            (-20, 10),
            (-14, 24),
            (-4, 30),
            (6, 27),
            (27, 10),
            (31, -19),
            (26, -25),
        ],
        10,
        true,
    );
    wall_line(&mut g, &[(-21, -14), (-14, -20), (0, -30)], 10, true);
    // outer ring (ring 3), east and south
    wall_line(
        &mut g,
        &[
            (-35, 35),
            (-28, 46),
            (-16, 52),
            (-2, 52),
            (15, 48),
            (52, -1),
            (51, -17),
            (40, -42),
            (30, -54),
            (14, -62),
            (-5, -67),
        ],
        6,
        true,
    );
    let (t, (ax, az)) = turn(&g, 354.8, (f64::from(OX), f64::from(OZ)));
    debug_assert_eq!(
        (ax.round() as i32, az.round() as i32),
        (59, 75),
        "pivot moved: update ANCHOR_X/Z"
    );
    finish(&t)
}
