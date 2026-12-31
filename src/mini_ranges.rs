//! Mini Earth over HTTP: every byte range read from the data set is kept on disk, so an area is
//! loaded once. A published version folder never changes; a file that does is refused.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub const NO_INTERNET: &str = "No internet connection: the Mini Earth map could not be loaded. Check the connection and try again.";

const CACHE_LIMIT: u64 = 1_000_000_000;

static PINNED: OnceLock<String> = OnceLock::new();

/// Keeps and checks the ranges read below the data set at `url` from now on.
pub fn pin(url: &str) {
    let _ = PINNED.set(url.trim_end_matches('/').to_string());
}

pub fn root() -> Option<PathBuf> {
    crate::mini_world::cache_root()
        .ok()
        .map(|d| d.join("range"))
}

/// Where one range of one file of the pinned data set is kept.
pub struct Slot {
    dir: PathBuf,
    file: PathBuf,
}

/// `None` for every address outside the pinned data set.
pub fn slot(url: &str, offset: u64, length: u64) -> Option<Slot> {
    use sha2::{Digest, Sha256};
    let pinned = PINNED.get()?;
    let name = url.strip_prefix(pinned.as_str())?.strip_prefix('/')?;
    let set = format!("{:x}", Sha256::digest(pinned.as_bytes()));
    let dir = root()?.join(&set[..16]).join(name.replace('/', "_"));
    let file = dir.join(format!("{offset}-{length}"));
    Some(Slot { dir, file })
}

impl Slot {
    pub fn read(&self) -> Option<Vec<u8>> {
        std::fs::read(&self.file).ok()
    }

    pub fn holds(&self) -> bool {
        self.file.is_file()
    }

    /// Stores a piece the server sent, unless the file it is from is no longer the one the
    /// first answer came from (another size or ETag).
    pub fn store(&self, total: &str, etag: &str, body: &[u8]) {
        if let Err(message) = check(&self.dir, &format!("{total} {etag}")) {
            stop(&message);
        }
        crate::elevation::cache::write_atomic(&self.file, body);
    }
}

fn check(dir: &Path, stamp: &str) -> Result<(), String> {
    let at = dir.join("stamp");
    match std::fs::read_to_string(&at) {
        Ok(first) if first == stamp => Ok(()),
        Ok(_) => Err("The Mini Earth data on the server changed while it was in use. Clear the cache and start again.".to_string()),
        Err(_) => {
            crate::elevation::cache::write_atomic(&at, stamp.as_bytes());
            Ok(())
        }
    }
}

/// Ends the run: a world built without a piece of its map would be broken.
pub fn stop(message: &str) -> ! {
    eprintln!("Error: {message}");
    crate::progress_json::error(message);
    std::process::exit(1);
}

/// Drops the oldest pieces once the cache is over its limit.
pub fn trim() {
    if let Some(root) = root() {
        trim_to(&root, CACHE_LIMIT);
    }
}

fn trim_to(root: &Path, limit: u64) {
    fn walk(dir: &Path, out: &mut Vec<(std::time::SystemTime, u64, PathBuf)>) {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            match entry.metadata() {
                Ok(m) if m.is_dir() => walk(&entry.path(), out),
                Ok(m) if entry.file_name() != "stamp" => out.push((
                    m.modified().unwrap_or(std::time::UNIX_EPOCH),
                    m.len(),
                    entry.path(),
                )),
                _ => {}
            }
        }
    }
    let mut files = Vec::new();
    walk(root, &mut files);
    let mut total: u64 = files.iter().map(|f| f.1).sum();
    files.sort();
    for (_, len, path) in files {
        if total <= limit {
            break;
        }
        if std::fs::remove_file(path).is_ok() {
            total -= len;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_that_changes_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        assert!(check(dir.path(), "100 \"a\"").is_ok());
        assert!(check(dir.path(), "100 \"a\"").is_ok());
        assert!(check(dir.path(), "101 \"a\"").is_err());
        assert!(check(dir.path(), "100 \"b\"").is_err());
    }

    #[test]
    fn the_cache_keeps_to_its_limit_and_its_stamps() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["stamp", "0-10", "10-10"] {
            std::fs::write(dir.path().join(name), [0u8; 10]).unwrap();
        }
        trim_to(dir.path(), 10);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
        assert!(dir.path().join("stamp").exists());
    }
}
