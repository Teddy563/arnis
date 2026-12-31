//! `--mini-earth <DIR>`: a made-up, compressed world map built from an OSM file and an
//! elevation archive at made-up coordinates near 0, 0. Geometry stays at those coordinates;
//! every "where on Earth is this" question goes through [`real_place`], land cover comes from
//! `cover.bin`, and landmark models stand where `models.json` puts them.

use crate::coordinate_system::cartesian::{XZBBox, XZPoint};
use crate::coordinate_system::geographic::LLBBox;
use crate::element_processing::waterways::{capped_waterway_width, is_channel_waterway};
use crate::floodfill_cache::BuildingFootprintBitmap;
use crate::ground::Ground;
use crate::osm_parser::{ProcessedElement, ProcessedNode, ProcessedWay};
use crate::projection::WebMercatorProjection;
use crate::world_editor::WorldEditor;
use std::collections::{HashMap, HashSet};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Lowest height a One World's fixed mapping keeps, so the sea has room below its surface.
pub const LOWEST_M: f64 = -500.0;

static MINI: OnceLock<MiniEarth> = OnceLock::new();
/// The world's projection, to find the mini position of a block for [`alt_at`].
static BLOCKS: OnceLock<WebMercatorProjection> = OnceLock::new();

/// How `models.json` fits a model to its spot (bridges over a narrower river).
#[derive(Clone, Copy, Default, serde::Deserialize)]
pub struct Fit {
    /// Blocks per model metre across the ground (before `--scale`).
    pub scale: Option<f64>,
    /// Layers per model metre (before `--scale`).
    pub vscale: Option<f64>,
    /// Degrees clockwise on top of the world's rotation.
    #[serde(default)]
    pub turn: f64,
}

/// The frame both grid files share: size, centre of the north-west cell, cell step.
#[derive(Clone, Copy)]
pub struct Frame {
    pub w: usize,
    pub h: usize,
    pub lon0: f64,
    pub lat0: f64,
    pub step: f64,
}

/// Magic, w, h, lon0, lat0, step.
const HEADER: usize = 36;

impl Frame {
    #[allow(clippy::neg_cmp_op_on_partial_ord)]
    fn read(file: &mut std::fs::File, magic: &[u8; 4], cell: u64) -> Result<Frame, String> {
        let mut head = [0u8; HEADER];
        file.read_exact(&mut head).map_err(|e| e.to_string())?;
        if &head[..4] != magic {
            return Err(format!(
                "does not start with {}",
                String::from_utf8_lossy(magic)
            ));
        }
        let int = |at: usize| u32::from_le_bytes(head[at..at + 4].try_into().unwrap()) as usize;
        let float = |at: usize| f64::from_le_bytes(head[at..at + 8].try_into().unwrap());
        let frame = Frame {
            w: int(4),
            h: int(8),
            lon0: float(12),
            lat0: float(20),
            step: float(28),
        };
        let want = HEADER as u64 + frame.w as u64 * frame.h as u64 * cell;
        let len = file.metadata().map_err(|e| e.to_string())?.len();
        if frame.w == 0 || frame.h == 0 || !(frame.step > 0.0) || len != want {
            return Err(format!(
                "{} x {} cells should be {want} bytes, the file has {len}",
                frame.w, frame.h
            ));
        }
        Ok(frame)
    }
}

/// The land cover: the flat grid, or `cover.pmtiles` (read by range, also over HTTP). Entry 0
/// of the archive is the MCV1 header, entry 1 + row * cols + col a block of
/// [`BLOCK`] x [`BLOCK`] cells.
#[allow(clippy::large_enum_variant)]
enum Cover {
    Flat(PathBuf),
    Blocks(std::sync::Mutex<Blocks>),
}

const BLOCK: usize = 512;

struct Blocks {
    archive: crate::overture::pmtiles::Archive,
    client: reqwest::blocking::Client,
    read: HashMap<u64, std::sync::Arc<Vec<u8>>>,
}

impl Blocks {
    fn entry(&mut self, id: u64) -> std::io::Result<std::sync::Arc<Vec<u8>>> {
        if let Some(b) = self.read.get(&id) {
            return Ok(b.clone());
        }
        let err = std::io::Error::other::<String>;
        let loc = self
            .archive
            .locate_id(&self.client, id)
            .map_err(err)?
            .ok_or_else(|| err(format!("cover.pmtiles has no entry {id}")))?;
        let bytes = self
            .archive
            .entry(&self.client, id, loc, 16 << 20)
            .map_err(err)?;
        let bytes = std::sync::Arc::new(bytes);
        self.read.insert(id, bytes.clone());
        Ok(bytes)
    }
}

fn is_url(s: &str) -> bool {
    s.starts_with("http://") || s.starts_with("https://")
}

/// Opens `cover.pmtiles` (or another one-byte grid of the same making) at a path or URL.
fn grid_blocks(at: &str, magic: &[u8; 4]) -> Result<(Frame, Cover), String> {
    let client = crate::phone::client();
    let archive = crate::overture::pmtiles::Archive::open_allowing(
        &client,
        at,
        None,
        &[crate::overture::pmtiles::TILE_TYPE_UNKNOWN],
    )?;
    let mut blocks = Blocks {
        archive,
        client,
        read: HashMap::new(),
    };
    let head = blocks.entry(0).map_err(|e| e.to_string())?;
    if head.len() != HEADER || &head[..4] != magic {
        return Err(format!(
            "{at}: no {} header",
            String::from_utf8_lossy(magic)
        ));
    }
    let int = |at: usize| u32::from_le_bytes(head[at..at + 4].try_into().unwrap()) as usize;
    let float = |at: usize| f64::from_le_bytes(head[at..at + 8].try_into().unwrap());
    let frame = Frame {
        w: int(4),
        h: int(8),
        lon0: float(12),
        lat0: float(20),
        step: float(28),
    };
    Ok((frame, Cover::Blocks(std::sync::Mutex::new(blocks))))
}

/// The small files of a Mini Earth served over HTTP, kept in the cache; one is fetched again
/// only when manifest.json names another sha256 for it.
fn mirror(url: &str, grade: Option<&str>) -> Result<PathBuf, String> {
    use sha2::{Digest, Sha256};
    let url = url.trim_end_matches('/');
    let root = mirror_dir(url)?;
    std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    let client = crate::phone::http()
        .timeout(std::time::Duration::from_secs(600))
        .build()
        .map_err(|e| e.to_string())?;
    let get = |name: &str| {
        let once = || {
            client
                .get(format!("{url}/{name}"))
                .send()
                .and_then(|r| r.error_for_status())
                .and_then(|r| r.bytes())
        };
        once()
            .or_else(|_| once())
            .or_else(|_| once())
            .map_err(|e| format!("{url}/{name}: {e}"))
    };
    // A version folder never changes, so the manifest already here is as good as the server's.
    let kept = std::fs::read(root.join("manifest.json")).ok();
    let manifest: serde_json::Value = match kept.and_then(|b| serde_json::from_slice(&b).ok()) {
        Some(m) => m,
        None => serde_json::from_slice(&get("manifest.json")?)
            .map_err(|e| format!("manifest.json: {e}"))?,
    };
    // Adventure places, the village table and the place names go along where the set has them.
    let extra = [
        "adventure.json",
        "villages.txt",
        "places.json",
        "names.json",
    ]
    .into_iter()
    .filter(|&n| manifest["files"][n].is_object());
    for name in ["real.bin", "alt.bin", "models.json"]
        .into_iter()
        .chain(grade)
        .chain(extra)
    {
        let want = manifest["files"][name]["sha256"]
            .as_str()
            .ok_or_else(|| format!("manifest.json does not list {name}"))?;
        let path = root.join(name);
        let same = |b: &[u8]| format!("{:x}", Sha256::digest(b)) == want;
        if std::fs::read(&path).is_ok_and(|b| same(&b)) {
            continue;
        }
        let body = get(name)?;
        if !same(&body) {
            return Err(format!("{url}/{name}: not the file manifest.json names"));
        }
        crate::elevation::cache::write_atomic(&path, &body);
    }
    crate::elevation::cache::write_atomic(
        &root.join("manifest.json"),
        &serde_json::to_vec(&manifest).map_err(|e| e.to_string())?,
    );
    Ok(root)
}

