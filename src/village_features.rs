//! What a village has besides its villagers: wells with bells, golems, cats, animals in
//! closed yards and light in the streets.

use crate::block_definitions::*;
use crate::bresenham::bresenham_line;
use crate::deterministic_rng::coord_rng;
use crate::element_processing::structure_kit::{with_prop, with_props};
use crate::osm_parser::ProcessedElement;
use crate::villagers::{around, bell_beside, meeting_fits, Bounds, House, Settings};
use crate::villages::{Village, Villages};
use crate::world_editor::WorldEditor;
use fastnbt::Value;
use fnv::FnvHashSet;
use rand::RngExt;
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

type Xz = (i32, i32);
const SIDES: [Xz; 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
/// A church or square this near the place point takes the main bell.
const ANCHOR_REACH: f64 = 100.0;
/// No tree is planted this near a bell or a well: no crown over them.
const TREE_KEEP: i32 = 6;
/// One street light per square of this side.
const LIGHT_EVERY: i32 = 14;
/// What may be cleared round a bell.
const PLANTS: &[Block] = &[GRASS, FERN, DEAD_BUSH, TALL_GRASS_BOTTOM, TALL_GRASS_TOP];

/// Where a bell goes; chosen from the whole data, so every piece knows it.
#[derive(Clone, Debug)]
pub struct Spot {
    at: Xz,
    #[allow(dead_code)] // says which village the spot belongs to
    village: u64,
    /// With a well, where the map has none.
    well: bool,
    golem: bool,
}

pub struct VillageRun {
    pub villages: Arc<Villages>,
    /// None where only the fields are watered.
    pub settings: Option<Settings>,
    spots: Vec<Spot>,
    farmyards: Vec<Xz>,
    /// Columns of the landmarks, which are stamped after the bells: none is hung there.
    pub keep_off: std::sync::OnceLock<std::collections::HashSet<Xz>>,
}

fn middle(element: &ProcessedElement) -> Option<Xz> {
    let nodes: Vec<Xz> = match element {
        ProcessedElement::Node(n) => vec![(n.x, n.z)],
        ProcessedElement::Way(w) => w.nodes.iter().map(|n| (n.x, n.z)).collect(),
        ProcessedElement::Relation(_) => Vec::new(),
    };
    let (mut x0, mut x1, mut z0, mut z1) = (i32::MAX, i32::MIN, i32::MAX, i32::MIN);
    for (x, z) in &nodes {
        (x0, x1) = (x0.min(*x), x1.max(*x));
        (z0, z1) = (z0.min(*z), z1.max(*z));
    }
    (!nodes.is_empty()).then(|| ((x0 + x1) / 2, (z0 + z1) / 2))
}

fn is_square(tags: &HashMap<String, String>) -> bool {
    let is = |k: &str, v: &str| tags.get(k).is_some_and(|t| t == v);
    is("place", "square") || is("landuse", "village_green") || is("amenity", "marketplace")
}

fn is_church(tags: &HashMap<String, String>) -> bool {
    tags.get("building")
        .is_some_and(|b| matches!(b.as_str(), "church" | "cathedral" | "chapel"))
        || tags.get("amenity").is_some_and(|a| a == "place_of_worship")
}

/// Where nothing can stand, and where the ways are.
struct Ground<'a> {
    blocked: &'a dyn Fn(i32, i32) -> bool,
    way: &'a dyn Fn(i32, i32) -> bool,
}

/// The first cell out from `from` with open ground two blocks round it (no wall, roof edge,
/// road or water), beside a way if one is near.
fn clear_near(from: Xz, ground: &Ground) -> Option<Xz> {
    let free = |c: Xz| around(c, 2).all(|(x, z)| !(ground.blocked)(x, z));
    let by_way = |c: Xz| around(c, 4).any(|(x, z)| (ground.way)(x, z));
    let first = |reach: i32, fits: &dyn Fn(Xz) -> bool| {
        (0..=reach).find_map(|r| {
            around(from, r)
                .filter(|c| (c.0 - from.0).abs().max((c.1 - from.1).abs()) == r)
                .find(|&c| fits(c))
        })
    };
    first(16, &|c| free(c) && by_way(c)).or_else(|| first(30, &free))
}

