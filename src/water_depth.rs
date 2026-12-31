//! Per-cell water depth carving from a chamfer-3-4 distance transform over the water that is
//! really filled: the land cover's and the one OSM maps.

use crate::block_definitions::{
    Block, AIR, ANDESITE, AZALEA, BIG_DRIPLEAF, BIG_DRIPLEAF_STEM, BROWN_MUSHROOM, BUBBLE_COLUMN,
    CAVE_VINES, CAVE_VINES_PLANT, CLAY, COAL_ORE, COARSE_DIRT, COBWEB, COPPER_ORE,
    CRACKED_STONE_BRICKS, DEEPSLATE, DEEPSLATE_COAL_ORE, DEEPSLATE_COPPER_ORE,
    DEEPSLATE_DIAMOND_ORE, DEEPSLATE_GOLD_ORE, DEEPSLATE_IRON_ORE, DEEPSLATE_LAPIS_ORE,
    DEEPSLATE_REDSTONE_ORE, DIAMOND_ORE, DIORITE, DIRT, FERN, FLOWERING_AZALEA, GLOW_LICHEN,
    GOLD_ORE, GRANITE, GRASS, GRAVEL, IRON_ORE, KELP, KELP_PLANT, LAPIS_ORE, LARGE_FERN_LOWER,
    LARGE_FERN_UPPER, MAGMA_BLOCK, MOSSY_STONE_BRICKS, MOSS_CARPET, POLISHED_DEEPSLATE,
    REDSTONE_ORE, RED_MUSHROOM, SAND, SANDSTONE, SCULK_VEIN, SEAGRASS, SEA_PICKLE,
    SMALL_DRIPLEAF_LOWER, SMALL_DRIPLEAF_UPPER, SNOW_LAYER, SPORE_BLOSSOM, STONE, STONE_BRICKS,
    TALL_GRASS_BOTTOM, TALL_GRASS_TOP, TALL_SEAGRASS_BOTTOM, TALL_SEAGRASS_TOP, TUFF, VINES, WATER,
};
use crate::coordinate_system::cartesian::{XZBBox, XZPoint};
use crate::element_processing::bridges::BridgeSurfaceMap;
use crate::element_processing::water_areas::StillWaterSurfaces;
use crate::floodfill_cache::{CoordinateBitmap, RoadMaskBitmap};
use crate::ground::Ground;
use crate::land_cover::LC_WATER;
use crate::osm_parser::ProcessedElement;
use crate::water_detail::WaterDetail;
use crate::world_editor::{min_y, terrain_floor_y, WorldEditor};
use fnv::FnvHashMap;
use rayon::prelude::*;

pub(crate) mod bed;
pub(crate) use bed::{noise, patched};
pub(crate) mod edges;
mod plants;
mod quays;
pub use bed::{BedOptions, WaterBed, DEEPEST};

/// Flat shoal width in chamfer-DT units; slope only starts past it.
const SHOAL_DT_UNITS: u16 = 6;
/// Blocks past the shoal at which the slope reaches `MAX_WATER_DEPTH`.
const SLOPE_RUN: f64 = 35.0;
/// Highest dune, in blocks of depth, and the blocks past the shoal over which dunes set in.
const DUNE_RISE: f64 = 2.0;
const DUNE_RUN: (f64, f64) = (12.0, 36.0);

/// DT saturation cap. Depth clamps to <=6 long before this.
const DT_MAX: u8 = u8::MAX;

/// Maximum water carve depth, in blocks (the deepest tier).
pub(crate) const MAX_WATER_DEPTH: i32 = 6;
/// Deepest carve of a river bed: the same as every other body, as live carved it (upstream digs open water up to 10).
pub(crate) const RIVER_MAX_DEPTH: i32 = MAX_WATER_DEPTH;
/// Height over the terrain a still surface can stand, which a pier is run down from.
const PIERCE_REACH: i32 = 20;
/// And how far under it a model's own foot may stop, still short of the bed.
const PIERCE_DEEP: i32 = 48;

/// How far behind the lip of a fall the bed rises to it.
const SILL: i32 = 7;

/// Room a tunnel needs under the deepest bed, on top of the floor the carve leaves it. That
/// bed lies on `min_y() + 1`; a bore keeping its cover under it, its floor `FLOOR_GUARD` over
/// the world's floor, needs it at `min_y() + 8 + FLOOR_GUARD`.
pub const BORE_ROOM: i32 = 7 + crate::element_processing::tunnel_grade::FLOOR_GUARD;

/// Cap on water sub-rect cells (bounds memory, keeps u32 indices valid); ~1000 km².
const MAX_WATER_FIELD_CELLS: usize = 1_000_000_000;

#[inline]
fn bit_get(b: &[u64], i: usize) -> bool {
    (b[i >> 6] >> (i & 63)) & 1 == 1
}

#[inline]
fn bit_set(b: &mut [u64], i: usize) {
    b[i >> 6] |= 1u64 << (i & 63);
}

#[inline]
fn for_each_neighbor(idx: usize, w: usize, h: usize, mut f: impl FnMut(usize)) {
    let i = idx % w;
    let j = idx / w;
    if i > 0 {
        f(idx - 1);
    }
    if i + 1 < w {
        f(idx + 1);
    }
    if j > 0 {
        f(idx - w);
    }
    if j + 1 < h {
        f(idx + w);
    }
}

/// Baked per-cell carve depth, a byte per cell over the water sub-rect.
pub struct BigWaterField {
    depth: Vec<u8>,
    width: usize,
    height: usize,
    min_x: i32,
    min_z: i32,
    /// `--river-bed` depths, which take precedence; empty when off.
    river: crate::river_bed::RiverBedField,
    /// The water options dig below the crust the ground pass leaves beside water.
    deeper_than_crust: bool,
    has_river: bool,
    /// The road and path surfaces at grade line waterways are piped under, with a water
    /// option on (`Ground::pipe_channels_under_roads`).
    roads_at_grade: Option<CoordinateBitmap>,
    /// Shore distance per cell, in DT units.
    dist: Vec<u8>,
    /// `--water-bed vanilla`; None for the classic bed.
    bed: Option<Box<bed::Bed>>,
    /// The town quays, with `--regional-style on`.
    quays: Option<Box<quays::Quays>>,
    /// The mapped weirs, with it too.
    weirs: Option<CoordinateBitmap>,
    /// The built edges of rivers and canals, with it too.
    edges: Option<Box<edges::Edges>>,
}

impl BigWaterField {
    pub(crate) fn empty() -> Self {
        Self {
            depth: Vec::new(),
            width: 0,
            height: 0,
            min_x: 0,
            min_z: 0,
            river: Default::default(),
            deeper_than_crust: false,
            has_river: false,
            roads_at_grade: None,
            dist: Vec::new(),
            bed: None,
            quays: None,
            weirs: None,
            edges: None,
        }
    }

    /// Tests only: water 1 deep wherever `wet`, over `0..n`.
    #[cfg(test)]
    pub(crate) fn test_field(n: i32, wet: impl Fn(i32, i32) -> bool) -> Self {
        let mut f = Self::empty();
        (f.width, f.height) = (n as usize, n as usize);
        f.depth = (0..n * n).map(|i| u8::from(wet(i % n, i / n))).collect();
        f
    }

    /// Finds the weirs and the town quays, before `make_vanilla`, which digs the water at their foot. Gives
    /// back the ground they pave. `streets` is what the streets pave past their
    /// kerbs, `built_up` the land cover's built-up ground.
    pub fn set_quays(
        &mut self,
        elements: &[ProcessedElement],
        area: &XZBBox,
        scale: f64,
        streets: impl Fn(i32, i32) -> bool,
        built_up: impl Fn(i32, i32) -> bool,
    ) -> Option<&CoordinateBitmap> {
        self.weirs = quays::weirs(elements, area);
        self.quays =
            quays::Quays::find(self, elements, area, scale, streets, built_up).map(Box::new);
        self.quays.as_deref().map(|q| &q.paved)
    }

    /// Turns the field to the vanilla bed: deeper, but for near what `elements` and the
    /// `landmarks` (world x, z, reach) say is built. `origin` is the world position of the
    /// ground's first cell.
    pub fn make_vanilla(
        &mut self,
        ground: &Ground,
        origin: (i32, i32),
        elements: &[ProcessedElement],
        landmarks: &[(i32, i32, i32, bool)],
        options: BedOptions,
    ) {
        let mut bed = bed::Bed::new(self, ground, origin, options.latitude);
        bed.options = options;
        let keep = bed::Keep::new(self, elements, landmarks);
        let deepest = options.max_depth.clamp(0, DEEPEST);
        let mut depth = bed::depths(self, &bed, &keep, deepest);
        bed::dig(self, &mut bed, &keep, &mut depth, options.holes, deepest);
        let surface = |x, z| ground.water_level(XZPoint::new(x - origin.0, z - origin.1));
        bed::fit_room(self, &mut bed, &mut depth, deepest, |x, z| {
            room_under(surface(x, z))
        });
        self.depth = depth;
        self.bed = Some(Box::new(bed));
    }

    /// The same water before anything shaped its bed, as deep as `detail` has it.
    pub(crate) fn afresh(&self, detail: WaterDetail, scale: f64) -> Self {
        let (size, min) = ((self.width, self.height), (self.min_x, self.min_z));
        field_of(None, self.dist.clone(), size, min, detail, scale)
    }

    /// Shore distance at the cell, in DT units; 0 on land and outside the water sub-rect.
    #[inline]
    fn dist_at(&self, x: i32, z: i32) -> u8 {
        self.local_idx(x, z).map_or(0, |i| self.dist[i])
    }

    /// Whether the field holds water in this column or one of the eight around it.
    pub(crate) fn holds_beside(&self, x: i32, z: i32) -> bool {
        (-1..=1).any(|dz| {
            (-1..=1).any(|dx| self.dist_at(x + dx, z + dz) > 0 || self.is_river(x + dx, z + dz))
        })
    }

    /// Bed and the block under it for water `depth` deep, where it is painted before its depth
    /// is known.
    pub(crate) fn fringe_bed(&self, x: i32, z: i32) -> Option<(Block, Block)> {
        // Water the field does not hold keeps the classic sand.
        let bed = self.bed.as_deref().filter(|_| self.dist_at(x, z) > 0)?;
        let layers = bed::layers(self, bed, x, z, 0);
        Some((layers[0], layers[1]))
    }

    /// Whether the field was turned to the vanilla bed.
    pub fn is_vanilla(&self) -> bool {
        self.bed.is_some()
    }

    /// Holds every cell to `max` deep: the classic bed under `--water-max-depth`.
    pub fn limit_depth(&mut self, max: i32) {
        let max = max.clamp(0, DEEPEST) as u8;
        self.depth.iter_mut().for_each(|d| *d = (*d).min(max));
    }

    /// Digs the plunge pools at the foot of falls, and lets the bed rise to their lips.
    /// `origin` as for `make_vanilla`.
    pub fn dig_plunge_pools(&mut self, ground: &Ground, origin: (i32, i32)) {
        let (Some(falls), w) = (ground.falls(), self.width) else {
            return;
        };
        let cells: Vec<(usize, u8)> = (0..self.depth.len())
            .into_par_iter()
            .filter(|&i| self.dist[i] > 0)
            .filter_map(|i| {
                let x = self.min_x + (i % w) as i32 - origin.0;
                let z = self.min_z + (i / w) as i32 - origin.1;
                if !falls.brinks.contains(x, z) {
                    return None;
                }
                let own = ground.level(XZPoint::new(x, z));
                let (mut deep, mut most) = (0, i32::MAX);
                for dz in -SILL..=SILL {
                    for dx in -SILL..=SILL {
                        let at = XZPoint::new(x + dx, z + dz);
                        let drop = ground.level(at) - own;
                        let far = dx.abs().max(dz.abs()) - 1;
                        if drop.abs() < 2 || ground.cover_class(at) != LC_WATER {
                            continue;
                        }
                        if drop > 0 {
                            deep = deep.max(crate::falls::plunge(drop, far.max(0)));
                        } else {
                            most = most.min(far);
                        }
                    }
                }
                let deep = deep.max(i32::from(self.depth[i])).min(most);
                let deep = deep.min(room_under(own)).max(0) as u8;
                (deep != self.depth[i]).then_some((i, deep))
            })
            .collect();
        for (i, deep) in cells {
            self.depth[i] = deep;
        }
    }

