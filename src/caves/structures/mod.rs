//! Underground structures: monster rooms (`dungeon.rs`), mineshafts (`mineshaft.rs`) and trial
//! chambers (`trial.rs`, joined by `jigsaw.rs`). No two overlap: chambers keep their ground,
//! mineshafts go round it, monster rooms round both.
//!
//! Every structure is first planned as a pure function of the seed, the terrain, the water field,
//! `dug` and the cave carve ([`CaveShape`]), over every origin that can reach the tile, then the
//! tile writes its own part. That keeps a world the same whole or in pieces.
//!
//! The rules "never open into sea, river, tunnel or station, stay under the ground" and the margins
//! (`ROOF`, one column around) are this project's own.

pub mod stronghold_plain;

mod dungeon;
mod jigsaw;
mod mineshaft;
#[cfg(test)]
mod tests;
mod trial;

use super::density::CaveGen;
use super::shape::{CaveShape, Rect};
use crate::args::Args;
use crate::block_definitions::*;
use crate::building_facades::choose::hash64;
use crate::vanilla::{Rates, Record, DUNGEON, MINESHAFT, TRIAL_CHAMBER};
use crate::water_depth::BigWaterField;
use crate::world_editor::{terrain_floor_y, WorldEditor};
use fastnbt::Value;
use rand::rngs::ChaCha8Rng;
use rand::SeedableRng;
use std::collections::HashMap;

pub struct StructureKinds {
    pub mineshaft: bool,
    pub dungeon: bool,
    pub trialchamber: bool,
}

impl StructureKinds {
    pub fn parse(list: &str) -> Result<Self, String> {
        let mut k = Self {
            mineshaft: false,
            dungeon: false,
            trialchamber: false,
        };
        for name in list.split(',').map(str::trim).filter(|n| !n.is_empty()) {
            match name {
                "mineshaft" => k.mineshaft = true,
                "dungeon" => k.dungeon = true,
                "trialchamber" => k.trialchamber = true,
                other => {
                    return Err(format!(
                        "unknown structure '{other}' (mineshaft, dungeon, trialchamber)"
                    ))
                }
            }
        }
        if !k.mineshaft && !k.dungeon && !k.trialchamber {
            return Err("no structure named (mineshaft, dungeon, trialchamber)".to_string());
        }
        Ok(k)
    }
}

pub fn check_data(args: &Args) -> Result<(), String> {
    let asked = args.cave_structure_kinds().is_some_and(|k| k.trialchamber);
    let found = || {
        args.structure_data
            .as_deref()
            .and_then(crate::vanilla::files::resolve)
            .is_some()
    };
    if asked && !found() {
        return Err("trial chambers are built from Minecraft's own files: add --structure-data auto (or your Minecraft folder or jar).".to_string());
    }
    Ok(())
}

/// A box of blocks, both ends inside.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Bbox {
    pub x0: i32,
    pub y0: i32,
    pub z0: i32,
    pub x1: i32,
    pub y1: i32,
    pub z1: i32,
}

impl Bbox {
    fn meets(&self, o: &Bbox) -> bool {
        self.x0 <= o.x1
            && self.x1 >= o.x0
            && self.y0 <= o.y1
            && self.y1 >= o.y0
            && self.z0 <= o.z1
            && self.z1 >= o.z0
    }

    fn join(&self, o: &Bbox) -> Bbox {
        Bbox {
            x0: self.x0.min(o.x0),
            y0: self.y0.min(o.y0),
            z0: self.z0.min(o.z0),
            x1: self.x1.max(o.x1),
            y1: self.y1.max(o.y1),
            z1: self.z1.max(o.z1),
        }
    }

    /// Whether any column of the box lies in the tile.
    fn reaches(&self, t: &Rect) -> bool {
        self.x0 <= t.max_x && self.x1 >= t.min_x && self.z0 <= t.max_z && self.z1 >= t.min_z
    }
}

/// What a stronghold is placed by.
pub struct Site<'a> {
    pub target: (i32, i32),
    pub lowest: &'a dyn Fn(i32, i32) -> Option<i32>,
}

