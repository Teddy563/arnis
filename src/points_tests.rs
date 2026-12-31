use super::*;

const AREA: &str = "45.875,22.895 45.884,22.912";

fn area(scale: f64, rotation: f64) -> Area {
    Area {
        bbox: AREA.into(),
        scale,
        rotation,
        generation_mode: "geo-terrain".into(),
        flags: Vec::new(),
        one_world: false,
    }
}

/// 200 points against the generator's own steps: its transformer for the data area, then the turn
/// of the world about the middle of that transform.
#[test]
fn two_hundred_points_land_where_the_generator_puts_them() {
    let selection = LLBBox::from_str(&area(1.0, 0.0).bbox).unwrap();
    for (scale, angle) in [(1.0, 0.0), (0.5, 0.0), (2.0, 27.0), (1.0, -63.0)] {
        let place = area_place(&area(scale, angle)).unwrap();
        let spec = ProjectionSpec::local(scale);
        let data = if angle == 0.0 {
            selection
        } else {
            TurnedArea::new(&selection, angle, &spec).unwrap().data_bbox
        };
        let (transformer, frame) = spec.transformer(&data).unwrap();
        // The generator moves the map's nodes exactly like this before it places them.
        let mut elements = Vec::new();
        for i in 0..50 {
            let lat = 45.875 + 0.009 * f64::from(i * 7 % 50) / 50.0;
            let lon = 22.895 + 0.017 * f64::from(i * 13 % 50) / 50.0;
            let p = transformer.transform_point(LLPoint::new(lat, lon).unwrap());
            elements.push((lat, lon, rotate_xz_point(p.x, p.z, angle, &frame)));
        }
        for (lat, lon, expected) in elements {
            assert_eq!(
                place.frame.block(lat, lon).unwrap(),
                expected,
                "{scale} {angle}"
            );
            if angle == 0.0 {
                assert!(inside(&place.rects, expected.0, expected.1));
            }
        }
        assert!(!inside(&place.rects, 100_000, 0));
    }
}

#[test]
fn mini_blocks_are_the_maps_own_coordinates() {
    let r = Request {
        mini: true,
        ..Default::default()
    };
    let place = place_of(&r).unwrap().unwrap();
    let (x, z) = place
        .frame
        .block(-500.0 / 111_319.49, 1234.5 / 111_319.49)
        .unwrap();
    assert!((x - 1234).abs() <= 1 && (z - 500).abs() <= 1, "{x} {z}");
}

#[test]
fn names_become_safe_and_unique() {
    let mut used = HashSet::new();
    let names = [
        "Bucurelia",
        "Turnul Eiffel",
        "Școala „Ștefan” nr. 1",
        "東京",
        "bucurelia!",
        "../..\\CON",
    ];
    let got: Vec<String> = names
        .iter()
        .enumerate()
        .map(|(i, n)| slug(n, i, &mut used))
        .collect();
    assert_eq!(
        got,
        [
            "bucurelia",
            "turnul_eiffel",
            "scoala_stefan_nr_1",
            "point_4",
            "bucurelia_2",
            "con"
        ]
    );
}

fn point(name: &str, lat: f64, lon: f64) -> Point {
    Point {
        name: name.into(),
        lat,
        lon,
        yaw: Some(90.0),
    }
}

#[test]
fn the_pack_lists_every_point_and_rewrites_itself() {
    let dir = tempfile::tempdir().unwrap();
    let saves = dir.path().join("saves");
    let world = saves.join("Arnis World 1");
    std::fs::create_dir_all(&world).unwrap();
    std::fs::write(world.join("level.dat"), b"x").unwrap();
    let mut points: Vec<Point> = (0..20)
        .map(|i| point(&format!("Stop {i:02}"), 45.878, 22.9))
        .collect();
    points.push(point("Turnul \"Eiffel\" 東京", 45.879, 22.901));
    points.push(point("Far away", 10.0, 10.0));
    let r = Request {
        world: Some(world.display().to_string()),
        area: Some(area(1.0, 0.0)),
        points,
        ..Default::default()
    };
    let first = write_pack(&world, &r).unwrap();
    assert_eq!(
        first["names"].as_array().unwrap().len(),
        21,
        "the far point stays out"
    );
    let functions = world.join("datapacks/arnis_go/data/arnis/function");
    let one = std::fs::read_to_string(functions.join("go/turnul_eiffel.mcfunction")).unwrap();
    assert!(one.starts_with("function arnis_go:to/"), "{one}");
    let id = one.trim().rsplit('/').next().unwrap();
    let to = world.join(format!(
        "datapacks/arnis_go/data/arnis_go/function/to/{id}.mcfunction"
    ));
    let to = std::fs::read_to_string(to).unwrap();
    assert!(to.contains("90.0 0"), "{to}");
    write_pack(&world, &r).unwrap();
    assert_eq!(crate::go::List::load(&world).places.len(), 21);

    // Xaero's folder exists: appended with a backup; without it a file is saved.
    let commands = export(&Request {
        format: "xaero".into(),
        ..r_clone(&r)
    })
    .unwrap();
    assert!(commands["path"]
        .as_str()
        .unwrap()
        .ends_with("arnis_points_xaero.txt"));
    let mod_dir = dir.path().join("xaero/minimap");
    std::fs::create_dir_all(mod_dir.join("Arnis World 1/dim%0")).unwrap();
    let file = mod_dir.join("Arnis World 1/dim%0/mw$default_1.txt");
    std::fs::write(
        &file,
        "waypoint:Mine:M:1:2:3:4:false:0:gui.xaero_default:false:0:0:false",
    )
    .unwrap();
    export(&Request {
        format: "xaero".into(),
        ..r_clone(&r)
    })
    .unwrap();
    export(&Request {
        format: "xaero".into(),
        ..r_clone(&r)
    })
    .unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(
        text.starts_with("waypoint:Mine:") && text.lines().count() == 23,
        "{}",
        text.lines().count()
    );
    assert!(file.with_file_name("mw$default_1.arnis-backup-1").is_file());
}

