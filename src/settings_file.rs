//! `--settings FILE`: how a world looks, saved and shared as `NAME.arnis.json`, and kept
//! next to a world's level.dat.
//!
//! The file holds command line names without the dashes and values as typed there. It is
//! turned into normal options before the command line is parsed, so the pieces of a job
//! get options and never the file.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use clap::parser::ValueSource;
use clap::{ArgAction, CommandFactory};

use crate::args::Args;

/// The options of this args group.
#[derive(clap::Args, Debug, Default)]
pub struct SettingsArgs {
    /// Read world settings from a file written by --save-settings or the app. An option
    /// given on the command line wins over the file.
    #[arg(long, value_name = "FILE")]
    pub settings: Option<PathBuf>,

    /// Write the world settings this command line asks for to FILE and exit.
    #[arg(long, value_name = "FILE")]
    pub save_settings: Option<PathBuf>,
}

/// What a settings file may hold: how the world looks and plays. Never a folder, a server,
/// a token, the area, the scale or anything about this machine, as a file may come from a
/// stranger.
pub const WORLD_OPTIONS: &[&str] = &[
    "aws-only-elevation",
    "big-rocks",
    "big-trees",
    "bush-density",
    "bushes",
    "canopy-height",
    "cave-biomes",
    "cave-datum-y",
    "cave-ores",
    "cave-seed",
    "cave-structures",
    "cave-style",
    "caves",
    "christmas",
    "climate-mode",
    "coral",
    "disable-height-limit",
    "field-crops",
    "field-water",
    "field-water-where",
    "fields",
    "fillground",
    "flood-level",
    "gamemode",
    "ground-plants",
    "height-multiplier",
    "interior",
    "keep-mapped-trees",
    "legacy-trees",
    "live-map",
    "max-tree-size",
    "mob-spawning",
    "mc-version",
    "mini-names",
    "mode",
    "no-buildings",
    "no-parked-cars",
    "own-models",
    "pedestrians",
    "post-apocalyptic",
    "props",
    "published-models",
    "regional-animals",
    "regional-style",
    "river-bed",
    "road-detail",
    "road-edge",
    "road-surface",
    "fit-road-slabs",
    "bike-lanes",
    "rock-density",
    "rock-places",
    "rock-size",
    "rock-stone",
    "rocks",
    "seed",
    "start-book",
    "stronghold-places",
    "strongholds",
    "structure-min-distance",
    "structures",
    "style-decay",
    "style-decay2",
    "surface-patches",
    "surface-structures",
    "traffic-lights",
    "tree-density",
    "tree-height",
    "tree-height-range",
    "tree-mix",
    "tree-realm",
    "tree-size-weights",
    "trees",
    "village-farms",
    "village-max-people",
    "village-places",
    "villagers",
    "villages",
    "water-bed",
    "water-detail",
    "water-holes",
    "water-max-depth",
    "water-plants",
    "winter",
    "world-time",
    "world-type",
];

/// Name of the copy kept in a world.
pub const WORLD_FILE: &str = "arnis_settings.json";

const FORMAT: u32 = 1;

#[derive(serde::Serialize, serde::Deserialize)]
struct SettingsFile {
    arnis_settings: u32,
    #[serde(default)]
    name: String,
    #[serde(default)]
    made_with: String,
    #[serde(default)]
    style: String,
    options: BTreeMap<String, String>,
}

/// A file's settings, checked, and the names this version does not know.
#[derive(Debug)]
pub struct Loaded {
    pub name: String,
    pub options: BTreeMap<String, String>,
    pub unknown: Vec<String>,
    /// The entries behind `unknown`, so that saving again does not lose them.
    pub kept: BTreeMap<String, String>,
}

fn is_switch(action: &ArgAction) -> bool {
    matches!(action, ArgAction::SetTrue | ArgAction::SetFalse)
}

/// `name=value` as the command line takes it; `None` for a switch the file says is off.
pub fn token(name: &str, value: &str) -> Option<String> {
    let cmd = Args::command();
    let switch = cmd
        .get_arguments()
        .any(|a| a.get_long() == Some(name) && is_switch(a.get_action()));
    match (switch, value) {
        (false, _) => Some(format!("--{name}={value}")),
        (true, "true") => Some(format!("--{name}")),
        (true, _) => None,
    }
}

/// Whether this version has the option.
pub fn known(name: &str) -> bool {
    Args::command()
        .get_arguments()
        .any(|a| a.get_long() == Some(name))
}

