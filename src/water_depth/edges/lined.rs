//! The bed of a lined channel, laid from its river line outwards: all of the mapped width is
//! water, one level across, falling along the line alone. Bumps of the height data, a bridge's
//! deck among them, make no island in it.

use super::super::quays::whole;
use super::{flow_of, is_concrete, is_seasonal, line_of, BigWaterField, Flow, MARK};
use crate::bresenham::bresenham_line;
use crate::coordinate_system::cartesian::{XZBBox, XZPoint};
use crate::element_processing::bridges::is_bridge_way;
use crate::element_processing::waterways::{is_channel, is_channel_waterway};
use crate::ground::Ground;
use crate::land_cover::osm_land_override::{
    fill_rings, get_bit, is_ring_closed, land_line_half_width, over_water_half_width,
    relation_rings,
};
use crate::land_cover::{LC_BUILT_UP, LC_WATER};
use crate::osm_parser::ProcessedElement;
use fnv::FnvHashSet;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// Cells of the line either way whose middle level a cell takes, and how many upstream of it
/// hold it down. Both together stay inside the margin a job sees.
const EVEN: usize = 24;
const FALLS: usize = 24;
/// How far a fall is moved to a place nobody sees it.
const HIDE: usize = 44;
/// The farthest from its line a channel reaches, in blocks: a lake with a line through is none.
const REACH: i64 = 64;
/// Cells along the line to either side that tell which way it bends, and the least bend.
const BEND: usize = 18;
const LEAST_SAG: f64 = 1.5;
/// Cells either way whose mean a point of the smooth line is, and those a side's width takes
/// the middle of: the map's corners and ragged shores make no zigzag.
const SMOOTH: usize = 14;
const WIDE: usize = 8;
/// The most the even shore leaves the mapped one, in blocks.
const LEAVES: f32 = 1.5;

/// What the pass laid, a cell a block; `level` is `i32::MAX` where it laid nothing.
pub(crate) struct Lined {
    pub(super) level: Vec<i32>,
    /// On the inner side of a bend.
    pub(super) inner: Vec<bool>,
    /// Blocks from the smooth line, and from the smooth foot of the bank inwards.
    pub(super) off: Vec<f32>,
    pub(super) inside: Vec<f32>,
    pub(super) dams: FnvHashSet<(i32, i32)>,
}

/// How far from a dam the head of the channel below it is, in blocks.
const BY_DAM: i32 = 22;

impl Lined {
    /// The nearest cell of a dam this near.
    pub(super) fn by_dam(&self, (x, z): (i32, i32)) -> Option<(i32, i32)> {
        let far = |d: &(i32, i32)| (d.0 - x).pow(2) + (d.1 - z).pow(2);
        let nearest = self.dams.iter().copied().min_by_key(|d| (far(d), *d))?;
        (far(&nearest) <= BY_DAM * BY_DAM).then_some(nearest)
    }
}

