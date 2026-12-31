use super::*;
use crate::coordinate_system::geographic::LLBBox;
use crate::element_processing::bridges::BridgeSurfaceMap;
use crate::ground::test_support::ground_with_water_over;
use crate::osm_parser::ProcessedWay;
use crate::world_editor::WorldEditor;

const N: i32 = 320;

fn way(id: u64, tags: &[(&str, &str)], points: &[(i32, i32)]) -> ProcessedElement {
    let closed = points.len() > 2 && points[0] == points[points.len() - 1];
    let node = |(k, &(x, z)): (usize, &(i32, i32))| ProcessedNode {
        id: if closed && k + 1 == points.len() {
            id * 100
        } else {
            id * 100 + k as u64
        },
        tags: Default::default(),
        x,
        z,
    };
    ProcessedElement::Way(ProcessedWay {
        id,
        nodes: points.iter().enumerate().map(node).collect(),
        tags: tags
            .iter()
            .map(|&(k, v)| (k.to_string(), v.to_string()))
            .collect(),
    })
}

fn rect(
    id: u64,
    tags: &[(&str, &str)],
    (x0, z0, x1, z1): (i32, i32, i32, i32),
) -> ProcessedElement {
    way(
        id,
        tags,
        &[(x0, z0), (x1, z0), (x1, z1), (x0, z1), (x0, z0)],
    )
}

/// Streets and houses on both sides of water from z0 to z1.
fn town(z0: i32, z1: i32) -> Vec<ProcessedElement> {
    let street = [("highway", "primary"), ("surface", "asphalt")];
    let mut out = vec![
        way(1, &street, &[(0, z0 - 6), (N, z0 - 6)]),
        way(2, &street, &[(0, z1 + 6), (N, z1 + 6)]),
    ];
    for k in 0..16 {
        let x = k * 20;
        out.push(rect(
            100 + k as u64,
            &[("building", "yes")],
            (x, z0 - 54, x + 17, z0 - 14),
        ));
        out.push(rect(
            200 + k as u64,
            &[("building", "yes")],
            (x, z1 + 14, x + 17, z1 + 54),
        ));
    }
    out
}

struct Case {
    ground: Ground,
    field: BigWaterField,
    area: XZBBox,
}

/// Water at level 0 from z0 to z1 in land that is `land` high, all of it `elements`.
fn case(z0: i32, z1: i32, land: f32, elements: &[ProcessedElement]) -> (Case, bool) {
    let area = XZBBox::rect_from_min_max(0, 0, N - 1, N - 1).unwrap();
    let wet = move |z: usize| (z0..=z1).contains(&(z as i32));
    let heights = (0..N as usize)
        .map(|z| vec![if wet(z) { 0.0 } else { land }; N as usize])
        .collect();
    let mut ground = ground_with_water_over(heights, |_, z| wet(z));
    let channels = ChannelShape::default();
    let edges = raise_banks(&mut ground, elements, &area, channels, None, |_, _| {
        (44.43, 26.1)
    });
    let mut field = super::super::compute_big_water_field(
        &ground,
        &area,
        &Default::default(),
        Default::default(),
        1.0,
    );
    let found = edges.is_some();
    if let Some(edges) = edges {
        field.set_edges(edges);
    }
    (
        Case {
            ground,
            field,
            area,
        },
        found,
    )
}

/// The world of a case: ground, water dug by the field, then the edges.
fn built(case: &Case) -> WorldEditor<'_> {
    let llbbox = LLBBox::new(44.4, 26.0, 44.41, 26.01).unwrap();
    let mut editor = WorldEditor::new("/dev/null/unused".into(), &case.area, llbbox);
    editor.set_ground(std::sync::Arc::new(case.ground.clone()));
    for z in 0..N {
        for x in 0..N {
            let y = case.ground.level(XZPoint::new(x, z));
            let deep = if case.field.dist_at(x, z) > 0 {
                case.field.depth_at(x, z) + 1
            } else {
                0
            };
            for q in y - 12..=y {
                let block = if q > y - deep { WATER } else { DIRT };
                editor.set_block_absolute(block, x, q, z, None, Some(&[]));
            }
        }
    }
    let all = (0, N - 1, 0, N - 1);
    let decks = BridgeSurfaceMap::empty();
    build(
        &mut editor,
        &case.ground,
        (0, 0),
        &case.field,
        case.field.edges.as_ref().unwrap(),
        &decks,
        all,
    );
    editor
}

