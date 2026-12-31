//! Homes round a yard of their own, and homes with a stair on the outer wall
//! (`yard.courtyard`, `yard.outside_stairs`).
//!
//! `courtyard` cuts the yard out of the outline before anything is planned, as an inner ring of
//! the map would, so walls, windows, rooms and roof go round it by themselves. `build` lays its
//! ground and opens its door, and puts up the stair.

use super::*;
use crate::floodfill::flood_fill_area;

type Cell = (i32, i32);

const SIDES: [Cell; 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];
/// From the outer wall to the wall of the yard, in blocks: a room three deep.
const WING: f64 = 4.0;
/// The same in a house too narrow for that, whose yard is a light well between two passages.
const PASSAGE: f64 = 3.0;
/// Shortest and longest side, in blocks, of a house round a light well.
const WELL_HOUSE: (f64, f64) = (9.5, 14.0);
/// Longest side of a yard, in blocks.
const LONGEST: f64 = 16.0;
/// Most stairs from an upper floor down to the ground.
const MAX_STAIRS: i32 = 9;

fn wants(look: &Regional, field: Field) -> bool {
    #[cfg(test)]
    if tests::ALL.get() {
        return true;
    }
    matches!(look.usage, Use::House | Use::Flats | Use::Farm) && look.is(field) == Some(true)
}

/// The inner ring of a home that stands round a yard, where its kit has such homes and the
/// outline is wide enough for rooms on all sides.
pub(in super::super) fn courtyard(
    look: &Regional,
    element: &ProcessedWay,
    scale: f64,
) -> Option<HolePolygon> {
    let tags = &element.tags;
    if !wants(look, Field::YardCourtyard)
        || scale < 0.7
        || BuildingCondition::from_tags(tags) != BuildingCondition::Normal
        || ["building:part", "min_height", "building:min_level"]
            .iter()
            .any(|k| tags.contains_key(*k))
        // A roof mapped as one shape has no hole.
        || tags.get("roof:shape").is_some_and(|s| s != "flat")
    {
        return None;
    }
    // A building the area's edge cuts has its yard where the whole one has it.
    let ring = crate::models_3d::footprint::whole_ring(tags).unwrap_or_else(|| {
        let at = |n: &ProcessedNode| [f64::from(n.x), f64::from(n.z)];
        element.nodes.iter().map(at).collect()
    });
    let storeys = tags
        .get("building:levels")
        .and_then(|l| l.trim().parse::<f64>().ok())
        .unwrap_or(2.0);
    let corners = inner_ring(&ring, storeys, scale)?;
    let node = |(i, &(x, z)): (usize, &Cell)| ProcessedNode {
        id: i as u64 % 4 + 1,
        tags: Default::default(),
        x,
        z,
    };
    let nodes = corners.iter().chain(&corners[..1]).enumerate().map(node);
    Some(HolePolygon {
        way: ProcessedWay {
            // Apart from every way of the map and every ring of a relation.
            id: element.id ^ (0x43 << 56),
            tags: HashMap::new(),
            nodes: nodes.collect(),
        },
        add_walls: true,
    })
}

