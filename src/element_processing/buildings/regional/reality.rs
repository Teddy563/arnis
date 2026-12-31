//! How near the guessed storeys come to mapped ones. Off unless `ARNIS_REALITY` names a file: the
//! run then writes one line per building into it and ends before a block is set. With
//! `ARNIS_REALITY_HIDE=0.5` half of the buildings with a mapped height lose it first, so the
//! table holds the truth beside the guess; with `ARNIS_REALITY_HIDE=low` one in a hundred of the
//! common buildings keeps it and every other one of the highest tenth, as mappers begin a town.

use super::*;
use std::fmt::Write;

/// Where a building's height came from before any was hidden: `osm`, `overture` or `laser`.
const SOURCE: &str = "arnis:reality_source";
/// The storeys taken off a building.
const HIDDEN: &str = "arnis:reality_hidden";
/// What `mark` decided the place from.
pub(super) const FACTS: &str = "arnis:reality_facts";

fn file() -> Option<std::path::PathBuf> {
    std::env::var_os("ARNIS_REALITY").map(Into::into)
}

pub fn on() -> bool {
    file().is_some()
}

fn tags_of(e: &mut ProcessedElement) -> Option<&mut HashMap<String, String>> {
    match e {
        ProcessedElement::Way(w) => Some(&mut w.tags),
        ProcessedElement::Relation(r) => Some(&mut r.tags),
        ProcessedElement::Node(_) => None,
    }
}

fn storeys(tags: &HashMap<String, String>) -> Option<f64> {
    levels_around::mapped_levels(tags)
        .or_else(|| parse_building_height_tag(tags).map(|h| (h / 3.3).round().max(1.0)))
}

/// Before the laser and Overture fill any: these heights are OSM's own.
pub fn note_mapped(elements: &mut [ProcessedElement]) {
    if !on() {
        return;
    }
    for tags in elements.iter_mut().filter_map(tags_of) {
        if tags.contains_key("building") && has_mapped_height(tags) {
            tags.insert(SOURCE.into(), "osm".into());
        }
    }
}

/// Before anything goes by the storeys around.
pub fn hide(elements: &mut [ProcessedElement]) {
    if !on() {
        return;
    }
    let mode = std::env::var("ARNIS_REALITY_HIDE").unwrap_or_default();
    let share = mode.parse::<f64>().unwrap_or(0.0);
    let mut all: Vec<f64> = elements
        .iter()
        .map(ProcessedElement::tags)
        .filter(|t| t.contains_key("building") && !t.contains_key("building:part"))
        .filter_map(storeys)
        .collect();
    all.sort_by(f64::total_cmp);
    let high = all.get(all.len() * 9 / 10).copied().unwrap_or(0.0);
    for e in elements {
        let (id, overture) = (e.id(), crate::overture::is_overture_id(e.id()));
        let Some(tags) = tags_of(e) else { continue };
        if !tags.contains_key("building") || tags.contains_key("building:part") {
            continue;
        }
        let Some(real) = storeys(tags) else { continue };
        if !tags.contains_key(SOURCE) {
            let from = overture || tags.contains_key("arnis:height_source");
            let from = if from { "overture" } else { "laser" };
            tags.insert(SOURCE.into(), from.into());
        }
        let share = match (mode == "low", real >= high) {
            (true, true) => 0.5,
            (true, false) => 0.99,
            _ => share,
        };
        if element_rng(id ^ 0x4EA1_17E5_0000_0001).random_bool(share) {
            for key in ["height", "building:height", "est_height", "building:levels"] {
                tags.remove(key);
            }
            tags.retain(|k, _| !k.starts_with("roof:"));
            tags.insert(HIDDEN.into(), real.to_string());
        }
    }
}

/// The storeys `generate_buildings` would give a building.
fn built(e: &ProcessedElement, heights: &NeighbourHeights, scale: f64) -> f64 {
    let tags = e.tags();
    if let Some(mapped) = storeys(tags) {
        return mapped;
    }
    let kind = tags.get("building").map_or("yes", String::as_str);
    let cells = levels_around::rings(e)
        .iter()
        .map(|r| ring_inner_cells(r))
        .sum();
    let row = match e {
        ProcessedElement::Way(w) => heights.get(&w.id).and_then(|h| takes_row(w, h, scale)),
        _ => None,
    };
    if let Some(row) = row {
        return row.storeys.clamp(1.0, MAX_RISEN_STOREYS);
    }
    match infer_building_height(kind, tags, cells, scale, e.id()) {
        InferredHeight::Levels(levels) => levels,
        InferredHeight::HallBlocks(blocks) => (f64::from(blocks) / 3.5).round().max(1.0),
    }
}

/// Writes the table and ends the run.
pub fn report(elements: &[ProcessedElement], scale: f64) {
    let Some(file) = file() else { return };
    let heights = tagged_neighbour_heights(elements, scale);
    let mut out = String::from(
        "id\tx\tz\tkind\tsource\treal\thidden\tbuilt\tarea\twidth\tlow\taround\tlook\tfacts\n",
    );
    for e in elements {
        let tags = e.tags();
        if !tags.contains_key("building")
            || tags.contains_key("building:part")
            || is_underground_building(tags)
        {
            continue;
        }
        let Some((x0, z0, x1, z1)) = extent(e) else {
            continue;
        };
        let rings = levels_around::rings(e);
        let area = rings.iter().map(|r| ring_area_blocks(r)).sum::<f64>() / (scale * scale);
        let kind = tags.get("building").map_or("yes", String::as_str);
        let get = |k: &str| tags.get(k).map_or("", String::as_str);
        let hidden = tags.get(HIDDEN);
        let real = hidden
            .cloned()
            .or_else(|| storeys(tags).map(|s| s.to_string()));
        let _ = writeln!(
            out,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{area:.0}\t{:.1}\t{}\t{}\t{}\t{}",
            e.id(),
            x0.midpoint(x1),
            z0.midpoint(z1),
            untaken_type(kind, tags),
            get(SOURCE),
            real.unwrap_or_default(),
            u8::from(hidden.is_some()),
            built(e, &heights, scale),
            width_blocks(&rings) / scale,
            get(crate::overture::MEASURED_LOW_TAG),
            get(levels_around::TAG),
            get(TAG),
            get(FACTS),
        );
    }
    if let Err(e) = std::fs::write(&file, out) {
        eprintln!("Could not write {}: {e}", file.display());
        std::process::exit(1);
    }
    std::process::exit(0);
}
