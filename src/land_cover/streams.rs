//! The surface of streams and canals mapped as a line, and of narrow lakes and moats
//! (`--regional-style on`). Drawn on the
//! ground as it is they go up and down with every bump of it, each column on a level of its own.
//! Here the ground under a channel is laid to one level across, the brim of its lower bank,
//! which only falls downstream.

use super::area_channels::is_channel;
use super::osm_land_override::{
    fill_rings, get_bit, is_water_area_relation, is_water_area_way, mapped_water_areas,
    relation_rings, stamp_channel, GridMap,
};
use super::{LandCoverData, LC_WATER};
use crate::coordinate_system::cartesian::XZBBox;
use crate::element_processing::waterways::{channel_reach, channel_walk, ChannelShape};
use crate::osm_parser::ProcessedElement;
use fnv::FnvHashMap;
use rayon::prelude::*;

/// How far along the line a cell looks for lower ground upstream, in cells. Bounded, so that every job sees the same.
const LOOK: usize = 40;
/// Ground this much over the channel is a bank the line was drawn too close to.
const MAX_CUT: f32 = 4.0;

/// One place along a line: the lowest ground across the channel and right beside it, and whether
/// water that keeps its own level, a mapped lake or a river the satellite sees, reaches into it.
struct Place {
    ground: f32,
    bank: f32,
    still: bool,
    cells: Vec<(i32, i32)>,
}

/// The level of every place: the lowest ground upstream. The water stands to the brim of its
/// lower bank, but goes no deeper than a block into the ground for it.
fn levels(places: &[Place]) -> Vec<Option<f32>> {
    let brim = |p: &Place| p.ground.min(p.bank).max(p.ground - 1.0);
    (0..places.len())
        .map(|i| {
            let up = places[i.saturating_sub(LOOK)..=i].iter().map(brim);
            let lowest = up.fold(f32::INFINITY, f32::min).round();
            (!places[i].still && places[i].ground.is_finite()).then_some(lowest)
        })
        .collect()
}

/// How far over a still water its lowest ground is looked for: 64 cells in all, in passes that
/// each widen the window by so many. Well inside the 96 blocks every job sees past its edge.
const POOL: [usize; 5] = [1, 3, 9, 27, 24];

/// The lowest of the `POOL` cells either side of each.
fn lowest_around(mut line: Vec<f32>) -> Vec<f32> {
    for r in POOL {
        let at = |i: Option<usize>| {
            i.and_then(|i| line.get(i))
                .copied()
                .unwrap_or(f32::INFINITY)
        };
        let wider = (0..line.len())
            .map(|i| at(Some(i)).min(at(i.checked_sub(r))).min(at(Some(i + r))))
            .collect();
        line = wider;
    }
    line
}

