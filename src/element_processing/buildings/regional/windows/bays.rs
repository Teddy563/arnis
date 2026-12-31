//! Bay windows that stand on the ground, in the lands where a bay climbs the whole front: the bay
//! `balconies` hung over the first floor is carried down, where a free block stays before it.

use super::*;

/// Styles whose bays start in the front garden. Elsewhere an oriel or a closed balcony hangs
/// from the first floor up, which `balconies` builds.
const FROM_THE_GROUND: [&str; 8] = ["gb-", "ie-", "nl-", "us-", "ca-", "au-", "nz", "be-"];

pub(super) fn ground(editor: &mut WorldEditor, site: &Site, look: &Regional) {
    let config = site.config;
    let style = crate::regional_style::style_name(look.style);
    if look.is(Field::BalconiesBayWindow) != Some(true)
        || !home(look)
        || !config.is_ground_level
        || !FROM_THE_GROUND.iter().any(|s| style.starts_with(s))
    {
        return;
    }
    let f = config.start_y_offset + config.abs_terrain_offset;
    let cycle = config.floor_cycle;
    let columns = facade_columns(&site.element.nodes, config);
    let block = |editor: &WorldEditor, x: i32, y: i32, z: i32| {
        editor.get_block_absolute(x, y, z).unwrap_or(AIR)
    };
    // The row of the corbel a hung bay stands on, a block out of a column.
    let corbel = |editor: &WorldEditor, c: &WallColumn| {
        let (x, z) = (c.x + c.normal.0, c.z + c.normal.1);
        (f + cycle - 1..=f + cycle + 1).find(|&y| {
            block(editor, x, y, z).name().ends_with("_stairs")
                && block(editor, x, y + 1, z) != AIR
                && block(editor, x, y - 1, z) == AIR
        })
    };
    let mut bays: Vec<(i32, Vec<&WallColumn>)> = Vec::new();
    for c in columns.iter().filter(|c| c.normal != (0, 0)) {
        let Some(row) = corbel(editor, c) else {
            continue;
        };
        match bays.last_mut() {
            Some((r, cols))
                if *r == row
                    && cols.last().is_some_and(|l| {
                        l.run == c.run && (l.x - c.x).abs() + (l.z - c.z).abs() == 1
                    }) =>
            {
                cols.push(c)
            }
            _ => bays.push((row, vec![c])),
        }
    }
    for (row, cols) in bays {
        let cells: Vec<(i32, i32)> = cols
            .iter()
            .map(|c| (c.x + c.normal.0, c.z + c.normal.1))
            .collect();
        let normal = cols[0].normal;
        // A bay, not a balcony on brackets: closed cheeks a storey high and glass between.
        let storey = row + 1..=row + cycle;
        let closed = [cells.first(), cells.last()]
            .into_iter()
            .flatten()
            .all(|&(x, z)| storey.clone().all(|y| block(editor, x, y, z) != AIR));
        let glazed = cells.iter().any(|&(x, z)| {
            storey
                .clone()
                .any(|y| block(editor, x, y, z).name().contains("glass"))
        });
        let fits = (3..=7).contains(&cols.len())
            && closed
            && glazed
            && cells.iter().zip(&cols).all(|(&(x, z), c)| {
                let before = (x + normal.0, z + normal.1);
                !site.on_road(x, z)
                    && !site.on_road(before.0, before.1)
                    && !site.foreign(x, z)
                    && !site.passages.contains(x, z)
                    && !site.facade.is_door(c.x, c.z)
                    && !site.facade.is_door(x, z)
                    && editor.terrain_level(x, z).is_none_or(|g| g == f)
                    && !block(editor, x, f, z).name().ends_with("_stairs")
                    && (f + 1..row).all(|y| block(editor, x, y, z) == AIR)
                    // Nothing comes to hang two out, where the bay above would not reach.
                    && block(editor, before.0, f + 1, before.1) == AIR
            });
        if !fits {
            continue;
        }
        for &(x, z) in &cells {
            for y in f + 1..=row {
                // The same storey as the one above, with its glass, but never its corbel.
                let above = block(editor, x, (y + cycle).max(row + 1), z);
                if above != AIR {
                    editor.set_block_absolute(above, x, y, z, None, Some(&[]));
                }
            }
        }
    }
}
