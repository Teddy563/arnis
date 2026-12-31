//! Structures on the ground, in the sea and in the sea bed.
//!
//! Where they are tried: one spot per square of `spacing` chunks, at a random place at least
//! `separation` chunks from the next square's, with the numbers of minecraft.wiki "Structure set"
//! (random_spread). Desert wells and fossils are features there ("Desert Well", "Fossil"), with a
//! chance per chunk. Own design: the random numbers, the rates other than 100, the footprint and
//! relief rules, and that of two structures on one spot the earlier in `GRID` wins.
//!
//! A structure is first planned from the land's data alone (ground height, biome, water, masks),
//! then built. So every piece of an area plans the same, and writes its own part of it.

mod land;
mod masks;
mod portal;
mod sea;
mod temples;
#[cfg(test)]
mod tests;

pub use masks::{collect_masks, SurfaceMasks};

use crate::args::Args;
use crate::caves::structures::Bbox;
use crate::coordinate_system::cartesian::{XZBBox, XZPoint};
use crate::floodfill_cache::CoordinateBitmap;
use crate::structures_nbt::{self as nbt, hash, set_state, Compound, Processor, State, Turn};
use crate::vanilla::{Rates, Record, KINDS};
use crate::water_depth::BigWaterField;
use crate::world_editor::{common::min_y, WorldEditor};
use fastnbt::Value;
use std::path::Path;
use std::sync::Arc;

pub struct SurfaceKinds {
    pub ruinedportal: bool,
}

impl SurfaceKinds {
    pub fn parse(list: &str) -> Result<Self, String> {
        let mut k = Self {
            ruinedportal: false,
        };
        for name in list.split(',').map(str::trim).filter(|n| !n.is_empty()) {
            match name {
                "ruinedportal" => k.ruinedportal = true,
                other => return Err(format!("unknown structure '{other}' (ruinedportal)")),
            }
        }
        if !k.ruinedportal {
            return Err("no structure named (ruinedportal)".to_string());
        }
        Ok(k)
    }
}

/// Fails when the data folder lacks a portal template.
pub fn load_templates(dir: &Path) -> Result<(), String> {
    for id in portal::templates() {
        nbt::load(dir, &id)?;
    }
    Ok(())
}

pub struct Inputs<'a> {
    pub building: &'a CoordinateBitmap,
    pub road: &'a CoordinateBitmap,
    pub tunnel: &'a CoordinateBitmap,
    pub masks: &'a SurfaceMasks,
    pub water: &'a BigWaterField,
    pub xzbbox: &'a XZBBox,
    pub dug: &'a dyn Fn(i32, i32) -> bool,
    pub cave_boxes: &'a [Bbox],
}

#[derive(Default)]
pub struct Counts {
    pub records: Vec<Record>,
}

/// What a plan asks of the land.
trait Land {
    /// Y of the terrain's top block.
    fn ground(&self, x: i32, z: i32) -> i32;
    fn biome(&self, x: i32, z: i32) -> &'static str;
    /// Under water: the bed's block and the water's surface.
    fn water(&self, x: i32, z: i32) -> Option<(i32, i32)>;
    /// Nothing built or mapped here.
    fn free(&self, x: i32, z: i32) -> bool;
    /// A tunnel, a station or the open sea takes the ground below.
    fn dug(&self, x: i32, z: i32) -> bool;
    /// In or right by a mapped canal, ditch, drain or stream.
    fn channel(&self, _: i32, _: i32) -> bool {
        false
    }
}

struct Probe<'a, 'b> {
    editor: &'a WorldEditor<'b>,
    inputs: &'a Inputs<'a>,
}

impl Land for Probe<'_, '_> {
    fn ground(&self, x: i32, z: i32) -> i32 {
        self.editor
            .terrain_level(x, z)
            .unwrap_or_else(|| self.editor.get_ground_level(x, z))
    }

