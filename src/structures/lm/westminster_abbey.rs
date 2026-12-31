//! Westminster Abbey (London, Q5933) at one block per metre, x east, y up, z south.
//!
//! The church is designed in its own frame (u along the nave from the west front, v across it to
//! the south, h up) and turned onto the real axis, 5.2 degrees south of east as the OSM outline
//! shows, at the end. Dimensions: 156 m long with the Henry VII Chapel, nave vault 31 m (the tallest
//! in England), Hawksmoor's west towers 68.6 m (1722-45), nave roof ridge 37 m, transept ridge
//! 44 m, Lady Chapel turrets 20-28 m (Wikipedia, abbey and heritage pages, OSM way 364313092 and
//! its building:part ways for the heights). The Great Cloisters (OSM way 1149648663) are modelled
//! with the garth left open; the chapter house, the school and the neighbours are not.

use std::collections::HashMap;

use super::kit::*;

/// Point on the ground the model anchor is pinned to: the middle of the suppress box.
pub const LAT: f64 = 51.499409;
pub const LON: f64 = -0.127386;
/// OSM elements the model replaces besides those tagged `wikidata=Q5933`: the Great Cloisters.
pub const OSM_IDS: &[(&str, u64)] = &[("way", 1149648663)];
/// Model XZ that lands on (`LAT`, `LON`).
pub const ANCHOR_X: f64 = 83.0;
pub const ANCHOR_Z: f64 = 38.0;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 79.5;
pub const SUPPRESS_HALF_Z: f64 = 36.5;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 100;
pub const HEIGHT: i32 = 69;

/// Turn of the nave axis from east towards south.
const TURN_DEG: f64 = 5.2;
/// Design-frame point that is pinned to (`LAT`, `LON`), in metres from the west front and north front.
const PIVOT: (f64, f64) = (80.6, 35.3);
/// Cell offsets that keep every design cell non-negative, and the layer of height 0.
const UO: i32 = 10;
const VO: i32 = 8;
const GY: i32 = 1;

// Plan, in design-frame cells.
/// Row of the nave axis.
const AX: i32 = 35;
/// West front plane, east end of the towers, and the tower rows north and south.
const WEST: i32 = 3;
const TOWER_E: i32 = 14;
const TOWER_N: (i32, i32) = (19, 28);
const TOWER_S: (i32, i32) = (42, 51);
/// Transept columns and the first of the two ridge columns of its roof.
const TR_U: (i32, i32) = (71, 98);
const TR_RIDGE_U: i32 = 84;
/// Choir: where the high vessel's roof starts to hip, and the end of the church before the Lady Chapel.
const CHOIR_RIDGE_END: i32 = 112;
const CHURCH_END: i32 = 125;
/// Nave piers (first column of each two-wide pier).
const PIERS_N: [i32; 9] = [19, 25, 31, 37, 43, 49, 54, 60, 66];
const PIERS_S: [i32; 8] = [19, 25, 37, 43, 49, 54, 60, 66];

// Heights, as the index of the highest cell.
const CLERE: i32 = 31;
const RIDGE: i32 = 37;
const AISLE: i32 = 15;
const TR_RIDGE: i32 = 44;
const TOWER_TOP: i32 = 56;
const PORCH: i32 = 8;

// Palette.
const WALL: Block = SMOOTH_SANDSTONE;
const WALL_ALT: Block = CUT_SANDSTONE;
const PLINTH: Block = STONE_BRICKS;
const TRIM: Block = SMOOTH_SANDSTONE_STAIRS;
const SLAB: Block = CUT_SANDSTONE_SLAB;
const QUARTZ: Block = SMOOTH_QUARTZ;
const TILE: Block = DEEPSLATE_TILES;
const TILE_STAIRS: Block = DEEPSLATE_TILE_STAIRS;
const LEAD: Block = POLISHED_DEEPSLATE;
const RAIL: Block = SANDSTONE_WALL;
const GLASS_DARK: Block = TINTED_GLASS;

