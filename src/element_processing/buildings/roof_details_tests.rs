use super::*;
use crate::coordinate_system::cartesian::XZBBox;
use crate::coordinate_system::geographic::LLBBox;
use crate::element_processing::building_test_support::{
    flat_ground_args, rect_way, test_editor_at,
};
use crate::regional_style::RegionalStyle;
use std::collections::HashMap;

/// A gabled roof `len` long and `wide` across, eaves north and south at height 5.
fn gable(len: i32, wide: i32) -> RoofSurface {
    (0..len)
        .flat_map(|x| (0..wide).map(move |z| ((x, z), 5 + z.min(wide - 1 - z))))
        .collect()
}

#[test]
fn a_row_is_even_centred_and_off_the_ends() {
    assert!(spaced(6, 2, 5, 4).is_empty());
    for len in 9..60 {
        let row = spaced(len, 2, 5, 4);
        assert!((2..=5).contains(&row.len()), "{len}: {row:?}");
        assert!(
            row[0] >= 2 && row[row.len() - 1] <= len - 3,
            "{len}: {row:?}"
        );
        assert!(row
            .windows(2)
            .all(|w| w[1] - w[0] == row[1] - row[0] && w[1] - w[0] >= 4));
        // As much tile before the first as after the last, to a cell.
        assert!(
            (len - 1 - row[row.len() - 1]).abs_diff(row[0]) <= 1,
            "{len}"
        );
    }
}

#[test]
fn a_tall_roof_has_two_rows_of_eyelids_and_a_low_one_none() {
    let tall = eye_rows(&gable(24, 19), (0, -1));
    assert_eq!(tall.len(), 2);
    assert!(tall[1].0 >= tall[0].0 + 3 && tall[1].1.len() < tall[0].1.len());
    for (_, eyes) in &tall {
        assert!((2..=5).contains(&eyes.len()));
        // Three cells of one course, on the street slope.
        assert!(eyes.iter().all(|e| e[0].1 == e[2].1 && e[1].1 < 9));
    }
    assert_eq!(eye_rows(&gable(14, 9), (0, -1)).len(), 1);
    assert!(eye_rows(&gable(24, 4), (0, -1)).is_empty());
    assert!(eye_rows(&gable(7, 9), (0, -1)).is_empty());
}

#[test]
fn only_a_ridge_one_row_wide_is_capped() {
    assert!(thin_ridge(&gable(12, 9)).is_some());
    assert!(thin_ridge(&gable(12, 10)).is_none());
}

#[test]
fn no_ridge_cap_floats_over_a_half_block_crest() {
    let caps = |world: &HashMap<(i32, i32, i32), Block>| {
        world
            .iter()
            .filter(|(&(x, y, z), &b)| {
                let below = world.get(&(x, y - 1, z));
                b.name().ends_with("_slab") && below == Some(&b)
            })
            .count()
    };
    for id in 1..30 {
        let world = house(&HOUSE, (45.80, 24.15), true, id);
        assert_eq!(caps(&world), 0, "{id}");
    }
}

#[test]
fn dormers_of_one_house_are_alike_and_mostly_gabled() {
    assert_eq!(dormer_kind(7), dormer_kind(7));
    let gabled = (0..1000)
        .filter(|&i| dormer_kind(i) == Dormer::Gabled)
        .count();
    assert!((500..700).contains(&gabled), "{gabled}");
}

#[test]
fn only_the_low_countries_have_the_tall_stacks() {
    assert!(tall_stacks((52.37, 4.89)));
    assert!(!tall_stacks((45.80, 24.15)));
}

#[test]
fn map_tags_say_a_roof_has_panels() {
    let way = |tags: &[(&str, &str)]| RoofFacts::of(&rect_way(1, 0, 0, 5, 5, tags)).solar;
    assert!(way(&[("generator:source", "solar")]));
    assert!(!way(&[("building", "house")]));
}

/// The blocks of one building at `(lat, lon)`, the regional style on or off.
fn house(
    tags: &[(&str, &str)],
    (lat, lon): (f64, f64),
    on: bool,
    id: u64,
) -> HashMap<(i32, i32, i32), Block> {
    let way = rect_way(id, 8, 8, 30, 20, tags);
    let xz = XZBBox::rect_from_xz_lengths(48.0, 40.0).unwrap();
    let place = LLBBox::new(lat, lon, lat + 0.0005, lon + 0.0007).unwrap();
    let mut editor = test_editor_at(&xz, place);
    let mut args = flat_ground_args();
    args.regional_style = if on {
        RegionalStyle::On
    } else {
        RegionalStyle::Off
    };
    let mut footprints = CoordinateBitmap::new(&xz);
    for x in 8..=30 {
        for z in 8..=20 {
            footprints.set(x, z);
        }
    }
    let (cache, none) = (Default::default(), CoordinateBitmap::new_empty());
    let ctx = BuildingContext {
        flood_fill_cache: &cache,
        building_passages: &none,
        rail_passages: crate::element_processing::railways::RailPassages::none(),
        road_mask: &none,
        building_footprints: &footprints,
        group_members: &Default::default(),
        relation_part_groups: &Default::default(),
        neighbour_heights: no_neighbour_heights(),
        party_tops: no_party_tops(),
        inset_plan: no_inset_plan(),
        row_runs: no_row_runs(),
        interior_uses: crate::element_processing::subprocessor::interior::InteriorUseIndex::empty(),
        streets: None,
        eras: None,
        bridge_decks: None,
    };
    let mut way = way.clone();
    if on {
        // An old house of the first kit; the run itself marks the buildings of a map.
        way.tags
            .insert(regional::TAG.to_string(), "0 0 0 0".to_string());
    }
    generate_buildings(&mut editor, &way, &args, None, None, &ctx, way.id);
    (0..48 * 40 * 60)
        .map(|i| (i % 48, 1 + i / 1920, i / 48 % 40))
        .filter_map(|(x, y, z)| {
            let block = editor.get_block_absolute(x, y, z).filter(|&b| b != AIR)?;
            Some(((x, y, z), block))
        })
        .collect()
}

const HOUSE: [(&str, &str); 3] = [
    ("building", "house"),
    ("building:levels", "2"),
    ("roof:shape", "gabled"),
];

#[test]
fn old_houses_get_windows_eyes_or_caps_in_their_roofs_and_churches_none() {
    let marks = |world: &HashMap<(i32, i32, i32), Block>| {
        world
            .values()
            .filter(|&&b| b == GRAY_STAINED_GLASS || b == POLISHED_BLACKSTONE)
            .count()
    };
    let town = (45.80, 24.15);
    let dressed = (1..30).filter(|&id| marks(&house(&HOUSE, town, true, id)) > 0);
    assert!(dressed.count() > 3);
    let church = [("building", "church"), ("roof:shape", "gabled")];
    assert_eq!(
        marks(&house(&church, town, true, 3)),
        marks(&house(&church, town, false, 3))
    );
}
