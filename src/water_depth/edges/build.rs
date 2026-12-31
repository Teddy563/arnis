//! Lays the built edges once the water is dug: walls down to the bed, steps and slopes, the lower
//! walk of a high quay, railings with a gap at every ladder, bare beds and the gates of locks.

use super::{Cell, Edges, Kind, AROUND, RING};
use crate::block_definitions::*;
use crate::coordinate_system::cartesian::XZPoint;
use crate::element_processing::bridges::BridgeSurfaceMap;
use crate::element_processing::connected_blocks::place_connected;
use crate::element_processing::structure_kit::{facing_name, with_props};
use crate::ground::Ground;
use crate::ground_decoration::LOOSE_PLANTS;
use crate::water_depth::quays::NATURAL;
use crate::water_depth::BigWaterField;
use crate::world_editor::{min_y, WorldEditor};
use fnv::FnvHashMap;

/// The least length of a railing, in blocks.
const LEAST_RAIL: usize = 6;
/// Side of the world cells that get a way out of the water each, in blocks.
const EXIT: i32 = 24;
/// Width of the walk at the foot of a high quay, and the least height of one.
const WALK: u8 = 3;
const WALK_DROP: u8 = 3;
/// What a wall, a step or a gate may take the place of in the water.
const IN_WATER: &[Block] = &[
    WATER,
    AIR,
    SEAGRASS,
    TALL_SEAGRASS_BOTTOM,
    TALL_SEAGRASS_TOP,
    KELP,
    KELP_PLANT,
    LILY_PAD,
    BUBBLE_COLUMN,
    MAGMA_BLOCK,
];
/// How high the floor of a flood channel lies over the little water in it.
const FLOOR: i32 = 1;
/// Ground a bare bed takes the place of.
const BED: &[Block] = &[
    SAND,
    SANDSTONE,
    DIRT,
    GRAVEL,
    CLAY,
    MUD,
    TUFF,
    STONE,
    COARSE_DIRT,
    ANDESITE,
    DIORITE,
    GRANITE,
];

impl Edges {
    /// How high a wet column is built up, in blocks over the water; None leaves it water.
    fn step_top(&self, c: Cell) -> Option<i32> {
        let (kind, k, drop) = (Kind::of(c.kind), i32::from(c.step), i32::from(c.drop));
        if k == 0 || c.kind == 0 {
            return None;
        }
        if kind == Kind::Flood {
            return (!c.thread).then_some(FLOOR);
        }
        if c.slope && k <= drop {
            return Some(drop - k);
        }
        (kind == Kind::Quay && c.wide && c.drop >= WALK_DROP && c.step <= WALK).then_some(1)
    }

    /// The bank column of a world cell that has the way out of the water, and the side of the
    /// water: the one nearest its middle with water on one side only.
    fn exit(&self, a: i32, b: i32) -> Option<((i32, i32), (i32, i32))> {
        let middle = (a * EXIT + EXIT / 2, b * EXIT + EXIT / 2);
        #[allow(clippy::type_complexity)]
        let mut best: Option<(i32, (i32, i32), (i32, i32))> = None;
        for z in b * EXIT..(b + 1) * EXIT {
            for x in a * EXIT..(a + 1) * EXIT {
                if !self.is_bank(x, z) {
                    continue;
                }
                let mut sides = AROUND
                    .iter()
                    .filter(|(dx, dz)| self.at(x + dx, z + dz).step == 1);
                if let (Some(&side), None) = (sides.next(), sides.next()) {
                    let far = (x - middle.0).pow(2) + (z - middle.1).pow(2);
                    if best.is_none_or(|(f, ..)| far < f) {
                        best = Some((far, (x, z), side));
                    }
                }
            }
        }
        best.map(|(_, at, side)| (at, side))
    }
}

