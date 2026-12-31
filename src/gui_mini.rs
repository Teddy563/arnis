//! The window's Mini Earth page (`gui/js/mini-mode.js`). It runs this same executable with
//! `--mini-world`, so the window and the command line build the same world, and the data a
//! process loads once (names, data set) never mixes with a real Earth run of the window.

use serde::Deserialize;
use std::path::{Path, PathBuf};

/// What the page asks for.
#[cfg_attr(not(any(feature = "gui", test)), allow(dead_code))]
#[derive(Deserialize, Default, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct Request {
    pub size: u32,
    pub height: String,
    pub names: String,
    /// `south,west,north,east`; empty for the whole world.
    pub bbox: String,
    /// Drawn shapes, each `lat,lng lat,lng ...`; used instead of `bbox`.
    pub polygons: Vec<String>,
    pub spawn_lat: Option<f64>,
    pub spawn_lng: Option<f64>,
    pub bedrock: bool,
    pub world_name: String,
    pub save_path: String,
    /// `style-decay2` or `post-apocalyptic`; anything else is the normal look.
    pub look: String,
    pub caves: bool,
    pub structures: bool,
    /// `--road-edge`; missing or `stairs` is the default.
    pub road_edge: Option<String>,
    pub villages: bool,
    /// b_linear region files, for Leaf servers only.
    pub blinear: bool,
    pub live_map: bool,
    /// Missing reads as on.
    pub start_book: Option<bool>,
    /// Download the whole data set first, to build without a connection later.
    pub offline: bool,
    pub whole_agreed: bool,
    pub estimate: bool,
    pub update: bool,
}

#[cfg_attr(not(any(feature = "gui", test)), allow(dead_code))]
/// The command line for `r`. Every value goes in as `--name=value`, so none reads as a flag.
pub fn command_line(r: &Request) -> Vec<String> {
    let mut out = vec![
        format!("--mini-world={}", r.size),
        "--progress=json".to_string(),
        "--no-update-check".to_string(),
    ];
    for (flag, value) in [
        ("--output-dir", &r.save_path),
        ("--mini-height", &r.height),
        ("--mini-names", &r.names),
        ("--bbox", &r.bbox),
        ("--world-name", &r.world_name),
    ] {
        if !value.is_empty() {
            out.push(format!("{flag}={value}"));
        }
    }
    if ["style-decay2", "post-apocalyptic"].contains(&r.look.as_str()) {
        out.push(format!("--{}", r.look));
    }
    if let Some(edge) = r
        .road_edge
        .as_deref()
        .filter(|e| ["slabs", "flat"].contains(e))
    {
        out.push(format!("--road-edge={edge}"));
    }
    out.extend(r.polygons.iter().map(|p| format!("--polygon={p}")));
    if let (Some(lat), Some(lng)) = (r.spawn_lat, r.spawn_lng) {
        out.push(format!("--spawn-lat={lat}"));
        out.push(format!("--spawn-lng={lng}"));
    }
    for (on, flags) in [
        (r.bedrock, &["--bedrock"][..]),
        (r.caves, &["--caves"][..]),
        (
            r.structures,
            &["--structures=all", "--structure-data=auto"][..],
        ),
        (r.villages, &["--villages", "--interior"][..]),
        (r.blinear, &["--region-format=blinear"][..]),
        (r.offline, &["--mini-offline"][..]),
        (r.live_map, &["--live-map"][..]),
        (r.start_book == Some(false), &["--start-book=false"][..]),
        (r.whole_agreed, &["--mini-whole"][..]),
        (r.estimate, &["--mini-estimate"][..]),
        (r.update, &["--mini-update"][..]),
    ] {
        if on {
            out.extend(flags.iter().map(|f| f.to_string()));
        }
    }
    out
}

#[cfg_attr(not(any(feature = "gui", test)), allow(dead_code))]
/// The only files the page may read: the index, and a map's tile list and place list.
/// Fetched here because the tile server does not let a window page read them itself.
fn readable(path: &str) -> bool {
    let parts: Vec<&str> = path.split('/').collect();
    match parts.as_slice() {
        ["latest.json"] => true,
        [v, size, "map", file] => {
            v.strip_prefix('v')
                .is_some_and(|n| n.parse::<u32>().is_ok())
                && ["100", "500", "1000"].contains(size)
                && ["index.json", "places.json"].contains(file)
        }
        _ => false,
    }
}

