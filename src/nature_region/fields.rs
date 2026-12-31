//! Crops by country, and the water rice and sugar cane stand in.

use super::{Feature, NatureMap};
use crate::block_definitions::*;
use crate::element_processing::area_layout::{cell_hash, mix};
use crate::element_processing::field_texture::{place_cover, Cover, Crop};
use crate::element_processing::landuse::ground_is_protected;
use crate::floodfill_cache::{in_hole, Holes};
use crate::osm_parser::ProcessedWay;
use crate::world_editor::WorldEditor;
use std::borrow::Cow;
use std::collections::HashMap;

/// Crops beyond the everyday ones of `field_texture`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Sown {
    Maize,
    Rice,
    Cane,
    Rapeseed,
    Cotton,
    Grass,
    Clover,
    Tea,
    Banana,
    Bushes,
    /// Rows of vines on tilled ground, the fruit lying here and there beside them.
    Watermelons,
    Pumpkins,
    /// Maize with pumpkins between its rows, as small farms sow it.
    MaizeAndPumpkins,
    /// A cut grain field, with bales left on it.
    Stubble,
    /// A field left to weeds for a year.
    Idle,
    /// Bare furrows, of soils that neither dry out nor grass over.
    Ploughed,
}

/// Stands where water is wanted until `flood` knows whether it would hold.
const WET: Block = DEAD_TUBE_CORAL_BLOCK;
/// A paddy between its bunds, in blocks along and across the rows.
const PADDY: (i32, i32) = (22, 12);

fn crop_named(name: &str) -> Option<Crop> {
    use Sown::*;
    Some(match name {
        "wheat" => Crop::Wheat,
        "potatoes" => Crop::Potatoes,
        "carrots" => Crop::Carrots,
        "beetroots" => Crop::Beetroots,
        "sunflowers" => Crop::Sunflowers,
        "pumpkins" => Crop::Pumpkins,
        "fallow" => Crop::Fallow,
        "maize" => Crop::Regional(Maize),
        "rice" => Crop::Regional(Rice),
        "cane" => Crop::Regional(Cane),
        "rapeseed" => Crop::Regional(Rapeseed),
        "cotton" => Crop::Regional(Cotton),
        "grass" => Crop::Regional(Grass),
        "clover" => Crop::Regional(Clover),
        "tea" => Crop::Regional(Tea),
        "banana" => Crop::Regional(Banana),
        "bushes" => Crop::Regional(Bushes),
        _ => return None,
    })
}

/// The crop a field's own tags name.
pub fn tagged(tags: &HashMap<String, String>) -> Option<Crop> {
    let value = tags.get("crop").or_else(|| tags.get("produce"))?;
    let name = match value.split([';', ',']).next()?.trim() {
        "wheat" | "barley" | "rye" | "oat" | "cereal" | "grain" | "teff" => "wheat",
        "corn" | "maize" | "sorghum" | "millet" => "maize",
        "rice" => "rice",
        "sugarcane" | "sugar_cane" => "cane",
        "potato" | "potatoes" | "soy" | "soybean" | "beans" | "peanut" | "tobacco" => "potatoes",
        "beet" | "sugar_beet" | "beetroot" => "beetroots",
        "vegetable" | "vegetables" | "carrot" | "onion" | "asparagus" => "carrots",
        "sunflower" | "sunflowers" => "sunflowers",
        "rape" | "rapeseed" | "canola" | "mustard" => "rapeseed",
        "cotton" => "cotton",
        "grass" | "hay" => "grass",
        "alfalfa" | "clover" | "lucerne" => "clover",
        "tea" | "coffee" => "tea",
        "banana" | "bananas" | "plantain" | "cassava" | "manioc" => "banana",
        "pumpkin" | "melon" | "watermelon" => "pumpkins",
        _ => return None,
    };
    crop_named(name)
}

/// The crop a plot with this seed grows at (x, z), where the table knows.
pub fn sown(map: &NatureMap, seed: u64, x: i32, z: i32) -> Option<Crop> {
    let wet = map
        .mix(Feature::Paddy, x, z)
        .map_or(0, |m| m.weight("water"));
    if mix(seed ^ 0x9A0D) % 100 < u64::from(wet) {
        return Some(Crop::Regional(Sown::Rice));
    }
    crop_named(map.mix(Feature::Crop, x, z)?.pick(mix(seed ^ 0x50B7)))
}

