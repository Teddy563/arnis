//! LOD rows for the DH Support server plugin (DHS 0.15, protocol 16), built while a region is
//! written, so a server can serve far land the moment the region opens instead of building it.
//!
//! A row is what DHS's `FastOverworldBuilder` makes from the loaded chunks and `Lod.encode`
//! writes into its `lods.data` column (detail level 6, 64 x 64 one-block columns, LZMA2 in XZ):
//! the same columns, mapping ids in the same order and the same light rules. Only the XZ bytes
//! and the two timestamps differ; the decoded content is equal.
//!
//! On by `ARNIS_DHS_LOD=exact|lean`. `lean` stops each column 10 blocks under its first natural
//! ground instead of DHS's floor of sea level - 10 (only mountains above the sea level the server
//! reports differ) and keeps only straight-down sky light (no block light, no spread): fewer
//! distinct values, so smaller rows to store and send. Output: `<region dir>/../lod/r.<x>.<z>.dhs` beside each region file, one
//! file a region (a piece): `MPDHS1`, u32 rows, then per row i32 x, i32 z (section), u32 + data,
//! u32 + beacons, all big-endian as DHS's `Encoder`.

use crate::world_editor::common::{Blockstates, PaletteItem, Section};
use fnv::FnvHashMap;
use rayon::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub(crate) const MAGIC: &[u8; 6] = b"MPDHS1";
const WIDTH: usize = 64;
/// `GenerationStep.LIGHT`.
const GEN_STEP_LIGHT: u8 = 9;
/// `CompressionType.LZMA2`, `Lod.dataFormatVersion`.
const COMPRESSION_LZMA2: u8 = 3;
const DATA_FORMAT_VERSION: u8 = 1;
const MAX_DICT: u32 = 1 << 20;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Mode {
    Exact,
    Lean,
}

pub(crate) struct Settings {
    pub mode: Mode,
    pub min_y: i32,
    /// One past the top, as Bukkit's `getMaxHeight`.
    pub max_y: i32,
    /// `World.getSeaLevel()`: the Earth dimension has a flat generator, which reports -63.
    pub sea: i32,
    pub xz_preset: u32,
    /// `ARNIS_DHS_UNDER=floor`: a column ends at the world's bedrock floor (its lowest bedrock), not
    /// at the bottom of the world. The land has void under its floor, so DHS's underfill drew
    /// columns hundreds of blocks into the void: walls at every LOD edge and streaks seen from below.
    pub floor: bool,
    /// `ARNIS_DHS_UNDER=floor1`: as `floor`, but the bottom run itself goes down to the floor's
    /// bottom (no separate bedrock point). `ARNIS_DHS_UNDER=<n>`: no floor search; the bottom run
    /// is `n` blocks tall, so every column ends about where the 64-block crust ends (one constant
    /// height compresses as well as DHS's start 0). 0 = DHS's underfill.
    pub floor_point: bool,
    pub fixed: i32,
    /// `ARNIS_DHS_FILL=stone`: the solid run under the detail is one stone point (not granite,
    /// ore or gravel stretched down): fewer ids, no coloured streaks.
    pub fill_stone: bool,
    /// `ARNIS_DHS_DEPTH`: blocks of detail kept under the first natural ground in `lean` (10).
    pub depth: i32,
}

fn env_i32(key: &str, default: i32) -> i32 {
    std::env::var(key)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

pub(crate) fn settings() -> Option<&'static Settings> {
    static S: OnceLock<Option<Settings>> = OnceLock::new();
    S.get_or_init(|| {
        let mode = match std::env::var("ARNIS_DHS_LOD").ok()?.as_str() {
            "exact" | "1" => Mode::Exact,
            "lean" => Mode::Lean,
            _ => return None,
        };
        let min_y = env_i32("ARNIS_DHS_MIN_Y", -2032);
        let s = Settings {
            mode,
            min_y,
            max_y: min_y + env_i32("ARNIS_DHS_HEIGHT", 4064),
            sea: env_i32("ARNIS_DHS_SEA", -63),
            xz_preset: env_i32("ARNIS_DHS_XZ", 3).clamp(0, 9) as u32,
            floor: std::env::var("ARNIS_DHS_UNDER").is_ok_and(|v| v == "floor" || v == "floor1"),
            floor_point: std::env::var("ARNIS_DHS_UNDER").is_ok_and(|v| v == "floor"),
            fixed: env_i32("ARNIS_DHS_UNDER", 0).clamp(0, 4064),
            fill_stone: std::env::var("ARNIS_DHS_FILL").is_ok_and(|v| v == "stone"),
            depth: env_i32("ARNIS_DHS_DEPTH", 10).clamp(0, 64),
        };
        let s = Settings {
            sea: s.sea.clamp(s.min_y, s.max_y - 1),
            ..s
        };
        Some(s)
    })
    .as_ref()
}

/// DHS config `material_map` as deployed (`work/dh/config.yml.tmpl`).
fn mapped(name: &str) -> &str {
    match name {
        "minecraft:bamboo" => "minecraft:air",
        "minecraft:seagrass"
        | "minecraft:tall_seagrass"
        | "minecraft:kelp"
        | "minecraft:kelp_plant" => "minecraft:water",
        "minecraft:iron_ore" | "minecraft:diamond_ore" => "minecraft:stone",
        "minecraft:deepslate_iron_ore" | "minecraft:deepslate_diamond_ore" => "minecraft:deepslate",
        n => n,
    }
}

/// The materials `FastOverworldBuilder` takes as natural ground (`minecraft:grass` no longer exists).
fn is_ground(m: &str) -> bool {
    matches!(
        m,
        "minecraft:stone"
            | "minecraft:grass"
            | "minecraft:dirt"
            | "minecraft:gravel"
            | "minecraft:sand"
            | "minecraft:sandstone"
            | "minecraft:mycelium"
    )
}

