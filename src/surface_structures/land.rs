//! Swamp hut, igloo, desert well and fossils.
//!
//! Swamp hut: own design after minecraft.wiki "Swamp Hut" (spruce hut on oak log stilts with a
//! porch, cauldron, crafting table, potted red mushroom, fences, a witch and a black cat).
//! Igloo: minecraft.wiki "Igloo" (biomes; half of them have a basement, under a trapdoor in place
//! of the third carpet from the door, snow elsewhere). Where the three templates meet is read
//! from their own trapdoor and ladders. Desert well: minecraft.wiki "Desert Well" and the game's
//! data file `worldgen/feature/desert_well.json` (templates, offsets, loot). Fossil:
//! minecraft.wiki "Fossil" and `worldgen/feature/fossil_{coal,diamonds}.json` with their
//! processor lists. Own design: shaft length, the height of a fossil, relief limits.

use super::{Cells, Ctx, Dice, Part, Paste, Plan};
use crate::caves::structures::Bbox;
use crate::structures_nbt::{self as nbt, Mirror, Processor, Turn};
use crate::world_editor::common::min_y;
use std::collections::HashSet;

pub(super) fn hut(ctx: &Ctx, [x, z]: [i32; 2], _dice: &mut Dice) -> Vec<Plan> {
    let plan = || {
        // Cabin of 7 by 6, porch of 3 rows in front.
        let b = [x - 3, z - 4, x + 3, z + 4];
        if !ctx.biomes(b, &["swamp"]) {
            return None;
        }
        // Over water or land, the floor stands two blocks above the higher of both.
        let mut top = i32::MIN;
        let mut foot = i32::MAX;
        for (x, z) in ctx.columns(b)? {
            let (ground, surface) = ctx
                .land
                .water(x, z)
                .unwrap_or_else(|| (ctx.land.ground(x, z), ctx.land.ground(x, z)));
            if !ctx.land.free(x, z) || ctx.land.dug(x, z) || surface - ground > 3 {
                return None;
            }
            top = top.max(surface);
            foot = foot.min(ground);
        }
        if top - foot > 6 {
            return None;
        }
        let f = top + 2;
        let p = |dx: i32, dy: i32, dz: i32| [x + dx, f + dy, z + dz];
        let mut c = Cells::default();
        for dx in [-3, 3] {
            for dz in [-4, 1, 4] {
                let at = (x + dx, z + dz);
                let ground = ctx
                    .land
                    .water(at.0, at.1)
                    .map_or_else(|| ctx.land.ground(at.0, at.1), |w| w.0);
                c.fill([at.0, ground + 1, at.1], p(dx, 0, dz), "oak_log");
            }
        }
        c.fill(p(-3, 0, -4), p(3, 0, 4), "spruce_planks");
        for dx in [-3, 3] {
            for dz in [-4, 1] {
                c.fill(p(dx, 1, dz), p(dx, 3, dz), "oak_log");
            }
        }
        c.fill(p(-2, 1, -4), p(2, 3, -4), "spruce_planks");
        c.fill(p(-3, 1, -3), p(-3, 3, 0), "spruce_planks");
        c.fill(p(3, 1, -3), p(3, 3, 0), "spruce_planks");
        c.fill(p(-2, 1, 1), p(2, 3, 1), "spruce_planks");
        c.fill(p(-2, 1, -3), p(2, 2, 0), "air");
        c.fill(p(0, 1, 1), p(0, 2, 1), "air");
        for [dx, dz] in [[-3, -1], [3, -1], [-2, 1], [2, 1]] {
            c.set(p(dx, 2, dz), "air");
        }
        // Ceiling and a low gabled roof.
        c.fill(p(-3, 3, -3), p(3, 3, 0), "spruce_planks");
        for step in 0..3 {
            let (west, east) = (-3 + step, 3 - step);
            let y = 4 + step;
            c.fill(p(west, y, -4), p(west, y, 1), "spruce_stairs[facing=east]");
            c.fill(p(east, y, -4), p(east, y, 1), "spruce_stairs[facing=west]");
            c.fill(p(west + 1, y, -4), p(east - 1, y, -4), "spruce_planks");
            c.fill(p(west + 1, y, 1), p(east - 1, y, 1), "spruce_planks");
        }
        c.fill(p(0, 6, -4), p(0, 6, 1), "spruce_planks");
        c.set(p(-2, 1, -3), "cauldron");
        c.set(p(-1, 1, -3), "crafting_table");
        c.set(p(2, 1, -3), "potted_red_mushroom");
        for [dx, dz] in [[-3, 3], [-3, 4], [3, 3], [3, 4]] {
            c.set(p(dx, 1, dz), "oak_fence");
        }
        Some(Plan {
            kind: 0,
            id: Some("swamp_hut"),
            bb: Bbox {
                x0: b[0],
                y0: foot,
                z0: b[1],
                x1: b[2],
                y1: f + 6,
                z1: b[3],
            },
            parts: vec![
                Part::Cells(c),
                Part::Mob("witch", p(0, 1, -2)),
                Part::Mob("cat", p(1, 1, -1)),
            ],
        })
    };
    plan().into_iter().collect()
}

