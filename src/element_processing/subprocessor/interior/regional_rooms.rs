//! Rooms of a region: plans, floors, heating, kitchens and habits of its homes (`rooms.*`).
//!
//! Upstairs the floor is the ceiling of the storey below, so only carpets are laid there. A
//! piece stands only where a wall or the middle of a room is free, clear of the ways kept.

use super::canvas::{facing_block, fence_run, Cell, Frame, Wood};
use super::homes::{
    add, all_free, bottom_slab, candle, corners, dining_table, extent, glass_behind, open_trapdoor,
    reach, room_floor, runs, solid_behind, Room, Storey, Style,
};
use super::regional_stairs::Hall;
use super::section_flats;
use super::*;
use crate::deterministic_rng::seeded;
use crate::regional_style::{Field, Regional};
use fnv::FnvHashSet;

/// Frontage of a flat beside its stair, walls apart.
const LEAST_FLAT: i32 = 5;
const WIDEST_FLAT: i32 = 17;
/// Floor blocks between two stairs under which there is one flat and not two tiny ones.
const LEAST_HOME: i32 = 60;
/// Deeper blocks have their flats along a corridor.
const DEEPEST_OFF_STAIR: i32 = 17;

/// A kit's word for a field.
pub(super) fn word(look: &Regional, field: Field) -> Option<&'static str> {
    #[cfg(test)]
    if let Some(forced) = tests::FORCED.with(|f| f.borrow().get(&(field as usize)).copied()) {
        return Some(forced);
    }
    look.word(field)
}

/// Furniture in the wood of the region's floors.
pub(super) fn wood(look: Option<&Regional>, seed: u64) -> Wood {
    let floor = look.and_then(|l| l.block(Field::RoomsFloor));
    (0..8)
        .map(wood_for)
        .find(|w| Some(w.planks) == floor)
        .unwrap_or_else(|| wood_for(seed))
}

/// Walls a kit's home shows inside.
pub(super) fn partition(look: Option<&Regional>, outer: Block) -> Block {
    look.and_then(|l| l.block(Field::RoomsInnerWall))
        .filter(|&b| b != AIR)
        .unwrap_or(outer)
}

/// The look of the home with a zone and a number of its own, the same on every storey of a
/// house; each flat of a block draws for itself.
fn own(c: &Canvas, zone: u16, ctx: &FloorCtx) -> Option<(Regional, u64)> {
    let look = ctx.look?;
    let b = c.bounds(zone)?;
    let at = if ctx.flats {
        (b.min_x, b.min_z)
    } else {
        ctx.origin
    };
    let seed = mix(at.0, at.1, 0x0F1A_7000 ^ u64::from(look.style));
    Some((if ctx.flats { look.reseeded(seed) } else { look }, seed))
}

/// Rooms the kitchen's place in the home does without.
pub(super) fn drops(ctx: &FloorCtx, room: Room) -> bool {
    let Some(look) = ctx.look else {
        return false;
    };
    let open = word(&look, Field::RoomsPlan) == Some("open_plan");
    // Cooking outdoors is the yard's; the home keeps a corner for it.
    let in_living = matches!(
        word(&look, Field::RoomsKitchen),
        Some("in_living_room" | "outdoor")
    );
    match room {
        Room::Kitchen => open || in_living,
        Room::Dining => open,
        _ => false,
    }
}

/// Where a storey from `a0` to `a1` is cut into halls and flats; `None` where a flat would lie
/// too far from its stair. The storey is `deep` blocks across.
fn cuts(halls: &[(i32, i32)], a0: i32, a1: i32, deep: i32) -> Option<Vec<i32>> {
    let least = LEAST_FLAT.max(LEAST_HOME / deep.max(1));
    // Walls on both sides of a hall, and between two flats that share a stretch.
    let (mut cuts, mut from) = (Vec::new(), a0);
    for (k, &(lo, hi)) in halls.iter().enumerate() {
        let room = lo - 1 - from;
        if room >= LEAST_FLAT {
            if k > 0 && room > 2 * least {
                cuts.push(from + room / 2);
            }
            cuts.push(lo - 1);
        }
        if room
            > if k > 0 {
                2 * WIDEST_FLAT + 1
            } else {
                WIDEST_FLAT
            }
        {
            return None;
        }
        let next = halls.get(k + 1).map_or(a1 + 1, |h| h.0 - 1);
        if next - (hi + 2) >= LEAST_FLAT {
            cuts.push(hi + 1);
        }
        from = hi + 2;
    }
    (a1 + 1 - from <= WIDEST_FLAT && !cuts.is_empty()).then_some(cuts)
}

/// The cuts of a block of the estates, where each stair hall gets a strip to itself, no wider
/// than the hall and a narrow leftover on either side. Halls that stand closer than that would
/// swallow the floor between them.
fn block_cuts(halls: &[(i32, i32)], a0: i32, a1: i32, deep: i32) -> Option<Vec<i32>> {
    let cuts = cuts(halls, a0, a1, deep)?;
    let edges: Vec<i32> = [a0 - 1]
        .into_iter()
        .chain(cuts.iter().copied())
        .chain([a1 + 1])
        .collect();
    let alone = edges.windows(2).all(|w| {
        let mut inside = halls.iter().filter(|h| h.0 > w[0] && h.0 < w[1]);
        match (inside.next(), inside.next()) {
            (None, _) => true,
            (Some(h), None) => w[1] - w[0] - 1 <= h.1 - h.0 + 1 + 2 * (LEAST_FLAT + 1),
            _ => false,
        }
    });
    alone.then_some(cuts)
}

/// The same for a block of the estates of `storeys`, over the floor `cells`, measured along
/// its own walls. `None` where it is none of them.
pub(super) fn block_halls_fit(
    halls: &[Hall],
    cells: &[(i32, i32)],
    storeys: usize,
) -> Option<bool> {
    let shape = section_flats::shape(cells)?;
    section_flats::section(storeys, shape.length, shape.deep)?;
    let mut columns: Vec<(i32, i32)> = halls
        .iter()
        .filter_map(|h| section_flats::hall_columns(cells, &shape.g, (h.lo, h.hi, h.x)))
        .collect();
    columns.sort_unstable();
    let us = cells.iter().map(|&(x, z)| shape.g.local(x, z).0);
    Some(block_cuts(&columns, us.clone().min()?, us.max()?, shape.deep - 2).is_some())
}

/// Whether flats can open straight onto these halls, on a storey `deep` blocks across.
pub(super) fn halls_fit(halls: &[Hall], (a0, a1): (i32, i32), deep: i32) -> bool {
    let mut halls: Vec<(i32, i32)> = halls.iter().map(|h| (h.lo, h.hi)).collect();
    halls.sort_unstable();
    deep <= DEEPEST_OFF_STAIR && cuts(&halls, a0, a1, deep).is_some()
}

/// A flat, and its rooms where its block's own plan has walled them.
pub(super) type Flat = (u16, Option<Vec<(u16, Room)>>);

