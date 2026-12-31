//! Shop fronts on the ground floor: glass, counters, awnings and signs (`ground.*`).

use super::*;
use crate::element_processing::connected_blocks::{connected_fence, whole_block};
use std::collections::BTreeMap;

/// The share of street houses with a shop below, for homes of two storeys and more.
pub(in super::super) fn chance(
    look: Option<Regional>,
    category: BuildingCategory,
    storeys: i32,
) -> Option<f64> {
    look.filter(|_| {
        storeys >= 2
            && matches!(
                category,
                BuildingCategory::Residential | BuildingCategory::Default
            )
    })?
    .share(Field::GroundShop)
}

/// Changes the plan before a block is set.
pub(super) fn plan(
    _config: &mut BuildingConfig,
    _element: &ProcessedWay,
    _facade: &FacadePlan,
    _look: &Regional,
) {
}

/// Builds on the finished house.
pub(super) fn build(editor: &mut WorldEditor, site: &Site, look: &Regional) {
    let config = site.config;
    if config.ground != GroundFloor::Shopfront {
        return;
    }
    let mut runs: BTreeMap<usize, Vec<WallColumn>> = BTreeMap::new();
    for wc in facade_columns(&site.element.nodes, config).iter() {
        runs.entry(wc.run).or_default().push(*wc);
    }
    for mut cols in runs.into_values() {
        cols.sort_by_key(|wc| wc.pos);
        cols.dedup_by_key(|wc| wc.pos);
        let shop = |wc: &WallColumn| {
            config.shopfront_column(wc.facade(site.facade))
                && !front_blocked(
                    wc,
                    config,
                    site.passages,
                    site.facade,
                    Some((site.footprints, site.own_cells)),
                )
        };
        for front in cols.chunk_by(|a, b| shop(a) && shop(b)) {
            if shop(&front[0]) {
                street(editor, site, look, front);
            }
        }
    }
}

/// Splits a front into shops of a few windows, each with a keeper of its own.
fn street(editor: &mut WorldEditor, site: &Site, look: &Regional, front: &[WallColumn]) {
    let config = site.config;
    let glazed: Vec<bool> = front
        .iter()
        .map(|wc| config.shop_slot_of(wc.facade(site.facade)).is_window())
        .collect();
    let mut from = 0;
    let mut n = 0;
    while from < front.len() {
        // A shop ends on the pier after its last window, at least six blocks on.
        let least = from + 6 + (element_rng(config.style_seed ^ n).random_range(0..4)) as usize;
        let to = (least..front.len())
            .find(|&i| !glazed[i] && glazed[i - 1])
            .filter(|&i| front.len() - i > 6)
            .unwrap_or(front.len() - 1);
        let (cols, glass) = (&front[from..=to], &glazed[from..=to]);
        if glass.contains(&true) {
            Shop::of(site, look, cols, n).build(editor, site, cols, glass);
        }
        from = to + 1;
        n += 1;
    }
}

/// Roller shutters, in the greys and faded paints they come in.
const SHUTTERS: [Block; 7] = [
    SMOOTH_STONE,
    SMOOTH_STONE,
    POLISHED_ANDESITE,
    LIGHT_GRAY_CONCRETE,
    CYAN_TERRACOTTA,
    LIGHT_BLUE_TERRACOTTA,
    BROWN_TERRACOTTA,
];
const PAINTS: [Block; 8] = [
    RED_CONCRETE,
    BLUE_CONCRETE,
    YELLOW_CONCRETE,
    GREEN_CONCRETE,
    WHITE_CONCRETE,
    ORANGE_CONCRETE,
    LIGHT_BLUE_CONCRETE,
    CYAN_TERRACOTTA,
];
const GOODS: [Block; 4] = [COMPOSTER, HAY_BALE, MELON, PUMPKIN];

struct Shop {
    front: &'static str,
    sign: Option<&'static str>,
    /// Frame and sign band.
    frame: Block,
    paint: Block,
    /// Cloth and its stripe; the outer `None` leaves the awnings as they are.
    awning: Option<Option<[Block; 2]>>,
    roll: u64,
}

