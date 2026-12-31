//! Castillo Monumento Colomares (Benalmádena, Spain, Q4141464) at one block per metre, x east, y up, z south.
//!
//! The monument to Columbus that Esteban Martín built by hand with two masons in 1987-1994, in
//! rubble stone, brick and carved cement: a castle whose west end is the bow of the "Pinta" with
//! its bowsprit over a fountain, twin round towers to the north, a tower with a rose window and a
//! pinnacled round tower to the south, a bridge to the tower with the bronze pagoda roof in the
//! east, and in the west the forecourt with the double-arched gate under its two spires, the
//! round tower and terrace beside it and the gatehouse with the domed turret.
//!
//! Sources: OSM way 1580218003 (castle, bridge and pagoda tower, 30 m from the bow to the east
//! end) and way 1580218007 (terrace), the footways between them, and the wall round the grounds
//! (way 218315773, which stays the generator's); Wikimedia Commons and Flickr pictures (Diego
//! Delso, CC BY-SA 4.0; Kent Wang, CC BY-SA 2.0). Gate, terrace wall and gatehouse are not
//! mapped: they stand as the picture from the car park shows them one behind the other, on way
//! 1580218007 and clear of the road, the terrace wall north of it. Nothing publishes heights; all
//! are estimates from people and doors in the pictures. The second stone ship is left out, since
//! no picture shows where it stands. The house (way 1580218001) and the sheds are in no picture
//! and stay as mapped.
//!
//! Drawn square to the world: the mapped outline has no single axis (its edges run 0 to 30
//! degrees off), and the bow points west. The ground is a gentle slope, so each group of
//! buildings stands on its own ground (`Source::OnTerrain`) and the sanded court follows it.

use super::facade_steps::{distance, inside};
use super::kit::*;

/// The middle of the castle.
pub const LAT: f64 = 36.590_601_7;
pub const LON: f64 = -4.572_711_4;
pub const OSM_IDS: &[(&str, u64)] = &[("way", 1_580_218_003), ("way", 1_580_218_007)];
pub const ANCHOR_X: f64 = 42.0;
pub const ANCHOR_Z: f64 = 30.0;
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
pub const SUPPRESS_HALF_X: f64 = 9.0;
pub const SUPPRESS_HALF_Z: f64 = 6.0;
pub const REACH_M: i32 = 48;
pub const HEIGHT: i32 = 23;

/// Metres east and south of the point 36.59044 N 4.57251 W, the frame of the drawing, to cells.
const OX: i32 = 60;
const OZ: i32 = 48;

/// One even rose-tan stone, by its colour in the pictures; every course, eave and slab is its
/// cut face, the rough masonry its chiselled face, tracery its grate.
const STONE: Block = WAXED_EXPOSED_COPPER;
const ROUGH: Block = WAXED_EXPOSED_CHISELED_COPPER;
const BR: Block = WAXED_EXPOSED_CUT_COPPER;
const BR_ST: Block = WAXED_EXPOSED_CUT_COPPER_STAIRS;
const BR_SLAB: Block = WAXED_EXPOSED_CUT_COPPER_SLAB;
const PAVE: Block = BR;
const CARVED: Block = STONE;
const LACE: Block = WAXED_EXPOSED_COPPER_GRATE;
/// Shafts and pinnacles.
const COLUMN: Block = MUD_BRICK_WALL;
const EAVES: Block = BR_SLAB;
const BRONZE: Block = WAXED_OXIDIZED_COPPER;
const BRONZE_CUT: Block = WAXED_OXIDIZED_CUT_COPPER;
const PANE: Block = BLACK_STAINED_GLASS;
const FLOOR: Block = SPRUCE_PLANKS;
const COURT: Block = SAND;

/// The wall round the grounds (OSM way 218315773), and the footways inside it.
const GROUNDS: [(f64, f64); 16] = [
    (-57.0, -30.9),
    (-6.7, -41.4),
    (10.4, -38.7),
    (14.1, -15.4),
    (12.4, -4.8),
    (13.9, 1.6),
    (20.9, 5.5),
    (15.7, 16.2),
    (13.8, 9.0),
    (10.6, 9.4),
    (10.6, 12.0),
    (2.4, 15.4),
    (-10.3, 28.5),
    (-29.1, 14.7),
    (-36.4, -9.2),
    (-39.1, -12.0),
];
const PATHS: [(f64, f64); 15] = [
    (-42.9, -9.6),
    (-34.4, -14.0),
    (-30.3, -14.4),
    (-30.1, -20.4),
    (-18.6, -27.8),
    (-9.9, -28.8),
    (-6.6, -22.3),
    (-0.9, -19.1),
    (6.8, -12.0),
    (4.7, -5.0),
    (-7.1, 1.4),
    (-15.7, -6.2),
    (-24.2, -11.6),
    (-30.3, -14.4),
    (-37.7, -23.8),
];

/// The drawing in the frame of `OX`, `OZ`.
struct Draw {
    g: Grid,
}

