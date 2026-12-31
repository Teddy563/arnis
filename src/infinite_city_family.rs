//! Shape families: a city block that is one design instead of a row of plain houses
//! (STYLES.md). Such a block holds no houses; the family is built here, as columns. Pure
//! functions of the seed and a cell, so the map and the world agree.

use crate::infinite_city_column::{Column, Mat};
use crate::infinite_city_plan::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    SameRow = 1,
    StepHill,
    ArcadeSquare,
    LongWall,
    WindowCube,
    BathHall,
}

#[cfg(test)]
pub const ALL: [Family; 6] = {
    use Family::*;
    [
        SameRow,
        StepHill,
        ArcadeSquare,
        LongWall,
        WindowCube,
        BathHall,
    ]
};

const SALT: u64 = 90;
/// Blocks of one strip that a Long Wall may run through.
const RUN: i64 = 3;
/// How far the Long Wall is from front to back.
const DEEP: i64 = 12;

/// What a family block is.
#[derive(Clone, Copy, Debug)]
pub struct Site {
    pub family: Family,
    pub block: Block,
    /// Long Wall: the west face, and the rows the whole wall covers.
    pub wall: (i64, i64, i64),
    /// Whether this block carries the one thing that is not right.
    pub detail: bool,
}

/// About one block in ten at normal, one in thirty at low, and never close to another.
fn detail(seed: u64, level: Anomalies, i: i64, j: i64) -> bool {
    let of_hundred = match level {
        Anomalies::Off => 0,
        Anomalies::Low => 12,
        Anomalies::Normal => 40,
    };
    calm(seed, level, i, j) && Rng::new(seed, SALT + 1, i, j).range(0, 99) < of_hundred
}

/// Whether nothing else wants the ground of a block: no avenue, water, open land, glitch
/// district or overpass.
fn free(seed: u64, level: Anomalies, b: &Block) -> bool {
    if b.kind != Kind::Houses
        || on_diagonal(
            seed,
            &[(b.x0, b.z0), (b.x1, b.z0), (b.x1, b.z1), (b.x0, b.z1)],
        )
        || crate::infinite_city_glitch::district_of(seed, level, b.i, b.j).is_some()
    {
        return false;
    }
    let ground = crate::infinite_city_map::MapCell {
        kind: 0,
        height: 0,
        part: 0,
        glitch: 0,
    };
    let mut col = Column::default();
    !(b.x0..=b.x1).any(|x| {
        (b.z0..=b.z1).step_by(6).any(|z| {
            crate::infinite_city_air::overpass(seed, level, x, z, ground, &mut col);
            !col.ops.is_empty()
        })
    })
}

/// The west face of the Long Wall through group `m` of strip `i`, and its rows.
fn long_wall(seed: u64, level: Anomalies, i: i64, m: i64) -> Option<(i64, i64, i64)> {
    if !Rng::new(seed, SALT + 2, i, m).one_in(7) {
        return None;
    }
    let (mut x0, mut x1, mut z0, mut z1) = (i64::MIN, i64::MAX, i64::MAX, i64::MIN);
    for j in m * RUN..(m + 1) * RUN {
        let b = block(seed, i, j).or_else(|| block(seed, i, j - 1).filter(|_| j > m * RUN))?;
        if !free(seed, level, &b) {
            return None;
        }
        (x0, x1, z0, z1) = (x0.max(b.x0), x1.min(b.x1), z0.min(b.z0), z1.max(b.z1));
    }
    (x1 - x0 >= DEEP + 2).then_some(((x0 + x1) / 2 - DEEP / 2, z0, z1))
}

fn site_of(seed: u64, level: Anomalies, i: i64, j: i64) -> Option<Site> {
    let block = block(seed, i, j)?;
    let detail = detail(seed, level, i, j);
    if let Some(wall) = long_wall(seed, level, i, j.div_euclid(RUN)) {
        return Some(Site {
            family: Family::LongWall,
            block,
            wall,
            detail,
        });
    }
    let (w, d) = (block.x1 - block.x0 + 1, block.z1 - block.z0 + 1);
    let roll = Rng::new(seed, SALT, i, j).range(0, 99);
    // the halls stand by parks, lakes and baths more often than elsewhere
    let near = place(seed, block.x0, block.z0).region != Region::City
        || place(seed, block.x1, block.z1).region != Region::City
        || place(seed, block.x0 - 120, block.z0).region != Region::City;
    let family = match roll {
        0..=9 if w >= 50 && d >= 26 => Family::SameRow,
        10..=15 if w >= 46 && d >= 44 => Family::StepHill,
        16..=19 if w >= 40 && d >= 52 => Family::ArcadeSquare,
        20..=21 if w >= 50 && d >= 50 => Family::WindowCube,
        22..=23 if w >= 48 && d >= 34 => Family::BathHall,
        24..=33 if near && w >= 48 && d >= 34 => Family::BathHall,
        _ => return None,
    };
    free(seed, level, &block).then_some(Site {
        family,
        block,
        wall: (0, 0, 0),
        detail,
    })
}