    fn biome(&self, x: i32, z: i32) -> &'static str {
        self.editor.biome_at(x, z).unwrap_or("minecraft:plains")
    }

    fn water(&self, x: i32, z: i32) -> Option<(i32, i32)> {
        let ground_y = self.ground(x, z);
        if let Some((ground, at)) = self.editor.ground_cell(x, z) {
            let water = self.inputs.water;
            if let Some(bed) = crate::water_depth::lc_carved_bed(ground, water, at, x, z, ground_y)
            {
                return Some((bed, ground.water_level(at).min(ground_y)));
            }
        }
        self.editor
            .water_at(x, z)
            .then_some((ground_y - 1, ground_y))
    }

    fn free(&self, x: i32, z: i32) -> bool {
        let i = self.inputs;
        !(i.building.contains(x, z)
            || i.road.contains(x, z)
            || i.tunnel.contains(x, z)
            || i.masks.claimed(x, z)
            || crate::adventure::in_town(x, z))
    }

    fn dug(&self, x: i32, z: i32) -> bool {
        (self.inputs.dug)(x, z)
    }

    fn channel(&self, x: i32, z: i32) -> bool {
        self.inputs.masks.channel(x, z)
    }
}

type Cell = ([i32; 3], State, Option<Compound>);

/// Blocks a structure names one by one.
#[derive(Default)]
struct Cells(Vec<Cell>);

impl Cells {
    fn set(&mut self, at: [i32; 3], state: &str) {
        self.0.push((at, State::parse(state), None));
    }

    /// Every block of the box, both corners inside.
    fn fill(&mut self, a: [i32; 3], b: [i32; 3], state: &str) {
        let state = State::parse(state);
        for x in a[0].min(b[0])..=a[0].max(b[0]) {
            for y in a[1].min(b[1])..=a[1].max(b[1]) {
                for z in a[2].min(b[2])..=a[2].max(b[2]) {
                    self.0.push(([x, y, z], state.clone(), None));
                }
            }
        }
    }

    /// A block with a block entity of `id` and more tags.
    fn entity(&mut self, at: [i32; 3], state: &str, id: &str, tags: Vec<(&str, Value)>) {
        let mut nbt: Compound = tags.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
        nbt.insert("id".to_string(), Value::String(format!("minecraft:{id}")));
        self.0.push((at, State::parse(state), Some(nbt)));
    }

    /// A container with a loot table (`chests/...`).
    fn loot(&mut self, at: [i32; 3], state: &str, id: &str, table: &str) {
        let table = Value::String(format!("minecraft:{table}"));
        self.entity(at, state, id, vec![("LootTable", table)]);
    }

    fn chest(&mut self, at: [i32; 3], facing: &str, table: &str) {
        let state = format!("chest[facing={facing}]");
        self.loot(at, &state, "chest", &format!("chests/{table}"));
    }
}

struct Paste {
    template: Arc<nbt::Template>,
    at: [i32; 3],
    turn: Turn,
    palette: usize,
    processors: Vec<Processor>,
    water: Option<i32>,
    loot: &'static [(&'static str, &'static str)],
}

enum Part {
    Cells(Cells),
    Paste(Box<Paste>),
    Mob(&'static str, [i32; 3]),
}

struct Plan {
    kind: usize,
    /// The id its record carries; features have none.
    id: Option<&'static str>,
    bb: Bbox,
    parts: Vec<Part>,
}

/// What planners share.
struct Ctx<'a> {
    seed: u64,
    data: Option<&'a Path>,
    land: &'a dyn Land,
    area: &'a XZBBox,
    /// The ground is solid below the surface (`--fillground` or `--caves`).
    filled: bool,
}

/// Lowest and highest ground of a footprint.
#[derive(Clone, Copy)]
struct Relief {
    lo: i32,
    hi: i32,
}

