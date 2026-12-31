//! `--crust N`: a shell world. Ground is filled only N blocks under the surface, then a bedrock
//! floor that follows the land, then air (never written) down to the world floor.
//!
//! The floor is the largest function that stays at least N under the ground and climbs at most
//! `slope` blocks per column (8-neighbour), searched `reach` columns around. Under a cliff top it
//! is pulled down towards the foot of the cliff, so the wall stays solid. Where `reach` is too
//! short for the drop, the bedrock of the lower column is raised into a wall up to the higher
//! neighbour's floor, so no crust block ever touches the void. Only ground data decides it, so
//! runs that see the same ground agree on every column.

use crate::args::Args;
use crate::block_definitions::*;
use crate::world_editor::{min_y, WorldEditor};

/// Caves stay at least this many blocks over the floor top of every column near them.
pub const CAVE_GAP: i32 = 8;
/// Ragged bedrock over the solid floor: two layers, bedrock at 80 % and 50 % (deepslate between).
const RAGGED: i32 = 2;
const RAGGED_SHARE: [u64; 2] = [80, 50];
/// Extra margin for carver tunnels, judged at their centre from the ground alone.
pub const RAGGED_TOP: i32 = 0;
/// Vanilla's stone/deepslate transition: 8 blocks where deepslate thins out linearly.
const BLEND: i32 = 8;
/// A piece is one region file; separately made jobs meet only on these lines.
const PIECE: i32 = 512;
/// Columns either side of a piece border that get the `--crust-skirt`: the cave gap, so a cave
/// across the seam stays 8 from the void too, not only the 3 bedrock.
const SKIRT_BAND: i32 = CAVE_GAP;

/// Lowest bedrock Y of a column whose floor bottom is `bottom`: `skirt` lower within
/// `SKIRT_BAND` of a piece border. A function of the world grid alone, so a joint run and two
/// separate runs hang the same skirt.
fn skirt_bottom(bottom: i32, x: i32, z: i32, skirt: i32) -> i32 {
    skirt_bottom_in(bottom, x, z, skirt, |_, _| false)
}

/// The column across the nearest piece border on one axis (`v` near a border), or `None`.
fn across(v: i32) -> Option<i32> {
    let r = v.rem_euclid(PIECE);
    if r < SKIRT_BAND {
        Some(v - r - 1)
    } else if r >= PIECE - SKIRT_BAND {
        Some(v + (PIECE - r))
    } else {
        None
    }
}

/// `skirt_bottom`, but a border whose two sides `interior(x, z)` says this job writes (both
/// sides from one floor grid) gets no skirt.
fn skirt_bottom_in(
    bottom: i32,
    x: i32,
    z: i32,
    skirt: i32,
    interior: impl Fn(i32, i32) -> bool,
) -> i32 {
    let near_x = across(x).is_some_and(|ox| !(interior(x, z) && interior(ox, z)));
    let near_z = across(z).is_some_and(|oz| !(interior(x, z) && interior(x, oz)));
    if skirt > 0 && (near_x || near_z) {
        (bottom - skirt).max(min_y())
    } else {
        bottom
    }
}

/// Per chunk of this run: (lowest crust floor Y, highest terrain Y), for `floors/`.
#[allow(clippy::type_complexity)]
static FLOORS: std::sync::Mutex<Option<std::collections::HashMap<(i32, i32), (i16, i16)>>> =
    std::sync::Mutex::new(None);

