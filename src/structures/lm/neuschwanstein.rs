//! Neuschwanstein Castle (Schwangau, Bavaria) (Q4152): x east, y up, z south.
//!
//! Sources: OSM way 221601969 and its building:part ways (ODbL) for the plan and heights;
//! en/de.wikipedia (five-storey Palas, stair tower about 65 m, square tower about 45 m, red-brick
//! gatehouse, Knights' House, Bower, balconies to the west); Wikidata Q4152 (CC0).
//!
//! The castle runs on a 156.6 degree axis on a narrow ridge. It is drawn straight into world
//! columns (`d` grid, one cell per block of the map), in its own axes `u` (west along the ridge) and
//! `v` (north), and then sampled out to the one-block-per-metre model, so the placement's ground
//! scale (0.858 here) gives back exactly the drawn blocks: windows one block wide survive.
//! `y` below `GROUND_Y` is rock and substructure; the generator carries each column on down.

use super::kit::*;

pub const LAT: f64 = 47.557489;
pub const LON: f64 = 10.749442;
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 221601969),
    ("way", 221599101),
    ("way", 221599090),
    ("way", 221599096),
    ("way", 223311650),
    ("way", 1573767748),
    ("way", 1573767746),
    ("way", 223145712),
    ("way", 223145711),
    ("way", 223069513),
    ("way", 223071829),
    ("way", 1573767742),
    ("way", 221599087),
    ("way", 1573767740),
    ("way", 1573767744),
    ("way", 223110824),
    ("way", 1573692064),
    ("way", 223069512),
    ("way", 223179003),
    ("way", 1573767741),
    ("way", 223140032),
    ("way", 1573692063),
    ("way", 223179004),
    ("way", 1573692065),
    ("way", 223069511),
    ("way", 223140028),
    ("way", 223140029),
    ("way", 223069515),
    ("way", 221599098),
    ("way", 1573767743),
    ("way", 223069514),
    ("way", 1573767747),
    ("way", 221599097),
    ("way", 223116018),
    ("way", 223110819),
    ("way", 221599086),
    ("way", 223145713),
    ("way", 223110820),
    ("way", 951894999),
    ("way", 223110818),
    ("way", 223110823),
    ("way", 223110825),
    ("way", 221599083),
    ("way", 221599084),
];

/// World blocks per metre at this latitude in the One World map.
const K: f64 = 0.857;
/// Model cell of the site point, and the design cell of it.
const OX: i32 = 105;
const OZ: i32 = 82;
const DI: i32 = 90;
const DJ: i32 = 70;
pub const ANCHOR_X: f64 = OX as f64;
pub const ANCHOR_Z: f64 = OZ as f64;
pub const GROUND_Y: i32 = 10;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
pub const SUPPRESS_HALF_X: f64 = 0.0;
pub const SUPPRESS_HALF_Z: f64 = 0.0;
pub const REACH_M: i32 = 115;
pub const HEIGHT: i32 = 76;

/// Floor of the Palas, upper courtyard and court wings; the gate passage and lower courtyard are
/// near the approach road, which lies about three blocks under the ridge top.
const F: i32 = GROUND_Y + 6;
const LOW: i32 = GROUND_Y - 1;

const AXIS: f64 = 156.6;

const WALL: Block = SMOOTH_QUARTZ;
const TRIM: Block = SMOOTH_SANDSTONE;
const ROOF: Block = GRAY_WOOL;
const RIDGE: Block = POLISHED_DEEPSLATE;
const GLASS: Block = GRAY_STAINED_GLASS;

/// What a box's walls are made of.
#[derive(Clone, Copy, PartialEq)]
enum Skin {
    Lime,
    Brick,
}

#[derive(Clone, Copy, PartialEq)]
enum Roof {
    /// Ridge along the box's u.
    GableU,
    /// Ridge along the box's v.
    GableV,
    /// Flat with a crenellated parapet.
    Battlement,
}

/// A rectangular block: centre (u, v) and half sizes in metres, turned `skew` from the castle
/// axis, walls from `floor` up `eave` blocks, a roof `rise` blocks higher.
struct Box_ {
    u: f64,
    v: f64,
    hu: f64,
    hv: f64,
    skew: f64,
    floor: i32,
    eave: i32,
    rise: i32,
    roof: Roof,
    skin: Skin,
}

const fn bx(u: f64, v: f64, hu: f64, hv: f64, eave: i32, rise: i32, roof: Roof) -> Box_ {
    Box_ {
        u,
        v,
        hu,
        hv,
        skew: 0.0,
        floor: F,
        eave,
        rise,
        roof,
        skin: Skin::Lime,
    }
}

const fn gate(u: f64, v: f64, hu: f64, hv: f64, eave: i32, rise: i32, roof: Roof) -> Box_ {
    Box_ {
        u,
        v,
        hu,
        hv,
        skew: 0.0,
        floor: LOW,
        eave,
        rise,
        roof,
        skin: Skin::Brick,
    }
}

