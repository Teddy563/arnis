//! "Server Earth" storeys: a One World per storey of the 40-storey Earth in
//! `<world>/dimensions/mineplus/storey_<n>/`, vanilla height, b_linear regions. The contract is
//! `docs/STOREYS.md` of mineplus_hardcore, the numbers are the preset (`earth.json`). NOTES-s1.md
//! describes the formats.

use crate::args::Args;
use crate::elevation::{ElevationAffine, HomeSamples};
use serde::{Deserialize, Serialize};
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, OnceLock};

pub const NAMESPACE: &str = "mineplus";
const PACK_NAME: &str = "mineplus_storeys";
/// Home value of a chunk nobody has decided.
pub const UNKNOWN: i8 = 127;
const HOMES_DIR: &str = "homes";
/// Columns of ground above the ceiling are clamped here, not at 319, so the layers of
/// dirt and surface that sit under it match what the storey above shows.
const ABOVE_CEILING: i32 = 11;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Origin {
    pub lat: f64,
    pub lon: f64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Storeys {
    pub first: i32,
    pub last: i32,
    pub step_m: f64,
    pub base_m: f64,
    pub own_bottom_y: i32,
}

/// A `homes` entry: regions `[rx0, rx1) x [rz0, rz1)` belong to storey `k`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Home {
    #[serde(default)]
    pub id: serde_json::Value,
    #[serde(default)]
    pub name: serde_json::Value,
    pub rx0: i32,
    pub rz0: i32,
    pub rx1: i32,
    pub rz1: i32,
    pub k: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Preset {
    pub version: u32,
    #[serde(default)]
    pub name: String,
    pub origin: Origin,
    pub earth_radius: f64,
    pub scale: f64,
    pub metres_per_block: f64,
    pub storeys: Storeys,
    pub lowest_land_m: f64,
    pub highest_m: f64,
    pub min_y: i32,
    pub max_y: i32,
    pub terrain_floor_y: i32,
    pub strip_blocks: i32,
    /// Layer worlds: ground this far out of the storey's own band stays, all else is void.
    /// Absent = today's full strips.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layer_edge: Option<i32>,
    pub cross_blocks: i32,
    pub preload_blocks: i32,
    pub region_format: String,
    /// Item frames, map items, signs, banners, displays and other entities in the generated
    /// land (`Args::map_items`). Off unless the preset turns it on.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub map_items: bool,
    /// Server lines: the plugin's business, left out of the lock.
    #[serde(default)]
    pub servers: Vec<serde_json::Value>,
    #[serde(default)]
    pub homes: Vec<Home>,
}

impl Preset {
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| format!("Cannot read the preset {}: {e}", path.display()))?;
        let preset: Preset = serde_json::from_str(&text)
            .map_err(|e| format!("Bad preset {}: {e}", path.display()))?;
        preset.validate()?;
        Ok(preset)
    }

    #[allow(clippy::neg_cmp_op_on_partial_ord)]
    pub fn validate(&self) -> Result<(), String> {
        let bad = |m: &str| Err(format!("preset: {m}"));
        let s = &self.storeys;
        if !matches!(self.version, 1 | 2) {
            return bad(&format!("version {} is not supported (1, 2)", self.version));
        }
        if self.region_format != "blinear" {
            return bad("region_format must be blinear");
        }
        // A tall single world may squeeze height evenly (metres_per_block > 1); storeys stay 1:1.
        let squeeze_ok = self.metres_per_block == 1.0
            || (self.metres_per_block > 1.0
                && self.metres_per_block <= 10.0
                && self.storeys.first == self.storeys.last);
        if self.scale != 1.0 || !squeeze_ok {
            return bad("scale must be 1; metres_per_block 1, or 1..10 for a single-storey world");
        }
        // Vanilla -64..319, or a tall world inside the engine's range: whole sections, -2032..2031.
        let tall_ok = self.min_y % 16 == 0
            && (self.max_y + 1) % 16 == 0
            && self.min_y >= -2032
            && self.max_y <= 2031
            && self.max_y > self.min_y;
        if !(self.min_y == -64 && self.max_y == 319) && !tall_ok {
            return bad("min_y..max_y must be -64..319 or whole sections inside -2032..2031");
        }
        if !(self.min_y..=self.max_y).contains(&self.terrain_floor_y)
            || !(self.min_y..=self.max_y).contains(&s.own_bottom_y)
        {
            return bad("terrain_floor_y and own_bottom_y must be inside min_y..max_y");
        }
        if s.last < s.first || !(s.step_m.is_finite() && s.step_m >= 1.0 && s.step_m.fract() == 0.0)
        {
            return bad("storeys need first <= last and a whole step_m");
        }
        if !(s.base_m.is_finite() && s.base_m.fract() == 0.0) {
            return bad("base_m must be a whole number of metres");
        }
        if !(self.lowest_land_m < self.highest_m)
            || self.floor_of(self.lowest_land_m) < s.first
            || self.floor_of(self.highest_m) > s.last
        {
            return bad("lowest_land_m..highest_m do not fit the storeys");
        }
        if self.strip_blocks <= 0 || self.strip_blocks % 16 != 0 {
            return bad("strip_blocks must be a positive multiple of 16");
        }
        if !(-90.0..=90.0).contains(&self.origin.lat)
            || !(-180.0..=180.0).contains(&self.origin.lon)
        {
            return bad("origin is not a coordinate");
        }
        for h in &self.homes {
            if h.rx1 <= h.rx0 || h.rz1 <= h.rz0 || !(s.first..=s.last).contains(&h.k) {
                return bad(&format!("home {} is empty or names a missing storey", h.id));
            }
        }
        Ok(())
    }

    /// A world taller than vanilla's -64..319.
    pub fn is_tall(&self) -> bool {
        self.min_y != -64 || self.max_y != 319
    }

    fn floor_of(&self, h: f64) -> i32 {
        ((h - self.storeys.base_m) / self.storeys.step_m).floor() as i32
    }

    /// The storey `h` metres belongs to.
    pub fn storey_of(&self, h: f64) -> i32 {
        self.floor_of(h)
            .clamp(self.storeys.first, self.storeys.last)
    }

    /// Block Y of `h` metres in storey `k`.
    pub fn y_of(&self, h: f64, k: i32) -> f64 {
        f64::from(self.storeys.own_bottom_y)
            + (h - self.storeys.base_m - f64::from(k) * self.storeys.step_m) / self.metres_per_block
    }

    /// Blocks storey `k` sits below storey 0.
    pub fn shift(&self, k: i32) -> i32 {
        k * self.storeys.step_m as i32
    }

    /// The mapping of storey 0, in which the shared grid is stored.
    pub fn affine0(&self) -> ElevationAffine {
        ElevationAffine {
            min_height_m: self.storeys.base_m,
            blocks_per_meter: 1.0 / self.metres_per_block,
            ground_level: self.storeys.own_bottom_y,
            soft_top: None,
        }
    }

    /// Y of the sea (0 m) in storey `k`.
    pub fn sea_y(&self, k: i32) -> i32 {
        self.y_of(0.0, k).round() as i32
    }

    /// Chunk home of a height `y0` in storey 0's frame.
    pub fn home_of_y0(&self, y0: f64) -> i8 {
        let k = ((y0 - f64::from(self.storeys.own_bottom_y)) / self.storeys.step_m).floor() as i32;
        k.clamp(self.storeys.first, self.storeys.last) as i8
    }

    /// The preset's own override for the chunk, if an entry covers it.
    pub fn override_home(&self, cx: i32, cz: i32) -> Option<i8> {
        let (rx, rz) = (cx >> 5, cz >> 5);
        self.homes
            .iter()
            .find(|h| (h.rx0..h.rx1).contains(&rx) && (h.rz0..h.rz1).contains(&rz))
            .map(|h| h.k as i8)
    }

    /// Everything that decides heights, so a run with other values is refused. Server lines and
    /// `homes` are not part of it: an exported home stays, so an entry only reaches new chunks.
    pub fn hash(&self) -> String {
        use sha2::{Digest, Sha256};
        let mut p = self.clone();
        p.servers.clear();
        // Version 2 only changed how servers share the world: the same blocks.
        p.version = 1;
        p.homes.clear();
        // Decides no height.
        p.map_items = false;
        let json = serde_json::to_string(&p).unwrap_or_default();
        let digest = Sha256::digest(json.as_bytes());
        digest.iter().map(|b| format!("{b:02x}")).collect()
    }
}

