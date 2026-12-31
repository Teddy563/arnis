//! Streets by country (`--regional-style on`): the side of traffic, the colour and rhythm of the
//! lines, calm asphalt and pavements, unpaved side streets, lamps, and the poles and wires no
//! map shows. The table is `assets/regional/streets.tsv`; a tag on the map wins over it.
//!
//! What a road looks like is settled by the parser, from the whole road before the area cuts it,
//! and travels as tags (`ROAD_TAG`, `POLES_TAG`, `LAMPS_TAG`), so the pieces of a One World
//! agree. Without the option no road carries them and everything here stays out of the way.

use super::connected_blocks::place_connected;
use super::guide_signs::Style;
use super::highways::{highway_block_range, is_carriageway, laid_in_stones};
use super::railways::lays_track;
use crate::block_definitions::*;
use crate::bresenham::bresenham_line;
use crate::coordinate_system::cartesian::{XZBBox, XZPoint};
use crate::coordinate_system::geographic::LLBBox;
use crate::country::{like, of_place};
use crate::element_processing::surfaces::CYCLE_TAG;
use crate::floodfill_cache::CoordinateBitmap;
use crate::land_cover::geo_coord_hash;
use crate::osm_parser::{way_touches_rect, ProcessedElement, ProcessedNode, ProcessedWay};
use crate::projection::{ProjectionKind, ProjectionSpec};
use crate::regional_style::{town_distance, RegionalStyle};
use crate::world_editor::WorldEditor;
use fnv::FnvHashMap;
use once_cell::sync::Lazy;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};

/// Country and kind of place of a road: `RO v`, `t` in a town and `c` in its middle.
const ROAD_TAG: &str = "arnis:road";
/// The side traffic keeps to, also where the table has no row for the place.
const SIDE_TAG: &str = "arnis:side";
/// Where a street's poles may stand, as `x,z,px,pz` on its middle line with the way to its side.
const POLES_TAG: &str = "arnis:poles";
/// The same for the lamps of a lit way.
const LAMPS_TAG: &str = "arnis:lamps";
/// A pole of this module: material, height, arm and lamp.
const POLE_TAG: &str = "arnis:pole";
const HIGH_VOLTAGE: &str = " 0 0 high";
/// How far either side of the middle a line's two wires run.
const WIRES_TAG: &str = "arnis:wires";

// ---------- the table ----------

type Shares<T> = Vec<(T, u32)>;

struct Street {
    code: &'static str,
    #[allow(dead_code)] // the table carries it for every country; only the tests read it
    centre: u8,
    #[allow(dead_code)] // the table carries it for every country; only the tests read it
    edge: u8,
    #[allow(dead_code)] // the table carries it for every country; only the tests read it
    dash_town: (f64, f64),
    #[allow(dead_code)] // the table carries it for every country; only the tests read it
    dash_country: (f64, f64),
    pavement: Shares<Block>,
    kerb: Option<[Block; 2]>,
    village: Shares<&'static str>,
    town: Shares<&'static str>,
    earth: &'static str,
    wires: u32,
    pole: Shares<&'static str>,
    height: i32,
    spacing: f64,
    onpole: u32,
    lamp: Shares<&'static str>,
}

static TABLE: Lazy<Vec<Street>> = Lazy::new(|| {
    include_str!("../../assets/regional/streets.tsv")
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
        .filter_map(|line| {
            let row = parse_row(line);
            if row.is_none() {
                eprintln!("Warning: a row of the street table does not read: {line}");
            }
            row
        })
        .collect()
});

fn parse_row(line: &'static str) -> Option<Street> {
    let mut f = line.split('\t');
    let mut next = || f.next();
    fn shares(field: &'static str) -> Option<Shares<&'static str>> {
        field
            .split(',')
            .filter(|f| *f != "-")
            .map(|f| {
                f.split_once(':')
                    .and_then(|(k, w)| Some((k, w.parse().ok()?)))
            })
            .collect()
    }
    fn dash(field: &str) -> Option<(f64, f64)> {
        let (on, off) = field.split_once('/')?;
        Some((on.parse().ok()?, off.parse().ok()?))
    }
    Some(Street {
        code: next()?,
        centre: *next()?.as_bytes().first()?,
        edge: *next()?.as_bytes().first()?,
        dash_town: dash(next()?)?,
        dash_country: dash(next()?)?,
        pavement: shares(next()?)?
            .into_iter()
            .map(|(name, w)| Some((paving(name)?, w)))
            .collect::<Option<_>>()?,
        // Not the blocks of the lines: the ground pass reads those as road.
        kerb: match next()? {
            "bw" => Some([BLACK_CONCRETE, QUARTZ_BLOCK]),
            "yb" => Some([BLACK_CONCRETE, YELLOW_TERRACOTTA]),
            "rw" => Some([RED_TERRACOTTA, QUARTZ_BLOCK]),
            "yg" => Some([LIGHT_GRAY_CONCRETE, YELLOW_TERRACOTTA]),
            _ => None,
        },
        village: shares(next()?)?,
        town: shares(next()?)?,
        earth: next()?,
        wires: next()?.parse().ok()?,
        pole: shares(next()?)?,
        height: next()?.parse().ok()?,
        spacing: next()?.parse().ok()?,
        onpole: next()?.parse().ok()?,
        lamp: shares(next()?)?,
    })
}

fn paving(name: &str) -> Option<Block> {
    Some(match name {
        "light_gray_concrete_powder" => LIGHT_GRAY_CONCRETE_POWDER,
        "andesite" => ANDESITE,
        "smooth_stone" => SMOOTH_STONE,
        "polished_andesite" => POLISHED_ANDESITE,
        "calcite" => CALCITE,
        "stone_bricks" => STONE_BRICKS,
        "bricks" => BRICK,
        "polished_granite" => POLISHED_GRANITE,
        _ => return None,
    })
}

/// The row of a country, or of the one a territory follows.
fn street(code: &str) -> Option<usize> {
    let row = |code: &str| TABLE.binary_search_by(|s| s.code.cmp(code)).ok();
    row(code).or_else(|| row(like(code)?))
}

/// One of the shares by a hash, None for what they leave of 100.
fn pick<T: Copy>(shares: &[(T, u32)], hash: u64) -> Option<T> {
    let mut roll = (hash % 100) as u32;
    for &(value, weight) in shares {
        if roll < weight {
            return Some(value);
        }
        roll -= weight;
    }
    None
}

/// [`pick`] among all of them, whatever they add up to.
fn choose<T: Copy>(shares: &[(T, u32)], hash: u64) -> Option<T> {
    let total: u32 = shares.iter().map(|s| s.1).sum();
    let mut roll = (hash % u64::from(total.max(1))) as u32;
    shares.iter().find_map(|&(value, weight)| {
        let hit = roll < weight;
        roll = roll.saturating_sub(weight);
        hit.then_some(value)
    })
}

fn mix(h: u64) -> u64 {
    super::area_layout::mix(h.wrapping_add(0x9E37_79B9_7F4A_7C15))
}

/// The seed of the quarter around a place: cells of `size` blocks with uneven borders.
fn quarter(x: i32, z: i32, size: i32) -> u64 {
    let (cx, cz) = (x.div_euclid(size), z.div_euclid(size));
    let mut best = (i64::MAX, 0);
    for gx in cx - 1..=cx + 1 {
        for gz in cz - 1..=cz + 1 {
            let h = mix(crate::deterministic_rng::seeded_v2(geo_coord_hash(gx, gz)));
            let at = |g: i32, h: u64| i64::from(g) * i64::from(size) + (h % size as u64) as i64;
            let (dx, dz) = (at(gx, h) - i64::from(x), at(gz, h >> 32) - i64::from(z));
            best = best.min((dx * dx + dz * dz, h));
        }
    }
    mix(best.1)
}

// ---------- the option, and the streets by place ----------

// Process-wide like `surfaces::PATCHES`: the parser and the surfaces are not handed the options.
static ON: AtomicBool = AtomicBool::new(false);

pub(crate) fn switch(style: RegionalStyle) {
    ON.store(style == RegionalStyle::On, Ordering::Relaxed);
}

pub(crate) fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// Country and kind of place by cells of the world's own grid, asked once each.
pub(crate) struct Places {
    geo: Box<dyn Fn(f64, f64) -> (f64, f64)>,
    scale: f64,
    known: FnvHashMap<(i32, i32), (Option<&'static str>, f64)>,
    facts: Facts,
}

const PLACE_CELL: i32 = 128;

impl Places {
    /// None without `--regional-style on`.
    pub(crate) fn new(spec: &ProjectionSpec, llbbox: &LLBBox, xzbbox: &XZBBox) -> Option<Self> {
        if !on() {
            return None;
        }
        let geo: Box<dyn Fn(f64, f64) -> (f64, f64)> = match spec.kind {
            ProjectionKind::WebMercator => {
                let p = spec.mercator(llbbox);
                Box::new(move |x, z| (p.lat_for_z(z), p.lon_for_x(x)))
            }
            ProjectionKind::Local => {
                let (lo, hi) = (llbbox.min(), llbbox.max());
                let (x0, z0) = (f64::from(xzbbox.min_x()), f64::from(xzbbox.min_z()));
                let w = (f64::from(xzbbox.max_x()) - x0).max(1.0);
                let h = (f64::from(xzbbox.max_z()) - z0).max(1.0);
                Box::new(move |x, z| {
                    (
                        hi.lat() - (z - z0) / h * (hi.lat() - lo.lat()),
                        lo.lng() + (x - x0) / w * (hi.lng() - lo.lng()),
                    )
                })
            }
        };
        Some(Self::with(geo, spec.scale, &spec.clip_bbox(xzbbox)))
    }

    fn with(geo: Box<dyn Fn(f64, f64) -> (f64, f64)>, scale: f64, area: &XZBBox) -> Self {
        Self {
            geo,
            scale,
            known: FnvHashMap::default(),
            facts: Facts::new(area, scale),
        }
    }

    /// Takes in a node of the map, also one past the area.
    pub(crate) fn node(&mut self, node: &ProcessedNode) {
        let tag = |k: &str| node.tags.get(k).map(String::as_str);
        if tag("power") == Some("pole") {
            self.facts.mapped.add(node.x, node.z);
        } else if tag("highway") == Some("street_lamp") {
            self.facts.lamps.add(node.x, node.z);
        }
    }

    /// Takes in a whole way of the map, also one past the area, and marks it if it is a road.
    pub(crate) fn way(
        &mut self,
        tags: &mut HashMap<String, String>,
        id: u64,
        nodes: &[ProcessedNode],
    ) {
        self.mark_road(tags, id, nodes);
        self.facts.way(tags, id, nodes, self.scale);
    }

    /// Takes in the outlines of an area mapped as a relation.
    pub(crate) fn relation<'a>(
        &mut self,
        tags: &HashMap<String, String>,
        ways: impl Iterator<Item = &'a [ProcessedNode]>,
    ) {
        if tags.contains_key("building") || is_water(tags) {
            for nodes in ways {
                self.facts.outline(tags, nodes);
            }
        }
    }

    /// Adds the poles and wires that reach the area, once all of the map is taken in.
    pub(crate) fn finish(self, elements: &mut Vec<ProcessedElement>, area: &XZBBox) {
        self.facts.pave_lanes(elements, self.scale);
        self.facts.add_poles(elements, area, self.scale);
        self.facts.add_avenues(elements, area, self.scale);
        plain_paths(elements);
    }

    fn at(&mut self, x: i32, z: i32) -> (Option<&'static str>, f64) {
        let (cx, cz) = (x.div_euclid(PLACE_CELL), z.div_euclid(PLACE_CELL));
        let geo = &self.geo;
        *self.known.entry((cx, cz)).or_insert_with(|| {
            let mid = |c: i32| (f64::from(c) + 0.5) * f64::from(PLACE_CELL);
            // A Mini Earth's blocks say nothing about the country: the real place under them does.
            let (lat, lon) = crate::mini_earth::place_at(mid(cx) as i32, mid(cz) as i32)
                .unwrap_or_else(|| geo(mid(cx), mid(cz)));
            (of_place(lat, lon), town_distance(lat, lon).0)
        })
    }

    /// Leaves on a cycle path, or a street with painted lanes, the paint its country lays.
    /// What the map says of the colour is weighed where the blocks are chosen, and wins.
    fn mark_cycleway(&mut self, tags: &mut HashMap<String, String>, nodes: &[ProcessedNode]) {
        if nodes.is_empty() {
            return;
        }
        let mid = &nodes[nodes.len() / 2];
        let (country, _) = self.at(mid.x, mid.z);
        let paint = cycle_country(country);
        tags.insert(CYCLE_TAG.to_string(), paint.to_string());
    }

    /// Leaves on a road what it takes from its country and where its poles and lamps go, from
    /// the whole road.
    fn mark_road(&mut self, tags: &mut HashMap<String, String>, id: u64, nodes: &[ProcessedNode]) {
        let Some(highway) = tags.get("highway").cloned() else {
            return;
        };
        let lanes = tags.iter().any(|(k, v)| {
            k.starts_with("cycleway") && matches!(v.as_str(), "lane" | "opposite_lane")
        });
        if highway == "cycleway" || lanes {
            self.mark_cycleway(tags, nodes);
        }
        let lit = tags.get("lit").map(String::as_str) == Some("yes");
        if nodes.len() < 2 || !(lit || is_carriageway(&highway)) {
            return;
        }
        let mid = &nodes[nodes.len() / 2];
        let (Some(code), town) = self.at(mid.x, mid.z) else {
            return;
        };
        // By the place's own code: the American Virgin Islands have the streets of the United
        // States and drive on the left.
        let left = Style::for_country(Some(code), false).drives_on_left();
        let side = if left { "left" } else { "right" };
        tags.insert(SIDE_TAG.to_string(), side.to_string());
        let Some(at) = street(code) else {
            return;
        };
        let row = &TABLE[at];
        let place = match town {
            d if d < 0.25 => 'c',
            d if d < 1.0 => 't',
            _ => 'v',
        };
        tags.insert(ROAD_TAG.to_string(), format!("{} {place}", row.code));

        if let Some(surface) = village_lane(row, place, &highway, tags) {
            tags.insert("surface".to_string(), surface.to_string());
        }

        // The pieces of one street go together, by its name within a quarter.
        let own = tags.get("name").map_or(id, |n| {
            n.bytes()
                .fold(quarter(mid.x, mid.z, self.blocks(1500.0)), |h, b| {
                    mix(h ^ u64::from(b))
                })
        });
        if let Some(surface) = untagged_surface(row, place, town > REMOTE, &highway, tags, own) {
            tags.insert("surface".to_string(), surface.to_string());
        }
        if lit {
            let mut spots = along(nodes, 25.0 * self.scale, 1.0);
            // One side, then the other.
            for s in spots.iter_mut().skip(1).step_by(2) {
                (s[2], s[3]) = (-s[2], -s[3]);
            }
            tags.insert(LAMPS_TAG.to_string(), write_spots(&spots));
        }
        if has_poles(row, place, &highway, tags)
            && mix(quarter(mid.x, mid.z, self.blocks(700.0)) ^ 0x71) % 100 < u64::from(row.wires)
        {
            let (first, last) = (&nodes[0], &nodes[nodes.len() - 1]);
            // The same side of the world for the next street in line, whichever way it is drawn.
            let forward = (last.x - first.x, last.z - first.z) >= (0, 0);
            let spots = along(
                nodes,
                row.spacing * self.scale,
                if forward { 1.0 } else { -1.0 },
            );
            tags.insert(POLES_TAG.to_string(), write_spots(&spots));
        }
    }

    fn blocks(&self, metres: f64) -> i32 {
        (metres * self.scale).round().max(1.0) as i32
    }
}

/// How many times as far from a town as the town reaches a village lies in the countryside,
/// where the lanes the map has no surface for are the ones nobody paved.
const REMOTE: f64 = 4.0;

/// Least percent of a country's untagged village lanes without asphalt for its remote
/// villages to have none.
const UNPAVED_FROM: u32 = 40;

impl Street {
    fn earthen(&self) -> bool {
        self.town
            .iter()
            .filter(|(k, _)| *k == "earth")
            .map(|(_, n)| n)
            .sum::<u32>()
            >= EARTHEN_FROM
    }
    fn unpaved_villages(&self) -> bool {
        let bare = |k: &str| matches!(k, "gravel" | "earth");
        self.village
            .iter()
            .filter(|(k, _)| bare(k))
            .map(|(_, w)| w)
            .sum::<u32>()
            >= UNPAVED_FROM
    }
}

/// What a side street without a surface on the map is laid in, None for asphalt. `remote`
/// for a village far from any town.
fn untagged_surface(
    row: &Street,
    place: char,
    remote: bool,
    highway: &str,
    tags: &HashMap<String, String>,
    hash: u64,
) -> Option<&'static str> {
    let minor = matches!(highway, "residential" | "unclassified" | "living_street");
    let speed = tags
        .get("maxspeed")
        .and_then(|v| v.split(' ').next()?.parse::<i32>().ok());
    // Marks of a made road, whatever its surface.
    let made = [
        "surface",
        "smoothness",
        "tracktype",
        "lanes",
        "lane_markings",
        "bridge",
        "tunnel",
    ]
    .iter()
    .any(|k| tags.contains_key(*k))
        || speed.is_some_and(|v| v >= 60)
        || tags.keys().any(|k| k.starts_with("parking:"))
        || tags
            .iter()
            .any(|(k, v)| k.starts_with("sidewalk") && !matches!(v.as_str(), "no" | "none"));
    let remote = remote && row.unpaved_villages();
    // The lanes to its houses and barns too.
    let yard = remote && highway == "service" && !tags.contains_key("service");
    if !(minor || yard) || made || place == 'c' {
        return None;
    }
    if remote && row.earth == "brown" {
        return Some("arnis:gravel_and_earth");
    }
    if yard {
        return None;
    }
    let shares = if place == 'v' {
        &row.village
    } else {
        &row.town
    };
    Some(match pick(shares, mix(hash ^ 0x5F))? {
        "gravel" if place == 'v' && row.earth != "red" => "arnis:gravel_and_earth",
        "gravel" => "gravel",
        "setts" => "sett",
        "bricks" => "bricks",
        "concrete" => "arnis:concrete",
        _ => match row.earth {
            "red" => "arnis:red_earth",
            "pale" => "arnis:pale_earth",
            _ => "arnis:earth",
        },
    })
}

