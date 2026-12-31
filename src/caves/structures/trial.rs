//! Trial chambers: the game's own rooms from the user's files, joined by `jigsaw.rs`.
//!
//! - `worldgen/structure/trial_chambers.json`: start pool, size, start height, pool aliases.
//! - `worldgen/structure_set/trial_chambers.json`: one per square of `spacing` chunks, at least
//!   `separation` chunks apart (minecraft.wiki "Structure set").
//! - `worldgen/template_pool/` and `structure/trial_chambers/`: the rooms, with their spawners,
//!   vaults, chests and pots as the files hold them.
//! - Caves and water around a room are filled with rock (the file's `terrain_adaptation`
//!   "encapsulate"; how is our own).
//!
//! Own choices: a chamber stays within 95 blocks of its start (half the separation, so two never
//! meet; the file allows 116) and under Y 8 of the cave datum; a piece that would break a placement
//! rule is not taken; with fewer than `LEAST` pieces nothing is built.

use super::jigsaw::{self, Connector, Library, Placed, Pool, Rules, Shape};
use super::{Bbox, Out, Plan, ROOF};
use crate::block_definitions::*;
use crate::caves::shape::Rect;
use crate::caves::vy;
use crate::structures_nbt::{self as nbt, Template};
use fastnbt::Value;
use rand::RngExt;
use serde_json::Value as Json;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

const SALT: u64 = 0x5452_4941;
const REACH: i32 = 95;
const LEAST: usize = 6;

/// Everything the chambers are made from.
pub(super) struct Data {
    pools: HashMap<String, Pool>,
    shapes: HashMap<String, Shape>,
    templates: HashMap<String, Arc<Template>>,
    /// By the pool's own JSON for them.
    processors: HashMap<String, Vec<nbt::Processor>>,
    start_pool: String,
    depth: u32,
    /// Lowest and highest start, in vanilla Y.
    start: (i32, i32),
    aliases: Json,
    spacing: i32,
    separation: i32,
}

impl Library for Data {
    fn pool(&self, id: &str) -> Option<&Pool> {
        self.pools.get(id)
    }
    fn shape(&self, template: &str) -> Option<&Shape> {
        self.shapes.get(template)
    }
}

fn json(dir: &Path, path: &str) -> Result<Json, String> {
    let file = dir.join("data/minecraft/worldgen").join(path);
    crate::vanilla::read_json(&file).ok_or_else(|| format!("cannot read {}", file.display()))
}

fn full(id: &str) -> String {
    if id.contains(':') {
        id.to_string()
    } else {
        format!("minecraft:{id}")
    }
}

/// The connectors of a template (wiki "Jigsaw Block").
fn shape(t: &Template) -> Shape {
    let palette = t.palettes.first();
    let connectors = t.blocks.iter().filter_map(|b| {
        let state = palette?.get(b.state)?;
        if state.name != "jigsaw" {
            return None;
        }
        let (front, top) = state.props.get("orientation")?.split_once('_')?;
        let data = b.nbt.as_ref()?;
        let text = |k: &str| match data.get(k) {
            Some(Value::String(s)) => s.clone(),
            _ => "minecraft:empty".to_string(),
        };
        let int = |k: &str| match data.get(k) {
            Some(Value::Int(n)) => *n,
            _ => 0,
        };
        Some(Connector {
            pos: b.pos,
            front: jigsaw::face(front)?,
            top: jigsaw::face(top)?,
            name: full(&text("name")),
            target: full(&text("target")),
            pool: full(&text("pool")),
            aligned: text("joint") == "aligned",
            select: int("selection_priority"),
            place: int("placement_priority"),
        })
    });
    Shape {
        size: t.size,
        connectors: connectors.collect(),
    }
}

/// Every alias target named anywhere in the list.
fn targets(v: &Json, out: &mut Vec<String>) {
    match v {
        Json::Array(a) => a.iter().for_each(|v| targets(v, out)),
        Json::Object(o) => o.iter().for_each(|(k, v)| match v.as_str() {
            Some(s) if k == "target" || k == "data" => out.push(full(s)),
            _ => targets(v, out),
        }),
        _ => {}
    }
}

