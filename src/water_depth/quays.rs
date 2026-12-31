//! Town quays (`--regional-style on`): where a street or a house stands close to the water in a
//! built-up quarter, or the map draws a wall along it, the bank is a stone wall down to the bed
//! with even water at its foot, and the strip up to the paving is paved. A mapped park, lawn,
//! wood or beach keeps its own ground.

use super::BigWaterField;
use crate::block_definitions::*;
use crate::coordinate_system::cartesian::{XZBBox, XZPoint};
use crate::element_processing::bridges::is_bridge_way;
use crate::element_processing::structure_kit::with_props;
use crate::floodfill_cache::CoordinateBitmap;
use crate::ground::Ground;
use crate::land_cover::osm_land_override::{
    fill_rings, get_bit, is_building, is_ring_closed, land_line_half_width, over_water_half_width,
    relation_rings, stamp_line, GridMap,
};
use crate::osm_parser::{ProcessedElement, ProcessedNode};
use crate::world_editor::{min_y, WorldEditor};
use fnv::FnvHashMap;
use std::collections::HashMap;

/// Widest unmapped strip between the water and the paving that belongs to the quay, in blocks:
/// where houses stand loosely, and in a dense old town.
const STRIP: (i32, i32) = (6, 24);
/// Side of the world cells the built share is counted in, and the cells around that count.
const TOWN_CELL: i32 = 16;
const TOWN_REACH: i32 = 3;
/// Least share of the dry ground under buildings around a town's quay, and around a dense one's.
const TOWN_SHARE: (f64, f64) = (0.16, 0.34);
/// Least share of the dry ground the land cover calls built up round the quay of a port or a city
/// with few houses by the water, whose unmapped bank is paved this far.
const CITY_SHARE: f64 = 0.75;
const CITY_STRIP: i32 = 14;
/// Half the width, in blocks, of the water such a quay needs.
const CITY_WATER: i32 = 10;
/// Water narrower than twice this is a ditch and gets no quay.
const LEAST_REACH: u8 = 6;
/// A mapped wall this close to the water stands at its edge.
const WALL_REACH: i32 = 2;
/// The bed at a quay's foot, in blocks under the surface block, and how far out it is even.
const FOOT_DEPTH: u8 = 3;
const FOOT_REACH: i32 = 8;

const AROUND: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

pub struct Quays {
    /// Dry columns at the water that are walls down to the bed.
    pub(super) edge: CoordinateBitmap,
    /// The strip between the water and the paving.
    pub paved: CoordinateBitmap,
    /// How deep the water is dug at least, by the quays.
    pub(super) foot: FnvHashMap<(i32, i32), u8>,
}

/// Ground the map gives to plants or sand.
fn is_green(tags: &HashMap<String, String>) -> bool {
    let is = |key: &str, of: &[&str]| tags.get(key).is_some_and(|v| of.contains(&v.as_str()));
    is(
        "leisure",
        &[
            "park",
            "garden",
            "pitch",
            "golf_course",
            "nature_reserve",
            "playground",
            "dog_park",
        ],
    ) || is(
        "landuse",
        &[
            "grass",
            "meadow",
            "forest",
            "village_green",
            "recreation_ground",
            "farmland",
            "cemetery",
            "allotments",
            "orchard",
            "vineyard",
            "flowerbed",
            "greenfield",
        ],
    ) || is(
        "natural",
        &[
            "wood",
            "scrub",
            "grassland",
            "heath",
            "beach",
            "sand",
            "shingle",
            "wetland",
            "bare_rock",
            "cliff",
            "mud",
        ],
    )
}

/// A street, square or walk laid in stone or asphalt.
pub(super) fn is_laid(tags: &HashMap<String, String>) -> bool {
    let is = |key: &str, of: &[&str]| tags.get(key).is_some_and(|v| of.contains(&v.as_str()));
    !is("highway", &["track", "path", "bridleway"])
        && !is(
            "surface",
            &[
                "unpaved",
                "ground",
                "dirt",
                "earth",
                "grass",
                "gravel",
                "fine_gravel",
                "sand",
                "mud",
                "compacted",
                "pebblestone",
                "wood",
                "woodchips",
            ],
        )
}

