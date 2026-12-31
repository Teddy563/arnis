//! Street and park trees: the kinds a country plants, one kind to a street, and as many as
//! our canopy map shows.

use super::{roll, Feature, NatureMap};
use crate::block_definitions::*;
use crate::element_processing::bridges::BridgeSurfaceMap;
use crate::element_processing::bush::BUSH_LEAVES;
use crate::element_processing::highways::SIDEWALK_PAVING;
use crate::element_processing::stations::RAILS;
use crate::element_processing::tree::Tree;
use crate::floodfill_cache::BuildingFootprintBitmap;
use crate::ground_decoration::{is_undergrowth, WOOD};
use crate::land_cover::{LC_BUILT_UP, LC_GRASSLAND, LC_TREE_COVER};
use crate::tile::DEFAULT_TILE_SIZE;
use crate::trees::mapped::{is_conifer_genus, MappedTree};
use crate::world_editor::WorldEditor;

/// The genus whose stand-in also goes before the realm's own models, which stand in blossom.
pub const GREEN_PLUM: &str = "Prunus";

/// Genera no pack has a model of, and the tree that comes closest.
pub const STAND_INS: &[(&str, &str)] = &[
    ("Adenanthera", "ind:Albizia_amara"),
    ("Agonis", "aus:Eucalyptus_camaldulensis"),
    ("Ailanthus", "ind:Toona_sinensis"),
    ("Azadirachta", "ind:Melia_azaderach"),
    ("Bauhinia", "ind:Lagerstroemia_parviflora"),
    ("Bischofia", "ind:Ficus_elastica"),
    ("Callistemon", "aus:Melaleuca_viminea"),
    ("Cassia", "ind:Albizia_amara"),
    ("Catalpa", "ena:Tilia_americana"),
    ("Cenostigma", "sam:Enterolobium_cyclocarpum"),
    ("Cercis", "ind:Lagerstroemia_indica"),
    ("Chionanthus", "ind:Lagerstroemia_parviflora"),
    ("Citrus", "ind:Litchi_sinensis"),
    ("Cupaniopsis", "aus:Ficus_virens"),
    ("Cordyline", "wna:Yucca_brevifolia"),
    ("Dracontomelon", "ind:Toona_sinensis"),
    ("Eugenia", "sam:Luma_apiculata"),
    ("Fagraea", "ind:Toona_sinensis"),
    ("Harpullia", "aus:Ficus_virens"),
    ("Koelreuteria", "ind:Melia_azaderach"),
    ("Lafoensia", "ind:Lagerstroemia_parviflora"),
    ("Ligustrum", "eur:Laurus_nobilis"),
    ("Lophostemon", "aus:Ficus_virens"),
    ("Markhamia", "ind:Lagerstroemia_parviflora"),
    ("Millingtonia", "ind:Dalbergia_tonkinensis"),
    ("Mimusops", "ind:Mangifera_indica"),
    ("Morus", "eur:Malus_sylvestris"),
    ("Nerium", "ind:Lagerstroemia_indica"),
    ("Peltophorum", "afr:Delonix_regia"),
    ("Pittosporum", "aus:Melaleuca_viminea"),
    ("Plumeria", "ind:Lagerstroemia_indica"),
    ("Polyalthia", "asn:Cupressus_sempervirens"),
    ("Pongamia", "ind:Mangifera_indica"),
    // Green: the packs of Europe and America have cherries in blossom alone.
    ("Prunus", "ena:Prunus_caroliniana"),
    ("Pyrus", "eur:Malus_sylvestris"),
    ("Robinia", "eur:Fraxinus_excelsior"),
    ("Samanea", "sam:Enterolobium_cyclocarpum"),
    ("Sambucus", "eur:Malus_sylvestris"),
    ("Sophora", "aus:Acacia_dealbata"),
    ("Spathodea", "ind:Erythrina_fusca"),
    ("Styphnolobium", "ena:Fraxinus_pennsylvanica"),
    ("Syagrus", "ena:Roystonea_regia"),
    ("Syringa", "ind:Lagerstroemia_indica"),
    ("Syzygium", "ind:Mangifera_indica"),
    ("Tabebuia", "sam:Handroanthus_impetiginosus"),
    ("Tamarindus", "ind:Albizia_amara"),
    ("Tecoma", "ind:Lagerstroemia_parviflora"),
    ("Tipuana", "sam:Enterolobium_cyclocarpum"),
    ("Tristaniopsis", "aus:Melaleuca_quinquenervia"),
    ("Xanthostemon", "aus:Melaleuca_quinquenervia"),
    ("Zelkova", "asn:Ulmus_davidiana"),
    // Spelled another way in the packs than on the map.
    ("Rhizophora", "ind:Rhizopora_apiculata"),
    ("Saxegothaea", "sam:Saxegothea_conspicua"),
    ("Cinnamomum", "asn:Camphora_officinarium"),
];

const SALT_KIND: i32 = 0x5E1D;
const SALT_ODD: i32 = 0x0DD5;
const SALT_SPOT: i32 = 0x5907;
/// Ground a tree is not dug into: tracks, water, a sports floor.
const NO_SOIL: &[Block] = &[WATER, RAIL, GRAVEL, GREEN_CONCRETE, RED_CONCRETE, FARMLAND];
/// Of these, what also paves squares.
const COLOURED_PAVING: &[Block] = &[GRAVEL, GREEN_CONCRETE, RED_CONCRETE];
const LEAVES: &[Block] = &[
    OAK_LEAVES,
    BIRCH_LEAVES,
    SPRUCE_LEAVES,
    DARK_OAK_LEAVES,
    JUNGLE_LEAVES,
    ACACIA_LEAVES,
    CHERRY_LEAVES,
    MANGROVE_LEAVES,
    AZALEA_LEAVES,
    FLOWERING_AZALEA_LEAVES,
];
/// Percent of a street's trees that are of the street's own kind.
const OWN_KIND: u64 = 85;
/// Percent of the other trees in town that somebody planted; the rest, and every wood, grow
/// there by nature.
const PLANTED: u64 = 60;

/// Every genus the job may want a model of.
pub fn genera(map: &NatureMap, elements: &[crate::osm_parser::ProcessedElement]) -> Vec<String> {
    let mapped = elements
        .iter()
        .filter(|e| {
            matches!(
                e.tags().get("natural").map(String::as_str),
                Some("tree" | "tree_row")
            )
        })
        .filter_map(|e| MappedTree::from_tags(e.tags(), 0).genus);
    let mut all: Vec<String> = mapped
        .chain(map.all_names(Feature::Street).into_iter().map(String::from))
        .chain(map.all_names(Feature::Home).into_iter().map(String::from))
        .chain(map.all_names(Feature::Grave).into_iter().map(String::from))
        .collect();
    all.sort_unstable();
    all.dedup();
    all
}

/// The genus planted at (x, z), or `None` where the table or the place names none. In paving no
/// birch: towns plant it in grass.
fn genus_at(
    editor: &WorldEditor,
    map: &NatureMap,
    (x, z): (i32, i32),
    conifer: Option<bool>,
) -> Option<&'static str> {
    // The sealed mask lacks squares mapped as relations.
    let square = || editor.yard_land().is_some_and(|l| l.square(x, z).is_some());
    let paved = editor.surface_is_sealed(x, z) || square();
    let mix = map.mix(Feature::Street, x, z)?;
    let odd = roll(x, z, SALT_ODD);
    let street = map.streets.beside(x, z).filter(|_| odd % 100 < OWN_KIND);
    let first = match street {
        Some(s) => crate::deterministic_rng::seeded(s ^ 0x57EE_71E5),
        None => odd / 100,
    };
    // A leaf type on the map rules out the genera of the other.
    (0..8u64)
        .map(|k| mix.pick(first.wrapping_add(k.wrapping_mul(0x9E37_79B9))))
        .filter(|g| !(paved && *g == "Betula"))
        .find(|g| conifer.is_none_or(|c| is_conifer_genus(g) == c))
}

