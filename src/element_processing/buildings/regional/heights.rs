//! How high a building of a regional look stands. A mapped height is the top of the roof over the
//! ground: walls and roof share it and whole storeys fill the walls. Mapped or guessed storeys are
//! laid one on another, the roof on the last, with no rows beyond them.

use super::*;

/// The least rows from floor to floor: a slab and three free blocks.
const STOREY_ROWS: i32 = 4;
/// Blocks of flats from this many storeys on keep the three rows of their kit.
const LOW_STOREYS_FROM: i32 = 4;
const LOW_ROWS: i32 = 3;
/// Fewest wall rows: a room of three free blocks.
const LEAST_WALLS: i32 = 3;
/// Rows a pitched roof adds to its rise: its first course and the eave that hangs out.
const EAVE_ROWS: i32 = 2;

/// Walls and storeys of a building.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) struct Stand {
    /// Wall rows under the lid or the eave.
    pub walls: i32,
    /// Rows from floor to floor.
    pub cycle: i32,
    /// Rows the ground floor has over the others.
    pub extra: i32,
    /// Rise of the roof, where the height settles it.
    pub rise: Option<i32>,
}

/// Whether the building goes by this: no church, tower, glass high-rise or modelled part.
pub(in super::super) fn settled(
    category: BuildingCategory,
    tags: &HashMap<String, String>,
    condition: BuildingCondition,
) -> bool {
    ordinary(category)
        && matches!(
            condition,
            BuildingCondition::Normal | BuildingCondition::Disused | BuildingCondition::Abandoned
        )
        && !landmark_neighbour(tags)
        && !tags.contains_key("building:part")
        && crate::models_3d::whole_footprint(tags).is_none()
}

/// The height in metres of a building whose storeys come from the height tiles, which give them
/// for every three metres of it.
pub(in super::super) fn measured_m(tags: &HashMap<String, String>) -> Option<f64> {
    let source = tags.get("arnis:height_source")?;
    (source == crate::open_heights::SOURCE)
        .then(|| levels_around::mapped_levels(tags))
        .flatten()
        .map(|l| l * crate::open_heights::STOREY_M)
}

/// The stand of a building `total` blocks high with a roof of `rise` on it, None for a flat one.
/// `levels` are the storeys mapped beside the height, `tallest` the most rows one may have. A
/// roof nobody mapped (`guessed`) gives way to storeys. Blocks of `homes` have storeys of three
/// rows where the height leaves no more.
pub(in super::super) fn under_height(
    total: i32,
    rise: Option<i32>,
    guessed: bool,
    levels: Option<i32>,
    tallest: i32,
    homes: bool,
) -> Stand {
    // Two storeys under the lowest roof, a block over the height at most.
    const TWO_STOREYS: i32 = 2 * STOREY_ROWS - 1;
    let rise = if guessed {
        rise.map(|r| r.min(total / 4))
    } else {
        rise
    };
    // The roof gives way before the last storey does.
    let rise = rise.map(|r| r.min(total - EAVE_ROWS - LEAST_WALLS).max(1));
    let walls = match rise {
        Some(rise) => total - EAVE_ROWS - rise,
        // Under the rim, but for the row that makes one storey more.
        None if total % STOREY_ROWS == 0 => total - 1,
        None => total - 2,
    };
    let (walls, rise) = match rise {
        Some(_) if guessed && walls < TWO_STOREYS && total > TWO_STOREYS + EAVE_ROWS - 1 => {
            (TWO_STOREYS, Some((total - TWO_STOREYS - EAVE_ROWS).max(1)))
        }
        // A roof a row lower where that makes one storey more.
        Some(rise) if rise > 2 && (walls + 2) % STOREY_ROWS == 0 => (walls + 1, Some(rise - 1)),
        _ => (walls, rise),
    };
    let walls = walls.max(LEAST_WALLS);
    // A cottage keeps a row of wall over its windows, off the roof.
    let (walls, rise) = match rise {
        Some(rise) if walls == LEAST_WALLS && rise > 2 => (walls + 1, Some(rise - 1)),
        _ => (walls, rise),
    };
    let levels = levels.filter(|&l| l > 0);
    // Storeys of three rows, no more of them than mapped; what is over goes to the ground floor.
    let low = homes
        && walls + 1 >= LOW_STOREYS_FROM * LOW_ROWS
        && levels.is_none_or(|l| walls + 1 - l * LOW_ROWS <= LOW_ROWS);
    if low {
        let most = (walls + 1) / LOW_ROWS;
        let storeys = levels.map_or(most, |l| l.min(most));
        // The last row is wall, where the height has one to spare or the roof can give it.
        let (walls, rise) = match rise {
            Some(rise) if walls + 1 == storeys * LOW_ROWS => (walls + 1, Some((rise - 1).max(1))),
            _ => (walls, rise),
        };
        return Stand {
            walls,
            cycle: LOW_ROWS,
            extra: (walls - storeys * LOW_ROWS).max(0),
            rise,
        };
    }
    // From the ground to the slab over the last storey.
    let rows = walls + 1;
    let cycle = levels.map_or(STOREY_ROWS, |l| (rows / l).clamp(STOREY_ROWS, tallest));
    let left = rows % cycle;
    Stand {
        walls,
        cycle,
        // The last storey takes one of the rows left over at most: two would be a crawl space.
        extra: if rows < cycle {
            0
        } else {
            left.min(2).max(left - 1)
        },
        rise,
    }
}

