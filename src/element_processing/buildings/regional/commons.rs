//! Ground between the buildings that no yard has laid: the shared land of flats, courts and
//! passages of old quarters, yards of shops and works, and what is left over.
//!
//! Every answer hangs on the place and the nearest building alone, so all pieces of a job agree.

use super::plots::{Close, InField, Plots};
use super::walls::country;
use super::yards::{Beds, YardLand};
use super::*;
use crate::element_processing::surfaces::semirandom_surface;
use crate::ground_generation::ground_noise;
use crate::land_cover::coord_hash;

/// Side of the cells in which the shared land of flats has at most one tree, in blocks.
const TREE_CELL: i32 = 6;
/// The tallest tree in metres by the free blocks between its trunk and the next wall, for its
/// crown and the balconies.
const TALLEST: [(i32, f64); 4] = [(7, 17.0), (6, 14.0), (5, 12.0), (4, 9.0)];
/// The same to a carriageway.
const OFF_STREETS: i32 = 3;

/// Countries whose village streets run between strips of grass, not paved up to the fences.
const GREEN_STREETS: &[&str] = &[
    "ro", "md", "rs", "hr", "si", "hu", "bg", "mk", "ba", "ua", "by", "ru", "pl", "sk", "lt", "lv",
    "ee", "ge",
];

/// Countries where open land in a town is trodden bare, whatever the yards behind their walls hold.
const DUSTY: &[&str] = &[
    "mx", "gt", "sv", "hn", "ni", "br", "pe", "bo", "ec", "co", "ve", "py", "in", "pk", "np", "eg",
    "ma", "dz", "tn", "ly", "tr", "ir", "iq", "sy", "jo", "ph", "id",
];

/// Countries whose villages lie in wet green land: maize, meadow and trees stand between the
/// houses, and only the yards and paths are trodden.
const GREEN_LAND: &[&str] = &["ec", "ve", "co"];

/// Styles of towns built wall to wall, with no green between the houses.
const WALL_TO_WALL: &[&str] = &["mx-mexico-city"];

/// Whether land is too far from the houses of a dense quarter to have the paving of the lanes
/// between them. Where the map lacks houses, the gap is no square.
fn open(place: Place, far: f64, x: i32, z: i32) -> bool {
    matches!(place, Place::OldTown | Place::InnerCity | Place::Suburb)
        && far > 3.0 + 5.0 * ground_noise(x, z, 9, 0x5C17)
}

/// The share in percent a kit gives one kind of common ground, `usual` where it gives none at all.
fn share(look: &Regional, kind: &str, usual: i32) -> i32 {
    let words = look.words(Field::YardCommon);
    if words.is_empty() {
        return usual;
    }
    let total: i32 = words.iter().map(|w| i32::from(w.1)).sum();
    let own = words.iter().find(|w| w.0 == kind);
    own.map_or(0, |w| i32::from(w.1) * 100 / total.max(1))
}

