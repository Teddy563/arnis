use super::*;
use crate::bedrock_block_map::{to_bedrock_block_with_properties, BedrockBlockStateValue};
use crate::coordinate_system::cartesian::XZBBox;
use crate::element_processing::building_test_support::test_editor;
use std::collections::HashSet;

const WIDE: Bbox = Bbox {
    x0: -120,
    y0: -55,
    z0: -120,
    x1: 120,
    y1: 20,
    z1: 120,
};

type At = (i32, i32, i32);

/// One room with every exit open and nothing left out by chance.
fn alone(kind: Kind) -> (Room, Blocks) {
    let mut room = Room::new(kind, (0, 0, 0), (0, 1));
    room.open = 0xff;
    let mut out = Blocks::new();
    rooms::draw(&room, 1, &mut out);
    (room, out)
}

fn count(out: &Blocks, name: &str) -> usize {
    out.values().filter(|c| c.name == name).count()
}

fn bricks(out: &Blocks) -> usize {
    out.values()
        .filter(|c| c.name.ends_with("stone_bricks"))
        .count()
}

fn passable(name: &str) -> bool {
    matches!(
        name,
        "air"
            | "cobweb"
            | "ladder"
            | "torch"
            | "wall_torch"
            | "stone_button"
            | "oak_door"
            | "iron_door"
    )
}

/// The tables of "Structure Pieces" on the wiki page, each with every exit open.
#[test]
fn rooms_hold_what_the_wiki_counts() {
    let check = |kind: Kind, brick: usize, rest: &[(&str, usize)]| {
        let (_, out) = alone(kind);
        assert_eq!(bricks(&out), brick, "{kind:?}: bricks");
        for (name, n) in rest {
            assert_eq!(count(&out, name), *n, "{kind:?}: {name}");
        }
    };
    check(
        Kind::Portal,
        704,
        &[
            ("iron_bars", 39),
            ("lava", 15),
            ("stone_brick_stairs", 8),
            ("end_portal_frame", 12),
            ("spawner", 1),
        ],
    );
    check(Kind::SpiralStairs, 187, &[("smooth_stone_slab", 6)]);
    check(Kind::StraightStairs, 275, &[("cobblestone_stairs", 18)]);
    // The page's table says 536 and its own layer plans hold 537. The 36 slabs count a double slab twice.
    check(
        Kind::FiveWay,
        537,
        &[("smooth_stone_slab", 27), ("wall_torch", 1)],
    );
    // Bars and doors: a door is two blocks.
    check(Kind::Prison, 300, &[("iron_bars", 20), ("iron_door", 4)]);
    check(Kind::Altar, 115, &[("stone_brick_slab", 7), ("chest", 1)]);
    check(Kind::Plain, 406, &[]);
    check(Kind::Fountain, 406 + 19, &[]);
    check(
        Kind::Pillar,
        406 + 3,
        &[("smooth_stone_slab", 8), ("wall_torch", 4)],
    );
    check(
        Kind::Store,
        406,
        &[
            ("cobblestone", 51),
            ("oak_planks", 40),
            ("ladder", 3),
            ("chest", 1),
            ("wall_torch", 1),
        ],
    );
    check(
        Kind::LibrarySmall,
        627,
        &[
            ("bookshelf", 161),
            ("oak_planks", 32),
            ("wall_torch", 8),
            ("chest", 1),
        ],
    );
    // The page says 895 bricks; the closed shell of its plans has 897.
    check(
        Kind::LibraryLarge,
        897,
        &[
            ("bookshelf", 233),
            ("oak_planks", 166),
            ("oak_fence", 46),
            ("wall_torch", 8),
            ("torch", 6),
            ("ladder", 7),
            ("chest", 2),
        ],
    );
    let (_, fountain) = alone(Kind::Fountain);
    let sources = fountain
        .values()
        .filter(|c| c.name == "water" && c.states == [("level", "0")]);
    assert_eq!(sources.count(), 1);
}