/// Block names of one region, interned. A raw id is a palette name as written; it maps to a
/// material (after `material_map`), which is what DHS sees.
#[derive(Default, Clone)]
struct Names {
    raw: FnvHashMap<String, u16>,
    raw_air: Vec<bool>,
    raw_mat: Vec<u16>,
    mats: Vec<String>,
    mat_ids: FnvHashMap<String, u16>,
    mat_air: Vec<bool>,
    mat_ground: Vec<bool>,
    raw_pass: Vec<Pass>,
    raw_emit: Vec<u8>,
    biomes: Vec<String>,
    biome_ids: FnvHashMap<String, u16>,
}

impl Names {
    /// A palette entry. The few properties that change how light passes (slab type, stair half,
    /// `lit`) are part of the key; DHS itself only sees the name.
    fn raw(&mut self, name: &str, props: Option<&fastnbt::Value>) -> u16 {
        let prop = |k: &str| match props {
            Some(fastnbt::Value::Compound(m)) => match m.get(k) {
                Some(fastnbt::Value::String(v)) => Some(v.as_str()),
                _ => None,
            },
            _ => None,
        };
        let state = match (prop("type"), prop("half"), prop("lit")) {
            (Some("double"), _, _) if name.ends_with("_slab") => "D",
            (Some("top"), _, _) if name.ends_with("_slab") => "T",
            (_, Some("top"), _) if name.ends_with("_stairs") || name.ends_with("_trapdoor") => "T",
            (_, _, Some("true")) => "L",
            _ => "",
        };
        let key = format!("{name}#{state}");
        if let Some(&id) = self.raw.get(&key) {
            return id;
        }
        let full = if name.contains(':') {
            name.to_string()
        } else {
            format!("minecraft:{name}")
        };
        // Renamed since the data version Arnis writes; the server upgrades on load.
        let full = match full.as_str() {
            "minecraft:chain" => "minecraft:iron_chain".to_string(),
            _ => full,
        };
        let m = mapped(&full).to_string();
        let mat = match self.mat_ids.get(&m) {
            Some(&id) => id,
            None => {
                let id = self.mats.len() as u16;
                self.mat_air
                    .push(m == "minecraft:air" || m == "minecraft:void_air");
                self.mat_ground.push(is_ground(&m));
                self.mat_ids.insert(m.clone(), id);
                self.mats.push(m);
                id
            }
        };
        let id = self.raw_mat.len() as u16;
        // Arnis's heightmap: anything but plain air holds the column up.
        self.raw_air.push(full == "minecraft:air");
        self.raw_mat.push(mat);
        self.raw_pass.push(match (pass_of(&full), state) {
            (_, "D") => Pass::Opaque,
            (Pass::Partial, "T") => Pass::PartialTop,
            (p, _) => p,
        });
        self.raw_emit.push(emission_of(&full, state == "L"));
        self.raw.insert(key, id);
        id
    }

    fn biome(&mut self, name: &str) -> u16 {
        if let Some(&id) = self.biome_ids.get(name) {
            return id;
        }
        let id = self.biomes.len() as u16;
        self.biome_ids.insert(name.to_string(), id);
        self.biomes.push(name.to_string());
        id
    }
}

enum Blocks {
    Uniform(u16),
    Mixed(Box<[u16; 4096]>),
}

/// One chunk as DHS reads it: block types and the biome at sea level.
struct ChunkView {
    /// Indexed by section Y - the world's lowest section.
    sections: Vec<Option<Blocks>>,
    /// `getBiomeAt(x, seaLevel, z)` for each 4 x 4 cell (`z / 4 * 4 + x / 4`).
    biome: [u16; 16],
}

impl ChunkView {
    fn new(
        names: &mut Names,
        set: &Settings,
        sections: &[Section],
        biome_names: &[&str; 16],
    ) -> Self {
        let min_sec = set.min_y >> 4;
        let n = ((set.max_y - set.min_y) >> 4) as usize;
        let mut out: Vec<Option<Blocks>> = (0..n).map(|_| None).collect();
        for s in sections {
            let i = i32::from(s.y) - min_sec;
            if i < 0 || i as usize >= n {
                continue;
            }
            let pal: Vec<u16> = s
                .block_states
                .palette
                .iter()
                .map(|p| names.raw(&p.name, p.properties.as_ref()))
                .collect();
            let blocks = match (&s.block_states.data, pal.len()) {
                (_, 0) => continue,
                (Some(data), len) if len > 1 => {
                    let bits = (usize::BITS - (len - 1).leading_zeros()).max(4) as usize;
                    let per = 64 / bits;
                    let mask = (1u64 << bits) - 1;
                    let mut b = Box::new([0u16; 4096]);
                    for (k, v) in b.iter_mut().enumerate() {
                        let long = data.get(k / per).copied().unwrap_or(0) as u64;
                        let idx = ((long >> ((k % per) * bits)) & mask) as usize;
                        *v = pal.get(idx).copied().unwrap_or(pal[0]);
                    }
                    Blocks::Mixed(b)
                }
                _ => Blocks::Uniform(pal[0]),
            };
            out[i as usize] = Some(blocks);
        }
        // Missing sections load with plains (`LevelChunkSection(biomeRegistry)`); Arnis repeats
        // the chunk's biome grid in every section it writes.
        let sea_sec = (set.sea >> 4) - min_sec;
        let at_sea = out.get(sea_sec as usize).is_some_and(|s| s.is_some());
        let plains = names.biome("minecraft:plains");
        let biome = std::array::from_fn(|i| {
            if at_sea {
                names.biome(biome_names[i])
            } else {
                plains
            }
        });
        Self {
            sections: out,
            biome,
        }
    }

