//! Even shores for built edges: the steps of the map's corners and of the land cover's pixels are
//! rounded before a wall is built on them, by a block at most.

use super::super::quays::{is_laid, whole};
use super::{BigWaterField, Edges, Kind};
use crate::coordinate_system::cartesian::{XZBBox, XZPoint};
use crate::element_processing::bridges::is_bridge_way;
use crate::ground::Ground;
use crate::land_cover::osm_land_override::{
    fill_rings, get_bit, is_building, is_ring_closed, land_line_half_width, over_water_half_width,
    relation_rings, stamp_line,
};
use crate::osm_parser::ProcessedElement;

/// Radius of the disc whose larger part, land or water, a cell of the shore takes.
const DISC: i32 = 3;
/// The least way to the shore, in DT units, there has to be near by: a narrow water keeps its
/// own shape.
const LEAST: u8 = 12;

/// Houses, and streets and paths that are no bridge: no water comes here.
pub(super) fn hard(elements: &[ProcessedElement], area: &XZBBox, scale: f64) -> Vec<u64> {
    let map = whole(area);
    let mut bits = vec![0u64; (map.width * map.height).div_ceil(64)];
    for element in elements {
        match element {
            ProcessedElement::Way(way) if is_building(&way.tags) => {
                let ring = is_ring_closed(&way.nodes)
                    .then(|| crate::clipping::clip_water_ring_to_bbox(&way.nodes, area))
                    .flatten();
                fill_rings(&mut bits, &ring.into_iter().collect::<Vec<_>>(), &map);
            }
            ProcessedElement::Relation(rel) if is_building(&rel.tags) => {
                fill_rings(&mut bits, &relation_rings(rel, area), &map);
            }
            ProcessedElement::Way(way)
                if way.tags.contains_key("highway")
                    && is_laid(&way.tags)
                    && over_water_half_width(way, scale).is_none()
                    && !is_bridge_way(way) =>
            {
                if let Some(half) = land_line_half_width(way, scale) {
                    stamp_line(&mut bits, &way.nodes, half, &map, area);
                }
            }
            _ => {}
        }
    }
    bits
}

/// Rounds the shore of every water with a built edge in `plan`, but for the cells `keep` holds.
/// True where that moved any.
pub(super) fn round(
    ground: &mut Ground,
    field: &BigWaterField,
    plan: &Edges,
    hard: &[u64],
    area: &XZBBox,
    keep: impl Fn(usize) -> bool,
) -> bool {
    let (w, h) = {
        let map = whole(area);
        (map.width as i32, map.height as i32)
    };
    let (x0, z0) = (area.min_x(), area.min_z());
    let index = |x: i32, z: i32| (z * w + x) as usize;
    let mut wet: Vec<bool> = (0..w * h)
        .map(|i| field.dist_at(x0 + i % w, z0 + i / w) > 0)
        .collect();
    let first = wet.clone();
    let disc: Vec<(i32, i32)> = (-DISC..=DISC)
        .flat_map(|b| (-DISC..=DISC).map(move |a| (a, b)))
        .filter(|(a, b)| a * a + b * b <= DISC * DISC + 1)
        .collect();
    // The cells at the shore of a built edge, land and water.
    let built = |k: u8| {
        !matches!(
            Kind::of(k),
            Kind::Natural | Kind::Lawn | Kind::Lock | Kind::Brook | Kind::Ditch
        )
    };
    let shore: Vec<(i32, i32)> = (DISC..h - DISC)
        .flat_map(|z| (DISC..w - DISC).map(move |x| (x, z)))
        .filter(|&(x, z)| {
            let at = |a: i32, b: i32| first[index(x + a, z + b)];
            let edge = super::RING.iter().any(|&(a, b)| at(a, b) != at(0, 0));
            let own = || {
                let kind = |a: i32, b: i32| plan.at(x0 + x + a, z0 + z + b).kind;
                built(kind(0, 0)) || super::RING.iter().any(|&(a, b)| built(kind(a, b)))
            };
            let deep = || {
                disc.iter()
                    .any(|&(a, b)| field.dist_at(x0 + x + a * 2, z0 + z + b * 2) >= LEAST)
            };
            edge && !keep(index(x, z)) && own() && deep()
        })
        .collect();
    for _ in 0..2 {
        let next: Vec<(usize, bool)> = shore
            .iter()
            .map(|&(x, z)| {
                let n = disc
                    .iter()
                    .filter(|&&(a, b)| wet[index(x + a, z + b)])
                    .count();
                let i = index(x, z);
                (i, n * 2 > disc.len() && (first[i] || !get_bit(hard, i)))
            })
            .collect();
        next.iter().for_each(|&(i, on)| wet[i] = on);
    }
    let level = |x: i32, z: i32| {
        super::RING
            .iter()
            .filter(|&&(a, b)| first[index(x + a, z + b)])
            .map(|&(a, b)| ground.water_level(XZPoint::new(x + a, z + b)))
            .min()
    };
    let more: Vec<(i32, i32, i32)> = shore
        .iter()
        .filter(|&&(x, z)| wet[index(x, z)] && !first[index(x, z)])
        .filter_map(|&(x, z)| Some((x, z, level(x, z)?)))
        .collect();
    let less: Vec<(i32, i32)> = shore
        .iter()
        .copied()
        .filter(|&(x, z)| !wet[index(x, z)] && first[index(x, z)])
        .collect();
    if more.is_empty() && less.is_empty() {
        return false;
    }
    ground.dry(less.into_iter());
    ground.flood(more.into_iter());
    true
}