/// What a village lane mapped as gravel or, where lanes are seldom paved, as cobbles is laid
/// in: it is as much earth as stone.
fn village_lane(
    row: &Street,
    place: char,
    highway: &str,
    tags: &HashMap<String, String>,
) -> Option<&'static str> {
    if place != 'v' || row.earth == "red" || raised(tags) {
        return None;
    }
    let lane = !matches!(highway, "trunk" | "primary" | "secondary");
    match tags.get("surface")?.as_str() {
        "gravel" | "fine_gravel" | "compacted" => Some("arnis:gravel_and_earth"),
        "cobblestone" | "unhewn_cobblestone" if lane && row.unpaved_villages() => {
            Some("arnis:cobbles_and_earth")
        }
        _ => None,
    }
}

/// The blocks of a surface only the regional style gives.
pub(crate) fn surface(name: &str) -> Option<&'static [Block]> {
    Some(match name {
        "arnis:earth" => &[COARSE_DIRT],
        "arnis:red_earth" => &[TERRACOTTA],
        "arnis:pale_earth" => &[SMOOTH_SANDSTONE],
        // Pale dry earth, near the gravel's own tone, so that the two do not lie in patches.
        "arnis:gravel_and_earth" => &[DRIPSTONE_BLOCK, GRAVEL],
        "arnis:cobbles_and_earth" => &[DRIPSTONE_BLOCK, GRAVEL, COBBLESTONE],
        // Lanes of poured concrete, a step darker than the pavements.
        "arnis:concrete" => &[ANDESITE],
        _ => return None,
    })
}

/// Whether a road or a track runs over the ground, as the generator builds it: on a bridge, or
/// on a layer above without a word of one.
fn raised(tags: &HashMap<String, String>) -> bool {
    is_set(tags, "bridge")
        || tags
            .get("layer")
            .is_some_and(|l| l.trim().parse::<f64>().is_ok_and(|l| l > 0.0))
}

fn has_poles(row: &Street, place: char, highway: &str, tags: &HashMap<String, String>) -> bool {
    let street = match highway {
        "residential" | "unclassified" | "tertiary" | "living_street" => true,
        // The main road of a village is its main street.
        "secondary" | "primary" => place == 'v',
        _ => false,
    };
    // Overhead lines reach into the middle of the towns only in Japan.
    street
        && (place != 'c' || row.code == "JP")
        && !raised(tags)
        && !["tunnel", "covered", "indoor", "area"]
            .iter()
            .any(|k| is_set(tags, k))
}

/// How far from a lane's middle its houses stand at most, in metres, where it is one of an old
/// town or village: front gardens put a newer street's houses further off.
const LANE_REACH: i32 = 7;

/// A side street of one lane whose surface neither the map nor the country's table gives.
fn unsurfaced_lane(highway: &str, tags: &HashMap<String, String>) -> bool {
    let lane = matches!(highway, "residential" | "unclassified" | "living_street")
        // A service way with no kind is an alley as often as not.
        || highway == "service" && !tags.contains_key("service");
    lane && tags.contains_key(ROAD_TAG)
        && !["surface", "tracktype", "bridge", "tunnel", "area"]
            .iter()
            .any(|k| tags.contains_key(*k))
        && tags
            .get("lanes")
            .is_none_or(|l| l.trim().parse::<u32>().is_ok_and(|l| l < 2))
}

/// Spots every `step` or so along a line, half a step off its ends, so that the lines that
/// meet there keep the distance too. `side` 1 gives the right of the line, -1 the left.
fn along(nodes: &[ProcessedNode], step: f64, side: f64) -> Vec<[i32; 4]> {
    let legs: Vec<(f64, f64, f64, f64, f64)> = nodes
        .windows(2)
        .filter_map(|w| {
            let (dx, dz) = (f64::from(w[1].x - w[0].x), f64::from(w[1].z - w[0].z));
            let len = dx.hypot(dz);
            (len > 0.0).then(|| {
                (
                    f64::from(w[0].x),
                    f64::from(w[0].z),
                    dx / len,
                    dz / len,
                    len,
                )
            })
        })
        .collect();
    let total: f64 = legs.iter().map(|l| l.4).sum();
    let count = (total / step.max(1.0)).round() as usize;
    let mut out = Vec::with_capacity(count);
    let (mut leg, mut before) = (0, 0.0);
    for i in 0..count {
        let at = (i as f64 + 0.5) * total / count as f64;
        while leg + 1 < legs.len() && before + legs[leg].4 < at {
            before += legs[leg].4;
            leg += 1;
        }
        let (x, z, ux, uz, _) = legs[leg];
        let d = at - before;
        let round = |v: f64| v.round() as i32;
        out.push([
            round(x + ux * d),
            round(z + uz * d),
            round(-uz * side * 100.0),
            round(ux * side * 100.0),
        ]);
    }
    out
}

fn write_spots(spots: &[[i32; 4]]) -> String {
    let words: Vec<String> = spots
        .iter()
        .map(|s| s.map(|v| v.to_string()).join(","))
        .collect();
    words.join(" ")
}

fn read_spots(tag: &str) -> Vec<[i32; 4]> {
    tag.split(' ')
        .filter_map(|word| {
            let mut n = word.split(',').map(|v| v.parse().ok());
            Some([n.next()??, n.next()??, n.next()??, n.next()??])
        })
        .collect()
}

/// The cell `far` blocks from a spot's middle line, to its side.
fn beside(&[x, z, px, pz]: &[i32; 4], far: i32) -> (i32, i32) {
    let off = |p: i32| (f64::from(p * far) / 100.0).round() as i32;
    (x + off(px), z + off(pz))
}

// ---------- lines on the road ----------

fn road(tags: &HashMap<String, String>) -> Option<(&'static Street, char)> {
    let (code, place) = tags.get(ROAD_TAG)?.split_once(' ')?;
    Some((&TABLE[street(code)?], place.chars().next()?))
}

/// Whether a road lies in a town's centre (`c`), in a town (`t`) or out of it (`v`); None
/// without the option.
pub(crate) fn place(tags: &HashMap<String, String>) -> Option<char> {
    road(tags).map(|(_, place)| place)
}

