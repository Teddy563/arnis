//! Church of Our Lady before Tyn (Prague, Q1453427) at one block per metre, x east, y up, z south.
//!
//! Sources: Wikipedia / Wikidata Q1453427 (towers 80 m, three-aisled Gothic basilica, west gable
//! between the towers, each tower topped by an octagonal helmet with four corner turrets and four
//! more pinnacles half way up, polygonal presbytery and aisle chapels) and the OSM `building:part`
//! ways (tower shafts 55 m, galleries 58 m, helmets 80 m, corner turrets 53-67 m, spire pinnacles
//! 64-72 m, nave roof 15 m high on a 33 m eave with the ridge at 48 m, nave 12 m wide).
//! The church is turned 18 degrees counter-clockwise: the nave runs east-north-east and the two
//! towers stand at the west end facing Old Town Square (the Tyn School houses in front are
//! separate buildings and are not modelled).
//!
//! Built square in its own frame (u along the nave, v across it), then set on its bearing with
//! `kit::turn`.

use super::kit::*;

/// Outline centroid of the OSM church way (ground point the model is pinned to).
pub const LAT: f64 = 50.0876937;
pub const LON: f64 = 14.4226503;
/// OSM elements the model replaces besides those tagged `wikidata=Q1453427`: the building:part
/// ways of the shafts, galleries, helmets, turrets and nave roof.
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 455314032),
    ("way", 462196624),
    ("way", 492486638),
    ("way", 492321216),
    ("way", 492486651),
    ("way", 492486641),
    ("way", 492486642),
    ("way", 492486650),
    ("way", 492486635),
    ("way", 492486646),
    ("way", 492486647),
    ("way", 951078829),
    ("way", 492486648),
    ("way", 492321218),
    ("way", 492486644),
    ("way", 492486649),
    ("way", 455314030),
    ("way", 455314031),
    ("way", 492321205),
    ("way", 492486643),
    ("way", 492486639),
    ("way", 492321213),
    ("way", 492486637),
    ("way", 950050199),
    ("way", 492486640),
    ("way", 950050198),
    ("way", 492486636),
];
/// Model XZ that lands on (`LAT`, `LON`).
pub const ANCHOR_X: f64 = 26.0;
pub const ANCHOR_Z: f64 = 24.0;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 0;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 1.0;
pub const SUPPRESS_HALF_Z: f64 = 1.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 45;
pub const HEIGHT: i32 = 80;

/// Bearing of the nave axis, degrees clockwise from east (OSM nave part 161.9, outline min-rectangle 163.5; set between the two, nearer the outline).
const BEARING: f64 = -16.5;
/// Model-frame cell of (u, v) = (0, 0), the outline centroid.
const X0: i32 = 26;
const Z0: i32 = 20;
/// Pivot of the turn (and so the cell pinned to LAT/LON): one cell north-west of (X0, Z0) so the
/// mass sits on the outline as fpcheck measures it.
const PIVOT: (f64, f64) = (X0 as f64 - 1.0, Z0 as f64 - 1.0);

/// Nave axis and aisle centre lines across the church (v).
const NAVE_V: f64 = -1.0;
const AISLE_N_V: f64 = -11.0;
const AISLE_S_V: f64 = 9.0;
/// Heights in layers: aisle eave, nave eave, nave roof rise, tower shaft top, helmet base and tip.
const AISLE_EAVE: i32 = 18;
const NAVE_EAVE: i32 = 33;
const NAVE_RISE: f64 = 15.5;
const SHAFT_TOP: i32 = 54;
const SPIRE_BASE: i32 = 58;
const SPIRE_TOP: i32 = 80;
/// Tower centre cell (u, v) and half width of the shaft: the north tower ("Eve") is the slimmer
/// 7 cells wide, the south one ("Adam") the stouter 9; both stand flush with the west face.
type Tower = (i32, i32, i32);
const TOWER_N: Tower = (-18, -12, 3);
const TOWER_S: Tower = (-17, 8, 4);
/// Where the nave and the aisles turn polygonal, and the west face of the church.
const APSE_U: f64 = 30.0;
const CHAPEL_U: f64 = 26.0;
const WEST_U: i32 = -21;

