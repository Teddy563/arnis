//! `grade.bin` (tools/grade_roads.py): road heights of a Mini Earth, and the earthworks that
//! carry the roads at them. Town streets stay on the ground and are only listed to be left
//! alone. Country roads and motorways are two nets with levels of their own: up to
//! [`SLOPE_M`] blocks off the ground the ground moves to the road, with sloped sides; higher it
//! stands on a viaduct; lower it lies in a cutting with stone walls, and below [`BORE_M`] in a
//! lit tunnel. A pass road is cut or filled between stone walls. Everything follows from the
//! file and the ground of the column itself, so two areas meet without a seam. Main-line
//! railways are a third net. Under a mapped bridge nothing is ever filled, and water wider than
//! a culvert's [`CULVERT_M`] keeps its bed: what crosses it is a deck on piers.

use crate::block_definitions::{
    Block, AIR, CYAN_TERRACOTTA, GRAY_CONCRETE, GRAY_CONCRETE_POWDER, LAVA, SEA_LANTERN, STONE,
    STONE_BRICKS, STONE_BRICK_WALL, WATER, WHITE_CONCRETE, YELLOW_CONCRETE,
};
use crate::coordinate_system::cartesian::{XZBBox, XZPoint};
use crate::element_processing::railways::is_rail_block;
use crate::ground::Ground;
use crate::osm_parser::ProcessedElement;
use crate::world_editor::WorldEditor;
use fnv::{FnvHashMap, FnvHashSet};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};

const SLOPE_M: f64 = 6.0;
const BORE_M: f64 = 14.0;
/// Heights this far apart in one column are two roads, not one: a deck and room under it.
const LEVEL: i32 = 3;
/// Widest stream that a culvert may take under a road without a mapped bridge, in blocks.
const CULVERT_M: i32 = 6;
/// Blocks out from a road edge the side slope of a fill to viaduct height reaches.
const REACH: f64 = SLOPE_M * 1.5 + 1.0;
/// Clear height of a tunnel over its road, and over its rails; and the ground over its ceiling.
const HEADROOM: i32 = 6;
const RAIL_HEADROOM: i32 = 7;
const COVER: i32 = 3;
const PIER_EVERY: f64 = 20.0;
/// How high a fill may be and still take a pass road between walls, or a river under a culvert.
const PASS_M: f64 = 11.0;
/// The highest a road may stand over the ground on solid fill: higher takes a bridge.
const WALL_M: i32 = 12;

/// A stretch's kind, as grade.bin has it.
pub const MOTORWAY: u8 = 0;
#[allow(dead_code)]
pub const COUNTRY: u8 = 1;
pub const PASS: u8 = 2;
pub const STREET: u8 = 3;
pub const RAIL: u8 = 4;
/// Flags beside the kind: the way is mapped as a bridge; the road here lies in a bore.
const BRIDGE: u8 = 0x80;
const BORE: u8 = 0x40;

/// Which net of levels a way is on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Net {
    Motorway,
    Country,
    Rail,
}

/// The net of a way's `highway` tag; `None` for town streets, paths and the rest, which follow
/// the ground.
pub fn net_of(highway: Option<&str>) -> Option<Net> {
    let h = highway?;
    match h.strip_suffix("_link").unwrap_or(h) {
        "motorway" => Some(Net::Motorway),
        "trunk" | "primary" | "secondary" | "tertiary" | "unclassified" => Some(Net::Country),
        _ => None,
    }
}

/// One stretch of `grade.bin`: its ends, the road's and the ground's height at each in metres,
/// the metres along its way at the first, and half its width.
#[derive(Clone, Copy, Debug)]
pub struct Stretch {
    pub ends: [(f64, f64); 2],
    pub road: [f32; 2],
    pub ground: [f32; 2],
    pub along: f32,
    pub half: u8,
    pub kind: u8,
}

const RECORD: usize = 4 * 4 + 5 * 4 + 2;

/// The stretches of a `grade.bin`.
#[allow(clippy::chunks_exact_to_as_chunks)]
pub fn parse(bytes: &[u8]) -> Result<Vec<Stretch>, String> {
    if bytes.len() < 8 || &bytes[..4] != b"MGR3" {
        return Err("does not start with MGR3".to_string());
    }
    let n = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
    if bytes.len() != 8 + n * RECORD {
        return Err(format!("{n} records do not fill {} bytes", bytes.len()));
    }
    Ok(bytes[8..]
        .chunks_exact(RECORD)
        .map(|r| {
            let deg =
                |at: usize| f64::from(i32::from_le_bytes(r[at..at + 4].try_into().unwrap())) / 1e7;
            let m = |at: usize| f32::from_le_bytes(r[at..at + 4].try_into().unwrap());
            Stretch {
                ends: [(deg(0), deg(4)), (deg(8), deg(12))],
                road: [m(16), m(20)],
                ground: [m(24), m(28)],
                along: m(32),
                half: r[36],
                kind: r[37],
            }
        })
        .collect())
}

/// How a road column stands to the ground.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Work {
    Ground,
    Cutting,
    Viaduct,
    Tunnel,
}

#[derive(Clone, Copy)]
struct Column {
    y: i32,
    /// Blocks from the centre line, and half the road.
    out: f32,
    half: f32,
    along: f32,
    work: Work,
    /// Over a stream narrow enough for a culvert.
    culvert: bool,
    /// The true height lies over a quarter block above `y`: a half step belongs on it.
    up: bool,
}

/// Side of a square of the index, in blocks.
const CELL: i32 = 64;
/// How far past the area the road levels are still known: a bridge that leaves the area takes
/// its deck from the level at its far end, which has to be the one the next area builds.
const BEYOND: f64 = 4096.0;

/// The road levels of the stretches round the area, whatever the area: [`road_y`] has to answer
/// alike for every cut.
#[allow(clippy::type_complexity)]
#[derive(Default)]
struct Levels {
    /// Ends in world blocks, the Y at each, half the road.
    stretches: Vec<([(f64, f64); 2], [f64; 2], f64)>,
    cells: FnvHashMap<(i32, i32), Vec<u32>>,
}

