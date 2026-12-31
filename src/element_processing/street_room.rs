//! Room in the street (`--street-room`): no house stands in the lanes, and a block of pavement
//! stays free between them and the wall on both sides.
//!
//! Where a wall stands too near, the road gives up what it has past its least width there; if
//! that is not enough, the wall steps back by one block or two (outlines follow the edge of the
//! roof, not the wall), and a shed too small to lose a block is moved instead. All of it is
//! worked out a cell at a time from the walls within a road's width, so two pieces of a world
//! that overlap agree.

use super::building_inset::{inset_ring_by, ring_cells};
use super::buildings::{assemble_relation_rings, is_underground_building, outward_side};
use super::highways::{
    in_road_stamp, in_side_stamp, is_carriageway, stamps_square, surface_highway_type,
    surface_palette,
};
use super::regional_streets::{earth_edged, place};
use super::{road_width, surfaces};
use crate::block_definitions::Block;
use crate::bresenham::bresenham_line;
use crate::coordinate_system::cartesian::XZBBox;
use crate::floodfill::flood_fill_area;
use crate::floodfill_cache::{walls_to_ground, CoordinateBitmap};
use crate::osm_parser::{ProcessedElement, ProcessedMemberRole, ProcessedNode, ProcessedWay};
use fnv::FnvHashMap;
use std::collections::HashMap;
use std::sync::Arc;

/// Left on a road some of whose width is given up: the half-width it keeps everywhere.
const LEAST_TAG: &str = "arnis:least";
/// Most blocks a wall steps back.
const MAX_STEP: i32 = 2;
/// Least share of its ground a house keeps when it steps back.
const KEPT_SHARE: f64 = 0.6;
/// How many steps along the street on either side say whether it is an alley at one.
const ALLEY_WINDOW: usize = 6;
/// Least depth of ground clear of the streets a house needs to be built.
const LEAST_DEPTH: usize = 4;
/// Most of a house's ground, in percent, that may be clear of the streets where it is left out:
/// of one somebody mapped, and of one read from aerial imagery, which also finds buses, stalls
/// and median strips.
const SLIVER_PERCENT: usize = 10;
const IMAGERY_SLIVER_PERCENT: usize = 35;
/// Widest a building is moved whole rather than made smaller, in blocks.
const MOVED_WHOLE: i32 = 9;

/// The least half-width a road is squeezed to between walls: 2.5 m a lane, one lane for a side
/// street, never more than its lanes are drawn anyway.
pub(crate) fn least_half(highway_type: &str, tags: &HashMap<String, String>, scale: f64) -> i32 {
    let halves = road_width::road_halves(highway_type, tags, scale);
    let lanes = tags
        .get("lanes")
        .and_then(|l| road_width::count(l))
        .unwrap_or(match highway_type {
            "motorway" | "trunk" | "primary" | "secondary" | "tertiary" => 2,
            _ => 1,
        })
        .clamp(1, 16);
    let half = (f64::from(lanes) * 2.5 * scale.min(1.0) / 2.0).floor() as i32;
    half.max(1).min(halves.lanes)
}

/// The least half-width of a road that gives up some of its width, None for any other.
pub(crate) fn narrowed(tags: &HashMap<String, String>) -> Option<i32> {
    tags.get(LEAST_TAG)?.parse().ok()
}

/// What the streets keep free, cell by cell.
#[derive(Clone)]
pub(crate) struct StreetRoom {
    /// Cells of a road's width it leaves to the walls and the pavement along them.
    given_up: CoordinateBitmap,
    /// The first block past the kerb, for people on foot.
    footway: CoordinateBitmap,
    /// Those of them with a wall right behind, where nothing else may stand.
    only_way: CoordinateBitmap,
    /// Those paved whatever the land cover sees there: in towns, not in villages.
    paved: CoordinateBitmap,
    /// Those of a stone lane with walls right at it on both sides, with what the lane is laid in:
    /// such an alley has no pavement, it is one floor from wall to wall.
    alleys: FnvHashMap<(i32, i32), &'static [Block]>,
}

impl StreetRoom {
    /// The lane's own block on the edge of an alley.
    pub(crate) fn alley(
        &self,
        streets: Option<&super::regional_streets::Land>,
        x: i32,
        z: i32,
    ) -> Option<Block> {
        let blocks = self.alleys.get(&(x, z))?;
        Some(super::highways::paving_block(streets, x, z, blocks))
    }
    pub(crate) fn paves(&self, x: i32, z: i32) -> bool {
        self.paved.contains(x, z)
    }
    /// With more ground laid like the pavements: the town quays, over bounds of their own.
    pub(crate) fn with_paved(&self, more: &CoordinateBitmap) -> Self {
        let mut room = self.clone();
        for (x, z) in more.cells() {
            room.footway.set(x, z);
            room.paved.set(x, z);
        }
        room
    }
    pub(crate) fn gives_up(&self, x: i32, z: i32) -> bool {
        self.given_up.contains(x, z)
    }
    pub(crate) fn footway(&self) -> &CoordinateBitmap {
        &self.footway
    }
    pub(crate) fn on_only_way(&self, x: i32, z: i32) -> bool {
        self.only_way.contains(x, z)
    }
}

/// A street at grade that walls may crowd.
pub(crate) fn crowdable(way: &ProcessedWay) -> Option<&str> {
    let kind = surface_highway_type(way).filter(|t| is_carriageway(t))?;
    let set = |k: &str| way.tags.get(k).is_some_and(|v| v != "no" && v != "0");
    let off = ["bridge", "tunnel", "covered", "layer", "ford"]
        .into_iter()
        .any(set)
        || matches!(kind, "construction" | "proposed" | "raceway" | "escape")
        || stamps_square(way)
        || way.nodes.len() < 2;
    (!off).then_some(kind)
}

/// A point of a street's middle line and the way it runs there.
type Step = ((i32, i32), (f64, f64));

fn steps_along(nodes: &[ProcessedNode]) -> Vec<Step> {
    let mut out: Vec<Step> = Vec::new();
    for w in nodes.windows(2) {
        let (dx, dz) = (f64::from(w[1].x - w[0].x), f64::from(w[1].z - w[0].z));
        let len = dx.hypot(dz);
        if len == 0.0 {
            continue;
        }
        let line = bresenham_line(w[0].x, 0, w[0].z, w[1].x, 0, w[1].z);
        out.extend(line.iter().map(|&(x, _, z)| ((x, z), (dx / len, dz / len))));
    }
    out
}

/// The cell `k` blocks from a step to its left (-1) or right (1).
fn beside(((x, z), (ux, uz)): Step, side: f64, k: i32) -> (i32, i32) {
    let k = f64::from(k) * side;
    (
        (f64::from(x) - uz * k).round() as i32,
        (f64::from(z) + ux * k).round() as i32,
    )
}

