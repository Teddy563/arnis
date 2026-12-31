//! Town halls, schools and hospitals with `--regional-style on`: a hall with the stair at the
//! street door, one straight corridor off it, and rooms one knows by what stands in them.

use super::canvas::{facing_block, mix, seat, top_slab, Canvas};
use super::finish::{lay, Floor};
use super::*;
use std::collections::HashMap;

/// The wall's foot, washable or panelled, and the doors a public building is known by.
const SCHOOL: Paint = (GREEN_CONCRETE, (OAK_DOOR, OAK_DOOR_UPPER));
const HOSPITAL: Paint = (PRISMARINE_BRICKS, (BIRCH_DOOR, BIRCH_DOOR));
const TOWN_HALL: Paint = (DARK_OAK_PLANKS, (DARK_OAK_DOOR_LOWER, DARK_OAK_DOOR_UPPER));
type Paint = (Block, (Block, Block));

/// `split_corridor`, the walls and doors as the use of the building has them.
pub(super) fn split(
    c: &mut Canvas,
    zone: u16,
    use_: Use,
    ctx: &FloorCtx,
    (len, depth): (i32, i32),
) -> Option<canvas::Corridor> {
    let shared = (c.partition, c.base, c.leaf);
    if ctx.look.is_some() {
        let (foot, leaf) = match use_ {
            Use::School => SCHOOL,
            Use::Hospital | Use::Clinic => HOSPITAL,
            _ => TOWN_HALL,
        };
        (c.partition, c.base, c.leaf) = (WHITE_CONCRETE, Some(foot), leaf);
    }
    let split = c.split_corridor(zone, len, depth);
    (c.partition, c.base, c.leaf) = shared;
    split
}

/// Depth of the offices along a town hall's corridor.
pub(super) const OFFICE: i32 = 5;

pub(super) fn is_town_hall(tags: &HashMap<String, String>) -> bool {
    ["amenity", "building", "arnis:outline:amenity"]
        .iter()
        .any(|k| tags.get(*k).is_some_and(|v| v == "townhall"))
}

/// The stair hall and corridor in marble with a runner, offices with a counter below and the
/// council's room at the top.
pub(super) fn town_hall(c: &mut Canvas, zone: u16, ctx: &FloorCtx) -> bool {
    if ctx.look.is_none() || !is_town_hall(ctx.tags) {
        return false;
    }
    let Some(split) = split(c, zone, Use::Office, ctx, (7, OFFICE)) else {
        return false;
    };
    let top = ctx.floors > 1 && ctx.floor + 1 == ctx.floors;
    let council = split.rooms.iter().copied().filter(|_| top);
    let council = council.max_by_key(|&r| (c.area(r), r));
    for &room in &split.rooms {
        if Some(room) == council {
            chamber(c, room, ctx);
        } else {
            office(c, room, ctx);
        }
    }
    hall(c, split.hall);
    c.focus(zone);
    true
}

fn hall(c: &mut Canvas, zone: u16) {
    c.focus(zone);
    for ((x, z), n) in c.wall_cells(zone) {
        let along = if n.0 == 0 { x } else { z };
        if c.headroom() >= 3 && along.rem_euclid(6) == 0 && !c.window_behind(x, z, n) {
            let flag = cached_prop_block(RED_WALL_BANNER, &[("facing", canvas::facing(n))]);
            c.put_with(x, 3, z, flag);
        } else if along.rem_euclid(6) == 3 {
            c.put(
                x,
                1,
                z,
                if along.rem_euclid(12) == 3 {
                    AZALEA
                } else {
                    POLISHED_ANDESITE
                },
            );
        }
    }
    lay(c, zone, Floor::Checker(POLISHED_DIORITE, POLISHED_ANDESITE));
}

/// A desk facing the door with a chair either side, files along the back wall.
fn office(c: &mut Canvas, zone: u16, ctx: &FloorCtx) {
    c.focus(zone);
    let Some(f) = c.frame(zone) else {
        return;
    };
    let mid = f.width / 2;
    for u in mid - 1..=mid + 1 {
        let (x, z) = f.world(u, 2);
        c.put_with(x, 1, z, top_slab(ctx.wood.slab));
    }
    for (v, look) in [(3, f.front()), (1, f.back())] {
        let (x, z) = f.world(mid, v);
        c.put_with(x, 1, z, seat(ctx.wood.stairs, look));
    }
    for ((x, z), n) in c.wall_cells(zone) {
        if n == f.front() {
            let h = mix(x, z, ctx.seed);
            c.put_with(x, 1, z, book_shelf(n, h));
        }
    }
    plant(c, &f, 0, 1, ctx.seed);
}