impl Levels {
    fn add(&mut self, ends: [(f64, f64); 2], y: [f64; 2], half: f64) {
        let n = self.stretches.len() as u32;
        self.stretches.push((ends, y, half));
        let far = half + 0.5;
        let cell = |v: f64| (v.floor() as i32).div_euclid(CELL);
        let [a, b] = ends;
        for cz in cell(a.1.min(b.1) - far)..=cell(a.1.max(b.1) + far) {
            for cx in cell(a.0.min(b.0) - far)..=cell(a.0.max(b.0) + far) {
                self.cells.entry((cx, cz)).or_default().push(n);
            }
        }
    }

    fn at(&self, x: i32, z: i32) -> Option<i32> {
        let list = self.cells.get(&(x.div_euclid(CELL), z.div_euclid(CELL)))?;
        let p = (f64::from(x) + 0.5, f64::from(z) + 0.5);
        let mut best: Option<(f64, f64)> = None;
        for &n in list {
            let (ends, y, half) = self.stretches[n as usize];
            let (t, out) = nearest(p, ends[0], ends[1]);
            if out <= half + 0.5 && best.is_none_or(|b| out < b.0) {
                best = Some((out, y[0] + (y[1] - y[0]) * t));
            }
        }
        best.map(|b| b.1.round() as i32)
    }
}

#[derive(Default)]
struct Plan {
    /// By net: motorways, country and pass roads, railways.
    levels: [Levels; 3],
    road: [FnvHashMap<(i32, i32), Column>; 3],
    /// A second road of a net over the same column, [`LEVEL`] blocks or more above the one in
    /// `road`: a flyover, a loop, a road over its own tunnel.
    over: [FnvHashMap<(i32, i32), Column>; 3],
    /// Columns of roads left on their ground, which nothing moves.
    streets: FnvHashSet<(i32, i32)>,
    /// Tunnel mouths: the columns of a bore with open road beside them, and the top of the
    /// ground there, faced with stone from the ceiling up.
    portals: FnvHashMap<(i32, i32), i32>,
    /// Columns in front of a tunnel mouth, with the road's level and whether it is a track.
    approach: FnvHashMap<(i32, i32), (i32, bool)>,
    /// The terrain over each column of a bore.
    tops: FnvHashMap<(i32, i32), i32>,
    /// Stone walls: the lowest and highest block of each.
    walls: FnvHashMap<(i32, i32), (i32, i32)>,
    /// Columns whose slope the earthworks changed: the slope the land had, and whether the
    /// column itself moved.
    eased: FnvHashMap<(i32, i32), (f32, bool)>,
}

impl Plan {
    fn column(&self, at: (i32, i32), net: Option<Net>) -> Option<&Column> {
        match net {
            Some(net) => self.road[net as usize].get(&at),
            None => self.road[1].get(&at).or_else(|| self.road[0].get(&at)),
        }
    }
}

static PLAN: RwLock<Option<Arc<Plan>>> = RwLock::new(None);
/// Counts the writes of `PLAN`. Road painting asks per column on every thread, and taking the
/// lock for each cost them a fifth of the run, so a thread keeps the plan until this moves.
static PLANS: AtomicU64 = AtomicU64::new(0);
// The Rc count is this thread's own; bumping the shared Arc per column would contend again.
#[allow(clippy::redundant_allocation)]
type Held = Rc<Arc<Plan>>;
type Kept = (u64, Option<Held>);

fn set_plan(plan: Option<Plan>) {
    *PLAN.write().unwrap_or_else(|e| e.into_inner()) = plan.map(Arc::new);
    PLANS.fetch_add(1, Ordering::Release);
}

fn plan() -> Option<Held> {
    thread_local!(static KEPT: RefCell<Kept> = const { RefCell::new((0, None)) });
    let now = PLANS.load(Ordering::Acquire);
    KEPT.with_borrow_mut(|kept| {
        if kept.0 != now {
            let plan = PLAN.read().unwrap_or_else(|e| e.into_inner()).clone();
            *kept = (now, plan.map(Rc::new));
        }
        kept.1.clone()
    })
}

/// For a column the earthworks changed: the slope the land had there (`8 * tan`), and whether
/// the column itself was moved. Its cover is chosen by the land as it was.
pub fn natural_slope(x: i32, z: i32) -> Option<(f64, bool)> {
    plan()?
        .eased
        .get(&(x, z))
        .map(|&(s, moved)| (f64::from(s), moved))
}

/// The level grade.bin gives a road of `net` over this column; of either road net without one.
pub fn road_y(x: i32, z: i32, net: Option<Net>) -> Option<i32> {
    let p = plan()?;
    // Where the column was built, its own Y: the two round apart at a step, and clearing the
    // way then takes the surface off and leaves a hole.
    let of = |n: usize| {
        let level = p.levels[n].at(x, z)?;
        let built = [p.road[n].get(&(x, z)), p.over[n].get(&(x, z))];
        let own = built.into_iter().flatten().map(|c| c.y);
        Some(
            own.filter(|y| (y - level).abs() <= 1)
                .min_by_key(|y| (y - level).abs())
                .unwrap_or(level),
        )
    };
    match net {
        Some(net) => of(net as usize),
        None => of(1).or_else(|| of(0)),
    }
}

/// The road floors grade.bin holds in this column: their Y, and whether the true height lies
/// high enough above it for a half step.
pub fn floors(x: i32, z: i32) -> impl Iterator<Item = (i32, bool)> {
    plan()
        .into_iter()
        .flat_map(move |p| p.stack((x, z)))
        .map(|(c, _)| (c.y, c.up))
}

/// The floor of the lowest graded tunnel in this column: caves and structures keep out of it.
pub fn tunnel_floor(x: i32, z: i32) -> Option<i32> {
    let p = plan()?;
    let tunnels = p
        .stack((x, z))
        .into_iter()
        .filter(|(c, _)| c.work == Work::Tunnel);
    tunnels.map(|(c, _)| c.y).min()
}

