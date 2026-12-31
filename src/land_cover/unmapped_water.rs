//! ESA reads the shadows of towers as water. Water no OSM water accounts for goes back to
//! land where OSM maps streets and buildings over it, or where every sign says it is a puddle
//! between them, and the ground under it is refilled. Whatever is in doubt stays water.
use std::collections::{BTreeMap, HashMap, VecDeque};

use rayon::prelude::*;

use crate::clipping::clip_water_ring_to_bbox;
use crate::coordinate_system::cartesian::XZBBox;
use crate::element_processing::highways::area_under_ground;
use crate::element_processing::waterways::{
    is_channel_waterway, is_underground_waterway, ChannelShape,
};
use crate::land_cover::osm_land_override::{
    band_cells, dilate, fill_rings, get_bit, is_building, is_deck_structure, is_ring_closed,
    is_water_area_relation, is_water_area_way, land_line_half_width, over_water_half_width,
    relation_rings, set_bit, stamp_channel, stamp_line, water_bits, GridMap,
};
use crate::land_cover::{water_distance_after_drop, LandCoverData, LC_BUILT_UP, LC_WATER};
use crate::osm_parser::{ProcessedElement, ProcessedNode, ProcessedWay};

/// Share of a region under OSM roads and buildings from which it is land.
const MIN_LAND_SHARE: f64 = 0.3;

/// A region past this size needs half of it under land: a basin cut off from the sea can be
/// this big, a tower's shadow seldom is.
const LARGE_REGION_M2: f64 = 5_000.0;
const LARGE_LAND_SHARE: f64 = 0.5;

/// No tower's shadow is this big.
const MAX_REGION_M2: f64 = 50_000.0;

/// The largest puddle between buildings: a block's yard, about 140 m square. Past it, water
/// with no map entry may as well be a pond or a basin.
const PUDDLE_M2: f64 = 20_000.0;

/// How far, in blocks, a building stands by a puddle; never past the halo.
const PUDDLE_REACH: i32 = 48;

/// Water this close to anything that speaks of real water, in shore bands, stays.
const WET_GUARD: i32 = 2;

/// South of this the sun stands too high for tall blocks to read as water: a small patch
/// between houses there is a canal or a pond as likely as not, and stays.
const PUDDLE_LATITUDE: f64 = 55.0;

/// From this latitude the low sun throws long shadows, and every unmapped cell on town ground
/// goes, however large its patch.
const SHADOW_LATITUDE: f64 = 66.0;

/// Town ground this low over the sea may be a port, whose water the map has as coastline only.
const TOWN_FLOOR_M: f64 = 10.0;

/// Where the sun is low, and how high town water must stand to go.
pub struct Sun<'a> {
    /// The latitude of a world row, the same in every job.
    pub latitude: &'a dyn Fn(i32) -> f64,
    /// The height under which town water stays; none without elevation.
    pub floor: Option<f32>,
}

/// The Y over which town ground is no port's.
pub fn town_floor(sea_y: f64, blocks_per_meter: f64) -> f32 {
    (sea_y + TOWN_FLOOR_M * blocks_per_meter) as f32
}

/// How far a world column shifts the shadow line, so it does not cut water dead straight.
fn ragged(x: i32) -> i32 {
    let x = f64::from(x);
    (40.0 * (x / 97.0).sin() + 20.0 * (x / 31.0).sin()) as i32
}

/// Rounds of relaxation the refilled ground gets at most.
const MAX_RELAX_ROUNDS: usize = 2_000;

/// Largest change in a round, in blocks, at which the refilled ground has settled.
const RELAX_TOLERANCE: f32 = 0.01;

/// Side of the blocks `refill_dropped` looks for pulled land in, in cells.
const REFILL_BLOCK: usize = 256;

/// Side of the tiles that tell which OSM elements lie near a patch, in cells.
const TILE: usize = 64;

/// Turns water ESA alone sees back to land where OSM maps land over it, and returns the cells.
/// `terrain`, the heights on the land cover's grid and their blocks per metre, gets back the
/// ground the leveling took. Run it while the land cover holds only the water the leveling left.
#[allow(clippy::too_many_arguments)]
pub fn drop_unmapped_water(
    land_cover: &mut LandCoverData,
    terrain: Option<(&mut [Vec<f32>], f64)>,
    world_width: usize,
    world_height: usize,
    elements: &[ProcessedElement],
    xzbbox: &XZBBox,
    scale: f64,
    channels: ChannelShape,
    region_halo: Option<i32>,
    sun: &Sun,
) -> usize {
    let (width, height) = (land_cover.width, land_cover.height);
    if width < 2 || height < 2 || world_width < 2 || world_height < 2 {
        return 0;
    }
    let words = (width * height).div_ceil(64);
    let water = water_bits(&land_cover.grid, width, height);
    if water.iter().all(|&w| w == 0) {
        return 0;
    }
    let map = GridMap {
        min_x: xzbbox.min_x(),
        min_z: xzbbox.min_z(),
        sx: (width as f64 - 1.0) / (world_width as f64 - 1.0),
        sz: (height as f64 - 1.0) / (world_height as f64 - 1.0),
        width,
        height,
        ox: 0.0,
        oz: 0.0,
    };
    let band = band_cells(land_cover.cells_per_meter);
    let (unmapped, channel) = unmapped_water(&water, elements, &map, xzbbox, channels, band);
    let cell_m2 = land_cover.cells_per_meter * land_cover.cells_per_meter;
    let too_big = |cells: usize| cells as f64 / cell_m2 > MAX_REGION_M2;
    let mut seen = vec![0u64; words];
    let mut patches = candidate_patches(&unmapped, &channel, &mut seen, (width, height), too_big);
    drop(channel);
    if let Some(halo) = region_halo {
        patches.retain(|p| inside_one_region(&map, p.bounds, band, halo));
    }
    let near = PatchTiles::new(&patches, width, height);
    let land = mapped_land(elements, &map, xzbbox, scale, &near);

    let mut drop_cells: Vec<u32> = Vec::new();
    let mut boxes: Vec<Bounds> = Vec::new();
    let mut cells: Vec<u32> = Vec::new();
    for patch in &patches {
        cells.clear();
        let on_land = gather(
            patch.start,
            &mut seen,
            &unmapped,
            &land,
            (width, height),
            &mut cells,
        );
        let area_m2 = cells.len() as f64 / cell_m2;
        let share = if area_m2 > LARGE_REGION_M2 {
            LARGE_LAND_SHARE
        } else {
            MIN_LAND_SHARE
        };
        if on_land as f64 >= share * cells.len() as f64 {
            boxes.push(patch.bounds);
            drop_cells.extend_from_slice(&cells);
        }
    }
    drop((land, cells, seen));
    let reach = region_halo.map_or(PUDDLE_REACH, |h| h.clamp(0, PUDDLE_REACH));
    // Every job that writes a cell of a puddle must see it whole, with all that judged it.
    let whole = |b: Bounds, read: i32| {
        b.x0 > 0
            && b.z0 > 0
            && b.x1 + 1 < width
            && b.z1 + 1 < height
            && region_halo.is_none_or(|h| inside_one_region(&map, b, read, h))
    };
    let near = Puddles {
        unmapped: &unmapped,
        water: &water,
        elements,
        map: &map,
        xzbbox,
        reach,
        band,
        max_cells: (PUDDLE_M2 * cell_m2) as usize,
        latitude: sun.latitude,
        town: terrain
            .as_ref()
            .zip(sun.floor)
            .map(|((heights, _), floor)| (&heights[..], floor)),
    };
    let (shares, share_boxes) = (drop_cells.len(), boxes.len());
    // `near` borrows the heights, which the refill writes below.
    let town = drop_puddles(&near, whole, &mut drop_cells, &mut boxes);
    drop(unmapped);
    if drop_cells.is_empty() && town.is_empty() {
        return 0;
    }
    let (puddles, puddle_boxes) = (drop_cells.split_off(shares), boxes.split_off(share_boxes));
    let mut puddled = vec![0u64; words];
    for &i in &puddles {
        set_bit(&mut puddled, i as usize);
    }
    drop_cells.extend_from_slice(&puddles);
    // Town cells keep the height they have: any refill would depend on how far the job sees.
    for &i in &town {
        set_bit(&mut puddled, i as usize);
    }
    let mut refilled = puddled.clone();
    for &i in &town {
        refilled[i as usize >> 6] &= !(1 << (i & 63));
    }
    drop_cells.extend_from_slice(&town);

    let mut dropped = vec![0u64; words];
    for &i in &drop_cells {
        set_bit(&mut dropped, i as usize);
    }
    take_nearest_land_class(&mut land_cover.grid, &drop_cells, &dropped, width, height);
    // The inland mark spreads from mapped water through the water joined to it.
    for &i in &drop_cells {
        land_cover
            .inland_water
            .clear(i as usize % width, i as usize / width);
    }
    if let Some((heights, blocks_per_meter)) = terrain {
        let reach = (crate::elevation::COASTAL_PULL_M * land_cover.cells_per_meter).round();
        let reach = reach.clamp(0.0, u16::MAX as f64 - 1.0) as usize;
        let cliff = (crate::elevation::MAX_PULL_DROP_M * blocks_per_meter) as f32;
        // A puddle takes its ground from the ring round it alone: the pull back of the shore
        // reads far past it, to water and an area edge that differ from job to job.
        let mut shore = dropped.clone();
        shore.iter_mut().zip(&puddled).for_each(|(a, p)| *a &= !p);
        for (dropped, reach, boxes) in [(&shore, reach, &boxes), (&refilled, 0, &puddle_boxes)] {
            let pulled = Pull {
                dropped,
                was_water: &water,
                reach,
                cliff,
            };
            refill_ground(heights, &land_cover.grid, &pulled, (width, height), boxes);
        }
    }
    water_distance_after_drop(
        &land_cover.grid,
        &mut land_cover.water_distance,
        width,
        &drop_cells,
    );
    land_cover.invalidate_water_blend_grid();
    eprintln!(
        "Unmapped water: returned {} region(s) ({} cells) under or among buildings to land",
        boxes.len() + puddle_boxes.len(),
        drop_cells.len()
    );
    drop_cells.len()
}

