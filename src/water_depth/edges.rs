//! Built edges of rivers and canals (`--regional-style on`): which kind of edge a stretch has,
//! and how high its bank stands over the water.
//!
//! The elevation pass draws the land beside water down to the water, against the houses a
//! surface model sees as ground. In a town that leaves the river at street level. Here the
//! ground beside a built edge goes back up, a few blocks over the water at the edge and out on
//! an even slope: the water keeps its level, so a reach stays level with what it runs into, and
//! streets, houses and bridges are drawn on the ground as it is then.
//!
//! Every decision counts what lies within `WINDOW` world cells of a bank (`WIDTH` for the width of
//! the water), asks the cells next to its own and reaches `CONE` blocks from there: with `RIM`
//! 95 blocks at most, inside the 96 a One World job sees past its edge.

mod build;
mod deposits;
mod lined;
mod locks;
mod portals;
mod shore;
#[cfg(test)]
mod tests;
mod widen;

pub(super) use build::build;

use super::quays::{is_laid, is_wall, whole};
use super::BigWaterField;
use crate::block_definitions::*;
use crate::climate::Climate;
use crate::coordinate_system::cartesian::{XZBBox, XZPoint};
use crate::element_processing::bridges::is_bridge_way;
use crate::element_processing::waterways::{is_channel, ChannelShape};
use crate::ground::Ground;
use crate::land_cover::area_channels::{MARK, NAME};
use crate::land_cover::osm_land_override::{
    fill_rings, get_bit, is_building, is_ring_closed, land_line_half_width, over_water_half_width,
    relation_rings, stamp_channel, stamp_line,
};
use crate::osm_parser::{ProcessedElement, ProcessedNode};
use fnv::FnvHashSet;
use rayon::prelude::*;
use std::collections::{BinaryHeap, HashMap};

/// Side of the world cells evidence is counted in, and how many of them around a bank count.
const CELL: i32 = 16;
const WINDOW: i32 = 1;
/// The same for how wide the water is: the middle of a ship canal lies further from its bank.
const WIDTH: i32 = 2;
/// How far from the water the raised ground reaches at most, in blocks.
const CONE: f32 = 28.0;
/// Blocks beside the edge that are level with it, and how much the ground falls from there on.
const FLAT: f32 = 8.0;
const FALL: f32 = 1.0 / 9.0;
/// How far into the water an edge's kind reaches: past the middle of any channel.
const BAND: u8 = 48;
/// How far the land cover's water runs past a mapped one and still counts as it, in blocks.
const RIM: usize = 4;
/// How near a street or a path has to be for a rail, in blocks.
const WALKED: u8 = 8;
/// Half the width of the notch in a flood channel, in blocks.
const NOTCH: f32 = 2.0;
/// How far past the water between built edges the level goes on being evened, in blocks.
const LEVEL: u8 = 24;
/// A street, square or house this close to the water makes the bank a built one, in blocks.
const BESIDE: u8 = 10;
/// Dry steps from the water at which the height data are asked for the bank's true height.
const SAMPLED: std::ops::RangeInclusive<u8> = 5..=16;

/// Water this much over the middle of its channel is a fall, not a bank mapped as water.
const MAX_CUT: i32 = 8;

const AROUND: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
const RING: [(i32, i32); 8] = [
    (1, 0),
    (-1, 0),
    (0, 1),
    (0, -1),
    (1, 1),
    (1, -1),
    (-1, 1),
    (-1, -1),
];

/// What an edge is built like.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub(crate) enum Kind {
    /// Left as it is.
    Natural = 0,
    /// A stream or small river of a village or an old town, in a stone bed.
    Brook,
    /// A canal in the country: a stone rim, a towpath.
    Towpath,
    /// A canal dug through dry land or a ditch of a polder, with banks of earth.
    Ditch,
    /// A ship canal in the country, with stone slopes.
    Ship,
    /// A town canal or basin between straight walls.
    Canal,
    /// A river of a city between stone quays.
    Quay,
    /// A small river of a city in a concrete channel with steep sides.
    Channel,
    /// A wide flood channel, all concrete and nearly dry.
    Flood,
    /// A lock's chamber.
    Lock,
    /// A small slow river boats go on, between lawns: its banks stay, its bed is gentle.
    Lawn,
}

impl Kind {
    const ALL: [Kind; 11] = [
        Kind::Natural,
        Kind::Brook,
        Kind::Towpath,
        Kind::Ditch,
        Kind::Ship,
        Kind::Canal,
        Kind::Quay,
        Kind::Channel,
        Kind::Flood,
        Kind::Lock,
        Kind::Lawn,
    ];

    fn of(code: u8) -> Kind {
        Kind::ALL[usize::from(code)]
    }

    /// Whether the sides go down in steps, not straight.
    fn sloped(self) -> bool {
        matches!(self, Kind::Ship | Kind::Channel | Kind::Flood)
    }

    /// Water under the surface block, all across; None leaves the bed as it is.
    fn depth(self) -> Option<u8> {
        match self {
            Kind::Natural | Kind::Quay | Kind::Ship => None,
            Kind::Flood | Kind::Brook | Kind::Towpath | Kind::Ditch => Some(1),
            Kind::Canal | Kind::Channel | Kind::Lock | Kind::Lawn => Some(2),
        }
    }

    /// Whether the bed is bare concrete, with nothing growing on it.
    fn bare(self) -> bool {
        matches!(self, Kind::Channel | Kind::Flood | Kind::Lock)
    }
}

/// The most blocks a bank counts as over its water, however high the land is.
const HIGHEST: i32 = 5;

/// What the map says a water is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
enum Flow {
    Unknown = 0,
    Sea,
    Still,
    Brook,
    River,
    Canal,
    /// A narrow, long water with no name at all, as between the fields of a polder. Never
    /// tallied: `named` gives it.
    Ditch,
}
const FLOWS: usize = 6;

fn flow_of(tags: &HashMap<String, String>) -> Option<Flow> {
    let tag = |k: &str| tags.get(k).map(String::as_str);
    match tag("waterway").or(tag(MARK)) {
        Some("river" | "fairway" | "flowline" | "riverbank") => return Some(Flow::River),
        Some("canal") => return Some(Flow::Canal),
        Some("dock") => return Some(Flow::Sea),
        Some(_) => return Some(Flow::Brook),
        None => {}
    }
    Some(match tag("water") {
        Some("no") => return None,
        Some("river" | "rapids") => Flow::River,
        Some("canal" | "lock") => Flow::Canal,
        Some("stream" | "ditch" | "drain") => Flow::Brook,
        Some("harbour" | "bay" | "sea" | "dock" | "marina") => Flow::Sea,
        Some(_) => Flow::Still,
        None => match (tag("natural"), tag("landuse")) {
            (Some("bay"), _) => Flow::Sea,
            _ if tag("harbour") == Some("yes") => Flow::Sea,
            (Some("water"), _) => Flow::Unknown,
            (_, Some("reservoir")) => Flow::Still,
            _ => return None,
        },
    })
}

/// The kind of water the map names no kind of: that of the line through it, else a river where
/// it is long for its width, and the sea's where it is no higher than that. Water only the land
/// cover has, `area` 0, goes by the same, and by the sea near by.
fn named(lines: &[u32; FLOWS], area: f64, half: f64, tidal: bool) -> Flow {
    let of = |f: Flow| lines[f as usize];
    if of(Flow::Canal).max(of(Flow::River)) > 0 {
        return if of(Flow::Canal) > of(Flow::River) {
            Flow::Canal
        } else {
            Flow::River
        };
    }
    if area > 0.0 && area < 12.0 * half * half {
        Flow::Still
    } else if area > 0.0 && half <= 6.0 {
        Flow::Ditch
    } else if tidal || area == 0.0 && of(Flow::Sea) > 0 {
        Flow::Sea
    } else {
        Flow::River
    }
}

