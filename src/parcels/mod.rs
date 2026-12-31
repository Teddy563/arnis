//! `--field-parcels FILE`: field blocks of a public farm register, read from a PMTiles archive
//! and drawn in place of OSM's farmland, meadows, orchards and vineyards.
//!
//! The archive holds MVT tiles at one zoom with a polygon layer of these attributes: `id`,
//! stable and the same in every tile a block is cut into; `type`, TA arable, PP pasture, CP
//! permanent crops; and where known `vines`, `county`, `dir` (compass bearing of the longest
//! side), `area` (m2), `crop` (an OSM crop value) and `source`. Its `attribution` is credited.

use crate::args::{Args, GenerationMode};
use crate::building_facades::choose::hash64;
use crate::coordinate_system::cartesian::XZBBox;
use crate::coordinate_system::geographic::{LLBBox, LLPoint};
use crate::deterministic_rng::seeded;
use crate::element_processing::area_layout::Frame;
use crate::element_processing::field_texture::{Crop, FieldPreset};
use crate::nature_region::fields::Sown;
use crate::osm_parser::{
    ProcessedElement, ProcessedMember, ProcessedMemberRole, ProcessedNode, ProcessedRelation,
    ProcessedWay,
};
use crate::overture::{mvt, pmtiles};
use colored::Colorize;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex};

mod romania;

/// Carries a block's attributes from the reader through the map's turn to `ParcelMap::take`.
const TAG: &str = "arnis:parcel";
/// How far past a block its edge strip reaches, in metres: half of a wide gap.
pub const EDGE_M: f64 = 12.0;
/// How far past its blocks a register speaks for the land, in metres: farmland on the map that
/// has no block there is not farmed.
const REACH_M: f64 = 250.0;
/// `covered` is known for squares of this many blocks.
const SQUARE: i32 = 16;
/// A block's side is followed in steps of this many blocks.
const BEND_STEP: f64 = 16.0;

/// Stands for a field of vegetables: beds of several kinds side by side (`BEDS`).
pub const MARKET_GARDEN: Crop = Crop::Carrots;

static CREDIT: Mutex<Option<String>> = Mutex::new(None);

/// The credit line of the field data in this world, if it holds any.
pub fn credit() -> Option<String> {
    CREDIT.lock().ok()?.clone()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Arable,
    Pasture,
    Orchard,
    Vineyard,
}