/// Builds the edges in `area`.
pub(in crate::water_depth) fn build(
    editor: &mut WorldEditor,
    ground: &Ground,
    origin: (i32, i32),
    field: &BigWaterField,
    edges: &Edges,
    decks: &BridgeSurfaceMap,
    (x0, x1, z0, z1): (i32, i32, i32, i32),
) {
    let surface = |x: i32, z: i32| ground.water_level(XZPoint::new(x - origin.0, z - origin.1));
    let bed_of = |x: i32, z: i32| surface(x, z) - field.depth_at(x, z) - 1;
    for z in z0..=z1 {
        for x in x0..=x1 {
            let c = edges.at(x, z);
            if c.kind == 0 {
                continue;
            }
            let kind = Kind::of(c.kind);
            let look = edges.look(x, z, kind);
            if c.step == 0 {
                let beside = AROUND.iter().map(|(dx, dz)| (x + dx, z + dz));
                let bed = beside
                    .filter(|&(x, z)| field.dist_at(x, z) > 0)
                    .map(|(x, z)| bed_of(x, z))
                    .min();
                if let Some(bed) = bed {
                    wall(editor, (x, z), bed, look.wall, look.cap, kind);
                    if kind == Kind::Channel {
                        gate(editor, edges, field, (x, z), bed, look.wall);
                    }
                }
                continue;
            }
            if field.dist_at(x, z) == 0 {
                continue;
            }
            let (water, bed) = (surface(x, z), bed_of(x, z));
            if kind.bare() || kind == Kind::Brook {
                let floor = if kind == Kind::Brook {
                    // Gravel, with a bank of cobble here and there.
                    match crate::water_depth::patched(f64::from(x), f64::from(z), 0.3, 0x6b1, 0.2) {
                        true => COBBLESTONE,
                        false => GRAVEL,
                    }
                } else {
                    look.wall
                };
                if editor.check_for_block_absolute(x, bed + 1, z, Some(&[WATER]), None) {
                    editor.set_block_absolute(floor, x, bed, z, Some(BED), None);
                }
            }
            if kind == Kind::Flood && !edges.gates.contains(&(x, z)) {
                // The notch falls over a sill, which holds the upper water.
                let falls = c.thread
                    && AROUND.iter().any(|(dx, dz)| {
                        edges.at(x + dx, z + dz).thread && surface(x + dx, z + dz) < water
                    });
                if falls {
                    for y in bed.max(min_y() + 1)..=water {
                        editor.set_block_absolute(mix().floor, x, y, z, Some(IN_WATER), None);
                    }
                }
                let far = f32::from(field.dist_at(x, z)) / 3.0;
                let far = edges.inside(x, z).unwrap_or(far);
                flood_floor(editor, c, far, (x, z), (water, bed));
                continue;
            }
            // Where the reach drops to the next, a sill up to the water holds the upper one. A drop
            // of a single block is left to a row of flowing water.
            // In a laid bed the step runs straight across, and the sill is a low weir.
            let least = if edges.inside(x, z).is_some() { 1 } else { 2 };
            let sill = || {
                let beside = AROUND.iter().map(|(dx, dz)| (x + dx, z + dz));
                beside
                    .into_iter()
                    .any(|(x, z)| field.dist_at(x, z) > 0 && surface(x, z) <= water - least)
            };
            let top = if edges.gates.contains(&(x, z)) {
                Some(i32::from(c.drop))
            } else {
                edges.step_top(c).or_else(|| sill().then_some(0))
            };
            if let Some(top) = top {
                let gate = edges.gates.contains(&(x, z));
                let block = match gate {
                    true if c.wide => GRAY_CONCRETE,
                    true => SPRUCE_PLANKS,
                    false => look.wall,
                };
                for y in bed.max(min_y() + 1)..=water + top {
                    editor.set_block_absolute(block, x, y, z, Some(IN_WATER), None);
                }
            } else if kind == Kind::Channel {
                super::deposits::lay(editor, edges, field, (x, z), bed, look.wall, decks);
            } else if edges.chambers.contains(&(x, z)) {
                // The chamber stands full: a block over the reach below, between its gates.
                if editor.check_for_block_absolute(x, water, z, Some(&[WATER]), None) {
                    editor.set_block_absolute(WATER, x, water + 1, z, Some(&[AIR]), None);
                }
            }
        }
    }
    // The mouths are of the stone of the walls beside them.
    let stone = |x: i32, z: i32| {
        (0..=6)
            .flat_map(|r| [(r, 0), (-r, 0), (0, r), (0, -r)])
            .map(|(dx, dz)| (x + dx, z + dz))
            .find(|&(x, z)| edges.at(x, z).kind != 0)
            .map_or(STONE_BRICKS, |(x, z)| {
                edges.look(x, z, Kind::of(edges.at(x, z).kind)).wall
            })
    };
    super::portals::build(editor, &edges.mouths, stone, (x0, x1, z0, z1));
    rails(editor, edges, decks, (x0, x1, z0, z1));
    for b in z0.div_euclid(EXIT)..=z1.div_euclid(EXIT) {
        for a in x0.div_euclid(EXIT)..=x1.div_euclid(EXIT) {
            if let Some((at, side)) = edges.exit(a, b) {
                ladder(
                    editor,
                    edges,
                    surface(at.0 + side.0, at.1 + side.1),
                    at,
                    side,
                    (x0, x1, z0, z1),
                );
            }
        }
    }
}

