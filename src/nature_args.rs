//! Trees, rocks and ground plants: how many, which and how tall. Every default changes no
//! block, and every decision comes from the block position and `--seed` alone, so pieces
//! built apart agree.

use clap::ArgAction;

use crate::land_cover::coord_hash;

/// Options of the nature settings. Sliders are percentages.
#[derive(clap::Args, Debug, Clone)]
pub struct NatureArgs {
    /// Plant trees at all, mapped ones too (--trees false for bare land).
    #[arg(long, default_value_t = true, action = ArgAction::Set, num_args = 0..=1, default_missing_value = "true")]
    pub trees: bool,

    /// Amount of trees in percent, 0 to 200. 100 is the real amount. Above 100 young trees
    /// also fill free grass and park ground. A full forest cannot get fuller.
    #[arg(long, default_value = "100", value_parser = parse_tree_density)]
    pub tree_density: u32,

    /// Kinds of trees as name=share, such as local=50,cherry=50. Kinds: local (what grows
    /// there), oak, birch, spruce, jungle, acacia, darkoak, mangrove, cherry, paleoak,
    /// azalea, palm. Shares are weights and need not add up to 100. A kind may add its own
    /// height and share of big trees, as name=share:height:big (spruce=90:120:20): height
    /// 50 to 200 % on top of --tree-height, big 0 to 50 % in place of --big-trees.
    /// With --regional-style, the region's own trees take the `local` share.
    #[arg(long, value_name = "NAME=SHARE[:HEIGHT[:BIG]],...")]
    pub tree_mix: Option<crate::trees::kinds::TreeMix>,

    /// Tree height in percent of the real or usual height, 50 to 200. The nearest tree model
    /// is taken; none is stretched.
    #[arg(long, default_value = "100", value_parser = parse_tree_height)]
    pub tree_height: u32,

    /// Lowest and highest tree in blocks, as MIN-MAX (2 to 82), applied after --tree-height.
    /// Wins over --max-tree-size.
    #[arg(long, value_name = "MIN-MAX", value_parser = parse_height_range)]
    pub tree_height_range: Option<(i32, i32)>,

    /// Share of trees in percent, 0 to 50, that grow 20 to 32 m tall instead.
    #[arg(long, default_value = "0", value_parser = parse_big_trees)]
    pub big_trees: u32,

    /// Single trees and tree rows mapped in OpenStreetMap keep their place, kind and tagged
    /// height whatever the other tree options say (--keep-mapped-trees false to change them).
    #[arg(long, default_value_t = true, action = ArgAction::Set, num_args = 0..=1, default_missing_value = "true")]
    pub keep_mapped_trees: bool,

    /// Share of the scattered rocks that are large (8 blocks or more across), in percent.
    #[arg(long, default_value = "9", value_parser = parse_big_rocks)]
    pub big_rocks: u32,

    /// Rock size in percent, 50 to 150. No rock gets wider than 15 blocks.
    #[arg(long, default_value = "100", value_parser = parse_rock_size)]
    pub rock_size: u32,

    /// Kind of stone of the rocks: classic (andesite and tuff), local (by climate), or a list
    /// of andesite, tuff, granite, diorite, sandstone, redsandstone, basalt and mossy.
    #[arg(long, default_value = "classic", value_parser = parse_rock_stone)]
    pub rock_stone: u16,

    /// Where scattered rocks lie, a list of grassland, cropland, woods, bare and shore.
    #[arg(long, default_value = "grassland,cropland,woods", value_parser = parse_rock_places)]
    pub rock_places: u8,

    /// Flowers, ferns, tall grass, mushrooms, berries and cactus in percent, 0 to 200.
    #[arg(long, default_value = "100", value_parser = parse_ground_plants)]
    pub ground_plants: u32,
}

/// `--rock-stone` as bits, in this order; none set is classic.
pub const STONES: [&str; 8] = [
    "andesite",
    "tuff",
    "granite",
    "diorite",
    "sandstone",
    "redsandstone",
    "basalt",
    "mossy",
];
pub const STONE_LOCAL: u16 = 1 << 15;

/// `--rock-places` as bits, in this order.
pub const PLACES: [&str; 5] = ["grassland", "cropland", "woods", "bare", "shore"];