/// What was carved after the tunnels were bored (caves, caverns, structures) is closed off
/// from them: the tunnel wins, with a wall.
pub fn wall_off(editor: &mut WorldEditor, min_x: i32, max_x: i32, min_z: i32, max_z: i32) {
    let Some(plan) = plan() else {
        return;
    };
    for x in min_x..=max_x {
        for z in min_z..=max_z {
            let stack = plan.stack((x, z));
            for &(c, net) in stack.iter().filter(|(c, _)| c.work == Work::Tunnel) {
                let rail = net == Net::Rail as usize;
                let headroom = if rail { RAIL_HEADROOM } else { HEADROOM };
                let open = |editor: &WorldEditor, y: i32| {
                    editor
                        .get_block_absolute(x, y, z)
                        .is_none_or(|b| b == WATER || b == LAVA)
                };
                let mut wall = vec![c.y - 1, c.y];
                // Not where another road at this height runs through the wall's place.
                let inside = stack
                    .iter()
                    .any(|(o, _)| o.out <= o.half + 0.5 && (o.y - c.y).abs() < headroom);
                if c.out > c.half + 0.5 && !inside {
                    wall.extend(c.y + 1..=c.y + headroom);
                } else {
                    for y in c.y + 1..=c.y + headroom {
                        editor.set_block_absolute(AIR, x, y, z, Some(&[WATER, LAVA]), None);
                    }
                }
                wall.extend([c.y + headroom + 1, c.y + headroom + 2]);
                for y in wall {
                    if open(editor, y) {
                        editor.set_block_absolute(STONE_BRICKS, x, y, z, None, Some(&[]));
                    }
                }
            }
        }
    }
}

/// Whether the road here is carried clear of the ground, on a viaduct or in a tunnel, so the
/// ground pass must not bring the ground to it.
pub fn off_ground(x: i32, z: i32, net: Option<Net>) -> bool {
    plan().is_some_and(|p| {
        p.column((x, z), net)
            .is_some_and(|c| matches!(c.work, Work::Viaduct | Work::Tunnel))
    })
}

/// The road columns that run only in a tunnel: the ground over them is nobody's road.
pub fn buried() -> Vec<(i32, i32)> {
    let Some(p) = plan() else {
        return Vec::new();
    };
    let open =
        |net: usize, at: &(i32, i32)| p.road[net].get(at).is_some_and(|c| c.work != Work::Tunnel);
    (0..3)
        .flat_map(|net| p.road[net].keys())
        .filter(|at| !p.streets.contains(at) && (0..3).all(|net| !open(net, at)))
        .copied()
        .collect()
}

/// The nearest point of the stretch `a`..`b` to `p`: the fraction along it and the distance.
fn nearest(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    let (dx, dz) = (b.0 - a.0, b.1 - a.1);
    let len = dx * dx + dz * dz;
    let t = if len > 0.0 {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dz) / len).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (t, (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dz))
}

fn lerp(v: [f32; 2], t: f64) -> f64 {
    f64::from(v[0]) + (f64::from(v[1]) - f64::from(v[0])) * t
}

/// What the road at a place needs, `rise` metres over (or under) the ground.
fn work_for(rise: f64, water: bool, pass: bool) -> Work {
    let fill = if pass { PASS_M } else { SLOPE_M };
    if rise > fill || (water && rise > 0.5) {
        Work::Viaduct
    } else if rise < -BORE_M {
        Work::Tunnel
    } else if rise < if pass { -2.0 } else { -SLOPE_M } {
        Work::Cutting
    } else {
        Work::Ground
    }
}

/// The side slopes a column is under: how low and how high its ground may lie.
struct Slopes {
    low: f64,
    high: f64,
}

