//! What the map elements cannot say about the Infinite City: cellars, and the rare wrong
//! things (`--anomalies`). Blocks only, placed after the city is built, each from the seed
//! and its own cell, so a region comes out the same whenever it is made.

use crate::block_definitions::*;
use crate::element_processing::connected_blocks::place_connected;
use crate::element_processing::subprocessor::buildings_loot::chest_loot;
use crate::infinite_city::{self as city, District, Kind, Rng};
use crate::infinite_city_air as air;
use crate::infinite_city_column::{Column, Mat};
use crate::infinite_city_glitch as glitch;
use crate::infinite_city_map as map;
use crate::world_editor::WorldEditor;
use fastnbt::Value;
use rayon::prelude::*;

pub use crate::infinite_city_plan::{odd_of, tunnel_x, twin_fronts, Anomalies, Odd};

/// The floor of the tunnels.
const TUNNEL_Y: i32 = -8;

pub(crate) struct Pen<'a, 'w> {
    ed: &'a mut WorldEditor<'w>,
}

impl Pen<'_, '_> {
    pub(crate) fn put(&mut self, block: Block, x: i64, y: i32, z: i64) {
        self.ed
            .set_block_absolute(block, x as i32, y, z as i32, None, Some(&[]));
    }

    pub(crate) fn put_with(
        &mut self,
        block: Block,
        props: &[(&str, &str)],
        x: i64,
        y: i32,
        z: i64,
    ) {
        let map = props
            .iter()
            .map(|&(k, v)| (k.to_string(), Value::String(v.to_string())))
            .collect();
        let with = BlockWithProperties::new(block, Some(Value::Compound(map)));
        self.ed
            .set_block_with_properties_absolute(with, x as i32, y, z as i32, None, Some(&[]));
    }

    pub(crate) fn fill(&mut self, block: Block, x: [i64; 2], y: [i32; 2], z: [i64; 2]) {
        for px in x[0]..=x[1] {
            for pz in z[0]..=z[1] {
                for py in y[0]..=y[1] {
                    self.put(block, px, py, pz);
                }
            }
        }
    }

    pub(crate) fn chest(&mut self, x: i64, y: i32, z: i64) {
        self.put(CHEST, x, y, z);
        self.ed.set_chest_with_items_absolute(
            x as i32,
            y,
            z as i32,
            chest_loot(x as i32, z as i32, y as u32),
        );
    }

    pub(crate) fn lantern(&mut self, x: i64, y: i32, z: i64, hanging: bool) {
        let hanging = if hanging { "true" } else { "false" };
        self.put_with(LANTERN, &[("hanging", hanging)], x, y, z);
    }

    /// The four walls of a box, with windows in the rows `windows` (2 high, 2 of 4 wide).
    fn walls(&mut self, wall: Block, x: [i64; 2], y: [i32; 2], z: [i64; 2], windows: &[i32]) {
        for py in y[0]..=y[1] {
            let glazed = windows.iter().any(|&w| py == w || py == w + 1);
            for px in x[0]..=x[1] {
                let glass = glazed && matches!((px - x[0]) % 4, 2 | 3) && px < x[1] - 1;
                let b = if glass { GLASS } else { wall };
                self.put(b, px, py, z[0]);
                self.put(b, px, py, z[1]);
            }
            for pz in z[0] + 1..z[1] {
                let glass = glazed && matches!((pz - z[0]) % 4, 2 | 3) && pz < z[1] - 1;
                let b = if glass { GLASS } else { wall };
                self.put(b, x[0], py, pz);
                self.put(b, x[1], py, pz);
            }
        }
    }
}

fn hanging_tower(p: &mut Pen, cx: i64, cz: i64) {
    // behind the well, seen from the south
    let cz = cz - 12;
    p.fill(
        SMOOTH_STONE,
        [cx - 13, cx + 13],
        [62, 64],
        [cz - 13, cz + 13],
    );
    let (x, z) = ([cx - 5, cx + 5], [cz - 5, cz + 5]);
    p.fill(AIR, x, [22, 61], z);
    let windows: Vec<i32> = (0..9).map(|n| 25 + n * 4).collect();
    p.walls(POLISHED_ANDESITE, x, [22, 61], z, &windows);
    for n in 0..10 {
        let y = 23 + n * 4;
        p.fill(
            SPRUCE_PLANKS,
            [x[0] + 1, x[1] - 1],
            [y, y],
            [z[0] + 1, z[1] - 1],
        );
        // the lamps stand where they would hang
        p.lantern(cx, y + 1, cz, false);
    }
    // the door, at the top, and the roof pointing at the ground
    p.fill(AIR, [cx, cx], [59, 60], [z[1], z[1]]);
    for k in 0..6 {
        p.fill(
            BRICK,
            [x[0] + k, x[1] - k],
            [21 - k as i32, 21 - k as i32],
            [z[0] + k, z[1] - k],
        );
    }
}

fn water_column(p: &mut Pen, cx: i64, cz: i64) {
    p.fill(WATER, [cx, cx], [1, 15], [cz, cz]);
}