/// What lies round a stretch of bank.
#[derive(Clone, Copy, Debug)]
struct Evidence {
    flow: Flow,
    /// Share of the dry ground under buildings.
    built: f64,
    /// Share of it the land cover calls built up.
    urban: f64,
    /// Share of it under the carriageways of streets.
    streets: f64,
    /// Share of the bank with a street, a square or a house beside it.
    beside: f64,
    /// Share of the bank with a mapped wall or quay on it.
    walled: f64,
    /// Half the water's width, in blocks.
    half: f64,
    /// How high the height data have the bank over the water, in blocks; NaN unknown.
    rise: f64,
    /// Tagged as lined with concrete, or known to be.
    concrete: bool,
    /// Beside a bed the map has as dry most of the year.
    seasonal: bool,
    lock: bool,
    /// Boats go on it.
    boats: bool,
    /// A desert or a steppe, and any climate with months of low water.
    dry: bool,
    low: bool,
}

/// The kind of an edge, and how many blocks its top stands over the water.
fn decide(e: &Evidence) -> (Kind, u8) {
    // The data count within what the kind can be: a surface model has houses and trees in it.
    let drop = |least: f64, most: f64| {
        let rise = if e.rise.is_nan() { least } else { e.rise };
        rise.round().clamp(least, most) as u8
    };
    let village = e.built >= 0.07 && e.beside >= 0.3;
    // Squares and wide streets by a river have few houses, but no country round them.
    let town =
        e.built >= 0.14 && e.beside >= 0.3 || e.urban >= 0.55 && e.beside >= 0.5 || e.walled >= 0.5;
    // Measured: 0.24 to 0.6 along the Dambovita and the Cheonggyecheon, mostly under it in villages.
    let boulevards = e.streets >= 0.24 && e.beside >= 0.5;
    if e.lock {
        return (Kind::Lock, 2);
    }
    match e.flow {
        // A concrete bed only where the map says concrete: a river that is merely low for months
        // keeps its bed, or it reads as a slab with no water. A small one between the wide
        // streets of a city is a channel with water in it, a wide one a flood channel.
        Flow::River if e.seasonal && (town || e.concrete) && e.half >= 5.0 => {
            (Kind::Flood, drop(4.0, 5.0))
        }
        // Lined, and dry for months by the climate and by its width: a flood channel too. Any
        // other lined river stands full between its walls.
        Flow::River if e.concrete && e.low && e.half >= 21.0 => (Kind::Flood, drop(4.0, 5.0)),
        Flow::River if e.concrete => (Kind::Channel, 2),
        // Not lined: stone quays between the streets. A village's river, or one between the
        // houses of an old town, runs between walls of stone.
        // A river that lies as low as its lawns is a village's, however wide its streets.
        Flow::River if boulevards && e.half <= 20.0 && (e.half > 12.0 || e.rise >= 1.5) => {
            (Kind::Quay, drop(2.0, 3.0))
        }
        Flow::River if (village || town) && e.half <= 12.0 => (Kind::Brook, 1),
        Flow::River if town => (Kind::Quay, drop(2.0, 3.0)),
        // The town canal's even bed is for canals: on a wide one it reads as a flat slab.
        Flow::Canal if town && e.half >= 20.0 => (Kind::Quay, drop(1.0, 2.0)),
        // One block: two raise the street beside it above the eye of who walks there.
        Flow::Canal if town => (Kind::Canal, 1),
        Flow::Canal if e.half >= 20.0 => (Kind::Ship, drop(1.0, 3.0)),
        Flow::Canal if e.dry => (Kind::Ditch, 1),
        Flow::Canal => (Kind::Towpath, 1),
        Flow::Ditch if town => (Kind::Canal, 1),
        Flow::Ditch => (Kind::Ditch, 1),
        Flow::Sea if town => (Kind::Quay, 1),
        Flow::Brook if (village || town) && e.half >= 1.0 => (Kind::Brook, 1),
        Flow::River if e.boats && e.half <= 14.0 => (Kind::Lawn, 0),
        _ => (Kind::Natural, 0),
    }
}

/// What a wall is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Look {
    pub(super) wall: Block,
    pub(super) cap: Block,
    pub(super) rail: Block,
}

fn look_of(kind: Kind, country: Option<&str>) -> Look {
    let stone = Look {
        wall: STONE_BRICKS,
        cap: POLISHED_ANDESITE,
        rail: STONE_BRICK_WALL,
    };
    let concrete = Look {
        wall: SMOOTH_STONE,
        cap: SMOOTH_STONE,
        rail: IRON_BARS,
    };
    match kind {
        Kind::Channel | Kind::Flood | Kind::Lock => concrete,
        Kind::Quay | Kind::Canal => match country {
            Some("NL" | "GB" | "DE" | "DK" | "BE" | "IE" | "IT") if kind == Kind::Canal => Look {
                wall: BRICK,
                cap: SMOOTH_STONE,
                rail: IRON_BARS,
            },
            Some("JP" | "KR" | "US" | "CA" | "AU") => concrete,
            _ => Look {
                rail: if kind == Kind::Canal {
                    IRON_BARS
                } else {
                    stone.rail
                },
                ..stone
            },
        },
        Kind::Brook => Look {
            wall: COBBLESTONE,
            cap: COBBLESTONE,
            rail: COBBLESTONE_WALL,
        },
        _ => stone,
    }
}

/// One column at or in the water.
#[derive(Clone, Copy, Default)]
struct Cell {
    /// `Kind` of the edge, on the bank and in the water beside it.
    kind: u8,
    /// Blocks the bank stands over the water.
    drop: u8,
    /// Blocks from the bank, 0 on it.
    step: u8,
    /// The sides go down in steps into the water, which has the width for it.
    slope: bool,
    /// Wide enough for a walk at the foot of the wall, or for a ship lock.
    wide: bool,
    /// The middle of a flood channel, where the little water runs.
    thread: bool,
    /// The inner side of a bend, where a river leaves what it carries.
    inner: bool,
    /// People walk along this bank: a street or a path runs beside it, not on it.
    walk: bool,
}

pub(crate) struct Edges {
    min: (i32, i32),
    width: usize,
    cells: Vec<Cell>,
    /// The country of each world cell of `CELL` with a bank.
    looks: HashMap<(i32, i32), Option<&'static str>>,
    /// Water columns that are a lock's gates, and those between them.
    gates: FnvHashSet<(i32, i32)>,
    chambers: FnvHashSet<(i32, i32)>,
    /// Where water goes underground.
    mouths: portals::Mouths,
    /// The beds laid from their river line, and the dams above them.
    laid: Option<lined::Lined>,
}

/// What a lock's chamber has beside it: land and its level, its own water, or the canal's.
enum Beside {
    Land(i32),
    Chamber(i32),
    Canal,
}

#[derive(Clone, Default)]
struct Tally {
    banks: u32,
    beside: u32,
    walled: u32,
    concrete: u32,
    seasonal: u32,
    boats: bool,
    lock: u32,
    /// The farthest from the shore, in DT units.
    deep: u8,
    /// Water columns, and the biggest mapped area of water with no word on its kind.
    wet: u32,
    area: f64,
    rises: Vec<f32>,
}

/// The kind of a water line, of one left out for the area it runs through too.
fn line_of(tags: &HashMap<String, String>) -> Option<&str> {
    tags.get(MARK).or(tags.get("waterway")).map(String::as_str)
}

fn is_carriageway(highway: &str) -> bool {
    !matches!(
        highway,
        "footway"
            | "pedestrian"
            | "path"
            | "steps"
            | "cycleway"
            | "track"
            | "bridleway"
            | "corridor"
            | "platform"
    )
}

/// Lined channels the map does not tag: name, latitude, longitude and how many kilometres round
/// that. Their upper courses in the country are natural and lie outside.
const KNOWN: [(&str, f64, f64, f64); 5] = [
    ("Dâmbovița", 44.430, 26.095, 8.0),
    ("Los Angeles River", 34.000, -118.220, 32.0),
    ("청계천", 37.569, 127.010, 6.0),
    ("目黒川", 35.640, 139.700, 6.0),
    ("神田川", 35.700, 139.710, 14.0),
];