/// Lays out the earthworks of `stretches` over `ground`: `place` turns a latitude and longitude
/// into world blocks. Moves the ground of the cuts and fills and keeps the rest for
/// [`held`](road_y) and [`build`].
#[allow(clippy::needless_range_loop)]
pub fn shape(
    ground: &mut Ground,
    xzbbox: &XZBBox,
    stretches: &[Stretch],
    place: impl Fn(f64, f64) -> (f64, f64),
    elements: &[ProcessedElement],
) {
    set_plan(None);
    let Some(affine) = ground.elevation_affine() else {
        return;
    };
    let origin = (xzbbox.min_x(), xzbbox.min_z());
    let (min_x, max_x, min_z, max_z) = (
        xzbbox.min_x(),
        xzbbox.max_x(),
        xzbbox.min_z(),
        xzbbox.max_z(),
    );
    let mut plan = Plan::default();
    let mut slopes: FnvHashMap<(i32, i32), Slopes> = FnvHashMap::default();
    let here = |x: i32, z: i32| XZPoint::new(x - origin.0, z - origin.1);
    let wet = |ground: &Ground, x: i32, z: i32| {
        let at = here(x, z);
        ground.water_mapped(at) || ground.cover_class(at) == crate::land_cover::LC_WATER
    };
    // The columns under mapped bridges: the ways that get built, which know the bridges a
    // Mini Earth adds at its rivers, and those grade.bin lists.
    let mut bridged: FnvHashSet<(i32, i32)> = FnvHashSet::default();
    if !stretches.is_empty() {
        for (ends, half) in bridge_segments(elements) {
            mark(
                &mut bridged,
                ends[0],
                ends[1],
                half,
                (min_x, max_x, min_z, max_z),
            );
        }
    }
    for s in stretches.iter().filter(|s| s.kind & BRIDGE != 0) {
        let a = place(s.ends[0].0, s.ends[0].1);
        let b = place(s.ends[1].0, s.ends[1].1);
        mark(
            &mut bridged,
            a,
            b,
            f64::from(s.half),
            (min_x, max_x, min_z, max_z),
        );
    }
    for s in stretches.iter().filter(|s| s.kind & BRIDGE == 0) {
        let kind = s.kind & !BORE;
        let a = place(s.ends[0].0, s.ends[0].1);
        let b = place(s.ends[1].0, s.ends[1].1);
        let half = f64::from(s.half);
        let pass = kind == PASS;
        let net = match kind {
            MOTORWAY => Net::Motorway,
            RAIL => Net::Rail,
            _ => Net::Country,
        } as usize;
        if kind != STREET
            && a.0.max(b.0) >= f64::from(min_x) - BEYOND
            && a.0.min(b.0) <= f64::from(max_x) + BEYOND
            && a.1.max(b.1) >= f64::from(min_z) - BEYOND
            && a.1.min(b.1) <= f64::from(max_z) + BEYOND
        {
            let y = [0, 1].map(|i| affine.y_for_metres(f64::from(s.road[i])));
            plan.levels[net].add([a, b], y, half);
        }
        // Which way the earth has to go here, and how far its slope runs out.
        let rise = [0, 1].map(|i| f64::from(s.road[i]) - f64::from(s.ground[i]));
        let (up, down) = (rise[0].max(rise[1]), rise[0].min(rise[1]));
        let far = half + REACH.max(up.max(-down).min(BORE_M) * 1.5 + 1.0);
        let x0 = ((a.0.min(b.0) - far).floor() as i32).max(min_x);
        let x1 = ((a.0.max(b.0) + far).ceil() as i32).min(max_x);
        let z0 = ((a.1.min(b.1) - far).floor() as i32).max(min_z);
        let z1 = ((a.1.max(b.1) + far).ceil() as i32).min(max_z);
        let length = (b.0 - a.0).hypot(b.1 - a.1);
        for z in z0..=z1 {
            for x in x0..=x1 {
                let (t, out) = nearest((f64::from(x) + 0.5, f64::from(z) + 0.5), a, b);
                if out > far {
                    continue;
                }
                if kind == STREET {
                    if out <= half + 0.5 {
                        plan.streets.insert((x, z));
                    }
                    continue;
                }
                let metres = lerp(s.road, t);
                let level = affine.y_for_metres(metres);
                let y = level.round() as i32;
                let rise = metres - lerp(s.ground, t);
                let water = wet(ground, x, z);
                let mut work = work_for(rise, water, pass);
                // Where the tunnels begin is settled over the whole net, where the ground
                // beside the road covers them, for both carriageways of a motorway together.
                // Under water there is no open cutting: the road goes through in a bore.
                if (s.kind & BORE != 0 || water) && rise < -4.0 {
                    work = Work::Tunnel;
                } else if work == Work::Tunnel {
                    work = Work::Cutting;
                }
                // A tunnel takes one column more each side for its walls.
                let edge = half + if work == Work::Tunnel { 1.5 } else { 0.5 };
                if out <= edge {
                    // Under a mapped bridge nothing is filled, carried or culverted; the
                    // road passing below in a cut or a bore keeps its works.
                    let raises = work == Work::Viaduct || (work == Work::Ground && rise > 0.5);
                    if (water || raises) && bridged.contains(&(x, z)) {
                        continue;
                    }
                    let column = Column {
                        up: level - f64::from(y) > 0.25,
                        y,
                        out: out as f32,
                        half: half as f32,
                        along: (f64::from(s.along) + t * length) as f32,
                        work,
                        culvert: water && narrow(|dx, dz| wet(ground, x + dx, z + dz)),
                    };
                    put(&mut plan.road[net], &mut plan.over[net], (x, z), column);
                } else if matches!(work, Work::Ground | Work::Cutting) {
                    let step = (out - edge) / 1.5;
                    let slope = slopes.entry((x, z)).or_insert(Slopes {
                        low: f64::MIN,
                        high: f64::MAX,
                    });
                    // Past a low road's own reach only the side that needs it is moved.
                    let near = out - half <= REACH;
                    if near || up > SLOPE_M {
                        slope.low = slope.low.max(level - step);
                    }
                    if near || down < -SLOPE_M {
                        slope.high = slope.high.min(level + step);
                    }
                }
            }
        }
    }
    // Whatever the data says, no road stands on a solid wall higher than WALL_M.
    let mut lowered = 0;
    for net in plan.road.iter_mut().chain(&mut plan.over) {
        for (&(x, z), column) in net.iter_mut() {
            if column.work == Work::Ground && !wet(ground, x, z) {
                let most = ground.level_exact(here(x, z)).floor() as i32 + WALL_M;
                if column.y > most {
                    column.y = most;
                    column.up = false;
                    lowered += 1;
                }
            }
        }
    }
    for (&at, slope) in slopes.iter_mut() {
        slope.low = slope
            .low
            .min(ground.level_exact(here(at.0, at.1)) + f64::from(WALL_M));
    }
    if lowered > 0 {
        eprintln!("Road grading: {lowered} road columns lowered, the data puts them more than {WALL_M} blocks over the ground without a bridge");
    }
    // A road going over a lower open one crosses it on a deck: no ground is piled on the lower.
    let mut decks: Vec<(usize, bool, (i32, i32))> = Vec::new();
    for (net, map, upper) in
        (0..3).flat_map(|n| [(n, &plan.road[n], false), (n, &plan.over[n], true)])
    {
        for (&at, c) in map {
            let open_below = plan
                .stack(at)
                .iter()
                .any(|(u, _)| c.y - u.y >= LEVEL && u.work != Work::Tunnel);
            if open_below {
                decks.push((net, upper, at));
            }
        }
    }
    for (net, upper, at) in decks {
        let map = if upper {
            &mut plan.over[net]
        } else {
            &mut plan.road[net]
        };
        if let Some(column) = map.get_mut(&at) {
            column.work = Work::Viaduct;
        }
    }
    // Every new height is read from the ground as it was, then written.
    let mut moves: Vec<((i32, i32), f64)> = Vec::new();
    let level_at = |ground: &Ground, x: i32, z: i32| ground.level_exact(here(x, z));
    // Country roads first, then railways, then motorways: where two share a column the
    // ground is the first one's.
    let order = [Net::Country, Net::Rail, Net::Motorway].map(|n| n as usize);
    for (i, &net) in order.iter().enumerate() {
        for (&at, column) in &plan.road[net] {
            let (x, z) = at;
            if plan.streets.contains(&at)
                || order[..i].iter().any(|&n| {
                    plan.road[n]
                        .get(&at)
                        .is_some_and(|c| matches!(c.work, Work::Ground | Work::Cutting))
                })
                || !matches!(column.work, Work::Ground | Work::Cutting)
                || wet(ground, x, z)
            {
                continue;
            }
            let by = f64::from(column.y) - level_at(ground, x, z);
            if by.abs() >= 0.5 {
                moves.push((at, by));
            }
        }
    }
    // Over a bore the ground stands [`COVER`] blocks above the ceiling: a dip is filled.
    let headroom = |net: usize| {
        if net == Net::Rail as usize {
            RAIL_HEADROOM
        } else {
            HEADROOM
        }
    };
    for (i, &net) in order.iter().enumerate() {
        for (&at, column) in &plan.road[net] {
            let (x, z) = at;
            let alone = !plan.streets.contains(&at)
                && order
                    .iter()
                    .enumerate()
                    .all(|(j, &n)| j == i || !plan.road[n].contains_key(&at))
                && plan.over.iter().all(|m| !m.contains_key(&at));
            if column.work != Work::Tunnel || !alone || wet(ground, x, z) {
                continue;
            }
            let top = column.y + headroom(net) + 1 + COVER;
            let now = level_at(ground, x, z);
            if now < f64::from(top) {
                moves.push((at, f64::from(top) - now));
            }
        }
    }
    // What runs over a tunnel of its own net still gets its ground.
    for net in 0..3 {
        for (&at, column) in &plan.over[net] {
            if matches!(column.work, Work::Ground | Work::Cutting) && !wet(ground, at.0, at.1) {
                let by = f64::from(column.y) - level_at(ground, at.0, at.1);
                if by.abs() >= 0.5 {
                    moves.push((at, by));
                }
            }
        }
    }
    let taken = |plan: &Plan, at: &(i32, i32)| {
        plan.streets.contains(at) || plan.road.iter().any(|r| r.contains_key(at))
    };
    for (&at, slope) in &slopes {
        let (x, z) = at;
        if taken(&plan, &at) || wet(ground, x, z) {
            continue;
        }
        let now = level_at(ground, x, z);
        let mut new = if slope.low > slope.high {
            (slope.low + slope.high) / 2.0
        } else {
            now.clamp(slope.low, slope.high)
        };
        if bridged.contains(&at) {
            new = new.min(now);
        }
        if (new - now).abs() >= 0.5 {
            moves.push((at, new - now));
        }
    }
    // The slopes the land had, wherever a move changes them: `slope_and_gradient` looks four
    // blocks each way.
    moves.sort_unstable_by_key(|m| m.0);
    for &((x, z), _) in &moves {
        for (dx, dz) in [(0, 0), (-4, 0), (4, 0), (0, -4), (0, 4)] {
            let at = (x + dx, z + dz);
            if at.0 < min_x || at.0 > max_x || at.1 < min_z || at.1 > max_z {
                continue;
            }
            let was = plan
                .eased
                .entry(at)
                .or_insert_with(|| (ground.slope_and_gradient(here(at.0, at.1)).0 as f32, false));
            was.1 |= (dx, dz) == (0, 0);
        }
    }
    let local: Vec<((i32, i32), f64)> = moves
        .iter()
        .map(|&((x, z), by)| ((x - origin.0, z - origin.1), by))
        .collect();
    ground.shift_columns(&local);
    // Walls only where there was no room for a slope: a street, another road, a bridge or
    // water right beside, and a step of two blocks or more left there.
    let mut walls: Vec<((i32, i32), i32, i32)> = Vec::new();
    for net in &plan.road {
        for (&(x, z), column) in net {
            let low = matches!(column.work, Work::Ground | Work::Cutting);
            if !low || column.out + 1.0 <= column.half || wet(ground, x, z) {
                continue;
            }
            for (dx, dz) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let beside = (x + dx, z + dz);
                if plan.road.iter().any(|r| r.contains_key(&beside)) {
                    continue;
                }
                let top = level_at(ground, beside.0, beside.1).round() as i32;
                if column.work == Work::Cutting && top >= column.y + 2 {
                    walls.push((beside, column.y, top));
                } else if top <= column.y - 3 && !wet(ground, beside.0, beside.1) {
                    walls.push(((x, z), top - 1, column.y - 1));
                }
            }
        }
    }
    for (i, net) in plan.road.iter().enumerate() {
        for (&(x, z), column) in net {
            if column.work == Work::Tunnel {
                plan.tops
                    .insert((x, z), level_at(ground, x, z).round() as i32);
            }
            let mouth = column.work == Work::Tunnel
                && [(-1, 0), (1, 0), (0, -1), (0, 1)].iter().any(|&(dx, dz)| {
                    plan.road[i]
                        .get(&(x + dx, z + dz))
                        .is_some_and(|c| c.work != Work::Tunnel)
                });
            if mouth {
                let top = level_at(ground, x, z).round() as i32;
                plan.portals.insert((x, z), top);
            }
        }
    }
    // The approach of every mouth, a column wider than the road on each side: kept free.
    let mouths: Vec<(usize, (i32, i32))> = plan
        .portals
        .keys()
        .flat_map(|&at| (0..3).map(move |i| (i, at)))
        .filter(|&(i, at)| {
            plan.road[i]
                .get(&at)
                .is_some_and(|c| c.work == Work::Tunnel)
        })
        .collect();
    for (i, (mx, mz)) in mouths {
        let level = plan.road[i][&(mx, mz)].y;
        for x in mx - APPROACH..=mx + APPROACH {
            for z in mz - APPROACH..=mz + APPROACH {
                let Some(c) = plan.road[i].get(&(x, z)) else {
                    continue;
                };
                if c.work == Work::Tunnel || (c.y - level).abs() > 8 {
                    continue;
                }
                for (dx, dz) in [(0, 0), (-1, 0), (1, 0), (0, -1), (0, 1)] {
                    let at = (x + dx, z + dz);
                    if plan.road[i].get(&at).is_none_or(|n| n.work != Work::Tunnel) {
                        plan.approach
                            .entry(at)
                            .or_insert((c.y, i == Net::Rail as usize));
                    }
                }
            }
        }
    }
    walls.sort_unstable();
    for (at, from, top) in walls {
        if plan.streets.contains(&at) || bridged.contains(&at) {
            continue;
        }
        let wall = plan.walls.entry(at).or_insert((from, top));
        wall.0 = wall.0.min(from);
        wall.1 = wall.1.max(top);
    }
    set_plan(Some(plan));
}