fn bare_trees(p: &mut Pen, r: &mut Rng, cx: i64, cz: i64) {
    for (dx, dz) in [(-4, -4), (3, -3), (0, 1), (-3, 4), (5, 3)] {
        let (x, z) = (cx + dx + r.range(-1, 1), cz + dz);
        let h = r.range(5, 8) as i32;
        p.put(COARSE_DIRT, x, 0, z);
        p.fill(DARK_OAK_LOG, [x, x], [1, h], [z, z]);
        for _ in 0..3 {
            let y = r.range(3, i64::from(h)) as i32;
            let (bx, bz) = r.pick(&[(1, 0), (-1, 0), (0, 1), (0, -1)]);
            p.put(DARK_OAK_LOG, x + bx, y, z + bz);
            p.put(DARK_OAK_LOG, x + 2 * bx, y + 1, z + 2 * bz);
        }
    }
}

fn pyramid(p: &mut Pen, cx: i64, cz: i64) {
    p.fill(STONE_BRICKS, [cx - 6, cx + 6], [-3, 0], [cz - 6, cz + 6]);
    p.fill(WATER, [cx - 5, cx + 5], [-1, 0], [cz - 5, cz + 5]);
    p.fill(SAND, [cx - 5, cx + 5], [-2, -2], [cz - 5, cz + 5]);
    for k in 0..4 {
        let w = 3 - k;
        p.fill(
            SANDSTONE,
            [cx - w, cx + w],
            [k as i32 - 1, k as i32 - 1],
            [cz - w, cz + w],
        );
    }
}

fn sealed_room(p: &mut Pen, cx: i64, cz: i64) {
    let (x, z) = ([cx - 4, cx + 4], [cz - 4, cz + 4]);
    p.fill(AIR, x, [1, 5], z);
    p.walls(STONE_BRICKS, x, [1, 5], z, &[2]);
    p.fill(OAK_PLANKS, x, [0, 0], z);
    p.fill(STONE_BRICKS, x, [6, 6], z);
    p.put_with(
        RED_BED_NORTH_HEAD,
        &[("part", "head"), ("facing", "north")],
        cx - 2,
        1,
        cz - 3,
    );
    p.put_with(
        RED_BED_NORTH_FOOT,
        &[("part", "foot"), ("facing", "north")],
        cx - 2,
        1,
        cz - 2,
    );
    p.chest(cx + 2, 1, cz - 3);
    p.put(BOOKSHELF, cx + 3, 1, cz - 3);
    p.put(BOOKSHELF, cx + 3, 2, cz - 3);
    p.lantern(cx, 5, cz, true);
}

/// Windows for three floors outside, four floors inside, one lamp at the top window.
fn extra_floor(p: &mut Pen, cx: i64, cz: i64) {
    let (x, z) = ([cx - 5, cx + 5], [cz - 5, cz + 5]);
    p.fill(AIR, x, [1, 16], z);
    p.walls(BRICK, x, [1, 16], z, &[3, 8, 13]);
    p.fill(SPRUCE_PLANKS, x, [0, 0], z);
    for y in [4, 8, 12] {
        p.fill(
            SPRUCE_PLANKS,
            [x[0] + 1, x[1] - 1],
            [y, y],
            [z[0] + 1, z[1] - 1],
        );
    }
    p.fill(STONE_BRICKS, x, [17, 17], z);
    // the ladder through all four floors
    for y in 1..=13 {
        p.put_with(LADDER, &[("facing", "east")], x[0] + 1, y, cz);
    }
    p.put_with(
        DARK_OAK_DOOR_LOWER,
        &[("half", "lower"), ("facing", "north")],
        cx,
        1,
        z[1],
    );
    p.put_with(
        DARK_OAK_DOOR_UPPER,
        &[("half", "upper"), ("facing", "north")],
        cx,
        2,
        z[1],
    );
    // behind the window at +2,+3 from the west corner, top floor
    p.lantern(x[0] + 2, 13, z[1] - 1, false);
}

fn deep_stair(p: &mut Pen, cx: i64, cz: i64) {
    const RING: [(i64, i64); 8] = [
        (-1, -1),
        (0, -1),
        (1, -1),
        (1, 0),
        (1, 1),
        (0, 1),
        (-1, 1),
        (-1, 0),
    ];
    p.fill(STONE_BRICKS, [cx - 2, cx + 2], [-60, 0], [cz - 2, cz + 2]);
    // the floor of bedrock the stairs should end on
    p.fill(BEDROCK, [cx - 7, cx + 7], [-32, -31], [cz - 7, cz + 7]);
    p.fill(AIR, [cx - 1, cx + 1], [-59, 0], [cz - 1, cz + 1]);
    p.fill(STONE_BRICKS, [cx, cx], [-60, -1], [cz, cz]);
    for k in 0..59 {
        let (dx, dz) = RING[k as usize % 8];
        p.put(STONE_BRICKS, cx + dx, -1 - k, cz + dz);
        if k % 8 == 0 && k < 48 {
            p.put(SOUL_LANTERN, cx, -k, cz);
        }
    }
    // a parapet, open where the first step starts
    p.walls(COBBLESTONE, [cx - 2, cx + 2], [1, 1], [cz - 2, cz + 2], &[]);
    p.put(AIR, cx - 2, 1, cz - 1);
}

