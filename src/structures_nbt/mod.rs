//! Structure templates from the user's own game files: read, turn, mirror, process, paste.
//!
//! Sources: the file layout is minecraft.wiki "Structure file" (NBT structure); palette entries
//! written `id`/`properties` as well as `Name`/`Properties` are read as found in the files.
//! Processors, rule tests and position tests are minecraft.wiki "Processor list"; the JSON shapes
//! are those of `data/minecraft/worldgen/processor_list/`. Block tags are read from
//! `data/minecraft/tags/block/`. Mirroring and quarter turns are minecraft.wiki "Structure Block"
//! (mirror before rotation). Own design: all random draws are a hash of seed and position (so a
//! piece of an area draws the same as the whole), and `capped` picks its blocks by that hash.

use crate::block_definitions::{Block, BlockWithProperties, FIRST_DRAWN_ID};
use crate::world_editor::WorldEditor;
use fastnbt::Value;
use once_cell::sync::Lazy;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

type Json = serde_json::Value;
pub type Compound = HashMap<String, Value>;

/// A block by name with its states.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub name: String,
    pub props: BTreeMap<String, String>,
}

impl State {
    pub fn new(name: &str) -> State {
        State {
            name: bare(name).to_string(),
            props: BTreeMap::new(),
        }
    }

    pub fn with(mut self, key: &str, value: &str) -> State {
        self.props.insert(key.to_string(), value.to_string());
        self
    }

    /// `name` or `name[k=v,...]`.
    pub fn parse(s: &str) -> State {
        let (name, props) = s.split_once('[').unwrap_or((s, ""));
        let pairs = props.trim_end_matches(']').split(',');
        pairs
            .filter_map(|kv| kv.split_once('='))
            .fold(State::new(name), |s, (k, v)| s.with(k, v))
    }
}

pub fn bare(name: &str) -> &str {
    name.strip_prefix("minecraft:").unwrap_or(name)
}

/// The program's block for a name with states. Names outside the table are taken by name;
/// `None` for no block name at all.
pub fn block_with_props(state: &State) -> Option<BlockWithProperties> {
    static TABLE: Lazy<HashMap<String, Block>> = Lazy::new(|| {
        let mut table = HashMap::new();
        for block in (0..FIRST_DRAWN_ID).map(Block::from_raw_id) {
            if let Some(name) = block.try_name() {
                table.entry(name.to_string()).or_insert(block);
            }
        }
        table
    });
    let name = bare(&state.name);
    let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_';
    if name.is_empty() || !name.bytes().all(plain) {
        return None;
    }
    let (block, mut props) = match TABLE.get(name) {
        // Some ids bring states along; the given ones apply over them.
        Some(&block) => match block.properties() {
            Some(Value::Compound(c)) => (block, c),
            _ => (block, Compound::new()),
        },
        None => (Block::drawn(name)?, Compound::new()),
    };
    for (k, v) in &state.props {
        props.insert(k.clone(), Value::String(v.clone()));
    }
    let props = (!props.is_empty()).then_some(Value::Compound(props));
    Some(BlockWithProperties::new(block, props))
}

/// Writes a state at an absolute position, over whatever is there.
pub fn set_state(editor: &mut WorldEditor, state: &State, [x, y, z]: [i32; 3]) {
    // A plain air write would be filled again by a neighbouring tile's halo.
    if state.name == "air" {
        editor.clear_block_absolute(x, y, z);
    } else if let Some(b) = block_with_props(state) {
        editor.set_block_with_properties_absolute(b, x, y, z, None, Some(&[]));
    }
}

/// A deterministic draw for a position.
pub fn hash(seed: u64, [x, y, z]: [i32; 3], salt: u64) -> u64 {
    let mut h = seed ^ salt.wrapping_mul(0xD6E8_FEB8_6659_FD93);
    for v in [x, y, z] {
        // SplitMix64.
        h = h.wrapping_add(0x9E37_79B9_7F4A_7C15 ^ u64::from(v as u32));
        h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        h ^= h >> 31;
    }
    h
}

/// A draw from 0 to 1.
pub fn chance(seed: u64, at: [i32; 3], salt: u64) -> f64 {
    (hash(seed, at, salt) >> 11) as f64 / (1u64 << 53) as f64
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mirror {
    #[default]
    None,
    /// East and west change places.
    FrontBack,
    /// North and south change places.
    LeftRight,
}

/// Mirrored first, then turned `rot` quarter turns clockwise, about the template's corner (0,0,0).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Turn {
    pub rot: u8,
    pub mirror: Mirror,
}

