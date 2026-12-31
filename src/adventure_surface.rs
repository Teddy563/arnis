//! The rare surface biomes of the places file, built in blocks: ground, plants, trees and rock forms.
//! Only natural columns change (no road, wall, field or anything else stands on them), nothing near
//! a town, and a patch thins out over its last fifth so that no edge shows. Everything is placed
//! from world coordinates, so two pieces of a run, or two runs, agree.

use super::{hash, ragged, set, Patch, Rect, Round};
use crate::block_definitions::*;
use crate::water_depth::noise;
use crate::world_editor::WorldEditor;
use std::collections::HashMap;

#[derive(Clone, Copy)]
enum Tree {
    Cherry,
    /// The mossy rocks of the old growth woods.
    MossyBoulder,
    Spruce,
    GiantSpruce,
    GiantPine,
    Birch,
    TallBirch,
    Oak,
    SwampOak,
    DarkOak,
    Jungle,
    Bamboo,
    Acacia,
    Mangrove,
    Poplar,
    Cactus,
}

struct Recipe {
    /// Top block; "" keeps what is there.
    ground: &'static str,
    /// Top block where a second noise is high; "" none.
    other: &'static str,
    /// Take away the trees and plants that stand there.
    clear: bool,
    /// Grid cell, percent of cells planted, what.
    trees: &'static [(i32, u32, Tree)],
    /// Percent of columns, plant.
    plants: &'static [(u32, &'static str)],
    snow: bool,
}

const NONE: Recipe = Recipe {
    ground: "",
    other: "",
    clear: false,
    trees: &[],
    plants: &[],
    snow: false,
};

