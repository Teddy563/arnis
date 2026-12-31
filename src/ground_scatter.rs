//! Small rocks and bushes from bundled schematics outside towns: bushes on cropland and
//! grassland, rocks there and in woods and scrub, more of them on rugged ground. Each chunk
//! rolls once for each, seeded by its coordinates, and keeps its piece inside itself, so any
//! tile or One World piece builds the same. Mapped boulders are placed where they stand.

use std::sync::OnceLock;

use crate::args::Args;
use crate::block_definitions::{
    Block, BlockWithProperties, AIR, ANDESITE, ANDESITE_SLAB, ANDESITE_STAIRS, CALCITE, CARROTS,
    COARSE_DIRT, COBBLESTONE, DIORITE, DIORITE_STAIRS, DIRT, FARMLAND, GRANITE, GRANITE_STAIRS,
    GRASS_BLOCK, GRAVEL, MOSSY_COBBLESTONE, MOSSY_COBBLESTONE_SLAB, MOSSY_COBBLESTONE_STAIRS,
    MOSS_BLOCK, MOSS_CARPET, PODZOL, POLISHED_DIORITE_SLAB, POLISHED_GRANITE_SLAB, POTATOES,
    RED_SAND, RED_SANDSTONE, SAND, SANDSTONE, SMOOTH_BASALT, SMOOTH_RED_SANDSTONE_SLAB,
    SMOOTH_SANDSTONE_SLAB, SMOOTH_SANDSTONE_STAIRS, STONE, TUFF, WHEAT,
};
use crate::coordinate_system::cartesian::{XZBBox, XZPoint};
use crate::floodfill_cache::BuildingFootprintBitmap;
use crate::ground::Ground;
use crate::ground_decoration::{LOOSE_PLANTS, PLANT_LOWER_HALVES, STACKED_PLANT_PARTS};
use crate::land_cover::{
    LC_BARE, LC_BEACH, LC_BUILT_UP, LC_CROPLAND, LC_GRASSLAND, LC_SHRUBLAND, LC_TREE_COVER,
};
use crate::nature_args::{NatureArgs, STONES, STONE_LOCAL};
use crate::structures::schematic::{load_structure, place_structure, StructureSchematic};
use crate::trees::schematic::rotate_xz;
use crate::world_editor::WorldEditor;
use rand::RngExt;

const SALT: u64 = 0x5CA7_7E12_B0C4_0000;
const SALT_MAPPED: u64 = 0x5CA7_7E12_B0C4_0001;
/// Rock blocks a flat rock top may carry moss on.
const MOSSABLE: &[Block] = &[ANDESITE, TUFF, STONE, COBBLESTONE];
/// Ground a rock may also stand on where bare land or shores are picked.
const BARE_GROUND: &[Block] = &[SAND, RED_SAND, GRAVEL, STONE, SANDSTONE, RED_SANDSTONE];

/// Ground a bush may stand on.
const SOIL: &[Block] = &[GRASS_BLOCK, COARSE_DIRT, DIRT, FARMLAND, MOSS_BLOCK, PODZOL];
/// Ground a rock may stand on: farmers clear them off tilled fields.
const ROCK_SOIL: &[Block] = &[GRASS_BLOCK, COARSE_DIRT, DIRT, MOSS_BLOCK, PODZOL];
/// Crops a piece may stand in, besides loose plants.
const CROPS: &[Block] = &[WHEAT, CARROTS, POTATOES];
/// Most the ground may rise across a piece's base before it is left out.
const MAX_BASE_STEP: i32 = 2;
/// No further than a piece's halo, so every cell layout sees the same land cover.
const TOWN_REACH: i32 = 32;

macro_rules! bushes {
    ($($species:literal),*) => {
        [$(
            include_bytes!(concat!("../assets/structures/", $species, "bush1.schem")).as_slice(),
            include_bytes!(concat!("../assets/structures/", $species, "bush2.schem")).as_slice(),
            include_bytes!(concat!("../assets/structures/", $species, "bush3.schem")).as_slice(),
            include_bytes!(concat!("../assets/structures/", $species, "bush4.schem")).as_slice(),
            include_bytes!(concat!("../assets/structures/", $species, "bush5.schem")).as_slice(),
            include_bytes!(concat!("../assets/structures/", $species, "bush6.schem")).as_slice(),
        )*]
    };
}

static ROCK_BYTES: [&[u8]; 8] = [
    include_bytes!("../assets/structures/rock1.schem"),
    include_bytes!("../assets/structures/rock2.schem"),
    include_bytes!("../assets/structures/rock3.schem"),
    include_bytes!("../assets/structures/rock4.schem"),
    include_bytes!("../assets/structures/rock5.schem"),
    include_bytes!("../assets/structures/rock6.schem"),
    include_bytes!("../assets/structures/rock7.schem"),
    include_bytes!("../assets/structures/rock8.schem"),
];

// Ten species of six shapes; each has a short bark pole inside the leaves' decay
// distance, so the leaves survive in game.
static BUSH_BYTES: [&[u8]; 60] = bushes!(
    "acacia",
    "azalea",
    "birch",
    "cherry",
    "darkoak",
    "flowering_azalea",
    "jungle",
    "mangrove",
    "oak",
    "spruce"
);

fn parse_pool(bytes: &[&[u8]]) -> Vec<StructureSchematic> {
    bytes
        .iter()
        .map(|b| {
            load_structure(b)
                .expect("bundled scatter schematic")
                .base_anchored()
        })
        .collect()
}

fn rocks() -> &'static [StructureSchematic] {
    static POOL: OnceLock<Vec<StructureSchematic>> = OnceLock::new();
    POOL.get_or_init(|| parse_pool(&ROCK_BYTES))
}