/// `<world>/floors/storey_<k>/r.<rx>.<rz>.floor`: 4096 bytes, little-endian, 1024 entries of
/// (i16 floor, i16 ground) at index `(cx & 31) + (cz & 31) * 32`. `floor` is the lowest Y of the
/// crust in the chunk: the solid bedrock is the 3 blocks under it, the void starts under that.
/// `ground` is the highest terrain Y in the chunk (terrain only, no buildings). -32768 in both
/// = a chunk this run did not write. Only chunks the run owns are listed.
pub fn write_floors(
    root: &std::path::Path,
    k: i32,
    regions_dir: &std::path::Path,
) -> std::io::Result<usize> {
    let Some(map) = FLOORS.lock().unwrap_or_else(|e| e.into_inner()).take() else {
        return Ok(0);
    };
    let mut regions: std::collections::HashMap<(i32, i32), Vec<u8>> =
        std::collections::HashMap::new();
    for (&(cx, cz), &(f, g)) in &map {
        let buf = regions.entry((cx >> 5, cz >> 5)).or_insert_with(|| {
            let mut v = Vec::with_capacity(4096);
            for _ in 0..1024 {
                v.extend_from_slice(&i16::MIN.to_le_bytes());
                v.extend_from_slice(&i16::MIN.to_le_bytes());
            }
            v
        });
        let i = (((cx & 31) + (cz & 31) * 32) * 4) as usize;
        buf[i..i + 2].copy_from_slice(&f.to_le_bytes());
        buf[i + 2..i + 4].copy_from_slice(&g.to_le_bytes());
    }
    let dir = root
        .join("floors")
        .join(format!("storey_{}", crate::storeys::storey_name(k)));
    std::fs::create_dir_all(&dir)?;
    for ((rx, rz), buf) in &regions {
        if !regions_dir.join(format!("r.{rx}.{rz}.b_linear")).exists()
            && !regions_dir.join(format!("r.{rx}.{rz}.mca")).exists()
        {
            continue;
        }
        let tmp = dir.join(format!(".r.{rx}.{rz}.floor.tmp"));
        std::fs::write(&tmp, buf)?;
        std::fs::rename(&tmp, dir.join(format!("r.{rx}.{rz}.floor")))?;
    }
    Ok(std::fs::read_dir(&dir).map(|d| d.count()).unwrap_or(0))
}

static CAVES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static CUT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// Cave cells filled back because the cave did not fit (whole caves, cut at a tile edge).
pub fn note_caves(dropped: usize, cut: usize) {
    use std::sync::atomic::Ordering::Relaxed;
    let (a, b) = (
        CAVES.fetch_add(dropped, Relaxed) + dropped,
        CUT.fetch_add(cut, Relaxed) + cut,
    );
    if dropped + cut > 0 {
        eprintln!(
            "crust: cave cells filled back under the cut so far: {}",
            a + b
        );
    }
}

