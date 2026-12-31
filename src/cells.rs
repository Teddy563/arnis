//! "Cells" world type: a One World whose every run is one cell of the Mineplus world grid.
//!
//! A cell is a rectangle of regions with its own dimension folder
//! `<world>/dimensions/mineplus/cell_<id>/`, vanilla build height (Y -64..319) and its own
//! metre-to-Y mapping `y(h) = floor_y + (h - min_m) / squeeze` for terrain only. See NOTES-a4.md
//! for the file formats.

use crate::elevation::ElevationAffine;
use crate::world_utils;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const NAMESPACE: &str = "mineplus";
/// Blocks generated beyond each cell edge with the cell's own mapping: half a region.
pub const BAND_BLOCKS: i32 = 256;
/// Block (0, 0) of the Mineplus world: Arnis, Germany.
pub const DEFAULT_ORIGIN: (f64, f64) = (54.633, 9.933);
const REGION: i32 = 512;
const VANILLA_MIN_Y: i32 = -64;
const VANILLA_MAX_Y: i32 = 319;
pub const EDGE_FILE: &str = "edge_ground.bin";
pub const CELL_FILE: &str = "cell.json";
const EDGE_UNKNOWN: i16 = i16::MIN;
const EDGE_MAGIC: &[u8; 4] = b"EGND";
const PACK_NAME: &str = "mineplus_cells";

/// One row of the catalogue (`tools/out/cells.json`). Regions are `[rx0, rx1) x [rz0, rz1)`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(try_from = "CellRaw")]
pub struct Cell {
    pub id: String,
    pub rx0: i32,
    pub rz0: i32,
    pub rx1: i32,
    pub rz1: i32,
    pub floor_y: i32,
    pub min_m: f64,
    pub max_m: f64,
    pub squeeze: f64,
}

fn id_string<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    match serde_json::Value::deserialize(d)? {
        serde_json::Value::String(s) => Ok(s),
        serde_json::Value::Number(n) => Ok(n.to_string()),
        v => Err(serde::de::Error::custom(format!(
            "cell id must be text or a number, got {v}"
        ))),
    }
}

/// Accepts `rx0..rz1` (end-exclusive) or the `tools/cells.py` form
/// `region_x: [first, last]`, `region_z: [first, last]` (inclusive).
#[derive(Deserialize)]
struct CellRaw {
    #[serde(deserialize_with = "id_string")]
    id: String,
    rx0: Option<i32>,
    rz0: Option<i32>,
    rx1: Option<i32>,
    rz1: Option<i32>,
    region_x: Option<[i32; 2]>,
    region_z: Option<[i32; 2]>,
    floor_y: i32,
    min_m: f64,
    max_m: f64,
    squeeze: f64,
}

impl TryFrom<CellRaw> for Cell {
    type Error = String;
    fn try_from(r: CellRaw) -> Result<Self, String> {
        let (rx0, rx1, rz0, rz1) = match (r.region_x, r.region_z, r.rx0, r.rx1, r.rz0, r.rz1) {
            (Some(x), Some(z), ..) => (x[0], x[1] + 1, z[0], z[1] + 1),
            (_, _, Some(a), Some(b), Some(c), Some(d)) => (a, b, c, d),
            _ => {
                return Err(format!(
                    "cell {}: needs rx0/rz0/rx1/rz1 or region_x/region_z",
                    r.id
                ))
            }
        };
        Ok(Cell {
            id: r.id,
            rx0,
            rz0,
            rx1,
            rz1,
            floor_y: r.floor_y,
            min_m: r.min_m,
            max_m: r.max_m,
            squeeze: r.squeeze,
        })
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Catalogue {
    List(Vec<Cell>),
    Wrapped { cells: Vec<Cell> },
}

/// What a run knows about its cell, in `Args::cell_run`.
#[derive(Clone, Debug)]
pub struct CellRun {
    pub cell: Cell,
    /// `<world>/dimensions/mineplus/cell_<id>`
    pub dir: PathBuf,
}

pub fn load(path: &Path) -> Result<Vec<Cell>, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("Cannot read the cell catalogue {}: {e}", path.display()))?;
    let cat: Catalogue = serde_json::from_str(&text)
        .map_err(|e| format!("Bad cell catalogue {}: {e}", path.display()))?;
    Ok(match cat {
        Catalogue::List(c) | Catalogue::Wrapped { cells: c } => c,
    })
}

