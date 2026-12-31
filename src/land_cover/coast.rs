//! The shore by the map's coastline (`--regional-style on`). The satellite's cells are 10 m wide,
//! so a straight harbour wall comes out of them as a row of bays, and a sea town's canals are as
//! wide as a line is drawn. Near a coastline its two sides say what is land and what is water.

use super::area_channels::{is_channel, leave_out_lines};
use super::osm_land_override::{
    fill_rings, get_bit, is_building, mapped_water_areas, stamp_channel, water_bits, GridMap,
};
use super::unmapped_water::refill_dropped;
use super::{compute_water_distance, nearest_land_class, LandCoverData, LC_WATER};
use crate::coordinate_system::cartesian::XZBBox;
use crate::element_processing::waterways::ChannelShape;
use crate::osm_parser::ProcessedElement;
use fnv::FnvHashMap;
use std::collections::VecDeque;

/// How far from the line it is trusted over the satellite, in blocks: a cell and a bit.
const REACH: f64 = 14.0;
/// Ground this much over the water is no water the satellite missed.
const MAX_BANK: f32 = 10.0;

/// How far to either side of a pier the boats lie, in blocks.
const BERTHS: i32 = 22;

/// The sides of the coastline: per cell of the grid near it the distance off the line, over 0
/// on the water's side.
type Sides = FnvHashMap<(i32, i32), f32>;

/// The coast runs with the land on its left and the water on its right.
fn sides(lines: &[Vec<(i32, i32)>], map: &GridMap) -> Sides {
    let reach = REACH * map.sx.max(map.sz);
    let (w, h) = (map.width as f64 - 1.0, map.height as f64 - 1.0);
    let mut near: FnvHashMap<(i32, i32), (f64, f64)> = FnvHashMap::default();
    for pair in lines.iter().flat_map(|l| l.windows(2)) {
        let [(ax, az), (bx, bz)] = [pair[0], pair[1]].map(|(x, z)| (map.gx(x), map.gz(z)));
        let (dx, dz) = (bx - ax, bz - az);
        let long = dx.hypot(dz);
        if long == 0.0 {
            continue;
        }
        let from = |a: f64, b: f64| (a.min(b) - reach).max(0.0).ceil() as i32;
        let to = |a: f64, b: f64, most: f64| (a.max(b) + reach).min(most).floor() as i32;
        for z in from(az, bz)..=to(az, bz, h) {
            for x in from(ax, bx)..=to(ax, bx, w) {
                let (px, pz) = (f64::from(x) - ax, f64::from(z) - az);
                let t = ((px * dx + pz * dz) / (long * long)).clamp(0.0, 1.0);
                let off = (px - t * dx).hypot(pz - t * dz);
                if off > reach {
                    continue;
                }
                let side = (dx * pz - dz * px) / long;
                let best = near.entry((x, z)).or_insert((f64::MAX, 0.0));
                // Off a corner both its lines are as near: the one seen less from its end tells.
                if off < best.0 - 1e-6 || (off < best.0 + 1e-6 && side.abs() > best.1.abs()) {
                    *best = (off, side);
                }
            }
        }
    }
    let signed = |(off, side): (f64, f64)| if side > 0.0 { off as f32 } else { -off as f32 };
    near.into_iter().map(|(c, v)| (c, signed(v))).collect()
}

