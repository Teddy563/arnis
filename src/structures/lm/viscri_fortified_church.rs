//! Viscri fortified church (Biserica fortificata din Viscri, Romania, Q16749640), one block per metre.
//!
//! Real: Saxon hall church, whitewashed, one long tiled gable roof, 13th century basalt donjon
//! as the west tower (four-pitch roof, small timber gallery), polygonal apse with buttresses, inside
//! an oval ring wall: 5.5-7 m high in the south, east and north-east with a lean-to tile roof over the
//! inner storage corridor, lower 18th century wall elsewhere, gate tower and bastions in the south-east.
//! Sizes: OSM church x -14..+16 m (30 m) by 7 m (10 m with buttresses); ring wall OSM band 51 x 52 m.
//! Tower heights are estimates (no source). Roofs: clay tile read as red-brown (BRICK).
//!
//! Frame: world axes, +x east, +z south, origin cell (OX, OZ) = the anchor. No turn: the plan is an
//! irregular oval.

use std::collections::HashSet;

use super::kit::*;

pub const LAT: f64 = 46.0548767;
pub const LON: f64 = 25.0885425;
pub const OSM_IDS: &[(&str, u64)] = &[("way", 342740064), ("way", 342740069)];

const OX: i32 = 34;
const OZ: i32 = 30;
pub const ANCHOR_X: f64 = 34.5;
pub const ANCHOR_Z: f64 = 30.5;
pub const GROUND_Y: i32 = 3;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 2;
pub const SUPPRESS_HALF_X: f64 = 32.0;
pub const SUPPRESS_HALF_Z: f64 = 30.0;
pub const REACH_M: i32 = 41;
pub const HEIGHT: i32 = 20;

const WALL: Block = SMOOTH_SANDSTONE;
const STONE: Block = STONE_BRICKS;
const ROCK: Block = ANDESITE;
const ROOF: Block = BRICK;
const ROOF_ST: Block = BRICK_STAIRS;
const ROOF_SL: Block = BRICK_SLAB;
const WOOD: Block = DARK_OAK_PLANKS;
const GLASS: Block = BLACK_STAINED_GLASS;

/// OSM ring wall way 342740062 (the whole band, 42 vertices), metres (east, south) from the anchor.
/// Vertices 0..=26 are the outer boundary, 27..=40 the inner one (the last vertex closes onto 0).
const WALL_POINTS: [(f64, f64); 41] = [
    (16.0, 18.0),
    (23.0, 10.0),
    (29.0, 10.0),
    (29.0, -7.0),
    (23.0, -7.0),
    (18.0, -13.0),
    (13.0, -18.0),
    (3.0, -21.0),
    (3.0, -26.0),
    (-7.0, -26.0),
    (-6.0, -20.0),
    (-11.0, -19.0),
    (-20.0, -12.0),
    (-25.0, -6.0),
    (-31.0, -6.0),
    (-31.0, 4.0),
    (-25.0, 4.0),
    (-22.0, 8.0),
    (-14.0, 14.0),
    (-10.0, 15.0),
    (-12.0, 22.0),
    (3.0, 26.0),
    (3.0, 24.0),
    (5.0, 24.0),
    (5.0, 21.0),
    (6.0, 22.0),
    (7.0, 22.0),
    (6.0, 16.0),
    (5.0, 16.0),
    (-6.0, 13.0),
    (-18.0, 6.0),
    (-22.0, -1.0),
    (-22.0, -4.0),
    (-16.0, -10.0),
    (-6.0, -16.0),
    (3.0, -17.0),
    (11.0, -14.0),
    (16.0, -10.0),
    (20.0, -5.0),
    (21.0, 9.0),
    (15.0, 15.0),
];

/// Bastions and the gate tower built as boxes (x0, x1, z0, z1): the ring leaves them out.
const BOXES: [(i32, i32, i32, i32); 4] = [
    (23, 29, -7, 10),
    (-6, 3, -26, -21),
    (-31, -25, -6, 4),
    (6, 15, 14, 22),
];

type Plan = HashSet<(i32, i32)>;

