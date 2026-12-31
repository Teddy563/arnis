//! The decay style: the world some decades after people left, between the living world and
//! the ruins. Each building rolls one wear from its key, which every piece that sees it
//! shares: about half are only weathered, a third damaged, a tenth heavily damaged. None
//! falls down: every building keeps its footprint and stands to its height, less what broke
//! off. Damage comes in boxes on a world grid (holes in walls, roofs and floors, crumbled
//! wall tops, a section fallen off), so no hole runs along a wall or across a roof, and
//! what stands between two is never a thin strip. Lights go dark in place.
use super::*;
use crate::block_definitions::{LEAF_LITTER, REDSTONE_LAMP};

#[path = "decay2.rs"]
mod decay2;
pub(super) use decay2::V2 as Growth;

const SALT_WEAR: u32 = 0x5745_4152;
const SALT_WALL_HOLE: u32 = 0x5748_4F4C;
const SALT_ROOF_GAP: u32 = 0x5247_4150;
const SALT_CRUMBLE: u32 = 0x4352_4D42;
const SALT_WINDOW: u32 = 0x5749_4E44;
const SALT_GREEN: u32 = 0x4752_4E46;
const SALT_ROOF_GREEN: u32 = 0x5247_524E;
const SALT_HAIRLINE: u32 = 0x4841_4952;
const SALT_HAIRLINE2: u32 = 0x4841_4932;
const SALT_LITTER: u32 = 0x4C49_5454;
const SALT_SECTION: u32 = 0x5345_4354;
const SALT_SECTION_JAG: u32 = 0x534A_4147;
const SALT_FLOOR_HOLE: u32 = 0x464C_484F;
const SALT_INDOOR: u32 = 0x494E_4452;

/// With `ARNIS_DECAY2_PROFILE=1`, the time the decay spends in each part, summed over the run.
static PROFILE_NS: [std::sync::atomic::AtomicU64; 5] =
    [const { std::sync::atomic::AtomicU64::new(0) }; 5];
const PROFILE_NAMES: [&str; 5] = ["new", "building", "open", "float", "strips"];

fn profiling() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("ARNIS_DECAY2_PROFILE").is_some_and(|v| v == "1"))
}

/// Adds the time since its creation to slot `slot` when dropped; free when not profiling.
struct Timer(Option<(usize, std::time::Instant)>);

impl Timer {
    fn new(on: bool, slot: usize) -> Self {
        Self(on.then(|| (slot, std::time::Instant::now())))
    }
}

impl Drop for Timer {
    fn drop(&mut self) {
        if let Some((slot, t)) = self.0 {
            PROFILE_NS[slot].fetch_add(
                t.elapsed().as_nanos() as u64,
                std::sync::atomic::Ordering::Relaxed,
            );
        }
    }
}

/// Prints the profile line, if the run was profiling.
pub(crate) fn print_profile() {
    if profiling() {
        let ms = |i: usize| PROFILE_NS[i].load(std::sync::atomic::Ordering::Relaxed) / 1_000_000;
        let parts: Vec<String> = PROFILE_NAMES
            .iter()
            .enumerate()
            .map(|(i, n)| format!("{n}={}", ms(i)))
            .collect();
        println!("decay2 profile: {} (ms)", parts.join(" "));
    }
}

/// Over this many blocks the decay fades out toward land made clean.
const FADE: f64 = 48.0;
/// Out of 100 buildings: heavily damaged below the first, damaged below the second.
const HEAVY_PCT: u64 = 10;
const DAMAGED_PCT: u64 = 45;
/// The world grid a heavily damaged building loses sections on, the share of its cells that
/// lose one, and the most a section comes down from the top.
const SECTION_CELL: i32 = 16;
const SECTION_ODDS: u64 = 50;
const SECTION_DEPTH: i32 = 14;
/// One chunk with a clear stretch of road in this many has an abandoned car.
const CAR_ODDS: u64 = 14;

/// How worn a building is, the same all across it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Wear {
    /// Weathered, mossy, the odd broken window.
    Light,
    /// Broken windows, a few holes in walls, roof and floors, crumbled wall tops.
    Damaged,
    /// Still standing, but with a section broken off down to part of its height and its
    /// rubble beside it, more holes, floors fallen through in places, debris inside.
    Heavy,
}

/// The building's own roll: no position in it, so it is the same in every piece.
pub(super) fn wear_of(key: u64) -> Wear {
    match (key ^ u64::from(SALT_WEAR)).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 40 & 0xFFFF {
        v if v * 100 < HEAVY_PCT << 16 => Wear::Heavy,
        v if v * 100 < DAMAGED_PCT << 16 => Wear::Damaged,
        _ => Wear::Light,
    }
}

/// The wear where the decay is `strength` strong: near clean land it steps down, heavy
/// first, so the edge of the decay is a gradient of milder buildings.
fn wear_at(key: u64, strength: f64) -> Option<Wear> {
    match wear_of(key) {
        _ if strength <= 0.0 => None,
        Wear::Heavy if strength < 1.0 => Some(Wear::Damaged),
        Wear::Damaged if strength < 0.5 => Some(Wear::Light),
        w => Some(w),
    }
}

/// How strong the decay is at (x, z): 1, fading to 0 within `FADE` of clean land.
pub(super) fn strength(clean: &[[i32; 4]], x: i32, z: i32) -> f64 {
    clean
        .iter()
        .map(|&[x0, z0, x1, z1]| {
            let dx = f64::from((x0 - x).max(x - x1).max(0));
            let dz = f64::from((z0 - z).max(z - z1).max(0));
            (dx.hypot(dz) / FADE).min(1.0)
        })
        .fold(1.0, f64::min)
}

/// How green a neighbourhood has grown, about 0.55 to 1.45 over a few hundred blocks.
fn greenery(x: i32, z: i32) -> f64 {
    0.55 + 0.9 * patch_noise(x, z, 160, SALT_GREEN)
}

fn unit(h: u64) -> f64 {
    (h % 10_000) as f64 / 10_000.0
}

fn cell_hash(cx: i32, cy: i32, cz: i32, salt: u32) -> u64 {
    coord_hash(
        cx ^ cy.wrapping_mul(0x9E37) ^ salt as i32,
        cz ^ cy.wrapping_mul(0x85EB),
    )
}

