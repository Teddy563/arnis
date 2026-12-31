//! `--mini-world 1000|500|100`: the Mini Earth as one choice. Finds or fetches the data set,
//! checks it, and writes out the long `--mini-earth` command line behind it. Because it only
//! appends options, the pieces of a job, the settings kept in a world and Resume see an
//! ordinary `--mini-earth` run.

use crate::args::Args;
use clap::Parser;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub const SOURCE: &str = "https://tiles.mineplus.net/mini/";

/// Measured on the whole 1:1000 world (12 GB, 46 minutes, 4 workers, 732 km², no caves).
const BYTES_PER_KM2: f64 = 16.4e6;
const WORKER_SECONDS_PER_KM2: f64 = 15.1;
const CAVES_FACTOR: f64 = 2.25;
/// The data set's village table, in the format of --village-table.
const VILLAGES: &str = "villages.tsv";

const NOT_AVAILABLE: &str = "Mini Earth is not available yet. Try again later.";

#[derive(clap::Args, Debug, Default, Clone)]
pub struct MiniWorldArgs {
    /// Build a Mini Earth world, 1 to 1000, 500 or 100. Fetches and checks its data, and sets
    /// area, origin, ground level and the rest. --bbox picks a part, --output-dir the saves folder.
    #[arg(long, value_name = "SIZE", value_parser = clap::value_parser!(u32))]
    pub mini_world: Option<u32>,

    /// Mini Earth heights: normal (no data pack, default for 1000 and 500) or tall (extended
    /// build height, default for 100).
    #[arg(long, value_name = "normal|tall", value_parser = ["normal", "tall"])]
    pub mini_height: Option<String>,

    /// A Mini Earth data folder on this machine (with manifest.json); nothing is fetched.
    #[arg(long, value_name = "DIR")]
    pub mini_data: Option<PathBuf>,

    /// Download the whole data set of this size first (several GB at 1:100), so that every area can
    /// be built without a connection. Without it only the area's own pieces are loaded.
    #[arg(long, default_value_t = false)]
    pub mini_offline: bool,

    /// Where the Mini Earth index and data are.
    #[arg(long, value_name = "URL", env = "ARNIS_MINI_SOURCE", default_value = SOURCE)]
    pub mini_source: String,

    /// Data version for a new world (v1, v2 ...); default the newest. A world keeps its own.
    #[arg(long, value_name = "vN")]
    pub mini_version: Option<String>,

    /// Print size, disk space and time, then stop.
    #[arg(long, default_value_t = false)]
    pub mini_estimate: bool,

    /// Agree to build the whole 1:100 world (about 1.2 TB and several days).
    #[arg(long, default_value_t = false)]
    pub mini_whole: bool,

    /// Move an existing Mini Earth world to newer data: builds anew only the region files no
    /// player or server has opened, and keeps the old ones in mini-backup/.
    #[arg(long, default_value_t = false)]
    pub mini_update: bool,

    /// Set by --mini-update on its own runs: one plain run, no pieces.
    #[arg(long, hide = true, default_value_t = false)]
    pub mini_plain: bool,
}

/// What a data set is and where it lies.
pub struct Data {
    pub dir: PathBuf,
    pub size: u32,
    pub version: String,
    pub manifest: Value,
}

/// `[x.y.z]` of a version text; missing parts are 0.
fn triple(v: &str) -> [u64; 3] {
    let mut it = v
        .trim_start_matches('v')
        .split(['.', '-', '+'])
        .map(|p| p.parse().unwrap_or(0));
    std::array::from_fn(|_| it.next().unwrap_or(0))
}

fn check_generator(least: &Value) -> Result<(), String> {
    let have = env!("CARGO_PKG_VERSION");
    match least.as_str() {
        Some(least) if triple(least) > triple(have) => Err(format!(
            "This Mini Earth data needs generator {least} or newer. This one is {have}. Update the generator."
        )),
        _ => Ok(()),
    }
}

/// A file name of a data set: nothing that leaves its folder.
fn plain_name(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('.') && !name.contains(['/', '\\', ':'])
}

/// A folder of the index, relative to the source.
fn plain_path(path: &str) -> bool {
    path.trim_end_matches('/').split('/').all(plain_name)
}

fn client() -> Result<reqwest::blocking::Client, String> {
    crate::phone::http()
        .connect_timeout(std::time::Duration::from_secs(20))
        .timeout(None)
        .build()
        .map_err(|e| e.to_string())
}

