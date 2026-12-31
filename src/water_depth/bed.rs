//! `--water-bed vanilla`: the game's own underwater look. One material to a place: a base that
//! changes on one clean line, and whole circles of sand, clay and gravel on the dirt. Every
//! choice is a hash of a world cell or smooth world noise, so areas built apart agree.

use super::{chamfer_3_4_dt, BigWaterField};
use crate::block_definitions::{
    Block, CLAY, DIRT, GRAVEL, MAGMA_BLOCK, MUD, SAND, SANDSTONE, STONE, TUFF,
};
use crate::bresenham::bresenham_line;
use crate::coordinate_system::cartesian::XZPoint;
use crate::ground::Ground;
use crate::land_cover::{coord_hash, LC_BARE, LC_BEACH};
use crate::osm_parser::{ProcessedElement, ProcessedWay};
use rayon::prelude::*;
use std::collections::HashMap;

/// What the underwater looks like.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, clap::ValueEnum)]
pub enum WaterBed {
    /// As the game's own waters: deeper, clean patches, holes and plants by water biome.
    #[default]
    Vanilla,
    /// The bed up to 6 deep, patches of gravel, clay, sand and earth.
    Classic,
}

/// The deepest a vanilla bed goes, in blocks under the surface block: in a hole.
pub const DEEPEST: i32 = 29;
/// The deepest it goes without one.
const DEEPEST_OPEN: i32 = 22;
/// How the vanilla bed is built: the deepest it goes, and holes, plants and coral as shares
/// of the game's own.
#[derive(Clone, Copy, Debug)]
pub struct BedOptions {
    pub max_depth: i32,
    pub holes: f64,
    pub plants: f64,
    pub coral: f64,
    /// The area's latitude, for the sea's climate where the ground has no local one.
    pub latitude: f64,
    /// Blocks per metre, for the size of the bed's patches.
    pub scale: f64,
    /// One material to a water, with soft round changes (`--regional-style on`).
    pub calm: bool,
}

impl Default for BedOptions {
    fn default() -> Self {
        Self {
            max_depth: DEEPEST,
            holes: 1.0,
            plants: 1.0,
            coral: 1.0,
            latitude: 45.0,
            scale: 1.0,
            calm: false,
        }
    }
}

/// Side of the world cells the circles are placed in.
const CELL: i32 = 16;
/// Side of the cells the local width of a water is measured in.
const REACH_CELL: i32 = 8;
/// How far the shore distance counts for that width, in DT units (42 blocks).
const REACH_MAX: u8 = 126;

/// A chance in 0..1 for number `k` of world cell (a, b).
pub(super) fn chance(a: i32, b: i32, k: u32) -> f64 {
    let mut h = coord_hash(a, b) ^ u64::from(k + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((h ^ (h >> 31)) >> 11) as f64 / (1u64 << 53) as f64
}

/// The way each corner of a noise cell leans, as sine and cosine. The columns of a row mostly
/// lie in the cell of the one before, so each thread keeps the last few.
fn turns(a: i32, b: i32, salt: u32) -> [(f64, f64); 4] {
    type Kept = (Option<(i32, i32, u32, u64)>, [(f64, f64); 4]);
    thread_local! {
        static LAST: [std::cell::Cell<Kept>; 32] =
            const { [const { std::cell::Cell::new((None, [(0.0, 0.0); 4])) }; 32] };
    }
    LAST.with(|last| {
        let slot = &last[(salt as usize) % 32];
        // The hash of a cell with no number of its own stands for the seed.
        let key = Some((a, b, salt, coord_hash(0, 0)));
        let (kept, turns) = slot.get();
        if kept == key {
            return turns;
        }
        let turns = [(0, 0), (1, 0), (0, 1), (1, 1)]
            .map(|(da, db)| (chance(a + da, b + db, salt) * std::f64::consts::TAU).sin_cos());
        slot.set((key, turns));
        turns
    })
}

/// Smooth gradient noise, about -0.7..0.7, `wave` blocks long, on a turned grid so that no
/// contour runs straight along the world's axes.
pub(crate) fn noise(x: f64, z: f64, wave: f64, salt: u32) -> f64 {
    const COS: f64 = 0.891_006_524_188_368;
    const SIN: f64 = 0.453_990_499_739_547;
    let (u, v) = ((x * COS - z * SIN) / wave, (x * SIN + z * COS) / wave);
    let (u0, v0) = (u.floor(), v.floor());
    let (tu, tv) = (u - u0, v - v0);
    let ease = |t: f64| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let turns = turns(u0 as i32, v0 as i32, salt);
    let slope = |du: f64, dv: f64| {
        let (sin, cos) = turns[dv as usize * 2 + du as usize];
        cos * (tu - du) + sin * (tv - dv)
    };
    let (su, sv) = (ease(tu), ease(tv));
    let near = slope(0.0, 0.0) * (1.0 - su) + slope(1.0, 0.0) * su;
    let far = slope(0.0, 1.0) * (1.0 - su) + slope(1.0, 1.0) * su;
    near * (1.0 - sv) + far * sv
}

/// What the bed is made of by the water's biome.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Kind {
    /// Rivers, lakes, cold and temperate seas: dirt, then gravel.
    Cool,
    /// Lukewarm seas: dirt, then sand.
    Lukewarm,
    Warm,
    Swamp,
    Mangrove,
}

impl Kind {
    fn of(biome: &str) -> Self {
        match biome {
            "minecraft:warm_ocean" => Self::Warm,
            "minecraft:lukewarm_ocean" => Self::Lukewarm,
            "minecraft:swamp" => Self::Swamp,
            "minecraft:mangrove_swamp" => Self::Mangrove,
            _ => Self::Cool,
        }
    }
}

/// What the vanilla bed knows beside the depth.
pub(super) struct Bed {
    pub(super) options: BedOptions,
    /// The farthest from a shore, in DT units, per `REACH_CELL` world cell, 2 cells around.
    reach: Grid<u8>,
    /// What is known of each `CELL` world cell with water in it.
    kinds: Grid<Option<Place>>,
    /// The `Floor` of each cell of the field, in and around the holes.
    pub(super) floor: Vec<u8>,
}

/// What a hole makes of a column's bed; 0 is none of it.
pub(super) mod floor {
    pub const STONE: u8 = 1;
    pub const GRAVEL: u8 = 2;
    pub const MAGMA: u8 = 3;
    /// Earth at a wide hole's rim, over its tuff walls.
    pub const LIP: u8 = 4;
}

/// The water of a `CELL` world cell: its biome, and the shore by it.
#[derive(Clone, Copy)]
pub(super) struct Place {
    pub biome: &'static str,
    pub beach: bool,
    pub rocky: bool,
}

/// Values on a world lattice of `size` blocks.
struct Grid<T> {
    size: i32,
    x0: i32,
    z0: i32,
    width: i32,
    cells: Vec<T>,
}

impl<T: Clone + Default> Grid<T> {
    fn over(size: i32, (min_x, min_z): (i32, i32), width: usize, height: usize) -> Self {
        let (x0, z0) = (min_x.div_euclid(size), min_z.div_euclid(size));
        let w = (min_x + width as i32).div_euclid(size) - x0 + 1;
        let h = (min_z + height as i32).div_euclid(size) - z0 + 1;
        Self {
            size,
            x0,
            z0,
            width: w,
            cells: vec![T::default(); (w.max(0) * h.max(0)) as usize],
        }
    }

    fn index(&self, x: i32, z: i32) -> Option<usize> {
        let (i, j) = (
            x.div_euclid(self.size) - self.x0,
            z.div_euclid(self.size) - self.z0,
        );
        if i < 0 || j < 0 || i >= self.width {
            return None;
        }
        Some((j * self.width + i) as usize).filter(|&k| k < self.cells.len())
    }

    fn get(&self, x: i32, z: i32) -> T {
        self.index(x, z)
            .map_or_else(T::default, |k| self.cells[k].clone())
    }
}

