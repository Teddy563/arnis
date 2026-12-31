//! Cifrapalota (Kecskemét, Hungary, Q735822) at one block per metre, x east, y up, z south.
//!
//! The "ornamental palace" Géza Márkus built in 1902-1903 at Rákóczi út 1: Hungarian Secession,
//! a ground floor of red cushioned rustication under a waving band, cream walls that end in a
//! waving parapet, Zsolnay majolica (lilac fields with folk flowers) over and under the windows,
//! and a steep glazed roof, green below and orange above, with ceramic finials.
//!
//! Plan: OSM way 193627757 (corner by corner below, metres from the anchor): 31.7 m on Rákóczi
//! út, 18.5 m on Szabadság tér, 16.2 m on Klapka utca, both street corners cut. The slanting
//! fronts are drawn in flat panels of one window axis each. Heights are
//! estimates from the photographs against the 3.3 m wide entrance corner (no published figure
//! found): band 5.5 m, corner gables 16.5 m, ridge 21 m. Seen from Wikimedia Commons and Flickr
//! pictures of all three street fronts; the courtyard side is in none and is drawn plain.

use super::facade_steps::{distance, inside, panels, place, steps, Step};
use super::kit::*;

pub const LAT: f64 = 46.908_49;
pub const LON: f64 = 19.695_08;
pub const OSM_IDS: &[(&str, u64)] = &[("way", 193_627_757)];
pub const ANCHOR_X: f64 = 26.2;
pub const ANCHOR_Z: f64 = 20.0;
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
pub const SUPPRESS_HALF_X: f64 = 7.0;
pub const SUPPRESS_HALF_Z: f64 = 5.0;
pub const REACH_M: i32 = 25;
pub const HEIGHT: i32 = 22;

/// The outline from the east end of Klapka utca round the streets and back through the court,
/// metres east and south of the anchor. The first six corners are the street fronts.
const OUTLINE: [(f64, f64); 13] = [
    (20.1, -6.9),
    (7.3, -16.8),
    (3.1, -17.2),
    (-22.9, 0.9),
    (-23.6, 4.9),
    (-10.0, 16.8),
    (-7.8, 15.2),
    (-2.7, 11.0),
    (-6.5, 3.0),
    (2.0, -2.5),
    (4.4, -0.4),
    (7.1, -4.0),
    (12.3, -0.4),
];
const STREET: usize = 6;
/// Sides (by their first corner) that are blank walls to a neighbour: gables under the roof.
const PARTY: [usize; 3] = [5, 6, 12];

/// Flat panels of each street front, in steps from its first corner.
const PANELS: [&[i32]; 5] = [
    &[4, 5, 4],
    &[4],
    &[3, 4, 3, 6, 3, 4, 3],
    &[4],
    &[3, 2, 2, 2, 2, 2],
];

const FLOOR1: i32 = 6;
const FLOOR2: i32 = 11;
/// Top layer of the plain parapet, where the roof begins.
const PARAPET: i32 = 15;
const EAVES: f64 = 14.6;
const PITCH: f64 = 1.0;
const SIZE: (i32, i32) = (50, 40);

const WALL: Block = SMOOTH_SANDSTONE;
const WALL_ST: Block = SMOOTH_SANDSTONE_STAIRS;
const WALL_SLAB: Block = SMOOTH_SANDSTONE_SLAB;
/// The glazed red cushions, whose planks read as rolls one over the other, and the waving band over them.
const CUSHION: Block = MANGROVE_PLANKS;
const BAND: Block = MANGROVE_PLANKS;
const BAND_SLAB: Block = MANGROVE_SLAB;
const LILAC: Block = PURPUR_BLOCK;
const RED: Block = RED_TERRACOTTA;
const YELLOW: Block = YELLOW_TERRACOTTA;
const BLUE: Block = BLUE_TERRACOTTA;
const GREEN: Block = GREEN_CONCRETE;
const PANE: Block = GRAY_STAINED_GLASS;
const TILE_LOW: Block = WAXED_WEATHERED_CUT_COPPER;
const TILE_LOW_SLAB: Block = WAXED_WEATHERED_CUT_COPPER_SLAB;
const TILE_TOP: Block = TERRACOTTA;
const TILE_TOP_SLAB: Block = POLISHED_GRANITE_SLAB;
const HIP: Block = BRICK;
const HIP_SLAB: Block = BRICK_SLAB;
const FLOOR: Block = SPRUCE_PLANKS;

fn corner(i: usize) -> (f64, f64) {
    let (x, z) = OUTLINE[i % OUTLINE.len()];
    (x + ANCHOR_X, z + ANCHOR_Z)
}