fn planted(genus: &str, height_m: Option<f64>) -> MappedTree {
    MappedTree {
        kind: crate::element_processing::tree::TreeType::Oak,
        genus: Some(genus.to_string()),
        conifer: Some(is_conifer_genus(genus)),
        height_m,
    }
}

/// The palms of avenues, with the metres the shortest and the tallest of them have.
const AVENUE_PALMS: [(&str, u8, u8); 2] = [("Washingtonia", 14, 26), ("Roystonea", 12, 20)];

/// The height in metres of an avenue palm at (x, z), alike along a street, whose palms are of one
/// age. The canopy map reads their small crowns at half of it or less.
fn avenue_palm(map: &NatureMap, genus: &str, x: i32, z: i32) -> Option<f64> {
    let (_, low, high) = AVENUE_PALMS.into_iter().find(|p| p.0 == genus)?;
    let age = match map.streets.beside(x, z) {
        Some(s) => crate::deterministic_rng::seeded(s ^ 0xA6E5),
        None => roll(x, z, SALT_USUAL),
    };
    let height = u64::from(low) + age % u64::from(high - low + 1) + roll(x, z, SALT_SPOT) % 3;
    Some(height as f64)
}

/// A mapped tree without a genus of its own, as what is planted there.
pub fn of_mapped(editor: &WorldEditor, x: i32, z: i32, tree: &MappedTree) -> Option<MappedTree> {
    if tree.genus.is_some() || !editor.nature_rules().regional(x, z) {
        return None;
    }
    let map = editor.nature()?;
    let genus = match tree.conifer {
        None => town_genus(editor, map, (x, z), tree.height_m.map(|h| h as u8)),
        known => genus_at(editor, map, (x, z), known),
    };
    let genus = genus?;
    let height = tree.height_m.or_else(|| avenue_palm(map, genus, x, z));
    Some(planted(genus, height))
}

/// Tallest tree in metres that is still a garden's own; a taller one is a shade tree.
const GARDEN_TREE_M: u8 = 10;
/// Percent of the trees of a wood that a garden keeps where only the land cover shows one. Where the
/// canopy map reaches, crowns stand over 25 to 45 percent of such ground beside houses.
const GARDEN_KEEPS: u64 = 55;
/// Blocks from a building that ground is a garden's; behind it the wood goes on.
const GARDEN_REACH: i32 = 16;
const SALT_GARDEN: i32 = 0x6A4D;
const SALT_USUAL: i32 = 0x3C71;

/// What gardens grow at (x, z), where houses with gardens stand around it.
fn garden_mix(map: &NatureMap, x: i32, z: i32) -> Option<&'static super::Mix> {
    map.mix(Feature::Home, x, z)
        .filter(|_| map.streets.among_houses(x, z))
}

const SALT_GRAVE: i32 = 0x66A7;

/// What grows between graves at (x, z), where a graveyard lies there.
fn grave_genus(map: &NatureMap, x: i32, z: i32) -> Option<&'static str> {
    let mix = map.mix(Feature::Grave, x, z)?;
    map.streets
        .in_graveyard(x, z)
        .then(|| mix.pick(roll(x, z, SALT_GRAVE)))
}

/// The tree a graveyard plants by itself at (x, z), 5 to 10 metres high.
pub fn of_graveyard(editor: &WorldEditor, x: i32, z: i32) -> Option<MappedTree> {
    let genus = grave_genus(editor.nature()?, x, z)?;
    let height = 5.0 + (roll(x, z, SALT_GRAVE) / 1000 % 6) as f64;
    Some(planted(genus, Some(height)))
}

/// The genus of a tree planted in a town at (x, z), `tall` metres high.
fn town_genus(
    editor: &WorldEditor,
    map: &NatureMap,
    (x, z): (i32, i32),
    tall: Option<u8>,
) -> Option<&'static str> {
    if let Some(genus) = grave_genus(map, x, z) {
        return Some(genus);
    }
    match garden_mix(map, x, z).filter(|_| tall.is_none_or(|h| h <= GARDEN_TREE_M)) {
        Some(garden) => Some(garden.pick(roll(x, z, SALT_GARDEN))),
        None => genus_at(editor, map, (x, z), None),
    }
}

/// Tallest tree in metres by the free blocks between its trunk and the nearest wall, so that the
/// crown leaves the balconies free. Estimate: a crown reaches out a third of the tree's height.
const HIGHEST_BY_ROOM: [u8; 7] = [5, 6, 7, 9, 12, 14, 17];
/// Metres a street's row may stand above that: its crowns are cut back on the side of the houses.
const ROW_ABOVE: u8 = 7;

/// The tallest tree (x, z) has room for, or `None` where no wall is near.
fn highest(footprints: &BuildingFootprintBitmap, x: i32, z: i32) -> Option<u8> {
    let near = |&r: &i32| any_near(x, z, r, &|x, z| footprints.contains(x, z));
    let wall = (1..=HIGHEST_BY_ROOM.len() as i32).find(near)?;
    Some(HIGHEST_BY_ROOM[wall as usize - 1])
}

/// A tree the canopy map shows, where it stands in a street, or planted in a town.
pub fn of_canopy(
    editor: &WorldEditor,
    footprints: Option<&BuildingFootprintBitmap>,
    x: i32,
    z: i32,
) -> Option<MappedTree> {
    let map = editor.nature()?;
    if !map.streets.in_town(x, z) || !editor.nature_rules().regional(x, z) {
        return None;
    }
    let tall = editor.canopy_top_m(x, z, CELL / 2).flatten();
    let held = footprints
        .and_then(|f| highest(f, x, z))
        .filter(|&room| tall.is_some_and(|t| t > room));
    let planted_here = held.is_some()
        || map.streets.beside(x, z).is_some()
        || garden_mix(map, x, z).is_some()
        || grave_genus(map, x, z).is_some()
        || (editor.cover_class(x, z) != LC_TREE_COVER && roll(x, z, SALT_KIND) % 100 < PLANTED);
    planted_here
        .then(|| town_genus(editor, map, (x, z), held.or(tall)))
        .flatten()
        .map(|genus| {
            let palm = avenue_palm(map, genus, x, z);
            planted(genus, palm.or(held.map(f64::from)))
        })
}

/// What grows at (x, z) where only the land cover shows a wood, but it is a garden by a house.
fn garden_in_wood(
    editor: &WorldEditor,
    footprints: &BuildingFootprintBitmap,
    x: i32,
    z: i32,
) -> Option<&'static super::Mix> {
    const R: i32 = GARDEN_REACH;
    garden_mix(editor.nature()?, x, z).filter(|_| footprints.any_in(x - R, z - R, x + R, z + R))
}

/// The tree the land cover alone puts at (x, z): `Some(None)` where a garden has none there,
/// `None` away from gardens.
pub fn of_land_cover(
    editor: &WorldEditor,
    footprints: &BuildingFootprintBitmap,
    x: i32,
    z: i32,
) -> Option<Option<MappedTree>> {
    let garden = garden_in_wood(editor, footprints, x, z)?;
    let r = roll(x, z, SALT_GARDEN);
    let height = 5.0 + (r / 100 % 7) as f64;
    Some((r % 100 < GARDEN_KEEPS).then(|| planted(garden.pick(r / 1000), Some(height))))
}

/// Whether the lanes, or beside them the parking, of a street lie at (x, z).
fn on_street(editor: &WorldEditor, x: i32, z: i32) -> bool {
    let beside = || {
        editor
            .nature()
            .is_some_and(|m| m.streets.beside(x, z).is_some())
    };
    editor.on_carriageway(x, z)
        || (editor.surface_is_sealed(x, z) && !for_walkers(editor, x, z) && beside())
}

