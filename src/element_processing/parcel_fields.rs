//! Draws the field blocks of `crate::parcels`: arable strips, pasture, orchards, vineyards and
//! the strips of grass and tracks between them. Runs once the elements stand and before the
//! ground, so what OSM maps on a column keeps it.

use super::bush::{place_bush, BushKind};
use super::field_texture::{place_cover, Crop, Plot};
use super::plantations;
use super::tree::Tree;
use crate::block_definitions::*;
use crate::element_processing::bridges::BridgeSurfaceMap;
use crate::floodfill_cache::{BuildingFootprintBitmap, RoadMaskBitmap};
use crate::ground_decoration::{place_scattered_flower, FlowerSetting};
use crate::ground_generation::value_noise_01;
use crate::land_cover::{
    coord_hash, LC_BUILT_UP, LC_CROPLAND, LC_GRASSLAND, LC_SHRUBLAND, LC_TREE_COVER,
};
use crate::nature_region::fields::{tagged, Sown};
use crate::nature_region::NatureMap;
use crate::osm_parser::ProcessedWay;
use crate::parcels::{
    edge_blocks, pick, roll, Field, Kind, Land, Parcel, ParcelMap, BEDS, MARKET_GARDEN,
};
use crate::world_editor::WorldEditor;
use std::collections::{BTreeMap, HashMap};

/// Columns past a tile whose fruit trees reach into it.
const REACH: i32 = 8;
/// Edges take their trees and bushes by stretches of this many blocks.
const STRETCH: i32 = 64;
/// An arable block up to this size is a garden behind the houses, half of them beds.
const KITCHEN_GARDEN_M2: f64 = 3_000.0;

