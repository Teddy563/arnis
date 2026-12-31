//! What households grow in their beds, by country, in the nearest blocks the game has.
//!
//! A garden is cut into small patches of one crop each, square to the house, with a trodden path
//! between them. Every block of farmland carries a plant, which keeps it from turning back to dirt
//! where `--field-water` brings no water.

use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Crop {
    Potatoes,
    Carrots,
    Beetroot,
    Grain,
    Maize,
    Pumpkins,
    Melons,
    Cabbage,
    /// Beans, tomatoes and the like on posts.
    Beans,
    Berries,
    Vines,
    Bananas,
    /// Cassava, yam, taro: man-high leaves.
    Cassava,
    /// Dug over, nothing on it.
    Earth,
}

use Crop::*;

type Mix = &'static [(Crop, u32)];

/// The lower Danube: maize, vines and pumpkins beside the beds.
const DANUBE: Mix = &[
    (Maize, 18),
    (Beans, 17),
    (Vines, 12),
    (Pumpkins, 10),
    (Potatoes, 12),
    (Carrots, 8),
    (Cabbage, 7),
    (Melons, 4),
    (Earth, 12),
];
const EAST: Mix = &[
    (Potatoes, 32),
    (Cabbage, 14),
    (Beetroot, 15),
    (Carrots, 11),
    (Berries, 8),
    (Beans, 6),
    (Pumpkins, 4),
    (Earth, 10),
];
const WEST: Mix = &[
    (Potatoes, 24),
    (Carrots, 16),
    (Beans, 18),
    (Cabbage, 12),
    (Berries, 14),
    (Pumpkins, 6),
    (Earth, 10),
];
const MEDITERRANEAN: Mix = &[
    (Beans, 30),
    (Vines, 18),
    (Melons, 12),
    (Potatoes, 12),
    (Carrots, 8),
    (Pumpkins, 5),
    (Earth, 15),
];
const MILPA: Mix = &[
    (Maize, 46),
    (Pumpkins, 20),
    (Beans, 18),
    (Melons, 4),
    (Earth, 12),
];
const ANDES: Mix = &[
    (Potatoes, 42),
    (Maize, 22),
    (Beans, 14),
    (Carrots, 8),
    (Earth, 14),
];
const TROPICS: Mix = &[
    (Bananas, 32),
    (Cassava, 28),
    (Maize, 16),
    (Beans, 8),
    (Melons, 6),
    (Earth, 10),
];
const SAVANNA: Mix = &[
    (Maize, 34),
    (Grain, 14),
    (Cassava, 14),
    (Melons, 10),
    (Pumpkins, 8),
    (Beans, 6),
    (Earth, 14),
];
const FAR_EAST: Mix = &[
    (Cabbage, 30),
    (Beans, 24),
    (Carrots, 12),
    (Potatoes, 12),
    (Maize, 8),
    (Pumpkins, 6),
    (Earth, 8),
];
const OASIS: Mix = &[
    (Melons, 20),
    (Beans, 18),
    (Vines, 12),
    (Grain, 18),
    (Carrots, 10),
    (Earth, 22),
];

/// What grows round a country's houses. The style's name begins with the country.
fn mix(look: &Regional, climate: Climate) -> Mix {
    let style = crate::regional_style::style_name(look.style);
    match style.split('-').next().unwrap_or("") {
        "ro" | "md" | "bg" | "rs" | "hu" | "mk" | "xk" | "ba" | "tr" | "ge" | "am" | "az" => DANUBE,
        "pl" | "ua" | "by" | "ru" | "lt" | "lv" | "ee" | "cz" | "sk" | "kz" | "kg" | "mn" => EAST,
        "it" | "es" | "pt" | "gr" | "hr" | "al" | "me" | "mt" | "cy" | "ma" | "dz" | "tn"
        | "lb" | "il" | "ps" | "sy" | "jo" => MEDITERRANEAN,
        "mx" | "gt" | "hn" | "sv" | "ni" => MILPA,
        "pe" | "bo" | "ec" | "co" => ANDES,
        "jp" | "kr" | "kp" | "cn" | "tw" => FAR_EAST,
        _ => match climate {
            Climate::TropicalSavanna => SAVANNA,
            Climate::HotDesert | Climate::HotSteppe | Climate::ColdDesert => OASIS,
            Climate::ColdSteppe | Climate::DryContinental | Climate::Boreal | Climate::Tundra => {
                EAST
            }
            _ if tropical(style) => TROPICS,
            _ => WEST,
        },
    }
}

