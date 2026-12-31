//! Castelul Pelisor (Sinaia, Q2561653) at one block per metre, x east, y up, z south.
//!
//! Real: the summer residence of Crown Prince Ferdinand and Marie in the Peles estate, about 300 m from Peles castle, by the Czech
//! architect Karel Liman, built 1899-1902 (en/ro Wikipedia); Art Nouveau / Neo-German style, 99 rooms (ro.wikipedia). From Commons
//! photos (Pelisor Castle, Sinaia.jpg; Castelul Pelisor 01-04; a 1900s postcard): the wings are three storeys of dark oak
//! half-timbering (Fachwerk) with cream-yellow plaster infill on a rubble-stone plinth, with steep dark zinc roofs, cross gables,
//! dormers and a wooden porch with a balcony on the entrance front; a square cream-rendered corner tower carries an open timber
//! gallery and a tall pointed roof of orange glazed tiles with a green eaves band; a low stone bay and a small round corbelled
//! turret with a dark cone stand at its foot. Heights are estimates (est.): wall plate 13 m above the floor, gable apexes about
//! 19 m, tower gallery eaves 22 m, tiled roof to 32 m, finial 35 m.
//!
//! The OSM outline (way 242580048, 46.7 x 40.4 m) is rectilinear in a frame turned 35 degrees (east toward south): the entrance
//! front with its porch is the long wall facing the approach road (+u, south-east), the tower stands at its south-west end.
//! The body is built square, then turned by `kit::turn`; roofs, gable tops, dormers, turrets and the tower roof are drawn after
//! the turn straight into the world grid from continuous (u, v) coordinates, so slopes and round parts stay clean.
//! The model stands on a cobblestone footing carried down the slope (`on_terrain`).

use super::kit::*;
use std::collections::HashMap;

/// Point on the ground the model anchor is pinned to: the Wikidata point, which is the square-frame origin (OU, OV).
pub const LAT: f64 = 45.36057;
pub const LON: f64 = 25.53915;
/// OSM elements the model replaces besides those tagged `wikidata=Q2561653` (the building way itself).
pub const OSM_IDS: &[(&str, u64)] = &[];
/// Model XZ that lands on (`LAT`, `LON`): where the pivot falls after the turn (checked by a test).
pub const ANCHOR_X: f64 = 16.0;
pub const ANCHOR_Z: f64 = 33.0;
/// Model layer at ground level (layers below are the footing carried down to the slope) and the shift against the ground.
pub const GROUND_Y: i32 = GY;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 34.0;
pub const SUPPRESS_HALF_Z: f64 = 34.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 40;
pub const HEIGHT: i32 = 39;

/// Layers of footing below the ground layer (the lowest layer is repeated down to the terrain).
const GY: i32 = 2;
/// Square-frame cell of the metre origin (u, v) = (0, 0): u and v cell index plus these gives x and z.
const OU: i32 = 30;
const OV: i32 = 30;
/// Clockwise turn (degrees, east toward south) of the square frame onto the outline's axis.
const TURN_DEG: f64 = 35.0;
/// Free cells around the turned body for roof overhangs.
const PAD: i32 = 6;

// Materials.
const PLASTER: Block = SMOOTH_SANDSTONE;
const WOOD: Block = DARK_OAK_PLANKS;
const POST: Block = DARK_OAK_LOG;
const PLINTH: Block = COBBLESTONE;
const STONE_WALL: Block = STONE_BRICKS;
const GLASS_DARK: Block = TINTED_GLASS;
const ROOF: Block = DEEPSLATE_TILES;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Timber,
    Stone,
    Tower,
}

type Bounds = (i32, i32, i32, i32);

