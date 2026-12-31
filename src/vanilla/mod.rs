//! The structure kinds, their records in the chunks and the datapack that goes with them.
//!
//! Sources: `structures` of a chunk, `starts` and `References` with the packed chunk position:
//! minecraft.wiki "Chunk format". Structure sets, `random_spread`, empty lists: minecraft.wiki
//! "Structure set". The set and structure ids are the file names under `data/minecraft/worldgen/`.
//! Pack numbers: minecraft.wiki "Pack.mcmeta". Own design: the structures we place are redefined as
//! jigsaws from the empty pool, so that the game builds nothing of them anywhere, and listed in
//! our own sets with every chunk a candidate, so that `/locate` comes to our records. (The
//! wiki does not say how `/locate` searches; check it in the game after a change here.)

pub mod cities;
pub mod files;
pub mod mild;

use crate::caves::structures::Bbox;
use crate::world_editor::WorldEditor;
use serde_json::{json, Value};
use std::path::Path;

/// One kind the program knows by name.
pub struct Kind {
    pub name: &'static str,
    pub underground: bool,
    /// The folder of templates under `data/minecraft/structure/` it is built from, or empty.
    pub needs_files: &'static str,
}

const fn kind(name: &'static str, underground: bool, needs_files: &'static str) -> Kind {
    Kind {
        name,
        underground,
        needs_files,
    }
}

pub const MINESHAFT: usize = 0;
pub const DUNGEON: usize = 1;
pub const TRIAL_CHAMBER: usize = 2;
pub const RUINED_PORTAL: usize = 3;
pub const STRONGHOLD: usize = 13;
/// Kinds that have a rate (the stronghold has its own option).
const BY_RATE: usize = STRONGHOLD;

pub const KINDS: [Kind; 14] = [
    kind("mineshaft", true, ""),
    kind("dungeon", true, ""),
    kind("trialchamber", true, "trial_chambers"),
    kind("ruinedportal", false, "ruined_portal"),
    kind("shipwreck", false, "shipwreck"),
    kind("oceanruin", false, "underwater_ruin"),
    kind("buriedtreasure", false, ""),
    kind("desertpyramid", false, ""),
    kind("jungletemple", false, ""),
    kind("igloo", false, "igloo"),
    kind("swamphut", false, ""),
    kind("desertwell", false, ""),
    kind("fossil", false, "fossil"),
    kind("stronghold", true, ""),
];

pub const MAX_RATE: u16 = 300;

/// Percent per kind of `KINDS`; 0 is off.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rates(pub [u16; BY_RATE]);

impl Rates {
    pub fn get(&self, kind: usize) -> u16 {
        self.0.get(kind).copied().unwrap_or(0)
    }

    /// The kinds whose templates `data` does not have go to 0, with one warning naming them.
    pub fn drop_without_files(&mut self, data: Option<&Path>) {
        let mut left_out = Vec::new();
        for (k, kind) in KINDS[..BY_RATE].iter().enumerate() {
            let has = |d: &Path| {
                d.join("data/minecraft/structure")
                    .join(kind.needs_files)
                    .is_dir()
            };
            if self.0[k] > 0 && !kind.needs_files.is_empty() && !data.is_some_and(has) {
                self.0[k] = 0;
                left_out.push(kind.name);
            }
        }
        if !left_out.is_empty() {
            crate::progress::warn(&format!(
                "Left out without Minecraft's files (--structure-data): {}",
                left_out.join(", ")
            ));
        }
    }

    pub fn any(&self) -> bool {
        self.0.iter().any(|r| *r > 0)
    }

    pub fn surface(&self) -> bool {
        (0..BY_RATE).any(|k| self.get(k) > 0 && !KINDS[k].underground)
    }

    pub fn underground(&self) -> bool {
        (0..BY_RATE).any(|k| self.get(k) > 0 && KINDS[k].underground)
    }

    /// `name=percent,...`, a bare name is 100, `all` every kind at 100, `none` nothing.
    pub fn parse(list: &str) -> Result<Rates, String> {
        let mut out = Rates::default();
        out.apply(list)?;
        Ok(out)
    }

    pub fn apply(&mut self, list: &str) -> Result<(), String> {
        for item in list.split(',').map(str::trim).filter(|n| !n.is_empty()) {
            let (name, rate) = match item.split_once('=') {
                Some((n, r)) => (
                    n.trim(),
                    r.trim()
                        .parse::<u16>()
                        .ok()
                        .filter(|r| *r <= MAX_RATE)
                        .ok_or_else(|| format!("'{item}': a percent from 0 to {MAX_RATE}"))?,
                ),
                None => (item, 100),
            };
            match (name, KINDS[..BY_RATE].iter().position(|k| k.name == name)) {
                ("all", _) => self.0 = [rate; BY_RATE],
                ("none", _) => self.0 = [0; BY_RATE],
                (_, Some(k)) => self.0[k] = rate,
                _ => return Err(format!("unknown structure '{name}'")),
            }
        }
        Ok(())
    }
}

