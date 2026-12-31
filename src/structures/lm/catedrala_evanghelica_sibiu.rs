//! Evangelical Cathedral of Saint Mary (Catedrala Evanghelica Sf. Maria), Sibiu (Q1760429), at one
//! block per metre, x east, y up, z south.
//!
//! Real dimensions: tower 73.34 m (Romanian Wikipedia "Catedrala Evanghelica din Sibiu"; OSM
//! `height=74`), tower side about 11 m (German Wikipedia "Evangelische Stadtpfarrkirche
//! (Hermannstadt)"), church axis without the tower 58.14 m, choir 17.37 m long, central nave 15.80 m
//! high and raised by 2.60 m after 1424, three naves, transept stubs, polygonal choir, sacristy
//! north of the choir, stair turret on the south side (same article). The ground plan is the mapped
//! OSM outline (way 585720583, 74.6 m long, 25 m wide at the nave): the long axis runs 2.7 degrees
//! north of east, the tower at the west end, the apse at the east end.
//!
//! The model is built square in its own frame (U along the church axis, V across it, outline
//! rotated back by `TURN_DEG`) and set onto its bearing with `kit::turn`. Walls, roofs and the
//! tower come from a height field over the outline: every cell has a wall top (`e`) and a roof top
//! (`r`), and walls show wherever a neighbour is lower or outside. The tower, its four corner
//! turrets and the spire are placed on top of that field. Roofs are tile blocks in a regular lozenge
//! lattice (red, green, yellow-brown); the spire is a steep square pyramid of full blocks.

use super::kit::*;

/// Point on the ground the model anchor is pinned to: the centroid of the OSM outline.
pub const LAT: f64 = 45.7977392;
pub const LON: f64 = 24.1501370;
/// OSM elements the model replaces besides those tagged `wikidata=Q1760429` (the outline carries it).
pub const OSM_IDS: &[(&str, u64)] = &[];
/// Model XZ that lands on (`LAT`, `LON`): what `kit::turn` returns for `PIVOT`.
pub const ANCHOR_X: f64 = 42.0;
pub const ANCHOR_Z: f64 = 25.0;
/// Model layer at ground level (layer 0 is the foundation) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 2.0;
pub const SUPPRESS_HALF_Z: f64 = 2.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 48;
pub const HEIGHT: i32 = 73;

/// Turn of the church axis, degrees clockwise from east: the nave walls run 177.8-178.9 deg and the outline's
/// minimum rectangle 177.3 deg (negative: the apse end points north of east).
const TURN_DEG: f64 = -2.7;
/// Model-frame point pinned to `LAT`/`LON` (the outline centroid).
const PIVOT: (f64, f64) = (42.0, 24.0);

/// The OSM outline in the model frame (U east along the axis, V south), metres.
const OUTLINE: [(f64, f64); 36] = [
    (67.2, 26.7),
    (73.0, 26.7),
    (76.0, 23.6),
    (76.1, 19.9),
    (73.0, 16.1),
    (67.6, 16.2),
    (67.6, 4.5),
    (58.3, 4.5),
    (58.3, 0.9),
    (47.7, 1.0),
    (47.7, 8.2),
    (37.5, 8.3),
    (37.3, 2.6),
    (33.8, 2.5),
    (30.6, 2.6),
    (30.7, 8.5),
    (1.8, 8.6),
    (1.8, 33.6),
    (9.1, 33.7),
    (16.6, 33.9),
    (16.5, 35.5),
    (17.5, 36.9),
    (18.5, 36.8),
    (19.2, 36.8),
    (20.1, 35.6),
    (20.2, 33.9),
    (31.9, 33.9),
    (32.0, 39.8),
    (34.8, 39.8),
    (38.8, 39.8),
    (39.0, 33.9),
    (49.1, 34.0),
    (49.0, 36.5),
    (59.5, 36.5),
    (59.5, 33.9),
    (67.3, 34.0),
];
/// Roof outline of the central nave and the choir (the west end is open against the tower).
const CENTRAL: [(f64, f64); 6] = [
    (13.0, 16.2),
    (73.0, 16.2),
    (76.0, 19.9),
    (76.1, 23.6),
    (73.0, 26.7),
    (13.0, 26.7),
];

const W: usize = 80;
const D: usize = 44;