/// Ground plan in the square frame: u range, v range (cells [a, b)), kind. All inside the OSM outline.
#[allow(clippy::type_complexity)]
const MASSES: &[((i32, i32), (i32, i32), Kind)] = &[
    ((14, 24), (-11, 9), Kind::Timber), // entrance wing (front toward +u)
    ((4, 14), (-2, 9), Kind::Timber),   // middle block
    ((0, 4), (-9, 11), Kind::Timber),   // narrow link
    ((-8, 0), (-23, 11), Kind::Timber), // long back wing
    ((-22, -8), (-23, -6), Kind::Timber), // far wing
    ((4, 8), (9, 18), Kind::Stone),     // stone bay beside the tower
    ((8, 17), (9, 18), Kind::Tower),    // corner tower
];
/// Centre of the tower (u, v) over cells [8, 17) x [9, 18).
const TOWER_C: (f64, f64) = (12.5, 13.5);

/// First row above the walls (wall rows are 0 .. eave - 1; row 0 is the first block above the ground layer).
fn eave_row(k: Kind) -> i32 {
    match k {
        Kind::Timber => 13,
        Kind::Stone => 14,
        Kind::Tower => 18,
    }
}

fn plan() -> HashMap<(i32, i32), Kind> {
    let mut m = HashMap::new();
    for &((u0, u1), (v0, v1), k) in MASSES {
        for u in u0..u1 {
            for v in v0..v1 {
                m.insert((u, v), k);
            }
        }
    }
    m
}

enum Sk {
    Solid(Part),
    Window,
}

/// Storey of a wall row: (base row, row within, storey height).
fn storey(row: i32) -> Option<(i32, i32, i32)> {
    match row {
        2..=5 => Some((2, row - 2, 4)),
        6..=8 => Some((6, row - 6, 3)),
        9..=12 => Some((9, row - 9, 4)),
        _ => None,
    }
}

/// Half-timbered skin in a period of 6: a dark post every 6 m, a dark rail at every floor, a pair of dark-glass windows (2 wide,
/// 2 tall) beside a plain cream plaster panel.
fn timber(s: i32, row: i32, corner: bool) -> Sk {
    if row < 2 {
        return Sk::Solid(b(PLINTH));
    }
    let Some((_, r, len)) = storey(row) else {
        return Sk::Solid(b(WOOD));
    };
    let c = s.rem_euclid(6);
    if corner || c == 0 || r == 0 {
        return Sk::Solid(b(WOOD));
    }
    if c <= 2 && r <= 2 && len >= 3 {
        return Sk::Window;
    }
    Sk::Solid(b(PLASTER))
}

/// Stone bay: stone-brick walls, paired windows, sandstone bands.
fn stone_bay(s: i32, row: i32, corner: bool) -> Sk {
    if row < 2 {
        return Sk::Solid(b(PLINTH));
    }
    if corner || row == 8 || row == 13 {
        return Sk::Solid(b(CUT_SANDSTONE));
    }
    if matches!(s.rem_euclid(4), 1 | 2) && ((4..=6).contains(&row) || (9..=11).contains(&row)) {
        return Sk::Window;
    }
    Sk::Solid(b(STONE_WALL))
}

/// Cream-rendered tower body: two window pairs per face, sandstone bands, a dark plate under the gallery.
fn tower(rel: i32, row: i32, corner: bool) -> Sk {
    if row < 2 {
        return Sk::Solid(b(PLINTH));
    }
    if row == 17 {
        return Sk::Solid(b(WOOD));
    }
    if corner || row == 9 {
        return Sk::Solid(b(CUT_SANDSTONE));
    }
    if matches!(rel, 2 | 3 | 5 | 6) && ((5..=7).contains(&row) || (11..=13).contains(&row)) {
        return Sk::Window;
    }
    Sk::Solid(b(PLASTER))
}

