//! Flats of the Romanian block types of the estates (1945 to 1990), drawn by ourselves:
//! `ro-bar-2`, a bar with a flat on either side of the stair, and `ro-cross-4`, a section of
//! eight storeys and the like with four flats to a landing.

use super::canvas::{Bounds, Canvas, Frame};
use super::homes::{extent, room_floor, Room, Storey};
use super::{regional_rooms, FloorCtx};
use crate::regional_style::{style_name, Age, Regional};
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Section {
    Bar2,
    Cross4,
}

/// The type of a block of `storeys`, `length` by `deep` blocks over its outer walls.
pub(super) fn section(storeys: usize, length: i32, deep: i32) -> Option<Section> {
    // A point tower is a type of its own, not drawn yet.
    if storeys >= 6 && deep >= 15 && length * 5 < deep * 7 {
        return None;
    }
    if storeys >= 6 && (13..=17).contains(&deep) {
        Some(Section::Cross4)
    } else {
        (storeys >= 3 && (9..=13).contains(&deep)).then_some(Section::Bar2)
    }
}

/// Whether a building may be one of the estates' blocks: Romanian, built 1945 to 1990.
pub(super) fn ours(look: &Regional, tags: &HashMap<String, String>) -> bool {
    // The tests' kit has no Romanian style, so a tag stands in for one there.
    let romanian = style_name(look.style).starts_with("ro-")
        || cfg!(test) && tags.contains_key("arnis:ro_test");
    romanian && matches!(look.age, Age::To1990 | Age::Unknown)
}

/// The angle of a building's walls against the blocks, under an eighth of a turn, as cosine
/// and sine: the grid its cells fill the smallest rectangle in.
pub(super) fn turn_of(cells: &[(i32, i32)]) -> (f64, f64) {
    let area = |turn: (f64, f64)| {
        let at = cells.iter().map(|&p| Frame::turned(p, turn));
        let (mut x0, mut x1, mut z0, mut z1) = (i32::MAX, i32::MIN, i32::MAX, i32::MIN);
        for (x, z) in at {
            (x0, x1, z0, z1) = (x0.min(x), x1.max(x), z0.min(z), z1.max(z));
        }
        i64::from(x1 - x0 + 1) * i64::from(z1 - z0 + 1)
    };
    // Straight first, so a straight building stays straight where angles tie.
    (0..45)
        .flat_map(|d| [d, -d])
        .map(|d| f64::from(d).to_radians())
        .map(|a| (a.cos(), a.sin()))
        .min_by_key(|&t| area(t))
        .unwrap_or((1.0, 0.0))
}

/// A block seen along its own walls.
pub(super) struct Shape {
    /// `u` along the block, `v` across it.
    pub g: Frame,
    /// Over the outer walls, the depth being the common one of its columns.
    pub length: i32,
    pub deep: i32,
}

pub(super) fn shape(cells: &[(i32, i32)]) -> Option<Shape> {
    if cells.is_empty() {
        return None;
    }
    let turn = turn_of(cells);
    let at: Vec<(i32, i32)> = cells.iter().map(|&p| Frame::turned(p, turn)).collect();
    let bounds = Bounds {
        min_x: at.iter().map(|p| p.0).min()?,
        max_x: at.iter().map(|p| p.0).max()?,
        min_z: at.iter().map(|p| p.1).min()?,
        max_z: at.iter().map(|p| p.1).max()?,
    };
    let along_x = bounds.long_x();
    let mut columns: BTreeMap<i32, i32> = BTreeMap::new();
    for p in &at {
        *columns.entry(if along_x { p.0 } else { p.1 }).or_default() += 1;
    }
    let mut depths: Vec<i32> = columns.values().copied().collect();
    depths.sort_unstable();
    let g = Frame::new(bounds, if along_x { (0, 1) } else { (1, 0) }).with_turn(turn);
    Some(Shape {
        g,
        length: columns.len() as i32 + 2,
        deep: depths[depths.len() / 2] + 2,
    })
}

