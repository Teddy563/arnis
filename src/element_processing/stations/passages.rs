//! Ways down from the street: a stair from each metro entrance to the platforms and the foot
//! tunnels between two stairs. Each is searched for as a whole, so it either leads somewhere or
//! is not dug at all, and it follows the mapped foot tunnels wherever they leave room.

use super::*;
use crate::element_processing::highways::TunnelPortalMap;
use std::cell::RefCell;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// Tag set on the foot tunnels built here, which the road tunnels then leave alone.
pub(crate) const PASSAGE_TAG: &str = "mineplus:passage";
/// How far from its entrance a way down may run.
const REACH: i32 = 80;
/// How far below the platforms a way may dip, to pass under a road or railway tunnel.
const DIP: i32 = 4;
/// How far from the mapped place a stair may start.
const SHIFT: i32 = 8;
/// Rows of a stair open to the sky, after which its roof fits under the street.
const OPEN_ROWS: i32 = 5;
/// Search steps after which a way down is given up.
const MAX_STEPS: usize = 110_000;
const HEADINGS: [Xz; 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];

const STEP_COST: i32 = 5;
const MAPPED_COST: i32 = 3;
const TURN_COST: i32 = 6;
/// Going under a house costs a detour of a cell for each one.
const HOUSE_COST: i32 = 5;
/// A door in a hall's wall is for halls with no room for a flight through the roof.
const DOOR_COST: i32 = 50;

fn on_foot(tags: &HashMap<String, String>) -> bool {
    matches!(
        tags.get("highway").map(String::as_str),
        Some("footway" | "steps" | "pedestrian" | "path" | "corridor")
    ) && tags.get("area").is_none_or(|a| a != "yes")
}

/// A way on foot under the street, bored or mapped as part of a station.
fn under_street(tags: &HashMap<String, String>) -> bool {
    let tag = |k: &str| tags.get(k).map(String::as_str);
    let below = |k: &str| {
        tag(k).is_some_and(|v| {
            v.split([';', ','])
                .any(|l| l.trim().parse::<f64>().is_ok_and(|l| l < 0.0))
        })
    };
    on_foot(tags)
        && (matches!(tag("tunnel"), Some("yes" | "passage"))
            || below("level")
            || below("layer") && [tag("indoor"), tag("covered")].contains(&Some("yes")))
}

fn way_cells(way: &ProcessedWay) -> Vec<Xz> {
    let mut out: Vec<Xz> = Vec::new();
    for w in way.nodes.windows(2) {
        for (x, _, z) in bresenham_line(w[0].x, 0, w[0].z, w[1].x, 0, w[1].z) {
            if out.last() != Some(&(x, z)) {
                out.push((x, z));
            }
        }
    }
    out
}

fn is_entrance(node: &ProcessedNode) -> bool {
    matches!(
        node.tags.get("railway").map(String::as_str),
        Some("subway_entrance" | "train_station_entrance")
    )
}

/// The ends of foot tunnels that come out on the street, as way index and which end.
fn open_ends(ways: &[&ProcessedWay], bbox: &XZBBox) -> Vec<(usize, usize)> {
    let mut uses: FnvHashMap<u64, usize> = FnvHashMap::default();
    for way in ways {
        for n in &way.nodes {
            *uses.entry(n.id).or_default() += 1;
        }
    }
    let inside = |n: &ProcessedNode| {
        n.x > bbox.min_x() + 1
            && n.x < bbox.max_x() - 1
            && n.z > bbox.min_z() + 1
            && n.z < bbox.max_z() - 1
    };
    let mut out = Vec::new();
    for (i, way) in ways.iter().enumerate() {
        for (e, n) in [(0, &way.nodes[0]), (1, &way.nodes[way.nodes.len() - 1])] {
            if uses[&n.id] == 1 && inside(n) {
                out.push((i, e));
            }
        }
    }
    out
}

/// Ways joined at their nodes.
fn joined(ways: &[&ProcessedWay]) -> Groups {
    let mut groups = Groups::new(ways.len());
    let mut first: FnvHashMap<u64, usize> = FnvHashMap::default();
    for (i, way) in ways.iter().enumerate() {
        for n in &way.nodes {
            let j = *first.entry(n.id).or_insert(i);
            groups.join(i, j);
        }
    }
    groups
}

/// Marks the foot tunnels one goes down to by stairs. One that runs level into a slope or a
/// bank stays with the road tunnels.
pub(crate) fn mark(
    elements: &mut [ProcessedElement],
    bbox: &XZBBox,
    level: impl Fn(i32, i32) -> i32,
) {
    let marked: FnvHashSet<u64> = {
        let ways: Vec<&ProcessedWay> = elements
            .iter()
            .filter_map(|e| match e {
                ProcessedElement::Way(w) if w.nodes.len() > 1 && under_street(&w.tags) => Some(w),
                _ => None,
            })
            .collect();
        let mut groups = joined(&ways);
        // Per group: whether it has an end on the street, and one that needs a stair.
        let mut ends: FnvHashMap<usize, (bool, bool)> = FnvHashMap::default();
        for (i, e) in open_ends(&ways, bbox) {
            let mut cells = way_cells(ways[i]);
            if e == 1 {
                cells.reverse();
            }
            let street = level(cells[0].0, cells[0].1);
            let rises = cells
                .iter()
                .take(12)
                .any(|&(x, z)| level(x, z) >= street + 4);
            let entry = ends.entry(groups.find(i)).or_default();
            *entry = (true, entry.1 || !rises);
        }
        (0..ways.len())
            .filter(|&i| ends.get(&groups.find(i)).is_some_and(|e| e.0 && e.1))
            .map(|i| ways[i].id)
            .collect()
    };
    for element in elements {
        if let ProcessedElement::Way(way) = element {
            if marked.contains(&way.id) {
                way.tags.insert(PASSAGE_TAG.into(), "yes".into());
            }
        }
    }
}

/// The ways `mark` marked.
pub(crate) fn marked(elements: &[ProcessedElement]) -> FnvHashSet<u64> {
    elements
        .iter()
        .filter(|e| e.tags().contains_key(PASSAGE_TAG))
        .map(|e| e.id())
        .collect()
}

/// Marks the foot tunnels `marked` in a survey, which sees more of what they join.
pub(crate) fn mark_as(elements: &mut [ProcessedElement], marked: &FnvHashSet<u64>) {
    for element in elements {
        if let ProcessedElement::Way(way) = element {
            if marked.contains(&way.id) {
                way.tags.insert(PASSAGE_TAG.into(), "yes".into());
            }
        }
    }
}