/// A narrow house front that closes a street, facing `east` or west. Always the same one.
fn front(p: &mut Pen, x: i64, z: i64, east: bool) {
    let back = if east { x - 2 } else { x + 2 };
    let span = [x.min(back), x.max(back)];
    p.fill(AIR, span, [1, 12], [z - 3, z + 3]);
    p.fill(BRICK, span, [1, 9], [z - 3, z + 3]);
    p.fill(SPRUCE_PLANKS, span, [10, 10], [z - 3, z + 3]);
    p.fill(SPRUCE_PLANKS, span, [11, 11], [z - 2, z + 2]);
    for dz in [-2, 2] {
        for y in [3, 6, 7] {
            p.put(GLASS, x, y, z + dz);
        }
    }
    p.put(GLASS, x, 6, z);
    p.put(GLASS, x, 7, z);
    let facing = if east { "west" } else { "east" };
    for (block, half, y) in [
        (DARK_OAK_DOOR_LOWER, "lower", 1),
        (DARK_OAK_DOOR_UPPER, "upper", 2),
    ] {
        p.put_with(block, &[("half", half), ("facing", facing)], x, y, z);
    }
    // the torch to the left of whoever stands before the door
    let (out, left) = if east { (x + 1, z + 1) } else { (x - 1, z - 1) };
    let toward = if east { "east" } else { "west" };
    p.put_with(WALL_TORCH, &[("facing", toward)], out, 2, left);
}

fn tunnel(p: &mut Pen, seed: u64, i: i64, x: i64, z0: i64, z1: i64) {
    p.fill(AIR, [x, x + 1], [TUNNEL_Y, TUNNEL_Y + 1], [z0, z1]);
    // A way down every so often, where the street runs over the tunnel.
    for k in z0.div_euclid(96) - 1..=z1.div_euclid(96) + 1 {
        let Some(top) = (k * 96..k * 96 + 96)
            .step_by(8)
            .find(|&z| (city::avenue_x(seed, i, z) - x).abs() <= 2)
        else {
            continue;
        };
        for step in 0..i64::from(-TUNNEL_Y) {
            let y = -(step as i32);
            p.fill(
                AIR,
                [x, x + 1],
                [y - 1, y + 2.min(1 - y)],
                [top + step, top + step],
            );
        }
    }
}

/// A cellar with coal in its walls, now and then iron, down a ladder from a ground floor.
fn cellar(p: &mut Pen, r: &mut Rng, x: i64, z: i64) {
    p.fill(COBBLESTONE, [x, x + 6], [-6, -1], [z, z + 6]);
    p.fill(AIR, [x + 1, x + 5], [-5, -2], [z + 1, z + 5]);
    for _ in 0..r.range(5, 12) {
        let (side, along) = (r.range(0, 3), r.range(1, 5));
        let (ox, oz) = match side {
            0 => (x, z + along),
            1 => (x + 6, z + along),
            2 => (x + along, z),
            _ => (x + along, z + 6),
        };
        p.put(COAL_ORE, ox, r.range(-5, -3) as i32, oz);
    }
    if r.one_in(9) {
        p.put(IRON_ORE, x, -4, z + r.range(1, 5));
    }
    if r.one_in(2) {
        p.chest(x + 5, -5, z + 5);
    }
    for y in -5..=0 {
        p.put(COBBLESTONE, x, y, z + 1);
        p.put_with(LADDER, &[("facing", "east")], x + 1, y, z + 1);
    }
}

/// An arcade along the north front of a block: the ground floor set back 2 behind pillars.
fn arcade(p: &mut Pen, x0: i64, x1: i64, z: i64) {
    p.fill(AIR, [x0, x1], [1, 3], [z, z + 1]);
    p.fill(STONE_BRICKS, [x0, x1], [1, 3], [z + 2, z + 2]);
    p.fill(STONE_BRICKS, [x0, x1], [4, 4], [z, z + 1]);
    for x in (x0..=x1).step_by(4).chain([x1]) {
        p.fill(STONE_BRICKS, [x, x], [1, 3], [z, z]);
    }
    for x in (x0 + 2..x1).step_by(12) {
        p.lantern(x, 3, z + 1, true);
    }
}

