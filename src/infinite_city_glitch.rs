//! Glitch districts: now and then one or a few whole city blocks where the city goes wrong,
//! all in the same calm way. The blocks hold no houses; what stands there is built here, as
//! columns. Pure functions of the seed and a cell.

use crate::infinite_city_column::{Column, Mat};
use crate::infinite_city_plan::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glitch {
    RepeatedFront = 1,
    FoldedStreet,
    SlicedHouse,
    SwappedRooms,
    LoopStair,
    HangingLamps,
    GrownTogether,
    CleanShaft,
    StandingDoors,
}

pub const ALL: [Glitch; 9] = {
    use Glitch::*;
    [
        RepeatedFront,
        FoldedStreet,
        SlicedHouse,
        SwappedRooms,
        LoopStair,
        HangingLamps,
        GrownTogether,
        CleanShaft,
        StandingDoors,
    ]
};

/// One district in each patch of so many blocks along i and j: about 1,500 blocks a side.
const PATCH: (i64, i64) = (18, 19);
const SALT: u64 = 70;

thread_local! {
    #[allow(clippy::type_complexity)]
    static PATCHES: std::cell::RefCell<std::collections::HashMap<(u64, u32, i64, i64, i64), (i64, i64, i64, i64)>> = Default::default();
}

/// Size and first block of the district of a patch: 1 or 2 blocks each way, well inside the
/// patch, with a few tries to find city there. Remembered, as finding city is slow.
fn district_at(
    seed: u64,
    (pi, pj): (i64, i64),
    (a, c): (i64, i64),
    r: &mut Rng,
) -> (i64, i64, i64, i64) {
    let key = (seed, city_share(), pi, a, c);
    let (w, h) = (r.range(1, 2), r.range(1, 2));
    let tries: [(i64, i64); 6] =
        std::array::from_fn(|_| (a * pi + r.range(2, pi - 4), c * pj + r.range(2, pj - 4)));
    if let Some(d) = PATCHES.with(|m| m.borrow().get(&key).copied()) {
        return d;
    }
    let clear = |&(i, j): &(i64, i64)| {
        block(seed, i, j).is_some_and(|b| {
            !on_diagonal(
                seed,
                &[(b.x0, b.z0), (b.x1, b.z0), (b.x1, b.z1), (b.x0, b.z1)],
            )
        })
    };
    let (i0, j0) = tries.iter().copied().find(clear).unwrap_or(tries[0]);
    PATCHES.with(|m| m.borrow_mut().insert(key, (w, h, i0, j0)));
    (w, h, i0, j0)
}

/// The glitch of block `i, j`, if it belongs to a district.
pub fn district_of(seed: u64, level: Anomalies, i: i64, j: i64) -> Option<Glitch> {
    let scale = match level {
        Anomalies::Off => return None,
        Anomalies::Low => 2,
        Anomalies::Normal => 1,
    };
    let (pi, pj) = (PATCH.0 * scale, PATCH.1 * scale);
    let (a, c) = (i.div_euclid(pi), j.div_euclid(pj));
    let mut r = Rng::new(seed, SALT, a, c);
    let (w, h, i0, j0) = district_at(seed, (pi, pj), (a, c), &mut r);
    if !(i0..i0 + w).contains(&i) || !(j0..j0 + h).contains(&j) {
        return None;
    }
    let b = block(seed, i, j)?;
    // never across a diagonal avenue or a canal
    let all = [(b.x0, b.z0), (b.x1, b.z0), (b.x1, b.z1), (b.x0, b.z1)];
    (!on_diagonal(seed, &all))
        .then(|| ALL[(mix(seed) as i64 + a * 4 + c * 7 + r.range(0, 8)).rem_euclid(9) as usize])
}