impl Draw {
    fn set(&mut self, x: i32, y: i32, z: i32, p: Part) {
        self.g.set(x + OX, y, z + OZ, p);
    }

    fn put(&mut self, x: i32, y: i32, z: i32, blk: Block) {
        self.set(x, y, z, b(blk));
    }

    fn has(&self, x: i32, y: i32, z: i32) -> bool {
        self.g.get(x + OX, y, z + OZ).is_some()
    }

    fn cut(&mut self, x: (i32, i32), y: (i32, i32), z: (i32, i32)) {
        for (xx, zz) in (x.0..=x.1).flat_map(|xx| (z.0..=z.1).map(move |zz| (xx, zz))) {
            for yy in y.0..=y.1 {
                self.g.clear(xx + OX, yy, zz + OZ);
            }
        }
    }

    fn fill(&mut self, x: (i32, i32), y: (i32, i32), z: (i32, i32), blk: Block) {
        self.g
            .fill((x.0 + OX, x.1 + OX), y, (z.0 + OZ, z.1 + OZ), b(blk));
    }

    /// The four walls of a box with brick corners, a stone foot and a foundation under it all.
    fn walls(&mut self, x: (i32, i32), y: (i32, i32), z: (i32, i32)) {
        for (xx, zz) in (x.0..=x.1).flat_map(|xx| (z.0..=z.1).map(move |zz| (xx, zz))) {
            let (ex, ez) = (xx == x.0 || xx == x.1, zz == z.0 || zz == z.1);
            if y.0 == 1 {
                self.put(xx, 0, zz, BR);
            }
            if ex || ez {
                for yy in y.0..=y.1 {
                    self.put(xx, yy, zz, if yy % 4 == 0 { BR } else { STONE });
                }
            }
        }
    }

    /// The cells of the rim of a box grown by `k`.
    fn rim(x: (i32, i32), z: (i32, i32), k: i32) -> Vec<(i32, i32)> {
        let (x, z) = ((x.0 - k, x.1 + k), (z.0 - k, z.1 + k));
        (x.0..=x.1)
            .flat_map(|xx| (z.0..=z.1).map(move |zz| (xx, zz)))
            .filter(|&(xx, zz)| xx == x.0 || xx == x.1 || zz == z.0 || zz == z.1)
            .collect()
    }

    fn course(&mut self, x: (i32, i32), z: (i32, i32), k: i32, y: i32, p: Part) {
        for (xx, zz) in Draw::rim(x, z, k) {
            self.set(xx, y, zz, p);
        }
    }

    /// Merlons on every second cell of a rim.
    fn merlons(&mut self, x: (i32, i32), z: (i32, i32), k: i32, y: i32) {
        for (xx, zz) in Draw::rim(x, z, k) {
            if (xx + zz).rem_euclid(2) == (x.0 + z.0).rem_euclid(2) {
                self.put(xx, y, zz, STONE);
            } else {
                self.set(xx, y, zz, Part::Slab(BR_SLAB, false));
            }
        }
    }

    /// Cells of a disc, with their distance from its middle.
    fn disc(cx: f64, cz: f64, r: f64) -> Vec<(i32, i32, f64)> {
        let n = r.ceil() as i32 + 1;
        let (mx, mz) = (cx.floor() as i32, cz.floor() as i32);
        (mx - n..=mx + n)
            .flat_map(|x| (mz - n..=mz + n).map(move |z| (x, z)))
            .map(|(x, z)| {
                (
                    x,
                    z,
                    (f64::from(x) + 0.5 - cx).hypot(f64::from(z) + 0.5 - cz),
                )
            })
            .filter(|c| c.2 <= r)
            .collect()
    }

    fn drum(&mut self, c: (f64, f64), r: f64, y: (i32, i32), blk: Block) {
        for (x, z, d) in Draw::disc(c.0, c.1, r) {
            for yy in y.0..=y.1 {
                if d > r - 1.3 || yy == y.0 || yy == y.1 {
                    self.put(x, yy, z, blk);
                }
            }
        }
    }

    fn plate(&mut self, c: (f64, f64), r: f64, y: i32, p: Part) {
        for (x, z, _) in Draw::disc(c.0, c.1, r) {
            self.set(x, y, z, p);
        }
    }

    /// The rim of a disc, `f` choosing the part from the cell.
    fn ring(&mut self, c: (f64, f64), r: f64, y: i32, f: impl Fn(i32, i32) -> Part) {
        for (x, z, d) in Draw::disc(c.0, c.1, r) {
            if d > r - 1.05 {
                self.set(x, y, z, f(x, z));
            }
        }
    }

    /// A carved pinnacle, `n` layers and its thin tip, free of its neighbours.
    fn pinnacle(&mut self, x: i32, y: i32, z: i32, n: i32) {
        for yy in y..y + n {
            self.put(x, yy, z, COLUMN);
        }
        self.put(x, y + n, z, JUNGLE_FENCE);
    }