fn ring_of(c: Xz, middle: Xz) -> i32 {
    (c.0 - middle.0).abs().max((c.1 - middle.1).abs())
}

fn dist(a: Xz, b: Xz) -> f64 {
    f64::from(a.0 - b.0).hypot(f64::from(a.1 - b.1))
}

fn spots_of(
    village: &Village,
    villages: &Villages,
    elements: &[ProcessedElement],
    ground: &Ground,
) -> Vec<Spot> {
    let point = (village.x.round() as i32, village.z.round() as i32);
    let mine = |c: Xz| villages.at(c.0, c.1).is_some_and(|v| v.id == village.id);
    let found = |test: &dyn Fn(&HashMap<String, String>) -> bool| {
        let mut list: Vec<Xz> = elements
            .iter()
            .filter(|e| test(e.tags()))
            .filter_map(middle)
            .filter(|c| mine(*c))
            .collect();
        list.sort_by(|a, b| dist(*a, point).total_cmp(&dist(*b, point)).then(a.cmp(b)));
        list
    };
    let churches = found(&is_church);
    // A mapped square near the point, else a church, else the point itself.
    let anchor = found(&is_square)
        .into_iter()
        .find(|c| dist(*c, point) <= 40.0)
        .or_else(|| {
            churches
                .iter()
                .copied()
                .find(|c| dist(*c, point) <= ANCHOR_REACH)
        })
        .unwrap_or(point);
    let Some(main) = clear_near(anchor, ground) else {
        return Vec::new();
    };
    let mapped_well = !found(&|t| {
        t.get("man_made")
            .is_some_and(|m| m == "water_well" || m == "well")
    })
    .is_empty();
    let mut spots = vec![Spot {
        at: main,
        village: village.id,
        well: !mapped_well,
        golem: true,
    }];
    let mut second_golem = true;
    for church in churches {
        let Some(at) = clear_near(church, ground) else {
            continue;
        };
        if spots.iter().any(|s| dist(s.at, at) < 16.0) {
            continue;
        }
        // One golem per 64 blocks.
        let golem = second_golem && dist(main, at) > 64.0;
        second_golem &= !golem;
        spots.push(Spot {
            at,
            village: village.id,
            well: false,
            golem,
        });
    }
    spots
}

/// The cells under walls, fences and hedges, which the building and road masks leave out.
fn barrier_cells(elements: &[ProcessedElement]) -> FnvHashSet<Xz> {
    let mut cells = FnvHashSet::default();
    for element in elements {
        let ProcessedElement::Way(way) = element else {
            continue;
        };
        if !way.tags.contains_key("barrier") {
            continue;
        }
        for pair in way.nodes.windows(2) {
            let line = bresenham_line(pair[0].x, 0, pair[0].z, pair[1].x, 0, pair[1].z);
            cells.extend(line.into_iter().map(|(x, _, z)| (x, z)));
        }
    }
    cells
}

impl VillageRun {
    pub fn new(
        villages: Arc<Villages>,
        settings: Option<Settings>,
        elements: &[ProcessedElement],
        blocked: &dyn Fn(i32, i32) -> bool,
        way: &dyn Fn(i32, i32) -> bool,
    ) -> Self {
        let (mut spots, mut farmyards) = (Vec::new(), Vec::new());
        if settings.is_some() {
            let barriers = barrier_cells(elements);
            let blocked = |x: i32, z: i32| blocked(x, z) || barriers.contains(&(x, z));
            let ground = Ground {
                blocked: &blocked,
                way,
            };
            for village in villages.list() {
                spots.extend(spots_of(village, &villages, elements, &ground));
            }
            farmyards = elements
                .iter()
                .filter(|e| e.tags().get("landuse").is_some_and(|l| l == "farmyard"))
                .filter_map(middle)
                .collect();
        }
        Self {
            villages,
            settings,
            spots,
            farmyards,
            keep_off: Default::default(),
        }
    }

