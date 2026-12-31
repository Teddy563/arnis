//! Where a river's surface goes down by one block (`--regional-style on`). The heights of still
//! water differ by centimetres, and rounding draws that as a wavy line right across it, at every
//! place that is not there in reality. In the game such a step holds still only where its edge
//! is straight (see `world_editor::settle`), so inside each chunk of the world the water of one
//! body gets one level, and the step runs along the chunks' borders. Bigger drops, and steps the
//! map knows as weirs, dams or falls, stay where they are.

use super::{LandCoverData, LC_WATER};
use crate::bresenham::bresenham_line;
use crate::coordinate_system::cartesian::XZBBox;
use crate::osm_parser::ProcessedElement;
use fnv::FnvHashSet;

const CHUNK: i32 = 16;
/// Fewer than one in this many cells lower than the rest are a dent, and are filled.
const DENT: usize = 4;
/// Longest side of a shelf, in blocks: every job that builds a part of one sees it whole.
const SHELF: i32 = 80;

/// Water of the land cover, and that of the map where the land cover sees the boats, trees and
/// bridges of a town on it.
fn is_wet(land_cover: &LandCoverData, x: usize, z: usize) -> bool {
    land_cover.grid[z][x] == LC_WATER || land_cover.inland_water.mapped(x, z)
}

fn is_drop(tags: &std::collections::HashMap<String, String>) -> bool {
    tags.get("waterway").is_some_and(|w| {
        matches!(
            w.as_str(),
            "weir" | "dam" | "waterfall" | "lock_gate" | "rapids"
        )
    }) || tags
        .get("man_made")
        .is_some_and(|m| m == "dam" || m == "weir")
        || tags.contains_key("lock")
}

/// Chunks a mapped drop lies in.
fn drops(elements: &[ProcessedElement]) -> FnvHashSet<(i32, i32)> {
    let mut chunks = FnvHashSet::default();
    let mut add = |x: i32, z: i32| chunks.insert((x.div_euclid(CHUNK), z.div_euclid(CHUNK)));
    for element in elements.iter().filter(|e| is_drop(e.tags())) {
        match element {
            ProcessedElement::Node(n) => {
                add(n.x, n.z);
            }
            ProcessedElement::Way(way) => {
                for w in way.nodes.windows(2) {
                    for (x, _, z) in bresenham_line(w[0].x, 0, w[0].z, w[1].x, 0, w[1].z) {
                        add(x, z);
                    }
                }
            }
            ProcessedElement::Relation(_) => {}
        }
    }
    chunks
}

/// Gives each body of water one level inside every chunk it is stepped by one block in.
pub fn square_steps(
    land_cover: &LandCoverData,
    heights: &mut [Vec<f32>],
    elements: &[ProcessedElement],
    xzbbox: &XZBBox,
) {
    let (width, height) = (land_cover.width as i32, land_cover.height as i32);
    let cell = |x: i32, z: i32| {
        (x >= 0 && z >= 0 && x < width && z < height).then_some((x as usize, z as usize))
    };
    let mapped = drops(elements);
    let (min_x, min_z) = (xzbbox.min_x(), xzbbox.min_z());
    lower_shelves(land_cover, heights, |x, z| {
        mapped.contains(&(
            (x as i32 + min_x).div_euclid(CHUNK),
            (z as i32 + min_z).div_euclid(CHUNK),
        ))
    });
    for cz in min_z.div_euclid(CHUNK)..=(min_z + height - 1).div_euclid(CHUNK) {
        for cx in min_x.div_euclid(CHUNK)..=(min_x + width - 1).div_euclid(CHUNK) {
            if mapped.contains(&(cx, cz)) {
                continue;
            }
            let (x0, z0) = (cx * CHUNK - min_x, cz * CHUNK - min_z);
            let wet = |i: usize| {
                cell(x0 + i as i32 % CHUNK, z0 + i as i32 / CHUNK)
                    .filter(|&(x, z)| is_wet(land_cover, x, z))
            };
            let mut seen = [false; (CHUNK * CHUNK) as usize];
            for start in 0..seen.len() {
                if seen[start] || wet(start).is_none() {
                    continue;
                }
                // One body of water inside the chunk.
                seen[start] = true;
                let mut body = vec![start];
                let mut next = 0;
                while next < body.len() {
                    let (x, z) = (body[next] % 16, body[next] / 16);
                    next += 1;
                    for (nx, nz) in [
                        (x.wrapping_sub(1), z),
                        (x + 1, z),
                        (x, z.wrapping_sub(1)),
                        (x, z + 1),
                    ] {
                        if nx < 16 && nz < 16 && !seen[nz * 16 + nx] && wet(nz * 16 + nx).is_some()
                        {
                            seen[nz * 16 + nx] = true;
                            body.push(nz * 16 + nx);
                        }
                    }
                }
                let body: Vec<(usize, usize)> = body.into_iter().filter_map(wet).collect();
                let level = |&(x, z): &(usize, usize)| heights[z][x].round();
                let low = body.iter().map(level).fold(f32::INFINITY, f32::min);
                let high = body.iter().map(level).fold(f32::NEG_INFINITY, f32::max);
                if high - low != 1.0 {
                    continue;
                }
                let dent: Vec<_> = body.iter().filter(|c| level(c) == low).collect();
                // Water raised must find its banks as high as itself.
                let held = |&&(x, z): &&(usize, usize)| {
                    [(-1, 0), (1, 0), (0, -1), (0, 1)].iter().all(|(dx, dz)| {
                        cell(x as i32 + dx, z as i32 + dz).is_some_and(|(x, z)| {
                            !is_wet(land_cover, x, z) && heights[z][x].round() >= high
                                || body.contains(&(x, z))
                        })
                    })
                };
                let fill = dent.len() * DENT < body.len() && dent.iter().all(held);
                let to = if fill { high } else { low };
                for (x, z) in body {
                    if heights[z][x].round() != to {
                        heights[z][x] = to;
                    }
                }
            }
        }
    }
}