thread_local! {
    #[allow(clippy::type_complexity)]
    static SITES: std::cell::RefCell<std::collections::HashMap<(u64, Anomalies, u32, i64, i64), Option<Site>>> = Default::default();
}

/// The family of block `i, j`, if it is one.
pub fn site(seed: u64, level: Anomalies, i: i64, j: i64) -> Option<Site> {
    let key = (seed, level, city_share(), i, j);
    if let Some(s) = SITES.with(|m| m.borrow().get(&key).copied()) {
        return s;
    }
    let s = site_of(seed, level, i, j);
    SITES.with(|m| {
        let mut m = m.borrow_mut();
        if m.len() > 8192 {
            m.clear();
        }
        m.insert(key, s);
    });
    s
}

/// The family that covers `x, z` of strip `i`, cross street row `j`.
pub fn at(seed: u64, level: Anomalies, x: i64, z: i64, i: i64, j: i64) -> Option<Site> {
    let s = site(seed, level, i, j).or_else(|| {
        if block(seed, i, j).is_none() {
            site(seed, level, i, j - 1)
        } else {
            None
        }
    })?;
    let b = &s.block;
    if s.family == Family::LongWall {
        let (x0, z0, z1) = s.wall;
        return (x >= x0 && x < x0 + DEEP && z >= z0 && z <= z1).then_some(s);
    }
    (x >= b.x0 && x <= b.x1 && z >= b.z0 && z <= b.z1).then_some(s)
}

/// Whether a house or a yard of the plain plan has to give way to this site.
pub fn takes(s: &Site, x0: i64, x1: i64) -> bool {
    s.family != Family::LongWall || (x1 >= s.wall.0 - 10 && x0 <= s.wall.0 + DEEP + 9)
}

/// What stands at `x, z` of the family's block. `z` of a Long Wall may lie in a street.
pub fn build(seed: u64, s: &Site, x: i64, z: i64, col: &mut Column) {
    match s.family {
        Family::SameRow => same_row(seed, s, x, z, col),
        Family::StepHill => step_hill(s, x, z, col),
        Family::ArcadeSquare => arcade(seed, s, x, z, col),
        Family::LongWall => wall(seed, s, x, z, col),
        Family::WindowCube => cube(s, x, z, col),
        Family::BathHall => bath(s, x, z, col),
    }
}

/// Which of the houses of a Same Row block is the mirrored one.
fn odd_house(seed: u64, b: &Block) -> (i64, bool) {
    let mut r = Rng::new(seed, SALT + 3, b.i, b.j);
    let n = (b.z1 - b.z0 + 1) / 12;
    (r.range(0, n - 1), r.one_in(2))
}

