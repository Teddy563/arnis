//! A stronghold as players know it from the game, for worlds whose game cannot place its own
//! (Bedrock Edition, Java 1.20.1). `plan` is a pure function of a seed and a box; `write` puts the part
//! inside given columns into the world.
//!
//! Sources, page "Stronghold" on minecraft.wiki:
//! - it starts with spiral stairs that lead down to a five-way crossing, rooms follow at random;
//! - no room lies farther than 112 blocks from the start; no library within four rooms of it, no portal room
//!   within five; exactly one portal room, with a grate for a door and whole walls;
//! - the most rooms of each kind (`most`); how often a side exit of a corridor or crossing is open;
//! - doors stand only in entrances: an opening twice as often as a grate, a wooden or an iron door;
//! - filler corridors run from an exit without a room to the wall of another room, or end blind.
//!
//! Loot tables: names of the game's data files `loot_table/chests/stronghold_*.json`.
//! The rooms themselves: `rooms.rs`, with sources of their own.
//!
//! Our own design, as the wiki gives nothing: the order in which exits are served, how likely each kind of
//! room is, the preference for turns after a straight run, the number of rooms, the length of blind
//! corridors, when a filler breaks into a room, and the free rock before the start's entrance, where a way
//! down from the land can be dug.

mod rooms;

use super::Bbox;
use crate::block_definitions::{Block, BlockWithProperties};
use crate::world_editor::WorldEditor;
use fastnbt::Value;
use rooms::{Blocks, Way};
use std::collections::{BTreeMap, HashMap};
use std::sync::LazyLock;

/// No room reaches farther from the start than this, along x or z.
const REACH: i32 = 112;
const LAYOUTS: u64 = 64;
/// A layout this large, with a library and two storeys, is taken at once.
const ENOUGH: usize = 25;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub enum Kind {
    Corridor,
    TurnLeft,
    TurnRight,
    SpiralStairs,
    StraightStairs,
    FiveWay,
    Prison,
    Altar,
    Plain,
    Fountain,
    Pillar,
    Store,
    LibraryLarge,
    LibrarySmall,
    Portal,
    Filler,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Door {
    Opening,
    Grates,
    Wood,
    Iron,
}

/// What a block holds besides its states.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Extra {
    None,
    /// A chest filled from `chests/<name>`.
    Loot(&'static str),
    Silverfish,
}

/// A block by its Java name and states.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Cell {
    pub name: &'static str,
    pub states: Vec<(&'static str, &'static str)>,
    pub extra: Extra,
}

impl Cell {
    fn new(name: &'static str) -> Self {
        Cell {
            name,
            states: Vec::new(),
            extra: Extra::None,
        }
    }

    fn with(mut self, key: &'static str, value: &'static str) -> Self {
        self.states.push((key, value));
        self
    }
}

#[derive(Clone, Debug)]
pub struct Room {
    pub kind: Kind,
    pub bb: Bbox,
    /// Rooms between this one and the start; the start has 0.
    pub depth: u32,
    pub door: Door,
    /// Where (0, 0, 0) of the room's own frame lies.
    origin: (i32, i32, i32),
    /// The way one walks in, along x and z.
    heading: (i32, i32),
    /// Which exits of `rooms::exits` are open, one bit each.
    open: u8,
    /// Rooms in a row without a change of direction.
    run: u32,
}

impl Room {
    /// The room of `kind` entered at `entry`, the floor block in the middle of its entrance.
    fn new(kind: Kind, entry: (i32, i32, i32), heading: (i32, i32)) -> Room {
        let (w, h, l, c, base) = rooms::size(kind);
        let mut room = Room {
            kind,
            bb: bbox((0, 0, 0), (0, 0, 0)),
            depth: 0,
            door: Door::Opening,
            origin: (0, 0, 0),
            heading,
            open: 0,
            run: 0,
        };
        let from = room.at(c, base, 0);
        room.origin = (entry.0 - from.0, entry.1 - from.1, entry.2 - from.2);
        room.bb = bbox(room.at(0, 0, 0), room.at(w - 1, h - 1, l - 1));
        room
    }

