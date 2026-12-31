use super::*;
use crate::coordinate_system::cartesian::XZBBox;
use crate::coordinate_system::geographic::LLBBox;

#[test]
fn records_the_same_whole_and_in_pieces() {
    let area = XZBBox::rect_from_min_max(0, 0, 127, 127).unwrap();
    let ll = || LLBBox::new(0.0, 0.0, 0.001, 0.001).unwrap();
    let records = [Record {
        kind: RUINED_PORTAL,
        id: "ruined_portal",
        bb: Bbox {
            x0: 56,
            y0: 1,
            z0: 8,
            x1: 70,
            y1: 9,
            z1: 20,
        },
    }];
    let chunks = |e: &mut WorldEditor| -> Vec<String> {
        let mut out = Vec::new();
        for cx in 0..8 {
            for cz in 0..8 {
                if let Some(c) = e.chunk(cx, cz) {
                    if let Some(s) = c.other.get("structures") {
                        out.push(format!("{cx} {cz} {s:?}"));
                    }
                }
            }
        }
        out
    };
    let mut whole = WorldEditor::new("/dev/null/unused".into(), &area, ll());
    assert_eq!(write_records(&mut whole, &records, (0, 127, 0, 127)), 1);
    let want = chunks(&mut whole);
    // Chunks 3 and 4 in x, 0 and 1 in z.
    assert_eq!(want.len(), 4);
    let mut pieces = WorldEditor::new("/dev/null/unused".into(), &area, ll());
    let n: usize = [(0, 63), (64, 127)]
        .into_iter()
        .map(|(a, b)| write_records(&mut pieces, &records, (a, b, 0, 127)))
        .sum();
    assert_eq!(n, 1);
    assert_eq!(chunks(&mut pieces).len(), 4);
}

#[test]
fn the_pack_leaves_nothing_to_generate() {
    let dir = tempfile::tempdir().unwrap();
    let dim = dir
        .path()
        .join("datapacks/cells/data/x/dimension/cell.json");
    put(
        &dim,
        &json!({"generator": {"type": "minecraft:flat", "settings": {"structure_overrides": []}}}),
    )
    .unwrap();
    install(dir.path(), &[RUINED_PORTAL, DUNGEON]).unwrap();
    install(dir.path(), &[STRONGHOLD]).unwrap();
    let data = dir.path().join("datapacks/arnis_structures/data");
    let read = |p: &str| read_json(&data.join(p)).unwrap();
    let theirs = read("minecraft/worldgen/structure_set/ruined_portals.json");
    assert_eq!(theirs["structures"].as_array().unwrap().len(), 1);
    let ours = read("arnis/worldgen/structure_set/ruined_portals.json");
    assert_eq!(ours["placement"]["spacing"], 1);
    for s in ours["structures"].as_array().unwrap() {
        let id = s["structure"].as_str().unwrap().replace("minecraft:", "");
        let def = read(&format!("minecraft/worldgen/structure/{id}.json"));
        assert_eq!(def["start_pool"], "minecraft:empty");
    }
    let dim = read_json(&dim).unwrap();
    assert_eq!(
        dim["generator"]["settings"]["structure_overrides"],
        json!(["arnis:ruined_portals", "arnis:strongholds"])
    );
}

#[test]
fn kinds_without_their_files_are_left_out() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("data/minecraft/structure/igloo")).unwrap();
    let mut r = Rates::parse("all").unwrap();
    r.drop_without_files(Some(dir.path()));
    assert!(r.get(RUINED_PORTAL) == 0 && r.get(DUNGEON) == 100);
    assert_eq!(r.get(9), 100);
    r.drop_without_files(None);
    assert!(r.get(9) == 0 && r.surface() && r.underground());
}