fn recipe(biome: &str) -> Option<Recipe> {
    use Tree::*;
    let grass: &[(u32, &str)] = &[(18, "short_grass")];
    Some(match biome {
        // Mesa country: only the blocks change, the shape of the land stays.
        "badlands" => Recipe {
            clear: true,
            plants: &[(2, "dead_bush"), (1, "short_dry_grass")],
            trees: &[(19, 20, Cactus)],
            ..NONE
        },
        "desert" => Recipe {
            ground: "sand",
            clear: true,
            plants: &[(2, "dead_bush")],
            trees: &[(17, 35, Cactus)],
            ..NONE
        },
        "snowy_plains" | "snowy_beach" | "snowy_slopes" | "frozen_peaks" | "jagged_peaks" => {
            Recipe {
                clear: biome != "snowy_beach",
                snow: true,
                ..NONE
            }
        }
        "snowy_taiga" | "grove" => Recipe {
            trees: &[(7, 55, Spruce)],
            snow: true,
            ..NONE
        },
        "stony_peaks" | "stony_shore" => Recipe {
            clear: true,
            ..NONE
        },
        "windswept_hills" => Recipe {
            trees: &[(19, 40, Spruce)],
            plants: grass,
            ..NONE
        },
        "windswept_gravelly_hills" => Recipe {
            clear: true,
            plants: grass,
            ..NONE
        },
        "windswept_forest" => Recipe {
            trees: &[(9, 45, Spruce), (11, 35, Oak)],
            plants: grass,
            ..NONE
        },
        "taiga" => Recipe {
            trees: &[(6, 65, Spruce)],
            plants: &[(10, "fern"), (6, "short_grass"), (1, "sweet_berry_bush")],
            ..NONE
        },
        "old_growth_spruce_taiga" => Recipe {
            ground: "podzol",
            other: "coarse_dirt",
            clear: true,
            trees: &[
                (9, 55, GiantSpruce),
                (6, 30, Spruce),
                (21, 40, MossyBoulder),
            ],
            plants: &[(14, "fern"), (2, "brown_mushroom")],
            ..NONE
        },
        "old_growth_pine_taiga" => Recipe {
            ground: "podzol",
            other: "coarse_dirt",
            clear: true,
            trees: &[(9, 55, GiantPine), (7, 25, Spruce), (19, 45, MossyBoulder)],
            plants: &[(12, "fern"), (2, "red_mushroom")],
            ..NONE
        },
        "birch_forest" => Recipe {
            clear: true,
            trees: &[(6, 65, Birch)],
            plants: grass,
            ..NONE
        },
        "old_growth_birch_forest" => Recipe {
            clear: true,
            trees: &[(7, 65, TallBirch)],
            plants: grass,
            ..NONE
        },
        "dark_forest" => Recipe {
            ground: "grass_block",
            clear: true,
            trees: &[(6, 80, DarkOak)],
            plants: &[(3, "brown_mushroom"), (2, "red_mushroom")],
            ..NONE
        },
        "forest" => Recipe {
            trees: &[(7, 55, Oak), (11, 35, Birch)],
            plants: grass,
            ..NONE
        },
        "flower_forest" => Recipe {
            trees: &[(9, 45, Oak), (13, 40, Birch)],
            plants: &[
                (5, "poppy"),
                (5, "dandelion"),
                (4, "allium"),
                (4, "azure_bluet"),
                (4, "oxeye_daisy"),
                (4, "cornflower"),
                (4, "red_tulip"),
                (3, "lily_of_the_valley"),
                (8, "short_grass"),
            ],
            ..NONE
        },
        "sunflower_plains" => Recipe {
            ground: "grass_block",
            clear: true,
            plants: &[(9, "sunflower"), (20, "short_grass")],
            ..NONE
        },
        "plains" => Recipe {
            ground: "grass_block",
            clear: true,
            plants: &[(25, "short_grass"), (1, "dandelion")],
            ..NONE
        },
        "meadow" => Recipe {
            ground: "grass_block",
            clear: true,
            plants: &[
                (25, "short_grass"),
                (5, "dandelion"),
                (5, "cornflower"),
                (5, "oxeye_daisy"),
                (4, "poppy"),
                (3, "allium"),
            ],
            ..NONE
        },
        "jungle" => Recipe {
            clear: true,
            trees: &[(8, 70, Jungle), (5, 25, Oak)],
            plants: &[(30, "fern"), (10, "short_grass"), (1, "melon")],
            ..NONE
        },
        "sparse_jungle" => Recipe {
            trees: &[(19, 50, Jungle)],
            plants: &[(20, "short_grass"), (6, "fern")],
            ..NONE
        },
        "bamboo_jungle" => Recipe {
            ground: "grass_block",
            other: "podzol",
            clear: true,
            trees: &[(2, 45, Bamboo), (13, 45, Jungle)],
            plants: &[(10, "fern")],
            ..NONE
        },
        "savanna" | "savanna_plateau" => Recipe {
            clear: true,
            trees: &[(17, 45, Acacia)],
            plants: &[(35, "short_grass")],
            ..NONE
        },
        "windswept_savanna" => Recipe {
            other: "coarse_dirt",
            clear: true,
            trees: &[(15, 40, Acacia)],
            plants: &[(20, "short_grass")],
            ..NONE
        },
        "swamp" => Recipe {
            ground: "grass_block",
            other: "mud",
            clear: true,
            trees: &[(10, 55, SwampOak)],
            plants: &[
                (15, "short_grass"),
                (2, "blue_orchid"),
                (2, "brown_mushroom"),
            ],
            ..NONE
        },
        "mangrove_swamp" => Recipe {
            ground: "mud",
            clear: true,
            trees: &[(7, 65, Mangrove)],
            plants: &[(8, "moss_carpet")],
            ..NONE
        },
        "dappled_forest" => Recipe {
            clear: true,
            trees: &[(8, 65, Poplar)],
            plants: &[(20, "short_grass"), (4, "red_shrub"), (3, "brown_mushroom")],
            ..NONE
        },
        _ => return None,
    })
}

/// Sea biomes with something of their own on the floor or on the water.
#[derive(Clone, Copy, PartialEq)]
enum Sea {
    Coral,
    Grass,
    Kelp,
    Floes,
    Frozen,
}

fn sea(biome: &str) -> Option<Sea> {
    Some(match biome {
        "warm_ocean" => Sea::Coral,
        "lukewarm_ocean" | "deep_lukewarm_ocean" => Sea::Grass,
        "ocean" | "deep_ocean" | "cold_ocean" | "deep_cold_ocean" => Sea::Kelp,
        "frozen_ocean" | "deep_frozen_ocean" => Sea::Floes,
        "frozen_river" => Sea::Frozen,
        _ => return None,
    })
}

fn name_at(ed: &WorldEditor, x: i32, y: i32, z: i32) -> Option<String> {
    ed.get_block_absolute(x, y, z)
        .and_then(|b| b.try_name().map(str::to_string))
}

/// Trees and plants: what may be cleared, and what a natural column may carry.
fn vegetation(n: &str) -> bool {
    [
        "_log",
        "_leaves",
        "_wood",
        "grass",
        "fern",
        "bush",
        "mushroom",
        "vine",
        "petals",
        "sapling",
        "tulip",
        "daisy",
        "orchid",
        "carpet",
        "leaf_litter",
        "flower",
        "shrub",
        "azalea",
    ]
    .iter()
    .any(|e| n.contains(e))
        && n != "grass_block"
        && !n.contains("stripped")
        || matches!(
            n,
            "air"
                | "poppy"
                | "dandelion"
                | "allium"
                | "azure_bluet"
                | "lily_of_the_valley"
                | "sunflower"
                | "lilac"
                | "rose_bush"
                | "peony"
                | "snow"
                | "sugar_cane"
                | "cactus"
                | "bamboo"
                | "bee_nest"
        )
}