/// `m2`, `m1`, `0`, `1`...
pub fn storey_name(k: i32) -> String {
    if k < 0 {
        format!("m{}", -k)
    } else {
        k.to_string()
    }
}

pub fn storey_dir(world_root: &Path, k: i32) -> PathBuf {
    world_root
        .join("dimensions")
        .join(NAMESPACE)
        .join(format!("storey_{}", storey_name(k)))
}

/// What the ground reads of a storey, in `GroundFrame`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub shift: i32,
    pub clamp: (i32, i32),
    pub affine0: ElevationAffine,
    /// Grid margin that reaches the homes of every chunk the strip covers.
    pub pad_blocks: i32,
}

/// What a run knows about its storey, in `Args::storey_run`.
#[derive(Clone, Debug)]
pub struct StoreyRun {
    pub preset: Arc<Preset>,
    pub k: i32,
    pub hash: String,
    /// `<world>/dimensions/mineplus/storey_<n>`
    pub dir: PathBuf,
    /// `<world>`, where `homes/` lives.
    pub root: PathBuf,
}

impl StoreyRun {
    pub fn frame(&self) -> Frame {
        let p = &self.preset;
        Frame {
            shift: p.shift(self.k),
            clamp: (p.terrain_floor_y - 1, p.max_y + ABOVE_CEILING),
            affine0: p.affine0(),
            pad_blocks: p.strip_blocks + 16,
        }
    }

    /// The mapping of this storey, which the manifest keeps.
    pub fn affine(&self) -> ElevationAffine {
        let mut a = self.preset.affine0();
        a.min_height_m += f64::from(self.preset.shift(self.k));
        a
    }
}

fn parse_storey(preset: &Preset, text: &str) -> Result<i32, String> {
    let k: i32 = text
        .trim()
        .parse()
        .map_err(|_| format!("--storey {text}: a number or auto"))?;
    let s = &preset.storeys;
    if (s.first..=s.last).contains(&k) {
        Ok(k)
    } else {
        Err(format!(
            "--storey {k}: the preset has {}..{}",
            s.first, s.last
        ))
    }
}