/// Columns whose water has air beside or below it.
fn leaks(editor: &WorldEditor) -> usize {
    let is = |x: i32, y: i32, z: i32, b: Block| {
        editor.check_for_block_absolute(x, y, z, Some(&[b]), None)
    };
    let mut n = 0;
    for z in 1..N - 1 {
        for x in 1..N - 1 {
            for y in -8..=6 {
                if is(x, y, z, WATER) {
                    let open = |x: i32, y: i32, z: i32| {
                        editor.get_block_absolute(x, y, z).is_none_or(|b| b == AIR)
                    };
                    n += usize::from(
                        open(x, y - 1, z) || AROUND.iter().any(|(dx, dz)| open(x + dx, y, z + dz)),
                    );
                }
            }
        }
    }
    n
}

fn kind_at(case: &Case, x: i32, z: i32) -> (Kind, u8) {
    let c = case.field.edges.as_ref().unwrap().at(x, z);
    (Kind::of(c.kind), c.drop)
}

fn level(case: &Case, x: i32, z: i32) -> i32 {
    case.ground.level(XZPoint::new(x, z))
}

#[test]
fn a_city_river_runs_in_a_deep_channel_with_steps_and_a_bare_bed() {
    let mut map = town(150, 169);
    map.push(rect(
        5,
        &[
            ("natural", "water"),
            ("water", "river"),
            ("lining", "concrete"),
        ],
        (0, 150, N, 169),
    ));
    let (case, found) = case(150, 169, 0.0, &map);
    assert!(found);
    assert_eq!(kind_at(&case, 160, 149), (Kind::Channel, 2));
    assert_eq!(
        (level(&case, 160, 149), level(&case, 160, 160)),
        (2, 0),
        "two over the water"
    );
    assert_eq!(
        (level(&case, 160, 141), level(&case, 160, 100)),
        (2, 0),
        "level, then back down"
    );
    // No jump on the way out.
    assert!(
        (100..149).all(|z| (0..=1).contains(&(level(&case, 160, z + 1) - level(&case, 160, z))))
    );
    let editor = built(&case);
    let at = |y: i32, z: i32| editor.get_block_absolute(160, y, z).unwrap_or(AIR);
    assert_eq!([at(1, 150), at(2, 150)], [SMOOTH_STONE, AIR]);
    assert_eq!([at(0, 151), at(1, 151)], [SMOOTH_STONE, AIR]);
    assert_eq!(
        [at(0, 152), at(-2, 152), at(-3, 152)],
        [WATER, WATER, SMOOTH_STONE]
    );
    assert_eq!(at(3, 149), IRON_BARS);
    assert_eq!(leaks(&editor), 0);
}

#[test]
fn a_wide_city_river_has_high_quays_with_a_walk_where_the_land_is_high() {
    let water = rect(
        5,
        &[("natural", "water"), ("water", "river")],
        (0, 120, N, 189),
    );
    let mut map = town(120, 189);
    map.push(water);
    // Land a block over the water at 16 blocks out says about three where it was not drawn down.
    let (case, _) = case(120, 189, 1.6, &map);
    assert_eq!(kind_at(&case, 160, 119), (Kind::Quay, 3));
    let editor = built(&case);
    let x = (100..200).find(|&x| editor.get_block_absolute(x, 2, 120) == Some(LADDER));
    let x = x.expect("a ladder from the walk to the street");
    let at = |x: i32, y: i32, z: i32| editor.get_block_absolute(x, y, z).unwrap_or(AIR);
    assert_eq!(
        [at(x, 1, 120), at(x, 1, 122), at(x, 0, 124)],
        [STONE_BRICKS, STONE_BRICKS, WATER]
    );
    assert_eq!(
        [at(x, 1, 123), at(x, 3, 120), at(x, 4, 119)],
        [LADDER, LADDER, AIR]
    );
    assert_eq!(at(x + 5, 4, 119), STONE_BRICK_WALL);
    assert_eq!(leaks(&editor), 0);
}