/// What the facade holds at one cell; `None` leaves the cell as it is, `Some(None)` clears it.
type Ask = Option<Option<Part>>;

fn put(blk: Block) -> Ask {
    Some(Some(b(blk)))
}

/// What stands in one step of a front, from the ground up.
#[derive(Clone, Copy)]
struct Axis {
    ground: bool,
    door: bool,
    /// First and last layers of its windows.
    windows: [(i32, i32); 2],
    /// The medallion under the gable here: its lowest layer and this column's three tiles upward.
    flower: Option<(i32, [Block; 3])>,
    /// Place in the small medallion between the two floors, two steps wide.
    heart: Option<i32>,
    /// Top of the parapet in half blocks.
    top: i32,
    /// A stair on the top rounds the shoulder of a gable: 1 rising along the side, -1 falling.
    shoulder: i32,
    /// How far the wall stands out over the band.
    out: i32,
}

const PLAIN: Axis = Axis {
    ground: false,
    door: false,
    windows: [(0, -1); 2],
    flower: None,
    heart: None,
    top: 31,
    shoulder: 0,
    out: 0,
};
const BOTH: [(i32, i32); 2] = [(7, 9), (12, 14)];

/// The large medallions: lilac round a red and blue heart in a green rim, three columns wide.
fn flower3(col: i32, y: i32) -> Option<(i32, [Block; 3])> {
    Some((
        y,
        if col == 1 {
            [BLUE, RED, LILAC]
        } else {
            [GREEN, LILAC, GREEN]
        },
    ))
}

/// The same, two columns wide.
fn flower2(col: i32, y: i32) -> Option<(i32, [Block; 3])> {
    Some((
        y,
        if col == 0 {
            [GREEN, RED, LILAC]
        } else {
            [GREEN, BLUE, LILAC]
        },
    ))
}

fn axis(st: &Step) -> Axis {
    let (panel, i) = place(PANELS[st.side], st.i);
    let wide = PANELS[st.side][panel];
    // Steps from the panel's middle; the two middle steps of an even panel are both 0.
    let m = if i < wide / 2 {
        (wide - 1) / 2 - i
    } else {
        i - wide / 2
    };
    // Toward the panel's middle.
    let rise = if 2 * i + 1 < wide { 1 } else { -1 };
    let flank = |i: i32, up: i32| Axis {
        ground: i == 1,
        top: [37, 34, 32][if up > 0 { 2 - i } else { i } as usize],
        shoulder: if i == 1 { up } else { 0 },
        ..PLAIN
    };
    match (st.side, panel) {
        // Klapka utca: the side door, the hall's three-light window under its medallion, the
        // blank flank of the north corner with its rising gable.
        (0, 0) => Axis {
            ground: i == 1 || i == 2,
            door: i == 1,
            top: [35, 34, 33, 31][i as usize],
            ..PLAIN
        },
        (0, 1) => Axis {
            ground: m == 0,
            windows: if m <= 1 {
                [(7, if m == 0 { 11 } else { 10 }), (0, -1)]
            } else {
                PLAIN.windows
            },
            flower: if m <= 1 { flower3(i - 1, 13) } else { None },
            top: [35, 32, 30][m as usize],
            shoulder: if m == 0 { 0 } else { rise },
            ..PLAIN
        },
        (0, _) => Axis {
            ground: i == 1,
            top: [32, 32, 34, 37][i as usize],
            shoulder: i32::from(i == 1 || i == 2),
            ..PLAIN
        },
        // The north corner with the hall's tall window.
        (1, _) => Axis {
            ground: m == 0,
            windows: if m == 0 {
                [(7, 11), (0, -1)]
            } else {
                PLAIN.windows
            },
            flower: if m == 0 { flower2(i - 1, 14) } else { None },
            top: if m == 0 { 36 } else { 37 },
            ..PLAIN
        },
        // Rákóczi út, alike to both sides of the great oriel.
        (2, 0) => flank(i, -1),
        (2, 6) => flank(i, 1),
        (2, 3) => Axis {
            ground: m == 0,
            windows: if m == 0 { BOTH } else { PLAIN.windows },
            flower: if m == 0 { flower2(i - 2, 15) } else { None },
            heart: (m == 0).then_some(i - 2),
            top: [37, 34, 32][m as usize],
            shoulder: if m == 0 { 0 } else { rise },
            out: 1,
            ..PLAIN
        },
        (2, _) => Axis {
            ground: m == 0,
            windows: if m == 0 { BOTH } else { PLAIN.windows },
            flower: if wide == 4 && m == 0 {
                flower2(i - 1, 15)
            } else {
                None
            },
            heart: (wide == 4 && m == 0).then_some(i - 1),
            top: match (wide, m) {
                (4, 0) => 36,
                (4, _) => 32,
                (_, 0) => 31,
                _ => 28,
            },
            shoulder: if m == 0 { 0 } else { rise },
            ..PLAIN
        },
        // The entrance corner.
        (3, _) => Axis {
            ground: m == 0,
            door: m == 0,
            windows: if m == 0 { BOTH } else { PLAIN.windows },
            flower: if m == 0 { flower2(i - 1, 15) } else { None },
            heart: (m == 0).then_some(i - 1),
            top: if m == 0 { 36 } else { 37 },
            ..PLAIN
        },
        // Szabadság tér: a blank flank, then one window to a panel beside its pier.
        (_, 0) => flank(i, -1),
        (_, n) => Axis {
            ground: i == 1,
            door: n == 4 && i == 1,
            windows: if i == 1 { BOTH } else { PLAIN.windows },
            flower: if n == 3 { flower2(i, 15) } else { None },
            heart: (n % 2 == 1).then_some(i),
            top: match (n, i) {
                (3, _) => 36,
                (2, 1) | (4, 0) => 32,
                _ => 31,
            },
            shoulder: match (n, i) {
                (2, 1) => 1,
                (4, 0) => -1,
                _ => 0,
            },
            ..PLAIN
        },
    }
}