    /// Hands over the roads at grade the ground found for line waterways to pass under.
    pub fn pipe_channels_under(&mut self, roads_at_grade: Option<CoordinateBitmap>) {
        self.roads_at_grade = roads_at_grade;
    }

    /// The road and path surfaces at grade line waterways are piped under, if any.
    pub fn roads_at_grade(&self) -> Option<&CoordinateBitmap> {
        self.roads_at_grade.as_ref()
    }

    pub fn set_river_bed(&mut self, river: crate::river_bed::RiverBedField) {
        self.has_river = !river.is_empty();
        self.deeper_than_crust |= self.has_river;
        self.river = river;
    }

    /// Lowest Y the carve can put water at in a column next to (x, z), or None where no
    /// neighbour is carved or the options are off. From the field and the raw terrain
    /// alone, so every tile gets the same answer.
    pub fn lowest_water_beside(
        &self,
        ground: &Ground,
        origin: (i32, i32),
        x: i32,
        z: i32,
    ) -> Option<i32> {
        if !self.deeper_than_crust && self.bed.is_none() {
            return None;
        }
        [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .into_iter()
            .filter_map(|(dx, dz)| {
                let (nx, nz) = (x + dx, z + dz);
                let depth = self.depth_at(nx, nz);
                (depth > 0).then(|| {
                    let surface = ground.water_level(XZPoint::new(nx - origin.0, nz - origin.1));
                    surface - carve_depth(depth, surface)
                })
            })
            .min()
    }

    /// True where the depth comes from the `--river-bed` field.
    #[inline]
    pub fn is_river(&self, x: i32, z: i32) -> bool {
        self.river.depth_override(x, z).is_some()
    }

    #[inline]
    /// Whether the square of cells within `r` of (x, z) reaches into the water sub-rect.
    pub fn reaches(&self, x: i32, z: i32, r: i32) -> bool {
        let (x0, z0) = (i64::from(self.min_x), i64::from(self.min_z));
        let (x, z, r) = (i64::from(x), i64::from(z), i64::from(r));
        self.has_river
            || (self.width > 0
                && x + r >= x0
                && z + r >= z0
                && x - r < x0 + self.width as i64
                && z - r < z0 + self.height as i64)
    }

    fn local_idx(&self, x: i32, z: i32) -> Option<usize> {
        let lx = i64::from(x) - i64::from(self.min_x);
        let lz = i64::from(z) - i64::from(self.min_z);
        if lx < 0 || lz < 0 || lx as usize >= self.width || lz as usize >= self.height {
            return None;
        }
        Some(lz as usize * self.width + lx as usize)
    }

    /// Carve depth at the cell; 0 outside the water sub-rect.
    #[inline]
    pub fn depth_at(&self, x: i32, z: i32) -> i32 {
        self.river
            .depth_override(x, z)
            .unwrap_or_else(|| self.legacy_depth_at(x, z))
    }

    /// Whether water at (x, z) is dug past its surface block, by either field.
    #[inline]
    fn digs(&self, x: i32, z: i32) -> bool {
        self.is_river(x, z) || self.legacy_depth_at(x, z) > 0
    }

    /// Carve depth from the shore distance field alone.
    #[inline]
    pub fn legacy_depth_at(&self, x: i32, z: i32) -> i32 {
        match self.local_idx(x, z) {
            Some(i) => i32::from(self.depth[i]),
            None => 0,
        }
    }
}

/// Map a grid-cell span to the block span that samples into it (a safe superset).
pub(crate) fn grid_span_to_block_span(
    g_lo: usize,
    g_hi: usize,
    world_dim: usize,
    grid_dim: usize,
) -> (i32, i32) {
    if grid_dim <= 1 || world_dim <= 1 {
        return (0, world_dim.saturating_sub(1) as i32);
    }
    let f = (world_dim - 1) as f64 / (grid_dim - 1) as f64;
    let lo = ((g_lo as f64 - 0.5) * f).floor() as i32 - 1;
    let hi = ((g_hi as f64 + 0.5) * f).ceil() as i32 + 1;
    (lo.max(0), hi.min(world_dim as i32 - 1))
}

/// Shore distance along an area's border, read off the land cover before its One World margin
/// is cropped, so water the border cuts is carved as the area beside it is.
pub struct WaterRim {
    width: usize,
    height: usize,
    /// Per border cell, top row, bottom row, then the left and right columns between them.
    dist: Vec<u8>,
}

impl WaterRim {
    /// From the land cover `grid` of an area `width` x `height` with `pad` cells of margin on
    /// every side. None when no water touches the border.
    pub fn from_padded(grid: &[Vec<u8>], pad: usize, width: usize, height: usize) -> Option<Self> {
        let ph = grid.len();
        let pw = grid.first().map_or(0, Vec::len);
        if pad == 0 || width < 2 || height < 2 || pw < width + 2 * pad || ph < height + 2 * pad {
            return None;
        }
        let ring: Vec<usize> = (0..2 * width + 2 * (height - 2))
            .map(|slot| {
                let (x, z) = Self::cell_of(slot, width, height);
                (z + pad) * pw + x + pad
            })
            .collect();
        let is_water = |i: usize| grid[i / pw][i % pw] == LC_WATER;
        if !ring.iter().any(|&i| is_water(i)) {
            return None;
        }
        let mut dt: Vec<u8> = grid
            .iter()
            .flat_map(|row| row.iter().map(|&c| if c == LC_WATER { DT_MAX } else { 0 }))
            .collect();
        chamfer_3_4_dt(&mut dt, pw, ph);

        Some(Self {
            width,
            height,
            dist: ring.iter().map(|&i| dt[i]).collect(),
        })
    }

    fn cell_of(slot: usize, width: usize, height: usize) -> (usize, usize) {
        let side = height - 2;
        if slot < width {
            (slot, 0)
        } else if slot < 2 * width {
            (slot - width, height - 1)
        } else if slot < 2 * width + side {
            (0, slot - 2 * width + 1)
        } else {
            (width - 1, slot - 2 * width - side + 1)
        }
    }

    fn slot_of(&self, x: usize, z: usize) -> Option<usize> {
        let (w, h) = (self.width, self.height);
        if x >= w || z >= h {
            return None;
        }
        if z == 0 {
            Some(x)
        } else if z == h - 1 {
            Some(w + x)
        } else if x == 0 {
            Some(2 * w + z - 1)
        } else if x == w - 1 {
            Some(2 * w + (h - 2) + z - 1)
        } else {
            None
        }
    }

    /// Shore distance, in DT units, of the border cell at local (x, z). None off the border,
    /// and where the margin saw no water there.
    fn at(&self, x: i32, z: i32) -> Option<u8> {
        let slot = self.slot_of(usize::try_from(x).ok()?, usize::try_from(z).ok()?)?;
        Some(self.dist[slot]).filter(|&d| d > 0)
    }

