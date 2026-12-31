//! Hedges, bushes and flowers by country.

use super::{roll, Feature, Mix};
use crate::block_definitions::*;
use crate::deterministic_rng::seeded;
use crate::ecoregion::{EcoBiome, Realm};
use crate::world_editor::WorldEditor;

fn leaves(name: &str) -> Block {
    match name {
        "birch" => BIRCH_LEAVES,
        "spruce" => SPRUCE_LEAVES,
        "dark_oak" => DARK_OAK_LEAVES,
        "jungle" => JUNGLE_LEAVES,
        "acacia" => ACACIA_LEAVES,
        "cherry" => CHERRY_LEAVES,
        "mangrove" => MANGROVE_LEAVES,
        "azalea" => AZALEA_LEAVES,
        "flowering_azalea" => FLOWERING_AZALEA_LEAVES,
        _ => OAK_LEAVES,
    }
}

/// A flower and, where it is a tall one, its upper half.
fn flower(mix: &Mix, roll: u64) -> Option<(Block, Option<Block>)> {
    // Some names have no block here; the next roll finds one that has.
    (0..6).find_map(|k| {
        Some(match mix.pick(roll.wrapping_add(k * 37)) {
            "dandelion" => (YELLOW_FLOWER, None),
            "poppy" => (RED_FLOWER, None),
            "azure_bluet" => (WHITE_FLOWER, None),
            "oxeye_daisy" => (OXEYE_DAISY, None),
            "cornflower" => (CORNFLOWER, None),
            "allium" => (ALLIUM, None),
            "lily_of_the_valley" => (LILY_OF_THE_VALLEY, None),
            "red_tulip" => (RED_TULIP, None),
            "orange_tulip" => (ORANGE_TULIP, None),
            "white_tulip" => (WHITE_TULIP, None),
            "pink_tulip" => (PINK_TULIP, None),
            "azalea" => (AZALEA, None),
            "flowering_azalea" => (FLOWERING_AZALEA, None),
            "fern" => (FERN, None),
            "rose_bush" => (ROSE_BUSH_LOWER, Some(ROSE_BUSH_UPPER)),
            "peony" => (PEONY_LOWER, Some(PEONY_UPPER)),
            "lilac" => (LILAC_LOWER, Some(LILAC_UPPER)),
            "sunflower" => (SUNFLOWER_LOWER, Some(SUNFLOWER_UPPER)),
            "large_fern" => (LARGE_FERN_LOWER, Some(LARGE_FERN_UPPER)),
            _ => return None,
        })
    })
}

/// What the hedge numbered `key` is cut from, the same along its length.
pub fn hedge(editor: &WorldEditor, x: i32, z: i32, key: u64) -> Option<Block> {
    let map = editor.nature()?;
    Some(leaves(
        map.mix(Feature::Hedge, x, z)?.pick(seeded(key ^ 0x4ED6)),
    ))
}

/// The bush `species` would be here: the country's own, else one that belongs.
pub fn bush(
    editor: &WorldEditor,
    x: i32,
    z: i32,
    garden: bool,
    roll: u64,
    species: Block,
) -> Block {
    let Some(map) = editor.nature() else {
        return species;
    };
    let feature = if garden {
        Feature::Hedge
    } else {
        Feature::Bush
    };
    if let Some(mix) = map.mix(feature, x, z) {
        return leaves(mix.pick(roll));
    }
    let Some(eco) = editor.ecoregion(x, z) else {
        return species;
    };
    let north = matches!(eco.realm, Realm::Palearctic | Realm::Nearctic);
    match species {
        // Birch and spruce scrub are plants of the north, acacia one of warmer steppes.
        BIRCH_LEAVES | SPRUCE_LEAVES if !north => OAK_LEAVES,
        ACACIA_LEAVES if eco.realm == Realm::Palearctic && eco.biome == EcoBiome::Mediterranean => {
            AZALEA_LEAVES
        }
        _ => species,
    }
}

/// Plants a flower of the country's gardens or meadows; false where the table has none.
/// Neighbours share the `zone` (0 to 1), so they come up in drifts.
pub fn place_flower(editor: &mut WorldEditor, x: i32, z: i32, garden: bool, zone: f64) -> bool {
    let Some(map) = editor.nature() else {
        return false;
    };
    let feature = if garden {
        Feature::Garden
    } else {
        Feature::Meadow
    };
    let own = roll(x, z, 0x71F0);
    let pick = if own.is_multiple_of(8) {
        own >> 8
    } else {
        (zone * 9999.0) as u64
    };
    let Some((lower, upper)) = map
        .mix(feature, x, z)
        .and_then(|m| flower(m, m.spread(pick, 10_000)))
    else {
        return false;
    };
    let free = |y| !editor.block_exists_absolute(x, editor.get_absolute_y(x, y, z), z);
    if upper.is_some() && !(free(1) && free(2)) {
        return true;
    }
    editor.set_block(lower, x, 1, z, None, None);
    if let Some(upper) = upper {
        editor.set_block(upper, x, 2, z, None, None);
    }
    true
}