/// Takes the `tunnel` tags off the mapped road and rail tunnels of a graded Mini Earth:
/// `grade.bin` carries them (tools/grade_tunnels.py), so they are built like its own bores and
/// cuttings and meet their approaches. Streets and paths keep the generator's tunnels.
pub fn mapped_tunnels(elements: &mut [ProcessedElement]) {
    for element in elements {
        let ProcessedElement::Way(way) = element else {
            continue;
        };
        if way
            .tags
            .get("tunnel")
            .is_none_or(|t| t == "no" || t == "building_passage")
        {
            continue;
        }
        let road = net_of(way.tags.get("highway").map(String::as_str)).is_some();
        let track = way
            .tags
            .get("railway")
            .is_some_and(|r| r == "rail" || r == "narrow_gauge");
        if road || track {
            for tag in ["tunnel", "layer", "covered"] {
                way.tags.remove(tag);
            }
        }
    }
}

/// Columns this near a tunnel mouth, along the same net, are its approach.
const APPROACH: i32 = 30;

/// Files a column under its net: the nearest stretch of a level wins; a second level goes to
/// `over`.
fn put(
    road: &mut FnvHashMap<(i32, i32), Column>,
    over: &mut FnvHashMap<(i32, i32), Column>,
    at: (i32, i32),
    column: Column,
) {
    let nearer = |held: &mut Column| {
        if column.out < held.out {
            *held = column;
        }
    };
    let Some(&held) = road.get(&at) else {
        road.insert(at, column);
        return;
    };
    if column.y - held.y >= LEVEL {
        nearer(over.entry(at).or_insert(column));
    } else if held.y - column.y >= LEVEL {
        road.insert(at, column);
        nearer(over.entry(at).or_insert(held));
    } else {
        road.get_mut(&at).into_iter().for_each(nearer);
    }
}