fn same_row(seed: u64, s: &Site, x: i64, z: i64, col: &mut Column) {
    let b = &s.block;
    let n = (b.z1 - b.z0 + 1) / 12;
    let v = z - b.z0 - (b.z1 - b.z0 + 1 - n * 12) / 2;
    let east = x - b.x0 > (b.x1 - b.x0) / 2;
    // u runs from the street into the lot
    let u = if east { b.x1 - x } else { x - b.x0 };
    col.at(Mat::Grass, 0);
    if u >= 24 {
        back_gardens(b, x, z, col);
        return;
    }
    if v < 0 || v >= n * 12 {
        return;
    }
    let house = v / 12;
    let mut c = v % 12;
    // the other side of the street is the same house turned round
    if east {
        c = 11 - c;
    }
    let (odd, odd_east) = odd_house(seed, b);
    if s.detail && house == odd && east == odd_east {
        c = 11 - c;
    }
    let step = |low: bool| {
        if low != east {
            Mat::DarkStairE
        } else {
            Mat::DarkStairW
        }
    };
    if !(4..=13).contains(&u) {
        if u < 4 && c == 3 {
            col.at(Mat::Smooth, 0);
        } else if u == 1 && c == 7 {
            col.at(Mat::OakLeaves, 1);
        } else if (u == 23 || (u > 13 && (c == 0 || c == 11))) || (u == 0 && c != 3) {
            col.at(Mat::Fence, 1);
        }
        return;
    }
    if !(2..=9).contains(&c) {
        return;
    }
    // roof: two slopes, the ridge along the street
    let rise = (u - 4).min(13 - u) as i32;
    col.at(step(u <= 8), 9 + rise);
    let front = u == 4;
    let back = u == 13;
    let gable = c == 2 || c == 9;
    col.at(Mat::Planks, 0);
    if front || back || gable {
        col.at(Mat::Smooth, 1);
        col.set(Mat::WhiteClay, 2, 8 + if gable { rise } else { 0 });
        let ground = if front {
            matches!(c, 6 | 7)
        } else {
            matches!(c, 4..=7) && back
        };
        // windows with a wooden sill and head
        if ground {
            col.set(Mat::Glass, 2, 3);
            col.at(Mat::Planks, 4);
        }
        if (front || back) && matches!(c, 3 | 4 | 7 | 8) {
            col.at(Mat::Planks, 5);
            col.set(Mat::Glass, 6, 7);
            col.at(Mat::Planks, 8);
        }
        if front && c == 3 {
            col.at(Mat::SpruceDoorLower, 1);
            col.at(Mat::SpruceDoorUpper, 2);
        }
        return;
    }
    // inside: stairs up the side wall, the same furniture everywhere
    col.at(Mat::Planks, 4);
    col.at(Mat::Planks, 8);
    if c == 3 && (8..=12).contains(&u) {
        let y = (u - 8) as i32;
        col.set(Mat::Air, y + 1, 7);
        if y > 0 {
            col.at(if east { Mat::StairW } else { Mat::StairE }, y);
        }
        return;
    }
    match (u, c) {
        (12, 8) => col.at(Mat::Bookshelf, 1),
        (10, 8) => col.at(Mat::Barrel, 1),
        (6, 7) => col.at(Mat::TopSlab, 1),
        (12, 7) => col.at(Mat::Bed, 5),
        (6, 5) => col.at(Mat::HangingLantern, 7),
        (5, 8) => col.at(Mat::Bed, 5),
        _ => {}
    }
}

/// The ground between the two back rows: fenced plots with a shed, a washing line and beds,
/// a path down the middle.
fn back_gardens(b: &Block, x: i64, z: i64, col: &mut Column) {
    let wide = b.x1 - b.x0 + 1 - 48;
    let m = x - b.x0 - 24;
    if m < 0 || m >= wide {
        return;
    }
    let plot = (z - b.z0).rem_euclid(8);
    let from_back = m.min(wide - 1 - m);
    if wide >= 3 && m == wide / 2 {
        col.at(Mat::Gravel, 0);
    } else if plot == 0 {
        col.at(Mat::Fence, 1);
    } else if from_back < 3 && plot <= 3 {
        // the shed, its door toward the path
        if from_back != 2 || plot != 2 {
            col.set(Mat::Planks, 1, 2);
        }
        col.at(Mat::RoofSlab, 3);
    } else if plot <= 3 {
        // vegetables beside the shed, one sort to a plot
        if from_back > 3 {
            col.at(Mat::Farmland, 0);
            let sort = (z - b.z0).div_euclid(8) + from_back / 6;
            col.at(
                if sort % 2 == 0 {
                    Mat::Carrots
                } else {
                    Mat::Wheat
                },
                1,
            );
        }
    } else if plot == 5 && (1..=8).contains(&from_back) {
        if from_back == 1 || from_back == 8 {
            col.set(Mat::Fence, 1, 3);
        } else {
            col.at(Mat::FenceX, 3);
            if from_back % 3 != 1 {
                col.at(Mat::White, 2);
            }
        }
    } else if plot >= 6 && from_back > 9 {
        col.at(Mat::DirtPath, 0);
    } else if plot == 6 && from_back % 4 == 2 {
        col.at(Mat::OakLeaves, 1);
    }
}

/// Depth of one bar of a Step Hill in a block `w` wide, and where the western bar starts.
pub fn step_bars(b: &Block) -> (i64, i64) {
    let deep = ((b.x1 - b.x0 + 1 - 10) / 2).min(21);
    (deep, b.x0 + (b.x1 - b.x0 + 1 - 2 * deep - 10) / 2)
}