/// The checker: with `MW_WATER_REPORT=<file>` set, writes one line for every patch of water
/// that is on no map water (size, what rings it, the ground's fall) and ends the run there.
pub fn report_water(
    land_cover: &LandCoverData,
    heights: Option<(&[Vec<f32>], f64)>,
    (world_width, world_height): (usize, usize),
    elements: &[ProcessedElement],
    xzbbox: &XZBBox,
    scale: f64,
    channels: ChannelShape,
) {
    let Some(path) = std::env::var_os("MW_WATER_REPORT") else {
        return;
    };
    let (width, height) = (land_cover.width, land_cover.height);
    let size = (width, height);
    let words = (width * height).div_ceil(64);
    let water = water_bits(&land_cover.grid, width, height);
    let map = GridMap {
        min_x: xzbbox.min_x(),
        min_z: xzbbox.min_z(),
        sx: (width as f64 - 1.0) / (world_width as f64 - 1.0),
        sz: (height as f64 - 1.0) / (world_height as f64 - 1.0),
        width,
        height,
        ox: 0.0,
        oz: 0.0,
    };
    let cpm = land_cover.cells_per_meter;
    let (areas, lines) = mapped_water(elements, &map, xzbbox, channels);
    let near_map = dilate(&areas, &water, size, band_cells(cpm));
    let near_line = dilate(&lines, &water, size, band_cells(cpm));
    let mapped: Vec<u64> = (0..words)
        .map(|w| areas[w] | lines[w] | near_map[w] | near_line[w])
        .collect();
    const BUILDING: usize = 0;
    const ROAD: usize = 1;
    let mut masks: [Vec<u64>; 4] = std::array::from_fn(|_| vec![0u64; words]);
    for elem in elements {
        let tags = elem.tags();
        let is = |k: &str, v: &[&str]| tags.get(k).is_some_and(|t| v.contains(&t.as_str()));
        let zones = [
            "residential",
            "commercial",
            "industrial",
            "retail",
            "garages",
        ];
        let kind = if is_building(tags) {
            BUILDING
        } else if is("landuse", &zones) {
            2
        } else if is("natural", &["wetland"])
            || is(
                "landuse",
                &["farmland", "meadow", "quarry", "reservoir", "salt_pond"],
            )
        {
            3
        } else {
            ROAD
        };
        match elem {
            ProcessedElement::Way(way) if tags.contains_key("highway") => {
                if let Some(half) = land_line_half_width(way, scale) {
                    stamp_line(&mut masks[ROAD], &way.nodes, half, &map, xzbbox);
                }
            }
            ProcessedElement::Way(way) if kind != ROAD => {
                fill_closed(&mut masks[kind], way, &map, xzbbox);
            }
            ProcessedElement::Relation(rel) if kind != ROAD => {
                fill_rings(&mut masks[kind], &relation_rings(rel, xzbbox), &map);
            }
            _ => {}
        }
    }
    let [building, road, zone, nature] = masks;
    let mut out = String::from(
        "x\tz\tm2\twide\tdeep\ton\tbuild\troad\tbuilt\tzone\tnature\tenclosed\tfall\tjoined\tedge\n",
    );
    let mut seen = vec![0u64; words];
    let ring_cells = (30.0 * cpm).round().max(1.0) as usize;
    let ray = (80.0 * cpm).round().max(1.0) as isize;
    for start in 0..width * height {
        if !get_bit(&water, start) || get_bit(&mapped, start) || get_bit(&seen, start) {
            continue;
        }
        set_bit(&mut seen, start);
        let mut cells = vec![start as u32];
        let (mut k, mut joined, mut edge) = (0, false, false);
        while k < cells.len() {
            let i = cells[k] as usize;
            k += 1;
            let (x, z) = (i % width, i / width);
            edge |= x == 0 || z == 0 || x + 1 == width || z + 1 == height;
            for j in neighbours(i, width, height) {
                joined |= get_bit(&mapped, j) && get_bit(&water, j);
                if get_bit(&water, j) && !get_bit(&mapped, j) && !get_bit(&seen, j) {
                    set_bit(&mut seen, j);
                    cells.push(j as u32);
                }
            }
        }
        let area = cells.len() as f64 / (cpm * cpm);
        if area < 20.0 {
            continue;
        }
        let b = Bounds::around(&cells, width);
        let big = b.grow(ring_cells, width, height);
        let (bw, bh) = (big.x1 - big.x0 + 1, big.z1 - big.z0 + 1);
        let mut dist = vec![usize::MAX; bw * bh];
        let local = |i: usize| (i / width - big.z0) * bw + i % width - big.x0;
        let mut queue: VecDeque<usize> = cells.iter().map(|&i| i as usize).collect();
        for &i in &cells {
            dist[local(i as usize)] = 0;
        }
        let mut ring = Vec::new();
        while let Some(i) = queue.pop_front() {
            let d = dist[local(i)];
            if d >= ring_cells {
                continue;
            }
            for j in neighbours(i, width, height) {
                let (x, z) = (j % width, j / width);
                if x < big.x0 || x > big.x1 || z < big.z0 || z > big.z1 || dist[local(j)] <= d + 1 {
                    continue;
                }
                dist[local(j)] = d + 1;
                queue.push_back(j);
                if !get_bit(&water, j) {
                    ring.push(j);
                }
            }
        }
        let share = |bits: &[u64], at: &mut dyn Iterator<Item = usize>| {
            let (mut n, mut hit) = (0usize, 0usize);
            for i in at {
                n += 1;
                hit += usize::from(get_bit(bits, i));
            }
            hit as f64 / n.max(1) as f64
        };
        let patch = || cells.iter().map(|&i| i as usize);
        let on = patch()
            .filter(|&i| get_bit(&building, i) || get_bit(&road, i))
            .count() as f64
            / cells.len() as f64;
        let built = ring
            .iter()
            .filter(|&&i| land_cover.grid[i / width][i % width] == LC_BUILT_UP)
            .count() as f64
            / ring.len().max(1) as f64;
        let step = (cells.len() / 200).max(1);
        let (mut rays, mut hits) = (0u32, 0u32);
        for i in patch().step_by(step) {
            for (dx, dz) in [
                (1, 0),
                (1, 1),
                (0, 1),
                (-1, 1),
                (-1, 0),
                (-1, -1),
                (0, -1),
                (1, -1),
            ] {
                let n = if dx != 0 && dz != 0 {
                    ray * 7 / 10
                } else {
                    ray
                };
                rays += 1;
                hits += u32::from((1..=n).any(|s| {
                    let (x, z) = ((i % width) as isize + dx * s, (i / width) as isize + dz * s);
                    x >= 0
                        && z >= 0
                        && (x as usize) < width
                        && (z as usize) < height
                        && get_bit(&building, z as usize * width + x as usize)
                }));
            }
        }
        let fall = heights.map_or(0.0, |(h, per_m)| {
            let mut v: Vec<f32> = ring.iter().map(|&i| h[i / width][i % width]).collect();
            v.sort_by(f32::total_cmp);
            if v.is_empty() {
                0.0
            } else {
                f64::from(v[v.len() * 19 / 20] - v[v.len() / 20]) / per_m
            }
        });
        let cx = patch().map(|i| (i % width) as f64).sum::<f64>() / cells.len() as f64;
        let cz = patch().map(|i| (i / width) as f64).sum::<f64>() / cells.len() as f64;
        out.push_str(&format!(
            "{}\t{}\t{:.0}\t{:.0}\t{:.0}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.1}\t{}\t{}\n",
            map.min_x + (cx / map.sx).round() as i32,
            map.min_z + (cz / map.sz).round() as i32,
            area,
            (b.x1 - b.x0 + 1) as f64 / cpm,
            (b.z1 - b.z0 + 1) as f64 / cpm,
            on,
            share(&building, &mut ring.iter().copied()),
            share(&road, &mut ring.iter().copied()),
            built,
            share(&zone, &mut patch().chain(ring.iter().copied())),
            share(&nature, &mut patch().chain(ring.iter().copied())),
            f64::from(hits) / f64::from(rays.max(1)),
            fall,
            u8::from(joined),
            u8::from(edge),
        ));
    }
    // A plan of the area beside it: mapped water blue, unmapped red, buildings and roads grey.
    let mut plan = format!("P6 {width} {height} 255\n").into_bytes();
    for i in 0..width * height {
        let class = land_cover.grid[i / width][i % width];
        plan.extend_from_slice(&match () {
            _ if get_bit(&water, i) && get_bit(&mapped, i) => [40, 80, 200],
            _ if get_bit(&water, i) => [230, 40, 40],
            _ if get_bit(&building, i) => [60, 60, 60],
            _ if get_bit(&road, i) => [150, 150, 150],
            _ if get_bit(&zone, i) => [200, 170, 230],
            _ if class == LC_BUILT_UP => [210, 200, 190],
            _ => [120, 170, 100],
        });
    }
    if let Some((h, _)) = heights {
        let raw: Vec<u8> = h.iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
        let _ = std::fs::write(std::path::Path::new(&path).with_extension("hgt"), raw);
    }
    let plan_path = std::path::Path::new(&path).with_extension("ppm");
    if let Err(e) = std::fs::write(&path, out).and_then(|()| std::fs::write(plan_path, plan)) {
        eprintln!("Water report: {e}");
    }
    std::process::exit(0);
}

/// What `drop_puddles` judges from.
struct Puddles<'a> {
    unmapped: &'a [u64],
    water: &'a [u64],
    elements: &'a [ProcessedElement],
    map: &'a GridMap,
    xzbbox: &'a XZBBox,
    reach: i32,
    band: i32,
    max_cells: usize,
    /// The ground, and the height town water must stand over to go cell by cell.
    town: Option<(&'a [Vec<f32>], f32)>,
    latitude: &'a dyn Fn(i32) -> f64,
}

/// Whether an element speaks of real water near it: water itself, a shore, what floats boats,
/// or ground that holds ponds.
fn speaks_of_water(tags: &HashMap<String, String>) -> bool {
    let is = |k: &str, v: &[&str]| tags.get(k).is_some_and(|t| v.contains(&t.as_str()));
    ["waterway", "water", "harbour", "seamark:type", "dock"]
        .iter()
        .any(|&k| tags.contains_key(k))
        || is(
            "natural",
            &["water", "coastline", "bay", "strait", "wetland"],
        )
        || is("man_made", &["pier", "breakwater", "quay", "groyne"])
        || is("route", &["ferry"])
        || is("leisure", &["marina", "swimming_area"])
        || is("industrial", &["port"])
        || is("amenity", &["fountain", "ferry_terminal"])
        || is(
            "landuse",
            &[
                "harbour",
                "port",
                "basin",
                "reservoir",
                "salt_pond",
                "quarry",
                "farmland",
                "meadow",
                "aquaculture",
            ],
        )
}