/// The city block whose inside or near surroundings `x, z` lies in, if it glitches.
pub fn at(seed: u64, level: Anomalies, x: i64, z: i64, around: i64) -> Option<(Glitch, Block)> {
    if level == Anomalies::Off {
        return None;
    }
    let i = x.div_euclid(AVENUE);
    let j = z.div_euclid(CROSS);
    for a in [i, i - 1, i + 1] {
        for c in [j, j - 1, j + 1, j - 2] {
            let Some(b) = block(seed, a, c) else { continue };
            if x >= b.x0 - around && x <= b.x1 + around && z >= b.z0 - around && z <= b.z1 + around
            {
                if let Some(g) = district_of(seed, level, a, c) {
                    return Some((g, b));
                }
            }
        }
    }
    None
}

fn door(col: &mut Column, open: bool, y: i32) {
    let (low, up) = if open {
        (Mat::DoorOpenLower, Mat::DoorOpenUpper)
    } else {
        (Mat::DoorLower, Mat::DoorUpper)
    };
    col.at(low, y);
    col.at(up, y + 1);
}

/// The same narrow house front, `u` along it (0..7), `d` in from the street (0 = front).
fn front(u: i64, d: i64, col: &mut Column) {
    const TOP: i32 = 16;
    col.set(Mat::Air, 1, TOP + 4);
    if d > 4 {
        return;
    }
    let wall = u == 0 || u == 6;
    if d == 0 || d == 4 || wall {
        col.set(Mat::Brick, 1, TOP);
    }
    for floor in (0..=TOP).step_by(4) {
        col.at(Mat::Planks, floor);
    }
    if d == 0 && !wall {
        for floor in (4..TOP).step_by(4) {
            if u == 2 || u == 4 {
                col.set(Mat::Glass, floor + 2, floor + 3);
            }
        }
        if u == 4 {
            col.set(Mat::Glass, 2, 3);
        }
        if u == 2 {
            door(col, false, 1);
        }
    }
    if d == 2 && u == 3 {
        for floor in (0..TOP).step_by(4) {
            col.at(Mat::HangingLantern, floor + 3);
        }
    }
    col.at(
        if d == 0 || d == 4 {
            Mat::StoneBrick
        } else {
            Mat::Smooth
        },
        TOP,
    );
    if d == 0 || d == 4 {
        col.at(Mat::Slab, TOP + 1);
    }
}

