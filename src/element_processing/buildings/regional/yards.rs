//! Yards between house and street: fence, gate, planting and what stands there (`yard.*`).
//!
//! Only on open ground: never on a road, another building, mapped water or a mapped fence.
//!
//! Whose land is whose comes from [`plots`](super::plots), worked out once for the whole map; what
//! is built on it from the shared masks. Two neighbours thus work out the same cells for the line
//! between them, whichever is built first and in whichever piece of a job.

use super::plots::NOBODY;
use super::walls::country;
use super::*;
use crate::coordinate_system::cartesian::XZBBox;
use crate::element_processing::connected_blocks::{
    four_connected_line, is_connectable, joined, joins, place_gate, whole_block,
};
use crate::element_processing::highways::square_paving;
use crate::element_processing::landuse::area_spans;
use crate::element_processing::plantations::Fruit;
use crate::floodfill_cache::CoarseMask;
use crate::ground_decoration::{place_bed_flower, place_low_flower};
use crate::land_cover::coord_hash;

mod beds;
mod gardens;

pub(super) use beds::Beds;
pub(super) use gardens::{bush, swept};
use gardens::{clear_of_walls, grow_tree, Garden};

/// East, south, west, north.
const SIDES: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];

/// What the map holds in yards, from the element list before anything is placed.
pub struct YardLand {
    /// Mapped fences, walls and hedges, cell by cell.
    pub(super) barriers: CoordinateBitmap,
    /// Streams, tracks, pools, pitches, fields and the trunks of mapped trees.
    pub(super) taken: CoordinateBitmap,
    /// Garages, sheds, barns and the like: they stand in a yard and have none.
    sheds: CoordinateBitmap,
    /// Mapped squares, row by row (z, first and last x) and what they are paved with.
    squares: Vec<(i32, i32, i32, &'static [Block])>,
    /// The land beside streets for walkers alone, which old towns pave up to the houses.
    pub(super) walked: CoordinateBitmap,
    /// Land mapped as commercial or retail.
    pub(super) trade: CoarseMask,
    pub(super) plots: plots::Plots,
}

/// Marks allotment land whose houses stand on whole plots with a fence round each: the dacha
/// settlements of the former Soviet Union.
pub const DACHAS: &str = "arnis:dachas";

/// Tells the dacha settlements among the allotments by the country they lie in.
pub(super) fn mark_dachas(
    elements: &mut [ProcessedElement],
    geo_at: &impl Fn(i32, i32) -> (f64, f64),
) {
    for e in elements {
        if e.tags().get("landuse").is_none_or(|v| v != "allotments") {
            continue;
        }
        let Some((x0, z0, x1, z1)) = super::extent(e) else {
            continue;
        };
        let (lat, lon) = geo_at(x0.midpoint(x1), z0.midpoint(z1));
        let style = style::style_at(lat, lon).map_or("", style::style_name);
        let soviet = ["ru", "ua", "by", "kz", "md", "lt", "lv", "ee"];
        if !style.split('-').next().is_some_and(|c| soviet.contains(&c)) {
            continue;
        }
        let tags = match e {
            ProcessedElement::Way(w) => &mut w.tags,
            ProcessedElement::Relation(r) => &mut r.tags,
            ProcessedElement::Node(_) => continue,
        };
        tags.insert(yards::DACHAS.to_string(), String::new());
    }
}

/// Up to this a building without a type is an outbuilding, in m².
pub(super) const SHED_M2: f64 = 28.0;

/// Land that is no yard: water, sports grounds, fields and graves.
pub(super) fn built_on(tags: &HashMap<String, String>) -> bool {
    let is = |k: &str, of: &[&str]| tags.get(k).is_some_and(|v| of.contains(&&**v));
    let sport = [
        "pitch",
        "playground",
        "swimming_pool",
        "golf_course",
        "track",
    ];
    let fields = ["farmland", "cemetery", "orchard", "vineyard", "railway"];
    // Dachas stand on plots of their own.
    let colony = is("landuse", &["allotments"]) && !tags.contains_key(DACHAS);
    colony || is("leisure", &sport) || is("landuse", &fields) || is("natural", &["water"])
}

/// A square or another area for walkers, paved from side to side. The road builder leaves out
/// those that are relations.
fn paved_square(tags: &HashMap<String, String>, relation: bool) -> bool {
    let get = |k: &str| tags.get(k).map(String::as_str);
    let walked = |k: &str| matches!(get(k), Some("pedestrian" | "footway"));
    let area = relation || get("area") == Some("yes");
    let green = ["leisure", "landuse", "natural", "building"];
    (get("place") == Some("square") || walked("area:highway") || area && walked("highway"))
        && !green.iter().any(|k| tags.contains_key(*k))
        && get("layer").is_none_or(|l| l == "0")
        && !["tunnel", "bridge", "indoor"]
            .iter()
            .any(|k| tags.contains_key(*k))
}

impl YardLand {
    /// What a mapped square is paved with at a cell.
    pub fn square(&self, x: i32, z: i32) -> Option<&'static [Block]> {
        let from = self.squares.partition_point(|s| s.0 < z);
        let row = self.squares[from..].iter().take_while(|s| s.0 == z);
        row.filter(|s| (s.1..=s.2).contains(&x)).map(|s| s.3).next()
    }

    /// Whether a mapped fence, a pool, a stream or the like is at a cell.
    pub(super) fn holds(&self, x: i32, z: i32) -> bool {
        self.barriers.contains(x, z) || self.taken.contains(x, z)
    }

    pub fn collect(elements: &[ProcessedElement], bbox: &XZBBox, scale: f64) -> Self {
        let line = |mask: &mut CoordinateBitmap, nodes: &[ProcessedNode], r: i32| {
            for w in nodes.windows(2) {
                let cells: Vec<(i32, i32)> = bresenham_line(w[0].x, 0, w[0].z, w[1].x, 0, w[1].z)
                    .into_iter()
                    .map(|(x, _, z)| (x, z))
                    .collect();
                for (x, z) in four_connected_line(&cells) {
                    for dx in -r..=r {
                        (-r..=r).for_each(|dz| mask.set(x + dx, z + dz));
                    }
                }
            }
        };
        let blocks = |m: f64| (m * scale).round() as i32;
        let on_the_map = || {
            let mut barriers = CoordinateBitmap::new(bbox);
            let mut taken = CoordinateBitmap::new(bbox);
            for e in elements {
                let tags = e.tags();
                let get = |k: &str| tags.get(k).map(String::as_str);
                let ways: Vec<&[ProcessedNode]> = match e {
                    ProcessedElement::Way(w) => vec![&w.nodes],
                    ProcessedElement::Relation(r) => {
                        r.members.iter().map(|m| m.way.nodes.as_slice()).collect()
                    }
                    ProcessedElement::Node(n) => {
                        if get("natural") == Some("tree") {
                            taken.set(n.x, n.z);
                        }
                        continue;
                    }
                };
                let fenced =
                    get("barrier").is_some_and(|b| !matches!(b, "kerb" | "bollard" | "no"));
                for nodes in ways {
                    if fenced {
                        line(&mut barriers, nodes, 0);
                    } else if tags.contains_key("waterway") && get("tunnel").is_none() {
                        // A stream is up to three wide to each side, and its bank stays a bank.
                        line(&mut taken, nodes, blocks(4.0));
                    } else if tags.contains_key("railway") {
                        line(&mut taken, nodes, blocks(3.0));
                    } else if built_on(tags) {
                        line(&mut taken, nodes, 0);
                    }
                }
            }
            area_spans(
                elements,
                bbox,
                |tags, _| built_on(tags),
                |x0, x1, z| (x0..=x1).for_each(|x| taken.set(x, z)),
            );
            (barriers, taken)
        };
        let squares = || {
            let mut trade = CoarseMask::new(bbox);
            let mut taken = CoordinateBitmap::new(bbox);
            area_spans(
                elements,
                bbox,
                |t, _| {
                    matches!(
                        t.get("landuse").map_or("", String::as_str),
                        "commercial" | "retail"
                    )
                },
                |x0, x1, z| trade.set_span(x0, x1, z),
            );
            let mut squares = Vec::new();
            let mut walked = CoordinateBitmap::new(bbox);
            for e in elements {
                if let ProcessedElement::Way(w) = e {
                    if w.tags.get("highway").is_some_and(|h| h == "pedestrian") {
                        line(&mut walked, &w.nodes, blocks(9.0));
                    }
                }
                let relation = matches!(e, ProcessedElement::Relation(_));
                if !paved_square(e.tags(), relation) {
                    continue;
                }
                let surface = e.tags().get("surface").map_or("paved", String::as_str);
                let paving = square_paving(surface).unwrap_or(&[SMOOTH_STONE]);
                // Round what stands in a hole, a fountain or a house, the paving goes on.
                let mut whole = e.clone();
                if let ProcessedElement::Relation(r) = &mut whole {
                    r.members
                        .retain(|m| m.role == crate::osm_parser::ProcessedMemberRole::Outer);
                }
                area_spans(
                    std::slice::from_ref(&whole),
                    bbox,
                    |_, _| true,
                    |x0, x1, z| {
                        squares.push((z, x0, x1, paving));
                        (x0..=x1).for_each(|x| taken.set(x, z));
                    },
                );
            }
            squares.sort_by_key(|s| s.0);
            (trade, taken, squares, walked)
        };
        let houses = || {
            let mut sheds = CoordinateBitmap::new(bbox);
            let small: FnvHashSet<u64> = elements
                .iter()
                .filter(|e| {
                    let area: f64 = levels_around::rings(e)
                        .iter()
                        .map(|r| ring_area_blocks(r))
                        .sum();
                    area < SHED_M2 * scale * scale
                })
                .map(ProcessedElement::id)
                .collect();
            let is_shed = |e: &ProcessedElement| {
                let kind = e.tags().get("building").map_or("", String::as_str);
                match kind {
                    "" | "house" | "bungalow" | "detached" | "cabin" => false,
                    "garage" | "garages" | "carport" | "shed" | "roof" | "hut" | "greenhouse"
                    | "service" | "kiosk" | "toilets" | "outbuilding" | "transformer_tower" => true,
                    _ => is_farm_building(kind) || small.contains(&e.id()),
                }
            };
            let plots = plots::Plots::collect(elements, scale, is_shed);
            for e in elements {
                if is_shed(e) || plots.is_annex(plots::built_as(e)) {
                    area_spans(
                        std::slice::from_ref(e),
                        bbox,
                        |_, _| true,
                        |x0, x1, z| (x0..=x1).for_each(|x| sheds.set(x, z)),
                    );
                    // The outline itself counts to the building.
                    for r in levels_around::rings(e) {
                        line(&mut sheds, r, 0);
                    }
                }
            }
            (sheds, plots)
        };
        let ((barriers, mut taken), ((trade, more, squares, walked), (sheds, plots))) =
            rayon::join(on_the_map, || rayon::join(squares, houses));
        taken.union_with(&more);
        Self {
            barriers,
            taken,
            sheds,
            squares,
            walked,
            trade,
            plots,
        }
    }
}

/// The land round a house and what is known of it before anything is placed.
struct Land<'a> {
    own: &'a FnvHashSet<(i32, i32)>,
    outline: &'a [ProcessedNode],
    /// Doors of the house and the way they open to.
    doors: Vec<((i32, i32), (i32, i32))>,
    /// The last of them is the foot of a stair on the outer wall.
    stair: bool,
    footprints: &'a CoordinateBitmap,
    roads: &'a CoordinateBitmap,
    streets: &'a CoordinateBitmap,
    passages: &'a CoordinateBitmap,
    map: &'a YardLand,
    /// `None` for a block of flats, which has a bed round it and no plot.
    plot: Option<plots::Plot<'a>>,
    /// Paving of car parks and the like.
    paved: &'a dyn Fn(i32, i32) -> bool,
    water: &'a dyn Fn(i32, i32) -> bool,
    /// The ways to doors that stand already: steps, landings, porches.
    steps: &'a dyn Fn(i32, i32) -> Option<Step>,
}

/// A cell of the way to a door: its height over the ground, and for a stair the way down.
#[derive(Clone, Copy)]
struct Step {
    height: i32,
    down: Option<(i32, i32)>,
}

impl Step {
    fn at(editor: &WorldEditor, x: i32, z: i32) -> Option<Self> {
        if !editor.in_door_way(x, z) {
            return None;
        }
        let ground = editor.get_absolute_y(x, 0, z);
        let stands = |y: i32| {
            let block = editor.get_block_absolute(x, ground + y, z);
            block.filter(|&b| whole_block(b) || is_connectable(b) || is_step(b))
        };
        let height = (1..=8).take_while(|&y| stands(y).is_some()).count() as i32;
        let facing = editor
            .block_properties_absolute(x, ground + height, z)
            .filter(|_| height > 0);
        let down = match facing {
            Some(Value::Compound(p)) => match p.get("facing") {
                Some(Value::String(up)) => SIDES
                    .into_iter()
                    .find(|d| facing_for_normal(-d.0, -d.1) == up),
                _ => None,
            },
            _ => None,
        };
        Some(Self { height, down })
    }
}

fn is_step(block: Block) -> bool {
    block.name().ends_with("_stairs") || block.name().ends_with("_slab")
}

/// How far a plot reaches, in blocks.
#[derive(Clone, Copy)]
struct Reach {
    /// From the house in any direction.
    all: i32,
    /// Before it: a street farther off gets no fence.
    front: i32,
}

/// What is wanted along the edges of a plot.
#[derive(Clone, Copy)]
struct Edges<'a> {
    /// Whether there is any fence.
    fence: bool,
    /// It takes in the land before the house; else it starts beside the house's front.
    front: bool,
    /// A bed round a block of flats: its edge runs all round and opens at each door.
    bed: bool,
    /// The front gets a gate, not a mere gap.
    gate: bool,
    /// Whether anything stands on the line to a neighbour, or to common land.
    sides: &'a dyn Fn(u32) -> bool,
    /// Grass lies between the road and the walk: the yard begins one block farther back.
    strip: bool,
}

/// Where a plot's line runs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Line {
    No,
    /// Toward the street: takes the gates.
    Front,
    /// Toward the neighbours and the land behind.
    Side,
}

/// Cells round a house, row by row.
#[derive(Clone, Copy)]
struct Grid {
    x0: i32,
    z0: i32,
    w: i32,
    h: i32,
}

impl Grid {
    fn at(&self, (x, z): (i32, i32)) -> Option<usize> {
        let (dx, dz) = (x - self.x0, z - self.z0);
        ((0..self.w).contains(&dx) && (0..self.h).contains(&dz))
            .then(|| (dz * self.w + dx) as usize)
    }

    fn cell(&self, i: usize) -> (i32, i32) {
        (self.x0 + i as i32 % self.w, self.z0 + i as i32 / self.w)
    }

    fn len(&self) -> usize {
        (self.w * self.h) as usize
    }

    /// The eight cells round one, row by row, as far as the box has them.
    fn around(&self, i: usize) -> impl Iterator<Item = usize> {
        let (x, z) = (i as i32 % self.w, i as i32 / self.w);
        let (mut cells, mut n) = ([0; 8], 0);
        for dz in [-1, 0, 1] {
            for dx in [-1, 0, 1] {
                let inside = (0..self.w).contains(&(x + dx)) && (0..self.h).contains(&(z + dz));
                if inside && (dx, dz) != (0, 0) {
                    cells[n] = ((z + dz) * self.w + x + dx) as usize;
                    n += 1;
                }
            }
        }
        cells.into_iter().take(n)
    }
}

const FAR: i32 = i32::MAX / 4;

/// Cells of the box round a plot that are still worth it.
const MAX_BOX: usize = 40_000;

/// Distance of every cell to the nearest set one, in tenths of a block and squared; measured from
/// `shift` tenths beside the cell's middle, so that two sources are hardly ever equally near.
fn nearest(g: &Grid, set: &[bool], shift: (i32, i32)) -> Vec<i32> {
    if !set.contains(&true) {
        return vec![FAR; set.len()];
    }
    let (w, h) = (g.w as usize, g.h as usize);
    let mut column = vec![FAR; set.len()];
    let mut pass = |rows: &mut dyn Iterator<Item = usize>| {
        let mut last: Vec<Option<i32>> = vec![None; w];
        for z in rows {
            for (x, last) in last.iter_mut().enumerate() {
                let i = z * w + x;
                if set[i] {
                    *last = Some(z as i32);
                }
                if let Some(s) = *last {
                    let d = 10 * (z as i32 - s) + shift.1;
                    column[i] = column[i].min(d * d);
                }
            }
        }
    };
    pass(&mut (0..h));
    pass(&mut (0..h).rev());
    let mut out = vec![FAR; set.len()];
    // Along each row every column is a parabola; the lowest ones follow one another.
    let mut low: Vec<(i64, i64, f64)> = Vec::new();
    for (row, out) in column.chunks_exact(w).zip(out.chunks_exact_mut(w)) {
        low.clear();
        for (s, &c) in row.iter().enumerate().filter(|(_, c)| **c < FAR) {
            let (at, high) = (10 * s as i64, i64::from(c));
            let mut from = f64::MIN;
            while let Some(&(a, c, since)) = low.last() {
                from = ((high + at * at) - (c + a * a)) as f64 / (2 * (at - a)) as f64;
                if from > since {
                    break;
                }
                low.pop();
                from = f64::MIN;
            }
            low.push((at, high, from));
        }
        let mut k = 0;
        for (x, best) in out.iter_mut().enumerate() {
            let y = 10 * x as i64 + i64::from(shift.0);
            while low.get(k + 1).is_some_and(|l| l.2 <= y as f64) {
                k += 1;
            }
            if let Some(&(at, high, _)) = low.get(k) {
                *best = (high + (y - at) * (y - at)).min(i64::from(FAR)) as i32;
            }
        }
    }
    out
}

/// What stands in the shadow of a fence or a street, seen from a wall: each cell has the shadow
/// of the one before it on the straight way out. Asked cell by cell, as few are needed.
struct Shadow<'a> {
    far: &'a [i32],
    limit: i32,
    known: Vec<std::cell::Cell<Option<bool>>>,
}

