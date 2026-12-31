//! "Mineplus building heights": heights from open height tiles, for buildings the map gives
//! none.
//!
//! `--height-tiles` names a folder or web address. One ending in `/heights` holds the
//! published versions as `v2/` and `v3/`, which are read together (the newer wins where
//! both list a building); any other one is a single version's folder:
//!
//! * `index.zst`: the packs that exist, so empty squares are never asked for.
//! * `<x>/<y>.zst`: one pack per zoom 11 Web Mercator tile (8 x 8 zoom 14 tiles).
//!
//! Every file is one zstd frame: a magic, a u32 LE count, then the columns. A column of
//! `n` values of `w` bytes is stored as `w` runs of `n` bytes (all low bytes first).
//! Index `AHI1`: tile `x << 11 | y` (u32), sorted, as differences. Pack `AHT1`: key
//! (u64, sorted, as differences), height in decimetres (u16), trust (u8), source (u8).
//! See [`building_key`] for the key. A published folder never changes, so what was
//! fetched once is cached for good.
//!
//! The data only fills gaps: a mapped height or number of floors always wins. Whatever
//! cannot be read leaves the generator's own guess.

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crate::coordinate_system::geographic::LLBBox;
use crate::osm_parser::{OsmData, ProcessedElement};
use crate::overture::OvertureHints;

/// The credit the data's licence asks for, wherever it was used.
pub const CREDIT: &str = "Building heights: Mineplus (mineplus.net), derived from Google Open \
    Buildings 2.5D Temporal, CC BY 4.0, changed. Buildings: (c) OpenStreetMap contributors, \
    Overture Maps Foundation.";
/// Read when nothing else is named; an empty `--height-tiles` or ARNIS_HEIGHT_TILES switches
/// the source off. Tests never go to the network for it.
const DEFAULT_TILES: &str = if cfg!(test) {
    ""
} else {
    "https://tiles.mineplus.net/heights/"
};
/// The published versions under a `/heights` address, the older first. Each only adds cities.
const VERSIONS: [&str; 2] = ["v2", "v3"];
/// `arnis:height_source` of a building filled from the tiles.
pub(crate) const SOURCE: &str = "mineplus_heights";
/// Whether this run built a height from the tiles.
static USED: AtomicBool = AtomicBool::new(false);
const STOREY_DM: u32 = 30;
/// The same in metres.
pub(crate) const STOREY_M: f64 = STOREY_DM as f64 / 10.0;
/// A building filed under a tile just outside the area may reach into it.
const MARGIN_DEG: f64 = 0.005;
/// More than any pack needs: what a file may unpack to.
const MAX_BYTES: u64 = 64 << 20;
/// Zoom of the packs.
const ZOOM: u32 = 11;

/// The one rule: the storeys a building without mapped ones gets from its height, or
/// None to leave the generator's guess. Over mapped buildings of nine cities, taking the
/// data from one storey up matched more storey counts than guessing the low buildings.
pub(crate) fn storeys(height_dm: u16) -> Option<u32> {
    let storeys = (u32::from(height_dm) + STOREY_DM / 2) / STOREY_DM;
    (storeys >= 1).then_some(storeys)
}

/// An OSM way is `id * 2`, a relation `id * 2 + 1`. An Overture footprint is bit 63 and
/// 32 bits of its element id (the GERS id's FNV-1a hash).
pub(crate) fn building_key(relation: bool, id: u64) -> u64 {
    if crate::overture::is_overture_id(id) {
        (1 << 63) | ((id ^ (id >> 32)) & 0xffff_ffff)
    } else {
        (id << 1) | u64::from(relation)
    }
}

/// The address this run reads, if the source is switched on and can apply.
pub(crate) fn wanted(args: &crate::args::Args) -> Option<&str> {
    let on = args.mineplus_heights && args.body.is_earth() && !args.skip_objects();
    let address = args.height_tiles.as_deref().unwrap_or(DEFAULT_TILES);
    Some(address).filter(|a| on && !a.is_empty())
}

