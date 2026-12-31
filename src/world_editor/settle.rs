//! `--regional-style on`: no water that would run. Once a region's blocks are final, every
//! water block the game would move on its next fluid tick is made still: a source open at its
//! side or below becomes bank or bed. Where two levels of a river meet, the higher one ends in
//! a lip of flowing water, with a stone in every corner of the edge, where two sources would
//! make the lip a source and let it run on. A flowing block nothing feeds goes; one between two
//! sources becomes the source the game would make of it. Only the leaking block itself changes, so nothing on land moves and two jobs
//! that share a border decide it alike. The springs of caves run on purpose and are left.

use super::common::ChunkToModify;
use super::flood::{prop, stored_props, Kind, Kinds};
use super::WorldEditor;
use crate::block_definitions::*;
use crate::element_processing::structure_kit::with_prop;
use fnv::{FnvHashMap, FnvHashSet};
use rayon::prelude::*;
use std::collections::BTreeSet;

/// Under the ground this far, water is looked at; a riverbed lies above it.
const DEEP: i32 = 40;
/// Kept of a written region's edge columns for its neighbours, from `DEEP` under the ground.
const EDGE: usize = 56;
/// A change can upset the water beside it; this many times over at most.
const ROUNDS: usize = 24;
/// Stones reach this far down, to stand on the bed of a shallow river.
const FOOTING: i32 = 3;
/// Most blocks of a rock face under a closed edge.
const FACE: i32 = 400;
const SIDES: [(i32, i32); 4] = [(0, -1), (0, 1), (-1, 0), (1, 0)];
const DOWN: u8 = 1;
const UP: u8 = 2;
/// The bit of side `i` of `SIDES`; the opposite side's is that of `i ^ 1`.
const fn side(i: usize) -> u8 {
    4 << i
}

/// What a block is to water.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
struct Cell {
    /// 1 to 8 when it holds water, 8 for a source.
    amount: u8,
    source: bool,
    falling: bool,
    /// Flowing water takes its place.
    open: bool,
    /// Dry, but a source would fill it: a fence, a stair.
    holds: bool,
    /// Water over it can turn into a source.
    solid: bool,
    /// The sides its shape closes.
    shut: u8,
}

const AIR_CELL: Cell = Cell {
    amount: 0,
    source: false,
    falling: false,
    open: true,
    holds: false,
    solid: false,
    shut: 0,
};
const SOLID_CELL: Cell = Cell {
    open: false,
    solid: true,
    shut: 63,
    ..AIR_CELL
};

/// What the game's next tick would do to a water block.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Fate {
    Still,
    /// Turns into this: (amount, source, falling); amount 0 dries up.
    Becomes(u8, bool, bool),
    Leaks,
    /// Water over water, open only over the lower water of the next level.
    Steps,
    /// Runs into the dry fence or stair on this side of `SIDES`, which keeps it.
    Wets(usize),
}

/// Numbers for the log.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Settled {
    banks: usize,
    stones: usize,
    lips: usize,
    lowered: usize,
    dried: usize,
    turned: usize,
    filled: usize,
    left: usize,
}

#[derive(Default)]
pub(crate) struct Settler {
    kinds: Kinds,
    edges: FnvHashMap<(i32, i32), Edge>,
    done: FnvHashSet<(i32, i32)>,
    /// Ground laid here, which is no bank to go on with: grass would grow across a river.
    placed: FnvHashSet<(i32, i32, i32)>,
    total: Settled,
}

/// Border columns of a written region: the height each starts at, and its blocks.
type Edge = FnvHashMap<(i32, i32), (i32, Box<[Cell]>)>;

impl Settler {
    fn cell(&self, chunk: &ChunkToModify, lx: u8, y: i32, lz: u8) -> Cell {
        let Some(block) = chunk.get_block(lx, y, lz).filter(|&b| b != AIR) else {
            return AIR_CELL;
        };
        let kind = self.kinds.of(block);
        if kind == Kind::Solid {
            return SOLID_CELL;
        }
        let stored = stored_props(chunk, lx, y, lz);
        let get = |key: &str| prop(block, stored.as_ref(), key);
        let source = Cell {
            amount: 8,
            source: true,
            open: false,
            ..AIR_CELL
        };
        match kind {
            Kind::Water if block == WATER => {
                match get("level").and_then(|l| l.parse::<u8>().ok()) {
                    None | Some(0) => source,
                    Some(l) => Cell {
                        amount: if l < 8 { 8 - l } else { 8 },
                        falling: l >= 8,
                        open: false,
                        ..AIR_CELL
                    },
                }
            }
            Kind::Water if get("waterlogged").as_deref() != Some("false") => source,
            Kind::Water | Kind::Waterlogs => {
                let name = block.name();
                let is = |key: &str, value: &str| get(key).as_deref() == Some(value);
                if name.ends_with("_slab") && is("type", "double") {
                    return SOLID_CELL;
                }
                let shut = if name.ends_with("_leaves") {
                    63
                } else if name.ends_with("_slab") {
                    if is("type", "top") {
                        UP
                    } else {
                        DOWN
                    }
                } else if name.ends_with("_stairs") {
                    let back = match get("facing").as_deref() {
                        Some("south") => side(1),
                        Some("west") => side(2),
                        Some("east") => side(3),
                        _ => side(0),
                    };
                    back | if is("half", "top") { UP } else { DOWN }
                } else if name.ends_with("_trapdoor") && !is("open", "true") {
                    if is("half", "top") {
                        UP
                    } else {
                        DOWN
                    }
                } else {
                    0
                };
                let solid = kind == Kind::Waterlogs;
                if is("waterlogged", "true") {
                    Cell {
                        solid,
                        shut,
                        ..source
                    }
                } else {
                    Cell {
                        open: false,
                        holds: true,
                        solid,
                        shut,
                        ..AIR_CELL
                    }
                }
            }
            _ if block.name() == "sugar_cane" => Cell {
                open: false,
                ..AIR_CELL
            },
            _ => AIR_CELL,
        }
    }
}

