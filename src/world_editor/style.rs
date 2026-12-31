//! World styles, applied to each finished region just before it is written: the ruins of
//! a post-apocalyptic world and the snow and ice of a winter one. They work on the final
//! blocks, so they reach everything placed before, trees, roofs and landmarks alike.
use std::sync::{Arc, OnceLock};

use fastnbt::Value;

use super::common::{min_y, world_max_y, ChunkToModify, SectionToModify, WorldColumnBitVec};
use super::WorldEditor;
use crate::block_definitions::{
    create_stair_with_properties, intern_props, Block, BlockWithProperties, StairFacing,
    StairShape, AIR, ANDESITE, ANDESITE_SLAB, BIRCH_LEAVES, BLACK_CONCRETE, BRICK, BRICK_SLAB,
    BROWN_CONCRETE, BROWN_TERRACOTTA, CALCITE, COARSE_DIRT, COBBLED_DEEPSLATE,
    COBBLED_DEEPSLATE_SLAB, COBBLESTONE, COBBLESTONE_SLAB, COBBLESTONE_STAIRS, COBBLESTONE_WALL,
    COBWEB, CRACKED_DEEPSLATE_BRICKS, CRACKED_DEEPSLATE_TILES, CRACKED_NETHER_BRICKS,
    CRACKED_POLISHED_BLACKSTONE_BRICKS, CRACKED_STONE_BRICKS, CYAN_TERRACOTTA, DEAD_BUSH,
    DEEPSLATE_BRICKS, DEEPSLATE_TILES, DIORITE, DIRT, DIRT_PATH, FARMLAND, FIRE, GRANITE, GRASS,
    GRASS_BLOCK, GRAVEL, GRAY_CONCRETE, GRAY_CONCRETE_POWDER, GRAY_CONCRETE_SLAB, GRAY_TERRACOTTA,
    ICE, LIGHT_GRAY_CONCRETE, LIGHT_GRAY_CONCRETE_POWDER, LIGHT_GRAY_CONCRETE_SLAB,
    MOSSY_COBBLESTONE, MOSSY_COBBLESTONE_SLAB, MOSSY_COBBLESTONE_STAIRS, MOSSY_COBBLESTONE_WALL,
    MOSSY_STONE_BRICKS, MOSSY_STONE_BRICK_SLAB, MOSSY_STONE_BRICK_STAIRS, MOSSY_STONE_BRICK_WALL,
    MOSS_BLOCK, MOSS_CARPET, MUD, NETHERRACK, NETHER_BRICK, OAK_LEAVES, OAK_LOG, OAK_PLANKS,
    ORANGE_TERRACOTTA, PODZOL, POLISHED_ANDESITE, POLISHED_ANDESITE_SLAB,
    POLISHED_BLACKSTONE_BRICKS, QUARTZ_BLOCK, RED_TERRACOTTA, SANDSTONE, SMOOTH_QUARTZ,
    SMOOTH_QUARTZ_SLAB, SMOOTH_QUARTZ_STAIRS, SMOOTH_SANDSTONE, SMOOTH_STONE, SMOOTH_STONE_SLAB,
    SNOWY_GRASS_BLOCK, SNOWY_PODZOL, SNOW_BLOCK, SNOW_LAYERS, SPRUCE_PLANKS, STONE, STONE_BRICKS,
    STONE_BRICK_SLAB, STONE_BRICK_STAIRS, STONE_BRICK_WALL, STONE_STAIRS, TALL_GRASS_BOTTOM,
    TALL_GRASS_TOP, TERRACOTTA, TINTED_GLASS, TUFF, VINES, WATER, WHITE_CONCRETE,
    WHITE_CONCRETE_SLAB, WHITE_TERRACOTTA, YELLOW_CONCRETE, YELLOW_CONCRETE_SLAB,
};
use crate::coordinate_system::cartesian::XZPoint;
use crate::element_processing::surfaces::{fit_slabs, road_slab, road_surface, stairs_of};
use crate::floodfill_cache::{BuildingIds, CoordinateBitmap, SealedSurfaceBitmap};
use crate::ground::Ground;
use crate::ground_generation::patch_noise;
use crate::land_cover::{coord_hash, LC_WATER};
use fnv::FnvHashMap;
use rayon::prelude::*;

mod decay;
pub(crate) use decay::print_profile;

const SALT_RUST: u32 = 0x5255_5354;
const SALT_JAG: u32 = 0x4A41_4747;
const SALT_HOLE: u32 = 0x484F_4C45;
const SALT_RUBBLE: u32 = 0x5242_4C45;
const SALT_DEPTH: u32 = 0x534E_4F57;
const SALT_PLOW: u32 = 0x504C_4F57;
const SALT_ICE: u32 = 0x4943_4521;
const SALT_VINE: u32 = 0x5649_4E45;
const SALT_MOSS: u32 = 0x4D4F_5353;
const SALT_ROOF: u32 = 0x524F_4F46;
const SALT_DECAY: u32 = 0x4445_4359;
const SALT_BREAK: u32 = 0x4252_4B31;
const SALT_FLOORS: u32 = 0x464C_5253;
const SALT_ROOF_HOLE: u32 = 0x5248_4F4C;
const SALT_GROWTH: u32 = 0x4752_4F57;

/// Share of street-facing wall that vines climb.
const VINE_SHARE: f64 = 0.45;
/// The highest a patch of vines climbs, in blocks.
const VINE_REACH: f64 = 34.0;

/// Share of slab and stair roofs, which snow cannot rest on, that turn white instead.
const WHITE_ROOF_SHARE: f64 = 0.85;

/// How far into the street a ruin's rubble spreads, in blocks.
const RUBBLE_REACH: i32 = 3;
/// One rubble pile in this many burns: netherrack with a fire on it that never goes out.
/// Rare, since these ruins have stood empty for a long time.
const FIRE_ODDS: u64 = 500;
/// How high moss creeps up a ruin's walls.
const MOSS_REACH: i32 = 9;
/// As far as a building's corner is looked for: past this it is one building no more.
const CORNER_WALK: u32 = 512;
/// From this height a building stays a landmark of the skyline, however far gone.
const TOWER_HEIGHT: i32 = 40;
/// The least of a tower's height left standing.
const TOWER_SHARE: f64 = 0.6;
/// One open-air cell in a ruin in this many has a tree growing in it.
const RUIN_TREE_ODDS: u64 = 170;
/// One chunk with a clear stretch of road in this many has a wrecked car on it.
const WRECK_ODDS: u64 = 5;
/// Lamps stand on short posts, so lights are looked for this far above the ground.
const LAMP_REACH: i32 = 12;

/// Which styles a run applies, and what they need from the generation.
pub(crate) struct WorldStyle<'a> {
    pub winter: bool,
    pub ruins: bool,
    /// The milder decay: most buildings stand, overgrown and weathered (ruins win if both).
    pub decay: bool,
    /// `decay` plus small holes, street rubble and growth patches (implies `decay`).
    pub decay2: bool,
    /// Land made clean beside this run, as world block boxes `[min_x, min_z, max_x, max_z]`:
    /// the decay fades out toward them.
    pub clean: &'a [[i32; 4]],
    /// Building footprints, which the ruins break open and pile rubble around.
    pub footprints: Option<&'a CoordinateBitmap>,
    /// The element each footprint cell belongs to, so a building decays alike in every piece.
    pub ids: Option<&'a BuildingIds>,
    /// Mapped wall columns on the outlines omitted from the filled interiors.
    pub ruin_outlines: Option<&'a CoordinateBitmap>,
    /// A ground marking snow leaves bare: the blueprint's building outline.
    pub bare: Option<Block>,
}

impl WorldStyle<'_> {
    pub(crate) fn is_active(&self) -> bool {
        self.winter || self.ruins || self.decay
    }

    /// Whether buildings are broken open: ruins or decay.
    fn breaks_buildings(&self) -> bool {
        self.ruins || self.decay
    }
}

/// What a block is to the styles, looked up once per block id.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Air,
    Water,
    /// Snow already, or ice, which drops any layer laid on it.
    Snowy,
    /// Small plants: snow buries them.
    Plant,
    /// Plants two blocks tall, whose upper half stands on a lower half of the same name.
    TallPlant,
    Leaves,
    Glass,
    Light,
    /// Panes, fences, rails, torches and the like: nothing settles on them.
    Thin,
    /// Stairs and slabs: snow settles on them, but swapping them for a cube would change
    /// their shape.
    Shaped,
    Solid,
}

fn kind(block: Block) -> Kind {
    static TABLE: OnceLock<Vec<Kind>> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        (0..=u16::MAX)
            .map(|id| {
                Block::from_raw_id(id)
                    .try_name()
                    .map_or(Kind::Solid, kind_of)
            })
            .collect()
    });
    table[usize::from(block.id())]
}

const SMALL_PLANTS: [&str; 32] = [
    "short_grass",
    "grass",
    "fern",
    "dead_bush",
    "bush",
    "firefly_bush",
    "short_dry_grass",
    "sweet_berry_bush",
    "wheat",
    "carrots",
    "potatoes",
    "beetroots",
    "dandelion",
    "poppy",
    "blue_orchid",
    "allium",
    "azure_bluet",
    "red_tulip",
    "orange_tulip",
    "white_tulip",
    "pink_tulip",
    "oxeye_daisy",
    "cornflower",
    "lily_of_the_valley",
    "pink_petals",
    "wildflowers",
    "leaf_litter",
    "torchflower",
    "open_eyeblossom",
    "closed_eyeblossom",
    "brown_mushroom",
    "red_mushroom",
];

const TALL_PLANTS: [&str; 8] = [
    "tall_grass",
    "large_fern",
    "sunflower",
    "lilac",
    "rose_bush",
    "peony",
    "tall_dry_grass",
    "pitcher_plant",
];

const LIGHTS: [&str; 8] = [
    "fire",
    "soul_fire",
    "glowstone",
    "sea_lantern",
    "shroomlight",
    "redstone_lamp",
    "jack_o_lantern",
    "end_rod",
];

/// Parts of names that mark a block nothing can settle on.
const THIN: [&str; 50] = [
    "fence",
    "_wall",
    "door",
    "sign",
    "banner",
    "button",
    "lever",
    "rail",
    "carpet",
    "pressure_plate",
    "ladder",
    "vine",
    "chain",
    "bars",
    "_head",
    "skull",
    "potted",
    "flower_pot",
    "bell",
    "anvil",
    "_bed",
    "chest",
    "cake",
    "campfire",
    "hopper",
    "cauldron",
    "grindstone",
    "lectern",
    "scaffolding",
    "cobweb",
    "lily_pad",
    "kelp",
    "seagrass",
    "coral",
    "pickle",
    "lichen",
    "bamboo",
    "sugar_cane",
    "cactus",
    "dripstone",
    "dripleaf",
    "azalea",
    "amethyst_bud",
    "amethyst_cluster",
    "sculk_vein",
    "sculk_sensor",
    "sculk_shrieker",
    "daylight_detector",
    "brewing_stand",
    "composter",
];

fn kind_of(name: &str) -> Kind {
    match name {
        "air" | "cave_air" | "void_air" | "light" | "barrier" | "structure_void" => Kind::Air,
        "water" | "bubble_column" => Kind::Water,
        "snow" | "snow_block" | "powder_snow" | "ice" | "packed_ice" | "blue_ice" => Kind::Snowy,
        _ if TALL_PLANTS.contains(&name) => Kind::TallPlant,
        _ if SMALL_PLANTS.contains(&name) || name.ends_with("_sapling") => Kind::Plant,
        _ if name.ends_with("_leaves") => Kind::Leaves,
        _ if name.contains("glass") => Kind::Glass,
        _ if LIGHTS.contains(&name)
            || name.ends_with("lantern")
            || name.ends_with("froglight")
            || name.contains("torch")
            || name.ends_with("candle") =>
        {
            Kind::Light
        }
        _ if THIN.iter().any(|part| name.contains(part)) => Kind::Thin,
        _ if name.ends_with("_stairs") || name.ends_with("_slab") => Kind::Shaped,
        _ => Kind::Solid,
    }
}

/// Parts of names that mark a block fire can catch: wood of every kind, cloth, hay.
const FLAMMABLE: [&str; 27] = [
    "oak",
    "spruce",
    "birch",
    "jungle",
    "acacia",
    "mangrove",
    "cherry",
    "bamboo",
    "planks",
    "log",
    "wood",
    "wool",
    "carpet",
    "vine",
    "hay",
    "bookshelf",
    "barrel",
    "scaffolding",
    "lectern",
    "composter",
    "beehive",
    "bee_nest",
    "target",
    "tnt",
    "coal_block",
    "moss",
    "azalea",
];

fn flammable(block: Block) -> bool {
    static TABLE: OnceLock<Vec<bool>> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        (0..=u16::MAX)
            .map(|id| {
                Block::from_raw_id(id).try_name().is_some_and(|name| {
                    matches!(kind_of(name), Kind::Plant | Kind::TallPlant | Kind::Leaves)
                        || FLAMMABLE.iter().any(|part| name.contains(part))
                })
            })
            .collect()
    });
    table[usize::from(block.id())]
}

/// What the styles read about the terrain under a region.
struct Terrain<'a> {
    ground: Option<&'a Ground>,
    origin: (i32, i32),
    overrides: &'a super::ColumnYs,
    sealed: Option<&'a SealedSurfaceBitmap>,
    sunk: Option<&'a crate::floodfill_cache::CoordinateBitmap>,
    transparent_to_snow: &'a WorldColumnBitVec,
}

impl Terrain<'_> {
    fn ground_y(&self, x: i32, z: i32) -> i32 {
        if let Some(y) = self.overrides.get(x, z) {
            return y;
        }
        self.ground.map_or(0, |g| g.level(self.point(x, z)))
            - i32::from(self.sunk.is_some_and(|m| m.contains(x, z)))
    }

    fn point(&self, x: i32, z: i32) -> XZPoint {
        XZPoint::new(x - self.origin.0, z - self.origin.1)
    }

    fn sealed(&self, x: i32, z: i32) -> bool {
        self.sealed.is_some_and(|m| m.contains(x, z))
    }

    /// Water freezes along every shore and across anything narrow, but a lake or the sea
    /// stays open beyond a ragged edge of ice.
    fn freezes(&self, x: i32, z: i32) -> bool {
        let Some(g) = self.ground else {
            return true;
        };
        let p = self.point(x, z);
        if g.cover_class(p) != LC_WATER {
            return true;
        }
        let reach = 5 + (patch_noise(x, z, 16, SALT_ICE) * 10.0) as u8;
        let d = g.water_distance(p);
        d != 0 && d <= reach
    }
}

/// An open street surface column, for levelling: its surface block and the kerb slab on it.
struct StreetCell {
    y: i32,
    block: Block,
    cap: Option<Block>,
    road: bool,
    sunk: bool,
}

fn is_street_slab(block: Block) -> bool {
    matches!(
        block,
        GRAY_CONCRETE_SLAB
            | LIGHT_GRAY_CONCRETE_SLAB
            | SMOOTH_STONE_SLAB
            | ANDESITE_SLAB
            | POLISHED_ANDESITE_SLAB
            | STONE_BRICK_SLAB
            | COBBLESTONE_SLAB
    )
}

/// The half step of a street's surface block; None for what is no street.
fn step_slab(block: Block) -> Option<Block> {
    Some(match block {
        GRAY_CONCRETE | GRAY_CONCRETE_POWDER | CYAN_TERRACOTTA => GRAY_CONCRETE_SLAB,
        WHITE_CONCRETE => WHITE_CONCRETE_SLAB,
        YELLOW_CONCRETE => YELLOW_CONCRETE_SLAB,
        LIGHT_GRAY_CONCRETE_POWDER => LIGHT_GRAY_CONCRETE_SLAB,
        SMOOTH_STONE => SMOOTH_STONE_SLAB,
        ANDESITE => ANDESITE_SLAB,
        POLISHED_ANDESITE => POLISHED_ANDESITE_SLAB,
        STONE_BRICKS => STONE_BRICK_SLAB,
        COBBLED_DEEPSLATE => COBBLED_DEEPSLATE_SLAB,
        COBBLESTONE => COBBLESTONE_SLAB,
        BRICK => BRICK_SLAB,
        _ => return None,
    })
}

