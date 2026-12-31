//! A river's middle line inside the river's own mapped area (`--regional-style on`).
//!
//! The area says where the banks are. The line is drawn as wide as its `width` tag, and where it
//! does not run right in the middle that reaches past the bank: water behind the quay wall. So
//! where a mapped area holds the line, the line is left out and the area alone draws the river.

use super::osm_land_override::{get_bit, mapped_water_areas, GridMap};
use crate::bresenham::bresenham_line;
use crate::coordinate_system::cartesian::XZBBox;
use crate::element_processing::waterways::{is_channel_waterway, is_underground_waterway};
use crate::osm_parser::{ProcessedElement, ProcessedNode, ProcessedWay};

/// Tag of a left out line that holds its `waterway` value.
pub(crate) const MARK: &str = "arnis:channel";
/// And its name, under a tag of its own so that nothing writes it on a sign.
pub(crate) const NAME: &str = "arnis:channel_name";
/// Blocks a line still runs on inside an area, so that no gap opens between the two.
const OVERLAP: usize = 3;

pub(super) fn is_channel(way: &ProcessedWay) -> bool {
    way.tags
        .get("waterway")
        .is_some_and(|kind| is_channel_waterway(kind))
        && !is_underground_waterway(&way.tags)
}

pub fn leave_out_lines_in_areas(elements: &mut Vec<ProcessedElement>, xzbbox: &XZBBox) {
    if !(elements.iter()).any(|e| matches!(e, ProcessedElement::Way(w) if is_channel(w))) {
        return;
    }
    let map = GridMap {
        min_x: xzbbox.min_x(),
        min_z: xzbbox.min_z(),
        sx: 1.0,
        sz: 1.0,
        width: (xzbbox.max_x() - xzbbox.min_x() + 1) as usize,
        height: (xzbbox.max_z() - xzbbox.min_z() + 1) as usize,
        ox: 0.0,
        oz: 0.0,
    };
    let areas = mapped_water_areas(elements, &map, xzbbox);
    if areas.iter().all(|&w| w == 0) {
        return;
    }
    let inside = |x: i32, z: i32| {
        let (gx, gz) = (i64::from(x - map.min_x), i64::from(z - map.min_z));
        let within = gx >= 0 && gz >= 0 && gx < map.width as i64 && gz < map.height as i64;
        within && get_bit(&areas, gz as usize * map.width + gx as usize)
    };
    leave_out_lines(elements, inside);
}

/// Leaves the stretches of the drawn channels that lie `inside` out of `elements`.
pub(super) fn leave_out_lines(
    elements: &mut Vec<ProcessedElement>,
    inside: impl Fn(i32, i32) -> bool,
) {
    let mut out = Vec::with_capacity(elements.len());
    for element in elements.drain(..) {
        match element {
            ProcessedElement::Way(way) if is_channel(&way) => {
                let line = way.clone();
                let left = outside(way, &inside);
                if left.len() != 1 || left[0].nodes.len() != line.nodes.len() {
                    out.push(ProcessedElement::Way(marked(line)));
                }
                out.extend(left.into_iter().map(ProcessedElement::Way));
            }
            other => out.push(other),
        }
    }
    *elements = out;
}

/// What a line left out leaves behind for `water_depth::edges`: its kind as `MARK` and what the
/// map says of its bed and locks. Nothing is drawn for it.
fn marked(mut way: ProcessedWay) -> ProcessedWay {
    let kind = way.tags.remove("waterway").unwrap_or_default();
    let name = way.tags.remove("name");
    way.tags.retain(|k, _| {
        matches!(
            k.as_str(),
            "lock" | "boat" | "lining" | "surface" | "material" | "intermittent"
        )
    });
    way.tags.insert(MARK.to_string(), kind);
    if let Some(name) = name {
        way.tags.insert(NAME.to_string(), name);
    }
    way
}