const NATURAL: &[&str] = &[
    "yellow_terracotta",
    "brown_terracotta",
    "red_terracotta",
    "white_terracotta",
    "light_gray_terracotta",
    "grass_block",
    "dirt",
    "coarse_dirt",
    "rooted_dirt",
    "podzol",
    "sand",
    "red_sand",
    "sandstone",
    "stone",
    "snow_block",
    "powder_snow",
    "gravel",
    "mud",
    "moss_block",
    "granite",
    "andesite",
    "diorite",
    "tuff",
    "calcite",
    "terracotta",
    "orange_terracotta",
    "packed_ice",
    "clay",
    "red_sandstone",
    "deepslate",
];

/// The height of the natural ground of a column with nothing made by people on it. What lies on
/// the terrain (a snow cover, a cliff's face) counts as ground.
fn natural(ed: &WorldEditor, x: i32, z: i32) -> Option<i32> {
    if super::in_town(x, z) {
        return None;
    }
    let is_ground = |y: i32| name_at(ed, x, y, z).is_some_and(|n| NATURAL.contains(&n.as_str()));
    let level = ed.get_ground_level(x, z);
    let mut g = (level - 12..=level).rev().find(|&y| is_ground(y))?;
    while g < level + 48 && is_ground(g + 1) {
        g += 1;
    }
    (1..=3)
        .all(|k| name_at(ed, x, g + k, z).is_none_or(|n| vegetation(&n)))
        .then_some(g)
}

/// How many blocks (x, z) lies inside the patch's ragged outline; negative outside.
fn depth(p: &Patch, x: i32, z: i32) -> f64 {
    (1.0 - ragged(x, z, p.x, p.z, p.r)) * f64::from(p.r)
}

/// Whether this column takes part: clumps of it thin out over some 30 blocks at the edge.
fn inside(p: &Patch, x: i32, z: i32) -> bool {
    let jitter = (hash(x, 0, z, 30) % 9) as f64 - 4.0;
    depth(p, x, z) + 18.0 * noise(f64::from(x), f64::from(z), 8.0, 8130) + jitter > 8.0
}

fn band(y: i32) -> &'static str {
    const BANDS: [&str; 16] = [
        "terracotta",
        "terracotta",
        "orange_terracotta",
        "terracotta",
        "yellow_terracotta",
        "terracotta",
        "brown_terracotta",
        "terracotta",
        "red_terracotta",
        "red_terracotta",
        "terracotta",
        "white_terracotta",
        "light_gray_terracotta",
        "terracotta",
        "orange_terracotta",
        "orange_terracotta",
    ];
    BANDS[y.rem_euclid(16) as usize]
}

/// Where the old trees and plants go: mixed at the size of a crown, so that old and new trees
/// stand side by side along the edge.
fn cleared(p: &Patch, x: i32, z: i32) -> bool {
    depth(p, x, z) + 20.0 * noise(f64::from(x), f64::from(z), 13.0, 8131) > 8.0
}

/// The tallest the old trees get above their ground.
const TALL: i32 = 80;

/// Lowest and highest log of every column that keeps its trunk (by the outline alone, so that
/// every piece says the same).
fn trunks(ed: &mut WorldEditor, p: &Patch, area: Rect) -> HashMap<(i32, i32), (i32, i32)> {
    let mut kept = HashMap::new();
    for x in area.0..=area.1 {
        for z in area.2..=area.3 {
            if cleared(p, x, z) {
                continue;
            }
            let Some(g) = natural(ed, x, z) else { continue };
            for y in g + 1..=g + TALL {
                if name_at(ed, x, y, z).is_some_and(|n| n.ends_with("_log")) {
                    kept.entry((x, z)).or_insert((y, y)).1 = y;
                }
            }
        }
    }
    kept
}

