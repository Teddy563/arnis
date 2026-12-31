//! What runs above the streets: overpasses on pillars with their ramps, the walkways and
//! footbridges round whole blocks, and what stands on the roofs of the rooms blocks. Each
//! is a pure function of the seed and a cell. Uses only the plan and the column types.

use crate::infinite_city_column::{Column, Mat};
use crate::infinite_city_glitch as glitch;
use crate::infinite_city_map::{kind, MapCell};
use crate::infinite_city_plan::*;

/// Mean distance between two overpasses that run the same way.
const SPACE: i64 = 560;
/// Height of the deck blocks: the ones running north-south, and those crossing over them.
pub const DECK_NS: i32 = 10;
pub const DECK_EW: i32 = 18;
/// A line is looked at in pieces this long; about one piece end in six is a dead end.
const PIECE: i64 = 300;
/// Half the gap of a dead end.
const GAP: i64 = 28;

const SALT_LINE: u64 = 60;
const SALT_END: u64 = 61;
const SALT_RAMP: u64 = 62;
const SALT_SKY: u64 = 63;

/// One overpass: `ns` runs north-south (its place is an x), otherwise east-west.
#[derive(Clone, Copy)]
pub struct Line {
    pub ns: bool,
    pub n: i64,
    /// Half its width: 3 (two lanes), 4 (three) or 6 (four).
    pub half: i64,
}

impl Line {
    fn new(seed: u64, ns: bool, n: i64) -> Line {
        let what = SALT_LINE + u64::from(ns);
        let half = Rng::new(seed, what, n, 1).pick(&[3, 3, 4, 6]);
        Line { ns, n, half }
    }

    /// Where the middle of the line is at `along`: long gentle curves.
    pub fn middle(&self, seed: u64, along: i64) -> i64 {
        let what = SALT_LINE + u64::from(self.ns);
        let base = self.n * SPACE
            + if self.ns { 150 } else { 330 }
            + Rng::new(seed, what, self.n, 0).range(-80, 80);
        let drift = noise(seed, what + 10, self.n * SPACE, along, 420) - 0.5;
        base + (drift * 130.0).round() as i64
    }

    /// The two lines of a direction that can reach `across`.
    pub fn near(seed: u64, ns: bool, across: i64) -> [Line; 2] {
        let n = (across - if ns { 150 } else { 330 }).div_euclid(SPACE);
        [Line::new(seed, ns, n), Line::new(seed, ns, n + 1)]
    }

    pub fn deck(&self) -> i32 {
        if self.ns {
            DECK_NS
        } else {
            DECK_EW
        }
    }

    /// How far `along` is from a dead end: negative inside the gap.
    #[allow(clippy::wrong_self_convention)]
    fn from_end(&self, seed: u64, along: i64) -> i64 {
        let k = (along + PIECE / 2).div_euclid(PIECE);
        let ends = Rng::new(seed, SALT_END + u64::from(self.ns) * 7, self.n, k).one_in(6);
        if ends {
            (along - k * PIECE).abs() - GAP
        } else {
            i64::MAX
        }
    }
}

/// The ramps of a line: where one leaves, down a street that crosses under it.
struct Ramp {
    /// How far along the ramp this cell is, from the deck's edge.
    d: i64,
    /// -1 or 1 on each side of the line.
    side: i64,
}

/// The ramp of `line` over the cell, if one passes here: `u` across the line, `v` along.
fn ramp(seed: u64, line: &Line, x: i64, z: i64) -> Option<Ramp> {
    let length = 2 * i64::from(line.deck());
    // The street the ramp follows, as the range of cells along the line that it takes.
    let (streets, u, v): ([(i64, i64, i64); 2], i64, i64) = if line.ns {
        let i = x.div_euclid(AVENUE);
        let j = z.div_euclid(CROSS);
        let at = |c: i64| (i, c, cross_z(seed, i, c));
        ([at(j), at(j + 1)], x, z)
    } else {
        let i = x.div_euclid(AVENUE);
        let at = |c: i64| (c, 0, avenue_x(seed, c, z));
        ([at(i), at(i + 1)], z, x)
    };
    for (i, j, street) in streets {
        // 3 wide, to one side of the street's middle
        if v < street - 2 || v > street || (line.ns && no_street(seed, i, j)) {
            continue;
        }
        let mut r = Rng::new(
            seed,
            SALT_RAMP + u64::from(line.ns),
            line.n * 1_000_003 + i,
            j,
        );
        if !r.one_in(3) {
            continue;
        }
        let side = if r.one_in(2) { 1 } else { -1 };
        let edge = line.middle(seed, v) + side * (line.half + 1);
        let d = (u - edge) * side;
        // -1 is the deck's own edge, where the rail is left open
        if (-1..length).contains(&d) && line.from_end(seed, v) > 4 {
            return Some(Ramp { d, side });
        }
    }
    None
}