impl WorldEditor<'_> {
    /// Applies the run's styles to one region. Call once per region, after its last block
    /// is placed and before it is written.
    pub(crate) fn style_region(&mut self, rx: i32, rz: i32, style: &WorldStyle) {
        self.apply_styles(rx, rz, style);
        if let Some(surface) = road_surface().block() {
            self.lay_road_surface(rx, rz, surface, style.footprints);
        }
        let regional = crate::element_processing::regional_streets::on();
        if regional {
            self.level_street_strips(rx, rz, style.footprints);
        }
        let fit = fit_slabs();
        if regional || fit {
            self.slab_street_steps(rx, rz, style.footprints, fit);
        }
    }

    /// `--regional-style`: a street is level from kerb to kerb and climbs only along its
    /// length. A walk a block off the road takes the road's level, then a strip or pit a
    /// block off and up to three wide takes the level both sides of it share. Only
    /// open street surfaces at ground level move, with the kerb stone on them.
    fn level_street_strips(&mut self, rx: i32, rz: i32, buildings: Option<&CoordinateBitmap>) {
        const WALK: i32 = 4;
        let Some(region) = self.world.regions.get(&(rx, rz)) else {
            return;
        };
        let terrain = Terrain {
            ground: self.ground.as_deref(),
            origin: (self.ground_origin_x, self.ground_origin_z),
            overrides: &self.road_surface_overrides,
            sealed: self.sealed_surface.as_deref(),
            sunk: self.sunk_streets.as_deref(),
            transparent_to_snow: &self.transparent_to_snow,
        };
        let at = |x: i32, y: i32, z: i32| self.world.get_block(x, y, z);
        let chunks: Vec<_> = region.chunks.iter().map(|c| c.0).collect();
        let found: Vec<((i32, i32), StreetCell)> = chunks
            .into_par_iter()
            .flat_map_iter(|(cx, cz)| {
                let mut cells = Vec::new();
                let (bx, bz) = (((rx << 5) + cx) << 4, ((rz << 5) + cz) << 4);
                for (x, z) in (bz..bz + 16).flat_map(|z| (bx..bx + 16).map(move |x| (x, z))) {
                    if buildings.is_some_and(|b| b.contains(x, z)) {
                        continue;
                    }
                    let g = terrain.ground_y(x, z);
                    let Some((y, block)) = (g - 4..=g + 4).rev().find_map(|y| {
                        let block = at(x, y, z)?;
                        step_slab(block).map(|_| (y, block))
                    }) else {
                        continue;
                    };
                    let cap = at(x, y + 1, z).filter(|&b| is_street_slab(b));
                    let top = y + i32::from(cap.is_some());
                    if at(x, top + 1, z).is_some() || at(x, top + 2, z).is_some() {
                        continue;
                    }
                    let road = matches!(
                        block,
                        GRAY_CONCRETE
                            | GRAY_CONCRETE_POWDER
                            | CYAN_TERRACOTTA
                            | WHITE_CONCRETE
                            | YELLOW_CONCRETE
                    );
                    let sunk = self.on_sunk_street(x, z);
                    cells.push((
                        (x, z),
                        StreetCell {
                            y,
                            block,
                            cap,
                            road,
                            sunk,
                        },
                    ));
                }
                cells
            })
            .collect();
        let mut cells: FnvHashMap<(i32, i32), StreetCell> = FnvHashMap::default();
        for (c, cell) in found {
            cells.insert(c, cell);
        }
        let was: Vec<((i32, i32), i32)> = cells.iter().map(|(&c, s)| (c, s.y)).collect();
        const SIDES: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
        // A whole walk a block off the road beside it takes the road's level.
        let door =
            |x: i32, y: i32, z: i32| at(x, y, z).is_some_and(|b| b.name().ends_with("_door"));
        let mut walks: FnvHashMap<(i32, i32), Option<i32>> = FnvHashMap::default();
        for (&(x, z), road) in cells.iter().filter(|(_, c)| c.road && !c.sunk) {
            for (dx, dz) in SIDES {
                let cell = |k: i32| cells.get(&(x + k * dx, z + k * dz));
                let Some(first) = cell(1).filter(|c| !c.road && (c.y - road.y).abs() == 1) else {
                    continue;
                };
                let same = |c: &&StreetCell| !c.road && !c.sunk && c.y == first.y;
                let run = (1..=WALK)
                    .take_while(|&k| cell(k).is_some_and(|c| same(&c)))
                    .count() as i32;
                // The walk ends here: at a wall or a garden, or back at the road's level. It
                // stays up where lowering it would bare the earth side of a garden.
                let end = (x + (run + 1) * dx, z + (run + 1) * dz);
                if cell(run + 1).is_some_and(|c| c.y != road.y)
                    || (road.y < first.y
                        && at(end.0, first.y, end.1).is_some_and(|b| {
                            matches!(b, GRASS_BLOCK | DIRT | COARSE_DIRT | PODZOL)
                        }))
                {
                    continue;
                }
                for k in 1..=run {
                    let to = walks
                        .entry((x + k * dx, z + k * dz))
                        .or_insert(Some(road.y));
                    if *to != Some(road.y) {
                        *to = None;
                    }
                }
            }
        }
        let found: Vec<((i32, i32), i32)> = walks
            .into_iter()
            .filter_map(|((x, z), y)| {
                let y = y?;
                // Raised pavement would bury the foot of a door.
                let buries =
                    y > cells[&(x, z)].y && SIDES.iter().any(|&(dx, dz)| door(x + dx, y, z + dz));
                (!buries).then_some(((x, z), y))
            })
            .collect();
        for (c, y) in found {
            if let Some(cell) = cells.get_mut(&c) {
                cell.y = y;
            }
        }
        // Strips and pits: the narrowest first, so the road beside a strip is no pit. Each cell's
        // level and whether it is sunk, on the region's own grid.
        let place = |x: i32, z: i32| {
            (x >> 9 == rx && z >> 9 == rz).then(|| ((z & 511) * 512 + (x & 511)) as usize)
        };
        let mut grid: Vec<Option<(i32, bool)>> = vec![None; 512 * 512];
        for (&(x, z), cell) in &cells {
            grid[place(x, z).expect("a cell of the region")] = Some((cell.y, cell.sunk));
        }
        for width in [1, 2, 3, 1, 2, 3, 1, 2, 3] {
            let level = |x: i32, z: i32| place(x, z).and_then(|i| grid[i]);
            let found: Vec<((i32, i32), i32)> = was
                .par_iter()
                .filter_map(|&((x, z), _)| {
                    let (y, sunk) = level(x, z)?;
                    let beside = |y: i32| {
                        SIDES
                            .iter()
                            .filter(|&&(dx, dz)| level(x + dx, z + dz).is_some_and(|n| n.0 == y))
                            .count()
                    };
                    [(1, 0), (0, 1)].iter().find_map(|&(dx, dz)| {
                        // The first cell each way at another level.
                        let side = |s: i32| {
                            (1..=width).find_map(|k| {
                                match level(x + s * k * dx, z + s * k * dz) {
                                    Some(n) if n.1 != sunk => Some(None),
                                    Some(n) if n.0 == y => None,
                                    n => Some(n.map(|n| (k, n.0))),
                                }
                            })?
                        };
                        let ((a, la), (b, lb)) = (side(-1)?, side(1)?);
                        (la == lb
                            && (la - y).abs() == 1
                            && a + b - 1 <= width
                            && beside(la) >= beside(y))
                        .then_some(((x, z), la))
                    })
                })
                .collect();
            for ((x, z), y) in found {
                if let Some(cell) = place(x, z).and_then(|i| grid[i].as_mut()) {
                    cell.0 = y;
                }
            }
        }
        for ((x, z), from) in was {
            let Some((to, _)) = place(x, z).and_then(|i| grid[i]).filter(|c| c.0 != from) else {
                continue;
            };
            let (block, cap) = (cells[&(x, z)].block, cells[&(x, z)].cap);
            let mut put = |y: i32, block: Block| {
                self.world
                    .set_block_with_properties(x, y, z, BlockWithProperties::simple(block));
            };
            for y in to + 1..=from + 1 {
                put(y, AIR);
            }
            put(to, block);
            if let Some(cap) = cap {
                put(to + 1, cap);
            }
        }
    }

    /// A half step (or a curb Arnis laid) with another one a block higher beside it leaves a
    /// whole block between them: the lower one becomes a stair climbing to it.
    fn stair_up_slabs(&mut self, rx: i32, rz: i32) {
        const SIDES: [((i32, i32), StairFacing); 4] = [
            ((1, 0), StairFacing::East),
            ((-1, 0), StairFacing::West),
            ((0, 1), StairFacing::South),
            ((0, -1), StairFacing::North),
        ];
        let Some(region) = self.world.regions.get(&(rx, rz)) else {
            return;
        };
        let terrain = Terrain {
            ground: self.ground.as_deref(),
            origin: (self.ground_origin_x, self.ground_origin_z),
            overrides: &self.road_surface_overrides,
            sealed: self.sealed_surface.as_deref(),
            sunk: self.sunk_streets.as_deref(),
            transparent_to_snow: &self.transparent_to_snow,
        };
        // Walk slabs have no stairs of their own before 26.3: stone ones look closest.
        let stairs_of = |b: Block| {
            stairs_of(b).or_else(|| {
                matches!(b, LIGHT_GRAY_CONCRETE_SLAB | SMOOTH_STONE_SLAB).then_some(STONE_STAIRS)
            })
        };
        let mut found = Vec::new();
        for ((cx, cz), chunk) in region.chunks.iter() {
            let (bx, bz) = (((rx << 5) + cx) << 4, ((rz << 5) + cz) << 4);
            for (x, z) in (bz..bz + 16).flat_map(|z| (bx..bx + 16).map(move |x| (x, z))) {
                let g = terrain.ground_y(x, z);
                for y in g - 40..=g + 41 {
                    let Some(block) = chunk.get_block((x & 15) as u8, y, (z & 15) as u8) else {
                        continue;
                    };
                    let Some(stairs) = stairs_of(block) else {
                        continue;
                    };
                    // Not on roofs: a road, or the paving of a walk, lies under the slab.
                    let walk = terrain.sealed(x, z)
                        || chunk
                            .get_block((x & 15) as u8, y - 1, (z & 15) as u8)
                            .is_some_and(|b| {
                                matches!(b, GRAY_CONCRETE | GRAY_CONCRETE_POWDER | CYAN_TERRACOTTA)
                                    || crate::element_processing::highways::SIDEWALK_PAVING
                                        .contains(&b)
                            });
                    if !walk {
                        continue;
                    }
                    let air = |x: i32, y: i32, z: i32| self.world.get_block(x, y, z).is_none();
                    if !air(x, y + 1, z) {
                        continue;
                    }
                    let up = SIDES.iter().find(|((dx, dz), _)| {
                        let (nx, nz) = (x + dx, z + dz);
                        let higher = self.world.get_block(nx, y + 1, nz);
                        higher.is_some_and(|b| {
                            stairs_of(b).is_some() || b.name().ends_with("_stairs")
                        }) && air(nx, y + 2, nz)
                    });
                    if let Some(&(_, facing)) = up {
                        found.push((x, y, z, stairs, facing));
                    }
                }
            }
        }
        for (x, y, z, stairs, facing) in found {
            let block = create_stair_with_properties(stairs, facing, StairShape::Straight);
            self.world.set_block_with_properties(x, y, z, block);
        }
    }

    /// `--regional-style`: where a road or pavement rises a whole block, the lower side takes
    /// a half step in its own material. Only surfaces at ground level with a sealed column on
    /// one side of the step, so floors, roofs and rock keep their edges.
    fn slab_street_steps(
        &mut self,
        rx: i32,
        rz: i32,
        buildings: Option<&CoordinateBitmap>,
        fit: bool,
    ) {
        let Some(region) = self.world.regions.get(&(rx, rz)) else {
            return;
        };
        let terrain = Terrain {
            ground: self.ground.as_deref(),
            origin: (self.ground_origin_x, self.ground_origin_z),
            overrides: &self.road_surface_overrides,
            sealed: self.sealed_surface.as_deref(),
            sunk: self.sunk_streets.as_deref(),
            transparent_to_snow: &self.transparent_to_snow,
        };
        let inside = |x: i32, z: i32| buildings.is_some_and(|b| b.contains(x, z));
        let regional = crate::element_processing::regional_streets::on();
        // The slab a surface takes here. Fitted slabs go by the road mask, and without
        // `--regional-style` they are all this pass lays.
        let paved = |x: i32, z: i32, block: Block| {
            terrain.sealed(x, z) || matches!(block, GRAY_CONCRETE | GRAY_CONCRETE_POWDER)
        };
        let slab_of = |x: i32, z: i32, block: Block| {
            if !fit {
                return step_slab(block);
            }
            let road = paved(x, z, block).then(|| road_slab(block)).flatten();
            // A road block off the road mask takes its fitted slab too: a gray concrete
            // slab is saved as deepslate tiles before 26.3.
            let step = || step_slab(block).map(|s| road_slab(block).unwrap_or(s));
            road.or_else(|| regional.then(step).flatten())
        };
        let chunks: Vec<_> = region.chunks.iter().collect();
        let found: Vec<(i32, i32, i32, BlockWithProperties)> = chunks
            .into_par_iter()
            .flat_map_iter(|((cx, cz), chunk)| {
                let mut found = Vec::new();
                let (bx, bz) = (((rx << 5) + cx) << 4, ((rz << 5) + cz) << 4);
                for (x, z) in (bz..bz + 16).flat_map(|z| (bx..bx + 16).map(move |x| (x, z))) {
                    // Where the street really lies: the topmost street block by the ground level,
                    // which a road laid over its cross section can miss by a block or two.
                    let g = terrain.ground_y(x, z);
                    let at = |y: i32| {
                        let block = chunk.get_block((x & 15) as u8, y, (z & 15) as u8)?;
                        Some((y, slab_of(x, z, block)?))
                    };
                    let street = (g - 2..=g + 2).rev().find_map(at);
                    // Ramps and bridge decks the ground level knows nothing of.
                    // ponytail: 40 blocks up; a taller viaduct keeps its full steps.
                    let deck: Vec<(i32, Block)> = if fit {
                        (g - 40..=g + 40)
                            .filter_map(|y| {
                                let block = chunk.get_block((x & 15) as u8, y, (z & 15) as u8)?;
                                let open = |y: i32| self.world.get_block(x, y, z).is_none();
                                let slab = road_slab(block)
                                    .filter(|_| paved(x, z, block) && open(y + 1) && open(y + 2))?;
                                (street.is_none_or(|s| s.0 != y)).then_some((y, slab))
                            })
                            .collect()
                    } else {
                        Vec::new()
                    };
                    // Tunnel floors and decks of the graded roads, wherever the ground is.
                    let graded: Vec<(i32, bool)> = if fit {
                        crate::grading::floors(x, z).collect()
                    } else {
                        Vec::new()
                    };
                    let mut here: Vec<(i32, Block)> = street.into_iter().chain(deck).collect();
                    for &(y, _) in &graded {
                        let block = chunk.get_block((x & 15) as u8, y, (z & 15) as u8);
                        if let Some(slab) = block.and_then(road_slab) {
                            if here.iter().all(|h| h.0 != y) {
                                here.push((y, slab));
                            }
                        }
                    }
                    for (y, slab) in here {
                        let planned = graded.iter().any(|g| g.0 == y);
                        let open = |y: i32| self.world.get_block(x, y, z).is_none();
                        // A car park keeps the drawing Arnis gives it; fitted slabs match it.
                        let lot = !fit && self.in_car_park(x, z);
                        if (inside(x, z) && !planned) || lot || !open(y + 1) || !open(y + 2) {
                            continue;
                        }
                        // Whether column (nx, nz) is an open street whose top block is at `h`.
                        let top_at = |nx: i32, nz: i32, h: i32| {
                            let carried = fit && crate::grading::floors(nx, nz).any(|f| f.0 == h);
                            if inside(nx, nz) && !carried {
                                return false;
                            }
                            // The region next door may be gone: its road mask tells it.
                            if (nx >> 9, nz >> 9) != (rx, rz) {
                                return carried
                                    || terrain.sealed(nx, nz) && terrain.ground_y(nx, nz) == h;
                            }
                            let block = |y: i32| self.world.get_block(nx, y, nz);
                            block(h)
                                .and_then(|b| {
                                    if carried {
                                        road_slab(b)
                                    } else {
                                        slab_of(nx, nz, b)
                                    }
                                })
                                .is_some()
                                && block(h + 1).is_none()
                        };
                        const SIDES: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
                        let rises = SIDES.map(|(dx, dz)| {
                            let (nx, nz) = (x + dx, z + dz);
                            (planned
                                || terrain.sealed(nx, nz)
                                || chunk
                                    .get_block((x & 15) as u8, y, (z & 15) as u8)
                                    .is_some_and(|b| paved(x, z, b)))
                                && top_at(nx, nz, y + 1)
                        });
                        let higher: Vec<(i32, i32)> = SIDES
                            .into_iter()
                            .zip(rises)
                            .filter_map(|(d, rises)| rises.then_some(d))
                            .collect();
                        // One slab per surface: a stone brick of the road's works lying in
                        // the road takes the road's slab, not its own light one.
                        let patch = fit
                            && chunk
                                .get_block((x & 15) as u8, y, (z & 15) as u8)
                                .is_some_and(|b| b == STONE_BRICKS || b == STONE)
                            && SIDES
                                .iter()
                                .filter(|&&(dx, dz)| {
                                    (y - 1..=y + 1).any(|h| {
                                        matches!(
                                            self.world.get_block(x + dx, h, z + dz),
                                            Some(
                                                GRAY_CONCRETE
                                                    | GRAY_CONCRETE_POWDER
                                                    | CYAN_TERRACOTTA
                                            )
                                        )
                                    })
                                })
                                .count()
                                >= 2;
                        let road_piece = patch.then(|| road_slab(GRAY_CONCRETE)).flatten();
                        let slab = road_piece.unwrap_or(slab);
                        let asphalt = chunk
                            .get_block((x & 15) as u8, y, (z & 15) as u8)
                            .is_some_and(|b| paved(x, z, b));
                        let road = fit && (planned || asphalt);
                        // The higher cell takes a half step of its own where the climb goes on
                        // past it: a slab here would leave a whole block to it, a stair does not.
                        let goes_on = |&(dx, dz): &(i32, i32)| {
                            SIDES
                                .iter()
                                .any(|&(ex, ez)| top_at(x + dx + ex, z + dz + ez, y + 2))
                        };
                        let climb = road.then(|| higher.iter().copied().find(goes_on)).flatten();
                        let Some(&(dx, dz)) = higher.first() else {
                            // Where the true height passes the half; not above a lower cell,
                            // which would then be a whole block down.
                            let half = graded.contains(&(y, true))
                                && SIDES.iter().all(|&(dx, dz)| !top_at(x + dx, z + dz, y - 1));
                            if half {
                                found.push((x, y + 1, z, BlockWithProperties::simple(slab)));
                            }
                            continue;
                        };
                        // A road climbing a block a cell takes stairs, facing the climb; where
                        // it has just started climbing, one that came from a stair below does too.
                        let (dx, dz) = climb.unwrap_or((dx, dz));
                        let climbing = road
                            && (climb.is_some()
                                || (higher.len() == 1 && top_at(x - dx, z - dz, y - 1)));
                        let stairs = climbing
                            .then(|| {
                                road_piece.or_else(|| {
                                    road_slab(chunk.get_block((x & 15) as u8, y, (z & 15) as u8)?)
                                })
                            })
                            .flatten()
                            .and_then(stairs_of);
                        let half = match stairs {
                            Some(stairs) => {
                                let facing = match (dx, dz) {
                                    (1, 0) => StairFacing::East,
                                    (-1, 0) => StairFacing::West,
                                    (0, 1) => StairFacing::South,
                                    _ => StairFacing::North,
                                };
                                create_stair_with_properties(stairs, facing, StairShape::Straight)
                            }
                            None => BlockWithProperties::simple(slab),
                        };
                        found.push((x, y + 1, z, half));
                    }
                }
                found
            })
            .collect();
        // Before 26.3 concrete has no slab, and the nearest look like holes in a flat road: a
        // Mini Earth keeps full steps there.
        let plain = crate::mini_earth::on()
            && crate::java_version::target() != crate::java_version::JavaVersion::V26_3;
        let odd = |b: &BlockWithProperties| {
            let name = b.block.name();
            [
                "gray_concrete_",
                "white_concrete_",
                "yellow_concrete_",
                "deepslate_tile_",
                "smooth_quartz_",
            ]
            .iter()
            .any(|kind| {
                name.strip_prefix(kind)
                    .is_some_and(|n| n == "slab" || n == "stairs")
            })
        };
        let found = found.into_iter().filter(|f| !(plain && odd(&f.3)));
        for (x, y, z, block) in found {
            self.world.set_block_with_properties(x, y, z, block);
        }
        if fit {
            self.stair_up_slabs(rx, rz);
        }
    }

    /// Turns the powder a plain `--road-surface` was laid in into `surface`. Powder that would
    /// fall or lies by water becomes the concrete water makes of it. Beside gray concrete
    /// roads, the walks laid in the same grey take the lighter one of other paths.
    fn lay_road_surface(
        &mut self,
        rx: i32,
        rz: i32,
        surface: Block,
        buildings: Option<&crate::floodfill_cache::CoordinateBitmap>,
    ) {
        let Some(region) = self.world.regions.get(&(rx, rz)) else {
            return;
        };
        let wet = |x: i32, y: i32, z: i32| {
            if (x >> 9, z >> 9) == (rx, rz) {
                self.world.get_block(x, y, z) == Some(WATER)
            } else {
                // The region next door may be gone already: the map tells it, in every run.
                self.water_at(x, z)
            }
        };
        let chunks: Vec<_> = region.chunks.iter().collect();
        let found: Vec<(i32, i32, i32, Block)> = chunks
            .into_par_iter()
            .flat_map_iter(|((cx, cz), chunk)| {
                let mut found = Vec::new();
                let (bx, bz) = (((rx << 5) + cx) << 4, ((rz << 5) + cz) << 4);
                for sy in chunk.sections.keys() {
                    let Some(section) = chunk.sections.get(sy) else {
                        continue;
                    };
                    let walks =
                        surface == GRAY_CONCRETE && section.storage.may_contain(GRAY_CONCRETE);
                    if !walks && !section.storage.may_contain(GRAY_CONCRETE_POWDER) {
                        continue;
                    }
                    for (index, block) in section.storage.iter().enumerate() {
                        let road = block == GRAY_CONCRETE_POWDER;
                        if !road && !(walks && block == GRAY_CONCRETE) {
                            continue;
                        }
                        let (x, y, z) = (
                            bx + (index & 15) as i32,
                            i32::from(sy) * 16 + (index >> 8) as i32,
                            bz + ((index >> 4) & 15) as i32,
                        );
                        // A wall or roof of powder is not a road.
                        if buildings.is_some_and(|b| b.contains(x, z)) && !self.on_carriageway(x, z)
                        {
                            continue;
                        }
                        let new = if !road {
                            if !self.on_mapped_path(x, z) || self.on_carriageway(x, z) {
                                continue;
                            }
                            POLISHED_ANDESITE
                        } else if surface != GRAY_CONCRETE_POWDER {
                            surface
                        } else if self.world.get_block(x, y - 1, z).is_none_or(|b| b == WATER)
                            || self.world.get_block(x, y + 1, z) == Some(WATER)
                            || [(1, 0), (-1, 0), (0, 1), (0, -1)]
                                .iter()
                                .any(|&(dx, dz)| wet(x + dx, y, z + dz))
                        {
                            GRAY_CONCRETE
                        } else {
                            continue;
                        };
                        found.push((x, y, z, new));
                    }
                }
                found
            })
            .collect();
        for (x, y, z, block) in found {
            self.world
                .set_block_with_properties(x, y, z, BlockWithProperties::simple(block));
        }
    }

    fn apply_styles(&mut self, rx: i32, rz: i32, style: &WorldStyle) {
        if !style.is_active() {
            return;
        }
        let terrain = Terrain {
            ground: self.ground.as_deref(),
            origin: (self.ground_origin_x, self.ground_origin_z),
            overrides: &self.road_surface_overrides,
            sealed: self.sealed_surface.as_deref(),
            sunk: self.sunk_streets.as_deref(),
            transparent_to_snow: &self.transparent_to_snow,
        };
        // The heights of this region and its neighbours before any of them is ruined, so the
        // eaves at a region line read what stands on the other side.
        if let Some(f) = style.footprints.filter(|_| style.breaks_buildings()) {
            for (nx, nz) in (-1..=1).flat_map(|dx| (-1..=1).map(move |dz| (rx + dx, rz + dz))) {
                if let Some(r) = self.world.regions.get(&(nx, nz)) {
                    self.ruin_tops
                        .add_region((nx, nz), r.chunks.iter(), f, style.ruin_outlines);
                }
            }
        }
        let tops = style
            .footprints
            .filter(|_| style.breaks_buildings())
            .map(|_| &self.ruin_tops);
        let Some(region) = self.world.regions.get_mut(&(rx, rz)) else {
            return;
        };
        for ((cx, cz), chunk) in region.chunks.iter_mut() {
            let base = (((rx << 5) + cx) << 4, ((rz << 5) + cz) << 4);
            let columns: Vec<(Column, i32)> = (0..16u8)
                .flat_map(|lz| (0..16u8).map(move |lx| (lx, lz)))
                .map(|(lx, lz)| {
                    let (x, z) = (base.0 + i32::from(lx), base.1 + i32::from(lz));
                    (Column { lx, lz, x, z }, terrain.ground_y(x, z))
                })
                .collect();
            if style.ruins {
                let in_building =
                    |col: &Column| style.footprints.is_some_and(|f| f.contains(col.x, col.z));
                let mut fires = Vec::new();
                let growth = decay::Growth::new(base, style, &terrain);
                let plans = style
                    .footprints
                    .zip(tops.as_ref())
                    .map(|(f, tops)| plan_ruins(&columns, f, tops, style.ids));
                for &(col, ground_y) in &columns {
                    let plan = plans
                        .as_ref()
                        .and_then(|p| p[usize::from(col.lz)][usize::from(col.lx)]);
                    if let Some(plan) = plan {
                        ruin_building(chunk, col, ground_y, plan, &mut fires);
                    } else {
                        ruin_open_ground(
                            chunk, col, ground_y, &terrain, style, &growth, &mut fires,
                        );
                    }
                }
                // Once every wall of the chunk has come down as far as it will.
                if let (Some(footprints), Some(plans)) = (style.footprints, &plans) {
                    for &(col, ground_y) in &columns {
                        if !in_building(&col)
                            && plans[usize::from(col.lz)][usize::from(col.lx)].is_none()
                        {
                            drop_overhangs(chunk, col, ground_y, plans);
                            hang_vines(chunk, col, ground_y, footprints);
                        }
                    }
                    wreck_a_car(chunk, base, &columns, &terrain, footprints, WRECK_ODDS);
                }
                // Last, so the clearance check sees every plant and vine of the chunk.
                for spot in fires {
                    light_fire(chunk, spot);
                }
            } else if style.decay {
                decay::decay_chunk(chunk, base, &columns, &terrain, style, tops);
            }
            if style.winter {
                for &(col, ground_y) in &columns {
                    snow_over(chunk, col, ground_y, &terrain, style.bare);
                }
            }
        }
        if style.breaks_buildings() {
            self.remove_orphan_halves(rx, rz);
        }
    }

    /// Takes away the door or bed half the ruins left without its other half. Halves in a
    /// region not in memory are taken to be there.
    fn remove_orphan_halves(&mut self, rx: i32, rz: i32) {
        let world = &self.world;
        let Some(region) = world.regions.get(&(rx, rz)) else {
            return;
        };
        let mut orphans = Vec::new();
        for ((cx, cz), chunk) in region.chunks.iter() {
            let (bx, bz) = (((rx << 5) + cx) << 4, ((rz << 5) + cz) << 4);
            for sy in sections_down(chunk) {
                let Some(section) = chunk.sections.get(sy) else {
                    continue;
                };
                for index in 0..4096usize {
                    if !is_paired(section.get_block_at_index(index)) {
                        continue;
                    }
                    let at = (
                        bx + (index & 15) as i32,
                        i32::from(sy) * 16 + (index >> 8) as i32,
                        bz + ((index >> 4) & 15) as i32,
                    );
                    let seen = |x: i32, y: i32, z: i32| {
                        world.regions.contains_key(&(x >> 9, z >> 9)).then(|| {
                            world
                                .get_block(x, y, z)
                                .map(|b| (b, world.get_properties(x, y, z)))
                        })
                    };
                    if is_orphan(at, seen) {
                        orphans.push(at);
                    }
                }
            }
        }
        for (x, y, z) in orphans {
            self.world
                .set_block_with_properties(x, y, z, BlockWithProperties::from_arc(AIR, None));
        }
    }
}