/// What a flood channel is built of: its floor with the joints between the slabs of concrete,
/// and its sides, whole and half blocks.
struct Mix {
    floor: Block,
    joint: Block,
    side: Block,
    half: Block,
}

/// Side of the slabs of concrete a floor is cast in, in blocks.
const CAST: i32 = 12;

fn mix() -> &'static Mix {
    static MIX: std::sync::OnceLock<Mix> = std::sync::OnceLock::new();
    MIX.get_or_init(|| match std::env::var("MW_FLOOD_MIX").as_deref() {
        // Two others to compare with.
        Ok("1") => Mix {
            floor: SMOOTH_STONE,
            joint: ANDESITE,
            side: LIGHT_GRAY_CONCRETE,
            half: LIGHT_GRAY_CONCRETE_SLAB,
        },
        Ok("2") => Mix {
            floor: LIGHT_GRAY_CONCRETE,
            joint: STONE,
            side: POLISHED_ANDESITE,
            half: POLISHED_ANDESITE_SLAB,
        },
        _ => Mix {
            floor: SMOOTH_STONE,
            joint: SMOOTH_STONE,
            side: SMOOTH_STONE,
            half: SMOOTH_STONE_SLAB,
        },
    })
}

/// A column of a flood channel: the flat floor, the side that falls to it one block in two, by
/// half blocks, or the notch with its water. `far` is the way from the foot of the bank.
fn flood_floor(
    editor: &mut WorldEditor,
    c: Cell,
    far: f32,
    (x, z): (i32, i32),
    (water, bed): (i32, i32),
) {
    if c.thread {
        return;
    }
    let mix = mix();
    let halves = if c.slope {
        2 * i32::from(c.drop) - far.max(0.0).round() as i32
    } else {
        0
    };
    let joint = x.rem_euclid(CAST) == 0 || z.rem_euclid(CAST) == 0;
    let (top, block) = match halves > 2 * FLOOR {
        true => (halves / 2, mix.side),
        false if joint => (FLOOR, mix.joint),
        false => (FLOOR, mix.floor),
    };
    for y in bed.max(min_y() + 1)..=water + top {
        editor.set_block_absolute(block, x, y, z, Some(IN_WATER), None);
    }
    if halves > 2 * FLOOR && halves % 2 == 1 {
        editor.set_block_absolute(mix.half, x, water + top + 1, z, Some(IN_WATER), None);
    }
}

/// Blocks from one pier of a dam's gates to the next.
const GATES: i32 = 6;