/// Lays the ground inside every mapped lake, pond and moat to the lowest of it near by. The
/// heights are coarser than a moat is wide: with banks in them only its low spots held water.
pub fn level_lakes(
    heights: &mut [Vec<f32>],
    (width, height): (usize, usize),
    elements: &[ProcessedElement],
    xzbbox: &XZBBox,
) {
    if heights.len() < height || heights.iter().take(height).any(|r| r.len() < width) {
        return;
    }
    let map = block_map(xzbbox, width, height);
    for element in elements {
        let (tags, rings) = match element {
            ProcessedElement::Way(way) if is_water_area_way(way) => {
                let ring = crate::clipping::clip_water_ring_to_bbox(&way.nodes, xzbbox);
                (&way.tags, ring.into_iter().collect::<Vec<_>>())
            }
            ProcessedElement::Relation(rel) if is_water_area_relation(rel) => {
                (&rel.tags, relation_rings(rel, xzbbox))
            }
            _ => continue,
        };
        let flows = |v: &String| {
            matches!(
                v.as_str(),
                "river" | "stream" | "canal" | "rapids" | "ditch" | "drain"
            )
        };
        if tags.contains_key("waterway") || tags.get("water").is_some_and(flows) {
            continue;
        }
        let nodes = || rings.iter().flatten();
        let (Some(x0), Some(x1)) = (nodes().map(|n| n.x).min(), nodes().map(|n| n.x).max()) else {
            continue;
        };
        let (z0, z1) = (nodes().map(|n| n.z).min(), nodes().map(|n| n.z).max());
        let cell = |v: i32, min: i32, len: usize| (v - min).clamp(0, len as i32 - 1) as usize;
        let (x0, x1) = (cell(x0, map.min_x, width), cell(x1, map.min_x, width));
        let z0 = cell(z0.expect("has nodes"), map.min_z, height);
        let z1 = cell(z1.expect("has nodes"), map.min_z, height);
        let mut water = vec![0u64; (width * height).div_ceil(64)];
        fill_rings(&mut water, &rings, &map);
        // The lowest along each row, then of those down each column.
        let ground = |x: usize, z: usize| {
            let h = heights[z][x];
            if get_bit(&water, z * width + x) && h.is_finite() {
                h
            } else {
                f32::INFINITY
            }
        };
        let rows: Vec<Vec<f32>> = (z0..=z1)
            .map(|z| lowest_around((x0..=x1).map(|x| ground(x, z)).collect()))
            .collect();
        for x in x0..=x1 {
            let column = lowest_around(rows.iter().map(|row| row[x - x0]).collect());
            for (z, low) in (z0..=z1).zip(column) {
                if get_bit(&water, z * width + x) && heights[z][x] - low <= MAX_CUT {
                    heights[z][x] = heights[z][x].min(low);
                }
            }
        }
    }
}

/// Rises of a water's surface up to twice this wide, in cells, go.
const HUMP: usize = 14;
/// Closer to the shore than this many cells a rise over `MAX_CUT` is a pool over a fall.
const OPEN_WATER: u8 = 6;

/// Takes the humps and shelves off the water's surface: what a coastline or a bridge adds along
/// a river came with the bank's height, and a bridge in the heights stands in it as a hill. The
/// lowest within reach through the water, then the highest of those, so a fall, a weir and a
/// stream's slope stay where they are.
pub fn level_rivers(land_cover: &LandCoverData, heights: &mut [Vec<f32>]) {
    let (width, height) = (land_cover.width, land_cover.height);
    if heights.len() < height || heights.iter().take(height).any(|r| r.len() < width) {
        return;
    }
    let cover = land_cover
        .grid
        .iter()
        .take(height)
        .flat_map(|r| &r[..width]);
    let is_wet: Vec<bool> = cover.map(|&c| c == LC_WATER).collect();
    let wet = |i: usize| is_wet[i];
    let water: Vec<usize> = (0..width * height).filter(|&i| wet(i)).collect();
    let mut level: Vec<f32> = heights
        .iter()
        .take(height)
        .flat_map(|r| r[..width].iter().copied())
        .collect();
    let mut spread = |of: fn(f32, f32) -> f32| {
        for _ in 0..HUMP {
            let from = &level;
            let next: Vec<f32> = water
                .par_iter()
                .map(|&i| {
                    let beside = [
                        (i % width > 0).then(|| i - 1),
                        (i % width + 1 < width).then(|| i + 1),
                        i.checked_sub(width),
                        Some(i + width).filter(|&n| n < width * height),
                    ];
                    let water = beside.into_iter().flatten().filter(|&n| wet(n));
                    water.fold(from[i], |h, n| of(h, from[n]))
                })
                .collect();
            water.iter().zip(next).for_each(|(&i, h)| level[i] = h);
        }
    };
    spread(f32::min);
    spread(f32::max);
    for (i, &level) in level.iter().enumerate().filter(|&(i, _)| wet(i)) {
        let (x, z) = (i % width, i / width);
        // Past its cap the distance to the shore reads 0.
        let off = land_cover.water_distance[z][x];
        if heights[z][x] - level <= MAX_CUT || off == 0 || off >= OPEN_WATER {
            heights[z][x] = heights[z][x].min(level);
        }
    }
}