/// How a country's register land is divided and what grows on it.
pub struct Rules {
    /// The register's country, where it is known.
    pub country: Option<&'static str>,
    /// Strip width and length in metres, lowest and highest.
    pub width: (f64, f64),
    pub length: (f64, f64),
    /// Per cent of blocks farmed in joined strips, three times as wide and long.
    pub joined: u64,
    /// Per cent of strip borders that are a line of grass.
    pub baulks: u64,
    pub crops: Vec<(Crop, u32)>,
    pub fruit: Vec<(&'static str, u32)>,
    pub land: Land,
}

/// What the beds of a market or kitchen garden hold: carrots and other roots, potatoes, and as
/// low green rows onions, cabbage, peppers and beans.
pub const BEDS: [(Crop, u32); 6] = [
    (Crop::Carrots, 26),
    (Crop::Beetroots, 14),
    (Crop::Potatoes, 14),
    (Crop::Regional(Sown::Bushes), 34),
    (Crop::Regional(Sown::Pumpkins), 7),
    (Crop::Regional(Sown::Ploughed), 5),
];

/// What stands on pasture and along field edges. Trees, bushes and hay are per hectare, and
/// trees and bushes count only where no canopy height was measured.
#[derive(Clone, Copy)]
pub struct Land {
    pub trees: f64,
    pub bushes: f64,
    pub hay: f64,
    /// Hay in stacks round a pole, not bales.
    pub stacks: bool,
    /// Share of trodden or dry ground.
    pub worn: f64,
    /// Share of edge stretches with trees or bushes.
    pub edge_woods: f64,
    /// Trees per hectare on land no block holds, with twice as many bushes.
    pub wild: f64,
}

fn rules(source: &str, county: &str, sands: bool) -> Rules {
    let known = match source {
        "APIA" => romania::rules(county, sands),
        _ => None,
    };
    known.unwrap_or(Rules {
        country: None,
        width: (30.0, 120.0),
        length: (200.0, 800.0),
        joined: 0,
        baulks: 5,
        crops: Vec::new(),
        fruit: Vec::new(),
        land: Land {
            trees: 0.2,
            bushes: 1.0,
            hay: 0.1,
            stacks: false,
            worn: 0.04,
            edge_woods: 0.08,
            wild: 0.0,
        },
    })
}

/// Picks by weight; None from an empty list.
pub fn pick<T: Copy>(list: &[(T, u32)], roll: u64) -> Option<T> {
    let total: u64 = list.iter().map(|e| u64::from(e.1)).sum();
    let mut at = roll % total.max(1);
    for &(value, weight) in list {
        if at < u64::from(weight) {
            return Some(value);
        }
        at -= u64::from(weight);
    }
    None
}

// ─── Reading ─────────────────────────────────────────────────────────────

/// One block as its tiles give it: attributes and rings in longitude and latitude.
struct Block {
    attributes: String,
    rings: Vec<Vec<(f64, f64)>>,
}

/// What one tile holds of a block, cut to the tile.
struct Piece {
    id: u64,
    attributes: String,
    /// Rows or strips are laid out in it, so all of it is wanted.
    whole: bool,
    rings: Vec<Vec<(f64, f64)>>,
    /// Tiles next door it runs on into.
    next: Vec<(u32, u32)>,
}

/// Adds the field blocks of `bbox` to the parsed map, when a file is given and holds any.
pub fn add(elements: &mut Vec<ProcessedElement>, args: &Args, bbox: &LLBBox) {
    if let Ok(mut credit) = CREDIT.lock() {
        *credit = None;
    }
    let Some(path) = args.field_parcels.as_deref() else {
        return;
    };
    if path == Path::new("off")
        || args.fields == FieldPreset::Classic
        || args.skip_objects()
        || args.mode == GenerationMode::Blueprint
        || !args.body.is_earth()
    {
        return;
    }
    let read = read(path, bbox).and_then(|(blocks, attribution)| {
        let (transformer, _) =
            crate::projection::ProjectionSpec::from_args(args).transformer(bbox)?;
        for (id, block) in &blocks {
            let member = |ring: &Vec<(f64, f64)>| -> Option<ProcessedMember> {
                let nodes = ring
                    .iter()
                    .map(|&(lon, lat)| {
                        let p = transformer.transform_point(LLPoint::new(lat, lon).ok()?);
                        Some(ProcessedNode {
                            id: 0,
                            tags: Default::default(),
                            x: p.x,
                            z: p.z,
                        })
                    })
                    .collect::<Option<_>>()?;
                Some(ProcessedMember {
                    role: ProcessedMemberRole::Outer,
                    way: Arc::new(ProcessedWay {
                        id: *id,
                        nodes,
                        tags: HashMap::new(),
                    }),
                })
            };
            elements.push(ProcessedElement::Relation(ProcessedRelation {
                id: *id,
                tags: HashMap::from([(TAG.to_string(), block.attributes.clone())]),
                members: block.rings.iter().filter_map(member).collect(),
            }));
        }
        Ok((blocks.len(), attribution))
    });
    match read {
        Ok((0, _)) => {}
        Ok((n, attribution)) => {
            println!("Field blocks: {n} ({attribution})");
            if let Ok(mut credit) = CREDIT.lock() {
                *credit = Some(format!("{attribution}, changed"));
            }
        }
        Err(e) => eprintln!(
            "{} field blocks {}: {e}; this run draws OSM's fields.",
            "Warning:".yellow().bold(),
            path.display()
        ),
    }
}

/// The blocks that touch `bbox`, and the file's attribution. A block with rows or strips comes
/// whole, however far it runs, so every job that holds a part of it lays it out alike.
fn read(path: &Path, bbox: &LLBBox) -> Result<(BTreeMap<u64, Block>, String), String> {
    let attribution = attribution(path)?;
    let client = crate::phone::client();
    let mut archive = pmtiles::Archive::open(&client, &path.to_string_lossy(), None)?;
    let zoom = archive.header().max_zoom;
    // Blocks outside still speak for land inside.
    let pad = (REACH_M + 50.0) * scale_up(bbox) / 111_000.0;
    let (low, high) = (bbox.min(), bbox.max());
    let wide = LLBBox::new(
        low.lat() - pad,
        low.lng() - 3.0 * pad,
        high.lat() + pad,
        high.lng() + 3.0 * pad,
    )
    .unwrap_or(*bbox);
    let mut tile = |x: u32, y: u32| -> Result<Vec<Piece>, String> {
        let Some(at) = archive.locate(&client, zoom, x, y)? else {
            return Ok(Vec::new());
        };
        let layers = mvt::decode_tile(&archive.tile(&client, zoom, x, y, at)?)?;
        Ok(layers
            .iter()
            .flat_map(|l| pieces(l, (zoom, x, y)))
            .collect())
    };
    let (x0, x1, y0, y1) = pmtiles::tile_range(&wide, zoom);
    let mut seen: HashSet<(u32, u32)> = HashSet::new();
    let mut found = Vec::new();
    for x in x0..=x1 {
        for y in y0..=y1 {
            seen.insert((x, y));
            found.extend(tile(x, y)?);
        }
    }
    let touches = |ring: &Vec<(f64, f64)>| {
        let range = |f: fn(&(f64, f64)) -> f64| {
            ring.iter()
                .map(f)
                .fold((f64::MAX, f64::MIN), |a, v| (a.0.min(v), a.1.max(v)))
        };
        let (lon, lat) = (range(|p| p.0), range(|p| p.1));
        lon.0 <= wide.max().lng()
            && lon.1 >= wide.min().lng()
            && lat.0 <= wide.max().lat()
            && lat.1 >= wide.min().lat()
    };
    let here: HashSet<u64> = found
        .iter()
        .filter(|p| p.rings.iter().any(touches))
        .map(|p| p.id)
        .collect();
    let mut blocks: BTreeMap<u64, Block> = BTreeMap::new();
    while let Some(piece) = found.pop() {
        if !here.contains(&piece.id) {
            continue;
        }
        if piece.whole {
            for next in piece.next {
                if seen.insert(next) {
                    found.extend(tile(next.0, next.1)?);
                }
            }
        }
        let block = blocks.entry(piece.id).or_insert_with(|| Block {
            attributes: piece.attributes,
            rings: Vec::new(),
        });
        block.rings.extend(piece.rings);
    }
    Ok((blocks, attribution))
}

/// Metres on the ground a block of a Mercator world may stand for, generously.
fn scale_up(bbox: &LLBBox) -> f64 {
    1.0 / bbox
        .max()
        .lat()
        .abs()
        .max(bbox.min().lat().abs())
        .min(75.0)
        .to_radians()
        .cos()
}

/// The `attribution` of an archive's metadata.
fn attribution(path: &Path) -> Result<String, String> {
    use std::io::{Read, Seek, SeekFrom};
    let failed = |e: std::io::Error| e.to_string();
    let mut file = std::fs::File::open(path).map_err(failed)?;
    let mut header = [0u8; 127];
    file.read_exact(&mut header).map_err(failed)?;
    let number = |at: usize| u64::from_le_bytes(header[at..at + 8].try_into().unwrap_or_default());
    file.seek(SeekFrom::Start(number(24))).map_err(failed)?;
    let mut packed = Vec::new();
    file.take(number(32).min(1 << 20))
        .read_to_end(&mut packed)
        .map_err(failed)?;
    let mut text = String::new();
    match header[97] {
        2 => flate2::read::GzDecoder::new(&packed[..])
            .take(1 << 20)
            .read_to_string(&mut text),
        _ => (&packed[..]).read_to_string(&mut text),
    }
    .map_err(failed)?;
    serde_json::from_str::<serde_json::Value>(&text)
        .ok()
        .and_then(|m| Some(m.get("attribution")?.as_str()?.to_string()))
        .ok_or_else(|| "the file names no attribution".to_string())
}

fn pieces(layer: &mvt::Layer, (zoom, x, y): (u8, u32, u32)) -> Vec<Piece> {
    let extent = f64::from(layer.extent);
    let mut out = Vec::new();
    for f in &layer.features {
        let kind = layer.attr_str(f, "type").unwrap_or_default();
        let id = match layer.attr(f, "id") {
            Some(mvt::Value::U64(id)) => *id,
            Some(mvt::Value::I64(id)) if *id >= 0 => *id as u64,
            _ => continue,
        };
        if f.geom_type != mvt::GEOM_POLYGON || !matches!(kind, "TA" | "PP" | "CP") {
            continue;
        }
        let rings: Vec<Vec<(f64, f64)>> = f
            .rings
            .iter()
            .map(|r| {
                let points = r.points.iter().map(|&(x, y)| (f64::from(x), f64::from(y)));
                cut_to_tile(points.collect(), extent)
            })
            .filter(|r| r.len() >= 3)
            .collect();
        let on =
            |edge: fn(&(f64, f64), f64) -> bool| rings.iter().flatten().any(|p| edge(p, extent));
        let mut next = Vec::new();
        if on(|p, _| p.0 <= 0.0) && x > 0 {
            next.push((x - 1, y));
        }
        if on(|p, e| p.0 >= e) {
            next.push((x + 1, y));
        }
        if on(|p, _| p.1 <= 0.0) && y > 0 {
            next.push((x, y - 1));
        }
        if on(|p, e| p.1 >= e) {
            next.push((x, y + 1));
        }
        let text = |key: &str| layer.attr_str(f, key).unwrap_or_default().replace('|', "");
        let number = |key: &str| layer.attr_f64(f, key).unwrap_or(-1.0);
        out.push(Piece {
            id,
            attributes: format!(
                "{kind}|{}|{}|{}|{}|{}|{}",
                u8::from(layer.attr(f, "vines") == Some(&mvt::Value::Bool(true))),
                text("county"),
                number("dir"),
                number("area"),
                text("crop"),
                text("source"),
            ),
            whole: kind != "PP",
            rings: rings
                .iter()
                .map(|r| {
                    let place = |&(px, py): &(f64, f64)| {
                        (
                            pmtiles::tile_x_to_lon(zoom, x, px / extent),
                            pmtiles::tile_y_to_lat(zoom, y, py / extent),
                        )
                    };
                    r.iter().map(place).collect()
                })
                .collect(),
            next,
        });
    }
    out
}

/// `ring` without the tile's buffer. Doubled edges along the cut cancel when it is filled.
fn cut_to_tile(mut ring: Vec<(f64, f64)>, extent: f64) -> Vec<(f64, f64)> {
    // How far inside each side of the tile a point lies.
    #[allow(clippy::type_complexity)]
    let sides: [fn((f64, f64), f64) -> f64; 4] =
        [|p, _| p.0, |p, e| e - p.0, |p, _| p.1, |p, e| e - p.1];
    for inside in sides {
        let mut kept = Vec::with_capacity(ring.len() + 2);
        for (i, &b) in ring.iter().enumerate() {
            let a = ring[(i + ring.len() - 1) % ring.len()];
            let (da, db) = (inside(a, extent), inside(b, extent));
            if (da < 0.0) != (db < 0.0) {
                let t = da / (da - db);
                kept.push((a.0 + t * (b.0 - a.0), a.1 + t * (b.1 - a.1)));
            }
            if db >= 0.0 {
                kept.push(b);
            }
        }
        ring = kept;
    }
    ring
}

// ─── The blocks of a world ───────────────────────────────────────────────

pub struct Parcel {
    pub id: u64,
    pub kind: Kind,
    /// Area of the whole block, below 0 where the register does not say.
    pub area_m2: f64,
    /// The register's crop, for a country that publishes it.
    pub crop: Option<String>,
    pub rules: Arc<Rules>,
    /// Along the longest side, for blocks with rows or strips.
    pub frame: Option<Frame>,
    strips: Option<Strips>,
}

/// A random number of a block, its own for each `part`; follows the world seed.
pub fn roll(id: u64, part: i64, salt: u64) -> u64 {
    hash64(hash64(seeded(id)) ^ hash64(part as u64 ^ salt.rotate_left(40)))
}

fn share(roll: u64) -> f64 {
    (roll % 10_000) as f64 / 10_000.0
}

/// A size between two others, small ones as likely as large ones.
fn between((low, high): (f64, f64), roll: u64) -> f64 {
    low * (high / low).powf(share(roll))
}

/// The fields of an arable block: cuts across it, and between two cuts strips side by side.
struct Strips {
    id: u64,
    width: f64,
    across: i64,
    length: f64,
    along: i64,
    /// How far the block's straighter side strays from a line, every `BEND_STEP` along it.
    bend: Vec<f64>,
    baulks: u64,
}

/// The field a column of an arable block lies in.
pub struct Field {
    /// The same for every column of one field.
    pub key: u64,
    /// Blocks from the block's side, for the beds of a garden.
    pub across: f64,
    /// On the line of grass that parts it from the next one.
    pub baulk: bool,
}

impl Strips {
    /// Lays out block `id`, moving `frame`'s side to where the bent strips start.
    fn new(
        id: u64,
        rules: &Rules,
        scale: f64,
        rings: &[Vec<(i32, i32)>],
        frame: &mut Frame,
    ) -> Self {
        let bend = bend(rings, frame);
        let mut range = (f64::MAX, f64::MIN);
        walk(rings, |x, z| {
            let c = frame.across.0 * x + frame.across.1 * z;
            let l = frame.along.0 * x + frame.along.1 * z - frame.along_range.0;
            let c = c - bend_at(&bend, l);
            range = (range.0.min(c), range.1.max(c));
        });
        frame.across_range = range;
        let mut width = between(rules.width, roll(id, 0, 1));
        let mut length = (between(rules.length, roll(id, 0, 3)) * scale).max(12.0);
        if roll(id, 0, 2) % 100 < rules.joined {
            width *= 3.0;
            length *= 3.0;
        }
        let across = (frame.width() / (width * scale).max(4.0)).round().max(1.0);
        let along = (frame.length() / length).round().max(1.0);
        Self {
            id,
            width: (frame.width() / across).max(1.0),
            across: across as i64,
            length: (frame.length() / along).max(1.0),
            along: along as i64,
            bend,
            baulks: rules.baulks,
        }
    }