/// Lowers every short reach that stands over all the water it touches and by one block over some
/// of it, as between two bridges the heights take for banks: nothing feeds it, and its ends would
/// close a canal.
fn lower_shelves(
    land_cover: &LandCoverData,
    heights: &mut [Vec<f32>],
    mapped: impl Fn(usize, usize) -> bool,
) {
    // One shelf may lie on another.
    for _ in 0..4 {
        if !lower_once(land_cover, heights, &mapped) {
            break;
        }
    }
}

/// One round of it; whether any was found.
#[allow(clippy::neg_cmp_op_on_partial_ord)]
fn lower_once(
    land_cover: &LandCoverData,
    heights: &mut [Vec<f32>],
    mapped: impl Fn(usize, usize) -> bool,
) -> bool {
    let mut found = false;
    let (width, height) = (land_cover.width, land_cover.height);
    let wet = |x: usize, z: usize| is_wet(land_cover, x, z);
    let mut seen = vec![false; width * height];
    for start in 0..width * height {
        let (x, z) = (start % width, start / width);
        if seen[start] || !wet(x, z) || !heights[z][x].is_finite() {
            continue;
        }
        seen[start] = true;
        let level = heights[z][x].round();
        let (mut body, mut next) = (vec![start], 0);
        let (mut lo, mut hi) = ((x, z), (x, z));
        let (mut lower, mut other) = (false, false);
        while next < body.len() {
            let (x, z) = (body[next] % width, body[next] / width);
            next += 1;
            lo = (lo.0.min(x), lo.1.min(z));
            hi = (hi.0.max(x), hi.1.max(z));
            other |= x == 0 || z == 0 || x + 1 == width || z + 1 == height || mapped(x, z);
            for (nx, nz) in [
                (x.wrapping_sub(1), z),
                (x + 1, z),
                (x, z.wrapping_sub(1)),
                (x, z + 1),
            ] {
                if nx >= width || nz >= height || !wet(nx, nz) {
                    continue;
                }
                let there = heights[nz][nx].round();
                if there == level {
                    let i = nz * width + nx;
                    if !seen[i] {
                        seen[i] = true;
                        body.push(i);
                    }
                } else {
                    lower |= there == level - 1.0;
                    other |= !(there < level);
                }
            }
        }
        let long = (hi.0 - lo.0).max(hi.1 - lo.1) as i32 >= SHELF;
        if lower && !other && !long {
            found = true;
            for i in body {
                heights[i / width][i % width] = level - 1.0;
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cover(n: usize, water: impl Fn(usize, usize) -> bool) -> LandCoverData {
        let grid = (0..n)
            .map(|z| {
                (0..n)
                    .map(|x| if water(x, z) { LC_WATER } else { 30 })
                    .collect()
            })
            .collect();
        LandCoverData {
            grid,
            water_distance: vec![vec![0; n]; n],
            water_blend_cache: Default::default(),
            beach_tiles: Default::default(),
            inland_water: Default::default(),
            width: n,
            height: n,
            cells_per_meter: 1.0,
        }
    }

    #[allow(clippy::needless_range_loop)]
    #[test]
    fn a_wavy_step_runs_along_the_chunks_and_jobs_agree() {
        // A river from west to east, down by centimetres along a slanted line.
        let river = |z: i32| (10..70).contains(&z);
        let ground = |x: i32, z: i32| {
            if river(z) {
                5.6 - (x + z / 2) as f32 * 0.002
            } else {
                9.0
            }
        };
        let run = |min: i32, n: usize| {
            let lc = cover(n, |_, z| river(z as i32 + min));
            let mut h: Vec<Vec<f32>> = (0..n as i32)
                .map(|z| (0..n as i32).map(|x| ground(x + min, z + min)).collect())
                .collect();
            let area = XZBBox::rect_from_min_max(min, min, min + n as i32 - 1, min + n as i32 - 1)
                .unwrap();
            square_steps(&lc, &mut h, &[], &area);
            h
        };
        let whole = run(0, 128);
        for z in 10..70usize {
            for x in 1..128 {
                if whole[z][x].round() != whole[z][x - 1].round() {
                    assert_eq!(x % 16, 0, "a step at {x} {z}");
                }
            }
        }
        assert!(whole[40][0].round() == 6.0 && whole[40][127].round() == 5.0);
        assert_eq!(whole[5][5], 9.0, "the land stays");
        let part = run(16, 96);
        for z in 16..112usize {
            for x in 16..112usize {
                assert_eq!(whole[z][x].round(), part[z - 16][x - 16].round(), "{x} {z}");
            }
        }
    }

    #[test]
    fn a_shelf_between_two_bridges_goes_and_a_long_reach_stays() {
        let mut lc = cover(160, |_, z| (20..40).contains(&z));
        // Boats from bank to bank, which the land cover takes for the town.
        let mut mapped = crate::land_cover::InlandWater::new(160, 160);
        for (x, z) in (60..75).flat_map(|x| (20..40).map(move |z| (x, z))) {
            lc.grid[z][x] = 50;
            mapped.set(x, z);
        }
        lc.inland_water.set_mapped(mapped);
        let area = XZBBox::rect_from_min_max(0, 0, 159, 159).unwrap();
        let run = |high: std::ops::Range<usize>, west: f32| {
            let mut h: Vec<Vec<f32>> = (0..160)
                .map(|_| {
                    (0..160)
                        .map(|x| {
                            if high.contains(&x) {
                                6.0
                            } else if x < 50 {
                                west
                            } else {
                                5.0
                            }
                        })
                        .collect()
                })
                .collect();
            square_steps(&lc, &mut h, &[], &area);
            h[30][80]
        };
        assert_eq!(run(50..110, 5.0), 5.0, "a shelf");
        assert_eq!(run(48..144, 5.0), 6.0, "longer than a job sees");
        assert_eq!(run(48..112, 7.0), 6.0, "a river on its way down");
        assert_eq!(run(48..112, 4.0), 5.0, "and never under all it touches");
    }

    #[test]
    fn a_mapped_weir_and_a_fall_stay() {
        let lc = cover(32, |_, z| z > 2);
        let area = XZBBox::rect_from_min_max(0, 0, 31, 31).unwrap();
        let before: Vec<Vec<f32>> = (0..32)
            .map(|_| {
                (0..32)
                    .map(|x| {
                        if x < 5 {
                            6.0
                        } else if x < 20 {
                            5.0
                        } else {
                            2.0
                        }
                    })
                    .collect()
            })
            .collect();
        let node = |x: i32, z: i32| crate::osm_parser::ProcessedNode {
            id: (x * 100 + z) as u64,
            tags: Default::default(),
            x,
            z,
        };
        let weir = ProcessedElement::Way(crate::osm_parser::ProcessedWay {
            id: 1,
            nodes: vec![node(5, 3), node(5, 31)],
            tags: [("waterway".to_string(), "weir".to_string())]
                .into_iter()
                .collect(),
        });
        let mut h = before.clone();
        square_steps(&lc, &mut h, &[weir], &area);
        assert_eq!(h, before);
        square_steps(&lc, &mut h, &[], &area);
        assert_eq!(h[10][2], 5.0, "without the map's weir it is no step");
        assert_eq!((h[10][19], h[10][20]), (5.0, 2.0), "the fall");
    }
}
