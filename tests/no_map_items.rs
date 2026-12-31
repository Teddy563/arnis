//! `--map-items false`: no entity, sign or banner in the world, the names in `streets/`.
//! Offline, from a made-up street corner with one of everything that used to spawn them.
use fastanvil::Region;
use fastnbt::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

const NODES: &[(&str, &[(&str, &str)])] = &[
    ("bus", &[("highway", "bus_stop"), ("name", "Corner Stop")]),
    ("signals", &[("highway", "traffic_signals")]),
    ("stop", &[("highway", "stop")]),
    ("hydrant", &[("emergency", "fire_hydrant")]),
    (
        "map",
        &[("tourism", "information"), ("information", "board")],
    ),
    (
        "post",
        &[("tourism", "information"), ("information", "guidepost")],
    ),
    ("billboard", &[("advertising", "billboard")]),
    ("column", &[("advertising", "column")]),
    ("flag", &[("advertising", "flag")]),
    ("box", &[("advertising", "poster_box")]),
    ("station", &[("railway", "station"), ("name", "北京站")]),
    ("tram", &[("railway", "tram_stop"), ("name", "Corner Tram")]),
    ("bin", &[("amenity", "recycling")]),
    (
        "vending",
        &[("amenity", "vending_machine"), ("vending", "drinks")],
    ),
    (
        "statue",
        &[("historic", "memorial"), ("memorial", "statue")],
    ),
    ("shop", &[("shop", "bakery"), ("name", "Bread")]),
    ("village", &[("place", "village"), ("name", "Cornerton")]),
];

/// Two crossing streets, a railway over one of them, a hospital, and a row of `NODES`.
fn osm() -> String {
    let mut s = String::from(
        "<osm version=\"0.6\"><bounds minlat=\"54.63\" minlon=\"9.93\" maxlat=\"54.634\" maxlon=\"9.937\"/>",
    );
    let mut node = |id: usize, lat: f64, lon: f64, tags: &[(&str, &str)]| {
        s.push_str(&format!(
            "<node id=\"{id}\" version=\"1\" lat=\"{lat}\" lon=\"{lon}\">"
        ));
        for (k, v) in tags {
            s.push_str(&format!("<tag k=\"{k}\" v=\"{v}\"/>"));
        }
        s.push_str("</node>");
    };
    node(1, 54.632, 9.9305, &[]);
    node(2, 54.632, 9.9335, &[("highway", "traffic_signals")]);
    node(3, 54.632, 9.9365, &[]);
    node(4, 54.6305, 9.9335, &[]);
    node(5, 54.6335, 9.9335, &[]);
    node(6, 54.6305, 9.9355, &[]);
    node(7, 54.632, 9.9355, &[("railway", "level_crossing")]);
    node(8, 54.6335, 9.9355, &[]);
    for (i, (lat, lon)) in [
        (54.6325, 9.931),
        (54.6325, 9.9318),
        (54.633, 9.9318),
        (54.633, 9.931),
    ]
    .into_iter()
    .enumerate()
    {
        node(10 + i, lat, lon, &[]);
    }
    for (i, (_, tags)) in NODES.iter().enumerate() {
        node(
            100 + i,
            54.6317 - 0.0001 * (i % 3) as f64,
            9.9307 + 0.00025 * i as f64,
            tags,
        );
    }
    for (id, nodes, tags) in [
        (
            1,
            &[1, 2, 7, 3][..],
            &[
                ("highway", "primary"),
                ("name", "Long Road"),
                ("maxspeed", "50"),
                ("ref", "B 1"),
            ][..],
        ),
        (
            2,
            &[4, 2, 5],
            &[
                ("highway", "residential"),
                ("name", "Short Street"),
                ("oneway", "yes"),
            ],
        ),
        (3, &[6, 7, 8], &[("railway", "rail")]),
        (
            4,
            &[10, 11, 12, 13, 10],
            &[
                ("building", "hospital"),
                ("amenity", "hospital"),
                ("name", "Clinic"),
                ("height", "20"),
                ("addr:housenumber", "7"),
            ],
        ),
    ] {
        s.push_str(&format!("<way id=\"{id}\" version=\"1\">"));
        for n in nodes {
            s.push_str(&format!("<nd ref=\"{n}\"/>"));
        }
        for (k, v) in tags {
            s.push_str(&format!("<tag k=\"{k}\" v=\"{v}\"/>"));
        }
        s.push_str("</way>");
    }
    s + "</osm>"
}

