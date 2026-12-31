//! Villagers, chosen per 64x64 cell of the world grid: each gets a bed that can be
//! walked to from the street and back, on any storey, a job block and a fixed profession.
//!
//! A cell lies wholly in one region, so a tile or piece decides it alone.

use crate::block_definitions::*;
use crate::deterministic_rng::coord_rng;
use crate::element_processing::structure_kit::with_props;
use crate::element_processing::subprocessor::interior::uses::{Goods, Use};
use crate::world_editor::WorldEditor;
use fastnbt::{IntArray, Value};
use fnv::{FnvHashMap, FnvHashSet};
use rand::RngExt;
use std::collections::{BTreeMap, HashMap, VecDeque};

/// The square a villager count is made for.
const CELL: i32 = 64;
/// Villagers per cell at 100 %.
const PER_CELL: f64 = 4.0;
/// Above this many homes a village gets fewer per cell.
const MANY_HOMES: f64 = 120.0;
/// How far a farmer's field and a fisherman's water may lie.
const NEAR: i32 = 48;

type Xz = (i32, i32);
const SIDES: [Xz; 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Job {
    Armorer,
    Butcher,
    Cartographer,
    Cleric,
    Farmer,
    Fisherman,
    Fletcher,
    Leatherworker,
    Librarian,
    Mason,
    Nitwit,
    Shepherd,
    Toolsmith,
    Weaponsmith,
}

/// Jobs of those without a mapped workplace, with their weights.
const HOME_JOBS: [(Job, u32); 11] = [
    (Job::Farmer, 40),
    (Job::Shepherd, 12),
    (Job::Fletcher, 10),
    (Job::Mason, 8),
    (Job::Fisherman, 8),
    (Job::Toolsmith, 6),
    (Job::Butcher, 5),
    (Job::Leatherworker, 5),
    (Job::Librarian, 3),
    (Job::Cartographer, 2),
    (Job::Nitwit, 3),
];

impl Job {
    pub fn name(self) -> &'static str {
        match self {
            Job::Armorer => "armorer",
            Job::Butcher => "butcher",
            Job::Cartographer => "cartographer",
            Job::Cleric => "cleric",
            Job::Farmer => "farmer",
            Job::Fisherman => "fisherman",
            Job::Fletcher => "fletcher",
            Job::Leatherworker => "leatherworker",
            Job::Librarian => "librarian",
            Job::Mason => "mason",
            Job::Nitwit => "nitwit",
            Job::Shepherd => "shepherd",
            Job::Toolsmith => "toolsmith",
            Job::Weaponsmith => "weaponsmith",
        }
    }

    /// The work block; a nitwit has none.
    pub fn block(self) -> Option<Block> {
        Some(match self {
            Job::Armorer => BLAST_FURNACE,
            Job::Butcher => SMOKER,
            Job::Cartographer => CARTOGRAPHY_TABLE,
            Job::Cleric => BREWING_STAND,
            Job::Farmer => COMPOSTER,
            Job::Fisherman => BARREL,
            Job::Fletcher => FLETCHING_TABLE,
            Job::Leatherworker => WATER_CAULDRON,
            Job::Librarian => LECTERN,
            Job::Mason => STONECUTTER,
            Job::Nitwit => return None,
            Job::Shepherd => LOOM,
            Job::Toolsmith => SMITHING_TABLE,
            Job::Weaponsmith => GRINDSTONE,
        })
    }

    /// The job a mapped workplace gives: its building's tags and what the ground floor is
    /// used for.
    pub fn of_workplace(tags: &HashMap<String, String>, use_: Option<Use>, id: u64) -> Option<Job> {
        let tag = |k: &str| tags.get(k).map(String::as_str).unwrap_or_default();
        let by_tags = match (tag("shop"), tag("craft"), tag("amenity")) {
            ("butcher", _, _) => Some(Job::Butcher),
            (_, _, "place_of_worship" | "pharmacy" | "doctors") => Some(Job::Cleric),
            (_, _, "library" | "school" | "townhall") | ("books", _, _) => Some(Job::Librarian),
            (_, "blacksmith" | "metal_construction", _) | ("car_repair", _, _) => {
                Some([Job::Armorer, Job::Weaponsmith, Job::Toolsmith][(id % 3) as usize])
            }
            ("hardware" | "doityourself", _, _) | (_, "carpenter" | "joiner", _) => {
                Some(Job::Toolsmith)
            }
            ("building_materials", _, _) | (_, "stonemason" | "sculptor" | "tiler", _) => {
                Some(Job::Mason)
            }
            ("clothes" | "tailor" | "fabric", _, _) | (_, "weaver" | "dressmaker", _) => {
                Some(Job::Shepherd)
            }
            ("shoes" | "leather", _, _) | (_, "shoemaker" | "saddler", _) => {
                Some(Job::Leatherworker)
            }
            ("fishing" | "seafood", _, _) | (_, "boatbuilder", _) => Some(Job::Fisherman),
            ("farm" | "greengrocer" | "bakery", _, _) => Some(Job::Farmer),
            ("hunting" | "archery", _, _) => Some(Job::Fletcher),
            ("travel_agency", _, _) | (_, _, "post_office") => Some(Job::Cartographer),
            _ => None,
        };
        by_tags
            .or_else(|| match tag("building") {
                "farm" | "barn" => Some(Job::Farmer),
                "church" | "chapel" | "mosque" | "temple" | "cathedral" => Some(Job::Cleric),
                "school" => Some(Job::Librarian),
                _ => None,
            })
            .or(match use_? {
                Use::Shop(Goods::Butcher) => Some(Job::Butcher),
                Use::Shop(Goods::Bakery | Goods::Grocery) => Some(Job::Farmer),
                Use::Shop(Goods::Books) | Use::School | Use::Library => Some(Job::Librarian),
                Use::Shop(Goods::Clothes) => Some(Job::Shepherd),
                Use::Shop(Goods::Hardware) | Use::Workshop => Some(Job::Toolsmith),
                Use::Shop(Goods::Pharmacy) | Use::Clinic | Use::Worship(_) => Some(Job::Cleric),
                Use::Barn => Some(Job::Farmer),
                _ => None,
            })
    }
}

/// What the village pass keeps of a building until everything stands.
#[derive(Clone, Debug)]
pub struct House {
    pub id: u64,
    /// The ground floor's slab.
    pub floor_y: i32,
    /// The slabs of the storeys people live on, lowest first.
    pub homes: Vec<i32>,
    pub cells: Vec<Xz>,
    /// Each door's cell just inside, and the way in.
    pub doors: Vec<(Xz, Xz)>,
    /// A block of flats, not one home.
    pub flats: bool,
    pub job: Option<Job>,
}

impl House {
    fn middle(&self) -> Xz {
        let (mut x0, mut x1, mut z0, mut z1) = (i32::MAX, i32::MIN, i32::MAX, i32::MIN);
        for &(x, z) in &self.cells {
            (x0, x1) = (x0.min(x), x1.max(x));
            (z0, z1) = (z0.min(z), z1.max(z));
        }
        ((x0 + x1) / 2, (z0 + z1) / 2)
    }
}

/// Whether a villager walks through a block of this name, feet or head.
fn passes(name: &str) -> bool {
    matches!(
        name,
        "air"
            | "light"
            | "torch"
            | "wall_torch"
            | "short_grass"
            | "tall_grass"
            | "fern"
            | "dead_bush"
            | "wheat"
            | "carrots"
            | "potatoes"
            | "beetroots"
            | "dandelion"
            | "poppy"
            | "cornflower"
            | "allium"
            | "azure_bluet"
            | "oxeye_daisy"
            | "blue_orchid"
    ) || name.ends_with("_carpet")
        || (name.ends_with("_door") && name != "iron_door")
}