/// Reads and checks a settings file. A folder or server in it is refused, a wrong value is
/// refused with the command line's own message, a name from a newer version is skipped.
pub fn parse(text: &str) -> Result<Loaded, String> {
    let file: SettingsFile =
        serde_json::from_str(text).map_err(|e| format!("Not a settings file: {e}"))?;
    if file.arnis_settings != FORMAT {
        return Err(format!(
            "This settings file is format {}, this version reads format {FORMAT}.",
            file.arnis_settings
        ));
    }
    let mut out = Loaded {
        name: file.name,
        options: BTreeMap::new(),
        unknown: Vec::new(),
        kept: BTreeMap::new(),
    };
    for (name, value) in file.options {
        if !known(&name) {
            out.kept.insert(name.clone(), value);
            out.unknown.push(name);
            continue;
        }
        if !WORLD_OPTIONS.contains(&name.as_str()) {
            return Err(format!("A settings file may not set --{name}."));
        }
        if let Some(token) = token(&name, &value) {
            <Args as clap::Parser>::try_parse_from(["arnis", &token]).map_err(|e| {
                let text = e.to_string();
                let line = text.lines().next().unwrap_or_default();
                format!("{name}: {}", line.trim_start_matches("error: "))
            })?;
        }
        out.options.insert(name, value);
    }
    Ok(out)
}

pub fn read(path: &Path) -> Result<Loaded, String> {
    let size = std::fs::metadata(path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .len();
    if size > 1 << 20 {
        return Err(format!(
            "{}: too large for a settings file.",
            path.display()
        ));
    }
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    parse(&text)
}

pub fn write(path: &Path, name: &str, options: &BTreeMap<String, String>) -> Result<(), String> {
    let file = SettingsFile {
        arnis_settings: FORMAT,
        name: name.to_string(),
        made_with: env!("CARGO_PKG_VERSION").to_string(),
        style: "custom".to_string(),
        options: options.clone(),
    };
    let text = serde_json::to_string_pretty(&file).map_err(|e| e.to_string())?;
    crate::world_utils::replace_file_atomically(path, text.as_bytes())
        .map_err(|e| format!("Failed to write {}: {e}", path.display()))
}

/// The world settings `argv` (program name first) asks for that differ from the defaults.
pub fn options_of(argv: &[OsString]) -> Result<BTreeMap<String, String>, String> {
    let cmd = Args::command();
    let matches = cmd
        .clone()
        .try_get_matches_from(argv)
        .map_err(|e| e.to_string())?;
    let mut out = BTreeMap::new();
    for &name in WORLD_OPTIONS {
        let Some(arg) = cmd.get_arguments().find(|a| a.get_long() == Some(name)) else {
            continue;
        };
        let id = arg.get_id().as_str();
        if matches.value_source(id) != Some(ValueSource::CommandLine) {
            continue;
        }
        if is_switch(arg.get_action()) {
            out.insert(name.to_string(), "true".to_string());
            continue;
        }
        let join = |values: Vec<std::borrow::Cow<str>>| values.join(",");
        let value = join(
            matches
                .get_raw(id)
                .into_iter()
                .flatten()
                .map(|v| v.to_string_lossy())
                .collect(),
        );
        let default = join(
            arg.get_default_values()
                .iter()
                .map(|v| v.to_string_lossy())
                .collect(),
        );
        if value != default {
            out.insert(name.to_string(), value);
        }
    }
    Ok(out)
}

/// `argv` with every `--settings FILE` replaced by the file's options, each left out where
/// the command line gives it too.
fn expand(argv: Vec<OsString>) -> Result<(Vec<OsString>, Vec<String>), String> {
    let mut rest = Vec::with_capacity(argv.len());
    let mut files = Vec::new();
    let mut args = argv.into_iter();
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--settings") => files.push(PathBuf::from(
                args.next().ok_or("--settings needs a file.")?,
            )),
            Some(a) if a.starts_with("--settings=") => {
                files.push(PathBuf::from(&a["--settings=".len()..]))
            }
            _ => rest.push(arg),
        }
    }
    let mut notes = Vec::new();
    let [file] = files.as_slice() else {
        return match files.len() {
            0 => Ok((rest, notes)),
            _ => Err("--settings takes one file.".to_string()),
        };
    };
    let loaded = read(file)?;
    if !loaded.unknown.is_empty() {
        notes.push(format!(
            "Settings this version does not know were skipped: {}",
            loaded.unknown.join(", ")
        ));
    }
    let given: Vec<String> = rest
        .iter()
        .filter_map(|a| a.to_str()?.strip_prefix("--"))
        .map(|a| a.split('=').next().unwrap_or(a).to_string())
        .collect();
    for (name, value) in &loaded.options {
        if !given.contains(name) {
            rest.extend(token(name, value).map(OsString::from));
        }
    }
    Ok((rest, notes))
}