/// Takes the old trees and plants of a column away, whole trees only: the trunk goes where the
/// column is cleared, and a leaf goes when no trunk that stays is within 6 blocks of it.
fn clear_column(
    ed: &mut WorldEditor,
    p: &Patch,
    kept: &HashMap<(i32, i32), (i32, i32)>,
    x: i32,
    z: i32,
) {
    if super::in_town(x, z) {
        return;
    }
    let own = cleared(p, x, z);
    // A column whose top is no natural block still loses its old leaves.
    let g = natural(ed, x, z).unwrap_or_else(|| ed.get_ground_level(x, z));
    for y in g + 1..=g + TALL {
        let Some(b) = ed.get_block_absolute(x, y, z) else {
            continue;
        };
        let Some(n) = b.try_name() else { continue };
        if b == AIR || !vegetation(n) {
            continue;
        }
        let gone = if n.ends_with("_leaves") {
            !(-6..=6).any(|dx| {
                (-6..=6).any(|dz| {
                    kept.get(&(x + dx, z + dz))
                        .is_some_and(|&(lo, hi)| y >= lo - 2 && y <= hi + 6)
                })
            })
        } else {
            own
        };
        if gone {
            ed.set_block_absolute(AIR, x, y, z, Some(&[b]), None);
        }
    }
}

/// Puts a block of a tree or rock: into air, plants or water, never into something built.
fn put(
    ed: &mut WorldEditor,
    rect: Rect,
    (x, y, z): (i32, i32, i32),
    name: &str,
    props: &[(&str, &str)],
) {
    if x < rect.0 || x > rect.1 || z < rect.2 || z > rect.3 {
        return;
    }
    let free = name_at(ed, x, y, z).is_none_or(|n| vegetation(&n) || n == "water");
    if free {
        match ed.get_block_absolute(x, y, z) {
            None => set(ed, name, props, (x, y, z), &[]),
            Some(b) => set(ed, name, props, (x, y, z), &[b]),
        }
    }
}

/// A round layer of a crown.
fn disc(ed: &mut WorldEditor, rect: Rect, (x, y, z): (i32, i32, i32), r: f64, leaves: &str) {
    let n = r.ceil() as i32;
    for dx in -n..=n {
        for dz in -n..=n {
            let d = f64::from(dx * dx + dz * dz).sqrt();
            if d <= r && (d < r - 0.8 || hash(x + dx, y, z + dz, 31) % 100 < 70) {
                put(
                    ed,
                    rect,
                    (x + dx, y, z + dz),
                    leaves,
                    &[("persistent", "true")],
                );
            }
        }
    }
}

fn trunk(
    ed: &mut WorldEditor,
    rect: Rect,
    (x, y, z): (i32, i32, i32),
    height: i32,
    log: &str,
    wide: bool,
) {
    for k in 0..height {
        for (dx, dz) in if wide {
            &[(0, 0), (1, 0), (0, 1), (1, 1)][..]
        } else {
            &[(0, 0)][..]
        } {
            put(ed, rect, (x + dx, y + k, z + dz), log, &[]);
        }
    }
}