/// Whether feet find hold on a block of this name.
fn holds(name: &str) -> bool {
    !(passes(name)
        || [
            "_fence",
            "_fence_gate",
            "_wall",
            "_pane",
            "chain",
            "campfire",
        ]
        .iter()
        .any(|end| name.ends_with(end))
        || matches!(name, "water" | "lava" | "cactus" | "magma_block"))
}

/// Steps a villager is asked to walk to its bell or work block. The game's path search
/// gives up near 48 blocks of walking, and a villager forgets what it cannot path to.
const WALK: u16 = 40;
/// The same from a bed to the street: up stairs and round walls the search gives up sooner
/// (of 1,800 beds tried: all but 4 to 30 steps, two in three to 40, hardly any beyond).
const CLIMB: u16 = 30;

type At = [i32; 3];

/// The cells a villager's feet come to, with the steps there.
type Way = FnvHashMap<At, u16>;

fn open(editor: &WorldEditor, x: i32, y: i32, z: i32) -> bool {
    editor
        .get_block_absolute(x, y, z)
        .is_none_or(|b| passes(b.name()))
}

/// Whether a villager can stand with its feet in a cell.
fn stands(editor: &WorldEditor, [x, y, z]: At) -> bool {
    open(editor, x, y, z)
        && open(editor, x, y + 1, z)
        && editor
            .get_block_absolute(x, y - 1, z)
            .is_some_and(|b| holds(b.name()))
}

/// The cells one step on from a cell, up and down stairs and through wooden doors: one block
/// up with room to jump, three down.
fn onward(editor: &WorldEditor, [x, y, z]: At) -> Vec<At> {
    let shut = leaf(editor, [x, y, z]);
    let mut cells = Vec::new();
    for (dx, dz) in SIDES.into_iter().filter(|&d| Some(d) != shut) {
        for ny in y - 3..=y + 1 {
            let next = [x + dx, ny, z + dz];
            let clear = if ny > y {
                open(editor, x, y + 2, z)
            } else {
                (ny + 2..y + 2).all(|y| open(editor, x + dx, y, z + dz))
            };
            if clear && stands(editor, next) && leaf(editor, next) != Some((-dx, -dz)) {
                cells.push(next);
            }
        }
    }
    cells
}

/// Everywhere a villager walks to from `from` over the cells `inside` allows.
fn route(editor: &WorldEditor, from: &[At], inside: &dyn Fn(At) -> bool) -> Way {
    let mut queue: VecDeque<At> = from
        .iter()
        .copied()
        .filter(|&c| inside(c) && stands(editor, c))
        .collect();
    let mut way: Way = queue.iter().map(|&c| (c, 0)).collect();
    while let Some(c) = queue.pop_front() {
        let steps = way[&c];
        if steps == WALK {
            continue;
        }
        for next in onward(editor, c).into_iter().filter(|&c| inside(c)) {
            way.entry(next).or_insert_with(|| {
                queue.push_back(next);
                steps + 1
            });
        }
    }
    way
}

/// Puts a step into each hole on a way that a villager can fall into and not get out of: under
/// winding stairs, in a yard behind a low fence. Two blocks deep, so one step will do.
fn step_out(editor: &mut WorldEditor, way: &Way) {
    let mut back: FnvHashMap<At, Vec<At>> = FnvHashMap::default();
    for (&c, _) in way.iter().filter(|w| *w.1 < WALK) {
        for next in onward(editor, c) {
            back.entry(next).or_default().push(c);
        }
    }
    // From where it began, and from where nobody looked further.
    let ends = way.iter().filter(|w| [0, WALK].contains(w.1));
    let mut queue: Vec<At> = ends.map(|w| *w.0).collect();
    let mut out: FnvHashSet<At> = queue.iter().copied().collect();
    let mut holes: Vec<At> = way.keys().copied().collect();
    holes.sort_unstable();
    let mut holes = holes.into_iter();
    loop {
        while let Some(c) = queue.pop() {
            let from = back.get(&c).into_iter().flatten();
            queue.extend(from.filter(|&&c| out.insert(c)));
        }
        let step = holes.by_ref().find(|&[x, y, z]| {
            !out.contains(&[x, y, z])
                && door_at(editor, [x, y, z]).is_none()
                && (y + 2..=y + 3).all(|y| open(editor, x, y, z))
                && SIDES.iter().any(|(dx, dz)| {
                    let over = [x + dx, y + 2, z + dz];
                    out.contains(&over) && leaf(editor, over) != Some((-dx, -dz))
                })
        });
        let Some([x, y, z]) = step else {
            break;
        };
        let block = match editor.get_block_absolute(x, y - 1, z) {
            Some(GRASS_BLOCK | DIRT | COARSE_DIRT | PODZOL | FARMLAND | SAND | GRAVEL) | None => {
                COBBLESTONE
            }
            Some(floor) => floor,
        };
        editor.set_block_absolute(block, x, y, z, None, Some(&[]));
        out.insert([x, y, z]);
        queue.push([x, y, z]);
    }
}

/// The steps to stand beside the block at `[x, y, z]`, if the way leads there.
fn steps_to(way: &Way, [x, y, z]: At) -> Option<u16> {
    SIDES
        .iter()
        .flat_map(|(dx, dz)| (y - 1..=y + 1).filter_map(move |y| way.get(&[x + dx, y, z + dz])))
        .min()
        .copied()
}

/// Whether a bell can stand at `[x, y, z]`, and with `well` a well there and the bell beside
/// it: open level ground off the road, nothing in the sky over it (no wall, roof or crown),
/// and for a well room to walk all round and no other near.
pub(crate) fn meeting_fits(editor: &WorldEditor, [x, y, z]: At, well: bool, b: Bounds) -> bool {
    let firm = |x: i32, z: i32, y: i32| {
        editor
            .get_block_absolute(x, y - 1, z)
            .is_some_and(|b| holds(b.name()) && b != FARMLAND)
    };
    let free = |x: i32, z: i32, y0: i32, y1: i32| (y0..y1).all(|y| open(editor, x, y, z));
    let (r, rim) = if well { (1, 2) } else { (0, 1) };
    // A landmark is stamped after the bells: none is hung where one will stand.
    if editor
        .village_run()
        .and_then(|v| v.keep_off.get())
        .is_some_and(|k| around((x, z), 2).any(|p| k.contains(&p)))
    {
        return false;
    }
    around((x, z), rim).all(|(cx, cz)| {
        let off = (cx - x).abs().max((cz - z).abs());
        b.contains((cx, cz))
            && if off <= r {
                y == editor.get_ground_level(cx, cz) + 1
                    && !editor.surface_is_sealed(cx, cz)
                    && firm(cx, cz, y)
                    && free(cx, cz, y, y + 7)
            } else {
                (y - 1..=y + 1).any(|y| firm(cx, cz, y) && free(cx, cz, y, y + 3))
            }
    }) && (!well
        || bell_beside(editor, [x, y, z]).is_some()
            && !around((x, z), 9).any(|(x, z)| {
                (y..=y + 1).any(|y| {
                    // The well of a yard, or one more of these.
                    let b = editor.get_block_absolute(x, y, z);
                    b == Some(WATER_CAULDRON) || b == Some(HOPPER)
                })
            }))
}