fn load(dir: &Path) -> Result<Data, String> {
    let structure = json(dir, "structure/trial_chambers.json")?;
    let set = json(dir, "structure_set/trial_chambers.json")?;
    let number = |v: &Json, or: i64| v.as_i64().unwrap_or(or) as i32;
    let height = &structure["start_height"];
    let mut data = Data {
        pools: HashMap::new(),
        shapes: HashMap::new(),
        templates: HashMap::new(),
        processors: HashMap::new(),
        start_pool: full(structure["start_pool"].as_str().ok_or("no start pool")?),
        depth: number(&structure["size"], 20) as u32,
        start: (
            number(&height["min_inclusive"]["absolute"], -40),
            number(&height["max_inclusive"]["absolute"], -20),
        ),
        aliases: structure["pool_aliases"].clone(),
        spacing: number(&set["placement"]["spacing"], 34).max(2),
        separation: number(&set["placement"]["separation"], 12),
    };
    let mut todo = vec![data.start_pool.clone()];
    targets(&data.aliases, &mut todo);
    while let Some(id) = todo.pop() {
        if data.pools.contains_key(&id) {
            continue;
        }
        let Some(path) = id.strip_prefix("minecraft:") else {
            continue;
        };
        // Aliased names have no file of their own.
        let Ok(file) = json(dir, &format!("template_pool/{path}.json")) else {
            continue;
        };
        let pool = Pool::parse(&file).ok_or_else(|| format!("{id}: not a template pool"))?;
        todo.push(pool.fallback.clone());
        for (element, _) in &pool.elements {
            let Some(location) = &element.location else {
                continue;
            };
            let key = element.processors.to_string();
            if let std::collections::hash_map::Entry::Vacant(e) = data.processors.entry(key) {
                e.insert(nbt::processors(dir, &element.processors)?);
            }
            if !data.templates.contains_key(location) {
                let template = nbt::load(dir, location)?;
                let shape = shape(&template);
                todo.extend(shape.connectors.iter().map(|c| c.pool.clone()));
                data.shapes.insert(location.clone(), shape);
                data.templates.insert(location.clone(), template);
            }
        }
        data.pools.insert(id, pool);
    }
    Ok(data)
}

type Loaded = Mutex<HashMap<PathBuf, Option<Arc<Data>>>>;

/// The data `--structure-data` names, read once; a failure is told once.
pub(super) fn data(given: &Path) -> Option<Arc<Data>> {
    static LOADED: OnceLock<Loaded> = OnceLock::new();
    let mut loaded = LOADED.get_or_init(Default::default).lock().ok()?;
    loaded
        .entry(given.to_path_buf())
        .or_insert_with(|| {
            let dir = crate::vanilla::files::resolve(given)?;
            load(&dir)
                .map(Arc::new)
                .map_err(|e| crate::progress::warn(&format!("No trial chambers: {e}")))
                .ok()
        })
        .clone()
}

/// Where the chambers of one square would start, and the box they keep: nothing of the world is
/// asked, so everyone agrees on it.
fn site(
    plan: &Plan,
    data: &Data,
    (cx, cz): (i32, i32),
    (spacing, rate): (i32, u16),
) -> Option<([i32; 3], Bbox)> {
    let mut rng = plan.rng(SALT, cx, cz);
    if !rng.random_bool(f64::from(rate.min(100)) / 100.0) {
        return None;
    }
    let free = (spacing - data.separation).max(1);
    let x = (cx * spacing + rng.random_range(0..free)) * 16;
    let z = (cz * spacing + rng.random_range(0..free)) * 16;
    let y = vy(rng.random_range(data.start.0..=data.start.1.max(data.start.0)));
    let kept = Bbox {
        x0: x - REACH,
        y0: plan.floor + 1,
        z0: z - REACH,
        x1: x + REACH,
        y1: vy(8),
        z1: z + REACH,
    };
    Some(([x, y, z], kept))
}

/// The sites whose kept box meets `rect`. Above 100% the squares shrink.
fn sites(plan: &Plan, data: &Data, rect: &Rect, rate: u16) -> Vec<([i32; 3], Bbox)> {
    let shrink = (f64::from(rate.max(100)) / 100.0).sqrt();
    let spacing = ((f64::from(data.spacing) / shrink).round() as i32).max(data.separation + 1);
    let t = rect.grow(REACH + 1);
    let square = spacing * 16;
    let mut out = Vec::new();
    for cx in t.min_x.div_euclid(square) - 1..=t.max_x.div_euclid(square) {
        for cz in t.min_z.div_euclid(square) - 1..=t.max_z.div_euclid(square) {
            out.extend(
                site(plan, data, (cx, cz), (spacing, rate)).filter(|(_, b)| b.reaches(rect)),
            );
        }
    }
    out
}