/// One tree or rock form on the ground at `g`.
fn grow(ed: &mut WorldEditor, rect: Rect, tree: Tree, (x, g, z): (i32, i32, i32), h: u32) {
    let y = g + 1;
    let v = |n: u32, salt: u32| ((h >> salt) % n) as i32;
    let crown = |ed: &mut WorldEditor, top: i32, layers: &[(i32, f64)], leaves: &str| {
        for &(dy, r) in layers {
            disc(ed, rect, (x, top + dy, z), r, leaves);
        }
    };
    match tree {
        Tree::Cherry => {
            let t = 4 + v(3, 3);
            crown(
                ed,
                y + t,
                &[(-1, 2.6), (0, 4.4), (1, 3.8), (2, 2.2)],
                "cherry_leaves",
            );
            trunk(ed, rect, (x, y, z), t + 1, "cherry_log", false);
            // A side branch, so no two look alike.
            let (bx, bz) = [(1, 0), (-1, 0), (0, 1), (0, -1)][v(4, 7) as usize];
            put(
                ed,
                rect,
                (x + bx, y + t - 2, z + bz),
                "cherry_log",
                &[("axis", if bx != 0 { "x" } else { "z" })],
            );
            put(
                ed,
                rect,
                (x + 2 * bx, y + t - 1, z + 2 * bz),
                "cherry_log",
                &[],
            );
            for dx in -5..=5 {
                for dz in -5..=5 {
                    let (px, pz) = (x + dx, z + dz);
                    if dx * dx + dz * dz > 26
                        || hash(px, 4, pz, 40) % 100 >= 65
                        || px < rect.0
                        || px > rect.1
                        || pz < rect.2
                        || pz > rect.3
                    {
                        continue;
                    }
                    let Some(at) = natural(ed, px, pz) else {
                        continue;
                    };
                    if name_at(ed, px, at, pz).as_deref() == Some("grass_block") {
                        petals(ed, px, at + 1, pz);
                    }
                }
            }
        }
        Tree::Spruce => {
            let t = 7 + v(5, 3);
            trunk(ed, rect, (x, y, z), t, "spruce_log", false);
            for k in 2..t {
                disc(
                    ed,
                    rect,
                    (x, y + k, z),
                    if (t - k) % 2 == 0 {
                        2.6_f64.min(f64::from(t - k) * 0.6)
                    } else {
                        1.2
                    },
                    "spruce_leaves",
                );
            }
            crown(ed, y + t, &[(0, 1.0), (1, 0.3)], "spruce_leaves");
        }
        Tree::GiantSpruce | Tree::GiantPine => {
            let pine = matches!(tree, Tree::GiantPine);
            let t = 17 + v(8, 3);
            trunk(ed, rect, (x, y, z), t, "spruce_log", true);
            let from = if pine { t - 6 } else { 6 };
            for k in from..=t {
                let taper = f64::from(t - k) / f64::from(t - from);
                disc(
                    ed,
                    rect,
                    (x, y + k, z),
                    1.3 + if (t - k) % 2 == 0 {
                        3.0 * taper
                    } else {
                        1.2 * taper
                    },
                    "spruce_leaves",
                );
            }
            put(
                ed,
                rect,
                (x, y + t + 1, z),
                "spruce_leaves",
                &[("persistent", "true")],
            );
        }
        Tree::Birch | Tree::TallBirch => {
            let t = if matches!(tree, Tree::TallBirch) {
                9 + v(5, 3)
            } else {
                5 + v(3, 3)
            };
            trunk(ed, rect, (x, y, z), t, "birch_log", false);
            crown(
                ed,
                y + t,
                &[(-3, 2.2), (-2, 2.2), (-1, 1.3), (0, 1.0)],
                "birch_leaves",
            );
        }
        Tree::Oak | Tree::SwampOak => {
            let swamp = matches!(tree, Tree::SwampOak);
            let t = 4 + v(3, 3);
            trunk(ed, rect, (x, y, z), t, "oak_log", false);
            crown(
                ed,
                y + t,
                &[
                    (-2, if swamp { 3.4 } else { 2.4 }),
                    (-1, if swamp { 3.4 } else { 2.4 }),
                    (0, 1.5),
                    (1, 1.0),
                ],
                "oak_leaves",
            );
            if swamp {
                for (side, dx, dz) in [
                    ("west", 4, 0),
                    ("east", -4, 0),
                    ("north", 0, 4),
                    ("south", 0, -4),
                ] {
                    for k in 0..1 + v(4, 9) {
                        put(
                            ed,
                            rect,
                            (x + dx, y + t - 2 - k, z + dz),
                            "vine",
                            &[(side, "true")],
                        );
                    }
                }
            }
        }
        Tree::DarkOak => {
            let t = 6 + v(3, 3);
            trunk(ed, rect, (x, y, z), t, "dark_oak_log", true);
            crown(
                ed,
                y + t,
                &[(-1, 3.6), (0, 4.2), (1, 3.0), (2, 1.4)],
                "dark_oak_leaves",
            );
        }
        Tree::Jungle => {
            let t = 9 + v(10, 3);
            trunk(ed, rect, (x, y, z), t, "jungle_log", false);
            crown(ed, y + t, &[(-1, 3.8), (0, 3.0), (1, 1.6)], "jungle_leaves");
            crown(ed, y + t / 2, &[(0, 1.8)], "jungle_leaves");
        }
        Tree::Bamboo => {
            let t = 7 + v(8, 3);
            for k in 0..t {
                let leaves = if k >= t - 2 {
                    "large"
                } else if k >= t - 4 {
                    "small"
                } else {
                    "none"
                };
                put(
                    ed,
                    rect,
                    (x, y + k, z),
                    "bamboo",
                    &[("leaves", leaves), ("age", "1"), ("stage", "0")],
                );
            }
        }
        Tree::Acacia => {
            let t = 4 + v(2, 3);
            let (bx, bz) = [(1, 0), (-1, 0), (0, 1), (0, -1)][v(4, 7) as usize];
            trunk(ed, rect, (x, y, z), t, "acacia_log", false);
            for k in 1..=2 {
                put(
                    ed,
                    rect,
                    (x + bx * k, y + t + k - 1, z + bz * k),
                    "acacia_log",
                    &[],
                );
            }
            let (tx, tz) = (x + bx * 2, z + bz * 2);
            disc(ed, rect, (tx, y + t + 2, tz), 3.4, "acacia_leaves");
            disc(ed, rect, (tx, y + t + 3, tz), 2.0, "acacia_leaves");
        }
        Tree::Mangrove => {
            let t = 6 + v(4, 3);
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                put(ed, rect, (x + dx * 2, y, z + dz * 2), "mangrove_roots", &[]);
                put(ed, rect, (x + dx, y + 1, z + dz), "mangrove_roots", &[]);
            }
            for k in 2..t {
                put(ed, rect, (x, y + k, z), "mangrove_log", &[]);
            }
            put(ed, rect, (x, y, z), "mangrove_roots", &[]);
            put(ed, rect, (x, y + 1, z), "mangrove_roots", &[]);
            crown(
                ed,
                y + t,
                &[(-1, 2.6), (0, 3.0), (1, 1.6)],
                "mangrove_leaves",
            );
        }
        Tree::Poplar => {
            let t = 8 + v(5, 3);
            let leaves = [
                "orange_poplar_leaves",
                "orange_poplar_leaves",
                "red_poplar_leaves",
                "red_poplar_leaves",
                "yellow_poplar_leaves",
            ][v(5, 7) as usize];
            trunk(ed, rect, (x, y, z), t, "poplar_log", false);
            for k in 3..=t + 1 {
                let r = if k == t + 1 {
                    0.3
                } else if k > t - 2 || k == 3 {
                    1.3
                } else {
                    2.2
                };
                disc(ed, rect, (x, y + k, z), r, leaves);
            }
        }
        Tree::Cactus => {
            // A cactus breaks beside a block: only where the ground round it is level or lower.
            if [(1, 0), (-1, 0), (0, 1), (0, -1)]
                .iter()
                .all(|(dx, dz)| ed.get_ground_level(x + dx, z + dz) <= g)
            {
                for k in 0..1 + v(3, 3) {
                    put(ed, rect, (x, y + k, z), "cactus", &[]);
                }
            }
        }
        Tree::MossyBoulder => {
            let r = 1.2 + f64::from(v(3, 3)) * 0.6;
            let n = r.ceil() as i32;
            for dx in -n..=n {
                for dy in -1..=n {
                    for dz in -n..=n {
                        if f64::from(dx * dx + 2 * dy * dy + dz * dz) <= r * r {
                            put(
                                ed,
                                rect,
                                (x + dx, g + dy + 1, z + dz),
                                "mossy_cobblestone",
                                &[],
                            );
                        }
                    }
                }
            }
        }
    }
}