/// Where [`mirror`] keeps the small files of the data set at `url`.
pub fn mirror_dir(url: &str) -> Result<PathBuf, String> {
    use sha2::{Digest, Sha256};
    let key = format!("{:x}", Sha256::digest(url.trim_end_matches('/').as_bytes()));
    Ok(cache_dir()?.join(&key[..16]))
}

/// The folder that holds a data set's small files: `at` itself, or the mirror of an address.
pub fn files_dir(at: &std::path::Path) -> PathBuf {
    match at.to_str().filter(|s| is_url(s)) {
        Some(url) => mirror_dir(url).unwrap_or_else(|_| at.into()),
        None => at.into(),
    }
}

pub fn cache_dir() -> Result<PathBuf, String> {
    Ok(crate::elevation::cache::user_cache_dir()
        .ok_or("no cache folder")?
        .join("arnis")
        .join("mini-earth"))
}

/// The small files of the data set at `url` that are read whole: how many bytes of them are not
/// here yet, loading them if asked.
pub fn small_files(
    url: &str,
    manifest: &serde_json::Value,
    heights: &str,
    load: bool,
) -> Result<u64, String> {
    // One road grade table: the one made for these heights.
    let grade = grade_for(manifest, heights, false).ok().flatten();
    let dir = mirror_dir(url)?;
    let names = [
        "real.bin",
        "alt.bin",
        "models.json",
        "adventure.json",
        "villages.txt",
        "places.json",
        "names.json",
    ];
    let missing = names
        .into_iter()
        .chain(grade.as_deref())
        .collect::<Vec<_>>()
        .iter()
        .filter_map(|n| Some((n, manifest["files"][*n]["bytes"].as_u64()?)))
        .filter(|(n, bytes)| !std::fs::metadata(dir.join(n)).is_ok_and(|m| m.len() == *bytes))
        .map(|(_, bytes)| bytes)
        .sum();
    if load {
        mirror(url, grade.as_deref()).map_err(|e| {
            eprintln!("{e}");
            crate::mini_ranges::NO_INTERNET.to_string()
        })?;
    }
    Ok(missing)
}

/// The blocks of one grid (`cover`, `canopy`, `biome`) over `[south, west, north, east]`: bytes
/// not here yet, loading them if asked.
pub fn grid_area(at: &str, magic: &[u8; 4], area: [f64; 4], load: bool) -> Result<u64, String> {
    let (f, cover) = grid_blocks(at, magic)?;
    let Cover::Blocks(blocks) = cover else {
        return Ok(0);
    };
    let mut blocks = blocks.lock().unwrap_or_else(|e| e.into_inner());
    let block = |degrees: f64, cells: usize| {
        ((degrees / f.step).floor().max(0.0) as usize).min(cells - 1) / BLOCK
    };
    let [s, w, n, e] = area;
    let mut missing = 0;
    for row in block(f.lat0 - n, f.h)..=block(f.lat0 - s, f.h) {
        for col in block(w - f.lon0, f.w)..=block(e - f.lon0, f.w) {
            let id = 1 + (row * f.w.div_ceil(BLOCK) + col) as u64;
            let Blocks {
                archive, client, ..
            } = &mut *blocks;
            let Some(loc) = archive.locate_id(client, id)? else {
                continue;
            };
            if crate::mini_ranges::slot(at, loc.offset, u64::from(loc.length))
                .is_some_and(|s| !s.holds())
            {
                missing += u64::from(loc.length);
                if load {
                    blocks.entry(id).map_err(|e| e.to_string())?;
                }
            }
        }
    }
    Ok(missing)
}

pub struct MiniEarth {
    real: Frame,
    /// (latitude, longitude) pairs, row by row from the north.
    places: Vec<(f32, f32)>,
    cover: Frame,
    cover_path: Cover,
    /// Wikidata id to (latitude, longitude) in the mini world and how the model is fitted.
    models: HashMap<String, (f64, f64, Fit)>,
    /// `canopy.bin` (tree height in metres) and `biome.bin` (landscape, `biomes.json`), a byte a
    /// cell like `cover.bin`; each may be missing.
    canopy: Option<(Frame, Cover)>,
    /// With the open file of a flat `biome.bin`, which is read cell by cell.
    biome: Option<(Frame, Cover, Option<std::fs::File>)>,
    /// `alt.bin`: real metres over the sea minus Mini Earth metres, on its own frame.
    alt: Option<(Frame, Vec<f32>)>,
    /// `grade.bin`, which may be missing: the roads carried off the ground.
    grade: Vec<crate::grading::Stretch>,
}

impl MiniEarth {
    #[allow(clippy::chunks_exact_to_as_chunks)]
    pub fn read(dir: &Path) -> Result<Self, String> {
        let at = dir.to_string_lossy().into_owned();
        let remote = is_url(&at);
        let mirrored;
        let dir = if remote {
            mirrored = mirror(&at, GRADE.get().map(String::as_str))?;
            mirrored.as_path()
        } else {
            dir
        };
        let open = |name: &str| {
            let path = dir.join(name);
            std::fs::File::open(&path)
                .map(|f| (f, path.clone()))
                .map_err(|e| format!("{}: {e}", path.display()))
        };
        let named = |name: &str, e: String| format!("{}: {e}", dir.join(name).display());

        let (mut file, _) = open("real.bin")?;
        let real = Frame::read(&mut file, b"MER1", 8).map_err(|e| named("real.bin", e))?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)
            .map_err(|e| named("real.bin", e.to_string()))?;
        let places = bytes
            .chunks_exact(8)
            .map(|c| {
                (
                    f32::from_le_bytes(c[..4].try_into().unwrap()),
                    f32::from_le_bytes(c[4..].try_into().unwrap()),
                )
            })
            .collect();

        let (cover, cover_path) = if remote {
            grid_blocks(
                &format!("{}/cover.pmtiles", at.trim_end_matches('/')),
                b"MCV1",
            )?
        } else if !dir.join("cover.bin").exists() && dir.join("cover.pmtiles").exists() {
            grid_blocks(&dir.join("cover.pmtiles").to_string_lossy(), b"MCV1")?
        } else {
            let (mut file, path) = open("cover.bin")?;
            let frame = Frame::read(&mut file, b"MCV1", 1).map_err(|e| named("cover.bin", e))?;
            (frame, Cover::Flat(path))
        };

        #[derive(serde::Deserialize)]
        struct Model {
            q: String,
            lat: f64,
            lon: f64,
            #[serde(flatten)]
            fit: Fit,
        }
        let (file, _) = open("models.json")?;
        let list: Vec<Model> = serde_json::from_reader(std::io::BufReader::new(file))
            .map_err(|e| named("models.json", e.to_string()))?;
        let models = list
            .into_iter()
            .map(|m| (m.q, (m.lat, m.lon, m.fit)))
            .collect();