const SQRT2: f64 = std::f64::consts::SQRT_2;

fn put(g: &mut Grid, u: i32, y: i32, v: i32, p: Part) {
    g.set(u + X0, y, v + Z0, p);
}

fn clear(g: &mut Grid, u: i32, y: i32, v: i32) {
    g.clear(u + X0, y, v + Z0);
}

fn has(g: &Grid, u: i32, y: i32, v: i32) -> bool {
    g.get(u + X0, y, v + Z0).is_some()
}

/// Weathered grey stone of the nave and aisles: stone bricks with a polished course every 12 layers.
fn wall(_u: i32, y: i32, _v: i32) -> Part {
    if y % 12 == 11 {
        b(POLISHED_ANDESITE)
    } else {
        b(STONE_BRICKS)
    }
}

/// Darker, sooty stone of the towers and the west gable, with a lighter course every 9 layers.
fn dark(_u: i32, y: i32, _v: i32) -> Part {
    if y % 9 == 8 {
        b(STONE_BRICKS)
    } else {
        b(ANDESITE)
    }
}

/// Dark roof tile.
fn tile(_u: i32, _y: i32, _v: i32) -> Part {
    b(DEEPSLATE_TILES)
}

/// Octagon radius: Chebyshev distance cut by the diagonal faces.
fn oct(dx: f64, dz: f64) -> f64 {
    dx.abs().max(dz.abs()).max((dx.abs() + dz.abs()) / SQRT2)
}

/// Direction from a cell toward the centre, along the dominant axis (the back of a roof stair).
/// `dx`, `dz` are the cell's offset from that centre.
fn toward(dx: f64, dz: f64) -> Dir {
    if dx.abs() > dz.abs() {
        if dx > 0.0 {
            Dir::W
        } else {
            Dir::E
        }
    } else if dz > 0.0 {
        Dir::N
    } else {
        Dir::S
    }
}

/// Nave footprint metric at a cell centre (<= 6 inside): the nave strip closed by the presbytery.
fn nave_m(pu: f64, pv: f64) -> f64 {
    oct((pu - APSE_U).max(0.0), pv - NAVE_V)
}

/// Aisle footprint metric (<= 4 inside): strip about `cv` closed by a polygonal chapel.
fn aisle_m(pu: f64, pv: f64, cv: f64) -> f64 {
    oct((pu - CHAPEL_U).max(0.0), pv - cv)
}

fn column(g: &mut Grid, u: i32, v: i32, y0: i32, y1: i32, f: fn(i32, i32, i32) -> Part) {
    for y in y0..=y1 {
        put(g, u, y, v, f(u, y, v));
    }
}

/// Nave, presbytery, aisles and chapels as solid masses under their steep tiled roofs.
fn body(g: &mut Grid) {
    for u in WEST_U..=37 {
        for v in -17..=15 {
            let (pu, pv) = (f64::from(u) + 0.5, f64::from(v) + 0.5);
            let m = nave_m(pu, pv);
            if m <= 6.0 && pu >= f64::from(WEST_U + 2) {
                let top = ((f64::from(NAVE_EAVE) + NAVE_RISE * (1.0 - m / 6.0)).floor() as i32)
                    .max(NAVE_EAVE);
                column(g, u, v, 0, NAVE_EAVE - 1, wall);
                column(g, u, v, NAVE_EAVE, top - 1, tile);
                let ridge = m < 1.0 && pu <= APSE_U;
                let p = if ridge {
                    b(DEEPSLATE_TILES)
                } else if pu > APSE_U {
                    Part::Slab(DEEPSLATE_TILE_SLAB, false)
                } else {
                    stair(DEEPSLATE_TILE_STAIRS, toward(0.0, pv - NAVE_V))
                };
                put(g, u, top, v, p);
            } else if m <= 6.0 {
                column(g, u, v, 0, NAVE_EAVE - 1, wall);
            }
            for (cv, north) in [(AISLE_N_V, true), (AISLE_S_V, false)] {
                let am = aisle_m(pu, pv, cv);
                if pu < f64::from(WEST_U) || am > 4.0 || m <= 6.0 {
                    continue;
                }
                column(g, u, v, 0, AISLE_EAVE - 1, wall);
                let (top, p) = if pu <= CHAPEL_U {
                    let depth = if north {
                        pv - (cv - 4.0)
                    } else {
                        (cv + 4.0) - pv
                    };
                    (
                        AISLE_EAVE + depth.floor() as i32,
                        stair(DEEPSLATE_TILE_STAIRS, if north { Dir::S } else { Dir::N }),
                    )
                } else {
                    (
                        AISLE_EAVE + ((4.0 - am) * 1.75).floor() as i32,
                        Part::Slab(DEEPSLATE_TILE_SLAB, false),
                    )
                };
                column(g, u, v, AISLE_EAVE, top - 1, tile);
                put(g, u, top, v, p);
            }
        }
    }
}