    /// A slender column.
    fn shaft(&mut self, x: i32, y: (i32, i32), z: i32) {
        for yy in y.0..=y.1 {
            self.set(x, yy, z, Part::Joined(COLUMN));
        }
    }

    /// A small balcony on a wall that looks along z, on the eave under it: three steps of tracery.
    fn balcony(&mut self, x: i32, y: i32, z: i32) {
        for xx in x - 1..=x + 1 {
            self.set(xx, y - 1, z, Part::Slab(BR_SLAB, true));
            self.set(xx, y, z, Part::Joined(COLUMN));
        }
    }

    fn door(&mut self, x: i32, z: i32, inward: Dir) {
        for y in 1..=2 {
            self.set(x, y, z, Part::Door(inward, true, y == 2));
        }
    }
}

fn crenel(x: i32, z: i32) -> Part {
    if (x + z).rem_euclid(2) == 0 {
        b(STONE)
    } else {
        Part::Slab(BR_SLAB, false)
    }
}

/// The body of the castle behind the bow: two storeys under a tiled eave, a terrace on top.
const KEEP_X: (i32, i32) = (-19, -9);
const KEEP_Z: (i32, i32) = (-24, -12);

fn keep(d: &mut Draw) {
    d.walls(KEEP_X, (1, 7), KEEP_Z);
    // Brick from the first floor up on the south side, as on the pictures, and the two eaves.
    d.fill(KEEP_X, (4, 4), (KEEP_Z.1, KEEP_Z.1), STONE);
    d.course(KEEP_X, KEEP_Z, 0, 4, b(BR));
    d.course(KEEP_X, KEEP_Z, 1, 4, Part::Slab(EAVES, false));
    d.fill(
        (KEEP_X.0 + 1, KEEP_X.1 - 1),
        (4, 4),
        (KEEP_Z.0 + 1, KEEP_Z.1 - 1),
        FLOOR,
    );
    d.fill(KEEP_X, (8, 8), KEEP_Z, PAVE);
    d.course(KEEP_X, KEEP_Z, 1, 8, Part::Slab(EAVES, false));
    d.merlons(KEEP_X, KEEP_Z, 0, 9);
    for (x, z) in [(-18, -21), (-18, -14)] {
        d.put(x, 4, z, SHROOMLIGHT);
        d.put(x, 7, z, SHROOMLIGHT);
    }
    // Arched windows, the southern one with an iron balcony.
    for x in [-16, -12] {
        for z in [KEEP_Z.0, KEEP_Z.1] {
            d.put(x, 2, z, PANE);
            d.fill((x, x), (5, 6), (z, z), PANE);
            d.put(x, 7, z, CARVED);
        }
    }
    d.balcony(-16, 5, KEEP_Z.0 - 1);
    d.balcony(-12, 5, KEEP_Z.0 - 1);
    d.balcony(-16, 5, KEEP_Z.1 + 1);
    for x in -13..=-11 {
        d.set(x, 5, KEEP_Z.1 + 1, Part::Joined(IRON_BARS));
        d.set(x, 4, KEEP_Z.1 + 1, Part::Slab(BR_SLAB, true));
    }
    // A blind arcade under the upper eave.
    for (x, z) in Draw::rim(KEEP_X, KEEP_Z, 0) {
        if (x + z).rem_euclid(2) == 0 {
            d.put(x, 7, z, CARVED);
        }
    }
    for z in [-20, -16] {
        d.fill((KEEP_X.1, KEEP_X.1), (5, 6), (z, z), PANE);
        d.put(KEEP_X.1, 2, z, PANE);
    }
}

/// The twin towers over the north-east: one drum, two slim turrets, a loggia between them.
fn twin_towers(d: &mut Draw) {
    let c = (-11.5, -20.5);
    d.drum(c, 3.6, (8, 12), STONE);
    d.ring(c, 3.6, 10, |_, _| b(BR));
    d.ring(c, 3.6, 13, crenel);
    for (x, z) in [(-12, -24), (-12, -18)] {
        d.fill((x, x), (11, 12), (z, z), PANE);
    }
    for cx in [-14, -10] {
        let t = (f64::from(cx) + 0.5, -20.5);
        d.drum(t, 1.2, (13, 17), STONE);
        for (y, blk) in [(15, CARVED), (17, BR)] {
            d.plate(t, 1.2, y, b(blk));
        }
        for (dx, dz) in [(0, -1), (0, 1), (if cx < -12 { -1 } else { 1 }, 0)] {
            d.put(cx + dx, 16, -21 + dz, PANE);
        }
        d.plate(t, 1.5, 18, Part::Slab(BR_SLAB, true));
        d.plate(t, 1.2, 18, b(PAVE));
        d.plate(t, 1.2, 19, Part::Slab(BR_SLAB, false));
        let spire = if cx == -14 { 21 } else { 20 };
        d.put(cx, 19, -21, CARVED);
        for y in 20..=spire {
            d.set(cx, y, -21, Part::Joined(COLUMN));
        }
    }
    // The loggia: a floor and a parapet between the turrets, open under an arch.
    d.put(-12, 13, -21, STONE);
    d.put(-12, 16, -21, CARVED);
    d.put(-12, 17, -21, STONE);
    d.set(-12, 14, -21, Part::Joined(IRON_BARS));
    d.set(-12, 15, -21, Part::Joined(IRON_BARS));
}