    #[inline]
    fn raw(&self, min_y: i32, x: usize, y: i32, z: usize) -> Option<u16> {
        let rel = y - min_y;
        match self.sections.get((rel >> 4) as usize)? {
            None => None,
            Some(Blocks::Uniform(id)) => Some(*id),
            Some(Blocks::Mixed(b)) => Some(b[((rel & 15) as usize) * 256 + z * 16 + x]),
        }
    }
}

/// How a material passes light, as the game's light engine sees it (close enough for LODs).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pass {
    /// Air, glass: sky light goes straight down undimmed.
    Clear,
    /// Leaves, water, ice: one level less per block.
    Dim,
    /// Not a full cube (slabs, stairs, fences, plants...): light gets in less one level, sky light
    /// does not go straight through.
    Partial,
    /// Shut at the top (top slabs, upside-down stairs): light only from the sides.
    PartialTop,
    /// Full opaque cube: dark inside.
    Opaque,
}

fn pass_of(m: &str) -> Pass {
    let n = m.strip_prefix("minecraft:").unwrap_or(m);
    if n.ends_with("air")
        || n == "light"
        || (n.contains("glass") && !n.contains("pane") && n != "tinted_glass")
    {
        return Pass::Clear;
    }
    if n.ends_with("leaves")
        || matches!(
            n,
            "water" | "ice" | "frosted_ice" | "bubble_column" | "slime_block" | "honey_block"
        )
    {
        return Pass::Dim;
    }
    const PARTIAL: &[&str] = &[
        "stairs",
        "fence",
        "wall",
        "pane",
        "_bars",
        "door",
        "trapdoor",
        "carpet",
        "torch",
        "lantern",
        "chain",
        "sign",
        "banner",
        "rail",
        "button",
        "pressure_plate",
        "flower",
        "sapling",
        "short_grass",
        "tall_grass",
        "fern",
        "vine",
        "ladder",
        "_bed",
        "chest",
        "candle",
        "pot",
        "head",
        "skull",
        "campfire",
        "snow",
        "lever",
        "scaffolding",
        "cobweb",
        "lily_pad",
        "bell",
        "anvil",
        "cauldron",
        "hopper",
        "brewing_stand",
        "enchanting_table",
        "lectern",
        "cake",
        "end_rod",
        "lightning_rod",
        "azalea",
        "dripleaf",
        "amethyst_bud",
        "amethyst_cluster",
        "dripstone",
        "brown_mushroom",
        "red_mushroom",
        "wheat",
        "carrots",
        "potatoes",
        "beetroots",
        "sugar_cane",
        "cactus",
        "bamboo",
        "grindstone",
        "stonecutter",
        "daylight_detector",
        "repeater",
        "comparator",
        "redstone_wire",
        "tripwire",
        "coral",
        "kelp",
        "seagrass",
        "pickle",
        "bush",
        "roots",
        "sprouts",
        "petals",
        "lichen",
        "moss_carpet",
        "farmland",
        "dirt_path",
        "conduit",
        "beacon",
        "spawner",
        "tulip",
        "dandelion",
        "poppy",
        "orchid",
        "allium",
        "bluet",
        "daisy",
        "cornflower",
        "lily_of_the_valley",
        "rose",
        "lilac",
        "peony",
        "sunflower",
        "berry",
        "frogspawn",
        "hanging",
        "rod",
        "ladder",
    ];
    if PARTIAL.iter().any(|p| n.contains(p)) {
        Pass::Partial
    } else {
        Pass::Opaque
    }
}

/// Light a material gives off (unlit states, which Arnis writes, give none).
fn emission_of(m: &str, lit: bool) -> u8 {
    match m.strip_prefix("minecraft:").unwrap_or(m) {
        "redstone_lamp" if lit => 15,
        "furnace" | "smoker" | "blast_furnace" if lit => 13,
        "redstone_torch" | "redstone_wall_torch" if lit => 7,
        "beacon"
        | "conduit"
        | "end_gateway"
        | "end_portal"
        | "fire"
        | "glowstone"
        | "jack_o_lantern"
        | "lantern"
        | "lava"
        | "ochre_froglight"
        | "pearlescent_froglight"
        | "verdant_froglight"
        | "sea_lantern"
        | "shroomlight"
        | "campfire" => 15,
        "end_rod" | "torch" | "wall_torch" => 14,
        "crying_obsidian" | "soul_lantern" | "soul_torch" | "soul_wall_torch" | "soul_campfire" => {
            10
        }
        "glow_lichen" => 7,
        "sculk_catalyst" => 6,
        "magma_block" => 3,
        "brewing_stand" | "brown_mushroom" => 1,
        _ => 0,
    }
}

#[derive(Clone, Copy)]
struct Point {
    id: u32,
    start: i32,
    height: i32,
    /// Where DHS reads the point's light: one above the run's top block.
    sample: i32,
    sky: u8,
    block: u8,
}

impl Point {
    /// `DataPoint`: id 32 bits, height 12, start Y 12, sky light 4, block light 4.
    fn pack(&self) -> u64 {
        u64::from(self.id)
            | ((self.height as u64) & 0xFFF) << 32
            | ((self.start as u64) & 0xFFF) << 44
            | (u64::from(self.sky) & 0xF) << 56
            | (u64::from(self.block) & 0xF) << 60
    }
}

/// One section's columns before compression: `data` as DHS's `encodeData` feeds the compressor,
/// and the mapping strings in id order.
struct Built {
    x: i32,
    z: i32,
    data: Vec<u8>,
    mapping: Vec<String>,
}