impl<'a> Shadow<'a> {
    fn new(far: &'a [i32], limit: i32) -> Self {
        Self {
            far,
            limit,
            known: vec![Default::default(); far.len()],
        }
    }

    fn on(&self, g: &Grid, i: usize, blocked: &impl Fn(usize) -> bool) -> bool {
        if let Some(known) = self.known[i].get() {
            return known;
        }
        let far = self.far;
        let shaded = far[i] <= self.limit
            && (blocked(i) || {
                let before = g.around(i).min_by_key(|&n| (far[n], n));
                before.is_some_and(|n| far[n] < far[i] && self.on(g, n, blocked))
            });
        self.known[i].set(Some(shaded));
        shaded
    }
}

/// `blocks` as `nearest` measures.
fn sq(blocks: f64) -> i32 {
    (blocks * blocks * 100.0) as i32
}

/// A yard laid out: which cells are its ground, where its line runs and where it opens.
#[allow(clippy::type_complexity)]
struct Plot {
    g: Grid,
    /// Open ground of the yard, its line taken out.
    yard: Vec<bool>,
    line: Vec<Line>,
    /// The neighbour beyond a line toward the side.
    with: Vec<u32>,
    /// Distance to the street and to the house, as `nearest` has them.
    street: Vec<i32>,
    house: Vec<i32>,
    /// The street side of the house: distance of its nearest wall to the street.
    wall: i32,
    frame: Frame,
    /// The plot a cell is on, and the house's own.
    whose: Vec<u32>,
    me: u32,
    /// Gates with the way in, and the cells from the door to them.
    gates: Vec<((i32, i32), Option<(i32, i32)>)>,
    path: Vec<(i32, i32)>,
    /// Every way out of the house, laid or not: nothing is set or planted on it.
    ways: Vec<(i32, i32)>,
    steps: Vec<Option<Step>>,
    /// The house's share of the strip between a yard and the paving.
    strip: Vec<bool>,
    /// Roads, lanes and passages of the map.
    road: Vec<bool>,
}

impl Plot {
    fn lay_out(land: &Land, reach: Reach, mut edges: Edges) -> Option<Self> {
        let bounds = land.own.iter().fold(None, |b: Option<[i32; 4]>, &(x, z)| {
            Some(b.map_or([x, z, x, z], |b| {
                [b[0].min(x), b[1].min(z), b[2].max(x), b[3].max(z)]
            }))
        })?;
        // Wide enough to see the street before it.
        let pad = 12;
        let b = land.plot.map_or(bounds, |p| {
            let p = p.bounds();
            [
                bounds[0].min(p[0]),
                bounds[1].min(p[1]),
                bounds[2].max(p[2]),
                bounds[3].max(p[3]),
            ]
        });
        let g = Grid {
            x0: b[0] - pad,
            z0: b[1] - pad,
            w: b[2] - b[0] + 2 * pad + 1,
            h: b[3] - b[1] + 2 * pad + 1,
        };
        if g.len() > MAX_BOX {
            return None;
        }
        // The box round a slanting plot is mostly the land of others: nothing is asked there.
        let beyond: Vec<f64> = land.plot.map_or_else(Vec::new, |p| {
            (0..g.len())
                .map(|i| {
                    let (x, z) = g.cell(i);
                    p.beyond(x, z, f64::from(pad))
                })
                .collect()
        });
        let near: Vec<bool> = (0..g.len())
            .map(|i| {
                let (x, z) = g.cell(i);
                let by_house = (bounds[0] - pad..=bounds[2] + pad).contains(&x)
                    && (bounds[1] - pad..=bounds[3] + pad).contains(&z);
                by_house || land.plot.is_none() || beyond[i] <= f64::from(pad)
            })
            .collect();
        let mut other = vec![false; g.len()];
        let mut open = vec![false; g.len()];
        let mut paved = vec![false; g.len()];
        let mut road = vec![false; g.len()];
        let mut walls = vec![false; g.len()];
        for i in land.own.iter().filter_map(|&c| g.at(c)) {
            walls[i] = true;
        }
        for i in 0..g.len() {
            let (x, z) = g.cell(i);
            if walls[i] {
                continue;
            } else if land.footprints.contains(x, z) {
                other[i] = !land.map.sheds.contains(x, z);
            } else if land.roads.contains(x, z) || land.passages.contains(x, z) {
                road[i] = true;
            } else if near[i] {
                paved[i] = (land.paved)(x, z);
                open[i] = !paved[i]
                    && !land.map.barriers.contains(x, z)
                    && !land.map.taken.contains(x, z)
                    && !(land.water)(x, z);
            }
        }
        // The strip one block wide between a yard and the paving stays free, two where grass
        // lies between the road and the walk.
        let mut near_road = road.clone();
        for _ in 0..=usize::from(edges.strip) {
            let from = near_road.clone();
            for i in (0..g.len()).filter(|&i| from[i]) {
                g.around(i).for_each(|n| near_road[n] = true);
            }
        }
        let verge: Vec<bool> = (0..g.len()).map(|i| open[i] && near_road[i]).collect();
        let beside = |i: usize| {
            let (x, z) = g.cell(i);
            SIDES.iter().filter_map(move |d| g.at((x + d.0, z + d.1)))
        };
        // Walls all round against neighbours and paving, and a door right on the street or shut
        // in: no yard and no path, whatever the distances say. Common in dense quarters.
        let borders = |i: usize| open[i] && !verge[i] && beside(i).any(|n| walls[n]);
        let shut = |i: usize| verge[i] || road[i] || !beside(i).any(|n| open[n] || road[n]);
        let step_out = |((x, z), n): &((i32, i32), (i32, i32))| g.at((x + n.0, z + n.1));
        if land.doors.first().and_then(step_out).is_none_or(shut) && !(0..g.len()).any(borders) {
            return None;
        }
        let streets: Vec<bool> = (0..g.len())
            .map(|i| {
                let (x, z) = g.cell(i);
                land.streets.contains(x, z)
            })
            .collect();
        let house = nearest(&g, &walls, (3, 1));
        let others = nearest(&g, &other, (3, 1));
        let street = nearest(&g, &streets, (0, 0));
        let wall = (0..g.len())
            .filter(|&i| walls[i])
            .map(|i| street[i])
            .min()?;

        // A house far back from its street stands on open land there, like a village green.
        edges.front &= edges.bed || wall <= sq(f64::from(reach.front));

        let limit = sq(f64::from(reach.all));
        // What lies past a mapped fence or across a street from a house is not its yard, even
        // where a gap leads there.
        let blocked = |i: usize| {
            let (x, z) = g.cell(i);
            streets[i] || land.map.barriers.contains(x, z)
        };
        let cut_off = Shadow::new(&house, limit);
        let cut_off = |i: usize| cut_off.on(&g, i, &blocked);
        let frame = match land.plot.map(|p| p.frame()) {
            Some([along, out, u, v]) => Frame { along, out, u, v },
            None => Frame::of(land.outline, |x, z| g.at((x, z)).map_or(FAR, |i| street[i])),
        };
        let free = |i: usize| open[i] && !verge[i] && house[i] <= limit;
        let me = land.plot.map_or(0, |p| p.index());
        let mut last = None;
        let whose: Vec<u32> = (0..g.len())
            .map(|i| {
                let (x, z) = g.cell(i);
                match land.plot {
                    _ if !near[i] => NOBODY,
                    Some(p) => p.owner_at(x, z, beyond[i], &mut last),
                    None if house[i] < others[i] => me,
                    None => NOBODY,
                }
            })
            .collect();
        let mine = |i: usize| whose[i] == me && !cut_off(i);
        let root = |v: i32| f64::from(v).sqrt() / 10.0;
        let mut door_step = vec![false; g.len()];
        // A bed opens a path's width before each door, any other yard has its gate.
        let (out, wide) = if edges.bed { (8, 1) } else { (2, 0) };
        for &((x, z), n) in &land.doors {
            for d in 1..=out {
                for t in -wide..=wide {
                    if let Some(i) = g.at((x + n.0 * d + n.1 * t, z + n.1 * d + n.0 * t)) {
                        door_step[i] = true;
                    }
                }
            }
        }
        let steps: Vec<Option<Step>> = (0..g.len())
            .map(|i| {
                let (x, z) = g.cell(i);
                near[i].then(|| (land.steps)(x, z)).flatten()
            })
            .collect();
        (0..g.len()).for_each(|i| door_step[i] |= steps[i].is_some());
        let ground: Vec<bool> = (0..g.len()).map(|i| free(i) && mine(i)).collect();

        // The yard is what one walks to from the walls; a barn across the plot shuts nothing off.
        let own_barn = |i: usize| {
            let (x, z) = g.cell(i);
            whose[i] == me && land.map.sheds.contains(x, z)
        };
        let mut yard = vec![false; g.len()];
        let mut seen = yard.clone();
        let mut walk: Vec<usize> = (0..g.len())
            .filter(|&i| ground[i] && beside(i).any(|n| walls[n]))
            .collect();
        walk.iter().for_each(|&i| seen[i] = true);
        while let Some(i) = walk.pop() {
            yard[i] = ground[i];
            for n in beside(i) {
                if !seen[n] && (ground[n] || (!edges.bed && own_barn(n))) {
                    seen[n] = true;
                    walk.push(n);
                }
            }
        }

        if edges.bed {
            (0..g.len()).for_each(|i| yard[i] &= !door_step[i]);
        }
        let fenced_near = |i: usize, r: i32| {
            let (x, z) = g.cell(i);
            land.map.barriers.any_in(x - r, z - r, x + r, z + r)
        };
        // Of the two cells at the line between two plots the one to the west or north, for both.
        let seam = |i: usize| {
            let (x, z) = g.cell(i);
            [(1, 0), (0, 1), (1, 1)]
                .iter()
                .filter_map(|d| g.at((x + d.0, z + d.1)))
                .map(|n| (whose[n], whose[i]))
                .find(|&(a, b)| a != b && (a == me || b == me) && a != NOBODY && b != NOBODY)
                .map(|(a, b)| if a == me { b } else { a })
        };
        // The fence is the edge of the land it takes in, so that it closes by itself; `mend`
        // sees to the places where the edge has a gap.
        let held: Vec<bool> = (0..g.len())
            .map(|i| yard[i] && (edges.front || edges.bed || !frame.before(g.cell(i))))
            .collect();
        let mut line = vec![Line::No; g.len()];
        let mut with = vec![NOBODY; g.len()];
        let may_hold = |i: usize| edges.fence && (held[i] || free(i)) && !fenced_near(i, 1);
        for i in (0..g.len()).filter(|&i| may_hold(i)) {
            let (x, z) = g.cell(i);
            let toward_street = |n: usize| {
                let (nx, nz) = g.cell(n);
                let straight = nx == x || nz == z;
                let nearer = root(street[i]) - root(street[n]);
                street[i] <= sq(8.0) && nearer >= if straight { 0.6 } else { 1.1 }
            };
            let mut kind = Line::No;
            for n in g.around(i).filter(|&n| held[i] && !held[n]) {
                let (nx, nz) = g.cell(n);
                let ends_there = walls[n]
                    || land.footprints.contains(nx, nz)
                    || land.map.taken.contains(nx, nz)
                    || (land.water)(nx, nz);
                let edge = if ends_there {
                    Line::No
                } else if edges.bed || paved[n] || yard[n] {
                    Line::Front
                } else if verge[n] || road[n] {
                    // A mapped path or drive leads in: an opening.
                    if toward_street(n) {
                        Line::Front
                    } else {
                        Line::No
                    }
                } else if !(edges.sides)(if whose[n] == me { NOBODY } else { whose[n] }) {
                    Line::No
                } else if ground[n] || (open[n] && whose[n] == NOBODY) {
                    Line::Side
                } else {
                    Line::No
                };
                if edge == Line::Front || kind == Line::No {
                    kind = edge;
                }
            }
            // Between two houses closer than 5 nobody sets a fence, and one still walks round
            // either house.
            let between = free(i)
                && seam(i).is_some_and(edges.sides)
                && root(house[i]) + root(others[i]) >= 5.0
                && house[i].min(others[i]) > sq(2.3)
                && (held[i] || g.around(i).any(|n| held[n]));
            with[i] = seam(i).unwrap_or(NOBODY);
            line[i] = match kind {
                Line::No if between && !edges.bed => Line::Side,
                _ => kind,
            };
        }

        let way: Vec<bool> = (0..g.len()).map(|i| verge[i] || road[i]).collect();
        let walked: Vec<bool> = (0..g.len())
            .map(|i| open[i] && !verge[i] && mine(i))
            .collect();
        let strip = (0..g.len())
            .map(|i| verge[i] && mine(i) && house[i] <= limit)
            .collect();
        let mut plot = Self {
            g,
            yard,
            line,
            with,
            street,
            house,
            wall,
            frame,
            whose,
            me,
            gates: Vec::new(),
            path: Vec::new(),
            ways: Vec::new(),
            steps,
            strip,
            road: road.clone(),
        };
        if !edges.bed {
            plot.clear_walls(land);
        }
        (0..g.len())
            .filter(|&i| door_step[i])
            .for_each(|i| plot.line[i] = Line::No);
        plot.mend(land, &road, &door_step);
        plot.join_mapped(land, &ground, &door_step);
        (0..g.len())
            .filter(|&i| plot.line[i] != Line::No || plot.steps[i].is_some())
            .for_each(|i| plot.yard[i] = false);
        let doors: Vec<_> = if land.doors.is_empty() {
            plot.wall_facing_the_street(land).into_iter().collect()
        } else {
            land.doors.clone()
        };
        for (n, &door) in doors.iter().enumerate() {
            // The street door and an outer stair have a path.
            let path = !land.doors.is_empty() && (n == 0 || (land.stair && n + 1 == doors.len()));
            // The back door of a house in a row leads to its garden alone.
            if !plot.let_out(door, n == 0, path, edges, &way, &walked) && path {
                // Shut in between the neighbours: rather no fence than no way out. The garden
                // behind the house keeps its borders when the door is on the street's side.
                let ((x, z), (dx, dz)) = door;
                let before = g
                    .at((x + dx, z + dz))
                    .is_some_and(|i| plot.street[i] <= plot.wall);
                for i in 0..g.len() {
                    if !(before && plot.line[i] == Line::Side && plot.street[i] > plot.wall) {
                        plot.line[i] = Line::No;
                    }
                }
                plot.gates.clear();
            }
        }
        if plot.gates.is_empty() && !edges.bed {
            plot.gate_beside(edges, &way, &ground);
        }
        Some(plot)
    }

    /// Whether a cell lies between the house's front and the street.
    fn in_front(&self, i: usize) -> bool {
        self.frame.before(self.g.cell(i))
    }

    /// How far behind the back of the house a cell lies, in blocks.
    fn behind(&self, i: usize) -> f64 {
        self.frame.depth(self.g.cell(i)) - (self.frame.v.1 - self.frame.v.0)
    }

    /// Takes the line away where it would stand flat before a wall.
    fn clear_walls(&mut self, land: &Land) {
        let g = self.g;
        for i in 0..g.len() {
            if self.line[i] != Line::Front {
                continue;
            }
            let (x, z) = g.cell(i);
            let flat = SIDES.iter().any(|&(dx, dz)| {
                let wall = |d: i32| land.own.contains(&(x + dx * d, z + dz * d));
                let out = g.at((x - dx, z - dz));
                (wall(1) || wall(2))
                    && out.is_some_and(|o| !self.yard[o] && self.line[o] == Line::No)
            });
            if flat {
                self.line[i] = Line::No;
            }
        }
    }

    fn lines_beside(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        let (x, z) = self.g.cell(i);
        SIDES
            .iter()
            .filter_map(move |d| self.g.at((x + d.0, z + d.1)))
            .filter(|&n| self.line[n] != Line::No)
    }

    /// The line in its joined pieces, of the kinds asked for.
    fn runs(&self, of: impl Fn(Line) -> bool) -> Vec<Vec<usize>> {
        let mut seen = vec![false; self.g.len()];
        let mut runs = Vec::new();
        for i in 0..self.g.len() {
            if seen[i] || !of(self.line[i]) {
                continue;
            }
            seen[i] = true;
            let mut run = vec![i];
            let mut k = 0;
            while k < run.len() {
                for n in self.lines_beside(run[k]) {
                    if !seen[n] && of(self.line[n]) {
                        seen[n] = true;
                        run.push(n);
                    }
                }
                k += 1;
            }
            runs.push(run);
        }
        runs
    }

    /// Whether an end of the line has something to end at: a building, a mapped fence, water or
    /// a field, the stair of a door, or the far side of a mapped path that leads in.
    fn held_up(&self, i: usize, land: &Land, road: &[bool]) -> bool {
        let (x, z) = self.g.cell(i);
        let touches = |mask: &CoordinateBitmap, r: i32| mask.any_in(x - r, z - r, x + r, z + r);
        if touches(land.footprints, 1)
            || touches(&land.map.barriers, 2)
            || touches(&land.map.taken, 1)
            || (-1..=1).any(|dx| {
                (-1..=1).any(|dz| {
                    let near = self.g.at((x + dx, z + dz));
                    near.is_some_and(|n| self.steps[n].is_some_and(|s| s.height > 0))
                        || (land.water)(x + dx, z + dz)
                })
            })
        {
            return true;
        }
        let across = 7;
        (-across..=across).any(|dx| {
            (-across..=across).any(|dz| {
                let there = self.g.at((x + dx, z + dz));
                there.is_some_and(|n| self.line[n] != Line::No) && {
                    let way = bresenham_line(x, 0, z, x + dx, 0, z + dz);
                    let between = &way[1..way.len().max(2) - 1];
                    let mut cells = between.iter().filter_map(|c| self.g.at((c.0, c.2)));
                    let clear = cells.clone().all(|c| self.line[c] == Line::No);
                    clear && cells.any(|c| road[c])
                }
            })
        })
    }