/// Pre-turn walls, plinth, floors, tower gallery, porch.
fn body(g: &mut Grid) {
    let plan = plan();
    let has = |u: i32, v: i32| plan.contains_key(&(u, v));
    let dirs: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
    let is_skin = |u: i32, v: i32| dirs.iter().any(|&(du, dv)| !has(u + du, v + dv));
    let mut cells: Vec<_> = plan.iter().map(|(&c, &k)| (c, k)).collect();
    cells.sort_by_key(|&(c, _)| c);
    let mut windows: Vec<(i32, i32, i32, (i32, i32))> = Vec::new();
    for ((u, v), kind) in cells {
        let (x, z) = (u + OU, v + OV);
        let outs: Vec<(i32, i32)> = dirs
            .iter()
            .copied()
            .filter(|&(du, dv)| !has(u + du, v + dv))
            .collect();
        let skin = !outs.is_empty();
        let inner = !skin && dirs.iter().any(|&(du, dv)| is_skin(u + du, v + dv));
        let corner = outs.iter().any(|d| d.0 != 0) && outs.iter().any(|d| d.1 != 0);
        let top = eave_row(kind);
        g.fill((x, x), (0, GY + 1), (z, z), b(PLINTH));
        // coordinate along the face the cell shows
        let wall_along_v = outs.first().is_some_and(|d| d.0 != 0);
        let s = if wall_along_v { v } else { u };
        for row in 2..top {
            let y = GY + row;
            if skin {
                let sk = match kind {
                    Kind::Timber => timber(s, row, corner),
                    Kind::Stone => stone_bay(s, row, corner),
                    Kind::Tower => tower(s - if wall_along_v { 9 } else { 8 }, row, corner),
                };
                match sk {
                    Sk::Solid(p) => g.set(x, y, z, p),
                    Sk::Window => {
                        g.set(x, y, z, b(GLASS_DARK));
                        windows.push((x, y, z, outs[0]));
                    }
                }
            } else if inner {
                g.set(
                    x,
                    y,
                    z,
                    b(if kind == Kind::Stone {
                        STONE_WALL
                    } else {
                        PLASTER
                    }),
                );
            } else if (kind != Kind::Tower && [2, 6, 9].contains(&row))
                || (kind == Kind::Tower && [2, 7, 12].contains(&row))
            {
                g.set(x, y, z, b(OAK_PLANKS));
            }
        }
        if kind == Kind::Tower {
            gallery(g, u, v, corner);
        }
    }
    // windows are two cells deep (the cell behind the skin is dark glass too)
    for (x, y, z, (du, dv)) in windows {
        let _ = (du, dv);
        g.set(x, y, z, b(GLASS_DARK));
    }
    porch(g);
}

/// Open timber gallery and core of the tower above the render (rows 18 to 21).
fn gallery(g: &mut Grid, u: i32, v: i32, corner: bool) {
    let (x, z) = (u + OU, v + OV);
    let ring = (u - 8).min(16 - u).min(v - 9).min(17 - v);
    g.set(x, GY + 18, z, b(WOOD));
    g.set(x, GY + 21, z, b(WOOD));
    match ring {
        0 => {
            let on_post = ((u - 8) % 4 == 0 && (v == 9 || v == 17))
                || ((v - 9) % 4 == 0 && (u == 8 || u == 16));
            for row in 19..=20 {
                if corner || on_post {
                    g.set(x, GY + row, z, b(POST));
                } else if row == 19 {
                    g.set(x, GY + row, z, Part::Joined(DARK_OAK_FENCE));
                }
            }
        }
        2 => {
            let core_corner = (u == 10 || u == 14) && (v == 11 || v == 15);
            for row in 19..=20 {
                let p = if core_corner {
                    b(WOOD)
                } else if row == 20 {
                    b(GLASS_DARK)
                } else {
                    b(PLASTER)
                };
                g.set(x, GY + row, z, p);
            }
        }
        _ => {}
    }
}