fn bushes() -> &'static [StructureSchematic] {
    static POOL: OnceLock<Vec<StructureSchematic>> = OnceLock::new();
    POOL.get_or_init(|| parse_pool(&BUSH_BYTES))
}

/// The widest a resized rock gets, so it still stays inside its chunk.
const MAX_ROCK_WIDTH: i32 = 15;

/// Full block, slab and stairs of each of `STONES`, then calcite for `local`.
const FAMILIES: [(Block, Option<Block>, Option<Block>); 9] = [
    (ANDESITE, Some(ANDESITE_SLAB), Some(ANDESITE_STAIRS)),
    (TUFF, Some(ANDESITE_SLAB), Some(ANDESITE_STAIRS)),
    (GRANITE, Some(POLISHED_GRANITE_SLAB), Some(GRANITE_STAIRS)),
    (DIORITE, Some(POLISHED_DIORITE_SLAB), Some(DIORITE_STAIRS)),
    (
        SANDSTONE,
        Some(SMOOTH_SANDSTONE_SLAB),
        Some(SMOOTH_SANDSTONE_STAIRS),
    ),
    (RED_SANDSTONE, Some(SMOOTH_RED_SANDSTONE_SLAB), None),
    (SMOOTH_BASALT, None, None),
    (
        MOSSY_COBBLESTONE,
        Some(MOSSY_COBBLESTONE_SLAB),
        Some(MOSSY_COBBLESTONE_STAIRS),
    ),
    (CALCITE, None, None),
];
const CALCITE_FAMILY: usize = STONES.len();

/// The rocks at `percent` of their size, taken block by nearest block. Enlarged ones are
/// made of full blocks, as a slab or stair doubled would leave gaps.
fn sized_rocks(percent: u32) -> Vec<StructureSchematic> {
    let resize = |s: &StructureSchematic| {
        let widest = s.width.max(s.length);
        let k = (f64::from(percent) / 100.0).min(f64::from(MAX_ROCK_WIDTH) / f64::from(widest));
        let height = s.voxels.iter().map(|v| v.1).max().unwrap_or(0) + 1;
        let size = |n: i32| ((f64::from(n) * k).round() as i32).max(1);
        let at = |i: i32, n: i32| (((f64::from(i) + 0.5) / k) as i32).min(n - 1);
        let source: std::collections::HashMap<(i32, i32, i32), &BlockWithProperties> = s
            .voxels
            .iter()
            .map(|(x, y, z, b)| ((*x, *y, *z), b))
            .collect();
        let (width, length) = (size(s.width), size(s.length));
        let mut voxels = Vec::new();
        for y in 0..size(height) {
            for z in 0..length {
                for x in 0..width {
                    let from = (at(x, s.width), at(y, height), at(z, s.length));
                    let Some(&block) = source.get(&from) else {
                        continue;
                    };
                    let block = if percent > 100 {
                        full_block(block)
                    } else {
                        block.clone()
                    };
                    voxels.push((x, y, z, block));
                }
            }
        }
        StructureSchematic {
            width,
            length,
            voxels,
            anchor_x: 0,
            anchor_z: 0,
            max_extent: 0,
        }
        .base_anchored()
    };
    if percent == 100 {
        parse_pool(&ROCK_BYTES)
    } else {
        rocks().iter().map(resize).collect()
    }
}

/// A rock's slab or stair as the full block of its stone.
fn full_block(b: &BlockWithProperties) -> BlockWithProperties {
    if b.block == ANDESITE_SLAB || b.block == ANDESITE_STAIRS {
        BlockWithProperties::new(ANDESITE, None)
    } else {
        b.clone()
    }
}

/// The rock made of one stone, its slabs and stairs kept where the stone has them.
fn in_stone(s: &StructureSchematic, family: usize) -> StructureSchematic {
    let (full, slab, stairs) = FAMILIES[family];
    let voxels = s
        .voxels
        .iter()
        .map(|(x, y, z, b)| {
            let shaped = if b.block == ANDESITE_SLAB {
                slab
            } else if b.block == ANDESITE_STAIRS {
                stairs
            } else {
                None
            };
            let block = match shaped {
                Some(block) => BlockWithProperties::from_arc(block, b.properties.clone()),
                None => BlockWithProperties::new(full, None),
            };
            (*x, *y, *z, block)
        })
        .collect();
    StructureSchematic {
        voxels,
        width: s.width,
        length: s.length,
        anchor_x: s.anchor_x,
        anchor_z: s.anchor_z,
        max_extent: s.max_extent,
    }
}

/// The stones of the land at world block (x, z), a name once per share it gets.
fn local_stones(ground: &Ground, point: XZPoint, x: i32, z: i32) -> &'static [usize] {
    use crate::climate::Climate;
    use crate::ecoregion::EcoBiome::*;
    const ANDESITE_AT: usize = 0;
    const TUFF_AT: usize = 1;
    const GRANITE_AT: usize = 2;
    const DIORITE_AT: usize = 3;
    const SANDSTONE_AT: usize = 4;
    const RED_AT: usize = 5;
    const MOSSY_AT: usize = 7;
    let climate = ground.climate_at(point);
    let red = crate::terrain_surface::Rock::at(climate, x, z, |sx, sz| {
        ground.ecoregion(XZPoint::new(point.x + sx - x, point.z + sz - z))
    });
    if red == crate::terrain_surface::Rock::Red {
        return &[RED_AT];
    }
    let biome = ground.ecoregion(point).map(|e| e.biome);
    if matches!(climate, Climate::HotDesert | Climate::ColdDesert) || biome == Some(Desert) {
        &[SANDSTONE_AT]
    } else if biome == Some(Mediterranean) {
        &[
            DIORITE_AT,
            DIORITE_AT,
            CALCITE_FAMILY,
            CALCITE_FAMILY,
            ANDESITE_AT,
        ]
    } else if matches!(climate, Climate::Boreal | Climate::Tundra | Climate::IceCap)
        || matches!(biome, Some(Boreal | Tundra | MontaneGrassland))
    {
        &[GRANITE_AT, ANDESITE_AT]
    } else if matches!(
        biome,
        Some(TemperateBroadleaf | TemperateConifer | MoistTropical | TropicalConifer)
    ) {
        &[ANDESITE_AT, TUFF_AT, MOSSY_AT]
    } else {
        &[ANDESITE_AT, TUFF_AT]
    }
}

