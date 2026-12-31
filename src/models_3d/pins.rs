//! Pinned copies of the upstream models: what `assets/model_pins.json` names by checksum, kept
//! once in the folder `ARNIS_MODEL_PINS`. With that folder set, Wikidata
//! models are read from it alone: no download, and no list that changes between two pieces of a
//! world. Without it they behave as upstream.

use crate::models_3d::download::sha256_hex;
use once_cell::sync::Lazy;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub const DIR_ENV: &str = "ARNIS_MODEL_PINS";
const MANIFEST: &str = include_str!("../../assets/model_pins.json");

#[derive(Debug, Deserialize)]
struct File {
    sha256: String,
    bytes: u64,
}

#[derive(Debug, Default, Deserialize)]
pub(crate) struct Manifest {
    /// By file URL.
    wikidata: HashMap<String, File>,
}

static PINNED: Lazy<Manifest> =
    Lazy::new(|| serde_json::from_str(MANIFEST).expect("model_pins.json malformed"));

/// The folder of this run, `None` without pins.
pub(crate) fn dir() -> Option<&'static Path> {
    static DIR: Lazy<Option<PathBuf>> = Lazy::new(|| {
        std::env::var_os(DIR_ENV)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    });
    DIR.as_deref()
}

/// The file of this checksum in `dir`, if it is there and whole.
fn read(dir: &Path, sha256: &str, bytes: u64) -> Option<Vec<u8>> {
    let data = std::fs::read(dir.join("files").join(sha256)).ok()?;
    (data.len() as u64 == bytes && sha256_hex(&data) == sha256).then_some(data)
}

impl Manifest {
    fn stl(&self, dir: &Path, url: &str) -> Option<Vec<u8>> {
        let f = self.wikidata.get(url)?;
        read(dir, &f.sha256, f.bytes)
    }
}

pub(crate) fn stl(dir: &Path, url: &str) -> Option<Vec<u8>> {
    PINNED.stl(dir, url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pinned_file_is_read_only_whole_and_as_listed() {
        let tmp = tempfile::tempdir().unwrap();
        let content: &[u8] = b"solid model";
        std::fs::create_dir_all(tmp.path().join("files")).unwrap();
        let sha = sha256_hex(content);
        let file = tmp.path().join("files").join(&sha);
        std::fs::write(&file, content).unwrap();
        let manifest: Manifest = serde_json::from_value(serde_json::json!({
            "wikidata": {"u": {"sha256": sha, "bytes": content.len()}},
        }))
        .unwrap();
        assert_eq!(manifest.stl(tmp.path(), "u").as_deref(), Some(content));
        assert!(
            manifest.stl(tmp.path(), "v").is_none(),
            "not in the manifest"
        );
        std::fs::write(&file, b"solid other").unwrap();
        assert!(manifest.stl(tmp.path(), "u").is_none(), "changed");
        std::fs::remove_file(&file).unwrap();
        assert!(manifest.stl(tmp.path(), "u").is_none(), "missing");
    }

    #[test]
    fn the_manifest_reads() {
        assert!(!PINNED.wikidata.is_empty());
    }
}