/// A block's storey as halls round its stairs with a flat or two on either side: the halls and
/// the flats. `None` leaves the flats along a corridor.
pub(super) fn flats_off_stairs(
    c: &mut Canvas,
    zone: u16,
    ctx: &FloorCtx,
) -> Option<(Vec<u16>, Vec<Flat>)> {
    if !ctx.halls.iter().any(|h| h.shared) {
        return None;
    }
    // A block of the estates is measured along its own walls, however it is turned.
    let zone_cells = c.cells_any(zone);
    let block = ctx
        .look
        .filter(|look| section_flats::ours(look, ctx.tags))
        .and_then(|_| section_flats::shape(&room_floor(c, zone)))
        .and_then(|s| Some((section_flats::section(ctx.floors, s.length, s.deep)?, s)));
    let (g, a0, a1, (v0, v1), mut halls) = match &block {
        Some((_, shape)) => {
            let (a0, a1, v0, v1) = extent(c, zone, &shape.g)?;
            let halls: Vec<(i32, i32)> = ctx
                .halls
                .iter()
                .filter(|h| h.shared)
                .filter_map(|&Hall { lo, hi, x, .. }| {
                    section_flats::hall_columns(&zone_cells, &shape.g, (lo, hi, x))
                })
                .collect();
            (shape.g, a0, a1, (v0, v1), halls)
        }
        None => {
            let b = c.bounds(zone)?;
            let g = Frame::new(b, if b.long_x() { (0, 1) } else { (1, 0) });
            let (a0, a1, v0, v1) = extent(c, zone, &g)?;
            if v1 - v0 + 1 > DEEPEST_OFF_STAIR {
                return None;
            }
            let halls = ctx
                .halls
                .iter()
                .filter(|h| h.shared)
                .map(|&Hall { lo, hi, .. }| {
                    let u = |a: i32| {
                        g.local(
                            if b.long_x() { a } else { b.min_x },
                            if b.long_x() { b.min_z } else { a },
                        )
                        .0
                    };
                    (u(lo).min(u(hi)), u(lo).max(u(hi)))
                })
                .collect();
            (g, a0, a1, (v0, v1), halls)
        }
    };
    halls.sort_unstable();
    let deep = v1 - v0 + 1;
    let cuts = match block {
        Some(_) => block_cuts(&halls, a0, a1, deep),
        None => cuts(&halls, a0, a1, deep),
    }?;
    let ids = c.split_strip(zone, &g, v0 - 1, &cuts)?;
    let hall_at: Vec<usize> = halls
        .iter()
        .map(|h| cuts.iter().filter(|&&cut| cut < h.0).count())
        .collect();
    c.claim_entries(&ids);
    let (mut shared, mut flats) = (Vec::new(), Vec::new());
    for (i, id) in ids.into_iter().enumerate() {
        if hall_at.contains(&i) {
            shared.push(id);
        } else {
            flats.push(id);
        }
    }
    let flats = match block {
        Some((kind, _)) => {
            let zone = (&zone_cells[..], &shared[..]);
            section_flats::flats(c, &g, kind, zone, flats, ctx)
        }
        None => flats.into_iter().map(|id| (id, None)).collect(),
    };
    Some((shared, flats))
}

/// Walls the plan of a region, where it has one that fits: the rooms besides `zone`.
pub(super) fn carve(
    c: &mut Canvas,
    zone: u16,
    f: &Frame,
    storey: Storey,
    ctx: &FloorCtx,
) -> Option<Vec<(u16, Room)>> {
    let look = ctx.look?;
    let (u0, u1, v0, v1) = extent(c, zone, f)?;
    if own_plan(c, zone, &look, storey) {
        let rooms = match word(&look, Field::RoomsPlan) {
            Some("one_room") => Some(Vec::new()),
            _ => through(c, zone, f, (u1 - u0 + 1, v0, v1), ctx),
        };
        if rooms.is_some() {
            return rooms;
        }
    }
    // Where no plan was worth its walls, the hall of the stair still parts the rooms.
    lay(c, zone, None, storey, ctx).or_else(|| off_hall(c, zone, f, storey, ctx))
}

/// Tidies a hall flats open onto: no blind corner beside its stairs, no blind end. The store
/// rooms that makes.
pub(super) fn tidy(c: &mut Canvas, hall: u16, ctx: &FloorCtx) -> Vec<u16> {
    let mut out = Vec::new();
    if let (Some(b), Some(h)) = (c.bounds(hall), ctx.halls.iter().find(|h| h.shared)) {
        let g = Frame::new(b, if h.x { (0, 1) } else { (1, 0) });
        if let Some((u0, u1, v0, v1)) = extent(c, hall, &g) {
            let nooks = c.nooks(&g, (u0, u1), (v0, v1));
            let none = [Vec::new(), Vec::new()];
            out.extend(
                c.split_hall(hall, &g, (u0, u1), &none, &nooks)
                    .into_iter()
                    .flatten(),
            );
        }
    }
    out.extend(trim(c, hall));
    out
}

/// Cuts the blind ends off a hall: what lies beyond its last door or stair becomes a room.
fn trim(c: &mut Canvas, hall: u16) -> Vec<u16> {
    let Some(b) = c.bounds(hall) else {
        return Vec::new();
    };
    let along = if b.long_x() { (1, 0) } else { (0, 1) };
    let mut out = Vec::new();
    for n in [along, (-along.0, -along.1)] {
        let Some(b) = c.bounds(hall) else {
            break;
        };
        let g = Frame::new(b, n);
        let stops = c.stops(hall);
        let last = stops.iter().map(|s| g.local(s.0, s.1).1).max();
        let (Some(last), Some((_, _, _, end))) = (last, extent(c, hall, &g)) else {
            continue;
        };
        if end - last >= 4 {
            out.extend(c.split_back(hall, &g, last + 2));
        }
    }
    out
}

/// Rooms on either side of the hall that holds the stair, each with its own door to it.
fn off_hall(
    c: &mut Canvas,
    zone: u16,
    f: &Frame,
    storey: Storey,
    ctx: &FloorCtx,
) -> Option<Vec<(u16, Room)>> {
    let b = c.bounds(zone)?;
    let hall = *ctx.halls.iter().filter(|h| !h.shared).find(|h| {
        let (lo, hi) = if h.x {
            (b.min_x, b.max_x)
        } else {
            (b.min_z, b.max_z)
        };
        lo <= h.lo && h.hi <= hi
    })?;
    // The hall runs in from the door on every storey, whatever way this one is entered.
    let g = match hall.x {
        true if f.n.0 != 0 => Frame::new(b, (0, 1)),
        false if f.n.1 != 0 => Frame::new(b, (1, 0)),
        _ => *f,
    };
    let column = |a: i32| {
        let (x, z) = if hall.x { (a, b.min_z) } else { (b.min_x, a) };
        g.local(x, z).0
    };
    let (h0, h1) = (
        column(hall.lo).min(column(hall.hi)),
        column(hall.lo).max(column(hall.hi)),
    );
    let (u0, u1, v0, v1) = extent(c, zone, &g)?;
    let deep = v1 - v0 + 1;
    let night = storey == Storey::Night;
    let widths = [h0 - 1 - u0, u1 - h1 - 1];
    // A bathroom at the back of the narrower side, if both sides leave something to live in.
    let sides = widths.iter().filter(|&&w| w >= 3).count();
    let small = if widths[0] >= 3 && (widths[1] < 3 || widths[0] <= widths[1]) {
        0
    } else {
        1
    };
    let mut cuts = [Vec::new(), Vec::new()];
    for (side, cuts) in cuts.iter_mut().enumerate() {
        if widths[side] < 3 {
            continue;
        }
        let bath = side == small && deep >= if sides == 2 || !night { 7 } else { 9 };
        let bath_rows = if widths[side] >= 4 { 2 } else { 3 };
        let main = if bath { deep - bath_rows - 1 } else { deep };
        let count = ((main + 1) / 5).clamp(1, 3);
        cuts.extend((1..count).map(|k| v0 + k * (main + 1) / count - 1));
        if bath {
            cuts.push(v1 - bath_rows);
        }
    }
    let nooks = c.nooks(&g, (h0, h1), (v0, v1));
    let mut ids = c.split_hall(zone, &g, (h0, h1), &cuts, &nooks)?;
    ids.extend(trim(c, zone));
    Some(suited(c, zone, ids, storey, ctx))
}