/// Back direction of a stair on a ring cell, facing the centre of the ring.
fn ring_dir(du: i32, dv: i32) -> Dir {
    toward(f64::from(du), f64::from(dv))
}

/// Tower shaft of half width `h` (cells either side of the centre cell) with its corbelled gallery.
/// The helmet, turrets and pinnacles are added after the turn by `crown`.
fn tower(g: &mut Grid, (cu, cv, h): Tower) {
    let ring = h + 1;
    for du in -h..=h {
        for dv in -h..=h {
            let corner = du.abs() == h && dv.abs() == h;
            for y in 0..=SHAFT_TOP {
                let p = if corner && y % 7 != 6 {
                    b(POLISHED_ANDESITE)
                } else {
                    dark(cu + du, y, cv + dv)
                };
                put(g, cu + du, y, cv + dv, p);
            }
        }
    }
    // Gallery on a ring of corbels: walls 2 thick round a hollow, roof deck, merlons.
    for du in -ring..=ring {
        for dv in -ring..=ring {
            let (u, v) = (cu + du, cv + dv);
            let edge = du.abs().max(dv.abs());
            if edge == ring {
                put(
                    g,
                    u,
                    SHAFT_TOP,
                    v,
                    hung(POLISHED_ANDESITE_STAIRS, ring_dir(du, dv)),
                );
            }
            for y in 55..=56 {
                if edge >= ring - 1 {
                    put(g, u, y, v, dark(u, y, v));
                }
            }
            put(g, u, 57, v, dark(u, 57, v));
            if edge == ring && (du + dv).rem_euclid(2) == 0 {
                put(g, u, 58, v, b(STONE_BRICKS));
            }
        }
    }
    // Three barred openings per gallery face, two layers tall.
    for (fu, fv) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        for k in -1..=1 {
            let (tu, tv) = (-fv * k, fu * k);
            for y in 55..=56 {
                put(
                    g,
                    cu + ring * fu + tu,
                    y,
                    cv + ring * fv + tv,
                    Part::Joined(IRON_BARS),
                );
                clear(g, cu + h * fu + tu, y, cv + h * fv + tv);
            }
        }
    }
    for du in 1 - h..h {
        for dv in 1 - h..h {
            for y in 55..=56 {
                clear(g, cu + du, y, cv + dv);
            }
        }
    }
}

/// Where model-frame cell centre (u, v) lands in the turned world grid.
fn world_at(anchor: (f64, f64), u: f64, v: f64) -> (f64, f64) {
    let (s, c) = BEARING.to_radians().sin_cos();
    (anchor.0 + c * u - s * v, anchor.1 + s * u + c * v)
}

/// Cells of a disc of the given radius round a world point, with their centre distance.
fn disc(cx: f64, cz: f64, r: f64) -> Vec<(i32, i32, f64)> {
    let mut out = Vec::new();
    for x in (cx - r).floor() as i32 - 1..=(cx + r).ceil() as i32 {
        for z in (cz - r).floor() as i32 - 1..=(cz + r).ceil() as i32 {
            let d = (f64::from(x) + 0.5 - cx).hypot(f64::from(z) + 0.5 - cz);
            if d <= r {
                out.push((x, z, d));
            }
        }
    }
    out
}