/// A column of the gates at the head of a channel, where its bank stands before the dam: a
/// steel gate, or the pier beside it, which stands out into the water.
fn gate(
    editor: &mut WorldEditor,
    edges: &Edges,
    field: &BigWaterField,
    (x, z): (i32, i32),
    bed: i32,
    stone: Block,
) {
    let Some(dam) = edges.laid.as_ref().and_then(|l| l.by_dam((x, z))) else {
        return;
    };
    let to_dam = (dam.0 - x, dam.1 - z);
    let Some(side) = AROUND
        .iter()
        .find(|(dx, dz)| field.dist_at(x + dx, z + dz) > 0 && dx * to_dam.0 + dz * to_dam.1 <= 0)
    else {
        return;
    };
    let top = editor.get_ground_level(x, z);
    let along = if side.0 != 0 { z } else { x };
    if along.rem_euclid(GATES) < 2 {
        let (px, pz) = (x + side.0, z + side.1);
        for y in bed..=top + 1 {
            editor.set_block_absolute(stone, px, y, pz, Some(IN_WATER), None);
        }
        editor.set_block_absolute(stone, x, top + 1, z, Some(IN_WATER), None);
    } else {
        for y in bed + 1..top {
            editor.set_block_absolute(GRAY_CONCRETE, x, y, z, Some(&[stone]), None);
        }
    }
}

/// The wall of a bank from the bed beside it up to its ground, with a rim where that was soil.
fn wall(
    editor: &mut WorldEditor,
    (x, z): (i32, i32),
    bed: i32,
    wall: Block,
    cap: Block,
    kind: Kind,
) {
    let top = editor.get_ground_level(x, z);
    if matches!(kind, Kind::Ditch | Kind::Lawn) {
        return;
    }
    // A brook's stones are one block high, with the soil of its bank over them.
    let rim = if kind == Kind::Brook {
        top.min(bed + 3)
    } else {
        top
    };
    for y in bed.max(min_y() + 1)..rim {
        editor.set_block_absolute(wall, x, y, z, Some(NATURAL), None);
    }
    if rim < top {
        editor.set_block_absolute(wall, x, rim, z, Some(NATURAL), None);
        return;
    }
    if !editor.check_for_block_absolute(x, top, z, Some(NATURAL), None) {
        return;
    }
    // Soil under a tree stays.
    let above = editor.get_block_absolute(x, top + 1, z);
    if above.is_some_and(|b| b != AIR && !LOOSE_PLANTS.contains(&b)) {
        return;
    }
    editor.set_block_absolute(cap, x, top, z, Some(NATURAL), None);
    for y in top + 1..=top + 2 {
        if editor.get_block_absolute(x, y, z).is_some() {
            editor.set_block_absolute(AIR, x, y, z, Some(LOOSE_PLANTS), None);
        }
    }
}

/// Whether the railing through a column is long enough to be one.
fn long_rail(at: (i32, i32), stands: impl Fn(i32, i32) -> bool) -> bool {
    let mut run = vec![at];
    let mut k = 0;
    while k < run.len() && run.len() < LEAST_RAIL {
        let (x, z) = run[k];
        for (dx, dz) in RING {
            let next = (x + dx, z + dz);
            if !run.contains(&next) && stands(next.0, next.1) {
                run.push(next);
            }
        }
        k += 1;
    }
    run.len() >= LEAST_RAIL
}

