//! Kinds of trees for `--tree-mix`: which kind each model is, and the mix asked for.
//! `assets/tree-packs/kinds.tsv` lists the bundled models, so a mix loads only those it
//! needs. Write it again with `ARNIS_WRITE_KINDS=1 cargo test kinds_table`.

use std::str::FromStr;

use crate::block_definitions::*;
use crate::trees::schematic::Schematic;

/// The names a mix takes. `local` is what grows there.
pub const KINDS: [&str; 12] = [
    "local", "oak", "birch", "spruce", "jungle", "acacia", "darkoak", "mangrove", "cherry",
    "paleoak", "azalea", "palm",
];
pub const LOCAL: usize = 0;
pub const PALM: usize = 11;

/// The bundled table: path, kind and height of every model with leaves.
pub const TABLE: &str = include_str!("../../assets/tree-packs/kinds.tsv");

/// Path and kind of every bundled model.
pub fn table() -> impl Iterator<Item = (&'static str, usize)> {
    TABLE.lines().filter_map(|line| {
        let mut fields = line.split('\t');
        let path = fields.next()?;
        let kind = fields.next()?;
        Some((path, KINDS.iter().position(|&k| k == kind)?))
    })
}

/// The kind of a model with no table entry (a user's own), by its main leaf block.
pub fn kind_of(schem: &Schematic) -> usize {
    let leaves = [
        OAK_LEAVES,
        BIRCH_LEAVES,
        SPRUCE_LEAVES,
        JUNGLE_LEAVES,
        ACACIA_LEAVES,
        DARK_OAK_LEAVES,
        MANGROVE_LEAVES,
        CHERRY_LEAVES,
        AZALEA_LEAVES,
    ];
    let kinds = [1, 2, 3, 4, 5, 6, 7, 8, 10];
    let count = |leaf: Block| schem.voxels.iter().filter(|v| v.3 == leaf).count();
    (0..leaves.len())
        .max_by_key(|&i| (count(leaves[i]), std::cmp::Reverse(i)))
        .map_or(1, |i| kinds[i])
}

/// The species a model file belongs to: its name without the running number.
pub fn species_of(path: &str) -> &str {
    let stem = path.rsplit('/').next().unwrap_or(path);
    let stem = stem.strip_suffix(".schem").unwrap_or(stem);
    stem.trim_end_matches(|c: char| c.is_ascii_digit())
}

/// The genus and species of a model file, without what tells its variants apart.
pub fn two_names(path: &str) -> &str {
    let name = species_of(path).split(" (").next().unwrap_or(path);
    name.match_indices('_')
        .nth(1)
        .map_or(name, |(i, _)| &name[..i])
}

/// Shares of kinds, weights that need not add up to 100, and what a kind asks on its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TreeMix {
    pub share: [u32; KINDS.len()],
    /// Height in percent, on top of `--tree-height`.
    pub height: [u16; KINDS.len()],
    /// Share of big trees in percent; it replaces `--big-trees` for the kind.
    pub big: [Option<u8>; KINDS.len()],
}

impl TreeMix {
    /// Only what grows there, which is what no mix means.
    pub fn is_local(&self) -> bool {
        self.share[1..].iter().all(|&w| w == 0)
    }

    /// The kind `roll` (0..1) lands on.
    pub fn pick(&self, roll: f64) -> usize {
        let total: u32 = self.share.iter().sum();
        let mut left = (roll * f64::from(total)) as u32;
        for (kind, &w) in self.share.iter().enumerate() {
            if left < w {
                return kind;
            }
            left -= w;
        }
        LOCAL
    }
}

impl FromStr for TreeMix {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, String> {
        let mut mix = TreeMix {
            share: [0; KINDS.len()],
            height: [100; KINDS.len()],
            big: [None; KINDS.len()],
        };
        for part in text.split(',').filter(|p| !p.trim().is_empty()) {
            let (name, value) = part
                .split_once('=')
                .ok_or_else(|| format!("expected name=share, got '{part}'"))?;
            let name = name.trim().to_ascii_lowercase();
            let kind = KINDS
                .iter()
                .position(|&k| k == name)
                .ok_or_else(|| format!("unknown kind '{name}'; one of {}", KINDS.join(", ")))?;
            let mut fields = value.split(':').map(str::trim);
            let number = |field: &str, min: u32, max: u32, what: &str| {
                field
                    .parse()
                    .ok()
                    .filter(|n| (min..=max).contains(n))
                    .ok_or_else(|| {
                        format!("the {what} of {name} is a whole number from {min} to {max}")
                    })
            };
            mix.share[kind] = number(fields.next().unwrap_or(""), 0, 1000, "share")?;
            mix.height[kind] = match fields.next().filter(|f| !f.is_empty()) {
                Some(f) => number(f, 50, 200, "height")? as u16,
                None => 100,
            };
            mix.big[kind] = match fields.next().filter(|f| !f.is_empty()) {
                Some(f) => Some(number(f, 0, 50, "share of big trees")? as u8),
                None => None,
            };
            if fields.next().is_some() {
                return Err(format!("{name} takes share:height:big at most"));
            }
        }
        if mix.share.iter().all(|&w| w == 0) {
            return Err("give at least one kind a share above 0".to_string());
        }
        Ok(mix)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trees::schematic::{decode_varints, load_schem};
    use fastnbt::Value;
    use std::collections::HashMap;
    use std::io::Read;
    use std::path::Path;

