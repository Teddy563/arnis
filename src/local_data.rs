//! `--local-data <root>`: OSM, Overture buildings and Mapterhorn elevation read from files on
//! this machine instead of over the network, so a run needs no internet for them.
//!
//! The root holds (usually as symlinks, so a refresh switches by renaming one link):
//!   osm/                   an arnis-tiles archive folder (archives.json + *.pmtiles)
//!   overture.pmtiles       an Overture buildings archive (one release)
//!   mapterhorn.pmtiles     the Mapterhorn planet, zoom 0-12
//!   mapterhorn-coverage.json  optional: Mapterhorn's download_urls.json, which tells where
//!                          finer (laser) levels exist, for `--elevation-online-hires`
//!   field-parcels.pmtiles  optional: a farm register's field blocks (`--field-parcels`)
//!
//! Each file can also be given on its own: `--osm-tiles-url <folder>`, `--overture-pmtiles`,
//! `--elevation-pmtiles`.

use crate::coordinate_system::geographic::LLBBox;
use crate::overture::pmtiles::Archive;
use colored::Colorize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

/// The finest level the planet file holds. Finer levels exist only where a laser survey
/// does, in Mapterhorn's per-region files.
pub const PLANET_MAX_ZOOM: u8 = 12;
/// PMTiles tile type 4: WebP.
pub(crate) const TILE_TYPE_WEBP: u8 = 4;

