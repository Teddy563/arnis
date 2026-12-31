//! Deterministic random number generation for consistent element processing.
//!
//! This module provides seeded RNG that ensures the same element always produces
//! the same random values, regardless of processing order. This is essential for
//! region-by-region streaming where the same element may be processed multiple times
//! (once for each region it touches).
//!
//! # The rule
//! Every choice that is our own invention (which crop, strip, tree, piece of furniture,
//! block among those that fit) goes through this module: `element_rng`, `coord_rng`,
//! `land_cover::coord_hash`, or `seeded(id)` before a hand-written hash. Facts from data
//! (outlines, mapped or measured heights, tagged shapes and colours, landmarks, terrain)
//! never do. A new hand-written hash also needs a line in `every_listed_group_follows_the_seed`.
//!
//! # Example
//! ```ignore
//! let mut rng = element_rng(element_id);
//! let color = rng.random_bool(0.5); // Always same result for same element_id
//! ```

use rand::rngs::ChaCha8Rng;
use rand::SeedableRng;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

/// The `--seed` of this run. 0, the default, leaves every stream as it always was.
static WORLD_SEED: AtomicU64 = AtomicU64::new(0);

/// `--seed-version`: 1 seeds what it always did, 2 every choice of ours.
static SEED_VERSION: AtomicU32 = AtomicU32::new(1);

pub fn set_seed_version(version: u32) {
    SEED_VERSION.store(version, Ordering::Relaxed);
}

pub fn seed_version() -> u32 {
    SEED_VERSION.load(Ordering::Relaxed)
}

/// `seeded` for the choices that began to follow the seed with seed version 2: a world of
/// version 1 (the live Earth) keeps its look.
#[inline]
pub fn seeded_v2(value: u64) -> u64 {
    #[cfg(test)]
    if TEST_SEED.get().is_some() {
        return seeded(value);
    }
    if seed_version() >= 2 {
        seeded(value)
    } else {
        value
    }
}

/// Sets the world seed for this process; called once before generation starts.
pub fn set_world_seed(seed: u64) {
    WORLD_SEED.store(seed, Ordering::Relaxed);
}

/// The `--seed` set for this process, 0 when none was given.
pub fn world_seed() -> u64 {
    WORLD_SEED.load(Ordering::Relaxed)
}

/// `value` with the world seed mixed in, unchanged while the seed is 0.
#[inline]
pub fn seeded(value: u64) -> u64 {
    #[cfg(test)]
    if let Some(seed) = TEST_SEED.get() {
        return mix_seed(value, seed);
    }
    mix_seed(value, WORLD_SEED.load(Ordering::Relaxed))
}

// A seed for one test thread, so tests never touch the process's.
#[cfg(test)]
thread_local!(static TEST_SEED: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) });

#[inline]
fn mix_seed(value: u64, seed: u64) -> u64 {
    if seed == 0 {
        return value;
    }
    // SplitMix64 of the seed, so nearby seeds give unrelated looks.
    value ^ crate::building_facades::choose::hash64(seed)
}

/// Creates a deterministic RNG seeded from an element ID.
///
/// The same element ID will always produce the same sequence of random values,
/// ensuring consistent results when an element is processed multiple times
/// (e.g., once per region it touches during streaming).
///
/// # Arguments
/// * `element_id` - The unique OSM element ID (way ID, node ID, or relation ID)
///
/// # Returns
/// A seeded ChaCha8Rng that will produce deterministic random values
#[inline]
pub fn element_rng(element_id: u64) -> ChaCha8Rng {
    ChaCha8Rng::seed_from_u64(seeded(element_id))
}

/// Creates a deterministic RNG seeded from an element ID with an additional salt.
///
/// Use this when you need multiple independent random sequences for the same element.
/// For example, one sequence for wall colors and another for roof style.
///
/// # Arguments
/// * `element_id` - The unique OSM element ID
/// * `salt` - Additional value to create a different sequence (e.g., use different
///   salt values for different purposes within the same element)
#[inline]
#[allow(dead_code)]
pub fn element_rng_salted(element_id: u64, salt: u64) -> ChaCha8Rng {
    // Combine element_id and salt using XOR and bit rotation to avoid collisions
    let combined = element_id ^ salt.rotate_left(32);
    ChaCha8Rng::seed_from_u64(seeded(combined))
}

