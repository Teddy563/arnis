//! `--infinite-city`: a city with no end and no map data. Everything is a pure function of
//! the world seed and a block position, so any area can be built on its own and lines up
//! with its neighbours. The city is handed to the normal pipeline as made-up map elements.

use crate::args::{Args, GameMode, GenerationMode, MobSpawning, SignageLevel};
use crate::coordinate_system::cartesian::XZBBox;
use crate::coordinate_system::geographic::LLBBox;
use crate::element_processing::subprocessor::buildings_loot;
use crate::infinite_city_odd::{self as odd, Anomalies};
use crate::osm_parser::{OsmData, OsmElement};
use crate::projection::WebMercatorProjection;
use std::collections::{HashMap, HashSet};

/// The city is built one region at a time, each with `HALO` blocks round it that are made
/// but not written. A region therefore comes out the same whatever area was asked for.
pub const UNIT: i32 = 512;
const HALO: i32 = 128;
/// Map elements made past a region, so what reaches into the halo is built whole.
const MARGIN: i64 = 256;
/// The city's own ground: room below for cellars and tunnels.
pub const GROUND_Y: i32 = 0;
/// Without `--city-area` or `--bbox`: the square kilometre around block 0, 0.
pub const DEFAULT_AREA: [i32; 4] = [-512, -512, 511, 511];

/// Few chests hold food; iron is rare.
const LOOT: &str = include_str!("infinite_city_loot.json");

pub fn parse_area(s: &str) -> Result<[i32; 4], String> {
    let v: Vec<i32> = s
        .split(',')
        .map(|p| {
            p.trim()
                .parse()
                .map_err(|_| format!("not a block number: {p}"))
        })
        .collect::<Result<_, String>>()?;
    match v[..] {
        [x0, z0, x1, z1] if x0 < x1 && z0 < z1 => Ok([x0, z0, x1, z1]),
        _ => Err("X0,Z0,X1,Z1 with X0 < X1 and Z0 < Z1".to_string()),
    }
}

pub fn parse_point(s: &str) -> Result<[i32; 2], String> {
    let v: Vec<Option<i32>> = s.split(',').map(|p| p.trim().parse().ok()).collect();
    match v[..] {
        [Some(x), Some(z)] => Ok([x, z]),
        _ => Err("X,Z in blocks".to_string()),
    }
}

/// Where the player stands when `x, z` is asked for (`--city-spawn`): the start near it.
pub fn standing(seed: u64, level: Anomalies, x: i32, z: i32) -> (i32, i32) {
    let (x, z, _) = start_near(seed, level, (i64::from(x), i64::from(z)));
    (x, z)
}

fn projection() -> WebMercatorProjection {
    WebMercatorProjection::new(0.0, 0.0, 1.0)
}

/// The box of a block rectangle. Half a block in, so the One World's snap to whole chunks
/// does not add one.
fn bbox_of(x0: i32, z0: i32, x1: i32, z1: i32) -> Result<LLBBox, String> {
    let proj = projection();
    LLBBox::new(
        proj.lat_for_z(f64::from(z1) + 0.5),
        proj.lon_for_x(f64::from(x0) + 0.5),
        proj.lat_for_z(f64::from(z0) + 0.5),
        proj.lon_for_x(f64::from(x1) + 0.5),
    )
}

/// The regions the run is asked for, as (x, z) region numbers.
fn regions(args: &Args) -> Result<Vec<(i32, i32)>, String> {
    let [x0, z0, x1, z1] = match (args.city_area, &args.bbox) {
        (Some(area), _) => area,
        (None, Some(b)) => {
            let (r, _) = crate::projection::snap_bbox_to_chunks(&projection(), b)?;
            [r.min_x(), r.min_z(), r.max_x(), r.max_z()]
        }
        (None, None) => DEFAULT_AREA,
    };
    let span = |a: i32, b: i32| a.div_euclid(UNIT)..=b.div_euclid(UNIT);
    let mut all: Vec<(i32, i32)> = span(z0, z1)
        .flat_map(|rz| span(x0, x1).map(move |rx| (rx, rz)))
        .collect();
    // From 0, 0 outwards, so a new world's spawn is in the middle.
    all.sort_by_key(|&(x, z)| ((2 * x + 1).pow(2) + (2 * z + 1).pow(2), z < 0, x < 0));
    Ok(all)
}

/// How far from 0, 0 the start is looked for, how much street it looks along.
const START: i64 = 60;
pub const VIEW: i64 = 80;

