//! Notre-Dame de Paris (Paris, Q2981) at one block per metre, x east, y up, z south.
//!
//! The cathedral is designed square in its own frame (u along the nave from the west front, v
//! across it to the south, h up) and turned onto the real axis, 26 degrees south of east as the OSM
//! footprint shows, at the end. Dimensions: 128 m long, 48 m across the transept, nave roof ridge
//! 43 m, two west towers 69 m, rebuilt spire 96 m (Wikipedia, Wikidata, OSM way 201611261).

use std::collections::{HashMap, HashSet};

use super::kit::*;

/// Point on the ground the model anchor is pinned to: the spire, over the crossing.
pub const LAT: f64 = 48.852983;
pub const LON: f64 = 2.349971;
/// OSM elements the model replaces besides those tagged `wikidata=Q2981`.
pub const OSM_IDS: &[(&str, u64)] = &[("way", 20444455)];
/// Model XZ that lands on (`LAT`, `LON`).
pub const ANCHOR_X: f64 = 75.0;
pub const ANCHOR_Z: f64 = 51.0;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 20.0;
pub const SUPPRESS_HALF_Z: f64 = 20.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 75;
pub const HEIGHT: i32 = 96;

/// Turn of the nave axis from east towards south (the east end points east-south-east).
const TURN_DEG: f64 = 26.0;
/// Cell offsets that keep every design cell non-negative, and the layer of height 0.
const UO: i32 = 6;
const VO: i32 = 30;
const GY: i32 = 1;

// Plan, in design-frame cells (u from the west front plane, v across, 0 on the axis).
/// Towers and west front: depth in u, outer half width, inner face of each tower.
const FRONT_DEPTH: i32 = 13;
const FRONT_HALF: i32 = 20;
const TOWER_INNER: i32 = 6;
/// The nave begins behind the front.
const NAVE_START: i32 = 14;
/// Transept: centre column and half depth, and how far its end walls stand from the axis.
const CROSSING_U: i32 = 70;
const TRANSEPT_HALF: i32 = 8;
const TRANSEPT_END: i32 = 23;
/// Centre of the round east end and the radius of its wall.
const APSE_U: i32 = 108;
const WALL_R: i32 = 20;
/// Flying buttress piers stand this far from the axis (three cells deep).
const PIER_R: i32 = 22;

// Heights, as the index of the highest cell.
const EAVE: i32 = 32;
const RIDGE: i32 = 42;
const TOWER_TOP: i32 = 68;
const FRONT_TOP: i32 = 45;
const SPIRE_TOP: i32 = 95;
/// From this height the spire is a thin needle.
const NEEDLE_FROM: i32 = 87;

// Palette.
const WALL: Block = SMOOTH_SANDSTONE;
const WALL_ALT: Block = CUT_SANDSTONE;
const PLINTH: Block = STONE_BRICKS;
const TRIM: Block = SMOOTH_SANDSTONE_STAIRS;
const SLAB: Block = CUT_SANDSTONE_SLAB;
const TILE: Block = DEEPSLATE_TILES;
const TILE_STAIRS: Block = DEEPSLATE_TILE_STAIRS;
const LEAD: Block = POLISHED_DEEPSLATE;
const COPPER: Block = WAXED_OXIDIZED_COPPER;
const RAIL: Block = SANDSTONE_WALL;

fn hash(a: i32, b: i32, c: i32) -> u32 {
    let mut h = (a as u32).wrapping_mul(0x9E37_79B1)
        ^ (b as u32).wrapping_mul(0x85EB_CA6B)
        ^ (c as u32).wrapping_mul(0xC2B2_AE35);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^ (h >> 13)
}

/// A wall block: mostly smooth sandstone, a few cut ones to break it up, a darker plinth.
fn stone(u: i32, h: i32, v: i32) -> Part {
    if h < 2 {
        b(PLINTH)
    } else if hash(u, h, v).is_multiple_of(9) {
        b(WALL_ALT)
    } else {
        b(WALL)
    }
}

/// How a column ends at its top.
#[derive(Clone, Copy, PartialEq)]
enum Cap {
    /// Stone to the top.
    Flat,
    /// Roof ridge.
    Ridge,
    /// Roof slope rising towards the direction.
    Roof(Dir),
    /// Stone gable edge rising towards the direction.
    Gable(Dir),
}

/// A column of the building: stone up to `wall`, roof tiles above it up to `top`.
#[derive(Clone, Copy)]
struct Col {
    wall: i32,
    top: i32,
    cap: Cap,
}

/// The massing: walls and roofs as columns, merged by height so roofs meet in valleys.
#[derive(Default)]
struct Massing {
    cols: HashMap<(i32, i32), Col>,
}