/// Resolves `--server-earth/--storey` into `args` (before the run's frame is chosen) and writes
/// the shared datapack. `--storey auto` is `run_auto`'s, not this one's.
pub fn apply(args: &mut Args, world_root: &Path) -> Result<(), String> {
    let Some(path) = args.server_earth.clone() else {
        return Ok(());
    };
    let preset = Preset::load(&path)?;
    let k = parse_storey(&preset, &args.storey)?;
    if !args.terrain() {
        return Err("--server-earth needs terrain; use a generation mode with elevation.".into());
    }
    if (args.scale - 1.0).abs() > 1e-9 || args.height_multiplier != 1.0 {
        return Err(
            "--server-earth is 1 block a metre: leave --scale and --height-multiplier out.".into(),
        );
    }
    if args.bbox.is_none() {
        return Err("--server-earth needs --bbox.".into());
    }
    let origin = (preset.origin.lat, preset.origin.lon);
    if args
        .origin
        .is_some_and(|o| (o.0 - origin.0).abs() > 1e-9 || (o.1 - origin.1).abs() > 1e-9)
    {
        return Err(format!(
            "--origin must be the preset's ({},{}).",
            origin.0, origin.1
        ));
    }
    args.origin = Some(origin);
    if preset.is_tall() {
        // Plan E style storeys: the world is the preset's range, declared by the storey pack.
        args.vanilla_height = false;
        args.disable_height_limit = true;
        args.tall_range = Some((preset.min_y, preset.max_y));
    } else {
        args.vanilla_height = true;
        args.disable_height_limit = false;
    }
    args.world_border = false;
    // Solid ground is part of the contract (stone up to the ceiling).
    args.fillground = true;
    if !preset.map_items {
        args.leave_out_map_items();
    }
    args.region_format = crate::output_args::RegionFormat::Blinear;
    // ARNIS_BLINEAR_LEVEL: the regions' zstd level (default 6, Leaf's); any level reads the same.
    if let Some(l) = std::env::var("ARNIS_BLINEAR_LEVEL")
        .ok()
        .and_then(|v| v.parse::<i32>().ok())
    {
        args.blinear_level = l.clamp(1, 22);
    }
    crate::cells::write_pack(
        world_root,
        PACK_NAME,
        "storey",
        &format!("storey_{}", storey_name(k)),
        (preset.min_y, preset.max_y),
    )?;
    SHIFT.store(preset.shift(k), Ordering::Relaxed);
    args.storey_run = Some(StoreyRun {
        hash: preset.hash(),
        dir: storey_dir(world_root, k),
        root: world_root.to_path_buf(),
        preset: Arc::new(preset),
        k,
    });
    Ok(())
}

// ---------------------------------------------------------------- homes

/// Homes of the chunks a run's grid reaches, from the preset, the exported files or the grid,
/// in that order.
#[derive(Clone, Debug, PartialEq)]
pub struct Resolved {
    pub cx0: i32,
    pub cz0: i32,
    pub w: usize,
    pub h: usize,
    pub k: Vec<i8>,
}

/// `homes/r.<rx>.<rz>.home`: 1024 bytes, int8, index `x + z * 32`, 127 unknown.
pub struct HomeFiles {
    dir: PathBuf,
    loaded: HashMap<(i32, i32), Vec<i8>>,
    /// Regions a `set` changed, the only ones `save` writes.
    dirty: HashSet<(i32, i32)>,
}

impl HomeFiles {
    pub fn new(root: &Path) -> Self {
        Self {
            dir: root.join(HOMES_DIR),
            loaded: HashMap::new(),
            dirty: HashSet::new(),
        }
    }

    fn region(&mut self, rx: i32, rz: i32) -> &mut Vec<i8> {
        let dir = &self.dir;
        self.loaded.entry((rx, rz)).or_insert_with(|| {
            match std::fs::read(dir.join(format!("r.{rx}.{rz}.home"))) {
                Ok(b) if b.len() == 1024 => b.iter().map(|&v| v as i8).collect(),
                _ => vec![UNKNOWN; 1024],
            }
        })
    }

    pub fn get(&mut self, cx: i32, cz: i32) -> i8 {
        self.region(cx >> 5, cz >> 5)[((cx & 31) + (cz & 31) * 32) as usize]
    }

    pub fn set(&mut self, cx: i32, cz: i32, k: i8) {
        self.region(cx >> 5, cz >> 5)[((cx & 31) + (cz & 31) * 32) as usize] = k;
        self.dirty.insert((cx >> 5, cz >> 5));
    }

    /// Writes every region this run touched back, each through a temporary file.
    pub fn save(&self) -> Result<(), String> {
        std::fs::create_dir_all(&self.dir).map_err(|e| format!("homes: {e}"))?;
        for &(rx, rz) in &self.dirty {
            let v = &self.loaded[&(rx, rz)];
            let bytes: Vec<u8> = v.iter().map(|&x| x as u8).collect();
            let tmp = self.dir.join(format!("r.{rx}.{rz}.home.tmp"));
            std::fs::write(&tmp, bytes).map_err(|e| format!("homes: {e}"))?;
            std::fs::rename(&tmp, self.dir.join(format!("r.{rx}.{rz}.home")))
                .map_err(|e| format!("homes: {e}"))?;
        }
        Ok(())
    }
}

/// Decides every chunk of the sampled grid: a home an earlier run exported stays for good, then
/// a `homes` entry, then the grid.
pub fn resolve(preset: &Preset, s: &HomeSamples, files: &mut HomeFiles) -> Resolved {
    let mut k = Vec::with_capacity(s.y.len());
    for j in 0..s.h {
        for i in 0..s.w {
            let (cx, cz) = (s.cx0 + i as i32, s.cz0 + j as i32);
            let home = match files.get(cx, cz) {
                UNKNOWN => preset
                    .override_home(cx, cz)
                    .unwrap_or_else(|| preset.home_of_y0(f64::from(s.y[j * s.w + i]))),
                exported => exported,
            };
            k.push(home);
        }
    }
    Resolved {
        cx0: s.cx0,
        cz0: s.cz0,
        w: s.w,
        h: s.h,
        k,
    }
}

/// Chunks `[cx0..=cx1] x [cz0..=cz1]` of the area that storey `k` writes: those with a chunk of
/// home `k` within `reach` chunks (Chebyshev).
pub fn write_set(r: &Resolved, area: (i32, i32, i32, i32), k: i32, reach: i32) -> Vec<(i32, i32)> {
    let (w, h) = (r.w + 1, r.h + 1);
    // prefix[(j) * w + i] = homes in chunks [0, i) x [0, j)
    let mut prefix = vec![0i32; w * h];
    for j in 0..r.h {
        let mut row = 0;
        for i in 0..r.w {
            row += i32::from(i32::from(r.k[j * r.w + i]) == k);
            prefix[(j + 1) * w + i + 1] = prefix[j * w + i + 1] + row;
        }
    }
    let at = |i: i32, j: i32| prefix[j as usize * w + i as usize];
    let mut out = Vec::new();
    for cz in area.1..=area.3 {
        for cx in area.0..=area.2 {
            let i0 = (cx - reach - r.cx0).clamp(0, r.w as i32);
            let i1 = (cx + reach + 1 - r.cx0).clamp(0, r.w as i32);
            let j0 = (cz - reach - r.cz0).clamp(0, r.h as i32);
            let j1 = (cz + reach + 1 - r.cz0).clamp(0, r.h as i32);
            if i1 > i0 && j1 > j0 && at(i1, j1) - at(i0, j1) - at(i1, j0) + at(i0, j0) > 0 {
                out.push((cx, cz));
            }
        }
    }
    out
}