/// The start of a world: [`start_near`] its 0, 0.
pub fn start(seed: u64, level: Anomalies) -> (i32, i32, f32) {
    start_near(seed, level, (0, 0))
}

/// Where a new player starts and which way they look: a street crossing under open sky near
/// `cx, cz`, facing [`VIEW`] blocks of street with nothing in the way at eye height. A seed with
/// no such spot within `START` blocks looks further out.
pub fn start_near(seed: u64, level: Anomalies, (cx, cz): (i64, i64)) -> (i32, i32, f32) {
    use crate::infinite_city_column::{Column, Mat};
    use crate::infinite_city_map::{above, ground, kind};
    let mut col = Column::default();
    // whether nothing built stands in the column between these heights
    let mut clear = |x: i64, z: i64, y0: i32, y1: i32| {
        col.ops.clear();
        above(seed, level, x, z, &mut col);
        !col.ops
            .iter()
            .any(|o| !matches!(o.mat, Mat::Air | Mat::Water) && o.y1 >= y0 && o.y0 <= y1)
    };
    let road = |x: i64, z: i64| {
        matches!(
            ground(seed, level, x, z).kind,
            kind::STREET | kind::AVENUE | kind::BRIDGE
        )
    };
    for reach in [START, 2 * START, 8 * START] {
        // crossings first, then the nearest
        let mut spots = Vec::new();
        let i0 = cx.div_euclid(AVENUE);
        let strips = reach / AVENUE + 2;
        for i in i0 - strips..=i0 + strips {
            for z in cz - reach..=cz + reach {
                let x = avenue_x(seed, i, z);
                let off = (x - cx) * (x - cx) + (z - cz) * (z - cz);
                if off > reach * reach {
                    continue;
                }
                let j = (z + CROSS / 2).div_euclid(CROSS);
                let crossing = (j - 1..=j + 1).any(|j| {
                    [i - 1, i]
                        .iter()
                        .any(|&s| cross_street(seed, s, j) && cross_z(seed, s, j) == z)
                });
                spots.push((!crossing, off, x, z, i));
            }
        }
        spots.sort_unstable();
        // first a view with nothing over its near half, then any view at head height
        for (open_above, &(_, _, x, z, i)) in [24, 3]
            .into_iter()
            .flat_map(|h| spots.iter().map(move |s| (h, s)))
        {
            if !road(x, z) || !(-4..=4).all(|dx| (-4..=4).all(|dz| clear(x + dx, z + dz, 1, 320))) {
                continue;
            }
            // along the avenue either way, then along the cross streets
            let ends = [
                (avenue_x(seed, i, z + VIEW), z + VIEW),
                (avenue_x(seed, i, z - VIEW), z - VIEW),
                (x + VIEW, z),
                (x - VIEW, z),
            ];
            for (tx, tz) in ends {
                let (dx, dz) = (tx - x, tz - z);
                let steps = dx.abs().max(dz.abs());
                let open = (1..=steps).all(|n| {
                    let at = |from: i64, by: i64| {
                        from + (by as f64 * n as f64 / steps as f64).round() as i64
                    };
                    let (px, pz) = (at(x, dx), at(z, dz));
                    road(px, pz) && clear(px, pz, 1, if n <= VIEW / 2 { open_above } else { 3 })
                });
                if open {
                    let yaw = (-(dx as f64).atan2(dz as f64).to_degrees()).round() as f32;
                    return (x as i32, z as i32, yaw);
                }
            }
        }
    }
    (
        avenue_x(seed, cx.div_euclid(AVENUE), cz) as i32,
        cz as i32,
        0.0,
    )
}

