//! Mini Earth only: a small road that ends somewhere with no other road goes over into what lies
//! there, the way a real one does: a path across a field, a gate at a yard, bollards between
//! houses, a guard rail at water or a drop, a barrier before the forest.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use crate::block_definitions::*;
use crate::coordinate_system::cartesian::XZBBox;
use crate::floodfill_cache::CoordinateBitmap;
use crate::osm_parser::ProcessedElement;
use crate::world_editor::WorldEditor;

/// Roads that may end loose. Main roads are joined by the data.
const SMALL: &[&str] = &[
    "residential",
    "living_street",
    "service",
    "unclassified",
    "track",
    "road",
];
/// Furthest a dressed end reaches past the road's last block, or back along it.
const REACH: i32 = 24;

/// A loose end: its last block and the way out of it, as a unit step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct End {
    x: i32,
    z: i32,
    dx: f32,
    dz: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Path,
    Gate,
    Bollards,
    Rail,
    Forest,
}

/// How many ends of each kind were dressed, in the order of [`Kind`].
static DONE: [AtomicUsize; 5] = [const { AtomicUsize::new(0) }; 5];

/// Prints what became of the ends.
pub fn report(found: usize) {
    if found == 0 {
        return;
    }
    let n: Vec<usize> = DONE.iter().map(|c| c.swap(0, Ordering::Relaxed)).collect();
    println!(
        "Road ends: {found} loose; {} into a path, {} gates, {} with bollards, {} guard rails, {} forest barriers",
        n[0], n[1], n[2], n[3], n[4]
    );
}

/// Every end of a small road that no other way touches, the area's clipped edge left out.
pub fn find(elements: &[ProcessedElement], area: &XZBBox) -> Vec<End> {
    let roads: Vec<_> = elements
        .iter()
        .filter_map(|e| match e {
            ProcessedElement::Way(w) if w.tags.contains_key("highway") => Some(w),
            _ => None,
        })
        .collect();
    let mut uses = fnv::FnvHashMap::<(i32, i32), u32>::default();
    for way in &roads {
        for node in &way.nodes {
            *uses.entry((node.x, node.z)).or_default() += 1;
        }
    }
    let mut ends = Vec::new();
    for way in roads {
        let tag = |k: &str| way.tags.get(k).map(String::as_str);
        if !tag("highway").is_some_and(|h| SMALL.contains(&h))
            || ["bridge", "tunnel", "area"]
                .iter()
                .any(|k| tag(k).is_some_and(|v| v != "no"))
            || way.nodes.len() < 2
        {
            continue;
        }
        let n = way.nodes.len();
        for (end, back) in [(0, 1), (n - 1, n - 2)] {
            let (a, b) = (&way.nodes[end], &way.nodes[back]);
            let edge = a.x <= area.min_x() + 2
                || a.x >= area.max_x() - 2
                || a.z <= area.min_z() + 2
                || a.z >= area.max_z() - 2;
            let (dx, dz) = ((a.x - b.x) as f32, (a.z - b.z) as f32);
            let len = dx.hypot(dz);
            if edge || len == 0.0 || uses.get(&(a.x, a.z)) != Some(&1) {
                continue;
            }
            ends.push(End {
                x: a.x,
                z: a.z,
                dx: dx / len,
                dz: dz / len,
            });
        }
    }
    ends.sort_by_key(|e| (e.x, e.z));
    ends
}

fn roll(x: i32, z: i32, salt: u64) -> u64 {
    let v = (x as u64) << 32 ^ (z as u32 as u64) ^ salt.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    crate::deterministic_rng::seeded_v2(v)
}

fn props(block: Block, set: &[(&str, &str)]) -> BlockWithProperties {
    let map = set
        .iter()
        .map(|&(k, v)| (k.to_string(), fastnbt::Value::String(v.to_string())))
        .collect();
    BlockWithProperties::from_arc(block, Some(Arc::new(fastnbt::Value::Compound(map))))
}

/// A fence or iron bar in a line along x or z, joined to what stands before and after it.
fn joined(block: Block, along_x: bool, before: bool, after: bool) -> BlockWithProperties {
    let flag = |b: bool| if b { "true" } else { "false" };
    let (low, high) = if along_x {
        ("west", "east")
    } else {
        ("north", "south")
    };
    props(block, &[(low, flag(before)), (high, flag(after))])
}

/// What the road surface is made of; only these are turned into path at an end.
fn paving(b: Block) -> bool {
    matches!(
        b,
        GRAY_CONCRETE | GRAY_CONCRETE_POWDER | CYAN_TERRACOTTA | WHITE_CONCRETE | YELLOW_CONCRETE
    )
}