fn r_clone(r: &Request) -> Request {
    Request {
        world: r.world.clone(),
        area: Some(area(1.0, 0.0)),
        points: r.points.clone(),
        ..Default::default()
    }
}

#[test]
fn another_pack_of_that_name_is_left_alone() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("level.dat"), b"x").unwrap();
    std::fs::create_dir_all(dir.path().join("datapacks/arnis_go")).unwrap();
    let r = Request {
        area: Some(area(1.0, 0.0)),
        points: vec![point("a", 45.878, 22.9)],
        ..Default::default()
    };
    assert!(write_pack(dir.path(), &r).is_err());
    assert!(dir.path().join("datapacks/arnis_go").is_dir());
}

#[test]
fn fifty_mini_points_match_the_generators_pinned_frame() {
    let r = Request {
        mini: true,
        ..Default::default()
    };
    let place = place_of(&r).unwrap().unwrap();
    // The generator's frame of a Mini Earth: Web Mercator pinned at (0, 0), scale 1.
    let pinned = WebMercatorProjection::new(0.0, 0.0, 1.0);
    let frame = Frame::Pinned(pinned);
    let spec = ProjectionSpec {
        kind: ProjectionKind::WebMercator,
        origin: Some((0.0, 0.0)),
        ..ProjectionSpec::local(1.0)
    };
    let data = LLBBox::from_str("-0.2 -0.4 0.2 0.4").unwrap();
    let (transformer, _) = spec.transformer(&data).unwrap();
    for i in 0..50 {
        let lat = -0.19 + 0.38 * f64::from(i * 7 % 50) / 50.0 + 0.000_003;
        let lon = -0.39 + 0.78 * f64::from(i * 13 % 50) / 50.0 + 0.000_003;
        let p = transformer.transform_point(LLPoint::new(lat, lon).unwrap());
        assert_eq!(
            place.frame.block(lat, lon).unwrap(),
            (p.x, p.z),
            "{lat} {lon}"
        );
        assert_eq!(frame.block(lat, lon).unwrap(), (p.x, p.z));
    }
}

#[test]
fn fifty_infinite_points_are_the_maps_own_blocks() {
    let r = Request {
        infinite: true,
        ..Default::default()
    };
    let place = place_of(&r).unwrap().unwrap();
    for i in 0..50_i32 {
        let x = (i - 25) * 319_973 + i;
        let z = (25 - i) * 299_993 - i;
        // A click in the middle of the block, as the map turns it into degrees.
        let lat = -(f64::from(z) + 0.5) / 111_319.49;
        let lon = (f64::from(x) + 0.5) / 111_319.49;
        assert_eq!(place.frame.block(lat, lon).unwrap(), (x, z));
        assert!(inside(&place.rects, x, z));
    }
}

#[test]
fn plants_and_snow_are_not_the_ground() {
    for n in [
        "minecraft:wheat",
        "minecraft:short_grass",
        "minecraft:poppy",
        "minecraft:snow",
        "oak_sapling",
        "minecraft:white_carpet",
    ] {
        assert!(open_block(n), "{n}");
    }
    for n in [
        "minecraft:water",
        "minecraft:oak_leaves",
        "minecraft:snow_block",
        "minecraft:red_mushroom_block",
        "minecraft:farmland",
        "minecraft:flower_pot",
        "minecraft:stone_slab",
        "minecraft:mushroom_stem",
        "minecraft:warped_stem",
    ] {
        assert!(!open_block(n), "{n}");
    }
}