/// The grid over `xzbbox` with a cell to a block.
pub(super) fn block_map(xzbbox: &XZBBox, width: usize, height: usize) -> GridMap {
    GridMap {
        min_x: xzbbox.min_x(),
        min_z: xzbbox.min_z(),
        sx: 1.0,
        sz: 1.0,
        width,
        height,
        ox: 0.0,
        oz: 0.0,
    }
}

pub fn level_streams(
    land_cover: &LandCoverData,
    heights: &mut [Vec<f32>],
    (world_width, world_height): (usize, usize),
    elements: &[ProcessedElement],
    xzbbox: &XZBBox,
    channels: ChannelShape,
) {
    let (width, height) = (land_cover.width, land_cover.height);
    // Only where a cell is a block: a coarser grid has no room for a stream's own level.
    if (width, height) != (world_width, world_height)
        || heights.len() < height
        || heights.iter().take(height).any(|r| r.len() < width)
    {
        return;
    }
    let ways = || {
        elements.iter().filter_map(|e| match e {
            ProcessedElement::Way(way) if is_channel(way) => Some(way),
            _ => None,
        })
    };
    let map = block_map(xzbbox, width, height);
    let lakes = mapped_water_areas(elements, &map, xzbbox);
    let mut drawn = vec![0u64; (width * height).div_ceil(64)];
    let wide =
        |way: &crate::osm_parser::ProcessedWay| channels.width(&way.tags["waterway"], &way.tags);
    for way in ways() {
        let roads = channels.roads_at_grade;
        stamp_channel(&mut drawn, &way.nodes, wide(way), roads, &map, xzbbox);
    }
    let at = |x: i32, z: i32| {
        let inside = (xzbbox.min_x()..=xzbbox.max_x()).contains(&x)
            && (xzbbox.min_z()..=xzbbox.max_z()).contains(&z);
        inside.then(|| ((x - map.min_x) as usize, (z - map.min_z) as usize))
    };
    let still = |x: i32, z: i32| {
        at(x, z).is_some_and(|(gx, gz)| {
            let i = gz * width + gx;
            get_bit(&lakes, i) || land_cover.grid[gz][gx] == LC_WATER && !get_bit(&drawn, i)
        })
    };

    let area = (
        xzbbox.min_x(),
        xzbbox.max_x(),
        xzbbox.min_z(),
        xzbbox.max_z(),
    );
    let mut to: FnvHashMap<(usize, usize), f32> = FnvHashMap::default();
    for way in ways() {
        let reach = channel_reach(wide(way));
        let reach = reach.0.max(reach.1) + 1;
        let mut places: Vec<Place> = Vec::new();
        let mut last = None;
        let roads = channels.roads_at_grade;
        channel_walk(&way.nodes, wide(way), roads, area, |c, x, z| {
            if last != Some(c) {
                last = Some(c);
                let beside = [(reach, 0), (-reach, 0), (0, reach), (0, -reach), (0, 0)];
                let r = reach;
                let around = [
                    (r, 0),
                    (-r, 0),
                    (0, r),
                    (0, -r),
                    (r, r),
                    (-r, r),
                    (r, -r),
                    (-r, -r),
                ];
                let banks = around.iter().filter_map(|(dx, dz)| at(c.x + dx, c.z + dz));
                places.push(Place {
                    ground: f32::INFINITY,
                    bank: banks
                        .map(|(x, z)| heights[z][x])
                        .fold(f32::INFINITY, f32::min),
                    still: beside.iter().any(|(dx, dz)| still(c.x + dx, c.z + dz)),
                    cells: Vec::new(),
                });
            }
            let place = places.last_mut().expect("pushed above");
            // A road beside the stream keeps its ground.
            if let Some((gx, gz)) = at(x, z).filter(|_| !roads.is_some_and(|r| r.contains(x, z))) {
                let ground = heights[gz][gx];
                if ground.is_finite() {
                    place.ground = place.ground.min(ground);
                    place.cells.push((x, z));
                }
            }
        });
        for (place, level) in places.iter().zip(levels(&places)) {
            let Some(level) = level else { continue };
            for cell in place.cells.iter().filter_map(|&(x, z)| at(x, z)) {
                let lake = get_bit(&lakes, cell.1 * width + cell.0);
                if !lake && heights[cell.1][cell.0] <= level + MAX_CUT {
                    let lowest = to.entry(cell).or_insert(level);
                    *lowest = lowest.min(level);
                }
            }
        }
    }
    for ((gx, gz), level) in to {
        heights[gz][gx] = heights[gz][gx].min(level);
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::land_cover::LC_GRASSLAND;
    use crate::osm_parser::{ProcessedNode, ProcessedWay};
    use std::sync::Arc;

    pub(crate) fn grass(n: usize) -> LandCoverData {
        LandCoverData {
            grid: vec![vec![LC_GRASSLAND; n]; n],
            water_distance: vec![vec![0; n]; n],
            water_blend_cache: once_cell::sync::OnceCell::new(),
            beach_tiles: once_cell::sync::OnceCell::new(),
            inland_water: Default::default(),
            width: n,
            height: n,
            cells_per_meter: 1.0,
        }
    }

    #[test]
    fn a_stream_falls_downstream_only_and_is_level_across() {
        let n = 100usize;
        // Falls from 12 at x = 0 to 2 at x = 99, with bumps along it and across it.
        let ground = |x: usize, z: usize| {
            12.0 - x as f32 * 0.1
                + if (x / 7).is_multiple_of(2) { 0.9 } else { 0.0 }
                + (z % 3) as f32 * 0.6
        };
        let mut heights: Vec<Vec<f32>> = (0..n)
            .map(|z| (0..n).map(|x| ground(x, z)).collect())
            .collect();
        let before = heights.clone();
        let cover = grass(n);
        let node = |(x, z): (i32, i32)| ProcessedNode {
            id: (x * 1000 + z) as u64,
            tags: Default::default(),
            x,
            z,
        };
        let stream = ProcessedElement::Way(ProcessedWay {
            id: 1,
            nodes: [(0, 50), (99, 50)].map(node).to_vec(),
            tags: [("waterway".to_string(), "stream".to_string())]
                .into_iter()
                .collect(),
        });
        let area = XZBBox::rect_from_min_max(0, 0, n as i32 - 1, n as i32 - 1).unwrap();
        level_streams(
            &cover,
            &mut heights,
            (n, n),
            &[stream],
            &area,
            ChannelShape::default(),
        );
        let line: Vec<f32> = heights[50].clone();
        assert!(line.windows(2).all(|w| w[1] <= w[0]), "{line:?}");
        assert!(line.windows(2).all(|w| w[0] - w[1] <= 1.0), "{line:?}");
        for x in 0..n {
            assert_eq!(heights[49][x], heights[50][x], "{x}");
            let bank = before[45][x].min(before[55][x]).round();
            assert!(
                heights[50][x] <= bank && heights[50][x] >= bank - 3.0,
                "to the brim"
            );
            assert_eq!(heights[40][x], before[40][x], "the land beside it stays");
        }
    }

    #[test]
    fn a_ring_moat_on_uneven_ground_is_one_water_and_its_island_stays() {
        let n = 160usize;
        // Ground with bumps three high, and an island ten over it.
        let ground = |x: usize, z: usize| {
            let island = (60..100).contains(&x) && (60..100).contains(&z);
            20.0 + ((x / 9 + z / 7) % 4) as f32 + if island { 10.0 } else { 0.0 }
        };
        let mut heights: Vec<Vec<f32>> = (0..n)
            .map(|z| (0..n).map(|x| ground(x, z)).collect())
            .collect();
        let ring = |id: u64, a: i32, b: i32| ProcessedWay {
            id,
            nodes: [(a, a), (b, a), (b, b), (a, b), (a, a)]
                .iter()
                .enumerate()
                .map(|(k, &(x, z))| ProcessedNode {
                    id: id * 10 + k as u64 % 4,
                    tags: Default::default(),
                    x,
                    z,
                })
                .collect(),
            tags: Default::default(),
        };
        let member = |way, role| crate::osm_parser::ProcessedMember {
            way: Arc::new(way),
            role,
        };
        let moat = ProcessedElement::Relation(crate::osm_parser::ProcessedRelation {
            id: 9,
            tags: [("natural".to_string(), "water".to_string())]
                .into_iter()
                .collect(),
            members: vec![
                member(
                    ring(1, 40, 120),
                    crate::osm_parser::ProcessedMemberRole::Outer,
                ),
                member(
                    ring(2, 55, 105),
                    crate::osm_parser::ProcessedMemberRole::Inner,
                ),
            ],
        });
        let area = XZBBox::rect_from_min_max(0, 0, n as i32 - 1, n as i32 - 1).unwrap();
        level_lakes(&mut heights, (n, n), &[moat], &area);
        for i in 42..=118 {
            for (x, z) in [(i, 47), (i, 112), (47, i), (112, i)] {
                assert_eq!(heights[z][x], 20.0, "{x} {z}");
            }
        }
        for (x, z) in [(80, 80), (30, 80), (130, 20)] {
            assert_eq!(heights[z][x], ground(x, z), "land stays");
        }
    }

    #[test]
    fn a_stream_stands_to_the_brim_and_stops_at_still_water() {
        let place = |ground: f32, bank: f32, still: bool| Place {
            ground,
            bank,
            still,
            cells: Vec::new(),
        };
        let mut places: Vec<Place> = (0..60).map(|_| place(5.0, 5.0, false)).collect();
        places.push(place(5.0, 5.0, true));
        let level = levels(&places);
        assert_eq!(
            (level[0], level[59], level[60]),
            (Some(5.0), Some(5.0), None)
        );
        // A bank a block lower takes the water down with it, a slope no farther than a block.
        assert_eq!(levels(&[place(5.0, 4.0, false)]), [Some(4.0)]);
        assert_eq!(levels(&[place(5.0, 1.0, false)]), [Some(4.0)]);
    }

    #[test]
    fn a_rivers_edge_takes_the_level_of_its_middle() {
        let mut cover = grass(64);
        for (z, row) in cover.grid.iter_mut().enumerate() {
            row.fill(if (10..40).contains(&z) { LC_WATER } else { 30 });
        }
        cover.water_distance = crate::land_cover::compute_water_distance(&cover.grid, 64, 64);
        let mut heights = vec![vec![9.0; 64]; 64];
        for row in &mut heights[10..40] {
            row.fill(5.0);
        }
        for row in &mut heights[10..14] {
            row[..36].fill(7.0);
        }
        // A bridge's hill in the middle, and a fall of the whole river further down.
        for row in &mut heights[20..30] {
            row[10..18].fill(14.0);
        }
        for row in &mut heights[10..40] {
            row[..=0].fill(5.0);
            row[44..].iter_mut().for_each(|h| *h -= 4.0);
        }
        level_rivers(&cover, &mut heights);
        assert!(
            (10..40).all(|z| heights[z][43] == 5.0 && heights[z][44] == 1.0),
            "the fall"
        );
        assert!((10..40).all(|z| heights[z][14] == 5.0), "no hill");
        assert!((10..40).all(|z| heights[z][30] == 5.0), "one level across");
        assert_eq!(
            (heights[9][30], heights[40][30]),
            (9.0, 9.0),
            "the banks stay"
        );
    }
}