#[derive(Default)]
pub struct Counts {
    pub boxes: Vec<Bbox>,
    pub records: Vec<Record>,
}

/// Rock that stays between a structure and the ground (or water bed) above it.
const ROOF: i32 = 8;

/// What planning reads. Nothing here depends on which tile is being built.
struct Plan<'a> {
    seed: u64,
    floor: i32,
    /// The whole run's area: a structure that would leave it is not built.
    world: Rect,
    surface: &'a dyn Fn(i32, i32) -> i32,
    /// Columns with water to carve.
    wet: &'a dyn Fn(i32, i32) -> bool,
    dug: &'a dyn Fn(i32, i32) -> bool,
}

impl Plan<'_> {
    fn rng(&self, salt: u64, a: i32, b: i32) -> ChaCha8Rng {
        let mut h = hash64(self.seed ^ salt);
        for v in [a, b] {
            h = hash64(h ^ v as u32 as u64);
        }
        ChaCha8Rng::seed_from_u64(h)
    }

    /// Whether a structure may fill `b`: inside the run, above the lava sea, well under the
    /// ground, and no column in or beside it is water or dug.
    fn sound(&self, b: &Bbox) -> bool {
        let w = self.world;
        b.x0 > w.min_x
            && b.x1 < w.max_x
            && b.z0 > w.min_z
            && b.z1 < w.max_z
            && b.y0 > super::vy(-54).max(self.floor + 1)
            && (b.x0 - 1..=b.x1 + 1).all(|x| {
                (b.z0 - 1..=b.z1 + 1).all(|z| {
                    b.y1 + ROOF <= (self.surface)(x, z) && !(self.wet)(x, z) && !(self.dug)(x, z)
                })
            })
    }
}

/// Writes clipped to the tile. Cells outside are silently left to their own tile.
struct Out<'e, 'w> {
    editor: &'e mut WorldEditor<'w>,
    tile: Rect,
}

impl Out<'_, '_> {
    fn get(&self, x: i32, y: i32, z: i32) -> Option<Block> {
        self.editor.get_block_absolute(x, y, z)
    }

    fn set(&mut self, x: i32, y: i32, z: i32, b: BlockWithProperties) {
        if !self.tile.contains(x, z) {
            return;
        }
        if b.block == AIR {
            // Stays empty when a neighbour tile's halo is merged.
            self.editor.clear_block_absolute(x, y, z);
        } else {
            self.editor
                .set_block_with_properties_absolute(b, x, y, z, None, Some(&[]));
        }
    }

    fn put(&mut self, x: i32, y: i32, z: i32, b: Block) {
        self.set(x, y, z, BlockWithProperties::new(b, None));
    }

    fn facing(&mut self, x: i32, y: i32, z: i32, b: Block, facing: &str) {
        let props = fastnbt::nbt!({ "facing": facing });
        self.set(x, y, z, BlockWithProperties::new(b, Some(props)));
    }

    fn entity(&mut self, (x, y, z): (i32, i32, i32), b: BlockWithProperties, nbt: Nbt) {
        if !self.tile.contains(x, z) {
            return;
        }
        self.set(x, y, z, b.clone());
        self.editor
            .set_block_entity_compound_absolute(b, x, y, z, nbt);
    }

    /// A chest (wiki "Chest": block entity tag `LootTable`).
    fn chest(&mut self, at: (i32, i32, i32), facing: &str, table: &str) {
        let props = fastnbt::nbt!({ "facing": facing });
        let nbt = Nbt::from([
            ("id".to_string(), Value::String("minecraft:chest".into())),
            (
                "LootTable".to_string(),
                Value::String(format!("minecraft:chests/{table}")),
            ),
        ]);
        self.entity(at, BlockWithProperties::new(CHEST, Some(props)), nbt);
    }

