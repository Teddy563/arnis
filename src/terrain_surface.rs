//! Natural surface materials: rock on steep ground, and snow by altitude and
//! terrain shape.
//!
//! Every choice reads smooth, salted noise fields keyed on world coordinates, so
//! materials form patches and layers tens of blocks across instead of per-block
//! speckle, and tiles stitch without seams.

use crate::block_definitions::{
    Block, ANDESITE, BLUE_ICE, BROWN_TERRACOTTA, COARSE_DIRT, COBBLED_DEEPSLATE, COBBLESTONE,
    DEEPSLATE, DIRT, GRASS_BLOCK, GRAVEL, ICE, LIGHT_GRAY_TERRACOTTA, MOSS_BLOCK, MUD,
    ORANGE_TERRACOTTA, PACKED_ICE, PODZOL, RED_SAND, RED_SANDSTONE, RED_TERRACOTTA, SAND,
    SANDSTONE, SMOOTH_RED_SANDSTONE, SNOWY_GRASS_BLOCK, SNOWY_PODZOL, SNOW_BLOCK, SNOW_LAYERS,
    STONE, TERRACOTTA, TUFF, WHITE_TERRACOTTA, YELLOW_TERRACOTTA,
};
use crate::climate::Climate;
use crate::coordinate_system::cartesian::XZPoint;
use crate::ecoregion::Ecoregion;
use crate::ground::Ground;
use crate::ground_generation::{ground_noise, patch_noise, value_noise_salted};
use crate::land_cover::{
    LC_BARE, LC_CROPLAND, LC_GRASSLAND, LC_MOSS, LC_SHRUBLAND, LC_SNOW_ICE, LC_TREE_COVER,
};
use crate::world_editor::WorldEditor;

const SALT_STRATA_WARP: u32 = 0x5157_A7A1;
const SALT_STRATA_WAVE: u32 = 0x5157_A7A2;
const SALT_BED_EDGE: u32 = 0x5157_A7A4;
const SALT_BED_LENS: u32 = 0x5157_A7A5;
const SALT_LEDGE: u32 = 0x1ED6_E5A1;
const SALT_SCREE: u32 = 0x5C4E_E0B2;
const SALT_SCREE_EDGE: u32 = 0x5C4E_ED6E;
const SALT_WORN: u32 = 0x0B0A_4E11;
const SALT_BARE_ROCK: u32 = 0xBA4E_40C3;
const SALT_SNOW_LINE: u32 = 0x5A0E_11A4;
const SALT_SNOW_DRIFT: u32 = 0xD41F_7B05;
const SALT_SNOW_FIELD: u32 = 0xF1E1_D5A0;
const SALT_STREAK: u32 = 0x57EA_C0DE;
const SALT_FRAY: u32 = 0xF4A7_3D19;
const SALT_STREAK_RUN: u32 = 0x57EA_0F11;
const SALT_TALUS: u32 = 0x07A1_05CE;
const SALT_TALUS_ROCK: u32 = 0x07A1_0B0D;
const SALT_SHADE_X: u32 = 0x05AD_E0A1;
const SALT_SHADE_Z: u32 = 0x05AD_E0B2;
const SALT_PEAT: u32 = 0x9EA7_B061;
const SALT_BLUE_ICE: u32 = 0xB1CE_1CE5;

/// Face rock from light to dark: fresh breaks, weathered rock, then wet and shaded rock.
const FACE_RAMP: [Block; 6] = [
    ANDESITE,
    STONE,
    COBBLESTONE,
    TUFF,
    COBBLED_DEEPSLATE,
    DEEPSLATE,
];
/// Red sandstone and terracotta in the same steps, for red earth.
const RED_RAMP: [Block; 6] = [
    SMOOTH_RED_SANDSTONE,
    RED_SANDSTONE,
    ORANGE_TERRACOTTA,
    TERRACOTTA,
    RED_TERRACOTTA,
    BROWN_TERRACOTTA,
];

/// The beds of `--mini-earth` red country, bottom to top and then over again: block and
/// thickness, 3 to 9 blocks, drawn once from a fixed seed. Pale beds are the rarer ones.
fn canyon_beds() -> &'static [Block] {
    static BEDS: std::sync::OnceLock<Vec<Block>> = std::sync::OnceLock::new();
    const KINDS: [Block; 12] = [
        TERRACOTTA,
        ORANGE_TERRACOTTA,
        RED_TERRACOTTA,
        RED_SANDSTONE,
        ORANGE_TERRACOTTA,
        TERRACOTTA,
        BROWN_TERRACOTTA,
        RED_TERRACOTTA,
        YELLOW_TERRACOTTA,
        WHITE_TERRACOTTA,
        RED_SANDSTONE,
        LIGHT_GRAY_TERRACOTTA,
    ];
    BEDS.get_or_init(|| {
        let mut out = Vec::new();
        let mut last = usize::MAX;
        for i in 0..64u32 {
            let h = crate::land_cover::coord_hash(i as i32, 0x0CA7_0057) as usize;
            let mut k = h % KINDS.len();
            if k == last || (last != usize::MAX && KINDS[k] == KINDS[last]) {
                k = (k + 1) % KINDS.len();
            }
            last = k;
            out.extend(std::iter::repeat_n(KINDS[k], 3 + (h >> 8) % 7));
        }
        out
    })
}

/// The bed of a red rock face at a height: level, slightly wavy.
pub(crate) fn canyon_band(x: i32, y: i32, z: i32) -> Block {
    let wave = (patch_noise(x, z, 48, SALT_CANYON) - 0.5) * 5.0;
    let beds = canyon_beds();
    beds[(y + wave.round() as i32).rem_euclid(beds.len() as i32) as usize]
}

/// Loose ground and rock the surface pass lays, which a dry `--mini-earth` country repaints;
/// streets, fields and buildings are not among them.
fn is_wild_dry_ground(block: Block) -> bool {
    [
        STONE,
        ANDESITE,
        TUFF,
        COBBLESTONE,
        COBBLED_DEEPSLATE,
        DEEPSLATE,
        GRAVEL,
        COARSE_DIRT,
        DIRT,
        GRASS_BLOCK,
        SAND,
        SANDSTONE,
        RED_SAND,
        RED_SANDSTONE,
        SMOOTH_RED_SANDSTONE,
        TERRACOTTA,
        ORANGE_TERRACOTTA,
        RED_TERRACOTTA,
        BROWN_TERRACOTTA,
    ]
    .contains(&block)
}

/// Surface and under-block of a `--mini-earth` column in dry country, or `None` to keep what
/// was chosen. Red country gets banded faces and sandy tops with some green; in the hot
/// desert steep bare ground is a dune's face and stays sand, not grey rock.
pub(crate) fn mini_dry_ground(
    climate: Climate,
    rock: Rock,
    cover: u8,
    steep: i32,
    top: Block,
    (x, y, z): (i32, i32, i32),
) -> Option<(Block, Block)> {
    if !crate::mini_earth::on()
        || !climate.is_dry()
        || !is_wild_dry_ground(top)
        || matches!(
            cover,
            crate::land_cover::LC_BUILT_UP | crate::land_cover::LC_WATER
        )
    {
        return None;
    }
    if rock == Rock::Red {
        if steep > 4 {
            return Some((canyon_band(x, y, z), RED_SANDSTONE));
        }
        if cover == crate::land_cover::LC_CROPLAND {
            return None;
        }
        let green = if cover == crate::land_cover::LC_BARE {
            0.12
        } else {
            0.3
        };
        let n = patch_noise(x, z, 14, SALT_CANYON ^ 1);
        return Some(if n < green {
            (GRASS_BLOCK, DIRT)
        } else if patch_noise(x, z, 9, SALT_CANYON ^ 2) < 0.6 {
            (RED_SAND, RED_SANDSTONE)
        } else {
            (COARSE_DIRT, DIRT)
        });
    }
    let dune = climate == Climate::HotDesert && cover == crate::land_cover::LC_BARE;
    dune.then_some((SAND, SANDSTONE))
}

const SALT_CANYON: u32 = 0xCA_2707;

/// What the ground's rock is: grey stone, or the red sandstone of red earth.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum Rock {
    #[default]
    Grey,
    Red,
}

impl Rock {
    /// Red where a dry climate meets red earth at world block (x, z). The sample is shifted
    /// by noise, so the border frays instead of tracing the ecoregion map's square cells.
    pub(crate) fn at(
        climate: Climate,
        x: i32,
        z: i32,
        eco: impl FnOnce(i32, i32) -> Option<Ecoregion>,
    ) -> Self {
        if !climate.is_dry() {
            return Rock::Grey;
        }
        let (sx, sz) = fray(x, z);
        if crate::biome::red_earth(climate, eco(sx, sz)) {
            Rock::Red
        } else {
            Rock::Grey
        }
    }

