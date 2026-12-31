//! A Paper or Leaf server Arnis started and lost, as when Arnis was killed. It is known by a
//! record beside the world (process id, the process's start time, the world), so no server
//! Arnis did not start is ever touched. It is asked to stop through its plugin, which saves
//! the world on every system; it is never killed.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const RECORD: &str = "server.json";
/// The plugin stops its server when this file appears.
pub const STOP: &str = "stop";

#[derive(Serialize, Deserialize)]
struct Record {
    pid: u32,
    started: u64,
    world: PathBuf,
    server: String,
    /// The Arnis that runs it.
    owner: u32,
    owner_started: u64,
}

pub struct Leftover {
    pub pid: u32,
    pub server: String,
    started: u64,
}

/// When the process began, while it is alive.
fn started(pid: u32) -> Option<u64> {
    let pid = sysinfo::Pid::from_u32(pid);
    let mut sys = sysinfo::System::new().ok()?;
    sys.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[pid]), true);
    let p = sys.process(pid)?;
    (p.status() != sysinfo::ProcessStatus::Zombie).then(|| p.start_time())
}

fn path(world_dir: &Path) -> PathBuf {
    world_dir.join(super::host::HANDOVER).join(RECORD)
}

fn same_world(a: &Path, b: &Path) -> bool {
    let full = |p: &Path| fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    full(a) == full(b)
}

/// Notes the server Arnis just started on this world.
pub fn record(world_dir: &Path, pid: u32, server: &str) -> Result<(), String> {
    let me = std::process::id();
    let record = Record {
        pid,
        started: started(pid).ok_or("The server ended at once.")?,
        world: world_dir.to_path_buf(),
        server: server.to_string(),
        owner: me,
        owner_started: started(me).unwrap_or(0),
    };
    let text = serde_json::to_vec(&record).map_err(|e| e.to_string())?;
    crate::world_utils::replace_file_atomically(&path(world_dir), &text)
}

pub fn forget(world_dir: &Path) {
    let _ = fs::remove_file(path(world_dir));
}

/// The server a lost Arnis left running on this world, if there is one.
pub fn find(world_dir: &Path) -> Option<Leftover> {
    let text = fs::read_to_string(path(world_dir)).ok()?;
    let r: Record = serde_json::from_str(&text).ok()?;
    // A copied world folder carries the record of the original.
    if !same_world(&r.world, world_dir) {
        return None;
    }
    if started(r.pid) != Some(r.started) {
        forget(world_dir);
        return None;
    }
    // While its Arnis runs, it is that Arnis's to stop.
    if r.owner != std::process::id() && started(r.owner) == Some(r.owner_started) {
        return None;
    }
    Some(Leftover {
        pid: r.pid,
        server: r.server,
        started: r.started,
    })
}

/// Asks the server to save and stop, and waits until it has.
pub fn stop(world_dir: &Path, left: &Leftover, patience: Duration) -> Result<(), String> {
    let ask = world_dir.join(super::host::HANDOVER).join(STOP);
    fs::write(&ask, "").map_err(|e| format!("{}: {e}", ask.display()))?;
    let began = Instant::now();
    while started(left.pid) == Some(left.started) {
        if began.elapsed() > patience {
            let _ = fs::remove_file(&ask);
            return Err(format!(
                "The server (process {}) did not stop when asked. Close it yourself, then start again.",
                left.pid
            ));
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    let _ = fs::remove_file(&ask);
    forget(world_dir);
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::process::Command;

    /// A stand-in for the server: it ends when the stop file appears.
    fn stand_in(world: &Path, seconds: u32) -> std::process::Child {
        Command::new("sh")
            .arg("-c")
            .arg(format!(
                "i=0; while [ ! -e \"$1\" ] && [ $i -lt {} ]; do sleep 0.1; i=$((i+1)); done",
                seconds * 10
            ))
            .arg("stand-in")
            .arg(world.join(super::super::host::HANDOVER).join(STOP))
            .spawn()
            .unwrap()
    }

    fn world() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join(super::super::host::HANDOVER)).unwrap();
        dir
    }

    /// The record as an Arnis that is gone would have left it.
    fn orphan(world: &Path) {
        let text = fs::read_to_string(path(world)).unwrap();
        let mut r: Record = serde_json::from_str(&text).unwrap();
        r.owner_started += 1;
        r.owner = u32::MAX - 1;
        fs::write(path(world), serde_json::to_vec(&r).unwrap()).unwrap();
    }

    #[test]
    fn a_lost_server_is_found_and_stops_when_asked() {
        let dir = world();
        let mut child = stand_in(dir.path(), 60);
        record(dir.path(), child.id(), "paper").unwrap();
        // Its Arnis, this process, still runs: not another Arnis's business.
        assert!(find(dir.path()).is_some());
        orphan(dir.path());
        let left = find(dir.path()).unwrap();
        assert_eq!((left.pid, left.server.as_str()), (child.id(), "paper"));
        stop(dir.path(), &left, Duration::from_secs(20)).unwrap();
        assert!(child.wait().unwrap().success());
        assert!(find(dir.path()).is_none() && !path(dir.path()).exists());
    }

    #[test]
    fn a_process_arnis_did_not_start_is_left_alone() {
        let dir = world();
        let mut child = stand_in(dir.path(), 3);
        record(dir.path(), child.id(), "leaf").unwrap();
        orphan(dir.path());
        // The number now belongs to a process with another start time.
        let text = fs::read_to_string(path(dir.path())).unwrap();
        let mut r: Record = serde_json::from_str(&text).unwrap();
        r.started -= 100;
        fs::write(path(dir.path()), serde_json::to_vec(&r).unwrap()).unwrap();
        assert!(find(dir.path()).is_none());
        assert!(child.try_wait().unwrap().is_none(), "it was not touched");
        let _ = child.kill();
        let _ = child.wait();
    }

    #[test]
    fn a_copied_world_does_not_claim_the_originals_server() {
        let (dir, copy) = (world(), world());
        let mut child = stand_in(dir.path(), 3);
        record(dir.path(), child.id(), "leaf").unwrap();
        orphan(dir.path());
        fs::copy(path(dir.path()), path(copy.path())).unwrap();
        assert!(find(copy.path()).is_none());
        let _ = child.kill();
        let _ = child.wait();
    }
}