/// Chunks a run writes.
pub struct WriteMask {
    chunks: HashSet<(i32, i32)>,
    regions: HashSet<(i32, i32)>,
}

impl WriteMask {
    pub fn new(chunks: &[(i32, i32)]) -> Self {
        Self {
            regions: chunks.iter().map(|&(x, z)| (x >> 5, z >> 5)).collect(),
            chunks: chunks.iter().copied().collect(),
        }
    }
}

static MASK: OnceLock<WriteMask> = OnceLock::new();

/// A halo run's edge: the chunks of the neighbouring pieces its halo built (home or strip of this
/// storey, as the neighbour's own run would write them), the folder they go to and the block rect
/// of the own area plus the halo. Written after the own regions, as `edge/storey_<k>/`.
pub struct Edge {
    pub mask: WriteMask,
    pub dir: PathBuf,
    pub rect: [i32; 4],
}
static EDGE: OnceLock<Edge> = OnceLock::new();

pub fn edge() -> Option<&'static Edge> {
    EDGE.get()
}

/// Whether this chunk is part of the run's edge output.
pub fn edge_writes_chunk(cx: i32, cz: i32) -> bool {
    EDGE.get()
        .is_some_and(|e| e.mask.chunks.contains(&(cx, cz)))
}

/// Whether any edge chunk lies in this region.
pub fn edge_touches_region(rx: i32, rz: i32) -> bool {
    EDGE.get()
        .is_some_and(|e| e.mask.regions.contains(&(rx, rz)))
}
static SHIFT: AtomicI32 = AtomicI32::new(0);

/// Blocks this run's storey sits below storey 0, for noise that follows the height of the Earth.
pub fn shift() -> i32 {
    SHIFT.load(Ordering::Relaxed)
}

/// Whether the run writes this chunk (every chunk, outside a storey run).
pub fn writes_chunk(cx: i32, cz: i32) -> bool {
    MASK.get().is_none_or(|m| m.chunks.contains(&(cx, cz)))
}

/// The part of a rectangle of blocks, all ends in it, that lies within `reach` blocks of a chunk
/// the run writes, as a rectangle; `None` where nothing is near.
pub fn near_written(
    (min_x, max_x, min_z, max_z): (i32, i32, i32, i32),
    reach: i32,
) -> Option<(i32, i32, i32, i32)> {
    if MASK.get().is_none() {
        return Some((min_x, max_x, min_z, max_z));
    }
    let mut near: Option<(i32, i32, i32, i32)> = None;
    for cx in (min_x - reach) >> 4..=(max_x + reach) >> 4 {
        for cz in (min_z - reach) >> 4..=(max_z + reach) >> 4 {
            if writes_chunk(cx, cz) {
                let n = near.unwrap_or((i32::MAX, i32::MIN, i32::MAX, i32::MIN));
                near = Some((
                    n.0.min(cx * 16 - reach),
                    n.1.max(cx * 16 + 15 + reach),
                    n.2.min(cz * 16 - reach),
                    n.3.max(cz * 16 + 15 + reach),
                ));
            }
        }
    }
    near.map(|n| {
        (
            min_x.max(n.0),
            max_x.min(n.1),
            min_z.max(n.2),
            max_z.min(n.3),
        )
    })
}

/// Whether this process is a storey run (Server Earth): every piece it owns must get a region
/// file, even one that is all water, or the coordinator can never open that piece.
pub fn is_run() -> bool {
    MASK.get().is_some()
}

/// Whether the run writes any chunk of this region, so an empty one gets no file.
pub fn touches_region(rx: i32, rz: i32) -> bool {
    MASK.get().is_none_or(|m| m.regions.contains(&(rx, rz)))
}

/// What a run found out about the chunks it owns.
#[derive(Debug, Default, PartialEq)]
pub struct Plan {
    pub area_chunks: usize,
    pub home: usize,
    pub strip: usize,
    pub written: usize,
    pub exported: usize,
}

