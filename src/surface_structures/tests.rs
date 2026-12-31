use super::*;
use crate::coordinate_system::geographic::LLBBox;
use crate::osm_parser::{ProcessedElement, ProcessedNode, ProcessedWay};
use std::collections::HashMap;

/// Flat ground at y 4: desert in the west third, jungle in the middle, swamp in the east; a
/// claimed strip along x 0..40 of every 400.
struct Flat;

impl Land for Flat {
    fn ground(&self, _: i32, _: i32) -> i32 {
        4
    }
    fn biome(&self, x: i32, _: i32) -> &'static str {
        match x.rem_euclid(1536) / 512 {
            0 => "minecraft:desert",
            1 => "minecraft:jungle",
            _ => "minecraft:swamp",
        }
    }
    fn water(&self, _: i32, _: i32) -> Option<(i32, i32)> {
        None
    }
    fn free(&self, x: i32, _: i32) -> bool {
        x.rem_euclid(400) >= 40
    }
    fn dug(&self, _: i32, _: i32) -> bool {
        false
    }
}

fn area(size: i32) -> XZBBox {
    XZBBox::rect_from_min_max(0, 0, size - 1, size - 1).unwrap()
}

fn ctx<'a>(area: &'a XZBBox, data: Option<&'a Path>) -> Ctx<'a> {
    Ctx {
        seed: 11,
        data,
        land: &Flat,
        area,
        filled: true,
    }
}

fn rates() -> Rates {
    Rates::parse("desertpyramid=300,jungletemple=300,swamphut=300,desertwell=300").unwrap()
}

fn summary(plans: &[Plan]) -> Vec<(usize, i32, i32, i32, i32)> {
    let mut out: Vec<_> = plans
        .iter()
        .map(|p| (p.kind, p.bb.x0, p.bb.z0, p.bb.x1, p.bb.z1))
        .collect();
    out.sort_unstable();
    out
}

#[test]
fn plans_stand_clear_and_apart() {
    let area = area(3072);
    let all = plans(&ctx(&area, None), rates(), &[], (0, 3071, 0, 3071));
    for name in ["desertpyramid", "jungletemple", "swamphut"] {
        let kind = KINDS.iter().position(|k| k.name == name).unwrap();
        assert!(all.iter().any(|p| p.kind == kind), "no {name}");
    }
    for (i, p) in all.iter().enumerate() {
        assert!(p.bb.x0 >= 0 && p.bb.x1 < 3072 && p.bb.z0 >= 0 && p.bb.z1 < 3072);
        assert!((p.bb.x0..=p.bb.x1).all(|x| Flat.free(x, 0)));
        assert!(!all[i + 1..].iter().any(|q| overlaps(&p.bb, &q.bb)));
        for part in &p.parts {
            let Part::Cells(cells) = part else { continue };
            for (at, ..) in &cells.0 {
                let [x, y, z] = *at;
                let inside = (p.bb.x0..=p.bb.x1).contains(&x)
                    && (p.bb.y0..=p.bb.y1).contains(&y)
                    && (p.bb.z0..=p.bb.z1).contains(&z);
                assert!(inside, "kind {} block {at:?} outside its box", p.kind);
            }
        }
    }
}

#[test]
fn threads_and_pieces_plan_the_same() {
    let area = area(2048);
    let whole = summary(&plans(&ctx(&area, None), rates(), &[], (0, 2047, 0, 2047)));
    let mut pieces: Vec<_> = std::thread::scope(|s| {
        let area = &area;
        let jobs: Vec<_> = (0..16)
            .map(|i| {
                s.spawn(move || {
                    let (x, z) = (i % 4 * 512, i / 4 * 512);
                    summary(&plans(
                        &ctx(area, None),
                        rates(),
                        &[],
                        (x, x + 511, z, z + 511),
                    ))
                })
            })
            .collect();
        jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
    });
    pieces.sort_unstable();
    pieces.dedup();
    assert_eq!(whole, pieces);
}

fn blocks(editor: &WorldEditor, b: &Bbox) -> Vec<Option<String>> {
    let mut out = Vec::new();
    for x in b.x0..=b.x1 {
        for y in b.y0..=b.y1 {
            for z in b.z0..=b.z1 {
                out.push(
                    editor
                        .get_block_absolute(x, y, z)
                        .map(|b| b.name().to_string()),
                );
            }
        }
    }
    out
}