/// One quiet, left-behind thing for a yard.
fn yard_thing(p: &mut Pen, r: &mut Rng, yard: &city::Yard) {
    let [x0, z0, x1, z1] = yard.rect;
    let (w, h) = (x1 - x0, z1 - z0);
    let (x, z) = (r.range(x0 + 1, x1 - 1), r.range(z0 + 1, z1 - 1));
    // What fits anywhere, then what needs room.
    let what = if w >= 9 && h >= 9 {
        r.range(0, 7)
    } else {
        r.range(0, 3)
    };
    match what {
        // a single lamp on a post
        0 => {
            p.fill(OAK_FENCE, [x, x], [1, 2], [z, z]);
            p.lantern(x, 3, z, false);
        }
        // bins
        1 => {
            for k in 0..r.range(2, 3) {
                let b = r.pick(&[CAULDRON, COMPOSTER, BARREL]);
                p.put(b, x0 + 1 + k, 1, z0 + 1);
            }
        }
        // a lone tree
        2 => {
            p.put(COARSE_DIRT, x, 0, z);
            p.fill(OAK_LEAVES, [x - 1, x + 1], [3, 4], [z - 1, z + 1]);
            p.put(OAK_LEAVES, x, 5, z);
            p.fill(OAK_LOG, [x, x], [1, 4], [z, z]);
        }
        // coal chute: a hatch and what spilled beside it
        3 => {
            p.put_with(
                IRON_TRAPDOOR,
                &[("half", "bottom"), ("open", "false")],
                x0,
                1,
                z,
            );
            p.put(COAL_BLOCK, x0, 0, z + 1);
            p.put(COAL_ORE, x0 + 1, 0, z + 1);
        }
        // washing lines, nothing on them
        4 => {
            let end = (x0 + 1 + r.range(6, 9)).min(x1 - 1);
            for row in [z0 + 2, z0 + 5] {
                for post in [x0 + 1, end] {
                    p.fill(OAK_FENCE, [post, post], [1, 3], [row, row]);
                }
                for x in x0 + 2..end {
                    p.put_with(IRON_BARS, &[("east", "true"), ("west", "true")], x, 3, row);
                }
            }
        }
        // an empty playground: sandpit and a swing frame without a swing
        5 => {
            let (cx, cz) = ((x0 + x1) / 2, (z0 + z1) / 2);
            p.fill(SAND, [cx - 3, cx + 1], [0, 0], [cz + 1, cz + 3]);
            for post in [cx - 3, cx + 2] {
                p.fill(OAK_FENCE, [post, post], [1, 4], [cz - 2, cz - 2]);
            }
            p.fill(OAK_FENCE, [cx - 3, cx + 2], [4, 4], [cz - 2, cz - 2]);
        }
        // a row of garages, one standing open
        6 => {
            let n = ((w - 1) / 5).min(3);
            let open = r.range(0, n - 1);
            for k in 0..n {
                let gx = x0 + 1 + k * 5;
                p.fill(GRAY_CONCRETE, [gx, gx + 4], [1, 4], [z1 - 6, z1 - 1]);
                p.fill(AIR, [gx + 1, gx + 3], [1, 3], [z1 - 5, z1 - 2]);
                let door = if k == open { AIR } else { IRON_BLOCK };
                p.fill(door, [gx + 1, gx + 3], [1, 3], [z1 - 6, z1 - 6]);
            }
        }
        // a well
        _ => {
            let (cx, cz) = ((x0 + x1) / 2, (z0 + z1) / 2);
            p.fill(COBBLESTONE, [cx - 1, cx + 1], [-3, 1], [cz - 1, cz + 1]);
            p.fill(WATER, [cx, cx], [-2, 0], [cz, cz]);
            p.put(AIR, cx, 1, cz);
        }
    }
}

/// What weather and feet left on bare ground: paths, dead grass, parking lines without
/// cars, low walls, fences, bare trees. A square keeps to paths and grass.
fn wear(p: &mut Pen, r: &mut Rng, [x0, z0, x1, z1]: [i64; 4], square: bool) {
    let (w, h) = (x1 - x0, z1 - z0);
    if w < 6 || h < 6 {
        return;
    }
    for _ in 0..1 + w * h / 160 {
        let (x, z) = (r.range(x0 + 1, x1 - 1), r.range(z0 + 1, z1 - 1));
        match r.range(0, if square { 1 } else { 5 }) {
            // a trodden path to another spot, wandering a little
            0 => {
                let (bx, bz) = (r.range(x0 + 1, x1 - 1), r.range(z0 + 1, z1 - 1));
                let n = (bx - x).abs().max((bz - z).abs()).max(1);
                for k in 0..=n {
                    let (px, pz) = (x + (bx - x) * k / n, z + (bz - z) * k / n);
                    let block = r.pick(&[COARSE_DIRT, COARSE_DIRT, GRAVEL]);
                    p.put(block, px, 0, pz);
                    p.put(block, (px + 1).min(x1), 0, pz);
                }
            }
            // a patch of dead grass
            1 => {
                let rad = r.range(2, 5);
                for dx in -rad..=rad {
                    for dz in -rad..=rad {
                        let (px, pz) = (x + dx, z + dz);
                        if dx * dx + dz * dz > rad * rad || px < x0 || px > x1 || pz < z0 || pz > z1
                        {
                            continue;
                        }
                        p.put(COARSE_DIRT, px, 0, pz);
                        if r.one_in(7) {
                            p.put(DEAD_BUSH, px, 1, pz);
                        }
                    }
                }
            }
            // parking lines, no cars
            2 => {
                let z = z.min(z1 - 5).max(z0);
                for k in 0..r.range(3, 7) {
                    if x + 3 * k <= x1 {
                        p.fill(WHITE_CONCRETE, [x + 3 * k, x + 3 * k], [0, 0], [z, z + 4]);
                    }
                }
            }
            // a low wall
            3 => {
                let end = (x + r.range(3, 9)).min(x1);
                for px in x..=end {
                    let props = [("east", "low"), ("west", "low"), ("up", "true")];
                    p.put_with(STONE_BRICK_WALL, &props, px, 1, z);
                }
            }
            // a broken run of fence
            4 => {
                let end = (z + r.range(4, 10)).min(z1);
                for pz in z..=end {
                    if !r.one_in(5) {
                        let props = [("north", "true"), ("south", "true")];
                        p.put_with(OAK_FENCE, &props, x, 1, pz);
                    }
                }
            }
            // a bare tree
            _ => {
                p.put(COARSE_DIRT, x, 0, z);
                let top = r.range(4, 6) as i32;
                p.fill(OAK_LOG, [x, x], [1, top], [z, z]);
                p.put_with(OAK_LOG, &[("axis", "x")], x - 1, top - 1, z);
                p.put_with(OAK_LOG, &[("axis", "z")], x, top - 2, z + 1);
            }
        }
    }
}