/// The ways down of an area.
#[derive(Default)]
pub(super) struct Passages {
    pub(super) routes: Vec<Entrance>,
    /// Cells of the openings in the street, which trees keep off.
    pub(super) open: SparseCells,
    /// Columns dug into, which the caves keep out of.
    pub(super) dug: SparseCells,
}

/// Where a way down begins: a mapped entrance or the end of a foot tunnel.
struct Start {
    at: Xz,
    id: u64,
    /// Mapped stairs: where one starts down and which way.
    hints: Vec<(Xz, Xz)>,
    metro: bool,
    /// The foot tunnels it belongs to, by the lowest way of them.
    group: Option<u64>,
}

/// What stands in a column of a way already laid.
#[derive(Clone, Copy, PartialEq)]
enum Laid {
    Floor(i32),
    WallOf(i32),
    /// Stairs and openings, which nothing joins.
    Closed,
    Wall,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
struct Step {
    x: i32,
    z: i32,
    /// The floor walked on past this cell.
    y: i32,
    heading: u8,
    kind: Kind,
}

/// In one word: the search spends most of its time looking steps up.
impl std::hash::Hash for Step {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        let at = (self.x as u64 & 0xff_ffff) << 40 | (self.z as u64 & 0xff_ffff) << 16;
        let kind = u64::from(self.heading) << 3 | self.kind as u64;
        state.write_u64(at ^ (self.y as u64 & 0x7ff) << 5 ^ kind);
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
enum Kind {
    /// Just turned on the spot.
    Turn,
    Flat,
    Down,
    Up,
    /// The first level cell after a stair, still too close to it to turn.
    Landing,
    /// Through a door, on the platform.
    Inside,
}

/// A stair from the street that fits: its top row, which way it goes down and how wide.
#[derive(Clone, Copy)]
struct Opening {
    top: Xz,
    dir: Xz,
    /// Cells across, off the middle.
    across: (i32, i32),
    street: i32,
}

impl Opening {
    fn at(&self, j: i32, l: i32) -> Xz {
        (
            self.top.0 + self.dir.0 * j - self.dir.1 * l,
            self.top.1 + self.dir.1 * j + self.dir.0 * l,
        )
    }
}

enum Goal {
    /// Down through the roof of a hall onto its platform.
    Flight(usize, Flight),
    /// Through the wall of a hall onto its platform.
    Door(usize, Xz, Xz),
}

struct Planner<'a> {
    inputs: &'a StationInputs<'a>,
    index: &'a StationIndex,
    /// Rows of rock the halls, tracks and road tunnels take up.
    taken: FnvHashMap<Xz, Vec<(i32, i32)>>,
    laid: FnvHashMap<Xz, Vec<(i32, i32, Laid, usize)>>,
    mapped: FnvHashSet<Xz>,
    /// Fences and the doors of houses, which no stair stands in front of.
    kept: FnvHashSet<Xz>,
    goals: FnvHashMap<(Xz, i32, u8), Goal>,
    /// Lines ways may turn onto besides every third one, as the coordinate across them: those to
    /// halls no third line leads to. Along x first, then along z.
    lines: [FnvHashSet<i32>; 2],
    /// Where the ways onto each hall lie, and its floor.
    boxes: Vec<((i32, i32, i32, i32), i32)>,
    surface: RefCell<FnvHashMap<Xz, i32>>,
    roof: RefCell<FnvHashMap<Xz, i32>>,
    openable: RefCell<FnvHashMap<Xz, bool>>,
    out: Passages,
    /// The street round each opening, by the way it belongs to.
    mouths: Vec<(usize, Xz)>,
}

/// A path found: its opening, its cells and where it ends.
struct Found {
    opening: Opening,
    path: Vec<Step>,
    goal: Option<(Xz, i32, u8)>,
    joins: Option<usize>,
}

pub(super) fn lay(
    index: &StationIndex,
    elements: &[ProcessedElement],
    inputs: &StationInputs,
    portals: &TunnelPortalMap,
) -> Passages {
    let ways: Vec<&ProcessedWay> = elements
        .iter()
        .filter_map(|e| match e {
            ProcessedElement::Way(w) if w.nodes.len() > 1 && under_street(&w.tags) => Some(w),
            _ => None,
        })
        .collect();
    let mut groups = joined(&ways);
    let mut lowest: FnvHashMap<usize, u64> = FnvHashMap::default();
    for (i, w) in ways.iter().enumerate() {
        let id = lowest.entry(groups.find(i)).or_insert(w.id);
        *id = w.id.min(*id);
    }
    let group: Vec<u64> = (0..ways.len()).map(|i| lowest[&groups.find(i)]).collect();
    let mut starts = collect_starts(index, elements, &ways, &group, inputs.xzbbox);
    if starts.is_empty() {
        return Passages::default();
    }
    // Metro entrances first, so the foot tunnels round them find their way to the platforms.
    // By their own ids, which are the same however much of the map is seen.
    starts.sort_by_key(|s| (!s.metro, s.id));
    let near: FnvHashSet<Xz> = starts
        .iter()
        .flat_map(|s| {
            let (bx, bz) = (s.at.0 >> 5, s.at.1 >> 5);
            let r = (REACH >> 5) + 1;
            (-r..=r).flat_map(move |dx| (-r..=r).map(move |dz| (bx + dx, bz + dz)))
        })
        .collect();
    let is_near = |x: i32, z: i32| near.contains(&(x >> 5, z >> 5));
    let mut plan = Planner {
        inputs,
        index,
        taken: FnvHashMap::default(),
        laid: FnvHashMap::default(),
        mapped: ways
            .iter()
            .flat_map(|w| way_cells(w))
            .filter(|&(x, z)| is_near(x, z))
            .flat_map(|(x, z)| (-1..=1).flat_map(move |a| (-1..=1).map(move |b| (x + a, z + b))))
            .collect(),
        kept: FnvHashSet::default(),
        goals: FnvHashMap::default(),
        lines: Default::default(),
        boxes: Vec::new(),
        surface: RefCell::default(),
        roof: RefCell::default(),
        openable: RefCell::default(),
        out: Passages::default(),
        mouths: Vec::new(),
    };
    plan.take_rock(elements, portals, &is_near);
    plan.keep_clear(elements, &is_near);
    plan.find_goals(&is_near);
    let mut done = vec![false; starts.len()];
    for (i, start) in starts.iter().enumerate() {
        if start.metro || !plan.boxes.is_empty() {
            let found = plan.search(start, start.metro);
            done[i] = found.is_some_and(|f| plan.commit(f, start.id));
        }
    }
    // Foot tunnels that do not reach the metro need a stair at both ends.
    let mut tries = vec![0; starts.len()];
    for i in 0..starts.len() {
        // An end walled in all round would be searched from again and again.
        let mates = |j: &usize| {
            let (a, b) = (starts[*j].at, starts[i].at);
            *j != i
                && !done[*j]
                && tries[*j] < 2
                && starts[*j].group == starts[i].group
                && (a.0 - b.0).abs().max((a.1 - b.1).abs()) <= 2 * REACH
        };
        if done[i] || starts[i].group.is_none() || !(0..starts.len()).any(|j| mates(&j)) {
            continue;
        }
        let route = plan.out.routes.len();
        let Some(root) = plan.stub(&starts[i]) else {
            continue;
        };
        plan.commit(root, starts[i].id);
        let others: Vec<usize> = (0..starts.len()).filter(mates).collect();
        for j in others {
            let found = plan.search(&starts[j], false);
            done[j] = found.is_some_and(|f| plan.commit(f, starts[j].id));
            done[i] |= done[j];
            tries[j] += 1;
        }
        if !done[i] {
            plan.undo(route);
        }
    }
    plan.finish()
}

fn collect_starts(
    index: &StationIndex,
    elements: &[ProcessedElement],
    ways: &[&ProcessedWay],
    group: &[u64],
    bbox: &XZBBox,
) -> Vec<Start> {
    let hall_near = |(x, z): Xz| {
        index.halls.iter().any(|h| {
            let b = h.bbox;
            x >= b.0 - REACH && x <= b.2 + REACH && z >= b.1 - REACH && z <= b.3 + REACH
        })
    };
    let mut starts: Vec<Start> = Vec::new();
    let mut by_node: FnvHashMap<u64, usize> = FnvHashMap::default();
    for element in elements {
        if let ProcessedElement::Node(n) = element {
            if is_entrance(n) && hall_near((n.x, n.z)) && !by_node.contains_key(&n.id) {
                by_node.insert(n.id, starts.len());
                starts.push(Start {
                    at: (n.x, n.z),
                    id: n.id,
                    hints: Vec::new(),
                    metro: true,
                    group: None,
                });
            }
        }
    }
    let inward = |way: &ProcessedWay, e: usize| {
        let mut cells = way_cells(way);
        if e == 1 {
            cells.reverse();
        }
        let to = cells[6.min(cells.len() - 1)];
        heading_to(cells[0], to)
    };
    let mut met: FnvHashMap<u64, usize> = FnvHashMap::default();
    for (i, way) in ways.iter().enumerate() {
        for n in &way.nodes {
            met.entry(n.id).or_insert(i);
        }
        for (e, n) in [(0, &way.nodes[0]), (1, &way.nodes[way.nodes.len() - 1])] {
            if let Some(&s) = by_node.get(&n.id) {
                starts[s].hints.push(((n.x, n.z), inward(way, e)));
                starts[s].group = Some(group[i]);
            }
        }
    }
    // Steps drawn in the open that end at an entrance go down to it, or on from it.
    let mut streets: FnvHashSet<u64> = FnvHashSet::default();
    for element in elements {
        let ProcessedElement::Way(way) = element else {
            continue;
        };
        if way.nodes.len() < 2 || !way.tags.contains_key("highway") || under_street(&way.tags) {
            continue;
        }
        let ends = [&way.nodes[0], &way.nodes[way.nodes.len() - 1]];
        streets.extend(way.nodes.iter().map(|n| n.id));
        if way.tags["highway"] != "steps" {
            continue;
        }
        for (e, n) in ends.iter().enumerate() {
            let Some(&s) = by_node.get(&n.id) else {
                continue;
            };
            let far = (ends[1 - e].x, ends[1 - e].z);
            starts[s].hints.push((far, heading_to(far, (n.x, n.z))));
            if !met.contains_key(&n.id) {
                starts[s].hints.push(((n.x, n.z), inward(way, e)));
            }
        }
    }
    for (i, e) in open_ends(ways, bbox) {
        let way = ways[i];
        let n = &way.nodes[if e == 0 { 0 } else { way.nodes.len() - 1 }];
        let bored = way.tags.contains_key(PASSAGE_TAG)
            && way.tags.get("tunnel").is_some_and(|t| t == "yes");
        if bored && streets.contains(&n.id) && !by_node.contains_key(&n.id) {
            by_node.insert(n.id, starts.len());
            starts.push(Start {
                at: (n.x, n.z),
                id: n.id,
                hints: vec![((n.x, n.z), inward(way, e))],
                metro: false,
                group: Some(group[i]),
            });
        }
    }
    starts
}

fn heading_to(a: Xz, b: Xz) -> Xz {
    let (dx, dz) = (b.0 - a.0, b.1 - a.1);
    if dx.abs() >= dz.abs() {
        (if dx < 0 { -1 } else { 1 }, 0)
    } else {
        (0, dz.signum())
    }
}

fn side_of(d: Xz) -> Xz {
    (-d.1, d.0)
}

impl Planner<'_> {
    fn surface(&self, c: Xz) -> i32 {
        *self.surface.borrow_mut().entry(c).or_insert_with(|| {
            let editor = self.inputs.editor;
            let g = ground_at(editor, c.0, c.1);
            editor
                .lowest_carved_bed(c.0, c.1, 0)
                .map_or(g, |b| b.min(g))
        })
    }

