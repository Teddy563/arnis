//! Casa Băniei (Casele Băniei, Craiova) (Q18538708) at one block per metre, x east, y up, z south.
//!
//! The oldest civil building of Craiova, Brancovenesc, built 1699, restored 1933, now the ethnography
//! department of the Muzeul Olteniei. Sources: ro/en Wikipedia, Wikimedia Commons (Casa_Baniei.jpg = Wikidata
//! P18, Casa Baniei DJ-II-m-A-08066 (1)/(2), Craiova - Casa Baniei), OSM way 224300731 (13-node ring).
//! Read from the photos: a plain cream-plastered two-storey block on a blue-grey plinth, the arcaded cerdac
//! (five round arches on four stone columns, a low stone balustrade, three arched windows in the recess) in the
//! upper floor of the SHORT wall (22 m); two plain doors and three windows below it; windows one-per-bay on the
//! long walls; a low hipped roof of orange terracotta tiles with deep eaves on dark rafter ends and brick
//! chimneys; an arched stone-framed door at the rear end of the east wall. The cerdac wall is the clean 21.6 m
//! north edge of the OSM ring (bearing -10.9 deg), facing the park and pedestrian walk; the stepped south edge
//! (11 x 6 m projection on the central axis, 3 x 6 m west bump) is the rear. Heights (est.): ground storey
//! 4 m with plinth, upper storey 5 m, eaves 10 m, ridge ~14.5 m (roof pitch ~22 deg as photographed).
//! Plan from the OSM ring rotated into its own frame (u along the front, v toward the rear, metres from the NW
//! corner): main block 22 x 26, projection u 5.6..16.5 v 26..32, bump u -2.9..0.8 v 15.7..22.

use super::kit::*;

pub const LAT: f64 = 44.3145107;
pub const LON: f64 = 23.792283;
pub const OSM_IDS: &[(&str, u64)] = &[("way", 224300731)];
pub const ANCHOR_X: f64 = 15.0;
pub const ANCHOR_Z: f64 = 18.0;
pub const GROUND_Y: i32 = 0;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
pub const SUPPRESS_HALF_X: f64 = 19.0;
pub const SUPPRESS_HALF_Z: f64 = 19.0;
pub const REACH_M: i32 = 20;
pub const HEIGHT: i32 = 16;

/// Frame origin (the NW corner of the main block) and the site point in the frame (m from that corner).
const OX: i32 = 6;
const OZ: i32 = 4;
const PIV: (f64, f64) = (OX as f64 + 10.41, OZ as f64 + 15.66);
/// The front wall runs 12 degrees counter-clockwise (OSM short wall 10.9, long walls 12.7: split) (toward north) from east.
const TURN_DEG: f64 = 348.0;

const WALL: Block = SMOOTH_SANDSTONE;
const BAND: Block = CUT_SANDSTONE;
const PLINTH: Block = ANDESITE;
const STONE: Block = STONE_BRICKS;
const SILL: Block = SANDSTONE;
const ROOF: Block = BRICK;
const ROOF_SLAB: Block = BRICK_SLAB;
const GLASS_DARK: Block = BLACK_STAINED_GLASS;
const WOOD: Block = DARK_OAK_PLANKS;

// Vertical layout.
const PLINTH_TOP: i32 = 1;
const STRING: i32 = 4;
const WALL_TOP: i32 = 9;
const EAVE: i32 = 10;

/// Footprint in frame cells (u, v).
fn plan(u: i32, v: i32) -> bool {
    let main = (0..=21).contains(&u) && (0..=25).contains(&v) && !(u == 0 && v >= 22);
    let south = (6..=16).contains(&u) && (26..=31).contains(&v);
    let bump = (-3..=-1).contains(&u) && (16..=21).contains(&v);
    main || south || bump
}

/// Wall height (top layer) of a footprint cell.
fn wall_top(u: i32, v: i32) -> i32 {
    if v >= 26 {
        WALL_TOP - 1
    } else if u < 0 {
        STRING
    } else {
        WALL_TOP
    }
}