/// The credit a world carries: when this run used the data, or an earlier one did.
pub(crate) fn credit(world: &Path) -> Option<&'static str> {
    let before = || {
        std::fs::read_to_string(world.join("metadata.json"))
            .is_ok_and(|m| m.contains("Building heights: Mineplus"))
    };
    (USED.load(Ordering::Relaxed) || before()).then_some(CREDIT)
}

/// The records of the packs round one area: storeys to build, by building key.
#[derive(Default)]
pub struct Heights(HashMap<u64, u32>);

impl Heights {
    /// Reads the packs round `bbox` from `address`. Empty when anything is missing, so
    /// that an area is never filled in part.
    pub fn load(address: &str, bbox: &LLBBox) -> Self {
        read(address, bbox).map(Self).unwrap_or_else(|| {
            crate::net::note_uncached("Mineplus building heights");
            Self::default()
        })
    }

    /// The heights this run asks for, none with the source off (see [`wanted`]).
    pub fn for_run(args: &crate::args::Args, bbox: &LLBBox) -> Self {
        USED.store(false, Ordering::Relaxed);
        wanted(args).map_or_else(Self::default, |address| Self::load(address, bbox))
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn storeys_for(&self, relation: bool, id: u64, tags: &HashMap<String, String>) -> Option<u32> {
        let storeys = *self.0.get(&building_key(relation, id))?;
        let kind = if relation { "relation" } else { "way" };
        (is_gap(tags) && !crate::landmarks::lists(kind, id)).then_some(storeys)
    }

    /// Writes `building:levels` onto the buildings that have no height of their own.
    pub fn apply(&self, elements: &mut [ProcessedElement]) -> usize {
        if self.is_empty() {
            return 0;
        }
        let mut filled = 0;
        for element in elements {
            let (relation, id, tags) = match element {
                ProcessedElement::Way(w) => (false, w.id, &mut w.tags),
                ProcessedElement::Relation(r) => (true, r.id, &mut r.tags),
                ProcessedElement::Node(_) => continue,
            };
            if let Some(storeys) = self.storeys_for(relation, id, tags) {
                tags.insert("building:levels".to_string(), storeys.to_string());
                tags.insert("arnis:height_source".to_string(), SOURCE.to_string());
                filled += 1;
            }
        }
        if filled > 0 {
            USED.store(true, Ordering::Relaxed);
        }
        filled
    }

    /// The OSM buildings [`Self::apply`] will fill, for the check of the build height
    /// that runs before the map is parsed. `mapped` are Overture's, which win.
    pub(crate) fn hints(&self, data: &OsmData, mapped: &OvertureHints) -> OvertureHints {
        let mut hints = OvertureHints::default();
        if self.is_empty() {
            return hints;
        }
        for e in data.elements() {
            let (kind, relation) = match e.r#type.as_str() {
                "way" => ("way", false),
                "relation" => ("relation", true),
                _ => continue,
            };
            let Some(tags) = e.tags.as_ref() else {
                continue;
            };
            if mapped.hint_for(kind, e.id, tags).is_some() {
                continue;
            }
            if let Some(storeys) = self.storeys_for(relation, e.id, tags) {
                hints.add_floors(kind, e.id, storeys as i32);
            }
        }
        hints
    }
}

/// The records round `bbox` of every version `address` holds; None when any is unreadable.
fn read(address: &str, bbox: &LLBBox) -> Option<HashMap<u64, u32>> {
    let root = address.trim_end_matches('/');
    if !root.ends_with("/heights") {
        return Source::new(address).read_area(bbox);
    }
    let mut out = HashMap::new();
    for version in VERSIONS {
        out.extend(Source::new(&format!("{root}/{version}")).read_area(bbox)?);
    }
    Some(out)
}