/// How many blocks out the first wall stands, up to `most`; None where none does or the step
/// itself lies in a house.
fn wall_at(walls: &CoordinateBitmap, step: Step, side: f64, most: i32) -> Option<i32> {
    if walls.contains(step.0 .0, step.0 .1) {
        return None;
    }
    (1..=most).find(|&k| {
        let (x, z) = beside(step, side, k);
        walls.contains(x, z)
    })
}

/// The outline of a house whose walls come down to the ground.
fn ground_outline<'a>(
    nodes: &'a [ProcessedNode],
    tags: &HashMap<String, String>,
) -> Option<&'a [ProcessedNode]> {
    let house =
        tags.get("building").is_some_and(|v| v != "no") || tags.contains_key("building:part");
    let closed = nodes.len() >= 4 && nodes[0].xz() == nodes[nodes.len() - 1].xz();
    (house && closed && walls_to_ground(tags) && !is_underground_building(tags)).then_some(nodes)
}

/// Runs `f` over the outlines of the houses, with the rank of the element and of the member.
fn outlines<'a>(
    elements: &'a [ProcessedElement],
    mut f: impl FnMut((usize, usize), &'a [ProcessedNode], &'a HashMap<String, String>),
) {
    for (i, element) in elements.iter().enumerate() {
        match element {
            ProcessedElement::Way(way) => {
                if let Some(ring) = ground_outline(&way.nodes, &way.tags) {
                    f((i, 0), ring, &way.tags);
                }
            }
            ProcessedElement::Relation(rel) => {
                for (k, member) in rel.members.iter().enumerate() {
                    if member.role == ProcessedMemberRole::Outer {
                        if let Some(ring) = ground_outline(&member.way.nodes, &rel.tags) {
                            f((i, k), ring, &rel.tags);
                        }
                    }
                }
            }
            ProcessedElement::Node(_) => {}
        }
    }
}

/// The ground under the houses, their walls with it, also of those whose outline the map cuts
/// into several lines. These have no single line to step back, so streets make room for them.
fn walls_of(elements: &[ProcessedElement], area: &XZBBox) -> CoordinateBitmap {
    let mut walls = CoordinateBitmap::new(area);
    outlines(elements, |_, ring, _| fill_into(&mut walls, ring));
    for element in elements {
        let ProcessedElement::Relation(rel) = element else {
            continue;
        };
        if !rel.tags.contains_key("building") && !rel.tags.contains_key("building:part") {
            continue;
        }
        let pieces: Vec<Vec<ProcessedNode>> = rel
            .members
            .iter()
            .filter(|m| m.role == ProcessedMemberRole::Outer)
            .filter(|m| m.way.nodes.first().map(|n| n.xz()) != m.way.nodes.last().map(|n| n.xz()))
            .map(|m| m.way.nodes.clone())
            .collect();
        if pieces.is_empty() {
            continue;
        }
        for mut ring in assemble_relation_rings(pieces, area) {
            let first = ring[0].clone();
            if ring.last().is_some_and(|l| l.xz() != first.xz()) {
                ring.push(first);
            }
            if let Some(ring) = ground_outline(&ring, &rel.tags) {
                fill_into(&mut walls, ring);
            }
        }
    }
    walls
}

fn cells_of(ring: &[ProcessedNode]) -> Vec<(i32, i32)> {
    let corners: Vec<(i32, i32)> = ring.iter().map(|n| (n.x, n.z)).collect();
    let mut cells = flood_fill_area(&corners, None);
    cells.extend(ring_cells(ring));
    cells
}

fn fill_into(walls: &mut CoordinateBitmap, ring: &[ProcessedNode]) {
    for (x, z) in cells_of(ring) {
        walls.set(x, z);
    }
}

/// A wall cell that stands too near a street: by how many blocks, and the way to it.
type Asked = FnvHashMap<(i32, i32), Vec<(i32, f64, f64)>>;

/// How far each edge of an outline is asked to step back.
fn depths(ring: &[ProcessedNode], asked: &Asked) -> Vec<i32> {
    let outward = f64::from(outward_side(ring));
    ring.windows(2)
        .map(|w| {
            let (dx, dz) = (f64::from(w[1].x - w[0].x), f64::from(w[1].z - w[0].z));
            let len = dx.hypot(dz);
            if len == 0.0 {
                return 0;
            }
            let (ix, iz) = (dz / len * outward, -dx / len * outward);
            let (mut hits, mut most) = (0, 0);
            for (x, _, z) in bresenham_line(w[0].x, 0, w[0].z, w[1].x, 0, w[1].z) {
                // The way out from the street may slip past the line of a slanting wall.
                let need = (-1..=1)
                    .flat_map(|ax| (-1..=1).map(move |az| (x + ax, z + az)))
                    .filter_map(|c| asked.get(&c))
                    .flatten()
                    .filter(|(_, rx, rz)| rx * ix + rz * iz > 0.4)
                    .map(|a| a.0)
                    .max();
                if let Some(need) = need {
                    hits += 1;
                    most = most.max(need);
                }
            }
            // Only its end: the corner of the wall round the corner.
            if hits >= 4 || f64::from(hits) > len {
                most.min(MAX_STEP)
            } else {
                0
            }
        })
        .collect()
}

/// An outline with its edges moved in, None where the house would be spoilt by it.
fn stepped_back(
    ring: &[ProcessedNode],
    depths: &[i32],
    walls: &CoordinateBitmap,
) -> Option<Vec<ProcessedNode>> {
    let moved = inset_ring_by(ring, depths)?;
    let own: fnv::FnvHashSet<(i32, i32)> = cells_of(ring).into_iter().collect();
    let kept: fnv::FnvHashSet<(i32, i32)> = cells_of(&moved).into_iter().collect();
    let span = |axis: fn(&ProcessedNode) -> i32| {
        let of = moved.iter().map(axis);
        of.clone().max().unwrap_or(0) - of.min().unwrap_or(0) + 1
    };
    // A side redrawn from its moved corner may round to the cell next to it, but does not lean
    // into the neighbour.
    let leaning = kept
        .difference(&own)
        .filter(|c| walls.contains(c.0, c.1))
        .count();
    let whole = leaning <= 4.max(own.len() / 20)
        && kept.len() as f64 >= KEPT_SHARE * own.len() as f64
        && span(|n| n.x).min(span(|n| n.z)) >= 5;
    whole.then_some(moved)
}