/// Moves the shore onto the coastline `lines`, and leaves the channels drawn between two coasts
/// out of `elements`, which would be drawn as wide as they are guessed.
pub fn follow_coast(
    land_cover: &mut LandCoverData,
    terrain: Option<(&mut [Vec<f32>], f64)>,
    (world_width, world_height): (usize, usize),
    lines: &[Vec<(i32, i32)>],
    elements: &mut Vec<ProcessedElement>,
    xzbbox: &XZBBox,
    channels: ChannelShape,
) {
    let (width, height) = (land_cover.width, land_cover.height);
    let Some((heights, blocks_per_meter)) = terrain else {
        return;
    };
    if width < 2
        || height < 2
        || world_width < 2
        || world_height < 2
        || heights.len() < height
        || heights.iter().take(height).any(|r| r.len() < width)
    {
        return;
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
    let sides = sides(lines, &map);
    if sides.is_empty() {
        return;
    }
    let was_water = water_bits(&land_cover.grid, width, height);

    // Round a pier too, where the satellite took the boats for land: the line itself, a band
    // on both its sides, keeps that off the shore.
    let mut harbour = vec![0u64; (width * height).div_ceil(64)];
    for element in elements.iter() {
        match element {
            ProcessedElement::Way(w) if w.tags.get("man_made").is_some_and(|v| v == "pier") => {
                stamp_channel(&mut harbour, &w.nodes, 2 * BERTHS + 1, None, &map, xzbbox);
            }
            _ => {}
        }
    }
    let wet = |x: i32, z: i32| match sides.get(&(x, z)) {
        Some(&off) => off > 0.0,
        None => {
            (0..width as i32).contains(&x)
                && (0..height as i32).contains(&z)
                && get_bit(&harbour, z as usize * width + x as usize)
        }
    };
    let berths = (0..width * height)
        .filter(|&i| get_bit(&harbour, i))
        .map(|i| ((i % width) as i32, (i / width) as i32));
    let flooded = flood(
        land_cover,
        heights,
        sides.keys().copied().chain(berths),
        wet,
    );

    // Land where the satellite's water, or a channel drawn too wide, reaches over the line. A
    // mapped dock or a stream's own mouth stays.
    leave_out_lines(elements, |x, z| {
        let cell = (map.gx(x).round() as i32, map.gz(z).round() as i32);
        sides.get(&cell).is_some_and(|&off| off > 0.0)
    });
    let mut mapped = mapped_water_areas(elements, &map, xzbbox);
    for element in elements.iter() {
        match element {
            ProcessedElement::Way(way) if is_channel(way) => {
                let wide = channels.width(&way.tags["waterway"], &way.tags);
                let roads = channels.roads_at_grade;
                stamp_channel(&mut mapped, &way.nodes, wide, roads, &map, xzbbox);
            }
            _ => {}
        }
    }
    let mut dry: Vec<u32> = (sides.iter())
        .map(|(&(x, z), &off)| (z as usize * width + x as usize, off))
        .filter(|&(i, off)| off <= 0.0 && get_bit(&was_water, i))
        .filter(|&(i, _)| !get_bit(&mapped, i))
        .map(|(i, _)| i as u32)
        .collect();
    dry.sort_unstable();
    let radius = (2.0 * REACH * map.sx.max(map.sz)).ceil() as i32;
    let classes: Vec<Option<u8>> = (dry.iter())
        .map(|&i| {
            let (x, z) = (i as usize % width, i as usize / width);
            nearest_land_class(&land_cover.grid, width, height, x, z, radius)
        })
        .collect();
    let mut raised = Vec::with_capacity(dry.len());
    for (i, class) in dry.into_iter().zip(classes) {
        if let Some(class) = class {
            land_cover.grid[i as usize / width][i as usize % width] = class;
            raised.push(i);
        }
    }
    refill_dropped(land_cover, heights, blocks_per_meter, &raised, &was_water);
    if flooded + raised.len() > 0 {
        eprintln!(
            "Coastline: {flooded} cells of the shore to water, {} to land",
            raised.len()
        );
        land_cover.water_distance = compute_water_distance(&land_cover.grid, width, height);
        land_cover.invalidate_water_blend_grid();
    }
}

/// Water spreads from the water there is over the ground `wet`, at its level. The cells filled.
#[allow(clippy::neg_cmp_op_on_partial_ord)]
fn flood(
    land_cover: &mut LandCoverData,
    heights: &mut [Vec<f32>],
    cells: impl Iterator<Item = (i32, i32)>,
    wet: impl Fn(i32, i32) -> bool,
) -> usize {
    let is_water =
        |cover: &LandCoverData, (x, z): (i32, i32)| cover.grid[z as usize][x as usize] == LC_WATER;
    let mut queue: VecDeque<(i32, i32)> = cells
        .filter(|&c| wet(c.0, c.1) && is_water(land_cover, c))
        .collect();
    queue.make_contiguous().sort_unstable();
    let mut flooded = 0;
    while let Some((x, z)) = queue.pop_front() {
        let level = heights[z as usize][x as usize];
        for (nx, nz) in [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)] {
            if !wet(nx, nz) || is_water(land_cover, (nx, nz)) {
                continue;
            }
            let ground = &mut heights[nz as usize][nx as usize];
            if !(*ground > level + MAX_BANK) {
                *ground = level;
                land_cover.grid[nz as usize][nx as usize] = LC_WATER;
                flooded += 1;
                queue.push_back((nx, nz));
            }
        }
    }
    flooded
}