impl Bed {
    /// From the field's shore distances. `origin` is the world position of the ground's first cell.
    pub(super) fn new(
        field: &BigWaterField,
        ground: &Ground,
        origin: (i32, i32),
        latitude: f64,
    ) -> Self {
        let min = (field.min_x, field.min_z);
        let mut near: Grid<u8> = Grid::over(REACH_CELL, min, field.width, field.height);
        let mut kinds: Grid<Option<Place>> = Grid::over(CELL, min, field.width, field.height);
        for (i, &d) in field.dist.iter().enumerate().filter(|&(_, &d)| d > 0) {
            let x = field.min_x + (i % field.width) as i32;
            let z = field.min_z + (i / field.width) as i32;
            if let Some(k) = near.index(x, z) {
                near.cells[k] = near.cells[k].max(d.min(REACH_MAX));
            }
            if let Some(k) = kinds.index(x, z) {
                if kinds.cells[k].is_none() {
                    let coord = XZPoint::new(x - origin.0, z - origin.1);
                    let shore = |class| {
                        [(0, 0), (-12, 0), (12, 0), (0, -12), (0, 12)]
                            .iter()
                            .any(|&(dx, dz)| {
                                ground.cover_class(XZPoint::new(coord.x + dx, coord.z + dz))
                                    == class
                            })
                    };
                    kinds.cells[k] = Some(Place {
                        biome: crate::biome::water_at(ground, coord, latitude),
                        beach: shore(LC_BEACH),
                        rocky: shore(LC_BARE),
                    });
                }
            }
        }
        let mut reach: Grid<u8> = Grid::over(REACH_CELL, min, field.width, field.height);
        for (k, cell) in reach.cells.iter_mut().enumerate() {
            let (i, j) = ((k as i32) % near.width, (k as i32) / near.width);
            *cell = (-2..=2)
                .flat_map(|dj| (-2..=2).map(move |di| (i + di, j + dj)))
                .map(|(a, b)| near.get((near.x0 + a) * REACH_CELL, (near.z0 + b) * REACH_CELL))
                .max()
                .unwrap_or(0);
        }
        Self {
            options: BedOptions::default(),
            reach,
            kinds,
            floor: vec![0; field.dist.len()],
        }
    }

    /// The water at (x, z); the lookup sways a few blocks so no border between two kinds runs
    /// along the lattice.
    pub(super) fn place_at(&self, x: i32, z: i32) -> Place {
        let (fx, fz) = (f64::from(x), f64::from(z));
        let sway = |salt| (noise(fx, fz, 23.0, salt) * 14.0) as i32;
        self.kinds
            .get(x + sway(61), z + sway(62))
            .or_else(|| self.kinds.get(x, z))
            .unwrap_or(Place {
                biome: "minecraft:river",
                beach: false,
                rocky: false,
            })
    }

    /// The water by (x, z) for what grows and lies there. Where river meets sea the two mix in
    /// patches over some 50 blocks, by the share of sea around.
    pub(super) fn mixed_place(&self, x: i32, z: i32) -> Place {
        let sea = |p: &Place| p.biome.ends_with("ocean");
        // Each sample is weighed between its four cells, so the share of sea moves smoothly
        // and no edge of a patch runs along the lattice.
        let cell = f64::from(CELL);
        let (mut around, mut seas, mut wet) = (Vec::new(), 0.0, 0.0);
        for (dx, dz) in (-1..=1).flat_map(|a| (-1..=1).map(move |b| (a * 24, b * 24))) {
            let (u, v) = (
                f64::from(x + dx) / cell - 0.5,
                f64::from(z + dz) / cell - 0.5,
            );
            let (tu, tv) = (u - u.floor(), v - v.floor());
            for (a, b, w) in [
                (0, 0, (1.0 - tu) * (1.0 - tv)),
                (1, 0, tu * (1.0 - tv)),
                (0, 1, (1.0 - tu) * tv),
                (1, 1, tu * tv),
            ] {
                // Only water has a kind: dry cells have no say.
                let (i, j) = ((u.floor() as i32 + a) * CELL, (v.floor() as i32 + b) * CELL);
                if let Some(p) = self.kinds.get(i, j) {
                    wet += w;
                    seas += if sea(&p) { w } else { 0.0 };
                    around.push(p);
                }
            }
        }
        if seas == 0.0 || seas == wet {
            return self.place_at(x, z);
        }
        let (fx, fz) = (f64::from(x), f64::from(z));
        let want = if self.options.calm {
            seas / wet > 0.5 + 0.4 * noise(fx, fz, 44.0, 104)
        } else {
            patched(fx, fz, 0.8, 104, seas / wet)
        };
        // The column's own water where it is of that kind, or the first around that is.
        let own = self.place_at(x, z);
        let found = std::iter::once(own).chain(around).find(|p| sea(p) == want);
        found.unwrap_or(own)
    }

    /// The water the ground at (x, z) is laid for. Between cells of two kinds the kinds mix in
    /// patches over a cell's width, so no edge runs straight along the lattice.
    fn ground_place(&self, x: i32, z: i32, size: f64) -> Place {
        let s = f64::from(CELL);
        let (fx, fz) = (f64::from(x), f64::from(z));
        let (u, v) = (fx / s - 0.5, fz / s - 0.5);
        let (tu, tv) = (u - u.floor(), v - v.floor());
        let (i, j) = (u.floor() as i32 * CELL, v.floor() as i32 * CELL);
        let mixed = self.mixed_place(x, z);
        let sea = mixed.biome.ends_with("ocean");
        let mut around: Vec<(Place, f64)> = [
            (0, 0, (1.0 - tu) * (1.0 - tv)),
            (CELL, 0, tu * (1.0 - tv)),
            (0, CELL, (1.0 - tu) * tv),
            (CELL, CELL, tu * tv),
        ]
        .into_iter()
        .filter_map(|(a, b, w)| Some((self.kinds.get(i + a, j + b)?, w)))
        .filter(|(p, _)| p.biome.ends_with("ocean") == sea)
        .collect();
        // One order everywhere, so that a kind's patches carry on from cell to cell.
        around.sort_by_key(|(p, _)| (p.biome, p.beach, p.rocky));
        let n = 0.7 * noise(fx, fz, (24.0 * size).max(9.0), 100)
            + 0.3 * noise(fx, fz, (9.0 * size).max(5.0), 101);
        let mut pick = around.iter().map(|a| a.1).sum::<f64>() / (1.0 + (-n / 0.07).exp());
        for &(place, w) in &around {
            pick -= w;
            if pick < 0.0 {
                return place;
            }
        }
        mixed
    }

    /// The farthest from a shore the water around (x, z) gets, in blocks, smooth between cells.
    pub(super) fn local_reach(&self, x: i32, z: i32) -> f64 {
        let s = f64::from(REACH_CELL);
        let (u, v) = (f64::from(x) / s - 0.5, f64::from(z) / s - 0.5);
        let (u0, v0) = (u.floor(), v.floor());
        let at = |a: f64, b: f64| f64::from(self.reach.get((a * s) as i32, (b * s) as i32)) / 3.0;
        let (tu, tv) = (u - u0, v - v0);
        (at(u0, v0) * (1.0 - tu) + at(u0 + 1.0, v0) * tu) * (1.0 - tv)
            + (at(u0, v0 + 1.0) * (1.0 - tu) + at(u0 + 1.0, v0 + 1.0) * tu) * tv
    }
}

/// Water blocks over the bed by distance from the shore, as the game's waters measure.
const CURVE: [(f64, f64); 11] = [
    (0.0, 1.0),
    (1.0, 1.0),
    (2.0, 2.0),
    (4.0, 4.0),
    (6.0, 5.0),
    (8.0, 6.0),
    (10.0, 7.0),
    (15.0, 9.0),
    (20.0, 10.0),
    (30.0, 12.0),
    (42.0, 13.0),
];

/// Depth (water blocks less the surface one) `blocks` from the shore, before hills.
pub(super) fn curve(blocks: f64) -> f64 {
    let i = CURVE.partition_point(|&(d, _)| d <= blocks);
    let Some(&(d1, w1)) = CURVE.get(i) else {
        return CURVE[CURVE.len() - 1].1 - 1.0;
    };
    let (d0, w0) = CURVE[i.saturating_sub(1)];
    let t = if d1 > d0 {
        (blocks - d0) / (d1 - d0)
    } else {
        0.0
    };
    w0 + (w1 - w0) * t.clamp(0.0, 1.0) - 1.0
}

/// Whether a way or node with these tags keeps the water around it shallow: `Bore` where
/// something runs under it, `Wall` where its side drops into the water.
#[derive(Clone, Copy, PartialEq)]
enum Held {
    Bore,
    Built,
    Wall,
    /// A bridge or a pier on stilts: the water runs on at full depth, with no hole under it.
    Span,
}