/// The cellar, the arcade and the yard things of one block.
fn furnish(p: &mut Pen, seed: u64, level: Anomalies, b: &city::Block, r: &mut Rng) {
    let plan = city::plan(seed, b);
    // a cellar under the first house big enough to hide its hatch
    if let Some(lot) = plan.lots.first().filter(|_| r.one_in(2)) {
        let n = lot.outline.len() as i64;
        let cx = lot.outline.iter().map(|p| p.0).sum::<i64>() / n;
        let cz = lot.outline.iter().map(|p| p.1).sum::<i64>() / n;
        cellar(p, r, cx - 2, cz - 1);
    }
    if b.district == District::Perimeter
        && b.kind == Kind::Houses
        && b.x1 - b.x0 >= 24
        && !city::on_diagonal(
            seed,
            &[
                (b.x0, b.z0),
                (b.x1, b.z0),
                (b.x1, b.z0 + 6),
                (b.x0, b.z0 + 6),
            ],
        )
        && Rng::new(seed, 44, b.i, b.j).one_in(6)
    {
        arcade(p, b.x0 + 2, b.x1 - 2, b.z0 + 2);
    }
    if b.kind == Kind::Rooms {
        return;
    }
    let odd_here = odd_of(seed, level, b.i, b.j).map(|(_, x, z)| (x, z));
    if b.kind == Kind::Square {
        if odd_here.is_none() {
            for yard in &plan.yards {
                wear(p, r, yard.rect, true);
            }
        }
        return;
    }
    for yard in &plan.yards {
        let [x0, z0, x1, z1] = yard.rect;
        if odd_here.is_some_and(|(x, z)| x >= x0 && x <= x1 && z >= z0 && z <= z1) {
            continue;
        }
        if let Some([px0, pz0, px1, pz1]) = city::yard_pool(seed, yard) {
            p.fill(SMOOTH_QUARTZ, [px0, px1], [-3, 0], [pz0, pz1]);
            p.fill(WATER, [px0 + 1, px1 - 1], [-2, 0], [pz0 + 1, pz1 - 1]);
            p.fill(
                LIGHT_BLUE_CONCRETE,
                [px0 + 1, px1 - 1],
                [-3, -3],
                [pz0 + 1, pz1 - 1],
            );
            p.fill(AIR, [px0, px1], [1, 3], [pz0, pz1]);
            continue;
        }
        if !yard.garden {
            wear(p, r, yard.rect, false);
        }
        // Gardens are small and many: not every one holds something.
        if yard.garden && !r.one_in(3) {
            continue;
        }
        yard_thing(p, r, yard);
        // a large yard holds a second one
        if x1 - x0 >= 24 || z1 - z0 >= 24 {
            let half = if x1 - x0 >= z1 - z0 {
                [(x0 + x1) / 2, z0, x1, z1]
            } else {
                [x0, (z0 + z1) / 2, x1, z1]
            };
            yard_thing(
                p,
                r,
                &city::Yard {
                    rect: half,
                    garden: yard.garden,
                },
            );
        }
    }
}