    fn in_world(&self, (x, z): Xz) -> bool {
        let at = crate::coordinate_system::cartesian::XZPoint::new(x, z);
        self.inputs.xzbbox.contains(&at)
    }

    fn house(&self, (x, z): Xz) -> bool {
        self.inputs.building_footprints.contains(x, z)
    }

    fn take(&mut self, c: Xz, lo: i32, hi: i32) {
        let rows = self.taken.entry(c).or_default();
        match rows.iter_mut().find(|r| r.0 <= hi && r.1 >= lo) {
            Some(r) => *r = (r.0.min(lo), r.1.max(hi)),
            None => rows.push((lo, hi)),
        }
    }

    fn take_rock(
        &mut self,
        elements: &[ProcessedElement],
        portals: &TunnelPortalMap,
        near: &impl Fn(i32, i32) -> bool,
    ) {
        for hall in &self.index.halls {
            for &c in hall.footprint.iter().filter(|c| near(c.0, c.1)) {
                self.take(c, hall.floor - 1, hall.floor + HALL_HEIGHT - 1);
            }
        }
        for element in elements {
            let ProcessedElement::Way(way) = element else {
                continue;
            };
            let Some(bore) = self.inputs.rail_joins.tunnel(way.id) else {
                continue;
            };
            for (i, (x, z)) in track_cells(way).0.into_iter().enumerate() {
                let Some(&floor) = bore.floors.get(i).filter(|_| near(x, z)) else {
                    continue;
                };
                let open = bore.open.get(i).copied().unwrap_or(false);
                let top = floor + if open { 64 } else { RAIL_TUNNEL_ROOF };
                for (dx, dz) in square(2) {
                    self.take((x + dx, z + dz), floor - 1, top);
                }
            }
        }
        for (c, lo, hi) in portals.columns(elements, self.inputs.editor, self.inputs.scale, near) {
            self.take(c, lo, hi);
        }
    }