    /// Leads loose ends to the house where it is near, then takes away what still ends nowhere:
    /// a fence closes something or it is not there.
    fn mend(&mut self, land: &Land, road: &[bool], door_step: &[bool]) {
        let g = self.g;
        let end =
            |plot: &Self, i: usize| plot.line[i] != Line::No && plot.lines_beside(i).count() < 2;
        // Between two houses the line comes and goes with their walls; what is left of it there
        // goes, too.
        for run in self.runs(|l| l != Line::No) {
            let shut_in = |&n: &usize| self.line[n] == Line::Side && self.house[n] <= sq(4.5);
            if run.len() < 12 && run.iter().all(shut_in) {
                run.iter().for_each(|&n| self.line[n] = Line::No);
            }
        }
        for i in 0..g.len() {
            if !end(self, i) || self.house[i] > sq(4.5) || self.held_up(i, land, road) {
                continue;
            }
            let mut tie = vec![i];
            let done = loop {
                let last = tie[tie.len() - 1];
                let (x, z) = g.cell(last);
                if SIDES.iter().any(|d| land.own.contains(&(x + d.0, z + d.1))) {
                    break true;
                }
                let next = SIDES
                    .iter()
                    .filter_map(|d| g.at((x + d.0, z + d.1)))
                    .min_by_key(|&n| (self.house[n], n));
                match next {
                    Some(n)
                        if self.house[n] < self.house[last] && self.yard[n] && !door_step[n] =>
                    {
                        tie.push(n)
                    }
                    _ => break false,
                }
            };
            if done {
                tie.iter()
                    .filter(|&&n| n != i)
                    .for_each(|&n| self.line[n] = Line::Front);
            }
        }
        // The border of two gardens stands, though it ends in the open.
        let mut long = vec![false; g.len()];
        for run in self.runs(|l| l == Line::Side) {
            let deep = |n: usize| run.len() >= 9 && self.house[n] > sq(6.0);
            run.iter().for_each(|&n| long[n] = deep(n));
        }
        let mut loose: Vec<usize> = (0..g.len()).filter(|&i| end(self, i)).collect();
        while let Some(i) = loose.pop() {
            if !long[i] && end(self, i) && !self.held_up(i, land, road) {
                self.line[i] = Line::No;
                let (x, z) = g.cell(i);
                loose.extend(SIDES.iter().filter_map(|d| g.at((x + d.0, z + d.1))));
            }
        }
        // One or two posts on their own are no fence.
        for i in 0..g.len() {
            if self.line[i] == Line::No {
                continue;
            }
            let mut run = vec![i];
            run.extend(self.lines_beside(i));
            if run.len() < 3 && run.iter().all(|&n| self.lines_beside(n).count() < 2) {
                run.iter().for_each(|&n| self.line[n] = Line::No);
            }
        }
    }

    /// Leads an end up to the mapped fence it stopped short of.
    fn join_mapped(&mut self, land: &Land, ground: &[bool], door_step: &[bool]) {
        for i in 0..self.g.len() {
            if self.line[i] == Line::No || self.lines_beside(i).count() > 1 {
                continue;
            }
            let (x, z) = self.g.cell(i);
            let mapped = (-2..=2)
                .flat_map(|dx: i32| (-2..=2).map(move |dz: i32| (dx.abs() + dz.abs(), dx, dz)))
                .filter(|&(_, dx, dz)| land.map.barriers.contains(x + dx, z + dz))
                .min();
            let Some((_, dx, dz)) = mapped else { continue };
            let way = four_connected_line(&[(x, z), (x + dx, z + dz)]);
            let between: Option<Vec<usize>> = way[1..way.len() - 1]
                .iter()
                .map(|&c| self.g.at(c).filter(|&n| ground[n] && !door_step[n]))
                .collect();
            for n in between.into_iter().flatten() {
                self.line[n] = self.line[i];
            }
        }
    }

    /// A door for a house whose doors are unknown: the wall cell nearest to the street.
    fn wall_facing_the_street(&self, land: &Land) -> Option<((i32, i32), (i32, i32))> {
        #[allow(clippy::type_complexity)]
        let mut best: Option<(i32, (i32, i32), (i32, i32))> = None;
        for i in 0..self.g.len() {
            let (x, z) = self.g.cell(i);
            if !self.yard[i] {
                continue;
            }
            for (dx, dz) in SIDES {
                let c = (x - dx, z - dz);
                if land.own.contains(&c) {
                    let one = (self.street[i], c, (dx, dz));
                    best = Some(best.map_or(one, |b| b.min(one)));
                }
            }
        }
        best.map(|(_, c, n)| (c, n))
    }

    /// Whether the line runs straight on both sides of a cell, and along x.
    fn straight(&self, (x, z): (i32, i32)) -> Option<bool> {
        let on = |dx: i32, dz: i32| {
            self.g
                .at((x + dx, z + dz))
                .is_some_and(|i| self.line[i] == Line::Front)
        };
        match (on(1, 0) && on(-1, 0), on(0, 1) && on(0, -1)) {
            (true, false) => Some(true),
            (false, true) => Some(false),
            _ => None,
        }
    }

    /// Sees that one gets from a door to the street: over open ground, else through a gate.
    /// False if the neighbours leave no way.
    fn let_out(
        &mut self,
        ((x, z), n): ((i32, i32), (i32, i32)),
        first: bool,
        path: bool,
        edges: Edges,
        street: &[bool],
        ground: &[bool],
    ) -> bool {
        let g = self.g;
        let Some(start) = g.at((x + n.0, z + n.1)) else {
            return true;
        };
        // What a step from one cell to the next costs. A gate stands square in a straight stretch
        // and toward the street, and the house needs one. Stairs are left at their foot.
        let toll = |from: usize, i: usize, d: (i32, i32)| -> Option<u32> {
            let c = g.cell(i);
            // Shutters and grilles hang right beside the wall: no gate opens there.
            let beside = self.house[i] < sq(2.8);
            let extra = if first { 0 } else { 40 } + if beside { 12 } else { 0 };
            let high = |i: usize| self.steps[i].map_or(0, |s| s.height);
            let down = |i: usize, d: (i32, i32)| self.steps[i].is_some_and(|s| s.down == Some(d));
            let walked = match high(from) - high(i) {
                0 => true,
                1 => down(from, d),
                -1 => down(i, (-d.0, -d.1)),
                _ => false,
            };
            let onto = match self.line[i] {
                _ if street[i] => 1,
                Line::No if ground[i] || self.gates.iter().any(|g| g.0 == c) => {
                    1 + 2 * u32::from(beside)
                }
                Line::No => return None,
                Line::Front if self.straight(c) == Some(d.0 == 0) => 3 + extra,
                Line::Front => 12 + extra,
                Line::Side => 40 + extra,
            };
            Some(onto + if walked { 0 } else { 200 })
        };
        let turns = [n, (n.1, n.0), (-n.1, -n.0), (-n.0, -n.1)];
        let mut cost = vec![u32::MAX; g.len()];
        cost[start] = 0;
        let mut queue = std::collections::BinaryHeap::from([std::cmp::Reverse((0, start))]);
        let mut way = Vec::new();
        while let Some(std::cmp::Reverse((so_far, i))) = queue.pop() {
            if street[i] {
                way.push(i);
                break;
            }
            if so_far > cost[i] {
                continue;
            }
            let c = g.cell(i);
            for d in turns {
                let next = g.at((c.0 + d.0, c.1 + d.1));
                if let Some((k, t)) = next.and_then(|k| Some((k, so_far + toll(i, k, d)?))) {
                    if t < cost[k] {
                        cost[k] = t;
                        queue.push(std::cmp::Reverse((t, k)));
                    }
                }
            }
        }
        let Some(mut i) = way.first().copied() else {
            return false;
        };
        // Back to the door, straight as long as it can.
        let mut heading = (-n.0, -n.1);
        while i != start {
            let c = g.cell(i);
            let Some((t, k)) = std::iter::once(heading).chain(turns).find_map(|t| {
                let k = g.at((c.0 + t.0, c.1 + t.1))?;
                let onto = toll(k, i, (-t.0, -t.1))?;
                (cost[k] != u32::MAX && cost[k] + onto == cost[i]).then_some((t, k))
            }) else {
                break;
            };
            (heading, i) = (t, k);
            way.push(i);
        }
        let mut crossed = false;
        for w in way.windows(2) {
            let (c, from) = (g.cell(w[0]), g.cell(w[1]));
            let on_line = self.line[w[0]] != Line::No;
            if on_line {
                // One gate shuts a way that crosses the line where it steps.
                let inward = (from.0 - c.0, from.1 - c.1);
                self.gates
                    .push((c, (!crossed && edges.gate).then_some(inward)));
            }
            crossed = on_line;
        }
        for &(c, _) in &self.gates {
            if let Some(i) = g.at(c) {
                self.line[i] = Line::No;
            }
        }
        self.ways.extend(way.iter().map(|&i| g.cell(i)));
        if path && way.len() <= 30 {
            let cells = way
                .iter()
                .filter(|&&i| !street[i] && self.steps[i].is_none_or(|s| s.height == 0))
                .map(|&i| g.cell(i));
            self.path.extend(cells);
        }
        true
    }

    /// A yard no door of the house needed a gate for gets one beside the house.
    fn gate_beside(&mut self, edges: Edges, way: &[bool], ground: &[bool]) {
        let g = self.g;
        let gate = (0..g.len())
            .filter(|&i| self.line[i] == Line::Front)
            .filter_map(|i| {
                let c = g.cell(i);
                let n = if self.straight(c)? { (0, 1) } else { (1, 0) };
                [n, (-n.0, -n.1)].into_iter().find_map(|d| {
                    let within = g.at((c.0 + d.0, c.1 + d.1))?;
                    let without = g.at((c.0 - d.0, c.1 - d.1))?;
                    let opens = self.yard[within] && (way[without] || ground[without]);
                    (opens && self.street[without] < self.street[within]).then_some((
                        self.house[i] < sq(2.8),
                        self.house[i],
                        i,
                        c,
                        d,
                    ))
                })
            })
            .min();
        if let Some((_, _, i, c, inward)) = gate {
            self.gates.push((c, edges.gate.then_some(inward)));
            self.line[i] = Line::No;
        }
    }
}

/// The directions of a house: along its longest wall and out to the street.
struct Frame {
    along: (f64, f64),
    out: (f64, f64),
    /// First and last of the outline along both.
    u: (f64, f64),
    v: (f64, f64),
}

impl Frame {
    fn of(outline: &[ProcessedNode], street: impl Fn(i32, i32) -> i32) -> Self {
        let longest = outline
            .windows(2)
            .map(|w| (f64::from(w[1].x - w[0].x), f64::from(w[1].z - w[0].z)))
            .max_by(|a, b| (a.0.hypot(a.1)).total_cmp(&b.0.hypot(b.1)))
            .filter(|d| d.0.hypot(d.1) >= 1.0)
            .unwrap_or((1.0, 0.0));
        let len = longest.0.hypot(longest.1);
        let axis = (longest.0 / len, longest.1 / len);
        let span = |d: (f64, f64)| {
            outline.iter().fold((f64::MAX, f64::MIN), |s, n| {
                let v = f64::from(n.x) * d.0 + f64::from(n.z) * d.1;
                (s.0.min(v), s.1.max(v))
            })
        };
        // Of the four ways out of the house's middle, the one that comes nearest to a street.
        let ways = [
            axis,
            (-axis.0, -axis.1),
            (-axis.1, axis.0),
            (axis.1, -axis.0),
        ];
        let mut out = ways[0];
        let mut best = i32::MAX;
        for d in ways {
            let along = (-d.1, d.0);
            let (u, v) = (span(along), span(d));
            let mid = (u.0 + u.1) / 2.0;
            let at = |v: f64| {
                (
                    (along.0 * mid + d.0 * v).round() as i32,
                    (along.1 * mid + d.1 * v).round() as i32,
                )
            };
            let (x, z) = at(v.1 + 1.0);
            let far = street(x, z);
            if far < best {
                (best, out) = (far, d);
            }
        }
        let along = (-out.1, out.0);
        Self {
            along,
            out,
            u: span(along),
            v: span(out),
        }
    }

    /// How far behind the house's front a cell lies, in blocks.
    fn depth(&self, (x, z): (i32, i32)) -> f64 {
        self.v.1 - f64::from(x) * self.out.0 - f64::from(z) * self.out.1
    }

    /// One block toward the street, along x or z.
    fn step_out(&self) -> (i32, i32) {
        let (x, z) = self.out;
        if x.abs() > z.abs() {
            (x.signum() as i32, 0)
        } else {
            (0, z.signum() as i32)
        }
    }

    /// Where along the street a cell lies, in blocks.
    fn across(&self, (x, z): (i32, i32)) -> f64 {
        f64::from(x) * self.along.0 + f64::from(z) * self.along.1
    }

    /// Whether a cell lies before the front of the house.
    fn before(&self, c: (i32, i32)) -> bool {
        self.depth(c) < 1.0
    }
}

/// How a fence of a kit's block is put up.
#[derive(Clone)]
struct Fence {
    /// A plain stretch and a post, from the ground up.
    field: Vec<Block>,
    post: Vec<Block>,
    cap: Option<Block>,
}

/// Blocks between two posts.
const BAY: i32 = 4;

impl Fence {
    fn of(block: Block, height: i32, wall: Block, roll: u32) -> Self {
        let h = height.clamp(1, 4) as usize;
        let name = block.name();
        let plain = vec![block; h];
        let (field, post, cap) = if block == IRON_BARS {
            if h >= 2 && roll < 55 {
                // Railings on a low wall of the house's own stone, between piers.
                let base = masonry(wall);
                let mut field = vec![IRON_BARS; h];
                field[0] = base;
                (field, vec![base; h], Some(slab_true_colour(base)))
            } else {
                (plain, vec![ANDESITE_WALL; h], None)
            }
        } else if name.ends_with("_fence") {
            let post = if h >= 2 && roll < 40 {
                log_of(block)
            } else {
                block
            };
            (plain, vec![post; h], None)
        } else if name.ends_with("_planks") {
            (plain, vec![log_of(block); h], None)
        } else if name.ends_with("_wall") || name.ends_with("_leaves") || name.ends_with("_log") {
            (plain.clone(), plain, None)
        } else {
            let cap = (h < 3 && roll < 50).then(|| slab_true_colour(block));
            (plain.clone(), plain, cap)
        };
        Self { field, post, cap }
    }

    fn hedge(&self) -> bool {
        self.field[0].name().ends_with("_leaves")
    }
}

/// Stone for the base of railings that goes with a wall.
/// A garden wall is plastered plain, whatever the study's palette holds: a strong colour stays on
/// one in ten.
fn calm(block: Block, roll: u32) -> Block {
    let name = block.name();
    let strong = [
        "yellow", "orange", "red_", "pink", "lime", "green", "blue", "cyan", "magenta", "purple",
    ];
    let painted = name.ends_with("terracotta") || name.ends_with("_concrete");
    if !painted || roll.is_multiple_of(10) || !strong.iter().any(|s| name.contains(s)) {
        return block;
    }
    [
        WHITE_CONCRETE,
        WHITE_CONCRETE,
        LIGHT_GRAY_CONCRETE,
        WHITE_TERRACOTTA,
    ][(roll / 10 % 4) as usize]
}

fn masonry(wall: Block) -> Block {
    let timber = is_timber(wall) || is_glass_wall(wall) || !whole_block(wall);
    if timber {
        STONE_BRICKS
    } else {
        wall
    }
}

fn log_of(wood: Block) -> Block {
    match wood {
        SPRUCE_PLANKS | DARK_OAK_FENCE => DARK_OAK_LOG,
        BIRCH_FENCE | PALE_OAK_FENCE => BIRCH_LOG,
        JUNGLE_FENCE => JUNGLE_LOG,
        OAK_FENCE => OAK_LOG,
        _ => SPRUCE_LOG,
    }
}

/// Default height of a fence whose kit gives none.
fn usual_height(block: Block) -> i32 {
    let name = block.name();
    let low = ["_fence", "_wall", "_leaves"]
        .iter()
        .any(|e| name.ends_with(e));
    if low {
        1
    } else {
        2
    }
}

/// Lays the yard round a finished house.
///
/// `stair` is the lowest step of a stair on the outer wall and the way off it.
pub(super) fn build(
    editor: &mut WorldEditor,
    site: &Site,
    look: &Regional,
    stair: Option<((i32, i32), (i32, i32))>,
) {
    let Some(map) = editor.yard_land() else {
        return;
    };
    // Row houses of a tradition lay out their own front gardens.
    let kit_garden = site.config.row.is_some_and(|k| k.garden);
    let home = matches!(look.usage, Use::House | Use::Farm | Use::Hall | Use::Flats);
    let shed = matches!(
        site.config.category,
        BuildingCategory::Garage | BuildingCategory::Shed | BuildingCategory::Greenhouse
    ) || is_farm_building(BuildingCategory::building_type(site.element));
    if !home
        || shed
        || kit_garden
        || site.is_part()
        || site.scale < 0.7
        || site.config.ground != GroundFloor::Plain
        || site.own_cells.len() > 6000
        || site
            .floor
            .first()
            .is_none_or(|c| map.sheds.contains(c.0, c.1))
    {
        return;
    }
    // Common land has no fences round one house; flats have their bed.
    if look.place != Place::Estate && map.plots.of(site.element.id).is_none() {
        return;
    }
    if let Some(wanted) = Wanted::of(site, look) {
        wanted.build(editor, site, look, &map, stair);
    }
}

/// Countries whose suburbs hold rich and poor streets under one style.
const RICH_AND_POOR: &[&str] = &["za", "ke", "zm", "zw", "mw", "sd", "na", "bw", "tz", "ug"];