impl Cell {
    pub fn validate(&self) -> Result<(), String> {
        let id_ok = !self.id.is_empty()
            && self
                .id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-');
        if !id_ok {
            return Err(format!(
                "cell id '{}' must be lowercase letters, digits, _ or -",
                self.id
            ));
        }
        if self.rx1 <= self.rx0 || self.rz1 <= self.rz0 {
            return Err(format!("cell {}: empty region range", self.id));
        }
        if !(self.squeeze.is_finite()
            && self.squeeze > 0.0
            && self.min_m.is_finite()
            && self.max_m.is_finite())
        {
            return Err(format!("cell {}: bad min_m/max_m/squeeze", self.id));
        }
        if !(VANILLA_MIN_Y..=VANILLA_MAX_Y).contains(&self.floor_y) {
            return Err(format!(
                "cell {}: floor_y {} outside the vanilla height",
                self.id, self.floor_y
            ));
        }
        let top = self.y_for_metres(self.max_m);
        if top > f64::from(VANILLA_MAX_Y) {
            return Err(format!(
                "cell {}: highest ground would be Y {top:.0}, above {VANILLA_MAX_Y}",
                self.id
            ));
        }
        Ok(())
    }

    pub fn affine(&self) -> ElevationAffine {
        ElevationAffine {
            min_height_m: self.min_m,
            blocks_per_meter: 1.0 / self.squeeze,
            ground_level: self.floor_y,
            soft_top: None,
        }
    }

    pub fn y_for_metres(&self, h: f64) -> f64 {
        self.affine().y_for_metres(h)
    }

    /// Y of the ground at sea level: `y(0)`.
    pub fn sea_y(&self) -> i32 {
        self.y_for_metres(0.0).round() as i32
    }

    /// Exact cell columns, inclusive: `(x0, z0, x1, z1)`.
    pub fn block_rect(&self) -> (i32, i32, i32, i32) {
        (
            self.rx0 * REGION,
            self.rz0 * REGION,
            self.rx1 * REGION - 1,
            self.rz1 * REGION - 1,
        )
    }

    /// The cell plus the edge band on every side, inclusive.
    pub fn band_rect(&self) -> (i32, i32, i32, i32) {
        let (x0, z0, x1, z1) = self.block_rect();
        (
            x0 - BAND_BLOCKS,
            z0 - BAND_BLOCKS,
            x1 + BAND_BLOCKS,
            z1 + BAND_BLOCKS,
        )
    }
}

pub fn cell_dir(world_root: &Path, id: &str) -> PathBuf {
    world_root
        .join("dimensions")
        .join(NAMESPACE)
        .join(format!("cell_{id}"))
}

/// `cell.json` for the server: the exact edge, the mapping and where things are.
fn write_cell_json(run: &CellRun) -> Result<(), String> {
    let c = &run.cell;
    let (x0, z0, x1, z1) = c.block_rect();
    let json = serde_json::json!({
        "id": c.id,
        "dimension": format!("{NAMESPACE}:cell_{}", c.id),
        "regions": { "rx0": c.rx0, "rz0": c.rz0, "rx1": c.rx1, "rz1": c.rz1 },
        "border": { "x0": x0, "z0": z0, "x1": x1, "z1": z1,
            "center_x": f64::from(x0 + x1 + 1) / 2.0, "center_z": f64::from(z0 + z1 + 1) / 2.0,
            "size_x": x1 - x0 + 1, "size_z": z1 - z0 + 1 },
        "band_blocks": BAND_BLOCKS,
        "floor_y": c.floor_y, "min_m": c.min_m, "max_m": c.max_m, "squeeze": c.squeeze,
        "sea_y": c.sea_y(),
        "min_y": VANILLA_MIN_Y, "max_y": VANILLA_MAX_Y,
        "edge_ground": EDGE_FILE,
    });
    std::fs::create_dir_all(&run.dir).map_err(|e| e.to_string())?;
    std::fs::write(
        run.dir.join(CELL_FILE),
        serde_json::to_vec_pretty(&json).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("Failed to write {CELL_FILE}: {e}"))
}

