//! One small quarter through the whole pipeline with every regional part on, on every side of
//! the origin. A panic in one yard stops a whole job, and a sign mistake only shows west or
//! north of (0, 0). Run it after any change to a regional part:
//! `cargo test --release --no-default-features --lib a_regional_quarter`

use crate::coordinate_system::{cartesian::XZBBox, geographic::LLBBox};
use crate::data_processing::{generate_world_with_options, GenerationOptions};
use crate::osm_parser::{ProcessedElement, ProcessedNode, ProcessedWay};
use crate::world_editor::WorldFormat;
use clap::Parser as _;

const SIZE: i32 = 208;
/// Kits of very different parts, by their middle.
const PLACES: [(&str, f64, f64); 8] = [
    ("Segovia", 40.950, -4.125),
    ("Lima", -12.046, -77.030),
    ("Nairobi", -1.286, 36.820),
    ("Kyoto", 35.005, 135.765),
    ("Djenne", 13.905, -4.555),
    ("Viscri", 46.055, 25.088),
    ("Mumbai", 19.045, 72.855),
    ("Houston", 29.740, -95.390),
];

#[derive(Default)]
struct Map {
    elements: Vec<ProcessedElement>,
    next: u64,
    origin: (i32, i32),
}

impl Map {
    fn node(&mut self, (x, z): (i32, i32), tags: &[(&str, &str)]) -> ProcessedNode {
        self.next += 1;
        ProcessedNode {
            id: self.next,
            tags: tag_map(tags).into(),
            x: self.origin.0 + x,
            z: self.origin.1 + z,
        }
    }

    fn way(&mut self, points: &[(i32, i32)], tags: &[(&str, &str)]) {
        let nodes = points.iter().map(|&p| self.node(p, &[])).collect();
        self.next += 1;
        self.elements.push(ProcessedElement::Way(ProcessedWay {
            id: self.next,
            nodes,
            tags: tag_map(tags),
        }));
    }

    /// A closed ring, its first node again at the end.
    fn area(&mut self, x: i32, z: i32, w: i32, d: i32, tags: &[(&str, &str)]) {
        self.way(&[(x, z), (x + w, z), (x + w, z + d), (x, z + d)], tags);
        if let Some(ProcessedElement::Way(way)) = self.elements.last_mut() {
            way.nodes.push(way.nodes[0].clone());
        }
    }

    fn point(&mut self, at: (i32, i32), tags: &[(&str, &str)]) {
        let node = self.node(at, tags);
        self.elements.push(ProcessedElement::Node(node));
    }
}