/// Whether the map says a channel is lined, or it is a known one. `here` is the middle of the
/// job, in degrees.
fn is_concrete(tags: &HashMap<String, String>, here: (f64, f64)) -> bool {
    let is = |k: &str, v: &str| tags.get(k).is_some_and(|t| t == v);
    let known = |&(name, lat, lon, km): &(&str, f64, f64, f64)| {
        let east = (here.1 - lon) * lat.to_radians().cos();
        (is("name", name) || is(NAME, name)) && (here.0 - lat).hypot(east) * 111.2 <= km
    };
    is("lining", "concrete")
        || is("surface", "concrete")
        || is("material", "concrete")
        || KNOWN.iter().any(known)
}

/// A river's bed that is dry most of the year, beside or round the little water that stays.
fn is_seasonal(tags: &HashMap<String, String>) -> bool {
    let yes = |k: &str| tags.get(k).is_some_and(|t| t == "yes");
    yes("intermittent") && tags.get("water").is_some_and(|t| t == "river")
}

/// Half the width, in blocks, under which a mapped water gets no built edge.
const NARROW: i32 = 5;

/// Land with water on both sides within this many blocks is too thin for a built edge.
const THIN: i32 = 5;

/// Blocks along a waterway the fall is measured over, and the fall that makes it steep.
const STEEP_OVER: usize = 60;
const STEEP_FALL: f64 = 0.6;
/// How far round a steep stretch of the line no edge is built.
const STEEP_REACH: i32 = 32;

/// The ground round every stretch of river or stream falling more than 1 in 100. Canals, drains,
/// ditches and the `lined` channels are built whatever they fall.
fn steep_reaches(
    elements: &[ProcessedElement],
    channels: ChannelShape,
    map: &crate::land_cover::osm_land_override::GridMap,
    area: &XZBBox,
    lined: impl Fn(&HashMap<String, String>, i32, i32) -> bool,
    height: impl Fn(i32, i32) -> f64,
) -> Vec<u64> {
    let mut bits = vec![0u64; (map.width * map.height).div_ceil(64)];
    for element in elements {
        let ProcessedElement::Way(way) = element else {
            continue;
        };
        let Some(line) = line_of(&way.tags) else {
            continue;
        };
        if matches!(line, "canal" | "drain" | "ditch") {
            continue;
        }
        // A point every block along the line, inside the area.
        let mut points: Vec<ProcessedNode> = Vec::new();
        for pair in way.nodes.windows(2) {
            let (dx, dz) = (pair[1].x - pair[0].x, pair[1].z - pair[0].z);
            let n = dx.abs().max(dz.abs()).max(1);
            for k in 0..n {
                let (x, z) = (pair[0].x + dx * k / n, pair[0].z + dz * k / n);
                if (area.min_x()..=area.max_x()).contains(&x)
                    && (area.min_z()..=area.max_z()).contains(&z)
                {
                    points.push(ProcessedNode {
                        x,
                        z,
                        ..pair[0].clone()
                    });
                }
            }
        }
        let high: Vec<f64> = points.iter().map(|p| height(p.x, p.z)).collect();
        let reach = channels.width(line, &way.tags) / 2 + STEEP_REACH;
        for from in (0..points.len().saturating_sub(STEEP_OVER)).step_by(10) {
            if !lined(&way.tags, points[from].x, points[from].z)
                && (high[from] - high[from + STEEP_OVER]).abs() > STEEP_FALL
            {
                stamp_line(
                    &mut bits,
                    &points[from..=from + STEEP_OVER],
                    reach,
                    map,
                    area,
                );
            }
        }
    }
    bits
}

fn is_lock(tags: &HashMap<String, String>) -> bool {
    tags.get("lock").is_some_and(|v| v != "no") || tags.get("water").is_some_and(|v| v == "lock")
}

impl Edges {
    fn index(&self, x: i32, z: i32) -> Option<usize> {
        let (i, j) = (x - self.min.0, z - self.min.1);
        (i >= 0 && j >= 0 && (i as usize) < self.width)
            .then(|| j as usize * self.width + i as usize)
            .filter(|&i| i < self.cells.len())
    }

    fn at(&self, x: i32, z: i32) -> Cell {
        self.index(x, z).map_or(Cell::default(), |i| self.cells[i])
    }

    /// Whether this column is a built bank.
    pub(super) fn is_bank(&self, x: i32, z: i32) -> bool {
        let c = self.at(x, z);
        c.kind != 0 && c.kind != Kind::Lawn as u8 && c.step == 0
    }

    /// Whether the water here lies in a bare channel, where nothing grows.
    pub(super) fn is_bare(&self, x: i32, z: i32) -> bool {
        Kind::of(self.at(x, z).kind).bare()
    }

    /// The bed's depth in the water here, if the kind of the edge sets it.
    pub(super) fn depth(&self, x: i32, z: i32) -> Option<u8> {
        let c = self.at(x, z);
        let deep = (c.step > 0).then(|| Kind::of(c.kind).depth()).flatten()?;
        // A lawn's river deepens from its bank.
        Some(match Kind::of(c.kind) {
            Kind::Lawn => deep.min(c.step - 1),
            _ => deep,
        })
    }

    /// Blocks a column of a laid bed lies inside the even foot of its bank.
    fn inside(&self, x: i32, z: i32) -> Option<f32> {
        let (laid, i) = (self.laid.as_ref()?, self.index(x, z)?);
        (laid.level[i] != i32::MAX).then(|| laid.inside[i])
    }

    fn look(&self, x: i32, z: i32, kind: Kind) -> Look {
        let cell = (x.div_euclid(CELL), z.div_euclid(CELL));
        look_of(kind, self.looks.get(&cell).copied().flatten())
    }

