//! Ruined portals, built from the game's templates.
//!
//! minecraft.wiki "Ruined Portal": the variants by biome with their mossiness, air pocket,
//! vines, leaves and depth; 5% giant; lava to magma (all on the ocean floor, 20% elsewhere) or
//! netherrack (all in the cold); netherrack to magma 7% but in the cold; the aging of stone, its
//! stairs, slabs and walls, and crying obsidian. Template names: `data/minecraft/structure/
//! ruined_portal/`. Own design: the netherrack patch round the portal, where vines and leaves
//! hang, and no portals inside caves or mountains.

use super::{Cells, Ctx, Dice, Part, Paste, Plan};
use crate::caves::structures::Bbox;
use crate::structures_nbt::{
    bare, chance, Mirror, Modifier, Processor, Rule, RuleTest, State, Turn,
};
use std::collections::HashSet;

pub(super) fn templates() -> impl Iterator<Item = String> {
    let normal = (1..=10).map(|i| format!("ruined_portal/portal_{i}"));
    normal.chain((1..=3).map(|i| format!("ruined_portal/giant_portal_{i}")))
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Variant {
    Standard,
    Desert,
    Jungle,
    Swamp,
    Mountain,
    Ocean,
}

impl Variant {
    pub(super) fn of(biome: &str) -> Option<Variant> {
        Some(match bare(biome) {
            "deep_dark" => return None,
            "desert" => Variant::Desert,
            "jungle" | "bamboo_jungle" | "sparse_jungle" => Variant::Jungle,
            "swamp" | "mangrove_swamp" => Variant::Swamp,
            b if b.ends_with("ocean") => Variant::Ocean,
            "cherry_grove"
            | "eroded_badlands"
            | "frozen_peaks"
            | "grove"
            | "jagged_peaks"
            | "meadow"
            | "savanna_plateau"
            | "snowy_slopes"
            | "stony_peaks"
            | "stony_shore"
            | "windswept_forest"
            | "windswept_gravelly_hills"
            | "windswept_hills"
            | "windswept_savanna"
            | "wooded_badlands" => Variant::Mountain,
            _ => Variant::Standard,
        })
    }

    fn id(self) -> &'static str {
        match self {
            Variant::Standard => "ruined_portal",
            Variant::Desert => "ruined_portal_desert",
            Variant::Jungle => "ruined_portal_jungle",
            Variant::Swamp => "ruined_portal_swamp",
            Variant::Mountain => "ruined_portal_mountain",
            Variant::Ocean => "ruined_portal_ocean",
        }
    }

    fn mossiness(self) -> f64 {
        match self {
            Variant::Desert => 0.0,
            Variant::Jungle | Variant::Ocean => 0.8,
            Variant::Swamp => 0.5,
            Variant::Standard | Variant::Mountain => 0.2,
        }
    }

    fn air_pocket(self) -> f64 {
        match self {
            Variant::Desert | Variant::Swamp | Variant::Ocean => 0.0,
            _ => 0.5,
        }
    }
}

/// "Ruined Portal": cold below a temperature of 0.15; here the snowy and frozen biomes.
fn cold(biome: &str) -> bool {
    let b = bare(biome);
    b.contains("snowy")
        || b.contains("frozen")
        || matches!(b, "ice_spikes" | "grove" | "jagged_peaks")
}

fn swap(from: &str, to: &str, probability: f64) -> Rule {
    Rule {
        input: RuleTest::Blocks(HashSet::from([from.to_string()]), probability),
        location: RuleTest::Always,
        position: None,
        output: State::new(to),
        modifier: Modifier::Keep,
    }
}

fn processors(variant: Variant, cold: bool, air: bool) -> Vec<Processor> {
    let lava = if variant == Variant::Ocean {
        swap("lava", "magma_block", 1.0)
    } else if cold {
        swap("lava", "netherrack", 1.0)
    } else {
        swap("lava", "magma_block", 0.2)
    };
    let mut rules = vec![lava];
    if !cold {
        rules.push(swap("netherrack", "magma_block", 0.07));
    }
    let mut out = vec![Processor::Rule(rules), Processor::Age(variant.mossiness())];
    if !air {
        out.push(Processor::Ignore(HashSet::from(["air".to_string()])));
    }
    out
}

/// Full blocks of the templates, which vines can hang on.
fn holds(name: &str) -> bool {
    name == "stone" || name == "obsidian" || name == "netherrack" || name.ends_with("stone_bricks")
}

pub(super) fn plan(ctx: &Ctx, at: [i32; 2], dice: &mut Dice) -> Vec<Plan> {
    build(ctx, at, dice).into_iter().collect()
}