/// Sky and block light of a 64 x 64 section between two heights: straight-down sky light, then
/// both spread a level a block, as the game does. The server also gets light from the neighbouring
/// sections, which this does not see.
struct Light {
    lo: i32,
    hi: i32,
    sky: Vec<u8>,
    block: Vec<u8>,
}

impl Light {
    /// `spread` off: straight-down sky light only and no block light (`lean`: fewer distinct values, smaller rows).
    fn new(
        lo: i32,
        hi: i32,
        spread: bool,
        pass_at: impl Fn(usize, usize, i32) -> (Pass, u8),
    ) -> Self {
        let h = (hi - lo + 1).max(0) as usize;
        let idx = |x: usize, y: usize, z: usize| (y * WIDTH + x) * WIDTH + z;
        let n = h * WIDTH * WIDTH;
        let (mut sky, mut block, mut open) = (vec![0u8; n], vec![0u8; n], vec![true; n]);
        for x in 0..WIDTH {
            for z in 0..WIDTH {
                let mut s = 15u8;
                for y in (0..h).rev() {
                    let (p, e) = pass_at(x, z, lo + y as i32);
                    let i = idx(x, y, z);
                    block[i] = if spread { e } else { 0 };
                    sky[i] = match p {
                        Pass::Clear => s,
                        Pass::Dim => {
                            s = s.saturating_sub(1);
                            s
                        }
                        Pass::Partial => std::mem::replace(&mut s, 0).saturating_sub(1),
                        Pass::PartialTop => {
                            s = 0;
                            0
                        }
                        Pass::Opaque => {
                            open[i] = false;
                            s = 0;
                            0
                        }
                    };
                }
            }
        }
        for grid in [&mut sky, &mut block].into_iter().filter(|_| spread) {
            let mut q: std::collections::VecDeque<usize> =
                (0..n).filter(|&i| grid[i] > 1).collect();
            while let Some(i) = q.pop_front() {
                let v = grid[i];
                if v <= 1 {
                    continue;
                }
                let (y, r) = (i / (WIDTH * WIDTH), i % (WIDTH * WIDTH));
                let (x, z) = (r / WIDTH, r % WIDTH);
                let mut go = |j: usize| {
                    if open[j] && grid[j] < v - 1 {
                        grid[j] = v - 1;
                        q.push_back(j);
                    }
                };
                if x > 0 {
                    go(idx(x - 1, y, z));
                }
                if x + 1 < WIDTH {
                    go(idx(x + 1, y, z));
                }
                if z > 0 {
                    go(idx(x, y, z - 1));
                }
                if z + 1 < WIDTH {
                    go(idx(x, y, z + 1));
                }
                if y > 0 {
                    go(idx(x, y - 1, z));
                }
                if y + 1 < h {
                    go(idx(x, y + 1, z));
                }
            }
        }
        Self { lo, hi, sky, block }
    }

    fn at(&self, x: usize, y: i32, z: usize) -> (u8, u8) {
        if y > self.hi {
            return (15, 0);
        }
        if y < self.lo {
            return (0, 0);
        }
        let i = (((y - self.lo) as usize) * WIDTH + x) * WIDTH + z;
        (self.sky[i], self.block[i])
    }
}