/// The south range on the terrace: an arcade, the tower with the rose window to the west and
/// the round pinnacled tower hung on the south-east corner.
fn south_range(d: &mut Draw) {
    let (x, z) = ((-19, -10), (-16, -12));
    d.walls(x, (9, 11), z);
    d.course(x, z, 0, 11, b(BR));
    d.fill(x, (12, 12), z, PAVE);
    d.course(x, z, 0, 13, b(CARVED));
    d.cut((x.0 + 1, x.1 - 1), (13, 13), (z.0 + 1, z.1 - 1));
    for xx in [-15, -13, -11] {
        d.put(xx, 10, z.1, PANE);
        d.put(xx, 10, z.0, PANE);
    }
    // The open arcade under the rose tower.
    for zz in [-15, -13] {
        d.set(x.0, 9, zz, Part::Joined(COLUMN));
        d.set(x.0, 10, zz, Part::Joined(COLUMN));
    }
    d.cut((x.0, x.0), (9, 10), (-14, -14));
    d.cut((-18, -18), (9, 10), (z.1, z.1));
    let t = (-19, -16);
    d.walls(t, (13, 16), z);
    d.fill(t, (12, 12), z, PAVE);
    // Rose window: tracery round an open eye, to the west and the south.
    for zz in -15..=-13 {
        for y in 13..=15 {
            let eye = zz == -14 && y == 14;
            d.set(t.0, y, zz, if eye { b(LACE) } else { b(BR) });
        }
    }
    for xx in [-18, -17] {
        d.fill((xx, xx), (14, 15), (z.1, z.1), CARVED);
        d.put(xx, 14, z.1, PANE);
    }
    d.fill(t, (17, 17), z, PAVE);
    d.course(t, z, 0, 17, b(CARVED));
    for (xx, zz, n) in [
        (-19, -16, 2),
        (-19, -12, 1),
        (-16, -16, 1),
        (-16, -12, 2),
        (-19, -14, 0),
        (-17, -12, 0),
    ] {
        d.pinnacle(xx, 18, zz, n);
    }
    // Finials along the terrace front.
    for (xx, n) in [(-14, 1), (-12, 2), (-10, 1)] {
        d.pinnacle(xx, 14, z.1, n);
    }
    // The round tower on its corbel.
    let c = (-8.5, -11.5);
    d.plate(c, 0.8, 6, b(BR));
    d.plate(c, 1.3, 7, b(BR));
    d.drum(c, 1.9, (8, 13), STONE);
    d.ring(c, 1.9, 11, |_, _| b(BR));
    for (xx, zz) in [(-9, -11), (-8, -12)] {
        d.fill((xx, xx), (9, 10), (zz, zz), PANE);
        d.put(xx, 13, zz, PANE);
    }
    d.plate(c, 2.4, 14, b(PAVE));
    d.ring(c, 2.4, 15, |x, z| {
        if (x + z) % 2 == 0 {
            b(LACE)
        } else {
            Part::Joined(COLUMN)
        }
    });
    d.fill((-9, -9), (15, 18), (-12, -12), CARVED);
    for (xx, zz) in [(-10, -12), (-8, -12), (-9, -13), (-9, -11)] {
        d.set(xx, 16, zz, Part::Joined(COLUMN));
        d.set(xx, 17, zz, Part::Joined(COLUMN));
    }
    d.set(-9, 19, -12, Part::Joined(COLUMN));
    d.set(-9, 20, -12, Part::Joined(COLUMN));
    // A small bell cupola in the middle of the terrace.
    d.put(-17, 9, -19, BR);
    d.pinnacle(-17, 10, -19, 2);
}

/// Half beam of the hull at `x` on layer `y`, 0 past the stem.
fn beam(x: i32, y: i32) -> f64 {
    let (long, wide) = match y {
        ..=4 => (4.1, 3.1),
        5 => (5.1, 3.1),
        6 | 7 => (7.1, 4.2),
        _ => (8.1, 4.5),
    };
    let t = (-21.5 - f64::from(x)) / long;
    if t >= 1.0 {
        0.0
    } else {
        wide * (1.0 - t.max(0.0).powf(2.2)).sqrt()
    }
}