impl Ctx<'_> {
    fn inside(&self, x: i32, z: i32) -> bool {
        self.area.contains(&XZPoint::new(x, z))
    }

    /// Every column of the box (x0, z0, x1, z1) lies in the area.
    fn columns(&self, b: [i32; 4]) -> Option<impl Iterator<Item = (i32, i32)>> {
        (self.inside(b[0], b[1]) && self.inside(b[2], b[3]))
            .then(|| (b[0]..=b[2]).flat_map(move |x| (b[1]..=b[3]).map(move |z| (x, z))))
    }

    /// Free dry land under the whole box and `margin` blocks round it.
    fn dry(&self, b: [i32; 4], margin: i32) -> Option<Relief> {
        if !(self.inside(b[0], b[1]) && self.inside(b[2], b[3])) {
            return None;
        }
        let mut r = Relief {
            lo: i32::MAX,
            hi: i32::MIN,
        };
        for x in b[0] - margin..=b[2] + margin {
            for z in b[1] - margin..=b[3] + margin {
                if !self.land.free(x, z) || self.land.water(x, z).is_some() {
                    return None;
                }
                if (b[0]..=b[2]).contains(&x) && (b[1]..=b[3]).contains(&z) {
                    let y = self.land.ground(x, z);
                    r.lo = r.lo.min(y);
                    r.hi = r.hi.max(y);
                }
            }
        }
        Some(r)
    }

    /// Free water at least `depth` deep under the whole box: the bed's relief and the surface.
    fn sea(&self, b: [i32; 4], depth: i32) -> Option<(Relief, i32)> {
        let mut r = Relief {
            lo: i32::MAX,
            hi: i32::MIN,
        };
        let mut surface = i32::MAX;
        for (x, z) in self.columns(b)? {
            let (bed, top) = self.land.water(x, z)?;
            if top - bed < depth || !self.land.free(x, z) {
                return None;
            }
            r.lo = r.lo.min(bed);
            r.hi = r.hi.max(bed);
            surface = surface.min(top);
        }
        Some((r, surface))
    }

    /// The biome at the four corners and the middle, without its namespace.
    fn biomes(&self, b: [i32; 4], wanted: &[&str]) -> bool {
        [
            (b[0], b[1]),
            (b[0], b[3]),
            (b[2], b[1]),
            (b[2], b[3]),
            ((b[0] + b[2]) / 2, (b[1] + b[3]) / 2),
        ]
        .into_iter()
        .all(|(x, z)| wanted.contains(&nbt::bare(self.land.biome(x, z))))
    }

    fn template(&self, id: &str) -> Option<Arc<nbt::Template>> {
        nbt::load(self.data?, id)
            .map_err(|e| eprintln!("structures: {e}"))
            .ok()
    }
}

/// A random stream of one structure.
struct Dice {
    seed: u64,
    at: [i32; 3],
    n: u64,
}

impl Dice {
    fn roll(&mut self, sides: u32) -> u32 {
        self.n += 1;
        (hash(self.seed, self.at, self.n) % u64::from(sides.max(1))) as u32
    }

    fn chance(&mut self, p: f64) -> bool {
        f64::from(self.roll(1_000_000)) < p * 1e6
    }

    fn pick<'a, T>(&mut self, of: &'a [T]) -> &'a T {
        &of[self.roll(of.len() as u32) as usize]
    }
}

struct Spread {
    name: &'static str,
    spacing: i32,
    separation: i32,
    chance: f64,
    salt: u64,
    /// Where in its chunk a structure starts.
    offset: i32,
    plan: fn(&Ctx, [i32; 2], &mut Dice) -> Vec<Plan>,
}

const fn spread(
    name: &'static str,
    (spacing, separation, chance): (i32, i32, f64),
    salt: u64,
    plan: fn(&Ctx, [i32; 2], &mut Dice) -> Vec<Plan>,
) -> Spread {
    Spread {
        name,
        spacing,
        separation,
        chance,
        salt,
        offset: 8,
        plan,
    }
}

