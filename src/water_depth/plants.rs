//! What grows on the vanilla bed, by the water's biome: seagrass clumps, kelp fields, and in
//! warm seas coral and sea pickles; lily pads on swamps. Placed per 16 x 16 world cell, over
//! the water as it stands once every fill and carve is done.

use super::bed::{chance, noise, Bed};
use super::{bridge_adjacent, carve_depth, lc_water_surface, BigWaterField};
use crate::block_definitions::{
    Block, BlockWithProperties, AIR, BRAIN_CORAL, BRAIN_CORAL_BLOCK, BRAIN_CORAL_FAN, BUBBLE_CORAL,
    BUBBLE_CORAL_BLOCK, BUBBLE_CORAL_FAN, CLAY, DIRT, FIRE_CORAL, FIRE_CORAL_BLOCK, FIRE_CORAL_FAN,
    GRAVEL, HORN_CORAL, HORN_CORAL_BLOCK, HORN_CORAL_FAN, KELP, KELP_PLANT, LILY_PAD, MUD, SAND,
    SEAGRASS, SEA_PICKLE, STONE, TALL_SEAGRASS_BOTTOM, TALL_SEAGRASS_TOP, TUBE_CORAL,
    TUBE_CORAL_BLOCK, TUBE_CORAL_FAN, WATER,
};
use crate::coordinate_system::cartesian::XZPoint;
use crate::floodfill_cache::RoadMaskBitmap;
use crate::ground::Ground;
use crate::world_editor::WorldEditor;

const CELL: i32 = 16;
/// Lattice of the coral heads, and of the reef patches they stand in.
const HEAD: i32 = 5;
const PATCH: i32 = 40;
/// Lattice of the reefs of a regional run, which come in all sizes, and the most of the bed's
/// depth they grow at.
const REEF: i32 = 64;
const REEF_DEPTH: std::ops::RangeInclusive<i32> = 5..=17;
/// What a plant may stand on.
const SOIL: &[Block] = &[DIRT, GRAVEL, SAND, CLAY, MUD, STONE];
/// Block, plant and fan of each coral colour.
const CORALS: [[Block; 3]; 5] = [
    [TUBE_CORAL_BLOCK, TUBE_CORAL, TUBE_CORAL_FAN],
    [BRAIN_CORAL_BLOCK, BRAIN_CORAL, BRAIN_CORAL_FAN],
    [BUBBLE_CORAL_BLOCK, BUBBLE_CORAL, BUBBLE_CORAL_FAN],
    [FIRE_CORAL_BLOCK, FIRE_CORAL, FIRE_CORAL_FAN],
    [HORN_CORAL_BLOCK, HORN_CORAL, HORN_CORAL_FAN],
];
/// A surface stands at most this far over the terrain.
const SURFACE_REACH: i32 = 20;

/// The area planted and what it is planted from.
pub(super) struct Planting<'a, 'w> {
    pub editor: &'a mut WorldEditor<'w>,
    pub ground: &'a Ground,
    pub origin: (i32, i32),
    pub field: &'a BigWaterField,
    pub bed: &'a Bed,
    pub roads: &'a RoadMaskBitmap,
    /// Inclusive block ranges written.
    pub area: (i32, i32, i32, i32),
}

impl Planting<'_, '_> {
    /// The water surface and the bed under it, where (x, z) is planted and holds open water
    /// down to soil.
    fn column(&self, x: i32, z: i32) -> Option<(i32, i32)> {
        let (min_x, max_x, min_z, max_z) = self.area;
        if x < min_x || x > max_x || z < min_z || z > max_z || self.field.dist_at(x, z) == 0 {
            return None;
        }
        // Nothing grows on the concrete of a channel.
        if self.field.edges.as_ref().is_some_and(|e| e.is_bare(x, z)) {
            return None;
        }
        let coord = XZPoint::new(x - self.origin.0, z - self.origin.1);
        let ground_y = self.editor.get_ground_level(x, z);
        let lowest = self.ground.water_level(coord).min(ground_y);
        let water = |y| {
            self.editor
                .check_for_block_absolute(x, y, z, Some(&[WATER]), None)
        };
        let top = (lowest..=ground_y + SURFACE_REACH)
            .rev()
            .find(|&y| water(y))?;
        let mut bed_y = top - 1;
        while bed_y > crate::world_editor::min_y() && water(bed_y) {
            bed_y -= 1;
        }
        self.editor
            .check_for_block_absolute(x, bed_y, z, Some(SOIL), None)
            .then_some((top, bed_y))
    }