/// Doors and beds, the blocks that come in twos.
fn is_paired(block: Block) -> bool {
    static TABLE: OnceLock<Vec<bool>> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        (0..=u16::MAX)
            .map(|id| {
                Block::from_raw_id(id)
                    .try_name()
                    .is_some_and(|n| n.ends_with("_door") || n.ends_with("_bed"))
            })
            .collect()
    });
    table[usize::from(block.id())]
}

fn prop<'v>(props: Option<&'v Value>, key: &str) -> Option<&'v str> {
    match props? {
        Value::Compound(map) => match map.get(key)? {
            Value::String(s) => Some(s.as_str()),
            _ => None,
        },
        _ => None,
    }
}

/// The state of a block: what was stored with it, or else what its id bakes in.
fn state_of(block: Block, stored: Option<Arc<Value>>) -> Option<Arc<Value>> {
    stored.or_else(|| block.properties().map(intern_props))
}

/// Where the other half of a door or bed at `at` stands, and which half that is.
fn partner_of(
    at: (i32, i32, i32),
    block: Block,
    props: Option<&Value>,
) -> Option<((i32, i32, i32), &'static str)> {
    let name = block.try_name()?;
    if name.ends_with("_door") {
        return Some(if prop(props, "half") == Some("upper") {
            ((at.0, at.1 - 1, at.2), "lower")
        } else {
            ((at.0, at.1 + 1, at.2), "upper")
        });
    }
    if !name.ends_with("_bed") {
        return None;
    }
    let (dx, dz) = match prop(props, "facing") {
        Some("north") => (0, -1),
        Some("south") => (0, 1),
        Some("east") => (1, 0),
        Some("west") => (-1, 0),
        _ => return None,
    };
    // A bed's foot faces toward its head.
    Some(if prop(props, "part") == Some("head") {
        ((at.0 - dx, at.1, at.2 - dz), "foot")
    } else {
        ((at.0 + dx, at.1, at.2 + dz), "head")
    })
}

