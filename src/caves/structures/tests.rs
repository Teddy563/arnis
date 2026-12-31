//! Tests from the module's rules and the pages named in the module headers.

use super::*;
use crate::coordinate_system::cartesian::XZBBox;
use crate::coordinate_system::geographic::LLBBox;
use clap::Parser;
use std::collections::{HashSet, VecDeque};

/// The test area: 0..SIDE on both axes, ground at Y 0, rock down to the floor.
const SIDE: i32 = 384;

fn args() -> Args {
    Args::parse_from(["arnis", "--output-dir", ".", "--bbox", "1,2,3,4", "--caves"])
}

/// A cavity of air inside the rock, so that pillars and bridges have something to span.
fn hollow(x: i32, y: i32, z: i32) -> bool {
    (x / 24 + z / 24) % 3 == 0 && (-48..-20).contains(&y)
}

fn area() -> XZBBox {
    XZBBox::rect_from_min_max(0, 0, SIDE - 1, SIDE - 1).unwrap()
}

fn rock(bbox: &XZBBox, caves: bool) -> WorldEditor<'_> {
    let llbbox = LLBBox::new(54.6, 9.9, 54.61, 9.91).unwrap();
    let mut editor = WorldEditor::new(".".into(), bbox, llbbox);
    for x in 0..SIDE {
        for z in 0..SIDE {
            editor.fill_column_absolute(STONE, x, z, terrain_floor_y() + 1, 0, false);
            if caves {
                for y in (-60..0).filter(|&y| hollow(x, y, z)) {
                    editor.clear_block_absolute(x, y, z);
                }
            }
        }
    }
    editor
}

fn run(
    editor: &mut WorldEditor,
    dug: &dyn Fn(i32, i32) -> bool,
    tiles: &[(i32, i32, i32, i32)],
) -> Counts {
    let rates = Rates::parse("mineshaft=300,dungeon=300").unwrap();
    let water = BigWaterField::empty();
    let mut all = Counts::default();
    for &(x0, x1, z0, z1) in tiles {
        let c = place_tile(editor, &args(), rates, &water, dug, None, x0, x1, z0, z1);
        for bb in c.boxes {
            if !all.boxes.contains(&bb) {
                all.boxes.push(bb);
            }
        }
        all.records.extend(c.records);
    }
    all
}

const WHOLE: [(i32, i32, i32, i32); 1] = [(0, SIDE - 1, 0, SIDE - 1)];
const PIECES: [(i32, i32, i32, i32); 4] = [
    (0, 200, 0, 180),
    (201, SIDE - 1, 0, 180),
    (0, 200, 181, SIDE - 1),
    (201, SIDE - 1, 181, SIDE - 1),
];

type Blocks = Vec<((i32, i32, i32), Option<Block>)>;

/// Every cell that is no longer the rock it was.
fn changed(editor: &WorldEditor, caves: bool) -> Blocks {
    let mut out = Vec::new();
    for x in 0..SIDE {
        for z in 0..SIDE {
            for y in terrain_floor_y() + 1..=2 {
                let was = (y <= 0 && !(caves && y >= -60 && hollow(x, y, z))).then_some(STONE);
                let is = editor.get_block_absolute(x, y, z).filter(|&b| b != AIR);
                if is != was {
                    out.push(((x, y, z), is));
                }
            }
        }
    }
    out
}

fn entities(editor: &WorldEditor) -> Vec<String> {
    let mut out: Vec<String> = (0..SIDE / 16)
        .flat_map(|cx| (0..SIDE / 16).map(move |cz| (cx, cz)))
        .flat_map(|(cx, cz)| editor.block_entities_at(cx * 16, cz * 16))
        .map(|e| {
            let mut keys: Vec<_> = e.iter().map(|(k, v)| format!("{k}={v:?}")).collect();
            keys.sort();
            keys.join(";")
        })
        .collect();
    out.sort();
    out
}

#[test]
fn same_blocks_in_pieces_and_at_any_thread_count() {
    let _floor = crate::world_editor::FLOOR_TEST_LOCK
        .lock()
        .unwrap_or_else(|p| p.into_inner());
    let bbox = area();
    let of = |threads: usize, tiles: &[(i32, i32, i32, i32)]| {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap();
        pool.install(|| {
            let mut editor = rock(&bbox, false);
            let counts = run(&mut editor, &|_, _| false, tiles);
            let things = entities(&editor);
            assert!(
                things
                    .iter()
                    .any(|e| e.contains("mob_spawner") && !e.contains("cave_spider")),
                "no monster room in the test area"
            );
            assert!(counts.records.iter().any(|r| r.kind == MINESHAFT));
            (changed(&editor, false), entities(&editor))
        })
    };
    let whole = of(1, &WHOLE);
    assert!(whole == of(24, &WHOLE), "threads change the result");
    assert!(whole == of(1, &PIECES), "pieces change the result");
}