    /// Finds the built edges and raises the ground beside them. `field` is the water as the
    /// ground has it so far, `geo` the latitude and longitude of a column. A `plan` tells where the
    /// edges are and leaves the ground as it is.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn raise(
        ground: &mut Ground,
        field: &BigWaterField,
        elements: &[ProcessedElement],
        area: &XZBBox,
        channels: ChannelShape,
        geo: impl Fn(i32, i32) -> (f64, f64),
        laid: Option<lined::Lined>,
        drawing: Drawing,
        plan: bool,
    ) -> Option<Self> {
        let map = whole(area);
        let (w, h) = (map.width, map.height);
        // Only where a cell is a block.
        if ground.height_grid() != Some((w, h)) || field.dist.iter().all(|&d| d == 0) {
            return None;
        }
        let here = middle_of(area, &geo);
        let Drawing {
            houses,
            paving,
            walls,
            mut concrete,
            mut locks,
            middle,
            roads,
            mut seasonal,
            boats,
            mut flow,
            mut drawn,
            areas,
            plain,
        } = drawing;

        // The whole of a bed that was laid is lined, however far from its line.
        if let Some(lined) = &laid {
            for i in (0..w * h).filter(|&i| lined.level[i] != i32::MAX) {
                concrete[i / 64] |= 1 << (i % 64);
            }
        }
        let (x0, z0) = (map.min_x, map.min_z);
        let xz = |i: usize| (x0 + (i % w) as i32, z0 + (i / w) as i32);
        // The field's distances in the grid of the area.
        let mut from_shore = vec![0u8; w * h];
        for (r, row) in field.dist.chunks(field.width.max(1)).enumerate() {
            let at = (field.min_z - z0) as usize + r;
            let from = at * w + (field.min_x - x0) as usize;
            from_shore[from..from + row.len()].copy_from_slice(row);
        }
        let dist = |i: usize| from_shore[i];
        let near = |i: usize, (dx, dz): (i32, i32)| {
            let (x, z) = ((i % w) as i32 + dx, (i / w) as i32 + dz);
            (x >= 0 && z >= 0 && (x as usize) < w && (z as usize) < h)
                .then(|| z as usize * w + x as usize)
        };
        // The rim the land cover adds to a mapped water is that water's.
        for _ in 0..RIM {
            let rim: Vec<(usize, u8)> = (0..w * h)
                .into_par_iter()
                .filter(|&i| flow[i] == 0 && dist(i) > 0)
                .filter_map(|i| {
                    let beside = AROUND.iter().filter_map(|&d| near(i, d)).map(|j| flow[j]);
                    beside.filter(|&f| f != 0).max().map(|f| (i, f))
                })
                .collect();
            for bits in [&mut concrete, &mut locks, &mut seasonal] {
                let set = |&i: &usize| {
                    AROUND
                        .iter()
                        .filter_map(|&d| near(i, d))
                        .any(|j| get_bit(bits, j))
                };
                let more: Vec<usize> = rim.iter().map(|r| r.0).filter(set).collect();
                more.iter().for_each(|i| bits[i / 64] |= 1 << (i % 64));
            }
            rim.iter().for_each(|&(i, f)| flow[i] = f);
        }
        // What the map has as water and the field has not is land: a path, a house, a lock's side.
        // Where that is raised, no fill draws water (`Ground::is_built_bank`). But a stream's own
        // line, too steep or too narrow for the field, keeps its ground and with it its water.
        // A built edge steps back from mapped water and never fills it; a house over it stays.
        for (k, d) in drawn.iter_mut().enumerate() {
            *d |= areas[k] & !houses[k];
        }
        let line = |i: usize| get_bit(&drawn, i);
        let wet: Vec<bool> = (0..w * h)
            .into_par_iter()
            .map(|i| dist(i) > 0 || line(i))
            .collect();
        let own = |i: usize| ground.water_level(XZPoint::new((i % w) as i32, (i / w) as i32));
        let mut levels = level_across(field, own, (x0, z0), (w, h));
        if let Some(lined) = &laid {
            let laid = levels
                .iter_mut()
                .zip(&lined.level)
                .filter(|(_, &y)| y != i32::MAX);
            laid.for_each(|(to, &y)| *to = y);
        }
        let level = |i: usize| levels[i];

        let gates = locks::gates(elements, field, area);
        for (x, z) in locks::chambers(&gates, field) {
            let i = (z - z0) as usize * w + (x - x0) as usize;
            locks[i / 64] |= 1 << (i % 64);
        }

        // The banks, with the water beside each: its flow, and the lowest level.
        let bank = |i: usize| {
            let beside = || {
                AROUND
                    .iter()
                    .filter_map(|&d| near(i, d))
                    .filter(|&j| dist(j) > 0)
            };
            let low = beside().map(level).min()?;
            let known = beside()
                .map(|j| flow[j])
                .filter(|&f| f != 0 && f != MAPPED)
                .max();
            let inland = |j: usize| {
                let (x, z) = xz(j);
                ground.inland_water_mapped(XZPoint::new(x - x0, z - z0))
            };
            let guess = if beside().any(|j| flow[j] == MAPPED || inland(j)) {
                Flow::Unknown
            } else {
                Flow::Sea
            };
            Some((i as u32, known.unwrap_or(guess as u8), low))
        };
        let banks: Vec<(u32, u8, i32)> = (0..w * h)
            .into_par_iter()
            .filter(|&i| !wet[i])
            .filter_map(bank)
            .collect();
        if banks.is_empty() {
            return None;
        }

        // A falling natural water keeps its own banks and bed: a lined form of it runs dry.
        let own_bed = |tags: &HashMap<String, String>, x: i32, z: i32| {
            is_concrete(tags, here)
                || laid
                    .as_ref()
                    .is_some_and(|l| l.level[(z - z0) as usize * w + (x - x0) as usize] != i32::MAX)
        };
        let steep = steep_reaches(elements, channels, &map, area, own_bed, |x, z| {
            ground.level_exact(XZPoint::new(x - x0, z - z0))
        });

        let beside_bit = |bits: &[u64], i: usize| {
            AROUND
                .iter()
                .filter_map(|&d| near(i, d))
                .any(|j| get_bit(bits, j))
        };

        // Evidence, by world cell and flow.
        let hard = |i: usize| get_bit(&houses, i) || get_bit(&paving, i);
        let to_hard = steps(w, h, (0..w * h).filter(|&i| hard(i)), BESIDE + 1, |_| true);
        let lattice = |i: usize| {
            let (x, z) = xz(i);
            (
                x.div_euclid(CELL) - x0.div_euclid(CELL),
                z.div_euclid(CELL) - z0.div_euclid(CELL),
            )
        };
        let (lw, lh) = lattice(w * h - 1);
        let (lw, lh) = (lw + 1, lh + 1);
        let mut tallies = vec![Tally::default(); (lw * lh) as usize * FLOWS];
        let slot = |i: usize, f: u8| {
            let (a, b) = lattice(i);
            (b * lw + a) as usize * FLOWS + usize::from(f)
        };
        for &(i, f, _) in &banks {
            let i = i as usize;
            let t = &mut tallies[slot(i, f)];
            t.banks += 1;
            t.beside += u32::from(to_hard[i] <= BESIDE);
            t.walled += u32::from(get_bit(&walls, i));
            t.concrete += u32::from(beside_bit(&concrete, i));
            t.seasonal += u32::from(beside_bit(&seasonal, i));
            t.lock += u32::from(beside_bit(&locks, i));
        }
        // The columns of a band of lattice cells.
        let band = |b: usize| {
            let first = (b as i32 + z0.div_euclid(CELL)) * CELL - z0;
            let rows = first.max(0) as usize..((first + CELL) as usize).min(h);
            rows.start * w..rows.end * w
        };
        let rows = tallies.par_chunks_mut(lw as usize * FLOWS).enumerate();
        rows.for_each(|(b, row)| {
            for i in band(b).filter(|&i| dist(i) > 0) {
                let f = if flow[i] == MAPPED { 0 } else { flow[i] };
                let at = XZPoint::new((i % w) as i32, (i / w) as i32);
                let f = if f == 0 && !ground.inland_water_mapped(at) {
                    Flow::Sea as u8
                } else {
                    f
                };
                let t = &mut row[lattice(i).0 as usize * FLOWS + usize::from(f)];
                t.deep = t.deep.max(dist(i));
                t.wet += 1;
                t.boats |= get_bit(&boats, i);
            }
        });
        for (bits, size) in &plain {
            for (k, &word) in bits.iter().enumerate().filter(|b| *b.1 != 0) {
                for bit in (0..64).filter(|b| word >> b & 1 != 0) {
                    let t = &mut tallies[slot(k * 64 + bit, 0)];
                    t.area = t.area.max(*size);
                }
            }
        }
        // The land and its houses, for how much of a town it is.
        let mut land = vec![[0u32; 4]; (lw * lh) as usize];
        let rows = land.par_chunks_mut(lw as usize).enumerate();
        rows.for_each(|(b, row)| {
            for i in band(b).filter(|&i| dist(i) == 0) {
                let l = &mut row[lattice(i).0 as usize];
                let cover = ground.cover_class(XZPoint::new((i % w) as i32, (i / w) as i32));
                l[0] += u32::from(get_bit(&houses, i));
                l[1] += 1;
                l[3] += u32::from(get_bit(&roads, i));
                l[2] += u32::from(cover == crate::land_cover::LC_BUILT_UP);
            }
        });
        sample_rises(
            ground,
            &banks,
            (w, h),
            &wet,
            |i| get_bit(&houses, i),
            channels.scale,
            |i, f, rise| {
                tallies[slot(i, f)].rises.push(rise);
            },
        );

        let mut decided: HashMap<(i32, i32, u8), (Kind, u8, f64)> = HashMap::new();
        let mut looks = HashMap::new();
        let sea = ground.sea_surface_max_y();
        for &(i, f, low) in &banks {
            let (a, b) = lattice(i as usize);
            decided.entry((a, b, f)).or_insert_with(|| {
                let mut sum = Tally::default();
                let (mut dry, mut lines) = ([0u32; 4], [0u32; FLOWS]);
                for q in (b - WINDOW).max(0)..=(b + WINDOW).min(lh - 1) {
                    for p in (a - WINDOW).max(0)..=(a + WINDOW).min(lw - 1) {
                        let t = &tallies[(q * lw + p) as usize * FLOWS + usize::from(f)];
                        sum.banks += t.banks;
                        sum.beside += t.beside;
                        sum.walled += t.walled;
                        sum.concrete += t.concrete;
                        sum.seasonal += t.seasonal;
                        sum.lock += t.lock * u32::from(p.abs_diff(a) <= 1 && q.abs_diff(b) <= 1);
                        sum.rises.extend(&t.rises);
                        sum.area = sum.area.max(t.area);
                        let l = land[(q * lw + p) as usize];
                        dry = std::array::from_fn(|k| dry[k] + l[k]);
                        for (n, t) in lines
                            .iter_mut()
                            .zip(&tallies[(q * lw + p) as usize * FLOWS..])
                        {
                            *n += t.wet;
                        }
                    }
                }
                for q in (b - WIDTH).max(0)..=(b + WIDTH).min(lh - 1) {
                    for p in (a - WIDTH).max(0)..=(a + WIDTH).min(lw - 1) {
                        let t = &tallies[(q * lw + p) as usize * FLOWS + usize::from(f)];
                        sum.deep = sum.deep.max(t.deep);
                        sum.boats |= t.boats;
                    }
                }
                let world = (a + x0.div_euclid(CELL), b + z0.div_euclid(CELL));
                let middle = (world.0 * CELL + CELL / 2, world.1 * CELL + CELL / 2);
                let (lat, lon) = geo(middle.0, middle.1);
                looks
                    .entry(world)
                    .or_insert_with(|| crate::country::of_place(lat, lon));
                let share = |n: u32| f64::from(n) / f64::from(sum.banks.max(1));
                let at = XZPoint::new((middle.0 - x0).max(0), (middle.1 - z0).max(0));
                let half = f64::from(sum.deep) / 3.0;
                let flow = [
                    Flow::Unknown,
                    Flow::Sea,
                    Flow::Still,
                    Flow::Brook,
                    Flow::River,
                    Flow::Canal,
                ][usize::from(f)];
                let evidence = Evidence {
                    flow: if flow == Flow::Unknown {
                        named(&lines, sum.area, half, sea.is_some_and(|y| low <= y))
                    } else {
                        flow
                    },
                    built: f64::from(dry[0]) / f64::from(dry[1].max(1)),
                    urban: f64::from(dry[2]) / f64::from(dry[1].max(1)),
                    streets: f64::from(dry[3]) / f64::from(dry[1].max(1)),
                    beside: share(sum.beside),
                    walled: share(sum.walled),
                    half,
                    rise: quarter(&mut sum.rises),
                    concrete: share(sum.concrete) > 0.5,
                    seasonal: share(sum.seasonal) > 0.3,
                    lock: sum.lock > 0,
                    boats: sum.boats,
                    dry: matches!(
                        ground.climate_at(at),
                        Climate::HotDesert | Climate::ColdDesert | Climate::HotSteppe
                    ),
                    low: crate::climate::runs_dry(lat, lon),
                };
                let out = decide(&evidence);
                if std::env::var_os("MW_EDGE_REPORT").is_some() {
                    let by = match flow {
                        Flow::Unknown => "shape",
                        _ => "tag",
                    };
                    eprintln!(
                        "EDGE {} {} {out:?} {evidence:?} by {by}",
                        middle.0, middle.1
                    );
                }
                (out.0, out.1, evidence.half)
            });
        }

        // Each cell takes what most of the bank around it is, so no kind changes to and fro.
        let settled: HashMap<(i32, i32, u8), (Kind, u8, f64)> = decided
            .iter()
            .map(|(&(a, b, f), &own)| {
                let mut votes = [0u32; Kind::ALL.len()];
                let mut drops = [0u8; Kind::ALL.len()];
                for (p, q) in (-1..=1).flat_map(|q| (-1..=1).map(move |p| (a + p, b + q))) {
                    let Some(&(kind, drop, _)) = decided.get(&(p, q, f)) else {
                        continue;
                    };
                    if kind != Kind::Lock {
                        votes[kind as usize] +=
                            tallies[(q * lw + p) as usize * FLOWS + usize::from(f)].banks;
                        drops[kind as usize] = drops[kind as usize].max(drop);
                    }
                }
                let most = (0..votes.len()).max_by_key(|&k| (votes[k], k)).unwrap_or(0);
                let kept = own.0 == Kind::Lock || votes[most] == 0;
                (
                    (a, b, f),
                    if kept {
                        own
                    } else {
                        (Kind::ALL[most], drops[most], own.2)
                    },
                )
            })
            .collect();
        let decided = settled;

        let mut edges = Edges {
            min: (x0, z0),
            width: w,
            cells: vec![Cell::default(); w * h],
            looks,
            gates,
            chambers: Default::default(),
            mouths: Default::default(),
            laid: None,
        };
        let paved = (0..w * h).filter(|&i| get_bit(&paving, i));
        let to_paved = steps(w, h, paved, WALKED + 1, |_| true);
        // A path on the steps below the crown leaves no room for a rail.
        let on_path = |i: usize| {
            (-2..=2)
                .flat_map(|b| (-2..=2).map(move |a| (a, b)))
                .filter_map(|d| near(i, d))
                .any(|j| wet[j] && get_bit(&paving, j))
        };
        let mut tops: Vec<(u32, i32, u8)> = Vec::new();
        // The head of a channel under a dam is a straight wall, with the gates in it.
        let by_dam = |i: usize| laid.as_ref().is_some_and(|l| l.by_dam(xz(i)).is_some());
        for &(i, f, low) in &banks {
            let (a, b) = lattice(i as usize);
            let (mut kind, mut drop, half) = decided[&(a, b, f)];
            // Only the lock's own banks, not all near it.
            if kind == Kind::Lock && !beside_bit(&locks, i as usize) {
                (kind, drop) = (Kind::Towpath, 1);
            }
            // A narrow mapped water keeps its whole width: walls and steps from both sides would
            // fill it.
            // A ditch is made for narrow water.
            let narrow = !matches!(kind, Kind::Ditch) && beside_bit(&areas, i as usize) && {
                let (x, z) = xz(i as usize);
                let far = AROUND
                    .iter()
                    .flat_map(|&(dx, dz)| (1..=NARROW).map(move |k| (x + dx * k, z + dz * k)))
                    .map(|(x, z)| field.dist_at(x, z))
                    .max();
                i32::from(far.unwrap_or(0)) < 3 * NARROW
            };
            // Nor on a jetty or a spit: with water right behind it, it would stand out as a strip
            // of stone in the lake.
            let thin = {
                let (x, z) = xz(i as usize);
                let wet_along = |dx: i32, dz: i32| {
                    (1..=THIN).any(|k| field.dist_at(x + dx * k, z + dz * k) > 0)
                };
                [(1, 0), (0, 1), (1, 1), (1, -1)]
                    .iter()
                    .any(|&(dx, dz)| wet_along(dx, dz) && wet_along(-dx, -dz))
            };
            if kind != Kind::Natural && !narrow && !thin && !get_bit(&steep, i as usize) {
                edges.cells[i as usize] = Cell {
                    kind: kind as u8,
                    drop,
                    step: 0,
                    // A flood channel's go down one block in two, to its floor.
                    slope: kind.sloped()
                        && !by_dam(i as usize)
                        && half
                            >= f64::from(drop) * if kind == Kind::Flood { 2.0 } else { 1.0 } + 3.0,
                    wide: half >= if kind == Kind::Lock { 8.0 } else { 18.0 },
                    thread: false,
                    inner: false,
                    walk: (1..=WALKED).contains(&to_paved[i as usize]) && !on_path(i as usize),
                };
                if kind != Kind::Lawn {
                    tops.push((i, low, drop));
                }
            }
        }
        edges.spread(&banks, h, |i| dist(i) > 0);
        if plan {
            return (!tops.is_empty()).then_some(edges);
        }
        let mut to = cone(&tops, (w, h), &wet);
        // Running water is level from bank to bank, a natural one's too.
        let runs = [Flow::Brook as u8, Flow::River as u8, Flow::Canal as u8];
        // Only as far as the water between built edges reaches: other rivers stay as they are.
        let built = (0..w * h).filter(|&i| edges.cells[i].step > 0);
        let to_built = steps(w, h, built, LEVEL, |i| dist(i) > 0);
        for i in (0..w * h).filter(|&i| {
            edges.cells[i].step > 0
                || dist(i) > 0
                    && to_built[i] <= LEVEL
                    && runs.contains(&flow[i])
                    && !get_bit(&steep, i)
        }) {
            to[i] = levels[i] as f32;
        }
        let feet = tops.iter().map(|t| t.0 as usize);
        let to_crown = steps(w, h, feet, FLAT as u8 + 1, |i| !wet[i]);
        ground.reshape(&to, |i| dist(i) > 0, |i| to_crown[i] <= FLAT as u8);
        // Where the land is higher than the kind asks for, so are the wall and the steps.
        for &(i, low, drop) in &tops {
            let top = ground.level(XZPoint::new(
                (i as usize % w) as i32,
                (i as usize / w) as i32,
            ));
            let up = (top - low).clamp(i32::from(drop), HIGHEST) as u8;
            // A flood channel's slope keeps its height, or its foot would run in and out.
            let cell = &mut edges.cells[i as usize];
            if cell.kind != Kind::Flood as u8 {
                cell.drop = up;
            }
        }
        let cell = |x: i32, z: i32| {
            let (i, j) = (x - x0, z - z0);
            (i >= 0 && j >= 0 && (i as usize) < w && (j as usize) < h)
                .then(|| j as usize * w + i as usize)
        };
        edges.mouths = portals::find(
            elements,
            area,
            |x, z| cell(x, z).filter(|&i| dist(i) > 0).map(level),
            |x, z| ground.level(XZPoint::new(x - x0, z - z0)),
            |x, z| cell(x, z).is_some_and(hard),
            |x, z| cell(x, z).is_some_and(|i| get_bit(&houses, i)),
        );
        if tops.is_empty() && edges.mouths.is_empty() && edges.cells.iter().all(|c| c.kind == 0) {
            return None;
        }
        edges.spread(&banks, h, |i| dist(i) > 0);
        let river = (0..w * h).filter(|&i| wet[i] && get_bit(&middle, i));
        let to_line = steps(w, h, river, BAND, |i| wet[i]);
        edges.find_threads(field, &to_line, |i| {
            laid.as_ref().is_some_and(|l| l.level[i] != i32::MAX)
        });
        if let Some(lined) = &laid {
            for (i, c) in edges.cells.iter_mut().enumerate().filter(|c| c.1.step > 0) {
                c.inner = lined.inner[i];
                if lined.level[i] != i32::MAX {
                    // The steps of the bank run beside the line too.
                    c.step = (lined.inside[i].max(0.0) as i32 + 1).min(i32::from(BAND)) as u8;
                }
                if lined.level[i] != i32::MAX && c.kind == Kind::Flood as u8 {
                    c.thread = lined.off[i] <= NOTCH;
                }
            }
        }
        let y = |x: i32, z: i32| ground.level(XZPoint::new(x - x0, z - z0));
        edges.close_chambers(area, |x, z| {
            let i = (z - z0) as usize * w + (x - x0) as usize;
            if dist(i) == 0 {
                Beside::Land(y(x, z))
            } else if get_bit(&locks, i) {
                Beside::Chamber(levels[i])
            } else {
                Beside::Canal
            }
        });
        edges.laid = laid;
        Some(edges)
    }

    /// Lays the lined beds level across again, after a pass that moved the steps of the water.
    pub(crate) fn relevel(&self, ground: &mut Ground) {
        if let Some(laid) = &self.laid {
            let cells = laid.level.iter().enumerate().filter(|c| *c.1 != i32::MAX);
            let w = self.width;
            ground.lay(cells.map(|(i, &y)| ((i % w) as i32, (i / w) as i32, y)));
        }
    }

    /// Marks the middle five blocks of the flood channels: along the mapped line, given as the
    /// steps `to_line`, or where there is none as far from both sides as any near.
    fn find_threads(
        &mut self,
        field: &BigWaterField,
        to_line: &[u8],
        laid: impl Fn(usize) -> bool,
    ) {
        for i in 0..self.cells.len() {
            let c = self.cells[i];
            if c.kind != Kind::Flood as u8 || c.step <= c.drop {
                continue;
            }
            let (x, z) = (
                self.min.0 + (i % self.width) as i32,
                self.min.1 + (i / self.width) as i32,
            );
            let far = || {
                let near = (-6..=6).flat_map(|dz| (-6..=6).map(move |dx| (dx, dz)));
                near.map(|(dx, dz)| field.dist_at(x + dx, z + dz))
                    .max()
                    .unwrap_or(0)
            };
            self.cells[i].thread = match to_line[i] {
                u8::MAX => !laid(i) && far() - field.dist_at(x, z) <= 6,
                steps => steps <= 2,
            };
        }
    }

    /// Finds a lock's water between its gates: the mapped ones, and one wherever else the
    /// chamber would run out into the canal. So it is closed however little of it a job sees.
    fn close_chambers(&mut self, area: &XZBBox, at: impl Fn(i32, i32) -> Beside) {
        let inside = |x: i32, z: i32| {
            area.min_x() < x && x < area.max_x() && area.min_z() < z && z < area.max_z()
        };
        for i in 0..self.cells.len() {
            let (x, z) = (
                self.min.0 + (i % self.width) as i32,
                self.min.1 + (i / self.width) as i32,
            );
            if self.cells[i].step == 0 || !inside(x, z) || self.gates.contains(&(x, z)) {
                continue;
            }
            let Beside::Chamber(water) = at(x, z) else {
                continue;
            };
            // The chamber stands a block higher than the canal: only higher land holds it.
            let runs_out = AROUND.iter().any(|(dx, dz)| match at(x + dx, z + dz) {
                Beside::Land(y) => y <= water,
                Beside::Canal => !self.gates.contains(&(x + dx, z + dz)),
                Beside::Chamber(_) => false,
            });
            if runs_out {
                self.gates.insert((x, z));
            } else {
                self.chambers.insert((x, z));
            }
        }
    }

    /// Gives the water the kind of its nearest bank, a natural one too.
    fn spread(&mut self, banks: &[(u32, u8, i32)], h: usize, wet: impl Fn(usize) -> bool) {
        let w = self.width;
        let mut seen = vec![false; w * h];
        let mut ring: Vec<u32> = banks.iter().map(|b| b.0).collect();
        for step in 1..=BAND {
            let mut next: Vec<u32> = Vec::new();
            for &i in &ring {
                let from = self.cells[i as usize];
                for &(dx, dz) in &AROUND {
                    let (x, z) = ((i as usize % w) as i32 + dx, (i as usize / w) as i32 + dz);
                    if x < 0 || z < 0 || x as usize >= w || z as usize >= h {
                        continue;
                    }
                    let j = z as usize * w + x as usize;
                    if !wet(j) {
                        continue;
                    }
                    let to = &mut self.cells[j];
                    if !seen[j] {
                        seen[j] = true;
                        *to = Cell { step, ..from };
                        next.push(j as u32);
                    } else if to.step == step && (from.kind, from.drop) > (to.kind, to.drop) {
                        *to = Cell { step, ..from };
                    }
                }
            }
            ring = next;
        }
        for c in self.cells.iter_mut().filter(|c| c.kind == 0) {
            *c = Cell::default();
        }
    }
}

