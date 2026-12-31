//! Water for fields: per 9x9 box, enclosed source blocks that wet the most farmland, so a
//! harvested field does not turn back to dirt. A source sits only where its four
//! neighbours are as high or higher, so nothing flows.
//!
//! Hidden, a source is a waterlogged leaf block with the field's crop on it. Waterlogged
//! leaves wet farmland and do not flow; the crop stays because the world's datapack lets
//! crops stand on that leaf.
//!
//! The boxes restart at every region and no source lies on a region's edge, so a tile or
//! piece decides from its own columns and both neighbours agree.

use crate::block_definitions::*;
use crate::element_processing::field_texture::PLOT_PLANTS;
use crate::world_editor::WorldEditor;
use fastnbt::Value;
use std::path::Path;

const BOX: i32 = 9;
/// Water reaches farmland this far to each side.
const REACH: i32 = 4;
const NONE: i32 = i32::MIN;
/// The darkest leaf, and one no biome tints.
const COVER: Block = SPRUCE_LEAVES;
const CROPS: &[Block] = &[
    WHEAT,
    WHEAT_YOUNG,
    CARROTS,
    CARROTS_YOUNG,
    POTATOES,
    POTATOES_YOUNG,
    BEETROOTS,
    BEETROOTS_YOUNG,
];
const PACK: &str = r#"{"pack":{"description":"Arnis fields: crops stand on spruce leaves","pack_format":61,"supported_formats":{"min_inclusive":61,"max_inclusive":2147483647},"min_format":[61,0],"max_format":[2147483647,2147483647]}}"#;
const TAG: &str = r#"{"values":["minecraft:spruce_leaves"]}"#;

/// The datapack hidden water needs, in the world's `datapacks`. The game enables a new
/// pack it finds there by itself.
pub fn install_datapack(world: &Path) -> Result<(), String> {
    let pack = world.join("datapacks").join("arnis_fields");
    let tags = pack.join("data/minecraft/tags/block");
    std::fs::create_dir_all(&tags)
        .and_then(|()| std::fs::write(pack.join("pack.mcmeta"), PACK))
        .and_then(|()| std::fs::write(tags.join("supports_crops.json"), TAG))
        .map_err(|e| format!("Failed to write the fields datapack: {e}"))
}

/// What to tell whoever runs a job for a server: its chunks are copied into the server's
/// world, its datapacks are not. Silent when `server` (the server's folder) has the pack.
pub fn server_note(one_world: bool, server: Option<&Path>) -> Option<String> {
    let has = server.is_some_and(|s| s.join("world/datapacks/arnis_fields/pack.mcmeta").is_file());
    (one_world && !has).then(|| {
        "Warning: hidden field water needs the datapack datapacks/arnis_fields in the server's \
         main world folder; without it the crops over the water pop."
            .to_string()
    })
}

/// The crop to stand on a hidden source: the cell's own, else what most of the eight
/// cells round it grow.
fn crop_for(editor: &WorldEditor, x: i32, y: i32, z: i32) -> Option<Block> {
    let crop = |x: i32, z: i32| {
        editor
            .get_block_absolute(x, y + 1, z)
            .filter(|b| CROPS.contains(b))
    };
    crop(x, z).or_else(|| {
        let near: Vec<Block> = (-1..=1)
            .flat_map(|dz| (-1..=1).map(move |dx| (dx, dz)))
            .filter_map(|(dx, dz)| crop(x + dx, z + dz))
            .collect();
        near.iter()
            .copied()
            .max_by_key(|b| near.iter().filter(|n| *n == b).count())
    })
}
/// Ground that holds a source in place, beside or under it.
const HOLDS: &[Block] = &[
    FARMLAND,
    DIRT,
    COARSE_DIRT,
    GRASS_BLOCK,
    MUD,
    PODZOL,
    MOSS_BLOCK,
    DIRT_PATH,
    STONE,
    GRAVEL,
    SAND,
];

/// A cell of a box: place in the box, ground height, whether it may hold a source.
struct Cell {
    dx: i32,
    dz: i32,
    y: i32,
    may_hold: bool,
}