fn get_bytes(url: &str) -> Result<Vec<u8>, String> {
    client()?
        .get(url)
        .timeout(std::time::Duration::from_secs(120))
        .send()
        .and_then(|r| r.error_for_status())
        .and_then(|r| r.bytes())
        .map(|b| b.to_vec())
        .map_err(|e| format!("{url}: {e}"))
}

pub fn cache_root() -> Result<PathBuf, String> {
    Ok(crate::elevation::cache::user_cache_dir()
        .ok_or("no cache folder")?
        .join("arnis")
        .join("mini-world"))
}

fn files_of(manifest: &Value) -> Result<Vec<(String, u64, String)>, String> {
    let files = manifest["files"]
        .as_object()
        .ok_or("manifest.json lists no files")?;
    files
        .iter()
        .map(|(name, f)| {
            let bytes = f["bytes"].as_u64();
            let sha = f["sha256"].as_str();
            match (plain_name(name), bytes, sha) {
                (true, Some(b), Some(s)) => Ok((name.clone(), b, s.to_string())),
                _ => Err(format!("manifest.json: bad entry {name:?}")),
            }
        })
        .collect()
}

fn read_manifest(dir: &Path) -> Result<Value, String> {
    let path = dir.join("manifest.json");
    let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", path.display()))
}

fn identity(dir: PathBuf, manifest: Value) -> Result<Data, String> {
    let size = manifest["scale"]
        .as_u64()
        .ok_or("manifest.json has no scale")? as u32;
    let version = format!(
        "v{}",
        manifest["version"]
            .as_u64()
            .ok_or("manifest.json has no version")?
    );
    check_generator(&manifest["min_generator"])?;
    Ok(Data {
        dir,
        size,
        version,
        manifest,
    })
}

fn hash_file(path: &Path) -> std::io::Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hash = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            return Ok(format!("{:x}", hash.finalize()));
        }
        hash.update(&buf[..n]);
    }
}

fn stamp_of(path: &Path) -> Option<(u64, u64)> {
    let m = std::fs::metadata(path).ok()?;
    let t = m
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?;
    Some((m.len(), t.as_nanos() as u64))
}

/// Checks every file the manifest names, fetching the missing and wrong ones from `url`.
/// A file that passed is remembered by size and time in a stamp file, so the next run is quick.
fn make_whole(dir: &Path, manifest: &Value, url: Option<&str>) -> Result<(), String> {
    let stamps_at = cache_root()?.join("checked").join(format!(
        "{:x}.json",
        Sha256::digest(dir.to_string_lossy().as_bytes())
    ));
    let mut stamps: Value = std::fs::read(&stamps_at)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_else(|| json!({}));
    let files = files_of(manifest)?;
    let total: u64 = files.iter().map(|f| f.1).sum::<u64>().max(1);
    let mut done = 0u64;
    for (name, bytes, sha) in files {
        let path = dir.join(&name);
        let known = |stamps: &Value| {
            stamp_of(&path).is_some_and(|(len, at)| stamps[&name] == json!([len, at, sha]))
        };
        if !known(&stamps) {
            let good = stamp_of(&path).is_some_and(|(len, _)| len == bytes)
                && hash_file(&path).is_ok_and(|h| h == sha);
            if !good {
                let Some(url) = url else {
                    return Err(format!(
                        "{}: missing, cut short or changed (manifest.json names another checksum).",
                        path.display()
                    ));
                };
                let get = || download(&format!("{url}/{name}"), &path, bytes, &sha, done, total);
                get().or_else(|_| get()).or_else(|_| get()).map_err(|e| {
                    eprintln!("{e}");
                    crate::mini_ranges::NO_INTERNET.to_string()
                })?;
            }
            if let Some((len, at)) = stamp_of(&path) {
                stamps[&name] = json!([len, at, sha]);
                crate::elevation::cache::write_atomic(&stamps_at, stamps.to_string().as_bytes());
            }
        }
        done += bytes;
    }
    Ok(())
}

