//! The window's Arnis Infinite (`gui/js/infinite-mode.js`). Like the Mini Earth's page it runs
//! this same executable, so the window and the command line build the same world: one run per
//! 512 x 512 region, so Stop ends the only process there is and finished regions stay.

use serde::Deserialize;

const REGION: i32 = 512;
/// A window's run is bounded; the command line has no limit of its own.
const MOST_REGIONS: i64 = 4096;

/// What the page asks for.
#[cfg_attr(not(any(feature = "gui", test)), allow(dead_code))]
#[derive(Deserialize, Default, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct Request {
    /// A number; the page turns other text into one.
    pub seed: String,
    /// `x0, z0, x1, z1` in blocks, both ends included.
    pub area: [i32; 4],
    pub anomalies: String,
    pub sky: String,
    pub bedrock: bool,
    pub save_path: String,
    /// The start point, `x, z` in blocks.
    pub spawn: Option<[i32; 2]>,
}

/// The regions the area touches, from the one with block 0, 0 outwards.
#[cfg_attr(not(any(feature = "gui", test)), allow(dead_code))]
fn regions([x0, z0, x1, z1]: [i32; 4]) -> Result<Vec<(i32, i32)>, String> {
    let span = |a: i32, b: i32| a.div_euclid(REGION)..=b.div_euclid(REGION);
    let (xs, zs) = (span(x0, x1), span(z0, z1));
    let count = i64::from(xs.end() - xs.start() + 1) * i64::from(zs.end() - zs.start() + 1);
    if x1 < x0 || z1 < z0 {
        return Err("The area is empty.".to_string());
    }
    if count > MOST_REGIONS {
        return Err(format!(
            "That is {count} regions; choose at most {MOST_REGIONS} at a time and add the rest after."
        ));
    }
    let mut all: Vec<(i32, i32)> = zs
        .flat_map(|rz| xs.clone().map(move |rx| (rx, rz)))
        .collect();
    all.sort_by_key(|&(x, z)| {
        (
            i64::from(2 * x + 1).pow(2) + i64::from(2 * z + 1).pow(2),
            z,
            x,
        )
    });
    Ok(all)
}

/// The command line that builds one region for `r`.
#[cfg_attr(not(any(feature = "gui", test)), allow(dead_code))]
pub fn command_line(r: &Request, (rx, rz): (i32, i32)) -> Result<Vec<String>, String> {
    let seed: u64 = r.seed.parse().map_err(|_| "The seed is not a number.")?;
    let (x, z) = (rx * REGION, rz * REGION);
    let mut out = vec![
        "--infinite-city".to_string(),
        format!("--seed={seed}"),
        format!("--city-area={x},{z},{},{}", x + REGION - 1, z + REGION - 1),
        "--progress=json".to_string(),
        "--no-update-check".to_string(),
    ];
    for (flag, value) in [
        ("--anomalies", &r.anomalies),
        ("--sky", &r.sky),
        ("--output-dir", &r.save_path),
    ] {
        if !value.is_empty() {
            out.push(format!("{flag}={value}"));
        }
    }
    if let Some([sx, sz]) = r.spawn {
        out.push(format!("--city-spawn={sx},{sz}"));
    }
    if r.bedrock {
        out.push("--bedrock".to_string());
    }
    Ok(out)
}

#[cfg(feature = "gui")]
pub mod commands {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::process::{Child, Command, Stdio};
    use std::sync::Mutex;
    use tauri::Emitter;

    #[derive(Default)]
    struct Job {
        busy: bool,
        stopped: bool,
        child: Option<Child>,
    }
    static JOB: Mutex<Job> = Mutex::new(Job {
        busy: false,
        stopped: false,
        child: None,
    });
    fn job() -> std::sync::MutexGuard<'static, Job> {
        JOB.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Whether the save folder already holds the world of this seed: then an area is added.
    #[tauri::command]
    /// The folder a run of this seed writes, and whether that world is there already.
    pub fn gui_infinite_exists(save_path: String, seed: String) -> (String, bool) {
        let saves = std::path::Path::new(&save_path);
        let name = crate::infinite_city::world_folder(saves, seed.parse().unwrap_or(0));
        let exists = saves.join(&name).join("level.dat").is_file();
        (name, exists)
    }