#[test]
fn a_building_is_the_same_whole_and_in_pieces() {
    let area = area(3072);
    let ll = LLBBox::new(0.0, 0.0, 0.001, 0.001).unwrap();
    let all = plans(&ctx(&area, None), rates(), &[], (0, 3071, 0, 3071));
    let mut seen = Vec::new();
    for plan in all.iter().filter(|p| p.id.is_some()) {
        if seen.contains(&plan.kind) {
            continue;
        }
        seen.push(plan.kind);
        let b = plan.bb;
        let mut whole = WorldEditor::new("/dev/null/unused".into(), &area, ll);
        build(&mut whole, 11, plan, (b.x0, b.x1, b.z0, b.z1));
        let mut cut = WorldEditor::new("/dev/null/unused".into(), &area, ll);
        let (mx, mz) = ((b.x0 + b.x1) / 2, (b.z0 + b.z1) / 2);
        for clip in [
            (b.x0, mx, b.z0, mz),
            (mx + 1, b.x1, b.z0, mz),
            (b.x0, mx, mz + 1, b.z1),
            (mx + 1, b.x1, mz + 1, b.z1),
        ] {
            build(&mut cut, 11, plan, clip);
        }
        assert_eq!(blocks(&whole, &b), blocks(&cut, &b));
    }
    assert!(seen.len() >= 3);
}

#[test]
fn mapped_land_is_claimed() {
    let node = |x, z| ProcessedNode {
        id: 0,
        tags: Default::default(),
        x,
        z,
    };
    let way = |key: &str, value: &str, corners: &[(i32, i32)]| {
        ProcessedElement::Way(ProcessedWay {
            id: 1,
            nodes: corners.iter().map(|&(x, z)| node(x, z)).collect(),
            tags: HashMap::from([(key.to_string(), value.to_string())]),
        })
    };
    let square = |x: i32| [(x, 10), (x + 20, 10), (x + 20, 30), (x, 30), (x, 10)];
    let elements = [
        way("leisure", "park", &square(10)),
        way("natural", "wood", &square(100)),
        way("landuse", "forest", &square(200)),
    ];
    let masks = collect_masks(&elements, &area(512));
    assert!(masks.claimed(20, 20));
    assert!(!masks.claimed(110, 20));
    assert!(!masks.claimed(210, 20));
}

/// One biome everywhere; a sea of depth 10 where `.1` says so.
struct One(&'static str, bool);

impl Land for One {
    fn ground(&self, _: i32, _: i32) -> i32 {
        4
    }
    fn biome(&self, _: i32, _: i32) -> &'static str {
        self.0
    }
    fn water(&self, x: i32, _: i32) -> Option<(i32, i32)> {
        // A beach has a sea beside it, else no wreck strands there.
        let coast = self.0 == "minecraft:beach" && x.rem_euclid(256) >= 192;
        (self.1 || coast).then_some((-6, 4))
    }
    fn free(&self, _: i32, _: i32) -> bool {
        true
    }
    fn dug(&self, _: i32, _: i32) -> bool {
        false
    }
}

/// Water `width` blocks wide from x 100 on.
struct Strip(i32);

impl Land for Strip {
    fn ground(&self, _: i32, _: i32) -> i32 {
        4
    }
    fn biome(&self, _: i32, _: i32) -> &'static str {
        "minecraft:beach"
    }
    fn water(&self, x: i32, _: i32) -> Option<(i32, i32)> {
        (100..100 + self.0).contains(&x).then_some((-6, 4))
    }
    fn free(&self, _: i32, _: i32) -> bool {
        true
    }
    fn dug(&self, _: i32, _: i32) -> bool {
        false
    }
}