/// Distance in cells to the outside, 4-neighbour (1 = outermost wall cell).
fn depth(u: i32, v: i32) -> i32 {
    for d in 1..=3i32 {
        for du in -d..=d {
            for dv in -d..=d {
                if du.abs() + dv.abs() == d && !plan(u + du, v + dv) {
                    return d;
                }
            }
        }
    }
    9
}

/// Hip roof height in half blocks (above layer 0) at the frame point (u, v) in metres, for the
/// rectangle r = (u0, u1, v0, v1) with eave layer `base`; 0 outside it.
fn hip(u: f64, v: f64, r: (f64, f64, f64, f64), base: i32) -> i32 {
    // A rectangle with v0 < -50 is open to the north: it starts at v = 24, under the main roof, with no
    // north slope, so its ridge runs into the main one.
    let open = r.2 < -50.0;
    if open && v < 24.0 {
        return 0;
    }
    let north = if open { f64::MAX } else { v - r.2 };
    let d = (u - r.0).min(r.1 - u).min(north).min(r.3 - v);
    if d <= 0.0 {
        return 0;
    }
    2 * base + (d * 0.75).floor() as i32 + 1
}

/// The three roof rectangles (frame metres, eaves overhang the walls by 1 m; the rear wing's roof is open to the north and joins the main roof) and their eave layers.
const ROOFS: [((f64, f64, f64, f64), i32); 3] = [
    ((-1.0, 23.0, -1.0, 27.0), EAVE),
    ((5.0, 18.0, -100.0, 33.0), WALL_TOP),
    ((-4.0, 1.0, 15.0, 23.0), STRING + 1),
];

/// Roof top in half blocks and the lowest layer filled at the frame point (u, v).
fn roof_at(u: f64, v: f64) -> Option<(i32, i32)> {
    let mut best: Option<(i32, i32)> = None;
    for (r, base) in ROOFS {
        let h = hip(u, v, r, base);
        if h > 0 {
            best = Some(match best {
                Some((t, lo)) => (t.max(h), lo.min(base)),
                None => (h, base),
            });
        }
    }
    best
}

fn put(g: &mut Grid, u: i32, y: i32, v: i32, p: Part) {
    g.set(u + OX, y, v + OZ, p);
}

fn clear(g: &mut Grid, u: i32, y: i32, v: i32) {
    g.clear(u + OX, y, v + OZ);
}

/// Recessed window: the outer wall cell opens, the inner one is dark glass. `n` points outward.
fn window(g: &mut Grid, u: i32, v: i32, y0: i32, h: i32, n: Dir) {
    let (dx, dz) = n.step();
    for dy in 0..h {
        clear(g, u, y0 + dy, v);
        put(g, u - dx, y0 + dy, v - dz, b(GLASS_DARK));
    }
    // Plain sill ledge under the opening.
    put(g, u, y0 - 1, v, Part::Slab(CUT_SANDSTONE_SLAB, true));
    // same ledge under the glass so it rests on the floor
    put(
        g,
        u - dx,
        y0 - 1,
        v - dz,
        Part::Slab(CUT_SANDSTONE_SLAB, true),
    );
}

/// A two-wide window across a wall running along u (front/back) or v (sides).
fn win2(g: &mut Grid, a: i32, line: i32, y0: i32, h: i32, n: Dir) {
    for k in 0..2 {
        match n {
            Dir::N | Dir::S => window(g, a + k, line, y0, h, n),
            _ => window(g, line, a + k, y0, h, n),
        }
    }
}

fn door(g: &mut Grid, a: i32, line: i32, n: Dir) {
    let (dx, dz) = n.step();
    for k in 0..2 {
        for y in 1..=3 {
            let (u, v) = if matches!(n, Dir::N | Dir::S) {
                (a + k, line)
            } else {
                (line, a + k)
            };
            clear(g, u, y, v);
            put(g, u - dx, y, v - dz, b(WOOD));
        }
    }
}