/// A small house moved whole, away from the street, where the ground behind it is free.
fn moved_whole(
    ring: &[ProcessedNode],
    depths: &[i32],
    walls: &CoordinateBitmap,
) -> Option<Vec<ProcessedNode>> {
    let span = |axis: fn(&ProcessedNode) -> i32| {
        let of = ring.iter().map(axis);
        of.clone().max().unwrap_or(0) - of.min().unwrap_or(0) + 1
    };
    if span(|n| n.x).max(span(|n| n.z)) > MOVED_WHOLE {
        return None;
    }
    let outward = f64::from(outward_side(ring));
    let (mut mx, mut mz) = (0.0f64, 0.0f64);
    for (w, &d) in ring.windows(2).zip(depths) {
        let (dx, dz) = (f64::from(w[1].x - w[0].x), f64::from(w[1].z - w[0].z));
        let len = dx.hypot(dz);
        if d > 0 && len > 0.0 {
            let (x, z) = (
                dz / len * outward * f64::from(d),
                -dx / len * outward * f64::from(d),
            );
            (mx, mz) = (
                if x.abs() > mx.abs() { x } else { mx },
                if z.abs() > mz.abs() { z } else { mz },
            );
        }
    }
    let (mx, mz) = (mx.round() as i32, mz.round() as i32);
    if (mx, mz) == (0, 0) {
        return None;
    }
    let own: fnv::FnvHashSet<(i32, i32)> = cells_of(ring).into_iter().collect();
    let free = own.iter().all(|&(x, z)| {
        let c = (x + mx, z + mz);
        own.contains(&c) || !walls.contains(c.0, c.1)
    });
    free.then(|| {
        ring.iter()
            .cloned()
            .map(|mut n| {
                (n.x, n.z) = (n.x + mx, n.z + mz);
                n
            })
            .collect()
    })
}

/// The lanes every street keeps: its round stamp, without the corners that make a narrow lane
/// a block wider where it runs aslant.
fn lanes_of(elements: &[ProcessedElement], area: &XZBBox, scale: f64) -> CoordinateBitmap {
    let mut lanes = CoordinateBitmap::new(area);
    for element in elements {
        let ProcessedElement::Way(way) = element else {
            continue;
        };
        let Some(kind) = crowdable(way) else {
            continue;
        };
        let least = least_half(kind, &way.tags, scale);
        for ((x, z), (ux, uz)) in steps_along(&way.nodes) {
            for dx in -least..=least {
                for dz in -least..=least {
                    let off = (f64::from(dz) * ux - f64::from(dx) * uz).abs();
                    if in_road_stamp(dx, dz, least) && off <= f64::from(least) + 0.25 {
                        lanes.set(x + dx, z + dz);
                    }
                }
            }
        }
    }
    lanes
}

/// How many blocks out the first cell past a kerb `half` blocks out lies that no lane covers.
fn past_kerb(lanes: &CoordinateBitmap, step: Step, side: f64, half: i32) -> i32 {
    let (x, z) = beside(step, side, half + 1);
    half + 1 + i32::from(lanes.contains(x, z))
}

/// Steps either side that move with one that needs it, and steps between a node other ways hang
/// on and the first moved one, along which the road swings over.
const SWING: usize = 5;

/// Moves the middle line of a street a block over where a wall stands too near on one side and
/// the other has room. Ends, junctions, crossings and anything else on the road stay in place.
/// Whether a step moves depends on what stands within a few blocks of it, so a street cut
/// elsewhere moves alike.
fn move_streets_over(elements: &mut [ProcessedElement], area: &XZBBox, scale: f64) -> usize {
    let walls = walls_of(elements, area);
    let lanes = lanes_of(elements, area, scale);
    let mut uses: FnvHashMap<u64, u32> = FnvHashMap::default();
    for element in elements.iter() {
        match element {
            ProcessedElement::Way(way) => {
                for n in &way.nodes {
                    *uses.entry(n.id).or_default() += 1;
                }
            }
            // A crossing, a lamp, a gate: it is built where it is mapped.
            ProcessedElement::Node(n) => *uses.entry(n.id).or_default() += 1,
            ProcessedElement::Relation(_) => {}
        }
    }
    let mut count = 0;
    for element in elements.iter_mut() {
        let ProcessedElement::Way(way) = element else {
            continue;
        };
        let Some(kind) = crowdable(way) else {
            continue;
        };
        let least = least_half(kind, &way.tags, scale);
        let last = way.nodes.len() - 1;
        let steps = steps_along(&way.nodes);
        // The step each node stands at.
        let mut at = 0;
        let nodes_at: Vec<usize> = (0..=last)
            .map(|i| {
                if i > 0 {
                    let (a, b) = (&way.nodes[i - 1], &way.nodes[i]);
                    let cells = (a.x - b.x).abs().max((a.z - b.z).abs()) as usize;
                    at += if cells == 0 { 0 } else { cells + 1 };
                }
                at
            })
            .collect();
        // The side a step wants to go to, and those it may.
        let looks: Vec<(f64, [bool; 2])> = steps
            .iter()
            .map(|&s| {
                let [left, right] = [-1.0, 1.0].map(|side| {
                    let free = past_kerb(&lanes, s, side, least);
                    let wall = wall_at(&walls, s, side, free + 1).unwrap_or(free + 2);
                    let (x, z) = beside(s, side, free + 1);
                    (wall <= free, wall > free + 1 && !lanes.contains(x, z))
                });
                let wish = match (left, right) {
                    ((true, _), (_, true)) => 1.0,
                    ((_, true), (true, _)) => -1.0,
                    _ => 0.0,
                };
                (wish, [left.1, right.1])
            })
            .collect();
        if looks.iter().all(|l| l.0 == 0.0) {
            continue;
        }
        let near = |i: usize| i.saturating_sub(SWING)..(i + SWING + 1).min(steps.len());
        let mut over: Vec<f64> = (0..steps.len())
            .map(|i| {
                let wishes = || looks[near(i)].iter().map(|l| l.0);
                let to = wishes().find(|&w| w != 0.0).unwrap_or(0.0);
                let agreed = wishes().all(|w| w == 0.0 || w == to);
                let room = looks[i].1[usize::from(to > 0.0)];
                if agreed && room {
                    to
                } else {
                    0.0
                }
            })
            .collect();
        for (i, n) in way.nodes.iter().enumerate() {
            if i == 0 || i == last || uses[&n.id] > 1 || !n.tags.is_empty() {
                for k in near(nodes_at[i]) {
                    over[k] = 0.0;
                }
            }
        }
        // Where the line bends: it leaves its place at one end of a stretch and is over a few
        // blocks on. A stretch too short for that stays.
        let mut bends: Vec<usize> = Vec::new();
        let mut k = 0;
        while k < over.len() {
            let run = over[k..].iter().take_while(|&&o| o == over[k]).count();
            let end = k + run - 1;
            if over[k] != 0.0 && run > 2 * SWING {
                bends.extend([k, k + SWING - 1, end + 1 - SWING, end]);
                over[k..k + SWING - 1].fill(0.0);
                over[end + 2 - SWING..=end].fill(0.0);
            } else {
                over[k..=end].fill(0.0);
            }
            k = end + 1;
        }
        if bends.is_empty() {
            continue;
        }
        // Along the coordinate the street runs less along, so a block over is one cell.
        let moved = |i: usize, (x, z): (i32, i32)| -> (i32, i32) {
            let (ux, uz) = steps[i].1;
            match over[i] {
                0.0 => (x, z),
                o if ux.abs() >= uz.abs() => (x, z + (ux * o).signum() as i32),
                o => (x - (uz * o).signum() as i32, z),
            }
        };
        let mut nodes: Vec<(usize, ProcessedNode)> = way
            .nodes
            .iter()
            .zip(&nodes_at)
            .map(|(n, &i)| {
                let mut n = n.clone();
                if i < steps.len() {
                    (n.x, n.z) = moved(i, (n.x, n.z));
                }
                (i, n)
            })
            .collect();
        nodes.extend(
            bends
                .into_iter()
                .filter(|b| !nodes_at.contains(b))
                .map(|i| {
                    let (x, z) = moved(i, steps[i].0);
                    let node = ProcessedNode {
                        // Its own, and the same in every piece of the world.
                        id: 1 << 62 | crate::land_cover::coord_hash(x, z) >> 2,
                        tags: Default::default(),
                        x,
                        z,
                    };
                    (i, node)
                }),
        );
        nodes.sort_by_key(|n| n.0);
        way.nodes = nodes.into_iter().map(|n| n.1).collect();
        count += 1;
    }
    count
}

