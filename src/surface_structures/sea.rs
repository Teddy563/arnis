//! Shipwrecks, ocean ruins and buried treasure.
//!
//! minecraft.wiki "Shipwreck": in oceans and, rarely, on beaches; template names, chests for
//! supplies, maps and treasure, named by the templates' markers. "Ocean Ruin": warm in warm and
//! lukewarm oceans, cold in the others; 30% big, of those 90% with 4 to 8 small ones round;
//! integrity 0.9 big and 0.8 small, mossy 0.7 and cracked 0.5 over cold ones; suspicious sand or
//! gravel; drowned. "Buried Treasure": a chest under a beach, at block 9 of its chunk, facing
//! east, heart of the sea by its loot table. Template and loot table names are the files of the
//! game's data. Own design: the depths, the relief a structure accepts, the ring of the small
//! ruins, how many blocks are suspicious.

use super::{Cells, Ctx, Dice, Part, Paste, Plan};
use crate::caves::structures::Bbox;
use crate::structures_nbt::{
    bare, Mirror, Modifier, Processor, Rule, RuleTest, State, Template, Turn,
};
use std::collections::HashSet;
use std::sync::Arc;

const OCEANS: [&str; 9] = [
    "ocean",
    "deep_ocean",
    "cold_ocean",
    "deep_cold_ocean",
    "frozen_ocean",
    "deep_frozen_ocean",
    "lukewarm_ocean",
    "deep_lukewarm_ocean",
    "warm_ocean",
];
const BEACHES: [&str; 2] = ["beach", "snowy_beach"];

const WRECKS: [&str; 10] = [
    "with_mast",
    "rightsideup_full",
    "rightsideup_fronthalf",
    "rightsideup_backhalf",
    "sideways_full",
    "sideways_fronthalf",
    "sideways_backhalf",
    "upsidedown_full",
    "upsidedown_fronthalf",
    "upsidedown_backhalf",
];
/// Only the upright ones lie on a beach.
const UPRIGHT: usize = 4;

const WRECK_LOOT: [(&str, &str); 3] = [
    ("supply_chest", "minecraft:chests/shipwreck_supply"),
    ("map_chest", "minecraft:chests/shipwreck_map"),
    ("treasure_chest", "minecraft:chests/shipwreck_treasure"),
];

/// Least width of the water a wreck or a ruin lies in or by.
const OPEN: i32 = 40;
/// How far from the place that water may begin.
const NEAR: i32 = 32;

/// A square of water `OPEN` blocks a side lies close to (x, z), read every fourth block: the sea,
/// a coast of it or a large lake, never a canal or a narrow river.
pub(super) fn open_water(ctx: &Ctx, [x, z]: [i32; 2]) -> bool {
    const STEP: i32 = 4;
    const HALF: i32 = (NEAR + OPEN) / STEP;
    // Wet samples in a row each way that end at the one in hand, by column.
    let mut square = [0; (2 * HALF + 1) as usize];
    (-HALF..=HALF).any(|i| {
        let (mut left, mut up_left) = (0, 0);
        (-HALF..=HALF).zip(square.iter_mut()).any(|(j, side)| {
            let (x, z) = (x + i * STEP, z + j * STEP);
            let wet = ctx.inside(x, z) && ctx.land.water(x, z).is_some();
            let up = *side;
            *side = if wet {
                1 + up.min(left).min(up_left)
            } else {
                0
            };
            (left, up_left) = (*side, up);
            *side > OPEN / STEP
        })
    })
}

/// No mapped channel under any column of the box (x0, z0, x1, z1).
fn off_channels(ctx: &Ctx, b: [i32; 4]) -> bool {
    !(b[0]..=b[2]).any(|x| (b[1]..=b[3]).any(|z| ctx.land.channel(x, z)))
}

/// A template of `size` turned, its footprint's middle at (x, z): the box and where (0,0,0) goes.
fn centred(size: [i32; 3], turn: Turn, x: i32, z: i32) -> ([i32; 4], [i32; 2]) {
    let (lo, hi) = turn.bounds(size);
    let min = [x - (hi[0] - lo[0] + 1) / 2, z - (hi[2] - lo[2] + 1) / 2];
    let b = [
        min[0],
        min[1],
        min[0] + hi[0] - lo[0],
        min[1] + hi[2] - lo[2],
    ];
    (b, [min[0] - lo[0], min[1] - lo[2]])
}

fn random_turn(dice: &mut Dice) -> Turn {
    Turn {
        rot: dice.roll(4) as u8,
        mirror: *dice.pick(&[Mirror::None, Mirror::FrontBack]),
    }
}