/// Rooms one behind the other, each the way to the next, the kitchen last.
fn through(
    c: &mut Canvas,
    zone: u16,
    f: &Frame,
    (across, v0, v1): (i32, i32, i32),
    ctx: &FloorCtx,
) -> Option<Vec<(u16, Room)>> {
    let deep = v1 - v0 + 1;
    let count = (deep / 4).min(4);
    if !(3..=7).contains(&across) || count < 2 {
        return None;
    }
    let kinds: &[Room] = match count {
        2 => &[Room::Kitchen],
        3 => &[Room::Kitchen, Room::Bedroom],
        _ => &[Room::Dining, Room::Kitchen, Room::Bedroom],
    };
    // Only where every one of them has a window.
    let light = lit(c, zone, ctx);
    let bright = |k: i32| {
        let (lo, hi) = (v0 + k * deep / count, v0 + (k + 1) * deep / count);
        light.iter().any(|&(x, z)| {
            let v = f.local(x, z).1;
            v > lo && v < hi
        })
    };
    if !(0..count).all(bright) {
        return None;
    }
    let (mut last, mut out) = (zone, Vec::new());
    for (k, &kind) in kinds.iter().enumerate() {
        let wall = v0 + (k as i32 + 1) * deep / count;
        let Some(next) = c.split_back(last, f, wall) else {
            break;
        };
        out.push((next, kind));
        last = next;
    }
    (!out.is_empty()).then_some(out)
}

/// What the storeys of a building tell each other: the plans drawn so far, so that a floor of
/// the same shape has the same rooms and pipes run straight, and where water ran below.
#[derive(Default)]
pub(super) struct Drawn {
    plans: Vec<((i32, i32), plans::Site, Option<plans::Plan>)>,
    wet: FnvHashSet<(i32, i32)>,
    wet_here: FnvHashSet<(i32, i32)>,
}

impl Drawn {
    pub fn next_storey(&mut self) {
        let here = std::mem::take(&mut self.wet_here);
        if !here.is_empty() {
            self.wet = here;
        }
    }
}

/// Remembers the bathrooms and kitchens of a home for the storey over it.
pub(super) fn note_wet(c: &Canvas, zone: u16, rooms: &[(u16, Room)], ctx: &FloorCtx) {
    if ctx.look.is_none() {
        return;
    }
    let wet = rooms
        .iter()
        .filter(|r| r.0 != zone && matches!(r.1, Room::Bath | Room::Kitchen));
    let cells = wet.flat_map(|r| room_floor(c, r.0));
    ctx.drawn.borrow_mut().wet_here.extend(cells);
}

/// The floor right behind the windows of a unit.
fn lit(c: &Canvas, zone: u16, ctx: &FloorCtx) -> FnvHashSet<(i32, i32)> {
    let behind = |&(cell, n): &WindowCell| {
        (0..=3)
            .map(|k| add(cell, n, k))
            .find(|&(x, z)| c.floor_cell(x, z))
            .filter(|&(x, z)| c.zone_of(x, z) == zone)
    };
    ctx.windows.iter().filter_map(behind).collect()
}

/// Keeps the floor behind the middle of a room's windows free; furniture leaves the way to it
/// open, as the floor of a home's room stays in one piece.
pub(super) fn keep_window(c: &mut Canvas, zone: u16, ctx: &FloorCtx) {
    let mut light = lit(c, zone, ctx);
    // Not beside the hole of a stair, where a fence stands.
    light.retain(|p| !c.edges().contains(p));
    let n = light.len() as i32;
    let sum = light.iter().fold((0, 0), |s, p| (s.0 + p.0, s.1 + p.1));
    let far = |p: &&(i32, i32)| (p.0 * n - sum.0).abs() + (p.1 * n - sum.1).abs();
    if let Some(&(x, z)) = light.iter().min_by_key(|p| (far(p), **p)) {
        c.keep(x, z);
    }
}

/// Least floor of a flat in square metres; the smallest a tenth of real ones have is 13.5, and
/// half the flats of one room have 31.
const LEAST_FLAT_M2: f64 = 18.0;
/// And in blocks, for a bed, a stove and a bath.
const LEAST_FLAT_CELLS: usize = 16;

/// Whether nobody can live in a flat, for it has no window at all or is too small: it is a
/// store room of the block.
pub(super) fn no_home(c: &Canvas, flat: u16, ctx: &FloorCtx) -> bool {
    if ctx.look.is_none() || ctx.windows.is_empty() {
        return false;
    }
    let cells = room_floor(c, flat).len();
    let m2 = cells as f64 * f64::from(block_cm(ctx)).powi(2) / 1e4;
    m2 < LEAST_FLAT_M2 || cells < LEAST_FLAT_CELLS || lit(c, flat, ctx).is_empty()
}

/// Centimetres a block measures on the ground here.
fn block_cm(ctx: &FloorCtx) -> u32 {
    ctx.tags
        .get(crate::element_processing::buildings::regional::BLOCK_CM)
        .and_then(|v| v.parse().ok())
        .unwrap_or(120)
}

fn brief(storey: Storey, ctx: &FloorCtx) -> plans::Brief {
    plans::Brief {
        holds: match storey {
            Storey::Whole => plans::Holds::Whole,
            Storey::Day => plans::Holds::Day,
            Storey::Night => plans::Holds::Night,
        },
        kitchen: !drops(ctx, Room::Kitchen),
    }
}