// shortcut: a broken download starts that file again; add range resume if the 1 GB files hurt.
fn download(
    url: &str,
    to: &Path,
    bytes: u64,
    sha: &str,
    before: u64,
    total: u64,
) -> Result<(), String> {
    let part = to.with_extension("part");
    let fail = |e: &dyn std::fmt::Display| format!("{url}: {e}");
    let mut body = client()?
        .get(url)
        .send()
        .and_then(|r| r.error_for_status())
        .map_err(|e| fail(&e))?;
    let mut file = std::fs::File::create(&part).map_err(|e| fail(&e))?;
    let mut hash = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    let (mut got, mut shown) = (0u64, u64::MAX);
    loop {
        let n = body.read(&mut buf).map_err(|e| fail(&e))?;
        if n == 0 {
            break;
        }
        got += n as u64;
        if got > bytes {
            break;
        }
        hash.update(&buf[..n]);
        file.write_all(&buf[..n]).map_err(|e| fail(&e))?;
        let pct = (before + got) * 100 / total;
        if pct != shown {
            shown = pct;
            if pct.is_multiple_of(10) {
                println!("Mini Earth data: {pct}% of {}", gb(total));
            }
            crate::progress_json::record(
                "mini_download",
                json!({ "done": before + got, "total": total }),
            );
        }
    }
    drop(file);
    if got != bytes || format!("{:x}", hash.finalize()) != sha {
        let _ = std::fs::remove_file(&part);
        return Err(format!(
            "{url}: not the file manifest.json names (size or checksum)."
        ));
    }
    std::fs::rename(&part, to).map_err(|e| fail(&e))
}

fn gb(bytes: u64) -> String {
    match bytes {
        b if b >= 1_000_000_000_000 => format!("{:.1} TB", b as f64 / 1e12),
        b if b >= 1_000_000_000 => format!("{:.1} GB", b as f64 / 1e9),
        b => format!("{:.0} MB", (b as f64 / 1e6).max(1.0)),
    }
}

/// The newest version of `size` already in the cache.
fn cached_versions(size: u32) -> Vec<String> {
    let Ok(root) = cache_root() else {
        return Vec::new();
    };
    let mut found: Vec<String> = std::fs::read_dir(&root)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|v| {
            root.join(v)
                .join(size.to_string())
                .join("manifest.json")
                .is_file()
        })
        .collect();
    found.sort_by_key(|v| triple(v));
    found
}

fn index(source: &str) -> Result<Value, String> {
    let url = format!("{}/latest.json", source.trim_end_matches('/'));
    let get = || {
        client()?
            .get(&url)
            .timeout(std::time::Duration::from_secs(120))
            .send()
            .map_err(|e| {
                eprintln!("{url}: {e}");
                crate::mini_ranges::NO_INTERNET.to_string()
            })
    };
    let response = get().or_else(|_| get()).or_else(|_| get())?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Err(NOT_AVAILABLE.to_string());
    }
    let bytes = response
        .error_for_status()
        .and_then(|r| r.bytes())
        .map_err(|e| format!("{url}: {e}"))?;
    let index: Value = serde_json::from_slice(&bytes).map_err(|e| format!("{url}: {e}"))?;
    if index["index"].as_u64() != Some(1) {
        return Err(format!(
            "{url}: an index this generator cannot read. Update the generator."
        ));
    }
    Ok(index)
}

/// The manifest of `size` in `version` (the newest if none), from the cache or the source.
/// Returns where its files are still to be fetched from.
fn find(source: &str, size: u32, version: Option<&str>) -> Result<(Data, Option<String>), String> {
    let cached = |v: &str| -> Result<(Data, Option<String>), String> {
        let dir = cache_root()?.join(v).join(size.to_string());
        let data = identity(dir.clone(), read_manifest(&dir)?)?;
        let url = format!("{}/{v}/{size}/data", source.trim_end_matches('/'));
        Ok((data, Some(url)))
    };
    // A known version already here needs no server.
    if let Some(v) = version {
        if cached_versions(size).iter().any(|c| c == v) {
            return cached(v);
        }
    }
    let index = match index(source) {
        Ok(i) => i,
        Err(e) => match (version, cached_versions(size).pop()) {
            (None, Some(v)) => {
                println!("Note: the Mini Earth index is out of reach ({e}); using {v} from this computer.");
                return cached(&v);
            }
            _ if e == NOT_AVAILABLE || e == crate::mini_ranges::NO_INTERNET => return Err(e),
            _ => {
                return Err(format!(
                    "Cannot reach the Mini Earth data: {e}\nWith a data folder on this computer, use --mini-data."
                ))
            }
        },
    };
    let version = version
        .or_else(|| index["latest"].as_str())
        .filter(|v| plain_name(v))
        .ok_or("the index names no version")?
        .to_string();
    let entry = &index["versions"][&version];
    check_generator(&entry["min_generator"])?;
    let of_size = &entry["sizes"][size.to_string()];
    let (Some(path), Some(sha)) = (
        of_size["data"].as_str(),
        of_size["manifest_sha256"].as_str(),
    ) else {
        return Err(format!(
            "The index has no 1:{size} data in version {version}."
        ));
    };
    if !plain_path(path) {
        return Err(format!(
            "The index names a folder outside the source: {path:?}"
        ));
    }
    let url = format!(
        "{}/{}",
        source.trim_end_matches('/'),
        path.trim_end_matches('/')
    );
    let bytes = get_bytes(&format!("{url}/manifest.json"))?;
    if format!("{:x}", Sha256::digest(&bytes)) != sha {
        return Err(format!(
            "{url}/manifest.json: not the file the index names."
        ));
    }
    let manifest: Value =
        serde_json::from_slice(&bytes).map_err(|e| format!("manifest.json: {e}"))?;
    let dir = cache_root()?.join(&version).join(size.to_string());
    let data = identity(dir.clone(), manifest)?;
    if data.size != size || data.version != version {
        return Err(format!(
            "{url}: holds 1:{} {}, not 1:{size} {version}.",
            data.size, data.version
        ));
    }
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    crate::elevation::cache::write_atomic(&dir.join("manifest.json"), &bytes);
    Ok((data, Some(url)))
}