    /// Whether a bell or well stands so near (x, z) that a tree there would hang over it.
    pub fn keeps_clear(&self, x: i32, z: i32) -> bool {
        let near = |c: Xz| (c.0 - x).abs().max((c.1 - z).abs()) <= TREE_KEEP;
        self.spots.iter().any(|s| near(s.at))
    }
}

/// Where people meet: a bell at `[x, y, z]`, or a well with the bell beside it, which is
/// what they gather round. Gives the bell's place.
pub(crate) fn meeting_place(editor: &mut WorldEditor, at: [i32; 3], well: bool) -> [i32; 3] {
    let beside = well.then(|| bell_beside(editor, at)).flatten();
    if beside.is_some() {
        bucket_well(editor, at);
    }
    let c = beside.unwrap_or((at[0], at[2]));
    bell(editor, c);
    [c.0, editor.get_ground_level(c.0, c.1) + 1, c.1]
}

/// What the wells of a country are built of: ring, posts, roof planks, stairs and slab.
fn well_blocks(country: &str) -> [Block; 5] {
    match country {
        "JP" | "KR" | "KP" | "CN" | "TW" | "VN" => [
            COBBLED_DEEPSLATE,
            DARK_OAK_FENCE,
            DARK_OAK_PLANKS,
            DARK_OAK_STAIRS,
            DARK_OAK_SLAB,
        ],
        "IN" | "BD" | "NP" | "LK" | "PK" | "MM" | "TH" | "KH" | "LA" | "ID" => [
            BRICK,
            JUNGLE_FENCE,
            ACACIA_PLANKS,
            ACACIA_STAIRS,
            ACACIA_SLAB,
        ],
        "MA" | "DZ" | "TN" | "LY" | "EG" | "SD" | "MR" | "ML" | "NE" | "TD" | "SN" | "BF"
        | "NG" | "SA" | "YE" | "OM" | "IQ" | "IR" | "AF" => [
            MUD_BRICKS,
            OAK_FENCE,
            MUD_BRICKS,
            MUD_BRICK_STAIRS,
            MUD_BRICK_SLAB,
        ],
        "IT" | "ES" | "PT" | "GR" | "HR" | "AL" | "MT" | "CY" | "MX" | "PE" | "CO" | "EC" => {
            [STONE_BRICKS, SPRUCE_FENCE, BRICK, BRICK_STAIRS, BRICK_SLAB]
        }
        _ => [
            COBBLESTONE,
            SPRUCE_FENCE,
            SPRUCE_PLANKS,
            SPRUCE_STAIRS,
            SPRUCE_SLAB,
        ],
    }
}

/// A draw well: water in a stone ring, two posts, a small roof and a bucket on its chain. The
/// bucket hangs right over the ring, so nobody falls in.
fn bucket_well(editor: &mut WorldEditor, [x, y, z]: [i32; 3]) {
    let (lat, lon) = editor.geo_at(x, z);
    let [ring, post, planks, stairs, slab] =
        well_blocks(crate::country::of_place(lat, lon).unwrap_or_default());
    let mut put = |block: BlockWithProperties, dx: i32, dy: i32, dz: i32| {
        let at = (x + dx, y + dy, z + dz);
        editor.set_block_with_properties_absolute(block, at.0, at.1, at.2, None, Some(&[]));
    };
    for (dx, dz) in around((0, 0), 1) {
        let block = if (dx, dz) == (0, 0) { WATER } else { ring };
        (-2..=0).for_each(|dy| put(BlockWithProperties::simple(block), dx, dy, dz));
        (1..=2).for_each(|dy| put(BlockWithProperties::simple(AIR), dx, dy, dz));
    }
    for dx in -1..=1 {
        for (dz, facing) in [(-1, StairFacing::South), (1, StairFacing::North)] {
            let stair = create_stair_with_properties(stairs, facing, StairShape::Straight);
            put(stair, dx, 3, dz);
        }
        put(BlockWithProperties::simple(planks), dx, 3, 0);
        put(BlockWithProperties::simple(slab), dx, 4, 0);
    }
    for dy in 1..=2 {
        for dx in [-1, 1] {
            put(BlockWithProperties::simple(post), dx, dy, 0);
        }
    }
    put(BlockWithProperties::simple(HOPPER), 0, 1, 0);
    put(with_prop(CHAIN_X, "axis", "y"), 0, 2, 0);
}