impl Massing {
    fn add(&mut self, u: i32, v: i32, wall: i32, top: i32, cap: Cap) {
        let col = self.cols.entry((u, v)).or_insert(Col { wall, top, cap });
        if top > col.top {
            col.top = top;
            col.cap = cap;
        }
        col.wall = col.wall.max(wall);
        if col.wall > col.top {
            col.top = col.wall;
            col.cap = Cap::Flat;
        }
    }

    fn flat(&mut self, u: i32, v: i32, h: i32) {
        self.add(u, v, h, h, Cap::Flat);
    }
}

/// The design frame: u, h, v cells mapped onto a grid.
struct Model {
    g: Grid,
}

impl Model {
    fn set(&mut self, u: i32, h: i32, v: i32, part: Part) {
        self.g.set(u + UO, h + GY, v + VO, part);
    }

    fn clear(&mut self, u: i32, h: i32, v: i32) {
        self.g.clear(u + UO, h + GY, v + VO);
    }

    fn get(&self, u: i32, h: i32, v: i32) -> Option<Part> {
        self.g.get(u + UO, h + GY, v + VO)
    }

    fn carve(&mut self, u: (i32, i32), h: (i32, i32), v: (i32, i32)) {
        for uu in u.0..=u.1 {
            for hh in h.0..=h.1 {
                for vv in v.0..=v.1 {
                    self.clear(uu, hh, vv);
                }
            }
        }
    }
}

/// A wall face seen from outside: a plane fixed in u or in v, the side the building lies on, and a
/// lateral axis along it (`lat` runs along v on a face fixed in u, along u otherwise).
#[derive(Clone, Copy)]
struct Face {
    fixed_u: bool,
    plane: i32,
    /// +1 when the building lies at larger coordinates than the plane.
    sign: i32,
}

impl Face {
    fn pos(self, lat: i32, h: i32, depth: i32) -> (i32, i32, i32) {
        if self.fixed_u {
            (self.plane + self.sign * depth, h, lat)
        } else {
            (lat, h, self.plane + self.sign * depth)
        }
    }

    /// The direction a lateral coordinate grows in.
    fn lat_up(self) -> Dir {
        if self.fixed_u {
            Dir::S
        } else {
            Dir::E
        }
    }

    /// The direction towards the building's inside.
    fn inward(self) -> Dir {
        match (self.fixed_u, self.sign > 0) {
            (true, true) => Dir::E,
            (true, false) => Dir::W,
            (false, true) => Dir::S,
            (false, false) => Dir::N,
        }
    }

    fn put(self, m: &mut Model, lat: i32, h: i32, depth: i32, part: Part) {
        let (u, hh, v) = self.pos(lat, h, depth);
        m.set(u, hh, v, part);
    }

    fn cut(self, m: &mut Model, lat: i32, h: i32, depth: i32) {
        let (u, hh, v) = self.pos(lat, h, depth);
        m.clear(u, hh, v);
    }
}

// ---------------------------------------------------------------------------------------------
// Massing: walls and roofs
// ---------------------------------------------------------------------------------------------

/// Height of the nave roof surface `d` cells from the ridge.
fn nave_roof(d: i32) -> i32 {
    EAVE + (f64::from(8 - d) * f64::from(RIDGE - EAVE) / 8.0).round() as i32
}

/// Direction a roof rises in, from the cell towards the line or point it climbs to.
fn towards(du: i32, dv: i32) -> Dir {
    if du.abs() >= dv.abs() {
        if du > 0 {
            Dir::E
        } else {
            Dir::W
        }
    } else if dv > 0 {
        Dir::S
    } else {
        Dir::N
    }
}

/// Adds one cell of the long body: nave roof over the central vessel, two lean-to roofs over the
/// aisles and chapels, at distance `d` from the axis (or from the apse centre).
fn body_cell(ms: &mut Massing, u: i32, v: i32, d: i32, up: Dir) {
    match d {
        0 => ms.add(u, v, EAVE - 1, RIDGE, Cap::Ridge),
        1..=8 => ms.add(u, v, EAVE - 1, nave_roof(d), Cap::Roof(up)),
        9..=14 => {
            let top = 24 - (d - 9);
            ms.add(u, v, top - 2, top, Cap::Roof(up));
        }
        15..=20 => {
            let top = 17 - (d - 15);
            ms.add(u, v, top - 2, top, Cap::Roof(up));
        }
        _ => {}
    }
}

/// Nave, choir and the round east end.
fn body(ms: &mut Massing) {
    for u in NAVE_START..=APSE_U + WALL_R {
        for v in -WALL_R..=WALL_R {
            if u <= APSE_U {
                let up = if v > 0 { Dir::N } else { Dir::S };
                body_cell(ms, u, v, v.abs(), up);
            } else {
                let (du, dv) = (u - APSE_U, v);
                let d = f64::from(du * du + dv * dv).sqrt().round() as i32;
                body_cell(ms, u, v, d, towards(-du, -dv));
            }
        }
    }
}