/// `FastOverworldBuilder.generate` over 16 chunk views (`[chunk_x % 4 * 4 + chunk_z % 4]`).
fn build(
    names: &Names,
    set: &Settings,
    sx: i32,
    sz: i32,
    chunks: &[Option<ChunkView>; 16],
) -> Built {
    let (min_y, max_y) = (set.min_y, set.max_y);
    let height = max_y - min_y;
    let rel_sea = set.sea - min_y;
    let first_y = height - 1;
    let mut ids: FnvHashMap<(u16, u16), u32> = FnvHashMap::default();
    let mut mapping: Vec<String> = Vec::new();
    let air_mat = names.raw_mat[names.raw["minecraft:air#"] as usize];
    let mat_at = |x: usize, y: i32, z: usize| -> (u16, bool) {
        match chunks[(x >> 4) * 4 + (z >> 4)]
            .as_ref()
            .and_then(|c| c.raw(min_y, x & 15, y, z & 15))
        {
            Some(r) => (names.raw_mat[r as usize], names.raw_air[r as usize]),
            None => (air_mat, true),
        }
    };
    let is_air = |m: u16| names.mat_air[m as usize];
    let mat_named = |n: &str| names.mat_ids.get(n).copied().unwrap_or(u16::MAX);
    let (stone_mat, bedrock_mat, water_mat) = (
        mat_named("minecraft:stone"),
        mat_named("minecraft:bedrock"),
        mat_named("minecraft:water"),
    );
    let mut id_of = |key: (u16, u16)| -> u32 {
        *ids.entry(key).or_insert_with(|| {
            mapping.push(format!(
                "{}_DH-BSW_{}",
                names.biomes[key.0 as usize], names.mats[key.1 as usize]
            ));
            (mapping.len() - 1) as u32
        })
    };
    let mut columns: Vec<Vec<Point>> = Vec::with_capacity(WIDTH * WIDTH);
    let (mut min_top, mut max_top) = (i32::MAX, i32::MIN);
    for x in 0..WIDTH {
        for z in 0..WIDTH {
            let mut column: Vec<Point> = Vec::with_capacity(8);
            let Some(c) = &chunks[(x >> 4) * 4 + (z >> 4)] else {
                // A chunk not written: DHS would build from a dummy; an empty column is closest.
                columns.push(column);
                continue;
            };
            let (lx, lz) = (x & 15, z & 15);
            // Heightmap MOTION_BLOCKING as Arnis writes it: first Y above the highest non-air.
            let mut top = min_y;
            'h: for (i, s) in c.sections.iter().enumerate().rev() {
                if s.is_none() {
                    continue;
                }
                for ly in (0..16).rev() {
                    let y = min_y + (i as i32) * 16 + ly;
                    if !mat_at(x, y, z).1 {
                        top = y + 1;
                        break 'h;
                    }
                }
            }
            let mut top_layer = top.clamp(min_y, max_y - 1);
            // include_non-colliding_top_layer
            while top_layer + 1 < max_y {
                if is_air(mat_at(x, top_layer + 1, z).0) {
                    break;
                }
                top_layer += 1;
            }
            min_top = min_top.min(top_layer);
            max_top = max_top.max(top_layer);
            let rel_top = top_layer - min_y;
            let biome = c.biome[(lz >> 2) * 4 + (lx >> 2)];
            let mut solid: Option<i32> = None;
            let mut prev: Option<usize> = None;
            let mut last_mat = air_mat;
            let mut rel_y = first_y;
            while solid.is_none_or(|g| rel_y >= g) && rel_y >= 0 {
                let wy = min_y + rel_y;
                let (m, _) = mat_at(x, wy, z);
                if solid.is_none() && names.mat_ground[m as usize] {
                    solid = Some(match set.mode {
                        Mode::Exact => (rel_y - 10).min(rel_sea - 10),
                        Mode::Lean => rel_y - set.depth,
                    });
                }
                // No natural ground over the floor (a street on bedrock-near land, a lake bed of
                // clay): the floor's top ends the detail instead of running into the void.
                if set.floor && solid.is_none() && m == bedrock_mat {
                    solid = Some(rel_y);
                }
                let id = id_of((biome, m));
                match prev {
                    Some(p) if column[p].id == id => {
                        column[p].start -= 1;
                        column[p].height += 1;
                    }
                    _ => {
                        let sample = (wy + 1).clamp(min_y, max_y - 1);
                        let mut pt = Point {
                            id,
                            start: rel_y,
                            height: 1,
                            sample,
                            sky: 0,
                            block: 0,
                        };
                        if is_air(m) && rel_y == first_y {
                            pt.start = rel_top + 1;
                            pt.height = height - rel_top;
                            rel_y = pt.start;
                        }
                        column.push(pt);
                        prev = Some(column.len() - 1);
                        last_mat = m;
                    }
                }
                rel_y -= 1;
            }
            if let Some(p) = prev {
                if set.fill_stone
                    && stone_mat != u16::MAX
                    && !is_air(last_mat)
                    && last_mat != water_mat
                    && last_mat != bedrock_mat
                {
                    column[p].id = id_of((biome, stone_mat));
                }
                // The world's floor under this column: the first bedrock under the run's bottom,
                // then down through it. The run reaches the top of the floor; the floor itself
                // is one bedrock point (its skirt included), and nothing is under it (the void).
                let mut y = column[p].start - 1;
                let floor_top = if set.floor {
                    while y >= 0 && mat_at(x, min_y + y, z).0 != bedrock_mat {
                        y -= 1;
                    }
                    (y >= 0).then_some(y)
                } else {
                    None
                };
                match floor_top {
                    None if set.fixed > 0 => {
                        let top = column[p].start + column[p].height;
                        column[p].start = (top - set.fixed).max(0);
                        column[p].height = top - column[p].start;
                    }
                    // fast_underfill (DHS): the bottom point reaches the bottom of the world
                    None => {
                        column[p].height += column[p].start;
                        column[p].start = 0;
                    }
                    Some(top) => {
                        while y >= 0 && mat_at(x, min_y + y, z).0 == bedrock_mat {
                            y -= 1;
                        }
                        let bottom = y + 1;
                        if last_mat == bedrock_mat || !set.floor_point {
                            column[p].height += column[p].start - bottom;
                            column[p].start = bottom;
                        } else {
                            column[p].height += column[p].start - (top + 1);
                            column[p].start = top + 1;
                            let id = id_of((biome, bedrock_mat));
                            let sample = (min_y + top + 1).clamp(min_y, max_y - 1);
                            column.push(Point {
                                id,
                                start: bottom,
                                height: top - bottom + 1,
                                sample,
                                sky: 0,
                                block: 0,
                            });
                        }
                    }
                }
            }
            columns.push(column);
        }
    }
    let light = if max_top >= min_top {
        Light::new(
            (min_top - 16).max(min_y),
            (max_top + 1).min(max_y - 1),
            set.mode == Mode::Exact,
            |x, z, y| match chunks[(x >> 4) * 4 + (z >> 4)]
                .as_ref()
                .and_then(|c| c.raw(min_y, x & 15, y, z & 15))
            {
                Some(r) => (names.raw_pass[r as usize], names.raw_emit[r as usize]),
                None => (Pass::Clear, 0),
            },
        )
    } else {
        Light {
            lo: 0,
            hi: -1,
            sky: Vec::new(),
            block: Vec::new(),
        }
    };
    let mut data = Vec::with_capacity(64 * 1024);
    for (i, column) in columns.iter_mut().enumerate() {
        data.extend_from_slice(&(column.len() as u16).to_be_bytes());
        for p in column.iter_mut() {
            (p.sky, p.block) = light.at(i / WIDTH, p.sample, i % WIDTH);
            data.extend_from_slice(&p.pack().to_be_bytes());
        }
    }
    Built {
        x: sx,
        z: sz,
        data,
        mapping,
    }
}