/// The rooms of a plan with their uses. The largest bedroom is the parents'.
fn uses(rooms: Vec<(u16, plans::Kind, usize)>) -> Vec<(u16, Room)> {
    let largest = rooms
        .iter()
        .filter(|r| r.1 == plans::Kind::Bed)
        .max_by_key(|r| (r.2, std::cmp::Reverse(r.0)))
        .map(|r| r.0);
    let room = |id: u16, kind| match kind {
        plans::Kind::Living => Room::Living,
        plans::Kind::Bed if Some(id) == largest => Room::Bedroom,
        plans::Kind::Bed => Room::Child,
        plans::Kind::Kitchen => Room::Kitchen,
        plans::Kind::Bath => Room::Bath,
        plans::Kind::Dining => Room::Dining,
        plans::Kind::Study => Room::Study,
        plans::Kind::Store => Room::Store,
    };
    rooms
        .into_iter()
        .map(|(id, kind, _)| (id, room(id, kind)))
        .collect()
}

/// The plan for a floor on the grid `along` measures it by, with the grid's corner and size.
#[allow(clippy::type_complexity)]
fn plan_on(
    c: &Canvas,
    zone: u16,
    floor: &[(i32, i32)],
    light: &FnvHashSet<(i32, i32)>,
    along: &dyn Fn(i32, i32) -> (i32, i32),
    storey: Storey,
    ctx: &FloorCtx,
) -> Option<(plans::Plan, (i32, i32), (usize, usize))> {
    let look = ctx.look?;
    let spots: Vec<(i32, i32)> = floor.iter().map(|&(x, z)| along(x, z)).collect();
    let (x0, z0) = (
        spots.iter().map(|p| p.0).min()?,
        spots.iter().map(|p| p.1).min()?,
    );
    let w = (spots.iter().map(|p| p.0).max()? - x0 + 1) as usize;
    let h = (spots.iter().map(|p| p.1).max()? - z0 + 1) as usize;
    if w * h > 1200 {
        return None;
    }
    let index = |(u, v): (i32, i32)| (v - z0) as usize * w + (u - x0) as usize;
    let brief = brief(storey, ctx);
    let corner = *floor.iter().min()?;
    let mut site = plans::Site {
        w,
        h,
        floor: vec![false; w * h],
        light: vec![false; w * h],
        way: vec![false; w * h],
        free: vec![false; w * h],
        wet: vec![false; w * h],
        stair: vec![false; w * h],
        holds: brief.holds,
        kitchen: brief.kitchen,
        seed: seeded(mix(corner.0, corner.1, 0x91A5_0000 ^ u64::from(look.style))),
    };
    let entry = c.entry(zone).map(|e| e.cell);
    let stairs = c.edges();
    let mut memory = ctx.drawn.borrow_mut();
    for (&p, &s) in floor.iter().zip(&spots) {
        let i = index(s);
        site.floor[i] = true;
        site.light[i] |= light.contains(&p);
        let kept = c.cell(p.0, p.1) == Cell::Keep;
        site.free[i] |= kept;
        site.way[i] |= kept || entry == Some(p);
        site.wet[i] |= memory.wet.contains(&p);
        site.stair[i] |= stairs.contains(&p);
    }
    // A turned grid leaves holes between the cells it takes.
    for i in 0..w * h {
        let (x, z) = (i % w, i / w);
        let beside = [
            x > 0 && site.floor[i - 1],
            x + 1 < w && site.floor[i + 1],
            z > 0 && site.floor[i - w],
            z + 1 < h && site.floor[i + w],
        ];
        if !site.floor[i] && beside.iter().filter(|&&b| b).count() == 4 {
            site.floor[i] = true;
        }
    }
    let same = memory.plans.iter().find(|(at, s, _)| {
        *at == corner && {
            let (mut a, mut b) = (s.clone(), site.clone());
            (a.wet, b.wet) = (Vec::new(), Vec::new());
            a == b
        }
    });
    let plan = match same {
        Some((_, _, plan)) => plan.clone(),
        None => {
            let plan = plans::recall(&site);
            memory.plans.push((corner, site, plan.clone()));
            plan
        }
    }?;
    Some((plan, (x0, z0), (w, h)))
}

/// Draws and walls the rooms of a home for its own floor and windows. `along` measures the
/// cells along the building's walls, else the map's axes do. `None`, with nothing built,
/// where the region has a plan of its own or none worth its walls is found.
pub(super) fn drawn(
    c: &mut Canvas,
    zone: u16,
    along: Option<&dyn Fn(i32, i32) -> (i32, i32)>,
    storey: Storey,
    ctx: &FloorCtx,
) -> Option<Vec<(u16, Room)>> {
    let look = ctx.look?;
    if along.is_none() && own_plan(c, zone, &look, storey) {
        return None;
    }
    lay(c, zone, along, storey, ctx)
}

/// As `drawn`, whatever plan the region has.
fn lay(
    c: &mut Canvas,
    zone: u16,
    along: Option<&dyn Fn(i32, i32) -> (i32, i32)>,
    storey: Storey,
    ctx: &FloorCtx,
) -> Option<Vec<(u16, Room)>> {
    if ctx.look.is_none() || ctx.windows.is_empty() {
        return None;
    }
    let floor = room_floor(c, zone);
    if floor.len() < 12 {
        return None;
    }
    // A building that stands askew has its rooms along its own walls.
    let turn = match along {
        Some(_) => (1.0, 0.0),
        None => section_flats::turn_of(&floor),
    };
    let straight = |x: i32, z: i32| (x, z);
    let turned = |x: i32, z: i32| Frame::turned((x, z), turn);
    let tries: Vec<&dyn Fn(i32, i32) -> (i32, i32)> = match along {
        Some(along) => vec![along],
        None if turn.1.abs() > 0.2 => vec![&turned, &straight],
        None => vec![&straight],
    };
    let light = lit(c, zone, ctx);
    tries
        .into_iter()
        .find_map(|along| lay_on(c, zone, &floor, &light, along, storey, ctx))
}