/// The transept: a gable across the nave, as tall as the nave roof, with stone gable walls at the ends.
fn transept(ms: &mut Massing) {
    for u in CROSSING_U - TRANSEPT_HALF..=CROSSING_U + TRANSEPT_HALF {
        let du = u - CROSSING_U;
        let top = nave_roof(du.abs());
        let up = if du > 0 { Dir::W } else { Dir::E };
        for v in -TRANSEPT_END..=TRANSEPT_END {
            if v.abs() == TRANSEPT_END {
                let cap = if du == 0 { Cap::Flat } else { Cap::Gable(up) };
                ms.add(u, v, top - 1, top, cap);
            } else if du == 0 {
                ms.add(u, v, EAVE - 1, top, Cap::Ridge);
            } else {
                ms.add(u, v, EAVE - 1, top, Cap::Roof(up));
            }
        }
    }
}

/// The west front: two towers joined by the facade, built as stone to their tops.
fn front(ms: &mut Massing) {
    for u in 1..=FRONT_DEPTH {
        for v in -FRONT_HALF..=FRONT_HALF {
            let top = if v.abs() >= TOWER_INNER {
                TOWER_TOP - 2
            } else {
                FRONT_TOP
            };
            ms.flat(u, v, top);
        }
    }
}

/// The sacristy against the south side of the choir: a hall with a gable roof along u.
fn sacristy(ms: &mut Massing) {
    const WALL_TOP: i32 = 9;
    for u in 82..=107 {
        for v in 25..=47_i32 {
            let d: i32 = (v - 36).abs();
            let top = WALL_TOP + 1 + ((11 - d) as f64 * 0.8).round() as i32;
            let up = if v < 36 { Dir::S } else { Dir::N };
            let end = u == 82 || u == 107;
            let cap = match (d, end) {
                (0, _) => Cap::Ridge,
                (_, true) => Cap::Gable(up),
                _ => Cap::Roof(up),
            };
            let wall = if end { top - 1 } else { WALL_TOP };
            ms.add(u, v, wall, top, cap);
        }
    }
}