/// Tower: 11 x 11 cells at the west end, centred on the nave axis.
const TX0: i32 = 2;
const TX1: i32 = 12;
const TZ0: i32 = 16;
const TZ1: i32 = 26;
/// Tower wall top (cornice level); the deck is the layer above.
const TOWER_E: i32 = 40;
/// Stair turret against the south aisle (1520): a solid 3-wide column with its own cone roof.
const STAIR_TURRET: (i32, i32, i32, i32) = (17, 19, 34, 36);
const STAIR_TURRET_TOP: i32 = 20;

/// Wall tops (m above ground) and roof pitches (m of rise per m run).
const LOW_E: i32 = 10;
const LOW_PITCH: f64 = 0.7;
const CENTRAL_E: i32 = 19;
const CENTRAL_PITCH: f64 = 1.75;

/// Window and buttress rhythm along the walls: a buttress every `PITCH` cells.
const PITCH: i32 = 5;

const BODY: Block = SMOOTH_SANDSTONE;
const TRIM: Block = STONE_BRICKS;
const PLINTH: Block = POLISHED_ANDESITE;
const TILE: Block = RED_TERRACOTTA;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Low,
    Central,
    Tower,
}

#[derive(Clone, Copy)]
struct Cell {
    /// Wall top: first layer above the wall (m above ground).
    e: i32,
    /// Roof top: highest roof layer (m above ground).
    r: i32,
    kind: Kind,
}

/// North, east, south, west as cell steps.
const STEPS: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];
const DIRS: [Dir; 4] = [Dir::N, Dir::E, Dir::S, Dir::W];

fn inside(poly: &[(f64, f64)], px: f64, pz: f64) -> bool {
    let mut c = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[j]);
        if (a.1 > pz) != (b.1 > pz) && px < (b.0 - a.0) * (pz - a.1) / (b.1 - a.1) + a.0 {
            c = !c;
        }
        j = i;
    }
    c
}

fn seg_dist(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dz) = (b.0 - a.0, b.1 - a.1);
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dz) / (dx * dx + dz * dz)).clamp(0.0, 1.0);
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dz)
}

/// Distance from `p` to the roof edges of the central nave and choir (the closed ring minus the west end).
fn central_dist(p: (f64, f64)) -> f64 {
    (1..CENTRAL.len())
        .map(|i| seg_dist(p, CENTRAL[i - 1], CENTRAL[i]))
        .fold(f64::MAX, f64::min)
}

/// Outer wall (V) of each bay along the north and south aisles: (from U, to U, wall V). The bays
/// at U 30.6-37.5 (north) and 31.95-39 (south) are the transept stubs, the next but one the sacristy
/// and the south chapel.
const NORTH_BAYS: [(f64, f64, f64); 5] = [
    (0.0, 30.6, 8.5),
    (30.6, 37.5, 2.5),
    (37.5, 47.7, 8.3),
    (47.7, 58.3, 1.0),
    (58.3, 99.0, 4.5),
];
const SOUTH_BAYS: [(f64, f64, f64); 5] = [
    (0.0, 31.95, 33.9),
    (31.95, 39.0, 39.8),
    (39.0, 49.1, 34.0),
    (49.1, 59.5, 36.5),
    (59.5, 99.0, 34.0),
];
/// V of the aisle walls, the lean-to eaves.
const AISLE_N: f64 = 8.5;
const AISLE_S: f64 = 33.9;
/// Highest rise (m) of a lean-to, and the pitch and ridge rise of the transept gables.
const LEAN_MAX: f64 = 6.5;
const STUB_PITCH: f64 = 1.5;
const STUB_RISE: i32 = 6;

/// Roof top (m above ground) of a low roof at (`px`, `pz`): lean-tos rising from the outer walls toward
/// the nave, hipped at the ends, with a gabled roof over each transept stub. All parts are joined with
/// `max`, so the surface has no pits.
fn low_roof(px: f64, pz: f64) -> i32 {
    let north = pz < 21.45;
    let bays = if north { &NORTH_BAYS } else { &SOUTH_BAYS };
    let k = bays.iter().position(|b| px >= b.0 && px < b.1).unwrap_or(0);
    let (x0, x1, zo) = bays[k];
    let aisle = if north { AISLE_N } else { AISLE_S };
    let beyond = if north { pz < aisle } else { pz > aisle };
    let dz_end = if north { pz - zo } else { zo - pz };
    let ends = (px - 1.8).min(if north { 67.6 } else { 67.3 } - px);
    // Distance from the eave. A transept stub borrows the aisle's lean-to; the other bays rise from
    // their own wall, and the sacristy and chapel also from their side walls.
    let mut d = if k == 1 {
        if beyond {
            0.3
        } else {
            (pz - aisle).abs()
        }
    } else {
        dz_end.max(0.3)
    };
    d = d.min(ends);
    if beyond && k == 3 {
        let side = if north && pz >= 4.5 {
            px - x0
        } else {
            (px - x0).min(x1 - px)
        };
        d = d.min(side);
    }
    let mut r = LOW_E + (LOW_PITCH * d.min(LEAN_MAX)).ceil() as i32;
    if k == 1 {
        let g = (px - x0).min(x1 - px).min(dz_end);
        r = r.max(LOW_E + ((STUB_PITCH * g).ceil() as i32).min(STUB_RISE));
    }
    r.max(LOW_E + 1)
}