fn step_hill(s: &Site, x: i64, z: i64, col: &mut Column) {
    let b = &s.block;
    let (deep, west) = step_bars(b);
    let w = x - west;
    let len = b.z1 - b.z0 + 1;
    let v = z - b.z0;
    col.at(Mat::Andesite, 0);
    if w < 0 || w >= 2 * deep + 10 {
        col.at(Mat::Smooth, 0);
        return;
    }
    // the inner street between the bars, with galleries and the glass over it
    if (deep..deep + 10).contains(&w) {
        let side = (w - deep).min(deep + 9 - w);
        col.at(Mat::GrayGlass, 26);
        if v == 0 || v == len - 1 {
            col.set(Mat::LightGray, 1, 25);
            if (2..8).contains(&(w - deep)) {
                col.set(Mat::Air, 1, 8);
            }
            return;
        }
        if side < 2 {
            for y in [5, 10, 15, 20] {
                col.at(Mat::Smooth, y);
                if side == 1 {
                    col.at(Mat::Fence, y + 1);
                }
            }
            if side == 0 && v % 6 == 3 {
                col.at(Mat::SeaLantern, 5);
            }
        }
        // a dry fountain in the middle
        let (a, c) = ((w - deep - 5).abs(), (v - len / 2).abs());
        if a.max(c) == 3 {
            col.at(Mat::SmoothSand, 1);
        }
        return;
    }
    // distance from the outer face of the bar
    let u = if w < deep { w } else { 2 * deep + 9 - w };
    let storeys = (u / 3).min(4) as i32 + 1;
    let top = 5 * storeys;
    let terrace = storeys < 5;
    col.at(Mat::Smooth, top);
    if v == 0 || v == len - 1 {
        col.set(Mat::LightGray, 1, top);
    } else {
        for k in 0..storeys {
            let low = 5 * k;
            if k > 0 {
                col.at(Mat::Smooth, low);
            }
            let face = i64::from(k) * 3;
            // bays of six: a pier, then five of glass set back by one
            let pier = v % 6 == 0;
            if u == face {
                if pier {
                    col.set(Mat::LightGray, low + 1, low + 4);
                } else {
                    col.at(Mat::LightGray, low + 4);
                }
            } else if u == face + 1 && !pier {
                col.set(Mat::GrayGlass, low + 1, low + 3);
            }
            if u == deep - 1 {
                col.set(
                    if pier { Mat::LightGray } else { Mat::GrayGlass },
                    low + 1,
                    low + 4,
                );
                if v % 6 == 3 {
                    col.set(Mat::Air, low + 1, low + 2);
                }
            }
        }
    }
    // a straight stair in each bar, lanes taking turns
    for k in 0..4 {
        let lane = deep - 3 - (k % 2) * 2;
        if (u == lane || u == lane - 1) && (1..=5).contains(&v) {
            let y = 5 * k as i32 + v as i32;
            col.set(Mat::Air, y + 1, 5 * k as i32 + 7);
            col.at(Mat::StairS, y);
        }
    }
    // planters along the terraces; one row of them is wet
    if terrace && u % 3 == 0 && v > 0 && v < len - 1 {
        let wet = s.detail && storeys == 2 && w < deep;
        if v % 5 == 0 {
            col.at(Mat::Fence, top + 1);
        } else {
            col.at(if wet { Mat::Farmland } else { Mat::Moss }, top);
        }
    }
}