    fn at(&self, frame: &Frame, x: i32, z: i32) -> Field {
        let (l, c) = frame.local(x, z);
        let c = (c - bend_at(&self.bend, l)) / self.width;
        let j = ((l / self.length).floor() as i64).clamp(0, self.along - 1);
        // No two strips of a block are equally wide.
        let border = |i: i64| i as f64 + 0.6 * (share(roll(self.id, i << 20 | j, 4)) - 0.5);
        let mut i = c.floor() as i64;
        if c < border(i) {
            i -= 1;
        } else if c >= border(i + 1) {
            i += 1;
        }
        let i = i.clamp(0, self.across - 1);
        let baulk = i > 0
            && (c - border(i)) * self.width < 1.0
            && roll(self.id, i << 20 | j, 5) % 100 < self.baulks;
        Field {
            key: roll(self.id, i << 20 | j, 6),
            across: c * self.width,
            baulk,
        }
    }
}

/// Calls `at` every few blocks along the rings.
fn walk(rings: &[Vec<(i32, i32)>], mut at: impl FnMut(f64, f64)) {
    for ring in rings {
        for (i, &b) in ring.iter().enumerate() {
            let a = ring[(i + ring.len() - 1) % ring.len()];
            let (dx, dz) = (f64::from(b.0 - a.0), f64::from(b.1 - a.1));
            let steps = (dx.hypot(dz) / 6.0).ceil().max(1.0);
            for s in 0..steps as u32 {
                let t = f64::from(s) / steps;
                at(f64::from(a.0) + t * dx, f64::from(a.1) + t * dz);
            }
        }
    }
}

/// The course of the block's straighter long side, less its mean.
fn bend(rings: &[Vec<(i32, i32)>], frame: &Frame) -> Vec<f64> {
    let n = (frame.length() / BEND_STEP) as usize + 1;
    if n < 8 {
        return Vec::new();
    }
    let mut sides = [vec![f64::MAX; n], vec![f64::MIN; n]];
    walk(rings, |x, z| {
        let l = frame.along.0 * x + frame.along.1 * z - frame.along_range.0;
        let c = frame.across.0 * x + frame.across.1 * z;
        let i = ((l / BEND_STEP).round().max(0.0) as usize).min(n - 1);
        sides[0][i] = sides[0][i].min(c);
        sides[1][i] = sides[1][i].max(c);
    });
    let smooth = sides.map(|side| {
        // The ends are the block's corners, not its sides.
        let (from, to) = (n / 8, n - 1 - n / 8);
        let known: Vec<f64> = (0..n).map(|i| side[i.clamp(from, to)]).collect();
        let mut out: Vec<f64> = (0..n)
            .map(|i| {
                let near: Vec<f64> = known[i.saturating_sub(3)..(i + 4).min(n)]
                    .iter()
                    .copied()
                    .filter(|v| v.abs() < 1e12)
                    .collect();
                near.iter().sum::<f64>() / near.len().max(1) as f64
            })
            .collect();
        let mean = out.iter().sum::<f64>() / n as f64;
        out.iter_mut().for_each(|v| *v -= mean);
        out
    });
    let strays = |side: &[f64]| side.iter().map(|v| v.abs()).sum::<f64>();
    let [low, high] = smooth;
    let mut side = if strays(&low) <= strays(&high) {
        low
    } else {
        high
    };
    // A strip turns gently; a notch in the outline does not kink it.
    for i in 1..n {
        side[i] = side[i].clamp(side[i - 1] - 0.4 * BEND_STEP, side[i - 1] + 0.4 * BEND_STEP);
    }
    side
}

fn bend_at(bend: &[f64], l: f64) -> f64 {
    let Some(last) = bend.len().checked_sub(1) else {
        return 0.0;
    };
    let at = (l / BEND_STEP).clamp(0.0, last as f64);
    let i = (at as usize).min(last.saturating_sub(1));
    bend[i] + (bend[(i + 1).min(last)] - bend[i]) * (at - i as f64)
}

/// The field blocks of a world, row by row.
pub struct ParcelMap {
    pub blocks: Vec<Parcel>,
    min_z: i32,
    /// Per row, the spans of the blocks as (first x, last x, block).
    rows: Vec<Vec<(i32, i32, u32)>>,
    /// Per row, the spans of the blocks and their edge strips.
    zone: Vec<Vec<(i32, i32)>>,
    /// The squares near a block in the blocks' own country, with their `Land::wild`.
    covered: HashMap<(i32, i32), f64>,
}

/// Which columns an OSM area leaves to the register.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Yields {
    /// Those of its blocks.
    Blocks,
    /// And those of their edges.
    Edges,
    /// And all the land the register speaks for.
    Land,
}