fn petals(ed: &mut WorldEditor, x: i32, y: i32, z: i32) {
    let amount = ["1", "2", "3", "4"][(hash(x, 1, z, 33) % 4) as usize];
    let facing = ["north", "east", "south", "west"][(hash(x, 2, z, 34) % 4) as usize];
    if name_at(ed, x, y, z).is_none_or(|n| n == "air" || n == "short_grass") {
        match ed.get_block_absolute(x, y, z) {
            Some(b) => set(
                ed,
                "pink_petals",
                &[("flower_amount", amount), ("facing", facing)],
                (x, y, z),
                &[b],
            ),
            None => set(
                ed,
                "pink_petals",
                &[("flower_amount", amount), ("facing", facing)],
                (x, y, z),
                &[],
            ),
        }
    }
}

/// Mesa country: level bands by height on every slope and cut face (one height, one colour), red
/// sand only where the ground is flat. The shape of the land stays.
fn badlands(ed: &mut WorldEditor, p: &Patch, area: Rect) {
    for x in area.0..=area.1 {
        for z in area.2..=area.3 {
            if !inside(p, x, z) {
                continue;
            }
            let Some(g) = natural(ed, x, z) else { continue };
            let level = ed.get_ground_level(x, z);
            let flat = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                .iter()
                .all(|(dx, dz)| ed.get_ground_level(x + dx, z + dz) == level);
            for y in g - 14..=g {
                let name = if y == g && flat { "red_sand" } else { band(y) };
                if let Some(b) = ed
                    .get_block_absolute(x, y, z)
                    .filter(|b| b.try_name().is_some_and(|n| NATURAL.contains(&n)))
                {
                    set(ed, name, &[], (x, y, z), &[b]);
                }
            }
        }
    }
}