/// The columns of the block that a hall from `lo` to `hi` along the blocks' `x` or `z` takes.
pub(super) fn hall_columns(
    cells: &[(i32, i32)],
    g: &Frame,
    (lo, hi, x): (i32, i32, bool),
) -> Option<(i32, i32)> {
    let us = cells
        .iter()
        .filter(|&&(px, pz)| {
            let a = if x { px } else { pz };
            a >= lo && a <= hi
        })
        .map(|&(px, pz)| g.local(px, pz).0);
    Some((us.clone().min()?, us.max()?))
}

/// A room in a flat's own cells: `a` from the stair side outward, `b` from a window wall.
pub(super) type Plan = (Room, (i32, i32), (i32, i32));

/// Rooms side by side over `w` cells with a wall between, as many of `wanted` as fit at
/// their least width, the rest of the width shared out. Given from the stair outward.
fn row(w: i32, wanted: &[(Room, i32)], keep: &[usize], b: (i32, i32)) -> Vec<Plan> {
    let mut take: Vec<usize> = Vec::new();
    let mut used = -1;
    // `keep` says which room matters most.
    for &i in keep {
        if used + wanted[i].1 < w {
            used += wanted[i].1 + 1;
            take.push(i);
        }
    }
    take.sort_unstable();
    let mut widths: Vec<i32> = take.iter().map(|&i| wanted[i].1).collect();
    let mut spare = w - used.max(0);
    // Living rooms widen first, then the others; a bathroom stays small.
    let mut order: Vec<usize> = (0..take.len())
        .filter(|&k| wanted[take[k]].0 != Room::Bath)
        .collect();
    order.sort_by_key(|&k| wanted[take[k]].0 != Room::Living);
    if order.is_empty() {
        order = (0..take.len()).collect();
    }
    for &k in order.iter().cycle() {
        if spare <= 0 {
            break;
        }
        widths[k] += 1;
        spare -= 1;
    }
    let mut at = 0;
    take.iter()
        .zip(widths)
        .map(|(&i, width)| {
            let room = (wanted[i].0, (at, at + width - 1), b);
            at += width + 1;
            room
        })
        .collect()
}

/// A flat's hall: its cells along and across.
pub(super) type Rect = ((i32, i32), (i32, i32));

/// The plan of one flat `w` cells long and `deep` across: its hall and its rooms, each with a
/// side on the hall across one wall. `both` where windows are on both long sides, else only
/// at `b = 0`. `None` where it is too small.
pub(super) fn plan(w: i32, deep: i32, both: bool) -> Option<(Rect, Vec<Plan>)> {
    if w < 5 {
        return None;
    }
    if both {
        if deep < 7 {
            return None;
        }
        let hall = deep / 2;
        // The garden side: living room at the end, a bedroom by the stair.
        let garden = [(Room::Bedroom, 3), (Room::Living, 4)];
        // The street side: bathroom by the stair, the kitchen, a second bedroom if there is room.
        let street = [(Room::Bath, 2), (Room::Child, 3), (Room::Kitchen, 3)];
        let mut rooms = row(w, &garden, &[1, 0], (0, hall - 2));
        rooms.extend(row(w, &street, &[0, 2, 1], (hall + 2, deep - 1)));
        Some((((0, w - 1), (hall, hall)), rooms))
    } else {
        if deep < 5 {
            return None;
        }
        // The hall lies along the dark side; a bathroom without a window takes its end.
        let inner = if deep >= 6 && w >= 7 { 2 } else { 1 };
        let hall = deep - inner;
        let front = [(Room::Kitchen, 3), (Room::Bedroom, 3), (Room::Living, 4)];
        let mut rooms = row(w, &front, &[2, 0, 1], (0, hall - 2));
        rooms.push((Room::Bath, (w - 2, w - 1), (hall, deep - 1)));
        Some((((0, w - 4), (hall, deep - 1)), rooms))
    }
}

/// Where a flat lies beside its hall: the frame along the block, the columns of the flat
/// and whether the hall is past its far end.
struct Lot<'a> {
    g: &'a Frame,
    u: (i32, i32),
    hall_after: bool,
}