/// Draws the plan for a floor on the grid `along` measures it by, and walls it.
fn lay_on(
    c: &mut Canvas,
    zone: u16,
    floor: &[(i32, i32)],
    light: &FnvHashSet<(i32, i32)>,
    along: &dyn Fn(i32, i32) -> (i32, i32),
    storey: Storey,
    ctx: &FloorCtx,
) -> Option<Vec<(u16, Room)>> {
    let (plan, (x0, z0), (w, h)) = plan_on(c, zone, floor, light, along, storey, ctx)?;
    let index = |(u, v): (i32, i32)| (v - z0) as usize * w + (u - x0) as usize;
    let label = |x: i32, z: i32| {
        let (u, v) = along(x, z);
        if u < x0 || v < z0 || u >= x0 + w as i32 || v >= z0 + h as i32 {
            return canvas::Drawn::Wall;
        }
        match plan.label[index((u, v))] {
            plans::HALL => canvas::Drawn::Hall,
            plans::WALL | plans::OUT => canvas::Drawn::Wall,
            room => canvas::Drawn::Room(room.into()),
        }
    };
    // Where a hall askew steps over a corner, a wall cell beside it is hall too.
    let mut steps: FnvHashSet<(i32, i32)> = FnvHashSet::default();
    for &(x, z) in floor {
        for (dx, dz) in [(1, 1), (1, -1)] {
            let hall = |x: i32, z: i32| label(x, z) == canvas::Drawn::Hall;
            let beside = [(x + dx, z), (x, z + dz)];
            if hall(x, z) && hall(x + dx, z + dz) && !beside.iter().any(|p| hall(p.0, p.1)) {
                let wall = |p: &&(i32, i32)| label(p.0, p.1) == canvas::Drawn::Wall;
                steps.extend(beside.iter().find(wall));
            }
        }
    }
    let label = |x: i32, z: i32| match label(x, z) {
        canvas::Drawn::Wall if steps.contains(&(x, z)) => canvas::Drawn::Hall,
        cell => cell,
    };
    let far: Vec<_> = plan
        .doors
        .iter()
        .map(|d| {
            let (u, v) = (x0 + (d.at % w) as i32, z0 + (d.at / w) as i32);
            move |x: i32, z: i32| {
                let (a, b) = along(x, z);
                (a - u).abs() + (b - v).abs()
            }
        })
        .collect();
    #[allow(clippy::type_complexity)]
    let doors: Vec<(Option<usize>, &dyn Fn(i32, i32) -> i32)> = plan
        .doors
        .iter()
        .zip(&far)
        .map(|(d, far)| (d.from, far as &dyn Fn(i32, i32) -> i32))
        .collect();
    let ids = c.split_drawn(zone, &label, &doors);
    let rooms = ids?.into_iter().zip(plan.kinds);
    let rooms = rooms
        .map(|(id, k)| (id, k, room_floor(c, id).len()))
        .collect();
    Some(uses(rooms))
}

/// Turns the inner walls and doors to those of the home on `zone`; what they were before.
#[allow(clippy::type_complexity)]
pub(super) fn shell_of(
    c: &mut Canvas,
    zone: u16,
    ctx: &FloorCtx,
) -> (Block, Option<Block>, (Block, Block)) {
    let shared = (c.partition, c.base, c.leaf);
    let key = match c.bounds(zone) {
        Some(b) if ctx.flats => (b.min_x, b.min_z),
        _ if ctx.flats => (0, 0),
        _ => ctx.origin,
    };
    if let Some(look) = regional_looks::of(ctx, regional_looks::key(ctx, key)) {
        if regional_looks::plastered(c.partition) {
            (c.partition, c.base) = (look.shell.wall, look.shell.base);
        }
        c.leaf = look.shell.door;
    }
    shared
}

/// Whether the home is laid out in the region's own way: one room for all, or in a long narrow
/// house the rooms one behind the other.
fn own_plan(c: &Canvas, zone: u16, look: &Regional, storey: Storey) -> bool {
    if storey == Storey::Night {
        return false;
    }
    let n = room_floor(c, zone).len();
    let (short, long) = c.bounds(zone).map_or((0, 0), |b| {
        let (a, b) = (b.width(), b.depth());
        (a.min(b), a.max(b))
    });
    match word(look, Field::RoomsPlan) {
        Some("one_room") => n < 24,
        Some("through_rooms") => long * 2 >= short * 5,
        _ => false,
    }
}

/// How a room of so many cells within a rectangle is seen by the rules.
fn measured(
    cells: &[(i32, i32)],
    light: &FnvHashSet<(i32, i32)>,
    ctx: &FloorCtx,
) -> plans::Measured {
    let span = |of: fn(&(i32, i32)) -> i32| {
        let lo = cells.iter().map(of).min().unwrap_or(0);
        cells.iter().map(of).max().unwrap_or(0) - lo + 1
    };
    let (a, b) = (span(|p| p.0), span(|p| p.1));
    let n = cells.len() as i32;
    let below = &ctx.drawn.borrow().wet;
    plans::Measured {
        cells: n,
        short: a.min(b).min((n + a.max(b) - 1) / a.max(b)),
        ratio: f64::from(a.max(b)) / f64::from(a.min(b)),
        light: cells.iter().filter(|p| light.contains(p)).count() as i32,
        ragged: 1.0 - f64::from(n) / f64::from(a * b),
        wet: (!below.is_empty()).then(|| {
            cells.iter().filter(|p| below.contains(p)).count() as f64 / f64::from(n.max(1))
        }),
        stair: false,
        hall: true,
        beside: 0,
        near: false,
    }
}

/// Rooms already walled round a hall, each for the use its size and windows suit best.
fn suited(
    c: &Canvas,
    zone: u16,
    ids: Vec<u16>,
    storey: Storey,
    ctx: &FloorCtx,
) -> Vec<(u16, Room)> {
    let light: FnvHashSet<(i32, i32)> = ids.iter().flat_map(|&id| lit(c, id, ctx)).collect();
    let rooms: Vec<Option<plans::Measured>> = ids
        .iter()
        .map(|&id| Some(room_floor(c, id)).filter(|f| f.len() >= 3))
        .map(|f| f.map(|f| measured(&f, &light, ctx)))
        .collect();
    let brief = brief(storey, ctx);
    let floor: i32 =
        rooms.iter().flatten().map(|r| r.cells).sum::<i32>() + room_floor(c, zone).len() as i32;
    let kinds = plans::allot(&rooms, brief, f64::from(floor), None, 0.0, f64::MAX)
        .map_or_else(|| vec![plans::Kind::Store; ids.len()], |a| a.1);
    let sized = ids
        .iter()
        .zip(kinds)
        .map(|(&id, k)| (id, k, room_floor(c, id).len()));
    uses(sized.collect())
}

/// What a home of the region has beside the usual furniture.
struct Habits {
    list: Vec<&'static str>,
}

impl Habits {
    fn of(look: &Regional, seed: u64) -> Self {
        // Three draws, so that a common habit is in most homes and no home has them all.
        let mut list: Vec<&'static str> = (0..3)
            .filter_map(|k| word(&look.reseeded(mix(k, 0x4AB1, seed)), Field::RoomsHabits))
            .collect();
        list.sort_unstable();
        list.dedup();
        Self { list }
    }
    fn has(&self, name: &str) -> bool {
        self.list.contains(&name)
    }
}

/// A stretch of `len` free cells on a solid wall, with room to stand before it.
#[allow(clippy::type_complexity)]
pub(super) fn wall_spot(
    c: &Canvas,
    zone: u16,
    len: usize,
    rows: i32,
    seed: u64,
) -> Option<(Vec<(i32, i32)>, (i32, i32))> {
    #[allow(clippy::type_complexity)]
    let mut best: Option<(u64, Vec<(i32, i32)>, (i32, i32))> = None;
    for run in runs(c, zone) {
        for cells in run.cells.windows(len) {
            let key = mix(cells[0].0, cells[0].1, seed);
            if best.as_ref().is_some_and(|b| key >= b.0)
                || !all_free(c, cells)
                || c.cuts(cells)
                || cells.iter().any(|&p| reach(c, zone, p, run.n) < 2)
                || !cells
                    .iter()
                    .all(|&(x, z)| solid_behind(c, x, z, run.n, rows))
            {
                continue;
            }
            best = Some((key, cells.to_vec(), run.n));
        }
    }
    best.map(|(_, cells, n)| (cells, n))
}