/// The level of every water column, none higher than the water farther from the shore beside it:
/// a mapped bed runs up its own banks, and the ground there is no water's level.
fn level_across(
    field: &BigWaterField,
    own: impl Fn(usize) -> i32 + Sync,
    (x0, z0): (i32, i32),
    (w, h): (usize, usize),
) -> Vec<i32> {
    let mut out = vec![i32::MAX; w * h];
    let mut by_shore: Vec<(u8, u32)> = Vec::new();
    for (k, &d) in field.dist.iter().enumerate().filter(|c| *c.1 > 0) {
        let x = field.min_x + (k % field.width) as i32 - x0;
        let z = field.min_z + (k / field.width) as i32 - z0;
        by_shore.push((d, (z as usize * w + x as usize) as u32));
    }
    by_shore.par_sort_unstable_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let owns: Vec<i32> = by_shore.par_iter().map(|c| own(c.1 as usize)).collect();
    for ((d, i), own) in by_shore.into_iter().zip(owns) {
        let i = i as usize;
        // Nothing is farther from the shore than the farthest there is.
        if d == u8::MAX {
            out[i] = own;
            continue;
        }
        let (x, z) = ((i % w) as i32, (i / w) as i32);
        let inner = |reach: i32| {
            (-reach..=reach)
                .flat_map(|dz| (-reach..=reach).map(move |dx| (x + dx, z + dz)))
                .filter(|&(x, z)| x >= 0 && z >= 0 && (x as usize) < w && (z as usize) < h)
                .map(|(x, z)| {
                    (
                        field.dist_at(x + x0, z + z0),
                        out[z as usize * w + x as usize],
                    )
                })
                .filter(|n| n.0 > d)
                .max_by_key(|&(d, y)| (d, -y))
        };
        // A pocket that a dry column of the bank cuts off belongs to the water behind that.
        let inner = inner(1).or_else(|| inner(3));
        // Not over a fall beside it.
        out[i] = inner.map_or(
            own,
            |(_, y)| if own - y <= MAX_CUT { own.min(y) } else { own },
        );
    }
    out
}