    fn put(&mut self, block: Block, x: i32, y: i32, z: i32) {
        self.editor
            .set_block_absolute(block, x, y, z, Some(&[WATER]), None);
    }

    /// Every cell that can reach the area from `reach` blocks away.
    fn cells(&self, reach: i32) -> impl Iterator<Item = (i32, i32)> {
        let (min_x, max_x, min_z, max_z) = self.area;
        let span =
            move |lo: i32, hi: i32| (lo - reach).div_euclid(CELL)..=(hi + reach).div_euclid(CELL);
        span(min_x, max_x).flat_map(move |a| span(min_z, max_z).map(move |b| (a, b)))
    }

    /// `share` scales the grass, kelp and pickles, `coral` the reefs; 1 is the game's.
    pub(super) fn plant(&mut self, share: f64, coral: f64) {
        let cells: Vec<_> = self.cells(8).collect();
        let warm_at = |bed: &Bed, a: i32, b: i32| {
            bed.place_at(a * CELL + CELL / 2, b * CELL + CELL / 2).biome == "minecraft:warm_ocean"
        };
        let warm: Vec<_> = cells
            .iter()
            .copied()
            .filter(|&(a, b)| warm_at(self.bed, a, b))
            .collect();
        // In a regional run each head asks for itself, so no reef ends on the lattice.
        let regional = self.ground.water_biomes().is_some();
        self.reefs(if regional { &cells } else { &warm }, coral);
        for &(a, b) in &cells {
            let at = |k: u32| {
                (
                    a * CELL + (chance(a, b, k) * f64::from(CELL)) as i32,
                    b * CELL + (chance(a, b, k + 1) * f64::from(CELL)) as i32,
                )
            };
            let middle = (a * CELL + CELL / 2, b * CELL + CELL / 2);
            let biome = self.bed.place_at(middle.0, middle.1).biome;
            let warm = biome == "minecraft:warm_ocean";
            self.kelp(a, b, share);
            self.grass(a, b, at(400), biome, share);
            if warm && chance(a, b, 420) < 1.0 / 16.0 {
                self.pickles(a, b, at(421), share);
            }
            if biome == "minecraft:swamp" || biome == "minecraft:mangrove_swamp" {
                self.pads(a, b, share);
            }
        }
    }

    /// A clump round `(cx, cz)`, dense in its middle.
    fn grass(&mut self, a: i32, b: i32, (cx, cz): (i32, i32), biome: &str, share: f64) {
        let (tries, tall) = match biome {
            "minecraft:frozen_river" | "minecraft:frozen_ocean" => return,
            "minecraft:cold_ocean" => (32, 0.3),
            "minecraft:warm_ocean" | "minecraft:lukewarm_ocean" => (80, 0.3),
            "minecraft:ocean" => (48, 0.3),
            "minecraft:swamp" | "minecraft:mangrove_swamp" => (64, 0.6),
            _ => (48, 0.4),
        };
        let spread = |k| (chance(a, b, k) * 8.0) as i32 - (chance(a, b, k + 1) * 8.0) as i32;
        for t in 0..(f64::from(tries) * share).round() as u32 {
            let (x, z) = (cx + spread(500 + 4 * t), cz + spread(502 + 4 * t));
            let Some((top, bed_y)) = self.column(x, z) else {
                continue;
            };
            let place = self.bed.place_at(x, z);
            let shore = self.field.dist_at(x, z);
            // Bare sand beaches and stony shores grow nothing.
            if (place.beach && shore <= 36) || (place.rocky && shore <= 18) {
                continue;
            }
            let depth = top - bed_y;
            if depth >= 4 && !self.roads.is_empty() && bridge_adjacent(self.roads, x, z) {
                continue;
            }
            let tall = if depth > 16 && biome.ends_with("ocean") {
                0.8
            } else {
                tall
            };
            if depth >= 2 && chance(x, z, 900) < tall {
                if self
                    .editor
                    .check_for_block_absolute(x, bed_y + 2, z, Some(&[WATER]), None)
                {
                    self.put(TALL_SEAGRASS_BOTTOM, x, bed_y + 1, z);
                    self.put(TALL_SEAGRASS_TOP, x, bed_y + 2, z);
                }
            } else {
                self.put(SEAGRASS, x, bed_y + 1, z);
            }
        }
    }