#[test]
fn the_portal_can_be_lit_whichever_way_its_room_lies() {
    for heading in [(0, 1), (0, -1), (1, 0), (-1, 0)] {
        let room = Room::new(Kind::Portal, (7, -3, 40), heading);
        let mut out = Blocks::new();
        rooms::draw(&room, 5, &mut out);
        let (mx, my, mz) = room.at(5, 3, 10);
        let mut seen = 0;
        for (&(x, y, z), cell) in out.iter().filter(|(_, c)| c.name == "end_portal_frame") {
            let facing = cell.states.iter().find(|s| s.0 == "facing").unwrap().1;
            let (dx, dz) = (mx - x, mz - z);
            let inwards = match facing {
                "north" => dz == -2 && dx.abs() < 2,
                "south" => dz == 2 && dx.abs() < 2,
                "west" => dx == -2 && dz.abs() < 2,
                _ => dx == 2 && dz.abs() < 2,
            };
            assert!(inwards && y == my, "{heading:?} {facing} at {dx} {dz}");
            seen += 1;
        }
        assert_eq!(seen, 12);
        for dx in -1..=1 {
            for dz in -1..=1 {
                assert_eq!(out[&(mx + dx, my, mz + dz)].name, "air");
                assert_eq!(out[&(mx + dx, my - 1, mz + dz)].name, "air");
                assert_eq!(out[&(mx + dx, my - 2, mz + dz)].name, "lava");
            }
        }
    }
}

#[test]
fn layouts_keep_the_rules_of_the_wiki() {
    let mut kinds = HashSet::new();
    let (mut eyes, mut frames) = (0, 0);
    for seed in 0..60 {
        let p = plan(seed, WIDE).unwrap_or_else(|| panic!("seed {seed}: none"));
        assert!(p.rooms.len() >= ENOUGH, "seed {seed}: {}", p.rooms.len());
        assert_eq!(p.rooms[0].kind, Kind::SpiralStairs);
        let (wx, wy, wz) = p.way_in;
        let before = |&(x, y, z): &At| (x - wx).abs() < 3 && (z - wz).abs() < 3 && y >= wy;
        assert!(!p.blocks.keys().any(before), "seed {seed}: way in blocked");
        assert_eq!(p.rooms[1].kind, Kind::FiveWay);
        for (i, r) in p.rooms.iter().enumerate() {
            kinds.insert(r.kind);
            assert!(within(&r.bb, &WIDE) && within(&r.bb, &p.bb));
            assert!(
                p.rooms[..i].iter().all(|o| !meets(&o.bb, &r.bb)),
                "seed {seed}: {:?} overlaps",
                r.kind
            );
            match r.kind {
                Kind::Portal => assert!(r.depth > 5 && r.door == Door::Grates),
                Kind::LibraryLarge | Kind::LibrarySmall => assert!(r.depth > 4),
                _ => {}
            }
        }
        for kind in kinds.iter().copied() {
            let n = p
                .rooms
                .iter()
                .filter(|r| family(r.kind) == family(kind))
                .count();
            assert!(n <= most(kind), "seed {seed}: {n} of {kind:?}");
        }
        let floors: HashSet<i32> = p.rooms.iter().map(|r| r.bb.y0).collect();
        assert!(floors.len() >= 2, "seed {seed}: one storey");
        assert_eq!(p.rooms.iter().filter(|r| r.kind == Kind::Portal).count(), 1);
        for c in p.blocks.values().filter(|c| c.name == "end_portal_frame") {
            frames += 1;
            eyes += usize::from(c.states.contains(&("eye", "true")));
        }
    }
    assert_eq!(kinds.len(), 16, "{kinds:?}");
    let share = eyes as f64 / frames as f64;
    assert!(
        (0.07..0.13).contains(&share),
        "{share} of the frames have an eye"
    );
}