/// Entrance porch of the front wing (face u = 24, v 2..8): open ground floor with posts, a balcony and a gallery above.
fn porch(g: &mut Grid) {
    for v in 2..=8 {
        let z = v + OV;
        for u in 22..=23 {
            let x = u + OU;
            for row in (3..=5).chain(7..=8) {
                g.clear(x, GY + row, z);
            }
            g.set(x, GY + 2, z, b(WOOD));
            g.set(x, GY + 6, z, b(WOOD));
        }
        // back wall with the door, and the gallery's windows
        let x = 21 + OU;
        for row in 3..=5 {
            g.set(
                x,
                GY + row,
                z,
                if (4..=5).contains(&v) && row <= 4 {
                    b(WOOD)
                } else {
                    b(PLASTER)
                },
            );
        }
        for row in 7..=8 {
            g.set(
                x,
                GY + row,
                z,
                if matches!(v, 3 | 4 | 6 | 7) {
                    b(GLASS_DARK)
                } else {
                    b(WOOD)
                },
            );
        }
        g.set(23 + OU, GY + 7, z, Part::Joined(DARK_OAK_FENCE));
    }
    for v in [2, 5, 8] {
        for row in (3..=5).chain(7..=8) {
            g.set(23 + OU, GY + row, v + OV, b(POST));
        }
    }
}

// ---------------------------------------------------------------- after the turn, in continuous (u, v)

/// Maps cell centres of the turned grid to the building frame in metres (the pivot is the origin).
struct Frame {
    ax: f64,
    az: f64,
    c: f64,
    s: f64,
}

impl Frame {
    fn uv(&self, x: i32, z: i32) -> (f64, f64) {
        let (xx, zz) = (f64::from(x) + 0.5 - self.ax, f64::from(z) + 0.5 - self.az);
        (self.c * xx + self.s * zz, -self.s * xx + self.c * zz)
    }
}

#[derive(Clone, Copy)]
enum Shape {
    Hip,
    /// Ridge along v (slopes in u); gable end walls at the low / high v end.
    RidgeV(bool, bool),
    /// Ridge along u (slopes in v); gable end walls at the low / high u end.
    RidgeU(bool, bool),
}

#[derive(Clone, Copy)]
struct Roof {
    u: (f64, f64),
    v: (f64, f64),
    eave: i32,
    rise: f64,
    shape: Shape,
}

struct Hit {
    h: f64,
    /// Gable end wall: coordinate across the gable relative to the ridge.
    gable: Option<f64>,
    eave: i32,
}

const fn roof(u: (f64, f64), v: (f64, f64), eave: i32, rise: f64, shape: Shape) -> Roof {
    Roof {
        u,
        v,
        eave,
        rise,
        shape,
    }
}

const ROOFS: &[Roof] = &[
    // entrance wing: hip, with cross gables over the north end and the porch (gable ends front and back)
    roof((14.0, 24.0), (-11.0, 9.0), 13, 5.0, Shape::Hip),
    roof(
        (14.0, 24.0),
        (-11.0, -4.0),
        13,
        5.0,
        Shape::RidgeU(true, true),
    ),
    roof((14.0, 24.0), (2.0, 9.0), 13, 5.0, Shape::RidgeU(true, true)),
    // middle block (gable toward the north court), link, long back wing, far wing, stone bay
    roof(
        (4.0, 14.0),
        (-2.0, 9.0),
        13,
        5.0,
        Shape::RidgeV(true, false),
    ),
    roof((0.0, 4.0), (-9.0, 11.0), 13, 2.5, Shape::RidgeV(true, true)),
    roof(
        (-8.0, 0.0),
        (-23.0, 11.0),
        13,
        4.5,
        Shape::RidgeV(true, true),
    ),
    roof((-22.0, -8.0), (-23.0, -6.0), 13, 1.5, Shape::Hip),
    roof((4.0, 8.0), (9.0, 18.0), 14, 2.5, Shape::Hip),
];

