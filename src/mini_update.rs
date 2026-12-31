//! `--mini-update`: newer data for an existing Mini Earth world. A region file is built anew
//! only if every chunk in it has InhabitedTime 0 and LastUpdate 0, as the generator wrote it:
//! no player stayed near it and no game or server ever saved it. Anything else is kept as it
//! is. The files replaced move to `mini-backup/<old version>/`.
//!
//! What cannot be known: an outside editor that changes blocks and leaves both numbers at 0.

use super::{find, given, identity, make_whole, read_manifest, triple, world_dir, Data};
use crate::args::Args;
use crate::one_world::Manifest;
use crate::saved_chunks::{Saved, SavedRegion};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const REGION: i32 = 512;
/// Regions a side of one rebuild run, so it stays in memory.
const RUN: i32 = 4;
const PLAN: &str = "mini-update.json";

/// Block rectangle `[min_x, min_z, max_x, max_z]`, both ends inside.
type Rect = [i32; 4];

#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub(super) struct Step {
    pub(super) regions: Vec<(i32, i32)>,
    pub(super) boxes: Vec<Rect>,
}

#[derive(Serialize, Deserialize)]
struct Plan {
    from: String,
    to: String,
    /// Folder in mini-backup/, new for every update, so no older backup is taken for this one.
    backup: String,
    steps: Vec<Step>,
}

/// Whether no chunk of the region was ever saved by a game. An unreadable one counts as used.
pub(super) fn untouched(dir: &Path, rx: i32, rz: i32) -> bool {
    let region = match SavedRegion::open(dir, rx, rz) {
        Ok(Some(region)) => region,
        Ok(None) => return true,
        Err(_) => return false,
    };
    (0..32)
        .flat_map(|x| (0..32).map(move |z| (x, z)))
        .all(|(x, z)| match region.visits(x, z) {
            Saved::Absent => true,
            Saved::Chunk((inhabited, saved)) => inhabited == 0 && saved == 0,
            Saved::Bad => false,
        })
}

/// Untouched regions in squares of at most [`RUN`], each with the parts of the world's areas
/// that lie in it.
pub(super) fn steps(untouched: &[(i32, i32)], areas: &[Rect]) -> Vec<Step> {
    let free: BTreeSet<(i32, i32)> = untouched.iter().copied().collect();
    let mut left = free.clone();
    let mut out = Vec::new();
    while let Some(&(x0, z0)) = left.iter().next() {
        let w = (0..RUN)
            .take_while(|i| left.contains(&(x0 + i, z0)))
            .count() as i32;
        let h = (0..RUN)
            .take_while(|j| (0..w).all(|i| left.contains(&(x0 + i, z0 + j))))
            .count() as i32;
        let regions: Vec<(i32, i32)> = (0..w)
            .flat_map(|i| (0..h).map(move |j| (x0 + i, z0 + j)))
            .collect();
        for r in &regions {
            left.remove(r);
        }
        let square = [
            x0 * REGION,
            z0 * REGION,
            (x0 + w) * REGION - 1,
            (z0 + h) * REGION - 1,
        ];
        let mut boxes: Vec<Rect> = areas
            .iter()
            .filter_map(|a| {
                let b = [
                    a[0].max(square[0]),
                    a[1].max(square[1]),
                    a[2].min(square[2]),
                    a[3].min(square[3]),
                ];
                (b[0] <= b[2] && b[1] <= b[3]).then_some(b)
            })
            .collect();
        boxes.sort_unstable();
        boxes.dedup();
        let inside = |a: &Rect, b: &Rect| {
            a != b && a[0] >= b[0] && a[1] >= b[1] && a[2] <= b[2] && a[3] <= b[3]
        };
        let all = boxes.clone();
        boxes.retain(|a| !all.iter().any(|b| inside(a, b)));
        if !boxes.is_empty() {
            out.push(Step { regions, boxes });
        }
    }
    out
}

/// Moves a step's region, entity and POI files into the backup. A file already backed up is
/// the output of a run that broke off.
fn put_aside(world: &Path, backup: &Path, regions: &[(i32, i32)]) -> Result<(), String> {
    let over = crate::world_utils::WorldLayout::of(world).overworld_dir(world);
    for kind in ["region", "entities", "poi"] {
        std::fs::create_dir_all(backup.join(kind)).map_err(|e| e.to_string())?;
        for (x, z) in regions {
            let name = format!("r.{x}.{z}.mca");
            let (from, to) = (over.join(kind).join(&name), backup.join(kind).join(&name));
            if !from.is_file() {
                continue;
            }
            let moved = if to.exists() {
                std::fs::remove_file(&from)
            } else {
                std::fs::rename(&from, &to)
            };
            moved.map_err(|e| format!("{}: {e}", from.display()))?;
        }
    }
    Ok(())
}

