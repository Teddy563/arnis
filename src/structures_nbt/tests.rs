use super::*;
use crate::coordinate_system::cartesian::XZBBox;
use crate::coordinate_system::geographic::LLBBox;
use std::io::Write;

/// A template of our own: a chest, a marker, a stair and a jigsaw over three stones.
fn sample() -> Template {
    let s = |n: &str| Value::String(n.to_string());
    let c = |v: Vec<(&str, Value)>| {
        Value::Compound(v.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    };
    let ints = |a: [i32; 3]| Value::List(a.iter().map(|&i| Value::Int(i)).collect());
    let block = |pos, state, nbt: Option<Value>| {
        let mut v = vec![("pos", ints(pos)), ("state", Value::Int(state))];
        v.extend(nbt.map(|n| ("nbt", n)));
        c(v)
    };
    let root = c(vec![
        ("size", ints([3, 2, 2])),
        (
            "palette",
            Value::List(vec![
                c(vec![("Name", s("minecraft:stone"))]),
                c(vec![("id", s("minecraft:chest"))]),
                c(vec![("Name", s("minecraft:structure_block"))]),
                c(vec![
                    ("Name", s("minecraft:oak_stairs")),
                    ("Properties", c(vec![("facing", s("north"))])),
                ]),
                c(vec![("Name", s("minecraft:jigsaw"))]),
            ]),
        ),
        (
            "blocks",
            Value::List(vec![
                block([0, 0, 0], 0, None),
                block([1, 0, 0], 0, None),
                block([2, 0, 0], 0, None),
                block(
                    [0, 1, 0],
                    1,
                    Some(c(vec![
                        ("id", s("minecraft:chest")),
                        ("LootTable", s("test:loot")),
                    ])),
                ),
                block([1, 1, 0], 2, Some(c(vec![("metadata", s("mark"))]))),
                block([2, 1, 0], 3, None),
                block(
                    [2, 0, 1],
                    4,
                    Some(c(vec![("final_state", s("minecraft:dirt"))])),
                ),
            ]),
        ),
    ]);
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    gz.write_all(&fastnbt::to_bytes(&root).unwrap()).unwrap();
    Template::parse(&gz.finish().unwrap()).unwrap()
}

#[test]
fn turns_positions_and_states() {
    let east = Turn {
        rot: 1,
        mirror: Mirror::None,
    };
    assert_eq!(east.pos([0, 0, -1]), [1, 0, 0]);
    assert_eq!(east.bounds([3, 2, 5]), ([-4, 0, 0], [0, 1, 2]));
    let flip = Turn {
        rot: 0,
        mirror: Mirror::FrontBack,
    };
    let s = |v: &str| State::parse(v);
    assert_eq!(
        east.state(&s("oak_stairs[facing=north,shape=inner_left]")),
        s("oak_stairs[facing=east,shape=inner_left]")
    );
    assert_eq!(
        flip.state(&s("oak_stairs[facing=east,shape=inner_left]")),
        s("oak_stairs[facing=west,shape=inner_right]")
    );
    assert_eq!(
        flip.state(&s("oak_door[hinge=left]")),
        s("oak_door[hinge=right]")
    );
    assert_eq!(
        east.state(&s("oak_fence[north=true]")),
        s("oak_fence[east=true]")
    );
    assert_eq!(east.state(&s("oak_log[axis=x]")), s("oak_log[axis=z]"));
    assert_eq!(
        east.state(&s("oak_sign[rotation=0]")),
        s("oak_sign[rotation=4]")
    );
    assert_eq!(
        east.state(&s("rail[shape=north_east]")),
        s("rail[shape=south_east]")
    );
    assert_eq!(
        east.state(&s("jigsaw[orientation=up_north]")),
        s("jigsaw[orientation=up_east]")
    );
}

#[test]
fn pastes_inside_the_clip_turned() {
    let area = XZBBox::rect_from_min_max(0, 0, 63, 63).unwrap();
    let ll = LLBBox::new(0.0, 0.0, 0.001, 0.001).unwrap();
    let mut e = WorldEditor::new("/dev/null/unused".into(), &area, ll);
    let t = sample();
    let place = Place {
        at: [10, 5, 10],
        turn: Turn {
            rot: 1,
            mirror: Mirror::None,
        },
        palette: 0,
        seed: 1,
        processors: &[],
        clip: (0, 63, 0, 11),
        water: None,
        loot: &[],
    };
    let marks = paste(&mut e, &t, &place);
    assert_eq!(marks.len(), 1);
    assert_eq!(marks[0].pos, [10, 6, 11]);
    assert_eq!(world_state(&e, [10, 5, 10]).name, "stone");
    // x=2 turns to z=12, outside the clip.
    assert_eq!(world_state(&e, [10, 5, 12]).name, "air");
    let chest = e.block_entities_at(10, 10);
    assert_eq!(chest.len(), 1);
    assert!(chest[0].contains_key("LootTableSeed"));
    assert_eq!(chest[0]["y"], Value::Int(6));
}

#[test]
fn processors_change_drop_and_protect() {
    let dir = tempfile::tempdir().unwrap();
    let tags = dir.path().join("data/minecraft/tags/block");
    std::fs::create_dir_all(&tags).unwrap();
    std::fs::write(tags.join("a.json"), r##"{"values":["#b"]}"##).unwrap();
    std::fs::write(tags.join("b.json"), r#"{"values":["minecraft:bedrock"]}"#).unwrap();
    let json = serde_json::json!({"processors": [
        {"processor_type": "minecraft:rule", "rules": [{
            "input_predicate": {"predicate_type": "minecraft:random_block_match",
                "block": "minecraft:stone", "probability": 1.0},
            "location_predicate": {"predicate_type": "minecraft:always_true"},
            "output_state": {"id": "minecraft:gold_block"}}]},
        {"processor_type": "minecraft:protected_blocks", "value": "#a"},
        {"processor_type": "minecraft:block_ignore", "blocks": [{"Name": "minecraft:chest"}]}
    ]});
    let list = processors(dir.path(), &json).unwrap();
    assert_eq!(list.len(), 3);
    let area = XZBBox::rect_from_min_max(0, 0, 63, 63).unwrap();
    let ll = LLBBox::new(0.0, 0.0, 0.001, 0.001).unwrap();
    let mut e = WorldEditor::new("/dev/null/unused".into(), &area, ll);
    set_state(&mut e, &State::new("bedrock"), [1, 0, 0]);
    let place = Place {
        at: [0, 0, 0],
        turn: Turn::default(),
        palette: 0,
        seed: 1,
        processors: &list,
        clip: (0, 63, 0, 63),
        water: None,
        loot: &[],
    };
    paste(&mut e, &sample(), &place);
    assert_eq!(world_state(&e, [0, 0, 0]).name, "gold_block");
    assert_eq!(world_state(&e, [1, 0, 0]).name, "bedrock");
    assert_eq!(world_state(&e, [0, 1, 0]).name, "air");
    assert_eq!(world_state(&e, [2, 0, 1]).name, "dirt");
}

#[test]
fn a_marker_gives_its_chest_the_loot() {
    let area = XZBBox::rect_from_min_max(0, 0, 63, 63).unwrap();
    let ll = LLBBox::new(0.0, 0.0, 0.001, 0.001).unwrap();
    let mut e = WorldEditor::new("/dev/null/unused".into(), &area, ll);
    let place = Place {
        at: [0, 0, 0],
        turn: Turn::default(),
        palette: 0,
        seed: 1,
        processors: &[],
        clip: (0, 63, 0, 63),
        water: None,
        loot: &[("mark", "test:other")],
    };
    assert!(paste(&mut e, &sample(), &place).is_empty());
    // No chest under the marker: one is put there.
    assert_eq!(world_state(&e, [1, 1, 0]).name, "chest");
    let tables: Vec<_> = e.block_entities_at(0, 0);
    assert!(tables
        .iter()
        .any(|c| c["LootTable"] == Value::String("test:other".into())));
}