fn held(tags: &HashMap<String, String>) -> Option<Held> {
    let tag = |k| tags.get(k).map(String::as_str);
    let set = |k| tag(k).is_some_and(|v| v != "no");
    // A waterway is the water itself, piped or not.
    if let Some(way) = tag("waterway") {
        return (matches!(way, "dam" | "weir" | "lock_gate") || set("lock")).then_some(Held::Built);
    }
    if set("tunnel")
        || (tag("railway") == Some("subway") && !set("bridge"))
        || matches!(tag("railway"), Some("station" | "subway_entrance"))
        || tag("public_transport") == Some("station")
        || tag("building") == Some("train_station")
    {
        return Some(Held::Bore);
    }
    match tag("man_made") {
        Some("quay" | "breakwater" | "groyne" | "embankment") => return Some(Held::Wall),
        Some("dam") => return Some(Held::Built),
        _ => {}
    }
    if set("lock") || set("building") || set("building:part") || tag("water") == Some("lock") {
        return Some(Held::Built);
    }
    (set("bridge") || matches!(tag("man_made"), Some("bridge" | "pier"))).then_some(Held::Span)
}

/// Distance to what is built, in DT units, over the field and `PAD` cells around it.
pub(super) struct Keep {
    width: usize,
    height: usize,
    min_x: i32,
    min_z: i32,
    /// Indexed by `Held`.
    dist: [Vec<u8>; 4],
}

/// Farther than this from a column, nothing built holds its depth.
const PAD: i32 = 48;

impl Keep {
    pub(super) fn new(
        field: &BigWaterField,
        elements: &[ProcessedElement],
        landmarks: &[(i32, i32, i32, bool)],
    ) -> Self {
        let (width, height) = (
            field.width + 2 * PAD as usize,
            field.height + 2 * PAD as usize,
        );
        let mut keep = Self {
            width,
            height,
            min_x: field.min_x - PAD,
            min_z: field.min_z - PAD,
            dist: std::array::from_fn(|_| vec![u8::MAX; width * height]),
        };
        for element in elements {
            match element {
                ProcessedElement::Node(n) => {
                    if let Some(h) = held(&n.tags) {
                        keep.seed(h, n.x, n.z);
                    }
                }
                ProcessedElement::Way(w) => {
                    if let Some(h) = held(&w.tags) {
                        keep.line(h, w);
                    }
                }
                ProcessedElement::Relation(r) => {
                    if let Some(h) = held(&r.tags) {
                        r.members.iter().for_each(|m| keep.line(h, &m.way));
                    }
                }
            }
        }
        for &(x, z, reach, bridge) in landmarks {
            let held = if bridge { Held::Span } else { Held::Built };
            for dz in -reach..=reach {
                for dx in -reach..=reach {
                    if dx * dx + dz * dz <= reach * reach {
                        keep.seed(held, x + dx, z + dz);
                    }
                }
            }
        }
        keep.dist
            .par_iter_mut()
            .for_each(|d| chamfer_3_4_dt(d, width, height));
        keep
    }

    fn index(&self, x: i32, z: i32) -> Option<usize> {
        let (i, j) = (x - self.min_x, z - self.min_z);
        (i >= 0 && j >= 0 && (i as usize) < self.width && (j as usize) < self.height)
            .then(|| j as usize * self.width + i as usize)
    }

    fn seed(&mut self, held: Held, x: i32, z: i32) {
        if let Some(i) = self.index(x, z) {
            self.dist[held as usize][i] = 0;
        }
    }

    fn line(&mut self, held: Held, way: &ProcessedWay) {
        if let [only] = way.nodes.as_slice() {
            self.seed(held, only.x, only.z);
        }
        for pair in way.nodes.windows(2) {
            for (x, _, z) in bresenham_line(pair[0].x, 0, pair[0].z, pair[1].x, 0, pair[1].z) {
                self.seed(held, x, z);
            }
        }
    }

    /// Blocks to the nearest of the kind; a large number where there is none near.
    fn blocks(&self, held: Held, x: i32, z: i32) -> f64 {
        match self.index(x, z).map(|i| self.dist[held as usize][i]) {
            Some(d) if d < u8::MAX => f64::from(d) / 3.0,
            _ => 1000.0,
        }
    }

    /// Blocks to anything built.
    fn any(&self, x: i32, z: i32) -> f64 {
        [Held::Bore, Held::Built, Held::Wall, Held::Span]
            .iter()
            .map(|&h| self.blocks(h, x, z))
            .fold(1000.0, f64::min)
    }
}

/// The farthest shore the depth looks for. Pieces see 96 blocks past their edge and the water's
/// outline already uses 48 of them, so nothing here may look farther than the rest.
const SHORE_MAX: f64 = 46.0;

/// The depth of every cell: the game's curve over the distance to the shore, with hills and
/// broad basins, at most `deepest`, and as shallow as before near what is built.
pub(super) fn depths(field: &BigWaterField, bed: &Bed, keep: &Keep, deepest: i32) -> Vec<u8> {
    // Under a low limit the curve is squeezed, but for its first blocks.
    let squeeze = (f64::from(deepest) / 12.0).min(1.0);
    let mut out = vec![0u8; field.dist.len()];
    out.par_chunks_mut(field.width.max(1))
        .enumerate()
        .for_each(|(j, row)| {
            let z = field.min_z + j as i32;
            for (i, cell) in row.iter_mut().enumerate() {
                let k = j * field.width + i;
                if field.dist[k] == 0 {
                    continue;
                }
                let x = field.min_x + i as i32;
                let (fx, fz) = (f64::from(x), f64::from(z));
                let wobble = (crate::ground_generation::value_noise_01(x, z, 12) - 0.5) * 4.0;
                let shore = ((f64::from(field.dist[k]) + wobble) / 3.0).clamp(0.0, SHORE_MAX);
                // Terraces of uneven width.
                let mut d = shore * (1.0 + 0.6 * noise(fx, fz, 26.0, 1));
                let built = keep
                    .blocks(Held::Built, x, z)
                    .min(keep.blocks(Held::Wall, x, z));
                // Rock and walls drop straight into the water.
                if d < 8.0 && (bed.place_at(x, z).rocky || keep.blocks(Held::Wall, x, z) < 12.0) {
                    d *= 2.5;
                }
                let base = curve(d);
                let base = base.min(2.0).max(base * squeeze);
                let hills = noise(fx, fz, 72.0, 2)
                    + 0.5 * noise(fx, fz, 36.0, 3)
                    + 0.25 * noise(fx, fz, 18.0, 4);
                let grown = (shore / 12.0).clamp(0.0, 1.0);
                let hills = (hills * 6.0).clamp(-3.0, 3.0) * grown * squeeze.max(0.4);
                let out_there = ((shore - 20.0) / 22.0).clamp(0.0, 1.0);
                let basins = 10.0
                    * out_there
                    * out_there
                    * (3.0 - 2.0 * out_there)
                    * (noise(fx, fz, 130.0, 5) * 3.0).clamp(0.0, 1.0)
                    * squeeze;
                let mut depth = (base + hills + basins).round() as i32;
                depth = depth.clamp(i32::from(d >= 2.0), deepest.min(DEEPEST_OPEN));
                // Six as before within 12 blocks of anything built, then deeper on a slope
                // whose foot winds, so that no wall follows the thing's own shape.
                let wind = 10.0 * noise(fx, fz, 24.0, 9).abs();
                let slope = |from: f64| (0.7 * (from - 12.0 - wind)).max(0.0) as i32;
                let bore = keep.blocks(Held::Bore, x, z);
                depth = depth.min(super::MAX_WATER_DEPTH + slope(built.min(bore)));
                // And exactly as before over what is bored under the water.
                depth = depth.min(i32::from(field.depth[k]) + slope(bore));
                depth = depth.min(narrow_cap(bed, x, z));
                // By the shore no more than one over the classic bed: two jobs can differ
                // by a few columns on where the shore is, and a steep start shows that.
                let out = (i32::from(field.dist[k]) / 3 - 6).max(0);
                depth = depth.min(i32::from(field.depth[k]) + 1 + out);
                // The caps above grow evenly off the shore: broad rises break their long
                // parallel steps. Only ever shallower, so every cap still holds.
                // Never down to the three blocks that are the sandy shallows.
                if depth > 4 {
                    let rise = (4.5 * noise(fx, fz, 36.0, 11) + 0.8).clamp(0.0, 3.0);
                    depth = (depth - rise.round() as i32).max(4);
                }
                // A quay's wall goes straight down, but for what is bored under the water.
                if let Some(&foot) = field.quays.as_ref().and_then(|q| q.foot.get(&(x, z))) {
                    let foot = i32::from(foot).min(bed.local_reach(x, z) as i32);
                    depth = depth.max(foot.min(i32::from(field.depth[k]) + slope(bore)));
                }
                *cell = depth.clamp(0, deepest) as u8;
            }
        });
    out
}