/// Solid of revolution of tile blocks: full blocks where the profile `radius(y)` (at the top of
/// the layer) still covers the cell, a bottom slab where only the half-layer profile does.
fn revolve(w: &mut Grid, (cx, cz): (f64, f64), y0: i32, y1: i32, radius: &dyn Fn(f64) -> f64) {
    for y in y0..y1 {
        let r = radius(f64::from(y) + 0.5).max(0.0);
        let r_top = radius(f64::from(y) + 1.0).max(0.0);
        for (x, z, d) in disc(cx, cz, r) {
            let p = if d <= r_top {
                b(DEEPSLATE_TILES)
            } else {
                Part::Slab(DEEPSLATE_TILE_SLAB, false)
            };
            w.set(x, y, z, p);
        }
    }
}

/// Helmet, corner turrets and pinnacles of one tower, built round the turned tower axis in the
/// world grid: the helmet is a tile cone (slabs on its steps), gilded ball and rod on top, four
/// pinnacles stand half way up against it and a slim turret rises on each gallery corner.
fn crown(w: &mut Grid, anchor: (f64, f64), (cu, cv, h): Tower) {
    let c = world_at(anchor, f64::from(cu) + 0.5, f64::from(cv) + 0.5);
    let base_r = f64::from(h) + 0.4;
    let span = f64::from(SPIRE_TOP - 2 - SPIRE_BASE);
    revolve(w, c, SPIRE_BASE, SPIRE_TOP - 2, &|y| {
        (base_r * (1.0 - (y - f64::from(SPIRE_BASE)) / span).powf(1.1)).max(0.9)
    });
    let (cx, cz) = (c.0.floor() as i32, c.1.floor() as i32);
    w.set(cx, SPIRE_TOP - 2, cz, b(GOLD_BLOCK));
    w.set(cx, SPIRE_TOP - 1, cz, b(LIGHTNING_ROD));
    let pin = f64::from(h) - 0.6;
    for (du, dv) in [(pin, 0.0), (-pin, 0.0), (0.0, pin), (0.0, -pin)] {
        let (px, pz) = world_at(anchor, f64::from(cu) + 0.5 + du, f64::from(cv) + 0.5 + dv);
        let (px, pz) = (px.floor() as i32, pz.floor() as i32);
        for y in 63..=65 {
            w.set(px, y, pz, b(STONE_BRICKS));
        }
        for y in 66..=69 {
            w.set(px, y, pz, Part::Joined(STONE_BRICK_WALL));
        }
        w.set(px, 70, pz, b(GOLD_BLOCK));
        w.set(px, 71, pz, b(LIGHTNING_ROD));
    }
    let k = f64::from(h);
    for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let t = world_at(
            anchor,
            f64::from(cu) + 0.5 + sx * k,
            f64::from(cv) + 0.5 + sz * k,
        );
        for (x, z, _) in disc(t.0, t.1, 1.4) {
            for y in 55..=60 {
                w.set(x, y, z, dark(x, y, z));
            }
        }
        revolve(w, t, 61, 64, &|y| 1.5 * (1.0 - (y - 61.0) / 3.0));
        let (tx, tz) = (t.0.floor() as i32, t.1.floor() as i32);
        // The small cone can be narrower than a cell at its tip: keep its axis solid up to the finial.
        for y in 61..=63 {
            if w.get(tx, y, tz).is_none() {
                w.set(tx, y, tz, dark(tx, y, tz));
            }
        }
        w.set(tx, 64, tz, Part::Joined(DEEPSLATE_TILE_WALL));
        w.set(tx, 65, tz, Part::Joined(DEEPSLATE_TILE_WALL));
        w.set(tx, 66, tz, b(GOLD_BLOCK));
    }
}

/// Height of the gable's top layer above nave cell column `v`.
fn gable_top(v: i32) -> i32 {
    let m = (f64::from(v) + 0.5 - NAVE_V).abs();
    (f64::from(NAVE_EAVE) + 1.0 + NAVE_RISE * (1.0 - m / 6.0)).floor() as i32
}

