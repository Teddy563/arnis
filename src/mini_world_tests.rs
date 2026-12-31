use super::update::{steps, untouched};
use super::*;

#[test]
fn versions_compare_by_number() {
    assert!(triple("3.10.0") > triple("3.9.9"));
    assert!(triple("v10") > triple("v9"));
    assert!(check_generator(&json!("99.0.0")).is_err());
    assert!(check_generator(&json!("1.0")).is_ok());
    assert!(check_generator(&Value::Null).is_ok());
}

#[test]
fn names_from_a_server_stay_in_their_folder() {
    for bad in ["../x", "/etc/x", ".hidden", "a\\b", "c:x", ""] {
        assert!(!plain_name(bad), "{bad}");
    }
    assert!(plain_path("v1/1000/data/"));
    assert!(!plain_path("v1/../data"));
}

fn data_set(dir: &Path) {
    let mut files = serde_json::Map::new();
    for name in ["heights.pmtiles", "heights-vanilla.pmtiles"] {
        std::fs::write(dir.join(name), name).unwrap();
        files.insert(
            name.into(),
            json!({"bytes": name.len(), "sha256": format!("{:x}", Sha256::digest(name))}),
        );
    }
    let manifest = json!({
        "scale": 1000, "version": 1, "date": "2026-12-28",
        "bounds": [-0.16, -0.08, 0.16, 0.08], "files": files,
    });
    std::fs::write(dir.join("manifest.json"), manifest.to_string()).unwrap();
}

fn run(extra: &[&str]) -> Result<Vec<String>, String> {
    let argv: Vec<OsString> = ["arnis"].iter().chain(extra).map(Into::into).collect();
    Ok(expand(argv)?
        .iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect())
}

#[test]
fn one_option_writes_the_long_command() {
    let (data, saves) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    std::env::set_var("XDG_CACHE_HOME", saves.path().join("cache"));
    data_set(data.path());
    let d = format!("--mini-data={}", data.path().display());
    let out = format!("--output-dir={}", saves.path().display());

    let long = run(&["--mini-world=1000", &d, &out, "--threads", "2"]).unwrap();
    for want in [
        "--one-world",
        "--world-name=Arnis World 1 [Mini] 1-1000",
        "--origin=0,0",
        "--bbox=-0.08,-0.16,0.08,0.16",
        "--ground-level=-32",
        "--vanilla-height",
        "--regional-style=on",
        "--unit-regions=8",
    ] {
        assert!(long.iter().any(|a| a == want), "{want} missing in {long:?}");
    }
    assert!(
        !long.iter().any(|a| a.starts_with("--threads=")),
        "the given one wins"
    );
    let args = Args::try_parse_from(&long).unwrap();
    assert!(args.one_world && args.vanilla_height && args.mini_earth.is_some());
    // A piece of a job gets the long command back untouched.
    let again: Vec<&str> = long[1..].iter().map(String::as_str).collect();
    assert_eq!(run(&again).unwrap(), long);

    let tall = run(&["--mini-world=1000", "--mini-height=tall", &d, &out]).unwrap();
    assert!(tall.iter().any(|a| a == "--ground-level=-62"));
    assert!(!tall.iter().any(|a| a == "--vanilla-height"));

    assert!(run(&["--mini-world=500", &d, &out])
        .unwrap_err()
        .contains("holds 1:1000"));
    assert!(run(&["--mini-world=250", &d, &out]).is_err());
    assert!(run(&["--mini-world=1000", &d, &out, "--bbox=1,1,2,2"])
        .unwrap_err()
        .contains("leaves"));
    // A changed file is refused.
    std::fs::write(data.path().join("heights.pmtiles"), "heights.pmtileX").unwrap();
    assert!(run(&["--mini-world=1000", &d, &out])
        .unwrap_err()
        .contains("changed"));
}

