//! What a river leaves on the bare bed of a lined channel: smooth patches of earth, sand and
//! gravel with some seagrass, large on the inner side of a bend, under bridges and along the foot
//! of the walls, thin elsewhere. By the world's own coordinates, so two jobs lay the same.

use super::{BigWaterField, Edges};
use crate::block_definitions::*;
use crate::element_processing::bridges::BridgeSurfaceMap;
use crate::land_cover::coord_hash;
use crate::water_depth::{noise, patched};
use crate::world_editor::WorldEditor;

/// Size of the patches, against the 48 blocks of `patched`, and what sets them apart.
const SIZE: f64 = 0.34;
const SALT: u32 = 0x5117;

/// How much of the bed is covered round a column.
fn share(foot: bool, inner: bool, bridge: bool) -> f64 {
    let more = [(foot, 0.14), (inner, 0.22), (bridge, 0.16)];
    0.10 + more.iter().filter(|m| m.0).map(|m| m.1).sum::<f64>()
}

/// What lies on the bed at a column, if anything does.
fn deposit(x: i32, z: i32, share: f64) -> Option<Block> {
    let (fx, fz) = (f64::from(x), f64::from(z));
    if !patched(fx, fz, SIZE, SALT, share) {
        return None;
    }
    Some(match noise(fx, fz, 26.0, SALT + 9) {
        n if n > 0.22 => GRAVEL,
        n if n > 0.06 => SAND,
        n if n > -0.12 => DIRT,
        n if n > -0.26 => MUD,
        _ => CLAY,
    })
}

pub(super) fn lay(
    editor: &mut WorldEditor,
    edges: &Edges,
    field: &BigWaterField,
    (x, z): (i32, i32),
    bed: i32,
    floor: Block,
    decks: &BridgeSurfaceMap,
) {
    let foot = field.dist_at(x, z) <= 12;
    let share = share(foot, edges.at(x, z).inner, decks.keeps_clear(x, z));
    let Some(block) = deposit(x, z, share) else {
        return;
    };
    if !editor.check_for_block_absolute(x, bed + 1, z, Some(&[WATER]), None) {
        return;
    }
    editor.set_block_absolute(block, x, bed, z, Some(&[floor]), None);
    let grown = matches!(block, SAND | DIRT | MUD)
        && patched(f64::from(x), f64::from(z), 0.2, SALT + 20, 0.4)
        && !coord_hash(x, z).is_multiple_of(3);
    if grown {
        editor.set_block_absolute(SEAGRASS, x, bed + 1, z, Some(&[WATER]), None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_patches_cover_a_part_and_hang_together() {
        let at = |x: i32, z: i32, s: f64| deposit(x, z, s).is_some();
        let count = |s: f64| {
            let n = (0..400 * 400).filter(|i| at(i % 400, i / 400, s)).count();
            n as f64 / 160_000.0
        };
        let (open, bend) = (
            count(share(false, false, false)),
            count(share(true, true, false)),
        );
        assert!((0.05..0.16).contains(&open), "{open}");
        assert!((0.36..0.56).contains(&bend), "{bend}");
        let sides = [(1, 0), (-1, 0), (0, 1), (0, -1)];
        let lone = (0..398 * 398)
            .map(|i| (i % 398 + 1, i / 398 + 1))
            .filter(|&(x, z)| at(x, z, 0.2))
            .filter(|&(x, z)| !sides.iter().any(|d| at(x + d.0, z + d.1, 0.2)))
            .count();
        assert!(lone < 40, "{lone} single blocks");
    }
}