/// The block of a column material, with its states.
fn material(m: Mat) -> (Block, &'static [(&'static str, &'static str)]) {
    const X: [(&str, &str); 3] = [("east", "low"), ("west", "low"), ("up", "true")];
    const Z: [(&str, &str); 3] = [("north", "low"), ("south", "low"), ("up", "true")];
    match m {
        Mat::Air => (AIR, &[]),
        Mat::Road => (GRAY_CONCRETE, &[]),
        Mat::RoadLine => (WHITE_CONCRETE, &[]),
        Mat::Stone => (STONE, &[]),
        Mat::StoneBrick => (STONE_BRICKS, &[]),
        Mat::Smooth => (SMOOTH_STONE, &[]),
        Mat::RailX => (STONE_BRICK_WALL, &X),
        Mat::RailZ => (STONE_BRICK_WALL, &Z),
        Mat::FenceX => (OAK_FENCE, &[("east", "true"), ("west", "true")]),
        Mat::FenceZ => (OAK_FENCE, &[("north", "true"), ("south", "true")]),
        Mat::Fence | Mat::Railing => (OAK_FENCE, &[]),
        Mat::Lantern => (LANTERN, &[("hanging", "false")]),
        Mat::HangingLantern => (LANTERN, &[("hanging", "true")]),
        Mat::Planks => (SPRUCE_PLANKS, &[]),
        Mat::Glass => (GLASS, &[]),
        Mat::Roof => (SMOOTH_STONE, &[]),
        Mat::RoofSlab => (SMOOTH_STONE_SLAB, &[("type", "bottom")]),
        Mat::Slab => (STONE_BRICK_SLAB, &[("type", "bottom")]),
        Mat::StairE => (
            STONE_BRICK_STAIRS,
            &[("facing", "east"), ("half", "bottom")],
        ),
        Mat::StairW => (
            STONE_BRICK_STAIRS,
            &[("facing", "west"), ("half", "bottom")],
        ),
        Mat::StairS => (
            STONE_BRICK_STAIRS,
            &[("facing", "south"), ("half", "bottom")],
        ),
        Mat::StairN => (
            STONE_BRICK_STAIRS,
            &[("facing", "north"), ("half", "bottom")],
        ),
        Mat::Skylight => (LIGHT_BLUE_STAINED_GLASS, &[]),
        Mat::Brick => (BRICK, &[]),
        Mat::Iron => (IRON_BLOCK, &[]),
        Mat::Water => (WATER, &[]),
        Mat::White => (WHITE_TERRACOTTA, &[]),
        Mat::OakPlanks => (OAK_PLANKS, &[]),
        Mat::Bedrock => (BEDROCK, &[]),
        Mat::Bookshelf => (BOOKSHELF, &[]),
        Mat::Barrel => (BARREL, &[]),
        Mat::Bed => (RED_TERRACOTTA, &[]),
        Mat::Carpet => (RED_CARPET, &[]),
        Mat::Pot => (POTTED_RED_TULIP, &[]),
        Mat::TopSlab => (SPRUCE_SLAB, &[("type", "top")]),
        Mat::StairTop => (OAK_STAIRS, &[("facing", "east"), ("half", "top")]),
        Mat::DoorLower => (
            DARK_OAK_DOOR_LOWER,
            &[("half", "lower"), ("facing", "south")],
        ),
        Mat::DoorUpper => (
            DARK_OAK_DOOR_UPPER,
            &[("half", "upper"), ("facing", "south")],
        ),
        Mat::DoorOpenLower => (
            DARK_OAK_DOOR_LOWER,
            &[("half", "lower"), ("facing", "south"), ("open", "true")],
        ),
        Mat::DoorOpenUpper => (
            DARK_OAK_DOOR_UPPER,
            &[("half", "upper"), ("facing", "south"), ("open", "true")],
        ),
        Mat::Grass => (GRASS_BLOCK, &[]),
        Mat::Dirt => (DIRT, &[]),
        Mat::DirtPath => (DIRT_PATH, &[]),
        Mat::Sand => (SAND, &[]),
        Mat::Gravel => (GRAVEL, &[]),
        Mat::OakLog => (OAK_LOG, &[]),
        Mat::BirchLog => (BIRCH_LOG, &[]),
        Mat::SpruceLog => (SPRUCE_LOG, &[]),
        Mat::DarkLog => (DARK_OAK_LOG, &[]),
        Mat::OakLeaves => (OAK_LEAVES, &[("persistent", "true")]),
        Mat::BirchLeaves => (BIRCH_LEAVES, &[("persistent", "true")]),
        Mat::SpruceLeaves => (SPRUCE_LEAVES, &[("persistent", "true")]),
        Mat::DarkLeaves => (DARK_OAK_LEAVES, &[("persistent", "true")]),
        Mat::Poppy => (RED_FLOWER, &[]),
        Mat::Daisy => (YELLOW_FLOWER, &[]),
        Mat::Farmland => (FARMLAND, &[("moisture", "7")]),
        Mat::Wheat => (WHEAT, &[("age", "7")]),
        Mat::Carrots => (CARROTS, &[("age", "7")]),
        Mat::TrackX => (RAIL_EAST_WEST, &[]),
        Mat::Prismarine => (PRISMARINE_BRICKS, &[]),
        Mat::Quartz => (SMOOTH_QUARTZ, &[]),
        Mat::Blue => (BLUE_CONCRETE, &[]),
        Mat::LightBlue => (LIGHT_BLUE_CONCRETE, &[]),
        Mat::Green => (GREEN_CONCRETE, &[]),
        Mat::Red => (RED_TERRACOTTA, &[]),
        Mat::SeaLantern => (SEA_LANTERN, &[]),
        Mat::Bench => (SPRUCE_STAIRS, &[("facing", "south"), ("half", "bottom")]),
        Mat::WhiteClay => (WHITE_TERRACOTTA, &[]),
        Mat::DarkStairE => (
            DEEPSLATE_TILE_STAIRS,
            &[("facing", "east"), ("half", "bottom")],
        ),
        Mat::DarkStairW => (
            DEEPSLATE_TILE_STAIRS,
            &[("facing", "west"), ("half", "bottom")],
        ),
        Mat::SpruceDoorLower => (SPRUCE_DOOR_LOWER, &[("half", "lower"), ("facing", "east")]),
        Mat::SpruceDoorUpper => (SPRUCE_DOOR_UPPER, &[("half", "upper"), ("facing", "east")]),
        Mat::Pane => (GRAY_STAINED_GLASS, &[]),
        Mat::Andesite => (POLISHED_ANDESITE, &[]),
        Mat::GrayGlass => (GRAY_STAINED_GLASS, &[]),
        Mat::LightGray => (LIGHT_GRAY_CONCRETE, &[]),
        Mat::Moss => (MOSS_BLOCK, &[]),
        Mat::SmoothSand => (SMOOTH_SANDSTONE, &[]),
        Mat::CutSand => (CUT_SANDSTONE, &[]),
        Mat::Clay => (TERRACOTTA, &[]),
        Mat::GrayClay => (GRAY_TERRACOTTA, &[]),
        Mat::OrangeClay => (ORANGE_TERRACOTTA, &[]),
        Mat::BlackGlass => (BLACK_STAINED_GLASS, &[]),
        Mat::DarkGray => (GRAY_CONCRETE, &[]),
        Mat::RedClay => (RED_TERRACOTTA, &[]),
        Mat::Granite => (POLISHED_GRANITE, &[]),
        Mat::BlueClay => (LIGHT_BLUE_TERRACOTTA, &[]),
        Mat::WhiteConcrete => (WHITE_CONCRETE, &[]),
        Mat::WalkStone => (STONE_BRICKS, &[]),
        Mat::WalkConcrete => (GRAY_CONCRETE, &[]),
        Mat::Ledge => (OAK_PLANKS, &[]),
        Mat::BarsX => (IRON_BARS, &[("east", "true"), ("west", "true")]),
        Mat::BarsZ => (IRON_BARS, &[("north", "true"), ("south", "true")]),
    }
}