/// "Arnis World N [Infinite]": the folder of this seed's world if there is one, else the next
/// free number, so another run of the same seed adds to the same world.
pub fn world_folder(saves: &std::path::Path, seed: u64) -> String {
    crate::world_utils::tagged_world_folder(saves, "Infinite", "", &|dir| {
        std::fs::read_to_string(dir.join("arnis_one_world.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
            .is_some_and(|v| v["seed"].as_u64() == Some(seed))
    })
}

/// Everything the city fixes: no downloads, no real places, one persistent world whose
/// block 0, 0 is the city's 0, 0. A run of one region goes on; a larger one builds its
/// regions one by one as runs of their own and ends the program.
pub fn apply(args: &mut Args) -> Result<(), String> {
    if args.file.is_some() || args.local_data.is_some() || args.mapillary_token.is_some() {
        return Err("--infinite-city takes no map data (--file, --local-data, Mapillary)".into());
    }
    set_city_share(args.city_share);
    let regions = regions(args)?;
    if regions.len() > 1 {
        std::process::exit(if build_each(&regions)? { 0 } else { 1 });
    }
    let (rx, rz) = regions[0];
    println!(
        "Arnis Infinite: seed {}, city rules version {CITY_RULES}.",
        args.seed.unwrap_or(0)
    );
    let (x, z) = (rx * UNIT, rz * UNIT);
    args.city_area = Some([x, z, x + UNIT - 1, z + UNIT - 1]);
    args.bbox = Some(bbox_of(x, z, x + UNIT - 1, z + UNIT - 1)?);
    args.units.halo_blocks = HALO;
    settings(args)
}

/// The settings of a live Infinite session: the city's own, but the host itself is online
/// (its tiles are offline, the server downloads are not).
pub fn live_settings(args: &mut Args) -> Result<(), String> {
    set_city_share(args.city_share);
    settings(args)?;
    args.offline = false;
    Ok(())
}

/// The settings every Infinite world has, however much of it is built.
pub fn settings(args: &mut Args) -> Result<(), String> {
    args.one_world = true;
    args.origin = Some((0.0, 0.0));
    if args.world_name.is_none() {
        let seed = args.seed.unwrap_or(0);
        args.world_name = Some(match &args.path {
            Some(saves) => world_folder(saves, seed),
            None => "Arnis World 1 [Infinite]".to_string(),
        });
    }
    args.scale = 1.0;
    args.mode = GenerationMode::GeoOnly;
    args.ground_level = GROUND_Y;
    args.fillground = true;
    args.vanilla_height = true;
    args.interior = true;
    args.offline = true;
    args.no_update_check = true;
    args.no_tile_archive = true;
    args.overture = false;
    args.use_3d = false;
    args.published_models = Some(false);
    args.parked_cars = false;
    args.signage = SignageLevel::None;
    args.mob_spawning = MobSpawning::Off;
    args.gamemode = GameMode::Survival;
    args.map_item = false;
    args.canopy_height = false;
    args.lidar = false;
    args.field_parcels = None;
    // Small oaks and birches: the tree packs would pick African species at 0, 0.
    args.legacy_trees = true;
    if args.loot_table.is_none() {
        let table = serde_json::from_str(LOOT).map_err(|e| e.to_string())?;
        buildings_loot::set_loot_table(table);
    }
    Ok(())
}

/// This command line once per region, in turn: the world takes one writer at a time.
fn build_each(regions: &[(i32, i32)]) -> Result<bool, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut rest = Vec::new();
    let mut argv = std::env::args_os().skip(1);
    while let Some(a) = argv.next() {
        let s = a.to_string_lossy();
        if s == "--city-area" || s == "--bbox" {
            argv.next();
        } else if !s.starts_with("--city-area=") && !s.starts_with("--bbox=") {
            rest.push(a);
        }
    }
    for (n, &(rx, rz)) in regions.iter().enumerate() {
        println!(
            "Arnis Infinite: region {rx},{rz} ({} of {})",
            n + 1,
            regions.len()
        );
        let (x, z) = (rx * UNIT, rz * UNIT);
        let area = format!("--city-area={x},{z},{},{}", x + UNIT - 1, z + UNIT - 1);
        let status = std::process::Command::new(&exe)
            .args(&rest)
            .arg(area)
            .status()
            .map_err(|e| e.to_string())?;
        if !status.success() {
            return Ok(false);
        }
    }
    Ok(true)
}

// ---------------------------------------------------------------- sky and rules

/// What is above the city.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, clap::ValueEnum)]
pub enum Sky {
    /// Short view, grey, no sun.
    Fog,
    /// A warm hazy day with a pale sun.
    #[default]
    Haze,
}

/// A biome with the city's colours, said both ways: `effects` is read by games before 1.21.11,
/// `attributes` from it on, and each passes over what it does not know. So the pack needs no
/// overlay, whose form differs from game to game.
fn biome(sky: Sky) -> serde_json::Value {
    let (fog, blue, start, end) = match sky {
        Sky::Fog => (0x8b96a2, 0x7f8a96, 4.0, 64.0),
        Sky::Haze => (0xd9d6cc, 0xc5cdd2, 128.0, 384.0),
    };
    let mut b = serde_json::json!({
        "has_precipitation": false,
        "temperature": 0.5,
        "downfall": 0.5,
        "effects": {
            "water_color": 0x3f76a8,
            "water_fog_color": 0x1d3a52,
            "fog_color": fog,
            "sky_color": blue,
            "grass_color": 0x6b7562,
            "foliage_color": 0x5f6b58,
        },
        "spawners": {},
        "spawn_costs": {},
        "carvers": [],
        "features": [],
    });
    b["attributes"] = serde_json::json!({
        "minecraft:visual/fog_color": format!("#{fog:06x}"),
        "minecraft:visual/sky_color": format!("#{blue:06x}"),
        "minecraft:visual/fog_start_distance": start,
        "minecraft:visual/fog_end_distance": end,
    });
    b
}

/// Fog, grey sky and the survival rules of a new city world. Vanilla only: a data pack that
/// recolours the two biomes the world shows, and overcast weather that never clears (no sun).
pub fn dress(args: &Args, world: &std::path::Path) -> Result<(), String> {
    let sky = args.sky;
    let pack = world.join("datapacks").join("infinite_city");
    let write = |path: std::path::PathBuf, v: &serde_json::Value| -> Result<(), String> {
        std::fs::create_dir_all(path.parent().unwrap_or(&pack)).map_err(|e| e.to_string())?;
        std::fs::write(&path, v.to_string()).map_err(|e| e.to_string())
    };
    write(
        pack.join("pack.mcmeta"),
        &serde_json::json!({
            "pack": {
                "description": "Arnis Infinite: sky",
                "pack_format": 61,
                "supported_formats": { "min_inclusive": 61, "max_inclusive": i32::MAX },
                "min_format": [61, 0],
                "max_format": [i32::MAX, i32::MAX],
            },
        }),
    )?;
    for name in ["plains", "the_void"] {
        let file = format!("data/minecraft/worldgen/biome/{name}.json");
        write(pack.join(&file), &biome(sky))?;
    }
    crate::world_utils::set_city_rules(world, sky == Sky::Fog)?;
    let [x, z] = args.city_spawn.unwrap_or([0, 0]);
    let near = (i64::from(x), i64::from(z));
    crate::world_utils::set_spawn_yaw(
        world,
        start_near(args.seed.unwrap_or(0), args.anomalies, near).2,
    )?;
    if let Some([x, z]) = args.city_spawn {
        let (x, z) = standing(args.seed.unwrap_or(0), args.anomalies, x, z);
        crate::world_utils::set_spawn_in_level_dat(world, x, args.ground_level + 1, z)?;
        println!("Arnis Infinite: the player starts at {x}, {z}.");
    }
    Ok(())
}

// ---------------------------------------------------------------- the layout

pub use crate::infinite_city_plan::*;

/// Map elements being collected. Ids come from positions, so a thing has the same id in
/// every run that makes it.
struct Map {
    proj: WebMercatorProjection,
    out: Vec<OsmElement>,
    nodes: HashMap<(i64, i64), u64>,
    ways: HashSet<u64>,
}

/// Node of a block position: unique within the world border.
fn node_id(x: i64, z: i64) -> u64 {
    (((x + (1 << 25)) as u64) << 26) | (z + (1 << 25)) as u64
}

impl Map {
    fn node(&mut self, x: i64, z: i64, tags: &[(&str, &str)]) -> u64 {
        // A tagged node is its own element, apart from any way corner at the same spot.
        let id = node_id(x, z) | if tags.is_empty() { 0 } else { 1 << 58 };
        if self.nodes.insert((x, z), id) != Some(id) {
            self.out.push(OsmElement {
                r#type: "node".into(),
                id,
                lat: Some(self.proj.lat_for_z(z as f64 + 0.5)),
                lon: Some(self.proj.lon_for_x(x as f64 + 0.5)),
                nodes: None,
                tags: (!tags.is_empty()).then(|| owned(tags)),
                members: Vec::new(),
            });
        }
        id
    }

    /// Makes the way just added go through these tagged nodes, so the door is part of its wall.
    fn door(&mut self, doors: &[(i64, i64, u64)]) {
        let plain: Vec<(u64, u64)> = doors
            .iter()
            .map(|&(x, z, id)| (node_id(x, z), id))
            .collect();
        if let Some(nodes) = self.out.last_mut().and_then(|e| e.nodes.as_mut()) {
            for n in nodes {
                if let Some(&(_, door)) = plain.iter().find(|p| p.0 == *n) {
                    *n = door;
                }
            }
        }
    }

    fn way(&mut self, points: &[(i64, i64)], tags: &[(&str, &str)]) {
        let nodes: Vec<u64> = points.iter().map(|&(x, z)| self.node(x, z, &[])).collect();
        // Named by its first two corners and what it is, so overlaps keep separate ids.
        let mut h = mix(node_id(points[0].0, points[0].1)) ^ node_id(points[1].0, points[1].1);
        for (k, v) in tags.iter().take(2) {
            for b in k.bytes().chain(v.bytes()) {
                h = mix(h ^ u64::from(b));
            }
        }
        let id = (h >> 8) | 1 << 59;
        if self.ways.insert(id) {
            self.out.push(OsmElement {
                r#type: "way".into(),
                id,
                lat: None,
                lon: None,
                nodes: Some(nodes),
                tags: Some(owned(tags)),
                members: Vec::new(),
            });
        }
    }

    /// A closed way round the blocks `x0..=x1, z0..=z1`.
    fn rect(&mut self, x0: i64, z0: i64, x1: i64, z1: i64, tags: &[(&str, &str)]) {
        self.way(&[(x0, z0), (x1, z0), (x1, z1), (x0, z1), (x0, z0)], tags);
    }
}

fn owned(tags: &[(&str, &str)]) -> HashMap<String, String> {
    tags.iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn city_block(map: &mut Map, seed: u64, level: Anomalies, b: Block) {
    let plan = plan(seed, &b);
    let glitched = crate::infinite_city_glitch::district_of(seed, level, b.i, b.j).is_some();
    // Paving out to the middle of the streets, so no strip of grass is left beside them.
    map.rect(
        b.out.0,
        b.z0 - 4,
        b.out.1,
        b.z1 + 4,
        &[
            ("highway", "pedestrian"),
            ("area", "yes"),
            ("surface", plan.paving),
        ],
    );
    if glitched || open_land(seed, (b.x0 + b.x1) / 2, (b.z0 + b.z1) / 2) {
        return;
    }
    if b.kind == Kind::Square && plan.yards.len() == 1 {
        let (cx, cz) = ((b.x0 + b.x1) / 2, (b.z0 + b.z1) / 2);
        map.node(cx, cz, &[("man_made", "water_well")]);
        for (x, z) in square_trees(&b) {
            map.node(x, z, &[("natural", "tree")]);
        }
        map.node(cx - 6, cz, &[("amenity", "bench")]);
        map.node(cx + 6, cz, &[("amenity", "bench")]);
        return;
    }
    let site = crate::infinite_city_family::site(seed, level, b.i, b.j);
    let taken = |x0: i64, x1: i64| {
        site.as_ref()
            .is_some_and(|s| crate::infinite_city_family::takes(s, x0, x1))
    };
    let span = |points: &[(i64, i64)]| {
        points
            .iter()
            .fold((i64::MAX, i64::MIN), |s, p| (s.0.min(p.0), s.1.max(p.0)))
    };
    for lot in &plan.lots {
        let (from, to) = span(&lot.outline);
        if taken(from, to) {
            continue;
        }
        let mut ring = lot.outline.clone();
        ring.push(ring[0]);
        let tags: Vec<(&str, &str)> = lot.tags.iter().map(|(k, v)| (*k, v.as_str())).collect();
        map.way(&ring, &tags);
    }
    for (points, tags) in &plan.lines {
        let (from, to) = span(points);
        if taken(from, to) {
            continue;
        }
        map.way(points, tags);
    }
    for yard in green_yards(seed, level, &b, &plan) {
        let [x0, z0, x1, z1] = yard.rect;
        if taken(x0, x1) {
            continue;
        }
        map.rect(x0, z0, x1, z1, &[("landuse", "grass")]);
        for (x, z) in yard.trees {
            map.node(x, z, &[("natural", "tree")]);
        }
    }
}

/// The streets of the strip east of avenue `i`, and that avenue.
fn streets(map: &mut Map, seed: u64, level: Anomalies, i: i64, z0: i64, z1: i64) {
    let (kind, width) = if avenue_half(seed, i) > 4 {
        ("secondary", "9")
    } else {
        ("residential", "5")
    };
    // Ways of four pieces each, starting at the same rows whatever area is asked for.
    for k in z0.div_euclid(4 * BEND)..=z1.div_euclid(4 * BEND) {
        let points: Vec<(i64, i64)> = (4 * k..=4 * k + 4)
            .map(|n| (avenue_x(seed, i, n * BEND), n * BEND))
            .collect();
        map.way(
            &points,
            &[("highway", kind), ("width", width), ("lit", "yes")],
        );
    }
    for j in z0.div_euclid(CROSS) - 1..=z1.div_euclid(CROSS) + 1 {
        if !cross_street(seed, i, j) {
            continue;
        }
        let z = cross_z(seed, i, j);
        let (a, b) = (avenue_x(seed, i, z), avenue_x(seed, i + 1, z));
        map.way(
            &[(a, z), (b, z)],
            &[("highway", "residential"), ("width", "5")],
        );
        // Some streets run under a house; a few are shut by one.
        if let Some(([x0, z0, x1, z1], levels, min, colour)) = street_house(seed, level, i, j) {
            let levels = levels.to_string();
            let mut tags = vec![
                ("building", "apartments"),
                ("building:levels", levels.as_str()),
                ("building:colour", colour),
                ("roof:shape", "flat"),
            ];
            if min > 0 {
                tags.push(("building:min_level", "2"));
            }
            if min > 0 {
                map.rect(x0, z0, x1, z1, &tags);
            } else {
                // Where the street is shut it ends at a wall with a door in it.
                let (w, e) = (
                    map.node(x0, z, &[("entrance", "yes")]),
                    map.node(x1, z, &[("entrance", "yes")]),
                );
                map.way(
                    &[
                        (x0, z0),
                        (x1, z0),
                        (x1, z),
                        (x1, z1),
                        (x0, z1),
                        (x0, z),
                        (x0, z0),
                    ],
                    &tags,
                );
                map.door(&[(x0, z, w), (x1, z, e)]);
            }
        }
    }
}

/// The avenues that cross the grid at a slant.
fn diagonals(map: &mut Map, seed: u64, [x0, z0, x1, z1]: [i64; 4]) {
    const PIECE: i64 = 100;
    let (a, b) = (diagonal(seed, x0, z0).1, diagonal(seed, x1, z1).1);
    for n in a - 1..=b + 1 {
        let z_at = |x: i64| {
            ((diagonal_at(seed, n) * 149f64.sqrt() - 7.0 * x as f64) / 10.0).round() as i64
        };
        for k in x0.div_euclid(PIECE)..=x1.div_euclid(PIECE) {
            let (p, q) = (k * PIECE, (k + 1) * PIECE);
            if z_at(p).max(z_at(q)) >= z0 && z_at(p).min(z_at(q)) <= z1 {
                map.way(
                    &[(p, z_at(p)), (q, z_at(q))],
                    &[("highway", "secondary"), ("width", "9"), ("lit", "yes")],
                );
            }
        }
    }
}

/// The map of the city over `rect` and `MARGIN` around it.
pub fn elements(seed: u64, level: Anomalies, rect: &XZBBox) -> Vec<OsmElement> {
    let mut map = Map {
        proj: projection(),
        out: Vec::new(),
        nodes: HashMap::new(),
        ways: HashSet::new(),
    };
    let (x0, x1) = (
        i64::from(rect.min_x()) - MARGIN,
        i64::from(rect.max_x()) + MARGIN,
    );
    let (z0, z1) = (
        i64::from(rect.min_z()) - MARGIN,
        i64::from(rect.max_z()) + MARGIN,
    );
    for i in x0.div_euclid(AVENUE) - 1..=x1.div_euclid(AVENUE) + 1 {
        streets(&mut map, seed, level, i, z0, z1);
        for j in z0.div_euclid(CROSS) - 1..=z1.div_euclid(CROSS) + 1 {
            if let Some(b) = block(seed, i, j) {
                city_block(&mut map, seed, level, b);
            }
        }
    }
    diagonals(&mut map, seed, [x0, z0, x1, z1]);
    map.out
}

/// The city as the pipeline's map data for `bbox`.
pub fn osm(args: &Args, bbox: &LLBBox) -> Result<OsmData, String> {
    let (rect, _) = crate::projection::snap_bbox_to_chunks(&projection(), bbox)?;
    let seed = args.seed.unwrap_or(0);
    // What this region holds, for whoever wants to walk there.
    let own = args.city_area.unwrap_or(DEFAULT_AREA).map(i64::from);
    for line in odd::list(seed, args.anomalies, own) {
        println!("Arnis Infinite anomaly: {line}");
    }
    let [x0, z0, x1, z1] = own;
    for i in x0.div_euclid(AVENUE) - 1..=x1.div_euclid(AVENUE) + 1 {
        for j in z0.div_euclid(CROSS) - 1..=z1.div_euclid(CROSS) + 1 {
            let Some(b) = block(seed, i, j) else { continue };
            if (x0..=x1).contains(&((b.x0 + b.x1) / 2)) && (z0..=z1).contains(&((b.z0 + b.z1) / 2))
            {
                for line in crate::infinite_city_rooms::report(seed, i, j) {
                    println!("Arnis Infinite {line}");
                }
            }
        }
    }
    Ok(OsmData::from_elements(elements(
        seed,
        args.anomalies,
        &rect,
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// The plan of seed 7, boiled down to one number. When this fails, the same seed now
    /// gives another city: raise `CITY_RULES`, then write the new numbers here.
    #[test]
    fn a_changed_plan_needs_a_new_rules_version() {
        fn eat(h: &mut u64, bytes: &[u8]) {
            for &b in bytes {
                *h = (*h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
            }
        }
        let mut h = 0xcbf2_9ce4_8422_2325;
        let rect = XZBBox::rect_from_min_max(0, 0, 511, 511).unwrap();
        for e in elements(7, Anomalies::default(), &rect) {
            let tags: BTreeMap<_, _> = e.tags.unwrap_or_default().into_iter().collect();
            eat(
                &mut h,
                format!("{} {:?} {tags:?}", e.id, e.nodes).as_bytes(),
            );
        }
        // what stands on each cell, over enough land to meet the rare things
        let mut col = crate::infinite_city_column::Column::default();
        for z in (-1536..1536).step_by(5) {
            for x in (-1536..1536).step_by(5) {
                col.ops.clear();
                let c = crate::infinite_city_map::above(7, Anomalies::default(), x, z, &mut col);
                eat(&mut h, format!("{c:?} {:?}", col.ops).as_bytes());
            }
        }
        assert_eq!((CITY_RULES, h), (4, 6_681_421_018_360_104_573));
    }

    fn map_of(rect: [i32; 4]) -> BTreeMap<u64, String> {
        let [x0, z0, x1, z1] = rect;
        let rect = XZBBox::rect_from_min_max(x0, z0, x1, z1).unwrap();
        elements(7, Anomalies::Normal, &rect)
            .into_iter()
            .map(|e| {
                (
                    e.id,
                    format!(
                        "{:?}{:?}{:?}{:?}",
                        e.nodes,
                        e.tags.map(BTreeMap::from_iter),
                        e.lat,
                        e.lon
                    ),
                )
            })
            .collect()
    }

    #[test]
    fn the_same_thing_is_made_from_any_area() {
        let a = map_of([-512, -512, -1, -1]);
        let b = map_of([-256, -256, 255, 255]);
        let shared: Vec<_> = a.keys().filter(|k| b.contains_key(k)).collect();
        assert!(shared.len() > 500, "{}", shared.len());
        for id in shared {
            assert_eq!(a[id], b[id], "element {id}");
        }
    }

    #[test]
    fn blocks_keep_their_size_and_heights_their_range() {
        let mut heights = [i64::MAX, 0];
        let mut kinds = std::collections::HashSet::new();
        for i in -40..40 {
            for j in -40..40 {
                let Some(b) = block(3, i, j) else { continue };
                assert!((30..=125).contains(&(b.x1 - b.x0)), "{b:?}");
                assert!((28..=180).contains(&(b.z1 - b.z0)), "{b:?}");
                kinds.insert(format!("{:?}", b.district));
                let n = floors(3, b.x0, b.z0, &mut Rng::new(3, 99, i, j));
                heights = [heights[0].min(n), heights[1].max(n)];
            }
        }
        assert!(heights[0] == 2 && heights[1] >= 45, "{heights:?}");
        assert_eq!(kinds.len(), 6);
    }

    #[test]
    fn no_house_stands_in_the_diagonal_avenue() {
        for i in -15..15 {
            for j in -15..15 {
                let Some(b) = block(3, i, j) else { continue };
                assert!(plan(3, &b).lots.iter().all(|l| !on_diagonal(3, &l.outline)));
            }
        }
    }

    /// A junction is plain where both strips beside an avenue have a street at about one row.
    #[test]
    fn a_third_of_the_junctions_are_no_plain_crossing() {
        let (mut all, mut plain) = (0, 0);
        for i in -30..30 {
            for j in -30..30 {
                if no_street(3, i, j) {
                    continue;
                }
                all += 1;
                let z = cross_z(3, i, j);
                plain += i32::from(
                    (j - 1..=j + 1)
                        .any(|k| !no_street(3, i - 1, k) && (cross_z(3, i - 1, k) - z).abs() <= 5),
                );
            }
        }
        assert!(plain * 3 < all * 2, "{plain} of {all}");
    }

    /// What a region says about the streets is what it says when built with its neighbours.
    #[test]
    fn a_region_alone_has_the_streets_it_has_among_others() {
        let roads = |x1| -> std::collections::BTreeSet<(u64, Vec<u64>)> {
            let rect = XZBBox::rect_from_min_max(0, 0, x1, 511).unwrap();
            elements(7, Anomalies::default(), &rect)
                .into_iter()
                .filter(|e| e.tags.as_ref().is_some_and(|t| t.contains_key("highway")))
                .map(|e| (e.id, e.nodes.unwrap_or_default()))
                .collect()
        };
        assert!(roads(511).is_subset(&roads(1023)));
    }

    #[test]
    fn the_start_is_under_open_sky_with_a_long_view() {
        // the centre of a world, and of a single region as `--city-spawn` asks for it
        let far: Vec<_> = (0..30u64)
            .flat_map(|seed| [(seed, 0), (seed, 256)])
            .filter_map(|(seed, c)| {
                let (x, z, _) = start_near(seed, Anomalies::default(), (c, c));
                let d = f64::from(x - c as i32).hypot(f64::from(z - c as i32));
                (d > START as f64).then_some((seed, x, z))
            })
            .collect();
        assert!(far.is_empty(), "beyond {START} blocks: {far:?}");
    }

    #[test]
    fn avenues_are_without_gaps_on_both_sides_of_zero() {
        for z in -1000..1000 {
            assert!(
                (avenue_x(5, -3, z + 1) - avenue_x(5, -3, z)).abs() <= 1,
                "at {z}"
            );
        }
    }

    #[test]
    fn a_run_is_cut_into_whole_regions_from_the_middle() {
        let mut args: Args =
            <Args as clap::Parser>::parse_from(["arnis", "--output-dir", ".", "--infinite-city"]);
        assert_eq!(
            regions(&args).unwrap(),
            [(0, 0), (-1, 0), (0, -1), (-1, -1)]
        );
        args.city_area = Some([-1, 10, 0, 20]);
        assert_eq!(regions(&args).unwrap(), [(0, 0), (-1, 0)]);
    }

    #[test]
    fn the_loot_table_holds() {
        let table: buildings_loot::LootTable = serde_json::from_str(LOOT).unwrap();
        assert!(table.themes.len() > 3);
    }

    #[test]
    fn anomalies_do_not_depend_on_the_area_and_can_be_off() {
        let all = odd::list(7, Anomalies::Normal, [-1024, -1024, 1023, 1023]);
        let part = odd::list(7, Anomalies::Normal, [0, 0, 511, 511]);
        for line in part.iter().filter(|l| !l.starts_with("Tunnel")) {
            assert!(all.contains(line), "{line}");
        }
        assert!(all.len() > 10, "{}", all.len());
        assert!(odd::list(7, Anomalies::Off, [-1024, -1024, 1023, 1023]).is_empty());
    }

    #[test]
    fn about_one_tower_hangs_in_a_square_kilometre() {
        let hanging = odd::list(7, Anomalies::Normal, [-5000, -5000, 4999, 4999])
            .iter()
            .filter(|l| l.starts_with("HangingTower"))
            .count();
        println!("hanging towers in 100 km2: {hanging}");
        assert!((35..=80).contains(&hanging), "{hanging}");
    }

    /// The rooms of two blocks side by side are the same from any area, and mostly lit.
    #[test]
    fn rooms_blocks_are_a_sixth_and_their_fronts_mostly_lit() {
        let (mut rooms, mut all, mut windows, mut dark) = (0, 0, 0, 0);
        for i in -40..40 {
            for j in -40..40 {
                let Some(b) = block(7, i, j) else { continue };
                if open_land(7, (b.x0 + b.x1) / 2, (b.z0 + b.z1) / 2) {
                    continue;
                }
                all += 1;
                rooms += i32::from(b.kind == Kind::Rooms);
                if let Some(line) = crate::infinite_city_rooms::report(7, i, j).pop() {
                    let n: Vec<u32> = line
                        .split(|c: char| !c.is_ascii_digit())
                        .filter_map(|p| p.parse().ok())
                        .collect();
                    windows += n[0];
                    dark += n[1];
                }
            }
        }
        println!("rooms blocks {rooms} of {all}, dark windows {dark} of {windows}");
        assert!((all / 10..=all / 4).contains(&rooms), "{rooms} of {all}");
        assert!(
            dark * 20 > windows && dark * 5 < windows,
            "{dark} of {windows}"
        );
    }
}
