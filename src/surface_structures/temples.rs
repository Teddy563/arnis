//! Desert pyramid and jungle temple. Both buildings are this project's own design.
//!
//! What a player looks for in them is from minecraft.wiki: "Desert Pyramid" (desert; sandstone,
//! orange and blue terracotta, a blue terracotta mark over a hidden room with four chests, a
//! pressure plate on TNT, suspicious sand, a foundation down over gaps) and "Jungle Pyramid"
//! (jungle and bamboo jungle; cobblestone, half of it mossy, vines, levers, a hidden chest
//! behind pistons, tripwires with dispensers of arrows). Loot tables are the game's own.

use super::{Cells, Ctx, Dice, Part, Plan, Relief};
use crate::caves::structures::Bbox;
use crate::structures_nbt::chance;
use fastnbt::Value;

/// A building's footprint round (x, z) and its floor: flat enough, dry, free.
fn site(
    ctx: &Ctx,
    [x, z]: [i32; 2],
    [rx, rz]: [i32; 2],
    biomes: &[&str],
) -> Option<([i32; 4], Relief)> {
    let b = [x - rx, z - rz, x + rx, z + rz];
    if !ctx.biomes(b, biomes) {
        return None;
    }
    let relief = ctx.dry(b, 2)?;
    if relief.hi - relief.lo > 4 {
        return None;
    }
    let clear = ctx.columns(b)?.all(|(x, z)| !ctx.land.dug(x, z));
    clear.then_some((b, relief))
}

/// Blocks from the ground up to the floor `f`, so that no edge hangs in the air.
fn foundation(ctx: &Ctx, cells: &mut Cells, b: [i32; 4], f: i32, block: &str) {
    for x in b[0]..=b[2] {
        for z in b[1]..=b[3] {
            cells.fill(
                [x, ctx.land.ground(x, z).min(f - 1) + 1, z],
                [x, f, z],
                block,
            );
        }
    }
}

pub(super) fn pyramid(ctx: &Ctx, at: [i32; 2], dice: &mut Dice) -> Vec<Plan> {
    let mut plan = || {
        let (b, relief) = site(ctx, at, [9, 9], &["desert"])?;
        let [x, z] = at;
        let f = relief.hi;
        let p = |dx: i32, dy: i32, dz: i32| [x + dx, f + dy, z + dz];
        let mut c = Cells::default();
        foundation(ctx, &mut c, b, f, "sandstone");
        c.fill(p(-9, 1, -9), p(9, 10, 9), "air");
        // Steps, two blocks deep so that each rests on the one below.
        for level in 0..8 {
            let r: i32 = 9 - level;
            for dx in -r..=r {
                for dz in -r..=r {
                    if dx.abs().max(dz.abs()) >= r - 1 {
                        let band = if level == 3 {
                            "orange_terracotta"
                        } else {
                            "sandstone"
                        };
                        c.set(p(dx, 1 + level, dz), band);
                    }
                }
            }
        }
        c.set(p(0, 9, 0), "chiseled_sandstone");
        // Two towers beside the door.
        for side in [-8, 8] {
            c.fill(p(side - 1, 1, 7), p(side + 1, 8, 9), "cut_sandstone");
            c.fill(p(side - 1, 5, 9), p(side + 1, 5, 9), "orange_terracotta");
            c.set(p(side, 6, 9), "blue_terracotta");
            c.fill(p(side - 1, 9, 7), p(side + 1, 9, 9), "sandstone_slab");
        }
        c.fill(p(-1, 1, 6), p(1, 3, 9), "air");
        c.fill(p(-2, 4, 9), p(2, 4, 9), "chiseled_sandstone");
        // The sign in the floor: an orange cross, blue in the middle.
        c.fill(p(-3, 0, 0), p(3, 0, 0), "orange_terracotta");
        c.fill(p(0, 0, -3), p(0, 0, 3), "orange_terracotta");
        c.set(p(0, 0, 0), "blue_terracotta");
        // The room below it.
        c.fill(p(-3, -7, -3), p(3, -1, 3), "sandstone");
        c.fill(p(-2, -4, -2), p(2, -2, 2), "air");
        c.fill(p(-3, -3, -3), p(3, -3, -3), "orange_terracotta");
        c.fill(p(-3, -3, 3), p(3, -3, 3), "orange_terracotta");
        c.fill(p(-1, -6, -1), p(1, -6, 1), "tnt");
        c.set(p(0, -4, 0), "stone_pressure_plate");
        for (dx, dz, facing) in [
            (2, 0, "west"),
            (-2, 0, "east"),
            (0, 2, "north"),
            (0, -2, "south"),
        ] {
            c.chest(p(dx, -4, dz), facing, "desert_pyramid");
        }
        // A sand-filled chamber beyond the north wall, some of its sand suspicious.
        c.fill(p(-2, -5, -7), p(2, -1, -4), "sandstone");
        c.fill(p(-1, -4, -6), p(1, -3, -4), "sand");
        let mut spots: Vec<[i32; 3]> = (-1..=1)
            .flat_map(|dx| (-6..=-4).map(move |dz| (dx, dz)))
            .flat_map(|(dx, dz)| [p(dx, -4, dz), p(dx, -3, dz)])
            .collect();
        for _ in 0..6 + dice.roll(3) {
            let spot = spots.remove(dice.roll(spots.len() as u32) as usize);
            let table = Value::String("minecraft:archaeology/desert_pyramid".to_string());
            c.entity(
                spot,
                "suspicious_sand",
                "brushable_block",
                vec![("LootTable", table)],
            );
        }
        Some(Plan {
            kind: 0,
            id: Some("desert_pyramid"),
            bb: Bbox {
                x0: b[0],
                y0: f - 7,
                z0: b[1],
                x1: b[2],
                y1: f + 10,
                z1: b[3],
            },
            parts: vec![Part::Cells(c)],
        })
    };
    plan().into_iter().collect()
}

