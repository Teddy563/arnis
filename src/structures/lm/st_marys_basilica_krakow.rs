//! St Mary's Basilica, Krakow (Bazylika Mariacka, Q1143171), one block per metre.
//!
//! Real: Brick Gothic hall basilica, red brick with light stone trim, 15.4 m wide nave under a very
//! steep dark roof (OSM ridge 35 m), lower aisles and chapels (OSM 15 m), lower presbytery with a
//! polygonal end, two unequal west towers: north 81 m (octagonal belfry, spire with eight pinnacles),
//! south 69 m (renaissance helmet with the gilded crown of 1666), west porch with a small gable.
//! Sizes: OSM way 26195267 88.5 x 40.3 m, axis 2.0 degrees; building:parts give tower footprints
//! (8 x 8 m), nave 15.4 m wide, heights as listed in the OSM tags. Tower profiles are estimates.
//!
//! Frame: origin cell (OX, OZ) = anchor, +x east, +z south. The body (aisles, nave, presbytery) is built
//! square from the OSM outline turned back 2 degrees, then turned onto the real bearing; the towers,
//! west bay and porch are drawn straight into the world grid at their mapped positions.

use std::collections::HashSet;

use super::kit::*;

pub const LAT: f64 = 50.0616599;
pub const LON: f64 = 19.9394272;
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 242840082),
    ("way", 242840084),
    ("way", 242840085),
    ("way", 242840086),
    ("way", 242840087),
    ("way", 242840088),
    ("way", 242840089),
    ("way", 242840090),
    ("way", 242840091),
    ("way", 242840092),
    ("way", 242840093),
    ("way", 242840094),
    ("way", 242840095),
    ("way", 242840096),
    ("way", 242840097),
    ("way", 242840098),
    ("way", 242840099),
    ("way", 242840100),
    ("way", 242840101),
    ("way", 242840102),
    ("way", 242840103),
    ("way", 242840104),
    ("way", 242840105),
    ("way", 242840106),
    ("way", 242840107),
    ("way", 242840108),
    ("way", 242840109),
    ("way", 242840110),
    ("way", 242840111),
    ("way", 242966886),
    ("way", 242966888),
];

const OX: i32 = 70;
const OZ: i32 = 40;
/// Anchor after the 2 degree turn (checked in `build`).
pub const ANCHOR_X: f64 = 47.0;
pub const ANCHOR_Z: f64 = 23.0;
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
pub const SUPPRESS_HALF_X: f64 = 47.0;
pub const SUPPRESS_HALF_Z: f64 = 24.0;
pub const REACH_M: i32 = 50;
pub const HEIGHT: i32 = 83;

const TURN_DEG: f64 = 2.0;
const SHIFT: i32 = 8;

const WALL: Block = BRICK;
const TRIM: Block = STONE_BRICKS;
const ROOF: Block = DEEPSLATE_TILES;
const ROOF_SL: Block = DEEPSLATE_TILE_SLAB;
const GLASS: Block = BLACK_STAINED_GLASS;
const GREEN: Block = WAXED_OXIDIZED_COPPER;

/// Aisles and chapels (OSM way 242840109, simplified), metres east/south of the anchor in the world frame.
const AISLE: [(f64, f64); 33] = [
    (-36.0, -12.0),
    (-29.0, -12.0),
    (-29.0, -14.5),
    (-25.5, -14.5),
    (-25.0, -20.0),
    (10.0, -19.2),
    (10.3, -16.5),
    (18.5, -15.7),
    (27.4, -14.0),
    (27.2, -12.0),
    (34.3, -11.2),
    (34.0, -7.0),
    (38.0, -6.5),
    (45.6, -2.5),
    (45.0, 5.8),
    (45.7, 7.5),
    (40.6, 13.4),
    (32.0, 13.2),
    (31.8, 11.5),
    (15.5, 11.1),
    (15.5, 8.7),
    (8.6, 8.6),
    (8.4, 14.5),
    (9.8, 16.2),
    (9.0, 19.3),
    (7.4, 20.5),
    (-8.2, 20.6),
    (-11.0, 19.5),
    (-30.5, 18.5),
    (-30.4, 14.4),
    (-30.1, 12.5),
    (-36.0, 12.4),
    (-36.0, -12.0),
];