fn bbox(b: [i32; 4], y0: i32, y1: i32) -> Bbox {
    Bbox {
        x0: b[0],
        y0,
        z0: b[1],
        x1: b[2],
        y1,
        z1: b[3],
    }
}

pub(super) fn shipwreck(ctx: &Ctx, [x, z]: [i32; 2], dice: &mut Dice) -> Vec<Plan> {
    let mut wreck = || {
        let biome = bare(ctx.land.biome(x, z));
        let beached = BEACHES.contains(&biome);
        if !beached && !OCEANS.contains(&biome) {
            return None;
        }
        let kinds = if beached {
            &WRECKS[..UPRIGHT]
        } else {
            &WRECKS[..]
        };
        let name = dice.pick(kinds);
        let worn = if dice.chance(0.5) { "_degraded" } else { "" };
        let template = ctx.template(&format!("shipwreck/{name}{worn}"))?;
        let turn = random_turn(dice);
        let (b, [ox, oz]) = centred(template.size, turn, x, z);
        if !off_channels(ctx, b) || !open_water(ctx, [x, z]) {
            return None;
        }
        let (y, water) = if beached {
            let relief = ctx.dry(b, 1)?;
            if relief.hi - relief.lo > 3 {
                return None;
            }
            (relief.lo - dice.roll(2) as i32, None)
        } else {
            let (relief, surface) = ctx.sea(b, 2)?;
            if relief.hi - relief.lo > 4 {
                return None;
            }
            (relief.lo, Some(surface))
        };
        let top = y + template.size[1] - 1;
        let paste = Paste {
            palette: dice.roll(template.palettes.len() as u32) as usize,
            template,
            at: [ox, y, oz],
            turn,
            processors: Vec::new(),
            water,
            loot: &WRECK_LOOT,
        };
        Some(Plan {
            kind: 0,
            id: Some(if beached {
                "shipwreck_beached"
            } else {
                "shipwreck"
            }),
            bb: bbox(b, y, top),
            parts: vec![Part::Paste(Box::new(paste))],
        })
    };
    wreck().into_iter().collect()
}

/// Some of the sand or gravel turns suspicious, with the game's archaeology loot.
fn suspicious(from: &str, loot: &str) -> Vec<Processor> {
    let rule = |from: &str, to: &str, modifier| Rule {
        input: RuleTest::Blocks(HashSet::from([from.to_string()]), 1.0),
        location: RuleTest::Always,
        position: None,
        output: State::new(to),
        modifier,
    };
    let to = format!("suspicious_{from}");
    let id = fastnbt::Value::String("minecraft:brushable_block".to_string());
    let change = rule(from, &to, Modifier::Merge([("id".to_string(), id)].into()));
    let fill = rule(
        &to,
        &to,
        Modifier::Loot(format!("minecraft:archaeology/{loot}")),
    );
    vec![
        Processor::Capped(4, Box::new(Processor::Rule(vec![change]))),
        Processor::Rule(vec![fill]),
    ]
}

/// One ruined building: the walls, and on cold ones the mossy and cracked layers. `None` where
/// it does not fit.
fn building(
    ctx: &Ctx,
    templates: Vec<(Arc<Template>, f64)>,
    warm: bool,
    big: bool,
    [x, z]: [i32; 2],
    dice: &mut Dice,
) -> Option<(Bbox, Vec<Part>)> {
    let size = templates.first()?.0.size;
    let turn = random_turn(dice);
    let (b, [ox, oz]) = centred(size, turn, x, z);
    if !off_channels(ctx, b) || !open_water(ctx, [x, z]) {
        return None;
    }
    let (relief, surface) = ctx.sea(b, 2)?;
    if relief.hi - relief.lo > 3 {
        return None;
    }
    let y = relief.lo;
    let loot: &'static [(&str, &str)] = if big {
        &[("chest", "minecraft:chests/underwater_ruin_big")]
    } else {
        &[("chest", "minecraft:chests/underwater_ruin_small")]
    };
    let top = y + size[1] - 1;
    let parts = templates
        .into_iter()
        .enumerate()
        .map(|(i, (template, integrity))| {
            let mut processors = vec![Processor::Rot {
                integrity,
                blocks: None,
            }];
            processors.extend(if warm {
                suspicious("sand", "ocean_ruin_warm")
            } else {
                suspicious("gravel", "ocean_ruin_cold")
            });
            // The layers over the first only add blocks: their air would clear it away.
            if i > 0 {
                processors.push(Processor::Ignore(HashSet::from(["air".to_string()])));
            }
            Part::Paste(Box::new(Paste {
                template,
                at: [ox, y, oz],
                turn,
                palette: 0,
                processors,
                water: Some(surface),
                loot,
            }))
        })
        .collect();
    Some((bbox(b, y, top), parts))
}