/// Whether a square, a pedestrian street, a playground or a schoolyard lies at (x, z).
fn for_walkers(editor: &WorldEditor, x: i32, z: i32) -> bool {
    editor.in_square(x, z) || editor.on_pedestrian_street(x, z) || editor.in_play_yard(x, z)
}

/// Whether (x, z) lies in the open part of one of these, where a tree takes a pit: two blocks
/// from the edge, off lanes and car parks.
pub fn on_square(editor: &WorldEditor, x: i32, z: i32) -> bool {
    for_walkers(editor, x, z)
        && !any_near(x, z, 2, &|x, z| {
            !for_walkers(editor, x, z) || editor.on_carriageway(x, z) || editor.in_car_park(x, z)
        })
}

/// Whether the pit of a street tree may lie at (x, z) in a sidewalk OSM maps as a way of its own:
/// one block past the kerb, or at the kerb where the sidewalk is two blocks wide. The block behind
/// it stays free, and the sidewalk runs on along the street both ways: no path ends there.
pub fn in_sidewalk(editor: &WorldEditor, x: i32, z: i32) -> bool {
    let walk = |x: i32, z: i32| editor.on_mapped_path(x, z) && !editor.on_carriageway(x, z);
    if editor.nature().is_none() || !walk(x, z) || for_walkers(editor, x, z) {
        return false;
    }
    let road = |x: i32, z: i32| {
        let other = || !editor.on_mapped_path(x, z) && !for_walkers(editor, x, z);
        editor.on_carriageway(x, z) || (editor.surface_is_sealed(x, z) && other())
    };
    // Which way the road lies, over all of its blocks at this distance.
    let toward = |r: i32| {
        let sum = (-1..=1).flat_map(|dx| (-1..=1).map(move |dz| (dx, dz)));
        let (sx, sz) = sum
            .filter(|&(dx, dz)| (dx, dz) != (0, 0) && road(x + dx * r, z + dz * r))
            .fold((0i32, 0i32), |s, d| (s.0 + d.0, s.1 + d.1));
        let most = sx.abs().max(sz.abs());
        let step = |v: i32| if 2 * v.abs() > most { v.signum() } else { 0 };
        (most > 0).then(|| (step(sx), step(sz)))
    };
    let (kerb, (dx, dz)) = match (toward(1), toward(2)) {
        (Some(d), _) => (true, d),
        (None, Some(d)) => (false, d),
        _ => return false,
    };
    let behind = |k: i32| walk(x - dx * k, z - dz * k);
    let along = |k: i32| walk(x - dz * k, z + dx * k);
    behind(1) && (!kerb || !behind(2)) && along(2) && along(-2)
}

/// Blocks a tree in a square keeps from the railings round a stair to the metro.
const STAIR_ROOM: i32 = 4;

/// Whether such a railing stands near (x, z).
fn by_a_stair(editor: &WorldEditor, x: i32, z: i32) -> bool {
    let y = editor.get_ground_level(x, z) + 1;
    any_near(x, z, STAIR_ROOM, &|x, z| {
        (y..=y + 1).any(|y| editor.check_for_block_absolute(x, y, z, Some(&[IRON_BARS]), None))
    })
}

/// Blocks from a tree on a median within which lanes run on both sides of it.
const MEDIAN_REACH: i32 = 4;

/// Whether (x, z) lies on the green strip between two carriageways, two blocks off any rails.
fn on_median(editor: &WorldEditor, x: i32, z: i32) -> bool {
    let lanes = |dx: i32, dz: i32| {
        (1..=MEDIAN_REACH).any(|d| editor.on_carriageway(x + dx * d, z + dz * d))
    };
    let y = editor.get_ground_level(x, z) + 1;
    [(1, 0), (0, 1), (1, 1), (1, -1)]
        .iter()
        .any(|&(dx, dz)| lanes(dx, dz) && lanes(-dx, -dz))
        && !any_near(x, z, 2, &|x, z| {
            editor.check_for_block_absolute(x, y, z, Some(RAILS), None)
        })
}

/// Whether (x, z) is where the row of its street stands: past the block beside the kerb, which
/// stays free for people on foot. Where a wall leaves two blocks in all, the row stands at the
/// kerb and the block along the wall stays free.
fn in_kerb_strip(
    editor: &WorldEditor,
    footprints: &BuildingFootprintBitmap,
    x: i32,
    z: i32,
) -> bool {
    let street = |r| any_near(x, z, r, &|x, z| on_street(editor, x, z));
    street(2) && (!street(1) || any_near(x, z, 2, &|x, z| footprints.contains(x, z)))
}

/// Blocks on every side the width of a river is read over, and the columns of water there
/// that make it one: a stream or a pool has fewer.
const RIVER_REACH: i32 = 8;
const RIVER_COLUMNS: usize = 130;

/// Whether the canopy map shows a crown of a town's bank trees over a river at (x, z).
pub fn hangs_over_river(editor: &WorldEditor, x: i32, z: i32) -> bool {
    const R: i32 = RIVER_REACH;
    let wide = || {
        editor
            .tree_keep_clear()
            .is_some_and(|w| w.count_in_range(x - R, z - R, x + R, z + R).0 >= RIVER_COLUMNS)
    };
    editor.nature().is_some_and(|m| m.streets.in_town(x, z))
        && editor.canopy_top_m(x, z, 0).flatten().is_some()
        && wide()
}

/// Whether a tree the canopy map shows at (x, z) in a town waits for `fill_canopy`, which finds
/// it a better place: beside the kerb the row stands, and none stands against a wall.
pub fn left_to_the_filler(
    editor: &WorldEditor,
    footprints: Option<&BuildingFootprintBitmap>,
    x: i32,
    z: i32,
) -> bool {
    let at_wall = || {
        by_a_wall(editor, x, z)
            || footprints.is_some_and(|f| any_near(x, z, 1, &|x, z| f.contains(x, z)))
    };
    editor.nature().is_some_and(|m| {
        m.streets.in_town(x, z)
            && (at_wall()
                || (m.streets.beside(x, z).is_some()
                    && any_near(x, z, 2, &|x, z| on_street(editor, x, z))))
    })
}

/// Biomes whose foliage colour no town tree has: yellow brown in savannas and deserts, glaring
/// green in jungles, and what swamps make of it.
fn odd_foliage(biome: &str) -> bool {
    ["savanna", "desert", "badlands", "jungle", "swamp"]
        .iter()
        .any(|b| biome.contains(b))
}

const SALT_LEAF: i32 = 0x1EAC;
/// Degrees of latitude the tropics reach.
const TROPIC: f64 = 23.5;

/// The leaves of the town tree at (x, z) in place of those the biome would tint wrongly. The
/// colour is the biome's, whatever the leaf, so they become leaves of a fixed colour:
/// a warm mid green in the tropics, elsewhere half of them as dark as live oaks.
pub fn town_leaves(editor: &WorldEditor, x: i32, z: i32, palm: bool) -> Option<Block> {
    let map = editor.nature()?;
    if !map.streets.in_town(x, z) {
        return None;
    }
    // A crown reaches over the border of a biome.
    let odd = |(dx, dz)| editor.biome_at(x + dx, z + dz).is_some_and(odd_foliage);
    if ![(0, 0), (-5, 0), (5, 0), (0, -5), (0, 5)]
        .into_iter()
        .any(odd)
    {
        return None;
    }
    let r = roll(x, z, SALT_LEAF) % 100;
    Some(match map.centres[map.cell(x, z)].0.abs() < TROPIC {
        _ if palm => AZALEA_LEAVES,
        true if r < 65 => AZALEA_LEAVES,
        false if r < 50 => SPRUCE_LEAVES,
        _ => BIRCH_LEAVES,
    })
}

