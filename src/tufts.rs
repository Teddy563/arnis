//! Loose patches of grass on stretches of open grass nothing else plants (regional style).
//!
//! Patch centres sit one to a cell of a jittered grid, so lawn is left between them
//! and no wide stretch stays bare. A patch is dense in its middle and thins out, with
//! a ragged edge. Everything is keyed on world coordinates.

use crate::block_definitions::{
    Block, DEAD_BUSH, FERN, GRASS, GRASS_BLOCK, TALL_GRASS_BOTTOM, TALL_GRASS_TOP,
};
use crate::climate::Climate;
use crate::ground_generation::value_noise_salted;
use crate::land_cover::coord_hash;
use crate::world_editor::{GroundMark, WorldEditor};

/// How the open ground is kept.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Keep {
    /// Lawns, front gardens and parks: few, low patches.
    Mown,
    /// Rough open land in villages and between blocks of flats.
    Rough,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Sprout {
    Grass,
    Tall,
    Fern,
    DeadBush,
    /// A flower, the species drawn per patch from this number in `0..1000`.
    Flower(u32, (i32, i32)),
}

/// One grid of patch centres.
struct Layer {
    cell: i32,
    /// Radius from and to, in blocks.
    radius: (f64, f64),
    /// Percent of cells that hold a patch.
    present: u64,
    salt: i32,
}

const MOWN: &[Layer] = &[Layer {
    cell: 9,
    radius: (2.0, 3.5),
    present: 85,
    salt: 0x1A57,
}];

const ROUGH: &[Layer] = &[
    Layer {
        cell: 19,
        radius: (4.0, 6.5),
        present: 45,
        salt: 0x2B68,
    },
    Layer {
        cell: 9,
        radius: (2.0, 4.0),
        present: 90,
        salt: 0x3C79,
    },
];

const SALT_EDGE: u32 = 0x7EDE_0001;

/// What grows at (x, z), if anything.
pub(crate) fn sprout(x: i32, z: i32, keep: Keep, dry: bool, cool: bool) -> Option<Sprout> {
    let layers = match keep {
        Keep::Mown => MOWN,
        Keep::Rough => ROUGH,
    };
    // Bends every patch's outline by the same ragged field.
    let ragged = 0.7 + 0.6 * value_noise_salted(x, z, 3, SALT_EDGE);
    // The patch this column is deepest inside: (depth 0 at the edge..1, radius, its hash).
    let mut deepest: Option<(f64, f64, u64, (i32, i32))> = None;
    for layer in layers {
        let (cx, cz) = (x.div_euclid(layer.cell), z.div_euclid(layer.cell));
        for i in cx - 1..=cx + 1 {
            for j in cz - 1..=cz + 1 {
                let h = coord_hash(i ^ layer.salt, j.wrapping_add(layer.salt));
                if h % 100 >= layer.present {
                    continue;
                }
                // Centres keep out of the cell's rim, so two seldom merge into a blot.
                let inner = (layer.cell * 3 / 4).max(1) as u64;
                let centre = (
                    i * layer.cell + layer.cell / 8 + ((h >> 8) % inner) as i32,
                    j * layer.cell + layer.cell / 8 + ((h >> 20) % inner) as i32,
                );
                let t = ((h >> 32) % 1000) as f64 / 999.0;
                let r = layer.radius.0 + t * (layer.radius.1 - layer.radius.0);
                let d = f64::from(x - centre.0).hypot(f64::from(z - centre.1)) * ragged;
                let depth = 1.0 - d / r;
                if depth >= 0.0 && deepest.is_none_or(|best| depth > best.0) {
                    deepest = Some((depth, r, h >> 42, centre));
                }
            }
        }
    }
    let (depth, r, patch, centre) = deepest?;
    let roll = coord_hash(x ^ 0x5B17, z ^ 0x2D4F);
    // Thick in the middle, a few blades at the rim.
    let mut share = (0.15 + depth * 1.2).min(0.85);
    if keep == Keep::Mown {
        share *= 0.9;
    }
    if dry {
        share *= 0.65;
    }
    if (roll % 1000) as f64 >= share * 1000.0 {
        return None;
    }
    let kind = (roll >> 16) % 100;
    let core = keep == Keep::Rough && r >= 4.0 && depth > 0.55;
    Some(match kind {
        _ if dry && kind < 25 => Sprout::DeadBush,
        // One patch in three flowers.
        0..8 if patch % 3 == 0 && (keep == Keep::Rough || kind < 4) => {
            Sprout::Flower((patch / 3 % 1000) as u32, centre)
        }
        8..36 if core && !dry => Sprout::Tall,
        36..56 if core && cool && !dry => Sprout::Fern,
        _ => Sprout::Grass,
    })
}

/// Whether a door stands within two blocks of the column.
fn before_door(editor: &WorldEditor, x: i32, ground_y: i32, z: i32) -> bool {
    editor.in_door_way(x, z)
        || (-2..=2).any(|dx| {
            (-2..=2).any(|dz| {
                (0..=3).any(|dy| {
                    editor
                        .get_block_absolute(x + dx, ground_y + dy, z + dz)
                        .is_some_and(|b| b.name().ends_with("_door"))
                })
            })
        })
}