struct Site<'a, 'w> {
    editor: &'a mut WorldEditor<'w>,
    roads: &'a CoordinateBitmap,
    buildings: &'a CoordinateBitmap,
}

impl Site<'_, '_> {
    /// The road's surface in this column, paved or a track, if it has one near the ground.
    fn top(&self, x: i32, z: i32) -> Option<(i32, Block)> {
        let g = self.editor.get_ground_level(x, z);
        let at = |y: i32| self.editor.get_block_absolute(x, y, z);
        (g - 2..=g + 2)
            .rev()
            .find_map(|y| Some((y, at(y).filter(|&b| paving(b))?)))
            .or_else(|| {
                self.roads
                    .contains(x, z)
                    .then(|| Some((g, at(g).filter(|&b| b != AIR && b != WATER)?)))?
            })
    }

    /// Open ground: no road, house, water or anything standing.
    fn free(&self, x: i32, z: i32) -> bool {
        let y = self.editor.get_ground_level(x, z);
        !self.roads.contains(x, z)
            && !self.buildings.contains(x, z)
            && !self.editor.is_mapped_water(x, z)
            && !matches!(self.editor.get_block_absolute(x, y, z), Some(WATER) | None)
            && self
                .editor
                .get_block_absolute(x, y + 2, z)
                .is_none_or(|b| b == AIR || b.name().ends_with("_leaves"))
    }

    fn houses_near(&self, x: i32, z: i32) -> usize {
        // every third column of a 40 block square: a house takes several
        (-6..=6)
            .flat_map(|i| (-6..=6).map(move |j| (x + i * 3, z + j * 3)))
            .filter(|&(x, z)| self.buildings.contains(x, z))
            .count()
    }

    fn kind(&self, end: &End) -> Kind {
        let at = |d: f32| {
            (
                end.x + (end.dx * d).round() as i32,
                end.z + (end.dz * d).round() as i32,
            )
        };
        let here = self.editor.get_ground_level(end.x, end.z);
        let water_or_drop = (3..=9).any(|d| {
            let (x, z) = at(d as f32);
            self.editor.is_mapped_water(x, z) || here - self.editor.get_ground_level(x, z) >= 4
        });
        if water_or_drop {
            return Kind::Rail;
        }
        let houses = self.houses_near(end.x, end.z);
        if houses >= 12 {
            Kind::Bollards
        } else if houses >= 3 {
            Kind::Gate
        } else if [4.0, 8.0, 12.0]
            .map(at)
            .iter()
            .any(|&(x, z)| crate::mini_earth::tree_cover(x, z))
        {
            Kind::Forest
        } else {
            Kind::Path
        }
    }

    /// Turns the last blocks of the road into `near` then `far`, raggedly.
    fn fray(&mut self, end: &End, length: i32, near: Block, far: Block) {
        let (px, pz) = (-end.dz, end.dx);
        // from the road's round cap, which lies past the end, back along it
        for back in -4..length {
            for side in -10i32..=10 {
                let x = end.x + (-end.dx * back as f32 + px * side as f32).round() as i32;
                let z = end.z + (-end.dz * back as f32 + pz * side as f32).round() as i32;
                let Some((y, _)) = self.top(x, z) else {
                    continue;
                };
                let share = (back.max(0) * 100 / length) as u64;
                if roll(x, z, 1) % 100 < share {
                    continue;
                }
                let block = if back < length / 2 && side.abs() <= 1 {
                    far
                } else {
                    near
                };
                self.editor
                    .set_block_absolute(block, x, y, z, None, Some(&[]));
            }
        }
    }

    /// A narrow path on from the end, winding a little, until something is in the way.
    fn footpath(&mut self, end: &End, block: Block, length: i32) {
        let (px, pz) = (-end.dz, end.dx);
        let turn = (roll(end.x, end.z, 2) % 628) as f32 / 100.0;
        for d in 1..=length {
            let bend = ((d as f32 / 7.0 + turn).sin() - turn.sin()) * 1.5;
            for side in 0..2 {
                let off = bend + side as f32;
                let x = end.x + (end.dx * d as f32 + px * off).round() as i32;
                let z = end.z + (end.dz * d as f32 + pz * off).round() as i32;
                if !self.free(x, z) {
                    // the road's own round end
                    if d <= 4 && self.roads.contains(x, z) {
                        continue;
                    }
                    return;
                }
                let y = self.editor.get_ground_level(x, z);
                if self.editor.block_exists_absolute(x, y + 1, z) {
                    // grass and flowers give way, the path does not climb a fence or a trunk
                    self.editor
                        .set_block_absolute(AIR, x, y + 1, z, Some(PLANTS), None);
                }
                self.editor
                    .set_block_absolute(block, x, y, z, Some(SOIL), None);
            }
        }
    }