    /// Whether this rim was read for an area of this size.
    fn fits(&self, width: usize, height: usize) -> bool {
        self.width == width && self.height == height
    }
}

/// Whether the fills put water at `coord`: land-cover water, or water OSM maps where the land
/// cover keeps land. Follows `lc_water_surface` and the polygon fill, which leave a bank over
/// the water dry. One outline for both, or the land cover's edge becomes a shore of its own
/// inside mapped water.
fn holds_water(ground: &Ground, coord: XZPoint) -> bool {
    if ground.is_built_bank(coord) {
        return false;
    }
    let lc = ground.cover_class(coord) == LC_WATER;
    if !lc && (!ground.water_mapped(coord) || ground.slope(coord) > 4) {
        return false;
    }
    let inside = || {
        const MARGIN: i32 = 4;
        [
            (1, 0),
            (-1, 0),
            (0, 1),
            (0, -1),
            (1, 1),
            (1, -1),
            (-1, 1),
            (-1, -1),
        ]
        .iter()
        .all(|&(dx, dz)| {
            ground.water_mapped(XZPoint::new(coord.x + dx * MARGIN, coord.z + dz * MARGIN))
        })
    };
    lc_water_surface(ground, coord, ground.level(coord)).is_some() || inside()
}

/// Run a chamfer DT over the filled water and bake per-cell carve depth.
pub fn compute_big_water_field(
    ground: &Ground,
    xzbbox: &XZBBox,
    stills: &StillWaterSurfaces,
    detail: WaterDetail,
    scale: f64,
) -> BigWaterField {
    water_field_after(None, ground, xzbbox, stills, detail, scale)
}

/// `compute_big_water_field` once the ground changed since `before`, a field of the same detail
/// and scale: a column as far from the shore as then is as deep.
pub(crate) fn water_field_after(
    before: Option<&BigWaterField>,
    ground: &Ground,
    xzbbox: &XZBBox,
    stills: &StillWaterSurfaces,
    detail: WaterDetail,
    scale: f64,
) -> BigWaterField {
    let min_x = xzbbox.min_x();
    let max_x = xzbbox.max_x();
    let min_z = xzbbox.min_z();
    let max_z = xzbbox.max_z();

    // Water bbox from the small land-cover grid, avoiding a full-world scan.
    let (wmin_x, wmin_z, wmax_x, wmax_z) = match ground.water_block_bounds() {
        Some((lx, lz, hx, hz)) => (min_x + lx, min_z + lz, min_x + hx, min_z + hz),
        None => return BigWaterField::empty(),
    };

    // Pad by one for the shore ring (clamped); keeps the DT identical to full-bbox.
    let smin_x = (wmin_x - 1).max(min_x);
    let smax_x = (wmax_x + 1).min(max_x);
    let smin_z = (wmin_z - 1).max(min_z);
    let smax_z = (wmax_z + 1).min(max_z);
    let sw = (smax_x - smin_x + 1) as usize;
    let sh = (smax_z - smin_z + 1) as usize;
    // Cap cells to bound memory; above it, render flat water instead of crashing.
    let total = match sw.checked_mul(sh) {
        Some(t) if t <= MAX_WATER_FIELD_CELLS => t,
        _ => {
            eprintln!("Warning: water area too large for depth carving; rendering flat water");
            return BigWaterField::empty();
        }
    };

    // Seed DT: water = DT_MAX (unreached), shore/land = 0. Water on the area's border starts
    // at its distance to a shore past the border, where the margin was read.
    let area = ((max_x - min_x + 1) as usize, (max_z - min_z + 1) as usize);
    let rim = ground.water_rim().filter(|r| r.fits(area.0, area.1));
    let rim_at = |x: i32, z: i32| rim.and_then(|r| r.at(x - min_x, z - min_z));
    let mut dt = vec![0u8; total];
    dt.par_chunks_mut(sw).enumerate().for_each(|(j, row)| {
        let z = smin_z + j as i32;
        for (cell, x) in row.iter_mut().zip(smin_x..=smax_x) {
            if holds_water(ground, XZPoint::new(x - min_x, z - min_z)) && !stills.leaves_dry(x, z) {
                *cell = rim_at(x, z).unwrap_or(DT_MAX);
            }
        }
    });
    chamfer_3_4_dt(&mut dt, sw, sh);

    field_of(before, dt, (sw, sh), (smin_x, smin_z), detail, scale)
}

/// The field of the water at the distances `dt` from its shores.
fn field_of(
    before: Option<&BigWaterField>,
    dt: Vec<u8>,
    (sw, sh): (usize, usize),
    (smin_x, smin_z): (i32, i32),
    detail: WaterDetail,
    scale: f64,
) -> BigWaterField {
    let mut depth = vec![0u8; dt.len()];
    depth
        .par_chunks_mut(sw.max(1))
        .zip(dt.par_chunks(sw.max(1)))
        .enumerate()
        .for_each(|(j, (row, dt))| {
            let z = smin_z + j as i32;
            for ((cell, &d), x) in row.iter_mut().zip(dt).zip(smin_x..).filter(|c| *c.0 .1 > 0) {
                let was = before.and_then(|b| b.local_idx(x, z).map(|i| (b, i)));
                *cell = match was {
                    Some((b, i)) if b.dist[i] == d => b.depth[i],
                    _ => water_depth_for_cell(x, z, d, detail, scale) as u8,
                };
            }
        });

    BigWaterField {
        depth,
        width: sw,
        height: sh,
        min_x: smin_x,
        min_z: smin_z,
        river: Default::default(),
        deeper_than_crust: detail != WaterDetail::Default,
        has_river: false,
        roads_at_grade: None,
        dist: dt,
        bed: None,
        quays: None,
        weirs: None,
        edges: None,
    }
}

/// In-place two-sweep chamfer-3-4 DT. Input: 0 = shore, `DT_MAX` = water seed.
pub(crate) fn chamfer_3_4_dt(d: &mut [u8], w: usize, h: usize) {
    let step = |v: u8, add: u8| v.saturating_add(add);
    for j in 0..h {
        for i in 0..w {
            let idx = j * w + i;
            if d[idx] == 0 {
                continue;
            }
            let mut best = d[idx];
            if i > 0 {
                best = best.min(step(d[idx - 1], 3));
            }
            if j > 0 {
                best = best.min(step(d[idx - w], 3));
                if i > 0 {
                    best = best.min(step(d[idx - w - 1], 4));
                }
                if i + 1 < w {
                    best = best.min(step(d[idx - w + 1], 4));
                }
            }
            d[idx] = best;
        }
    }
    for j in (0..h).rev() {
        for i in (0..w).rev() {
            let idx = j * w + i;
            if d[idx] == 0 {
                continue;
            }
            let mut best = d[idx];
            if i + 1 < w {
                best = best.min(step(d[idx + 1], 3));
            }
            if j + 1 < h {
                best = best.min(step(d[idx + w], 3));
                if i > 0 {
                    best = best.min(step(d[idx + w - 1], 4));
                }
                if i + 1 < w {
                    best = best.min(step(d[idx + w + 1], 4));
                }
            }
            d[idx] = best;
        }
    }
}

/// Depth, before rounding, at a distance from the shore: the edge's shoal, then a slope that
/// eases off to the deepest bed. From the distance alone: a narrow body is shallow because
/// its middle is near its shores, and no column depends on how far its body runs.
fn slope_depth(dt_eff: f64) -> f64 {
    let run = (dt_eff - f64::from(SHOAL_DT_UNITS)) / 3.0;
    f64::from(MAX_WATER_DEPTH) * (run / SLOPE_RUN).clamp(0.0, 1.0).sqrt()
}

/// How much dunes lift the bed at a distance from the shore: none on the slope by the shore,
/// full height out on the floor. Part of the depth, so beds step a block at a time over them.
fn dune_rise(x: i32, z: i32, dt_eff: f64) -> f64 {
    let run = (dt_eff - f64::from(SHOAL_DT_UNITS)) / 3.0;
    let grown = ((run - DUNE_RUN.0) / (DUNE_RUN.1 - DUNE_RUN.0)).clamp(0.0, 1.0);
    if grown == 0.0 {
        return 0.0;
    }
    let noise = crate::ground_generation::value_noise_01;
    let wx = x + ((noise(x + 901, z + 33, 50) - 0.5) * 30.0) as i32;
    let wz = z + ((noise(x + 17, z + 811, 50) - 0.5) * 30.0) as i32;
    let h = 0.40 * noise(wx + 113, wz + 257, 44)
        + 0.30 * noise(wx + 31, wz + 71, 18)
        + 0.30 * noise(wx + 7, wz + 11, 10);
    DUNE_RISE * grown * ((h - 0.28) / 0.5).clamp(0.0, 1.0)
}

/// Per-cell carve depth, with deterministic contour wobble on the bank lines.
fn water_depth_for_cell(x: i32, z: i32, dt_units: u8, detail: WaterDetail, scale: f64) -> i32 {
    if dt_units == 0 {
        return 0;
    }
    if detail.uses_bowl(scale) {
        return crate::water_detail::bowl_depth(x, z, dt_units, scale);
    }
    let wobble = (crate::ground_generation::value_noise_01(x, z, 12) - 0.5) * 4.0;
    let dt_eff = f64::from(dt_units) + wobble;
    let depth = slope_depth(dt_eff) - dune_rise(x, z, dt_eff);
    // `--water-detail scaled` rounds: flooring drops half a block on every column.
    let depth = if detail.rounds_depth() {
        depth.round()
    } else {
        depth.floor()
    };
    depth as i32
}

/// Safe upper bound on a map's deepest carve, from the pre-repair water mask.
pub fn estimate_max_carve_depth(
    lc_grid: &[Vec<u8>],
    world_width: usize,
    world_height: usize,
) -> i32 {
    let gh = lc_grid.len();
    let gw = lc_grid.first().map_or(0, Vec::len);
    if gw == 0 || gh == 0 {
        return 0;
    }
    let mut dt = vec![0u8; gw * gh];
    let mut any_water = false;
    for (z, row) in lc_grid.iter().enumerate() {
        for (x, &c) in row.iter().enumerate() {
            if c == LC_WATER {
                dt[z * gw + x] = DT_MAX;
                any_water = true;
            }
        }
    }
    if !any_water {
        return 0;
    }
    chamfer_3_4_dt(&mut dt, gw, gh);
    let grid_max_dt = dt.iter().copied().max().unwrap_or(0);
    // Inclusive-span ratio, matching the grid<->block mapping elsewhere (safe upper bound).
    let wr = world_width.saturating_sub(1).max(1) as f64 / gw.saturating_sub(1).max(1) as f64;
    let hr = world_height.saturating_sub(1).max(1) as f64 / gh.saturating_sub(1).max(1) as f64;
    let block_max_dt = f64::from(grid_max_dt) * wr.max(hr).max(1.0);
    slope_depth(block_max_dt + 2.0) as i32
}

/// The run's water options for `bore_crossings`, which the elevation fetch calls without them.
static CROSSING_CARVE: std::sync::RwLock<crate::water_detail::CarveDepth> =
    std::sync::RwLock::new(crate::water_detail::CarveDepth::NONE);

pub fn set_crossing_carve(carve: crate::water_detail::CarveDepth) {
    *CROSSING_CARVE.write().unwrap_or_else(|p| p.into_inner()) = carve;
}

/// Water a tunnel crosses: how deep the carve can dig there, and the lowest terrain of the
/// body it crosses, whose surface stands no lower.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoreCrossing {
    pub depth: i32,
    pub lowest_m: f64,
}

/// A `BoreCrossing` for each land-cover water cell (column, row) a tunnel runs under: the
/// most the carve digs that far from the shore. The heights come from `height_m`, NaN where none.
pub fn bore_crossings(
    lc_grid: &[Vec<u8>],
    world_width: usize,
    world_height: usize,
    cells: &[(usize, usize)],
    height_m: impl Fn(usize, usize) -> f64,
) -> Vec<BoreCrossing> {
    let gh = lc_grid.len();
    let gw = lc_grid.first().map_or(0, Vec::len);
    let is_water = |x: usize, z: usize| lc_grid[z].get(x) == Some(&LC_WATER);
    let cells: Vec<(usize, usize)> = cells
        .iter()
        .copied()
        .filter(|&(x, z)| z < gh && x < gw && is_water(x, z))
        .collect();
    if cells.is_empty() {
        return Vec::new();
    }
    let mut dt: Vec<u8> = (0..gw * gh)
        .map(|i| if is_water(i % gw, i / gw) { DT_MAX } else { 0 })
        .collect();
    chamfer_3_4_dt(&mut dt, gw, gh);
    let wr = world_width.saturating_sub(1).max(1) as f64 / gw.saturating_sub(1).max(1) as f64;
    let hr = world_height.saturating_sub(1).max(1) as f64 / gh.saturating_sub(1).max(1) as f64;
    let ratio = wr.max(hr).max(1.0);

    // The lowest ground of each crossed body, walked once per body from its first crossing.
    let at: FnvHashMap<usize, usize> = cells
        .iter()
        .enumerate()
        .map(|(k, &(x, z))| (z * gw + x, k))
        .collect();
    let mut lowest = vec![f64::INFINITY; cells.len()];
    let mut seen = vec![0u64; (gw * gh).div_ceil(64)];
    for &(x, z) in &cells {
        let start = z * gw + x;
        if bit_get(&seen, start) {
            continue;
        }
        bit_set(&mut seen, start);
        let (mut members, mut low) = (Vec::new(), f64::INFINITY);
        let mut frontier = vec![start];
        while let Some(i) = frontier.pop() {
            if let Some(&k) = at.get(&i) {
                members.push(k);
            }
            let h = height_m(i % gw, i / gw);
            if h.is_finite() {
                low = low.min(h);
            }
            for_each_neighbor(i, gw, gh, |n| {
                if dt[n] != 0 && !bit_get(&seen, n) {
                    bit_set(&mut seen, n);
                    frontier.push(n);
                }
            });
        }
        for k in members {
            lowest[k] = low;
        }
    }

    let carve = *CROSSING_CARVE.read().unwrap_or_else(|p| p.into_inner());
    cells
        .iter()
        .zip(lowest)
        .map(|(&(x, z), lowest_m)| {
            // The farthest from the shore the crossing reaches, a cell either way, and
            // the contour wobble on top.
            let near = (z.saturating_sub(1)..=(z + 1).min(gh - 1))
                .flat_map(|j| (x.saturating_sub(1)..=(x + 1).min(gw - 1)).map(move |i| (i, j)))
                .map(|(i, j)| dt[j * gw + i])
                .max()
                .unwrap_or(0);
            let depth = slope_depth(f64::from(near) * ratio + 2.0) as i32;
            let depth = carve.crossing(depth);
            BoreCrossing { depth, lowest_m }
        })
        .collect()
}

/// Solid blocks left between the deepest water and the bedrock, which lies flat, one layer
/// thick, under and beside water (`BigWaterField::holds_beside`).
const OVER_BEDROCK: i32 = 3;

/// The most blocks water surfaced at `water_y` can go down under its surface block.
fn room_under(water_y: i32) -> i32 {
    (water_y - terrain_floor_y() - OVER_BEDROCK - 1).max(0)
}

/// The depth a column is carved to: within the tiers, and with the bed kept above bedrock.
fn carve_depth(depth: i32, water_y: i32) -> i32 {
    depth.clamp(0, bed::DEEPEST).min(room_under(water_y))
}

/// The depth to dig from `top`, a block or more under the surface where a deck lies there, so
/// that the bed stays where it is beside the deck.
pub(crate) fn carve_under(depth: i32, water_y: i32, top: i32) -> i32 {
    (carve_depth(depth, water_y) - (water_y - top)).max(0)
}

/// The surface the land-cover carve fills a water cell to over terrain at `ground_y`, or
/// None for a bank the snap pulled below its terrain. Interior water above a dip is a step
/// inside the body, not a bank, and keeps its own level.
fn lc_water_surface(ground: &Ground, coord: XZPoint, ground_y: i32) -> Option<i32> {
    let water_y = ground.water_level(coord);
    if ground_y <= water_y {
        Some(water_y)
    } else if ground.is_interior_water(coord) {
        Some(ground_y)
    } else {
        None
    }
}

/// Y of the bed `carve_lc_water_region` lays at (x, z) over terrain at `ground_y`, or None
/// where it carves nothing. The roads it keeps are not known here, so under one this errs
/// deep, which is the safe side for a bore that has to stay under the bed.
pub fn lc_carved_bed(
    ground: &Ground,
    bwf: &BigWaterField,
    coord: XZPoint,
    x: i32,
    z: i32,
    ground_y: i32,
) -> Option<i32> {
    if ground.cover_class(coord) != LC_WATER {
        // Mapped water is dug without the land cover's.
        return bwf.digs(x, z).then(|| {
            let water_y = ground.water_level(coord).min(ground_y);
            water_y - carve_depth(bwf.depth_at(x, z), water_y) - 1
        });
    }
    // The carve only walks the water sub-rect; past it a cell keeps its terrain.
    bwf.local_idx(x, z)?;
    let water_y = lc_water_surface(ground, coord, ground_y)?;
    Some(water_y - carve_depth(bwf.depth_at(x, z), water_y) - 1)
}

/// What a tunnel shell is built of: brick walls and roof, and the rail tunnel's floor.
pub(crate) const BORE_SHELL: &[Block] = &[
    STONE_BRICKS,
    CRACKED_STONE_BRICKS,
    MOSSY_STONE_BRICKS,
    POLISHED_DEEPSLATE,
];