/// Water up to twice this wide is a canal or a small river: no deeper than the classic bed.
const NARROW: f64 = 32.0;

/// The most a column of narrow water may be deep, rising to no limit where the water is some
/// 84 across.
fn narrow_cap(bed: &Bed, x: i32, z: i32) -> i32 {
    super::MAX_WATER_DEPTH + (2.9 * (bed.local_reach(x, z) - NARROW).max(0.0)) as i32
}

/// Fits the depths to the `room` (blocks under the surface block) there is over the world's
/// floor: the slopes are squeezed and run out into a flat plain at the lowest level, the
/// shallows keep their shape, and holes get that plain for a floor. Where not even the classic
/// depth fits, the classic bed runs down to it.
pub(super) fn fit_room(
    field: &BigWaterField,
    bed: &mut Bed,
    depth: &mut [u8],
    deepest: i32,
    room: impl Fn(i32, i32) -> i32 + Sync,
) {
    const KEPT: i32 = 3;
    let open = f64::from((deepest.min(DEEPEST_OPEN) - KEPT).max(1));
    let cells = depth.par_iter_mut().zip(&mut bed.floor).enumerate();
    cells.for_each(|(k, (depth, floor))| {
        if field.dist[k] == 0 {
            return;
        }
        let x = field.min_x + (k % field.width) as i32;
        let z = field.min_z + (k / field.width) as i32;
        let room = room(x, z);
        if room >= deepest {
            return;
        }
        if room < super::MAX_WATER_DEPTH {
            *depth = field.depth[k].min(*depth).min(room as u8);
            *floor = 0;
            return;
        }
        let d = i32::from(*depth);
        if d > KEPT {
            let t = (f64::from(d - KEPT) / open).min(1.0);
            let fit = KEPT + (t * (2.0 - t) * f64::from(room - KEPT)).round() as i32;
            *depth = fit.min(d) as u8;
        }
    });
}

/// A hole by its world cell: where it can reach, and how far inside it a column lies.
struct Hole {
    x: f64,
    z: f64,
    /// Half side of the square it lies in.
    reach: f64,
    turn: (f64, f64),
    shape: Shape,
    /// Blocks under the bed at its middle.
    drop: f64,
    /// A salt of its own, for its outline and its floor.
    salt: u32,
}

enum Shape {
    /// Radius and how far it is stretched.
    Pot(f64, f64),
    /// Half length, half width, bend and winding.
    Crack(f64, f64, f64, f64),
}

impl Hole {
    /// Under 1 inside, growing outwards from the middle.
    fn at(&self, x: f64, z: f64) -> f64 {
        let (dx, dz) = (x - self.x, z - self.z);
        let (sin, cos) = self.turn;
        let (along, across) = (dx * cos + dz * sin, dz * cos - dx * sin);
        match self.shape {
            Shape::Pot(r, stretch) => {
                (along / stretch).hypot(across) / r
                    + 0.45 * noise(x, z, r.max(3.0) * 1.2, self.salt)
            }
            Shape::Crack(half, width, bend, wind) => {
                let s = along / half;
                if s.abs() >= 1.0 {
                    return 9.0;
                }
                let off = across
                    - bend * (s * s - 0.33)
                    - wind * 2.0 * noise(along, self.z, 22.0, self.salt);
                let w = width
                    * (1.0 - s * s).sqrt()
                    * (1.0 + 0.8 * noise(along, self.x, 11.0, self.salt + 1));
                off.abs() / w.max(0.3) + 0.2 * noise(x, z, 6.0, self.salt + 2)
            }
        }
    }
}

/// The four kinds of hole: world cell, share of cells with one at 100 %, and whether it is a
/// wide one, for big waters only. Pots, cracks, then wide bowls and wide ravines, together
/// about one per 250 x 250 of open water.
const HOLES: [(i32, f64, bool); 4] = [
    (32, 0.40, false),
    (64, 0.26, false),
    (128, 0.15, true),
    (128, 0.13, true),
];

/// The hole of kind `n` in world cell (a, b), if there is one.
fn hole(n: usize, a: i32, b: i32, share: f64) -> Option<Hole> {
    let (cell, chance_of, _) = HOLES[n];
    let salt = 2000 + 100 * n as u32;
    let g = |k: u32| chance(a, b, salt + k);
    if g(0) >= (chance_of * share).min(1.0) {
        return None;
    }
    let turn = (g(3) * std::f64::consts::PI).sin_cos();
    let (shape, drop, reach) = match n {
        // Small ones more often than big ones; now and then a wide one.
        0 => {
            let wide = g(7) < 0.07;
            let r = if wide {
                8.0 + 4.0 * g(4)
            } else {
                1.5 + 4.0 * g(4).powf(1.5)
            };
            let stretch = if wide { 1.0 } else { 1.0 + 0.9 * g(5) };
            (
                Shape::Pot(r, stretch),
                5.0 + 9.0 * g(6).powf(1.7),
                r * stretch * 1.4,
            )
        }
        1 => {
            let (half, width) = (15.0 + 15.0 * g(4), 1.4 + 2.2 * g(5));
            let shape = Shape::Crack(half, width, (g(7) - 0.5) * 16.0, 3.0 + 5.0 * g(8));
            (shape, 7.0 + 10.0 * g(6), half + 6.0)
        }
        2 => {
            let r = 8.0 + 2.0 * g(4);
            (Shape::Pot(r, 1.0 + 0.3 * g(5)), 10.0 + 6.0 * g(6), r * 1.8)
        }
        _ => {
            let (half, width) = (44.0 + 10.0 * g(4), 4.0 + g(5));
            let shape = Shape::Crack(half, width, (g(7) - 0.5) * 24.0, 7.0 + 6.0 * g(8));
            (shape, 10.0 + 7.0 * g(6), half + 10.0)
        }
    };
    Some(Hole {
        x: f64::from(a * cell) + g(1) * f64::from(cell),
        z: f64::from(b * cell) + g(2) * f64::from(cell),
        reach,
        turn,
        shape,
        drop,
        salt: salt + 50 + (g(9) * 20.0) as u32,
    })
}

/// Digs the holes into `depth` and marks their floors: closed bowls under the bed, a few
/// blocks off every shore, none in narrow water or near anything built.
pub(super) fn dig(
    field: &BigWaterField,
    bed: &mut Bed,
    keep: &Keep,
    depth: &mut [u8],
    share: f64,
    deepest: i32,
) {
    let open = depth.to_vec();
    let (w, h) = (
        field.width as i32,
        (depth.len() / field.width.max(1)) as i32,
    );
    for (n, &(cell, _, wide)) in HOLES.iter().enumerate() {
        // Far enough around for any hole that reaches in.
        let span =
            |lo: i32, len: i32| (lo - 70).div_euclid(cell)..=(lo + len + 70).div_euclid(cell);
        for a in span(field.min_x, w) {
            for b in span(field.min_z, h) {
                let Some(hole) = hole(n, a, b, share) else {
                    continue;
                };
                let (floor, magma) = (
                    if chance(a, b, hole.salt + 7) < 0.33 {
                        floor::GRAVEL
                    } else {
                        floor::STONE
                    },
                    chance(a, b, hole.salt + 8) < 0.025,
                );
                let r = hole.reach;
                for z in (hole.z - r) as i32..=(hole.z + r) as i32 {
                    for x in (hole.x - r) as i32..=(hole.x + r) as i32 {
                        let Some(i) = field.local_idx(x, z) else {
                            continue;
                        };
                        let shore = f64::from(field.dist[i]) / 3.0;
                        if shore < if wide { 6.0 } else { 3.0 } {
                            continue;
                        }
                        let t = hole.at(f64::from(x), f64::from(z));
                        if t >= if wide { 1.5 } else { 1.0 } {
                            continue;
                        }
                        if keep.any(x, z) <= 16.0
                            || bed.local_reach(x, z) < if wide { NARROW } else { 2.5 }
                        {
                            continue;
                        }
                        if t >= 1.0 {
                            if bed.floor[i] == 0 {
                                bed.floor[i] = floor::LIP;
                            }
                            continue;
                        }
                        // Steep walls: full depth a block or two inside the rim.
                        let down = (hole.drop * ((1.0 - t) * 3.0).clamp(0.35, 1.0)).round() as i32;
                        let base = i32::from(open[i]);
                        let to = (base + down).min(deepest).min(narrow_cap(bed, x, z));
                        // Under four it would not read as a hole.
                        if to - base < 4 || to <= i32::from(depth[i]) {
                            continue;
                        }
                        depth[i] = to as u8;
                        bed.floor[i] = if magma && t < 0.35 {
                            floor::MAGMA
                        } else {
                            floor
                        };
                    }
                }
            }
        }
    }
}