    /// Fields 40 to 100 blocks across in the temperate, cold and lukewarm seas.
    fn kelp(&mut self, a: i32, b: i32, share: f64) {
        // Tried only where the cell or a neighbour is sea, then by the column's own water.
        let sea_by = (-1..=1).any(|d| {
            let at = |k: i32| k * CELL + CELL / 2;
            let near = [(at(a + d), at(b)), (at(a), at(b + d))];
            near.iter()
                .any(|&(x, z)| self.bed.place_at(x, z).biome.ends_with("ocean"))
        });
        if !sea_by {
            return;
        }
        const TRIES: u32 = 180;
        for t in 0..TRIES {
            let x = a * CELL + (chance(a, b, 1100 + 3 * t) * f64::from(CELL)) as i32;
            let z = b * CELL + (chance(a, b, 1101 + 3 * t) * f64::from(CELL)) as i32;
            let field = noise(f64::from(x), f64::from(z), 80.0, 9);
            // Lukewarm water is tried two thirds as often.
            let tries = match self.bed.mixed_place(x, z).biome {
                "minecraft:ocean" | "minecraft:cold_ocean" => TRIES,
                "minecraft:lukewarm_ocean" => TRIES * 2 / 3,
                _ => continue,
            };
            if t >= tries || f64::from(t) >= (f64::from(tries) * field * 2.0 * share).ceil() {
                continue;
            }
            let Some((top, bed_y)) = self.column(x, z) else {
                continue;
            };
            let depth = top - bed_y;
            // From 5 deep, thicker further down, in loose groups with open lanes between.
            let (fx, fz) = (f64::from(x), f64::from(z));
            let deeper = (f64::from(depth - 4) / 10.0).min(1.0);
            if depth < 5
                || chance(x, z, 1103) >= 0.1 + 0.8 * deeper
                || noise(fx, fz, 19.0, 13) < 0.0
                || noise(fx, fz, 31.0, 12).abs() < 0.07
            {
                continue;
            }
            // At least one block of water over the tip.
            let height = (1 + (chance(a, b, 1102 + 3 * t) * 10.0) as i32).min(depth - 1);
            if !self
                .editor
                .check_for_block_absolute(x, bed_y + 1, z, Some(&[WATER]), None)
            {
                continue;
            }
            for y in bed_y + 1..bed_y + height {
                self.put(KELP_PLANT, x, y, z);
            }
            self.put(KELP, x, bed_y + height, z);
        }
    }

    fn pickles(&mut self, a: i32, b: i32, (cx, cz): (i32, i32), share: f64) {
        let spread = |k| (chance(a, b, k) * 8.0) as i32 - (chance(a, b, k + 1) * 8.0) as i32;
        for t in 0..(20.0 * share).round() as u32 {
            let (x, z) = (cx + spread(1600 + 4 * t), cz + spread(1602 + 4 * t));
            let Some((_, bed_y)) = self.column(x, z) else {
                continue;
            };
            let count = 1 + (chance(x, z, 901) * 4.0) as u32;
            self.put_wet(SEA_PICKLE, Some(count), x, bed_y + 1, z);
        }
    }

    /// A reef of a regional run over (x, z): 7 to 30 blocks across its middle, stretched, its
    /// outline bent by broad and by fine noise, open only where the surface is a warm sea's and
    /// the water no harbour's.
    fn reef(&self, x: i32, z: i32, coral: f64) -> Option<(f64, [[Block; 3]; 2])> {
        let (fx, fz) = (f64::from(x), f64::from(z));
        let bend = |salt| 9.0 * noise(fx, fz, 38.0, salt) + 5.0 * noise(fx, fz, 13.0, salt + 1);
        let (bx, bz) = (fx + bend(20), fz + bend(22));
        let mut best: Option<(f64, [[Block; 3]; 2])> = None;
        let (px, pz) = (x.div_euclid(REEF), z.div_euclid(REEF));
        for (i, j) in (-1..=1).flat_map(|i| (-1..=1).map(move |j| (px + i, pz + j))) {
            for n in 0..2 {
                let roll = |k: u32| chance(i, j, 3400 + 20 * n + k);
                if roll(0) >= 0.7 * coral {
                    continue;
                }
                let cx = (f64::from(i) + roll(1)) * f64::from(REEF);
                let cz = (f64::from(j) + roll(2)) * f64::from(REEF);
                let (sin, cos) = (roll(6) * std::f64::consts::PI).sin_cos();
                let (dx, dz) = (bx - cx, bz - cz);
                let stretch = 1.0 + 0.7 * roll(7);
                let far = ((dx * cos + dz * sin) / stretch).hypot((dz * cos - dx * sin) * stretch);
                // Many small ones to a few big ones.
                let inside = 1.0 - far / (7.0 + 23.0 * roll(3).powi(2));
                if inside > best.map_or(0.0, |b| b.0) {
                    let colour = |k| CORALS[(roll(k) * 5.0) as usize];
                    best = Some((inside, [colour(4), colour(5)]));
                }
            }
        }
        best.filter(|_| {
            let coord = XZPoint::new(x - self.origin.0, z - self.origin.1);
            self.ground
                .water_biomes()
                .is_some_and(|w| w.holds_reef(coord))
        })
    }