/// Decides the chunks storey `run.k` writes from the grid `ground` sampled, exports the homes
/// of the area and arms the write mask. Fails when the grid has no samples (an area too large
/// for one cell per block).
/// `own` is the part of the area a run with a halo writes; only its chunks are planned.
pub fn plan(
    run: &StoreyRun,
    ground: &crate::ground::Ground,
    own: Option<[i32; 4]>,
    halo: i32,
    edge_blocks: i32,
) -> Result<Plan, String> {
    let (full, samples) = ground.storey_area().ok_or(
        "this area is too large for exact chunk homes (the elevation grid is thinned); build it in smaller pieces",
    )?;
    let rect = match own {
        Some([x0, z0, x1, z1]) => (
            full.0.max(x0),
            full.1.max(z0),
            full.2.min(x1),
            full.3.min(z1),
        ),
        None => full,
    };
    let mut files = HomeFiles::new(&run.root);
    let resolved = resolve(&run.preset, samples, &mut files);
    let area = (rect.0 >> 4, rect.1 >> 4, rect.2 >> 4, rect.3 >> 4);
    let write = write_set(&resolved, area, run.k, run.preset.strip_blocks / 16);
    let at = |cx: i32, cz: i32| {
        resolved.k[(cz - resolved.cz0) as usize * resolved.w + (cx - resolved.cx0) as usize]
    };
    let mut plan = Plan {
        area_chunks: ((area.2 - area.0 + 1) * (area.3 - area.1 + 1)) as usize,
        written: write.len(),
        ..Plan::default()
    };
    for &(cx, cz) in &write {
        if i32::from(at(cx, cz)) == run.k {
            plan.home += 1;
        }
    }
    plan.strip = plan.written - plan.home;
    for cz in area.1..=area.3 {
        for cx in area.0..=area.2 {
            if (cx - resolved.cx0) >= 0
                && (cz - resolved.cz0) >= 0
                && ((cx - resolved.cx0) as usize) < resolved.w
                && ((cz - resolved.cz0) as usize) < resolved.h
            {
                files.set(cx, cz, at(cx, cz));
                plan.exported += 1;
            }
        }
    }
    files.save()?;
    // ponytail: one mask per process; `auto` runs a process per storey.
    let _ = MASK.set(WriteMask::new(&write));
    // The edge: what this storey writes in the halo ring around the own area, corners included.
    let e = edge_blocks.min(halo);
    if let (Some([x0, z0, x1, z1]), true) = (own, e > 0) {
        let r = (
            full.0.max(x0 - e),
            full.1.max(z0 - e),
            full.2.min(x1 + e),
            full.3.min(z1 + e),
        );
        let ring = write_set(
            &resolved,
            (r.0 >> 4, r.1 >> 4, r.2 >> 4, r.3 >> 4),
            run.k,
            run.preset.strip_blocks / 16,
        );
        let own_c = (x0 >> 4, z0 >> 4, x1 >> 4, z1 >> 4);
        let edge: Vec<(i32, i32)> = ring
            .into_iter()
            .filter(|&(cx, cz)| {
                !(own_c.0..=own_c.2).contains(&cx) || !(own_c.1..=own_c.3).contains(&cz)
            })
            .collect();
        if !edge.is_empty() {
            let _ = EDGE.set(Edge {
                mask: WriteMask::new(&edge),
                dir: run
                    .root
                    .join("edge")
                    .join(format!("storey_{}", storey_name(run.k))),
                rect: [r.0, r.1, r.2, r.3],
            });
        }
    }
    Ok(plan)
}

// ---------------------------------------------------------------- columns

/// Columns whose ground is outside the visible range, which keep nothing but their own ground.
pub struct Hidden {
    x0: i32,
    z0: i32,
    w: usize,
    bits: Vec<bool>,
}

impl Hidden {
    pub fn new(x0: i32, z0: i32, w: usize, bits: Vec<bool>) -> Self {
        Self { x0, z0, w, bits }
    }

    pub fn contains(&self, x: i32, z: i32) -> bool {
        let (i, j) = (x - self.x0, z - self.z0);
        i >= 0
            && j >= 0
            && (i as usize) < self.w
            && self
                .bits
                .get(j as usize * self.w + i as usize)
                .copied()
                .unwrap_or(false)
    }
}

static HIDDEN: OnceLock<Hidden> = OnceLock::new();
/// Layer worlds: void columns, and the kept columns beside them (the bedrock skin).
static LAYER: OnceLock<(Hidden, Hidden)> = OnceLock::new();

/// Void and skin columns of a layer: kept are the columns in `lo..=hi`, and higher ground
/// within `edge` blocks sideways of them, so a cliff keeps ground at its wall.
fn cut_layer(
    level: &[i16],
    w: usize,
    h: usize,
    lo: i32,
    hi: i32,
    edge: i32,
) -> (Vec<bool>, Vec<bool>) {
    // In-band columns within `r`, as a prefix sum.
    let near = |bits: &dyn Fn(usize) -> bool, r: usize| {
        let mut sum = vec![0u32; (w + 1) * (h + 1)];
        for j in 0..h {
            let mut row = 0;
            for i in 0..w {
                row += u32::from(bits(j * w + i));
                sum[(j + 1) * (w + 1) + i + 1] = sum[j * (w + 1) + i + 1] + row;
            }
        }
        let mut out = vec![false; w * h];
        for j in 0..h {
            for i in 0..w {
                let (a, b) = (i.saturating_sub(r), (i + r + 1).min(w));
                let (c, d) = (j.saturating_sub(r), (j + r + 1).min(h));
                let at = |x: usize, y: usize| i64::from(sum[y * (w + 1) + x]);
                out[j * w + i] = at(b, d) - at(a, d) - at(b, c) + at(a, c) > 0;
            }
        }
        out
    };
    let band = |i: usize| (lo..=hi).contains(&i32::from(level[i]));
    let wide = near(&band, edge as usize);
    let void: Vec<bool> = (0..w * h)
        .map(|i| !band(i) && !(wide[i] && i32::from(level[i]) > hi))
        .collect();
    let beside = near(&|i| void[i], 1);
    let skin = (0..w * h).map(|i| !void[i] && beside[i]).collect();
    (void, skin)
}

/// Whether a layer world keeps nothing in this column.
#[inline]
pub fn void(x: i32, z: i32) -> bool {
    ACTIVE.load(Ordering::Relaxed) && LAYER.get().is_some_and(|l| l.0.contains(x, z))
}

/// Whether the column is the last one before the void.
#[inline]
pub fn skin(x: i32, z: i32) -> bool {
    ACTIVE.load(Ordering::Relaxed) && LAYER.get().is_some_and(|l| l.1.contains(x, z))
}

/// Whether any column of the chunk is void or skin.
pub fn cut_chunk(cx: i32, cz: i32) -> bool {
    LAYER.get().is_some()
        && (0..256).any(|i| {
            let (x, z) = (cx * 16 + i % 16, cz * 16 + i / 16);
            void(x, z) || skin(x, z)
        })
}
static ACTIVE: AtomicBool = AtomicBool::new(false);