const GRID: [Spread; 10] = [
    spread("desertpyramid", (32, 8, 1.0), 14357617, temples::pyramid),
    spread("jungletemple", (32, 8, 1.0), 14357619, temples::jungle),
    spread("swamphut", (32, 8, 1.0), 14357620, land::hut),
    spread("igloo", (32, 8, 1.0), 14357618, land::igloo),
    spread("ruinedportal", (40, 15, 1.0), 34222645, portal::plan),
    spread("shipwreck", (24, 4, 1.0), 165745295, sea::shipwreck),
    spread("oceanruin", (20, 8, 1.0), 14357621, sea::ruin),
    // Buried treasure starts at block 9 of its chunk (minecraft.wiki "Buried Treasure").
    Spread {
        offset: 9,
        ..spread("buriedtreasure", (1, 0, 0.01), 10387320, sea::treasure)
    },
    // 1 in 1000 chunks (minecraft.wiki "Desert Well").
    spread("desertwell", (1, 0, 0.001), 40013, land::well),
    // Two tries of 1 in 64 per chunk (minecraft.wiki "Fossil").
    spread("fossil", (1, 0, 1.0 / 32.0), 40014, land::fossil),
];

/// No structure reaches further than this from where it starts.
const REACH: i32 = 48;

fn overlaps(a: &Bbox, b: &Bbox) -> bool {
    a.x0 <= b.x1 && b.x0 <= a.x1 && a.y0 <= b.y1 && b.y0 <= a.y1 && a.z0 <= b.z1 && b.z0 <= a.z1
}

/// Every plan of the kinds on that reaches into the box (min_x, max_x, min_z, max_z).
fn plans(
    ctx: &Ctx,
    rates: Rates,
    cave_boxes: &[Bbox],
    (min_x, max_x, min_z, max_z): (i32, i32, i32, i32),
) -> Vec<Plan> {
    // As far out as a structure that beats one reaching into the box can start.
    const OUT: i32 = 3 * REACH;
    let mut all: Vec<Plan> = Vec::new();
    for s in &GRID {
        let Some(kind) = KINDS.iter().position(|k| k.name == s.name) else {
            continue;
        };
        let rate = f64::from(rates.get(kind)) / 100.0;
        if rate <= 0.0 {
            continue;
        }
        // More than usual: smaller squares. Less: some squares stay empty.
        let (spacing, chance) = if s.spacing > 1 {
            let spacing = (f64::from(s.spacing) / rate.max(1.0).sqrt()).round() as i32;
            (spacing.max(s.separation + 1), s.chance * rate.min(1.0))
        } else {
            (1, s.chance * rate)
        };
        let room = (spacing - s.separation).max(1) as u32;
        let squares = |a: i32, b: i32| {
            ((a - OUT) >> 4).div_euclid(spacing)..=((b + OUT) >> 4).div_euclid(spacing)
        };
        for rx in squares(min_x, max_x) {
            for rz in squares(min_z, max_z) {
                let mut dice = Dice {
                    seed: ctx.seed ^ s.salt,
                    at: [rx, 0, rz],
                    n: 0,
                };
                if !dice.chance(chance) {
                    continue;
                }
                let at = [rx, rz].map(|r| (r * spacing + dice.roll(room) as i32) * 16 + s.offset);
                if at[0] < min_x - OUT
                    || at[0] > max_x + OUT
                    || at[1] < min_z - OUT
                    || at[1] > max_z + OUT
                {
                    continue;
                }
                all.extend((s.plan)(ctx, at, &mut dice).into_iter().map(|mut p| {
                    p.kind = kind;
                    p
                }));
            }
        }
    }
    let taken: Vec<Bbox> = all.iter().map(|p| p.bb).collect();
    let mut i = 0;
    all.retain(|p| {
        let first = !taken[..i].iter().any(|b| overlaps(b, &p.bb));
        i += 1;
        first
            && p.bb.x1 >= min_x
            && p.bb.x0 <= max_x
            && p.bb.z1 >= min_z
            && p.bb.z0 <= max_z
            && p.bb.y0 > min_y()
            && !cave_boxes.iter().any(|b| overlaps(b, &p.bb))
    });
    all
}