fn set(g: &mut Grid, x: i32, y: i32, z: i32, p: Part) {
    g.set(x + OX, y + GROUND_Y, z + OZ, p);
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

/// Footing under the whole plan (the generator digs out every covered column).
fn footing(g: &mut Grid, p: &Plan, blk: Block) {
    for &(x, z) in p {
        fill(g, (x, x), (-GROUND_Y, -1), (z, z), b(blk));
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

/// Solid tile roof over `p` from layer `ye`. Every cell finds its nearest plan edge (only along z for
/// a gable), leans its stair away from it, and the middle row (equal distance both ways) is a slab:
/// a 1:1 pitch. Gable ends are filled with wall. Only cells with x >= xmin are drawn.
fn roof(g: &mut Grid, p: &Plan, ye: i32, gable: bool, xmin: i32) {
    let run = |x: i32, z: i32, dx: i32, dz: i32| -> i32 {
        let mut n = 1;
        while p.contains(&(x + dx * n, z + dz * n)) {
            n += 1;
        }
        n
    };
    let pminx = p
        .iter()
        .map(|c| c.0)
        .filter(|&x| x >= xmin)
        .min()
        .unwrap_or(0);
    let pmaxx = p.iter().map(|c| c.0).max().unwrap_or(0);
    for &(x, z) in p {
        if x < xmin {
            continue;
        }
        let (w, e, n, s) = (
            run(x, z, -1, 0),
            run(x, z, 1, 0),
            run(x, z, 0, -1),
            run(x, z, 0, 1),
        );
        let use_x = !gable && w.min(e) < n.min(s);
        let (lo, hi, back_lo, back_hi) = if use_x {
            (w, e, Dir::W, Dir::E)
        } else {
            (n, s, Dir::N, Dir::S)
        };
        let y = ye + lo.min(hi) - 1;
        let under = if gable && (x == pminx || x == pmaxx) {
            WALL
        } else {
            ROOF
        };
        fill(g, (x, x), (ye, y - 1), (z, z), b(under));
        if lo == hi {
            set(g, x, y, z, Part::Slab(ROOF_SL, false));
        } else {
            set(
                g,
                x,
                y,
                z,
                stair(ROOF_ST, if lo < hi { back_hi } else { back_lo }),
            );
        }
    }
}

fn inside(x: f64, z: f64) -> bool {
    let mut inside = false;
    let n = WALL_POINTS.len();
    for i in 0..n {
        let (x1, z1) = WALL_POINTS[i];
        let (x2, z2) = WALL_POINTS[(i + 1) % n];
        if (z1 > z) != (z2 > z) {
            let xi = x1 + (z - z1) / (z2 - z1) * (x2 - x1);
            if x < xi {
                inside = !inside;
            }
        }
    }
    inside
}

/// Distance to the outer boundary edges (vertices 0..=26).
fn dist_outer(x: f64, z: f64) -> f64 {
    let mut d = f64::MAX;
    for i in 0..26 {
        let (x1, z1) = WALL_POINTS[i];
        let (x2, z2) = WALL_POINTS[i + 1];
        let (dx, dz) = (x2 - x1, z2 - z1);
        let t = (((x - x1) * dx + (z - z1) * dz) / (dx * dx + dz * dz)).clamp(0.0, 1.0);
        d = d.min((x - x1 - t * dx).hypot(z - z1 - t * dz));
    }
    d
}

/// Ring wall, two cells thick on the outer boundary: high (7 m) in the south, east and north-east, low
/// (4 m) elsewhere; on the high stretches a lean-to tile roof of stairs falling from the wall top, on
/// posts, over the inner corridor.
fn ring(g: &mut Grid) {
    let mut line = Plan::new();
    // outer boundary everywhere, inner boundary only on the low stretches (a second low wall)
    for i in (0..26).chain(27..40) {
        let ((x1, mut z1), (x2, mut z2)) = (WALL_POINTS[i], WALL_POINTS[i + 1]);
        if (z2 - z1).abs() <= 1.5 && (x2 - x1).abs() >= 10.0 {
            // near-straight run: one row, no one-cell steps every few metres
            z1 = ((z1 + z2) / 2.0).round();
            z2 = z1;
        }
        let n = ((x2 - x1).hypot(z2 - z1) * 4.0).ceil() as i32;
        for k in 0..=n {
            let t = f64::from(k) / f64::from(n);
            let c = (
                (x1 + t * (x2 - x1)).round() as i32,
                (z1 + t * (z2 - z1)).round() as i32,
            );
            if i < 26 || !(c.1 > 6 || c.0 > 4) {
                line.insert(c);
            }
        }
    }
    line.retain(|&(x, z)| !in_box(x, z));
    let mut wall = line.clone();
    for &(x, z) in &line {
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            if inside(f64::from(x + dx), f64::from(z + dz)) && !in_box(x + dx, z + dz) {
                wall.insert((x + dx, z + dz));
            }
        }
    }
    let mut plan = wall.clone();
    for &(x, z) in &wall {
        set(g, x, 0, z, b(STONE));
        if z > 6 || x > 4 {
            fill(g, (x, x), (1, 6), (z, z), b(WALL));
        } else {
            fill(g, (x, x), (1, 3), (z, z), b(WALL));
            set(g, x, 4, z, Part::Slab(STONE_BRICK_SLAB, false));
        }
    }
    for x in -34..32 {
        for z in -28..27 {
            let (fx, fz) = (f64::from(x), f64::from(z));
            let d = dist_outer(fx, fz);
            if wall.contains(&(x, z))
                || in_box(x, z)
                || !inside(fx, fz)
                || !(z > 6 || x > 4)
                || !(1.0..=6.5).contains(&d)
            {
                continue;
            }
            plan.insert((x, z));
            let k = ((d - 1.0).floor() as i32).min(3);
            let toward = [
                (1, 0, Dir::E),
                (-1, 0, Dir::W),
                (0, 1, Dir::S),
                (0, -1, Dir::N),
            ]
            .iter()
            .min_by(|a, c| {
                dist_outer(fx + f64::from(a.0), fz + f64::from(a.1))
                    .total_cmp(&dist_outer(fx + f64::from(c.0), fz + f64::from(c.1)))
            })
            .map(|a| a.2)
            .unwrap_or(Dir::N);
            set(g, x, 6 - k, z, stair(ROOF_ST, toward));
            set(g, x, 5 - k, z, b(WOOD)); // beam, ties each step to the next lower one
            if k == 3 && x.rem_euclid(3) == 0 && z.rem_euclid(3) == 0 {
                fill(g, (x, x), (1, 2), (z, z), b(WOOD));
            }
        }
    }
    footing(g, &plan, STONE);
}

fn in_box(x: i32, z: i32) -> bool {
    BOXES
        .iter()
        .any(|&(x0, x1, z0, z1)| (x0..=x1).contains(&x) && (z0..=z1).contains(&z))
}

fn windows(g: &mut Grid, xs: &[i32], z: i32, y0: i32, y1: i32) {
    for &x in xs {
        for dx in 0..2 {
            fill(g, (x + dx, x + dx), (y0, y1), (z, z), b(GLASS));
        }
    }
}

fn buttress(g: &mut Grid, x: i32, z: i32) {
    fill(g, (x, x), (0, 3), (z, z), b(STONE));
    set(g, x, 4, z, Part::Slab(STONE_BRICK_SLAB, false));
}

fn church(g: &mut Grid) {
    let nave = rect(-7, 2, -3, 4);
    let choir = rect(3, 10, -3, 4);
    let mut apse = Plan::new();
    for x in 11..=16 {
        let (z0, z1) = match x {
            11 | 12 => (-3, 4),
            13 | 14 => (-2, 3),
            _ => (-1, 2),
        };
        for z in z0..=z1 {
            apse.insert((x, z));
        }
    }
    let mut body: Plan = nave.union(&choir).copied().collect();
    body.extend(apse.iter().copied());
    footing(g, &body, STONE);
    for &(x, z) in &body {
        if edge(&body, x, z) {
            fill(g, (x, x), (1, if x <= 2 { 6 } else { 5 }), (z, z), b(WALL));
            set(g, x, 0, z, b(STONE));
        }
    }
    // nave windows, south door
    windows(g, &[-6, 0], 4, 3, 5);
    windows(g, &[-6, -3, 0], -3, 3, 5);
    fill(g, (-3, -2), (0, 2), (4, 4), b(WOOD));
    // choir windows between the buttresses, apse windows
    windows(g, &[6], 4, 2, 4);
    windows(g, &[6], -3, 2, 4);
    windows(g, &[13], 3, 2, 4);
    windows(g, &[13], -2, 2, 4);
    fill(g, (16, 16), (2, 4), (0, 1), b(GLASS));
    // seven buttresses
    for (x, z) in [(4, -4), (4, 5), (9, -4), (9, 5), (12, -4), (12, 5), (17, 0)] {
        buttress(g, x, z);
    }
    // nave ridge 12 m, choir and apse ridge lower; the choir roof plan runs under the nave and is
    // drawn only from x = 3
    roof(g, &rect(-7, 2, -4, 5), 7, true, i32::MIN);
    let mut cp = rect(-7, 10, -4, 5);
    cp.extend(dilate(&apse, 1));
    roof(g, &cp, 6, false, 3);
}

/// West tower: the 13th century donjon, stone base, whitewashed shaft, timber gallery, four-pitch roof.
fn donjon(g: &mut Grid) {
    let p = rect(-15, -8, -3, 4);
    footing(g, &p, STONE);
    shell(g, &p, 0, 12, WALL);
    for &(x, z) in &p {
        if edge(&p, x, z) {
            fill(g, (x, x), (0, 4), (z, z), b(ROCK));
        }
    }
    // slits low, belfry openings below the gallery on every face
    for (x, z) in [(-12, -3), (-12, 4), (-15, 0)] {
        fill(g, (x, x), (6, 8), (z, z), b(GLASS));
    }
    for (x, z) in [(-13, -3), (-12, -3), (-13, 4), (-12, 4)] {
        fill(g, (x, x), (10, 11), (z, z), b(GLASS));
    }
    fill(g, (-15, -15), (10, 11), (0, 1), b(GLASS));
    let gp = dilate(&p, 1);
    for &(x, z) in &gp {
        set(g, x, 13, z, b(WOOD));
        if edge(&gp, x, z) {
            set(g, x, 14, z, b(WOOD));
        }
    }
    roof(g, &gp, 15, false, i32::MIN);
}

/// Square tower or bastion: footing, hollow wall shell, timber top course, hip roof.
fn tower(g: &mut Grid, x0: i32, x1: i32, z0: i32, z1: i32, top: i32, over: i32) {
    let p = rect(x0, x1, z0, z1);
    footing(g, &p, STONE);
    shell(g, &p, 0, top, WALL);
    for &(x, z) in &p {
        if edge(&p, x, z) {
            set(g, x, 0, z, b(STONE));
            set(g, x, top, z, b(WOOD));
        }
    }
    let (cx, cz) = ((x0 + x1) / 2, (z0 + z1) / 2);
    for (x, z) in [(cx, z0), (cx, z1), (x0, cz), (x1, cz)] {
        fill(g, (x, x), (top - 4, top - 2), (z, z), b(GLASS));
    }
    roof(g, &dilate(&p, over), top + 1, false, i32::MIN);
}

fn gate_tower(g: &mut Grid) {
    tower(g, 6, 15, 14, 22, 10, 1);
    // gate passage, 2 wide, south to north through the tower
    for z in [14, 22] {
        for x in 10..=11 {
            for y in 1..=3 {
                g.clear(x + OX, y + GROUND_Y, z + OZ);
            }
        }
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    ring(&mut g);
    church(&mut g);
    donjon(&mut g);
    gate_tower(&mut g);
    tower(&mut g, -6, 3, -26, -21, 9, 0); // north tower
    tower(&mut g, -31, -25, -6, 4, 10, 0); // west tower
    tower(&mut g, 23, 29, -7, 10, 6, 0); // east bastion
    finish(&g)
}