/// Everything written lies in a room, and only walls touch the rock, apart from the start's entrance
/// and the few gaps in corridor walls.
#[test]
fn nothing_is_open_to_the_outside_but_the_start_and_the_gaps() {
    for seed in 0..40 {
        let p = plan(seed, WIDE).unwrap();
        let mut outward = 0;
        for (&(x, y, z), cell) in &p.blocks {
            let room = p
                .rooms
                .iter()
                .find(|r| within(&bbox((x, y, z), (x, y, z)), &r.bb))
                .unwrap_or_else(|| panic!("seed {seed}: {} outside every room", cell.name));
            if !passable(cell.name) && !matches!(cell.name, "lava" | "water") {
                continue;
            }
            let open = [
                (1, 0, 0),
                (-1, 0, 0),
                (0, 1, 0),
                (0, -1, 0),
                (0, 0, 1),
                (0, 0, -1),
            ]
            .iter()
            .any(|d| !p.blocks.contains_key(&(x + d.0, y + d.1, z + d.2)));
            if !open || room.depth == 0 {
                continue;
            }
            assert!(
                matches!(room.kind, Kind::Corridor | Kind::TurnLeft | Kind::TurnRight),
                "seed {seed}: {} of {:?} is open at {x} {y} {z}",
                cell.name,
                room.kind
            );
            outward += 1;
        }
        assert!(outward < 40, "seed {seed}: {outward} gaps");
    }
}

/// Whoever comes down the start's stairs can walk to every room, the portal's stairs included.
#[test]
fn every_room_can_be_reached_on_foot() {
    for seed in 0..40 {
        let p = plan(seed, WIDE).unwrap();
        let is = |at: At| p.blocks.get(&at).is_some_and(|c| passable(c.name));
        let ladder = |at: At| p.blocks.get(&at).is_some_and(|c| c.name == "ladder");
        let half = |at: At| p.blocks.get(&at).is_some_and(|c| c.name.ends_with("_slab"));
        // Feet in a cell that is free or a slab, with room for the head.
        let stands = |at: At| {
            let (x, y, z) = at;
            let under = p.blocks.get(&(x, y - 1, z)).map(|c| c.name);
            (is(at) || half(at))
                && is((x, y + 1, z))
                && (half(at) || ladder(at) || under.is_some_and(|n| !passable(n) && n != "lava"))
        };
        let start = p.rooms[0].at(2, 7, 0);
        assert!(stands(start), "seed {seed}: no footing at the start");
        let mut seen = HashSet::from([start]);
        let mut next = vec![start];
        while let Some((x, y, z)) = next.pop() {
            let mut go = |at: At| {
                if stands(at) && seen.insert(at) {
                    next.push(at);
                }
            };
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                go((x + dx, y, z + dz));
                go((x + dx, y + 1, z + dz));
                if is((x + dx, y + 1, z + dz)) {
                    go((x + dx, y - 1, z + dz));
                }
            }
            if ladder((x, y, z)) {
                go((x, y + 1, z));
            }
        }
        for r in p.rooms.iter().filter(|r| r.kind != Kind::Filler) {
            assert!(
                seen.iter().any(|&at| within(&bbox(at, at), &r.bb)),
                "seed {seed}: {:?} of depth {} cannot be reached",
                r.kind,
                r.depth
            );
        }
        let portal = p.rooms.iter().find(|r| r.kind == Kind::Portal).unwrap();
        assert!(
            seen.contains(&portal.at(5, 4, 7)),
            "seed {seed}: portal steps"
        );
    }
}

/// Every torch, ladder and button has its wall, every door its floor, every torch on its foot its foot.
#[test]
fn nothing_hangs_in_the_air() {
    for seed in 0..40 {
        let p = plan(seed, WIDE).unwrap();
        for (&(x, y, z), cell) in &p.blocks {
            let facing = cell.states.iter().find(|s| s.0 == "facing").map(|s| s.1);
            let back = match facing {
                Some("north") => (x, y, z + 1),
                Some("south") => (x, y, z - 1),
                Some("west") => (x + 1, y, z),
                _ => (x - 1, y, z),
            };
            let on = match cell.name {
                "wall_torch" | "ladder" | "stone_button" => back,
                "torch" | "oak_door" | "iron_door" | "chest" => (x, y - 1, z),
                _ => continue,
            };
            let holds = &p.blocks[&on];
            assert!(
                !passable(holds.name) || holds.name == cell.name && cell.name.ends_with("door"),
                "seed {seed}: {} on {} at {x} {y} {z}",
                cell.name,
                holds.name
            );
        }
        let chests = p.blocks.values().filter(|c| c.name == "chest");
        assert!(chests.clone().all(|c| matches!(c.extra, Extra::Loot(_))));
    }
}