/// Steps the walls that stand too near a street back, and says how many houses did.
fn step_houses_back(elements: &mut [ProcessedElement], area: &XZBBox, scale: f64) -> usize {
    let walls = walls_of(elements, area);
    let lanes = lanes_of(elements, area, scale);
    let mut asked: Asked = FnvHashMap::default();
    for element in elements.iter() {
        let ProcessedElement::Way(way) = element else {
            continue;
        };
        let Some(kind) = crowdable(way) else {
            continue;
        };
        let least = least_half(kind, &way.tags, scale);
        for step in steps_along(&way.nodes) {
            for side in [-1.0, 1.0] {
                // The lanes, a block of pavement, then the wall.
                let free = past_kerb(&lanes, step, side, least);
                let Some(k) = wall_at(&walls, step, side, free) else {
                    continue;
                };
                let (ux, uz) = step.1;
                asked.entry(beside(step, side, k)).or_default().push((
                    free + 1 - k,
                    -uz * side,
                    ux * side,
                ));
            }
        }
    }
    if asked.is_empty() {
        return 0;
    }
    let mut changes: Vec<((usize, usize), Vec<ProcessedNode>)> = Vec::new();
    outlines(elements, |at, ring, tags| {
        // What people know by its looks stays as it is.
        if tags.contains_key("wikidata") || tags.contains_key("wikipedia") {
            return;
        }
        let deep = depths(ring, &asked);
        if deep.iter().all(|&d| d == 0) {
            return;
        }
        let shallow: Vec<i32> = deep.iter().map(|&d| d.min(1)).collect();
        let moved = stepped_back(ring, &deep, &walls)
            .or_else(|| moved_whole(ring, &deep, &walls))
            .or_else(|| stepped_back(ring, &shallow, &walls))
            .or_else(|| moved_whole(ring, &shallow, &walls));
        if let Some(moved) = moved {
            changes.push((at, moved));
        }
    });
    // What hangs on a corner of a house, a door or the end of a fence, moves with it.
    #[allow(clippy::type_complexity)]
    let mut corners: FnvHashMap<u64, ((i32, i32), (i32, i32))> = FnvHashMap::default();
    let count = changes.len();
    for ((i, k), moved) in changes {
        let old = match &mut elements[i] {
            ProcessedElement::Way(way) => std::mem::replace(&mut way.nodes, moved.clone()),
            ProcessedElement::Relation(rel) => {
                let way = Arc::make_mut(&mut rel.members[k].way);
                std::mem::replace(&mut way.nodes, moved.clone())
            }
            ProcessedElement::Node(_) => continue,
        };
        let new: FnvHashMap<u64, (i32, i32)> =
            moved.iter().rev().map(|n| (n.id, (n.x, n.z))).collect();
        for n in &old {
            if let Some(&to) = new.get(&n.id).filter(|&&to| to != (n.x, n.z)) {
                corners.insert(n.id, ((n.x, n.z), to));
            }
        }
    }
    let shift = |n: &mut ProcessedNode| {
        if let Some(&(from, to)) = corners.get(&n.id) {
            if (n.x, n.z) == from {
                (n.x, n.z) = to;
            }
        }
    };
    for element in elements.iter_mut() {
        match element {
            ProcessedElement::Node(n) => shift(n),
            ProcessedElement::Way(way)
                if way.tags.contains_key("barrier") && !way.tags.contains_key("building") =>
            {
                way.nodes.iter_mut().for_each(shift);
            }
            _ => {}
        }
    }
    count
}