pub struct LocalData {
    /// The Overture file, when it is there.
    overture: Option<PathBuf>,
    /// The release the Overture file was named as (its folder), for the online fallback.
    overture_release: Option<String>,
    /// Why a named file is not used: (reason, detail). That source goes online for the run.
    overture_trouble: Option<(&'static str, String)>,
    elevation: Option<LocalDem>,
    elevation_trouble: Option<(&'static str, String)>,
}

pub struct LocalDem {
    archive: Mutex<Archive>,
    /// With `--elevation-online-hires`: the finest zoom per z6 tile, from the coverage file.
    hires: Option<HashMap<(u32, u32), u8>>,
    /// The finest level read from the file.
    max_zoom: u8,
}

static LOCAL: OnceLock<LocalData> = OnceLock::new();

/// The paths the arguments name, checked. `root` fills in what the single flags leave unset.
pub struct Paths {
    pub osm: Option<PathBuf>,
    pub overture: Option<PathBuf>,
    pub elevation: Option<PathBuf>,
    pub coverage: Option<PathBuf>,
}

pub fn paths(
    root: Option<&Path>,
    overture: Option<&Path>,
    elevation: Option<&Path>,
) -> Result<Paths, String> {
    // With the fallback on, a missing file is not an error: that source goes online (init).
    let lenient = crate::local_fallback::enabled();
    let need = |p: PathBuf| -> Result<PathBuf, String> {
        if p.exists() || lenient {
            Ok(p)
        } else {
            Err(format!("--local-data: {} is missing", p.display()))
        }
    };
    let mut out = Paths {
        osm: None,
        overture: overture.map(Path::to_path_buf),
        elevation: elevation.map(Path::to_path_buf),
        coverage: None,
    };
    if let Some(root) = root {
        need(root.join("osm").join("archives.json"))?;
        out.osm = Some(root.join("osm"));
        if out.overture.is_none() {
            out.overture = Some(need(root.join("overture.pmtiles"))?);
        }
        if out.elevation.is_none() {
            out.elevation = Some(need(root.join("mapterhorn.pmtiles"))?);
        }
        out.coverage = Some(root.join("mapterhorn-coverage.json")).filter(|p| p.exists());
    }
    // A planet given on its own: the coverage file beside it.
    if out.coverage.is_none() {
        out.coverage = out
            .elevation
            .as_ref()
            .map(|e| e.with_file_name("mapterhorn-coverage.json"))
            .filter(|p| p.exists());
    }
    for p in [&out.overture, &out.elevation].into_iter().flatten() {
        if !is_url(p) && !p.is_file() && !(lenient && !p.exists()) {
            return Err(format!("{}: not a file", p.display()));
        }
    }
    Ok(out)
}

/// Opens the archives once for the process. Call before any fetch. With the fallback on, a
/// file that is missing or cannot be opened sends its source online for this run (said once
/// here, logged at its first fetch); otherwise it is an error.
pub fn init(p: &Paths, online_hires: bool) -> Result<(), String> {
    let lenient = crate::local_fallback::enabled();
    let mut elevation_trouble = None;
    let elevation = match &p.elevation {
        None => None,
        Some(path) => match open_dem(path, p.coverage.as_deref(), online_hires) {
            Ok(dem) => Some(dem),
            Err((reason, e)) if lenient => {
                eprintln!(
                    "{} local elevation file {}: {e}; this run reads elevation online.",
                    "Warning:".yellow().bold(),
                    path.display()
                );
                elevation_trouble = Some((reason, e));
                None
            }
            Err((_, e)) => return Err(e),
        },
    };
    let overture_release = p.overture.as_deref().and_then(release_of);
    let (overture, overture_trouble) = match &p.overture {
        Some(path) if !path.is_file() => {
            eprintln!(
                "{} local Overture file {} is missing; this run reads Overture online (release {}).",
                "Warning:".yellow().bold(),
                path.display(),
                overture_release.as_deref().unwrap_or("unknown")
            );
            (None, Some(("file-missing", path.display().to_string())))
        }
        other => (other.clone(), None),
    };
    let _ = LOCAL.set(LocalData {
        overture,
        overture_release,
        overture_trouble,
        elevation,
        elevation_trouble,
    });
    Ok(())
}

/// A file on an HTTP server (`--mini-earth URL`), read by range.
fn is_url(path: &Path) -> bool {
    path.to_string_lossy().starts_with("http")
}

fn open_dem(
    path: &Path,
    coverage: Option<&Path>,
    online_hires: bool,
) -> Result<LocalDem, (&'static str, String)> {
    if !is_url(path) && !path.exists() {
        return Err(("file-missing", format!("{} is missing", path.display())));
    }
    let client = crate::phone::client();
    let archive = Archive::open_allowing(&client, &path.to_string_lossy(), None, &[TILE_TYPE_WEBP])
        .map_err(|e| ("file-unreadable", format!("{}: {e}", path.display())))?;
    let hires = if online_hires {
        let cov = coverage.ok_or((
            "coverage-missing",
            "--elevation-online-hires needs mapterhorn-coverage.json beside the planet".to_string(),
        ))?;
        Some(read_coverage(cov).map_err(|e| ("coverage-unreadable", e))?)
    } else {
        None
    };
    let max_zoom = if crate::mini_earth::on() {
        archive.max_zoom()
    } else {
        PLANET_MAX_ZOOM
    };
    Ok(LocalDem {
        max_zoom,
        archive: Mutex::new(archive),
        hires,
    })
}

/// The release folder a file sits in (`.../2026-11-18.0/buildings-lite.pmtiles`), following
/// symlinks even when their target is gone.
fn release_of(path: &Path) -> Option<String> {
    let mut p = path.to_path_buf();
    for _ in 0..8 {
        match std::fs::read_link(&p) {
            Ok(t) => p = p.parent().map_or(t.clone(), |d| d.join(&t)),
            Err(_) => break,
        }
    }
    let name = p.parent()?.file_name()?.to_str()?;
    crate::overture::cache::is_valid_release(name).then(|| name.to_string())
}

/// z6 tile -> finest zoom of the laser levels, from download_urls.json (empty files left out).
fn read_coverage(path: &Path) -> Result<HashMap<(u32, u32), u8>, String> {
    #[derive(serde::Deserialize)]
    struct Item {
        name: String,
        size: u64,
        min_zoom: u8,
        max_zoom: u8,
    }
    #[derive(serde::Deserialize)]
    struct Urls {
        items: Vec<Item>,
    }
    let urls: Urls = serde_json::from_slice(
        &std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?,
    )
    .map_err(|e| format!("{}: {e}", path.display()))?;
    let mut out = HashMap::new();
    for it in urls.items {
        // `6-x-y.pmtiles`; an empty archive is a few hundred bytes of header.
        let parts: Vec<&str> = it.name.trim_end_matches(".pmtiles").split('-').collect();
        if parts.len() != 3 || parts[0] != "6" || it.size < 4096 || it.min_zoom <= PLANET_MAX_ZOOM {
            continue;
        }
        if let (Ok(x), Ok(y)) = (parts[1].parse(), parts[2].parse()) {
            out.insert((x, y), it.max_zoom);
        }
    }
    Ok(out)
}

pub fn overture() -> Option<&'static Path> {
    LOCAL.get().and_then(|l| l.overture.as_deref())
}

/// Whether a local Overture file was named (present or not).
pub fn overture_named() -> bool {
    LOCAL
        .get()
        .is_some_and(|l| l.overture.is_some() || l.overture_trouble.is_some())
}

/// The release the online fallback reads: the local file's folder, else the release this
/// machine last read online.
pub fn overture_online_release() -> Option<String> {
    LOCAL
        .get()
        .and_then(|l| l.overture_release.clone())
        .or_else(crate::overture::cache::last_good_release)
}

pub fn overture_trouble() -> Option<&'static (&'static str, String)> {
    LOCAL.get().and_then(|l| l.overture_trouble.as_ref())
}