/// The shared pack `<world>/datapacks/<pack>`: a vanilla-height dimension type `mineplus:<type_name>`
/// and the void dimension `mineplus:<dim_name>` of that type. Returns the pack's folder.
pub(crate) fn write_pack(
    world_root: &Path,
    pack: &str,
    type_name: &str,
    dim_name: &str,
    range: (i32, i32),
) -> Result<PathBuf, String> {
    const PACK_MCMETA: &[u8] = include_bytes!("../assets/minecraft/datapack_tall/pack.mcmeta");
    const TYPES: [(&str, &[u8]); 3] = [
        (
            "",
            include_bytes!(
                "../assets/minecraft/datapack_tall/data/minecraft/dimension_type/overworld.json"
            ),
        ),
        (
            "overlay_attributes",
            include_bytes!(
                "../assets/minecraft/datapack_tall/overlay_attributes/data/minecraft/dimension_type/overworld.json"
            ),
        ),
        (
            "overlay_2601",
            include_bytes!(
                "../assets/minecraft/datapack_tall/overlay_2601/data/minecraft/dimension_type/overworld.json"
            ),
        ),
    ];
    let root = world_root.join("datapacks").join(pack);
    let w = |p: PathBuf, bytes: &[u8]| -> Result<(), String> {
        std::fs::create_dir_all(p.parent().unwrap()).map_err(|e| e.to_string())?;
        std::fs::write(&p, bytes).map_err(|e| format!("Failed to write {}: {e}", p.display()))
    };
    for (overlay, bytes) in TYPES {
        let base = if overlay.is_empty() {
            root.clone()
        } else {
            root.join(overlay)
        };
        let json = world_utils::dimension_with_range(bytes, range.0, range.1)?;
        w(
            base.join("data")
                .join(NAMESPACE)
                .join("dimension_type")
                .join(format!("{type_name}.json")),
            &json,
        )?;
    }
    w(root.join("pack.mcmeta"), PACK_MCMETA)?;
    // Void generator: Arnis writes every chunk that matters.
    let file = root
        .join("data")
        .join(NAMESPACE)
        .join("dimension")
        .join(format!("{dim_name}.json"));
    // Structure sets an earlier run listed stay: this run writes the pack again.
    let sets = crate::vanilla::read_json(&file)
        .and_then(|d| {
            d.pointer("/generator/settings/structure_overrides")
                .cloned()
        })
        .unwrap_or_else(|| serde_json::json!([]));
    let dim = serde_json::json!({
        "type": format!("{NAMESPACE}:{type_name}"),
        "generator": { "type": "minecraft:flat", "settings": {
            "biome": "minecraft:plains", "features": false, "lakes": false,
            "layers": [], "structure_overrides": sets } }
    });
    w(
        file,
        &serde_json::to_vec_pretty(&dim).map_err(|e| e.to_string())?,
    )?;
    Ok(root)
}

/// The datapack in `<world>/datapacks/mineplus_cells`: a vanilla-height dimension type, this
/// cell's dimension and a function that puts the world border on the cell's exact edge.
fn write_datapack(world_root: &Path, c: &Cell) -> Result<(), String> {
    let root = write_pack(
        world_root,
        PACK_NAME,
        "cell",
        &format!("cell_{}", c.id),
        (VANILLA_MIN_Y, VANILLA_MAX_Y),
    )?;
    let (x0, z0, x1, z1) = c.block_rect();
    let func = format!(
        "execute in {ns}:cell_{id} run worldborder center {cx} {cz}
execute in {ns}:cell_{id} run worldborder set {sx}
",
        ns = NAMESPACE,
        id = c.id,
        cx = f64::from(x0 + x1 + 1) / 2.0,
        cz = f64::from(z0 + z1 + 1) / 2.0,
        // Minecraft borders are square; the server plugin clamps the other axis.
        sx = (x1 - x0 + 1).max(z1 - z0 + 1),
    );
    let p = root
        .join("data")
        .join(NAMESPACE)
        .join("function")
        .join(format!("border_cell_{}.mcfunction", c.id));
    std::fs::create_dir_all(p.parent().unwrap()).map_err(|e| e.to_string())?;
    std::fs::write(&p, func.as_bytes()).map_err(|e| format!("Failed to write {}: {e}", p.display()))
}

