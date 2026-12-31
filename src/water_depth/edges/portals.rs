//! Where a river, a canal or a stream goes underground: the mouth of its culvert, with bars and
//! still water behind them, so one sees where the water comes from. From the map's culverts, and
//! where an open water just ends before a street or a house. Never under a bridge: there the way
//! is not underground.

use crate::block_definitions::*;
use crate::bresenham::bresenham_line;
use crate::coordinate_system::cartesian::XZBBox;
use crate::element_processing::structure_kit::with_props;
use crate::osm_parser::{ProcessedElement, ProcessedWay};
use crate::world_editor::{min_y, WorldEditor};
use fnv::{FnvHashMap, FnvHashSet};

/// How far from the end of the line the end of the water is looked for, in blocks.
const LOOK: usize = 24;
/// Columns of water behind the bars.
const DARK: i32 = 5;
/// The widest water a round pipe carries, and the most of a wide one a portal spans to a side.
const PIPE: i32 = 4;
const SPAN: i32 = 20;
/// An opening and the pier beside it.
const BAY: i32 = 7;
/// Blocks of water in a wide mouth, under the surface one.
const DEEP: i32 = 2;
/// Nothing is built this near the border of the data, where every line ends.
const BORDER: i32 = 6;

/// What a column of a mouth holds, from the lowest block up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Part {
    Stone,
    Water,
    /// Bars, in the water or over it; `along_x` is their run.
    Bars {
        along_x: bool,
        wet: bool,
    },
    Air,
}

/// Block columns by place: the height of each part.
pub(super) type Mouths = FnvHashMap<(i32, i32), Vec<(i32, Part)>>;

/// Finds the mouths and lays them out. `water` gives the level of open water, `ground` the height
/// of the land, `hard` whether a street or a house stands on a column.
pub(super) fn find(
    elements: &[ProcessedElement],
    area: &XZBBox,
    water: impl Fn(i32, i32) -> Option<i32>,
    ground: impl Fn(i32, i32) -> i32,
    hard: impl Fn(i32, i32) -> bool,
    house: impl Fn(i32, i32) -> bool,
) -> Mouths {
    let mut open: Vec<&ProcessedWay> = Vec::new();
    let mut under: Vec<&ProcessedWay> = Vec::new();
    for element in elements {
        let ProcessedElement::Way(way) = element else {
            continue;
        };
        let line = matches!(
            super::line_of(&way.tags),
            Some("river" | "canal" | "stream" | "drain" | "ditch")
        );
        if !line || way.nodes.len() < 2 {
            continue;
        }
        let covered = |k: &str| {
            way.tags
                .get(k)
                .is_some_and(|v| !matches!(v.as_str(), "no" | "0" | "false"))
        };
        if covered("tunnel") || covered("covered") {
            under.push(way);
        } else {
            open.push(way);
        }
    }
    let cells = |way: &ProcessedWay, from_end: bool| -> Vec<(i32, i32)> {
        let mut nodes: Vec<(i32, i32)> = way.nodes.iter().map(|n| (n.x, n.z)).collect();
        if from_end {
            nodes.reverse();
        }
        let mut out: Vec<(i32, i32)> = Vec::new();
        for p in nodes.windows(2) {
            for (x, _, z) in bresenham_line(p[0].0, 0, p[0].1, p[1].0, 0, p[1].1) {
                if out.last() != Some(&(x, z)) {
                    out.push((x, z));
                }
            }
            if out.len() > LOOK {
                break;
            }
        }
        out.truncate(LOOK + 1);
        out
    };
    let ends = |way: &ProcessedWay| {
        let at = |k: usize| (way.nodes[k].x, way.nodes[k].z);
        [(false, at(0)), (true, at(way.nodes.len() - 1))]
    };
    let inside = |(x, z): (i32, i32)| {
        x >= area.min_x() + BORDER
            && x <= area.max_x() - BORDER
            && z >= area.min_z() + BORDER
            && z <= area.max_z() - BORDER
    };

    // Every end with the way out of the open water, into the dark.
    let mut paths: Vec<Vec<(i32, i32)>> = Vec::new();
    let mut joined: FnvHashSet<(i32, i32)> = FnvHashSet::default();
    for way in &under {
        for (from_end, node) in ends(way) {
            joined.insert(node);
            let into = cells(way, from_end);
            for other in &open {
                for (other_end, at) in ends(other) {
                    if at == node && inside(node) {
                        let mut path = cells(other, other_end);
                        path.reverse();
                        path.extend(into.iter().skip(1));
                        paths.push(path);
                    }
                }
            }
        }
    }
    let mut nodes: FnvHashMap<(i32, i32), u32> = FnvHashMap::default();
    for way in open.iter().chain(&under) {
        for n in &way.nodes {
            *nodes.entry((n.x, n.z)).or_default() += 1;
        }
    }
    for way in &open {
        for (from_end, node) in ends(way) {
            if !inside(node) || nodes[&node] > 1 || joined.contains(&node) {
                continue;
            }
            // An end the map says nothing of: straight on, under what stands there.
            let mut path = cells(way, from_end);
            path.reverse();
            let Some(&back) = path.len().checked_sub(9).and_then(|k| path.get(k)) else {
                continue;
            };
            let d = (node.0 - back.0, node.1 - back.1);
            let on: Vec<(i32, i32)> = (1..=LOOK as i32)
                .map(|k| (node.0 + d.0 * k / 8, node.1 + d.1 * k / 8))
                .collect();
            if on.iter().take(12).filter(|&&(x, z)| hard(x, z)).count() >= 3 {
                path.extend(on);
                paths.push(path);
            }
        }
    }

    let mut out = Mouths::default();
    for path in paths {
        mouth(&path, &water, &ground, &house, &mut out);
    }
    out
}