/// A column of a plot: `along` and `across` its rows.
pub struct Cell {
    pub along: i32,
    pub across: i32,
    pub seed: u64,
    /// Soft patches a few blocks wide, 0 to 1.
    pub noise: f64,
    /// 0 to 99, its own for each column.
    pub roll: u64,
}

/// How far one paddy is: under water, just green, or ripe.
#[derive(PartialEq)]
enum Stage {
    Flooded,
    Green,
    Ripe,
}

impl Cell {
    fn on_bund(&self) -> bool {
        self.along.rem_euclid(PADDY.0) == 0 || self.across.rem_euclid(PADDY.1) == 0
    }

    /// One bale somewhere in most squares of a cut field.
    fn is_bale(&self) -> bool {
        const SQUARE: i32 = 15;
        let one = cell_hash(
            self.seed,
            i64::from(self.along.div_euclid(SQUARE)),
            i64::from(self.across.div_euclid(SQUARE)),
        );
        let at = |roll: u64| (roll % SQUARE as u64) as i32;
        !(one >> 40).is_multiple_of(3)
            && self.along.rem_euclid(SQUARE) == at(one)
            && self.across.rem_euclid(SQUARE) == at(one >> 16)
    }

    fn stage(&self) -> Stage {
        // Neighbouring paddies mostly keep in step.
        let one = cell_hash(
            self.seed,
            i64::from(self.along.div_euclid(PADDY.0)),
            i64::from(self.across.div_euclid(PADDY.1)),
        );
        match if one.is_multiple_of(4) {
            one >> 8
        } else {
            self.seed >> 8
        } % 10
        {
            0..=3 => Stage::Flooded,
            4..=7 => Stage::Green,
            _ => Stage::Ripe,
        }
    }
}

impl Sown {
    pub fn surface(self, c: &Cell) -> Block {
        match self {
            Sown::Maize | Sown::MaizeAndPumpkins | Sown::Cotton if c.noise < 0.05 => GRASS_BLOCK,
            Sown::Maize | Sown::MaizeAndPumpkins | Sown::Cotton => COARSE_DIRT,
            Sown::Rice if c.on_bund() => GRASS_BLOCK,
            Sown::Rice => match c.stage() {
                Stage::Flooded => WET,
                // A ditch now and then keeps the rest wet.
                _ if c.across.rem_euclid(PADDY.1) == PADDY.1 / 2 => WET,
                _ => FARMLAND,
            },
            Sown::Cane if c.across.rem_euclid(3) == 0 => WET,
            Sown::Cane | Sown::Bushes => COARSE_DIRT,
            Sown::Tea if c.across.rem_euclid(3) == 2 => COARSE_DIRT,
            // Tilled only where a stem stands, or it would turn to dirt.
            Sown::Watermelons | Sown::Pumpkins => match c.across.rem_euclid(5) {
                0 if c.roll < 85 => FARMLAND,
                1 | 4 if c.noise > 0.35 => GRASS_BLOCK,
                _ => COARSE_DIRT,
            },
            Sown::Idle if c.noise < 0.3 && c.roll < 80 => COARSE_DIRT,
            Sown::Stubble if c.noise < 0.12 => GRASS_BLOCK,
            Sown::Stubble if c.across.rem_euclid(4) == 0 => COARSE_DIRT,
            Sown::Stubble => DIRT_PATH,
            Sown::Ploughed if c.across.rem_euclid(3) == 0 => PODZOL,
            Sown::Ploughed => COARSE_DIRT,
            _ => GRASS_BLOCK,
        }
    }

