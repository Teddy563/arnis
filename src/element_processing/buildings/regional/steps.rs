//! Cheeks at the windows of slanted walls. Where a tread stands proud of the one before it and a
//! window reaches its end, the glass shows its side like a cube; a course of the wall one block
//! wide, before the end of the lower tread, closes that side and gives the window its jamb.

use super::*;

pub(super) fn close(editor: &mut WorldEditor, site: &Site) {
    let config = site.config;
    if !config.punched_windows() || config.condition != BuildingCondition::Normal {
        return;
    }
    let columns = facade_columns(&site.element.nodes, config);
    let at: FnvHashMap<(usize, i32), &WallColumn> = columns
        .iter()
        .filter(|c| c.treads.is_some() && c.normal != (0, 0))
        .map(|c| ((c.run, c.pos), c))
        .collect();
    let first = config.start_y_offset + 1;
    let top = config.end_row();
    let abs = config.abs_terrain_offset;
    let before_door = |x: i32, z: i32| {
        site.entrances.iter().any(|p| {
            (-1..=1 + i32::from(p.double)).any(|t| {
                (1..=2).any(|d| {
                    (x, z)
                        == (
                            p.x + p.tangent.0 * t + p.normal.0 * d,
                            p.z + p.tangent.1 * t + p.normal.1 * d,
                        )
                })
            })
        })
    };
    for wc in columns.iter() {
        if !at.get(&(wc.run, wc.pos)).is_some_and(|c| c.seg == wc.seg) || !wc.slot().is_window() {
            continue;
        }
        for side in [-1, 1] {
            let Some(next) = at.get(&(wc.run, wc.pos + side)) else {
                continue;
            };
            let step = (next.x - wc.x, next.z - wc.z);
            let out = step.0 * wc.normal.0 + step.1 * wc.normal.1;
            // The neighbour lies a block back, so the cell beside the glass is the open air.
            if out != -1 || next.slot().is_window() {
                continue;
            }
            let (x, z) = (wc.x + step.0 + wc.normal.0, wc.z + step.1 + wc.normal.1);
            if site.foreign(x, z)
                || site.passages.contains(x, z)
                || site.passages.contains(next.x, next.z)
                || config.is_flat_column(next.x, next.z)
                || site.facade.is_party(next.x, next.z)
                || before_door(x, z)
            {
                continue;
            }
            let air = |editor: &WorldEditor, h: i32| {
                editor
                    .get_block_absolute(x, h + abs, z)
                    .is_none_or(|b| b == AIR)
            };
            // Down to the pavement where a way past it stays; from the first floor only on top of
            // something, or it would hang in the air.
            let ground = editor
                .terrain_level(x, z)
                .map_or(config.start_y_offset, |level| level - abs);
            let past = (x + wc.normal.0, z + wc.normal.1);
            let low = !editor.on_carriageway(x, z)
                && first - ground <= 10
                && !site.foreign(past.0, past.1)
                && (1..=2).all(|h| {
                    editor
                        .get_block_absolute(past.0, ground + h + abs, past.1)
                        .is_none_or(|b| b == AIR)
                });
            let upper = config.ground_floor_top() + 1;
            // Up to the cornice, if one hangs out over the wall; from the first floor where a
            // step or a canopy is in the way below.
            let reach = |editor: &WorldEditor, from: i32| {
                let end = (from..=top).find(|&h| !air(editor, h)).unwrap_or(top + 1);
                (from <= upper && end > upper && end + 3 > top).then_some((from, end))
            };
            let Some((from, end)) = low
                .then(|| (ground + 1).min(first))
                .and_then(|h| reach(editor, h))
                .or_else(|| reach(editor, upper).filter(|_| !air(editor, upper - 1)))
            else {
                continue;
            };
            for h in from..end {
                // The lower tread's wall and foundation, a block out.
                let wall = editor
                    .get_block_absolute(next.x, h + abs, next.z)
                    .filter(|b| *b != AIR && !b.name().contains("glass"))
                    .unwrap_or(config.wall_block);
                editor.set_block_absolute(wall, x, h + abs, z, Some(&[AIR]), None);
            }
        }
    }
}