pub(crate) fn bell(editor: &mut WorldEditor, (x, z): Xz) {
    let y = editor.get_ground_level(x, z);
    for dz in -1..=1 {
        for dx in -1..=1 {
            for dy in 1..=2 {
                editor.set_block_absolute(AIR, x + dx, y + dy, z + dz, Some(PLANTS), None);
            }
        }
    }
    // On the ground, not on a post: a villager keeps a bell only if it can path onto it.
    let block = with_props(BELL, &[("attachment", "floor"), ("facing", "north")]);
    editor.set_block_with_properties_absolute(block, x, y + 1, z, None, Some(&[]));
    editor.set_block_entity_plain_absolute("minecraft:bell", x, y + 1, z);
}

/// Whether something `2 * r + 1` wide and `h` high can stand at (x, z): solid ground under
/// all of it and nothing in it.
fn room(editor: &WorldEditor, (x, z): Xz, r: i32, h: i32) -> bool {
    let y = editor.get_ground_level(x, z) + 1;
    (-r..=r).all(|dz| {
        (-r..=r).all(|dx| {
            let (x, z) = (x + dx, z + dz);
            editor
                .get_block_absolute(x, y - 1, z)
                .is_some_and(|b| b != AIR && b != WATER && !PLANTS.contains(&b))
                && (y..y + h).all(|y| {
                    editor
                        .get_block_absolute(x, y, z)
                        .is_none_or(|b| b == AIR || b == LIGHT || PLANTS.contains(&b))
                })
        })
    })
}

/// The nearest place beside a bell with room for a golem (1.4 wide, 2.7 high).
fn golem_spot(editor: &WorldEditor, (x, z): Xz, bounds: Bounds) -> Option<Xz> {
    (2..=5)
        .flat_map(|r| [(0, r), (r, 0), (0, -r), (-r, 0), (r, r), (-r, -r)])
        .map(|(dx, dz)| (x + dx, z + dz))
        .find(|&c| bounds.contains(c) && room(editor, c, 1, 3))
}

fn animal(editor: &mut WorldEditor, id: &str, (x, z): Xz, extra: Vec<(&str, Value)>) {
    let y = editor.get_ground_level(x, z) + 1;
    let mut data: HashMap<String, Value> =
        extra.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
    data.insert("PersistenceRequired".to_string(), Value::Byte(1));
    editor.add_living(id, x, y, z, data);
}

/// The ground cells of a yard closed by a fence, walked from `from`; `None` in the open.
fn fenced_yard(editor: &WorldEditor, from: Xz, bounds: Bounds) -> Option<Vec<Xz>> {
    let y = editor.get_ground_level(from.0, from.1);
    let open = |(x, z): Xz| {
        editor
            .get_block_absolute(x, y + 1, z)
            .is_none_or(|b| b == AIR || PLANTS.contains(&b))
    };
    if !open(from) {
        return None;
    }
    let mut seen: FnvHashSet<Xz> = [from].into_iter().collect();
    let mut queue: VecDeque<Xz> = [from].into();
    let mut yard = Vec::new();
    let mut fenced = false;
    while let Some((x, z)) = queue.pop_front() {
        yard.push((x, z));
        for (dx, dz) in SIDES {
            let next = (x + dx, z + dz);
            if seen.contains(&next) {
                continue;
            }
            // Uneven ground or the edge of what this piece owns: not surely closed.
            if !bounds.contains(next) || editor.get_ground_level(next.0, next.1) != y {
                return None;
            }
            if open(next) {
                seen.insert(next);
                queue.push_back(next);
                if seen.len() > 300 {
                    return None;
                }
            } else {
                fenced |= editor
                    .get_block_absolute(next.0, y + 1, next.1)
                    .is_some_and(|b| {
                        b.name().ends_with("_fence") || b.name().ends_with("_fence_gate")
                    });
            }
        }
    }
    (fenced && yard.len() >= 9).then_some(yard)
}