impl Default for NatureArgs {
    fn default() -> Self {
        NatureArgs {
            trees: true,
            tree_density: 100,
            tree_mix: None,
            tree_height: 100,
            tree_height_range: None,
            big_trees: 0,
            keep_mapped_trees: true,
            big_rocks: 9,
            rock_size: 100,
            rock_stone: 0,
            rock_places: 0b111,
            ground_plants: 100,
        }
    }
}

fn percent(text: &str, lo: u32, hi: u32) -> Result<u32, String> {
    text.trim()
        .trim_end_matches('%')
        .parse()
        .ok()
        .filter(|v| (lo..=hi).contains(v))
        .ok_or_else(|| format!("expected a whole percentage from {lo} to {hi}"))
}

fn parse_tree_density(s: &str) -> Result<u32, String> {
    percent(s, 0, 200)
}

fn parse_tree_height(s: &str) -> Result<u32, String> {
    percent(s, 50, 200)
}

fn parse_big_trees(s: &str) -> Result<u32, String> {
    percent(s, 0, 50)
}

fn parse_big_rocks(s: &str) -> Result<u32, String> {
    percent(s, 0, 100)
}

fn parse_rock_size(s: &str) -> Result<u32, String> {
    percent(s, 50, 150)
}

fn parse_ground_plants(s: &str) -> Result<u32, String> {
    percent(s, 0, 200)
}

fn bits(text: &str, names: &[&str]) -> Result<u16, String> {
    let mut out = 0;
    for name in text.split(',').map(str::trim).filter(|n| !n.is_empty()) {
        let at = names
            .iter()
            .position(|&n| n.eq_ignore_ascii_case(name))
            .ok_or_else(|| format!("unknown '{name}'; one of {}", names.join(", ")))?;
        out |= 1 << at;
    }
    if out == 0 {
        return Err(format!("give one or more of {}", names.join(", ")));
    }
    Ok(out)
}

fn parse_rock_stone(s: &str) -> Result<u16, String> {
    match s.trim() {
        "classic" => Ok(0),
        "local" => Ok(STONE_LOCAL),
        list => bits(list, &STONES),
    }
}

fn parse_rock_places(s: &str) -> Result<u8, String> {
    bits(s, &PLACES).map(|b| b as u8)
}

fn parse_height_range(s: &str) -> Result<(i32, i32), String> {
    s.split_once('-')
        .and_then(|(a, b)| Some((a.trim().parse().ok()?, b.trim().parse().ok()?)))
        .filter(|&(a, b)| 2 <= a && a <= b && b <= 82)
        .ok_or_else(|| "expected MIN-MAX in blocks, from 2 to 82, such as 6-20".to_string())
}

/// A repeatable number in 0..1 for a column, one stream per `salt`.
pub fn roll(x: i32, z: i32, salt: i32) -> f64 {
    (coord_hash(x ^ salt, z ^ salt.rotate_left(13)) % 1_000_000) as f64 / 1_000_000.0
}

const SALT_THIN: i32 = 0x0074_1117;
const SALT_EXTRA: i32 = 0x002E_87A3;
const SALT_MIX: i32 = 0x3147;

/// What the tree pass asks before it plants.
#[derive(Clone, Copy, Debug)]
pub struct NatureRules {
    pub trees: bool,
    /// Times the real amount.
    pub density: f64,
    pub keep_mapped: bool,
    /// Times the usual ground plants.
    pub plants: f64,
    /// Share of `local` in `--tree-mix` (1 without a mix): what the regional style may plant.
    pub local: f64,
}

impl Default for NatureRules {
    fn default() -> Self {
        NatureArgs::default().nature_rules()
    }
}

impl NatureRules {
    /// The amount asked for, none at all with trees off.
    pub fn planting(&self) -> f64 {
        if self.trees {
            self.density
        } else {
            0.0
        }
    }

    /// Whether the slot at (x, z) stays empty below 100 %. One roll per slot, so what stays
    /// at 30 % is part of what stays at 60 %.
    pub fn thinned(&self, x: i32, z: i32) -> bool {
        self.density < 1.0 && roll(x, z, SALT_THIN) >= self.density
    }

    /// Whether the regional style picks the tree at (x, z), and not `--tree-mix`.
    pub fn regional(&self, x: i32, z: i32) -> bool {
        self.local >= 1.0 || roll(x, z, SALT_MIX) < self.local
    }