/// The mouth where the water along `path` ends.
fn mouth(
    path: &[(i32, i32)],
    water: &impl Fn(i32, i32) -> Option<i32>,
    ground: &impl Fn(i32, i32) -> i32,
    house: &impl Fn(i32, i32) -> bool,
    out: &mut Mouths,
) {
    // The last water that has land for a while after it, not a bridge or a gap.
    let wet: Vec<bool> = path.iter().map(|&(x, z)| water(x, z).is_some()).collect();
    let Some(last) =
        (0..wet.len().saturating_sub(4)).find(|&k| wet[k] && wet[k + 1..].iter().all(|&w| !w))
    else {
        return;
    };
    let (mx, mz) = path[last];
    let ahead = path[(last + 8).min(path.len() - 1)];
    let (dx, dz) = (ahead.0 - mx, ahead.1 - mz);
    // Along the axis nearer to the way it goes; the rows lie across.
    let along_x = dx.abs() >= dz.abs();
    let step = if along_x {
        (dx.signum(), 0)
    } else {
        (0, dz.signum())
    };
    if step == (0, 0) {
        return;
    }
    let side = (step.1.abs(), step.0.abs());
    let y = water(mx, mz).expect("wet");
    let at = |row: i32, k: i32| {
        (
            mx + side.0 * row + step.0 * k,
            mz + side.1 * row + step.1 * k,
        )
    };
    // In each row the first dry column after the water, near that of the middle.
    let front = |row: i32| {
        (-6..=6).find(|&k| {
            let ((ax, az), (bx, bz)) = (at(row, k - 1), at(row, k));
            water(ax, az) == Some(y) && water(bx, bz).is_none()
        })
    };
    let Some(first) = front(0) else { return };
    let mut rows = vec![(0, first)];
    for way in [-1, 1] {
        let mut before = first;
        for row in 1..=SPAN {
            match front(row * way) {
                Some(k) if (k - before).abs() <= 3 => {
                    rows.push((row * way, k));
                    before = k;
                }
                _ => break,
            }
        }
    }
    rows.sort_unstable();
    let bars = |wet: bool| Part::Bars {
        along_x: !along_x,
        wet,
    };
    let width = rows.len() as i32;
    if width <= PIPE {
        // A pipe three blocks across that sticks out by one.
        let (row, k0) = rows[rows.len() / 2];
        // As far as the land over it is higher than the water.
        let covered = |k: &i32| {
            let (x, z) = at(row, *k);
            // One block of dark at most under a house, which may have a cellar.
            ground(x, z) > y && (*k == k0 || !house(x, z))
        };
        let end = (k0..k0 + DARK).take_while(covered).last();
        for k in k0 - 1..=end.map_or(k0 - 1, |k| k + 1) {
            for r in -1..=1 {
                let place = at(row + r, k);
                let middle = match () {
                    _ if r != 0 || end.is_none_or(|end| k > end) => Part::Stone,
                    _ if k < k0 => bars(true),
                    _ => Part::Water,
                };
                let mut column = vec![(y - 1, Part::Stone), (y, middle)];
                // Not through the surface of what lies over it.
                if k < k0 || ground(place.0, place.1) > y + 1 {
                    column.push((y + 1, Part::Stone));
                }
                out.entry(place).or_insert(column);
            }
        }
        return;
    }
    // A wide one: the rows but the outer ones, with a pier every bay.
    let (low, high) = (rows[0].0, rows[rows.len() - 1].0);
    let bays = ((high - low - 1) / BAY).max(1);
    let pier = |row: i32| (1..bays).any(|b| row == low + (high - low) * b / bays);
    let mut dark: FnvHashMap<(i32, i32), bool> = FnvHashMap::default();
    for &(row, k0) in &rows {
        if row == low || row == high || pier(row) {
            continue;
        }
        for k in k0..k0 + DARK {
            let (x, z) = at(row, k);
            if ground(x, z) <= y || k > k0 + 1 && house(x, z) {
                break;
            }
            dark.insert((x, z), k == k0);
        }
    }
    let mut walls: FnvHashSet<(i32, i32)> = FnvHashSet::default();
    for &(x, z) in dark.keys() {
        for (a, b) in super::RING {
            let next = (x + a, z + b);
            if !dark.contains_key(&next) && water(next.0, next.1).is_none() {
                walls.insert(next);
            }
        }
    }
    let floor = y - DEEP - 1;
    for (&(x, z), &front) in &dark {
        let top = ground(x, z);
        let mut column = vec![(floor, Part::Stone)];
        for h in floor + 1..=y {
            column.push((h, if front { bars(true) } else { Part::Water }));
        }
        // A block of air over the water where the street is high enough for it and a lintel.
        if top > y + 2 {
            column.push((y + 1, if front { bars(false) } else { Part::Air }));
            column.push((y + 2, Part::Stone));
        } else if top > y + 1 {
            column.push((y + 1, Part::Stone));
        }
        out.entry((x, z)).or_insert(column);
    }
    for (x, z) in walls {
        let top = ground(x, z);
        let column = (floor..=(y + 2).min(top - 1))
            .map(|h| (h, Part::Stone))
            .collect();
        out.entry((x, z)).or_insert(column);
    }
}

/// Builds the mouths in an area, of the block `stone` says.
pub(super) fn build(
    editor: &mut WorldEditor,
    mouths: &Mouths,
    stone: impl Fn(i32, i32) -> Block,
    (x0, x1, z0, z1): (i32, i32, i32, i32),
) {
    for (&(x, z), column) in mouths {
        if x < x0 || x > x1 || z < z0 || z > z1 {
            continue;
        }
        for &(y, part) in column.iter().filter(|c| c.0 > min_y()) {
            match part {
                Part::Stone => editor.set_block_absolute(stone(x, z), x, y, z, None, Some(&[])),
                Part::Water => editor.set_block_absolute(WATER, x, y, z, None, Some(&[])),
                Part::Air => editor.set_block_absolute(AIR, x, y, z, None, Some(&[])),
                Part::Bars { along_x, wet } => {
                    let (a, b) = if along_x {
                        ("east", "west")
                    } else {
                        ("north", "south")
                    };
                    let wet = if wet { "true" } else { "false" };
                    let bars =
                        with_props(IRON_BARS, &[(a, "true"), (b, "true"), ("waterlogged", wet)]);
                    editor.set_block_with_properties_absolute(bars, x, y, z, None, Some(&[]));
                }
            }
        }
    }
}