const BOXES: &[Box_] = &[
    // Palas: the main wing and the bent west end.
    bx(24.5, 2.5, 17.0, 7.8, 33, 14, Roof::GableU),
    Box_ {
        u: 50.6,
        v: -0.3,
        hu: 12.4,
        hv: 9.6,
        skew: -11.8,
        floor: F,
        eave: 34,
        rise: 15,
        roof: Roof::GableU,
        skin: Skin::Lime,
    },
    // Cross wing and lean-tos of the Palas.
    bx(21.0, 10.5, 2.8, 5.8, 32, 8, Roof::GableV),
    bx(14.5, 11.5, 4.8, 2.6, 26, 4, Roof::GableU),
    bx(17.5, -7.0, 5.6, 2.4, 18, 3, Roof::GableU),
    // Bower (Kemenate), south side of the upper court.
    bx(-6.0, -14.5, 12.2, 6.3, 14, 7, Roof::GableU),
    bx(-6.0, -14.8, 3.4, 7.0, 17, 6, Roof::GableV),
    bx(8.0, -11.5, 3.4, 3.0, 11, 3, Roof::GableU),
    // Knights' House, north side.
    bx(-13.5, 12.3, 23.5, 2.6, 15, 5, Roof::GableU),
    bx(-10.0, 16.5, 5.2, 5.6, 24, 8, Roof::GableV),
    bx(-19.0, 16.0, 4.0, 3.0, 22, 4, Roof::GableU),
    bx(-1.5, 16.0, 3.0, 3.0, 22, 4, Roof::GableU),
    // Square tower.
    bx(-41.5, 13.5, 5.6, 5.6, 31, 0, Roof::Battlement),
    // Gatehouse and the north wall to the square tower.
    gate(-67.0, 0.0, 4.4, 7.4, 20, 8, Roof::GableU),
    gate(-67.0, 11.5, 3.4, 5.0, 14, 0, Roof::Battlement),
    gate(-67.0, -12.5, 3.4, 6.0, 14, 0, Roof::Battlement),
    gate(-55.0, 15.0, 9.0, 2.2, 14, 0, Roof::Battlement),
];

/// (east, south) metres of a point of the castle's axes.
fn to_es(u: f64, v: f64) -> (f64, f64) {
    let (s, c) = AXIS.to_radians().sin_cos();
    (c * u - s * v, s * u + c * v)
}

fn to_uv(e: f64, s_: f64) -> (f64, f64) {
    let (s, c) = AXIS.to_radians().sin_cos();
    (c * e + s * s_, -s * e + c * s_)
}

/// The design column holding the point (u, v).
fn col(u: f64, v: f64) -> (i32, i32) {
    let (e, s) = to_es(u, v);
    ((e * K).floor() as i32 + DI, (s * K).floor() as i32 + DJ)
}

/// The castle-axis point under the middle of design column (i, j).
fn uv(i: i32, j: i32) -> (f64, f64) {
    to_uv((f64::from(i - DI) + 0.5) / K, (f64::from(j - DJ) + 0.5) / K)
}

/// The world direction nearest to a bearing (degrees from east toward south).
fn dir(deg: f64) -> Dir {
    let (s, c) = deg.to_radians().sin_cos();
    if c.abs() >= s.abs() {
        if c > 0.0 {
            Dir::E
        } else {
            Dir::W
        }
    } else if s > 0.0 {
        Dir::S
    } else {
        Dir::N
    }
}

fn hash(a: i32, b_: i32, c: i32) -> u32 {
    let mut h = (a as u32).wrapping_mul(73_856_093)
        ^ (b_ as u32).wrapping_mul(19_349_663)
        ^ (c as u32).wrapping_mul(83_492_791);
    h ^= h >> 13;
    h.wrapping_mul(1_274_126_177) >> 7
}

impl Box_ {
    /// The point (u, v) in the box's own axes, from its centre.
    fn local(&self, u: f64, v: f64) -> (f64, f64) {
        let (s, c) = self.skew.to_radians().sin_cos();
        let (a, b_) = (u - self.u, v - self.v);
        (c * a + s * b_, -s * a + c * b_)
    }

    /// The castle point of a box-local point.
    fn global(&self, a: f64, b_: f64) -> (f64, f64) {
        let (s, c) = self.skew.to_radians().sin_cos();
        (self.u + c * a - s * b_, self.v + s * a + c * b_)
    }

    fn at(&self, i: i32, j: i32) -> Option<(f64, f64)> {
        let (u, v) = uv(i, j);
        let (a, b_) = self.local(u, v);
        (a.abs() <= self.hu && b_.abs() <= self.hv).then_some((a, b_))
    }

    fn columns(&self) -> Vec<(i32, i32, f64, f64)> {
        let (ci, cj) = col(self.u, self.v);
        let r = ((self.hu.hypot(self.hv)) * K).ceil() as i32 + 2;
        let mut out = Vec::new();
        for i in ci - r..=ci + r {
            for j in cj - r..=cj + r {
                if let Some((a, b_)) = self.at(i, j) {
                    out.push((i, j, a, b_));
                }
            }
        }
        out
    }

    fn top(&self) -> i32 {
        self.floor + self.eave
    }

    /// Roof height above the eave at a box-local point.
    fn roof_at(&self, a: f64, b_: f64) -> i32 {
        let (x, h) = match self.roof {
            Roof::GableU => (b_, self.hv),
            Roof::GableV => (a, self.hu),
            Roof::Battlement => return 0,
        };
        // One block steeper than the profile so the ridge closes.
        (f64::from(self.rise) * (1.0 - x.abs() / h) + 1.0).floor() as i32
    }