/// Where the bell of a well at `[x, y, z]` stands: beside its ring, on the side of the road.
pub(crate) fn bell_beside(editor: &WorldEditor, [x, y, z]: At) -> Option<Xz> {
    SIDES
        .iter()
        .map(|(dx, dz)| (x + 2 * dx, z + 2 * dz))
        .filter(|&(x, z)| y == editor.get_ground_level(x, z) + 1 && !editor.surface_is_sealed(x, z))
        .max_by_key(|&c| {
            around(c, 2)
                .filter(|&(x, z)| editor.surface_is_sealed(x, z))
                .count()
        })
}

pub(crate) fn around((x, z): Xz, r: i32) -> impl Iterator<Item = Xz> {
    (-r..=r).flat_map(move |dz| (-r..=r).map(move |dx| (x + dx, z + dz)))
}

/// The bell of each villager, from the ways they can walk. Those that reach none of the
/// `bells` meet at new ones, each at a well where there is room: first where most of them
/// come together, beside a road where there is one. Nobody meets alone.
fn meeting_points(
    editor: &mut WorldEditor,
    ways: &[Way],
    mut bells: Vec<At>,
    bounds: Bounds,
) -> Vec<Option<At>> {
    let nearest = |way: &Way, bells: &[At]| {
        bells
            .iter()
            .filter_map(|&b| Some((steps_to(way, b)?, b)))
            .min()
            .map(|(_, b)| b)
    };
    let mut waiting: Vec<&Way> = ways
        .iter()
        .filter(|w| nearest(w, &bells).is_none())
        .collect();
    // How many of them come to a cell, and the steps they make together.
    let mut come: FnvHashMap<At, (usize, usize)> = FnvHashMap::default();
    for (c, &steps) in waiting.iter().flat_map(|w| w.iter()) {
        if c[1] == editor.get_ground_level(c[0], c[2]) + 1 {
            let sum = come.entry(*c).or_default();
            *sum = (sum.0 + 1, sum.1 + usize::from(steps));
        }
    }
    loop {
        come.retain(|_, (n, _)| *n >= 2);
        let mut spots: Vec<(usize, bool, usize, At)> = come
            .iter()
            .map(|(&c, &(n, steps))| {
                let no_road = !around((c[0], c[2]), 4).any(|(x, z)| editor.surface_is_sealed(x, z));
                (usize::MAX - n, no_road, steps, c)
            })
            .collect();
        spots.sort_unstable();
        let Some(most) = spots.first().map(|s| usize::MAX - s.0) else {
            break;
        };
        // A well may cost the meeting a third of its people.
        let site = [true, false].into_iter().find_map(|well| {
            spots
                .iter()
                .take_while(|s| !well || (usize::MAX - s.0) * 3 >= most * 2)
                .find(|s| meeting_fits(editor, s.3, well, bounds))
                .map(|s| (s.3, well))
        });
        let Some((at, well)) = site else {
            break;
        };
        let bell = crate::village_features::meeting_place(editor, at, well);
        bells.push(bell);
        let (served, rest) = waiting
            .into_iter()
            .partition::<Vec<_>, _>(|w| steps_to(w, bell).is_some());
        waiting = rest;
        for (c, &steps) in served.iter().flat_map(|w| w.iter()) {
            if let Some(sum) = come.get_mut(c) {
                *sum = (sum.0 - 1, sum.1 - usize::from(steps));
            }
        }
        come.retain(|c, _| (c[0] - at[0]).abs().max((c[2] - at[2]).abs()) > 4);
    }
    ways.iter().map(|way| nearest(way, &bells)).collect()
}

/// A bed head and the free cell it is got out to.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Bed {
    head: At,
    stand: At,
}

/// Which half of a bed stands in a cell, with the column of the other half.
fn bed_part(editor: &WorldEditor, (x, z): Xz, y: i32) -> Option<(bool, Xz)> {
    let block = editor.get_block_absolute(x, y, z)?;
    if !block.name().ends_with("_bed") {
        return None;
    }
    let Some(Value::Compound(p)) = editor.block_properties_absolute(x, y, z) else {
        return None;
    };
    let text = |k: &str| match p.get(k) {
        Some(Value::String(s)) => Some(s.as_str()),
        _ => None,
    };
    let (dx, dz) = facing(text("facing")?);
    let head = text("part")? == "head";
    let other = if head {
        (x - dx, z - dz)
    } else {
        (x + dx, z + dz)
    };
    Some((head, other))
}

/// The ways inside a house from its doors.
fn indoors(editor: &WorldEditor, house: &House, inside: &dyn Fn(At) -> bool) -> Way {
    let doors: Vec<At> = house
        .doors
        .iter()
        .map(|&((x, z), _)| [x, house.floor_y + 1, z])
        .collect();
    route(editor, &doors, inside)
}

fn facing(name: &str) -> Xz {
    match name {
        "north" => (0, -1),
        "south" => (0, 1),
        "west" => (-1, 0),
        _ => (1, 0),
    }
}

/// The way a door faces and whether its hinge is on the right.
fn door_at(editor: &WorldEditor, [x, y, z]: At) -> Option<(Xz, bool)> {
    let block = editor.get_block_absolute(x, y, z)?;
    if !block.name().ends_with("_door") || block.name() == "iron_door" {
        return None;
    }
    let Some(Value::Compound(p)) = editor.block_properties_absolute(x, y, z) else {
        return None;
    };
    let is = |k: &str, v: &str| matches!(p.get(k), Some(Value::String(s)) if s == v);
    let faces = ["north", "south", "west", "east"];
    let faces = faces.into_iter().find(|f| is("facing", f))?;
    Some((facing(faces), is("hinge", "right")))
}

/// The side of a door's cell that is shut while the door is open: villagers plan their way
/// through it all the same, open the door and stand before the leaf.
fn leaf(editor: &WorldEditor, at: At) -> Option<Xz> {
    let ((fx, fz), right) = door_at(editor, at)?;
    Some(if right { (-fz, fx) } else { (fz, -fx) })
}

/// Hangs the doors so that the open leaf lies before a wall. In a slanting wall a door has
/// free cells on three sides or all four: then the leaf goes to a side out of doors if it can,
/// with a pot before it, and a door between rooms is left out.
fn hang_doors(editor: &mut WorldEditor, house: &House) {
    let street = house
        .doors
        .iter()
        .map(|&((x, z), (ix, iz))| (x - ix, z - iz));
    let mut doors: Vec<(At, bool)> = street
        .map(|(x, z)| ([x, house.floor_y + 1, z], true))
        .collect();
    let mut storeys = house.homes.clone();
    storeys.push(house.floor_y);
    for y in storeys {
        doors.extend(house.cells.iter().map(|&(x, z)| ([x, y + 1, z], false)));
    }
    let cells: FnvHashSet<Xz> = house.cells.iter().copied().collect();
    for ([x, y, z], street) in doors {
        let (Some((way, _)), Some(now)) = (door_at(editor, [x, y, z]), leaf(editor, [x, y, z]))
        else {
            continue;
        };
        let free =
            |(dx, dz): Xz| open(editor, x + dx, y, z + dz) && open(editor, x + dx, y + 1, z + dz);
        let sides = [now, (-now.0, -now.1), way, (-way.0, -way.1)];
        let shut = match sides.into_iter().find(|&d| !free(d)) {
            Some(d) => d,
            None if street => {
                let out = |&(dx, dz): &Xz| !cells.contains(&(x + dx, z + dz));
                let d = sides[..2].iter().copied().find(out).unwrap_or(now);
                if editor
                    .get_block_absolute(x + d.0, y - 1, z + d.1)
                    .is_some_and(|b| holds(b.name()))
                {
                    let pot = Some(&[][..]);
                    editor.set_block_absolute(POTTED_RED_TULIP, x + d.0, y, z + d.1, None, pot);
                }
                d
            }
            None => {
                for y in [y, y + 1] {
                    editor.set_block_absolute(AIR, x, y, z, None, Some(&[]));
                }
                continue;
            }
        };
        if shut == now {
            continue;
        }
        // Turned only when the wall is before or behind it.
        let way = if shut == sides[1] { way } else { now };
        let right = shut == (-way.1, way.0);
        for y in [y, y + 1] {
            let (Some(block), Some(Value::Compound(mut p))) = (
                editor.get_block_absolute(x, y, z),
                editor.block_properties_absolute(x, y, z),
            ) else {
                continue;
            };
            let faces = ["north", "south", "west", "east"]
                .into_iter()
                .find(|f| facing(f) == way);
            p.insert(
                "facing".into(),
                Value::String(faces.unwrap_or("east").into()),
            );
            p.insert(
                "hinge".into(),
                Value::String(if right { "right" } else { "left" }.into()),
            );
            let door = BlockWithProperties::new(block, Some(Value::Compound(p)));
            editor.set_block_with_properties_absolute(door, x, y, z, None, Some(&[]));
        }
    }
}