/// Places the ops of a column at `x, z`.
fn column(p: &mut Pen, col: &Column, x: i64, z: i64) {
    for op in &col.ops {
        let (block, props) = material(op.mat);
        for y in op.y0..=op.y1 {
            if op.solid_only
                && p.ed
                    .get_block_absolute(x as i32, y, z as i32)
                    .is_none_or(|b| b == AIR)
            {
                continue;
            }
            let there =
                p.ed.get_block_absolute(x as i32, y, z as i32)
                    .filter(|b| *b != AIR);
            // a walkway's inner edge never changes a house wall, and no doorway takes its rail
            if (matches!(op.mat, Mat::Ledge | Mat::Railing) && there.is_some())
                || (op.solid_only && op.mat == Mat::Air && there == Some(OAK_FENCE))
            {
                continue;
            }
            if op.mat == Mat::Railing {
                place_connected(p.ed, block, x as i32, y, z as i32);
            } else if props.is_empty() {
                p.put(block, x, y, z);
            } else {
                p.put_with(block, props, x, y, z);
            }
        }
    }
}

/// Everything odd (and every cellar, arcade and yard thing) that reaches into `x0..=x1, z0..=z1`.
pub fn build(ed: &mut WorldEditor, seed: u64, level: Anomalies, [x0, z0, x1, z1]: [i64; 4]) {
    let mut p = Pen { ed };
    let (i0, i1) = (
        x0.div_euclid(city::AVENUE) - 2,
        x1.div_euclid(city::AVENUE) + 2,
    );
    let (j0, j1) = (
        z0.div_euclid(city::CROSS) - 2,
        z1.div_euclid(city::CROSS) + 2,
    );
    for i in i0..=i1 {
        if let Some(x) = tunnel_x(seed, level, i) {
            tunnel(&mut p, seed, i, x, z0, z1);
        }
        for j in j0..=j1 {
            let mut r = Rng::new(seed, 43, i, j);
            if let Some(b) = city::block(seed, i, j) {
                if glitch::district_of(seed, level, i, j).is_none()
                    && crate::infinite_city_family::site(seed, level, i, j).is_none()
                {
                    furnish(&mut p, seed, level, &b, &mut r);
                    crate::infinite_city_rooms::build(&mut p, seed, level, i, j);
                }
            }
            if let Some((what, cx, cz)) = odd_of(seed, level, i, j).filter(|&(_, x, z)| {
                glitch::district_of(seed, level, i, j).is_none()
                    && crate::infinite_city_family::site(seed, level, i, j).is_none()
                    && !city::open_land(seed, x, z)
            }) {
                match what {
                    Odd::HangingTower => {
                        hanging_tower(&mut p, cx, cz);
                        water_column(&mut p, cx, cz);
                    }
                    Odd::WaterColumn => water_column(&mut p, cx, cz),
                    Odd::BareTrees => bare_trees(&mut p, &mut r, cx, cz),
                    Odd::Pyramid => pyramid(&mut p, cx, cz),
                    Odd::SealedRoom => sealed_room(&mut p, cx, cz),
                    Odd::ExtraFloor => extra_floor(&mut p, cx, cz),
                    Odd::DeepStair => deep_stair(&mut p, cx, cz),
                }
            }
            if let Some((a, b, z)) =
                twin_fronts(seed, level, i, j).filter(|&(a, _, z)| !city::open_land(seed, a, z))
            {
                front(&mut p, a, z, true);
                front(&mut p, b, z, false);
            }
        }
    }
    // the roofs of the rooms, then what runs above the streets
    let mut col = Column::default();
    for i in i0..=i1 {
        for j in j0..=j1 {
            let Some(b) = city::block(seed, i, j).filter(|b| {
                b.kind == Kind::Rooms && glitch::district_of(seed, level, i, j).is_none()
            }) else {
                continue;
            };
            let Some(area) = map::rooms_area(seed, &b) else {
                continue;
            };
            for x in area[0].max(x0)..=area[2].min(x1) {
                for z in area[1].max(z0)..=area[3].min(z1) {
                    col.ops.clear();
                    air::rooftop(seed, area, x, z, &mut col);
                    column(&mut p, &col, x, z);
                }
            }
        }
    }
    let mut cut = Vec::new();
    // What stands in a column is worked out side by side, a few rows at a time; the world is
    // written in order.
    let xs: Vec<i64> = (x0..=x1).collect();
    for some in xs.chunks(32) {
        let rows: Vec<Vec<Column>> = some
            .par_iter()
            .map(|&x| {
                let column_at = |z| {
                    let mut col = Column::default();
                    map::above(seed, level, x, z, &mut col);
                    col
                };
                (z0..=z1).map(column_at).collect()
            })
            .collect();
        for (&x, row) in some.iter().zip(&rows) {
            for (z, col) in (z0..=z1).zip(row) {
                column(&mut p, col, x, z);
                // whatever was written may have gone through a door or a bed of a house
                cut.extend(
                    col.ops
                        .iter()
                        .filter(|o| o.y1 >= 1)
                        .map(|o| (x, z, o.y0, o.y1)),
                );
            }
        }
    }
    mend(&mut p, &cut, [x0, z0, x1, z1]);
}