/// Lays the massing out as blocks: stone, roof tiles, and the stair or ridge on top.
fn materialize(m: &mut Model, ms: &Massing) {
    for (&(u, v), col) in &ms.cols {
        m.set(u, -1, v, b(PLINTH));
        for h in 0..=col.wall {
            m.set(u, h, v, stone(u, h, v));
        }
        let gable = matches!(col.cap, Cap::Gable(_));
        for h in col.wall + 1..col.top {
            m.set(u, h, v, if gable { stone(u, h, v) } else { b(TILE) });
        }
        if col.top > col.wall {
            let part = match col.cap {
                Cap::Flat => stone(u, col.top, v),
                Cap::Ridge => b(LEAD),
                Cap::Roof(d) => stair(TILE_STAIRS, d),
                Cap::Gable(d) => stair(TRIM, d),
            };
            m.set(u, col.top, v, part);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Openings
// ---------------------------------------------------------------------------------------------

/// A tall pointed window: cut through the face plane (depth 0), glazed one cell deeper, the two top
/// corners rounded off with upside-down stairs.
fn lancet(m: &mut Model, f: Face, lat0: i32, lat1: i32, h0: i32, h1: i32, fill: Part) {
    for lat in lat0..=lat1 {
        for h in h0..=h1 {
            f.cut(m, lat, h, 0);
            f.put(m, lat, h, 1, fill);
        }
        if lat == lat0 || lat == lat1 {
            let back = if lat == lat0 {
                f.lat_up().back()
            } else {
                f.lat_up()
            };
            f.put(m, lat, h1 + 1, 0, hung(TRIM, back));
        } else {
            f.cut(m, lat, h1 + 1, 0);
            f.put(m, lat, h1 + 1, 1, fill);
        }
    }
}

/// A recessed pointed opening: straight sides to `spring`, then one cell narrower per row up to a point.
fn pointed(m: &mut Model, f: Face, centre: i32, half: i32, spring: i32, depth: (i32, i32)) {
    for d in depth.0..=depth.1 {
        for h in 0..=spring {
            for lat in centre - half..=centre + half {
                f.cut(m, lat, h, d);
            }
        }
        for k in 1..=half {
            let h = spring + k;
            let w: i32 = half - k;
            for lat in centre - w..=centre + w {
                f.cut(m, lat, h, d);
            }
            f.put(m, centre - w - 1, h, d, hung(TRIM, f.lat_up().back()));
            f.put(m, centre + w + 1, h, d, hung(TRIM, f.lat_up()));
        }
    }
}

/// A portal: stepped pointed recess, dark doors, a pale tympanum, steps in front.
fn portal(m: &mut Model, f: Face, centre: i32, half: i32, spring: i32) {
    pointed(m, f, centre, half + 1, spring + 1, (0, 0));
    pointed(m, f, centre, half, spring, (1, 3));
    let door_h = spring - 2;
    for lat in centre - half..=centre + half {
        for h in 0..door_h {
            f.put(m, lat, h, 3, b(DARK_OAK_PLANKS));
        }
        for h in door_h..=spring + half {
            if (lat - centre).abs() <= half - (h - spring).max(0) {
                f.put(m, lat, h, 3, b(POLISHED_DIORITE));
            }
        }
        f.put(m, lat, door_h, 2, b(CHISELED_SANDSTONE));
    }
    if half >= 3 {
        for h in 0..door_h {
            f.put(m, centre, h, 2, b(QUARTZ_PILLAR));
        }
    }
    for lat in centre - half - 1..=centre + half + 1 {
        f.put(m, lat, 0, -1, stair(TRIM, f.inward()));
    }
}

/// A rose window: a stone ring, twelve tracery spokes and glass in coloured sectors, glazed at depth 1.
fn rose(m: &mut Model, f: Face, centre: i32, ch: i32, radius: f64) {
    let r = radius.ceil() as i32 + 1;
    for lat in -r..=r {
        for dh in -r..=r {
            let (x, y) = (f64::from(lat), f64::from(dh));
            let dist = (x * x + y * y).sqrt();
            if dist > radius + 0.6 {
                continue;
            }
            let (lt, h) = (centre + lat, ch + dh);
            if dist > radius - 0.9 {
                f.put(m, lt, h, 0, b(CHISELED_SANDSTONE));
                continue;
            }
            let ang = y.atan2(x).to_degrees().rem_euclid(360.0);
            let sector = ((ang + 15.0) / 30.0) as i32 % 12;
            let spoke = (ang + 15.0).rem_euclid(30.0) < 6.0 && dist > 1.4;
            f.cut(m, lt, h, 0);
            let glass = if dist < 1.4 {
                b(YELLOW_STAINED_GLASS)
            } else if spoke {
                b(CHISELED_STONE_BRICKS)
            } else if dist < radius * 0.55 {
                b(if sector % 2 == 0 {
                    RED_STAINED_GLASS
                } else {
                    BLUE_STAINED_GLASS
                })
            } else {
                b(if sector % 2 == 0 {
                    BLUE_STAINED_GLASS
                } else {
                    LIGHT_BLUE_STAINED_GLASS
                })
            };
            f.put(m, lt, h, 1, glass);
        }
    }
}

/// A row of small niches with pale statues: the gallery of kings or a transept gallery.
fn niche_row(m: &mut Model, f: Face, lat0: i32, lat1: i32, h: i32) {
    for lat in lat0..=lat1 {
        if (lat - lat0) % 3 == 1 {
            for hh in h..h + 2 {
                f.cut(m, lat, hh, 0);
                f.cut(m, lat, hh, 1);
                f.put(m, lat, hh, 1, b(POLISHED_DIORITE));
            }
        }
    }
}

/// A band of upside-down stairs projecting from a face, the cornice of a stage.
fn cornice(m: &mut Model, f: Face, lat0: i32, lat1: i32, h: i32, depth: i32) {
    for lat in lat0..=lat1 {
        f.put(m, lat, h, depth, hung(TRIM, f.inward()));
    }
}

// ---------------------------------------------------------------------------------------------
// West front
// ---------------------------------------------------------------------------------------------

/// Front-plane piers, the three portals, gallery of kings, rose, windows, upper arcade and towers.
fn west_front(m: &mut Model) {
    let bays = Face {
        fixed_u: true,
        plane: 1,
        sign: 1,
    };
    // Four buttress piers stand proud of the bays, up to the gallery of chimeras.
    for (v0, v1) in [(-20, -17), (-9, -6), (6, 9), (17, 20)] {
        for v in v0..=v1 {
            for h in -1..=FRONT_TOP + 1 {
                m.set(0, h, v, stone(0, h, v));
            }
            for h in [17, 39] {
                m.set(-1, h, v, hung(TRIM, Dir::E));
            }
        }
    }
    // Portals: the Last Judgement in the middle, the Virgin and St Anne at the sides.
    portal(m, bays, 0, 4, 11);
    portal(m, bays, -13, 2, 10);
    portal(m, bays, 13, 2, 10);
    // Gallery of kings above them, and the cornices of the stages.
    for (a, z) in [(-16, -10), (-5, 5), (10, 16)] {
        cornice(m, bays, a, z, 39, -1);
    }
    kings(m, bays);
    // Rose window above the central portal, and the paired lancets of the tower bays.
    rose(m, bays, 0, 31, 5.0);
    for (lo, hi) in [(-15, -14), (-12, -11), (11, 12), (14, 15)] {
        lancet(m, bays, lo, hi, 26, 36, b(TINTED_GLASS));
    }
    // Arcade of the gallery of chimeras across the centre between the towers.
    for v in -(TOWER_INNER - 1)..=TOWER_INNER - 1 {
        m.carve((1, FRONT_DEPTH), (40, 43), (v, v));
        if v % 2 != 0 {
            for h in 40..=43 {
                m.set(1, h, v, Part::Joined(RAIL));
            }
        }
        m.set(1, 46, v, Part::Joined(RAIL));
    }
    for (v0, v1) in [(-FRONT_HALF, -TOWER_INNER), (TOWER_INNER, FRONT_HALF)] {
        tower_top(m, v0, v1);
    }
}

/// The Gallery of Kings: a continuous band of pale statues between colonnettes across the whole
/// front, with the balustrade above it.
fn kings(m: &mut Model, f: Face) {
    for lat in -19..=19_i32 {
        for h in 19..=22 {
            if lat.abs() % 2 == 0 {
                f.put(m, lat, h, 0, b(WALL));
                f.cut(m, lat, h, 0);
                f.put(
                    m,
                    lat,
                    h,
                    1,
                    if h <= 21 {
                        b(POLISHED_DIORITE)
                    } else {
                        b(WALL)
                    },
                );
            } else {
                f.put(m, lat, h, 0, b(QUARTZ_PILLAR));
            }
        }
        f.put(m, lat, 18, -1, hung(TRIM, f.inward()));
        f.put(m, lat, 23, -1, hung(TRIM, f.inward()));
        f.put(m, lat, 24, -1, Part::Joined(RAIL));
        f.put(m, lat, 23, 0, b(WALL));
        f.put(m, lat, 18, 0, b(WALL));
    }
}

/// The belfry stage and crown of one tower, over the lateral range `v0..=v1`.
fn tower_top(m: &mut Model, v0: i32, v1: i32) {
    // Flush with the front above the gallery cornice.
    for v in v0..=v1 {
        for h in FRONT_TOP + 1..=TOWER_TOP - 2 {
            m.set(0, h, v, stone(0, h, v));
        }
    }
    let (outer, inner, sgn) = if v0 < 0 { (v0, v1, 1) } else { (v1, v0, -1) };
    let front = Face {
        fixed_u: true,
        plane: 0,
        sign: 1,
    };
    let out_face = Face {
        fixed_u: false,
        plane: outer,
        sign: sgn,
    };
    let in_face = Face {
        fixed_u: false,
        plane: inner,
        sign: -sgn,
    };
    let mid = (v0 + v1) / 2;
    let bars = Part::Joined(IRON_BARS);
    // Two tall louvred openings on each face of the belfry.
    for off in [-3, 3] {
        lancet(m, front, mid + off - 1, mid + off + 1, 49, 62, bars);
    }
    for f in [out_face, in_face] {
        for (a, z) in [(2, 4), (9, 11)] {
            lancet(m, f, a, z, 49, 62, bars);
        }
    }
    // Tracery band under the belfry, on the three open faces.
    for f in [front, out_face, in_face] {
        let (a, z) = if f.fixed_u {
            (v0 + 1, v1 - 1)
        } else {
            (1, FRONT_DEPTH - 1)
        };
        for lat in a..=z {
            if lat % 2 == 0 {
                for h in 41..=44 {
                    f.cut(m, lat, h, 0);
                    f.put(m, lat, h, 1, b(DARK_OAK_PLANKS));
                }
            }
        }
    }
    // Lower tower windows on the outer face.
    for (a, z) in [(3, 4), (9, 10)] {
        lancet(m, out_face, a, z, 26, 35, b(TINTED_GLASS));
    }
    // Platform under the parapet, and the parapet with solid corner posts.
    for u in 0..=FRONT_DEPTH {
        for v in v0..=v1 {
            m.set(u, TOWER_TOP - 1, v, stone(u, TOWER_TOP - 1, v));
            let edge = u == 0 || u == FRONT_DEPTH || v == v0 || v == v1;
            if edge {
                let corner = (u == 0 || u == FRONT_DEPTH) && (v == v0 || v == v1);
                m.set(
                    u,
                    TOWER_TOP,
                    v,
                    if corner { b(WALL) } else { Part::Joined(RAIL) },
                );
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Sides: windows, piers and flying buttresses
// ---------------------------------------------------------------------------------------------

/// Pier at `(uc, vc)` of three by three cells, with a slender pinnacle on top.
fn pier(m: &mut Model, uc: i32, vc: i32) {
    for u in uc - 1..=uc + 1 {
        for v in vc - 1..=vc + 1 {
            // Full width at the foot, a thin fin above the chapel roofs.
            let top = if v == vc { 25 } else { 13 };
            for h in -1..=top {
                m.set(u, h, v, stone(u, h, v));
            }
        }
    }
    // Chamfer ring, shaft and finial.
    for (du, dv, d) in [
        (0, -1, Dir::S),
        (0, 1, Dir::N),
        (-1, 0, Dir::E),
        (1, 0, Dir::W),
        (-1, -1, Dir::S),
        (1, -1, Dir::S),
        (-1, 1, Dir::N),
        (1, 1, Dir::N),
    ] {
        m.set(uc + du, 26, vc + dv, stair(TRIM, d));
    }
    for h in 26..=30 {
        for (du, dv) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            m.set(uc + du, h, vc + dv, b(WALL));
        }
    }
    m.set(uc, 31, vc, Part::Slab(SLAB, false));
    m.set(uc, 32, vc, b(LIGHTNING_ROD));
}

/// A flying buttress from a pier at `(uc, vc)` towards the nave wall along the unit vector
/// `(dir_u, dir_v)`: two blocks thick, rising in steps from the pier top to the clerestory.
fn arch(m: &mut Model, uc: i32, vc: i32, dir_u: f64, dir_v: f64) {
    let toward = towards((dir_u * 100.0) as i32, (dir_v * 100.0) as i32);
    let mut last = (i32::MIN, i32::MIN);
    let mut prev_h = 0;
    for r in (9..PIER_R).rev() {
        let t = f64::from(PIER_R - r);
        let cell = (
            (f64::from(uc) + dir_u * t).round() as i32,
            (f64::from(vc) + dir_v * t).round() as i32,
        );
        if cell == last {
            continue;
        }
        last = cell;
        let h = 24 + (f64::from(PIER_R - 1 - r) * 6.0 / 12.0).round() as i32;
        m.set(cell.0, h - 1, cell.1, b(WALL));
        m.set(
            cell.0,
            h,
            cell.1,
            if h != prev_h {
                stair(TRIM, toward)
            } else {
                b(WALL)
            },
        );
        prev_h = h;
    }
}

/// Whether a bay at `u` lies inside the transept, where there are no side windows.
fn in_transept(u: i32) -> bool {
    (CROSSING_U - TRANSEPT_HALF - 1..=CROSSING_U + TRANSEPT_HALF + 1).contains(&u)
}

/// Piers with their arches along the straight nave and choir, and the windows between them.
fn straight_buttresses(m: &mut Model) {
    let mut starts: Vec<i32> = (0..7).map(|k| 17 + 7 * k).collect();
    starts.extend((0..4).map(|k| 80 + 7 * k));
    for u0 in starts {
        for sgn in [-1, 1] {
            let vc = sgn * PIER_R;
            pier(m, u0 + 1, vc);
            arch(m, u0 + 1, vc, 0.0, -f64::from(sgn));
            if in_transept(u0 + 4) {
                continue;
            }
            let clere = Face {
                fixed_u: false,
                plane: sgn * 8,
                sign: -sgn,
            };
            let chapel = Face {
                fixed_u: false,
                plane: sgn * WALL_R,
                sign: -sgn,
            };
            lancet(
                m,
                clere,
                u0 + 4,
                u0 + 5,
                26,
                30,
                b(LIGHT_BLUE_STAINED_GLASS),
            );
            lancet(m, chapel, u0 + 4, u0 + 5, 4, 9, b(BLUE_STAINED_GLASS));
        }
    }
}

/// Piers, arches and windows round the apse.
fn apse_buttresses(m: &mut Model) {
    let polar = |r: i32, a: f64| {
        (
            APSE_U + (f64::from(r) * a.cos()).round() as i32,
            (f64::from(r) * a.sin()).round() as i32,
        )
    };
    let step = 22.5_f64.to_radians();
    for k in -4..=4 {
        let ang = f64::from(k) * step;
        let (uc, vc) = polar(PIER_R, ang);
        pier(m, uc, vc);
        arch(m, uc, vc, -ang.cos(), -ang.sin());
    }
    // Windows between the piers, in the clerestory ring and the chapel ring.
    for k in -4..4 {
        let ang = (f64::from(k) + 0.5) * step;
        for (radius, h0, h1, glass) in [
            (8, 26, 30, LIGHT_BLUE_STAINED_GLASS),
            (WALL_R, 4, 9, BLUE_STAINED_GLASS),
        ] {
            for da in [-0.09_f64, 0.0, 0.09] {
                let (ou, ov) = polar(radius, ang + da);
                let (iu, iv) = polar(radius - 1, ang + da);
                for h in h0..=h1 {
                    m.clear(ou, h, ov);
                    m.set(iu, h, iv, b(glass));
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Transept ends
// ---------------------------------------------------------------------------------------------

/// Portal, gallery and rose of each transept end wall.
fn transept_ends(m: &mut Model) {
    for sgn in [-1, 1] {
        let f = Face {
            fixed_u: false,
            plane: sgn * TRANSEPT_END,
            sign: -sgn,
        };
        portal(m, f, CROSSING_U, 2, 7);
        niche_row(m, f, CROSSING_U - 6, CROSSING_U + 6, 14);
        cornice(m, f, CROSSING_U - 7, CROSSING_U + 7, 13, -1);
        rose(m, f, CROSSING_U, 26, 5.5);
    }
}

// ---------------------------------------------------------------------------------------------
// Spire
// ---------------------------------------------------------------------------------------------

/// Radius of the spire at height `h`: a square base, an octagon, then a taper to the needle.
fn spire_radius(h: i32) -> f64 {
    match h {
        ..=52 => 2.5,
        53..=66 => 3.5 - 0.5 * f64::from(h - 53) / 13.0,
        _ => 3.0 * (1.0 - f64::from(h - 67) / f64::from(SPIRE_TOP - 67 + 4)),
    }
}

/// The 2019-24 spire: a lead pedestal on the crossing, square stage with statues, octagonal stage with
/// dark openings, then the slender needle with its rooster.
fn spire(m: &mut Model) {
    let c = (CROSSING_U, 0);
    let base = RIDGE + 2;
    // Pedestal over the crossing roofs.
    for du in -4..=4 {
        for dv in -4..=4 {
            for h in RIDGE - 8..=base {
                if m.get(c.0 + du, h, c.1 + dv).is_none() || h > RIDGE - 4 {
                    m.set(c.0 + du, h, c.1 + dv, b(TILE));
                }
            }
            m.set(c.0 + du, base, c.1 + dv, b(LEAD));
        }
    }
    for h in base + 1..=SPIRE_TOP {
        // The needle is two cells thick: a single column would drop out when the model is turned.
        if h >= NEEDLE_FROM {
            for (du, dv) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                m.set(
                    c.0 + du,
                    h,
                    c.1 + dv,
                    b(if h >= SPIRE_TOP - 1 { GOLD_BLOCK } else { LEAD }),
                );
            }
            continue;
        }
        let r = spire_radius(h);
        let ri = r.ceil() as i32;
        for du in -ri..=ri {
            for dv in -ri..=ri {
                let (x, z) = (f64::from(du.abs()), f64::from(dv.abs()));
                let inside = x <= r && z <= r && (h <= 52 || x + z <= r * 1.55 + 0.2);
                if inside {
                    m.set(c.0 + du, h, c.1 + dv, b(LEAD));
                }
            }
        }
    }
    // Lighter bands every few metres, and dark openings in the octagon.
    for h in (57..=89).step_by(8) {
        let ri = spire_radius(h).floor() as i32;
        for du in -ri..=ri {
            for dv in -ri..=ri {
                if m.get(c.0 + du, h, c.1 + dv).is_some() {
                    m.set(c.0 + du, h, c.1 + dv, b(DEEPSLATE_BRICKS));
                }
            }
        }
    }
    for h in 54..=60 {
        let r = spire_radius(h).round() as i32;
        for o in -1..=1 {
            for (du, dv) in [(r, o), (-r, o), (o, r), (o, -r)] {
                m.set(c.0 + du, h, c.1 + dv, b(POLISHED_BLACKSTONE_BRICKS));
            }
        }
    }
    // Four groups of three apostles in oxidised copper at the base, a rooster on the tip.
    for (sx, sz) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
        for (ox, oz) in [(3, 3), (3, 2), (2, 3)] {
            for h in base + 1..=base + 4 {
                m.set(c.0 + sx * ox, h, c.1 + sz * oz, b(COPPER));
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Turning the design onto the real axis
// ---------------------------------------------------------------------------------------------

/// Removes cells buried at least two deep in solid blocks, leaving a thick shell.
fn hollow(g: &mut Grid) {
    let solid = |g: &Grid, x: i32, y: i32, z: i32| matches!(g.get(x, y, z), Some(Part::Block(_)));
    let mut gone = Vec::new();
    for (&(x, y, z), part) in &g.cells {
        if !matches!(part, Part::Block(_)) {
            continue;
        }
        let deep = [
            (1, 0, 0),
            (-1, 0, 0),
            (0, 1, 0),
            (0, -1, 0),
            (0, 0, 1),
            (0, 0, -1),
        ]
        .iter()
        .all(|&(dx, dy, dz)| {
            solid(g, x + dx, y + dy, z + dz) && solid(g, x + 2 * dx, y + 2 * dy, z + 2 * dz)
        });
        if deep {
            gone.push((x, y, z));
        }
    }
    for (x, y, z) in gone {
        g.clear(x, y, z);
    }
}

/// Adds a block wherever a part touches the grounded structure only along an edge or corner, so every
/// block reaches the ground through face contact (the turn leaves pinnacles and buttress steps diagonal).
fn stitch(g: &mut Grid) {
    const FACES: [(i32, i32, i32); 6] = [
        (1, 0, 0),
        (-1, 0, 0),
        (0, 1, 0),
        (0, -1, 0),
        (0, 0, 1),
        (0, 0, -1),
    ];
    let adjacent = |p: (i32, i32, i32), q: (i32, i32, i32)| {
        FACES
            .iter()
            .any(|&(a, y, c)| (p.0 + a, p.1 + y, p.2 + c) == q)
    };
    for _ in 0..40 {
        let mut ground: HashSet<(i32, i32, i32)> = HashSet::new();
        let mut stack: Vec<(i32, i32, i32)> = g
            .cells
            .keys()
            .copied()
            .filter(|&(_, y, _)| y <= GY)
            .collect();
        while let Some(c) = stack.pop() {
            if !ground.insert(c) {
                continue;
            }
            for (dx, dy, dz) in FACES {
                let n = (c.0 + dx, c.1 + dy, c.2 + dz);
                if g.cells.contains_key(&n) && !ground.contains(&n) {
                    stack.push(n);
                }
            }
        }
        let mut add = Vec::new();
        for &(x, y, z) in g.cells.keys() {
            if ground.contains(&(x, y, z)) {
                continue;
            }
            'found: for dy in [0, -1, 1] {
                for dx in -1..=1_i32 {
                    for dz in -1..=1_i32 {
                        let t = (x + dx, y + dy, z + dz);
                        if (dx, dy, dz) == (0, 0, 0) || !ground.contains(&t) {
                            continue;
                        }
                        for cand in [
                            (x + dx, y, z),
                            (x, y, z + dz),
                            (x, y + dy, z),
                            (x + dx, y + dy, z),
                            (x, y + dy, z + dz),
                        ] {
                            if adjacent((x, y, z), cand)
                                && adjacent(cand, t)
                                && !g.cells.contains_key(&cand)
                            {
                                add.push(cand);
                                break 'found;
                            }
                        }
                    }
                }
            }
        }
        if add.is_empty() {
            // Gaps of two cells: walk a short path to the nearest grounded block.
            for &(x, y, z) in g.cells.keys() {
                if ground.contains(&(x, y, z)) {
                    continue;
                }
                let mut best: Option<(i32, (i32, i32, i32))> = None;
                for dx in -2..=2_i32 {
                    for dy in -2..=2_i32 {
                        for dz in -2..=2_i32 {
                            let t = (x + dx, y + dy, z + dz);
                            let d = dx.abs() + dy.abs() + dz.abs();
                            if ground.contains(&t) && best.is_none_or(|(bd, _)| d < bd) {
                                best = Some((d, t));
                            }
                        }
                    }
                }
                if let Some((_, t)) = best {
                    let mut c = (x, y, z);
                    while c != t {
                        if c.0 != t.0 {
                            c.0 += (t.0 - c.0).signum();
                        } else if c.2 != t.2 {
                            c.2 += (t.2 - c.2).signum();
                        } else {
                            c.1 += (t.1 - c.1).signum();
                        }
                        if c != t && !g.cells.contains_key(&c) {
                            add.push(c);
                        }
                    }
                    break;
                }
            }
        }
        if add.is_empty() {
            break;
        }
        for (x, y, z) in add {
            g.set(x, y, z, b(WALL));
        }
    }
}

pub fn build() -> PalettizedSchematic {
    let mut ms = Massing::default();
    body(&mut ms);
    transept(&mut ms);
    front(&mut ms);
    sacristy(&mut ms);
    let mut m = Model { g: Grid::default() };
    materialize(&mut m, &ms);
    west_front(&mut m);
    straight_buttresses(&mut m);
    apse_buttresses(&mut m);
    transept_ends(&mut m);
    spire(&mut m);
    hollow(&mut m.g);
    let (g, _anchor) = turn(
        &m.g,
        TURN_DEG,
        (f64::from(CROSSING_U + UO) + 0.5, f64::from(VO) + 0.5),
    );
    let mut g = g;
    stitch(&mut g);
    finish(&g)
}