impl ParcelMap {
    /// Takes the blocks `add` left among the elements; None where there are none.
    pub fn take(elements: &mut Vec<ProcessedElement>, world: &XZBBox, args: &Args) -> Option<Self> {
        let scale = args.scale;
        #[allow(clippy::type_complexity)]
        let mut taken: Vec<(u64, String, Vec<Vec<(i32, i32)>>)> = Vec::new();
        elements.retain(|e| match e {
            ProcessedElement::Relation(r) if r.tags.contains_key(TAG) => {
                let ring = |m: &ProcessedMember| m.way.nodes.iter().map(|n| (n.x, n.z)).collect();
                taken.push((
                    r.id,
                    r.tags[TAG].clone(),
                    r.members.iter().map(ring).collect(),
                ));
                false
            }
            _ => true,
        });
        if taken.is_empty() {
            return None;
        }
        let edge = edge_blocks(scale);
        let reach = (REACH_M * scale).ceil() as i32 + 2 * SQUARE;
        let (min_z, max_z) = (world.min_z() - reach, world.max_z() + reach);
        let (min_x, max_x) = (world.min_x() - reach, world.max_x() + reach);
        let mut rows = vec![Vec::new(); (max_z - min_z + 1) as usize];
        let mut known: HashMap<(String, String, bool), Arc<Rules>> = HashMap::new();
        let mut blocks = Vec::new();
        for (id, attributes, rings) in taken {
            let v: Vec<&str> = attributes.split('|').collect();
            let [kind, vines, county, dir, area, crop, source] = v[..] else {
                continue;
            };
            let kind = match (kind, vines) {
                ("TA", _) => Kind::Arable,
                ("PP", _) => Kind::Pasture,
                (_, "1") => Kind::Vineyard,
                _ => Kind::Orchard,
            };
            let sands = source == "APIA" && romania::on_sands(id);
            let rules = known
                .entry((source.to_string(), county.to_string(), sands))
                .or_insert_with(|| Arc::new(rules(source, county, sands)))
                .clone();
            // Compass bearings run clockwise from north, as world angles do from east.
            let dir = dir.parse::<f64>().ok().filter(|d| *d >= 0.0);
            let mut frame = (kind != Kind::Pasture)
                .then(|| frame(&rings, dir.map(|d| d + args.rotation - 90.0)))
                .flatten();
            let strips = frame
                .as_mut()
                .filter(|_| kind == Kind::Arable)
                .map(|f| Strips::new(id, &rules, scale, &rings, f));
            let index = blocks.len() as u32;
            fill(&rings, (min_z, max_z), |z, a, b| {
                let (a, b) = (a.max(min_x), b.min(max_x));
                if a <= b {
                    rows[(z - min_z) as usize].push((a, b, index));
                }
            });
            blocks.push(Parcel {
                id,
                kind,
                area_m2: area.parse().unwrap_or(-1.0),
                crop: (!crop.is_empty()).then(|| crop.to_string()),
                rules,
                frame,
                strips,
            });
        }
        for row in &mut rows {
            row.sort_unstable();
            // Where two blocks overlap by a rounding, the first keeps the column.
            let mut end = i32::MIN;
            for span in row.iter_mut() {
                span.0 = span.0.max(end.saturating_add(1));
                end = end.max(span.1);
            }
            row.retain(|s| s.0 <= s.1);
        }
        let zone = (0..rows.len() as i32)
            .map(|z| {
                let mut near: Vec<(i32, i32)> = Vec::new();
                for dz in -edge..=edge {
                    let Some(row) = usize::try_from(z + dz).ok().and_then(|z| rows.get(z)) else {
                        continue;
                    };
                    let dx = f64::from(edge * edge - dz * dz).sqrt() as i32;
                    near.extend(row.iter().map(|&(a, b, _)| (a - dx, b + dx)));
                }
                near.sort_unstable();
                near.dedup_by(|next, last| {
                    let joins = next.0 <= last.1 + 1;
                    if joins {
                        last.1 = last.1.max(next.1);
                    }
                    joins
                });
                near
            })
            .collect();
        Some(Self {
            blocks,
            min_z,
            rows,
            zone,
            covered: HashMap::new(),
        })
    }