/// The ground a plot of such a suburb has: swept earth where it is small, lawn where it is large.
fn by_wealth(look: &Regional, m2: f64, word: &'static str) -> &'static str {
    let both = look.place == Place::Suburb && RICH_AND_POOR.contains(&super::walls::country(look));
    match word {
        "lawn" | "flowers" if both && m2 < 260.0 => "swept_earth",
        "swept_earth" if both && m2 > 650.0 => "lawn",
        _ => word,
    }
}

/// How much of the paving along a wall has a potted plant on it, in percent.
fn pot_share(look: &Regional) -> u64 {
    let given = look.words(Field::YardThings);
    let pots = given.iter().find(|w| w.0 == "pots");
    pots.map_or(9, |w| 4 + u64::from(w.1) / 4)
}

fn pot(roll: u64) -> Block {
    [
        POTTED_RED_TULIP,
        POTTED_DANDELION,
        POTTED_BLUE_ORCHID,
        POTTED_ALLIUM,
        DECORATED_POT,
    ][(roll % 5) as usize]
}

/// Whether bare earth lies where wetter lands have grass.
pub(super) fn sandy(climate: Climate) -> bool {
    matches!(
        climate,
        Climate::HotDesert | Climate::HotSteppe | Climate::ColdDesert
    )
}

/// What path, drive and court are paved with.
pub(super) fn paving(ground: Option<&str>, look: &Regional, roll: u64, sandy: bool) -> Block {
    match ground {
        Some("gravel") => GRAVEL,
        Some("swept_earth") => DIRT_PATH,
        _ if look.place == Place::Village && ground != Some("paved") => {
            [GRAVEL, DIRT_PATH, COBBLESTONE][(roll % 3) as usize]
        }
        _ if sandy => [SMOOTH_SANDSTONE, CUT_SANDSTONE, SMOOTH_STONE][(roll % 3) as usize],
        _ => [
            SMOOTH_STONE,
            STONE_BRICKS,
            POLISHED_ANDESITE,
            LIGHT_GRAY_CONCRETE_POWDER,
            // China's courts are laid in grey brick, not red.
            if crate::regional_style::style_name(look.style).starts_with("cn-") {
                STONE_BRICKS
            } else {
                BRICK
            },
        ][(roll % 5) as usize],
    }
}

/// What a kit wants of one yard.
struct Wanted {
    front: Option<Fence>,
    gate: Option<&'static str>,
    /// What a metal gate is made of.
    steel: DoorStyle,
    ground: Option<&'static str>,
    items: Vec<&'static str>,
    drive: bool,
    /// The drive runs along the house, not up to its front.
    beside: bool,
    bed: bool,
    reach: Reach,
    roll: u64,
}

impl Wanted {
    fn of(site: &Site, look: &Regional) -> Option<Self> {
        // Neighbours lean to one fence: more than half of a street's houses share a draw.
        let first = site.outline.nodes.first()?;
        let street = look.reseeded(district_seed(first.x, first.z, site.scale));
        let mut rng = element_rng(site.element.id ^ 0x7A2D_0000_0000_0001);
        let of_street = rng.random_bool(0.6);
        let bed = look.place == Place::Estate;
        let drawn = if of_street { &street } else { look };
        let wall = site.config.own_wall();
        let fence = |look: &Regional, roll: u32| {
            let block = look.block(Field::YardFence).filter(|b| *b != AIR)?;
            let height = look
                .between(Field::YardFenceHeight)
                .unwrap_or_else(|| usual_height(block));
            let id = site.element.id;
            let own = coord_hash((id >> 9) as i32, id as i32) as u32;
            Some(Fence::of(calm(block, own), height, calm(wall, own), roll))
        };
        let front = fence(drawn, rng.random_range(0..100));
        let ground = drawn.word(Field::YardFront);
        // The studies give each thing its own share, the kits one weight among all.
        let mut items: Vec<&str> = look
            .words(Field::YardThings)
            .iter()
            .filter(|w| rng.random_range(0..100) < w.1)
            .map(|w| w.0)
            .collect();
        let studied = !look.words(Field::YardThings).is_empty();
        for (n, share) in [(1, 0.75), (2, 0.35)] {
            if !studied && rng.random_bool(share) {
                let own = look.reseeded(site.element.id ^ (n << 40));
                items.extend(own.word(Field::YardItems));
            }
        }
        items.dedup();
        let blocks = |m: i32| (f64::from(m) * site.scale.min(1.0)).round() as i32;
        let reach = if bed {
            Reach {
                all: blocks(3),
                front: 0,
            }
        } else {
            Reach {
                all: blocks(76),
                front: blocks(if look.place == Place::Village { 12 } else { 20 }),
            }
        };
        #[cfg(test)]
        let ground = match tests::KIND.get() {
            Some((ground, item)) => {
                items = vec![item];
                Some(ground)
            }
            None => ground,
        };
        let car = items.contains(&"car");
        let drives = match drawn.word(Field::YardDrive) {
            Some(word) => word != "none",
            None => rng.random_bool(0.35),
        };
        Some(Self {
            front,
            gate: drawn.word(Field::YardGate),
            steel: drawn
                .word(Field::EntranceDoor)
                .and_then(entrances::painted)
                .unwrap_or_else(|| entrances::steel(site.config, look)),
            ground,
            drive: !bed && (car || drives),
            beside: matches!(drawn.word(Field::YardDrive), Some("beside" | "carport")),
            items,
            bed,
            reach,
            roll: rng.random(),
        })
    }

    fn build(
        mut self,
        editor: &mut WorldEditor,
        site: &Site,
        look: &Regional,
        map: &YardLand,
        stair: Option<((i32, i32), (i32, i32))>,
    ) {
        let paved = |x: i32, z: i32| {
            editor.surface_is_sealed(x, z) || editor.in_drawn(x, z) || editor.on_rail_bed(x, z)
        };
        let water = |x: i32, z: i32| editor.water_at(x, z) || editor.is_lc_water(x, z);
        let garden_land = editor.garden_land();
        let own_plot = map.plots.of(site.element.id).filter(|_| !self.bed);
        // A yard whose land and crowns lie outside what the run writes.
        const BESIDE: i32 = 20;
        let plot = own_plot.iter().map(|p| p.bounds());
        let cells = site.own_cells.iter().map(|&(x, z)| [x, z, x, z]);
        let at = plot
            .chain(cells)
            .reduce(|a, b| {
                [
                    a[0].min(b[0]),
                    a[1].min(b[1]),
                    a[2].max(b[2]),
                    a[3].max(b[3]),
                ]
            })
            .map(|b| (b[0], b[2], b[1], b[3]));
        if at
            .and_then(|at| crate::storeys::near_written(at, BESIDE))
            .is_none()
        {
            return;
        }
        let land = Land {
            own: site.own_cells,
            outline: &site.outline.nodes,
            doors: site
                .entrances
                .iter()
                .flat_map(|e| {
                    let two = ((e.x + e.tangent.0, e.z + e.tangent.1), e.normal);
                    std::iter::once(((e.x, e.z), e.normal)).chain(e.double.then_some(two))
                })
                .filter(|(_, n)| *n != (0, 0))
                .map(|((x, z), n)| {
                    // The wall may stand a block in under an eave.
                    let own = site.own_cells.contains(&(x + n.0, z + n.1));
                    let d = i32::from(own);
                    ((x + n.0 * d, z + n.1 * d), n)
                })
                .chain(stair)
                .collect(),
            stair: stair.is_some(),
            footprints: site.footprints,
            roads: site.road_mask,
            streets: garden_land.map_or(site.road_mask, |l| &l.streets),
            passages: site.passages,
            map,
            plot: own_plot,
            paved: &paved,
            water: &water,
            steps: &|x, z| Step::at(editor, x, z),
        };
        let borders = Borders {
            plot: own_plot,
            scale: site.scale,
            known: Default::default(),
        };
        let edges = Edges {
            fence: true,
            front: self.front.is_some(),
            bed: self.bed,
            gate: self.gate != Some("none") && !self.bed,
            sides: &|n| borders.fence(n).is_some(),
            strip: (has_strips(look) || ditch(look).is_some()) && !self.bed,
        };
        let laid = Plot::lay_out(&land, self.reach, edges);
        let doors = land.doors;
        let Some(mut plot) = laid else {
            return;
        };
        // Only a paved court before the house takes a car up to its front.
        let court = matches!(self.ground, Some("paved" | "gravel" | "swept_earth"));
        let mut drive = self.drive.then(|| plot.take_drive(court)).flatten();
        if self.drive && self.front.is_none() {
            drive = drive.or_else(|| plot.open_drive(self.beside, court));
        }
        let land = plot.yard.iter().filter(|y| **y).count() + site.own_cells.len();
        let m2 = land as f64 / (site.scale * site.scale);
        self.ground = self.ground.map(|w| by_wealth(look, m2, w));
        let sandy = sandy(editor.climate());
        let kit = look.block(Field::YardPaving).filter(|b| *b != AIR);
        let paving = match self.ground {
            Some("gravel" | "swept_earth") => paving(self.ground, look, self.roll, sandy),
            _ => kit.unwrap_or_else(|| paving(self.ground, look, self.roll, sandy)),
        };
        let garden = (!self.bed).then(|| {
            Garden::of(
                look,
                editor.climate(),
                &plot,
                site.element.id,
                site.scale,
                m2,
            )
        });
        #[cfg(test)]
        let garden = garden.filter(|_| tests::KIND.get().is_none());
        self.lay_ground(editor, site, &plot, paving, sandy);
        if let Some(garden) = &garden {
            garden.lay(editor, site, &plot, kit.unwrap_or(paving), sandy);
        }
        self.put_up_fence(editor, &plot, &borders);
        self.hang_gates(editor, site, &plot, drive.as_ref(), &borders);
        let mut used = plot.ways.iter().copied().collect::<FnvHashSet<_>>();
        for &((x, z), n) in &doors {
            // A door set back has its step in the line of the wall.
            (0..=2).for_each(|d| {
                used.insert((x + n.0 * d, z + n.1 * d));
            });
        }
        if let Some(d) = &mut drive {
            if edges.strip {
                plot.over_the_walk(d, &|x, z| editor.on_carriageway(x, z), &|x, z| {
                    site.footprints.contains(x, z) || map.barriers.contains(x, z)
                });
            }
            used.extend(d.cells.iter().copied());
            for &(x, z) in &d.cells {
                let track = match look.word(Field::YardDriveGround) {
                    Some("gravel") => GRAVEL,
                    Some("swept_earth") => swept(x, z),
                    Some("two_tracks") => COARSE_DIRT,
                    _ => paving,
                };
                editor.set_block(track, x, 0, z, None, Some(&[]));
            }
        }
        if let Some(kind) = ditch(look).filter(|_| !self.bed) {
            self.dig(editor, &plot, kind, drive.as_ref(), &mut used);
        }
        if !self.bed {
            self.wear(editor, &plot, look, drive.as_ref());
        }
        if let Some(garden) = &garden {
            garden.part(editor, &plot, borders.fence(NOBODY));
            garden.put_up_shed(editor, &plot, map, &mut used);
        }
        let beds = Beds::of(look, editor.climate(), site.element.id);
        for item in &self.items {
            self.set_item(editor, &plot, &beds, item, &mut used, drive.as_ref());
        }
        self.plant(editor, site, &plot, &beds, look, &mut used);
        if let Some(garden) = &garden {
            garden.plant(editor, site, &plot, self.roll, &mut used);
        }
    }

    /// Digs the ditch before the fence, one block deep in the second row from the road, with a
    /// bridge before each gate and drive, and sets a bench beside some gates.
    fn dig(
        &self,
        editor: &mut WorldEditor,
        plot: &Plot,
        (floor, bridge, bench): (Block, Block, bool),
        drive: Option<&Drive>,
        used: &mut FnvHashSet<(i32, i32)>,
    ) {
        let g = plot.g;
        let over: FnvHashSet<(i32, i32)> = (plot.path.iter().copied())
            .chain(plot.gates.iter().map(|g| g.0))
            .chain(drive.iter().flat_map(|d| d.cells.iter().copied()))
            .collect();
        let free = |(x, z): (i32, i32)| {
            !crate::ground_generation::on_pavement(editor, x, z)
                && editor
                    .get_block_absolute(x, editor.get_absolute_y(x, 1, z), z)
                    .is_none_or(entrances::soft)
        };
        let road = |(x, z): (i32, i32)| editor.on_carriageway(x, z);
        let (dug, bridges) = plot.ditch(&over, &road, &free);
        for &(x, z) in &bridges {
            editor.set_block(bridge, x, 0, z, None, None);
        }
        for &(x, z) in &dug {
            editor.dig_ditch(x, z);
            editor.keep_door_way(x, z);
            let bare = coord_hash(x ^ 0xD17C, z) % 100 < 25;
            let floor = if bare { COARSE_DIRT } else { floor };
            editor.set_block(floor, x, -1, z, None, None);
        }
        used.extend(dug.into_iter().chain(bridges.iter().copied()));
        if !bench || self.roll % 100 >= 45 {
            return;
        }
        // On the bridge, its back to the fence: beside the gate, not before it.
        let seat = bridges.iter().find_map(|&(x, z)| {
            let back = SIDES.iter().find(|d| {
                g.at((x + d.0, z + d.1))
                    .is_some_and(|n| plot.line[n] == Line::Front)
            })?;
            let clear = SIDES.iter().all(|d| !over.contains(&(x + d.0, z + d.1)));
            (clear && !over.contains(&(x, z))).then_some(((x, z), *back))
        });
        if let Some(((x, z), back)) = seat {
            let facing = stair_facing(facing_for_normal(back.0, back.1));
            let seat = create_stair_with_properties(SPRUCE_STAIRS, facing, StairShape::Straight);
            let y = editor.get_absolute_y(x, 1, z);
            editor.set_block_with_properties_absolute(seat, x, y, z, None, None);
        }
    }

    /// Treads the grass bare along paths, drives, the walk and the street: a line one block wide
    /// in broken runs, many near the road and none at the house.
    fn wear(&self, editor: &mut WorldEditor, plot: &Plot, look: &Regional, drive: Option<&Drive>) {
        let share = worn_edges(look);
        let g = plot.g;
        let mut trod = vec![false; g.len()];
        for &c in plot.path.iter().chain(drive.iter().flat_map(|d| &d.cells)) {
            if let Some(i) = g.at(c) {
                trod[i] = true;
            }
        }
        let root = |v: i32| f64::from(v).sqrt() / 10.0;
        let edge = (0..g.len()).filter(|&i| plot.strip[i]);
        let Some(kerb) = edge.map(|i| root(plot.street[i])).reduce(f64::min) else {
            return;
        };
        let walk: Vec<bool> = (0..g.len())
            .map(|i| {
                let (x, z) = g.cell(i);
                plot.strip[i] && crate::ground_generation::on_pavement(editor, x, z)
            })
            .collect();
        let odds = |i: usize| {
            let (x, z) = g.cell(i);
            let taken = trod[i] || walk[i] || editor.in_ditch(x, z);
            if taken || !(plot.strip[i] || (plot.yard[i] && plot.in_front(i))) {
                return 0.0;
            }
            let beside = |of: &[bool]| {
                let sides = [(1, 0), (-1, 0), (0, 1), (0, -1)];
                let cells = sides.iter().filter_map(|&(a, b)| g.at((x + a, z + b)));
                cells.into_iter().any(|n| of[n])
            };
            let (road, house) = (root(plot.street[i]) - kerb, root(plot.house[i]) - 1.0);
            let most = if beside(&trod) {
                0.55
            } else if plot.strip[i] && road < 0.8 {
                0.45
            } else if beside(&walk) {
                0.35
            } else {
                return 0.0;
            };
            let far = (road - 3.0).max(0.0);
            let thin = (house / (house + far).max(2.0)).clamp(0.0, 1.0);
            most * f64::from(share) / 100.0 * thin * thin
        };
        let odds: Vec<f64> = (0..g.len()).map(odds).collect();
        for i in (0..g.len()).filter(|&i| odds[i] > 0.0) {
            let (x, z) = g.cell(i);
            let Some(top) = worn_top(x, z, |x, z| g.at((x, z)).map_or(0.0, |n| odds[n])) else {
                continue;
            };
            // The strip before the fence has no ground yet.
            if plot.strip[i] || editor.check_for_block(x, 0, z, Some(&[GRASS_BLOCK])) {
                editor.set_block(top, x, 0, z, Some(&[GRASS_BLOCK]), None);
            }
        }
    }

    /// Whether a yard's ground follows `yard.front` here.
    fn dressed(&self, plot: &Plot, i: usize) -> bool {
        self.bed || plot.in_front(i)
    }

    fn lay_ground(
        &self,
        editor: &mut WorldEditor,
        site: &Site,
        plot: &Plot,
        paving: Block,
        sandy: bool,
    ) {
        // A path block turns to dirt under anything solid.
        let solid = |top: Block| if top == DIRT_PATH { COARSE_DIRT } else { top };
        for &((x, z), _) in &plot.gates {
            editor.set_block(solid(paving), x, 0, z, None, None);
        }
        for &(x, z) in &plot.path {
            editor.set_block(paving, x, 0, z, None, None);
            editor.keep_door_way(x, z);
        }
        for i in 0..plot.g.len() {
            let own_line = plot.line[i] == Line::Front;
            if !(plot.yard[i] || own_line) || !self.dressed(plot, i) {
                continue;
            }
            let (x, z) = plot.g.cell(i);
            let top = match self.ground {
                Some("paved") => paving,
                Some("gravel") => GRAVEL,
                // Swept bare, trodden hard near the house.
                Some("swept_earth") => swept(x, z),
                Some("trees") if sandy => COARSE_DIRT,
                Some("none") if !self.bed => continue,
                _ => GRASS_BLOCK,
            };
            let top = if own_line { solid(top) } else { top };
            if !site.passages.contains(x, z) {
                editor.set_block(top, x, 0, z, None, None);
            }
        }
        // Behind a fence, and between it and the paving, no field is sown.
        let fenced = plot.line.iter().any(|l| *l != Line::No);
        for i in (0..plot.g.len()).filter(|_| fenced) {
            let (x, z) = plot.g.cell(i);
            let garden = plot.yard[i] || plot.strip[i] || plot.line[i] != Line::No;
            if garden && editor.is_lc_crop(x, z) {
                editor.set_block(GRASS_BLOCK, x, 0, z, None, None);
            }
        }
    }

    fn put_up_fence(&self, editor: &mut WorldEditor, plot: &Plot, borders: &Borders) {
        let g = plot.g;
        let gate = |c: (i32, i32)| plot.gates.iter().any(|g| g.0 == c);
        let mut laid: Vec<(i32, i32, i32)> = Vec::new();
        for i in 0..g.len() {
            let c @ (x, z) = g.cell(i);
            let fence = match plot.line[i] {
                Line::No => continue,
                Line::Front => self.front.clone().or_else(|| borders.fence(NOBODY)),
                Line::Side => borders.fence(plot.with[i]),
            };
            // The neighbour may have put up this very line.
            let Some(fence) = fence.filter(|_| !editor.is_barrier(x, z)) else {
                continue;
            };
            let next: Vec<(i32, i32)> = SIDES.iter().map(|d| (c.0 + d.0, c.1 + d.1)).collect();
            let joined = |n: &&(i32, i32)| {
                g.at(**n).is_some_and(|i| plot.line[i] != Line::No) || editor.is_barrier(n.0, n.1)
            };
            let ends = next.iter().filter(joined).count() < 2 || next.iter().any(|&n| gate(n));
            let post = ends || is_pier(c, &|n| joined(&&n));
            let rows = if post { &fence.post } else { &fence.field };
            // A wall as high as the windows close behind it is railings from its second block on.
            let hides = whole_block(rows[0])
                && !fence.hedge()
                && SIDES
                    .iter()
                    .any(|d| (1..=4).any(|k| editor.on_wall_footprint(x + d.0 * k, z + d.1 * k)));
            let low = plot.line[i] == Line::Front && hides;
            // At a step in the ground the fence reaches up to its neighbour, or a gap shows.
            let ground = editor.get_absolute_y(x, 0, z);
            let step = next
                .iter()
                .filter(joined)
                .map(|n| editor.get_absolute_y(n.0, 0, n.1) - ground)
                .max()
                .unwrap_or(0)
                .clamp(0, 2);
            if fence.hedge() {
                editor.set_block_absolute(GRASS_BLOCK, x, ground, z, None, None);
                editor.register_hedge(x, z);
            }
            editor.register_barrier(x, z);
            let column = std::iter::repeat_n(rows[0], step as usize).chain(rows.iter().copied());
            let mut y = ground;
            for (n, block) in column.enumerate() {
                y += 1;
                let block = if low && n > step as usize {
                    IRON_BARS
                } else {
                    block
                };
                editor.set_block_absolute(block, x, y, z, None, None);
                laid.push((x, y, z));
            }
            // A pier has its cap, a plain wall one all along.
            let capped = post || fence.field == fence.post;
            if let Some(cap) = fence.cap.filter(|_| capped && !low) {
                editor.set_block_absolute(cap, x, y + 1, z, None, None);
            }
        }
        for &(x, y, z) in &laid {
            knit(editor, x, y, z);
            for (dx, dz) in SIDES {
                if editor.is_barrier(x + dx, z + dz) {
                    knit(editor, x + dx, y, z + dz);
                }
            }
        }
    }

    fn hang_gates(
        &self,
        editor: &mut WorldEditor,
        site: &Site,
        plot: &Plot,
        drive: Option<&Drive>,
        borders: &Borders,
    ) {
        let Some(fence) = self.front.clone().or_else(|| borders.fence(NOBODY)) else {
            return;
        };
        let high = fence.field.len() >= 2;
        let word = self.gate.unwrap_or("plain");
        let pick = |of: &[Block]| of[(self.roll >> 8) as usize % of.len()];
        let wood = match fence.field[0] {
            DARK_OAK_FENCE => DARK_OAK_FENCE_GATE,
            BIRCH_FENCE | PALE_OAK_FENCE => BIRCH_FENCE_GATE,
            OAK_FENCE => OAK_FENCE_GATE,
            _ if word == "metal" => DARK_OAK_FENCE_GATE,
            _ => SPRUCE_FENCE_GATE,
        };
        for &((x, z), way) in &plot.gates {
            // No gate here, or one stands right before.
            let Some(inward) = way else { continue };
            let along = (inward.1.abs(), inward.0.abs());
            let y = editor.get_absolute_y(x, 0, z);
            editor.register_barrier(x, z);
            if !high {
                place_gate(editor, wood, x, y + 1, z, inward.0 == 0);
                continue;
            }
            let door = match word {
                "metal" => self.steel.base_block(),
                "plain" => pick(&[SPRUCE_DOOR_LOWER, OAK_DOOR]),
                _ => pick(&[SPRUCE_DOOR_LOWER, DARK_OAK_DOOR_LOWER]),
            };
            let facing = facing_for_normal(inward.0, inward.1);
            for (dy, half) in [(1, "lower"), (2, "upper")] {
                let props = [("half", half), ("facing", facing), ("hinge", "left")];
                let leaf = cached_prop_block(door, &props);
                editor.set_block_with_properties_absolute(leaf, x, y + dy, z, None, None);
            }
            let beside = [-1, 1].map(|t| (x + along.0 * t, z + along.1 * t));
            let clear = (-2..=2).all(|t| {
                (-1..=1).all(|d| {
                    let c = (
                        x + along.0 * t + inward.0 * d,
                        z + along.1 * t + inward.1 * d,
                    );
                    !site.footprints.contains(c.0, c.1) && !site.on_road(c.0, c.1)
                })
            });
            // At a bend there is nothing on one side to carry an arch.
            let square = beside.iter().all(|c| editor.is_barrier(c.0, c.1));
            // Who climbs a step right behind the gate needs the room over it.
            let (ix, iz) = (x + inward.0, z + inward.1);
            let climbs = editor.get_absolute_y(ix, 0, iz) > y
                || editor
                    .get_block_absolute(ix, y + 1, iz)
                    .is_some_and(|b| !entrances::soft(b));
            let roofed = word == "roofed" && clear && square;
            if climbs {
                continue;
            }
            if roofed || (word == "arch" && square) {
                let solid = whole_block(fence.post[0]) && !is_timber(fence.post[0]);
                let post = if solid { fence.post[0] } else { SPRUCE_LOG };
                let beam = if roofed { SPRUCE_PLANKS } else { post };
                for (px, pz) in beside {
                    for dy in 1..=3 {
                        let block = if dy == 3 { beam } else { post };
                        let over = [
                            IRON_BARS,
                            fence.field[0],
                            fence.post[0],
                            fence.field[fence.field.len() - 1],
                        ];
                        editor.set_block_absolute(block, px, y + dy, pz, Some(&over), None);
                    }
                }
                editor.set_block_absolute(beam, x, y + 3, z, None, None);
            } else if fence.field.len() > 2 {
                for dy in 3..=fence.field.len() as i32 {
                    editor.set_block_absolute(fence.field[0], x, y + dy, z, None, None);
                }
            }
            if roofed {
                // A small gable roof along the fence, a block out to either side.
                for t in -2..=2 {
                    let (rx, rz) = (x + along.0 * t, z + along.1 * t);
                    editor.set_block_absolute(DARK_OAK_PLANKS, rx, y + 4, rz, None, None);
                    editor.set_block_absolute(DARK_OAK_SLAB, rx, y + 5, rz, None, None);
                    for d in [-1, 1] {
                        let up = stair_facing(facing_for_normal(-inward.0 * d, -inward.1 * d));
                        let stair =
                            create_stair_with_properties(DARK_OAK_STAIRS, up, StairShape::Straight);
                        let (sx, sz) = (rx + inward.0 * d, rz + inward.1 * d);
                        editor.set_block_with_properties_absolute(stair, sx, y + 4, sz, None, None);
                    }
                }
            }
        }
        // The gate of the drive: leaves of sheet or board, as high as the fence.
        for &(x, z) in drive.iter().flat_map(|d| &d.gate) {
            let y = editor.get_absolute_y(x, 0, z);
            let inward = drive.map_or((0, 1), |d| d.inward);
            editor.register_barrier(x, z);
            if word == "none" {
                continue;
            }
            if !high {
                place_gate(editor, wood, x, y + 1, z, inward.0 == 0);
                continue;
            }
            let leaf = match word {
                "metal" => self.steel.trapdoor_block(),
                _ => pick(&[SPRUCE_TRAPDOOR, DARK_OAK_TRAPDOOR]),
            };
            let facing = facing_for_normal(inward.0, inward.1);
            for dy in 1..=(fence.field.len() as i32).min(3) {
                let panel = make_open_trapdoor(leaf, facing);
                editor.set_block_with_properties_absolute(panel, x, y + dy, z, None, None);
            }
        }
    }

    /// Beds and trees on what is left of the front.
    fn plant(
        &self,
        editor: &mut WorldEditor,
        site: &Site,
        plot: &Plot,
        beds: &Beds,
        look: &Regional,
        used: &mut FnvHashSet<(i32, i32)>,
    ) {
        let g = plot.g;
        let salt = self.roll as i32;
        let by = |c: (i32, i32), what: &dyn Fn((i32, i32)) -> bool| {
            SIDES.iter().any(|d| what((c.0 + d.0, c.1 + d.1)))
        };
        let own = |c: (i32, i32)| site.own_cells.contains(&c);
        // Some walls stand a block outside the cells of their house.
        let outer: FnvHashSet<(i32, i32)> = (0..g.len())
            .filter(|&i| plot.yard[i])
            .map(|i| g.cell(i))
            .filter(|&c| !used.contains(&c) && by(c, &own) && editor.block_at(c.0, 1, c.1))
            .collect();
        let wall = |c: (i32, i32)| own(c) || outer.contains(&c);
        let fence = |c: (i32, i32)| g.at(c).is_some_and(|i| plot.line[i] == Line::Front);
        let front: Vec<(i32, i32)> = (0..g.len())
            .filter(|&i| plot.yard[i] && self.dressed(plot, i))
            .map(|i| g.cell(i))
            .filter(|c| !used.contains(c) && !outer.contains(c))
            .collect();
        let hash = |(x, z): (i32, i32)| coord_hash(x ^ salt, z);
        if has_strips(look) {
            // Bushes close along the front, also where it stands back beside a porch.
            let out = plot.frame.step_out();
            for i in (0..g.len()).filter(|&i| plot.yard[i]) {
                let c @ (x, z) = g.cell(i);
                let front = plot.frame.depth(c) < 5.0 && wall((x - out.0, z - out.1));
                if front && !used.contains(&c) && !outer.contains(&c) && hash(c) % 100 < 62 {
                    bush(editor, c, self.roll >> 20, 1);
                    used.insert(c);
                }
            }
        }
        match self.ground {
            Some("trees") => {
                let mut stand: Vec<(i32, i32)> = Vec::new();
                for &c in &front {
                    // A crown's width off walls, streets and the next tree.
                    let room = clear_of_walls(site, c, 3);
                    let apart = stand
                        .iter()
                        .all(|s| (s.0 - c.0).abs().max((s.1 - c.1).abs()) >= 5);
                    if stand.len() < 3 && room && apart && hash(c) % 100 < 12 {
                        stand.push(c);
                    }
                }
                for &c in &stand {
                    grow_tree(editor, c, None);
                    used.insert(c);
                }
            }
            Some("vegetables") => {
                for &c in &front {
                    if !by(c, &wall) {
                        let along = plot.frame.across(c).floor() as i32;
                        beds.patch(editor, c, along, plot.frame.depth(c).floor() as i32);
                    }
                }
            }
            Some("paved" | "gravel") => {
                for &c @ (x, z) in &front {
                    if by(c, &wall) && hash(c) % 100 < pot_share(look) {
                        editor.set_block(pot(hash(c) >> 9), x, 1, z, None, None);
                    }
                }
            }
            Some(word @ ("flowers" | "lawn")) => {
                for &c @ (x, z) in &front {
                    let bed = by(c, &wall) || by(c, &fence) || self.bed;
                    let flowers = word == "flowers" && bed;
                    if flowers && hash(c) % 100 < 65 {
                        // Nothing tall under a window.
                        if by(c, &wall) || !clear_of_walls(site, c, 2) {
                            place_low_flower(editor, x, z);
                        } else {
                            place_bed_flower(editor, x, z);
                        }
                    } else if (by(c, &wall) || by(c, &fence)) && (x + z).rem_euclid(5) == 0 {
                        bush(editor, c, self.roll >> 20, 1);
                    }
                }
            }
            _ => {}
        }
    }

    /// Sets one thing of the yard where it finds level room.
    fn set_item(
        &self,
        editor: &mut WorldEditor,
        plot: &Plot,
        beds: &Beds,
        item: &str,
        used: &mut FnvHashSet<(i32, i32)>,
        drive: Option<&Drive>,
    ) {
        // Along x and along z, and whether it stands at the house or away from it.
        let (w, d, at_house) = match item {
            "car" => {
                // Cars of blocks stand in marked stalls only; a drive holds a model or nothing.
                let room = drive.filter(|d| d.cells.len() >= 18 && editor.parked_car_models());
                if let Some((drive, (x, z))) = room.and_then(|d| Some((d, d.car?))) {
                    let yaw = if drive.inward.0 == 0 { 0.0 } else { 90.0 };
                    crate::structures::car::maybe_park_car_facing(editor, x, z, yaw);
                }
                return;
            }
            "bench" => (2, 1, true),
            "woodpile" => (3, 1, true),
            "laundry" => (5, 1, false),
            "kitchen_garden" => (4, 6, false),
            "animal_shed" => (4, 3, false),
            "haystack" => (3, 3, false),
            "water_tank" => (2, 2, true),
            "pergola" => (5, 3, true),
            "well" => (3, 3, false),
            "oven" => (2, 1, false),
            "greenhouse" => (9, 4, false),
            "chicken_run" => (5, 4, false),
            "pool" => (8, 5, true),
            "table" => (3, 3, true),
            "barbecue" => (1, 1, true),
            "trampoline" => (4, 4, false),
            "compost" => (2, 1, false),
            "crates" => (2, 2, true),
            "bins" => (2, 1, true),
            "shade_roof" => (4, 3, true),
            "water_jars" => (3, 1, true),
            "pots" => (3, 1, true),
            "fountain" => (3, 3, true),
            "ger" => (7, 7, false),
            "pond" => (7, 6, false),
            "spirit_house" => (1, 1, false),
            _ => return,
        };
        // Work and stores belong beside or behind the house, not between it and the street.
        let behind = !matches!(item, "bench" | "pergola" | "ger" | "spirit_house");
        let Some(spot) = plot.room_for(editor, (w, d), at_house, behind, used) else {
            return;
        };
        used.extend(spot.cells());
        let pick = (self.roll >> 24) as usize;
        let put = |editor: &mut WorldEditor, block: Block, u: i32, v: i32, y: i32| {
            let (x, z) = spot.cell(u, v);
            editor.set_block(block, x, y, z, None, None);
        };
        let axis = if spot.turned { "z" } else { "x" };
        let knit_all = |editor: &mut WorldEditor, rows: std::ops::RangeInclusive<i32>| {
            for (x, z) in spot.cells() {
                let ground = editor.get_absolute_y(x, 0, z);
                rows.clone().for_each(|y| knit(editor, x, ground + y, z));
            }
        };
        match item {
            "bench" => {
                // Its back to the house.
                let (x, z) = spot.cell(0, 0);
                let back = SIDES
                    .iter()
                    .find(|d| {
                        plot.g
                            .at((x + d.0, z + d.1))
                            .is_some_and(|i| plot.house[i] < sq(0.6))
                    })
                    .copied()
                    .unwrap_or((0, 1));
                let facing = stair_facing(facing_for_normal(back.0, back.1));
                for (x, z) in spot.cells() {
                    let seat =
                        create_stair_with_properties(SPRUCE_STAIRS, facing, StairShape::Straight);
                    let y = editor.get_absolute_y(x, 1, z);
                    editor.set_block_with_properties_absolute(seat, x, y, z, None, None);
                }
            }
            "woodpile" => {
                for (n, (x, z)) in spot.cells().into_iter().enumerate() {
                    let across = if spot.turned { "x" } else { "z" };
                    let log = cached_prop_block(SPRUCE_LOG, &[("axis", across)]);
                    let y = editor.get_absolute_y(x, 1, z);
                    for dy in 0..if n == 2 { 1 } else { 2 } {
                        let log = log.clone();
                        editor.set_block_with_properties_absolute(log, x, y + dy, z, None, None);
                    }
                }
            }
            "laundry" => {
                let line = if axis == "x" { CHAIN_X } else { CHAIN_Z };
                for u in 0..5 {
                    if u % 4 == 0 {
                        put(editor, SPRUCE_FENCE, u, 0, 1);
                        put(editor, SPRUCE_FENCE, u, 0, 2);
                    } else {
                        put(editor, line, u, 0, 2);
                    }
                }
            }
            "kitchen_garden" => {
                for u in 0..4 {
                    for v in 0..6 {
                        beds.patch(editor, spot.cell(u, v), v, u);
                    }
                }
            }
            "haystack" => {
                for u in 0..3 {
                    for v in 0..3 {
                        put(editor, HAY_BALE, u, v, 1);
                        if u == 1 || v == 1 {
                            put(editor, HAY_BALE, u, v, 2);
                        }
                    }
                }
                put(editor, HAY_BALE, 1, 1, 3);
            }
            "water_tank" => {
                let tank = [BLACK_CONCRETE, BLUE_CONCRETE][(self.roll >> 30) as usize % 2];
                for (u, v) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    put(editor, SMOOTH_STONE, u, v, 1);
                    put(editor, tank, u, v, 2);
                    put(editor, tank, u, v, 3);
                }
            }
            "pergola" => {
                for (u, v) in [(0, 0), (2, 0), (4, 0), (0, 2), (2, 2), (4, 2)] {
                    (1..=2).for_each(|y| put(editor, SPRUCE_FENCE, u, v, y));
                }
                for (x, z) in spot.cells() {
                    if coord_hash(x, z) % 100 < 85 {
                        editor.set_block(OAK_LEAVES, x, 3, z, None, None);
                    }
                }
            }
            "well" => {
                for u in 0..3 {
                    for v in 0..3 {
                        let block = if (u, v) == (1, 1) {
                            WATER_CAULDRON
                        } else {
                            COBBLESTONE
                        };
                        put(editor, block, u, v, 1);
                    }
                }
                for u in [0, 2] {
                    (2..=3).for_each(|y| put(editor, SPRUCE_FENCE, u, 1, y));
                }
                (0..3).for_each(|u| put(editor, SPRUCE_SLAB, u, 1, 4));
            }
            "greenhouse" => {
                for u in 0..9 {
                    for v in 0..4 {
                        let (rim, end) = (v == 0 || v == 3, u == 0 || u == 8);
                        // One goes in at the end.
                        if rim || (end && (u, v) != (0, 1)) {
                            put(editor, WHITE_STAINED_GLASS, u, v, 1);
                        }
                        if !rim {
                            put(editor, WHITE_STAINED_GLASS, u, v, 3);
                            if u == 8 || (u, v) == (0, 2) {
                                put(editor, WHITE_STAINED_GLASS, u, v, 2);
                            }
                        } else {
                            put(editor, WHITE_STAINED_GLASS, u, v, 2);
                        }
                        if v == 2 && !end {
                            beds.patch(editor, spot.cell(u, v), u, 1);
                        }
                    }
                }
            }
            "chicken_run" => {
                for u in 0..5 {
                    for v in 0..4 {
                        let (x, z) = spot.cell(u, v);
                        editor.set_block(COARSE_DIRT, x, 0, z, Some(&[GRASS_BLOCK]), None);
                        // The coop in one corner, the rest under the sky.
                        if u < 2 && v < 2 {
                            put(editor, SPRUCE_PLANKS, u, v, 1);
                            put(editor, SPRUCE_SLAB, u, v, 2);
                        } else if u == 0 || u == 4 || v == 0 || v == 3 {
                            put(editor, SPRUCE_FENCE, u, v, 1);
                        }
                    }
                }
            }
            "pool" => {
                for u in 0..8 {
                    for v in 0..5 {
                        let (x, z) = spot.cell(u, v);
                        let rim = u == 0 || u == 7 || v == 0 || v == 4;
                        let top = if rim { SMOOTH_STONE } else { WATER };
                        if !rim {
                            editor.set_block(LIGHT_BLUE_CONCRETE, x, -1, z, None, Some(&[]));
                        }
                        editor.set_block(top, x, 0, z, None, Some(&[]));
                    }
                }
            }
            "ger" => {
                // A round felt tent, its door to the south, the stove's pipe through the crown.
                let (cx, cz) = spot.cell(3, 3);
                for (x, z) in spot.cells() {
                    let (dx, dz) = (x - cx, z - cz);
                    let far = dx * dx + dz * dz;
                    if far > 10 {
                        continue;
                    }
                    let wall = far > 5;
                    let mut set = |b: Block, y: i32| editor.set_block(b, x, y, z, None, None);
                    match (dx, dz) {
                        (0, 3) => {}
                        (0, 0) => set(FURNACE, 1),
                        _ if wall => (1..=2).for_each(|y| set(WHITE_WOOL, y)),
                        _ => set(RED_CARPET, 1),
                    }
                    match far {
                        0 => (2..=5).for_each(|y| set(ANDESITE_WALL, y)),
                        1..=2 => set(WHITE_WOOL, 4),
                        _ if wall => set(SMOOTH_QUARTZ_SLAB, 3),
                        _ => set(WHITE_WOOL, 3),
                    }
                }
                for (y, half) in [(1, "lower"), (2, "upper")] {
                    let door = cached_prop_block(
                        if y == 1 {
                            SPRUCE_DOOR_LOWER
                        } else {
                            SPRUCE_DOOR_UPPER
                        },
                        &[("facing", "north"), ("half", half), ("hinge", "left")],
                    );
                    let y = editor.get_absolute_y(cx, y, cz + 3);
                    editor.set_block_with_properties_absolute(door, cx, y, cz + 3, None, None);
                }
            }
            "pond" => {
                for u in 0..7 {
                    for v in 0..6 {
                        // Round, with a rim of its own ground all about.
                        let (a, b) = (f64::from(u) - 3.0, f64::from(v) - 2.5);
                        if a * a / 7.0 + b * b / 4.6 > 1.0 {
                            continue;
                        }
                        let (x, z) = spot.cell(u, v);
                        editor.set_block(MUD, x, -1, z, None, Some(&[]));
                        editor.set_block(WATER, x, 0, z, None, Some(&[]));
                        if coord_hash(x ^ 0x11FA, z) % 100 < 18 {
                            put(editor, LILY_PAD, u, v, 1);
                        }
                    }
                }
            }
            "spirit_house" => {
                put(editor, ANDESITE_WALL, 0, 0, 1);
                put(editor, SMOOTH_QUARTZ, 0, 0, 2);
                put(editor, BRICK_SLAB, 0, 0, 3);
            }
            "table" => {
                put(editor, SPRUCE_FENCE, 1, 1, 1);
                put(editor, SPRUCE_SLAB, 1, 1, 2);
                for (u, v) in [(0, 1), (2, 1)] {
                    put(editor, SPRUCE_SLAB, u, v, 1);
                }
            }
            "barbecue" => put(editor, FURNACE, 0, 0, 1),
            "trampoline" => {
                for u in 0..4 {
                    for v in 0..4 {
                        let rim = u == 0 || u == 3 || v == 0 || v == 3;
                        put(
                            editor,
                            // Blue would read as a pool from the air.
                            if rim { GREEN_CARPET } else { LIGHT_GRAY_CARPET },
                            u,
                            v,
                            1,
                        );
                    }
                }
            }
            "compost" => (0..2).for_each(|u| put(editor, COMPOSTER, u, 0, 1)),
            "crates" => {
                for (u, v, y) in [(0, 0, 1), (1, 0, 1), (0, 1, 1), (0, 0, 2)] {
                    put(editor, BARREL, u, v, y);
                }
            }
            "bins" => {
                let bin = [GREEN_CONCRETE, BLUE_CONCRETE, BLACK_CONCRETE][pick % 3];
                (0..2).for_each(|u| put(editor, bin, u, 0, 1));
            }
            "shade_roof" => {
                for u in 0..4 {
                    for v in 0..3 {
                        if (u == 0 || u == 3) && v != 1 {
                            (1..=2).for_each(|y| put(editor, SPRUCE_FENCE, u, v, y));
                        }
                        put(editor, SPRUCE_SLAB, u, v, 3);
                    }
                }
            }
            "water_jars" => (0..3).for_each(|u| put(editor, DECORATED_POT, u, 0, 1)),
            "pots" => {
                for (u, pot) in [POTTED_RED_TULIP, POTTED_ALLIUM, POTTED_DANDELION]
                    .into_iter()
                    .enumerate()
                {
                    put(editor, pot, u as i32, 0, 1);
                }
            }
            "fountain" => {
                for u in 0..3 {
                    for v in 0..3 {
                        let middle = (u, v) == (1, 1);
                        put(
                            editor,
                            if middle {
                                WATER_CAULDRON
                            } else {
                                STONE_BRICK_SLAB
                            },
                            u,
                            v,
                            1,
                        );
                    }
                }
            }
            "oven" => {
                for u in 0..2 {
                    put(editor, BRICK, u, 0, 1);
                }
                put(editor, FURNACE, 0, 0, 2);
                put(editor, BRICK, 1, 0, 2);
                put(editor, BRICK_SLAB, 0, 0, 3);
            }
            "animal_shed" => {
                // Closed at the back and the ends, a low fence before the open side.
                for u in 0..4 {
                    for v in 0..3 {
                        let corner = (u == 0 || u == 3) && v != 1;
                        for y in 1..=2 {
                            let block = match (u, v) {
                                _ if corner => SPRUCE_LOG,
                                (_, 0) if y == 1 => SPRUCE_FENCE,
                                (0 | 3, _) | (_, 2) => SPRUCE_PLANKS,
                                (1, 1) if y == 1 => HAY_BALE,
                                _ => continue,
                            };
                            put(editor, block, u, v, y);
                        }
                        put(editor, DARK_OAK_SLAB, u, v, 3);
                    }
                }
            }
            _ => {}
        }
        if matches!(
            item,
            "laundry" | "pergola" | "well" | "animal_shed" | "chicken_run" | "shade_roof" | "table"
        ) {
            knit_all(editor, 1..=3);
        }
    }
}

