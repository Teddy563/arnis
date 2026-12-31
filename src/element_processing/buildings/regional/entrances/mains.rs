//! The main entrance of a public building: two to four doors side by side, steps, a portico or
//! canopy by country and age, a trim surround, two lamps and a board with the mapped name.
//!
//! `widen` runs before the rooms are planned, so their halls open behind every leaf.

use super::*;

/// Smallest public building that gets one, in cells of floor at scale 1.
const MIN_FLOOR: f64 = 100.0;
/// Columns of wall on each side of the doors: the jamb and the portico's post.
const SIDE: i32 = 2;

/// Doors side by side a public building of these tags wants.
fn wants(tags: &HashMap<String, String>) -> Option<i32> {
    if tags.contains_key("building:part") {
        return None;
    }
    let is = |k: &str, words: &[&str]| tags.get(k).is_some_and(|v| words.contains(&v.as_str()));
    let either = |words: &[&str]| is("amenity", words) || is("building", words);
    if either(&["theatre", "museum", "train_station"])
        || is("tourism", &["museum"])
        || is("railway", &["station"])
        || is("public_transport", &["station"])
    {
        Some(4)
    } else if either(&["school", "college", "university", "townhall", "hospital"]) {
        Some(3)
    } else if either(&["library", "bank"]) {
        Some(2)
    } else {
        None
    }
}

/// Whether the building was made to be walked up to: public and old.
pub(super) fn stately(look: &Regional, tags: &HashMap<String, String>) -> bool {
    old(look) && wants(tags).is_some()
}

fn fits(element: &ProcessedWay, config: &BuildingConfig, floor: usize, scale: f64) -> bool {
    config.regional.is_some()
        && config.condition == BuildingCondition::Normal
        && config.is_ground_level
        && config.ground != GroundFloor::Shopfront
        && !config.has_garage_door
        && floor as f64 >= MIN_FLOOR * scale * scale
        && !crate::mapillary::facades::has_building(element.id)
}

/// The main one of the planned doors: the mapped one, else the first on a street.
fn main_of(element: &ProcessedWay, facade: &FacadePlan, plans: &[EntrancePlan]) -> Option<usize> {
    let mapped = element
        .nodes
        .iter()
        .find(|n| n.tags.get("entrance").is_some_and(|v| v == "main"));
    mapped
        .and_then(|n| plans.iter().position(|p| (p.x, p.z) == (n.x, n.z)))
        .or_else(|| plans.iter().position(|p| facade.is_street(p.x, p.z)))
        .or((!plans.is_empty()).then_some(0))
}

/// Puts leaves beside the main door and walls the window bays the entrance takes.
#[allow(clippy::too_many_arguments)]
pub(in super::super::super) fn widen(
    element: &ProcessedWay,
    config: &BuildingConfig,
    facade: &mut FacadePlan,
    passages: &CoordinateBitmap,
    foreign: &dyn Fn(i32, i32) -> bool,
    plans: &mut Vec<EntrancePlan>,
    floor: usize,
    scale: f64,
) {
    let Some(want) = wants(&element.tags).filter(|_| fits(element, config, floor, scale)) else {
        return;
    };
    let Some(k) = main_of(element, facade, plans) else {
        return;
    };
    let p = &plans[k];
    let (n, style) = (p.normal, p.style);
    let t = (n.1.abs(), n.0.abs());
    let have = if p.double { 2 } else { 1 };
    // The leaf furthest back along the wall is cell 0.
    let back = p.double && (p.tangent.0 + p.tangent.1) < 0;
    let origin = if back {
        (p.x + p.tangent.0, p.z + p.tangent.1)
    } else {
        (p.x, p.z)
    };
    let at = |u: i32| (origin.0 + t.0 * u, origin.1 + t.1 * u);
    let columns = facade_columns(&element.nodes, config);
    let Some(run) = columns
        .iter()
        .find(|c| (c.x, c.z) == origin && c.normal == n)
        .map(|c| c.run)
    else {
        return;
    };
    let col = |u: i32| {
        columns
            .iter()
            .find(|c| (c.x, c.z) == at(u) && c.normal == n && c.run == run)
    };
    let others: Vec<Cell> = plans
        .iter()
        .enumerate()
        .filter(|&(i, _)| i != k)
        .map(|(_, q)| (q.x, q.z))
        .collect();
    let jamb = |u: i32| col(u).is_some() && !facade.is_party(at(u).0, at(u).1);
    let free = |u: i32| {
        col(u).is_some_and(|c| !c.corner())
            && !facade.is_party(at(u).0, at(u).1)
            && !passages.contains(at(u).0, at(u).1)
            && !others.contains(&at(u))
            && (1..=2).all(|d| !foreign(at(u).0 + n.0 * d, at(u).1 + n.1 * d))
    };
    if !(0..have).all(|u| col(u).is_some()) {
        return;
    }
    let (mut lo, mut hi) = (0, have - 1);
    while hi - lo + 1 < want {
        if free(hi + 1) && jamb(hi + 2) {
            hi += 1;
        } else if free(lo - 1) && jamb(lo - 2) {
            lo -= 1;
        } else {
            break;
        }
    }
    let leaves: Vec<EntrancePlan> = (lo..=hi)
        .step_by(2)
        .map(|u| EntrancePlan {
            x: at(u).0,
            z: at(u).1,
            normal: n,
            tangent: t,
            double: u < hi,
            style,
            canopy: false,
            lantern: false,
            stoop: false,
            garage: false,
        })
        .collect();
    plans.splice(k..=k, leaves);
    let mut walled = Vec::new();
    for u in lo - SIDE..=hi + SIDE {
        let Some(c) = col(u) else { continue };
        walled.push(((c.x, c.z), n));
        if let BaySlot::Window { bay, .. } = c.slot() {
            walled.extend(
                columns
                    .iter()
                    .filter(|c| {
                        c.run == run
                            && matches!(c.slot(), BaySlot::Window { bay: b, .. } if b == bay)
                    })
                    .map(|c| ((c.x, c.z), n)),
            );
        }
    }
    facade.door_bay_columns.extend(walled);
}