    /// The bearing out of the face nearest to a box-local point, the metres along that face from
    /// its middle, its half length, and the bearing of growing `t`.
    fn face(&self, a: f64, b_: f64) -> (f64, f64, f64, f64) {
        let base = AXIS + self.skew;
        if self.hu - a.abs() < self.hv - b_.abs() {
            (
                if a > 0.0 { base } else { base + 180.0 },
                b_,
                self.hv,
                base + 90.0,
            )
        } else {
            (
                if b_ > 0.0 { base + 90.0 } else { base - 90.0 },
                a,
                self.hu,
                base,
            )
        }
    }

    fn wall(&self) -> Block {
        if self.skin == Skin::Brick {
            BRICK
        } else {
            WALL
        }
    }

    fn trim(&self) -> Block {
        if self.skin == Skin::Brick {
            WALL
        } else {
            TRIM
        }
    }
}

/// The design grid: one cell is one block of the map.
#[derive(Default)]
struct D {
    g: Grid,
}

impl D {
    fn set(&mut self, i: i32, y: i32, j: i32, p: Part) {
        self.g.set(i, y, j, p);
    }
    fn add(&mut self, i: i32, y: i32, j: i32, p: Part) {
        if self.g.get(i, y, j).is_none() {
            self.g.set(i, y, j, p);
        }
    }
    fn empty(&self, i: i32, y: i32, j: i32) -> bool {
        self.g.get(i, y, j).is_none()
    }

    /// A window cell of a face looking `out`: the opening, glass one in, and behind it the dark
    /// room, or for a lit one an empty cell and then the lamp.
    fn window(&mut self, i: i32, y: i32, j: i32, out: Dir, lit: bool) {
        let (dx, dz) = out.step();
        self.g.clear(i, y, j);
        self.set(i - dx, y, j - dz, b(GLASS));
        // A lit room: an empty cell behind the pane and the lamp beside it, out of sight, so the
        // glass glows evenly.
        let (bi, bj) = (i - 2 * dx, j - 2 * dz);
        if lit {
            for side in [1, -1] {
                let (li, lj) = (bi + dz * side, bj + dx * side);
                if !self.empty(li, y, lj)
                    && !self.empty(li + dx, y, lj + dz)
                    && !self.empty(bi - dx, y, bj - dz)
                {
                    self.g.clear(bi, y, bj);
                    self.set(li, y, lj, b(GLOWSTONE));
                    return;
                }
            }
        }
        self.set(bi, y, bj, b(if lit { GLOWSTONE } else { BLACK_CONCRETE }));
    }
}

/// Walls and roofs of every box, solid.
fn massing(d: &mut D) {
    for bx_ in BOXES {
        for (i, j, ..) in bx_.columns() {
            for y in 0..bx_.top() {
                let rel = y - GROUND_Y;
                let blk = if rel < -2 {
                    rock(i, y, j)
                } else if y < bx_.floor {
                    if bx_.skin == Skin::Brick {
                        STONE_BRICKS
                    } else if y == bx_.floor - 1 {
                        TRIM
                    } else {
                        POLISHED_DIORITE
                    }
                } else {
                    bx_.wall()
                };
                d.set(i, y, j, b(blk));
            }
        }
    }
    for bx_ in BOXES {
        for (i, j, a, b_) in bx_.columns() {
            let t = bx_.top();
            if bx_.roof == Roof::Battlement {
                d.add(i, t, j, b(STONE_BRICKS));
                continue;
            }
            // Gable ends are walls standing one above the roof, coped.
            let (along, h) = if bx_.roof == Roof::GableU {
                (a, bx_.hu)
            } else {
                (b_, bx_.hv)
            };
            let end = h - along.abs() < 1.25;
            let n = bx_.roof_at(a, b_);
            for k in 0..n {
                let blk = if end {
                    bx_.wall()
                } else if k == n - 1 && n >= bx_.rise {
                    RIDGE
                } else {
                    ROOF
                };
                d.add(i, t + k, j, b(blk));
            }
            if end {
                d.add(i, t + n, j, Part::Slab(bx_.trim_slab(), false));
            }
        }
    }
}

impl Box_ {
    fn trim_slab(&self) -> Block {
        if self.skin == Skin::Brick {
            SMOOTH_QUARTZ_SLAB
        } else {
            SMOOTH_SANDSTONE_SLAB
        }
    }
}

/// Natural rock in large patches.
fn rock(i: i32, y: i32, j: i32) -> Block {
    match hash((i + y / 2).div_euclid(3), y.div_euclid(2), j.div_euclid(3)) % 7 {
        0 | 1 => ANDESITE,
        2 => COBBLESTONE,
        3 => TUFF,
        _ => STONE,
    }
}