pub(super) fn jungle(ctx: &Ctx, at: [i32; 2], dice: &mut Dice) -> Vec<Plan> {
    let mut plan = || {
        // 11 wide, 13 deep, with a margin for the vines.
        let (_, relief) = site(ctx, at, [6, 7], &["jungle", "bamboo_jungle"])?;
        let [x, z] = at;
        let f = relief.hi;
        // u runs east from the west wall, v south from the back wall.
        let p = |u: i32, dy: i32, v: i32| [x - 5 + u, f + dy, z - 6 + v];
        let mut stone = Cells::default();
        foundation(
            ctx,
            &mut stone,
            [x - 5, z - 6, x + 5, z + 6],
            f,
            "cobblestone",
        );
        // Lower floor: walls and ceiling. Upper floor: a smaller room with windows.
        stone.fill(p(0, 1, 0), p(10, 6, 12), "cobblestone");
        stone.fill(p(1, 1, 1), p(9, 5, 11), "air");
        stone.fill(p(2, 7, 2), p(8, 10, 10), "cobblestone");
        stone.fill(p(3, 7, 3), p(7, 9, 9), "air");
        for v in [4, 6, 8] {
            stone.fill(p(2, 8, v), p(8, 8, v), "air");
            stone.fill(p(3, 8, v), p(7, 8, v), "air");
        }
        for u in [4, 6] {
            stone.fill(p(u, 8, 2), p(u, 8, 10), "air");
        }
        stone.fill(p(4, 1, 12), p(6, 3, 12), "air");
        // The corridor between two walls, and the back chamber behind a doorway.
        stone.fill(p(3, 1, 5), p(3, 5, 11), "cobblestone");
        stone.fill(p(7, 1, 5), p(7, 5, 11), "cobblestone");
        stone.fill(p(1, 1, 4), p(9, 5, 4), "cobblestone");
        stone.fill(p(4, 1, 4), p(6, 3, 4), "air");
        // The false wall in front of the hidden chest.
        stone.fill(p(8, 1, 1), p(8, 5, 3), "cobblestone");
        stone.set(p(9, 1, 1), "cobblestone");
        stone.set(p(9, 1, 3), "cobblestone");

        let mut c = Cells::default();
        // Every other block mossy.
        for (at, state, tags) in stone.0 {
            let mossy = state.name == "cobblestone" && chance(ctx.seed, at, 41) < 0.5;
            if mossy {
                c.set(at, "mossy_cobblestone");
            } else {
                c.0.push((at, state, tags));
            }
        }
        // Behind the wall: chest, the block hiding it and the sticky piston that moves it.
        c.set(p(8, 1, 1), "air");
        c.set(p(9, 2, 2), "air");
        c.chest(p(9, 1, 2), "west", "jungle_temple");
        c.set(p(8, 1, 2), "mossy_cobblestone");
        c.set(p(8, 1, 3), "sticky_piston[facing=north,extended=false]");
        c.set(p(8, 2, 3), "chiseled_stone_bricks");
        // Three levers, one of them wired.
        c.set(p(7, 2, 3), "lever[face=wall,facing=west,powered=false]");
        for v in [1, 2] {
            c.set(p(0, 2, v), "chiseled_stone_bricks");
            c.set(p(1, 2, v), "lever[face=wall,facing=east,powered=false]");
        }
        c.chest(p(5, 1, 1), "south", "jungle_temple");
        // Two tripwires, each with a dispenser on one side, behind vines.
        for (v, dispenser, facing, vine) in [
            (9, 3, "east", "vine[west=true]"),
            (7, 7, "west", "vine[east=true]"),
        ] {
            c.set(p(4, 1, v), "tripwire_hook[facing=east,attached=true]");
            c.set(p(5, 1, v), "tripwire[attached=true,east=true,west=true]");
            c.set(p(6, 1, v), "tripwire_hook[facing=west,attached=true]");
            let state = format!("dispenser[facing={facing}]");
            c.loot(
                p(dispenser, 2, v),
                &state,
                "dispenser",
                "chests/jungle_temple_dispenser",
            );
            c.set(p(if dispenser == 3 { 4 } else { 6 }, 2, v), vine);
        }
        // Vines down the outer walls.
        for u in 0..=10 {
            for (v, side) in [(-1, "south"), (13, "north")] {
                if !(4..=6).contains(&u) {
                    hang(&mut c, p(u, 0, v), side, dice);
                }
            }
        }
        for v in 0..=12 {
            for (u, side) in [(-1, "east"), (11, "west")] {
                hang(&mut c, p(u, 0, v), side, dice);
            }
        }
        Some(Plan {
            kind: 0,
            id: Some("jungle_pyramid"),
            bb: Bbox {
                x0: x - 6,
                y0: relief.lo,
                z0: z - 7,
                x1: x + 6,
                y1: f + 10,
                z1: z + 7,
            },
            parts: vec![Part::Cells(c)],
        })
    };
    plan().into_iter().collect()
}

/// A vine from the wall's top a few blocks down, on some columns.
fn hang(c: &mut Cells, [x, y, z]: [i32; 3], side: &str, dice: &mut Dice) {
    if !dice.chance(0.3) {
        return;
    }
    let lowest = 2 + dice.roll(4) as i32;
    for dy in lowest..=6 {
        c.set([x, y + dy, z], &format!("vine[{side}=true]"));
    }
}