#[test]
fn nothing_floats_chests_have_loot_and_boxes_cover() {
    let _floor = crate::world_editor::FLOOR_TEST_LOCK
        .lock()
        .unwrap_or_else(|p| p.into_inner());
    let bbox = area();
    let mut editor = rock(&bbox, true);
    let counts = run(&mut editor, &|_, _| false, &WHOLE);
    let changed = changed(&editor, true);
    for ((x, y, z), _) in &changed {
        assert!(*y <= -ROOF, "a block at Y {y} is under no roof");
        assert!(
            counts.boxes.iter().any(|b| (b.x0..=b.x1).contains(x)
                && (b.y0..=b.y1).contains(y)
                && (b.z0..=b.z1).contains(z)),
            "({x}, {y}, {z}) is in no box"
        );
    }
    // Every block placed hangs together with the rock that was there.
    let mut placed: HashSet<(i32, i32, i32)> = changed
        .iter()
        .filter(|c| c.1.is_some())
        .map(|c| c.0)
        .collect();
    assert!(placed.len() > 1000);
    let natural = |p: (i32, i32, i32)| {
        !placed.contains(&p) && editor.get_block_absolute(p.0, p.1, p.2) == Some(STONE)
    };
    let around = |(x, y, z): (i32, i32, i32)| {
        [
            (x + 1, y, z),
            (x - 1, y, z),
            (x, y + 1, z),
            (x, y - 1, z),
            (x, y, z + 1),
            (x, y, z - 1),
        ]
    };
    let mut queue: VecDeque<_> = placed
        .iter()
        .filter(|&&p| p.1 == terrain_floor_y() + 1 || around(p).iter().any(|&n| natural(n)))
        .copied()
        .collect();
    for p in &queue {
        placed.remove(p);
    }
    while let Some(p) = queue.pop_front() {
        for n in around(p) {
            if placed.remove(&n) {
                queue.push_back(n);
            }
        }
    }
    let floating: Vec<_> = placed.iter().take(5).collect();
    assert!(placed.is_empty(), "floating, e.g. {floating:?}");

    let entities = entities(&editor);
    let chests: Vec<_> = entities.iter().filter(|e| e.contains("chest")).collect();
    let spawners = entities
        .iter()
        .filter(|e| e.contains("mob_spawner"))
        .count();
    assert!(!chests.is_empty() && spawners > 0);
    assert!(chests.iter().all(|c| c.contains("LootTable=")));
}

#[test]
fn keeps_away_from_dug_columns() {
    let _floor = crate::world_editor::FLOOR_TEST_LOCK
        .lock()
        .unwrap_or_else(|p| p.into_inner());
    let bbox = area();
    let mut editor = rock(&bbox, false);
    // Stripes: a street tunnel or the sea.
    let dug = |x: i32, _: i32| x % 96 < 8;
    run(&mut editor, &dug, &WHOLE);
    let changed = changed(&editor, false);
    assert!(!changed.is_empty());
    for ((x, _, _), _) in changed {
        assert!(!dug(x, 0) && !dug(x - 1, 0) && !dug(x + 1, 0), "at x {x}");
    }
}

#[test]
fn water_low_ground_and_the_edge_of_the_run_refuse() {
    let _floor = crate::world_editor::FLOOR_TEST_LOCK
        .lock()
        .unwrap_or_else(|p| p.into_inner());
    let surface = |x: i32, _: i32| if x < 100 { 0 } else { -40 };
    let wet = |x: i32, z: i32| x == 50 && z == 50;
    let plan = Plan {
        seed: 1,
        floor: -64,
        world: Rect {
            min_x: 0,
            max_x: 199,
            min_z: 0,
            max_z: 199,
        },
        surface: &surface,
        wet: &wet,
        dug: &|_, _| false,
    };
    let at = |x0: i32, z0: i32| Bbox {
        x0,
        y0: -30,
        z0,
        x1: x0 + 8,
        y1: -23,
        z1: z0 + 8,
    };
    assert!(plan.sound(&at(10, 10)));
    assert!(!plan.sound(&at(45, 45)), "water above");
    assert!(!plan.sound(&at(41, 41)), "water beside");
    assert!(!plan.sound(&at(95, 10)), "too close under the ground");
    assert!(!plan.sound(&at(-3, 10)), "over the edge");
}

