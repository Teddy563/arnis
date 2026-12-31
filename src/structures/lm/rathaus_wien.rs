//! Wiener Rathaus (Vienna City Hall, Q686468), x east, y up, z south.
//!
//! Sources: OSM relation 11101 (outline 127 x 156 m on an 11 degree turn, seven inner rings = the
//! courtyards) and its building:part ways (hall roof 46 m, corner pavilions 44 m, side and rear
//! blocks 42-48 m, four front towers 58 m, main tower 98 m); de.wikipedia.org/wiki/Wiener_Rathaus
//! (152 x 127 m, tower 98 m, 103.3 m with the Rathausmann, great hall 71 x 20 m, slate roofs, Leitha
//! limestone); storey heights read off photographs on Wikimedia Commons (est., within a metre).
//!
//! The building stands 11 degrees off the block grid and the map lays 0.868 blocks to the metre at
//! Vienna, so a model drawn in metres and turned would lose every eighth column of its facades.
//! It is drawn instead in the blocks it ends up as: a frame U (out of the main front) by V (south
//! along it), laid on the grid by two shears whose steps all fall on window piers. `build` then
//! repeats columns so that the placement's shrink merges exactly those again (`widen`).

use super::kit::*;
use std::collections::{BTreeMap, HashMap};

pub const LAT: f64 = 48.2108342;
pub const LON: f64 = 16.3572167;
/// Mapped parts without the building's own `wikidata`.
pub const OSM_IDS: &[(&str, u64)] = &[
    ("relation", 11101),
    ("way", 244872389),
    ("way", 244872390),
    ("way", 1075908162),
    ("way", 1022060455),
    ("way", 1022060456),
    ("way", 1022060457),
    ("way", 1022060458),
    ("way", 1022060459),
    ("way", 1022060460),
    ("way", 1022060461),
    ("way", 1022060462),
    ("way", 1022060463),
    ("way", 1022060464),
    ("way", 1022060465),
    ("way", 1022060466),
    ("way", 522804085),
    ("way", 522804087),
    ("way", 522804093),
    ("way", 1022557537),
    ("way", 1022557538),
    ("way", 1022557539),
    ("way", 1022557540),
    ("way", 1022557541),
    ("way", 1022557542),
    ("way", 1022557543),
    ("way", 1022557544),
    ("way", 1022557545),
    ("way", 1022557546),
    ("way", 1022557547),
    ("way", 1022557548),
    ("way", 1022557549),
    ("way", 1022557550),
    ("way", 1022557551),
    ("way", 1022557552),
    ("way", 1022557553),
    ("way", 1022557554),
    ("way", 1075615303),
    ("way", 1075615304),
    ("way", 1075615305),
    ("way", 1075615306),
    ("way", 1075617697),
    ("way", 1075617699),
    ("way", 1075908163),
    ("way", 1075908164),
    ("way", 1075908165),
];
pub const ANCHOR_X: f64 = 90.0;
pub const ANCHOR_Z: f64 = 110.0;
pub const GROUND_Y: i32 = 0;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
pub const SUPPRESS_HALF_X: f64 = 88.0;
pub const SUPPRESS_HALF_Z: f64 = 92.0;
pub const REACH_M: i32 = 112;
pub const HEIGHT: i32 = 105;

/// Blocks per metre the placement will use here (`landmarks::ground_scale`).
const SCALE: f64 = 0.868;
/// Added to the frame's x and z so every cell is positive.
const OFF: i32 = 100;
/// z of the main front's middle, the axis the window rhythm mirrors on.
const MID: i32 = 10;

const WALL: Block = SMOOTH_SANDSTONE;
/// Piers and buttresses: ivory, as plain sandstone turns green in the blue light of dusk.
const PIER: Block = BONE_BLOCK;
const RUST: Block = CUT_SANDSTONE;
const TRIM: Block = SMOOTH_QUARTZ;
const ARCH: Block = SMOOTH_QUARTZ_STAIRS;
const WALL_STAIR: Block = SMOOTH_SANDSTONE_STAIRS;
const LEDGE: Block = SMOOTH_QUARTZ_SLAB;
const SHAFT: Block = SANDSTONE_WALL;
const CARVED: Block = CHISELED_SANDSTONE;
const SLATE: Block = DEEPSLATE_TILES;
const SLATE_SLAB: Block = DEEPSLATE_TILE_SLAB;
const PAVING: Block = POLISHED_ANDESITE;
const LAMP: Block = GLOWSTONE;
const VERDIGRIS: Block = WAXED_OXIDIZED_COPPER;

/// Eaves (top layer of the walls) of the wings, the raised blocks and the corner pavilions.
const WING_EAVE: i32 = 27;
const HIGH_EAVE: i32 = 36;

/// The arcaded front between the towers.
const MAIN_FRONT: Face = Face {
    out: Dir::E,
    line: 64,
};

/// How far a row `s` from the front's middle is set back: a turn of 11 degrees in steps on piers.
fn sx(z: i32) -> i32 {
    const STEPS: [i32; 17] = [
        5, 8, 12, 16, 24, 28, 32, 40, 44, 48, 56, 60, 64, 68, 76, 80, 84,
    ];
    let s = z - MID;
    let n = STEPS.iter().filter(|&&t| s.abs() >= t).count() as i32;
    2 + s.signum() * n
}

/// How far a column `u` is shifted south by the turn, in steps on the piers of the side fronts.
fn sz(u: i32) -> i32 {
    const STEPS: [i32; 12] = [4, 8, 12, 20, 24, 28, 36, 40, 44, 52, 56, 60];
    if u < 0 {
        return -1 - STEPS[1..9].iter().filter(|&&t| -u >= t).count() as i32;
    }
    STEPS.iter().filter(|&&t| u >= t).count() as i32
}