/// Water the map has with no word on its kind, in the grid of flows.
const MAPPED: u8 = u8::MAX;

/// The lower quarter of the samples: under the trees and houses a surface model has as ground.
fn quarter(rises: &mut [f32]) -> f64 {
    if rises.len() < 24 {
        return f64::NAN;
    }
    rises.sort_unstable_by(f32::total_cmp);
    f64::from(rises[rises.len() / 4])
}

/// Steps to the nearest of `seeds` over what is `open`, up to `most`; `u8::MAX` beyond.
fn steps(
    w: usize,
    h: usize,
    seeds: impl Iterator<Item = usize>,
    most: u8,
    open: impl Fn(usize) -> bool,
) -> Vec<u8> {
    let mut out = vec![u8::MAX; w * h];
    let mut ring: Vec<usize> = seeds.collect();
    ring.iter().for_each(|&i| out[i] = 0);
    for step in 1..=most {
        let mut next = Vec::new();
        for &i in &ring {
            let (x, z) = (i % w, i / w);
            let sides = [
                (x > 0).then(|| i - 1),
                (x + 1 < w).then(|| i + 1),
                (z > 0).then(|| i - w),
                (z + 1 < h).then(|| i + w),
            ];
            for j in sides.into_iter().flatten() {
                if out[j] == u8::MAX && open(j) {
                    out[j] = step;
                    next.push(j);
                }
            }
        }
        ring = next;
    }
    out
}