        let alt = match open("alt.bin") {
            Ok((mut file, _)) => {
                let frame = Frame::read(&mut file, b"MEA1", 4).map_err(|e| named("alt.bin", e))?;
                let mut bytes = Vec::new();
                file.read_to_end(&mut bytes)
                    .map_err(|e| named("alt.bin", e.to_string()))?;
                let cells = bytes
                    .chunks_exact(4)
                    .map(|c| f32::from_le_bytes(c.try_into().unwrap()))
                    .collect();
                Some((frame, cells))
            }
            Err(_) if !dir.join("alt.bin").exists() => None,
            Err(e) => return Err(e),
        };

        // A grid beside the cover: the flat file, else the archive of the same name.
        let optional = |name: &str, magic: &[u8; 4]| -> Result<_, String> {
            let (flat, tiles) = (format!("{name}.bin"), format!("{name}.pmtiles"));
            if !remote && dir.join(&flat).exists() {
                let (mut file, path) = open(&flat)?;
                let frame = Frame::read(&mut file, magic, 1).map_err(|e| named(&flat, e))?;
                return Ok(Some((frame, Cover::Flat(path), Some(file))));
            }
            let found = if remote {
                let listed = std::fs::read(dir.join("manifest.json"))
                    .ok()
                    .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
                    .is_some_and(|m| m["files"][&tiles].is_object());
                listed.then(|| format!("{}/{tiles}", at.trim_end_matches('/')))
            } else {
                dir.join(&tiles)
                    .exists()
                    .then(|| dir.join(&tiles).to_string_lossy().into_owned())
            };
            found
                .map(|p| grid_blocks(&p, magic).map(|(f, c)| (f, c, None)))
                .transpose()
        };
        let canopy = optional("canopy", b"MCH1")?.map(|(f, c, _)| (f, c));
        let biome = optional("biome", b"MBI1")?;

        let name = GRADE.get().map_or("grade.bin", String::as_str);
        let grade = match std::fs::read(dir.join(name)) {
            Ok(bytes) => crate::grading::parse(&bytes).map_err(|e| named(name, e))?,
            Err(_) if !dir.join(name).exists() => Vec::new(),
            Err(e) => return Err(named(name, e.to_string())),
        };

        Ok(Self {
            grade,
            canopy,
            biome,
            alt,
            real,
            places,
            cover,
            cover_path,
            models,
        })
    }

    /// The real place a mini position stands for: bilinear, but the nearest cell where the
    /// four disagree by more than 5 degrees (two far places meet there).
    pub fn real_place(&self, lat: f64, lon: f64) -> (f64, f64) {
        let f = self.real;
        let x = ((lon - f.lon0) / f.step).clamp(0.0, (f.w - 1) as f64);
        let y = ((f.lat0 - lat) / f.step).clamp(0.0, (f.h - 1) as f64);
        let (i, j) = (x as usize, y as usize);
        let (i1, j1) = ((i + 1).min(f.w - 1), (j + 1).min(f.h - 1));
        let (fx, fy) = (x - i as f64, y - j as f64);
        let at = |i: usize, j: usize| {
            let p = self.places[j * f.w + i];
            (f64::from(p.0), f64::from(p.1))
        };
        let c = [at(i, j), at(i1, j), at(i, j1), at(i1, j1)];
        let spread = |v: fn(&(f64, f64)) -> f64| {
            c.iter().map(v).fold(f64::MIN, f64::max) - c.iter().map(v).fold(f64::MAX, f64::min)
        };
        if spread(|p| p.0) > 5.0 || spread(|p| p.1) > 5.0 {
            return at(x.round() as usize, y.round() as usize);
        }
        let mix = |v: fn((f64, f64)) -> f64| {
            (v(c[0]) * (1.0 - fx) + v(c[1]) * fx) * (1.0 - fy)
                + (v(c[2]) * (1.0 - fx) + v(c[3]) * fx) * fy
        };
        (mix(|p| p.0), mix(|p| p.1))
    }

    /// Real metres minus mini metres at a mini position, bilinear; 0 without `alt.bin`.
    pub fn alt(&self, lat: f64, lon: f64) -> f64 {
        let Some((f, cells)) = &self.alt else {
            return 0.0;
        };
        let x = ((lon - f.lon0) / f.step).clamp(0.0, (f.w - 1) as f64);
        let y = ((f.lat0 - lat) / f.step).clamp(0.0, (f.h - 1) as f64);
        let (i, j) = (x as usize, y as usize);
        let (i1, j1) = ((i + 1).min(f.w - 1), (j + 1).min(f.h - 1));
        let (fx, fy) = (x - i as f64, y - j as f64);
        let at = |i: usize, j: usize| f64::from(cells[j * f.w + i]);
        (at(i, j) * (1.0 - fx) + at(i1, j) * fx) * (1.0 - fy)
            + (at(i, j1) * (1.0 - fx) + at(i1, j1) * fx) * fy
    }

    pub fn cover_frame(&self) -> Frame {
        self.cover
    }

    /// The cover classes of the cells `col0..col0 + w`, `row0..row0 + h`, read from the file
    /// row by row. Cells outside the grid repeat its edge.
    pub fn cover_window(
        &self,
        col0: i64,
        row0: i64,
        w: usize,
        h: usize,
    ) -> std::io::Result<Vec<u8>> {
        window(self.cover, &self.cover_path, col0, row0, w, h)
    }

    /// Tree heights in metres for a `w` x `h` grid laid over `bbox`, north first; 255 where
    /// `canopy.bin` has no height. `None` without the file.
    pub fn canopy_grid(&self, bbox: &LLBBox, w: usize, h: usize) -> Option<Vec<u8>> {
        let (f, grid) = self.canopy.as_ref()?;
        let cell = |v: f64| (v / f.step).round() as i64;
        let (col0, col1) = (
            cell(bbox.min().lng() - f.lon0),
            cell(bbox.max().lng() - f.lon0),
        );
        let (row0, row1) = (
            cell(f.lat0 - bbox.max().lat()),
            cell(f.lat0 - bbox.min().lat()),
        );
        let (cw, ch) = ((col1 - col0 + 1) as usize, (row1 - row0 + 1) as usize);
        let cells = window(*f, grid, col0, row0, cw, ch)
            .map_err(|e| eprintln!("Warning: canopy.bin could not be read: {e}"))
            .ok()?;
        // Each column by where it stands, not by its share of the area: two areas that both
        // hold it read the same cell.
        let index = |i: usize, n: usize, from: f64, to: f64, first: i64, cells: usize| {
            let at = from + (to - from) * i as f64 / (n - 1).max(1) as f64;
            (cell(at) - first).clamp(0, cells as i64 - 1) as usize
        };
        let cols: Vec<usize> = (0..w)
            .map(|i| {
                let (from, to) = (bbox.min().lng() - f.lon0, bbox.max().lng() - f.lon0);
                index(i, w, from, to, col0, cw)
            })
            .collect();
        Some(
            (0..h)
                .flat_map(|j| {
                    let (from, to) = (f.lat0 - bbox.max().lat(), f.lat0 - bbox.min().lat());
                    let row = index(j, h, from, to, row0, ch);
                    let cells = &cells;
                    cols.iter().map(move |col| match cells[row * cw + col] {
                        0 => 255,
                        m => m,
                    })
                })
                .collect(),
        )
    }

    /// The landscape of `biome.bin` at a mini position; 0 without the file.
    pub fn biome(&self, lat: f64, lon: f64) -> u8 {
        let Some((f, grid, file)) = &self.biome else {
            return 0;
        };
        let col = ((lon - f.lon0) / f.step)
            .round()
            .clamp(0.0, (f.w - 1) as f64) as usize;
        let row = ((f.lat0 - lat) / f.step)
            .round()
            .clamp(0.0, (f.h - 1) as f64) as usize;
        match file {
            Some(file) => read_cell(file, HEADER + row * f.w + col),
            None => window(*f, grid, col as i64, row as i64, 1, 1).map_or(0, |c| c[0]),
        }
    }
}