/// One placed structure, for the record in the chunks.
pub struct Record {
    pub kind: usize,
    pub id: &'static str,
    pub bb: Bbox,
}

/// Writes what of `records` falls to this call: a chunk belongs to the call whose box holds its
/// north west block. The start goes into the chunk of the box's middle, a reference into every
/// chunk the box touches. Returns the starts written.
pub fn write_records(
    editor: &mut WorldEditor,
    records: &[Record],
    (min_x, max_x, min_z, max_z): (i32, i32, i32, i32),
) -> usize {
    let owns = |(cx, cz): (i32, i32)| {
        (min_x..=max_x).contains(&(cx * 16)) && (min_z..=max_z).contains(&(cz * 16))
    };
    let mut starts = 0;
    for r in records {
        let bb = &r.bb;
        let start = ((bb.x0 + bb.x1) >> 5, (bb.z0 + bb.z1) >> 5);
        if owns(start) && editor.add_structure_start(r.id, start, bb) {
            starts += 1;
        }
        for cx in bb.x0 >> 4..=bb.x1 >> 4 {
            for cz in bb.z0 >> 4..=bb.z1 >> 4 {
                if owns((cx, cz)) {
                    editor.add_structure_reference(r.id, (cx, cz), start);
                }
            }
        }
    }
    starts
}

const PACK: &str = "arnis_structures";

/// The game's structure set of a kind and the structures of it that we place.
fn set_of(kind: usize) -> Option<(&'static str, &'static [&'static str])> {
    Some(match KINDS.get(kind)?.name {
        "mineshaft" => ("mineshafts", &["mineshaft", "mineshaft_mesa"]),
        "trialchamber" => ("trial_chambers", &["trial_chambers"]),
        "ruinedportal" => (
            "ruined_portals",
            &[
                "ruined_portal",
                "ruined_portal_desert",
                "ruined_portal_jungle",
                "ruined_portal_swamp",
                "ruined_portal_mountain",
                "ruined_portal_ocean",
            ],
        ),
        "shipwreck" => ("shipwrecks", &["shipwreck", "shipwreck_beached"]),
        "oceanruin" => ("ocean_ruins", &["ocean_ruin_cold", "ocean_ruin_warm"]),
        "buriedtreasure" => ("buried_treasures", &["buried_treasure"]),
        "desertpyramid" => ("desert_pyramids", &["desert_pyramid"]),
        "jungletemple" => ("jungle_temples", &["jungle_pyramid"]),
        "igloo" => ("igloos", &["igloo"]),
        "swamphut" => ("swamp_huts", &["swamp_hut"]),
        "stronghold" => ("strongholds", &["stronghold"]),
        _ => return None,
    })
}

fn random_spread(spacing: u32, separation: u32, salt: u32) -> Value {
    json!({"type": "minecraft:random_spread", "spacing": spacing, "separation": separation, "salt": salt})
}

/// A structure that is never built: a jigsaw from the empty pool. The witch and the cat of a
/// swamp hut (minecraft.wiki "Swamp Hut") still come from its record.
fn unbuilt(id: &str) -> Value {
    let mut spawns = json!({});
    if id == "swamp_hut" {
        let one = |mob: &str| json!({"bounding_box": "piece", "spawns": [{"type": mob, "weight": 1, "count": 1, "minCount": 1, "maxCount": 1}]});
        spawns = json!({"monster": one("minecraft:witch"), "creature": one("minecraft:cat")});
    }
    json!({
        "type": "minecraft:jigsaw",
        "biomes": "#arnis:anywhere",
        "step": "surface_structures",
        "spawn_overrides": spawns,
        "start_pool": "minecraft:empty",
        "start_height": {"absolute": 0},
        "size": 1,
        "max_distance_from_center": 1,
        "use_expansion_hack": false,
    })
}

fn put(path: &Path, value: &Value) -> Result<(), String> {
    let fail = |e: std::io::Error| format!("{}: {e}", path.display());
    std::fs::create_dir_all(path.parent().unwrap_or(path)).map_err(fail)?;
    std::fs::write(path, value.to_string()).map_err(fail)
}

/// Adds our sets to a flat generator's `structure_overrides`: a flat world has no other sets.
fn add_overrides(list: &mut Value, sets: &[String]) {
    let mut all: Vec<String> = list
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(String::from))
        .collect();
    all.extend(sets.iter().cloned());
    all.sort();
    all.dedup();
    *list = json!(all);
}

/// Dimensions that other packs of the world define (server cells).
fn add_to_dimensions(world: &Path, sets: &[String]) -> Result<(), String> {
    let dirs = |d: std::path::PathBuf| {
        std::fs::read_dir(d)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
    };
    for pack in dirs(world.join("datapacks")) {
        for namespace in dirs(pack.join("data")) {
            for file in dirs(namespace.join("dimension")) {
                let Some(mut dim) = read_json(&file) else {
                    continue;
                };
                if dim["generator"]["type"] == "minecraft:flat" {
                    add_overrides(
                        &mut dim["generator"]["settings"]["structure_overrides"],
                        sets,
                    );
                    put(&file, &dim)?;
                }
            }
        }
    }
    Ok(())
}