/// Hands `found` the height of the land over the water, in blocks, before the elevation pass
/// drew it down to the water (`pull_coastal_land_toward_water`: from none of it at the water to
/// all of it 25 m out, so what is left tells what was there).
fn sample_rises(
    ground: &Ground,
    banks: &[(u32, u8, i32)],
    (w, h): (usize, usize),
    wet: &[bool],
    house: impl Fn(usize) -> bool,
    scale: f64,
    mut found: impl FnMut(usize, u8, f32),
) {
    let pulled = (crate::elevation::COASTAL_PULL_M * scale).max(1.0);
    let mut seen = vec![false; w * h];
    let mut ring: Vec<(u32, u8, i32)> = banks.to_vec();
    ring.iter().for_each(|b| seen[b.0 as usize] = true);
    for step in 1..=*SAMPLED.end() {
        let mut next = Vec::new();
        for &(i, f, low) in &ring {
            let i = i as usize;
            if SAMPLED.contains(&step) && !house(i) && (i % w + i / w).is_multiple_of(3) {
                let here = ground.level_exact(XZPoint::new((i % w) as i32, (i / w) as i32));
                let left = (f64::from(step) / pulled).min(1.0);
                found(i, f, ((here - f64::from(low)) / left) as f32);
            }
            let (x, z) = (i % w, i / w);
            let sides = [
                (x > 0).then(|| i - 1),
                (x + 1 < w).then(|| i + 1),
                (z > 0).then(|| i - w),
                (z + 1 < h).then(|| i + w),
            ];
            for j in sides.into_iter().flatten() {
                if !seen[j] && !wet[j] {
                    seen[j] = true;
                    next.push((j as u32, f, low));
                }
            }
        }
        ring = next;
    }
}

/// The level the ground beside the `tops` (cell, water level, blocks over it) has to have:
/// level for a few blocks, then falling, the highest where two meet. NaN where any will do.
fn cone(tops: &[(u32, i32, u8)], (w, h): (usize, usize), wet: &[bool]) -> Vec<f32> {
    #[derive(PartialEq)]
    struct Step(f32, f32, f32, u32); // level before the cap, cap, way gone, cell
    impl Eq for Step {}
    impl Ord for Step {
        fn cmp(&self, o: &Self) -> std::cmp::Ordering {
            self.0
                .total_cmp(&o.0)
                .then(self.1.total_cmp(&o.1))
                .then(o.2.total_cmp(&self.2))
                .then(self.3.cmp(&o.3))
        }
    }
    impl PartialOrd for Step {
        fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
            Some(self.cmp(o))
        }
    }
    let mut out = vec![f32::NAN; w * h];
    let mut done = vec![false; w * h];
    let mut heap: BinaryHeap<Step> = tops
        .iter()
        .map(|&(i, low, drop)| {
            let cap = (low + i32::from(drop)) as f32;
            Step(cap + FLAT * FALL, cap, 0.0, i)
        })
        .collect();
    while let Some(Step(value, cap, gone, i)) = heap.pop() {
        let i = i as usize;
        if std::mem::replace(&mut done[i], true) {
            continue;
        }
        out[i] = value.min(cap);
        for (k, (dx, dz)) in RING.into_iter().enumerate() {
            let (x, z) = ((i % w) as i32 + dx, (i / w) as i32 + dz);
            if x < 0 || z < 0 || x as usize >= w || z as usize >= h {
                continue;
            }
            let j = z as usize * w + x as usize;
            let way = if k < 4 { 1.0 } else { std::f32::consts::SQRT_2 };
            // Down to the water's own level at most, which `gone` bounds with any drop.
            if !done[j] && !wet[j] && gone + way <= CONE {
                heap.push(Step(value - way * FALL, cap, gone + way, j as u32));
            }
        }
    }
    out
}

/// What the map draws, in bits of the area's columns: the same for every pass of `raise_banks`.
#[derive(Clone)]
pub(crate) struct Drawing {
    houses: Vec<u64>,
    paving: Vec<u64>,
    walls: Vec<u64>,
    concrete: Vec<u64>,
    locks: Vec<u64>,
    middle: Vec<u64>,
    roads: Vec<u64>,
    seasonal: Vec<u64>,
    boats: Vec<u64>,
    flow: Vec<u8>,
    drawn: Vec<u64>,
    areas: Vec<u64>,
    plain: Vec<(Vec<u64>, f64)>,
}