/// The stretches of `way` outside the areas, each with a few blocks inside at its cut ends.
/// The way itself where no area holds any of it.
fn outside(way: ProcessedWay, inside: impl Fn(i32, i32) -> bool) -> Vec<ProcessedWay> {
    // Every cell of the line, with the node it is, if it is one.
    let mut cells: Vec<(i32, i32, Option<&ProcessedNode>)> = Vec::new();
    for pair in way.nodes.windows(2) {
        cells.pop();
        let line = bresenham_line(pair[0].x, 0, pair[0].z, pair[1].x, 0, pair[1].z);
        let last = line.len().saturating_sub(1);
        cells.extend(line.iter().enumerate().map(|(i, &(x, _, z))| {
            let node = match i {
                0 => Some(&pair[0]),
                i if i == last => Some(&pair[1]),
                _ => None,
            };
            (x, z, node)
        }));
    }
    let mut kept = vec![false; cells.len()];
    let mut all = true;
    for (i, &(x, z, _)) in cells.iter().enumerate() {
        if inside(x, z) {
            all = false;
        } else {
            let to = (i + OVERLAP + 1).min(cells.len());
            kept[i.saturating_sub(OVERLAP)..to].fill(true);
        }
    }
    if all {
        return vec![way];
    }
    let mut out = Vec::new();
    let mut start = 0;
    while start < cells.len() {
        if !kept[start] {
            start += 1;
            continue;
        }
        let end = (start..cells.len())
            .find(|&i| !kept[i])
            .unwrap_or(cells.len());
        let nodes: Vec<ProcessedNode> = (start..end)
            .filter_map(|i| {
                let (x, z, node) = cells[i];
                match node {
                    Some(node) => Some(node.clone()),
                    // A cut end: an id no other node has, so nothing takes the ends for one.
                    None if i == start || i + 1 == end => Some(ProcessedNode {
                        id: 1 << 63 | way.id << 20 | (i as u64 & 0xF_FFFF),
                        tags: Default::default(),
                        x,
                        z,
                    }),
                    None => None,
                }
            })
            .collect();
        if nodes.len() >= 2 {
            out.push(ProcessedWay {
                id: way.id,
                nodes,
                tags: way.tags.clone(),
            });
        }
        start = end;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn way(id: u64, tags: &[(&str, &str)], points: &[(i32, i32)]) -> ProcessedElement {
        ProcessedElement::Way(ProcessedWay {
            id,
            nodes: points
                .iter()
                .map(|&(x, z)| ProcessedNode {
                    id: (x * 1000 + z) as u64,
                    tags: Default::default(),
                    x,
                    z,
                })
                .collect(),
            tags: tags
                .iter()
                .map(|&(k, v)| (k.to_string(), v.to_string()))
                .collect::<HashMap<_, _>>(),
        })
    }

    #[test]
    fn a_river_line_is_left_to_the_area_that_holds_it() {
        let area = XZBBox::rect_from_xz_lengths(200.0, 100.0).unwrap();
        let river = way(
            1,
            &[("waterway", "river"), ("width", "20")],
            &[(0, 45), (80, 45), (200, 45)],
        );
        let bank = [(50, 40), (150, 40), (150, 60), (50, 60), (50, 40)];
        let mapped = way(2, &[("natural", "water")], &bank);
        let culvert = way(
            3,
            &[("waterway", "stream"), ("tunnel", "culvert")],
            &[(60, 50), (90, 50)],
        );
        let brook = way(4, &[("waterway", "stream")], &[(10, 10), (30, 20)]);
        let mut elements = vec![river, mapped, culvert, brook];
        leave_out_lines_in_areas(&mut elements, &area);
        let lines: Vec<Vec<(i32, i32)>> = elements
            .iter()
            .filter_map(|e| match e {
                ProcessedElement::Way(w) if w.id == 1 && is_channel(w) => {
                    Some(w.nodes.iter().map(|n| (n.x, n.z)).collect())
                }
                _ => None,
            })
            .collect();
        assert_eq!(lines, [vec![(0, 45), (52, 45)], vec![(148, 45), (200, 45)]]);
        let left = |e: &ProcessedElement| e.tags().get(MARK).is_some_and(|v| v == "river");
        assert_eq!(
            elements.iter().filter(|e| left(e)).count(),
            1,
            "its kind stays known"
        );
        let points = |id: u64| {
            elements.iter().find_map(|e| match e {
                ProcessedElement::Way(w) if w.id == id => Some(w.nodes.len()),
                _ => None,
            })
        };
        assert_eq!([2, 3, 4].map(points), [Some(5), Some(2), Some(2)]);
    }
}