/// Whether (x, y, z) falls in the one box a world grid cell of `cell` blocks may hold: in
/// `odds` percent of the cells, a box `lo..=hi` blocks on each side. A box keeps off its
/// cell's first row, so two never touch and no hole is longer than `hi`.
#[allow(clippy::too_many_arguments)]
fn in_box(
    x: i32,
    y: i32,
    z: i32,
    cell: (i32, i32),
    lo: i32,
    hi: i32,
    odds: u64,
    salt: u32,
) -> bool {
    let (c, cy) = cell;
    let h = cell_hash(x.div_euclid(c), y.div_euclid(cy), z.div_euclid(c), salt);
    if h % 100 >= odds {
        return false;
    }
    let side = lo + ((h >> 8) % (hi - lo + 1) as u64) as i32;
    let tall = lo + ((h >> 12) % (hi - lo + 1) as u64) as i32;
    let at = |v: i32, size: i32, shift: u32| {
        let o = 1 + ((h >> shift) % (c - size).max(1) as u64) as i32;
        (o..o + size).contains(&v.rem_euclid(c))
    };
    let oy = 1 + ((h >> 28) % (cy - tall).max(1) as u64) as i32;
    at(x, side, 16) && at(z, side, 22) && (cy == 1 || (oy..oy + tall).contains(&y.rem_euclid(cy)))
}

/// A hole through a wall, up to 3 by 3, in `odds` percent of the cells.
fn wall_hole(x: i32, y: i32, z: i32, odds: u64) -> bool {
    in_box(x, y, z, (5, 4), 2, 3, odds, SALT_WALL_HOLE)
}

/// A hole through a floor, up to 4 by 4, each floor its own.
fn floor_hole(x: i32, y: i32, z: i32, odds: u64) -> bool {
    in_box(x, y, z, (6, 1), 2, 4, odds, SALT_FLOOR_HOLE)
}

/// Where a heavily damaged building has lost a section: in half the cells of a 16-block
/// world grid, a box 4 to 7 blocks across. A box keeps 3 blocks off its cell's edges, so
/// what stands between two sections is at least 6 blocks wide. Gives the cell's hash.
fn fallen_section(x: i32, z: i32) -> Option<u64> {
    let c = SECTION_CELL;
    let h = cell_hash(x.div_euclid(c), 0, z.div_euclid(c), SALT_SECTION);
    if h % 100 >= SECTION_ODDS {
        return None;
    }
    let inside = |v: i32, shift: u32| {
        let size = 4 + ((h >> shift) % 4) as i32;
        let o = 3 + ((h >> (shift + 4)) % (c - 5 - size) as u64) as i32;
        (o..o + size).contains(&v.rem_euclid(c))
    };
    (inside(x, 8) && inside(z, 20)).then_some(h)
}

/// The section a building column comes down with: its own, or one up to 2 blocks off when
/// too little of the building stands around it outside a section, so that a sliver between
/// a section and the building's edge goes with it rather than stand as a thin strip.
fn section_near(
    footprints: &CoordinateBitmap,
    x: i32,
    z: i32,
    v2: Option<&decay2::V2>,
) -> Option<u64> {
    // v2 is the lean apocalypse: no building loses a section.
    if v2.is_some() {
        return None;
    }
    let fallen = fallen_section;
    if let Some(h) = fallen(x, z) {
        return Some(h);
    }
    let around = || (-2..=2).flat_map(move |dx| (-2..=2).map(move |dz| (x + dx, z + dz)));
    let h = around().find_map(|(x, z)| fallen(x, z))?;
    let standing = around()
        .filter(|&(x, z)| footprints.contains(x, z) && fallen(x, z).is_none())
        .count();
    (standing < 10).then_some(h)
}

/// How high a column stands where its section broke off: 40 to 70 % of the height to the
/// eaves, ragged by a block or so, never more than `SECTION_DEPTH` down and never under 3.
fn section_top(col: Column, ground_y: i32, top: i32, plan: RuinPlan, h: u64) -> i32 {
    let height = top - ground_y;
    let eave = (plan.eave - ground_y).clamp(1, height);
    let keep = 0.4 + 0.3 * unit(h >> 32);
    let jag = ((patch_noise(col.x, col.z, 3, SALT_SECTION_JAG) - 0.5) * 3.0).round() as i32;
    let inside = i32::from(!plan.wall);
    let stand = (f64::from(eave) * keep).round() as i32 + jag - inside;
    ground_y + stand.max(height - SECTION_DEPTH).max(3).min(height)
}

/// A gap in a roof, up to 4 by 4.
fn roof_gap(x: i32, z: i32) -> bool {
    in_box(x, 0, z, (7, 1), 2, 4, 30, SALT_ROOF_GAP)
}

/// A stretch of wall top crumbled, up to 3 long.
fn crumbled(x: i32, z: i32) -> bool {
    in_box(x, 0, z, (6, 1), 1, 3, 35, SALT_CRUMBLE)
}

/// One roll per window: two by two by two blocks break together.
fn window_roll(x: i32, y: i32, z: i32) -> f64 {
    unit(cell_hash(x >> 1, y >> 1, z >> 1, SALT_WINDOW) >> 8)
}

/// Lights that are whole blocks, which go dark as an unlit lamp rather than leave a hole.
pub(super) fn is_cube_light(block: Block) -> bool {
    block.try_name().is_some_and(|n| {
        matches!(
            n,
            "glowstone" | "sea_lantern" | "shroomlight" | "redstone_lamp" | "jack_o_lantern"
        ) || n.ends_with("froglight")
    })
}

/// Fallen leaves, one to four segments, turned any way.
fn leaf_litter(h: u64) -> BlockWithProperties {
    static STATES: OnceLock<Vec<Arc<Value>>> = OnceLock::new();
    let states = STATES.get_or_init(|| {
        (1..=4)
            .flat_map(|n| {
                ["north", "east", "south", "west"].map(move |f| {
                    intern_props(Value::Compound(
                        [
                            ("segment_amount".to_string(), Value::String(n.to_string())),
                            ("facing".to_string(), Value::String(f.to_string())),
                        ]
                        .into_iter()
                        .collect(),
                    ))
                })
            })
            .collect()
    });
    BlockWithProperties::from_arc(LEAF_LITTER, Some(Arc::clone(&states[(h % 16) as usize])))
}