#[test]
fn kind_names() {
    let k = StructureKinds::parse("dungeon, mineshaft").unwrap();
    assert!(k.dungeon && k.mineshaft && !k.trialchamber);
    assert!(StructureKinds::parse("village").is_err());
    assert!(StructureKinds::parse("").is_err());
}

/// With the game's own files, named by ARNIS_TEST_STRUCTURE_DATA; passes without them.
#[test]
fn trial_chambers_from_the_games_files() {
    let _floor = crate::world_editor::FLOOR_TEST_LOCK
        .lock()
        .unwrap_or_else(|p| p.into_inner());
    let Some(given) = std::env::var_os("ARNIS_TEST_STRUCTURE_DATA") else {
        return;
    };
    let given = given.into_string().unwrap();
    let args = Args::parse_from([
        "arnis",
        "--output-dir",
        ".",
        "--bbox",
        "1,2,3,4",
        "--caves",
        "--structure-data",
        &given,
    ]);
    let bbox = area();
    let rates = Rates::parse("trialchamber=300").unwrap();
    let water = BigWaterField::empty();
    let of = |tiles: &[(i32, i32, i32, i32)], dug: &dyn Fn(i32, i32) -> bool| {
        let mut editor = rock(&bbox, true);
        let mut boxes = Vec::new();
        for &(x0, x1, z0, z1) in tiles {
            let c = place_tile(&mut editor, &args, rates, &water, dug, None, x0, x1, z0, z1);
            boxes.extend(c.boxes);
        }
        (changed(&editor, true), entities(&editor), boxes)
    };
    let dry = |_: i32, _: i32| false;
    let (blocks, things, boxes) = of(&WHOLE, &dry);
    let (piece_blocks, piece_things, _) = of(&PIECES, &dry);
    assert!(!boxes.is_empty(), "no chamber in the test area");
    assert!(blocks == piece_blocks, "pieces change the blocks");
    assert!(things == piece_things, "pieces change the block entities");
    for ((x, y, z), _) in &blocks {
        assert!(
            boxes.iter().any(|b| (b.x0..=b.x1).contains(x)
                && (b.y0..=b.y1).contains(y)
                && (b.z0..=b.z1).contains(z)),
            "({x}, {y}, {z}) is in no box"
        );
        assert!(*y <= -ROOF, "a block at Y {y} is under no roof");
    }
    let count = |id: &str| {
        let id = format!("minecraft:{id}\"");
        things.iter().filter(|e| e.contains(&id)).count()
    };
    println!(
        "blocks {} chambers {} chests {} barrels {} dispensers {} pots {} vaults {} trial spawners {}",
        blocks.len(),
        boxes.len(),
        count("chest"),
        count("barrel"),
        count("dispenser"),
        count("decorated_pot"),
        count("vault"),
        count("trial_spawner"),
    );
    assert!(count("trial_spawner") > 0);
    assert!(things
        .iter()
        .filter(|e| e.contains("minecraft:chest\""))
        .all(|e| e.contains("LootTable=")));

    let street = |x: i32, _: i32| x % 160 < 8;
    let (blocks, _, _) = of(&WHOLE, &street);
    for ((x, _, _), _) in blocks {
        assert!(!street(x, 0), "a block in a dug column at x {x}");
    }
}

#[test]
fn a_stronghold_site_is_built_once_whole_or_in_pieces() {
    let (bbox, water) = (area(), BigWaterField::empty());
    let lowest = |_: i32, _: i32| None;
    let site = Site {
        target: (SIDE / 2, SIDE / 2),
        lowest: &lowest,
    };
    let of = |tiles: &[(i32, i32, i32, i32)]| {
        let mut editor = rock(&bbox, false);
        let mut ids = HashSet::new();
        for &(x0, x1, z0, z1) in tiles {
            let rates = Rates::default();
            let dug = |_: i32, _: i32| false;
            let c = place_tile(
                &mut editor,
                &args(),
                rates,
                &water,
                &dug,
                Some(&site),
                x0,
                x1,
                z0,
                z1,
            );
            ids.extend(c.records.iter().map(|r| r.id));
        }
        (changed(&editor, false), ids)
    };
    let (blocks, ids) = of(&WHOLE);
    assert!(!blocks.is_empty(), "no stronghold under flat rock");
    assert!(ids.contains("stronghold"));
    assert!(blocks == of(&PIECES).0, "pieces change the blocks");
}