/// Takes away what is left of a door or a bed whose other half was cut away or written over.
fn mend(p: &mut Pen, cut: &[(i64, i64, i32, i32)], [x0, z0, x1, z1]: [i64; 4]) {
    const SIDES: [(i64, i64); 5] = [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)];
    for &(cx, cz, low, high) in cut {
        for (dx, dz) in SIDES {
            let (x, z) = (cx + dx, cz + dz);
            // the other half of a bed must be in sight
            let edge = x <= x0 || x >= x1 || z <= z0 || z >= z1;
            if x < x0 || x > x1 || z < z0 || z > z1 {
                continue;
            }
            for y in low - 1..=high + 1 {
                let name = |p: &Pen, x: i64, y: i32, z: i64| {
                    p.ed.get_block_absolute(x as i32, y, z as i32)
                        .map(|b| b.name().to_string())
                };
                let Some(here) = name(p, x, y, z) else {
                    continue;
                };
                let same = |x, y, z| name(p, x, y, z).as_ref() == Some(&here);
                let orphan = here.ends_with("_door") && !same(x, y + 1, z) && !same(x, y - 1, z)
                    || !edge
                        && here.ends_with("_bed")
                        && !SIDES[1..].iter().any(|d| same(x + d.0, y, z + d.1));
                if orphan {
                    p.put(AIR, x, y, z);
                }
            }
        }
    }
}

/// One line for each wrong thing whose middle lies in `x0..=x1, z0..=z1`.
pub fn list(seed: u64, level: Anomalies, [x0, z0, x1, z1]: [i64; 4]) -> Vec<String> {
    let inside = |x: i64, z: i64| x >= x0 && x <= x1 && z >= z0 && z <= z1;
    let mut out = Vec::new();
    for i in x0.div_euclid(city::AVENUE) - 1..=x1.div_euclid(city::AVENUE) + 1 {
        for j in z0.div_euclid(city::CROSS) - 1..=z1.div_euclid(city::CROSS) + 1 {
            if let (Some(g), Some(b)) = (
                glitch::district_of(seed, level, i, j),
                city::block(seed, i, j),
            ) {
                let (x, z) = ((b.x0 + b.x1) / 2, (b.z0 + b.z1) / 2);
                if inside(x, z) {
                    out.push(format!("Glitch {g:?} x={x} z={z}"));
                }
            }
        }
    }
    for i in x0.div_euclid(city::AVENUE) - 1..=x1.div_euclid(city::AVENUE) + 1 {
        if let Some(x) = tunnel_x(seed, level, i).filter(|&x| x >= x0 && x <= x1) {
            out.push(format!("Tunnel x={x}..{} y={TUNNEL_Y} z={z0}..{z1}", x + 1));
        }
        for j in z0.div_euclid(city::CROSS) - 1..=z1.div_euclid(city::CROSS) + 1 {
            if let Some((what, x, z)) = odd_of(seed, level, i, j).filter(|&(_, x, z)| inside(x, z))
            {
                out.push(format!("{what:?} x={x} z={z}"));
            }
            if let Some((a, b, z)) =
                twin_fronts(seed, level, i, j).filter(|&(a, _, z)| inside(a, z))
            {
                out.push(format!("TwinFronts x={a} and x={b} z={z}"));
            }
        }
    }
    out
}