/// The bow of the Pinta over its fountain, and the two entrance bays behind it.
fn bow(d: &mut Draw) {
    const MID: f64 = -17.5;
    let hull = |x: i32, z: i32, y: i32| (f64::from(z) + 0.5 - MID).abs() < beam(x, y);
    for x in -30..=-23 {
        for z in -24..=-12 {
            for y in 0..=10 {
                if !hull(x, z, y) {
                    // Corbelled brick carries each swelling of the hull.
                    let to = [Dir::E, Dir::N, Dir::S]
                        .into_iter()
                        .find(|d| hull(x + d.step().0, z + d.step().1, y));
                    if let (5 | 7, true, Some(to)) = (y, hull(x, z, y + 1), to) {
                        d.set(x, y, z, hung(BR_ST, to));
                    }
                    continue;
                }
                let edge = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .iter()
                    .any(|&(dx, dz)| !hull(x + dx, z + dz, y));
                let blk = match y {
                    0 | 1 => BR,
                    // Lattice, windows and little columns under the hull.
                    2..=3 if edge && (x + z).rem_euclid(3) == 0 => PANE,
                    2..=3 if edge && (x + z).rem_euclid(3) == 1 => CARVED,
                    5 | 8 => BR,
                    _ => STONE,
                };
                if y == 10 {
                    // The hand rail runs over the quatrefoils from the bays to the stem.
                    if edge {
                        d.set(x, y, z, Part::Slab(BR_SLAB, false));
                    }
                } else if y == 9 {
                    if edge {
                        // The rail with its quatrefoils.
                        let p = if (x + z).rem_euclid(2) == 0 {
                            b(LACE)
                        } else {
                            b(STONE)
                        };
                        d.set(x, y, z, p);
                    }
                } else if y == 0 || edge || y == 8 {
                    d.put(x, y, z, if y == 8 && !edge { FLOOR } else { blk });
                }
            }
        }
    }
    // The stem rises to the bowsprit with its cross yard.
    for x in -29..=-27 {
        for z in -20..=-16 {
            if hull(x, z, 9) {
                d.put(x, 9, z, STONE);
                d.put(x, 10, z, CARVED);
            }
        }
    }
    for (x, y) in [
        (-30, 10),
        (-30, 11),
        (-31, 11),
        (-32, 11),
        (-32, 12),
        (-33, 12),
        (-34, 12),
        (-34, 13),
    ] {
        d.set(x, y, -18, Part::Joined(SPRUCE_FENCE));
    }
    d.set(-33, 12, -19, Part::Joined(SPRUCE_FENCE));
    d.set(-33, 12, -17, Part::Joined(SPRUCE_FENCE));
    // Shells and dolphins cascading under the stem, one of them bronze.
    for (x, y, z, blk) in [
        (-26, 4, -18, CARVED),
        (-26, 4, -17, BRONZE),
        (-26, 3, -18, CARVED),
        (-27, 5, -18, CARVED),
        (-28, 6, -18, CARVED),
        (-27, 5, -19, CARVED),
        (-29, 7, -18, CARVED),
    ] {
        d.put(x, y, z, blk);
    }
    // The basin, all of it under the overhang, so that it stands level with the hull on any slope.
    for x in -30..=-23 {
        for z in -23..=-13 {
            if !hull(x, z, 8) || hull(x, z, 1) {
                continue;
            }
            let rim =
                (-1..=1).any(|dx| (-1..=1).any(|dz| x + dx < -22 && !hull(x + dx, z + dz, 8)));
            d.put(x, 0, z, BR);
            if rim {
                d.set(x, 1, z, Part::Slab(BR_SLAB, false));
            } else {
                d.put(x, 1, z, WATER);
            }
        }
    }
    // Entrance bays north and south between the bow and the keep, a balcony over each door.
    let (x, z) = ((-22, -20), (-22, -14));
    d.walls(x, (1, 7), z);
    d.fill(x, (8, 8), z, PAVE);
    d.merlons(x, z, 0, 9);
    d.put(-21, 7, -18, SHROOMLIGHT);
    for (zz, inward) in [(z.0, Dir::S), (z.1, Dir::N)] {
        let out = if inward == Dir::S { zz - 1 } else { zz + 1 };
        d.fill(x, (1, 4), (zz, zz), CARVED);
        d.put(-21, 3, zz, IRON_BLOCK);
        d.set(-21, 3, zz, Part::Joined(IRON_BARS));
        d.door(-21, zz, inward);
        d.set(-22, 5, out, hung(BR_ST, inward));
        d.set(-21, 5, out, hung(BR_ST, inward));
        d.set(-20, 5, out, hung(BR_ST, inward));
        for xx in -22..=-20 {
            d.put(xx, 6, out, CARVED);
        }
        d.fill((-21, -21), (6, 7), (zz, zz), PANE);
        for xx in [-22, -20] {
            d.shaft(xx, (1, 3), out);
            d.put(xx, 4, out, CARVED);
        }
    }
    // The way on into the keep and into the bow.
    d.cut((-20, -19), (1, 3), (-19, -17));
    d.cut((-23, -22), (1, 3), (-19, -17));
    for zz in -19..=-17 {
        d.put(-23, 0, zz, BR);
    }
}