/// Resolves `--cells/--cell` into `args` (before the run's frame is chosen) and writes the
/// cell's datapack and `cell.json`.
pub fn apply(args: &mut crate::args::Args, world_root: &Path) -> Result<(), String> {
    let (Some(path), Some(id)) = (args.cells.clone(), args.cell.clone()) else {
        return Ok(());
    };
    let cell = load(&path)?
        .into_iter()
        .find(|c| c.id == id)
        .ok_or_else(|| format!("No cell '{id}' in {}", path.display()))?;
    cell.validate()?;
    if !args.terrain() {
        return Err("--cells needs terrain; use a generation mode with elevation.".to_string());
    }
    args.vanilla_height = true;
    args.disable_height_limit = false;
    // The border is the cell's exact edge, set by the datapack, not the generated band.
    args.world_border = false;
    let run = CellRun {
        dir: cell_dir(world_root, &cell.id),
        cell,
    };
    let origin = *args.origin.get_or_insert(DEFAULT_ORIGIN);
    if args.bbox.is_none() {
        let probe = crate::coordinate_system::geographic::LLBBox::new(
            origin.0,
            origin.1,
            origin.0 + 0.001,
            origin.1 + 0.001,
        )?;
        let proj = crate::one_world::frame_for(&run.dir, &probe, args)?;
        let (x0, z0, x1, z1) = run.cell.band_rect();
        let rect = crate::coordinate_system::cartesian::XZBBox::rect_from_min_max(x0, z0, x1, z1)?;
        args.bbox = Some(crate::projection::llbbox_for_rect(&proj, &rect)?);
    }
    write_datapack(world_root, &run.cell)?;
    args.cell_run = Some(run);
    Ok(())
}

/// Ground Y of the cell's edge columns (the outermost column inside the cell), as
/// `i16`, `i16::MIN` where this run did not cover them.
#[derive(Clone, Debug, PartialEq)]
pub struct EdgeGround {
    pub rect: (i32, i32, i32, i32),
    /// North (z = z0), south (z = z1): indexed by x - x0. West (x = x0), east (x = x1): by z - z0.
    pub n: Vec<i16>,
    pub s: Vec<i16>,
    pub w: Vec<i16>,
    pub e: Vec<i16>,
}

impl EdgeGround {
    pub fn new(rect: (i32, i32, i32, i32)) -> Self {
        let (x0, z0, x1, z1) = rect;
        let (nx, nz) = ((x1 - x0 + 1) as usize, (z1 - z0 + 1) as usize);
        Self {
            rect,
            n: vec![EDGE_UNKNOWN; nx],
            s: vec![EDGE_UNKNOWN; nx],
            w: vec![EDGE_UNKNOWN; nz],
            e: vec![EDGE_UNKNOWN; nz],
        }
    }

    /// Records `y` if column (x, z) is on an edge of the cell.
    pub fn set(&mut self, x: i32, z: i32, y: i32) {
        let (x0, z0, x1, z1) = self.rect;
        if x < x0 || x > x1 || z < z0 || z > z1 {
            return;
        }
        let y = y.clamp(i32::from(i16::MIN) + 1, i32::from(i16::MAX)) as i16;
        if z == z0 {
            self.n[(x - x0) as usize] = y;
        }
        if z == z1 {
            self.s[(x - x0) as usize] = y;
        }
        if x == x0 {
            self.w[(z - z0) as usize] = y;
        }
        if x == x1 {
            self.e[(z - z0) as usize] = y;
        }
    }

    #[cfg(test)]
    pub fn get_n(&self, x: i32) -> Option<i16> {
        self.n
            .get((x - self.rect.0) as usize)
            .copied()
            .filter(|v| *v != EDGE_UNKNOWN)
    }