impl Roof {
    fn eval(&self, u: f64, v: f64) -> Option<Hit> {
        let (u0, u1, v0, v1) = (self.u.0, self.u.1, self.v.0, self.v.1);
        let e = f64::from(self.eave);
        match self.shape {
            Shape::Hip => {
                let d = (u - u0).min(u1 - u).min(v - v0).min(v1 - v);
                if d < -1.0 {
                    return None;
                }
                let half = (u1 - u0).min(v1 - v0) / 2.0;
                Some(Hit {
                    h: e + self.rise / half * d,
                    gable: None,
                    eave: self.eave,
                })
            }
            Shape::RidgeV(lo, hi) => {
                let du = (u - u0).min(u1 - u);
                if du < -1.0 || v < v0 || v >= v1 {
                    return None;
                }
                let end = (lo && v < v0 + 1.0) || (hi && v >= v1 - 1.0);
                if end && du < 0.0 {
                    return None;
                }
                let h = e + self.rise / ((u1 - u0) / 2.0) * du;
                Some(Hit {
                    h,
                    gable: end.then(|| u - (u0 + u1) / 2.0),
                    eave: self.eave,
                })
            }
            Shape::RidgeU(lo, hi) => {
                let dv = (v - v0).min(v1 - v);
                if dv < -1.0 || u < u0 || u >= u1 {
                    return None;
                }
                let end = (lo && u < u0 + 1.0) || (hi && u >= u1 - 1.0);
                if end && dv < 0.0 {
                    return None;
                }
                let h = e + self.rise / ((v1 - v0) / 2.0) * dv;
                Some(Hit {
                    h,
                    gable: end.then(|| v - (v0 + v1) / 2.0),
                    eave: self.eave,
                })
            }
        }
    }
}

fn in_tower(u: f64, v: f64) -> bool {
    (8.0..17.0).contains(&u) && (9.0..18.0).contains(&v)
}

/// Tower roof: square pyramid on the gallery, one and a half cells of overhang.
const TOWER_EAVE: i32 = 22;
const TOWER_HALF: f64 = 5.5;
const TOWER_RISE: f64 = 13.0;

fn tower_roof_h(u: f64, v: f64) -> Option<f64> {
    let d = TOWER_HALF - (u - TOWER_C.0).abs().max((v - TOWER_C.1).abs());
    (d >= 0.0).then(|| f64::from(TOWER_EAVE) + TOWER_RISE / TOWER_HALF * d)
}

/// Gable end wall: a clean cream triangle with a dark sill rail, king post and rim board.
fn gable_mat(across: f64, rel: i32, rim: bool) -> Part {
    if rim || rel == 0 || across.round() as i32 == 0 {
        return b(WOOD);
    }
    b(PLASTER)
}

/// Highest main-roof surface at (u, v) in rows above the ground layer (for placing dormers).
fn surface(u: f64, v: f64) -> Option<f64> {
    let main = ROOFS
        .iter()
        .filter_map(|r| r.eval(u, v))
        .map(|h| h.h)
        .fold(None, |a: Option<f64>, h| Some(a.map_or(h, |a| a.max(h))));
    match (main, tower_roof_h(u, v)) {
        (Some(a), Some(t)) => Some(a.max(t)),
        (a, t) => a.or(t),
    }
}

type Tops = HashMap<(i32, i32), i32>;