fn stair_facing(name: &str) -> StairFacing {
    match name {
        "north" => StairFacing::North,
        "south" => StairFacing::South,
        "east" => StairFacing::East,
        _ => StairFacing::West,
    }
}

/// What stands on the lines to the neighbours. One of the two houses settles it for both, so it
/// is the same whichever is built first and in whichever piece of a job.
struct Borders<'a> {
    plot: Option<plots::Plot<'a>>,
    scale: f64,
    known: std::cell::RefCell<FnvHashMap<u32, Option<Fence>>>,
}

impl Borders<'_> {
    fn fence(&self, with: u32) -> Option<Fence> {
        let plot = self.plot?;
        if let Some(known) = self.known.borrow().get(&with) {
            return known.clone();
        }
        let (look, id, (x, z), back) = plot.border(with);
        // Neighbours lean to one kind: more than half of a street's borders share a draw.
        let of_street = coord_hash(id as i32, (id >> 32) as i32) % 100 < 60;
        let street = district_seed(x as i32, z as i32, self.scale) ^ 0x51DE_0000_0000_0001;
        let look = look.reseeded(if of_street { street } else { id });
        let one = |kind: Field, height: Field| {
            let block = look.block(kind)?;
            let high = look.between(height);
            Some((block, high.unwrap_or_else(|| usual_height(block))))
        };
        let side = || one(Field::YardSideFence, Field::YardSideHeight);
        let front = || one(Field::YardFence, Field::YardFenceHeight);
        let fence = back
            .then(|| one(Field::YardBackFence, Field::YardBackHeight))
            .flatten()
            .or_else(side)
            .or_else(front)
            .filter(|f| f.0 != AIR)
            .map(|(block, high)| {
                let own = coord_hash(look.seed as i32, 0x0CA1) as u32;
                Fence::of(calm(block, own), high, STONE_BRICKS, 99)
            });
        self.known.borrow_mut().insert(with, fence.clone());
        fence
    }
}