pub(super) fn is_wall(tags: &HashMap<String, String>) -> bool {
    let is = |key: &str, of: &[&str]| tags.get(key).is_some_and(|v| of.contains(&v.as_str()));
    is("man_made", &["embankment", "quay"]) || is("barrier", &["retaining_wall", "city_wall"])
}

/// The weirs drawn across the water, three blocks thick; none under `None`.
pub(super) fn weirs(elements: &[ProcessedElement], area: &XZBBox) -> Option<CoordinateBitmap> {
    let map = whole(area);
    let mut bits = vec![0u64; (map.width * map.height).div_ceil(64)];
    for element in elements {
        match element {
            ProcessedElement::Way(way) if way.tags.get("waterway").is_some_and(|w| w == "weir") => {
                stamp_line(&mut bits, &way.nodes, 1, &map, area);
            }
            _ => {}
        }
    }
    let mut out = CoordinateBitmap::new(area);
    for (w, &word) in bits.iter().enumerate() {
        for bit in (0..64).filter(|b| word >> b & 1 != 0) {
            let i = w * 64 + bit;
            out.set(
                map.min_x + (i % map.width) as i32,
                map.min_z + (i / map.width) as i32,
            );
        }
    }
    (!out.is_empty()).then_some(out)
}

/// Raises the weirs in `area` from the bed: the sill lies half a block under the water, which
/// stands as high on both sides of it.
pub(super) fn build_weirs(
    editor: &mut WorldEditor,
    ground: &Ground,
    origin: (i32, i32),
    field: &BigWaterField,
    weirs: &CoordinateBitmap,
    (x0, x1, z0, z1): (i32, i32, i32, i32),
) {
    for z in z0..=z1 {
        for x in x0..=x1 {
            if !weirs.contains(x, z) || field.dist_at(x, z) == 0 {
                continue;
            }
            let water = ground.water_level(XZPoint::new(x - origin.0, z - origin.1));
            if !editor.check_for_block_absolute(x, water, z, Some(&[WATER]), None) {
                continue;
            }
            let bed = (water - field.depth_at(x, z)).max(min_y() + 1);
            for y in bed..water {
                editor.set_block_absolute(STONE_BRICKS, x, y, z, Some(&[WATER]), None);
            }
            let sill = with_props(
                STONE_BRICK_SLAB,
                &[("type", "bottom"), ("waterlogged", "true")],
            );
            editor.set_block_with_properties_absolute(sill, x, water, z, Some(&[WATER]), None);
        }
    }
}

/// The whole of `area`, a cell a block.
pub(super) fn whole(area: &XZBBox) -> GridMap {
    GridMap {
        min_x: area.min_x(),
        min_z: area.min_z(),
        sx: 1.0,
        sz: 1.0,
        width: (area.max_x() - area.min_x() + 1) as usize,
        height: (area.max_z() - area.min_z() + 1) as usize,
        ox: 0.0,
        oz: 0.0,
    }
}