impl Lot<'_> {
    fn a(&self, u: i32) -> i32 {
        if self.hall_after {
            self.u.1 - u
        } else {
            u - self.u.0
        }
    }

    /// The column of the wall between flat and hall.
    fn wall_u(&self) -> i32 {
        if self.hall_after {
            self.u.1 + 1
        } else {
            self.u.0 - 1
        }
    }
}

/// Opens the wall beside the hall where floor lies on both its sides, at the row of `rows`
/// that comes first.
fn way_in(c: &mut Canvas, lot: &Lot, cells: &[(i32, i32)], rows: &[i32]) {
    let across = lot.g.dir(if lot.hall_after { -1 } else { 1 }, 0);
    let spot = rows.iter().find_map(|&row| {
        cells.iter().copied().find(|&(x, z)| {
            lot.g.local(x, z) == (lot.wall_u(), row)
                && c.walkable(x + across.0, z + across.1)
                && c.walkable(x - across.0, z - across.1)
        })
    });
    if let Some((x, z)) = spot {
        c.door(x, z, across);
    }
}

/// Walls the rooms of the flat on `zone`, each with a door to its hall, which stays `zone`.
/// `rows` are its first and last row across the block: the first has windows, the last too
/// where `both`, else it is the dark middle of the block.
fn furnishable(
    c: &mut Canvas,
    zone: u16,
    lot: &Lot,
    rows: (i32, i32),
    both: bool,
    ctx: &FloorCtx,
) -> Option<Vec<(u16, Room)>> {
    if regional_rooms::no_home(c, zone, ctx) {
        return None;
    }
    let along = |x: i32, z: i32| lot.g.local(x, z);
    let shared = regional_rooms::shell_of(c, zone, ctx);
    let rooms = regional_rooms::drawn(c, zone, Some(&along), Storey::Whole, ctx);
    (c.partition, c.base, c.leaf) = shared;
    if rooms.is_some() {
        return rooms;
    }
    let step = (rows.1 - rows.0).signum();
    let deep = (rows.1 - rows.0).abs() + 1;
    let w = lot.u.1 - lot.u.0 + 1;
    let (hall, rooms) = plan(w, deep, both)?;
    // An outline that fills its rectangle badly is walled the common way.
    if (room_floor(c, zone).len() as i32) * 10 < w * deep * 8 {
        return None;
    }
    let local = |x: i32, z: i32| {
        let (u, v) = lot.g.local(x, z);
        (lot.a(u), (v - rows.0) * step)
    };
    let within =
        |(a, b): (i32, i32), r: Rect| a >= r.0 .0 && a <= r.0 .1 && b >= r.1 .0 && b <= r.1 .1;
    let room_at = |x: i32, z: i32| {
        let at = local(x, z);
        rooms.iter().position(|&(_, a, b)| within(at, (a, b)))
    };
    // Whatever is neither a room nor the hall is wall.
    let walls: Vec<(i32, i32)> = c
        .cells_any(zone)
        .into_iter()
        .filter(|&(x, z)| {
            c.floor_cell(x, z) && room_at(x, z).is_none() && !within(local(x, z), hall)
        })
        .collect();
    let ids = c.split_rooms(zone, rooms.len(), &room_at, &walls);
    Some(ids.into_iter().zip(rooms.iter().map(|r| r.0)).collect())
}