    /// The reef patch over (x, z), if any: how far in (0 rim, 1 middle) and its two colours.
    fn patch(&self, x: i32, z: i32, coral: f64) -> Option<(f64, [[Block; 3]; 2])> {
        if self.ground.water_biomes().is_some() {
            return self.reef(x, z, coral);
        }
        let (px, pz) = (x.div_euclid(PATCH), z.div_euclid(PATCH));
        let ragged = 7.0 * noise(f64::from(x), f64::from(z), 11.0, 10);
        let mut best: Option<(f64, [[Block; 3]; 2])> = None;
        for (i, j) in (-1..=1).flat_map(|i| (-1..=1).map(move |j| (px + i, pz + j))) {
            let roll = |k: u32| chance(i, j, 3000 + k);
            if roll(0) >= 0.6 * coral {
                continue;
            }
            let (cx, cz) = (
                f64::from(i * PATCH) + roll(1) * f64::from(PATCH),
                f64::from(j * PATCH) + roll(2) * f64::from(PATCH),
            );
            let far = (f64::from(x) - cx).hypot(f64::from(z) - cz) + ragged;
            let inside = 1.0 - far / (9.0 + 13.0 * roll(3));
            if inside > best.map_or(0.0, |b| b.0) {
                let colour = |k| CORALS[(roll(k) * 5.0) as usize];
                best = Some((inside, [colour(4), colour(5)]));
            }
        }
        best
    }

    /// The bed block of (x, z) where a reef may stand, with the surface over it. Read from the
    /// field alone, so every job sees the same reef.
    fn reef_bed(&self, x: i32, z: i32) -> Option<(i32, i32)> {
        let depth = self.field.depth_at(x, z);
        let fits = if self.ground.water_biomes().is_some() {
            REEF_DEPTH.contains(&depth) && self.field.dist_at(x, z) >= 36
        } else {
            depth >= 6 && self.field.dist_at(x, z) >= 90
        };
        if !fits
            || self
                .field
                .local_idx(x, z)
                .is_none_or(|i| self.bed.floor[i] != 0)
            || (!self.roads.is_empty() && bridge_adjacent(self.roads, x, z))
        {
            return None;
        }
        let coord = XZPoint::new(x - self.origin.0, z - self.origin.1);
        let surface = lc_water_surface(self.ground, coord, self.editor.get_ground_level(x, z))?;
        Some((surface, surface - carve_depth(depth, surface) - 1))
    }

    /// The coral blocks of the heads rooted in cell (a, b), with their colour.
    fn heads(&self, a: i32, b: i32, coral: f64) -> Vec<(i32, i32, i32, [Block; 3])> {
        let mut out = Vec::new();
        let span = |c: i32| (c * CELL).div_euclid(HEAD) - 1..=((c + 1) * CELL).div_euclid(HEAD);
        for (i, j) in span(a).flat_map(|i| span(b).map(move |j| (i, j))) {
            let roll = |k: u32| chance(i, j, 3100 + k);
            let x = i * HEAD + (roll(0) * 3.0) as i32;
            let z = j * HEAD + (roll(1) * 3.0) as i32;
            if x.div_euclid(CELL) != a || z.div_euclid(CELL) != b {
                continue;
            }
            let Some((inside, colours)) = self.patch(x, z, coral) else {
                continue;
            };
            // Close in the middle, and sand lanes winding through.
            if roll(2) >= 0.35 + 0.8 * inside
                || noise(f64::from(x), f64::from(z), 17.0, 11).abs() < 0.05
            {
                continue;
            }
            let Some((surface, bed_y)) = self.reef_bed(x, z) else {
                continue;
            };
            let high = (3 + (4.0 * inside + 2.5 * roll(3)) as i32)
                .min(8)
                .min(surface - bed_y - 4);
            if high < 2 {
                continue;
            }
            let colour = colours[usize::from(roll(4) < 0.3)];
            // From above a cap reads as a disc, so a regional reef has few, and lopsided ones.
            let kind = match roll(5) {
                r if self.ground.water_biomes().is_none() => (r * 3.0) as u32,
                r if r < 0.45 => 0,
                r if r < 0.88 => 1,
                _ => 3,
            };
            for (dx, dy, dz) in coral_head(kind, high, (roll(6) * 4.0) as u32) {
                out.push((x + dx, bed_y + dy, z + dz, colour));
            }
        }
        out
    }