    fn keep_clear(&mut self, elements: &[ProcessedElement], near: &impl Fn(i32, i32) -> bool) {
        for element in elements {
            match element {
                ProcessedElement::Node(n)
                    if near(n.x, n.z)
                        && !is_entrance(n)
                        && (n.tags.contains_key("entrance") || n.tags.contains_key("door")) =>
                {
                    self.kept.extend(square(2).map(|(a, b)| (n.x + a, n.z + b)));
                }
                ProcessedElement::Way(w)
                    if w.nodes.iter().any(|n| near(n.x, n.z))
                        && w.tags
                            .get("barrier")
                            .is_some_and(|b| b != "kerb" && b != "ditch") =>
                {
                    self.kept.extend(way_cells(w));
                }
                _ => {}
            }
        }
    }

    /// Every way onto a platform: flights through a hall's roof and doors in its walls.
    fn find_goals(&mut self, near: &impl Fn(i32, i32) -> bool) {
        for (h, hall) in self.index.halls.iter().enumerate() {
            let along = Frame {
                cx: 0.0,
                cz: 0.0,
                ux: hall.heading.0,
                uz: hall.heading.1,
            }
            .grid_along();
            let mut ends: Vec<(Xz, u8)> = Vec::new();
            for &foot in hall.platform.iter().filter(|c| near(c.0, c.1)) {
                // One in three, by position, is choice enough.
                if (foot.0 + foot.1).rem_euclid(3) != 0 {
                    continue;
                }
                for dir in [along, (-along.0, -along.1)] {
                    let Some(flight) = Flight::fit(hall, foot, dir) else {
                        continue;
                    };
                    // Clear of the halls and tunnels over this one.
                    let (lo, hi) = (
                        hall.floor + HALL_HEIGHT,
                        hall.floor + HALL_HEIGHT + WALK_HEIGHT,
                    );
                    let columns = flight.cells.iter().chain(flight.sides.iter().map(|s| &s.0));
                    if columns.copied().any(|c| !self.rock(c, lo, hi)) {
                        continue;
                    }
                    let heading = heading_index((-dir.0, -dir.1));
                    ends.push((flight.top, heading));
                    let key = (flight.top, hall.floor + HALL_HEIGHT, heading);
                    self.goals.insert(key, Goal::Flight(h, flight));
                }
            }
            let walls: FnvHashSet<Xz> = hall
                .cells
                .iter()
                .filter(|c| c.part == HallPart::Wall && near(c.x, c.z))
                .map(|c| (c.x, c.z))
                .collect();
            for &w in &walls {
                if (w.0 + w.1).rem_euclid(3) != 0 {
                    continue;
                }
                for d in HEADINGS {
                    let q = side_of(d);
                    let fits = (-1..=1).all(|l| {
                        let c = (w.0 + q.0 * l, w.1 + q.1 * l);
                        walls.contains(&c)
                            && (1..=2)
                                .all(|k| hall.platform.contains(&(c.0 + d.0 * k, c.1 + d.1 * k)))
                            && !hall.footprint.contains(&(c.0 - d.0, c.1 - d.1))
                    });
                    if fits {
                        let before = (w.0 - d.0, w.1 - d.1);
                        ends.push((before, heading_index(d)));
                        self.goals.insert(
                            (before, hall.floor + 1, heading_index(d)),
                            Goal::Door(h, w, d),
                        );
                    }
                }
            }
            if ends.is_empty() {
                continue;
            }
            for axis in [0, 1] {
                let on = ends
                    .iter()
                    .filter(|e| e.1 % 2 == axis)
                    .map(|e| across(e.0, e.1));
                let on: Vec<i32> = on.collect();
                if !on.iter().any(|l| l.rem_euclid(3) == 0) {
                    self.lines[usize::from(axis)].extend(on);
                }
            }
            let ends = ends.into_iter().map(|e| e.0);
            self.boxes.push((bbox_of(ends), hall.floor));
        }
    }

    /// Whether rows `lo` to `hi` of a column are rock nothing else is dug into.
    fn rock(&self, c: Xz, lo: i32, hi: i32) -> bool {
        let roof = *self.roof.borrow_mut().entry(c).or_insert_with(|| {
            if !self.in_world(c) {
                return i32::MIN;
            }
            // The floor of a house on a slope lies at the low side of it.
            let round = [(0, 0), (6, 6), (6, -6), (-6, 6), (-6, -6)];
            let round = &round[..if self.house(c) { 5 } else { 1 }];
            let at = |&(a, b): &Xz| self.surface((c.0 + a, c.1 + b));
            round.iter().map(at).min().unwrap_or(0)
        });
        hi < roof
            && !self
                .taken
                .get(&c)
                .is_some_and(|rows| rows.iter().any(|r| r.0 <= hi && r.1 >= lo))
    }

    /// Whether a cell of a way at floor `y` fits a column, a way laid before included where the
    /// two open into each other.
    fn fits(&self, c: Xz, lo: i32, hi: i32, y: Option<i32>, wall: bool) -> bool {
        self.rock(c, lo, hi)
            && self.laid.get(&c).is_none_or(|laid| {
                laid.iter()
                    .filter(|r| r.0 <= hi && r.1 >= lo)
                    .all(|r| match r.2 {
                        Laid::Floor(f) => y == Some(f),
                        Laid::WallOf(f) => wall || y == Some(f),
                        Laid::Wall => wall,
                        Laid::Closed => false,
                    })
            })
    }

