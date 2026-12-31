//! Farm animals by country (`--regional-animals`): a small herd on open pasture and a few
//! animals round village houses. They stay for good, so there are never many.

use super::{roll, Feature};
use crate::block_definitions::*;
use crate::land_cover::{LC_BUILT_UP, LC_GRASSLAND, LC_SHRUBLAND};
use crate::world_editor::WorldEditor;
use fastnbt::Value;
use std::collections::HashMap;

/// Side of the lattice cells that hold one group each; it divides every tile.
const CELL: i32 = 128;
/// Percent of the open cells with a herd, and of the village cells with yard animals.
const HERDS: u64 = 30;
const YARDS: u64 = 50;

/// Name in the table, id in the game, and how many go together.
const KINDS: [(&str, &str, u64); 11] = [
    ("cow", "cow", 5),
    ("sheep", "sheep", 6),
    ("goat", "goat", 4),
    ("horse", "horse", 3),
    ("donkey", "donkey", 2),
    ("mule", "mule", 2),
    ("camel", "camel", 2),
    ("llama", "llama", 4),
    ("pig", "pig", 3),
    ("chicken", "chicken", 4),
    ("cat", "cat", 1),
];

pub fn populate(editor: &mut WorldEditor, (x0, x1, z0, z1): (i32, i32, i32, i32)) {
    let Some(map) = editor.nature().cloned() else {
        return;
    };
    let cells = |lo: i32, hi: i32| (lo.div_euclid(CELL)..=hi.div_euclid(CELL)).map(|c| c * CELL);
    for cx in cells(x0, x1) {
        for cz in cells(z0, z1) {
            if cx < x0 || cz < z0 || cx + CELL - 1 > x1 || cz + CELL - 1 > z1 {
                continue;
            }
            let own = roll(cx, cz, 0xA17);
            let (x, z) = (
                cx + 24 + ((own >> 8) % 80) as i32,
                cz + 24 + ((own >> 16) % 80) as i32,
            );
            let (feature, share) = match (editor.cover_class(x, z), map.streets.in_town(x, z)) {
                (LC_GRASSLAND | LC_SHRUBLAND, false) => (Feature::Pasture, HERDS),
                // A village, not a city: open land lies within reach of the houses.
                (_, true) if by_open_land(editor, x, z) => (Feature::Yard, YARDS),
                _ => continue,
            };
            let Some(mix) = map.mix(feature, x, z).filter(|_| own % 100 < share) else {
                continue;
            };
            let name = mix.pick(own >> 24);
            let Some(&(_, id, most)) = KINDS.iter().find(|k| k.0 == name) else {
                continue;
            };
            let mut left = 1 + (own >> 40) % most;
            for k in 0..24 {
                let step = roll(x + k, z, 0xA18);
                let (ax, az) = (
                    x + (step % 17) as i32 - 8,
                    z + ((step >> 8) % 17) as i32 - 8,
                );
                if left > 0 && stands_free(editor, ax, az) {
                    let y = editor.get_ground_level(ax, az) + 1;
                    let stay = HashMap::from([("PersistenceRequired".into(), Value::Byte(1))]);
                    editor.add_living(&format!("minecraft:{id}"), ax, y, az, stay);
                    left -= 1;
                }
            }
        }
    }
}

fn by_open_land(editor: &WorldEditor, x: i32, z: i32) -> bool {
    let open = (0..64)
        .map(|k| (x + (k % 8 - 4) * 24 + 12, z + (k / 8 - 4) * 24 + 12))
        .filter(|&(x, z)| editor.cover_class(x, z) != LC_BUILT_UP)
        .count();
    open > 26
}

/// Grass with headroom, off the roads.
fn stands_free(editor: &WorldEditor, x: i32, z: i32) -> bool {
    let y = editor.get_ground_level(x, z);
    let near_road =
        (-2..=2).any(|dx| (-2..=2).any(|dz| editor.on_carriageway(x + dx * 3, z + dz * 3)));
    let room = (1..=3).all(|h| {
        (-1..=1).all(|dx| {
            (-1..=1).all(|dz| {
                let b = editor.get_block_absolute(x + dx, y + h, z + dz);
                b.is_none_or(crate::ground_decoration::is_undergrowth)
            })
        })
    });
    !near_road && room && editor.check_for_block_absolute(x, y, z, Some(&[GRASS_BLOCK]), None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coordinate_system::{cartesian::XZBBox, geographic::LLBBox};
    use crate::nature_region::NatureMap;
    use std::sync::Arc;

    #[test]
    fn a_village_gets_a_few_animals_that_stay() {
        let area = XZBBox::rect_from_min_max(0, 0, 511, 255).unwrap();
        let ground = crate::ground::Ground::new_flat(0);
        ground.set_nature(NatureMap::of_town(45.0, 26.0, &area));
        let geo = LLBBox::new(45.0, 26.0, 45.001, 26.001).unwrap();
        let mut e = WorldEditor::new(std::env::temp_dir(), &area, geo);
        e.set_ground(Arc::new(ground));
        for x in 0..512 {
            for z in 0..256 {
                e.set_block_absolute(GRASS_BLOCK, x, 0, z, None, None);
            }
        }
        // As on the servers: without item frames and the like.
        e.set_map_items(false);
        populate(&mut e, (0, 511, 0, 255));
        let mut cells: HashMap<(i64, i64), usize> = HashMap::new();
        for kind in KINDS {
            for animal in e.entities_of(&format!("minecraft:{}", kind.1)) {
                assert_eq!(animal["PersistenceRequired"], Value::Byte(1));
                let Value::List(at) = &animal["Pos"] else {
                    panic!("no position");
                };
                assert_eq!(at[1], Value::Double(1.0), "on the grass");
                let cell = |v: &Value| v.as_f64().unwrap() as i64 / i64::from(CELL);
                *cells.entry((cell(&at[0]), cell(&at[2]))).or_default() += 1;
            }
        }
        assert!((1..=8).contains(&cells.len()), "{cells:?}");
        assert!(cells.values().all(|&n| n <= 6), "{cells:?}");
    }
}