/// The ground of one kind of coast, by how far down the water's own floor a column lies (0 the
/// shore, 1 the deep floor). `base` rules the shallows; each step after it comes in as a few
/// patches at `from`, grows, and by `to` covers `most` of the ground, over what went before.
struct Coast {
    base: Block,
    steps: &'static [(Block, f64, f64, f64, f64)],
}

/// The shares and patch sizes below follow a measured vanilla overworld: by the shore sand and
/// earth, gravel from some 9 deep with wide patches of earth and sand and small ones of clay.
/// The sea: earth patches in the shallows, then gravel.
const SANDY: Coast = Coast {
    base: SAND,
    steps: &[
        (DIRT, -0.3, 0.2, 0.2, 0.6),
        (GRAVEL, 0.25, 0.75, 1.0, 0.8),
        (SAND, 0.7, 0.9, 0.05, 0.45),
        (DIRT, 0.7, 0.9, 0.08, 0.6),
        (CLAY, 0.1, 0.5, 0.015, 0.15),
    ],
};
/// A river or a lake: more earth by the banks, gravel a little deeper.
const BANK: Coast = Coast {
    base: SAND,
    steps: &[
        (DIRT, -0.3, 0.2, 0.4, 0.6),
        (GRAVEL, 0.4, 0.85, 0.92, 0.8),
        (SAND, 0.6, 0.9, 0.05, 0.45),
        (DIRT, 0.7, 0.9, 0.06, 0.6),
        (CLAY, -0.3, 0.2, 0.03, 0.15),
    ],
};
/// A swamp's floor is brown.
const SWAMP: Coast = Coast {
    base: DIRT,
    steps: &[(CLAY, 0.1, 0.8, 0.6, 1.0), (GRAVEL, 0.5, 1.4, 1.0, 1.0)],
};
/// Rock, cliff and shingle: stone at the edge, then gravel.
const ROCKY: Coast = Coast {
    base: STONE,
    steps: &[(GRAVEL, -0.2, 0.9, 1.0, 1.0)],
};
/// Lukewarm: sand by the shore, wide patches of gravel and earth near the bottom. The game's
/// own lukewarm floor has far less of both; the warm one, all sand, is left as the game has it.
const SOUTHERN: Coast = Coast {
    base: SAND,
    steps: &[
        (DIRT, -0.3, 0.2, 0.09, 0.6),
        (GRAVEL, 0.4, 0.9, 0.35, 0.7),
        (DIRT, 0.5, 0.9, 0.16, 0.6),
        (CLAY, 0.2, 0.6, 0.01, 0.15),
    ],
};

/// Whether (x, z) lies in the patches of `salt` that cover `share` of the ground: large ones,
/// 20 to 60 blocks across in wide water, with smaller ones at their rim. A smaller share
/// leaves them fewer and smaller.
pub(crate) fn patched(x: f64, z: f64, size: f64, salt: u32, share: f64) -> bool {
    if share <= 0.01 {
        return false;
    }
    if share >= 0.99 {
        return true;
    }
    let n = 0.72 * noise(x, z, 48.0 * size, salt)
        + 0.22 * noise(x, z, (16.0 * size).max(6.0), salt + 1)
        + 0.06 * noise(x, z, (7.0 * size).max(5.0), salt + 2);
    // The noise's spread is near a logistic one of this width.
    n < 0.09 * (share / (1.0 - share)).ln()
}

/// The calm bed: clay in every river, lake and canal, with here and there a broad round bank of
/// sand where the water is wide; sand in the sea, and gravel from one winding line on in the deep
/// of a cool one.
fn calm_ground(bed: &Bed, x: i32, z: i32, depth: i32) -> Block {
    let (fx, fz) = (f64::from(x), f64::from(z));
    match bed.mixed_place(x, z).biome {
        "minecraft:mangrove_swamp" => MUD,
        "minecraft:warm_ocean" | "minecraft:lukewarm_ocean" => SAND,
        sea if sea.ends_with("ocean") => {
            let wander = 5.0 * noise(fx, fz, 70.0, 70) + 1.5 * noise(fx, fz, 24.0, 71);
            if f64::from(depth) + wander > 11.0 {
                GRAVEL
            } else {
                SAND
            }
        }
        _ => {
            let bank = noise(fx, fz, 64.0, 80) + 0.12 * noise(fx, fz, 22.0, 81);
            if bank < -0.38 && bed.local_reach(x, z) > 14.0 {
                SAND
            } else {
                CLAY
            }
        }
    }
}

/// The depth at which a coast's last step is at its full share.
const DEEP_FLOOR: f64 = 13.0;

/// The block on top of the bed at (x, z), `depth` deep.
fn top_ground(field: &BigWaterField, bed: &Bed, x: i32, z: i32, depth: i32) -> Block {
    if bed.options.calm {
        return calm_ground(bed, x, z, depth);
    }
    let (fx, fz) = (f64::from(x), f64::from(z));
    let reach = bed.local_reach(x, z);
    // Small waters and small world scales take small patches.
    let size = bed.options.scale.clamp(0.5, 2.0) * (reach / 20.0).clamp(0.35, 1.0);
    let Place {
        biome,
        beach,
        rocky,
    } = bed.ground_place(x, z, size);
    let kind = Kind::of(biome);
    if kind == Kind::Mangrove {
        return MUD;
    }
    if kind == Kind::Warm {
        return SAND;
    }
    let sea = biome.ends_with("ocean");
    let coast = if rocky && !beach {
        &ROCKY
    } else if kind == Kind::Swamp {
        &SWAMP
    } else if kind == Kind::Lukewarm {
        &SOUTHERN
    } else if beach || sea {
        &SANDY
    } else {
        &BANK
    };
    // Depth with a wander of its own, so no edge follows a contour.
    let wander =
        5.0 * noise(fx, fz, 60.0 * size, 70) + 2.5 * noise(fx, fz, (18.0 * size).max(6.0), 71);
    let mut start = 0.0;
    if beach || (sea && !rocky) {
        // Nothing but sand from a sandy shore on: 8 to 15 blocks out and down to about 4.
        let wide = 11.5 + 9.0 * noise(fx, fz, 34.0 * size, 73) + 4.0 * noise(fx, fz, 11.0, 74);
        let shore = f64::from(field.dist_at(x, z)) / 3.0;
        if shore < wide.clamp(8.0, 15.0) * size.max(0.5) || f64::from(depth) + 0.4 * wander <= 4.0 {
            return SAND;
        }
        start = 3.0;
    }
    let u = ((f64::from(depth) + wander - start) / (DEEP_FLOOR - start)).max(0.0);
    for (n, &(block, from, to, most, grain)) in coast.steps.iter().enumerate().rev() {
        let t = ((u - from) / (to - from)).clamp(0.0, 1.0);
        if patched(fx, fz, size * grain, 80 + 4 * n as u32, t * most) {
            return block;
        }
    }
    coast.base
}

/// The bed's four blocks at (x, z), from the top down, for water `depth` deep.
pub(super) fn layers(field: &BigWaterField, bed: &Bed, x: i32, z: i32, depth: i32) -> [Block; 4] {
    match field.local_idx(x, z).map_or(0, |i| bed.floor[i]) {
        floor::STONE => return [TUFF; 4],
        floor::GRAVEL => return [GRAVEL, TUFF, TUFF, TUFF],
        floor::MAGMA => return [MAGMA_BLOCK, TUFF, TUFF, TUFF],
        floor::LIP if !bed.options.calm => return [DIRT, DIRT, DIRT, TUFF],
        _ => {}
    }
    let top = top_ground(field, bed, x, z, depth);
    // How many of the top material lie on the next, by smooth noise.
    let thick =
        1 + ((noise(f64::from(x), f64::from(z), 17.0, 8) + 0.7) * 2.2).clamp(0.0, 2.0) as usize;
    let mut out = if top == SAND {
        [SANDSTONE; 4]
    } else if top == GRAVEL || top == STONE {
        [TUFF; 4]
    } else {
        [DIRT; 4]
    };
    let over = if top == GRAVEL { 1 } else { thick + 1 };
    out[..over.min(if top == CLAY { 2 } else { 4 })].fill(top);
    out
}

#[cfg(test)]
mod tests {
    use super::super::compute_big_water_field;
    use super::*;
    use crate::coordinate_system::cartesian::XZBBox;
    use crate::water_detail::WaterDetail;