/// Makes the window sills that hang at the height of a villager's body into slabs. Its path
/// search takes every trapdoor for open and leads it along the wall, right against them.
fn board_sills(editor: &mut WorldEditor, house: &House) {
    let cells: FnvHashSet<Xz> = house.cells.iter().copied().collect();
    // The wall, and the sill before it.
    let rim: FnvHashSet<Xz> = cells.iter().flat_map(|&c| around(c, 2)).collect();
    for &(x, z) in rim.iter().filter(|c| !cells.contains(c)) {
        for y in house.floor_y - 2..=house.floor_y + 3 {
            let slab = match editor.get_block_absolute(x, y, z) {
                Some(IRON_TRAPDOOR) => SMOOTH_STONE_SLAB,
                Some(BIRCH_TRAPDOOR) => BIRCH_SLAB,
                Some(SPRUCE_TRAPDOOR) => SPRUCE_SLAB,
                _ => continue,
            };
            let Some(Value::Compound(p)) = editor.block_properties_absolute(x, y, z) else {
                continue;
            };
            let is = |k: &str, v: &str| matches!(p.get(k), Some(Value::String(s)) if s == v);
            let ground = |y: i32| {
                editor
                    .get_block_absolute(x, y, z)
                    .is_some_and(|b| holds(b.name()))
            };
            let in_the_way = ground(y - 1) || (open(editor, x, y - 1, z) && ground(y - 2));
            if is("half", "top") && !is("open", "true") && in_the_way {
                let slab = with_props(slab, &[("type", "top")]);
                editor.set_block_with_properties_absolute(slab, x, y, z, None, Some(&[]));
            }
        }
    }
}

/// Takes up the carpets before doorways and under low ceilings. A villager is 1.95 blocks
/// tall: standing on a carpet its head is over 2, so it runs against the lintel all day.
/// Not kept to the bounds: where tiles meet, a carpet of the neighbour's copy wins over air.
fn lift_carpets(editor: &mut WorldEditor, house: &House) {
    let mut storeys = house.homes.clone();
    storeys.push(house.floor_y);
    let low = |editor: &WorldEditor, x: i32, y: i32, z: i32| {
        open(editor, x, y, z) && open(editor, x, y + 1, z) && !open(editor, x, y + 2, z)
    };
    for y in storeys.into_iter().map(|floor| floor + 1) {
        for &(x, z) in &house.cells {
            let carpet = editor
                .get_block_absolute(x, y, z)
                .filter(|b| b.name().ends_with("_carpet"));
            let under = |(dx, dz): &Xz| low(editor, x + dx, y, z + dz);
            if let Some(carpet) = carpet.filter(|_| under(&(0, 0)) || SIDES.iter().any(under)) {
                editor.set_block_absolute(AIR, x, y, z, Some(&[carpet]), None);
            }
        }
    }
}

/// The homes of a house with the beds a villager walks to from the street, whatever the
/// storey. It gets onto the bed's head, so nothing may hang low over it.
fn homes_of(editor: &WorldEditor, house: &House, reach: &Way, bounds: Bounds) -> Vec<Vec<Bed>> {
    let mut found: Vec<(u64, Bed)> = Vec::new();
    for &floor in &house.homes {
        let y = floor + 1;
        for &c in &house.cells {
            let Some((true, foot)) = bed_part(editor, c, y) else {
                continue;
            };
            let head = [c.0, y, c.1];
            let top = [c.0, y + 1, c.1];
            if !reach.contains_key(&top) || !bounds.contains(c) {
                continue;
            }
            let stand = [c, foot]
                .iter()
                .flat_map(|&(x, z)| SIDES.map(|(dx, dz)| [x + dx, y, z + dz]))
                .find(|s| reach.contains_key(s) && bounds.contains((s[0], s[2])))
                .unwrap_or(top);
            let roll = coord_rng(c.0, c.1, 0x0717_504E ^ (y as u64) << 32).random::<u64>();
            found.push((roll, Bed { head, stand }));
        }
    }
    found.sort_unstable_by_key(|(roll, b)| (*roll, b.head));
    let mut homes: Vec<Vec<Bed>> = Vec::new();
    for (_, bed) in found {
        // Beds of one storey this near to each other are taken for one flat.
        let same = |b: &Bed| {
            let d = [0, 1, 2].map(|i| (b.head[i] - bed.head[i]).abs());
            !house.flats || (d[1] == 0 && d[0] + d[2] < 9)
        };
        match homes.iter_mut().find(|h| same(&h[0])) {
            Some(home) => home.push(bed),
            None => homes.push(vec![bed]),
        }
    }
    homes
}

/// Whether a villager can path onto a work block at `c`: two free blocks above it, and a
/// walked cell beside it with room to jump from. A job site it cannot path onto is one it
/// forgets after walking back from afar.
fn mountable(editor: &WorldEditor, house: &House, reach: &Way, [x, y, z]: At) -> bool {
    open(editor, x, y + 1, z)
        && open(editor, x, y + 2, z)
        && SIDES.iter().any(|(dx, dz)| {
            let n = (x + dx, z + dz);
            reach.contains_key(&[n.0, y, n.1])
                && house.doors.iter().all(|d| d.0 != n)
                && open(editor, n.0, y + 2, n.1)
        })
}

/// A cell of the storey at `y` for a work block, the nearest to `from`: walked to, against a
/// wall or furniture, away from the doors, and cutting off nothing.
fn spare(
    editor: &WorldEditor,
    house: &House,
    inside: &dyn Fn(At) -> bool,
    reach: &Way,
    y: i32,
    from: Xz,
) -> Option<Xz> {
    let mut cells: Vec<(i32, Xz)> = reach
        .keys()
        .filter(|c| c[1] == y)
        .map(|c| ((c[0] - from.0).abs() + (c[2] - from.1).abs(), (c[0], c[2])))
        .filter(|c| c.0 > 0)
        .collect();
    cells.sort_unstable();
    cells.into_iter().map(|c| c.1).find(|&(x, z)| {
        let by_door = house
            .doors
            .iter()
            .any(|((dx, dz), _)| (x - dx).abs() + (z - dz).abs() <= 1);
        let against = SIDES
            .iter()
            .any(|(dx, dz)| !open(editor, x + dx, y, z + dz));
        let column = |c: &At| (c[0], c[2]) == (x, z) && (y..=y + 1).contains(&c[1]);
        !by_door
            && against
            && mountable(editor, house, reach, [x, y, z])
            && editor.get_block_absolute(x, y, z).is_none()
            && {
                let left = indoors(editor, house, &|c| inside(c) && !column(&c));
                reach.keys().all(|c| column(c) || left.contains_key(c))
            }
    })
}