    fn ramp(self) -> &'static [Block; 6] {
        match self {
            Rock::Grey => &FACE_RAMP,
            Rock::Red => &RED_RAMP,
        }
    }

    /// Block under a rock surface, which the strata fill takes as its cue.
    pub(crate) fn base(self) -> Block {
        match self {
            Rock::Grey => STONE,
            Rock::Red => RED_SANDSTONE,
        }
    }

    /// Bare rock ground in irregular patches.
    pub(crate) fn bare(self, x: i32, z: i32) -> (Block, Block) {
        match self {
            Rock::Grey => bare_rock_palette(x, z),
            Rock::Red => red_rock_palette(x, z),
        }
    }

    /// Loose rock: scree ledges and the scree on bare slopes.
    fn loose(self) -> (Block, Block) {
        match self {
            Rock::Grey => (GRAVEL, STONE),
            Rock::Red => (RED_SAND, RED_SANDSTONE),
        }
    }
}

/// Where red earth is read for world block (x, z): up to 40 blocks off, by smooth noise.
pub(crate) fn fray(x: i32, z: i32) -> (i32, i32) {
    let shift = |salt| ((value_noise_salted(x, z, 32, salt) - 0.5) * 80.0) as i32;
    (x + shift(SALT_FRAY), z + shift(SALT_FRAY.rotate_left(11)))
}

/// Darkest ramp step a cliff top may take, so ledges don't read black from above.
const TOP_RAMP_MAX: usize = 3;

/// Bed thicknesses in blocks, drawn per bed so the stack never repeats a rhythm.
const BED_THICKNESS: [i32; 10] = [2, 3, 3, 4, 4, 5, 5, 6, 7, 9];
/// Bottom and top of the bed stack, past any build height plus the strata warp.
const BED_FLOOR: i32 = -2200;
const BED_CEIL: i32 = 4200;

/// Where each bed of the stack starts, bottom up; the same stack everywhere.
static BED_STARTS: std::sync::LazyLock<Vec<i32>> = std::sync::LazyLock::new(|| {
    let mut starts = Vec::new();
    let mut y = BED_FLOOR;
    while y < BED_CEIL {
        starts.push(y);
        let k = starts.len() as i32;
        y += BED_THICKNESS[(crate::land_cover::coord_hash(k, 0x0BED) % 10) as usize];
    }
    starts
});

/// Rock strata of one column: layers of uneven thickness that bend across the
/// landscape, with ragged edges, and whose andesite and tuff pinch out into stone
/// along a face, so cliffs show bedding instead of noise or ruled stripes.
#[derive(Clone, Copy)]
pub(crate) struct Strata {
    x: i32,
    z: i32,
    warp: f64,
    starts: &'static [i32],
    /// Blocks this storey sits below storey 0 (0 outside Server Earth), so a bed is at the same
    /// height of the Earth in every storey.
    dy: i32,
}

impl Strata {
    pub(crate) fn at(x: i32, z: i32) -> Self {
        Self {
            x,
            z,
            warp: (value_noise_salted(x, z, 48, SALT_STRATA_WARP) - 0.5) * 7.0
                + (value_noise_salted(x, z, 13, SALT_STRATA_WAVE) - 0.5) * 2.5,
            starts: &BED_STARTS,
            dy: crate::storeys::shift(),
        }
    }

    /// Layer index at `y` in the stack of beds, whose edges wander by a block.
    fn layer(self, y: i32) -> i32 {
        self.layer_walk(y, &mut 0)
    }

    /// `layer` for a walk up the column: `cursor` keeps the bed index between calls, so
    /// each step moves on by a bed instead of searching the stack again.
    fn layer_walk(self, y: i32, cursor: &mut usize) -> i32 {
        let w = f64::from(y + self.dy) + self.warp;
        let starts = self.starts;
        if *cursor == 0 {
            *cursor = starts.partition_point(|&s| f64::from(s) <= w).max(1);
        }
        while *cursor < starts.len() && f64::from(starts[*cursor]) <= w {
            *cursor += 1;
        }
        let i = *cursor;
        let start = f64::from(starts[i - 1]);
        let end = starts.get(i).map_or(f64::INFINITY, |&e| f64::from(e));
        let bed = i as i32 - 1;
        // Only near an edge does the jitter decide which side a block falls on. It
        // moves a block by half at most and beds are two thick, so one bed over at most.
        if w - start >= 0.5 && end - w > 0.5 {
            return bed;
        }
        let edge = value_noise_salted(2 * self.x + 3 * self.z, y + self.dy, 4, SALT_BED_EDGE) - 0.5;
        let jittered = w + edge;
        if jittered < start {
            (bed - 1).max(0)
        } else if jittered >= end {
            bed + 1
        } else {
            bed
        }
    }

    pub(crate) fn block(self, y: i32) -> Block {
        self.kind(self.layer(y))
    }

    /// Rock of a bed: stone, or andesite and tuff as lenses tens of blocks long.
    fn kind(self, layer: i32) -> Block {
        let kind = match crate::land_cover::coord_hash(layer, 0x57A7) % 100 {
            0..=69 => return STONE,
            70..=89 => ANDESITE,
            _ => TUFF,
        };
        let lens = patch_noise(
            self.x + layer.wrapping_mul(97),
            self.z - layer.wrapping_mul(61),
            24,
            SALT_BED_LENS,
        );
        if lens < 0.7 {
            kind
        } else {
            STONE
        }
    }

    /// Weathering tone at `y`. One field per horizontal axis, so faces of any heading
    /// get shading twice as tall as wide.
    fn tone(self, y: i32) -> f64 {
        let y = y + self.dy;
        0.5 * (value_noise_salted(2 * self.x, y, 12, SALT_SHADE_X)
            + value_noise_salted(2 * self.z, y, 12, SALT_SHADE_Z))
    }

    /// Ramp step of a bed at a tone, darker toward the foot of a face `depth` blocks
    /// below its top. Thresholds are the tone's measured quantiles: about 14% lighter,
    /// 12% darker and 4% darker still, leaving the beds readable.
    fn step(kind: Block, tone: f64, depth: i32) -> usize {
        let base: i32 = match kind {
            ANDESITE => 0,
            TUFF => 3,
            _ => 1,
        };
        let tone = tone + 0.09 * (f64::from(depth) / 32.0).min(1.0);
        let shift = if tone < 0.328 {
            -1
        } else if tone < 0.682 {
            0
        } else if tone < 0.763 {
            1
        } else {
            2
        };
        (base + shift).clamp(0, FACE_RAMP.len() as i32 - 1) as usize
    }

    /// The bed at `y`, shaded for a face `depth` blocks below its top.
    #[cfg(test)]
    fn shaded(self, y: i32, depth: i32) -> Block {
        FACE_RAMP[Self::step(self.block(y), self.tone(y), depth)]
    }
}

/// Blocks between tone samples down a rock column; the tone barely changes in between.
const TONE_STEP: i32 = 4;

/// Fills `y_min..=y_max` of a rock column with its strata, keeping whatever is
/// already there. `streaks` runs the weathering streaks of a sheer face down the beds.
pub(crate) fn fill_strata(
    editor: &mut WorldEditor,
    x: i32,
    z: i32,
    y_min: i32,
    y_max: i32,
    streaks: bool,
    rock: Rock,
) {
    if y_min > y_max {
        return;
    }
    if rock == Rock::Red && crate::mini_earth::on() {
        editor.fill_column_with_absolute(x, z, y_min, y_max, |y| canyon_band(x, y, z));
        return;
    }
    let strata = Strata::at(x, z);
    let streak = streaks.then(|| streak_block(x, z, rock)).flatten();
    let ramp = rock.ramp();
    // Tone is sampled every few blocks and interpolated, and a bed's lens is looked up
    // once per bed, since fills walk up a column one block at a time.
    let first = strata.tone(y_min);
    let next = if y_max > y_min {
        strata.tone(y_min + TONE_STEP)
    } else {
        first
    };
    let mut tones = (y_min, first, next);
    let mut bed: Option<(i32, Block)> = None;
    let mut cursor = 0;
    let block_at = |y: i32| {
        while y >= tones.0 + TONE_STEP {
            let at = tones.0 + TONE_STEP;
            tones = (at, tones.2, strata.tone(at + TONE_STEP));
        }
        if let Some(b) = streak.filter(|_| streak_runs(x, z, y)) {
            return b;
        }
        let layer = strata.layer_walk(y, &mut cursor);
        let kind = match bed {
            Some((l, k)) if l == layer => k,
            _ => {
                let k = strata.kind(layer);
                bed = Some((layer, k));
                k
            }
        };
        let t = tones.1 + (tones.2 - tones.1) * f64::from(y - tones.0) / f64::from(TONE_STEP);
        ramp[Strata::step(kind, t, y_max + 1 - y)]
    };
    editor.fill_column_with_absolute(x, z, y_min, y_max, block_at);
}