/// Railings along the edges that stand two blocks or more over the water, but where a bridge, a
/// pier or a boat meets them and where a ladder comes up.
fn rails(
    editor: &mut WorldEditor,
    edges: &Edges,
    decks: &BridgeSurfaceMap,
    (x0, x1, z0, z1): (i32, i32, i32, i32),
) {
    // Where a rail can stand, with what stands there already; then only the long pieces of it.
    let mut free_for: FnvHashMap<(i32, i32), (i32, u8)> = FnvHashMap::default();
    for z in z0..=z1 {
        for x in x0..=x1 {
            let c = edges.at(x, z);
            if !edges.is_rail(x, z) {
                continue;
            }
            let bridge = (-1..=1).any(|dz| (-1..=1).any(|dx| decks.keeps_clear(x + dx, z + dz)));
            let gap = |x: i32, z: i32| {
                let (a, b) = (x.div_euclid(EXIT), z.div_euclid(EXIT));
                decks.keeps_clear(x, z)
                    || edges.has_ladder(x, z)
                        && edges.exit(a, b).is_some_and(|(at, _)| at == (x, z))
            };
            if bridge || gap(x, z) {
                continue;
            }
            let top = editor.get_ground_level(x, z);
            let free = |x: i32, y: i32, z: i32| {
                editor
                    .get_block_absolute(x, y, z)
                    .is_none_or(|b| b == AIR || LOOSE_PLANTS.contains(&b))
            };
            let solid = !free(x, top, z);
            let open = AROUND.iter().all(|(dx, dz)| {
                let (x, z) = (x + dx, z + dz);
                edges.at(x, z).step == 0 || free(x, top, z) && free(x, top + 1, z)
            });
            // Never where a car or a gate would have to pass: only on a bank with the water beside.
            if solid && open && free(x, top + 1, z) && free(x, top + 2, z) {
                let kind = if c.kind != 0 {
                    c.kind
                } else {
                    edges.at(x + 1, z).kind.max(edges.at(x - 1, z).kind)
                };
                free_for.insert((x, z), (top, kind));
            }
        }
    }
    let inside = |x: i32, z: i32| x >= x0 && x <= x1 && z >= z0 && z <= z1;
    let stands =
        |x: i32, z: i32| free_for.contains_key(&(x, z)) || !inside(x, z) && edges.is_rail(x, z);
    for (&(x, z), &(top, kind)) in &free_for {
        if long_rail((x, z), stands) {
            let look = edges.look(x, z, Kind::of(kind));
            editor.set_block_absolute(AIR, x, top + 1, z, Some(LOOSE_PLANTS), None);
            place_connected(editor, look.rail, x, top + 1, z);
        }
    }
}

/// A ladder from the water up a straight wall, where the ground at its top is free.
fn ladder(
    editor: &mut WorldEditor,
    edges: &Edges,
    water: i32,
    (x, z): (i32, i32),
    (dx, dz): (i32, i32),
    (x0, x1, z0, z1): (i32, i32, i32, i32),
) {
    let bank = edges.at(x, z);
    if !edges.has_ladder(x, z) {
        return;
    }
    let rungs = |editor: &mut WorldEditor, k: i32, from: i32, to: i32| {
        let (lx, lz) = (x + dx * k, z + dz * k);
        if lx < x0 || lx > x1 || lz < z0 || lz > z1 {
            return;
        }
        for y in from..=to {
            let wet = editor.check_for_block_absolute(lx, y, lz, Some(&[WATER]), None);
            let rung = with_props(
                LADDER,
                &[
                    ("facing", facing_name((dx, dz))),
                    ("waterlogged", if wet { "true" } else { "false" }),
                ],
            );
            editor.set_block_with_properties_absolute(rung, lx, y, lz, Some(&[WATER, AIR]), None);
        }
    };
    let top = water + i32::from(bank.drop);
    let walk = edges.step_top(edges.at(x + dx, z + dz)).is_some();
    if walk {
        rungs(editor, 1, water + 2, top);
        rungs(editor, i32::from(WALK) + 1, water, water + 1);
    } else {
        rungs(editor, 1, water, top);
    }
}

impl Edges {
    /// Whether a way out of the water at this bank needs a ladder: a straight wall does.
    fn has_ladder(&self, x: i32, z: i32) -> bool {
        let bank = self.at(x, z);
        let low = matches!(Kind::of(bank.kind), Kind::Ditch | Kind::Brook | Kind::Lawn);
        !bank.slope && !low
    }

    /// Whether a railing belongs on this column: a high bank, or the corner of dry ground that
    /// joins two of its columns.
    fn is_rail(&self, x: i32, z: i32) -> bool {
        let high = |x: i32, z: i32| {
            let c = self.at(x, z);
            self.is_bank(x, z)
                && c.drop >= 2
                && c.walk
                && matches!(Kind::of(c.kind), Kind::Quay | Kind::Channel | Kind::Canal)
        };
        if self.at(x, z).step != 0 {
            return false;
        }
        high(x, z)
            || self.at(x, z).kind == 0
                && RING[4..].iter().any(|&(dx, dz)| {
                    self.at(x + dx, z + dz).step == 1 && high(x + dx, z) && high(x, z + dz)
                })
    }
}