/// Whether traffic keeps left on this road; None without the option.
pub(crate) fn drives_on_left(tags: &HashMap<String, String>) -> Option<bool> {
    tags.get(SIDE_TAG).map(|side| side == "left")
}

/// The line between opposing traffic.
#[cfg(test)]
pub(crate) struct Centre {
    pub block: Block,
    pub solid: bool,
    pub double: bool,
}

#[cfg(test)]
pub(crate) fn centre(tags: &HashMap<String, String>, highway: &str, lanes: i32) -> Option<Centre> {
    let (row, place) = road(tags)?;
    let main = lanes >= 4 || matches!(highway, "trunk" | "primary" | "secondary");
    let (yellow, solid, double) = match row.centre {
        b'D' => (true, true, true),
        b'T' => (true, main, main),
        b'Y' => (true, lanes >= 4, lanes >= 4),
        b'M' => (lanes >= 4, lanes >= 4, false),
        b'H' => (highway == "trunk" || place == 'v', lanes >= 4, false),
        _ => (false, lanes >= 4, false),
    };
    let block = if yellow {
        YELLOW_CONCRETE
    } else {
        WHITE_CONCRETE
    };
    Some(Centre {
        block,
        solid,
        double,
    })
}

/// The line at the carriageway's side; `inner` on the left of a one-way road.
#[cfg(test)]
pub(crate) fn edge(tags: &HashMap<String, String>, inner: bool) -> Option<Block> {
    let (row, _) = road(tags)?;
    let yellow = match row.edge {
        b'Y' => true,
        b'L' => inner,
        _ => false,
    };
    Some(if yellow {
        YELLOW_CONCRETE
    } else {
        WHITE_CONCRETE
    })
}

/// From this share of earth among the minor streets of its towns a country has little paint
/// on its side roads, and its streets no pavement but trodden earth.
const EARTHEN_FROM: u32 = 50;

/// A paved street outside a town's centre with earth along its asphalt.
fn worn_sides(tags: &HashMap<String, String>) -> bool {
    road(tags).is_some_and(|(row, place)| place != 'c' && row.earthen()) && !unpainted(tags)
}

/// One of them the map gives no pavement, so it has none.
pub(crate) fn earth_edged(tags: &HashMap<String, String>) -> bool {
    worn_sides(tags)
        && ![
            "sidewalk",
            "sidewalk:both",
            "sidewalk:left",
            "sidewalk:right",
        ]
        .iter()
        .any(|k| {
            tags.get(*k)
                .is_some_and(|v| !matches!(v.as_str(), "no" | "none"))
        })
}

/// A road of earth or gravel, which nobody paints.
pub(crate) fn unpainted(tags: &HashMap<String, String>) -> bool {
    tags.contains_key(ROAD_TAG)
        && tags.get("surface").is_some_and(|s| {
            matches!(
                s.as_str(),
                "unpaved"
                    | "gravel"
                    | "fine_gravel"
                    | "pebblestone"
                    | "compacted"
                    | "dirt"
                    | "earth"
                    | "ground"
                    | "soil"
                    | "mud"
                    | "sand"
                    | "clay"
                    | "grass"
            ) || s.ends_with("earth")
        })
}

/// What the ground asks of the streets cell by cell, shared by the editors of one generation.
/// None of it exists without the option.
pub(crate) struct Land {
    origin: (i32, i32),
    width: usize,
    /// The countries by the cells of `Places`.
    cells: Vec<Option<u8>>,
    /// The main roads and what lies right beside them.
    main: CoordinateBitmap,
    /// The lanes of the streets of earth and gravel.
    bare: CoordinateBitmap,
    /// The lanes of the paved streets with earth along them, and of those without a pavement.
    worn: CoordinateBitmap,
    soft: CoordinateBitmap,
    /// Under and right beside the bridges, where piers stand.
    decks: CoordinateBitmap,
    /// The streets laid in paving stones.
    laid: CoordinateBitmap,
}

/// Countries that set their paved streets in bands of pale concrete.
const PALE_KERBS: [&str; 12] = [
    "AT", "BE", "CH", "CZ", "DE", "DK", "FI", "LU", "NL", "NO", "PL", "SE",
];

impl Land {
    pub(crate) fn survey(
        elements: &[ProcessedElement],
        area: &XZBBox,
        scale: f64,
        geo: impl Fn(i32, i32) -> (f64, f64),
    ) -> Self {
        let cell = |v: i32| v.div_euclid(PLACE_CELL);
        let origin = (cell(area.min_x()) - 1, cell(area.min_z()) - 1);
        let end = (cell(area.max_x()) + 1, cell(area.max_z()) + 1);
        let mid = |c: i32| c * PLACE_CELL + PLACE_CELL / 2;
        let mut land = Self {
            origin,
            width: (end.0 - origin.0 + 1) as usize,
            cells: (origin.1..=end.1)
                .flat_map(|cz| (origin.0..=end.0).map(move |cx| (cx, cz)))
                .map(|(cx, cz)| {
                    let (lat, lon) = geo(mid(cx), mid(cz));
                    of_place(lat, lon).and_then(street).map(|i| i as u8)
                })
                .collect(),
            main: CoordinateBitmap::new(area),
            bare: CoordinateBitmap::new(area),
            worn: CoordinateBitmap::new(area),
            soft: CoordinateBitmap::new(area),
            decks: CoordinateBitmap::new(area),
            laid: CoordinateBitmap::new(area),
        };
        for element in elements {
            let ProcessedElement::Way(way) = element else {
                continue;
            };
            let tag = |k: &str| way.tags.get(k).map(String::as_str);
            let highway = tag("highway").unwrap_or("");
            let range = highway_block_range(highway, &way.tags, scale);
            if raised(&way.tags) {
                if !highway.is_empty() {
                    stamp(&mut land.decks, &way.nodes, range + 2);
                } else if way.tags.contains_key("railway") {
                    stamp(&mut land.decks, &way.nodes, 5);
                }
            } else if is_carriageway(highway) && unpainted(&way.tags) {
                stamp(&mut land.bare, &way.nodes, range);
            } else if is_carriageway(highway) && worn_sides(&way.tags) {
                stamp(&mut land.worn, &way.nodes, range);
                if earth_edged(&way.tags) {
                    stamp(&mut land.soft, &way.nodes, range);
                }
            }
            if laid_in_stones(highway, &way.tags) {
                stamp(&mut land.laid, &way.nodes, range);
            }
            if matches!(highway, "trunk" | "primary" | "secondary") && !raised(&way.tags) {
                stamp(&mut land.main, &way.nodes, range + 2);
            }
        }
        land
    }

    fn row(&self, x: i32, z: i32) -> Option<&'static Street> {
        let cx = usize::try_from(x.div_euclid(PLACE_CELL) - self.origin.0).ok()?;
        let cz = usize::try_from(z.div_euclid(PLACE_CELL) - self.origin.1).ok()?;
        if cx >= self.width {
            return None;
        }
        let row = (*self.cells.get(cz * self.width + cx)?)?;
        Some(&TABLE[usize::from(row)])
    }

    /// One paving for a whole quarter, with a slab relaid now and then.
    pub(crate) fn pavement(&self, x: i32, z: i32) -> Option<Block> {
        let own = paved_in(self.row(x, z)?, x, z);
        let relaid = mix(geo_coord_hash(x, z) ^ 0x3C).is_multiple_of(80);
        Some(match own {
            LIGHT_GRAY_CONCRETE_POWDER | SMOOTH_STONE if relaid => ANDESITE,
            _ => own,
        })
    }

    /// The stone of a street laid in paving stones, another tone than the pavement's so that the
    /// two read apart.
    pub(crate) fn laid_street(&self, x: i32, z: i32) -> Option<Block> {
        let row = self.row(x, z).filter(|_| self.laid.contains(x, z))?;
        Some(match paved_in(row, x, z) {
            SMOOTH_STONE | LIGHT_GRAY_CONCRETE_POWDER | CALCITE => ANDESITE,
            _ => SMOOTH_STONE,
        })
    }

    /// Whether a street lies here that has no pavement.
    pub(crate) fn on_bare_street(&self, x: i32, z: i32) -> bool {
        self.bare.contains(x, z) || self.soft.contains(x, z)
    }

    /// The trodden side of a street without a pavement.
    pub(crate) fn verge(&self, x: i32, z: i32) -> Option<Block> {
        if !lanes_near(&self.soft, x, z, 3) && !lanes_near(&self.bare, x, z, 3) {
            return None;
        }
        let (earth, share) = self.earth(x, z)?;
        let trodden = quarter(x, z, 5) % 100 < share;
        Some(if trodden { earth } else { GRASS_BLOCK })
    }

    /// The row right at the asphalt, which cars and people keep bare whatever grows behind it,
    /// where no pavement is laid.
    pub(crate) fn worn_edge(&self, x: i32, z: i32) -> Option<Block> {
        let worn = lanes_near(&self.worn, x, z, 1) && quarter(x, z, 5) % 100 < 90;
        worn.then(|| self.earth(x, z).map(|e| e.0)).flatten()
    }

    /// The country's bare earth, and its percentage along a street of earth.
    fn earth(&self, x: i32, z: i32) -> Option<(Block, u64)> {
        Some(match self.row(x, z)?.earth {
            "red" => (TERRACOTTA, 45),
            "pale" => (COARSE_DIRT, 80),
            _ => (COARSE_DIRT, 25),
        })
    }

    /// The row of a pavement along the street: another tone than the paving, or along main
    /// roads the painted kerb of the country, two blocks to a colour. Not under a bridge,
    /// where the piers would cut it to pieces, and only where the kerb is `whole`.
    pub(crate) fn kerb(&self, x: i32, z: i32, whole: bool) -> Option<Block> {
        let row = self.row(x, z)?;
        if let Some(colours) = row
            .kerb
            .filter(|_| whole && self.main.contains(x, z) && !self.decks.contains(x, z))
        {
            return Some(colours[((x + z).div_euclid(2) & 1) as usize]);
        }
        let own = paved_in(row, x, z);
        // Along paving stones neither the street's stone nor the pavement's.
        if lanes_near(&self.laid, x, z, 1) {
            return Some(match own {
                _ if PALE_KERBS.contains(&row.code) => POLISHED_DIORITE,
                LIGHT_GRAY_CONCRETE_POWDER => SMOOTH_STONE,
                _ => STONE_BRICKS,
            });
        }
        Some(match own {
            SMOOTH_STONE => POLISHED_ANDESITE,
            _ => SMOOTH_STONE,
        })
    }
}

/// Whether one of the lanes lies within `reach` along the grid.
fn lanes_near(lanes: &CoordinateBitmap, x: i32, z: i32, reach: i32) -> bool {
    (1..=reach).any(|k| {
        [(k, 0), (-k, 0), (0, k), (0, -k)]
            .iter()
            .any(|&(dx, dz)| lanes.contains(x + dx, z + dz))
    })
}

fn paved_in(row: &Street, x: i32, z: i32) -> Block {
    choose(&row.pavement, quarter(x, z, 160)).unwrap_or(SMOOTH_STONE)
}

fn cells_along(nodes: &[ProcessedNode]) -> impl Iterator<Item = (i32, i32)> + '_ {
    nodes
        .windows(2)
        .flat_map(|w| bresenham_line(w[0].x, 0, w[0].z, w[1].x, 0, w[1].z))
        .map(|(x, _, z)| (x, z))
}

fn stamp(mask: &mut CoordinateBitmap, nodes: &[ProcessedNode], reach: i32) {
    for (x, z) in cells_along(nodes) {
        for dx in -reach..=reach {
            for dz in -reach..=reach {
                mask.set(x + dx, z + dz);
            }
        }
    }
}

// ---------- lamps ----------

/// The heads of the lamps here, which no other lamp stands close to.
const HEADS: &[Block] = &[POLISHED_ANDESITE_SLAB, LANTERN];
const LAMP_PARTS: &[Block] = &[
    ANDESITE_WALL,
    POLISHED_DEEPSLATE_WALL,
    POLISHED_ANDESITE_SLAB,
    LANTERN,
    LIGHT,
    DAYLIGHT_DETECTOR,
];