/// XZ with one LZMA2 filter and CRC64, the dictionary sized as `Lod.compress` sizes it.
pub(crate) fn xz(input: &[u8], preset: u32) -> Vec<u8> {
    use std::io::Write;
    let mut dict = 4096u32; // LZMA2Options.DICT_SIZE_MIN
    while (dict as usize) < input.len() && dict < MAX_DICT {
        dict <<= 1;
    }
    let mut opts = xz2::stream::LzmaOptions::new_preset(preset).expect("xz preset");
    opts.dict_size(dict);
    let mut filters = xz2::stream::Filters::new();
    filters.lzma2(&opts);
    let stream = xz2::stream::Stream::new_stream_encoder(&filters, xz2::stream::Check::Crc64)
        .expect("xz encoder");
    let mut enc =
        xz2::write::XzEncoder::new_stream(Vec::with_capacity(input.len() / 4 + 64), stream);
    enc.write_all(input).expect("xz write");
    enc.finish().expect("xz finish")
}

fn constant_blobs(preset: u32) -> &'static (Vec<u8>, Vec<u8>) {
    static B: OnceLock<(Vec<u8>, Vec<u8>)> = OnceLock::new();
    B.get_or_init(|| {
        (
            xz(&[GEN_STEP_LIGHT; WIDTH * WIDTH], preset),
            xz(&[0; WIDTH * WIDTH], preset),
        )
    })
}

/// `Lod.encode`.
fn encode(b: &Built, preset: u32, now_ms: i64) -> Vec<u8> {
    let data = xz(&b.data, preset);
    let mut m = Vec::with_capacity(b.mapping.len() * 40 + 4);
    m.extend_from_slice(&(b.mapping.len() as i32).to_be_bytes());
    for s in &b.mapping {
        // writeShortString: the UTF-16 length, then UTF-8 (names are ASCII).
        m.extend_from_slice(&(s.encode_utf16().count() as u16).to_be_bytes());
        m.extend_from_slice(s.as_bytes());
    }
    let mapping = xz(&m, preset);
    let (gen, wct) = constant_blobs(preset);
    let pos: u64 = 6 | ((b.x as u64) & 0x0FFF_FFFF) << 8 | ((b.z as u64) & 0x0FFF_FFFF) << 36;
    let mut o = Vec::with_capacity(data.len() + mapping.len() + 200);
    o.extend_from_slice(&pos.to_be_bytes());
    o.extend_from_slice(&0i32.to_be_bytes()); // checksum
    {
        let blob = &data;
        o.extend_from_slice(&(blob.len() as i32).to_be_bytes());
        o.extend_from_slice(blob);
    }
    o.extend_from_slice(&[0u8; 16]); // adjacent data: four empty
    for blob in [gen, wct, &mapping] {
        o.extend_from_slice(&(blob.len() as i32).to_be_bytes());
        o.extend_from_slice(blob);
    }
    o.push(DATA_FORMAT_VERSION);
    o.push(COMPRESSION_LZMA2);
    o.extend_from_slice(&[1, 0, 0]); // apply to parent, not to children, no regenerate
    o.extend_from_slice(&now_ms.to_be_bytes());
    o.extend_from_slice(&now_ms.to_be_bytes());
    o
}

/// The rows of one region, fed chunk by chunk as the region writer goes (any order).
pub(crate) struct RegionDhs {
    set: &'static Settings,
    rx: i32,
    rz: i32,
    out: PathBuf,
    names: Names,
    /// 64 sections x 16 chunks.
    chunks: Vec<[Option<ChunkView>; 16]>,
    /// Sections are built and compressed on the rayon pool while the region writer goes on.
    tx: std::sync::mpsc::Sender<(i32, i32, Vec<u8>)>,
    done: std::sync::mpsc::Receiver<(i32, i32, Vec<u8>)>,
    spawned: usize,
    now_ms: i64,
    pub(crate) build_ms: f64,
}