    /// The leaf block a model has most of, from its own palette, which tells pale oak
    /// apart where the blocks written do not.
    fn main_leaf(gz: &[u8]) -> Option<String> {
        let mut raw = Vec::new();
        flate2::read::GzDecoder::new(gz)
            .read_to_end(&mut raw)
            .ok()?;
        let Value::Compound(root) = fastnbt::from_bytes(&raw).ok()? else {
            return None;
        };
        let scm = match root.get("Schematic") {
            Some(Value::Compound(c)) => c,
            _ => &root,
        };
        let (palette, data) = match scm.get("Blocks") {
            Some(Value::Compound(b)) => (b.get("Palette"), b.get("Data")),
            _ => (scm.get("Palette"), scm.get("BlockData")),
        };
        let (Some(Value::Compound(palette)), Some(Value::ByteArray(data))) = (palette, data) else {
            return None;
        };
        let bytes: Vec<u8> = data.iter().map(|&b| b as u8).collect();
        let mut used: HashMap<i32, usize> = HashMap::new();
        for i in decode_varints(&bytes) {
            *used.entry(i).or_default() += 1;
        }
        let mut leaves: HashMap<String, usize> = HashMap::new();
        for (name, v) in palette {
            let name = name.split('[').next().unwrap_or(name);
            let name = name.trim_start_matches("minecraft:");
            let Some(leaf) = name.strip_suffix("_leaves") else {
                continue;
            };
            if let Value::Int(i) = v {
                let leaf = leaf.strip_prefix("flowering_").unwrap_or(leaf);
                *leaves.entry(leaf.to_string()).or_default() += used.get(i).copied().unwrap_or(0);
            }
        }
        leaves
            .into_iter()
            .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0)))
            .map(|(leaf, _)| leaf)
    }

    fn files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                files(&path, out);
            } else if path.extension().is_some_and(|e| e == "schem") {
                out.push(path);
            }
        }
    }

    #[test]
    fn kinds_table_is_current() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/tree-packs");
        let mut found = Vec::new();
        files(&root, &mut found);
        let mut lines = Vec::new();
        for path in found {
            let gz = std::fs::read(&path).unwrap();
            let Some(schem) = load_schem(&gz).ok().filter(Schematic::has_leaves) else {
                continue;
            };
            let parts: Vec<_> = path
                .strip_prefix(&root)
                .unwrap()
                .components()
                .map(|c| c.as_os_str().to_string_lossy())
                .collect();
            let path = parts.join("/");
            let kind = if crate::trees::region::is_palm(species_of(&path)) {
                "palm"
            } else {
                match main_leaf(&gz).as_deref() {
                    Some("dark_oak") => "darkoak",
                    Some("pale_oak") => "paleoak",
                    Some(leaf) if KINDS.contains(&leaf) => {
                        KINDS[KINDS.iter().position(|&k| k == leaf).unwrap()]
                    }
                    _ => KINDS[kind_of(&schem)],
                }
            };
            lines.push(format!("{path}\t{kind}\t{}\n", schem.height));
        }
        lines.sort();
        let table = lines.concat();
        if std::env::var_os("ARNIS_WRITE_KINDS").is_some() {
            std::fs::write(root.join("kinds.tsv"), &table).unwrap();
        } else {
            assert_eq!(table, TABLE, "run with ARNIS_WRITE_KINDS=1");
        }
    }

    #[test]
    fn every_kind_has_models() {
        for (kind, name) in KINDS.iter().enumerate().skip(1) {
            let n = table().filter(|&(_, k)| k == kind).count();
            assert!(n >= 20, "{name}: {n}");
        }
    }

    #[test]
    fn a_kind_may_carry_its_height_and_big_share() {
        let mix: TreeMix = "spruce=90:120:20, birch=10::5,oak=1:80".parse().unwrap();
        let at = |n: &str| KINDS.iter().position(|&k| k == n).unwrap();
        assert_eq!(
            (mix.height[at("spruce")], mix.big[at("spruce")]),
            (120, Some(20))
        );
        assert_eq!(
            (mix.height[at("birch")], mix.big[at("birch")]),
            (100, Some(5))
        );
        assert_eq!((mix.height[at("oak")], mix.big[at("oak")]), (80, None));
        for bad in ["oak=1:30", "oak=1:100:60", "oak=1:100:1:1", "oak=:100"] {
            assert!(bad.parse::<TreeMix>().is_err(), "{bad}");
        }
    }

    #[test]
    fn a_mix_is_read_and_picks_by_share() {
        let mix: TreeMix = "local=50, cherry=50".parse().unwrap();
        assert!(!mix.is_local());
        assert_eq!((mix.pick(0.0), mix.pick(0.49), mix.pick(0.5)), (0, 0, 8));
        assert!("local=100".parse::<TreeMix>().unwrap().is_local());
        for bad in ["", "cherry", "cherry=0", "willow=5", "oak=-1"] {
            assert!(bad.parse::<TreeMix>().is_err(), "{bad}");
        }
    }
}