fn write_plan(world: &Path, plan: &Plan) -> Result<(), String> {
    let text = serde_json::to_string(plan).map_err(|e| e.to_string())?;
    crate::world_utils::replace_file_atomically(&world.join(PLAN), text.as_bytes())
        .map_err(|e| e.to_string())
}

/// Worlds built before the rename are called "Mini Earth ...".
fn old_world(world: PathBuf, name: String) -> (PathBuf, String) {
    if !world.exists() && name.starts_with("Arnis Mini") {
        let old = name.replacen("Arnis Mini", "Mini Earth", 1);
        let found = world.with_file_name(&old);
        if found.is_dir() {
            return (found, old);
        }
    }
    (world, name)
}

pub fn run(args: &Args) -> Result<(), String> {
    if args.progress == Some(crate::args::ProgressFormat::Json) {
        crate::progress_json::enable();
    }
    let mini = &args.mini_world_args;
    let size = mini
        .mini_world
        .ok_or("--mini-update needs --mini-world SIZE.")?;
    let (world, name) = world_dir(args, size).ok_or("--mini-update needs --output-dir.")?;
    let (world, name) = old_world(world, name);
    let mut manifest =
        Manifest::load(&world)?.ok_or_else(|| format!("No world at {}.", world.display()))?;
    let dataset = manifest
        .dataset
        .clone()
        .ok_or("That world shows the real Earth.")?;
    if dataset["scale"].as_u64() != Some(u64::from(size)) {
        return Err(format!("That world is 1:{}.", dataset["scale"]));
    }
    let lock = crate::world_utils::SessionLock::acquire(&world)
        .map_err(|_| "Close the world in Minecraft first.".to_string())?;

    let over = crate::world_utils::WorldLayout::of(&world).overworld_dir(&world);
    let linear = std::fs::read_dir(over.join("region"))
        .into_iter()
        .flatten()
        .flatten()
        .any(|f| f.path().extension().is_some_and(|e| e == "b_linear"));
    if linear {
        return Err(
            "--mini-update cannot read b_linear region files yet. The world was left as it is."
                .to_string(),
        );
    }

    let plan_file = world.join(PLAN);
    let old: Option<Plan> = std::fs::read(&plan_file)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok());
    let from = old.as_ref().map_or_else(
        || dataset["version"].as_str().unwrap_or("v1").to_string(),
        |p| p.from.clone(),
    );
    let asked = old
        .as_ref()
        .map(|p| p.to.clone())
        .or_else(|| mini.mini_version.clone());
    let (data, url): (Data, Option<String>) = match &mini.mini_data {
        Some(dir) => (identity(dir.clone(), read_manifest(dir)?)?, None),
        None => find(&mini.mini_source, size, asked.as_deref())?,
    };
    if data.size != size || asked.is_some_and(|v| v != data.version) {
        return Err(format!(
            "The data found is 1:{} {}.",
            data.size, data.version
        ));
    }
    // Never back to older data.
    if old.is_none() && triple(&data.version) <= triple(&from) {
        println!("The world already has the newest data ({from}). Nothing to do.");
        return Ok(());
    }

    let mut kept = 0;
    let mut plan = match old {
        Some(plan) => plan,
        None => {
            let (dir, regions) = crate::saved_chunks::overworld_regions(&world)?;
            let areas: Vec<Rect> = manifest
                .areas
                .iter()
                .map(|a| [a.min_x, a.min_z, a.max_x, a.max_z])
                .collect();
            let (free, used): (Vec<_>, Vec<_>) = regions
                .into_iter()
                .partition(|&(x, z)| untouched(&dir, x, z));
            println!(
                "Data {from} to {}: {} region files untouched and built anew, {} opened by a game and kept as they are.",
                data.version,
                free.len(),
                used.len()
            );
            println!(
                "Kept land stays in the old data, so roads or shores may not meet at its edges."
            );
            kept = used.len();
            Plan {
                from: from.clone(),
                to: data.version.clone(),
                backup: (1..)
                    .map(|n| {
                        if n == 1 {
                            from.clone()
                        } else {
                            format!("{from}-{n}")
                        }
                    })
                    .find(|name| !world.join("mini-backup").join(name).exists())
                    .unwrap_or_default(),
                steps: steps(&free, &areas),
            }
        }
    };
    if mini.mini_estimate {
        let rebuild: usize = plan.steps.iter().map(|s| s.regions.len()).sum();
        crate::progress_json::record(
            "mini_update_plan",
            json!({"from": plan.from, "to": plan.to, "rebuild": rebuild, "keep": kept}),
        );
        return Ok(());
    }

    // All of the data is here and checked before the world is touched.
    make_whole(&data.dir, &data.manifest, url.as_deref())?;
    write_plan(&world, &plan)?;
    let mut newer = dataset.clone();
    newer["version"] = data.version.clone().into();
    if let Some(base) = newer["base"].as_str() {
        newer["base"] = base
            .replace(&format!("/{}/", plan.from), &format!("/{}/", plan.to))
            .into();
    }
    manifest.dataset = Some(newer);
    manifest.save(&world)?;
    let proj = manifest.projection();
    let backup = world.join("mini-backup").join(&plan.backup);
    drop(lock);

    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let total = plan.steps.len();
    while let Some(step) = plan.steps.pop() {
        // Someone may have played since the plan was made.
        let regions: Vec<(i32, i32)> = step
            .regions
            .iter()
            .copied()
            .filter(|&(x, z)| {
                !over.join("region").join(format!("r.{x}.{z}.mca")).is_file()
                    || untouched(&over.join("region"), x, z)
            })
            .collect();
        if regions.len() == step.regions.len() {
            put_aside(&world, &backup, &regions)?;
            for b in &step.boxes {
                // Half a block in, so the chunk snap does not reach the neighbours.
                let bbox = format!(
                    "{},{},{},{}",
                    proj.lat_for_z(f64::from(b[3]) + 0.5),
                    proj.lon_for_x(f64::from(b[0]) + 0.5),
                    proj.lat_for_z(f64::from(b[1]) + 0.5),
                    proj.lon_for_x(f64::from(b[2]) + 0.5),
                );
                let mut child = std::process::Command::new(&exe);
                child
                    .arg(format!("--mini-world={size}"))
                    .arg(format!("--mini-version={}", plan.to))
                    .arg(format!("--mini-source={}", mini.mini_source))
                    .arg(format!("--bbox={bbox}"))
                    .arg(format!("--world-name={name}"))
                    .args([
                        "--mini-whole",
                        "--mini-plain",
                        "--no-update-check",
                        "--output-dir",
                    ])
                    .arg(args.path.as_deref().unwrap_or(Path::new(".")));
                if let Some(dir) = &mini.mini_data {
                    child.arg("--mini-data").arg(dir);
                }
                let settings = world.join(crate::settings_file::WORLD_FILE);
                if settings.is_file() {
                    child.arg("--settings").arg(settings);
                }
                if given(&crate::settings_file::argv(), "--threads") {
                    if let Some(n) = args.threads {
                        child.arg(format!("--threads={n}"));
                    }
                }
                let ok = child.status().map_err(|e| e.to_string())?.success();
                if !ok {
                    return Err(format!(
                        "A rebuild run failed. The old files are in {}. Run the same command again to go on.",
                        backup.display()
                    ));
                }
            }
        }
        write_plan(&world, &plan)?;
        println!(
            "Update: {} of {total} parts done.",
            total - plan.steps.len()
        );
    }
    std::fs::remove_file(&plan_file).map_err(|e| e.to_string())?;
    println!(
        "The world now has data {}. Old region files: {}",
        plan.to,
        backup.display()
    );
    Ok(())
}

#[cfg(test)]
mod rename_tests {
    use super::old_world;

    #[test]
    fn an_update_finds_a_world_under_its_old_name() {
        let saves = tempfile::tempdir().unwrap();
        let new = saves.path().join("Arnis Mini - Deva");
        let ask = || old_world(new.clone(), "Arnis Mini - Deva".into()).1;
        assert_eq!(ask(), "Arnis Mini - Deva");
        std::fs::create_dir(saves.path().join("Mini Earth - Deva")).unwrap();
        assert_eq!(ask(), "Mini Earth - Deva");
        std::fs::create_dir(&new).unwrap();
        assert_eq!(ask(), "Arnis Mini - Deva");
    }
}