/// Whether a fence has a pier at `c`: every fourth cell. Where the line goes in steps, `x + z`
/// would put one on every other cell.
fn is_pier((x, z): (i32, i32), on: &dyn Fn((i32, i32)) -> bool) -> bool {
    let across = on((x + 1, z)) || on((x - 1, z));
    if across && (on((x, z + 1)) || on((x, z - 1))) {
        x.rem_euclid(BAY / 2) == 0 && on((x, z + 1))
    } else {
        (x + z).rem_euclid(BAY) == 0
    }
}

/// Joins a fence, wall or railing to what stands beside it. A wall under another reaches up to
/// it, or a slit would show between the two.
fn knit(editor: &mut WorldEditor, x: i32, y: i32, z: i32) {
    let Some(block) = editor.get_block_absolute(x, y, z) else {
        return;
    };
    if !is_connectable(block) {
        return;
    }
    let sides = [(0, -1), (0, 1), (1, 0), (-1, 0)].map(|(dx, dz)| {
        editor
            .get_block_absolute(x + dx, y, z + dz)
            .is_some_and(|b| joins(block, b) || whole_block(b))
    });
    let state = if block.name().ends_with("_wall") {
        let under = editor
            .get_block_absolute(x, y + 1, z)
            .is_some_and(|b| b == block);
        let side = |on: bool| match (on, under) {
            (false, _) => "none",
            (true, true) => "tall",
            (true, false) => "low",
        };
        let [n, s, e, w] = sides;
        let straight = (n && s && !e && !w) || (e && w && !n && !s);
        cached_prop_block(
            block,
            &[
                ("north", side(n)),
                ("south", side(s)),
                ("east", side(e)),
                ("west", side(w)),
                ("up", if straight { "false" } else { "true" }),
                ("waterlogged", "false"),
            ],
        )
    } else {
        joined(block, sides)
    };
    editor.set_block_with_properties_absolute(state, x, y, z, Some(&[block]), None);
}

/// A drive in from the street: the cells of its gate and of its paving, row by row.
struct Drive {
    gate: Vec<(i32, i32)>,
    cells: Vec<(i32, i32)>,
    inward: (i32, i32),
    /// Where a car stands.
    car: Option<(i32, i32)>,
}

/// The ditch that runs before the street fences of a village: its floor, the bridge at each gate,
/// and whether benches stand there. From the yard studies: the wide green streets of southern
/// Romania, the Banat, Vojvodina and Slavonia, and the watered ones of Central Asia.
fn ditch(look: &Regional) -> Option<(Block, Block, bool)> {
    if look.place != Place::Village {
        return None;
    }
    match style::style_name(look.style) {
        "ro-south" | "ro-oltenia" | "ro-banat" | "rs-vojvodina" | "hr-pannonian" => {
            Some((GRASS_BLOCK, SMOOTH_STONE, true))
        }
        "kg-north" | "uz-oases" | "tj-pamir" => Some((COARSE_DIRT, SPRUCE_PLANKS, false)),
        _ => None,
    }
}

/// Whether streets here have a strip of grass between the road and the walk, and houses bushes
/// close along the front.
pub(super) fn has_strips(look: &Regional) -> bool {
    look.place == Place::Suburb && matches!(country(look), "us" | "ca")
}

/// The trodden earth at a cell of a worn edge, in runs of two to six blocks. `share` tells for a
/// cell of the edge how much of it is bare, 0 beside it.
pub(super) fn worn_top(x: i32, z: i32, share: impl Fn(i32, i32) -> f64) -> Option<Block> {
    // A blade of grass at least every seventh block, counted the way the edge runs here.
    let cut = |x: i32, z: i32| {
        let near = (-3..=3).flat_map(|a: i32| (-3..=3).map(move |b: i32| (a, b)));
        let on = near.filter(|&(a, b)| share(x + a, z + b) > 0.0);
        let (east, south) = on.fold((0, 0), |s, (a, b)| (s.0 + a.abs(), s.1 + b.abs()));
        let along = if east >= south { x } else { z };
        let second = 5 + (coord_hash(along.div_euclid(12), 0x0DD5) % 3) as i32;
        [0, second].contains(&along.rem_euclid(12))
    };
    let bare = |x, z| {
        let share = share(x, z);
        share > 0.0 && crate::ground_generation::ground_noise(x, z, 3, 0x0DD5) < share && !cut(x, z)
    };
    let mut near = (0..9).map(|k| (x + k % 3 - 1, z + k / 3 - 1));
    let run = bare(x, z) && near.any(|(a, b)| (a, b) != (x, z) && bare(a, b));
    run.then(|| {
        if coord_hash(x ^ 0x57A1, z) % 100 < 65 {
            COARSE_DIRT
        } else {
            DIRT_PATH
        }
    })
}

/// How much of the grass beside a path is trodden bare, in percent of the most.
fn worn_edges(look: &Regional) -> i32 {
    match (country(look), look.place) {
        ("de" | "nl" | "jp" | "ch" | "at" | "lu" | "dk" | "li" | "sg", _) => 8,
        ("us" | "ca", _) => 100,
        (_, Place::Village | Place::Informal) => 100,
        ("gb" | "be" | "se" | "no" | "fi" | "kr", _) => 35,
        _ => 65,
    }
}

/// A rectangle of a yard, its long side along x unless turned.
struct Spot {
    at: (i32, i32),
    size: (i32, i32),
    turned: bool,
}

impl Spot {
    fn cell(&self, u: i32, v: i32) -> (i32, i32) {
        if self.turned {
            (self.at.0 + v, self.at.1 + u)
        } else {
            (self.at.0 + u, self.at.1 + v)
        }
    }

    fn cells(&self) -> Vec<(i32, i32)> {
        (0..self.size.1)
            .flat_map(|v| (0..self.size.0).map(move |u| (u, v)))
            .map(|(u, v)| self.cell(u, v))
            .collect()
    }
}

impl Plot {
    /// Opens the front three wide where a car gets in deepest, clear of the gate: past the front
    /// of the house, or before it in a paved court.
    fn take_drive(&mut self, court: bool) -> Option<Drive> {
        let g = self.g;
        let mut best: Option<(i32, usize, Drive)> = None;
        for i in 0..g.len() {
            let (x, z) = g.cell(i);
            for along in [(1, 0), (0, 1)] {
                let run = |t: i32| (x + along.0 * t, z + along.1 * t);
                let whole = (-2..=2).all(|t| {
                    g.at(run(t)).is_some_and(|k| self.line[k] == Line::Front)
                        && !self.path.contains(&run(t))
                });
                if !whole {
                    continue;
                }
                for inward in [(along.1, along.0), (-along.1, -along.0)] {
                    let row = |d: i32| {
                        [-1, 0, 1].map(|t| {
                            let c = run(t);
                            (c.0 + inward.0 * d, c.1 + inward.1 * d)
                        })
                    };
                    let free = |c: &(i32, i32)| {
                        g.at(*c).is_some_and(|k| self.yard[k]) && !self.path.contains(c)
                    };
                    let deep = (1..=16).take_while(|&d| row(d).iter().all(free)).count() as i32;
                    let past = || {
                        let shut = |c: (i32, i32)| {
                            let on = |d: i32| g.at((c.0 + inward.0 * d, c.1 + inward.1 * d));
                            (1..=2).any(|d| on(d).is_some_and(|k| self.house[k] < sq(0.6)))
                        };
                        self.frame.depth(row(deep)[1]) >= 2.0 && !row(deep).into_iter().any(shut)
                    };
                    if deep >= 5 && best.as_ref().is_none_or(|b| deep > b.0) && (court || past()) {
                        let cells: Vec<_> = (0..=deep).flat_map(row).collect();
                        let drive = Drive {
                            gate: vec![run(-1), run(0), run(1)],
                            car: Some(cells[cells.len() - 8]),
                            cells,
                            inward,
                        };
                        best = Some((deep, i, drive));
                    }
                }
            }
        }
        let (_, _, drive) = best?;
        for &c in &drive.gate {
            self.line[g.at(c)?] = Line::No;
        }
        Some(drive)
    }

    /// Whether the house's own wall stands within two blocks behind a cell, seen from the street.
    fn before_a_wall(&self, (x, z): (i32, i32)) -> bool {
        let out = self.frame.step_out();
        let behind = |d: i32| self.g.at((x - out.0 * d, z - out.1 * d));
        (1..=2).any(|d| behind(d).is_some_and(|k| self.house[k] < sq(0.6)))
    }