/// Leaves that take the colour of the biome.
pub const TINTED_LEAVES: &[Block] = &[
    OAK_LEAVES,
    DARK_OAK_LEAVES,
    JUNGLE_LEAVES,
    ACACIA_LEAVES,
    MANGROVE_LEAVES,
];

/// Whether a building or a gate stands beside (x, z): parts of a house reach past its footprint.
/// The wall round a yard is lower, and a tree may stand by it.
fn by_a_wall(editor: &WorldEditor, x: i32, z: i32) -> bool {
    let y = editor.get_ground_level(x, z);
    any_near(x, z, 1, &|x, z| {
        [2, 4].into_iter().all(|d| {
            let b = editor.get_block_absolute(x, y + d, z);
            b.is_some_and(|b| !LEAVES.contains(&b) && !is_undergrowth(b))
        })
    })
}

/// Whether (x, z) lies beside a door or a gate, or within two blocks straight before one.
pub fn by_a_door(editor: &WorldEditor, x: i32, z: i32) -> bool {
    let y = editor.get_ground_level(x, z);
    let door = |dx: i32, dz: i32| {
        [1, 2].into_iter().any(|d| {
            let b = editor.get_block_absolute(x + dx, y + d, z + dz);
            b.is_some_and(|b| b.name().ends_with("_door") || b.name().ends_with("_gate"))
        })
    };
    let ahead = [(2, 0), (-2, 0), (0, 2), (0, -2)];
    any_near(0, 0, 1, &door) || ahead.into_iter().any(|(dx, dz)| door(dx, dz))
}

fn any_near(x: i32, z: i32, r: i32, hit: &dyn Fn(i32, i32) -> bool) -> bool {
    (-r..=r).any(|dx| (-r..=r).any(|dz| hit(x + dx, z + dz)))
}

/// A tree of a given height planted in a garden or between blocks of flats.
pub fn of_height(editor: &WorldEditor, x: i32, z: i32, height_m: f64) -> MappedTree {
    let genus = editor
        .nature()
        .and_then(|map| genus_at(editor, map, (x, z), None));
    match genus {
        Some(genus) => planted(genus, Some(height_m)),
        None => MappedTree {
            kind: crate::element_processing::tree::TreeType::Oak,
            genus: None,
            conifer: Some(false),
            height_m: Some(height_m),
        },
    }
}

/// Free blocks between a filled-in trunk and the edge of its tile: the next tile is filled on
/// its own and cannot see it.
const TILE_MARGIN: i32 = 2;

/// Whether (x, z) keeps `TILE_MARGIN` from the edge of its tile.
fn inside_tile(x: i32, z: i32) -> bool {
    let inner = TILE_MARGIN..DEFAULT_TILE_SIZE - TILE_MARGIN;
    [x, z]
        .iter()
        .all(|v| inner.contains(&v.rem_euclid(DEFAULT_TILE_SIZE)))
}

/// Side of the lattice cells the crown cover is compared in; it divides every tile.
const CELL: i32 = 8;
/// Every how many blocks a column is looked at.
const STEP: usize = 2;
/// Sampled columns out of 16 the map may show leafy and we bare before a tree is due.
const SHORTFALL: usize = 3;
/// Spots tried in a cell before it stays short.
const TRIES: usize = 10;
/// Tallest tree the filler plants, in metres.
const STREET_TREE_M: u8 = 16;
/// Metres between the trees of a street's row.
const ROW_STEP_M: f64 = 8.0;
/// Blocks along the kerb a tree of the row moves where its own place is taken.
const STEP_ASIDE: i32 = 3;
/// Highest crown in metres believed over a roof.
const OVER_ROOF_M: u8 = 12;

/// Of the 25 columns looked at round a place in the row, those the map must show leafy for a
/// tree there: fewer are the rim of a crown that stands elsewhere.
const CROWN_SHOWN: usize = 5;

/// Of the 25 columns looked at round (x, z), those the canopy map shows leafy.
fn leafy_near(editor: &WorldEditor, x: i32, z: i32) -> usize {
    let near = || (-4..=4).step_by(STEP);
    let leafy = |&(dx, dz): &(i32, i32)| {
        let seen = editor.canopy_top_m(x + dx, z + dz, 0);
        seen.flatten().is_some()
    };
    near()
        .flat_map(|dx| near().map(move |dz| (dx, dz)))
        .filter(leafy)
        .count()
}

/// Whether the canopy map shows a crown over a place in a street's row.
fn crown_shown(editor: &WorldEditor, x: i32, z: i32) -> bool {
    leafy_near(editor, x, z) >= CROWN_SHOWN
}

/// Furthest in blocks the next mapped tree may stand to keep a crown narrow.
const CROWDED: i32 = 8;

/// Blocks to the next tree where OSM maps trees so close that full crowns would make a wood of
/// a square or a row; `None` where the canopy map shows a closed roof of leaves, or no mapped
/// neighbour stands near.
pub fn crowded(editor: &WorldEditor, x: i32, z: i32) -> Option<i32> {
    editor.nature()?;
    let gap = editor.gap_to_next_mapped(x, z, CROWDED)?;
    (leafy_near(editor, x, z) < 13).then_some(gap.max(4))
}

/// A town's trees where the canopy map has no reading.
struct Usual {
    /// Percent of the places in a street's row that hold a tree.
    street: u64,
    /// Percent of the cells between the houses that do.
    yards: u64,
    /// Metres of a grown street tree.
    grown: u8,
}

fn usual(map: &NatureMap, x: i32, z: i32) -> Usual {
    let share = |name| map.mix(Feature::Crowns, x, z).map(|m| m.weight(name));
    Usual {
        street: share("Street").unwrap_or(20).into(),
        yards: share("Yards").unwrap_or(7).into(),
        grown: share("Grown").unwrap_or(10) as u8,
    }
}

/// Percent of its places a street with a row of trees fills; the other streets have none.
const FULL_ROW: u64 = 70;

/// The height in metres of the tree a street's row has at (x, z) by the usual share of the town.
fn usual_in_row(map: &NatureMap, x: i32, z: i32) -> Option<u8> {
    let town = usual(map, x, z);
    let street = map.streets.beside(x, z)?;
    let full = town.street.max(FULL_ROW);
    let row = roll(street as i32, (street >> 32) as i32, SALT_USUAL) % full < town.street;
    let r = roll(x.div_euclid(CELL), z.div_euclid(CELL), SALT_USUAL);
    (row && r % 100 < full).then(|| town.grown - (r / 100 % 4) as u8)
}

/// The height in metres of the tree a cell between houses has by the usual share of the town.
fn usual_in_cell(editor: &WorldEditor, map: &NatureMap, x0: i32, z0: i32) -> Option<u8> {
    let (x, z) = (x0 + CELL / 2, z0 + CELL / 2);
    let r = roll(x0, z0, SALT_USUAL);
    let open = matches!(editor.cover_class(x, z), LC_BUILT_UP | LC_GRASSLAND);
    let planted = editor.yard_land().is_some_and(|l| l.on_plot(x, z));
    let garden = garden_mix(map, x, z).is_some();
    let tallest = if garden {
        GARDEN_TREE_M
    } else {
        usual(map, x, z).grown
    };
    (open && !planted && r % 100 < usual(map, x, z).yards).then(|| tallest - (r / 100 % 4) as u8)
}

/// The height in metres a street tree at (x, z) has grown to, as far as the walls let it: the
/// canopy map reads the narrow crowns of a street too low. One in eight is young.
pub fn grown_in_street(
    editor: &WorldEditor,
    footprints: Option<&BuildingFootprintBitmap>,
    x: i32,
    z: i32,
) -> Option<u8> {
    let map = editor.nature()?;
    let r = roll(x, z, SALT_USUAL);
    let old =
        !r.is_multiple_of(8) && map.streets.in_town(x, z) && map.streets.beside(x, z).is_some();
    old.then(|| {
        let tall = usual(map, x, z).grown - (r / 8 % 3) as u8;
        let room = footprints.and_then(|f| highest(f, x, z));
        room.map_or(tall, |h| tall.min(h + ROW_ABOVE))
    })
}

