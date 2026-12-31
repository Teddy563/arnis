//! Paper and Leaf: the newest build from the project's own download service, and the files a
//! live server folder needs so that the Arnis Live plugin makes its world.

use super::mojang::{self, Progress};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

const PAPER_API: &str = "https://fill.papermc.io/v3/projects/paper";
const LEAF_API: &str = "https://api.github.com/repos/Winds-Studio/Leaf/releases?per_page=30";
/// Built by plugin/arnis-live/build.sh.
pub const PLUGIN_JAR: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/arnis-live.jar"));

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, clap::ValueEnum)]
pub enum ServerKind {
    #[default]
    Vanilla,
    Paper,
    Leaf,
    /// Your own Paper or Leaf server with the Arnis Live plugin: Arnis only builds the land.
    External,
}

impl ServerKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Vanilla => "vanilla",
            Self::Paper => "paper",
            Self::Leaf => "leaf",
            Self::External => "external",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Build {
    /// The Minecraft version it runs.
    pub version: String,
    pub file: String,
    pub url: String,
    pub size: u64,
    /// Empty when the service gives none.
    pub sha256: String,
    /// Paper's channel (STABLE, BETA, ALPHA); empty for Leaf.
    pub channel: String,
}

/// Release versions as numbers; None for snapshots and release candidates.
fn numbers(v: &str) -> Option<Vec<u32>> {
    v.split('.').map(|p| p.parse().ok()).collect()
}

/// Paper's release versions, newest first.
fn paper_versions(project: &Value) -> Vec<String> {
    let mut all: Vec<(Vec<u32>, &str)> = project["versions"]
        .as_object()
        .into_iter()
        .flat_map(|o| o.values())
        .filter_map(Value::as_array)
        .flatten()
        .filter_map(Value::as_str)
        .filter_map(|v| Some((numbers(v)?, v)))
        .collect();
    all.sort();
    all.into_iter().rev().map(|(_, v)| v.to_string()).collect()
}

/// Leaf's released versions, newest first.
fn leaf_versions(releases: &Value) -> Vec<String> {
    let mut all: Vec<(Vec<u32>, String)> = releases
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| r["draft"] != true && r["prerelease"] != true)
        .filter_map(|r| r["tag_name"].as_str()?.strip_prefix("ver-"))
        .filter_map(|v| Some((numbers(v)?, v.to_string())))
        .collect();
    all.sort();
    all.into_iter().rev().map(|(_, v)| v).collect()
}

/// The version both default to: the newest Leaf release Paper has a stable build of, so a
/// world can move between them.
fn common_stable(leaf: &[String], paper_stable: &dyn Fn(&str) -> bool) -> Option<String> {
    leaf.iter().take(6).find(|v| paper_stable(v)).cloned()
}

fn paper_latest(version: &str) -> Result<Build, String> {
    let build = get_json(&format!("{PAPER_API}/versions/{version}/builds/latest"))?;
    paper_build(version, &build).ok_or_else(|| "Could not read the Paper build".to_string())
}

fn paper_stable(version: &str) -> bool {
    paper_latest(version).is_ok_and(|b| b.channel == "STABLE")
}

/// Paper's newest version while it is only a beta, for the user to pick.
pub fn paper_beta() -> Option<Build> {
    let newest = paper_versions(&get_json(PAPER_API).ok()?)
        .into_iter()
        .next()?;
    paper_latest(&newest).ok().filter(|b| b.channel != "STABLE")
}

/// "Beta" or "Alpha" for a build that is not stable, else nothing.
pub fn mark(channel: &str) -> &'static str {
    match channel {
        "BETA" => "Beta",
        "ALPHA" => "Alpha",
        _ => "",
    }
}

fn paper_build(version: &str, build: &Value) -> Option<Build> {
    let d = &build["downloads"]["server:default"];
    Some(Build {
        version: version.to_string(),
        file: d["name"].as_str()?.to_string(),
        url: d["url"].as_str()?.to_string(),
        size: d["size"].as_u64().unwrap_or(0),
        sha256: d["checksums"]["sha256"].as_str().unwrap_or("").to_string(),
        channel: build["channel"].as_str().unwrap_or("").to_string(),
    })
}