#[test]
fn canals_stand_a_block_under_their_rim() {
    let mut map = town(150, 164);
    map.push(rect(
        5,
        &[("natural", "water"), ("water", "canal")],
        (0, 150, N, 164),
    ));
    let (city, _) = case(150, 164, 0.0, &map);
    assert_eq!(kind_at(&city, 160, 149), (Kind::Canal, 1));
    assert!(
        (150..=164).all(|z| city.field.depth_at(160, z) == 2),
        "straight walls"
    );
    let editor = built(&city);
    let at = |x: i32, y: i32, z: i32| editor.get_block_absolute(x, y, z).unwrap_or(AIR);
    assert_eq!(
        [at(160, 1, 149), at(160, 0, 149), at(160, 2, 149)],
        [POLISHED_ANDESITE, STONE_BRICKS, AIR]
    );
    assert_eq!(leaks(&editor), 0);

    let (country, _) = case(150, 159, 0.0, &map[map.len() - 1..]);
    assert_eq!(kind_at(&country, 160, 149), (Kind::Towpath, 1));
    assert_eq!(leaks(&built(&country)), 0);
}

#[test]
fn a_flood_channel_is_concrete_with_a_thread_of_water() {
    let bed = [
        ("natural", "water"),
        ("water", "river"),
        ("lining", "concrete"),
        ("intermittent", "yes"),
    ];
    let (case, _) = case(120, 180, 0.0, &[rect(5, &bed, (0, 120, N, 180))]);
    assert_eq!(kind_at(&case, 160, 119), (Kind::Flood, 4));
    let editor = built(&case);
    let water: Vec<i32> = (120..=180)
        .filter(|&z| editor.check_for_block_absolute(160, 0, z, Some(&[WATER]), None))
        .collect();
    assert!((3..=14).contains(&water.len()), "{water:?}");
    assert!(editor.check_for_block_absolute(160, 1, 135, Some(&[SMOOTH_STONE]), None));
    assert_eq!(leaks(&editor), 0);
}

#[test]
fn a_lock_stands_full_between_its_gates() {
    let mut map = vec![way(
        5,
        &[("waterway", "canal"), ("width", "9")],
        &[(0, 154), (N - 1, 154)],
    )];
    map.push(way(
        6,
        &[("waterway", "canal"), ("lock", "yes"), ("width", "9")],
        &[(140, 154), (180, 154)],
    ));
    let (case, _) = case(150, 158, 0.0, &map);
    assert_eq!(kind_at(&case, 160, 149), (Kind::Lock, 2));
    let editor = built(&case);
    let at = |x: i32, y: i32| editor.get_block_absolute(x, y, 154).unwrap_or(AIR);
    assert_eq!([at(160, 1), at(100, 1)], [WATER, AIR], "two levels");
    let gates = (100..220).filter(|&x| at(x, 1) == SPRUCE_PLANKS).count();
    assert_eq!(gates, 2);
    assert_eq!(leaks(&editor), 0);
}