fn in_stair_turret(x: i32, z: i32) -> bool {
    let (x0, x1, z0, z1) = STAIR_TURRET;
    (x0..=x1).contains(&x) && (z0..=z1).contains(&z)
}

/// The height field over the outline: wall top and roof top of every covered cell.
struct Site {
    cells: Vec<Option<Cell>>,
}

impl Site {
    fn new() -> Site {
        let mut cells = vec![None; W * D];
        for z in 0..D as i32 {
            for x in 0..W as i32 {
                let p = (f64::from(x) + 0.5, f64::from(z) + 0.5);
                if !inside(&OUTLINE, p.0, p.1) || in_stair_turret(x, z) {
                    continue;
                }
                let cell = if (TX0..=TX1).contains(&x) && (TZ0..=TZ1).contains(&z) {
                    Cell {
                        e: TOWER_E,
                        r: TOWER_E,
                        kind: Kind::Tower,
                    }
                } else if inside(&CENTRAL, p.0, p.1) {
                    let d = central_dist(p);
                    Cell {
                        e: CENTRAL_E,
                        r: CENTRAL_E + (CENTRAL_PITCH * d).ceil() as i32,
                        kind: Kind::Central,
                    }
                } else {
                    Cell {
                        e: LOW_E,
                        r: low_roof(p.0, p.1),
                        kind: Kind::Low,
                    }
                };
                cells[z as usize * W + x as usize] = Some(cell);
            }
        }
        Site { cells }
    }

    fn get(&self, x: i32, z: i32) -> Option<Cell> {
        if x < 0 || z < 0 || x >= W as i32 || z >= D as i32 {
            return None;
        }
        self.cells[z as usize * W + x as usize]
    }

    /// Lowest layer where the wall of `(x, z)` shows toward direction `k`: 0 outside, the neighbour's
    /// roof when that is lower than this wall top.
    fn exposure(&self, x: i32, z: i32, k: usize) -> Option<i32> {
        let c = self.get(x, z)?;
        let (dx, dz) = STEPS[k];
        match self.get(x + dx, z + dz) {
            None => Some(0),
            Some(n) if n.r < c.e => Some((n.r - 1).max(0)),
            Some(_) => None,
        }
    }

    /// The directions a cell's wall shows toward, with their lowest layers.
    fn exposures(&self, x: i32, z: i32) -> [Option<i32>; 4] {
        [0, 1, 2, 3].map(|k| self.exposure(x, z, k))
    }
}

/// (sill, head, phase) of a wall cell that is a window bay of direction `k`, if it is one.
fn window_rows(site: &Site, x: i32, z: i32, k: usize) -> Option<(i32, i32, i32)> {
    let c = site.get(x, z)?;
    let ex = site.exposures(x, z);
    if c.kind == Kind::Tower || ex.iter().flatten().count() != 1 {
        return None;
    }
    let lo = ex[k]?;
    let s = if k.is_multiple_of(2) { x } else { z };
    let phase = s.rem_euclid(PITCH);
    if phase != 2 && phase != 3 {
        return None;
    }
    let (sill, head) = ((lo + 2).max(3), c.e - 3);
    (head - sill >= 1).then_some((sill, head, phase))
}

/// Lattice period (cells) of the glazed roof's lozenge pattern.
const LOZENGE: i32 = 12;