/// Window bays, string courses, corbelled cornices, quoins and buttresses on every open face.
fn facades(d: &mut D) {
    for (n, bx_) in BOXES.iter().enumerate() {
        let trim = bx_.trim();
        let cols = bx_.columns();
        for &(i, j, a, b_) in &cols {
            let (bearing, t, half, along) = bx_.face(a, b_);
            let out = dir(bearing);
            let (dx, dz) = out.step();
            if bx_.at(i + dx, j + dz).is_some() {
                continue;
            }
            let tb = (t * K).round() as i32 + 100;
            let pos = tb.rem_euclid(5);
            let corner = half - t.abs() < 1.6;
            let ahead = dir(along);
            let top = bx_.top();
            let gable_face = match bx_.roof {
                Roof::GableU => bx_.hu - a.abs() < 1.25,
                Roof::GableV => bx_.hv - b_.abs() < 1.25,
                Roof::Battlement => false,
            };
            // Storeys every six blocks from the floor; the Palas's top one is the tall hall.
            let storeys = (bx_.eave - 2) / 6;
            for s in 0..storeys {
                let sill = bx_.floor + 2 + 6 * s;
                let hall = bx_.eave >= 30 && s == storeys - 1;
                let (wide, high) = match s {
                    0 => (pos == 2, 2),
                    _ if hall => (pos == 1 || pos == 3, 4),
                    _ => (pos == 1 || pos == 3, 3),
                };
                if corner || !wide {
                    continue;
                }
                let open = (0..high)
                    .all(|k| d.empty(i + dx, sill + k, j + dz) && !d.empty(i, sill + k, j));
                if !open {
                    continue;
                }
                let lit = hash(tb.div_euclid(5), s, n as i32) % 5 < 2;
                for k in 0..high {
                    d.window(i, sill + k, j, out, lit);
                }
                // The round head and a sill.
                if high >= 3 && pos != 2 {
                    let pier = if pos == 1 { dir(along + 180.0) } else { ahead };
                    d.set(i, sill + high - 1, j, hung(SMOOTH_QUARTZ_STAIRS, pier));
                }
                d.add(i + dx, sill - 1, j + dz, Part::Slab(bx_.trim_slab(), true));
                if hall && pos == 2 {
                    d.add(
                        i + dx,
                        sill + high,
                        j + dz,
                        hung(SMOOTH_QUARTZ_STAIRS, out.back()),
                    );
                }
            }
            // Gable windows under the ridge.
            if gable_face && bx_.rise >= 6 {
                for (lo, reach) in [(1, 2.6), (6, 0.8)] {
                    if (t * K).abs() < reach
                        && lo + 3 < bx_.roof_at(a, b_)
                        && d.empty(i + dx, top + lo, j + dz)
                    {
                        for k in 0..3 {
                            if tb % 2 == 0 {
                                d.window(i, top + lo + k, j, out, lo == 1);
                            }
                        }
                        d.add(
                            i + dx,
                            top + lo + 3,
                            j + dz,
                            hung(SMOOTH_QUARTZ_STAIRS, out.back()),
                        );
                    }
                }
            }
            // String courses, then the corbel table and cornice under the eave.
            for y in [bx_.floor, bx_.floor + 25] {
                if y < top - 3 && !d.empty(i, y, j) && d.empty(i + dx, y, j + dz) {
                    d.set(i, y, j, b(trim));
                    d.add(i + dx, y, j + dz, Part::Slab(bx_.trim_slab(), true));
                }
            }
            let y = bx_.floor + 13;
            if y < top - 3 && !d.empty(i, y, j) && d.empty(i + dx, y, j + dz) {
                d.set(i, y, j, b(trim));
            }
            if d.empty(i + dx, top - 1, j + dz) {
                d.set(
                    i,
                    top - 2,
                    j,
                    b(if tb % 2 == 0 { trim } else { bx_.wall() }),
                );
                if tb % 2 == 0 {
                    d.add(
                        i + dx,
                        top - 2,
                        j + dz,
                        hung(SMOOTH_SANDSTONE_STAIRS, out.back()),
                    );
                }
                d.add(i + dx, top - 1, j + dz, b(trim));
                if bx_.roof == Roof::Battlement {
                    d.add(i + dx, top, j + dz, b(bx_.wall()));
                    if tb.rem_euclid(3) < 2 {
                        d.add(i + dx, top + 1, j + dz, b(bx_.wall()));
                        d.add(i + dx, top + 2, j + dz, Part::Slab(bx_.trim_slab(), false));
                    }
                }
            }
            // Quoins at the corners, buttresses and deep basement windows below the floor.
            if corner && half - t.abs() < 1.0 {
                for y in bx_.floor..top - 2 {
                    if y % 2 == 0 && !d.empty(i, y, j) && d.empty(i + dx, y, j + dz) {
                        d.set(i, y, j, b(trim));
                    }
                }
            }
            let below = d.empty(i + dx, bx_.floor - 2, j + dz);
            if below && (tb.rem_euclid(8) == 0 || corner && half - t.abs() < 1.0) {
                for y in 0..bx_.floor + 2 {
                    let blk = if y < GROUND_Y - 2 {
                        rock(i + dx, y, j + dz)
                    } else {
                        STONE_BRICKS
                    };
                    d.add(i + dx, y, j + dz, b(blk));
                }
                d.add(
                    i + dx,
                    bx_.floor + 2,
                    j + dz,
                    stair(STONE_BRICK_STAIRS, out.back()),
                );
            } else if below && tb.rem_euclid(8) == 4 && bx_.floor == F {
                for y in [F - 5, F - 4] {
                    d.window(i, y, j, out, hash(tb, 9, n as i32).is_multiple_of(3));
                }
                d.add(i + dx, F - 3, j + dz, hung(STONE_BRICK_STAIRS, out.back()));
            }
        }
    }
}