/// The newest release's jar, or the one for `wanted`.
fn leaf_build(releases: &Value, wanted: Option<&str>) -> Option<Build> {
    releases
        .as_array()?
        .iter()
        .filter(|r| r["draft"] != true && r["prerelease"] != true)
        .filter_map(|r| {
            let version = r["tag_name"].as_str()?.strip_prefix("ver-")?;
            if wanted.is_some_and(|w| w != version) {
                return None;
            }
            let asset = r["assets"].as_array()?.iter().find(|a| {
                a["name"]
                    .as_str()
                    .is_some_and(|n| n.starts_with("leaf-") && n.ends_with(".jar"))
            })?;
            let build = Build {
                version: version.to_string(),
                file: asset["name"].as_str()?.to_string(),
                url: asset["browser_download_url"].as_str()?.to_string(),
                size: asset["size"].as_u64().unwrap_or(0),
                sha256: asset["digest"]
                    .as_str()
                    .and_then(|d| d.strip_prefix("sha256:"))
                    .unwrap_or("")
                    .to_string(),
                channel: String::new(),
            };
            Some((numbers(version)?, build))
        })
        .max_by(|a, b| a.0.cmp(&b.0))
        .map(|(_, b)| b)
}

/// A list from a download service, kept for an hour; an older copy serves when it cannot be
/// reached (GitHub allows few anonymous requests).
fn get_json(url: &str) -> Result<Value, String> {
    let name: String = url.chars().filter(char::is_ascii_alphanumeric).collect();
    let kept = super::server::server_dir()
        .join("lists")
        .join(format!("{name}.json"));
    let read = || {
        fs::read_to_string(&kept)
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
    };
    let fresh = fs::metadata(&kept)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|age| age.as_secs() < 3600);
    if let Some(v) = fresh.then(read).flatten() {
        return Ok(v);
    }
    let got = mojang::client()
        .and_then(|c| mojang::get_text(&c, url))
        .and_then(|t| {
            let v = serde_json::from_str::<Value>(&t).map_err(|e| e.to_string())?;
            let _ = fs::create_dir_all(kept.parent().unwrap_or(Path::new(".")));
            let _ = crate::world_utils::replace_file_atomically(&kept, t.as_bytes());
            Ok(v)
        });
    got.or_else(|e| read().ok_or(e))
}

/// The build to run, asked of the official services: `wanted`'s latest, else the stable
/// default.
pub fn newest(kind: ServerKind, wanted: Option<&str>) -> Result<Build, String> {
    let unreadable = || format!("Could not read the list of {} builds", kind.name());
    if wanted.is_some_and(|v| numbers(v).is_none()) {
        return Err("That is not a release version".to_string());
    }
    match kind {
        ServerKind::Paper => {
            if let Some(v) = wanted {
                return paper_latest(v);
            }
            let common = get_json(LEAF_API)
                .ok()
                .and_then(|r| common_stable(&leaf_versions(&r), &paper_stable));
            let version = match common {
                Some(v) => v,
                None => paper_versions(&get_json(PAPER_API)?)
                    .into_iter()
                    .take(6)
                    .find(|v| paper_stable(v))
                    .ok_or_else(unreadable)?,
            };
            paper_latest(&version)
        }
        ServerKind::Leaf => {
            let releases = get_json(LEAF_API)?;
            let version = wanted
                .map(str::to_string)
                .or_else(|| common_stable(&leaf_versions(&releases), &paper_stable));
            leaf_build(&releases, version.as_deref()).ok_or_else(unreadable)
        }
        _ => Err("Only Paper and Leaf are looked up here".to_string()),
    }
}

/// The folder of this kind's server, inside the live server folder.
pub fn server_dir(kind: ServerKind) -> PathBuf {
    super::server::server_dir().join(kind.name())
}

fn jar_path(dir: &Path, build: &Build) -> Option<PathBuf> {
    let file = Path::new(&build.file).file_name()?;
    Some(dir.join("builds").join(file))
}

