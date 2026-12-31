//! Town canals the map draws as a line alone, with the water itself part of a coast or a river
//! left out of the map data: the water goes from the houses on one side to the quay of the other.

use super::super::quays::whole;
use super::BigWaterField;
use crate::bresenham::bresenham_line;
use crate::coordinate_system::cartesian::{XZBBox, XZPoint};
use crate::element_processing::bridges::is_bridge_way;
use crate::element_processing::waterways::is_channel;
use crate::ground::Ground;
use crate::land_cover::osm_land_override::{
    fill_rings, get_bit, is_building, is_ring_closed, land_line_half_width, over_water_half_width,
    relation_rings, stamp_line,
};
use crate::osm_parser::{ProcessedElement, ProcessedWay};

/// How far from its line a canal's side is looked for, in blocks.
const LOOK: i32 = 26;
/// Blocks a street keeps for its pavement and the quay.
const QUAY: i32 = 3;
/// Cells along the line either way whose widths a cell takes the middle of.
const ALONG: usize = 8;

/// What stands on the ground: nothing, a street or square, or a house.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Free,
    Street,
    House,
}

/// A canal boats go on, or the tide, that the map gives no width.
fn wide_canal(element: &ProcessedElement) -> Option<&ProcessedWay> {
    let ProcessedElement::Way(way) = element else {
        return None;
    };
    let yes = |k: &str| {
        way.tags
            .get(k)
            .is_some_and(|v| v == "yes" || v == "designated")
    };
    let wide = ["tidal", "boat", "motorboat", "ship"].into_iter().any(yes);
    (wide
        && is_channel(way)
        && way.tags.get("waterway").is_some_and(|w| w == "canal")
        && !way.tags.contains_key("width"))
    .then_some(way)
}

/// Turns the free ground beside such canals into water, level with the canal.
pub(super) fn widen(
    ground: &mut Ground,
    field: &BigWaterField,
    elements: &[ProcessedElement],
    area: &XZBBox,
    scale: f64,
) -> bool {
    let canals: Vec<&ProcessedWay> = elements.iter().filter_map(|e| wide_canal(e)).collect();
    if canals.is_empty() {
        return false;
    }
    let map = whole(area);
    let words = (map.width * map.height).div_ceil(64);
    let [mut houses, mut streets] = std::array::from_fn(|_| vec![0u64; words]);
    for element in elements {
        match element {
            ProcessedElement::Way(way) if is_building(&way.tags) => {
                let ring = is_ring_closed(&way.nodes)
                    .then(|| crate::clipping::clip_water_ring_to_bbox(&way.nodes, area))
                    .flatten();
                fill_rings(&mut houses, &ring.into_iter().collect::<Vec<_>>(), &map);
            }
            ProcessedElement::Relation(rel) if is_building(&rel.tags) => {
                fill_rings(&mut houses, &relation_rings(rel, area), &map);
            }
            ProcessedElement::Way(way)
                if over_water_half_width(way, scale).is_none() && !is_bridge_way(way) =>
            {
                if let Some(half) = land_line_half_width(way, scale) {
                    stamp_line(&mut streets, &way.nodes, half, &map, area);
                }
            }
            _ => {}
        }
    }
    let at = |x: i32, z: i32| {
        let (i, j) = (x - area.min_x(), z - area.min_z());
        if i < 0 || j < 0 || i as usize >= map.width || j as usize >= map.height {
            return Side::Free;
        }
        let i = j as usize * map.width + i as usize;
        if get_bit(&houses, i) {
            Side::House
        } else if get_bit(&streets, i) {
            Side::Street
        } else {
            Side::Free
        }
    };
    let mut water: Vec<(i32, i32, i32)> = Vec::new();
    for way in canals {
        // Every cell of the line with the free blocks to either side, None without an end.
        #[allow(clippy::type_complexity)]
        let mut line: Vec<((i32, i32), (f64, f64), Option<(i32, i32)>)> = Vec::new();
        for pair in way.nodes.windows(2) {
            let (dx, dz) = (
                f64::from(pair[1].x - pair[0].x),
                f64::from(pair[1].z - pair[0].z),
            );
            let length = dx.hypot(dz);
            if length < 1.0 {
                continue;
            }
            let n = (-dz / length, dx / length);
            for (x, _, z) in bresenham_line(pair[0].x, 0, pair[0].z, pair[1].x, 0, pair[1].z) {
                let side = |s: f64| {
                    (1..=LOOK).find_map(|t| {
                        let t_ = f64::from(t) * s;
                        let p = (x + (n.0 * t_).round() as i32, z + (n.1 * t_).round() as i32);
                        match at(p.0, p.1) {
                            Side::Free => None,
                            Side::Street => Some(((t - 1 - QUAY).max(0), false)),
                            Side::House => Some((t - 1, true)),
                        }
                    })
                };
                let free = match (side(-1.0), side(1.0)) {
                    (Some(a), Some(b)) if a.1 || b.1 => Some((a.0, b.0)),
                    _ => None,
                };
                line.push(((x, z), n, free));
            }
        }
        for i in 0..line.len() {
            let ((x, z), n, _) = line[i];
            if !(area.min_x()..=area.max_x()).contains(&x)
                || !(area.min_z()..=area.max_z()).contains(&z)
            {
                continue;
            }
            let near = &line[i.saturating_sub(ALONG)..(i + ALONG + 1).min(line.len())];
            let (mut a, mut b): (Vec<i32>, Vec<i32>) = near.iter().filter_map(|c| c.2).unzip();
            if a.len() * 2 <= near.len() {
                continue;
            }
            a.sort_unstable();
            b.sort_unstable();
            let (a, b) = (a[a.len() / 2], b[b.len() / 2]);
            let level = ground.water_level(XZPoint::new(x - area.min_x(), z - area.min_z()));
            for half in -2 * a..=2 * b {
                let t = f64::from(half) / 2.0;
                let p = (f64::from(x) + n.0 * t, f64::from(z) + n.1 * t);
                for (px, pz) in [(p.0.floor(), p.1.floor()), (p.0.ceil(), p.1.ceil())] {
                    let (px, pz) = (px as i32, pz as i32);
                    if at(px, pz) == Side::Free && field.dist_at(px, pz) == 0 {
                        water.push((px, pz, level));
                    }
                }
            }
        }
    }
    ground.flood(
        water
            .iter()
            .map(|&(x, z, y)| (x - area.min_x(), z - area.min_z(), y)),
    );
    !water.is_empty()
}