/// Weathering streak down a sheer face: deepslate core and tuff rim, or desert varnish.
fn streak_block(x: i32, z: i32, rock: Rock) -> Option<Block> {
    let n = patch_noise(x, z, 3, SALT_STREAK);
    let (core, rim) = match rock {
        Rock::Grey => (DEEPSLATE, TUFF),
        Rock::Red => (BROWN_TERRACOTTA, RED_TERRACOTTA),
    };
    if n < 0.08 {
        Some(core)
    } else if n < 0.22 {
        Some(rim)
    } else {
        None
    }
}

/// Streaks break off down the face instead of running as unbroken poles.
fn streak_runs(x: i32, z: i32, y: i32) -> bool {
    value_noise_salted(
        x.wrapping_mul(31) ^ z,
        y + crate::storeys::shift(),
        10,
        SALT_STREAK_RUN,
    ) < 0.7
}

/// Horizontal steps out from a wall at which fallen rock is looked for, and how thick it
/// lies there; taller walls reach the far rings.
const TALUS_REACH: [(i32, f64); 3] = [(4, 1.0), (8, 0.6), (16, 0.3)];
/// Rise over run up to a wall steep enough to shed rock (about 50 degrees).
const CLIFF_TAN: f64 = 1.2;

/// Terrain heights on a 4-block lattice around one chunk, so the talus test reads an
/// array instead of interpolating the elevation grid a dozen times per column. The
/// lattice sits on world multiples of 4, so tiles and runs agree at their seams.
pub(crate) struct TalusField {
    x0: i32,
    z0: i32,
    heights: [f64; Self::SIDE * Self::SIDE],
    highest: f64,
    correction: f64,
}

impl TalusField {
    const STEP: i32 = 4;
    const SIDE: usize = 15;

    /// `None` where the relief around the chunk could not hold a cliff, which spares
    /// the plains the lattice. `origin` is the world block of ground (0, 0).
    pub(crate) fn new(
        ground: &Ground,
        chunk_x: i32,
        chunk_z: i32,
        origin: (i32, i32),
    ) -> Option<Self> {
        let at = |x: i32, z: i32| ground.level_exact(XZPoint::new(x - origin.0, z - origin.1));
        let corner = XZPoint::new((chunk_x << 4) - origin.0, (chunk_z << 4) - origin.1);
        let correction = ground.slope_correction(corner);
        let (mut lo, mut hi) = (f64::MAX, f64::MIN);
        for i in 0..5 {
            for j in 0..5 {
                // Spans the chunk plus the talus reach on every side.
                let h = at((chunk_x << 4) - 16 + i * 12, (chunk_z << 4) - 16 + j * 12);
                lo = lo.min(h);
                hi = hi.max(h);
            }
        }
        if (hi - lo) * correction < 6.0 {
            return None;
        }
        let (x0, z0) = ((chunk_x << 4) - 20, (chunk_z << 4) - 20);
        let mut heights = [0.0; Self::SIDE * Self::SIDE];
        for (k, h) in heights.iter_mut().enumerate() {
            let (i, j) = ((k % Self::SIDE) as i32, (k / Self::SIDE) as i32);
            *h = at(x0 + i * Self::STEP, z0 + j * Self::STEP);
        }
        Some(Self {
            x0,
            z0,
            heights,
            highest: heights.iter().copied().fold(f64::MIN, f64::max),
            correction,
        })
    }

    /// Height at the lattice point nearest (x, z), clamped to the lattice.
    fn height(&self, x: i32, z: i32) -> f64 {
        let cell = |v: i32, v0: i32| {
            ((v - v0 + Self::STEP / 2).div_euclid(Self::STEP)).clamp(0, Self::SIDE as i32 - 1)
                as usize
        };
        self.heights[cell(z, self.z0) * Self::SIDE + cell(x, self.x0)]
    }

    /// How close a column at height `here` sits below a cliff: 1 at its foot, less
    /// further out, else 0.
    pub(crate) fn near(&self, x: i32, z: i32, here: f64) -> f64 {
        // Nothing around stands a wall's height above the column.
        if (self.highest - here) * self.correction < CLIFF_TAN * f64::from(TALUS_REACH[0].0) {
            return 0.0;
        }
        for (reach, near) in TALUS_REACH {
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let wall = self.height(x + dx * reach, z + dz * reach);
                if (wall - here) * self.correction >= CLIFF_TAN * f64::from(reach) {
                    return near;
                }
            }
        }
        0.0
    }
}

/// Soil that fallen rock may bury, even where a mapped meadow or wood painted it.
pub(crate) const TALUS_BURIES: &[Block] = &[GRASS_BLOCK, DIRT, COARSE_DIRT, PODZOL, MOSS_BLOCK];

/// Open ground that fallen rock lands on, as opposed to fields, towns, water and ice.
pub(crate) fn takes_talus(cover: u8) -> bool {
    matches!(
        cover,
        0 | LC_TREE_COVER | LC_SHRUBLAND | LC_GRASSLAND | LC_MOSS | LC_BARE
    )
}

/// Fallen rock below a cliff on open ground: gravel fans with andesite and cobblestone
/// boulders, thinning out away from the wall.
pub(crate) fn talus_palette(
    x: i32,
    z: i32,
    near: f64,
    cover: u8,
    rock: Rock,
) -> Option<(Block, Block)> {
    if near <= 0.0 || !takes_talus(cover) || patch_noise(x, z, 7, SALT_TALUS) >= 0.8 * near {
        return None;
    }
    let n = patch_noise(x, z, 4, SALT_TALUS_ROCK);
    if rock == Rock::Red {
        return Some(if n < 0.55 {
            (RED_SAND, RED_SANDSTONE)
        } else if n < 0.75 {
            (TERRACOTTA, RED_SANDSTONE)
        } else {
            (RED_SANDSTONE, RED_SANDSTONE)
        });
    }
    Some(if n < 0.55 {
        (GRAVEL, STONE)
    } else if n < 0.75 {
        (ANDESITE, STONE)
    } else if n < 0.9 {
        (COBBLESTONE, STONE)
    } else {
        (STONE, STONE)
    })
}

/// Land cover whose steep ground still carries soil between rock outcrops.
fn is_vegetated(cover: u8) -> bool {
    matches!(
        cover,
        0 | LC_TREE_COVER | LC_SHRUBLAND | LC_GRASSLAND | LC_CROPLAND | LC_MOSS
    )
}

/// How far a column sits in a gully (1) or on a rib (-1), from `Ground::convexity`.
pub(crate) fn hollow_shape(convexity: f64) -> f64 {
    (convexity / 2.0).clamp(-1.0, 1.0)
}

/// Surface and under-block for ground steeper than about 27 degrees (`slope > 4`).
///
/// Cliffs and very steep faces are bedded rock with the odd gravel ledge. The
/// steep tier below them keeps soil and grass on vegetated slopes, broken by
/// outcrops that crowd onto ribs, and turns bare slopes into stone whose scree
/// runs down the gullies. `convexity` is only read on that tier.
pub(crate) fn steep_palette(
    x: i32,
    z: i32,
    ground_y: i32,
    slope: i32,
    cover: u8,
    rock: Rock,
    convexity: impl FnOnce() -> f64,
) -> (Block, Block) {
    if slope > 6 {
        if slope <= 8 && patch_noise(x, z, 10, SALT_LEDGE) < 0.1 {
            return rock.loose();
        }
        let strata = Strata::at(x, z);
        let step = Strata::step(strata.block(ground_y), strata.tone(ground_y), 0);
        return (rock.ramp()[step.min(TOP_RAMP_MAX)], rock.base());
    }
    // A finer second field roughens the outcrop edges. Worn soil is a field of
    // its own, so it doesn't rim every patch of grass.
    let outcrop =
        0.7 * patch_noise(x, z, 14, SALT_SCREE) + 0.3 * patch_noise(x, z, 5, SALT_SCREE_EDGE);
    let shape = hollow_shape(convexity());
    if is_vegetated(cover) && outcrop < 0.53 + 0.15 * shape {
        if patch_noise(x, z, 6, SALT_WORN) < 0.08 {
            (COARSE_DIRT, DIRT)
        } else {
            (GRASS_BLOCK, DIRT)
        }
    } else if !is_vegetated(cover) && outcrop < 0.33 + 0.3 * shape {
        rock.loose()
    } else {
        rock.bare(x, z)
    }
}