/// `[south, west, north, east]` of the whole world.
fn bounds(manifest: &Value) -> Result<[f64; 4], String> {
    let b = |i: usize| {
        manifest["bounds"][i]
            .as_f64()
            .ok_or("manifest.json has no bounds")
    };
    Ok([b(1)?, b(0)?, b(3)?, b(2)?])
}

/// The largest area of a Bedrock world, built in one run.
const BEDROCK_KM2: f64 = 25.0;

/// The heights file and the ground level (the Y of the sea) of a height version. A data set can
/// name them in manifest.json ("heights": {"normal": {"file", "ground_level"}}). Without that,
/// normal is heights-normal.pmtiles with the sea at Y 62 where the set has it, else the older
/// heights-vanilla.pmtiles at Y -32. A world keeps the sea it was made with (`sea`).
fn height_of(manifest: &Value, height: &str, sea: Option<i32>) -> Result<(String, i32), String> {
    let listed = |file: &str| manifest["files"][file].is_object();
    let (mut file, mut ground) = match height {
        "normal" if sea != Some(-32) && listed("heights-normal.pmtiles") => {
            ("heights-normal.pmtiles", 62)
        }
        "normal" => ("heights-vanilla.pmtiles", -32),
        _ => ("heights.pmtiles", -62),
    };
    let entry = &manifest["heights"][height];
    let named = entry["ground_level"].as_i64().map(|g| g as i32);
    // What the set names, unless that is not the sea this world has.
    if sea.is_none() || named.is_none() || named == sea {
        file = entry["file"].as_str().unwrap_or(file);
        ground = named.unwrap_or(ground);
    }
    if !listed(file) {
        return Err(format!("This data set has no {height} heights."));
    }
    match sea {
        Some(y) if y != ground => Err(format!(
            "That world has its sea at Y {y}, which this data set has no heights for."
        )),
        _ => Ok((file.to_string(), ground)),
    }
}

pub struct Estimate {
    pub km2: f64,
    pub world_bytes: u64,
    pub minutes: f64,
    pub download_bytes: u64,
}

fn estimate(
    data: &Data,
    area: [f64; 4],
    caves: bool,
    blinear: bool,
    workers: f64,
) -> Result<Estimate, String> {
    const METRES: f64 = 111_319.49;
    let [s, w, n, e] = area;
    let km2 = (n - s) * METRES * (e - w) * METRES / 1e6;
    // Whole worlds in Anvil: 12 / 27, 48 / 106 and 1,200 / 2,700 GB without and with caves;
    // b_linear about half with caves, 30 % less without.
    let factor = match (caves, blinear) {
        (false, false) => 1.0,
        (false, true) => 0.7,
        (true, false) => CAVES_FACTOR,
        (true, true) => CAVES_FACTOR / 2.0,
    };
    let slower = if caves { CAVES_FACTOR } else { 1.0 };
    let have = |name: &str, bytes: u64| {
        std::fs::metadata(data.dir.join(name)).is_ok_and(|m| m.len() == bytes)
    };
    Ok(Estimate {
        km2,
        world_bytes: (km2 * BYTES_PER_KM2 * factor) as u64,
        minutes: km2 * WORKER_SECONDS_PER_KM2 * slower / workers.max(1.0) / 60.0,
        download_bytes: files_of(&data.manifest)?
            .iter()
            .filter(|(name, bytes, _)| !have(name, *bytes))
            .map(|f| f.1)
            .sum(),
    })
}