impl Shop {
    fn of(site: &Site, look: &Regional, cols: &[WallColumn], n: u64) -> Self {
        let at = &cols[0];
        let mut rng = coord_rng(
            at.x,
            at.z,
            site.config.style_seed ^ n ^ 0x5409_F207_0000_0001,
        );
        let look = look.reseeded(rng.random());
        let cloth = |b: Block| match b {
            RED_WOOL => MANGROVE_SLAB,
            BLUE_WOOL => WARPED_SLAB,
            WHITE_WOOL => SMOOTH_QUARTZ_SLAB,
            LIGHT_GRAY_WOOL => SMOOTH_STONE_SLAB,
            ORANGE_WOOL => WAXED_CUT_COPPER_SLAB,
            YELLOW_WOOL => BAMBOO_SLAB,
            BLACK_WOOL => POLISHED_BLACKSTONE_SLAB,
            _ => DARK_PRISMARINE_SLAB,
        };
        let colours = [RED_WOOL, GREEN_WOOL, WHITE_WOOL, BLUE_WOOL, YELLOW_WOOL];
        let colour = look
            .block(Field::GroundAwningColour)
            .unwrap_or(colours[rng.random_range(0..colours.len())]);
        let front = look.word(Field::GroundFront).unwrap_or("display_glass");
        let striped = rng.random_bool(0.35);
        Self {
            front,
            sign: look.word(Field::GroundSign),
            frame: look
                .block(Field::GroundFrame)
                .filter(|&b| whole_block(b) && b != AIR)
                .unwrap_or(site.config.shop_frame),
            paint: PAINTS[rng.random_range(0..PAINTS.len())],
            awning: look.is(Field::GroundAwning).map(|hung| {
                let cloth = cloth(colour);
                let stripe = if striped { SMOOTH_QUARTZ_SLAB } else { cloth };
                (hung || front == "open_stall").then_some([cloth, stripe])
            }),
            roll: rng.random(),
        }
    }

    fn build(&self, editor: &mut WorldEditor, site: &Site, cols: &[WallColumn], glazed: &[bool]) {
        let config = site.config;
        let floor = config.start_y_offset + config.abs_terrain_offset;
        let band = config.band_row() + config.abs_terrain_offset;
        let door = |wc: &WallColumn| site.facade.is_door(wc.x, wc.z);
        let windows: Vec<usize> = (0..cols.len())
            .filter(|&i| glazed[i] && !door(&cols[i]))
            .collect();
        let roll = self.roll % 100;
        let shutter = SHUTTERS[(self.roll >> 8) as usize % SHUTTERS.len()];
        for (n, &i) in windows.iter().enumerate() {
            let wc = &cols[i];
            // Its place in its own opening, so that every opening of the shop is divided alike.
            let k = (0..i).rev().take_while(|&j| glazed[j]).count();
            let wide = k + (i..cols.len()).take_while(|&j| glazed[j]).count();
            let inward = facing_for_normal(-wc.normal.0, -wc.normal.1);
            let middle = k == wide / 2;
            for y in floor + 1..band {
                let was = editor.get_block_absolute(wc.x, y, wc.z);
                if was.is_none_or(|b| b == AIR) {
                    continue;
                }
                let riser = y == floor + 1;
                let new = match self.front {
                    "roller_shutter" if roll < 45 || (roll < 70 && y == band - 1) => shutter,
                    "small_panes" if riser || k % 2 == 1 => self.frame,
                    "workshop_doors" if roll < 65 => {
                        let leaf = if self.roll & 0x1000 == 0 {
                            SPRUCE_TRAPDOOR
                        } else {
                            DARK_OAK_TRAPDOOR
                        };
                        editor.set_block_with_properties_absolute(
                            make_open_trapdoor(leaf, inward),
                            wc.x,
                            y,
                            wc.z,
                            None,
                            Some(&[]),
                        );
                        continue;
                    }
                    "open_stall" if riser => GOODS[(self.roll >> (2 * (n % 8))) as usize % 4],
                    "open_stall" => AIR,
                    "counter_window" if riser || !middle => config.wall_block,
                    "counter_window" => {
                        let along_x = wc.normal.0 == 0;
                        editor.set_block_with_properties_absolute(
                            connected_fence(IRON_BARS, !along_x, !along_x, along_x, along_x),
                            wc.x,
                            y,
                            wc.z,
                            None,
                            Some(&[]),
                        );
                        continue;
                    }
                    _ => continue,
                };
                editor.set_block_absolute(new, wc.x, y, wc.z, None, Some(&[]));
            }
        }
        // The band over the shop, and in a painted one all that is not window.
        let painted = self.sign == Some("painted_wall");
        for (i, wc) in cols.iter().enumerate() {
            let board = match self.sign {
                Some("none") => config.wall_block,
                // One that stands out reads as a stray block at this size: its colour is the band's.
                _ if painted => self.paint,
                Some("projecting" | "vertical") => self.paint,
                _ => self.frame,
            };
            let from = if painted && !glazed[i] && !door(wc) {
                floor + 1
            } else {
                band
            };
            for y in from..=band {
                if editor
                    .get_block_absolute(wc.x, y, wc.z)
                    .is_some_and(|b| whole_block(b) && !b.name().contains("glass"))
                {
                    editor.set_block_absolute(board, wc.x, y, wc.z, None, Some(&[]));
                }
            }
        }
        if let Some(cloth) = self.awning {
            self.hang_awning(editor, site, cols, band - 1, cloth);
        }
    }