/// A work block that already stands on the ground floor within reach.
fn standing(editor: &WorldEditor, house: &House, reach: &Way, block: Block) -> Option<Xz> {
    let y = house.floor_y + 1;
    let mut cells = house.cells.clone();
    cells.sort_unstable();
    cells.into_iter().find(|&(x, z)| {
        editor.get_block_absolute(x, y, z) == Some(block)
            && mountable(editor, house, reach, [x, y, z])
    })
}

/// What the run asks of the villagers.
pub struct Settings {
    /// Percent of 4 per cell.
    pub villagers: u32,
    pub farms: bool,
    /// Dimension the memories name.
    pub dimension: String,
}

/// Columns a cell's villagers may use: what this tile or piece owns.
#[derive(Clone, Copy)]
pub struct Bounds {
    pub min_x: i32,
    pub max_x: i32,
    pub min_z: i32,
    pub max_z: i32,
}

impl Bounds {
    pub fn contains(&self, (x, z): Xz) -> bool {
        (self.min_x..=self.max_x).contains(&x) && (self.min_z..=self.max_z).contains(&z)
    }
}

/// The share of 4 villagers a cell gets, rounded by the cell's own draw.
fn per_cell(percent: u32, houses: u32, cell: Xz) -> usize {
    let thin = if f64::from(houses) > MANY_HOMES {
        MANY_HOMES / f64::from(houses)
    } else {
        1.0
    };
    let n = PER_CELL * f64::from(percent) / 100.0 * thin;
    let extra = coord_rng(cell.0, cell.1, 0x0717_1A6E).random_range(0.0..1.0) < n.fract();
    n as usize + usize::from(extra)
}

/// Where those living at a column gather: at a bell of the village, else in the middle of
/// four cells. Homes near it are taken first; spread evenly, too few would share a well.
fn gathers((x, z): Xz, bells: &[At]) -> Xz {
    let far = |b: &At| (b[0] - x).pow(2) + (b[2] - z).pow(2);
    let middle = |v: i32| v.div_euclid(2 * CELL) * 2 * CELL + CELL;
    match bells.iter().min_by_key(|b| (far(b), **b)) {
        Some(b) if far(b) <= (3 * CELL / 2).pow(2) => (b[0], b[2]),
        _ => (middle(x), middle(z)),
    }
}

/// Looks for `block` on the ground within [`NEAR`] of `from`.
fn near(
    editor: &WorldEditor,
    (x, z): Xz,
    bounds: Bounds,
    wanted: &dyn Fn(Xz, Block) -> bool,
) -> Option<Xz> {
    let mut best: Option<(i32, Xz)> = None;
    for bz in (z - NEAR).max(bounds.min_z)..=(z + NEAR).min(bounds.max_z) {
        for bx in (x - NEAR).max(bounds.min_x)..=(x + NEAR).min(bounds.max_x) {
            let d = (bx - x).pow(2) + (bz - z).pow(2);
            if best.is_some_and(|(b, _)| b <= d) || d > NEAR * NEAR {
                continue;
            }
            let y = editor.get_ground_level(bx, bz);
            if editor
                .get_block_absolute(bx, y, bz)
                .is_some_and(|b| wanted((bx, bz), b))
            {
                best = Some((d, (bx, bz)));
            }
        }
    }
    best.map(|(_, c)| c)
}

/// Open ground beside the nearest field, for a composter.
fn yard_spot(editor: &WorldEditor, field: Xz, bounds: Bounds) -> Option<Xz> {
    for r in 1..=8 {
        for dz in -r..=r {
            for dx in -r..=r {
                let c = (field.0 + dx, field.1 + dz);
                if dx.abs().max(dz.abs()) != r || !bounds.contains(c) {
                    continue;
                }
                let y = editor.get_ground_level(c.0, c.1);
                let ground = editor.get_block_absolute(c.0, y, c.1);
                if ground.is_some_and(|b| b != FARMLAND && b != WATER)
                    && editor.get_block_absolute(c.0, y + 1, c.1).is_none()
                    && editor.get_block_absolute(c.0, y + 2, c.1).is_none()
                    && editor.get_block_absolute(c.0, y + 3, c.1).is_none()
                {
                    return Some(c);
                }
            }
        }
    }
    None
}

fn home_job(id: u64, farm: bool, water: bool) -> Job {
    let weights: Vec<(Job, u32)> = HOME_JOBS
        .iter()
        .copied()
        .filter(|(j, _)| (*j != Job::Farmer || farm) && (*j != Job::Fisherman || water))
        .collect();
    let total: u32 = weights.iter().map(|w| w.1).sum();
    let mut roll = coord_rng(id as i32, (id >> 32) as i32, 0x0717_90B5).random_range(0..total);
    for (job, w) in weights {
        if roll < w {
            return job;
        }
        roll -= w;
    }
    Job::Nitwit
}

fn villager_type(biome: Option<&str>) -> &'static str {
    let b = biome.unwrap_or_default();
    if b.contains("desert") || b.contains("badlands") {
        "desert"
    } else if b.contains("jungle") {
        "jungle"
    } else if b.contains("savanna") {
        "savanna"
    } else if b.contains("swamp") {
        "swamp"
    } else if b.contains("snowy") || b.contains("frozen") || b.contains("peaks") {
        "snow"
    } else if b.contains("taiga") || b.contains("windswept") {
        "taiga"
    } else {
        "plains"
    }
}

fn compound<const N: usize>(entries: [(&str, Value); N]) -> Value {
    Value::Compound(entries.map(|(k, v)| (k.to_string(), v)).into())
}

/// A villager's data beyond what every entity has.
pub fn villager_data(
    settings: &Settings,
    kind: &str,
    job: Option<Job>,
    home: [i32; 3],
    work: Option<[i32; 3]>,
    bell: Option<[i32; 3]>,
) -> HashMap<String, Value> {
    let place = |p: [i32; 3]| {
        compound([(
            "value",
            compound([
                ("dimension", Value::String(settings.dimension.clone())),
                ("pos", Value::IntArray(IntArray::new(p.to_vec()))),
            ]),
        )])
    };
    let mut memories = HashMap::from([("minecraft:home".to_string(), place(home))]);
    if let Some(p) = work {
        memories.insert("minecraft:job_site".to_string(), place(p));
    }
    if let Some(p) = bell {
        memories.insert("minecraft:meeting_point".to_string(), place(p));
    }
    let profession = job.map_or("none", Job::name);
    HashMap::from([
        ("PersistenceRequired".to_string(), Value::Byte(1)),
        // Any experience keeps the profession for good.
        ("Xp".to_string(), Value::Int(1)),
        (
            "VillagerData".to_string(),
            compound([
                ("type", Value::String(format!("minecraft:{kind}"))),
                (
                    "profession",
                    Value::String(format!("minecraft:{profession}")),
                ),
                ("level", Value::Int(1)),
            ]),
        ),
        (
            "Brain".to_string(),
            compound([("memories", Value::Compound(memories))]),
        ),
        // The game looks at 16 cells for each block of this range before it gives a way up.
        // With the usual 48 of a villager half of them do not find the way to their bell and
        // most not the way home in the evening, and forget their bed.
        (
            "attributes".to_string(),
            Value::List(vec![compound([
                ("id", Value::String("minecraft:follow_range".into())),
                ("base", Value::Double(64.0)),
            ])]),
        ),
    ])
}