    /// Whether the street may be opened in a column: clear of roads, tracks, water, fences and
    /// doors, and a block off the houses.
    fn may_open(&self, c: Xz) -> bool {
        *self.openable.borrow_mut().entry(c).or_insert_with(|| {
            let editor = self.inputs.editor;
            self.in_world(c)
                && !editor.kept_clear(c.0, c.1)
                && !editor.is_mapped_water(c.0, c.1)
                && !self.kept.contains(&c)
                && !self.index.tree_free.contains(c.0, c.1)
                && !self.index.on_platform.contains(c.0, c.1)
                && square(1).all(|(a, b)| !self.house((c.0 + a, c.1 + b)))
        })
    }

    fn opening_fits(&self, o: &Opening, post: Xz) -> bool {
        let clear = |c: Xz, lo: i32| {
            let hit = |a: i32, b: i32| a <= o.street + 1 && b >= lo;
            !self
                .taken
                .get(&c)
                .is_some_and(|r| r.iter().any(|r| hit(r.0, r.1)))
                && !self
                    .laid
                    .get(&c)
                    .is_some_and(|r| r.iter().any(|r| hit(r.0, r.1)))
        };
        // Level ground to step in from, then the opening, its walls and the railing at its end.
        (o.across.0..=o.across.1).all(|l| {
            let c = o.at(-1, l);
            c != post
                && self.in_world(c)
                && !self.house(c)
                && !self.kept.contains(&c)
                && !self.inputs.editor.kept_clear(c.0, c.1)
                && !self.inputs.editor.is_mapped_water(c.0, c.1)
                && (self.surface(c) - o.street).abs() <= 1
                && clear(c, o.street - 1)
        }) && (0..=OPEN_ROWS).all(|j| {
            (o.across.0 - 1..=o.across.1 + 1).all(|l| {
                let c = o.at(j, l);
                let s = self.surface(c);
                c != post
                    && self.may_open(c)
                    && (o.street - i32::from(j < OPEN_ROWS)..=o.street + 1).contains(&s)
                    && clear(c, o.street - j.min(OPEN_ROWS - 1) - 1)
            })
        })
    }

    /// The stairs that fit near a start, with what each costs over the mapped place.
    fn openings(&self, start: &Start) -> Vec<(i32, Opening)> {
        let mut places: Vec<Xz> = start.hints.iter().map(|h| h.0).chain([start.at]).collect();
        places.sort_unstable();
        places.dedup();
        let tops: FnvHashSet<Xz> = places
            .iter()
            .flat_map(|p| square(SHIFT).map(move |(a, b)| (p.0 + a, p.1 + b)))
            .collect();
        let away = |a: Xz, b: Xz| (a.0 - b.0).abs() + (a.1 - b.1).abs();
        let mut out = Vec::new();
        for top in tops {
            if !self.may_open(top) {
                continue;
            }
            let street = self.surface(top);
            for dir in HEADINGS {
                let cost = start
                    .hints
                    .iter()
                    .map(|&(at, d)| {
                        let turn = match d.0 * dir.0 + d.1 * dir.1 {
                            1 => 0,
                            0 => 20,
                            _ => 30,
                        };
                        4 * away(top, at) + turn
                    })
                    .min()
                    .unwrap_or(4 * away(top, start.at) + 10);
                for (narrow, across) in [(0, (-1, 1)), (8, (0, 1)), (8, (-1, 0))] {
                    let o = Opening {
                        top,
                        dir,
                        across,
                        street,
                    };
                    if self.opening_fits(&o, start.at) {
                        out.push((cost + narrow, o));
                        break;
                    }
                }
            }
        }
        out.sort_unstable_by_key(|(c, o)| (*c, o.top, o.dir));
        out
    }

    /// The cells a step takes up: open ones, then walls.
    fn room(&self, s: &Step) -> bool {
        let d = HEADINGS[s.heading as usize];
        let q = side_of(d);
        let (lo, hi, y) = match s.kind {
            Kind::Down => (s.y, s.y + WALK_HEIGHT + 1, None),
            Kind::Up => (s.y - 1, s.y + WALK_HEIGHT, None),
            _ => (s.y, s.y + WALK_HEIGHT, Some(s.y)),
        };
        if s.kind == Kind::Turn {
            return square(2)
                .all(|(a, b)| self.fits((s.x + a, s.z + b), lo, hi, y, a.abs().max(b.abs()) == 2));
        }
        (-2..=2).all(|l: i32| self.fits((s.x + q.0 * l, s.z + q.1 * l), lo, hi, y, l.abs() == 2))
    }

    /// The cheapest way from a start to a platform (`halls`) or a way laid before.
    fn search(&self, start: &Start, halls: bool) -> Option<Found> {
        let openings = self.openings(start);
        let mut banned: FnvHashSet<Xz> = FnvHashSet::default();
        let mut steps = 0;
        for _ in 0..4 {
            let found = self.route(start.at, &openings, halls, &banned, &mut steps)?;
            match self.crossing(&found) {
                None => return Some(found),
                Some(c) => banned.extend([c]),
            }
        }
        None
    }