fn build(ctx: &Ctx, [x, z]: [i32; 2], dice: &mut Dice) -> Option<Plan> {
    let biome = ctx.land.biome(x, z);
    let variant = Variant::of(biome)?;
    let cold = cold(biome);
    let name = if dice.chance(0.05) {
        format!("ruined_portal/giant_portal_{}", 1 + dice.roll(3))
    } else {
        format!("ruined_portal/portal_{}", 1 + dice.roll(10))
    };
    let template = ctx.template(&name)?;
    let turn = Turn {
        rot: dice.roll(4) as u8,
        mirror: *dice.pick(&[Mirror::None, Mirror::FrontBack]),
    };
    let (lo, hi) = turn.bounds(template.size);
    let size = [hi[0] - lo[0] + 1, hi[2] - lo[2] + 1];
    let min = [x - size[0] / 2, z - size[1] / 2];
    let core = [min[0], min[1], min[0] + size[0] - 1, min[1] + size[1] - 1];
    // How far netherrack spreads round it.
    let spread = size[0].max(size[1]) / 2 + 3;
    let middle = [(core[0] + core[2]) / 2, (core[1] + core[3]) / 2];
    let (relief, water) = if variant == Variant::Ocean {
        let (relief, surface) = ctx.sea(core, 2)?;
        (relief, Some(surface))
    } else {
        (ctx.dry(core, 2)?, None)
    };
    if relief.hi - relief.lo > 6 {
        return None;
    }
    let ground = |x: i32, z: i32| match water {
        Some(_) => ctx.land.water(x, z).map(|w| w.0),
        None => Some(ctx.land.ground(x, z)),
    };
    let floor = ground(middle[0], middle[1])?;
    // "Partly buried": 2 to 8 layers above the sand.
    let base = if variant == Variant::Desert {
        let shown = 2 + dice.roll(7) as i32;
        (floor + shown - template.size[1] + 1).min(floor)
    } else {
        floor
    };
    let origin = [min[0] - lo[0], base, min[1] - lo[2]];
    let air = dice.chance(variant.air_pocket());
    let seed = ctx.seed;

    // The patch of netherrack, denser towards the middle.
    let mut under = Cells::default();
    for x in middle[0] - spread..=middle[0] + spread {
        for z in middle[1] - spread..=middle[1] + spread {
            let far = f64::from((x - middle[0]).pow(2) + (z - middle[1]).pow(2)).sqrt();
            let keep = 1.0 - far / f64::from(spread);
            if !ctx.inside(x, z)
                || !ctx.land.free(x, z)
                || chance(seed, [x, 0, z], 31) >= keep * 1.6
            {
                continue;
            }
            let Some(y) = ground(x, z) else { continue };
            let magma = !cold && chance(seed, [x, 0, z], 32) < 0.07;
            under.set([x, y, z], if magma { "magma_block" } else { "netherrack" });
        }
    }

    // What the template holds, by place in the world.
    let states = &template.palettes[0];
    let solid: std::collections::HashMap<[i32; 3], &str> = template
        .blocks
        .iter()
        .filter(|b| !matches!(states[b.state].name.as_str(), "air" | "structure_void"))
        .map(|b| {
            let p = turn.pos(b.pos);
            let at = [origin[0] + p[0], origin[1] + p[1], origin[2] + p[2]];
            (at, states[b.state].name.as_str())
        })
        .collect();
    let mut cells: Vec<(&[i32; 3], &&str)> = solid.iter().collect();
    cells.sort_unstable();
    // Nothing floats: netherrack reaches down under the lowest block of every column.
    let mut lowest = std::collections::BTreeMap::new();
    for (at, _) in &cells {
        let y = lowest.entry((at[0], at[2])).or_insert(at[1]);
        *y = at[1].min(*y);
    }
    for (&(x, z), &y) in &lowest {
        for fill in ground(x, z)? + 1..y {
            under.set([x, fill, z], "netherrack");
        }
    }
    let mut over = Cells::default();
    let top = template.size[1] + base;
    for (&[x, y, z], &name) in cells {
        if y <= floor || !holds(name) {
            continue;
        }
        if matches!(variant, Variant::Jungle | Variant::Swamp) {
            // The side of the vine names the block it hangs on.
            for (side, d) in [
                ("west", [1, 0]),
                ("east", [-1, 0]),
                ("north", [0, 1]),
                ("south", [0, -1]),
            ] {
                let at = [x + d[0], y, z + d[1]];
                if ctx.inside(at[0], at[2])
                    && !solid.contains_key(&at)
                    && y > ctx.land.ground(at[0], at[2])
                    && chance(seed, at, 33) < 0.15
                {
                    over.set(at, &format!("vine[{side}=true]"));
                }
            }
        }
        let up = [x, y + 1, z];
        if variant == Variant::Jungle && !solid.contains_key(&up) && chance(seed, up, 34) < 0.5 {
            over.set(up, "jungle_leaves[persistent=true]");
        }
    }

    let bb = Bbox {
        x0: middle[0] - spread,
        y0: relief.lo.min(base),
        z0: middle[1] - spread,
        x1: middle[0] + spread,
        y1: top.max(relief.hi),
        z1: middle[1] + spread,
    };
    if !(ctx.inside(bb.x0, bb.z0) && ctx.inside(bb.x1, bb.z1)) {
        return None;
    }
    let paste = Paste {
        processors: processors(variant, cold, air),
        template,
        at: origin,
        turn,
        palette: 0,
        water,
        loot: &[],
    };
    Some(Plan {
        kind: 0,
        id: Some(variant.id()),
        bb,
        parts: vec![
            Part::Cells(under),
            Part::Paste(Box::new(paste)),
            Part::Cells(over),
        ],
    })
}