    /// A plant, fan or pickle in water; always waterlogged, or it dries out.
    fn put_wet(&mut self, block: Block, extra: Option<u32>, x: i32, y: i32, z: i32) {
        let mut properties = fastnbt::nbt!({ "waterlogged": "true" });
        if let (Some(n), fastnbt::Value::Compound(map)) = (extra, &mut properties) {
            map.insert("pickles".into(), fastnbt::Value::String(n.to_string()));
        }
        let block = BlockWithProperties {
            block,
            properties: Some(std::sync::Arc::new(properties)),
        };
        self.editor
            .set_block_with_properties_absolute(block, x, y, z, Some(&[WATER]), None);
    }

    fn inside_area(&self, x: i32, z: i32) -> bool {
        let (min_x, max_x, min_z, max_z) = self.area;
        (min_x..=max_x).contains(&x) && (min_z..=max_z).contains(&z)
    }

    /// Reef patches in warm seas: coral trees, claws and mushrooms 2 to 8 high, close in a
    /// patch's middle with sand lanes between, in one or two colours a patch. Every block of
    /// every head first, then what grows on them, so no plant takes a coral block's place.
    fn reefs(&mut self, cells: &[(i32, i32)], coral: f64) {
        let all: Vec<_> = cells
            .iter()
            .flat_map(|&(a, b)| self.heads(a, b, coral))
            .collect();
        // Where heads grow into one another, a block with no side left to the water would
        // die: it stays water.
        let taken: std::collections::HashSet<_> =
            all.iter().map(|&(x, y, z, _)| (x, y, z)).collect();
        let open = |x: i32, y: i32, z: i32| {
            !taken.contains(&(x, y, z)) && self.reef_bed(x, z).is_none_or(|(_, bed_y)| y > bed_y)
        };
        let heads: Vec<_> = all
            .iter()
            .copied()
            .filter(|&(x, y, z, _)| {
                self.inside_area(x, z)
                    && (open(x + 1, y, z)
                        || open(x - 1, y, z)
                        || open(x, y + 1, z)
                        || open(x, y - 1, z)
                        || open(x, y, z + 1)
                        || open(x, y, z - 1))
            })
            .collect();
        for &(x, y, z, [block, ..]) in &heads {
            self.put(block, x, y, z);
        }
        for &(x, y, z, [_, plant, fan]) in &heads {
            let roll = chance(x, z, 3200 + y.rem_euclid(64) as u32);
            if roll < 0.3 {
                self.put_wet(if roll < 0.15 { plant } else { fan }, None, x, y + 1, z);
            }
        }
        // Plants, fans and a few pickles on the sand between the heads.
        for &(a, b) in cells {
            for t in 0..24 {
                let x = a * CELL + (chance(a, b, 3300 + 2 * t) * f64::from(CELL)) as i32;
                let z = b * CELL + (chance(a, b, 3301 + 2 * t) * f64::from(CELL)) as i32;
                let Some((_, colours)) = self.patch(x, z, coral) else {
                    continue;
                };
                if !self.inside_area(x, z) {
                    continue;
                }
                let Some((_, bed_y)) = self.column(x, z) else {
                    continue;
                };
                let [_, plant, fan] = colours[(t % 2) as usize];
                match t % 6 {
                    0 => {
                        let n = 1 + (chance(x, z, 901) * 4.0) as u32;
                        self.put_wet(SEA_PICKLE, Some(n), x, bed_y + 1, z);
                    }
                    1..=3 => self.put_wet(plant, None, x, bed_y + 1, z),
                    _ => self.put_wet(fan, None, x, bed_y + 1, z),
                }
            }
        }
    }

    /// Lily pads: four clumps a cell.
    fn pads(&mut self, a: i32, b: i32, share: f64) {
        for t in 0..(40.0 * share).round() as u32 {
            let clump = t / 10;
            let spread = |k| (chance(a, b, k) * 8.0) as i32 - (chance(a, b, k + 1) * 8.0) as i32;
            let x = a * CELL + (chance(a, b, 2500 + clump) * 16.0) as i32 + spread(2600 + 4 * t);
            let z = b * CELL + (chance(a, b, 2510 + clump) * 16.0) as i32 + spread(2602 + 4 * t);
            if let Some((top, _)) = self.column(x, z) {
                self.editor
                    .set_block_absolute(LILY_PAD, x, top + 1, z, Some(&[AIR]), None);
            }
        }
    }
}