/// Frame cell to grid cell and back.
fn lay(u: i32, v: i32) -> (i32, i32) {
    let z = v + sz(u);
    (u - sx(z), z)
}
fn frame(x: i32, z: i32) -> (i32, i32) {
    let u = x + sx(z);
    (u, z - sz(u))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mass {
    Wing,
    Hall,
    Rear,
    Side,
    Corner,
}

impl Mass {
    fn eave(self) -> i32 {
        match self {
            Mass::Wing | Mass::Corner => WING_EAVE,
            _ => HIGH_EAVE,
        }
    }
}

/// Courtyards (U from, to, V from, to; ends open) of the seven inner rings.
const COURTS: [[i32; 4]; 7] = [
    [-29, 41, -17, 12],
    [-33, -10, -52, -34],
    [0, 13, -52, -34],
    [23, 42, -52, -34],
    [-33, -11, 29, 47],
    [0, 13, 29, 47],
    [23, 42, 29, 47],
];

fn within(r: [i32; 4], u: i32, v: i32) -> bool {
    u >= r[0] && u < r[1] && v >= r[2] && v < r[3]
}

fn in_court(u: i32, v: i32) -> bool {
    COURTS.iter().any(|&r| within(r, u, v))
}

/// What stands on a frame cell.
fn mass(u: i32, v: i32) -> Option<Mass> {
    if in_court(u, v) {
        return None;
    }
    // The front block follows the front's own rows, so that it mirrors on the tower.
    if (56..65).contains(&u) && (v + sz(u) - MID).abs() <= 36 || within([41, 56, -36, 33], u, v) {
        return Some(Mass::Hall);
    }
    if within([-53, -41, -19, 14], u, v) {
        return Some(Mass::Rear);
    }
    if within([-7, 20, 52, 65], u, v) || within([-7, 20, -70, -57], u, v) {
        return Some(Mass::Side);
    }
    if within([51, 62, 54, 64], u, v)
        || within([51, 62, -69, -57], u, v)
        || within([-50, -38, 53, 64], u, v)
        || within([-50, -38, -69, -58], u, v)
    {
        return Some(Mass::Corner);
    }
    within([-49, 61, -68, 63], u, v).then_some(Mass::Wing)
}

/// One flat front: the way it looks, the frame line its face stands on, and for a front along V
/// the grid rows, for one along U the frame columns.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
struct Face {
    out: Dir,
    line: i32,
}

struct Model {
    g: Grid,
}

impl Model {
    /// Grid cell of column `a` of a face, `d` cells out of its plane.
    fn at(face: Face, a: i32, d: i32) -> (i32, i32) {
        match face.out {
            Dir::E => (face.line + d - sx(a + MID), a + MID),
            Dir::W => (face.line - d - sx(a + MID), a + MID),
            Dir::S => (a - sx(face.line + sz(a)), face.line + sz(a) + d),
            Dir::N => (a - sx(face.line + sz(a)), face.line + sz(a) - d),
        }
    }

    fn put(&mut self, face: Face, a: i32, y: i32, d: i32, p: Part) {
        let (x, z) = Self::at(face, a, d);
        self.g.set(x + OFF, y, z + OFF, p);
    }

    fn cut(&mut self, face: Face, a: i32, y: i32, d: i32) {
        let (x, z) = Self::at(face, a, d);
        self.g.clear(x + OFF, y, z + OFF);
    }

    fn set(&mut self, x: i32, y: i32, z: i32, p: Part) {
        self.g.set(x + OFF, y, z + OFF, p);
    }

    fn free(&self, x: i32, y: i32, z: i32) -> bool {
        self.g.get(x + OFF, y, z + OFF).is_none()
    }
}

/// A column of a bay: `r` 0 is the pier, 1 to 3 the opening; `lo` and `hi` are the ways to the jambs.
#[derive(Clone, Copy)]
struct Col {
    face: Face,
    a: i32,
    r: i32,
    lo: Dir,
    hi: Dir,
}

impl Col {
    fn jamb(&self) -> Dir {
        if self.r == 1 {
            self.lo
        } else {
            self.hi
        }
    }
    fn side(&self) -> bool {
        self.r == 1 || self.r == 3
    }
    fn inward(&self) -> Dir {
        self.face.out.back()
    }
}

/// The stonework of a traceried window in one column: layer over the sill, plane, part.
fn rose(side: bool, jamb: Dir) -> Vec<(i32, i32, Part)> {
    if side {
        vec![
            (5, -1, hung(ARCH, jamb)),
            (7, -1, Part::Joined(SHAFT)),
            (9, -1, hung(ARCH, jamb)),
            (9, 0, hung(ARCH, jamb)),
            (10, -1, b(TRIM)),
            (10, 0, b(TRIM)),
        ]
    } else {
        let mut out: Vec<_> = (0..=8).map(|y| (y, -1, Part::Joined(SHAFT))).collect();
        out[5].2 = b(TRIM);
        out.push((10, 0, Part::Slab(LEDGE, true)));
        out
    }
}

/// The ways along a face to lower and higher columns.
fn along(out: Dir) -> (Dir, Dir) {
    match out {
        Dir::E | Dir::W => (Dir::N, Dir::S),
        _ => (Dir::W, Dir::E),
    }
}

/// The regular bay a column falls in: piers every four cells, mirrored on the front's middle.
fn regular(face: Face, a: i32) -> Col {
    let (lo, hi) = along(face.out);
    let mirrored = matches!(face.out, Dir::E | Dir::W) && a < 0;
    let r = if mirrored {
        (-a).rem_euclid(4)
    } else {
        a.rem_euclid(4)
    };
    let (lo, hi) = if mirrored { (hi, lo) } else { (lo, hi) };
    Col { face, a, r, lo, hi }
}

impl Model {
    fn c(&mut self, c: &Col, y: i32, d: i32, p: Part) {
        self.put(c.face, c.a, y, d, p);
    }

    /// An open cell in front of glass `deep` cells in.
    fn pane(&mut self, c: &Col, y: i32, deep: i32) {
        for d in (deep + 1)..=0 {
            self.cut(c.face, c.a, y, d);
        }
        self.c(c, y, deep, b(GLASS));
    }

    fn solid(&mut self, c: &Col, y: (i32, i32), block: Block) {
        let block = if c.r == 0 && block == WALL {
            PIER
        } else {
            block
        };
        for yy in y.0..=y.1 {
            for d in -2..=0 {
                self.c(c, yy, d, b(block));
            }
        }
    }

    /// A row of brackets, one in two, under a cornice that carries a balustrade with posts on the piers.
    fn crown(&mut self, c: &Col, y: i32, d: i32) {
        if c.a.rem_euclid(2) == 0 {
            self.c(c, y - 1, d + 1, hung(ARCH, c.inward()));
        }
        self.c(c, y, d, b(TRIM));
        self.c(c, y, d + 1, b(TRIM));
        self.c(c, y, d + 2, Part::Slab(LEDGE, true));
        self.rail(c, y + 1, d + 1);
    }

    fn rail(&mut self, c: &Col, y: i32, d: i32) {
        if c.r == 0 {
            self.c(c, y, d, b(TRIM));
            self.c(c, y + 1, d, Part::Joined(SHAFT));
        } else {
            self.c(c, y, d, Part::Joined(SHAFT));
        }
    }

    fn statue(&mut self, c: &Col, y: i32, d: i32) {
        self.c(c, y, d, b(TRIM));
        self.c(c, y + 1, d, b(QUARTZ_PILLAR));
        self.c(c, y + 2, d, Part::Joined(SHAFT));
    }

    /// The five storeys of a wing front, up to its cornice; from `from` on, blind where `open` is false.
    fn wing(&mut self, c: &Col, from: i32, open: bool, crowned: bool) {
        self.solid(c, (from, 9.max(from - 1)), RUST);
        self.solid(c, (10.max(from), WING_EAVE), WALL);
        if from == 0 {
            self.solid(c, (0, 1), QUARTZ_BRICKS);
            for y in [5, 22] {
                self.c(c, y, 1, Part::Slab(LEDGE, true));
            }
            self.c(c, 10, 1, Part::Slab(LEDGE, true));
            self.c(c, 14, 1, hung(ARCH, c.inward()));
            if c.r == 0 {
                self.c(c, 18, 0, b(TRIM));
                self.c(c, 7, 0, b(TRIM));
            }
        }
        if open && from == 0 && c.r > 0 {
            let jamb = c.jamb();
            // Ground floor: one small arched window a bay.
            if c.r == 2 {
                self.pane(c, 2, -1);
                self.pane(c, 3, -1);
                self.c(c, 3, 0, Part::Slab(LEDGE, true));
            }
            self.c(c, 4, 0, b(TRIM));
            // Raised ground floor: twin arches.
            for y in 6..=8 {
                self.pane(c, y, -2);
                if c.r == 2 {
                    self.c(c, y, -1, Part::Joined(SHAFT));
                }
            }
            let head = if c.side() {
                hung(ARCH, jamb)
            } else {
                Part::Slab(LEDGE, true)
            };
            self.c(c, 8, 0, head);
            self.c(c, 9, 0, b(TRIM));
            // Half storey: two square windows.
            if c.side() {
                for y in 11..=13 {
                    self.pane(c, y, -1);
                }
            }
            // Main floor: twin lights under a pointed arch with a shield.
            for y in 15..=18 {
                self.pane(c, y, -2);
                if c.r == 2 {
                    self.c(c, y, -1, Part::Joined(SHAFT));
                } else if y == 18 {
                    self.c(c, y, -1, hung(WALL_STAIR, jamb));
                }
            }
            for y in 19..=20 {
                self.cut(c.face, c.a, y, 0);
            }
            self.c(c, 19, -1, b(if c.r == 2 { CARVED } else { WALL }));
            if c.side() {
                self.c(c, 20, 0, hung(ARCH, jamb));
            }
            self.c(c, 21, 0, b(TRIM));
            // Second floor: three arched lights.
            for y in 23..=25 {
                self.pane(c, y, -1);
            }
            self.c(
                c,
                25,
                0,
                if c.side() {
                    hung(ARCH, jamb)
                } else {
                    Part::Slab(LEDGE, true)
                },
            );
        }
        if crowned {
            self.crown(c, WING_EAVE, 0);
        }
    }

    /// The storey the raised blocks carry over the wings: arched windows behind a balustrade.
    fn gallery(&mut self, c: &Col, open: bool, high: bool) {
        self.solid(c, (WING_EAVE + 1, HIGH_EAVE), WALL);
        if high {
            self.c(c, 34, 0, b(TRIM));
        } else {
            self.c(c, WING_EAVE, 1, b(TRIM));
            self.c(c, WING_EAVE - 1, 1, hung(ARCH, c.inward()));
            self.rail(c, WING_EAVE + 1, 1);
            if c.r == 0 && c.a.rem_euclid(8) == 4 {
                self.statue(c, WING_EAVE + 1, 1);
            }
            if open && c.r > 0 {
                for y in 29..=33 {
                    self.pane(c, y, -2);
                    if c.r == 2 {
                        self.c(c, y, -1, Part::Joined(SHAFT));
                    }
                }
                self.c(
                    c,
                    33,
                    0,
                    if c.side() {
                        hung(ARCH, c.jamb())
                    } else {
                        Part::Slab(LEDGE, true)
                    },
                );
                self.c(c, 34, 0, b(TRIM));
            }
        }
        self.crown(c, HIGH_EAVE, 0);
    }

    /// A tall traceried window from sill `y`: two lancets, a rose with spokes, a pointed arch (twelve layers).
    fn tracery(&mut self, c: &Col, y: i32) {
        if c.r == 0 {
            return;
        }
        for yy in y..=y + 10 {
            self.pane(c, yy, -2);
        }
        for (yy, d, p) in rose(c.side(), c.jamb()) {
            self.c(c, y + yy, d, p);
        }
        self.c(c, y + 11, 0, b(TRIM));
    }

    /// An open pointed arch, layers 2 to 9, `deep` cells through.
    fn archway(&mut self, c: &Col, deep: i32) {
        for d in -deep..=0 {
            if c.r == 0 {
                continue;
            }
            for y in 2..=9 {
                self.cut(c.face, c.a, y, d);
            }
        }
        if c.r > 0 {
            if c.side() {
                self.c(c, 8, 0, hung(ARCH, c.jamb()));
                self.c(c, 9, 0, b(TRIM));
            }
            self.c(c, 10, 0, b(TRIM));
        }
    }

    /// The great hall's front: arcade, half storey, traceried windows, statues, gallery.
    fn hall(&mut self, c: &Col, tower: bool) {
        self.solid(c, (0, 11), RUST);
        self.solid(c, (12, HIGH_EAVE), WALL);
        self.archway(c, 4);
        if c.r == 0 {
            // A column of the arcade: base, shaft, capital.
            for d in -4..=-1 {
                for y in 2..=9 {
                    self.cut(c.face, c.a, y, d);
                }
            }
            self.c(c, 2, 0, b(TRIM));
            self.c(c, 7, 0, b(TRIM));
            self.c(c, 7, -1, hung(ARCH, c.face.out));
        }
        self.c(c, 1, 0, b(PAVING));
        // The wall behind the arcade, with lit doors and windows.
        let lit = c.r > 0 && !tower;
        for y in 0..=10 {
            self.c(
                c,
                y,
                -5,
                b(if lit && (3..=7).contains(&y) {
                    GLASS
                } else {
                    WALL
                }),
            );
        }
        for d in -4..=-1 {
            self.c(c, 1, d, b(PAVING));
            self.c(c, 10, d, b(if c.r == 2 && d == -2 { LAMP } else { WALL }));
        }
        self.c(c, 11, 1, Part::Slab(LEDGE, true));
        if c.side() {
            for y in 12..=14 {
                self.pane(c, y, -1);
            }
        }
        self.c(c, 15, 1, hung(ARCH, c.inward()));
        self.c(c, 16, 1, b(TRIM));
        self.rail(c, 17, 1);
        self.tracery(c, 17);
        if c.r == 0 {
            for y in 18..=25 {
                self.c(c, y, 1, Part::Joined(SHAFT));
            }
            self.c(c, 26, 1, hung(ARCH, c.inward()));
        }
        self.crown(c, 30, 0);
        if tower {
            return;
        }
        if c.r == 0 {
            self.statue(c, 31, 1);
        }
        // The gallery steps back one cell behind the statues.
        for y in 31..=34 {
            self.cut(c.face, c.a, y, 0);
        }
        if c.r > 0 {
            for y in 31..=34 {
                self.cut(c.face, c.a, y, -1);
                self.c(c, y, -2, b(GLASS));
            }
            if c.r == 2 {
                for y in 31..=34 {
                    self.c(c, y, -1, Part::Joined(SHAFT));
                }
            } else {
                self.c(c, 34, -1, hung(ARCH, c.jamb()));
            }
        }
        self.c(c, 35, -1, b(TRIM));
        self.c(c, 35, 0, hung(ARCH, c.inward()));
        self.c(c, 36, 0, b(TRIM));
        self.c(c, 36, 1, Part::Slab(LEDGE, true));
        self.rail(c, 37, 0);
    }

    /// The storeys of a seven-wide pavilion tower of the side and rear blocks (first column `a0`).
    fn pavilion(&mut self, face: Face, a0: i32) {
        let (lo, hi) = along(face.out);
        for i in 0..7 {
            let c = Col {
                face,
                a: a0 + i,
                r: if (2..5).contains(&i) { i - 1 } else { 0 },
                lo,
                hi,
            };
            self.wing(&c, 0, true, false);
            self.gallery(&c, true, false);
            if i == 0 || i == 6 {
                // Corner buttresses with a statue on each.
                for y in 0..=WING_EAVE {
                    self.c(&c, y, 1, b(if y < 10 { RUST } else { PIER }));
                }
                for y in [1, 5, 10, 14, 22] {
                    self.c(&c, y, 1, b(TRIM));
                }
                self.statue(&c, WING_EAVE + 1, 1);
            }
            if (1..6).contains(&i) {
                self.c(&c, 14, 1, b(TRIM));
                self.c(&c, 15, 1, Part::Joined(SHAFT));
            }
            if (2..5).contains(&i) {
                self.c(&c, 13, 1, hung(ARCH, c.inward()));
                self.cut(face, c.a, 15, 1);
                self.c(&c, 14, 2, b(TRIM));
                self.c(&c, 15, 2, Part::Joined(SHAFT));
            }
        }
    }
}

/// Chebyshev distance of every cell of `inside` to the nearest cell outside it.
fn depth(
    inside: &HashMap<(i32, i32), Mass>,
    same: impl Fn(Mass, Option<Mass>) -> bool,
) -> HashMap<(i32, i32), i32> {
    let mut out: HashMap<(i32, i32), i32> = HashMap::new();
    for (&(x, z), &m) in inside {
        let mut r = 1;
        while r < 14 {
            let ring = (-r..=r).flat_map(|i| [(i, -r), (i, r), (-r, i), (r, i)]);
            if ring
                .into_iter()
                .any(|(dx, dz)| !same(m, inside.get(&(x + dx, z + dz)).copied()))
            {
                break;
            }
            r += 1;
        }
        out.insert((x, z), r);
    }
    out
}

/// Slate stairs at the foot of every step two or more cells high, which turn the steps into slopes.
fn skirts(m: &mut Model, top: &HashMap<(i32, i32), i32>) {
    for (&(x, z), &h) in top {
        let up = Dir::ALL.into_iter().find(|d| {
            let (dx, dz) = d.step();
            top.get(&(x + dx, z + dz)).is_some_and(|&n| n >= h + 2)
        });
        if let Some(d) = up.filter(|_| m.free(x, h + 1, z)) {
            m.set(x, h + 1, z, stair(DEEPSLATE_TILE_STAIRS, d));
        }
    }
}

fn roof(m: Mass, t: i32) -> i32 {
    let pick = |rise: &[i32]| rise[(t as usize).min(rise.len() - 1)];
    m.eave()
        + match m {
            Mass::Wing => pick(&[0, 1, 3, 5, 6, 6, 7, 7, 8]),
            Mass::Hall => pick(&[0, 1, 3, 5, 7, 9, 10, 10, 10, 11]),
            Mass::Rear | Mass::Side => pick(&[0, 2, 4, 6]),
            Mass::Corner => pick(&[0, 1, 2]),
        }
}

fn walls_and_roofs(m: &mut Model) {
    let mut cells: HashMap<(i32, i32), Mass> = HashMap::new();
    for z in -95..95 {
        for x in -90..90 {
            let (u, v) = frame(x, z);
            if let Some(k) = mass(u, v) {
                cells.insert((x, z), k);
            } else if in_court(u, v) {
                m.set(x, 0, z, b(PAVING));
            }
        }
    }
    let to_sky = depth(&cells, |_, n| n.is_some());
    let to_edge = depth(&cells, |m, n| n == Some(m));
    let mut top: HashMap<(i32, i32), i32> = HashMap::new();
    for (&at, &k) in &cells {
        let t = if k == Mass::Wing {
            to_sky[&at]
        } else {
            to_edge[&at]
        } - 1;
        top.insert(at, roof(k, t));
    }
    for (&(x, z), &k) in &cells {
        let floors: &[i32] = match k {
            Mass::Hall => &[1, 10, 16, 30],
            Mass::Rear => &[0, 5, 10, 16, 28],
            Mass::Side => &[0, 10, 14, 22, 27],
            _ => &[0, 5, 10, 14, 22],
        };
        for &y in floors {
            m.set(x, y, z, b(if y < 2 { PAVING } else { WALL }));
        }
        m.set(x, 0, z, b(PAVING));
        let h = top[&(x, z)];
        let low = [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .iter()
            .filter_map(|&(dx, dz)| top.get(&(x + dx, z + dz)))
            .min()
            .map_or(h, |&n| n.min(h))
            .max(k.eave());
        for y in low..=h {
            m.set(x, y, z, b(SLATE));
        }
    }
    skirts(m, &top);
    // Iron cresting along the upper edge of every roof.
    for (&(x, z), &k) in &cells {
        let t = if k == Mass::Wing {
            to_sky[&(x, z)]
        } else {
            to_edge[&(x, z)]
        } - 1;
        let edge = match k {
            Mass::Wing | Mass::Rear | Mass::Side => 3,
            Mass::Hall => 6,
            Mass::Corner => continue,
        };
        let y = top[&(x, z)] + 1;
        if t == edge && m.free(x, y, z) {
            m.set(x, y, z, Part::Joined(IRON_BARS));
        }
    }

    // Every outer and court front, found from the plan: columns by face, in runs.
    let mut faces: BTreeMap<Face, BTreeMap<i32, (Mass, i32)>> = BTreeMap::new();
    for (&(x, z), &k) in &cells {
        let (u, v) = frame(x, z);
        for out in Dir::ALL {
            let (du, dv) = out.step();
            let beside = mass(u + du, v + dv);
            let from = match beside {
                None => 0,
                Some(n) if n.eave() < k.eave() => WING_EAVE + 1,
                Some(_) => continue,
            };
            let (line, a) = if du != 0 { (u, z - MID) } else { (v, u) };
            faces
                .entry(Face { out, line })
                .or_default()
                .insert(a, (k, from));
        }
    }
    for (&face, columns) in &faces {
        for (&a, &(k, from)) in columns {
            if face == MAIN_FRONT {
                continue; // drawn by `main_front`
            }
            let c = regular(face, a);
            let run = |i: i32| columns.get(&i).is_some_and(|q| *q == (k, from));
            // A window needs its whole bay and a pier cell on both sides in the run.
            let step = if c.a < 0 && matches!(face.out, Dir::E | Dir::W) {
                -1
            } else {
                1
            };
            let open = c.r > 0 && (0..=4).all(|i| run(a + (i - c.r) * step));
            let high = k.eave() == HIGH_EAVE;
            if from == 0 {
                m.wing(&c, 0, open, !high);
            }
            if high {
                m.gallery(&c, open, from > 0);
            }
            if from == 0 && open && c.r == 2 {
                // Lamps in the ceilings behind about two windows in three.
                for (i, y) in [(0, 5), (1, 10), (2, 14), (3, 22), (4, 27)] {
                    if (a * 7 + i * 5 + face.line * 3).rem_euclid(11) < 7 {
                        m.put(face, a, y, -4, b(LAMP));
                    }
                }
            }
            if k != Mass::Corner && open && c.r == 2 && (high || a.rem_euclid(8) < 4) {
                dormer(m, face, a, k.eave() + 2);
            }
        }
    }
}

/// A small gabled dormer on the steep slope, every other one lit.
fn dormer(m: &mut Model, face: Face, a: i32, y: i32) {
    let (lo, hi) = along(face.out);
    m.put(face, a, y, -1, b(SLATE));
    m.put(face, a, y + 1, -1, b(GLASS));
    m.put(
        face,
        a,
        y + 1,
        -2,
        b(if a.rem_euclid(16) < 8 { LAMP } else { SLATE }),
    );
    m.put(face, a, y + 2, -1, Part::Slab(SLATE_SLAB, false));
    m.put(face, a, y + 2, -2, b(SLATE));
    for (i, to) in [(-1, hi), (1, lo)] {
        m.put(face, a + i, y, -1, b(SLATE));
        m.put(face, a + i, y + 1, -1, stair(DEEPSLATE_TILE_STAIRS, to));
    }
}

/// The arcaded block of the main front between and with its four side towers.
fn main_front(m: &mut Model) {
    let front = MAIN_FRONT;
    for a in -36..=36i32 {
        let c = regular(front, a);
        let in_tower = (16..=20).contains(&a.abs()) || a.abs() >= 32;
        if !in_tower && a.abs() > 3 {
            m.hall(&c, false);
            if c.r == 2 {
                // The hall's chandeliers, one behind each window.
                for y in 25..=29 {
                    m.put(front, a, y, -6, b(IRON_CHAIN));
                }
                for y in 18..=24 {
                    m.put(
                        front,
                        a,
                        y,
                        -6,
                        b(if y == 24 || y == 19 { LAMP } else { IRON_CHAIN }),
                    );
                }
                m.put(front, a, 16, -4, b(LAMP));
                m.put(front, a, 36, -4, b(LAMP));
                m.put(front, a, 10, -6, b(LAMP));
            }
            if c.r == 2 {
                m.put(front, a, 30, 0, b(LAMP));
                m.put(front, a, 31, 0, Part::Slab(LEDGE, false));
                dormer(m, front, a, Mass::Hall.eave() + 2);
            }
        }
    }
    for at in [-34, -18, 18, 34] {
        side_tower(m, at);
    }
}

/// One of the four front towers: a bay of the hall front with buttresses, an octagon, a lantern, a spire.
fn side_tower(m: &mut Model, at: i32) {
    let face = Face {
        out: Dir::E,
        line: 65,
    };
    let (lo, hi) = along(Dir::E);
    for j in -2..=2 {
        let c = Col {
            face,
            a: at + j,
            r: if j.abs() == 2 { 0 } else { j + 2 },
            lo,
            hi,
        };
        m.hall(&c, true);
        if j.abs() == 2 {
            for y in 0..=30 {
                m.c(&c, y, 0, b(if y < 12 { RUST } else { PIER }));
                m.c(&c, y, 1, b(if y < 12 { RUST } else { PIER }));
            }
            for y in [2, 7, 11, 16, 22, 30] {
                m.c(&c, y, 1, b(TRIM));
            }
            m.statue(&c, 31, 1);
        } else {
            // The balcony swings out one more cell.
            m.c(&c, 15, 2, hung(ARCH, Dir::W));
            m.c(&c, 16, 2, b(TRIM));
            m.c(&c, 17, 2, Part::Joined(SHAFT));
            m.cut(face, c.a, 17, 1);
            m.put(face, c.a, 24, -5, b(LAMP));
            m.put(face, c.a, 19, -5, b(LAMP));
            m.put(face, c.a, 14, -4, b(LAMP));
        }
    }
    let (cx, cz) = Model::at(
        Face {
            out: Dir::E,
            line: 63,
        },
        at,
        0,
    );
    // The square storey over the cornice, open on all sides between corner piers.
    for i in -2..=2i32 {
        for k in -2..=2i32 {
            let ring = i.abs().max(k.abs()) == 2;
            for y in 31..=36 {
                let pier = i.abs() == 2 && k.abs() == 2;
                let head = y >= 35;
                if ring && (pier || head) {
                    m.set(cx + i, y, cz + k, b(if y == 35 { TRIM } else { WALL }));
                } else if ring && (i == 0 || k == 0) {
                    m.set(cx + i, y, cz + k, Part::Joined(SHAFT));
                } else {
                    m.g.clear(cx + i + OFF, y, cz + k + OFF);
                }
            }
            m.set(cx + i, 30, cz + k, b(if ring { TRIM } else { LAMP }));
        }
    }
    for i in -3..=3i32 {
        for k in -3..=3i32 {
            let ring = i.abs().max(k.abs());
            let corner = i.abs() == 3 && k.abs() == 3;
            m.set(cx + i, 37, cz + k, b(TRIM));
            if ring == 3 {
                let out = if i.abs() == 3 {
                    if i > 0 {
                        Dir::E
                    } else {
                        Dir::W
                    }
                } else if k > 0 {
                    Dir::S
                } else {
                    Dir::N
                };
                m.set(cx + i, 36, cz + k, hung(ARCH, out.back()));
                m.set(
                    cx + i,
                    38,
                    cz + k,
                    if corner { b(TRIM) } else { Part::Joined(SHAFT) },
                );
                if corner {
                    m.set(cx + i, 39, cz + k, Part::Joined(SHAFT));
                }
            }
        }
    }
    octagon(m, (cx, cz), 2, (38, 47), true);
    for (i, k) in [(-2, -2), (-2, 2), (2, -2), (2, 2)] {
        pinnacle(m, cx + i, cz + k, 38, 43);
        pinnacle(m, cx + i / 2 * 2, cz + k / 2, 48, 49);
        pinnacle(m, cx + i / 2, cz + k / 2 * 2, 48, 49);
    }
    octagon(m, (cx, cz), 1, (48, 53), true);
    crown_spire(m, (cx, cz), 54, 58);
    m.set(
        cx,
        59,
        cz,
        Part::Slab(WAXED_OXIDIZED_CUT_COPPER_SLAB, false),
    );
    m.set(cx, 60, cz, b(LIGHTNING_ROD));
}

/// A gabled post: stone, then a thin shaft.
fn pinnacle(m: &mut Model, x: i32, z: i32, from: i32, to: i32) {
    for y in from..=to {
        m.set(
            x,
            y,
            z,
            if y + 2 < to {
                b(PIER)
            } else if y + 2 == to {
                b(TRIM)
            } else {
                Part::Joined(SHAFT)
            },
        );
    }
}

/// An open eight-sided storey of half width `r`: a slit in each main side, a lamp inside, a cornice
/// on top with a parapet round the next one.
fn octagon(m: &mut Model, at: (i32, i32), r: i32, y: (i32, i32), slits: bool) {
    let inside =
        |i: i32, k: i32| i.abs() <= r && k.abs() <= r && (r < 2 || i.abs() + k.abs() <= r + r / 2);
    for i in -r..=r {
        for k in -r..=r {
            if !inside(i, k) {
                continue;
            }
            let edge = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                .iter()
                .any(|&(a, c)| !inside(i + a, k + c));
            for yy in y.0..=y.1 {
                let slit = slits && (i == 0 || k == 0) && yy > y.0 + 1 && yy < y.1 - 1;
                let part = if yy == y.1 {
                    Some(b(TRIM))
                } else if !edge {
                    (yy == y.0 || yy == y.1 - 1).then_some(b(LAMP))
                } else if slit {
                    None
                } else {
                    Some(b(if yy == y.1 - 1 { TRIM } else { WALL }))
                };
                match part {
                    Some(p) => m.set(at.0 + i, yy, at.1 + k, p),
                    None => m.g.clear(at.0 + i + OFF, yy, at.1 + k + OFF),
                }
            }
        }
    }
    if r < 3 {
        return;
    }
    // The cornice reaches out half a cell round the storey's top.
    for i in -r - 1..=r + 1 {
        for k in -r - 1..=r + 1 {
            let touches = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                .iter()
                .any(|&(a, c)| inside(i + a, k + c));
            if !inside(i, k) && touches && m.free(at.0 + i, y.1, at.1 + k) {
                m.set(at.0 + i, y.1, at.1 + k, Part::Slab(LEDGE, true));
            }
        }
    }
}

/// The solid tip over the last open storey: a post in a ring of thin shafts, then a shaft alone.
fn crown_spire(m: &mut Model, at: (i32, i32), from: i32, to: i32) {
    for (i, k) in [(-1, -1), (-1, 1), (1, -1), (1, 1)] {
        m.set(at.0 + i, from, at.1 + k, Part::Joined(SHAFT));
    }
    for (i, k) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
        m.set(at.0 + i, from, at.1 + k, b(WALL));
        m.set(at.0 + i, from + 1, at.1 + k, Part::Joined(SHAFT));
    }
    for y in from..=to {
        m.set(
            at.0,
            y,
            at.1,
            if y < to { b(WALL) } else { Part::Joined(SHAFT) },
        );
    }
}

/// The main tower, square to the grid on the front's axis.
fn main_tower(m: &mut Model) {
    let (cx, cz) = (67, MID);
    let r = 4;
    // One side's cell: `j` along it, `d` out of its plane.
    let on = |out: Dir, j: i32, d: i32| -> (i32, i32) {
        let (dx, dz) = out.step();
        let (ax, az) = along(out).1.step();
        (cx + dx * (r + d) + ax * j, cz + dz * (r + d) + az * j)
    };
    for i in -r..=r {
        for k in -r..=r {
            let ring = i32::max(i.abs(), k.abs());
            for y in 0..=66 {
                let pier = i.abs() >= 2 && k.abs() >= 2;
                let floor = [1, 10, 16, 30, 38, 39, 57, 58, 66].contains(&y);
                let part = if floor && ring < 4 {
                    Some(b(if [10, 30, 39, 57].contains(&y) && ring <= 1 {
                        LAMP
                    } else {
                        TRIM
                    }))
                } else if pier || ring == 4 || (ring == 3 && !(40..=54).contains(&y)) {
                    Some(b(if y < 12 {
                        RUST
                    } else {
                        if pier {
                            PIER
                        } else {
                            WALL
                        }
                    }))
                } else {
                    None
                };
                match part {
                    Some(p) => m.set(cx + i, y, cz + k, p),
                    None => m.g.clear(cx + i + OFF, y, cz + k + OFF),
                }
            }
        }
    }
    for out in Dir::ALL {
        let back = out.back();
        let (lo, hi) = along(out);
        let low = out != Dir::W;
        for j in -r..=r {
            let mut put = |y: i32, d: i32, p: Part| {
                let (x, z) = on(out, j, d);
                m.set(x, y, z, p);
            };
            // Buttresses two cells wide on the corners, up to the clock storey.
            if j.abs() >= 3 && low {
                for y in 0..=37 {
                    put(y, 1, b(if y < 12 { RUST } else { PIER }));
                }
                for y in [2, 7, 11, 16, 23, 30] {
                    put(y, 1, b(TRIM));
                }
                if j.abs() == 4 && out == Dir::E {
                    for y in 0..=11 {
                        put(y, 2, b(if y == 11 || y == 2 { TRIM } else { RUST }));
                    }
                    put(12, 2, b(QUARTZ_PILLAR));
                    put(13, 2, Part::Joined(SHAFT));
                    put(14, 2, b(LANTERN));
                }
            }
            if j.abs() >= 3 {
                for y in 40..=56 {
                    put(y, 1, b(if y == 51 { TRIM } else { PIER }));
                }
            }
            let narrow = j.abs() <= 1;
            let jamb = if j < 0 { lo } else { hi };
            if low {
                for y in [11, 30] {
                    put(y, 1, b(TRIM));
                }
                if narrow {
                    put(12, 0, b(TRIM));
                    put(13, 0, b(CARVED));
                    put(14, 0, b(CARVED));
                    put(16, 1, b(TRIM));
                    put(16, 2, b(TRIM));
                    put(15, 2, hung(ARCH, back));
                    put(15, 1, b(TRIM));
                    put(17, 2, Part::Joined(SHAFT));
                }
                if j.abs() == 2 {
                    put(16, 1, b(TRIM));
                    put(17, 1, Part::Joined(SHAFT));
                }
                // The niches with their statues over the hall's cornice.
                if j == 0 || j.abs() == 2 {
                    put(36, 0, b(TRIM));
                    put(32, 0, b(TRIM));
                    put(33, 0, b(QUARTZ_PILLAR));
                    put(34, 0, Part::Joined(SHAFT));
                }
                if j.abs() == 1 {
                    put(35, 1, hung(ARCH, back));
                }
            }
            // The cornices with their balustrades.
            for (y, reach) in [(38, 2), (57, 1)] {
                put(y, reach, b(TRIM));
                put(y - 1, reach, hung(ARCH, back));
                if reach == 2 {
                    put(y, 1, b(TRIM));
                }
                put(
                    y + 1,
                    reach,
                    if j.abs() == 4 {
                        b(TRIM)
                    } else {
                        Part::Joined(SHAFT)
                    },
                );
                if j.abs() == 4 {
                    put(y + 2, reach, Part::Joined(SHAFT));
                }
            }
            put(66, 1, hung(ARCH, back));
            put(67, 0, b(TRIM));
            put(
                68,
                0,
                if j.abs() == 4 {
                    b(TRIM)
                } else {
                    Part::Joined(SHAFT)
                },
            );
            // The clock, black with gilt hands at three, in a stone ring.
            let right = if matches!(out, Dir::E | Dir::N) {
                -j
            } else {
                j
            };
            for y in 58..=65 {
                let i = y - 62;
                let far = i * i + j * j;
                if far <= 10 {
                    let hand = (right == 0 && (0..=2).contains(&i))
                        || (i == 0 && (1..=2).contains(&right));
                    put(
                        y,
                        0,
                        b(if hand {
                            GOLD_BLOCK
                        } else {
                            POLISHED_BLACKSTONE
                        }),
                    );
                } else if far <= 17 {
                    put(y, 0, b(TRIM));
                }
            }
            if j == 0 || j.abs() == 3 {
                put(67, 1, b(LAMP));
                put(68, 1, Part::Slab(LEDGE, false));
                put(67, 2, b(TRIM));
            }
            // Floodlights behind the balustrades, and thin shafts beside the openings.
            if j.abs() <= 2 {
                put(38, 1, b(LAMP));
                put(39, 1, Part::Slab(LEDGE, false));
            }
            if j.abs() == 3 {
                if low {
                    put(17, 2, b(LANTERN));
                    put(16, 2, b(TRIM));
                }
                put(39, 2, b(LANTERN));
                put(58, 1, b(LANTERN));
            }
            if j.abs() == 2 {
                for y in 41..=50 {
                    put(y, 1, Part::Joined(SHAFT));
                }
                if low {
                    for y in 18..=27 {
                        put(y, 1, Part::Joined(SHAFT));
                    }
                }
            }
            // Blind arcades: thin shafts under pointed heads on the corner piers, storey by storey.
            if j.abs() == 3 || j.abs() == 4 {
                let storeys: &[(i32, i32, i32)] = if low {
                    &[(18, 22, 2), (24, 29, 2), (41, 50, 2), (52, 55, 2)]
                } else {
                    &[(41, 50, 2), (52, 55, 2)]
                };
                for &(from, to, d) in storeys {
                    if j.abs() == 4 {
                        for y in from..to {
                            put(y, d, Part::Joined(SHAFT));
                        }
                    }
                    put(
                        to,
                        d,
                        if j.abs() == 4 {
                            b(TRIM)
                        } else {
                            hung(ARCH, if j < 0 { lo } else { hi })
                        },
                    );
                }
            }
            // A blind arcade under the clock's cornice and beside the dial.
            if j.abs() == 4 {
                for y in 60..=64 {
                    put(y, 1, Part::Joined(SHAFT));
                }
            }
            if j.abs() <= 2 {
                put(
                    55,
                    1,
                    if j.abs() == 1 {
                        b(TRIM)
                    } else {
                        hung(ARCH, back)
                    },
                );
            }
            // The tall belfry opening, clear through the tower.
            if narrow {
                for d in -1..=0 {
                    let (x, z) = on(out, j, d);
                    for y in 40..=53 {
                        m.g.clear(x + OFF, y, z + OFF);
                    }
                }
                let (x, z) = on(out, j, 0);
                if j == 0 {
                    for y in 40..=51 {
                        m.set(x, y, z, Part::Joined(SHAFT));
                    }
                    m.set(x, 46, z, b(TRIM));
                    m.set(x, 52, z, b(CARVED));
                    m.set(x, 53, z, b(TRIM));
                } else {
                    m.set(x, 46, z, hung(ARCH, jamb));
                    m.set(x, 40, z, Part::Joined(SHAFT));
                    m.set(x, 51, z, hung(ARCH, jamb));
                    m.set(x, 52, z, b(WALL));
                    m.set(x, 53, z, b(WALL));
                }
                m.set(x, 54, z, b(TRIM));
                m.set(x, 39, z, b(TRIM));
            }
            if j.abs() == 2 {
                let (x, z) = on(out, j, 0);
                for y in 50..=53 {
                    m.set(x, y, z, b(TRIM));
                }
            }
        }
        // Portal and traceried window of the three free sides, cut into the shaft.
        if low {
            for j in -1..=1i32 {
                let jamb = if j < 0 { lo } else { hi };
                for y in 2..=9 {
                    for d in -3..=0 {
                        let (x, z) = on(out, j, d);
                        m.g.clear(x + OFF, y, z + OFF);
                    }
                }
                let (x, z) = on(out, j, 0);
                if j != 0 {
                    m.set(x, 8, z, hung(ARCH, jamb));
                    m.set(x, 9, z, b(TRIM));
                }
                m.set(x, 10, z, b(TRIM));
                for y in 17..=27 {
                    for d in -3..=0 {
                        let (x, z) = on(out, j, d);
                        m.g.clear(x + OFF, y, z + OFF);
                    }
                    let (gx, gz) = on(out, j, -2);
                    m.set(gx, y, gz, b(GLASS));
                }
                for (y, d, p) in rose(j != 0, jamb) {
                    let (tx, tz) = on(out, j, d);
                    m.set(tx, 17 + y, tz, p);
                }
                m.set(x, 28, z, b(TRIM));
            }
        }
    }
    for y in [18, 24] {
        m.set(cx, y, cz, b(LAMP));
    }
    for y in 16..=30 {
        if m.free(cx, y, cz) {
            m.set(cx, y, cz, b(IRON_CHAIN));
        }
    }
    // Corner turrets of the clock storey and of the lantern over it.
    for (i, k) in [(-1, -1), (-1, 1), (1, -1), (1, 1)] {
        pinnacle(m, cx + i * 5, cz + k * 5, 57, 65);
        pinnacle(m, cx + i * 4, cz + k * 4, 68, 76);
        pinnacle(m, cx + i * 3, cz + k * 3, 68, 79);
        pinnacle(m, cx + i * 2, cz + k * 2, 80, 85);
    }
    octagon(m, (cx, cz), 3, (67, 79), true);
    for i in -3..=3i32 {
        for k in -3..=3i32 {
            if i.abs().max(k.abs()) == 3 && i.abs().min(k.abs()) == 1 {
                pinnacle(m, cx + i, cz + k, 80, 83);
            }
        }
    }
    octagon(m, (cx, cz), 2, (80, 88), true);
    for (i, k) in [(2, 0), (-2, 0), (0, 2), (0, -2)] {
        pinnacle(m, cx + i, cz + k, 89, 91);
    }
    for (i, k) in [
        (-2, -1),
        (-2, 1),
        (2, -1),
        (2, 1),
        (-1, -2),
        (1, -2),
        (-1, 2),
        (1, 2),
    ] {
        m.set(cx + i, 89, cz + k, Part::Joined(SHAFT));
    }
    octagon(m, (cx, cz), 1, (89, 94), true);
    crown_spire(m, (cx, cz), 95, 98);
    // The Rathausmann with his standard.
    m.set(cx, 99, cz, b(VERDIGRIS));
    m.set(cx, 100, cz, b(VERDIGRIS));
    m.set(cx, 101, cz, b(VERDIGRIS));
    m.set(
        cx,
        102,
        cz,
        Part::Slab(WAXED_OXIDIZED_CUT_COPPER_SLAB, false),
    );
    for y in 100..=104 {
        m.set(cx, y, cz + 1, Part::Joined(IRON_BARS));
    }
    m.set(cx, 104, cz + 2, b(WAXED_OXIDIZED_CUT_COPPER));
}

/// The raised terrace of the main front with its steps and candelabra.
fn terrace(m: &mut Model) {
    let edge = Face {
        out: Dir::E,
        line: 73,
    };
    for a in -44..=44i32 {
        let end = a.abs() == 44;
        for d in -12..=1 {
            let (x, z) = Model::at(edge, a, d);
            if mass(edge.line + d, z - sz(edge.line + d)).is_some() || !m.free(x, 1, z) {
                continue;
            }
            m.set(x, 0, z, b(PAVING));
            let down = if a > 0 { Dir::N } else { Dir::S };
            m.set(
                x,
                1,
                z,
                if d == 1 {
                    stair(POLISHED_ANDESITE_STAIRS, Dir::W)
                } else if end {
                    stair(POLISHED_ANDESITE_STAIRS, down)
                } else {
                    b(PAVING)
                },
            );
        }
    }
    for a in [-42, -26, -10, 10, 26, 42] {
        let (x, z) = Model::at(edge, a, -1);
        for y in 2..=5 {
            m.set(x, y, z, Part::Joined(POLISHED_DEEPSLATE_WALL));
        }
        m.set(x, 6, z, b(LANTERN));
        for (i, k) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            m.set(x + i, 5, z + k, Part::Joined(POLISHED_DEEPSLATE_WALL));
            m.set(x + i, 6, z + k, b(LANTERN));
        }
    }
}

