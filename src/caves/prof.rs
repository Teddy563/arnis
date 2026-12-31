//! `ARNIS_CAVE_PROF=1`: per-stage thread-CPU time of the cave/underground passes, summed over
//! tiles and printed once as `[CAVEPROF]` lines. Exact with `--threads 1` (no rayon stealing).
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::LazyLock;

pub const STAGES: &[&str] = &[
    "ground_region",
    "carve_total",
    "frame",
    "shape_new",
    "surf_cut",
    "nc_corners",
    "nc_blocks",
    "apply_noise",
    "carvers_pos",
    "carvers_apply",
    "despeckle",
    "prune",
    "water_plan",
    "water_apply",
    "shell",
    "lava",
    "schems",
    "ores",
    "decoration",
    "lc_water",
    "crust_apply",
    "seal",
    "tile_total",
    "gpu_wall",
    "tile_elements",
    "crust_floor",
    "crust_air",
    "crust_bed",
    "crust_deep",
    "gr_floor",
    "gr_fill",
    "tile_stations",
    "gpu_terrain",
    "lc_steep",
    "lc_level",
    "lc_reclass",
    "lc_gauss",
    "lc_pull",
    "sv_chunk",
    "sv_nbt",
    "sv_dhs_chunk",
    "sv_zstd",
    "sv_dhs_build",
    "sv_dhs_xz",
    "lv_bank",
    "lv_falls",
    "lv_walls",
    "lv_median",
    "lv_smooth",
    "crust_col",
    "structures",
    "surface_structures",
];
pub const COUNTS: &[&str] = &[
    "corner_evals",
    "noodle_evals",
    "block_visits",
    "carved",
    "gpu_tiles",
    "gpu_fallbacks",
];

static NS: [AtomicU64; 52] = [const { AtomicU64::new(0) }; 52];
static CNT: [AtomicU64; 6] = [const { AtomicU64::new(0) }; 6];
pub static ON: LazyLock<bool> =
    LazyLock::new(|| std::env::var("ARNIS_CAVE_PROF").is_ok_and(|v| v == "1"));

#[inline]
pub fn now() -> u64 {
    thread_cpu()
}

/// Process-CPU lap (for single-phase steps that may use the rayon pool): adds the process CPU
/// since `t0` to `name`, returns the new mark; 0 when profiling is off.
pub fn plap(name: &str, t0: u64) -> u64 {
    if !*ON {
        return 0;
    }
    let t = process_cpu();
    add_ns(name, t.saturating_sub(t0));
    t
}

/// Process CPU time in ns (all threads).
pub fn process_cpu() -> u64 {
    #[cfg(unix)]
    {
        let mut t = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        unsafe { libc::clock_gettime(libc::CLOCK_PROCESS_CPUTIME_ID, &mut t) };
        t.tv_sec as u64 * 1_000_000_000 + t.tv_nsec as u64
    }
    // Windows has no such clock here: the profiler then reports no CPU time.
    #[cfg(not(unix))]
    0
}

#[inline]
fn thread_cpu() -> u64 {
    if !*ON {
        return 0;
    }
    #[cfg(unix)]
    {
        let mut t = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut t) };
        t.tv_sec as u64 * 1_000_000_000 + t.tv_nsec as u64
    }
    // Windows has no such clock here: the profiler then reports no CPU time.
    #[cfg(not(unix))]
    0
}

/// Add the thread-CPU time since `t0` to stage `name`, return the new mark.
#[inline]
pub fn lap(name: &str, t0: u64) -> u64 {
    if !*ON {
        return 0;
    }
    let t = now();
    add_ns(name, t.saturating_sub(t0));
    t
}

pub fn add_ns(name: &str, ns: u64) {
    if let Some(i) = STAGES.iter().position(|s| *s == name) {
        NS[i].fetch_add(ns, Relaxed);
    }
}

#[inline]
pub fn count(name: &str, n: u64) {
    if *ON {
        if let Some(i) = COUNTS.iter().position(|s| *s == name) {
            CNT[i].fetch_add(n, Relaxed);
        }
    }
}

pub fn dump() {
    if !*ON {
        return;
    }
    for (i, s) in STAGES.iter().enumerate() {
        eprintln!("[CAVEPROF] {s}_ms={}", NS[i].load(Relaxed) / 1_000_000);
    }
    for (i, s) in COUNTS.iter().enumerate() {
        eprintln!("[CAVEPROF] {s}={}", CNT[i].load(Relaxed));
    }
}