/// Lays the lined channels with a mapped area; None where there are none.
pub(super) fn lay(
    ground: &mut Ground,
    field: &BigWaterField,
    elements: &[ProcessedElement],
    area: &XZBBox,
    here: (f64, f64),
    hard: &[u64],
    scale: f64,
) -> Option<Lined> {
    let map = whole(area);
    let (w, h) = (map.width, map.height);
    if ground.height_grid() != Some((w, h)) {
        return None;
    }
    let (x0, z0) = (area.min_x(), area.min_z());
    let index = |x: i32, z: i32| {
        let (i, j) = (x - x0, z - z0);
        (i >= 0 && j >= 0 && (i as usize) < w && (j as usize) < h)
            .then(|| j as usize * w + i as usize)
    };
    let seasonal = |e: &ProcessedElement| match e {
        ProcessedElement::Way(way) => is_seasonal(&way.tags),
        ProcessedElement::Relation(rel) => is_seasonal(&rel.tags),
        _ => false,
    };
    let dry = elements.iter().any(seasonal);
    let lines = lines(elements, here, dry);
    if lines.is_empty() {
        return None;
    }

    // The mapped areas a lined river runs through, or that say so themselves. A bed that is only
    // dry for months counts where the river has a town round it, see `in_town`.
    let mut bed = vec![0u64; (w * h).div_ceil(64)];
    for element in elements {
        let (tags, rings) = match element {
            ProcessedElement::Way(way)
                if is_ring_closed(&way.nodes) && !is_channel(way) && runs(&way.tags) =>
            {
                let ring = crate::clipping::clip_water_ring_to_bbox(&way.nodes, area);
                (&way.tags, ring.into_iter().collect::<Vec<_>>())
            }
            ProcessedElement::Relation(rel) if runs(&rel.tags) => {
                (&rel.tags, relation_rings(rel, area))
            }
            _ => continue,
        };
        let mut bits = vec![0u64; bed.len()];
        fill_rings(&mut bits, &rings, &map);
        let inside = lines
            .iter()
            .flatten()
            .filter_map(|&(x, z)| index(x, z))
            .filter(|&i| get_bit(&bits, i))
            .count();
        if inside >= 16 || is_concrete(tags, here) || is_seasonal(tags) {
            bed.iter_mut().zip(bits).for_each(|(b, more)| *b |= more);
        }
    }

    // The land right beside it, where no house and no street stands, may join it.
    let mut may = bed.clone();
    for i in (0..w * h).filter(|&i| get_bit(&bed, i)) {
        let (x, z) = (x0 + (i % w) as i32, z0 + (i / w) as i32);
        for (a, b) in (-2..=2).flat_map(|b| (-2..=2).map(move |a| (a, b))) {
            if let Some(j) = index(x + a, z + b).filter(|&j| !get_bit(hard, j)) {
                may[j / 64] |= 1 << (j % 64);
            }
        }
    }

    // Every cell of the bed goes by the cell of the line nearest to it.
    let mut out = Lined {
        level: vec![i32::MAX; w * h],
        inner: vec![false; w * h],
        off: vec![0.0; w * h],
        inside: vec![0.0; w * h],
        dams: dams(elements),
    };
    let paths: Vec<Vec<(f64, f64)>> = lines.iter().map(|l| smooth(l)).collect();
    // The widths of a line's two sides, and the point and side every cell goes by.
    let mut wide: Vec<[Vec<f32>; 2]> = lines
        .iter()
        .map(|l| [vec![0.0; l.len()], vec![0.0; l.len()]])
        .collect();
    let mut goes_by: Vec<(u32, u32, u8)> = vec![(0, 0, 0); w * h];
    let mut done = vec![false; w * h];
    let mut heap = BinaryHeap::new();
    for (l, path) in paths.iter().enumerate() {
        for (k, &(px, pz)) in path.iter().enumerate() {
            let (x, z) = (px.round() as i32, pz.round() as i32);
            let own = index(x, z).filter(|&i| get_bit(&bed, i));
            if let Some(i) = own.filter(|_| !dry || in_town(ground, (x - x0, z - z0), (w, h))) {
                heap.push(Reverse((0i64, l, k, i)));
            }
        }
    }
    let (bridges, culverts) = covers(elements, scale);
    let levels: Vec<Vec<Option<i32>>> = lines
        .iter()
        .map(|line| {
            let own = line.iter().map(|&(x, z)| {
                (field.dist_at(x, z) > 0).then(|| ground.water_level(XZPoint::new(x - x0, z - z0)))
            });
            let end = |c: Option<&(i32, i32)>| c.is_some_and(|c| culverts.contains(c));
            let hides = Hides {
                bridge: line.iter().map(|c| bridges.contains(c)).collect(),
                out_of: end(line.first()),
                into: end(line.last()),
            };
            falling(&own.collect::<Vec<_>>(), &dams_on(line, &out.dams), &hides)
        })
        .collect();
    while let Some(Reverse((_, l, k, i))) = heap.pop() {
        if std::mem::replace(&mut done[i], true) {
            continue;
        }
        let Some(level) = levels[l][k] else { continue };
        let line = &lines[l];
        let (x, z) = (x0 + (i % w) as i32, z0 + (i / w) as i32);
        out.level[i] = level;
        let path = &paths[l];
        let away = |x: i32, z: i32| (f64::from(x) - path[k].0, f64::from(z) - path[k].1);
        let (p, q) = (path[k.saturating_sub(3)], path[(k + 3).min(path.len() - 1)]);
        let (ax, az) = away(x, z);
        let side = u8::from((q.0 - p.0) * az - (q.1 - p.1) * ax > 0.0);
        out.off[i] = to_path(path, k, (f64::from(x), f64::from(z))) as f32;
        goes_by[i] = (l as u32, k as u32, side);
        if get_bit(&bed, i) {
            let widest = &mut wide[l][usize::from(side)][k];
            *widest = widest.max(out.off[i]);
        }
        let (a, b) = (
            line[k.saturating_sub(BEND)],
            line[(k + BEND).min(line.len() - 1)],
        );
        let sag = (
            f64::from(a.0 + b.0) / 2.0 - f64::from(line[k].0),
            f64::from(a.1 + b.1) / 2.0 - f64::from(line[k].1),
        );
        out.inner[i] = sag.0.hypot(sag.1) >= LEAST_SAG
            && sag.0 * f64::from(x - line[k].0) + sag.1 * f64::from(z - line[k].1) > 0.0;
        for (dx, dz) in super::RING {
            let Some(j) = index(x + dx, z + dz).filter(|&j| !done[j] && get_bit(&may, j)) else {
                continue;
            };
            let (ax, az) = away(x + dx, z + dz);
            let far = ((ax * ax + az * az) * 16.0) as i64;
            if far <= REACH * REACH * 16 {
                heap.push(Reverse((far, l, k, j)));
            }
        }
    }
    let wide: Vec<[Vec<f32>; 2]> = wide.iter().map(|w| [even(&w[0]), even(&w[1])]).collect();
    for i in (0..w * h).filter(|&i| out.level[i] != i32::MAX) {
        let (l, k, side) = goes_by[i];
        out.inside[i] = wide[l as usize][usize::from(side)][k as usize] - out.off[i];
    }
    // The even foot of the bank is the shore: what lies past it is land.
    let past: Vec<usize> = (0..w * h)
        .filter(|&i| out.level[i] != i32::MAX && out.inside[i] < 0.0)
        .collect();
    for &i in &past {
        out.level[i] = i32::MAX;
    }
    let dry = past.iter().filter(|&&i| get_bit(&bed, i));
    let dry: Vec<(i32, i32)> = dry.map(|&i| ((i % w) as i32, (i / w) as i32)).collect();
    let cells: Vec<(i32, i32, i32)> = (0..w * h)
        .filter(|&i| out.level[i] != i32::MAX)
        .map(|i| ((i % w) as i32, (i / w) as i32, out.level[i]))
        .collect();
    if cells.is_empty() {
        return None;
    }
    ground.dry(dry.into_iter());
    ground.lay(cells.into_iter());
    Some(out)
}