/// The council block at the back and the two side blocks: their towers, portals and tall windows.
fn blocks(m: &mut Model) {
    let rear = Face {
        out: Dir::W,
        line: -53,
    };
    for a0 in [-38, -12] {
        m.pavilion(rear, a0);
    }
    for a in -31..=-13 {
        let c = regular(rear, a);
        m.solid(&c, (15, WING_EAVE), WALL);
        m.tracery(&c, 16);
        for d in 1..=2 {
            m.c(&c, 14, d, b(TRIM));
        }
        m.c(&c, 13, 2, hung(ARCH, Dir::E));
        m.c(&c, 15, 2, Part::Joined(SHAFT));
        m.cut(rear, a, 22, 1);
        if c.r == 2 {
            m.put(rear, a, 27, -4, b(LAMP));
            for y in 22..=26 {
                m.put(rear, a, y, -5, b(IRON_CHAIN));
            }
            m.put(rear, a, 27, -5, b(WALL));
            m.put(rear, a, 21, -5, b(LAMP));
            m.put(rear, a, 14, -4, b(LAMP));
        }
    }
    for face in [
        Face {
            out: Dir::S,
            line: 64,
        },
        Face {
            out: Dir::N,
            line: -70,
        },
    ] {
        for a0 in [-7, 13] {
            m.pavilion(face, a0);
        }
        for a in 0..13 {
            let c = regular(face, a);
            m.solid(&c, (2, 10), RUST);
            m.archway(&c, 2);
            m.cut(face, a, 5, 1);
            m.cut(face, a, 1, 1);
            if c.r > 0 {
                for d in -2..=0 {
                    m.cut(face, a, 1, d);
                }
            } else {
                m.c(&c, 7, 0, b(TRIM));
            }
            if c.r == 2 {
                m.put(face, a, 10, -3, b(LAMP));
            }
        }
    }
    // Steep hipped roofs on the pavilion towers, with a finial at each end of the ridge.
    let hips = [
        ([-53, -44], [-19, -12], 11),
        ([-53, -44], [7, 14], 11),
        ([-7, 0], [54, 65], 12),
        ([13, 20], [54, 65], 12),
        ([-7, 0], [-70, -59], 12),
        ([13, 20], [-70, -59], 12),
    ];
    let mut hipped: HashMap<(i32, i32), i32> = HashMap::new();
    for (us, vs, rise) in hips {
        for u in us[0]..us[1] {
            for v in vs[0]..vs[1] {
                let t = (u - us[0])
                    .min(us[1] - 1 - u)
                    .min(v - vs[0])
                    .min(vs[1] - 1 - v);
                if t == 0 {
                    continue;
                }
                let (x, z) = lay(u, v);
                let y = HIGH_EAVE + rise * t.min(3) / 3;
                for yy in HIGH_EAVE..=y {
                    m.set(x, yy, z, b(SLATE));
                }
                hipped.insert((x, z), y);
                let long = us[1] - us[0] > vs[1] - vs[0];
                let i = if long { u - us[0] } else { v - vs[0] };
                let len = if long { us[1] - us[0] } else { vs[1] - vs[0] };
                if t == 3 {
                    let tip = i == 3 || i == len - 4;
                    m.set(
                        x,
                        y + 1,
                        z,
                        if tip {
                            Part::Joined(POLISHED_DEEPSLATE_WALL)
                        } else {
                            Part::Joined(IRON_BARS)
                        },
                    );
                    if tip {
                        m.set(x, y + 2, z, b(LIGHTNING_ROD));
                    }
                }
            }
        }
    }
    skirts(m, &hipped);
    // Stone gables before those roofs.
    for (face, mids) in [
        (rear, [-35, -9]),
        (
            Face {
                out: Dir::S,
                line: 64,
            },
            [-4, 16],
        ),
        (
            Face {
                out: Dir::N,
                line: -70,
            },
            [-4, 16],
        ),
    ] {
        for a in mids {
            gable(m, face, a, HIGH_EAVE + 1);
        }
    }
    corners(m);
}