fn ground_column(ed: &mut WorldEditor, _p: &Patch, r: &Recipe, x: i32, z: i32) {
    let Some(g) = natural(ed, x, z) else { return };
    let other = !r.other.is_empty() && noise(f64::from(x), f64::from(z), 9.0, 8120) > 0.28;
    let top = if other { r.other } else { r.ground };
    let lay = |ed: &mut WorldEditor, y: i32, name: &str| {
        if let Some(b) = ed
            .get_block_absolute(x, y, z)
            .filter(|b| b.try_name().is_some_and(|n| NATURAL.contains(&n)))
        {
            set(ed, name, &[], (x, y, z), &[b]);
        }
    };
    if !top.is_empty() {
        lay(ed, g, top);
        if top == "snow_block" || top == "packed_ice" {
            lay(ed, g - 1, top);
        }
    }
    let above = name_at(ed, x, g + 1, z);
    if above.is_none_or(|n| n == "air") {
        let roll = (hash(x, 0, z, 32) % 100) as u32;
        let mut sum = 0;
        let plant = r.plants.iter().find(|(share, _)| {
            sum += share;
            roll < sum
        });
        let under = name_at(ed, x, g, z).unwrap_or_default();
        let under = under.as_str();
        let soil = matches!(
            under,
            "grass_block" | "dirt" | "coarse_dirt" | "podzol" | "moss_block" | "mud"
        );
        let dry = matches!(
            under,
            "sand" | "red_sand" | "terracotta" | "coarse_dirt" | "orange_terracotta"
        );
        match plant.map(|p| p.1) {
            Some(n @ ("dead_bush" | "short_dry_grass")) if dry => {
                set(ed, n, &[], (x, g + 1, z), &[AIR])
            }
            Some("pink_petals") if soil => petals(ed, x, g + 1, z),
            Some("sunflower") if soil => {
                set(ed, "sunflower", &[("half", "lower")], (x, g + 1, z), &[AIR]);
                set(ed, "sunflower", &[("half", "upper")], (x, g + 2, z), &[AIR]);
            }
            Some(
                n
                @ ("dead_bush" | "short_dry_grass" | "melon" | "moss_carpet" | "sweet_berry_bush"),
            ) if soil => set(ed, n, &[], (x, g + 1, z), &[AIR]),
            Some(n) if soil && !matches!(n, "dead_bush" | "short_dry_grass") => {
                set(ed, n, &[], (x, g + 1, z), &[AIR])
            }
            _ if r.snow => set(ed, "snow", &[("layers", "1")], (x, g + 1, z), &[AIR]),
            _ => {}
        }
    }
}

fn sea_column(ed: &mut WorldEditor, kind: Sea, x: i32, z: i32) {
    let floor = ed.get_ground_level(x, z);
    if name_at(ed, x, floor + 1, z).as_deref() != Some("water") {
        return;
    }
    let mut top = floor + 1;
    while top < floor + 80 && name_at(ed, x, top + 1, z).as_deref() == Some("water") {
        top += 1;
    }
    let depth = top - floor;
    let h = hash(x, 0, z, 35) % 100;
    let wet = |ed: &mut WorldEditor, y: i32, name: &str, props: &[(&str, &str)]| {
        set(ed, name, props, (x, y, z), &[WATER]);
    };
    match kind {
        Sea::Frozen => wet(ed, top, "ice", &[]),
        Sea::Floes => {
            if noise(f64::from(x), f64::from(z), 17.0, 8121) > 0.3 {
                wet(ed, top, "ice", &[]);
            }
        }
        _ if depth < 3 => {}
        Sea::Coral => {
            const CORALS: [&str; 5] = ["tube", "brain", "bubble", "fire", "horn"];
            let reef = noise(f64::from(x), f64::from(z), 12.0, 8123);
            let c =
                CORALS[((noise(f64::from(x), f64::from(z), 7.0, 8124) + 1.0) * 12.0) as usize % 5];
            if reef > 0.15 && depth < 30 {
                let up = ((reef - 0.15) * 7.0) as i32 + i32::from(h < 30);
                for y in floor + 1..=(floor + up).min(top - 2) {
                    wet(ed, y, &format!("{c}_coral_block"), &[]);
                }
                let head = (floor + up).min(top - 2) + 1;
                if h < 55 {
                    wet(ed, head, &format!("{c}_coral"), &[("waterlogged", "true")]);
                } else if h < 70 {
                    wet(
                        ed,
                        head,
                        &format!("{c}_coral_fan"),
                        &[("waterlogged", "true")],
                    );
                } else if h < 78 {
                    wet(
                        ed,
                        head,
                        "sea_pickle",
                        &[("pickles", "3"), ("waterlogged", "true")],
                    );
                }
            } else if h < 14 {
                wet(ed, floor + 1, "seagrass", &[]);
            }
        }
        Sea::Grass if h < 30 => wet(ed, floor + 1, "seagrass", &[]),
        Sea::Kelp if h < 10 => wet(ed, floor + 1, "seagrass", &[]),
        Sea::Kelp if h < 18 && noise(f64::from(x), f64::from(z), 19.0, 8125) > 0.0 => {
            let length = 2 + (hash(x, 1, z, 36) % 12) as i32;
            let length = length.min(depth - 1);
            for y in floor + 1..floor + length {
                wet(ed, y, "kelp_plant", &[]);
            }
            wet(ed, floor + length, "kelp", &[("age", "20")]);
        }
        _ => {}
    }
}