/// Stands the region's stove and seats in a home before the usual pieces take the walls.
/// Says whether people sit without a sofa.
pub(super) fn settle(
    c: &mut Canvas,
    zone: u16,
    rooms: &[(u16, Room)],
    storey: Storey,
    s: &Style,
    ctx: &FloorCtx,
) -> bool {
    let Some((look, seed)) = own(c, zone, ctx) else {
        return false;
    };
    let living = rooms
        .iter()
        .find(|r| r.1 == Room::Living)
        .map_or(zone, |r| r.0);
    heating(c, (zone, living), rooms, storey, &look, seed);
    c.focus(living);
    if storey == Storey::Night {
        return false;
    }
    let habits = Habits::of(&look, seed);
    let mut seated = false;
    if habits.has("wall_benches") {
        seated = benches(c, living, s.wood);
    }
    if !seated
        && ["low_table", "floor_seating", "tatami"]
            .iter()
            .any(|h| habits.has(h))
    {
        seated = low_table(c, living, s);
    }
    seated
}

/// Hangs the radiator of a room of the home on `zone`, once the bed has its wall.
pub(super) fn warm(c: &mut Canvas, zone: u16, (room, kind): (u16, Room), ctx: &FloorCtx) {
    let Some((look, _)) = own(c, zone, ctx) else {
        return;
    };
    if word(&look, Field::RoomsHeating) == Some("radiator")
        && matches!(
            kind,
            Room::Bedroom | Room::Child | Room::Dining | Room::Study
        )
    {
        radiator(c, room);
    }
}

/// What else the region keeps in its living rooms, once the sofa has its wall.
pub(super) fn habits(c: &mut Canvas, living: u16, s: &Style, ctx: &FloorCtx) {
    let Some((look, seed)) = own(c, living, ctx) else {
        return;
    };
    if word(&look, Field::RoomsHeating) == Some("radiator") {
        radiator(c, living);
    }
    let habits = Habits::of(&look, seed);
    if habits.has("display_cabinet") {
        if let Some((cells, n)) = wall_spot(c, living, 3, 2, seed ^ 1) {
            for (i, &(x, z)) in cells.iter().enumerate() {
                c.put_with(x, 1, z, facing_block(BARREL, n));
                if i == 1 {
                    c.put_with(x, 2, z, book_shelf(n, mix(x, z, seed)));
                } else {
                    c.put(x, 2, z, BOOKSHELF);
                }
            }
        }
    }
    if habits.has("bookshelves") {
        if let Some((cells, n)) = wall_spot(c, living, 2, 2, seed ^ 2) {
            for (x, z) in cells {
                c.put_with(x, 1, z, book_shelf(n, mix(x, z, seed)));
                c.put_with(x, 2, z, book_shelf(n, mix(x, z, seed ^ 9)));
            }
        }
    }
    if habits.has("wall_shrine") {
        if let Some((cells, n)) = wall_spot(c, living, 1, 2, seed ^ 3) {
            let (x, z) = cells[0];
            c.put_with(x, 1, z, facing_block(BARREL, n));
            c.put_with(
                x,
                2,
                z,
                cached_prop_block(RED_CANDLE, &[("candles", "2"), ("lit", "true")]),
            );
        }
    }
    if habits.has("icon_corner") {
        let free = corners(c, living)
            .into_iter()
            .find(|&(x, z)| c.is_free(x, z));
        if let Some((x, z)) = free {
            c.put_with(x, 1, z, top_slab(s.wood.slab));
            c.put_with(x, 2, z, candle());
        }
    }
    if habits.has("hammock") {
        hammock(c, living, s.wood);
    }
    if habits.has("shoe_place") && ctx.floor == 0 {
        if let Some(e) = c.entry(living) {
            let near = |p: &(i32, i32)| (p.0 - e.cell.0).abs() + (p.1 - e.cell.1).abs();
            let spot = runs(c, living)
                .into_iter()
                .flat_map(|r| r.cells.into_iter().map(move |p| (p, r.n)))
                .filter(|(p, _)| c.is_free(p.0, p.1) && near(p) <= 4)
                .min_by_key(|(p, _)| (near(p), *p));
            if let Some(((x, z), n)) = spot {
                c.put_with(x, 1, z, facing_block(BARREL, n));
            }
        }
    }
    if habits.has("dining_table") {
        dining_table(c, living, s);
    }
}

/// Slabs along the two longest walls, a low table before the corner.
fn benches(c: &mut Canvas, zone: u16, wood: Wood) -> bool {
    let mut walls = runs(c, zone);
    walls.sort_by_key(|r| (std::cmp::Reverse(r.cells.len()), r.cells[0]));
    let mut long = 0;
    for run in walls.iter().take(2) {
        for &(x, z) in run.cells.iter().take(6) {
            if reach(c, zone, (x, z), run.n) >= 2
                && c.is_free(x, z)
                && c.put_with(x, 1, z, bottom_slab(wood.slab))
            {
                long += 1;
            }
        }
    }
    if let (Some(run), true) = (walls.first(), long >= 2) {
        let (x, z) = add(run.cells[run.cells.len().min(6) / 2], run.n, 2);
        if c.zone_of(x, z) == zone && reach(c, zone, (x, z), run.n) >= 1 && c.is_free(x, z) {
            c.put_with(x, 1, z, top_slab(wood.slab));
        }
    }
    long >= 2
}

/// A low table in the open, cushions round it.
fn low_table(c: &mut Canvas, zone: u16, s: &Style) -> bool {
    let floor = room_floor(c, zone);
    let open = |c: &Canvas, p: (i32, i32)| c.zone_of(p.0, p.1) == zone && c.floor_cell(p.0, p.1);
    let round = |c: &Canvas, p: (i32, i32)| {
        (-1..=1).all(|dx| (-1..=1).all(|dz| open(c, (p.0 + dx, p.1 + dz))))
    };
    let mut spots: Vec<(i32, i32)> = floor
        .iter()
        .copied()
        .filter(|&p| c.is_free(p.0, p.1) && round(c, p))
        .collect();
    let n = floor.len().max(1) as i64;
    let mid = floor.iter().fold((0i64, 0i64), |a, p| {
        (a.0 + i64::from(p.0), a.1 + i64::from(p.1))
    });
    spots.sort_by_key(|p| {
        let (dx, dz) = (i64::from(p.0) - mid.0 / n, i64::from(p.1) - mid.1 / n);
        (dx * dx + dz * dz, *p)
    });
    let Some(&p) = spots.first() else {
        return false;
    };
    c.put_with(p.0, 1, p.1, bottom_slab(s.wood.slab));
    for d in DIRS {
        let (x, z) = add(p, d, 1);
        c.cover(
            x,
            z,
            if s.rug == RED_CARPET {
                WHITE_CARPET
            } else {
                RED_CARPET
            },
        );
    }
    true
}