impl Quays {
    pub fn find(
        field: &BigWaterField,
        elements: &[ProcessedElement],
        area: &XZBBox,
        scale: f64,
        streets: impl Fn(i32, i32) -> bool,
        built_up: impl Fn(i32, i32) -> bool,
    ) -> Option<Self> {
        let map = whole(area);
        let index = |x: i32, z: i32| {
            area.min_x() <= x && x <= area.max_x() && area.min_z() <= z && z <= area.max_z()
        };
        let at = |x: i32, z: i32| (z - map.min_z) as usize * map.width + (x - map.min_x) as usize;

        // The dry columns beside water wide enough for a quay.
        let mut banks: Vec<(i32, i32)> = Vec::new();
        for (i, _) in field.dist.iter().enumerate().filter(|c| *c.1 == 0) {
            let x = field.min_x + (i % field.width) as i32;
            let z = field.min_z + (i / field.width) as i32;
            let beside = AROUND.iter().any(|(dx, dz)| {
                field.dist_at(x + dx, z + dz) > 0
                    && (1..=3).any(|k| field.dist_at(x + dx * k, z + dz * k) >= LEAST_REACH)
            });
            if beside && index(x, z) {
                banks.push((x, z));
            }
        }
        if banks.is_empty() {
            return None;
        }

        let words = (map.width * map.height).div_ceil(64);
        let mut houses = vec![0u64; words];
        let mut paving = vec![0u64; words];
        let mut green = vec![0u64; words];
        let mut walls = vec![0u64; words];
        for element in elements {
            let (tags, rings) = match element {
                ProcessedElement::Way(way) => {
                    if is_wall(&way.tags) {
                        stamp_line(&mut walls, &way.nodes, WALL_REACH, &map, area);
                    }
                    if over_water_half_width(way, scale).is_some() || is_bridge_way(way) {
                        continue;
                    }
                    if let Some(half) = land_line_half_width(way, scale) {
                        if is_laid(&way.tags) && way.tags.contains_key("highway") {
                            stamp_line(&mut paving, &way.nodes, half, &map, area);
                        }
                    }
                    let closed = is_ring_closed(&way.nodes);
                    let ring: Option<Vec<ProcessedNode>> = closed
                        .then(|| crate::clipping::clip_water_ring_to_bbox(&way.nodes, area))
                        .flatten();
                    (&way.tags, ring.into_iter().collect::<Vec<_>>())
                }
                ProcessedElement::Relation(rel)
                    if is_building(&rel.tags)
                        || is_green(&rel.tags)
                        || rel.tags.contains_key("highway") =>
                {
                    (&rel.tags, relation_rings(rel, area))
                }
                _ => continue,
            };
            if rings.is_empty() {
                continue;
            }
            let square = tags.contains_key("highway")
                && (tags.get("area").is_some_and(|v| v == "yes")
                    || tags.get("type").is_some_and(|v| v == "multipolygon"));
            if is_building(tags) {
                fill_rings(&mut houses, &rings, &map);
            } else if is_green(tags) {
                fill_rings(&mut green, &rings, &map);
            } else if square && is_laid(tags) {
                fill_rings(&mut paving, &rings, &map);
            }
        }

        let dry = |x: i32, z: i32| field.dist_at(x, z) == 0;
        let town = Town::count(&houses, &map, dry, &built_up);
        let get = |bits: &[u64], x: i32, z: i32| index(x, z) && get_bit(bits, at(x, z));
        let hard = |x: i32, z: i32| get(&houses, x, z) || get(&paving, x, z) || streets(x, z);
        let soft = |x: i32, z: i32| {
            index(x, z) && field.dist_at(x, z) == 0 && !hard(x, z) && !get(&green, x, z)
        };
        let width = |x: i32, z: i32| match town.share(x, z) {
            s if s >= TOWN_SHARE.1 => STRIP.1,
            s if s >= TOWN_SHARE.0 => STRIP.0,
            _ => 0,
        };

        let mut edge = CoordinateBitmap::new(area);
        let mut paved = CoordinateBitmap::new(area);
        // Steps from the water over open ground, then back from the paving it meets.
        let seeds = banks.iter().filter(|b| soft(b.0, b.1)).copied();
        let from_water = walk(seeds, STRIP.1, soft);
        let mut landings: Vec<(i32, i32)> = (from_water.keys())
            .filter(|(x, z)| AROUND.iter().any(|(dx, dz)| hard(x + dx, z + dz)))
            .copied()
            .collect();
        landings.sort_unstable();
        let back = walk(landings.into_iter(), STRIP.1, |x, z| {
            from_water.contains_key(&(x, z))
        });
        for (&(x, z), &steps) in &back {
            let across = from_water[&(x, z)] + steps - 1;
            if across <= width(x, z).min(STRIP.0) {
                paved.set(x, z);
            }
        }
        // A port's quay is by wide water: a stream through a town keeps its gardens.
        let wide = |b: &(i32, i32)| {
            AROUND.iter().any(|(dx, dz)| {
                (1..=CITY_WATER)
                    .any(|k| i32::from(field.dist_at(b.0 + dx * k, b.1 + dz * k)) >= 3 * CITY_WATER)
            })
        };
        let seeds = banks.iter().filter(|b| soft(b.0, b.1) && wide(b)).copied();
        for (&(x, z), &_steps) in &walk(seeds, CITY_STRIP, soft) {
            if built_up(x, z) && town.city(x, z) {
                paved.set(x, z);
            }
        }
        for &(x, z) in &banks {
            let street = paved.contains(x, z) || width(x, z) > 0 && hard(x, z);
            if street || get(&walls, x, z) {
                edge.set(x, z);
            }
        }
        // Even water along the wall, less where the channel is narrow.
        let feet = banks.iter().filter(|b| edge.contains(b.0, b.1));
        let feet = feet.flat_map(|&(x, z)| AROUND.map(|(dx, dz)| (x + dx, z + dz)));
        let wet = |x: i32, z: i32| field.dist_at(x, z) > 0;
        let foot = walk(feet.filter(|&(x, z)| wet(x, z)), FOOT_REACH, wet)
            .into_keys()
            .map(|cell| (cell, FOOT_DEPTH))
            .collect();
        Some(Self { edge, paved, foot })
    }
}