fn duration(minutes: f64) -> String {
    match minutes {
        m if m < 1.0 => "under a minute".to_string(),
        m if m < 120.0 => format!("about {m:.0} minutes"),
        m if m < 48.0 * 60.0 => format!("about {:.0} hours", m / 60.0),
        m => format!("about {:.0} days", m / 1440.0),
    }
}

/// Whether `argv` has `--name` or `--name=value`.
fn given(argv: &[OsString], name: &str) -> bool {
    argv.iter().any(|a| {
        a.to_str()
            .is_some_and(|a| a == name || a.strip_prefix(name).is_some_and(|r| r.starts_with('=')))
    })
}

/// What Minecraft shows for a world: a folder cannot hold the colon before the place
/// ("Arnis World 1 [Mini] Parilla") or in a scale ("... 1-1000"), the level name can.
pub fn level_name(folder: &str) -> String {
    let scale = |place: &str| match place.strip_prefix("1-") {
        Some(rest) if rest.starts_with(|c: char| c.is_ascii_digit()) => format!("1:{rest}"),
        _ => place.to_string(),
    };
    if let Some(place) = folder.strip_prefix("Arnis Mini ") {
        return format!("Arnis Mini {}", scale(place));
    }
    for tag in [" [Mini]", " [Infinite]"] {
        if let Some((number, place)) = folder.split_once(&format!("{tag} ")) {
            if number.starts_with("Arnis World ") {
                return format!("{number}{tag}: {}", scale(place));
            }
        }
    }
    folder.to_string()
}

/// The folder of the Mini world of `size` showing `place` (empty: the whole world, named by
/// its size) in `saves`: the one already there, also under the names used before, else a
/// new numbered one.
pub fn folder_name(saves: &std::path::Path, place: &str, size: u32) -> String {
    let same = |dir: &std::path::Path| {
        matches!(crate::one_world::Manifest::load(dir), Ok(Some(m))
            if m.dataset.as_ref().is_some_and(|d| d["scale"].as_u64() == Some(u64::from(size))))
    };
    let scale = format!("1-{size}");
    let tail = if size == 1000 {
        String::new()
    } else {
        format!(" {scale}")
    };
    for brand in ["Arnis Mini", "Mini Earth"] {
        let old = if place.is_empty() {
            format!("{brand} {scale}")
        } else {
            format!("{brand} - {place}{tail}")
        };
        if crate::world_utils::world_folder_name(&old).is_some_and(|n| same(&saves.join(n))) {
            return old;
        }
    }
    let place = if place.is_empty() { &scale } else { place };
    crate::world_utils::tagged_world_folder(saves, "Mini", place, &same)
}

fn world_dir(args: &Args, size: u32) -> Option<(PathBuf, String)> {
    let name = args
        .world_name
        .as_deref()
        .and_then(crate::world_utils::world_folder_name)
        .unwrap_or_else(|| match &args.path {
            Some(saves) => folder_name(saves, "", size),
            None => format!("Arnis Mini 1-{size}"),
        });
    args.path.as_ref().map(|p| (p.join(&name), name))
}

/// The world looks, the one that wins first: each is its flag's name, kept in the world's
/// `dataset` as `look`. None of them is the normal look.
const LOOKS: [&str; 3] = ["post-apocalyptic", "style-decay2", "style-decay"];

pub fn look(args: &Args) -> Option<&'static str> {
    let on = [args.post_apocalyptic, args.style_decay2, args.style_decay];
    LOOKS.iter().zip(on).find(|(_, on)| *on).map(|(l, _)| *l)
}

/// An existing world keeps its look: whatever `argv` asks for gives way to `kept`.
fn keep_look(argv: &mut Vec<OsString>, kept: Option<&str>) {
    let mut value_next = false;
    argv.retain(|a| {
        let a = a.to_str().unwrap_or_default();
        if std::mem::take(&mut value_next) && (a == "true" || a == "false") {
            return false;
        }
        let name = a.strip_prefix("--").unwrap_or_default();
        value_next = LOOKS.contains(&name);
        !LOOKS.contains(&name.split('=').next().unwrap_or_default())
    });
    if let Some(look) = LOOKS.iter().find(|l| Some(**l) == kept) {
        argv.push(format!("--{look}").into());
    }
}