    /// A straight line along the grid across the road, `back` blocks before its end: the
    /// paved columns from one edge to the other.
    fn across(&self, end: &End, back: i32) -> Option<Vec<(i32, i32)>> {
        let cx = end.x + (-end.dx * back as f32).round() as i32;
        let cz = end.z + (-end.dz * back as f32).round() as i32;
        self.top(cx, cz)?;
        let (ax, az) = if end.dz.abs() > end.dx.abs() {
            (1, 0)
        } else {
            (0, 1)
        };
        // a road further out than this is another one, running alongside
        let edge = |dir: i32| {
            (1..=7)
                .take_while(|&i| self.top(cx + ax * i * dir, cz + az * i * dir).is_some())
                .count() as i32
        };
        Some(
            (-edge(-1)..=edge(1))
                .map(|i| (cx + ax * i, cz + az * i))
                .collect(),
        )
    }

    /// Whether something may stand beside the road here.
    fn beside(&self, x: i32, z: i32) -> bool {
        !self.buildings.contains(x, z)
            && !self.editor.is_mapped_water(x, z)
            && self.top(x, z).is_none()
    }

    /// The fence, rail or post at (x, z), one block over `y`, where nothing stands yet.
    fn put(&mut self, block: BlockWithProperties, x: i32, y: i32, z: i32) {
        if !self.editor.block_exists_absolute(x, y + 1, z) {
            self.editor
                .set_block_with_properties_absolute(block, x, y + 1, z, None, None);
        }
    }

    /// Stands a bar across the road at its height: `on` over the paved columns (by their
    /// place in the line), a post two high at each edge, and `wing` blocks of fence past it.
    fn bar(
        &mut self,
        end: &End,
        back: i32,
        on: impl Fn(usize) -> Option<BlockWithProperties>,
        post: BlockWithProperties,
        wing: Option<(Block, i32)>,
    ) {
        let Some(line) = self.across(end, back) else {
            return;
        };
        let along_x = end.dz.abs() > end.dx.abs();
        let (ax, az) = if along_x { (1, 0) } else { (0, 1) };
        for (i, &(x, z)) in line.iter().enumerate() {
            if let (Some(block), Some((y, _))) = (on(i), self.top(x, z)) {
                self.put(block, x, y, z);
            }
        }
        for (dir, &(ex, ez)) in [(-1, &line[0]), (1, &line[line.len() - 1])] {
            let Some((road_y, _)) = self.top(ex, ez) else {
                continue;
            };
            let (px, pz) = (ex + ax * dir, ez + az * dir);
            if !self.beside(px, pz) {
                continue;
            }
            // from the ground, or from the road's height where the ground lies lower
            // and two over the ground where that lies higher
            let ground = self.editor.get_ground_level(px, pz);
            for y in ground.min(road_y)..=ground.max(road_y) + 1 {
                self.put(post.clone(), px, y, pz);
            }
            let Some((fence, length)) = wing else {
                continue;
            };
            for i in 1..=length {
                let (x, z) = (px + ax * dir * i, pz + az * dir * i);
                let y = self.editor.get_ground_level(x, z);
                // no piece in the air or in a wall
                if !self.beside(x, z) || (y - road_y).abs() > 1 {
                    break;
                }
                let next = i < length
                    && self.beside(x + ax * dir, z + az * dir)
                    && (self.editor.get_ground_level(x + ax * dir, z + az * dir) - road_y).abs()
                        <= 1;
                self.put(
                    joined(fence, along_x, dir < 0 || next, dir > 0 || next),
                    x,
                    y,
                    z,
                );
            }
        }
    }