/// The doors of the main entrance as one: the plan of its first leaf, how many leaves, and all
/// the plans they came from.
pub(super) struct Main {
    pub first: usize,
    pub leaves: i32,
    pub members: Vec<usize>,
}

pub(super) fn group(site: &Site) -> Option<Main> {
    wants(&site.element.tags)
        .filter(|_| fits(site.element, site.config, site.floor.len(), site.scale))?;
    let k = main_of(site.element, site.facade, site.entrances)?;
    let door = Door::new(site, &site.entrances[k]);
    let along = |(x, z): Cell| (x - door.plan.x) * door.t.0 + (z - door.plan.z) * door.t.1;
    // Each plan of the same wall with the cells its leaves take along it.
    let spans: Vec<(usize, i32, i32)> = site
        .entrances
        .iter()
        .enumerate()
        .filter_map(|(i, p)| {
            let other = Door::new(site, p);
            let (a, b) = (
                along(other.cell(0, 0)),
                along(other.cell(other.leaves - 1, 0)),
            );
            (p.normal == door.plan.normal && other.cell(0, 0) == door.cell(a, 0)).then_some((
                i,
                a.min(b),
                a.max(b),
            ))
        })
        .collect();
    let (mut lo, mut hi) = (0, door.leaves - 1);
    let mut members = vec![k];
    while let Some(&(i, a, b)) = spans
        .iter()
        .find(|&&(i, a, b)| !members.contains(&i) && a <= hi + 1 && b >= lo - 1)
    {
        members.push(i);
        (lo, hi) = (lo.min(a), hi.max(b));
    }
    let first = members
        .iter()
        .copied()
        .find(|&i| {
            let p = &site.entrances[i];
            along((p.x, p.z)) == lo
        })
        .unwrap_or(k);
    Some(Main {
        first,
        leaves: hi - lo + 1,
        members,
    })
}

#[derive(Clone, Copy, PartialEq)]
enum Roof {
    /// Posts, a beam and a low pediment.
    Portico,
    /// A flat concrete or stone canopy.
    Canopy,
    /// A tiled lean-to on dark posts, as in East Asia.
    Tiled,
}

fn old(look: &Regional) -> bool {
    matches!(look.age, Age::Pre1900 | Age::To1945)
        || (look.age == Age::Unknown && look.place == Place::OldTown)
}

fn roof_of(look: &Regional) -> Roof {
    let style = crate::regional_style::style_name(look.style);
    if ["jp-", "kr-", "kp-", "cn-", "tw-", "vn-"]
        .iter()
        .any(|s| style.starts_with(s))
    {
        Roof::Tiled
    } else if old(look) {
        Roof::Portico
    } else {
        Roof::Canopy
    }
}

/// Posts in the stone of the trim.
fn post(trim: Block) -> Block {
    let name = trim.name();
    if name.contains("sandstone") {
        SANDSTONE_WALL
    } else if ["quartz", "white", "calcite", "diorite"]
        .iter()
        .any(|w| name.contains(w))
    {
        QUARTZ_PILLAR
    } else if name == "bricks" {
        BRICK_WALL
    } else {
        STONE_BRICK_WALL
    }
}