fn set_litter(chunk: &mut ChunkToModify, col: Column, y: i32, h: u64) {
    chunk.set_block_with_properties(col.lx, y, col.lz, leaf_litter(h));
}

/// Decays one chunk: buildings by their wear, then streets, vines and the odd car.
pub(super) fn decay_chunk(
    chunk: &mut ChunkToModify,
    base: (i32, i32),
    columns: &[(Column, i32)],
    terrain: &Terrain,
    style: &WorldStyle,
    tops: Option<&RegionTops>,
) {
    let footprints = style.footprints;
    let plans = footprints
        .zip(tops)
        .map(|(f, tops)| plan_ruins(columns, f, tops, style.ids));
    let in_building = |col: &Column| footprints.is_some_and(|f| f.contains(col.x, col.z));
    let mut fires = Vec::new();
    let mut removed = Vec::new();
    let prof = profiling();
    let v2 = style.decay2.then(|| {
        let _t = Timer::new(prof, 0);
        decay2::V2::new(base, style, terrain)
    });
    let before = frame_tops(chunk, columns);
    for &(col, ground_y) in columns {
        let s = strength(style.clean, col.x, col.z);
        if s <= 0.0 {
            continue;
        }
        let plan = plans
            .as_ref()
            .and_then(|p| p[usize::from(col.lz)][usize::from(col.lx)]);
        match plan {
            Some(plan) => {
                let f = footprints.expect("a plan comes with footprints");
                let note = v2.as_ref().map(|_| &mut removed);
                let _t = Timer::new(prof, 1);
                decay_building(
                    chunk,
                    col,
                    ground_y,
                    plan,
                    f,
                    s,
                    &mut fires,
                    v2.as_ref(),
                    note,
                );
            }
            None => {
                let _t = Timer::new(prof, 2);
                decay_open_ground(
                    chunk,
                    col,
                    ground_y,
                    terrain,
                    style,
                    s,
                    &mut fires,
                    v2.as_ref(),
                );
            }
        }
    }
    if let (Some(f), Some(plans)) = (footprints, &plans) {
        for &(col, ground_y) in columns {
            // A mapped exterior wall (decay2 outlines) has a plan and is not open ground.
            if !in_building(&col) && plans[usize::from(col.lz)][usize::from(col.lx)].is_none() {
                drop_overhangs(chunk, col, ground_y, plans);
                grow_vines(chunk, col, ground_y, f, plans, style.clean);
            }
        }
        if strength(style.clean, base.0 + 8, base.1 + 8) >= 1.0 {
            wreck_a_car(chunk, base, columns, terrain, f, CAR_ODDS);
        }
    }
    if v2.is_some() {
        let _t = Timer::new(prof, 3);
        decay2::clear_floating(chunk, columns, &removed);
    }
    {
        let _t = Timer::new(prof, 4);
        fell_strips(chunk, columns, &before);
    }
    // No fires burn in the decay: their spots are rubble like the rest of the pile.
    for FireSpot { col, y, h } in fires {
        if col.get(chunk, y).is_none() {
            col.set(chunk, y, rubble(h));
        }
    }
}

/// The top of what is built in each column, indexed by z then x: plants, leaves, carpets,
/// vines and other thin things do not count.
fn frame_tops(chunk: &ChunkToModify, columns: &[(Column, i32)]) -> [[Option<i32>; 16]; 16] {
    let mut tops = [[None; 16]; 16];
    for &(col, _) in columns {
        tops[usize::from(col.lz)][usize::from(col.lx)] = frame_top(chunk, col);
    }
    tops
}

fn frame_top(chunk: &ChunkToModify, col: Column) -> Option<i32> {
    let (top, _) = col.top(chunk)?;
    let bottom = sections_down(chunk)
        .last()
        .map_or(0, |&sy| i32::from(sy) * 16);
    (bottom..=top).rev().find(|&y| {
        col.get(chunk, y).is_some_and(|b| {
            matches!(
                kind(b),
                Kind::Solid | Kind::Shaped | Kind::Glass | Kind::Light
            )
        })
    })
}