    fn route(
        &self,
        at: Xz,
        openings: &[(i32, Opening)],
        halls: bool,
        banned: &FnvHashSet<Xz>,
        steps: &mut usize,
    ) -> Option<Found> {
        // Only halls and ways near enough count, else the search fills its whole box in vain.
        let in_reach = |b: &(i32, i32, i32, i32)| {
            b.0 <= at.0 + REACH && b.2 >= at.0 - REACH && b.1 <= at.1 + REACH && b.3 >= at.1 - REACH
        };
        let mut boxes: Vec<_> = self
            .out
            .routes
            .iter()
            .map(|r| r.bbox)
            .filter(in_reach)
            .collect();
        if halls {
            boxes.extend(self.boxes.iter().map(|b| b.0).filter(in_reach));
        }
        if boxes.is_empty() || openings.is_empty() {
            return None;
        }
        let mut left: FnvHashMap<Xz, i32> = FnvHashMap::default();
        let mut to_go = |x: i32, z: i32| {
            *left.entry((x, z)).or_insert_with(|| {
                let far = |b: &(i32, i32, i32, i32)| {
                    (b.0 - x).max(x - b.2).max(0) + (b.1 - z).max(z - b.3).max(0)
                };
                boxes.iter().map(far).min().unwrap_or(0) * (STEP_COST - 1)
            })
        };
        let lowest = self
            .index
            .halls
            .iter()
            .map(|h| h.floor)
            .min()
            .unwrap_or(i32::MAX);
        let lowest = lowest.min(self.surface(at) - HALL_DEPTH) - DIP;
        // Level stretches only at the depths that can lead on, which keeps the search small.
        let mut levels: FnvHashSet<i32> = [lowest].into_iter().collect();
        for (_, o) in openings {
            levels.extend([o.street - OPEN_ROWS, o.street - OPEN_ROWS - 3]);
        }
        if halls {
            let near = self.boxes.iter().filter(|b| in_reach(&b.0));
            levels.extend(near.flat_map(|&(_, floor)| [floor + 1, floor + HALL_HEIGHT]));
        }
        levels.extend(
            self.out
                .routes
                .iter()
                .filter(|r| in_reach(&r.bbox))
                .flat_map(|r| {
                    r.cells.iter().filter_map(|c| match c.part {
                        EntrancePart::Walk { floor, .. } => Some(floor),
                        _ => None,
                    })
                }),
        );
        let mut best: FnvHashMap<Step, (i32, Option<Step>)> = FnvHashMap::default();
        let mut from: FnvHashMap<Step, Opening> = FnvHashMap::default();
        let mut queue = BinaryHeap::new();
        for &(cost, o) in openings {
            let (x, z) = o.at(OPEN_ROWS - 1, 0);
            let s = Step {
                x,
                z,
                y: o.street - OPEN_ROWS,
                heading: heading_index(o.dir),
                kind: Kind::Down,
            };
            if best.get(&s).is_none_or(|b| cost < b.0) {
                best.insert(s, (cost, None));
                from.insert(s, o);
                queue.push(Reverse((cost + to_go(x, z), s)));
            }
        }
        let mut next: Vec<(i32, Step)> = Vec::with_capacity(5);
        while let Some(Reverse((guess, s))) = queue.pop() {
            let (cost, before) = best[&s];
            if guess > cost + to_go(s.x, s.z) {
                continue;
            }
            *steps += 1;
            if *steps > MAX_STEPS {
                return None;
            }
            if let (Kind::Inside, Some(last)) = (s.kind, before) {
                let path = trace(&best, last);
                let goal = Some(((s.x, s.z), s.y, s.heading));
                return Some(Found {
                    opening: from[&path[0]],
                    path,
                    goal,
                    joins: None,
                });
            }
            if before.is_some() && matches!(s.kind, Kind::Flat | Kind::Landing) {
                let key = ((s.x, s.z), s.y, s.heading);
                let goal =
                    (halls && self.goals.get(&key).is_some_and(|g| self.is_free(g))).then_some(key);
                let joins = self
                    .laid
                    .get(&(s.x, s.z))
                    .and_then(|laid| laid.iter().find(|r| r.2 == Laid::Floor(s.y)).map(|r| r.3));
                let door = goal.is_some_and(|k| matches!(self.goals[&k], Goal::Door(..)));
                if door && joins.is_none() {
                    let (total, n) = (
                        cost + DOOR_COST,
                        Step {
                            kind: Kind::Inside,
                            ..s
                        },
                    );
                    if best.get(&n).is_none_or(|b| b.0 > total) {
                        best.insert(n, (total, Some(s)));
                        queue.push(Reverse((total + to_go(n.x, n.z), n)));
                    }
                } else if goal.is_some() || joins.is_some() {
                    let path = trace(&best, s);
                    return Some(Found {
                        opening: from[&path[0]],
                        path,
                        goal,
                        joins,
                    });
                }
            }
            let mapped = self.mapped.contains(&(s.x, s.z));
            next.clear();
            let d = HEADINGS[s.heading as usize];
            let on = |y: i32, kind: Kind| Step {
                x: s.x + d.0,
                z: s.z + d.1,
                y,
                kind,
                ..s
            };
            let level = if matches!(s.kind, Kind::Down | Kind::Up) {
                Kind::Landing
            } else {
                Kind::Flat
            };
            if levels.contains(&s.y) {
                next.push((0, on(s.y, level)));
            }
            if matches!(s.kind, Kind::Flat | Kind::Down | Kind::Landing) && s.y > lowest {
                next.push((1, on(s.y - 1, Kind::Down)));
            }
            if matches!(s.kind, Kind::Flat | Kind::Up | Kind::Landing) {
                next.push((2, on(s.y + 1, Kind::Up)));
            }
            if s.kind == Kind::Flat {
                // Every third line is choice enough, and a third of the search.
                let line = across((s.x, s.z), s.heading + 1);
                let turns = line.rem_euclid(3) == 0
                    || self.lines[usize::from((s.heading + 1) % 2)].contains(&line);
                for t in [1, 3].into_iter().filter(|_| turns) {
                    let turned = Step {
                        heading: (s.heading + t) % 4,
                        kind: Kind::Turn,
                        ..s
                    };
                    next.push((if mapped { 1 } else { TURN_COST }, turned));
                }
            }
            for &(extra, n) in &next {
                let c = (n.x, n.z);
                if banned.contains(&c) || (n.x - at.0).abs() > REACH || (n.z - at.1).abs() > REACH {
                    continue;
                }
                let step = match n.kind {
                    Kind::Turn => 0,
                    _ if self.mapped.contains(&c) => MAPPED_COST,
                    _ => STEP_COST,
                };
                let house = if self.house(c) { HOUSE_COST } else { 0 };
                let total = cost + extra + step + house;
                if best.get(&n).is_some_and(|b| b.0 <= total) {
                    continue;
                }
                if !self.room(&n) {
                    // Looked at once.
                    best.insert(n, (i32::MIN, None));
                    continue;
                }
                best.insert(n, (total, Some(s)));
                queue.push(Reverse((total + to_go(n.x, n.z), n)));
            }
        }
        None
    }

    /// Whether no way laid before stands on a flight, at its foot or behind a door.
    fn is_free(&self, goal: &Goal) -> bool {
        let clear = |c: Xz, lo: i32, hi: i32| {
            self.laid
                .get(&c)
                .is_none_or(|laid| laid.iter().all(|r| r.0 > hi || r.1 < lo))
        };
        match goal {
            Goal::Flight(h, f) => {
                let floor = self.index.halls[*h].floor;
                let sides = f.sides.iter().map(|s| s.0);
                sides
                    .chain(f.cells.iter().copied())
                    .chain(foot_of(f))
                    .all(|c| clear(c, floor, floor + HALL_HEIGHT + WALK_HEIGHT))
            }
            &Goal::Door(h, w, d) => {
                let (y, q) = (self.index.halls[h].floor + 1, side_of(d));
                (-1..=1).all(|l| {
                    (0..=2).all(|k| {
                        let c = (w.0 + q.0 * l + d.0 * k, w.1 + q.1 * l + d.1 * k);
                        clear(c, y, y + WALK_HEIGHT)
                    })
                })
            }
        }
    }