/// A whole, ordinary building without a vertical tag. Parts, outlines standing beside
/// their parts, sheds and landmarks keep what the generator does for them.
fn is_gap(tags: &HashMap<String, String>) -> bool {
    let Some(kind) = tags.get("building") else {
        return false;
    };
    !matches!(
        kind.as_str(),
        "no" | "roof"
            | "garage"
            | "garages"
            | "carport"
            | "shed"
            | "hut"
            | "greenhouse"
            | "church"
            | "cathedral"
            | "chapel"
            | "basilica"
            | "mosque"
            | "synagogue"
            | "temple"
            | "shrine"
            | "tower"
    ) && crate::overture::takes_hint(tags)
        && ![
            "building:part",
            "building:height",
            "building:min_level",
            "min_height",
            "wikidata",
            "man_made",
            crate::osm_parser::PARTS_TOP_TAG,
        ]
        .iter()
        .any(|k| tags.contains_key(*k))
}

enum Source {
    Folder(PathBuf),
    Web { url: String, cache: PathBuf },
}

/// Where fetched files are kept, one folder per address.
pub fn cache_root() -> PathBuf {
    crate::elevation::cache::user_cache_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("arnis-height-cache")
}

impl Source {
    fn new(address: &str) -> Self {
        if !address.starts_with("http://") && !address.starts_with("https://") {
            return Self::Folder(PathBuf::from(address));
        }
        let url = address.trim_end_matches('/').to_string();
        let name = sha1_smol::Sha1::from(url.as_bytes()).digest().to_string();
        Self::Web {
            url,
            cache: cache_root().join(name),
        }
    }

    fn read_area(&self, bbox: &LLBBox) -> Option<HashMap<u64, u32>> {
        let index = self.file("index.zst", read_index)?;
        let (x0, y0) = tile(bbox.max().lat() + MARGIN_DEG, bbox.min().lng() - MARGIN_DEG);
        let (x1, y1) = tile(bbox.min().lat() - MARGIN_DEG, bbox.max().lng() + MARGIN_DEG);
        let mut out = HashMap::new();
        for t in index {
            let (x, y) = (t >> ZOOM, t & ((1 << ZOOM) - 1));
            if (x0..=x1).contains(&x) && (y0..=y1).contains(&y) {
                for (key, height_dm) in self.file(&format!("{x}/{y}.zst"), read_pack)? {
                    if let Some(storeys) = storeys(height_dm) {
                        out.insert(key, storeys);
                    }
                }
            }
        }
        Some(out)
    }

    /// One file, read by `parse`. From the web it is cached once it parses; the lock
    /// lets runs that want the same file at once share one request.
    fn file<T>(&self, name: &str, parse: fn(&[u8]) -> Option<T>) -> Option<T> {
        let (url, cache) = match self {
            Self::Folder(dir) => return parse(&std::fs::read(dir.join(name)).ok()?),
            Self::Web { url, cache } => (url, cache.join(name)),
        };
        let cached = |path: &Path| parse(&std::fs::read(path).ok()?);
        if let Some(found) = cached(&cache) {
            return Some(found);
        }
        if crate::net::offline() {
            return None;
        }
        std::fs::create_dir_all(cache.parent()?).ok()?;
        let lock = std::fs::File::create(cache.with_extension("lock")).ok()?;
        fs2::FileExt::lock_exclusive(&lock).ok()?;
        if let Some(found) = cached(&cache) {
            return Some(found);
        }
        let bytes = download(&format!("{url}/{name}"))?;
        let found = parse(&bytes)?;
        crate::elevation::cache::write_atomic(&cache, &bytes);
        Some(found)
    }
}

/// One GET with a short time limit, tried once more unless the server refused it.
fn download(url: &str) -> Option<Vec<u8>> {
    let client = crate::phone::http()
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(15))
        .user_agent(crate::retrieve_data::osm_user_agent())
        .build()
        .ok()?;
    for _ in 0..2 {
        let _permit = crate::net::request_permit();
        match client.get(url).send().and_then(|r| r.error_for_status()) {
            Ok(response) => {
                let mut bytes = Vec::new();
                if response.take(MAX_BYTES).read_to_end(&mut bytes).is_ok() {
                    return Some(bytes);
                }
            }
            Err(e) if e.status().is_some_and(|s| s.is_client_error()) => return None,
            Err(_) => {}
        }
    }
    None
}