    /// Finds the land the register speaks for: near its blocks, and by `country_at` in its
    /// country, as a block near a border says nothing of the fields beyond.
    pub fn cover(&mut self, scale: f64, country_at: impl Fn(i32, i32) -> Option<&'static str>) {
        let Some(home) = self.blocks.first().and_then(|b| b.rules.country) else {
            return;
        };
        let mut held: HashMap<(i32, i32), f64> = HashMap::new();
        // Where counties meet the wilder one counts, in whatever order the blocks come.
        let wilder = |all: &mut HashMap<(i32, i32), f64>, at, wild: f64| {
            all.entry(at)
                .and_modify(|w| *w = w.max(wild))
                .or_insert(wild);
        };
        for (row, z) in self.rows.iter().zip(self.min_z..) {
            for &(a, b, block) in row {
                let wild = self.blocks[block as usize].rules.land.wild;
                for x in a.div_euclid(SQUARE)..=b.div_euclid(SQUARE) {
                    wilder(&mut held, (x, z.div_euclid(SQUARE)), wild);
                }
            }
        }
        let reach = (REACH_M * scale / f64::from(SQUARE)) as i32;
        let mut near: HashMap<(i32, i32), f64> = HashMap::new();
        for (&(x, z), &wild) in &held {
            for dz in -reach..=reach {
                let dx = f64::from(reach * reach - dz * dz).sqrt() as i32;
                for x in x - dx..=x + dx {
                    wilder(&mut near, (x, z + dz), wild);
                }
            }
        }
        near.retain(|&(x, z), _| {
            country_at(x * SQUARE + SQUARE / 2, z * SQUARE + SQUARE / 2).is_none_or(|c| c == home)
        });
        self.covered = near;
    }