/// The corners of the largest yard in the middle of an outline, square to its longest wall.
fn inner_ring(ring: &[[f64; 2]], storeys: f64, scale: f64) -> Option<[Cell; 4]> {
    let edges = |r: &[[f64; 2]]| -> Vec<([f64; 2], [f64; 2])> {
        r.windows(2).map(|w| (w[0], w[1])).collect()
    };
    let len = |(a, b): &([f64; 2], [f64; 2])| (b[0] - a[0]).hypot(b[1] - a[1]);
    let longest = edges(ring)
        .into_iter()
        .reduce(|a, b| if len(&b) > len(&a) + 1e-6 { b } else { a })?;
    let l = len(&longest);
    if l < WING {
        return None;
    }
    let (ux, uz) = (
        (longest.1[0] - longest.0[0]) / l,
        (longest.1[1] - longest.0[1]) / l,
    );
    // Along the wall and square to it.
    let turned: Vec<[f64; 2]> = ring
        .iter()
        .map(|&[x, z]| [x * ux + z * uz, z * ux - x * uz])
        .collect();
    let edges = edges(&turned);
    let bound = |k: usize| {
        let v = turned.iter().map(|p| p[k]);
        (
            v.clone().fold(f64::INFINITY, f64::min),
            v.fold(f64::NEG_INFINITY, f64::max),
        )
    };
    let (a, b) = (bound(0), bound(1));
    if (a.1 - a.0).min(b.1 - b.0) < WELL_HOUSE.0 || (a.1 - a.0).max(b.1 - b.0) > 120.0 {
        return None;
    }
    let inside = |[p, q]: [f64; 2]| {
        edges
            .iter()
            .filter(|(s, e)| {
                (s[1] > q) != (e[1] > q) && p < s[0] + (q - s[1]) / (e[1] - s[1]) * (e[0] - s[0])
            })
            .count()
            % 2
            == 1
    };
    let to_wall = |[p, q]: [f64; 2]| {
        edges
            .iter()
            .map(|(s, e)| {
                let d = [e[0] - s[0], e[1] - s[1]];
                let t = ((p - s[0]) * d[0] + (q - s[1]) * d[1]) / (d[0] * d[0] + d[1] * d[1]);
                let t = if t.is_finite() {
                    t.clamp(0.0, 1.0)
                } else {
                    0.0
                };
                (p - s[0] - t * d[0]).hypot(q - s[1] - t * d[1])
            })
            .fold(f64::INFINITY, f64::min)
    };
    // The deepest spot, the nearest to the middle among equals.
    let middle = [(a.0 + a.1) / 2.0, (b.0 + b.1) / 2.0];
    let mut best: Option<((i64, i64), [f64; 2])> = None;
    for i in 0..=(a.1 - a.0) as i32 {
        for j in 0..=(b.1 - b.0) as i32 {
            let p = [a.0 + f64::from(i), b.0 + f64::from(j)];
            if !inside(p) {
                continue;
            }
            let off = (p[0] - middle[0]).hypot(p[1] - middle[1]);
            let score = ((to_wall(p) * 2.0) as i64, -(off * 4.0) as i64);
            if best.is_none_or(|(s, _)| score > s) {
                best = Some((score, p));
            }
        }
    }
    let ((depth, _), at) = best?;
    if (depth as f64) / 2.0 < WELL_HOUSE.0 / 2.0 - 0.5 {
        return None;
    }
    // The largest box round it that no wall crosses; it may touch them.
    let mut size = [at[0] - 1.0, at[1] - 1.0, at[0] + 1.0, at[1] + 1.0];
    let crossed = |s: &[f64; 4]| {
        let s = [s[0] + 0.01, s[1] + 0.01, s[2] - 0.01, s[3] - 0.01];
        edges.iter().any(|&(p, q)| crosses(&s, p, q))
    };
    // A wall stops every side of a box inside a closed outline before it has left the outline's
    // bounds. A way that is not closed has a gap to grow out of for ever.
    let out = [a.0 - 1.0, b.0 - 1.0, a.1 + 1.0, b.1 + 1.0];
    let mut grows = [true; 4];
    while grows.contains(&true) {
        for k in 0..4 {
            if grows[k] {
                let step = if k < 2 { -0.5 } else { 0.5 };
                size[k] += step;
                if crossed(&size) {
                    size[k] -= step;
                    grows[k] = false;
                } else if (size[k] - out[k]) * step > 0.0 {
                    return None;
                }
            }
        }
    }
    let sides = [size[2] - size[0], size[3] - size[1]];
    let short = sides[0].min(sides[1]);
    // Off the grid a wall steps in and out by a block.
    let slants = ux.abs().min(uz.abs()) > 0.01;
    let well = short < 3.0 * WING && sides[0].max(sides[1]) >= WELL_HOUSE.1;
    let least = if well {
        PASSAGE + f64::from(slants) / 2.0
    } else {
        WING + f64::from(slants)
    } * scale.max(1.0);
    let wing = (short * 0.3).clamp(least, 7.0 * scale.max(1.0));
    // Three free blocks between the walls, two in a light well, more where they stand high.
    let open = short - 2.0 * wing;
    if open < (if well { 2.99_f64 } else { 3.99 }).max(storeys * 0.7 + 1.0) {
        return None;
    }
    let half = sides.map(|s| (s - 2.0 * wing).min(LONGEST).min(2.5 * open) / 2.0);
    let mid = [(size[0] + size[2]) / 2.0, (size[1] + size[3]) / 2.0];
    Some(
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(i, j)| {
            let (p, q) = (mid[0] + i * half[0], mid[1] + j * half[1]);
            (
                (p * ux - q * uz).round() as i32,
                (p * uz + q * ux).round() as i32,
            )
        }),
    )
}