/// Plants the trees our canopy map shows in towns where the streets, sidewalks and yards
/// took their slots, at the best free spots of each cell that is well short of leaves.
pub fn fill_canopy(
    editor: &mut WorldEditor,
    footprints: &BuildingFootprintBitmap,
    bridges: &BridgeSurfaceMap,
    (min_x, max_x, min_z, max_z): (i32, i32, i32, i32),
) {
    let Some(map) = editor.nature().cloned() else {
        return;
    };
    if editor.scale() < 0.7 {
        return;
    }
    // The rows of the streets first: a tree at every step where the map shows a crown, or as
    // near to it along the kerb as one can stand.
    let step = ROW_STEP_M * editor.scale();
    let mut row: Vec<(i32, i32, i32)> = Vec::new();
    for z in min_z..=max_z {
        for x in min_x..=max_x {
            let Some(off) = map.streets.off_step(x, z, step) else {
                continue;
            };
            if off.abs() <= STEP_ASIDE
                && (in_kerb_strip(editor, footprints, x, z) || in_sidewalk(editor, x, z))
                && map.streets.in_town(x, z)
                && free_spot(editor, footprints, x, z)
            {
                row.push((off, x, z));
            }
        }
    }
    row.sort_unstable_by_key(|&(off, x, z)| (off.abs(), off, x, z));
    for (_, x, z) in row {
        let tall = match editor.canopy_top_m(x, z, CELL / 2) {
            Some(_) if !crown_shown(editor, x, z) => None,
            Some(seen) => seen.map(|h| h.max(grown_in_street(editor, None, x, z).unwrap_or(0))),
            None => usual_in_row(&map, x, z),
        };
        if let Some(tall) = tall {
            let room = highest(footprints, x, z).map_or(tall, |h| h + ROW_ABOVE);
            let tall = tall.min(room);
            let genus = genus_at(editor, &map, (x, z), None);
            plant(editor, footprints, bridges, (x, z), genus, tall, APART);
        }
    }
    let cells = |lo: i32, hi: i32| (lo.div_euclid(CELL)..=hi.div_euclid(CELL)).map(|c| c * CELL);
    for z0 in cells(min_z, max_z) {
        for x0 in cells(min_x, max_x) {
            let whole =
                x0 >= min_x && z0 >= min_z && x0 + CELL - 1 <= max_x && z0 + CELL - 1 <= max_z;
            let (x, z) = (x0 + CELL / 2, z0 + CELL / 2);
            if whole && (map.streets.in_town(x, z) || wood_genus(editor, x, z).is_some()) {
                fill_cell(editor, footprints, bridges, x0, z0);
            }
        }
    }
}

fn fill_cell(
    editor: &mut WorldEditor,
    footprints: &BuildingFootprintBitmap,
    bridges: &BridgeSurfaceMap,
    x0: i32,
    z0: i32,
) {
    // Beside a street a crown may hang over the roofs; taller than a tree it is the house.
    let street = editor
        .nature()
        .is_some_and(|m| m.streets.beside(x0 + CELL / 2, z0 + CELL / 2).is_some());
    let read = editor.canopy_top_m(x0 + CELL / 2, z0 + CELL / 2, CELL / 2);
    let guess = match (read, editor.nature()) {
        (None, Some(map)) if !street => usual_in_cell(editor, map, x0, z0),
        _ => None,
    };
    if read.is_none() && guess.is_none() {
        return;
    }
    let leafy = |e: &WorldEditor, x, z| {
        if guess.is_some() {
            return !footprints.contains(x, z);
        }
        e.canopy_top_m(x, z, 0)
            .flatten()
            .is_some_and(|h| !footprints.contains(x, z) || (street && h <= OVER_ROOF_M))
    };
    let covered = |e: &WorldEditor, x: i32, z: i32| {
        let y = e.get_ground_level(x, z);
        (y + 2..y + 24).any(|y| e.check_for_block_absolute(x, y, z, Some(LEAVES), None))
    };
    let count = |hit: &dyn Fn(i32, i32) -> bool| {
        let xs = (x0..x0 + CELL).step_by(STEP);
        xs.flat_map(|x| (z0..z0 + CELL).step_by(STEP).map(move |z| (x, z)))
            .filter(|&(x, z)| hit(x, z))
            .count()
    };
    // Without a reading the cell gets one tree.
    let most = guess.map_or(usize::MAX, |_| SHORTFALL);
    let shown = count(&|x, z| leafy(editor, x, z)).min(most);
    if shown < SHORTFALL {
        return;
    }
    let standing = count(&|x, z| covered(editor, x, z));
    if shown < standing + SHORTFALL {
        return;
    }
    // Open ground away from walls first; beside the kerb only the row stands.
    let mut spots: Vec<(i32, i32, i32)> = Vec::new();
    for x in x0..x0 + CELL {
        for z in z0..z0 + CELL {
            let kerb = |r| any_near(x, z, r, &|x, z| on_street(editor, x, z));
            // Medians and squares take only trees the map has measured.
            if !free_spot(editor, footprints, x, z)
                || (kerb(2) && (read.is_none() || !on_median(editor, x, z)))
                || (read.is_none() && editor.surface_is_sealed(x, z))
            {
                continue;
            }
            let wall = any_near(x, z, 2, &|x, z| footprints.contains(x, z));
            let score =
                3 * i32::from(leafy(editor, x, z)) - 4 * i32::from(wall) - 2 * i32::from(kerb(1))
                    + (roll(x, z, SALT_SPOT) % 3) as i32;
            spots.push((-score, x, z));
        }
    }
    spots.sort_unstable();
    let Some(map) = editor.nature().cloned() else {
        return;
    };
    let mut tries = TRIES;
    for (_, x, z) in spots {
        if tries == 0 {
            return;
        }
        // As tall as the crown the map shows round it, not its nearest edge.
        let tall = guess.or_else(|| editor.canopy_top_m(x, z, CELL / 2).flatten());
        let room = highest(footprints, x, z).unwrap_or(STREET_TREE_M);
        let tall = tall.unwrap_or(STREET_TREE_M).min(room);
        let (genus, apart) = if map.streets.in_town(x0 + CELL / 2, z0 + CELL / 2) {
            (town_genus(editor, &map, (x, z), Some(tall)), APART)
        } else {
            // Stems of a wood stand closer than street trees, or narrow crowns never meet.
            (wood_genus(editor, x, z), APART - 1)
        };
        match plant(editor, footprints, bridges, (x, z), genus, tall, apart) {
            Planted::Crowded => continue,
            Planted::Tried => tries -= 1,
        }
        // A small crown leaves room for another.
        if shown < count(&|x, z| covered(editor, x, z)) + SHORTFALL {
            return;
        }
    }
}

/// What closes a gap in the measured wood at (x, z), away from towns.
fn wood_genus(editor: &WorldEditor, x: i32, z: i32) -> Option<&'static str> {
    let rules = editor.nature_rules();
    // Fewer trees asked for leave gaps on purpose.
    if rules.planting() < 1.0 || !rules.regional(x, z) {
        return None;
    }
    editor.canopy_top_m(x, z, CELL / 2)??;
    let wood = super::forests::wood(editor, x, z, false)?;
    editor.tree_pack()?.wild_genus(wood, x, z)
}

/// Whether the paint of a zebra crossing lies on the lanes within `TILE_MARGIN` of (x, z).
fn by_a_crossing(editor: &WorldEditor, x: i32, z: i32) -> bool {
    any_near(x, z, TILE_MARGIN, &|x, z| {
        let level = editor.get_ground_level(x, z);
        editor.on_carriageway(x, z)
            && editor.get_block_absolute(x, level, z) == Some(WHITE_CONCRETE)
    })
}