/// The flower a wild patch around `origin` grows instead of `usual`.
pub fn wild(editor: &WorldEditor, origin: (i32, i32), wet: bool, usual: Block) -> Block {
    let Some(map) = editor.nature() else {
        return usual;
    };
    // Neither the blue orchid nor garden tulips stand about in the open.
    let tame = matches!(
        usual,
        BLUE_FLOWER | RED_TULIP | ORANGE_TULIP | WHITE_TULIP | PINK_TULIP
    );
    let (x, z) = origin;
    let mix = wet.then(|| map.mix(Feature::Wetland, x, z)).flatten();
    match mix.or_else(|| map.mix(Feature::Meadow, x, z).filter(|_| tame || !wet)) {
        Some(m) => flower(m, roll(x, z, 0x3E1D)).map_or(usual, |f| f.0),
        None if tame => [YELLOW_FLOWER, WHITE_FLOWER][(roll(x, z, 0x3E1D) % 2) as usize],
        None => usual,
    }
}

/// Whether sunflowers grow wild here: only in North America.
pub fn wild_sunflowers(editor: &WorldEditor, x: i32, z: i32) -> bool {
    editor.nature().is_none()
        || editor
            .ecoregion(x, z)
            .is_none_or(|e| e.realm == Realm::Nearctic)
}

const SALT_GROVE: u32 = 0x0BA3_B000;

/// Whether a bamboo grove takes this piece of forest.
pub fn in_bamboo(editor: &WorldEditor, x: i32, z: i32) -> bool {
    let Some(map) = editor.nature() else {
        return false;
    };
    let share = map
        .mix(Feature::Bamboo, x, z)
        .map_or(0, |m| m.weight("bamboo"));
    share > 0
        && editor.cover_class(x, z) == crate::land_cover::LC_TREE_COVER
        && crate::ground_generation::ground_noise(x, z, 24, SALT_GROVE) * 100.0 < f64::from(share)
}

/// Grows the groves `in_bamboo` kept free of trees.
pub fn grow_bamboo(editor: &mut WorldEditor, (x0, x1, z0, z1): (i32, i32, i32, i32)) {
    if editor
        .nature()
        .is_none_or(|m| m.all_names(Feature::Bamboo).is_empty())
    {
        return;
    }
    // Stage 1 is full grown: it never ticks taller.
    let cane = |age: &str, leaves: &str| {
        let mut props = std::collections::HashMap::new();
        for (k, v) in [("age", age), ("leaves", leaves), ("stage", "1")] {
            props.insert(k.to_string(), fastnbt::Value::String(v.to_string()));
        }
        BlockWithProperties::new(BAMBOO, Some(fastnbt::Value::Compound(props)))
    };
    let (bare, small, large) = (cane("1", "none"), cane("1", "small"), cane("1", "large"));
    const SOIL: &[Block] = &[GRASS_BLOCK, DIRT, COARSE_DIRT, PODZOL, MOSS_BLOCK];
    for x in x0..=x1 {
        for z in z0..=z1 {
            let own = roll(x, z, 0x0BA3);
            if own % 100 >= 38 || !in_bamboo(editor, x, z) || editor.surface_is_sealed(x, z) {
                continue;
            }
            let y = editor.get_ground_level(x, z);
            let top = 8 + ((own >> 8) % 6) as i32;
            let weed = |b: Block| crate::ground_decoration::is_undergrowth(b);
            let free = (1..=top).all(|h| editor.get_block_absolute(x, y + h, z).is_none_or(weed));
            if !free || !editor.check_for_block_absolute(x, y, z, Some(SOIL), None) {
                continue;
            }
            for h in 1..=top {
                let part = match top - h {
                    0 | 1 => &large,
                    2 => &small,
                    _ => &bare,
                };
                editor.set_block_with_properties_absolute(
                    part.clone(),
                    x,
                    y + h,
                    z,
                    None,
                    Some(&[]),
                );
            }
        }
    }
}