/// Whether a wetland is peat bog rather than marsh: in a cold climate, or a cool one
/// far enough north or south.
pub(crate) fn is_peat_climate(climate: Climate, abs_lat: f64) -> bool {
    matches!(climate, Climate::Boreal | Climate::Tundra | Climate::IceCap)
        || (climate == Climate::Temperate && abs_lat >= 55.0)
}

/// Peat bog ground: sphagnum moss with brown hummocks, sedge and wet hollows.
pub(crate) fn peat_bog(x: i32, z: i32) -> (Block, Block) {
    let n = patch_noise(x, z, 5, SALT_PEAT);
    let surface = if n < 0.18 {
        MUD
    } else if n < 0.38 {
        PODZOL
    } else if n < 0.48 {
        GRASS_BLOCK
    } else {
        MOSS_BLOCK
    };
    (surface, DIRT)
}

/// Bare glacier ice: packed ice that turns blue where the ice is crevassed on a slope
/// or rises in a ridge. `convexity` is only read off the slopes.
pub(crate) fn glacier_ice(
    x: i32,
    z: i32,
    slope: i32,
    convexity: impl FnOnce() -> f64,
) -> (Block, Block) {
    let n = patch_noise(x, z, 6, SALT_BLUE_ICE);
    let blue = if slope >= 3 {
        n < 0.4
    } else {
        n < 0.25 && hollow_shape(convexity()) < -0.4
    };
    if blue {
        (BLUE_ICE, PACKED_ICE)
    } else {
        GLACIER_ICE
    }
}

/// Red rock between the sand: sandstone with terracotta and smooth sandstone patches.
fn red_rock_palette(x: i32, z: i32) -> (Block, Block) {
    let n = ground_noise(x, z, 9, SALT_BARE_ROCK);
    let surface = if n < 0.2 {
        TERRACOTTA
    } else if n < 0.32 {
        SMOOTH_RED_SANDSTONE
    } else {
        RED_SANDSTONE
    };
    (surface, RED_SANDSTONE)
}

/// Exposed rock between the soil patches of bare ground: stone with andesite
/// and gravel patches.
pub(crate) fn bare_rock_palette(x: i32, z: i32) -> (Block, Block) {
    let n = ground_noise(x, z, 9, SALT_BARE_ROCK);
    let surface = if n < 0.15 {
        GRAVEL
    } else if n < 0.35 {
        ANDESITE
    } else {
        STONE
    };
    (crate::climate::speckle(surface, x, z), STONE)
}

/// How snow settles on one column.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Snow {
    None,
    /// Partial cover over the ground below, at most this many eighths of a block
    /// deep, thinning out toward its edge.
    Layer(u8),
    /// Full cover: the surface itself is snow.
    Block,
}

/// Where snow lies on a mountain, from a coarse height field on a world-fixed lattice:
/// the climatic snow line, the level from which a peak is fully white (the top share of
/// its relief above the land around it) and that relief, in metres. Every run samples the
/// same lattice nodes at the same places from the same tile level, so neighbouring jobs
/// agree at their seam whatever their own margins hold.
pub(crate) struct SnowRelief {
    /// Lattice node of the first entry, in cells.
    i0: i32,
    j0: i32,
    w: usize,
    h: usize,
    /// Per node: snow line, full-cover level, relief, climatic snow line, alpine band.
    nodes: Vec<[f32; 5]>,
}

impl SnowRelief {
    /// Lattice spacing in blocks.
    const CELL: i32 = 128;
    /// Cells around a node that its peak top is read from (about 3 km).
    const PEAK_REACH: i32 = 24;
    /// Cells around a node that the land below its peak is read from (about 8 km).
    const BASE_REACH: i32 = 64;
    /// Mapterhorn level read, about 150 m a pixel at the equator.
    const ZOOM: u8 = 9;
    /// The top share of a peak's relief that is fully white.
    const TOP_SHARE: f64 = 0.2;

    /// The field over world blocks `min..=max` (x, z), or `None` without its tiles.
    pub(crate) fn build(
        proj: &crate::projection::WebMercatorProjection,
        min: (i32, i32),
        max: (i32, i32),
    ) -> Option<Self> {
        let c = Self::CELL;
        let (i0, j0) = (min.0.div_euclid(c), min.1.div_euclid(c));
        let (i1, j1) = (max.0.div_euclid(c) + 1, max.1.div_euclid(c) + 1);
        let r = Self::BASE_REACH;
        let (si, sj) = (i0 - r, j0 - r);
        let sw = (i1 - i0 + 1 + 2 * r) as usize;
        let sh = (j1 - j0 + 1 + 2 * r) as usize;
        let points: Vec<(f64, f64)> = (0..sw * sh)
            .map(|k| {
                let (i, j) = (si + (k % sw) as i32, sj + (k / sw) as i32);
                (
                    proj.lat_for_z(f64::from(j * c)),
                    proj.lon_for_x(f64::from(i * c)),
                )
            })
            .collect();
        let heights = crate::elevation::providers::mapterhorn::coarse_heights(&points, Self::ZOOM)?;
        let at = |i: i32, j: i32| heights[(j - sj) as usize * sw + (i - si) as usize];
        let extreme = |i: i32, j: i32, reach: i32, pick: fn(f64, f64) -> f64, from: f64| {
            (j - reach..=j + reach)
                .flat_map(|b| (i - reach..=i + reach).map(move |a| (a, b)))
                .fold(from, |m, (a, b)| pick(m, at(a, b)))
        };
        let (w, h) = ((i1 - i0 + 1) as usize, (j1 - j0 + 1) as usize);
        let nodes = (0..w * h)
            .map(|k| {
                let (i, j) = (i0 + (k % w) as i32, j0 + (k / w) as i32);
                let top = extreme(i, j, Self::PEAK_REACH, f64::max, f64::MIN);
                let base = extreme(i, j, Self::BASE_REACH, f64::min, f64::MAX);
                let (lat, lon) = crate::mini_earth::real_place(
                    proj.lat_for_z(f64::from(j * c)),
                    proj.lon_for_x(f64::from(i * c)),
                );
                let line = crate::ground::latitude_snow_line(lat);
                let climate = crate::ground::snow_line_meters(lat, lon);
                let band = crate::ground::alpine_band_meters(lat, lon, climate);
                let relief = (top - base).max(0.0);
                [
                    line as f32,
                    (top - Self::TOP_SHARE * relief) as f32,
                    relief as f32,
                    climate as f32,
                    band as f32,
                ]
            })
            .collect::<Vec<[f32; 5]>>();
        let most = |k: usize| nodes.iter().map(|n| n[k]).fold(f32::MIN, f32::max);
        println!(
            "Snow relief: {w}x{h} nodes from block ({}, {}), snow line {:.0} m, full cover from {:.0} m, relief up to {:.0} m",
            i0 * c,
            j0 * c,
            most(0),
            nodes.iter().map(|n| n[1]).fold(f32::MAX, f32::min),
            most(2)
        );
        Some(Self {
            i0,
            j0,
            w,
            h,
            nodes,
        })
    }

    /// Lowest land in metres within about 8 km of a world block (the base of its peak),
    /// from the world lattice, so every run reads the same value there.
    pub(crate) fn base_m(&self, x: i32, z: i32) -> f64 {
        let [_, full, relief, ..] = self.at(x, z);
        // full = top - TOP_SHARE * relief, base = top - relief
        full - (1.0 - Self::TOP_SHARE) * relief
    }

    /// A lattice whose climatic snow line (3000 m plus 10 per node eastward) and alpine band
    /// (700 m) are set, for tests.
    #[cfg(test)]
    pub(crate) fn for_test(i0: i32, j0: i32, w: usize, h: usize) -> Self {
        let nodes = (0..w * h)
            .map(|k| {
                [
                    0.0,
                    0.0,
                    0.0,
                    3000.0 + 10.0 * (i0 + (k % w) as i32) as f32,
                    700.0,
                ]
            })
            .collect();
        Self {
            i0,
            j0,
            w,
            h,
            nodes,
        }
    }

    /// The climatic snow line and the alpine band, in metres, at a world block: bilinear
    /// between world-fixed nodes, so every job reads the same value at the same place.
    pub(crate) fn climate_at(&self, x: i32, z: i32) -> (f64, f64) {
        let n = self.at(x, z);
        (n[3], n[4])
    }