fn arcade(seed: u64, s: &Site, x: i64, z: i64, col: &mut Column) {
    let b = &s.block;
    let (a, c) = (x - b.x0, z - b.z0);
    let (w, d) = (b.x1 - b.x0 + 1, b.z1 - b.z0 + 1);
    let third = Rng::new(seed, SALT + 4, b.i, b.j).one_in(2);
    // depth into a long house, 0 at its face to the square, and the place along it
    let house = if c < 10 {
        Some((9 - c, a))
    } else if c >= d - 10 {
        Some((c - (d - 10), a))
    } else if third && a < 10 && w >= 46 {
        Some((9 - a, c))
    } else {
        None
    };
    col.at(Mat::SmoothSand, 0);
    let Some((deep, along)) = house else {
        if a % 12 == 0 || c % 12 == 0 {
            col.at(Mat::Clay, 0);
        }
        // one low plinth off the middle, with nothing on it
        let (p, q) = (w * 2 / 3, d * 2 / 5);
        if (p..p + 3).contains(&a) && (q..q + 3).contains(&c) {
            col.at(Mat::SmoothSand, 1);
            if !s.detail && a == p + 1 && c == q + 1 {
                col.at(Mat::Pot, 2);
            }
        } else if s.detail && (p + 3..(p + 19).min(w)).contains(&a) && (q..q + 3).contains(&c) {
            col.at(Mat::GrayClay, 0);
        }
        return;
    };
    let bay = along % 6;
    col.at(Mat::CutSand, 17);
    col.at(Mat::SmoothSand, 9);
    match deep {
        0 => {
            if bay < 2 {
                col.set(Mat::CutSand, 1, 8);
            } else if bay == 2 || bay == 5 {
                col.at(Mat::SmoothSand, 8);
            }
            col.set(Mat::SmoothSand, 9, 16);
            if bay == 3 {
                col.set(Mat::BlackGlass, 11, 12);
            }
        }
        1..=4 => {}
        5 => {
            col.set(Mat::OrangeClay, 1, 8);
            col.set(Mat::SmoothSand, 10, 16);
            if along % 18 == 3 {
                col.at(Mat::SpruceDoorLower, 1);
                col.at(Mat::SpruceDoorUpper, 2);
            }
        }
        9 => {
            col.set(Mat::SmoothSand, 1, 16);
            if bay == 3 {
                col.set(Mat::BlackGlass, 3, 4);
                col.set(Mat::BlackGlass, 11, 12);
            }
        }
        _ => {
            // the end walls and the walls between the rooms
            if along % 18 == 0 {
                col.set(Mat::SmoothSand, 1, 16);
            }
        }
    }
    // one lantern, at the far end of the walk
    if deep == 2 && along == 2 {
        col.at(Mat::HangingLantern, 8);
    }
}

fn wall(seed: u64, s: &Site, x: i64, z: i64, col: &mut Column) {
    let (x0, z0, z1) = s.wall;
    let (u, v) = (x - x0, z - z0);
    // over a cross street the wall runs on as a gate, 12 wide
    let row = s.block.j.div_euclid(RUN) * RUN;
    let gate = !(row..row + RUN)
        .any(|j| block(seed, s.block.i, j).is_some_and(|b| z > b.z0 + 2 && z < b.z1 - 2))
        && z > z0 + 2
        && z < z1 - 2;
    col.at(Mat::Smooth, 0);
    col.at(Mat::Stone, 32);
    if u == 0 || u == DEEP - 1 || z == z0 || z == z1 {
        col.at(Mat::Stone, 33);
    } else if v % 48 == 0 && u <= 2 {
        col.set(Mat::Stone, 33, 35);
    }
    for k in 0..8 {
        let low = 4 * k;
        if gate && low < 12 {
            continue;
        }
        col.at(if k == 0 { Mat::Smooth } else { Mat::Andesite }, low);
        let face = u == 0 || u == DEEP - 1;
        // the shadow line at the third ceiling is set back by one
        let shadow = low == 12;
        if face && !shadow {
            col.set(Mat::Stone, low + 1, low + 3);
            // one pattern from end to end
            if v % 4 < 2 {
                col.set(Mat::Glass, low + 2, low + 3);
            }
        } else if shadow && (u == 1 || u == DEEP - 2) {
            col.set(Mat::DarkGray, low, low + 3);
        } else if (u == 4 || u == 7) && v % 8 != 6 || !face && u != 5 && u != 6 && v % 8 == 0 {
            col.set(Mat::Stone, low + 1, low + 3);
        }
        // the corridor runs straight through, one lantern in nine missing
        if u == 5 && v % 12 == 6 && (v / 12 + i64::from(k)) % 9 != 4 {
            col.at(Mat::HangingLantern, low + 3);
        }
    }
    // the stair: up along the west side, a new flight every storey
    if (1..=3).contains(&u) && (1..=4).contains(&(v % 24)) && !gate {
        for k in 0..7 {
            let y = 4 * k + (v % 24) as i32;
            col.set(Mat::Air, y + 1, 4 * k + 7);
            col.at(Mat::StairS, y);
        }
    }
    if gate {
        // the street's own surface through the gate
        if (z - cross_z(seed, s.block.i, (z + CROSS / 2).div_euclid(CROSS))).abs() <= 2 {
            col.at(Mat::Road, 0);
        }
        col.set(Mat::Air, 1, 11);
        col.at(Mat::Andesite, 12);
        if u == 0 || u == DEEP - 1 {
            col.at(Mat::Stone, 12);
        }
        return;
    }
    // the doors: on the west side only when the wall is not right
    let door = u == 0 || (u == DEEP - 1 && !s.detail);
    if door && v % 8 == 6 {
        col.at(Mat::SpruceDoorLower, 1);
        col.at(Mat::SpruceDoorUpper, 2);
    }
    // the way from the door to the corridor
    if (u == 4 || u == 7) && v % 8 == 6 {
        col.set(Mat::Air, 1, 3);
    }
}