/// The east-wall arched door: stone surround, round head.
fn arched_door(g: &mut Grid, v0: i32) {
    let u = 21;
    for k in 0..2 {
        for y in 1..=3 {
            clear(g, u, y, v0 + k);
            put(g, u - 1, y, v0 + k, b(WOOD));
        }
    }
    for y in 1..=4 {
        put(g, u, y, v0 - 1, b(STONE));
        put(g, u, y, v0 + 2, b(STONE));
    }
    for k in 0..2 {
        put(g, u, 4, v0 + k, b(STONE));
    }
    put(g, u, 5, v0 - 1, b(STONE));
    put(g, u, 5, v0 + 2, b(STONE));
}

fn walls(g: &mut Grid) {
    for u in -4..=22 {
        for v in -1..=33 {
            if !plan(u, v) {
                continue;
            }
            let d = depth(u, v);
            put(g, u, 0, v, b(PLINTH));
            if d > 2 {
                continue;
            }
            let top = wall_top(u, v);
            for y in 1..=top {
                let m = if y <= PLINTH_TOP {
                    PLINTH
                } else if y == STRING && d == 1 {
                    BAND
                } else {
                    WALL
                };
                put(g, u, y, v, b(m));
            }
        }
    }
    // Floors and the ceiling over the ground storey (the roof closes the rest).
    for u in -3..=21 {
        for v in 0..=31 {
            if plan(u, v) && depth(u, v) > 2 {
                put(g, u, 0, v, b(PLINTH));
                put(g, u, STRING, v, b(WALL));
            }
        }
    }
}

fn openings(g: &mut Grid) {
    // Front (north), ground: two doors, three windows.
    door(g, 3, 0, Dir::N);
    door(g, 15, 0, Dir::N);
    for a in [6, 9, 12] {
        win2(g, a, 0, 2, 2, Dir::N);
    }
    // East wall.
    for a in [5, 12] {
        win2(g, a, 21, 2, 2, Dir::E);
    }
    arched_door(g, 19);
    for a in [3, 7, 11, 15, 19] {
        win2(g, a, 21, 6, 2, Dir::E);
    }
    // West wall (main block north of the bump).
    for a in [4, 10] {
        win2(g, a, 0, 2, 2, Dir::W);
    }
    for a in [3, 7, 11] {
        win2(g, a, 0, 6, 2, Dir::W);
    }
    win2(g, 17, -3, 2, 2, Dir::W);
    // Rear (south) wall of the main block either side of the projection, and the projection.
    for a in [2, 18] {
        win2(g, a, 25, 2, 2, Dir::S);
        win2(g, a, 25, 6, 2, Dir::S);
    }
    door(g, 10, 31, Dir::S);
    win2(g, 8, 31, 6, 2, Dir::S);
    win2(g, 13, 31, 6, 2, Dir::S);
    win2(g, 28, 16, 2, 2, Dir::E);
    win2(g, 28, 6, 2, 2, Dir::W);
}

