//! Monster rooms, from minecraft.wiki "Monster Room": 14 attempts per chunk (10 above Y 0, 4
//! below), an open area 7 or 9 wide and long and 6 high, solid floor and ceiling (under and over
//! the walls too), 1 to 5 openings 2 high at floor level, cobblestone walls, 75% mossy floor, a
//! spawner in the middle (zombie 50%, skeleton 25%, spider 25%), up to 2 chests, each with 3
//! tries at an empty cell with exactly one solid side. The loot table name is the one the game's
//! data has (`loot_table/chests/simple_dungeon.json`).

use super::{Bbox, Out, Plan, DIRS};
use crate::block_definitions::*;
use crate::caves::shape::Rect;
use crate::caves::vy;
use rand::RngExt;

const SALT: u64 = 0x524F_4F4D;
const HEIGHT: i32 = 6;

pub(super) struct Room {
    /// The shell: walls, floor and ceiling included.
    pub bb: Bbox,
    /// Wall columns left open two high.
    pub openings: Vec<(i32, i32)>,
    seed: (i32, i32, u64),
}

type Cave<'a> = dyn Fn(i32, i32, i32) -> bool + 'a;

/// The wall columns of a shell, corners left out.
fn wall(bb: &Bbox) -> impl Iterator<Item = (i32, i32)> + '_ {
    let xs = (bb.x0 + 1..bb.x1).flat_map(move |x| [(x, bb.z0), (x, bb.z1)]);
    xs.chain((bb.z0 + 1..bb.z1).flat_map(move |z| [(bb.x0, z), (bb.x1, z)]))
}

fn attempt(plan: &Plan, cave: &Cave, bb: Bbox, seed: (i32, i32, u64)) -> Option<Room> {
    let mut openings = Vec::new();
    for (x, z) in wall(&bb) {
        if cave(x, bb.y0 + 1, z) && cave(x, bb.y0 + 2, z) {
            openings.push((x, z));
            if openings.len() > 5 {
                return None;
            }
        }
    }
    let solid = |y: i32| (bb.x0..=bb.x1).all(|x| (bb.z0..=bb.z1).all(|z| !cave(x, y, z)));
    (!openings.is_empty() && solid(bb.y0) && solid(bb.y1) && plan.sound(&bb)).then_some(Room {
        bb,
        openings,
        seed,
    })
}

/// Every attempt of one chunk that meets the conditions.
fn chunk(plan: &Plan, (cx, cz): (i32, i32), rate: u16, cave: &Cave) -> Vec<Room> {
    let mut rng = plan.rng(SALT, cx, cz);
    let attempts = 14 * u32::from(rate) / 100;
    (0..attempts)
        .filter_map(|i| {
            let x = cx * 16 + rng.random_range(0..16);
            let z = cz * 16 + rng.random_range(0..16);
            // 4 in 14 below Y 0 of the cave datum, the rest above.
            let y = if i % 14 < 4 {
                rng.random_range(vy(-58)..vy(0))
            } else {
                rng.random_range(vy(0)..vy(320))
            };
            let w = [7, 9][rng.random_range(0..2)];
            let l = [7, 9][rng.random_range(0..2)];
            let bb = Bbox {
                x0: x - w / 2 - 1,
                y0: y,
                z0: z - l / 2 - 1,
                x1: x - w / 2 + w,
                y1: y + HEIGHT + 1,
                z1: z - l / 2 + l,
            };
            // Cheap way out for the many attempts above ground.
            if bb.y1 >= (plan.surface)(x, z) {
                return None;
            }
            attempt(plan, cave, bb, (x, z, u64::from(i)))
        })
        .collect()
}

pub(super) fn plan(
    plan: &Plan,
    tile: &Rect,
    rate: u16,
    cave: &Cave,
    mines: &[super::mineshaft::Mine],
    kept: &[Bbox],
) -> Vec<Room> {
    // A room reaches less than a chunk past its own, so two chunks around the tile settle
    // which rooms win where they would meet.
    let (cx0, cx1, cz0, cz1) = tile.grow(32).chunks();
    let mut all: Vec<Room> = Vec::new();
    for cx in cx0..=cx1 {
        for cz in cz0..=cz1 {
            all.extend(chunk(plan, (cx, cz), rate, cave));
        }
    }
    // The earlier of two that meet stays, whether or not it lost to a third one itself: a chain
    // of such losses would reach across any distance.
    let keep: Vec<bool> = (0..all.len())
        .map(|i| {
            let bb = all[i].bb;
            !all[..i].iter().any(|o| o.bb.meets(&bb))
                && !mines.iter().any(|m| m.meets(&bb))
                && !kept.iter().any(|k| k.meets(&bb))
        })
        .collect();
    let mut keep = keep.iter();
    all.retain(|r| *keep.next().unwrap_or(&false) && r.bb.reaches(tile));
    all
}

pub(super) fn build(out: &mut Out, room: &Room) {
    let bb = room.bb;
    let (x, z, attempt) = room.seed;
    let mut rng = crate::deterministic_rng::coord_rng(x, z, attempt);
    for x in bb.x0..=bb.x1 {
        for z in bb.z0..=bb.z1 {
            let mossy = rng.random_range(0..4) < 3;
            out.put(
                x,
                bb.y0,
                z,
                if mossy {
                    MOSSY_COBBLESTONE
                } else {
                    COBBLESTONE
                },
            );
            let edge = x == bb.x0 || x == bb.x1 || z == bb.z0 || z == bb.z1;
            let open = room.openings.contains(&(x, z));
            for y in bb.y0 + 1..bb.y1 {
                let air = !edge || (open && y <= bb.y0 + 2);
                out.put(x, y, z, if air { AIR } else { COBBLESTONE });
            }
            // A pool carved later than the plan may sit on top.
            if out.passable(x, bb.y1, z) {
                out.put(x, bb.y1, z, COBBLESTONE);
            }
        }
    }
    let mid = ((bb.x0 + bb.x1) / 2, bb.y0 + 1, (bb.z0 + bb.z1) / 2);
    let mob = ["zombie", "zombie", "skeleton", "spider"][rng.random_range(0..4)];
    out.spawner(mid, mob);

    let solid = |x: i32, z: i32| {
        (x == bb.x0 || x == bb.x1 || z == bb.z0 || z == bb.z1) && !room.openings.contains(&(x, z))
    };
    let mut chests: Vec<(i32, i32)> = Vec::new();
    for _ in 0..2 {
        for _ in 0..3 {
            let x = rng.random_range(bb.x0 + 1..bb.x1);
            let z = rng.random_range(bb.z0 + 1..bb.z1);
            let sides: Vec<usize> = (0..4)
                .filter(|&d| solid(x + DIRS[d].0, z + DIRS[d].1))
                .collect();
            let near = chests
                .iter()
                .any(|c| (c.0 - x).abs() + (c.1 - z).abs() <= 1);
            if sides.len() == 1 && !near && (x, z) != (mid.0, mid.2) {
                chests.push((x, z));
                let facing = DIRS[(sides[0] + 2) % 4].2;
                out.chest((x, mid.1, z), facing, "simple_dungeon");
                break;
            }
        }
    }
}