    /// Snow line, full-cover level, relief, climatic line and band at a world block, bilinear between nodes.
    fn at(&self, x: i32, z: i32) -> [f64; 5] {
        let c = f64::from(Self::CELL);
        let fx = (f64::from(x) / c - f64::from(self.i0)).clamp(0.0, (self.w - 1) as f64);
        let fz = (f64::from(z) / c - f64::from(self.j0)).clamp(0.0, (self.h - 1) as f64);
        let (a, b) = ((fx as usize).min(self.w - 2), (fz as usize).min(self.h - 2));
        let (tx, tz) = (fx - a as f64, fz - b as f64);
        let n = |a: usize, b: usize| self.nodes[b * self.w + a];
        let (p, q, r, s) = (n(a, b), n(a + 1, b), n(a, b + 1), n(a + 1, b + 1));
        std::array::from_fn(|k| {
            let top = f64::from(p[k]) + (f64::from(q[k]) - f64::from(p[k])) * tx;
            let bot = f64::from(r[k]) + (f64::from(s[k]) - f64::from(r[k])) * tx;
            top + (bot - top) * tz
        })
    }
}

/// The snow line of a run: where on each mountain snow starts in patches and where it
/// covers the ground fully.
#[derive(Clone)]
pub(crate) struct SnowLine {
    /// The run's climatic snow line, read when there is no relief field.
    /// Set in a Mini Earth, where each column has its own line.
    affine: Option<crate::elevation::ElevationAffine>,
    threshold_y: i32,
    blocks_per_meter: f64,
    relief: Option<(
        std::sync::Arc<SnowRelief>,
        crate::elevation::ElevationAffine,
    )>,
    /// Direction of the nearer pole in world XZ, shortened toward the tropics where
    /// the sun stands high on every side.
    pole: (f64, f64),
}

impl SnowLine {
    /// Depth at the climatic snow line: patches of thin snow on about half the flat ground.
    const AT_LINE: f64 = 0.1;
    /// Depth from which flat ground is fully covered.
    const FULL: f64 = 1.0;
    /// Most height from the snow line to full cover that a peak's top share can be
    /// pushed up to; a peak that clears the line by less turns white over its top 40 %.
    const MIN_RAMP_M: f64 = 700.0;
    /// Metres below the snow line per unit of depth, where only drifts remain.
    const BELOW_M: f64 = 500.0;
    /// Depth values are capped, so even the highest summit sheds snow off its faces.
    const MAX_DEPTH: f64 = 2.0;

    /// `rotation` is the world's clockwise rotation in degrees.
    pub(crate) fn new(ground: &Ground, lat: f64, rotation: f64) -> Self {
        let (sin, cos) = rotation.to_radians().sin_cos();
        let reach = ((lat.abs() - 10.0) / 15.0).clamp(0.0, 1.0) * lat.signum();
        Self {
            threshold_y: ground.snow_threshold_y(),
            blocks_per_meter: ground.blocks_per_meter(),
            relief: ground.snow_relief().zip(ground.elevation_affine()),
            affine: ground
                .elevation_affine()
                .filter(|_| crate::mini_earth::on()),
            pole: (sin * reach, -cos * reach),
        }
    }

    /// How squarely a column faces the pole, from -1 facing the sun to 1 facing
    /// away from it. Counts fully on slopes of 27 to 45 degrees; flatter ground
    /// faces nowhere, and cliffs shed snow whichever way they face. Takes
    /// `Ground::slope_and_gradient`.
    pub(crate) fn shade(&self, (gx, gz): (f64, f64), slope: f64) -> f64 {
        if self.pole == (0.0, 0.0) || slope <= 0.0 {
            return 0.0;
        }
        let rise = gx.hypot(gz);
        if rise < 1e-9 {
            return 0.0;
        }
        // Ground falling away toward the pole faces it.
        let weight = (slope / 4.0).min(1.0) - ((slope - 8.0) / 4.0).clamp(0.0, 0.75);
        -(gx * self.pole.0 + gz * self.pole.1) / rise * weight
    }

    /// How much snow a column at `y` holds before terrain shape: `AT_LINE` at the
    /// climatic snow line, `FULL` from the top share of its peak up, thinning out below
    /// the line into drifts. The levels wander so they never read as contours.
    pub(crate) fn depth(&self, x: i32, z: i32, y: i32) -> f64 {
        let (line, full, below) = match &self.relief {
            Some((field, affine)) => {
                let [line_m, full_m, relief, ..] = field.at(x, z);
                let line_m = line_m - crate::mini_earth::alt_at(x, z);
                // A peak that clears the line by less than the ramp is still white over
                // its top part; one that stays below the line is only patchy.
                let clear = full_m + SnowRelief::TOP_SHARE * relief - line_m;
                let ramp = if clear > 0.0 {
                    Self::MIN_RAMP_M.min(0.6 * clear)
                } else {
                    Self::MIN_RAMP_M
                };
                let line = affine.y_for_metres(line_m);
                let full = affine.y_for_metres(full_m.max(line_m + ramp));
                (
                    line,
                    full,
                    line - affine.y_for_metres(line_m - Self::BELOW_M),
                )
            }
            None if self.affine.is_some() => {
                // A Mini Earth without a relief field: the line of this column's own place.
                let (affine, place) = (self.affine.unwrap(), crate::mini_earth::place_at(x, z));
                let line_m = place.map_or(f64::MAX, |(lat, lon)| {
                    crate::ground::snow_line_meters(lat, lon) - crate::mini_earth::alt_at(x, z)
                });
                let t = affine.y_for_metres(line_m);
                let above = affine.y_for_metres(line_m + Self::MIN_RAMP_M);
                (t, above, t - affine.y_for_metres(line_m - Self::BELOW_M))
            }
            None => match self.threshold_y {
                i32::MAX => return f64::NEG_INFINITY,
                i32::MIN => return Self::MAX_DEPTH,
                t => {
                    let bpm = self.blocks_per_meter;
                    let t = f64::from(t) - crate::mini_earth::alt_at(x, z) * bpm;
                    (t, t + Self::MIN_RAMP_M * bpm, Self::BELOW_M * bpm)
                }
            },
        };
        let y = f64::from(y);
        let wobble = (patch_noise(x, z, 32, SALT_SNOW_LINE) - 0.5) * 0.3;
        let d = if y < line {
            Self::AT_LINE + (y - line) / below.max(1.0)
        } else if y < full {
            Self::AT_LINE + (Self::FULL - Self::AT_LINE) * (y - line) / (full - line).max(1.0)
        } else {
            Self::FULL + (y - full) / below.max(1.0)
        };
        (d + wobble).min(Self::MAX_DEPTH)
    }

    /// How hard steep ground sheds snow: 1 on hills, up to 1.25 on big mountains, whose
    /// faces stand dark below snowy ridges and summits.
    pub(crate) fn steep(&self, x: i32, z: i32) -> f64 {
        self.relief.as_ref().map_or(1.0, |(field, _)| {
            1.0 + 0.25 * ((field.at(x, z)[2] - 800.0) / 1500.0).clamp(0.0, 1.0)
        })
    }
}

/// Whether an ESA snow/ice cell is a glacier or snowfield rather than a
/// misclassified bright roof or salt flat: near the snow line, or in a cold climate.
pub(crate) fn is_plausible_ice(depth: f64, climate: Climate) -> bool {
    depth > -1.1 || matches!(climate, Climate::Tundra | Climate::IceCap | Climate::Boreal)
}

/// Below this depth no terrain shape can hold snow, so callers may skip it.
pub(crate) const SNOW_MIN_DEPTH: f64 = -1.5;

/// Score from which snow fully covers the ground.
const FULL_COVER: f64 = 0.6;
/// Most a hollow or a ridge moves the score.
const HOLLOW_MAX: f64 = 0.5;