/// A wall block: smooth sandstone, a cut-sandstone course now and then, a darker plinth.
fn stone(h: i32) -> Part {
    if h < 1 {
        b(PLINTH)
    } else if h == 16 || h == 32 {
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
    /// Flat lead roof over stone.
    Lead,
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

    fn lead(&mut self, u: i32, v: i32, h: i32) {
        self.add(u, v, h - 1, h, Cap::Lead);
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

    fn column(&mut self, u: i32, v: i32, h0: i32, h1: i32) {
        for h in h0..=h1 {
            self.set(u, h, v, stone(h));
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

/// Direction towards the nave axis from row `v`.
fn toward_axis(v: i32) -> Dir {
    if v < AX {
        Dir::S
    } else {
        Dir::N
    }
}

/// One cell of the long body at column `u`: the high vessel with its steep lead roof (hipped down
/// to the east beyond column `hip`), and an aisle lean-to on each side.
fn body_cell(ms: &mut Massing, u: i32, v: i32, hip: i32, gable: bool) {
    let d = (v - AX).abs();
    let toward = toward_axis(v);
    match d {
        0..=6 => {
            let beyond = if u > hip { u - hip } else { 0 };
            let k = d.max(beyond);
            let top = RIDGE - k;
            if gable && d < 6 {
                ms.add(u, v, top - 1, top, Cap::Gable(toward));
            } else if k == 6 && beyond <= d {
                ms.flat(u, v, top);
            } else {
                let cap = if beyond > d {
                    Cap::Roof(Dir::W)
                } else if d == 0 {
                    Cap::Ridge
                } else {
                    Cap::Roof(toward)
                };
                ms.add(u, v, (CLERE - 1).min(top - 2), top, cap);
            }
        }
        7..=11 => {
            let top = 16 + (11 - d);
            ms.add(u, v, top - 2, top, Cap::Roof(toward));
        }
        12 => ms.flat(u, v, AISLE),
        _ => {}
    }
}

/// Nave, choir and the hipped east end of the high vessel with the aisles beside it, the west bay
/// between the towers and the Great West Door porch.
fn body(ms: &mut Massing) {
    for u in 15..=CHURCH_END {
        for v in AX - 12..=AX + 12 {
            body_cell(ms, u, v, CHOIR_RIDGE_END, false);
        }
    }
    for u in WEST..15 {
        for v in AX - 6..=AX + 6 {
            body_cell(ms, u, v, i32::MAX, u <= WEST + 1);
        }
    }
    for u in 0..WEST {
        for v in AX - 6..=AX + 6 {
            ms.flat(u, v, 11);
        }
    }
}

/// Chapels at the choir's sides.
fn side_chapels(ms: &mut Massing) {
    for u in 99..CHURCH_END {
        for v in (19..=22).chain(48..=52) {
            ms.lead(u, v, 17);
        }
    }
}

/// Transept: gable roof along v with the ridge over the two middle columns, stone gable walls and a
/// low porch at each end, the crossing in between.
fn transept(ms: &mut Massing) {
    let (u0, u1) = TR_U;
    for u in u0..=u1 {
        let du = if u <= TR_RIDGE_U {
            TR_RIDGE_U - u
        } else {
            u - TR_RIDGE_U - 1
        };
        let top = TR_RIDGE - du;
        let up = if u <= TR_RIDGE_U { Dir::E } else { Dir::W };
        for v in 6..=65 {
            let end = v <= 7 || v >= 64;
            if du >= 13 {
                ms.flat(u, v, top);
            } else if end {
                let cap = if du == 0 { Cap::Flat } else { Cap::Gable(up) };
                ms.add(u, v, top - 1, top, cap);
            } else if du == 0 {
                ms.add(u, v, CLERE - 1, top, Cap::Ridge);
            } else {
                ms.add(u, v, CLERE - 1, top, Cap::Roof(up));
            }
        }
        for v in (1..=5).chain(66..=70) {
            ms.flat(u, v, PORCH);
        }
    }
}

/// The two west towers, stone to their platforms.
fn towers(ms: &mut Massing) {
    for (v0, v1) in [TOWER_N, TOWER_S] {
        for u in WEST..=TOWER_E {
            for v in v0..=v1 {
                ms.flat(u, v, TOWER_TOP);
            }
        }
    }
}

/// Whether a cell lies in the plan of the Henry VII Chapel (a rectangle with the east corners cut).
fn in_chapel(u: i32, v: i32) -> bool {
    if !(126..=159).contains(&u) || !(25..=46).contains(&v) {
        return false;
    }
    let lim = if v < 31 {
        159 - (31 - v)
    } else if v > 40 {
        159 - (v - 40)
    } else {
        159
    };
    u <= lim
}

/// The Henry VII Chapel: aisle walls at 13 m, a taller central vessel with a flat lead roof.
fn lady_chapel(ms: &mut Massing) {
    for u in 126..=159 {
        for v in 25..=46 {
            if !in_chapel(u, v) {
                continue;
            }
            let central = (30..=41).contains(&v);
            let edge = !in_chapel(u + 1, v)
                || !in_chapel(u - 1, v)
                || !in_chapel(u, v - 1)
                || !in_chapel(u, v + 1);
            if central {
                if edge || v == 30 || v == 41 || u == 126 {
                    ms.flat(u, v, 22);
                } else {
                    ms.lead(u, v, 21);
                }
            } else if edge {
                ms.flat(u, v, 13);
            } else {
                ms.lead(u, v, 12);
            }
        }
    }
}

/// Whether a cell belongs to the cloister walks (north walk against the nave, then west, south, east).
fn in_walks(u: i32, v: i32) -> bool {
    (31..=70).contains(&u) && (48..=52).contains(&v)
        || (31..=37).contains(&u) && (53..=91).contains(&v)
        || (31..=77).contains(&u) && (86..=91).contains(&v)
        || (72..=77).contains(&u) && (68..=91).contains(&v)
}

/// Whether a cell is part of a neighbouring building mass (nave, transept) the walks lean against.
fn in_church(u: i32, v: i32) -> bool {
    (15..=CHURCH_END).contains(&u) && (23..=47).contains(&v)
        || (TR_U.0..=TR_U.1).contains(&u) && (6..=70).contains(&v)
}

/// The Great Cloisters: walks 7 m at the parapets, lead roof between, garth open.
fn cloisters(ms: &mut Massing) {
    for u in 30..=78 {
        for v in 47..=92 {
            if !in_walks(u, v) {
                continue;
            }
            let open = |du: i32, dv: i32| !in_walks(u + du, v + dv) && !in_church(u + du, v + dv);
            if open(1, 0) || open(-1, 0) || open(0, 1) || open(0, -1) {
                ms.flat(u, v, 7);
            } else {
                ms.lead(u, v, 6);
            }
        }
    }
}

/// Lays the massing out as blocks: stone, roof tiles, and the stair or ridge on top.
fn materialize(m: &mut Model, ms: &Massing) {
    for (&(u, v), col) in &ms.cols {
        m.set(u, -1, v, b(PLINTH));
        for h in 0..=col.wall {
            m.set(u, h, v, stone(h));
        }
        let gable = matches!(col.cap, Cap::Gable(_));
        for h in col.wall + 1..col.top {
            m.set(u, h, v, if gable { stone(h) } else { b(TILE) });
        }
        if col.top > col.wall {
            let part = match col.cap {
                Cap::Flat => stone(col.top),
                Cap::Lead | Cap::Ridge => b(LEAD),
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

/// A pointed window: straight sides from `h0` to `spring`, then one cell narrower per row up to a
/// point; cut through the face plane, glazed one cell deeper, with chamfer stairs on the arch.
fn gothic(m: &mut Model, f: Face, centre: i32, half: i32, h0: i32, spring: i32, glass: Part) {
    for h in h0..=spring {
        for lat in centre - half..=centre + half {
            f.cut(m, lat, h, 0);
            f.put(m, lat, h, 1, glass);
        }
    }
    for k in 1..=half {
        let w = half - k;
        let h = spring + k;
        for lat in centre - w..=centre + w {
            f.cut(m, lat, h, 0);
            f.put(m, lat, h, 1, glass);
        }
        f.put(m, centre - w - 1, h, 0, hung(TRIM, f.lat_up().back()));
        f.put(m, centre + w + 1, h, 0, hung(TRIM, f.lat_up()));
    }
}

/// A stone mullion up a window, at the glazing depth.
fn mullion(m: &mut Model, f: Face, lat: i32, h0: i32, h1: i32) {
    for h in h0..=h1 {
        f.put(m, lat, h, 1, b(WALL_ALT));
    }
}

/// A portal: stepped pointed recess, dark doors.
fn portal(m: &mut Model, f: Face, centre: i32, half: i32, spring: i32) {
    let door = spring - 2;
    for h in 0..=spring {
        for lat in centre - half - 1..=centre + half + 1 {
            f.cut(m, lat, h, 0);
        }
        for lat in centre - half..=centre + half {
            f.cut(m, lat, h, 1);
        }
    }
    for k in 1..=half {
        let w = half - k;
        let h = spring + k;
        for lat in centre - w..=centre + w {
            f.cut(m, lat, h, 0);
        }
        f.put(m, centre - w - 1, h, 0, hung(TRIM, f.lat_up().back()));
        f.put(m, centre + w + 1, h, 0, hung(TRIM, f.lat_up()));
    }
    for lat in centre - half..=centre + half {
        for h in 0..door {
            f.put(m, lat, h, 2, b(DARK_OAK_PLANKS));
        }
        for h in door..=spring + half {
            if (lat - centre).abs() <= half - (h - spring).max(0) {
                f.put(m, lat, h, 2, b(GLASS_DARK));
            }
        }
    }
}

/// A rose window: a stone ring, twelve spokes, dark glass sectors, glazed at depth 1.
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
            let spoke = (ang + 15.0).rem_euclid(30.0) < 8.0 && dist > 1.4;
            f.cut(m, lt, h, 0);
            let glass = if dist < 1.4 {
                b(LIGHT_GRAY_STAINED_GLASS)
            } else if spoke {
                b(WALL_ALT)
            } else if sector % 2 == 0 {
                b(GLASS_DARK)
            } else {
                b(GRAY_STAINED_GLASS)
            };
            f.put(m, lt, h, 1, glass);
        }
    }
}

/// A band of upside-down stairs projecting from a face: the cornice of a stage.
fn cornice(m: &mut Model, f: Face, lat0: i32, lat1: i32, h: i32) {
    for lat in lat0..=lat1 {
        f.put(m, lat, h, -1, hung(TRIM, f.inward()));
    }
}

// ---------------------------------------------------------------------------------------------
// Turrets and pinnacles
// ---------------------------------------------------------------------------------------------

/// A 3 by 3 turret from `base` to `top`: stone shaft, ring of roof stairs, slender spirelet.
fn turret(m: &mut Model, cu: i32, cv: i32, base: i32, top: i32) {
    for du in -1..=1 {
        for dv in -1..=1 {
            for h in base..=top - 6 {
                m.set(cu + du, h, cv + dv, stone(h));
            }
            if (du, dv) == (0, 0) {
                continue;
            }
            let d = if du.abs() >= dv.abs() {
                if du > 0 {
                    Dir::W
                } else {
                    Dir::E
                }
            } else if dv > 0 {
                Dir::N
            } else {
                Dir::S
            };
            m.set(cu + du, top - 5, cv + dv, stair(TRIM, d));
        }
    }
    m.set(cu, top - 5, cv, b(WALL));
    for h in top - 4..=top - 2 {
        m.set(cu, h, cv, b(WALL));
    }
    m.set(cu, top - 1, cv, Part::Slab(SLAB, false));
    m.set(cu, top, cv, b(LIGHTNING_ROD));
}

/// A slim pinnacle on a pier: 2 by 2 shaft, quartz slab, thin finial.
fn pinnacle(m: &mut Model, u: i32, v: i32, base: i32, top: i32) {
    for du in 0..=1 {
        for dv in 0..=1 {
            for h in base..=top - 5 {
                m.set(u + du, h, v + dv, stone(h));
            }
            m.set(
                u + du,
                top - 4,
                v + dv,
                Part::Slab(SMOOTH_QUARTZ_SLAB, false),
            );
        }
    }
    m.set(u, top - 3, v, b(WALL));
    m.set(u, top - 2, v, b(WALL));
    m.set(u, top - 1, v, Part::Slab(SMOOTH_QUARTZ_SLAB, false));
    m.set(u, top, v, b(LIGHTNING_ROD));
}

// ---------------------------------------------------------------------------------------------
// Flying buttresses, piers and the nave windows
// ---------------------------------------------------------------------------------------------

/// One pier with its flying arch. `v_out` is the outer row, `sgn` is +1 on the north side (the
/// building lies at larger v) and -1 on the south, `wall_v` the clerestory wall row.
fn pier(m: &mut Model, u0: i32, v_out: i32, sgn: i32, wall_v: i32) {
    let reach = if v_out == 52 { 4 } else { 3 };
    for du in 0..=1 {
        let u = u0 + du;
        for k in 0..=1 {
            m.column(u, v_out + sgn * k, -1, 26);
        }
        for k in 2..=reach {
            m.column(u, v_out + sgn * k, -1, AISLE);
        }
    }
    pinnacle(m, u0, if sgn > 0 { v_out } else { v_out - 1 }, 27, 36);
    // The arch: a two-cell thick ramp from the pier up to the clerestory wall.
    let start = v_out + 2 * sgn;
    let end = wall_v - sgn;
    let n = (end - start).abs() + 1;
    let toward = if sgn > 0 { Dir::S } else { Dir::N };
    let mut prev = 0;
    for k in 0..n {
        let v = start + sgn * k;
        let h = 22 + (f64::from(k) * 5.0 / f64::from((n - 1).max(1))).round() as i32;
        for du in 0..=1 {
            m.set(u0 + du, h - 1, v, b(WALL));
            m.set(
                u0 + du,
                h,
                v,
                if h != prev {
                    stair(TRIM, toward)
                } else {
                    b(WALL)
                },
            );
        }
        prev = h;
    }
}

/// Piers, arches and the windows between them along the nave and choir.
fn nave_sides(m: &mut Model) {
    for &u0 in &PIERS_N {
        pier(m, u0, 19, 1, AX - 6);
    }
    for &u0 in &PIERS_S {
        let v_out = if u0 < 31 { 52 } else { 56 };
        pier(m, u0, v_out, -1, AX + 6);
    }
    let north = Face {
        fixed_u: false,
        plane: 23,
        sign: 1,
    };
    let south = Face {
        fixed_u: false,
        plane: 47,
        sign: -1,
    };
    let clere_n = Face {
        fixed_u: false,
        plane: AX - 6,
        sign: 1,
    };
    let clere_s = Face {
        fixed_u: false,
        plane: AX + 6,
        sign: -1,
    };
    let glass = b(GLASS_DARK);
    let mut bays_n: Vec<i32> = PIERS_N.to_vec();
    bays_n.push(71);
    for &p in &bays_n {
        let c = p + 3;
        gothic(m, north, c, 1, 4, 10, glass);
        gothic(m, clere_n, c, 1, 22, 27, glass);
        mullion(m, clere_n, c, 22, 27);
    }
    let mut bays_s: Vec<i32> = PIERS_S.to_vec();
    bays_s.push(71);
    for &p in &bays_s {
        let c = p + 3;
        let h0 = if p < 31 { 4 } else { 9 };
        gothic(m, south, c, 1, h0, h0 + 6, glass);
        gothic(m, clere_s, c, 1, 22, 27, glass);
        mullion(m, clere_s, c, 22, 27);
    }
    // The choir's clerestory and aisle windows, east of the transept.
    for c in [102, 106, 110] {
        gothic(m, clere_n, c, 1, 22, 27, glass);
        gothic(m, clere_s, c, 1, 22, 27, glass);
    }
    for c in [102, 107, 112, 117, 122] {
        gothic(m, north, c, 1, 5, 10, glass);
        gothic(m, south, c, 1, 5, 10, glass);
    }
    // Chapels along the choir.
    for (plane, sign) in [(19, 1), (52, -1)] {
        let f = Face {
            fixed_u: false,
            plane,
            sign,
        };
        for c in (101..=121).step_by(5) {
            for dl in 0..=1 {
                for h in 4..=12 {
                    f.put(m, c + dl, h, 0, glass);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// West front and towers
// ---------------------------------------------------------------------------------------------

/// Great West Door porch and the big west window over it.
fn west_front(m: &mut Model) {
    let porch = Face {
        fixed_u: true,
        plane: 0,
        sign: 1,
    };
    portal(m, porch, AX, 1, 5);
    cornice(m, porch, AX - 6, AX + 6, 11);
    let wall = Face {
        fixed_u: true,
        plane: WEST,
        sign: 1,
    };
    gothic(m, wall, AX, 4, 14, 24, b(GLASS_DARK));
    for lat in [AX - 2, AX, AX + 2] {
        mullion(m, wall, lat, 14, 28);
    }
    for lat in AX - 4..=AX + 4 {
        wall.put(m, lat, 20, 1, b(WALL_ALT));
    }
    for h in RIDGE + 1..=RIDGE + 3 {
        m.set(WEST, h, AX, b(WALL));
    }
    m.set(WEST, RIDGE + 4, AX, b(LIGHTNING_ROD));
}

/// Both towers: windows by stage, cornices, quoins, the battlemented platform, four corner pinnacles.
fn west_towers(m: &mut Model) {
    for (idx, (v0, v1)) in [TOWER_N, TOWER_S].into_iter().enumerate() {
        let (out, inner) = if idx == 0 {
            (
                Face {
                    fixed_u: false,
                    plane: v0,
                    sign: 1,
                },
                Face {
                    fixed_u: false,
                    plane: v1,
                    sign: -1,
                },
            )
        } else {
            (
                Face {
                    fixed_u: false,
                    plane: v1,
                    sign: -1,
                },
                Face {
                    fixed_u: false,
                    plane: v0,
                    sign: 1,
                },
            )
        };
        let west = Face {
            fixed_u: true,
            plane: WEST,
            sign: 1,
        };
        let mid = (v0 + v1) / 2;
        let glass = b(GLASS_DARK);
        let bars = Part::Joined(IRON_BARS);
        // West face: tall pointed window, upper stage windows, belfry louvres.
        gothic(m, west, mid, 2, 4, 15, glass);
        for lat in [mid - 3, mid + 3] {
            gothic(m, west, lat, 1, 24, 31, glass);
            gothic(m, west, lat, 1, 40, 51, bars);
        }
        // Outer and inner faces; the north tower's outer face carries the clock instead of louvres.
        for (n, f) in [out, inner].into_iter().enumerate() {
            for c in [6, 11] {
                gothic(m, f, c, 1, 4, 13, glass);
                gothic(m, f, c, 1, 24, 31, glass);
                if !(idx == 0 && n == 0) {
                    gothic(m, f, c, 1, 40, 51, bars);
                }
            }
        }
        for h in [18, 34, 53] {
            cornice(m, west, v0, v1, h);
            cornice(m, out, WEST, TOWER_E, h);
            cornice(m, inner, WEST, TOWER_E, h);
        }
        // Corner quoins in the contrasting stone, up the full height.
        for (u, v) in [(WEST, v0), (WEST, v1), (TOWER_E, v0), (TOWER_E, v1)] {
            for h in 1..=TOWER_TOP {
                m.set(u, h, v, b(WALL_ALT));
            }
        }
        // Battlemented parapet and the corner pinnacles to 68 m.
        for u in WEST..=TOWER_E {
            for v in v0..=v1 {
                if u == WEST || u == TOWER_E || v == v0 || v == v1 {
                    let merlon = (u + v) % 2 == 0;
                    m.set(
                        u,
                        TOWER_TOP + 1,
                        v,
                        if merlon { b(WALL) } else { Part::Joined(RAIL) },
                    );
                }
            }
        }
        for (cu, cv) in [
            (WEST + 1, v0 + 1),
            (TOWER_E - 1, v0 + 1),
            (WEST + 1, v1 - 1),
            (TOWER_E - 1, v1 - 1),
        ] {
            turret(m, cu, cv, TOWER_TOP + 1, 68);
        }
    }
    clock(
        m,
        Face {
            fixed_u: false,
            plane: TOWER_N.0,
            sign: 1,
        },
        8,
        43,
        2.7,
    );
}

/// A round clock face: gold ring, pale dial, black hands, in the wall surface.
fn clock(m: &mut Model, f: Face, centre: i32, ch: i32, radius: f64) {
    let r = radius.ceil() as i32;
    for lat in -r..=r {
        for dh in -r..=r {
            let dist = (f64::from(lat).powi(2) + f64::from(dh).powi(2)).sqrt();
            if dist > radius {
                continue;
            }
            let part = if dist > radius - 0.9 {
                b(GOLD_BLOCK)
            } else {
                b(QUARTZ)
            };
            f.put(m, centre + lat, ch + dh, 0, part);
        }
    }
    for dh in 0..=1 {
        f.put(m, centre, ch + dh, 0, b(POLISHED_BLACKSTONE));
    }
    f.put(m, centre + 1, ch, 0, b(POLISHED_BLACKSTONE));
}

// ---------------------------------------------------------------------------------------------
// Transept ends and the crossing
// ---------------------------------------------------------------------------------------------

/// Portal in the porch, rose window in the gable, four turrets and a gable finial at each end.
fn transept_ends(m: &mut Model) {
    for north in [true, false] {
        let (front, gable, step) = if north { (1, 6, 1) } else { (70, 65, -1) };
        let porch = Face {
            fixed_u: false,
            plane: front,
            sign: step,
        };
        portal(m, porch, TR_RIDGE_U, 2, 5);
        cornice(m, porch, TR_U.0, TR_U.1, PORCH + 1);
        let wall = Face {
            fixed_u: false,
            plane: gable,
            sign: step,
        };
        rose(m, wall, TR_RIDGE_U, 29, 4.3);
        for c in [74, 94] {
            gothic(m, wall, c, 1, 14, 24, b(GLASS_DARK));
        }
        for c in [82, 86] {
            gothic(m, wall, c, 1, 12, 19, b(GLASS_DARK));
            mullion(m, wall, c, 12, 21);
        }
        // Turrets: inner two to 47 m, the outer corners to 40 m.
        let cv = if north { 4 } else { 67 };
        turret(m, 78, cv, 0, 47);
        turret(m, 91, cv, 0, 47);
        turret(m, 72, cv, 0, 40);
        turret(m, 97, cv, 0, 40);
        for h in TR_RIDGE + 1..=TR_RIDGE + 3 {
            m.set(TR_RIDGE_U, h, gable, b(WALL));
        }
        m.set(TR_RIDGE_U, TR_RIDGE + 4, gable, b(LIGHTNING_ROD));
    }
}

/// Tall pointed windows in the long sides of the transept arms.
fn transept_sides(m: &mut Model) {
    let west = Face {
        fixed_u: true,
        plane: TR_U.0,
        sign: 1,
    };
    let east = Face {
        fixed_u: true,
        plane: TR_U.1,
        sign: -1,
    };
    for c in [11, 15, 19, 52, 56, 60] {
        for f in [west, east] {
            gothic(m, f, c, 1, 13, 23, b(GLASS_DARK));
            mullion(m, f, c, 13, 24);
        }
    }
}

/// The low lantern stump over the crossing: a stone drum and a lead pyramid to 51 m.
fn crossing(m: &mut Model) {
    let (u0, u1, v0, v1) = (81, 88, 31, 38);
    for h in 36..=45 {
        for u in u0..=u1 {
            for v in v0..=v1 {
                let edge = u == u0 || u == u1 || v == v0 || v == v1;
                if edge || h < 43 {
                    m.set(u, h, v, stone(h));
                }
            }
        }
    }
    for c in [83, 86] {
        for h in 40..=44 {
            for (u, v) in [(c, v0), (c, v1), (u0, c - 50), (u1, c - 50)] {
                m.set(u, h, v, Part::Joined(IRON_BARS));
            }
        }
    }
    for (k, h) in (46..=49).enumerate() {
        let k = k as i32;
        for u in u0 + k..=u1 - k {
            for v in v0 + k..=v1 - k {
                if u == u0 + k || u == u1 - k || v == v0 + k || v == v1 - k {
                    let d = if u == u0 + k {
                        Dir::E
                    } else if u == u1 - k {
                        Dir::W
                    } else if v == v0 + k {
                        Dir::S
                    } else {
                        Dir::N
                    };
                    m.set(u, h, v, stair(TILE_STAIRS, d));
                } else {
                    m.set(u, h, v, b(TILE));
                }
            }
        }
    }
    m.set(84, 50, 34, b(LEAD));
    m.set(84, 51, 34, b(LIGHTNING_ROD));
}

// ---------------------------------------------------------------------------------------------
// Henry VII Chapel
// ---------------------------------------------------------------------------------------------

/// Polygonal turrets with spirelets round the chapel, taller pinnacles over the clerestory.
fn lady_chapel_details(m: &mut Model) {
    // Outer turrets on the aisle walls and round the cut east corners; the south ones mirror them.
    let north: [(i32, i32); 9] = [
        (129, 25),
        (133, 25),
        (138, 25),
        (142, 25),
        (146, 25),
        (150, 25),
        (154, 27),
        (157, 30),
        (158, 33),
    ];
    for (u, v) in north {
        turret(m, u, v, 0, 20);
        turret(m, u, 71 - v, 0, 20);
    }
    for u in [131, 135, 140, 144, 148] {
        for v in [30, 41] {
            pinnacle(m, u - 1, v - 1, 14, 28);
        }
    }
    // East end: flush windows in the end wall and over the aisle roofs in the clerestory.
    let east = Face {
        fixed_u: true,
        plane: 159,
        sign: -1,
    };
    for c in [32, 35, 38] {
        for dl in 0..=1 {
            for h in 4..=10 {
                east.put(m, c + dl, h, 0, b(GLASS_DARK));
            }
            for h in 15..=20 {
                east.put(m, c + dl, h, 0, b(GLASS_DARK));
            }
        }
    }
    for (plane, sign) in [(30, 1), (41, -1)] {
        let f = Face {
            fixed_u: false,
            plane,
            sign,
        };
        for c in [132, 136, 141, 145, 149] {
            for dl in 0..=1 {
                for h in 15..=20 {
                    f.put(m, c + dl, h, 0, b(GLASS_DARK));
                }
            }
        }
    }
    // Windows between the turrets, flush in the aisle walls.
    for (plane, sign) in [(25, 1), (46, -1)] {
        let f = Face {
            fixed_u: false,
            plane,
            sign,
        };
        for c in [131, 135, 136, 140, 144, 148] {
            for h in 4..=10 {
                f.put(m, c, h, 0, b(GLASS_DARK));
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Cloisters
// ---------------------------------------------------------------------------------------------

/// Arcade openings on the garth side of the three walks.
fn cloister_details(m: &mut Model) {
    let glass = b(GLASS_DARK);
    let west = Face {
        fixed_u: true,
        plane: 37,
        sign: -1,
    };
    let south = Face {
        fixed_u: false,
        plane: 86,
        sign: 1,
    };
    let east = Face {
        fixed_u: true,
        plane: 72,
        sign: 1,
    };
    for (f, from, to) in [(west, 57, 85), (south, 40, 70), (east, 70, 84)] {
        for lat in (from..=to).step_by(4) {
            for dl in 0..=1 {
                for h in 2..=5 {
                    f.put(m, lat + dl, h, 0, glass);
                }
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

/// The turned model and where the pivot landed.
fn assemble() -> (Grid, (f64, f64)) {
    let mut ms = Massing::default();
    body(&mut ms);
    side_chapels(&mut ms);
    transept(&mut ms);
    towers(&mut ms);
    lady_chapel(&mut ms);
    cloisters(&mut ms);
    let mut m = Model { g: Grid::default() };
    materialize(&mut m, &ms);
    nave_sides(&mut m);
    west_front(&mut m);
    west_towers(&mut m);
    transept_ends(&mut m);
    transept_sides(&mut m);
    crossing(&mut m);
    lady_chapel_details(&mut m);
    cloister_details(&mut m);
    let mut g = m.g;
    hollow(&mut g);
    let pivot = (PIVOT.0 + f64::from(UO), PIVOT.1 + f64::from(VO));
    turn(&g, TURN_DEG, pivot)
}

/// A block left without a face-joined path to the ground gets the
/// shortest chain (at most `max` cells) of its own part across empty cells to the grounded model.
fn reconnect(g: &mut Grid, max: usize) {
    use std::collections::{HashMap, HashSet, VecDeque};
    const N: [(i32, i32, i32); 6] = [
        (1, 0, 0),
        (-1, 0, 0),
        (0, 1, 0),
        (0, -1, 0),
        (0, 0, 1),
        (0, 0, -1),
    ];
    let mut grounded: HashSet<(i32, i32, i32)> =
        g.cells.keys().filter(|k| k.1 <= GY).copied().collect();
    let mut q: VecDeque<_> = grounded.iter().copied().collect();
    while let Some((x, y, z)) = q.pop_front() {
        for (dx, dy, dz) in N {
            let n = (x + dx, y + dy, z + dz);
            if g.cells.contains_key(&n) && grounded.insert(n) {
                q.push_back(n);
            }
        }
    }
    let floating: Vec<_> = g
        .cells
        .keys()
        .filter(|k| !grounded.contains(*k))
        .copied()
        .collect();
    for start in floating {
        if grounded.contains(&start) {
            continue;
        }
        // 0-1 BFS: cells of the floating piece cost nothing, each empty cell on the way costs one.
        #[allow(clippy::type_complexity)]
        let mut dist: HashMap<(i32, i32, i32), (usize, (i32, i32, i32))> =
            HashMap::from([(start, (0, start))]);
        let mut q = VecDeque::from([start]);
        let mut hit = None;
        'bfs: while let Some(c) = q.pop_front() {
            let d = dist[&c].0;
            for (dx, dy, dz) in N {
                let n = (c.0 + dx, c.1 + dy, c.2 + dz);
                if grounded.contains(&n) {
                    hit = Some(c);
                    break 'bfs;
                }
                if dist.get(&n).is_some_and(|e| e.0 <= d) {
                    continue;
                }
                if g.cells.contains_key(&n) {
                    dist.insert(n, (d, c));
                    q.push_front(n);
                } else if d < max {
                    dist.insert(n, (d + 1, c));
                    q.push_back(n);
                }
            }
        }
        let part = g.cells[&start];
        let mut path = Vec::new();
        let mut c = hit;
        while let Some(cur) = c {
            path.push(cur);
            c = (cur != start).then(|| dist[&cur].1);
        }
        for cur in path {
            g.cells.entry(cur).or_insert(part);
        }
        // Everything now joined to the ground counts as grounded.
        let mut q: VecDeque<_> = [start].into();
        grounded.insert(start);
        while let Some((x, y, z)) = q.pop_front() {
            for (dx, dy, dz) in N {
                let n = (x + dx, y + dy, z + dz);
                if g.cells.contains_key(&n) && grounded.insert(n) {
                    q.push_back(n);
                }
            }
        }
    }
}

pub fn build() -> PalettizedSchematic {
    let (mut g, _) = assemble();
    reconnect(&mut g, 70);
    finish(&g)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchor_matches_turn() {
        let (_, a) = assemble();
        assert!(
            (a.0 - ANCHOR_X).abs() < 0.01 && (a.1 - ANCHOR_Z).abs() < 0.01,
            "anchor {a:?}"
        );
    }
}