/// The templates of one building with their integrity.
fn pick(ctx: &Ctx, warm: bool, big: bool, dice: &mut Dice) -> Option<Vec<(Arc<Template>, f64)>> {
    let first = if big { 0.9 } else { 0.8 };
    let load = |name: String| ctx.template(&format!("underwater_ruin/{name}"));
    if warm {
        let n = if big {
            4 + dice.roll(4)
        } else {
            1 + dice.roll(8)
        };
        let prefix = if big { "big_warm" } else { "warm" };
        return Some(vec![(load(format!("{prefix}_{n}"))?, first)]);
    }
    let n = if big {
        *dice.pick(&[1, 2, 3, 8])
    } else {
        1 + dice.roll(8)
    };
    let prefix = if big { "big_" } else { "" };
    [("brick", first), ("mossy", 0.7), ("cracked", 0.5)]
        .into_iter()
        .map(|(layer, integrity)| Some((load(format!("{prefix}{layer}_{n}"))?, integrity)))
        .collect()
}

pub(super) fn ruin(ctx: &Ctx, [x, z]: [i32; 2], dice: &mut Dice) -> Vec<Plan> {
    let biome = bare(ctx.land.biome(x, z));
    if !OCEANS.contains(&biome) {
        return Vec::new();
    }
    let warm = biome.contains("warm");
    let id = Some(if warm {
        "ocean_ruin_warm"
    } else {
        "ocean_ruin_cold"
    });
    let big = dice.chance(0.3);
    let mut at = vec![([x, z], big)];
    if big && dice.chance(0.9) {
        // Small ones on the eight sides, out past the big one.
        let mut ring = vec![
            [-15, -15],
            [0, -16],
            [15, -15],
            [16, 0],
            [15, 15],
            [0, 16],
            [-15, 15],
            [-16, 0],
        ];
        for _ in 0..4 + dice.roll(5) {
            let [dx, dz] = ring.remove(dice.roll(ring.len() as u32) as usize);
            at.push(([x + dx, z + dz], false));
        }
    }
    let mut out: Vec<Plan> = Vec::new();
    for (place, big) in at {
        let built =
            pick(ctx, warm, big, dice).and_then(|t| building(ctx, t, warm, big, place, dice));
        let Some((bb, mut parts)) = built else {
            // Without the main building there is no ruin.
            if out.is_empty() {
                break;
            }
            continue;
        };
        if out.iter().any(|p| super::overlaps(&p.bb, &bb)) {
            continue;
        }
        if dice.chance(0.5) {
            let middle = [(bb.x0 + bb.x1) / 2, bb.y0 + 1, (bb.z0 + bb.z1) / 2];
            parts.push(Part::Mob("drowned", middle));
        }
        // One record for the ruin: the small ones are buildings of it.
        let id = if out.is_empty() { id } else { None };
        out.push(Plan {
            kind: 0,
            id,
            bb,
            parts,
        });
    }
    out
}

pub(super) fn treasure(ctx: &Ctx, [x, z]: [i32; 2], dice: &mut Dice) -> Vec<Plan> {
    let mut plan = || {
        if !BEACHES.contains(&bare(ctx.land.biome(x, z))) {
            return None;
        }
        let relief = ctx.dry([x, z, x, z], 1)?;
        let y = relief.lo - 2 - dice.roll(2) as i32;
        // Under the sea nothing is dug.
        if ctx.land.dug(x, z) {
            return None;
        }
        let mut cells = Cells::default();
        // Sand all round, so that the chest lies buried even where the beach is thin.
        for [dx, dy, dz] in [
            [0, -1, 0],
            [1, 0, 0],
            [-1, 0, 0],
            [0, 0, 1],
            [0, 0, -1],
            [0, 1, 0],
        ] {
            cells.set([x + dx, y + dy, z + dz], "sandstone");
        }
        cells.fill([x, y + 2, z], [x, relief.lo, z], "sand");
        cells.chest([x, y, z], "east", "buried_treasure");
        Some(Plan {
            kind: 0,
            id: Some("buried_treasure"),
            bb: bbox([x - 1, z - 1, x + 1, z + 1], y - 1, relief.lo),
            parts: vec![Part::Cells(cells)],
        })
    };
    plan().into_iter().collect()
}