/// Rows of seats towards the table of the mayor, a flag behind it.
fn chamber(c: &mut Canvas, zone: u16, ctx: &FloorCtx) {
    c.focus(zone);
    let Some(f) = c.long_frame(zone) else {
        return;
    };
    let (mid, back) = (f.width / 2, f.depth - 1);
    for u in 1..f.width - 1 {
        let (x, z) = f.world(u, back - 1);
        c.put_with(x, 1, z, top_slab(ctx.wood.slab));
        let (x, z) = f.world(u, back);
        c.put_with(x, 1, z, seat(ctx.wood.stairs, f.front()));
    }
    let (x, z) = f.world(mid, back);
    let flag = cached_prop_block(RED_WALL_BANNER, &[("facing", canvas::facing(f.front()))]);
    c.put_with(x, 3, z, flag);
    for v in (2..back - 3).step_by(2) {
        for u in (1..f.width - 1).filter(|&u| u != mid) {
            let (x, z) = f.world(u, v);
            c.put_with(x, 1, z, seat(ctx.wood.stairs, f.back()));
        }
    }
    lay(c, zone, Floor::Carpet(RED_CARPET));
}

/// Pegs over the benches of a school's corridor, and a hatch for the nurses in a hospital's.
pub(super) fn pegs(c: &mut Canvas, zone: u16) {
    for ((x, z), n) in c.wall_cells(zone) {
        if (x + z).rem_euclid(2) == 0 && !c.window_behind(x, z, n) {
            let peg = cached_prop_block(TRIPWIRE_HOOK, &[("facing", canvas::facing(n))]);
            c.put_with(x, 2, z, peg);
        }
    }
}

/// The teachers' room: one long table, shelves and a pot for tea.
pub(super) fn staff_room(c: &mut Canvas, zone: u16, ctx: &FloorCtx) {
    c.focus(zone);
    let Some(f) = c.long_frame(zone) else {
        return;
    };
    for v in 2..f.depth - 2 {
        table_set(c, &f, f.width / 2, v, ctx.wood, &[(-1, 0), (1, 0)]);
    }
    for ((x, z), n) in c.wall_cells(zone) {
        let h = mix(x, z, ctx.seed);
        match h % 4 {
            0 => c.put_with(x, 1, z, book_shelf(n, h)),
            1 => c.put_with(x, 1, z, facing_block(BARREL, n)),
            _ => false,
        };
    }
}

/// Beds with their heads to the side walls and a curtain between one and the next, a cabinet
/// at each head and a basin by the door.
pub(super) fn ward(c: &mut Canvas, zone: u16) {
    c.focus(zone);
    let Some(f) = c.frame(zone) else {
        return;
    };
    for ((x, z), n) in c.wall_cells(zone) {
        let v = f.local(x, z).1;
        if n == f.back() || n == f.front() || v < 1 {
            continue;
        }
        match v % 3 {
            1 => {
                canvas::bed(c, (x + n.0, z + n.1), (-n.0, -n.1), WHITE_BED);
            }
            2 => {
                if c.put(x, 1, z, BARREL) {
                    c.put(x, 2, z, POTTED_RED_TULIP);
                }
            }
            _ => {
                for k in 1..=c.headroom().min(2) {
                    c.put(x, k, z, LIGHT_BLUE_STAINED_GLASS_PANE);
                }
            }
        }
    }
    let (x, z) = f.world(f.width / 2 + 1, 0);
    c.put(x, 1, z, WATER_CAULDRON);
}

#[cfg(test)]
mod tests {
    use super::super::regional_stairs::tests::{tour, turned, TAG};

    #[test]
    fn every_room_of_a_public_building_is_walked_to() {
        for (tag, piece) in [
            (("amenity", "townhall"), "red_wall_banner"),
            (("amenity", "school"), "tripwire_hook"),
            (("amenity", "hospital"), "light_blue_stained_glass_pane"),
            (("amenity", "library"), "bookshelf"),
        ] {
            for (w, d) in [(34, 18), (26, 16), (48, 20)] {
                let tags = [("building", "yes"), ("building:levels", "3"), tag, TAG];
                let t = tour(&turned(77, w, d, 0.0, &tags));
                assert!(
                    t.storeys > 0 && t.reached == t.storeys,
                    "{tag:?}: {}",
                    t.note
                );
                assert_eq!(t.doors.0, t.doors.1, "{tag:?} {w}x{d}: a door out of reach");
                assert!(t.blocks.contains_key(piece), "{tag:?} {w}x{d}: no {piece}");
            }
        }
    }
}