impl Plan {
    /// The roads in a column, the highest first, with their net.
    fn stack(&self, at: (i32, i32)) -> Vec<(Column, usize)> {
        let order = [Net::Country, Net::Rail, Net::Motorway].map(|n| n as usize);
        let mut stack: Vec<(Column, usize)> = order
            .iter()
            .flat_map(|&n| {
                [self.over[n].get(&at), self.road[n].get(&at)]
                    .into_iter()
                    .flatten()
                    .map(move |&c| (c, n))
            })
            .collect();
        stack.sort_by_key(|(c, _)| -c.y);
        stack
    }
}

/// The floor of the road above `y` in a column, if one is a level up.
fn floor_above(stack: &[(Column, usize)], y: i32) -> Option<i32> {
    stack
        .iter()
        .map(|(c, _)| c.y)
        .filter(|&o| o - y >= LEVEL)
        .min()
}

/// The segments of the roads and tracks mapped as bridges, with half their width.
fn bridge_segments(
    elements: &[ProcessedElement],
) -> impl Iterator<Item = ([(f64, f64); 2], f64)> + '_ {
    elements
        .iter()
        .filter_map(|e| match e {
            ProcessedElement::Way(way) => Some(way),
            _ => None,
        })
        .filter(|way| way.tags.get("bridge").is_some_and(|v| v != "no"))
        .filter_map(|way| {
            let highway = way.tags.get("highway").map(String::as_str);
            let half = match highway.map(|h| h.strip_suffix("_link").unwrap_or(h)) {
                Some("motorway") => 6.0,
                Some("trunk" | "primary") => 5.0,
                Some("secondary" | "tertiary") => 4.0,
                Some(_) => 3.0,
                None if way.tags.contains_key("railway") => 2.0,
                None => return None,
            };
            Some((way, half))
        })
        .flat_map(|(way, half)| {
            way.nodes.windows(2).map(move |n| {
                let at = |i: usize| (f64::from(n[i].x) + 0.5, f64::from(n[i].z) + 0.5);
                ([at(0), at(1)], half)
            })
        })
}

/// Adds to `set` the columns of the area within a bridge `half` blocks wide from `a` to `b`, and
/// a block round it.
fn mark(
    set: &mut FnvHashSet<(i32, i32)>,
    a: (f64, f64),
    b: (f64, f64),
    half: f64,
    (min_x, max_x, min_z, max_z): (i32, i32, i32, i32),
) {
    let far = half + 1.5;
    for z in ((a.1.min(b.1) - far).floor() as i32).max(min_z)
        ..=((a.1.max(b.1) + far).ceil() as i32).min(max_z)
    {
        for x in ((a.0.min(b.0) - far).floor() as i32).max(min_x)
            ..=((a.0.max(b.0) + far).ceil() as i32).min(max_x)
        {
            if nearest((f64::from(x) + 0.5, f64::from(z) + 0.5), a, b).1 <= far {
                set.insert((x, z));
            }
        }
    }
}

/// Whether the water through a column is at most [`CULVERT_M`] blocks across in some direction;
/// `wet` answers for the column that far off.
fn narrow(wet: impl Fn(i32, i32) -> bool) -> bool {
    [(1, 0), (0, 1), (1, 1), (1, -1)].iter().any(|&(dx, dz)| {
        let run = |sign: i32| {
            (1..=CULVERT_M)
                .take_while(|&i| wet(sign * i * dx, sign * i * dz))
                .count() as i32
        };
        // A step along a diagonal is longer than a block.
        let step = if dx != 0 && dz != 0 {
            std::f64::consts::SQRT_2
        } else {
            1.0
        };
        f64::from(run(1) + run(-1) + 1) * step <= f64::from(CULVERT_M) + 0.5
    })
}

/// Builds what the earthworks need beyond the ground itself, in the given blocks: viaduct decks
/// and piers, tunnels, and the walls of cuttings. Runs after the ground is laid.
pub fn build(editor: &mut WorldEditor, min_x: i32, max_x: i32, min_z: i32, max_z: i32) {
    let Some(plan) = plan() else {
        return;
    };
    let any: Option<&[crate::block_definitions::Block]> = Some(&[]);
    for x in min_x..=max_x {
        for z in min_z..=max_z {
            if let Some(&(road, top)) = plan.walls.get(&(x, z)) {
                for y in road..=top {
                    editor.set_block_absolute(STONE_BRICKS, x, y, z, None, any);
                }
            }
            let stack = plan.stack((x, z));
            let clear = stack.len() == 1 && !plan.streets.contains(&(x, z));
            for &(ref c, net) in &stack {
                let rail = net == Net::Rail as usize;
                let portal = plan.portals.get(&(x, z)).copied();
                let top = plan.tops.get(&(x, z)).copied();
                let ceil = floor_above(&stack, c.y);
                carry(editor, x, z, c, clear, rail, portal, top, ceil);
            }
        }
    }
}