/// A slim lamp with its arm over the road, or the low one of a footpath; false without the
/// option.
pub(crate) fn place_lamp(editor: &mut WorldEditor, x: i32, z: i32, base: i32) -> bool {
    let Some(row) = editor.streets().and_then(|s| s.row(x, z)) else {
        return false;
    };
    let crowded = (-3..=3).any(|dx| {
        (-3..=3).any(|dz| {
            (base + 3..=base + 10)
                .any(|y| editor.check_for_block_absolute(x + dx, y, z + dz, Some(HEADS), None))
        })
    });
    if crowded {
        return true;
    }
    // The nearest road along the grid.
    let road = (1..=6).find_map(|d| {
        [(1, 0), (0, 1), (-1, 0), (0, -1)]
            .into_iter()
            .find(|&(dx, dz)| editor.on_carriageway(x + dx * d, z + dz * d))
            .map(|dir| (dir, d))
    });
    let form = match road {
        None => "lantern",
        Some(_) => choose(&row.lamp, mix(quarter(x, z, 400) ^ 0x1A)).unwrap_or("arm"),
    };
    // A lamp stands whole in the open or not at all: a post inside a house leaves only its arm,
    // as slabs that stick out of the wall.
    let free = |x: i32, y: i32, z: i32| {
        editor
            .get_block_absolute(x, y, z)
            .is_none_or(|b| b == AIR || b.name().ends_with("_leaves"))
    };
    let (top, arm) = match (form, road) {
        ("arm" | "solar", Some((dir, d))) => (7, Some((dir, (d + 1).min(3)))),
        ("top", _) => (7, None),
        _ => (4, None),
    };
    let through = arm.is_some_and(|((dx, dz), reach)| {
        (0..=reach).any(|k| !free(x + dx * k, base + 8, z + dz * k))
    });
    if through || (1..=top).any(|y| !free(x, base + y, z)) {
        return true;
    }
    editor.register_lamp(x, z);
    let mut post = |block: Block, from: i32, to: i32| {
        for y in from..=to {
            editor.set_block_absolute(block, x, base + y, z, None, None);
        }
    };
    match (form, road) {
        ("arm" | "solar", Some(((dx, dz), d))) => {
            post(ANDESITE_WALL, 1, 7);
            let reach = (d + 1).min(3);
            for k in 0..=reach {
                let (ax, az) = (x + dx * k, z + dz * k);
                editor.set_block_absolute(POLISHED_ANDESITE_SLAB, ax, base + 8, az, None, None);
            }
            editor.set_block_absolute(LIGHT, x + dx * reach, base + 7, z + dz * reach, None, None);
            if form == "solar" {
                editor.set_block_absolute(DAYLIGHT_DETECTOR, x, base + 9, z, None, None);
            }
        }
        ("top", _) => {
            post(ANDESITE_WALL, 1, 5);
            post(POLISHED_ANDESITE_SLAB, 6, 6);
            post(LIGHT, 7, 7);
        }
        _ => {
            post(POLISHED_DEEPSLATE_WALL, 1, 3);
            post(LANTERN, 4, 4);
        }
    }
    true
}

/// Takes a lamp of [`place_lamp`] down where the water fill reached its foot.
pub(crate) fn drop_lamp_in_water(editor: &mut WorldEditor, x: i32, z: i32) {
    let ground = editor.get_ground_level(x, z);
    let post: &[Block] = &[ANDESITE_WALL, POLISHED_DEEPSLATE_WALL];
    let wet = (ground + 1..=ground + 4).any(|y| {
        editor.check_for_block_absolute(x, y, z, Some(post), None)
            && editor.check_for_block_absolute(x, y - 1, z, Some(&[WATER]), None)
    });
    if !wet {
        return;
    }
    for y in ground..=ground + 12 {
        editor.set_block_absolute(AIR, x, y, z, Some(LAMP_PARTS), None);
        for (dx, dz) in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
            for k in 1..=3 {
                let (ax, az) = (x + dx * k, z + dz * k);
                editor.set_block_absolute(AIR, ax, y, az, Some(LAMP_PARTS), None);
            }
        }
    }
}

/// The lamps along a lit way, each with the cells to try on its side and across.
/// None without the option.
pub(crate) fn way_lamps(way: &ProcessedWay, offset: i32) -> Option<Vec<[(i32, i32); 2]>> {
    way.tags.get(ROAD_TAG)?;
    let spots = way
        .tags
        .get(LAMPS_TAG)
        .map_or(Vec::new(), |t| read_spots(t));
    Some(
        spots
            .iter()
            .map(|s| [beside(s, offset), beside(s, -offset)])
            .collect(),
    )
}

// ---------- poles and wires ----------

/// No pole is put up this close to one on the map, and no wire hung over so long a gap.
const MAPPED_REACH: i32 = 48;

/// Whether any of the points kept in a grid of `reach` lies within it.
struct Near {
    reach: i32,
    cells: FnvHashMap<(i32, i32), Vec<(i32, i32)>>,
}

impl Near {
    fn new(reach: i32) -> Self {
        Self {
            reach,
            cells: FnvHashMap::default(),
        }
    }
    fn cell(&self, x: i32, z: i32) -> (i32, i32) {
        (x.div_euclid(self.reach), z.div_euclid(self.reach))
    }
    fn add(&mut self, x: i32, z: i32) {
        self.cells.entry(self.cell(x, z)).or_default().push((x, z));
    }
    fn any(&self, x: i32, z: i32) -> bool {
        let (cx, cz) = self.cell(x, z);
        (cx - 1..=cx + 1).any(|a| {
            (cz - 1..=cz + 1).any(|b| {
                self.cells.get(&(a, b)).is_some_and(|points| {
                    points.iter().any(|&(px, pz)| {
                        let (dx, dz) = (i64::from(px - x), i64::from(pz - z));
                        dx * dx + dz * dz <= i64::from(self.reach) * i64::from(self.reach)
                    })
                })
            })
        })
    }
}

struct Pole {
    x: i32,
    z: i32,
    /// Across the street, along the grid axis nearest to it, away from the road.
    out: (i32, i32),
}

fn is_water(tags: &HashMap<String, String>) -> bool {
    tags.get("natural").is_some_and(|v| v == "water") || tags.contains_key("water")
}

fn is_set(tags: &HashMap<String, String>, key: &str) -> bool {
    tags.get(key).is_some_and(|v| v != "no")
}

/// What decides where a pole stands: the map itself, a clip pad past the area, before the
/// parser drops what does not touch it. The pole across a seam is judged by the same facts
/// from both sides: a span is `MAPPED_REACH` long and its poles look as far again. What only
/// the area knows (Overture's houses, the land cover's water) is asked when a pole or a wire
/// is drawn, cell by cell.
struct Facts {
    area: XZBBox,
    /// Roads, tracks and streams.
    taken: CoordinateBitmap,
    /// The outlines of houses and of water, tight against a line run across them.
    houses: CoordinateBitmap,
    shores: CoordinateBitmap,
    mapped: Near,
    tall: Near,
    homes: Near,
    lamps: Near,
    streets: Vec<PoledStreet>,
    avenues: Vec<Avenue>,
    /// Lanes the map has no surface for, whole, paved if houses close them in.
    lanes: Vec<(u64, Vec<(i32, i32)>)>,
    /// How the poles of the map's lines turn their arms.
    arms: FnvHashMap<u64, &'static str>,
}

struct Avenue {
    nodes: Vec<ProcessedNode>,
    range: i32,
    /// The sides with trees, left and right of the way; both sides of a Japanese avenue have
    /// a guard rail too.
    trees: [bool; 2],
    rail: bool,
}

struct PoledStreet {
    id: u64,
    row: &'static Street,
    range: i32,
    lit: bool,
    ends: [(i32, i32); 2],
    spots: Vec<[i32; 4]>,
}

impl Facts {
    fn new(area: &XZBBox, scale: f64) -> Self {
        Self {
            area: area.clone(),
            taken: CoordinateBitmap::new(area),
            houses: CoordinateBitmap::new(area),
            shores: CoordinateBitmap::new(area),
            mapped: Near::new((f64::from(MAPPED_REACH) * scale.max(0.25)) as i32),
            tall: Near::new(24),
            homes: Near::new((40.0 * scale).max(8.0) as i32),
            lamps: Near::new((20.0 * scale).max(4.0) as i32),
            streets: Vec::new(),
            avenues: Vec::new(),
            lanes: Vec::new(),
            arms: FnvHashMap::default(),
        }
    }

    fn way(
        &mut self,
        tags: &HashMap<String, String>,
        id: u64,
        nodes: &[ProcessedNode],
        scale: f64,
    ) {
        let tag = |k: &str| tags.get(k).map(String::as_str);
        if is_set(tags, "building") || is_water(tags) {
            self.outline(tags, nodes);
        }
        match tag("waterway") {
            Some("river" | "canal") => stamp(&mut self.taken, nodes, 5),
            Some("stream" | "ditch" | "drain") => stamp(&mut self.taken, nodes, 2),
            _ => {}
        }
        // The track with room for its gauge.
        if nodes.len() >= 2 && lays_track(tags) {
            stamp(&mut self.taken, nodes, 3);
        }
        if matches!(tag("power"), Some("line" | "minor_line")) {
            self.line(tags, nodes);
        }
        let Some(highway) = tag("highway") else {
            return;
        };
        if is_set(tags, "tunnel") {
            return;
        }
        let range = highway_block_range(highway, tags, scale);
        stamp(&mut self.taken, nodes, range);
        // Japan lines its through roads in town with trees and a rail at the kerb; elsewhere
        // only what the map calls tree lined.
        let japan = road(tags).is_some_and(|(row, place)| row.code == "JP" && place != 'v')
            && matches!(highway, "primary" | "secondary" | "trunk")
            && !is_set(tags, "bridge")
            && tag("sidewalk") != Some("no");
        let trees = match tag("tree_lined") {
            Some("no") => [false; 2],
            Some("left") => [true, false],
            Some("right") => [false, true],
            Some(_) => [true; 2],
            None => [japan; 2],
        };
        if (trees != [false; 2] || japan) && !is_set(tags, "bridge") {
            self.avenues.push(Avenue {
                nodes: nodes.to_vec(),
                range,
                trees,
                rail: japan,
            });
        }
        if unsurfaced_lane(highway, tags) {
            self.lanes
                .push((id, nodes.iter().map(|n| (n.x, n.z)).collect()));
        }
        if matches!(highway, "residential" | "living_street") {
            for (x, z) in cells_along(nodes).step_by(16) {
                self.homes.add(x, z);
            }
        }
        if let (Some(spots), Some((row, _)), [first, .., last]) =
            (tag(POLES_TAG), road(tags), nodes)
        {
            self.streets.push(PoledStreet {
                id,
                row,
                range,
                lit: tag("lit") != Some("no"),
                ends: [(first.x, first.z), (last.x, last.z)],
                spots: read_spots(spots),
            });
        }
    }

    /// The lanes of old towns and villages: houses stand close on both sides of most of one.
    /// The map's houses and lanes are only all here once the whole map is taken in.
    fn pave_lanes(&self, elements: &mut [ProcessedElement], scale: f64) {
        let reach = (f64::from(LANE_REACH) * scale).round() as i32;
        let lined: fnv::FnvHashSet<u64> = self
            .lanes
            .iter()
            .filter(|(_, nodes)| self.lined(nodes, reach))
            .map(|(id, _)| *id)
            .collect();
        for element in elements {
            if let ProcessedElement::Way(way) = element {
                if lined.contains(&way.id) {
                    way.tags
                        .insert("surface".to_string(), "paving_stones".to_string());
                }
            }
        }
    }

    /// Whether a house stands within `reach` on either side along half of a line's length
    /// inside the area.
    fn lined(&self, nodes: &[(i32, i32)], reach: i32) -> bool {
        let (mut samples, mut closed) = (0, 0);
        for pair in nodes.windows(2) {
            let (dx, dz) = (
                f64::from(pair[1].0 - pair[0].0),
                f64::from(pair[1].1 - pair[0].1),
            );
            let len = dx.hypot(dz);
            for t in (1..len as i32).step_by(3) {
                let at = f64::from(t) / len;
                let x = f64::from(pair[0].0) + dx * at;
                let z = f64::from(pair[0].1) + dz * at;
                if !self.area.contains(&XZPoint::new(x as i32, z as i32)) {
                    continue;
                }
                samples += 1;
                closed += i32::from([1.0, -1.0].iter().all(|side| {
                    (2..=reach).any(|d| {
                        let d = side * f64::from(d) / len;
                        self.houses
                            .contains((x - dz * d).round() as i32, (z + dx * d).round() as i32)
                    })
                }));
            }
        }
        samples > 0 && closed * 2 >= samples
    }