/// The bridge wall and the round tower under the bronze pagoda roof.
fn pagoda(d: &mut Draw) {
    for x in -8..=-4 {
        d.put(x, 0, -13, BR);
        for y in 1..=4 {
            d.put(x, y, -13, if y == 4 { BR } else { STONE });
        }
        d.set(x, 5, -13, crenel(x, -13));
    }
    d.cut((-7, -5), (1, 2), (-13, -13));
    d.set(-7, 3, -13, hung(BR_ST, Dir::W));
    d.cut((-6, -6), (3, 3), (-13, -13));
    d.set(-5, 3, -13, hung(BR_ST, Dir::E));
    let c = (-1.5, -11.5);
    d.drum(c, 2.8, (0, 5), STONE);
    d.ring(c, 2.8, 3, |_, _| b(BR));
    // Doorway to the south-west foot, a window to the north.
    d.cut((-2, -2), (1, 3), (-9, -9));
    d.fill((-2, -2), (3, 4), (-14, -14), PANE);
    // The round balcony with its tracery.
    d.ring(c, 3.9, 5, |_, _| Part::Slab(BR_SLAB, true));
    d.plate(c, 3.9, 6, b(PAVE));
    d.ring(c, 3.9, 7, |x, z| {
        if (x + z) % 2 == 0 {
            b(LACE)
        } else {
            Part::Joined(COLUMN)
        }
    });
    d.drum(c, 2.4, (7, 11), STONE);
    for (x, z) in [(-2, -14), (-2, -10), (-4, -12), (0, -12)] {
        d.fill((x, x), (8, 9), (z, z), PANE);
    }
    d.cut((-2, -2), (7, 8), (-10, -10));
    // Flaring eaves, a dome, a second flare and the dark spire.
    d.ring(c, 3.5, 11, |_, _| {
        Part::Slab(WAXED_OXIDIZED_CUT_COPPER_SLAB, true)
    });
    d.plate(c, 3.5, 12, b(BRONZE_CUT));
    d.ring(c, 3.5, 13, |x, z| {
        if (x + z).rem_euclid(3) == 0 {
            b(BRONZE)
        } else {
            Part::Slab(WAXED_OXIDIZED_CUT_COPPER_SLAB, false)
        }
    });
    for (x, z) in [(-2, -15), (-2, -9), (-5, -12), (1, -12)] {
        d.put(x, 13, z, BRONZE);
        d.set(x, 14, z, Part::Joined(MOSSY_STONE_BRICK_WALL));
    }
    d.plate(c, 2.4, 13, b(BRONZE));
    d.plate(c, 1.9, 14, b(BRONZE_CUT));
    d.plate(c, 1.3, 15, b(WAXED_EXPOSED_COPPER));
    for (x, z) in [(-3, -12), (-1, -12), (-2, -13), (-2, -11)] {
        d.put(x, 16, z, BRONZE);
        d.set(x, 17, z, Part::Joined(MOSSY_STONE_BRICK_WALL));
    }
    d.put(-2, 16, -12, WAXED_EXPOSED_COPPER);
    for y in 17..=19 {
        d.set(-2, y, -12, Part::Joined(DARK_OAK_FENCE));
    }
}

/// The gate: two pointed arches with a pendant between them, a corbel table, and over it the
/// stepped gable of tracery and pinnacles under two lace spires, the highest point of all.
fn gate(d: &mut Draw) {
    let (x, z) = ((-44, -43), (-27, -19));
    d.fill(x, (0, 11), z, STONE);
    for y in [4, 11] {
        d.fill(x, (y, y), z, BR);
    }
    for (a, c) in [(-26, -24), (-22, -20)] {
        d.cut(x, (1, 7), (a, c));
        d.cut(x, (8, 8), (a + 1, a + 1));
        for xx in x.0..=x.1 {
            d.set(xx, 7, a, hung(BR_ST, Dir::N));
            d.set(xx, 7, c, hung(BR_ST, Dir::S));
        }
    }
    d.cut(x, (1, 3), (-23, -23));
    for (xx, inward) in [(-45, Dir::E), (-42, Dir::W)] {
        for zz in z.0..=z.1 {
            if zz % 2 != 0 {
                d.set(xx, 9, zz, hung(BR_ST, inward));
            }
            d.put(xx, 10, zz, BR);
            let p = if zz % 2 != 0 {
                Part::Joined(COLUMN)
            } else {
                b(LACE)
            };
            d.set(xx, 11, zz, p);
        }
        for zz in [z.0, z.1] {
            d.put(xx, 0, zz, BR);
            d.shaft(xx, (1, 4), zz);
            d.put(xx, 5, zz, BR);
        }
    }
    for (y, half) in [(12, 3), (13, 2), (14, 1), (15, 1)] {
        for zz in -23 - half..=half - 23_i32 {
            let edge = (zz + 23).abs() == half;
            d.put(-44, y, zz, if edge || y == 14 { STONE } else { LACE });
            d.put(-43, y, zz, STONE);
        }
    }
    d.put(-44, 16, -23, BRONZE);
    for side in [-1, 1] {
        // The game joins walls that touch, so thin finials stand between the shafts.
        for (off, y, n) in [(4, 12, 2), (2, 14, 3)] {
            d.pinnacle(-44, y, -23 + side * off, n);
        }
        for y in 13..=15 {
            d.put(-44, y, -23 + side * 3, JUNGLE_FENCE);
        }
        d.put(-45, 12, -23 + side * 2, JUNGLE_FENCE);
        // The spires: lace, then a shaft, a lower one behind.
        let zz = -23 + side;
        for y in 16..=18 {
            d.put(-44, y, zz, if y == 17 { LACE } else { STONE });
        }
        for y in 19..=if side < 0 { 23 } else { 22 } {
            d.put(-44, y, zz, if y < 22 { COLUMN } else { JUNGLE_FENCE });
        }
        for y in 16..=20 {
            d.put(-43, y, zz, JUNGLE_FENCE);
        }
    }
    // Paired columns under their own pinnacles on the south side.
    d.fill(x, (0, 5), (-18, -18), STONE);
    for (xx, n) in [(-44, 2), (-43, 1)] {
        d.shaft(xx, (6, 8), -18);
        d.put(xx, 9, -18, BR);
        d.pinnacle(xx, 10, -18, n);
    }
    // A low wall to the gatehouse: it parts the two, so that each stands on its own ground.
    for xx in -42..=-40 {
        for y in 0..=2 {
            d.put(xx, y, -17, if y == 2 { BR } else { STONE });
        }
    }
}