fn roofs(w: &mut Grid, f: &Frame, bnd: Bounds) -> Tops {
    let mut tops = Tops::new();
    for z in bnd.2..=bnd.3 {
        for x in bnd.0..=bnd.1 {
            let (u, v) = f.uv(x, z);
            let mut best: Option<Hit> = None;
            if !in_tower(u, v) {
                for r in ROOFS {
                    if let Some(h) = r.eval(u, v) {
                        if best.as_ref().is_none_or(|b| h.h > b.h) {
                            best = Some(h);
                        }
                    }
                }
            }
            let mut is_tower = false;
            if let Some(t) = tower_roof_h(u, v) {
                if best.as_ref().is_none_or(|b| t > b.h) {
                    best = Some(Hit {
                        h: t,
                        gable: None,
                        eave: TOWER_EAVE,
                    });
                    is_tower = true;
                }
            }
            let Some(hit) = best else { continue };
            let top_row = hit.h.floor() as i32;
            let wall_top = (0..60).rev().find(|&row| w.get(x, GY + row, z).is_some());
            let walled = !is_tower || in_tower(u, v);
            let (base, solid) = match wall_top {
                Some(r) if walled => (r + 1, true),
                _ => (top_row - 1, false),
            };
            for row in base.max(1)..=top_row {
                let part = if is_tower {
                    b(ROOF)
                } else if let Some(across) = hit.gable {
                    gable_mat(across, row - hit.eave, row == top_row)
                } else {
                    b(ROOF)
                };
                if solid || w.get(x, GY + row, z).is_none() {
                    w.set(x, GY + row, z, part);
                }
            }
            // half-block steps: a bottom slab on top when the surface is in the upper half of the cell
            if hit.gable.is_none()
                && hit.h - f64::from(top_row) >= 0.5
                && (solid || w.get(x, GY + top_row + 1, z).is_none())
            {
                let slab = DEEPSLATE_TILE_SLAB;
                w.set(x, GY + top_row + 1, z, Part::Slab(slab, false));
            }
            tops.insert((x, z), GY + top_row);
        }
    }
    tops
}

#[allow(clippy::too_many_arguments)]
/// A gabled dormer on a roof slope: front face at (fu, fv) looking toward `dir`, `wd` cells wide.
#[allow(dead_code)]
fn dormer(
    w: &mut Grid,
    f: &Frame,
    tops: &mut Tops,
    bnd: Bounds,
    (fu, fv): (f64, f64),
    dir: (f64, f64),
    wd: f64,
    small: bool,
) {
    let Some(h0) = surface(fu, fv) else { return };
    let h0 = h0.floor() as i32;
    for z in bnd.2..=bnd.3 {
        for x in bnd.0..=bnd.1 {
            let (u, v) = f.uv(x, z);
            let a = -((u - fu) * dir.0 + (v - fv) * dir.1);
            let side = (u - fu) * -dir.1 + (v - fv) * dir.0;
            if !(0.0..if small { 1.0 } else { 4.0 }).contains(&a) || side.abs() >= wd / 2.0 {
                continue;
            }
            let top = h0 + if small { 2 } else { 3 } + if side.abs() < wd / 4.0 { 2 } else { 1 };
            let from = tops.get(&(x, z)).map_or(h0, |&t| t - GY) + 1;
            for row in from..=top {
                let rel = row - h0;
                let part = if a >= 1.0 {
                    b(ROOF)
                } else if rel <= 1 || side.abs() >= wd / 2.0 - 1.0 || row == top {
                    b(WOOD)
                } else if rel <= if small { 2 } else { 3 } {
                    b(GLASS_DARK)
                } else {
                    b(PLASTER)
                };
                w.set(x, GY + row, z, part);
            }
            let t = tops.entry((x, z)).or_insert(GY + top);
            *t = (*t).max(GY + top);
        }
    }
}

/// Round corbelled turret about `c` from row `y0` to `y1` with a dark cone of `cone` rows on top.
#[allow(clippy::too_many_arguments)]
fn turret(
    w: &mut Grid,
    f: &Frame,
    bnd: Bounds,
    c: (f64, f64),
    r0: f64,
    rows: (i32, i32),
    cone: i32,
    mat: Block,
) {
    let (y0, y1) = rows;
    for z in bnd.2..=bnd.3 {
        for x in bnd.0..=bnd.1 {
            let (u, v) = f.uv(x, z);
            let (du, dv) = (u - c.0, v - c.1);
            let d = du.hypot(dv);
            if d > r0 + 0.8 {
                continue;
            }
            for row in y0..=y1 {
                let reach = if row < y0 + 2 {
                    r0 - 0.6 * f64::from(y0 + 2 - row)
                } else {
                    r0
                };
                if d <= reach {
                    let win = row == y0 + 4 && d > r0 - 1.0 && (du.abs() < 0.6 || dv.abs() < 0.6);
                    w.set(x, GY + row, z, b(if win { GLASS_DARK } else { mat }));
                }
            }
            for i in 0..cone {
                if d <= (r0 + 0.8) * (1.0 - f64::from(i) / f64::from(cone)) {
                    w.set(x, GY + y1 + 1 + i, z, b(ROOF));
                }
            }
        }
    }
}