/// Glazed roof tile at `u` along the ridge and `h` up the slope of pitch `pitch`: a regular lattice of
/// green lozenges and yellow-brown lozenges (centred on the lattice corners) in a red field.
fn tile(u: i32, h: i32, pitch: f64) -> Part {
    // Height scaled to distance up the slope, so the lozenges stay square on the roof surface.
    let s = (f64::from(h) * (1.0 + 1.0 / (pitch * pitch)).sqrt()).round() as i32;
    let (pu, ps) = (u.rem_euclid(LOZENGE), s.rem_euclid(LOZENGE));
    let half = LOZENGE / 2;
    if (pu - half).abs() + (ps - half).abs() <= 3 {
        b(GREEN_STAINED_HARDENED_CLAY)
    } else if pu.min(LOZENGE - pu) + ps.min(LOZENGE - ps) <= 2 {
        b(YELLOW_TERRACOTTA)
    } else {
        b(TILE)
    }
}

/// Model layer of a height in metres above ground.
fn y(h: i32) -> i32 {
    h + GROUND_Y
}

/// Foundation, walls with buttresses and window bays, and tiled roofs over the whole height field.
fn shell(g: &mut Grid, site: &Site) {
    for z in 0..D as i32 {
        for x in 0..W as i32 {
            let Some(c) = site.get(x, z) else { continue };
            g.set(x, 0, z, b(TRIM));
            let ex = site.exposures(x, z);
            if let Some(lo) = ex.iter().flatten().min().copied() {
                outer_wall(g, site, x, z, c, ex, lo);
            } else {
                // Second wall layer: a cell next to a facade cell whose wall shows away from it.
                let behind = (0..4)
                    .filter_map(|k| {
                        let (dx, dz) = STEPS[k];
                        let n = site.get(x + dx, z + dz)?;
                        let lo = site.exposure(x + dx, z + dz, k)?;
                        (n.e >= c.e).then_some(lo)
                    })
                    .min();
                if let Some(lo) = behind {
                    inner_wall(g, site, x, z, c, lo);
                }
            }
            // Roof band; the tower deck is a single layer.
            let low_nbr = (0..4)
                .filter_map(|k| site.get(x + STEPS[k].0, z + STEPS[k].1))
                .filter(|n| n.r >= c.e)
                .map(|n| n.r)
                .min()
                .unwrap_or(c.r);
            let start = if c.kind == Kind::Low {
                c.e
            } else {
                c.e.max(low_nbr.min(c.r - 2))
            };
            for h in start..=c.r {
                g.set(
                    x,
                    y(h),
                    z,
                    tile(
                        x,
                        h,
                        if c.kind == Kind::Central {
                            CENTRAL_PITCH
                        } else {
                            LOW_PITCH
                        },
                    ),
                );
            }
            // Ridge cap along the highest roof line.
            if c.kind == Kind::Central && c.r >= CENTRAL_E + 9 {
                g.set(x, y(c.r), z, b(BROWN_TERRACOTTA));
            }
        }
    }
}

/// Facade column: plinth, buttress or recessed window bay, corbel and cornice.
fn outer_wall(g: &mut Grid, site: &Site, x: i32, z: i32, c: Cell, ex: [Option<i32>; 4], lo: i32) {
    let shown = ex.iter().flatten().count();
    let k = ex.iter().position(Option::is_some).unwrap_or(0);
    let s = if k % 2 == 0 { x } else { z };
    let pier = shown > 1 || s.rem_euclid(PITCH) == 0 || c.kind == Kind::Tower;
    let window = if pier {
        None
    } else {
        window_rows(site, x, z, k)
    };
    let back = DIRS[(k + 2) % 4];
    for h in lo..c.e {
        if let Some((sill, head, phase)) = window {
            if (sill..=head).contains(&h) {
                // Recessed: nothing in the facade layer; the top row is a pointed spandrel.
                if h == head {
                    let (first, second) = if k % 2 == 0 {
                        (Dir::W, Dir::E)
                    } else {
                        (Dir::N, Dir::S)
                    };
                    g.set(
                        x,
                        y(h),
                        z,
                        hung(STONE_BRICK_STAIRS, if phase == 2 { first } else { second }),
                    );
                }
                continue;
            }
        }
        let part = if h == c.e - 1 {
            b(TRIM)
        } else if h == c.e - 2 {
            hung(STONE_BRICK_STAIRS, back)
        } else if lo == 0 && h < 2 {
            b(PLINTH)
        } else if pier && c.kind != Kind::Tower && h % 6 == 5 {
            b(TRIM)
        } else {
            b(BODY)
        };
        g.set(x, y(h), z, part);
    }
}