static ARGV: OnceLock<Vec<OsString>> = OnceLock::new();

/// Expands `--settings` in this process's command line and keeps the result for [`argv`].
pub fn expand_process_args() -> Result<Vec<OsString>, String> {
    let (argv, notes) = expand(std::env::args_os().collect())?;
    for note in notes {
        eprintln!("Warning: {note}");
    }
    let argv = crate::mini_world::expand(argv)?;
    Ok(ARGV.get_or_init(|| argv).clone())
}

/// The command line this process runs with, a settings file already turned into options.
pub fn argv() -> Vec<OsString> {
    ARGV.get()
        .cloned()
        .unwrap_or_else(|| std::env::args_os().collect())
}

/// Keeps `options` next to the world's level.dat. The first settings of a world stay, and a
/// world built with the defaults gets no file, so it is the same as without this.
pub fn keep_in_world(world_dir: &Path, argv: &[OsString]) {
    let path = world_dir.join(WORLD_FILE);
    if path.exists() {
        return;
    }
    let written = options_of(argv).and_then(|options| {
        if options.is_empty() {
            return Ok(());
        }
        let name = world_dir.file_name().unwrap_or_default().to_string_lossy();
        write(&path, &name, &options)
    });
    if let Err(e) = written {
        eprintln!("Warning: the world's settings file was not written: {e}");
    }
}

/// The window's flags and the regular settings, as a job keeps them for Resume.
pub fn job_settings(argv: &[std::ffi::OsString], flags: &[String]) -> Vec<String> {
    let mut out: Vec<String> = flags
        .iter()
        .filter_map(|f| crate::scale::kept_option(f))
        .collect();
    // The regular settings, which are no flags of the window's: Resume puts them back too.
    let name = |f: &str| f.split('=').next().unwrap_or_default().to_string();
    for arg in argv.iter().filter_map(|a| a.to_str()) {
        if LOOK_FLAGS.contains(&name(arg).as_str()) && !flags.iter().any(|f| name(f) == name(arg)) {
            out.push(arg.to_string());
        }
    }
    out
}

/// The regular settings a job keeps: `LOOK_CONTROLS` of `js/meld-features.js`.
pub const LOOK_FLAGS: &[&str] = &[
    "--mode",
    "--overture",
    "--no-3d",
    "--interior",
    "--height-multiplier",
    "--fillground",
    "--caves",
    "--canopy-height",
    "--max-tree-size",
    "--fields",
    "--flood-level",
    "--legacy-trees",
    "--winter",
    "--lidar",
    "--garden-detail",
    "--measured-trees",
    "--measured-heights",
    "--measured-roofs",
    "--lidar-max-mb",
    "--post-apocalyptic",
    "--christmas",
    "--published-models",
    "--gamemode",
    "--world-time",
    "--world-type",
    "--mob-spawning",
    "--map-item",
    "--live-map",
    "--start-book",
    "--signage",
    "--discoveries",
    "--traffic-lights",
    "--moving-vehicles",
    "--pedestrians",
    "--police-chase",
    "--zombie-outbreak",
    "--disasters",
    "--body-gravity",
    "--disable-height-limit",
    "--aws-only-elevation",
    "--bake-lighting",
    "--voxy-lod",
    "--dh-lod",
    "--rocks",
    "--bushes",
    "--regional-style",
];

#[cfg(test)]
mod tests {
    use super::*;

    fn argv(a: &[&str]) -> Vec<OsString> {
        std::iter::once("arnis")
            .chain(a.iter().copied())
            .map(Into::into)
            .collect()
    }