#[test]
fn gates_drawn_as_points_close_a_chamber_too() {
    let gate = |id: u64, x: i32| {
        ProcessedElement::Node(ProcessedNode {
            id,
            tags: [("waterway".to_string(), "lock_gate".to_string())].into(),
            x,
            z: 154,
        })
    };
    let canal = way(
        5,
        &[("waterway", "canal"), ("width", "9")],
        &[(0, 154), (N - 1, 154)],
    );
    let (case, _) = case(150, 158, 0.0, &[canal, gate(1, 150), gate(2, 175)]);
    let editor = built(&case);
    let at = |x: i32, y: i32| editor.get_block_absolute(x, y, 154).unwrap_or(AIR);
    assert_eq!(
        [at(160, 1), at(150, 1), at(175, 1), at(100, 1), at(200, 1)],
        [WATER, SPRUCE_PLANKS, SPRUCE_PLANKS, AIR, AIR]
    );
    assert_eq!(leaks(&editor), 0);
}

#[test]
fn lakes_country_rivers_and_a_lonely_shore_stay_as_they_are() {
    let lake = rect(
        5,
        &[("natural", "water"), ("water", "lake")],
        (0, 150, N, 169),
    );
    let mut by_lake = town(150, 169);
    by_lake.push(lake);
    assert!(!case(150, 169, 0.0, &by_lake).1);
    let river = rect(
        5,
        &[("natural", "water"), ("water", "river")],
        (0, 150, N, 169),
    );
    assert!(!case(150, 169, 0.0, &[river]).1);
}

#[test]
fn a_job_beside_another_finds_the_same_edges() {
    let shift = 137;
    let mut map = town(150, 169);
    map.push(rect(
        5,
        &[("natural", "water"), ("water", "river")],
        (-400, 150, 800, 169),
    ));
    // Houses only in the west: the kind changes along the river.
    map.retain(|e| !matches!(e, ProcessedElement::Way(w) if w.tags.contains_key("building") && w.nodes[0].x > 150));
    let run = |x0: i32| {
        let area = XZBBox::rect_from_min_max(x0, 0, x0 + N - 1, N - 1).unwrap();
        let heights = (0..N).map(|_| vec![0.0; N as usize]).collect();
        let mut ground = ground_with_water_over(heights, |_, z| (150..=169).contains(&z));
        let edges = raise_banks(
            &mut ground,
            &map,
            &area,
            ChannelShape::default(),
            None,
            |_, _| (44.43, 26.1),
        );
        (ground, edges.unwrap())
    };
    let (a, b) = (run(0), run(shift));
    for z in 100..220 {
        for x in shift + 96..N - 96 {
            let at = |r: &(Ground, Edges), x0: i32| {
                let c = r.1.at(x, z);
                (r.0.level(XZPoint::new(x - x0, z)), c.kind, c.drop, c.step)
            };
            assert_eq!(at(&a, 0), at(&b, shift), "{x} {z}");
        }
    }
}

#[test]
fn the_ditch_of_a_polder_lies_a_block_under_its_fields() {
    let pieces = [(0, 157, 140, 162), (144, 157, 300, 162)];
    let map = pieces.map(|r| rect(5, &[("natural", "water")], r));
    let (case, _) = case(157, 161, 0.0, &map);
    assert_eq!(kind_at(&case, 80, 156), (Kind::Ditch, 1));
    assert_eq!((level(&case, 80, 156), level(&case, 80, 159)), (1, 0));
    assert_eq!(leaks(&built(&case)), 0);
}