    /// The ditch in the row before the fence, and its bridges round the cells of `over`. The row
    /// by the road stays free to walk on.
    #[allow(clippy::type_complexity)]
    fn ditch(
        &self,
        over: &FnvHashSet<(i32, i32)>,
        road: &dyn Fn((i32, i32)) -> bool,
        free: &dyn Fn((i32, i32)) -> bool,
    ) -> (Vec<(i32, i32)>, Vec<(i32, i32)>) {
        let g = self.g;
        let row: Vec<bool> = (0..g.len())
            .map(|i| {
                self.strip[i]
                    && self.house[i] >= sq(3.0)
                    && !g.around(i).any(|n| self.road[n] || road(g.cell(n)))
                    && free(g.cell(i))
            })
            .collect();
        let led = |i: usize| {
            let (x, z) = g.cell(i);
            (-1..=1).any(|a| (-1..=1).any(|b| over.contains(&(x + a, z + b))))
        };
        let open: Vec<bool> = (0..g.len()).map(|i| row[i] && !led(i)).collect();
        // No pit of one or two blocks.
        let next = |i: usize| g.around(i).filter(|&n| open[n]);
        let long = |i: usize| next(i).count() >= 2 || next(i).any(|n| next(n).count() >= 2);
        let cells = |of: &dyn Fn(usize) -> bool| {
            let all = (0..g.len()).filter(|&i| of(i));
            all.map(|i| g.cell(i)).collect()
        };
        (
            cells(&|i| open[i] && long(i)),
            cells(&|i| row[i] && !open[i]),
        )
    }

    /// Leads a drive on over the strip of grass and the walk to the road.
    fn over_the_walk(
        &self,
        drive: &mut Drive,
        road: &dyn Fn(i32, i32) -> bool,
        shut: &dyn Fn(i32, i32) -> bool,
    ) {
        let laid: FnvHashSet<(i32, i32)> = drive.cells.iter().copied().collect();
        let out = self.frame.step_out();
        for &(x, z) in &laid {
            let on = |d: i32| (x + out.0 * d, z + out.1 * d);
            if laid.contains(&on(1)) {
                continue;
            }
            let end = (1..=5).find(|&d| road(on(d).0, on(d).1));
            let Some(end) = end.filter(|&e| (1..e).all(|d| !shut(on(d).0, on(d).1))) else {
                continue;
            };
            drive.cells.extend((1..end).map(on));
        }
    }

    /// A drive over an open front, square to the house: along its side, or in a paved court up to
    /// its front.
    fn open_drive(&self, beside: bool, court: bool) -> Option<Drive> {
        const WIDE: f64 = 3.0;
        let g = self.g;
        let (u0, u1) = self.frame.u;
        let to_street = f64::from(self.wall).sqrt() / 10.0;
        if to_street < 4.5 {
            return None;
        }
        let long = (self.frame.v.1 - self.frame.v.0).min(9.0);
        // Depth, place across, and whether a drive can lie there; `None` past the plot's end.
        let near: Vec<(f64, f64, (i32, i32), bool)> = (0..g.len())
            .filter_map(|i| {
                let c = g.cell(i);
                let (deep, across) = (self.frame.depth(c), self.frame.across(c));
                let by = (-to_street - 2.0..long).contains(&deep)
                    && (u0 - 2.0 - WIDE..u1 + 2.0 + WIDE).contains(&across);
                let free = (self.yard[i] || self.strip[i]) && !self.path.contains(&c);
                // The pavement and the street's rim may come sooner than reckoned.
                let rim = !(self.yard[i] || self.strip[i]) && deep < 2.0 - to_street;
                (by && !rim).then_some((deep, across, c, free))
            })
            .collect();
        let along = |from: f64, wide: f64, end: f64| -> Option<Drive> {
            let lane = || {
                near.iter()
                    .filter(|c| c.0 < end && (from..from + wide).contains(&c.1))
            };
            if lane().any(|c| !c.3) || lane().count() < (4.6 * wide) as usize {
                return None;
            }
            if !court && lane().any(|c| self.before_a_wall(c.2)) {
                return None;
            }
            let at = (from + wide / 2.0, end - 3.5);
            let off = |c: &&(f64, f64, (i32, i32), bool)| (c.1 - at.0).abs() + (c.0 - at.1).abs();
            let car = lane().min_by(|a, b| off(a).total_cmp(&off(b)))?.2;
            let (x, z) = self.frame.out;
            Some(Drive {
                gate: Vec::new(),
                cells: lane().map(|c| c.2).collect(),
                inward: if x.abs() > z.abs() { (1, 0) } else { (0, 1) },
                car: Some(car),
            })
        };
        // Where a fence shuts the side yard it ends at the house's front, and between close
        // houses it is as wide as a car.
        let sides = || {
            [WIDE, WIDE - 1.0].into_iter().find_map(|wide| {
                [long, 4.0, 1.0].into_iter().find_map(|end| {
                    let ends = |gap: f64| [(u1 + gap, wide, end), (u0 - gap - wide, wide, end)];
                    let mut lanes = [1.0, 0.0].into_iter().flat_map(ends);
                    lanes.find_map(|(a, w, e)| along(a, w, e))
                })
            })
        };
        let front = || {
            let mut lanes = [u1 - WIDE, u0].into_iter().filter(|_| court);
            lanes.find_map(|a| along(a, WIDE, 0.0))
        };
        if beside {
            sides().or_else(front)
        } else {
            front().or_else(sides)
        }
    }