thread_local! {
    static GROUND_PHASE: Cell<bool> = const { Cell::new(false) };
}

/// While alive, this thread writes ground columns, which `hidden` lets through.
pub struct GroundPhase;

impl GroundPhase {
    pub fn enter() -> Self {
        GROUND_PHASE.with(|g| g.set(true));
        Self
    }
}

impl Drop for GroundPhase {
    fn drop(&mut self) {
        GROUND_PHASE.with(|g| g.set(false));
    }
}

/// Marks the columns of `rect` (`min_x, min_z, max_x, max_z`) whose ground is outside the
/// visible range of `run`. `level(x, z)` is the clamped ground Y.
pub fn arm_hidden(
    run: &StoreyRun,
    rect: (i32, i32, i32, i32),
    level: impl Fn(i32, i32) -> i32 + Sync,
) {
    use rayon::prelude::*;
    let (lo, hi) = (run.preset.terrain_floor_y, run.preset.max_y);
    let w = (rect.2 - rect.0 + 1) as usize;
    let bits: Vec<bool> = (rect.1..=rect.3)
        .into_par_iter()
        .flat_map_iter(|z| {
            let level = &level;
            (rect.0..=rect.2).map(move |x| !(lo..=hi).contains(&level(x, z)))
        })
        .collect();
    if let Some(edge) = run.preset.layer_edge {
        let p = &run.preset;
        let (blo, bhi) = (
            (p.storeys.own_bottom_y - edge).max(lo),
            p.storeys.own_bottom_y + p.storeys.step_m as i32 + edge - 1,
        );
        let h = (rect.3 - rect.1 + 1) as usize;
        let levels: Vec<i16> = (rect.1..=rect.3)
            .into_par_iter()
            .flat_map_iter(|z| {
                let level = &level;
                (rect.0..=rect.2).map(move |x| level(x, z) as i16)
            })
            .collect();
        let cut = cut_layer(&levels, w, h, blo, bhi, edge);
        let mut raw = Vec::new();
        for v in [rect.0, rect.1, w as i32, h as i32] {
            raw.extend(v.to_le_bytes());
        }
        for v in &levels {
            raw.extend(v.to_le_bytes());
        }
        let _ = std::fs::write(
            run.root.join(format!("layer_{}.bin", storey_name(run.k))),
            raw,
        );
        let _ = LAYER.set((
            Hidden::new(rect.0, rect.1, w, cut.0),
            Hidden::new(rect.0, rect.1, w, cut.1),
        ));
    }
    let _ = HIDDEN.set(Hidden::new(rect.0, rect.1, w, bits));
    ACTIVE.store(true, Ordering::Release);
}

/// Whether an object write at this column is dropped: its ground is out of range and the
/// caller is not the ground itself.
#[inline]
pub fn hidden(x: i32, z: i32) -> bool {
    if void(x, z) {
        return true;
    }
    ACTIVE.load(Ordering::Relaxed)
        && !GROUND_PHASE.with(Cell::get)
        && HIDDEN.get().is_some_and(|h| h.contains(x, z))
}

/// A column whose ground is below the visible range: ragged bedrock floor, stone up to one
/// `white_stained_glass` just under the lowest visible Y, and the sea over it where the storey
/// has one.
pub fn write_cloud(
    editor: &mut crate::world_editor::WorldEditor,
    run: &StoreyRun,
    x: i32,
    z: i32,
    seed: u64,
    sea: bool,
) {
    use crate::block_definitions::{BEDROCK, STONE, WATER, WHITE_STAINED_GLASS};
    use crate::world_editor::common::{bedrock_at, BEDROCK_LAYERS};
    let floor = run.preset.min_y;
    let glass = run.preset.terrain_floor_y - 1;
    // Stone all the way up to the glass, the ragged bedrock floor over its bottom layers.
    editor.fill_column_absolute(STONE, x, z, floor + 1, glass - 1, true);
    for dy in 0..BEDROCK_LAYERS {
        if dy == 0 || bedrock_at(seed, x, z, dy) {
            editor.set_block_absolute(BEDROCK, x, floor + dy, z, None, Some(&[BEDROCK]));
        }
    }
    editor.set_block_absolute(WHITE_STAINED_GLASS, x, glass, z, None, None);
    let top = run.preset.sea_y(run.k).min(run.preset.max_y);
    if sea && top > glass {
        editor.fill_column_absolute(WATER, x, z, glass + 1, top, true);
    }
}

// ---------------------------------------------------------------- auto