/// Dormers along the long roof slopes.
fn dormers(d: &mut D) {
    for bx_ in BOXES
        .iter()
        .filter(|b_| b_.roof == Roof::GableU && b_.rise >= 7 && b_.hu > 10.0)
    {
        for side in [1.0, -1.0] {
            let mut a = -bx_.hu + 4.0;
            while a < bx_.hu - 3.0 {
                let (u, v) = bx_.global(a, side * (bx_.hv - 1.3));
                let (i, j) = col(u, v);
                let out = dir(AXIS + bx_.skew + 90.0 * side);
                let along = dir(AXIS + bx_.skew);
                let (ax, az) = along.step();
                let y = bx_.top() + 1;
                for k in [-1, 0, 1] {
                    let (ci, cj) = (i + ax * k, j + az * k);
                    for h in 0..3 {
                        d.set(ci, y + h, cj, b(bx_.wall()));
                    }
                }
                d.window(i, y + 1, j, out, hash(i, y, j).is_multiple_of(2));
                d.set(
                    i + ax,
                    y + 3,
                    j + az,
                    stair(DEEPSLATE_TILE_STAIRS, dir(AXIS + bx_.skew + 180.0)),
                );
                d.set(i - ax, y + 3, j - az, stair(DEEPSLATE_TILE_STAIRS, along));
                d.set(i, y + 3, j, b(RIDGE));
                d.set(i, y + 4, j, b(STONE_BRICK_WALL));
                a += 6.0;
            }
        }
    }
}

/// A round (or eight-sided) tower at (u, v), radius in blocks.
struct Tower {
    u: f64,
    v: f64,
    r: f64,
    /// First level; above the floor the foot is corbelled out.
    from: i32,
    to: i32,
    cone: i32,
    skin: Skin,
}

fn disc(c: (i32, i32), r: f64) -> Vec<(i32, i32)> {
    let n = r.ceil() as i32 + 1;
    let mut out = Vec::new();
    for dx in -n..=n {
        for dz in -n..=n {
            if f64::from(dx).hypot(f64::from(dz)) <= r {
                out.push((c.0 + dx, c.1 + dz));
            }
        }
    }
    out
}

/// A needle finial with a gilded knop.
fn finial(d: &mut D, c: (i32, i32), y: i32, gilded: bool) {
    d.set(c.0, y, c.1, b(RIDGE));
    d.set(c.0, y + 1, c.1, b(if gilded { GOLD_BLOCK } else { RIDGE }));
    d.set(c.0, y + 2, c.1, b(IRON_BARS));
    d.set(c.0, y + 3, c.1, b(IRON_BARS));
}

fn cone(d: &mut D, c: (i32, i32), y: i32, r: f64, h: i32) {
    for k in 0..h {
        let rk = (r + 0.45) * (1.0 - f64::from(k) / f64::from(h));
        for (i, j) in disc(c, rk.max(0.5)) {
            d.add(i, y + k, j, b(ROOF));
        }
    }
    finial(d, c, y + h, h >= 9);
}

fn tower(d: &mut D, t: &Tower) {
    let c = col(t.u, t.v);
    let wall = if t.skin == Skin::Brick { BRICK } else { WALL };
    for y in t.from..t.to {
        for (i, j) in disc(c, t.r) {
            let blk = if y < GROUND_Y - 2 {
                rock(i, y, j)
            } else if y < LOW {
                STONE_BRICKS
            } else {
                wall
            };
            d.set(i, y, j, b(blk));
        }
    }
    // Corbelled foot of a bartizan.
    if t.from > F {
        for k in 1..=3 {
            for (i, j) in disc(c, t.r - f64::from(k) * t.r / 3.5) {
                d.add(i, t.from - k, j, b(if k == 1 { TRIM } else { wall }));
            }
        }
    }
    // Slit windows, climbing round the shaft like the stair inside.
    let mut y = t.from.max(F) + 3;
    let mut turn = 0;
    while y + 4 < t.to {
        for q in [0, 2] {
            let out = Dir::ALL[(turn + q) % 4];
            let (dx, dz) = out.step();
            let edge = t.r.floor() as i32;
            let (i, j) = (c.0 + dx * edge, c.1 + dz * edge);
            if d.empty(i + dx, y, j + dz) && t.r >= 1.9 {
                d.window(i, y, j, out, (y + q as i32) % 3 != 0);
                d.window(i, y + 1, j, out, (y + q as i32) % 3 != 0);
                d.add(
                    i + dx,
                    y + 2,
                    j + dz,
                    hung(SMOOTH_QUARTZ_STAIRS, out.back()),
                );
            }
        }
        turn += 1;
        y += 5;
    }
    // Banding, the corbelled cornice and a crown of small pinnacles.
    let mut band = t.from + 12;
    while band < t.to - 6 {
        for (i, j) in disc(c, t.r + 0.6) {
            if d.empty(i, band, j) {
                d.set(i, band, j, Part::Slab(SMOOTH_SANDSTONE_SLAB, true));
            }
        }
        band += 12;
    }
    for (i, j) in disc(c, t.r + 0.9) {
        d.add(i, t.to - 2, j, Part::Slab(SMOOTH_SANDSTONE_SLAB, true));
        d.add(i, t.to - 1, j, b(TRIM));
    }
    cone(d, c, t.to, t.r, t.cone);
}