impl Drawing {
    fn of(
        elements: &[ProcessedElement],
        area: &XZBBox,
        channels: ChannelShape,
        here: (f64, f64),
    ) -> Self {
        let map = whole(area);
        let (w, h) = (map.width, map.height);
        let words = (w * h).div_ceil(64);
        let [mut houses, mut paving, mut walls, mut concrete, mut locks, mut middle, mut roads, mut seasonal, mut boats] =
            std::array::from_fn(|_| vec![0u64; words]);
        let mut flow = vec![0u8; w * h];
        // What the lines draw water on, seen by the field or not.
        let mut drawn = vec![0u64; words];
        // And the areas the map has as water: a narrow one is not in the field.
        let mut areas = vec![0u64; words];
        let mut plain: Vec<(Vec<u64>, f64)> = Vec::new();
        let stamp = |flow: &mut [u8], bits: &[u64], f: Flow, over: bool| {
            for (k, &word) in bits.iter().enumerate().filter(|b| *b.1 != 0) {
                for bit in (0..64).filter(|b| word >> b & 1 != 0) {
                    let c = &mut flow[k * 64 + bit];
                    if over || *c == 0 || *c == MAPPED {
                        *c = if f == Flow::Unknown { MAPPED } else { f as u8 };
                    }
                }
            }
        };
        for element in elements {
            let (tags, rings) = match element {
                ProcessedElement::Way(way) => {
                    if is_wall(&way.tags) {
                        stamp_line(&mut walls, &way.nodes, 3, &map, area);
                    }
                    let line = line_of(&way.tags);
                    if line == Some("river") {
                        stamp_line(&mut middle, &way.nodes, 0, &map, area);
                        if way.tags.get("boat").is_some_and(|b| b == "yes") {
                            stamp_line(&mut boats, &way.nodes, 0, &map, area);
                        }
                    }
                    if let Some(line) =
                        line.filter(|_| is_channel(way) || way.tags.contains_key(MARK))
                    {
                        let width = channels.width(line, &way.tags);
                        let mut bits = vec![0u64; words];
                        stamp_channel(
                            &mut bits,
                            &way.nodes,
                            width,
                            channels.roads_at_grade,
                            &map,
                            area,
                        );
                        stamp(
                            &mut flow,
                            &bits,
                            flow_of(&way.tags).unwrap_or(Flow::Brook),
                            false,
                        );
                        if !is_concrete(&way.tags, here) {
                            drawn.iter_mut().zip(&bits).for_each(|(d, b)| *d |= b);
                        }
                        stamp_line(&mut middle, &way.nodes, 0, &map, area);
                        if is_lock(&way.tags) {
                            stamp_line(&mut locks, &way.nodes, width / 2 + 3, &map, area);
                        }
                        if is_concrete(&way.tags, here) {
                            stamp_line(&mut concrete, &way.nodes, width / 2 + 1, &map, area);
                        }
                        continue;
                    }
                    if over_water_half_width(way, channels.scale).is_some() || is_bridge_way(way) {
                        continue;
                    }
                    if let Some(half) = land_line_half_width(way, channels.scale) {
                        if is_laid(&way.tags) && way.tags.contains_key("highway") {
                            stamp_line(&mut paving, &way.nodes, half, &map, area);
                            if is_carriageway(&way.tags["highway"]) {
                                stamp_line(&mut roads, &way.nodes, half, &map, area);
                            }
                        }
                    }
                    let ring: Option<Vec<ProcessedNode>> = is_ring_closed(&way.nodes)
                        .then(|| crate::clipping::clip_water_ring_to_bbox(&way.nodes, area))
                        .flatten();
                    (&way.tags, ring.into_iter().collect::<Vec<_>>())
                }
                ProcessedElement::Relation(rel)
                    if is_building(&rel.tags) || flow_of(&rel.tags).is_some() =>
                {
                    (&rel.tags, relation_rings(rel, area))
                }
                _ => continue,
            };
            if rings.is_empty() {
                continue;
            }
            if is_building(tags) {
                fill_rings(&mut houses, &rings, &map);
            } else if let Some(f) = flow_of(tags) {
                let mut bits = vec![0u64; words];
                fill_rings(&mut bits, &rings, &map);
                if !is_concrete(tags, here) {
                    areas.iter_mut().zip(&bits).for_each(|(d, b)| *d |= b);
                }
                stamp(&mut flow, &bits, f, f != Flow::Unknown);
                if f == Flow::Unknown {
                    let whole = tags.get("arnis:whole_area").and_then(|v| v.parse().ok());
                    let here = || bits.iter().map(|b| f64::from(b.count_ones())).sum();
                    let size: f64 = whole.unwrap_or_else(here);
                    // Short pieces of a ditch, cut by the ways into the fields, are long all the same.
                    let round: f64 = rings
                        .iter()
                        .flat_map(|r| r.windows(2))
                        .map(|p| f64::from(p[1].x - p[0].x).hypot(f64::from(p[1].z - p[0].z)))
                        .sum();
                    let slim = round * round > 4.0 * 4.0 * std::f64::consts::PI * size;
                    let size = if slim { f64::MAX } else { size };
                    plain.push((bits, size));
                }
                if is_lock(tags) {
                    fill_rings(&mut locks, &rings, &map);
                }
                if is_concrete(tags, here) {
                    fill_rings(&mut concrete, &rings, &map);
                }
                if is_seasonal(tags) {
                    fill_rings(&mut seasonal, &rings, &map);
                }
            }
        }
        Self {
            houses,
            paving,
            walls,
            concrete,
            locks,
            middle,
            roads,
            seasonal,
            boats,
            flow,
            drawn,
            areas,
            plain,
        }
    }
}

/// The latitude and longitude of the middle of an area.
fn middle_of(area: &XZBBox, geo: impl Fn(i32, i32) -> (f64, f64)) -> (f64, f64) {
    geo(
        (area.min_x() + area.max_x()) / 2,
        (area.min_z() + area.max_z()) / 2,
    )
}

/// `Edges::raise` over the water the ground holds, which may be `known` as far as its shores.
pub(crate) fn raise_banks(
    ground: &mut Ground,
    elements: &[ProcessedElement],
    area: &XZBBox,
    channels: ChannelShape,
    known: Option<&BigWaterField>,
    geo: impl Fn(i32, i32) -> (f64, f64),
) -> Option<Edges> {
    // To see on a real world what the edges change, and that they leave the rest.
    if std::env::var_os("MW_NO_EDGES").is_some() {
        return None;
    }
    let detail = crate::water_detail::WaterDetail::Default;
    let field = |ground: &Ground, before: Option<&BigWaterField>| {
        let stills =
            crate::element_processing::water_areas::prescan_still_surfaces(elements, ground, area);
        super::water_field_after(before, ground, area, &stills, detail, channels.scale)
    };
    let here = middle_of(area, &geo);
    // What the map draws hangs on nothing the water does.
    let (mut water, (drawing, hard)) = std::thread::scope(|s| {
        let drawn = s.spawn(|| Drawing::of(elements, area, channels, here));
        let hard = s.spawn(|| shore::hard(elements, area, channels.scale));
        let mut water = match known {
            Some(water) => water.afresh(detail, channels.scale),
            None => field(ground, None),
        };
        if widen::widen(ground, &water, elements, area, channels.scale) {
            water = field(ground, Some(&water));
        }
        let drawn = drawn
            .join()
            .unwrap_or_else(|p| std::panic::resume_unwind(p));
        let hard = hard.join().unwrap_or_else(|p| std::panic::resume_unwind(p));
        (water, (drawn, hard))
    });
    let scale = channels.scale;
    let lined = lined::lay(ground, &water, elements, area, here, &hard, scale);
    if lined.is_some() {
        water = field(ground, Some(&water));
    }
    // Once to see where the built edges are, then on their even shores.
    let plan = Edges::raise(
        ground,
        &water,
        elements,
        area,
        channels,
        &geo,
        None,
        drawing.clone(),
        true,
    );
    if let Some(plan) = plan {
        let own = |i: usize| {
            let level = lined.as_ref().map(|l| &l.level);
            level.is_some_and(|l| l[i] != i32::MAX)
        };
        let w = (area.max_x() - area.min_x() + 1) as usize;
        let keep = |i: usize| own(i) || [1, w].iter().any(|&d| own(i - d) || own(i + d));
        if shore::round(ground, &water, &plan, &hard, area, keep) {
            water = field(ground, Some(&water));
        }
    }
    Edges::raise(
        ground, &water, elements, area, channels, geo, lined, drawing, false,
    )
}

impl BigWaterField {
    /// Takes the edges over, once the bed is made: a channel's bed is even from wall to wall.
    pub(crate) fn set_edges(&mut self, edges: Edges) {
        for (i, depth) in self.depth.iter_mut().enumerate() {
            let x = self.min_x + (i % self.width) as i32;
            let z = self.min_z + (i / self.width) as i32;
            if let Some(d) = edges.depth(x, z).filter(|_| self.dist[i] > 0) {
                *depth = d;
            }
        }
        self.edges = Some(Box::new(edges));
    }
}