/// The round bastion of rough stone by the gate, and north of it the terrace house: a planted
/// terrace, a wall of small arches under the frieze, a high wall with an open arch.
fn terrace(d: &mut Draw) {
    let c = (-49.8, -30.0);
    d.drum(c, 3.3, (0, 10), ROUGH);
    for y in [7, 10] {
        d.ring(c, 3.9, y, |_, _| Part::Slab(BR_SLAB, true));
        d.ring(c, 3.3, y, |_, _| b(BR));
    }
    d.ring(c, 3.3, 11, crenel);
    for (x, z) in [(-52, -32), (-53, -30), (-53, -29), (-51, -28)] {
        if d.has(x, 2, z) {
            d.fill((x, x), (3, 4), (z, z), PANE);
        }
    }
    // The wall of small arches and behind it the frieze, its tracery without letters.
    let (x, z) = ((-50, -47), (-40, -34));
    for (xx, zz) in Draw::rim(x, z, 0) {
        for y in 0..=8 {
            if !d.has(xx, y, zz) {
                d.put(xx, y, zz, if y % 4 == 0 { BR } else { ROUGH });
            }
        }
    }
    d.fill((x.0 + 1, x.1 - 1), (8, 8), (z.0 + 1, z.1 - 1), PAVE);
    for zz in [-39, -36] {
        d.fill((x.0, x.0), (5, 6), (zz, zz), PANE);
        d.put(x.0, 7, zz, BR);
    }
    let back = (x.1, x.1);
    d.fill(back, (9, 9), z, STONE);
    d.fill(back, (10, 10), z, LACE);
    d.fill(back, (11, 11), z, BR);
    for (zz, n) in (z.0..=z.1).zip([1, 0, 1, 0, 1, 0, 2]) {
        d.pinnacle(x.1, 12, zz, n);
    }
    // The high wall with its open arch.
    let (x, z) = ((-49, -45), (-46, -41));
    d.walls(x, (1, 9), z);
    d.fill(x, (3, 3), z, PAVE);
    d.merlons(x, z, 0, 10);
    for xx in [x.0, x.1] {
        d.cut((xx, xx), (4, 6), (-45, -43));
        d.cut((xx, xx), (7, 7), (-44, -44));
        d.set(xx, 6, -45, hung(BR_ST, Dir::N));
        d.set(xx, 6, -43, hung(BR_ST, Dir::S));
    }
    d.door(-47, z.0, Dir::S);
    // The planted terrace before both, and a planter at its foot.
    let (x, z) = ((-54, -51), (-46, -34));
    d.fill(x, (0, 2), z, ROUGH);
    d.fill((x.0 + 1, x.1), (2, 2), (z.0 + 1, z.1 - 1), MOSS_BLOCK);
    for (xx, zz) in Draw::rim(x, z, 0) {
        if xx != x.1 || zz == z.0 || zz == z.1 {
            d.put(xx, 2, zz, BR);
            d.set(xx, 3, zz, Part::Slab(BR_SLAB, false));
        }
    }
    for (n, zz) in (z.0 + 1..z.1).enumerate() {
        if n % 4 != 3 {
            d.put(
                -53 + (n as i32 % 3) / 2,
                3,
                zz,
                if n % 2 == 0 { FLOWERING_AZALEA } else { AZALEA },
            );
        }
        d.put(-55, 0, zz, MOSS_BLOCK);
        if n % 3 != 0 {
            d.put(
                -55,
                1,
                zz,
                if n % 2 == 0 { AZALEA } else { FLOWERING_AZALEA },
            );
        }
        d.put(-56, 0, zz, BR);
        d.set(-56, 1, zz, Part::Slab(BR_SLAB, false));
    }
    // The little pavilion of pinnacles at its end.
    let (x, z) = ((-54, -53), (-48, -47));
    d.fill(x, (0, 4), z, STONE);
    d.fill(x, (5, 5), z, BR);
    for (xx, zz, n) in [(-54, -48, 3), (-53, -48, 1), (-54, -47, 1), (-53, -47, 4)] {
        d.pinnacle(xx, 6, zz, n);
    }
}