#[test]
fn a_sill_stands_where_a_channel_drops_to_its_next_reach() {
    let area = XZBBox::rect_from_min_max(0, 0, N - 1, N - 1).unwrap();
    let wet = |z: i32| (150..=169).contains(&z);
    // Two blocks down half way along.
    let heights = (0..N)
        .map(|_| (0..N).map(|x| if x < 160 { 2.0 } else { 0.0 }).collect())
        .collect();
    let mut ground = ground_with_water_over(heights, |_, z| wet(z as i32));
    let mut map = town(150, 169);
    map.push(rect(
        5,
        &[
            ("natural", "water"),
            ("water", "river"),
            ("lining", "concrete"),
        ],
        (0, 150, N, 169),
    ));
    let edges = raise_banks(
        &mut ground,
        &map,
        &area,
        ChannelShape::default(),
        None,
        |_, _| (44.43, 26.1),
    );
    let mut field = super::super::compute_big_water_field(
        &ground,
        &area,
        &Default::default(),
        Default::default(),
        1.0,
    );
    field.set_edges(edges.unwrap());
    let case = Case {
        ground,
        field,
        area,
    };
    let editor = built(&case);
    let at = |x: i32, y: i32| editor.get_block_absolute(x, y, 160).unwrap_or(AIR);
    let sill = (150..170)
        .find(|&x| at(x, 2) == SMOOTH_STONE)
        .expect("a sill");
    assert_eq!(
        [at(sill - 1, 2), at(sill + 1, 1), at(sill + 1, 0)],
        [WATER, AIR, WATER]
    );
    assert_eq!(leaks(&editor), 0);
}

#[test]
fn a_country_river_keeps_its_own_levels() {
    let area = XZBBox::rect_from_min_max(0, 0, N - 1, N - 1).unwrap();
    // The bed's middle is level; its sides run up two blocks to the land.
    let up = |z: i32| (((z - 160).abs() - 10).max(0) as f32 * 0.4).min(2.0);
    let heights = (0..N).map(|z| vec![up(z); N as usize]).collect();
    let mut ground = ground_with_water_over(heights, |_, z| (144..=176).contains(&z));
    let river = rect(
        5,
        &[("natural", "water"), ("water", "river")],
        (0, 144, N, 177),
    );
    let before = ground.clone();
    let edges = raise_banks(
        &mut ground,
        &[river],
        &area,
        ChannelShape::default(),
        None,
        |_, _| (44.43, 26.1),
    );
    assert!(edges.is_none(), "a country river");
    for z in 0..N {
        let at = XZPoint::new(160, z);
        assert_eq!(ground.level_exact(at), before.level_exact(at), "{z}");
    }
}

#[test]
fn water_the_map_names_no_kind_of_goes_by_its_line_its_level_and_its_shape() {
    let lines = |f: Flow| {
        let mut n = [0; FLOWS];
        n[f as usize] = 40;
        n
    };
    let none = [0; FLOWS];
    assert_eq!(named(&lines(Flow::Canal), 9000.0, 10.0, false), Flow::Canal);
    assert_eq!(
        named(&none, 9000.0, 10.0, false),
        Flow::River,
        "long for its width"
    );
    assert_eq!(
        named(&none, 9000.0, 10.0, true),
        Flow::Sea,
        "a harbour basin"
    );
    assert_eq!(named(&none, 900.0, 10.0, true), Flow::Still, "a pond");
    assert_eq!(
        named(&none, 900.0, 3.0, true),
        Flow::Ditch,
        "between fields"
    );
    assert_eq!(named(&none, 0.0, 40.0, false), Flow::River);
    assert_eq!(named(&lines(Flow::Sea), 0.0, 40.0, false), Flow::Sea);
}