/// Snow on a column of `SnowLine::depth`, from its unrounded slope, convexity
/// (`Ground::slope_and_gradient`, `Ground::convexity`), `SnowLine::shade` and
/// `SnowLine::steep`, which scales what steep ground sheds.
///
/// Flat ground and hollows hold snow; steep faces shed it and wind strips ridges,
/// so cliffs stay dark with snow only on ledges and in gullies. Slopes facing away
/// from the sun keep it a few hundred metres lower, sunny ones lose it as much
/// higher. Every term is continuous, so the cover changes in patches rather than
/// flickering along each terrace step.
pub(crate) fn snow_cover(
    depth: f64,
    slope: f64,
    convexity: impl FnOnce() -> f64,
    shade: f64,
    steep: f64,
    x: i32,
    z: i32,
) -> Snow {
    if depth < SNOW_MIN_DEPTH {
        return Snow::None;
    }
    // Loses snow from 2 (about 14 degrees) and holds almost none past 10 (51).
    const SLOPE_TERM: [(f64, f64); 5] = [
        (2.0, 0.1),
        (4.0, 0.0),
        (6.0, -0.7),
        (8.0, -1.5),
        (10.0, -2.8),
    ];
    let slope_term = if slope <= SLOPE_TERM[0].0 {
        SLOPE_TERM[0].1
    } else {
        SLOPE_TERM
            .windows(2)
            .find(|w| slope <= w[1].0)
            .map_or(SLOPE_TERM[4].1, |w| {
                let t = (slope - w[0].0) / (w[1].0 - w[0].0);
                w[0].1 + t * (w[1].1 - w[0].1)
            })
    };
    let slope_term = if slope_term < 0.0 {
        slope_term * steep
    } else {
        slope_term
    };
    let shade_term = 0.5 * shade.clamp(-1.0, 1.0);
    // Broad snowfields and bare stretches, with finer drift along their edges.
    let drift = (patch_noise(x, z, 40, SALT_SNOW_FIELD) - 0.5) * 0.5
        + (patch_noise(x, z, 9, SALT_SNOW_DRIFT) - 0.5) * 0.25;
    let base = depth + slope_term + shade_term + drift;
    // Convexity costs nine lookups, so only where it can change the outcome.
    let score = if base + HOLLOW_MAX < 0.0 || base - HOLLOW_MAX >= FULL_COVER {
        base
    } else {
        depth + slope_term + 0.25 * convexity().clamp(-2.0, 2.0) + shade_term + drift
    };
    if score >= FULL_COVER {
        Snow::Block
    } else if score >= 0.0 {
        Snow::Layer(1 + (score / FULL_COVER * 7.0) as u8)
    } else {
        Snow::None
    }
}

/// Eighths of a block of snow over a column whose unrounded height stands `rise`
/// above the bottom of its top block, so snow follows the true slope and fills
/// the whole-block terrace steps. `None`, a world without terrain, keeps the
/// thinnest cover.
pub(crate) fn snow_eighths(snow: Snow, rise: Option<f64>) -> u8 {
    let smooth = rise
        .filter(|r| (0.0..1.0).contains(r))
        .map_or(0, |r| (r * 8.0).round() as u8)
        .min(7);
    match snow {
        Snow::None => 0,
        Snow::Layer(most) => smooth.clamp(1, most.max(1)),
        Snow::Block => smooth,
    }
}

/// Depth given to an ESA glacier cell, so ice below the snow line still carries
/// patches of old snow, as at the line itself.
pub(crate) fn glacier_depth(depth: f64) -> f64 {
    depth.max(SnowLine::AT_LINE)
}

/// Surface for flat and moderate glacier ground before snow is laid on it.
pub(crate) const GLACIER_ICE: (Block, Block) = (PACKED_ICE, PACKED_ICE);

const ICE_BLOCKS: [Block; 3] = [ICE, PACKED_ICE, BLUE_ICE];

pub(crate) fn is_ice(block: Block) -> bool {
    ICE_BLOCKS.contains(&block)
}

/// Lays `eighths` of snow over `top`, the block at `ground_y`, and swaps grass and
/// podzol for their snowy variants, which the game only does on a block update.
/// Those are blocks of their own, so a snowfield costs no per-block property
/// storage. Mapped ice turns to snow instead, as the game drops any layer on it.
pub(crate) fn place_snow(
    editor: &mut WorldEditor,
    x: i32,
    ground_y: i32,
    z: i32,
    top: Option<Block>,
    eighths: u8,
) {
    let Some(top) = top else {
        return;
    };
    let open = if eighths == 0 {
        is_ice(top) && !editor.block_exists_absolute(x, ground_y + 1, z)
    } else {
        let layer = SNOW_LAYERS[usize::from(eighths.min(7)) - 1];
        editor.set_block_if_absent_absolute(layer, x, ground_y + 1, z)
    };
    if !open {
        return;
    }
    let under = match top {
        GRASS_BLOCK => SNOWY_GRASS_BLOCK,
        PODZOL => SNOWY_PODZOL,
        _ if is_ice(top) => SNOW_BLOCK,
        _ => return,
    };
    editor.set_block_absolute(under, x, ground_y, z, Some(&[top]), None);
}