/// Writes what of the plan lies in the box.
fn build(editor: &mut WorldEditor, seed: u64, plan: &Plan, clip: (i32, i32, i32, i32)) {
    let (x0, x1, z0, z1) = clip;
    let inside = |[x, _, z]: [i32; 3]| (x0..=x1).contains(&x) && (z0..=z1).contains(&z);
    let mob = |editor: &mut WorldEditor, id: &str, at: [i32; 3]| {
        if !inside(at) {
            return;
        }
        let mut extra = Compound::from([("PersistenceRequired".to_string(), Value::Byte(1))]);
        if id == "cat" {
            let black = Value::String("minecraft:all_black".to_string());
            extra.insert("variant".to_string(), black);
        }
        let [x, y, z] = at.map(f64::from);
        editor.add_living_exact(
            &format!("minecraft:{id}"),
            [x + 0.5, y, z + 0.5],
            hash(seed, at, 21) as i64,
            extra,
        );
    };
    for part in &plan.parts {
        match part {
            Part::Cells(cells) => {
                for (at, state, tags) in cells.0.iter().filter(|c| inside(c.0)) {
                    set_state(editor, state, *at);
                    if let (Some(tags), Some(block)) = (tags, nbt::block_with_props(state)) {
                        let mut tags = tags.clone();
                        nbt::seeded(&mut tags, seed, *at);
                        let [x, y, z] = *at;
                        editor.set_block_entity_compound_absolute(block, x, y, z, tags);
                    }
                }
            }
            Part::Paste(p) => {
                let markers = nbt::paste(
                    editor,
                    &p.template,
                    &nbt::Place {
                        at: p.at,
                        turn: p.turn,
                        palette: p.palette,
                        seed,
                        processors: &p.processors,
                        clip,
                        water: p.water,
                        loot: p.loot,
                    },
                );
                for m in markers.iter().filter(|m| m.name == "drowned") {
                    mob(editor, "drowned", m.pos);
                }
            }
            Part::Mob(id, at) => mob(editor, id, *at),
        }
    }
}

fn context<'a>(args: &'a Args, land: &'a dyn Land, area: &'a XZBBox) -> Ctx<'a> {
    Ctx {
        seed: crate::caves::seed(args) as u64,
        data: args.structure_data.as_deref(),
        land,
        area,
        filled: args.fillground || args.caves,
    }
}

/// Ground where no tree may be planted, as (x0, x1, z0, z1).
pub fn tree_free(
    editor: &WorldEditor,
    args: &Args,
    rates: Rates,
    inputs: &Inputs,
    rect: (i32, i32, i32, i32),
) -> Vec<(i32, i32, i32, i32)> {
    if !rates.surface() {
        return Vec::new();
    }
    let probe = Probe { editor, inputs };
    let ctx = context(args, &probe, inputs.xzbbox);
    plans(&ctx, rates, inputs.cave_boxes, rect)
        .iter()
        .filter(|p| KINDS[p.kind].name != "fossil")
        // A crown reaches a few blocks out from its trunk.
        .map(|p| (p.bb.x0 - 3, p.bb.x1 + 3, p.bb.z0 - 3, p.bb.z1 + 3))
        .collect()
}

pub fn place_tile(
    editor: &mut WorldEditor,
    args: &Args,
    rates: Rates,
    inputs: &Inputs,
    rect: (i32, i32, i32, i32),
) -> Counts {
    let mut out = Counts::default();
    if !rates.surface() {
        return out;
    }
    let probe = Probe { editor, inputs };
    let ctx = context(args, &probe, inputs.xzbbox);
    let seed = ctx.seed;
    let planned = plans(&ctx, rates, inputs.cave_boxes, rect);
    for plan in &planned {
        build(editor, seed, plan, rect);
        if let Some(id) = plan.id {
            out.records.push(Record {
                kind: plan.kind,
                id,
                bb: plan.bb,
            });
        }
    }
    out
}