    pub fn cover(self, surface: Block, c: &Cell) -> Option<Cover> {
        let one = |b| Some(Cover::Single(b));
        let tall = |a, b| Some(Cover::Tall(a, b));
        let young = c.seed.is_multiple_of(5);
        match self {
            Sown::Watermelons if surface == FARMLAND => one(MELON_STEM),
            Sown::Pumpkins if surface == FARMLAND => one(PUMPKIN_STEM),
            Sown::Watermelons | Sown::Pumpkins => match (c.across.rem_euclid(5), c.roll) {
                (1 | 4, 0..=8) if self == Sown::Pumpkins => one(PUMPKIN),
                (1 | 4, 0..=8) => one(MELON),
                (1 | 4, 9..=34) => one(FERN),
                (1 | 4, 35..=54) | (_, 0..=7) => one(GRASS),
                _ => None,
            },
            Sown::MaizeAndPumpkins if c.across.rem_euclid(3) == 2 => match c.roll {
                0..=1 => one(PUMPKIN),
                2..=17 => one(FERN),
                _ => None,
            },
            Sown::MaizeAndPumpkins => Sown::Maize.cover(surface, c),
            // Two rows and a gap, so the field reads as rows from above.
            Sown::Maize if surface == COARSE_DIRT && c.across.rem_euclid(3) != 2 => match c.roll {
                0..=7 => None,
                _ if young => one(FERN),
                _ => tall(LARGE_FERN_LOWER, LARGE_FERN_UPPER),
            },
            Sown::Cane if surface == COARSE_DIRT && c.roll < 94 => {
                tall(LARGE_FERN_LOWER, LARGE_FERN_UPPER)
            }
            Sown::Rice if surface == FARMLAND => one(match c.stage() {
                Stage::Ripe if c.roll > 8 => WHEAT,
                _ => WHEAT_YOUNG,
            }),
            Sown::Rice if surface == GRASS_BLOCK && c.roll < 25 => one(GRASS),
            Sown::Rapeseed => match c.roll {
                0..=81 => one(YELLOW_FLOWER),
                82..=91 => one(GRASS),
                _ => None,
            },
            Sown::Cotton
                if surface == COARSE_DIRT && c.across.rem_euclid(2) == 0 && c.roll < 88 =>
            {
                one(WHITE_FLOWER)
            }
            Sown::Grass if !young && c.roll < 55 => one(GRASS),
            Sown::Clover if c.roll < 80 => one(if c.roll < 60 { FERN } else { GRASS }),
            Sown::Tea if surface == GRASS_BLOCK && c.roll < 97 => one(AZALEA_LEAVES),
            Sown::Banana if c.along.rem_euclid(3) == 0 && c.across.rem_euclid(3) == 0 => {
                (c.roll < 85).then_some(Cover::Tall(JUNGLE_LEAVES, JUNGLE_LEAVES))
            }
            Sown::Banana if c.roll < 15 => one(GRASS),
            Sown::Bushes if c.across.rem_euclid(2) == 0 && c.roll < 70 => one(FERN),
            Sown::Stubble if c.is_bale() => one(HAY_BALE),
            Sown::Idle => match c.roll {
                0..=34 => one(GRASS),
                35..=43 => one(FERN),
                44..=46 => one(DEAD_BUSH),
                _ => None,
            },
            Sown::Stubble if surface == GRASS_BLOCK && c.roll < 30 => one(GRASS),
            _ => None,
        }
    }
}

/// Lets water into the cells that wait for it: only level ones shut in on all sides, so
/// nothing runs off. Sugar cane grows at its edge; the rest stays mud.
pub fn flood(editor: &mut WorldEditor, (x0, x1, z0, z1): (i32, i32, i32, i32)) {
    if editor.nature().is_none() {
        return;
    }
    let mut waiting = Vec::new();
    for x in x0..=x1 {
        for z in z0..=z1 {
            let y = editor.get_ground_level(x, z);
            if editor.check_for_block_absolute(x, y, z, Some(&[WET]), None) {
                waiting.push((x, y, z));
            }
        }
    }
    const SIDES: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
    let holds: Vec<bool> = waiting
        .iter()
        .map(|&(x, y, z)| {
            SIDES.iter().all(|&(dx, dz)| {
                let (nx, nz) = (x + dx, z + dz);
                // Past the tile's edge the ground is not laid yet, only its height is known.
                let past = !(x0..=x1).contains(&nx) || !(z0..=z1).contains(&nz);
                editor.get_ground_level(nx, nz) >= y
                    && (past || editor.block_exists_absolute(nx, y, nz))
            }) && editor.block_exists_absolute(x, y - 1, z)
        })
        .collect();
    for (&(x, y, z), wet) in waiting.iter().zip(holds) {
        let block = if wet { WATER } else { MUD };
        editor.set_block_absolute(block, x, y, z, Some(&[WET]), None);
        if !wet {
            continue;
        }
        for (dx, dz) in SIDES {
            let (nx, nz) = (x + dx, z + dz);
            if editor.check_for_block_absolute(nx, y + 1, nz, Some(&[LARGE_FERN_LOWER]), None) {
                let top = 2 + (super::roll(nx, nz, 0x0CA4) % 2) as i32;
                let ferns = Some(&[LARGE_FERN_LOWER, LARGE_FERN_UPPER][..]);
                for h in 1..=top {
                    editor.set_block_absolute(SUGAR_CANE, nx, y + h, nz, ferns, None);
                }
            }
        }
    }
}