/// The stone the rock at (x, z) is made of; `None` for the classic mix as drawn.
fn stone_at(stone: u16, ground: Option<&Ground>, point: XZPoint, x: i32, z: i32) -> Option<usize> {
    if stone == 0 {
        return None;
    }
    let pick = crate::land_cover::coord_hash(x ^ 0x5709, z ^ 0x1E5) as usize;
    if stone == STONE_LOCAL {
        let list = local_stones(ground?, point, x, z);
        return Some(list[pick % list.len()]);
    }
    let list: Vec<usize> = (0..STONES.len())
        .filter(|i| stone & (1 << i) != 0)
        .collect();
    Some(list[pick % list.len()])
}

/// Voxel offsets from the anchor once the piece is turned `rot` quarter-turns,
/// as `place_structure` lays them out.
fn rotated_offsets(schem: &StructureSchematic, rot: u8) -> Vec<(i32, i32, i32)> {
    let (w, l) = (schem.width, schem.length);
    let (ax, az) = rotate_xz(schem.anchor_x, schem.anchor_z, w, l, rot);
    schem
        .voxels
        .iter()
        .map(|&(vx, vy, vz, _)| {
            let (rx, rz) = rotate_xz(vx, vz, w, l, rot);
            (rx - ax, vy, rz - az)
        })
        .collect()
}

/// Anchor positions within a chunk (0..16) that keep every offset inside it.
fn anchor_span(offsets: &[(i32, i32, i32)], pick: impl Fn(&(i32, i32, i32)) -> i32) -> (i32, i32) {
    let lo = offsets.iter().map(&pick).min().unwrap_or(0);
    let hi = offsets.iter().map(&pick).max().unwrap_or(0);
    (-lo, 15 - hi)
}

/// Rocks 8 blocks or more across.
fn is_large(schem: &StructureSchematic) -> bool {
    schem.width.max(schem.length) >= 8
}

/// What one chunk holds: the piece, its rotation and its anchor in world blocks.
fn chunk_piece(
    chunk_x: i32,
    chunk_z: i32,
    rock_density: f64,
    bush_density: f64,
    rugged: f64,
    big_rocks: u32,
    sized: &[StructureSchematic],
) -> Option<(&StructureSchematic, bool, u8, i32, i32)> {
    let mut rng = crate::deterministic_rng::coord_rng(chunk_x, chunk_z, SALT);
    // Both rolls are drawn either way, so one kind's flag never moves the other.
    let rock_roll = rng.random::<f64>();
    let bush_hit = rng.random::<f64>() < bush_density;
    // Rugged ground adds rocks only to chunks no bush rolled for.
    let rock_hit = rock_roll < rock_density || (!bush_hit && rock_roll < rock_density * rugged);
    if !rock_hit && !bush_hit {
        return None;
    }
    let schem = if rock_hit && big_rocks != NatureArgs::default().big_rocks {
        let large = rng.random_range(0..100) < big_rocks;
        let of_size: Vec<usize> = (0..rocks().len())
            .filter(|&i| is_large(&rocks()[i]) == large)
            .collect();
        &sized[of_size[rng.random_range(0..of_size.len())]]
    } else if rock_hit {
        let pool = rocks();
        // Big rocks weigh 1 against 6 for small ones: about one rock in eleven.
        let weight = |s: &StructureSchematic| if is_large(s) { 1 } else { 6 };
        let mut roll = rng.random_range(0..pool.iter().map(weight).sum::<u32>());
        let at = pool
            .iter()
            .position(|s| {
                let w = weight(s);
                let hit = roll < w;
                roll = roll.saturating_sub(w);
                hit
            })
            .unwrap_or(0);
        &sized[at]
    } else {
        &bushes()[rng.random_range(0..bushes().len())]
    };
    let rot = rng.random_range(0..4u8);
    let offsets = rotated_offsets(schem, rot);
    let (lo_x, hi_x) = anchor_span(&offsets, |o| o.0);
    let (lo_z, hi_z) = anchor_span(&offsets, |o| o.2);
    if lo_x > hi_x || lo_z > hi_z {
        return None;
    }
    let x = (chunk_x << 4) + rng.random_range(lo_x..=hi_x);
    let z = (chunk_z << 4) + rng.random_range(lo_z..=hi_z);
    Some((schem, rock_hit, rot, x, z))
}

/// Whether built-up land lies within `TOWN_REACH` blocks: lawns and gardens stay clear.
fn near_town(ground: &Ground, xzbbox: &XZBBox, x: i32, z: i32) -> bool {
    let reach = (-TOWN_REACH..=TOWN_REACH).step_by(8);
    reach.clone().any(|dz| {
        reach.clone().any(|dx| {
            let at = XZPoint::new(x + dx - xzbbox.min_x(), z + dz - xzbbox.min_z());
            ground.cover_class(at) == LC_BUILT_UP
        })
    })
}

/// How many times the base rock density a chunk this rugged takes: 1 on the flat, 3 from 27°.
fn ruggedness_factor(slope: f64) -> f64 {
    1.0 + 2.0 * ((slope - 1.0) / 3.0).clamp(0.0, 1.0)
}