/// Wall layer behind the facade: plain wall, with glass where the facade cell in front is a window bay.
#[allow(clippy::needless_range_loop)]
fn inner_wall(g: &mut Grid, site: &Site, x: i32, z: i32, c: Cell, lo: i32) {
    let mut glass: Option<(i32, i32)> = None;
    for k in 0..4 {
        let (dx, dz) = STEPS[k];
        if let Some((sill, head, _)) = window_rows(site, x + dx, z + dz, k) {
            if site.exposure(x + dx, z + dz, k).is_some() {
                glass = Some((sill, head));
            }
        }
    }
    for h in lo..c.e {
        let pane = glass.is_some_and(|(sill, head)| (sill..=head).contains(&h));
        g.set(
            x,
            y(h),
            z,
            if pane {
                Part::Joined(GLASS_PANE)
            } else {
                b(BODY)
            },
        );
    }
}

// ---------------------------------------------------------------- tower

#[derive(Clone, Copy)]
enum Face {
    W,
    N,
    E,
    S,
}

/// Cell of a tower face: `s` along the face (north to south, or west to east), `depth` into the wall.
fn tcell(face: Face, s: i32, depth: i32) -> (i32, i32) {
    match face {
        Face::W => (TX0 + depth, TZ0 + s),
        Face::E => (TX1 - depth, TZ0 + s),
        Face::N => (TX0 + s, TZ0 + depth),
        Face::S => (TX0 + s, TZ1 - depth),
    }
}

fn inward(face: Face) -> Dir {
    match face {
        Face::W => Dir::E,
        Face::E => Dir::W,
        Face::N => Dir::S,
        Face::S => Dir::N,
    }
}

/// Directions toward the lower and higher `s` side of a face.
fn along(face: Face) -> (Dir, Dir) {
    match face {
        Face::W | Face::E => (Dir::N, Dir::S),
        Face::N | Face::S => (Dir::W, Dir::E),
    }
}

/// Replaces a cell only where the shell already built one.
fn rep(g: &mut Grid, face: Face, s: i32, depth: i32, h: i32, part: Part) {
    let (x, z) = tcell(face, s, depth);
    if g.get(x, y(h), z).is_some() {
        g.set(x, y(h), z, part);
    }
}

/// A recessed opening `w` cells wide from `s0`; the top row gets pointed spandrels; `fill` goes behind it.
fn lancet(g: &mut Grid, face: Face, s0: i32, w: i32, sill: i32, head: i32, fill: Part) {
    let (lo_dir, hi_dir) = along(face);
    for s in s0..s0 + w {
        for h in sill..=head {
            let (x, z) = tcell(face, s, 0);
            if g.get(x, y(h), z).is_none() {
                continue;
            }
            g.clear(x, y(h), z);
            rep(g, face, s, 1, h, fill);
        }
        let (x, z) = tcell(face, s, 0);
        if w > 1 && (s == s0 || s == s0 + w - 1) && g.get(x, y(head + 1), z).is_some() {
            g.set(
                x,
                y(head),
                z,
                hung(STONE_BRICK_STAIRS, if s == s0 { lo_dir } else { hi_dir }),
            );
        }
    }
}

fn tower_face(g: &mut Grid, face: Face) {
    // String courses between the stages.
    for h in [14, 24, 33] {
        for s in 0..=10 {
            rep(g, face, s, 0, h, b(TRIM));
            rep(g, face, s, 0, h - 1, hung(STONE_BRICK_STAIRS, inward(face)));
        }
    }
    // Quoins up the corners.
    for h in (2..TOWER_E - 3).step_by(2) {
        for s in [0, 10] {
            rep(g, face, s, 0, h, b(TRIM));
        }
    }
    // Stage 1: tall lancets; the west face carries the portal and a great window instead.
    match face {
        Face::W => {
            lancet(g, face, 4, 3, 0, 6, b(DARK_OAK_PLANKS));
            lancet(g, face, 4, 3, 8, 12, Part::Joined(GLASS_PANE));
            lancet(g, face, 1, 1, 5, 11, Part::Joined(GLASS_PANE));
            lancet(g, face, 9, 1, 5, 11, Part::Joined(GLASS_PANE));
        }
        _ => lancet(g, face, 5, 1, 5, 12, Part::Joined(GLASS_PANE)),
    }
    // Stage 2: paired slits.
    for s in [3, 7] {
        lancet(g, face, s, 1, 16, 22, Part::Joined(GLASS_PANE));
    }
    // Stage 3: a clock face, white disc with gold hour marks and black hands.
    let (cs, ch) = (5, 28);
    for ds in -2..=2i32 {
        for dh in -2..=2i32 {
            if ds * ds + dh * dh <= 6 {
                rep(g, face, cs + ds, 0, ch + dh, b(WHITE_CONCRETE));
            }
        }
    }
    for (ds, dh) in [(0, 2), (0, -2), (2, 0), (-2, 0)] {
        rep(g, face, cs + ds, 0, ch + dh, b(GOLD_BLOCK));
    }
    for (ds, dh) in [(0, 0), (0, 1), (1, 0)] {
        rep(g, face, cs + ds, 0, ch + dh, b(BLACKSTONE));
    }
    // Stage 4: belfry openings with louvres.
    for s in [2, 7] {
        lancet(g, face, s, 2, 34, 37, Part::Joined(IRON_BARS));
    }
    // Corbels under the parapet.
    for s in 0..=10 {
        rep(
            g,
            face,
            s,
            0,
            TOWER_E - 2,
            hung(STONE_BRICK_STAIRS, inward(face)),
        );
    }
}