impl RegionDhs {
    /// `None` unless `ARNIS_DHS_LOD` asks for rows. `region_dir` is where `r.x.z.*` goes.
    pub(crate) fn start(region_dir: &Path, rx: i32, rz: i32) -> Option<Self> {
        let set = settings()?;
        let out = region_dir.parent().unwrap_or(region_dir).join("lod");
        let mut names = Names::default();
        names.raw("minecraft:air", None);
        if set.floor || set.fill_stone {
            names.raw("minecraft:stone", None);
            names.raw("minecraft:bedrock", None);
        }
        let (tx, done) = std::sync::mpsc::channel();
        Some(Self {
            set,
            rx,
            rz,
            out,
            names,
            chunks: (0..64).map(|_| std::array::from_fn(|_| None)).collect(),
            tx,
            done,
            spawned: 0,
            now_ms: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_millis() as i64),
            build_ms: 0.0,
        })
    }

    /// One chunk (absolute coordinates) with its biome grid. A section is built once its 16 chunks are in.
    pub(crate) fn chunk(
        &mut self,
        chunk_x: i32,
        chunk_z: i32,
        sections: &[Section],
        biome_names: &[&str; 16],
    ) {
        let t = std::time::Instant::now();
        let (lx, lz) = ((chunk_x & 31) as usize, (chunk_z & 31) as usize);
        let sec = (lx >> 2) * 8 + (lz >> 2);
        let view = ChunkView::new(&mut self.names, self.set, sections, biome_names);
        self.chunks[sec][(lx & 3) * 4 + (lz & 3)] = Some(view);
        if self.chunks[sec].iter().all(|c| c.is_some()) {
            self.flush(sec);
        }
        self.build_ms += t.elapsed().as_secs_f64() * 1e3;
    }

    fn flush(&mut self, sec: usize) {
        let chunks = std::mem::replace(&mut self.chunks[sec], std::array::from_fn(|_| None));
        if chunks.iter().all(|c| c.is_none()) {
            return;
        }
        let sx = self.rx * 8 + (sec / 8) as i32;
        let sz = self.rz * 8 + (sec % 8) as i32;
        let (names, set, tx, now) = (self.names.clone(), self.set, self.tx.clone(), self.now_ms);
        self.spawned += 1;
        rayon::spawn(move || {
            let t = crate::caves::prof::now();
            let b = build(&names, set, sx, sz, &chunks);
            let t = crate::caves::prof::lap("sv_dhs_build", t);
            let row = encode(&b, set.xz_preset, now);
            crate::caves::prof::lap("sv_dhs_xz", t);
            let _ = tx.send((sx, sz, row));
        });
    }

    /// Builds what is left, waits for every section and writes the file.
    /// Errors are printed, never fatal: a region without rows is built by DHS as before.
    pub(crate) fn finish(mut self) {
        let t = std::time::Instant::now();
        for sec in 0..64 {
            self.flush(sec);
        }
        let mut rows: Vec<(i32, i32, Vec<u8>)> = Vec::with_capacity(self.spawned);
        while rows.len() < self.spawned {
            match self.done.try_recv() {
                Ok(r) => rows.push(r),
                // Help the pool instead of blocking one of its threads.
                Err(_) => {
                    if rayon::yield_now() != Some(rayon::Yield::Executed) {
                        std::thread::sleep(std::time::Duration::from_millis(1));
                    }
                }
            }
        }
        rows.sort_by_key(|r| (r.0, r.1));
        let mut file = Vec::with_capacity(rows.iter().map(|r| r.2.len() + 20).sum::<usize>() + 10);
        file.extend_from_slice(MAGIC);
        file.extend_from_slice(&(rows.len() as u32).to_be_bytes());
        for (x, z, data) in &rows {
            file.extend_from_slice(&x.to_be_bytes());
            file.extend_from_slice(&z.to_be_bytes());
            file.extend_from_slice(&(data.len() as u32).to_be_bytes());
            file.extend_from_slice(data);
            file.extend_from_slice(&4u32.to_be_bytes());
            file.extend_from_slice(&0i32.to_be_bytes()); // beacons: an empty collection
        }
        let name = format!("r.{}.{}.dhs", self.rx, self.rz);
        let res = std::fs::create_dir_all(&self.out).and_then(|()| {
            let tmp = self.out.join(format!(".{name}.tmp"));
            std::fs::write(&tmp, &file)?;
            std::fs::rename(&tmp, self.out.join(&name))
        });
        match res {
            Ok(()) => eprintln!(
                "DHS LOD r.{}.{}: {} sections, {} bytes, {:.0} ms reading chunks, {:.0} ms waiting at the end",
                self.rx,
                self.rz,
                rows.len(),
                file.len(),
                self.build_ms,
                t.elapsed().as_secs_f64() * 1e3
            ),
            Err(e) => eprintln!("Warning: DHS LOD r.{}.{}: {e}", self.rx, self.rz),
        }
    }
}

/// `ARNIS_DHS_FROM=<region dir>`: rows for every Arnis-written `r.x.z.b_linear` there (checks and
/// measurements; the server never needs it). Rows go to `<region dir>/../lod`.
pub(crate) fn from_region_dir(dir: &Path) -> Result<(), String> {
    let mut regions = Vec::new();
    for e in std::fs::read_dir(dir).map_err(|e| e.to_string())?.flatten() {
        let n = e.file_name().to_string_lossy().to_string();
        let p: Vec<&str> = n.split('.').collect();
        if p.len() == 4 && p[0] == "r" && p[3] == "b_linear" {
            if let (Ok(x), Ok(z)) = (p[1].parse::<i32>(), p[2].parse::<i32>()) {
                regions.push((x, z));
            }
        }
    }
    regions.sort();
    if settings().is_none() {
        return Err("ARNIS_DHS_LOD is not set".into());
    }
    // A region that does not read is skipped with a warning (its land then has no rows), never fatal.
    regions.par_iter().for_each(|&(rx, rz)| {
        match std::panic::catch_unwind(|| region_rows(dir, rx, rz)) {
            Ok(Ok(())) => {}
            Ok(Err(e)) => eprintln!("Warning: DHS LOD r.{rx}.{rz}: {e}"),
            Err(_) => {
                eprintln!("Warning: DHS LOD r.{rx}.{rz}: unreadable (truncated or damaged file)")
            }
        }
    });
    Ok(())
}

fn region_rows(dir: &Path, rx: i32, rz: i32) -> Result<(), String> {
    {
        let bytes =
            std::fs::read(dir.join(format!("r.{rx}.{rz}.b_linear"))).map_err(|e| e.to_string())?;
        let mut lod = RegionDhs::start(dir, rx, rz).ok_or("ARNIS_DHS_LOD is not set")?;
        for nbt in blinear_chunks(&bytes)? {
            let c: ChunkNbt = fastnbt::from_bytes(&nbt).map_err(|e| format!("r.{rx}.{rz}: {e}"))?;
            let sections: Vec<Section> = c.sections.iter().filter_map(section_of).collect();
            let biomes = biome_grid(&sections);
            let names: [&str; 16] = std::array::from_fn(|i| biomes[i].as_str());
            lod.chunk(c.x, c.z, &sections, &names);
        }
        lod.finish();
        Ok(())
    }
}

#[derive(serde::Deserialize)]
struct ChunkNbt {
    #[serde(rename = "xPos")]
    x: i32,
    #[serde(rename = "zPos")]
    z: i32,
    #[serde(default)]
    sections: Vec<fastnbt::Value>,
}

