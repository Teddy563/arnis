//! Claimed land: what the map says is in use, where no structure may stand.
//!
//! Own rules, from the contract's list (settlements, parks, pitches, amenities, airfields,
//! military, tourist and historic sites) and what a map also shows as in use: built, farmed or
//! dug land, ways and rails.

use crate::bresenham::bresenham_line;
use crate::coordinate_system::cartesian::XZBBox;
use crate::element_processing::merge_way_segments;
use crate::element_processing::waterways::{is_underground_waterway, waterway_width};
use crate::floodfill::flood_fill_area;
use crate::floodfill_cache::CoordinateBitmap;
use crate::osm_parser::{ProcessedElement, ProcessedMemberRole, ProcessedNode};
use std::collections::HashMap;

pub struct SurfaceMasks {
    claimed: CoordinateBitmap,
    /// Mapped canals, ditches, drains and streams with a little of their banks.
    channels: CoordinateBitmap,
}

impl SurfaceMasks {
    pub fn claimed(&self, x: i32, z: i32) -> bool {
        self.claimed.contains(x, z)
    }

    pub fn channel(&self, x: i32, z: i32) -> bool {
        self.channels.contains(x, z)
    }
}

/// Marks a mapped open channel; no wreck or ruin lies in one.
fn channel(
    channels: &mut CoordinateBitmap,
    tags: &HashMap<String, String>,
    nodes: &[ProcessedNode],
) {
    let Some(kind) = tags.get("waterway").map(String::as_str) else {
        return;
    };
    if !matches!(kind, "canal" | "ditch" | "drain" | "stream" | "brook")
        || is_underground_waterway(tags)
    {
        return;
    }
    let r = waterway_width(kind, tags, 1.0) / 2 + 4;
    for pair in nodes.windows(2) {
        for (x, _, z) in bresenham_line(pair[0].x, 0, pair[0].z, pair[1].x, 0, pair[1].z) {
            square(channels, x, z, r);
        }
    }
}

/// Tags that claim land whatever their value.
const KEYS: [&str; 13] = [
    "aeroway", "amenity", "building", "highway", "historic", "landuse", "leisure", "man_made",
    "military", "place", "power", "railway", "tourism",
];

/// Land uses and places that are only a name for wild land.
const WILD: [&str; 8] = [
    "forest",
    "grass",
    "greenfield",
    "island",
    "islet",
    "locality",
    "region",
    "archipelago",
];

/// How far round a mapped point its claim reaches.
fn reach(key: &str, value: &str) -> i32 {
    match (key, value) {
        ("place", "city") => 300,
        ("place", "town") => 200,
        ("place", "village" | "suburb") => 100,
        ("place", _) => 48,
        _ => 8,
    }
}

fn claim(tags: &HashMap<String, String>) -> Option<(&str, &str)> {
    KEYS.iter().find_map(|&key| {
        let value = tags.get(key)?.as_str();
        let wild = matches!(key, "landuse" | "place") && WILD.contains(&value);
        (value != "no" && !wild).then_some((key, value))
    })
}

fn line(claimed: &mut CoordinateBitmap, nodes: &[ProcessedNode]) {
    for pair in nodes.windows(2) {
        for (x, _, z) in bresenham_line(pair[0].x, 0, pair[0].z, pair[1].x, 0, pair[1].z) {
            square(claimed, x, z, 3);
        }
    }
}

fn square(claimed: &mut CoordinateBitmap, x: i32, z: i32, r: i32) {
    for dx in -r..=r {
        for dz in -r..=r {
            claimed.set(x + dx, z + dz);
        }
    }
}

/// The outline, and the inside of a closed one.
fn area(claimed: &mut CoordinateBitmap, nodes: &[ProcessedNode]) {
    line(claimed, nodes);
    let closed = nodes.len() > 3
        && nodes
            .first()
            .zip(nodes.last())
            .is_some_and(|(a, b)| a.x == b.x && a.z == b.z);
    if closed {
        let ring: Vec<(i32, i32)> = nodes.iter().map(|n| (n.x, n.z)).collect();
        for (x, z) in flood_fill_area(&ring, None) {
            claimed.set(x, z);
        }
    }
}

pub fn collect_masks(elements: &[ProcessedElement], xzbbox: &XZBBox) -> SurfaceMasks {
    let mut claimed = CoordinateBitmap::new(xzbbox);
    let mut channels = CoordinateBitmap::new(xzbbox);
    for element in elements {
        if let ProcessedElement::Way(w) = element {
            channel(&mut channels, &w.tags, &w.nodes);
        }
        let Some((key, value)) = claim(element.tags()) else {
            continue;
        };
        match element {
            ProcessedElement::Node(n) => square(&mut claimed, n.x, n.z, reach(key, value)),
            ProcessedElement::Way(w) => area(&mut claimed, &w.nodes),
            ProcessedElement::Relation(r) => {
                // Holes of a multipolygon stay claimed: a courtyard is part of the site.
                let mut rings: Vec<Vec<ProcessedNode>> = r
                    .members
                    .iter()
                    .filter(|m| m.role == ProcessedMemberRole::Outer)
                    .map(|m| m.way.nodes.clone())
                    .collect();
                merge_way_segments(&mut rings);
                for ring in &rings {
                    area(&mut claimed, ring);
                }
            }
        }
    }
    SurfaceMasks { claimed, channels }
}