    fn outline(&mut self, tags: &HashMap<String, String>, nodes: &[ProcessedNode]) {
        let house = !is_water(tags);
        let mask = if house {
            &mut self.houses
        } else {
            &mut self.shores
        };
        for (x, z) in cells_along(nodes) {
            mask.set(x, z);
            mask.set(x + 1, z);
        }
        if !house {
            return;
        }
        // Lines run underground through estates and offices.
        let levels = tags
            .get("building:levels")
            .and_then(|l| l.parse::<f64>().ok());
        let tall = levels.is_some_and(|l| l >= 5.0);
        for n in nodes {
            self.homes.add(n.x, n.z);
            if tall {
                self.tall.add(n.x, n.z);
            }
        }
    }

    /// The arms of the poles on the map stand across their lines. Those of the high-voltage
    /// lines keep their own form, made for a bundle of three.
    fn line(&mut self, tags: &HashMap<String, String>, nodes: &[ProcessedNode]) {
        if tags.get("location").is_some_and(|l| l == "underground") {
            return;
        }
        let volts = tags
            .get("voltage")
            .and_then(|v| v.split(';').next()?.parse::<i32>().ok());
        let high = volts.is_some_and(|v| v >= 110_000);
        for n in nodes {
            self.mapped.add(n.x, n.z);
        }
        for pair in nodes.windows(2) {
            let (dx, dz) = (pair[1].x - pair[0].x, pair[1].z - pair[0].z);
            let form = match (high, dx.abs() >= dz.abs()) {
                (true, _) => HIGH_VOLTAGE,
                (false, true) => " 0 1",
                (false, false) => " 1 0",
            };
            for node in pair {
                let known = self.arms.entry(node.id).or_insert(form);
                // The same whichever of its lines comes first.
                *known = (*known).min(form);
            }
        }
    }

    /// Where the pole of a spot stands, if one does.
    fn pole(&self, street: &PoledStreet, spot: &[i32; 4], doubled: bool) -> Option<Pole> {
        if doubled || !self.area.contains(&XZPoint::new(spot[0], spot[1])) {
            return None;
        }
        let near_house = |x: i32, z: i32| {
            (-1..=1).any(|dx| (-1..=1).any(|dz| self.houses.contains(x + dx, z + dz)))
        };
        let (x, z) = (1..=4)
            .map(|k| beside(spot, street.range + k))
            .find(|&(x, z)| !self.taken.contains(x, z) && !near_house(x, z))?;
        // Past a house's wall or a shore lies the house or the water.
        let cut = bresenham_line(spot[0], 0, spot[1], x, 0, z)
            .into_iter()
            .any(|(a, _, b)| self.houses.contains(a, b) || self.shores.contains(a, b));
        if cut || !self.homes.any(x, z) || self.mapped.any(x, z) || self.tall.any(x, z) {
            return None;
        }
        let out = if spot[2].abs() >= spot[3].abs() {
            (spot[2].signum(), 0)
        } else {
            (0, spot[3].signum())
        };
        Some(Pole { x, z, out })
    }

    /// Puts up the poles and wires of the streets the map shows none on, as elements like
    /// those the map has.
    fn add_poles(&self, elements: &mut Vec<ProcessedElement>, area: &XZBBox, scale: f64) {
        // Spots of every street, to keep two streets from lining up poles side by side.
        #[allow(clippy::type_complexity)]
        let mut wanted: FnvHashMap<(i32, i32), Vec<(i32, i32, u64)>> = FnvHashMap::default();
        for street in &self.streets {
            for s in &street.spots {
                let cell = (s[0].div_euclid(16), s[1].div_euclid(16));
                wanted
                    .entry(cell)
                    .or_default()
                    .push((s[0], s[1], street.id));
            }
        }
        let mut added: Vec<ProcessedElement> = Vec::new();
        let mut lit_by_poles: FnvHashMap<u64, Vec<(i32, i32)>> = FnvHashMap::default();
        // The poles at a street's ends, for the wire on to the street that goes on there.
        type End = (u64, Pole, i32, (f64, f64));
        let mut ends: HashMap<(i32, i32), Vec<End>> = HashMap::new();
        for street in &self.streets {
            let spots = &street.spots;
            let doubled = |s: &[i32; 4]| {
                let (cx, cz) = (s[0].div_euclid(16), s[1].div_euclid(16));
                (cx - 1..=cx + 1).any(|a| {
                    (cz - 1..=cz + 1).any(|b| {
                        wanted.get(&(a, b)).is_some_and(|w| {
                            w.iter().any(|&(px, pz, id)| {
                                id < street.id && (px - s[0]).abs().max((pz - s[1]).abs()) <= 12
                            })
                        })
                    })
                })
            };
            let poles: Vec<Option<Pole>> = spots
                .iter()
                .map(|s| self.pole(street, s, doubled(s)))
                .collect();
            let Some(start) = spots.first() else { continue };
            let seed = quarter(start[0], start[1], 700);
            let row = street.row;
            let material = choose(&row.pole, mix(seed ^ 0x9B)).unwrap_or("wood");
            let height = ((f64::from(row.height) * scale).round() as i32).clamp(4, 15);
            let lamps_here = street.lit && mix(seed ^ 0xC4) % 100 < u64::from(row.onpole);
            for (i, pole) in poles.iter().enumerate() {
                let Some(p) = pole else { continue };
                if lamps_here {
                    lit_by_poles.entry(street.id).or_default().push((p.x, p.z));
                }
                let lamp = lamps_here && i % 2 == 0 && !self.lamps.any(p.x, p.z);
                let drum = matches!(row.code, "US" | "CA" | "JP" | "PH" | "KR")
                    && mix(geo_coord_hash(p.x, p.z) ^ 0xD7).is_multiple_of(4);
                added.push(pole_node(p, material, height, lamp, drum));
            }
            for pair in poles.windows(2) {
                if let [Some(a), Some(b)] = pair {
                    added.extend(self.span(a, b, height));
                }
            }
            for (end, at) in [(street.ends[0], 0), (street.ends[1], spots.len() - 1)] {
                if let Some(p) = &poles[at] {
                    let out = (
                        f64::from(end.0 - spots[at][0]),
                        f64::from(end.1 - spots[at][1]),
                    );
                    let tip = (street.id, Pole { ..*p }, height, out);
                    ends.entry(end).or_default().push(tip);
                }
            }
        }
        for (_, mut here) in ends {
            here.sort_by_key(|e| e.0);
            while let Some((id, p, height, (ax, az))) = here.pop() {
                // The street that goes on: the other one whose end points back at this one.
                let on = here.iter().position(|(other, _, _, (bx, bz))| {
                    let (dot, len) = (ax * bx + az * bz, ax.hypot(az) * bx.hypot(*bz));
                    *other != id && dot < -0.75 * len
                });
                if let Some((_, q, other, _)) = on.map(|i| here.remove(i)) {
                    added.extend(self.span(&p, &q, height.min(other)));
                }
            }
        }
        added.retain(|e| match e {
            ProcessedElement::Way(way) => way_touches_rect(&way.nodes, area),
            e => e.nodes().all(|n| area.contains(&XZPoint::new(n.x, n.z))),
        });
        added.sort_by_key(|e| (matches!(e, ProcessedElement::Way(_)), e.id()));

        // Beside the poles the lamps hang on them. Each lamp is judged by the poles near it, as
        // a piece of a One World does not know what stands at the far end of the street.
        let reach = ((32.0 * scale).round().max(4.0) as i32).pow(2);
        for element in elements.iter_mut() {
            match element {
                ProcessedElement::Way(way) => {
                    let Some(poles) = lit_by_poles.get(&way.id) else {
                        continue;
                    };
                    let Some(tag) = way.tags.get_mut(LAMPS_TAG) else {
                        continue;
                    };
                    let mut spots = read_spots(tag);
                    spots.retain(|s| {
                        let near =
                            |p: &(i32, i32)| (p.0 - s[0]).pow(2) + (p.1 - s[1]).pow(2) <= reach;
                        !poles.iter().any(near)
                    });
                    *tag = write_spots(&spots);
                }
                ProcessedElement::Node(node)
                    if node.tags.get("power").is_some_and(|p| p == "pole") =>
                {
                    if let Some(form) = self.arms.get(&node.id) {
                        node.tags.insert(POLE_TAG.to_string(), form.to_string());
                    }
                }
                _ => {}
            }
        }
        elements.extend(added);
    }

    /// Plants the street trees of avenues beside their kerbs and puts up the guard rails.
    fn add_avenues(&self, elements: &mut Vec<ProcessedElement>, area: &XZBBox, scale: f64) {
        let free = |x: i32, z: i32| {
            !self.taken.contains(x, z)
                && !(-1..=1).any(|dx| (-1..=1).any(|dz| self.houses.contains(x + dx, z + dz)))
                && !self.shores.contains(x, z)
        };
        let node = |x: i32, z: i32, tags: HashMap<String, String>| ProcessedNode {
            id: made_id((x, z), (1, 1)),
            tags: tags.into(),
            x,
            z,
        };
        let mut planted: fnv::FnvHashSet<(i32, i32)> = Default::default();
        for avenue in &self.avenues {
            for (at, side) in [(0, -1.0), (1, 1.0)] {
                if avenue.trees[at] {
                    for spot in along(&avenue.nodes, 9.0 * scale, side) {
                        let (x, z) = beside(&spot, avenue.range + 2);
                        let crowded = (-4..=4)
                            .any(|dx| (-4..=4).any(|dz| planted.contains(&(x + dx, z + dz))));
                        if free(x, z) && !crowded && area.contains(&XZPoint::new(x, z)) {
                            planted.insert((x, z));
                            let tags = HashMap::from([
                                ("natural".to_string(), "tree".to_string()),
                                ("leaf_type".to_string(), "broadleaved".to_string()),
                                // Street trees are pruned small; a full grown one shuts the road.
                                ("height".to_string(), "6".to_string()),
                            ]);
                            elements.push(ProcessedElement::Node(node(x, z, tags)));
                        }
                    }
                }
                if !avenue.rail {
                    continue;
                }
                // Lengths of rail with a gap to step through after each.
                let mut run: Vec<ProcessedNode> = Vec::new();
                for (i, spot) in along(&avenue.nodes, 1.0, side).iter().enumerate() {
                    let (x, z) = beside(spot, avenue.range + 1);
                    if i % 12 < 9 && free(x, z) && area.contains(&XZPoint::new(x, z)) {
                        run.push(node(x, z, HashMap::new()));
                        continue;
                    }
                    if run.len() >= 4 {
                        let (a, b) = (&run[0], &run[run.len() - 1]);
                        elements.push(ProcessedElement::Way(ProcessedWay {
                            id: made_id((a.x, a.z), (b.x, b.z)),
                            tags: HashMap::from([(
                                "barrier".to_string(),
                                "guard_rail".to_string(),
                            )]),
                            nodes: std::mem::take(&mut run),
                        }));
                    }
                    run.clear();
                }
            }
        }
    }

    /// The wires between two poles, unless they would run through a house or too far, or
    /// aslant, where their chains come out as loose dots in the air.
    fn span(&self, a: &Pole, b: &Pole, height: i32) -> Option<ProcessedElement> {
        let (dx, dz) = (b.x - a.x, b.z - a.z);
        let steps = dx.abs().max(dz.abs());
        if !(4..=MAPPED_REACH).contains(&steps) || dx.abs().min(dz.abs()) * 6 > steps {
            return None;
        }
        let blocked = bresenham_line(a.x, 0, a.z, b.x, 0, b.z)
            .into_iter()
            .any(|(x, _, z)| self.houses.contains(x, z) || self.mapped.any(x, z));
        (!blocked).then(|| wire(a, b, height))
    }
}

/// An id no map element has, the same wherever the thing is planned.
fn made_id(a: (i32, i32), b: (i32, i32)) -> u64 {
    mix(geo_coord_hash(a.0, a.1) ^ mix(geo_coord_hash(b.0, b.1))) >> 2 | 1 << 62
}