    /// Unit step from the left wall to the right one. As the wiki's plans have it, a room entered
    /// north- or eastwards is the mirror image of one entered south- or westwards.
    fn across(&self) -> (i32, i32) {
        if self.heading.0 == 0 {
            (-1, 0)
        } else {
            (0, -1)
        }
    }

    fn at(&self, c: i32, h: i32, f: i32) -> (i32, i32, i32) {
        let (a, d) = (self.across(), self.heading);
        (
            self.origin.0 + c * a.0 + f * d.0,
            self.origin.1 + h,
            self.origin.2 + c * a.1 + f * d.1,
        )
    }

    fn step(&self, way: Way) -> (i32, i32) {
        let (a, d) = (self.across(), self.heading);
        match way {
            Way::Fwd => d,
            Way::Back => (-d.0, -d.1),
            Way::Left => (-a.0, -a.1),
            Way::Right => a,
        }
    }

    fn compass(&self, way: Way) -> &'static str {
        match self.step(way) {
            (0, -1) => "north",
            (0, _) => "south",
            (1, _) => "east",
            _ => "west",
        }
    }
}

pub struct Plan {
    /// In the order they were placed; the start is the first.
    pub rooms: Vec<Room>,
    pub blocks: BTreeMap<(i32, i32, i32), Cell>,
    /// The box round everything.
    pub bb: Bbox,
    pub portal: Bbox,
    /// Middle of the 5 by 5 columns before the start's entrance that no room touches from this floor up.
    pub way_in: (i32, i32, i32),
}

fn bbox(a: (i32, i32, i32), b: (i32, i32, i32)) -> Bbox {
    Bbox {
        x0: a.0.min(b.0),
        y0: a.1.min(b.1),
        z0: a.2.min(b.2),
        x1: a.0.max(b.0),
        y1: a.1.max(b.1),
        z1: a.2.max(b.2),
    }
}

fn meets(a: &Bbox, b: &Bbox) -> bool {
    a.x0 <= b.x1 && b.x0 <= a.x1 && a.y0 <= b.y1 && b.y0 <= a.y1 && a.z0 <= b.z1 && b.z0 <= a.z1
}

fn within(a: &Bbox, b: &Bbox) -> bool {
    a.x0 >= b.x0 && a.x1 <= b.x1 && a.y0 >= b.y0 && a.y1 <= b.y1 && a.z0 >= b.z0 && a.z1 <= b.z1
}

