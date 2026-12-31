//! Points picked on the map: where a place is in a world, how high the ground is there, and the
//! files that take a player there. The window and `arnis --points` send the same JSON request.

use crate::args::Args;
use crate::coordinate_system::cartesian::XZBBox;
use crate::coordinate_system::geographic::{LLBBox, LLPoint};
use crate::coordinate_system::transformation::CoordTransformer;
use crate::map_transformation::rotate::rotate_xz_point;
use crate::map_transformation::turned_area::TurnedArea;
use crate::one_world::Manifest;
use crate::projection::{ProjectionKind, ProjectionSpec, WebMercatorProjection};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Request {
    /// "locate", "pack", "pending", "export", "save", "load" or "last".
    op: String,
    /// The finished world: a Java world folder or a .mcworld file.
    world: Option<String>,
    /// The area chosen for the next run.
    area: Option<Area>,
    /// The Mini Earth map: its blocks are its own coordinates.
    mini: bool,
    /// Arnis Infinite: the map is drawn in blocks.
    infinite: bool,
    points: Vec<Point>,
    /// "commands", "xaero" or "journeymap".
    format: String,
    /// Where an export goes when there is no mod folder to take it.
    folder: Option<String>,
    /// Commands are spelled for Bedrock.
    bedrock: bool,
}

/// The last world a run of this window finished, and the area it was asked for.
static LAST: std::sync::Mutex<Option<(PathBuf, [f64; 4])>> = std::sync::Mutex::new(None);