/// A three-wide stone dormer with a lit window, a stepped gable and pinnacles.
fn gable(m: &mut Model, face: Face, a: i32, y: i32) {
    let (lo, hi) = along(face.out);
    for j in -1..=1i32 {
        for yy in y..=y + 3 {
            for d in -2..=0 {
                m.put(face, a + j, yy, d, b(WALL));
            }
        }
    }
    for yy in y + 1..=y + 2 {
        m.cut(face, a, yy, 0);
        m.put(face, a, yy, -1, b(GLASS));
        m.put(face, a, yy, -2, b(LAMP));
    }
    m.put(face, a, y + 3, 0, b(TRIM));
    m.put(face, a - 1, y + 4, 0, stair(ARCH, hi));
    m.put(face, a + 1, y + 4, 0, stair(ARCH, lo));
    m.put(face, a, y + 4, 0, b(CARVED));
    m.put(face, a, y + 5, 0, b(TRIM));
    m.put(face, a, y + 6, 0, Part::Joined(SHAFT));
    for d in -2..=-1 {
        m.put(face, a, y + 4, d, b(SLATE));
    }
}

/// The corner pavilions' truncated roofs: a railed platform with a flag, gables on the open sides.
fn corners(m: &mut Model) {
    let sites = [
        ((56, 58), Dir::E, 61, 59, Dir::S, 63, 56),
        ((56, -63), Dir::E, 61, -61, Dir::N, -69, 56),
        ((-44, 58), Dir::W, -50, 40, Dir::S, 63, -44),
        ((-44, -64), Dir::W, -50, -83, Dir::N, -69, -44),
    ];
    for ((u, v), o1, l1, a1, o2, l2, a2) in sites {
        let (x, z) = lay(u, v);
        let mut slopes: HashMap<(i32, i32), i32> = HashMap::new();
        for i in -4..=4i32 {
            for k in -4..=4i32 {
                let h = [41, 41, 40, 36, 32][i.abs().max(k.abs()) as usize];
                slopes.insert((x + i, z + k), h);
                for y in WING_EAVE + 1..=h {
                    m.set(x + i, y, z + k, b(SLATE));
                }
            }
        }
        skirts(m, &slopes);
        for i in -2..=2i32 {
            for k in -2..=2i32 {
                m.set(x + i, 41, z + k, b(SLATE));
                m.set(x + i, 42, z + k, b(POLISHED_DEEPSLATE));
                if i.abs().max(k.abs()) == 2 {
                    let post = i.abs() == 2 && k.abs() == 2;
                    m.set(
                        x + i,
                        43,
                        z + k,
                        if post {
                            b(POLISHED_DEEPSLATE)
                        } else {
                            Part::Joined(IRON_BARS)
                        },
                    );
                    if post {
                        m.set(x + i, 44, z + k, Part::Joined(POLISHED_DEEPSLATE_WALL));
                    }
                }
            }
        }
        for y in 43..=53 {
            m.set(x, y, z, Part::Joined(POLISHED_DEEPSLATE_WALL));
        }
        for i in 1..=4 {
            for (y, wool) in [(53, RED_WOOL), (52, WHITE_WOOL), (51, RED_WOOL)] {
                m.set(x + i, y, z, b(wool));
            }
        }
        for (out, line, a) in [(o1, l1, a1), (o2, l2, a2)] {
            let face = Face { out, line };
            gable(m, face, a, WING_EAVE + 1);
            // The balcony of the main floor across both bays.
            for i in -4..=4i32 {
                let c = regular(face, a + i);
                for d in 1..=2 {
                    m.c(&c, 14, d, b(TRIM));
                }
                m.c(&c, 13, 1, hung(ARCH, c.inward()));
                m.c(
                    &c,
                    15,
                    2,
                    if i.abs() == 4 || c.r == 0 {
                        b(TRIM)
                    } else {
                        Part::Joined(SHAFT)
                    },
                );
                if i.abs() == 4 {
                    m.c(&c, 15, 1, Part::Joined(SHAFT));
                }
            }
        }
    }
}