/// Leaves out the houses the map puts in the lanes that would only stand as a sliver between or
/// beside them: under `LEAST_DEPTH` deep, and most of their ground lanes or the block of
/// pavement along them. One that people know by its name or its looks stays.
fn leave_slivers_out(elements: &mut Vec<ProcessedElement>, area: &XZBBox, scale: f64) -> usize {
    let lanes = lanes_of(elements, area, scale);
    let sliver = |ring: &[ProcessedNode]| -> Option<(usize, usize)> {
        if !ring_cells(ring)
            .into_iter()
            .any(|c| lanes.contains(c.0, c.1))
        {
            return None;
        }
        let cells: fnv::FnvHashSet<(i32, i32)> = cells_of(ring).into_iter().collect();
        let near =
            |x: i32, z: i32| (-1..=1).any(|dx| (-1..=1).any(|dz| lanes.contains(x + dx, z + dz)));
        let clear: fnv::FnvHashSet<(i32, i32)> =
            cells.iter().copied().filter(|c| !near(c.0, c.1)).collect();
        let deep = clear.iter().any(|&(x, z)| {
            let side = 0..LEAST_DEPTH as i32;
            side.clone()
                .all(|i| side.clone().all(|j| clear.contains(&(x + i, z + j))))
        });
        (!deep).then_some((clear.len(), cells.len()))
    };
    // The parts of a house go with it, and only with it.
    let mut gone: fnv::FnvHashSet<(i32, i32)> = Default::default();
    let mut drop: Vec<usize> = Vec::new();
    let mut parts: Vec<(usize, &[ProcessedNode])> = Vec::new();
    let known = ["wikidata", "wikipedia", "name", "historic", "heritage"];
    #[allow(clippy::type_complexity)]
    let mut rings: Vec<(usize, &HashMap<String, String>, Vec<&[ProcessedNode]>)> = Vec::new();
    outlines(elements, |(i, _), ring, tags| match rings.last_mut() {
        Some(last) if last.0 == i => last.2.push(ring),
        _ => rings.push((i, tags, vec![ring])),
    });
    for (i, tags, of) in rings {
        if tags.contains_key("building:part") {
            parts.extend(of.into_iter().map(|ring| (i, ring)));
            continue;
        }
        if known.iter().any(|k| tags.contains_key(*k)) {
            continue;
        }
        let Some(left) = of.iter().map(|r| sliver(r)).collect::<Option<Vec<_>>>() else {
            continue;
        };
        let (clear, all) = left.iter().fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
        let (kind, id) = match &elements[i] {
            ProcessedElement::Relation(r) => ("relation", r.id),
            e => ("way", e.id()),
        };
        let limit = if crate::overture::is_overture_id(id) {
            IMAGERY_SLIVER_PERCENT
        } else {
            SLIVER_PERCENT
        };
        if clear * 100 > all * limit {
            continue;
        }
        let at = of[0][0].xz();
        let what = tags.get("building").map_or("yes", String::as_str);
        println!(
            "  Street room: left out building {kind} {id} ({what}) at {},{}: in the lanes, {clear} of its {all} cells clear of the street and none {LEAST_DEPTH} blocks deep",
            at.x, at.z
        );
        drop.push(i);
        gone.extend(of.iter().flat_map(|r| cells_of(r)));
    }
    for (i, ring) in parts {
        let cells = cells_of(ring);
        let under = cells.iter().filter(|c| gone.contains(c)).count();
        if !gone.is_empty() && under * 10 >= cells.len() * 9 {
            drop.push(i);
        }
    }
    let drop: fnv::FnvHashSet<usize> = drop.into_iter().collect();
    let mut i = 0;
    elements.retain(|_| {
        i += 1;
        !drop.contains(&(i - 1))
    });
    drop.len()
}

/// Makes room in the streets of an area: steps houses back, marks the roads that narrow, and
/// gives the cells that stay free.
pub(crate) fn make(elements: &mut Vec<ProcessedElement>, area: &XZBBox, scale: f64) -> StreetRoom {
    if let Ok(path) = std::env::var("ARNIS_STREET_DUMP") {
        // The houses as the map has them, to judge what room there was.
        let mapped = runs(&walls_of(elements, area), area);
        if let Err(e) = std::fs::write(format!("{path}.map"), mapped) {
            eprintln!("Warning: {path}.map: {e}");
        }
    }
    let moved_over = move_streets_over(elements, area, scale);
    let stepped = step_houses_back(elements, area, scale);
    let left_out = leave_slivers_out(elements, area, scale);
    let walls = walls_of(elements, area);
    let new = || CoordinateBitmap::new(area);
    let lanes = lanes_of(elements, area, scale);
    let (mut kept, mut wanted) = (new(), new());
    let (mut footway, mut only_way, mut paved) = (new(), new(), new());
    let mut alleys: FnvHashMap<(i32, i32), &'static [Block]> = FnvHashMap::default();
    let mut least_of: FnvHashMap<u64, i32> = FnvHashMap::default();
    for element in elements.iter() {
        let ProcessedElement::Way(way) = element else {
            continue;
        };
        let Some(kind) = crowdable(way) else {
            continue;
        };
        let least = least_half(kind, &way.tags, scale);
        let place = place(&way.tags);
        let sides = road_width::kerb_sides(kind, &way.tags, scale);
        let reach = sides.0.max(sides.1);
        let steps = steps_along(&way.nodes);
        // How far the kerb may reach at each step: a block of pavement short of the wall, and
        // evenly so past it, as far as the road's round stamp spreads along the street.
        // By step, on the left and on the right: whether a wall stands right at the lane, and the
        // cell of pavement before it, where there is one.
        let mut hemmed = [vec![false; steps.len()], vec![false; steps.len()]];
        let mut edge = [vec![None; steps.len()], vec![None; steps.len()]];
        let limits = [(-1.0, sides.0), (1.0, sides.1)].map(|(side, kerb)| {
            let at: Vec<Option<i32>> = steps
                .iter()
                .map(|&s| wall_at(&walls, s, side, kerb + 2))
                .collect();
            let window = kerb as usize + 1;
            let limit: Vec<i32> = (0..steps.len())
                .map(|i| {
                    let near = &at[i.saturating_sub(window)..(i + window + 1).min(at.len())];
                    let wall = near.iter().flatten().min().copied().unwrap_or(kerb + 2);
                    (wall - 2).clamp(least, kerb.max(least))
                })
                .collect();
            for (i, &s) in steps.iter().enumerate() {
                let free = past_kerb(&lanes, s, side, limit[i]);
                let (x, z) = beside(s, side, free);
                let at_side = usize::from(side > 0.0);
                if walls.contains(x, z) {
                    hemmed[at_side][i] = true;
                    continue;
                }
                let tight = at[i].is_some_and(|k| k <= free + 1);
                // Nobody walks along a motorway; only a wall keeps its distance.
                if !tight && kind.starts_with("motorway") {
                    continue;
                }
                footway.set(x, z);
                if tight {
                    only_way.set(x, z);
                    hemmed[at_side][i] = true;
                    edge[at_side][i] = Some((x, z));
                }
                if place == Some('c') || (tight && place == Some('t') && !earth_edged(&way.tags)) {
                    paved.set(x, z);
                }
            }
            limit
        });
        let floor = surface_palette(kind, &way.tags);
        if place.is_some_and(|p| p != 'v') && floor != surfaces::ASPHALT_MIX {
            for i in 0..steps.len() {
                let near = i.saturating_sub(ALLEY_WINDOW)..(i + ALLEY_WINDOW + 1).min(steps.len());
                let both = near.clone().filter(|&j| hemmed.iter().all(|h| h[j]));
                if both.count() * 2 > near.len() {
                    alleys.extend(edge.iter().filter_map(|e| Some((e[i]?, floor))));
                }
            }
        }
        let narrows =
            limits[0].iter().any(|&l| l < sides.0) || limits[1].iter().any(|&l| l < sides.1);
        if narrows {
            least_of.insert(way.id, least);
        }
        for (i, &((x, z), (ux, uz))) in steps.iter().enumerate() {
            let u = Some((ux as f32, uz as f32));
            let limit = (limits[0][i], limits[1][i]);
            for dx in -reach..=reach {
                for dz in -reach..=reach {
                    let c = (x + dx, z + dz);
                    if in_side_stamp(dx, dz, u, limit) {
                        kept.set(c.0, c.1);
                    }
                    if narrows && in_side_stamp(dx, dz, u, sides) {
                        wanted.set(c.0, c.1);
                    }
                }
            }
        }
    }
    let mut given_up = new();
    for z in area.min_z()..=area.max_z() {
        for x in area.min_x()..=area.max_x() {
            if lanes.contains(x, z) {
                continue;
            }
            if only_way.contains(x, z) || (wanted.contains(x, z) && !kept.contains(x, z)) {
                given_up.set(x, z);
            } else if kept.contains(x, z) {
                // Another road's.
                footway.clear(x, z);
                paved.clear(x, z);
            }
        }
    }
    // A cell given up may lie on a road that is not narrowed itself.
    for element in elements.iter_mut() {
        let ProcessedElement::Way(way) = element else {
            continue;
        };
        let Some(kind) = crowdable(way) else {
            continue;
        };
        let least = least_of.get(&way.id).copied().or_else(|| {
            let least = least_half(kind, &way.tags, scale);
            let sides = road_width::kerb_sides(kind, &way.tags, scale);
            let meets = steps_along(&way.nodes).iter().any(|&s| {
                [(-1.0, sides.0), (1.0, sides.1)]
                    .iter()
                    .any(|&(side, kerb)| {
                        (least + 1..=kerb).any(|k| {
                            let (x, z) = beside(s, side, k);
                            given_up.contains(x, z)
                        })
                    })
            });
            meets.then_some(least)
        });
        if let Some(least) = least {
            way.tags.insert(LEAST_TAG.to_string(), least.to_string());
        }
    }
    if stepped + moved_over + left_out > 0 || !least_of.is_empty() {
        println!(
            "  Street room: {moved_over} street(s) moved over, {stepped} house wall(s) stepped back, {left_out} house(s) left out, {} street(s) narrowed beside walls",
            least_of.len()
        );
    }
    StreetRoom {
        given_up,
        footway,
        only_way,
        paved,
        alleys,
    }
}