/// Takes the puddles, and returns the town cells the shadow latitudes add.
///
/// The puddles: unmapped patches that are small, seen whole, touch no other water, lie
/// far from all that speaks of real water, and are half or more between buildings (on two
/// opposite sides) or on mapped residential, commercial or industrial ground. Overture's
/// footprints are left out as in `mapped_land`.
fn drop_puddles(
    near: &Puddles,
    whole: impl Fn(Bounds, i32) -> bool,
    drop_cells: &mut Vec<u32>,
    boxes: &mut Vec<Bounds>,
) -> Vec<u32> {
    let Puddles {
        unmapped,
        water,
        map,
        xzbbox,
        ..
    } = *near;
    let (width, height) = (map.width, map.height);
    let words = unmapped.len();
    // Nothing goes where no row reaches the puddle line, the lower of the two.
    let latitude = |z: i32| (near.latitude)(z).abs();
    if latitude(map.min_z).max(latitude(xzbbox.max_z())) < PUDDLE_LATITUDE
        || unmapped.iter().all(|&w| w == 0)
    {
        return Vec::new();
    }
    let [mut building, mut zone, mut wet] = [(); 3].map(|_| vec![0u64; words]);
    for elem in near.elements {
        if crate::overture::is_overture_id(elem.id()) {
            continue;
        }
        let tags = elem.tags();
        let town = [
            "residential",
            "commercial",
            "industrial",
            "retail",
            "garages",
        ];
        let bits = if speaks_of_water(tags) {
            &mut wet
        // A roof, a part or a raised floor stands by nothing.
        } else if is_building(tags) && is_land_area(tags) {
            &mut building
        } else if tags
            .get("landuse")
            .is_some_and(|v| town.contains(&v.as_str()))
        {
            &mut zone
        } else {
            continue;
        };
        match elem {
            ProcessedElement::Way(way) => {
                if speaks_of_water(tags) {
                    stamp_line(bits, &way.nodes, 0, map, xzbbox);
                }
                if tags.get("natural").map(String::as_str) != Some("coastline") {
                    fill_closed(bits, way, map, xzbbox);
                }
            }
            ProcessedElement::Relation(rel) => {
                let rings = relation_rings(rel, xzbbox);
                fill_rings(bits, &rings, map);
                if speaks_of_water(tags) {
                    for member in &rel.members {
                        stamp_line(bits, &member.way.nodes, 0, map, xzbbox);
                    }
                }
            }
            ProcessedElement::Node(node) => {
                let (gx, gz) = (map.gx(node.x).round(), map.gz(node.z).round());
                if speaks_of_water(tags)
                    && gx >= 0.0
                    && gz >= 0.0
                    && gx < width as f64
                    && gz < height as f64
                {
                    set_bit(bits, gz as usize * width + gx as usize);
                }
            }
        }
    }
    let all = vec![u64::MAX; words];
    let guard = dilate(&wet, &all, (width, height), near.band * WET_GUARD);
    // Where a building stands within reach, one sweep per direction, side by side.
    let cells = (f64::from(near.reach) * map.sx).round() as u16;
    let around = [
        (1isize, 0isize),
        (1, 1),
        (0, 1),
        (-1, 1),
        (-1, 0),
        (-1, -1),
        (0, -1),
        (1, -1),
    ];
    let hits: Vec<Vec<u64>> = around
        .into_par_iter()
        .map(|(dx, dz)| {
            let n = if dx != 0 && dz != 0 {
                cells * 7 / 10
            } else {
                cells
            };
            let mut hit = vec![0u64; words];
            // The distances of this row and of the one before it.
            let mut steps = vec![0u16; 2 * width];
            for kz in 0..height {
                let z = if dz > 0 { height - 1 - kz } else { kz };
                for kx in 0..width {
                    let x = if dx > 0 { width - 1 - kx } else { kx };
                    let i = z * width + x;
                    let (nx, nz) = (x as isize + dx, z as isize + dz);
                    let step = if get_bit(&building, i) {
                        0
                    } else if nx < 0 || nz < 0 || nx >= width as isize || nz >= height as isize {
                        u16::MAX
                    } else {
                        steps[(nz as usize & 1) * width + nx as usize].saturating_add(1)
                    };
                    steps[(z & 1) * width + x] = step;
                    if step <= n {
                        set_bit(&mut hit, i);
                    }
                }
            }
            hit
        })
        .collect();
    // Buildings on two opposite sides.
    let between: Vec<u64> = (0..words)
        .map(|w| (0..4).fold(0, |all, d| all | (hits[d][w] & hits[d + 4][w])))
        .collect();
    drop(hits);
    let mut seen = vec![0u64; words];
    // What went on its share is done with.
    for &i in drop_cells.iter() {
        set_bit(&mut seen, i as usize);
    }
    let mut patch: Vec<u32> = Vec::new();
    for w in 0..words {
        while unmapped[w] & !seen[w] != 0 {
            let start = (w << 6) + (unmapped[w] & !seen[w]).trailing_zeros() as usize;
            set_bit(&mut seen, start);
            patch.clear();
            patch.push(start as u32);
            let (mut alone, mut zoned, mut among, mut k) = (true, 0usize, 0usize, 0);
            while k < patch.len() {
                let i = patch[k] as usize;
                k += 1;
                alone &= !get_bit(&wet, i) && !get_bit(&guard, i);
                zoned += usize::from(get_bit(&zone, i));
                among += usize::from(get_bit(&zone, i) || get_bit(&between, i));
                for j in neighbours(i, width, height) {
                    if get_bit(unmapped, j) {
                        if !get_bit(&seen, j) {
                            set_bit(&mut seen, j);
                            patch.push(j as u32);
                        }
                    } else {
                        alone &= !get_bit(water, j);
                    }
                }
            }
            // Low ground may be a port's, as below.
            let low = near.town.is_some_and(|(heights, floor)| {
                patch
                    .iter()
                    .any(|&i| heights[i as usize / width][i as usize % width] < floor)
            });
            if !alone || low || patch.len() > near.max_cells || among * 2 < patch.len() {
                continue;
            }
            let bounds = Bounds::around(&patch, width);
            // In a town area it was judged without the buildings, which are read farther.
            let read = if zoned * 2 >= patch.len() {
                near.band * WET_GUARD
            } else {
                (near.band * WET_GUARD).max((f64::from(near.reach) * near.map.sx).ceil() as i32)
            };
            let row = map.min_z + ((bounds.z0 + bounds.z1) as f64 / 2.0 / map.sz).round() as i32;
            if (near.latitude)(row).abs() >= PUDDLE_LATITUDE && whole(bounds, read) {
                boxes.push(bounds);
                drop_cells.extend_from_slice(&patch);
            }
        }
    }
    let mut gone = vec![0u64; words];
    for &i in drop_cells.iter() {
        set_bit(&mut gone, i as usize);
    }
    // Cell by cell, from what lies beside each: every job takes the same ones, whatever it
    // sees of the patch, so neither size nor the piece lines matter.
    let Some((heights, floor)) = near.town else {
        return Vec::new();
    };
    (0..width * height)
        .filter(|&i| {
            get_bit(unmapped, i)
                && get_bit(&zone, i)
                && !get_bit(&gone, i)
                && !get_bit(&wet, i)
                && !get_bit(&guard, i)
                && heights[i / width][i % width] >= floor
                && {
                    let x = map.min_x + ((i % width) as f64 / map.sx).round() as i32;
                    let z = map.min_z + ((i / width) as f64 / map.sz).round() as i32;
                    (near.latitude)(z + ragged(x)).abs() >= SHADOW_LATITUDE
                }
        })
        .map(|i| i as u32)
        .collect()
}

/// Width of the world cells One World jobs are cut along, in blocks.
const REGION: i32 = 512;

/// Whether every job that writes a cell of a patch sees all of it, and its band (what the
/// judging reads). A job is a rectangle of regions and builds `halo` blocks past it, so it
/// sees each region it holds grown by the halo: the patch must lie inside that for every
/// region it touches. Then each such job judges it from the same cells and alike; a patch
/// that does not is left as it is.
pub(super) fn inside_one_region(map: &GridMap, b: Bounds, band: i32, halo: i32) -> bool {
    let pad = band + 1;
    let at = |cell: usize, min: i32, scale: f64, by: i32| {
        min + ((cell as f64 + f64::from(by)) / scale).round() as i32
    };
    let (x0, x1) = (
        at(b.x0, map.min_x, map.sx, -pad),
        at(b.x1, map.min_x, map.sx, pad),
    );
    let (z0, z1) = (
        at(b.z0, map.min_z, map.sz, -pad),
        at(b.z1, map.min_z, map.sz, pad),
    );
    let held = |lo: i32, hi: i32| {
        (lo.div_euclid(REGION)..=hi.div_euclid(REGION))
            .all(|r| lo >= r * REGION - halo && hi < (r + 1) * REGION + halo)
    };
    held(x0, x1) && held(z0, z1)
}

/// The cells of a grid, inclusive on both ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Bounds {
    pub(super) x0: usize,
    pub(super) z0: usize,
    pub(super) x1: usize,
    pub(super) z1: usize,
}

impl Bounds {
    /// The bounds of these cells, given row-major.
    pub(super) fn around(cells: &[u32], width: usize) -> Bounds {
        let mut b = Bounds {
            x0: usize::MAX,
            z0: usize::MAX,
            x1: 0,
            z1: 0,
        };
        for &i in cells {
            let (x, z) = (i as usize % width, i as usize / width);
            b.x0 = b.x0.min(x);
            b.z0 = b.z0.min(z);
            b.x1 = b.x1.max(x);
            b.z1 = b.z1.max(z);
        }
        b
    }

    fn grow(self, by: usize, width: usize, height: usize) -> Bounds {
        Bounds {
            x0: self.x0.saturating_sub(by),
            z0: self.z0.saturating_sub(by),
            x1: (self.x1 + by).min(width - 1),
            z1: (self.z1 + by).min(height - 1),
        }
    }
}

/// A patch of unmapped water that may go back to land: its first cell and its bounds.
struct Patch {
    start: usize,
    bounds: Bounds,
}

/// Water no OSM water accounts for, and the water only a waterway's centreline accounts for.
fn unmapped_water(
    water: &[u64],
    elements: &[ProcessedElement],
    map: &GridMap,
    xzbbox: &XZBBox,
    channels: ChannelShape,
    band: i32,
) -> (Vec<u64>, Vec<u64>) {
    let (mut areas, mut lines) = mapped_water(elements, map, xzbbox, channels);
    let size = (map.width, map.height);
    let near_area = dilate(&areas, water, size, band);
    let near_line = dilate(&lines, water, size, band);
    for w in 0..water.len() {
        let by_area = areas[w] | near_area[w];
        let by_line = lines[w] | near_line[w];
        // The channel's own cells count before the water override has drawn them in.
        lines[w] = (water[w] | lines[w]) & !by_area & by_line;
        areas[w] = water[w] & !by_area & !by_line;
    }
    (areas, lines)
}

/// Every patch of unmapped water that may go back to land. Water at the edge of the area may
/// go on past it, and a centreline only guesses how wide its channel is, so water touching
/// either stays, as does a patch too big for a shadow. Each patch is filled a row at a time
/// and keeps no cells, so the open sea costs little; every unmapped cell ends up `seen`.
fn candidate_patches(
    unmapped: &[u64],
    channel: &[u64],
    seen: &mut [u64],
    (width, height): (usize, usize),
    too_big: impl Fn(usize) -> bool,
) -> Vec<Patch> {
    let open = |seen: &[u64], i: usize| get_bit(unmapped, i) && !get_bit(seen, i);
    let any_channel = |from: usize, to: usize| (from..=to).any(|i| get_bit(channel, i));
    let mut out = Vec::new();
    let mut stack: Vec<u32> = Vec::new();
    let mut w = 0;
    while w < unmapped.len() {
        let free = unmapped[w] & !seen[w];
        if free == 0 {
            w += 1;
            continue;
        }
        let start = (w << 6) + free.trailing_zeros() as usize;
        let (x, z) = (start % width, start / width);
        let mut bounds = Bounds {
            x0: x,
            z0: z,
            x1: x,
            z1: z,
        };
        let (mut cells, mut keep) = (0usize, true);
        stack.push(start as u32);
        while let Some(s) = stack.pop() {
            let s = s as usize;
            if get_bit(seen, s) {
                continue;
            }
            let (z, row) = (s / width, s / width * width);
            let (mut xl, mut xr) = (s - row, s - row);
            while xl > 0 && open(seen, row + xl - 1) {
                xl -= 1;
            }
            while xr + 1 < width && open(seen, row + xr + 1) {
                xr += 1;
            }
            for x in xl..=xr {
                set_bit(seen, row + x);
            }
            cells += xr - xl + 1;
            if keep {
                // The edge first, so the reads past the span stay inside the grid.
                let edge = xl == 0 || xr + 1 == width || z == 0 || z + 1 == height;
                keep = !edge
                    && !get_bit(channel, row + xl - 1)
                    && !get_bit(channel, row + xr + 1)
                    && !any_channel(row - width + xl, row - width + xr)
                    && !any_channel(row + width + xl, row + width + xr)
                    && !too_big(cells);
                bounds.x0 = bounds.x0.min(xl);
                bounds.x1 = bounds.x1.max(xr);
                bounds.z0 = bounds.z0.min(z);
                bounds.z1 = bounds.z1.max(z);
            }
            for nz in [z.wrapping_sub(1), z + 1] {
                if nz >= height {
                    continue;
                }
                let next = nz * width;
                let mut x = xl;
                while x <= xr {
                    if open(seen, next + x) {
                        stack.push((next + x) as u32);
                        while x <= xr && open(seen, next + x) {
                            x += 1;
                        }
                    } else {
                        x += 1;
                    }
                }
            }
        }
        if keep {
            out.push(Patch { start, bounds });
        }
    }
    out
}