    /// A spawner (wiki "Monster Spawner": block entity tag `SpawnData`).
    fn spawner(&mut self, at: (i32, i32, i32), mob: &str) {
        let data = fastnbt::nbt!({ "entity": { "id": format!("minecraft:{mob}") } });
        let nbt = Nbt::from([
            (
                "id".to_string(),
                Value::String("minecraft:mob_spawner".into()),
            ),
            ("SpawnData".to_string(), data),
        ]);
        self.entity(at, BlockWithProperties::new(SPAWNER, None), nbt);
    }

    /// Whether a cell holds nothing that would carry a block above it.
    fn passable(&self, x: i32, y: i32, z: i32) -> bool {
        self.get(x, y, z).is_none_or(|b| {
            let n = b.name();
            matches!(b, AIR | WATER | LAVA | COBWEB | RAIL | WALL_TORCH)
                || [
                    "air",
                    "vine",
                    "lichen",
                    "roots",
                    "spore",
                    "dripstone",
                    "amethyst_cluster",
                ]
                .iter()
                .any(|p| n.ends_with(p))
        })
    }
}

type Nbt = HashMap<String, Value>;

/// Horizontal steps and their names: north, east, south, west.
const DIRS: [(i32, i32, &str); 4] = [
    (0, -1, "north"),
    (1, 0, "east"),
    (0, 1, "south"),
    (-1, 0, "west"),
];

/// Lays the stronghold of `site` into the columns of `tile` and returns the box round it. It is kept
/// inside the target's region, the only one whose tiles are given the site, so no part is cut off.
fn stronghold(
    editor: &mut WorldEditor,
    water: &BigWaterField,
    dug: &dyn Fn(i32, i32) -> bool,
    site: &Site,
    seed: u64,
    world: Rect,
    tile: Rect,
) -> Option<Bbox> {
    let (x, z) = site.target;
    // Rooms lie within 112 blocks of the start (wiki "Stronghold").
    let half = |v: i32, lo: i32, hi: i32| {
        let region = (v >> 9) << 9;
        120.min(v - region.max(lo)).min((region + 511).min(hi) - v)
    };
    let (rx, rz) = (
        half(x, world.min_x, world.max_x),
        half(z, world.min_z, world.max_z),
    );
    if rx < 0 || rz < 0 {
        return None;
    }
    let surface = |editor: &WorldEditor, x: i32, z: i32| {
        editor
            .terrain_level(x, z)
            .unwrap_or_else(|| editor.get_ground_level(x, z))
    };
    let allowed = Bbox {
        x0: x - rx,
        x1: x + rx,
        z0: z - rz,
        z1: z + rz,
        y0: terrain_floor_y() + 5,
        y1: (surface(editor, x, z) - ROOF).min(super::vy(32)),
    };
    let free = |b: &Bbox| {
        (b.x0 - 1..=b.x1 + 1).all(|x| {
            (b.z0 - 1..=b.z1 + 1).all(|z| {
                b.y1 + ROOF <= surface(editor, x, z)
                    && water.depth_at(x, z) == 0
                    && !dug(x, z)
                    && (site.lowest)(x, z).is_none_or(|low| b.y1 < low.saturating_sub(2))
            })
        })
    };
    let plan = stronghold_plain::plan_where(seed ^ 0x5_7084_601D, allowed, &free)?;
    stronghold_plain::write(
        editor,
        &plan,
        (tile.min_x, tile.max_x, tile.min_z, tile.max_z),
    );
    Some(plan.bb)
}