/// The way along a front, from its first corner.
fn along(st: &Step) -> Dir {
    let ((ax, az), (cx, cz)) = (corner(st.side), corner(st.side + 1));
    match st.out {
        Dir::N | Dir::S if cx > ax => Dir::E,
        Dir::N | Dir::S => Dir::W,
        _ if cz > az => Dir::S,
        _ => Dir::N,
    }
}

/// Half blocks the red band swells over its lowest place, one wave along all the fronts; it passes
/// low under the oriel.
fn band(st: &Step) -> i32 {
    if axis(st).out > 0 {
        return 0;
    }
    let before: f64 = (0..st.side)
        .map(|i| (corner(i), corner(i + 1)))
        .map(|((ax, az), (cx, cz))| (cx - ax).hypot(cz - az))
        .sum();
    (1.0 + ((before + st.s) * std::f64::consts::TAU / 9.0).cos()).round() as i32
}

/// The red band at a step, half a block of wave at a time.
fn band_part(st: &Step, y: i32) -> Option<Part> {
    match (band(st), y) {
        (0, 5) | (2, 6) => Some(b(BAND)),
        (1, 5 | 6) => Some(Part::Slab(BAND_SLAB, y == 5)),
        _ => None,
    }
}

fn facade(st: &Step, ax: &Axis, k: i32, y: i32) -> Ask {
    let face = if y > FLOOR1 { ax.out } else { 0 };
    // The entrance: a green double door under a round arch.
    if st.side == 3 && ax.door && k <= 0 && (1..=4).contains(&y) {
        return match (k, y) {
            (0, 4) => Some(Some(hung(
                MANGROVE_STAIRS,
                if st.i == 1 {
                    along(st).back()
                } else {
                    along(st)
                },
            ))),
            (-1, 3..) => put(WAXED_OXIDIZED_CUT_COPPER),
            _ => Some(None),
        };
    }
    if ax.ground && k <= 0 && (if ax.door { 1..=4 } else { 2..=4 }).contains(&y) {
        return if k == -1 {
            put(if ax.door && y > 2 {
                WAXED_OXIDIZED_CUT_COPPER
            } else {
                PANE
            })
        } else {
            Some(None)
        };
    }
    if k > face {
        // The oriel's corbel.
        return (k == 1 && y == FLOOR1).then(|| Some(hung(WALL_ST, st.out.back())));
    }
    if ax.shoulder != 0 && y == ax.top / 2 + 1 {
        let up = if ax.shoulder > 0 {
            along(st)
        } else {
            along(st).back()
        };
        return Some(Some(stair(WALL_ST, up)));
    }
    if 2 * y > ax.top {
        return match (2 * y == ax.top + 1, y >= PARAPET) {
            (true, _) => Some(Some(Part::Slab(WALL_SLAB, false))),
            (_, true) => Some(None),
            _ => None,
        };
    }
    if ax.windows.iter().any(|&(lo, hi)| (lo..=hi).contains(&y)) {
        return if k == face - 1 { put(PANE) } else { Some(None) };
    }
    if let (true, Some((y0, tiles))) = (k == face, ax.flower) {
        if (y0..y0 + 3).contains(&y) {
            return put(tiles[(y - y0) as usize]);
        }
    }
    if let (true, 10 | 11, Some(col)) = (k == face, y, ax.heart) {
        return put(match (y, col) {
            (11, _) => LILAC,
            (_, 0) => RED,
            _ => BLUE,
        });
    }
    put(if y <= 4 { CUSHION } else { WALL })
}