/// The same in `level.dat`'s overworld.
fn add_to_level(world: &Path, sets: &[String]) -> Result<(), String> {
    use fastnbt::Value as Nbt;
    use std::io::{Read, Write};
    let path = world.join("level.dat");
    let fail = |e: std::io::Error| format!("{}: {e}", path.display());
    let mut raw = Vec::new();
    flate2::read::GzDecoder::new(std::fs::File::open(&path).map_err(fail)?)
        .read_to_end(&mut raw)
        .map_err(fail)?;
    let mut root: Nbt = fastnbt::from_bytes(&raw).map_err(|e| e.to_string())?;
    let mut at = Some(&mut root);
    for key in [
        "Data",
        "WorldGenSettings",
        "dimensions",
        "minecraft:overworld",
        "generator",
    ] {
        at = match at {
            Some(Nbt::Compound(c)) => c.get_mut(key),
            _ => None,
        };
    }
    let Some(Nbt::Compound(generator)) = at else {
        return Ok(());
    };
    if generator.get("type") != Some(&Nbt::String("minecraft:flat".to_string())) {
        return Ok(());
    }
    let Some(Nbt::Compound(settings)) = generator.get_mut("settings") else {
        return Ok(());
    };
    let list = settings
        .entry("structure_overrides".to_string())
        .or_insert_with(|| Nbt::List(Vec::new()));
    if let Nbt::List(list) = list {
        for set in sets {
            let v = Nbt::String(set.clone());
            if !list.contains(&v) {
                list.push(v);
            }
        }
    }
    let bytes = fastnbt::to_bytes(&root).map_err(|e| e.to_string())?;
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    gz.write_all(&bytes).map_err(fail)?;
    std::fs::write(&path, gz.finish().map_err(fail)?).map_err(fail)
}

/// Writes the datapack for the kinds `on` into `world` and switches it on. An earlier run's
/// kinds stay.
pub fn install(world: &Path, on: &[usize]) -> Result<(), String> {
    let root = world.join("datapacks").join(PACK);
    let mut sets = Vec::new();
    for &k in on {
        let Some((set, ids)) = set_of(k) else {
            continue;
        };
        // The game keeps its Nether portals.
        let left: &[Value] = &if set == "ruined_portals" {
            vec![json!({"structure": "minecraft:ruined_portal_nether", "weight": 1})]
        } else {
            Vec::new()
        };
        let (spacing, separation, salt) = if set == "ruined_portals" {
            (40, 15, 34222645)
        } else {
            (1, 0, 0)
        };
        put(
            &root.join(format!("data/minecraft/worldgen/structure_set/{set}.json")),
            &json!({"structures": left, "placement": random_spread(spacing, separation, salt)}),
        )?;
        // The game's own stronghold is put there with `/place`, which needs its definition.
        if k == STRONGHOLD && crate::adventure::on() {
            continue;
        }
        let list: Vec<Value> = ids
            .iter()
            .map(|id| json!({"structure": format!("minecraft:{id}"), "weight": 1}))
            .collect();
        put(
            &root.join(format!("data/arnis/worldgen/structure_set/{set}.json")),
            &json!({"structures": list, "placement": random_spread(1, 0, 0)}),
        )?;
        for id in ids {
            put(
                &root.join(format!("data/minecraft/worldgen/structure/{id}.json")),
                &unbuilt(id),
            )?;
        }
        sets.push(format!("arnis:{set}"));
    }
    if !root.exists() {
        return Ok(());
    }
    put(
        &root.join("data/arnis/tags/worldgen/biome/anywhere.json"),
        &json!({"values": ["#minecraft:is_overworld", "minecraft:the_void"]}),
    )?;
    // From 1.20.1's format on; the newer keys are what 1.21.9 and later read.
    put(
        &root.join("pack.mcmeta"),
        &json!({"pack": {
            "description": "Arnis: structures as placed in this world",
            "pack_format": 15,
            "supported_formats": {"min_inclusive": 15, "max_inclusive": i32::MAX},
            "min_format": [15, 0],
            "max_format": [i32::MAX, i32::MAX],
        }}),
    )?;
    add_to_dimensions(world, &sets)?;
    if world.join("level.dat").is_file() {
        crate::world_utils::enable_datapack_in_level_dat(world, PACK)?;
        add_to_level(world, &sets)?;
    }
    Ok(())
}

/// A JSON file as a value, `None` when it is missing or not JSON.
pub fn read_json(file: &Path) -> Option<Value> {
    serde_json::from_slice(&std::fs::read(file).ok()?).ok()
}

pub mod stronghold {
    /// Where the game's own would start for a site: the site itself here.
    pub fn start(x: i32, z: i32) -> (i32, i32) {
        (x, z)
    }

    pub fn install(_: &std::path::Path, _: &[(i32, i32)]) -> Result<(), String> {
        Ok(())
    }
}

#[cfg(test)]
mod tests;