/// `--storey auto`: one child process per storey the area may need, the same command line
/// (`raw`, without the program) with `--storey n`. A storey with nothing to write ends early and
/// leaves no folder.
pub fn run_auto(args: &Args, raw: &[String]) -> Result<(), String> {
    let path = args
        .server_earth
        .as_ref()
        .ok_or("--storey auto needs --server-earth")?;
    let preset = Preset::load(path)?;
    let bbox = args.bbox.ok_or("--server-earth needs --bbox.")?;
    // Past the area by the strip, a little more for the thinned probe.
    let metres = f64::from(preset.strip_blocks) + 64.0;
    let dlat = metres / 111_320.0;
    let dlon = metres
        / (111_320.0
            * ((bbox.min().lat() + bbox.max().lat()) / 2.0)
                .to_radians()
                .cos()
                .max(0.01));
    let wide = crate::coordinate_system::geographic::LLBBox::new(
        (bbox.min().lat() - dlat).max(-85.0),
        (bbox.min().lng() - dlon).max(-180.0),
        (bbox.max().lat() + dlat).min(85.0),
        (bbox.max().lng() + dlon).min(180.0),
    )?;
    let (lo, hi) = crate::elevation::height_range_m(&wide, args.aws_only_elevation)
        .map_err(|e| format!("elevation probe: {e}"))?;
    // A summit or a pit the coarse grid missed is some metres off.
    let (klo, khi) = (preset.storey_of(lo - 20.0), preset.storey_of(hi + 20.0));
    println!("Storey auto: heights {lo:.0}..{hi:.0} m, trying storeys {klo}..{khi}.");
    let mut rest = Vec::new();
    let mut it = raw.iter();
    while let Some(a) = it.next() {
        if a == "--storey" {
            it.next();
        } else if !a.starts_with("--storey=") {
            rest.push(a.clone());
        }
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut failed = Vec::new();
    for k in klo..=khi {
        println!("=== storey {k} ===");
        let status = std::process::Command::new(&exe)
            .args(&rest)
            .arg(format!("--storey={k}"))
            .status()
            .map_err(|e| format!("cannot start storey {k}: {e}"))?;
        if !status.success() {
            failed.push(k);
        }
    }
    if failed.is_empty() {
        Ok(())
    } else {
        Err(format!("storeys {failed:?} failed"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layer_cut_keeps_band_and_cliff_edge() {
        // 40 wide: 10 of low ground, a cliff to far above the band, 4 of ground below it.
        let level: Vec<i16> = (0..40)
            .map(|i| {
                if i < 4 {
                    -61
                } else if i < 10 {
                    0
                } else {
                    330
                }
            })
            .collect();
        let (void, skin) = cut_layer(&level, 40, 1, -60, 259, 16);
        assert!(
            void[..4].iter().all(|v| *v)
                && !void[4..26].iter().any(|v| *v)
                && void[26..].iter().all(|v| *v)
        );
        assert_eq!((0..40).filter(|i| skin[*i]).collect::<Vec<_>>(), [4, 25]);
    }

    fn preset() -> Preset {
        let text = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../mineplus_hardcore/earth/earth.json"
        ))
        .unwrap_or_else(|_| EARTH.to_string());
        serde_json::from_str(&text).unwrap()
    }

    const EARTH: &str = r#"{"version":1,"name":"server-earth","origin":{"lat":54.633,"lon":9.933},
      "earth_radius":6371000,"scale":1.0,"metres_per_block":1.0,
      "storeys":{"first":-2,"last":37,"step_m":236,"base_m":-30,"own_bottom_y":0},
      "lowest_land_m":-430,"highest_m":8849,"min_y":-64,"max_y":319,"terrain_floor_y":-56,
      "strip_blocks":192,"cross_blocks":32,"preload_blocks":128,"region_format":"blinear",
      "servers":[{"name":"earth-1","lon_from":-180,"lon_to":-30}],"homes":[]}"#;

    #[test]
    fn the_shipped_preset_is_valid() {
        let p: Preset = serde_json::from_str(EARTH).unwrap();
        p.validate().unwrap();
        assert_eq!(p.sea_y(0), 30);
        assert_eq!(storey_name(-2), "m2");
        assert_eq!(storey_name(0), "0");
        assert_eq!(preset().hash(), p.hash());
    }

    /// The one-world preset (contract pack, option U): valid, sea at Y -1769, Everest at 1997.
    #[test]
    fn the_one_world_preset_is_valid() {
        let text = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../out/oneworld/contract/earth.json"
        ));
        let Ok(text) = text else { return };
        let p: Preset = serde_json::from_str(&text).unwrap();
        p.validate().unwrap();
        assert!(p.is_tall());
        assert_eq!(p.sea_y(0), -1769);
        assert_eq!(p.y_of(-430.0, 0).round() as i32, -1952);
        assert_eq!(p.y_of(8849.0, 0).round() as i32, 1997);
        assert_eq!(p.storey_of(8849.0), 0);
    }

    #[test]
    fn every_metre_has_one_storey_and_y_is_continuous_across_lines() {
        let p = preset();
        let s = &p.storeys;
        for m in -430..=8849 {
            let h = f64::from(m);
            let k = p.storey_of(h);
            let y = p.y_of(h, k);
            assert!((0.0..s.step_m).contains(&y), "{m} m: y {y} in storey {k}");
            // exactly one storey puts it in [0, step)
            let fits = (s.first..=s.last)
                .filter(|&j| (0.0..s.step_m).contains(&p.y_of(h, j)))
                .count();
            assert_eq!(fits, 1, "{m} m");
            // moving a point between storeys: y_b = y_a + step * (a - b)
            for j in [k - 1, k + 1] {
                assert_eq!(p.y_of(h, j), y + s.step_m * f64::from(k - j));
            }
            // the same height is the same stored value whatever the storey: shift is exact
            assert_eq!(p.y_of(h, k), p.y_of(h, 0) - f64::from(p.shift(k)));
        }
        // the lines: 206 m is the first metre of storey 1, y 0, one block over y 235 of storey 0
        assert_eq!(p.storey_of(205.999), 0);
        assert_eq!(p.storey_of(206.0), 1);
        assert_eq!(p.y_of(206.0, 1), 0.0);
        assert_eq!(p.y_of(206.0, 0), 236.0);
        assert_eq!(p.storey_of(-31.0), -1);
        assert_eq!(p.home_of_y0(p.y_of(206.0, 0)), 1);
        assert_eq!(p.home_of_y0(235.999), 0);
        assert_eq!(p.storey_of(-1.0e9), -2);
        assert_eq!(p.storey_of(1.0e9), 37);
    }

    #[test]
    fn the_preset_lock_ignores_servers_and_homes_and_catches_everything_else() {
        let p = preset();
        let mut q = p.clone();
        q.servers.clear();
        assert_eq!(p.hash(), q.hash());
        q.storeys.base_m = -29.0;
        assert_ne!(p.hash(), q.hash());
        let mut q = p.clone();
        q.homes.push(Home {
            id: 1.into(),
            name: "x".into(),
            rx0: 0,
            rz0: 0,
            rx1: 1,
            rz1: 1,
            k: 3,
            server: None,
        });
        assert_eq!(p.hash(), q.hash());
        q.storeys.last = 20; // Everest no longer fits
        assert!(q.validate().is_err());
    }

    #[test]
    fn a_bad_preset_is_refused() {
        let mut p = preset();
        p.scale = 2.0;
        assert!(p.validate().is_err());
        let mut p = preset();
        p.storeys.step_m = 100.0; // the top no longer fits
        assert!(p.validate().is_err());
        let mut p = preset();
        p.homes.push(Home {
            id: 1.into(),
            name: 1.into(),
            rx0: 2,
            rz0: 0,
            rx1: 2,
            rz1: 1,
            k: 0,
            server: None,
        });
        assert!(p.validate().is_err());
    }

    #[test]
    fn an_exported_home_beats_an_entry_and_an_entry_beats_the_grid() {
        let mut p = preset();
        p.homes.push(Home {
            id: 1.into(),
            name: 1.into(),
            rx0: 0,
            rz0: 0,
            rx1: 1,
            rz1: 1,
            k: 5,
            server: None,
        });
        // chunks 0..64 x 0..32 of storey 0 ground (y0 100), chunk (40, 3) is in region 1: grid says 0
        let s = HomeSamples {
            cx0: 0,
            cz0: 0,
            w: 64,
            h: 32,
            y: vec![100.0; 64 * 32],
        };
        let dir = std::env::temp_dir().join(format!("arnis_homes_{}", std::process::id()));
        let _ = std::fs::remove_file(dir.join("homes").join("r.1.0.home"));
        let mut files = HomeFiles::new(&dir);
        files.set(40, 3, 2); // exported earlier
        files.set(41, 3, 9);
        let r = resolve(&p, &s, &mut files);
        let at = |cx: usize, cz: usize| r.k[cz * 64 + cx];
        assert_eq!(at(3, 3), 5, "entry covers region (0,0)");
        assert_eq!(at(40, 3), 2, "an exported home wins over the grid");
        assert_eq!(at(50, 3), 0, "the grid decides the rest");
        // what was built keeps its home
        files.set(3, 3, 7);
        assert_eq!(resolve(&p, &s, &mut files).k[3 * 64 + 3], 7);
    }

    #[test]
    fn homes_files_merge_across_runs() {
        let dir = std::env::temp_dir().join(format!("arnis_homes_m_{}", std::process::id()));
        let _ = std::fs::remove_file(dir.join("homes").join("r.-1.0.home"));
        let mut a = HomeFiles::new(&dir);
        a.set(-1, 0, 4);
        a.save().unwrap();
        let mut b = HomeFiles::new(&dir);
        assert_eq!(b.get(-1, 0), 4);
        assert_eq!(b.get(-2, 0), UNKNOWN);
        b.set(-2, 0, -2);
        b.save().unwrap();
        let mut c = HomeFiles::new(&dir);
        assert_eq!((c.get(-1, 0), c.get(-2, 0), c.get(-3, 0)), (4, -2, UNKNOWN));
        assert_eq!(
            std::fs::read(dir.join("homes").join("r.-1.0.home"))
                .unwrap()
                .len(),
            1024
        );
    }

    #[test]
    fn the_write_mask_is_homes_plus_sixteen_chunks_and_nothing_else() {
        // 100 x 1 chunks: chunks 40..60 are home 1, the rest 0
        let k: Vec<i8> = (0..100).map(|x| i8::from((40..60).contains(&x))).collect();
        let r = Resolved {
            cx0: 0,
            cz0: 0,
            w: 100,
            h: 1,
            k,
        };
        let one = write_set(&r, (0, 0, 99, 0), 1, 16);
        assert_eq!(one.iter().map(|c| c.0).min(), Some(24));
        assert_eq!(one.iter().map(|c| c.0).max(), Some(75));
        assert_eq!(one.len(), 52);
        let zero = write_set(&r, (0, 0, 99, 0), 0, 16);
        assert_eq!(
            zero.len(),
            100,
            "every chunk is within 16 of a chunk homed in 0"
        );
        // a 2D neighbour counts diagonally, one 17 chunks away does not
        let mut k = vec![0i8; 40 * 40];
        k[20 * 40 + 20] = 3;
        let r = Resolved {
            cx0: 0,
            cz0: 0,
            w: 40,
            h: 40,
            k,
        };
        let w = write_set(&r, (0, 0, 39, 39), 3, 16);
        assert_eq!(w.len(), 33 * 33);
        assert!(w.contains(&(4, 4)) && w.contains(&(36, 36)));
        assert!(!w.contains(&(3, 20)) && !w.contains(&(20, 37)));
        // a storey nobody is home in writes nothing, and the mask says no region is touched
        assert!(write_set(&r, (0, 0, 39, 39), 9, 16).is_empty());
        let m = WriteMask::new(&[(33, 0), (-1, -1)]);
        assert!(
            m.chunks.contains(&(33, 0))
                && m.regions.contains(&(1, 0))
                && m.regions.contains(&(-1, -1))
        );
        assert!(!m.regions.contains(&(0, 0)));
    }

    #[test]
    fn column_clamps_keep_the_range_and_are_shift_exact() {
        // a Ground built on y0 = 300, in storeys 0 (y 300: above), 1 (y 64) and 2 (y -172: cloud)
        let p = preset();
        let low = p.terrain_floor_y - 1;
        let high = p.max_y + ABOVE_CEILING;
        for (k, want) in [(0, 300), (1, 64), (2, low)] {
            let y = (300 - p.shift(k)).clamp(low, high);
            assert_eq!(y, want);
        }
        // hidden: -57 and 320+ are out, -56 and 319 are in
        let h = Hidden::new(10, 20, 2, vec![true, false, false, true]);
        assert!(h.contains(10, 20) && !h.contains(11, 20) && h.contains(11, 21));
        assert!(!h.contains(9, 20) && !h.contains(10, 22));
    }
}