/// The way in and everything round it.
pub(super) fn dress(door: &Door, editor: &mut WorldEditor, look: &Regional) {
    steps(door, editor, look);
    let config = door.site.config;
    let f = door.f;
    let n = door.leaves;
    // The lintel stays below the floor above.
    let head = (config.band_row() + config.abs_terrain_offset).min(f + 4);
    if head < f + 3 {
        return;
    }
    let trim = if is_glass_wall(config.trim_block) {
        config.plinth
    } else {
        config.trim_block
    };
    let glass = |b: Block| b.name().contains("glass");
    for u in -1..=n {
        let (x, z) = door.cell(u, 0);
        if door.site.facade.is_party(x, z) || door.site.passages.contains(x, z) {
            continue;
        }
        let jamb = u == -1 || u == n;
        for y in f + 1..=head {
            let b = door.at(editor, u, 0, y);
            if (jamb || y == head) && b != AIR && !glass(b) && !b.name().ends_with("_door") {
                editor.set_block_absolute(trim, x, y, z, None, Some(&[]));
            }
        }
    }
    cover(door, editor, look, head, trim);
    // Lamps hang over head height where the storey allows it.
    let lamp = head - 1;
    for u in [-1, n] {
        if !out(door, editor, u, 1, lamp) {
            continue;
        }
        if out(door, editor, u, 1, head) {
            let facing = facing_for_normal(door.plan.normal.0, door.plan.normal.1);
            put(
                editor,
                door.cell(u, 1),
                head,
                make_closed_trapdoor(door.plan.style.trapdoor_block(), facing, "bottom"),
            );
        }
        put(
            editor,
            door.cell(u, 1),
            lamp,
            make_prop_block(LANTERN, &[("hanging", "true")]),
        );
    }
    name_board(door, editor, if lamp > f + 2 { f + 2 } else { f + 1 });
}

/// Whether something may hang `d` out of the wall: free air before solid wall, on the house's
/// own ground, never over a road or a window.
fn out(door: &Door, editor: &WorldEditor, u: i32, d: i32, y: i32) -> bool {
    let (x, z) = door.cell(u, d);
    let back = door.at(editor, u, 0, y);
    !door.site.foreign(x, z)
        && !door.site.on_road(x, z)
        && !door.site.passages.contains(x, z)
        && door.at(editor, u, d, y) == AIR
        && back != AIR
        && !back.name().contains("glass")
}

/// The flight down where the ground lies below the floor: as wide as the surround, and a slab
/// ramp before a new building that stands one block up.
fn steps(door: &Door, editor: &mut WorldEditor, look: &Regional) {
    let n = door.leaves;
    if !door.drops(editor) {
        if door.by_curb(editor) {
            door.cut_threshold(editor);
        }
        return;
    }
    let wide = (door.wall(editor, -1) && door.wall(editor, n))
        .then(|| door.flight(editor, -1..=n, 1, 1, None))
        .flatten();
    let Some(pieces) = wide.or_else(|| door.way_down(editor, Kind::Steps, None)) else {
        // Right on the pavement the stair stands in the wall, the leaves a cell in, where the
        // rooms keep free.
        if !door.set_back(editor, true) {
            door.cut_threshold(editor);
        }
        return;
    };
    let stone = door.stone();
    door.lay(editor, &pieces, stone);
    // Two half blocks are walked like a ramp.
    if !old(look) && pieces.iter().all(|p| p.2.is_none() || p.1 == door.f) {
        let slab = slab_true_colour(stone);
        for &((x, z), y, up) in &pieces {
            if up.is_some() {
                editor.set_block_with_properties_absolute(
                    rooftops::bottom_slab(slab),
                    x,
                    y,
                    z,
                    None,
                    Some(&[]),
                );
            }
        }
    }
}