    /// `Land::wild` where the register speaks for the land at (x, z).
    pub fn covers(&self, x: i32, z: i32) -> Option<f64> {
        let square = (x.div_euclid(SQUARE), z.div_euclid(SQUARE));
        self.covered.get(&square).copied()
    }

    /// Whether an OSM area that yields as `yields` leaves (x, z) to the register.
    pub fn takes(&self, yields: Yields, x: i32, z: i32) -> bool {
        match yields {
            Yields::Blocks => self.row(z).iter().any(|s| (s.0..=s.1).contains(&x)),
            Yields::Edges => self.claims(x, z),
            Yields::Land => self.claims(x, z) || self.covers(x, z).is_some(),
        }
    }

    pub fn row(&self, z: i32) -> &[(i32, i32, u32)] {
        usize::try_from(z - self.min_z)
            .ok()
            .and_then(|z| self.rows.get(z))
            .map_or(&[], |r| r)
    }

    /// Whether (x, z) lies in a block or its edge strip.
    pub fn claims(&self, x: i32, z: i32) -> bool {
        let row = usize::try_from(z - self.min_z)
            .ok()
            .and_then(|z| self.zone.get(z));
        row.is_some_and(|row| {
            let next = row.partition_point(|s| s.0 <= x);
            next > 0 && row[next - 1].1 >= x
        })
    }
}