fn pole_node(p: &Pole, material: &str, height: i32, lamp: bool, drum: bool) -> ProcessedElement {
    let (dx, dz) = p.out;
    let flag = u8::from;
    let form = format!("{material} {dx} {dz} {} {}", flag(lamp), flag(drum));
    ProcessedElement::Node(ProcessedNode {
        id: made_id((p.x, p.z), (0, 0)),
        tags: [
            ("power".to_string(), "pole".to_string()),
            ("height".to_string(), height.to_string()),
            (POLE_TAG.to_string(), form),
        ]
        .into(),
        x: p.x,
        z: p.z,
    })
}

/// The line between two poles.
fn wire(a: &Pole, b: &Pole, height: i32) -> ProcessedElement {
    let (dx, dz) = (b.x - a.x, b.z - a.z);
    // Two wires on the ends of the arms along a straight street; one where it bends.
    let across = if dx.abs() >= dz.abs() { (0, 1) } else { (1, 0) };
    let arms = |p: &Pole| (p.out.0.abs(), p.out.1.abs()) == across;
    let (ox, oz) = if arms(a) && arms(b) { across } else { (0, 0) };
    let foot = |p: &Pole| ProcessedNode {
        id: made_id((p.x, p.z), (0, 0)),
        tags: [
            ("power".to_string(), "pole".to_string()),
            ("height".to_string(), height.to_string()),
        ]
        .into(),
        x: p.x,
        z: p.z,
    };
    ProcessedElement::Way(ProcessedWay {
        id: made_id((a.x, a.z), (b.x, b.z)),
        nodes: vec![foot(a), foot(b)],
        tags: HashMap::from([
            ("power".to_string(), "minor_line".to_string()),
            (WIRES_TAG.to_string(), format!("{ox} {oz}")),
        ]),
    })
}

/// How far either side of the middle line the two wires of a line made here run.
pub(crate) fn wires(tags: &HashMap<String, String>) -> Option<(i32, i32)> {
    let (x, z) = tags.get(WIRES_TAG)?.split_once(' ')?;
    Some((x.parse().ok()?, z.parse().ok()?))
}

/// A pole of the country's kind: one made here, or one the map gives no material. False
/// without the option, or where the map says more.
pub(crate) fn place_pole(editor: &mut WorldEditor, node: &ProcessedNode, height: i32) -> bool {
    let (x, z) = (node.x, node.z);
    let Some(row) = editor.streets().and_then(|s| s.row(x, z)) else {
        return false;
    };
    let own = node.tags.get(POLE_TAG).map(String::as_str);
    if own == Some(HIGH_VOLTAGE) {
        return false;
    }
    let mut form = own.unwrap_or("").split(' ');
    let made = form.next().filter(|m| !m.is_empty());
    let material = made.or_else(|| match node.tags.get("material").map(String::as_str) {
        Some("wood") => Some("wood"),
        Some("concrete" | "reinforced_concrete") => Some("concrete"),
        Some("steel" | "metal") => Some("steel"),
        Some(_) => None,
        None => choose(&row.pole, mix(quarter(x, z, 700) ^ 0x9B)),
    });
    let mut number = || form.next().and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
    let out = (number(), number());
    let (lamp, drum) = (number() == 1, number() == 1);
    let out = if out == (0, 0) { (1, 0) } else { out };
    let (shaft, arm) = match material {
        Some("wood") => (SPRUCE_FENCE, SPRUCE_FENCE),
        Some("pale") => (DIORITE_WALL, IRON_BARS),
        Some("steel") => (IRON_BARS, IRON_BARS),
        Some(_) => (ANDESITE_WALL, IRON_BARS),
        None => return false,
    };
    // What the map did not tell when the pole was planned: a house of Overture's, or water.
    if made.is_some() && (editor.on_wall_footprint(x, z) || editor.is_lc_water(x, z)) {
        return true;
    }
    let foot = editor.get_ground_level(x, z);
    let top = foot + height;
    for y in foot + 1..=top {
        editor.set_block_absolute(shaft, x, y, z, None, None);
    }
    for side in [-1, 1] {
        place_connected(editor, arm, x + out.0 * side, top, z + out.1 * side);
    }
    if lamp && height >= 6 {
        let head = (x - 2 * out.0, z - 2 * out.1);
        let y = top - 2;
        place_connected(editor, arm, x - out.0, y, z - out.1);
        editor.set_block_absolute(POLISHED_ANDESITE_SLAB, head.0, y, head.1, None, None);
        editor.set_block_absolute(LIGHT, head.0, y - 1, head.1, None, None);
    }
    if drum && height >= 8 {
        let (dx, dz) = (x + out.0, z + out.1);
        editor.set_block_absolute(LIGHT_GRAY_CONCRETE, dx, top - 2, dz, None, None);
    }
    true
}

/// Cycle paint by country: green in the United States and Canada (NACTO guide), Australia and
/// New Zealand (NZTA, AS2700); red everywhere else (`BIKE_GREEN` is the whole list).
fn cycle_country(country: Option<&str>) -> &'static str {
    match country {
        Some(c) if BIKE_GREEN.contains(&c) => "green",
        _ => "red",
    }
}

const BIKE_GREEN: &[&str] = &["US", "CA", "AU", "NZ"];

/// Paint is for lanes on or beside roads: a cycle path through a park or along a greenway,
/// which no mapped colour claims, stays plain asphalt.
fn plain_paths(elements: &mut [ProcessedElement]) {
    let mut roads = Near::new(BESIDE_ROAD);
    let mut on_road = fnv::FnvHashSet::default();
    for element in elements.iter() {
        let ProcessedElement::Way(way) = element else {
            continue;
        };
        if !way
            .tags
            .get("highway")
            .is_some_and(|h| is_carriageway(h) && h != "service")
        {
            continue;
        }
        on_road.extend(way.nodes.iter().map(|n| (n.x, n.z)));
        for pair in way.nodes.windows(2) {
            let (dx, dz) = (pair[1].x - pair[0].x, pair[1].z - pair[0].z);
            let steps = dx.abs().max(dz.abs()) / 4 + 1;
            for n in 0..=steps {
                roads.add(pair[0].x + dx * n / steps, pair[0].z + dz * n / steps);
            }
        }
    }
    for element in elements.iter_mut() {
        let ProcessedElement::Way(way) = element else {
            continue;
        };
        let tag = |k: &str| way.tags.get(k).map(String::as_str);
        if tag("highway") != Some("cycleway") || !way.tags.contains_key(CYCLE_TAG) {
            continue;
        }
        let greenway = tag("name").is_some_and(|n| n.to_lowercase().contains("greenway"));
        let near = way.nodes.iter().filter(|n| roads.any(n.x, n.z)).count();
        // A short ramp off the road onto a pavement or a park path: painted, it is a blot
        // at the corner.
        let length: i32 = way
            .nodes
            .windows(2)
            .map(|p| (p[1].x - p[0].x).abs().max((p[1].z - p[0].z).abs()))
            .sum();
        let ramp = length < RAMP_BLOCKS
            && [way.nodes.first(), way.nodes.last()]
                .into_iter()
                .flatten()
                .any(|n| on_road.contains(&(n.x, n.z)));
        if ramp || (tag("is_sidepath") != Some("yes") && (greenway || near * 2 < way.nodes.len())) {
            way.tags.insert(CYCLE_TAG.to_string(), "plain".to_string());
        }
    }
}

/// How far from a road's line, in blocks, a cycle path still runs beside it.
const BESIDE_ROAD: i32 = 14;

/// A cycle path shorter than this that starts on a road only leads off it.
const RAMP_BLOCKS: i32 = 20;

#[cfg(test)]
mod tests {
    use super::*;