/// SplitMix64's finishing steps (Steele, Lea, Flood: "Fast Splittable Pseudorandom Number Generators").
fn mix(mut v: u64) -> u64 {
    v = v.wrapping_add(0x9E37_79B9_7F4A_7C15);
    v = (v ^ (v >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    v = (v ^ (v >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    v ^ (v >> 31)
}

/// A number for a place; `salt` keeps different questions apart.
fn hash(seed: u64, at: (i32, i32, i32), salt: u64) -> u64 {
    [at.0, at.1, at.2]
        .iter()
        .fold(mix(seed ^ mix(salt)), |h, v| mix(h ^ *v as u32 as u64))
}

struct Dice(u64);

impl Dice {
    /// 0 to `n` - 1.
    fn roll(&mut self, n: usize) -> usize {
        self.0 = mix(self.0);
        (self.0 % n as u64) as usize
    }
}

/// An open exit with nothing behind it yet.
#[derive(Clone)]
struct Exit {
    /// Floor block in the middle of the opening, in the wall of `room`.
    at: (i32, i32, i32),
    way: (i32, i32),
    room: usize,
}

/// The most rooms of a kind in one stronghold, start and first crossing included.
fn most(kind: Kind) -> usize {
    match kind {
        Kind::SpiralStairs => 6,
        Kind::StraightStairs | Kind::Prison | Kind::FiveWay => 5,
        Kind::Altar => 4,
        Kind::Plain | Kind::Fountain | Kind::Pillar | Kind::Store => 6,
        Kind::LibraryLarge | Kind::LibrarySmall => 2,
        Kind::Portal => 1,
        Kind::Corridor | Kind::TurnLeft | Kind::TurnRight | Kind::Filler => usize::MAX,
    }
}

/// Kinds that share one limit.
fn family(kind: Kind) -> Kind {
    match kind {
        Kind::Fountain | Kind::Pillar | Kind::Store => Kind::Plain,
        Kind::LibrarySmall => Kind::LibraryLarge,
        other => other,
    }
}

/// How likely each kind is to be tried first behind an exit; our own numbers.
const ODDS: [(Kind, usize); 12] = [
    (Kind::Corridor, 20),
    (Kind::TurnLeft, 11),
    (Kind::TurnRight, 11),
    (Kind::SpiralStairs, 8),
    (Kind::StraightStairs, 8),
    (Kind::FiveWay, 9),
    (Kind::Prison, 10),
    (Kind::Altar, 9),
    // Stands for the four variants.
    (Kind::Plain, 18),
    (Kind::LibraryLarge, 14),
    (Kind::LibrarySmall, 1),
    (Kind::Portal, 14),
];

struct Layout<'a> {
    rooms: Vec<Room>,
    exits: Vec<Exit>,
    dice: Dice,
    allowed: Bbox,
    free: &'a dyn Fn(&Bbox) -> bool,
    /// Kept clear for the way in.
    kept: Bbox,
}

impl Layout<'_> {
    fn fits(&self, bb: &Bbox) -> bool {
        within(bb, &self.allowed)
            && !meets(bb, &self.kept)
            && self.rooms.iter().all(|r| !meets(&r.bb, bb))
            && (self.free)(bb)
    }

    fn add(&mut self, mut room: Room, depth: u32, run: u32) {
        (room.depth, room.run) = (depth, run);
        room.door = match room.kind {
            Kind::Portal => Door::Grates,
            _ if depth == 0 => Door::Opening,
            _ => [
                Door::Opening,
                Door::Opening,
                Door::Grates,
                Door::Wood,
                Door::Iron,
            ][self.dice.roll(5)],
        };
        let index = self.rooms.len();
        for (i, &(c, f, base, way)) in rooms::exits(room.kind).iter().enumerate() {
            let way = room.step(way);
            let open = match (room.kind, i) {
                (Kind::Corridor, 1 | 2) => self.dice.roll(2) == 0,
                (Kind::FiveWay, 3 | 4) if way.0 + way.1 > 0 => self.dice.roll(3) < 2,
                (Kind::FiveWay, 1..) => self.dice.roll(2) == 0,
                _ => true,
            };
            if open {
                room.open |= 1 << i;
                self.exits.push(Exit {
                    at: room.at(c, base, f),
                    way,
                    room: index,
                });
            }
        }
        self.rooms.push(room);
    }

    fn count(&self, kind: Kind) -> usize {
        let of = family(kind);
        self.rooms.iter().filter(|r| family(r.kind) == of).count()
    }

    fn try_room(&mut self, kind: Kind, exit: &Exit) -> bool {
        let before = &self.rooms[exit.room];
        let run = if before.heading == exit.way {
            before.run + 1
        } else {
            0
        };
        let depth = before.depth + 1;
        let too_near = match family(kind) {
            Kind::LibraryLarge => depth <= 4,
            Kind::Portal => depth <= 5,
            _ => false,
        };
        if too_near || self.count(kind) >= most(kind) {
            return false;
        }
        let kind = if kind == Kind::Plain {
            [Kind::Plain, Kind::Fountain, Kind::Pillar, Kind::Store][self.dice.roll(4)]
        } else {
            kind
        };
        let entry = (exit.at.0 + exit.way.0, exit.at.1, exit.at.2 + exit.way.1);
        let room = Room::new(kind, entry, exit.way);
        if !self.fits(&room.bb) {
            return kind == Kind::LibraryLarge && self.try_room(Kind::LibrarySmall, exit);
        }
        self.add(room, depth, run);
        true
    }

    /// Puts a room behind the exit, or says that none fits.
    fn serve(&mut self, exit: &Exit) -> bool {
        let long = self.rooms[exit.room].run >= 2;
        let mut left: Vec<(Kind, usize)> = ODDS
            .iter()
            .map(|&(k, n)| match k {
                Kind::TurnLeft | Kind::TurnRight if long => (k, n * 4),
                Kind::Corridor if long => (k, 1),
                _ => (k, n),
            })
            .collect();
        while !left.is_empty() {
            let mut at = self.dice.roll(left.iter().map(|k| k.1).sum());
            let pick = left
                .iter()
                .position(|k| match at.checked_sub(k.1) {
                    Some(rest) => {
                        at = rest;
                        false
                    }
                    None => true,
                })
                .unwrap_or(0);
            let (kind, _) = left.remove(pick);
            if self.try_room(kind, exit) {
                return true;
            }
        }
        false
    }
}

/// The columns before the start's entrance, from its floor to the sky.
fn shaft(start: &Room) -> Bbox {
    let (_, h, _, c, base) = rooms::size(start.kind);
    let mut bb = bbox(start.at(c - 2, base, -5), start.at(c + 2, h, -1));
    bb.y1 = i32::MAX;
    bb
}

/// One attempt; the exits without a room come back beside the layout.
fn lay_out<'a>(
    seed: u64,
    allowed: Bbox,
    free: &'a dyn Fn(&Bbox) -> bool,
) -> Option<(Layout<'a>, Vec<Exit>)> {
    let mut dice = Dice(seed);
    let heading = [(0, -1), (0, 1), (1, 0), (-1, 0)][dice.roll(4)];
    let start = (
        (allowed.x0 + allowed.x1) / 2,
        allowed.y1 - 4,
        (allowed.z0 + allowed.z1) / 2,
    );
    let first = Room::new(Kind::SpiralStairs, start, heading);
    let near = Bbox {
        x0: allowed.x0.max(start.0 - REACH),
        x1: allowed.x1.min(start.0 + REACH),
        z0: allowed.z0.max(start.2 - REACH),
        z1: allowed.z1.min(start.2 + REACH),
        ..allowed
    };
    let mut plan = Layout {
        rooms: Vec::new(),
        exits: Vec::new(),
        dice,
        allowed: near,
        free,
        kept: shaft(&first),
    };
    let floor = Bbox {
        y1: plan.kept.y0,
        ..plan.kept
    };
    if !within(&floor, &near) || !free(&floor) || !plan.fits(&first.bb) {
        return None;
    }
    plan.add(first, 0, 0);
    let exit = plan.exits.pop()?;
    if !plan.try_room(Kind::FiveWay, &exit) {
        return None;
    }
    let goal = 35 + plan.dice.roll(26);
    let mut blind = Vec::new();
    while !plan.exits.is_empty() && plan.rooms.len() < goal {
        let pick = plan.dice.roll(plan.exits.len());
        let exit = plan.exits.swap_remove(pick);
        if !plan.serve(&exit) {
            blind.push(exit);
        }
    }
    blind.append(&mut plan.exits);
    if plan.count(Kind::Portal) == 0 {
        let at = (0..blind.len()).find(|&i| plan.try_room(Kind::Portal, &blind[i]))?;
        blind.remove(at);
    }
    Some((plan, blind))
}

/// Corridors behind the exits that got no room: to the next room's wall and through it where there is
/// free floor at the same height, else a few steps to a blind end.
fn fill(plan: &mut Layout, blind: &[Exit], seed: u64, out: &mut Blocks) {
    const FARTHEST: i32 = 8;
    for exit in blind {
        let (x, y, z) = exit.at;
        let (dx, dz) = exit.way;
        let side = (-dz, dx);
        let spot = |along: i32, across: i32, h: i32| {
            (
                x + dx * along + side.0 * across,
                y + h,
                z + dz * along + side.1 * across,
            )
        };
        let slice = |from: i32, to: i32| bbox(spot(from, -2, 0), spot(to, 2, 4));
        let clear = (1..=FARTHEST)
            .take_while(|&k| plan.fits(&slice(k, k)))
            .count() as i32;
        let wall = clear + 1;
        let closed = |k: i32, out: &Blocks| {
            (-1..=1).all(|c| {
                (1..=3).all(|h| {
                    out.get(&spot(k, c, h))
                        .is_some_and(|b| b.name.ends_with("stone_bricks"))
                })
            })
        };
        let walkable = |k: i32, out: &Blocks| {
            (-1..=1).all(|c| {
                (1..=3).all(|h| out.get(&spot(k, c, h)).is_some_and(|b| b.name == "air"))
                    && out
                        .get(&spot(k, c, 0))
                        .is_some_and(|b| b.name.ends_with("stone_bricks"))
            })
        };
        let middle = spot(wall, 0, 1);
        let whole = plan
            .rooms
            .iter()
            .find(|r| within(&bbox(middle, middle), &r.bb))
            .is_none_or(|r| matches!(r.kind, Kind::Portal | Kind::Prison));
        let through = clear < FARTHEST && !whole && closed(wall, out) && walkable(wall + 1, out);
        let long = if through {
            clear
        } else {
            clear.min(1 + plan.dice.roll(4) as i32)
        };
        let mut ring = |k: i32, open: bool| {
            for c in -2..=2i32 {
                for h in 0..=4 {
                    let at = spot(k, c, h);
                    let hole = open && c.abs() < 2 && (1..4).contains(&h);
                    let cell = if hole {
                        Cell::new("air")
                    } else {
                        rooms::brick(seed, at)
                    };
                    out.insert(at, cell);
                }
            }
        };
        for k in 1..=long {
            ring(k, through || k < long);
        }
        if through || long == 0 {
            for c in -1..=1 {
                for h in 1..=3 {
                    if through {
                        out.insert(spot(wall, c, h), Cell::new("air"));
                    } else {
                        let at = spot(0, c, h);
                        out.insert(at, rooms::brick(seed, at));
                    }
                }
            }
        }
        if long > 0 {
            let mut filler = Room::new(Kind::Filler, spot(1, 0, 0), exit.way);
            filler.bb = slice(1, long);
            filler.depth = plan.rooms[exit.room].depth + 1;
            plan.rooms.push(filler);
        }
    }
}

/// The stronghold of `seed` inside `allowed`, or None where the box has no room for one. The start lies
/// under the middle of the box's top.
#[allow(dead_code)] // for the caller that wires it in
pub fn plan(seed: u64, allowed: Bbox) -> Option<Plan> {
    plan_where(seed, allowed, &|_| true)
}

/// Like `plan`, asking `free` for each room's box: false where the sea, a street, a building or a tunnel
/// is in or beside it. `free` must give the same answer whichever part of the world is being written.
pub fn plan_where(seed: u64, allowed: Bbox, free: &dyn Fn(&Bbox) -> bool) -> Option<Plan> {
    let mut best: Option<(Layout, Vec<Exit>)> = None;
    for attempt in 0..LAYOUTS {
        let Some(found) = lay_out(hash(seed, (0, 0, 0), 100 + attempt), allowed, free) else {
            continue;
        };
        let rooms = &found.0.rooms;
        let floors = |bottom: i32| rooms[0].bb.y0 - bottom >= 6;
        let good = rooms.len() >= ENOUGH
            && found.0.count(Kind::LibraryLarge) > 0
            && rooms.iter().any(|r| floors(r.bb.y0));
        if good || best.as_ref().is_none_or(|b| b.0.rooms.len() < rooms.len()) {
            best = Some(found);
        }
        if good {
            break;
        }
    }
    let (mut plan, blind) = best?;
    let mut blocks = Blocks::new();
    for room in &plan.rooms {
        rooms::draw(room, seed, &mut blocks);
    }
    fill(&mut plan, &blind, seed, &mut blocks);
    rooms::join(&mut blocks);
    let portal = plan.rooms.iter().find(|r| r.kind == Kind::Portal)?.bb;
    let bb = plan.rooms.iter().fold(portal, |a, r| Bbox {
        x0: a.x0.min(r.bb.x0),
        y0: a.y0.min(r.bb.y0),
        z0: a.z0.min(r.bb.z0),
        x1: a.x1.max(r.bb.x1),
        y1: a.y1.max(r.bb.y1),
        z1: a.z1.max(r.bb.z1),
    });
    let kept = plan.kept;
    Some(Plan {
        way_in: (kept.x0 + 2, kept.y0, kept.z0 + 2),
        rooms: plan.rooms,
        blocks,
        bb,
        portal,
    })
}

/// The program's block of a Java name.
fn block(name: &str) -> Option<Block> {
    static BY_NAME: LazyLock<HashMap<String, Block>> = LazyLock::new(|| {
        let mut names = HashMap::new();
        for id in 0..crate::block_definitions::FIRST_DRAWN_ID {
            let block = Block::from_raw_id(id);
            if let Some(name) = block.try_name() {
                names.entry(name.to_string()).or_insert(block);
            }
        }
        names
    });
    BY_NAME.get(name).copied()
}

fn text(v: &str) -> Value {
    Value::String(v.to_string())
}

fn with_states(cell: &Cell) -> Option<BlockWithProperties> {
    let states = cell.states.iter().map(|(k, v)| (k.to_string(), text(v)));
    let states = (!cell.states.is_empty()).then(|| Value::Compound(states.collect()));
    Some(BlockWithProperties::new(block(cell.name)?, states))
}

/// Writes the plan's blocks in the columns (min_x, max_x, min_z, max_z), ends included.
pub fn write(editor: &mut WorldEditor, plan: &Plan, columns: (i32, i32, i32, i32)) {
    let (min_x, max_x, min_z, max_z) = columns;
    for (&(x, y, z), cell) in plan
        .blocks
        .range((min_x, i32::MIN, i32::MIN)..=(max_x, i32::MAX, i32::MAX))
        .filter(|((_, _, z), _)| (min_z..=max_z).contains(z))
    {
        if cell.name == "air" {
            editor.clear_block_absolute(x, y, z);
            continue;
        }
        let Some(b) = with_states(cell) else {
            continue;
        };
        editor.set_block_with_properties_absolute(b.clone(), x, y, z, None, Some(&[]));
        let entity = match cell.extra {
            Extra::None => continue,
            Extra::Loot(table) => HashMap::from([
                ("id".to_string(), text("minecraft:chest")),
                (
                    "LootTable".to_string(),
                    text(&format!("minecraft:chests/{table}")),
                ),
                (
                    "LootTableSeed".to_string(),
                    Value::Long(hash(0, (x, y, z), 6) as i64),
                ),
            ]),
            Extra::Silverfish => {
                let mob = HashMap::from([("id".to_string(), text("minecraft:silverfish"))]);
                let data = HashMap::from([("entity".to_string(), Value::Compound(mob))]);
                HashMap::from([
                    ("id".to_string(), text("minecraft:mob_spawner")),
                    ("SpawnData".to_string(), Value::Compound(data)),
                ])
            }
        };
        editor.set_block_entity_compound_absolute(b, x, y, z, entity);
    }
}

#[cfg(test)]
mod tests;