/// The zoom 11 tile of a point.
fn tile(lat: f64, lng: f64) -> (u32, u32) {
    let n = f64::from(1u32 << ZOOM);
    let lat = lat.clamp(-85.05, 85.05).to_radians();
    let x = (lng + 180.0) / 360.0 * n;
    let y = (1.0 - lat.tan().asinh() / std::f64::consts::PI) / 2.0 * n;
    let clamp = |v: f64| v.clamp(0.0, n - 1.0) as u32;
    (clamp(x), clamp(y))
}

/// The count and the columns of a file of `magic` whose rows are `row` bytes.
fn unpack(file: &[u8], magic: &[u8; 4], row: usize) -> Option<(usize, Vec<u8>)> {
    let mut raw = Vec::new();
    zstd::stream::read::Decoder::new(file)
        .ok()?
        .take(MAX_BYTES)
        .read_to_end(&mut raw)
        .ok()?;
    let count = u32::from_le_bytes(raw.get(4..8)?.try_into().ok()?) as usize;
    (raw.starts_with(magic) && count.checked_mul(row)? == raw.len() - 8)
        .then(|| (count, raw.split_off(8)))
}

/// Takes the next column of `count` values of `width` bytes off `data`.
fn column<'a>(data: &mut &'a [u8], count: usize, width: usize) -> impl Iterator<Item = u64> + 'a {
    let (column, rest) = data.split_at(count * width);
    *data = rest;
    (0..count)
        .map(move |i| (0..width).fold(0, |v, b| v | u64::from(column[b * count + i]) << (8 * b)))
}

fn read_index(file: &[u8]) -> Option<Vec<u32>> {
    let (n, data) = unpack(file, b"AHI1", 4)?;
    let mut tile = 0u64;
    Some(
        column(&mut data.as_slice(), n, 4)
            .map(|d| {
                tile = tile.wrapping_add(d);
                tile as u32
            })
            .collect(),
    )
}