/// Over a bore, or with the opt-in beds also right beside one: they reach down its wall.
pub(crate) fn at_bore(bwf: &BigWaterField, footprint: &RoadMaskBitmap, x: i32, z: i32) -> bool {
    footprint.contains(x, z)
        || (bwf.deeper_than_crust
            && !footprint.is_empty()
            && (-1..=1).any(|dx| (-1..=1).any(|dz| footprint.contains(x + dx, z + dz))))
}

/// The deepest carve up to `depth` that keeps the bed and the block under it on top of a
/// tunnel shell in the column, or None where the shell reaches up into the bed itself.
fn depth_over_bore(editor: &WorldEditor, x: i32, z: i32, water_y: i32, depth: i32) -> Option<i32> {
    // The carve rewrites the column from its surface down to the block under the bed.
    let shell_top = (water_y - depth - 2..=water_y)
        .rev()
        .find(|&y| editor.check_for_block_absolute(x, y, z, Some(BORE_SHELL), None));
    match shell_top {
        Some(top) => {
            let fits = water_y - top - 3;
            (fits >= 0).then_some(fits)
        }
        None => Some(depth),
    }
}

/// Water laid under a support after it stood, as a `natural=water` fill the carve never
/// revisits: the pier or plinth runs on through it to the bed.
pub fn pierce_support_columns(editor: &mut WorldEditor) {
    for ((x, z), block) in editor.support_columns() {
        pierce_column(editor, x, z, block);
    }
}

/// One support column: from where water lies under it, `block` down into the bed.
pub(crate) fn pierce_column(editor: &mut WorldEditor, x: i32, z: i32, block: Block) {
    // Water plants are water too: a foot must not end on top of them.
    const WET: &[Block] = &[
        WATER,
        SEAGRASS,
        TALL_SEAGRASS_BOTTOM,
        TALL_SEAGRASS_TOP,
        KELP,
        KELP_PLANT,
        SEA_PICKLE,
    ];
    let wet = |e: &WorldEditor, y| e.check_for_block_absolute(x, y, z, Some(WET), None);
    let ground = editor.get_ground_level(x, z);
    let foot = (ground - PIERCE_DEEP..=ground + PIERCE_REACH)
        .rev()
        .find(|&y| {
            wet(editor, y)
                && editor
                    .get_block_absolute(x, y + 1, z)
                    .is_some_and(|b| b != AIR && !WET.contains(&b))
        });
    let Some(mut y) = foot else {
        return;
    };
    while y > min_y() && wet(editor, y) {
        editor.set_block_absolute(block, x, y, z, Some(WET), None);
        y -= 1;
    }
    // Two blocks into the bed.
    let into = if editor.vanilla_water() { 2 } else { 0 };
    for y in [y, y - 1].into_iter().take(into).filter(|&y| y > min_y()) {
        editor.set_block_absolute(block, x, y, z, None, Some(&[]));
    }
}

/// Place the underwater stack: water column, a layered bed and vegetation.
pub fn carve_water_column(
    editor: &mut WorldEditor,
    x: i32,
    z: i32,
    water_y: i32,
    depth: i32,
    road_mask: &RoadMaskBitmap,
    bwf: &BigWaterField,
) {
    debug_assert!(
        depth <= bed::DEEPEST,
        "water carve depth {depth} exceeds the max tier"
    );
    let mut depth = carve_depth(depth, water_y);
    // Opt-in beds leave water that stands over a lower neighbour one block deep, or more
    // of its side would show than the default bed does.
    // The calm bed goes on under a step from water to water, or it would leave a wall there.
    let calm = bwf.bed.as_deref().is_some_and(|b| b.options.calm);
    let water = |x, z| calm && bwf.legacy_depth_at(x, z) > 0;
    if depth > 0
        && bwf.deeper_than_crust
        && editor.water_stands_over_neighbour(x, z, water_y, water)
    {
        depth = 0;
    }
    // Bridge piers continue down to the bed, on the ground the beds beside them stand on.
    if let Some(pier) = editor.support_column(x, z) {
        // On through the water, and with the vanilla bed two blocks into it.
        let into = if bwf.bed.is_some() { 2 } else { 0 };
        for y in (water_y - depth - into..=water_y).filter(|&y| y > min_y()) {
            editor.set_block_absolute(pier, x, y, z, None, Some(&[]));
        }
        let bed_y = water_y - depth - 1;
        let fill_from = (bed_y - 12).max(min_y() + 1);
        if fill_from <= bed_y {
            editor.fill_column_absolute(STONE, x, z, fill_from, bed_y, true);
        }
        if bwf.bed.is_some() {
            face_wall(
                editor,
                x,
                z,
                TUFF,
                water_y - deepest_beside(bwf, x, z),
                bed_y,
            );
        }
        return;
    }
    let classic = bwf.bed.is_none();
    let layers = bwf
        .bed
        .as_deref()
        .map(|bed| bed::layers(bwf, bed, x, z, depth));
    let water = if layers.is_some_and(|l| l[0] == MAGMA_BLOCK) {
        BUBBLE_COLUMN
    } else {
        WATER
    };
    for dy in 0..=depth {
        editor.set_block_absolute(water, x, water_y - dy, z, None, Some(&[]));
    }
    clear_stranded_vegetation(editor, x, z, water_y);
    let bed_y = water_y - depth - 1;
    let foot = editor.footing(x, z);
    let is_river = bwf.is_river(x, z);

    // Keep the bed plain near causeways so blobs/veg don't clutter piers.
    let near_bridge = depth >= 2 && !road_mask.is_empty() && bridge_adjacent(road_mask, x, z);

    // Sand along the shore, a vanilla-like gravel floor with big patches further out.
    // A bridge's surroundings keep upstream's plain sand-or-gravel bed.
    let (top_block, under_block) = if let Some(layers) = layers {
        (layers[0], layers[1])
    } else if near_bridge && depth <= 6 {
        if crate::ground_generation::value_noise_01(x, z, 6) < 0.4 && depth <= 3 {
            (SAND, STONE)
        } else {
            (GRAVEL, STONE)
        }
    } else {
        sea_bed(x, z, depth)
    };

    if bed_y > min_y() {
        editor.set_block_absolute(top_block, x, bed_y, z, None, Some(&[]));
    }
    // Supports the gravity-affected bed; dropped onto bedrock at the lowest carve.
    if bed_y - 1 > min_y() {
        editor.set_block_absolute(under_block, x, bed_y - 1, z, None, Some(&[]));
    }
    // The vanilla bed's soil goes two blocks further down.
    let soil = if classic { 2 } else { 4 };
    // Only into natural ground: a tunnel's shell may lie this close under the bed.
    const GROUND: [Block; 7] = [STONE, DIRT, SAND, SANDSTONE, GRAVEL, CLAY, COARSE_DIRT];
    for (below, &block) in layers.iter().flatten().enumerate().skip(2) {
        let y = bed_y - below as i32;
        if y > min_y() {
            editor.set_block_absolute(block, x, y, z, Some(&GROUND), None);
        }
    }
    // Backfill stone so neighbour side-faces never expose air under varied beds.
    let fill_to = (bed_y - soil).max(min_y() + 1);
    // A hole's wall is deeper than the classic bed ever steps: down to the lowest bed beside.
    let beside = if classic {
        0
    } else {
        deepest_beside(bwf, x, z)
    };
    let reach = (beside - depth + 4).max(12);
    let fill_from = (bed_y - reach).max(min_y() + 1);
    if fill_from <= fill_to {
        editor.fill_column_absolute(STONE, x, z, fill_from, fill_to, true);
    }
    // The vanilla bed: what the water beside can see of this column is bed, not rock.
    if !classic {
        face_wall(
            editor,
            x,
            z,
            wall_of(top_block),
            water_y - beside,
            bed_y - 1,
        );
    }

    if let Some(foot) = foot.filter(|_| depth >= 2) {
        for y in [bed_y + 1, bed_y] {
            if y > min_y() {
                editor.set_block_absolute(foot, x, y, z, None, Some(&[]));
            }
        }
    }

    if !classic {
        // The vanilla bed is planted once every fill is in: `plants`.
    } else if is_river {
        // Fresh water: grass only, and from two blocks down so a canal gets some.
        if depth >= 2 && !near_bridge {
            place_river_grass(editor, x, z, water_y, bed_y);
        }
    } else if depth >= 3 && !near_bridge {
        place_underwater_vegetation(editor, x, z, water_y, bed_y, depth);
    }
}

/// The deepest water of the four columns beside (x, z).
fn deepest_beside(bwf: &BigWaterField, x: i32, z: i32) -> i32 {
    [(1, 0), (-1, 0), (0, 1), (0, -1)]
        .iter()
        .map(|&(dx, dz)| bwf.depth_at(x + dx, z + dz))
        .max()
        .unwrap_or(0)
}

/// What a wall under water is made of, by the block on top of its column.
fn wall_of(top: Block) -> Block {
    if top == STONE || top == MAGMA_BLOCK {
        TUFF
    } else {
        top
    }
}

/// Turns the rock of `lo..=hi`, which water beside (x, z) lies against, into `wall`. The
/// ground and ore passes ran before the carve, so without this a step in the bed shows bare
/// stone and ore veins. Only natural rock: nothing built is touched.
fn face_wall(editor: &mut WorldEditor, x: i32, z: i32, wall: Block, lo: i32, hi: i32) {
    for y in lo.max(min_y() + 1)..=hi {
        editor.set_block_absolute(wall, x, y, z, Some(BARE_ROCK), None);
    }
}

const BARE_ROCK: &[Block] = &[
    STONE,
    ANDESITE,
    DIORITE,
    GRANITE,
    DEEPSLATE,
    COAL_ORE,
    IRON_ORE,
    COPPER_ORE,
    GOLD_ORE,
    REDSTONE_ORE,
    LAPIS_ORE,
    DIAMOND_ORE,
    DEEPSLATE_COAL_ORE,
    DEEPSLATE_IRON_ORE,
    DEEPSLATE_COPPER_ORE,
    DEEPSLATE_GOLD_ORE,
    DEEPSLATE_REDSTONE_ORE,
    DEEPSLATE_LAPIS_ORE,
    DEEPSLATE_DIAMOND_ORE,
];

/// Seagrass in clumps on a river bed; kelp and sea pickles are left to the sea.
fn place_river_grass(editor: &mut WorldEditor, x: i32, z: i32, water_y: i32, bed_y: i32) {
    let meadow = crate::ground_generation::ground_noise(x, z, 12, 0x5256_0010);
    if meadow < 0.72 || crate::land_cover::coord_hash(x + 17, z + 31) % 10 >= 5 {
        return;
    }
    let y = bed_y + 1;
    if y + 1 < water_y && crate::land_cover::coord_hash(x + 211, z + 73) % 100 < 35 {
        editor.set_block_absolute(TALL_SEAGRASS_BOTTOM, x, y, z, None, Some(&[AIR]));
        editor.set_block_absolute(TALL_SEAGRASS_TOP, x, y + 1, z, None, Some(&[AIR]));
    } else if y < water_y {
        editor.set_block_absolute(SEAGRASS, x, y, z, None, Some(&[AIR]));
    }
}

/// Bed and the block under it where the water is shallow enough to show the bed: the shore's
/// sand, or the vanilla bed's. Used where water is painted before its depth is known (ESA
/// fringe, under-fills).
pub(crate) fn shallow_bed(editor: &WorldEditor, x: i32, z: i32) -> (Block, Block) {
    editor.fringe_bed(x, z).unwrap_or((SAND, SANDSTONE))
}