/// Whether the deck of any north-south overpass lies over `x, z`, with `slack` to spare.
pub fn under_ns(seed: u64, x: i64, z: i64, slack: i64) -> bool {
    Line::near(seed, true, x)
        .iter()
        .any(|l| (x - l.middle(seed, z)).abs() <= l.half + slack && l.from_end(seed, z) > 0)
}

/// The overpasses at `x, z`: blocks into `col`, the top of them returned.
pub fn overpass(
    seed: u64,
    level: Anomalies,
    x: i64,
    z: i64,
    ground: MapCell,
    col: &mut Column,
) -> Option<MapCell> {
    let mut top: Option<MapCell> = None;
    // a deck stops short of a glitch district, at a clean edge with a rail; asked only where
    // there is a deck, as it is slow
    let by_glitch = || {
        [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .iter()
            .any(|d| glitch::at(seed, level, x + d.0, z + d.1, 8).is_some())
    };
    let from = col.ops.len();
    let mut show = |kind: u8, height: i32, part: u8| {
        if top.is_none_or(|t| i32::from(t.height) <= height) {
            top = Some(MapCell {
                kind,
                height: height as u8,
                part,
                glitch: 0,
            });
        }
    };
    for ns in [true, false] {
        let (across, along) = if ns { (x, z) } else { (z, x) };
        for line in Line::near(seed, ns, across) {
            let deck = line.deck();
            let off = across - line.middle(seed, along);
            // further than the longest ramp
            if off.abs() > line.half + 2 * i64::from(deck) + 3 {
                continue;
            }
            let end = line.from_end(seed, along);
            let leaving = off.abs() >= line.half
                && ramp(seed, &line, x, z).is_some_and(|r| r.side == off.signum());
            if off.abs() == line.half + 1 && end >= 0 && !leaving {
                // the wall of the opening through a house
                col.over_solid(Mat::Smooth, deck, deck + 6);
            }
            if off.abs() <= line.half && end >= 0 {
                col.over_solid(Mat::Air, deck + 1, deck + 5);
                col.over_solid(Mat::Smooth, deck + 6, deck + 6);
                let lane = off == 0 || (line.half == 6 && off.abs() == 3);
                let paint = lane && along.rem_euclid(6) < 3;
                col.at(if paint { Mat::RoadLine } else { Mat::Road }, deck);
                show(kind::DECK, deck, 0);
                if (off.abs() == line.half && !leaving) || end == 0 || by_glitch() {
                    col.at(
                        if (off.abs() == line.half) == ns {
                            Mat::RailZ
                        } else {
                            Mat::RailX
                        },
                        deck + 1,
                    );
                    show(kind::DECK, deck + 1, 1);
                    if along.rem_euclid(16) == 8 && off.abs() == line.half {
                        col.set(Mat::Fence, deck + 2, deck + 4);
                        col.at(Mat::Lantern, deck + 5);
                        show(kind::DECK, deck + 5, 2);
                    }
                }
                // a beam under the edges, and pillars in pairs clear of roads
                if off.abs() == line.half {
                    col.at(Mat::StoneBrick, deck - 1);
                }
                let road = matches!(ground.kind, kind::AVENUE | kind::STREET);
                if along.rem_euclid(14) < 2
                    && off.abs() == line.half - 1
                    && !road
                    && !(!ns && under_ns(seed, x, z, 1))
                {
                    col.set(Mat::StoneBrick, 1, deck - 1);
                }
                if along.rem_euclid(14) == 0 && off.abs() < line.half {
                    col.at(Mat::StoneBrick, deck - 1);
                }
            }
            if let Some(r) = ramp(seed, &line, x, z).filter(|r| r.d >= 0) {
                // the top of the walking surface in half blocks: from the deck down to the street
                let halves = 2 * (deck + 1) - 1 - r.d as i32;
                let y = halves.div_euclid(2);
                let step = if halves % 2 == 0 { y - 1 } else { y };
                col.over_solid(Mat::Air, step + 1, step + 4);
                col.at(
                    if halves % 2 == 0 {
                        Mat::StoneBrick
                    } else {
                        Mat::Slab
                    },
                    step,
                );
                if r.d % 6 == 0 && step > 2 {
                    col.set(Mat::StoneBrick, 1, step - 1);
                }
                show(kind::STAIRS, step, 0);
            }
        }
    }
    if col.ops.len() > from && glitch::at(seed, level, x, z, 8).is_some() {
        col.ops.truncate(from);
        return None;
    }
    top
}

// ---------------------------------------------------------------- walkways and footbridges

/// Floors of the walkways, at the floors of the houses (4 apart).
const LEVELS: [i32; 3] = [4, 8, 12];

/// Whether the blocks around here are a walkway quarter.
pub fn walk_quarter(seed: u64, level: Anomalies, b: &Block) -> bool {
    if crate::infinite_city_family::site(seed, level, b.i, b.j).is_some()
        || open_land(seed, (b.x0 + b.x1) / 2, (b.z0 + b.z1) / 2)
        || river_off(seed, (b.x0 + b.x1) / 2, b.z0).abs() < 90
    {
        return false;
    }
    noise(seed, SALT_SKY, (b.x0 + b.x1) / 2, (b.z0 + b.z1) / 2, 320) > 0.56
}

/// How many storeys of walkway run round a block (0: none).
pub fn walk_levels(seed: u64, level: Anomalies, b: &Block) -> usize {
    thread_local! {
        static LEVELLED: Memo<usize> = Memo::new();
    }
    // asked for every cell near the block, and finding open land is slow
    let key = (
        seed ^ (level as u64) << 40 ^ u64::from(city_share()) << 44,
        b.i,
        b.j,
    );
    LEVELLED.with(|m| m.get(key, || levels_of(seed, level, b)))
}

fn levels_of(seed: u64, level: Anomalies, b: &Block) -> usize {
    if !walk_quarter(seed, level, b) {
        return 0;
    }
    1 + Rng::new(seed, SALT_SKY + 1, b.i, b.j).range(0, 2) as usize
}

/// The ring of a walkway: the house fronts of block `b`, and how far outside them.
fn ring(b: &Block, x: i64, z: i64) -> Option<(i64, bool, i64)> {
    let (x0, z0, x1, z1) = (b.x0 + 2, b.z0 + 2, b.x1 - 2, b.z1 - 2);
    let out = (x0 - x).max(x - x1).max(z0 - z).max(z - z1);
    // (distance out, whether on a north or south side, position along the side)
    let ns_side = (z0 - z).max(z - z1) >= (x0 - x).max(x - x1);
    (0..=3)
        .contains(&out)
        .then_some((out, ns_side, if ns_side { x - x0 } else { z - z0 }))
}

/// Doorways from a walkway into the house fronts behind it, one every few blocks.
fn doorway(b: &Block, x: i64, z: i64, levels: usize, col: &mut Column) {
    let (x0, z0, x1, z1) = (b.x0 + 2, b.z0 + 2, b.x1 - 2, b.z1 - 2);
    let out = (x0 - x).max(x - x1).max(z0 - z).max(z - z1);
    let ns_side = (z0 - z).max(z - z1) >= (x0 - x).max(x - x1);
    let (t, length) = if ns_side {
        (x - x0, x1 - x0)
    } else {
        (z - z0, z1 - z0)
    };
    if (-2..=0).contains(&out) && t > 2 && t < length - 2 && t % 9 == 4 {
        for &y in &LEVELS[..levels] {
            col.over_solid(Mat::Air, y + 1, y + 2);
        }
    }
}

/// What the walkways of this part of town are made of: wood, stone brick with iron bars, or
/// grey concrete.
fn restyle(seed: u64, b: &Block, col: &mut Column, from: usize) {
    let n = noise(
        seed,
        SALT_SKY + 9,
        (b.x0 + b.x1) / 2,
        (b.z0 + b.z1) / 2,
        500,
    );
    if n < 0.45 {
        return;
    }
    let stone = n < 0.57;
    for op in &mut col.ops[from..] {
        op.mat = match op.mat {
            Mat::Planks if stone => Mat::WalkStone,
            Mat::Planks => Mat::WalkConcrete,
            Mat::Fence if stone => Mat::StoneBrick,
            Mat::Fence => Mat::DarkGray,
            Mat::FenceX if stone => Mat::BarsX,
            Mat::FenceZ if stone => Mat::BarsZ,
            // a concrete parapet, not counted as floor
            Mat::FenceX | Mat::FenceZ => Mat::DarkGray,
            other => other,
        };
    }
}

/// Whether an upper floor that stops under an overpass ends beside this cell.
fn last_before_deck(seed: u64, x: i64, z: i64) -> bool {
    [(1, 0), (-1, 0), (0, 1), (0, -1)]
        .iter()
        .any(|d| !under_ns(seed, x + d.0, z + d.1, 2))
}

/// The rail across the end of such a floor, only into empty cells.
fn end_rail(y: i32, col: &mut Column) {
    col.at(Mat::Ledge, y);
    col.at(Mat::Railing, y + 1);
}

/// The walkway of block `b` at a cell.
fn walkway(
    seed: u64,
    level: Anomalies,
    b: &Block,
    x: i64,
    z: i64,
    col: &mut Column,
) -> Option<MapCell> {
    let levels = walk_levels(seed, level, b);
    if levels == 0 {
        return None;
    }
    doorway(b, x, z, levels, col);
    let (out, ns_side, t) = ring(b, x, z)?;
    // the line of the house fronts: where no house stands as high as the walk, it has a rail
    let behind = (out == 0).then(|| crate::infinite_city_map::ground(seed, level, x, z));
    let house = behind.is_some_and(|c| {
        matches!(
            c.kind,
            kind::BUILDING | kind::TOWER | kind::WAREHOUSE | kind::ROOMS
        )
    });
    let mut r = Rng::new(seed, SALT_SKY + 2, b.i, b.j);
    let length = if ns_side {
        b.x1 - b.x0 - 4
    } else {
        b.z1 - b.z0 - 4
    };
    let corner = t < 0 || t > length;
    // The stairs climb the north side: one flight from the street, one from floor to floor.
    let north = ns_side && z < b.z0 + 2;
    let first = r.range(3, 8);
    let flight = |k: usize| {
        // start along the side, and the floor it starts on
        let (start, from) = if k == 0 {
            (first, 0)
        } else {
            (first + 8 * k as i64, LEVELS[k - 1])
        };
        (start, from, LEVELS[k] - from)
    };
    let under_deck = under_ns(seed, x, z, 2);
    let mut top = None;
    for k in 0..levels {
        let y = LEVELS[k];
        // under an overpass only the lowest walkway goes on
        if k > 0 && under_deck {
            if last_before_deck(seed, x, z) {
                end_rail(y, col);
            }
            continue;
        }
        let (start, _, rise) = flight(k);
        let hole = north && out == 3 && !corner && (start..start + i64::from(rise)).contains(&t);
        if out == 0 {
            // into empty cells only, so a house wall stays as it is
            col.at(Mat::Ledge, y);
            col.at(Mat::Railing, y + 1);
            if !(house && behind.is_some_and(|c| i32::from(c.height) > y)) {
                top = Some(MapCell {
                    kind: kind::BRIDGE,
                    height: y as u8 + 1,
                    part: 1,
                    glitch: 0,
                });
            }
        } else if !hole {
            col.at(Mat::Planks, y);
            col.over_solid(Mat::Air, y + 1, y + 3);
            top = Some(MapCell {
                kind: kind::BRIDGE,
                height: y as u8,
                part: 0,
                glitch: 0,
            });
            // the walk has a rail along its stair well, short of the step that is level with it
            let well =
                north && out == 2 && !corner && (start..start + i64::from(rise) - 1).contains(&t);
            if out == 3 || well {
                col.at(if ns_side { Mat::FenceX } else { Mat::FenceZ }, y + 1);
                top = Some(MapCell {
                    kind: kind::BRIDGE,
                    height: y as u8 + 1,
                    part: 1,
                    glitch: 0,
                });
            }
        }
        // posts down to the street under the outer edge
        if out == 3 && t.rem_euclid(9) == 0 && !hole {
            let from = if k == 0 { 1 } else { LEVELS[k - 1] + 2 };
            col.set(Mat::Fence, from, y - 1);
        }
        // lamps under the floor above or on the rail
        if out == 3 && t.rem_euclid(12) == 6 && !hole {
            col.at(Mat::Lantern, y + 2);
        }
    }
    for k in 0..levels {
        let (start, from, rise) = flight(k);
        if !(north && out == 3 && !corner && !(k > 0 && under_deck))
            || start + i64::from(rise) + 1 > length
        {
            continue;
        }
        let step = t - start;
        if (0..i64::from(rise)).contains(&step) {
            let y = from + 1 + step as i32;
            col.set(Mat::Air, y + 1, y + 3);
            col.at(Mat::StairE, y);
            if k == 0 && step > 0 {
                col.set(Mat::StoneBrick, 1, y - 1);
            }
            top = Some(MapCell {
                kind: kind::STAIRS,
                height: y as u8,
                part: 0,
                glitch: 0,
            });
        }
    }
    // no rail across the foot of the first flight
    top
}

/// The footbridge of the street south of block `a` (to block `b`), or east of it.
#[allow(clippy::too_many_arguments)]
fn bridge(
    seed: u64,
    level: Anomalies,
    a: &Block,
    b: &Block,
    south: bool,
    x: i64,
    z: i64,
    col: &mut Column,
) -> Option<MapCell> {
    let levels = walk_levels(seed, level, a).min(walk_levels(seed, level, b));
    if levels == 0 {
        return None;
    }
    // across the gap between the two rings, and the shared part of the two sides along it
    let (from, to, lo, hi, v, u) = if south {
        (
            a.z1 + 1,
            b.z0 - 1,
            a.x0.max(b.x0) + 4,
            a.x1.min(b.x1) - 4,
            z,
            x,
        )
    } else {
        (
            a.x1 + 1,
            b.x0 - 1,
            a.z0.max(b.z0) + 4,
            a.z1.min(b.z1) - 4,
            x,
            z,
        )
    };
    if v < from - 1 || v > to + 1 || hi - lo < 8 || to <= from {
        return None;
    }
    let mut r = Rng::new(seed, SALT_SKY + 3 + u64::from(south), a.i, a.j);
    let mut top = None;
    for n in 0..1 + (hi - lo) / 40 {
        let mut at = lo + (hi - lo) * (2 * n + 1) / (2 * (1 + (hi - lo) / 40)) + r.range(-3, 3);
        let level = r.range(0, levels as i64 - 1) as usize;
        let covered = r.one_in(2);
        // from above it lands on the north side, where the stairs come up: step past their well
        if south {
            let first = Rng::new(seed, SALT_SKY + 2, b.i, b.j).range(3, 8);
            let well = b.x0 + 2 + first + 8 * level as i64;
            if (well - 3..=well + 6).contains(&at) {
                at = if well + 7 <= hi { well + 7 } else { well - 4 };
            }
        }
        let side = (u - at).abs();
        if side > 2 {
            continue;
        }
        // an upper footbridge stops at an overpass, with a rail across its end
        if level > 0 && under_ns(seed, x, z, 2) {
            if last_before_deck(seed, x, z) {
                end_rail(LEVELS[level], col);
            }
            continue;
        }
        let y = LEVELS[level];
        let inside = v >= from && v <= to;
        col.at(Mat::Planks, y);
        // the rails of the two rings are open where the bridge arrives
        col.set(Mat::Air, y + 1, y + 3);
        let mut height = y;
        if side == 2 && inside {
            col.at(if south { Mat::FenceZ } else { Mat::FenceX }, y + 1);
            height = y + 1;
            if covered {
                col.set(Mat::Glass, y + 2, y + 2);
                col.at(Mat::Fence, y + 3);
            }
        }
        if covered && inside {
            col.at(Mat::RoofSlab, y + 4);
            height = y + 4;
            if side == 0 && (v - from) % 4 == 2 {
                col.at(Mat::HangingLantern, y + 3);
            }
        }
        top = Some(MapCell {
            kind: kind::BRIDGE,
            height: height as u8,
            part: u8::from(covered),
            glitch: 0,
        });
    }
    top
}

/// Walkways and footbridges at `x, z`, in strip `i` with cross streets `j` below and above.
pub fn walks(
    seed: u64,
    level: Anomalies,
    i: i64,
    j: i64,
    x: i64,
    z: i64,
    col: &mut Column,
) -> Option<MapCell> {
    let mut top: Option<MapCell> = None;
    let higher = |t: &mut Option<MapCell>, n: Option<MapCell>| {
        if n.is_some_and(|n| t.is_none_or(|t| n.height >= t.height)) {
            *t = n;
        }
    };
    let row = |i: i64, j: i64| if no_street(seed, i, j) { j - 1 } else { j };
    for a in [i - 1, i, i + 1] {
        // a block two rows deep starts two rows up
        for c in [j - 2, j - 1, j, j + 1] {
            if no_street(seed, a, c) {
                continue;
            }
            let Some(b) = block(seed, a, c) else { continue };
            // its footbridges go east and south, over a gap that can be wide
            if x < b.x0 - 20 || x > b.x1 + 64 || z < b.z0 - 16 || z > b.z1 + 48 {
                continue;
            }
            // no walkway here, so no footbridge from here either
            if walk_levels(seed, level, &b) == 0
                || glitch::district_of(seed, level, b.i, b.j).is_some()
            {
                continue;
            }
            let from = col.ops.len();
            higher(&mut top, walkway(seed, level, &b, x, z, col));
            let below = if no_street(seed, a, c + 1) {
                c + 2
            } else {
                c + 1
            };
            if let Some(s) = block(seed, a, below)
                .filter(|s| glitch::district_of(seed, level, s.i, s.j).is_none())
            {
                higher(&mut top, bridge(seed, level, &b, &s, true, x, z, col));
            }
            // the block across the avenue that shares the most of this side
            let mid = (b.z0 + b.z1) / 2;
            let mut ej = mid.div_euclid(CROSS);
            while mid >= cross_z(seed, a + 1, ej + 1) {
                ej += 1;
            }
            while mid < cross_z(seed, a + 1, ej) {
                ej -= 1;
            }
            if let Some(e) = block(seed, a + 1, row(a + 1, ej))
                .filter(|e| glitch::district_of(seed, level, e.i, e.j).is_none())
            {
                higher(&mut top, bridge(seed, level, &b, &e, false, x, z, col));
            }
            restyle(seed, &b, col, from);
        }
    }
    top
}

// ---------------------------------------------------------------- roofs of the rooms blocks

/// What stands on the flat roof of a rooms block, `area` = `[x0, z0, x1, z1, floors]`: low
/// walls at the house joints, stair heads, skylights and vent boxes.
pub fn rooftop(seed: u64, area: [i64; 5], x: i64, z: i64, col: &mut Column) -> MapCell {
    let [x0, z0, x1, z1, floors] = area;
    let y = (floors * 5) as i32;
    let at = |height: i32, part: u8| MapCell {
        kind: kind::ROOMS,
        height: height as u8,
        part,
        glitch: 0,
    };
    // the outer rows of the top storey are roof terraces (`infinite_city_rooms`)
    let row = if z < z0 + 6 {
        z0.div_euclid(6)
    } else {
        z1.div_euclid(6) - 1
    };
    let in_outer = z < z0 + 6 || z > z1 - 6;
    if floors >= 3 && in_outer && row.rem_euclid(3) != 1 {
        let edge = z == z0 || z == z1;
        return at(y - 5 + i32::from(edge), u8::from(edge));
    }
    if x == x0 || x == x1 || z == z0 || z == z1 {
        return at(y + 1, 1);
    }
    // houses of the roof: 17 by 23, as the fronts change colour
    let (hx, hz) = (x.div_euclid(17), z.div_euclid(23));
    if x.rem_euclid(17) == 0 || z.rem_euclid(23) == 0 {
        col.at(Mat::Brick, y + 1);
        return at(y + 1, 1);
    }
    let mut r = Rng::new(seed, 64, hx, hz);
    // one stair head, one or two skylights, some vent boxes in each
    let (u, v) = (x.rem_euclid(17), z.rem_euclid(23));
    let (su, sv) = (r.range(3, 10), r.range(3, 7));
    if (su..su + 4).contains(&u) && (sv..sv + 4).contains(&v) {
        col.set(Mat::Brick, y + 1, y + 3);
        col.at(Mat::Roof, y + 4);
        if u == su + 1 && v == sv + 3 {
            col.set(Mat::Iron, y + 1, y + 2);
        }
        return at(y + 4, 3);
    }
    let (lu, lv) = (r.range(3, 11), r.range(12, 17));
    if (lu..lu + 4).contains(&u) && (lv..lv + 3).contains(&v) {
        let edge = u == lu || u == lu + 3 || v == lv || v == lv + 2;
        col.at(if edge { Mat::Smooth } else { Mat::Skylight }, y + 1);
        return at(y + 1, if edge { 3 } else { 2 });
    }
    for _ in 0..3 {
        let (bu, bv, tall) = (r.range(2, 14), r.range(8, 20), r.range(1, 2) as i32);
        if (bu..bu + 2).contains(&u) && v == bv {
            col.set(Mat::Iron, y + 1, y + tall);
            return at(y + tall, 3);
        }
    }
    at(y, 0)
}