impl Turn {
    /// Where a template position lands, relative to where (0,0,0) lands.
    pub fn pos(&self, [x, y, z]: [i32; 3]) -> [i32; 3] {
        let (x, z) = match self.mirror {
            Mirror::None => (x, z),
            Mirror::FrontBack => (-x, z),
            Mirror::LeftRight => (x, -z),
        };
        let (x, z) = match self.rot & 3 {
            0 => (x, z),
            1 => (-z, x),
            2 => (-x, -z),
            _ => (z, -x),
        };
        [x, y, z]
    }

    /// Lowest and highest turned position of a box of `size`, both inside.
    pub fn bounds(&self, [sx, sy, sz]: [i32; 3]) -> ([i32; 3], [i32; 3]) {
        let a = self.pos([0, 0, 0]);
        let b = self.pos([sx - 1, sy - 1, sz - 1]);
        (
            [a[0].min(b[0]), a[1].min(b[1]), a[2].min(b[2])],
            [a[0].max(b[0]), a[1].max(b[1]), a[2].max(b[2])],
        )
    }

    /// A direction name after this turn; other words stay.
    pub fn dir<'a>(&self, dir: &'a str) -> &'a str {
        const DIRS: [&str; 4] = ["north", "east", "south", "west"];
        let Some(mut i) = DIRS.iter().position(|d| *d == dir) else {
            return dir;
        };
        if (self.mirror == Mirror::FrontBack && i % 2 == 1)
            || (self.mirror == Mirror::LeftRight && i % 2 == 0)
        {
            i += 2;
        }
        DIRS[(i + usize::from(self.rot)) % 4]
    }

    /// The states of a block after this turn.
    pub fn state(&self, state: &State) -> State {
        if *self == Turn::default() {
            return state.clone();
        }
        let mirrored = self.mirror != Mirror::None;
        let mut props = BTreeMap::new();
        for (k, v) in &state.props {
            let value = match k.as_str() {
                "facing" => self.dir(v).to_string(),
                // Jigsaw blocks: `front_top`.
                "orientation" => v
                    .split('_')
                    .map(|d| self.dir(d))
                    .collect::<Vec<_>>()
                    .join("_"),
                "axis" if self.rot & 1 == 1 => match v.as_str() {
                    "x" => "z".to_string(),
                    "z" => "x".to_string(),
                    _ => v.clone(),
                },
                // Sixteenths of a turn, 0 is south.
                "rotation" => v.parse::<i32>().map_or_else(
                    |_| v.clone(),
                    |r| {
                        let r = match self.mirror {
                            Mirror::None => r,
                            Mirror::FrontBack => 16 - r,
                            Mirror::LeftRight => 24 - r,
                        };
                        ((r + 4 * i32::from(self.rot)) % 16).to_string()
                    },
                ),
                // Door hinges and the halves of a double chest.
                "hinge" | "type" if mirrored && v == "left" => "right".to_string(),
                "hinge" | "type" if mirrored && v == "right" => "left".to_string(),
                "shape" => self.shape(v, mirrored),
                _ => v.clone(),
            };
            props.insert(self.dir(k).to_string(), value);
        }
        State {
            name: state.name.clone(),
            props,
        }
    }

    /// Rail and stair shapes.
    fn shape(&self, v: &str, mirrored: bool) -> String {
        match v.split_once('_') {
            Some(("ascending", d)) => format!("ascending_{}", self.dir(d)),
            Some((side @ ("inner" | "outer"), lr)) => match (mirrored, lr) {
                (true, "left") => format!("{side}_right"),
                (true, "right") => format!("{side}_left"),
                _ => v.to_string(),
            },
            Some((a, b)) => {
                let (a, b) = (self.dir(a), self.dir(b));
                // Rail names put north or south first, and `east_west`.
                let swap = matches!(
                    (a, b),
                    ("south", "north") | ("west", "east") | ("east" | "west", "north" | "south")
                );
                if swap {
                    format!("{b}_{a}")
                } else {
                    format!("{a}_{b}")
                }
            }
            None => v.to_string(),
        }
    }
}

pub struct TemplateBlock {
    pub pos: [i32; 3],
    /// Index into a palette.
    pub state: usize,
    pub nbt: Option<Compound>,
}