fn tower(g: &mut Grid) {
    for face in [Face::W, Face::N, Face::E, Face::S] {
        tower_face(g, face);
    }
    // Parapet round the deck.
    let (cx, cz) = ((TX0 + TX1) / 2, (TZ0 + TZ1) / 2);
    for z in TZ0..=TZ1 {
        for x in TX0..=TX1 {
            if (x - cx).abs().max((z - cz).abs()) == 5 {
                g.set(x, y(TOWER_E + 1), z, Part::Joined(STONE_BRICK_WALL));
            }
        }
    }
    // Four corner turrets.
    for (tx, tz) in [
        (TX0, TZ0),
        (TX1 - 2, TZ0),
        (TX0, TZ1 - 2),
        (TX1 - 2, TZ1 - 2),
    ] {
        turret(g, tx, tz, cx, cz);
    }
    spire(g, cx, cz);
}

/// Pitch used to scale the lozenge lattice on the steep needle roofs.
const NEEDLE_PITCH: f64 = 6.0;

/// A 3 x 3 corner turret: a stone pinnacle with a slit on each outer face, a small tile cap and a thin needle.
fn turret(g: &mut Grid, tx: i32, tz: i32, cx: i32, cz: i32) {
    let (mx, mz) = (tx + 1, tz + 1);
    let (sx, sz) = (if mx < cx { -1 } else { 1 }, if mz < cz { -1 } else { 1 });
    g.fill(
        (tx, tx + 2),
        (y(TOWER_E + 1), y(TOWER_E + 5)),
        (tz, tz + 2),
        b(BODY),
    );
    g.fill(
        (tx, tx + 2),
        (y(TOWER_E + 5), y(TOWER_E + 5)),
        (tz, tz + 2),
        b(TRIM),
    );
    for h in TOWER_E + 2..=TOWER_E + 3 {
        g.set(mx + sx, y(h), mz, b(BLACKSTONE));
        g.set(mx, y(h), mz + sz, b(BLACKSTONE));
    }
    // Cap: a 3 x 3 layer, a plus-shaped layer, then the needle.
    for z in tz..=tz + 2 {
        for x in tx..=tx + 2 {
            g.set(x, y(TOWER_E + 6), z, tile(x, TOWER_E + 6, NEEDLE_PITCH));
        }
    }
    for (dx, dz) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] {
        g.set(
            mx + dx,
            y(TOWER_E + 7),
            mz + dz,
            tile(mx + dx, TOWER_E + 7, NEEDLE_PITCH),
        );
    }
    for h in TOWER_E + 8..=TOWER_E + 16 {
        g.set(mx, y(h), mz, tile(mx, h, NEEDLE_PITCH));
    }
    g.set(mx, y(TOWER_E + 17), mz, b(GOLD_BLOCK));
}

const SPIRE_TOP: i32 = TOWER_E + 27;
/// Half width (cells) of the spire's base: 9 cells across.
const SPIRE_BASE: f64 = 4.6;

/// Half width of the spire at layer `h` and the limit on |dx| + |dz| that chamfers its corners from
/// the second step up: a taper, slightly concave, from the base to the needle point.
fn spire_half(h: i32) -> (i32, i32) {
    let t = f64::from(h - TOWER_E - 1) / f64::from(SPIRE_TOP - TOWER_E);
    let w = SPIRE_BASE * (1.0 - t).powf(1.3);
    (w.floor() as i32, (1.6 * w).floor() as i32)
}