fn tag_map(tags: &[(&str, &str)]) -> std::collections::HashMap<String, String> {
    tags.iter()
        .map(|&(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

/// Streets every 52 blocks with a row of houses along each, and a field at one end.
fn quarter(origin: (i32, i32)) -> Vec<ProcessedElement> {
    let mut map = Map {
        origin,
        next: 1000,
        ..Map::default()
    };
    let kinds: [&[(&str, &str)]; 14] = [
        &[("building", "house")],
        &[("building", "yes")],
        &[("building", "apartments")],
        &[("building", "yes"), ("shop", "bakery")],
        &[("building", "apartments"), ("building:levels", "6")],
        &[("building", "retail")],
        &[("building", "house"), ("start_date", "1890")],
        &[("building", "office"), ("building:levels", "14")],
        &[("building", "mosque")],
        &[("building", "church")],
        &[("building", "school")],
        &[("building", "farm")],
        &[("building", "industrial")],
        &[("building", "detached"), ("building:levels", "2")],
    ];
    map.area(2, 2, 150, 204, &[("landuse", "residential")]);
    map.area(154, 2, 50, 60, &[("landuse", "farmland")]);
    map.area(154, 64, 50, 40, &[("landuse", "orchard")]);
    map.area(154, 106, 50, 40, &[("leisure", "park")]);
    map.area(154, 148, 50, 56, &[("landuse", "meadow")]);
    for (i, z) in [26, 78, 130, 182].into_iter().enumerate() {
        let kind = ["primary", "residential", "residential", "unclassified"][i];
        let name = format!("Street {i}");
        let tags = [
            ("highway", kind),
            ("name", name.as_str()),
            ("sidewalk", "both"),
            ("lit", "yes"),
        ];
        map.way(&[(0, z), (76, z + 2), (152, z)], &tags);
        for x in [20, 90, 140] {
            map.point((x, z + 6), &[("natural", "tree")]);
        }
        map.point((50, z + 6), &[("highway", "street_lamp")]);
    }
    map.way(&[(76, 0), (76, 207)], &[("highway", "footway")]);
    map.way(&[(153, 0), (153, 207)], &[("power", "line")]);
    let mut n = 0;
    for z in [6, 34, 58, 86, 110, 138, 162, 190] {
        let mut x = 6;
        while x < 144 {
            let (w, d) = ([5, 9, 12, 20][n * 7 % 4], [6, 10, 13][n * 5 % 3]);
            if !(60..=80).contains(&x) && !(60..=80).contains(&(x + w)) {
                map.area(x, z, w, d, kinds[n % kinds.len()]);
            }
            // Rows, and houses with a yard between them.
            x += w + [0, 7, 11][n / 3 % 3];
            n += 1;
        }
    }
    map.elements
}

#[test]
fn a_regional_quarter_builds_on_every_side_of_the_origin() {
    // This process reads the tests' small table; one of its own reads the shipped kits.
    let run = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", "--nocapture"])
        .arg("regional_quarter_tests::with_the_shipped_kits")
        .env(
            "ARNIS_REGIONAL_KITS",
            concat!(env!("CARGO_MANIFEST_DIR"), "/assets/regional/kits.bin"),
        )
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&run.stdout);
    let last: String = said
        .lines()
        .rev()
        .take(40)
        .fold(String::new(), |a, l| format!("{l}\n{a}"));
    assert!(
        run.status.success() && said.contains("quarters built: 32"),
        "{last}\n{}",
        String::from_utf8_lossy(&run.stderr)
    );
}

#[test]
#[ignore = "a_regional_quarter_builds_on_every_side_of_the_origin runs it"]
fn with_the_shipped_kits() {
    let base = std::env::temp_dir().join(format!("arnis-quarter-{}", std::process::id()));
    std::fs::create_dir_all(&base).unwrap();
    let mut built = 0;
    for (name, lat, lon) in PLACES {
        for (x, z) in [(301, 301), (-509, 301), (301, -509), (-509, -509)] {
            println!("{name} at {x} {z}");
            let half = f64::from(SIZE) / 2.0 / 111_320.0;
            let wide = half / lat.to_radians().cos();
            let llbbox = LLBBox::new(lat - half, lon - wide, lat + half, lon + wide).unwrap();
            let args = crate::args::Args::parse_from([
                "arnis",
                "--bbox",
                "1,2,3,4",
                "--mode",
                "geo-only",
                "--ground-level",
                "0",
                "--interior",
                "--offline",
                "--regional-style",
                "on",
            ]);
            let path = crate::world_utils::create_new_world(&base).unwrap();
            let made = generate_world_with_options(
                quarter((x, z)),
                XZBBox::rect_from_min_max(x, z, x + SIZE - 1, z + SIZE - 1).unwrap(),
                llbbox,
                crate::ground::Ground::new_flat(0),
                &args,
                GenerationOptions {
                    path: path.into(),
                    format: WorldFormat::JavaAnvil,
                    level_name: None,
                    spawn_point: None,
                    luanti_game: None,
                    ground_level: 0,
                    facades: Default::default(),
                    preview_turn: None,
                },
                Default::default(),
                Default::default(),
                Default::default(),
            );
            assert!(made.is_ok(), "{name} at {x} {z}: {made:?}");
            built += 1;
        }
    }
    let _ = std::fs::remove_dir_all(&base);
    println!("quarters built: {built}");
}