fn towers(d: &mut D) {
    let lime = |u, v, r, from, to, cone| Tower {
        u,
        v,
        r,
        from,
        to,
        cone,
        skin: Skin::Lime,
    };
    // Palas: the south tower, the pair flanking the courtyard gable, the west corner turrets.
    tower(d, &lime(38.5, -8.0, 2.6, 0, F + 41, 11));
    tower(d, &lime(8.0, 10.0, 1.7, F + 25, F + 39, 7));
    tower(d, &lime(8.0, -5.2, 1.7, F + 25, F + 39, 7));
    let west = &BOXES[1];
    for side in [1.0, -1.0] {
        let (u, v) = west.global(west.hu, side * west.hv);
        tower(d, &lime(u, v, 1.5, F + 24, F + 40, 7));
    }
    // Knights' House stair turret, the Bower's turret.
    tower(d, &lime(-16.0, 20.0, 1.9, 0, F + 34, 7));
    tower(d, &lime(5.5, -16.5, 2.5, 0, F + 21, 8));
    // Gatehouse stair turrets.
    for v in [17.0, -19.0] {
        tower(
            d,
            &Tower {
                u: -70.5,
                v,
                r: 2.3,
                from: 0,
                to: LOW + 22,
                cone: 5,
                skin: Skin::Brick,
            },
        );
        tower(
            d,
            &Tower {
                u: -63.5,
                v: v * 0.45,
                r: 1.4,
                from: LOW + 17,
                to: LOW + 26,
                cone: 5,
                skin: Skin::Brick,
            },
        );
    }
    stair_tower(d);
    square_tower_top(d);
}

/// The tall slim north stair tower: shaft, gallery, lantern storey, long cone.
fn stair_tower(d: &mut D) {
    let (u, v) = (45.0, 13.5);
    let c = col(u, v);
    tower(
        d,
        &Tower {
            u,
            v,
            r: 3.2,
            from: 0,
            to: F + 45,
            cone: 0,
            skin: Skin::Lime,
        },
    );
    // The gallery.
    for (i, j) in disc(c, 3.9) {
        d.add(i, F + 43, j, Part::Slab(SMOOTH_SANDSTONE_SLAB, true));
        d.set(i, F + 44, j, b(TRIM));
    }
    let inner = disc(c, 3.0);
    for (k, (i, j)) in disc(c, 4.0)
        .into_iter()
        .filter(|p| !inner.contains(p))
        .enumerate()
    {
        d.set(i, F + 45, j, Part::Joined(DIORITE_WALL));
        if k % 4 == 0 {
            d.set(i, F + 46, j, Part::Joined(DIORITE_WALL));
        }
    }
    for y in F + 45..F + 53 {
        for (i, j) in disc(c, 2.3) {
            d.set(i, y, j, b(if y >= F + 51 { TRIM } else { WALL }));
        }
    }
    for out in Dir::ALL {
        let (dx, dz) = out.step();
        for y in F + 47..F + 50 {
            d.window(c.0 + dx * 2, y, c.1 + dz * 2, out, true);
        }
        d.add(
            c.0 + dx * 3,
            F + 50,
            c.1 + dz * 3,
            hung(SMOOTH_QUARTZ_STAIRS, out.back()),
        );
    }
    for (i, j) in disc(c, 2.9) {
        d.add(i, F + 52, j, Part::Slab(SMOOTH_SANDSTONE_SLAB, true));
    }
    cone(d, c, F + 53, 2.3, 13);
    // The little watch turret on its shoulder.
    tower(
        d,
        &Tower {
            u: 47.5,
            v: 11.0,
            r: 1.0,
            from: F + 50,
            to: F + 57,
            cone: 5,
            skin: Skin::Lime,
        },
    );
}

/// Above the square tower's battlements: corner pinnacles, the eight-sided turret and its spire.
fn square_tower_top(d: &mut D) {
    let (u, v) = (-41.5, 13.5);
    let c = col(u, v);
    let y = F + 31;
    for (a, b_) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        let (i, j) = col(u + a * 5.4, v + b_ * 5.4);
        for k in 0..6 {
            d.set(i, y + k, j, b(if k < 4 { WALL } else { ROOF }));
        }
        d.set(i, y + 6, j, b(IRON_BARS));
    }
    tower(
        d,
        &Tower {
            u,
            v,
            r: 2.8,
            from: y,
            to: y + 9,
            cone: 9,
            skin: Skin::Lime,
        },
    );
    for out in Dir::ALL {
        let (dx, dz) = out.step();
        for h in 3..6 {
            d.window(c.0 + dx * 2, y + h, c.1 + dz * 2, out, true);
        }
    }
}