/// Walks a patch breadth first from its first cell, clearing `seen` behind it, and returns
/// how many of its cells OSM covers with land.
fn gather(
    start: usize,
    seen: &mut [u64],
    unmapped: &[u64],
    land: &[u64],
    (width, height): (usize, usize),
    cells: &mut Vec<u32>,
) -> usize {
    let mut on_land = 0;
    let mut queue = VecDeque::from([start as u32]);
    clear_bit(seen, start);
    while let Some(i) = queue.pop_front() {
        let i = i as usize;
        cells.push(i as u32);
        on_land += usize::from(get_bit(land, i));
        for j in neighbours(i, width, height) {
            if get_bit(unmapped, j) && get_bit(seen, j) {
                clear_bit(seen, j);
                queue.push_back(j as u32);
            }
        }
    }
    on_land
}

/// Which tiles of the grid hold a patch, as a summed-area table, so the OSM elements far
/// from every patch are skipped.
struct PatchTiles {
    cols: usize,
    rows: usize,
    sums: Vec<u32>,
}

impl PatchTiles {
    fn new(patches: &[Patch], width: usize, height: usize) -> Self {
        let (cols, rows) = (width.div_ceil(TILE), height.div_ceil(TILE));
        let mut sums = vec![0u32; (cols + 1) * (rows + 1)];
        for b in patches.iter().map(|p| p.bounds) {
            for tz in b.z0 / TILE..=b.z1 / TILE {
                for tx in b.x0 / TILE..=b.x1 / TILE {
                    sums[(tz + 1) * (cols + 1) + tx + 1] = 1;
                }
            }
        }
        for tz in 1..=rows {
            for tx in 1..=cols {
                let i = tz * (cols + 1) + tx;
                sums[i] += sums[i - 1] + sums[i - cols - 1] - sums[i - cols - 2];
            }
        }
        PatchTiles { cols, rows, sums }
    }

    /// Whether anything drawn from these nodes, `half` blocks either side, can reach a patch.
    fn near<'a>(
        &self,
        map: &GridMap,
        nodes: impl IntoIterator<Item = &'a ProcessedNode>,
        half: i32,
    ) -> bool {
        let (mut x0, mut z0, mut x1, mut z1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        for node in nodes {
            x0 = x0.min(node.x);
            z0 = z0.min(node.z);
            x1 = x1.max(node.x);
            z1 = z1.max(node.z);
        }
        if x0 > x1 {
            return false;
        }
        let half = half.max(0);
        // A cell more on every side for the rounding of the stamps.
        let lo_x = map.gx(x0.saturating_sub(half)).floor() - 1.0;
        let lo_z = map.gz(z0.saturating_sub(half)).floor() - 1.0;
        let hi_x = map.gx(x1.saturating_add(half)).ceil() + 1.0;
        let hi_z = map.gz(z1.saturating_add(half)).ceil() + 1.0;
        let (cols, rows) = (self.cols as f64, self.rows as f64);
        let tile = TILE as f64;
        let (tx0, tz0) = (
            (lo_x / tile).floor().max(0.0),
            (lo_z / tile).floor().max(0.0),
        );
        let (tx1, tz1) = (
            (hi_x / tile).floor().min(cols - 1.0),
            (hi_z / tile).floor().min(rows - 1.0),
        );
        if tx0 > tx1 || tz0 > tz1 {
            return false;
        }
        let (tx0, tz0, tx1, tz1) = (
            tx0 as usize,
            tz0 as usize,
            tx1 as usize + 1,
            tz1 as usize + 1,
        );
        let at = |tx: usize, tz: usize| self.sums[tz * (self.cols + 1) + tx];
        at(tx1, tz1) + at(tx0, tz0) > at(tx0, tz1) + at(tx1, tz0)
    }
}

/// Cells OSM maps as water: water areas, marinas and fountains, then the channels of waterways.
fn mapped_water(
    elements: &[ProcessedElement],
    map: &GridMap,
    xzbbox: &XZBBox,
    channels: ChannelShape,
) -> (Vec<u64>, Vec<u64>) {
    let mut water = vec![0u64; (map.width * map.height).div_ceil(64)];
    let mut lines = vec![0u64; water.len()];
    for elem in elements {
        match elem {
            ProcessedElement::Node(node) => {
                if is_water_point(&node.tags) {
                    let gx = map.gx(node.x).round();
                    let gz = map.gz(node.z).round();
                    if gx >= 0.0 && gz >= 0.0 && gx < map.width as f64 && gz < map.height as f64 {
                        set_bit(&mut water, gz as usize * map.width + gx as usize);
                    }
                }
            }
            ProcessedElement::Way(way) => {
                if is_water_area_way(way) || is_extra_water_area(&way.tags) {
                    fill_closed(&mut water, way, map, xzbbox);
                } else if let Some(kind) = way.tags.get("waterway") {
                    if is_channel_waterway(kind) && !is_underground_waterway(&way.tags) {
                        let width = channels.width(kind, &way.tags);
                        let roads = channels.roads_at_grade;
                        stamp_channel(&mut lines, &way.nodes, width, roads, map, xzbbox);
                    }
                }
            }
            ProcessedElement::Relation(rel) => {
                if is_water_area_relation(rel) || is_extra_water_area(&rel.tags) {
                    let rings = relation_rings(rel, xzbbox);
                    if !rings.is_empty() {
                        fill_rings(&mut water, &rings, map);
                    }
                }
            }
        }
    }
    (water, lines)
}

/// Cells under OSM's own roads, rails, buildings, squares and car parks, but not on a bridge
/// or a pier. Overture's footprints are left out: some are boats. Only cells near a patch
/// are filled in.
fn mapped_land(
    elements: &[ProcessedElement],
    map: &GridMap,
    xzbbox: &XZBBox,
    scale: f64,
    near: &PatchTiles,
) -> Vec<u64> {
    let words = (map.width * map.height).div_ceil(64);
    let mut land = vec![0u64; words];
    let mut over_water = vec![0u64; words];
    for elem in elements {
        if crate::overture::is_overture_id(elem.id()) {
            continue;
        }
        match elem {
            ProcessedElement::Way(way) => {
                if way.nodes.len() < 2 {
                    continue;
                }
                if let Some(half) = over_water_half_width(way, scale) {
                    if near.near(map, &way.nodes, half) {
                        stamp_line(&mut over_water, &way.nodes, half, map, xzbbox);
                        fill_closed(&mut over_water, way, map, xzbbox);
                    }
                } else if let Some(half) = land_line_half_width(way, scale) {
                    if near.near(map, &way.nodes, half) {
                        stamp_line(&mut land, &way.nodes, half, map, xzbbox);
                        if is_land_area(&way.tags) {
                            fill_closed(&mut land, way, map, xzbbox);
                        }
                    }
                } else if is_land_area(&way.tags) && near.near(map, &way.nodes, 0) {
                    fill_closed(&mut land, way, map, xzbbox);
                }
            }
            ProcessedElement::Relation(rel) => {
                let target = if is_deck_structure(&rel.tags) {
                    &mut over_water
                } else if is_land_area(&rel.tags) {
                    &mut land
                } else {
                    continue;
                };
                let rings = relation_rings(rel, xzbbox);
                if near.near(map, rings.iter().flatten(), 0) {
                    fill_rings(target, &rings, map);
                }
            }
            _ => {}
        }
    }
    for (l, o) in land.iter_mut().zip(&over_water) {
        *l &= !o;
    }
    land
}

fn is_water_point(tags: &HashMap<String, String>) -> bool {
    tags.get("amenity").map(String::as_str) == Some("fountain")
        || tags.get("natural").map(String::as_str) == Some("water")
}

pub(super) fn is_extra_water_area(tags: &HashMap<String, String>) -> bool {
    tags.get("leisure").map(String::as_str) == Some("marina")
        || tags.get("amenity").map(String::as_str) == Some("fountain")
        || tags.get("natural").map(String::as_str) == Some("bay")
        || tags.get("landuse").map(String::as_str) == Some("basin")
}

pub(super) fn is_land_area(tags: &HashMap<String, String>) -> bool {
    if tags.contains_key("bridge") || tags.contains_key("man_made") || area_under_ground(tags) {
        return false;
    }
    if let Some(kind) = tags.get("building").filter(|_| is_building(tags)) {
        // A roof, a part or a raised floor can stand over water.
        let above_ground = |key: &str| {
            tags.get(key)
                .and_then(|v| v.trim().trim_end_matches('m').trim().parse::<f64>().ok())
                .is_some_and(|v| v > 0.0)
        };
        let raised = ["min_level", "building:min_level", "min_height"]
            .into_iter()
            .any(above_ground);
        return !raised
            && !matches!(
                kind.as_str(),
                "roof" | "canopy" | "carport" | "houseboat" | "boathouse" | "bridge"
            );
    }
    if tags.contains_key("building:part") {
        return false;
    }
    let road = tags.contains_key("area:highway") || is_highway_area(tags);
    let parking = tags.get("amenity").map(String::as_str) == Some("parking")
        && tags.get("parking").map(String::as_str) != Some("underground");
    let square = tags.get("place").map(String::as_str) == Some("square");
    road || square || parking || is_dry_pitch(tags)
}

/// A road or square mapped by its outline: a multipolygon is one without `area=yes` too.
pub(super) fn is_highway_area(tags: &HashMap<String, String>) -> bool {
    let is = |key: &str, value: &str| tags.get(key).map(String::as_str) == Some(value);
    tags.contains_key("highway")
        && !is("highway", "construction")
        && !is("highway", "proposed")
        && (is("area", "yes") || is("type", "multipolygon"))
}

/// A sports pitch or running track, which ESA can read as water on wet turf.
fn is_dry_pitch(tags: &HashMap<String, String>) -> bool {
    const WET: [&str; 8] = [
        "swimming",
        "water_polo",
        "diving",
        "canoe",
        "rowing",
        "surfing",
        "water_ski",
        "scuba_diving",
    ];
    // A closed track way is often only the ring around an infield, which may hold a lake.
    let area = match tags.get("leisure").map(String::as_str) {
        Some("pitch") => true,
        Some("track") => tags.get("area").map(String::as_str) == Some("yes"),
        _ => false,
    };
    area && !tags
        .get("sport")
        .is_some_and(|s| s.split(';').any(|s| WET.contains(&s.trim())))
        && tags.get("surface").map(String::as_str) != Some("water")
}