    const SIDE: usize = 224;

    /// The vanilla field of a lake filling an area but for an 8 block shore, the area's first
    /// cell at world `(x0, z0)`: the world has water east of x 8 and between z 8 and 216.
    fn lake(x0: i32, width: usize) -> BigWaterField {
        let ground = crate::ground::test_support::ground_with_water(width, SIDE, 0.0, |x, z| {
            x as i32 + x0 >= 8 && x as i32 + x0 < 400 && (8..SIDE - 8).contains(&z)
        });
        let bbox =
            XZBBox::rect_from_min_max(x0, 0, x0 + width as i32 - 1, SIDE as i32 - 1).unwrap();
        let mut field = compute_big_water_field(
            &ground,
            &bbox,
            &Default::default(),
            WaterDetail::Default,
            1.0,
        );
        field.make_vanilla(&ground, (x0, 0), &[], &[], Default::default());
        field
    }

    fn way(tags: &[(&str, &str)], from: (i32, i32), to: (i32, i32)) -> ProcessedElement {
        let node = |id, (x, z): (i32, i32)| crate::osm_parser::ProcessedNode {
            id,
            tags: Default::default(),
            x,
            z,
        };
        ProcessedElement::Way(ProcessedWay {
            id: 1,
            nodes: vec![node(1, from), node(2, to)],
            tags: tags.iter().map(|&(k, v)| (k.into(), v.into())).collect(),
        })
    }

    #[test]
    fn holes_are_closed_bowls_clear_of_the_shore_and_of_bridges() {
        let ground = crate::ground::test_support::ground_with_water(600, 600, 0.0, |x, z| {
            (8..592).contains(&x) && (8..592).contains(&z)
        });
        let bbox = XZBBox::rect_from_min_max(0, 0, 599, 599).unwrap();
        let build = |elements: &[ProcessedElement]| {
            let mut field = compute_big_water_field(
                &ground,
                &bbox,
                &Default::default(),
                WaterDetail::Default,
                1.0,
            );
            field.make_vanilla(&ground, (0, 0), elements, &[], Default::default());
            field
        };
        let field = build(&[way(&[("bridge", "yes")], (300, 0), (300, 599))]);
        let bed = field.bed.as_deref().unwrap();
        let mut holed = 0;
        for x in 0..600 {
            for z in 0..600 {
                if !matches!(field.depth_at(x, z), d if d > 0)
                    || bed.floor[field.local_idx(x, z).unwrap()] == 0
                {
                    continue;
                }
                let i = field.local_idx(x, z).unwrap();
                if bed.floor[i] == floor::LIP {
                    continue;
                }
                holed += 1;
                assert!((10..590).contains(&x), "({x}, {z}) by the shore");
                assert!((x - 300).abs() > 16, "({x}, {z}) by the bridge");
                assert!(field.depth_at(x, z) <= DEEPEST);
            }
        }
        // A few percent of the bed, as the game's waters have.
        assert!((3600..36000).contains(&holed), "{holed}");
    }

    #[test]
    fn plants_stand_on_the_bed_under_water() {
        use crate::block_definitions::{KELP, SEAGRASS, TALL_SEAGRASS_BOTTOM, WATER};
        use crate::coordinate_system::geographic::LLBBox;
        use crate::floodfill_cache::CoordinateBitmap;
        let ground = crate::ground::test_support::ground_with_water(128, 128, 0.0, |x, z| {
            (4..124).contains(&x) && (4..124).contains(&z)
        });
        let bbox = XZBBox::rect_from_min_max(0, 0, 127, 127).unwrap();
        let mut field = compute_big_water_field(
            &ground,
            &bbox,
            &Default::default(),
            WaterDetail::Default,
            1.0,
        );
        field.make_vanilla(&ground, (0, 0), &[], &[], Default::default());
        let llbbox = LLBBox::new(54.6, 9.9, 54.61, 9.91).unwrap();
        let mut editor = crate::world_editor::WorldEditor::new(
            std::path::PathBuf::from("/dev/null/unused"),
            &bbox,
            llbbox,
        );
        editor.set_ground(std::sync::Arc::new(ground.clone()));
        super::super::carve_lc_water_pass(
            &mut editor,
            &ground,
            &bbox,
            &field,
            &CoordinateBitmap::new_empty(),
            &CoordinateBitmap::new_empty(),
            &crate::element_processing::bridges::BridgeSurfaceMap::empty(),
        );
        let is = |x, y, z, b| editor.check_for_block_absolute(x, y, z, Some(&[b]), None);
        let mut plants = 0;
        for x in 4..124 {
            for z in 4..124 {
                for y in -40..=0 {
                    if is(x, y, z, SEAGRASS) || is(x, y, z, TALL_SEAGRASS_BOTTOM) {
                        plants += 1;
                        let under = y - 1;
                        assert!(!is(x, under, z, WATER), "({x}, {y}, {z}) floats");
                        assert_eq!(under, -field.depth_at(x, z) - 1, "({x}, {z})");
                    }
                    // Kelp stands in the water with water over its tip.
                    if is(x, y, z, KELP) {
                        assert!(is(x, y + 1, z, WATER), "({x}, {y}, {z}) breaks the surface");
                        assert!(!is(x, y - 1, z, WATER), "({x}, {y}, {z}) floats");
                    }
                }
            }
        }
        // Some 15 to a hundred columns, as in the game's rivers.
        assert!((1000..3600).contains(&plants), "{plants}");
    }

    #[test]
    fn the_soil_leaves_what_is_built_under_the_bed() {
        use crate::block_definitions::STONE_BRICKS;
        use crate::coordinate_system::geographic::LLBBox;
        use crate::floodfill_cache::CoordinateBitmap;
        use crate::world_editor::WorldEditor;
        let field = lake(0, 64);
        let bbox = XZBBox::rect_from_min_max(0, 0, 63, SIDE as i32 - 1).unwrap();
        let llbbox = LLBBox::new(47.0, 8.0, 47.001, 8.001).unwrap();
        let mut editor = WorldEditor::new(std::env::temp_dir(), &bbox, llbbox);
        let (x, z, depth) = (32, 100, field.depth_at(32, 100));
        let shell = -depth - 4;
        editor.set_block_absolute(STONE_BRICKS, x, shell, z, None, None);
        super::super::carve_water_column(
            &mut editor,
            x,
            z,
            0,
            depth,
            &CoordinateBitmap::new(&bbox),
            &field,
        );
        assert!(editor.check_for_block_absolute(x, shell, z, Some(&[STONE_BRICKS]), None));
    }

    /// With the vanilla bed a pier stands two blocks in it, its foot on it.
    #[test]
    fn a_pier_goes_into_the_bed_and_its_foot_stands_on_it() {
        use crate::block_definitions::STONE_BRICKS;
        use crate::coordinate_system::geographic::LLBBox;
        use crate::floodfill_cache::CoordinateBitmap;
        use crate::world_editor::WorldEditor;
        let field = std::sync::Arc::new(lake(0, 64));
        let bbox = XZBBox::rect_from_min_max(0, 0, 63, SIDE as i32 - 1).unwrap();
        let llbbox = LLBBox::new(47.0, 8.0, 47.001, 8.001).unwrap();
        let mut editor = WorldEditor::new(std::env::temp_dir(), &bbox, llbbox);
        editor.set_water_field(field.clone());
        let mask = CoordinateBitmap::new(&bbox);
        editor.register_support_column(32, 100, STONE_BRICKS);
        editor.register_footing(33, 100, STONE_BRICKS);
        let depth = 8;
        for x in [32, 33] {
            super::super::carve_water_column(&mut editor, x, 100, 0, depth, &mask, &field);
        }
        let is = |x, y| editor.check_for_block_absolute(x, y, 100, Some(&[STONE_BRICKS]), None);
        assert!((-depth - 2..=0).all(|y| is(32, y)), "the pier");
        assert!(
            is(33, -depth - 1) && is(33, -depth) && !is(33, -depth + 1),
            "the foot"
        );
    }