/// Whether a stretch of wall runs through a box.
fn crosses(size: &[f64; 4], a: [f64; 2], b: [f64; 2]) -> bool {
    let (mut from, mut to) = (0.0_f64, 1.0_f64);
    for k in 0..2 {
        let (d, lo, hi) = (b[k] - a[k], size[k] - a[k], size[k + 2] - a[k]);
        if d.abs() < 1e-9 {
            if lo > 0.0 || hi < 0.0 {
                return false;
            }
            continue;
        }
        let (s, e) = (lo / d, hi / d);
        from = from.max(s.min(e));
        to = to.min(s.max(e));
    }
    from <= to
}

fn block(editor: &WorldEditor, (x, z): Cell, y: i32) -> Block {
    editor.get_block_absolute(x, y, z).unwrap_or(AIR)
}

fn free(b: Block) -> bool {
    b == AIR || b.name().ends_with("_carpet")
}

fn glass(b: Block) -> bool {
    b.name().ends_with("glass") || b.name().ends_with("glass_pane")
}

/// Sets a block whatever stands there.
fn put(editor: &mut WorldEditor, b: Block, (x, z): Cell, y: i32) {
    editor.set_block_absolute(b, x, y, z, None, Some(&[]));
}

/// A door leaf on the floor at row `y` of a wall that looks to `n`.
fn leaf(editor: &mut WorldEditor, base: Block, (x, z): Cell, y: i32, n: Cell) {
    let facing = facing_for_normal(n.0, n.1);
    for (dy, half) in [(1, "lower"), (2, "upper")] {
        let door = cached_prop_block(
            base,
            &[("half", half), ("facing", facing), ("hinge", "left")],
        );
        editor.set_block_with_properties_absolute(door, x, y + dy, z, None, Some(&[]));
    }
}

fn door_block(site: &Site, look: &Regional) -> Block {
    let style = site.entrances.first().map(|e| e.style);
    style
        .unwrap_or_else(|| entrances::steel(site.config, look))
        .base_block()
}

/// Finishes the yard inside the house and puts up the stair outside. Returns the lowest step of
/// the stair with the way off it, a way to a door like any other.
pub(super) fn build(
    editor: &mut WorldEditor,
    site: &Site,
    look: &Regional,
    court: Option<&HolePolygon>,
) -> Option<(Cell, Cell)> {
    if let Some(court) = court {
        furnish(editor, site, look, court);
    }
    climb(editor, site, look)
}