/// Whether rocks in woods here grow moss: damp forest, not dry woodland.
fn mossy_woods(ground: &Ground, point: XZPoint) -> bool {
    use crate::ecoregion::EcoBiome::*;
    match ground.ecoregion(point).map(|e| e.biome) {
        Some(b) => matches!(
            b,
            TemperateBroadleaf | TemperateConifer | Boreal | MoistTropical | TropicalConifer
        ),
        None => matches!(
            ground.climate_at(point),
            crate::climate::Climate::Temperate | crate::climate::Climate::Boreal
        ),
    }
}

/// Moss carpet on the flat full-block tops of a placed rock, on most of them.
fn moss_tops(editor: &mut WorldEditor, offsets: &[(i32, i32, i32)], ax: i32, az: i32, base_y: i32) {
    let mut tops: Vec<(i32, i32, i32)> = Vec::new();
    for &(dx, dy, dz) in offsets {
        match tops.iter_mut().find(|t| t.0 == dx && t.2 == dz) {
            Some(t) => t.1 = t.1.max(dy),
            None => tops.push((dx, dy, dz)),
        }
    }
    for (dx, dy, dz) in tops {
        let (x, y, z) = (ax + dx, base_y + dy, az + dz);
        if crate::land_cover::coord_hash(x, z) % 10 < 6
            && editor.check_for_block_absolute(x, y, z, Some(MOSSABLE), None)
        {
            editor.set_block_absolute(MOSS_CARPET, x, y + 1, z, Some(&[AIR]), None);
        }
    }
}

/// A boulder at a mapped node: a large rock for `natural=stone`, a smaller one for
/// `natural=rock`, centred on the node and set on the lowest ground under it. None where
/// it would reach onto paving or into a building.
pub fn place_mapped_rock(
    editor: &mut WorldEditor,
    buildings: &BuildingFootprintBitmap,
    x: i32,
    z: i32,
    id: u64,
    large: bool,
    nature: &NatureArgs,
) {
    let sized = sized_rocks(nature.rock_size);
    let pool: Vec<&StructureSchematic> = (0..sized.len())
        .filter(|&i| is_large(&rocks()[i]) == large)
        .map(|i| &sized[i])
        .collect();
    if pool.is_empty() {
        return;
    }
    let mut rng = crate::deterministic_rng::coord_rng(x, z, SALT_MAPPED ^ id);
    let schem = pool[rng.random_range(0..pool.len())];
    let rot = rng.random_range(0..4u8);
    let offsets = rotated_offsets(schem, rot);
    if offsets.is_empty() {
        return;
    }
    let n = offsets.len() as i32;
    let (ax, az) = (
        x - offsets.iter().map(|o| o.0).sum::<i32>() / n,
        z - offsets.iter().map(|o| o.2).sum::<i32>() / n,
    );
    if offsets.iter().any(|&(dx, _, dz)| {
        let (cx, cz) = (ax + dx, az + dz);
        editor.surface_is_sealed(cx, cz) || buildings.contains(cx, cz)
    }) {
        return;
    }
    let base: Vec<i32> = offsets
        .iter()
        .filter(|o| o.1 == 0)
        .map(|&(dx, _, dz)| editor.get_ground_level(ax + dx, az + dz))
        .collect();
    let (Some(&low), Some(&high)) = (base.iter().min(), base.iter().max()) else {
        return;
    };
    // Steeper than this, the uphill side would bury most of it.
    if high - low > MAX_BASE_STEP + 2 {
        return;
    }
    // Whatever stands there already, a bench or a trunk, keeps its place.
    let occupied = offsets.iter().any(|&(dx, dy, dz)| {
        let (x, y, z) = (ax + dx, low + 1 + dy, az + dz);
        y > editor.get_ground_level(x, z)
            && editor.block_exists_absolute(x, y, z)
            && !editor.check_for_block_absolute(x, y, z, Some(LOOSE_PLANTS), None)
    });
    if occupied {
        return;
    }
    let ground = editor.ground_at(x, z);
    let point = ground.as_ref().map_or(XZPoint::new(0, 0), |g| g.1);
    match stone_at(
        nature.rock_stone,
        ground.as_ref().map(|g| &*g.0),
        point,
        x,
        z,
    ) {
        Some(family) => {
            place_structure(editor, &in_stone(schem, family), ax, az, low + 1, rot, None);
        }
        None => {
            place_structure(editor, schem, ax, az, low + 1, rot, None);
        }
    }
}