    pub fn merge(&mut self, other: &Self) {
        for (a, b) in [
            (&mut self.n, &other.n),
            (&mut self.s, &other.s),
            (&mut self.w, &other.w),
            (&mut self.e, &other.e),
        ] {
            for (a, b) in a.iter_mut().zip(b) {
                if *b != EDGE_UNKNOWN {
                    *a = *b;
                }
            }
        }
    }

    pub fn missing(&self) -> usize {
        [&self.n, &self.s, &self.w, &self.e]
            .iter()
            .map(|v| v.iter().filter(|y| **y == EDGE_UNKNOWN).count())
            .sum()
    }

    /// `"EGND"`, u32 version 1, i32 x0 z0 x1 z1, then N, S, W, E as i16 little endian.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = EDGE_MAGIC.to_vec();
        out.extend(1u32.to_le_bytes());
        for v in [self.rect.0, self.rect.1, self.rect.2, self.rect.3] {
            out.extend(v.to_le_bytes());
        }
        for side in [&self.n, &self.s, &self.w, &self.e] {
            for y in side {
                out.extend(y.to_le_bytes());
            }
        }
        out
    }

    pub fn from_bytes(b: &[u8]) -> Result<Self, String> {
        if b.len() < 24 || &b[..4] != EDGE_MAGIC || b[4..8] != 1u32.to_le_bytes() {
            return Err("not an edge ground file".to_string());
        }
        let i = |k: usize| i32::from_le_bytes(b[8 + 4 * k..12 + 4 * k].try_into().unwrap());
        let mut g = Self::new((i(0), i(1), i(2), i(3)));
        let want = 24 + 2 * (2 * g.n.len() + 2 * g.w.len());
        if b.len() != want {
            return Err("edge ground file has the wrong size".to_string());
        }
        let mut at = 24;
        for side in [&mut g.n, &mut g.s, &mut g.w, &mut g.e] {
            for y in side.iter_mut() {
                *y = i16::from_le_bytes([b[at], b[at + 1]]);
                at += 2;
            }
        }
        Ok(g)
    }
}