/// Where the trapdoor is in `igloo/top`, and where the ladder starts in the other two.
const TRAPDOOR: [i32; 3] = [3, 0, 5];
const MIDDLE_LADDER: [i32; 3] = [1, 0, 1];
const BOTTOM_LADDER: [i32; 3] = [3, 0, 7];

pub(super) fn igloo(ctx: &Ctx, [x, z]: [i32; 2], dice: &mut Dice) -> Vec<Plan> {
    let mut plan = || {
        if !matches!(
            nbt::bare(ctx.land.biome(x, z)),
            "snowy_plains" | "snowy_taiga" | "snowy_slopes"
        ) {
            return None;
        }
        let top = ctx.template("igloo/top")?;
        let wants_basement = dice.chance(0.5);
        let turn = Turn {
            rot: dice.roll(4) as u8,
            mirror: Mirror::None,
        };
        // The other pieces, moved so that their ladder lies under the trapdoor.
        let under = |ladder: [i32; 3]| [TRAPDOOR[0] - ladder[0], TRAPDOOR[2] - ladder[2]];
        let mut pieces = vec![(top, [0, 0], 0)];
        let mut basement = false;
        if wants_basement {
            let middle = ctx.template("igloo/middle")?;
            let bottom = ctx.template("igloo/bottom")?;
            let step = middle.size[1];
            // As long a shaft as drawn, or as the rock below leaves room for.
            let room = (ctx.land.ground(x, z) - min_y() - 4 - bottom.size[1]) / step;
            let n = (3 + dice.roll(6) as i32).min(room);
            basement = n > 0;
            if basement {
                for i in 1..=n {
                    pieces.push((middle.clone(), under(MIDDLE_LADDER), -i * step));
                }
                let depth = -n * step - bottom.size[1];
                pieces.push((bottom, under(BOTTOM_LADDER), depth));
            }
        }
        // The whole footprint, relative to the top's corner.
        let mut all = [i32::MAX, i32::MAX, i32::MIN, i32::MIN];
        for (t, [dx, dz], _) in &pieces {
            for corner in [[0, 0], [t.size[0] - 1, t.size[2] - 1]] {
                let at = turn.pos([dx + corner[0], 0, dz + corner[1]]);
                all = [
                    all[0].min(at[0]),
                    all[1].min(at[2]),
                    all[2].max(at[0]),
                    all[3].max(at[2]),
                ];
            }
        }
        let origin = [x - (all[0] + all[2]) / 2, z - (all[1] + all[3]) / 2];
        let b = [
            origin[0] + all[0],
            origin[1] + all[1],
            origin[0] + all[2],
            origin[1] + all[3],
        ];
        let relief = ctx.dry(b, 1)?;
        if relief.hi - relief.lo > 2 || ctx.columns(b)?.any(|(x, z)| ctx.land.dug(x, z)) {
            return None;
        }
        let f = relief.hi;
        let lowest = f + pieces.last()?.2;
        if lowest <= min_y() + 1 {
            return None;
        }
        // Snow under the floor where the ground falls away.
        let mut c = Cells::default();
        let size = pieces[0].0.size;
        for block in pieces[0].0.blocks.iter().filter(|b| b.pos[1] == 0) {
            let at = turn.pos(block.pos);
            let (bx, bz) = (origin[0] + at[0], origin[1] + at[2]);
            c.fill(
                [bx, ctx.land.ground(bx, bz).min(f), bz],
                [bx, f, bz],
                "snow_block",
            );
        }
        let top_y = f + size[1] - 1;
        let trap = turn.pos(TRAPDOOR);
        let mut parts = vec![Part::Cells(c)];
        for (template, [dx, dz], dy) in pieces {
            let shift = turn.pos([dx, 0, dz]);
            parts.push(Part::Paste(Box::new(Paste {
                template,
                at: [origin[0] + shift[0], f + dy, origin[1] + shift[2]],
                turn,
                palette: 0,
                processors: Vec::new(),
                water: None,
                loot: &[("chest", "minecraft:chests/igloo_chest")],
            })));
        }
        if !basement {
            let mut lid = Cells::default();
            lid.set([origin[0] + trap[0], f, origin[1] + trap[2]], "snow_block");
            parts.push(Part::Cells(lid));
        }
        Some(Plan {
            kind: 0,
            id: Some("igloo"),
            bb: Bbox {
                x0: b[0],
                y0: lowest.min(relief.lo),
                z0: b[1],
                x1: b[2],
                y1: top_y,
                z1: b[3],
            },
            parts,
        })
    };
    plan().into_iter().collect()
}