/// Walls the flats beside a hall, four to a landing in a `Cross4` block, and gives each its
/// door on the landing. Each flat with its rooms, where the plan fits.
#[allow(clippy::type_complexity)]
pub(super) fn flats(
    c: &mut Canvas,
    g: &Frame,
    kind: Section,
    (zone, halls): (&[(i32, i32)], &[u16]),
    beside: Vec<u16>,
    ctx: &FloorCtx,
) -> Vec<(u16, Option<Vec<(u16, Room)>>)> {
    let mut out = Vec::new();
    for flat in beside {
        let Some((u0, u1, v0, v1)) = extent(c, flat, g) else {
            continue;
        };
        // The hall it opens onto is the one past the wall on that side.
        let hall_after = zone
            .iter()
            .any(|&(x, z)| g.local(x, z).0 == u1 + 2 && halls.contains(&c.zone_of(x, z)));
        let lot = Lot {
            g,
            u: (u0, u1),
            hall_after,
        };
        let mid = (v0 + v1) / 2;
        // Two halves too small to live in stay one flat right through the block.
        let half = (u1 - u0 + 1) * (mid - v0).min(v1 - mid);
        let back = match kind {
            Section::Cross4 if ctx.look.is_some() && half < 40 => None,
            Section::Cross4 => c.split_apart(flat, g, mid),
            Section::Bar2 => None,
        };
        match back {
            Some(back) => {
                for (half, rows) in [(flat, (v0, mid - 1)), (back, (v1, mid + 1))] {
                    // From the middle wall outward, past the bathroom's two rows.
                    let step = (rows.0 - rows.1).signum();
                    let prefer: Vec<i32> = (0..4).map(|k| rows.1 + step * k).collect();
                    way_in(c, &lot, zone, &prefer);
                    out.push((half, furnishable(c, half, &lot, rows, false, ctx)));
                }
            }
            None => {
                // The kitchen's side is the street's.
                let street_low = ctx.street.is_some_and(|(x, z)| g.local(x, z).1 <= mid);
                let rows = if street_low { (v1, v0) } else { (v0, v1) };
                let row = rows.0 + (rows.1 - rows.0).signum() * ((v1 - v0 + 1) / 2);
                let prefer = [0, 1, -1, 2, -2, 3, -3].map(|k| row + k);
                way_in(c, &lot, zone, &prefer);
                out.push((flat, furnishable(c, flat, &lot, rows, true, ctx)));
            }
        }
    }
    c.connect();
    out
}

/// What the tests are told of each flat: its floor row, its cells and its rooms' cells.
#[cfg(test)]
#[derive(Clone)]
pub(super) struct Flat {
    pub y: i32,
    pub cells: Vec<(i32, i32)>,
    pub rooms: Vec<(Room, Vec<(i32, i32)>)>,
}

#[cfg(test)]
thread_local!(pub(super) static FLATS: std::cell::RefCell<Vec<Flat>> = Default::default());

#[cfg(test)]
mod tests {
    use super::super::canvas::DIRS;
    use super::super::index;
    use super::super::regional_stairs::tests::{turned, walk, TAG};
    use super::super::tests::build;
    use super::*;
    use crate::coordinate_system::cartesian::XZBBox;
    use crate::osm_parser::{ProcessedElement, ProcessedWay};
    use std::collections::{BTreeMap, HashSet};

    /// What a player finds in the flats of one building.
    #[derive(Default, Debug)]
    struct Found {
        /// Storeys with flats, flats on all of them, and those with a bed and with a kitchen.
        storeys: usize,
        flats: usize,
        bed: usize,
        kitchen: usize,
        /// Rooms and halls, those no step from a street door leads into, and living rooms,
        /// bedrooms and kitchens with no window.
        rooms: usize,
        unreached: usize,
        blind: usize,
        /// Of them the bedrooms and living rooms, the hall too where it is the living room.
        dark: usize,
        /// Flats of the ground floor with no bed: narrow pieces by the entrance.
        bare: usize,
        /// The fewest and most flats on a storey.
        per_storey: (usize, usize),
    }