/// `argv` with the long Mini Earth command behind `--mini-world`; other command lines, and
/// those that already name their data (`--mini-earth`: the pieces of a job), as they are.
pub fn expand(argv: Vec<OsString>) -> Result<Vec<OsString>, String> {
    if !given(&argv, "--mini-world")
        || given(&argv, "--mini-earth")
        || given(&argv, "--mini-update")
    {
        return Ok(argv);
    }
    // Errors of the command line itself are clap's to print, later.
    let Ok(mut args) = Args::try_parse_from(&argv) else {
        return Ok(argv);
    };
    // Drawn shapes name their own rectangle: the size and time are for that one.
    let shaped = !args.polygon.is_empty() || args.polygon_file.is_some();
    if shaped {
        crate::args::resolve_shapes(&mut args)?;
    }
    if args.progress == Some(crate::args::ProgressFormat::Json) {
        crate::progress_json::enable();
    }
    let mini = &args.mini_world_args;
    let size = mini.mini_world.unwrap_or_default();
    if ![100, 500, 1000].contains(&size) {
        return Err(format!("--mini-world is 1000, 500 or 100, not {size}."));
    }
    // A Bedrock world is one .mcworld of one area: no folder to add to, no later update.
    let bedrock = args.bedrock;
    if bedrock && args.bbox.is_none() && !mini.mini_estimate {
        return Err("A Bedrock world needs an area: draw one, or pass --bbox. The whole Mini Earth is for Java.".to_string());
    }
    if bedrock && mini.mini_height.as_deref() == Some("tall") {
        return Err("A Bedrock Mini Earth world has normal heights only.".to_string());
    }
    // A drawn shape, like a .mcworld, is a world of that one area: One World only takes rectangles.
    let own = bedrock || shaped;
    // Live builds region by region as players walk: no area, no pieces, no size check.
    let live = given(&argv, "--live");
    if live && own {
        return Err("A live Mini Earth takes no --bedrock and no drawn shape.".to_string());
    }
    let world = world_dir(&args, size).filter(|_| !own);
    let kept = match &world {
        Some((dir, _)) if dir.is_dir() => crate::one_world::Manifest::load(dir)?,
        _ => None,
    };
    let sea = kept.as_ref().map(|m| m.ground_level);
    let kept = match &kept {
        Some(m) => Some(m.dataset.as_ref().ok_or_else(|| {
            "That world shows the real Earth. Give the Mini Earth world another --world-name."
                .to_string()
        })?),
        None => None,
    };
    let mut height = mini.mini_height.clone();
    let mut version = mini.mini_version.clone();
    let kept_look = kept.map(|d| d["look"].as_str().map(str::to_string));
    if let Some(d) = kept {
        let scale = d["scale"].as_u64().unwrap_or(100);
        if scale != u64::from(size) {
            return Err(format!("That world is 1:{scale}. A world keeps its size."));
        }
        let of_world = if d["heights"] == "vanilla" {
            "normal"
        } else {
            "tall"
        };
        if height.as_deref().is_some_and(|h| h != of_world) {
            return Err(format!(
                "That world has {of_world} heights. A world keeps them."
            ));
        }
        height = Some(of_world.to_string());
        let pinned = d["version"].as_str().unwrap_or("v1").to_string();
        if version.as_ref().is_some_and(|v| *v != pinned) {
            return Err(format!(
                "That world was made with data {pinned}. --mini-update moves it to newer data."
            ));
        }
        version = Some(pinned);
    }
    let height = height.unwrap_or_else(|| {
        if size == 100 && !bedrock {
            "tall"
        } else {
            "normal"
        }
        .to_string()
    });

    let (data, url) = match &mini.mini_data {
        Some(dir) => {
            let data = identity(dir.clone(), read_manifest(dir)?)?;
            if data.size != size {
                return Err(format!(
                    "{} holds 1:{}, not 1:{size}.",
                    dir.display(),
                    data.size
                ));
            }
            if version.as_ref().is_some_and(|v| *v != data.version) {
                return Err(format!(
                    "{} holds data {}, this world needs {}.",
                    dir.display(),
                    data.version,
                    version.unwrap_or_default()
                ));
            }
            (data, None)
        }
        None => find(&mini.mini_source, size, version.as_deref())?,
    };
    let (heights, ground) = height_of(&data.manifest, &height, sea)?;

    // Villagers need the data set's own table of villages: the pieces of a world must agree.
    let has_villages = data.manifest["files"][VILLAGES].is_object();
    if args.villages.villages
        && !has_villages
        && args.villages.village_table.is_none()
        && !mini.mini_estimate
    {
        return Err(format!(
            "This Mini Earth data has no village table ({VILLAGES}) yet, so villagers cannot be placed. Leave out --villages."
        ));
    }

    let [s, w, n, e] = bounds(&data.manifest)?;
    let area = match args.bbox {
        Some(b) => {
            let a = [b.min().lat(), b.min().lng(), b.max().lat(), b.max().lng()];
            if a[0] < s - 1e-6 || a[1] < w - 1e-6 || a[2] > n + 1e-6 || a[3] > e + 1e-6 {
                return Err(format!("--bbox leaves the Mini Earth ({s},{w},{n},{e})."));
            }
            a
        }
        None => [s, w, n, e],
    };
    let workers = match args.units.one_world_workers {
        Some(crate::args::Workers::N(n)) => f64::from(n),
        _ => 4.0,
    };
    let blinear = args.blinear_level().is_some();
    let mut est = estimate(&data, area, args.caves, blinear, workers)?;
    let whole = args.bbox.is_none();
    // One area, or a live world, of a set on a server is read by range; the whole world and the
    // offline choice take every file first, as does a set already complete here.
    let ranged = url
        .as_deref()
        .filter(|_| (live || !whole) && !mini.mini_offline && est.download_bytes > 0);
    if let Some(url) = ranged {
        crate::mini_ranges::trim();
        est.download_bytes = if live {
            // Each region's own run loads its pieces as players get there.
            crate::mini_earth::small_files(url, &data.manifest, &heights, false)?
        } else {
            let mut bytes = 0;
            load::pieces(url, &data, &heights, area, false, &mut |n| bytes += n)?;
            bytes
        };
    }
    println!(
        "Mini Earth 1:{size}, data {} of {}, {height} heights\n\
         Area: {:.*} km²{}\nWorld on disk: about {}\nData to download: {}\nTime: {} with {workers:.0} workers",
        data.version,
        data.manifest["date"].as_str().unwrap_or("unknown date"),
        if est.km2 < 10.0 { 2 } else { 0 },
        est.km2,
        if whole { " (the whole world)" } else { "" },
        gb(est.world_bytes),
        if url.is_none() || est.download_bytes == 0 {
            "nothing".into()
        } else if est.download_bytes < 1_000_000 {
            "under 1 MB".into()
        } else {
            gb(est.download_bytes)
        },
        duration(est.minutes),
    );
    crate::progress_json::record(
        "mini_estimate",
        json!({
            "size": size, "version": data.version, "date": data.manifest["date"], "heights": height,
            "km2": est.km2, "world_bytes": est.world_bytes, "download_bytes": est.download_bytes,
            "minutes": est.minutes, "bounds": [s, w, n, e], "villages": has_villages,
        }),
    );
    if mini.mini_estimate {
        std::process::exit(0);
    }
    if size == 100 && whole && !live && !mini.mini_whole && kept.is_none() {
        return Err(format!(
            "The whole 1:100 world takes about {} and {}. Pick an area with --bbox, or add --mini-whole.",
            gb(est.world_bytes),
            duration(est.minutes)
        ));
    }
    if own && est.km2 > BEDROCK_KM2 {
        return Err(format!(
            "A Bedrock world or a drawn shape is built in one run: at most {BEDROCK_KM2:.0} km². Choose a smaller area, or a rectangle in Java."
        ));
    }
    // Only where the user said: without --output-dir a .mcworld would land on the Desktop.
    if own && args.path.is_none() {
        return Err("--mini-world needs --output-dir (the folder for the world).".to_string());
    }
    let Some((dir, name)) = world.or_else(|| {
        own.then(|| {
            let name = args
                .path
                .as_deref()
                .map_or_else(String::new, |p| folder_name(p, "", size));
            (PathBuf::new(), name)
        })
    }) else {
        return Err("--mini-world needs --output-dir (the saves folder).".to_string());
    };
    if url.is_some() {
        let cache = cache_root()?;
        crate::world_utils::check_disk_space(&cache, est.download_bytes)?;
    }
    // An existing world already holds part of its size; the run's own check covers the rest.
    if !own && !live && !dir.is_dir() {
        crate::world_utils::check_disk_space(&dir, est.world_bytes)?;
    }
    let at = match ranged {
        Some(url) => {
            if live {
                crate::mini_earth::small_files(url, &data.manifest, &heights, true)?;
            } else {
                load_area(url, &data, &heights, area, est.download_bytes)?;
            }
            if args.villages.villages && has_villages {
                village_table(url, &data)?;
            }
            url.to_string()
        }
        None => {
            make_whole(&data.dir, &data.manifest, url.as_deref())?;
            data.dir.to_string_lossy().into_owned()
        }
    };

    let mut out = argv.clone();
    if let Some(kept) = kept_look {
        if look(&args) != kept.as_deref() {
            println!("The world keeps the look it was made with.");
        }
        keep_look(&mut out, kept.as_deref());
    }
    let mut set = |flag: &str, value: String| {
        if !given(&argv, flag) {
            out.push(format!("{flag}={value}").into());
        }
    };
    set("--mini-earth", at.clone());
    set("--world-name", name);
    if !own && !live {
        set("--origin", "0,0".into());
    }
    if !shaped && !live {
        set("--bbox", format!("{s},{w},{n},{e}"));
    }
    set("--ground-level", ground.to_string());
    set(
        "--elevation-pmtiles",
        match ranged {
            Some(_) => format!("{at}/{heights}"),
            None => data.dir.join(heights).to_string_lossy().into_owned(),
        },
    );
    set("--regional-style", "on".into());
    if args.villages.villages && has_villages {
        set(
            "--village-table",
            data.dir.join(VILLAGES).to_string_lossy().into_owned(),
        );
    }
    // The live map is drawn by the run that builds the area, so a small one is not cut in pieces.
    let whole_run = args.live_map
        && args.bbox.is_some()
        && est.km2 <= crate::scale::budget::AUTO_SINGLE_BELOW_KM2;
    if !mini.mini_plain && !own && !live && !whole_run {
        set("--unit-regions", "8".into());
        set("--one-world-workers", "4".into());
    }
    if !live {
        set("--threads", "4".into());
    }
    if !own && !given(&argv, "--one-world") {
        out.push("--one-world".into());
    }
    if height == "normal" && !given(&argv, "--vanilla-height") {
        out.push("--vanilla-height".into());
    }
    Ok(out)
}