/// A balcony along a box face: corbels, floor, balustrade, and columns with a roof if `loggia`.
#[allow(clippy::too_many_arguments)]
fn balcony(d: &mut D, bx_: &Box_, bearing: f64, a: f64, b_: f64, half: f64, y: i32, loggia: bool) {
    let out = dir(bearing);
    let (dx, dz) = out.step();
    let along = if matches!(out, Dir::E | Dir::W) {
        (0, 1)
    } else {
        (1, 0)
    };
    let (u, v) = bx_.global(a, b_);
    let (ci, cj) = col(u, v);
    let n = (half * K).round() as i32;
    for k in -n..=n {
        let (mut i, mut j) = (ci + along.0 * k, cj + along.1 * k);
        // Slide to the wall's own face on this column.
        while !d.empty(i + dx, y, j + dz) {
            (i, j) = (i + dx, j + dz);
        }
        while d.empty(i, y, j) && (i - ci).abs() + (j - cj).abs() < 30 {
            (i, j) = (i - dx, j - dz);
        }
        for step in 1..=2 {
            d.set(i + dx * step, y, j + dz * step, b(TRIM));
        }
        d.set(i + dx * 2, y + 1, j + dz * 2, Part::Joined(DIORITE_WALL));
        if k.rem_euclid(2) == 0 {
            d.add(
                i + dx,
                y - 1,
                j + dz,
                hung(SMOOTH_SANDSTONE_STAIRS, out.back()),
            );
        }
        if loggia {
            if k.rem_euclid(3) == 0 || k.abs() == n {
                for h in 2..4 {
                    d.set(i + dx * 2, y + h, j + dz * 2, Part::Joined(DIORITE_WALL));
                }
                d.set(i + dx * 2, y + 4, j + dz * 2, b(WALL));
            } else {
                d.set(
                    i + dx * 2,
                    y + 4,
                    j + dz * 2,
                    hung(SMOOTH_QUARTZ_STAIRS, out),
                );
            }
            d.set(i + dx, y + 5, j + dz, b(WALL));
            d.set(
                i + dx * 2,
                y + 5,
                j + dz * 2,
                Part::Slab(SMOOTH_SANDSTONE_SLAB, false),
            );
        }
    }
}

fn balconies(d: &mut D) {
    let west = &BOXES[1];
    let w = AXIS + west.skew;
    // The two-storey loggia looking over the Alpsee.
    balcony(d, west, w, west.hu - 0.6, 0.0, 6.5, F + 13, true);
    balcony(d, west, w, west.hu - 0.6, 0.0, 6.5, F + 19, true);
    // South front: the long balcony of the Palas and a small one on the Bower.
    let main = &BOXES[0];
    balcony(
        d,
        main,
        AXIS - 90.0,
        3.0,
        -main.hv + 0.6,
        7.0,
        F + 19,
        false,
    );
    balcony(d, west, w - 90.0, 0.0, -west.hv + 0.6, 5.0, F + 25, false);
    balcony(
        d,
        main,
        AXIS + 180.0,
        -main.hu + 0.6,
        0.0,
        3.5,
        F + 13,
        true,
    );
}

/// Statues and finials on the gable tips.
fn gable_tips(d: &mut D) {
    for (n, bx_) in BOXES
        .iter()
        .enumerate()
        .filter(|(_, b_)| b_.roof != Roof::Battlement && b_.rise >= 5)
    {
        for side in [1.0, -1.0] {
            let (a, b_) = if bx_.roof == Roof::GableU {
                (side * (bx_.hu - 0.6), 0.0)
            } else {
                (0.0, side * (bx_.hv - 0.6))
            };
            let (u, v) = bx_.global(a, b_);
            let (i, j) = col(u, v);
            let Some(y) = (bx_.top()..bx_.top() + bx_.rise + 6).find(|&y| d.empty(i, y, j)) else {
                continue;
            };
            d.set(i, y, j, b(bx_.trim()));
            // The Palas carries a knight to the west and the Bavarian lion toward the court.
            if n < 2 {
                d.set(i, y + 1, j, b(bx_.trim()));
                d.set(i, y + 2, j, Part::Joined(STONE_BRICK_WALL));
                d.set(i, y + 3, j, b(POLISHED_ANDESITE));
                d.set(
                    i,
                    y + 4,
                    j,
                    b(if side > 0.0 { IRON_BARS } else { GOLD_BLOCK }),
                );
            } else {
                d.set(i, y + 1, j, Part::Joined(SANDSTONE_WALL));
                d.set(i, y + 2, j, b(IRON_BARS));
            }
        }
    }
}

/// Courtyards, the stairs between them, the south terrace wall and the rock under the walls.
fn grounds(d: &mut D) {
    // Courts between the wings, in castle axes: (u0, u1, v0, v1).
    const UPPER: (f64, f64, f64, f64) = (-34.0, 8.0, -20.0, 11.0);
    const LOWER: (f64, f64, f64, f64) = (-64.0, -34.0, -22.0, 15.0);
    for i in 0..2 * DI {
        for j in 0..2 * DJ {
            let (u, v) = uv(i, j);
            let inside = |r: (f64, f64, f64, f64)| u >= r.0 && u < r.1 && v >= r.2 && v < r.3;
            let floor = if inside(UPPER) {
                F
            } else if inside(LOWER) {
                // Steps up to the upper court.
                if u > -44.0 {
                    (LOW + ((u + 44.0) / 1.3).floor() as i32 + 1).min(F)
                } else {
                    LOW
                }
            } else {
                continue;
            };
            let edge = v < -18.6 && inside(UPPER) || v < -20.6 && inside(LOWER);
            for y in 0..floor {
                let blk = if y < GROUND_Y - 2 {
                    rock(i, y, j)
                } else {
                    STONE_BRICKS
                };
                d.add(i, y, j, b(blk));
            }
            d.add(i, floor - 1, j, b(STONE_BRICKS));
            if edge {
                // Terrace parapet with piers and lamps.
                d.add(i, floor, j, b(WALL));
                if (u.round() as i32).rem_euclid(6) == 0 {
                    d.add(i, floor + 1, j, b(WALL));
                    d.add(i, floor + 2, j, b(LANTERN));
                } else {
                    d.add(i, floor + 1, j, Part::Joined(DIORITE_WALL));
                }
            }
        }
    }
    // Lamp posts in the upper court.
    for (u, v) in [
        (-28.0, -8.0),
        (-28.0, 4.0),
        (-12.0, -5.0),
        (-12.0, 6.0),
        (3.0, -2.0),
        (3.0, 6.0),
        (-52.0, -8.0),
        (-52.0, 8.0),
    ] {
        let (i, j) = col(u, v);
        let y = (LOW - 1..F + 3).find(|&y| d.empty(i, y, j)).unwrap_or(F);
        d.set(i, y, j, Part::Joined(STONE_BRICK_WALL));
        d.set(i, y + 1, j, Part::Joined(STONE_BRICK_WALL));
        d.set(i, y + 2, j, b(LANTERN));
    }
    // Rock shouldering out from the foot of the walls, never on the east where the road arrives.
    let mut foot: Vec<(i32, i32)> =
        d.g.cells
            .keys()
            .filter(|k| k.1 == GROUND_Y)
            .map(|k| (k.0, k.2))
            .collect();
    for ring in 1..=3 {
        let mut next = Vec::new();
        for &(i, j) in &foot {
            for side in Dir::ALL {
                let (dx, dz) = side.step();
                let (ci, cj) = (i + dx, j + dz);
                let (u, _) = uv(ci, cj);
                if u < -60.0 || !d.empty(ci, GROUND_Y, cj) || !d.empty(ci, 0, cj) {
                    continue;
                }
                let h = GROUND_Y + 4 - 2 * ring + (hash(ci / 2, 1, cj / 2) % 4) as i32 - 1;
                for y in 0..h.max(1) {
                    d.add(ci, y, cj, b(rock(ci, y, cj)));
                }
                next.push((ci, cj));
            }
        }
        foot = next;
    }
}