/// One byte of a cell grid, through a small cache of each thread's last pieces.
fn read_cell(file: &std::fs::File, at: usize) -> u8 {
    const PIECE: usize = 512;
    thread_local! {
        static LAST: std::cell::RefCell<Vec<(usize, [u8; PIECE])>> =
            std::cell::RefCell::new(vec![(usize::MAX, [0; PIECE]); 64]);
    }
    let piece = at / PIECE;
    LAST.with(|cache| {
        let mut cache = cache.borrow_mut();
        // Rows of one area fall on pieces far apart: the row picks the slot.
        let slot = (piece ^ (piece >> 6) ^ (piece >> 12)) % cache.len();
        let (held, bytes) = &mut cache[slot];
        if *held != piece {
            let mut done = 0;
            *bytes = [0; PIECE];
            // At a given place: every thread shares the one handle and its cursor.
            while done < PIECE {
                match read_at(file, &mut bytes[done..], (piece * PIECE + done) as u64) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => done += n,
                }
            }
            *held = piece;
        }
        bytes[at % PIECE]
    })
}

#[cfg(unix)]
fn read_at(file: &std::fs::File, into: &mut [u8], at: u64) -> std::io::Result<usize> {
    std::os::unix::fs::FileExt::read_at(file, into, at)
}

#[cfg(windows)]
fn read_at(file: &std::fs::File, into: &mut [u8], at: u64) -> std::io::Result<usize> {
    std::os::windows::fs::FileExt::seek_read(file, into, at)
}

/// The cells `col0..col0 + w`, `row0..row0 + h` of a byte grid, its edge repeated outside.
fn window(
    f: Frame,
    grid: &Cover,
    col0: i64,
    row0: i64,
    w: usize,
    h: usize,
) -> std::io::Result<Vec<u8>> {
    let col = |i: usize| (col0 + i as i64).clamp(0, f.w as i64 - 1) as usize;
    let (first, last) = (col(0), col(w.saturating_sub(1)));
    let path = match grid {
        Cover::Flat(path) => path,
        Cover::Blocks(blocks) => {
            let mut blocks = blocks.lock().unwrap_or_else(|e| e.into_inner());
            let cols = f.w.div_ceil(BLOCK);
            let mut out = Vec::with_capacity(w * h);
            for j in 0..h {
                let row = (row0 + j as i64).clamp(0, f.h as i64 - 1) as usize;
                let mut i = 0;
                while i < w {
                    // The run of cells that falls in one block.
                    let c = col(i);
                    let id = 1 + (row / BLOCK * cols + c / BLOCK) as u64;
                    let block = blocks.entry(id)?;
                    let width = BLOCK.min(f.w - c / BLOCK * BLOCK);
                    while i < w && col(i) / BLOCK == c / BLOCK {
                        out.push(block[row % BLOCK * width + col(i) % BLOCK]);
                        i += 1;
                    }
                }
            }
            return Ok(out);
        }
    };
    let mut file = std::fs::File::open(path)?;
    let mut line = vec![0u8; last - first + 1];
    let mut out = Vec::with_capacity(w * h);
    for j in 0..h {
        let row = (row0 + j as i64).clamp(0, f.h as i64 - 1) as usize;
        file.seek(SeekFrom::Start((HEADER + row * f.w + first) as u64))?;
        file.read_exact(&mut line)?;
        out.extend((0..w).map(|i| line[col(i) - first]));
    }
    Ok(out)
}

impl MiniEarth {
    pub fn model_at(&self, qid: &str) -> Option<(f64, f64)> {
        self.models.get(qid).map(|m| (m.0, m.1))
    }
}

/// Reads `dir` for the rest of the process. Call before anything asks where it is.
pub fn load(dir: &Path) -> Result<(), String> {
    let _ = MINI.set(MiniEarth::read(dir)?);
    Ok(())
}

pub fn get() -> Option<&'static MiniEarth> {
    MINI.get()
}

pub fn on() -> bool {
    MINI.get().is_some()
}

/// `--mini-names`
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, clap::ValueEnum)]
pub enum Names {
    #[default]
    Mini,
    Real,
    Both,
}

static NAMES: OnceLock<Names> = OnceLock::new();

pub fn set_names(names: Names) {
    let _ = NAMES.set(names);
}

/// The `dataset` object of a world's files: without it a reader (the LOD mod) takes the
/// world for the real Earth at latitude 0, longitude 0.
static DATASET: OnceLock<serde_json::Value> = OnceLock::new();

pub fn set_dataset(dir: &str, vanilla_height: bool, look: Option<&str>) {
    let mut dataset = describe(dir, &manifest(dir), vanilla_height);
    if let Some(look) = look {
        dataset["look"] = look.into();
    }
    let _ = DATASET.set(dataset);
}