/// Ground, doors and what stands in the yard.
fn furnish(editor: &mut WorldEditor, site: &Site, look: &Regional, court: &HolePolygon) {
    let nodes = &court.way.nodes;
    let ring: FnvHashSet<Cell> = building_inset::ring_cells(nodes).collect();
    let corners: Vec<Cell> = nodes.iter().map(|n| (n.x, n.z)).collect();
    let mut open: Vec<Cell> = flood_fill_area(&corners, None);
    // What a road through the house takes stays its own.
    open.retain(|&(x, z)| {
        !ring.contains(&(x, z)) && !site.passages.contains(x, z) && !site.on_road(x, z)
    });
    open.sort_unstable();
    let yard: FnvHashSet<Cell> = open.iter().copied().collect();
    let floor = site.config.start_y_offset + site.config.abs_terrain_offset;
    let mut rng = element_rng(site.config.style_seed ^ 0xC0A7_0000_0000_0001);
    let sandy = matches!(
        editor.climate(),
        Climate::HotDesert | Climate::HotSteppe | Climate::ColdDesert
    );
    let paving = match yards::paving(look.word(Field::YardFront), look, rng.random(), sandy) {
        // Turns to dirt under anything solid.
        DIRT_PATH => COARSE_DIRT,
        block => block,
    };
    for &(x, z) in &open {
        let ground = editor.terrain_level(x, z).unwrap_or(floor);
        (ground + 1..floor).for_each(|y| put(editor, STONE, (x, z), y));
        put(editor, paving, (x, z), floor);
        (floor + 1..=ground).for_each(|y| put(editor, AIR, (x, z), y));
    }

    // Doors from the rooms, first where no window has to go, near the street door.
    let rooms: FnvHashSet<Cell> = site.floor.iter().copied().collect();
    let street = site.entrances.first().map_or((0, 0), |e| (e.x, e.z));
    let mut doors: Vec<((bool, i64), Cell, Cell)> = Vec::new();
    for &w in &ring {
        for n in SIDES {
            let (out, room) = ((w.0 + n.0, w.1 + n.1), (w.0 - n.0, w.1 - n.1));
            let beside = [(w.0 + n.1, w.1 + n.0), (w.0 - n.1, w.1 - n.0)];
            let fits = yard.contains(&out)
                && rooms.contains(&room)
                && beside.iter().all(|c| ring.contains(c))
                && !free(block(editor, room, floor))
                && (1..=2).all(|y| free(block(editor, room, floor + y)));
            if fits {
                let far = i64::from(w.0 - street.0).pow(2) + i64::from(w.1 - street.1).pow(2);
                let window = (1..=2).any(|y| glass(block(editor, w, floor + y)));
                doors.push(((window, far), w, n));
            }
        }
    }
    doors.sort_unstable();
    let mut kept: FnvHashSet<Cell> = FnvHashSet::default();
    let base = door_block(site, look);
    // A long yard has a second one at its other end.
    let other = doors.iter().rfind(|d| !d.0 .0).filter(|_| open.len() >= 30);
    let ends = [doors.first(), other];
    for &(_, w, n) in ends.into_iter().flatten() {
        if kept.insert((w.0 + n.0, w.1 + n.1)) {
            leaf(editor, base, w, floor, n);
        }
    }

    let clear = |c: Cell, r: i32| {
        (-r..=r).all(|dx| (-r..=r).all(|dz| yard.contains(&(c.0 + dx, c.1 + dz))))
    };
    // In i64: the map reaches 20 million blocks out, times the cells of the yard.
    let wide = |c: &Cell| (i64::from(c.0), i64::from(c.1));
    let sum = open.iter().map(wide);
    let sum = sum.fold((0, 0), |s, c| (s.0 + c.0, s.1 + c.1));
    let n = open.len().max(1) as i64;
    let from_middle = |c: &Cell| {
        let (x, z) = wide(c);
        (x * n - sum.0).abs() + (z * n - sum.1).abs()
    };
    let Some(&mid) = open.iter().min_by_key(|c| (from_middle(c), **c)) else {
        return;
    };
    let y = floor + 1;
    let round = |r: i32| {
        (-r..=r).flat_map(move |dx| (-r..=r).map(move |dz| ((mid.0 + dx, mid.1 + dz), (dx, dz))))
    };
    match rng.random_range(0..4) {
        0 | 1 if clear(mid, 2) => {
            put(editor, GRASS_BLOCK, mid, floor);
            (0..3).for_each(|dy| put(editor, OAK_LOG, mid, y + dy));
            for (c, (dx, dz)) in round(1) {
                for dy in 2..=3 {
                    if (dx, dz) != (0, 0) && (dy == 2 || dx * dz == 0) {
                        put(editor, OAK_LEAVES, c, y + dy);
                    }
                }
            }
            put(editor, OAK_LEAVES, mid, y + 3);
        }
        2 if clear(mid, 2) => {
            for (c, d) in round(1) {
                let rim = if d == (0, 0) {
                    WATER_CAULDRON
                } else {
                    STONE_BRICK_SLAB
                };
                put(editor, rim, c, y);
            }
        }
        _ if clear(mid, 1) => {
            let one = [WATER_CAULDRON, FLOWERING_AZALEA, AZALEA][rng.random_range(0..3)];
            put(editor, one, mid, y);
            if one != WATER_CAULDRON {
                put(editor, GRASS_BLOCK, mid, floor);
            }
        }
        _ => {}
    }
    // Pots and a light in the corners.
    let mut pots = [LANTERN, POTTED_RED_TULIP, POTTED_ALLIUM, POTTED_BLUE_ORCHID].into_iter();
    for &c in &open {
        let walls = SIDES.map(|d| ring.contains(&(c.0 + d.0, c.1 + d.1)));
        let corner = (0..4).any(|k| walls[k] && walls[(k + 1) % 4]);
        if corner && !kept.contains(&c) && block(editor, c, y) == AIR {
            match pots.next() {
                Some(pot) => put(editor, pot, c, y),
                None => break,
            }
        }
    }
}