    fn file(dir: &Path, options: &str) -> String {
        let path = dir.join("a.arnis.json");
        std::fs::write(
            &path,
            format!(r#"{{"arnis_settings":1,"options":{options}}}"#),
        )
        .unwrap();
        path.to_string_lossy().into_owned()
    }

    #[test]
    fn options_go_to_a_file_and_back() {
        let dir = tempfile::tempdir().unwrap();
        let given = argv(&[
            "--caves",
            "--winter=true",
            "--rocks",
            "false",
            "--flood-level=2.5",
            "--no-buildings",
            "--max-tree-size=medium",
            "--bush-density=0.05",
            "--threads=4",
            "--cave-structures",
        ]);
        let options = options_of(&given).unwrap();
        assert_eq!(options.get("rocks").map(String::as_str), Some("false"));
        assert_eq!(options.get("caves").map(String::as_str), Some("true"));
        assert_eq!(options["cave-structures"], "mineshaft,dungeon");
        // A default and a machine option are not kept.
        assert!(!options.contains_key("bush-density") && !options.contains_key("threads"));
        let path = dir.path().join("x.arnis.json");
        write(&path, "x", &options).unwrap();
        let back = expand(argv(&["--settings", path.to_str().unwrap()]))
            .unwrap()
            .0;
        assert_eq!(options_of(&back).unwrap(), options);
    }

    #[test]
    fn a_saved_file_keeps_the_options_of_every_part() {
        let given = argv(&[
            "--regional-style=on",
            "--regional-animals",
            "--water-bed=classic",
            "--water-max-depth=12",
            "--water-holes=50",
            "--water-plants=50",
            "--coral=0",
            "--mc-version=26.3",
            "--traffic-lights",
        ]);
        let options = options_of(&given).unwrap();
        assert_eq!(options.len(), given.len() - 1, "{options:?}");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.arnis.json");
        write(&path, "x", &options).unwrap();
        assert_eq!(read(&path).unwrap().options, options);
    }

    #[test]
    fn the_command_line_wins() {
        let dir = tempfile::tempdir().unwrap();
        let path = file(
            dir.path(),
            r#"{"flood-level":"3","winter":"true","caves":"false"}"#,
        );
        let (got, _) =
            expand(argv(&[&format!("--settings={path}"), "--flood-level", "1"])).unwrap();
        assert_eq!(got, argv(&["--flood-level", "1", "--winter=true"]));
    }

    #[test]
    fn a_strangers_file_cannot_point_at_this_machine() {
        for bad in [
            r#"{"output-dir":"/tmp"}"#,
            r#"{"structure-data":"/tmp"}"#,
            r#"{"overpass-url":"http://example.test"}"#,
            r#"{"threads":"64"}"#,
            r#"{"settings":"/tmp/b"}"#,
            r#"{"max-tree-size":"huge"}"#,
        ] {
            let text = format!(r#"{{"arnis_settings":1,"options":{bad}}}"#);
            assert!(parse(&text).is_err(), "{bad}");
        }
        let newer = parse(r#"{"arnis_settings":1,"options":{"moon-cheese":"9"}}"#).unwrap();
        assert_eq!(newer.unknown, ["moon-cheese"]);
        assert!(newer.kept.contains_key("moon-cheese"));
        assert!(newer.options.is_empty());
    }

    #[test]
    fn every_world_option_is_a_flag() {
        let cmd = Args::command();
        for name in WORLD_OPTIONS {
            assert!(
                cmd.get_arguments().any(|a| a.get_long() == Some(name)),
                "{name}"
            );
        }
    }

    #[test]
    fn a_default_world_gets_no_file_and_the_first_settings_stay() {
        let dir = tempfile::tempdir().unwrap();
        keep_in_world(dir.path(), &argv(&[]));
        assert!(!dir.path().join(WORLD_FILE).exists());
        keep_in_world(dir.path(), &argv(&["--winter=true"]));
        keep_in_world(dir.path(), &argv(&["--caves"]));
        let kept = read(&dir.path().join(WORLD_FILE)).unwrap();
        assert_eq!(kept.options.keys().collect::<Vec<_>>(), ["winter"]);
    }

    #[test]
    fn a_job_keeps_the_regular_settings() {
        let given = argv(&["--winter=false", "--caves", "--threads=4", "--rocks=false"]);
        assert_eq!(
            job_settings(&given, &["--rocks=false".into()]),
            ["--rocks=false", "--winter=false", "--caves"]
        );
    }

    #[test]
    fn the_window_restores_what_a_job_keeps() {
        let js = include_str!("gui/js/meld-features.js");
        let list = &js[js.find("const LOOK_CONTROLS").unwrap()..];
        let look: Vec<&str> = list[..list.find("\n];").unwrap()]
            .split("['")
            .skip(1)
            .map(|row| &row[..row.find('\'').unwrap()])
            .collect();
        assert_eq!(look, LOOK_FLAGS);
        let cmd = Args::command();
        for flag in LOOK_FLAGS {
            assert!(
                cmd.get_arguments()
                    .any(|a| a.get_long() == Some(&flag[2..])),
                "{flag}"
            );
        }
    }

    /// The window draws a switch for each kind the generator lists; each needs its name.
    #[test]
    fn every_structure_kind_has_a_switch_name() {
        let texts: BTreeMap<String, String> =
            serde_json::from_str(include_str!("gui/locales/en-US.json")).unwrap();
        for kind in &crate::vanilla::KINDS[..crate::vanilla::STRONGHOLD] {
            let key = format!("structure_{}", kind.name);
            assert!(texts.contains_key(&key), "no text {key} in en-US.json");
        }
    }
}