/// How far to either side of a ferry's line there is water, in blocks.
const FAIRWAY: i32 = 12;

/// Water where a ferry runs and the satellite sees land, as in a canal between houses: up to
/// the buildings and the streets beside it.
pub fn follow_ferries(
    land_cover: &mut LandCoverData,
    heights: &mut [Vec<f32>],
    dims: (usize, usize),
    elements: &[ProcessedElement],
    xzbbox: &XZBBox,
) {
    let (width, height) = (land_cover.width, land_cover.height);
    let lines: Vec<_> = elements
        .iter()
        .filter_map(|e| match e {
            ProcessedElement::Way(w) if w.tags.get("route").is_some_and(|r| r == "ferry") => {
                Some(&w.nodes)
            }
            _ => None,
        })
        .collect();
    if lines.is_empty()
        || (width, height) != dims
        || heights.len() < height
        || heights.iter().take(height).any(|r| r.len() < width)
    {
        return;
    }
    let map = super::streams::block_map(xzbbox, width, height);
    let mut fairway = vec![0u64; (width * height).div_ceil(64)];
    let mut built = fairway.clone();
    for nodes in lines {
        stamp_channel(&mut fairway, nodes, 2 * FAIRWAY + 1, None, &map, xzbbox);
    }
    for element in elements {
        match element {
            ProcessedElement::Way(w) if is_building(&w.tags) => {
                fill_rings(&mut built, std::slice::from_ref(&w.nodes), &map);
            }
            ProcessedElement::Relation(r) if is_building(&r.tags) => {
                let rings = super::osm_land_override::relation_rings(r, xzbbox);
                fill_rings(&mut built, &rings, &map);
            }
            ProcessedElement::Way(w)
                if w.tags.contains_key("highway") && !w.tags.contains_key("bridge") =>
            {
                stamp_channel(&mut built, &w.nodes, 3, None, &map, xzbbox);
            }
            _ => {}
        }
    }
    let wet = |x: i32, z: i32| {
        (0..width as i32).contains(&x) && (0..height as i32).contains(&z) && {
            let i = z as usize * width + x as usize;
            get_bit(&fairway, i) && !get_bit(&built, i)
        }
    };
    let cells = (0..height as i32).flat_map(|z| (0..width as i32).map(move |x| (x, z)));
    let flooded = flood(land_cover, heights, cells, wet);
    if flooded > 0 {
        eprintln!("Ferries: {flooded} cells of their way to water");
        land_cover.water_distance = compute_water_distance(&land_cover.grid, width, height);
        land_cover.invalidate_water_blend_grid();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land_cover::LC_BUILT_UP;
    use crate::osm_parser::{ProcessedNode, ProcessedWay};

    #[test]
    fn the_shore_and_a_canal_follow_the_coastline_and_not_the_satellite() {
        let n = 120usize;
        // The satellite's sea south of a shore in bays of 10, from z = 50 or 60 on.
        let sea = |x: usize, z: usize| z >= if (x / 10).is_multiple_of(2) { 50 } else { 60 };
        // And a canal drawn 9 wide along x = 60, from z = 20 down to it.
        let canal = |x: usize, z: usize| (20..60).contains(&z) && x.abs_diff(60) <= 4;
        let wet = |x: usize, z: usize| sea(x, z) || canal(x, z);
        let grid: Vec<Vec<u8>> = (0..n)
            .map(|z| {
                (0..n)
                    .map(|x| if wet(x, z) { LC_WATER } else { LC_BUILT_UP })
                    .collect()
            })
            .collect();
        let mut heights: Vec<Vec<f32>> = (0..n)
            .map(|z| (0..n).map(|x| if wet(x, z) { 0.0 } else { 3.0 }).collect())
            .collect();
        let mut cover = LandCoverData {
            grid,
            water_distance: vec![vec![0; n]; n],
            water_blend_cache: once_cell::sync::OnceCell::new(),
            beach_tiles: once_cell::sync::OnceCell::new(),
            inland_water: Default::default(),
            width: n,
            height: n,
            cells_per_meter: 1.0,
        };
        let node = |(x, z): (i32, i32)| ProcessedNode {
            id: (x * 1000 + z) as u64,
            tags: Default::default(),
            x,
            z,
        };
        let line = ProcessedWay {
            id: 1,
            nodes: [(60, 20), (60, 70)].map(node).to_vec(),
            tags: [("waterway".to_string(), "canal".to_string())]
                .into_iter()
                .collect(),
        };
        let pier = ProcessedWay {
            id: 2,
            nodes: [(30, 54), (30, 100)].map(node).to_vec(),
            tags: [("man_made".to_string(), "pier".to_string())]
                .into_iter()
                .collect(),
        };
        // Boats at a pier, land to the satellite.
        for z in 75..95 {
            cover.grid[z][20..45].fill(LC_BUILT_UP);
            heights[z][20..45].fill(1.0);
        }
        let mut elements = vec![ProcessedElement::Way(line), ProcessedElement::Way(pier)];
        // The town in the north, the coast around it at z = 55, up one side of a canal between
        // x = 58 and 62, and down the other. Water on the right, so from the west to the east.
        let coast = [(0, 55), (58, 55), (58, 20), (62, 20), (62, 55), (119, 55)];
        let area = XZBBox::rect_from_xz_lengths(n as f64 - 1.0, n as f64 - 1.0).unwrap();
        let channels = ChannelShape {
            scale: 1.0,
            width_cap: None,
            roads_at_grade: None,
        };
        let terrain = Some((heights.as_mut_slice(), 1.0));
        follow_coast(
            &mut cover,
            terrain,
            (n, n),
            &[coast.to_vec()],
            &mut elements,
            &area,
            channels,
        );
        for x in 0..n {
            assert_eq!(cover.grid[56][x], LC_WATER, "{x}");
            let shore = cover.grid[54][x] == LC_WATER;
            assert_eq!(shore, (59..=61).contains(&x), "{x}");
        }
        assert!((75..95).all(|z| cover.grid[z][25] == LC_WATER && heights[z][25] == 0.0));
        assert_eq!(heights[56][5], 0.0);
        assert_eq!(heights[57][15], 0.0, "sunk onto the sea");
        assert!(heights[52][5] > 0.0, "land over the sea again");
        assert!((21..55).all(|z| cover.grid[z][60] == LC_WATER));
        assert!((22..54).all(|z| cover.grid[z][57] == LC_BUILT_UP));
        // The canal is not drawn as wide as it was guessed; past the coast's reach it goes on.
        let wide = elements.iter().any(
            |e| matches!(e, ProcessedElement::Way(w) if w.nodes.iter().any(|n| (26..50).contains(&n.z))),
        );
        assert!(!wide);
    }

    #[test]
    fn a_ferry_runs_on_water_between_the_houses() {
        let n = 80usize;
        let mut cover = crate::land_cover::streams::tests::grass(n);
        for row in &mut cover.grid[..20] {
            row.fill(LC_WATER);
        }
        let mut heights = vec![vec![2.0; n]; n];
        heights[..20].iter_mut().for_each(|r| r.fill(0.0));
        let way = |id, tag: (&str, &str), points: &[(i32, i32)]| {
            let node = |&(x, z): &(i32, i32)| crate::osm_parser::ProcessedNode {
                id: (x * 1000 + z) as u64,
                tags: Default::default(),
                x,
                z,
            };
            ProcessedElement::Way(crate::osm_parser::ProcessedWay {
                id,
                nodes: points.iter().map(node).collect(),
                tags: [(tag.0.to_string(), tag.1.to_string())]
                    .into_iter()
                    .collect(),
            })
        };
        let house = [(46, 30), (60, 30), (60, 60), (46, 60), (46, 30)];
        let elements = [
            way(1, ("route", "ferry"), &[(40, 5), (40, 60)]),
            way(2, ("building", "yes"), &house),
        ];
        let area = XZBBox::rect_from_min_max(0, 0, n as i32 - 1, n as i32 - 1).unwrap();
        follow_ferries(&mut cover, &mut heights, (n, n), &elements, &area);
        assert_eq!((cover.grid[50][40], heights[50][40]), (LC_WATER, 0.0));
        assert_eq!(cover.grid[50][30], LC_WATER);
        assert_ne!(cover.grid[50][50], LC_WATER, "the house");
        assert_ne!(cover.grid[50][20], LC_WATER, "past the fairway");
    }
}