#[cfg_attr(not(feature = "gui"), allow(dead_code))]
pub(crate) fn finished(world: &Path, area: &LLBBox) {
    let (lo, hi) = (area.min(), area.max());
    if let Ok(mut last) = LAST.lock() {
        *last = Some((world.into(), [lo.lat(), lo.lng(), hi.lat(), hi.lng()]));
    }
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Area {
    bbox: String,
    scale: f64,
    rotation: f64,
    generation_mode: String,
    /// The run's extra command line options, as the window passes them to the turn preview.
    flags: Vec<String>,
    /// The run makes a new One World.
    one_world: bool,
}

#[derive(Deserialize, Serialize, Clone, Default)]
#[serde(default)]
pub struct Point {
    name: String,
    lat: f64,
    lon: f64,
    yaw: Option<f64>,
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    x: i32,
    z: i32,
    /// Feet height where one really stands, halves included; none before the ground there is generated.
    y: Option<f64>,
    inside: bool,
}

/// How a world's blocks sit on the map.
enum Frame {
    /// Arnis Infinite: the map's degrees are its blocks, laid flat (infinite-map.js).
    Blocks,
    /// One World and Mini Earth: one Web Mercator frame, never turned.
    Pinned(WebMercatorProjection),
    /// One run: the data area's transform, then the turn about its centre.
    Single {
        transformer: CoordTransformer,
        rect: XZBBox,
        angle: f64,
    },
}

impl Frame {
    fn single(data: &LLBBox, spec: &ProjectionSpec, angle: f64) -> Result<Self, String> {
        let (transformer, rect) = spec.transformer(data)?;
        Ok(Self::Single {
            transformer,
            rect,
            angle,
        })
    }

    fn block(&self, lat: f64, lon: f64) -> Result<(i32, i32), String> {
        // Only a longitude from another copy of the map is brought back: the sum would move the last bits.
        let lon = if lon.abs() > 180.0 {
            (lon + 180.0).rem_euclid(360.0) - 180.0
        } else {
            lon
        };
        Ok(match self {
            Self::Blocks => (
                (lon * 111_319.49).floor() as i32,
                (-lat * 111_319.49).floor() as i32,
            ),
            Self::Pinned(p) => (
                p.x_for_lon(lon).floor() as i32,
                p.z_for_lat(lat).floor() as i32,
            ),
            Self::Single {
                transformer,
                rect,
                angle,
            } => {
                let p = transformer.transform_point(LLPoint::new(lat, lon)?);
                rotate_xz_point(p.x, p.z, *angle, rect)
            }
        })
    }
}

/// The frame of a request and the test for "inside".
struct Place {
    frame: Frame,
    /// min x, min z, max x, max z, inclusive.
    rects: Vec<[i32; 4]>,
    source: &'static str,
}

fn inside(rects: &[[i32; 4]], x: i32, z: i32) -> bool {
    rects
        .iter()
        .any(|r| x >= r[0] && z >= r[1] && x <= r[2] && z <= r[3])
}

fn metadata_of(world: &Path) -> Option<Value> {
    let text = if world.is_dir() {
        std::fs::read_to_string(world.join("metadata.json")).ok()?
    } else {
        let mut zip = zip::ZipArchive::new(std::fs::File::open(world).ok()?).ok()?;
        let entry = zip.by_name("metadata.json").ok()?;

        std::io::read_to_string(entry).ok()?
    };
    serde_json::from_str(&text).ok()
}

/// The frame of a finished world, from what the run that made it wrote into it.
fn world_place(world: &Path) -> Result<Option<Place>, String> {
    if world.is_dir() {
        if let Some(m) = Manifest::load(world)?.filter(|m| !m.areas.is_empty()) {
            return Ok(Some(Place {
                frame: Frame::Pinned(m.projection()),
                rects: m
                    .areas
                    .iter()
                    .map(|a| [a.min_x, a.min_z, a.max_x, a.max_z])
                    .collect(),
                source: "world",
            }));
        }
    }
    let Some(m) = metadata_of(world) else {
        return Ok(None);
    };
    let number = |k: &str| {
        m[k].as_f64()
            .ok_or(format!("metadata.json of this world has no {k}"))
    };
    let geo = LLBBox::new(
        number("minGeoLat")?,
        number("minGeoLon")?,
        number("maxGeoLat")?,
        number("maxGeoLon")?,
    )?;
    let kind = if m["projection"] == "web_mercator" {
        ProjectionKind::WebMercator
    } else {
        ProjectionKind::Local
    };
    let mut spec = ProjectionSpec::local(number("scale")?);
    spec.kind = kind;
    Ok(Some(Place {
        frame: Frame::single(&geo, &spec, m["rotation"].as_f64().unwrap_or(0.0))?,
        rects: vec![[
            number("minMcX")? as i32,
            number("minMcZ")? as i32,
            number("maxMcX")? as i32,
            number("maxMcZ")? as i32,
        ]],
        source: "world",
    }))
}

/// The blocks an area's corners span in a frame that is never turned.
fn span(frame: &Frame, area: &LLBBox) -> Result<[i32; 4], String> {
    let (x0, z0) = frame.block(area.max().lat(), area.min().lng())?;
    let (x1, z1) = frame.block(area.min().lat(), area.max().lng())?;
    Ok([x0, z0, x1, z1])
}

/// The frame the generator will use for an area that is not built yet.
fn area_place(area: &Area) -> Result<Place, String> {
    use clap::Parser;
    let selection = LLBBox::from_str(&area.bbox)?;
    let flags = area.flags.iter().map(String::as_str);
    let mut args = Args::try_parse_from(std::iter::once("arnis").chain(flags))
        .or_else(|_| Args::try_parse_from(["arnis"]))
        .map_err(|e| e.to_string())?;
    args.scale = if area.scale > 0.0 { area.scale } else { 1.0 };
    args.mode = crate::args::GenerationMode::from_name(&area.generation_mode);
    args.rotation = area.rotation.clamp(-90.0, 90.0);
    if area.one_world {
        // A new One World is pinned at the middle of its first area, never turned (`Manifest::new`).
        let round = |v: f64| (v * 1e7).round() / 1e7;
        let frame = Frame::Pinned(WebMercatorProjection::new(
            round((selection.min().lat() + selection.max().lat()) / 2.0),
            round((selection.min().lng() + selection.max().lng()) / 2.0),
            args.scale,
        ));
        let rects = vec![span(&frame, &selection)?];
        return Ok(Place {
            frame,
            rects,
            source: "area",
        });
    }
    let turned = TurnedArea::for_run(&args, &selection).unwrap_or(None);
    let data = turned.as_ref().map_or(selection, |t| t.data_bbox);
    // Not `from_args`: it sets switches a running generation reads.
    let mut spec = ProjectionSpec::local(args.scale);
    spec.kind = args.projection;
    let (_, rect) = spec.transformer(&data)?;
    let rect = match &turned {
        Some(t) => {
            let r = t.world_rect(&rect)?;
            [r.min().x, r.min().z, r.max().x, r.max().z]
        }
        None => [rect.min_x(), rect.min_z(), rect.max_x(), rect.max_z()],
    };
    Ok(Place {
        frame: Frame::single(&data, &spec, args.rotation)?,
        rects: vec![rect],
        source: "area",
    })
}

fn place_of(r: &Request) -> Result<Option<Place>, String> {
    if r.infinite {
        return Ok(Some(Place {
            frame: Frame::Blocks,
            rects: vec![[i32::MIN, i32::MIN, i32::MAX, i32::MAX]],
            source: "infinite",
        }));
    }
    if let Some(world) = &r.world {
        if let Some(mut place) = world_place(Path::new(world))? {
            // An extended world also takes the area about to be added to it.
            if matches!(place.frame, Frame::Pinned(_)) {
                if let Some(area) = &r.area {
                    let new = span(&place.frame, &LLBBox::from_str(&area.bbox)?)?;
                    place.rects.push(new);
                }
            }
            return Ok(Some(place));
        }
    }
    if r.mini {
        // The Mini Earth map is the world laid flat: Web Mercator at (0, 0), one block a map metre.
        let frame = Frame::Pinned(WebMercatorProjection::new(0.0, 0.0, 1.0));
        let rect = match &r.area {
            Some(a) => span(&frame, &LLBBox::from_str(&a.bbox)?)?,
            None => [i32::MIN, i32::MIN, i32::MAX, i32::MAX],
        };
        return Ok(Some(Place {
            frame,
            rects: vec![rect],
            source: "mini",
        }));
    }
    r.area.as_ref().map(area_place).transpose()
}

/// Blocks the feet go through: air, plants, snow layers and other things without a full body. They
/// are not the top of the ground.
pub(crate) fn open_block(name: &str) -> bool {
    let n = name.strip_prefix("minecraft:").unwrap_or(name);
    let family = [
        "_sapling",
        "_tulip",
        "_orchid",
        "_carpet",
        "_sign",
        "_button",
        "_pressure_plate",
        "_banner",
        "rail",
        "torch",
        "_mushroom",
        "melon_stem",
        "pumpkin_stem",
        "_crop",
    ];
    family.iter().any(|f| n.ends_with(f))
        || matches!(
            n,
            "air"
                | "cave_air"
                | "void_air"
                | "light"
                | "structure_void"
                | "snow"
                | "snow_layer"
                | "short_grass"
                | "tallgrass"
                | "tall_grass"
                | "fern"
                | "large_fern"
                | "dead_bush"
                | "bush"
                | "short_dry_grass"
                | "tall_dry_grass"
                | "firefly_bush"
                | "leaf_litter"
                | "wildflowers"
                | "pink_petals"
                | "dandelion"
                | "poppy"
                | "allium"
                | "azure_bluet"
                | "oxeye_daisy"
                | "cornflower"
                | "lily_of_the_valley"
                | "sunflower"
                | "lilac"
                | "rose_bush"
                | "peony"
                | "wheat"
                | "carrots"
                | "potatoes"
                | "beetroot"
                | "beetroots"
                | "nether_wart"
                | "sugar_cane"
                | "reeds"
                | "sweet_berry_bush"
                | "vine"
                | "lily_pad"
                | "waterlily"
                | "redstone_wire"
                | "tripwire"
                | "cobweb"
                | "web"
                | "torchflower"
                | "pitcher_plant"
                | "open_eyeblossom"
                | "closed_eyeblossom"
        )
}

/// The highest block of each column of a saved Java world, chunks read once.
pub(crate) struct Tops {
    dir: PathBuf,
    regions: HashMap<(i32, i32), Option<crate::saved_chunks::SavedRegion>>,
    chunks: HashMap<(i32, i32), Option<Box<crate::saved_chunks::SavedChunk>>>,
}

impl Tops {
    pub(crate) fn open(world: &Path) -> Option<Self> {
        let (dir, _) = crate::saved_chunks::overworld_regions(world).ok()?;
        Some(Self {
            dir,
            regions: HashMap::new(),
            chunks: HashMap::new(),
        })
    }

    /// (feet height on top of it, block name); None where nothing is saved.
    pub(crate) fn top(&mut self, x: i32, z: i32) -> Option<(f64, &str)> {
        use crate::saved_chunks::{Saved, SavedRegion};
        let (dir, regions) = (&self.dir, &mut self.regions);
        let chunk = self
            .chunks
            .entry((x >> 4, z >> 4))
            .or_insert_with(|| {
                let at = (x >> 9, z >> 9);
                let region = regions
                    .entry(at)
                    .or_insert_with(|| SavedRegion::open(dir, at.0, at.1).ok().flatten())
                    .as_ref()?;
                let Saved::Chunk(mut chunk) = region.chunk((x >> 4) & 31, (z >> 4) & 31) else {
                    return None;
                };
                chunk.sections.sort_by_key(|s| std::cmp::Reverse(s.y));
                Some(chunk)
            })
            .as_ref()?;
        let cell = ((z & 15) * 16 + (x & 15)) as usize;
        for s in &chunk.sections {
            let palette = &s.block_states.palette;
            let bits = (usize::BITS - (palette.len().max(1) - 1).leading_zeros()).max(4) as usize;
            for y in (0..16).rev() {
                let i = y * 256 + cell;
                let block = match &s.block_states.data {
                    Some(data) if palette.len() > 1 => {
                        let per = 64 / bits;
                        (*data.get(i / per)? as u64 >> (i % per * bits)) as usize
                            & ((1 << bits) - 1)
                    }
                    _ => 0,
                };
                let item = palette.get(block)?;
                if !open_block(&item.name) {
                    let lower_slab = item.name.ends_with("_slab")
                        && matches!(&item.properties, Some(fastnbt::Value::Compound(p))
                            if p.get("type") == Some(&fastnbt::Value::String("bottom".into())));
                    let feet = if lower_slab { 0.5 } else { 1.0 };
                    let y = f64::from(i32::from(s.y) * 16 + y as i32) + feet;
                    return Some((y, &item.name));
                }
            }
        }
        None
    }
}

/// Feet heights of columns of a Java world: one above the highest block, water and roofs included.
fn java_heights(world: &Path, columns: &[(i32, i32)]) -> Vec<Option<f64>> {
    let Some(mut tops) = Tops::open(world) else {
        return vec![None; columns.len()];
    };
    columns
        .iter()
        .map(|&(x, z)| tops.top(x, z).map(|(y, _)| y))
        .collect()
}

fn heights(world: Option<&str>, columns: &[(i32, i32)]) -> Vec<Option<f64>> {
    match world.map(Path::new) {
        Some(w) if w.is_dir() => java_heights(w, columns),
        Some(w) if w.is_file() => crate::world_editor::bedrock::stored_heights(w, columns)
            .unwrap_or_else(|_| vec![None; columns.len()]),
        _ => vec![None; columns.len()],
    }
}

fn locate(r: &Request) -> Result<(&'static str, Vec<Spot>), String> {
    let Some(place) = place_of(r)? else {
        return Ok(("none", Vec::new()));
    };
    let columns = r
        .points
        .iter()
        .map(|p| place.frame.block(p.lat, p.lon))
        .collect::<Result<Vec<_>, _>>()?;
    let ys = heights(r.world.as_deref(), &columns);
    let spots = columns
        .iter()
        .zip(ys)
        .map(|(&(x, z), y)| Spot {
            x,
            z,
            y,
            inside: inside(&place.rects, x, z),
        })
        .collect();
    Ok((place.source, spots))
}

// ---- the files -------------------------------------------------------------------------------

/// A command and file name: plain lower-case letters, digits and `_`, unique in `used`.
pub(crate) fn slug(name: &str, index: usize, used: &mut HashSet<String>) -> String {
    let mut out = String::new();
    for c in name.to_lowercase().chars() {
        let plain = match c {
            'a'..='z' | '0'..='9' => {
                out.push(c);
                continue;
            }
            'ă' | 'â' | 'á' | 'à' | 'ä' | 'ã' | 'å' | 'ā' | 'ą' => "a",
            'î' | 'í' | 'ì' | 'ï' | 'ī' | 'ı' => "i",
            'ș' | 'ş' | 'ś' | 'š' => "s",
            'ț' | 'ţ' | 'ť' => "t",
            'é' | 'è' | 'ê' | 'ë' | 'ē' | 'ę' | 'ě' => "e",
            'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'ø' | 'ő' => "o",
            'ú' | 'ù' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' => "u",
            'ç' | 'ć' | 'č' => "c",
            'ñ' | 'ń' | 'ň' => "n",
            'ź' | 'ż' | 'ž' => "z",
            'ý' | 'ÿ' => "y",
            'đ' | 'ď' => "d",
            'ğ' => "g",
            'ł' | 'ľ' => "l",
            'ř' => "r",
            'ß' => "ss",
            'æ' => "ae",
            'œ' => "oe",
            // The mark of a letter written as two code points.
            '\u{300}'..='\u{36f}' => "",
            _ => "_",
        };
        out.push_str(plain);
    }
    let mut out = out
        .split('_')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("_");
    out.truncate(48);
    if out.is_empty() {
        out = format!("point_{}", index + 1);
    }
    let base = out.clone();
    let mut n = 2;
    while !used.insert(out.clone()) {
        out = format!("{base}_{n}");
        n += 1;
    }
    out
}

/// Puts the saved points into the world's "Arnis Go" list, in place of those saved before.
fn write_pack(world: &Path, r: &Request) -> Result<Value, String> {
    if !world.join("level.dat").is_file() {
        return Err("The data pack needs a finished Java world.".into());
    }
    let (_, spots) = locate(r)?;
    let mut list = crate::go::List::load(world);
    let new: Vec<_> = r
        .points
        .iter()
        .zip(&spots)
        .enumerate()
        .filter(|(_, (_, s))| s.inside)
        .map(|(i, (p, s))| crate::go::Place {
            name: if p.name.trim().is_empty() {
                format!("Point {}", i + 1)
            } else {
                p.name.clone()
            },
            group: crate::go::MY_POINTS.into(),
            x: s.x,
            z: s.z,
            // `y` is where one stands: the ground is one below.
            y: s.y.map(|y| y.floor() as i32 - 1),
            yaw: p.yaw,
            ..Default::default()
        })
        .collect();
    list.add(new, Some(crate::go::MY_POINTS));
    list.write(world)?;
    let names: Vec<_> = list
        .places
        .iter()
        .filter(|p| !p.gone && p.group == crate::go::MY_POINTS)
        .map(|p| p.command.clone())
        .collect();
    Ok(json!({ "path": world.join("datapacks").join(crate::go::PACK), "names": names }))
}

/// Points given before the world exists: what the window holds (`"op": "pending"`).
static PENDING: std::sync::Mutex<Vec<Point>> = std::sync::Mutex::new(Vec::new());

pub(crate) struct Wanted {
    pub name: String,
    pub x: i32,
    pub z: i32,
    pub yaw: Option<f64>,
}

/// The saved points a run should put into its world, in the world's blocks: `--points`, what the
/// window holds and what was saved beside the world before.
pub(crate) fn wanted(world: &Path, args: &Args) -> Result<Vec<Wanted>, String> {
    let read = |file: &Path| -> Result<Vec<Point>, String> {
        let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", file.display()))
    };
    let saved = world.join("arnis_points.json");
    let mut points = if saved.is_file() {
        read(&saved)?
    } else {
        Vec::new()
    };
    if let Some(file) = &args.points {
        points.extend(read(file)?);
    }
    points.extend(PENDING.lock().map_err(|e| e.to_string())?.iter().cloned());
    if points.is_empty() {
        return Ok(Vec::new());
    }
    let frame = if args.infinite_city {
        Frame::Blocks
    } else if let Some(m) = Manifest::load(world)?.filter(|_| args.one_world) {
        Frame::Pinned(m.projection())
    } else {
        world_place(world)?
            .ok_or("The world has no metadata.json.")?
            .frame
    };
    points
        .iter()
        .map(|p| {
            let (x, z) = frame.block(p.lat, p.lon)?;
            Ok(Wanted {
                name: p.name.clone(),
                x,
                z,
                yaw: p.yaw,
            })
        })
        .collect()
}

/// Without a height the game is left to find the ground; `spreadplayers` reads the same in both editions.
fn command(s: &Spot, bedrock: bool) -> String {
    match s.y {
        Some(y) => format!("/tp @s {} {y} {}", s.x, s.z),
        None if bedrock => format!("/spreadplayers {} {} 0 1 @s", s.x, s.z),
        None => format!("/spreadplayers {} {} 0 1 false @s", s.x, s.z),
    }
}

/// Xaero's waypoint file, one line a point. Colons separate the fields, so names lose theirs.
fn xaero_lines(points: &[Point], spots: &[Spot]) -> String {
    points
        .iter()
        .zip(spots)
        .map(|(p, s)| {
            let name = p.name.replace([':', '\n', '\r'], " ");
            let initial = name
                .trim()
                .chars()
                .next()
                .map_or('A', |c| c.to_uppercase().next().unwrap_or(c));
            let y = s.y.map_or("~".to_string(), |y| y.floor().to_string());
            format!(
                "waypoint:{name}:{initial}:{}:{y}:{}:6:false:0:gui.xaero_default:false:0:0:false\n",
                s.x, s.z
            )
        })
        .collect()
}

/// JourneyMap's chat form of a waypoint, from its documentation: names take no quotes or commas.
fn journeymap_lines(points: &[Point], spots: &[Spot]) -> String {
    points
        .iter()
        .zip(spots)
        .map(|(p, s)| {
            let name = p.name.replace(['"', ',', '\'', '[', ']', '\n', '\r'], " ");
            let y = s.y.map_or(String::new(), |y| format!("y:{}, ", y.floor()));
            format!("[x:{}, {y}z:{}, name:{}]\n", s.x, s.z, name.trim())
        })
        .collect()
}

/// Appends to Xaero's own file when the mod's folder is already there, keeping a copy of it.
fn into_xaero(world: &Path, lines: &str) -> Result<Option<PathBuf>, String> {
    let Some((minecraft, folder)) = world
        .parent()
        .filter(|saves| world.is_dir() && saves.file_name().is_some_and(|n| n == "saves"))
        .and_then(|saves| saves.parent().zip(world.file_name()))
    else {
        return Ok(None);
    };
    let Some(mod_dir) = ["xaero/minimap", "XaeroWaypoints"]
        .iter()
        .map(|d| minecraft.join(d))
        .find(|d| d.is_dir())
    else {
        return Ok(None);
    };
    let dir = mod_dir.join(folder).join("dim%0");
    let file = dir.join("mw$default_1.txt");
    let io = |e: std::io::Error| format!("{}: {e}", file.display());
    std::fs::create_dir_all(&dir).map_err(io)?;
    let old = match std::fs::read_to_string(&file) {
        Ok(text) => {
            let mut n = 1;
            let mut backup = dir.join(format!("mw$default_1.arnis-backup-{n}"));
            while backup.exists() {
                n += 1;
                backup = dir.join(format!("mw$default_1.arnis-backup-{n}"));
            }
            std::fs::write(backup, &text).map_err(io)?;
            text
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(io(e)),
    };
    let mut text = old;
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    for line in lines.lines() {
        if !text.lines().any(|l| l == line) {
            text.push_str(line);
            text.push('\n');
        }
    }
    std::fs::write(&file, text).map_err(io)?;
    Ok(Some(file))
}

fn export(r: &Request) -> Result<Value, String> {
    let (_, spots) = locate(r)?;
    if spots.len() != r.points.len() {
        return Err("Choose an area first.".into());
    }
    let world = r.world.as_deref().map(Path::new);
    let (file, text) = match r.format.as_str() {
        "commands" => (
            "arnis_points_commands.txt",
            r.points
                .iter()
                .zip(&spots)
                .map(|(p, s)| {
                    format!(
                        "{}: {}\n",
                        p.name.replace(['\n', '\r'], " "),
                        command(s, r.bedrock)
                    )
                })
                .collect::<String>(),
        ),
        "xaero" => {
            let lines = xaero_lines(&r.points, &spots);
            if let Some(path) = world.map(|w| into_xaero(w, &lines)).transpose()?.flatten() {
                return Ok(json!({ "path": path, "intoMod": true }));
            }
            ("arnis_points_xaero.txt", lines)
        }
        "journeymap" => (
            "arnis_points_journeymap.txt",
            journeymap_lines(&r.points, &spots),
        ),
        other => return Err(format!("Unknown export: {other}")),
    };
    let folder = match (&r.folder, world) {
        (Some(folder), _) => PathBuf::from(folder),
        (None, Some(w)) if w.is_dir() => w.to_path_buf(),
        (None, Some(w)) => w.parent().unwrap_or(Path::new(".")).to_path_buf(),
        _ => return Err("No folder to save the file in.".into()),
    };
    let path = folder.join(file);
    std::fs::write(&path, &text).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(json!({ "path": path, "text": text }))
}

/// The saved points beside their world: inside a world folder, next to a .mcworld file.
fn points_file(world: &str) -> PathBuf {
    let path = Path::new(world);
    if path.is_dir() {
        path.join("arnis_points.json")
    } else {
        path.with_extension("points.json")
    }
}

fn answer(r: &Request) -> Result<Value, String> {
    let world = || r.world.as_deref().ok_or("No finished world.".to_string());
    match r.op.as_str() {
        "locate" => {
            let (source, points) = locate(r)?;
            Ok(json!({ "source": source, "points": points }))
        }
        "last" => {
            let last = LAST.lock().map_err(|e| e.to_string())?.clone();
            Ok(last.map_or(Value::Null, |(world, bbox)| {
                json!({ "world": world.is_file().then_some(&world).or(world.is_dir().then_some(&world)), "bbox": bbox })
            }))
        }
        "pending" => {
            *PENDING.lock().map_err(|e| e.to_string())? = r.points.clone();
            Ok(json!({ "points": r.points.len() }))
        }
        "pack" => write_pack(Path::new(world()?), r),
        "export" => export(r),
        "save" => {
            let path = points_file(world()?);
            let text = serde_json::to_vec_pretty(&r.points).map_err(|e| e.to_string())?;
            crate::world_utils::replace_file_atomically(&path, &text)
                .map_err(|e| format!("{}: {e}", path.display()))?;
            Ok(json!({ "path": path }))
        }
        "load" => {
            let text = std::fs::read_to_string(points_file(world()?)).unwrap_or_default();
            let points: Vec<Point> = serde_json::from_str(&text).unwrap_or_default();
            Ok(json!({ "points": points }))
        }
        other => Err(format!("Unknown request: {other}")),
    }
}

/// The one entry: a JSON request in, a JSON answer out.
pub fn handle(request: &str) -> Result<String, String> {
    let r: Request = serde_json::from_str(request).map_err(|e| e.to_string())?;
    answer(&r).map(|v| v.to_string())
}

#[cfg(feature = "gui")]
#[tauri::command]
pub async fn gui_points(request: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || handle(&request))
        .await
        .map_err(|e| e.to_string())?
}

#[cfg(test)]
#[path = "points_tests.rs"]
mod tests;