pub(super) fn kept(plan: &Plan, data: &Data, rect: &Rect, rate: u16) -> Vec<Bbox> {
    sites(plan, data, rect, rate)
        .into_iter()
        .map(|s| s.1)
        .collect()
}

pub(super) struct Chamber {
    pieces: Vec<Placed>,
    /// The pieces and the rock kept round them.
    pub bb: Bbox,
    seed: u64,
}

fn chamber(plan: &Plan, data: &Data, [x, y, z]: [i32; 3], outer: Bbox) -> Option<Chamber> {
    let mut rng = plan.rng(SALT + 1, x, z);
    let aliases = jigsaw::aliases(&data.aliases, &mut rng);
    // Under low ground the start comes down.
    let y = y.min((plan.surface)(x, z) - ROOF - 24);
    let allowed = |b: &Bbox| plan.sound(b);
    let rules = Rules {
        start_pool: &data.start_pool,
        depth: data.depth,
        outer,
        aliases: &aliases,
        allowed: &allowed,
    };
    let pieces = jigsaw::assemble(data, &rules, [x, y, z], &mut rng);
    if pieces.len() < LEAST {
        return None;
    }
    let mut bb = pieces
        .iter()
        .skip(1)
        .fold(pieces[0].bb, |b, p| b.join(&p.bb));
    bb = Bbox {
        x0: bb.x0 - 1,
        y0: bb.y0 - 1,
        z0: bb.z0 - 1,
        x1: bb.x1 + 1,
        y1: bb.y1 + 1,
        z1: bb.z1 + 1,
    };
    Some(Chamber {
        pieces,
        bb,
        seed: rng.random(),
    })
}

pub(super) fn plan(plan: &Plan, data: &Data, tile: &Rect, rate: u16) -> Vec<Chamber> {
    sites(plan, data, tile, rate)
        .into_iter()
        .filter_map(|(at, outer)| chamber(plan, data, at, outer))
        .filter(|c| c.bb.reaches(tile))
        .collect()
}

/// Rock into every cave or water cell in the one-block skin of the pieces.
fn encapsulate(out: &mut Out, chamber: &Chamber) {
    let inside = |x: i32, y: i32, z: i32| {
        chamber.pieces.iter().any(|p| {
            (p.bb.x0..=p.bb.x1).contains(&x)
                && (p.bb.y0..=p.bb.y1).contains(&y)
                && (p.bb.z0..=p.bb.z1).contains(&z)
        })
    };
    let t = out.tile;
    for b in chamber.pieces.iter().map(|p| p.bb) {
        for x in (b.x0 - 1).max(t.min_x)..=(b.x1 + 1).min(t.max_x) {
            for z in (b.z0 - 1).max(t.min_z)..=(b.z1 + 1).min(t.max_z) {
                for y in b.y0 - 1..=b.y1 + 1 {
                    let skin = x < b.x0 || x > b.x1 || y < b.y0 || y > b.y1 || z < b.z0 || z > b.z1;
                    let open = matches!(out.get(x, y, z), None | Some(AIR | WATER | LAVA));
                    if skin && open && !inside(x, y, z) {
                        out.put(x, y, z, if y < vy(0) { DEEPSLATE } else { STONE });
                    }
                }
            }
        }
    }
}

pub(super) fn build(out: &mut Out, data: &Data, chamber: &Chamber) {
    encapsulate(out, chamber);
    let t = out.tile;
    for piece in &chamber.pieces {
        let template = piece
            .element
            .location
            .as_ref()
            .and_then(|l| data.templates.get(l));
        let Some(template) = template else {
            continue;
        };
        let turn = nbt::Turn {
            rot: piece.turns,
            mirror: nbt::Mirror::None,
        };
        // The reader turns about the corner (0, 0, 0); ours is the turned box's low corner.
        let low = turn.bounds(template.size).0;
        let processors = data.processors.get(&piece.element.processors.to_string());
        let place = nbt::Place {
            at: [0, 1, 2].map(|i| piece.at[i] - low[i]),
            turn,
            palette: 0,
            seed: chamber.seed,
            processors: processors.map_or(&[], Vec::as_slice),
            clip: (t.min_x, t.max_x, t.min_z, t.max_z),
            water: None,
            loot: &[],
        };
        nbt::paste(out.editor, template, &place);
        // Air stays air when a neighbour tile's halo is merged.
        for block in &template.blocks {
            let [x, y, z] = place.world(block.pos);
            if t.contains(x, z) && out.get(x, y, z) == Some(AIR) {
                out.editor.clear_block_absolute(x, y, z);
            }
        }
    }
}