    #[test]
    fn no_river_shows_rock_or_ore_under_water() {
        use crate::block_definitions::{ANDESITE, COAL_ORE, IRON_ORE, WATER};
        use crate::coordinate_system::geographic::LLBBox;
        use crate::floodfill_cache::CoordinateBitmap;
        use crate::world_editor::WorldEditor;
        const W: i32 = 320;
        const ROCK: [Block; 4] = [STONE, ANDESITE, COAL_ORE, IRON_ORE];
        let bbox = XZBBox::rect_from_min_max(0, 0, W - 1, W - 1).unwrap();
        let llbbox = LLBBox::new(47.0, 8.0, 47.003, 8.003).unwrap();
        let (mut deepest, mut holed) = (0, 0);
        // Rivers from a ditch to a wide reach, each winding.
        for half in [6, 20, 48, 120] {
            let wet = |x: i32, z: i32| {
                let mid = f64::from(W / 2) + 20.0 * (f64::from(x) / 37.0).sin();
                (f64::from(z) - mid).abs() < f64::from(half)
            };
            let ground = crate::ground::test_support::ground_with_water(
                W as usize,
                W as usize,
                0.0,
                |x, z| wet(x as i32, z as i32),
            );
            let mut field = compute_big_water_field(
                &ground,
                &bbox,
                &Default::default(),
                WaterDetail::Default,
                1.0,
            );
            let options = BedOptions {
                holes: 4.0,
                ..Default::default()
            };
            field.make_vanilla(&ground, (0, 0), &[], &[], options);
            let mut editor = WorldEditor::new(std::env::temp_dir(), &bbox, llbbox);
            for x in 0..W {
                for z in 0..W {
                    for y in -48..=0 {
                        // The land's top is soil; rock and ore lie under it and under the water.
                        let block = if !wet(x, z) && y > -3 {
                            DIRT
                        } else {
                            ROCK[(x + 3 * y + 7 * z).rem_euclid(4) as usize]
                        };
                        editor.set_block_absolute(block, x, y, z, None, None);
                    }
                }
            }
            let road = CoordinateBitmap::new(&bbox);
            for x in 0..W {
                for z in (0..W).filter(|&z| wet(x, z)) {
                    let depth = field.depth_at(x, z);
                    deepest = deepest.max(depth);
                    holed += field.local_idx(x, z).map_or(0, |i| {
                        u32::from(field.bed.as_deref().unwrap().floor[i] != 0)
                    });
                    super::super::carve_water_column(&mut editor, x, z, 0, depth, &road, &field);
                }
            }
            for x in 1..W - 1 {
                for z in 1..W - 1 {
                    for y in -40..=0 {
                        if !editor.check_for_block_absolute(x, y, z, Some(&[WATER]), None) {
                            continue;
                        }
                        for (a, b, c) in [(1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1), (0, -1, 0)]
                        {
                            assert!(
                                !editor.check_for_block_absolute(
                                    x + a,
                                    y + b,
                                    z + c,
                                    Some(&ROCK),
                                    None
                                ),
                                "river {half}: rock beside the water at ({x}, {y}, {z})"
                            );
                        }
                    }
                }
            }
        }
        assert!(deepest > 8 && holed > 0, "{deepest} {holed}");
    }

    #[test]
    fn the_options_hold_the_depth_and_the_holes() {
        let ground = crate::ground::test_support::ground_with_water(300, 300, 0.0, |x, z| {
            (8..292).contains(&x) && (8..292).contains(&z)
        });
        let bbox = XZBBox::rect_from_min_max(0, 0, 299, 299).unwrap();
        for max_depth in [3, 6, 12] {
            let mut field = compute_big_water_field(
                &ground,
                &bbox,
                &Default::default(),
                WaterDetail::Default,
                1.0,
            );
            let options = BedOptions {
                max_depth,
                holes: 0.0,
                ..Default::default()
            };
            field.make_vanilla(&ground, (0, 0), &[], &[], options);
            let deepest = field.depth.iter().copied().max().unwrap();
            assert_eq!(i32::from(deepest), max_depth);
            assert!(field.bed.as_deref().unwrap().floor.iter().all(|&f| f == 0));
        }
    }

    #[test]
    fn a_lake_goes_deep_but_not_near_what_is_built() {
        let open = lake(0, 400);
        let mid = SIDE as i32 / 2;
        let deepest = (20..390).map(|x| open.depth_at(x, mid)).max().unwrap();
        assert!((14..=DEEPEST).contains(&deepest), "{deepest}");
        // A shore is shallow and a step along the bed is small.
        assert!(open.depth_at(8, mid) <= 1);
        for x in 8..399 {
            for z in 9..SIDE as i32 - 9 {
                let step = (open.depth_at(x, z) - open.depth_at(x + 1, z)).abs();
                let bed = open.bed.as_deref().unwrap();
                let holed = |x| open.local_idx(x, z).is_some_and(|i| bed.floor[i] != 0);
                assert!(step <= 4 || holed(x) || holed(x + 1), "({x}, {z}) {step}");
            }
        }
        let ground = crate::ground::test_support::ground_with_water(400, SIDE, 0.0, |x, z| {
            (8..400).contains(&x) && (8..SIDE - 8).contains(&z)
        });
        let bbox = XZBBox::rect_from_min_max(0, 0, 399, SIDE as i32 - 1).unwrap();
        let classic = compute_big_water_field(
            &ground,
            &bbox,
            &Default::default(),
            WaterDetail::Default,
            1.0,
        );
        let mut built = compute_big_water_field(
            &ground,
            &bbox,
            &Default::default(),
            WaterDetail::Default,
            1.0,
        );
        let elements = [
            way(&[("man_made", "quay")], (100, 0), (100, 223)),
            way(
                &[("railway", "subway"), ("tunnel", "yes")],
                (300, 0),
                (300, 223),
            ),
        ];
        built.make_vanilla(&ground, (0, 0), &elements, &[], Default::default());
        for z in 8..SIDE as i32 - 8 {
            for x in 88..=112 {
                assert!(built.depth_at(x, z) <= 6, "quay ({x}, {z})");
            }
            for x in 288..=312 {
                assert!(
                    built.depth_at(x, z) <= classic.depth_at(x, z),
                    "tunnel ({x}, {z})"
                );
            }
        }
        assert!(built.depth_at(200, mid) > 6);
    }

    /// A bridge holds no depth: beside its deck the bed lies as in open water, but for holes.
    #[test]
    fn the_water_under_a_bridge_is_as_deep_as_beside_it() {
        let open = lake(0, 400);
        let ground = crate::ground::test_support::ground_with_water(400, SIDE, 0.0, |x, z| {
            (8..400).contains(&x) && (8..SIDE - 8).contains(&z)
        });
        let bbox = XZBBox::rect_from_min_max(0, 0, 399, SIDE as i32 - 1).unwrap();
        let mut bridged = compute_big_water_field(
            &ground,
            &bbox,
            &Default::default(),
            WaterDetail::Default,
            1.0,
        );
        let elements = [way(&[("bridge", "yes")], (100, 0), (100, 223))];
        bridged.make_vanilla(&ground, (0, 0), &elements, &[], Default::default());
        let bed = open.bed.as_deref().unwrap();
        for z in 8..SIDE as i32 - 8 {
            for x in 90..=110 {
                if open.local_idx(x, z).is_some_and(|i| bed.floor[i] == 0) {
                    assert_eq!(bridged.depth_at(x, z), open.depth_at(x, z), "({x}, {z})");
                }
            }
        }
    }

    fn tops(field: &BigWaterField, x0: i32, x1: i32) -> Vec<(i32, i32, Block, i32)> {
        let bed = field.bed.as_deref().unwrap();
        (8..SIDE as i32 - 8)
            .flat_map(|z| (x0..x1).map(move |x| (x, z)))
            .map(|(x, z)| {
                let d = field.depth_at(x, z);
                (x, z, layers(field, bed, x, z, d)[0], d)
            })
            .collect()
    }