/// A stair along the outer wall from the ground to a door on the first upper floor.
struct Climb {
    door: Cell,
    normal: Cell,
    /// Row of the upper floor.
    top: i32,
    /// The landing, then each step with the way up from it, and the side the wall is on.
    steps: Vec<(Cell, i32, Option<Cell>, Cell)>,
    foot: Cell,
}

fn climb(editor: &mut WorldEditor, site: &Site, look: &Regional) -> Option<(Cell, Cell)> {
    let config = site.config;
    if site.is_part()
        || site.scale < 0.7
        || config.ground != GroundFloor::Plain
        || config.building_height < 6
        || !wants(look, Field::YardOutsideStairs)
    {
        return None;
    }
    let Climb {
        door,
        normal,
        top,
        steps,
        foot,
    } = way_up(editor, site)?;
    let wall = config.own_wall();
    let timber = config.timber.is_some() || wall.name().ends_with("_planks");
    let (stone, rail) = if timber {
        (SPRUCE_PLANKS, SPRUCE_TRAPDOOR)
    } else {
        let plinth = config.base_course_block.unwrap_or(config.plinth);
        (plinth, DARK_OAK_TRAPDOOR)
    };
    let last = steps.last()?.0;
    for &(c, y, up, inward) in &steps {
        let ground = editor.terrain_level(c.0, c.1)?;
        for row in ground + 1..y {
            put(editor, stone, c, row);
            // A window the stair runs before is walled up behind it.
            let w = (c.0 + inward.0, c.1 + inward.1);
            if glass(block(editor, w, row)) {
                put(editor, wall, w, row);
            }
        }
        // Unlit light holds the headroom: neighbours and trees come later and fill bare air.
        for row in y + 1..=y + 2 {
            let light = cached_prop_block(LIGHT, &[("level", "0")]);
            entrances::put(editor, c, row, light);
        }
        match up {
            Some(up) => entrances::put(
                editor,
                c,
                y,
                entrances::stairs(stairs_true_colour(stone), up),
            ),
            None => {
                put(editor, stone, c, y);
                // A rail along the open side. On the steps it would hang in pieces.
                let side = make_open_trapdoor(rail, facing_for_normal(inward.0, inward.1));
                entrances::put(editor, c, y + 1, side);
            }
        }
        editor.keep_door_way(c.0, c.1);
    }
    editor.keep_door_way(foot.0, foot.1);
    leaf(editor, door_block(site, look), door, top, normal);
    Some((last, (foot.0 - last.0, foot.1 - last.1)))
}