pub struct Template {
    pub size: [i32; 3],
    /// One, or several a paste picks from (shipwrecks).
    pub palettes: Vec<Vec<State>>,
    pub blocks: Vec<TemplateBlock>,
    /// Position and data.
    pub entities: Vec<([f64; 3], Compound)>,
}

fn compound(v: &Value) -> Option<&Compound> {
    match v {
        Value::Compound(c) => Some(c),
        _ => None,
    }
}

fn list(v: Option<&Value>) -> &[Value] {
    match v {
        Some(Value::List(l)) => l,
        _ => &[],
    }
}

fn text(v: Option<&Value>) -> Option<&str> {
    match v {
        Some(Value::String(s)) => Some(s),
        _ => None,
    }
}

fn int(v: &Value) -> Option<i32> {
    match v {
        Value::Int(i) => Some(*i),
        Value::Short(i) => Some(i32::from(*i)),
        Value::Byte(i) => Some(i32::from(*i)),
        _ => None,
    }
}

fn triple(v: Option<&Value>) -> Option<[i32; 3]> {
    match list(v) {
        [a, b, c] => Some([int(a)?, int(b)?, int(c)?]),
        _ => None,
    }
}

/// Most blocks along one side; a structure block saves at most 48.
const MAX_SIDE: i32 = 128;

impl Template {
    /// A gzip NBT structure file.
    pub fn parse(bytes: &[u8]) -> Result<Template, String> {
        let mut raw = Vec::new();
        flate2::read::GzDecoder::new(bytes)
            .take(64 << 20)
            .read_to_end(&mut raw)
            .map_err(|e| format!("not a gzip file: {e}"))?;
        let root: Value = fastnbt::from_bytes(&raw).map_err(|e| format!("not NBT: {e}"))?;
        let root = compound(&root).ok_or("not a structure")?;
        let size = triple(root.get("size"))
            .filter(|s| s.iter().all(|n| (0..=MAX_SIDE).contains(n)))
            .ok_or("no usable size")?;
        let palette = |v: &Value| -> Vec<State> {
            list(Some(v))
                .iter()
                .map(|e| {
                    let e = compound(e);
                    let get = |a: &str, b: &str| e.and_then(|e| e.get(a).or_else(|| e.get(b)));
                    let mut s = State::new(text(get("Name", "id")).unwrap_or("air"));
                    if let Some(p) = get("Properties", "properties").and_then(compound) {
                        for (k, v) in p {
                            if let Some(v) = text(Some(v)) {
                                s = s.with(k, v);
                            }
                        }
                    }
                    s
                })
                .collect()
        };
        let palettes: Vec<Vec<State>> = match root.get("palettes") {
            Some(all) => list(Some(all)).iter().map(palette).collect(),
            None => root.get("palette").map(palette).into_iter().collect(),
        };
        let states = palettes.iter().map(Vec::len).min().unwrap_or(0);
        let mut blocks = Vec::new();
        for b in list(root.get("blocks")) {
            let b = compound(b).ok_or("a block is no compound")?;
            let pos = triple(b.get("pos")).ok_or("a block without position")?;
            let state = b
                .get("state")
                .and_then(int)
                .and_then(|s| usize::try_from(s).ok())
                .filter(|s| *s < states)
                .ok_or("a block without state")?;
            if (0..3).any(|i| pos[i] < 0 || pos[i] >= size[i]) {
                return Err("a block outside the size".to_string());
            }
            blocks.push(TemplateBlock {
                pos,
                state,
                nbt: b.get("nbt").and_then(compound).cloned(),
            });
        }
        let entities = list(root.get("entities"))
            .iter()
            .filter_map(|e| {
                let e = compound(e)?;
                let pos = match list(e.get("pos")) {
                    [Value::Double(x), Value::Double(y), Value::Double(z)] => [*x, *y, *z],
                    _ => return None,
                };
                Some((pos, compound(e.get("nbt")?)?.clone()))
            })
            .collect();
        Ok(Template {
            size,
            palettes,
            blocks,
            entities,
        })
    }
}