fn files(dir: &Path, ext: &str, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            files(&p, ext, out);
        } else if p.extension().is_some_and(|x| x == ext) {
            out.push(p);
        }
    }
}

/// Counts every entity and every sign and banner block or block entity.
fn walk(v: &Value, counts: &mut (usize, usize)) {
    match v {
        Value::Compound(m) => {
            for (k, v) in m {
                match v {
                    Value::List(l) if k == "entities" || k == "Entities" => counts.0 += l.len(),
                    Value::String(s)
                        if (k == "Name" || k == "id")
                            && ["sign", "banner"].iter().any(|e| s.ends_with(e)) =>
                    {
                        counts.1 += 1
                    }
                    _ => walk(v, counts),
                }
            }
        }
        Value::List(l) => l.iter().for_each(|v| walk(v, counts)),
        _ => {}
    }
}

struct Run {
    entities: usize,
    signs: usize,
    maps: usize,
    streets: String,
}

fn run(map_items: bool) -> Run {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("corner.osm");
    std::fs::write(&file, osm()).unwrap();
    let out = tmp.path().join("out");
    std::fs::create_dir_all(&out).unwrap();
    let run = Command::new(env!("CARGO_BIN_EXE_arnis"))
        .env("ARNIS_CACHE_ROOT", tmp.path().join("cache"))
        .env("ARNIS_NO_UPDATE_CHECK", "1")
        // No network: `--offline` would refuse the area for its missing land cover.
        .env("HTTP_PROXY", "http://127.0.0.1:9")
        .env("HTTPS_PROXY", "http://127.0.0.1:9")
        .args([
            "--mode",
            "geo-only",
            "--overture",
            "false",
            "--signage",
            "full",
        ])
        .args(["--canopy-height", "false", "--threads", "2"])
        .args([
            "--bbox",
            "54.63,9.93,54.634,9.937",
            "--map-items",
            &map_items.to_string(),
        ])
        .arg("--file")
        .arg(&file)
        .arg("--output-dir")
        .arg(&out)
        .output()
        .expect("run arnis");
    assert!(
        run.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    let mut regions = Vec::new();
    files(&out, "mca", &mut regions);
    assert!(!regions.is_empty());
    let mut counts = (0, 0);
    for path in regions {
        let mut region = Region::from_stream(std::fs::File::open(&path).unwrap()).unwrap();
        for chunk in region.iter().flatten() {
            walk(&fastnbt::from_bytes(&chunk.data).unwrap(), &mut counts);
        }
    }
    let (mut maps, mut json) = (Vec::new(), Vec::new());
    files(&out, "dat", &mut maps);
    files(&out, "json", &mut json);
    maps.retain(|p| {
        let name = p.file_stem().unwrap().to_string_lossy().into_owned();
        name.trim_start_matches("map_").parse::<u32>().is_ok()
    });
    json.retain(|p| p.parent().is_some_and(|d| d.ends_with("streets")));
    json.sort();
    Run {
        entities: counts.0,
        signs: counts.1,
        maps: maps.len(),
        streets: json
            .iter()
            .map(|p| std::fs::read_to_string(p).unwrap())
            .collect(),
    }
}

#[test]
fn map_items_off_leaves_blocks_and_names_only() {
    let on = run(true);
    println!(
        "on: {} entities, {} signs, {} maps",
        on.entities, on.signs, on.maps
    );
    assert!(on.entities > 10 && on.signs > 0 && on.maps > 5 && on.streets.is_empty());
    let off = run(false);
    println!(
        "off: {} entities, {} signs, {} maps\n{}",
        off.entities, off.signs, off.maps, off.streets
    );
    assert_eq!((off.entities, off.signs, off.maps), (0, 0, 0));
    for want in [
        "\"street\",\"Long Road\\nShort Street\"",
        "\"station\",\"北京站\"",
        "\"station\",\"Corner Stop\"",
        "\"place\",\"Cornerton\"",
        "\"Short Street\":[[",
    ] {
        assert!(off.streets.contains(want), "{want} in {}", off.streets);
    }
}