    /// Whether a column that got no tree gets one above 100 %, where `rate` is the chance
    /// the column had.
    pub fn extra(&self, x: i32, z: i32, rate: f64) -> bool {
        self.density > 1.0 && roll(x, z, SALT_EXTRA) < (self.density - 1.0) * rate
    }
}

impl NatureArgs {
    pub fn nature_rules(&self) -> NatureRules {
        NatureRules {
            trees: self.trees,
            density: f64::from(self.tree_density) / 100.0,
            keep_mapped: self.keep_mapped_trees,
            plants: f64::from(self.ground_plants) / 100.0,
            local: self.tree_mix.map_or(1.0, |mix| {
                let total: u32 = mix.share.iter().sum();
                f64::from(mix.share[crate::trees::kinds::LOCAL]) / f64::from(total)
            }),
        }
    }

    /// Names of the options that are not at their default, for runs that cannot take them.
    pub fn changed(&self) -> Vec<&'static str> {
        let d = NatureArgs::default();
        [
            (self.trees != d.trees, "--trees"),
            (self.tree_density != d.tree_density, "--tree-density"),
            (self.tree_mix.is_some(), "--tree-mix"),
            (self.tree_height != d.tree_height, "--tree-height"),
            (self.tree_height_range.is_some(), "--tree-height-range"),
            (self.big_trees != d.big_trees, "--big-trees"),
            (
                self.keep_mapped_trees != d.keep_mapped_trees,
                "--keep-mapped-trees",
            ),
            (self.big_rocks != d.big_rocks, "--big-rocks"),
            (self.rock_size != d.rock_size, "--rock-size"),
            (self.rock_stone != d.rock_stone, "--rock-stone"),
            (self.rock_places != d.rock_places, "--rock-places"),
            (self.ground_plants != d.ground_plants, "--ground-plants"),
        ]
        .into_iter()
        .filter_map(|(on, name)| on.then_some(name))
        .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_are_read_and_refused() {
        assert_eq!(parse_height_range("6-20"), Ok((6, 20)));
        for bad in ["20-6", "1-20", "6-83", "6", "a-b"] {
            assert!(parse_height_range(bad).is_err(), "{bad}");
        }
        assert_eq!(parse_tree_density("150%"), Ok(150));
        for bad in ["201", "-1", "1.5"] {
            assert!(parse_tree_density(bad).is_err(), "{bad}");
        }
        assert!(NatureArgs::default().changed().is_empty());
        assert_eq!(parse_rock_stone("classic"), Ok(0));
        assert_eq!(parse_rock_stone("granite, mossy"), Ok(1 << 2 | 1 << 7));
        assert!(parse_rock_stone("marble").is_err() && parse_rock_places("").is_err());
        assert_eq!(parse_rock_places("grassland,cropland,woods"), Ok(0b111));
    }

    #[test]
    fn a_tree_mix_takes_the_regional_trees_but_for_its_local_share() {
        let kept = |mix: &str| {
            let rules = NatureArgs {
                tree_mix: Some(mix.parse().unwrap()),
                ..Default::default()
            }
            .nature_rules();
            (0..10_000).filter(|&x| rules.regional(x, 7)).count()
        };
        assert!((0..100).all(|x| NatureRules::default().regional(x, 7)));
        assert_eq!(kept("cherry=100"), 0);
        assert_eq!(kept("local=100"), 10_000);
        assert!((4_500..5_500).contains(&kept("local=50,cherry=50")));
    }

    #[test]
    fn a_lower_amount_keeps_a_part_of_a_higher_one() {
        let at = |density: f64| NatureRules {
            density,
            ..NatureRules::default()
        };
        let (mut kept30, mut kept60) = (0u32, 0u32);
        for x in 0..200 {
            for z in 0..200 {
                let (low, high) = (!at(0.3).thinned(x, z), !at(0.6).thinned(x, z));
                assert!(!low || high, "({x}, {z}) stands at 30 % but not at 60 %");
                kept30 += u32::from(low);
                kept60 += u32::from(high);
                assert!(!at(1.0).thinned(x, z) && !at(1.0).extra(x, z, 0.5));
            }
        }
        assert!((11_600..12_400).contains(&kept30), "{kept30}");
        assert!((23_500..24_500).contains(&kept60), "{kept60}");
    }
}