/// Sources for one box: the indices into `cells`, at most three.
fn sources(cells: &[Cell]) -> Vec<usize> {
    let mut dry = vec![true; cells.len()];
    let mut picked = Vec::new();
    while picked.len() < 3 && dry.iter().filter(|d| **d).count() >= 12 {
        let wets = |s: &Cell, c: &Cell| {
            (s.y == c.y || s.y == c.y + 1)
                && (s.dx - c.dx).abs() <= REACH
                && (s.dz - c.dz).abs() <= REACH
        };
        let best = cells
            .iter()
            .enumerate()
            .filter(|(i, s)| s.may_hold && !picked.contains(i))
            .map(|(i, s)| {
                let n = cells
                    .iter()
                    .enumerate()
                    .filter(|&(j, c)| dry[j] && j != i && wets(s, c))
                    .count();
                let (ax, az) = ((s.dx - REACH).abs(), (s.dz - REACH).abs());
                (
                    n,
                    std::cmp::Reverse(ax.max(az) * 10 + ax + az),
                    std::cmp::Reverse(i),
                )
            })
            .max();
        let Some((n, _, std::cmp::Reverse(i))) = best else {
            break;
        };
        if n < 8 {
            break;
        }
        for (j, c) in cells.iter().enumerate() {
            if j == i || wets(&cells[i], c) {
                dry[j] = false;
            }
        }
        picked.push(i);
    }
    picked
}

/// Height of the field at (x, z): farmland on the ground with nothing but a crop on it.
fn field_at(editor: &WorldEditor, x: i32, z: i32) -> i32 {
    let y = editor.get_ground_level(x, z);
    let open = match editor.get_block_absolute(x, y + 1, z) {
        None => true,
        Some(b) => b == AIR || PLOT_PLANTS.contains(&b),
    };
    if open && editor.check_for_block_absolute(x, y, z, Some(&[FARMLAND]), None) {
        y
    } else {
        NONE
    }
}

fn holds(editor: &WorldEditor, x: i32, y: i32, z: i32) -> bool {
    editor.check_for_block_absolute(x, y, z, Some(HOLDS), None)
}