/// Everything of the villages in `bounds`, from the houses kept while they were built.
pub fn finish(editor: &mut WorldEditor, run: &VillageRun, bounds: Bounds) {
    let houses: Vec<House> = editor.take_houses();
    let Some(settings) = &run.settings else {
        return;
    };
    // The bells that stand in this piece; villagers that walk to none get more.
    let mut bells: Vec<[i32; 3]> = Vec::new();
    for spot in run.spots.iter().filter(|s| bounds.contains(s.at)) {
        let level = |c: Xz| [c.0, editor.get_ground_level(c.0, c.1) + 1, c.1];
        // What was planned from the map alone may lie in a hedge or on a slope.
        let near = |well: bool| {
            (0..=12)
                .flat_map(|r| around(spot.at, r).filter(move |c| ring_of(*c, spot.at) == r))
                .find(|&c| meeting_fits(editor, level(c), well, bounds))
        };
        // Open sky over it in either case: a bell is never put under a roof or into a wall.
        let well = spot.well.then(|| near(true)).flatten();
        let Some(site) = well.or_else(|| near(false)) else {
            continue;
        };
        let at = meeting_place(editor, level(site), well.is_some());
        bells.push(at);
        let beside = (spot.golem && settings.villagers > 0)
            .then(|| golem_spot(editor, (at[0], at[2]), bounds))
            .flatten();
        if let Some(beside) = beside {
            animal(
                editor,
                "minecraft:iron_golem",
                beside,
                vec![("PlayerCreated", Value::Byte(0))],
            );
        }
    }

    let light = with_prop(LIGHT, "level", "12");
    for house in &houses {
        for &((x, z), (dx, dz)) in &house.doors {
            // Over the step outside the door.
            let out = (x - 2 * dx, z - 2 * dz);
            if bounds.contains(out) {
                editor.set_block_with_properties_absolute(
                    light.clone(),
                    out.0,
                    house.floor_y + 3,
                    out.1,
                    None,
                    None,
                );
            }
        }
    }
    let squares = |lo: i32, hi: i32| lo.div_euclid(LIGHT_EVERY)..=hi.div_euclid(LIGHT_EVERY);
    for sz in squares(bounds.min_z, bounds.max_z) {
        for sx in squares(bounds.min_x, bounds.max_x) {
            let mid = (
                sx * LIGHT_EVERY + LIGHT_EVERY / 2,
                sz * LIGHT_EVERY + LIGHT_EVERY / 2,
            );
            // The road cell of the square nearest its middle.
            let street = (0..LIGHT_EVERY * LIGHT_EVERY)
                .map(|i| {
                    (
                        sx * LIGHT_EVERY + i % LIGHT_EVERY,
                        sz * LIGHT_EVERY + i / LIGHT_EVERY,
                    )
                })
                .filter(|&c| bounds.contains(c) && editor.surface_is_sealed(c.0, c.1))
                .min_by_key(|c| ((c.0 - mid.0).pow(2) + (c.1 - mid.1).pow(2), *c));
            if let Some((x, z)) = street.filter(|c| run.villages.at(c.0, c.1).is_some()) {
                let y = editor.get_ground_level(x, z) + 3;
                editor.set_block_with_properties_absolute(light.clone(), x, y, z, None, None);
            }
        }
    }

    if settings.villagers > 0 {
        cats_and_animals(editor, run, settings, &houses, bounds);
    }

    let village_homes = |c: Xz| run.villages.at(c.0, c.1).map_or(0, |v| v.houses);
    crate::villagers::populate(editor, houses, settings, bounds, &village_homes, bells);
}