#[test]
fn a_box_too_small_gets_none_and_a_forbidden_part_stays_empty() {
    let small = Bbox {
        x1: -106,
        z1: -80,
        ..WIDE
    };
    assert!(plan(3, small).is_none());
    let sea = Bbox { x0: 25, ..WIDE };
    let free = |b: &Bbox| !meets(b, &sea);
    let mut some = 0;
    for seed in 0..10 {
        if let Some(p) = plan_where(seed, WIDE, &free) {
            assert!(p.blocks.keys().all(|at| at.0 < 25));
            some += 1;
        }
    }
    assert!(some > 5, "{some} of 10");
}

/// Everything the editor holds in the box, block entities included.
fn held(editor: &WorldEditor, area: (i32, i32, i32, i32)) -> Vec<String> {
    let mut all = Vec::new();
    for x in area.0..=area.1 {
        for z in area.2..=area.3 {
            for y in WIDE.y0..=WIDE.y1 {
                if let Some(b) = editor.get_block_absolute(x, y, z) {
                    // A compound prints its keys in any order.
                    let mut states = match editor.block_properties_absolute(x, y, z) {
                        Some(Value::Compound(m)) => {
                            m.iter().map(|(k, v)| format!("{k}={v:?}")).collect()
                        }
                        _ => Vec::new(),
                    };
                    states.sort();
                    all.push(format!("{x} {y} {z} {} {states:?}", b.name()));
                }
            }
        }
    }
    for x in (area.0..=area.1).step_by(16) {
        for z in (area.2..=area.3).step_by(16) {
            for e in editor.block_entities_at(x, z) {
                let mut keys: Vec<_> = e.iter().map(|(k, v)| format!("{k}={v:?}")).collect();
                keys.sort();
                all.push(format!("{keys:?}"));
            }
        }
    }
    all.sort();
    all
}

#[test]
fn pieces_and_threads_give_the_whole() {
    let area = (-128, 127, -128, 127);
    let bounds = XZBBox::rect_from_min_max(-128, -128, 127, 127).unwrap();
    let whole = {
        let mut editor = test_editor(&bounds);
        write(&mut editor, &plan(11, WIDE).unwrap(), area);
        held(&editor, area)
    };
    let tiles: Vec<_> = (0..4)
        .flat_map(|i| (0..4).map(move |k| (i * 64 - 128, k * 64 - 128)))
        .collect();
    let piece = |&(x, z): &(i32, i32)| {
        let tile = (x, x + 63, z, z + 63);
        let mut editor = test_editor(&bounds);
        write(&mut editor, &plan(11, WIDE).unwrap(), tile);
        assert_eq!(
            held(&editor, area),
            held(&editor, tile),
            "wrote outside its piece"
        );
        held(&editor, tile)
    };
    for threads in [1, 6] {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap();
        let mut pieces: Vec<String> = pool.install(|| {
            use rayon::prelude::*;
            tiles.par_iter().flat_map(piece).collect()
        });
        pieces.sort();
        assert!(pieces == whole, "{threads} threads differ");
    }
}

#[test]
fn bedrock_gets_every_block_with_the_right_states() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/bedrock_block_states.json"
    );
    let json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let convert = |cell: &Cell| {
        let b = with_states(cell).unwrap_or_else(|| panic!("{} is no block", cell.name));
        assert_eq!(b.block.name(), cell.name);
        to_bedrock_block_with_properties(b.block, b.properties.as_deref())
    };
    for seed in 0..12 {
        for cell in plan(seed, WIDE).unwrap().blocks.values() {
            let b = convert(cell);
            let known = json["blocks"][&b.name]
                .as_object()
                .unwrap_or_else(|| panic!("{} is not a Bedrock block", b.name));
            assert_eq!(known.len(), b.states.len(), "{}", b.name);
            for (key, value) in &b.states {
                let value = match value {
                    BedrockBlockStateValue::String(v) => v.clone(),
                    BedrockBlockStateValue::Bool(v) => u8::from(*v).to_string(),
                    BedrockBlockStateValue::Int(v) => v.to_string(),
                };
                let values = known[key]["values"].as_array().unwrap();
                assert!(
                    values
                        .iter()
                        .any(|v| v.to_string().trim_matches('"') == value),
                    "{} {key}={value}",
                    b.name
                );
            }
        }
    }
    let state = |cell: Cell, key: &str| format!("{:?}", convert(&cell).states[key]);
    let turned = |name: &'static str| Cell::new(name).with("facing", "east");
    let frame = turned("end_portal_frame").with("eye", "true");
    assert!(state(frame.clone(), "minecraft:cardinal_direction").contains("east"));
    assert!(state(frame, "end_portal_eye_bit").contains("true"));
    assert!(state(turned("ladder"), "facing_direction").contains('5'));
    // Bedrock names the side the torch hangs on.
    assert!(state(turned("wall_torch"), "torch_facing_direction").contains("west"));
}