/// manifest.json of a data set in a folder or at an address; null for the working folder of
/// the 1:100 map, which has none.
fn manifest(dir: &str) -> serde_json::Value {
    let folder = if is_url(dir) {
        mirror(dir, GRADE.get().map(String::as_str)).unwrap_or_default()
    } else {
        PathBuf::from(dir)
    };
    std::fs::read(folder.join("manifest.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn fields_of(
    manifest: &serde_json::Value,
) -> crate::element_processing::field_texture::FieldPreset {
    use clap::ValueEnum;
    manifest["fields"]
        .as_str()
        .and_then(|name| ValueEnum::from_str(name, true).ok())
        .unwrap_or(crate::element_processing::field_texture::FieldPreset::Classic)
}

fn describe(dir: &str, manifest: &serde_json::Value, vanilla_height: bool) -> serde_json::Value {
    let scale = manifest["scale"].as_u64().unwrap_or(100);
    let version = format!("v{}", manifest["version"].as_u64().unwrap_or(1));
    let base = if is_url(dir) {
        format!("{}/", dir.trim_end_matches('/'))
    } else {
        format!("https://tiles.mineplus.net/mini/{version}/{scale}/data/")
    };
    serde_json::json!({
        "id": "mini-earth",
        "scale": scale,
        "version": version,
        "heights": if vanilla_height { "vanilla" } else { "extended" },
        "base": base,
    })
}

pub fn dataset() -> Option<serde_json::Value> {
    DATASET.get().cloned()
}

/// The data carries the invented `name` and the real `name:real`; this picks what is lettered.
pub(crate) fn pick_name(tags: &mut std::collections::HashMap<String, String>, names: Names) {
    let Some(real) = tags.get("name:real").cloned() else {
        return;
    };
    let name = match (names, tags.get("name")) {
        (Names::Mini, Some(_)) => return,
        (Names::Both, Some(mini)) if *mini != real => format!("{mini} ({real})"),
        _ => real,
    };
    tags.insert("name".to_string(), name);
}

pub fn names() -> Names {
    NAMES.get().copied().unwrap_or_default()
}

/// The fit `models.json` gives the model `qid`; all none without `--mini-earth`.
pub fn fit(qid: &str) -> Fit {
    MINI.get()
        .and_then(|m| m.models.get(qid))
        .map_or_else(Fit::default, |m| m.2)
}

/// The place on Earth that (lat, lon) stands for: itself unless `--mini-earth`.
#[inline]
pub fn real_place(lat: f64, lon: f64) -> (f64, f64) {
    MINI.get().map_or((lat, lon), |m| m.real_place(lat, lon))
}

/// Tells [`alt_at`] where blocks lie.
pub fn set_projection(projection: WebMercatorProjection) {
    if on() {
        let _ = BLOCKS.set(projection);
    }
}

/// What to add to the mini height of block (x, z) wherever height decides about climate.
/// 0 unless `--mini-earth` has an `alt.bin` and the world is Web Mercator.
/// No river runs over snow: a Mini Earth's waterway lines that reach above the snow line are
/// cut there. A segment's two ends alone decide, so every piece of the world cuts it alike.
pub fn cut_snow_rivers(
    elements: &mut Vec<ProcessedElement>,
    ground: &Ground,
    xzbbox: &XZBBox,
    args: &crate::args::Args,
) {
    if !on() {
        return;
    }
    let snowed = |n: &ProcessedNode| {
        let line = ground.snow_threshold_at(n.x, n.z);
        let inside = (xzbbox.min_x()..=xzbbox.max_x()).contains(&n.x)
            && (xzbbox.min_z()..=xzbbox.max_z()).contains(&n.z);
        let at = XZPoint::new(n.x - xzbbox.min_x(), n.z - xzbbox.min_z());
        inside
            && (ground.cover_class(at) == crate::land_cover::LC_SNOW_ICE
                || line != i32::MIN && ground.level(at) >= line)
    };
    let channel = |way: &ProcessedWay| {
        way.tags
            .get("waterway")
            .is_some_and(|t| is_channel_waterway(t))
    };
    let mut pieces = Vec::new();
    // Where a river lost its upper course.
    let mut cut = HashSet::new();
    for element in elements.iter_mut() {
        let ProcessedElement::Way(way) = element else {
            continue;
        };
        if !channel(way) || !way.nodes.iter().any(snowed) {
            continue;
        }
        for pair in way.nodes.windows(2) {
            match (snowed(&pair[0]), snowed(&pair[1])) {
                (true, false) => cut.insert((pair[1].x, pair[1].z)),
                (false, true) => cut.insert((pair[0].x, pair[0].z)),
                _ => false,
            };
        }
        let mut runs = way.nodes.split(snowed).filter(|r| r.len() > 1);
        let first = runs
            .next()
            .map(<[ProcessedNode]>::to_vec)
            .unwrap_or_default();
        for run in runs {
            let mut piece = way.clone();
            piece.nodes = run.to_vec();
            pieces.push(ProcessedElement::Way(piece));
        }
        way.nodes = first;
    }
    elements.extend(pieces);
    if cut.is_empty() {
        return;
    }
    // An end that no other river carries on from comes to a point.
    let mut touching: HashMap<(i32, i32), usize> = HashMap::new();
    for element in elements.iter() {
        if let ProcessedElement::Way(way) = element {
            if channel(way) {
                way.nodes
                    .iter()
                    .filter(|n| cut.contains(&(n.x, n.z)))
                    .for_each(|n| *touching.entry((n.x, n.z)).or_default() += 1);
            }
        }
    }
    let loose =
        |n: Option<&ProcessedNode>| n.is_some_and(|n| touching.get(&(n.x, n.z)) == Some(&1));
    let cap = args.water.water_detail.channel_width_cap(args.scale);
    let mut tails = Vec::new();
    for element in elements.iter_mut() {
        let ProcessedElement::Way(way) = element else {
            continue;
        };
        if !channel(way) || way.nodes.len() < 2 {
            continue;
        }
        let width = capped_waterway_width(&way.tags["waterway"], &way.tags, args.scale, cap);
        for _ in 0..2 {
            if loose(way.nodes.first()) {
                tails.extend(taper(way, width).into_iter().map(ProcessedElement::Way));
            }
            way.nodes.reverse();
        }
    }
    elements.extend(tails);
}

/// The blocks over which a cut river narrows to a point, past what the square end of the
/// full-width channel covers.
const TAPER: f64 = 18.0;
const TAPER_STEPS: usize = 6;

/// Takes the narrowing end off `way` and gives them back in ever narrower pieces.
fn taper(way: &mut ProcessedWay, width: i32) -> Vec<ProcessedWay> {
    // A channel reaches half its width past its last node.
    let step = (TAPER + f64::from(width) / 2.0) / TAPER_STEPS as f64;
    // The line with a node every few blocks, and each node's way from the end.
    let mut line = vec![(way.nodes[0].clone(), 0.0)];
    for pair in way.nodes.windows(2) {
        let (dx, dz) = (
            f64::from(pair[1].x - pair[0].x),
            f64::from(pair[1].z - pair[0].z),
        );
        let length = dx.hypot(dz);
        let parts = (length / step).ceil().max(1.0);
        let from = line.last().map_or(0.0, |l| l.1);
        for i in 1..=parts as u32 {
            let t = f64::from(i) / parts;
            let mut node = pair[1].clone();
            if f64::from(i) < parts {
                node.tags = Default::default();
                node.x = pair[0].x + (dx * t).round() as i32;
                node.z = pair[0].z + (dz * t).round() as i32;
            }
            line.push((node, from + length * t));
        }
    }
    let band = |d: f64| {
        ((d / step).ceil() as usize)
            .saturating_sub(1)
            .min(TAPER_STEPS)
    };
    let mut pieces = Vec::new();
    let mut start = 0;
    for i in 1..line.len() {
        let here = band(line[i].1);
        let last = i + 1 == line.len();
        if here < TAPER_STEPS && (last || band(line[i + 1].1) != here) {
            let mut piece = way.clone();
            piece.nodes = line[start..=i].iter().map(|l| l.0.clone()).collect();
            let narrow = (width * here as i32 / TAPER_STEPS as i32).max(1);
            piece
                .tags
                .insert(MINI_WIDTH.to_string(), narrow.to_string());
            pieces.push(piece);
            start = i;
        }
    }
    way.nodes = line[start..].iter().map(|l| l.0.clone()).collect();
    if way.nodes.len() < 2 {
        way.nodes.clear();
    }
    pieces
}

/// A channel's width in blocks, set on the tapered end of a cut river.
pub const MINI_WIDTH: &str = "mini:width";

/// Whether a mapped hedge or garden lies wholly on snow with no house by it: it went with a
/// field that snow dropped, and a village keeps its own.
pub fn lone_on_snow(
    editor: &WorldEditor,
    nodes: &[ProcessedNode],
    built: &BuildingFootprintBitmap,
) -> bool {
    const NEAR: i32 = 12;
    if nodes.is_empty() || !nodes.iter().all(|n| editor.mini_snowed(n.x, n.z)) {
        return false;
    }
    let (xs, zs) = (nodes.iter().map(|n| n.x), nodes.iter().map(|n| n.z));
    let x = xs.clone().min().unwrap_or(0) - NEAR..=xs.max().unwrap_or(0) + NEAR;
    let z = zs.clone().min().unwrap_or(0) - NEAR..=zs.max().unwrap_or(0) + NEAR;
    !x.step_by(2)
        .any(|x| z.clone().step_by(2).any(|z| built.contains(x, z)))
}

/// The roads `grade.bin` carries off the ground; empty without the file.
pub fn grade() -> &'static [crate::grading::Stretch] {
    MINI.get().map_or(&[], |m| &m.grade)
}

/// The world block, unrounded, at a mini latitude and longitude.
pub fn block_at(lat: f64, lon: f64) -> (f64, f64) {
    BLOCKS
        .get()
        .map_or((0.0, 0.0), |p| (p.x_for_lon(lon), p.z_for_lat(lat)))
}

#[inline]
pub fn alt_at(x: i32, z: i32) -> f64 {
    match (MINI.get(), BLOCKS.get()) {
        (Some(m), Some(p)) => m.alt(
            p.lat_for_z(f64::from(z) + 0.5),
            p.lon_for_x(f64::from(x) + 0.5),
        ),
        _ => 0.0,
    }
}

/// The real latitude and longitude under block (x, z) of a Mini Earth; `None` outside one.
/// Choices that follow the place are taken here, so they do not depend on how a world is cut.
pub fn place_at(x: i32, z: i32) -> Option<(f64, f64)> {
    let (m, p) = (MINI.get()?, BLOCKS.get()?);
    Some(m.real_place(
        p.lat_for_z(f64::from(z) + 0.5),
        p.lon_for_x(f64::from(x) + 0.5),
    ))
}

/// Whether the land cover has trees at block (x, z).
pub fn tree_cover(x: i32, z: i32) -> bool {
    let (Some(m), Some(p)) = (MINI.get(), BLOCKS.get()) else {
        return false;
    };
    let f = m.cover_frame();
    let col = (p.lon_for_x(f64::from(x)) - (f.lon0 - f.step / 2.0)) / f.step;
    let row = ((f.lat0 + f.step / 2.0) - p.lat_for_z(f64::from(z))) / f.step;
    m.cover_window(col.floor() as i64, row.floor() as i64, 1, 1)
        .is_ok_and(|c| c[0] == crate::land_cover::LC_TREE_COVER)
}

/// Lattice the coast distance is measured on, in blocks, from the world's zero: every piece
/// reads the same points.
const COAST_STEP: i32 = 16;
/// Blocks over which the caves fade out, and the most their edge wanders in or out.
const COAST_FADE: f64 = 64.0;
const COAST_WOBBLE: f64 = 32.0;

/// How far each place of an area is from land, for the caves under the sea.
pub struct Coast {
    x0: i32,
    z0: i32,
    w: usize,
    far: Vec<f32>,
    reach: f64,
}

impl Coast {
    /// `None` without `--mini-earth`. `reach` is how far from land the caves go.
    pub fn around(min_x: i32, max_x: i32, min_z: i32, max_z: i32, reach: u32) -> Option<Coast> {
        let (m, p) = (MINI.get()?, BLOCKS.get()?);
        let f = m.cover_frame();
        let land = |x: i32, z: i32| {
            let col = (p.lon_for_x(f64::from(x)) - (f.lon0 - f.step / 2.0)) / f.step;
            let row = ((f.lat0 + f.step / 2.0) - p.lat_for_z(f64::from(z))) / f.step;
            m.cover_window(col.floor() as i64, row.floor() as i64, 1, 1)
                .map_or(true, |c| c[0] != crate::land_cover::LC_WATER)
        };
        Some(Coast::from(min_x, max_x, min_z, max_z, reach, land))
    }

    fn from(
        min_x: i32,
        max_x: i32,
        min_z: i32,
        max_z: i32,
        reach: u32,
        land: impl Fn(i32, i32) -> bool,
    ) -> Coast {
        let reach = f64::from(reach);
        let ring = ((reach + COAST_FADE + COAST_WOBBLE) / f64::from(COAST_STEP)).ceil() as i32;
        let (x0, z0) = (min_x.div_euclid(COAST_STEP), min_z.div_euclid(COAST_STEP));
        let w = (max_x.div_euclid(COAST_STEP) - x0 + 2) as usize;
        let h = (max_z.div_euclid(COAST_STEP) - z0 + 2) as usize;
        let mut offsets: Vec<(i32, i32)> = (-ring..=ring)
            .flat_map(|dx| (-ring..=ring).map(move |dz| (dx, dz)))
            .filter(|(dx, dz)| dx * dx + dz * dz <= ring * ring)
            .collect();
        offsets.sort_by_key(|(dx, dz)| dx * dx + dz * dz);
        let (sw, sh) = (w + 2 * ring as usize, h + 2 * ring as usize);
        let cells: Vec<bool> = (0..sh)
            .flat_map(|j| (0..sw).map(move |i| (i as i32 - ring, j as i32 - ring)))
            .map(|(i, j)| land((x0 + i) * COAST_STEP, (z0 + j) * COAST_STEP))
            .collect();
        let far = (0..h as i32)
            .flat_map(|j| (0..w as i32).map(move |i| (i, j)))
            .map(|(i, j)| {
                offsets
                    .iter()
                    .find(|(dx, dz)| {
                        cells[(j + dz + ring) as usize * sw + (i + dx + ring) as usize]
                    })
                    .map_or(ring as f32, |&(dx, dz)| ((dx * dx + dz * dz) as f32).sqrt())
                    * COAST_STEP as f32
            })
            .collect();
        Coast {
            x0,
            z0,
            w,
            far,
            reach,
        }
    }

    /// 1 where the caves are whole, 0 under the open sea, between them along a wandering line.
    pub fn open(&self, x: i32, z: i32) -> f64 {
        let s = f64::from(COAST_STEP);
        let (fx, fz) = (
            f64::from(x) / s - f64::from(self.x0),
            f64::from(z) / s - f64::from(self.z0),
        );
        let h = self.far.len() / self.w;
        let (fx, fz) = (
            fx.clamp(0.0, (self.w - 1) as f64),
            fz.clamp(0.0, (h - 1) as f64),
        );
        let (i, j) = ((fx as usize).min(self.w - 2), (fz as usize).min(h - 2));
        let (tx, tz) = (fx - i as f64, fz - j as f64);
        let at = |i: usize, j: usize| f64::from(self.far[j * self.w + i]);
        let far = (at(i, j) * (1.0 - tx) + at(i + 1, j) * tx) * (1.0 - tz)
            + (at(i, j + 1) * (1.0 - tx) + at(i + 1, j + 1) * tx) * tz;
        if far <= 0.0 {
            return 1.0;
        }
        let (x, z) = (f64::from(x), f64::from(z));
        let wobble = COAST_WOBBLE / 2.0
            * ((x / 37.0 + (z / 53.0).sin() * 2.0).sin()
                + (z / 29.0 + (x / 41.0).sin() * 2.0).sin());
        ((self.reach + wobble - far) / COAST_FADE + 0.5).clamp(0.0, 1.0)
    }
}

/// The landscape of `biome.bin` at block (x, z); 0 without it, or outside `--mini-earth`.
pub fn biome_at(x: i32, z: i32) -> u8 {
    match (MINI.get(), BLOCKS.get()) {
        (Some(m), Some(p)) if m.biome.is_some() => m.biome(
            p.lat_for_z(f64::from(z) + 0.5),
            p.lon_for_x(f64::from(x) + 0.5),
        ),
        _ => 0,
    }
}

/// Classes of `biomes.json` the ground looks at.
/// Block outlines of the area's clearings (`landuse=grass`), for the tree scatter.
static CLEARINGS: std::sync::RwLock<Vec<Vec<(i32, i32)>>> = std::sync::RwLock::new(Vec::new());

pub fn set_clearings(rings: Vec<Vec<(i32, i32)>>) {
    *CLEARINGS.write().unwrap() = rings;
}

/// Whether (x, z) lies in a clearing (even-odd rule).
pub fn in_clearing(x: i32, z: i32) -> bool {
    CLEARINGS.read().unwrap().iter().any(|ring| {
        ring.iter()
            .zip(ring.iter().cycle().skip(1))
            .filter(|(a, b)| {
                (a.1 > z) != (b.1 > z)
                    && (x as f64)
                        < a.0 as f64 + (z - a.1) as f64 * (b.0 - a.0) as f64 / (b.1 - a.1) as f64
            })
            .count()
            % 2
            == 1
    })
}

pub mod biome {
    pub const JUNGLE: u8 = 1;
    pub const SAVANNA: u8 = 3;
    pub const BUSHLAND: u8 = 7;
    pub const STONE_DESERT: u8 = 16;
    pub const SALT_FLAT: u8 = 17;
}

/// The place on Earth the middle of `bbox` stands for.
pub fn centre(bbox: &LLBBox) -> (f64, f64) {
    real_place(
        (bbox.min().lat() + bbox.max().lat()) / 2.0,
        (bbox.min().lng() + bbox.max().lng()) / 2.0,
    )
}

/// Metres of ground a block covers, where `measured` came from two places' coordinates: real
/// coordinates of a compressed map say nothing about its blocks.
pub fn block_metres(measured: f64, scale: f64) -> f64 {
    if on() {
        1.0 / scale
    } else {
        measured
    }
}

/// The grade file isolate() chose for the heights in use; `grade.bin` when it chose none.
static GRADE: OnceLock<String> = OnceLock::new();

/// The grade file that belongs to `heights`: manifest.json's `grades` names it per height file,
/// and without that table `grade.bin` belongs to heights.pmtiles. `plain`: the folder holds a
/// grade.bin. None for a set without any road grades.
fn grade_for(
    manifest: &serde_json::Value,
    heights: &str,
    plain: bool,
) -> Result<Option<String>, String> {
    let table = manifest["grades"].as_object();
    if let Some(name) = table.and_then(|t| t.get(heights)).and_then(|n| n.as_str()) {
        return Ok(Some(name.to_string()));
    }
    if table.is_none() && !plain && !manifest["files"]["grade.bin"].is_object() {
        return Ok(None);
    }
    if table.is_none() && heights == "heights.pmtiles" {
        return Ok(Some("grade.bin".to_string()));
    }
    Err(format!("This Mini Earth has no road grades for {heights}: use the height file they were made for (heights.pmtiles) or pass --road-grading=false."))
}

/// Switches off whatever would download or read real-world data for the made-up coordinates,
/// and refuses the network for the rest of the run.
pub fn isolate(args: &mut crate::args::Args) -> Result<(), String> {
    // Without --file the map comes from the folder's own tile archive (or --osm-tiles-url),
    // and the heights from the folder's heights.pmtiles; DIR may be an http(s) URL.
    let dir = args.mini_earth.clone().unwrap_or_default();
    let at = dir.to_string_lossy().trim_end_matches('/').to_string();
    let remote = is_url(&at);
    if args.file.is_none() && args.osm_tiles_url == crate::osm_tiles::DEFAULT_OSM_TILES_URL {
        if !remote && !dir.join("archives.json").exists() {
            return Err("--mini-earth needs --file, or a folder with archives.json".to_string());
        }
        args.osm_tiles_url = at.clone();
    }
    // Vanilla height with --ground-level=62 (sea at Y 62) has its own curve, if the set has it.
    if args.elevation_pmtiles.is_none()
        && args.vanilla_height
        && args.ground_level == 62
        && dir.join("heights-normal.pmtiles").exists()
    {
        args.elevation_pmtiles = Some(dir.join("heights-normal.pmtiles"));
    }
    if args.elevation_pmtiles.is_none() && (remote || dir.join("heights.pmtiles").exists()) {
        args.elevation_pmtiles = Some(if remote {
            PathBuf::from(format!("{at}/heights.pmtiles"))
        } else {
            dir.join("heights.pmtiles")
        });
    }
    if args.terrain() && args.elevation_pmtiles.is_none() {
        return Err("--mini-earth needs --elevation-pmtiles (its own heights)".to_string());
    }
    if args.local_data.is_some() || args.overture_pmtiles.is_some() {
        return Err("--mini-earth takes no --local-data or --overture-pmtiles".to_string());
    }
    // At this scale the striped patchwork reads as noise: classic, unless the data set or
    // the command line says otherwise.
    if !std::env::args().any(|a| a == "--fields" || a.starts_with("--fields=")) {
        args.fields = fields_of(&manifest(&at));
    }
    // Road heights fit the height file they were worked out on, and no other.
    if args.road_grading {
        let heights = args.elevation_pmtiles.as_deref().and_then(Path::file_name);
        let heights = heights
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let plain = !remote && dir.join("grade.bin").exists();
        if let Some(name) = grade_for(&manifest(&at), &heights, plain)? {
            if !remote && !dir.join(&name).exists() {
                return Err(format!("This Mini Earth names {name} as the road grades of {heights}, but the file is missing."));
            }
            let _ = GRADE.set(name);
        }
    }
    // Graded roads are walked on: half steps and stairs, in concrete unless told otherwise.
    if !std::env::args().any(|a| a.starts_with("--road-surface")) {
        args.road_surface = crate::element_processing::surfaces::RoadSurface::Concrete;
    }
    args.fit_road_slabs = true;
    if remote {
        crate::mini_ranges::pin(&at);
    }
    // Set before `use_3d` goes off, so the bundled landmarks and props stay.
    args.props = Some(args.props());
    args.use_3d = false;
    args.published_models = Some(false);
    args.overture = false;
    args.no_tile_archive = args.file.is_some();
    args.field_parcels = None;
    args.canopy_height = false;
    args.lidar = false;
    args.mapillary_facades = Some(false);
    args.mapillary_token = None;
    args.aws_only_elevation = false;
    args.elevation_online_hires = false;
    args.offline = !(remote || is_url(&args.osm_tiles_url));
    args.no_update_check = true;
    // One run can span several real places.
    if args.rotation == 0.0 {
        args.climate_mode = crate::climate_field::ClimateMode::PerPosition;
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn header(magic: &[u8], w: u32, h: u32, lon0: f64, lat0: f64, step: f64) -> Vec<u8> {
        let mut out = magic.to_vec();
        out.extend(w.to_le_bytes());
        out.extend(h.to_le_bytes());
        for v in [lon0, lat0, step] {
            out.extend(v.to_le_bytes());
        }
        out
    }

    /// A 3 x 2 world: two cells near Bucharest and one in Cairo, and a 4 x 3 cover.
    pub(crate) fn made_up(dir: &Path) {
        let mut real = header(b"MER1", 3, 2, 0.0, 0.1, 0.1);
        for (lat, lon) in [(44.0f32, 26.0f32), (45.0, 27.0), (30.0, 31.0)]
            .iter()
            .chain(&[(43.0, 26.0), (44.0, 27.0), (30.0, 31.0)])
        {
            real.extend(lat.to_le_bytes());
            real.extend(lon.to_le_bytes());
        }
        std::fs::write(dir.join("real.bin"), real).unwrap();
        let mut cover = header(b"MCV1", 4, 3, 0.0, 0.1, 0.1);
        cover.extend([10, 20, 30, 40, 50, 60, 70, 80, 90, 95, 100, 10]);
        std::fs::write(dir.join("cover.bin"), cover).unwrap();
        std::fs::write(
            dir.join("models.json"),
            r#"[{"q":"Q243","lat":0.05,"lon":0.02},{"q":"Q125006","lat":0.0,"lon":0.0,"scale":0.35,"turn":3}]"#,
        )
        .unwrap();
    }

    #[test]
    fn the_real_grid_blends_and_takes_the_nearest_across_a_jump() {
        let dir = tempfile::tempdir().unwrap();
        made_up(dir.path());
        let m = MiniEarth::read(dir.path()).unwrap();
        let near = |got: (f64, f64), want: (f64, f64)| {
            assert!(
                (got.0 - want.0).abs() < 1e-5 && (got.1 - want.1).abs() < 1e-5,
                "{got:?} {want:?}"
            );
        };
        near(m.real_place(0.1, 0.0), (44.0, 26.0));
        near(m.real_place(0.05, 0.05), (44.0, 26.5));
        near(m.real_place(0.1, 0.16), (30.0, 31.0));
        near(m.real_place(0.1, 0.14), (45.0, 27.0));
        // Outside the grid: clamped.
        near(m.real_place(5.0, -5.0), (44.0, 26.0));
        near(m.real_place(-5.0, 5.0), (30.0, 31.0));
    }

    #[test]
    fn the_cover_grid_reads_a_window_and_repeats_its_edge() {
        let dir = tempfile::tempdir().unwrap();
        made_up(dir.path());
        let m = MiniEarth::read(dir.path()).unwrap();
        assert_eq!(m.cover_window(1, 1, 2, 2).unwrap(), [60, 70, 95, 100]);
        assert_eq!(
            m.cover_window(-1, -1, 3, 2).unwrap(),
            [10, 10, 20, 10, 10, 20]
        );
        assert_eq!(m.cover_window(3, 2, 2, 2).unwrap(), [10, 10, 10, 10]);
        assert_eq!(m.model_at("Q243"), Some((0.05, 0.02)));
        assert_eq!(m.model_at("Q9141"), None);
        let fit = m.models["Q125006"].2;
        assert_eq!((fit.scale, fit.vscale, fit.turn), (Some(0.35), None, 3.0));
        std::fs::write(dir.path().join("cover.bin"), b"MCV1").unwrap();
        assert!(MiniEarth::read(dir.path()).is_err());
    }

    #[test]
    fn the_height_offset_blends_and_is_zero_without_its_file() {
        let dir = tempfile::tempdir().unwrap();
        made_up(dir.path());
        assert_eq!(MiniEarth::read(dir.path()).unwrap().alt(0.05, 0.05), 0.0);
        let mut alt = header(b"MEA1", 3, 2, 0.0, 0.1, 0.1);
        for v in [0.0f32, 1000.0, 0.0, 2000.0, 3000.0, 0.0] {
            alt.extend(v.to_le_bytes());
        }
        std::fs::write(dir.path().join("alt.bin"), alt).unwrap();
        let got = MiniEarth::read(dir.path()).unwrap().alt(0.05, 0.05);
        assert!((got - 1500.0).abs() < 1e-6, "{got}");
    }

    #[test]
    fn without_the_option_a_place_is_itself() {
        assert!(!on());
        assert_eq!(real_place(0.3, -1.2), (0.3, -1.2));
        assert_eq!(block_metres(2.5, 1.0), 2.5);
    }

    #[test]
    fn names_switch() {
        let t = |n| {
            let mut t: std::collections::HashMap<String, String> =
                [("name", "Tokiyama"), ("name:real", "Tokyo")]
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .into();
            pick_name(&mut t, n);
            t["name"].clone()
        };
        assert_eq!(t(Names::Mini), "Tokiyama");
        assert_eq!(t(Names::Real), "Tokyo");
        assert_eq!(t(Names::Both), "Tokiyama (Tokyo)");
    }

    #[test]
    fn a_mini_world_says_so() {
        let d = describe(
            "/data",
            &serde_json::json!({"scale": 1000, "version": 1}),
            true,
        );
        assert_eq!(
            d,
            serde_json::json!({"id": "mini-earth", "scale": 1000, "version": "v1", "heights": "vanilla",
                "base": "https://tiles.mineplus.net/mini/v1/1000/data/"})
        );
        let d = describe("https://x/mini", &serde_json::Value::Null, false);
        assert_eq!(
            (d["scale"].as_u64(), d["base"].as_str()),
            (Some(100), Some("https://x/mini/"))
        );
        assert!(dataset().is_none(), "option off writes nothing");
        use crate::element_processing::field_texture::FieldPreset;
        assert_eq!(fields_of(&serde_json::Value::Null), FieldPreset::Classic);
        assert_eq!(
            fields_of(&serde_json::json!({"fields": "prairie"})),
            FieldPreset::Prairie
        );
    }

    #[test]
    fn caves_stop_under_the_open_sea_and_pieces_agree() {
        let land = |x: i32, _: i32| x < 0;
        let coast = super::Coast::from(-512, 1023, 0, 255, 200, land);
        assert_eq!(coast.open(-100, 10), 1.0);
        assert_eq!(coast.open(100, 10), 1.0);
        assert_eq!(coast.open(400, 10), 0.0);
        let piece = super::Coast::from(160, 511, 64, 127, 200, land);
        for x in 160..512 {
            assert_eq!(piece.open(x, 100), coast.open(x, 100), "{x}");
        }
    }

    #[test]
    fn threads_reading_one_grid_each_get_their_own_cells() {
        use std::io::Write;
        let cell = |at: usize| (at / 512) as u8 ^ at as u8;
        let mut grid = tempfile::tempfile().unwrap();
        grid.write_all(&(0..1 << 22).map(cell).collect::<Vec<_>>())
            .unwrap();
        let grid = &grid;
        std::thread::scope(|scope| {
            for t in 0..8 {
                scope.spawn(move || {
                    for i in 0..20_000 {
                        let at = (i * 7919 + t * 104_729) * 101 % (1 << 22);
                        assert_eq!(read_cell(grid, at), cell(at), "cell {at}");
                    }
                });
            }
        });
    }

    #[test]
    fn each_height_file_takes_its_own_grades() {
        let none = serde_json::json!({});
        let old = serde_json::json!({"files": {"grade.bin": {}}});
        let both = serde_json::json!({"grades": {"heights.pmtiles": "grade.bin", "heights-normal.pmtiles": "grade-normal.bin"}});
        let got = |m, h| grade_for(m, h, false);
        for h in [
            "heights.pmtiles",
            "heights-normal.pmtiles",
            "heights-vanilla.pmtiles",
        ] {
            assert_eq!(got(&none, h), Ok(None));
        }
        assert_eq!(
            got(&old, "heights.pmtiles"),
            Ok(Some("grade.bin".to_string()))
        );
        assert!(got(&old, "heights-normal.pmtiles").is_err());
        assert!(got(&old, "heights-vanilla.pmtiles").is_err());
        assert_eq!(
            got(&both, "heights.pmtiles"),
            Ok(Some("grade.bin".to_string()))
        );
        assert_eq!(
            got(&both, "heights-normal.pmtiles"),
            Ok(Some("grade-normal.bin".to_string()))
        );
        assert!(got(&both, "heights-vanilla.pmtiles").is_err());
        assert!(grade_for(&none, "heights-normal.pmtiles", true).is_err());
    }
}