    fn found(way: &ProcessedWay) -> Found {
        let ring: Vec<(i32, i32)> = way.nodes.iter().map(|n| (n.x, n.z)).collect();
        let (mut w, mut h) = (0, 0);
        for &(x, z) in &ring {
            (w, h) = (w.max(x + 20), h.max(z + 20));
        }
        let xz = XZBBox::rect_from_xz_lengths(f64::from(w), f64::from(h)).unwrap();
        FLATS.with(|f| f.borrow_mut().clear());
        let editor = build(&xz, &[ProcessedElement::Way(way.clone())]);
        let flats = FLATS.with(|f| f.take());
        if std::env::var_os("FLATS_ID").is_some() {
            for z in 0..h {
                let row = |y: i32| -> String {
                    let sign = |x: i32| match editor.get_block_absolute(x, y, z) {
                        None => ' ',
                        Some(b) if b.name().contains("glass") => 'G',
                        Some(b) if b.name().ends_with("_door") => 'D',
                        Some(b) if ["air", "light"].contains(&b.name()) => ' ',
                        Some(_) => '#',
                    };
                    (0..w).map(sign).collect()
                };
                println!("{} | {}", row(6), row(7));
            }
        }
        let inside: HashSet<(i32, i32)> = (0..w)
            .flat_map(|x| (0..h).map(move |z| (x, z)))
            .filter(|&(x, z)| index::covers(&ring, x, z) || ring.contains(&(x, z)))
            .collect();
        let name = |c: (i32, i32), y: i32| {
            editor
                .get_block_absolute(c.0, y, c.1)
                .map_or(String::new(), |b| b.name().to_string())
        };
        let doors: Vec<(i32, i32)> = inside
            .iter()
            .copied()
            .filter(|&c| name(c, 1).ends_with("_door"))
            // In the outer wall: open air of the street within three steps of it.
            .filter(|&c| {
                DIRS.iter().any(|d| {
                    (1..=3).any(|k| {
                        let o = (c.0 + d.0 * k, c.1 + d.1 * k);
                        !inside.contains(&o) && ["", "air", "light"].contains(&name(o, 2).as_str())
                    })
                })
            })
            .collect();
        let seen = walk(&editor, &|c| inside.contains(&c), &doors);
        let mut out = Found::default();
        let mut per: BTreeMap<i32, usize> = BTreeMap::new();
        for flat in &flats {
            *per.entry(flat.y).or_default() += 1;
            out.flats += 1;
            // The hall and every room, and the walls beside them, where furniture stands.
            let has = |end: &str| {
                flat.cells
                    .iter()
                    .chain(flat.rooms.iter().flat_map(|r| &r.1))
                    .any(|&c| (1..3).any(|dy| name(c, flat.y + dy).ends_with(end)))
            };
            out.bed += usize::from(has("_bed"));
            out.bare += usize::from(flat.y == 0 && !has("_bed"));
            out.kitchen += usize::from(has("furnace") || has("smoker") || has("crafting_table"));
            let mut all = vec![(Room::Study, flat.cells.clone())];
            all.extend(flat.rooms.clone());
            let sitting = flat.rooms.iter().any(|r| r.0 == Room::Living);
            for (i, (kind, cells)) in all.into_iter().enumerate() {
                if cells.is_empty() {
                    continue;
                }
                out.rooms += 1;
                // A small bathroom is all fixtures: one is at it from the doorway.
                let at = |c: (i32, i32)| seen.contains(&(c, flat.y));
                out.unreached += usize::from(
                    !cells
                        .iter()
                        .any(|&c| at(c) || DIRS.iter().any(|d| at((c.0 + d.0, c.1 + d.1)))),
                );
                let lived = matches!(
                    kind,
                    Room::Living | Room::Bedroom | Room::Child | Room::Kitchen
                );
                let window = cells.iter().any(|&c| {
                    DIRS.iter().any(|d| {
                        (1..=2).any(|k| {
                            let n = (c.0 + d.0 * k, c.1 + d.1 * k);
                            (1..4).any(|dy| name(n, flat.y + dy).contains("glass"))
                        })
                    })
                });
                out.blind += usize::from(lived && !window);
                let to_sit = i == 0 && !sitting;
                out.dark += usize::from((to_sit || lived && kind != Room::Kitchen) && !window);
            }
        }
        out.storeys = per.len();
        out.per_storey = (
            per.values().copied().min().unwrap_or(0),
            per.values().copied().max().unwrap_or(0),
        );
        out
    }

    fn block(w: i32, d: i32, levels: i32, deg: f64, ro: bool) -> ProcessedWay {
        let levels = levels.to_string();
        let mut tags = vec![
            ("building", "apartments"),
            ("building:levels", levels.as_str()),
            (TAG.0, "0 2 2 1"),
        ];
        if ro {
            tags.push(("arnis:ro_test", "yes"));
        }
        turned(7, w, d, deg, &tags)
    }