/// The cerdac: five round arches over a low stone balustrade, set back into the upper floor of the front.
fn cerdac(g: &mut Grid) {
    for u in 4..=17 {
        for v in 0..=2 {
            for y in 5..=WALL_TOP {
                clear(g, u, y, v);
            }
            put(g, u, STRING, v, b(WALL));
            put(g, u, WALL_TOP, v, b(WALL));
        }
        let col = [6, 9, 12, 15].contains(&u);
        if col {
            for y in 5..=8 {
                put(g, u, y, 0, b(STONE));
            }
            put(g, u, WALL_TOP, 0, b(STONE));
        } else {
            put(g, u, 5, 0, b(SILL));
            let left = [4, 7, 10, 13, 16].contains(&u);
            put(
                g,
                u,
                WALL_TOP,
                0,
                hung(STONE_BRICK_STAIRS, if left { Dir::W } else { Dir::E }),
            );
        }
        // Back wall of the recess.
        for y in 5..=WALL_TOP {
            put(g, u, y, 3, b(WALL));
        }
    }
    for y in 5..=WALL_TOP {
        for v in 2..=3 {
            put(g, 3, y, v, b(WALL));
            put(g, 18, y, v, b(WALL));
        }
    }
    // Three arched windows in the back wall.
    for a in [7, 10, 13] {
        for k in 0..2 {
            for y in 6..=8 {
                clear(g, a + k, y, 3);
                put(g, a + k, y, 4, b(GLASS_DARK));
            }
            put(g, a + k, 5, 4, b(WALL));
        }
        put(g, a, 9, 3, hung(STONE_BRICK_STAIRS, Dir::W));
        put(g, a + 1, 9, 3, hung(STONE_BRICK_STAIRS, Dir::E));
    }
    // Dark timber beam across the recess ceiling.
    for u in 4..=17 {
        put(g, u, WALL_TOP, 1, b(WOOD));
    }
}

/// Hipped terracotta roof with deep eaves on dark rafter ends, and the chimneys. Drawn straight into the
/// turned grid from the continuous frame coordinates, so the hips keep clean lines on the turned plan.
fn roof(g: &mut Grid, anchor: (f64, f64)) {
    let (sn, cs) = TURN_DEG.to_radians().sin_cos();
    let to_frame = |x: i32, z: i32| {
        let (a, bb) = (f64::from(x) + 0.5 - anchor.0, f64::from(z) + 0.5 - anchor.1);
        (
            cs * a + sn * bb + PIV.0 - f64::from(OX),
            -sn * a + cs * bb + PIV.1 - f64::from(OZ),
        )
    };
    let to_world = |u: f64, v: f64| {
        let (a, bb) = (u + f64::from(OX) - PIV.0, v + f64::from(OZ) - PIV.1);
        (
            (cs * a - sn * bb + anchor.0).floor() as i32,
            (sn * a + cs * bb + anchor.1).floor() as i32,
        )
    };
    let (mut tops, mut over) = (std::collections::BTreeMap::new(), Vec::new());
    for x in 0..=(2.0 * anchor.0) as i32 + 2 {
        for z in 0..=(2.0 * anchor.1) as i32 + 2 {
            let (u, v) = to_frame(x, z);
            let Some((t, lo)) = roof_at(u, v) else {
                continue;
            };
            tops.insert((x, z), t);
            let mut y = lo;
            while 2 * y + 2 <= t {
                g.set(x, y, z, b(ROOF));
                y += 1;
            }
            if 2 * y + 1 == t {
                g.set(x, y, z, Part::Slab(ROOF_SLAB, false));
            }
            if (u < -0.5 || u > 21.5 || v < -0.5 || v > 25.5) && t == 2 * lo + 1 {
                over.push((x, z, lo));
            }
        }
    }
    // Rafter ends under the first eave course, every other cell.
    for (x, z, lo) in over {
        if (x + z).rem_euclid(2) == 0 {
            g.set(x, lo - 1, z, Part::Slab(DARK_OAK_SLAB, true));
        }
    }
    for (u, v) in [(15.0, 17.0), (9.0, 21.0)] {
        let (cx, cz) = to_world(u, v);
        let t = tops.get(&(cx, cz)).copied().unwrap_or(0);
        let y0 = (t - 1) / 2;
        for (dx, dz) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            for y in y0..=y0 + 1 {
                g.set(cx + dx, y, cz + dz, b(BRICK));
            }
            g.set(cx + dx, y0 + 2, cz + dz, Part::Slab(BRICK_SLAB, false));
        }
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    walls(&mut g);
    openings(&mut g);
    cerdac(&mut g);
    let (mut t, anchor) = turn(&g, TURN_DEG, PIV);
    roof(&mut t, anchor);
    finish(&t)
}