pub(super) fn fill_closed(bits: &mut [u64], way: &ProcessedWay, map: &GridMap, xzbbox: &XZBBox) {
    if is_ring_closed(&way.nodes) {
        if let Some(ring) = clip_water_ring_to_bbox(&way.nodes, xzbbox) {
            fill_rings(bits, &[ring], map);
        }
    }
}

fn neighbours(i: usize, width: usize, height: usize) -> impl Iterator<Item = usize> {
    let (x, z) = (i % width, i / width);
    // The coastal pull's order, so the refill gives a tie between two waters as it did.
    [
        (x + 1 < width).then(|| i + 1),
        (x > 0).then(|| i - 1),
        (z + 1 < height).then(|| i + width),
        (z > 0).then(|| i - width),
    ]
    .into_iter()
    .flatten()
}

/// Each dropped cell takes the class of the nearest land, spread in from the region's rim.
pub(super) fn take_nearest_land_class(
    grid: &mut [Vec<u8>],
    drop_cells: &[u32],
    dropped: &[u64],
    width: usize,
    height: usize,
) {
    let mut open = dropped.to_vec();
    let mut frontier: VecDeque<u32> = VecDeque::new();
    for &i in drop_cells {
        let i = i as usize;
        let rim = neighbours(i, width, height).find(|&j| {
            let c = grid[j / width][j % width];
            c != LC_WATER && c != 0 && !get_bit(dropped, j)
        });
        if let Some(j) = rim {
            grid[i / width][i % width] = grid[j / width][j % width];
            frontier.push_back(i as u32);
        }
    }
    for &i in &frontier {
        clear_bit(&mut open, i as usize);
    }
    while let Some(i) = frontier.pop_front() {
        let i = i as usize;
        let class = grid[i / width][i % width];
        for j in neighbours(i, width, height) {
            if get_bit(&open, j) {
                clear_bit(&mut open, j);
                grid[j / width][j % width] = class;
                frontier.push_back(j as u32);
            }
        }
    }
    // A region with no land on its rim borders only water.
    for &i in drop_cells {
        let i = i as usize;
        if get_bit(&open, i) {
            grid[i / width][i % width] = LC_BUILT_UP;
        }
    }
}

/// What the coastal pull did: it ran from the water cells, bending land within `reach` cells
/// toward the nearest unless it stood more than `cliff` blocks above it.
pub(super) struct Pull<'a> {
    pub(super) dropped: &'a [u64],
    pub(super) was_water: &'a [u64],
    pub(super) reach: usize,
    pub(super) cliff: f32,
}

/// A neighbour of a refilled cell: another refilled cell, by its place in the walk, or ground
/// that stays.
#[derive(Clone, Copy)]
enum Side {
    Refilled(u32),
    Fixed(f32),
}

/// Most a square on the shore stands over the water, in metres, however high the land behind it.
const MAX_QUAY_M: f64 = 8.0;

/// Refills the ground under water cells that became land; `was_water` is the water before.
pub(super) fn refill_dropped(
    land_cover: &LandCoverData,
    heights: &mut [Vec<f32>],
    blocks_per_meter: f64,
    cells: &[u32],
    was_water: &[u64],
) {
    let (width, height) = (land_cover.width, land_cover.height);
    let mut dropped = vec![0u64; (width * height).div_ceil(64)];
    for &i in cells {
        set_bit(&mut dropped, i as usize);
    }
    // One box a block of the grid, so a long waterfront needs no window as big as its bounds.
    let mut blocks: BTreeMap<(usize, usize), Vec<u32>> = BTreeMap::new();
    for &i in cells {
        let (x, z) = (i as usize % width, i as usize / width);
        blocks
            .entry((x / REFILL_BLOCK, z / REFILL_BLOCK))
            .or_default()
            .push(i);
    }
    let boxes: Vec<Bounds> = blocks.values().map(|b| Bounds::around(b, width)).collect();
    let reach = (crate::elevation::COASTAL_PULL_M * land_cover.cells_per_meter).round();
    let pull = Pull {
        dropped: &dropped,
        was_water,
        reach: reach.clamp(0.0, u16::MAX as f64 - 1.0) as usize,
        cliff: (crate::elevation::MAX_PULL_DROP_M * blocks_per_meter) as f32,
    };
    let level = |heights: &[Vec<f32>], i: u32| {
        let row = heights.get(i as usize / width);
        row.and_then(|r| r.get(i as usize % width)).copied()
    };
    let water: Vec<Option<f32>> = cells.iter().map(|&i| level(heights, i)).collect();
    refill_ground(heights, &land_cover.grid, &pull, (width, height), &boxes);
    // The open water is no side of the refill, so under a cliff it would rise to its top.
    let quay = (MAX_QUAY_M * blocks_per_meter) as f32;
    for (&i, water) in cells.iter().zip(water) {
        if let Some(water) = water {
            let h = &mut heights[i as usize / width][i as usize % width];
            *h = h.min(water + quay);
        }
    }
}

/// Refills the ground the leveling flattened under dropped water, and the land the coastal pull
/// bent toward it, as a smooth surface spanned by the land around.
pub(super) fn refill_ground(
    heights: &mut [Vec<f32>],
    grid: &[Vec<u8>],
    pull: &Pull,
    (width, height): (usize, usize),
    boxes: &[Bounds],
) {
    if heights.len() < height || heights.iter().take(height).any(|r| r.len() < width) {
        return;
    }
    let words = (width * height).div_ceil(64);
    let height_at = |heights: &[Vec<f32>], i: usize| heights[i / width][i % width];
    let mut unknown = pull.dropped.to_vec();
    if pull.reach > 0 {
        for &b in boxes {
            mark_pulled_land(&mut unknown, heights, pull, (width, height), b);
        }
    }
    let known = |heights: &[Vec<f32>], i: usize| {
        !get_bit(&unknown, i)
            && grid[i / width][i % width] != LC_WATER
            && height_at(heights, i).is_finite()
    };
    // Near the edge of the area the old ground stays, as a neighbouring area still has it.
    let taper = pull.reach.max(1) as f32;
    let edge_weight = |i: usize| {
        let (x, z) = (i % width, i / width);
        let from_edge = x.min(z).min(width - 1 - x).min(height - 1 - z);
        (from_edge as f32 / taper).min(1.0)
    };

    let mut seen = vec![0u64; words];
    let mut filled = vec![0u64; words];
    let mut patch: Vec<u32> = Vec::new();
    let mut order: Vec<u32> = Vec::new();
    let mut before: Vec<f32> = Vec::new();
    let mut queue: VecDeque<(u32, usize)> = VecDeque::new();
    let mut sides: Vec<Side> = Vec::new();
    let mut starts: Vec<u32> = Vec::new();
    let mut w = 0;
    while w < words {
        let free = unknown[w] & !seen[w];
        if free == 0 {
            w += 1;
            continue;
        }
        let start = (w << 6) + free.trailing_zeros() as usize;
        patch.clear();
        set_bit(&mut seen, start);
        patch.push(start as u32);
        let mut k = 0;
        while k < patch.len() {
            let i = patch[k] as usize;
            k += 1;
            for j in neighbours(i, width, height) {
                if get_bit(&unknown, j) && !get_bit(&seen, j) {
                    set_bit(&mut seen, j);
                    patch.push(j as u32);
                }
            }
        }
        // Seed each cell with the known height nearest it, then relax toward a membrane.
        order.clear();
        for &i in &patch {
            let i = i as usize;
            let (mut sum, mut count) = (0f32, 0f32);
            for j in neighbours(i, width, height).filter(|&j| known(heights, j)) {
                sum += height_at(heights, j);
                count += 1.0;
            }
            if count > 0.0 {
                order.push(i as u32);
                before.push(height_at(heights, i));
                heights[i / width][i % width] = sum / count;
                set_bit(&mut filled, i);
                queue.push_back((i as u32, 1));
            }
        }
        let mut depth = 1;
        while let Some((i, d)) = queue.pop_front() {
            let i = i as usize;
            depth = depth.max(d);
            for j in neighbours(i, width, height) {
                if get_bit(&unknown, j) && !get_bit(&filled, j) {
                    set_bit(&mut filled, j);
                    order.push(j as u32);
                    before.push(height_at(heights, j));
                    heights[j / width][j % width] = height_at(heights, i);
                    queue.push_back((j as u32, d + 1));
                }
            }
        }
        // Each cell's neighbours once, in the walk's order: another refilled cell or fixed ground.
        let slot: HashMap<u32, u32> = order
            .iter()
            .enumerate()
            .map(|(k, &i)| (i, k as u32))
            .collect();
        sides.clear();
        starts.clear();
        for &i in &order {
            starts.push(sides.len() as u32);
            for j in neighbours(i as usize, width, height) {
                if get_bit(&filled, j) {
                    sides.push(Side::Refilled(slot[&(j as u32)]));
                } else if known(heights, j) {
                    sides.push(Side::Fixed(height_at(heights, j)));
                }
            }
        }
        starts.push(sides.len() as u32);
        let mut surface: Vec<f32> = order
            .iter()
            .map(|&i| height_at(heights, i as usize))
            .collect();
        // Over-relaxed Gauss-Seidel, the factor that settles a patch this deep fastest.
        let omega = 2.0 / (1.0 + (std::f32::consts::PI / (2 * depth + 2) as f32).sin());
        let omega = omega.clamp(1.0, 1.95);
        for _ in 0..MAX_RELAX_ROUNDS {
            let mut largest = 0f32;
            for k in 0..surface.len() {
                let (mut sum, mut count) = (0f32, 0f32);
                for side in &sides[starts[k] as usize..starts[k + 1] as usize] {
                    sum += match *side {
                        Side::Refilled(j) => surface[j as usize],
                        Side::Fixed(h) => h,
                    };
                    count += 1.0;
                }
                let here = surface[k];
                let step = omega * (sum / count - here);
                surface[k] = here + step;
                largest = largest.max(step.abs());
            }
            if largest < RELAX_TOLERANCE {
                break;
            }
        }
        for (&i, &h) in order.iter().zip(&surface) {
            heights[i as usize / width][i as usize % width] = h;
        }
        for (&i, &old) in order.iter().zip(&before) {
            let i = i as usize;
            let w = edge_weight(i);
            if w < 1.0 {
                let new = height_at(heights, i);
                heights[i / width][i % width] = old + w * (new - old);
            }
        }
        before.clear();
    }
}