/// Bed and the block under it for water `depth` blocks deep (0 = the edge, one water block).
/// The shore band (depth 0..1) is sand, so every bank meets the water on sand; from depth 2 it
/// thins out, block by block, into a vanilla-like floor: gravel, with big patches of clay,
/// dirt, coarse dirt and sand that mix into it along their edges. Upstream's layered bed (domain-warped value noise, jittered depth),
/// without its earthy shallows and soul sand. A pure function of the world position and the
/// depth, so jobs built apart agree at their seams.
pub(crate) fn sea_bed(x: i32, z: i32, depth: i32) -> (Block, Block) {
    if depth <= 1 {
        return (SAND, SANDSTONE);
    }
    let noise = crate::ground_generation::value_noise_01;
    // A block's own share of a border, so the materials mix over a few blocks at each.
    let share = crate::land_cover::coord_hash(x + 131, z + 57) % 1000;
    let mix = share as f64 / 1000.0 - 0.5;
    // Coherent jitter breaks the depth contour into a ragged, smooth sand edge.
    let jn = noise(x + 7, z + 13, 22) + mix * SAND_MIX;
    let d = depth + if jn < 0.34 { -1 } else { i32::from(jn > 0.66) };
    // Domain-warp the sample coords so patches read organic, not circular.
    let wx = x + ((noise(x + 901, z + 33, 52) - 0.5) * 28.0) as i32;
    let wz = z + ((noise(x + 17, z + 811, 52) - 0.5) * 28.0) as i32;
    let vn = |dx, dz, s| noise(wx + dx, wz + dz, s) + mix * SEA_MIX;
    if d <= 1 || (d == 2 && vn(53, 97, 56) > 0.35) {
        return (SAND, SANDSTONE);
    }
    let top = if vn(73, 109, 64) > SEA_CLAY {
        CLAY
    } else if vn(53, 97, 56) > SEA_SAND {
        SAND
    } else if vn(211, 41, 44) > SEA_DIRT {
        DIRT
    } else if vn(311, 17, 50) > SEA_COARSE {
        COARSE_DIRT
    } else {
        GRAVEL
    };
    (top, STONE)
}

/// Patch thresholds of the deep floor (value noise, ~triangular around 0.5).
const SEA_CLAY: f64 = 0.76;
const SEA_SAND: f64 = 0.76;
const SEA_DIRT: f64 = 0.74;
const SEA_COARSE: f64 = 0.76;
/// How far a block's own share moves it over a patch's edge, and over the sand's.
const SEA_MIX: f64 = 0.06;
const SAND_MIX: f64 = 0.5;

/// Strip plants left floating on a freshly carved water surface, leaving piers
/// alone. Reading first avoids filling a section with air per water cell. Only
/// cane and cacti reach a third block, so canopy leaves up there are left be.
fn clear_stranded_vegetation(editor: &mut WorldEditor, x: i32, z: i32, water_y: i32) {
    for y in water_y + 1..=water_y + 3 {
        if editor.get_block_absolute(x, y, z).is_some() {
            let plants = if y <= water_y + 2 {
                crate::ground_decoration::LOOSE_PLANTS
            } else {
                crate::ground_decoration::STACKED_PLANT_PARTS
            };
            editor.set_block_absolute(AIR, x, y, z, Some(plants), None);
        }
    }
    // A trunk rooted on the new surface has to go whole. Trees are placed
    // before the polygon that floods them, and the land-cover water mask is
    // coarser than the carve, so the guards on the tree paths can miss it.
    let above = editor.get_block_absolute(x, water_y + 1, z);
    if above.is_some_and(is_trunk) {
        clear_tree_from(editor, x, water_y + 1, z);
    } else if above.is_some_and(|b| b.name().ends_with("_leaves")) {
        // A leaf resting right on the new surface reads as floating.
        editor.set_block_absolute(AIR, x, water_y + 1, z, None, Some(&[]));
    }
}

fn is_trunk(block: Block) -> bool {
    let name = block.name();
    name.ends_with("_log") || name.ends_with("_stem")
}

pub(crate) fn is_tree_part(block: Block) -> bool {
    is_trunk(block) || block.name().ends_with("_leaves")
}

/// Largest tree the flood will take out. A giant schematic is well under this,
/// and the cap stops a canopy that touches its neighbour from unzipping a wood.
const MAX_TREE_BLOCKS: usize = 4096;

/// Erase the tree connected to (x, y, z). Clearing only the two plant layers
/// would leave the canopy hanging in the air over the water. Blocks are set to
/// air as they are visited, so a revisit sees air and stops; no visited set.
pub(crate) fn clear_tree_from(editor: &mut WorldEditor, x: i32, y: i32, z: i32) {
    clear_tree_within(editor, x, y, z, |_, _| true);
}

/// `clear_tree_from`, visiting only the columns `keep` allows.
pub(crate) fn clear_tree_within(
    editor: &mut WorldEditor,
    x: i32,
    y: i32,
    z: i32,
    keep: impl Fn(i32, i32) -> bool,
) {
    let mut stack = vec![(x, y, z)];
    let mut cleared = 0usize;
    while let Some((cx, cy, cz)) = stack.pop() {
        if cleared >= MAX_TREE_BLOCKS {
            break;
        }
        if !keep(cx, cz)
            || !editor
                .get_block_absolute(cx, cy, cz)
                .is_some_and(is_tree_part)
        {
            continue;
        }
        editor.set_block_absolute(AIR, cx, cy, cz, None, Some(&[]));
        cleared += 1;
        for (dx, dy, dz) in [
            (1, 0, 0),
            (-1, 0, 0),
            (0, 1, 0),
            (0, -1, 0),
            (0, 0, 1),
            (0, 0, -1),
        ] {
            stack.push((cx + dx, cy + dy, cz + dz));
        }
    }
}

/// True if any cell in the 5x5 area around (x, z), center excluded, carries a road/bridge.
fn bridge_adjacent(road_mask: &RoadMaskBitmap, x: i32, z: i32) -> bool {
    for dz in -2..=2 {
        for dx in -2..=2 {
            if (dx != 0 || dz != 0) && road_mask.contains(x + dx, z + dz) {
                return true;
            }
        }
    }
    false
}

/// Clumped underwater vegetation on a carved bed: SEAGRASS/TALL_SEAGRASS/SEA_PICKLE
/// meadows, with rarer KELP columns in deeper water. Ported from the Teddy fork.
fn place_underwater_vegetation(
    editor: &mut WorldEditor,
    x: i32,
    z: i32,
    water_y: i32,
    bed_top: i32,
    depth: i32,
) {
    // Two decorrelated noise fields gate clumpy meadows instead of pepper-shot cells.
    let field_noise = crate::ground_generation::value_noise_01(x + 53, z + 89, 30);
    let cluster_noise = crate::ground_generation::value_noise_01(x + 401, z + 17, 10);
    let combined = field_noise * cluster_noise;

    // KELP: deep cells where both noises ring high; tip caps the column.
    let kelp_pick = (crate::land_cover::coord_hash(x + 91, z + 41) % 100) as i32;
    if depth >= 4 && field_noise > 0.78 && cluster_noise > 0.80 && kelp_pick < 25 {
        let plant_top_full = water_y - 1;
        let plant_bottom = bed_top + 1;
        let avail = plant_top_full - plant_bottom;
        if avail >= 3 {
            let hgt_pick = (crate::land_cover::coord_hash(x + 211, z + 503) % 100) as i32;
            let share = 30 + hgt_pick * 70 / 100;
            let used = ((avail as i64 * share as i64) / 100) as i32;
            let used = used.max(3).min(avail);
            let plant_top = plant_bottom + used;
            // Replace water, never air, so plants don't grow into the bed or float.
            for y in plant_bottom..plant_top {
                editor.set_block_absolute(KELP_PLANT, x, y, z, None, Some(&[AIR]));
            }
            editor.set_block_absolute(KELP, x, plant_top, z, None, Some(&[AIR]));
        }
        return;
    }

    // Seagrass meadow mix: 50% SEAGRASS, 35% TALL_SEAGRASS, 15% SEA_PICKLE.
    if combined > 0.42 {
        let dropout = crate::land_cover::coord_hash(x + 17, z + 31) % 10;
        if dropout < 4 {
            let plant_y = bed_top + 1;
            if plant_y < water_y {
                let pick = (crate::land_cover::coord_hash(x + 211, z + 73) % 100) as i32;
                if pick < 50 {
                    editor.set_block_absolute(SEAGRASS, x, plant_y, z, None, Some(&[AIR]));
                } else if pick < 85 && plant_y + 1 < water_y {
                    editor.set_block_absolute(
                        TALL_SEAGRASS_BOTTOM,
                        x,
                        plant_y,
                        z,
                        None,
                        Some(&[AIR]),
                    );
                    editor.set_block_absolute(
                        TALL_SEAGRASS_TOP,
                        x,
                        plant_y + 1,
                        z,
                        None,
                        Some(&[AIR]),
                    );
                } else {
                    editor.set_block_absolute(SEA_PICKLE, x, plant_y, z, None, Some(&[AIR]));
                }
            }
        }
    }
}

/// Post-pass carving every LC_WATER cell, so ESA-only water gets depth too.
pub fn carve_lc_water_pass(
    editor: &mut WorldEditor,
    ground: &Ground,
    xzbbox: &XZBBox,
    bwf: &BigWaterField,
    road_mask: &RoadMaskBitmap,
    tunnel_footprint: &RoadMaskBitmap,
    bridge_surface: &BridgeSurfaceMap,
) {
    // The whole area: river beds over bores lie outside the water sub-rect too.
    carve_lc_water_region(
        editor,
        ground,
        xzbbox,
        bwf,
        road_mask,
        tunnel_footprint,
        bridge_surface,
        xzbbox.min_x(),
        xzbbox.max_x(),
        xzbbox.min_z(),
        xzbbox.max_z(),
    );
}

/// `carve_lc_water_pass` restricted to the inclusive `[iter_min..=iter_max]` block
/// range (intersected with the water sub-rect). Per-tile callers pass strict tile
/// bounds; writes are vertical-only so output is identical regardless of tiling.
#[allow(clippy::too_many_arguments)]
pub fn carve_lc_water_region(
    editor: &mut WorldEditor,
    ground: &Ground,
    xzbbox: &XZBBox,
    bwf: &BigWaterField,
    road_mask: &RoadMaskBitmap,
    tunnel_footprint: &RoadMaskBitmap,
    bridge_surface: &BridgeSurfaceMap,
    iter_min_x: i32,
    iter_max_x: i32,
    iter_min_z: i32,
    iter_max_z: i32,
) {
    let off_x = xzbbox.min_x();
    let off_z = xzbbox.min_z();
    // Only the water sub-rect can hold LC_WATER cells; intersect it with the range.
    let x0 = bwf.min_x.max(iter_min_x);
    let x1 = (bwf.min_x + bwf.width as i32 - 1).min(iter_max_x);
    let z0 = bwf.min_z.max(iter_min_z);
    let z1 = (bwf.min_z + bwf.height as i32 - 1).min(iter_max_z);
    for z in z0..=z1 {
        for x in x0..=x1 {
            let coord = XZPoint::new(x - off_x, z - off_z);
            if ground.cover_class(coord) != LC_WATER || editor.in_fountain(x, z) {
                continue;
            }
            let Some(water_y) = lc_water_surface(ground, coord, editor.get_ground_level(x, z))
            else {
                continue;
            };
            // Keep road surfaces, except over water a bridge spans.
            let Some(top) = bridge_surface.dig_top(x, z, water_y, road_mask.contains(x, z)) else {
                continue;
            };
            let mut depth = carve_under(bwf.depth_at(x, z), water_y, top);
            let water_y = top;
            // A bore runs under the bed wherever the water leaves it room, so the column
            // over it is carved like the rest of the body. Where it cannot, up a portal
            // ramp or on the world's floor, the bed stops on top of the shell instead.
            if at_bore(bwf, tunnel_footprint, x, z) {
                match depth_over_bore(editor, x, z, water_y, depth) {
                    Some(fits) => depth = fits,
                    None => continue,
                }
            }
            carve_water_column(editor, x, z, water_y, depth, road_mask, bwf);
        }
    }
    if bwf.bed.is_some() {
        seal_caves_beside(
            editor,
            ground,
            xzbbox,
            bwf,
            (x0 - 1, x1 + 1, z0 - 1, z1 + 1),
            (iter_min_x, iter_max_x, iter_min_z, iter_max_z),
            tunnel_footprint,
        );
    }
    deepen_mapped_water(
        editor,
        ground,
        xzbbox,
        bwf,
        road_mask,
        tunnel_footprint,
        bridge_surface,
        // River beds lie outside the water sub-rect too.
        if bwf.has_river {
            (iter_min_x, iter_max_x, iter_min_z, iter_max_z)
        } else {
            (x0, x1, z0, z1)
        },
    );
    let area = (iter_min_x, iter_max_x, iter_min_z, iter_max_z);
    if let Some(quays) = bwf.quays.as_deref() {
        quays::build_walls(editor, ground, (off_x, off_z), bwf, quays, area);
    }
    if let Some(edges) = bwf.edges.as_deref() {
        edges::build(
            editor,
            ground,
            (off_x, off_z),
            bwf,
            edges,
            bridge_surface,
            area,
        );
    }
    if let Some(weirs) = bwf.weirs.as_ref() {
        quays::build_weirs(editor, ground, (off_x, off_z), bwf, weirs, area);
    }
    if let Some(falls) = ground.falls() {
        crate::falls::build_dams(editor, ground, (off_x, off_z), falls, area);
        crate::falls::build_boulders(editor, ground, (off_x, off_z), falls, area);
    }
    if let Some(bed) = bwf.bed.as_deref() {
        plants::Planting {
            editor,
            ground,
            origin: (off_x, off_z),
            field: bwf,
            bed,
            roads: road_mask,
            area: (iter_min_x, iter_max_x, iter_min_z, iter_max_z),
        }
        .plant(bed.options.plants, bed.options.coral);
    }
}