/// Whether water at field cell (x, y, z) stays where it is.
fn enclosed(editor: &WorldEditor, x: i32, y: i32, z: i32) -> bool {
    holds(editor, x, y - 1, z)
        && [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().all(|&(dx, dz)| {
            editor.get_ground_level(x + dx, z + dz) >= y && holds(editor, x + dx, y, z + dz)
        })
}

/// Waters the farmland of the columns given that `wanted` picks. The ground and whatever
/// stands on it must be there already.
pub fn apply(
    editor: &mut WorldEditor,
    min_x: i32,
    max_x: i32,
    min_z: i32,
    max_z: i32,
    wanted: &dyn Fn(i32, i32) -> bool,
    hidden: bool,
) {
    for rz in (min_z >> 9)..=(max_z >> 9) {
        for rx in (min_x >> 9)..=(max_x >> 9) {
            let (x0, z0) = (rx << 9, rz << 9);
            let xs = min_x.max(x0)..=max_x.min(x0 + 511);
            let zs = min_z.max(z0)..=max_z.min(z0 + 511);
            region(editor, (x0, z0), xs, zs, wanted, hidden);
        }
    }
}

fn region(
    editor: &mut WorldEditor,
    (x0, z0): (i32, i32),
    xs: std::ops::RangeInclusive<i32>,
    zs: std::ops::RangeInclusive<i32>,
    wanted: &dyn Fn(i32, i32) -> bool,
    hidden: bool,
) {
    let width = (xs.end() - xs.start() + 1) as usize;
    let at = |x: i32, z: i32| (z - zs.start()) as usize * width + (x - xs.start()) as usize;
    let mut field = Vec::with_capacity(width * (zs.end() - zs.start() + 1) as usize);
    for z in zs.clone() {
        for x in xs.clone() {
            field.push(if wanted(x, z) {
                field_at(editor, x, z)
            } else {
                NONE
            });
        }
    }
    if field.iter().all(|&y| y == NONE) {
        return;
    }
    // A source needs its four neighbours inside the columns given.
    let inner = |v: i32, origin: i32, r: &std::ops::RangeInclusive<i32>| {
        v > origin && v < origin + 511 && v > *r.start() && v < *r.end()
    };
    let mut wells = Vec::new();
    for bz in (0..512).step_by(BOX as usize) {
        for bx in (0..512).step_by(BOX as usize) {
            let mut cells = Vec::new();
            for dz in 0..BOX.min(512 - bz) {
                for dx in 0..BOX.min(512 - bx) {
                    let (x, z) = (x0 + bx + dx, z0 + bz + dz);
                    if !xs.contains(&x) || !zs.contains(&z) || field[at(x, z)] == NONE {
                        continue;
                    }
                    let y = field[at(x, z)];
                    let may_hold =
                        inner(x, x0, &xs) && inner(z, z0, &zs) && enclosed(editor, x, y, z);
                    cells.push(Cell {
                        dx,
                        dz,
                        y,
                        may_hold,
                    });
                }
            }
            if cells.len() < 12 {
                continue;
            }
            for i in sources(&cells) {
                let c = &cells[i];
                wells.push((x0 + bx + c.dx, c.y, z0 + bz + c.dz));
            }
        }
    }
    let leaf = BlockWithProperties::new(
        COVER,
        Some(Value::Compound(
            [
                ("waterlogged".to_string(), Value::String("true".to_string())),
                ("persistent".to_string(), Value::String("true".to_string())),
            ]
            .into(),
        )),
    );
    for &(x, y, z) in &wells {
        let crop = hidden.then(|| crop_for(editor, x, y, z)).flatten();
        if let Some(plant) = editor.get_block_absolute(x, y + 1, z) {
            editor.set_block_absolute(AIR, x, y + 1, z, Some(&[plant]), None);
            if plant == SUNFLOWER_LOWER {
                editor.set_block_absolute(AIR, x, y + 2, z, Some(&[SUNFLOWER_UPPER]), None);
            }
        }
        if hidden {
            editor.set_block_with_properties_absolute(
                leaf.clone(),
                x,
                y,
                z,
                Some(&[FARMLAND]),
                None,
            );
            if let Some(crop) = crop {
                editor.set_block_absolute(crop, x, y + 1, z, Some(&[AIR]), None);
            }
        } else {
            editor.set_block_absolute(WATER, x, y, z, Some(&[FARMLAND]), None);
        }
        field[at(x, z)] = NONE;
    }
    // Written wet, so the game has nothing to change when a player comes near.
    let wet = BlockWithProperties::new(
        FARMLAND,
        Some(Value::Compound(
            [("moisture".to_string(), Value::String("7".to_string()))].into(),
        )),
    );
    for &(wx, wy, wz) in &wells {
        for z in (wz - REACH).max(*zs.start())..=(wz + REACH).min(*zs.end()) {
            for x in (wx - REACH).max(*xs.start())..=(wx + REACH).min(*xs.end()) {
                let y = field[at(x, z)];
                if y == wy || (y != NONE && y + 1 == wy) {
                    editor.set_block_with_properties_absolute(
                        wet.clone(),
                        x,
                        y,
                        z,
                        Some(&[FARMLAND]),
                        None,
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cells(height: impl Fn(i32, i32) -> i32) -> Vec<Cell> {
        (0..81)
            .map(|i| {
                let (dx, dz) = (i % 9, i / 9);
                // Flat rule of the editor: no lower neighbour.
                let y = height(dx, dz);
                let may_hold = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .iter()
                    .all(|&(a, b)| height(dx + a, dz + b) >= y);
                Cell {
                    dx,
                    dz,
                    y,
                    may_hold,
                }
            })
            .collect()
    }

    fn wet_share(cells: &[Cell], picked: &[usize]) -> f64 {
        let wet = cells
            .iter()
            .enumerate()
            .filter(|(j, c)| {
                !picked.contains(j)
                    && picked.iter().any(|&i| {
                        let s = &cells[i];
                        (s.y == c.y || s.y == c.y + 1)
                            && (s.dx - c.dx).abs() <= 4
                            && (s.dz - c.dz).abs() <= 4
                    })
            })
            .count();
        wet as f64 / (cells.len() - picked.len()) as f64
    }

    #[test]
    fn a_server_without_the_pack_is_told() {
        let dir = tempfile::tempdir().unwrap();
        assert!(server_note(true, Some(dir.path())).is_some());
        assert!(server_note(false, None).is_none());
        install_datapack(&dir.path().join("world")).unwrap();
        assert!(server_note(true, Some(dir.path())).is_none());
    }

    #[test]
    fn flat_box_takes_one_source_in_the_middle() {
        let c = cells(|_, _| 0);
        let p = sources(&c);
        assert_eq!(p, vec![40]);
        assert_eq!(wet_share(&c, &p), 1.0);
    }

    #[test]
    fn terraces_take_more_sources_and_none_on_an_edge_above_lower_ground() {
        let c = cells(|x, _| x.div_euclid(3));
        let p = sources(&c);
        assert!(p.len() > 1);
        assert!(p.iter().all(|&i| c[i].may_hold));
        assert!(wet_share(&c, &p) > 0.95);
    }
}