    /// Slab cloth a block out, or two going down where the pavement is wide.
    fn hang_awning(
        &self,
        editor: &mut WorldEditor,
        site: &Site,
        cols: &[WallColumn],
        y: i32,
        cloth: Option<[Block; 2]>,
    ) {
        for wc in cols {
            for d in 1..=2 {
                editor.set_block_absolute(
                    AIR,
                    wc.x + wc.normal.0 * d,
                    y + 1 - d,
                    wc.z + wc.normal.1 * d,
                    Some(&[
                        WARPED_TRAPDOOR,
                        SPRUCE_TRAPDOOR,
                        DARK_OAK_TRAPDOOR,
                        JUNGLE_TRAPDOOR,
                        ACACIA_TRAPDOOR,
                        PALE_OAK_TRAPDOOR,
                        BIRCH_TRAPDOOR,
                    ]),
                    None,
                );
            }
        }
        let Some(cloth) = cloth.filter(|_| cols.len() >= 4) else {
            return;
        };
        let clear = |editor: &WorldEditor, wc: &WallColumn, d: i32| {
            let (x, z) = (wc.x + wc.normal.0 * d, wc.z + wc.normal.1 * d);
            !site.foreign(x, z)
                && !editor.on_carriageway(x, z)
                && y - editor.get_ground_level(x, z) >= 3
                && editor.get_block_absolute(x, y, z).is_none_or(|b| b == AIR)
        };
        // One depth for the whole shop, a column short of its neighbours.
        let cols = &cols[usize::from(cols[0].pos > 0)..cols.len() - 1];
        let Some(depth) = [2, 1].into_iter().find(|&depth| {
            cols.iter()
                .all(|wc| (1..=depth + 1).all(|d| clear(editor, wc, d)))
        }) else {
            return;
        };
        for (i, wc) in cols.iter().enumerate() {
            let slab = cloth[i % 2];
            for d in 1..=depth {
                let block = if d == 1 {
                    make_top_slab(slab)
                } else {
                    rooftops::bottom_slab(slab)
                };
                editor.set_block_with_properties_absolute(
                    block,
                    wc.x + wc.normal.0 * d,
                    y,
                    wc.z + wc.normal.1 * d,
                    Some(&[AIR]),
                    None,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::balconies::tests::{world, World};

    const ROAD: (i32, i32, i32, i32) = (0, 8, 69, 13);
    const HOUSE: &[(&str, &str)] = &[("building", "retail"), ("building:levels", "3")];
    /// An inner city shop of before 1900.
    const TOWN: &str = "1 0 2";

    fn doors(w: &World) -> Vec<(i32, i32, i32)> {
        w.iter()
            .filter(|(&(_, _, z), b)| z == 20 && b.name().ends_with("_door"))
            .map(|(&c, _)| c)
            .collect()
    }

    #[test]
    fn the_shop_door_stays_free() {
        let mut seen = 0;
        for id in 1..13 {
            let w = world(id, TOWN, HOUSE, ROAD, None);
            for (x, y, z) in doors(&w).into_iter().filter(|d| d.1 <= 2) {
                seen += 1;
                for z in z - 2..z {
                    let before = w.get(&(x, y, z));
                    assert!(
                        before.is_none_or(
                            |b| b.name().ends_with("_slab") || b.name().ends_with("_carpet")
                        ),
                        "way {id}: {before:?} before the door"
                    );
                }
            }
        }
        assert!(seen >= 12, "{seen}");
    }

    #[test]
    fn a_house_without_a_shop_gets_no_shop_front() {
        for id in 1..7 {
            let tags = &[("building", "house"), ("building:levels", "1")];
            let w = world(id, "3 2 0", tags, ROAD, None);
            let slabs = w
                .iter()
                .filter(|(&(_, y, z), b)| z == 18 && y == 3 && b.name().ends_with("_slab"));
            assert_eq!(slabs.count(), 0, "way {id}");
        }
    }
}