/// Rock for the cave air the deeper water would reach: under a bed and beside one, below
/// where the classic bed goes, so no water runs into a cave. Nothing built lies there: tunnels,
/// stations and cellars keep the water over and beside them shallow.
fn seal_caves_beside(
    editor: &mut WorldEditor,
    ground: &Ground,
    xzbbox: &XZBBox,
    bwf: &BigWaterField,
    (x0, x1, z0, z1): (i32, i32, i32, i32),
    (min_x, max_x, min_z, max_z): (i32, i32, i32, i32),
    tunnel_footprint: &RoadMaskBitmap,
) {
    // Cave air, and the cave growth running water breaks.
    let mut open = vec![
        AIR,
        CAVE_VINES,
        CAVE_VINES_PLANT,
        GLOW_LICHEN,
        MOSS_CARPET,
        AZALEA,
        FLOWERING_AZALEA,
        SPORE_BLOSSOM,
        BIG_DRIPLEAF,
        BIG_DRIPLEAF_STEM,
        SMALL_DRIPLEAF_LOWER,
        SMALL_DRIPLEAF_UPPER,
        SCULK_VEIN,
        RED_MUSHROOM,
        BROWN_MUSHROOM,
        GRASS,
        TALL_GRASS_BOTTOM,
        TALL_GRASS_TOP,
        FERN,
        LARGE_FERN_LOWER,
        LARGE_FERN_UPPER,
        COBWEB,
        SNOW_LAYER,
    ];
    open.extend(VINES);
    let water_y =
        |x: i32, z: i32| ground.water_level(XZPoint::new(x - xzbbox.min_x(), z - xzbbox.min_z()));
    for z in z0.max(min_z)..=z1.min(max_z) {
        for x in x0.max(min_x)..=x1.min(max_x) {
            let (mut lowest, mut deepest, mut surface) = (i32::MAX, 0, i32::MIN);
            for (dx, dz) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] {
                let depth = bwf.depth_at(x + dx, z + dz);
                if depth > 0 {
                    let top = water_y(x + dx, z + dz);
                    lowest = lowest.min(top - depth - 1);
                    surface = surface.max(top);
                    deepest = deepest.max(depth);
                }
            }
            if deepest == 0 {
                continue;
            }
            // Under its own water from the bed that was laid, which a road or a bore leaves
            // higher than the field says. Beside water, up to the surface, or a cave there
            // takes it; over a bore only as far as the classic bed reaches.
            let water = |y| editor.check_for_block_absolute(x, y, z, Some(&[WATER]), None);
            let mut bed_y = water_y(x, z);
            let hi = if water(bed_y) {
                while bed_y > min_y() && water(bed_y) {
                    bed_y -= 1;
                }
                bed_y
            } else {
                let bore = at_bore(bwf, tunnel_footprint, x, z);
                let top = surface - if bore { MAX_WATER_DEPTH + 1 } else { 0 };
                top.min(editor.get_ground_level(x, z) - 1)
            };
            for y in (lowest - 3).max(min_y() + 1)..=hi {
                editor.set_block_absolute(STONE, x, y, z, Some(&open), None);
            }
        }
    }
}