#[test]
fn the_kind_follows_the_map() {
    let e = Evidence {
        flow: Flow::River,
        built: 0.3,
        urban: 0.0,
        streets: 0.3,
        beside: 0.9,
        walled: 0.0,
        half: 60.0,
        rise: f64::NAN,
        concrete: false,
        seasonal: false,
        boats: false,
        lock: false,
        dry: false,
        low: false,
    };
    assert_eq!(decide(&e), (Kind::Quay, 2));
    assert_eq!(
        decide(&Evidence { rise: 9.0, ..e }),
        (Kind::Quay, 3),
        "houses in the height data"
    );
    let deep = Evidence {
        half: 9.0,
        rise: 2.0,
        ..e
    };
    assert_eq!(decide(&deep).0, Kind::Quay);
    let green = Evidence { rise: 0.1, ..deep };
    assert_eq!(decide(&green), (Kind::Brook, 1), "as low as its lawns");
    assert_eq!(
        decide(&Evidence {
            half: 9.0,
            concrete: true,
            ..e
        }),
        (Kind::Channel, 2)
    );
    // Low for months and no promenade is not a concrete bed by itself.
    let low = Evidence {
        low: true,
        urban: 0.7,
        built: 0.1,
        beside: 0.3,
        ..e
    };
    assert_ne!(decide(&low).0, Kind::Flood);
    assert_eq!(decide(&Evidence { built: 0.02, ..e }).0, Kind::Natural);
    assert_eq!(
        decide(&Evidence {
            built: 0.02,
            urban: 0.8,
            ..e
        })
        .0,
        Kind::Quay,
        "a square"
    );
    assert_eq!(
        decide(&Evidence {
            built: 0.02,
            walled: 0.8,
            ..e
        })
        .0,
        Kind::Quay
    );
    let houses = Evidence {
        half: 4.0,
        streets: 0.1,
        ..e
    };
    assert_eq!(
        decide(&Evidence {
            rise: 1.8,
            ..houses
        }),
        (Kind::Brook, 1),
        "an old town"
    );
    assert_eq!(decide(&houses), (Kind::Brook, 1), "a village");
    assert_eq!(
        decide(&Evidence {
            streets: 0.25,
            rise: 2.0,
            ..houses
        }),
        (Kind::Quay, 2),
        "two streets"
    );
    assert_eq!(
        decide(&Evidence {
            streets: 0.25,
            concrete: true,
            ..houses
        }),
        (Kind::Channel, 2),
        "two streets, lined"
    );
    let open = Evidence {
        built: 0.0,
        urban: 0.2,
        beside: 1.0,
        half: 14.0,
        rise: -0.2,
        ..e
    };
    assert_eq!(
        decide(&Evidence {
            concrete: true,
            ..open
        }),
        (Kind::Channel, 2),
        "wide streets with a park behind"
    );
    let yards = Evidence {
        built: 0.1,
        urban: 0.9,
        beside: 0.1,
        half: 25.0,
        low: true,
        ..e
    };
    assert_eq!(
        decide(&Evidence {
            concrete: true,
            ..yards
        }),
        (Kind::Flood, 4)
    );
    assert_eq!(
        decide(&Evidence {
            beside: 1.0,
            ..yards
        })
        .0,
        Kind::Quay,
        "a promenade"
    );
    assert_eq!(
        decide(&Evidence {
            flow: Flow::Canal,
            built: 0.0,
            ..e
        })
        .0,
        Kind::Ship
    );
    assert_eq!(
        decide(&Evidence {
            flow: Flow::Canal,
            built: 0.0,
            half: 6.0,
            dry: true,
            ..e
        })
        .0,
        Kind::Ditch
    );
    assert_eq!(
        decide(&Evidence {
            flow: Flow::Brook,
            half: 1.5,
            built: 0.1,
            ..e
        }),
        (Kind::Brook, 1)
    );
}

#[test]
fn a_ship_canal_is_as_wide_from_every_cell_of_its_bank() {
    let map = [rect(
        5,
        &[("natural", "water"), ("water", "canal")],
        (0, 110, 300, 200),
    )];
    let (case, _) = case(110, 199, 0.0, &map);
    let kinds: Vec<_> = (60..240).map(|x| kind_at(&case, x, 109).0).collect();
    assert!(kinds.iter().all(|&k| k == Kind::Ship), "{kinds:?}");
}

/// Heights and water of a case as they were, and after the banks were raised.
fn changed(
    heights: Vec<Vec<f32>>,
    wet: impl Fn(usize, usize) -> bool + Copy,
    map: &[ProcessedElement],
) -> usize {
    let area = XZBBox::rect_from_min_max(0, 0, N - 1, N - 1).unwrap();
    let mut ground = ground_with_water_over(heights, wet);
    let before = ground.clone();
    raise_banks(
        &mut ground,
        map,
        &area,
        ChannelShape::default(),
        None,
        |_, _| (46.6, 7.9),
    );
    let cells = (0..N).flat_map(|z| (0..N).map(move |x| XZPoint::new(x, z)));
    let same = |&at: &XZPoint| {
        before.level_exact(at) == ground.level_exact(at)
            && before.water_level(at) == ground.water_level(at)
            && before.cover_class(at) == ground.cover_class(at)
    };
    cells.filter(|at| !same(at)).count()
}