    /// What the end became, or nothing where no road was laid.
    fn dress(&mut self, end: &End) -> Option<Kind> {
        self.top(end.x, end.z)?;
        let along_x = end.dz.abs() > end.dx.abs();
        let joined_both = |block: Block| joined(block, along_x, true, true);
        let plain = |block: Block| BlockWithProperties::simple(block);
        let kind = self.kind(end);
        match kind {
            Kind::Path => {
                self.fray(end, 8, GRAVEL, DIRT_PATH);
                self.footpath(end, DIRT_PATH, 14);
            }
            Kind::Forest => {
                let rail = joined_both(DARK_OAK_FENCE);
                self.bar(end, 2, |_| Some(rail.clone()), plain(SPRUCE_LOG), None);
                self.footpath(end, COARSE_DIRT, 16);
            }
            Kind::Gate => {
                let facing = match (along_x, end.dx + end.dz > 0.0) {
                    (true, true) => "south",
                    (true, false) => "north",
                    (false, true) => "east",
                    (false, false) => "west",
                };
                let open = if roll(end.x, end.z, 3).is_multiple_of(3) {
                    "true"
                } else {
                    "false"
                };
                let gate = props(OAK_FENCE_GATE, &[("facing", facing), ("open", open)]);
                self.bar(
                    end,
                    1,
                    |_| Some(gate.clone()),
                    plain(OAK_LOG),
                    Some((OAK_FENCE, 3)),
                );
            }
            Kind::Bollards => {
                let post = plain(COBBLESTONE_WALL);
                self.bar(
                    end,
                    1,
                    |i| (i % 2 == 1).then(|| post.clone()),
                    post.clone(),
                    None,
                );
            }
            Kind::Rail => {
                let rail = joined_both(IRON_BARS);
                self.bar(
                    end,
                    0,
                    |_| Some(rail.clone()),
                    plain(COBBLESTONE_WALL),
                    None,
                );
                // a lamp on one of the posts
                if let Some(line) = self.across(end, 0) {
                    let (ax, az) = if along_x { (1, 0) } else { (0, 1) };
                    let (x, z) = (line[0].0 - ax, line[0].1 - az);
                    if let Some((y, _)) = self.top(line[0].0, line[0].1) {
                        if self.beside(x, z) {
                            self.put(plain(LANTERN), x, y + 2, z);
                        }
                    }
                }
            }
        }
        Some(kind)
    }
}

const SOIL: &[Block] = &[GRASS_BLOCK, DIRT, COARSE_DIRT, SAND, PODZOL, MOSS_BLOCK];
const PLANTS: &[Block] = &[
    GRASS,
    TALL_GRASS_BOTTOM,
    TALL_GRASS_TOP,
    RED_FLOWER,
    YELLOW_FLOWER,
    FERN,
];

/// Dresses the ends standing in or near `tile`; what falls outside the tile is the next one's.
pub fn dress(
    editor: &mut WorldEditor,
    ends: &[End],
    roads: &CoordinateBitmap,
    buildings: &CoordinateBitmap,
    tile: (i32, i32, i32, i32),
) {
    let (min_x, max_x, min_z, max_z) = tile;
    let mut site = Site {
        editor,
        roads,
        buildings,
    };
    let from = ends.partition_point(|e| e.x < min_x - REACH);
    for end in ends[from..].iter().take_while(|e| e.x <= max_x + REACH) {
        if end.z >= min_z - REACH && end.z <= max_z + REACH {
            let inside = (min_x..=max_x).contains(&end.x) && (min_z..=max_z).contains(&end.z);
            if let Some(kind) = site.dress(end) {
                if inside {
                    DONE[kind as usize].fetch_add(1, Ordering::Relaxed);
                    if std::env::var_os("ARNIS_LOG_ENDS").is_some() {
                        println!(
                            "end {kind:?} {} {} {:.2} {:.2}",
                            end.x, end.z, end.dx, end.dz
                        );
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::osm_parser::{ProcessedNode, ProcessedWay};
    use std::collections::HashMap;

    fn way(id: u64, highway: &str, points: &[(i32, i32)]) -> ProcessedElement {
        let nodes = points
            .iter()
            .map(|&(x, z)| ProcessedNode {
                id: 0,
                tags: Default::default(),
                x,
                z,
            })
            .collect();
        let tags = HashMap::from([("highway".to_string(), highway.to_string())]);
        ProcessedElement::Way(ProcessedWay { id, nodes, tags })
    }

    #[test]
    fn only_small_roads_no_other_way_touches_have_loose_ends() {
        let area = XZBBox::rect_from_xz_lengths(500.0, 500.0).unwrap();
        let ways = [
            way(1, "residential", &[(100, 100), (200, 100)]),
            way(2, "primary", &[(100, 100), (100, 300)]),
            way(3, "service", &[(200, 200), (499, 200)]),
        ];
        let ends = find(&ways, &area);
        assert_eq!(
            ends.iter()
                .map(|e| (e.x, e.z, e.dx, e.dz))
                .collect::<Vec<_>>(),
            [(200, 100, 1.0, 0.0), (200, 200, -1.0, 0.0)]
        );
    }
}