/// What the finished message's button does on this computer.
#[cfg_attr(not(any(feature = "gui", test)), allow(dead_code))]
#[derive(Debug, PartialEq)]
pub enum Open {
    /// Start the official launcher: a fixed program with fixed arguments, never a shell.
    Launcher(PathBuf, Vec<String>),
    /// Hand the .mcworld to the program that owns the file type.
    Import(PathBuf),
    Folder(PathBuf),
}

/// `path` is the .mcworld for Bedrock, the saves folder for Java. The launcher is only
/// started when the world is in its own saves folder; Prism and other launchers keep theirs
/// elsewhere and get the folder.
#[cfg_attr(not(any(feature = "gui", test)), allow(dead_code))]
pub fn open_plan(
    os: &str,
    bedrock: bool,
    path: &Path,
    env: &dyn Fn(&str) -> Option<PathBuf>,
    exists: &dyn Fn(&Path) -> bool,
    mcworld_has_handler: bool,
) -> Result<Open, String> {
    if bedrock {
        if path.extension().is_none_or(|e| e != "mcworld") || !path.is_file() {
            return Err("The world file is not there any more.".to_string());
        }
        return Ok(if os == "windows" && mcworld_has_handler {
            Open::Import(path.to_path_buf())
        } else {
            Open::Folder(path.parent().unwrap_or(Path::new(".")).to_path_buf())
        });
    }
    if !path.is_dir() {
        return Err("The saves folder is not there.".to_string());
    }
    let own = |var: &str, rest: &str| env(var).is_some_and(|base| base.join(rest) == path);
    let under = |var: &str, rest: &str| env(var).map(|base| base.join(rest)).filter(|p| exists(p));
    let fixed = |p: &str| Some(PathBuf::from(p)).filter(|p| exists(p));
    let run = |program: PathBuf, args: &[&str]| {
        Open::Launcher(program, args.iter().map(|a| a.to_string()).collect())
    };
    let found = match os {
        "windows" if own("APPDATA", ".minecraft/saves") => {
            let exe = "Minecraft Launcher/MinecraftLauncher.exe";
            // The Microsoft Store launcher has no program path to start.
            let store = "Packages/Microsoft.4297127D64EC6_8wekyb3d8bbwe";
            under("ProgramFiles(x86)", exe)
                .or_else(|| under("ProgramFiles", exe))
                .map(|p| run(p, &[]))
                .or_else(|| {
                    under("LOCALAPPDATA", store).map(|_| {
                        run(
                            "explorer.exe".into(),
                            &[r"shell:AppsFolder\Microsoft.4297127D64EC6_8wekyb3d8bbwe!Minecraft"],
                        )
                    })
                })
        }
        "macos" if own("HOME", "Library/Application Support/minecraft/saves") => {
            fixed("/Applications/Minecraft.app")
                .or_else(|| under("HOME", "Applications/Minecraft.app"))
                .map(|app| run("/usr/bin/open".into(), &["-a", &app.to_string_lossy()]))
        }
        "linux" if own("HOME", ".minecraft/saves") => [
            "/usr/bin/minecraft-launcher",
            "/usr/local/bin/minecraft-launcher",
            "/opt/minecraft-launcher/minecraft-launcher",
        ]
        .into_iter()
        .find_map(fixed)
        .map(|p| run(p, &[])),
        "linux" if own("HOME", ".var/app/com.mojang.Minecraft/.minecraft/saves") => {
            fixed("/var/lib/flatpak/app/com.mojang.Minecraft")
                .or_else(|| under("HOME", ".local/share/flatpak/app/com.mojang.Minecraft"))
                .map(|_| run("/usr/bin/flatpak".into(), &["run", "com.mojang.Minecraft"]))
        }
        _ => None,
    };
    Ok(found.unwrap_or_else(|| Open::Folder(path.to_path_buf())))
}

#[cfg(feature = "gui")]
pub mod commands {
    use super::{command_line, readable, Request};
    use std::io::{BufRead, BufReader};
    use std::process::{Child, Command, Stdio};
    use std::sync::Mutex;
    use tauri::Emitter;

    /// The run in progress; estimates are not kept here.
    static RUN: Mutex<Option<Child>> = Mutex::new(None);