/// Lays the walls of the quays in `area`, from the bed beside them up to the ground.
pub(super) fn build_walls(
    editor: &mut WorldEditor,
    ground: &Ground,
    origin: (i32, i32),
    field: &BigWaterField,
    quays: &Quays,
    (x0, x1, z0, z1): (i32, i32, i32, i32),
) {
    for z in z0..=z1 {
        for x in x0..=x1 {
            if !quays.edge.contains(x, z) || field.edges.as_ref().is_some_and(|e| e.is_bank(x, z)) {
                continue;
            }
            let lowest = AROUND
                .iter()
                .map(|(dx, dz)| (x + dx, z + dz))
                .filter(|&(x, z)| field.dist_at(x, z) > 0)
                .map(|(x, z)| {
                    ground.water_level(XZPoint::new(x - origin.0, z - origin.1))
                        - field.depth_at(x, z)
                })
                .min();
            let Some(lowest) = lowest else { continue };
            let top = editor.get_ground_level(x, z);
            for y in lowest.max(min_y() + 1)..=top {
                editor.set_block_absolute(STONE_BRICKS, x, y, z, Some(NATURAL), None);
            }
            // No grass stands on the stone.
            if editor.check_for_block_absolute(x, top, z, Some(&[STONE_BRICKS]), None) {
                for y in top + 1..=top + 2 {
                    let plants = crate::ground_decoration::LOOSE_PLANTS;
                    if editor.get_block_absolute(x, y, z).is_some() {
                        editor.set_block_absolute(AIR, x, y, z, Some(plants), None);
                    }
                }
            }
        }
    }
}

/// Ground a wall replaces; nothing built, and no paving.
pub(super) const NATURAL: &[Block] = &[
    GRASS_BLOCK,
    DIRT,
    COARSE_DIRT,
    PODZOL,
    MOSS_BLOCK,
    MUD,
    SAND,
    GRAVEL,
    CLAY,
    SANDSTONE,
    STONE,
    ANDESITE,
    DIORITE,
    GRANITE,
    DEEPSLATE,
    TUFF,
    COAL_ORE,
    IRON_ORE,
    COPPER_ORE,
    GOLD_ORE,
    REDSTONE_ORE,
    LAPIS_ORE,
];

/// Steps from `seeds`, 1 at a seed, over the cells `open` lets through, up to `most`.
fn walk(
    seeds: impl Iterator<Item = (i32, i32)>,
    most: i32,
    open: impl Fn(i32, i32) -> bool,
) -> FnvHashMap<(i32, i32), i32> {
    let mut steps: FnvHashMap<(i32, i32), i32> = FnvHashMap::default();
    let mut front: Vec<(i32, i32)> = Vec::new();
    for cell in seeds {
        if steps.insert(cell, 1).is_none() {
            front.push(cell);
        }
    }
    for step in 2..=most {
        let mut next = Vec::new();
        for &(x, z) in &front {
            for (dx, dz) in AROUND {
                let cell = (x + dx, z + dz);
                if !steps.contains_key(&cell) && open(cell.0, cell.1) {
                    steps.insert(cell, step);
                    next.push(cell);
                }
            }
        }
        front = next;
    }
    steps
}