/// A river that winds and falls through open country, with land that rises beside it.
#[test]
fn a_natural_river_stays_as_it_is() {
    let middle = |x: usize| 160.0 + 30.0 * (x as f32 / 40.0).sin();
    for (half, name) in [(3.0f32, "stream"), (9.0, "river"), (30.0, "river")] {
        let wet = move |x: usize, z: usize| (z as f32 - middle(x)).abs() <= half;
        let heights = (0..N as usize)
            .map(|z| {
                let up = |x: usize| ((z as f32 - middle(x)).abs() - half).max(0.0) * 0.05;
                (0..N as usize)
                    .map(|x| 9.0 - (x / 40) as f32 + up(x))
                    .collect()
            })
            .collect::<Vec<Vec<f32>>>();
        let line: Vec<(i32, i32)> = (0..=16)
            .map(|k| (k * 20, middle(k as usize * 20) as i32))
            .collect();
        for river in ["Dâmbovița", "Lütschine"] {
            let map = [
                way(5, &[("waterway", name), ("name", river)], &line),
                way(6, &[("highway", "track")], &[(0, 60), (N, 60)]),
            ];
            assert_eq!(changed(Vec::clone(&heights), wet, &map), 0, "{name} {half}");
        }
    }
}

/// A stream too narrow or steep for the field runs into a river with built banks: every column
/// of its line keeps its ground, and no bank is built on it.
#[test]
fn a_stream_keeps_its_water_beside_a_raised_bank() {
    let mut map = town(150, 160);
    map.push(rect(
        5,
        &[("natural", "water"), ("water", "river")],
        (0, 150, N, 160),
    ));
    map.push(way(7, &[("waterway", "stream")], &[(100, 60), (100, 150)]));
    let (case, _) = case(150, 160, 0.0, &map);
    assert_ne!(kind_at(&case, 60, 149).0, Kind::Natural);
    for z in 90..149 {
        assert!(!case.ground.is_built_bank(XZPoint::new(100, z)), "{z}");
        assert_eq!(level(&case, 100, z), 0, "{z}");
    }
}

/// Bumps in the heights, a bridge's deck among them, leave no island in a lined bed: the floor is
/// flat across, with one notch of water, and the sides fall one block in two.
#[test]
fn the_floor_of_a_flood_channel_is_flat_from_side_to_side() {
    let area = XZBBox::rect_from_min_max(0, 0, N - 1, N - 1).unwrap();
    let bump = |x: usize, z: usize| (140..152).contains(&x) && (100..150).contains(&z);
    let wet = move |x: usize, z: usize| (100..=190).contains(&z) && !bump(x, z);
    let heights = (0..N as usize)
        .map(|z| {
            (0..N as usize)
                .map(|x| {
                    if bump(x, z) {
                        7.0
                    } else if x < 200 {
                        1.0
                    } else {
                        0.0
                    }
                })
                .collect()
        })
        .collect();
    let mut ground = ground_with_water_over(heights, wet);
    let tags = [
        ("natural", "water"),
        ("water", "river"),
        ("surface", "concrete"),
    ];
    let map = [
        rect(5, &tags, (0, 100, N, 190)),
        way(
            6,
            &[(MARK, "river"), ("surface", "concrete")],
            &[(0, 145), (N, 145)],
        ),
    ];
    let edges = raise_banks(
        &mut ground,
        &map,
        &area,
        ChannelShape::default(),
        None,
        |_, _| (34.0, -118.2),
    );
    let mut field = super::super::compute_big_water_field(
        &ground,
        &area,
        &Default::default(),
        Default::default(),
        1.0,
    );
    field.set_edges(edges.expect("banks"));
    let case = Case {
        ground,
        field,
        area,
    };
    let editor = built(&case);
    let solid = |x: i32, y: i32, z: i32| {
        !editor.check_for_block_absolute(x, y, z, Some(&[AIR, WATER]), None)
            && editor.get_block_absolute(x, y, z).is_some()
    };
    for (x, level) in [(100, 1), (145, 1), (260, 0)] {
        for z in (112..=140).chain(150..=178) {
            assert!(solid(x, level + 1, z) && !solid(x, level + 2, z), "{x} {z}");
        }
        assert!(
            editor.check_for_block_absolute(x, level, 145, Some(&[WATER]), None),
            "{x}"
        );
    }
    assert_eq!(leaks(&editor), 0);
}