type Plan = HashSet<(i32, i32)>;

struct Ctx {
    g: Grid,
    ox: i32,
    oz: i32,
}

impl Ctx {
    fn set(&mut self, x: i32, y: i32, z: i32, p: Part) {
        self.g.set(x + self.ox, y + GROUND_Y, z + self.oz, p);
    }

    fn fill(&mut self, x: (i32, i32), y: (i32, i32), z: (i32, i32), p: Part) {
        for xx in x.0..=x.1 {
            for yy in y.0..=y.1 {
                for zz in z.0..=z.1 {
                    self.set(xx, yy, zz, p);
                }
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

fn out(p: &Plan, x: i32, z: i32, dx: i32, dz: i32) -> bool {
    !p.contains(&(x + dx, z + dz))
}

fn edge(p: &Plan, x: i32, z: i32) -> bool {
    out(p, x, z, 1, 0) || out(p, x, z, -1, 0) || out(p, x, z, 0, 1) || out(p, x, z, 0, -1)
}

fn footing(c: &mut Ctx, p: &Plan) {
    for &(x, z) in p {
        c.set(x, -1, z, b(TRIM));
    }
}

fn shell(c: &mut Ctx, p: &Plan, y0: i32, y1: i32) {
    for &(x, z) in p {
        if edge(p, x, z) {
            c.fill((x, x), (y0, y1), (z, z), b(WALL));
        }
    }
}

/// Cells whose centre lies inside the polygon, the polygon turned back by `TURN_DEG` into the square frame.
fn poly_plan(pts: &[(f64, f64)]) -> Plan {
    let (s, co) = TURN_DEG.to_radians().sin_cos();
    let q: Vec<(f64, f64)> = pts
        .iter()
        .map(|&(x, z)| (co * x + s * z, -s * x + co * z))
        .collect();
    let mut p = Plan::new();
    for x in -50..=50 {
        for z in -30..=30 {
            let (fx, fz) = (f64::from(x), f64::from(z));
            let mut inside = false;
            for i in 0..q.len() - 1 {
                let ((x1, z1), (x2, z2)) = (q[i], q[i + 1]);
                if (z1 > fz) != (z2 > fz) && fx < x1 + (fz - z1) / (z2 - z1) * (x2 - x1) {
                    inside = !inside;
                }
            }
            if inside {
                p.insert((x, z));
            }
        }
    }
    p
}

/// Solid roof over `p` from layer `ye`: height `rise` per cell from the nearest plan edge, at most `cap`
/// cells in. Full blocks plus a bottom slab for a half step. Cells in `skip` and left of `xmin` are not
/// drawn; the column at `xmin` is brick (a gable wall).
fn roof(c: &mut Ctx, p: &Plan, skip: &Plan, ye: i32, rise: f64, cap: i32, xmin: i32) {
    let run = |x: i32, z: i32, dx: i32, dz: i32| -> i32 {
        let mut n = 1;
        while p.contains(&(x + dx * n, z + dz * n)) {
            n += 1;
        }
        n
    };
    for &(x, z) in p {
        if x < xmin || skip.contains(&(x, z)) {
            continue;
        }
        let d = run(x, z, 1, 0)
            .min(run(x, z, -1, 0))
            .min(run(x, z, 0, 1))
            .min(run(x, z, 0, -1))
            .min(cap);
        let h = rise * f64::from(d);
        let n = h.floor() as i32;
        let gable = x == xmin;
        if n >= 1 {
            c.fill(
                (x, x),
                (ye, ye + n - 1),
                (z, z),
                b(if gable { WALL } else { ROOF }),
            );
        }
        if h - f64::from(n) >= 0.5 {
            c.set(
                x,
                ye + n,
                z,
                Part::Slab(if gable { BRICK_SLAB } else { ROOF_SL }, false),
            );
        }
    }
}

/// Dark windows 2 wide every 6 m and stone buttresses between them on the straight faces of a plan.
fn windows_and_buttresses(c: &mut Ctx, p: &Plan, y0: i32, y1: i32, top: i32) {
    for &(x, z) in p {
        let (n, s) = (out(p, x, z, 0, -1), out(p, x, z, 0, 1));
        let (w, e) = (out(p, x, z, -1, 0), out(p, x, z, 1, 0));
        let z_face = n != s && !w && !e;
        let x_face = w != e && !n && !s;
        let (bx, bz) = if z_face {
            (0, if s { 1 } else { -1 })
        } else {
            (if e { 1 } else { -1 }, 0)
        };
        let phase = if z_face { x } else { z }.rem_euclid(6);
        if !(z_face || x_face) {
            continue;
        }
        match phase {
            2 | 3 => c.fill((x, x), (y0, y1), (z, z), b(GLASS)),
            5 => {
                c.fill((x + bx, x + bx), (0, top - 1), (z + bz, z + bz), b(TRIM));
                c.set(x + bx, top, z + bz, Part::Slab(STONE_BRICK_SLAB, false));
            }
            _ => {}
        }
    }
}

/// Solid body of revolution about the cell (cx, cz): radius `r(y)` for y in y0..=y1.
fn revolve(c: &mut Ctx, cx: i32, cz: i32, y0: i32, y1: i32, r: &dyn Fn(i32) -> f64, blk: Block) {
    for y in y0..=y1 {
        let rr = r(y);
        let n = rr.ceil() as i32;
        for dx in -n..=n {
            for dz in -n..=n {
                if f64::from(dx).hypot(f64::from(dz)) <= rr + 0.05 {
                    c.set(cx + dx, y, cz + dz, b(blk));
                }
            }
        }
    }
}

fn octagon(dx: i32, dz: i32) -> bool {
    dx.abs() <= 4 && dz.abs() <= 4 && dx.abs() + dz.abs() <= 6
}

/// 9 x 9 brick shaft to layer 44 with stone courses and tall dark openings, then the octagonal belfry.
fn shaft(c: &mut Ctx, cx: i32, cz: i32, belfry_top: i32) {
    for dx in -4..=4 {
        for dz in -4..=4 {
            c.fill((cx + dx, cx + dx), (-1, 44), (cz + dz, cz + dz), b(WALL));
            if dx.abs() == 4 || dz.abs() == 4 {
                for y in [0, 14, 29, 41] {
                    c.set(cx + dx, y, cz + dz, b(TRIM));
                }
            }
        }
    }
    let far = if cz < 0 { -4 } else { 4 };
    for k in -1..=1 {
        for y in 20..=27 {
            c.set(cx - 4, y, cz + k, b(GLASS));
            c.set(cx + k, y, cz + far, b(GLASS));
        }
        for y in 33..=37 {
            for (dx, dz) in [(-4, k), (4, k), (k, -4), (k, 4)] {
                c.set(cx + dx, y, cz + dz, b(GLASS));
            }
        }
    }
    for dx in -4..=4 {
        for dz in -4..=4 {
            if octagon(dx, dz) {
                c.fill(
                    (cx + dx, cx + dx),
                    (45, belfry_top),
                    (cz + dz, cz + dz),
                    b(WALL),
                );
            }
        }
    }
    for k in -1..=1 {
        for y in 48..=belfry_top - 3 {
            for (dx, dz) in [(-4, k), (4, k), (k, -4), (k, 4)] {
                c.set(cx + dx, y, cz + dz, b(GLASS));
            }
        }
    }
    for dx in -4..=4 {
        for dz in -4..=4 {
            if octagon(dx, dz) && (dx.abs() == 4 || dz.abs() == 4 || dx.abs() + dz.abs() == 6) {
                c.set(cx + dx, 45, cz + dz, b(TRIM));
            }
        }
    }
}

/// North tower, 81 m: belfry to 57, gallery, copper spire, eight pinnacles, gilded finial.
fn north_tower(c: &mut Ctx) {
    let (cx, cz) = (-31, -8);
    shaft(c, cx, cz, 57);
    for dx in -5..=5 {
        for dz in -5..=5 {
            let r = f64::from(dx).hypot(f64::from(dz));
            if (3.4..=4.7).contains(&r) {
                c.set(cx + dx, 58, cz + dz, b(TRIM));
            }
            if (4.2..=4.7).contains(&r) {
                c.set(cx + dx, 59, cz + dz, b(TRIM));
            }
        }
    }
    revolve(
        c,
        cx,
        cz,
        58,
        78,
        &|y| 3.2 - f64::from(y - 58) * (2.6 / 20.0),
        GREEN,
    );
    for (dx, dz) in [
        (3, 1),
        (3, -1),
        (-3, 1),
        (-3, -1),
        (1, 3),
        (-1, 3),
        (1, -3),
        (-1, -3),
    ] {
        c.fill((cx + dx, cx + dx), (59, 66), (cz + dz, cz + dz), b(TRIM));
        c.set(cx + dx, 67, cz + dz, Part::Slab(STONE_BRICK_SLAB, false));
    }
    c.fill((cx, cx), (79, 82), (cz, cz), b(GOLD_BLOCK));
}

/// South tower, 69 m: four corner turrets, belfry to 51, baroque helmet, gold crown.
fn south_tower(c: &mut Ctx) {
    let (cx, cz) = (-31, 9);
    shaft(c, cx, cz, 51);
    for (sx, sz) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
        for dx in 3..=4 {
            for dz in 3..=4 {
                c.fill(
                    (cx + sx * dx, cx + sx * dx),
                    (45, 49),
                    (cz + sz * dz, cz + sz * dz),
                    b(TRIM),
                );
                c.set(
                    cx + sx * dx,
                    50,
                    cz + sz * dz,
                    Part::Slab(STONE_BRICK_SLAB, false),
                );
            }
        }
        c.fill(
            (cx + sx * 4, cx + sx * 4),
            (51, 53),
            (cz + sz * 4, cz + sz * 4),
            b(TRIM),
        );
    }
    let helmet = |y: i32| -> f64 {
        match y {
            52 => 3.8,
            53 => 3.9,
            54 => 3.7,
            55 => 3.2,
            56 => 2.6,
            57 => 2.0,
            58..=60 => 1.6,
            61 => 2.2,
            62 | 63 => 2.5,
            64 => 2.1,
            _ => 1.5,
        }
    };
    revolve(c, cx, cz, 52, 65, &helmet, ROOF);
    revolve(
        c,
        cx,
        cz,
        66,
        70,
        &|y| if y <= 68 { 1.8 } else { 1.2 },
        GOLD_BLOCK,
    );
    c.fill((cx, cx), (71, 72), (cz, cz), b(GOLD_BLOCK));
}

/// West porch with its chamfered corners, and the small gable over the main portal.
fn porch(c: &mut Ctx) {
    let mut p = rect(-42, -37, -4, 4);
    for (x, z) in [
        (-42, -4),
        (-42, -3),
        (-41, -4),
        (-42, 4),
        (-42, 3),
        (-41, 4),
    ] {
        p.remove(&(x, z));
    }
    footing(c, &p);
    shell(c, &p, 0, 5);
    for &(x, z) in &p {
        if edge(&p, x, z) {
            c.set(x, 5, z, b(TRIM));
        }
    }
    c.fill((-42, -42), (0, 4), (-1, 1), b(GLASS));
    roof(c, &p, &Plan::new(), 6, 0.5, 4, i32::MIN);
    let g = rect(-40, -37, -2, 1);
    for &(x, z) in &g {
        c.fill((x, x), (6, 11), (z, z), b(WALL));
    }
    c.fill((-40, -40), (8, 10), (-1, 0), b(GLASS));
    roof(c, &g, &Plan::new(), 12, 1.0, 2, i32::MIN);
    c.set(-39, 14, -1, b(TRIM));
}

pub fn build() -> PalettizedSchematic {
    let mut c = Ctx {
        g: Grid::default(),
        ox: OX,
        oz: OZ,
    };
    let aisle = poly_plan(&AISLE);
    let mut nave = rect(-36, 29, -7, 7);
    for (x0, hz) in [(30, 7), (31, 6), (32, 5), (33, 3)] {
        nave.extend(rect(x0, x0, -hz, hz));
    }
    let pres: Plan = aisle.iter().copied().filter(|&(x, _)| x >= 34).collect();

    footing(&mut c, &aisle);
    footing(&mut c, &nave);
    // aisles and chapels, 10 m to the eave, trim course, tall dark windows between buttresses
    shell(&mut c, &aisle, 0, 10);
    for &(x, z) in &aisle {
        if edge(&aisle, x, z) {
            c.set(x, 10, z, b(TRIM));
            c.set(x, 0, z, b(TRIM));
        }
    }
    windows_and_buttresses(&mut c, &aisle, 3, 8, 9);
    let mut keep_out = nave.clone();
    keep_out.extend(pres.iter().copied());
    roof(&mut c, &aisle, &keep_out, 11, 0.5, 10, i32::MIN);
    // presbytery: walls to 20, roof ridge 28
    shell(&mut c, &pres, 11, 20);
    for &(x, z) in &pres {
        if edge(&pres, x, z) {
            c.set(x, 20, z, b(TRIM));
        }
    }
    windows_and_buttresses(&mut c, &pres, 8, 16, 16);
    roof(&mut c, &pres, &Plan::new(), 21, 0.7, 10, i32::MIN);
    // nave: walls to 21 with clerestory windows, steep roof to 35
    shell(&mut c, &nave, 11, 21);
    for &(x, z) in &nave {
        if edge(&nave, x, z) {
            c.set(x, 21, z, b(TRIM));
            if z.abs() == 7 && (-24..=28).contains(&x) && matches!(x.rem_euclid(6), 2 | 3) {
                c.fill((x, x), (16, 19), (z, z), b(GLASS));
            }
        }
    }
    let mut nave_roof = dilate(&nave, 1);
    for x in -60..-36 {
        for z in -8..=8 {
            nave_roof.insert((x, z));
        }
    }
    roof(&mut c, &nave_roof, &Plan::new(), 22, 1.45, 9, -36);
    let (world, (ax, az)) = turn(&c.g, TURN_DEG, (f64::from(OX) + 0.5, f64::from(OZ) + 0.5));
    assert_eq!(
        (ax + f64::from(SHIFT), az),
        (ANCHOR_X, ANCHOR_Z),
        "pivot moved: update ANCHOR_X/Z"
    );
    // the porch reaches 6 m further west than the turned body: shift everything east
    let mut shifted = Grid::default();
    for (&(x, y, z), &p) in &world.cells {
        shifted.set(x + SHIFT, y, z, p);
    }
    let mut w = Ctx {
        g: shifted,
        ox: ax as i32 + SHIFT,
        oz: az as i32,
    };
    // west bay between the towers: a solid brick block up to the nave eave
    for z in -3..=4 {
        w.fill((-36, -28), (0, 21), (z, z), b(WALL));
    }
    porch(&mut w);
    north_tower(&mut w);
    south_tower(&mut w);
    finish(&w.g)
}