    /// Level free ground for something `size` blocks large, nearest to the house or farthest
    /// from the street.
    fn room_for(
        &self,
        editor: &WorldEditor,
        size: (i32, i32),
        at_house: bool,
        behind: bool,
        used: &FnvHashSet<(i32, i32)>,
    ) -> Option<Spot> {
        let mut best: Option<(i32, Spot)> = None;
        for i in 0..self.g.len() {
            if !self.yard[i] {
                continue;
            }
            for turned in [false, true] {
                let spot = Spot {
                    at: self.g.cell(i),
                    size,
                    turned,
                };
                let cells = spot.cells();
                let score: Option<i32> = cells.iter().try_fold(0, |sum, &c| {
                    let k = self.g.at(c).filter(|&k| self.yard[k])?;
                    if used.contains(&c)
                        || (behind && self.street[k] < self.wall)
                        // A way round the house stays, past its outer wall.
                        || (!at_house && self.house[k] < sq(2.8))
                    {
                        return None;
                    }
                    Some(
                        sum + if at_house {
                            self.house[k]
                        } else {
                            -self.street[k].min(sq(60.0))
                        },
                    )
                });
                let Some(score) = score else { continue };
                if best.as_ref().is_some_and(|b| b.0 <= score) {
                    continue;
                }
                let level = editor.get_absolute_y(spot.at.0, 0, spot.at.1);
                // Nothing of the house stands there: a stair, a pier, a pipe.
                let free = |&(x, z): &(i32, i32)| {
                    editor.get_absolute_y(x, 0, z) == level
                        && editor
                            .get_block_absolute(x, level + 1, z)
                            .is_none_or(entrances::soft)
                };
                if cells.iter().all(free) {
                    best = Some((score, spot));
                }
            }
        }
        best.map(|b| b.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::element_processing::building_test_support::{
        bitmap_with_rect, rect_way, test_editor,
    };

    const SIZE: i32 = 140;

    thread_local! {
        /// The front ground and the thing every yard of a test gets, in place of the kit's.
        pub(super) static KIND: std::cell::Cell<Option<(&'static str, &'static str)>> =
            const { std::cell::Cell::new(None) };
    }

    thread_local! {
        /// The middle of the street of a test town.
        static LINE: std::cell::Cell<[(i32, i32); 2]> =
            const { std::cell::Cell::new([(0, 43), (SIZE - 1, 43)]) };
    }

    fn bbox() -> XZBBox {
        XZBBox::rect_from_xz_lengths(f64::from(SIZE), f64::from(SIZE)).unwrap()
    }

    fn nodes(corners: &[(i32, i32)]) -> Vec<ProcessedNode> {
        corners
            .iter()
            .chain(corners.first())
            .enumerate()
            .map(|(i, &(x, z))| ProcessedNode {
                id: i as u64 + 1,
                tags: Default::default(),
                x,
                z,
            })
            .collect()
    }

    #[test]
    fn the_nearest_source_is_found() {
        let g = Grid {
            x0: -9,
            z0: 4,
            w: 23,
            h: 17,
        };
        for (n, shift) in [(3, (3, 1)), (40, (0, 0)), (0, (3, 1)), (391, (3, 1))] {
            let set: Vec<bool> = (0..g.len()).map(|i| i * 7919 % 391 < n).collect();
            let far = nearest(&g, &set, shift);
            for (i, &d) in far.iter().enumerate() {
                let (x, z) = g.cell(i);
                let of = |(sx, sz): (i32, i32)| {
                    let column = |t: i32| (10 * t + shift.1).pow(2);
                    column(z - sz) + (10 * (x - sx) + shift.0).pow(2)
                };
                let all = (0..g.len()).filter(|&s| set[s]);
                let least = all.map(|s| of(g.cell(s))).min();
                assert_eq!(d, least.unwrap_or(FAR), "cell {i} of {n}");
            }
        }
        let wide = |i: usize| {
            let (x, z) = g.cell(i);
            let ring = (-1..=1).flat_map(move |dz| (-1..=1).map(move |dx| (dx, dz)));
            ring.filter(|&d| d != (0, 0))
                .filter_map(move |d| g.at((x + d.0, z + d.1)))
        };
        assert!((0..g.len()).all(|i| g.around(i).eq(wide(i))));
    }

    /// A street, houses beside it and what else the map holds.
    #[allow(clippy::type_complexity)]
    struct Town {
        streets: CoordinateBitmap,
        footprints: CoordinateBitmap,
        map: YardLand,
        houses: Vec<(Vec<ProcessedNode>, FnvHashSet<(i32, i32)>)>,
        /// Grass between the road and the walk, as in North America.
        strip: bool,
    }

    impl Town {
        fn new(
            streets: CoordinateBitmap,
            corners: &[[(i32, i32); 4]],
            mut mapped: Vec<ProcessedElement>,
        ) -> Self {
            let way = |id, nodes, tag: (&str, &str)| {
                let house = (plots::tests::HOUSE.0, plots::tests::HOUSE.1);
                let tags = [tag, house].into_iter().take(1 + usize::from(id >= 500));
                ProcessedElement::Way(ProcessedWay {
                    id,
                    nodes,
                    tags: tags.map(|(k, v)| (k.into(), v.into())).collect(),
                })
            };
            for (i, c) in corners.iter().enumerate() {
                let here = |e: &ProcessedElement| match e {
                    ProcessedElement::Way(w) => (w.nodes[0].x, w.nodes[0].z) == c[0],
                    _ => false,
                };
                if !mapped.iter().any(here) {
                    mapped.push(way(500 + i as u64, nodes(c), ("building", "house")));
                }
            }
            let mut middle = nodes(&LINE.get());
            middle.pop();
            mapped.push(way(400, middle, ("highway", "residential")));
            let mut footprints = CoordinateBitmap::new(&bbox());
            let houses = corners
                .iter()
                .map(|c| {
                    let outline = nodes(c);
                    let ring: Vec<(i32, i32)> = outline.iter().map(|n| (n.x, n.z)).collect();
                    let mut cells: FnvHashSet<(i32, i32)> =
                        crate::floodfill::flood_fill_area(&ring, None)
                            .into_iter()
                            .collect();
                    for w in outline.windows(2) {
                        cells.extend(
                            bresenham_line(w[0].x, 0, w[0].z, w[1].x, 0, w[1].z)
                                .into_iter()
                                .map(|c| (c.0, c.2)),
                        );
                    }
                    cells.iter().for_each(|c| footprints.set(c.0, c.1));
                    (outline, cells)
                })
                .collect();
            Self {
                streets,
                footprints,
                map: YardLand::collect(&mapped, &bbox(), 1.0),
                houses,
                strip: false,
            }
        }

        #[allow(clippy::type_complexity)]
        fn lay_out(
            &self,
            house: usize,
            doors: &[((i32, i32), (i32, i32))],
            bed: bool,
        ) -> Option<Plot> {
            self.lay_out_with(house, doors, bed, true)
        }

        #[allow(clippy::type_complexity)]
        fn lay_out_with(
            &self,
            house: usize,
            doors: &[((i32, i32), (i32, i32))],
            bed: bool,
            front: bool,
        ) -> Option<Plot> {
            let (outline, own) = &self.houses[house];
            let none = CoordinateBitmap::new(&bbox());
            Plot::lay_out(
                &Land {
                    own,
                    outline,
                    doors: doors.to_vec(),
                    stair: false,
                    footprints: &self.footprints,
                    roads: &self.streets,
                    streets: &self.streets,
                    passages: &none,
                    map: &self.map,
                    plot: self.map.plots.of(500 + house as u64).filter(|_| !bed),
                    paved: &|_, _| false,
                    water: &|_, _| false,
                    steps: &|_, _| None,
                },
                if bed {
                    Reach { all: 3, front: 0 }
                } else {
                    Reach { all: 64, front: 20 }
                },
                Edges {
                    fence: true,
                    front,
                    bed,
                    gate: true,
                    sides: &|_| true,
                    strip: self.strip,
                },
            )
        }
    }

    fn cells(plot: &Plot, line: Line) -> FnvHashSet<(i32, i32)> {
        (0..plot.g.len())
            .filter(|&i| plot.line[i] == line)
            .map(|i| plot.g.cell(i))
            .collect()
    }

    /// Whether one walks from a door to the street without crossing the line or a wall.
    fn gets_out(town: &Town, plot: &Plot, ((x, z), n): ((i32, i32), (i32, i32))) -> bool {
        let mut seen = FnvHashSet::default();
        let mut walk = vec![(x + n.0, z + n.1)];
        while let Some(c) = walk.pop() {
            if town.streets.contains(c.0, c.1) {
                return true;
            }
            let shut = plot.g.at(c).is_none_or(|i| plot.line[i] != Line::No)
                || town.footprints.contains(c.0, c.1);
            if shut || !seen.insert(c) {
                continue;
            }
            walk.extend(SIDES.iter().map(|d| (c.0 + d.0, c.1 + d.1)));
        }
        false
    }

    /// Every ground and every thing of a yard, a courtyard and an outer stair, near the origin and
    /// in the far corners of the map: casts and products there must not overflow.
    #[test]
    fn every_yard_kind_stands_anywhere_on_the_map() {
        use crate::element_processing::buildings::regional::{courts, entrances};
        const GROUNDS: [&str; 8] = [
            "vegetables",
            "paved",
            "gravel",
            "swept_earth",
            "lawn",
            "flowers",
            "trees",
            "none",
        ];
        const THINGS: [&str; 15] = [
            "car",
            "laundry",
            "kitchen_garden",
            "bench",
            "animal_shed",
            "woodpile",
            "water_tank",
            "pergola",
            "haystack",
            "well",
            "oven",
            "ger",
            "pond",
            "spirit_house",
            "none",
        ];
        for at in [(0, 0), (-16_000_003, -8_000_001), (16_000_001, 7_999_999)] {
            entrances::tests::AT.set(at);
            let built = |id: u64, ground, thing, size| {
                KIND.set(Some((ground, thing)));
                let b = courts::tests::house(940_000 + id, size, 0, true, true);
                KIND.set(None);
                let mut cells = Vec::new();
                for x in at.0..=at.0 + 70 {
                    for z in at.1..=at.1 + 70 {
                        cells.extend((9..16).map(|y| b.editor.get_block_absolute(x, y, z)));
                    }
                }
                cells
            };
            for (i, thing) in THINGS.into_iter().enumerate() {
                let ground = GROUNDS[i % 8];
                let stands = (0..3).any(|id| {
                    built(id, ground, thing, (10, 8)) != built(id, ground, "none", (10, 8))
                });
                // A car shows by its drive.
                // These yards are small: a tent finds room in some places alone.
                if thing != "ger" || at == (0, 0) {
                    assert_eq!(stands, thing != "none", "{thing} at {at:?}");
                }
                built(9, ground, thing, (26, 20));
            }
            let beds = |ground| -> Vec<usize> {
                let count = |id| {
                    let cells = built(id, ground, "none", (10, 8));
                    let bed = |b: &Block| *b == FARMLAND;
                    cells.into_iter().flatten().filter(bed).count()
                };
                (0..6).map(count).collect()
            };
            let (sown, lawn) = (beds("vegetables"), beds("lawn"));
            assert!(sown.iter().any(|n| *n > 10), "{sown:?} at {at:?}");
            assert_eq!(lawn, vec![0; 6]);
        }
        entrances::tests::AT.set((0, 0));
    }

    /// Needs the styles of the world: `ARNIS_REGIONAL_KITS=assets/regional/kits.bin`.
    #[test]
    #[ignore]
    fn real_kits_tell_dachas_from_allotments_by_the_country() {
        let marked = |at: (f64, f64)| {
            let way = rect_way(1, 0, 0, 90, 90, &[("landuse", "allotments")]);
            let mut land = [ProcessedElement::Way(way)];
            mark_dachas(&mut land, &|_, _| at);
            land[0].tags().contains_key(DACHAS)
        };
        assert!(marked((55.6, 38.54)) && marked((52.16, 104.09)));
        assert!(!marked((52.5, 13.3)) && !marked((51.5, -0.3)));
    }

    fn street() -> CoordinateBitmap {
        bitmap_with_rect(&bbox(), 0, 40, SIZE - 1, 46)
    }

    const A: [(i32, i32); 4] = [(40, 54), (50, 54), (50, 62), (40, 62)];
    const B: [(i32, i32); 4] = [(61, 54), (71, 54), (71, 62), (61, 62)];

    #[test]
    fn a_fence_runs_along_the_street_with_a_gate_before_the_door() {
        let town = Town::new(street(), &[A], vec![]);
        let door = ((45, 54), (0, -1));
        let plot = town.lay_out(0, &[door], false).unwrap();
        let front = cells(&plot, Line::Front);
        assert!(front.len() >= 14, "{front:?}");
        // The street ends at 46, a free block follows, then the fence.
        assert!(front.iter().all(|c| c.1 == 48), "{front:?}");
        assert_eq!(plot.gates, vec![((45, 48), Some((0, 1)))]);
        assert!(front.contains(&(44, 48)) && front.contains(&(46, 48)));
        assert!((48..=53).all(|z| plot.path.contains(&(45, z))));
        assert!(gets_out(&town, &plot, door));
        // The sides reach back past the house.
        assert!(cells(&plot, Line::Side).iter().any(|c| c.1 > 62));
    }

    #[test]
    fn neighbours_share_one_line() {
        let town = Town::new(street(), &[A, B], vec![]);
        let a = town.lay_out(0, &[((45, 54), (0, -1))], false).unwrap();
        let b = town.lay_out(1, &[((66, 54), (0, -1))], false).unwrap();
        let between = |p: &Plot| -> std::collections::BTreeSet<(i32, i32)> {
            cells(p, Line::Side)
                .into_iter()
                .filter(|c| (51..=60).contains(&c.0) && (49..=62).contains(&c.1))
                .collect()
        };
        assert!(between(&a).len() >= 10, "{:?}", between(&a));
        assert_eq!(between(&a), between(&b));
        let columns: FnvHashSet<i32> = between(&a).iter().map(|c| c.0).collect();
        assert_eq!(columns.len(), 1, "one line, not two");
    }

    #[test]
    fn nothing_stands_on_a_road_a_building_water_or_by_a_mapped_fence() {
        let way = |id, tags: &[(&str, &str)], at: &[(i32, i32)]| {
            let mut nodes = nodes(at);
            if tags[0].0 != "natural" {
                nodes.pop();
            }
            ProcessedElement::Way(ProcessedWay {
                id,
                nodes,
                tags: tags.iter().map(|&(k, v)| (k.into(), v.into())).collect(),
            })
        };
        let pond = way(
            1,
            &[("natural", "water")],
            &[(52, 49), (58, 49), (58, 70), (52, 70)],
        );
        let town = Town::new(street(), &[A, B], vec![pond]);
        let plot = town.lay_out(0, &[((45, 54), (0, -1))], false).unwrap();
        for i in (0..plot.g.len()).filter(|&i| plot.yard[i] || plot.line[i] != Line::No) {
            let (x, z) = plot.g.cell(i);
            assert!(!town.streets.contains(x, z) && !town.footprints.contains(x, z));
            assert!(
                !((52..=58).contains(&x) && (49..=70).contains(&z)),
                "{x} {z}"
            );
        }
        let fence = way(2, &[("barrier", "fence")], &[(20, 49), (90, 49)]);
        let town = Town::new(street(), &[A], vec![fence]);
        let plot = town.lay_out(0, &[((45, 54), (0, -1))], false).unwrap();
        assert!(cells(&plot, Line::Front).is_empty());
    }

    #[test]
    fn a_shed_has_no_yard_and_cuts_none() {
        let shed = ProcessedElement::Way(ProcessedWay {
            id: 9,
            nodes: nodes(&[(53, 55), (57, 55), (57, 60), (53, 60)]),
            tags: [("building".to_string(), "shed".to_string())]
                .into_iter()
                .collect(),
        });
        let corners = [(53, 55), (57, 55), (57, 60), (53, 60)];
        let bare = Town::new(street(), &[A, corners], vec![]);
        let known = Town::new(street(), &[A, corners], vec![shed]);
        let sides = |t: &Town| {
            let plot = t.lay_out(0, &[((45, 54), (0, -1))], false).unwrap();
            cells(&plot, Line::Side)
                .into_iter()
                .filter(|c| (51..=52).contains(&c.0) && c.1 <= 62)
                .count()
        };
        assert_eq!(sides(&known), 0);
        assert!(known.map.sheds.contains(55, 57) && !bare.map.sheds.contains(55, 57));
    }

    /// Houses turned to the grid on turned streets: every door leads out, whatever side it is on.
    #[test]
    fn every_door_leads_to_the_street() {
        let mut fenced = 0;
        for turn in 0..24 {
            let a = f64::from(turn) * 15f64.to_radians();
            let at = |u: f64, v: f64| {
                let c = f64::from(SIZE) / 2.0;
                (
                    (c + u * a.cos() - v * a.sin()).round() as i32,
                    (c + u * a.sin() + v * a.cos()).round() as i32,
                )
            };
            let mut streets = CoordinateBitmap::new(&bbox());
            for x in 0..SIZE {
                for z in 0..SIZE {
                    let (dx, dz) = (f64::from(x - SIZE / 2), f64::from(z - SIZE / 2));
                    if (-16.0..=-10.0).contains(&(dz * a.cos() - dx * a.sin())) {
                        streets.set(x, z);
                    }
                }
            }
            LINE.set([at(-60.0, -13.0), at(60.0, -13.0)]);
            let house = |u: f64| {
                [
                    at(u, -3.0),
                    at(u + 10.0, -3.0),
                    at(u + 10.0, 6.0),
                    at(u, 6.0),
                ]
            };
            let town = Town::new(streets, &[house(-5.0), house(11.0), house(-20.0)], vec![]);
            let own = &town.houses[0].1;
            for (u, v) in [(0.0, -3.0), (0.0, 6.0), (5.0, 1.0), (-5.0, 1.0)] {
                let near = at(u, v);
                // The nearest wall cell with open ground on one side.
                let door = own
                    .iter()
                    .flat_map(|&c| SIDES.map(|n| (c, n)))
                    .filter(|(c, n)| !town.footprints.contains(c.0 + n.0, c.1 + n.1))
                    .min_by_key(|(c, n)| ((c.0 - near.0).pow(2) + (c.1 - near.1).pow(2), *c, *n))
                    .unwrap();
                let plot = town.lay_out(0, &[door], false).unwrap();
                assert!(gets_out(&town, &plot, door), "turn {turn}, door {door:?}");
                assert_eq!(
                    loose_ends(&town, &plot),
                    vec![],
                    "turn {turn}, door {door:?}"
                );
                let open = town.lay_out_with(0, &[door], false, false).unwrap();
                assert!(gets_out(&town, &open, door), "turn {turn}, door {door:?}");
                assert_eq!(
                    loose_ends(&town, &open),
                    vec![],
                    "turn {turn}, door {door:?}"
                );
                fenced += usize::from(!plot.gates.is_empty());
            }
        }
        assert!(fenced > 60, "{fenced} of 96 with a gate");
    }

    /// The ends of the line that end nowhere: at no house, no other piece and no gate. The border
    /// of two gardens may, deep in them.
    fn loose_ends(town: &Town, plot: &Plot) -> Vec<(i32, i32)> {
        let gate = |c: (i32, i32)| plot.gates.iter().any(|g| g.0 == c);
        let line = |c: (i32, i32)| plot.g.at(c).is_some_and(|i| plot.line[i] != Line::No);
        (0..plot.g.len())
            .filter(|&i| {
                let deep = plot.line[i] == Line::Side && plot.house[i] > sq(6.0);
                plot.line[i] != Line::No && !deep
            })
            .map(|i| plot.g.cell(i))
            .filter(|&(x, z)| {
                let next = SIDES.iter().map(|d| (x + d.0, z + d.1));
                next.filter(|&c| line(c) || gate(c)).count() < 2
                    && !town.footprints.any_in(x - 1, z - 1, x + 1, z + 1)
            })
            .collect()
    }

    /// Yards and stairs together: a fence shuts no door that one reaches without it.
    #[test]
    fn stairs_and_fences_leave_every_door_a_way_to_the_street() {
        use super::super::entrances::tests::{built_on, Case, KINDS};
        let (mut raised, mut fenced, mut shut) = (0, 0, Vec::new());
        let mut id = 810_001;
        for kind in KINDS {
            for drop in 0..=2 {
                for (yard, size) in [(3, (9, 8)), (6, (16, 10)), (9, (12, 9))] {
                    id += 7;
                    let case = Case {
                        id,
                        kind,
                        drop,
                        yard,
                        size,
                        building: "house",
                        interior: false,
                        style: 1,
                    };
                    let bare = built_on(case, &[], false);
                    let both = built_on(case, &[], true);
                    let fence = (0..70)
                        .flat_map(|x| (0..70).map(move |z| (x, z)))
                        .any(|c| both.editor.is_barrier(c.0, c.1));
                    fenced += usize::from(fence);
                    // The yard's gate may count as a door, too.
                    assert!(bare.doors.iter().all(|d| both.doors.contains(d)));
                    for door in bare.doors.iter().filter(|d| bare.from_street(d)) {
                        raised += usize::from(fence && door.2 > 11 - drop);
                        if !both.from_street(door) {
                            shut.push((case, *door));
                        }
                    }
                }
            }
        }
        assert!(
            raised > 25 && fenced > 40,
            "{raised} raised, {fenced} fenced"
        );
        assert!(shut.is_empty(), "{} shut: {shut:?}", shut.len());
    }

    /// The example kits hold few kinds of fence and shutter. Run it with the real ones:
    /// `ARNIS_REGIONAL_KITS=assets/regional/kits.bin cargo test real_kits -- --ignored`.
    #[test]
    #[ignore]
    fn every_door_of_the_real_kits_has_a_way_to_the_street() {
        use super::super::entrances::tests::{built_on, Case, KINDS};
        let (mut all, mut shut) = (0, Vec::new());
        let mut id = 910_001;
        for style in (0..1260).step_by(41) {
            for kind in KINDS {
                for drop in 0..=2 {
                    let sizes = [(3, (9, 8)), (6, (16, 10)), (9, (12, 9))];
                    let (yard, size) = sizes[id as usize % 3];
                    id += 7;
                    let case = Case {
                        id,
                        kind,
                        drop,
                        yard,
                        size,
                        building: "house",
                        interior: false,
                        style,
                    };
                    let bare = built_on(case, &[], false);
                    let both = built_on(case, &[], true);
                    for door in bare.doors.iter().filter(|d| bare.from_street(d)) {
                        all += 1;
                        if !both.from_street(door) {
                            shut.push((case, *door));
                        }
                    }
                }
            }
        }
        assert!(all > 700, "{all} doors");
        assert!(shut.is_empty(), "{} of {all} shut: {shut:?}", shut.len());
    }

    #[test]
    fn piers_of_a_slanting_fence_stand_apart() {
        // Steps down to the left and to the right.
        for turn in [1, -1] {
            let line: Vec<(i32, i32)> = (0..40).map(|k| (k / 2, turn * ((k + 1) / 2))).collect();
            let on = |c: (i32, i32)| line.contains(&c);
            let piers: Vec<usize> = (2..38).filter(|&k| is_pier(line[k], &on)).collect();
            assert!(piers.len() >= 7, "{piers:?}");
            assert!(piers.windows(2).all(|w| w[1] - w[0] >= 3), "{piers:?}");
        }
    }

    #[test]
    fn a_green_before_a_house_stays_open() {
        let back = A.map(|(x, z)| (x, z + 18));
        let town = Town::new(street(), &[back, B.map(|(x, z)| (x, z + 18))], vec![]);
        let plot = town.lay_out(0, &[((45, 72), (0, -1))], false).unwrap();
        let mut line = cells(&plot, Line::Front);
        line.extend(cells(&plot, Line::Side));
        assert!(
            line.len() > 12 && line.iter().all(|c| c.1 >= 72),
            "{line:?}"
        );
        assert_eq!(loose_ends(&town, &plot), vec![]);
    }

    #[test]
    fn a_drive_over_an_open_front_keeps_off_house_path_and_road() {
        let town = Town::new(street(), &[A], vec![]);
        let plot = town.lay_out_with(0, &[((45, 54), (0, -1))], false, false);
        let plot = plot.unwrap();
        for beside in [true, false] {
            let drive = plot.open_drive(beside, !beside).unwrap();
            assert!(drive
                .cells
                .iter()
                .all(|c| !town.footprints.contains(c.0, c.1)
                    && !town.streets.contains(c.0, c.1)
                    && !plot.path.contains(c)));
            let columns: FnvHashSet<i32> = drive.cells.iter().map(|c| c.0).collect();
            assert_eq!(columns.len(), 3, "three wide and straight");
            assert!(columns.iter().all(|x| (40..=50).contains(x) != beside));
            assert!(drive.cells.contains(&drive.car.unwrap()));
        }
    }

    #[test]
    fn a_drive_over_a_lawn_passes_the_house_and_never_ends_at_its_front() {
        let town = Town::new(street(), &[A], vec![]);
        let door = ((45, 54), (0, -1));
        let plot = town.lay_out_with(0, &[door], false, false).unwrap();
        for beside in [true, false] {
            let drive = plot.open_drive(beside, false).unwrap();
            assert!(drive.cells.iter().all(|c| !(40..=50).contains(&c.0)));
            // Up to the fence beside the house, which here stands level with its front.
            assert!(drive.cells.iter().any(|&c| plot.frame.depth(c) >= 0.0));
        }
        for c in plot.open_drive(true, false).unwrap().cells {
            assert!(!plot.before_a_wall(c));
        }
        let mut fenced = town.lay_out(0, &[door], false).unwrap();
        if let Some(drive) = fenced.take_drive(false) {
            let deepest = drive.cells.iter().map(|&c| fenced.frame.depth(c));
            assert!(deepest.fold(f64::MIN, f64::max) >= 1.0);
        }
    }

    #[test]
    fn no_walk_leads_to_a_wall_without_a_door() {
        let town = Town::new(street(), &[A], vec![]);
        let plot = town.lay_out(0, &[], false).unwrap();
        assert!(plot.path.is_empty());
        assert!(!plot.gates.is_empty(), "the garden keeps its gate");
        let plot = town.lay_out(0, &[((45, 54), (0, -1))], false).unwrap();
        assert!(plot.path.contains(&(45, 53)), "it ends at the door");
    }

    #[test]
    fn a_suburb_with_strips_keeps_a_row_of_walk_before_every_yard() {
        let mut town = Town::new(street(), &[A], vec![]);
        town.strip = true;
        for front in [true, false] {
            let plot = town
                .lay_out_with(0, &[((45, 54), (0, -1))], false, front)
                .unwrap();
            for i in (0..plot.g.len()).filter(|&i| plot.yard[i] || plot.line[i] != Line::No) {
                let (x, z) = plot.g.cell(i);
                assert!(!town.streets.any_in(x - 2, z - 2, x + 2, z + 2));
            }
        }
    }

    #[test]
    fn a_worn_edge_lies_in_short_runs_one_block_wide() {
        // Along rows, columns and slanting streets, which run in steps.
        for (dx, dz) in [(1, 0), (0, 1), (1, 1), (3, 1), (1, 4)] {
            let line: Vec<(i32, i32)> = bresenham_line(0, 0, 0, 4000 * dx, 0, 4000 * dz)
                .iter()
                .map(|c| (c.0, c.2))
                .collect();
            let cells: FnvHashSet<_> = line.iter().copied().collect();
            for share in [0.35, 0.45, 0.55] {
                let on = |x, z| if cells.contains(&(x, z)) { share } else { 0.0 };
                let worn: Vec<bool> = line
                    .iter()
                    .map(|&(x, z)| worn_top(x, z, on).is_some())
                    .collect();
                let runs: Vec<usize> = worn
                    .split(|w| !w)
                    .map(<[bool]>::len)
                    .filter(|&n| n > 0)
                    .collect();
                assert!(
                    runs.iter().all(|n| (2..=6).contains(n)),
                    "{dx},{dz} {share}"
                );
                let bare = runs.iter().sum::<usize>() as f64 / line.len() as f64;
                assert!((0.5 * share..share).contains(&bare), "{bare} of {share}");
            }
        }
    }

    #[test]
    fn a_ditch_leaves_a_row_to_walk_on_and_a_bridge_at_the_gate() {
        let mut town = Town::new(street(), &[A], vec![]);
        town.strip = true;
        let door = ((45, 54), (0, -1));
        let plot = town.lay_out_with(0, &[door], false, false).unwrap();
        let over: FnvHashSet<_> = plot.path.iter().copied().collect();
        let (dug, bridge) = plot.ditch(&over, &|_| false, &|_| true);
        // The street ends at 46.
        assert!(dug.len() > 8 && dug.iter().all(|c| c.1 == 48), "{dug:?}");
        assert!(dug.iter().all(|c| !(44..=46).contains(&c.0)));
        assert!((44..=46).all(|x| bridge.contains(&(x, 48))), "{bridge:?}");
        let (none, _) = plot.ditch(&over, &|_| false, &|c| c.0 % 3 == 0);
        assert!(none.is_empty(), "pits: {none:?}");
    }

    #[test]
    fn a_drive_crosses_the_walk_up_to_the_road() {
        let mut town = Town::new(street(), &[A], vec![]);
        town.strip = true;
        let door = ((45, 54), (0, -1));
        let plot = town.lay_out_with(0, &[door], false, false).unwrap();
        let mut drive = plot.open_drive(true, false).unwrap();
        let first = drive.cells.iter().map(|c| c.1).min().unwrap();
        let road = first - 3;
        plot.over_the_walk(&mut drive, &|_, z| z <= road, &|_, _| false);
        assert_eq!(drive.cells.iter().map(|c| c.1).min(), Some(road + 1));
    }

    #[test]
    fn a_bed_before_flats_opens_at_the_door() {
        let town = Town::new(
            street(),
            &[[(30, 56), (70, 56), (70, 68), (30, 68)]],
            vec![],
        );
        let door = ((50, 56), (0, -1));
        let plot = town.lay_out(0, &[door], true).unwrap();
        let front = cells(&plot, Line::Front);
        assert!(front.len() > 60);
        assert!((49..=51).all(|x| (47..56).all(|z| !front.contains(&(x, z)))));
        assert!(gets_out(&town, &plot, door));
    }

    #[test]
    fn stacked_walls_leave_no_slit() {
        let xz = bbox();
        let mut editor = test_editor(&xz);
        for x in 5..9 {
            for y in 1..=2 {
                editor.set_block_absolute(BRICK_WALL, x, y, 5, None, None);
            }
        }
        for x in 5..9 {
            (1..=2).for_each(|y| knit(&mut editor, x, y, 5));
        }
        let side = |y| match editor.block_properties_absolute(6, y, 5) {
            Some(Value::Compound(p)) => p["east"].clone(),
            _ => panic!("no state"),
        };
        assert_eq!(side(1), Value::String("tall".into()));
        assert_eq!(side(2), Value::String("low".into()));
    }
}