/// Loads the area's missing pieces, telling how far it is.
fn load_area(
    url: &str,
    data: &Data,
    heights: &str,
    area: [f64; 4],
    total: u64,
) -> Result<(), String> {
    let (mut done, mut shown) = (0, u64::MAX);
    load::pieces(url, data, heights, area, true, &mut |bytes| {
        done += bytes;
        let pct = done * 100 / total.max(1);
        if pct != shown {
            shown = pct;
            crate::progress_json::record("mini_download", json!({ "done": done, "total": total }));
        }
    })
}

/// The village table is read as a file, so it is loaded whole and checked.
fn village_table(url: &str, data: &Data) -> Result<(), String> {
    let (_, bytes, sha) = files_of(&data.manifest)?
        .into_iter()
        .find(|f| f.0 == VILLAGES)
        .ok_or("manifest.json lists no village table")?;
    let path = data.dir.join(VILLAGES);
    if hash_file(&path).is_ok_and(|h| h == sha) {
        return Ok(());
    }
    download(&format!("{url}/{VILLAGES}"), &path, bytes, &sha, 0, bytes)
}

#[path = "mini_load.rs"]
mod load;

#[path = "mini_update.rs"]
mod update;
pub use update::run as run_update;

#[cfg(test)]
#[path = "mini_world_tests.rs"]
mod tests;

#[cfg(test)]
mod look_tests {
    use super::*;

    #[test]
    fn an_existing_world_keeps_its_look() {
        let run = |line: &str, kept: Option<&str>| {
            let mut argv: Vec<OsString> = line.split(' ').map(Into::into).collect();
            keep_look(&mut argv, kept);
            argv.join(" ".as_ref()).into_string().unwrap()
        };
        let asked = "arnis --post-apocalyptic --style-decay=true --style-decay2 false --caves";
        assert_eq!(run(asked, None), "arnis --caves");
        assert_eq!(
            run(asked, Some("style-decay2")),
            "arnis --caves --style-decay2"
        );
        assert_eq!(
            run("arnis", Some("post-apocalyptic")),
            "arnis --post-apocalyptic"
        );
        assert_eq!(run("arnis", Some("nonsense")), "arnis");
    }
}