/// Creates a deterministic RNG seeded from coordinates.
///
/// Use this for per-block randomness that needs to be consistent regardless
/// of processing order (e.g., random flower placement within a natural area).
///
/// # Arguments
/// * `x` - X coordinate
/// * `z` - Z coordinate
/// * `element_id` - The element ID for additional uniqueness
#[inline]
pub fn coord_rng(x: i32, z: i32, element_id: u64) -> ChaCha8Rng {
    ChaCha8Rng::seed_from_u64(seeded(coord_seed(x, z, element_id)))
}

/// Coordinates and element_id combined into a seed. Cast through u32 to handle negative
/// coordinates consistently.
fn coord_seed(x: i32, z: i32, element_id: u64) -> u64 {
    let coord_part = ((x as u32 as i64) << 32) | (z as u32 as i64);
    (coord_part as u64) ^ element_id
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::RngExt;

    /// `draw` gives the choices a group makes: the same for one seed, others for another.
    fn follows_the_seed<T: PartialEq + std::fmt::Debug>(group: &str, draw: impl Fn(i32) -> T) {
        let under = |seed| {
            TEST_SEED.set(Some(seed));
            let out: Vec<T> = (0..64).map(&draw).collect();
            TEST_SEED.set(None);
            out
        };
        assert_eq!(under(1), under(1), "{group}: same seed, other choices");
        assert_ne!(under(0), under(1), "{group}: ignores the seed");
        assert_ne!(under(1), under(2), "{group}: ignores the seed");
    }

    #[test]
    fn every_listed_group_follows_the_seed() {
        use crate::element_processing as ep;
        let id = |i: i32| 1000 + i as u64;
        follows_the_seed("strips, allotments, graves, camps", |i| {
            ep::area_layout::cell_hash(7, i.into(), 3) % 16
        });
        follows_the_seed("trees, gardens, crops by block", |i| {
            crate::land_cover::coord_hash(i, 5) % 16
        });
        follows_the_seed("roofs, walls, windows", |i| {
            element_rng(id(i)).random::<u8>()
        });
        follows_the_seed("roof clutter, hedges", |i| {
            ep::rooftops::hash2(7, i, 3) % 16
        });
        follows_the_seed("interior furniture", |i| {
            ep::subprocessor::interior::furniture_pick(i, 3, 7) % 16
        });
        follows_the_seed("street furniture, halls", |i| {
            ep::structure_kit::mix(id(i), 1) % 16
        });
        follows_the_seed("trains, aircraft", |i| ep::trains::hash(id(i), 7) % 16);
        follows_the_seed("caves", |_| seeded_v2(0xCA7E));
    }

    /// A hand-written hash that never meets the seed gives every world the same choice.
    #[test]
    fn no_hand_written_hash_forgets_the_seed() {
        // Raw on purpose, each with the reason.
        const RAW: &[(&str, &str)] = &[
            // Seeded by its callers (`cell_hash`, `seeded(id)`).
            ("area_layout.rs", "mix"),
            ("regional_streets.rs", "mix"),
            // A landmark's weathering is its own, the same in every world.
            ("historic.rs", "pyramid_hash"),
        ];
        const SEEDS: &[&str] = &[
            "seeded(",
            "seeded_v2(",
            "element_rng",
            "coord_rng",
            "coord_hash",
            "hash(",
        ];
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut dirs = vec![src.join("element_processing"), src.join("nature_region")];
        let mut raw = Vec::new();
        while let Some(dir) = dirs.pop() {
            for path in std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()) {
                if path.is_dir() {
                    dirs.push(path);
                    continue;
                }
                let text = std::fs::read_to_string(&path).unwrap();
                let file = path.file_name().unwrap().to_string_lossy().into_owned();
                let code = text.split("\nmod tests {").next().unwrap();
                for part in code
                    .split("\nfn ")
                    .skip(1)
                    .chain(code.split(" fn ").skip(1))
                {
                    let name = part.split(['(', '<']).next().unwrap();
                    let (head, body) = part.split_once('{').unwrap_or((part, ""));
                    // A hash by its name that answers with a number to pick by.
                    let hashes = (name == "mix" || name == "roll" || name.contains("hash"))
                        && ["-> u64", "-> u32", "-> i32"]
                            .iter()
                            .any(|t| head.contains(t));
                    let body = body.split("\n}").next().unwrap();
                    if hashes
                        && !SEEDS.iter().any(|s| body.contains(s))
                        && !RAW.contains(&(file.as_str(), name))
                    {
                        raw.push(format!("{file}: fn {name}"));
                    }
                }
            }
        }
        assert!(raw.is_empty(), "hashes that ignore --seed: {raw:?}");
    }

    #[test]
    fn test_element_rng_deterministic() {
        let mut rng1 = element_rng(12345);
        let mut rng2 = element_rng(12345);

        // Same seed should produce same sequence
        for _ in 0..100 {
            assert_eq!(rng1.random::<u64>(), rng2.random::<u64>());
        }
    }

    #[test]
    fn test_different_elements_different_values() {
        let mut rng1 = element_rng(12345);
        let mut rng2 = element_rng(12346);

        // Different seeds should (almost certainly) produce different values
        let v1: u64 = rng1.random();
        let v2: u64 = rng2.random();
        assert_ne!(v1, v2);
    }

    #[test]
    fn test_salted_rng_different_from_base() {
        let mut rng1 = element_rng(12345);
        let mut rng2 = element_rng_salted(12345, 1);

        let v1: u64 = rng1.random();
        let v2: u64 = rng2.random();
        assert_ne!(v1, v2);
    }

    #[test]
    fn test_coord_rng_deterministic() {
        let mut rng1 = coord_rng(100, 200, 12345);
        let mut rng2 = coord_rng(100, 200, 12345);

        assert_eq!(rng1.random::<u64>(), rng2.random::<u64>());
    }

    #[test]
    fn test_coord_rng_negative_coordinates() {
        // Negative coordinates are common in Minecraft worlds
        let mut rng1 = coord_rng(-100, -200, 12345);
        let mut rng2 = coord_rng(-100, -200, 12345);

        assert_eq!(rng1.random::<u64>(), rng2.random::<u64>());

        // Ensure different negative coords produce different seeds
        let mut rng3 = coord_rng(-100, -200, 12345);
        let mut rng4 = coord_rng(-101, -200, 12345);

        assert_ne!(rng3.random::<u64>(), rng4.random::<u64>());
    }

    #[test]
    fn world_seed_zero_is_the_identity_and_others_reseed() {
        // The global stays 0 under test, so this also pins the default streams.
        assert_eq!(seeded(12345), 12345);
        let mut base = element_rng(12345);
        let mut plain = ChaCha8Rng::seed_from_u64(12345);
        assert_eq!(base.random::<u64>(), plain.random::<u64>());
        for v in [0, 1, 12345, u64::MAX] {
            assert_eq!(mix_seed(v, 0), v);
            assert_ne!(mix_seed(v, 42), v);
            assert_ne!(mix_seed(v, 42), mix_seed(v, 43));
        }
    }

    /// The tree roll of `ground_generation`, for a seed: which of 4096 blocks get a tree.
    fn tree_blocks(seed: u64) -> Vec<(i32, i32)> {
        let mut out = Vec::new();
        for x in 0..64 {
            for z in 0..64 {
                let mut rng = ChaCha8Rng::seed_from_u64(mix_seed(coord_seed(x, z, 0), seed));
                if rng.random_range(0..30) == 0 {
                    out.push((x, z));
                }
            }
        }
        out
    }

    #[test]
    fn same_seed_same_world() {
        assert_eq!(tree_blocks(42), tree_blocks(42));
        assert!(!tree_blocks(42).is_empty());
    }

    #[test]
    fn different_seed_different_trees() {
        let (a, b) = (tree_blocks(42), tree_blocks(43));
        assert_ne!(a, b);
        assert_ne!(a, tree_blocks(0));
        // Seed 0 is the stream coord_rng always had.
        let mut rng = coord_rng(5, 9, 0);
        let mut plain = ChaCha8Rng::seed_from_u64(coord_seed(5, 9, 0));
        assert_eq!(rng.random::<u64>(), plain.random::<u64>());
    }
}