fn cube(s: &Site, x: i64, z: i64, col: &mut Column) {
    let b = &s.block;
    let (a, c) = (x - (b.x0 + b.x1 - 41) / 2, z - (b.z0 + b.z1 - 41) / 2);
    if !(0..42).contains(&a) || !(0..42).contains(&c) {
        col.at(Mat::Grass, 0);
        return;
    }
    col.at(Mat::Gravel, 0);
    // distance from the outer face, and the place along that wall
    let (out, t) = [(c, a), (41 - c, a), (a, c), (41 - a, c)]
        .into_iter()
        .min()
        .unwrap_or((0, 0));
    let south = 41 - c <= c.min(a).min(41 - a);
    let entrance = south && (17..=24).contains(&t);
    if out < 2 {
        col.set(Mat::RedClay, 1, 36);
        col.at(Mat::Granite, 36);
        if t >= 2 && (t - 2) % 5 < 3 && t <= 39 {
            for m in 0..7 {
                col.at(Mat::Granite, 5 * m + 1);
                col.set(Mat::Air, 5 * m + 2, 5 * m + 4);
            }
            // of the 222 openings one has a pane, and a light behind it
            if s.detail && out == 0 && c == 0 && (17..=19).contains(&t) {
                col.set(Mat::Pane, 17, 19);
            }
        }
        if entrance {
            col.set(Mat::Air, 1, 4);
        }
        return;
    }
    if out < 5 {
        for m in 1..=6 {
            col.at(Mat::Smooth, 5 * m);
            if out == 4 {
                col.at(Mat::Iron, 5 * m + 1);
            }
        }
        if out == 2 && t % 5 == 3 && !entrance {
            col.at(Mat::Pot, 1);
        }
        if s.detail && c == 2 && t == 18 {
            col.at(Mat::Lantern, 16);
        }
    }
    // stairs in two opposite corners, the lanes taking turns
    let (p, q) = if a < 21 && c < 21 {
        (a, c)
    } else {
        (41 - a, 41 - c)
    };
    for k in 0..6 {
        let lane = 2 + k % 2;
        if q == i64::from(lane) && (5..=9).contains(&p) {
            let y = 5 * k + (p - 4) as i32;
            col.set(Mat::Air, y + 1, 5 * k + 7);
            col.at(if a < 21 { Mat::StairE } else { Mat::StairW }, y);
        }
    }
    // the keeper's room, the only light
    if (5..=8).contains(&c) && (2..=8).contains(&a) {
        let edge = c == 8 || a == 8;
        if edge && !(c == 8 && a == 5) {
            col.set(Mat::RedClay, 1, 3);
        }
        col.at(Mat::Smooth, 4);
        match (a, c) {
            (2, 5) => col.at(Mat::Bed, 1),
            (3, 5) => col.at(Mat::TopSlab, 1),
            (4, 5) => col.at(Mat::Barrel, 1),
            (4, 6) => col.at(Mat::HangingLantern, 3),
            _ => {}
        }
    }
}

/// The west and north corner of a Bath Hall (44 by 26, with a forecourt on the south).
pub fn bath_corner(b: &Block) -> (i64, i64) {
    ((b.x0 + b.x1 - 43) / 2, (b.z0 + b.z1 - 31) / 2)
}