/// `data/<namespace>/<kind>/<path>.<ext>` under the data folder.
fn file_of(dir: &Path, id: &str, kind: &str, ext: &str) -> Result<PathBuf, String> {
    let (ns, path) = id.split_once(':').unwrap_or(("minecraft", id));
    if ns.contains(['/', '.']) || path.contains("..") || path.starts_with('/') {
        return Err(format!("'{id}': not a resource name"));
    }
    Ok(dir
        .join("data")
        .join(ns)
        .join(kind)
        .join(format!("{path}.{ext}")))
}

fn read_bytes(file: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))
}

type Cache = Mutex<HashMap<PathBuf, Arc<Template>>>;

/// The template `id` ("igloo/top") of the data folder, read once.
pub fn load(dir: &Path, id: &str) -> Result<Arc<Template>, String> {
    static CACHE: Lazy<Cache> = Lazy::new(Default::default);
    let file = file_of(dir, id, "structure", "nbt")?;
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(t) = cache.get(&file) {
        return Ok(t.clone());
    }
    let t = Template::parse(&read_bytes(&file)?).map_err(|e| format!("{}: {e}", file.display()))?;
    let t = Arc::new(t);
    cache.insert(file, t.clone());
    Ok(t)
}

/// The blocks of a block tag; tags it names are followed. Empty when the file is missing.
pub fn block_tag(dir: &Path, id: &str) -> HashSet<String> {
    fn add(dir: &Path, id: &str, depth: u8, out: &mut HashSet<String>) {
        let Ok(file) = file_of(dir, id.trim_start_matches('#'), "tags/block", "json") else {
            return;
        };
        let Some(json) = crate::vanilla::read_json(&file) else {
            return;
        };
        for v in json["values"].as_array().into_iter().flatten() {
            let Some(name) = v.as_str().or_else(|| v["id"].as_str()) else {
                continue;
            };
            if !name.starts_with('#') {
                out.insert(bare(name).to_string());
            } else if depth < 8 {
                add(dir, name, depth + 1, out);
            }
        }
    }
    let mut out = HashSet::new();
    add(dir, id, 0, &mut out);
    out
}

pub enum RuleTest {
    Always,
    /// A block of the set, with a probability.
    Blocks(HashSet<String>, f64),
    /// A block with these states, with a probability.
    State(State, f64),
}

impl RuleTest {
    /// Whether the block passes, the probability aside.
    fn fits(&self, state: &State) -> bool {
        match self {
            RuleTest::Always => true,
            RuleTest::Blocks(names, _) => names.contains(&state.name),
            RuleTest::State(want, _) => {
                want.name == state.name
                    && want
                        .props
                        .iter()
                        .all(|(k, v)| state.props.get(k) == Some(v))
            }
        }
    }

    fn matches(&self, state: &State, draw: f64) -> bool {
        self.fits(state)
            && match self {
                RuleTest::Always => true,
                RuleTest::Blocks(_, p) | RuleTest::State(_, p) => draw < *p,
            }
    }
}

/// Passes with `min` up to `min_dist` from the start, `max` from `max_dist`, between linearly.
/// `axis` is `None` for the Manhattan distance.
pub struct Distance {
    axis: Option<usize>,
    min: f64,
    max: f64,
    min_dist: f64,
    max_dist: f64,
}

impl Distance {
    fn passes(&self, rel: [i32; 3], draw: f64) -> bool {
        let d = match self.axis {
            Some(a) => rel[a].abs(),
            None => rel.iter().map(|v| v.abs()).sum(),
        };
        let t = (f64::from(d) - self.min_dist) / (self.max_dist - self.min_dist).max(1.0);
        draw < self.min + t.clamp(0.0, 1.0) * (self.max - self.min)
    }
}

/// What a rule does to the block entity.
pub enum Modifier {
    Keep,
    Loot(String),
    Merge(Compound),
    Clear,
}

pub struct Rule {
    pub input: RuleTest,
    pub location: RuleTest,
    pub position: Option<Distance>,
    pub output: State,
    pub modifier: Modifier,
}

pub enum Processor {
    /// The first rule that matches a block applies.
    Rule(Vec<Rule>),
    /// Each block (of the set, when given) stays with probability `integrity`.
    Rot {
        integrity: f64,
        blocks: Option<HashSet<String>>,
    },
    /// Mossiness from 0 to 1.
    Age(f64),
    /// Template blocks that are not placed.
    Ignore(HashSet<String>),
    /// World blocks the template leaves alone.
    Protect(HashSet<String>),
    /// Another processor, on at most this many blocks.
    Capped(usize, Box<Processor>),
}