/// The stair that costs the fewest windows, rather beside or behind the house than before it.
fn way_up(editor: &WorldEditor, site: &Site) -> Option<Climb> {
    let floor = site.config.start_y_offset + site.config.abs_terrain_offset;
    let rooms: FnvHashSet<Cell> = site.floor.iter().copied().collect();
    let mut walls: Vec<Cell> = building_inset::ring_cells(&site.element.nodes).collect();
    walls.sort_unstable();
    walls.dedup();
    let house: FnvHashSet<Cell> = rooms.iter().chain(&walls).copied().collect();
    let land = editor.yard_land();
    let usable = |c @ (x, z): Cell| {
        !house.contains(&c)
            && !site.on_road(x, z)
            && !site.foreign(x, z)
            && !site.passages.contains(x, z)
            && !editor.on_sunk_street(x, z)
            && !editor.is_mapped_water(x, z)
            && !editor.surface_is_sealed(x, z)
            && !land.as_ref().is_some_and(|l| l.holds(x, z))
            // Footprints leave the outline out, and an eave stands before the wall.
            && !(-2..=2).any(|a| (-2..=2).any(|b| site.foreign(x + a, z + b)))
    };
    let ground = |(x, z): Cell| editor.terrain_level(x, z).unwrap_or(floor);
    // Shutters, window bars and flower pots in the way are taken down, each at a price.
    let price = |c: Cell, to: i32| {
        (ground(c) + 1..=to).try_fold(0, |n, y| {
            let b = block(editor, c, y);
            if entrances::soft(b) {
                Some(n)
            } else if b == IRON_BARS
                || b.name().ends_with("_trapdoor")
                || b.name().starts_with("potted_")
            {
                Some(n + 1)
            } else {
                None
            }
        })
    };
    let front = site.entrances.first().map(|e| e.normal);
    let mut best: Option<(i32, Climb)> = None;
    for &w in &walls {
        for n in SIDES {
            let landing = (w.0 + n.0, w.1 + n.1);
            let room = (w.0 - n.0, w.1 - n.1);
            let beside = [(w.0 + n.1, w.1 + n.0), (w.0 - n.1, w.1 - n.0)];
            if !usable(landing)
                || editor.in_door_way(landing.0, landing.1)
                || !rooms.contains(&room)
                || !beside.iter().all(|c| house.contains(c))
            {
                continue;
            }
            // Where a storey stands inside.
            let top = (floor + 3..=floor + 6).find(|&y| {
                whole(block(editor, room, y))
                    && (1..=2)
                        .all(|k| free(block(editor, room, y + k)) && block(editor, w, y + k) != AIR)
            });
            let Some(top) = top.filter(|&t| t + 3 <= floor + site.config.building_height) else {
                continue;
            };
            let glazed = (1..=2).any(|k| glass(block(editor, w, top + k)));
            let start = 4 * i32::from(glazed) + 6 * i32::from(front == Some(n));
            for s in [1, -1] {
                let ahead = (n.1.abs() * s, n.0.abs() * s);
                let Some((cost, steps, foot)) = run(
                    editor, &house, &usable, &ground, &price, landing, n, ahead, top,
                ) else {
                    continue;
                };
                let cost = cost + start;
                if best.as_ref().is_none_or(|b| cost < b.0) {
                    let normal = n;
                    best = Some((
                        cost,
                        Climb {
                            door: w,
                            normal,
                            top,
                            steps,
                            foot,
                        },
                    ));
                }
            }
        }
    }
    let (_, climb) = best?;
    leads_out(site, &usable, &ground, climb.foot).then_some(climb)
}

fn whole(b: Block) -> bool {
    b != AIR && crate::element_processing::connected_blocks::whole_block(b)
}

type Steps = Vec<(Cell, i32, Option<Cell>, Cell)>;

/// Follows the wall down from a landing, round corners too, until the ground is level with the
/// next step. The cost counts the windows it covers.
#[allow(clippy::too_many_arguments)]
fn run(
    editor: &WorldEditor,
    house: &FnvHashSet<Cell>,
    usable: &dyn Fn(Cell) -> bool,
    ground: &dyn Fn(Cell) -> i32,
    price: &dyn Fn(Cell, i32) -> Option<i32>,
    landing: Cell,
    normal: Cell,
    mut ahead: Cell,
    top: i32,
) -> Option<(i32, Steps, Cell)> {
    let mut inward = (-normal.0, -normal.1);
    let mut cost = price(landing, top + 2)?;
    let mut steps: Steps = vec![(landing, top, None, inward)];
    let mut at = landing;
    let plus = |a: Cell, b: Cell| (a.0 + b.0, a.1 + b.1);
    for k in 1..=MAX_STAIRS + 1 {
        // One hand on the wall: into a corner that opens, straight on, or round one that shuts.
        if k > 1 && !house.contains(&plus(at, inward)) {
            (ahead, inward) = (inward, (-ahead.0, -ahead.1));
        } else if house.contains(&plus(at, ahead)) {
            (ahead, inward) = ((-inward.0, -inward.1), ahead);
        }
        let next = plus(at, ahead);
        let y = top - k + 1;
        if !usable(next) || editor.in_door_way(next.0, next.1) || steps.iter().any(|s| s.0 == next)
        {
            return None;
        }
        cost += price(next, y + 2)?;
        if ground(next) >= y {
            // Off the last step one also gets on, or to a side.
            return (k > 1).then_some((cost, steps, next));
        }
        let w = plus(next, inward);
        let covers = (ground(next) + 1..=y).any(|row| glass(block(editor, w, row)));
        cost += 2 * i32::from(covers);
        steps.push((next, y, Some((-ahead.0, -ahead.1)), inward));
        at = next;
    }
    None
}