/// What stands at `x, z` inside a glitch block `b` (its inner ground).
pub fn build(seed: u64, g: Glitch, b: &Block, x: i64, z: i64, col: &mut Column) {
    let (x0, z0, x1, z1) = (b.x0 + 2, b.z0 + 2, b.x1 - 2, b.z1 - 2);
    if x < x0 || x > x1 || z < z0 || z > z1 {
        return;
    }
    let (u, v, w, h) = (x - x0, z - z0, x1 - x0 + 1, z1 - z0 + 1);
    let (cu, cv) = (u - w / 2, v - h / 2);
    let mut r = Rng::new(seed, SALT + 1, b.i, b.j);
    match g {
        Glitch::RepeatedFront => {
            // rows of the one house along both streets, and along lanes through the block
            let row = v.rem_euclid(15);
            let whole = v - row + 15 <= h + 4;
            if whole && u < w / 7 * 7 {
                match row {
                    0..=4 => front(u.rem_euclid(7), 4 - row, col),
                    10..=14 => front(u.rem_euclid(7), row - 10, col),
                    _ => {
                        col.at(Mat::Road, 0);
                        if row == 7 && u.rem_euclid(7) == 3 {
                            col.set(Mat::Fence, 1, 3);
                            col.at(Mat::Lantern, 4);
                        }
                    }
                }
            }
        }
        Glitch::FoldedStreet => {
            // the street comes from the south, bends up, and goes on as a wall
            const BEND_R: i64 = 9;
            const HIGH: i32 = 38;
            let north = h / 3 - v;
            let lane = cu == 0 || cu.abs() == 7;
            let side = cu.abs() > 13;
            if cu.abs() > 18 {
                return;
            }
            let paint = |along: i64| {
                if side {
                    Mat::Smooth
                } else if lane && along.rem_euclid(6) < 3 {
                    Mat::RoadLine
                } else {
                    Mat::Road
                }
            };
            if north < 0 {
                col.at(paint(v), 0);
                if cu.abs() == 13 && v.rem_euclid(12) == 4 {
                    col.set(Mat::Fence, 1, 4);
                    col.at(Mat::Lantern, 5);
                }
            } else if north < BEND_R {
                let rise = |n: i64| {
                    (BEND_R as f64 - ((BEND_R * BEND_R - n * n) as f64).sqrt()).round() as i32
                };
                let (low, high) = (rise(north), rise((north + 1).min(BEND_R)));
                col.set(paint(north), 0, low);
                col.set(paint(north + i64::from(high - low)), low, high);
            } else if north < BEND_R + 3 {
                // the standing street, with the windows of the houses it was
                for y in 0..=HIGH {
                    let glass = north == BEND_R
                        && y > BEND_R as i32
                        && side
                        && matches!(cu.rem_euclid(3), 0 | 1)
                        && matches!(y % 4, 2 | 3);
                    let window = north == BEND_R
                        && y > BEND_R as i32
                        && !side
                        && !lane
                        && matches!(cu.abs() % 5, 2..=4)
                        && matches!(y % 5, 2..=4);
                    col.at(
                        if glass || window {
                            Mat::Glass
                        } else if side {
                            Mat::Brick
                        } else {
                            paint(i64::from(y))
                        },
                        y,
                    );
                }
            }
        }
        Glitch::SlicedHouse => {
            // one house, cut in slices 5 wide, each two blocks further back than the last
            const TOP: i32 = 20;
            let (slice, s) = ((cu + 25).div_euclid(6), (cu + 25).rem_euclid(6));
            if !(0..8).contains(&slice) || s == 5 {
                return;
            }
            let d = cv + 14 - slice * 2;
            if !(0..14).contains(&d) {
                return;
            }
            let edge = d == 0 || d == 13;
            for floor in (0..=TOP).step_by(4) {
                col.at(Mat::Planks, floor);
            }
            col.at(Mat::Smooth, TOP);
            if edge {
                for y in 1..TOP {
                    let glass = matches!(y % 4, 2 | 3) && matches!(s, 1 | 3);
                    col.at(
                        if glass {
                            Mat::Glass
                        } else if y % 4 == 0 {
                            Mat::Smooth
                        } else {
                            Mat::Brick
                        },
                        y,
                    );
                }
            }
            for floor in (0..TOP).step_by(4) {
                if d == 6 && s == 2 {
                    col.at(Mat::HangingLantern, floor + 3);
                }
                if d == 10 && s == 1 {
                    col.at(Mat::Bookshelf, floor + 1);
                }
            }
        }
        Glitch::SwappedRooms => {
            // open shelves of rooms, everything that belongs on a floor under the ceiling
            const TOP: i32 = 20;
            let (row, d) = (v.div_euclid(16), v.rem_euclid(16));
            if d >= 7 || u >= w / 7 * 7 || row * 16 + 7 > h {
                return;
            }
            let s = u.rem_euclid(7);
            for floor in (0..=TOP).step_by(5) {
                col.at(
                    if floor == 0 {
                        Mat::Smooth
                    } else {
                        Mat::OakPlanks
                    },
                    floor,
                );
            }
            if s == 0 || d == 0 {
                col.set(Mat::White, 1, TOP);
                return;
            }
            for floor in (0..TOP).step_by(5) {
                let c = floor + 4;
                col.at(Mat::White, floor);
                match (s, d) {
                    // lamp on the floor, table and chairs and a bed above
                    (3, 3) => col.at(Mat::Lantern, floor + 1),
                    (2, 2) | (2, 3) => col.at(Mat::TopSlab, c),
                    (1, 2) | (3, 2) => col.at(Mat::StairTop, c),
                    (5, 1) | (5, 2) => col.at(Mat::Bed, c),
                    (6, 1) => col.set(Mat::Bookshelf, c - 1, c),
                    (1, 1) => col.at(Mat::Barrel, c),
                    _ => {}
                }
                if d == 6 && (s == 1 || s == 6) {
                    col.set(Mat::Glass, floor + 1, floor + 4);
                }
            }
        }
        Glitch::LoopStair => {
            // glass towers in which every landing is the same landing
            const TOP: i32 = 40;
            let (s, d) = (u.rem_euclid(16) - 3, v.rem_euclid(16) - 3);
            if u - s + 8 > w || v - d + 8 > h || !(0..9).contains(&s) || !(0..9).contains(&d) {
                return;
            }
            let edge = s == 0 || s == 8 || d == 0 || d == 8;
            col.at(Mat::Smooth, TOP);
            if d == 0 || s == 0 || s == 8 {
                col.set(
                    if edge && (s == 0 || s == 8) && (d == 0 || d == 8) {
                        Mat::StoneBrick
                    } else {
                        Mat::Smooth
                    },
                    1,
                    TOP - 1,
                );
            }
            if d == 8 && !(s == 0 || s == 8) {
                col.set(Mat::Glass, 1, TOP - 1);
            }
            for floor in (0..TOP).step_by(5) {
                // the landing on the west and east ends, the flight between them
                if !edge && !(2..=6).contains(&s) {
                    col.at(Mat::Planks, floor);
                }
                if (2..=6).contains(&s) && (4..=6).contains(&d) {
                    let y = floor + 1 + (s - 2) as i32;
                    col.set(Mat::StoneBrick, y - 1, y - 1);
                    col.at(Mat::StairE, y);
                }
                if d == 1 && s == 4 {
                    col.at(Mat::Carpet, floor + 1);
                }
                if d == 0 && s == 4 {
                    door(col, false, floor + 1);
                }
                if d == 1 && s == 2 {
                    col.at(Mat::Pot, floor + 1);
                }
                if d == 2 && s == 6 {
                    col.at(Mat::HangingLantern, floor + 4);
                }
            }
        }
        Glitch::HangingLamps => {
            // a crossing under a frame from which the street lamps hang, foot upwards
            let road = cu.abs() <= 6 || cv.abs() <= 6;
            let mark = (cu.abs() == 9 && cv.abs() <= 6 || cv.abs() == 9 && cu.abs() <= 6)
                && (cu + cv).rem_euclid(2) == 0;
            col.at(
                if mark {
                    Mat::RoadLine
                } else if road || cu.abs() == 9 || cv.abs() == 9 {
                    Mat::Road
                } else {
                    Mat::Smooth
                },
                0,
            );
            if cu.abs() > 18 || cv.abs() > 18 {
                return;
            }
            if cu.abs() >= 17 && cv.abs() >= 17 {
                col.set(Mat::StoneBrick, 1, 14);
            }
            if cu.abs() == 18 || cv.abs() == 18 || cu.rem_euclid(6) == 0 {
                col.at(Mat::Iron, 15);
            }
            if cu.rem_euclid(6) == 0 && cv.rem_euclid(6) == 3 && cu.abs() < 17 && cv.abs() < 17 {
                col.at(Mat::Slab, 14);
                col.set(Mat::Fence, 8, 14);
                col.at(Mat::HangingLantern, 7);
            }
        }
        Glitch::GrownTogether => {
            // a house, and a second one pushed into it at a wrong angle, leaning
            let house = |a: i64, c: i64, half: (i64, i64), lift: i32, col: &mut Column| {
                if a.abs() > half.0 || c.abs() > half.1 {
                    return;
                }
                let edge = a.abs() == half.0 || c.abs() == half.1;
                for y in 0..=17 {
                    let at = y + lift;
                    if at < 0 {
                        continue;
                    }
                    let floor = y % 4 == 0;
                    let glass =
                        edge && matches!(y % 4, 2 | 3) && matches!((a + c).rem_euclid(4), 1 | 2);
                    if floor {
                        col.at(if y == 16 { Mat::Smooth } else { Mat::Planks }, at);
                    } else if edge && y < 16 {
                        col.at(if glass { Mat::Glass } else { Mat::Brick }, at);
                    } else if y < 16 {
                        col.at(Mat::Air, at);
                    }
                }
            };
            house(cu + 7, cv, (10, 8), 0, col);
            // turned by about 30 degrees and tipped over to one side
            let (a, c) = (cu - 8, cv - 2);
            let (p, q) = ((a * 87 + c * 50) / 100, (c * 87 - a * 50) / 100);
            house(p, q, (10, 7), (p / 2) as i32 + 3, col);
        }
        Glitch::CleanShaft => {
            // a house with a square missing down to bedrock, its rooms cut open
            const TOP: i32 = 20;
            if cu.abs() > 17 || cv.abs() > 17 {
                return;
            }
            let hole = cu.abs() <= 6 && cv.abs() <= 6;
            if hole {
                col.set(Mat::Air, -61, TOP + 1);
                col.set(Mat::Bedrock, -63, -62);
                return;
            }
            if cu.abs() <= 7 && cv.abs() <= 7 {
                col.set(Mat::Stone, -62, -1);
            }
            let outer = cu.abs() == 17 || cv.abs() == 17;
            let inner = cu.rem_euclid(7) == 0 || cv.rem_euclid(7) == 0;
            for floor in (0..=TOP).step_by(4) {
                col.at(
                    if floor == TOP {
                        Mat::Smooth
                    } else {
                        Mat::OakPlanks
                    },
                    floor,
                );
            }
            for floor in (0..TOP).step_by(4) {
                if outer {
                    let glass = matches!((cu + cv).rem_euclid(4), 1 | 2);
                    col.at(Mat::Brick, floor + 1);
                    col.set(
                        if glass { Mat::Glass } else { Mat::Brick },
                        floor + 2,
                        floor + 3,
                    );
                } else if inner && (cu.rem_euclid(7) != 4 && cv.rem_euclid(7) != 4) {
                    col.set(Mat::White, floor + 1, floor + 3);
                } else {
                    match (cu.rem_euclid(7), cv.rem_euclid(7)) {
                        (1, 1) => col.at(Mat::Bookshelf, floor + 1),
                        (1, 2) | (1, 3) => col.at(Mat::Bed, floor + 1),
                        (6, 6) => col.at(Mat::Barrel, floor + 1),
                        (3, 3) => col.at(Mat::HangingLantern, floor + 3),
                        (5, 2) => col.at(Mat::TopSlab, floor + 1),
                        _ => {}
                    }
                }
            }
        }
        Glitch::StandingDoors => {
            col.at(
                if (u + v) % 2 == 0 {
                    Mat::Smooth
                } else {
                    Mat::StoneBrick
                },
                0,
            );
            if u > 3 && v > 3 && u < w - 3 && v < h - 3 && u % 5 == 0 && v % 6 == 0 {
                door(
                    col,
                    r.next().is_multiple_of(3) && (u + v) % 4 == 0 || (u * 7 + v * 3) % 11 == 0,
                    1,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every kind turns up within a few kilometres, about one district in 1,500 x 1,500.
    #[test]
    fn districts_of_every_kind_about_one_in_1500_blocks() {
        let mut found = std::collections::BTreeMap::new();
        let mut patches = std::collections::HashSet::new();
        for i in -72..72 {
            for j in -76..76 {
                let Some(g) = district_of(7, Anomalies::Normal, i, j) else {
                    continue;
                };
                let b = block(7, i, j).unwrap();
                patches.insert((i.div_euclid(PATCH.0), j.div_euclid(PATCH.1)));
                found.entry(g as u8).or_insert_with(Vec::new).push((
                    g,
                    (b.x0 + b.x1) / 2,
                    (b.z0 + b.z1) / 2,
                ));
            }
        }
        for list in found.values() {
            let near = list.iter().min_by_key(|l| l.1.abs() + l.2.abs()).unwrap();
            println!("{:?} x={} z={}", near.0, near.1, near.2);
        }
        assert_eq!(found.len(), ALL.len());
        assert!((48..=64).contains(&patches.len()), "{}", patches.len());
        assert!(district_of(7, Anomalies::Off, 3, 3).is_none());
    }
}