#[test]
fn update_leaves_opened_regions() {
    let dir = tempfile::tempdir().unwrap();
    let chunk = |inhabited: i64, saved: i64| {
        #[derive(serde::Serialize)]
        struct C {
            #[serde(rename = "InhabitedTime")]
            i: i64,
            #[serde(rename = "LastUpdate")]
            s: i64,
        }
        let nbt = fastnbt::to_bytes(&C {
            i: inhabited,
            s: saved,
        })
        .unwrap();
        // One chunk, uncompressed (type 3), in sector 2.
        let mut file = vec![0u8; 3 * 4096];
        file[0..4].copy_from_slice(&(2u32 << 8 | 1).to_be_bytes());
        file[8192..8196].copy_from_slice(&(nbt.len() as u32 + 1).to_be_bytes());
        file[8196] = 3;
        file[8197..8197 + nbt.len()].copy_from_slice(&nbt);
        file
    };
    for (x, bytes) in [
        (0, chunk(0, 0)),
        (1, chunk(5, 0)),
        (2, chunk(0, 90)),
        (3, vec![1; 100]),
    ] {
        std::fs::write(dir.path().join(format!("r.{x}.0.mca")), bytes).unwrap();
    }
    assert!(untouched(dir.path(), 0, 0));
    for x in 1..=3 {
        assert!(!untouched(dir.path(), x, 0), "region {x}");
    }
}

#[test]
fn rebuild_parts_stay_on_untouched_regions_and_areas() {
    let free = [(0, 0), (1, 0), (0, 1), (1, 1), (3, 0)];
    let got = steps(&free, &[[100, 100, 5000, 900]]);
    let boxes: Vec<_> = got.iter().flat_map(|s| s.boxes.clone()).collect();
    assert_eq!(boxes, [[100, 100, 1023, 900], [1536, 100, 2047, 511]]);
    assert_eq!(
        got.iter().map(|s| s.regions.len()).sum::<usize>(),
        free.len()
    );
}

#[test]
fn worlds_are_called_arnis_mini_with_a_colon_in_the_level_name() {
    assert_eq!(level_name("Arnis Mini 1-1000"), "Arnis Mini 1:1000");
    assert_eq!(level_name("Arnis Mini 1-500 (2)"), "Arnis Mini 1:500 (2)");
    assert_eq!(
        level_name("Arnis Mini - Deva 1-500"),
        "Arnis Mini - Deva 1-500"
    );
}

#[test]
fn mini_and_infinite_worlds_are_numbered_like_the_others_with_a_tag() {
    use crate::world_utils::tagged_world_folder;
    let saves = tempfile::tempdir().unwrap();
    let new = |_: &std::path::Path| false;
    let any = |_: &std::path::Path| true;
    let at = |tag: &str, place: &str, same: &dyn Fn(&std::path::Path) -> bool| {
        tagged_world_folder(saves.path(), tag, place, same)
    };
    let add = |name: &str| std::fs::create_dir(saves.path().join(name)).unwrap();

    assert_eq!(at("Mini", "Parilla", &new), "Arnis World 1 [Mini] Parilla");
    assert_eq!(at("Mini", "1-1000", &new), "Arnis World 1 [Mini] 1-1000");
    assert_eq!(at("Infinite", "", &new), "Arnis World 1 [Infinite]");
    // The tag stays whole; the place gives way, within 30 characters of level name.
    assert_eq!(
        at("Mini", "Charlottenburg", &new),
        "Arnis World 1 [Mini] Charlott"
    );
    assert_eq!(
        at("Mini", "St. Ives: a/b", &new),
        "Arnis World 1 [Mini] St. Ives"
    );
    assert_eq!(
        level_name("Arnis World 1 [Mini] Parilla"),
        "Arnis World 1 [Mini]: Parilla"
    );
    assert_eq!(
        level_name("Arnis World 2 [Mini] 1-1000"),
        "Arnis World 2 [Mini]: 1:1000"
    );
    assert_eq!(
        level_name("Arnis World 3 [Infinite]"),
        "Arnis World 3 [Infinite]"
    );

    // One row of numbers for all Arnis worlds, and the same world is taken up again.
    add("Arnis World 1: Berlin");
    add("Arnis World 2 [Mini] Parilla");
    assert_eq!(at("Mini", "Parilla", &any), "Arnis World 2 [Mini] Parilla");
    assert_eq!(at("Mini", "Parilla", &new), "Arnis World 3 [Mini] Parilla");
    assert_eq!(at("Mini", "Deva", &any), "Arnis World 3 [Mini] Deva");
    assert_eq!(at("Infinite", "", &any), "Arnis World 3 [Infinite]");
    let folder = crate::world_utils::create_new_world_with_name(saves.path(), None).unwrap();
    assert!(folder.ends_with("Arnis World 3"), "{folder}");

    // A world made under an earlier name keeps it.
    assert_eq!(
        folder_name(saves.path(), "", 1000),
        "Arnis World 4 [Mini] 1-1000"
    );
}