fn cover(door: &Door, editor: &mut WorldEditor, look: &Regional, head: i32, trim: Block) {
    let n = door.leaves;
    let kind = roof_of(look);
    if !(-1..=n).all(|u| out(door, editor, u, 1, head)) {
        return;
    }
    let us: Vec<i32> = (-SIDE..=n + 1)
        .filter(|&u| out(door, editor, u, 1, head))
        .collect();
    let posts: Vec<i32> = [-SIDE, n + 1]
        .into_iter()
        .filter(|u| us.contains(u))
        .collect();
    // A post stands on free ground, windows clear behind it, a free block left before it.
    let stands = |editor: &WorldEditor, u: i32, d: i32| {
        let (x, z) = door.cell(u, d + 1);
        !door.site.on_road(x, z)
            && door.free(editor, door.cell(u, d), head - 1)
            // Not in a flight that runs along the wall.
            && (door.ground(editor, door.cell(u, d)) + 1..head)
                .all(|y| soft(door.at(editor, u, d, y)))
            && (door.f + 1..head).all(|y| !door.at(editor, u, 0, y).name().contains("glass"))
    };
    let deep = kind == Roof::Canopy
        && us.iter().all(|&u| {
            let (x, z) = door.cell(u, 3);
            !door.site.on_road(x, z)
                && !door.site.foreign(door.cell(u, 2).0, door.cell(u, 2).1)
                && door.at(editor, u, 2, head) == AIR
        });
    let roof = door.site.config.roof_block.unwrap_or(SPRUCE_PLANKS);
    let (piece, column, column_d) = match kind {
        Roof::Portico => (BlockWithProperties::simple(trim), post(trim), 1),
        Roof::Canopy => (
            rooftops::bottom_slab(if look.age == Age::Since1990 {
                POLISHED_ANDESITE_SLAB
            } else {
                SMOOTH_STONE_SLAB
            }),
            ANDESITE_WALL,
            2,
        ),
        Roof::Tiled => (
            stairs(stairs_true_colour(roof), door.inward()),
            DARK_OAK_FENCE,
            1,
        ),
    };
    for d in 1..=if deep { 2 } else { 1 } {
        for &u in &us {
            put(editor, door.cell(u, d), head, piece.clone());
        }
    }
    if kind != Roof::Canopy || deep {
        for &u in &posts {
            if !stands(editor, u, column_d) {
                continue;
            }
            let (x, z) = door.cell(u, column_d);
            for y in door.ground(editor, (x, z)) + 1..head {
                editor.set_block_absolute(column, x, y, z, None, Some(&[]));
            }
        }
    }
    if kind == Roof::Portico
        && head < door.f + door.site.config.building_height
        && (-1..=n).all(|u| out(door, editor, u, 1, head + 1))
    {
        let stair = stairs_true_colour(trim);
        put(editor, door.cell(-1, 1), head + 1, stairs(stair, door.t));
        put(
            editor,
            door.cell(n, 1),
            head + 1,
            stairs(stair, (-door.t.0, -door.t.1)),
        );
        for u in 0..n {
            put(
                editor,
                door.cell(u, 1),
                head + 1,
                BlockWithProperties::simple(trim),
            );
        }
    }
}

/// The mapped name on a sign beside the doors, on whichever jamb has room.
fn name_board(door: &Door, editor: &mut WorldEditor, y: i32) {
    let Some(name) = door.site.outline.tags.get("name") else {
        return;
    };
    let mut lines = crate::element_processing::signage::split_lines(name, 15, 4);
    // A name of one or two lines sits in the middle of the board.
    if lines.len() < 3 {
        lines.insert(0, String::new());
    }
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    let facing = match door.plan.normal {
        (0, -1) => 2,
        (0, 1) => 3,
        (-1, 0) => 4,
        _ => 5,
    };
    for u in [-1, door.leaves] {
        let (x, z) = door.cell(u, 0);
        if out(door, editor, u, 1, y) && editor.place_name_board(x, y, z, facing, &lines) {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{built_on, Case};
    use super::*;

    fn school(id: u64, drop: i32, yard: i32) -> Case {
        Case {
            id,
            kind: Kind::Flush,
            drop,
            yard,
            size: (30, 14),
            building: "school",
            interior: id.is_multiple_of(2),
            style: 0,
        }
    }

    #[test]
    fn a_school_has_a_wide_door_walked_to_from_the_street_with_lamps_and_its_name() {
        let tags = [("name", "School no. 5")];
        let mut id = 810_001;
        for drop in 0..=2 {
            for yard in [1, 2, 5] {
                id += 1;
                let b = built_on(school(id, drop, yard), &tags, false);
                let front = b.doors.iter().filter(|d| d.1 == (0, -1));
                let mut xs: Vec<i32> = front.clone().map(|d| d.0 .0).collect();
                xs.sort_unstable();
                assert!(
                    xs.len() >= 3 && xs.windows(2).any(|w| w[1] == w[0] + 1),
                    "drop {drop} yard {yard}: doors at {xs:?}"
                );
                for d in front.clone() {
                    assert!(b.from_street(d), "drop {drop} yard {yard}: {d:?} shut");
                }
                let near = |name: &str| {
                    (xs[0] - 4..=xs[xs.len() - 1] + 4).any(|x| {
                        let &(_, _, y) = front.clone().next().unwrap();
                        (y - 1..=y + 4).any(|y| {
                            (20..=31).any(|z| {
                                b.editor
                                    .get_block_absolute(x, y, z)
                                    .is_some_and(|b| b.name() == name)
                            })
                        })
                    })
                };
                assert!(near("lantern"), "drop {drop} yard {yard}: no lamp");
                assert!(
                    near("spruce_wall_sign"),
                    "drop {drop} yard {yard}: no board"
                );
            }
        }
    }

    #[test]
    fn a_house_keeps_its_own_door() {
        let mut case = school(820_002, 0, 5);
        case.building = "house";
        let b = built_on(case, &[], false);
        assert!(b.doors.iter().filter(|d| d.1 == (0, -1)).count() <= 2);
    }
}