/// One coral head of `kind` (tree, claw or mushroom), `high` blocks over its bed: offsets from
/// the bed block, every block face to face with another down to (0, 1, 0), and none shut in.
fn coral_head(kind: u32, high: i32, turn: u32) -> Vec<(i32, i32, i32)> {
    const SIDES: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];
    let side = |i: u32| SIDES[((turn + i) % 4) as usize];
    let mut out: Vec<(i32, i32, i32)> = Vec::new();
    match kind {
        // A trunk with three arms that step out and rise.
        0 => {
            out.extend((1..high).map(|y| (0, y, 0)));
            for i in 0..3 {
                let (dx, dz) = side(i);
                let from = 1 + (high - 2) * (i as i32 + 1) / 4;
                out.extend([(dx, from, dz), (2 * dx, from, 2 * dz)]);
                out.extend(
                    (from + 1..=(from + 2 + i as i32 % 2).min(high)).map(|y| (2 * dx, y, 2 * dz)),
                );
            }
        }
        // Fingers curving out and up from a low base.
        1 => {
            out.push((0, 1, 0));
            for i in 0..4 {
                let (dx, dz) = side(i);
                let tip = high - i as i32 % 3;
                out.push((dx, 1, dz));
                out.extend((2..=tip.min(3)).map(|y| (dx, y, dz)));
                if tip > 3 {
                    out.push((2 * dx, 3, 2 * dz));
                    out.extend((4..=tip).map(|y| (2 * dx, y, 2 * dz)));
                }
            }
        }
        // A stalk under a cap that leans to one side.
        3 => {
            let (sx, sz) = side(0);
            out.extend((1..=high).map(|y| (0, y, 0)));
            for (dx, dz) in (-2i32..=2).flat_map(|dx| (-2i32..=2).map(move |dz| (dx, dz))) {
                let lean = dx * sx + dz * sz;
                if (1..=4).contains(&(dx * dx + dz * dz + lean)) {
                    out.push((dx, high, dz));
                    if lean < -1 && high > 2 {
                        out.push((dx, high - 1, dz));
                    }
                }
            }
        }
        // A stalk under a flat cap whose rim hangs one down.
        _ => {
            out.extend((1..=high).map(|y| (0, y, 0)));
            for dx in -2i32..=2 {
                for dz in -2i32..=2 {
                    let r = dx * dx + dz * dz;
                    if r > 0 && r <= 5 {
                        out.push((dx, high, dz));
                    }
                    if r == 4 {
                        out.push((dx, high - 1, dz));
                    }
                }
            }
        }
    }
    out.sort_by_key(|p| (p.1, p.0, p.2));
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::coral_head;

    #[test]
    fn every_coral_block_hangs_on_to_the_bed_and_touches_water() {
        const SIDES: [(i32, i32, i32); 6] = [
            (1, 0, 0),
            (-1, 0, 0),
            (0, 1, 0),
            (0, -1, 0),
            (0, 0, 1),
            (0, 0, -1),
        ];
        for (kind, high, turn) in
            (0..4).flat_map(|k| (2..=8).flat_map(move |h| (0..4).map(move |t| (k, h, t))))
        {
            let cells: std::collections::HashSet<_> =
                coral_head(kind, high, turn).into_iter().collect();
            let mut reached = vec![(0, 1, 0)];
            let mut seen: std::collections::HashSet<_> = reached.iter().copied().collect();
            while let Some((x, y, z)) = reached.pop() {
                for (i, j, k) in SIDES {
                    let next = (x + i, y + j, z + k);
                    if cells.contains(&next) && seen.insert(next) {
                        reached.push(next);
                    }
                }
            }
            assert_eq!(
                seen.len(),
                cells.len(),
                "kind {kind} high {high} turn {turn}"
            );
            for &(x, y, z) in &cells {
                assert!(y >= 1 && y <= high);
                // The bed is not water.
                let wet = SIDES
                    .iter()
                    .any(|&(i, j, k)| y + j > 0 && !cells.contains(&(x + i, y + j, z + k)));
                assert!(wet, "kind {kind} high {high}: ({x}, {y}, {z}) is shut in");
            }
        }
    }
}