/// Countries of the wet tropics, which the climates count to the temperate ones.
fn tropical(style: &str) -> bool {
    let wet = [
        "wac", "ng", "gh", "ci", "cm", "cd", "cg", "ga", "gq", "lr", "sl", "tg", "bj", "ug", "rw",
        "bi", "id", "my", "ph", "vn", "th", "kh", "la", "mm", "lk", "bd", "pg", "br", "ve", "cr",
        "pa", "cu", "do", "ht", "jm", "pr", "fj", "vu", "sb",
    ];
    wet.contains(&style.split('-').next().unwrap_or(""))
}

/// The beds of one house. `across` and `deep` count in blocks along the house and away from it.
#[derive(Clone, Copy)]
pub(in super::super) struct Beds {
    mix: Mix,
    seed: i32,
    /// Blocks a patch reaches along the house, its path taken in.
    wide: i32,
    /// The same away from it, one more than whole beds of three rows.
    deep: i32,
}

impl Beds {
    pub fn of(look: &Regional, climate: Climate, id: u64) -> Self {
        let (seed, wide, deep) = Self::size(id, look.place == Place::Village);
        Self {
            mix: mix(look, climate),
            seed,
            wide,
            deep,
        }
    }

    /// The seed of a house's beds and the sides of a patch. Farmers sow by the strip, others a
    /// few beds.
    fn size(id: u64, farm: bool) -> (i32, i32, i32) {
        let seed = (id ^ (id >> 29)) as i32;
        let roll = coord_hash(seed, 0x0BED) >> 5;
        (
            seed,
            if farm { [13, 19, 25] } else { [7, 9, 11] }[(roll % 3) as usize],
            if farm { [7, 10, 13] } else { [4, 7, 7] }[(roll / 3 % 3) as usize],
        )
    }

    /// The sides of a field in a village, two patches deep.
    pub fn field(id: u64) -> (i32, i32) {
        let (_, wide, deep) = Self::size(id, true);
        (wide, 2 * deep)
    }

    /// The crop of the patch a cell lies in, `None` on the path between two.
    fn crop(&self, across: i32, deep: i32) -> Option<Crop> {
        if deep.rem_euclid(self.deep) == 0 || across.rem_euclid(self.wide) == 0 {
            return None;
        }
        let (p, q) = (across.div_euclid(self.wide), deep.div_euclid(self.deep));
        Some(self.pick(p, q))
    }

    fn pick(&self, p: i32, q: i32) -> Crop {
        let total: u32 = self.mix.iter().map(|m| m.1).sum();
        let roll = coord_hash(p.wrapping_mul(31) ^ self.seed, q) >> 7;
        let mut left = (roll % u64::from(total)) as u32;
        for &(crop, share) in self.mix {
            if left < share {
                return crop;
            }
            left -= share;
        }
        Earth
    }

    /// The ground of a cell, laid over whatever the yard put there.
    pub fn ground(&self, across: i32, deep: i32) -> Block {
        let Some(crop) = self.crop(across, deep) else {
            return DIRT_PATH;
        };
        let row = deep.rem_euclid(self.deep) % 3;
        match (crop, row) {
            (Bananas | Berries, _) => GRASS_BLOCK,
            (Earth, _) => [DIRT, COARSE_DIRT][deep.rem_euclid(2) as usize],
            (Maize | Cassava, 0) | (Vines | Beans, _) => COARSE_DIRT,
            (Maize | Cassava, _) => DIRT,
            (Pumpkins | Melons, 1) => FARMLAND,
            (Pumpkins | Melons | Cabbage, _) => DIRT,
            (_, 0) => DIRT,
            _ => FARMLAND,
        }
    }