/// A street nobody could walk under a deck (less than two free blocks) is closed, not left a
/// slit. Runs after the villages, which lay their streets after the decks are built.
pub fn close_slits(editor: &mut WorldEditor, min_x: i32, max_x: i32, min_z: i32, max_z: i32) {
    let Some(plan) = plan() else {
        return;
    };
    for x in min_x..=max_x {
        for z in min_z..=max_z {
            // The deck or wall this column carries, by its highest level.
            let roads = plan.stack((x, z));
            let decks = roads
                .iter()
                .filter(|(c, _)| c.work != Work::Tunnel)
                .map(|(c, _)| c.y);
            let Some(high) = decks.chain(plan.walls.get(&(x, z)).map(|w| w.1)).max() else {
                continue;
            };
            let is =
                |y: i32, f: fn(Block) -> bool| editor.get_block_absolute(x, y, z).is_some_and(f);
            let Some(low) = (high - 8..=high - 2).rev().find(|&y| is(y, is_paint)) else {
                continue;
            };
            let deck = (low + 1..=high).find(|&y| is(y, |b| b == STONE_BRICKS));
            if let Some(deck) = deck.filter(|&d| d - low - 1 < 2) {
                for y in low + 1..deck {
                    editor.set_block_absolute(STONE_BRICKS, x, y, z, None, Some(&[]));
                }
            }
        }
    }
}

/// Takes crowns out of the room over the graded ways; runs after everything that plants.
pub fn clear_way(editor: &mut WorldEditor, min_x: i32, max_x: i32, min_z: i32, max_z: i32) {
    use crate::block_definitions::*;
    const CROWNS: &[Block] = &[
        OAK_LEAVES,
        BIRCH_LEAVES,
        SPRUCE_LEAVES,
        DARK_OAK_LEAVES,
        JUNGLE_LEAVES,
        ACACIA_LEAVES,
        CHERRY_LEAVES,
        MANGROVE_LEAVES,
        AZALEA_LEAVES,
        FLOWERING_AZALEA_LEAVES,
        OAK_LOG,
        BIRCH_LOG,
        SPRUCE_LOG,
        DARK_OAK_LOG,
        JUNGLE_LOG,
        ACACIA_LOG,
        CHERRY_LOG,
        MANGROVE_LOG,
    ];
    let Some(plan) = plan() else {
        return;
    };
    for x in min_x..=max_x {
        for z in min_z..=max_z {
            if plan.streets.contains(&(x, z)) {
                let y = editor.get_ground_level(x, z);
                for y in y + 1..=y + HEADROOM {
                    editor.set_block_absolute(AIR, x, y, z, Some(CROWNS), None);
                }
            }
            if let Some(&(y, rail)) = plan.approach.get(&(x, z)) {
                // Nothing stands in front of a mouth: no hill, wall, tree or slab.
                let height = if rail { RAIL_HEADROOM } else { HEADROOM };
                let cap = floor_above(&plan.stack((x, z)), y).map_or(i32::MAX, |f| f - 1);
                let first = y + 1;
                for y in y + 1..=(y + height).min(cap) {
                    let held = editor.get_block_absolute(x, y, z);
                    if !held.is_some_and(|b| is_rail_block(b) || y == first && is_paint(b)) {
                        editor.set_block_absolute(AIR, x, y, z, None, Some(&[]));
                    }
                }
                if rail {
                    let soil = [GRASS_BLOCK, DIRT, COARSE_DIRT];
                    editor.set_block_absolute(GRAVEL, x, y, z, Some(&soil), None);
                }
            }
            let stack = plan.stack((x, z));
            for &(c, net) in &stack {
                let rail = net == Net::Rail as usize;
                let height = if rail { RAIL_HEADROOM } else { HEADROOM };
                // up to the road above, if there is one
                let cap = floor_above(&stack, c.y).map_or(i32::MAX, |f| f - 1);
                let near = stack.iter().any(|(o, _)| o.y > c.y && o.y - c.y < LEVEL);
                if !near && matches!(c.work, Work::Ground | Work::Cutting | Work::Viaduct) {
                    // Nothing built or left lying in the way of who walks it.
                    for y in c.y + 1..=(c.y + 4).min(cap) {
                        let held = editor.get_block_absolute(x, y, z);
                        if !held.is_some_and(|b| is_rail_block(b) || y == c.y + 1 && is_paint(b)) {
                            editor.set_block_absolute(AIR, x, y, z, None, Some(&[WATER]));
                        }
                    }
                }
                for y in c.y + 1..=(c.y + height).min(cap) {
                    editor.set_block_absolute(AIR, x, y, z, Some(CROWNS), None);
                }
            }
        }
    }
}

/// A road's surface or paint. A road is laid level across from its centre line, so on the
/// lower side of a diagonal step it lies one above the column's Y and must not be cleared.
fn is_paint(b: Block) -> bool {
    matches!(
        b,
        GRAY_CONCRETE_POWDER | CYAN_TERRACOTTA | GRAY_CONCRETE | WHITE_CONCRETE | YELLOW_CONCRETE
    )
}