/// Cover class treated as a glacier by the surface pass.
pub(crate) fn is_glacier_cover(cover: u8) -> bool {
    cover == LC_SNOW_ICE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn red_earth_border_is_sampled_near_the_block() {
        let red = crate::ecoregion::lookup(210);
        assert_eq!(Rock::at(Climate::HotDesert, 3, 7, |_, _| red), Rock::Red);
        assert_eq!(Rock::at(Climate::HotDesert, 3, 7, |_, _| None), Rock::Grey);
        assert_eq!(
            Rock::at(Climate::Temperate, 3, 7, |_, _| unreachable!()),
            Rock::Grey
        );
        let mut shifted = 0;
        for i in 0..400 {
            let (x, z) = (i * 37 - 5000, i * 53 + 900);
            Rock::at(Climate::ColdSteppe, x, z, |sx, sz| {
                assert!((sx - x).abs() <= 40 && (sz - z).abs() <= 40);
                shifted += usize::from((sx, sz) != (x, z));
                red
            });
        }
        assert!(shifted > 300);
    }

    #[test]
    fn red_rock_is_red_from_scree_to_cliff_beds() {
        use crate::coordinate_system::cartesian::XZBBox;
        use crate::coordinate_system::geographic::LLBBox;

        let xzbbox = XZBBox::rect_from_min_max(0, 0, 15, 15).unwrap();
        let llbbox = LLBBox::new(36.9, -110.1, 36.91, -110.09).unwrap();
        let mut editor = WorldEditor::new(std::env::temp_dir(), &xzbbox, llbbox);
        fill_strata(&mut editor, 3, 3, 0, 60, true, Rock::Red);
        let red: Vec<Block> = RED_RAMP.iter().copied().chain([BROWN_TERRACOTTA]).collect();
        for y in 0..=60 {
            assert!(
                editor.check_for_block_absolute(3, y, 3, Some(&red), None),
                "y={y}"
            );
        }
        for x in 0..40 {
            for z in 0..40 {
                for slope in [5, 7, 12] {
                    let (top, under) = steep_palette(x, z, 50, slope, LC_BARE, Rock::Red, || 0.0);
                    assert!(!matches!(top, STONE | GRAVEL | ANDESITE), "{top:?}");
                    assert_eq!(under, RED_SANDSTONE);
                }
            }
        }
    }

    #[test]
    fn fill_strata_lays_every_bed_and_keeps_what_is_there() {
        use crate::coordinate_system::cartesian::XZBBox;
        use crate::coordinate_system::geographic::LLBBox;

        let xzbbox = XZBBox::rect_from_min_max(0, 0, 15, 15).unwrap();
        let llbbox = LLBBox::new(54.6, 9.9, 54.61, 9.91).unwrap();
        let mut editor = WorldEditor::new(std::env::temp_dir(), &xzbbox, llbbox);
        editor.set_block_absolute(GRAVEL, 5, 20, 5, None, None);
        fill_strata(&mut editor, 5, 5, 0, 40, false, Rock::Grey);
        let strata = Strata::at(5, 5);
        for y in 0..=40 {
            // Tone is interpolated between samples, so only those match exactly.
            let want: &[Block] = if y == 20 {
                &[GRAVEL]
            } else if y % TONE_STEP == 0 {
                &[strata.shaded(y, 41 - y)]
            } else {
                &FACE_RAMP
            };
            assert!(
                editor.check_for_block_absolute(5, y, 5, Some(want), None),
                "y={y}"
            );
        }
    }

    #[test]
    fn faces_shade_from_light_to_dark_and_darken_toward_the_foot() {
        let mut counts = std::collections::HashMap::new();
        let (mut top_dark, mut foot_dark) = (0, 0);
        for x in 0..40 {
            for z in 0..40 {
                let strata = Strata::at(x, z);
                for y in 0..300 {
                    *counts.entry(strata.shaded(y, 0)).or_insert(0) += 1;
                }
                let (kind, tone) = (strata.block(60), strata.tone(60));
                top_dark += Strata::step(kind, tone, 0);
                foot_dark += Strata::step(kind, tone, 40);
            }
        }
        for block in FACE_RAMP {
            assert!(
                counts.get(&block).copied().unwrap_or(0) > 0,
                "{block:?} unused"
            );
        }
        let stone = f64::from(counts[&STONE]) / 480_000.0;
        assert!((0.35..0.65).contains(&stone), "{counts:?}");
        assert!(foot_dark > top_dark, "{foot_dark} vs {top_dark}");
    }

    #[test]
    fn streaks_mark_a_minority_of_sheer_faces() {
        let (mut deep, mut tuff, mut total) = (0, 0, 0);
        for x in 0..200 {
            for z in 0..200 {
                total += 1;
                match streak_block(x, z, Rock::Grey) {
                    Some(DEEPSLATE) => deep += 1,
                    Some(TUFF) => tuff += 1,
                    _ => {}
                }
            }
        }
        let share = f64::from(deep + tuff) / f64::from(total);
        assert!((0.15..0.3).contains(&share), "{share}");
        assert!(deep > 0 && deep < tuff, "{deep} deepslate, {tuff} tuff");
        // Down one streaked column the streak breaks off now and then.
        let (x, z) = (0..200)
            .flat_map(|x| (0..200).map(move |z| (x, z)))
            .find(|&(x, z)| streak_block(x, z, Rock::Grey).is_some())
            .unwrap();
        let runs = (0..200).filter(|&y| streak_runs(x, z, y)).count();
        assert!((80..200).contains(&runs), "{runs}");
    }

    #[test]
    fn talus_gathers_below_walls_on_open_ground() {
        let coverage = |near: f64| {
            (0..200)
                .flat_map(|x| (0..200).map(move |z| (x, z)))
                .filter(|&(x, z)| talus_palette(x, z, near, LC_GRASSLAND, Rock::Grey).is_some())
                .count() as f64
                / 40_000.0
        };
        let (foot, out) = (coverage(1.0), coverage(0.3));
        assert!(
            (0.7..0.9).contains(&foot) && (0.15..0.35).contains(&out),
            "{foot} {out}"
        );
        assert_eq!(coverage(0.0), 0.0);
        for cover in [crate::land_cover::LC_BUILT_UP, LC_CROPLAND, LC_SNOW_ICE] {
            assert!((0..50).all(|x| talus_palette(x, 3, 1.0, cover, Rock::Grey).is_none()));
        }

        // A 40-block wall rising from x = 24 on flat ground.
        let heights: Vec<Vec<f32>> = (0..64)
            .map(|_| (0..64).map(|x| if x >= 24 { 40.0 } else { 0.0 }).collect())
            .collect();
        let ground = Ground::new_elevation_test(heights, 64, 64);
        let near = |chunk_x: i32, x: i32| {
            let field = TalusField::new(&ground, chunk_x, 1, (0, 0)).expect("relief");
            field.near(x, 30, ground.level_exact(XZPoint::new(x, 30)))
        };
        assert_eq!(near(1, 21), 1.0);
        assert_eq!(near(1, 16), 0.6);
        assert_eq!(near(0, 10), 0.3);
        assert_eq!(near(0, 2), 0.0);
        // On top of the wall the ground only drops away.
        assert_eq!(near(2, 40), 0.0);
        // No relief, no lattice.
        let flat = Ground::new_elevation_test(vec![vec![0.0; 64]; 64], 64, 64);
        assert!(TalusField::new(&flat, 1, 1, (0, 0)).is_none());
    }

    #[test]
    fn patch_noise_shares_match_their_thresholds() {
        let samples: Vec<f64> = (0..300)
            .flat_map(|x| (0..300).map(move |z| patch_noise(x * 3, z * 3, 16, 0xABCD)))
            .collect();
        for threshold in [0.1, 0.2, 0.5, 0.8] {
            let share =
                samples.iter().filter(|&&v| v < threshold).count() as f64 / samples.len() as f64;
            assert!(
                (share - threshold).abs() < 0.05,
                "{share} of samples below {threshold}"
            );
        }
    }

    #[test]
    fn strata_are_layered_by_altitude() {
        let strata = Strata::at(100, 200);
        // Beds vary in thickness instead of repeating every four blocks.
        let mut runs = Vec::new();
        let mut run = 1;
        for y in 0..400 {
            if strata.layer(y + 1) == strata.layer(y) {
                run += 1;
            } else {
                runs.push(run);
                run = 1;
            }
        }
        let (min, max) = (runs.iter().min().unwrap(), runs.iter().max().unwrap());
        assert!(*min <= 3 && *max >= 7, "bed thicknesses {runs:?}");
        // Walking up the column gives the same beds as looking each height up.
        let mut cursor = 0;
        for y in -64..400 {
            assert_eq!(strata.layer_walk(y, &mut cursor), strata.layer(y), "y={y}");
        }
        // Layers keep their order up the column: no bed comes back once passed.
        let layers: Vec<i32> = (0..400).map(|y| strata.layer(y)).collect();
        assert!(layers.windows(3).all(|w| w[2] >= w[0]), "{layers:?}");
        // One bed is several blocks thick, so neighbouring heights mostly agree.
        let same = (0..200)
            .filter(|&y| strata.block(y) == strata.block(y + 1))
            .count();
        assert!(same > 130, "{same} of 200 steps stayed in their bed");
        let kinds: std::collections::HashSet<_> = (0..400).map(|y| strata.block(y)).collect();
        assert!(kinds.contains(&STONE) && kinds.contains(&ANDESITE) && kinds.contains(&TUFF));
    }

    #[test]
    fn cliffs_are_rock_not_deepslate() {
        for x in 0..64 {
            for z in 0..64 {
                let (top, under) = steep_palette(x, z, 120, 12, LC_TREE_COVER, Rock::Grey, || 0.0);
                assert!(
                    matches!(top, STONE | ANDESITE | COBBLESTONE | TUFF),
                    "{top:?}"
                );
                assert_eq!(under, STONE);
            }
        }
    }

    #[test]
    fn steep_vegetated_slopes_keep_soil_between_outcrops() {
        let (mut soil, mut rock) = (0, 0);
        for x in 0..128 {
            for z in 0..128 {
                match steep_palette(x, z, 90, 5, LC_TREE_COVER, Rock::Grey, || 0.0).0 {
                    GRASS_BLOCK | COARSE_DIRT => soil += 1,
                    _ => rock += 1,
                }
            }
        }
        let share = f64::from(soil) / f64::from(soil + rock);
        assert!((0.45..0.75).contains(&share), "soil share {share}");
    }

    #[test]
    fn snow_sticks_to_flat_ground_and_hollows_not_cliffs() {
        let flat = snow_cover(1.5, 1.0, || 0.0, 0.0, 1.0, 3, 4);
        assert_eq!(flat, Snow::Block);
        let mut cliff_blocks = 0;
        for x in 0..64 {
            for z in 0..64 {
                if snow_cover(1.5, 12.0, || 0.0, 1.0, 1.0, x, z) == Snow::Block {
                    cliff_blocks += 1;
                }
            }
        }
        assert_eq!(
            cliff_blocks, 0,
            "a sheer face never carries full snow cover"
        );
        // Far below the line nothing settles, whatever the shape.
        assert_eq!(snow_cover(-2.0, 0.0, || 2.0, 1.0, 1.0, 0, 0), Snow::None);
    }

    #[test]
    fn nothing_settles_below_the_minimum_depth() {
        for x in 0..96 {
            for z in 0..96 {
                assert_eq!(
                    snow_cover(SNOW_MIN_DEPTH, 0.0, || 2.0, 1.0, 1.0, x, z),
                    Snow::None
                );
            }
        }
    }

    #[test]
    fn shaded_slopes_hold_more_snow_than_sunny_ones() {
        let covered = |shade: f64| {
            (0..64)
                .flat_map(|x| (0..64).map(move |z| (x, z)))
                .filter(|&(x, z)| snow_cover(0.2, 4.0, || 0.0, shade, 1.0, x, z) != Snow::None)
                .count()
        };
        assert!(covered(1.0) > covered(0.0) && covered(0.0) > covered(-1.0));
    }

    #[test]
    fn slopes_facing_the_pole_are_shaded() {
        // Rising to the south, so the ground faces north.
        let heights: Vec<Vec<f32>> = (0..32).map(|z| vec![z as f32 * 0.5; 32]).collect();
        let ground = Ground::new_elevation_test(heights, 32, 32);
        let at = XZPoint::new(16, 16);
        let fall = ground.slope_and_gradient(at).1;
        let shade = |lat: f64, rotation: f64, slope: f64| {
            SnowLine::new(&ground, lat, rotation).shade(fall, slope)
        };
        assert!((shade(47.0, 0.0, 4.0) - 1.0).abs() < 1e-9);
        assert!((shade(-47.0, 0.0, 4.0) + 1.0).abs() < 1e-9);
        assert!((shade(47.0, 0.0, 2.0) - 0.5).abs() < 1e-9);
        assert!((shade(47.0, 0.0, 8.0) - 1.0).abs() < 1e-9);
        assert!((shade(47.0, 0.0, 14.0) - 0.25).abs() < 1e-9);
        assert_eq!(shade(3.0, 0.0, 4.0), 0.0);
        // A quarter turn clockwise points north along +x, across this slope.
        assert!(shade(47.0, 90.0, 4.0).abs() < 1e-9);
        let west: Vec<Vec<f32>> = (0..32)
            .map(|_| (0..32).map(|x| -(x as f32) * 0.5).collect())
            .collect();
        let ground = Ground::new_elevation_test(west, 32, 32);
        let line = SnowLine::new(&ground, 47.0, 90.0);
        let fall = ground.slope_and_gradient(at).1;
        assert!((line.shade(fall, 4.0) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn convexity_is_read_only_where_it_decides() {
        let reads = std::cell::Cell::new(0);
        let hollow = || {
            reads.set(reads.get() + 1);
            2.0
        };
        assert_eq!(snow_cover(2.5, 0.0, hollow, 0.0, 1.0, 0, 0), Snow::Block);
        assert_eq!(snow_cover(-1.4, 12.0, hollow, 0.0, 1.0, 0, 0), Snow::None);
        assert_eq!(reads.get(), 0);
        for x in 0..64 {
            let lazy = snow_cover(0.3, 2.0, hollow, 0.0, 1.0, x, 0);
            let eager = snow_cover(0.3, 2.0, || 2.0, 0.0, 1.0, x, 0);
            assert_eq!(lazy, eager);
        }
    }

    #[test]
    fn snow_lies_on_the_ground_and_takes_the_place_of_ice() {
        use crate::coordinate_system::cartesian::XZBBox;
        use crate::coordinate_system::geographic::LLBBox;

        let xzbbox = XZBBox::rect_from_min_max(0, 0, 15, 15).unwrap();
        let llbbox = LLBBox::new(54.6, 9.9, 54.61, 9.91).unwrap();
        let mut editor = WorldEditor::new(std::env::temp_dir(), &xzbbox, llbbox);
        for (x, ground) in [(1, GRASS_BLOCK), (2, PACKED_ICE), (3, STONE)] {
            editor.set_block_absolute(ground, x, 10, 1, None, None);
            place_snow(&mut editor, x, 10, 1, Some(ground), 3);
        }
        // Something already standing on the ground keeps its place.
        editor.set_block_absolute(PACKED_ICE, 4, 10, 1, None, None);
        editor.set_block_absolute(STONE, 4, 11, 1, None, None);
        place_snow(&mut editor, 4, 10, 1, Some(PACKED_ICE), 3);
        let at =
            |x: i32, y: i32, b: Block| editor.check_for_block_absolute(x, y, 1, Some(&[b]), None);
        assert!(at(1, 10, SNOWY_GRASS_BLOCK) && at(1, 11, SNOW_LAYERS[2]));
        assert!(at(2, 10, SNOW_BLOCK) && at(2, 11, SNOW_LAYERS[2]));
        assert!(at(3, 10, STONE) && at(3, 11, SNOW_LAYERS[2]));
        assert!(at(4, 10, PACKED_ICE) && at(4, 11, STONE));
    }

    #[test]
    fn snow_depth_follows_the_unrounded_surface() {
        // A terrace step rises one block over eight columns; the snow on it fills in
        // the step, eighth by eighth.
        let depths: Vec<u8> = (0..8)
            .map(|i| snow_eighths(Snow::Block, Some(f64::from(i) / 8.0)))
            .collect();
        assert_eq!(depths, [0, 1, 2, 3, 4, 5, 6, 7]);
        // Partial cover keeps at least a dusting and thins out toward its edge.
        assert_eq!(snow_eighths(Snow::Layer(7), Some(0.0)), 1);
        assert_eq!(snow_eighths(Snow::Layer(2), Some(0.9)), 2);
        assert_eq!(snow_eighths(Snow::Layer(7), None), 1);
        assert_eq!(snow_eighths(Snow::Block, None), 0);
        // Ground flattened away from the terrain keeps the thinnest cover.
        assert_eq!(snow_eighths(Snow::Layer(7), Some(3.0)), 1);
        assert_eq!(snow_eighths(Snow::None, Some(0.5)), 0);
    }

    #[test]
    fn snow_thickens_from_the_line_to_full_cover_and_thins_into_drifts_below() {
        // Half a block a metre: the line at y 100, full cover 700 m (350 blocks) higher.
        let line = SnowLine {
            threshold_y: 100,
            blocks_per_meter: 0.5,
            relief: None,
            affine: None,
            pole: (0.0, 0.0),
        };
        for x in 0..64 {
            let at = |y| line.depth(x, 7, y);
            assert!((at(100) - SnowLine::AT_LINE).abs() <= 0.15);
            assert!((at(450) - SnowLine::FULL).abs() <= 0.15);
            assert!(at(275) > at(100) && at(450) > at(275));
            assert!(at(100 - 250) < -0.75);
            assert!(at(100 - 450) < SNOW_MIN_DEPTH);
            assert!(at(5000) <= SnowLine::MAX_DEPTH);
        }
    }

    #[test]
    fn big_mountains_shed_more_snow_off_steep_ground() {
        let covered = |steep: f64| {
            (0..64)
                .flat_map(|x| (0..64).map(move |z| (x, z)))
                .filter(|&(x, z)| snow_cover(1.8, 7.0, || 0.0, 0.0, steep, x, z) == Snow::Block)
                .count()
        };
        assert!(
            covered(1.25) * 4 < covered(1.0) * 3,
            "{} {}",
            covered(1.25),
            covered(1.0)
        );
        // Gentle ground keeps its snow however big the mountain.
        assert_eq!(snow_cover(1.0, 1.0, || 0.0, 0.0, 1.3, 0, 0), Snow::Block);
    }

    #[test]
    fn a_disabled_snow_line_never_snows() {
        let line = SnowLine {
            threshold_y: i32::MAX,
            blocks_per_meter: 1.0,
            relief: None,
            affine: None,
            pole: (0.0, -1.0),
        };
        assert_eq!(
            snow_cover(line.depth(0, 0, 5000), 0.0, || 2.0, 1.0, 1.0, 0, 0),
            Snow::None
        );
    }

    #[test]
    fn scree_runs_down_gullies_and_rock_shows_on_ribs() {
        let count = |cover: u8, convexity: f64, want: fn((Block, Block)) -> bool| {
            (0..128)
                .flat_map(|x| (0..128).map(move |z| (x, z)))
                .filter(|&(x, z)| want(steep_palette(x, z, 90, 5, cover, Rock::Grey, || convexity)))
                .count()
        };
        let loose = |p: (Block, Block)| p == Rock::Grey.loose();
        assert!(count(LC_BARE, 2.0, loose) > count(LC_BARE, 0.0, loose));
        assert!(count(LC_BARE, 0.0, loose) > count(LC_BARE, -2.0, loose));
        let soil = |p: (Block, Block)| matches!(p.0, GRASS_BLOCK | COARSE_DIRT);
        assert!(count(LC_TREE_COVER, 2.0, soil) > count(LC_TREE_COVER, -2.0, soil));
    }

    #[test]
    fn peat_is_moss_with_hummocks_and_wet_hollows() {
        let tops: Vec<Block> = (0..128)
            .flat_map(|x| (0..128).map(move |z| peat_bog(x, z).0))
            .collect();
        let share = |b: Block| tops.iter().filter(|&&t| t == b).count() as f64 / tops.len() as f64;
        assert!(share(MOSS_BLOCK) > 0.35, "moss {}", share(MOSS_BLOCK));
        assert!((0.05..0.3).contains(&share(MUD)), "mud {}", share(MUD));
        assert!(share(PODZOL) > 0.1, "podzol {}", share(PODZOL));
    }

    #[test]
    fn peat_needs_a_cool_climate() {
        assert!(is_peat_climate(Climate::Boreal, 45.0));
        assert!(is_peat_climate(Climate::Tundra, 70.0));
        assert!(is_peat_climate(Climate::Temperate, 58.0));
        assert!(!is_peat_climate(Climate::Temperate, 50.0));
        assert!(!is_peat_climate(Climate::TropicalSavanna, 10.0));
    }

    #[test]
    fn blue_ice_shows_on_steep_ice_and_ridges() {
        let blue = |slope: i32, convexity: f64| {
            (0..64)
                .flat_map(|x| (0..64).map(move |z| (x, z)))
                .filter(|&(x, z)| glacier_ice(x, z, slope, || convexity).0 == BLUE_ICE)
                .count()
        };
        assert_eq!(blue(0, 0.0), 0);
        assert_eq!(blue(0, 2.0), 0, "a hollow fills with snow");
        assert!(blue(0, -2.0) > 0, "a ridge is blown clear");
        assert!(blue(4, 0.0) > blue(0, -2.0));
    }
}