    /// Sets the plants of a cell on its ground.
    pub fn sow(&self, editor: &mut WorldEditor, (x, z): (i32, i32), across: i32, deep: i32) {
        let Some(crop) = self.crop(across, deep) else {
            return;
        };
        let ground = self.ground(across, deep);
        if !editor.check_for_block(x, 0, z, Some(&[ground])) {
            return;
        }
        let row = deep.rem_euclid(self.deep) % 3;
        let roll = coord_hash(x ^ 0x4D, z) % 100;
        let mut put = |y: i32, block: Block| editor.set_block(block, x, y, z, None, None);
        let simple = |plant: Block| (ground == FARMLAND).then_some(plant);
        match crop {
            Earth => {}
            Potatoes => simple(POTATOES).into_iter().for_each(|b| put(1, b)),
            Carrots => simple(CARROTS).into_iter().for_each(|b| put(1, b)),
            Beetroot => simple(BEETROOTS).into_iter().for_each(|b| put(1, b)),
            Grain => simple(WHEAT).into_iter().for_each(|b| put(1, b)),
            Cabbage => {
                if row != 0 && across.rem_euclid(2) == 0 {
                    put(1, AZALEA);
                }
            }
            Pumpkins | Melons => {
                let (stem, fruit) = if crop == Pumpkins {
                    (PUMPKIN_STEM, PUMPKIN)
                } else {
                    (MELON_STEM, MELON)
                };
                match row {
                    1 => put(1, stem),
                    2 if roll < 24 => put(1, fruit),
                    _ => {}
                }
            }
            Maize if row != 0 && roll < 88 => {
                put(1, TALL_GRASS_BOTTOM);
                put(2, TALL_GRASS_TOP);
            }
            Cassava if row != 0 && roll < 62 => {
                put(1, LARGE_FERN_LOWER);
                put(2, LARGE_FERN_UPPER);
            }
            Berries if row == 1 && roll < 80 => put(1, SWEET_BERRY_BUSH),
            Beans if row == 1 && across.rem_euclid(2) == 0 => {
                put(1, SPRUCE_FENCE);
                put(2, OAK_LEAVES);
            }
            Vines if row == 1 => {
                if across.rem_euclid(4) == 0 {
                    put(1, SPRUCE_FENCE);
                }
                put(2, OAK_LEAVES);
            }
            Bananas if row == 0 && across.rem_euclid(4) == 2 => {
                let high = 2 + (roll % 2) as i32;
                (1..=high).for_each(|y| put(y, JUNGLE_LOG));
                put(high + 1, JUNGLE_LEAVES);
                for (dx, dz) in SIDES {
                    let at = editor.get_absolute_y(x, high, z);
                    editor.set_block_absolute(JUNGLE_LEAVES, x + dx, at, z + dz, None, None);
                }
            }
            _ => {}
        }
    }

    /// Both for a small bed of its own, `u` along its rows.
    pub fn patch(&self, editor: &mut WorldEditor, cell: (i32, i32), u: i32, v: i32) {
        // Past the paths, in the middle of a patch.
        let (across, deep) = (
            1 + u.rem_euclid(self.wide - 1),
            1 + v.rem_euclid(self.deep - 1),
        );
        let ground = self.ground(across, deep);
        editor.set_block(ground, cell.0, 0, cell.1, Some(&[GRASS_BLOCK]), None);
        self.sow(editor, cell, across, deep);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Every patch keeps to one crop, and a garden has several.
    #[test]
    fn a_garden_has_patches_of_several_crops() {
        for seed in 0..40 {
            let (wide, deep) = (
                [7, 13, 25][seed as usize % 3],
                [4, 7, 13][seed as usize % 3],
            );
            let beds = Beds {
                mix: DANUBE,
                seed,
                wide,
                deep,
            };
            let mut kinds = Vec::new();
            for q in -20..20 {
                let at = |u: i32, v: i32| beds.crop(3 * wide + u, q * deep + v);
                assert_eq!(at(1, 0), None);
                let one = at(1, 1);
                assert!((1..wide).all(|u| (1..deep).all(|v| at(u, v) == one)));
                kinds.extend(one);
            }
            kinds.sort_by_key(|k| *k as u8);
            kinds.dedup();
            assert!(kinds.len() >= 5, "{kinds:?}");
        }
    }
}