/// The gate: an arched passage through the middle of the gatehouse with arms above it.
fn gateway(d: &mut D) {
    let mut u = -73.0;
    while u <= -61.0 {
        for v10 in -20..=20 {
            let v = f64::from(v10) / 10.0;
            let (i, j) = col(u, v);
            for y in LOW..LOW + 5 {
                if y < LOW + 4 || v.abs() < 1.0 {
                    d.g.clear(i, y, j);
                }
            }
            d.add(i, LOW - 1, j, b(STONE_BRICKS));
        }
        u += 0.4;
    }
    for (u, face) in [(-71.6, AXIS + 180.0), (-62.4, AXIS)] {
        let out = dir(face);
        let (dx, dz) = out.step();
        for v10 in -30..=30 {
            let v = f64::from(v10) / 10.0;
            let (mut i, mut j) = col(u, v);
            while !d.empty(i + dx, LOW + 7, j + dz) {
                (i, j) = (i + dx, j + dz);
            }
            while d.empty(i, LOW + 7, j) {
                (i, j) = (i - dx, j - dz);
            }
            // Stone surround of the arch and the carved arms over it.
            d.set(i, LOW + 5, j, b(WALL));
            if v.abs() > 2.0 {
                for y in LOW..LOW + 5 {
                    d.set(i, y, j, b(WALL));
                }
                d.add(i + dx, LOW + 3, j + dz, b(LANTERN));
                d.add(
                    i + dx,
                    LOW + 4,
                    j + dz,
                    Part::Slab(SMOOTH_QUARTZ_SLAB, false),
                );
            }
            if v.abs() < 1.3 {
                d.set(i, LOW + 6, j, b(CHISELED_SANDSTONE));
                d.set(
                    i,
                    LOW + 7,
                    j,
                    b(if v.abs() < 0.5 {
                        GOLD_BLOCK
                    } else {
                        CHISELED_SANDSTONE
                    }),
                );
            }
        }
    }
}

fn design() -> D {
    let mut d = D::default();
    massing(&mut d);
    facades(&mut d);
    dormers(&mut d);
    towers(&mut d);
    balconies(&mut d);
    gable_tips(&mut d);
    grounds(&mut d);
    gateway(&mut d);
    // A hood mould whose wall a later opening took would hang in the air.
    let loose: Vec<_> =
        d.g.cells
            .keys()
            .filter(|&&(i, y, j)| {
                d.empty(i, y - 1, j)
                    && d.empty(i, y + 1, j)
                    && Dir::ALL
                        .iter()
                        .all(|s| d.empty(i + s.step().0, y, j + s.step().1))
            })
            .copied()
            .collect();
    for (i, y, j) in loose {
        d.g.clear(i, y, j);
    }
    d
}

/// The design sampled out to one block per metre.
fn model() -> Grid {
    let d = design().g;
    let mut columns: std::collections::BTreeMap<(i32, i32), Vec<(i32, Part)>> = Default::default();
    for (&(i, y, j), &p) in &d.cells {
        columns.entry((i, j)).or_default().push((y, p));
    }
    let mut g = Grid::default();
    for x in 0..2 * OX {
        let i = ((f64::from(x - OX) + 0.5) * K).floor() as i32 + DI;
        for z in 0..2 * OZ {
            let j = ((f64::from(z - OZ) + 0.5) * K).floor() as i32 + DJ;
            for &(y, p) in columns.get(&(i, j)).into_iter().flatten() {
                g.set(x, y, z, p);
            }
        }
    }
    g
}

pub fn build() -> PalettizedSchematic {
    finish(&model())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn height_matches() {
        let g = model();
        let ymax = g.cells.keys().map(|k| k.1).max().unwrap();
        assert_eq!(ymax + 1 - GROUND_Y, HEIGHT);
    }
}