fn cats_and_animals(
    editor: &mut WorldEditor,
    run: &VillageRun,
    settings: &Settings,
    houses: &[House],
    bounds: Bounds,
) {
    const CATS: [&str; 4] = ["tabby", "black", "red", "white"];
    const FARM: [&str; 4] = ["cow", "sheep", "pig", "chicken"];
    let cell = |c: Xz| (c.0.div_euclid(64), c.1.div_euclid(64));
    let mut ordered: Vec<&House> = houses.iter().collect();
    ordered.sort_by_key(|h| h.id);
    let (mut catted, mut yarded) = (FnvHashSet::default(), FnvHashSet::default());
    for house in &ordered {
        let Some(&((x, z), (dx, dz))) = house.doors.first() else {
            continue;
        };
        let out = (x - 2 * dx, z - 2 * dz);
        if !bounds.contains(out) || house.homes.is_empty() || !room(editor, out, 0, 1) {
            continue;
        }
        let (cx, cz) = cell(out);
        let mut draw = coord_rng(cx, cz, 0x0717_0CA7);
        // Some one cell in eight has a cat.
        if draw.random_range(0..8) == 0 && catted.insert((cx, cz)) {
            let variant = Value::String(format!("minecraft:{}", CATS[draw.random_range(0..4)]));
            animal(editor, "minecraft:cat", out, vec![("variant", variant)]);
        }
    }
    if !settings.farms {
        return;
    }
    // Beside farm buildings' doors and in farmyards, where a fence closes the ground in.
    let farm_doors = ordered
        .iter()
        .filter(|h| h.job == Some(crate::villagers::Job::Farmer))
        .flat_map(|h| h.doors.iter())
        .map(|&((x, z), (dx, dz))| (x - 2 * dx, z - 2 * dz));
    let yards: Vec<Xz> = run.farmyards.iter().copied().chain(farm_doors).collect();
    for from in yards {
        if !bounds.contains(from)
            || run.villages.at(from.0, from.1).is_none()
            || yarded.contains(&cell(from))
        {
            continue;
        }
        let Some(yard) = fenced_yard(editor, from, bounds) else {
            continue;
        };
        let (cx, cz) = cell(from);
        yarded.insert((cx, cz));
        let kind = FARM[coord_rng(cx, cz, 0x0717_FA23).random_range(0..4)];
        for at in yard.iter().step_by(yard.len() / 3).take(3) {
            animal(editor, &format!("minecraft:{kind}"), *at, Vec::new());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_golem_stands_only_where_it_fits() {
        let bbox =
            crate::coordinate_system::cartesian::XZBBox::rect_from_min_max(0, 0, 63, 63).unwrap();
        let llbbox =
            crate::coordinate_system::geographic::LLBBox::new(54.0, 9.0, 54.001, 9.001).unwrap();
        let mut editor = WorldEditor::new(std::path::PathBuf::from("unused"), &bbox, llbbox);
        for x in 0..64 {
            for z in 0..64 {
                editor.set_block_absolute(OAK_PLANKS, x, 0, z, None, None);
            }
        }
        let bounds = Bounds {
            min_x: 0,
            max_x: 63,
            min_z: 0,
            max_z: 63,
        };
        assert_eq!(golem_spot(&editor, (20, 20), bounds), Some((20, 22)));
        editor.set_block_absolute(OAK_PLANKS, 20, 2, 23, None, None);
        assert_eq!(golem_spot(&editor, (20, 20), bounds), Some((22, 20)));
        assert!(!room(&editor, (20, 23), 0, 3));
    }

    #[test]
    fn a_bell_keeps_two_blocks_from_walls_and_takes_the_way_side() {
        // A wall along z = 0 and a way along x = 10.
        let blocked = |x: i32, z: i32| z == 0 || x == 10;
        let way = |x: i32, _: i32| x == 10;
        let ground = Ground {
            blocked: &blocked,
            way: &way,
        };
        let (x, z) = clear_near((0, 0), &ground).unwrap();
        assert!(z.abs() > 2 && (x - 10).abs() > 2 && (x - 10).abs() <= 4);
    }
}