/// The way from a point to a smooth line, near its point `k`.
fn to_path(path: &[(f64, f64)], k: usize, (x, z): (f64, f64)) -> f64 {
    let near = &path[k.saturating_sub(10)..(k + 11).min(path.len())];
    let to = |p: &[(f64, f64)]| {
        let (d, a) = ((p[1].0 - p[0].0, p[1].1 - p[0].1), (x - p[0].0, z - p[0].1));
        let long = d.0 * d.0 + d.1 * d.1;
        let t = if long > 0.0 {
            ((a.0 * d.0 + a.1 * d.1) / long).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (a.0 - d.0 * t).hypot(a.1 - d.1 * t)
    };
    let all = near.windows(2).map(to).fold(f64::MAX, f64::min);
    if all == f64::MAX {
        (x - path[k].0).hypot(z - path[k].1)
    } else {
        all
    }
}

/// A line without its corners, a point a cell.
fn smooth(line: &[(i32, i32)]) -> Vec<(f64, f64)> {
    (0..line.len())
        .map(|k| {
            let by = SMOOTH.min(k).min(line.len() - 1 - k);
            let near = &line[k - by..=k + by];
            let sum = near.iter().fold((0.0, 0.0), |s, c| {
                (s.0 + f64::from(c.0), s.1 + f64::from(c.1))
            });
            (sum.0 / near.len() as f64, sum.1 / near.len() as f64)
        })
        .collect()
}

/// The even width of one side along a line, from the widest cell each point has.
fn even(widest: &[f32]) -> Vec<f32> {
    let near = |k: usize, by: usize| k.saturating_sub(by)..(k + by + 1).min(widest.len());
    let full: Vec<f32> = (0..widest.len())
        .map(|k| widest[near(k, 3)].iter().copied().fold(0.0, f32::max))
        .collect();
    let middle: Vec<f32> = (0..widest.len())
        .map(|k| {
            let mut near = full[near(k, WIDE)].to_vec();
            near.sort_by(f32::total_cmp);
            near[near.len() / 2]
        })
        .collect();
    (0..widest.len())
        .map(|k| {
            let near = &middle[near(k, WIDE + 4)];
            let even = near.iter().sum::<f32>() / near.len() as f32;
            even.clamp(middle[k] - LEAVES, middle[k] + LEAVES)
        })
        .collect()
}

/// Whether half the land round a place is built up.
fn in_town(ground: &Ground, (x, z): (i32, i32), (w, h): (usize, usize)) -> bool {
    let near = || (-4..=4).flat_map(|b| (-4..=4).map(move |a| (x + a * 8, z + b * 8)));
    let land: Vec<u8> = near()
        .filter(|&(x, z)| x >= 0 && z >= 0 && (x as usize) < w && (z as usize) < h)
        .map(|(x, z)| ground.cover_class(XZPoint::new(x, z)))
        .filter(|&c| c != LC_WATER)
        .collect();
    let built = land.iter().filter(|&&c| c == LC_BUILT_UP).count();
    built * 2 >= land.len().max(1)
}

/// A water area that can be a channel's: not a lake's, a pond's or the sea's.
fn runs(tags: &std::collections::HashMap<String, String>) -> bool {
    matches!(
        flow_of(tags),
        Some(Flow::River | Flow::Canal | Flow::Brook | Flow::Unknown)
    )
}

/// The lined rivers' cells in the order they flow, all rivers' with a `dry` bed near, ways that go on into each other in one.
fn lines(elements: &[ProcessedElement], here: (f64, f64), dry: bool) -> Vec<Vec<(i32, i32)>> {
    let mut lines: Vec<Vec<(i32, i32)>> = Vec::new();
    for element in elements {
        let ProcessedElement::Way(way) = element else {
            continue;
        };
        let river = dry && line_of(&way.tags) == Some("river");
        // A bed below the streets has a layer under theirs, and is open all the same.
        let covered = way.tags.get("tunnel").is_some_and(|t| t != "no");
        let line = way.tags.contains_key(MARK)
            || !covered && line_of(&way.tags).is_some_and(is_channel_waterway);
        if !line || !river && !is_concrete(&way.tags, here) {
            continue;
        }
        let mut cells: Vec<(i32, i32)> = Vec::new();
        for p in way.nodes.windows(2) {
            for (x, _, z) in bresenham_line(p[0].x, 0, p[0].z, p[1].x, 0, p[1].z) {
                if cells.last() != Some(&(x, z)) {
                    cells.push((x, z));
                }
            }
        }
        if cells.is_empty() {
            continue;
        }
        if let Some(k) = lines.iter().position(|l| l.last() == cells.first()) {
            let before = lines.swap_remove(k);
            cells = before
                .into_iter()
                .chain(cells.into_iter().skip(1))
                .collect();
        }
        if let Some(k) = lines.iter().position(|l| l.first() == cells.last()) {
            let after = lines.swap_remove(k);
            cells.extend(after.into_iter().skip(1));
        }
        lines.push(cells);
    }
    // The same order for every job, however the map data came.
    lines.sort();
    lines
}

/// The cells under bridges, and the ends of the culverts.
#[allow(clippy::type_complexity)]
fn covers(
    elements: &[ProcessedElement],
    scale: f64,
) -> (FnvHashSet<(i32, i32)>, FnvHashSet<(i32, i32)>) {
    let (mut bridges, mut culverts) = (FnvHashSet::default(), FnvHashSet::default());
    for element in elements {
        let ProcessedElement::Way(way) = element else {
            continue;
        };
        let covered = way.tags.get("tunnel").is_some_and(|t| t != "no");
        if way.tags.contains_key("waterway") && covered {
            let ends = [way.nodes.first(), way.nodes.last()];
            culverts.extend(ends.into_iter().flatten().map(|n| (n.x, n.z)));
        } else if way.tags.contains_key("highway") && is_bridge_way(way) {
            let half = over_water_half_width(way, scale)
                .or(land_line_half_width(way, scale))
                .unwrap_or(1);
            for p in way.nodes.windows(2) {
                for (x, _, z) in bresenham_line(p[0].x, 0, p[0].z, p[1].x, 0, p[1].z) {
                    for (a, b) in (-half..=half).flat_map(|b| (-half..=half).map(move |a| (a, b))) {
                        bridges.insert((x + a, z + b));
                    }
                }
            }
        }
    }
    (bridges, culverts)
}

/// The cells of the mapped dams and weirs.
fn dams(elements: &[ProcessedElement]) -> FnvHashSet<(i32, i32)> {
    let mut out = FnvHashSet::default();
    for element in elements {
        let ProcessedElement::Way(way) = element else {
            continue;
        };
        if !way
            .tags
            .get("waterway")
            .is_some_and(|w| w == "dam" || w == "weir")
        {
            continue;
        }
        for p in way.nodes.windows(2) {
            let line = bresenham_line(p[0].x, 0, p[0].z, p[1].x, 0, p[1].z);
            out.extend(line.into_iter().map(|(x, _, z)| (x, z)));
        }
    }
    out
}

/// Where a line crosses a dam or a weir.
fn dams_on(line: &[(i32, i32)], dams: &FnvHashSet<(i32, i32)>) -> Vec<usize> {
    let at = |&(x, z): &(i32, i32)| {
        dams.contains(&(x, z))
            || super::AROUND
                .iter()
                .any(|d| dams.contains(&(x + d.0, z + d.1)))
    };
    (0..line.len()).filter(|&k| at(&line[k])).collect()
}

/// Where a line may fall unseen: under a bridge, or at an end that goes underground.
struct Hides {
    bridge: Vec<bool>,
    /// The line comes out of a culvert, and goes into one.
    out_of: bool,
    into: bool,
}

/// The even level of every cell of a line: the middle one of those near by, never above one
/// upstream. Below a dam or a weir it is that of the reach from there on: they take the fall.
/// Other falls move to where nobody sees them, if there is such a place near.
fn falling(own: &[Option<i32>], dams: &[usize], hides: &Hides) -> Vec<Option<i32>> {
    let near = |k: usize, by: usize| k.saturating_sub(by)..(k + by + 1).min(own.len());
    let mut even: Vec<Option<i32>> = (0..own.len())
        .map(|k| {
            let mut near: Vec<i32> = own[near(k, EVEN)].iter().flatten().copied().collect();
            near.sort_unstable();
            near.get(near.len() / 2).copied()
        })
        .collect();
    for &d in dams {
        let below = d + 1..(d + 1 + EVEN + FALLS).min(own.len());
        let low = even[below.clone()].iter().flatten().min().copied();
        even[below].iter_mut().for_each(|y| *y = low.or(*y));
    }
    let mut out: Vec<Option<i32>> = (0..own.len())
        .map(|k| {
            let above = &even[k.saturating_sub(FALLS)..=k];
            above.iter().flatten().min().copied()
        })
        .collect();
    // Each fall to the nearest hide, from the lowest one up.
    let falls: Vec<usize> = (1..out.len())
        .filter(|&k| matches!((out[k - 1], out[k]), (Some(a), Some(b)) if a > b))
        .filter(|k| !dams.iter().any(|d| d.abs_diff(*k) <= 2))
        .collect();
    let mut taken: Vec<usize> = Vec::new();
    for &k in falls.iter().rev() {
        let (high, low) = (out[k - 1], out[k]);
        let last = out.len();
        let to = (0..=HIDE)
            .flat_map(|by| [k.checked_sub(by), Some(k + by)])
            .flatten()
            .find(|&at| {
                at == 0 && hides.out_of
                    || at >= last && at < last + 1 && hides.into
                    || at < last && hides.bridge[at]
            })
            // One fall a bridge: more would make a wall of them.
            .filter(|to| taken.iter().all(|t| t.abs_diff(*to) > HIDE));
        taken.extend(to);
        match to {
            Some(to) if to < k => out[to..k].iter_mut().for_each(|y| *y = low.or(*y)),
            Some(to) => out[k..to.min(last)]
                .iter_mut()
                .for_each(|y| *y = (*y).max(high)),
            None => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{falling, Hides};

    fn open(n: usize) -> Hides {
        Hides {
            bridge: vec![false; n],
            out_of: false,
            into: false,
        }
    }

    #[test]
    fn a_fall_moves_under_a_bridge_or_into_a_culvert() {
        let own: Vec<Option<i32>> = (0..300).map(|k| Some(i32::from(k < 150))).collect();
        let at = |hides: &Hides| {
            let even = falling(&own, &[], hides);
            (1..300).find(|&k| even[k - 1] > even[k])
        };
        assert_eq!(at(&open(300)), Some(150));
        let mut hides = open(300);
        hides.bridge[170..176].fill(true);
        assert_eq!(at(&hides), Some(170));
        let own: Vec<Option<i32>> = (0..300).map(|k| Some(i32::from(k < 270))).collect();
        let into = Hides {
            into: true,
            ..open(300)
        };
        let even = falling(&own, &[], &into);
        assert!(even.iter().all(|&y| y == Some(1)), "it falls in the dark");
    }

    #[test]
    fn a_line_falls_in_long_steps_and_all_at_once_at_a_dam() {
        // A bridge in the heights, then a slow fall.
        let own: Vec<Option<i32>> = (0..300)
            .map(|k| {
                Some(if (50..60).contains(&k) {
                    9
                } else {
                    5 - k / 100
                })
            })
            .collect();
        let even = falling(&own, &[], &open(300));
        assert!(even.windows(2).all(|p| p[1] <= p[0]), "{even:?}");
        assert_eq!((even[55], even[299]), (Some(5), Some(3)));
        let own: Vec<Option<i32>> = (0..300)
            .map(|k| {
                Some(if k < 100 {
                    9
                } else {
                    (8 - (k - 100) / 10).max(4)
                })
            })
            .collect();
        let even = falling(&own, &[100], &open(300));
        assert_eq!(
            (even[60], even[101], even[299]),
            (Some(9), Some(4), Some(4))
        );
    }
}
