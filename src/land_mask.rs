//! Land/water mask of a One World, one small JSON file per 512x512 region in
//! `arnis_land_regions/r.<rx>.<rz>.json` next to the world.
//!
//! A region whose generated chunks hold no land (every column topped by water) is not
//! written as a region file at all; its mask file is the only trace of it.
//!
//! ```json
//! { "version": 1, "rx": 3, "rz": -2, "kind": "mixed", "file": true,
//!   "known": ["ffffffff", ... 32 rows], "land": ["0000ff00", ... 32 rows] }
//! ```
//! Row `cz` (0..32, chunk z inside the region) holds one hex u32; bit `cx` is chunk x.
//! `known` = chunks Arnis generated, `land` = of those, the ones with land (terrain, a
//! building, pier, bridge: any column not topped by water). `kind`: `water` no known chunk
//! has land, `land` every known chunk has, else `mixed`. `file` tells whether the `.mca` exists.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const DIR: &str = "arnis_land_regions";

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct RegionMask {
    pub known: [u32; 32],
    pub land: [u32; 32],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Water,
    Mixed,
    Land,
}

impl RegionMask {
    pub fn set(&mut self, cx: usize, cz: usize, land: bool) {
        self.known[cz] |= 1 << cx;
        if land {
            self.land[cz] |= 1 << cx;
        } else {
            self.land[cz] &= !(1 << cx);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.known.iter().all(|&r| r == 0)
    }

    pub fn kind(&self) -> Kind {
        if self.land.iter().all(|&r| r == 0) {
            Kind::Water
        } else if self.land == self.known {
            Kind::Land
        } else {
            Kind::Mixed
        }
    }

    /// `newer`'s known chunks replace this mask's; the others stay.
    pub fn merge(&mut self, newer: &RegionMask) {
        for z in 0..32 {
            self.land[z] = (self.land[z] & !newer.known[z]) | newer.land[z];
            self.known[z] |= newer.known[z];
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Record {
    version: u32,
    rx: i32,
    rz: i32,
    kind: String,
    file: bool,
    known: Vec<String>,
    land: Vec<String>,
}

fn rows(v: &[u32; 32]) -> Vec<String> {
    v.iter().map(|r| format!("{r:08x}")).collect()
}

fn unrows(v: &[String]) -> Option<[u32; 32]> {
    let mut out = [0u32; 32];
    if v.len() != 32 {
        return None;
    }
    for (o, s) in out.iter_mut().zip(v) {
        *o = u32::from_str_radix(s, 16).ok()?;
    }
    Some(out)
}

pub fn path_for(world_dir: &Path, rx: i32, rz: i32) -> PathBuf {
    world_dir.join(DIR).join(format!("r.{rx}.{rz}.json"))
}

pub fn load(world_dir: &Path, rx: i32, rz: i32) -> Option<RegionMask> {
    let text = std::fs::read_to_string(path_for(world_dir, rx, rz)).ok()?;
    let r: Record = serde_json::from_str(&text).ok()?;
    Some(RegionMask {
        known: unrows(&r.known)?,
        land: unrows(&r.land)?,
    })
}

/// Merges `update` into region `(rx, rz)`'s mask file. `file`: whether the region file exists.
/// ponytail: read-modify-write without a lock; two processes on one region can lose an update.
pub fn record(
    world_dir: &Path,
    rx: i32,
    rz: i32,
    update: &RegionMask,
    file: bool,
) -> Result<(), String> {
    if update.is_empty() {
        return Ok(());
    }
    let mut mask = load(world_dir, rx, rz).unwrap_or_default();
    mask.merge(update);
    let rec = Record {
        version: 1,
        rx,
        rz,
        kind: match mask.kind() {
            Kind::Water => "water",
            Kind::Mixed => "mixed",
            Kind::Land => "land",
        }
        .to_string(),
        file,
        known: rows(&mask.known),
        land: rows(&mask.land),
    };
    std::fs::create_dir_all(world_dir.join(DIR)).map_err(|e| e.to_string())?;
    let text = serde_json::to_string(&rec).map_err(|e| e.to_string())?;
    crate::world_utils::replace_file_atomically(&path_for(world_dir, rx, rz), text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block_definitions::*;
    use crate::world_editor::common::ChunkToModify;

    #[test]
    fn kinds_and_merge() {
        let mut m = RegionMask::default();
        m.set(0, 0, false);
        m.set(1, 0, false);
        assert_eq!(m.kind(), Kind::Water);
        m.set(1, 0, true);
        assert_eq!(m.kind(), Kind::Mixed);
        m.set(0, 0, true);
        assert_eq!(m.kind(), Kind::Land);
        // A rerun that finds chunk (1,0) water again replaces it and keeps (0,0).
        let mut newer = RegionMask::default();
        newer.set(1, 0, false);
        m.merge(&newer);
        assert_eq!((m.known[0], m.land[0]), (3, 1));
        assert_eq!(m.kind(), Kind::Mixed);
    }

    #[test]
    fn chunk_land_classification() {
        let water_chunk = || {
            let mut c = ChunkToModify::default();
            for x in 0..16 {
                for z in 0..16 {
                    c.set_block(x, 60, z, STONE);
                    c.set_block(x, 63, z, WATER);
                    c.set_block(x, 64, z, WATER);
                }
            }
            c
        };
        assert!(!ChunkToModify::default().has_land());
        assert!(!water_chunk().has_land());
        // A pier plank over the water is land.
        let mut c = water_chunk();
        c.set_block(5, 66, 5, OAK_PLANKS);
        assert!(c.has_land());
        // Kelp at the surface is still water.
        let mut c = water_chunk();
        c.set_block(5, 65, 5, KELP);
        assert!(!c.has_land());
        let mut c = water_chunk();
        c.set_block(5, 64, 5, crate::block_definitions::BUBBLE_COLUMN);
        assert!(!c.has_land());
        // Dry ground in one column.
        let mut c = water_chunk();
        c.set_block(2, 64, 2, GRASS_BLOCK);
        c.set_block(2, 65, 2, AIR);
        assert!(c.has_land());
    }

    #[test]
    fn record_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let mut a = RegionMask::default();
        a.set(3, 4, true);
        a.set(0, 0, false);
        record(dir.path(), -1, 2, &a, true).unwrap();
        assert_eq!(load(dir.path(), -1, 2), Some(a));
    }
}