#[test]
fn wrecks_and_ruins_keep_to_large_water() {
    let area = area(512);
    let open = |width, x| {
        let ctx = Ctx {
            seed: 11,
            data: None,
            land: &Strip(width),
            area: &area,
            filled: true,
        };
        sea::open_water(&ctx, [x, 256])
    };
    // A canal and a narrow river hold no wreck; a sea or a large lake does, also from its shore.
    assert!(!open(12, 106));
    assert!(!open(32, 116));
    assert!(open(48, 124));
    assert!(open(200, 90));
    // Too far inland.
    assert!(!open(200, 10));
    let way = ProcessedElement::Way(ProcessedWay {
        id: 1,
        nodes: [(50, 0), (50, 200)]
            .map(|(x, z)| ProcessedNode {
                id: 0,
                tags: Default::default(),
                x,
                z,
            })
            .to_vec(),
        tags: HashMap::from([("waterway".to_string(), "canal".to_string())]),
    });
    let masks = collect_masks(&[way], &area);
    assert!(masks.channel(50, 100) && !masks.channel(80, 100));
}

/// With the game's data (`ARNIS_STRUCTURE_DATA`, no default): every kind builds in a land made
/// for it, and every chest in it has a loot table.
#[test]
fn every_kind_builds_with_its_loot() {
    let Some(data) = std::env::var_os("ARNIS_STRUCTURE_DATA") else {
        return;
    };
    let data = std::path::PathBuf::from(data);
    load_templates(&data).unwrap();
    let area = area(3072);
    let ll = LLBBox::new(0.0, 0.0, 0.001, 0.001).unwrap();
    for (name, land) in [
        ("desertpyramid", One("minecraft:desert", false)),
        ("desertwell", One("minecraft:desert", false)),
        ("fossil", One("minecraft:desert", false)),
        ("jungletemple", One("minecraft:jungle", false)),
        ("swamphut", One("minecraft:swamp", false)),
        ("igloo", One("minecraft:snowy_plains", false)),
        ("ruinedportal", One("minecraft:plains", false)),
        ("ruinedportal", One("minecraft:ocean", true)),
        ("shipwreck", One("minecraft:ocean", true)),
        ("shipwreck", One("minecraft:beach", false)),
        ("oceanruin", One("minecraft:ocean", true)),
        ("oceanruin", One("minecraft:warm_ocean", true)),
        ("buriedtreasure", One("minecraft:beach", false)),
    ] {
        let ctx = Ctx {
            seed: 11,
            data: Some(&data),
            land: &land,
            area: &area,
            filled: true,
        };
        let rates = Rates::parse(&format!("{name}=300")).unwrap();
        let all = plans(&ctx, rates, &[], (0, 3071, 0, 3071));
        assert!(!all.is_empty(), "no {name} in {}", land.0);
        for plan in all.iter().take(12) {
            let b = plan.bb;
            let mut editor = WorldEditor::new("/dev/null/unused".into(), &area, ll);
            // A fossil only takes the place of what is there: give it rock.
            if name == "fossil" {
                for x in b.x0..=b.x1 {
                    for z in b.z0..=b.z1 {
                        let stone = crate::block_definitions::STONE;
                        editor.fill_column_absolute(stone, x, z, b.y0, b.y1, true);
                    }
                }
            }
            build(&mut editor, 11, plan, (b.x0, b.x1, b.z0, b.z1));
            let mut entities = Vec::new();
            for cx in b.x0 >> 4..=b.x1 >> 4 {
                for cz in b.z0 >> 4..=b.z1 >> 4 {
                    entities.extend(editor.block_entities_at(cx * 16, cz * 16));
                }
            }
            let mut placed = 0;
            let mut bones = 0;
            for x in b.x0..=b.x1 {
                for y in b.y0..=b.y1 {
                    for z in b.z0..=b.z1 {
                        let Some(block) = editor.get_block_absolute(x, y, z) else {
                            continue;
                        };
                        placed += 1;
                        bones += i32::from(block.name() == "bone_block");
                        if !matches!(block.name(), "chest" | "dispenser") {
                            continue;
                        }
                        let filled = entities.iter().any(|e| {
                            e.get("x") == Some(&Value::Int(x))
                                && e.get("y") == Some(&Value::Int(y))
                                && e.get("z") == Some(&Value::Int(z))
                                && e.contains_key("LootTable")
                        });
                        assert!(filled, "{name}: chest without loot at {x} {y} {z}");
                    }
                }
            }
            assert!(placed > 0, "{name}: nothing placed");
            assert!(name != "fossil" || bones > 0, "no bones at {}", b.y0);
        }
        eprintln!("{name} in {}: {} planned", land.0, all.len());
    }
}