pub fn elevation_trouble() -> Option<&'static (&'static str, String)> {
    LOCAL.get().and_then(|l| l.elevation_trouble.as_ref())
}

/// The release a local Overture file is: the name of its folder after symlinks
/// (`.../2026-11-18.0/buildings.pmtiles`), else `local`.
pub fn overture_release() -> String {
    LOCAL
        .get()
        .and_then(|l| l.overture_release.clone())
        .unwrap_or_else(|| "local".to_string())
}

pub fn elevation() -> Option<&'static LocalDem> {
    LOCAL.get().and_then(|l| l.elevation.as_ref())
}

impl LocalDem {
    /// The zoom to read `bbox` at, when the grid alone would pick `wanted`: the planet's z12
    /// at most, or with `--elevation-online-hires` the finest laser level of the z6 tiles the
    /// box touches. A function of the place, so neighbouring jobs read the same levels.
    pub fn zoom_for(&self, bbox: &LLBBox, wanted: u8) -> u8 {
        let top = self
            .hires
            .as_ref()
            .and_then(|cov| {
                let (x0, y0) = z6_tile(bbox.min().lng(), bbox.max().lat());
                let (x1, y1) = z6_tile(bbox.max().lng(), bbox.min().lat());
                (x0..=x1)
                    .flat_map(|x| (y0..=y1).map(move |y| (x, y)))
                    .filter_map(|k| cov.get(&k).copied())
                    .max()
            })
            .unwrap_or(self.max_zoom);
        wanted.min(top.max(self.max_zoom))
    }

    /// Whether level `z` comes from the planet file (else from the network).
    pub fn holds(&self, z: u8) -> bool {
        z <= self.max_zoom
    }

    /// The tile's WebP bytes, `None` where the planet holds none (open sea, as a 404 online).
    pub fn tile(&self, z: u8, x: u32, y: u32) -> Result<Option<Vec<u8>>, String> {
        let client = crate::phone::client();
        let mut a = self.archive.lock().unwrap_or_else(|e| e.into_inner());
        match a.locate(&client, z, x, y)? {
            None => Ok(None),
            Some(loc) if loc.length == 0 => Ok(None),
            Some(loc) => a.tile(&client, z, x, y, loc).map(Some),
        }
    }
}

fn z6_tile(lng: f64, lat: f64) -> (u32, u32) {
    let (x, y) = crate::overture::pmtiles::lonlat_to_tile(lng, lat, 6);
    (x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coverage_keeps_only_real_laser_files() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("c.json");
        std::fs::write(
            &p,
            r#"{"version":"x","items":[
              {"name":"planet.pmtiles","size":9,"min_zoom":0,"max_zoom":12},
              {"name":"6-33-22.pmtiles","size":900000,"min_zoom":13,"max_zoom":17},
              {"name":"6-0-20.pmtiles","size":299,"min_zoom":13,"max_zoom":13}]}"#,
        )
        .unwrap();
        let c = read_coverage(&p).unwrap();
        assert_eq!(c.len(), 1);
        assert_eq!(c[&(33, 22)], 17);
    }

    #[test]
    fn the_release_is_the_folder_even_when_the_file_is_gone() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            release_of(
                &dir.path()
                    .join("2026-11-18.0")
                    .join("buildings-lite.pmtiles")
            )
            .as_deref(),
            Some("2026-11-18.0")
        );
        // A link whose target was removed still names the target's release.
        let link = dir.path().join("overture.pmtiles");
        std::os::unix::fs::symlink("/nowhere/2026-10-22.0/buildings.pmtiles", &link).unwrap();
        assert_eq!(release_of(&link).as_deref(), Some("2026-10-22.0"));
        assert_eq!(release_of(&dir.path().join("x.pmtiles")), None);
    }

    #[test]
    fn a_missing_file_is_no_error_with_the_fallback_on() {
        let dir = tempfile::tempdir().unwrap();
        let gone = dir
            .path()
            .join("2026-11-18.0")
            .join("buildings-lite.pmtiles");
        let p = paths(
            None,
            Some(&gone),
            Some(&dir.path().join("mapterhorn.pmtiles")),
        )
        .unwrap();
        assert_eq!(p.overture.as_deref(), Some(gone.as_path()));
        let e = open_dem(p.elevation.as_deref().unwrap(), None, false)
            .err()
            .unwrap();
        assert_eq!(e.0, "file-missing");
    }
}