fn state_of(v: &Json) -> State {
    if let Some(s) = v.as_str() {
        return State::parse(s);
    }
    let get = |a: &str, b: &str| v.get(a).or_else(|| v.get(b));
    let mut s = State::new(get("Name", "id").and_then(Json::as_str).unwrap_or("air"));
    if let Some(p) = get("Properties", "properties").and_then(Json::as_object) {
        for (k, v) in p {
            if let Some(v) = v.as_str() {
                s = s.with(k, v);
            }
        }
    }
    s
}

/// A block id, a `#tag`, or a list of them.
fn block_set(dir: &Path, v: &Json) -> HashSet<String> {
    match v {
        Json::String(s) if s.starts_with('#') => block_tag(dir, s),
        Json::String(s) => HashSet::from([bare(s).to_string()]),
        Json::Array(a) => a.iter().flat_map(|v| block_set(dir, v)).collect(),
        Json::Object(_) => HashSet::from([state_of(v).name]),
        _ => HashSet::new(),
    }
}

fn kind<'a>(v: &'a Json, key: &str) -> &'a str {
    bare(v[key].as_str().unwrap_or(""))
}

fn rule_test(dir: &Path, v: &Json) -> RuleTest {
    let p = v["probability"].as_f64().unwrap_or(1.0);
    match kind(v, "predicate_type") {
        "block_match" | "random_block_match" => RuleTest::Blocks(block_set(dir, &v["block"]), p),
        "blockstate_match" | "random_blockstate_match" => {
            RuleTest::State(state_of(&v["block_state"]), p)
        }
        "tag_match" => RuleTest::Blocks(block_tag(dir, v["tag"].as_str().unwrap_or("")), p),
        "always_true" | "" => RuleTest::Always,
        // An unknown test never matches.
        _ => RuleTest::Blocks(HashSet::new(), 0.0),
    }
}

fn distance(v: &Json) -> Option<Distance> {
    let axis = match kind(v, "predicate_type") {
        "linear_pos" => None,
        "axis_aligned_linear_pos" => Some(match v["axis"].as_str() {
            Some("x") => 0,
            Some("z") => 2,
            _ => 1,
        }),
        _ => return None,
    };
    let f = |k: &str| v[k].as_f64().unwrap_or(0.0);
    Some(Distance {
        axis,
        min: f("min_chance"),
        max: f("max_chance"),
        min_dist: f("min_dist"),
        max_dist: f("max_dist"),
    })
}

fn nbt_of(v: &Json) -> Value {
    match v {
        Json::Null => Value::Byte(0),
        Json::Bool(b) => Value::Byte(i8::from(*b)),
        Json::Number(n) => match n.as_i64() {
            Some(i) => i32::try_from(i).map_or(Value::Long(i), Value::Int),
            None => Value::Double(n.as_f64().unwrap_or(0.0)),
        },
        Json::String(s) => Value::String(s.clone()),
        Json::Array(a) => Value::List(a.iter().map(nbt_of).collect()),
        Json::Object(o) => Value::Compound(o.iter().map(|(k, v)| (k.clone(), nbt_of(v))).collect()),
    }
}

fn rule(dir: &Path, r: &Json) -> Rule {
    let m = &r["block_entity_modifier"];
    let modifier = match kind(m, "type") {
        "append_loot" => Modifier::Loot(m["loot_table"].as_str().unwrap_or("").to_string()),
        "append_static" => match nbt_of(&m["data"]) {
            Value::Compound(c) => Modifier::Merge(c),
            _ => Modifier::Keep,
        },
        "clear" => Modifier::Clear,
        _ => Modifier::Keep,
    };
    Rule {
        input: rule_test(dir, &r["input_predicate"]),
        location: rule_test(dir, &r["location_predicate"]),
        position: distance(&r["position_predicate"]),
        output: state_of(&r["output_state"]),
        modifier,
    }
}

