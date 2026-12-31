//! Loads only the pieces of a Mini Earth that one area needs, before the world is touched.

use super::Data;
use crate::coordinate_system::geographic::LLBBox;
use crate::local_data::TILE_TYPE_WEBP;
use crate::overture::pmtiles::{self, Archive, TILE_TYPE_UNKNOWN};
use std::collections::HashSet;

/// How far past the area the run reads (coasts, rivers, hill shapes), in degrees: 300 blocks.
const MARGIN: f64 = 0.003;
const METRES: f64 = 111_319.49;

/// `archives.json`, kept like every other piece.
fn archives(url: &str) -> Result<serde_json::Value, String> {
    let at = format!("{url}/archives.json");
    let slot = crate::mini_ranges::slot(&at, 0, 0);
    let bytes = match slot.as_ref().and_then(|s| s.read()) {
        Some(b) => b,
        None => {
            let body = super::get_bytes(&at).map_err(|e| {
                eprintln!("{e}");
                crate::mini_ranges::NO_INTERNET.to_string()
            })?;
            if let Some(slot) = &slot {
                slot.store("", "", &body);
            }
            body
        }
    };
    serde_json::from_slice(&bytes).map_err(|e| format!("{at}: {e}"))
}

/// The tiles of one archive over `bbox`, at `zoom` or the archive's finest.
fn tiles(
    at: &str,
    kind: u8,
    zoom: u8,
    bbox: &LLBBox,
    load: bool,
    each: &mut dyn FnMut(u64),
) -> Result<(), String> {
    let client = crate::phone::client();
    let mut archive = Archive::open_allowing(&client, at, None, &[kind])?;
    let zoom = zoom.min(archive.max_zoom());
    let (x0, x1, y0, y1) = pmtiles::tile_range(bbox, zoom);
    // Many sea tiles share one entry.
    let mut seen = HashSet::new();
    for x in x0..=x1 {
        for y in y0..=y1 {
            let Some(loc) = archive.locate(&client, zoom, x, y)? else {
                continue;
            };
            let length = u64::from(loc.length);
            let held = crate::mini_ranges::slot(at, loc.offset, length).is_some_and(|s| s.holds());
            if length == 0 || held || !seen.insert(loc.offset) {
                continue;
            }
            if load {
                archive.tile(&client, zoom, x, y, loc)?;
            }
            each(length);
        }
    }
    Ok(())
}

/// Calls `each` with the size of every piece of `area` that is not on this computer yet,
/// after loading it if `load`.
pub(super) fn pieces(
    url: &str,
    data: &Data,
    heights: &str,
    [s, w, n, e]: [f64; 4],
    load: bool,
    each: &mut dyn FnMut(u64),
) -> Result<(), String> {
    crate::mini_ranges::pin(url);
    let small = crate::mini_earth::small_files(url, &data.manifest, heights, load)?;
    if small > 0 {
        each(small);
    }
    let area = [s - MARGIN, w - MARGIN, n + MARGIN, e + MARGIN];
    let bbox = LLBBox::new(area[0], area[1], area[2], area[3])?;
    // One block is one metre of the made-up map.
    let zoom = crate::elevation::providers::mapterhorn::choose_zoom(
        &bbox,
        ((e - w) * METRES).max(1.0) as usize,
        ((n - s) * METRES).max(1.0) as usize,
    );
    tiles(
        &format!("{url}/{heights}"),
        TILE_TYPE_WEBP,
        zoom,
        &bbox,
        load,
        each,
    )?;
    let index = archives(url)?;
    let zoom = index["zoom"].as_u64().unwrap_or(13) as u8;
    for name in index["archives"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| a["file"].as_str())
        .filter(|n| super::plain_name(n))
    {
        tiles(
            &format!("{url}/{name}"),
            TILE_TYPE_UNKNOWN,
            zoom,
            &bbox,
            load,
            each,
        )?;
    }
    for (name, magic) in [("cover", b"MCV1"), ("canopy", b"MCH1"), ("biome", b"MBI1")] {
        let file = format!("{name}.pmtiles");
        if data.manifest["files"][&file].is_object() {
            let missing =
                crate::mini_earth::grid_area(&format!("{url}/{file}"), magic, area, load)?;
            if missing > 0 {
                each(missing);
            }
        }
    }
    Ok(())
}