/// The deck, piers or tunnel of one road column; a pier stands only where nothing runs below.
#[allow(clippy::too_many_arguments)]
fn carry(
    editor: &mut WorldEditor,
    x: i32,
    z: i32,
    c: &Column,
    clear: bool,
    rail: bool,
    portal: Option<i32>,
    top: Option<i32>,
    ceil: Option<i32>,
) {
    let under = |y: i32| ceil.is_none_or(|f| y < f);
    let any: Option<&[crate::block_definitions::Block]> = Some(&[]);
    let edge = c.out > c.half - 0.5;
    match c.work {
        Work::Viaduct => {
            editor.set_block_absolute(STONE_BRICKS, x, c.y - 1, z, None, None);
            editor.set_block_absolute(STONE_BRICKS, x, c.y - 2, z, None, None);
            if edge {
                editor.set_block_absolute(STONE_BRICK_WALL, x, c.y + 1, z, None, None);
            }
            let foot = editor
                .terrain_level_exact(x, z)
                .map_or(c.y, |h| h.round() as i32);
            if clear && c.culvert && c.y - foot <= PASS_M as i32 / 2 {
                // A culvert over a stream: solid over an arch two blocks high.
                for y in foot + 3..c.y - 2 {
                    editor.set_block_absolute(STONE_BRICKS, x, y, z, None, None);
                }
            }
            // Nor in a street the net does not know, a village's: its surface says so.
            let street = (foot - 1..=foot + 1)
                .any(|y| editor.get_block_absolute(x, y, z).is_some_and(is_paint));
            if clear && !street && c.out <= 1.5 && f64::from(c.along) % PIER_EVERY < 3.0 {
                for y in foot - 3..c.y - 2 {
                    editor.set_block_absolute(STONE_BRICKS, x, y, z, None, any);
                }
            }
        }
        Work::Tunnel => {
            let shell = c.out > c.half + 0.5;
            // No wall of this bore across a road of another net.
            if shell && !clear {
                return;
            }
            let headroom = if rail { RAIL_HEADROOM } else { HEADROOM };
            editor.set_block_absolute(STONE, x, c.y - 1, z, None, None);
            for y in (c.y + 1..=c.y + headroom).filter(|&y| under(y)) {
                let block = if shell { STONE_BRICKS } else { AIR };
                // A tunnel is bored after the tracks are laid: they stay.
                if rail
                    && editor
                        .get_block_absolute(x, y, z)
                        .is_some_and(is_rail_block)
                {
                    continue;
                }
                let held = editor.get_block_absolute(x, y, z);
                if !shell && y == c.y + 1 && held.is_some_and(is_paint) {
                    continue;
                }
                editor.set_block_absolute(block, x, y, z, None, any);
            }
            let lamp = c.out <= 0.8 && f64::from(c.along) % 8.0 < 1.0;
            let roof = if lamp { SEA_LANTERN } else { STONE_BRICKS };
            if under(c.y + headroom + 1) {
                editor.set_block_absolute(roof, x, c.y + headroom + 1, z, None, any);
            }
            // The ground over the ceiling, without a hollow between them.
            let cover = top.unwrap_or(c.y).min(c.y + headroom + 1 + COVER);
            for y in (c.y + headroom + 2..=cover).filter(|&y| under(y)) {
                editor.set_block_absolute(STONE, x, y, z, None, any);
            }
            if let Some(top) = portal {
                for y in (c.y + headroom + 1..=top).filter(|&y| under(y)) {
                    editor.set_block_absolute(STONE_BRICKS, x, y, z, None, any);
                }
            }
            if shell {
                editor.set_block_absolute(STONE_BRICKS, x, c.y, z, None, any);
            } else {
                editor.set_block_absolute(STONE, x, c.y, z, None, None);
            }
        }
        // No road or track on open water or over a hole.
        Work::Ground | Work::Cutting => {
            editor.set_block_absolute(STONE_BRICKS, x, c.y, z, Some(&[WATER, AIR]), None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_next_world_does_not_keep_the_last_plan() {
        let mut ground = Ground::new_elevation_test(vec![vec![0.0; 101]; 101], 101, 101);
        let xzbbox = XZBBox::rect_from_xz_lengths(100.0, 100.0).unwrap();
        let road = |z: f64, h: f32| Stretch {
            ends: [(10.0, z), (90.0, z)],
            road: [h, h],
            ground: [0.0, 0.0],
            along: 0.0,
            half: 3,
            kind: COUNTRY,
        };
        let same = |a, b| (a, b);
        shape(&mut ground, &xzbbox, &[road(30.0, 5.0)], same, &[]);
        assert!(road_y(50, 30, None).is_some() && road_y(50, 70, None).is_none());
        shape(&mut ground, &xzbbox, &[road(70.0, 8.0)], same, &[]);
        assert!(road_y(50, 30, None).is_none() && road_y(50, 70, None).is_some());
        shape(&mut ground, &xzbbox, &[], same, &[]);
        assert!(road_y(50, 70, None).is_none());
        shape(&mut ground, &xzbbox, &[road(30.0, 5.0)], same, &[]);
        assert!(road_y(50, 30, None).is_some());
        shape(&mut ground, &xzbbox, &[], same, &[]);
    }

    #[test]
    fn a_record_reads_back() {
        let mut b = b"MGR3".to_vec();
        b.extend(1u32.to_le_bytes());
        for v in [10_000_000i32, -20_000_000, 10_000_500, -20_000_000] {
            b.extend(v.to_le_bytes());
        }
        for v in [30.0f32, 31.0, 20.0, 19.0, 160.0] {
            b.extend(v.to_le_bytes());
        }
        b.extend([5u8, COUNTRY]);
        let s = parse(&b).unwrap();
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].ends[0], (1.0, -2.0));
        assert_eq!((s[0].road, s[0].ground), ([30.0, 31.0], [20.0, 19.0]));
        assert_eq!((s[0].along, s[0].half, s[0].kind), (160.0, 5, COUNTRY));
        assert!(parse(&b[..b.len() - 1]).is_err());
    }

    #[test]
    fn only_a_narrow_stream_takes_a_culvert() {
        // A stream along z, `w` blocks wide, asked from one of its columns.
        let stream = |w: i32| narrow(move |dx, _| (0..w).contains(&dx));
        assert!(stream(1) && stream(CULVERT_M));
        assert!(!stream(CULVERT_M + 1) && !stream(39));
        assert!(!narrow(|_, _| true));
    }

    #[test]
    fn a_level_is_read_off_the_nearest_stretch() {
        let mut levels = Levels::default();
        levels.add([(0.0, 0.0), (100.0, 0.0)], [10.0, 20.0], 3.0);
        levels.add([(50.0, 2.0), (60.0, 2.0)], [40.0, 40.0], 3.0);
        assert_eq!(levels.at(0, 0), Some(10));
        assert_eq!(levels.at(55, 2), Some(40));
        assert_eq!(levels.at(99, -1), Some(20));
        assert_eq!(levels.at(99, 30), None);
    }

    #[test]
    fn the_work_follows_the_height_over_the_ground() {
        assert_eq!(work_for(0.0, false, false), Work::Ground);
        assert_eq!(work_for(-6.0, false, false), Work::Ground);
        assert_eq!(work_for(6.5, false, false), Work::Viaduct);
        assert_eq!(work_for(2.0, true, false), Work::Viaduct);
        assert_eq!(work_for(-9.0, false, false), Work::Cutting);
        assert_eq!(work_for(-15.0, false, false), Work::Tunnel);
        assert_eq!(work_for(9.0, false, true), Work::Ground);
        assert_eq!(work_for(-9.0, false, true), Work::Cutting);
        assert_eq!(net_of(Some("motorway_link")), Some(Net::Motorway));
        assert_eq!(net_of(Some("tertiary")), Some(Net::Country));
        assert_eq!(net_of(Some("residential")), None);
    }
}