/// Scatters rocks and bushes over `[min_x..=max_x] x [min_z..=max_z]`, once the
/// ground there is finished. Needs land cover; does nothing unless asked for.
#[allow(clippy::too_many_arguments)]
pub fn scatter_region(
    editor: &mut WorldEditor,
    ground: &Ground,
    args: &Args,
    xzbbox: &XZBBox,
    min_x: i32,
    max_x: i32,
    min_z: i32,
    max_z: i32,
) {
    let opts = &args.scatter;
    let rock_density = if opts.rocks { opts.rock_density } else { 0.0 };
    let bush_density = if opts.bushes { opts.bush_density } else { 0.0 };
    if (rock_density <= 0.0 && bush_density <= 0.0)
        || !ground.has_land_cover()
        || !ground.body().is_earth()
        || min_x > max_x
        || min_z > max_z
    {
        return;
    }
    let nature = &args.nature;
    let sized = sized_rocks(nature.rock_size);
    // A wide rock that does not fit a slope gives way to smaller ones, and sinks deeper.
    let smaller: Vec<Vec<StructureSchematic>> = if nature.rock_size > 100 {
        [(nature.rock_size + 100) / 2, 100].map(sized_rocks).into()
    } else {
        Vec::new()
    };
    let rock_step = (MAX_BASE_STEP * nature.rock_size.max(100) as i32 + 50) / 100;
    // Bits of --rock-places, in PLACES order.
    let rock_place = |cover: u8| {
        let bit = match cover {
            LC_GRASSLAND => 0,
            LC_CROPLAND => 1,
            LC_TREE_COVER | LC_SHRUBLAND => 2,
            LC_BARE => 3,
            LC_BEACH => 4,
            _ => return false,
        };
        nature.rock_places & (1 << bit) != 0
    };

    let inside = |x: i32, z: i32| {
        (min_x..=max_x).contains(&x)
            && (min_z..=max_z).contains(&z)
            && ground.is_in_rotated_bounds(x, z)
    };
    let ground_y = |editor: &WorldEditor, x: i32, z: i32| {
        if ground.elevation_enabled {
            editor.get_ground_level(x, z)
        } else {
            args.ground_level
        }
    };

    for chunk_x in (min_x >> 4)..=(max_x >> 4) {
        for chunk_z in (min_z >> 4)..=(max_z >> 4) {
            let centre = XZPoint::new(
                (chunk_x << 4) + 8 - xzbbox.min_x(),
                (chunk_z << 4) + 8 - xzbbox.min_z(),
            );
            let rugged = ruggedness_factor(ground.slope_and_gradient(centre).0);
            let Some((schem, is_rock, rot, ax, az)) = chunk_piece(
                chunk_x,
                chunk_z,
                rock_density,
                bush_density,
                rugged,
                nature.big_rocks,
                &sized,
            ) else {
                continue;
            };
            let anchor = XZPoint::new(ax - xzbbox.min_x(), az - xzbbox.min_z());
            let cover = ground.cover_class(anchor);
            let woods = cover == LC_TREE_COVER || cover == LC_SHRUBLAND;
            let grows = cover == LC_CROPLAND || cover == LC_GRASSLAND;
            if !(if is_rock { rock_place(cover) } else { grows }) {
                continue;
            }
            // Farmers clear their fields; a piece reaches a few blocks past its anchor.
            let on_field = [(0, 0), (3, 0), (-3, 0), (0, 3), (0, -3)]
                .iter()
                .any(|(dx, dz)| {
                    editor.field_ground(ax + dx, az + dz)
                        == crate::element_processing::parcel_fields::Laid::Kept
                });
            if on_field
                || near_town(ground, xzbbox, ax, az)
                || editor.is_lawn(ax, az)
                || editor.above_mini_tree_line(ax, az)
            {
                continue;
            }
            // The base sits on the lowest ground it covers, so nothing floats.
            let soil = if is_rock { ROCK_SOIL } else { SOIL };
            let step = if is_rock { rock_step } else { MAX_BASE_STEP };
            let fit = |editor: &WorldEditor, schem: &StructureSchematic| {
                let offsets = rotated_offsets(schem, rot);
                if !offsets.iter().all(|&(dx, _, dz)| {
                    let (x, z) = (ax + dx, az + dz);
                    inside(x, z)
                        && (x >> 4, z >> 4) == (chunk_x, chunk_z)
                        && !editor.in_raceway_runoff(x, z)
                }) {
                    return None;
                }
                let (mut low, mut high) = (i32::MAX, i32::MIN);
                for &(dx, dy, dz) in &offsets {
                    let (x, z) = (ax + dx, az + dz);
                    if dy != 0 {
                        continue;
                    }
                    let y = ground_y(editor, x, z);
                    let bare = is_rock && (cover == LC_BARE || cover == LC_BEACH);
                    if editor.surface_is_sealed(x, z)
                        || !(editor.check_for_block_absolute(x, y, z, Some(soil), None)
                            || bare
                                && editor.check_for_block_absolute(
                                    x,
                                    y,
                                    z,
                                    Some(BARE_GROUND),
                                    None,
                                ))
                    {
                        return None;
                    }
                    low = low.min(y);
                    high = high.max(y);
                }
                if low == i32::MAX || high - low > step {
                    return None;
                }
                let base_y = low + 1;
                let occupied = offsets.iter().any(|&(dx, dy, dz)| {
                    let (x, y, z) = (ax + dx, base_y + dy, az + dz);
                    y > ground_y(editor, x, z)
                        && editor.block_exists_absolute(x, y, z)
                        && !editor.check_for_block_absolute(x, y, z, Some(LOOSE_PLANTS), None)
                        && !editor.check_for_block_absolute(x, y, z, Some(CROPS), None)
                });
                (!occupied).then_some((base_y, offsets))
            };
            let mut found = fit(editor, schem).map(|f| (schem, f));
            if found.is_none() && is_rock {
                let index = sized.iter().position(|s| std::ptr::eq(s, schem));
                found = index.and_then(|i| {
                    smaller
                        .iter()
                        .find_map(|pool| fit(editor, &pool[i]).map(|f| (&pool[i], f)))
                });
            }
            let Some((schem, (base_y, offsets))) = found else {
                continue;
            };

            let stone = is_rock
                .then(|| stone_at(nature.rock_stone, Some(ground), anchor, ax, az))
                .flatten();
            match stone {
                Some(family) => {
                    place_structure(editor, &in_stone(schem, family), ax, az, base_y, rot, None);
                }
                None => {
                    place_structure(editor, schem, ax, az, base_y, rot, None);
                }
            }
            if is_rock && woods && mossy_woods(ground, anchor) {
                moss_tops(editor, &offsets, ax, az, base_y);
            }
            // Two-block plants cut in half by the piece go entirely.
            for &(dx, dy, dz) in &offsets {
                let (x, y, z) = (ax + dx, base_y + dy, az + dz);
                editor.set_block_absolute(AIR, x, y + 1, z, Some(STACKED_PLANT_PARTS), None);
                editor.set_block_absolute(AIR, x, y - 1, z, Some(PLANT_LOWER_HALVES), None);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bundled_palette_entry_maps_to_a_block() {
        use crate::structures::schematic::load_palettized;
        use fastnbt::Value;
        use std::io::Read;
        for bytes in ROCK_BYTES.iter().chain(BUSH_BYTES.iter()) {
            let mut raw = Vec::new();
            flate2::read::GzDecoder::new(*bytes)
                .read_to_end(&mut raw)
                .unwrap();
            let root: Value = fastnbt::from_bytes(&raw).unwrap();
            let palette = |v: &Value| -> Option<usize> {
                let Value::Compound(c) = v else { return None };
                let scm = match c.get("Schematic") {
                    Some(Value::Compound(s)) => s,
                    _ => c,
                };
                let pal = match scm.get("Blocks") {
                    Some(Value::Compound(b)) => b.get("Palette"),
                    _ => scm.get("Palette"),
                };
                let Some(Value::Compound(p)) = pal else {
                    return None;
                };
                Some(p.keys().filter(|k| !k.ends_with(":air")).count())
            };
            // Unmapped names are dropped silently, so count them against the source.
            let solid = palette(&root).unwrap();
            assert_eq!(load_palettized(bytes).unwrap().palette.len(), solid);
            assert!(!load_structure(bytes).unwrap().voxels.is_empty());
        }
        assert_eq!(rocks().len(), 8);
        assert_eq!(bushes().len(), 60);
    }

    #[test]
    fn every_piece_fits_its_chunk_in_every_rotation() {
        for schem in rocks().iter().chain(bushes()) {
            for rot in 0..4 {
                let offsets = rotated_offsets(schem, rot);
                let (lo_x, hi_x) = anchor_span(&offsets, |o| o.0);
                let (lo_z, hi_z) = anchor_span(&offsets, |o| o.2);
                assert!(lo_x <= hi_x && lo_z <= hi_z, "piece wider than a chunk");
            }
        }
        for cx in -40..40 {
            for cz in -40..40 {
                if let Some((schem, _, rot, x, z)) =
                    chunk_piece(cx, cz, 0.5, 0.5, 1.0, 9, super::rocks())
                {
                    for (dx, _, dz) in rotated_offsets(schem, rot) {
                        assert_eq!(((x + dx) >> 4, (z + dz) >> 4), (cx, cz));
                    }
                }
            }
        }
    }

    #[test]
    fn densities_set_the_share_of_chunks() {
        let count = |rock: f64, bush: f64| {
            let mut rocks = 0;
            let mut bushes = 0;
            for cx in 0..100 {
                for cz in 0..100 {
                    match chunk_piece(cx, cz, rock, bush, 1.0, 9, super::rocks()) {
                        Some((_, true, ..)) => rocks += 1,
                        Some((_, false, ..)) => bushes += 1,
                        None => {}
                    }
                }
            }
            (rocks, bushes)
        };
        assert_eq!(count(0.0, 0.0), (0, 0));
        let (rocks, bushes) = count(0.02, 0.05);
        assert!((150..=250).contains(&rocks), "{rocks} rocks in 10k chunks");
        assert!(
            (400..=600).contains(&bushes),
            "{bushes} bushes in 10k chunks"
        );
        // A bush chunk stays a bush chunk whether or not rocks are on.
        for cx in 0..30 {
            for cz in 0..30 {
                if let Some((_, false, rot, x, z)) =
                    chunk_piece(cx, cz, 0.02, 0.05, 1.0, 9, super::rocks())
                {
                    let alone = chunk_piece(cx, cz, 0.0, 0.05, 1.0, 9, super::rocks())
                        .map(|p| (p.2, p.3, p.4));
                    assert_eq!(alone, Some((rot, x, z)));
                }
            }
        }
    }

    fn land_cover(grid: Vec<Vec<u8>>, side: usize) -> crate::land_cover::LandCoverData {
        crate::land_cover::LandCoverData {
            grid,
            water_distance: vec![vec![0u8; side]; side],
            water_blend_cache: once_cell::sync::OnceCell::new(),
            beach_tiles: once_cell::sync::OnceCell::new(),
            inland_water: Default::default(),
            width: side,
            height: side,
            cells_per_meter: 1.0,
        }
    }

    #[test]
    fn towns_keep_their_lawns_clear() {
        use crate::ground::test_support::ground_with_land_cover_and_elevation;
        let side = 128usize;
        let row = |_| {
            (0..side)
                .map(|x| if x < 64 { LC_GRASSLAND } else { LC_BUILT_UP })
                .collect()
        };
        let grid: Vec<Vec<u8>> = (0..side).map(row).collect();
        let ground = ground_with_land_cover_and_elevation(land_cover(grid, side), side, side);
        let max = side as i32 - 1;
        let xzbbox = XZBBox::rect_from_min_max(0, 0, max, max).unwrap();
        assert!(!near_town(&ground, &xzbbox, 24, 64));
        assert!(near_town(&ground, &xzbbox, 40, 64));
    }

    #[test]
    fn scatter_is_piece_invariant() {
        use crate::coordinate_system::geographic::LLBBox;
        use crate::ground::test_support::ground_with_land_cover_and_elevation;
        use clap::Parser;
        use std::sync::Arc;

        let side = 128usize;
        let grid: Vec<Vec<u8>> = (0..side)
            .map(|z| {
                (0..side)
                    .map(|x| {
                        if (x + z) % 50 < 40 {
                            LC_GRASSLAND
                        } else {
                            LC_CROPLAND
                        }
                    })
                    .collect()
            })
            .collect();
        let ground = Arc::new(ground_with_land_cover_and_elevation(
            land_cover(grid, side),
            side,
            side,
        ));
        let max = side as i32 - 1;
        let xzbbox = XZBBox::rect_from_min_max(0, 0, max, max).unwrap();
        let llbbox = LLBBox::new(48.0, 11.0, 48.01, 11.01).unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let out = tmp.path().to_str().unwrap();
        let args = Args::parse_from([
            "arnis",
            "--output-dir",
            out,
            "--bbox",
            "48.0,11.0,48.01,11.01",
            "--rocks",
            "--bushes",
            "--rock-density",
            "0.3",
            "--bush-density",
            "0.5",
        ]);

        let run = |tiles: &[(i32, i32)]| -> Vec<Option<Block>> {
            let mut editor = WorldEditor::new(tmp.path().to_path_buf(), &xzbbox, llbbox);
            editor.set_ground(ground.clone());
            for x in 0..=max {
                for z in 0..=max {
                    let y = if ground.elevation_enabled {
                        editor.get_ground_level(x, z)
                    } else {
                        args.ground_level
                    };
                    let soil = if x < 64 { GRASS_BLOCK } else { FARMLAND };
                    editor.set_block_absolute(soil, x, y, z, None, None);
                }
            }
            for &(min_x, max_x) in tiles {
                scatter_region(&mut editor, &ground, &args, &xzbbox, min_x, max_x, 0, max);
            }
            (0..=max)
                .flat_map(|x| (0..=max).flat_map(move |z| (-70..=20).map(move |y| (x, y, z))))
                .map(|(x, y, z)| editor.get_block_absolute(x, y, z))
                .collect()
        };

        let whole = run(&[(0, max)]);
        let split = run(&[(0, 63), (64, max)]);
        let blocks = |v: &[Option<Block>], b: Block| v.iter().filter(|&&x| x == Some(b)).count();
        let leaves = whole
            .iter()
            .filter(|b| b.is_some_and(|b| b.name().ends_with("leaves")))
            .count();
        assert!(leaves > 50, "bushes should have been placed");
        assert!(
            blocks(&whole, crate::block_definitions::ANDESITE)
                + blocks(&whole, crate::block_definitions::TUFF)
                > 0,
            "rocks should have been placed"
        );
        assert!(whole == split, "a tile seam changed the scatter");
    }

    #[test]
    fn rugged_ground_keeps_every_bush() {
        let (mut bushes_flat, mut bushes_rugged, mut rocks_flat, mut rocks_rugged) = (0, 0, 0, 0);
        for cx in -60..60 {
            for cz in -60..60 {
                let flat = chunk_piece(cx, cz, 0.02, 0.05, 1.0, 9, super::rocks()).map(|p| p.1);
                let rugged = chunk_piece(cx, cz, 0.02, 0.05, 3.0, 9, super::rocks()).map(|p| p.1);
                bushes_flat += i32::from(flat == Some(false));
                bushes_rugged += i32::from(rugged == Some(false));
                rocks_flat += i32::from(flat == Some(true));
                rocks_rugged += i32::from(rugged == Some(true));
            }
        }
        assert_eq!(bushes_flat, bushes_rugged);
        assert!(
            rocks_rugged > 2 * rocks_flat,
            "{rocks_flat} -> {rocks_rugged}"
        );
    }

    #[test]
    fn rugged_ground_holds_more_rocks() {
        assert_eq!(ruggedness_factor(0.0), 1.0);
        assert_eq!(ruggedness_factor(1.0), 1.0);
        assert!((ruggedness_factor(2.5) - 2.0).abs() < 1e-9);
        assert_eq!(ruggedness_factor(4.0), 3.0);
        assert_eq!(ruggedness_factor(9.0), 3.0);
    }

    /// Blocks after scattering rocks only over a flat area of one land cover class.
    fn rocks_on(cover: u8) -> Vec<Option<Block>> {
        use crate::coordinate_system::geographic::LLBBox;
        use crate::ground::test_support::ground_with_land_cover_and_elevation;
        use clap::Parser;
        let side = 128usize;
        let grid: Vec<Vec<u8>> = vec![vec![cover; side]; side];
        let ground = ground_with_land_cover_and_elevation(land_cover(grid, side), side, side);
        let max = side as i32 - 1;
        let xzbbox = XZBBox::rect_from_min_max(0, 0, max, max).unwrap();
        let llbbox = LLBBox::new(48.0, 11.0, 48.01, 11.01).unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let args = Args::parse_from([
            "arnis",
            "--output-dir",
            tmp.path().to_str().unwrap(),
            "--bbox",
            "48.0,11.0,48.01,11.01",
            "--rocks",
            "--rock-density",
            "0.4",
            "--bush-density",
            "0",
        ]);
        let mut editor = WorldEditor::new(tmp.path().to_path_buf(), &xzbbox, llbbox);
        let ground = std::sync::Arc::new(ground);
        editor.set_ground(ground.clone());
        let level = |editor: &WorldEditor, x, z| {
            if ground.elevation_enabled {
                editor.get_ground_level(x, z)
            } else {
                args.ground_level
            }
        };
        for x in 0..=max {
            for z in 0..=max {
                let y = level(&editor, x, z);
                editor.set_block_absolute(PODZOL, x, y, z, None, None);
            }
        }
        scatter_region(&mut editor, &ground, &args, &xzbbox, 0, max, 0, max);
        (0..=max)
            .flat_map(|x| (0..=max).flat_map(move |z| (-70..=20).map(move |y| (x, y, z))))
            .map(|(x, y, z)| editor.get_block_absolute(x, y, z))
            .collect()
    }

    #[test]
    fn woods_take_rocks_with_moss_on_top() {
        let count = |v: &[Option<Block>], b: Block| v.iter().filter(|&&x| x == Some(b)).count();
        let woods = rocks_on(LC_TREE_COVER);
        assert!(
            count(&woods, ANDESITE) + count(&woods, TUFF) > 0,
            "no rock in the woods"
        );
        assert!(
            count(&woods, MOSS_CARPET) > 0,
            "rocks in damp woods carry moss"
        );
        // Rocks on open grassland stay bare.
        let meadow = rocks_on(LC_GRASSLAND);
        assert!(count(&meadow, ANDESITE) + count(&meadow, TUFF) > 0);
        assert_eq!(count(&meadow, MOSS_CARPET), 0);
    }

    #[test]
    fn a_mapped_boulder_stands_on_its_node() {
        use crate::coordinate_system::geographic::LLBBox;
        let xzbbox = XZBBox::rect_from_min_max(0, 0, 63, 63).unwrap();
        let llbbox = LLBBox::new(48.0, 11.0, 48.01, 11.01).unwrap();
        let tmp = tempfile::tempdir().unwrap();
        for (id, large) in [(7u64, true), (8, false)] {
            let mut editor = WorldEditor::new(tmp.path().to_path_buf(), &xzbbox, llbbox);
            let buildings = BuildingFootprintBitmap::new(&xzbbox);
            place_mapped_rock(
                &mut editor,
                &buildings,
                32,
                32,
                id,
                large,
                &NatureArgs::default(),
            );
            let rock: Vec<(i32, i32)> = (0..64)
                .flat_map(|x| (0..64).map(move |z| (x, z)))
                .filter(|&(x, z)| {
                    (-70..20).any(|y| {
                        editor.get_block_absolute(x, y, z).is_some_and(|b| {
                            b.name().contains("andesite") || b.name().contains("tuff")
                        })
                    })
                })
                .collect();
            assert!(!rock.is_empty(), "no boulder at the node");
            let reach = rock
                .iter()
                .map(|&(x, z)| (x - 32).abs().max((z - 32).abs()))
                .max()
                .unwrap();
            assert!(reach <= 7, "boulder strays {reach} blocks from its node");
        }
        // Nothing reaches into a building.
        let mut editor = WorldEditor::new(tmp.path().to_path_buf(), &xzbbox, llbbox);
        let mut buildings = BuildingFootprintBitmap::new(&xzbbox);
        for (x, z) in (31..=33).flat_map(|x| (31..=33).map(move |z| (x, z))) {
            buildings.set(x, z);
        }
        place_mapped_rock(
            &mut editor,
            &buildings,
            32,
            32,
            7,
            true,
            &NatureArgs::default(),
        );
        let any_rock = (0..64).any(|x| {
            (0..64).any(|z| (-70..20).any(|y| editor.get_block_absolute(x, y, z).is_some()))
        });
        assert!(!any_rock, "a boulder reached into a building");
    }

    #[test]
    fn large_rocks_are_rare() {
        let (mut rocks, mut large) = (0, 0);
        for cx in 0..100 {
            for cz in 0..100 {
                if let Some((schem, true, ..)) =
                    chunk_piece(cx, cz, 1.0, 0.0, 1.0, 9, super::rocks())
                {
                    rocks += 1;
                    large += is_large(schem) as u32;
                }
            }
        }
        assert_eq!(rocks, 10_000);
        assert!(
            (500..=1500).contains(&large),
            "{large} large of {rocks} rock picks"
        );
    }

    #[test]
    fn rock_wins_when_both_roll() {
        // Both densities at 1.0: every chunk rolls both, and every piece is a rock.
        for cx in 0..20 {
            for cz in 0..20 {
                if let Some((_, is_rock, ..)) =
                    chunk_piece(cx, cz, 1.0, 1.0, 1.0, 9, super::rocks())
                {
                    assert!(is_rock);
                }
            }
        }
    }

    #[test]
    fn density_zero_places_nothing() {
        for cx in -20..20 {
            for cz in -20..20 {
                assert!(chunk_piece(cx, cz, 0.0, 0.0, 1.0, 9, super::rocks()).is_none());
            }
        }
    }

    #[test]
    fn both_are_on_until_turned_off() {
        use clap::Parser;
        let bbox = ["--bbox", "48.0,11.0,48.01,11.01"];
        let args = Args::parse_from(["arnis", bbox[0], bbox[1]]);
        assert!(args.scatter.rocks && args.scatter.bushes);
        assert_eq!(args.scatter.rock_density, 0.02);
        assert_eq!(args.scatter.bush_density, 0.05);
        let args = Args::parse_from(["arnis", bbox[0], bbox[1], "--rocks=false", "--bushes"]);
        assert!(!args.scatter.rocks && args.scatter.bushes);
    }

    #[test]
    fn resized_rocks_stay_in_a_chunk_and_take_their_stone() {
        for percent in [50, 100, 150] {
            let pool = sized_rocks(percent);
            assert_eq!(pool.len(), rocks().len());
            for (s, base) in pool.iter().zip(rocks()) {
                assert!(
                    s.width <= MAX_ROCK_WIDTH && s.length <= MAX_ROCK_WIDTH,
                    "{percent}"
                );
                assert!(!s.voxels.is_empty());
                assert_eq!(percent >= 100, s.voxels.len() >= base.voxels.len());
            }
        }
        for (family, &(full, slab, stairs)) in FAMILIES.iter().enumerate() {
            let rock = in_stone(&rocks()[0], family);
            let known = [Some(full), slab, stairs];
            assert!(rock.voxels.iter().all(|v| known.contains(&Some(v.3.block))));
        }
    }

    #[test]
    fn the_share_of_large_rocks_follows_the_option() {
        for (share, low, high) in [(0, 0, 0), (50, 45, 55), (100, 100, 100)] {
            let (mut large, mut all) = (0u32, 0u32);
            for cx in 0..100 {
                for cz in 0..100 {
                    if let Some((schem, ..)) = chunk_piece(cx, cz, 1.0, 0.0, 1.0, share, rocks()) {
                        large += u32::from(is_large(schem));
                        all += 1;
                    }
                }
            }
            assert!(
                (low..=high).contains(&(large * 100 / all)),
                "{share}: {large} of {all}"
            );
        }
    }
}
