//! Mini Earth: no river or lake water stands with open air beside or under it. Runs once over a
//! whole piece, halo and all, after everything is drawn, so pieces and the whole world agree.

use crate::block_definitions::*;
use crate::floodfill_cache::BuildingFootprintBitmap;
use crate::world_editor::WorldEditor;

/// Drops up to this get an earth slope of 1:1; deeper ones a narrow rock face.
const SLOPE_DROP: i32 = 15;
/// How far above and below the ground water is looked for.
const UP: i32 = 4;
const DOWN: i32 = 40;
/// What water washes away.
const LOOSE: &[Block] = &[
    AIR,
    GRASS,
    FERN,
    DEAD_BUSH,
    TALL_GRASS_BOTTOM,
    TALL_GRASS_TOP,
];

/// Whether water runs into the block.
fn open(editor: &WorldEditor, x: i32, y: i32, z: i32) -> bool {
    match editor.get_block_absolute(x, y, z) {
        None => true,
        Some(b) => LOOSE.contains(&b),
    }
}

fn is_water(editor: &WorldEditor, x: i32, y: i32, z: i32) -> bool {
    editor.get_block_absolute(x, y, z) == Some(WATER)
}

/// The lowest and highest water of a column.
fn water_in(editor: &WorldEditor, x: i32, z: i32) -> Option<(i32, i32)> {
    let ground = editor.get_ground_level(x, z);
    let high = (ground - DOWN..=ground + UP)
        .rev()
        .find(|&y| is_water(editor, x, y, z))?;
    // A fall stands far above its ground.
    let high = (high..).take_while(|&y| is_water(editor, x, y, z)).last()?;
    let low = (ground - DOWN..=high)
        .rev()
        .take_while(|&y| is_water(editor, x, y, z))
        .last()?;
    Some((low, high))
}

const SIDES: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

fn stone_at(editor: &WorldEditor, x: i32, y: i32, z: i32) -> Block {
    match editor.get_block_absolute(x, y, z) {
        Some(b)
            if [
                STONE, ANDESITE, TUFF, GRANITE, DIORITE, CALCITE, SANDSTONE, DEEPSLATE,
            ]
            .contains(&b) =>
        {
            b
        }
        _ => STONE,
    }
}

/// Fills the open blocks of a column from `top` down to the first solid one.
fn plug(editor: &mut WorldEditor, block: Block, x: i32, top: i32, z: i32) {
    let mut y = top;
    while y > top - 320 && open(editor, x, y, z) {
        // Beds and patches in the stone, so a face does not read as a smooth wall.
        let own = match roll(x + y.div_euclid(3) * 7919, z - y.div_euclid(5) * 6151) % 9 {
            0 | 1 => ANDESITE,
            2 => COBBLESTONE,
            3 => TUFF,
            _ => block,
        };
        editor.set_block_absolute(own, x, y, z, Some(LOOSE), None);
        y -= 1;
    }
}

fn roll(x: i32, z: i32) -> i32 {
    (crate::land_cover::coord_hash(x, z) % 1024) as i32
}

/// Whether falling water stands at (x, y, z).
fn falls(editor: &WorldEditor, x: i32, y: i32, z: i32) -> bool {
    matches!(
        editor.block_properties_absolute(x, y, z),
        Some(fastnbt::Value::Compound(p))
            if matches!(p.get("level"), Some(fastnbt::Value::String(l)) if l == "8")
    )
}