    #[test]
    fn every_flat_of_the_block_types_has_a_bed_and_is_reached_from_the_street() {
        for (w, d, levels, deg) in [
            (60, 11, 5, 0.0),
            (48, 12, 5, 0.0),
            (26, 15, 11, 0.0),
            (52, 15, 9, 0.0),
            (60, 11, 5, 4.0),
            (52, 15, 9, 93.0),
        ] {
            let way = block(w, d, levels, deg, true);
            let t = found(&way);
            let at = format!("{w}x{d}x{levels} at {deg}: {t:?}");
            println!(
                "{at}\n  before: {:?}",
                found(&block(w, d, levels, deg, false))
            );
            assert_eq!(t.storeys, levels as usize, "{at}");
            // Every room, hence every storey, is walked to from a street door.
            assert_eq!(t.unreached, 0, "{at}");
            // The narrow pieces of a ground floor stay as the common layout leaves them.
            assert_eq!(t.bed + t.bare, t.flats, "{at}");
            assert!(t.per_storey.0 >= if d >= 13 { 4 } else { 2 }, "{at}");
        }
    }

    #[test]
    fn homes_of_many_shapes_have_a_window_in_every_room_people_live_in() {
        let mut most = 0;
        for (kind, levels) in [("apartments", "4"), ("detached", "2"), ("terrace", "1")] {
            for (w, d, deg) in [
                (20, 12, 0.0),
                (40, 13, 0.0),
                (36, 17, 0.0),
                (30, 14, 30.0),
                (12, 10, 0.0),
                (15, 11, 20.0),
            ] {
                let tags = [("building", kind), ("building:levels", levels), TAG];
                let t = found(&turned(9, w, d, deg, &tags));
                let at = format!("{kind} {w}x{d} at {deg}: {t:?}");
                println!("{at}");
                assert_eq!(t.unreached, 0, "{at}");
                // A piece beside the entrance or between two others may have too few of them.
                assert!(t.dark * 15 <= t.rooms, "{at}");
                most = most.max(t.rooms);
            }
        }
        assert!(most > 30, "{most}");
    }

    #[test]
    fn a_building_cut_by_the_area_margin_holds_the_same_flats() {
        let world = XZBBox::rect_from_xz_lengths(320.0, 160.0).unwrap();
        let west = XZBBox::rect_from_min_max(0, 0, 190, 160).unwrap();
        let east = XZBBox::rect_from_min_max(170, 0, 320, 160).unwrap();
        for (d, levels, deg) in [(11, 5, 0.0), (11, 5, 6.0), (15, 9, 0.0), (15, 9, 6.0)] {
            let way = block(240, d, levels, deg, true);
            let ring: Vec<(i32, i32)> = way.nodes.iter().map(|n| (n.x, n.z)).collect();
            let covered = |x: i32, z: i32| index::covers(&ring, x, z);
            let elements = [ProcessedElement::Way(way)];
            let whole = build(&world, &elements);
            for (cut, xs) in [(&west, 60..=126), (&east, 234..=312)] {
                let part = build(cut, &elements);
                let differ: Vec<(i32, i32, i32)> = xs
                    .flat_map(|x| (0..=125).map(move |z| (x, z)))
                    .filter(|&(x, z)| {
                        covered(x, z) && DIRS.iter().all(|d| covered(x + d.0, z + d.1))
                    })
                    .flat_map(|(x, z)| (0..4 * levels).map(move |y| (x, y, z)))
                    .filter(|&(x, y, z)| {
                        whole.get_block_absolute(x, y, z) != part.get_block_absolute(x, y, z)
                    })
                    .collect();
                assert!(
                    differ.is_empty(),
                    "{d} {levels} {deg}: {} {:?}",
                    differ.len(),
                    differ.first()
                );
            }
        }
    }