/// How much of the ground stands under buildings, by world cell.
struct Town {
    x0: i32,
    z0: i32,
    width: i32,
    /// Dry columns under a building, all of them, and those the land cover calls built up.
    built: Vec<(u32, u32, u32)>,
}

impl Town {
    fn count(
        houses: &[u64],
        map: &GridMap,
        dry: impl Fn(i32, i32) -> bool,
        built_up: impl Fn(i32, i32) -> bool,
    ) -> Self {
        let cell = |v: i32| v.div_euclid(TOWN_CELL);
        let (x0, z0) = (cell(map.min_x), cell(map.min_z));
        let width = cell(map.min_x + map.width as i32 - 1) - x0 + 1;
        let height = cell(map.min_z + map.height as i32 - 1) - z0 + 1;
        let mut built = vec![(0, 0, 0); (width * height) as usize];
        for i in 0..map.width * map.height {
            let x = map.min_x + (i % map.width) as i32;
            let z = map.min_z + (i / map.width) as i32;
            if dry(x, z) {
                let c = &mut built[((cell(z) - z0) * width + cell(x) - x0) as usize];
                c.0 += u32::from(get_bit(houses, i));
                c.1 += 1;
                c.2 += u32::from(built_up(x, z));
            }
        }
        Self {
            x0,
            z0,
            width,
            built,
        }
    }

    /// The columns around, as `built` has them.
    fn around(&self, x: i32, z: i32) -> (u32, u32, u32) {
        let (cx, cz) = (
            x.div_euclid(TOWN_CELL) - self.x0,
            z.div_euclid(TOWN_CELL) - self.z0,
        );
        let height = self.built.len() as i32 / self.width.max(1);
        let mut sum = (0, 0, 0);
        for j in (cz - TOWN_REACH).max(0)..=(cz + TOWN_REACH).min(height - 1) {
            for i in (cx - TOWN_REACH).max(0)..=(cx + TOWN_REACH).min(self.width - 1) {
                let c = self.built[(j * self.width + i) as usize];
                sum = (sum.0 + c.0, sum.1 + c.1, sum.2 + c.2);
            }
        }
        sum
    }

    fn share(&self, x: i32, z: i32) -> f64 {
        let (houses, dry, _) = self.around(x, z);
        f64::from(houses) / f64::from(dry.max(1))
    }