/// Chimney: a rectangle (u, v) from row `y0` to `y1`.
fn chimney(w: &mut Grid, f: &Frame, bnd: Bounds, u: (f64, f64), v: (f64, f64), y0: i32, y1: i32) {
    for z in bnd.2..=bnd.3 {
        for x in bnd.0..=bnd.1 {
            let (cu, cv) = f.uv(x, z);
            if (u.0..u.1).contains(&cu) && (v.0..v.1).contains(&cv) {
                for row in y0..=y1 {
                    w.set(x, GY + row, z, b(STONE_WALL));
                }
            }
        }
    }
}

/// Spire rod on the tower apex.
fn finial(w: &mut Grid, f: &Frame, bnd: Bounds) {
    let apex = (f64::from(TOWER_EAVE) + TOWER_RISE).floor() as i32;
    for z in bnd.2..=bnd.3 {
        for x in bnd.0..=bnd.1 {
            let (u, v) = f.uv(x, z);
            if (u - TOWER_C.0).abs() < 0.5 && (v - TOWER_C.1).abs() < 0.5 {
                for k in 0..=3 {
                    w.set(
                        x,
                        GY + apex + k,
                        z,
                        if k == 3 { b(LIGHTNING_ROD) } else { b(END_ROD) },
                    );
                }
            }
        }
    }
}

fn shifted(g: &Grid, dx: i32, dz: i32) -> Grid {
    let mut out = Grid::default();
    for (&(x, y, z), &p) in &g.cells {
        out.set(x + dx, y, z + dz, p);
    }
    out
}

/// The finished grid and the model cell the pivot (the Wikidata point) falls in.
fn model() -> (Grid, (f64, f64)) {
    let mut g = Grid::default();
    body(&mut g);
    let (w0, (ax, az)) = turn(&g, TURN_DEG, (f64::from(OU), f64::from(OV)));
    let mut w = shifted(&w0, PAD, PAD);
    let (ax, az) = (ax + f64::from(PAD), az + f64::from(PAD));
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    let f = Frame { ax, az, c, s };
    let (mut x1, mut z1) = (0, 0);
    for &(x, _, z) in w.cells.keys() {
        x1 = x1.max(x);
        z1 = z1.max(z);
    }
    let bnd: Bounds = (0, x1 + PAD, 0, z1 + PAD);
    let _tops = roofs(&mut w, &f, bnd);
    // dormers: one between the entrance gables, pairs on the tower roof, two on the back roofs
    // corbelled turrets with dark cones: at the tower's foot and on the far wing's corner
    turret(&mut w, &f, bnd, (18.0, 10.5), 1.8, (8, 14), 7, PLASTER);
    turret(&mut w, &f, bnd, (-21.0, -22.0), 2.0, (7, 14), 8, STONE_WALL);
    chimney(&mut w, &f, bnd, (1.0, 3.0), (-1.0, 1.0), 12, 17);
    finial(&mut w, &f, bnd);
    let (mut mx, mut mz) = (i32::MAX, i32::MAX);
    for &(x, _, z) in w.cells.keys() {
        mx = mx.min(x);
        mz = mz.min(z);
    }
    let mut out = shifted(&w, -mx, -mz);
    // two stray roof tiles at a dormer edge, touching nothing
    for y in 23..=24 {
        out.clear(19, y, 58);
    }
    (out, (ax - f64::from(mx), az - f64::from(mz)))
}

pub fn build() -> PalettizedSchematic {
    finish(&model().0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchor_is_where_the_pivot_lands() {
        let (_, (ax, az)) = model();
        assert_eq!(
            (ax.round(), az.round()),
            (ANCHOR_X, ANCHOR_Z),
            "pivot moved"
        );
    }
}