/// The way through on the side portals' axis: street, court 3, arcade court, court 4, street.
fn passage(m: &mut Model) {
    for v in -70..65 {
        for u in 4..=8 {
            if mass(u, v).is_none() {
                continue;
            }
            let (x, z) = lay(u, v);
            m.set(x, 0, z, b(PAVING));
            for y in 1..=8 {
                if (5..=7).contains(&u) {
                    m.g.clear(x + OFF, y, z + OFF);
                } else if (-67..62).contains(&v) {
                    m.set(x, y, z, b(RUST));
                }
            }
            if (-67..62).contains(&v) {
                m.set(
                    x,
                    9,
                    z,
                    b(if u == 6 && v.rem_euclid(5) == 0 {
                        LAMP
                    } else {
                        WALL
                    }),
                );
            }
        }
    }
}

/// Repeats grid columns so that the placement, which shows in each world cell every model column
/// whose middle falls in it, gives back the grid as it was drawn.
fn widen(s: PalettizedSchematic) -> PalettizedSchematic {
    // World cell (from the anchor's) of model column `m`; the grid's origin lies one cell on.
    let grid =
        |m: i32, anchor: f64| ((f64::from(m) + 0.5 - anchor) * SCALE).floor() as i32 - 1 + OFF;
    let copies = |anchor: f64, size: i32| {
        let mut out: Vec<Vec<i16>> = vec![Vec::new(); size as usize];
        for m in 0..400 {
            if let Some(list) = usize::try_from(grid(m, anchor))
                .ok()
                .and_then(|i| out.get_mut(i))
            {
                list.push(m as i16);
            }
        }
        out
    };
    let (xs, zs) = (copies(ANCHOR_X, s.width), copies(ANCHOR_Z, s.length));
    let mut voxels = Vec::with_capacity(s.voxels.len() * 4 / 3);
    for &(x, y, z, p) in &s.voxels {
        for &mx in &xs[x as usize] {
            for &mz in &zs[z as usize] {
                voxels.push((mx, y, mz, p));
            }
        }
    }
    let width = voxels.iter().map(|v| i32::from(v.0) + 1).max().unwrap_or(0);
    let length = voxels.iter().map(|v| i32::from(v.2) + 1).max().unwrap_or(0);
    PalettizedSchematic {
        width,
        length,
        palette: s.palette,
        voxels,
    }
}

pub fn build() -> PalettizedSchematic {
    let mut m = Model { g: Grid::default() };
    walls_and_roofs(&mut m);
    blocks(&mut m);
    passage(&mut m);
    main_front(&mut m);
    main_tower(&mut m);
    terrace(&mut m);
    drop_floating(&mut m.g, GROUND_Y, 200);
    widen(finish(&m.g))
}