/// Distance to the nearest eaves, up to the flat top of the ridge, and its side.
fn eaves(x: f64, z: f64) -> (f64, usize) {
    let (d, side) = (0..OUTLINE.len())
        .filter(|i| !PARTY.contains(i))
        .map(|i| (distance(corner(i), corner(i + 1), x, z), i))
        .min_by(|a, c| a.0.total_cmp(&c.0))
        .unwrap_or((0.0, 0));
    (d.min(6.0), side)
}

/// The tile at a place of the roof: green under a small regular zigzag, orange over it.
fn tile(x: f64, z: f64) -> (Block, Block) {
    let (up, side) = eaves(x, z);
    let (ax, az) = corner(side);
    let along = (x - ax).hypot(z - az);
    let zig = ((along / 5.0).fract() - 0.5).abs() * 2.0;
    if up < 2.6 + 1.8 * zig {
        (TILE_LOW, TILE_LOW_SLAB)
    } else {
        (TILE_TOP, TILE_TOP_SLAB)
    }
}

fn body(x: f64, z: f64, y: i32) -> Option<Part> {
    let (near, side) = (0..OUTLINE.len())
        .map(|i| (distance(corner(i), corner(i + 1), x, z), i))
        .min_by(|a, c| a.0.total_cmp(&c.0))?;
    if y == 0 {
        return Some(b(POLISHED_ANDESITE));
    }
    let party = PARTY.contains(&side) && near < 1.4;
    let (d, ..) = eaves(x, z);
    let h = EAVES + PITCH * d;
    let yf = f64::from(y);
    if y >= PARAPET {
        let (full, slab) = tile(x, z);
        if yf <= h {
            return if party {
                Some(b(BRICK))
            } else {
                (yf > h - 2.6).then(|| b(full))
            };
        }
        return (yf - 0.5 <= h).then_some(Part::Slab(slab, false));
    }
    if near < 1.4 {
        if party {
            return Some(b(BRICK));
        }
        // The street fronts are walled panel by panel in `grid`.
        if side < STREET - 1 {
            return if matches!(y, FLOOR1 | FLOOR2) {
                Some(b(FLOOR))
            } else {
                None
            };
        }
        // The court side: plain windows 4 m apart.
        let (ax, az) = corner(side);
        let along = (x - ax).hypot(z - az);
        if side >= STREET
            && (along + 2.6).rem_euclid(4.0) < 1.4
            && matches!(y, 2..=4 | 7..=9 | 11..=13)
        {
            return Some(b(PANE));
        }
        return Some(b(if y == 1 { CUSHION } else { WALL }));
    }
    match y {
        FLOOR1 | FLOOR2 => {
            let lamp = x.rem_euclid(5.0) < 1.0 && z.rem_euclid(5.0) < 1.0;
            Some(b(if lamp { SHROOMLIGHT } else { FLOOR }))
        }
        _ => None,
    }
}

/// A ceramic finial: a yellow post under a green bud.
fn finial(g: &mut Grid, x: i32, z: i32) {
    let Some(top) = (PARAPET..30).rev().find(|&y| g.get(x, y, z).is_some()) else {
        return;
    };
    g.set(x, top, z, b(YELLOW));
    g.set(x, top + 1, z, b(YELLOW));
    g.set(x, top + 2, z, b(MOSS_BLOCK));
}