fn passes(a: Cell, b: Cell, from: u8, to: u8) -> bool {
    a.shut & from == 0 && b.shut & to == 0
}

/// The water the game would put at a place, from what lies round it.
fn fed(at: &mut impl FnMut(i32, i32, i32) -> Cell, x: i32, y: i32, z: i32) -> (u8, bool, bool) {
    let here = at(x, y, z);
    let (mut sources, mut most) = (0, 0);
    for (i, (dx, dz)) in SIDES.into_iter().enumerate() {
        let c = at(x + dx, y, z + dz);
        if c.amount > 0 && passes(here, c, side(i), side(i ^ 1)) {
            sources += i32::from(c.source);
            most = most.max(c.amount);
        }
    }
    if sources >= 2 {
        let below = at(x, y - 1, z);
        if below.source || (below.solid && below.amount == 0) {
            return (8, true, false);
        }
    }
    let above = at(x, y + 1, z);
    if above.amount > 0 && passes(here, above, UP, DOWN) {
        return (8, false, true);
    }
    (most.saturating_sub(1), false, false)
}

fn fate(at: &mut impl FnMut(i32, i32, i32) -> Cell, x: i32, y: i32, z: i32) -> Fate {
    let here = at(x, y, z);
    if here.amount == 0 {
        return Fate::Still;
    }
    if !here.source {
        let new = fed(at, x, y, z);
        if new != (here.amount, false, here.falling) {
            return Fate::Becomes(new.0, new.1, new.2);
        }
    }
    let below = at(x, y - 1, z);
    let drops = passes(here, below, DOWN, UP);
    if drops && below.open {
        return Fate::Leaks;
    }
    if !here.source && (drops && below.amount > 0 || !here.falling && here.amount <= 1) {
        return Fate::Still;
    }
    let (mut open, mut over_water) = (0, 0);
    for (i, (dx, dz)) in SIDES.into_iter().enumerate() {
        let c = at(x + dx, y, z + dz);
        if c.open && passes(here, c, side(i), side(i ^ 1)) {
            open += 1;
            over_water += i32::from(at(x + dx, y - 1, z + dz).amount > 0);
        }
    }
    if open > 0 {
        let step = here.source && here.shut == 0 && below.source && below.shut == 0;
        return if step && open == over_water {
            Fate::Steps
        } else {
            Fate::Leaks
        };
    }
    for (i, (dx, dz)) in SIDES.into_iter().enumerate() {
        let c = at(x + dx, y, z + dz);
        if c.holds && passes(here, c, side(i), side(i ^ 1)) && fed(at, x + dx, y, z + dz).1 {
            return Fate::Wets(i);
        }
    }
    Fate::Still
}

/// Ground a bank can go on with, and what it is made of when nothing holds it up from below.
fn natural(block: Block) -> Option<Block> {
    Some(match block {
        GRASS_BLOCK | DIRT | COARSE_DIRT | PODZOL | MUD | CLAY | MOSS_BLOCK | STONE | ANDESITE
        | SANDSTONE | RED_SANDSTONE => block,
        SAND => SANDSTONE,
        RED_SAND => RED_SANDSTONE,
        GRAVEL => STONE,
        _ => return None,
    })
}

const MASONRY: &[Block] = &[
    STONE_BRICKS,
    MOSSY_STONE_BRICKS,
    CRACKED_STONE_BRICKS,
    COBBLESTONE,
    MOSSY_COBBLESTONE,
    POLISHED_ANDESITE,
    SMOOTH_STONE,
    SMOOTH_SANDSTONE,
    BRICK,
];

/// Stones across a river, in patches of two or three alike.
fn stone_at(x: i32, z: i32) -> Block {
    // A Mini river steps down every few blocks, and stone drew lines across it.
    if crate::mini_earth::on() {
        return BLUE_STAINED_GLASS;
    }
    let mut h = (x.div_euclid(2) as u32).wrapping_mul(0x9E37_79B1)
        ^ (z.div_euclid(2) as u32).wrapping_mul(0x85EB_CA77);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    [STONE, ANDESITE, COBBLESTONE, MOSSY_COBBLESTONE][(h >> 24) as usize & 3]
}