/// A section as Arnis or the server saved it: the server writes a palette entry without properties as a bare
/// name string (`{"": name}` in a mixed list), and may leave out `block_states` (a section with light only).
/// A palette entry that does not read drops the section rather than shifting the indices of the others.
fn section_of(v: &fastnbt::Value) -> Option<Section> {
    use fastnbt::Value;
    let Value::Compound(m) = v else { return None };
    let y = match m.get("Y")? {
        Value::Byte(y) => *y,
        Value::Short(y) => *y as i8,
        Value::Int(y) => *y as i8,
        _ => return None,
    };
    let Some(Value::Compound(bs)) = m.get("block_states") else {
        return None;
    };
    let Some(Value::List(pal)) = bs.get("palette") else {
        return None;
    };
    // 26.x writes a palette that mixes bare names and compounds as a list of compounds, the bare
    // names wrapped as `{"": name}`. Dropping those shifted every index: surface sections of
    // server-saved land came out as air or one block.
    let palette: Vec<PaletteItem> = pal
        .iter()
        .cloned()
        .map(crate::saved_chunks::palette_item)
        .collect::<Option<_>>()?;
    let data = match bs.get("data") {
        Some(Value::LongArray(a)) => Some(a.clone()),
        _ => None,
    };
    let mut other = FnvHashMap::default();
    if let Some(b) = m.get("biomes") {
        other.insert("biomes".to_string(), b.clone());
    }
    Some(Section {
        block_states: Blockstates {
            palette,
            data,
            other: FnvHashMap::default(),
        },
        y,
        other,
    })
}

fn biome_grid(sections: &[Section]) -> [String; 16] {
    use fastnbt::Value;
    for s in sections {
        let Some(Value::Compound(b)) = s.other.get("biomes") else {
            continue;
        };
        let Some(Value::List(pal)) = b.get("palette") else {
            continue;
        };
        let pal: Vec<String> = pal
            .iter()
            .filter_map(|v| match v {
                Value::String(s) => Some(s.clone()),
                _ => None,
            })
            .collect();
        let Some(first) = pal.first() else { continue };
        let mut out: [String; 16] = std::array::from_fn(|_| first.clone());
        if let (Some(Value::LongArray(data)), true) = (b.get("data"), pal.len() > 1) {
            let bits = (pal.len() - 1).ilog2() + 1;
            let per = (64 / bits) as usize;
            for (cell, name) in out.iter_mut().enumerate() {
                let long = data.get(cell / per).copied().unwrap_or(0) as u64;
                let i = (long >> ((cell % per) as u32 * bits)) & ((1 << bits) - 1);
                *name = pal
                    .get(i as usize)
                    .cloned()
                    .unwrap_or_else(|| first.clone());
            }
        }
        return out;
    }
    std::array::from_fn(|_| "minecraft:plains".to_string())
}

/// The chunk NBTs of a B_Linear v3 file (the layout `manifest.py` checks).
fn blinear_chunks(b: &[u8]) -> Result<Vec<Vec<u8>>, String> {
    let be32 = |o: usize| i32::from_be_bytes(b[o..o + 4].try_into().unwrap());
    if b.len() < 142 || b[8] != 3 {
        return Err("not a b_linear v3 file".into());
    }
    let mut out = Vec::new();
    for k in 0..16 {
        let off = u64::from_be_bytes(b[14 + 8 * k..22 + 8 * k].try_into().unwrap()) as usize;
        if off == 0 {
            continue;
        }
        let (rl, cl) = (be32(off) as usize, be32(off + 4) as usize);
        let r = zstd::bulk::decompress(&b[off + 8..off + 8 + cl], rl).map_err(|e| e.to_string())?;
        let mut c = 0;
        for _ in 0..64 {
            let m = i32::from_be_bytes(r[c..c + 4].try_into().unwrap()) as usize;
            c += 4;
            if m == 0 {
                continue;
            }
            out.push(r[c + 16..c + m].to_vec());
            c += m;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use fastnbt::Value;
    use std::collections::HashMap;

    fn compound(kv: Vec<(&str, Value)>) -> Value {
        Value::Compound(
            kv.into_iter()
                .map(|(k, v)| (k.to_string(), v))
                .collect::<HashMap<_, _>>(),
        )
    }

    /// A surface section as Leaf 26.3 saves it: stone and air have no properties, snow has, so the
    /// palette is a mixed list and the bare names come wrapped as `{"": name}`.
    #[test]
    fn server_saved_mixed_palette_keeps_every_entry_in_order() {
        let s = |v: &str| Value::String(v.to_string());
        let snow = compound(vec![
            ("Name", s("minecraft:snow")),
            ("Properties", compound(vec![("layers", s("1"))])),
        ]);
        let pal = vec![
            compound(vec![("", s("minecraft:stone"))]),
            compound(vec![("", s("minecraft:air"))]),
            snow,
        ];
        let sec = compound(vec![
            ("Y", Value::Byte(117)),
            (
                "block_states",
                compound(vec![
                    ("palette", Value::List(pal)),
                    (
                        "data",
                        Value::LongArray(fastnbt::LongArray::new(vec![0; 256])),
                    ),
                ]),
            ),
        ]);
        let got = section_of(&sec).expect("section reads");
        let names: Vec<&str> = got
            .block_states
            .palette
            .iter()
            .map(|p| p.name.as_str())
            .collect();
        assert_eq!(
            names,
            ["minecraft:stone", "minecraft:air", "minecraft:snow"]
        );
        assert!(got.block_states.palette[2].properties.is_some());
        // a plain (not mixed) list of bare names, as for a stone-only section
        let plain = compound(vec![
            ("Y", Value::Byte(3)),
            (
                "block_states",
                compound(vec![("palette", Value::List(vec![s("minecraft:stone")]))]),
            ),
        ]);
        assert_eq!(
            section_of(&plain).unwrap().block_states.palette[0].name,
            "minecraft:stone"
        );
    }
}