    fn tags(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    fn line(points: &[(i32, i32)]) -> Vec<ProcessedNode> {
        points
            .iter()
            .enumerate()
            .map(|(i, &(x, z))| ProcessedNode {
                id: i as u64 + 1,
                tags: Default::default(),
                x,
                z,
            })
            .collect()
    }

    #[test]
    fn a_lamp_whose_post_is_blocked_leaves_nothing_behind() {
        let xz = XZBBox::rect_from_xz_lengths(60.0, 60.0).unwrap();
        let mut editor = crate::element_processing::building_test_support::test_editor(&xz);
        let land = Land::survey(&[], &xz, 1.0, |_, _| (45.8, 24.15));
        editor.set_streets(Some(std::sync::Arc::new(land)));
        editor.set_block_absolute(STONE, 40, 3, 40, None, None);
        for at in [10, 40] {
            assert!(place_lamp(&mut editor, at, at, 0));
        }
        assert!(editor.get_block_absolute(10, 1, 10).is_some());
        for y in [1, 2, 4] {
            assert!(editor
                .get_block_absolute(40, y, 40)
                .is_none_or(|b| b == AIR));
        }
    }

    #[test]
    fn a_street_of_paving_stones_a_kerb_and_the_pavement_read_apart() {
        let area = XZBBox::rect_from_min_max(0, 0, 64, 64).unwrap();
        for (lat, lon) in [
            (52.37, 4.88),
            (44.43, 26.10),
            (48.86, 2.35),
            (35.68, 139.76),
        ] {
            let nodes = line(&[(0, 30), (60, 30)]);
            let mut street = tags(&[("highway", "residential"), ("surface", "paving_stones")]);
            Places::with(Box::new(move |_, _| (lat, lon)), 1.0, &area).way(&mut street, 1, &nodes);
            let way = ProcessedElement::Way(ProcessedWay {
                id: 1,
                nodes,
                tags: street,
            });
            let land = Land::survey(&[way], &area, 1.0, |_, _| (lat, lon));
            let stone = land.laid_street(30, 30).unwrap();
            let edge = (30..45)
                .find(|&z| land.laid_street(30, z).is_none())
                .unwrap();
            let kerb = land.kerb(30, edge, false).unwrap();
            let pavement = paved_in(land.row(30, edge).unwrap(), 30, edge);
            assert!(
                stone != kerb && stone != pavement && kerb != pavement,
                "{lat} {lon}: {stone:?} {kerb:?} {pavement:?}"
            );
        }
    }

    #[test]
    fn every_row_reads_in_order() {
        let rows = include_str!("../../assets/regional/streets.tsv")
            .lines()
            .filter(|l| !l.starts_with('#') && !l.is_empty())
            .count();
        assert_eq!(TABLE.len(), rows);
        assert!(TABLE.is_sorted_by(|a, b| a.code < b.code));
        assert!(TABLE.len() < 256);
        for s in TABLE.iter() {
            assert!(
                !s.pavement.is_empty() && !s.pole.is_empty() && !s.lamp.is_empty(),
                "{}",
                s.code
            );
            assert!(s.spacing <= f64::from(MAPPED_REACH), "{}", s.code);
        }
    }

    #[test]
    fn traffic_side_and_units_go_by_country() {
        use crate::decals::region::SignRegion;
        let at = |lat, lon| SignRegion::of_country(of_place(lat, lon).unwrap());
        for (lat, lon) in [
            (-1.29, 36.82),  // Nairobi
            (28.61, 77.21),  // Delhi
            (13.75, 100.5),  // Bangkok
            (22.32, 114.17), // Hong Kong
            (17.98, -76.80), // Kingston
            (35.90, 14.51),  // Valletta
            (-26.2, 28.05),  // Johannesburg
            (1.30, 103.85),  // Singapore
            (53.35, -6.26),  // Dublin
        ] {
            assert!(at(lat, lon).drives_on_left(), "{lat} {lon}");
            assert!(!at(lat, lon).default_mph(), "{lat} {lon}");
        }
        for (lat, lon) in [
            (35.18, 129.08), // Busan
            (43.12, 131.9),  // Vladivostok
            (50.73, 1.61),   // Boulogne
            (44.43, 26.10),  // Bucharest
            (19.43, -99.13), // Mexico City
        ] {
            assert!(!at(lat, lon).drives_on_left(), "{lat} {lon}");
            assert!(!at(lat, lon).default_mph(), "{lat} {lon}");
        }
        assert_eq!(at(61.22, -149.9), SignRegion::NorthAmerica); // Anchorage
        assert_eq!(at(42.98, -81.25), SignRegion::Canada); // London, Ontario
    }

    /// The side a road at a place carries, from the parser's own step.
    fn side(lat: f64, lon: f64) -> Option<bool> {
        let area = XZBBox::rect_from_min_max(0, 0, 64, 64).unwrap();
        let mut places = Places::with(Box::new(move |_, _| (lat, lon)), 1.0, &area);
        let mut road = tags(&[("highway", "residential")]);
        places.way(&mut road, 1, &line(&[(0, 0), (60, 0)]));
        drives_on_left(&road)
    }

    #[test]
    fn islands_and_border_towns_drive_on_their_own_side() {
        use crate::decals::region::SignRegion;
        let left = [
            ("Okinawa", 26.33, 127.80),
            ("Naha", 26.212, 127.679),
            ("Ishigaki", 24.345, 124.157),
            ("Amami", 28.377, 129.494),
            ("Ogasawara", 27.094, 142.192),
            ("Mauritius", -20.162, 57.499),
            ("Rodrigues", -19.683, 63.42),
            ("Seychelles", -4.62, 55.452),
            ("Maldives", 4.175, 73.509),
            ("Andamans", 11.667, 92.736),
            ("Lakshadweep", 10.566, 72.642),
            ("Belitung", -2.741, 107.638),
            ("Natuna", 3.93, 108.386),
            ("Saumlaki", -7.982, 131.294),
            ("Christmas Island", -10.42, 105.678),
            ("Cocos", -12.188, 96.829),
            ("Chatham", -43.953, -176.56),
            ("Nauru", -0.547, 166.917),
            ("Kiribati", 1.329, 172.979),
            ("Tuvalu", -8.52, 179.198),
            ("Samoa", -13.833, -171.767),
            ("Tonga", -21.139, -175.202),
            ("Cook Islands", -21.207, -159.775),
            ("Niue", -19.055, -169.918),
            ("Tokelau", -9.38, -171.22),
            ("Pitcairn", -25.067, -130.1),
            ("Exuma", 23.516, -75.787),
            ("Barbados", 13.097, -59.614),
            ("St Vincent", 13.155, -61.225),
            ("St Lucia", 14.01, -60.989),
            ("Dominica", 15.301, -61.388),
            ("Antigua", 17.121, -61.845),
            ("St Kitts", 17.296, -62.727),
            ("Montserrat", 16.792, -62.21),
            ("Anguilla", 18.217, -63.057),
            ("Cayman", 19.287, -81.367),
            ("Turks and Caicos", 21.459, -71.142),
            ("Providenciales", 21.774, -72.266),
            ("Bermuda", 32.295, -64.782),
            ("St Helena", -15.925, -5.718),
            ("Ascension", -7.927, -14.411),
            ("Tristan", -37.067, -12.311),
            ("Jersey", 49.187, -2.107),
            ("Guernsey", 49.455, -2.536),
            ("US Virgin Islands", 18.342, -64.93),
            ("St Croix", 17.745, -64.704),
            ("British Virgin Islands", 18.427, -64.621),
            ("Great Inagua", 20.946, -73.674),
            ("Tsushima", 34.204, 129.288),
            ("Nakhon Phanom", 17.41, 104.779),
            ("Chiang Khong", 20.263, 100.405),
            ("Mae Sot", 16.713, 98.571),
            ("Mae Sai", 20.433, 99.876),
            ("Chaman", 30.921, 66.459),
            ("Katuna", -1.418, 30.008),
            ("Albina", 5.499, -54.055),
        ];
        let right = [
            ("Shekou", 22.485, 113.915),
            ("South Nanshan", 22.505, 113.93),
            ("Hengqin", 22.13, 113.53),
            ("Savannakhet", 16.556, 104.75),
            ("Nimule", 3.596, 32.064),
            ("Santa Clara", -17.383, 14.9),
            ("Bonfim", 3.361, -59.833),
            ("Bongao", 5.029, 119.773),
            ("Zhangmu", 27.99, 85.982),
            ("Yuzhno-Kurilsk", 44.031, 145.861),
        ];
        let mut wrong = Vec::new();
        for (places, keeps_left) in [(&left[..], true), (&right[..], false)] {
            for &(name, lat, lon) in places {
                // The road, the guide signs, and the signs and lights by the road.
                let signs = Style::of_place(lat, lon).drives_on_left();
                let region = SignRegion::of_country(of_place(lat, lon).unwrap_or(""));
                let seen = [side(lat, lon), Some(signs), Some(region.drives_on_left())];
                if seen != [Some(keeps_left); 3] {
                    wrong.push((name, of_place(lat, lon), seen));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn a_territory_has_the_streets_of_the_country_it_follows() {
        let code = |c| street(c).map(|i| TABLE[i].code);
        assert_eq!(code("VI"), Some("US"));
        assert_eq!(code("JE"), Some("GB"));
        assert_eq!(code("GF"), Some("FR"));
        assert_eq!(code("TV"), None);
    }

    #[test]
    fn lines_take_the_colours_of_the_country() {
        let of = |code: &str, lanes| {
            let t = tags(&[(ROAD_TAG, &format!("{code} t"))]);
            let c = centre(&t, "tertiary", lanes).unwrap();
            (c.block, c.solid, c.double)
        };
        assert_eq!(of("RO", 2), (WHITE_CONCRETE, false, false));
        assert_eq!(of("US", 2), (YELLOW_CONCRETE, true, true));
        assert_eq!(of("NO", 2), (YELLOW_CONCRETE, false, false));
        assert_eq!(of("JP", 2), (WHITE_CONCRETE, false, false));
        assert_eq!(of("JP", 4), (YELLOW_CONCRETE, true, false));
        let left = |code: &str| edge(&tags(&[(ROAD_TAG, &format!("{code} v"))]), true);
        assert_eq!(left("ZA"), Some(YELLOW_CONCRETE));
        assert_eq!(left("DE"), Some(WHITE_CONCRETE));
        assert!(centre(&tags(&[]), "primary", 2).is_none());
        assert!(unpainted(&tags(&[
            (ROAD_TAG, "RO v"),
            ("surface", "ground")
        ])));
        assert!(!unpainted(&tags(&[("surface", "ground")])));
    }

    #[test]
    fn a_bicycle_path_takes_the_paint_of_its_country() {
        let area = XZBBox::rect_from_min_max(0, 0, 100, 100).unwrap();
        let paint = |at: (f64, f64), pairs: &[(&str, &str)]| {
            let mut tags = tags(pairs);
            let mut places = Places::with(Box::new(move |_, _| at), 1.0, &area);
            places.mark_cycleway(&mut tags, &line(&[(0, 0), (50, 50)]));
            tags[CYCLE_TAG].clone()
        };
        let (bucharest, utrecht, new_york) = ((44.43, 26.1), (52.09, 5.11), (40.75, -74.0));
        assert_eq!(paint(bucharest, &[]), "red");
        assert_eq!(paint(utrecht, &[]), "red");
        assert_eq!(paint(new_york, &[]), "green");
    }

    #[test]
    fn a_path_away_from_every_road_is_not_painted() {
        let way = |id, pairs: &[(&str, &str)], z| {
            ProcessedElement::Way(ProcessedWay {
                id,
                nodes: line(&[(0, z), (100, z)]),
                tags: tags(pairs),
            })
        };
        let cycle =
            |name: &'static str| [("highway", "cycleway"), (CYCLE_TAG, "red"), ("name", name)];
        let mut elements = vec![
            way(1, &[("highway", "primary")], 0),
            way(2, &cycle("along"), 6),
            way(3, &cycle("in the park"), 80),
            way(4, &cycle("River Greenway"), 6),
            ProcessedElement::Way(ProcessedWay {
                id: 5,
                nodes: line(&[(100, 0), (104, 9)]),
                tags: tags(&cycle("ramp")),
            }),
        ];
        plain_paths(&mut elements);
        let paint: Vec<_> = elements[1..]
            .iter()
            .map(|e| e.tags()[CYCLE_TAG].clone())
            .collect();
        assert_eq!(paint, ["red", "plain", "plain", "plain"]);
    }

    #[test]
    fn a_gravelled_village_lane_shows_its_earth() {
        let romania = &TABLE[street("RO").unwrap()];
        let of = |row, pairs: &[(&str, &str)], place| {
            village_lane(row, place, "residential", &tags(pairs))
        };
        let ask = |pairs: &[(&str, &str)], place| of(romania, pairs, place).is_some();
        assert!(ask(&[("surface", "gravel")], 'v') && ask(&[("surface", "compacted")], 'v'));
        assert!(!ask(&[("surface", "gravel")], 't') && !ask(&[("surface", "asphalt")], 'v'));
        assert!(!ask(&[("surface", "gravel"), ("bridge", "yes")], 'v') && !ask(&[], 'v'));
        // Field stones in the earth; in Germany a village lane of cobbles is a paved one.
        let cobbles = [("surface", "unhewn_cobblestone")];
        assert_eq!(of(romania, &cobbles, 'v'), Some("arnis:cobbles_and_earth"));
        assert!(!ask(&cobbles, 't') && !ask(&[("surface", "sett")], 'v'));
        assert_eq!(of(&TABLE[street("DE").unwrap()], &cobbles, 'v'), None);
        assert!(unpainted(&tags(&[
            (ROAD_TAG, "RO v"),
            ("surface", "arnis:cobbles_and_earth")
        ])));
        assert!(unpainted(&tags(&[
            (ROAD_TAG, "RO v"),
            ("surface", "arnis:gravel_and_earth")
        ])));
        assert!(surface("arnis:gravel_and_earth").is_some_and(|b| b.contains(&GRAVEL)));
    }

    #[test]
    fn a_mapped_surface_is_never_changed() {
        let row = &TABLE[street("CD").unwrap()];
        let ask = |pairs: &[(&str, &str)], place| {
            (0..200)
                .filter(|&h| {
                    untagged_surface(row, place, false, "residential", &tags(pairs), h).is_some()
                })
                .count()
        };
        // Far from any town a Romanian village has no asphalt the map does not tell of.
        let far = |code: &str, kind: &str, pairs: &[(&str, &str)]| {
            let row = &TABLE[street(code).unwrap()];
            (0..200)
                .filter_map(|h| untagged_surface(row, 'v', true, kind, &tags(pairs), h))
                .count()
        };
        assert!(far("RO", "residential", &[]) == 200 && far("RO", "service", &[]) == 200);
        assert!(far("RO", "residential", &[("surface", "asphalt")]) == 0);
        assert!(far("RO", "tertiary", &[]) == 0 && far("DE", "residential", &[]) == 0);
        assert!(far("HU", "residential", &[]) < 60);
        assert!(ask(&[], 'v') > 150);
        assert_eq!(ask(&[], 'c'), 0);
        assert_eq!(ask(&[("surface", "asphalt")], 'v'), 0);
        assert_eq!(ask(&[("lanes", "2")], 'v'), 0);
    }

    #[test]
    fn spots_keep_their_distance_across_the_joints_of_a_street() {
        let first = along(&line(&[(0, 0), (90, 0)]), 30.0, 1.0);
        let next = along(&line(&[(90, 0), (150, 0)]), 30.0, 1.0);
        let xs: Vec<i32> = first.iter().chain(&next).map(|s| s[0]).collect();
        assert_eq!(xs, [15, 45, 75, 105, 135]);
        assert_eq!(beside(&first[0], 5), (15, 5));
        assert_eq!(read_spots(&write_spots(&first)), first);
    }

    /// The part of a way between two x, as the parser cuts it.
    fn cut(way: &ProcessedWay, from: i32, to: i32) -> Option<ProcessedWay> {
        let mut nodes: Vec<ProcessedNode> = Vec::new();
        for w in way.nodes.windows(2) {
            let (a, b) = (&w[0], &w[1]);
            let at = |x: i32| {
                let t = f64::from(x - a.x) / f64::from(b.x - a.x);
                let z = f64::from(a.z) + t * f64::from(b.z - a.z);
                ProcessedNode {
                    x,
                    z: z.round() as i32,
                    ..a.clone()
                }
            };
            if b.x < from || a.x > to {
                continue;
            }
            let start = if a.x < from { at(from) } else { a.clone() };
            let end = if b.x > to { at(to) } else { b.clone() };
            nodes.extend([start, end]);
        }
        nodes.dedup_by_key(|n| (n.x, n.z));
        (nodes.len() >= 2).then(|| ProcessedWay {
            id: way.id,
            nodes,
            tags: way.tags.clone(),
        })
    }

    /// Two streets in line in Cernica by Bucharest with what may stand beside them: houses
    /// with a gap, a track, a stream, a pond, a tower block, and a lone pole of the map's.
    fn village() -> (Vec<ProcessedWay>, Vec<ProcessedNode>) {
        let way = |id, points: &[(i32, i32)], t: &[(&str, &str)]| ProcessedWay {
            id,
            nodes: line(points),
            tags: tags(t),
        };
        let street = [
            ("highway", "unclassified"),
            ("lit", "yes"),
            ("surface", "asphalt"),
        ];
        let pond = [(420, 18), (450, 18), (450, 34), (420, 34), (420, 18)];
        let mut all = vec![
            way(7, &[(10, 0), (150, 12), (340, 12)], &street),
            way(8, &[(340, 12), (900, 30)], &street),
            way(20, &[(180, 17), (260, 18)], &[("railway", "rail")]),
            way(21, &[(379, 60), (385, 0)], &[("waterway", "stream")]),
            way(22, &pond, &[("natural", "water")]),
        ];
        for i in 0..22 {
            if i != 15 {
                let (x, t) = (20 + i * 40, if i == 13 { "7" } else { "1" });
                let house = [(x, 40), (x + 12, 40), (x + 12, 50), (x, 50), (x, 40)];
                let t = [("building", "house"), ("building:levels", t)];
                all.push(way(100 + i as u64, &house, &t));
            }
        }
        let pole = ProcessedNode {
            id: 99,
            tags: [("power".to_string(), "pole".to_string())].into(),
            x: 800,
            z: 0,
        };
        (all, vec![pole])
    }

    type Seen = [std::collections::BTreeSet<(i32, i32, String)>; 3];

    /// The poles, the cells of the wires and the lamps an area from `x0` to `x1` writes. It
    /// builds `halo` further and is given the map's data `pad` past that; the parser then
    /// keeps what touches the built area.
    fn built_in(x0: i32, x1: i32, halo: i32, pad: i32) -> Seen {
        let rect = |by: i32| XZBBox::rect_from_min_max(x0 - by, -300, x1 + by, 300).unwrap();
        let (area, clip) = (rect(halo), rect(halo + pad));
        let mut places = Places::with(Box::new(|_, _| (44.425, 26.275)), 1.0, &clip);
        let (ways, nodes) = village();
        let mut elements = Vec::new();
        for node in nodes
            .iter()
            .filter(|n| clip.contains(&XZPoint::new(n.x, n.z)))
        {
            places.node(node);
        }
        for mut way in ways {
            if !way_touches_rect(&way.nodes, &clip) {
                continue;
            }
            places.way(&mut way.tags, way.id, &way.nodes);
            let kept = cut(&way, clip.min_x(), clip.max_x());
            elements.extend(
                kept.filter(|w| way_touches_rect(&w.nodes, &area))
                    .map(ProcessedElement::Way),
            );
        }
        places.finish(&mut elements, &area);
        let own = |x: i32| (x0..x1).contains(&x);
        let mut seen = Seen::default();
        for element in &elements {
            match element {
                ProcessedElement::Node(n) if own(n.x) => {
                    seen[0].insert((n.x, n.z, n.tags[POLE_TAG].clone()));
                }
                ProcessedElement::Way(w) => {
                    if let Some(two) = w.tags.get(WIRES_TAG) {
                        let cells = cells_along(&w.nodes).filter(|c| own(c.0));
                        seen[1].extend(cells.map(|(x, z)| (x, z, two.clone())));
                    }
                    for s in w.tags.get(LAMPS_TAG).map_or(Vec::new(), |t| read_spots(t)) {
                        if own(s[0]) {
                            seen[2].insert((s[0], s[1], format!("{} {}", s[2], s[3])));
                        }
                    }
                }
                _ => {}
            }
        }
        seen
    }

    #[test]
    fn a_street_built_as_one_area_and_as_two_is_the_same() {
        use crate::one_world::{CLIP_PAD_BLOCKS as PAD, PIECE_HALO_BLOCKS as HALO};
        let whole = built_in(0, 960, HALO, PAD);
        let poles = whole[0].len();
        assert!((12..24).contains(&poles), "{poles} poles");
        assert!(whole[1].len() > 200 && !whole[2].is_empty());
        let in_two = |seam: i32, halo: i32, pad: i32| {
            let mut both = built_in(0, seam, halo, pad);
            for (b, r) in both.iter_mut().zip(built_in(seam, 960, halo, pad)) {
                b.extend(r);
            }
            both
        };
        for seam in (40..920).step_by(3) {
            assert_eq!(in_two(seam, HALO, PAD), whole, "seam at {seam}");
        }
        // The test sees it when a piece knows no more than the area it builds.
        assert!((40..920)
            .step_by(3)
            .any(|seam| in_two(seam, HALO, 0) != whole));
    }

    #[test]
    fn no_wire_is_hung_aslant() {
        let area = XZBBox::rect_from_min_max(-100, -100, 100, 100).unwrap();
        let places = Places::with(Box::new(|_, _| (44.425, 26.275)), 1.0, &area);
        let pole = |x, z| Pole { x, z, out: (0, 1) };
        assert!(places.facts.span(&pole(0, 0), &pole(24, 2), 8).is_some());
        assert!(places.facts.span(&pole(0, 0), &pole(24, 12), 8).is_none());
    }

    #[test]
    fn poles_keep_off_tracks_water_and_the_poles_of_the_map() {
        let [poles, ..] = built_in(0, 960, 32, 128);
        let beside = |x: i32| poles.iter().filter(|p| (p.0 - x).abs() < 25).count();
        // The track runs where the poles of this stretch would stand.
        assert!(poles
            .iter()
            .all(|p| !(177..=263).contains(&p.0) || (p.1 - 17).abs() > 3));
        // The stream, the pond, the tower block, and the pole already there.
        assert!(poles.iter().all(|p| (p.0 - 383).abs() > 2));
        assert!(poles
            .iter()
            .all(|p| !(420..=450).contains(&p.0) || p.1 < 18));
        assert_eq!(beside(546), 0, "{poles:?}");
        assert_eq!(beside(800), 0, "{poles:?}");
        assert!(beside(100) > 0);
    }

    #[test]
    fn a_trodden_path_has_bare_soil_in_places_with_the_style_alone() {
        use crate::block_definitions::DIRT_PATH;
        use crate::element_processing::highways::paving_block;
        let area = XZBBox::rect_from_xz_lengths(200.0, 100.0).unwrap();
        let land = Land::survey(&[], &area, 1.0, |_, _| (45.0, 25.0));
        let soil = |land: Option<&Land>| {
            let cells = (0..200).flat_map(|x| (0..3).map(move |z| (x, z)));
            cells
                .filter(|&(x, z)| paving_block(land, x, z, &[DIRT_PATH]) == COARSE_DIRT)
                .count()
        };
        assert_eq!(soil(None), 0);
        assert!(
            (30..240).contains(&soil(Some(&land))),
            "{}",
            soil(Some(&land))
        );
    }

    #[test]
    fn a_paved_street_has_earth_along_it_where_streets_are_mostly_earth() {
        let street = |road: &str, more: &[(&str, &str)]| {
            let mut t = tags(&[("highway", "secondary"), ("arnis:road", road)]);
            t.extend(tags(more));
            ProcessedElement::Way(ProcessedWay {
                id: 1,
                nodes: line(&[(0, 0), (200, 0)]),
                tags: t,
            })
        };
        let area = XZBBox::rect_from_min_max(0, -64, 200, 64).unwrap();
        let at = |place: (f64, f64), way| Land::survey(&[way], &area, 1.0, |_, _| place);
        let edge = |land: &Land| (1..20).find(|&z| !land.on_bare_street(50, z)).unwrap();
        let (nairobi, cluj) = ((-1.292, 36.77), (46.77, 23.59));
        let land = at(nairobi, street("KE t", &[]));
        let z = edge(&land);
        let earth = (10..190)
            .filter(|&x| land.worn_edge(x, z) == Some(TERRACOTTA))
            .count();
        assert!(z > 1 && earth > 120, "{z} {earth}");
        assert!(land.worn_edge(50, z + 1).is_none() && land.verge(50, z + 1).is_some());
        assert!(land.verge(50, z + 3).is_none());
        // Not in the centre, beside a mapped pavement, or in Romania.
        assert_eq!(edge(&at(nairobi, street("KE c", &[]))), 1);
        assert_eq!(
            edge(&at(nairobi, street("KE t", &[("sidewalk", "both")]))),
            1
        );
        assert_eq!(edge(&at(cluj, street("RO t", &[]))), 1);
    }

    #[test]
    fn the_painted_kerb_stops_under_a_bridge() {
        let way = |id, points: &[(i32, i32)], t: &[(&str, &str)]| {
            ProcessedElement::Way(ProcessedWay {
                id,
                nodes: line(points),
                tags: tags(t),
            })
        };
        let elements = [
            way(1, &[(0, 0), (200, 0)], &[("highway", "primary")]),
            way(
                2,
                &[(100, -60), (100, 60)],
                &[("railway", "rail"), ("bridge", "viaduct")],
            ),
            // Cross Road C in Mumbai, which the map gives no bridge.
            way(
                3,
                &[(150, -60), (150, 60)],
                &[("highway", "secondary"), ("layer", "1")],
            ),
        ];
        let area = XZBBox::rect_from_min_max(0, -64, 200, 64).unwrap();
        let mumbai = Land::survey(&elements, &area, 1.0, |_, _| (19.115, 72.865));
        let painted = |x| matches!(mumbai.kerb(x, 6, true), Some(BLACK_CONCRETE | QUARTZ_BLOCK));
        assert!((10..90).all(painted));
        assert!(!(95..=105).any(painted));
        assert!((110..140).all(painted));
        assert!(!(145..=155).any(painted));
    }

    #[test]
    fn a_japanese_avenue_has_trees_and_a_rail() {
        let area = XZBBox::rect_from_min_max(0, 0, 100, 100).unwrap();
        let built = |code: &str, lined: &[(&str, &str)]| {
            let mut facts = Facts::new(&area, 1.0);
            let mut pairs = vec![("highway", "secondary")];
            pairs.extend_from_slice(lined);
            let mut t = tags(&pairs);
            t.insert(ROAD_TAG.to_string(), format!("{code} c"));
            facts.way(&t, 1, &line(&[(10, 50), (90, 50)]), 1.0);
            let mut out = Vec::new();
            facts.add_avenues(&mut out, &area, 1.0);
            let trees = out
                .iter()
                .filter(|e| e.tags().contains_key("natural"))
                .count();
            let rails = out
                .iter()
                .filter(|e| e.tags().contains_key("barrier"))
                .count();
            (trees, rails)
        };
        let (trees, rails) = built("JP", &[]);
        assert!(trees >= 12 && rails >= 8, "{trees} {rails}");
        assert_eq!(built("DE", &[]), (0, 0));
        let (one_side, no_rail) = built("DE", &[("tree_lined", "left")]);
        assert!(one_side >= 6 && no_rail == 0);
    }

    #[test]
    fn a_lane_between_close_houses_is_paved_and_a_street_with_front_gardens_is_not() {
        let area = XZBBox::rect_from_min_max(0, 0, 200, 200).unwrap();
        let node = |x, z| ProcessedNode {
            id: 0,
            x,
            z,
            tags: Default::default(),
        };
        let mut facts = Facts::new(&area, 1.0);
        let house = tags(&[("building", "yes")]);
        // Walls 4 blocks either side of z = 50, 12 either side of z = 150.
        for (z, off) in [(50, 4), (150, 12)] {
            for z in [z - off, z + off] {
                facts.way(&house, 1, &[node(10, z), node(190, z)], 1.0);
            }
        }
        let lane = tags(&[("highway", "residential"), (ROAD_TAG, "ES v")]);
        let mut elements = Vec::new();
        for (id, z) in [(2, 50), (3, 150)] {
            let nodes = vec![node(10, z), node(190, z)];
            facts.way(&lane, id, &nodes, 1.0);
            elements.push(ProcessedElement::Way(ProcessedWay {
                id,
                nodes,
                tags: lane.clone(),
            }));
        }
        facts.pave_lanes(&mut elements, 1.0);
        let surface = |i: usize| elements[i].tags().get("surface").map(String::as_str);
        assert_eq!((surface(0), surface(1)), (Some("paving_stones"), None));
        // A surface on the map stays, and two lanes are a street.
        for more in [("surface", "asphalt"), ("lanes", "2")] {
            let t = tags(&[("highway", "residential"), (ROAD_TAG, "ES v"), more]);
            assert!(!unsurfaced_lane("residential", &t));
        }
    }
}