/// Writes the streets as they are laid out, for the measuring tool: id, type, least half,
/// lanes, left and right kerb, flags, nodes; and the houses on the ground as runs, z x0 x1.
pub(crate) fn dump(
    elements: &[ProcessedElement],
    walls: &CoordinateBitmap,
    area: &XZBBox,
    scale: f64,
) {
    let Ok(path) = std::env::var("ARNIS_STREET_DUMP") else {
        return;
    };
    let mut out = String::new();
    for element in elements {
        let ProcessedElement::Way(way) = element else {
            continue;
        };
        if let Some(barrier) = way.tags.get("barrier") {
            let nodes: Vec<String> = way
                .nodes
                .iter()
                .map(|n| format!("{},{}", n.x, n.z))
                .collect();
            out.push_str(&format!("B {} {barrier} {}\n", way.id, nodes.join(" ")));
        }
        let Some(kind) = surface_highway_type(way).filter(|t| is_carriageway(t)) else {
            continue;
        };
        let halves = road_width::road_halves(kind, &way.tags, scale);
        let (left, right) = road_width::kerb_sides(kind, &way.tags, scale);
        let flags: Vec<&str> = ["bridge", "tunnel", "covered", "layer", "ford"]
            .into_iter()
            .filter(|k| way.tags.get(*k).is_some_and(|v| v != "no" && v != "0"))
            .collect();
        let nodes: Vec<String> = way
            .nodes
            .iter()
            .map(|n| format!("{},{}", n.x, n.z))
            .collect();
        out.push_str(&format!(
            "{}\t{kind}\t{}\t{}\t{left}\t{right}\t{}\t{}\t{}\n",
            way.id,
            least_half(kind, &way.tags, scale),
            halves.lanes,
            flags.join(","),
            nodes.join(" "),
            [
                "surface",
                "width",
                "lanes",
                "tracktype",
                "arnis:road",
                "sidewalk"
            ]
            .iter()
            .filter_map(|k| Some(format!("{k}={}", way.tags.get(*k)?)))
            .collect::<Vec<_>>()
            .join(";")
        ));
    }
    out.push_str(&runs(walls, area));
    if let Err(e) = std::fs::write(&path, out) {
        eprintln!("Warning: {path}: {e}");
    }
}

/// Adds a mask to the dump, as runs `LETTER z x0 x1`: P car parks, L lanes, Y paths, F footways.
pub(crate) fn dump_cells(letter: &str, mask: &CoordinateBitmap, area: &XZBBox) {
    let Ok(path) = std::env::var("ARNIS_STREET_DUMP") else {
        return;
    };
    let cells = runs(mask, area).replace("W ", &format!("{letter} "));
    let file = std::fs::OpenOptions::new().append(true).open(&path);
    if let Err(e) = file.and_then(|mut f| std::io::Write::write_all(&mut f, cells.as_bytes())) {
        eprintln!("Warning: {path}: {e}");
    }
}

/// The cells of the parking rows mapped along streets, between the lanes and the kerb.
pub(crate) fn parking_rows(elements: &[ProcessedElement], scale: f64) -> Vec<(i32, i32)> {
    let mut out = Vec::new();
    for element in elements {
        let ProcessedElement::Way(way) = element else {
            continue;
        };
        let Some(kind) = crowdable(way) else { continue };
        let lanes = road_width::road_halves(kind, &way.tags, scale).lanes;
        let (left, right) = road_width::kerb_sides(kind, &way.tags, scale);
        for (side, name, kerb) in [(-1.0, "left", left), (1.0, "right", right)] {
            if road_width::parking_orientation(&way.tags, name).is_none() {
                continue;
            }
            for step in steps_along(&way.nodes) {
                out.extend((lanes + 1..=kerb).map(|k| beside(step, side, k)));
            }
        }
    }
    out
}