pub(super) fn well(ctx: &Ctx, [x, z]: [i32; 2], dice: &mut Dice) -> Vec<Plan> {
    let mut plan = || {
        let b = [x - 2, z - 2, x + 2, z + 2];
        if !ctx.biomes(b, &["desert"]) {
            return None;
        }
        let relief = ctx.dry(b, 1)?;
        if relief.hi != relief.lo || ctx.land.dug(x, z) {
            return None;
        }
        let y = relief.lo;
        let template = ctx.template("desert_well/well")?;
        let top = y - 2 + template.size[1] - 1;
        let paste = Paste {
            template,
            at: [x - 2, y - 2, z - 2],
            turn: Turn::default(),
            palette: 0,
            processors: Vec::new(),
            water: None,
            loot: &[],
        };
        // One of the five blocks under the water cross, at each of the two depths.
        let mut c = Cells::default();
        for depth in [1, 2] {
            let [dx, dz] = *dice.pick(&[[0, 0], [-1, 0], [0, 1], [1, 0], [0, -1]]);
            let table = fastnbt::Value::String("minecraft:archaeology/desert_well".to_string());
            c.entity(
                [x + dx, y - depth, z + dz],
                "suspicious_sand",
                "brushable_block",
                vec![("LootTable", table)],
            );
        }
        Some(Plan {
            kind: 0,
            id: None,
            bb: Bbox {
                x0: b[0],
                y0: y - 2,
                z0: b[1],
                x1: b[2],
                y1: top,
                z1: b[3],
            },
            parts: vec![Part::Paste(Box::new(paste)), Part::Cells(c)],
        })
    };
    plan().into_iter().collect()
}

pub(super) fn fossil(ctx: &Ctx, [x, z]: [i32; 2], dice: &mut Dice) -> Vec<Plan> {
    let mut plan = || {
        // Only rock can hold one.
        if !ctx.filled
            || !matches!(
                nbt::bare(ctx.land.biome(x, z)),
                "desert" | "swamp" | "mangrove_swamp"
            )
        {
            return None;
        }
        let name = format!(
            "fossil/{}_{}",
            dice.pick(&["skull", "spine"]),
            1 + dice.roll(4)
        );
        let bones = ctx.template(&name)?;
        let ores = ctx.template(&format!("{name}_coal"))?;
        let turn = Turn {
            rot: dice.roll(4) as u8,
            mirror: Mirror::None,
        };
        let (lo, hi) = turn.bounds(bones.size);
        let min = [x - (hi[0] - lo[0]) / 2, z - (hi[2] - lo[2]) / 2];
        let b = [
            min[0],
            min[1],
            min[0] + hi[0] - lo[0],
            min[1] + hi[2] - lo[2],
        ];
        let relief = ctx.dry(b, 1)?;
        if ctx.columns(b)?.any(|(x, z)| ctx.land.dug(x, z)) {
            return None;
        }
        // Coal from 0 up, diamonds below -8, both under the ground.
        let height = bones.size[1];
        let deep = (min_y() + 2, -8 - height);
        let shallow = (0.max(min_y() + 2), relief.lo - height - 4);
        let diamonds = dice.chance(0.5);
        let (low, high) = if diamonds { deep } else { shallow };
        if high < low || high > relief.lo - height - 4 {
            return None;
        }
        let y = low + dice.roll((high - low + 1) as u32) as i32;
        let overlay = if diamonds {
            "minecraft:fossil_diamonds"
        } else {
            "minecraft:fossil_coal"
        };
        let parts = [(bones, "minecraft:fossil_rot"), (ores, overlay)]
            .into_iter()
            .map(|(template, list)| {
                let id = serde_json::Value::String(list.to_string());
                let mut processors = nbt::processors(ctx.data?, &id)
                    .map_err(|e| eprintln!("structures: {e}"))
                    .ok()?;
                // Caves and water stay as they are.
                let open = ["air", "cave_air", "water", "lava"];
                processors.push(Processor::Protect(HashSet::from(open.map(str::to_string))));
                Some(Part::Paste(Box::new(Paste {
                    at: [min[0] - lo[0], y, min[1] - lo[2]],
                    template,
                    turn,
                    palette: 0,
                    processors,
                    water: None,
                    loot: &[],
                })))
            })
            .collect::<Option<Vec<_>>>()?;
        Some(Plan {
            kind: 0,
            id: None,
            bb: Bbox {
                x0: b[0],
                y0: y,
                z0: b[1],
                x1: b[2],
                y1: y + height - 1,
                z1: b[3],
            },
            parts,
        })
    };
    plan().into_iter().collect()
}