/// The gatehouse: open arches on three sides, a carved band, and a domed turret on its corner.
fn gatehouse(d: &mut Draw) {
    let (x, z) = ((-39, -35), (-17, -13));
    d.walls(x, (1, 7), z);
    d.course(x, z, 0, 7, b(BR));
    d.fill(x, (8, 8), z, PAVE);
    d.course(x, z, 1, 8, Part::Slab(BR_SLAB, false));
    d.merlons(x, z, 0, 9);
    d.put(-37, 7, -15, SHROOMLIGHT);
    // Arches: carved columns either side of the way through, pointed heads.
    for (face, along_x) in [(x.0, false), (x.1, false), (z.1, true)] {
        for k in -1..=1 {
            let (xx, zz) = if along_x {
                (-37 + k, face)
            } else {
                (face, -15 + k)
            };
            d.cut((xx, xx), (1, 4), (zz, zz));
            if k != 0 {
                d.shaft(xx, (1, 3), zz);
                let away = match (along_x, k) {
                    (true, -1) => Dir::W,
                    (true, _) => Dir::E,
                    (false, -1) => Dir::N,
                    (false, _) => Dir::S,
                };
                d.set(xx, 4, zz, hung(BR_ST, away));
            }
            d.put(xx, 5, zz, CARVED);
        }
    }
    for zz in -16..=-14 {
        d.put(x.0 - 1, 6, zz, LACE);
    }
    // The turret on its corbel at the south-east corner.
    let c = (-34.0, -12.0);
    d.plate(c, 0.8, 4, b(BR));
    d.plate(c, 1.5, 5, b(BR));
    d.drum(c, 2.3, (6, 11), STONE);
    d.ring(c, 2.3, 6, |_, _| b(BR));
    for (xx, zz) in [(-34, -11), (-33, -12), (-36, -12), (-34, -14)] {
        d.fill((xx, xx), (8, 9), (zz, zz), PANE);
    }
    d.plate(c, 2.9, 11, b(PAVE));
    d.ring(c, 2.9, 12, |x, z| {
        if (x + z) % 2 == 0 {
            b(CARVED)
        } else {
            Part::Slab(BR_SLAB, false)
        }
    });
    d.plate(c, 1.9, 12, b(CARVED));
    d.plate(c, 1.5, 13, Part::Slab(BR_SLAB, false));
    d.plate(c, 0.8, 13, b(CARVED));
    d.put(-34, 14, -12, STONE);
    for y in 15..=18 {
        d.set(-34, y, -12, Part::Joined(COLUMN));
    }
    for (xx, zz) in [
        (-36, -13),
        (-33, -10),
        (-36, -11),
        (-32, -13),
        (-35, -14),
        (-34, -10),
    ] {
        if d.has(xx, 12, zz) {
            d.set(xx, 13, zz, Part::Joined(COLUMN));
        }
    }
}

/// The sanded court between the buildings and along the footways, one layer that follows the ground.
fn court(d: &mut Draw) {
    let near: Vec<(i32, i32)> =
        d.g.cells
            .keys()
            .filter(|k| k.1 <= 1)
            .map(|&(x, _, z)| (x - OX, z - OZ))
            .collect();
    let taken: std::collections::BTreeSet<(i32, i32)> =
        d.g.cells
            .keys()
            .map(|&(x, _, z)| (x - OX, z - OZ))
            .collect();
    for x in -58..=8 {
        for z in -34..=4 {
            let (px, pz) = (f64::from(x) + 0.5, f64::from(z) + 0.5);
            let forecourt = px < -28.0 && (-29.0..-7.0).contains(&pz);
            let mouth = distance((-46.5, -23.0), (-37.0, -15.0), px, pz) < 1.6;
            let path = PATHS.windows(2).any(|w| distance(w[0], w[1], px, pz) < 2.4);
            let beside = near
                .iter()
                .any(|&(a, c)| (a - x).pow(2) + (c - z).pow(2) <= 20);
            let grounds = inside(&GROUNDS, px, pz);
            if (grounds && (forecourt || path || beside) || mouth) && !taken.contains(&(x, z)) {
                d.put(x, 0, z, COURT);
            }
        }
    }
}

fn grid() -> Grid {
    let mut d = Draw { g: Grid::default() };
    keep(&mut d);
    south_range(&mut d);
    twin_towers(&mut d);
    bow(&mut d);
    pagoda(&mut d);
    gate(&mut d);
    terrace(&mut d);
    gatehouse(&mut d);
    drop_floating(&mut d.g, GROUND_Y, 12);
    court(&mut d);
    d.g
}

pub fn build() -> PalettizedSchematic {
    finish(&grid())
}