    /// Whether the land around is a city's, and holds a house at all.
    fn city(&self, x: i32, z: i32) -> bool {
        let (houses, dry, city) = self.around(x, z);
        houses > 0 && f64::from(city) >= CITY_SHARE * f64::from(dry.max(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coordinate_system::geographic::LLBBox;
    use crate::osm_parser::ProcessedWay;

    fn way(id: u64, tags: &[(&str, &str)], points: &[(i32, i32)]) -> ProcessedElement {
        let node = |(k, &(x, z)): (usize, &(i32, i32))| ProcessedNode {
            id: if k + 1 == points.len() && points[0] == points[k] {
                id * 100
            } else {
                id * 100 + k as u64
            },
            tags: Default::default(),
            x,
            z,
        };
        ProcessedElement::Way(ProcessedWay {
            id,
            nodes: points.iter().enumerate().map(node).collect(),
            tags: tags
                .iter()
                .map(|&(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        })
    }

    /// Water from z = 100 to 130, a street 5 blocks north of it, and houses along the street
    /// where x is under 120. South of it a wall stands at the water from x = 0 to 60.
    fn quays(more: Option<ProcessedElement>) -> (BigWaterField, Quays) {
        quays_with(more, |_, _| false)
    }

    fn quays_with(
        more: Option<ProcessedElement>,
        built_up: impl Fn(i32, i32) -> bool,
    ) -> (BigWaterField, Quays) {
        let area = XZBBox::rect_from_xz_lengths(400.0, 200.0).unwrap();
        let mut field = BigWaterField::empty();
        (field.width, field.height) = (401, 201);
        field.dist = (0..401 * 201)
            .map(|i| match i / 401 {
                z @ 100..=130 => (3 * (z - 99).min(131 - z)) as u8,
                _ => 0,
            })
            .collect();
        field.depth = field.dist.iter().map(|&d| d / 3).collect();
        let mut elements = vec![
            way(1, &[("highway", "residential")], &[(0, 92), (400, 92)]),
            way(2, &[("barrier", "retaining_wall")], &[(0, 132), (60, 132)]),
        ];
        for k in 0..6u64 {
            let x = k as i32 * 20;
            let ring = [(x, 30), (x + 18, 30), (x + 18, 85), (x, 85), (x, 30)];
            elements.push(way(10 + k, &[("building", "yes")], &ring));
        }
        elements.extend(more);
        let quays = Quays::find(&field, &elements, &area, 1.0, |_, _| false, built_up).unwrap();
        (field, quays)
    }

    #[test]
    fn a_town_street_by_the_water_gets_a_paved_quay_and_a_country_road_none() {
        let (_, quays) = quays(None);
        assert!(
            (96..=99).all(|z| quays.paved.contains(60, z)),
            "up to the street"
        );
        assert!(quays.edge.contains(60, 99) && !quays.edge.contains(60, 98));
        assert!(
            (94..=99).all(|z| !quays.paved.contains(350, z)),
            "no houses there"
        );
        assert!(!quays.edge.contains(350, 99));
        // The mapped wall is an edge, and paves nothing.
        assert!(quays.edge.contains(30, 131) && !quays.paved.contains(30, 131));
        assert!(!quays.edge.contains(200, 131));
        // Even water at the foot of both.
        assert!(quays.foot.contains_key(&(60, 100)) && quays.foot.contains_key(&(60, 107)));
        assert!(!quays.foot.contains_key(&(60, 112)) && !quays.foot.contains_key(&(350, 100)));
    }

    #[test]
    fn a_port_with_few_houses_has_paved_quays_and_a_village_shore_does_not() {
        let shed = [(300, 145), (310, 145), (310, 155), (300, 155), (300, 145)];
        let shed = || Some(way(41, &[("building", "yes")], &shed));
        let (_, port) = quays_with(shed(), |_, _| true);
        assert!((131..=144).all(|z| port.paved.contains(280, z)));
        assert!(port.edge.contains(280, 131) && !port.paved.contains(280, 146));
        let (_, village) = quays_with(shed(), |x, z| (x / 10 + z / 10) % 2 == 0);
        assert!((131..=144).all(|z| !village.paved.contains(280, z)));
    }

    #[test]
    fn a_weir_lies_across_the_water_just_under_its_surface() {
        let area = XZBBox::rect_from_xz_lengths(200.0, 200.0).unwrap();
        let weir = way(5, &[("waterway", "weir")], &[(50, 95), (50, 135)]);
        let weirs = weirs(&[weir], &area).unwrap();
        assert!((49..=51).all(|x| weirs.contains(x, 110)));
        assert!(!weirs.contains(52, 110) && !weirs.contains(50, 140));
        assert!(super::weirs(&[], &area).is_none());

        let (field, _) = quays(None);
        let llbbox = LLBBox::new(54.6, 9.9, 54.61, 9.91).unwrap();
        let mut editor = WorldEditor::new("/dev/null/unused".into(), &area, llbbox);
        let ground = Ground::new_flat(0);
        for z in [90, 110] {
            editor.set_block_absolute(WATER, 50, 0, z, None, None);
        }
        build_weirs(
            &mut editor,
            &ground,
            (0, 0),
            &field,
            &weirs,
            (0, 100, 0, 150),
        );
        let is = |z: i32, b: Block| editor.check_for_block_absolute(50, 0, z, Some(&[b]), None);
        assert!(is(110, STONE_BRICK_SLAB));
        assert!(
            is(90, WATER) && !is(120, STONE_BRICK_SLAB),
            "only in the water"
        );
    }

    #[test]
    fn a_mapped_lawn_by_the_water_stays_a_lawn() {
        let lawn = [(40, 94), (80, 94), (80, 101), (40, 101), (40, 94)];
        let (_, quays) = quays(Some(way(3, &[("landuse", "grass")], &lawn)));
        assert!((95..=99).all(|z| !quays.paved.contains(60, z)));
        assert!(!quays.edge.contains(60, 99) && quays.edge.contains(20, 99));
    }
}