/// Marks the land the pull bent toward a dropped patch: the pull's own walk, each cell taking
/// the level of the nearest water. Land within `reach` of the patch saw no water past twice
/// `reach` from it, so a window that far around the patch gives the answer the whole grid did.
fn mark_pulled_land(
    unknown: &mut [u64],
    heights: &[Vec<f32>],
    pull: &Pull,
    (width, height): (usize, usize),
    patch: Bounds,
) {
    let window = patch.grow(2 * pull.reach + 2, width, height);
    let (ww, wh) = (window.x1 - window.x0 + 1, window.z1 - window.z0 + 1);
    let local = |x: usize, z: usize| (z - window.z0) * ww + (x - window.x0);
    let mut dist = vec![u16::MAX; ww * wh];
    let mut level = vec![0f32; ww * wh];
    let mut by_dropped = vec![false; ww * wh];
    let mut queue: VecDeque<u32> = VecDeque::new();
    let rows = |b: Bounds| heights.iter().enumerate().take(b.z1 + 1).skip(b.z0);
    for (z, row) in rows(window) {
        for (x, &h) in row.iter().enumerate().take(window.x1 + 1).skip(window.x0) {
            let i = z * width + x;
            if get_bit(pull.was_water, i) {
                let k = local(x, z);
                dist[k] = 0;
                level[k] = h;
                by_dropped[k] = get_bit(pull.dropped, i);
                queue.push_back(k as u32);
            }
        }
    }
    while let Some(k) = queue.pop_front() {
        let k = k as usize;
        if dist[k] as usize >= pull.reach {
            continue;
        }
        for j in neighbours(k, ww, wh) {
            if dist[j] == u16::MAX {
                dist[j] = dist[k] + 1;
                level[j] = level[k];
                by_dropped[j] = by_dropped[k];
                queue.push_back(j as u32);
            }
        }
    }
    let inner = patch.grow(pull.reach, width, height);
    for (z, row) in rows(inner) {
        for (x, &h) in row.iter().enumerate().take(inner.x1 + 1).skip(inner.x0) {
            let k = local(x, z);
            if dist[k] > 0 && by_dropped[k] && h - level[k] <= pull.cliff {
                set_bit(unknown, z * width + x);
            }
        }
    }
}