/// Cherry trees among the other trees: single ones and small loose groups, a few petals below.
/// The ground and the biome stay.
pub(super) fn blossom(ed: &mut WorldEditor, groups: &[Round], rect: Rect) {
    const CROWN: i32 = 8;
    for g in groups {
        if !super::overlaps(rect, g.x, g.z, g.r + CROWN) {
            continue;
        }
        let spots: Vec<(i32, i32)> = if g.r < 6 {
            vec![(g.x, g.z)]
        } else {
            let c = |v: i32| v.div_euclid(9);
            (c(g.x - g.r)..=c(g.x + g.r))
                .flat_map(|i| (c(g.z - g.r)..=c(g.z + g.r)).map(move |j| (i, j)))
                .filter_map(|(i, j)| {
                    let h = hash(i, 7, j, 44);
                    let (x, z) = (i * 9 + (h % 9) as i32, j * 9 + ((h >> 8) % 9) as i32);
                    ((h >> 16) % 100 < 40 && ragged(x, z, g.x, g.z, g.r) < 1.0).then_some((x, z))
                })
                .collect()
        };
        for (x, z) in spots {
            let Some(at) = natural(ed, x, z) else {
                continue;
            };
            if [(4, 0), (-4, 0), (0, 4), (0, -4)]
                .iter()
                .any(|(dx, dz)| natural(ed, x + dx, z + dz).is_none())
            {
                continue;
            }
            grow(ed, rect, Tree::Cherry, (x, at, z), hash(x, 1, z, 38) as u32);
        }
    }
}

/// Builds what lies of the patches inside `rect`.
pub(super) fn build(ed: &mut WorldEditor, patches: &[Patch], rect: Rect) {
    for p in patches {
        let reach = p.r * 9 / 5;
        let area = (
            rect.0.max(p.x - reach),
            rect.1.min(p.x + reach),
            rect.2.max(p.z - reach),
            rect.3.min(p.z + reach),
        );
        // Crowns reach into a piece from beside it.
        const CROWN: i32 = 8;
        if p.x + reach + CROWN < rect.0
            || p.x - reach - CROWN > rect.1
            || p.z + reach + CROWN < rect.2
            || p.z - reach - CROWN > rect.3
        {
            continue;
        }
        if let Some(kind) = sea(&p.biome) {
            for x in area.0..=area.1 {
                for z in area.2..=area.3 {
                    if inside(p, x, z) {
                        sea_column(ed, kind, x, z);
                    }
                }
            }
            continue;
        }
        let Some(r) = recipe(&p.biome) else { continue };
        if p.biome.ends_with("badlands") {
            badlands(ed, p, area);
        }
        if r.clear {
            let kept = trunks(ed, p, (area.0 - 17, area.1 + 17, area.2 - 17, area.3 + 17));
            for x in (area.0 - 10).max(rect.0)..=(area.1 + 10).min(rect.1) {
                for z in (area.2 - 10).max(rect.2)..=(area.3 + 10).min(rect.3) {
                    clear_column(ed, p, &kept, x, z);
                }
            }
        }
        for x in area.0..=area.1 {
            for z in area.2..=area.3 {
                if inside(p, x, z) {
                    ground_column(ed, p, &r, x, z);
                }
            }
        }
        for (k, &(cell, share, tree)) in r.trees.iter().enumerate() {
            let c = |v: i32| v.div_euclid(cell);
            for i in c((rect.0 - CROWN).max(p.x - reach))..=c((rect.1 + CROWN).min(p.x + reach)) {
                for j in c((rect.2 - CROWN).max(p.z - reach))..=c((rect.3 + CROWN).min(p.z + reach))
                {
                    let h = hash(i, k as i32, j, 37);
                    let (x, z) = (
                        i * cell + (h % cell as u64) as i32,
                        j * cell + ((h >> 8) % cell as u64) as i32,
                    );
                    if (h >> 16) % 100 >= u64::from(share) || !inside(p, x, z) {
                        continue;
                    }
                    // Room round the foot: no tree leans on a road or a wall.
                    let Some(g) = natural(ed, x, z) else { continue };
                    if [(4, 0), (-4, 0), (0, 4), (0, -4)]
                        .iter()
                        .any(|(dx, dz)| natural(ed, x + dx, z + dz).is_none())
                    {
                        continue;
                    }
                    grow(ed, rect, tree, (x, g, z), hash(x, 1, z, 38) as u32);
                }
            }
        }
    }
}