/// The tall steep needle roof: a square pyramid of tile blocks tapering from the tower's width to a
/// point (solid, so no step is open on top), with a gold ball and cross.
fn spire(g: &mut Grid, cx: i32, cz: i32) {
    for h in TOWER_E + 1..=SPIRE_TOP {
        let (half, diag) = spire_half(h);
        for z in cz - half..=cz + half {
            for x in cx - half..=cx + half {
                let (dx, dz) = (x - cx, z - cz);
                if dx.abs() + dz.abs() > diag {
                    continue;
                }
                let u = if dx.abs() >= dz.abs() { z } else { x };
                g.set(x, y(h), z, tile(u, h, NEEDLE_PITCH));
            }
        }
    }
    // Gold ball, pole and cross.
    let ball = SPIRE_TOP + 2;
    g.set(cx, y(ball - 1), cz, b(GOLD_BLOCK));
    g.set(cx, y(ball), cz, b(GOLD_BLOCK));
    g.set(cx, y(ball + 1), cz, b(GOLD_BLOCK));
    g.set(cx, y(ball + 2), cz, b(GOLD_BLOCK));
    g.set(cx, y(ball + 3), cz, b(GOLD_BLOCK));
    g.set(cx - 1, y(ball + 2), cz, b(GOLD_BLOCK));
    g.set(cx + 1, y(ball + 2), cz, b(GOLD_BLOCK));
}

/// The stair turret on the south aisle: a solid stone column with a cone of tile.
fn stair_turret(g: &mut Grid) {
    let (x0, x1, z0, z1) = STAIR_TURRET;
    let (cx, cz) = (
        f64::from(x0 + x1) / 2.0 + 0.5,
        f64::from(z0 + z1) / 2.0 + 0.5,
    );
    for z in z0..=z1 {
        for x in x0..=x1 {
            if !inside(&OUTLINE, f64::from(x) + 0.5, f64::from(z) + 0.5) {
                continue;
            }
            g.set(x, 0, z, b(TRIM));
            for h in 0..STAIR_TURRET_TOP {
                let part = if h < 2 {
                    b(PLINTH)
                } else if h == STAIR_TURRET_TOP - 1 {
                    b(TRIM)
                } else {
                    b(BODY)
                };
                g.set(x, y(h), z, part);
            }
            let d = (f64::from(x) + 0.5 - cx)
                .abs()
                .max((f64::from(z) + 0.5 - cz).abs());
            let rise = (3.0 - 2.2 * d).max(1.0) as i32;
            for h in STAIR_TURRET_TOP..STAIR_TURRET_TOP + rise {
                g.set(x, y(h), z, tile(x, h, 1.5));
            }
        }
    }
    let (mx, mz) = ((x0 + x1) / 2, (z0 + z1) / 2);
    for h in STAIR_TURRET_TOP + 3..STAIR_TURRET_TOP + 6 {
        g.set(mx, y(h), mz, tile(mx, h, NEEDLE_PITCH));
    }
    g.set(mx, y(STAIR_TURRET_TOP + 6), mz, b(GOLD_BLOCK));
}

fn model() -> Grid {
    let mut g = Grid::default();
    let site = Site::new();
    shell(&mut g, &site);
    tower(&mut g);
    stair_turret(&mut g);
    g
}

pub fn build() -> PalettizedSchematic {
    let (turned, _anchor) = turn(&model(), TURN_DEG, PIVOT);
    finish(&turned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchor_and_height_match_the_turned_model() {
        let (turned, anchor) = turn(&model(), TURN_DEG, PIVOT);
        assert!(
            (anchor.0 - ANCHOR_X).abs() < 0.01 && (anchor.1 - ANCHOR_Z).abs() < 0.01,
            "anchor {anchor:?}"
        );
        let top = turned.cells.keys().map(|k| k.1).max().unwrap();
        assert_eq!(top + 1 - GROUND_Y, HEIGHT);
        let reach = turned
            .cells
            .keys()
            .map(|&(x, _, z)| (f64::from(x) + 0.5 - anchor.0).hypot(f64::from(z) + 0.5 - anchor.1))
            .fold(0.0, f64::max);
        assert!(reach <= f64::from(REACH_M), "reach {reach}");
    }
}