impl Parcel {
    /// The field of (x, z), a column of this arable block.
    pub fn field(&self, x: i32, z: i32) -> Field {
        match (&self.strips, &self.frame) {
            (Some(strips), Some(frame)) => strips.at(frame, x, z),
            _ => Field {
                key: roll(self.id, 0, 6),
                across: 0.0,
                baulk: false,
            },
        }
    }
}

/// `EDGE_M` in blocks.
pub fn edge_blocks(scale: f64) -> i32 {
    (EDGE_M * scale).round().max(1.0) as i32
}

/// The block's frame along `degrees`, a world angle, or along its own sides without one.
fn frame(rings: &[Vec<(i32, i32)>], degrees: Option<f64>) -> Option<Frame> {
    let node = |&(x, z): &(i32, i32)| ProcessedNode {
        id: 0,
        tags: Default::default(),
        x,
        z,
    };
    let Some(degrees) = degrees else {
        return Frame::of(&rings.iter().flatten().map(node).collect::<Vec<_>>());
    };
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (along, across) = ((cos, sin), (-sin, cos));
    let extent = |d: (f64, f64)| {
        rings
            .iter()
            .flatten()
            .fold((f64::MAX, f64::MIN), |r, &(x, z)| {
                let p = d.0 * f64::from(x) + d.1 * f64::from(z);
                (r.0.min(p), r.1.max(p))
            })
    };
    let (along_range, across_range) = (extent(along), extent(across));
    (along_range.0 <= along_range.1).then_some(Frame {
        along,
        across,
        along_range,
        across_range,
    })
}