/// A river and a brook that go under a street: bars at the mouth, still water behind them, and
/// stone all round.
#[test]
fn water_that_goes_underground_ends_at_a_barred_mouth() {
    for (z0, z1, kind) in [(150, 172, "river"), (159, 161, "stream")] {
        let mut map = town(z0, z1);
        map.push(way(5, &[("waterway", kind)], &[(0, 160), (150, 160)]));
        map.push(way(
            6,
            &[("waterway", kind), ("tunnel", "culvert")],
            &[(150, 160), (N, 160)],
        ));
        map.push(rect(
            7,
            &[("natural", "water"), ("water", "river")],
            (0, z0, 150, z1),
        ));
        let area = XZBBox::rect_from_min_max(0, 0, N - 1, N - 1).unwrap();
        let wet = move |x: usize, z: usize| x <= 150 && (z0..=z1).contains(&(z as i32));
        let heights = (0..N as usize)
            .map(|z| {
                let up = |x: usize| if wet(x, z) { 0.0 } else { 3.0 };
                (0..N as usize).map(up).collect()
            })
            .collect();
        let mut ground = ground_with_water_over(heights, wet);
        let shape = ChannelShape::default();
        let edges = raise_banks(&mut ground, &map, &area, shape, None, |_, _| (44.43, 26.1));
        let edges = edges.expect("edges");
        assert!(!edges.mouths.is_empty(), "{kind}");
        let mut field = super::super::compute_big_water_field(
            &ground,
            &area,
            &Default::default(),
            Default::default(),
            1.0,
        );
        field.set_edges(edges);
        let case = Case {
            ground,
            field,
            area,
        };
        let editor = built(&case);
        let at = |x: i32| editor.get_block_absolute(x, 0, 158 + i32::from(kind == "stream") * 2);
        let bars = (145..156)
            .find(|&x| at(x) == Some(IRON_BARS))
            .expect("bars");
        assert!((1..4).all(|k| at(bars + k) == Some(WATER)), "{kind}");
        assert!(
            (4..8).any(|k| !matches!(at(bars + k), Some(WATER | AIR) | None)),
            "{kind}"
        );
        assert_eq!(leaks(&editor), 0, "{kind}");
    }
}

#[test]
fn a_falling_stream_is_steep_and_a_flat_one_or_a_canal_is_not() {
    let area = XZBBox::rect_from_min_max(0, 0, N - 1, N - 1).unwrap();
    let map = whole(&area);
    let line = |kind: &str| vec![way(1, &[("waterway", kind)], &[(10, 160), (300, 160)])];
    let marked = |elements: &[ProcessedElement], fall: f64| {
        let shape = ChannelShape::default();
        let bits = steep_reaches(
            elements,
            shape,
            &map,
            &area,
            |_, _, _| false,
            |x, _| f64::from(x) * fall,
        );
        bits.iter().any(|&w| w != 0)
    };
    assert!(marked(&line("river"), 0.02));
    assert!(!marked(&line("river"), 0.005));
    assert!(!marked(&line("canal"), 0.02));
}