fn bath(s: &Site, x: i64, z: i64, col: &mut Column) {
    let (x0, z0) = bath_corner(&s.block);
    let (a, c) = (x - x0, z - z0);
    col.at(Mat::Smooth, 0);
    // the porch
    if (18..26).contains(&a) && (26..30).contains(&c) {
        col.at(Mat::WhiteConcrete, 6);
        if (a == 18 || a == 25) && c == 29 {
            col.set(Mat::WhiteConcrete, 1, 5);
        }
        return;
    }
    if !(0..44).contains(&a) || !(0..26).contains(&c) {
        if !(-4..=47).contains(&a) || c < -2 {
            col.at(Mat::Grass, 0);
        }
        return;
    }
    col.at(Mat::Quartz, 0);
    let wall = a == 0 || a == 43 || c == 0 || c == 25;
    // the vault climbs from both long sides to a strip of glass
    let rise = (c.min(25 - c) / 3).min(4) as i32;
    let top = 10 + rise;
    col.at(
        if (11..=14).contains(&c) {
            Mat::Glass
        } else {
            Mat::WhiteConcrete
        },
        top,
    );
    if wall {
        col.set(Mat::WhiteConcrete, 1, top);
        if (c == 0 || c == 25) && a % 6 < 2 && a > 1 && a < 42 {
            col.set(Mat::Glass, 6, 9);
        }
        if c == 25 && (20..24).contains(&a) {
            col.set(Mat::Air, 1, 4);
        }
        return;
    }
    // the basin: four steps down, full of water to the deck
    if (9..34).contains(&a) && (7..19).contains(&c) {
        let deep = 1 + ((a - 9) / 6).min(3) as i32;
        col.set(Mat::Water, 1 - deep, 0);
        col.at(Mat::Quartz, -deep);
        return;
    }
    if (8..=34).contains(&a) && (6..=19).contains(&c) {
        col.at(Mat::Prismarine, 0);
        col.set(Mat::BlueClay, -4, -1);
        if a % 6 == 0 && (c == 6 || c == 19) {
            col.at(Mat::SeaLantern, -1);
        }
        return;
    }
    // changing cabins along both long sides: three wide, a bench at the back and a door to
    // the pool; some doors stand open
    if (1..=3).contains(&c) || (22..=24).contains(&c) {
        let north = c < 13;
        let porch = !north && (18..26).contains(&a);
        if (4..=40).contains(&a) && !porch {
            if a % 4 == 0 {
                col.set(Mat::Planks, 1, 3);
            } else if c == 3 || c == 22 {
                if a % 4 == 2 {
                    let open = (a / 4) % 3 == 1;
                    col.at(
                        if open {
                            Mat::DoorOpenLower
                        } else {
                            Mat::DoorLower
                        },
                        1,
                    );
                    col.at(
                        if open {
                            Mat::DoorOpenUpper
                        } else {
                            Mat::DoorUpper
                        },
                        2,
                    );
                } else {
                    col.set(Mat::Planks, 1, 2);
                }
                col.at(Mat::Planks, 3);
            } else if c == 1 || c == 24 {
                col.at(Mat::Bench, 1);
            }
        }
    }
    // a gallery at the western end
    if a < 6 {
        col.at(Mat::Smooth, 5);
        if a == 5 {
            col.at(Mat::Fence, 6);
        }
        if (10..=14).contains(&c) && (2..=5).contains(&a) {
            let y = 6 - a as i32;
            col.set(Mat::Air, y + 1, 7);
            col.at(Mat::StairW, y);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_block() -> Block {
        Block {
            i: 0,
            j: 0,
            x0: 0,
            z0: 0,
            x1: 59,
            z1: 71,
            out: (-8, 68),
            district: district(7, 0, 0),
            kind: Kind::Houses,
        }
    }

    fn built(s: &Site, x: i64, z: i64) -> Column {
        let mut col = Column::default();
        build(7, s, x, z, &mut col);
        col
    }

    /// What is at height `y`: the last thing put there.
    fn at(col: &Column, y: i32) -> Mat {
        col.ops
            .iter()
            .rev()
            .find(|o| o.y0 <= y && y <= o.y1)
            .map_or(Mat::Air, |o| o.mat)
    }

    fn site_for(family: Family, detail: bool) -> Site {
        Site {
            family,
            block: test_block(),
            wall: (20, 0, 71),
            detail,
        }
    }

    #[test]
    fn same_row_houses_are_copies_but_one_is_mirrored() {
        let house = |s: &Site, east: bool, n: i64| -> Vec<Mat> {
            let mut all = Vec::new();
            for u in 0..24 {
                for c in 0..12 {
                    let (x, c) = if east { (59 - u, 11 - c) } else { (u, c) };
                    let col = built(s, x, n * 12 + c);
                    all.extend((1..14).map(|y| match at(&col, y) {
                        Mat::DarkStairW => Mat::DarkStairE,
                        Mat::StairW => Mat::StairE,
                        m => m,
                    }));
                }
            }
            all
        };
        for (detail, odd) in [(false, 0), (true, 1)] {
            let s = site_for(Family::SameRow, detail);
            let first = house(&s, false, 0);
            let rows: Vec<Vec<Mat>> = [false, true]
                .iter()
                .flat_map(|&e| (0..6).map(move |n| (e, n)))
                .map(|(e, n)| house(&s, e, n))
                .collect();
            let common = rows
                .iter()
                .max_by_key(|h| rows.iter().filter(|o| o == h).count())
                .unwrap_or(&first);
            assert_eq!(
                rows.iter().filter(|h| *h != common).count(),
                odd,
                "detail {detail}"
            );
        }
    }

    #[test]
    fn the_window_cube_has_one_pane_among_222_openings() {
        let count = |detail: bool| {
            let s = site_for(Family::WindowCube, detail);
            let b = s.block;
            let (x0, z0) = ((b.x0 + b.x1 - 41) / 2, (b.z0 + b.z1 - 41) / 2);
            let (mut open, mut glass) = (0, 0);
            for side in 0..4 {
                for k in 0..8 {
                    let t = 2 + 5 * k + 1;
                    let (a, c) = [(t, 0), (t, 41), (0, t), (41, t)][side];
                    let col = built(&s, x0 + a, z0 + c);
                    for m in 0..7 {
                        match at(&col, 5 * m + 3) {
                            Mat::Air if !(side == 1 && m == 0 && (k == 3 || k == 4)) => open += 1,
                            Mat::Pane => glass += 1,
                            _ => {}
                        }
                    }
                }
            }
            (open, glass)
        };
        assert_eq!(count(false), (222, 0));
        assert_eq!(count(true), (221, 1));
    }

    #[test]
    fn the_long_wall_has_doors_on_one_side_when_it_is_not_right() {
        for (detail, east_doors) in [(false, true), (true, false)] {
            let s = site_for(Family::LongWall, detail);
            let doors = |u: i64| {
                (0..72)
                    .filter(|&z| at(&built(&s, 20 + u, z), 1) == Mat::SpruceDoorLower)
                    .count()
            };
            assert!(doors(0) > 0);
            assert_eq!(doors(DEEP - 1) > 0, east_doors);
        }
    }

    #[test]
    fn nothing_but_the_plinth_stands_in_the_arcade_square() {
        let s = site_for(Family::ArcadeSquare, true);
        let mut tall = 0;
        for x in 12..59 {
            for z in 11..61 {
                let col = built(&s, x, z);
                tall += usize::from((1..30).any(|y| at(&col, y) != Mat::Air));
            }
        }
        assert_eq!(tall, 9);
    }

    #[test]
    fn the_basin_of_the_bath_hall_steps_down_by_one() {
        let s = site_for(Family::BathHall, false);
        let (x0, z0) = bath_corner(&s.block);
        let floor = |a: i64| {
            let col = built(&s, x0 + a, z0 + 12);
            (-6..=0)
                .rev()
                .find(|&y| !matches!(at(&col, y), Mat::Air | Mat::Water))
                .unwrap_or(-9)
        };
        let depths: Vec<i32> = (8..34).map(floor).collect();
        assert!(
            depths.windows(2).all(|w| (w[0] - w[1]).abs() <= 1),
            "{depths:?}"
        );
        assert_eq!(floor(33), -4);
    }

    /// One place of each family near the start, for pictures.
    #[test]
    fn every_family_is_found_near_the_start() {
        let mut found = std::collections::BTreeMap::new();
        for r in 0..40i64 {
            for i in -r..=r {
                for j in -r..=r {
                    if i.abs().max(j.abs()) != r {
                        continue;
                    }
                    let Some(s) = site(7, Anomalies::Normal, i, j) else {
                        continue;
                    };
                    let x = if s.family == Family::LongWall {
                        s.wall.0
                    } else {
                        (s.block.x0 + s.block.x1) / 2
                    };
                    let entry = found.entry((s.family as u8, s.detail)).or_insert((
                        s.family,
                        x,
                        (s.block.z0 + s.block.z1) / 2,
                    ));
                    let _ = entry;
                }
            }
            if found.len() >= 12 {
                break;
            }
        }
        for ((_, detail), (f, x, z)) in &found {
            println!("{f:?} detail={detail} x={x} z={z}");
        }
        assert!(ALL.iter().all(|&f| found.values().any(|v| v.0 == f)));
    }
}