/// Calls `span(z, first x, last x)` for the columns the rings hold, holes left out. A column on
/// a side two blocks share goes to one of them alone.
fn fill(
    rings: &[Vec<(i32, i32)>],
    (min_z, max_z): (i32, i32),
    mut span: impl FnMut(i32, i32, i32),
) {
    let mut crossings: BTreeMap<i32, Vec<f64>> = BTreeMap::new();
    for ring in rings {
        for (i, &b) in ring.iter().enumerate() {
            let a = ring[(i + ring.len() - 1) % ring.len()];
            let (a, b) = if a.1 <= b.1 { (a, b) } else { (b, a) };
            for z in a.1.max(min_z)..b.1.min(max_z + 1) {
                let t = f64::from(z - a.1) / f64::from(b.1 - a.1);
                let x = f64::from(a.0) + t * f64::from(b.0 - a.0);
                crossings.entry(z).or_default().push(x);
            }
        }
    }
    for (z, mut xs) in crossings {
        xs.sort_unstable_by(f64::total_cmp);
        for pair in xs.as_chunks::<2>().0 {
            let (first, last) = (pair[0].ceil() as i32, pair[1].ceil() as i32 - 1);
            if first <= last {
                span(z, first, last);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn relation(id: u64, attributes: &str, rings: &[&[(i32, i32)]]) -> ProcessedElement {
        let member = |ring: &&[(i32, i32)]| ProcessedMember {
            role: ProcessedMemberRole::Outer,
            way: Arc::new(ProcessedWay {
                id,
                tags: HashMap::new(),
                nodes: ring
                    .iter()
                    .map(|&(x, z)| ProcessedNode {
                        id: 0,
                        tags: Default::default(),
                        x,
                        z,
                    })
                    .collect(),
            }),
        };
        ProcessedElement::Relation(ProcessedRelation {
            id,
            tags: HashMap::from([(TAG.to_string(), attributes.to_string())]),
            members: rings.iter().map(member).collect(),
        })
    }

    fn map(elements: Vec<ProcessedElement>, world: (i32, i32, i32, i32)) -> ParcelMap {
        use clap::Parser;
        let args = Args::parse_from(["arnis", "--bbox", "1,1,2,2", "--output-dir", "."]);
        let world = XZBBox::rect_from_min_max(world.0, world.1, world.2, world.3).unwrap();
        let mut elements = elements;
        let map = ParcelMap::take(&mut elements, &world, &args).unwrap();
        assert!(elements.is_empty());
        map
    }

    const ARABLE: &str = "TA|0|MS|90|400000||APIA";
    const FIELD: &[(i32, i32)] = &[(0, 0), (1000, 10), (1000, 400), (0, 390)];

    #[test]
    fn blocks_sharing_a_side_share_no_column_and_leave_none_out() {
        let left: &[(i32, i32)] = &[(0, 0), (50, 0), (70, 100), (0, 100)];
        let right: &[(i32, i32)] = &[(50, 0), (120, 0), (120, 100), (70, 100)];
        let hole: &[(i32, i32)] = &[(90, 20), (110, 20), (110, 40), (90, 40)];
        let map = map(
            vec![
                relation(1, "PP|0|MS|0|1||APIA", &[left]),
                relation(2, "PP|0|MS|0|1||APIA", &[right, hole]),
            ],
            (0, 0, 199, 199),
        );
        for z in 0..100 {
            let held: i32 = map.row(z).iter().map(|s| s.1 - s.0 + 1).sum();
            let hole = if (20..40).contains(&z) { 20 } else { 0 };
            assert_eq!(held, 120 - hole, "row {z}");
        }
        assert!(map.claims(125, 50) && !map.claims(140, 50) && map.claims(100, 30));
    }

    #[test]
    fn a_part_of_a_block_is_laid_out_as_the_whole() {
        let a = map(vec![relation(7, ARABLE, &[FIELD])], (0, 0, 511, 511));
        let b = map(vec![relation(7, ARABLE, &[FIELD])], (400, 100, 900, 300));
        let mut keys = HashSet::new();
        for z in 100..300 {
            for x in 400..512 {
                let (p, q) = (a.blocks[0].field(x, z), b.blocks[0].field(x, z));
                assert_eq!((p.key, p.baulk), (q.key, q.baulk));
                keys.insert(p.key);
            }
        }
        assert!(keys.len() > 1, "strips");
    }

    #[test]
    fn strips_run_along_the_register_s_bearing_and_bend_with_the_side() {
        let straight = map(vec![relation(7, ARABLE, &[FIELD])], (0, 0, 999, 399));
        let same = |m: &ParcelMap, a: (i32, i32), b: (i32, i32)| {
            m.blocks[0].field(a.0, a.1).key == m.blocks[0].field(b.0, b.1).key
        };
        // Neighbours along the strip nearly always share a field, those across it less often.
        let count = |dx, dz| {
            let all = (20..380)
                .step_by(7)
                .flat_map(|z| (20..960).step_by(31).map(move |x| (x, z)));
            all.filter(|&(x, z)| same(&straight, (x, z), (x + dx, z + dz)))
                .count()
        };
        assert!(
            count(12, 0) > count(0, 12),
            "{} {}",
            count(12, 0),
            count(0, 12)
        );
        let side: Vec<(i32, i32)> = (0..=50).map(|i| (i * 20, (i * i) / 25)).collect();
        let curved: Vec<(i32, i32)> = side
            .iter()
            .copied()
            .chain(side.iter().rev().map(|&(x, z)| (x, z + 300)))
            .collect();
        let curved = map(vec![relation(7, ARABLE, &[&curved])], (0, 0, 999, 399));
        let bend = &curved.blocks[0].strips.as_ref().unwrap().bend;
        assert!(bend.last().unwrap() - bend[0] > 40.0, "{bend:?}");
    }

    #[test]
    fn a_ring_past_the_tile_is_cut_at_its_edge() {
        let ring = vec![(-64.0, 10.0), (100.0, 10.0), (100.0, 50.0), (-64.0, 50.0)];
        let cut = cut_to_tile(ring, 4096.0);
        assert!(cut.iter().all(|p| p.0 >= 0.0) && cut.contains(&(0.0, 10.0)));
        assert!(cut_to_tile(vec![(-9.0, 1.0), (-1.0, 1.0), (-1.0, 9.0)], 4096.0).is_empty());
    }
}