/// The newest build and whether its jar is here. Offline, the last one downloaded.
pub fn available(
    kind: ServerKind,
    dir: &Path,
    wanted: Option<&str>,
) -> Result<(Build, bool), String> {
    let kept: Option<Build> = fs::read_to_string(dir.join("build.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        // A beta kept from an earlier pick is not a default.
        .filter(|b: &Build| match wanted {
            Some(w) => w == b.version,
            None => mark(&b.channel).is_empty(),
        });
    let build = match newest(kind, wanted) {
        Ok(b) => b,
        Err(e) => kept.ok_or(e)?,
    };
    let here = jar_path(dir, &build).is_some_and(|p| p.is_file());
    Ok((build, here))
}

/// The jar of `build`, downloaded and checked if it is not here yet.
pub fn fetch(dir: &Path, build: &Build, progress: Progress) -> Result<PathBuf, String> {
    let path = jar_path(dir, build).ok_or("The build has no file name")?;
    if !path.is_file() {
        if !build.url.starts_with("https://") {
            return Err("The server download is not https".to_string());
        }
        let label = format!("Downloading {}", build.file);
        let bytes = mojang::download(&mojang::client()?, &build.url, build.size, &|f| {
            progress(&label, Some(f))
        })?;
        if !build.sha256.is_empty() && hex(&Sha256::digest(&bytes)) != build.sha256 {
            return Err("The downloaded server did not match its checksum. Try again.".to_string());
        }
        fs::create_dir_all(path.parent().unwrap_or(dir)).map_err(|e| e.to_string())?;
        crate::world_utils::replace_file_atomically(&path, &bytes)?;
    }
    let text = serde_json::to_string(build).map_err(|e| e.to_string())?;
    crate::world_utils::replace_file_atomically(&dir.join("build.json"), text.as_bytes())?;
    Ok(path)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn yaml_quoted(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

/// `bukkit.yml` naming the plugin as the generator of `world`, its other lines kept.
fn with_generator(old: &str, world: &str) -> String {
    let mut out = String::new();
    let mut in_worlds = false;
    for line in old.lines() {
        if !line.starts_with([' ', '\t']) && !line.is_empty() {
            in_worlds = line.starts_with("worlds:");
        }
        if !in_worlds {
            out.push_str(line);
            out.push('\n');
        }
    }
    out.push_str(&format!(
        "worlds:\n  {}:\n    generator: ArnisLive\n",
        yaml_quoted(world)
    ));
    out
}

/// Leaf's global settings with the region format set, its other lines kept.
fn with_region_format(old: &str, blinear: bool, level: i32) -> String {
    let format = if blinear { "B_LINEAR" } else { "MCA" };
    if old.trim().is_empty() {
        return format!(
            "config-version: '3.0'\nmisc:\n  region-format:\n    format-name: {format}\n    compress-level: {level}\n"
        );
    }
    let mut lines: Vec<String> = old.lines().map(str::to_string).collect();
    let indent = |l: &str| l.len() - l.trim_start().len();
    let key = |lines: &[String], name: &str, from: usize, depth: usize| {
        (from..lines.len())
            .take_while(|&i| {
                let l = &lines[i];
                l.trim().is_empty() || l.trim_start().starts_with('#') || indent(l) >= depth
            })
            .find(|&i| indent(&lines[i]) == depth && lines[i].trim_start().starts_with(name))
    };
    let misc = key(&lines, "misc:", 0, 0).unwrap_or_else(|| {
        lines.push("misc:".to_string());
        lines.len() - 1
    });
    let region = key(&lines, "region-format:", misc + 1, 2).unwrap_or_else(|| {
        lines.insert(misc + 1, "  region-format:".to_string());
        misc + 1
    });
    for (name, value) in [
        ("format-name:", format.to_string()),
        ("compress-level:", level.to_string()),
    ] {
        let line = format!("    {name} {value}");
        match key(&lines, name, region + 1, 4) {
            Some(i) => lines[i] = line,
            None => lines.insert(region + 1, line),
        }
    }
    lines.join("\n") + "\n"
}

/// The plugin, its hand-over folder and the generator entry, written before every start.
pub fn prepare(
    kind: ServerKind,
    dir: &Path,
    world: &str,
    handover: &Path,
    blinear: bool,
    level: i32,
) -> Result<(), String> {
    let put = |path: PathBuf, bytes: &[u8]| -> Result<(), String> {
        fs::create_dir_all(path.parent().unwrap_or(dir)).map_err(|e| e.to_string())?;
        crate::world_utils::replace_file_atomically(&path, bytes)
    };
    let read = |path: &Path| fs::read_to_string(path).unwrap_or_default();
    if PLUGIN_JAR.is_empty() {
        return Err(
            "This build carries no Live plugin: run plugin/arnis-live/build.sh, \
                    then build the program again"
                .to_string(),
        );
    }
    put(dir.join("plugins").join("ArnisLive.jar"), PLUGIN_JAR)?;
    let folder = yaml_quoted(&handover.to_string_lossy());
    put(
        dir.join("plugins").join("ArnisLive").join("config.yml"),
        format!("folder: {folder}\n").as_bytes(),
    )?;
    let bukkit = dir.join("bukkit.yml");
    put(
        bukkit.clone(),
        with_generator(&read(&bukkit), world).as_bytes(),
    )?;
    if kind == ServerKind::Leaf {
        // Leaf's loader writes this file on its first start and stops there; with it in place
        // the server starts. It also keeps the loader from updating itself.
        let loader = dir.join("config").join("leaf-loader.yml");
        if !loader.exists() {
            put(loader, b"auto-update:\n  enabled: false\n")?;
        }
        let leaf = dir.join("config").join("leaf-global.yml");
        put(
            leaf.clone(),
            with_region_format(&read(&leaf), blinear, level).as_bytes(),
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn paper_releases_are_ordered_by_number() {
        let p = json!({"versions": {"1.21": ["1.21.11", "1.21.9"], "26.4": ["26.4.1", "26.4", "26.4-rc-2"], "26.10": ["26.10-rc-1"]}});
        assert_eq!(paper_versions(&p), ["26.4.1", "26.4", "1.21.11", "1.21.9"]);
        let b = json!({"channel": "BETA", "downloads": {"server:default": {"name": "paper-26.4.1-94.jar", "url": "https://x/p.jar", "size": 5, "checksums": {"sha256": "ab"}}}});
        let got = paper_build("26.4.1", &b).unwrap();
        assert_eq!(
            (got.file.as_str(), got.sha256.as_str(), mark(&got.channel)),
            ("paper-26.4.1-94.jar", "ab", "Beta")
        );
    }

    #[test]
    fn paper_and_leaf_default_to_the_newest_stable_version_both_have() {
        let r = json!([{"tag_name": "ver-26.2"}, {"tag_name": "ver-26.4.1"}, {"tag_name": "ver-26.3"}, {"tag_name": "ver-26.5", "prerelease": true}]);
        let leaf = leaf_versions(&r);
        assert_eq!(leaf, ["26.4.1", "26.3", "26.2"]);
        // Paper's 26.4.1 is still a beta.
        assert_eq!(common_stable(&leaf, &|v| v != "26.4.1").unwrap(), "26.3");
    }

    #[test]
    fn the_newest_leaf_release_is_picked_by_number_not_order() {
        let asset = |v: &str| json!([{"name": format!("leaf-{v}-1.jar"), "browser_download_url": "https://x/l.jar", "size": 3, "digest": "sha256:cd"}]);
        let r = json!([
            {"tag_name": "ver-1.21.11", "assets": asset("1.21.11")},
            {"tag_name": "ver-26.3", "assets": asset("26.3")},
            {"tag_name": "ver-26.4", "prerelease": true, "assets": asset("26.4")},
        ]);
        let got = leaf_build(&r, None).unwrap();
        assert_eq!((got.version.as_str(), got.sha256.as_str()), ("26.3", "cd"));
        assert_eq!(leaf_build(&r, Some("1.21.11")).unwrap().version, "1.21.11");
    }

    #[test]
    fn the_generator_entry_replaces_only_the_worlds_block() {
        let old = "settings:\n  allow-end: true\nworlds:\n  old:\n    generator: X\naliases: now\n";
        let new = with_generator(old, "it's");
        assert!(new.contains("allow-end: true") && new.contains("aliases: now"));
        assert!(!new.contains("generator: X"));
        assert!(new.ends_with("worlds:\n  'it''s':\n    generator: ArnisLive\n"));
        assert_eq!(with_generator(&new, "it's"), new);
    }

    #[test]
    fn the_region_format_is_set_in_place() {
        let old = "config-version: '3.0'\nnetwork:\n  format-name: keep\nmisc:\n  # c\n  region-format:\n    format-name: MCA\n    io-thread-count: 2\n  other: 1\n";
        let new = with_region_format(old, true, 6);
        assert!(new.contains("  format-name: keep"));
        assert!(new.contains("    format-name: B_LINEAR") && new.contains("    compress-level: 6"));
        assert!(new.contains("io-thread-count: 2") && new.contains("  other: 1"));
        assert_eq!(with_region_format(&new, true, 6), new);
        assert!(with_region_format("", false, 6).contains("format-name: MCA"));
    }
}