/// Writes the villagers of the cells whose houses these are. `houses_in` is the number of
/// homes of the village a column lies in, `bells` the meeting points that stand already.
pub fn populate(
    editor: &mut WorldEditor,
    houses: Vec<House>,
    settings: &Settings,
    bounds: Bounds,
    houses_in: &dyn Fn(Xz) -> u32,
    bells: Vec<[i32; 3]>,
) {
    if settings.villagers == 0 {
        return;
    }
    // A building drawn by two elements counts once; the order is the same in every run.
    for house in &houses {
        lift_carpets(editor, house);
        hang_doors(editor, house);
        board_sills(editor, house);
    }
    let mut cells: BTreeMap<Xz, BTreeMap<u64, House>> = BTreeMap::new();
    for house in houses {
        let (x, z) = house.middle();
        if bounds.contains((x, z)) {
            cells
                .entry((x.div_euclid(CELL), z.div_euclid(CELL)))
                .or_default()
                .insert(house.id, house);
        }
    }
    let mut taken: FnvHashSet<At> = FnvHashSet::default();
    let mut villagers = Vec::new();
    for (cell, houses) in cells {
        let insides: Vec<FnvHashSet<Xz>> = houses
            .values()
            .map(|h| h.cells.iter().copied().collect())
            .collect();
        let surveyed: Vec<_> = houses
            .values()
            .zip(&insides)
            .map(|(h, cells)| {
                let inside = move |c: At| cells.contains(&(c[0], c[2]));
                let reach = indoors(editor, h, &inside);
                (h, inside, reach)
            })
            .collect();
        let mut homes: Vec<(usize, Vec<Bed>)> = Vec::new();
        for (i, (h, _, reach)) in surveyed.iter().enumerate() {
            let mut found = homes_of(editor, h, reach, bounds);
            if h.job.is_some() {
                // Below is the shop or workshop.
                found.retain(|b| b[0].head[1] > h.floor_y + 1);
            }
            homes.extend(found.into_iter().map(|b| (i, b)));
        }
        homes.sort_by_key(|(_, beds)| {
            let [x, y, z] = beds[0].head;
            let roll = coord_rng(x, z, 0x0717_504F ^ (y as u64) << 32).random::<u64>();
            let (gx, gz) = gathers((x, z), &bells);
            let far = f64::from(x - gx).hypot(f64::from(z - gz));
            ((far / 16.0) as i32, roll, beds[0].head)
        });
        let Some(&(first, _)) = homes.first() else {
            continue;
        };
        let village_homes = houses_in(surveyed[first].0.middle());
        let n = per_cell(settings.villagers, village_homes, cell);
        // One villager per home; a couple in the same home from 150 % up.
        let couples = if settings.villagers >= 150 { 2 } else { 1 };
        let sleepers: Vec<(usize, Bed, Way, Way)> = (0..couples)
            .flat_map(|k| {
                homes
                    .iter()
                    .filter_map(move |(i, b)| Some((*i, *b.get(k)?)))
            })
            .filter_map(|(i, bed)| {
                let mine = |c: At| bounds.contains((c[0], c[2]));
                let way = route(editor, &[bed.stand], &mine);
                let house = surveyed[i].0;
                let step = house
                    .doors
                    .iter()
                    .flat_map(|&((x, z), (dx, dz))| {
                        let y = house.floor_y + 1;
                        (y - 3..=y + 1).map(move |y| [x - 2 * dx, y, z - 2 * dz])
                    })
                    .filter_map(|c| Some((*way.get(&c)?, c)))
                    .min()
                    .filter(|s| s.0 <= CLIMB)?;
                // From the doorstep, where the walk to the bell is counted from; one that ends
                // early lies in a yard with no way on.
                let abroad = route(editor, &[step.1], &mine);
                let free = abroad.values().any(|&steps| steps == WALK);
                free.then_some((i, bed, way, abroad))
            })
            .take(n)
            .collect();
        for (_, _, way, abroad) in &sleepers {
            step_out(editor, way);
            step_out(editor, abroad);
        }
        let mut workplaces = surveyed
            .iter()
            .filter(|(h, _, reach)| h.job.is_some() && !reach.is_empty());
        for (i, bed, way, abroad) in sleepers {
            let (house, inside, reach) = &surveyed[i];
            let mut job = None;
            let mut work = None;
            for (place, inside, reach) in workplaces.by_ref() {
                let wanted = place.job.filter(|j| settings.farms || *j != Job::Farmer);
                let Some((wanted, block)) = wanted.and_then(|j| Some((j, j.block()?))) else {
                    continue;
                };
                let y = place.floor_y + 1;
                let at = standing(editor, place, reach, block)
                    .filter(|c| bounds.contains(*c) && !taken.contains(&[c.0, y, c.1]))
                    .or_else(|| {
                        let c = spare(editor, place, inside, reach, y, place.middle())
                            .filter(|c| bounds.contains(*c))?;
                        editor.set_block_absolute(block, c.0, y, c.1, None, None);
                        Some(c)
                    });
                if let Some(c) = at.filter(|c| steps_to(&way, [c.0, y, c.1]).is_some()) {
                    taken.insert([c.0, y, c.1]);
                    job = Some(wanted);
                    work = Some([c.0, y, c.1]);
                    break;
                }
            }
            let sleeps = (bed.stand[0], bed.stand[2]);
            if job.is_none() {
                let field = settings
                    .farms
                    .then(|| near(editor, sleeps, bounds, &|_, b| b == FARMLAND))
                    .flatten();
                let water = near(editor, sleeps, bounds, &|(x, z), b| {
                    b == WATER && editor.is_mapped_water(x, z)
                })
                .is_some();
                let wanted = home_job(house.id, field.is_some(), water);
                job = Some(wanted);
                if let Some(block) = wanted.block() {
                    let yard = (wanted == Job::Farmer)
                        .then(|| yard_spot(editor, field?, bounds))
                        .flatten()
                        .filter(|c| {
                            (c.0 - bed.head[0]).pow(2) + (c.1 - bed.head[2]).pow(2) <= NEAR * NEAR
                        })
                        .map(|c| [c.0, editor.get_ground_level(c.0, c.1) + 1, c.1])
                        .filter(|&c| steps_to(&way, c).is_some());
                    let at_home = || {
                        let y = bed.head[1];
                        spare(editor, house, inside, reach, y, sleeps)
                            .filter(|c| bounds.contains(*c))
                            .map(|c| [c.0, y, c.1])
                    };
                    if let Some(c) = yard.or_else(at_home) {
                        editor.set_block_absolute(block, c[0], c[1], c[2], None, None);
                        taken.insert(c);
                        work = Some(c);
                    } else {
                        job = Some(Job::Nitwit);
                    }
                }
            }
            let kind = villager_type(editor.biome_at(sleeps.0, sleeps.1));
            villagers.push((bed, kind, job, work, abroad));
        }
    }
    let (villagers, ways): (Vec<_>, Vec<Way>) = villagers
        .into_iter()
        .map(|(bed, kind, job, work, abroad)| ((bed, kind, job, work), abroad))
        .unzip();
    let meets = meeting_points(editor, &ways, bells, bounds);
    for ((bed, kind, job, work), meet) in villagers.into_iter().zip(meets) {
        let data = villager_data(settings, kind, job, bed.head, work, meet);
        let [x, y, z] = bed.stand;
        editor.add_living("minecraft:villager", x, y, z, data);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coordinate_system::cartesian::XZBBox;

    #[test]
    fn four_per_cell_fewer_in_big_villages() {
        assert_eq!(per_cell(100, 50, (0, 0)), 4);
        assert_eq!(per_cell(50, 50, (3, 9)), 2);
        assert_eq!(per_cell(200, 50, (1, 1)), 8);
        let total: usize = (0..400).map(|i| per_cell(100, 240, (i, 7))).sum();
        assert!((760..=840).contains(&total), "{total}");
    }

    #[test]
    fn four_cells_gather_in_their_middle_or_at_the_bell() {
        for c in [(1, 1), (127, 1), (60, 120), (90, 70)] {
            assert_eq!(gathers(c, &[]), (64, 64));
            assert_eq!(gathers(c, &[[70, 5, 30]]), (70, 30));
        }
        assert_eq!(gathers((-1, 5), &[[300, 5, 30]]), (-64, 64));
    }

    #[test]
    fn a_villager_looks_far_enough_for_the_way_home() {
        let settings = Settings {
            villagers: 100,
            farms: true,
            dimension: "minecraft:overworld".into(),
        };
        let data = villager_data(&settings, "plains", None, [1, 2, 3], None, None);
        let Some(Value::List(list)) = data.get("attributes") else {
            panic!("no attributes");
        };
        let range = compound([
            ("id", Value::String("minecraft:follow_range".into())),
            ("base", Value::Double(64.0)),
        ]);
        assert_eq!(list, &[range]);
    }

    #[test]
    fn a_farmer_needs_a_field_and_a_fisherman_water() {
        for id in 0..500 {
            let job = home_job(id, false, false);
            assert!(job != Job::Farmer && job != Job::Fisherman);
        }
        assert!((0..200).any(|id| home_job(id, true, false) == Job::Farmer));
    }

    /// A 7x7 room at height 0: a door in the south, a bed in the north-west corner.
    fn room(editor: &mut WorldEditor, wall_before_bed: bool) -> House {
        for x in 0..7 {
            for z in 0..7 {
                editor.set_block_absolute(OAK_PLANKS, x + 10, 0, z + 10, None, None);
            }
        }
        for (z, part) in [(10, "head"), (11, "foot")] {
            let bed = with_props(WHITE_BED, &[("facing", "north"), ("part", part)]);
            editor.set_block_with_properties_absolute(bed, 10, 1, z, None, None);
        }
        if wall_before_bed {
            for x in 0..7 {
                for y in 1..=2 {
                    editor.set_block_absolute(OAK_PLANKS, x + 10, y, 13, None, None);
                }
            }
        }
        House {
            id: 1,
            floor_y: 0,
            homes: vec![0],
            cells: (10..17)
                .flat_map(|x| (10..17).map(move |z| (x, z)))
                .collect(),
            doors: vec![((13, 16), (0, -1))],
            flats: false,
            job: None,
        }
    }

    const ALL: Bounds = Bounds {
        min_x: 0,
        max_x: 127,
        min_z: 0,
        max_z: 127,
    };

    fn empty() -> WorldEditor<'static> {
        let bbox = Box::leak(Box::new(XZBBox::rect_from_min_max(0, 0, 127, 127).unwrap()));
        let llbbox =
            crate::coordinate_system::geographic::LLBBox::new(54.0, 9.0, 54.002, 9.002).unwrap();
        WorldEditor::new(std::path::PathBuf::from("unused"), bbox, llbbox)
    }

    fn beds(editor: &WorldEditor, house: &House) -> Vec<Vec<Bed>> {
        let reach = indoors(editor, house, &within(house));
        homes_of(editor, house, &reach, ALL)
    }

    fn within(house: &House) -> impl Fn(At) -> bool {
        let cells: FnvHashSet<Xz> = house.cells.iter().copied().collect();
        move |c| cells.contains(&(c[0], c[2]))
    }

    #[test]
    fn a_well_is_no_fishing_water() {
        let bbox = XZBBox::rect_from_min_max(0, 0, 63, 63).unwrap();
        let llbbox =
            crate::coordinate_system::geographic::LLBBox::new(54.0, 9.0, 54.001, 9.001).unwrap();
        let mut editor = WorldEditor::new(std::path::PathBuf::from("unused"), &bbox, llbbox);
        editor.set_block_absolute(WATER, 5, 0, 5, None, None);
        let bounds = Bounds {
            min_x: 0,
            max_x: 63,
            min_z: 0,
            max_z: 63,
        };
        let real = |(x, z): Xz, b: Block| b == WATER && editor.is_mapped_water(x, z);
        assert_eq!(near(&editor, (1, 1), bounds, &real), None);
    }

    #[test]
    fn villagers_who_reach_no_bell_share_a_new_one() {
        let mut editor = empty();
        for x in 0..128 {
            for z in 0..128 {
                editor.set_block_absolute(OAK_PLANKS, x, 0, z, None, None);
            }
        }
        // A wall between the two halves: nobody walks from one to the other.
        for z in 0..128 {
            for y in 1..4 {
                editor.set_block_absolute(OAK_PLANKS, 64, y, z, None, None);
            }
        }
        let ways: Vec<Way> = [(10, 10), (60, 10), (30, 20), (90, 10), (100, 20)]
            .iter()
            .map(|&(x, z)| route(&editor, &[[x, 1, z]], &|c| ALL.contains((c[0], c[2]))))
            .collect();
        let meets = meeting_points(&mut editor, &ways, Vec::new(), ALL);
        let bell = meets[0].unwrap();
        assert!(
            meets[1] == Some(bell) && meets[2] == Some(bell),
            "{meets:?}"
        );
        assert!(meets[3].unwrap()[0] > 64 && meets[3] == meets[4]);
        // The bell stands on the ground beside a well with its bucket over the water.
        assert_eq!(editor.get_block_absolute(bell[0], 1, bell[2]), Some(BELL));
        let well = SIDES
            .iter()
            .map(|(dx, dz)| (bell[0] + 2 * dx, bell[2] + 2 * dz))
            .find(|&(x, z)| editor.get_block_absolute(x, 1, z) == Some(WATER))
            .unwrap();
        assert_eq!(editor.get_block_absolute(well.0, 2, well.1), Some(HOPPER));
        // Alone, no bell.
        let alone = meeting_points(&mut editor, &ways[..1], Vec::new(), ALL);
        assert_eq!(alone, [None]);
    }

    #[test]
    fn no_well_on_a_slope_or_under_a_roof() {
        let mut editor = empty();
        for (x, z) in around((20, 20), 6) {
            editor.set_block_absolute(OAK_PLANKS, x, 0, z, None, None);
        }
        assert!(meeting_fits(&editor, [20, 1, 20], true, ALL));
        assert!(!meeting_fits(&editor, [25, 1, 20], true, ALL));
        editor.set_block_absolute(OAK_PLANKS, 21, 5, 21, None, None);
        assert!(!meeting_fits(&editor, [20, 1, 20], true, ALL));
        assert!(meeting_fits(&editor, [20, 1, 20], false, ALL));
    }

    #[test]
    fn a_work_block_needs_two_free_blocks_over_it() {
        let mut editor = empty();
        let house = room(&mut editor, false);
        let reach = indoors(&editor, &house, &within(&house));
        assert!(mountable(&editor, &house, &reach, [13, 1, 13]));
        editor.set_block_absolute(OAK_PLANKS, 13, 3, 13, None, None);
        assert!(!mountable(&editor, &house, &reach, [13, 1, 13]));
    }

    #[test]
    fn a_bed_counts_only_when_the_way_from_the_door_is_open() {
        let mut editor = empty();
        let house = room(&mut editor, false);
        let found = beds(&editor, &house);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0][0].head, [10, 1, 10]);
        let (inside, y) = (within(&house), 1);
        let reach = indoors(&editor, &house, &inside);
        assert!(spare(&editor, &house, &inside, &reach, y, (11, 10)).is_some());
        // A shelf low over it: nobody can get in.
        editor.set_block_absolute(OAK_PLANKS, 10, 3, 10, None, None);
        assert!(beds(&editor, &house).is_empty());
        let mut editor = empty();
        let house = room(&mut editor, true);
        assert!(beds(&editor, &house).is_empty());
    }

    #[test]
    fn no_carpet_lies_before_a_doorway() {
        let mut editor = empty();
        let house = room(&mut editor, false);
        // A wall with a doorway two blocks high, and a rug from it into the room.
        for (x, y) in (10..17).flat_map(|x| (1..5).map(move |y| (x, y))) {
            if x != 13 || y > 2 {
                editor.set_block_absolute(OAK_PLANKS, x, y, 14, None, None);
            }
        }
        for z in 11..14 {
            editor.set_block_absolute(RED_CARPET, 13, 1, z, None, None);
        }
        lift_carpets(&mut editor, &house);
        let rug = [11, 12, 13].map(|z| editor.get_block_absolute(13, 1, z) == Some(RED_CARPET));
        assert_eq!(rug, [true, true, false]);
    }

    #[test]
    fn an_open_door_stands_before_a_wall() {
        // Walls of the cell at (13, 16) by side: the wall, then where the leaf lies.
        let (n, s, w, e) = ((0, -1), (0, 1), (-1, 0), (1, 0));
        for (walls, expect) in [
            (vec![w, e], w),
            (vec![e], e),
            (vec![w], w),
            (vec![n], n),
            (vec![s, e], e),
        ] {
            let mut editor = empty();
            let mut house = room(&mut editor, false);
            house.doors = vec![((13, 15), n)];
            for half in ["lower", "upper"] {
                // Facing north, the hinge on the left: open, the leaf lies in the west.
                let door = [("facing", "north"), ("half", half), ("hinge", "left")];
                let y = if half == "lower" { 1 } else { 2 };
                let door = with_props(OAK_DOOR, &door);
                editor.set_block_with_properties_absolute(door, 13, y, 16, None, None);
            }
            for (dx, dz) in walls {
                editor.set_block_absolute(OAK_PLANKS, 13 + dx, 2, 16 + dz, None, None);
            }
            hang_doors(&mut editor, &house);
            assert_eq!(leaf(&editor, [13, 1, 16]), Some(expect));
            assert_eq!(leaf(&editor, [13, 2, 16]), Some(expect));
        }
    }

    #[test]
    fn a_sill_in_the_way_becomes_a_slab() {
        let mut editor = empty();
        let house = room(&mut editor, false);
        for (z, y, open) in [(11, 2, "false"), (12, 2, "true"), (13, 4, "false")] {
            editor.set_block_absolute(STONE, 18, 0, z, None, None);
            let sill = [("facing", "east"), ("half", "top"), ("open", open)];
            let sill = with_props(IRON_TRAPDOOR, &sill);
            editor.set_block_with_properties_absolute(sill, 18, y, z, None, None);
        }
        board_sills(&mut editor, &house);
        let now = [(11, 2), (12, 2), (13, 4)].map(|(z, y)| editor.get_block_absolute(18, y, z));
        let kept = Some(IRON_TRAPDOOR);
        assert_eq!(now, [Some(SMOOTH_STONE_SLAB), kept, kept]);
    }

    #[test]
    fn a_hole_gets_one_step_out_of_it() {
        let mut editor = empty();
        // Level ground with a hole of two by two, two deep, and one of four deep.
        for (x, z) in (0..80).flat_map(|x| (0..80).map(move |z| (x, z))) {
            let deep = match (x, z) {
                (20..=21, 20..=21) => 2,
                (30, 30) => 4,
                _ => 0,
            };
            for y in 0..=9 - deep {
                editor.set_block_absolute(STONE, x, y, z, None, None);
            }
        }
        let ways = |editor: &WorldEditor| route(editor, &[[24, 10, 24]], &|_| true);
        let way = ways(&editor);
        assert!(way.contains_key(&[20, 8, 20]));
        step_out(&mut editor, &way);
        let filled = |y: i32| {
            around((20, 20), 1)
                .filter(|&(x, z)| editor.get_block_absolute(x, y, z).is_some())
                .count()
        };
        assert_eq!((filled(8), filled(9)), (5 + 1, 5));
        let back = route(&editor, &[[21, 8, 21]], &|_| true);
        assert!(back.contains_key(&[24, 10, 24]));
        assert_eq!(
            editor.get_block_absolute(30, 6, 30),
            None,
            "nobody falls that deep"
        );
    }

    #[test]
    fn nobody_walks_through_an_open_leaf() {
        let mut editor = empty();
        let house = room(&mut editor, false);
        for (x, y) in (10..17).flat_map(|x| (1..3).map(move |y| (x, y))) {
            if x != 13 {
                editor.set_block_absolute(OAK_PLANKS, x, y, 13, None, None);
            }
        }
        let way = |editor: &WorldEditor| indoors(editor, &house, &within(&house));
        assert!(steps_to(&way(&editor), [13, 1, 12]).is_some());
        // The leaf of this one lies in the south, where they come from.
        let door = with_props(
            OAK_DOOR,
            &[("facing", "west"), ("half", "lower"), ("hinge", "left")],
        );
        editor.set_block_with_properties_absolute(door, 13, 1, 13, None, None);
        assert!(steps_to(&way(&editor), [13, 1, 12]).is_none());
        hang_doors(&mut editor, &house);
        assert!(steps_to(&way(&editor), [13, 1, 12]).is_some());
    }

    #[test]
    fn a_flat_upstairs_counts_when_the_stairs_lead_there() {
        let mut editor = empty();
        let mut house = room(&mut editor, false);
        for &(x, z) in &house.cells {
            // The hole over the stairs, along x = 16.
            if x != 16 || !(11..=15).contains(&z) {
                editor.set_block_absolute(OAK_PLANKS, x, 4, z, None, None);
            }
        }
        for (z, part) in [(10, "head"), (11, "foot")] {
            let bed = with_props(WHITE_BED, &[("facing", "north"), ("part", part)]);
            editor.set_block_with_properties_absolute(bed, 10, 5, z, None, None);
        }
        house.homes = vec![0, 4];
        house.flats = true;
        assert_eq!(beds(&editor, &house).len(), 1, "no stairs yet");
        for (z, y) in [(14, 1), (13, 2), (12, 3), (11, 4)] {
            editor.set_block_absolute(OAK_STAIRS, 16, y, z, None, None);
        }
        let homes = beds(&editor, &house);
        assert_eq!(homes.len(), 2, "{homes:?}");
        assert!(homes.iter().any(|h| h[0].head == [10, 5, 10]));
        house.flats = false;
        assert_eq!(beds(&editor, &house).len(), 1, "one home, two beds");
    }
}