    /// A cell where a way runs into itself or the flight it ends at.
    fn crossing(&self, found: &Found) -> Option<Xz> {
        let mut rows: FnvHashMap<Xz, Vec<(i32, i32, i32)>> = FnvHashMap::default();
        let o = &found.opening;
        for j in 0..OPEN_ROWS {
            for l in o.across.0 - 1..=o.across.1 + 1 {
                rows.insert(o.at(j, l), vec![(o.street - j - 1, o.street + 9, i32::MIN)]);
            }
        }
        if let Some(Goal::Flight(h, f)) = found.goal.and_then(|k| self.goals.get(&k)) {
            let floor = self.index.halls[*h].floor;
            for &c in f.cells.iter().chain(f.sides.iter().map(|s| &s.0)) {
                rows.entry(c).or_default().push((
                    floor,
                    floor + HALL_HEIGHT + WALK_HEIGHT,
                    i32::MIN,
                ));
            }
        }
        for s in &found.path[1..] {
            for (c, cell) in open_cells(s) {
                let (lo, hi) = cell.rows();
                let own = if cell.stair.is_some() {
                    cell.y * 2 + 1
                } else {
                    cell.y * 2
                };
                let here = rows.entry(c).or_default();
                if here.iter().any(|r| r.0 <= hi && r.1 >= lo && r.2 != own) {
                    return Some((s.x, s.z));
                }
                if !here.contains(&(lo, hi, own)) {
                    here.push((lo, hi, own));
                }
            }
        }
        None
    }

    /// The first stair of a foot tunnel and two cells of it, for the other end to look for.
    fn stub(&self, start: &Start) -> Option<Found> {
        self.openings(start).into_iter().find_map(|(_, opening)| {
            let mut path = Vec::new();
            for j in 0..4 {
                let (x, z) = opening.at(OPEN_ROWS - 1 + j, 0);
                let s = Step {
                    x,
                    z,
                    y: opening.street - OPEN_ROWS,
                    heading: heading_index(opening.dir),
                    kind: [Kind::Down, Kind::Landing, Kind::Flat, Kind::Flat][j as usize],
                };
                if j > 0 && !self.room(&s) {
                    return None;
                }
                path.push(s);
            }
            Some(Found {
                opening,
                path,
                goal: None,
                joins: None,
            })
        })
    }

    /// Lays a way down: its cells, and the rock it takes from the ones after it.
    fn commit(&mut self, found: Found, id: u64) -> bool {
        let route = self.out.routes.len();
        let goal = found.goal.and_then(|k| self.goals.get(&k));
        let (style, accent) = match (goal, found.joins) {
            (Some(Goal::Flight(h, _) | Goal::Door(h, ..)), _) => {
                (self.index.halls[*h].style, self.index.halls[*h].accent)
            }
            (_, Some(r)) => (self.out.routes[r].style, self.out.routes[r].accent),
            _ => (
                HALL_STYLES[(mix(id, 1) % HALL_STYLES.len() as u64) as usize],
                HALL_ACCENTS[(mix(id, 2) % HALL_ACCENTS.len() as u64) as usize],
            ),
        };
        let o = found.opening;
        let mut cells: Vec<EntranceCell> = Vec::new();
        let mut laid: Vec<(Xz, i32, i32, Laid)> = Vec::new();
        let mut push = |(x, z): Xz, part: EntrancePart| cells.push(EntranceCell { x, z, part });
        let climb = facing_of((-o.dir.0, -o.dir.1));
        let mut stairwell: FnvHashSet<Xz> = FnvHashSet::default();
        for l in o.across.0..=o.across.1 {
            self.mouths.push((route, o.at(-1, l)));
            for j in 0..OPEN_ROWS {
                let y = o.street - j;
                stairwell.insert(o.at(j, l));
                push(
                    o.at(j, l),
                    EntrancePart::Stair {
                        y,
                        facing: climb,
                        base: y - 1,
                        roof: None,
                    },
                );
            }
        }
        for j in 0..=OPEN_ROWS {
            for l in o.across.0 - 1..=o.across.1 + 1 {
                let c = o.at(j, l);
                self.mouths.push((route, c));
                let (side, end) = (l < o.across.0 || l > o.across.1, j == OPEN_ROWS);
                // The top step lies in the pavement and needs no wall.
                if side && !end && j > 0 {
                    push(
                        c,
                        EntrancePart::Wall {
                            base: o.street - j - 1,
                            top: None,
                        },
                    );
                }
                if end {
                    push(
                        c,
                        EntrancePart::Wall {
                            base: o.street - 1,
                            top: None,
                        },
                    );
                } else {
                    laid.push((c, o.street - j - 1, o.street + 1, Laid::Closed));
                }
                if end && l == 0 {
                    push(c, EntrancePart::Light);
                }
            }
        }
        // The open cells of the way, and the walls round them.
        let mut open: FnvHashMap<Xz, Cell> = FnvHashMap::default();
        let mut lights: FnvHashSet<Xz> = FnvHashSet::default();
        for (i, s) in found.path.iter().enumerate().skip(1) {
            open.extend(open_cells(s));
            if i % 5 == 1 && !matches!(s.kind, Kind::Down | Kind::Up) {
                lights.insert((s.x, s.z));
            }
        }
        let mut flight_cells: FnvHashSet<Xz> = FnvHashSet::default();
        let mut hall_level = None;
        match goal {
            Some(Goal::Flight(h, flight)) => {
                let hall = &self.index.halls[*h];
                let (floor, roof) = (hall.floor, hall.floor + HALL_HEIGHT + WALK_HEIGHT);
                // The hall's furniture off the stairs and the foot of them.
                let foot = (0..=1).flat_map(|k| flight.offsets.iter().map(move |&l| (-k, l)));
                let foot: Vec<Xz> = foot.map(|(k, l)| flight.cell(k, l)).collect();
                for c in foot.into_iter().chain(flight.sides.iter().map(|s| s.0)) {
                    if hall.platform.contains(&c) {
                        push(
                            c,
                            EntrancePart::Clear {
                                lo: floor + 2,
                                hi: floor + HALL_HEIGHT - 1,
                            },
                        );
                    }
                }
                let foot = foot_of(flight).into_iter();
                laid.extend(foot.map(|c| (c, floor, floor + HALL_HEIGHT - 1, Laid::Closed)));
                for &(c, k) in &flight.steps {
                    push(
                        c,
                        EntrancePart::HallStair {
                            y: floor + 1 + k,
                            facing: facing_of(flight.dir),
                            base: floor + 1,
                            top: roof - 1,
                        },
                    );
                    flight_cells.insert(c);
                    laid.push((c, floor, roof, Laid::Closed));
                }
                for &(c, k) in &flight.sides {
                    if k >= 2 {
                        push(
                            c,
                            EntrancePart::Glass {
                                lo: floor + 2,
                                hi: floor + 1 + k,
                            },
                        );
                    }
                    // Walls beside the opening in the hall's roof.
                    let walk = floor + HALL_HEIGHT;
                    push(
                        c,
                        EntrancePart::Wall {
                            base: walk,
                            top: Some(roof),
                        },
                    );
                    laid.push((c, floor, roof, Laid::Wall));
                }
            }
            Some(&Goal::Door(h, w, d)) => {
                let hall = &self.index.halls[h];
                let (y, q) = (hall.floor + 1, side_of(d));
                hall_level = Some(h);
                for l in -1..=1 {
                    let c = (w.0 + q.0 * l, w.1 + q.1 * l);
                    push(
                        c,
                        EntrancePart::Walk {
                            floor: y,
                            light: false,
                        },
                    );
                    laid.push((c, y, y + WALK_HEIGHT, Laid::Closed));
                    for k in 1..=2 {
                        let c = (c.0 + d.0 * k, c.1 + d.1 * k);
                        push(
                            c,
                            EntrancePart::Clear {
                                lo: y + 1,
                                hi: y + WALK_HEIGHT,
                            },
                        );
                        laid.push((c, y, y + WALK_HEIGHT, Laid::Closed));
                    }
                }
            }
            None => {}
        }
        let mut walls: FnvHashMap<Xz, (i32, i32, Laid)> = FnvHashMap::default();
        for (&c, cell) in &open {
            let (lo, hi) = cell.rows();
            for (a, b) in square(1) {
                let n = (c.0 + a, c.1 + b);
                let in_hall =
                    hall_level.is_some_and(|h: usize| self.index.halls[h].footprint.contains(&n));
                if open.contains_key(&n)
                    || stairwell.contains(&n)
                    || flight_cells.contains(&n)
                    || in_hall
                {
                    continue;
                }
                let of = if cell.stair.is_some() {
                    Laid::Wall
                } else {
                    Laid::WallOf(cell.y)
                };
                let w = walls.entry(n).or_insert((lo, hi, of));
                *w = (
                    w.0.min(lo),
                    w.1.max(hi),
                    if w.2 == of { of } else { Laid::Wall },
                );
            }
            let (kind, part) = match cell.stair {
                Some((y, facing)) => (
                    Laid::Closed,
                    EntrancePart::Stair {
                        y,
                        facing,
                        base: y - 1,
                        roof: Some(y + WALK_HEIGHT),
                    },
                ),
                None => (
                    Laid::Floor(cell.y),
                    EntrancePart::Walk {
                        floor: cell.y,
                        light: lights.contains(&c),
                    },
                ),
            };
            push(c, part);
            laid.push((c, lo, hi, kind));
        }
        for (&c, &(lo, hi, kind)) in &walls {
            push(
                c,
                EntrancePart::Wall {
                    base: lo,
                    top: Some(hi),
                },
            );
            laid.push((c, lo, hi, kind));
        }
        // The maps above have no order of their own.
        cells.sort_by_key(|c| (c.x, c.z));
        for (c, lo, hi, kind) in laid {
            self.laid.entry(c).or_default().push((lo, hi, kind, route));
        }
        self.out.routes.push(Entrance {
            bbox: bbox_of(cells.iter().map(|c| (c.x, c.z))),
            style,
            accent,
            cells,
        });
        true
    }