/// The stand of a building of `storeys`, `cycle` rows each by its kit; `shop` where the kit gives
/// the shop on the ground floor a row more.
/// Storeys of three rows get a row of wall over their last windows; so do a single storey and
/// five or more under a `pitched` roof.
pub(in super::super) fn of_storeys(storeys: i32, cycle: i32, shop: bool, pitched: bool) -> Stand {
    let storeys = storeys.max(1);
    let low = cycle < STOREY_ROWS && storeys >= LOW_STOREYS_FROM;
    let cycle = if low { cycle } else { STOREY_ROWS };
    let extra = i32::from(low || shop);
    Stand {
        walls: storeys * cycle + extra - 1
            + i32::from(low)
            + i32::from(pitched && (storeys == 1 || storeys >= 5)),
        cycle,
        extra,
        rise: None,
    }
}

/// The most a roof nobody mapped rises over `storeys` of `walls` rows: a high house has a low roof
/// for its size, as its storeys are counted to the eave.
pub(in super::super) fn most_rise(storeys: i32, walls: i32) -> Option<i32> {
    (storeys >= LOW_STOREYS_FROM).then_some((walls / 5).max(3))
}

/// Whether the kit has the ground floor higher than the storeys over it, and a shop is in it.
pub(in super::super) fn high_shop(look: &Regional, tags: &HashMap<String, String>) -> bool {
    let shop = look.usage == Use::Shop || tags.contains_key("shop");
    let ground = look.count(Field::SizeGroundHeight);
    shop && ground > look.count(Field::SizeStoreyHeight).or(Some(STOREY_ROWS))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Free blocks of every storey from the ground up, as the floors are laid.
    fn rooms(s: Stand) -> Vec<i32> {
        let mut floors = vec![0];
        floors.extend(
            (1..)
                .map(|k| s.extra + k * s.cycle)
                .take_while(|&h| h < s.walls),
        );
        floors.push(s.walls + 1);
        floors.windows(2).map(|f| f[1] - f[0] - 1).collect()
    }

    #[test]
    fn walls_and_roof_end_at_the_mapped_height() {
        for total in 4..60 {
            for rise in [None, Some(2), Some(5), Some(9)] {
                for (levels, guessed) in [
                    (None, true),
                    (Some(1), false),
                    (Some(3), true),
                    (Some(8), false),
                ] {
                    let s = under_height(total, rise, guessed, levels, 5, false);
                    // Over a flat roof stands its rim.
                    let top = s.walls + s.rise.map_or(2, |r| r + EAVE_ROWS);
                    assert!((top - total).abs() <= 2, "{total} {rise:?}: {s:?}");
                    if total >= 6 {
                        let two = guessed && rise.is_some() && total == 9;
                        let over = i32::from(rise.is_none() && total % 4 == 0 || two);
                        assert_eq!(top, total + over, "{total} {rise:?}: {s:?}");
                    }
                    assert!(
                        rooms(s).iter().all(|r| (3..=8).contains(r)),
                        "{total}: {s:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn as_many_storeys_as_mapped_and_no_row_more() {
        for n in 1..12 {
            for (cycle, shop) in [(3, false), (4, false), (4, true), (5, false)] {
                let s = of_storeys(n, cycle, shop, false);
                assert_eq!(rooms(s).len() as i32, n);
                assert!(s.walls < 4 * n + i32::from(shop), "{n} {cycle}: {s:?}");
                assert!(rooms(s)[0] >= 3);
            }
        }
        assert_eq!(rooms(of_storeys(2, 3, false, false)), [3, 3]);
        assert_eq!(rooms(of_storeys(2, 4, true, false)), [4, 3]);
    }

    #[test]
    fn storeys_mapped_with_a_height_are_as_tall_as_it_says() {
        // 16 m of three storeys under a flat roof.
        let s = under_height(16, None, true, Some(3), 5, false);
        assert_eq!((s.cycle, rooms(s)), (5, vec![5, 4, 4]));
        // Four storeys do not fit into 9 m of walls: two with three free blocks and more do.
        let s = under_height(14, Some(3), true, Some(4), 5, false);
        assert_eq!(rooms(s).len(), 2);
    }

    #[test]
    fn blocks_of_flats_keep_the_storeys_mapped_with_their_height() {
        for rise in [None, Some(4)] {
            for levels in 4..16 {
                let total = 3 * levels + rise.map_or(3, |r| r + EAVE_ROWS + 1);
                let s = under_height(total, rise, true, Some(levels), 5, true);
                assert_eq!((s.cycle, rooms(s).len() as i32), (3, levels), "{s:?}");
                // A row of wall is left under the eave.
                assert!(
                    rise.is_none() || s.walls + 1 - s.extra > 3 * levels,
                    "{s:?}"
                );
            }
        }
        // Where the height gives four rows a storey they stay.
        let s = under_height(34, None, true, Some(8), 5, true);
        assert_eq!(s.cycle, 4);
    }

    #[test]
    fn a_guessed_roof_leaves_room_for_two_storeys() {
        for total in 9..13 {
            let s = under_height(total, Some(6), true, None, 5, false);
            assert_eq!(rooms(s).len(), 2, "{total}: {s:?}");
        }
        // As mapped: a cottage under a high roof.
        assert_eq!(
            rooms(under_height(9, Some(4), false, None, 5, false)).len(),
            1
        );
    }
}