/// The states Java knows for each block (sections "Block states" of the blocks' wiki pages). They and the
/// names are the same from 1.20.1 on, so one plan serves every version.
#[test]
fn java_knows_every_state() {
    let facing: &[&str] = &["east", "north", "south", "west"];
    let truth: &[&str] = &["false", "true"];
    let levels: &[&str] = &["0", "1", "8"];
    let states = |name: &str| -> Vec<(&str, &[&str])> {
        match name {
            "iron_bars" | "oak_fence" => ["east", "north", "south", "west"]
                .map(|side| (side, truth))
                .to_vec(),
            "smooth_stone_slab" | "stone_brick_slab" => vec![("type", &["bottom", "double"])],
            "cobblestone_stairs" | "stone_brick_stairs" => vec![
                ("facing", facing),
                ("half", &["bottom"]),
                ("shape", &["straight"]),
            ],
            "oak_door" | "iron_door" => vec![
                ("facing", facing),
                ("half", &["lower", "upper"]),
                ("hinge", &["left"]),
                ("open", truth),
                ("powered", truth),
            ],
            "stone_button" => vec![("face", &["wall"]), ("facing", facing), ("powered", truth)],
            "chest" => vec![("facing", facing), ("type", &["single"])],
            "ladder" | "wall_torch" => vec![("facing", facing)],
            "end_portal_frame" => vec![("eye", truth), ("facing", facing)],
            "water" => vec![("level", levels)],
            "air"
            | "bookshelf"
            | "cobblestone"
            | "cobweb"
            | "cracked_stone_bricks"
            | "infested_stone_bricks"
            | "lava"
            | "mossy_stone_bricks"
            | "oak_planks"
            | "spawner"
            | "stone_bricks"
            | "torch" => vec![],
            other => panic!("{other} is not in the table"),
        }
    };
    for seed in 0..40 {
        for cell in plan(seed, WIDE).unwrap().blocks.values() {
            let known = states(cell.name);
            let keys: Vec<_> = known.iter().map(|k| k.0).collect();
            let mut have: Vec<_> = cell.states.iter().map(|s| s.0).collect();
            have.sort_unstable();
            assert_eq!(keys, have, "{}", cell.name);
            for (key, value) in &cell.states {
                let (_, values) = known.iter().find(|k| k.0 == *key).unwrap();
                assert!(values.contains(value), "{} {key}={value}", cell.name);
            }
        }
    }
}

/// Writes a plan for a picture: STRONGHOLD_DUMP is the file, STRONGHOLD_SEED the seed.
#[test]
#[ignore = "set STRONGHOLD_DUMP to a file"]
fn dump() {
    let seed = std::env::var("STRONGHOLD_SEED").map_or(1, |s| s.parse().unwrap());
    let p = plan(seed, WIDE).unwrap();
    let rooms: Vec<_> = p
        .rooms
        .iter()
        .map(|r| {
            let b = r.bb;
            serde_json::json!({"kind": format!("{:?}", r.kind), "depth": r.depth, "heading": [r.heading.0, r.heading.1],
                "bb": [b.x0, b.y0, b.z0, b.x1, b.y1, b.z1]})
        })
        .collect();
    let blocks: Vec<_> = p
        .blocks
        .iter()
        .map(|(at, c)| {
            let states: serde_json::Map<_, _> = c
                .states
                .iter()
                .map(|(k, v)| (k.to_string(), serde_json::json!(v)))
                .collect();
            serde_json::json!([at.0, at.1, at.2, c.name, states])
        })
        .collect();
    let all = serde_json::json!({"rooms": rooms, "blocks": blocks});
    std::fs::write(std::env::var("STRONGHOLD_DUMP").unwrap(), all.to_string()).unwrap();
}