/// Whether the door or bed half at `at` has lost its other half. `lookup` gives None for
/// somewhere it cannot see, and Some(None) for air there.
#[allow(clippy::type_complexity)]
fn is_orphan(
    at: (i32, i32, i32),
    lookup: impl Fn(i32, i32, i32) -> Option<Option<(Block, Option<Arc<Value>>)>>,
) -> bool {
    let Some((block, stored)) = lookup(at.0, at.1, at.2).flatten() else {
        return false;
    };
    let props = state_of(block, stored);
    let Some((other, want)) = partner_of(at, block, props.as_deref()) else {
        return false;
    };
    match lookup(other.0, other.1, other.2) {
        None => false,
        Some(None) => true,
        Some(Some((b, stored))) => {
            let key = if want == "head" || want == "foot" {
                "part"
            } else {
                "half"
            };
            let p = state_of(b, stored);
            b.try_name() != block.try_name()
                || prop(p.as_deref(), key) != Some(want)
                || prop(p.as_deref(), "facing") != prop(props.as_deref(), "facing")
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Column {
    lx: u8,
    lz: u8,
    x: i32,
    z: i32,
}

impl Column {
    fn get(self, chunk: &ChunkToModify, y: i32) -> Option<Block> {
        chunk.get_block(self.lx, y, self.lz)
    }

    fn set(self, chunk: &mut ChunkToModify, y: i32, block: Block) {
        chunk.set_block(self.lx, y, self.lz, block);
    }

    /// The state of the block at `y`: what was stored with it, or else what its id bakes in.
    fn properties(self, chunk: &ChunkToModify, y: i32, block: Block) -> Option<Arc<Value>> {
        let index = SectionToModify::index(self.lx, (y & 15) as u8, self.lz);
        chunk
            .sections
            .get((y >> 4) as i8)
            .and_then(|s| s.properties.get(&index).cloned())
            .or_else(|| block.properties().map(intern_props))
    }

    /// Swaps the block at `y` for a variant of it, keeping the facing and shape it stood in.
    fn swap(self, chunk: &mut ChunkToModify, y: i32, block: Block) {
        let props = self
            .get(chunk, y)
            .and_then(|old| self.properties(chunk, y, old));
        chunk.set_block_with_properties(
            self.lx,
            y,
            self.lz,
            BlockWithProperties::from_arc(block, props),
        );
    }

    /// Per-block hash for this column at height `y`.
    fn hash(self, y: i32) -> u64 {
        coord_hash(
            self.x ^ y.wrapping_mul(0x9E37),
            self.z ^ y.wrapping_mul(0x85EB),
        )
    }

    /// Highest block of the column and its height.
    fn top(self, chunk: &ChunkToModify) -> Option<(i32, Block)> {
        self.top_in(chunk, &sections_down(chunk))
    }

    /// The same, given the chunk's sections from the top down.
    fn top_in(self, chunk: &ChunkToModify, sections: &[i8]) -> Option<(i32, Block)> {
        for &sy in sections {
            let Some(section) = chunk.sections.get(sy) else {
                continue;
            };
            for ly in (0..16u8).rev() {
                if let Some(b) = section.get_block(self.lx, ly, self.lz) {
                    if kind(b) != Kind::Air {
                        return Some((i32::from(sy) * 16 + i32::from(ly), b));
                    }
                }
            }
        }
        None
    }
}

/// A chunk's sections, highest first.
fn sections_down(chunk: &ChunkToModify) -> Vec<i8> {
    let mut sections: Vec<i8> = chunk.sections.keys().collect();
    sections.sort_unstable_by(|a, b| b.cmp(a));
    sections
}

/// How far gone a building is. It is much the same all across one, so it still reads as a
/// building, and differs from its neighbour's.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Decay {
    /// Roof and walls up, windows out, the odd hole in the roof.
    Shell,
    /// The roof fallen in, the walls still up.
    Roofless,
    /// Walls broken along a ragged line, upper floors fallen inside them.
    Broken,
    /// Stumps of wall around a mound of its own rubble.
    Fallen,
}

impl Decay {
    /// Share of a wall holed through.
    fn holes(self) -> f64 {
        match self {
            Decay::Shell => 0.04,
            Decay::Roofless => 0.07,
            Decay::Broken | Decay::Fallen => 0.1,
        }
    }

    /// Share of an upper floor fallen through.
    fn floor_loss(self) -> f64 {
        match self {
            Decay::Shell => 0.12,
            Decay::Roofless => 0.3,
            Decay::Broken | Decay::Fallen => 0.55,
        }
    }

    /// Share of the street beside it under its rubble.
    fn rubble_share(self) -> f64 {
        match self {
            Decay::Shell => 0.04,
            Decay::Roofless => 0.16,
            Decay::Broken => 0.42,
            Decay::Fallen => 0.6,
        }
    }
}

/// What the ruins do to one building column.
#[derive(Clone, Copy, Debug)]
struct RuinPlan {
    decay: Decay,
    /// A wall, with open air beside it, rather than the inside of the building.
    wall: bool,
    /// Where the walls nearby end and any pitched roof begins.
    eave: i32,
    /// The column's top before the ruins.
    top: i32,
    /// What names the building, the same in every piece that sees it.
    key: u64,
}

/// How far up or down the next column over a corner walk looks, so it follows a slanted
/// edge to the end.
const CORNER_SLIDE: [i32; 17] = [0, -1, 1, -2, 2, -3, 3, -4, 4, -5, 5, -6, 6, -7, 7, -8, 8];

/// One step of the walk to a building's corner: over to lower x by the nearest cell of the
/// next column, or else down to lower z. None at the corner. The walk slides only along the
/// building's own column, so it never jumps a street into the next one.
fn corner_step(footprints: &CoordinateBitmap, x: i32, z: i32) -> Option<(i32, i32)> {
    let inside = |dz: i32| {
        let (lo, hi) = (z.min(z + dz), z.max(z + dz));
        (lo..=hi).all(|t| footprints.contains(x, t))
    };
    CORNER_SLIDE
        .iter()
        .find(|&&dz| footprints.contains(x - 1, z + dz) && inside(dz))
        .map(|&dz| (x - 1, z + dz))
        .or_else(|| footprints.contains(x, z - 1).then_some((x, z - 1)))
}

/// The building's far corner, reached from (x, z) by stepping to lower x, or lower z where
/// x can go no lower. It names the building for every column of it, square to the grid or
/// not, so long as it has no notch the walk can end in.
fn building_corner(footprints: &CoordinateBitmap, x: i32, z: i32) -> (i32, i32) {
    let mut at = (x, z);
    for _ in 0..CORNER_WALK {
        match corner_step(footprints, at.0, at.1) {
            Some(next) => at = next,
            None => break,
        }
    }
    at
}

/// The heights of building columns before the ruins, region by region, so a building's walls
/// and eaves read alike from each of its chunks, and across a region line.
// ponytail: a region's table lives as long as the editor; drop far regions if a huge run needs it.
#[derive(Default)]
pub(super) struct RegionTops {
    regions: FnvHashMap<(i32, i32), Vec<i16>>,
}

const NO_TOP: i16 = i16::MIN;
/// How far inside a building its eaves are looked for.
const EAVE_REACH: i32 = 48;

impl RegionTops {
    /// Records region `at`, once, from its blocks as they stand. Do it before any block of
    /// the region or its neighbours is ruined.
    pub(super) fn add_region<'c>(
        &mut self,
        at: (i32, i32),
        chunks: impl Iterator<Item = ((i32, i32), &'c ChunkToModify)>,
        footprints: &CoordinateBitmap,
        outlines: Option<&CoordinateBitmap>,
    ) {
        if self.regions.contains_key(&at) {
            return;
        }
        let min = (at.0 << 9, at.1 << 9);
        let mut tops = vec![NO_TOP; 512 * 512];
        for ((cx, cz), chunk) in chunks {
            let sections = sections_down(chunk);
            for lz in 0..16u8 {
                for lx in 0..16u8 {
                    let (x, z) = (
                        min.0 + cx * 16 + i32::from(lx),
                        min.1 + cz * 16 + i32::from(lz),
                    );
                    if !footprints.contains(x, z) && !outlines.is_some_and(|map| map.contains(x, z))
                    {
                        continue;
                    }
                    if let Some((y, _)) = (Column { lx, lz, x, z }).top_in(chunk, &sections) {
                        let i = ((z - min.1) * 512 + (x - min.0)) as usize;
                        if let Some(slot) = tops.get_mut(i) {
                            *slot = y.clamp(i32::from(NO_TOP) + 1, i32::from(i16::MAX)) as i16;
                        }
                    }
                }
            }
        }
        self.regions.insert(at, tops);
    }

    fn get(&self, x: i32, z: i32) -> Option<i32> {
        let tops = self.regions.get(&(x >> 9, z >> 9))?;
        let top = tops[((z & 511) * 512 + (x & 511)) as usize];
        (top != NO_TOP).then_some(i32::from(top))
    }
}

/// What names a building to the decay: its element id where known, which no piece or region
/// edge changes, else the corner the walk over the footprints reaches.
fn building_key(ids: Option<&BuildingIds>, footprints: &CoordinateBitmap, x: i32, z: i32) -> u64 {
    match ids.and_then(|i| i.get(x, z)) {
        Some(id) => id_key(id),
        None => corner_key(building_corner(footprints, x, z)),
    }
}

fn id_key(id: u64) -> u64 {
    coord_hash(id as i32, (id >> 32) as i32)
}

fn corner_key(corner: (i32, i32)) -> u64 {
    coord_hash(corner.0, corner.1)
}

/// Mostly the building's own, with a slow drift for terraces, whose footprints join up.
fn decay_of(key: u64, x: i32, z: i32) -> Decay {
    let own = (key >> 16) as f64 % 1000.0 / 1000.0;
    let v = 0.75 * own + 0.25 * patch_noise(x, z, 40, SALT_DECAY);
    match v {
        v if v < 0.17 => Decay::Fallen,
        v if v < 0.39 => Decay::Broken,
        v if v < 0.72 => Decay::Roofless,
        _ => Decay::Shell,
    }
}

/// What the ruins do to each building column of a chunk, indexed by z then x. Read from
/// the heights before any block moves, so no column's plan depends on the order they are
/// broken in.
fn plan_ruins(
    columns: &[(Column, i32)],
    footprints: &CoordinateBitmap,
    tops: &RegionTops,
    ids: Option<&BuildingIds>,
) -> [[Option<RuinPlan>; 16]; 16] {
    let mut plans = [[None; 16]; 16];
    let Some(&(first, _)) = columns.first() else {
        return plans;
    };
    let base = (first.x - i32::from(first.lx), first.z - i32::from(first.lz));
    let is_wall = |x: i32, z: i32| {
        footprints.contains(x, z)
            && [(1, 0), (-1, 0), (0, 1), (0, -1)]
                .iter()
                .any(|&(dx, dz)| !footprints.contains(x + dx, z + dz))
    };
    // Corners met on the way, so the chunk's columns share their walks.
    let mut corners: [[Option<(i32, i32)>; 16]; 16] = [[None; 16]; 16];
    let mut corner_of = |x: i32, z: i32| {
        let mut path = Vec::new();
        let mut at = (x, z);
        let corner = loop {
            let (lx, lz) = (at.0 - base.0, at.1 - base.1);
            if !(0..16).contains(&lx) || !(0..16).contains(&lz) {
                break building_corner(footprints, at.0, at.1);
            }
            if let Some(corner) = corners[lz as usize][lx as usize] {
                break corner;
            }
            path.push((lx as usize, lz as usize));
            match corner_step(footprints, at.0, at.1) {
                Some(next) => at = next,
                None => break at,
            }
        };
        for (lx, lz) in path {
            corners[lz][lx] = Some(corner);
        }
        corner
    };
    for &(col, ground_y) in columns {
        let (x, z) = (col.x, col.z);
        let Some(top) = tops.get(x, z) else {
            continue;
        };
        if !footprints.contains(x, z) {
            // An exterior wall inherits the decay of the building just inside it.
            // Keep the interior plan based on the fill, whose edges also mark the eaves.
            if top > ground_y + 1 {
                if let Some((1, wx, wz)) = nearest_footprint(footprints, x, z) {
                    let key = match ids.and_then(|i| i.get(wx, wz)) {
                        Some(id) => id_key(id),
                        None => corner_key(corner_of(wx, wz)),
                    };
                    plans[usize::from(col.lz)][usize::from(col.lx)] = Some(RuinPlan {
                        decay: decay_of(key, wx, wz),
                        wall: true,
                        eave: top,
                        top,
                        key,
                    });
                }
            }
            continue;
        }
        let wall = is_wall(x, z);
        // The lowest wall top in sight along the axes, inside this building.
        let mut eave = top;
        if !wall {
            for (dx, dz) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                for i in 1..=EAVE_REACH {
                    let (wx, wz) = (x + dx * i, z + dz * i);
                    if !footprints.contains(wx, wz) {
                        break;
                    }
                    if is_wall(wx, wz) {
                        if let Some(y) = tops.get(wx, wz) {
                            eave = eave.min(y);
                        }
                        break;
                    }
                }
            }
        }
        let key = match ids.and_then(|i| i.get(x, z)) {
            Some(id) => id_key(id),
            None => corner_key(corner_of(x, z)),
        };
        plans[usize::from(col.lz)][usize::from(col.lx)] = Some(RuinPlan {
            decay: decay_of(key, x, z),
            wall,
            eave,
            top,
            key,
        });
    }
    plans
}

/// How many blocks of a column of `height` stay up.
fn standing_height(col: Column, height: i32, ground_y: i32, plan: RuinPlan) -> i32 {
    let tower = height >= TOWER_HEIGHT;
    let line = patch_noise(col.x, col.z, 11, SALT_BREAK) - 0.5;
    let jag = (patch_noise(col.x, col.z, 5, SALT_JAG) - 0.5) * 4.0;
    let of = |h: i32, share: f64| {
        let share = if tower { share.max(TOWER_SHARE) } else { share };
        f64::from(h) * share
    };
    let standing = if plan.wall {
        match plan.decay {
            Decay::Shell => f64::from(height),
            Decay::Roofless => of(height, 0.96 + line * 0.08) + jag,
            Decay::Broken => of(height, 0.62 + line * 0.5) + jag,
            Decay::Fallen => of(height, 0.22 + line * 0.3) + jag,
        }
    } else {
        // A pitched roof stands above the eaves, so that is as high as the floors go.
        let eave = (plan.eave - ground_y).min(height);
        let floors = patch_noise(col.x, col.z, 9, SALT_FLOORS);
        match plan.decay {
            Decay::Shell if patch_noise(col.x, col.z, 7, SALT_ROOF_HOLE) < 0.22 => {
                f64::from(height - 1 - (col.hash(0) % 3) as i32)
            }
            Decay::Shell => f64::from(height),
            Decay::Roofless => f64::from(eave - 1) - (col.hash(1) % 2) as f64,
            Decay::Broken => of(eave, 0.2 + floors * 0.4),
            Decay::Fallen => of(eave, 0.0),
        }
    };
    (standing.round() as i32).clamp(1, height)
}

/// Breaks a building column: walls stand to a line that fits how far gone the building is,
/// floors and roof fall inside them, and what fell lies where it landed.
fn ruin_building(
    chunk: &mut ChunkToModify,
    col: Column,
    ground_y: i32,
    plan: RuinPlan,
    fires: &mut Vec<FireSpot>,
) {
    let Some((top, _)) = col.top(chunk) else {
        return;
    };
    let height = top - ground_y;
    if height < 2 {
        return;
    }
    let cut = ground_y + standing_height(col, height, ground_y, plan);
    let material = (cut + 1..=top)
        .chain((ground_y + 1..=cut).rev())
        .find_map(|y| col.get(chunk, y).filter(|&b| kind(b) == Kind::Solid));
    let mut fallen = top - cut;
    for y in cut + 1..=top {
        col.set(chunk, y, AIR);
    }

    for y in ground_y + 1..=cut {
        let Some(block) = col.get(chunk, y) else {
            continue;
        };
        let (k, h) = (kind(block), col.hash(y));
        let roll = h % 100;
        // Holes run a few blocks across and up, on a plane skewed through the walls.
        let hole = patch_noise(col.x + y * 3, col.z - y * 2, 4, SALT_HOLE) < plan.decay.holes();
        // Floors fall through in patches, each floor in its own.
        let floor_gone = !plan.wall
            && y > ground_y + 1
            && matches!(k, Kind::Solid | Kind::Shaped)
            && col.get(chunk, y - 1).is_none()
            && patch_noise(col.x, col.z, 6, SALT_FLOORS.wrapping_add(y as u32))
                < plan.decay.floor_loss();
        if floor_gone {
            fallen += 1;
            col.set(chunk, y, AIR);
            // What stood on it comes down too.
            if y < cut
                && col
                    .get(chunk, y + 1)
                    .is_some_and(|b| kind(b) != Kind::Solid)
            {
                col.set(chunk, y + 1, AIR);
            }
        } else if hole || k == Kind::Light || (k == Kind::Glass && (4..85).contains(&roll)) {
            col.set(chunk, y, AIR);
        } else if k == Kind::Glass && roll < 4 {
            col.set(chunk, y, COBWEB);
        } else if k == Kind::Solid && moss_creeps(col, y, y - ground_y) {
            col.set(chunk, y, MOSS_BLOCK);
        } else if let Some(variant) = weathered(block, h) {
            col.swap(chunk, y, variant);
        }
    }

    let open_top = fallen > 0;
    if plan.wall {
        // The broken top of a wall carries a little of what fell, and moss in time.
        if open_top
            && cut < world_max_y()
            && col.get(chunk, cut).is_some_and(|b| kind(b) == Kind::Solid)
        {
            match col.hash(cut + 1) % 6 {
                0 => col.set(chunk, cut + 1, rubble(col.hash(cut + 2))),
                1 | 2 => col.set(chunk, cut + 1, MOSS_CARPET),
                _ => {}
            }
        }
        return;
    }

    let h = col.hash(cut + 3);
    let lying = patch_noise(col.x, col.z, 7, SALT_RUBBLE);
    let pile = match plan.decay {
        Decay::Shell => 0,
        Decay::Roofless => i32::from(lying < 0.25),
        Decay::Broken if fallen >= 3 => (lying * 3.5) as i32,
        Decay::Broken => 0,
        Decay::Fallen => 1 + (lying * 4.0) as i32,
    };
    let floor = (ground_y + 1..=world_max_y())
        .find(|&y| col.get(chunk, y).is_none())
        .unwrap_or(world_max_y());
    if pile > 0 {
        pile_up(chunk, col, floor, pile, material, h, fires);
    }
    if plan.decay == Decay::Shell {
        if open_top && col.hash(cut + 1).is_multiple_of(4) {
            overgrow(chunk, col, cut, h);
        }
        return;
    }
    // Rain and light reach what lies under the open sky, so things grow on it.
    let Some((surface, _)) = col.top(chunk) else {
        return;
    };
    if patch_noise(col.x, col.z, 8, SALT_GROWTH) < 0.6 {
        overgrow(chunk, col, surface, h);
    }
    if plan.decay != Decay::Roofless && (h >> 20).is_multiple_of(RUIN_TREE_ODDS) {
        grow_tree(chunk, col, surface, h);
    }
}

/// A heap `height` blocks tall from `y`, of what the building was made of and common rubble,
/// its top broken into slabs here and there. It stops at anything in the way.
fn pile_up(
    chunk: &mut ChunkToModify,
    col: Column,
    y: i32,
    height: i32,
    material: Option<Block>,
    h: u64,
    fires: &mut Vec<FireSpot>,
) {
    for i in 0..height {
        let at = y + i;
        if at > world_max_y() || col.get(chunk, at).is_some() {
            return;
        }
        let mix = h.wrapping_add(u64::from(i as u32).wrapping_mul(0x9E37_79B9));
        if i == height - 1 {
            if mix.is_multiple_of(3) {
                col.set(chunk, at, COBBLESTONE_SLAB);
            } else {
                rubble_or_fire(chunk, col, at, mix, fires);
            }
        } else {
            col.set(chunk, at, debris(material, mix));
        }
    }
}

/// A block of a heap: as often as not what the building was made of.
fn debris(material: Option<Block>, h: u64) -> Block {
    match material {
        Some(block) if h % 5 < 2 => block,
        _ => rubble(h >> 3),
    }
}

/// Moss on the block at `y` and something growing on it.
fn overgrow(chunk: &mut ChunkToModify, col: Column, y: i32, h: u64) {
    if y >= world_max_y() {
        return;
    }
    if col.get(chunk, y).is_some_and(|b| kind(b) == Kind::Solid) {
        col.set(chunk, y, MOSS_BLOCK);
        grow(chunk, col, y + 1, h >> 8, 55);
    } else if col.get(chunk, y).is_some_and(|b| kind(b) == Kind::Shaped) && h.is_multiple_of(2) {
        col.set(chunk, y + 1, MOSS_CARPET);
    }
}

/// A small tree come up in the ruin, if it fits the chunk and the space over it is free.
fn grow_tree(chunk: &mut ChunkToModify, col: Column, surface: i32, h: u64) {
    if !(2..=13).contains(&col.lx) || !(2..=13).contains(&col.lz) {
        return;
    }
    let trunk = 3 + ((h >> 4) % 3) as i32;
    let crown = surface + trunk;
    if crown + 2 > world_max_y() {
        return;
    }
    let around = |dx: i32, dz: i32| Column {
        lx: (i32::from(col.lx) + dx) as u8,
        lz: (i32::from(col.lz) + dz) as u8,
        x: col.x + dx,
        z: col.z + dz,
    };
    // A wall in the crown's way means there is no room for it here.
    for dz in -2..=2 {
        for dx in -2..=2 {
            if (surface + 1..=crown + 1).any(|y| around(dx, dz).get(chunk, y).is_some()) {
                return;
            }
        }
    }
    for y in surface + 1..=crown {
        col.set(chunk, y, OAK_LOG);
    }
    for dz in -2i32..=2 {
        for dx in -2i32..=2 {
            let reach = dx.abs() + dz.abs();
            for (y, most) in [(crown - 1, 3), (crown, 3), (crown + 1, 1)] {
                if reach <= most && !(dx == 0 && dz == 0 && y <= crown) {
                    around(dx, dz).set(chunk, y, OAK_LEAVES);
                }
            }
        }
    }
}

/// Moss climbs a few blocks up a ruin from the ground, in patches that thin out with height.
fn moss_creeps(col: Column, y: i32, above_ground: i32) -> bool {
    if above_ground > MOSS_REACH {
        return false;
    }
    let fade = 1.0 - f64::from(above_ground - 1) / f64::from(MOSS_REACH);
    patch_noise(col.x + y, col.z - y, 5, SALT_MOSS) < 0.22 * fade
}

/// A rubble pile kept for a fire, lit once the rest of the chunk is done.
#[derive(Clone, Copy)]
struct FireSpot {
    col: Column,
    y: i32,
    h: u64,
}

/// A rubble block at `y`, or now and then a spot kept for a fire.
fn rubble_or_fire(
    chunk: &mut ChunkToModify,
    col: Column,
    y: i32,
    h: u64,
    fires: &mut Vec<FireSpot>,
) {
    if (h >> 24).is_multiple_of(FIRE_ODDS) {
        fires.push(FireSpot { col, y, h });
    } else {
        col.set(chunk, y, rubble(h));
    }
}

/// A fire burning on netherrack where nothing it could spread to stands within its reach,
/// and the rubble it would have been where something does.
fn light_fire(chunk: &mut ChunkToModify, FireSpot { col, y, h }: FireSpot) {
    if fire_fits(chunk, col, y) {
        col.set(chunk, y, NETHERRACK);
        col.set(chunk, y + 1, FIRE);
    } else if col.get(chunk, y).is_none() {
        col.set(chunk, y, rubble(h));
    }
}

/// Whether netherrack at `y` and a fire above it have room, with nothing flammable in the
/// box a fire spreads through: a block around it, one below and four above. That box must
/// lie inside the chunk, the only blocks this pass can read.
fn fire_fits(chunk: &ChunkToModify, col: Column, y: i32) -> bool {
    if y + 1 > world_max_y() || !(1..15).contains(&col.lx) || !(1..15).contains(&col.lz) {
        return false;
    }
    if col.get(chunk, y).is_some() || col.get(chunk, y + 1).is_some() {
        return false;
    }
    (-1..=1).all(|dz: i32| {
        (-1..=1).all(|dx: i32| {
            let (lx, lz) = (
                (i32::from(col.lx) + dx) as u8,
                (i32::from(col.lz) + dz) as u8,
            );
            (y..=y + 5).all(|yy| !chunk.get_block(lx, yy, lz).is_some_and(flammable))
        })
    })
}

/// Vines climb the walls facing the street, in patches up to a few storeys high. Only
/// walls inside this chunk are read, so none hangs beside a wall that came down.
fn hang_vines(
    chunk: &mut ChunkToModify,
    col: Column,
    ground_y: i32,
    footprints: &CoordinateBitmap,
) {
    let patch = patch_noise(col.x, col.z, 9, SALT_VINE);
    if patch > VINE_SHARE {
        return;
    }
    let height = 2 + ((VINE_SHARE - patch) / VINE_SHARE * VINE_REACH) as i32;
    // The wall to the north, east, south and west, in the order of `VINES`.
    for (vine, (dx, dz)) in VINES.into_iter().zip([(0, -1), (1, 0), (0, 1), (-1, 0)]) {
        let (wx, wz) = (i32::from(col.lx) + dx, i32::from(col.lz) + dz);
        if !(0..16).contains(&wx)
            || !(0..16).contains(&wz)
            || !footprints.contains(col.x + dx, col.z + dz)
        {
            continue;
        }
        let wall = Column {
            lx: wx as u8,
            lz: wz as u8,
            x: col.x + dx,
            z: col.z + dz,
        };
        // A vine needs a face to cling to, so window holes leave gaps in it.
        let wall_top = wall.top(chunk).map_or(ground_y, |(y, _)| y);
        for y in ground_y + 1..=(ground_y + height).min(wall_top) {
            if wall.get(chunk, y).is_some_and(|b| kind(b) == Kind::Solid)
                && col.get(chunk, y).is_none()
            {
                col.set(chunk, y, vine);
            }
        }
        return;
    }
}

/// Streets and yards: paving grown over in patches as in the decay, rubble along the ruins,
/// and lamps gone dark.
fn ruin_open_ground(
    chunk: &mut ChunkToModify,
    col: Column,
    ground_y: i32,
    terrain: &Terrain,
    style: &WorldStyle,
    growth: &decay::Growth,
    fires: &mut Vec<FireSpot>,
) {
    let Some((top, block)) = col.top(chunk) else {
        return;
    };
    for y in (ground_y + 1..=top.min(ground_y + LAMP_REACH)).rev() {
        if col.get(chunk, y).is_some_and(|b| kind(b) == Kind::Light) {
            col.set(chunk, y, AIR);
        }
    }
    if top != ground_y || kind(block) != Kind::Solid || top + 1 > world_max_y() {
        return;
    }
    let h = col.hash(top);

    if let Some(footprints) = style.footprints {
        if let Some((d, wx, wz)) = nearest_footprint(footprints, col.x, col.z) {
            let decay = decay_of(building_key(style.ids, footprints, wx, wz), wx, wz);
            let height = heap_height(col, d, decay);
            if height > 0 {
                let material = wall_material(chunk, col, wx, wz, ground_y);
                pile_up(chunk, col, top + 1, height, material, h >> 8, fires);
                return;
            }
        }
    }

    let open = col.get(chunk, top + 1).is_none();
    let t = growth.ruin_growth_t(col.x, col.z);
    decay::grow_over(chunk, col, top, block, terrain, 1.0, Some(t));
    // Here and there a bush has come up where the paving gave way.
    if open
        && terrain.sealed(col.x, col.z)
        && (h >> 16).is_multiple_of(45)
        && col
            .get(chunk, top)
            .is_some_and(|b| matches!(b, GRASS_BLOCK | MOSS_BLOCK))
        && col.get(chunk, top + 2).is_none()
    {
        col.set(chunk, top + 1, street_bush(h));
    }
}

/// A bush come up through the paving.
fn street_bush(h: u64) -> Block {
    if (h >> 24).is_multiple_of(3) {
        BIRCH_LEAVES
    } else {
        OAK_LEAVES
    }
}

/// How far the nearest footprint cell is, up to `RUBBLE_REACH`, and where it is.
fn nearest_footprint(footprints: &CoordinateBitmap, x: i32, z: i32) -> Option<(i32, i32, i32)> {
    nearest_within(footprints, x, z, RUBBLE_REACH)
}

fn nearest_within(
    footprints: &CoordinateBitmap,
    x: i32,
    z: i32,
    reach: i32,
) -> Option<(i32, i32, i32)> {
    (1..=reach).find_map(|d| {
        (-d..=d).find_map(|dz| {
            (-d..=d)
                .filter(|dx| dx.abs() == d || dz.abs() == d)
                .find(|dx| footprints.contains(x + dx, z + dz))
                .map(|dx| (d, x + dx, z + dz))
        })
    })
}

/// How tall a heap lies `d` blocks out from a building, 0 for none: in patches, highest
/// against the wall, and with more of them the further gone the building is.
fn heap_height(col: Column, d: i32, decay: Decay) -> i32 {
    let share = decay.rubble_share();
    let patch = patch_noise(col.x, col.z, 6, SALT_RUBBLE);
    if patch >= share {
        return 0;
    }
    let most = RUBBLE_REACH + 1 - d;
    (1 + ((share - patch) / share * f64::from(most)) as i32).min(most)
}

/// What a wall at (wx, wz) is made of, if it is in this chunk.
fn wall_material(
    chunk: &ChunkToModify,
    col: Column,
    wx: i32,
    wz: i32,
    ground_y: i32,
) -> Option<Block> {
    let wall = in_chunk(col, wx - col.x, wz - col.z)?;
    (ground_y + 1..=ground_y + 4)
        .find_map(|y| wall.get(chunk, y).filter(|&b| kind(b) == Kind::Solid))
}

/// The column `dx`, `dz` from `col`, if the chunk holds it.
fn in_chunk(col: Column, dx: i32, dz: i32) -> Option<Column> {
    let (lx, lz) = (i32::from(col.lx) + dx, i32::from(col.lz) + dz);
    ((0..16).contains(&lx) && (0..16).contains(&lz)).then_some(Column {
        lx: lx as u8,
        lz: lz as u8,
        x: col.x + dx,
        z: col.z + dz,
    })
}

/// Eaves stick out past a building's footprint: where the wall they hung from has come
/// down, they come down too. Only a thin overhang with nothing under it goes, so trees,
/// posts and decks beside a ruin stay. Only walls inside this chunk are read.
fn drop_overhangs(
    chunk: &mut ChunkToModify,
    col: Column,
    ground_y: i32,
    plans: &[[Option<RuinPlan>; 16]; 16],
) {
    let Some((top, _)) = col.top(chunk) else {
        return;
    };
    let solid = |y: i32| {
        col.get(chunk, y)
            .is_some_and(|b| matches!(kind(b), Kind::Solid | Kind::Shaped))
    };
    if top <= ground_y + 2 || !solid(top) {
        return;
    }
    let mut bottom = top;
    while bottom > top - 1 && solid(bottom - 1) {
        bottom -= 1;
    }
    if col.get(chunk, bottom - 1).is_some() || bottom <= ground_y + 2 {
        return;
    }
    let hung_from_a_fallen_wall = [(1, 0), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .filter_map(|(dx, dz)| in_chunk(col, dx, dz))
        .any(|wall| {
            plans[usize::from(wall.lz)][usize::from(wall.lx)].is_some_and(|plan| {
                let now = wall.top(chunk).map_or(ground_y, |(y, _)| y);
                top <= plan.top + 1 && bottom > now
            })
        });
    if hung_from_a_fallen_wall {
        for y in bottom..=top {
            col.set(chunk, y, AIR);
        }
    }
}

/// Now and then a car left to rust where it stopped, on a clear stretch of road.
fn wreck_a_car(
    chunk: &mut ChunkToModify,
    base: (i32, i32),
    columns: &[(Column, i32)],
    terrain: &Terrain,
    footprints: &CoordinateBitmap,
    odds: u64,
) {
    let h = coord_hash(base.0, base.1);
    if !h.is_multiple_of(odds) {
        return;
    }
    let (lx, lz) = (4 + ((h >> 8) % 8) as i32, 4 + ((h >> 16) % 8) as i32);
    let Some(&(centre, ground_y)) = columns
        .iter()
        .find(|(c, _)| i32::from(c.lx) == lx && i32::from(c.lz) == lz)
    else {
        return;
    };
    // Along the road: the way its surface runs further.
    let run = |dx: i32, dz: i32| {
        (1..=8)
            .take_while(|&i| terrain.sealed(centre.x + dx * i, centre.z + dz * i))
            .count()
    };
    let along_x = run(1, 0) + run(-1, 0) >= run(0, 1) + run(0, -1);
    let (ax, az) = if along_x { (1, 0) } else { (0, 1) };
    let cell = |along: i32, across: i32| {
        in_chunk(centre, along * ax + across * az, along * az + across * ax)
    };
    let body: Vec<(Column, i32)> = (-2..=1)
        .flat_map(|along| (0..=1).map(move |across| (along, across)))
        .filter_map(|(along, across)| cell(along, across).map(|c| (c, along)))
        .collect();
    let clear = body.len() == 8
        && body.iter().all(|&(c, _)| {
            terrain.sealed(c.x, c.z)
                && !footprints.contains(c.x, c.z)
                && terrain.ground_y(c.x, c.z) == ground_y
                && c.top(chunk)
                    .is_some_and(|(y, b)| y == ground_y && kind(b) == Kind::Solid)
        });
    if !clear || ground_y + 3 > world_max_y() {
        return;
    }
    let paint = [
        BROWN_TERRACOTTA,
        GRAY_TERRACOTTA,
        RED_TERRACOTTA,
        BLACK_CONCRETE,
    ][(h >> 24) as usize % 4];
    for &(c, along) in &body {
        c.set(chunk, ground_y + 1, paint);
        if along == -1 || along == 0 {
            c.set(chunk, ground_y + 2, TINTED_GLASS);
        } else if (h >> 28).is_multiple_of(2) {
            c.set(chunk, ground_y + 2, MOSS_CARPET);
        }
    }
}

/// Grass, tall grass or a dead bush at `y`, in `percent` of the cases it is asked.
fn grow(chunk: &mut ChunkToModify, col: Column, y: i32, h: u64, percent: u64) {
    if h % 100 >= percent || col.get(chunk, y).is_some() {
        return;
    }
    match (h >> 7) % 10 {
        0..=5 => col.set(chunk, y, GRASS),
        6..=8 if y < world_max_y() => {
            col.set(chunk, y, TALL_GRASS_BOTTOM);
            col.set(chunk, y + 1, TALL_GRASS_TOP);
        }
        _ => col.set(chunk, y, DEAD_BUSH),
    }
}

/// The cracked or mossy variant some of a material's blocks weather into.
fn weathered(block: Block, h: u64) -> Option<Block> {
    let roll = h % 100;
    let (variant, share) = match block {
        STONE_BRICKS if roll < 30 => (CRACKED_STONE_BRICKS, 30),
        STONE_BRICKS => (MOSSY_STONE_BRICKS, 55),
        STONE_BRICK_STAIRS => (MOSSY_STONE_BRICK_STAIRS, 35),
        STONE_BRICK_SLAB => (MOSSY_STONE_BRICK_SLAB, 35),
        STONE_BRICK_WALL => (MOSSY_STONE_BRICK_WALL, 35),
        COBBLESTONE => (MOSSY_COBBLESTONE, 40),
        COBBLESTONE_STAIRS => (MOSSY_COBBLESTONE_STAIRS, 35),
        COBBLESTONE_SLAB => (MOSSY_COBBLESTONE_SLAB, 35),
        COBBLESTONE_WALL => (MOSSY_COBBLESTONE_WALL, 35),
        DEEPSLATE_BRICKS => (CRACKED_DEEPSLATE_BRICKS, 40),
        DEEPSLATE_TILES => (CRACKED_DEEPSLATE_TILES, 40),
        POLISHED_BLACKSTONE_BRICKS => (CRACKED_POLISHED_BLACKSTONE_BRICKS, 40),
        NETHER_BRICK => (CRACKED_NETHER_BRICKS, 40),
        // Smooth stone facing breaks back down to rubble stone.
        STONE | SMOOTH_STONE | POLISHED_ANDESITE if roll < 12 => (COBBLESTONE, 12),
        STONE | SMOOTH_STONE | POLISHED_ANDESITE => (MOSSY_COBBLESTONE, 18),
        // Pale render and stone goes dirty and rough.
        WHITE_CONCRETE | SMOOTH_QUARTZ | QUARTZ_BLOCK if roll < 18 => (CALCITE, 18),
        WHITE_CONCRETE | SMOOTH_QUARTZ | QUARTZ_BLOCK => (DIORITE, 30),
        WHITE_TERRACOTTA => (CALCITE, 22),
        // Concrete spalls down to its aggregate.
        LIGHT_GRAY_CONCRETE if roll < 18 => (ANDESITE, 18),
        LIGHT_GRAY_CONCRETE => (TUFF, 28),
        GRAY_CONCRETE if roll < 16 => (TUFF, 16),
        GRAY_CONCRETE => (COBBLESTONE, 24),
        BRICK if roll < 14 => (GRANITE, 14),
        BRICK => (COBBLESTONE, 22),
        SMOOTH_SANDSTONE => (SANDSTONE, 40),
        OAK_PLANKS => (SPRUCE_PLANKS, 25),
        TERRACOTTA => (COARSE_DIRT, 12),
        _ => return None,
    };
    (roll < share).then_some(variant)
}

/// A prop's block after the years: a pure function of the position, so cells agree.
pub(super) fn decayed(
    placed: BlockWithProperties,
    x: i32,
    y: i32,
    z: i32,
    solid: bool,
) -> Option<BlockWithProperties> {
    let h = coord_hash(x ^ y.wrapping_mul(0x9E37), z ^ y.wrapping_mul(0x79B9));
    let roll = (h >> 16) % 100;
    match kind(placed.block) {
        Kind::Light => return None,
        Kind::Glass => return (roll < if solid { 50 } else { 25 }).then_some(placed),
        Kind::Thin => return (solid || roll < 85).then_some(placed),
        Kind::Solid | Kind::Shaped => {}
        _ => return Some(placed),
    }
    if !solid && roll < 6 {
        return None;
    }
    if kind(placed.block) == Kind::Solid && placed.properties.is_none() {
        let patch = patch_noise(
            x.wrapping_add(y.wrapping_mul(5)),
            z.wrapping_sub(y.wrapping_mul(3)),
            3,
            SALT_RUST,
        );
        let swap = if solid {
            (patch < 0.08).then_some(MOSS_BLOCK)
        } else {
            (patch < 0.4).then_some(match h % 4 {
                0 => ORANGE_TERRACOTTA,
                1 => BROWN_CONCRETE,
                2 => TERRACOTTA,
                _ => BROWN_TERRACOTTA,
            })
        };
        if let Some(block) = swap {
            return Some(BlockWithProperties::simple(block));
        }
    }
    Some(match weathered(placed.block, h >> 24) {
        Some(block) => BlockWithProperties::from_arc(block, placed.properties),
        None => placed,
    })
}

fn rubble(h: u64) -> Block {
    match h % 6 {
        0 | 1 => COBBLESTONE,
        2 => MOSSY_COBBLESTONE,
        3 => GRAVEL,
        4 => ANDESITE,
        _ => COBBLESTONE_SLAB,
    }
}

/// Lays snow over the column's top, buries its small plants, and freezes open water. Snow
/// falls on through the cells marked transparent to it, the lift carriers, and settles again
/// on whatever lies under them.
fn snow_over(
    chunk: &mut ChunkToModify,
    col: Column,
    ground_y: i32,
    terrain: &Terrain,
    bare: Option<Block>,
) {
    let Some((mut y, block)) = col.top(chunk) else {
        return;
    };
    snow_on(chunk, col, ground_y, terrain, bare, y, block, true);
    let Some(see_through) = terrain.transparent_to_snow.get_column((col.x, col.z)) else {
        return;
    };
    while see_through.get(y) {
        // Down through the marked cells, then through the air under them.
        while see_through.get(y) {
            y -= 1;
        }
        let mut open = false;
        let block = loop {
            if y < min_y() {
                return;
            }
            match col.get(chunk, y) {
                Some(b) if kind(b) != Kind::Air => break b,
                _ => {
                    open = true;
                    y -= 1;
                }
            }
        };
        snow_on(chunk, col, ground_y, terrain, bare, y, block, open);
    }
}

/// Snows on `block` at `top`, the highest the snow reaches in the column. `open` says whether
/// the cell above is empty, as it is at the top; else a marked cell fills it, and there is
/// no room for a layer of snow.
#[allow(clippy::too_many_arguments)]
fn snow_on(
    chunk: &mut ChunkToModify,
    col: Column,
    ground_y: i32,
    terrain: &Terrain,
    bare: Option<Block>,
    top: i32,
    block: Block,
    open: bool,
) {
    let on_ground = top <= ground_y + 1;
    match kind(block) {
        Kind::Water => {
            if terrain.freezes(col.x, col.z) {
                col.set(chunk, top, ICE);
            }
        }
        Kind::Plant => {
            col.set(chunk, top, snow_layer(col, on_ground, false));
            snowy_ground(chunk, col, top - 1, true);
        }
        Kind::TallPlant => {
            let lower = col.get(chunk, top - 1);
            let at = if lower == Some(block) || lower.is_some_and(|b| kind(b) == Kind::TallPlant) {
                col.set(chunk, top, AIR);
                top - 1
            } else {
                top
            };
            col.set(chunk, at, snow_layer(col, on_ground, false));
            snowy_ground(chunk, col, at - 1, true);
        }
        Kind::Leaves | Kind::Solid | Kind::Shaped if top < world_max_y() => {
            if on_ground && bare == Some(block) {
                return;
            }
            // Ploughed roads keep only scattered ridges of snow.
            let road = on_ground && terrain.sealed(col.x, col.z);
            if road && patch_noise(col.x, col.z, 3, SALT_PLOW) < 0.92 {
                return;
            }
            if kind(block) == Kind::Shaped
                && !full_top(col.properties(chunk, top, block).as_deref())
            {
                // Snow slides off a bottom slab or stair, so most such roofs turn white.
                if patch_noise(col.x, col.z, 10, SALT_ROOF) < WHITE_ROOF_SHARE {
                    if let Some(white) = whitened(block) {
                        col.swap(chunk, top, white);
                    }
                }
                return;
            }
            let thin = road || kind(block) == Kind::Leaves;
            if open {
                col.set(chunk, top + 1, snow_layer(col, on_ground, thin));
            }
            snowy_ground(chunk, col, top, open);
        }
        _ => {}
    }
}

/// Whether a slab or stair has the full top face snow needs: a top or double slab, or a
/// stair in the upper half. Without a state it is a bottom one.
fn full_top(props: Option<&Value>) -> bool {
    let Some(Value::Compound(map)) = props else {
        return false;
    };
    let is = |key: &str, values: &[&str]| matches!(map.get(key), Some(Value::String(v)) if values.contains(&v.as_str()));
    is("type", &["top", "double"]) || is("half", &["top"])
}

/// The white slab or stair a bottom one turns into under snow.
fn whitened(block: Block) -> Option<Block> {
    let name = block.try_name()?;
    if name.ends_with("_stairs") {
        Some(SMOOTH_QUARTZ_STAIRS)
    } else if name.ends_with("_slab") {
        Some(SMOOTH_QUARTZ_SLAB)
    } else {
        None
    }
}

/// Snow one to four eighths deep on open ground, drifting in patches; roofs, crowns and
/// roads hold a thinner coat.
fn snow_layer(col: Column, on_ground: bool, thin: bool) -> Block {
    let drift = patch_noise(col.x, col.z, 20, SALT_DEPTH);
    let eighths = if thin {
        1
    } else if on_ground {
        1 + (drift * 3.99) as usize
    } else {
        1 + usize::from(drift > 0.6)
    };
    SNOW_LAYERS[eighths - 1]
}

/// Grass and podzol under snow turn to their snowy variants, which the game only does on
/// a block update. Farmland, paths and mud sit lower than a full block, which snow needs,
/// so they turn to dirt. Without room for a layer over it, `y` turns to snow itself.
fn snowy_ground(chunk: &mut ChunkToModify, col: Column, y: i32, layered: bool) {
    let snowy = match col.get(chunk, y) {
        Some(GRASS_BLOCK | PODZOL | FARMLAND | DIRT_PATH | MUD) if !layered => SNOW_BLOCK,
        Some(GRASS_BLOCK) => SNOWY_GRASS_BLOCK,
        Some(PODZOL) => SNOWY_PODZOL,
        Some(FARMLAND | DIRT_PATH | MUD) => DIRT,
        _ => return,
    };
    col.set(chunk, y, snowy);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block_definitions::{
        GLASS, GLASS_PANE, LANTERN, OAK_LEAVES, OAK_STAIRS, SNOW_BLOCK, STONE,
    };

    #[test]
    fn props_rust_and_models_only_weather() {
        let count = |block: Block, solid: bool| {
            let (mut kept, mut gone, mut changed) = (0, 0, 0);
            for i in 0..4000 {
                let (x, y, z) = (i % 20, i / 400, i / 20 % 20);
                match decayed(BlockWithProperties::simple(block), x, y, z, solid) {
                    None => gone += 1,
                    Some(b) if b.block == block => kept += 1,
                    Some(_) => changed += 1,
                }
            }
            (kept, gone, changed)
        };
        let (kept, gone, changed) = count(BLACK_CONCRETE, false);
        assert!(kept > 1500 && (100..500).contains(&gone) && changed > 800);
        let (kept, gone, changed) = count(BLACK_CONCRETE, true);
        assert!(kept > 3000 && gone == 0 && changed > 50);
        assert_eq!(count(LANTERN, true).1, 4000);
        assert!(count(GLASS, false).1 > 2500);
    }

    #[test]
    fn blocks_sort_into_what_snow_and_ruin_do_with_them() {
        assert_eq!(kind(AIR), Kind::Air);
        assert_eq!(kind(crate::block_definitions::WATER), Kind::Water);
        assert_eq!(kind(SNOW_BLOCK), Kind::Snowy);
        assert_eq!(kind(ICE), Kind::Snowy);
        assert_eq!(kind(GRASS), Kind::Plant);
        assert_eq!(kind(TALL_GRASS_TOP), Kind::TallPlant);
        assert_eq!(kind(OAK_LEAVES), Kind::Leaves);
        assert_eq!(kind(GLASS), Kind::Glass);
        assert_eq!(kind(GLASS_PANE), Kind::Glass);
        assert_eq!(kind(LANTERN), Kind::Light);
        assert_eq!(kind(STONE), Kind::Solid);
        assert_eq!(kind(OAK_STAIRS), Kind::Shaped);
        assert_eq!(kind(crate::block_definitions::COBBLESTONE_WALL), Kind::Thin);
        assert_eq!(
            kind(crate::block_definitions::LIGHT_BLUE_CONCRETE),
            Kind::Solid
        );
    }

    #[test]
    fn snow_is_never_deeper_than_half_a_block() {
        for x in 0..200 {
            let col = Column {
                lx: 0,
                lz: 0,
                x,
                z: x * 7,
            };
            let depth = SNOW_LAYERS
                .iter()
                .position(|&b| b == snow_layer(col, true, false))
                .unwrap();
            assert!(depth < 4);
            assert_eq!(snow_layer(col, true, true), SNOW_LAYERS[0]);
        }
    }

    fn chunk_with(blocks: &[(i32, Block)]) -> ChunkToModify {
        let mut chunk = ChunkToModify::default();
        for &(y, b) in blocks {
            chunk.set_block(3, y, 4, b);
        }
        chunk
    }

    fn terrain_without_ground<'a>(
        overrides: &'a crate::world_editor::ColumnYs,
        transparent_to_snow: &'a WorldColumnBitVec,
    ) -> Terrain<'a> {
        Terrain {
            ground: None,
            origin: (0, 0),
            overrides,
            sealed: None,
            sunk: None,
            transparent_to_snow,
        }
    }

    #[test]
    fn snow_buries_grass_and_greys_nothing_it_cannot_sit_on() {
        let overrides = Default::default();
        let transparent_to_snow = WorldColumnBitVec::default();
        let terrain = terrain_without_ground(&overrides, &transparent_to_snow);
        let col = Column {
            lx: 3,
            lz: 4,
            x: 3,
            z: 4,
        };

        let mut chunk = chunk_with(&[(0, GRASS_BLOCK), (1, GRASS)]);
        snow_over(&mut chunk, col, 0, &terrain, None);
        assert_eq!(col.get(&chunk, 0), Some(SNOWY_GRASS_BLOCK));
        assert!(col.get(&chunk, 1).is_some_and(|b| kind(b) == Kind::Snowy));

        let mut chunk = chunk_with(&[
            (0, GRASS_BLOCK),
            (1, TALL_GRASS_BOTTOM),
            (2, TALL_GRASS_TOP),
        ]);
        snow_over(&mut chunk, col, 0, &terrain, None);
        assert_eq!(col.get(&chunk, 2), None);
        assert!(col.get(&chunk, 1).is_some_and(|b| kind(b) == Kind::Snowy));

        let mut chunk = chunk_with(&[(0, STONE), (1, GLASS_PANE)]);
        snow_over(&mut chunk, col, 0, &terrain, None);
        assert_eq!(col.get(&chunk, 2), None);

        let mut chunk = chunk_with(&[(0, crate::block_definitions::WATER)]);
        snow_over(&mut chunk, col, 0, &terrain, None);
        assert_eq!(col.get(&chunk, 0), Some(ICE));
    }

    #[test]
    fn a_ruin_keeps_its_ground_floor_and_loses_its_glass() {
        let col = Column {
            lx: 3,
            lz: 4,
            x: 3,
            z: 4,
        };
        let mut blocks: Vec<(i32, Block)> = vec![(0, STONE)];
        for y in 1..=30 {
            blocks.push((
                y,
                if y.rem_euclid(3) == 0 {
                    GLASS
                } else {
                    STONE_BRICKS
                },
            ));
        }
        for decay in [Decay::Shell, Decay::Roofless, Decay::Broken, Decay::Fallen] {
            for wall in [true, false] {
                let mut chunk = chunk_with(&blocks);
                let plan = RuinPlan {
                    decay,
                    wall,
                    eave: 30,
                    top: 30,
                    key: 0,
                };
                ruin_building(&mut chunk, col, 0, plan, &mut Vec::new());
                assert_eq!(col.get(&chunk, 0), Some(STONE));
                assert!(
                    (1..=30).all(|y| col.get(&chunk, y) != Some(GLASS) || col.hash(y) % 100 >= 85)
                );
                let top = col.top(&chunk).unwrap().0;
                assert!((1..=33).contains(&top), "{decay:?} {wall} {top}");
            }
        }
    }

    /// Stands a block of `size` by `size` at the origin of a chunk and maps its footprint.
    pub(super) fn square_building(
        size: i32,
        height: i32,
    ) -> (ChunkToModify, Vec<(Column, i32)>, CoordinateBitmap) {
        let bbox = crate::coordinate_system::cartesian::XZBBox::rect_from_min_max(-64, -64, 64, 64)
            .unwrap();
        let mut footprints = CoordinateBitmap::new(&bbox);
        let mut chunk = ChunkToModify::default();
        for x in 2..2 + size {
            for z in 2..2 + size {
                footprints.set(x, z);
                let wall = x == 2 || z == 2 || x == 1 + size || z == 1 + size;
                for y in 0..=height {
                    if wall || y == height || y == 0 {
                        chunk.set_block(x as u8, y, z as u8, STONE_BRICKS);
                    }
                }
            }
        }
        let columns = (0..16u8)
            .flat_map(|lz| (0..16u8).map(move |lx| (lx, lz)))
            .map(|(lx, lz)| {
                (
                    Column {
                        lx,
                        lz,
                        x: i32::from(lx),
                        z: i32::from(lz),
                    },
                    0,
                )
            })
            .collect();
        (chunk, columns, footprints)
    }

    pub(super) fn tops_of(chunk: &ChunkToModify, footprints: &CoordinateBitmap) -> RegionTops {
        let mut tops = RegionTops::default();
        tops.add_region((0, 0), std::iter::once(((0, 0), chunk)), footprints, None);
        tops
    }

    #[test]
    fn a_building_askew_to_the_grid_has_one_corner() {
        let bbox = crate::coordinate_system::cartesian::XZBBox::rect_from_min_max(-64, -64, 64, 64)
            .unwrap();
        let mut footprints = CoordinateBitmap::new(&bbox);
        // A square turned 45 degrees: every cell on its lower left edge is a corner of its own
        // to a walk that only steps straight.
        let cells: Vec<(i32, i32)> = (-12i32..=12)
            .flat_map(|x| (-12i32..=12).map(move |z| (x, z)))
            .filter(|(x, z)| x.abs() + z.abs() <= 12)
            .collect();
        for &(x, z) in &cells {
            footprints.set(x, z);
        }
        let corner = building_corner(&footprints, 0, 0);
        for &(x, z) in &cells {
            assert_eq!(building_corner(&footprints, x, z), corner, "from {x},{z}");
        }
    }

    #[test]
    fn a_corner_walk_keeps_to_its_own_side_of_a_street() {
        let bbox = crate::coordinate_system::cartesian::XZBBox::rect_from_min_max(-64, -64, 64, 64)
            .unwrap();
        let mut footprints = CoordinateBitmap::new(&bbox);
        // One building, and another across a five-block street off its corner.
        for x in 10..=20 {
            for z in 10..=20 {
                footprints.set(x, z);
            }
        }
        for x in 0..=9 {
            for z in 0..=4 {
                footprints.set(x, z);
            }
        }
        for x in 10..=20 {
            for z in 10..=20 {
                assert_eq!(building_corner(&footprints, x, z), (10, 10), "from {x},{z}");
            }
        }
        assert_eq!(building_corner(&footprints, 9, 4), (0, 0));
    }

    #[test]
    fn a_building_has_one_corner_and_one_plan_all_across() {
        let (chunk, columns, footprints) = square_building(10, 20);
        let plans = plan_ruins(&columns, &footprints, &tops_of(&chunk, &footprints), None);
        assert!(plans[0][0].is_none());
        for z in 2..12 {
            for x in 2..12 {
                assert_eq!(building_corner(&footprints, x, z), (2, 2));
                let plan = plans[z as usize][x as usize].unwrap();
                assert_eq!(plan.wall, x == 2 || z == 2 || x == 11 || z == 11);
                assert_eq!(plan.eave, 20);
            }
        }
    }

    #[test]
    fn ruins_weather_the_mapped_wall_without_changing_the_roof_plan() {
        let (mut chunk, columns, footprints) = square_building(10, 20);
        chunk.set_block(6, 25, 6, STONE_BRICKS);
        chunk.set_block(1, 0, 7, GRASS_BLOCK);
        chunk.set_block(1, 4, 6, GLASS);
        let mut outlines = CoordinateBitmap::new(
            &crate::coordinate_system::cartesian::XZBBox::rect_from_min_max(-64, -64, 64, 64)
                .unwrap(),
        );
        outlines.set(1, 6);
        outlines.set(1, 7);
        let original = plan_ruins(&columns, &footprints, &tops_of(&chunk, &footprints), None);
        let mut tops = RegionTops::default();
        tops.add_region(
            (0, 0),
            std::iter::once(((0, 0), &chunk)),
            &footprints,
            Some(&outlines),
        );
        let styled = plan_ruins(&columns, &footprints, &tops, None);
        let wall = styled[6][1].expect("the mapped wall stands on the polygon edge");
        assert!(original[6][1].is_none() && wall.wall);
        assert!(styled[7][1].is_none(), "bare ground keeps its own plan");
        let inside = styled[6][6].unwrap();
        let was = original[6][6].unwrap();
        assert_eq!(
            (inside.eave, inside.top, inside.wall),
            (was.eave, was.top, was.wall)
        );
        assert_eq!(inside.decay, was.decay);
    }

    #[test]
    fn a_ruin_keeps_its_walls_above_what_is_left_inside() {
        let (mut chunk, columns, footprints) = square_building(10, 20);
        let at = |x: u8, z: u8| {
            columns
                .iter()
                .find(|(c, _)| c.lx == x && c.lz == z)
                .unwrap()
                .0
        };
        let plan = |wall| RuinPlan {
            decay: Decay::Roofless,
            wall,
            eave: 20,
            top: 20,
            key: 0,
        };
        let (wall, inside) = (at(2, 6), at(6, 6));
        ruin_building(&mut chunk, wall, 0, plan(true), &mut Vec::new());
        ruin_building(&mut chunk, inside, 0, plan(false), &mut Vec::new());
        let wall_top = wall.top(&chunk).unwrap().0;
        assert!(wall_top >= 17, "the wall came down to {wall_top}");
        // The roof slab over the inside has gone.
        assert_eq!(inside.get(&chunk, 20), None);
        let _ = footprints;
    }

    #[test]
    fn towers_stay_on_the_skyline_however_far_gone() {
        let col = Column {
            lx: 3,
            lz: 4,
            x: 3,
            z: 4,
        };
        let plan = RuinPlan {
            decay: Decay::Fallen,
            wall: true,
            eave: 100,
            top: 100,
            key: 0,
        };
        assert!(standing_height(col, 100, 0, plan) >= 55);
        assert!(standing_height(col, 20, 0, plan) <= 10);
    }

    #[test]
    fn a_heap_lies_highest_against_the_wall() {
        let col = Column {
            lx: 3,
            lz: 4,
            x: 3,
            z: 4,
        };
        for d in 1..=RUBBLE_REACH {
            assert!(heap_height(col, d, Decay::Fallen) <= RUBBLE_REACH + 1 - d);
        }
        // A heap stops at what is in the way, and only its top is ever a slab.
        let mut chunk = chunk_with(&[(0, STONE), (3, STONE_BRICKS)]);
        pile_up(&mut chunk, col, 1, 4, None, 7, &mut Vec::new());
        assert!(col.get(&chunk, 1).is_some());
        assert!(col.get(&chunk, 2).is_some());
        assert_eq!(col.get(&chunk, 3), Some(STONE_BRICKS));
        assert_eq!(col.get(&chunk, 4), None);
    }

    #[test]
    fn eaves_come_down_with_the_wall_under_them() {
        let bbox = crate::coordinate_system::cartesian::XZBBox::rect_from_min_max(-64, -64, 64, 64)
            .unwrap();
        let mut footprints = CoordinateBitmap::new(&bbox);
        footprints.set(4, 4);
        let at = |x: u8, z: u8| Column {
            lx: x,
            lz: z,
            x: i32::from(x),
            z: i32::from(z),
        };
        let (wall, eave) = (at(4, 4), at(3, 4));
        let columns: Vec<(Column, i32)> = (0..16u8)
            .flat_map(|lz| (0..16u8).map(move |lx| (at(lx, lz), 0)))
            .collect();
        let standing = |height: i32| {
            let mut chunk = ChunkToModify::default();
            for y in 0..=height {
                wall.set(&mut chunk, y, STONE_BRICKS);
            }
            eave.set(&mut chunk, 0, STONE);
            eave.set(&mut chunk, 12, STONE_BRICK_SLAB);
            chunk
        };
        // The wall stood to 12 and has come down to 6: the slab hanging off it goes.
        let mut chunk = standing(12);
        let plans = plan_ruins(&columns, &footprints, &tops_of(&chunk, &footprints), None);
        for y in 7..=12 {
            wall.set(&mut chunk, y, AIR);
        }
        drop_overhangs(&mut chunk, eave, 0, &plans);
        assert_eq!(eave.get(&chunk, 12), None);
        assert_eq!(eave.get(&chunk, 0), Some(STONE));

        // Beside a wall still standing that high it stays.
        let mut chunk = standing(12);
        let plans = plan_ruins(&columns, &footprints, &tops_of(&chunk, &footprints), None);
        drop_overhangs(&mut chunk, eave, 0, &plans);
        assert_eq!(eave.get(&chunk, 12), Some(STONE_BRICK_SLAB));

        // A trunk standing on the ground beside a fallen wall is no overhang.
        let mut chunk = standing(12);
        for y in 1..=12 {
            eave.set(&mut chunk, y, OAK_LOG);
        }
        let plans = plan_ruins(&columns, &footprints, &tops_of(&chunk, &footprints), None);
        for y in 7..=12 {
            wall.set(&mut chunk, y, AIR);
        }
        drop_overhangs(&mut chunk, eave, 0, &plans);
        assert_eq!(eave.get(&chunk, 12), Some(OAK_LOG));
    }

    #[test]
    fn modern_materials_weather_too_and_stay_full_blocks() {
        for block in [WHITE_CONCRETE, LIGHT_GRAY_CONCRETE, GRAY_CONCRETE, BRICK] {
            let turned: Vec<Block> = (0..100u64).filter_map(|h| weathered(block, h)).collect();
            assert!(!turned.is_empty() && turned.len() < 60, "{turned:?}");
            assert!(turned.iter().all(|&b| kind(b) == Kind::Solid));
        }
    }

    #[test]
    fn fire_burns_only_where_nothing_can_catch() {
        let col = Column {
            lx: 3,
            lz: 4,
            x: 3,
            z: 4,
        };
        let chunk = chunk_with(&[(0, STONE)]);
        assert!(fire_fits(&chunk, col, 1));

        // Planks beside the fire, or a crown four blocks over it, keep it away.
        let mut chunk = chunk_with(&[(0, STONE)]);
        chunk.set_block(4, 2, 4, crate::block_definitions::OAK_PLANKS);
        assert!(!fire_fits(&chunk, col, 1));
        let chunk = chunk_with(&[(0, STONE), (6, OAK_LEAVES)]);
        assert!(!fire_fits(&chunk, col, 1));

        // At the chunk's edge the neighbours cannot be read, so no fire.
        let edge = Column {
            lx: 0,
            lz: 4,
            x: 0,
            z: 4,
        };
        assert!(!fire_fits(&chunk_with(&[(0, STONE)]), edge, 1));
    }

    #[test]
    fn a_fire_is_lit_only_after_the_vines_have_grown() {
        let col = Column {
            lx: 3,
            lz: 4,
            x: 3,
            z: 4,
        };
        let spot = FireSpot { col, y: 1, h: 0 };
        let mut chunk = chunk_with(&[(0, STONE)]);
        light_fire(&mut chunk, spot);
        assert_eq!(col.get(&chunk, 1), Some(NETHERRACK));
        assert_eq!(col.get(&chunk, 2), Some(FIRE));
        assert_eq!(kind(FIRE), Kind::Light);

        // A vine hung beside it after the spot was kept leaves rubble there instead.
        let mut chunk = chunk_with(&[(0, STONE)]);
        chunk.set_block(4, 3, 4, VINES[3]);
        light_fire(&mut chunk, spot);
        assert_eq!(col.get(&chunk, 1), Some(rubble(0)));
        assert_eq!(col.get(&chunk, 2), None);
    }

    #[test]
    fn snow_rests_only_on_full_slabs_and_upper_stairs() {
        let overrides = Default::default();
        let transparent_to_snow = Default::default();
        let terrain = terrain_without_ground(&overrides, &transparent_to_snow);
        let col = Column {
            lx: 3,
            lz: 4,
            x: 3,
            z: 4,
        };
        let state = |key: &str, value: &str| {
            let mut map = std::collections::HashMap::new();
            map.insert(key.to_string(), Value::String(value.to_string()));
            Some(Value::Compound(map))
        };
        let covered =
            |chunk: &ChunkToModify| col.get(chunk, 6).is_some_and(|b| kind(b) == Kind::Snowy);

        for (block, props) in [
            (STONE_BRICK_SLAB, state("type", "top")),
            (STONE_BRICK_SLAB, state("type", "double")),
            (STONE_BRICK_STAIRS, state("half", "top")),
        ] {
            let mut chunk = chunk_with(&[(0, STONE)]);
            chunk.set_block_with_properties(3, 5, 4, BlockWithProperties::new(block, props));
            snow_over(&mut chunk, col, 0, &terrain, None);
            assert!(covered(&chunk));
        }

        // A bottom stair holds no snow; it turns white, or stays bare, keeping its facing.
        let stair = state("half", "bottom");
        let mut chunk = chunk_with(&[(0, STONE)]);
        chunk.set_block_with_properties(
            3,
            5,
            4,
            BlockWithProperties::new(STONE_BRICK_STAIRS, stair.clone()),
        );
        snow_over(&mut chunk, col, 0, &terrain, None);
        assert!(!covered(&chunk));
        assert!(matches!(
            col.get(&chunk, 5),
            Some(STONE_BRICK_STAIRS | SMOOTH_QUARTZ_STAIRS)
        ));
        assert_eq!(
            col.properties(&chunk, 5, STONE_BRICK_STAIRS).as_deref(),
            stair.as_ref()
        );

        // A slab without a state is a bottom one.
        let mut chunk = chunk_with(&[(0, STONE), (5, STONE_BRICK_SLAB)]);
        snow_over(&mut chunk, col, 0, &terrain, None);
        assert!(!covered(&chunk));
    }

    #[test]
    fn snow_on_a_field_turns_its_farmland_to_dirt() {
        let overrides = Default::default();
        let transparent_to_snow = Default::default();
        let terrain = terrain_without_ground(&overrides, &transparent_to_snow);
        let col = Column {
            lx: 3,
            lz: 4,
            x: 3,
            z: 4,
        };
        let mut chunk = chunk_with(&[(0, FARMLAND), (1, crate::block_definitions::WHEAT)]);
        snow_over(&mut chunk, col, 0, &terrain, None);
        assert_eq!(col.get(&chunk, 0), Some(DIRT));
        assert!(col.get(&chunk, 1).is_some_and(|b| kind(b) == Kind::Snowy));
    }

    #[test]
    fn snow_falls_through_a_lift_cabin_onto_the_ground() {
        let overrides = Default::default();
        let col = Column {
            lx: 3,
            lz: 4,
            x: 3,
            z: 4,
        };
        // A cabin: floor at 10, its air at 11 and 12, roof at 13.
        let cabin = [(0, GRASS_BLOCK), (10, STONE), (13, STONE)];
        let mut marked = WorldColumnBitVec::default();
        for y in 10..=13 {
            marked.set((col.x, y, col.z), true);
        }

        let terrain = terrain_without_ground(&overrides, &marked);
        let mut chunk = chunk_with(&cabin);
        snow_over(&mut chunk, col, 0, &terrain, None);
        assert!(col.get(&chunk, 14).is_some_and(|b| kind(b) == Kind::Snowy));
        assert_eq!(col.get(&chunk, 11), None, "no snow inside the cabin");
        assert_eq!(col.get(&chunk, 0), Some(SNOWY_GRASS_BLOCK));
        assert!(col.get(&chunk, 1).is_some_and(|b| kind(b) == Kind::Snowy));

        // Unmarked, the roof shelters the ground as any roof does.
        let unmarked = WorldColumnBitVec::default();
        let terrain = terrain_without_ground(&overrides, &unmarked);
        let mut chunk = chunk_with(&cabin);
        snow_over(&mut chunk, col, 0, &terrain, None);
        assert_eq!(col.get(&chunk, 0), Some(GRASS_BLOCK));
        assert_eq!(col.get(&chunk, 1), None);
    }

    #[test]
    fn ground_right_under_a_carrier_turns_to_snow() {
        let overrides = Default::default();
        let col = Column {
            lx: 3,
            lz: 4,
            x: 3,
            z: 4,
        };
        let mut marked = WorldColumnBitVec::default();
        marked.set((col.x, 1, col.z), true);
        let terrain = terrain_without_ground(&overrides, &marked);
        let mut chunk = chunk_with(&[(0, GRASS_BLOCK), (1, STONE)]);
        snow_over(&mut chunk, col, 0, &terrain, None);
        assert_eq!(col.get(&chunk, 1), Some(STONE));
        assert_eq!(col.get(&chunk, 0), Some(SNOW_BLOCK));
    }

    #[test]
    fn snow_leaves_a_blueprint_outline_bare() {
        use crate::block_definitions::LIGHT_BLUE_CONCRETE;
        let overrides = Default::default();
        let transparent_to_snow = WorldColumnBitVec::default();
        let terrain = terrain_without_ground(&overrides, &transparent_to_snow);
        let col = Column {
            lx: 3,
            lz: 4,
            x: 3,
            z: 4,
        };
        let mut chunk = chunk_with(&[(0, GRASS_BLOCK), (1, LIGHT_BLUE_CONCRETE)]);
        snow_over(&mut chunk, col, 0, &terrain, Some(LIGHT_BLUE_CONCRETE));
        assert_eq!(col.get(&chunk, 2), None);
        // The same block anywhere else, or in another mode, is snowed over.
        let mut roof = chunk_with(&[(0, GRASS_BLOCK), (5, LIGHT_BLUE_CONCRETE)]);
        snow_over(&mut roof, col, 0, &terrain, Some(LIGHT_BLUE_CONCRETE));
        assert!(col.get(&roof, 6).is_some_and(|b| kind(b) == Kind::Snowy));
        snow_over(&mut chunk, col, 0, &terrain, None);
        assert!(col.get(&chunk, 2).is_some_and(|b| kind(b) == Kind::Snowy));
    }

    #[test]
    fn weathered_stairs_keep_their_facing() {
        use crate::block_definitions::{
            create_stair_with_properties, StairFacing, StairShape, MOSSY_STONE_BRICK_STAIRS,
            STONE_BRICK_STAIRS,
        };
        let col = Column {
            lx: 3,
            lz: 4,
            x: 3,
            z: 4,
        };
        let mut chunk = ChunkToModify::default();
        let stair = create_stair_with_properties(
            STONE_BRICK_STAIRS,
            StairFacing::East,
            StairShape::Straight,
        );
        let props = stair.properties.clone();
        chunk.set_block_with_properties(3, 5, 4, stair);
        col.swap(&mut chunk, 5, MOSSY_STONE_BRICK_STAIRS);
        assert_eq!(col.get(&chunk, 5), Some(MOSSY_STONE_BRICK_STAIRS));
        let index = SectionToModify::index(3, 5, 4);
        assert_eq!(
            chunk.sections.get(0).unwrap().properties.get(&index),
            props.as_ref()
        );
    }

    #[test]
    fn weathering_turns_only_a_share_of_a_material() {
        let turned = (0..1000u64)
            .filter(|&h| weathered(STONE_BRICKS, h).is_some())
            .count();
        assert_eq!(turned, 550);
        assert_eq!(weathered(OAK_LOG, 0), None);
    }

    #[allow(clippy::type_complexity)]
    fn world(
        blocks: &[((i32, i32, i32), Block)],
    ) -> impl Fn(i32, i32, i32) -> Option<Option<(Block, Option<Arc<Value>>)>> {
        let map: std::collections::HashMap<_, _> = blocks.iter().copied().collect();
        move |x, y, z| {
            // Nothing is known past x = 100.
            (x < 100).then(|| map.get(&(x, y, z)).map(|&b| (b, None)))
        }
    }

    #[test]
    fn a_door_or_bed_half_alone_is_an_orphan() {
        use crate::block_definitions::{
            OAK_DOOR, OAK_DOOR_UPPER, RED_BED_NORTH_FOOT, RED_BED_NORTH_HEAD, RED_BED_SOUTH_HEAD,
        };
        let door = world(&[((5, 1, 5), OAK_DOOR), ((5, 2, 5), OAK_DOOR_UPPER)]);
        assert!(!is_orphan((5, 1, 5), &door));
        assert!(!is_orphan((5, 2, 5), &door));
        let lower = world(&[((5, 1, 5), OAK_DOOR)]);
        assert!(is_orphan((5, 1, 5), &lower));
        let upper = world(&[((5, 2, 5), OAK_DOOR_UPPER)]);
        assert!(is_orphan((5, 2, 5), &upper));

        // A north bed has its head at lower z than its foot.
        let bed = world(&[
            ((5, 1, 5), RED_BED_NORTH_FOOT),
            ((5, 1, 4), RED_BED_NORTH_HEAD),
        ]);
        assert!(!is_orphan((5, 1, 5), &bed));
        assert!(!is_orphan((5, 1, 4), &bed));
        let head = world(&[((5, 1, 4), RED_BED_NORTH_HEAD)]);
        assert!(is_orphan((5, 1, 4), &head));
        let foot = world(&[((5, 1, 5), RED_BED_NORTH_FOOT)]);
        assert!(is_orphan((5, 1, 5), &foot));
        // Another bed's head beside it is no partner.
        let wrong = world(&[
            ((5, 1, 5), RED_BED_NORTH_FOOT),
            ((5, 1, 4), RED_BED_SOUTH_HEAD),
        ]);
        assert!(is_orphan((5, 1, 5), &wrong));
        // A half whose partner stands where nothing is known stays.
        let edge = world(&[((99, 1, 5), RED_BED_NORTH_FOOT)]);
        assert!(is_orphan((99, 1, 5), &edge));
        let bed_east = world(&[((99, 1, 5), crate::block_definitions::RED_BED_EAST_FOOT)]);
        assert!(!is_orphan((99, 1, 5), &bed_east));
        assert!(is_paired(OAK_DOOR) && !is_paired(STONE));
    }

    #[test]
    fn a_building_decays_the_same_whichever_piece_sees_it() {
        // One building, x 0..20, cut by a piece edge: one piece sees x < 10, the other x >= 10.
        let cut = |lo: i32, hi: i32| {
            let bbox =
                crate::coordinate_system::cartesian::XZBBox::rect_from_min_max(lo, 0, hi, 20)
                    .unwrap();
            let mut fp = CoordinateBitmap::new(&bbox);
            for x in lo..=hi {
                for z in 0..=20 {
                    fp.set(x, z);
                }
            }
            fp
        };
        let (left, right) = (cut(0, 9), cut(10, 19));
        let mut ids = BuildingIds::default();
        for x in 0..20 {
            for z in 0..=20 {
                ids.claim(x, z, 2, 123_456_789_012);
            }
        }
        // Without ids the corner differs across the cut: the old bug.
        assert_ne!(
            building_key(None, &left, 5, 5),
            building_key(None, &right, 15, 5)
        );
        let key = |fp: &CoordinateBitmap, x, z| building_key(Some(&ids), fp, x, z);
        assert_eq!(key(&left, 5, 5), key(&right, 15, 5));
        assert_eq!(key(&left, 0, 0), key(&right, 19, 20));
        // So the building keeps one roll from end to end.
        assert_eq!(
            decay_of(key(&left, 5, 5), 5, 5),
            decay_of(key(&right, 15, 5), 5, 5)
        );
        // Another building rolls on its own id.
        assert_ne!(id_key(1), id_key(2));
    }

    #[test]
    fn overlapping_buildings_go_to_the_outline_then_the_lower_id() {
        let mut ids = BuildingIds::default();
        for (rank, id) in [(1, 5), (2, 9), (2, 7), (0, 1), (1, 2)] {
            ids.claim(0, 0, rank, id);
        }
        assert_eq!(ids.get(0, 0), Some(7));
        assert_eq!(ids.get(1, 0), None);
    }

    #[test]
    fn eaves_read_across_a_region_line() {
        let mut footprints = CoordinateBitmap::new(
            &crate::coordinate_system::cartesian::XZBBox::rect_from_min_max(500, 0, 520, 15)
                .unwrap(),
        );
        let (left, right) = (ChunkToModify::default(), ChunkToModify::default());
        let mut left = left;
        let mut right = right;
        // Chunk (31, 0) of region 0 and chunk (0, 0) of region 1 both hold a wall column.
        for (chunk, x) in [(&mut left, 511), (&mut right, 512)] {
            chunk.set_block((x & 15) as u8, 12, 3, STONE_BRICKS);
            footprints.set(x, 3);
        }
        let mut tops = RegionTops::default();
        tops.add_region((0, 0), std::iter::once(((31, 0), &left)), &footprints, None);
        assert_eq!(tops.get(512, 3), None);
        tops.add_region((1, 0), std::iter::once(((0, 0), &right)), &footprints, None);
        assert_eq!(tops.get(511, 3), Some(12));
        assert_eq!(tops.get(512, 3), Some(12));
        assert_eq!(tops.get(-1, 3), None);
    }

    #[test]
    fn a_plain_road_surface_is_one_block_everywhere_but_in_walls() {
        use crate::block_definitions::GRASS_BLOCK;
        use crate::coordinate_system::cartesian::XZBBox;
        let area = XZBBox::rect_from_xz_lengths(64.0, 64.0).unwrap();
        let llbbox = crate::coordinate_system::geographic::LLBBox::new(0.0, 0.0, 1.0, 1.0).unwrap();
        let mut walls = CoordinateBitmap::new(&area);
        walls.set(40, 40);
        let mut paths = CoordinateBitmap::new(&area);
        paths.set(30, 30);
        for surface in [GRAY_CONCRETE, GRAY_CONCRETE_POWDER, CYAN_TERRACOTTA] {
            let mut e = WorldEditor::new("unused".into(), &area, llbbox);
            e.set_mapped_paths(Arc::new(paths.clone()));
            for (x, z) in (10..20).flat_map(|x| (10..20).map(move |z| (x, z))) {
                e.set_block_absolute(GRASS_BLOCK, x, 1, z, None, None);
                e.set_block_absolute(GRAY_CONCRETE_POWDER, x, 2, z, None, None);
            }
            // A road over nothing, one by water, a wall of powder, and a walk.
            e.set_block_absolute(GRAY_CONCRETE_POWDER, 25, 5, 25, None, None);
            e.set_block_absolute(WATER, 20, 2, 15, None, None);
            e.set_block_absolute(GRAY_CONCRETE_POWDER, 40, 3, 40, None, None);
            e.set_block_absolute(GRAY_CONCRETE, 30, 2, 30, None, None);
            e.lay_road_surface(0, 0, surface, Some(&walls));
            assert_eq!(e.get_block_absolute(12, 2, 12), Some(surface));
            assert_eq!(e.get_block_absolute(40, 3, 40), Some(GRAY_CONCRETE_POWDER));
            // Powder neither falls nor lies by water.
            let safe = if surface == GRAY_CONCRETE_POWDER {
                GRAY_CONCRETE
            } else {
                surface
            };
            assert_eq!(e.get_block_absolute(25, 5, 25), Some(safe));
            assert_eq!(e.get_block_absolute(19, 2, 15), Some(safe));
            // A walk in the road's own grey would not show.
            let walk = if surface == GRAY_CONCRETE {
                POLISHED_ANDESITE
            } else {
                GRAY_CONCRETE
            };
            assert_eq!(e.get_block_absolute(30, 2, 30), Some(walk));
        }
    }

    #[test]
    fn a_street_is_level_from_kerb_to_kerb_and_still_climbs() {
        use crate::coordinate_system::cartesian::XZBBox;
        let area = XZBBox::rect_from_xz_lengths(64.0, 64.0).unwrap();
        let llbbox = crate::coordinate_system::geographic::LLBBox::new(0.0, 0.0, 1.0, 1.0).unwrap();
        let mut e = WorldEditor::new("unused".into(), &area, llbbox);
        // A road along x, 10..=14 across, pavement at z = 15, climbing a block at x = 30.
        for x in 5..50 {
            for z in 10..=15 {
                let level = 10 + i32::from(x >= 30);
                let y = match (x, z) {
                    (_, 12) if x < 20 => level + 1,  // a strip
                    (22..=24, 11..=12) => level - 1, // a pit
                    (_, 15) => level + 1,            // pavement a block up
                    _ => level,
                };
                e.register_road_surface_y(x, z, level);
                let block = if z == 15 { SMOOTH_STONE } else { GRAY_CONCRETE };
                e.set_block_absolute(block, x, y, z, None, None);
            }
        }
        // A walk a block up before a lawn stays, or the lawn would show its earth.
        for (x, z, y, block) in [
            (55, 10, 10, GRAY_CONCRETE),
            (55, 11, 11, SMOOTH_STONE),
            (55, 12, 11, GRASS_BLOCK),
        ] {
            e.register_road_surface_y(x, z, y);
            e.set_block_absolute(block, x, y, z, None, None);
        }
        e.level_street_strips(0, 0, None);
        assert_eq!(e.get_block_absolute(55, 11, 11), Some(SMOOTH_STONE));
        for x in 7..48 {
            let level = 10 + i32::from(x >= 30);
            for z in 10..=15 {
                assert!(e.get_block_absolute(x, level, z).is_some(), "{x},{z} low");
                assert_eq!(e.get_block_absolute(x, level + 1, z), None, "{x},{z} high");
            }
        }
    }

    #[test]
    fn a_street_that_rises_a_block_gets_a_half_step() {
        use crate::coordinate_system::cartesian::XZBBox;
        let area = XZBBox::rect_from_xz_lengths(64.0, 64.0).unwrap();
        let llbbox = crate::coordinate_system::geographic::LLBBox::new(0.0, 0.0, 1.0, 1.0).unwrap();
        let mut sealed = SealedSurfaceBitmap::new(&area);
        let mut walls = CoordinateBitmap::new(&area);
        walls.set(20, 12);
        let mut e = WorldEditor::new("unused".into(), &area, llbbox);
        for (x, z) in (10..30).flat_map(|x| (10..14).map(move |z| (x, z))) {
            // A road that climbs a block at x = 20; past z = 12 a pavement, not sealed.
            let y = if x < 20 { 1 } else { 2 };
            if z < 12 {
                sealed.set(x, z);
            }
            e.register_road_surface_y(x, z, y);
            let block = if z < 12 { GRAY_CONCRETE } else { SMOOTH_STONE };
            e.set_block_absolute(block, x, y, z, None, None);
        }
        // A road laid a block over its ground level, as on a cross slope, steps down too.
        for (x, y, z) in [(40, 1, 10), (41, 2, 10)] {
            sealed.set(x, z);
            e.register_road_surface_y(x, z, 1);
            e.set_block_absolute(GRAY_CONCRETE, x, y, z, None, None);
        }
        e.set_sealed_surface(Arc::new(sealed));
        e.slab_street_steps(0, 0, Some(&walls), false);
        assert_eq!(e.get_block_absolute(40, 2, 10), Some(GRAY_CONCRETE_SLAB));
        assert_eq!(e.get_block_absolute(19, 2, 10), Some(GRAY_CONCRETE_SLAB));
        // Nothing on the upper side, away from the step, on unsealed ground or at a wall.
        assert_eq!(e.get_block_absolute(20, 3, 10), None);
        assert_eq!(e.get_block_absolute(18, 2, 10), None);
        assert_eq!(e.get_block_absolute(19, 2, 13), None);
        assert_eq!(e.get_block_absolute(19, 2, 12), None);
    }

    #[test]
    fn a_fitted_road_climbing_a_block_a_cell_takes_stairs() {
        use crate::coordinate_system::cartesian::XZBBox;
        let area = XZBBox::rect_from_xz_lengths(64.0, 64.0).unwrap();
        let llbbox = crate::coordinate_system::geographic::LLBBox::new(0.0, 0.0, 1.0, 1.0).unwrap();
        let mut sealed = SealedSurfaceBitmap::new(&area);
        let mut e = WorldEditor::new("unused".into(), &area, llbbox);
        // Level to x = 20, then a block a cell up to x = 24.
        let height = |x: i32| 1 + (x - 20).clamp(0, 4);
        for x in 10..30 {
            sealed.set(x, 10);
            e.register_road_surface_y(x, 10, height(x));
            e.set_block_absolute(GRAY_CONCRETE, x, height(x), 10, None, None);
        }
        e.set_sealed_surface(Arc::new(sealed));
        e.slab_street_steps(0, 0, None, true);
        for x in 20..24 {
            let b = e.get_block_absolute(x, height(x) + 1, 10).unwrap();
            assert!(b.name().ends_with("_stairs"), "{x}: {}", b.name());
        }
        assert_eq!(e.get_block_absolute(19, 2, 10), None);
    }

    #[test]
    fn a_fitted_road_on_a_deck_above_the_ground_takes_half_steps() {
        use crate::coordinate_system::cartesian::XZBBox;
        let area = XZBBox::rect_from_xz_lengths(64.0, 64.0).unwrap();
        let llbbox = crate::coordinate_system::geographic::LLBBox::new(0.0, 0.0, 1.0, 1.0).unwrap();
        let mut sealed = SealedSurfaceBitmap::new(&area);
        let mut e = WorldEditor::new("unused".into(), &area, llbbox);
        for x in 10..30 {
            sealed.set(x, 10);
            let y = if x < 20 { 8 } else { 9 };
            e.set_block_absolute(STONE_BRICKS, x, y - 1, 10, None, None);
            e.set_block_absolute(GRAY_CONCRETE, x, y, 10, None, None);
        }
        e.set_sealed_surface(Arc::new(sealed));
        e.slab_street_steps(0, 0, None, true);
        assert!(e.get_block_absolute(19, 9, 10).is_some());
        assert_eq!(e.get_block_absolute(18, 9, 10), None);
    }
}