    #[test]
    fn the_bed_changes_by_patches_from_sand_to_gravel_with_no_loose_blocks() {
        let field = lake(0, 400);
        let cells = tops(&field, 8, 400);
        let width = 392;
        let block = |i: usize| cells[i].2;
        let mut lone = 0;
        for (i, cell) in cells.iter().enumerate() {
            let (x, z) = (cell.0, cell.1);
            if x == 8 || x == 399 || z == 8 || z == SIDE as i32 - 9 {
                continue;
            }
            let same = [i - 1, i + 1, i - width, i + width]
                .iter()
                .any(|&n| block(n) == block(i));
            lone += usize::from(!same);
        }
        assert!(lone * 1000 <= cells.len() * 8, "{lone} of {}", cells.len());
        // A wide water, so that every depth has many patches to count over.
        let field = channel(900, 0);
        let bed = field.bed.as_deref().unwrap();
        let cells: Vec<_> = (8..592)
            .flat_map(|z| (8..908).map(move |x| (x, z)))
            .map(|(x, z)| {
                let d = field.depth_at(x, z);
                (x, z, layers(&field, bed, x, z, d)[0], d)
            })
            .collect();
        let holed = |x, z| field.local_idx(x, z).is_some_and(|i| bed.floor[i] != 0);
        // This water is the sea's: nothing but sand at the edge, then gravel coming in by steps
        // until it rules, with patches of earth and sand left in it.
        assert!(cells.iter().filter(|c| c.3 <= 3).all(|c| c.2 == SAND));
        let mut before: Option<[f64; 4]> = None;
        for depth in 1..=DEEPEST_OPEN {
            let here: Vec<_> = cells
                .iter()
                .filter(|c| c.3 == depth && !holed(c.0, c.1))
                .collect();
            if here.len() < 4000 {
                before = None;
                continue;
            }
            let now = [SAND, DIRT, CLAY, GRAVEL]
                .map(|want| here.iter().filter(|c| c.2 == want).count() as f64 / here.len() as f64);
            if let Some(before) = before {
                let jump = (0..4)
                    .map(|k| (now[k] - before[k]).abs())
                    .fold(0.0, f64::max);
                assert!(jump <= 0.2, "at {depth}: {before:?} then {now:?}");
            }
            println!(
                "RV depth {depth} n {} sand dirt clay gravel {now:.2?}",
                here.len()
            );
            before = Some(now);
        }
        let deep: Vec<_> = cells
            .iter()
            .filter(|c| c.3 >= 16 && !holed(c.0, c.1))
            .collect();
        let gravel = deep.iter().filter(|c| c.2 == GRAVEL).count();
        assert!(gravel * 10 > deep.len() * 7, "{gravel} of {}", deep.len());
        let dirt = deep.iter().filter(|c| c.2 == DIRT).count();
        assert!(dirt * 50 > deep.len() && dirt * 6 < deep.len(), "{dirt}");
    }

    #[test]
    fn two_areas_built_apart_lay_the_same_bed() {
        let (whole, part) = (lake(0, 400), lake(96, 208));
        let at = |f: &BigWaterField| tops(f, 144, 256);
        assert_eq!(at(&whole), at(&part));
    }

    /// Carves a whole area of `w` x `h` columns at world (0, 0) on the vanilla bed, a road
    /// kept across it at `road`.
    fn carve(
        editor: &mut crate::world_editor::WorldEditor,
        ground: &crate::ground::Ground,
        (w, h): (i32, i32),
        road: Option<i32>,
    ) {
        use crate::floodfill_cache::CoordinateBitmap;
        let bbox = XZBBox::rect_from_min_max(0, 0, w - 1, h - 1).unwrap();
        let mut field = compute_big_water_field(
            ground,
            &bbox,
            &Default::default(),
            WaterDetail::Default,
            1.0,
        );
        field.make_vanilla(ground, (0, 0), &[], &[], Default::default());
        editor.set_ground(std::sync::Arc::new(ground.clone()));
        let mut roads = CoordinateBitmap::new(&bbox);
        if let Some(x) = road {
            (0..h).for_each(|z| roads.set(x, z));
        }
        super::super::carve_lc_water_region(
            editor,
            ground,
            &bbox,
            &field,
            &roads,
            &CoordinateBitmap::new_empty(),
            &crate::element_processing::bridges::BridgeSurfaceMap::empty(),
            0,
            w - 1,
            0,
            h - 1,
        );
    }

    fn editor<'a>(bbox: &'a XZBBox) -> crate::world_editor::WorldEditor<'a> {
        let llbbox = crate::coordinate_system::geographic::LLBBox::new(18.0, 9.9, 18.01, 9.91);
        crate::world_editor::WorldEditor::new(
            std::path::PathBuf::from("/dev/null/unused"),
            bbox,
            llbbox.unwrap(),
        )
    }

    #[test]
    fn water_opens_no_cave_beside_it() {
        use crate::block_definitions::{AZALEA, GLOW_LICHEN, GRASS, MOSS_CARPET, WATER};
        let ground = crate::ground::test_support::ground_with_water(120, 120, 0.0, |x, _| x >= 40);
        let bbox = XZBBox::rect_from_min_max(0, 0, 119, 119).unwrap();
        let mut editor = editor(&bbox);
        let level = ground.level(XZPoint::new(0, 0));
        // Cave growth at every height near the surface, under the shore beside the water and
        // under a road kept across it.
        let cells: Vec<(Block, i32, i32)> = [GLOW_LICHEN, GRASS, AZALEA, MOSS_CARPET]
            .into_iter()
            .enumerate()
            .flat_map(|(i, b)| (1..8).map(move |d| (b, level - d, 20 + 10 * i as i32 + d)))
            .collect();
        for &(block, y, z) in &cells {
            editor.set_block_absolute(block, 39, y, z, None, None);
            editor.set_block_absolute(block, 80, y, z, None, None);
        }
        carve(&mut editor, &ground, (120, 120), Some(80));
        let mut touched = 0;
        for &(block, y, z) in &cells {
            for (x, beside) in [(39, 40), (80, 79), (80, 81)] {
                if editor.check_for_block_absolute(beside, y, z, Some(&[WATER]), None) {
                    touched += 1;
                    assert!(
                        editor.check_for_block_absolute(x, y, z, Some(&[STONE]), None),
                        "{block:?} at {x} {y}"
                    );
                }
            }
        }
        assert!(touched > 50, "{touched}");
    }

    #[test]
    fn water_on_the_worlds_lowest_layers_still_finishes() {
        let _g = crate::world_editor::FLOOR_TEST_LOCK
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        for over in [0, 1, 2] {
            let level = crate::world_editor::min_y() + over;
            let ground =
                crate::ground::test_support::ground_with_water(90, 90, level as f32, |_, _| true);
            let bbox = XZBBox::rect_from_min_max(0, 0, 89, 89).unwrap();
            carve(&mut editor(&bbox), &ground, (90, 90), None);
        }
    }

    /// The vanilla field of water `wide` blocks across and 600 long, at `level`.
    fn channel(wide: usize, level: i32) -> BigWaterField {
        let side = wide + 16;
        let ground =
            crate::ground::test_support::ground_with_water(side, 600, level as f32, |x, z| {
                (8..side - 8).contains(&x) && (8..592).contains(&z)
            });
        let bbox = XZBBox::rect_from_min_max(0, 0, side as i32 - 1, 599).unwrap();
        let mut field = compute_big_water_field(
            &ground,
            &bbox,
            &Default::default(),
            WaterDetail::Default,
            1.0,
        );
        field.make_vanilla(&ground, (0, 0), &[], &[], Default::default());
        field
    }

    #[test]
    fn a_narrow_channel_stays_as_shallow_as_the_classic_bed() {
        for wide in [12, 30, 56] {
            let field = channel(wide, 0);
            assert!(field.depth.iter().all(|&d| d <= 6), "{wide}");
        }
        assert!(channel(200, 0).depth.iter().any(|&d| d > 10));
    }

    #[test]
    fn low_water_runs_out_softly_into_a_plain_three_blocks_over_the_bedrock() {
        let _g = crate::world_editor::FLOOR_TEST_LOCK
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        let floor = crate::world_editor::terrain_floor_y();
        // The steepest step beside another of the same water with all the room it wants.
        let steepest = |field: &BigWaterField| {
            let at = |x, z| i32::from(field.depth[z * field.width + x]);
            (0..field.width - 1)
                .flat_map(|x| (0..500).map(move |z| (x, z)))
                .map(|(x, z)| (at(x, z) - at(x + 1, z)).abs())
                .max()
        };
        let free = steepest(&channel(300, floor + 200));
        for over in [1, 2, 3, 4, 6, 8, 10, 14, 20, 26, 32, 34] {
            let field = channel(300, floor + over);
            let deepest = i32::from(*field.depth.iter().max().unwrap());
            // The surface block, `deepest` more and three solid ones over the bedrock.
            assert!(deepest <= (over - 4).max(0), "{over}: {deepest}");
            assert!(deepest <= DEEPEST);
            if over > 4 {
                assert!(
                    deepest >= ((over - 4) * 4 / 5).min(16),
                    "{over}: {deepest} leaves room"
                );
            }
            assert!(steepest(&field) <= free, "{over}: a wall");
            if (10..=14).contains(&over) {
                let plain = |d: &&u8| i32::from(**d) >= over - 5;
                let plain = field.depth.iter().filter(plain).count();
                assert!(
                    plain * 4 > field.dist.iter().filter(|&&d| d > 0).count(),
                    "{over}"
                );
            }
        }
    }
}