    /// Takes back the ways laid from `route` on.
    fn undo(&mut self, route: usize) {
        self.out.routes.truncate(route);
        self.mouths.retain(|m| m.0 < route);
        for laid in self.laid.values_mut() {
            laid.retain(|r| r.3 < route);
        }
    }

    fn finish(mut self) -> Passages {
        for route in &self.out.routes {
            for c in &route.cells {
                self.out.dug.set(c.x, c.z);
            }
        }
        for (_, c) in self.mouths {
            self.out.open.set(c.0, c.1);
        }
        self.out
    }
}

/// The cells one steps off a flight onto.
fn foot_of(flight: &Flight) -> Vec<Xz> {
    (-2..=0)
        .flat_map(|k| flight.offsets.iter().map(move |&l| flight.cell(k, l)))
        .collect()
}

/// The steps that led to `last`, from the opening on.
fn trace(best: &FnvHashMap<Step, (i32, Option<Step>)>, last: Step) -> Vec<Step> {
    let mut path: Vec<Step> = std::iter::successors(Some(last), |s| best[s].1).collect();
    path.reverse();
    path
}

/// An open cell of a way under the street.
#[derive(Clone, Copy)]
struct Cell {
    y: i32,
    /// A stair block's height and which way it climbs.
    stair: Option<(i32, i8)>,
}

impl Cell {
    fn rows(&self) -> (i32, i32) {
        match self.stair {
            Some((y, _)) => (y - 1, y + WALK_HEIGHT),
            None => (self.y, self.y + WALK_HEIGHT),
        }
    }
}

fn open_cells(s: &Step) -> Vec<(Xz, Cell)> {
    let d = HEADINGS[s.heading as usize];
    let q = side_of(d);
    let stair = match s.kind {
        Kind::Down => Some((s.y + 1, facing_of((-d.0, -d.1)))),
        Kind::Up => Some((s.y, facing_of(d))),
        Kind::Turn => {
            let flat = Cell {
                y: s.y,
                stair: None,
            };
            return square(1).map(|(a, b)| ((s.x + a, s.z + b), flat)).collect();
        }
        _ => None,
    };
    (-1..=1)
        .map(|l| ((s.x + q.0 * l, s.z + q.1 * l), Cell { y: s.y, stair }))
        .collect()
}

/// The coordinate across a heading, which stays the same along it.
fn across((x, z): Xz, heading: u8) -> i32 {
    if heading.is_multiple_of(2) {
        z
    } else {
        x
    }
}

fn heading_index(d: Xz) -> u8 {
    HEADINGS.iter().position(|&h| h == d).unwrap_or(0) as u8
}

fn square(r: i32) -> impl Iterator<Item = Xz> {
    (-r..=r).flat_map(move |a| (-r..=r).map(move |b| (a, b)))
}