impl WorldEditor<'_> {
    /// Makes the water of each region still before it is written.
    pub fn set_settle(&mut self) {
        self.settler = Some(Box::default());
    }

    fn settle_cell(&self, s: &Settler, x: i32, y: i32, z: i32) -> Cell {
        if let Some(chunk) = self.chunk(x >> 4, z >> 4) {
            return s.cell(chunk, (x & 15) as u8, y, (z & 15) as u8);
        }
        match s.edges.get(&(x >> 9, z >> 9)).and_then(|e| e.get(&(x, z))) {
            Some((base, cells)) if y >= *base => usize::try_from(y - base)
                .ok()
                .and_then(|i| cells.get(i).copied())
                .unwrap_or(AIR_CELL),
            // Land that is not there holds water back, as in the game.
            _ => SOLID_CELL,
        }
    }

    /// Water under three blocks of ground on top of each other is a cave's.
    fn in_cave(&self, x: i32, y: i32, z: i32) -> bool {
        let mut run = 0;
        for up in y + 1..=self.get_ground_level(x, z).max(y) + 3 {
            let ground = self.world.get_block(x, up, z).is_some_and(|b| {
                natural(b).is_some()
                    || matches!(
                        b,
                        GRANITE | DIORITE | TUFF | DEEPSLATE | CALCITE | SNOW_BLOCK
                    )
            });
            run = if ground { run + 1 } else { 0 };
            if run == 3 {
                return true;
            }
        }
        false
    }

    pub(crate) fn settle_region(&mut self, rx: i32, rz: i32) {
        let Some(mut s) = self.settler.take() else {
            return;
        };
        if self.flood.is_none() && s.done.insert((rx, rz)) {
            self.settle(&mut s, rx, rz);
        }
        self.settler = Some(s);
    }

    fn settle(&mut self, s: &mut Settler, rx: i32, rz: i32) {
        let Some(region) = self.world.regions.get(&(rx, rz)) else {
            return;
        };
        let still = &*s;
        let runs = |((cx, cz), chunk): ((i32, i32), &ChunkToModify)| {
            let mut todo: Vec<(i32, i32, i32)> = Vec::new();
            let (bx, bz) = ((rx * 32 + cx) * 16, (rz * 32 + cz) * 16);
            for (sy, section) in chunk.sections.iter() {
                if !section.storage.may_contain(WATER) && section.properties.is_empty() {
                    continue;
                }
                for i in 0..4096usize {
                    let block = section.storage.get(i);
                    if block != WATER
                        && !matches!(still.kinds.of(block), Kind::Water | Kind::Waterlogs)
                    {
                        continue;
                    }
                    let (x, z) = (bx + (i & 15) as i32, bz + (i >> 4 & 15) as i32);
                    let y = i32::from(sy) * 16 + (i >> 8) as i32;
                    if y < self.get_ground_level(x, z) - DEEP {
                        continue;
                    }
                    let f = fate(&mut |x, y, z| self.settle_cell(still, x, y, z), x, y, z);
                    if f != Fate::Still && !self.in_cave(x, y, z) {
                        todo.push((y, z, x));
                    }
                }
            }
            todo
        };
        let chunks: Vec<_> = region.chunks.iter().collect();
        let first: Vec<(i32, i32, i32)> = chunks.into_par_iter().flat_map_iter(runs).collect();
        let mut todo: BTreeSet<(i32, i32, i32)> = first.into_iter().collect();
        for round in 0..=ROUNDS {
            let mut next = BTreeSet::new();
            // All steps are read before one is written: the order of the regions is no matter.
            let lips: FnvHashMap<_, _> = todo
                .iter()
                .filter_map(|&(y, z, x)| Some(((x, y, z), self.behind_step(s, x, y, z)?)))
                .collect();
            for (y, z, x) in std::mem::take(&mut todo) {
                // A neighbour region's water is its own to settle.
                if (x >> 9, z >> 9) != (rx, rz) {
                    continue;
                }
                let f = fate(&mut |x, y, z| self.settle_cell(s, x, y, z), x, y, z);
                if f == Fate::Still || self.in_cave(x, y, z) {
                    continue;
                }
                if round == ROUNDS {
                    s.total.left += 1;
                    continue;
                }
                // The next region's edge of the same step is a source only until its turn comes.
                if matches!(f, Fate::Becomes(_, true, _)) && self.sources_behind(s, x, y, z) < 2 {
                    continue;
                }
                if f == Fate::Becomes(0, false, false) && self.feed_spout(s, x, y, z) {
                    next.insert((y, z, x));
                    continue;
                }
                if let Fate::Wets(i) = f {
                    let (px, pz) = (x + SIDES[i].0, z + SIDES[i].1);
                    if (px >> 9, pz >> 9) == (rx, rz) && self.fill_post(s, px, y, pz) {
                        next.insert((y, z, x));
                        next.extend(SIDES.map(|(dx, dz)| (y, pz + dz, px + dx)));
                    }
                    continue;
                }
                if self.settle_cell(s, x, y, z).falling
                    && matches!(f, Fate::Leaks | Fate::Becomes(0, ..))
                {
                    for y in self.settle_curtain(s, f, x, y, z) {
                        next.extend([(y, z, x), (y + 1, z, x), (y - 1, z, x)]);
                        next.extend(SIDES.map(|(dx, dz)| (y, z + dz, x + dx)));
                    }
                    continue;
                }
                match lips.get(&(x, y, z)).filter(|_| f == Fate::Steps) {
                    // One source behind it feeds the lip, which then falls no further than the
                    // water under it; with two it would turn into a source itself.
                    Some(1) => {
                        self.put(s, x, y, z, WATER);
                        let lip = with_prop(WATER, "level", "1");
                        self.world.set_block_with_properties(x, y, z, lip);
                        s.total.lips += 1;
                    }
                    Some(0) => {
                        self.put(s, x, y, z, AIR);
                        s.total.lowered += 1;
                    }
                    _ => self.settle_one(s, f, x, y, z),
                }
                next.extend([(y, z, x), (y + 1, z, x), (y - 1, z, x)]);
                next.extend(SIDES.map(|(dx, dz)| (y, z + dz, x + dx)));
            }
            if next.is_empty() {
                break;
            }
            todo = next;
        }
        self.keep_edge(s, rx, rz);
    }

    /// For a step's edge, the sources beside it that are no edge themselves.
    fn behind_step(&self, s: &Settler, x: i32, y: i32, z: i32) -> Option<usize> {
        let here = fate(&mut |x, y, z| self.settle_cell(s, x, y, z), x, y, z);
        (here == Fate::Steps).then(|| self.sources_behind(s, x, y, z))
    }

    fn sources_behind(&self, s: &Settler, x: i32, y: i32, z: i32) -> usize {
        let at = &mut |x, y, z| self.settle_cell(s, x, y, z);
        let mut feeds = |i: usize| {
            let (x, z) = (x + SIDES[i].0, z + SIDES[i].1);
            let c = at(x, y, z);
            c.source && c.shut & side(i ^ 1) == 0 && fate(at, x, y, z) != Fate::Steps
        };
        (0..4).filter(|&i| feeds(i)).count()
    }

    /// Fills the dry post a fountain's water falls from, when the post keeps the water in:
    /// its spouts then have what they lacked. Whether it did.
    fn feed_spout(&mut self, s: &mut Settler, x: i32, y: i32, z: i32) -> bool {
        if !self.settle_cell(s, x, y, z).falling {
            return false;
        }
        SIDES.into_iter().any(|(dx, dz)| {
            let (px, pz) = (x + dx, z + dz);
            (px >> 9, pz >> 9) == (x >> 9, z >> 9) && self.fill_post(s, px, y, pz)
        })
    }

    /// Waterlogs a dry block that can hold water, if no water then leaves it. Whether it did.
    fn fill_post(&mut self, s: &mut Settler, x: i32, y: i32, z: i32) -> bool {
        let post = self.settle_cell(s, x, y, z);
        let tight = |dx: i32, dy: i32, dz: i32, from: u8, to: u8| {
            let c = self.settle_cell(s, x + dx, y + dy, z + dz);
            !(c.open && passes(post, c, from, to))
        };
        if !post.holds
            || post.shut == 63
            || !tight(0, -1, 0, DOWN, UP)
            || !(0..4).all(|i| tight(SIDES[i].0, 0, SIDES[i].1, side(i), side(i ^ 1)))
        {
            return false;
        }
        let block = self.world.get_block(x, y, z).unwrap_or(AIR);
        let stored = self
            .block_properties_absolute(x, y, z)
            .map(std::sync::Arc::new);
        let wet = super::flood::waterlogged(block, stored.as_ref());
        self.world
            .set_block_with_properties(x, y, z, BlockWithProperties::new(block, Some(wet)));
        s.total.filled += 1;
        true
    }

    /// Falling water that lost its foot or its lip: it falls on to the water under it, or the
    /// whole height of it goes at once. Gives back the heights it changed.
    fn settle_curtain(&mut self, s: &mut Settler, f: Fate, x: i32, y: i32, z: i32) -> Vec<i32> {
        let mut heights = Vec::new();
        if f == Fate::Leaks {
            let mut foot = y - 1;
            while y - foot < 512 && self.settle_cell(s, x, foot, z).open {
                foot -= 1;
            }
            if foot < y - 1 && self.settle_cell(s, x, foot, z).amount > 0 {
                for at in foot + 1..y {
                    self.put(s, x, at, z, WATER);
                    let fall = with_prop(WATER, "level", "8");
                    self.world.set_block_with_properties(x, at, z, fall);
                    heights.push(at);
                }
                s.total.turned += heights.len();
                return heights;
            }
        }
        let step = if f == Fate::Leaks { 1 } else { -1 };
        let mut at = y;
        while self.settle_cell(s, x, at, z).falling {
            if at != y && f != Fate::Leaks {
                let fed = fed(&mut |x, y, z| self.settle_cell(s, x, y, z), x, at, z);
                if fed.0 > 0 {
                    break;
                }
            }
            self.put(s, x, at, z, AIR);
            heights.push(at);
            at += step;
        }
        s.total.dried += heights.len();
        heights
    }

    fn settle_one(&mut self, s: &mut Settler, f: Fate, x: i32, y: i32, z: i32) {
        let here = self.settle_cell(s, x, y, z);
        let Some(chunk) = self
            .world
            .regions
            .get_mut(&(x >> 9, z >> 9))
            .and_then(|r| r.chunks.get_mut(x >> 4 & 31, z >> 4 & 31))
        else {
            return;
        };
        let (lx, lz) = ((x & 15) as u8, (z & 15) as u8);
        match f {
            Fate::Still | Fate::Wets(_) => return,
            Fate::Becomes(0, ..) => {
                chunk.set_block(lx, y, lz, AIR);
                self.darken(x, y, z);
                s.total.dried += 1;
                return;
            }
            Fate::Becomes(amount, source, falling) => {
                let level = match (source, falling) {
                    (true, _) => 0,
                    (_, true) => 8,
                    _ => 8 - amount,
                };
                chunk.set_block(lx, y, lz, WATER);
                if level > 0 {
                    let water = with_prop(WATER, "level", &level.to_string());
                    chunk.set_block_with_properties(lx, y, lz, water);
                }
                s.total.turned += 1;
                return;
            }
            Fate::Leaks if !here.source => {
                chunk.set_block(lx, y, lz, AIR);
                self.darken(x, y, z);
                s.total.dried += 1;
                return;
            }
            Fate::Leaks | Fate::Steps => {}
        }
        // A stair or a fence keeps its shape and loses its water.
        let block = chunk.get_block(lx, y, lz).unwrap_or(WATER);
        if s.kinds.of(block) == Kind::Waterlogs {
            let stored = stored_props(chunk, lx, y, lz);
            let mut dry = super::flood::waterlogged(block, stored.as_ref());
            if let fastnbt::Value::Compound(m) = &mut dry {
                m.insert("waterlogged".into(), fastnbt::Value::String("false".into()));
            }
            chunk.set_block_with_properties(lx, y, lz, BlockWithProperties::new(block, Some(dry)));
            s.total.dried += 1;
            return;
        }
        let mut beside = [None; 8];
        let around = SIDES
            .into_iter()
            .chain([(-1, -1), (1, -1), (-1, 1), (1, 1)]);
        for (slot, (dx, dz)) in beside.iter_mut().zip(around) {
            if !s.placed.contains(&(x + dx, y, z + dz)) {
                *slot = self.world.get_block(x + dx, y, z + dz);
            }
        }
        let wet_above = self.settle_cell(s, x, y + 1, z).amount > 0;
        let bank = beside.iter().flatten().find_map(|&b| {
            if MASONRY.contains(&b) {
                return Some(b);
            }
            natural(b).map(|b| {
                if wet_above && b == GRASS_BLOCK {
                    DIRT
                } else {
                    b
                }
            })
        });
        let foot = match bank {
            Some(_) => 1,
            None => FOOTING,
        };
        let fill = bank.unwrap_or_else(|| stone_at(x, z));
        for down in 0..foot {
            let at = y - down;
            if down > 0 && self.settle_cell(s, x, at, z).amount == 0 {
                break;
            }
            self.put(s, x, at, z, if down > 0 { STONE } else { fill });
            s.placed.insert((x, at, z));
        }
        if bank.is_some() {
            s.total.banks += 1;
        } else {
            s.total.stones += 1;
        }
        // No water falls over this edge now.
        for down in 1..=FACE {
            if !self.pale(x, y - down, z) {
                break;
            }
            // Water from beside may still hang there, and the ground may be hollow behind.
            let bare = SIDES.iter().any(|(dx, dz)| {
                let block = self.world.get_block(x + dx, y - down, z + dz);
                block.is_none_or(|b| b == AIR) && self.get_ground_level(x + dx, z + dz) < y - down
            });
            if bare {
                self.rock(x, y - down, z);
            }
        }
    }

    /// The pale ground of a fall beside a block that lost its water is bare rock.
    fn darken(&mut self, x: i32, y: i32, z: i32) {
        for (dx, dz) in SIDES {
            if self.pale(x + dx, y, z + dz) {
                self.rock(x + dx, y, z + dz);
            }
        }
    }

    fn pale(&self, x: i32, y: i32, z: i32) -> bool {
        let block = self.world.get_block(x, y, z);
        block.is_some_and(|b| crate::falls::PALE.contains(&b)) && self.fall_faces.contains(&(x, z))
    }

    fn rock(&mut self, x: i32, y: i32, z: i32) {
        let rock = crate::falls::wet_rock(x, y, z);
        self.set_block_absolute(rock, x, y, z, None, Some(&[]));
    }

    /// Another block in the place of water, and plain water where a water plant stood on or
    /// under it.
    fn put(&mut self, s: &mut Settler, x: i32, y: i32, z: i32, block: Block) {
        if block == AIR {
            self.darken(x, y, z);
        }
        let Some(chunk) = self
            .world
            .regions
            .get_mut(&(x >> 9, z >> 9))
            .and_then(|r| r.chunks.get_mut(x >> 4 & 31, z >> 4 & 31))
        else {
            return;
        };
        let (lx, lz) = ((x & 15) as u8, (z & 15) as u8);
        chunk.set_block(lx, y, lz, block);
        for step in [-1, 1] {
            let mut at = y + step;
            while let Some(b) = chunk.get_block(lx, at, lz) {
                if b == WATER || s.kinds.of(b) != Kind::Water {
                    break;
                }
                chunk.set_block(lx, at, lz, WATER);
                at += step;
            }
        }
        if chunk.get_block(lx, y + 1, lz) == Some(LILY_PAD) {
            chunk.set_block(lx, y + 1, lz, AIR);
        }
    }

    /// Keeps what the neighbours still to come need of a region about to be written.
    fn keep_edge(&mut self, s: &mut Settler, rx: i32, rz: i32) {
        let around = |(rx, rz): (i32, i32)| SIDES.map(|(dx, dz)| (rx + dx, rz + dz));
        let (x0, z0) = (rx * 512, rz * 512);
        let mut edge = Edge::default();
        for (i, n) in around((rx, rz)).into_iter().enumerate() {
            if s.done.contains(&n) {
                continue;
            }
            for k in 0..512 {
                let (x, z) = match i {
                    0 => (x0 + k, z0),
                    1 => (x0 + k, z0 + 511),
                    2 => (x0, z0 + k),
                    _ => (x0 + 511, z0 + k),
                };
                let base = self.get_ground_level(x, z) - DEEP;
                let mut cells: Vec<Cell> = (base..base + EDGE as i32)
                    .map(|y| self.settle_cell(s, x, y, z))
                    .collect();
                // A high fall as far up as its water stands.
                while cells.last().is_some_and(|c| c.amount > 0) {
                    let y = base + cells.len() as i32;
                    cells.push(self.settle_cell(s, x, y, z));
                }
                let cells = cells.into_boxed_slice();
                edge.insert((x, z), (base, cells));
            }
        }
        s.edges.insert((rx, rz), edge);
        let done = &s.done;
        s.edges
            .retain(|&r, _| !around(r).iter().all(|n| done.contains(n)));
    }

    /// Settles every region still in memory and says what was done.
    pub(crate) fn settle_resident(&mut self) {
        if self.settler.is_none() {
            return;
        }
        let mut keys: Vec<(i32, i32)> = self.world.regions.keys().copied().collect();
        keys.sort_unstable();
        for (rx, rz) in keys {
            self.settle_region(rx, rz);
        }
        let t = self.settler.as_ref().map(|s| s.total).unwrap_or_default();
        if t != Settled::default() {
            println!(
                "  Water made still: {} banks and beds closed, {} stones and {} lips where two levels meet, {} blocks lowered, {} dried, {} turned, {} fences and stairs filled, {} left.",
                t.banks, t.stones, t.lips, t.lowered, t.dried, t.turned, t.filled, t.left
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coordinate_system::cartesian::XZBBox;
    use crate::coordinate_system::geographic::LLBBox;

    fn editor(bbox: &XZBBox) -> WorldEditor<'_> {
        let ll = LLBBox::new(54.6, 9.9, 54.61, 9.91).unwrap();
        let mut e = WorldEditor::new(std::path::PathBuf::from("/dev/null/unused"), bbox, ll);
        e.set_settle();
        e
    }

    /// Stone up to -1, and on it or in it what the test wants.
    fn land<'a>(bbox: &'a XZBBox, top: impl Fn(i32, i32) -> Option<i32>) -> WorldEditor<'a> {
        let mut e = editor(bbox);
        for x in bbox.min_x()..=bbox.max_x() {
            for z in bbox.min_z()..=bbox.max_z() {
                let water = top(x, z);
                for y in -6..=0 {
                    let b = match water {
                        Some(t) if y > t => continue,
                        Some(t) if y > t - 3 => WATER,
                        None if y == 0 => GRASS_BLOCK,
                        _ => STONE,
                    };
                    e.set_block_absolute(b, x, y, z, None, Some(&[]));
                }
            }
        }
        e
    }

    fn moving(e: &WorldEditor, bbox: &XZBBox) -> Vec<(i32, i32, i32)> {
        let s = Settler::default();
        let mut out = Vec::new();
        for x in bbox.min_x()..=bbox.max_x() {
            for z in bbox.min_z()..=bbox.max_z() {
                for y in -8..=2 {
                    if fate(&mut |x, y, z| e.settle_cell(&s, x, y, z), x, y, z) != Fate::Still {
                        out.push((x, y, z));
                    }
                }
            }
        }
        out
    }

    #[test]
    fn a_river_step_becomes_stones_and_nothing_else_moves() {
        let bbox = XZBBox::rect_from_min_max(0, 0, 40, 20).unwrap();
        // A slanted step from 0 to -1 across a river 11 wide.
        let top = |x: i32, z: i32| (5..=15).contains(&z).then(|| -i32::from(x + z / 2 > 25));
        let mut e = land(&bbox, top);
        assert!(!moving(&e, &bbox).is_empty());
        e.settle_resident();
        assert_eq!(moving(&e, &bbox), []);
        let (mut stones, mut lips) = (0, 0);
        for x in 0..=40 {
            for z in 0..=20 {
                let b = e.world.get_block(x, 0, z);
                match top(x, z) {
                    None => assert_eq!(b, Some(GRASS_BLOCK), "the land at {x} {z}"),
                    Some(0) if b != Some(WATER) => stones += 1,
                    Some(0) => lips += i32::from(e.block_properties_absolute(x, 0, z).is_some()),
                    _ => {}
                }
            }
        }
        // The edge goes one block aside every second row: a corner and a straight each time.
        assert!((1..=8).contains(&stones), "{stones} stones");
        assert!((3..=11).contains(&lips), "{lips} lips");
    }

    #[test]
    fn a_high_fall_on_a_region_line_stays_in_either_order() {
        let bbox = XZBBox::rect_from_min_max(496, 0, 527, 15).unwrap();
        for order in [[0, 1], [1, 0]] {
            let mut e = editor(&bbox);
            for (x, z) in (496..=527).flat_map(|x| (0..=15).map(move |z| (x, z))) {
                // A river 120 blocks up in the east falls in front of the line at x 512.
                let top = if x < 512 { 0 } else { 119 };
                for y in -3..=top {
                    e.set_block_absolute(STONE, x, y, z, None, Some(&[]));
                }
                e.set_block_absolute(WATER, x, top + 1, z, None, Some(&[]));
                for y in 2..=120 {
                    if x == 511 {
                        let level = if y == 120 { "1" } else { "8" };
                        let water = with_prop(WATER, "level", level);
                        e.set_block_with_properties_absolute(water, x, y, z, None, Some(&[]));
                    }
                }
            }
            e.set_settle();
            for rx in order {
                e.settle_region(rx, 0);
                e.evict_region(rx, 0);
                if rx == order[0] {
                    let (x, y) = if rx == 0 { (512, 120) } else { (511, 60) };
                    e.settle_region(1 - rx, 0);
                    let water = e.check_for_block_absolute(x, y, 8, Some(&[WATER]), None);
                    assert!(water, "order {order:?}");
                    break;
                }
            }
        }
    }

    #[test]
    fn a_straight_step_has_no_stone() {
        let bbox = XZBBox::rect_from_min_max(0, 0, 40, 20).unwrap();
        let mut e = land(&bbox, |x, z| {
            (5..=15).contains(&z).then(|| -i32::from(x > 20))
        });
        e.settle_resident();
        assert_eq!(moving(&e, &bbox), []);
        for z in 5..=15 {
            assert_eq!(e.world.get_block(20, 0, z), Some(WATER));
            assert!(
                e.block_properties_absolute(20, 0, z).is_some(),
                "a lip at {z}"
            );
            assert!(e.block_properties_absolute(19, 0, z).is_none());
        }
    }

    #[test]
    fn a_still_lake_and_a_built_fall_stay() {
        let bbox = XZBBox::rect_from_min_max(0, 0, 20, 20).unwrap();
        let mut e = land(&bbox, |x, z| {
            ((4..=9).contains(&x) && (4..=9).contains(&z)).then_some(0)
        });
        // A lip and falling water into a pool.
        e.set_block_absolute(AIR, 11, 0, 6, None, Some(&[]));
        for (x, y, level) in [(10, 0, "1"), (11, 0, "2"), (11, -1, "8")] {
            e.set_block_with_properties_absolute(
                with_prop(WATER, "level", level),
                x,
                y,
                6,
                None,
                Some(&[]),
            );
        }
        e.set_block_absolute(WATER, 11, -2, 6, None, Some(&[]));
        assert_eq!(moving(&e, &bbox), []);
        let before: Vec<_> = (0..=20)
            .flat_map(|x| (0..=20).flat_map(move |z| (-6..=0).map(move |y| (x, y, z))))
            .map(|(x, y, z)| e.world.get_block(x, y, z))
            .collect();
        e.settle_resident();
        let after: Vec<_> = (0..=20)
            .flat_map(|x| (0..=20).flat_map(move |z| (-6..=0).map(move |y| (x, y, z))))
            .map(|(x, y, z)| e.world.get_block(x, y, z))
            .collect();
        assert!(before == after);
    }

    #[test]
    fn a_hole_in_the_bed_is_closed_and_unfed_water_goes() {
        let bbox = XZBBox::rect_from_min_max(0, 0, 20, 20).unwrap();
        let mut e = land(&bbox, |x, z| {
            ((4..=9).contains(&x) && (4..=9).contains(&z)).then_some(0)
        });
        e.set_block_absolute(AIR, 6, -3, 6, None, Some(&[]));
        e.set_block_with_properties_absolute(with_prop(WATER, "level", "3"), 15, 1, 15, None, None);
        e.settle_resident();
        assert_eq!(moving(&e, &bbox), []);
        assert_eq!(e.world.get_block(6, 0, 6), Some(WATER));
        assert!(e.world.get_block(6, -2, 6).is_some_and(|b| b != WATER));
        assert_eq!(e.world.get_block(15, 1, 15), None);
    }

    #[test]
    fn a_fountain_keeps_its_spouts() {
        let bbox = XZBBox::rect_from_min_max(0, 0, 20, 20).unwrap();
        let mut e = land(&bbox, |x, z| {
            ((4..=12).contains(&x) && (4..=12).contains(&z)).then_some(0)
        });
        e.set_block_absolute(STONE, 8, 0, 8, None, Some(&[]));
        e.set_block_absolute(COBBLESTONE_WALL, 8, 1, 8, None, None);
        for (dx, dz) in SIDES {
            let spout = with_prop(WATER, "level", "8");
            e.set_block_with_properties_absolute(spout, 8 + dx, 1, 8 + dz, None, None);
        }
        e.settle_resident();
        assert_eq!(moving(&e, &bbox), []);
        for (dx, dz) in SIDES {
            assert_eq!(e.world.get_block(8 + dx, 1, 8 + dz), Some(WATER));
        }
    }

    #[test]
    fn a_fence_between_two_waters_fills_and_one_at_the_bank_stays_dry() {
        let bbox = XZBBox::rect_from_min_max(0, 0, 20, 20).unwrap();
        let mut e = land(&bbox, |x, z| {
            ((4..=12).contains(&x) && (4..=12).contains(&z)).then_some(0)
        });
        for (x, z) in [(8, 8), (13, 8)] {
            e.set_block_absolute(OAK_FENCE, x, 0, z, None, Some(&[]));
        }
        e.set_block_absolute(STONE, 8, -1, 8, None, Some(&[]));
        e.settle_resident();
        assert_eq!(moving(&e, &bbox), []);
        let wet = |x| match e.block_properties_absolute(x, 0, 8) {
            Some(fastnbt::Value::Compound(m)) => m.contains_key("waterlogged"),
            _ => false,
        };
        assert!(wet(8) && !wet(13));
    }

    #[test]
    fn leaves_keep_their_water() {
        let bbox = XZBBox::rect_from_min_max(0, 0, 20, 20).unwrap();
        let mut e = land(&bbox, |_, _| None);
        e.set_block_with_properties_absolute(
            with_prop(OAK_LEAVES, "waterlogged", "true"),
            8,
            1,
            8,
            None,
            None,
        );
        assert_eq!(moving(&e, &bbox), []);
    }

    #[test]
    fn regions_written_one_by_one_leave_no_leak_at_their_border() {
        let bbox = XZBBox::rect_from_min_max(480, 0, 543, 20).unwrap();
        // The step runs along the border itself: the higher water ends at x = 511.
        for order in [[0, 1], [1, 0]] {
            let mut e = land(&bbox, |x, z| {
                (5..=15).contains(&z).then(|| -i32::from(x > 511))
            });
            let mut written = FnvHashMap::default();
            for rx in order {
                e.settle_region(rx, 0);
                let r = e.world.regions.remove(&(rx, 0)).unwrap();
                written.insert((rx, 0), r);
            }
            for (k, r) in written {
                e.world.regions.insert(k, r);
            }
            assert_eq!(moving(&e, &bbox), [], "order {order:?}");
            assert!(e.block_properties_absolute(511, 0, 10).is_some(), "a lip");
            assert_eq!(e.world.get_block(512, -1, 10), Some(WATER));
        }
    }

    #[test]
    fn a_step_across_the_border_is_one_lip_in_any_order() {
        let bbox = XZBBox::rect_from_min_max(480, 0, 543, 20).unwrap();
        for order in [[0, 1], [1, 0]] {
            let mut e = land(&bbox, |x, z| {
                (490..=530).contains(&x).then(|| -i32::from(z > 10))
            });
            for rx in order {
                e.settle_region(rx, 0);
            }
            assert_eq!(moving(&e, &bbox), [], "order {order:?}");
            for x in 490..=530 {
                assert_eq!(e.world.get_block(x, 0, 10), Some(WATER), "{x}");
                assert!(
                    e.block_properties_absolute(x, 0, 10).is_some(),
                    "a lip at {x}"
                );
            }
        }
    }

    #[test]
    fn a_curtain_falls_to_the_water_or_goes_whole() {
        let bbox = XZBBox::rect_from_min_max(0, 0, 20, 20).unwrap();
        for wet_foot in [true, false] {
            let mut e = land(&bbox, |x, z| {
                ((4..=9).contains(&x) && (4..=9).contains(&z)).then_some(0)
            });
            // A shaft of 60 beside the lake, and falling water in its upper part only.
            for y in -62..=0 {
                for (x, z) in [(11, 6), (12, 6), (10, 6), (11, 5), (11, 7)] {
                    e.set_block_absolute(STONE, x, y, z, None, Some(&[]));
                }
                if y > -60 {
                    e.set_block_absolute(AIR, 11, y, 6, None, Some(&[]));
                }
            }
            if wet_foot {
                e.set_block_absolute(WATER, 11, -59, 6, None, Some(&[]));
            }
            for (x, y, level) in [(10, 0, "1"), (11, 0, "2")]
                .into_iter()
                .chain((-20..0).map(|y| (11, y, "8")))
            {
                e.set_block_with_properties_absolute(
                    with_prop(WATER, "level", level),
                    x,
                    y,
                    6,
                    None,
                    Some(&[]),
                );
            }
            e.settle_resident();
            assert_eq!(moving(&e, &bbox), []);
            let middle = e.world.get_block(11, -40, 6);
            assert_eq!(middle, wet_foot.then_some(WATER));
            assert_eq!(e.world.get_block(11, -10, 6), wet_foot.then_some(WATER));
        }
    }
}