/// West gable between the towers: stepped triangle with finials, blind panels, a lancet window
/// and the gilded Madonna with her halo.
fn gable(g: &mut Grid) {
    for u in [WEST_U, WEST_U + 1] {
        for v in -7..=4 {
            let top = gable_top(v);
            column(g, u, v, 0, top, dark);
            if u == WEST_U && v % 2 == 0 {
                put(g, u, top + 1, v, Part::Joined(STONE_BRICK_WALL));
                put(g, u, top + 2, v, Part::Joined(STONE_BRICK_WALL));
                put(g, u, top + 3, v, b(GOLD_BLOCK));
            }
        }
    }
    for v0 in [-6, -2, 2] {
        for v in v0..v0 + 2 {
            for y in 35..=(gable_top(v) - 2).min(41) {
                clear(g, WEST_U, y, v);
                put(g, WEST_U + 1, y, v, b(POLISHED_ANDESITE));
            }
        }
    }
    for v in -6..=3 {
        for y in 38..=47 {
            if y > gable_top(v) {
                continue;
            }
            let (dv, dy) = (f64::from(v) + 0.5 - NAVE_V, f64::from(y) + 0.5 - 43.0);
            let r = dv.hypot(dy);
            if (2.4..=3.4).contains(&r) {
                put(g, WEST_U, y, v, b(GOLD_BLOCK));
            } else if r < 1.4 && dv.abs() < 1.1 {
                put(g, WEST_U, y, v, b(CALCITE));
            }
        }
    }
    for v in -3..=0 {
        for y in 12..=26 {
            clear(g, WEST_U, y, v);
            put(g, WEST_U + 1, y, v, b(TINTED_GLASS));
        }
    }
}

/// Buttresses, lancet windows and cornices on the aisles and nave, windows and string courses on
/// the tower shafts.
fn details(g: &mut Grid) {
    for (north, v_out, v_in) in [(true, -15, -14), (false, 12, 11)] {
        let step = if north { -1 } else { 1 };
        let back = if north { Dir::S } else { Dir::N };
        for u in -12i32..=25 {
            let k = (u + 7).rem_euclid(5);
            if k == 0 && u >= -7 && !(north && (7..=12).contains(&u)) {
                for y in 0..=16 {
                    put(g, u, y, v_out + step, wall(u, y, v_out + step));
                }
                put(g, u, 17, v_out + step, stair(STONE_BRICK_STAIRS, back));
            } else if !(north && (7..=12).contains(&u)) {
                put(g, u, 17, v_out + step, hung(STONE_BRICK_STAIRS, back));
            }
            let porch = north && (7..=12).contains(&u);
            if (k == 2 || k == 3) && (-10..=22).contains(&u) && !porch {
                for y in 6..=14 {
                    clear(g, u, y, v_out);
                    put(g, u, y, v_in, b(TINTED_GLASS));
                }
                // Pointed head: hung stairs narrow the opening at the top.
                put(
                    g,
                    u,
                    14,
                    v_out,
                    hung(STONE_BRICK_STAIRS, if k == 2 { Dir::W } else { Dir::E }),
                );
            }
        }
    }
    north_porch(g);
    chapel_windows(g);
    for (v_out, v_in) in [(-7, -6), (4, 3)] {
        for u in -10i32..=24 {
            let k = (u + 7).rem_euclid(5);
            if k == 2 || k == 3 {
                for y in 27..=31 {
                    clear(g, u, y, v_out);
                    put(g, u, y, v_in, b(TINTED_GLASS));
                }
            }
        }
    }
    for (cu, cv, h) in [TOWER_N, TOWER_S] {
        for (fu, fv) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let (tu, tv) = (-fv, fu);
            for (off, y0, y1) in [(0, 20, 27), (-2, 38, 45), (2, 38, 45)] {
                let (u, v) = (cu + h * fu + off * tu, cv + h * fv + off * tv);
                for y in y0..=y1 {
                    if !has(g, u + fu, y, v + fv) {
                        clear(g, u, y, v);
                        put(g, u - fu, y, v - fv, b(TINTED_GLASS));
                    }
                }
            }
            for y in [18, 36, 51] {
                for off in -h..=h {
                    let (u, v) = (cu + (h + 1) * fu + off * tu, cv + (h + 1) * fv + off * tv);
                    if !has(g, u, y, v) && has(g, u - fu, y, v - fv) {
                        put(
                            g,
                            u,
                            y,
                            v,
                            hung(
                                POLISHED_ANDESITE_STAIRS,
                                toward(f64::from(fu), f64::from(fv)),
                            ),
                        );
                    }
                }
            }
        }
    }
}