/// Mapped water outside the land cover's that a fill left one block deep, dug to its depth: a
/// closed way drawn as a sheet of water, and a column over a bore now that its shell is
/// built. Land-cover water was handled by the carve.
#[allow(clippy::too_many_arguments)]
fn deepen_mapped_water(
    editor: &mut WorldEditor,
    ground: &Ground,
    xzbbox: &XZBBox,
    bwf: &BigWaterField,
    road_mask: &RoadMaskBitmap,
    tunnel_footprint: &RoadMaskBitmap,
    bridge_surface: &BridgeSurfaceMap,
    (x0, x1, z0, z1): (i32, i32, i32, i32),
) {
    // A still surface stands at most this far over the terrain (`MAX_STILL_FILL_DROP`).
    const SURFACE_REACH: i32 = 20;
    for z in z0.max(xzbbox.min_z())..=z1.min(xzbbox.max_z()) {
        for x in x0.max(xzbbox.min_x())..=x1.min(xzbbox.max_x()) {
            if !bwf.digs(x, z) || editor.in_fountain(x, z) {
                continue;
            }
            let coord = XZPoint::new(x - xzbbox.min_x(), z - xzbbox.min_z());
            if ground.cover_class(coord) == LC_WATER {
                continue;
            }
            let ground_y = editor.get_ground_level(x, z);
            let lowest = ground.water_level(coord).min(ground_y);
            let Some(water_y) = (lowest..=ground_y + SURFACE_REACH)
                .rev()
                .find(|&y| editor.check_for_block_absolute(x, y, z, Some(&[WATER]), None))
            else {
                continue;
            };
            let Some(top) = bridge_surface.dig_top(x, z, water_y, road_mask.contains(x, z)) else {
                continue;
            };
            let depth = carve_under(bwf.depth_at(x, z), water_y, top);
            let water_y = top;
            let depth = if at_bore(bwf, tunnel_footprint, x, z) {
                depth_over_bore(editor, x, z, water_y, depth)
            } else {
                // A column a fill already dug keeps what was put into its water since.
                let dug = editor.check_for_block_absolute(x, water_y - 1, z, Some(&[WATER]), None);
                (!dug).then_some(depth)
            };
            if let Some(depth) = depth {
                carve_water_column(editor, x, z, water_y, depth, road_mask, bwf);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tunnel under a canal two cells wide needs less room than one under the middle of a
    /// wide lake, and each crossing knows the lowest ground of the body it crosses.
    #[test]
    fn a_crossing_knows_its_water_body() {
        let (w, h) = (80usize, 40usize);
        // A canal at x 5..7 and a lake over x 20..75, z 2..38.
        let grid: Vec<Vec<u8>> = (0..h)
            .map(|z| {
                (0..w)
                    .map(|x| {
                        if (5..7).contains(&x) || ((20..75).contains(&x) && (2..38).contains(&z)) {
                            LC_WATER
                        } else {
                            0
                        }
                    })
                    .collect()
            })
            .collect();
        let height = |x: usize, _z: usize| if x < 10 { 12.0 } else { 3.0 + x as f64 * 0.01 };
        let cells = [(5, 20), (47, 20), (2, 20)];
        let crossings = bore_crossings(&grid, w, h, &cells, height);
        // The dry cell is no crossing.
        assert_eq!(crossings.len(), 2);
        let (canal, lake) = (crossings[0], crossings[1]);
        assert!(canal.depth <= 2, "{canal:?}");
        // The middle of the lake is the deepest point of the area, and no shallower here
        // than the carve floor counts with.
        assert!(
            lake.depth >= estimate_max_carve_depth(&grid, w, h),
            "{lake:?}"
        );
        assert!(lake.depth <= MAX_WATER_DEPTH);
        assert!(lake.depth > canal.depth);
        assert_eq!(canal.lowest_m, 12.0);
        assert!((lake.lowest_m - 3.2).abs() < 1e-9, "{lake:?}");
    }

    #[test]
    fn dt_distance_from_shore() {
        let (w, h) = (7usize, 7usize);
        let mut d = vec![0u8; w * h];
        for j in 1..6 {
            for i in 1..6 {
                d[j * w + i] = DT_MAX;
            }
        }
        chamfer_3_4_dt(&mut d, w, h);
        assert_eq!(d[0], 0, "shore stays 0");
        assert_eq!(d[w + 1], 3, "edge water is one ortho step from shore");
        assert_eq!(d[3 * w + 3], 9, "centre is three ortho steps in");
    }

    #[test]
    fn depth_zero_inside_shoal_and_on_land() {
        for x in 0..200 {
            assert_eq!(water_depth_for_cell(x, 0, 0, WaterDetail::Default, 1.0), 0);
            assert_eq!(water_depth_for_cell(x, 0, 3, WaterDetail::Default, 1.0), 0);
        }
    }

    #[test]
    fn rounded_depth_is_never_shallower() {
        for dt in 1..=u8::MAX {
            let floored = water_depth_for_cell(40, 70, dt, WaterDetail::Default, 1.0);
            let rounded = water_depth_for_cell(40, 70, dt, WaterDetail::Scaled, 1.0);
            assert!((floored..=floored + 1).contains(&rounded), "dt {dt}");
        }
    }

    /// Straight out from any shore the bed goes down a block at a time, past the dunes too,
    /// and by the shore, short of the dunes, never comes up by more than the contour's wobble.
    #[test]
    fn the_bed_goes_down_from_the_shore_a_block_at_a_time() {
        let plain = WaterDetail::Default;
        let depth = |x, d: i32| water_depth_for_cell(x, d, (3 * d).min(255) as u8, plain, 1.0);
        let (mut deepest, mut turned) = (0, 0);
        for x in 0..400 {
            for d in 1..120 {
                let (here, out, beside) = (depth(x, d), depth(x, d + 1), depth(x + 1, d));
                assert!(
                    (out - here).abs() <= 1 && (beside - here).abs() <= 1,
                    "({x}, {d})"
                );
                turned += i32::from(d < 14 && out < here);
                deepest = deepest.max(here);
            }
        }
        assert_eq!(deepest, MAX_WATER_DEPTH);
        assert_eq!(turned, 0, "the slope by the shore turns back up");
    }

    #[test]
    fn a_body_cut_by_the_border_is_carved_as_the_area_beside_it_carves_it() {
        // The shore lies ten blocks west of the area, in the margin around it.
        let (pad, side) = (40usize, 80usize);
        let padded = |x: usize, _z: usize| x >= 30;
        let full_side = side + 2 * pad;
        let full =
            crate::ground::test_support::ground_with_water(full_side, full_side, 0.0, padded);
        let full_bbox =
            XZBBox::rect_from_min_max(0, 0, full_side as i32 - 1, full_side as i32 - 1).unwrap();
        let whole = compute_big_water_field(
            &full,
            &full_bbox,
            &Default::default(),
            WaterDetail::Default,
            1.0,
        );

        let grid: Vec<Vec<u8>> = (0..full_side)
            .map(|z| {
                (0..full_side)
                    .map(|x| if padded(x, z) { LC_WATER } else { 0 })
                    .collect()
            })
            .collect();
        let rim = WaterRim::from_padded(&grid, pad, side, side).expect("water on the border");
        let area = crate::ground::test_support::ground_with_water(side, side, 0.0, |x, z| {
            padded(x + pad, z + pad)
        });
        let piece = crate::ground::test_support::with_water_rim(area, rim);
        let (lo, hi) = (pad as i32, (pad + side) as i32 - 1);
        let bbox = XZBBox::rect_from_min_max(lo, lo, hi, hi).unwrap();
        let cut = compute_big_water_field(
            &piece,
            &bbox,
            &Default::default(),
            WaterDetail::Default,
            1.0,
        );
        for z in lo..=hi {
            for x in lo..=hi {
                assert_eq!(cut.depth_at(x, z), whole.depth_at(x, z), "({x}, {z})");
            }
        }
        // Without the margin the border would read as open water a shore's width out.
        assert!(cut.depth_at(lo, lo + 40) < MAX_WATER_DEPTH);
    }

    /// A river the land cover knows in its middle only, between mapped banks: one slope from
    /// the mapped edge, with nothing where the land cover's water begins.
    #[test]
    fn mapped_water_and_the_land_covers_make_one_bed() {
        use crate::land_cover::{InlandWater, LandCoverData};
        const SIDE: usize = 80;
        let bbox = XZBBox::rect_from_min_max(0, 0, SIDE as i32 - 1, SIDE as i32 - 1).unwrap();
        let ground = |lc: std::ops::Range<usize>, mapped: std::ops::Range<usize>| {
            let mut inland = InlandWater::new(SIDE, SIDE);
            let mut grid = vec![vec![10u8; SIDE]; SIDE];
            for (z, row) in grid.iter_mut().enumerate() {
                row[lc.clone()].fill(LC_WATER);
                mapped.clone().for_each(|x| inland.set(x, z));
            }
            crate::ground::test_support::ground_with_land_cover_and_elevation(
                LandCoverData {
                    grid,
                    water_distance: vec![vec![0; SIDE]; SIDE],
                    water_blend_cache: Default::default(),
                    beach_tiles: Default::default(),
                    inland_water: {
                        inland.set_mapped(inland.clone());
                        inland
                    },
                    width: SIDE,
                    height: SIDE,
                    cells_per_meter: 1.0,
                },
                SIDE,
                SIDE,
            )
        };
        let field = |g: &Ground| {
            compute_big_water_field(g, &bbox, &Default::default(), WaterDetail::Default, 1.0)
        };
        let whole = field(&ground(20..60, 0..0));
        let mapped = field(&ground(32..48, 20..60));
        let unknown = field(&ground(0..0, 20..60));
        for z in 0..SIDE as i32 {
            for x in 0..SIDE as i32 {
                assert_eq!(mapped.depth_at(x, z), whole.depth_at(x, z), "({x}, {z})");
                assert_eq!(unknown.depth_at(x, z), whole.depth_at(x, z), "({x}, {z})");
            }
        }
        assert!(whole.depth_at(40, 40) >= 3 && whole.depth_at(20, 40) == 0);
    }

    #[test]
    fn a_rim_without_water_on_the_border_is_none() {
        let grid = vec![vec![0u8; 20]; 20];
        assert!(WaterRim::from_padded(&grid, 5, 10, 10).is_none());
        let mut lake = grid.clone();
        lake[10][10] = LC_WATER;
        assert!(WaterRim::from_padded(&lake, 5, 10, 10).is_none());
        lake[5][9] = LC_WATER;
        let rim = WaterRim::from_padded(&lake, 5, 10, 10).expect("water on the top row");
        assert_eq!(rim.at(4, 0), Some(3));
        assert_eq!(rim.at(5, 5), None);
    }

    #[test]
    fn estimate_no_water_is_zero() {
        let grid = vec![vec![0u8; 16]; 16];
        assert_eq!(estimate_max_carve_depth(&grid, 16, 16), 0);
    }

    #[test]
    fn estimate_large_open_water_reaches_max() {
        let grid = vec![vec![LC_WATER; 32]; 32];
        assert_eq!(estimate_max_carve_depth(&grid, 32, 32), 6);
    }

    #[test]
    fn grid_span_covers_all_mapped_blocks() {
        // Brute-force every block that samples into grid cells [1,2]; the span must cover them.
        let (world_dim, grid_dim) = (100usize, 10usize);
        let (g_lo, g_hi) = (1usize, 2usize);
        let (lo, hi) = grid_span_to_block_span(g_lo, g_hi, world_dim, grid_dim);
        for bx in 0..world_dim {
            let gx =
                ((bx as f64 / (world_dim - 1) as f64) * (grid_dim - 1) as f64).round() as usize;
            if gx >= g_lo && gx <= g_hi {
                assert!(
                    bx as i32 >= lo && bx as i32 <= hi,
                    "block {bx} (grid {gx}) not covered by span [{lo},{hi}]"
                );
            }
        }
    }

    #[test]
    fn bridge_adjacent_detects_neighborhood() {
        let bbox = XZBBox::rect_from_min_max(0, 0, 31, 31).unwrap();
        let mut mask = RoadMaskBitmap::new(&bbox);
        mask.set(12, 10);
        assert!(
            bridge_adjacent(&mask, 10, 10),
            "two cells away is inside the 5x5 area"
        );
        assert!(
            !bridge_adjacent(&mask, 15, 15),
            "three cells away is outside"
        );
        assert!(
            !bridge_adjacent(&mask, 12, 10),
            "the road cell itself is excluded"
        );
        let empty = RoadMaskBitmap::new(&bbox);
        assert!(!bridge_adjacent(&empty, 10, 10));
    }

    #[test]
    fn carving_under_a_pier_runs_the_pier_down_to_the_bed() {
        use crate::block_definitions::STONE_BRICKS;
        use crate::coordinate_system::geographic::LLBBox;
        let bbox = XZBBox::rect_from_min_max(0, 0, 31, 31).unwrap();
        let llbbox = LLBBox::new(54.6, 9.9, 54.61, 9.91).unwrap();
        let mut editor =
            WorldEditor::new(std::path::PathBuf::from("/dev/null/unused"), &bbox, llbbox);
        let mask = RoadMaskBitmap::new(&bbox);
        let bwf = BigWaterField::empty();
        editor.register_support_column(10, 10, STONE_BRICKS);
        carve_water_column(&mut editor, 10, 10, 5, 4, &mask, &bwf);
        carve_water_column(&mut editor, 11, 10, 5, 4, &mask, &bwf);
        for y in 1..=5 {
            assert!(editor.check_for_block_absolute(10, y, 10, Some(&[STONE_BRICKS]), None));
        }
        assert!(editor.check_for_block_absolute(10, 0, 10, Some(&[STONE]), None));
        assert!(editor.check_for_block_absolute(11, 5, 10, Some(&[WATER]), None));
    }

    #[test]
    fn water_laid_under_a_plinth_after_it_stood_gives_way_to_it() {
        use crate::block_definitions::{GRAVEL, POLISHED_ANDESITE, STONE_BRICKS};
        use crate::coordinate_system::geographic::LLBBox;
        let bbox = XZBBox::rect_from_min_max(0, 0, 31, 31).unwrap();
        let llbbox = LLBBox::new(54.6, 9.9, 54.61, 9.91).unwrap();
        let mut editor =
            WorldEditor::new(std::path::PathBuf::from("/dev/null/unused"), &bbox, llbbox);
        // A floor over two blocks of water at (10, 10); the same water open beside it.
        for x in [10, 11] {
            editor.set_block_absolute(GRAVEL, x, -3, 10, None, None);
            editor.set_block_absolute(WATER, x, -2, 10, None, None);
            editor.set_block_absolute(WATER, x, -1, 10, None, None);
        }
        editor.set_block_absolute(POLISHED_ANDESITE, 10, 0, 10, None, None);
        editor.register_support_column(10, 10, STONE_BRICKS);
        editor.register_support_column(11, 10, STONE_BRICKS);
        pierce_support_columns(&mut editor);
        for y in [-2, -1] {
            assert!(editor.check_for_block_absolute(10, y, 10, Some(&[STONE_BRICKS]), None));
            assert!(editor.check_for_block_absolute(11, y, 10, Some(&[WATER]), None));
        }
        assert!(editor.check_for_block_absolute(10, -3, 10, Some(&[GRAVEL]), None));

        // A model's foot that stops short of a deep bed goes on down to it.
        editor.set_block_absolute(GRAVEL, 20, -30, 10, None, None);
        for y in -29..-3 {
            editor.set_block_absolute(WATER, 20, y, 10, None, None);
        }
        editor.set_block_absolute(KELP_PLANT, 20, -29, 10, Some(&[WATER]), None);
        editor.set_block_absolute(KELP, 20, -28, 10, Some(&[WATER]), None);
        editor.set_block_absolute(STONE_BRICKS, 20, -3, 10, None, None);
        pierce_column(&mut editor, 20, 10, STONE_BRICKS);
        for y in -29..-3 {
            assert!(editor.check_for_block_absolute(20, y, 10, Some(&[STONE_BRICKS]), None));
        }
    }

    /// A lake 100 blocks across, flat at Y 0, deep enough in the middle for the deepest bed.
    fn lake() -> (XZBBox, Ground) {
        let bbox = XZBBox::rect_from_min_max(0, 0, 119, 119).unwrap();
        let ground = crate::ground::test_support::ground_with_water(120, 120, 0.0, |x, z| {
            (10..110).contains(&x) && (10..110).contains(&z)
        });
        (bbox, ground)
    }

    fn lake_editor<'a>(bbox: &'a XZBBox, ground: &Ground) -> WorldEditor<'a> {
        use crate::coordinate_system::geographic::LLBBox;
        let llbbox = LLBBox::new(54.6, 9.9, 54.61, 9.91).unwrap();
        let mut editor =
            WorldEditor::new(std::path::PathBuf::from("/dev/null/unused"), bbox, llbbox);
        editor.set_ground(std::sync::Arc::new(ground.clone()));
        editor
    }

    fn carve_lake(
        editor: &mut WorldEditor,
        ground: &Ground,
        bbox: &XZBBox,
        bwf: &BigWaterField,
        tunnel_footprint: &RoadMaskBitmap,
    ) {
        carve_lc_water_region(
            editor,
            ground,
            bbox,
            bwf,
            &RoadMaskBitmap::new_empty(),
            tunnel_footprint,
            &BridgeSurfaceMap::empty(),
            bbox.min_x(),
            bbox.max_x(),
            bbox.min_z(),
            bbox.max_z(),
        );
    }

    /// The reported pale stripes: over a bore the carve stopped at the water's surface and
    /// left a ridge of bed a block under it. A bore under the bed gets the lake's column.
    #[test]
    fn a_bore_under_the_bed_gets_the_column_the_rest_of_the_lake_gets() {
        use crate::block_definitions::STONE_BRICKS;
        let _g = crate::world_editor::FLOOR_TEST_LOCK
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        let (bbox, ground) = lake();
        let bwf = compute_big_water_field(
            &ground,
            &bbox,
            &Default::default(),
            WaterDetail::Default,
            1.0,
        );
        let bed_at = |x: i32, z: i32| {
            lc_carved_bed(&ground, &bwf, XZPoint::new(x, z), x, z, 0).expect("lake")
        };
        let mut plain = lake_editor(&bbox, &ground);
        let mut bored = lake_editor(&bbox, &ground);
        let mut footprint = RoadMaskBitmap::new(&bbox);
        // From a shore to the middle, roofed two under the bed with the block under it between.
        let columns: Vec<(i32, i32)> = (12..=60)
            .flat_map(|x| (58..=62).map(move |z| (x, z)))
            .collect();
        for &(x, z) in &columns {
            footprint.set(x, z);
            let bed = bed_at(x, z);
            for y in bed - 7..=bed - 2 {
                bored.set_block_absolute(STONE_BRICKS, x, y, z, None, None);
            }
        }
        carve_lake(
            &mut plain,
            &ground,
            &bbox,
            &bwf,
            &RoadMaskBitmap::new_empty(),
        );
        carve_lake(&mut bored, &ground, &bbox, &bwf, &footprint);

        assert!(bed_at(60, 60) <= -5, "the middle is deep");
        for &(x, z) in &columns {
            let bed = bed_at(x, z);
            for y in bed - 1..=3 {
                assert_eq!(
                    bored.get_block_absolute(x, y, z),
                    plain.get_block_absolute(x, y, z),
                    "column over the bore differs at ({x}, {y}, {z}), bed {bed}"
                );
            }
            assert!(
                bored.check_for_block_absolute(x, bed - 2, z, Some(&[STONE_BRICKS]), None),
                "the carve cut the roof at ({x}, {z})"
            );
        }
    }

    /// A tunnel under a river bed keeps its roof, and the carve over it matches a river's.
    #[test]
    fn river_bed_respects_tunnels() {
        use crate::block_definitions::STONE_BRICKS;
        let _g = crate::world_editor::FLOOR_TEST_LOCK
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        let (bbox, ground) = lake();
        let mut bwf = compute_big_water_field(
            &ground,
            &bbox,
            &Default::default(),
            WaterDetail::Default,
            1.0,
        );
        bwf.set_river_bed(crate::river_bed::RiverBedField::uniform(0, 0, 120, 120, 4));
        let bed_at = |x: i32, z: i32| {
            lc_carved_bed(&ground, &bwf, XZPoint::new(x, z), x, z, 0).expect("lake")
        };
        let mut plain = lake_editor(&bbox, &ground);
        let mut bored = lake_editor(&bbox, &ground);
        let mut footprint = RoadMaskBitmap::new(&bbox);
        let columns: Vec<(i32, i32)> = (12..=60)
            .flat_map(|x| (58..=62).map(move |z| (x, z)))
            .collect();
        for &(x, z) in &columns {
            footprint.set(x, z);
            let bed = bed_at(x, z);
            for y in bed - 7..=bed - 2 {
                bored.set_block_absolute(STONE_BRICKS, x, y, z, None, None);
            }
        }
        carve_lake(
            &mut plain,
            &ground,
            &bbox,
            &bwf,
            &RoadMaskBitmap::new_empty(),
        );
        carve_lake(&mut bored, &ground, &bbox, &bwf, &footprint);
        assert_eq!(bed_at(60, 60), -5, "the river depth, not the lake's");
        for &(x, z) in &columns {
            let bed = bed_at(x, z);
            for y in bed - 1..=3 {
                assert_eq!(
                    bored.get_block_absolute(x, y, z),
                    plain.get_block_absolute(x, y, z)
                );
            }
            for y in bed - 7..=bed - 2 {
                assert!(
                    bored.check_for_block_absolute(x, y, z, Some(&[STONE_BRICKS]), None),
                    "the carve replaced a tunnel block at ({x}, {y}, {z})"
                );
            }
        }
    }

    #[test]
    fn deepening_lakes_and_rivers_keeps_the_floor_of_a_fountain() {
        use crate::block_definitions::SMOOTH_STONE;
        let _g = crate::world_editor::FLOOR_TEST_LOCK
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        let (bbox, ground) = lake();
        let stills = Default::default();
        let mut bwf = compute_big_water_field(&ground, &bbox, &stills, WaterDetail::Default, 1.0);
        bwf.set_river_bed(crate::river_bed::RiverBedField::uniform(2, 40, 6, 20, 3));
        let mut editor = lake_editor(&bbox, &ground);
        // One basin over lake pixels and one on a mapped river outside the lake.
        let basins = [(60, 60), (4, 50)];
        for (x, z) in basins {
            editor.mark_fountain(x, z);
            for col in [x, x + 1] {
                editor.set_block_absolute(WATER, col, 0, z, None, None);
                editor.set_block_absolute(SMOOTH_STONE, col, -1, z, None, None);
            }
        }
        carve_lake(
            &mut editor,
            &ground,
            &bbox,
            &bwf,
            &RoadMaskBitmap::new_empty(),
        );
        for (x, z) in basins {
            assert_eq!(editor.get_block_absolute(x, -1, z), Some(SMOOTH_STONE));
            let wet = [WATER, SEAGRASS, TALL_SEAGRASS_BOTTOM, TALL_SEAGRASS_TOP];
            assert!(editor.check_for_block_absolute(x + 1, -1, z, Some(&wet), None));
        }
    }

    /// A closed way is drawn as a sheet of water outside land-cover water; the carve digs it
    /// to the river's depth, once, and leaves a dry river column alone.
    #[test]
    fn a_sheet_of_river_water_is_dug_to_the_river_bed() {
        use crate::block_definitions::OAK_PLANKS;
        let _g = crate::world_editor::FLOOR_TEST_LOCK
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        let (bbox, ground) = lake();
        let mut bwf = compute_big_water_field(
            &ground,
            &bbox,
            &Default::default(),
            WaterDetail::Default,
            1.0,
        );
        // West of the lake, on land the land cover does not call water.
        bwf.set_river_bed(crate::river_bed::RiverBedField::uniform(2, 40, 6, 20, 3));
        let mut editor = lake_editor(&bbox, &ground);
        for z in 40..60 {
            for x in 2..7 {
                editor.set_block_absolute(WATER, x, 0, z, None, None);
            }
        }
        let none = RoadMaskBitmap::new_empty();
        carve_lake(&mut editor, &ground, &bbox, &bwf, &none);
        // River grass grows in the dug water.
        let wet = [WATER, SEAGRASS, TALL_SEAGRASS_BOTTOM, TALL_SEAGRASS_TOP];
        let water =
            |e: &WorldEditor, x, y, z| e.check_for_block_absolute(x, y, z, Some(&wet), None);
        for z in 40..60 {
            for x in 2..7 {
                assert!((-3..=0).all(|y| water(&editor, x, y, z)), "({x}, {z})");
                assert!(!water(&editor, x, -4, z) && editor.block_exists_absolute(x, -4, z));
            }
            assert!(!water(&editor, 7, 0, z), "no water was drawn at (7, {z})");
        }
        // A post set into the dug water stays through a second pass.
        editor.set_block_absolute(OAK_PLANKS, 4, -2, 50, None, Some(&[]));
        carve_lake(&mut editor, &ground, &bbox, &bwf, &none);
        assert!(editor.check_for_block_absolute(4, -2, 50, Some(&[OAK_PLANKS]), None));
    }

    /// Beside a river dug four deep the bank is backed down to the river's lowest water;
    /// without the options nothing is asked for.
    #[test]
    fn a_bank_is_backed_down_to_the_river_bed() {
        let (_, ground) = lake();
        let mut bwf = BigWaterField::empty();
        assert_eq!(bwf.lowest_water_beside(&ground, (0, 0), 39, 60), None);
        bwf.set_river_bed(crate::river_bed::RiverBedField::uniform(40, 40, 20, 40, 4));
        // The lake fixture is flat at Y 0, so the river's water reaches down to -4.
        assert_eq!(bwf.lowest_water_beside(&ground, (0, 0), 39, 60), Some(-4));
        assert_eq!(bwf.lowest_water_beside(&ground, (0, 0), 60, 60), Some(-4));
        assert_eq!(bwf.lowest_water_beside(&ground, (0, 0), 38, 60), None);
    }

    /// Up a portal ramp or on the world's floor a bore cannot get under the bed; the bed
    /// then stops on top of its shell, never in it.
    #[test]
    fn the_bed_stops_on_a_shell_it_cannot_get_under() {
        use crate::block_definitions::STONE_BRICKS;
        let _g = crate::world_editor::FLOOR_TEST_LOCK
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        let (bbox, ground) = lake();
        let bwf = compute_big_water_field(
            &ground,
            &bbox,
            &Default::default(),
            WaterDetail::Default,
            1.0,
        );
        let mut editor = lake_editor(&bbox, &ground);
        let mut footprint = RoadMaskBitmap::new(&bbox);
        // Roofs four and two under the surface, where the lake is carved six deep.
        for (x, roof) in [(60, -4), (61, -2)] {
            footprint.set(x, 60);
            for y in roof - 5..=roof {
                editor.set_block_absolute(STONE_BRICKS, x, y, 60, None, None);
            }
        }
        carve_lake(&mut editor, &ground, &bbox, &bwf, &footprint);

        let is = |x: i32, y: i32, blocks: &[Block]| {
            editor.check_for_block_absolute(x, y, 60, Some(blocks), None)
        };
        // A block of water, the bed and the block under it, then the roof.
        assert!(is(60, 0, &[WATER]) && is(60, -1, &[WATER]));
        for y in [-2, -3] {
            assert!(
                editor.block_exists_absolute(60, y, 60) && !is(60, y, &[WATER, STONE_BRICKS]),
                "no bed at y={y}"
            );
        }
        assert!(is(60, -4, &[STONE_BRICKS]), "the roof was cut");
        // No room over the higher roof for a bed and the block under it: left as it was.
        assert!(!editor.block_exists_absolute(61, 0, 60));
        assert!(!editor.block_exists_absolute(61, -1, 60));
        assert!(is(61, -2, &[STONE_BRICKS]), "the roof was cut");
    }

    /// Shares of each bed block over a square of columns at one depth.
    fn bed_shares(depth: i32) -> std::collections::HashMap<Block, f64> {
        let mut n = std::collections::HashMap::new();
        for x in -600..600 {
            for z in 1000..2200 {
                *n.entry(sea_bed(x, z, depth).0).or_insert(0.0) += 1.0;
            }
        }
        n.values_mut().for_each(|v| *v /= 1200.0 * 1200.0);
        n
    }

    #[test]
    fn the_shore_band_is_sand_never_dirt() {
        use crate::block_definitions::{CLAY, COARSE_DIRT, DIRT, GRAVEL};
        for x in -300..300 {
            for z in -300..300 {
                assert_eq!(sea_bed(x, z, 0), (SAND, SANDSTONE));
                assert_eq!(sea_bed(x, z, 1), (SAND, SANDSTONE));
                let (top, _) = sea_bed(x, z, 2);
                assert!([SAND, GRAVEL, CLAY, DIRT, COARSE_DIRT].contains(&top));
            }
        }
        assert_eq!(shallow_bed_blocks(), (SAND, SANDSTONE));
        let s2 = bed_shares(2)[&SAND];
        assert!(
            s2 > 0.6 && s2 < 0.95,
            "depth 2 hands over gradually: sand {s2}"
        );
    }

    fn shallow_bed_blocks() -> (Block, Block) {
        let bbox = XZBBox::rect_from_min_max(0, 0, 15, 15).unwrap();
        let llbbox =
            crate::coordinate_system::geographic::LLBBox::new(54.6, 9.9, 54.61, 9.91).unwrap();
        let editor = WorldEditor::new(std::path::PathBuf::from("/dev/null/unused"), &bbox, llbbox);
        shallow_bed(&editor, 3, 4)
    }

    #[test]
    fn the_deep_floor_is_gravel_with_big_patches() {
        use crate::block_definitions::{CLAY, COARSE_DIRT, DIRT, GRAVEL};
        let deep = bed_shares(5);
        assert_eq!(bed_shares(6), deep, "no change past the jitter");
        let g = deep[&GRAVEL];
        assert!((0.45..0.75).contains(&g), "mostly gravel: {deep:?}");
        for b in [CLAY, DIRT, COARSE_DIRT, SAND] {
            let s = deep.get(&b).copied().unwrap_or(0.0);
            assert!((0.04..0.2).contains(&s), "{b:?} patches: {deep:?}");
        }
        assert!(
            bed_shares(3)[&SAND] > deep[&SAND],
            "sand thins out with depth"
        );
        // Patches, not speckle: past the mixed edges a patch cell has its four neighbours alike.
        let (mut cells, mut alike) = (0, 0);
        for x in 0..400 {
            for z in 0..400 {
                let b = sea_bed(x, z, 5).0;
                if b == GRAVEL {
                    continue;
                }
                cells += 1;
                alike += usize::from(
                    [(1, 0), (-1, 0), (0, 1), (0, -1)]
                        .iter()
                        .all(|&(dx, dz)| sea_bed(x + dx, z + dz, 5).0 == b),
                );
            }
        }
        assert!(
            alike * 4 > cells * 3,
            "{alike} of {cells} patch cells are inside a patch"
        );
    }

    #[test]
    fn a_bounded_tree_clear_stops_at_its_columns() {
        use crate::block_definitions::{OAK_LEAVES, OAK_LOG};
        use crate::coordinate_system::geographic::LLBBox;
        let bbox = XZBBox::rect_from_min_max(0, 0, 63, 15).unwrap();
        let llbbox = LLBBox::new(54.6, 9.9, 54.61, 9.91).unwrap();
        let mut editor =
            WorldEditor::new(std::path::PathBuf::from("/dev/null/unused"), &bbox, llbbox);
        // A hedge of touching crowns along x.
        editor.set_block_absolute(OAK_LOG, 0, 1, 5, None, None);
        for x in 0..64 {
            editor.set_block_absolute(OAK_LEAVES, x, 2, 5, None, None);
        }
        clear_tree_within(&mut editor, 0, 1, 5, |x, _| x <= 20);
        assert_eq!(editor.get_block_absolute(0, 1, 5), None);
        assert_eq!(editor.get_block_absolute(20, 2, 5), None);
        assert_eq!(editor.get_block_absolute(21, 2, 5), Some(OAK_LEAVES));
        clear_tree_from(&mut editor, 21, 2, 5);
        assert_eq!(editor.get_block_absolute(63, 2, 5), None);
    }
}