#[allow(clippy::too_many_arguments)]
pub fn place_tile(
    editor: &mut WorldEditor,
    args: &Args,
    rates: Rates,
    water: &BigWaterField,
    dug: &dyn Fn(i32, i32) -> bool,
    site: Option<&Site>,
    min_x: i32,
    max_x: i32,
    min_z: i32,
    max_z: i32,
) -> Counts {
    let tile = Rect {
        min_x,
        max_x,
        min_z,
        max_z,
    };
    let (mine_rate, room_rate) = (rates.get(MINESHAFT), rates.get(DUNGEON));
    let trial_rate = rates.get(TRIAL_CHAMBER);
    if mine_rate == 0 && room_rate == 0 && trial_rate == 0 && site.is_none() {
        return Counts::default();
    }
    super::set_datum_y(args.cave_datum_y.or(super::piece_datum()));
    let seed = crate::deterministic_rng::seeded(super::seed(args) as u64);
    let world = editor.geo_extent().map_or(Rect::EVERYWHERE, |e| Rect {
        min_x: e[0],
        min_z: e[1],
        max_x: e[2],
        max_z: e[3],
    });

    // The stronghold first: the other structures keep off its columns.
    let held = site.and_then(|s| stronghold(editor, water, dug, s, seed, world, tile));
    let dug = |x: i32, z: i32| {
        dug(x, z)
            || held
                .as_ref()
                .is_some_and(|b| (b.x0..=b.x1).contains(&x) && (b.z0..=b.z1).contains(&z))
    };
    let dug: &dyn Fn(i32, i32) -> bool = &dug;

    // Read once per run; without the files there are no chambers.
    let data = (trial_rate > 0)
        .then(|| trial::data(args.structure_data.as_deref()?))
        .flatten();

    let (chambers, mines, rooms) = {
        let surface = |x: i32, z: i32| {
            editor
                .terrain_level(x, z)
                .unwrap_or_else(|| editor.get_ground_level(x, z))
        };
        let wet = |x: i32, z: i32| water.depth_at(x, z) > 0;
        let plan = Plan {
            seed,
            floor: terrain_floor_y(),
            world,
            surface: &surface,
            wet: &wet,
            dug,
        };
        let kept = |rect: &Rect| {
            data.as_ref()
                .map_or_else(Vec::new, |d| trial::kept(&plan, d, rect, trial_rate))
        };
        let chambers = data
            .as_ref()
            .map_or_else(Vec::new, |d| trial::plan(&plan, d, &tile, trial_rate));
        let mines = mineshaft::plan(&plan, &tile, mine_rate, &kept);
        // Monster rooms open onto caves; without caves there are none.
        let rooms = if room_rate > 0 && args.caves {
            let gen = CaveGen::new(super::seed(args));
            let shape = CaveShape::new(&gen, super::seed(args), Rect::EVERYWHERE, tile, surface);
            let cave = |x: i32, y: i32, z: i32| shape.is_cave(x, y, z);
            dungeon::plan(
                &plan,
                &tile,
                room_rate,
                &cave,
                &mines,
                &kept(&tile.grow(48)),
            )
        } else {
            Vec::new()
        };
        (chambers, mines, rooms)
    };

    let mut out = Out { editor, tile };
    let mut counts = Counts::default();
    if let Some(bb) = held.filter(|bb| bb.reaches(&tile)) {
        counts.boxes.push(bb);
        counts.records.push(Record {
            kind: crate::vanilla::STRONGHOLD,
            id: "stronghold",
            bb,
        });
    }
    if let Some(data) = &data {
        for chamber in &chambers {
            trial::build(&mut out, data, chamber);
        }
    }
    mineshaft::build(&mut out, &mines);
    for room in &rooms {
        dungeon::build(&mut out, room);
    }
    mineshaft::pillars(&mut out, &mines);

    let shafts = mines.iter().map(|m| {
        // Pillars under bridges may reach the bedrock.
        let mut bb = m.bounds();
        bb.y0 = terrain_floor_y() + 1;
        (MINESHAFT, "mineshaft", bb)
    });
    let found = shafts.chain(
        chambers
            .iter()
            .map(|c| (TRIAL_CHAMBER, "trial_chambers", c.bb)),
    );
    for (kind, id, bb) in found.filter(|(_, _, bb)| bb.reaches(&tile)) {
        counts.boxes.push(bb);
        counts.records.push(Record { kind, id, bb });
    }
    // A monster room is no structure to the game (wiki "Monster Room": a feature), so it gets no
    // record; its box still keeps surface structures away.
    counts.boxes.extend(rooms.iter().map(|r| r.bb));
    counts
}