#[inline(always)]
fn clear_bit(mask: &mut [u64], idx: usize) {
    mask[idx >> 6] &= !(1u64 << (idx & 63));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land_cover::compute_water_distance;
    use crate::land_cover::LC_GRASSLAND;
    use crate::osm_parser::ProcessedNode;
    use once_cell::sync::OnceCell;

    fn node(id: u64, x: i32, z: i32) -> ProcessedNode {
        ProcessedNode {
            id,
            tags: Default::default(),
            x,
            z,
        }
    }

    fn tags(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    fn way(id: u64, nodes: Vec<ProcessedNode>, pairs: &[(&str, &str)]) -> ProcessedElement {
        ProcessedElement::Way(ProcessedWay {
            id,
            nodes,
            tags: tags(pairs),
        })
    }

    fn rect(
        id: u64,
        x0: i32,
        z0: i32,
        x1: i32,
        z1: i32,
        pairs: &[(&str, &str)],
    ) -> ProcessedElement {
        let ring = vec![
            node(1, x0, z0),
            node(2, x1, z0),
            node(3, x1, z1),
            node(4, x0, z1),
            node(1, x0, z0),
        ];
        way(id, ring, pairs)
    }

    fn grid_from(cells_per_meter: f64, f: impl Fn(usize, usize) -> u8) -> LandCoverData {
        let mut lc = grid_from_size(60, |_, _| false);
        lc.grid = (0..60)
            .map(|z| (0..60).map(|x| f(x, z)).collect())
            .collect();
        lc.water_distance = compute_water_distance(&lc.grid, 60, 60);
        lc.cells_per_meter = cells_per_meter;
        lc
    }

    /// A square grid of built-up land with water where `wet` says.
    fn grid_from_size(n: usize, wet: impl Fn(usize, usize) -> bool) -> LandCoverData {
        let grid: Vec<Vec<u8>> = (0..n)
            .map(|z| {
                (0..n)
                    .map(|x| if wet(x, z) { LC_WATER } else { LC_BUILT_UP })
                    .collect()
            })
            .collect();
        let water_distance = compute_water_distance(&grid, n, n);
        LandCoverData {
            grid,
            water_distance,
            water_blend_cache: OnceCell::new(),
            beach_tiles: OnceCell::new(),
            inland_water: Default::default(),
            width: n,
            height: n,
            cells_per_meter: 1.0,
        }
    }

    /// Built-up land with ESA water over x and z in 25..35.
    fn blob() -> LandCoverData {
        grid_from(1.0, |x, z| {
            if (25..35).contains(&x) && (25..35).contains(&z) {
                LC_WATER
            } else {
                LC_BUILT_UP
            }
        })
    }

    fn run(
        lc: &mut LandCoverData,
        heights: Option<&mut [Vec<f32>]>,
        elements: &[ProcessedElement],
    ) -> usize {
        run_at(lc, heights, elements, 0, None)
    }

    /// The grid placed with its first column at world x `min_x`.
    fn run_at(
        lc: &mut LandCoverData,
        heights: Option<&mut [Vec<f32>]>,
        elements: &[ProcessedElement],
        min_x: i32,
        region_halo: Option<i32>,
    ) -> usize {
        let bbox = XZBBox::rect_from_min_max(min_x, 0, min_x + 59, 59).unwrap();
        drop_unmapped_water(
            lc,
            heights.map(|h| (h, 1.0)),
            60,
            60,
            elements,
            &bbox,
            1.0,
            ChannelShape::default(),
            region_halo,
            &Sun {
                latitude: &|_| 60.0,
                floor: None,
            },
        )
    }

    #[test]
    fn one_world_judges_a_patch_alike_whatever_the_job_cuts() {
        // The blob stands at cells 25..35: world 505..515 from min_x 480 (across the region
        // line at 512), 25..35 from 0. Every element covers it with buildings.
        let roof = |min_x: i32| rect(1, min_x + 20, 20, min_x + 40, 40, &[("building", "yes")]);
        // Jobs with a halo of 40 on either side of the line see all of it, whatever else they
        // hold: each judges it the same way.
        for min_x in [480, 470, 485] {
            let mut lc = blob();
            assert_eq!(
                run_at(&mut lc, None, &[roof(min_x)], min_x, Some(40)),
                100,
                "min_x {min_x}"
            );
        }
        // A halo too short to see it whole from both regions: left alone by every job.
        for min_x in [480, 470, 485] {
            let mut lc = blob();
            assert_eq!(
                run_at(&mut lc, None, &[roof(min_x)], min_x, Some(2)),
                0,
                "min_x {min_x}"
            );
            assert_eq!(water_cells(&lc), 100);
        }
        // Inside one region: judged whatever the halo.
        for min_x in [0, 100, -100] {
            let mut lc = blob();
            assert_eq!(
                run_at(&mut lc, None, &[roof(min_x)], min_x, Some(0)),
                100,
                "min_x {min_x}"
            );
        }
        // Not One World: the old rule, whichever side of a line.
        let mut lc = blob();
        assert_eq!(run_at(&mut lc, None, &[roof(480)], 480, None), 100);
    }

    fn water_cells(lc: &LandCoverData) -> usize {
        lc.grid.iter().flatten().filter(|&&c| c == LC_WATER).count()
    }

    #[test]
    fn a_tower_shadow_under_streets_and_buildings_is_land() {
        let mut lc = blob();
        let elements = vec![
            rect(1, 20, 20, 40, 29, &[("building", "yes")]),
            way(
                2,
                vec![node(5, 0, 32), node(6, 59, 32)],
                &[("highway", "primary")],
            ),
        ];
        assert_eq!(run(&mut lc, None, &elements), 100);
        assert_eq!(water_cells(&lc), 0);
        assert_eq!(lc.grid[30][30], LC_BUILT_UP);
        assert_eq!(lc.water_distance[30][30], 0);
    }

    #[test]
    fn a_tower_shadow_on_a_raised_plaza_is_land() {
        for raised in [("layer", "1"), ("surface", "wood")] {
            let tags = [("highway", "pedestrian"), ("area", "yes"), raised];
            let mut lc = blob();
            assert_eq!(run(&mut lc, None, &[rect(1, 20, 20, 40, 40, &tags)]), 100);
        }
    }

    #[test]
    fn wet_turf_on_a_pitch_is_land_but_a_pool_is_not() {
        let pitch = rect(
            1,
            20,
            20,
            40,
            40,
            &[("leisure", "pitch"), ("sport", "soccer")],
        );
        let mut lc = blob();
        assert_eq!(run(&mut lc, None, &[pitch]), 100);
        assert_eq!(water_cells(&lc), 0);

        let pool = rect(
            1,
            20,
            20,
            40,
            40,
            &[("leisure", "pitch"), ("sport", "water_polo")],
        );
        let mut lc = blob();
        assert_eq!(run(&mut lc, None, &[pool]), 0);
        assert_eq!(water_cells(&lc), 100);
    }

    #[test]
    fn a_track_ring_leaves_its_infield_water() {
        let ring = rect(1, 20, 20, 40, 40, &[("leisure", "track")]);
        let mut lc = blob();
        assert_eq!(run(&mut lc, None, &[ring]), 0);
        let area = rect(1, 20, 20, 40, 40, &[("leisure", "track"), ("area", "yes")]);
        let mut lc = blob();
        assert_eq!(run(&mut lc, None, &[area]), 100);
    }

    #[test]
    fn dropped_water_loses_the_inland_mark() {
        let mut lc = blob();
        lc.inland_water = crate::land_cover::InlandWater::new(60, 60);
        lc.inland_water.set(30, 30);
        let building = rect(1, 20, 20, 40, 40, &[("building", "yes")]);
        assert_eq!(run(&mut lc, None, &[building]), 100);
        assert!(!lc.inland_water.get(30, 30));
    }

    #[test]
    fn a_large_region_needs_half_of_it_under_land() {
        // Two metres a cell: a 40 by 40 cell blob is 6400 square metres.
        let blob = |_: ()| {
            grid_from(0.5, |x, z| {
                if (10..50).contains(&x) && (10..50).contains(&z) {
                    LC_WATER
                } else {
                    LC_BUILT_UP
                }
            })
        };
        let mut lc = blob(());
        let quays = rect(1, 5, 10, 55, 26, &[("building", "yes")]);
        assert_eq!(run(&mut lc, None, &[quays]), 0, "two fifths is not enough");
        let mut lc = blob(());
        let block = rect(1, 5, 10, 55, 34, &[("building", "yes")]);
        assert_eq!(run(&mut lc, None, &[block]), 1600);
    }

    #[test]
    fn roofs_and_parts_over_water_prove_no_land() {
        for tags in [
            &[("building", "roof")][..],
            &[("building:part", "yes")][..],
            &[("building", "yes"), ("min_level", "2")][..],
            &[("building", "yes"), ("min_height", "6")][..],
        ] {
            let mut lc = blob();
            assert_eq!(
                run(&mut lc, None, &[rect(1, 20, 20, 40, 40, tags)]),
                0,
                "{tags:?}"
            );
        }
    }

    #[test]
    fn a_bay_drawn_as_a_way_accounts_for_its_water() {
        let mut lc = blob();
        let elements = vec![
            rect(1, 25, 25, 34, 34, &[("natural", "bay")]),
            rect(2, 20, 20, 40, 40, &[("building", "yes")]),
        ];
        assert_eq!(run(&mut lc, None, &elements), 0);
    }

    #[test]
    fn an_unmapped_pond_in_a_park_stays() {
        let mut lc = grid_from(1.0, |x, z| {
            if (25..35).contains(&x) && (25..35).contains(&z) {
                LC_WATER
            } else {
                LC_GRASSLAND
            }
        });
        let path = way(
            1,
            vec![node(1, 25, 0), node(2, 25, 59)],
            &[("highway", "footway")],
        );
        assert_eq!(run(&mut lc, None, &[path]), 0);
        assert_eq!(water_cells(&lc), 100);
    }

    #[test]
    fn water_osm_maps_stays_under_a_road() {
        let mut lc = blob();
        let elements = vec![
            rect(1, 25, 25, 34, 34, &[("natural", "water")]),
            way(
                2,
                vec![node(5, 0, 30), node(6, 59, 30)],
                &[("highway", "primary")],
            ),
            rect(3, 20, 20, 40, 29, &[("building", "yes")]),
        ];
        assert_eq!(run(&mut lc, None, &elements), 0);
        assert_eq!(water_cells(&lc), 100);
    }

    #[test]
    fn water_spilling_past_a_mapped_pool_onto_streets_is_land() {
        let mut lc = grid_from(1.0, |x, z| {
            if (10..50).contains(&x) && (20..40).contains(&z) {
                LC_WATER
            } else {
                LC_BUILT_UP
            }
        });
        let elements = vec![
            rect(1, 10, 20, 19, 39, &[("natural", "water")]),
            rect(2, 30, 15, 55, 45, &[("building", "yes")]),
        ];
        assert!(run(&mut lc, None, &elements) > 0);
        assert_eq!(lc.grid[30][15], LC_WATER, "the pool stays");
        assert_eq!(
            lc.grid[30][25], LC_WATER,
            "the rim beside the pool is the land override's"
        );
        assert_eq!(
            lc.grid[30][45], LC_BUILT_UP,
            "the spill onto the block goes"
        );
    }

    #[test]
    fn a_bridge_over_unmapped_water_proves_no_land() {
        let mut lc = blob();
        let bridge = way(
            1,
            vec![node(1, 0, 30), node(2, 59, 30)],
            &[("highway", "motorway"), ("bridge", "yes"), ("width", "12")],
        );
        assert_eq!(run(&mut lc, None, &[bridge]), 0);
        assert_eq!(water_cells(&lc), 100);
    }

    #[test]
    fn overture_footprints_prove_no_land() {
        let mut lc = blob();
        let boat = rect(
            0x8000_0000_0000_0001,
            20,
            20,
            40,
            40,
            &[("building", "yes")],
        );
        assert_eq!(run(&mut lc, None, &[boat]), 0);
        assert_eq!(water_cells(&lc), 100);
    }

    #[test]
    fn a_fountain_point_accounts_for_the_water_around_it() {
        let mut lc = blob();
        let mut fountain = node(9, 30, 30);
        fountain.tags = tags(&[("amenity", "fountain")]).into();
        let elements = vec![
            ProcessedElement::Node(fountain),
            rect(1, 20, 20, 40, 40, &[("place", "square")]),
        ];
        assert_eq!(run(&mut lc, None, &elements), 0);
        assert_eq!(water_cells(&lc), 100);
    }

    #[test]
    fn water_mostly_clear_of_mapped_land_stays() {
        let mut lc = blob();
        // A footway along the blob's edge covers two of its ten rows.
        let path = way(
            1,
            vec![node(1, 0, 25), node(2, 59, 25)],
            &[("highway", "footway")],
        );
        assert_eq!(run(&mut lc, None, &[path]), 0);
        assert_eq!(water_cells(&lc), 100);
    }

    #[test]
    fn water_beside_a_channel_mapped_as_a_line_stays() {
        // A river ESA sees 40 cells wide that OSM maps only as a centreline.
        let mut lc = grid_from(0.2, |x, z| {
            if (5..55).contains(&x) && (10..51).contains(&z) {
                LC_WATER
            } else {
                LC_BUILT_UP
            }
        });
        let elements = vec![
            way(
                1,
                vec![node(1, 0, 30), node(2, 59, 30)],
                &[("waterway", "river"), ("width", "4")],
            ),
            // Quays over half the water past the line on the north side.
            rect(2, 5, 10, 54, 17, &[("building", "yes")]),
        ];
        assert_eq!(run(&mut lc, None, &elements), 0);
        assert_eq!(lc.grid[12][30], LC_WATER);
    }

    #[test]
    fn a_shadow_clear_of_a_channel_mapped_as_a_line_still_goes() {
        let mut lc = grid_from(0.2, |x, z| {
            let shadow = (10..50).contains(&x) && (10..19).contains(&z);
            let river = (5..55).contains(&x) && (26..35).contains(&z);
            if shadow || river {
                LC_WATER
            } else {
                LC_BUILT_UP
            }
        });
        let elements = vec![
            way(
                1,
                vec![node(1, 0, 30), node(2, 59, 30)],
                &[("waterway", "river"), ("width", "4")],
            ),
            rect(2, 5, 5, 54, 21, &[("building", "yes")]),
        ];
        assert_eq!(run(&mut lc, None, &elements), 360);
        assert_eq!(lc.grid[14][30], LC_BUILT_UP);
        assert_eq!(lc.grid[30][30], LC_WATER);
    }

    #[test]
    fn water_at_the_edge_of_the_area_stays() {
        let mut lc = grid_from(1.0, |x, z| {
            if x < 10 && (25..35).contains(&z) {
                LC_WATER
            } else {
                LC_BUILT_UP
            }
        });
        let building = rect(1, -5, 20, 15, 40, &[("building", "yes")]);
        assert_eq!(run(&mut lc, None, &[building]), 0);
        assert_eq!(water_cells(&lc), 100);
    }

    #[test]
    fn the_ground_under_dropped_water_is_refilled_from_the_land_around() {
        // Five metres a cell: a shore band of 3 cells and a pull reach of 5.
        let in_blob = |x: usize, z: usize| (25..35).contains(&x) && (25..35).contains(&z);
        let mut lc = grid_from(
            0.2,
            |x, z| if in_blob(x, z) { LC_WATER } else { LC_BUILT_UP },
        );
        // Land at 10 leveled to 4 under the blob and pulled toward it within five cells.
        let mut heights: Vec<Vec<f32>> = (0..60)
            .map(|z| {
                (0..60)
                    .map(|x| {
                        if in_blob(x, z) {
                            return 4.0;
                        }
                        let dx = 25usize.saturating_sub(x).max(x.saturating_sub(34));
                        let dz = 25usize.saturating_sub(z).max(z.saturating_sub(34));
                        let d = dx + dz;
                        if d <= 5 {
                            let w = (5 - d) as f32 / 5.0;
                            10.0 * (1.0 - w) + 4.0 * w
                        } else {
                            10.0
                        }
                    })
                    .collect()
            })
            .collect();
        let building = rect(1, 20, 20, 40, 40, &[("building", "yes")]);
        assert_eq!(run(&mut lc, Some(&mut heights), &[building]), 100);
        for (z, row) in heights.iter().enumerate().take(42).skip(18) {
            for (x, &h) in row.iter().enumerate().take(42).skip(18) {
                assert!((h - 10.0).abs() < 0.05, "({x}, {z}) at {h}");
            }
        }
    }

    #[test]
    fn a_cliff_the_pull_left_alone_keeps_its_ground() {
        let in_blob = |x: usize, z: usize| (25..35).contains(&x) && (25..35).contains(&z);
        let mut lc = grid_from(
            0.2,
            |x, z| if in_blob(x, z) { LC_WATER } else { LC_BUILT_UP },
        );
        let mut heights: Vec<Vec<f32>> = (0..60)
            .map(|z| {
                (0..60)
                    .map(|x| if in_blob(x, z) { 4.0 } else { 10.0 })
                    .collect()
            })
            .collect();
        // Two cells off the blob, a crag 26 blocks above its water: past the pull's cliff.
        heights[30][37] = 30.0;
        let building = rect(1, 20, 20, 40, 40, &[("building", "yes")]);
        assert_eq!(run(&mut lc, Some(&mut heights), &[building]), 100);
        assert_eq!(heights[30][37], 30.0);
    }

    #[test]
    fn the_refill_fades_out_toward_the_edge_of_the_area() {
        // A blob two cells in from the west edge, with land pulled toward it on the edge itself.
        let in_blob = |x: usize, z: usize| (2..12).contains(&x) && (25..35).contains(&z);
        let mut lc = grid_from(
            0.2,
            |x, z| if in_blob(x, z) { LC_WATER } else { LC_BUILT_UP },
        );
        let mut heights: Vec<Vec<f32>> = (0..60)
            .map(|z| {
                (0..60)
                    .map(|x| match (in_blob(x, z), x, z) {
                        (true, _, _) => 4.0,
                        (false, 0..=1, 25..=34) => 6.0,
                        _ => 10.0,
                    })
                    .collect()
            })
            .collect();
        let building = rect(1, -5, 20, 20, 40, &[("building", "yes")]);
        assert_eq!(run(&mut lc, Some(&mut heights), &[building]), 100);
        assert_eq!(heights[30][0], 6.0, "the edge keeps what a neighbour sees");
        assert!(heights[30][1] > 6.0 && heights[30][1] < 10.0);
        assert!((heights[30][8] - 10.0).abs() < 0.05);
    }

    #[test]
    fn land_pulled_toward_real_water_keeps_its_ground() {
        let mut lc = grid_from(0.2, |x, z| {
            if (25..35).contains(&x) && (25..35).contains(&z) || x >= 55 {
                LC_WATER
            } else {
                LC_BUILT_UP
            }
        });
        let mut heights: Vec<Vec<f32>> = (0..60)
            .map(|_| (0..60).map(|x| if x >= 50 { 2.0 } else { 10.0 }).collect())
            .collect();
        let elements = vec![
            rect(1, 20, 20, 40, 40, &[("building", "yes")]),
            rect(2, 55, -5, 70, 65, &[("natural", "water")]),
        ];
        assert_eq!(run(&mut lc, Some(&mut heights), &elements), 100);
        assert_eq!(heights[10][52], 2.0, "the sea's own pull stays");
        assert!((heights[30][30] - 10.0).abs() < 0.05);
    }

    fn xorshift(state: &mut u64) -> u64 {
        *state ^= *state << 13;
        *state ^= *state >> 7;
        *state ^= *state << 17;
        *state
    }

    fn bits_of(n: usize, f: impl Fn(usize) -> bool) -> Vec<u64> {
        let mut bits = vec![0u64; n.div_ceil(64)];
        for i in (0..n).filter(|&i| f(i)) {
            set_bit(&mut bits, i);
        }
        bits
    }

    #[test]
    fn only_patches_clear_of_the_edge_and_of_channels_are_candidates() {
        let (w, h) = (40, 30);
        let unmapped = bits_of(w * h, |i| {
            let (x, z) = (i % w, i / w);
            // The sea at the edge, a pool beside a channel, a pool on its own, a basin too big.
            x < 5
                || (10..14).contains(&x) && (5..9).contains(&z)
                || (20..23).contains(&x) && (5..8).contains(&z)
                || (10..30).contains(&x) && (15..25).contains(&z)
        });
        let channel = bits_of(w * h, |i| i == 7 * w + 14);
        let mut seen = vec![0u64; unmapped.len()];
        let too_big = |cells: usize| cells > 100;
        let patches = candidate_patches(&unmapped, &channel, &mut seen, (w, h), too_big);
        assert_eq!(patches.len(), 1);
        assert_eq!(patches[0].start, 5 * w + 20);
        let b = patches[0].bounds;
        assert_eq!((b.x0, b.z0, b.x1, b.z1), (20, 5, 22, 7));
        assert_eq!(seen, unmapped, "every unmapped cell is visited");
    }

    #[test]
    fn elements_far_from_every_patch_are_skipped() {
        let map = GridMap {
            min_x: 0,
            min_z: 0,
            sx: 1.0,
            sz: 1.0,
            width: 1000,
            height: 1000,
            ox: 0.0,
            oz: 0.0,
        };
        let b = Bounds {
            x0: 500,
            z0: 500,
            x1: 510,
            z1: 510,
        };
        let tiles = PatchTiles::new(
            &[Patch {
                start: 0,
                bounds: b,
            }],
            1000,
            1000,
        );
        let line = |x: i32| [node(1, x, 0), node(2, x, 999)];
        assert!(tiles.near(&map, &line(505), 0));
        assert!(!tiles.near(&map, &line(100), 0));
        // A wide road whose centre runs a tile away still reaches the patch.
        let beside = (500 / TILE * TILE) as i32 - 10;
        assert!(!tiles.near(&map, &line(beside), 0));
        assert!(tiles.near(&map, &line(beside), 12));
        assert!(!tiles.near(&map, &[], 0));
    }

    /// The pull's walk over the whole grid, as the refill first ran it.
    fn pulled_everywhere(heights: &[Vec<f32>], pull: &Pull, (w, h): (usize, usize)) -> Vec<u64> {
        let n = w * h;
        let mut dist = vec![u16::MAX; n];
        let mut level = vec![0f32; n];
        let mut by_dropped = vec![false; n];
        let mut queue = VecDeque::new();
        for i in (0..n).filter(|&i| get_bit(pull.was_water, i)) {
            dist[i] = 0;
            level[i] = heights[i / w][i % w];
            by_dropped[i] = get_bit(pull.dropped, i);
            queue.push_back(i);
        }
        while let Some(i) = queue.pop_front() {
            if dist[i] as usize >= pull.reach {
                continue;
            }
            for j in neighbours(i, w, h) {
                if dist[j] == u16::MAX {
                    dist[j] = dist[i] + 1;
                    level[j] = level[i];
                    by_dropped[j] = by_dropped[i];
                    queue.push_back(j);
                }
            }
        }
        bits_of(n, |i| {
            dist[i] > 0 && by_dropped[i] && heights[i / w][i % w] - level[i] <= pull.cliff
        })
    }

    #[test]
    fn the_pull_worked_out_around_each_patch_matches_the_whole_grid() {
        let mut state = 0x2545_F491_4F6C_DD1Du64;
        for _ in 0..200 {
            let (w, h) = (
                40 + xorshift(&mut state) as usize % 90,
                40 + xorshift(&mut state) as usize % 90,
            );
            let reach = 1 + xorshift(&mut state) as usize % 12;
            let mut water = vec![false; w * h];
            let mut dropped = vec![false; w * h];
            let mut boxes = Vec::new();
            for k in 0..1 + xorshift(&mut state) % 10 {
                let (x0, z0) = (
                    xorshift(&mut state) as usize % w,
                    xorshift(&mut state) as usize % h,
                );
                let (x1, z1) = (
                    (x0 + 1 + xorshift(&mut state) as usize % 15).min(w - 1),
                    (z0 + 1 + xorshift(&mut state) as usize % 15).min(h - 1),
                );
                for z in z0..=z1 {
                    for x in x0..=x1 {
                        water[z * w + x] = true;
                        dropped[z * w + x] = k % 2 == 0;
                    }
                }
                if k % 2 == 0 {
                    boxes.push(Bounds { x0, z0, x1, z1 });
                }
            }
            // Later water keeps the cells it overlaps.
            for (i, d) in dropped.iter_mut().enumerate() {
                *d &= water[i];
            }
            let heights: Vec<Vec<f32>> = (0..h)
                .map(|_| (0..w).map(|_| (xorshift(&mut state) % 40) as f32).collect())
                .collect();
            let was_water = bits_of(w * h, |i| water[i]);
            let dropped = bits_of(w * h, |i| dropped[i]);
            let pull = Pull {
                dropped: &dropped,
                was_water: &was_water,
                reach,
                cliff: 15.0,
            };
            let mut windowed = dropped.clone();
            let mut whole = pulled_everywhere(&heights, &pull, (w, h));
            for b in &boxes {
                mark_pulled_land(&mut windowed, &heights, &pull, (w, h), *b);
            }
            for (a, d) in whole.iter_mut().zip(&dropped) {
                *a |= d;
            }
            assert_eq!(windowed, whole);
        }
    }

    /// Four slabs of buildings round the blob, none of them over it.
    fn yard(min_x: i32) -> Vec<ProcessedElement> {
        let slab =
            |id, x0, z0, x1, z1| rect(id, min_x + x0, z0, min_x + x1, z1, &[("building", "yes")]);
        vec![
            slab(1, 20, 17, 39, 20),
            slab(2, 20, 39, 39, 42),
            slab(3, 17, 20, 20, 39),
            slab(4, 39, 20, 42, 39),
        ]
    }

    #[test]
    fn a_puddle_in_a_yard_or_a_town_area_is_land() {
        let mut lc = blob();
        assert_eq!(run(&mut lc, None, &yard(0)), 100);
        assert_eq!(lc.grid[30][30], LC_BUILT_UP);
        let area = |kind| [rect(1, 0, 0, 59, 59, &[("landuse", kind)])];
        assert_eq!(run(&mut blob(), None, &area("residential")), 100);
        assert_eq!(run(&mut blob(), None, &area("industrial")), 100);
        assert_eq!(run(&mut blob(), None, &area("grass")), 0);
        // One side only is no yard.
        assert_eq!(run(&mut blob(), None, &yard(0)[..1]), 0);
        assert_eq!(run(&mut blob(), None, &[]), 0);
    }

    #[test]
    fn whatever_speaks_of_real_water_keeps_it() {
        for tags in [
            ("natural", "coastline"),
            ("man_made", "pier"),
            ("route", "ferry"),
            ("waterway", "canal"),
            ("leisure", "marina"),
            ("natural", "wetland"),
            ("harbour", "yes"),
        ] {
            let mut elements = yard(0);
            elements.push(way(9, vec![node(7, 0, 50), node(8, 59, 50)], &[tags]));
            assert_eq!(run(&mut blob(), None, &elements), 0, "{tags:?}");
        }
        let mut elements = yard(0);
        elements.push(rect(9, 20, 20, 40, 40, &[("landuse", "farmland")]));
        assert_eq!(run(&mut blob(), None, &elements), 0);
        // A shadow joined to mapped water stays with it.
        let mut river = grid_from(1.0, |x, z| {
            if x < 8 || (x < 50 && (25..35).contains(&z)) {
                LC_WATER
            } else {
                LC_BUILT_UP
            }
        });
        let elements = [
            rect(9, -5, -5, 8, 65, &[("natural", "water")]),
            rect(1, 0, 0, 59, 59, &[("landuse", "residential")]),
        ];
        assert_eq!(run(&mut river, None, &elements), 0);
    }

    #[test]
    fn a_puddle_over_a_piece_border_goes_alike_or_stays_alike() {
        // World 505..515 from min_x 480, across the line at 512. A halo that holds it and all
        // that judges it from both regions: every job takes it; a shorter one: none does.
        for (halo, taken) in [(128, 100), (4, 0)] {
            for min_x in [480, 485] {
                let mut lc = grid_from(1.0, |x, z| {
                    let world = min_x + x as i32;
                    if (505..515).contains(&world) && (25..35).contains(&z) {
                        LC_WATER
                    } else {
                        LC_BUILT_UP
                    }
                });
                let n = run_at(&mut lc, None, &yard(480), min_x, Some(halo));
                assert_eq!(n, taken, "halo {halo} min_x {min_x}");
            }
        }
    }

    #[test]
    fn a_northern_town_loses_a_shadow_of_any_size_and_keeps_its_port() {
        let zone = [rect(1, 0, 0, 599, 599, &[("landuse", "industrial")])];
        let bbox = XZBBox::rect_from_min_max(0, 0, 599, 599).unwrap();
        // 40,000 cells: far over a puddle.
        let lake = || {
            grid_from_size(600, |x, z| {
                (200..400).contains(&x) && (200..400).contains(&z)
            })
        };
        assert_eq!(town_floor(-100.0, 1.0), -90.0);
        let small = || {
            grid_from_size(600, |x, z| {
                (200..210).contains(&x) && (200..210).contains(&z)
            })
        };
        for (lake, ground, gone) in [
            (&lake as &dyn Fn() -> LandCoverData, -60.0, 40_000),
            (&lake, -99.0, 0),
            (&small, -60.0, 100),
            (&small, -99.0, 0),
        ] {
            let mut heights = vec![vec![ground; 600]; 600];
            let n = drop_unmapped_water(
                &mut lake(),
                Some((&mut heights, 1.0)),
                600,
                600,
                &zone,
                &bbox,
                1.0,
                ChannelShape::default(),
                None,
                &Sun {
                    latitude: &|_| 69.3,
                    floor: Some(town_floor(-100.0, 1.0)),
                },
            );
            assert_eq!(n, gone, "ground {ground}");
        }
    }

    #[test]
    fn jobs_agree_at_the_shadow_line_and_the_south_keeps_its_canals() {
        // Latitude falls southward through 66 at world row 300.
        let latitude = |z: i32| 66.0 + f64::from(300 - z) * 0.001;
        let go = |min_z: i32, latitude: &dyn Fn(i32) -> f64| {
            let mut lc = grid_from_size(600, |x, z| {
                (200..400).contains(&x) && (150..450).contains(&(min_z + z as i32))
            });
            let zone = [rect(1, 0, 0, 599, 899, &[("landuse", "residential")])];
            let bbox = XZBBox::rect_from_min_max(0, min_z, 599, min_z + 599).unwrap();
            let mut heights = vec![vec![0.0; 600]; 600];
            drop_unmapped_water(
                &mut lc,
                Some((&mut heights, 1.0)),
                600,
                600,
                &zone,
                &bbox,
                1.0,
                ChannelShape::default(),
                None,
                &Sun {
                    latitude,
                    floor: Some(-90.0),
                },
            );

            lc.grid[(150 - min_z) as usize..(450 - min_z) as usize].to_vec()
        };
        let (a, b) = (go(0, &latitude), go(100, &latitude));
        assert_eq!(a, b);
        assert_eq!(a[299][300], LC_WATER);
        assert_ne!(a[0][300], LC_WATER);
        // A yard's puddle in the south stays.
        let mut lc = blob();
        let bbox = XZBBox::rect_from_min_max(0, 0, 59, 59).unwrap();
        let south = Sun {
            latitude: &|_| 26.0,
            floor: None,
        };
        let n = drop_unmapped_water(
            &mut lc,
            None,
            60,
            60,
            &yard(0),
            &bbox,
            1.0,
            ChannelShape::default(),
            None,
            &south,
        );
        assert_eq!(n, 0);
    }
}
