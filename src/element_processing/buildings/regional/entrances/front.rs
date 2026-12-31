//! Every house with a street or path in front has its door on that side, first in the list: the
//! rooms start their halls from it and the yards lead their path to it.

use super::*;

/// How far before a wall a street still makes it the front.
const REACH: i32 = 40;

/// How much farther than the nearest a second street may lie and still count: corner houses.
const AS_NEAR: i32 = 3;

/// Puts the street door at `plans[0]`: a planned door that stands on the street side moves there,
/// else the generator's own door, at `placed`, moves to that wall, or a new one is set.
#[allow(clippy::too_many_arguments)]
pub(in super::super::super) fn face_street(
    element: &ProcessedWay,
    config: &BuildingConfig,
    facade: &FacadePlan,
    passages: &CoordinateBitmap,
    foreign: &dyn Fn(i32, i32) -> bool,
    road: &dyn Fn(i32, i32) -> bool,
    plans: &mut Vec<EntrancePlan>,
    placed: &mut Option<usize>,
) {
    if config.regional.is_none()
        || !config.is_ground_level
        || config.has_garage_door
        || config.has_single_door
        || config.condition != BuildingCondition::Normal
        || matches!(
            config.category,
            BuildingCategory::Greenhouse | BuildingCategory::Shed | BuildingCategory::Garage
        )
    {
        return;
    }
    let columns = facade_columns(&element.nodes, config);
    let open = |x: i32, z: i32| !passages.contains(x, z) && !facade.is_party(x, z);
    // The door cells a wall offers, its middle first.
    let cells = |seg: usize| {
        let mut own: Vec<&WallColumn> = columns.iter().filter(|c| c.seg == seg).collect();
        let mid = own.len() / 2;
        let mut order: Vec<usize> = (0..own.len()).collect();
        order.sort_by_key(|&i| i.abs_diff(mid));
        own = order.into_iter().map(|i| own[i]).collect();
        own.into_iter()
            .filter(|c| c.normal != (0, 0) && !c.corner() && open(c.x, c.z))
            .collect::<Vec<_>>()
    };
    // Blocks of free ground from a wall column to the street before it.
    let to_street = |(x, z): (i32, i32), n: (i32, i32)| {
        (1..=REACH)
            .map(|d| (d, x + n.0 * d, z + n.1 * d))
            .take_while(|&(_, x, z)| !foreign(x, z))
            .find(|&(_, x, z)| road(x, z))
            .map(|(d, ..)| d)
    };
    // Walls with a street before them: (distance, length, segment).
    let mut walls: Vec<(i32, usize, usize)> = facade
        .segments
        .iter()
        .enumerate()
        .filter_map(|(i, s)| {
            let s = s.as_ref().filter(|s| s.class != FacadeClass::Party)?;
            let d = cells(i)
                .first()
                .and_then(|c| to_street((c.x, c.z), c.normal))?;
            Some((d, s.len as usize, i))
        })
        .collect();
    let Some(nearest) = walls.iter().map(|w| w.0).min() else {
        return;
    };
    // The longest of the walls about as near as the nearest; the engine's own front among equals.
    walls.sort_by_key(|&(d, len, i)| {
        (
            d > nearest + AS_NEAR,
            facade.front_segment != Some(i),
            std::cmp::Reverse(len),
            d,
        )
    });
    let fronts: Vec<(i32, i32)> = walls
        .iter()
        .filter(|w| w.0 <= nearest + AS_NEAR)
        .filter_map(|w| facade.segments[w.2].as_ref().map(|s| s.normal))
        .collect();
    let on_front = |p: &EntrancePlan| {
        fronts.contains(&p.normal)
            && to_street((p.x, p.z), p.normal).is_some_and(|d| d <= nearest + AS_NEAR)
    };
    if let Some(k) = plans.iter().position(&on_front) {
        plans.swap(0, k);
        *placed = placed.map(|i| match i {
            0 => k,
            i if i == k => 0,
            i => i,
        });
        return;
    }
    let made = walls.iter().find_map(|&(_, _, i)| {
        entrance_on_segment(
            element,
            config,
            facade,
            passages,
            config.style_seed,
            i,
            None,
        )
        .or_else(|| {
            // A wall too short for the composed door still takes a plain one.
            let c = *cells(i).first()?;
            let s = facade.segments[i].as_ref()?;
            Some(EntrancePlan {
                x: c.x,
                z: c.z,
                normal: s.normal,
                tangent: s.tangent,
                double: false,
                style: door_style_for(config.used_as(), config.own_wall(), config.style_seed),
                canopy: false,
                lantern: false,
                stoop: false,
                garage: false,
            })
        })
    });
    let Some(door) = made else { return };
    // The door the generator put on another wall by itself moves; a mapped one stays.
    if let Some(i) = placed.filter(|&i| i < plans.len()) {
        plans.remove(i);
    }
    plans.insert(0, door);
    *placed = Some(0);
}

#[cfg(test)]
mod tests {
    use super::super::tests::{built_on, Case};
    use super::*;

    /// A house 25 blocks back from its street, farther than the engine's front reaches.
    #[test]
    fn a_house_set_far_back_still_has_its_door_on_the_street_side() {
        for id in 1..=12 {
            let case = Case {
                id,
                kind: Kind::Flush,
                drop: 0,
                yard: 25,
                size: (9, 7),
                building: "house",
                interior: false,
                style: 0,
            };
            let b = built_on(case, &[], false);
            assert!(
                b.doors.iter().any(|d| d.1 == (0, -1)),
                "house {id}: doors {:?}",
                b.doors
            );
        }
    }
}