/// A roll from 0 to 99 for a patch of ground some blocks wide, laid out along the building.
fn patch(at: &Close, side: f64, salt: u64) -> i32 {
    let (u, v) = ((at.u / side).floor() as i32, (at.v / side).floor() as i32);
    let own = (at.id ^ salt).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 33;
    (coord_hash(u ^ own as i32, v) % 100) as i32
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Grown {
    Beds,
    Earth,
}

fn wet_village(look: &Regional) -> bool {
    look.place == Place::Village && GREEN_LAND.contains(&country(look))
}

/// What a village grows on the land behind its plots, and the field; `None` is meadow.
fn grown(plots: &Plots, at: &Close, x: i32, z: i32) -> Option<(Grown, InField)> {
    if at.far <= 4.0 {
        return None;
    }
    let field = plots.field(x, z)?;
    match field.roll {
        0..=39 => Some((Grown::Beds, field)),
        _ if wet_village(&at.look) => None,
        _ => Some((Grown::Earth, field)),
    }
}

impl YardLand {
    /// Surface and what lies under it at a cell nothing mapped and no yard holds.
    pub fn common(&self, x: i32, z: i32, climate: Climate) -> (Block, Block) {
        let dry = yards::sandy(climate);
        let grass = (if dry { COARSE_DIRT } else { GRASS_BLOCK }, DIRT);
        if let Some(paving) = self.square(x, z) {
            return (semirandom_surface(x, z, paving), STONE);
        }
        let Some(at) = self.plots.close(x, z) else {
            return grass;
        };
        let look = &at.look;
        // A share of the ground in percent, in patches without straight edges.
        let worn = |share: i32| ground_noise(x, z, 14, 0xBA4E) * 100.0 < f64::from(share);
        let trodden = || (yards::swept(x, z), DIRT);
        // Where yards are swept bare, so is the land between them.
        let bare = look.words(Field::YardBack).iter().fold((0, 0), |s, w| {
            let n = u32::from(w.1);
            (s.0 + n * u32::from(w.0 == "swept_earth"), s.1 + n)
        });
        let bare = (bare.0 * 200).checked_div(bare.1).unwrap_or(0) as i32;
        let bare = if DUSTY.contains(&country(look)) {
            // Where it rains all year, grass comes back.
            bare.max(if climate == Climate::Temperate {
                30
            } else {
                55
            })
        } else {
            bare
        };
        let bare = if wet_village(look) && !dry { 0 } else { bare };
        let green = || {
            if worn(bare) {
                trodden()
            } else {
                grass
            }
        };
        let paving = || {
            let kit = look.reseeded(at.id).block(Field::YardPaving);
            let own = coord_hash(at.id as i32, (at.id >> 32) as i32);
            let usual = [
                STONE_BRICKS,
                POLISHED_ANDESITE,
                SMOOTH_STONE,
                COBBLESTONE,
                GRAVEL,
            ];
            let block = kit.unwrap_or(usual[(own % 5) as usize]);
            (block, if block == GRAVEL { DIRT } else { STONE })
        };
        let own_roll = coord_hash((at.id >> 7) as i32, at.id as i32) % 1000;
        // How wide the paving round one building is, never a whole block's inside.
        let apron = |least: f64, most: f64| least + (most - least) * own_roll as f64 / 1000.0;
        // The studies' shares tell of the yard round a building, not of the open land beyond it.
        let beyond = at.far > 10.0 + 12.0 * ground_noise(x, z, 14, 0x4A2D);
        // Built wall to wall: what the map leaves open is yards of concrete, worn here and there.
        let town = matches!(
            look.place,
            Place::OldTown | Place::InnerCity | Place::Informal | Place::Suburb
        );
        if town && WALL_TO_WALL.contains(&style::style_name(look.style)) {
            return if at.far > 1.5 && worn(12) {
                trodden()
            } else {
                paving()
            };
        }
        match (look.place, look.usage) {
            (Place::OldTown | Place::InnerCity, _) if self.walked.contains(x, z) => paving(),
            (Place::Informal, _) => trodden(),
            // The yard and car park of a store, mapped as such or not, unless the country leaves such land bare.
            (Place::Suburb | Place::Business | Place::Village, _)
                if bare == 0 && (self.trade.contains(x, z) || at.store) =>
            {
                // Asphalt, which `--road-surface` turns into the blocks of the roads.
                (GRAY_CONCRETE_POWDER, STONE)
            }
            (Place::Estate, _) => {
                if at.far <= 1.5 {
                    paving()
                } else if worn(share(look, "swept_earth", 6)) {
                    trodden()
                } else {
                    green()
                }
            }
            (Place::Industrial, _) if beyond => green(),
            (Place::Industrial, _) => {
                let roll = patch(&at, 11.0, 2);
                let hard = share(look, "paved", 35) + share(look, "parking", 10);
                let gravel = share(look, "gravel", 20);
                if at.far <= 3.0 || roll < hard {
                    paving()
                } else if roll < hard + gravel {
                    (GRAVEL, DIRT)
                } else {
                    green()
                }
            }
            // Where a study knows the shares of such ground: parking is mapped, or paved here.
            _ if !look.words(Field::YardCommon).is_empty() && beyond => green(),
            _ if !look.words(Field::YardCommon).is_empty() && open(look.place, at.far, x, z) => {
                if worn(bare.max(45)) {
                    trodden()
                } else {
                    grass
                }
            }
            _ if !look.words(Field::YardCommon).is_empty() => {
                let roll = patch(&at, 11.0, 2);
                let hard = share(look, "paved", 0) + share(look, "parking", 0);
                let gravel = hard + share(look, "gravel", 0);
                match roll {
                    _ if at.far <= 1.5 || roll < hard => paving(),
                    _ if roll < gravel => (GRAVEL, DIRT),
                    _ if worn(share(look, "swept_earth", 0) * 100 / (100 - gravel).max(1)) => {
                        trodden()
                    }
                    _ => grass,
                }
            }
            (Place::OldTown, _) if at.far <= apron(1.5, 5.0) => paving(),
            (Place::InnerCity, _) if at.far <= apron(1.0, 4.0) => paving(),
            (_, Use::Shop | Use::Office | Use::Hall) if at.far <= apron(3.0, 9.0) => paving(),
            (Place::Business, _) if at.far <= apron(3.0, 8.0) => paving(),
            (_, Use::Farm) if at.far <= apron(3.0, 8.0) => trodden(),
            (Place::Village, _) if !dry => match grown(&self.plots, &at, x, z) {
                Some((Grown::Beds, field)) => {
                    let beds = Beds::of(&field.look, climate, field.id);
                    (beds.ground(field.across, field.deep), DIRT)
                }
                // Lies fallow, dug in rows.
                Some((Grown::Earth, field)) => {
                    ([DIRT, COARSE_DIRT][(field.deep % 2) as usize], DIRT)
                }
                None => green(),
            },
            _ => green(),
        }
    }

    /// Sets what grows on such ground: crops, meadow or a rough lawn.
    pub fn common_plants(&self, editor: &mut WorldEditor, x: i32, z: i32) {
        let Some(at) = self.plots.close(x, z) else {
            return;
        };
        if self.square(x, z).is_some() {
            return;
        }
        let climate = editor
            .local_climate(x, z)
            .unwrap_or_else(|| editor.climate());
        let village = at.look.place == Place::Village && !yards::sandy(climate);
        if village {
            if let Some((what, field)) = grown(&self.plots, &at, x, z) {
                if what == Grown::Beds {
                    let beds = Beds::of(&field.look, climate, field.id);
                    beds.sow(editor, (x, z), field.across, field.deep);
                }
                return;
            }
        }
        let roll = coord_hash(x ^ 0x3EAD, z) % 1000;
        // Weeds come up in patches where nobody treads, off the walls.
        if at.far > 3.0 && editor.check_for_block(x, 0, z, Some(&[COARSE_DIRT])) {
            if ground_noise(x, z, 9, 0x3EED) > 0.6 {
                match roll {
                    0..=14 => yards::bush(editor, (x, z), roll, 1),
                    15..=219 => editor.set_block(GRASS, x, 1, z, None, None),
                    _ => {}
                }
            }
            return;
        }
        if !editor.check_for_block(x, 0, z, Some(&[GRASS_BLOCK])) {
            return;
        }
        match roll {
            0..=9 => yards::bush(editor, (x, z), roll, 1),
            // A blade here and there; the ground pass lays the patches.
            _ if roll < 30 => editor.set_block(GRASS, x, 1, z, None, None),
            _ => {}
        }
    }

    /// Whether a street here is a North American suburb's: a strip of grass along the road, then
    /// one row of concrete to walk on.
    pub fn strip_street(&self, x: i32, z: i32) -> bool {
        let near = self.plots.close(x, z);
        near.is_some_and(|c| yards::has_strips(&c.look))
    }

    /// The strip of grass between a road and its walk, trodden bare in places. `strip` tells
    /// which cells belong to it.
    pub fn street_strip(
        &self,
        x: i32,
        z: i32,
        strip: impl Fn(i32, i32) -> bool,
    ) -> Option<(Block, Block)> {
        let share = |x, z| if strip(x, z) { 0.45 } else { 0.0 };
        self.strip_street(x, z)
            .then(|| (yards::worn_top(x, z, share).unwrap_or(GRASS_BLOCK), DIRT))
    }

    /// Whether a street here is a town's, with pavement on both sides.
    pub fn town_street(&self, x: i32, z: i32) -> bool {
        let near = self.plots.close(x, z);
        near.is_some_and(|c| c.look.place != Place::Village)
    }

    /// The strip between the pavement and the fences of a village street, where villages keep it
    /// green: grass, worn down here and there.
    pub fn verge(&self, x: i32, z: i32) -> Option<(Block, Block)> {
        let look = self.plots.close(x, z)?.look;
        let green = GREEN_STREETS.contains(&country(&look));
        (green && look.place == Place::Village).then(|| {
            let worn = yards::worn_top(x, z, |_, _| 0.3);
            (worn.unwrap_or(GRASS_BLOCK), DIRT)
        })
    }

    /// The height in metres of a tall tree that stands at a cell of the shared land of flats or
    /// in the green middle of an old block.
    pub fn estate_tree(
        &self,
        editor: &WorldEditor,
        footprints: &CoordinateBitmap,
        x: i32,
        z: i32,
    ) -> Option<f64> {
        let (cx, cz) = (x.div_euclid(TREE_CELL), z.div_euclid(TREE_CELL));
        let h = coord_hash(cx ^ 0x5A1E, cz ^ 0x0E57);
        // Never in the last row or column, so that two trunks do not touch.
        let spot = |n: u32| (h >> n) as i32 & 0xFF;
        let within = TREE_CELL - 1;
        if (x, z)
            != (
                cx * TREE_CELL + spot(4) % within,
                cz * TREE_CELL + spot(12) % within,
            )
        {
            return None;
        }
        let at = self.plots.close(x, z)?;
        let court = matches!(at.look.place, Place::OldTown | Place::InnerCity);
        if !(court || at.look.place == Place::Estate) || self.holds(x, z) || self.on_plot(x, z) {
            return None;
        }
        if court
            && self
                .common(
                    x,
                    z,
                    editor
                        .local_climate(x, z)
                        .unwrap_or_else(|| editor.climate()),
                )
                .0
                != GRASS_BLOCK
        {
            return None;
        }
        // As many as the map of crowns saw, where it reaches.
        let seen = editor.canopy_top_m(x, z, 3);
        let often = match seen {
            Some(Some(_)) => 96,
            _ if court => 30,
            Some(None) => 12,
            None => (55 + 5 * share(&at.look, "trees", 12) / 2).min(95),
        };
        if spot(24) % 100 >= often {
            return None;
        }
        self.estate_height(editor, footprints, &at.look, x, z)
    }

    /// The height in metres of a tree the map of crowns shows between flats, where estates stand
    /// under trees as old as they are.
    pub fn estate_crown(
        &self,
        editor: &WorldEditor,
        footprints: &CoordinateBitmap,
        x: i32,
        z: i32,
    ) -> Option<f64> {
        let look = self.plots.close(x, z)?.look;
        let between = look.place == Place::Estate && !self.holds(x, z) && !self.on_plot(x, z);
        (between && GREEN_STREETS.contains(&country(&look)))
            .then(|| self.estate_height(editor, footprints, &look, x, z))
            .flatten()
    }

    /// The height in metres of a tree between flats at a cell, `None` beside a wall, a door or a
    /// street.
    fn estate_height(
        &self,
        editor: &WorldEditor,
        footprints: &CoordinateBitmap,
        look: &Regional,
        x: i32,
        z: i32,
    ) -> Option<f64> {
        let near = |mask: &CoordinateBitmap, r: i32| mask.any_in(x - r, z - r, x + r, z + r);
        let street = editor
            .garden_land()
            .is_some_and(|l| near(&l.streets, OFF_STREETS));
        let door = (-2..=2).any(|dx| (-2..=2).any(|dz| editor.in_door_way(x + dx, z + dz)));
        if street || door {
            return None;
        }
        let tallest = TALLEST.iter().find(|t| !near(footprints, t.0))?.1;
        let grown = 11.0 + (coord_hash(x ^ 0x5A1E, z ^ 0x0E57) % 7) as f64;
        // The map of crowns reads half their height between slabs.
        let old = look.place == Place::Estate && GREEN_STREETS.contains(&country(look));
        let wanted = match editor.canopy_top_m(x, z, 3).flatten() {
            Some(h) if old => f64::from(h).max(grown),
            Some(h) => f64::from(h),
            None => grown,
        };
        Some(wanted.clamp(5.0, tallest))
    }

    /// Whether a building with a regional look stands near, up to `CLOSE` off.
    pub fn in_town(&self, x: i32, z: i32) -> bool {
        self.plots.close(x, z).is_some()
    }

    /// Whether a cell lies close to the houses of an old quarter built block by block.
    pub fn in_old_block(&self, x: i32, z: i32) -> bool {
        let at = self.plots.close(x, z);
        at.is_some_and(|c| {
            matches!(c.look.place, Place::OldTown | Place::InnerCity) && c.far <= 12.0
        })
    }

    /// Whether a cell is on the ground of a school, a church or another public building: no plot
    /// of a house, and the nearest building is theirs.
    #[allow(dead_code)] // For the fences of such grounds, built on another branch.
    pub fn on_public_ground(&self, x: i32, z: i32) -> bool {
        let at = self.plots.close(x, z);
        !self.on_plot(x, z) && at.is_some_and(|c| c.look.usage == Use::Civic)
    }

    /// Whether a cell lies on the plot of one house, whose garden plants its trees itself.
    pub fn on_plot(&self, x: i32, z: i32) -> bool {
        self.plots.owner(x, z).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::super::yards::YardLand;
    use super::*;
    use crate::coordinate_system::cartesian::XZBBox;
    use crate::element_processing::building_test_support::{bitmap_with_rect, test_editor};
    use crate::osm_parser::{ProcessedNode, ProcessedWay};

    const SIZE: i32 = 120;
    /// Two blocks of flats, 30 blocks of land between them.
    const FLATS: [(i32, i32, i32, i32); 2] = [(20, 30, 90, 41), (20, 71, 90, 82)];

    fn land(tag: &str) -> YardLand {
        YardLand::collect(&flats(tag), &bbox(), 1.0)
    }

    fn flats(tag: &str) -> Vec<ProcessedElement> {
        let flats = FLATS.iter().enumerate().map(|(i, &(x, z, x1, z1))| {
            let ring = [(x, z), (x1, z), (x1, z1), (x, z1), (x, z)];
            let node = |(k, &(x, z)): (usize, &(i32, i32))| ProcessedNode {
                id: (10 * i + k % 4) as u64 + 1,
                tags: Default::default(),
                x,
                z,
            };
            ProcessedElement::Way(ProcessedWay {
                id: 70 + i as u64,
                nodes: ring.iter().enumerate().map(node).collect(),
                tags: [("building", "apartments"), (TAG, tag)]
                    .map(|(k, v)| (k.into(), v.into()))
                    .into(),
            })
        });
        flats.collect()
    }

    fn bbox() -> XZBBox {
        XZBBox::rect_from_xz_lengths(f64::from(SIZE), f64::from(SIZE)).unwrap()
    }

    #[test]
    fn the_land_between_flats_is_green_with_tall_trees_off_the_walls() {
        let yards = land("0 2 2 1 ro");
        let bbox = bbox();
        let editor = test_editor(&bbox);
        let (x, z, x1, z1) = FLATS[0];
        let mut walls = bitmap_with_rect(&bbox, x, z, x1, z1);
        for x in FLATS[1].0..=FLATS[1].2 {
            (FLATS[1].1..=FLATS[1].3).for_each(|z| walls.set(x, z));
        }
        let (mut trees, mut green, mut all) = (Vec::new(), 0, 0);
        for x in 20..=90 {
            for z in 42..=70 {
                all += 1;
                green += i32::from(yards.common(x, z, editor.climate()).0 == GRASS_BLOCK);
                if let Some(h) = yards.estate_tree(&editor, &walls, x, z) {
                    let off = |r: i32| !walls.any_in(x - r, z - r, x + r, z + r);
                    assert!(
                        off(4) && (h <= 9.0 || off(5)) && (h <= 14.0 || off(7)),
                        "{h}"
                    );
                    trees.push(h);
                }
            }
        }
        assert!(green * 10 > all * 7, "{green} of {all} green");
        assert!(trees.len() > 12, "{} trees", trees.len());
        assert!(trees.iter().any(|&h| h >= 13.0));
    }

    #[test]
    fn a_mapped_square_is_paved_from_side_to_side() {
        let square = |tags: &[(&str, &str)]| {
            let ring = [(25, 45), (85, 45), (85, 67), (25, 67), (25, 45)];
            let node = |(k, &(x, z)): (usize, &(i32, i32))| ProcessedNode {
                id: 900 + k as u64 % 4,
                tags: Default::default(),
                x,
                z,
            };
            let mut all = flats("0 0 0 1 ro");
            all.push(ProcessedElement::Way(ProcessedWay {
                id: 99,
                nodes: ring.iter().enumerate().map(node).collect(),
                tags: tags
                    .iter()
                    .map(|(k, v)| ((*k).into(), (*v).into()))
                    .collect(),
            }));
            YardLand::collect(&all, &bbox(), 1.0)
        };
        let climate = test_editor(&bbox()).climate();
        let paved = square(&[("place", "square"), ("surface", "paving_stones")]);
        for (x, z) in (26..85).flat_map(|x| (46..67).map(move |z| (x, z))) {
            assert_eq!(paved.common(x, z, climate), (SMOOTH_STONE, STONE));
            assert!(paved.holds(x, z), "no garden there");
        }
        assert!(paved.square(55, 43).is_none());
        // A street for walkers is no area, but an old town paves the land beside it.
        let street = square(&[("highway", "pedestrian")]);
        assert_ne!(street.common(55, 50, climate).0, GRASS_BLOCK);
        assert!(street.square(55, 50).is_none());
        let lawn = square(&[("place", "square"), ("leisure", "park")]);
        assert!(lawn.square(55, 55).is_none());
    }

    #[test]
    fn the_inside_of_an_old_block_is_no_single_sheet() {
        for place in ["0 0 0 1 ro", "0 1 0 1 ro", "0 5 2 3 ro"] {
            let yards = land(place);
            let climate = test_editor(&bbox()).climate();
            let hard = (52..=60).filter(|&z| {
                let top = yards.common(55, z, climate).0;
                top != GRASS_BLOCK && top != COARSE_DIRT
            });
            assert_eq!(hard.count(), 0, "{place}");
        }
    }

    /// `ARNIS_REGIONAL_KITS=assets/regional/kits.bin cargo test real_kits -- --ignored`.
    #[test]
    #[ignore]
    fn villages_of_the_real_kits_in_wet_land_have_no_bare_patches_between_fields() {
        let count = |lat, lon| {
            let style = style::style_at(lat, lon).unwrap();
            let yards = land(&format!("{style} 4 2 1 1"));
            let cells = (20..=90).flat_map(|x| (42..=70).map(move |z| (x, z)));
            let grown: Vec<_> = cells
                .filter_map(|(x, z)| grown(&yards.plots, yards.plots.close(x, z).as_ref()?, x, z))
                .collect();
            let earth = |g: &&(Grown, InField)| g.0 == Grown::Earth;
            (grown.len(), grown.iter().filter(earth).count())
        };
        let (all, earth) = count(44.79, 25.66);
        assert!(earth > 0 && all > earth, "{earth} of {all}");
        let (all, earth) = count(0.25, -78.24);
        assert!(earth == 0 && all > 0, "{earth} of {all}");
    }

    #[test]
    fn a_court_is_near_the_houses_of_an_old_quarter() {
        for (place, old) in [
            ("0 0 0 1 ro", true),
            ("0 1 0 1 ro", true),
            ("0 3 2 4 ro", false),
        ] {
            let yards = land(place);
            assert_eq!(yards.in_old_block(55, 48), old, "{place}");
            assert!(!yards.in_old_block(55, 110), "{place}, open land");
        }
    }

    #[test]
    fn bare_land_has_weeds_in_patches() {
        let area = bbox();
        let mut editor = test_editor(&area);
        let yards = land("0 2 2 1 ro");
        let cells = || (20..=90).flat_map(|x| (45..=67).map(move |z| (x, z)));
        for (x, z) in cells() {
            editor.set_block(COARSE_DIRT, x, 0, z, None, Some(&[]));
            yards.common_plants(&mut editor, x, z);
        }
        let grown = cells().filter(|&(x, z)| editor.block_at(x, 1, z)).count();
        assert!((40..400).contains(&grown), "{grown}");
    }

    #[test]
    fn a_working_yard_ends_near_its_building() {
        let yards = land("0 6 2 4 ro");
        let climate = test_editor(&bbox()).climate();
        let hard = |from: i32, to: i32| {
            let cells = (from..=to).flat_map(|z| (25..=85).map(move |x| (x, z)));
            cells
                .filter(|&(x, z)| {
                    let top = yards.common(x, z, climate).0;
                    ![GRASS_BLOCK, COARSE_DIRT, DIRT_PATH].contains(&top)
                })
                .count()
        };
        assert!(hard(83, 90) > 200, "{}", hard(83, 90));
        assert_eq!(hard(105, 118), 0);
    }

    #[test]
    fn a_road_in_town_has_two_blocks_of_pavement_and_a_village_road_its_verge() {
        use crate::ground_generation::on_pavement;
        let bbox = bbox();
        // A road no building stands along: the flats are 21 blocks off.
        let road = std::sync::Arc::new(bitmap_with_rect(&bbox, 0, 103, SIZE - 1, 108));
        for (tag, paved) in [("0 3 2 4 ro", true), ("0 4 2 0 ro", false)] {
            let mut editor = test_editor(&bbox);
            editor.set_carriageway(road.clone());
            editor.set_yard_land(std::sync::Arc::new(land(tag)));
            for z in [101, 102, 109, 110] {
                assert_eq!(on_pavement(&editor, 50, z), paved, "{tag} at {z}");
            }
            assert!(!on_pavement(&editor, 50, 99) && !on_pavement(&editor, 50, 112));
        }
    }

    #[test]
    fn the_yard_of_a_store_is_asphalt() {
        let of = |tag: &str, use_: &str| {
            let mut all = flats(tag);
            let node = |(k, &(x, z)): (usize, &(i32, i32))| ProcessedNode {
                id: 900 + k as u64 % 4,
                tags: Default::default(),
                x,
                z,
            };
            let ring = [(10, 20), (100, 20), (100, 90), (10, 90), (10, 20)];
            all.push(ProcessedElement::Way(ProcessedWay {
                id: 99,
                nodes: ring.iter().enumerate().map(node).collect(),
                tags: [("landuse".into(), use_.into())].into(),
            }));
            YardLand::collect(&all, &bbox(), 1.0)
        };
        let climate = test_editor(&bbox()).climate();
        let store = of("0 3 3 2 us", "retail");
        for z in 45..68 {
            assert_eq!(store.common(55, z, climate), (GRAY_CONCRETE_POWDER, STONE));
        }
        // On land of no kind the size of the building tells: 70 blocks by 11 are no store.
        let homes = of("0 3 3 2 us", "residential");
        let hard = (45..68).filter(|&z| homes.common(55, z, climate).0 == GRAY_CONCRETE_POWDER);
        assert_eq!(hard.count(), 0);
    }

    #[test]
    fn a_kerb_with_a_garden_behind_it_stays_flat() {
        use crate::ground_generation::kerb_by_garden;
        let bbox = bbox();
        for (ground, flat) in [(GRASS_BLOCK, true), (SMOOTH_STONE, false)] {
            let mut editor = test_editor(&bbox);
            let y = editor.get_absolute_y(50, 0, 6);
            editor.set_block_absolute(ground, 50, y, 6, None, None);
            assert!(!kerb_by_garden(&editor, 50, y, 5), "no regional style");
            let houses = super::super::plots::tests::block((20, 0), 0);
            let yards = YardLand::collect(&houses, &bbox, 1.0);
            assert!(yards.on_plot(50, 6));
            editor.set_yard_land(std::sync::Arc::new(yards));
            assert_eq!(kerb_by_garden(&editor, 50, y, 5), flat);
        }
    }

    #[test]
    fn a_gap_in_a_dense_quarter_is_no_square() {
        for (x, z) in (0..60).flat_map(|x| (0..60).map(move |z| (x, z))) {
            assert!(!open(Place::OldTown, 3.0, x, z), "a lane");
            assert!(open(Place::OldTown, 8.1, x, z), "a gap");
            assert!(!open(Place::Business, 30.0, x, z));
        }
    }
}