/// North portal: a two-deep gabled porch (u 8..11) with a pointed doorway.
fn north_porch(g: &mut Grid) {
    for u in 8..=11 {
        for v in [-17, -16] {
            for y in 0..=10 {
                put(g, u, y, v, wall(u, y, v));
            }
        }
    }
    // Gable: stairs step in over the porch, a ridge slab on top.
    for v in [-17, -16] {
        put(g, 8, 11, v, stair(STONE_BRICK_STAIRS, Dir::E));
        put(g, 11, 11, v, stair(STONE_BRICK_STAIRS, Dir::W));
        put(g, 9, 11, v, b(STONE_BRICKS));
        put(g, 10, 11, v, b(STONE_BRICKS));
        put(g, 9, 12, v, stair(STONE_BRICK_STAIRS, Dir::E));
        put(g, 10, 12, v, stair(STONE_BRICK_STAIRS, Dir::W));
    }
    // Doorway, two wide and eight tall, in the front face and the aisle wall behind it.
    for u in [9, 10] {
        for y in 1..=8 {
            for v in [-17, -16, -15] {
                clear(g, u, y, v);
            }
            put(g, u, y, -14, b(POLISHED_DEEPSLATE));
        }
        put(
            g,
            u,
            9,
            -17,
            hung(STONE_BRICK_STAIRS, if u == 9 { Dir::W } else { Dir::E }),
        );
    }
    for v in [-17, -16] {
        for y in 1..=8 {
            put(g, 8, y, v, b(POLISHED_ANDESITE));
            put(g, 11, y, v, b(POLISHED_ANDESITE));
        }
    }
    put(g, 10, 13, -17, b(GOLD_BLOCK));
}

/// Tall east-facing windows in the polygonal chapels and the presbytery.
fn chapel_windows(g: &mut Grid) {
    for v in [-12, -11, 8, 9] {
        for y in 6..=13 {
            clear(g, 29, y, v);
            put(g, 28, y, v, b(TINTED_GLASS));
        }
    }
    for v in [-2, -1] {
        for y in 8..=26 {
            clear(g, 35, y, v);
            put(g, 34, y, v, b(TINTED_GLASS));
        }
    }
}

/// Low south annex (the mapped OSM outline bulges out south of the aisle near the east end): a
/// plain stone box, 9 x 8 cells, 12 high under a ridged tile roof.
fn annex(g: &mut Grid) {
    for u in 15..=23 {
        for v in 12i32..=20 {
            let edge_v = (v - 16).abs();
            column(g, u, v, 0, 11, wall);
            let top = 12 + 4 - edge_v;
            column(g, u, v, 12, top - 1, tile);
            let p = if edge_v == 0 {
                b(DEEPSLATE_TILES)
            } else {
                stair(DEEPSLATE_TILE_STAIRS, if v < 16 { Dir::S } else { Dir::N })
            };
            put(g, u, top, v, p);
        }
    }
}

fn assemble() -> Grid {
    let mut g = Grid::default();
    body(&mut g);
    annex(&mut g);
    gable(&mut g);
    tower(&mut g, TOWER_N);
    tower(&mut g, TOWER_S);
    details(&mut g);
    g
}

pub fn build() -> PalettizedSchematic {
    let (mut t, anchor) = turn(&assemble(), BEARING, PIVOT);
    crown(&mut t, anchor, TOWER_N);
    crown(&mut t, anchor, TOWER_S);
    finish(&t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchor_height_and_reach_match_the_model() {
        let (mut t, (ax, az)) = turn(&assemble(), BEARING, PIVOT);
        crown(&mut t, (ax, az), TOWER_N);
        crown(&mut t, (ax, az), TOWER_S);
        assert_eq!((ax, az), (ANCHOR_X, ANCHOR_Z));
        assert_eq!(t.cells.keys().map(|k| k.1).max().unwrap() + 1, HEIGHT);
        let reach = t
            .cells
            .keys()
            .map(|&(x, _, z)| (f64::from(x) - ax).abs().max((f64::from(z) - az).abs()))
            .fold(0.0, f64::max);
        assert!(reach <= f64::from(REACH_M), "reach {reach}");
    }
}