fn processor(dir: &Path, v: &Json) -> Option<Processor> {
    Some(match kind(v, "processor_type") {
        "rule" => {
            let rules = v["rules"].as_array().into_iter().flatten();
            Processor::Rule(rules.map(|r| rule(dir, r)).collect())
        }
        "block_rot" => Processor::Rot {
            integrity: v["integrity"].as_f64().unwrap_or(1.0),
            blocks: v.get("rottable_blocks").map(|b| block_set(dir, b)),
        },
        "block_age" => Processor::Age(v["mossiness"].as_f64().unwrap_or(0.0).clamp(0.0, 1.0)),
        "block_ignore" => Processor::Ignore(block_set(dir, &v["blocks"])),
        "protected_blocks" => Processor::Protect(block_set(dir, &v["value"])),
        "capped" => Processor::Capped(
            v["limit"]
                .as_u64()
                .or_else(|| v["value"].as_u64())
                .unwrap_or(1) as usize,
            Box::new(processor(dir, &v["delegate"])?),
        ),
        // Jigsaw blocks are always replaced; the others change nothing we place.
        _ => return None,
    })
}

/// Processors as a template pool gives them: a list id, a list, or `{"processors": [...]}`.
pub fn processors(dir: &Path, v: &Json) -> Result<Vec<Processor>, String> {
    if let Some(id) = v.as_str() {
        let file = file_of(dir, id, "worldgen/processor_list", "json")?;
        let json: Json = serde_json::from_slice(&read_bytes(&file)?)
            .map_err(|e| format!("{}: {e}", file.display()))?;
        return processors(dir, &json);
    }
    let all = v.as_array().or_else(|| v["processors"].as_array());
    Ok(all
        .into_iter()
        .flatten()
        .filter_map(|p| processor(dir, p))
        .collect())
}

pub struct Place<'a> {
    /// Where the template's (0,0,0) lands.
    pub at: [i32; 3],
    pub turn: Turn,
    pub palette: usize,
    pub seed: u64,
    pub processors: &'a [Processor],
    /// min_x, max_x, min_z, max_z, inclusive: nothing is written outside.
    pub clip: (i32, i32, i32, i32),
    /// Water stands up to this height: the template's air below it is water, its blocks wet.
    pub water: Option<i32>,
    /// Marker names that mean a chest, with its loot table. The chest under the marker gets the
    /// table; without one a chest is put where the marker is.
    pub loot: &'a [(&'a str, &'a str)],
}

impl Place<'_> {
    pub fn inside(&self, [x, _, z]: [i32; 3]) -> bool {
        let (x0, x1, z0, z1) = self.clip;
        (x0..=x1).contains(&x) && (z0..=z1).contains(&z)
    }

    /// Where a template position lands.
    pub fn world(&self, pos: [i32; 3]) -> [i32; 3] {
        let p = self.turn.pos(pos);
        [self.at[0] + p[0], self.at[1] + p[1], self.at[2] + p[2]]
    }
}

/// A structure block in data mode, at its place in the world.
pub struct Marker {
    pub pos: [i32; 3],
    pub name: String,
}

fn world_state(editor: &WorldEditor, [x, y, z]: [i32; 3]) -> State {
    let block = editor.get_block_absolute(x, y, z);
    let mut s = State::new(block.as_ref().and_then(Block::try_name).unwrap_or("air"));
    if let Some(Value::Compound(c)) = editor.block_properties_absolute(x, y, z) {
        for (k, v) in &c {
            if let Some(v) = text(Some(v)) {
                s = s.with(k, v);
            }
        }
    }
    s
}

/// minecraft.wiki "Processor list", block_age. Which variant, and keeping the states of a
/// stair that stays a stair, are our own choices.
fn aged(state: &State, mossiness: f64, seed: u64, at: [i32; 3]) -> Option<State> {
    let name = state.name.as_str();
    let draw = chance(seed, at, 11);
    let mossy = chance(seed, at, 12) < mossiness;
    let second = hash(seed, at, 13) & 1 == 1;
    let keep = |n: &str| State {
        name: n.to_string(),
        props: state.props.clone(),
    };
    let stair = |n: &str| {
        let h = hash(seed, at, 14);
        State::new(n)
            .with(
                "facing",
                ["north", "east", "south", "west"][(h % 4) as usize],
            )
            .with("half", if h & 4 == 0 { "bottom" } else { "top" })
    };
    if name == "obsidian" {
        return (draw < 0.15).then(|| State::new("crying_obsidian"));
    }
    // "Ruined Portal" names chiseled stone bricks too.
    if matches!(
        name,
        "stone" | "stone_bricks" | "cracked_stone_bricks" | "chiseled_stone_bricks"
    ) {
        return (draw < 0.5).then(|| match (mossy, second) {
            (false, false) => State::new("cracked_stone_bricks"),
            (false, true) => stair("stone_brick_stairs"),
            (true, false) => State::new("mossy_stone_bricks"),
            (true, true) => stair("mossy_stone_brick_stairs"),
        });
    }
    if name.ends_with("_stairs") {
        return (draw < 0.5).then(|| match (mossy, second) {
            (false, false) => State::new("stone_slab"),
            (false, true) => State::new("stone_brick_slab"),
            (true, false) => keep("mossy_stone_brick_stairs"),
            (true, true) => State::new("mossy_stone_brick_slab"),
        });
    }
    if mossy && name.ends_with("_slab") {
        return Some(keep("mossy_stone_brick_slab"));
    }
    (mossy && name.ends_with("_wall")).then(|| keep("mossy_stone_brick_wall"))
}