fn hash3(x: i32, y: i32, z: i32, salt: u64) -> u64 {
    let mut h = (x as u32 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (y as u32 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
        ^ (z as u32 as u64).wrapping_mul(0x1656_67B1_9E37_79F9)
        ^ salt;
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^ (h >> 31)
}

/// Smooth 2D value noise in 0..1 on a 24 block lattice: the deepslate line waves instead of stepping.
fn wave(x: i32, z: i32) -> f64 {
    let (fx, fz) = (x.div_euclid(24), z.div_euclid(24));
    let (tx, tz) = (
        (x.rem_euclid(24)) as f64 / 24.0,
        (z.rem_euclid(24)) as f64 / 24.0,
    );
    let v = |a: i32, b: i32| (hash3(a, 0, b, 0xDEE9) % 1000) as f64 / 999.0;
    let s = |t: f64| t * t * (3.0 - 2.0 * t);
    let (sx, sz) = (s(tx), s(tz));
    let a = v(fx, fz) + (v(fx + 1, fz) - v(fx, fz)) * sx;
    let b = v(fx, fz + 1) + (v(fx + 1, fz + 1) - v(fx, fz + 1)) * sx;
    a + (b - a) * sz
}

/// Whether ragged layer `dy` (1 or 2 over the solid bedrock) holds bedrock at a column: a pure
/// function of (seed, x, z, dy), so separately generated neighbours agree on every column.
fn ragged(seed: u64, x: i32, z: i32, dy: i32) -> bool {
    (1..=RAGGED).contains(&dy)
        && hash3(x, dy, z, seed ^ 0xBED0_0C0B) % 100 < RAGGED_SHARE[(dy - 1) as usize]
}

fn deep_ore(b: Block) -> Option<Block> {
    Some(match b {
        STONE => DEEPSLATE,
        COAL_ORE => DEEPSLATE_COAL_ORE,
        IRON_ORE => DEEPSLATE_IRON_ORE,
        COPPER_ORE => DEEPSLATE_COPPER_ORE,
        GOLD_ORE => DEEPSLATE_GOLD_ORE,
        REDSTONE_ORE => DEEPSLATE_REDSTONE_ORE,
        LAPIS_ORE => DEEPSLATE_LAPIS_ORE,
        DIAMOND_ORE => DEEPSLATE_DIAMOND_ORE,
        _ => return None,
    })
}

pub struct Floor {
    /// The columns asked for (`min_x, max_x, min_z, max_z`), without the margin.
    bounds: [i32; 4],
    x0: i32,
    z0: i32,
    w: i32,
    h: i32,
    /// Lowest bedrock Y per column (the void is everything under it).
    b: Vec<i32>,
    /// `cave_cut` of every column, worked out when first asked for.
    cuts: std::sync::OnceLock<Vec<i32>>,
    /// Solid bedrock thickness.
    pub bedrock: i32,
    pub deep: i32,
}

impl Floor {
    /// The floor for columns `min_x..=max_x, min_z..=max_z` (plus a margin, so every tile and every
    /// bundle computes the same value for a column).
    ///
    /// Rule: the floor top is N blocks (`--crust N`) under the land measured perpendicular to the
    /// surface: the land eroded by a ball of radius N, `T(p) = min_q g(q) - sqrt(N^2 - |p - q|^2)`.
    /// On flat land that is exactly `g - N`; on a slope the floor runs parallel to it; under a cliff
    /// it is a wall N blocks behind the face. `bedrock` solid layers lie under T. Because every
    /// floor point is N away from the surface, the void can never open onto the air; the sideways
    /// bedrock (`bedrock_top`) makes the bedrock `bedrock` thick in every direction where the floor
    /// is steep. The ball is applied as N/4 rounds of a radius 4 ball (balls add up).
    pub fn new(
        editor: &WorldEditor,
        args: &Args,
        min_x: i32,
        max_x: i32,
        min_z: i32,
        max_z: i32,
    ) -> Option<Self> {
        let n = args.crust?;
        let t = args.crust_bedrock.clamp(1, 16);
        let m = n + 2 * t + CAVE_GAP + 6;
        let (x0, z0) = (min_x - m, min_z - m);
        let (w, h) = (max_x - min_x + 1 + 2 * m, max_z - min_z + 1 + 2 * m);
        let mut cur: Vec<i32> = Vec::with_capacity((w * h) as usize);
        for dz in 0..h {
            for dx in 0..w {
                let (x, z) = (x0 + dx, z0 + dz);
                let g = editor
                    .terrain_level(x, z)
                    .unwrap_or_else(|| editor.get_ground_level(x, z));
                cur.push(g.min(editor.get_ground_level(x, z)));
            }
        }
        let rounds = (n + ERODE_R - 1) / ERODE_R;
        let cur = crate::caves::gpu_erode(&cur, w, h, rounds)
            .unwrap_or_else(|| erode(&cur, w, h, rounds));
        // cur = T + rounds * R; the solid bedrock is T - t + 1 ..= T.
        let lo = min_y();
        let b: Vec<i32> = cur
            .iter()
            .map(|v| (v - rounds * ERODE_R - t + 1).max(lo))
            .collect();
        // Deepslate fills the lower 30 % of the crust (the waving line), then the 8-block blend.
        Some(Self {
            bounds: [min_x, max_x, min_z, max_z],
            x0,
            z0,
            w,
            h,
            b,
            cuts: Default::default(),
            bedrock: t,
            deep: (n * 3 / 10).max(6),
        })
    }

    /// `new`, or the floor the tile computed once for these columns (`WorldEditor::set_crust_floor`):
    /// ground, caves and the crust pass of a tile all ask for the same one.
    pub fn get(
        editor: &WorldEditor,
        args: &Args,
        min_x: i32,
        max_x: i32,
        min_z: i32,
        max_z: i32,
    ) -> Option<std::sync::Arc<Self>> {
        args.crust?;
        if let Some(f) = editor.crust_floor() {
            if f.bounds == [min_x, max_x, min_z, max_z] {
                return Some(f.clone());
            }
        }
        Self::new(editor, args, min_x, max_x, min_z, max_z).map(std::sync::Arc::new)
    }

    #[inline]
    fn bottom_at(&self, x: i32, z: i32) -> i32 {
        self.b[((z - self.z0) * self.w + (x - self.x0)) as usize]
    }

    /// First crust block over the solid bedrock (the floor top is one under it).
    #[inline]
    pub fn at(&self, x: i32, z: i32) -> i32 {
        self.bottom_at(x, z) + self.bedrock
    }

    /// `at` if this grid covers the column.
    pub fn try_at(&self, x: i32, z: i32) -> Option<i32> {
        let (dx, dz) = (x - self.x0, z - self.z0);
        (dx >= 0 && dz >= 0 && dx < self.w && dz < self.h).then(|| self.at(x, z))
    }

    /// Lowest Y a cave may reach: CAVE_GAP blocks over the floor top of every column within
    /// CAVE_GAP face steps, less the distance (8 blocks from any floor, counted as a player digs).
    pub fn cave_cut(&self, x: i32, z: i32) -> i32 {
        let (dx, dz) = (x - self.x0, z - self.z0);
        if dx < 0 || dz < 0 || dx >= self.w || dz >= self.h {
            return self.cut_beside(x, z);
        }
        self.cuts.get_or_init(|| self.all_cuts())[(dz * self.w + dx) as usize]
    }

    /// `cave_cut` of every column of the grid: a step a round, each column takes what its four
    /// neighbours have, less one.
    fn all_cuts(&self) -> Vec<i32> {
        let (w, h) = (self.w as usize, self.h as usize);
        let mut cuts: Vec<i32> = self.b.iter().map(|b| b + self.bedrock + CAVE_GAP).collect();
        for _ in 0..CAVE_GAP {
            let last = cuts.clone();
            let mut take = |to: std::ops::Range<usize>, from: usize| {
                let beside = &last[from..from + to.len()];
                for (cut, &near) in cuts[to].iter_mut().zip(beside) {
                    *cut = (*cut).max(near - 1);
                }
            };
            for z in 0..h {
                let row = z * w;
                take(row..row + w - 1, row + 1);
                take(row + 1..row + w, row);
                if z > 0 {
                    take(row..row + w, row - w);
                }
                if z + 1 < h {
                    take(row..row + w, row + w);
                }
            }
        }
        cuts
    }

    fn cut_beside(&self, x: i32, z: i32) -> i32 {
        let r = CAVE_GAP;
        let mut c = i32::MIN;
        for dz in -r..=r {
            let k = r - dz.abs();
            for dx in -k..=k {
                if let Some(f) = self.try_at(x + dx, z + dz) {
                    c = c.max(f + CAVE_GAP - dx.abs() - dz.abs());
                }
            }
        }
        c
    }

    /// Top (exclusive) of the solid bedrock at a column: `bedrock` over its own bottom, and high
    /// enough that every void cell of a column within `bedrock` face steps has `bedrock` solid
    /// blocks toward this one, in all 6 directions.
    pub fn bedrock_top(&self, x: i32, z: i32) -> i32 {
        let t = self.bedrock;
        let mut top = self.bottom_at(x, z) + t;
        for dz in -t..=t {
            let k = t - dz.abs();
            for dx in -k..=k {
                let (a, c) = (x + dx, z + dz);
                if a - self.x0 < 0
                    || c - self.z0 < 0
                    || a - self.x0 >= self.w
                    || c - self.z0 >= self.h
                {
                    continue;
                }
                top = top.max(self.bottom_at(a, c) + t - dx.abs() - dz.abs());
            }
        }
        top
    }

    /// Lowest bedrock Y (the void is under it).
    pub fn bottom(&self, x: i32, z: i32) -> i32 {
        self.bottom_at(x, z)
    }
}

/// Radius of one erosion round (a ball of radius N is N/4 rounds of this one).
pub const ERODE_R: i32 = 4;

/// Offsets (dx, dz, lift) of the radius-`ERODE_R` ball: lift = R - sqrt(R^2 - dx^2 - dz^2), rounded.
pub fn erode_taps() -> Vec<(i32, i32, i32)> {
    let r = ERODE_R;
    (-r..=r)
        .flat_map(|dz| (-r..=r).map(move |dx| (dx, dz)))
        .filter(|&(dx, dz)| dx * dx + dz * dz <= r * r)
        .map(|(dx, dz)| {
            (
                dx,
                dz,
                r - f64::from(r * r - dx * dx - dz * dz).sqrt().round() as i32,
            )
        })
        .collect()
}

/// Far over any ground level; lifted by at most `ERODE_R` it still cannot overflow.
const ERODE_PAD: i32 = 1 << 29;

/// `rounds` rounds of `next(p) = min over the ball taps q inside the grid of cur(p + q) + lift(q)`.
/// The grid is padded with ERODE_PAD, so a tap outside it never wins (the centre tap, lift 0, is
/// always inside): the same values as skipping outside taps, in branch-free rows that vectorize.
pub fn erode(g: &[i32], w: i32, h: i32, rounds: i32) -> Vec<i32> {
    erode_reference_or_fast(g, w, h, rounds, false)
}

/// The per-cell loop `Floor::new` used before (bounds-checked taps), for the equality test.
#[cfg(test)]
fn erode_reference(g: &[i32], w: i32, h: i32, rounds: i32) -> Vec<i32> {
    erode_reference_or_fast(g, w, h, rounds, true)
}

fn erode_reference_or_fast(g: &[i32], w: i32, h: i32, rounds: i32, reference: bool) -> Vec<i32> {
    let taps = erode_taps();
    if reference {
        let mut cur = g.to_vec();
        for _ in 0..rounds {
            let mut next = cur.clone();
            for z in 0..h {
                for x in 0..w {
                    let mut v = i32::MAX;
                    for &(dx, dz, c) in &taps {
                        let (a, b) = (x + dx, z + dz);
                        if a < 0 || b < 0 || a >= w || b >= h {
                            continue;
                        }
                        v = v.min(cur[(b * w + a) as usize] + c);
                    }
                    next[(z * w + x) as usize] = v;
                }
            }
            cur = next;
        }
        return cur;
    }
    let r = ERODE_R as usize;
    let (w, h) = (w as usize, h as usize);
    let pw = w + 2 * r;
    let mut cur = vec![ERODE_PAD; pw * (h + 2 * r)];
    for z in 0..h {
        cur[(z + r) * pw + r..(z + r) * pw + r + w].copy_from_slice(&g[z * w..(z + 1) * w]);
    }
    let mut next = cur.clone();
    let mut acc = vec![0i32; w];
    for _ in 0..rounds {
        for z in 0..h {
            acc.fill(ERODE_PAD);
            for &(dx, dz, c) in &taps {
                let s = (z as i32 + r as i32 + dz) as usize * pw + (r as i32 + dx) as usize;
                for (a, &v) in acc.iter_mut().zip(&cur[s..s + w]) {
                    *a = (*a).min(v.wrapping_add(c));
                }
            }
            next[(z + r) * pw + r..(z + r) * pw + r + w].copy_from_slice(&acc);
        }
        std::mem::swap(&mut cur, &mut next);
    }
    let mut out = Vec::with_capacity(w * h);
    for z in 0..h {
        out.extend_from_slice(&cur[(z + r) * pw + r..(z + r) * pw + r + w]);
    }
    out
}

/// `ARNIS_CRUST_DEEP_CELLS=1`: the deepslate swap cell by cell, as before (same blocks; for A/B).
static DEEP_CELLS: std::sync::LazyLock<bool> =
    std::sync::LazyLock::new(|| std::env::var("ARNIS_CRUST_DEEP_CELLS").is_ok_and(|v| v == "1"));

/// After ground, caves and everything else under the surface, per column from the bottom up:
/// air (never written) | solid bedrock, `bedrock` thick (taller where a side neighbour's void is
/// higher) | ragged bedrock, 2 layers at 80 and 50 % | deepslate up to a waving line about 30 %
/// of the crust up | an 8 block blend, deepslate thinning out linearly with per-block noise like
/// vanilla's y 0..8 | stone (and the surface layers) up to the ground. Stone ores under the line
/// (and in the blend where it is deepslate) become their deepslate variants.
pub fn apply(
    editor: &mut WorldEditor,
    args: &Args,
    min_x: i32,
    max_x: i32,
    min_z: i32,
    max_z: i32,
) {
    use crate::caves::prof;
    let tp = prof::now();
    let Some(fl) = Floor::get(editor, args, min_x, max_x, min_z, max_z) else {
        return;
    };
    let mut tp = prof::lap("crust_floor", tp);
    let seed = args.seed.unwrap_or(0);
    let mut seen: std::collections::HashMap<(i32, i32), (i16, i16)> =
        std::collections::HashMap::new();
    let _ground = crate::storeys::GroundPhase::enter();
    let floor_y = min_y();
    for x in min_x..=max_x {
        for z in min_z..=max_z {
            if crate::storeys::void(x, z) {
                continue;
            }
            let f = fl.at(x, z);
            let g = editor.get_ground_level(x, z);
            if editor.owns(x, z) {
                let t = editor.terrain_level(x, z).unwrap_or(g);
                let e = seen.entry((x >> 4, z >> 4)).or_insert((i16::MAX, i16::MIN));
                e.0 = e.0.min(f.clamp(-32767, 32767) as i16);
                e.1 = e.1.max(t.clamp(-32767, 32767) as i16);
            }
            let top = fl.bedrock_top(x, z).min(g);
            let bottom = if args.crust_skirt_skip_interior && crate::storeys::is_run() {
                skirt_bottom_in(fl.bottom(x, z), x, z, args.crust_skirt, |x, z| {
                    crate::storeys::writes_chunk(x >> 4, z >> 4)
                })
            } else {
                skirt_bottom(fl.bottom(x, z), x, z, args.crust_skirt)
            };
            tp = prof::lap("crust_col", tp);
            if bottom > floor_y {
                editor.clear_column_absolute(x, z, floor_y, bottom - 1);
            }
            tp = prof::lap("crust_air", tp);
            editor.fill_column_absolute(BEDROCK, x, z, bottom, top - 1, false);
            // Ragged top: 2 layers over the solid ones, bedrock at 80 and 50 % (deepslate
            // between, from the pass below), kept 4 under the ground so it never shows.
            for dy in 1..=if args.crust_ragged { RAGGED } else { 0 } {
                let y = top - 1 + dy;
                if y <= g - 4 && ragged(seed, x, z, dy) {
                    editor.set_block_absolute(
                        BEDROCK,
                        x,
                        y,
                        z,
                        None,
                        Some(&[AIR, WATER, LAVA, BEDROCK]),
                    );
                }
            }
            tp = prof::lap("crust_bed", tp);
            let line = f + fl.deep + (wave(x, z) * 6.0).round() as i32 - 3;
            let cap = g - 4;
            // Was get_block_absolute + set_block_absolute (blacklist AIR, WATER, LAVA, BEDROCK) per
            // cell; deep_ore only maps stone and stone ores, none of them blacklisted.
            let deep = |y: i32| {
                y < line
                    || (hash3(x, y, z, seed ^ 0x6A6A) % BLEND as u64) < (line + BLEND - y) as u64
            };
            if *DEEP_CELLS {
                for y in top..(line + BLEND).min(cap + 1) {
                    if !deep(y) {
                        continue;
                    }
                    if let Some(b) = editor.get_block_absolute(x, y, z).and_then(deep_ore) {
                        editor.set_block_absolute(
                            b,
                            x,
                            y,
                            z,
                            None,
                            Some(&[AIR, WATER, LAVA, BEDROCK]),
                        );
                    }
                }
            } else {
                editor.swap_column_absolute(x, z, top, (line + BLEND).min(cap + 1), deep, deep_ore);
            }
            tp = prof::lap("crust_deep", tp);
        }
    }
    let _ = prof::lap("crust_deep", tp);
    let mut g = FLOORS.lock().unwrap_or_else(|e| e.into_inner());
    let map = g.get_or_insert_with(std::collections::HashMap::new);
    for (k, (f, t)) in seen {
        let e = map.entry(k).or_insert((i16::MAX, i16::MIN));
        e.0 = e.0.min(f);
        e.1 = e.1.max(t);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The padded row erosion gives the per-cell loop's values on rough ground, small and odd grids.
    #[test]
    fn cuts_of_the_grid_are_those_of_each_column() {
        let (w, h) = (41, 27);
        let b = (0..w * h)
            .map(|i| (hash3(i, 0, 0, 7) % 40) as i32 - 90)
            .collect();
        let floor = Floor {
            bounds: [0; 4],
            x0: -5,
            z0: 9,
            w,
            h,
            b,
            cuts: Default::default(),
            bedrock: 3,
            deep: 6,
        };
        for x in -7..w - 3 {
            for z in 7..h + 11 {
                assert_eq!(floor.cave_cut(x, z), floor.cut_beside(x, z), "{x} {z}");
            }
        }
    }

    #[test]
    fn fast_erosion_is_the_reference() {
        for (w, h, rounds) in [(1, 1, 3), (3, 7, 2), (37, 29, 16), (64, 5, 4)] {
            let g: Vec<i32> = (0..w * h)
                .map(|i| {
                    (hash3(i % w, 0, i / w, 7) % 300) as i32 - 2000
                        + if i % 11 == 0 { 400 } else { 0 }
                })
                .collect();
            assert_eq!(
                erode(&g, w, h, rounds),
                erode_reference(&g, w, h, rounds),
                "{w}x{h} r{rounds}"
            );
        }
    }

    /// The two ragged layers over the solid bedrock hold bedrock at about 80 % and 50 %, and the
    /// draw is a pure function of the column (neighbouring runs agree).
    #[test]
    fn ragged_layers_are_80_and_50_percent_and_pure() {
        let (mut a, mut b, n) = (0u32, 0u32, 40_000);
        for i in 0..n {
            let (x, z) = (i % 200 - 100, i / 200 - 100);
            a += u32::from(ragged(563, x, z, 1));
            b += u32::from(ragged(563, x, z, 2));
            assert_eq!(ragged(563, x, z, 1), ragged(563, x, z, 1));
            assert!(!ragged(563, x, z, 0) && !ragged(563, x, z, 3));
        }
        let (pa, pb) = (f64::from(a) / f64::from(n), f64::from(b) / f64::from(n));
        assert!((0.78..0.82).contains(&pa), "{pa}");
        assert!((0.48..0.52).contains(&pb), "{pb}");
    }

    /// Every stone ore has a deepslate variant, so nothing stone-coloured stays under the blend.
    #[test]
    fn deep_ores_cover_every_stone_ore() {
        for (s, d) in [
            (STONE, DEEPSLATE),
            (COAL_ORE, DEEPSLATE_COAL_ORE),
            (IRON_ORE, DEEPSLATE_IRON_ORE),
            (COPPER_ORE, DEEPSLATE_COPPER_ORE),
            (GOLD_ORE, DEEPSLATE_GOLD_ORE),
            (REDSTONE_ORE, DEEPSLATE_REDSTONE_ORE),
            (LAPIS_ORE, DEEPSLATE_LAPIS_ORE),
            (DIAMOND_ORE, DEEPSLATE_DIAMOND_ORE),
        ] {
            assert_eq!(deep_ore(s), Some(d));
        }
        assert_eq!(deep_ore(GRANITE), None);
    }

    /// The deepslate line waves by at most 3 around 30 % of the crust.
    #[test]
    fn the_deepslate_line_waves_within_three() {
        for i in 0..10_000 {
            let w = (wave(i * 7 - 3000, i * 13 - 9000) * 6.0).round() as i32 - 3;
            assert!((-3..=3).contains(&w));
        }
        assert_eq!((64 * 3 / 10), 19);
    }

    /// The skirt hangs on the 8 columns either side of every piece border and nowhere else. Across
    /// a seam whose two floors differ by up to skirt + 3, every crust cell of the lower side faces
    /// the higher side's bedrock, at least 3 thick towards its void, and the lowest cave of the
    /// lower side (CAVE_GAP over its floor) stays CAVE_GAP from the higher side's void.
    #[test]
    fn no_skirt_on_a_border_inside_the_job() {
        let inside = |x: i32, _z: i32| (0..1024).contains(&x);
        // x border at 512 is inside the job, the one at 1024 is not; z is far from a border
        assert_eq!(skirt_bottom_in(200, 510, 300, 16, inside), 200);
        assert_eq!(skirt_bottom_in(200, 515, 300, 16, inside), 200);
        assert_eq!(skirt_bottom_in(200, 1020, 300, 16, inside), 184);
        // a corner: x border inside, z border at 512 too (inside for this mask)
        assert_eq!(skirt_bottom_in(200, 510, 510, 16, inside), 200);
        // nothing written by the job: same as skirt_bottom
        assert_eq!(
            skirt_bottom_in(200, 510, 300, 16, |_, _| false),
            skirt_bottom(200, 510, 300, 16)
        );
    }

    #[test]
    fn the_skirt_seals_a_seam_with_a_floor_step() {
        let (s, z) = (32, 300);
        for x in [-1024, -513, -512, -505, 0, 7, 504, 511, 512, 519, 1023] {
            assert_eq!(skirt_bottom(200, x, z, s), 200 - s, "{x}");
        }
        for x in [-504, 8, 100, 503, 520] {
            assert_eq!(skirt_bottom(200, x, z, s), 200, "{x}");
        }
        assert_eq!(skirt_bottom(200, 511, 300, 0), 200);
        let t = 3;
        for diff in 0..=s + t {
            let (b_hi, b_lo) = (200, 200 - diff); // x = 511 (higher floor) | x = 512 (lower floor)
            for x in [511, 510, 509] {
                let lo = skirt_bottom(b_hi, x, z, s);
                assert!(
                    lo <= b_lo + t,
                    "diff {diff}: crust at {} faces void",
                    b_lo + t
                );
            }
            let cave = b_lo + t + CAVE_GAP;
            let void_top = skirt_bottom(b_hi, 511, z, s) - 1;
            assert!(cave - void_top >= CAVE_GAP, "diff {diff}");
            assert_eq!(skirt_bottom(b_hi, 511 - SKIRT_BAND, z, s), b_hi);
        }
    }
}