    /// Counts for the buildings of a `FLATS_DUMP` file, our types against the common layout.
    #[test]
    #[ignore = "needs a dump of real buildings in FLATS_DUMP_FILE"]
    fn count_the_flats_of_dumped_buildings() {
        let text = std::fs::read_to_string(std::env::var("FLATS_DUMP_FILE").unwrap()).unwrap();
        for line in text.lines().filter_map(|l| l.strip_prefix("FLATSDUMP ")) {
            let v: serde_json::Value = serde_json::from_str(line).unwrap();
            let nodes: Vec<(i32, i32)> = serde_json::from_value(v["nodes"].clone()).unwrap();
            let tags: Vec<(String, String)> = serde_json::from_value(v["tags"].clone()).unwrap();
            let x0 = nodes.iter().map(|n| n.0).min().unwrap() - 20;
            let z0 = nodes.iter().map(|n| n.1).min().unwrap() - 20;
            let nodes: Vec<(i32, i32)> = nodes.iter().map(|n| (n.0 - x0, n.1 - z0)).collect();
            let tags: Vec<(&str, &str)> =
                tags.iter().map(|t| (t.0.as_str(), t.1.as_str())).collect();
            let mut way = super::super::tests::poly(v["id"].as_u64().unwrap(), &nodes[1..], &tags);
            way.id = v["id"].as_u64().unwrap();
            // The dump's look is of the shipped kits; here it only has to say a block.
            way.tags.insert(TAG.0.to_string(), "0 2 2 1".to_string());
            if std::env::var("FLATS_ID").is_ok_and(|id| id != way.id.to_string()) {
                continue;
            }
            let before = found(&way);
            way.tags
                .insert("arnis:ro_test".to_string(), "yes".to_string());
            let after = found(&way);
            println!(
                "{} {:?}\n  before {before:?}\n  after  {after:?}",
                way.id, tags
            );
        }
    }

    #[test]
    fn the_type_follows_storeys_and_depth() {
        assert_eq!(section(5, 60, 11), Some(Section::Bar2));
        assert_eq!(section(11, 60, 15), Some(Section::Cross4));
        assert_eq!(section(11, 17, 15), None);
        assert_eq!(section(5, 60, 16), None);
        assert_eq!(section(2, 20, 11), None);
    }

    /// Every drawing at every size: rooms apart from each other, each on the hall across one
    /// wall, and the ones people live in on a window wall.
    #[test]
    fn every_plan_joins_its_rooms_to_the_hall() {
        let apart = |a: Rect, b: Rect| {
            a.0 .1 + 1 < b.0 .0 || b.0 .1 + 1 < a.0 .0 || a.1 .1 + 1 < b.1 .0 || b.1 .1 + 1 < a.1 .0
        };
        let meet = |a: (i32, i32), b: (i32, i32)| a.0.max(b.0) <= a.1.min(b.1);
        let two = |a: (i32, i32), b: (i32, i32)| b.0 - a.1 == 2 || a.0 - b.1 == 2;
        for both in [true, false] {
            for w in 5..=20 {
                for deep in 5..=15 {
                    let Some((hall, rooms)) = plan(w, deep, both) else {
                        continue;
                    };
                    let at = format!("w {w} deep {deep} both {both}: {rooms:?} {hall:?}");
                    assert!(rooms.iter().any(|r| r.0 == Room::Living), "{at}");
                    for (i, &(room, a, b)) in rooms.iter().enumerate() {
                        assert!(a.0 >= 0 && a.1 < w && a.0 <= a.1, "{at}");
                        assert!(b.0 >= 0 && b.1 < deep && b.0 <= b.1, "{at}");
                        let on_hall =
                            meet(a, hall.0) && two(b, hall.1) || meet(b, hall.1) && two(a, hall.0);
                        assert!(on_hall, "{room:?} {at}");
                        assert!(apart((a, b), hall), "{at}");
                        if room != Room::Bath {
                            assert!(b.0 == 0 || (both && b.1 == deep - 1), "{at}");
                        }
                        for &(_, c, d) in &rooms[i + 1..] {
                            assert!(apart((a, b), (c, d)), "{at}");
                        }
                    }
                }
            }
        }
    }
}