    /// Builds the area region by region, reporting lines as `infinite-line` and the end as
    /// `infinite-exit`.
    #[tauri::command]
    pub fn gui_infinite_run(
        app: tauri::AppHandle,
        request: Request,
        id: u32,
    ) -> Result<(), String> {
        let exe = crate::phone::engine_exe()?;
        let all = regions(request.area)?;
        let lines: Vec<Vec<String>> = all
            .iter()
            .map(|&r| command_line(&request, r))
            .collect::<Result<_, _>>()?;
        {
            let mut j = job();
            if j.busy {
                return Err("An Arnis Infinite world is already being built.".to_string());
            }
            *j = Job {
                busy: true,
                ..Job::default()
            };
        }
        std::thread::spawn(move || {
            let mut ok = true;
            for (n, (args, (rx, rz))) in lines.iter().zip(&all).enumerate() {
                let say = |line: String| {
                    let _ = app.emit("infinite-line", (id, line));
                };
                say(format!(
                    "Arnis Infinite: region {rx},{rz} ({} of {})",
                    n + 1,
                    all.len()
                ));
                ok = one(&exe, args, &app, id).unwrap_or_else(|e| {
                    say(format!("Error: {e}"));
                    false
                });
                if !ok {
                    break;
                }
            }
            job().busy = false;
            let _ = app.emit("infinite-exit", (id, ok));
        });
        Ok(())
    }

    fn one(
        exe: &std::path::Path,
        args: &[String],
        app: &tauri::AppHandle,
        id: u32,
    ) -> Result<bool, String> {
        let (out, err) = {
            // Spawned under the lock, so a Stop is either seen here or finds the child.
            let mut j = job();
            if j.stopped {
                return Ok(false);
            }
            let mut child = Command::new(exe)
                .args(args)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(|e| e.to_string())?;
            let pipes = (child.stdout.take(), child.stderr.take());
            j.child = Some(child);
            pipes
        };
        let errors = err.map(|err| {
            let app = app.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(err).lines().map_while(Result::ok) {
                    let _ = app.emit("infinite-line", (id, line));
                }
            })
        });
        for line in out
            .into_iter()
            .flat_map(|o| BufReader::new(o).lines().map_while(Result::ok))
        {
            let _ = app.emit("infinite-line", (id, line));
        }
        if let Some(e) = errors {
            let _ = e.join();
        }
        let child = job().child.take();
        Ok(child
            .and_then(|mut c| c.wait().ok())
            .is_some_and(|s| s.success()))
    }

    #[tauri::command]
    pub fn gui_infinite_stop() {
        let mut j = job();
        j.stopped = true;
        if let Some(c) = &mut j.child {
            let _ = c.kill();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_request_becomes_one_command_line_per_region() {
        let r: Request = serde_json::from_str(
            r#"{"seed":"7","area":[-100,0,600,500],"anomalies":"low","sky":"fog","bedrock":false,"savePath":"/s","spawn":[10,-20]}"#,
        )
        .unwrap();
        let all = regions(r.area).unwrap();
        assert_eq!(all, [(-1, 0), (0, 0), (1, 0)]);
        assert_eq!(
            command_line(&r, all[0]).unwrap(),
            [
                "--infinite-city",
                "--seed=7",
                "--city-area=-512,0,-1,511",
                "--progress=json",
                "--no-update-check",
                "--anomalies=low",
                "--sky=fog",
                "--output-dir=/s",
                "--city-spawn=10,-20",
            ]
        );
        assert!(regions([0, 0, 1_000_000, 1_000_000]).is_err());
    }

    /// Prints the command lines for the request in `INFINITE_REQUEST`, to run them by hand.
    #[test]
    #[ignore = "a tool, not a check"]
    fn print_command_lines() {
        let r: Request = serde_json::from_str(&std::env::var("INFINITE_REQUEST").unwrap()).unwrap();
        for region in regions(r.area).unwrap() {
            println!("CMD {}", command_line(&r, region).unwrap().join("\t"));
        }
    }
}