/// Plants the column if it is open grass that may carry a patch.
#[allow(clippy::too_many_arguments)]
pub(crate) fn place(
    editor: &mut WorldEditor,
    x: i32,
    ground_y: i32,
    z: i32,
    keep: Keep,
    climate: Climate,
    abs_lat: f64,
) {
    let cool = climate == Climate::Boreal || climate == Climate::Temperate && abs_lat >= 50.0;
    let Some(sprout) = sprout(x, z, keep, climate.is_dry(), cool) else {
        return;
    };
    // --ground-plants thins the patches like every other plant.
    let plants = editor.nature_rules().plants;
    if plants < 1.0 && crate::nature_args::roll(x, z, 0x7FF7) >= plants {
        return;
    }
    let kept_clean = editor
        .ground_marks(GroundMark::Clean)
        .is_some_and(|m| m.contains(x, z));
    if kept_clean
        || editor.is_turf(x, z)
        || editor.in_mapped_field(x, z)
        || !editor.check_for_block_absolute(x, ground_y, z, Some(&[GRASS_BLOCK]), None)
        || editor.block_exists_absolute(x, ground_y + 1, z)
        || editor.check_for_block_absolute(
            x,
            ground_y + 2,
            z,
            Some(crate::ground_decoration::WOOD),
            None,
        )
        || before_door(editor, x, ground_y, z)
    {
        return;
    }
    let block: Block = match sprout {
        Sprout::Grass => GRASS,
        Sprout::Fern => FERN,
        Sprout::DeadBush => DEAD_BUSH,
        Sprout::Flower(pick, centre) => {
            let flower = crate::ground_decoration::meadow_flower(pick);
            crate::nature_region::plants::wild(editor, centre, false, flower)
        }
        Sprout::Tall => {
            if editor.block_exists_absolute(x, ground_y + 2, z) {
                return;
            }
            editor.set_block_absolute(TALL_GRASS_TOP, x, ground_y + 2, z, None, None);
            TALL_GRASS_BOTTOM
        }
    };
    editor.set_block_absolute(block, x, ground_y + 1, z, None, None);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(keep: Keep, dry: bool) -> Vec<Vec<bool>> {
        (-160..160)
            .map(|x| {
                (-160..160)
                    .map(|z| sprout(x, z, keep, dry, false).is_some())
                    .collect()
            })
            .collect()
    }

    fn share(f: &[Vec<bool>]) -> f64 {
        let planted = f.iter().flatten().filter(|&&p| p).count();
        planted as f64 / (f.len() * f.len()) as f64
    }

    /// Share of columns with no plant within six blocks.
    fn far(f: &[Vec<bool>]) -> f64 {
        let n = f.len() as i32;
        let near = |x: i32, z: i32| {
            (-6..=6i32).any(|dx| {
                (-6..=6i32)
                    .any(|dz| dx * dx + dz * dz <= 36 && f[(x + dx) as usize][(z + dz) as usize])
            })
        };
        let mut far = 0;
        for x in 6..n - 6 {
            for z in 6..n - 6 {
                far += usize::from(!near(x, z));
            }
        }
        far as f64 / ((n - 12) * (n - 12)) as f64
    }

    #[test]
    fn patches_leave_lawn_between_and_no_wide_bare_stretch() {
        let (rough, mown, dry) = (
            field(Keep::Rough, false),
            field(Keep::Mown, false),
            field(Keep::Rough, true),
        );
        let (r, m, d) = (share(&rough), share(&mown), share(&dry));
        println!(
            "rough {r:.3} far {:.3}, mown {m:.3}, dry {d:.3}",
            far(&rough)
        );
        assert!((0.22..0.40).contains(&r), "rough {r}");
        assert!((0.09..0.16).contains(&m), "mown {m}");
        assert!(d < r * 0.75, "dry {d}");
        assert!(far(&rough) < 0.03, "{}", far(&rough));
        // Patches, not speckle: a planted column mostly has planted neighbours.
        let n = rough.len();
        let (mut pairs, mut both) = (0, 0);
        for x in 1..n {
            for z in 0..n {
                if rough[x][z] {
                    pairs += 1;
                    both += usize::from(rough[x - 1][z]);
                }
            }
        }
        assert!(both as f64 / pairs as f64 > r * 1.5, "{both} of {pairs}");
    }

    #[test]
    fn no_plant_in_front_of_a_door() {
        use crate::block_definitions::OAK_DOOR;
        use crate::coordinate_system::cartesian::XZBBox;
        use crate::coordinate_system::geographic::LLBBox;

        let bbox = XZBBox::rect_from_min_max(0, 0, 63, 63).unwrap();
        let llbbox = LLBBox::new(48.0, 11.0, 48.01, 11.01).unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let mut editor = WorldEditor::new(tmp.path().to_path_buf(), &bbox, llbbox);
        for x in 0..64 {
            for z in 0..64 {
                editor.set_block_absolute(GRASS_BLOCK, x, 0, z, None, None);
            }
        }
        let doors: Vec<(i32, i32)> = (1..8)
            .flat_map(|i| (1..8).map(move |j| (i * 8, j * 8)))
            .collect();
        for &(x, z) in &doors {
            editor.set_block_absolute(OAK_DOOR, x, 1, z, None, None);
        }
        for x in 0..64 {
            for z in 0..64 {
                place(&mut editor, x, 0, z, Keep::Rough, Climate::Temperate, 48.0);
            }
        }
        let planted = |x, z| editor.check_for_block_absolute(x, 1, z, Some(&[GRASS]), None);
        assert!((0..64).any(|x| (0..64).any(|z| planted(x, z))));
        for (dx, dz) in (-2..=2).flat_map(|a| (-2..=2).map(move |b| (a, b))) {
            for &(x, z) in &doors {
                assert!(!planted(x + dx, z + dz), "plant at a door {x} {z}");
            }
        }
    }
}