    fn source() -> String {
        std::env::var("ARNIS_MINI_SOURCE").unwrap_or_else(|_| crate::mini_world::SOURCE.to_string())
    }

    #[tauri::command]
    pub fn gui_mini_source() -> String {
        source()
    }

    #[tauri::command]
    pub async fn gui_mini_fetch(path: String) -> Result<String, String> {
        if !readable(&path) {
            return Err(format!("Not a Mini Earth file: {path}"));
        }
        let url = format!("{}/{path}", source().trim_end_matches('/'));
        tauri::async_runtime::spawn_blocking(move || {
            crate::phone::http()
                .user_agent(concat!("arnis/", env!("CARGO_PKG_VERSION")))
                .build()
                .and_then(|c| c.get(&url).send())
                .and_then(|r| r.error_for_status())
                .and_then(|r| r.text())
                .map_err(|e| e.to_string())
        })
        .await
        .map_err(|e| e.to_string())?
    }

    /// Starts a run and reports its output lines as `mini-line`, its end as `mini-exit`.
    #[tauri::command]
    pub fn gui_mini_run(app: tauri::AppHandle, request: Request, id: u32) -> Result<(), String> {
        let mut cmd = Command::new(crate::phone::engine_exe()?);
        cmd.args(command_line(&request))
            // Mini Earth has its own data: the variable for Real Earth would fail the run.
            .env_remove("ARNIS_LOCAL_DATA")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut run = RUN.lock().unwrap_or_else(|e| e.into_inner());
        if !request.estimate
            && run
                .as_mut()
                .is_some_and(|c| c.try_wait().ok().flatten().is_none())
        {
            return Err("A Mini Earth world is already being built.".to_string());
        }
        let mut child = cmd.spawn().map_err(|e| e.to_string())?;
        let out = child.stdout.take().ok_or("no output")?;
        let err = child.stderr.take().ok_or("no output")?;
        let kept = if request.estimate {
            Some(child)
        } else {
            *run = Some(child);
            None
        };
        drop(run);
        std::thread::spawn(move || {
            let errors = {
                let app = app.clone();
                std::thread::spawn(move || {
                    for line in BufReader::new(err).lines().map_while(Result::ok) {
                        let _ = app.emit("mini-line", (id, line));
                    }
                })
            };
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                let _ = app.emit("mini-line", (id, line));
            }
            let _ = errors.join();
            let child = kept.or_else(|| RUN.lock().unwrap_or_else(|e| e.into_inner()).take());
            let ok = child
                .and_then(|mut c| c.wait().ok())
                .is_some_and(|s| s.success());
            let _ = app.emit("mini-exit", (id, ok));
        });
        Ok(())
    }

    fn mcworld_has_handler() -> bool {
        cfg!(target_os = "windows")
            && Command::new("reg")
                .args(["query", r"HKCR\.mcworld"])
                .output()
                .is_ok_and(|o| o.status.success())
    }

    /// The folder a world of `place` (empty: the whole world) gets in `save_path`.
    #[tauri::command]
    pub fn gui_mini_world_name(save_path: String, place: String, size: u32) -> String {
        crate::mini_world::folder_name(std::path::Path::new(&save_path), &place, size)
    }

    /// The finished message's button. With `check` nothing starts: the page only asks what
    /// it would do, to word the button. Returns "launcher", "import" or "folder".
    #[tauri::command]
    pub fn gui_mini_open(bedrock: bool, path: String, check: bool) -> Result<&'static str, String> {
        let plan = super::open_plan(
            std::env::consts::OS,
            bedrock,
            std::path::Path::new(&path),
            &|name| std::env::var_os(name).map(Into::into),
            &|p| p.exists(),
            mcworld_has_handler(),
        )?;
        let kind = match &plan {
            super::Open::Launcher(..) => "launcher",
            super::Open::Import(..) => "import",
            super::Open::Folder(..) => "folder",
        };
        if check {
            return Ok(kind);
        }
        let start = |mut cmd: Command| -> Result<(), String> {
            let mut child = cmd.spawn().map_err(|e| e.to_string())?;
            std::thread::spawn(move || child.wait());
            Ok(())
        };
        match plan {
            super::Open::Launcher(program, args) => {
                let mut cmd = Command::new(program);
                cmd.args(args);
                start(cmd)?;
            }
            super::Open::Import(file) => {
                crate::gui::show_in_file_manager(&file.to_string_lossy(), false)?;
            }
            super::Open::Folder(dir) => {
                if cfg!(target_os = "windows") {
                    crate::gui::show_in_file_manager(&dir.to_string_lossy(), false)?;
                } else {
                    let opener = if cfg!(target_os = "macos") {
                        "open"
                    } else {
                        "xdg-open"
                    };
                    let mut cmd = Command::new(opener);
                    cmd.arg(dir);
                    start(cmd)?;
                }
            }
        }
        Ok(kind)
    }

    /// Stops the build this window started. Its pieces stop with it, and the same choice
    /// builds on from the finished pieces.
    #[tauri::command]
    pub fn gui_mini_stop() {
        if let Some(child) = RUN.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            let _ = child.kill();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[test]
    fn the_page_writes_a_command_line_the_generator_reads() {
        let r = Request {
            size: 500,
            height: "normal".into(),
            names: "both".into(),
            bbox: "-0.01,-0.02,0.01,0.02".into(),
            world_name: "--caves".into(),
            save_path: "/saves".into(),
            villages: true,
            estimate: true,
            ..Default::default()
        };
        let argv = std::iter::once("arnis".to_string()).chain(command_line(&r));
        let args = crate::args::Args::try_parse_from(argv).unwrap();
        assert!(args.villages.villages && args.interior && args.mini_world_args.mini_estimate);
        assert!(!args.caves, "a name is never a flag");

        for look in ["style-decay2", "post-apocalyptic", "normal", "--caves"] {
            let r = Request {
                size: 1000,
                look: look.into(),
                ..Default::default()
            };
            let argv = std::iter::once("arnis".to_string()).chain(command_line(&r));
            let args = crate::args::Args::try_parse_from(argv).unwrap();
            let want = Some(look).filter(|l| *l == "style-decay2" || *l == "post-apocalyptic");
            assert_eq!(crate::mini_world::look(&args), want);
            assert!(!args.caves);
        }
    }

    #[test]
    fn the_finished_button_starts_only_known_programs() {
        let home = tempfile::tempdir().unwrap();
        let saves = home.path().join(".minecraft/saves");
        let prism = home.path().join("prism/saves");
        std::fs::create_dir_all(&saves).unwrap();
        std::fs::create_dir_all(&prism).unwrap();
        let env = |_: &str| Some(home.path().to_path_buf());
        let all = |_: &Path| true;
        let none = |_: &Path| false;
        let plan = |os, bedrock, path: &Path, exists: &dyn Fn(&Path) -> bool, handler| {
            open_plan(os, bedrock, path, &env, exists, handler)
        };
        assert_eq!(
            plan("linux", false, &saves, &all, false),
            Ok(Open::Launcher("/usr/bin/minecraft-launcher".into(), vec![]))
        );
        assert_eq!(
            plan("linux", false, &saves, &none, false),
            Ok(Open::Folder(saves.clone()))
        );
        assert_eq!(
            plan("linux", false, &prism, &all, false),
            Ok(Open::Folder(prism.clone()))
        );

        let world = home.path().join("Arnis Mini - A & B.mcworld");
        std::fs::write(&world, "x").unwrap();
        assert_eq!(
            plan("windows", true, &world, &all, true),
            Ok(Open::Import(world.clone()))
        );
        let folder = Ok(Open::Folder(home.path().to_path_buf()));
        assert_eq!(plan("windows", true, &world, &all, false), folder);
        assert_eq!(plan("linux", true, &world, &all, true), folder);
        // Only a .mcworld that is there is ever handed to the system.
        let other = home.path().join("run.exe");
        std::fs::write(&other, "x").unwrap();
        assert!(plan("windows", true, &other, &all, true).is_err());
        assert!(plan("windows", true, &home.path().join("no.mcworld"), &all, true).is_err());
    }

    #[test]
    fn only_index_and_map_lists_are_fetched() {
        assert!(readable("latest.json") && readable("v2/100/map/places.json"));
        for bad in [
            "../latest.json",
            "v1/100/data/manifest.json",
            "v1/7/map/index.json",
            "vx/100/map/index.json",
        ] {
            assert!(!readable(bad), "{bad}");
        }
    }
}