/// Cloth slung between two posts along a wall.
fn hammock(c: &mut Canvas, zone: u16, wood: Wood) {
    let Some((cells, n)) = wall_spot(c, zone, 4, 1, 0x4A33) else {
        return;
    };
    for (i, &(x, z)) in cells.iter().enumerate() {
        if i == 0 || i == 3 {
            c.put(x, 1, z, wood.fence);
            c.put_with(x, 2, z, fence_run(wood.fence, n.0 == 0));
        } else {
            c.put_with(x, 1, z, top_slab(SMOOTH_SANDSTONE_SLAB));
        }
    }
}

/// The heating of a home: radiators in its rooms, or one stove where people sit.
fn heating(
    c: &mut Canvas,
    (zone, living): (u16, u16),
    rooms: &[(u16, Room)],
    storey: Storey,
    look: &Regional,
    seed: u64,
) {
    let kind = word(look, Field::RoomsHeating);
    // A fire stands in another day room where the living room has no wall for it.
    let long = if kind == Some("fireplace") { 3 } else { 1 };
    let day = rooms
        .iter()
        .filter(|r| matches!(r.1, Room::Dining | Room::Study | Room::Kitchen))
        .map(|r| r.0);
    let living = [living, zone]
        .into_iter()
        .chain(day)
        .find(|&room| wall_spot(c, room, long, 2, seed).is_some())
        .unwrap_or(living);
    match kind {
        // Radiators come last, in `warm`.
        Some("radiator") => {}
        Some("air_conditioner") => {
            c.focus(living);
            if c.headroom() < 3 {
                return;
            }
            let spot = runs(c, living).into_iter().find_map(|r| {
                let at = r.cells.iter().find(|p| solid_behind(c, p.0, p.1, r.n, 3))?;
                Some(*at)
            });
            if let Some((x, z)) = spot {
                c.put_with(x, 3, z, top_slab(SMOOTH_QUARTZ_SLAB));
            }
        }
        // One fire warms the house, where people sit.
        Some(_) if storey == Storey::Night => {}
        Some("fireplace") => {
            c.focus(living);
            let spot = wall_spot(c, living, 3, c.headroom(), seed ^ 5);
            let Some((cells, _)) = spot.or_else(|| wall_spot(c, living, 3, 2, seed ^ 5)) else {
                return;
            };
            let stone = pick(&[BRICK, STONE_BRICKS, COBBLESTONE, POLISHED_DIORITE], seed);
            for (i, &(x, z)) in cells.iter().enumerate() {
                if i == 1 {
                    c.put_with(
                        x,
                        1,
                        z,
                        cached_prop_block(
                            CAMPFIRE,
                            &[
                                ("lit", "true"),
                                ("signal_fire", "false"),
                                ("facing", "north"),
                                ("waterlogged", "false"),
                            ],
                        ),
                    );
                } else {
                    c.put(x, 1, z, stone);
                }
                c.put(x, 2, z, stone);
                if i == 1 {
                    for dy in 3..=c.headroom() {
                        c.put(x, dy, z, stone);
                    }
                }
            }
        }
        Some("iron_stove") => {
            c.focus(living);
            if let Some((cells, n)) = wall_spot(c, living, 1, c.headroom(), seed ^ 6) {
                let (x, z) = cells[0];
                c.put_with(x, 1, z, facing_block(BLAST_FURNACE, n));
                for dy in 2..=c.headroom() {
                    c.put(x, dy, z, POLISHED_DEEPSLATE_WALL);
                }
            }
        }
        Some("tiled_stove") => {
            c.focus(living);
            let tile = pick(
                &[
                    BROWN_TERRACOTTA,
                    DARK_PRISMARINE,
                    SMOOTH_QUARTZ,
                    TERRACOTTA,
                    WHITE_TERRACOTTA,
                ],
                seed,
            );
            let long = wall_spot(c, living, 2, 2, seed ^ 7);
            if let Some((cells, n)) = long.or_else(|| wall_spot(c, living, 1, 2, seed ^ 7)) {
                for (i, &(x, z)) in cells.iter().enumerate() {
                    if i == 0 {
                        c.put_with(x, 1, z, facing_block(FURNACE, n));
                    } else {
                        c.put(x, 1, z, tile);
                    }
                    for dy in 2..=(c.headroom() - 1).clamp(2, 3) {
                        c.put(x, dy, z, tile);
                    }
                }
            }
        }
        Some("open_hearth") if c.headroom() >= 3 => {
            c.focus(living);
            // Out of the ways through the room; cold, or it burns who walks over it.
            let spot = room_floor(c, living)
                .into_iter()
                .filter(|&(x, z)| {
                    c.is_free(x, z)
                        && DIRS
                            .iter()
                            .all(|d| c.is_free(x + d.0, z + d.1) && c.floor_cell(x + d.0, z + d.1))
                })
                .min_by_key(|&(x, z)| mix(x, z, seed));
            if let Some((x, z)) = spot {
                c.put_with(
                    x,
                    1,
                    z,
                    cached_prop_block(
                        CAMPFIRE,
                        &[
                            ("lit", "false"),
                            ("signal_fire", "false"),
                            ("facing", "north"),
                            ("waterlogged", "false"),
                        ],
                    ),
                );
            }
        }
        _ => {}
    }
}

/// A radiator on the wall under a window, two wide where the window is.
fn radiator(c: &mut Canvas, room: u16) {
    c.focus(room);
    for run in runs(c, room) {
        let under: Vec<(i32, i32)> = run
            .cells
            .iter()
            .copied()
            .filter(|&(x, z)| {
                c.is_free(x, z)
                    && glass_behind(c, x, z, run.n, 2)
                    && !glass_behind(c, x, z, run.n, 1)
            })
            .take(2)
            .collect();
        if under.is_empty() {
            continue;
        }
        for (x, z) in under {
            c.put_with(x, 1, z, open_trapdoor(IRON_TRAPDOOR, run.n));
        }
        return;
    }
    // With glass down to the floor it hangs on another wall.
    if let Some((cells, n)) = wall_spot(c, room, 1, 1, 0x4AD1) {
        let (x, z) = cells[0];
        c.put_with(x, 1, z, open_trapdoor(IRON_TRAPDOOR, n));
    }
}