/// Banks and seals the water between the inclusive bounds. `built` keeps buildings whole: where
/// one or a road stands at the foot, the water gives way instead.
pub fn bank(
    editor: &mut WorldEditor,
    built: &BuildingFootprintBitmap,
    (min_x, max_x, min_z, max_z): (i32, i32, i32, i32),
) {
    let (w, h) = ((max_x - min_x + 1) as usize, (max_z - min_z + 1) as usize);
    let inside = |x: i32, z: i32| (min_x..=max_x).contains(&x) && (min_z..=max_z).contains(&z);
    let at = |x: i32, z: i32| (z - min_z) as usize * w + (x - min_x) as usize;
    let mut water: Vec<Option<(i32, i32)>> = vec![None; w * h];
    for z in min_z..=max_z {
        for x in min_x..=max_x {
            if !built.contains(x, z) {
                water[at(x, z)] = water_in(editor, x, z);
            }
        }
    }
    // Falling water that `water_steps` hung stays, and needs no bank.
    let hung: Vec<bool> = (0..w * h)
        .map(|i| {
            let (x, z) = (min_x + (i % w) as i32, min_z + (i / w) as i32);
            water[i].is_some_and(|(_, high)| falls(editor, x, high - 1, z))
        })
        .collect();
    // Where the river steps down by more than one block the upper water is lowered, never dammed:
    // rock in the channel drew lines across it. A fixed number of passes keeps pieces equal.
    for _ in 0..8 {
        let before = water.clone();
        for z in min_z..=max_z {
            for x in min_x..=max_x {
                let Some((low, high)) = before[at(x, z)].filter(|_| !hung[at(x, z)]) else {
                    continue;
                };
                let next = SIDES
                    .iter()
                    .filter(|&&(dx, dz)| inside(x + dx, z + dz))
                    .filter_map(|&(dx, dz)| before[at(x + dx, z + dz)])
                    .map(|(_, top)| top + 1)
                    .min();
                let Some(level) = next.map(|n| n.max(low)).filter(|&n| n < high) else {
                    continue;
                };
                for y in level + 1..=high {
                    editor.set_block_absolute(AIR, x, y, z, Some(&[WATER]), None);
                }
                water[at(x, z)] = Some((low, level));
            }
        }
    }
    // The height the bank wants in each dry column, and whether that is a rock face.
    let mut wanted: Vec<(i32, bool)> = vec![(i32::MIN, false); w * h];
    let mut seals = Vec::new();
    for z in min_z..=max_z {
        for x in min_x..=max_x {
            let Some((low, high)) = water[at(x, z)].filter(|_| !hung[at(x, z)]) else {
                continue;
            };
            let mut drop = 0;
            for (dx, dz) in SIDES {
                let (nx, nz) = (x + dx, z + dz);
                if !inside(nx, nz) || !(low..=high).any(|y| open(editor, nx, y, nz)) {
                    continue;
                }
                seals.push((x, z, nx, nz, low, high));
                // A step of one in the river itself is left to the water.
                if water[at(nx, nz)].is_none() {
                    drop = drop.max(high - editor.get_ground_level(nx, nz));
                }
            }
            if drop <= 1 {
                continue;
            }
            let cliff = drop > SLOPE_DROP;
            let reach = if cliff { 5 } else { drop + 1 };
            for dz in -reach..=reach {
                for dx in -reach..=reach {
                    let (nx, nz) = (x + dx, z + dz);
                    let d = f64::from(dx * dx + dz * dz).sqrt().ceil() as i32;
                    if d == 0 || d > reach || !inside(nx, nz) || water[at(nx, nz)].is_some() {
                        continue;
                    }
                    let target = if !cliff {
                        high - (d - 1)
                    } else {
                        // Two or three blocks thick, then broken ledges.
                        let thick = 2 + roll(nx, nz) % 2;
                        if d <= thick {
                            high
                        } else {
                            high - (d - thick) * 6 - roll(nz, nx) % 7
                        }
                    };
                    if target > wanted[at(nx, nz)].0 {
                        wanted[at(nx, nz)] = (target, cliff);
                    }
                }
            }
        }
    }
    for z in min_z..=max_z {
        for x in min_x..=max_x {
            let (target, cliff) = wanted[at(x, z)];
            let ground = editor.get_ground_level(x, z);
            if target <= ground || built.contains(x, z) || editor.surface_is_sealed(x, z) {
                continue;
            }
            let cover = editor.get_block_absolute(x, ground, z);
            let (fill, top) = if cliff {
                let rock = stone_at(editor, x, ground - 4, z);
                (rock, rock)
            } else {
                match cover {
                    Some(c) if [SAND, COARSE_DIRT, SNOW_BLOCK, PODZOL, GRAVEL].contains(&c) => {
                        (DIRT, c)
                    }
                    _ => (DIRT, GRASS_BLOCK),
                }
            };
            for y in ground + 1..=target {
                let block = if y == target { top } else { fill };
                if open(editor, x, y, z) {
                    editor.set_block_absolute(block, x, y, z, Some(LOOSE), None);
                }
            }
        }
    }
    let mut left = 0usize;
    for (x, z, nx, nz, low, high) in seals {
        // Water beside water is the river's own step, however high.
        if water[at(nx, nz)].is_some() {
            left += 1;
            continue;
        }
        let high = water[at(x, z)].map_or(high, |(_, top)| top);
        if !(low..=high).any(|y| open(editor, nx, y, nz)) {
            continue;
        }
        if built.contains(nx, nz) || editor.surface_is_sealed(nx, nz) {
            let rock = stone_at(editor, x, low - 4, z);
            for y in low..=high {
                if open(editor, nx, y, nz) {
                    editor.set_block_absolute(rock, x, y, z, Some(&[WATER]), None);
                }
            }
            continue;
        }
        let rock = stone_at(editor, nx, editor.get_ground_level(nx, nz) - 4, nz);
        for y in (low..=high).rev() {
            plug(editor, rock, nx, y, nz);
        }
    }
    // Nothing hangs: whatever is left of the water has ground under it.
    for z in min_z..=max_z {
        for x in min_x..=max_x {
            if let Some((low, _)) = water[at(x, z)] {
                if is_water(editor, x, low, z) && open(editor, x, low - 1, z) {
                    plug(editor, STONE, x, low - 1, z);
                }
            }
        }
    }
    eprintln!("Mini water banks: {left} river steps left as steps");
}