struct Cell {
    state: State,
    nbt: Option<Compound>,
}

/// One processor on one block; false drops the block (the world's stays).
fn apply(
    editor: &WorldEditor,
    place: &Place,
    processor: &Processor,
    salt: u64,
    pos: [i32; 3],
    cell: &mut Cell,
) -> bool {
    let at = place.world(pos);
    match processor {
        Processor::Rule(rules) => {
            let here = world_state(editor, at);
            for (i, r) in rules.iter().enumerate() {
                let salt = salt + 16 * i as u64;
                let draw = |n: u64| chance(place.seed, at, salt + n);
                let near = |d: &Distance| d.passes(place.turn.pos(pos), draw(2));
                if !(r.input.matches(&cell.state, draw(0))
                    && r.location.matches(&here, draw(1))
                    && r.position.as_ref().is_none_or(near))
                {
                    continue;
                }
                cell.state = r.output.clone();
                match &r.modifier {
                    Modifier::Keep => {}
                    Modifier::Clear => cell.nbt = None,
                    Modifier::Merge(c) => {
                        cell.nbt.get_or_insert_with(Compound::new).extend(c.clone())
                    }
                    Modifier::Loot(table) => {
                        let nbt = cell.nbt.get_or_insert_with(Compound::new);
                        nbt.insert("LootTable".into(), Value::String(table.clone()));
                        seeded(nbt, place.seed, at);
                    }
                }
                break;
            }
        }
        Processor::Rot { integrity, blocks } => {
            if blocks.as_ref().is_none_or(|b| b.contains(&cell.state.name))
                && chance(place.seed, at, salt) >= *integrity
            {
                return false;
            }
        }
        Processor::Age(mossiness) => {
            if let Some(s) = aged(&cell.state, *mossiness, place.seed, at) {
                cell.state = s;
            }
        }
        Processor::Ignore(blocks) => return !blocks.contains(&cell.state.name),
        Processor::Protect(blocks) => return !blocks.contains(&world_state(editor, at).name),
        // Picked over the whole template in `paste`.
        Processor::Capped(..) => {}
    }
    true
}

/// The template positions a capped processor acts on: of those its test takes, the `limit`
/// with the lowest draws, whatever the clip.
fn capped_choice(
    template: &Template,
    place: &Place,
    palette: &[State],
    limit: usize,
    delegate: &Processor,
) -> HashSet<[i32; 3]> {
    let takes = |s: &State| match delegate {
        Processor::Rule(rules) => rules.iter().any(|r| r.input.fits(s)),
        _ => true,
    };
    let mut all: Vec<(u64, [i32; 3])> = template
        .blocks
        .iter()
        .filter(|b| takes(&palette[b.state]))
        .map(|b| (hash(place.seed, place.world(b.pos), 7), b.pos))
        .collect();
    all.sort_unstable();
    all.into_iter().take(limit).map(|(_, p)| p).collect()
}

/// A loot table without a seed gets one by position.
pub fn seeded(nbt: &mut Compound, seed: u64, at: [i32; 3]) {
    if nbt.contains_key("LootTable") {
        nbt.entry("LootTableSeed".into())
            .or_insert_with(|| Value::Long(hash(seed, at, 5) as i64));
    }
}

fn metadata(block: &TemplateBlock) -> Option<&str> {
    block.nbt.as_ref().and_then(|n| text(n.get("metadata")))
}