/// Lays the region's floor over the living rooms and bedrooms of a home, and its rug. Returns whether
/// the kit's own floor now lies in all of them, and whether in the living room.
pub(super) fn floors(
    c: &mut Canvas,
    zone: u16,
    rooms: &[(u16, Room)],
    ctx: &FloorCtx,
) -> (bool, bool) {
    let Some((look, seed)) = own(c, zone, ctx) else {
        return (false, false);
    };
    let carpet = |b: Block| b.name().ends_with("_carpet");
    let wanted = look.block(Field::RoomsFloor).filter(|&b| b != AIR);
    #[cfg(test)]
    let wanted = (word(&look, Field::RoomsFloor) == Some("carpet"))
        .then_some(RED_CARPET)
        .or(wanted);
    let warm = (word(&look, Field::RoomsHeating) == Some("warm_floor")).then_some(PALE_OAK_PLANKS);
    let dry = std::iter::once(zone).chain(
        rooms
            .iter()
            .filter(|r| !matches!(r.1, Room::Bath | Room::Kitchen))
            .map(|r| r.0),
    );
    if let Some(floor) = wanted.or(warm) {
        for room in dry.collect::<Vec<_>>() {
            c.focus(room);
            for (x, z) in room_floor(c, room) {
                if carpet(floor) {
                    c.cover(x, z, floor);
                } else if ctx.ground {
                    c.floor(x, z, floor);
                }
            }
        }
    }
    c.focus(zone);
    let habits = Habits::of(&look, seed);
    let mats = habits.has("tatami") && ctx.ground;
    let own = ctx.ground
        && (warm.is_some() || wanted.is_some_and(|b| !b.name().ends_with("_planks") && !carpet(b)));
    if mats {
        // Straw gold with dark edges.
        for (x, z) in room_floor(c, zone) {
            c.floor(x, z, END_STONE_BRICKS);
        }
    }
    // Upstairs the middle is under carpet as it is.
    if habits.has("rugs") && ctx.ground {
        let open = |c: &Canvas, x: i32, z: i32| c.zone_of(x, z) == zone && c.floor_cell(x, z);
        let rug = pick(&[RED_CARPET, RED_CARPET, GREEN_CARPET, CYAN_CARPET], seed);
        let middle: Vec<(i32, i32)> = room_floor(c, zone)
            .into_iter()
            .filter(|&(x, z)| DIRS.iter().all(|d| open(c, x + d.0, z + d.1)))
            .collect();
        let Some(&(mx, mz)) = middle.get(middle.len() / 2) else {
            return (own, mats);
        };
        let (rx, rz) = if c.bounds(zone).is_some_and(|b| b.long_x()) {
            (2, 1)
        } else {
            (1, 2)
        };
        for (x, z) in middle {
            if (x - mx).abs() <= rx && (z - mz).abs() <= rz {
                c.cover(x, z, rug);
            }
        }
    }
    (own, mats)
}

#[cfg(test)]
mod tests {
    use super::super::regional_stairs::tests::{tour, turned, Tour, TAG};
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;

    thread_local! {
        /// Words the tests put in place of the kit's.
        pub(super) static FORCED: RefCell<HashMap<usize, &'static str>> = RefCell::default();
    }

    fn with(words: &[(Field, &'static str)], w: i32, d: i32, tags: &[(&str, &str)]) -> Tour {
        let words = words.iter().map(|&(f, w)| (f as usize, w)).collect();
        FORCED.with(|f| f.replace(words));
        let mut tags = tags.to_vec();
        tags.push(TAG);
        let t = tour(&turned(77, w, d, 0.0, &tags));
        FORCED.with(|f| f.take());
        t
    }

    const HOUSE: [(&str, &str); 2] = [("building", "detached"), ("building:levels", "2")];
    const FLATS: [(&str, &str); 2] = [("building", "apartments"), ("building:levels", "4")];

    /// Every storey and every room of a house can still be walked to.
    fn open(what: &str, t: &Tour) {
        assert!(
            t.storeys > 0 && t.reached == t.storeys,
            "{what}: {}",
            t.note
        );
        assert_eq!(t.doors.0, t.doors.1, "{what}: a door out of reach");
    }

    #[test]
    fn each_heating_stands_in_a_house_and_leaves_its_ways_free() {
        for (kind, piece) in [
            ("none", ""),
            ("radiator", "iron_trapdoor"),
            ("iron_stove", "blast_furnace"),
            ("tiled_stove", "furnace"),
            ("fireplace", "campfire"),
            ("open_hearth", "campfire"),
            ("air_conditioner", "smooth_quartz_slab"),
            ("warm_floor", "pale_oak_planks"),
        ] {
            let mut stands = 0;
            for (w, d) in [(14, 11), (12, 9), (10, 9), (16, 12), (13, 10)] {
                let t = with(&[(Field::RoomsHeating, kind)], w, d, &HOUSE);
                open(kind, &t);
                stands += usize::from(piece.is_empty() || t.blocks.contains_key(piece));
            }
            assert!(stands >= 2, "{kind} in {stands} of 5 houses");
        }
    }

    #[test]
    fn each_habit_leaves_the_ways_free() {
        for habit in [
            "rugs",
            "dining_table",
            "display_cabinet",
            "floor_seating",
            "wall_benches",
            "bookshelves",
            "hammock",
            "shoe_place",
            "low_table",
            "wall_shrine",
            "icon_corner",
            "tatami",
        ] {
            for (w, d) in [(14, 11), (10, 9)] {
                open(habit, &with(&[(Field::RoomsHabits, habit)], w, d, &HOUSE));
            }
        }
    }

    #[test]
    fn a_carpet_from_wall_to_wall_leaves_the_furniture() {
        for (w, d) in [(14, 11), (12, 9), (10, 9), (16, 12)] {
            let plan = (Field::RoomsPlan, "open_plan");
            let seats = |words: &[_]| {
                let t = with(words, w, d, &HOUSE);
                open("carpet", &t);
                let stairs = t.blocks.iter().filter(|b| b.0.ends_with("_stairs"));
                stairs.map(|b| *b.1).sum::<usize>()
            };
            let carpet = seats(&[plan, (Field::RoomsFloor, "carpet")]);
            assert_eq!(carpet, seats(&[plan]), "{w} x {d}");
        }
    }

    #[test]
    fn each_plan_joins_all_its_rooms() {
        for plan in [
            "flats_off_stair",
            "flats_off_corridor",
            "rooms_off_hall",
            "one_room",
            "through_rooms",
            "round_yard",
            "open_plan",
            "central_hall",
        ] {
            for (w, d) in [(14, 11), (8, 16), (18, 12)] {
                open(plan, &with(&[(Field::RoomsPlan, plan)], w, d, &HOUSE));
            }
            for (w, d) in [(18, 13), (40, 13), (30, 12)] {
                open(plan, &with(&[(Field::RoomsPlan, plan)], w, d, &FLATS));
            }
        }
    }

    #[test]
    fn a_fire_burns_only_between_its_stones() {
        let t = with(&[(Field::RoomsHeating, "open_hearth")], 14, 11, &HOUSE);
        assert!(t.blocks.contains_key("campfire"));
        // Both its sides and its top are shut, so nobody walks into it.
        let fires: Vec<usize> = [(14, 11), (12, 9), (10, 9), (16, 12)]
            .iter()
            .map(|&(w, d)| with(&[(Field::RoomsHeating, "fireplace")], w, d, &HOUSE))
            .map(|t| t.blocks.get("campfire").copied().unwrap_or(0))
            .collect();
        assert!(
            fires.iter().all(|&n| n <= 1) && fires.contains(&1),
            "{fires:?}"
        );
    }
}

#[cfg(test)]
mod block_tests {
    #[test]
    fn halls_too_close_for_flats_between_them_are_refused() {
        assert!(super::block_cuts(&[(25, 29)], 0, 45, 11).is_none());
        assert!(super::block_cuts(&[(13, 17)], 0, 30, 11).is_some());
        assert!(super::block_cuts(&[(3, 9), (32, 38), (40, 46), (53, 58)], 0, 62, 11).is_none());
    }
}