/// Whether open ground leads from the foot of a stair to a street, or to a good deal of land.
fn leads_out(
    site: &Site,
    usable: &dyn Fn(Cell) -> bool,
    ground: &dyn Fn(Cell) -> i32,
    foot: Cell,
) -> bool {
    let mut seen: FnvHashSet<Cell> = [foot].into_iter().collect();
    let mut todo = std::collections::VecDeque::from([foot]);
    while let Some(c) = todo.pop_front() {
        for d in SIDES {
            let n = (c.0 + d.0, c.1 + d.1);
            // One jumps up a block, not two.
            if (ground(n) - ground(c)).abs() > 1 {
                continue;
            }
            if site.on_road(n.0, n.1) || seen.len() > 400 {
                return true;
            }
            if usable(n) && seen.insert(n) {
                todo.push_back(n);
            }
        }
    }
    false
}

#[cfg(test)]
pub(super) mod tests {
    use super::entrances::tests::{built_on, Built, Case};
    use super::*;

    thread_local! {
        /// Every home asks for a courtyard and an outer stair.
        pub(super) static ALL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    /// A house on the test's ground; with `all` it has a courtyard and an outer stair.
    pub(in super::super) fn house(
        id: u64,
        size: Cell,
        drop: i32,
        fenced: bool,
        all: bool,
    ) -> Built {
        let case = Case {
            id,
            kind: entrances::Kind::Flush,
            drop,
            yard: 7,
            size,
            building: "house",
            interior: true,
            style: 1,
        };
        ALL.set(all);
        let built = built_on(case, &[("building:levels", "2")], fenced);
        ALL.set(false);
        built
    }

    fn rect(w: f64, d: f64, turn: f64) -> Vec<[f64; 2]> {
        let (s, c) = turn.sin_cos();
        [(0.0, 0.0), (w, 0.0), (w, d), (0.0, d), (0.0, 0.0)]
            .map(|(x, z)| [100.0 + x * c - z * s, 100.0 + x * s + z * c])
            .to_vec()
    }

    // A way that is not closed let the yard's box grow for ever (Bukhara).
    #[test]
    fn an_outline_with_a_gap_has_no_yard_and_the_search_ends() {
        let (done, ended) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for turn in [0.0, 0.4] {
                let mut open = rect(40.0, 40.0, turn);
                assert!(inner_ring(&open, 2.0, 1.0).is_some());
                open.pop();
                assert!(inner_ring(&open, 2.0, 1.0).is_none(), "turned {turn}");
            }
            done.send(()).unwrap();
        });
        let limit = std::time::Duration::from_secs(60);
        ended.recv_timeout(limit).expect("the search did not end");
    }

    #[test]
    fn a_yard_leaves_rooms_on_all_sides() {
        for turn in [0.0, 0.3, 0.8, 1.2] {
            for (w, d) in [(12.0, 9.0), (8.0, 30.0), (11.0, 11.0)] {
                assert_eq!(inner_ring(&rect(w, d, turn), 2.0, 1.0), None);
            }
            // A narrow house has a light well, but not a tall one.
            assert_eq!(inner_ring(&rect(10.0, 30.0, turn), 5.0, 1.0), None);
            for (w, d) in [
                (10.0, 20.0),
                (14.0, 14.0),
                (16.0, 15.0),
                (30.0, 18.0),
                (40.0, 40.0),
            ] {
                let yard = inner_ring(&rect(w, d, turn), 2.0, 1.0).expect("room for a yard");
                let (s, c) = turn.sin_cos();
                for (x, z) in yard {
                    let (x, z) = (f64::from(x) - 100.0, f64::from(z) - 100.0);
                    let (p, q) = (x * c + z * s, z * c - x * s);
                    let wing = p.min(q).min(w - p).min(d - q);
                    let least = if w < 12.0 { PASSAGE } else { WING };
                    assert!(wing >= least - 0.8, "{w}x{d} turned {turn}: wing {wing}");
                }
            }
        }
        // Mapped in short pieces, as land registers draw it, a wall is as long as it was.
        let pieces: Vec<[f64; 2]> = rect(24.0, 20.0, 0.3)
            .windows(2)
            .flat_map(|w| {
                let at = |t: f64, k: usize| w[0][k] + t * (w[1][k] - w[0][k]);
                [0.0, 0.3, 0.6].map(|t| [at(t, 0), at(t, 1)])
            })
            .collect();
        let pieces = [&pieces[..], &pieces[..1]].concat();
        assert!(inner_ring(&pieces, 2.0, 1.0).is_some());
        // A light well under eight storeys is none.
        assert_eq!(inner_ring(&rect(14.0, 14.0, 0.0), 8.0, 1.0), None);
        // An L: the yard keeps to the thick wing.
        let l = [(0, 0), (40, 0), (40, 8), (20, 8), (20, 20), (0, 20), (0, 0)]
            .map(|(x, z)| [f64::from(x), f64::from(z)]);
        let yard = inner_ring(&l, 2.0, 1.0).unwrap();
        assert!(yard.iter().all(|&(x, z)| x <= 16 && z >= 4), "{yard:?}");
    }

    /// Doors that open to the sky inside the outline.
    fn inner_doors(b: &Built, (l, d): Cell) -> Vec<Cell> {
        let mut out = Vec::new();
        for x in 22..18 + l {
            for z in 32..28 + d {
                let y = 11;
                let door = b.editor.get_block_absolute(x, y, z).unwrap_or(AIR);
                let below = b.editor.get_block_absolute(x, y - 1, z).unwrap_or(AIR);
                let sky = |(x, z): Cell| {
                    (y..y + 12).all(|y| b.editor.get_block_absolute(x, y, z).unwrap_or(AIR) == AIR)
                };
                if door.name().ends_with("_door")
                    && !below.name().ends_with("_door")
                    && SIDES.iter().any(|n| sky((x + n.0, z + n.1)))
                {
                    out.push((x, z));
                }
            }
        }
        out
    }

    #[test]
    fn a_house_round_a_yard_has_a_door_to_it() {
        for (id, size) in [(1, (18, 16)), (2, (26, 20)), (3, (30, 24)), (4, (18, 10))] {
            let without = house(920_000 + id, size, 0, false, false);
            assert_eq!(inner_doors(&without, size), vec![]);
            let with = house(920_000 + id, size, 0, false, true);
            assert!(!inner_doors(&with, size).is_empty(), "{size:?} has no door");
        }
    }

    /// The leaves on the upper floor in the outer wall, as `Built::from_street` takes them.
    fn upper_doors(b: &Built, (l, d): Cell) -> Vec<(Cell, Cell, i32)> {
        let mut out = Vec::new();
        for x in 20..=20 + l {
            for z in 30..=30 + d {
                let (to_wall, n) = [
                    (x - 20, (-1, 0)),
                    (20 + l - x, (1, 0)),
                    (z - 30, (0, -1)),
                    (30 + d - z, (0, 1)),
                ]
                .into_iter()
                .min()
                .unwrap();
                let leaf = |y| block(&b.editor, (x, z), y).name().ends_with("_door");
                let lower = (13..19).find(|&y| to_wall < 2 && leaf(y) && leaf(y + 1));
                out.extend(lower.map(|y| ((x, z), n, y)));
            }
        }
        out
    }

    #[test]
    fn one_climbs_from_the_street_to_the_upper_door() {
        let (mut up, mut level, mut fenced, mut shut) = (0, 0, 0, Vec::new());
        for id in 930_000..930_024 {
            for (size, drop) in [((9, 8), 0), ((12, 9), 1), ((16, 10), 2)] {
                let bare = house(id, size, drop, true, false);
                let before = upper_doors(&bare, size);
                let both = house(id, size, drop, true, true);
                let any = |b: &Built| (0..70).any(|x| (0..70).any(|z| b.editor.is_barrier(x, z)));
                fenced += usize::from(any(&both));
                let mut doors = upper_doors(&both, size);
                doors.retain(|d| !before.contains(d));
                up += doors.len();
                level += if drop == 0 { doors.len() } else { 0 };
                // With a drop the ground steps down all along the house's front, and the walker
                // never jumps: count only the stairs it reaches with no fence about.
                if drop > 0 {
                    let open = house(id, size, drop, false, true);
                    doors.retain(|d| open.from_street(d));
                }
                // The street doors keep their way, too.
                doors.extend(bare.doors.iter().filter(|d| bare.from_street(d)));
                for door in doors.iter().filter(|d| !both.from_street(d)) {
                    shut.push((id, size, drop, *door));
                }
            }
        }
        assert!(
            up > 50 && level > 20 && fenced > 40,
            "{up} stairs, {level} on level ground, {fenced} fenced"
        );
        assert!(shut.is_empty(), "{} shut: {shut:?}", shut.len());
    }
}