/// Whether a trunk may stand at (x, z): off tile edges, walls, roads, paths, doors and beaches.
fn free_spot(editor: &WorldEditor, footprints: &BuildingFootprintBitmap, x: i32, z: i32) -> bool {
    let walk = in_sidewalk(editor, x, z);
    inside_tile(x, z)
        && (!editor.surface_is_sealed(x, z)
            || ((walk || on_square(editor, x, z)) && !by_a_stair(editor, x, z)))
        && if walk {
            !by_a_crossing(editor, x, z)
        } else {
            !editor.on_mapped_path(x, z)
        }
        && !editor.in_door_way(x, z)
        && !editor.near_beach(x, z, 4.0)
        && !any_near(x, z, 1, &|x, z| footprints.contains(x, z))
        && !by_a_wall(editor, x, z)
        && !by_a_door(editor, x, z)
}

enum Planted {
    /// Another trunk stands too near, or nothing can root here.
    Crowded,
    Tried,
}

/// Blocks over a spot that no part of a building may reach into.
const OVERHEAD: i32 = 24;
/// Blocks round a trunk of the filler that hold no other.
const APART: i32 = 3;

/// Plants a tree of `genus` at (x, z), `tall` metres high at most and `apart` from others.
fn plant(
    editor: &mut WorldEditor,
    footprints: &BuildingFootprintBitmap,
    bridges: &BridgeSurfaceMap,
    (x, z): (i32, i32),
    genus: Option<&str>,
    tall: u8,
    apart: i32,
) -> Planted {
    let level = editor.get_ground_level(x, z);
    if any_near(x, z, apart, &|x, z| {
        editor.check_for_block_absolute(x, level + 2, z, Some(WOOD), None)
    }) {
        return Planted::Crowded;
    }
    // Grass and ferns give way to the trunk, a bush does not, and neither is the ground.
    let block = |y| editor.get_block_absolute(x, y, z);
    let empty = |y| block(y).is_none_or(is_undergrowth);
    let bush = |y| block(y).is_some_and(|b| LEAVES.contains(&b));
    // Its sidewalk may lie a block off the land; any other thing up there is a low wall or a pot.
    let firm = |y| !empty(y) && !bush(y);
    let raised = |b| SIDEWALK_PAVING.contains(&b) || b == GRASS_BLOCK;
    let Some(shift) = [1, 0, -1].into_iter().find(|s| firm(level + s)) else {
        return Planted::Crowded;
    };
    if shift == 1 && !block(level + 1).is_some_and(raised) {
        return Planted::Crowded;
    }
    let ground = level + shift;
    // Under a balcony or a roof the trunk would be cut away.
    let open = |y| !firm(y) || block(y).is_some_and(|b| WOOD.contains(&b));
    let clear = (1..=4).all(|d| empty(ground + d)) && (5..=OVERHEAD).all(|d| open(ground + d));
    let soil = editor.get_block_absolute(x, ground, z);
    let square = on_square(editor, x, z) || in_sidewalk(editor, x, z);
    let soil = soil.filter(|b| {
        (!NO_SOIL.contains(b) || (square && COLOURED_PAVING.contains(b)))
            && !BUSH_LEAVES.contains(b)
    });
    let Some(top) = soil.filter(|_| clear) else {
        return Planted::Crowded;
    };
    let Some(genus) = genus else {
        return Planted::Tried;
    };
    let palm = editor
        .nature()
        .and_then(|map| avenue_palm(map, genus, x, z));
    let tall = palm.unwrap_or_else(|| tall.min(STREET_TREE_M).into());
    let tree = planted(genus, Some(tall));
    // A pit of soil in the sidewalk, paved again where no tree takes it.
    let paved = if square {
        ![GRASS_BLOCK, SAND].contains(&top)
    } else {
        SIDEWALK_PAVING.contains(&top)
    };
    if paved {
        editor.set_block_absolute(COARSE_DIRT, x, ground, z, None, Some(&[]));
    }
    let at = (x, 1 + shift, z);
    if editor.nature_rules().regional(x, z) {
        Tree::create_planted(editor, at, &tree, Some(footprints), Some(bridges));
    } else {
        Tree::create_from_canopy(editor, at, Some(footprints), Some(bridges));
    }
    if paved && !editor.block_exists_absolute(x, ground + 1, z) {
        editor.set_block_absolute(top, x, ground, z, None, Some(&[]));
    }
    Planted::Tried
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coordinate_system::{cartesian::XZBBox, geographic::LLBBox};
    use crate::floodfill_cache::CoordinateBitmap;
    use std::sync::Arc;

    #[test]
    fn a_tree_is_as_tall_as_the_walls_leave_room() {
        let area = XZBBox::rect_from_min_max(0, 0, 63, 63).unwrap();
        let mut walls = BuildingFootprintBitmap::new(&area);
        walls.set(10, 10);
        let at = |d: i32| highest(&walls, 10 + d, 10);
        assert_eq!(
            (at(1), at(4), at(7), at(8)),
            (Some(5), Some(9), Some(17), None)
        );
    }

    #[test]
    fn savannas_deserts_and_jungles_do_not_colour_town_trees() {
        for b in [
            "savanna",
            "windswept_savanna",
            "desert",
            "sparse_jungle",
            "mangrove_swamp",
        ] {
            assert!(odd_foliage(&format!("minecraft:{b}")), "{b}");
        }
        for b in ["plains", "forest", "taiga", "river", "meadow", "beach"] {
            assert!(!odd_foliage(&format!("minecraft:{b}")), "{b}");
        }
    }

    // A tree takes the place of the grass, and stands by a yard's wall but not by a house's.
    #[test]
    fn a_trunk_stands_in_grass_and_by_a_low_wall() {
        let area = XZBBox::rect_from_min_max(0, 0, 63, 63).unwrap();
        let canopy = crate::canopy::CanopyData::from_grid(vec![12; 64 * 64], 64, 64);
        let ground = crate::ground::Ground::new_flat_canopy_test(canopy, 64, 64);
        ground.set_nature(NatureMap::of_town(44.43, 26.1, &area));
        let geo = LLBBox::new(44.43, 26.1, 44.431, 26.101).unwrap();
        let mut e = WorldEditor::new(std::env::temp_dir(), &area, geo);
        e.set_ground(Arc::new(ground));
        for x in 0..64 {
            for z in 0..64 {
                e.set_block_absolute(GRASS_BLOCK, x, 0, z, None, None);
                e.set_block_absolute(TALL_GRASS_BOTTOM, x, 1, z, None, None);
                e.set_block_absolute(TALL_GRASS_TOP, x, 2, z, None, None);
            }
        }
        for (x, tall) in [(10, 3), (40, 6)] {
            for y in 1..=tall {
                e.set_block_absolute(BRICK, x, y, 10, None, Some(&[]));
            }
        }
        assert!(!by_a_wall(&e, 20, 20));
        assert!(!by_a_wall(&e, 11, 10));
        assert!(by_a_wall(&e, 41, 10));
        e.set_block_absolute(BRICK, 50, 1, 50, None, Some(&[]));
        e.set_block_absolute(OAK_DOOR, 20, 1, 20, None, Some(&[]));
        assert!(by_a_door(&e, 21, 21) && by_a_door(&e, 20, 22));
        assert!(!by_a_door(&e, 22, 22) && !by_a_door(&e, 20, 23));
        let (walls, bridges) = (
            BuildingFootprintBitmap::new(&area),
            BridgeSurfaceMap::empty(),
        );
        let mut set = |x, z| plant(&mut e, &walls, &bridges, (x, z), Some("Quercus"), 10, APART);
        assert!(matches!(set(50, 50), Planted::Crowded));
        set(30, 40);
        assert!(e.check_for_block_absolute(30, 1, 40, Some(WOOD), None));
    }

    // The filler took a tuft for the ground, and the tree that cleared it was left hanging.
    #[test]
    fn no_trunk_hangs_over_grass_and_ferns() {
        let area = XZBBox::rect_from_min_max(0, 0, 63, 63).unwrap();
        let canopy = crate::canopy::CanopyData::from_grid(vec![12; 64 * 64], 64, 64);
        let ground = crate::ground::Ground::new_flat_canopy_test(canopy, 64, 64);
        ground.set_nature(NatureMap::of_town(44.43, 26.1, &area));
        let geo = LLBBox::new(44.43, 26.1, 44.431, 26.101).unwrap();
        let mut e = WorldEditor::new(std::env::temp_dir(), &area, geo);
        e.set_ground(Arc::new(ground));
        for (x, z) in (0..64).flat_map(|x| (0..64).map(move |z| (x, z))) {
            e.set_block_absolute(GRASS_BLOCK, x, 0, z, None, None);
            let tuft = [GRASS, FERN, AZALEA_LEAVES][((x + z) % 3) as usize];
            e.set_block_absolute(tuft, x, 1, z, None, None);
        }
        let (walls, bridges) = (
            BuildingFootprintBitmap::new(&area),
            BridgeSurfaceMap::empty(),
        );
        fill_canopy(&mut e, &walls, &bridges, (0, 63, 0, 63));
        // Branches start higher up.
        let mut trunks = 0;
        for (x, z) in (0..64).flat_map(|x| (0..64).map(move |z| (x, z))) {
            let wood = |y| e.check_for_block_absolute(x, y, z, Some(WOOD), None);
            let Some(y) = (1..=3).find(|&y| wood(y)).filter(|&y| wood(y + 1)) else {
                continue;
            };
            let under = e.get_block_absolute(x, y - 1, z);
            let firm = under.is_some_and(|b| !is_undergrowth(b) && !LEAVES.contains(&b));
            assert!(firm, "{x} {y} {z}: {under:?}");
            trunks += 1;
        }
        assert!(trunks > 8, "{trunks}");
    }

    // Two tiles filled on their own plant no two trunks side by side, and none in a footpath.
    #[test]
    fn the_filler_keeps_off_tile_edges_and_footpaths() {
        let area = XZBBox::rect_from_min_max(480, 0, 543, 63).unwrap();
        let canopy = crate::canopy::CanopyData::from_grid(vec![12; 64 * 64], 64, 64);
        let ground = crate::ground::Ground::new_flat_canopy_test(canopy, 64, 64);
        ground.set_nature(NatureMap::of_town(44.43, 26.1, &area));
        let ground = Arc::new(ground);
        let mut path = CoordinateBitmap::new(&area);
        for x in 480..544 {
            path.set(x, 20);
        }
        let path = Arc::new(path);
        let bridges = BridgeSurfaceMap::empty();
        let footprints = BuildingFootprintBitmap::new(&area);
        let mut trunks = Vec::new();
        for (x0, x1) in [(480, 511), (512, 543)] {
            let geo = LLBBox::new(44.43, 26.1, 44.431, 26.101).unwrap();
            let mut e = WorldEditor::new(std::env::temp_dir(), &area, geo);
            e.set_ground(Arc::clone(&ground));
            e.set_ground_origin(480, 0);
            e.set_mapped_paths(Arc::clone(&path));
            for x in x0..=x1 {
                for z in 0..64 {
                    e.set_block_absolute(GRASS_BLOCK, x, 0, z, None, None);
                    if z % 3 > 0 {
                        e.set_block_absolute(GRASS, x, 1, z, None, None);
                    }
                }
            }
            fill_canopy(&mut e, &footprints, &bridges, (x0, x1, 0, 63));
            let wood = |x: i32, z: i32| e.check_for_block_absolute(x, 1, z, Some(WOOD), None);
            // None on top of the grass that grew there.
            let hangs = |x, z| !wood(x, z) && e.check_for_block_absolute(x, 2, z, Some(WOOD), None);
            assert!(!(x0..=x1).any(|x| (0..64).any(|z| hangs(x, z))));
            trunks.extend(
                (x0..=x1)
                    .flat_map(|x| (0..64).map(move |z| (x, z)))
                    .filter(|&(x, z)| wood(x, z)),
            );
        }
        assert!(trunks.len() > 8, "{}", trunks.len());
        for &(x, z) in &trunks {
            assert!(inside_tile(x, z), "{x} {z}");
            assert_ne!(z, 20, "{x}: in the footpath");
        }
        for side in [480..512, 512..544] {
            assert!(trunks.iter().any(|t| side.contains(&t.0)));
        }
    }

    // A paved square takes the trees the map shows in pits, off its edge and any car park.
    #[test]
    fn a_square_takes_trees_in_pits_but_a_car_park_none() {
        let area = XZBBox::rect_from_min_max(0, 0, 31, 31).unwrap();
        let canopy = crate::canopy::CanopyData::from_grid(vec![12; 32 * 32], 32, 32);
        let ground = crate::ground::Ground::new_flat_canopy_test(canopy, 32, 32);
        ground.set_nature(NatureMap::of_town(44.43, 26.1, &area));
        let ground = Arc::new(ground);
        let cells = || (0..32).flat_map(|x| (0..32).map(move |z| (x, z)));
        let mut paved = CoordinateBitmap::new(&area);
        cells().for_each(|(x, z)| paved.set(x, z));
        let paved = Arc::new(paved);
        let trunks = |square: bool, parking: bool, stair: bool| {
            let geo = LLBBox::new(44.43, 26.1, 44.431, 26.101).unwrap();
            let mut e = WorldEditor::new(std::env::temp_dir(), &area, geo);
            e.set_ground(Arc::clone(&ground));
            e.set_sealed_surface(Arc::clone(&paved));
            if square {
                e.set_squares(Arc::new(cells().collect()));
            }
            if parking {
                e.set_car_parks(Some(Arc::clone(&paved)));
            }
            for (x, z) in cells() {
                e.set_block_absolute(SMOOTH_STONE, x, 0, z, None, None);
            }
            if stair {
                e.set_block_absolute(IRON_BARS, 16, 1, 16, None, None);
            }
            let footprints = BuildingFootprintBitmap::new(&area);
            let bridges = BridgeSurfaceMap::empty();
            fill_canopy(&mut e, &footprints, &bridges, (0, 31, 0, 31));
            let wood = |x: i32, z: i32| e.check_for_block_absolute(x, 2, z, Some(WOOD), None);
            let found: Vec<_> = cells().filter(|&(x, z)| wood(x, z)).collect();
            assert!(found.iter().all(|&(x, z)| x.min(z) >= 2 && x.max(z) <= 29));
            let by_the_stair = |&(x, z): &(i32, i32)| (x - 16).abs().max((z - 16).abs()) <= 4;
            assert!(!stair || !found.iter().any(by_the_stair));
            found.len()
        };
        assert!(trunks(true, false, false) >= 4);
        assert!(trunks(true, false, true) >= 2, "round a stair to the metro");
        assert_eq!(trunks(true, true, false), 0, "a car park");
        assert_eq!(trunks(false, false, false), 0, "other paving");
    }

    #[test]
    fn avenue_palms_are_grown_and_other_trees_as_tall_as_measured() {
        let area = XZBBox::rect_from_min_max(0, 0, 63, 63).unwrap();
        let map = NatureMap::of_town(34.05, -118.25, &area);
        let tall = |genus| {
            let all = (0..64).map(|x| avenue_palm(&map, genus, x, 5));
            all.collect::<Option<Vec<f64>>>()
        };
        let fan = tall("Washingtonia").unwrap();
        assert!(fan.iter().all(|h| (14.0..=28.0).contains(h)));
        assert!(fan.iter().any(|h| *h >= 22.0));
        assert_eq!((tall("Platanus"), tall("Phoenix")), (None, None));
    }

    // A street with sidewalks mapped as ways of their own: its row stands one block past the kerb,
    // or at the kerb of a sidewalk two blocks wide; not in a path that ends at the street.
    #[test]
    fn a_mapped_sidewalk_takes_the_row_of_its_street() {
        let area = XZBBox::rect_from_min_max(0, 0, 63, 63).unwrap();
        let canopy = crate::canopy::CanopyData::from_grid(vec![12; 64 * 64], 64, 64);
        let ground = crate::ground::Ground::new_flat_canopy_test(canopy, 64, 64);
        ground.set_nature(NatureMap::of_town(44.81, 20.46, &area));
        let geo = LLBBox::new(44.81, 20.46, 44.811, 20.461).unwrap();
        let mut e = WorldEditor::new(std::env::temp_dir(), &area, geo);
        e.set_ground(Arc::new(ground));
        // Lanes at z 28..=34, a sidewalk of four blocks north, of two south, a path of three
        // running north from the street.
        let lane = |z: i32| (28..=34).contains(&z);
        let path = |x: i32, z: i32| (30..=32).contains(&x) && z < 24;
        let walk = |x: i32, z: i32| (24..=27).contains(&z) || z == 35 || z == 36 || path(x, z);
        let (mut lanes, mut walks) = (CoordinateBitmap::new(&area), CoordinateBitmap::new(&area));
        let mut sealed = CoordinateBitmap::new(&area);
        for (x, z) in (0..64).flat_map(|x| (0..64).map(move |z| (x, z))) {
            if lane(z) {
                lanes.set(x, z);
            } else if walk(x, z) {
                walks.set(x, z);
            }
            if lane(z) || walk(x, z) {
                sealed.set(x, z);
            }
        }
        e.set_carriageway(Arc::new(lanes));
        e.set_mapped_paths(Arc::new(walks));
        e.set_sealed_surface(Arc::new(sealed));
        let rows: Vec<i32> = (0..64).filter(|&z| in_sidewalk(&e, 10, z)).collect();
        assert_eq!(rows, [26, 35]);
        assert!(
            (0..24).all(|z| !in_sidewalk(&e, 31, z)),
            "the path stays free"
        );
        for (x, z) in (0..64).flat_map(|x| (0..64).map(move |z| (x, z))) {
            let paving = if lane(z) { GRAY_CONCRETE } else { SMOOTH_STONE };
            e.set_block_absolute(paving, x, 0, z, None, None);
        }
        let footprints = BuildingFootprintBitmap::new(&area);
        let spot = |z| free_spot(&e, &footprints, 10, z);
        assert!(spot(26) && spot(35));
        let map = NatureMap::of_town(60.17, 24.94, &area); // Helsinki, three trees in ten birches
        let birch = |x, z| genus_at(&e, &map, (x, z), None) == Some("Betula");
        assert!(!(0..64).any(|x| birch(x, 26)), "in paving");
        assert!((0..24).any(|z| birch(10, z)), "in grass");
        assert!(![25, 27, 28, 36].into_iter().any(spot));
        e.set_block_absolute(WHITE_CONCRETE, 10, 0, 28, Some(&[GRAY_CONCRETE]), None);
        let spot = |z| free_spot(&e, &footprints, 10, z);
        assert!(!spot(26) && spot(35), "a crossing starts at z 28");
    }

    // Trees mapped 6 blocks apart keep narrow crowns, unless the canopy map shows a roof of
    // leaves there; one that stands alone grows as it likes.
    #[test]
    fn trees_mapped_close_together_keep_their_crowns_narrow() {
        use crate::osm_parser::{ProcessedElement, ProcessedNode};
        let area = XZBBox::rect_from_min_max(0, 0, 63, 63).unwrap();
        let tree = |id, x, z| {
            let tags = [("natural".to_string(), "tree".to_string())];
            let tags = std::collections::HashMap::from(tags).into();
            ProcessedElement::Node(ProcessedNode { id, tags, x, z })
        };
        let trees = [
            tree(1, 20, 20),
            tree(2, 26, 20),
            tree(3, 20, 26),
            tree(4, 50, 50),
        ];
        let trunks = Arc::new(crate::trees::mapped::MappedTrunks::collect(&trees, 0.8));
        let gap = |canopy_m: u8, x: i32, z: i32| {
            let canopy = crate::canopy::CanopyData::from_grid(vec![canopy_m; 64 * 64], 64, 64);
            let ground = crate::ground::Ground::new_flat_canopy_test(canopy, 64, 64);
            ground.set_nature(NatureMap::of_town(43.29, 5.38, &area));
            let geo = LLBBox::new(43.29, 5.38, 43.291, 5.381).unwrap();
            let mut e = WorldEditor::new(std::env::temp_dir(), &area, geo);
            e.set_ground(Arc::new(ground));
            e.set_mapped_trunks(Arc::clone(&trunks));
            crowded(&e, x, z)
        };
        assert_eq!(gap(0, 20, 20), Some(6));
        assert_eq!(gap(0, 26, 20), Some(6));
        assert_eq!(gap(12, 20, 20), None, "under a roof of leaves");
        assert_eq!(gap(0, 50, 50), None, "alone");
    }

    // The canopy map shows leaves over a street of two carriageways: its median carries them,
    // unless tram rails lie there, and none stands on the lanes or beside them.
    #[test]
    fn a_green_median_carries_the_trees_the_map_shows_but_no_tram_tracks() {
        let area = XZBBox::rect_from_min_max(0, 0, 63, 63).unwrap();
        let canopy = crate::canopy::CanopyData::from_grid(vec![12; 64 * 64], 64, 64);
        let ground = crate::ground::Ground::new_flat_canopy_test(canopy, 64, 64);
        ground.set_nature(NatureMap::of_town(44.43, 26.1, &area));
        let ground = Arc::new(ground);
        let median = |z: i32| (30..=32).contains(&z);
        let lanes_at = |z: i32| (18..=44).contains(&z) && !median(z);
        let mut lanes = CoordinateBitmap::new(&area);
        for x in 0..64 {
            for z in (0..64).filter(|&z| lanes_at(z)) {
                lanes.set(x, z);
            }
        }
        let lanes = Arc::new(lanes);
        let trunks = |tram: bool| {
            let geo = LLBBox::new(44.43, 26.1, 44.431, 26.101).unwrap();
            let mut e = WorldEditor::new(std::env::temp_dir(), &area, geo);
            e.set_ground(Arc::clone(&ground));
            e.set_carriageway(Arc::clone(&lanes));
            for x in 0..64 {
                for z in 0..64 {
                    let top = if lanes_at(z) {
                        GRAY_CONCRETE
                    } else {
                        GRASS_BLOCK
                    };
                    e.set_block_absolute(top, x, 0, z, None, None);
                }
                if tram {
                    e.set_block_absolute(RAIL_EAST_WEST, x, 1, 31, None, None);
                }
            }
            let footprints = BuildingFootprintBitmap::new(&area);
            let bridges = BridgeSurfaceMap::empty();
            fill_canopy(&mut e, &footprints, &bridges, (0, 63, 0, 63));
            let wood = |x: i32, z: i32| e.check_for_block_absolute(x, 2, z, Some(WOOD), None);
            let on = |hit: &dyn Fn(i32) -> bool| {
                (0..64)
                    .flat_map(|x| (0..64).map(move |z| (x, z)))
                    .filter(|&(x, z)| hit(z) && wood(x, z))
                    .count()
            };
            (on(&median), on(&lanes_at))
        };
        let (median_trees, on_lanes) = trunks(false);
        assert!(median_trees >= 4, "{median_trees}");
        assert_eq!(on_lanes, 0);
        assert_eq!(trunks(true), (0, 0), "beside the tram");
    }
}