/// The columns of an area the field blocks laid, for the ground pass.
pub struct FieldGround {
    min: (i32, i32),
    width: i32,
    cells: Vec<Laid>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Laid {
    No,
    /// Pasture or an edge strip: the canopy map may still grow trees on it.
    Grass,
    /// Tilled or planted, or a track.
    Kept,
}

impl FieldGround {
    pub fn at(&self, x: i32, z: i32) -> Laid {
        let (dx, dz) = (x - self.min.0, z - self.min.1);
        if dx < 0 || dz < 0 || dx >= self.width {
            return Laid::No;
        }
        let cell = self.cells.get((dz * self.width + dx) as usize);
        cell.copied().unwrap_or(Laid::No)
    }
}

/// What lies on a column of the area before anything is drawn.
#[derive(Clone, Copy)]
enum Ground<'a> {
    Arable(&'a Parcel),
    Pasture(&'a Parcel),
    /// An edge strip: its nearest block, and whether a track runs here.
    Edge(&'a Parcel, bool),
    /// Land no block holds, with its trees and bushes a hectare.
    Rough(f64),
}

/// Draws the columns `(min_x, max_x, min_z, max_z)`.
pub fn draw(
    editor: &mut WorldEditor,
    map: &ParcelMap,
    roads: &RoadMaskBitmap,
    footprints: &BuildingFootprintBitmap,
    bridges: &BridgeSurfaceMap,
    (min_x, max_x, min_z, max_z): (i32, i32, i32, i32),
) {
    let edge = edge_blocks(editor.scale());
    let pad = edge.max(REACH) + 1;
    let (x0, z0) = (min_x - pad, min_z - pad);
    let (w, h) = (max_x + pad - x0 + 1, max_z + pad - z0 + 1);
    // The block of every column, 0 for none.
    let mut near = vec![0u32; w as usize * h as usize];
    let mut any = false;
    for z in 0..h {
        for &(a, b, block) in map.row(z + z0) {
            for x in a.max(x0)..=b.min(x0 + w - 1) {
                near[z as usize * w as usize + (x - x0) as usize] = block + 1;
                any = true;
            }
        }
    }
    let speaks = |(x, z)| map.covers(x, z).is_some();
    let mut spots = (min_z..=max_z + 15)
        .step_by(16)
        .flat_map(|z| (min_x..=max_x + 15).step_by(16).map(move |x| (x, z)));
    if !any && !spots.any(speaks) {
        return;
    }
    let block_at = |x: i32, z: i32| near[(z - z0) as usize * w as usize + (x - x0) as usize];
    let mut around: Vec<(i32, i32, i32)> = (-edge..=edge)
        .flat_map(|dx| (-edge..=edge).map(move |dz| (dx * dx + dz * dz, dx, dz)))
        .filter(|&(d, ..)| d <= edge * edge)
        .collect();
    around.sort_unstable();

    let yards = editor.yard_land();
    let mut planted: BTreeMap<u32, Vec<(i32, i32)>> = BTreeMap::new();
    let mut cells: Vec<(i32, i32, Ground)> = Vec::new();
    for z in min_z - REACH..=max_z + REACH {
        for x in min_x - REACH..=max_x + REACH {
            let own = (min_x..=max_x).contains(&x) && (min_z..=max_z).contains(&z);
            let block = block_at(x, z);
            let parcel = block.checked_sub(1).map(|b| &map.blocks[b as usize]);
            let rows = parcel.is_some_and(|p| matches!(p.kind, Kind::Orchard | Kind::Vineyard));
            let wild = map.covers(x, z);
            let empty = parcel.is_none() && wild.is_none() && !map.claims(x, z);
            if !(own || rows) || empty {
                continue;
            }
            if !free(editor, footprints, x, z) {
                continue;
            }
            let Some(parcel) = parcel else {
                // Village, forest, bare rock and water keep the ground the land cover gives.
                // Farmland on the map with houses on it turns to grass, not to pavement.
                let cover = editor.cover_class(x, z);
                let gardens = yards
                    .as_ref()
                    .is_some_and(|y| y.on_plot(x, z) || cover == 0 && y.in_town(x, z));
                if gardens {
                    continue;
                }
                let open = matches!(cover, 0 | LC_CROPLAND | LC_GRASSLAND | LC_SHRUBLAND);
                if !open && (cover == LC_TREE_COVER || !editor.is_left_to_parcels(x, z)) {
                    continue;
                }
                // The two nearest blocks: how wide the gap is, and where its middle runs.
                let mut found = around
                    .iter()
                    .map(|&(d, dx, dz)| (block_at(x + dx, z + dz), d))
                    .filter(|&(b, _)| b != 0);
                let Some((a, da)) = found.next() else {
                    cells.push((x, z, Ground::Rough(wild.unwrap_or(0.0))));
                    continue;
                };
                let nearest = &map.blocks[a as usize - 1];
                let next = found.find(|&(b, _)| b != a);
                let track = next.is_some_and(|(b, db)| {
                    let other = &map.blocks[b as usize - 1];
                    on_track(editor, roads, (nearest, da), (other, db), x, z)
                });
                // In the hills a wide gap is a bushy slope or a belt of trees.
                let wild = nearest.rules.land.wild;
                cells.push(match next {
                    None if wild > 0.0 && da > 9 => (x, z, Ground::Rough(wild)),
                    _ => (x, z, Ground::Edge(nearest, track)),
                });
                continue;
            };
            match parcel.kind {
                Kind::Arable if !beside_wall(footprints, x, z) => {
                    cells.push((x, z, Ground::Arable(parcel)))
                }
                Kind::Arable | Kind::Pasture => cells.push((x, z, Ground::Pasture(parcel))),
                Kind::Orchard | Kind::Vineyard => planted.entry(block).or_default().push((x, z)),
            }
        }
    }

    let width = max_x - min_x + 1;
    let mut laid = FieldGround {
        min: (min_x, min_z),
        width,
        cells: vec![Laid::No; width as usize * (max_z - min_z + 1) as usize],
    };
    let mut lay = |x: i32, z: i32, what: Laid| {
        if (min_x..=max_x).contains(&x) && (min_z..=max_z).contains(&z) {
            laid.cells[(z - min_z) as usize * width as usize + (x - min_x) as usize] = what;
        }
    };
    let nature = editor.nature().cloned();
    let mut sown = HashMap::new();
    let mut covers = Vec::with_capacity(cells.len());
    for &(x, z, ground) in &cells {
        let (block, cover, what) = match ground {
            Ground::Arable(p) => {
                let field = p.field(x, z);
                if field.baulk {
                    (GRASS_BLOCK, None, Laid::Kept)
                } else {
                    let plot = plot_of(&mut sown, p, &field, nature.as_deref(), x, z);
                    let block = plot.surface(x, z);
                    (block, plot.cover(block, x, z), Laid::Kept)
                }
            }
            Ground::Pasture(p) => {
                let worn = value_noise_01(x + 211, z - 89, 7) < p.rules.land.worn;
                let bare = worn && !coord_hash(x, z ^ 0x33).is_multiple_of(3);
                (
                    if bare { COARSE_DIRT } else { GRASS_BLOCK },
                    None,
                    Laid::Grass,
                )
            }
            Ground::Edge(_, true) if !coord_hash(x ^ 0x77, z).is_multiple_of(9) => {
                (COARSE_DIRT, None, Laid::Kept)
            }
            Ground::Rough(_) => (GRASS_BLOCK, None, Laid::Grass),
            Ground::Edge(_, track) => (
                GRASS_BLOCK,
                None,
                if track { Laid::Kept } else { Laid::Grass },
            ),
        };
        editor.set_block(block, x, 0, z, None, None);
        lay(x, z, what);
        covers.push(cover);
    }
    for (block, fill) in planted {
        fill.iter().for_each(|&(x, z)| lay(x, z, Laid::Kept));
        plant(
            editor,
            &map.blocks[block as usize - 1],
            &fill,
            roads,
            footprints,
        );
    }
    editor.set_field_ground(laid);

    // Hay, trees and bushes take their columns before the grass.
    for &(x, z, ground) in &cells {
        match ground {
            Ground::Pasture(p) if p.kind == Kind::Pasture => {
                on_pasture(editor, &p.rules.land, footprints, bridges, x, z)
            }
            Ground::Rough(wild) => on_rough(editor, wild, footprints, bridges, x, z),
            Ground::Edge(p, false) => {
                on_edge(editor, &p.rules.land, roads, footprints, bridges, x, z)
            }
            _ => {}
        }
    }
    for (&(x, z, ground), cover) in cells.iter().zip(covers) {
        let y = editor.get_absolute_y(x, 0, z);
        if let Some(cover) = cover {
            place_cover(editor, cover, x, y, z);
            continue;
        }
        let share = match ground {
            Ground::Arable(p) if p.field(x, z).baulk => 60,
            Ground::Arable(_) | Ground::Edge(_, true) => continue,
            // Grazed short in some places and left standing in others.
            Ground::Pasture(_) => 8 + (value_noise_01(x, z, 14) * 45.0) as u64,
            Ground::Edge(..) | Ground::Rough(_) => 55,
        };
        // Under a measured crown the canopy map still has to root its tree.
        if editor.canopy_top_m(x, z, 0).flatten().is_some()
            || !editor.check_for_block(x, 0, z, Some(&[GRASS_BLOCK]))
        {
            continue;
        }
        let one = coord_hash(x ^ 0x6A55, z);
        if one % 1000 < 6 {
            place_scattered_flower(editor, x, z, FlowerSetting::Meadow);
        } else if one / 1000 % 100 < share && !editor.block_exists_absolute(x, y + 1, z) {
            editor.set_block_absolute(GRASS, x, y + 1, z, None, None);
        }
    }
}

/// Whether no mapped feature, building or water holds the column.
fn free(editor: &WorldEditor, footprints: &BuildingFootprintBitmap, x: i32, z: i32) -> bool {
    editor.in_bounds(x, z)
        && !editor.mini_snowed(x, z)
        && !footprints.contains(x, z)
        && !editor.surface_is_sealed(x, z)
        && !editor.water_at(x, z)
        && !editor.in_ditch(x, z)
        && !editor.block_exists_absolute(x, editor.get_ground_level(x, z), z)
}

fn beside_wall(footprints: &BuildingFootprintBitmap, x: i32, z: i32) -> bool {
    [(2, 0), (-2, 0), (0, 2), (0, -2)]
        .iter()
        .any(|(dx, dz)| footprints.contains(x + dx, z + dz))
}

fn clear_of(roads: &RoadMaskBitmap, x: i32, z: i32, reach: i32) -> bool {
    let steps = || (-reach..=reach).step_by(2);
    steps().all(|dx| steps().all(|dz| !roads.contains(x + dx, z + dz)))
}

/// A track two blocks wide along the middle of most real gaps of four metres or more, where the
/// map shows neither a way nor water. `da` and `db` are squared distances to the two blocks.
fn on_track(
    editor: &WorldEditor,
    roads: &RoadMaskBitmap,
    (a, da): (&Parcel, i32),
    (b, db): (&Parcel, i32),
    x: i32,
    z: i32,
) -> bool {
    let (da, db) = (f64::from(da).sqrt(), f64::from(db).sqrt());
    let gap = (da + db - 1.0) / editor.scale();
    // Off the middle by a block, on the same side all along.
    let (low, side) = if a.id < b.id {
        (a.id, 1.0)
    } else {
        (b.id, -1.0)
    };
    let pair = roll(low, (a.id ^ b.id) as i64, 7);
    let off = side * ((pair % 3) as f64 - 1.0);
    gap >= 4.0
        && (-1.5..1.5).contains(&(da - db + off))
        && pair / 3 % 100 < 80
        && clear_of(roads, x, z, 8)
        && [(-5, 0), (5, 0), (0, -5), (0, 5), (0, 0)]
            .iter()
            .all(|(dx, dz)| !editor.water_at(x + dx, z + dz))
}

/// The plot at a column of an arable block, or the bed of a garden.
fn plot_of(
    sown: &mut HashMap<u64, Plot>,
    parcel: &Parcel,
    field: &Field,
    nature: Option<&NatureMap>,
    x: i32,
    z: i32,
) -> Plot {
    let whole = *sown
        .entry(field.key)
        .or_insert_with(|| sow(parcel, field.key, nature, x, z));
    if whole.crop != MARKET_GARDEN || parcel.crop.is_some() {
        return whole;
    }
    let bed = (field.across / (4 + field.key % 6) as f64).floor() as i64;
    let key = roll(field.key, bed, 14);
    *sown.entry(key).or_insert_with(|| {
        let crop = pick(&BEDS, roll(key, 0, 8)).unwrap_or(Crop::Carrots);
        Plot::sown(crop, key, along_x(parcel))
    })
}

fn along_x(parcel: &Parcel) -> bool {
    parcel.frame.is_none_or(|f| f.along_axis().0 != 0)
}

/// What a field grows: its country's crops by their share, some of it harvested or ploughed.
fn sow(parcel: &Parcel, key: u64, nature: Option<&NatureMap>, x: i32, z: i32) -> Plot {
    let named = parcel
        .crop
        .as_ref()
        .and_then(|c| tagged(&HashMap::from([("crop".to_string(), c.clone())])));
    let garden =
        (0.0..KITCHEN_GARDEN_M2).contains(&parcel.area_m2) && roll(key, 0, 15).is_multiple_of(2);
    let grown = named
        .or(garden.then_some(MARKET_GARDEN))
        .or_else(|| pick(&parcel.rules.crops, roll(key, 0, 8)));
    let state = roll(key, 0, 9) % 100;
    let crop = match grown {
        Some(Crop::Wheat | Crop::Regional(Sown::Rapeseed)) if state < 22 => {
            Some(Crop::Regional(Sown::Stubble))
        }
        Some(MARKET_GARDEN | Crop::Regional(Sown::Idle | Sown::Clover | Sown::Watermelons)) => {
            grown
        }
        Some(_) if (22..31).contains(&state) => Some(Crop::Regional(Sown::Ploughed)),
        // Pumpkins grow between the maize of the small farms.
        Some(Crop::Regional(Sown::Maize)) if state > 65 && parcel.rules.width.0 < 20.0 => {
            Some(Crop::Regional(Sown::MaizeAndPumpkins))
        }
        _ => grown,
    };
    let plot = Plot::sown(crop.unwrap_or(Crop::Wheat), key, along_x(parcel));
    match crop {
        Some(_) => plot,
        None => plot.in_country(nature, None, x, z),
    }
}

fn plant(
    editor: &mut WorldEditor,
    parcel: &Parcel,
    fill: &[(i32, i32)],
    roads: &RoadMaskBitmap,
    footprints: &BuildingFootprintBitmap,
) {
    let Some(frame) = parcel.frame else {
        return;
    };
    let id = roll(parcel.id, 0, 11);
    if parcel.kind == Kind::Vineyard {
        plantations::vines(editor, id, along_x(parcel), fill, roads, footprints, None);
        return;
    }
    let mut tags = HashMap::new();
    let named = parcel.crop.as_deref().map(|c| format!("{c}_trees"));
    let trees = named.or_else(|| pick(&parcel.rules.fruit, roll(id, 0, 12)).map(String::from));
    if let Some(trees) = trees {
        // Hill plum orchards are old trees wide apart in grass.
        if trees == "plum_trees" && parcel.rules.land.stacks && roll(id, 0, 13) % 100 < 45 {
            tags.insert("orchard".to_string(), "meadow_orchard".to_string());
        }
        tags.insert("trees".to_string(), trees);
    }
    let way = ProcessedWay {
        id,
        nodes: Vec::new(),
        tags,
    };
    plantations::fruit_trees(editor, &way, frame, fill, roads, footprints, None);
}

/// Whether one of `per_ha` things a hectare stands on this column.
fn stands(per_ha: f64, scale: f64, x: i32, z: i32, salt: i32) -> bool {
    let roll = (coord_hash(x ^ salt, z) % 1_000_000) as f64 / 1_000_000.0;
    roll < per_ha / (10_000.0 * scale * scale)
}

fn on_pasture(
    editor: &mut WorldEditor,
    land: &Land,
    footprints: &BuildingFootprintBitmap,
    bridges: &BridgeSurfaceMap,
    x: i32,
    z: i32,
) {
    let scale = editor.scale();
    if stands(land.hay, scale, x, z, 0x4A1) {
        hay(editor, land.stacks, x, z);
    }
    if editor.canopy_top_m(x, z, 2).is_some() {
        return;
    }
    if stands(land.trees, scale, x, z, 0x7EE) {
        Tree::create(editor, (x, 1, z), Some(footprints), Some(bridges));
    } else if value_noise_01(x - 31, z + 7, 24) > 0.55
        && stands(land.bushes * 2.5, scale, x, z, 0xB05)
    {
        place_bush(editor, x, z, BushKind::Wild);
    }
}

/// Trees and bushes in loose clumps on unused land, more of them the steeper it is. Not by the
/// houses, and only where no canopy was measured.
fn on_rough(
    editor: &mut WorldEditor,
    wild: f64,
    footprints: &BuildingFootprintBitmap,
    bridges: &BridgeSurfaceMap,
    x: i32,
    z: i32,
) {
    let scale = editor.scale();
    let clump = (value_noise_01(x + 57, z + 19, 26) - 0.3).max(0.0) * 4.0;
    let most = wild * clump * 1.5;
    let (tree, bush) = (
        stands(most, scale, x, z, 0x3EE),
        stands(2.0 * most, scale, x, z, 0x3B5),
    );
    if !tree && !bush || editor.canopy_top_m(x, z, 2).is_some() {
        return;
    }
    let (gx, gz) = editor.terrain_gradient(x, z);
    // The gradient is the rise over eight blocks.
    let steep = (0.2 + 0.75 * gx.hypot(gz)).min(1.0);
    let near = |r: i32| (-r..=r).step_by(6);
    let houses = near(24).any(|dx| near(24).any(|dz| footprints.contains(x + dx, z + dz)));
    if houses || (coord_hash(x ^ 0x571, z) % 1000) as f64 >= steep * 1000.0 {
        return;
    }
    if tree {
        Tree::create(editor, (x, 1, z), Some(footprints), Some(bridges));
    } else {
        place_bush(editor, x, z, BushKind::Wild);
    }
}

/// A bale, or a stack round its pole, where the ground is level and free.
fn hay(editor: &mut WorldEditor, stack: bool, x: i32, z: i32) {
    let y = editor.get_absolute_y(x, 0, z);
    let sides = [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)];
    let used = if stack { &sides[..] } else { &sides[..1] };
    let fits = used.iter().all(|(dx, dz)| {
        let (x, z) = (x + dx, z + dz);
        editor.get_absolute_y(x, 0, z) == y
            && editor.check_for_block(x, 0, z, Some(&[GRASS_BLOCK]))
            && !editor.block_exists_absolute(x, y + 1, z)
    });
    if !fits {
        return;
    }
    for (dx, dz) in used {
        editor.set_block_absolute(HAY_BALE, x + dx, y + 1, z + dz, None, None);
    }
    if stack {
        editor.set_block_absolute(HAY_BALE, x, y + 2, z, None, None);
        editor.set_block_absolute(OAK_FENCE, x, y + 3, z, None, None);
    }
}

/// Trees and bushes on some stretches of the edge strips, only where no canopy was measured.
fn on_edge(
    editor: &mut WorldEditor,
    land: &Land,
    roads: &RoadMaskBitmap,
    footprints: &BuildingFootprintBitmap,
    bridges: &BridgeSurfaceMap,
    x: i32,
    z: i32,
) {
    let stretch = coord_hash(x.div_euclid(STRETCH) ^ 0x5E6, z.div_euclid(STRETCH));
    if (stretch % 1000) as f64 >= land.edge_woods * 1000.0
        || editor.canopy_top_m(x, z, 2).is_some()
        || editor.cover_class(x, z) == LC_BUILT_UP
    {
        return;
    }
    // One column of each square may root something, so nothing stands in step.
    let trees = (stretch / 1000).is_multiple_of(3);
    let step = if trees { 9 } else { 5 };
    let square = coord_hash(x.div_euclid(step) ^ 0x91A, z.div_euclid(step));
    let at = |roll: u64| (roll % step as u64) as i32;
    if (x.rem_euclid(step), z.rem_euclid(step)) != (at(square), at(square / 16))
        || square / 1000 % 100 >= 65
        || !clear_of(roads, x, z, 2)
    {
        return;
    }
    if trees {
        Tree::create(editor, (x, 1, z), Some(footprints), Some(bridges));
    } else {
        place_bush(editor, x, z, BushKind::Wild);
    }
}