/// Which template positions hold a loot chest, by the markers `place.loot` names.
fn loot_chests<'a>(
    template: &Template,
    place: &Place<'a>,
    palette: &[State],
) -> HashMap<[i32; 3], &'a str> {
    let chests: HashSet<[i32; 3]> = template
        .blocks
        .iter()
        .filter(|b| palette[b.state].name == "chest")
        .map(|b| b.pos)
        .collect();
    template
        .blocks
        .iter()
        .filter(|b| palette[b.state].name == "structure_block")
        .filter_map(|b| {
            let table = place.loot.iter().find(|l| Some(l.0) == metadata(b))?.1;
            let below = [b.pos[0], b.pos[1] - 1, b.pos[2]];
            Some((
                if chests.contains(&below) {
                    below
                } else {
                    b.pos
                },
                table,
            ))
        })
        .collect()
}

/// Puts the template into the world and returns its other data markers inside the clip.
pub fn paste(editor: &mut WorldEditor, template: &Template, place: &Place) -> Vec<Marker> {
    let mut markers = Vec::new();
    let Some(palette) = template
        .palettes
        .get(place.palette % template.palettes.len().max(1))
    else {
        return markers;
    };
    let capped: Vec<Option<HashSet<[i32; 3]>>> = place
        .processors
        .iter()
        .map(|p| match p {
            Processor::Capped(n, d) => Some(capped_choice(template, place, palette, *n, d)),
            _ => None,
        })
        .collect();
    let chests = loot_chests(template, place, palette);
    for block in &template.blocks {
        let at = place.world(block.pos);
        if !place.inside(at) {
            continue;
        }
        let mut cell = Cell {
            state: palette[block.state].clone(),
            nbt: block.nbt.clone(),
        };
        if let Some(table) = chests.get(&block.pos) {
            if cell.state.name != "chest" {
                cell.state = State::new("chest").with("waterlogged", "false");
            }
            let id = |v: &str| Value::String(v.to_string());
            cell.nbt = Some(Compound::from([
                ("id".to_string(), id("minecraft:chest")),
                ("LootTable".to_string(), id(table)),
            ]));
        }
        match cell.state.name.as_str() {
            "structure_void" => continue,
            "structure_block" => {
                if let Some(name) =
                    metadata(block).filter(|n| !place.loot.iter().any(|l| l.0 == *n))
                {
                    markers.push(Marker {
                        pos: at,
                        name: name.to_string(),
                    });
                }
                continue;
            }
            "jigsaw" => {
                let last = cell.nbt.as_ref().and_then(|n| text(n.get("final_state")));
                cell.state = State::parse(last.unwrap_or("air"));
                cell.nbt = None;
                if cell.state.name == "structure_void" {
                    continue;
                }
            }
            _ => {}
        }
        let kept = place.processors.iter().enumerate().all(|(i, p)| {
            let salt = 1000 * (i as u64 + 1);
            match (p, &capped[i]) {
                (Processor::Capped(_, delegate), Some(chosen)) => {
                    !chosen.contains(&block.pos)
                        || apply(editor, place, delegate, salt, block.pos, &mut cell)
                }
                _ => apply(editor, place, p, salt, block.pos, &mut cell),
            }
        });
        if !kept {
            continue;
        }
        let mut state = place.turn.state(&cell.state);
        if place.water.is_some_and(|w| at[1] <= w) {
            if matches!(state.name.as_str(), "air" | "cave_air") {
                state = State::new("water");
            } else if let Some(v) = state.props.get_mut("waterlogged") {
                *v = "true".to_string();
            }
        }
        set_state(editor, &state, at);
        if let (Some(mut nbt), Some(b)) = (cell.nbt, block_with_props(&state)) {
            if nbt.contains_key("id") {
                seeded(&mut nbt, place.seed, at);
                editor.set_block_entity_compound_absolute(b, at[0], at[1], at[2], nbt);
            }
        }
    }
    for (pos, nbt) in &template.entities {
        let base = place.world([pos[0], pos[1], pos[2]].map(|v| v.floor() as i32));
        if !place.inside(base) {
            continue;
        }
        let Some(id) = text(nbt.get("id")) else {
            continue;
        };
        let mut extra = nbt.clone();
        for k in ["id", "Pos", "UUID"] {
            extra.remove(k);
        }
        editor.add_living_exact(
            id,
            [
                f64::from(base[0]) + 0.5,
                f64::from(base[1]),
                f64::from(base[2]) + 0.5,
            ],
            hash(place.seed, base, 6) as i64,
            extra,
        );
    }
    markers
}

#[cfg(test)]
mod tests;