/// Writes this run's part and merges every part into `edge_ground.bin`. `own` is the run's
/// own rectangle `(min_x, min_z, max_x, max_z)`; `level(x, z)` the ground Y.
pub fn export_edges(
    run: &CellRun,
    own: (i32, i32, i32, i32),
    level: impl Fn(i32, i32) -> i32,
) -> Result<(), String> {
    let rect = run.cell.block_rect();
    let mut part = EdgeGround::new(rect);
    let (x0, z0, x1, z1) = rect;
    let mut cols = Vec::new();
    for x in x0..=x1 {
        cols.push((x, z0));
        cols.push((x, z1));
    }
    for z in z0..=z1 {
        cols.push((x0, z));
        cols.push((x1, z));
    }
    for (x, z) in cols {
        if x >= own.0 && x <= own.2 && z >= own.1 && z <= own.3 {
            part.set(x, z, level(x, z));
        }
    }
    write_cell_json(run)?;
    let io = |e: std::io::Error| format!("edge ground: {e}");
    std::fs::create_dir_all(&run.dir).map_err(io)?;
    let part_name = format!("edge_ground.part.{}_{}.bin", own.0, own.1);
    std::fs::write(run.dir.join(&part_name), part.to_bytes()).map_err(io)?;
    let mut all = EdgeGround::new(rect);
    for entry in std::fs::read_dir(&run.dir).map_err(io)?.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with("edge_ground.part.") {
            if let Ok(p) = std::fs::read(entry.path())
                .map_err(|e| e.to_string())
                .and_then(|b| EdgeGround::from_bytes(&b))
            {
                if p.rect == rect {
                    all.merge(&p);
                }
            }
        }
    }
    let tmp = run.dir.join("edge_ground.bin.tmp");
    std::fs::write(&tmp, all.to_bytes()).map_err(io)?;
    std::fs::rename(&tmp, run.dir.join(EDGE_FILE)).map_err(io)?;
    println!(
        "Cell {}: edge ground exported ({} edge columns still unknown).",
        run.cell.id,
        all.missing()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell() -> Cell {
        Cell {
            id: "t1".into(),
            rx0: 4,
            rz0: -2,
            rx1: 6,
            rz1: 0,
            floor_y: -60,
            min_m: 100.0,
            max_m: 1000.0,
            squeeze: 2.5,
        }
    }

    #[test]
    fn affine_is_floor_plus_squeezed_relief() {
        let c = cell();
        assert_eq!(c.y_for_metres(100.0), -60.0);
        assert_eq!(c.y_for_metres(350.0), -60.0 + 250.0 / 2.5);
        assert_eq!(c.y_for_metres(1000.0), -60.0 + 360.0);
        assert!(c.validate().is_ok()); // top Y 300
    }

    #[test]
    fn sea_level_and_validation() {
        let mut c = cell();
        c.squeeze = 3.0;
        assert!(c.validate().is_ok());
        // 0 m is 100 m under min_m: -60 + (-100 / 3) = -93.3
        assert_eq!(c.sea_y(), -93);
        c.squeeze = 1.0; // top = -60 + 900 = 840
        assert!(c.validate().is_err());
        c.squeeze = 3.0;
        c.id = "Bad Id".into();
        assert!(c.validate().is_err());
    }

    #[test]
    fn rects_are_regions_and_band_is_half_a_region() {
        let c = cell();
        assert_eq!(c.block_rect(), (2048, -1024, 3071, -1));
        assert_eq!(c.band_rect(), (1792, -1280, 3327, 255));
    }

    #[test]
    fn catalogue_accepts_list_or_wrapped_and_numeric_ids() {
        let one = r#"{"id":7,"rx0":0,"rz0":0,"rx1":2,"rz1":2,"floor_y":-60,"min_m":0,"max_m":10,"squeeze":1,"name":"x"}"#;
        let dir = std::env::temp_dir().join(format!("arnis_cells_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for text in [format!("[{one}]"), format!("{{\"cells\":[{one}]}}")] {
            let p = dir.join("c.json");
            std::fs::write(&p, text).unwrap();
            assert_eq!(load(&p).unwrap()[0].id, "7");
        }
        // tools/cells.py form: inclusive region ranges, extra fields ignored.
        let py = r#"{"cells":[{"id":"c0_0","region_x":[0,63],"region_z":[-64,-1],"floor_y":-60,"top_y":292,"min_m":0,"max_m":33,"squeeze":1.25,"tags":["x"]}]}"#;
        let p = dir.join("py.json");
        std::fs::write(&p, py).unwrap();
        let c = &load(&p).unwrap()[0];
        assert_eq!((c.rx0, c.rx1, c.rz0, c.rz1), (0, 64, -64, 0));
    }

    #[test]
    fn edge_ground_records_only_edge_columns_and_round_trips() {
        let mut g = EdgeGround::new((0, 0, 3, 2));
        for x in 0..4 {
            for z in 0..3 {
                g.set(x, z, 10 * x + z);
            }
        }
        g.set(99, 99, 5);
        assert_eq!(g.n, vec![0, 10, 20, 30]);
        assert_eq!(g.s, vec![2, 12, 22, 32]);
        assert_eq!(g.w, vec![0, 1, 2]);
        assert_eq!(g.e, vec![30, 31, 32]);
        assert_eq!(g.missing(), 0);
        assert_eq!(EdgeGround::from_bytes(&g.to_bytes()).unwrap(), g);
    }

    #[test]
    fn export_merges_parts_from_pieces() {
        let c = Cell {
            rx0: 0,
            rz0: 0,
            rx1: 1,
            rz1: 1,
            ..cell()
        };
        let dir = std::env::temp_dir().join(format!("arnis_edge_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let run = CellRun {
            cell: c,
            dir: dir.clone(),
        };
        // two pieces: west half and east half of the 512 x 512 cell
        export_edges(&run, (0, 0, 255, 511), |x, z| x + z).unwrap();
        export_edges(&run, (256, 0, 511, 511), |x, z| x + z).unwrap();
        let g = EdgeGround::from_bytes(&std::fs::read(dir.join(EDGE_FILE)).unwrap()).unwrap();
        assert_eq!(g.missing(), 0);
        assert_eq!(g.get_n(300), Some(300));
        assert_eq!(g.e[10], 511 + 10);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