fn grid() -> Grid {
    let poly: Vec<(f64, f64)> = (0..OUTLINE.len()).map(corner).collect();
    let mut g = Grid::default();
    for z in 0..SIZE.1 {
        for x in 0..SIZE.0 {
            let (cx, cz) = (f64::from(x) + 0.5, f64::from(z) + 0.5);
            if !inside(&poly, cx, cz) {
                continue;
            }
            for y in 0..GROUND_Y + HEIGHT {
                if let Some(p) = body(cx, cz, y) {
                    g.set(x, y, z, p);
                }
            }
        }
    }
    let mut all = steps(&poly[..STREET]);
    for (side, widths) in PANELS.iter().enumerate() {
        panels(&mut all, side, widths);
    }
    // Nothing of the mapped body stands before a panel, and its floors run on to the wall.
    for st in &all {
        for (k, y) in (1..=4).flat_map(|k| (0..GROUND_Y + HEIGHT).map(move |y| (k, y))) {
            let (x, z) = st.at(k);
            g.clear(x, y, z);
        }
    }
    for st in &all {
        let edge = place(PANELS[st.side], st.i);
        let edge = edge.1 == 0 || edge.1 == PANELS[st.side][edge.0] - 1;
        for k in -5..=0 {
            let (x, z) = st.at(k);
            for y in 0..PARAPET {
                if k < -2 {
                    let blk = match y {
                        0 => POLISHED_ANDESITE,
                        FLOOR1 | FLOOR2 => FLOOR,
                        _ => continue,
                    };
                    g.cells.entry((x, y, z)).or_insert(b(blk));
                } else {
                    let red = (1..=4).contains(&y) && (k == 0 || edge);
                    g.set(
                        x,
                        y,
                        z,
                        b(if y == 0 {
                            POLISHED_ANDESITE
                        } else if red {
                            CUSHION
                        } else {
                            WALL
                        }),
                    );
                }
            }
        }
    }
    // The long fronts first, then the two cut corners between them.
    all.sort_by_key(|st| st.side % 2);
    for st in &all {
        let ax = axis(st);
        let edge = place(PANELS[st.side], st.i);
        let edge = edge.1 == 0 || edge.1 == PANELS[st.side][edge.0] - 1;
        let open = ax.ground || ax.windows[0].1 > 0;
        for k in -2..=2 {
            let (x, z) = st.at(k);
            for y in 1..GROUND_Y + HEIGHT {
                // Behind its face a pier stays as it is, or the ends of the panels would open.
                if k < 0 && edge && !open && y < PARAPET {
                    continue;
                }
                match facade(st, &ax, k, y) {
                    Some(Some(p)) => g.set(x, y, z, p),
                    Some(None) => g.clear(x, y, z),
                    None => {}
                }
            }
        }
    }
    // The band runs unbroken round every step of the wall, corners first, then straight before it.
    let house: std::collections::BTreeSet<(i32, i32)> = g
        .cells
        .keys()
        .filter(|c| c.1 == 0)
        .map(|&(x, _, z)| (x, z))
        .collect();
    for straight in [false, true] {
        for st in &all {
            for (k, dx, dz) in (-2..=0)
                .flat_map(|k| (-1..=1).flat_map(move |dx| (-1..=1).map(move |dz| (k, dx, dz))))
            {
                let (x, z) = st.at(k);
                let cell = (x + dx, z + dz);
                if house.contains(&cell) || straight && cell != st.at(1) {
                    continue;
                }
                for y in [5, 6] {
                    if !(y == 6 && axis(st).out > 0) {
                        g.clear(cell.0, y, cell.1);
                    }
                    if let Some(p) = band_part(st, y) {
                        g.set(cell.0, y, cell.1, p);
                    }
                }
            }
        }
    }
    for st in all.iter().filter(|st| axis(st).door) {
        for y in 1..=2 {
            for k in -3..=1 {
                let (x, z) = st.at(k);
                g.clear(x, y, z);
            }
            let (x, z) = st.at(-1);
            // Of a double door the leaves hang on the outer sides.
            let left = st.side != 3 || st.i == 1;
            g.set(x, y, z, Part::Door(st.out.back(), left, y == 2));
        }
    }
    // Red rolls up the hips of the two street corners, a ceramic finial where each meets the ridge.
    for (from, to) in [
        (2, (3.4, -11.6)),
        (1, (5.9, -11.6)),
        (3, (-15.6, 1.6)),
        (4, (-15.6, 4.6)),
    ] {
        let (ax, az) = corner(from);
        let (cx, cz) = (to.0 + ANCHOR_X, to.1 + ANCHOR_Z);
        for n in 30..=100 {
            let t = f64::from(n) / 100.0;
            let (x, z) = (
                (ax + (cx - ax) * t).floor() as i32,
                (az + (cz - az) * t).floor() as i32,
            );
            if let Some(y) = (PARAPET..30).rev().find(|&y| g.get(x, y, z).is_some()) {
                g.set(
                    x,
                    y,
                    z,
                    if matches!(g.get(x, y, z), Some(Part::Slab(..))) {
                        Part::Slab(HIP_SLAB, false)
                    } else {
                        b(HIP)
                    },
                );
            }
        }
        finial(&mut g, cx.floor() as i32, cz.floor() as i32);
    }
    drop_floating(&mut g, GROUND_Y, 40);
    g
}

pub fn build() -> PalettizedSchematic {
    let mut model = finish(&grid());
    for state in &mut model.palette {
        if state.block == DARK_OAK_DOOR_LOWER || state.block == DARK_OAK_DOOR_UPPER {
            state.block = WAXED_OXIDIZED_COPPER_DOOR;
        }
    }
    model
}