/// Draws an orchard of tea, coffee, bananas or cocoa as the rows it is, and gives one without
/// a tagged tree its country's. `None` where nothing is left to draw.
pub fn orchard<'a>(
    editor: &mut WorldEditor,
    way: &'a ProcessedWay,
    fill: &[(i32, i32)],
    holes: Option<&Holes>,
) -> Option<Cow<'a, ProcessedWay>> {
    let Some((map, n)) = editor.nature().zip(way.nodes.first()) else {
        return Some(Cow::Borrowed(way));
    };
    let tag = ["trees", "crop", "produce"]
        .iter()
        .find_map(|k| way.tags.get(*k));
    let kind = match tag {
        Some(t) => t.as_str(),
        None => map.mix(Feature::Orchard, n.x, n.z).map_or("", |m| {
            m.pick(mix(crate::deterministic_rng::seeded_v2(way.id)))
        }),
    };
    let sown = match kind.split('_').next().unwrap_or_default() {
        "tea" | "coffee" => Sown::Tea,
        "banana" | "bananas" | "plantain" | "cocoa" | "cacao" => Sown::Banana,
        _ if tag.is_some() || kind.is_empty() => return Some(Cow::Borrowed(way)),
        _ => {
            let mut way = way.clone();
            way.tags.insert("trees".into(), kind.into());
            return Some(Cow::Owned(way));
        }
    };
    let along_x = mix(crate::deterministic_rng::seeded_v2(way.id) ^ 0x0A1C).is_multiple_of(2);
    for &(x, z) in fill {
        if in_hole(holes, x, z) || !editor.in_bounds(x, z) || ground_is_protected(editor, x, z) {
            continue;
        }
        let (along, across) = if along_x { (x, z) } else { (z, x) };
        let cell = Cell {
            along,
            across,
            seed: way.id,
            noise: 0.5,
            roll: super::roll(x, z, 0x7EA) % 100,
        };
        let ground = sown.surface(&cell);
        editor.set_block(ground, x, 0, z, None, None);
        if let Some(cover) = sown.cover(ground, &cell) {
            let y = editor.get_absolute_y(x, 0, z);
            if !editor.surface_is_sealed(x, z) && !editor.is_lc_water(x, z) {
                place_cover(editor, cover, x, y, z);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell(along: i32, across: i32, seed: u64) -> Cell {
        Cell {
            along,
            across,
            seed,
            noise: 0.5,
            roll: 40,
        }
    }

    #[test]
    fn every_crop_of_the_table_is_known() {
        for name in crate::nature_region::every_name(Feature::Crop) {
            assert!(crop_named(name).is_some(), "{name}");
        }
    }

    #[test]
    fn a_paddy_is_shut_in_by_its_bunds() {
        for seed in 0..40u64 {
            for along in [0, PADDY.0, -PADDY.0] {
                assert_eq!(Sown::Rice.surface(&cell(along, 3, seed)), GRASS_BLOCK);
            }
        }
        let flooded = (0..40u64).map(|s| Sown::Rice.surface(&cell(5, 4, s << 8)));
        let wet = flooded.filter(|&b| b == WET).count();
        assert!((8..30).contains(&wet), "{wet}");
    }

    #[test]
    fn a_tagged_crop_wins() {
        let tags = |v: &str| HashMap::from([("crop".to_string(), v.to_string())]);
        assert_eq!(
            tagged(&tags("rice;wheat")),
            Some(Crop::Regional(Sown::Rice))
        );
        assert_eq!(tagged(&tags("barley")), Some(Crop::Wheat));
        assert_eq!(tagged(&tags("field_cropland")), None);
    }
}