/// `(key, height in decimetres)` of every building in a pack. Trust and source stay in
/// the file for other readers.
fn read_pack(file: &[u8]) -> Option<Vec<(u64, u16)>> {
    let (n, data) = unpack(file, b"AHT1", 12)?;
    let data = &mut data.as_slice();
    let mut key = 0u64;
    let keys = column(data, n, 8);
    let heights = column(data, n, 2);
    Some(
        keys.zip(heights)
            .map(|(d, h)| {
                key = key.wrapping_add(d);
                (key, h as u16)
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::osm_parser::ProcessedWay;

    fn pack(magic: &[u8; 4], columns: &[(&[u64], usize)]) -> Vec<u8> {
        let mut raw = magic.to_vec();
        raw.extend((columns[0].0.len() as u32).to_le_bytes());
        for &(values, width) in columns {
            for b in 0..width {
                raw.extend(values.iter().map(|v| (v >> (8 * b)) as u8));
            }
        }
        zstd::encode_all(raw.as_slice(), 19).unwrap()
    }

    /// A folder with one pack at Nairobi: way 7 at 10 storeys, way 8 without a height.
    fn folder() -> (tempfile::TempDir, LLBBox) {
        let dir = tempfile::tempdir().unwrap();
        let bbox = LLBBox::new(-1.29, 36.81, -1.28, 36.82).unwrap();
        let (x, y) = tile(-1.285, 36.815);
        let index = pack(b"AHI1", &[(&[u64::from(x << ZOOM | y)], 4)]);
        std::fs::write(dir.path().join("index.zst"), index).unwrap();
        std::fs::create_dir(dir.path().join(x.to_string())).unwrap();
        let file = pack(
            b"AHT1",
            &[(&[14, 2], 8), (&[300, 0], 2), (&[40, 40], 1), (&[4, 4], 1)],
        );
        std::fs::write(dir.path().join(format!("{x}/{y}.zst")), file).unwrap();
        (dir, bbox)
    }

    fn way(id: u64, tags: &[(&str, &str)]) -> ProcessedElement {
        ProcessedElement::Way(ProcessedWay {
            id,
            nodes: Vec::new(),
            tags: tags
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        })
    }

    #[test]
    fn a_heights_root_reads_both_versions_and_the_newer_wins() {
        let (dir, bbox) = folder();
        let root = dir.path().join("heights");
        let (x, y) = tile(-1.285, 36.815);
        // keys are stored as differences: way 7 (14) in both, way 8 only in v2, way 9 only in v3
        for (version, keys, heights) in
            [("v2", [14u64, 2], [300u64, 60]), ("v3", [14, 4], [90, 30])]
        {
            let to = root.join(version);
            std::fs::create_dir_all(to.join(x.to_string())).unwrap();
            std::fs::copy(dir.path().join("index.zst"), to.join("index.zst")).unwrap();
            let file = pack(
                b"AHT1",
                &[(&keys, 8), (&heights, 2), (&[40, 40], 1), (&[4, 4], 1)],
            );
            std::fs::write(to.join(format!("{x}/{y}.zst")), file).unwrap();
        }
        let read = read(root.to_str().unwrap(), &bbox).unwrap();
        assert_eq!((read[&14], read[&16], read[&18]), (3, 2, 1));
    }

    #[test]
    fn the_data_fills_only_gaps() {
        let (dir, bbox) = folder();
        let heights = Heights::load(dir.path().to_str().unwrap(), &bbox);
        let mut elements = vec![
            way(7, &[("building", "yes")]),
            way(8, &[("building", "yes")]),
        ];
        assert_eq!(heights.apply(&mut elements), 1);
        assert_eq!(elements[0].tags()["building:levels"], "10");
        assert!(!elements[1].tags().contains_key("building:levels"));
        for kept in [
            &[("building", "yes"), ("building:levels", "2")][..],
            &[("building", "yes"), ("height", "4")],
            &[("building:part", "yes")],
            &[("building", "church")],
            &[("building", "yes"), ("wikidata", "Q1")],
        ] {
            let mut elements = vec![way(7, kept)];
            assert_eq!(heights.apply(&mut elements), 0, "{kept:?}");
        }
    }

    #[test]
    fn a_missing_or_broken_pack_fills_nothing() {
        let (dir, bbox) = folder();
        let (x, y) = tile(-1.285, 36.815);
        std::fs::write(dir.path().join(format!("{x}/{y}.zst")), b"broken").unwrap();
        assert!(Heights::load(dir.path().to_str().unwrap(), &bbox).is_empty());
        assert!(Heights::load("/no/such/folder", &bbox).is_empty());
    }

    #[test]
    fn a_web_address_is_fetched_once_and_then_read_offline() {
        use std::io::Write;
        use std::sync::atomic::{AtomicUsize, Ordering};
        let (dir, bbox) = folder();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let served = std::sync::Arc::new(AtomicUsize::new(0));
        let (count, root) = (served.clone(), dir.path().to_path_buf());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut request = [0u8; 2048];
                let n = stream.read(&mut request).unwrap();
                let request = String::from_utf8_lossy(&request[..n]).into_owned();
                let path = request.split_whitespace().nth(1).unwrap();
                let body = std::fs::read(root.join(&path[1..])).unwrap();
                count.fetch_add(1, Ordering::SeqCst);
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                stream.write_all(head.as_bytes()).unwrap();
                stream.write_all(&body).unwrap();
            }
        });
        let cache = tempfile::tempdir().unwrap();
        let source = Source::Web {
            url: address,
            cache: cache.path().to_path_buf(),
        };
        let first = source.read_area(&bbox).unwrap();
        assert_eq!(served.load(Ordering::SeqCst), 2);
        assert_eq!(source.read_area(&bbox).unwrap(), first);
        assert_eq!(served.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn a_height_is_built_as_whole_storeys() {
        assert_eq!(storeys(150), Some(5));
        assert_eq!(storeys(44), Some(1));
        assert_eq!(storeys(14), None);
    }

    #[test]
    fn keys_tell_ways_relations_and_overture_apart() {
        assert_eq!(building_key(false, 5), 10);
        assert_eq!(building_key(true, 5), 11);
        assert_eq!(
            building_key(false, 0x8000_0001_0000_0003),
            0x8000_0000_8000_0002
        );
    }
}