/// A map of cells as runs, `W z x0 x1`.
fn runs(walls: &CoordinateBitmap, area: &XZBBox) -> String {
    let mut out = String::new();
    for z in area.min_z()..=area.max_z() {
        let mut from = None;
        for x in area.min_x()..=area.max_x() + 1 {
            let inside = x <= area.max_x() && walls.contains(x, z);
            match (inside, from) {
                (true, None) => from = Some(x),
                (false, Some(x0)) => {
                    out.push_str(&format!("W {z} {x0} {}\n", x - 1));
                    from = None;
                }
                _ => {}
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::element_processing::building_test_support::rect_way;
    use crate::element_processing::highways::{own_core, wall_core};

    fn area(x0: i32, x1: i32) -> XZBBox {
        XZBBox::rect_from_min_max(x0, 0, x1, 120).unwrap()
    }

    fn street(tags: &[(&str, &str)]) -> ProcessedElement {
        let node = |id, x| ProcessedNode {
            id,
            tags: Default::default(),
            x,
            z: 50,
        };
        ProcessedElement::Way(ProcessedWay {
            id: 1,
            nodes: vec![node(1, 0), node(2, 200)],
            tags: tags
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        })
    }

    fn house(id: u64, r: [i32; 4], tags: &[(&str, &str)]) -> ProcessedElement {
        let mut way = rect_way(id, r[0], r[1], r[2], r[3], tags);
        // A ring ends on the node it began with.
        way.nodes[4].id = way.nodes[0].id;
        ProcessedElement::Way(way)
    }

    fn rows(element: &ProcessedElement) -> (i32, i32) {
        let ProcessedElement::Way(way) = element else {
            panic!("a way");
        };
        let z = || way.nodes.iter().map(|n| n.z);
        (z().min().unwrap(), z().max().unwrap())
    }

    const HOUSE: &[(&str, &str)] = &[("building", "house")];
    const RESIDENTIAL: &[(&str, &str)] = &[("highway", "residential")];

    /// A house over the street that leaves it no room to move over.
    fn across() -> ProcessedElement {
        let wall = 50 - least_half("residential", &HashMap::new(), 1.0) - 2;
        house(9, [50, wall - 14, 140, wall], HOUSE)
    }

    #[test]
    fn a_quays_paving_lands_where_it_was_found_whatever_its_bounds() {
        let area = |from: i32, to: i32| XZBBox::rect_from_min_max(from, from, to, to).unwrap();
        let room = make(&mut Vec::new(), &area(-3, 40), 1.0);
        let mut quay = CoordinateBitmap::new(&area(0, 30));
        quay.set(7, 9);
        let room = room.with_paved(&quay);
        assert!(room.paves(7, 9));
        assert_eq!(room.footway().cells().collect::<Vec<_>>(), [(7, 9)]);
    }

    #[test]
    fn a_house_at_the_kerb_steps_back_and_leaves_a_block_to_walk_on() {
        let least = least_half("residential", &HashMap::new(), 1.0);
        // The wall stands right at the lanes.
        let front = 50 + least + 1;
        let mut elements = vec![
            street(RESIDENTIAL),
            house(2, [80, front, 95, front + 12], HOUSE),
            across(),
        ];
        let room = make(&mut elements, &area(0, 200), 1.0);
        assert_eq!(rows(&elements[1]), (front + 1, front + 12));
        for x in 85..90 {
            assert!(room.on_only_way(x, front) && room.footway().contains(x, front));
            assert!(room.gives_up(x, front), "the parking row gives way");
            assert!(!room.gives_up(x, front - 1), "the lanes stay");
        }
        // Far from the house the street keeps its width.
        assert!(!room.gives_up(20, front) && !room.on_only_way(20, front));
    }

    #[test]
    fn an_alley_of_stone_is_one_floor_from_wall_to_wall() {
        let front = 50 + least_half("residential", &HashMap::new(), 1.0) + 2;
        let far = house(2, [70, front, 105, front + 12], HOUSE);
        for (surface, place, alley) in [
            ("sett", "IT c", true),
            ("asphalt", "IT c", false),
            ("sett", "IT v", false),
        ] {
            let tags = [
                ("highway", "residential"),
                ("surface", surface),
                ("arnis:road", place),
            ];
            let mut elements = vec![street(&tags), far.clone(), across()];
            let room = make(&mut elements, &area(0, 200), 1.0);
            let edge = room.alley(None, 88, front - 1);
            assert_eq!(edge.is_some(), alley, "{surface} {place}");
            // A wall on one side only: a street with a pavement.
            assert!(room.alley(None, 125, 48).is_none());
        }
    }

    #[test]
    fn a_house_in_the_lanes_moves_two_blocks_at_most() {
        let mut elements = vec![
            street(RESIDENTIAL),
            house(2, [80, 51, 95, 64], HOUSE),
            across(),
        ];
        make(&mut elements, &area(0, 200), 1.0);
        assert_eq!(rows(&elements[1]), (53, 64));
    }

    #[test]
    fn a_motorway_keeps_off_a_wall_and_has_no_pavement_elsewhere() {
        let tags = [("highway", "motorway"), ("lanes", "3"), ("oneway", "yes")];
        let owned = tags.map(|(k, v)| (k.to_string(), v.to_string()));
        let least = least_half("motorway", &HashMap::from(owned), 1.0);
        let front = 50 + least + 1;
        let mut elements = vec![
            street(&tags),
            house(2, [80, front, 95, front + 12], HOUSE),
            // So that the road cannot move over instead.
            house(9, [60, 50 - least - 16, 120, 50 - least - 2], HOUSE),
        ];
        let room = make(&mut elements, &area(0, 200), 1.0);
        assert!(rows(&elements[1]).0 > front, "the wall steps back");
        assert!((0..200).any(|x| room.footway().contains(x, front)));
        assert!((20..50).all(|x| (40..62).all(|z| !room.footway().contains(x, z))));
    }

    #[test]
    fn a_house_that_is_all_lanes_is_left_out_and_any_other_stays() {
        let tags = [("highway", "motorway"), ("lanes", "3"), ("oneway", "yes")];
        let owned = tags.map(|(k, v)| (k.to_string(), v.to_string()));
        let least = least_half("motorway", &HashMap::from(owned), 1.0);
        let gap = |depth: i32, tags: &[(&str, &str)]| {
            // A second carriageway beyond the house, whose lanes begin where the house ends.
            let far = 50 + 2 * least + depth;
            let mut other = street(&[("highway", "motorway"), ("lanes", "3"), ("oneway", "yes")]);
            if let ProcessedElement::Way(w) = &mut other {
                w.id = 77;
                w.nodes.iter_mut().for_each(|n| {
                    n.id += 1000;
                    n.z = far;
                });
            }
            let house = house(2, [60, 50 + least, 120, far - least], tags);
            let mut elements = vec![
                street(&[("highway", "motorway"), ("lanes", "3"), ("oneway", "yes")]),
                other,
                house,
            ];
            leave_slivers_out(&mut elements, &area(0, 200), 1.0) == 0
        };
        assert!(!gap(3, HOUSE), "two blocks between the lanes");
        assert!(gap(9, HOUSE), "a real house between two carriageways");
        assert!(
            gap(4, &[("building", "yes"), ("name", "Mercado")]),
            "one with a name"
        );
        // A quarter of it clear of the lanes: gone where a picture shows it, not where somebody
        // mapped it.
        for (id, left) in [(2, 0), (1 << 63 | 2, 1)] {
            let mut house = house(2, [60, 50 + least - 7, 120, 50 + least + 4], HOUSE);
            if let ProcessedElement::Way(w) = &mut house {
                w.id = id;
            }
            let mut elements = vec![street(&tags), house];
            assert_eq!(
                leave_slivers_out(&mut elements, &area(0, 200), 1.0),
                left,
                "{id}"
            );
        }
    }

    #[test]
    fn a_shed_is_moved_whole_and_a_door_goes_with_its_wall() {
        let least = least_half("residential", &HashMap::new(), 1.0);
        let front = 50 + least + 1;
        let shed = house(2, [80, front, 83, front + 3], &[("building", "shed")]);
        let ProcessedElement::Way(way) = &shed else {
            unreachable!()
        };
        let door = ProcessedElement::Node(way.nodes[0].clone());
        let mut elements = vec![street(RESIDENTIAL), shed, door, across()];
        make(&mut elements, &area(0, 200), 1.0);
        assert_eq!(rows(&elements[1]), (front + 1, front + 4));
        let ProcessedElement::Node(door) = &elements[2] else {
            unreachable!()
        };
        assert_eq!((door.x, door.z), (80, front + 1));
    }

    #[test]
    fn landmarks_bridges_and_carports_stay_as_they_are() {
        let front = 52;
        let known = [("building", "church"), ("wikidata", "Q1")];
        let carport = [("building", "carport")];
        for tags in [&known[..], &carport[..]] {
            let mut elements = vec![
                street(RESIDENTIAL),
                house(2, [80, front, 95, front + 12], tags),
            ];
            make(&mut elements, &area(0, 200), 1.0);
            assert_eq!(rows(&elements[1]).0, front, "{tags:?}");
        }
        for over in [("bridge", "yes"), ("tunnel", "building_passage")] {
            let mut elements = vec![
                street(&[("highway", "residential"), over]),
                house(2, [80, front, 95, front + 12], HOUSE),
            ];
            let room = make(&mut elements, &area(0, 200), 1.0);
            assert_eq!(rows(&elements[1]).0, front, "{over:?}");
            assert!(room.footway().is_empty() && room.given_up.is_empty());
        }
    }

    #[test]
    fn two_pieces_that_overlap_agree() {
        let all = || {
            vec![
                street(RESIDENTIAL),
                house(2, [80, 53, 95, 64], HOUSE),
                house(3, [100, 38, 112, 47], HOUSE),
                house(4, [130, 52, 141, 66], HOUSE),
            ]
        };
        let (mut left, mut right) = (all(), all());
        let a = make(&mut left, &area(0, 170), 1.0);
        let b = make(&mut right, &area(40, 200), 1.0);
        for i in 1..4 {
            assert_eq!(rows(&left[i]), rows(&right[i]));
        }
        for x in 60..150 {
            for z in 40..62 {
                assert_eq!(a.gives_up(x, z), b.gives_up(x, z), "{x} {z}");
                assert_eq!(a.on_only_way(x, z), b.on_only_way(x, z), "{x} {z}");
            }
        }
    }

    #[test]
    fn a_road_nobody_crowds_keeps_its_own_core() {
        let mut elements = vec![street(RESIDENTIAL)];
        make(&mut elements, &area(0, 200), 1.0);
        let ProcessedElement::Way(way) = &elements[0] else {
            unreachable!()
        };
        assert_eq!(narrowed(&way.tags), None);
        assert_eq!(
            wall_core(way, "residential", 1.0),
            own_core(way, "residential", 1.0)
        );
    }

    #[test]
    fn a_street_moves_over_before_a_house_steps_back_and_keeps_its_ends() {
        let least = least_half("residential", &HashMap::new(), 1.0);
        let front = 50 + least + 1;
        let near = || house(2, [80, front, 120, front + 12], HOUSE);
        let mut elements = vec![street(RESIDENTIAL), near()];
        make(&mut elements, &area(0, 200), 1.0);
        let ProcessedElement::Way(way) = &elements[0] else {
            panic!("a way");
        };
        let at: Vec<(i32, i32)> = way.nodes.iter().map(|n| (n.x, n.z)).collect();
        assert_eq!((at[0], at[at.len() - 1]), ((0, 50), (200, 50)));
        assert!(at.contains(&(79, 49)) && at.contains(&(121, 49)), "{at:?}");
        assert_eq!(rows(&elements[1]).0, front, "the house stays");
        // Houses on both sides: nobody has room, the walls step back.
        let mut elements = vec![
            street(RESIDENTIAL),
            near(),
            house(3, [80, 50 - least - 13, 120, 50 - least - 1], HOUSE),
        ];
        make(&mut elements, &area(0, 200), 1.0);
        assert_eq!(rows(&elements[0]), (50, 50));
        assert_eq!(rows(&elements[1]).0, front + 1);
    }

    #[test]
    fn a_street_moves_over_alike_in_two_pieces_of_a_world() {
        let front = 50 + least_half("residential", &HashMap::new(), 1.0) + 1;
        let line = |x0: i32, x1: i32| {
            let mut elements = vec![street(RESIDENTIAL), house(2, [80, front, 120, 70], HOUSE)];
            if let ProcessedElement::Way(way) = &mut elements[0] {
                (way.nodes[0].x, way.nodes[1].x) = (x0, x1);
            }
            make(&mut elements, &area(x0, x1), 1.0);
            let ProcessedElement::Way(way) = &elements[0] else {
                panic!("a way");
            };
            steps_along(&way.nodes)
                .iter()
                .map(|s| s.0)
                .collect::<std::collections::BTreeSet<_>>()
        };
        let inner = |s: std::collections::BTreeSet<(i32, i32)>| -> Vec<(i32, i32)> {
            s.into_iter().filter(|c| (40..160).contains(&c.0)).collect()
        };
        assert_eq!(inner(line(0, 200)), inner(line(30, 200)));
    }

    #[test]
    fn a_house_whose_outline_is_cut_into_lines_is_a_wall_too() {
        let front = 50 + least_half("residential", &HashMap::new(), 1.0) + 1;
        let ProcessedElement::Way(ring) = house(2, [80, front, 120, 70], &[]) else {
            unreachable!()
        };
        let member = |id: u64, nodes: &[ProcessedNode]| crate::osm_parser::ProcessedMember {
            role: ProcessedMemberRole::Outer,
            way: Arc::new(ProcessedWay {
                id,
                nodes: nodes.to_vec(),
                tags: HashMap::new(),
            }),
        };
        let cut = ProcessedElement::Relation(crate::osm_parser::ProcessedRelation {
            id: 5,
            tags: HashMap::from([("building".to_string(), "yes".to_string())]),
            members: vec![member(6, &ring.nodes[..3]), member(7, &ring.nodes[2..])],
        });
        let mut elements = vec![street(RESIDENTIAL), cut];
        make(&mut elements, &area(0, 200), 1.0);
        assert_eq!(rows(&elements[0]), (49, 50), "the street moves over");
    }
}
