//! The river under a bridge, taken from both sides as if the bridge were not there.
//!
//! The elevation and land cover data see the deck: under it the water mask has a gap, or the
//! ground stands at the deck's height. Where OSM maps water under a bridge way, or a built-up
//! strip under it has water on both sides, the cell is water at the level of that water.
use crate::coordinate_system::cartesian::XZBBox;
use crate::element_processing::bridges::is_bridge_way;
use crate::land_cover::bridge_repair::{bridge_block_range_world, join_inland};
use crate::land_cover::{compute_water_distance, LandCoverData, LC_BUILT_UP, LC_WATER};
use crate::osm_parser::ProcessedElement;
use rayon::prelude::*;

/// Blocks past the deck's edge that the data may still take for the bridge.
const MARGIN: i32 = 4;
/// Land a deck may leave in the data past the footprint before its water. More is a mole,
/// a quay or a road beside the river, and stays.
const SPILL: i32 = 3;
/// Water levels farther apart on the two sides are a dam or a weir, which stays.
const STEP: f32 = 3.0;

pub fn apply_bridge_water_passage(
    lc: &mut LandCoverData,
    heights: &mut [Vec<f32>],
    world_width: usize,
    world_height: usize,
    elements: &[ProcessedElement],
    xzbbox: &XZBBox,
    scale: f64,
) {
    let (width, height) = (lc.width, lc.height);
    if width < 2 || height < 2 || world_width < 2 || world_height < 2 {
        return;
    }
    if heights.len() < height || heights.iter().take(height).any(|r| r.len() < width) {
        return;
    }
    let sx = (width - 1) as f64 / (world_width - 1) as f64;
    let sz = (height - 1) as f64 / (world_height - 1) as f64;

    // Every footprint cell, with the unit direction across its bridge (upstream).
    #[allow(clippy::type_complexity)]
    let mut cells: Vec<((i32, i32), (f64, f64, f64))> = Vec::new();
    let mut footprint = vec![0u64; (width * height).div_ceil(64)];
    let bit = |z: i32, x: i32| {
        let i = z as usize * width + x as usize;
        (i / 64, 1u64 << (i % 64))
    };
    for element in elements {
        let ProcessedElement::Way(way) = element else {
            continue;
        };
        let carries = way.tags.contains_key("highway") || way.tags.contains_key("railway");
        let tunnel = way.tags.get("tunnel").is_some_and(|v| v != "no");
        if !carries || tunnel || !is_bridge_way(way) {
            continue;
        }
        let half = bridge_block_range_world(way, scale) + MARGIN;
        for pair in way.nodes.windows(2) {
            let at = |n: &crate::osm_parser::ProcessedNode| {
                (
                    f64::from(n.x - xzbbox.min_x()) * sx,
                    f64::from(n.z - xzbbox.min_z()) * sz,
                )
            };
            let ((ax, az), (bx, bz)) = (at(&pair[0]), at(&pair[1]));
            let len = (bx - ax).hypot(bz - az);
            if len < 0.5 {
                continue;
            }
            let (ux, uz) = ((bx - ax) / len, (bz - az) / len);
            let half_cells = f64::from(half) * sx.max(sz);
            let steps = (len * 2.0) as usize + 1;
            let across = (half_cells * 2.0).ceil() as i32;
            for i in 0..=steps {
                let t = len * i as f64 / steps as f64;
                for o in -across..=across {
                    let o = f64::from(o) * 0.5;
                    let x = (ax + ux * t - uz * o).round() as i32;
                    let z = (az + uz * t + ux * o).round() as i32;
                    if x >= 0 && z >= 0 && (x as usize) < width && (z as usize) < height {
                        let (word, bit) = bit(z, x);
                        if footprint[word] & bit == 0 {
                            footprint[word] |= bit;
                            cells.push(((z, x), (-uz, ux, half_cells)));
                        }
                    }
                }
            }
        }
    }
    if cells.is_empty() {
        return;
    }

    cells.par_sort_unstable_by_key(|c| c.0);
    let spill = (f64::from(SPILL) * sx.max(sz)).ceil() as i32;
    // Read from the untouched grid and heights, so no cell depends on the order.
    let water = |&((z, x), (nx, nz, half)): &((i32, i32), (f64, f64, f64))| {
        let side = |sign: f64| {
            let mut land = 0;
            for d in 1.. {
                let px = (f64::from(x) + sign * nx * f64::from(d)).round() as i32;
                let pz = (f64::from(z) + sign * nz * f64::from(d)).round() as i32;
                if px < 0 || pz < 0 || px as usize >= width || pz as usize >= height {
                    break;
                }
                let (word, bit) = bit(pz, px);
                if footprint[word] & bit != 0 {
                    // Another deck alongside; far inside its own, the data still sees deck.
                    if f64::from(d) > 4.0 * half + 8.0 {
                        break;
                    }
                } else if lc.grid[pz as usize][px as usize] == LC_WATER {
                    return Some(heights[pz as usize][px as usize]).filter(|h| h.is_finite());
                } else {
                    land += 1;
                    if land > spill {
                        break;
                    }
                }
            }
            None
        };
        let (x, z) = (x as usize, z as usize);
        let sides = (side(1.0), side(-1.0));
        let mapped = lc.inland_water.mapped(x, z);
        let level = match sides {
            (Some(a), Some(b)) if (a - b).abs() <= STEP => a.min(b),
            (Some(a), None) | (None, Some(a)) if mapped => a,
            _ => return None,
        };
        let joined = matches!(sides, (Some(_), Some(_))) && lc.grid[z][x] == LC_BUILT_UP;
        (mapped || joined || lc.grid[z][x] == LC_WATER).then_some((x, z, level))
    };
    let wet: Vec<(usize, usize, f32)> = cells.par_iter().filter_map(water).collect();

    let mut new_water = Vec::new();
    for (x, z, level) in wet {
        let h = &mut heights[z][x];
        // Never far up: a fall under a bridge keeps its drop.
        if h.is_finite() && *h > level - STEP {
            *h = level;
        }
        if lc.grid[z][x] != LC_WATER {
            lc.grid[z][x] = LC_WATER;
            new_water.push(z * width + x);
        }
    }
    if !new_water.is_empty() {
        eprintln!("Bridge passage: {} cells back to water", new_water.len());
        lc.water_distance = compute_water_distance(&lc.grid, width, height);
        lc.invalidate_water_blend_grid();
        join_inland(&mut lc.inland_water, new_water, width);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land_cover::InlandWater;
    use crate::osm_parser::{ProcessedNode, ProcessedWay};

    const SIDE: usize = 64;

    /// A river west to east (z 20..44) with the deck of a north to south bridge standing
    /// 8 blocks high across it, as the data sees it.
    fn crossed(bridge: bool) -> (LandCoverData, Vec<Vec<f32>>) {
        let deck = |x: usize| (29..36).contains(&x);
        let river = |z: usize| (20..44).contains(&z);
        let grid = (0..SIDE)
            .map(|z| {
                (0..SIDE)
                    .map(|x| match (river(z), deck(x)) {
                        (true, false) => LC_WATER,
                        (true, true) => LC_BUILT_UP,
                        _ => 10,
                    })
                    .collect()
            })
            .collect();
        let mut heights: Vec<Vec<f32>> = (0..SIDE)
            .map(|z| {
                (0..SIDE)
                    .map(|x| match (river(z), deck(x)) {
                        (true, false) => 10.0,
                        (true, true) => 18.0,
                        _ => 14.0,
                    })
                    .collect()
            })
            .collect();
        let mut lc = LandCoverData {
            grid,
            water_distance: vec![vec![0; SIDE]; SIDE],
            water_blend_cache: Default::default(),
            beach_tiles: Default::default(),
            inland_water: InlandWater::new(SIDE, SIDE),
            width: SIDE,
            height: SIDE,
            cells_per_meter: 1.0,
        };
        let node = |id, z| ProcessedNode {
            id,
            tags: Default::default(),
            x: 32,
            z,
        };
        let mut tags = std::collections::HashMap::new();
        tags.insert("highway".to_string(), "residential".to_string());
        if bridge {
            tags.insert("bridge".to_string(), "yes".to_string());
        }
        let way = ProcessedElement::Way(ProcessedWay {
            id: 1,
            nodes: vec![node(1, 16), node(2, 48)],
            tags,
        });
        let bbox = XZBBox::rect_from_min_max(0, 0, SIDE as i32 - 1, SIDE as i32 - 1).unwrap();
        apply_bridge_water_passage(&mut lc, &mut heights, SIDE, SIDE, &[way], &bbox, 1.0);
        (lc, heights)
    }

    #[test]
    fn the_river_runs_under_a_bridge_at_one_level() {
        let (lc, heights) = crossed(true);
        for z in 21..43 {
            assert_eq!(lc.grid[z][32], LC_WATER, "z {z}");
            assert_eq!(heights[z][32], 10.0, "z {z}");
        }
        // The banks the bridge lands on keep their land and height.
        assert_eq!((lc.grid[17][32], heights[17][32]), (10, 14.0));
    }

    #[test]
    fn a_viaduct_leaves_the_mole_it_stands_on() {
        for rise in [1.0f32, 2.0, 3.0, 5.0] {
            let mole = |x: usize| (20..45).contains(&x);
            let grid = (0..SIDE)
                .map(|_| {
                    (0..SIDE)
                        .map(|x| if mole(x) { LC_BUILT_UP } else { LC_WATER })
                        .collect()
                })
                .collect();
            let row: Vec<f32> = (0..SIDE)
                .map(|x| if mole(x) { 10.0 + rise } else { 10.0 })
                .collect();
            let mut heights = vec![row; SIDE];
            let mut lc = LandCoverData {
                grid,
                water_distance: vec![vec![0; SIDE]; SIDE],
                water_blend_cache: Default::default(),
                beach_tiles: Default::default(),
                inland_water: InlandWater::new(SIDE, SIDE),
                width: SIDE,
                height: SIDE,
                cells_per_meter: 1.0,
            };
            let node = |id, z| ProcessedNode {
                id,
                tags: Default::default(),
                x: 32,
                z,
            };
            let tags = [("highway", "primary"), ("bridge", "viaduct")];
            let way = ProcessedElement::Way(ProcessedWay {
                id: 1,
                nodes: vec![node(1, 0), node(2, 63)],
                tags: tags.map(|(k, v)| (k.to_string(), v.to_string())).into(),
            });
            let bbox = XZBBox::rect_from_min_max(0, 0, 63, 63).unwrap();
            apply_bridge_water_passage(&mut lc, &mut heights, SIDE, SIDE, &[way], &bbox, 1.0);
            let lost = (20..45).filter(|&x| lc.grid[32][x] == LC_WATER).count();
            assert_eq!(lost, 0, "rise {rise}");
        }
    }

    #[test]
    fn a_road_on_earth_keeps_the_river_out() {
        let (lc, heights) = crossed(false);
        assert_eq!((lc.grid[32][32], heights[32][32]), (LC_BUILT_UP, 18.0));
    }
}