/// A column the decay left standing alone, one or two blocks wide each way and 6 or more
/// above what came down beside it, comes down too: no building ends in a thin strip. Only
/// this chunk's columns are read, so every piece that holds the chunk does the same.
fn fell_strips(
    chunk: &mut ChunkToModify,
    columns: &[(Column, i32)],
    before: &[[Option<i32>; 16]; 16],
) {
    let mut now = frame_tops(chunk, columns);
    let at = |tops: &[[Option<i32>; 16]; 16], lx: i32, lz: i32| {
        ((0..16).contains(&lx) && (0..16).contains(&lz)).then(|| tops[lz as usize][lx as usize])
    };
    for &(col, _) in columns {
        let (lx, lz) = (i32::from(col.lx), i32::from(col.lz));
        let Some(t) = now[col.lz as usize][col.lx as usize] else {
            continue;
        };
        if before[col.lz as usize][col.lx as usize] != Some(t) {
            continue;
        }
        let lowered = (-1..=1).any(|dz| {
            (-1..=1).any(|dx| {
                at(before, lx + dx, lz + dz)
                    .flatten()
                    .zip(at(&now, lx + dx, lz + dz).flatten())
                    .is_some_and(|(b, n)| b - n >= 3)
                    || at(before, lx + dx, lz + dz).flatten().is_some()
                        && at(&now, lx + dx, lz + dz) == Some(None)
            })
        });
        if !lowered {
            continue;
        }
        // Outside the chunk counts as neither low nor high, so an edge column stays.
        let low = |dx: i32, dz: i32| {
            at(&now, lx + dx, lz + dz).is_some_and(|n| n.is_none_or(|n| n <= t - 6))
        };
        let high = |dx: i32, dz: i32| {
            at(&now, lx + dx, lz + dz).is_some_and(|n| n.is_some_and(|n| n >= t - 3))
        };
        let narrow = |(dx, dz): (i32, i32)| {
            (low(-dx, -dz) && low(dx, dz))
                || (low(-dx, -dz) && high(dx, dz) && low(2 * dx, 2 * dz))
                || (high(-dx, -dz) && low(-2 * dx, -2 * dz) && low(dx, dz))
        };
        if !(narrow((1, 0)) && narrow((0, 1))) {
            continue;
        }
        let to = [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .into_iter()
            .filter_map(|(dx, dz)| at(&now, lx + dx, lz + dz).flatten())
            .filter(|&n| n <= t - 6)
            .max()
            .unwrap_or(t - 6);
        for y in to + 1..=t {
            col.set(chunk, y, AIR);
        }
        now[col.lz as usize][col.lx as usize] = frame_top(chunk, col);
    }
}

/// One building column by its building's wear. It never stands taller than it did, and
/// never lower than a section broken off leaves it.
#[allow(clippy::too_many_arguments)]
fn decay_building(
    chunk: &mut ChunkToModify,
    col: Column,
    ground_y: i32,
    plan: RuinPlan,
    footprints: &CoordinateBitmap,
    strength: f64,
    fires: &mut Vec<FireSpot>,
    v2: Option<&decay2::V2>,
    mut removed: Option<&mut Vec<(u8, u8, i32)>>,
) {
    let Some(wear) = wear_at(plan.key, strength) else {
        return;
    };
    let Some((top, _)) = col.top(chunk) else {
        return;
    };
    if top - ground_y < 2 {
        return;
    }
    let damaged = wear != Wear::Light;
    let section = if wear == Wear::Heavy {
        section_near(footprints, col.x, col.z, v2)
    } else {
        None
    };
    // Gaps in the roof and crumbled wall tops, a block or two deep.
    // v2 leaves the chunk's edge columns alone: what a hole there frees may hang across it.
    let edge = matches!(col.lx, 0 | 15) || matches!(col.lz, 0 | 15);
    let area = v2.map(|_| decay2::area(col.x, col.z));
    let hole_area = area.filter(|_| !edge);
    let gap = section.is_none()
        && if damaged {
            if plan.wall {
                crumbled(col.x, col.z)
            } else if v2.is_some() {
                decay2::roof_gap(col.x, col.z)
            } else {
                roof_gap(col.x, col.z)
            }
        } else {
            // v2: a small hole in a lightly worn roof too.
            hole_area.is_some_and(|a| {
                !plan.wall && decay2::small_gap(col.x, col.z, decay2::odds(12.0, a, strength))
            })
        };
    let cut = match section {
        Some(h) => section_top(col, ground_y, top, plan, h),
        None if gap => (top - 1 - (col.hash(top) % 2) as i32).max(ground_y + 2),
        None => top,
    };
    let material = section.and_then(|_| {
        (cut + 1..=top).find_map(|y| col.get(chunk, y).filter(|&b| kind(b) == Kind::Solid))
    });
    for y in cut + 1..=top {
        col.set(chunk, y, AIR);
    }
    // v2 clears what a hole leaves floating: it is told where the blocks were taken out.
    let mut note = |y: i32| {
        if let Some(r) = removed.as_deref_mut() {
            r.push((col.lx, col.lz, y));
        }
    };
    if cut < top {
        note(cut + 1);
    }
    // v2: a fallen piece of wall lying in the street leaves a hole behind it.
    if let Some(len) = v2
        .filter(|_| plan.wall && hole_area.is_some())
        .and_then(|v| v.slab_hole(col.x, col.z))
        .filter(|&len| top >= ground_y + len + 4)
    {
        for y in ground_y + 2..=(ground_y + 1 + len).min(cut) {
            if col.get(chunk, y).is_some_and(decay2::plain) {
                col.set(chunk, y, AIR);
                note(y);
            }
        }
    }
    let (glass_share, weather_share, moss_reach, holes, floors, indoor) = match wear {
        Wear::Light => (0.03, 0.35, 3, 0, 0, 0.01),
        Wear::Damaged => (0.22, 0.8, 6, 15, 10, 0.05),
        Wear::Heavy => (0.4, 0.9, 8, 25, 28, 0.12),
    };
    let small_odds = hole_area.map(|a| decay2::odds(if damaged { 10.0 } else { 7.0 }, a, strength));
    let (glass_share, weather_share) = (glass_share * strength, weather_share * strength);
    for y in ground_y + 1..=cut {
        let Some(block) = col.get(chunk, y) else {
            continue;
        };
        let (k, h) = (kind(block), col.hash(y));
        match k {
            // v2: small holes break windows and panes as well as walls.
            Kind::Solid | Kind::Shaped | Kind::Glass | Kind::Thin
                if small_odds.is_some_and(|odds| {
                    plan.wall
                        && y > ground_y + 1
                        && y < cut - 1
                        && decay2::small_hole(col.x, y, col.z, odds)
                        && decay2::plain(block)
                }) =>
            {
                col.set(chunk, y, AIR);
                note(y);
            }
            Kind::Light => {
                if is_cube_light(block) {
                    col.set(chunk, y, REDSTONE_LAMP);
                }
            }
            Kind::Glass => {
                let roll = window_roll(col.x, y, col.z);
                if roll < glass_share * 0.1 {
                    col.set(chunk, y, COBWEB);
                } else if roll < glass_share {
                    col.set(chunk, y, AIR);
                    note(y);
                }
            }
            _ if damaged
                && plan.wall
                && y > ground_y + 1
                && y < cut - 1
                && wall_hole(col.x, y, col.z, holes) =>
            {
                col.set(chunk, y, AIR);
                note(y);
            }
            // A floor fallen through in places: what stood on it lies on the floor below.
            Kind::Solid | Kind::Shaped
                if damaged
                    && !plan.wall
                    && y > ground_y + 1
                    && y < cut - 1
                    && col.get(chunk, y - 1).is_none()
                    && floor_hole(col.x, y, col.z, floors) =>
            {
                col.set(chunk, y, AIR);
                note(y);
                if col
                    .get(chunk, y + 1)
                    .is_some_and(|b| kind(b) != Kind::Solid)
                {
                    col.set(chunk, y + 1, AIR);
                    note(y + 1);
                }
                if let Some(below) = (ground_y..y).rev().find(|&b| col.get(chunk, b).is_some()) {
                    match h % 4 {
                        0 | 1 => col.set(chunk, below + 1, rubble(h >> 4)),
                        2 => set_litter(chunk, col, below + 1, h >> 8),
                        _ => {}
                    }
                }
            }
            Kind::Solid if moss_climbs(col, y, y - ground_y, moss_reach, strength) => {
                col.set(chunk, y, MOSS_BLOCK);
            }
            _ => {
                if unit(h >> 40) < weather_share {
                    if let Some(variant) = weathered(block, h) {
                        col.swap(chunk, y, variant);
                    }
                }
            }
        }
    }
    if !plan.wall {
        litter_indoors(chunk, col, ground_y, cut, indoor * strength);
    }
    let h = col.hash(cut + 7);
    if section.is_some() {
        break_off(chunk, col, plan.wall, top, material, h, fires);
        return;
    }
    if gap && !plan.wall {
        // Rain comes in through the gap: moss and grass on what it falls on.
        if let Some((surface, _)) = col.top(chunk) {
            if (h >> 4) % 10 < 6 {
                overgrow(chunk, col, surface, h);
            }
        }
        return;
    }
    // v2: patches grow on flat roofs.
    let roof_t = v2
        .filter(|_| !plan.wall && plan.top - plan.eave <= 1)
        .zip(area)
        .map(|(v, a)| 0.6 * v.growth_t(a, col.x, col.z, strength));
    cover_roof(chunk, col, ground_y, damaged, strength, h, roof_t);
}

/// Leaves blown in, moss and the odd lump of plaster on the floors under the roof.
fn litter_indoors(chunk: &mut ChunkToModify, col: Column, ground_y: i32, cut: i32, share: f64) {
    if share <= 0.0 {
        return;
    }
    for y in ground_y + 1..cut {
        if col.get(chunk, y).is_some()
            || !col
                .get(chunk, y - 1)
                .is_some_and(|b| kind(b) == Kind::Solid)
        {
            continue;
        }
        let h = col.hash(y) ^ u64::from(SALT_INDOOR);
        if unit(h >> 16) >= share {
            continue;
        }
        match h % 8 {
            0..=4 => set_litter(chunk, col, y, h >> 8),
            5 | 6 => col.set(chunk, y, MOSS_CARPET),
            _ => col.set(chunk, y, COBBLESTONE_SLAB),
        }
    }
}

/// The broken top where a section came off: a little rubble and moss on a wall, a low heap
/// of what fell on the floor inside, and things growing on it in the open.
fn break_off(
    chunk: &mut ChunkToModify,
    col: Column,
    wall: bool,
    old_top: i32,
    material: Option<Block>,
    h: u64,
    fires: &mut Vec<FireSpot>,
) {
    let Some((surface, block)) = col.top(chunk) else {
        return;
    };
    if surface + 2 >= old_top {
        return;
    }
    if wall {
        if kind(block) == Kind::Solid {
            match h % 6 {
                0 => col.set(chunk, surface + 1, rubble(h >> 8)),
                1..=3 => col.set(chunk, surface + 1, MOSS_CARPET),
                _ => {}
            }
        }
        return;
    }
    let pile = 1 + i32::from((h >> 12).is_multiple_of(3));
    pile_up(chunk, col, surface + 1, pile, material, h >> 4, fires);
    if let Some((surface, _)) = col.top(chunk) {
        if (h >> 20) % 10 < 7 {
            overgrow(chunk, col, surface, h >> 24);
        }
    }
}

/// Moss up from the ground, a few blocks, thinning with height.
fn moss_climbs(col: Column, y: i32, above_ground: i32, reach: i32, strength: f64) -> bool {
    if above_ground > reach {
        return false;
    }
    let fade = 1.0 - f64::from(above_ground - 1) / f64::from(reach);
    patch_noise(col.x + y, col.z - y, 5, SALT_MOSS) < 0.18 * fade * strength
}

/// Moss, fallen leaves and the odd bush on a roof, in patches.
fn cover_roof(
    chunk: &mut ChunkToModify,
    col: Column,
    ground_y: i32,
    damaged: bool,
    strength: f64,
    h: u64,
    patch_t: Option<f64>,
) {
    let Some((top, block)) = col.top(chunk) else {
        return;
    };
    if top <= ground_y + 2 || top >= world_max_y() {
        return;
    }
    if let Some(t) = patch_t {
        if kind(block) == Kind::Solid && decay2::patch(chunk, col, top, t, false) {
            return;
        }
    }
    let share = (if damaged { 0.24 } else { 0.11 }) * greenery(col.x, col.z) * strength;
    if patch_noise(col.x, col.z, 5, SALT_ROOF_GREEN) >= share {
        return;
    }
    let roll = unit(h >> 12);
    match kind(block) {
        Kind::Solid if roll < 0.5 => col.set(chunk, top + 1, MOSS_CARPET),
        Kind::Solid if roll < 0.78 => set_litter(chunk, col, top + 1, h >> 20),
        Kind::Solid if roll < 0.88 => col.set(chunk, top + 1, OAK_LEAVES),
        Kind::Solid => {
            col.set(chunk, top, MOSS_BLOCK);
            grow(chunk, col, top + 1, h >> 24, 60);
        }
        Kind::Shaped if roll < 0.4 => col.set(chunk, top + 1, MOSS_CARPET),
        _ => {}
    }
}

/// Streets and yards: hairline cracks with grass in them, fallen leaves, lawns gone long,
/// and rubble only beside a damaged building.
#[allow(clippy::too_many_arguments)]
fn decay_open_ground(
    chunk: &mut ChunkToModify,
    col: Column,
    ground_y: i32,
    terrain: &Terrain,
    style: &WorldStyle,
    s: f64,
    fires: &mut Vec<FireSpot>,
    v2: Option<&decay2::V2>,
) {
    let Some((top, block)) = col.top(chunk) else {
        return;
    };
    if top != ground_y || kind(block) != Kind::Solid || top + 1 > world_max_y() {
        return;
    }
    let h = col.hash(top);
    if let Some(footprints) = style.footprints {
        if let Some((d, wx, wz)) = nearest_footprint(footprints, col.x, col.z) {
            let key = building_key(style.ids, footprints, wx, wz);
            // Most where a section broke off, a little under any damaged wall.
            let decay = match wear_at(key, strength(style.clean, wx, wz)) {
                Some(Wear::Heavy) if section_near(footprints, wx, wz, v2).is_some() => {
                    Some(Decay::Fallen)
                }
                Some(Wear::Heavy | Wear::Damaged) => Some(Decay::Shell),
                _ => None,
            };
            if let Some(decay) = decay {
                let height = heap_height(col, d, decay);
                if height > 0 {
                    let material = wall_material(chunk, col, wx, wz, ground_y);
                    pile_up(chunk, col, top + 1, height, material, h >> 8, fires);
                    return;
                }
            }
        }
    }
    // v2: rubble beside buildings where the decay is whole, then growth patches.
    if let Some(v2) = v2 {
        if s >= 1.0 && v2.rubble(chunk, col, ground_y, top, fires) {
            return;
        }
    }
    let growth = v2.map(|v| v.growth_t(decay2::area(col.x, col.z), col.x, col.z, s));
    grow_over(chunk, col, top, block, terrain, s, growth);
}

/// What time does to open ground: growth in patches of strength `growth`, hairline cracks
/// and fallen leaves on paving, and lawns gone long.
pub(super) fn grow_over(
    chunk: &mut ChunkToModify,
    col: Column,
    top: i32,
    block: Block,
    terrain: &Terrain,
    s: f64,
    growth: Option<f64>,
) {
    let h = col.hash(top);
    let green = (greenery(col.x, col.z) * s).min(1.4);
    let patch = |chunk: &mut ChunkToModify, lawn| {
        growth.is_some_and(|t| decay2::patch(chunk, col, top, t, lawn))
    };
    if terrain.sealed(col.x, col.z) {
        if patch(chunk, false) {
            return;
        }
        // Cracks follow two noise contours, a block wide and broken here and there.
        let line = |salt, cell, dx| (patch_noise(col.x + dx, col.z, cell, salt) - 0.5).abs();
        let width = 0.02 * green;
        if line(SALT_HAIRLINE, 13, 0) < width || line(SALT_HAIRLINE2, 29, 7) < width * 0.7 {
            let ground = match h % 10 {
                0..=4 => GRASS_BLOCK,
                5 | 6 => COARSE_DIRT,
                7 => GRAVEL,
                8 => MOSS_BLOCK,
                _ => COBBLESTONE,
            };
            col.set(chunk, top, ground);
            if matches!(ground, GRASS_BLOCK | MOSS_BLOCK) {
                grow(chunk, col, top + 1, h >> 8, 45);
            }
        } else if patch_noise(col.x, col.z, 6, SALT_LITTER) < 0.1 * green && !h.is_multiple_of(3) {
            set_litter(chunk, col, top + 1, h >> 16);
        }
    } else if block == GRASS_BLOCK {
        if patch(chunk, true) {
            return;
        }
        // Lawns gone long, leaves in drifts.
        if patch_noise(col.x, col.z, 6, SALT_LITTER) < 0.08 * green && h.is_multiple_of(2) {
            set_litter(chunk, col, top + 1, h >> 16);
        } else {
            grow(chunk, col, top + 1, h >> 8, (18.0 * green) as u64);
        }
    }
}

/// Vines up the walls beside the street, higher and more of them the worse the building.
/// Only walls inside this chunk are read.
fn grow_vines(
    chunk: &mut ChunkToModify,
    col: Column,
    ground_y: i32,
    footprints: &CoordinateBitmap,
    plans: &[[Option<RuinPlan>; 16]; 16],
    clean: &[[i32; 4]],
) {
    let patch = patch_noise(col.x, col.z, 9, SALT_VINE);
    let strength = strength(clean, col.x, col.z);
    if patch > 0.42 * strength {
        return;
    }
    for (vine, (dx, dz)) in VINES.into_iter().zip([(0, -1), (1, 0), (0, 1), (-1, 0)]) {
        let Some(wall) = in_chunk(col, dx, dz).filter(|w| footprints.contains(w.x, w.z)) else {
            continue;
        };
        let Some(plan) = plans[usize::from(wall.lz)][usize::from(wall.lx)] else {
            return;
        };
        let (share, reach) = match wear_at(plan.key, strength) {
            Some(Wear::Light) => (0.16, 7.0),
            Some(Wear::Damaged) => (0.3, 14.0),
            Some(Wear::Heavy) => (0.4, 20.0),
            None => return,
        };
        let share = share * greenery(col.x, col.z) * strength;
        if patch > share {
            return;
        }
        let height = 2 + ((share - patch) / share * reach) as i32;
        let wall_top = wall.top(chunk).map_or(ground_y, |(y, _)| y);
        for y in ground_y + 1..=(ground_y + height).min(wall_top) {
            if wall.get(chunk, y).is_some_and(|b| kind(b) == Kind::Solid)
                && col.get(chunk, y).is_none()
            {
                col.set(chunk, y, vine);
            }
        }
        return;
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{square_building, tops_of};
    use super::*;
    use crate::block_definitions::{GLASS, GLOWSTONE};

    #[test]
    fn about_half_light_a_third_damaged_a_tenth_heavy() {
        let n = 200_000u64;
        let mut count = [0u64; 3];
        for id in 0..n {
            count[wear_of(id_key(id * 7919 + 13)) as usize] += 1;
        }
        let share = |w: Wear| count[w as usize] as f64 / n as f64;
        assert!((share(Wear::Light) - 0.55).abs() < 0.01, "{count:?}");
        assert!((share(Wear::Damaged) - 0.35).abs() < 0.01, "{count:?}");
        assert!((share(Wear::Heavy) - 0.10).abs() < 0.01, "{count:?}");
    }

    #[test]
    fn a_building_wears_alike_whichever_piece_sees_it() {
        // The building of the ruins test, x 0..20, cut by a piece edge at x 10.
        let cut = |lo: i32, hi: i32| {
            let bbox =
                crate::coordinate_system::cartesian::XZBBox::rect_from_min_max(lo, 0, hi, 20)
                    .unwrap();
            let mut fp = CoordinateBitmap::new(&bbox);
            for x in lo..=hi {
                for z in 0..=20 {
                    fp.set(x, z);
                }
            }
            fp
        };
        let (left, right) = (cut(0, 9), cut(10, 19));
        let mut ids = BuildingIds::default();
        for x in 0..20 {
            for z in 0..=20 {
                ids.claim(x, z, 2, 987_654_321);
            }
        }
        let wear = |fp: &CoordinateBitmap, x, z| wear_of(building_key(Some(&ids), fp, x, z));
        for (x, z) in [(0, 0), (5, 9), (9, 20)] {
            assert_eq!(wear(&left, x, z), wear(&right, 19 - x, 20 - z));
        }
    }

    /// The longest run of `hit` along one line of `n` cells.
    fn longest(n: i32, hit: impl Fn(i32) -> bool) -> i32 {
        let (mut best, mut run) = (0, 0);
        for i in 0..n {
            run = if hit(i) { run + 1 } else { 0 };
            best = best.max(run);
        }
        best
    }

    #[test]
    fn holes_and_gaps_never_run_along_a_wall_or_across_a_roof() {
        let mut seen = 0;
        for z in -40..40 {
            for y in -20..60 {
                assert!(longest(4000, |x| wall_hole(x - 2000, y, z, 25)) <= 3);
                assert!(longest(4000, |x| wall_hole(z, y, x - 2000, 25)) <= 3);
                assert!(longest(4000, |x| floor_hole(x - 2000, y, z, 28)) <= 4);
                seen += (0..200).filter(|&x| wall_hole(x, y, z, 15)).count();
            }
            assert!(longest(4000, |y| wall_hole(z, y - 2000, 3, 25)) <= 3);
            assert!(longest(4000, |x| roof_gap(x - 2000, z)) <= 4);
            assert!(longest(4000, |x| crumbled(x - 2000, z)) <= 3);
            // Diagonal walls too.
            assert!(longest(4000, |i| wall_hole(i - 2000, 9, i - 2000 + z, 25)) <= 3);
            assert!(longest(4000, |i| crumbled(i - 2000, 2000 - i + z)) <= 3);
        }
        // Holes are there, but few: under 3 % of a wall.
        let share = seen as f64 / (80.0 * 80.0 * 200.0);
        assert!(share > 0.005 && share < 0.03, "{share}");
    }

    #[test]
    fn the_decay_fades_out_toward_clean_land() {
        let clean = [[0, 0, 511, 511]];
        assert_eq!(strength(&clean, 100, 100), 0.0);
        assert_eq!(strength(&clean, 512 + 48, 100), 1.0);
        assert!((strength(&clean, 511 + 24, 100) - 0.5).abs() < 1e-9);
        assert_eq!(strength(&[], 0, 0), 1.0);
        let heavy = key_with(Wear::Heavy);
        assert_eq!(wear_at(heavy, 1.0), Some(Wear::Heavy));
        assert_eq!(wear_at(heavy, 0.7), Some(Wear::Damaged));
        assert_eq!(wear_at(heavy, 0.0), None);
    }

    fn key_with(wear: Wear) -> u64 {
        (0..1000).map(id_key).find(|&k| wear_of(k) == wear).unwrap()
    }

    #[test]
    fn a_lightly_worn_building_keeps_its_roof_walls_and_lights() {
        let (mut chunk, columns, footprints) = square_building(12, 20);
        // A row of lights along one wall, the kind that left a line of holes in the ruins.
        for x in 2..14u8 {
            chunk.set_block(x, 10, 2, GLOWSTONE);
        }
        let tops = tops_of(&chunk, &footprints);
        let plans = plan_ruins(&columns, &footprints, &tops, None);
        let key = key_with(Wear::Light);
        for &(col, g) in &columns {
            if let Some(plan) = plans[usize::from(col.lz)][usize::from(col.lx)] {
                decay_building(
                    &mut chunk,
                    col,
                    g,
                    RuinPlan { key, ..plan },
                    &footprints,
                    1.0,
                    &mut Vec::new(),
                    None,
                    None,
                );
            }
        }
        for &(col, _) in &columns {
            if footprints.contains(col.x, col.z) {
                assert!(col.top(&chunk).unwrap().0 >= 20, "{col:?}");
                let wall = plans[usize::from(col.lz)][usize::from(col.lx)]
                    .unwrap()
                    .wall;
                if wall {
                    assert!((1..=20).all(|y| col.get(&chunk, y).is_some()), "{col:?}");
                }
            }
        }
        assert!((2..14u8).all(|x| chunk.get_block(x, 10, 2) == Some(REDSTONE_LAMP)));
    }

    #[test]
    fn a_damaged_building_keeps_most_of_its_roof_and_walls() {
        let (mut chunk, columns, footprints) = square_building(14, 24);
        let tops = tops_of(&chunk, &footprints);
        let plans = plan_ruins(&columns, &footprints, &tops, None);
        let key = key_with(Wear::Damaged);
        let (mut roof, mut kept, mut wall, mut solid) = (0, 0, 0, 0);
        for &(col, g) in &columns {
            let Some(plan) = plans[usize::from(col.lz)][usize::from(col.lx)] else {
                continue;
            };
            decay_building(
                &mut chunk,
                col,
                g,
                RuinPlan { key, ..plan },
                &footprints,
                1.0,
                &mut Vec::new(),
                None,
                None,
            );
            if plan.wall {
                wall += 24;
                solid += (1..=24).filter(|&y| col.get(&chunk, y).is_some()).count();
            } else {
                roof += 1;
                kept += usize::from(col.get(&chunk, 24).is_some());
            }
        }
        assert!(kept * 100 >= roof * 80, "roof {kept} of {roof}");
        assert!(solid * 100 >= wall * 90, "wall {solid} of {wall}");
    }

    #[test]
    fn sections_break_off_in_boxes_with_wide_walls_between() {
        // Along any line: a section at most 7 across, and at least 6 standing between two.
        for z in -40..40 {
            for line in [
                (0..4000)
                    .map(|i| fallen_section(i - 2000, z).is_some())
                    .collect::<Vec<_>>(),
                (0..4000)
                    .map(|i| fallen_section(z, i - 2000).is_some())
                    .collect(),
                (0..4000)
                    .map(|i| fallen_section(i - 2000, i - 2000 + z).is_some())
                    .collect(),
            ] {
                let mut runs = Vec::new();
                for (i, &hit) in line.iter().enumerate() {
                    if i == 0 || hit != line[i - 1] {
                        runs.push((hit, 0));
                    }
                    runs.last_mut().unwrap().1 += 1;
                }
                // The first and last runs may be cut short by the ends of the line.
                for &(hit, n) in runs.iter().skip(1).take(runs.len().saturating_sub(2)) {
                    assert!(if hit { n <= 7 } else { n >= 6 }, "{hit} {n}");
                }
            }
        }
        let hit = (0..1600)
            .flat_map(|x| (0..1600).map(move |z| (x, z)))
            .filter(|&(x, z)| fallen_section(x, z).is_some())
            .count();
        let share = hit as f64 / (1600.0 * 1600.0);
        assert!((0.03..0.1).contains(&share), "{share}");
    }

    /// A building of `size` by `size` and `height`, its corner at world (ox + 2, oz + 2).
    fn building_at(
        ox: i32,
        oz: i32,
        size: i32,
        height: i32,
    ) -> (ChunkToModify, Vec<(Column, i32)>, CoordinateBitmap) {
        let bbox = crate::coordinate_system::cartesian::XZBBox::rect_from_min_max(
            ox - 64,
            oz - 64,
            ox + 64,
            oz + 64,
        )
        .unwrap();
        let mut footprints = CoordinateBitmap::new(&bbox);
        let mut chunk = ChunkToModify::default();
        for lx in 2..2 + size {
            for lz in 2..2 + size {
                footprints.set(ox + lx, oz + lz);
                let wall = lx == 2 || lz == 2 || lx == 1 + size || lz == 1 + size;
                for y in 0..=height {
                    // Floors every 4 blocks, so some can fall through.
                    if wall || y % 4 == 0 {
                        chunk.set_block(lx as u8, y, lz as u8, STONE_BRICKS);
                    }
                }
            }
        }
        let columns = (0..16u8)
            .flat_map(|lz| (0..16u8).map(move |lx| (lx, lz)))
            .map(|(lx, lz)| {
                let col = Column {
                    lx,
                    lz,
                    x: ox + i32::from(lx),
                    z: oz + i32::from(lz),
                };
                (col, 0)
            })
            .collect();
        (chunk, columns, footprints)
    }

    #[test]
    fn a_heavily_damaged_building_still_stands_to_its_height() {
        // A chunk whose building loses a section along part of it.
        let (ox, oz) = (0..64)
            .flat_map(|cx| (0..64).map(move |cz| (cx * 16, cz * 16)))
            .find(|&(ox, oz)| {
                let hit = (2..14)
                    .flat_map(|x| (2..14).map(move |z| (x, z)))
                    .filter(|&(x, z)| fallen_section(ox + x, oz + z).is_some())
                    .count();
                (20..60).contains(&hit)
            })
            .unwrap();
        let (mut chunk, columns, footprints) = building_at(ox, oz, 12, 24);
        let mut tops = RegionTops::default();
        let at = ((ox >> 4) & 31, (oz >> 4) & 31);
        tops.add_region(
            (ox >> 9, oz >> 9),
            std::iter::once((at, &chunk)),
            &footprints,
            None,
        );
        let plans = plan_ruins(&columns, &footprints, &tops, None);
        let key = key_with(Wear::Heavy);
        let mut fires = Vec::new();
        let (mut full, mut lowered, mut all) = (0, 0, 0);
        for &(col, g) in &columns {
            if let Some(plan) = plans[usize::from(col.lz)][usize::from(col.lx)] {
                let plan = RuinPlan { key, ..plan };
                decay_building(
                    &mut chunk,
                    col,
                    g,
                    plan,
                    &footprints,
                    1.0,
                    &mut fires,
                    None,
                    None,
                );
            }
        }
        for &(col, _) in &columns {
            if !footprints.contains(col.x, col.z) {
                continue;
            }
            all += 1;
            // Solid tops only: a moss carpet or a plant may sit on the roof.
            let top = (0..=30)
                .rev()
                .find(|&y| col.get(&chunk, y).is_some_and(|b| kind(b) == Kind::Solid))
                .unwrap();
            assert!(top <= 24, "{col:?} {top}");
            assert!(top >= 24 - SECTION_DEPTH - 2, "{col:?} {top}");
            // Away from a section, walls lose at most a crumbled top; inside, a roof gap
            // and a hole in the floor under it may open.
            let wall = plans[usize::from(col.lz)][usize::from(col.lx)]
                .unwrap()
                .wall;
            if section_near(&footprints, col.x, col.z, None).is_none() {
                assert!(top >= if wall { 21 } else { 12 }, "{col:?} {top}");
                full += 1;
            } else {
                lowered += usize::from(top < 20);
            }
        }
        assert!(
            lowered > 0 && full * 100 >= all * 60,
            "{lowered} lowered, {full} of {all}"
        );
    }

    #[test]
    fn a_column_left_standing_alone_comes_down() {
        // A block 6 by 6 and 20 high; the decay then brings it down to 8 but for one column.
        let (mut chunk, columns, _) = building_at(0, 0, 6, 20);
        let before = frame_tops(&chunk, &columns);
        for &(col, _) in &columns {
            if (2..8).contains(&col.lx) && (2..8).contains(&col.lz) && (col.lx, col.lz) != (4, 4) {
                for y in 9..=20 {
                    col.set(&mut chunk, y, AIR);
                }
            }
        }
        // A chimney on a roof nothing came down beside stays.
        for y in 1..=12 {
            chunk.set_block(12, y, 12, STONE_BRICKS);
        }
        let before_chimney = frame_tops(&chunk, &columns);
        let mut before = before;
        before[12][12] = before_chimney[12][12];
        fell_strips(&mut chunk, &columns, &before);
        let top =
            |lx: u8, lz: u8| frame_top(&chunk, columns[usize::from(lz) * 16 + usize::from(lx)].0);
        assert_eq!(top(4, 4), Some(8));
        assert_eq!(top(12, 12), Some(12));
        assert_eq!(top(2, 2), Some(8));
    }

    #[test]
    fn windows_break_whole_and_seldom() {
        let mut broke = 0;
        for x in 0..400 {
            for y in 0..40 {
                let r = window_roll(x, y, 0);
                assert_eq!(r, window_roll(x ^ 1, y ^ 1, 1));
                broke += usize::from(r < 0.22);
            }
        }
        let share = broke as f64 / 16_000.0;
        assert!((0.15..0.3).contains(&share), "{share}");
        let _ = GLASS;
    }
}
