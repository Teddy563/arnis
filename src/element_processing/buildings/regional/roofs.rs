//! Roofs: shape, covering, eaves, chimneys, parapets and what stands on them (`roof.*`).

use super::*;
use crate::element_processing::connected_blocks::{place_connected, whole_block};
use crate::element_processing::rooftops::{bottom_slab, place, place_bulkhead, place_props};

/// Footprint in square metres past which the engine's own rules roof a building.
const MAX_PITCHED_M2: f64 = 1200.0;
/// The same of a building from before 1945 in Europe.
const MAX_OLD_M2: f64 = 3000.0;
/// Highest walls in metres of a town block.
const FABRIC_M: f64 = 24.0;
/// Largest house under cones, a cone to a room.
const MAX_CONES_M2: f64 = 300.0;
/// Wall height in metres past which a roof is flat but for the engine's own rules.
const MAX_PITCHED_M: f64 = 28.0;
/// The same of a building from before 1945: a taller one of no known year is a later tower that
/// drew an old age.
const MAX_OLD_M: f64 = 36.0;
/// Wall height in metres past which a roof is pitched only on an old building or by a rule meant
/// for tall ones: five storeys, and three where tile is for houses and temples.
const PITCHED_FLATS_M: f64 = 18.0;
const PITCHED_FLATS_ASIA_M: f64 = 11.0;
/// Narrow side in metres past which a building is a block, a hall or a shop, not a house.
const WIDE_M: f64 = 16.0;
/// The same of shops, offices and public buildings.
const DEEP_M: f64 = 12.0;
/// Narrowest free-standing house, in metres, with a mansard.
const MANSARD_M: f64 = 12.0;
/// Length in metres past which a building is no house.
const LONG_M: f64 = 30.0;
/// Ground area in square metres from which a building of four storeys is a slab, not a house.
const MIN_SLAB_M2: f64 = 250.0;
/// Length in metres past which flats of a modern quarter are flat.
const LONG_FLATS_M: f64 = 60.0;
/// Rise in metres every wide pitched roof may have; higher walls carry a third of their height.
const WIDE_RISE_M: f64 = 4.0;
/// Usual storeys of a quarter from which its rules speak of blocks of any height.
const BLOCK_STOREYS: i32 = 4;
const STOREY_M: f64 = 4.0;
/// Fewest storeys in a kit's rule that is about tall buildings alone.
const TALL_RULE_STOREYS: i32 = 5;
/// Wall height in metres from which the flats of a post-war estate, panel blocks of five storeys
/// or more, are flat whatever roof the kit draws.
const PANEL_M: f64 = 15.0;
/// Largest house with a pitched roof where two roofs in five or more are flat, in Europe with its
/// palaces round a court and elsewhere.
const PALACE_M2: f64 = 450.0;
const COTTAGE_M2: f64 = 150.0;
/// Clay tile, from orange to brown.
const CLAY: [Block; 13] = [
    TERRACOTTA,
    BRICK,
    MUD_BRICKS,
    RED_TERRACOTTA,
    MANGROVE_PLANKS,
    BROWN_TERRACOTTA,
    GRANITE,
    ORANGE_TERRACOTTA,
    SMOOTH_RED_SANDSTONE,
    CINNABAR_BRICKS,
    RESIN_BRICKS,
    ACACIA_PLANKS,
    WAXED_CUT_COPPER,
];
/// Widest front, in metres, of a house that turns its gable to the street.
const NARROW_FRONT_M: f64 = 12.0;

/// The narrow side of a building in metres; wings count as laid end to end.
pub(in super::super) fn width_m(element: &ProcessedWay, scale: f64) -> f64 {
    width_blocks(&[&element.nodes]) / scale
}

/// Where tile is for houses and temples, and blocks are flat.
fn tile_is_for_houses(materials: MaterialRegion) -> bool {
    matches!(
        materials,
        MaterialRegion::Japan
            | MaterialRegion::Korea
            | MaterialRegion::EastAsia
            | MaterialRegion::SoutheastAsia
            | MaterialRegion::SouthAsia
    )
}

/// Whether the rule that gives the roof means buildings this large: halls, or blocks by their use
/// or their estate, in a quarter of blocks or, for a narrow one, about as low as itself.
fn speaks_of_blocks(look: &Regional, ctx: &RoofContext, height_m: f64, block: bool) -> bool {
    let (places, _, uses) = look.rule_scope(Field::RoofShape);
    let names = |mask: u8, bit: u8| mask != u8::MAX && mask >> bit & 1 == 1;
    let use_named = uses & 1 << Use::House as u8 == 0;
    if look.usage == Use::Hall && (use_named || names(places, Place::Industrial as u8)) {
        return true;
    }
    // An inner city's rule holds for its lower blocks; the high ones of today are flat.
    let town = height_m <= PITCHED_FLATS_M
        && ctx.materials.building_region() == BuildingRegion::Europe
        && names(places, Place::InnerCity as u8);
    let place_named = uses == u8::MAX
        && !tile_is_for_houses(ctx.materials)
        && (town || names(places, Place::Estate as u8) || names(places, Place::Business as u8));
    let usual = usual_storeys(look).map_or(0, |n| n as i32);
    let low = !block && (height_m / STOREY_M) as i32 <= usual + 1;
    (use_named || place_named) && (usual >= BLOCK_STOREYS || low)
}

/// Whether a building is out of scale with the houses its rules are about: a slab of four storeys
/// or more where the usual building has two at most. An old one the map dates is what it seems.
fn outsized(look: &Regional, height_m: f64, area_m2: f64, dated: bool) -> bool {
    !(dated && matches!(look.age, Age::Pre1900 | Age::To1945))
        && !matches!(look.place, Place::OldTown | Place::Village)
        && area_m2 >= MIN_SLAB_M2
        && (height_m / STOREY_M).round() >= f64::from(BLOCK_STOREYS)
        && usual_storeys(look).is_some_and(|usual| usual <= 2.0)
}

/// Whether a block of flats is flat whatever roof it drew: a slab of four storeys where the usual
/// roof is flat, and one longer than `LONG_FLATS_M` also where the rules are about houses.
fn flat_flats(look: &Regional, height_m: f64, area_m2: f64, width_m: f64) -> bool {
    let (flat, all) = flat_share(look);
    let mostly_flat = 2 * flat > all;
    let storeys = (height_m / STOREY_M).round() as i32;
    let slab = storeys >= BLOCK_STOREYS && area_m2 >= MIN_SLAB_M2 && mostly_flat;
    let long = storeys >= 3
        && area_m2 > LONG_FLATS_M * width_m
        && (mostly_flat || usual_storeys(look).is_some_and(|usual| usual <= 2.0));
    look.usage == Use::Flats && (slab || long)
}

/// Weight of the flat roofs in the kit's list, and of all.
fn flat_share(look: &Regional) -> (u32, u32) {
    let shapes = look.words(Field::RoofShape);
    let sum = |flat: bool| {
        let of = shapes.iter().filter(|s| !flat || s.0 == "flat");
        of.map(|s| u32::from(s.1)).sum()
    };
    (sum(true), sum(false))
}

fn usual_storeys(look: &Regional) -> Option<f64> {
    fabric::at_share(&look.counts(Field::SizeStoreys), 0.5)
}

/// Whether a house's pitch would make a hill of the roof: a wide or tall building of no old age.
fn large(look: &Regional, element: &ProcessedWay, walls: i32, scale: f64) -> bool {
    (width_m(element, scale) > WIDE_M
        || f64::from(walls) > STOREY_M * f64::from(BLOCK_STOREYS) * scale)
        && !matches!(look.age, Age::Pre1900 | Age::To1945)
}

/// Most blocks a roof rises over a large building of no old age, by the kit.
pub(in super::super) fn most_rise(
    look: Option<Regional>,
    category: BuildingCategory,
    element: &ProcessedWay,
    walls: i32,
    scale: f64,
) -> Option<i32> {
    look.filter(|look| ordinary(category) && large(look, element, walls, scale))?;
    let least = (WIDE_RISE_M * scale).round() as i32;
    Some((walls / 3).max(least))
}

/// The kit's roof for a building whose roof nobody mapped, and whether the roof pass runs.
pub(in super::super) fn shape(
    look: Option<Regional>,
    category: BuildingCategory,
    height: i32,
    footprint: usize,
    width_m: f64,
    ctx: &RoofContext,
) -> Option<(RoofType, bool)> {
    let look = look.filter(|_| ordinary(category))?;
    let europe = ctx.materials.building_region() == BuildingRegion::Europe;
    let low = f64::from(height) / ctx.scale <= PITCHED_FLATS_M;
    let saxon = saxon(&look)
        && !ctx.dated
        && match look.place {
            Place::InnerCity => low || look.usage == Use::House,
            // Wall to wall with its neighbours, or round a court, it is no slab of an estate, only
            // a large old house.
            Place::Estate | Place::Suburb => {
                low && (ctx.attached || look.usage != Use::Flats || width_m > WIDE_M)
            }
            _ => false,
        };
    let old_town = europe && (look.place == Place::OldTown || saxon);
    let mut word = look.word(Field::RoofShape)?;
    let new_shape = word == "flat" || saxon && word == "mansard";
    let (flat, all) = flat_share(&look);
    // The old halls, schools and offices of a pitched town are as pitched as its houses.
    let public = europe
        && matches!(look.age, Age::Pre1900 | Age::To1945)
        && matches!(look.usage, Use::Civic | Use::Office)
        && 2 * flat < all;
    if new_shape && (old_town && (saxon || 4 * flat < all) || public) {
        let shapes = look.words(Field::RoofShape).iter();
        let sloped = shapes.filter(|s| s.0 != "flat" && s.0 != "mansard");
        word = sloped.max_by_key(|s| s.1).map_or("gabled", |s| s.0);
    }
    let panel = (look.place, look.usage, look.age) == (Place::Estate, Use::Flats, Age::To1990)
        && f64::from(height) / ctx.scale >= PANEL_M
        && !(saxon && width_m > WIDE_M);
    // In a town of terraces the pitched roofs are the small ones.
    let palace = {
        let least = if europe { PALACE_M2 } else { COTTAGE_M2 };
        let of_towers = look
            .rule_storeys(Field::RoofShape)
            .is_some_and(|storeys| storeys.0 >= TALL_RULE_STOREYS);
        5 * flat >= 2 * all
            && !of_towers
            && footprint as f64 / (ctx.scale * ctx.scale) > least
            && !matches!(look.place, Place::Village | Place::Industrial)
            && !matches!(look.usage, Use::Farm | Use::Hall)
    };
    let shape = match word {
        _ if panel || palace && !saxon => return Some((RoofType::Flat, false)),
        "flat" => return Some((RoofType::Flat, false)),
        "gabled" => RoofType::Gabled,
        // The hip-and-gable of temples and hanoks; `dress` sweeps its eaves.
        "curved_east_asian" => RoofType::DutchGabled,
        "hipped" => RoofType::Hipped,
        "half_hipped" => RoofType::HalfHipped,
        "pyramidal" => RoofType::Pyramidal,
        // Two eaves over each other on a cottage make a pagoda.
        "mansard" if look.usage == Use::House && !ctx.attached && width_m < MANSARD_M => {
            RoofType::HalfHipped
        }
        "mansard" => RoofType::Mansard,
        "gambrel" => RoofType::Gambrel,
        "dutch_gabled" => RoofType::DutchGabled,
        "skillion" => RoofType::Skillion,
        "round" => RoofType::Round,
        "dome" => RoofType::Dome,
        // A block of rooms this large is no cluster of huts.
        "conical" if footprint as f64 > MAX_CONES_M2 * ctx.scale * ctx.scale => {
            return Some((RoofType::Flat, false));
        }
        "conical" => RoofType::Cone,
        _ => return None,
    };
    // The year drawn for a house of an old town says little; only a mapped one makes it new.
    let aged = matches!(look.age, Age::Pre1900 | Age::To1945) || old_town && !ctx.dated;
    let height_m = f64::from(height) / ctx.scale;
    let area_m2 = footprint as f64 / (ctx.scale * ctx.scale);
    let outsized = !saxon && outsized(&look, height_m, area_m2, ctx.dated);
    let aged = aged && !outsized;
    let old = aged && europe;
    // A rule that speaks of tall buildings only means its roof for them.
    let tall_rule = look
        .rule_storeys(Field::RoofShape)
        .filter(|storeys| storeys.0 >= TALL_RULE_STOREYS)
        .map(|storeys| f64::from(storeys.1 * 4));
    // Of a block in the fabric of a pitched inner city that nobody dated, the kit draws the year:
    // the roof it drew for that year stands, or whole quarters go flat.
    let fabric = europe
        && look.place == Place::InnerCity
        && !ctx.dated
        && height_m <= FABRIC_M
        && 2 * flat < all;
    let meant = old || fabric || tall_rule.is_some();
    let deepest = match look.usage {
        Use::Shop | Use::Office | Use::Civic => DEEP_M,
        _ => WIDE_M,
    };
    // The kit's base list is about houses, and no house outside Europe is this long.
    let long = !europe
        && look.rule_scope(Field::RoofShape) == (u8::MAX, u8::MAX, u8::MAX)
        && area_m2 > LONG_M * width_m;
    // Barns, inns and the mansions of an old town are wide and tiled.
    let block = (width_m > deepest || long || outsized)
        && look.usage != Use::Farm
        && look.place != Place::Village
        && !(aged && old_town);
    let most = if tile_is_for_houses(ctx.materials) {
        PITCHED_FLATS_ASIA_M
    } else {
        PITCHED_FLATS_M
    };
    let tower = category == BuildingCategory::TallBuilding;
    let flat_flats = !aged && flat_flats(&look, height_m, area_m2, width_m);
    if !meant
        && (tower
            || flat_flats
            || ((block || height_m > most) && !speaks_of_blocks(&look, ctx, height_m, block)))
    {
        return Some((RoofType::Flat, false));
    }
    let highest = if old { MAX_OLD_M } else { MAX_PITCHED_M }.max(tall_rule.unwrap_or(0.0));
    let widest = if old || fabric {
        MAX_OLD_M2
    } else {
        MAX_PITCHED_M2
    };
    if (area_m2 > widest && !(old && old_town)) || height_m > highest {
        return None;
    }
    // A hip against a party wall leaves a valley into the neighbour.
    let joined = matches!(
        shape,
        RoofType::Hipped | RoofType::Pyramidal | RoofType::HalfHipped | RoofType::DutchGabled
    );
    Some((
        if ctx.attached && joined {
            RoofType::Gabled
        } else {
            shape
        },
        true,
    ))
}

/// Widest hut in blocks under one cone; a larger house has a cone to each room.
const ONE_CONE: i32 = 9;
/// Radius in blocks of the cone over a room.
const CONE_RADIUS: i32 = 3;

/// A flock of small cones, one to a room, on the lid of a house too large for one: a trullo, or
/// the huts of a compound mapped as one outline. False where one cone does.
pub(in super::super) fn cones(
    editor: &mut WorldEditor,
    cells: &[(i32, i32)],
    config: &RoofConfig,
) -> bool {
    if config.width().max(config.length()) <= ONE_CONE {
        return false;
    }
    let dist = roof_edge_distances(cells);
    let clear = |&(x, z): &(i32, i32)| dist.get(x, z).min(CONE_RADIUS);
    let mut spots: Vec<(i32, i32)> = cells.iter().copied().filter(|c| clear(c) > 0).collect();
    spots.sort_by_key(|c| (-clear(c), c.0 + c.1, c.0));
    let mut tops: Vec<((i32, i32), i32)> = Vec::new();
    for c in spots {
        let apart = |t: &((i32, i32), i32)| {
            let (dx, dz) = (c.0 - t.0 .0, c.1 - t.0 .1);
            let r = clear(&c) + t.1 + 1;
            dx * dx + dz * dz >= r * r
        };
        if tops.iter().all(apart) {
            tops.push((c, clear(&c)));
        }
    }
    let surface: FnvHashMap<(i32, i32), i32> = cells
        .iter()
        .map(|&(x, z)| {
            let rise = |&((tx, tz), r): &((i32, i32), i32)| {
                let away = f64::from((x - tx).pow(2) + (z - tz).pow(2)).sqrt();
                ((f64::from(r) + 0.5 - away) * 1.4).ceil() as i32
            };
            let top = tops.iter().map(rise).max().unwrap_or(0).max(0);
            ((x, z), config.base_height + top)
        })
        .collect();
    fill_roof_shell(editor, cells, &surface, config, &[]);
    true
}

/// Largest market stall in square metres.
const STALL_M2: f64 = 70.0;

/// Whether an unnamed box stands on the paving of a town square: a market stall or a terrace tent.
pub(in super::super) fn is_stall(
    look: Option<&Regional>,
    element: &ProcessedWay,
    cells: &[(i32, i32)],
    paved: impl Fn(i32, i32) -> bool,
    scale: f64,
) -> bool {
    let plain = element
        .tags
        .get("building")
        .is_some_and(|b| matches!(b.as_str(), "yes" | "kiosk" | "stall" | "tent" | "retail"));
    let more = [
        "building:part",
        "building:levels",
        "historic",
        "man_made",
        "roof:shape",
    ];
    // Out of the centre a garage stands on paving too, but not with paving all round.
    let centre = look.is_some_and(|l| matches!(l.place, Place::OldTown | Place::InnerCity));
    let mostly = |on: &dyn Fn(i32, i32) -> bool| {
        cells.iter().filter(|c| on(c.0, c.1)).count() * 10 >= cells.len() * 9
    };
    let free = |x: i32, z: i32| ROOF_SIDES.iter().all(|s| paved(x + 4 * s.0, z + 4 * s.1));
    look.is_some()
        && plain
        && !more.iter().any(|k| element.tags.contains_key(*k))
        && (cells.len() as f64) < STALL_M2 * scale * scale
        && mostly(&paved)
        && (centre || mostly(&free))
}

/// A canopy on posts over `floor_y`.
pub(in super::super) fn stall(
    editor: &mut WorldEditor,
    element: &ProcessedWay,
    cells: &[(i32, i32)],
    floor_y: i32,
) {
    let top = floor_y + 3;
    for node in &element.nodes {
        for y in floor_y + 1..top {
            place(editor, SPRUCE_FENCE, node.x, y, node.z);
        }
    }
    // The outline too, so the canopy rests on its posts.
    let outline = (element.nodes.windows(2))
        .flat_map(|n| bresenham_line(n[0].x, 0, n[0].z, n[1].x, 0, n[1].z))
        .map(|(x, _, z)| (x, z));
    for (x, z) in outline.chain(cells.iter().copied()) {
        place_props(editor, bottom_slab(WHITE_CONCRETE_SLAB), x, top, z);
    }
}

/// The pitched roof of a tall building, whose category is flat by itself: an old one's, or one
/// the kit means for towers.
pub(in super::super) fn on_a_tower(
    ctx: &RoofContext,
    element: &ProcessedWay,
    category: BuildingCategory,
    height: i32,
    footprint: usize,
) -> Option<(RoofType, bool)> {
    (category == BuildingCategory::TallBuilding
        && !ctx.enclosed
        && !element.tags.contains_key("building:part"))
    .then(|| {
        let width_m = width_m(element, ctx.scale);
        shape(ctx.regional, category, height, footprint, width_m, ctx)
    })?
    .filter(|choice| choice.0 != RoofType::Flat)
}

/// Whether the towers of town walls and castles stand under pointed tile roofs.
pub(in super::super) fn caps_wall_towers(ctx: &RoofContext) -> bool {
    ctx.regional.is_some_and(|l| saxon(&l))
        || ctx.regional.is_some()
            && matches!(
                ctx.materials,
                MaterialRegion::Central | MaterialRegion::CentralEast | MaterialRegion::BrickNorth
            )
}

/// Categories roofed in the kit's blocks: a church keeps its shape, not its covering.
fn covered(look: &Regional, category: BuildingCategory) -> bool {
    ordinary(category) || (category == BuildingCategory::Religious && look.clads_worship)
}

/// The coverings of a pitched roof, mapped ones aside.
pub(in super::super) fn pool(
    look: Option<Regional>,
    category: BuildingCategory,
    area_m2: f64,
) -> Option<Vec<(Block, u8)>> {
    let look = look.filter(|l| covered(l, category))?;
    let own = look.pool(Field::RoofBlock)?;
    let old = matches!(look.place, Place::Village | Place::OldTown)
        .then(|| Regional::new(look.style, look.place, Age::Pre1900, Use::House, 0))
        .and_then(|old| old.pool(Field::RoofBlock));
    let mut pool = tiles(own, old);
    for (block, _) in &mut pool {
        *block = cut_for_slopes(*block);
    }
    let works = look.usage == Use::Hall || look.place == Place::Industrial;
    if area_m2 > MAX_LOUD_M2 && !works && pool.iter().any(|p| p.1 > 0 && !loud(p.0)) {
        pool.retain(|p| !loud(p.0));
    }
    Some(pool)
}

/// Largest roof in square metres in a strong colour, halls and works aside.
const MAX_LOUD_M2: f64 = 200.0;

/// Colours that stand out over a whole quarter.
fn loud(block: Block) -> bool {
    matches!(
        block,
        LIGHT_BLUE_CONCRETE
            | BLUE_CONCRETE
            | CYAN_CONCRETE
            | WARPED_PLANKS
            | YELLOW_CONCRETE
            | YELLOW_TERRACOTTA
            | ORANGE_CONCRETE
            | SMOOTH_RED_SANDSTONE
            | ACACIA_PLANKS
            | LIME_CONCRETE
    )
}

/// The nearest muted block that also comes as stairs and slabs: terracotta has neither, and the
/// stairs nearest to red terracotta, of cinnabar, glare over a whole roof.
pub(in super::super) fn cut_for_slopes(block: Block) -> Block {
    match block {
        TERRACOTTA | RED_TERRACOTTA | CINNABAR_BRICKS => BRICK,
        BROWN_TERRACOTTA => MUD_BRICKS,
        ORANGE_TERRACOTTA => SMOOTH_RED_SANDSTONE,
        // Sheet metal is a weathered mid grey; these two come out near white, like snow.
        POLISHED_DIORITE | crate::block_definitions::CLAY => POLISHED_ANDESITE,
        block => block,
    }
}

/// Share of a quarter's roofs in its own shade of whatever material each is covered in.
const QUARTER_SHARE: f64 = 0.5;

/// The covering of one roof from a kit's pool. Its material always follows the pool's weights;
/// only the shade within that material may be the one the quarter shares.
pub(in super::super) fn covering(
    pool: &[(Block, u8)],
    quarter: &mut impl RngExt,
    own: &mut impl RngExt,
) -> Block {
    let block = pool[weighted_index(pool.iter().map(|p| u32::from(p.1)), own)].0;
    if !own.random_bool(QUARTER_SHARE) {
        return block;
    }
    // A shade that is rare in the kit would be everywhere in the one quarter that drew it.
    let all: u32 = pool.iter().map(|p| u32::from(p.1)).sum();
    let shared = |&(b, w): &(Block, u8)| {
        let common = material(b) == material(block) && 10 * u32::from(w) >= all;
        if common {
            u32::from(w)
        } else {
            0
        }
    };
    if pool.iter().all(|p| shared(p) == 0) {
        return block;
    }
    pool[weighted_index(pool.iter().map(shared), quarter)].0
}

/// Clay, dark slate, grey sheet or stone, or a material of its own, for roofs that may share a shade.
pub(in super::super) fn material(block: Block) -> u16 {
    match block {
        b if CLAY.contains(&b) => 0,
        DEEPSLATE_TILES
        | COBBLED_DEEPSLATE
        | POLISHED_DEEPSLATE
        | DEEPSLATE_BRICKS
        | POLISHED_BLACKSTONE_BRICKS
        | BLACKSTONE => 1,
        POLISHED_ANDESITE
        | ANDESITE
        | LIGHT_GRAY_CONCRETE
        | LIGHT_GRAY_CONCRETE_POWDER
        | POLISHED_DIORITE
        | STONE
        | STONE_BRICKS
        | TUFF
        | POLISHED_TUFF => 2,
        b => 3 + b.id(),
    }
}

/// A pool without crimson or maroon tile. Where the `old` houses of a village are roofed in
/// clay its new ones are too, but for a rare grey roof.
fn tiles(own: &[(Block, u8)], old: Option<&[(Block, u8)]>) -> Vec<(Block, u8)> {
    let clay = |pool: &[(Block, u8)]| -> Vec<(Block, u8)> {
        let mut pool = pool.to_vec();
        pool.retain(|(b, _)| CLAY.contains(b));
        pool
    };
    let sum = |pool: &[(Block, u8)]| pool.iter().map(|p| u32::from(p.1)).sum::<u32>();
    if let Some(old) = old.filter(|old| 5 * sum(&clay(old)) >= 3 * sum(old)) {
        let mut village = clay(old);
        village.push((POLISHED_ANDESITE, (sum(&village) / 25) as u8));
        return village;
    }
    let tiled = !clay(own).is_empty();
    own.iter()
        .map(|&(b, w)| match b {
            RED_NETHER_BRICKS if tiled => (RED_TERRACOTTA, w),
            // Meant as dark brown tile, but it reads as maroon.
            NETHER_BRICK => (DARK_OAK_PLANKS, w),
            b => (b, w),
        })
        .collect()
}

/// The covering of a flat roof.
pub(in super::super) fn flat_cover(look: Option<Regional>) -> Option<RoofMembrane> {
    look?
        .block(Field::RoofFlatBlock)
        .map(|b| match b {
            POLISHED_DIORITE => SMOOTH_STONE,
            b => b,
        })
        .map(RoofMembrane::uniform)
}

/// Whether the roof is laid one up on two.
pub(in super::super) fn low_pitch(
    look: Option<Regional>,
    category: BuildingCategory,
    element: &ProcessedWay,
    walls: i32,
    scale: f64,
) -> Option<bool> {
    let look = look.filter(|_| ordinary(category))?;
    if large(&look, element, walls, scale) {
        return Some(true);
    }
    look.word(Field::RoofPitch).map(|p| p == "low")
}

/// Slabs for the coping of a flat roof, by the block they are cut from.
const COPINGS: [(Block, Block); 10] = [
    (DIORITE, POLISHED_DIORITE_SLAB),
    (SMOOTH_STONE, SMOOTH_STONE_SLAB),
    (ANDESITE, ANDESITE_SLAB),
    (STONE_BRICKS, STONE_BRICK_SLAB),
    (COBBLED_DEEPSLATE, COBBLED_DEEPSLATE_SLAB),
    (SMOOTH_SANDSTONE, SMOOTH_SANDSTONE_SLAB),
    (MUD_BRICKS, MUD_BRICK_SLAB),
    (GRANITE, POLISHED_GRANITE_SLAB),
    (BRICK, BRICK_SLAB),
    (DARK_PRISMARINE, DARK_PRISMARINE_SLAB),
];

/// The colour of a flat roof's covering in Oklab.
fn cover_colour(cover: Block) -> Option<(f32, f32, f32)> {
    let like = match cover {
        STRIPPED_POPLAR_LOG | GRAVEL => SMOOTH_STONE,
        PACKED_MUD | COARSE_DIRT => MUD_BRICKS,
        MANGROVE_PLANKS => RED_TERRACOTTA,
        GRAY_WOOL | SMOOTH_BASALT | GRAY_CONCRETE_POWDER => COBBLED_DEEPSLATE,
        CALCITE | WHITE_WOOL | POLISHED_DIORITE | WHITE_CONCRETE => DIORITE,
        cover => cover,
    };
    super::walls::colour(like)
}

/// The coping of a flat roof covered in `cover`: in the tone of the roof itself, as one that
/// stands out draws a line round every roof seen from above, like the rim of a tray.
pub(in super::super) fn coping(look: Option<&Regional>, slab: Block, cover: Block) -> Block {
    if look.is_none() {
        return slab;
    }
    let Some(roof) = cover_colour(cover) else {
        return ANDESITE_SLAB;
    };
    let far = |stone: Block| {
        let tone = super::walls::colour(stone);
        tone.map_or(f32::MAX, |t| crate::colors::oklab_distance_lab(t, roof))
    };
    let near = COPINGS.iter().min_by(|a, b| far(a.0).total_cmp(&far(b.0)));
    near.map_or(slab, |c| c.1)
}

/// Whether the bare top of a `wall` would show as a line round a flat roof covered in `cover`.
pub(in super::super) fn outshines(look: Option<&Regional>, wall: Block, cover: Block) -> bool {
    look.is_some()
        && !is_glass_wall(wall)
        && match (super::walls::colour(wall), cover_colour(cover)) {
            (Some(wall), Some(roof)) => crate::colors::oklab_distance_lab(wall, roof) > 0.006,
            _ => true,
        }
}

/// Whether a flat roof ends in a parapet.
pub(in super::super) fn parapet(
    look: Option<Regional>,
    category: BuildingCategory,
    roof: RoofType,
) -> Option<bool> {
    look.filter(|_| ordinary(category) && roof == RoofType::Flat)?
        .is(Field::RoofParapet)
}

/// Whether a house in a row turns its gable to the street.
pub(in super::super) fn gable_front(look: Option<Regional>, front_m: f64) -> Option<bool> {
    let word = look?.word(Field::RoofRidge)?;
    Some(word == "gable_to_street" && front_m > 0.0 && front_m <= NARROW_FRONT_M)
}

/// The look of a building whose roof shape nobody mapped; the parts of a modelled one are its
/// mapper's.
fn unmapped<'a>(config: &'a BuildingConfig, element: &ProcessedWay) -> Option<&'a Regional> {
    config.regional.as_ref().filter(|_| {
        ordinary(config.category)
            && config.condition == BuildingCondition::Normal
            && config.is_ground_level
            && !["roof:shape", "building:part"]
                .iter()
                .any(|k| element.tags.contains_key(*k))
    })
}

/// The first two letters of the style's name: its country.
fn country(look: &Regional) -> &'static str {
    crate::regional_style::style_name(look.style)
        .get(..2)
        .unwrap_or("")
}

fn has_slope(roof: RoofType) -> bool {
    matches!(
        roof,
        RoofType::Gabled | RoofType::Hipped | RoofType::HalfHipped | RoofType::DutchGabled
    )
}

/// Whether the kit raises the gable walls of this pitched roof over it, and in curves.
fn raised_gable(look: &Regional, roof: RoofType) -> Option<bool> {
    match look.word(Field::RoofParapetShape)? {
        _ if roof != RoofType::Gabled => None,
        "stepped_gable" => Some(false),
        "curved_gable" => Some(true),
        _ => None,
    }
}

/// Eaves, verges and rise of a pitched roof as the kit has them.
pub(in super::super) fn dress(
    config: &BuildingConfig,
    element: &ProcessedWay,
    roof: RoofType,
    cells: &[(i32, i32)],
    mapped_rise: Option<i32>,
    scale: f64,
    mut trim: RoofTrim,
) -> RoofTrim {
    // Every house of a Saxon town has its own steep roof from party wall to party wall, the ridge along
    // the plot. A mapped shape says nothing against it, a mapped height does.
    let own_rise = config
        .regional
        .filter(|l| {
            has_plot_roof(l)
                && has_slope(roof)
                && ordinary(config.category)
                && config.condition == BuildingCondition::Normal
                && config.is_ground_level
                && mapped_rise.is_none()
                && !["building:part", "height", "roof:height", "roof:angle"]
                    .iter()
                    .any(|k| element.tags.contains_key(*k))
        })
        .and_then(|_| plot_rise(cells, scale));
    if own_rise.is_some() {
        trim.party.clear();
        trim.attic = own_rise;
        trim.short_eave = true;
    }
    let slope_mapped = mapped_rise.is_some()
        || ["height", "roof:height", "roof:angle", "roof:levels"]
            .iter()
            .any(|k| element.tags.contains_key(*k));
    // Sheet metal needs little fall: one up on three where the kit has it low, else one on two.
    let sheet_rise = config
        .regional
        .filter(|l| {
            l.word(Field::RoofPitch) != Some("steep")
                && own_rise.is_none()
                && !slope_mapped
                && has_slope(roof)
                && roof != RoofType::Mansard
                && ordinary(config.category)
                && config
                    .roof_block
                    .is_some_and(|b| sheet(b) && slab_of(b).is_some())
        })
        .map(|l| {
            let half = eave_distances(cells, 1.0).into_values().max().unwrap_or(0);
            let run = if l.word(Field::RoofPitch) == Some("low") {
                3
            } else {
                2
            };
            (half / run).max(1)
        });
    if sheet_rise.is_some() {
        trim.low_pitch = true;
        trim.attic = sheet_rise;
    }
    let Some(look) = unmapped(config, element) else {
        return trim;
    };
    if roof != RoofType::Mansard {
        let walls = config.building_height;
        trim.most_rise = most_rise(Some(*look), config.category, element, walls, scale);
    }
    if !has_slope(roof) {
        return trim;
    }
    // Walls that stepped in did so for an eave.
    let least = i32::from(config.eave_outline.is_some());
    if let Some(eaves) = look.between(Field::RoofEaves).map(|e| e.max(least)) {
        trim.no_eave = eaves == 0;
        trim.no_verge = eaves == 0;
        trim.short_eave = eaves < 2;
        trim.soffit &= eaves > 1;
    }
    trim.no_verge |= raised_gable(look, roof).is_some();
    if look.word(Field::RoofShape) == Some("curved_east_asian") && !trim.turned {
        trim.flare = true;
        trim.no_eave = false;
        trim.short_eave = false;
        trim.slab_eave = false;
    }
    if own_rise.is_some() || sheet_rise.is_some() {
        return trim;
    }
    if let Some(most) = trim.most_rise {
        // An even slope to the ridge; cut off at the cap it would be a hill with a flat top.
        let half = eave_distances(cells, 1.0).into_values().max().unwrap_or(0);
        let free = mapped_rise.is_none()
            && !["roof:height", "roof:angle", "roof:levels"]
                .iter()
                .any(|k| element.tags.contains_key(*k));
        if free && half / (1 + i32::from(trim.low_pitch)) > most {
            trim.attic = Some(most);
        }
    } else if !slope_mapped && !trim.turned && trim.attic.is_none() {
        trim.attic = look
            .word(Field::RoofPitch)
            .and_then(|pitch| rise_for(pitch, cells, config.building_height, scale));
    }
    trim
}

/// Whether a house has the steep Saxon roof, its ridge along the longer side whatever the street.
pub(in super::super) fn has_plot_roof(look: &Regional) -> bool {
    let modern = matches!(
        look.place,
        Place::Estate | Place::Business | Place::Industrial | Place::Informal
    );
    old_saxon(look) || saxon(look) && !modern
}

/// The blocks the kits lay for sheet metal.
fn sheet(block: Block) -> bool {
    matches!(
        block,
        POLISHED_ANDESITE | POLISHED_DIORITE | crate::block_definitions::CLAY | BROWN_CONCRETE
    )
}

/// Rows of wall under a dome that stands on a building.
const DRUM: i32 = 3;

/// Where a dome springs that is mapped as a bare roof part and says nothing of its height: a drum
/// over the building it stands on, which is there by now. Taken for a canopy it would lie low.
pub(in super::super) fn dome_seat(
    editor: &WorldEditor,
    tags: &HashMap<String, String>,
    cells: &[(i32, i32)],
) -> Option<i32> {
    let says = |k: &str| tags.contains_key(k);
    let dome = matches!(
        tags.get("roof:shape").map(String::as_str),
        Some("dome" | "onion")
    );
    let height = [
        "height",
        "min_height",
        "building:min_level",
        "building:levels",
        "layer",
    ];
    if !dome || height.into_iter().any(says) {
        return None;
    }
    let top = |&(x, z): &(i32, i32)| {
        let ground = editor.get_ground_level(x, z);
        (ground + 4..ground + 100).rev().find(|&y| {
            editor
                .get_block_absolute(x, y, z)
                .is_some_and(|b| b != AIR && !b.name().ends_with("_leaves"))
        })
    };
    let tops: Option<Vec<i32>> = cells.iter().map(top).collect();
    Some(tops?.into_iter().max()? + DRUM)
}

/// The ring of wall under a dome, from `top` down to the roof.
pub(in super::super) fn drum(editor: &mut WorldEditor, nodes: &[ProcessedNode], top: i32) {
    for (x, z) in super::super::building_inset::ring_cells(nodes) {
        let least = editor.get_ground_level(x, z);
        for y in (least + 1..=top).rev() {
            if editor.get_block_absolute(x, y, z).is_some_and(|b| b != AIR) {
                break;
            }
            editor.set_block_absolute(SMOOTH_SANDSTONE, x, y, z, None, None);
        }
    }
}

/// Height of a street arcade's eaves over the pavement.
const ARCADE_EAVE: i32 = 6;
/// How far an arcade reaches from the middle of its street where no house stops it.
const ARCADE_HALF: i32 = 3;

/// The glass vault over a covered shopping street, on white ribs.
pub(crate) fn arcade(editor: &mut WorldEditor, way: &ProcessedWay, houses: &CoordinateBitmap) {
    let tag = |k: &str| way.tags.get(k).map(String::as_str);
    let shops = tag("name").is_some() || tag("abutters") == Some("retail");
    if tag("highway") != Some("pedestrian")
        || !matches!(tag("covered"), Some("yes" | "arcade"))
        || !shops
        || ["tunnel", "level", "indoor", "area", "bridge"]
            .into_iter()
            .any(|k| tag(k).is_some())
        || tag("layer").is_some_and(|l| l.starts_with('-'))
    {
        return;
    }
    let empty = |b: Option<Block>| b.is_none_or(|b| b == AIR);
    // The same roof mapped as a building of its own is a flat sheet of slabs by now.
    let sheet = |editor: &WorldEditor, (x, z): (i32, i32), ground: i32| {
        let at = |y: i32| editor.get_block_absolute(x, y, z);
        (ground + 3..ground + 10)
            .find(|&y| at(y) == Some(STONE_BRICK_SLAB) && empty(at(y - 1)) && empty(at(y + 1)))
    };
    // Squared distance to the middle of the street, the height there, and whether a rib is due.
    let mut vault: FnvHashMap<(i32, i32), (i32, i32, bool)> = Default::default();
    for pair in way.nodes.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        let by_x = (b.x - a.x).abs() > (b.z - a.z).abs();
        for (x, _, z) in crate::bresenham::bresenham_line(a.x, 0, a.z, b.x, 0, b.z) {
            let ground = editor.get_ground_level(x, z);
            let rib = if by_x { x } else { z }.rem_euclid(4) == 0;
            for dx in -ARCADE_HALF..=ARCADE_HALF {
                for dz in -ARCADE_HALF..=ARCADE_HALF {
                    let new = (dx * dx + dz * dz, ground, rib);
                    let c = (x + dx, z + dz);
                    if new.0 <= ARCADE_HALF * ARCADE_HALF
                        && (!houses.contains(c.0, c.1) || sheet(editor, c, ground).is_some())
                    {
                        let old = vault.entry(c).or_insert(new);
                        *old = new.min(*old);
                    }
                }
            }
        }
    }
    for (&(x, z), &(far, ground, rib)) in &vault {
        let rise = [2, 2, 1, 0][f64::from(far).sqrt().round() as usize];
        let edge = ROOF_SIDES
            .iter()
            .any(|&(dx, dz)| !vault.contains_key(&(x + dx, z + dz)));
        if let Some(y) = sheet(editor, (x, z), ground) {
            replace(editor, BlockWithProperties::simple(AIR), x, y, z);
        }
        let y = ground + ARCADE_EAVE + rise;
        let block = if rib || edge { WHITE_CONCRETE } else { GLASS };
        editor.set_block_absolute(block, x, y, z, None, None);
        // The step down to the next ring of cells stays closed.
        if rib && rise > 0 && !edge {
            editor.set_block_absolute(block, x, y - 1, z, None, None);
        }
    }
}

/// Rise of a Saxon roof: 45 degrees, less over a block too deep for it.
fn plot_rise(cells: &[(i32, i32)], scale: f64) -> Option<i32> {
    let half = eave_distances(cells, 1.0).into_values().max()?;
    let most = (MAX_PLOT_RISE_M * scale).round() as i32;
    // Under three quarters the engine lays an even low slope; between, it would cut the top off.
    let rise = if half <= most {
        half
    } else {
        most.min(half * 7 / 10)
    };
    (half >= 2).then_some(rise)
}

/// Rise of a small roof at the kit's pitch, where the engine's cap by wall height would flatten
/// it: a cottage's roof is as tall as its walls or taller.
fn rise_for(pitch: &str, cells: &[(i32, i32)], walls: i32, scale: f64) -> Option<i32> {
    let (per_block, most) = match pitch {
        "mid" => (1.0, 8.0),
        "steep" => (1.5, 11.0),
        _ => return None,
    };
    let half = eave_distances(cells, 1.0).into_values().max()?;
    let rise = (f64::from(half) * per_block).round();
    (half >= 2 && rise <= most * scale && rise <= 1.0 + 1.6 * f64::from(walls))
        .then_some(rise as i32)
}

/// Whether a pitched roof carries dormers, by the kit's share.
pub(in super::super) fn dormers(
    config: &BuildingConfig,
    element: &ProcessedWay,
    roof: RoofType,
) -> Option<bool> {
    if has_slope(roof) && has_eyes(config) {
        return Some(false);
    }
    if element.tags.contains_key("roof:levels") {
        return None;
    }
    unmapped(config, element)
        .filter(|l| has_slope(roof) && !matches!(l.usage, Use::Hall | Use::Farm))?
        .is(Field::RoofDormers)
}

/// Whether the kit is that of the towns and villages of Transylvania.
pub(in super::super) fn saxon(look: &Regional) -> bool {
    let style = crate::regional_style::style_name(look.style);
    style.starts_with("ro-saxon") || style.starts_with("ro-transylvania")
}

/// Old Saxon towns, the Alps and half-timber keep their steep roofs.
pub(in super::super) fn builds_steep(look: &Regional) -> bool {
    let style = crate::regional_style::style_name(look.style);
    old_saxon(look)
        || style.starts_with("at-")
        || style.starts_with("ch-")
        || ["alp", "alsace", "timber", "fachwerk"]
            .iter()
            .any(|k| style.contains(k))
}

/// Highest roof of a Saxon house over its eave, in metres.
const MAX_PLOT_RISE_M: f64 = 12.0;

/// Whether this is a house of an old Saxon town or village.
fn old_saxon(look: &Regional) -> bool {
    saxon(look)
        && (matches!(look.age, Age::Pre1900 | Age::To1945)
            || matches!(look.place, Place::OldTown | Place::InnerCity))
}

/// Whether a roof's attic looks out through eyelids: old Saxon houses of Transylvania, and thatch.
pub(in super::super) fn has_eyes(config: &BuildingConfig) -> bool {
    let Some(look) = config
        .regional
        .as_ref()
        .filter(|_| ordinary(config.category))
    else {
        return false;
    };
    let thatch = config.region == BuildingRegion::Europe && config.roof_block == Some(HAY_BALE);
    (old_saxon(look) || thatch) && !matches!(look.usage, Use::Hall | Use::Farm)
}

/// Share of the old Saxon roofs with eyelids, where the kit has fewer dormers.
pub(in super::super) const EYES_SHARE: f64 = 0.6;

/// The slab of a roof's tile, whichever way it is cut.
pub(in super::super) fn slab_of(tile: Block) -> Option<Block> {
    let cut = roof_slab_for_stair(tile).or_else(|| own_colour_slab(tile));
    cut.or(tile.name().ends_with("_slab").then_some(tile))
}

/// Sets a block over whatever tile lies there.
fn replace(editor: &mut WorldEditor, block: BlockWithProperties, x: i32, y: i32, z: i32) {
    editor.set_block_with_properties_absolute(block, x, y, z, None, Some(&[]));
}

/// The line of a Saxon house's own tile, half a block higher, where its roof meets the next one in
/// the row. It lies on one of the two, the house to the north or west. Elsewhere the roofs of a
/// block just meet: outlines are rarely straight, and any line on them breaks into loose blocks.
pub(in super::super) fn seam(
    editor: &mut WorldEditor,
    config: &BuildingConfig,
    roof: RoofType,
    facade: &FacadePlan,
    surface: &RoofSurface,
) {
    let row_house = config.regional.filter(|l| has_slope(roof) && saxon(l));
    let Some(tile) = config.roof_block.filter(|_| row_house.is_some()) else {
        return;
    };
    // A stepped wall names only some of its columns.
    let party = |x: i32, z: i32| {
        let mut round = (-1..2).flat_map(|dx| (-1..2).map(move |dz| (x + dx, z + dz)));
        round.any(|(x, z)| facade.is_party(x, z))
    };
    for (&(x, z), &y) in surface {
        let has = |dx: i32, dz: i32| surface.contains_key(&(x + dx, z + dz));
        let last = !has(1, 0) || (!has(0, 1) && has(-1, 0));
        if !last || !party(x, z) {
            continue;
        }
        let y = y + config.abs_terrain_offset;
        if let Some(slab) = editor.get_block_absolute(x, y, z).and_then(slab_of) {
            replace(editor, BlockWithProperties::simple(tile), x, y, z);
            place_props(editor, bottom_slab(slab), x, y + 1, z);
        }
    }
}

/// Most cells of a gap between houses that their eaves close.
const SHAFT_CELLS: usize = 2;
/// Widest lane, and widest court, in cells from outline to outline, that eaves on both sides would
/// roof over or leave as a slit; the walls themselves stand up to a cell out on either side.
const NARROW_LANE: i32 = 5;
const NARROW_COURT: i32 = 7;

/// Keeps the eaves out of courts and lanes too narrow for them, so that the ground stays in sight.
pub(in super::super) fn open_courts(
    cells: &FnvHashSet<(i32, i32)>,
    blocked: &mut FnvHashSet<(i32, i32)>,
    built: impl Fn((i32, i32)) -> bool,
    road: impl Fn((i32, i32)) -> bool,
) {
    let wall = |c: (i32, i32)| cells.contains(&c) || built(c);
    let width = |(x, z): (i32, i32)| {
        [(1, 0), (0, 1), (1, 1), (1, -1)]
            .into_iter()
            .filter_map(|(dx, dz)| {
                let reach =
                    |s: i32| (1..=NARROW_COURT).find(|k| wall((x + s * k * dx, z + s * k * dz)));
                let free = reach(1)? + reach(-1)? - 1;
                Some(f64::from(free) * f64::from(dx * dx + dz * dz).sqrt())
            })
            .fold(f64::MAX, f64::min)
    };
    let most = |(x, z): (i32, i32)| {
        let lane = (-3..4).any(|dx| (-3..4).any(|dz| road((x + dx, z + dz))));
        if lane {
            NARROW_LANE
        } else {
            NARROW_COURT
        }
    };
    for &(x, z) in cells {
        for c in (-2..3).flat_map(|dx| (-2..3).map(move |dz| (x + dx, z + dz))) {
            if !wall(c) && !blocked.contains(&c) && width(c) < f64::from(most(c)) + 0.5 {
                blocked.insert(c);
            }
        }
    }
}

/// Lays tile over the gaps of a cell or two between this roof and the houses round it, down
/// which a player would fall. The last house built round a gap closes it.
pub(in super::super) fn close_shafts(
    editor: &mut WorldEditor,
    config: &BuildingConfig,
    roof: RoofType,
    surface: &RoofSurface,
) {
    if config.regional.is_none() || !has_slope(roof) {
        return;
    }
    let Some(eave) = surface
        .values()
        .min()
        .map(|y| y + config.abs_terrain_offset)
    else {
        return;
    };
    let Some(slab) = config.roof_block.and_then(slab_of) else {
        return;
    };
    let rows = eave - 2..eave + 4;
    let built = |editor: &WorldEditor, (x, z): (i32, i32), y: i32| {
        editor
            .get_block_absolute(x, y, z)
            .is_some_and(|b| b != AIR && !b.name().ends_with("_leaves"))
    };
    let round = |(x, z): (i32, i32)| ROOF_SIDES.map(|(dx, dz)| (x + dx, z + dz));
    // The eave takes the first cell off the walls, so a gap starts beside or behind it.
    let near: FnvHashSet<(i32, i32)> = surface
        .keys()
        .flat_map(|&(x, z)| (-2..3).flat_map(move |dx| (-2..3).map(move |dz| (x + dx, z + dz))))
        .collect();
    let mut near = Vec::from_iter(near);
    near.sort_unstable();
    for start in near {
        let open =
            |c: (i32, i32)| !surface.contains_key(&c) && !rows.clone().any(|y| built(editor, c, y));
        let mut gap = Vec::from_iter(open(start).then_some(start));
        let mut i = 0;
        while i < gap.len() && gap.len() <= SHAFT_CELLS {
            for c in round(gap[i]) {
                if !gap.contains(&c) && open(c) {
                    gap.push(c);
                }
            }
            i += 1;
        }
        if gap.is_empty() || gap.len() > SHAFT_CELLS {
            continue;
        }
        // Level with most of the eaves round it: a slab that touches none is cleaned away.
        let held = |y: i32| {
            let sides = gap.iter().flat_map(|&c| round(c));
            sides.filter(|&c| built(editor, c, y)).count()
        };
        let Some(y) = rows.clone().rev().max_by_key(|&y| held(y)) else {
            continue;
        };
        for (x, z) in gap {
            if y - editor.get_ground_level(x, z) < EAVE_HEADROOM {
                continue;
            }
            place_props(editor, make_top_slab(slab), x, y, z);
        }
    }
}

/// The cells of up to four eyelids at one height of the slope that falls to `(nx, nz)`.
/// What the kit puts on one building's roof.
#[derive(Clone, Copy, Debug)]
struct Wants {
    country: &'static str,
    place: Place,
    usage: Use,
    stair_head: bool,
    tank: bool,
    solar: bool,
    terrace: bool,
    rebar: bool,
    /// The roof slab stands out over a wall without a parapet.
    slab_eave: bool,
    parapet: Option<&'static str>,
}

impl Wants {
    fn of(look: &Regional) -> Self {
        let is = |f: Field| look.is(f) == Some(true);
        Self {
            country: country(look),
            place: look.place,
            usage: look.usage,
            stair_head: is(Field::RoofStairHead),
            tank: is(Field::RoofTank),
            solar: is(Field::RoofSolar),
            terrace: is(Field::RoofTerrace),
            rebar: is(Field::RoofRebar),
            slab_eave: look.between(Field::RoofEaves).is_some_and(|e| e >= 1),
            parapet: look.word(Field::RoofParapetShape),
        }
    }
}

/// Tallest building, in storeys, whose roof its people use, and that carries their water.
const LIVED_ROOF_STOREYS: i32 = 8;
const WATER_STOREYS: i32 = 12;
/// Tallest house, in storeys, still waiting for its next one.
const UNFINISHED_STOREYS: i32 = 3;
/// Washing lines on one roof.
const MOST_LINES: usize = 4;
/// Wall height in metres from which the engine builds lift and stair heads itself.
const ENGINE_STAIR_HEAD_M: i32 = 15;
/// Latitude up to which the sun heats the water; past it panels make power.
const HEATER_LATITUDE: f64 = 43.0;

/// Lays what the kit puts on a flat roof before the engine's own plant, which keeps off it.
/// Whether the roof is done with that.
pub(in super::super) fn fit_out(
    editor: &mut WorldEditor,
    deck: &mut RoofDeck,
    brief: &mut RooftopBrief,
    config: &BuildingConfig,
    element: &ProcessedWay,
    facade: &FacadePlan,
) -> bool {
    // The engine lays nothing on roofs this low.
    let low = config.building_height < 4;
    let Some(look) = unmapped(config, element) else {
        return low;
    };
    let has = |f: Field| look.share(f).is_some();
    brief.own_water = has(Field::RoofTank) || has(Field::RoofSolar);
    brief.own_solar = has(Field::RoofSolar);
    brief.sparse |= is_home(look.usage) && brief.storeys() <= LIVED_ROOF_STOREYS;
    lay_plant(editor, deck, brief, config, facade, &Wants::of(look));
    low
}

fn is_home(usage: Use) -> bool {
    matches!(usage, Use::House | Use::Flats | Use::Shop | Use::Farm)
}

/// Stair head, tanks, heaters and what people keep on their roof.
fn lay_plant(
    editor: &mut WorldEditor,
    deck: &mut RoofDeck,
    brief: &RooftopBrief,
    config: &BuildingConfig,
    facade: &FacadePlan,
    wants: &Wants,
) {
    let home = is_home(wants.usage);
    let storeys = brief.storeys().max(1);
    let free = deck.free_cells() as i32;
    if wants.usage == Use::Hall || brief.green || brief.car_deck || free < 4 {
        return;
    }
    let mut rng = element_rng(config.style_seed ^ 0x5E61_F1A7_0000_0001);
    let [x0, z0, x1, z1] = deck.bounds();
    let along_x = x1 - x0 >= z1 - z0;
    let oriented = |len: i32, wide: i32| if along_x { (len, wide) } else { (wide, len) };
    let reach = (x1 - x0).max(z1 - z0);
    // Plant stands to the back, at one end of it.
    let street = facade
        .front_segment
        .and_then(|i| facade.segments.get(i)?.as_ref())
        .map_or((0, 0), |s| s.normal);
    let end = if rng.random_bool(0.5) { 1 } else { -1 };
    let corner = |end: i32| {
        let side = |out: i32, along: bool, lo: i32, hi: i32| match (out, along) {
            (1, _) => lo,
            (-1, _) => hi,
            (_, true) if end > 0 => hi,
            (_, true) => lo,
            _ if end > 0 => lo,
            _ => hi,
        };
        (
            side(street.0, along_x, x0, x1),
            side(street.1, !along_x, z0, z1),
        )
    };

    // Top row, cells and length of the stair head, for the tank on it.
    let mut head: Option<((i32, i32), i32)> = None;
    if wants.stair_head && config.building_height < brief.scaled(ENGINE_STAIR_HEAD_M) {
        let sizes = [(4, 3), (3, 3)].map(|(l, w)| (brief.scaled(l).max(3), brief.scaled(w).max(3)));
        let spot = sizes.iter().find_map(|&(len, wide)| {
            let (w, d) = oriented(len, wide);
            (free >= 5 * w * d).then_some(())?;
            let at = deck.find_near(corner(end), w, d, 1, reach)?;
            Some((at, (w, d)))
        });
        if let Some(((x, z), (w, d))) = spot {
            let h = brief.scaled(config.floor_cycle.clamp(3, 4) - 1).max(2);
            let wall = match config.wall_block {
                b if is_glass_wall(b) || rng.random_bool(0.2) => LIGHT_GRAY_CONCRETE,
                b => b,
            };
            let heart = deck.heart();
            let door_side = if along_x {
                (if heart.0 >= x + w / 2 { 1 } else { -1 }, 0)
            } else {
                (0, if heart.1 >= z + d / 2 { 1 } else { -1 })
            };
            let door = if rng.random_bool(0.6) {
                IRON_DOOR
            } else {
                DARK_OAK_DOOR_LOWER
            };
            let cap = SMOOTH_STONE_SLAB;
            place_bulkhead(editor, deck, (x, z), (w, d, h), wall, cap, door, door_side);
            head = Some(((x + w / 2, z + d / 2), deck.surface_y + 1 + h));
        }
    }

    if storeys <= WATER_STOREYS && wants.tank {
        let kind = Tank::of(wants.country, rng.random_range(0..100));
        let n = if wants.usage == Use::House || free < 60 {
            1 + i32::from(free >= 90 && rng.random_bool(0.4))
        } else {
            (free / 40).clamp(2, 6)
        };
        match head {
            Some(((x, z), y)) if n < 3 => {
                editor.set_block_absolute(SMOOTH_STONE, x, y, z, None, Some(&[]));
                kind.place(editor, x, y + 1, z);
            }
            _ => {
                let base = match wants.place {
                    Place::Informal | Place::Village => rng.random_range(0..=2),
                    _ => rng.random_range(0..=1),
                };
                let (w, d) = oriented(n, 1);
                if let Some((x, z)) = deck.find_near(corner(-end), w, d, 1, reach) {
                    let y = deck.surface_y + 1;
                    for (tx, tz) in rect((x, z), (w, d)) {
                        for k in 0..base {
                            place(editor, plain_stone(config.wall_block), tx, y + k, tz);
                        }
                        kind.place(editor, tx, y + base, tz);
                    }
                    deck.reserve(x, z, w, d);
                }
            }
        }
    }

    if storeys <= WATER_STOREYS && brief.scale >= 0.75 && wants.solar {
        let lat = editor.geo_anchor().0;
        if home && lat.abs() <= HEATER_LATITUDE {
            // China's flats carry a heater each, in rows.
            let n = if wants.country == "cn" && storeys >= 4 {
                (free / 24).clamp(2, 16)
            } else if wants.usage == Use::House {
                1
            } else {
                (free / 60).clamp(1, 5)
            };
            lay_grid(deck, (2, 2), (3, 4), n, |deck, at| {
                solar_heater(editor, deck, at, lat >= 0.0);
            });
        } else if free >= 16 {
            let len = ((x1 - x0) / 2).clamp(2, 8);
            let n = (free / (8 * len)).clamp(1, 3);
            lay_grid(deck, (len, 1), (len + 2, 3), n, |deck, (x, z)| {
                for px in x..x + len {
                    place(editor, DAYLIGHT_DETECTOR, px, deck.surface_y + 1, z);
                }
            });
        }
    }

    if home && wants.usage != Use::Shop && storeys <= LIVED_ROOF_STOREYS && wants.terrace {
        live_on(editor, deck, wants.place, oriented, reach, &mut rng);
    }
}

/// Cells of a rectangle.
fn rect((x, z): (i32, i32), (w, d): (i32, i32)) -> impl Iterator<Item = (i32, i32)> {
    (0..d).flat_map(move |dz| (0..w).map(move |dx| (x + dx, z + dz)))
}

/// Up to `n` things of one size in rows over the roof, north to south.
fn lay_grid(
    deck: &mut RoofDeck,
    (w, d): (i32, i32),
    (step_x, step_z): (i32, i32),
    n: i32,
    mut lay: impl FnMut(&mut RoofDeck, (i32, i32)),
) {
    let [x0, z0, x1, z1] = deck.bounds();
    let mut left = n;
    // Rows stand closer than two free cells, so the whole grid is checked before any is held.
    let spots: Vec<(i32, i32)> = (z0 + 2..=z1)
        .step_by(step_z as usize)
        .flat_map(|z| (x0 + 2..=x1).step_by(step_x as usize).map(move |x| (x, z)))
        .filter(|&(x, z)| deck.fits(x, z, w, d, 1))
        .collect();
    for (x, z) in spots {
        if left == 0 {
            break;
        }
        lay(deck, (x, z));
        deck.reserve(x, z, w, d);
        left -= 1;
    }
}

/// A water tank for one home, one block and its lid.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Tank {
    body: Block,
    lid: Option<Block>,
}

impl Tank {
    /// The tanks sold in a country, `roll` out of 100.
    fn of(country: &str, roll: u32) -> Self {
        let kind = |body, lid| Self { body, lid };
        let black = kind(BLACK_CONCRETE, Some(POLISHED_BLACKSTONE_SLAB));
        let blue = kind(BLUE_CONCRETE, None);
        let white = kind(WHITE_CONCRETE, Some(SMOOTH_QUARTZ_SLAB));
        let steel = kind(LIGHT_GRAY_CONCRETE, Some(SMOOTH_STONE_SLAB));
        let (common, other, share) = match country {
            "br" => (blue, steel, 80),
            "id" | "my" => (kind(ORANGE_CONCRETE, None), steel, 55),
            "vn" | "cn" | "th" | "ph" | "kh" | "la" | "tw" | "hk" | "kr" => (steel, blue, 85),
            "pk" | "np" | "ve" | "co" | "ec" => (black, blue, 60),
            "gr" | "cy" | "tr" | "il" | "ps" | "jo" | "lb" | "sy" | "iq" | "ir" | "sa" | "ae"
            | "kw" | "qa" | "bh" | "om" | "ye" | "ly" | "tn" | "dz" | "ma" | "eg" | "mt" => {
                (white, steel, 70)
            }
            "ke" | "ug" | "tz" | "rw" | "za" | "zw" | "zm" => {
                (black, kind(GREEN_CONCRETE, None), 65)
            }
            _ => (black, blue, 85),
        };
        if roll < share {
            common
        } else {
            other
        }
    }

    fn place(self, editor: &mut WorldEditor, x: i32, y: i32, z: i32) {
        crate::element_processing::buildings::roof_details::tally("tank", x, z);
        place(editor, self.body, x, y, z);
        if let Some(lid) = self.lid {
            place_props(editor, bottom_slab(lid), x, y + 1, z);
        }
    }
}

/// A collector two wide turned to the sun, its tank along the upper edge.
fn solar_heater(editor: &mut WorldEditor, deck: &RoofDeck, (x, z): (i32, i32), northern: bool) {
    crate::element_processing::buildings::roof_details::tally("solar", x, z);
    let y = deck.surface_y + 1;
    let (panel_z, back_z, uphill) = if northern {
        (z + 1, z, "north")
    } else {
        (z, z + 1, "south")
    };
    let panel = cached_prop_block(
        DEEPSLATE_TILE_STAIRS,
        &[
            ("facing", uphill),
            ("half", "bottom"),
            ("shape", "straight"),
        ],
    );
    for px in x..x + 2 {
        place_props(editor, panel.clone(), px, y, panel_z);
        place_connected(editor, IRON_BARS, px, y, back_z);
        place(editor, WHITE_CONCRETE, px, y + 1, back_z);
    }
}

fn washing_lines(free: usize) -> usize {
    (1 + free / 150).min(MOST_LINES)
}

/// Laundry, a pergola, chairs and pots on a roof its people use.
fn live_on(
    editor: &mut WorldEditor,
    deck: &mut RoofDeck,
    in_place: Place,
    oriented: impl Fn(i32, i32) -> (i32, i32),
    reach: i32,
    rng: &mut impl RngExt,
) {
    let y = deck.surface_y + 1;
    let [x0, z0, x1, z1] = deck.bounds();
    let (w, d) = (x1 - x0 + 1, z1 - z0 + 1);
    let anywhere = |rng: &mut dyn FnMut(i32) -> i32| (x0 + rng(w), z0 + rng(d));
    let free = deck.free_cells();
    let warm = editor.geo_anchor().0.abs() < 46.0;
    if warm && rng.random_bool(0.55) {
        const CLOTH: [Block; 6] = [
            WHITE_CARPET,
            WHITE_CARPET,
            LIGHT_BLUE_CARPET,
            RED_CARPET,
            LIGHT_GRAY_CARPET,
            CYAN_CARPET,
        ];
        for _ in 0..washing_lines(free) {
            let target = anywhere(&mut |n| rng.random_range(0..n));
            let size = oriented(5, 1);
            if let Some(at) = deck.find_near(target, size.0, size.1, 1, reach) {
                for (i, (x, z)) in rect(at, size).enumerate() {
                    place_connected(editor, SPRUCE_FENCE, x, y, z);
                    if (1..4).contains(&i) {
                        place(editor, CLOTH[rng.random_range(0..CLOTH.len())], x, y + 1, z);
                    }
                }
                deck.reserve(at.0, at.1, size.0, size.1);
            }
        }
    }
    let shaded = free >= 40 && rng.random_bool(0.45);
    let size = if shaded {
        oriented(4, 3)
    } else {
        oriented(3, 1)
    };
    let target = anywhere(&mut |n| rng.random_range(0..n));
    if let Some((x, z)) = deck.find_near(target, size.0, size.1, 1, reach) {
        if shaded {
            // Lattice, or a cloth stretched over the posts.
            let cloth = if in_place == Place::Informal && rng.random_bool(0.3) {
                BLUE_WOOL
            } else {
                WHITE_WOOL
            };
            let lattice = !warm || in_place != Place::Informal && rng.random_bool(0.75);
            for (cx, cz) in rect((x, z), size) {
                let edge_x = cx == x || cx == x + size.0 - 1;
                let edge_z = cz == z || cz == z + size.1 - 1;
                if edge_x && edge_z {
                    for k in 0..2 {
                        place(editor, SPRUCE_FENCE, cx, y + k, cz);
                    }
                }
                if lattice {
                    let slat = make_closed_trapdoor(SPRUCE_TRAPDOOR, "north", "bottom");
                    place_props(editor, slat, cx, y + 2, cz);
                } else {
                    place(editor, cloth, cx, y + 2, cz);
                }
            }
        }
        // Two chairs at a table.
        let (dx, dz) = if size.0 >= size.1 { (1, 0) } else { (0, 1) };
        let (cx, cz) = (x + size.0 / 2, z + size.1 / 2);
        let chair = |facing| cached_prop_block(SPRUCE_STAIRS, &[("facing", facing)]);
        let (back, fore) = if dx == 1 {
            ("west", "east")
        } else {
            ("north", "south")
        };
        place_props(editor, chair(back), cx - dx, y, cz - dz);
        place(editor, SPRUCE_SLAB, cx, y, cz);
        place_props(editor, chair(fore), cx + dx, y, cz + dz);
        deck.reserve(x, z, size.0, size.1);
    }
    for _ in 0..rng.random_range(0..4) {
        let target = anywhere(&mut |n| rng.random_range(0..n));
        if let Some((x, z)) = deck.find_near(target, 1, 1, 1, 4) {
            let pot = [
                AZALEA_LEAVES,
                FLOWERING_AZALEA_LEAVES,
                POTTED_ALLIUM,
                DECORATED_POT,
            ][rng.random_range(0..4)];
            place(editor, pot, x, y, z);
            deck.reserve(x, z, 1, 1);
        }
    }
}

/// The wall's stone, or grey block where the wall is no masonry.
fn plain_stone(wall: Block) -> Block {
    if is_glass_wall(wall) || is_timber(wall) {
        LIGHT_GRAY_CONCRETE
    } else {
        wall
    }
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
    if unmapped(site.config, site.element).is_none() || look.usage == Use::Hall {
        return;
    }
    let ring = ring_of(&site.element.nodes);
    if ring.len() < 8 {
        return;
    }
    let wants = Wants::of(look);
    if site.roof_type == RoofType::Flat {
        if site.facade.false_front_columns.is_empty() {
            dress_rim(editor, site, &wants, &ring);
        }
    } else if has_slope(site.roof_type) {
        if let Some(curved) = raised_gable(look, site.roof_type) {
            raise_gables(editor, site, curved);
        }
        if wants.solar {
            lay_panels(editor, site);
        }
    }
}

/// Outline cells in order, each once.
fn ring_of(nodes: &[ProcessedNode]) -> Vec<(i32, i32)> {
    let mut seen: FnvHashSet<(i32, i32)> = FnvHashSet::default();
    nodes
        .windows(2)
        .flat_map(|w| bresenham_line(w[0].x, 0, w[0].z, w[1].x, 0, w[1].z))
        .map(|(x, _, z)| (x, z))
        .filter(|&c| seen.insert(c))
        .collect()
}

/// The outline's outer corners.
fn outer_corners(nodes: &[ProcessedNode]) -> FnvHashSet<(i32, i32)> {
    let v = ring_vertices(nodes);
    let outward = outward_side(nodes);
    let n = v.len();
    (0..n)
        .filter(|&i| corner_is_convex(v[(i + n - 1) % n], v[i], v[(i + 1) % n], outward))
        .map(|i| v[i])
        .collect()
}

/// Rows a stepped or curved front rises over its wall, along `len` cells.
fn front_rise(i: i32, len: i32) -> i32 {
    let most = if len >= 11 { 3 } else { 2 };
    let step = (len / (2 * most + 1)).max(1);
    let from_end = i.min(len - 1 - i);
    (from_end / step).min(most)
}

/// The parapet in the kit's shape, columns ready for a next storey, and the roof slab that
/// stands out over a wall without a parapet.
fn dress_rim(editor: &mut WorldEditor, site: &Site, wants: &Wants, ring: &[(i32, i32)]) {
    let config = site.config;
    let storeys = (config.storey_rows() / config.floor_cycle.max(3)).max(1);
    let course_y = config.start_y_offset + config.building_height + config.abs_terrain_offset + 2;
    let course = config.top_band.map_or(config.wall_block, |(band, _)| band);
    let corners = outer_corners(&site.element.nodes);
    let mut rng = element_rng(config.style_seed ^ 0x5E61_F1A7_0000_0002);
    let any: Option<&[Block]> = Some(&[]);
    // Cells that carry a course of the wall; a party wall may have none.
    let walled: Vec<(usize, (i32, i32))> = ring
        .iter()
        .copied()
        .enumerate()
        .filter(|&(_, (x, z))| editor.get_block_absolute(x, course_y, z) == Some(course))
        .collect();
    let free = |c: (i32, i32)| !site.facade.is_party(c.0, c.1);
    let unfinished = wants.rebar
        && storeys <= UNFINISHED_STOREYS
        && is_home(wants.usage)
        && wants.usage != Use::Flats;
    let shape = wants
        .parapet
        .filter(|_| config.has_parapet && storeys <= LIVED_ROOF_STOREYS + 2 && !unfinished);
    match shape {
        Some("balustrade") => {
            for &(i, (x, z)) in walled.iter().filter(|w| free(w.1)) {
                if !i.is_multiple_of(5) && !corners.contains(&(x, z)) {
                    editor.clear_block_absolute(x, course_y, z);
                    place_connected(editor, wall_true_colour(config.trim_block), x, course_y, z);
                }
                let trim = slab_true_colour(config.trim_block);
                let cap = bottom_slab(coping(config.regional.as_ref(), trim, config.roof_cover));
                editor.set_block_with_properties_absolute(cap, x, course_y + 1, z, None, any);
            }
        }
        Some("pierced") => {
            for &(i, (x, z)) in walled.iter().filter(|w| free(w.1)) {
                if !i.is_multiple_of(3) && !corners.contains(&(x, z)) {
                    editor.clear_block_absolute(x, course_y, z);
                    place_connected(editor, wall_true_colour(course), x, course_y, z);
                }
            }
        }
        Some("crenellated") => {
            for &(i, (x, z)) in walled.iter().filter(|w| free(w.1)) {
                editor.clear_block_absolute(x, course_y + 1, z);
                if i.is_multiple_of(2) || corners.contains(&(x, z)) {
                    place(editor, course, x, course_y + 1, z);
                }
            }
        }
        Some("corner_horns") => {
            for &(_, (x, z)) in &walled {
                let horn = corners.contains(&(x, z));
                editor.clear_block_absolute(x, course_y + 1, z);
                if horn && free((x, z)) {
                    place(editor, course, x, course_y + 1, z);
                    place(editor, wall_true_colour(course), x, course_y + 2, z);
                }
            }
        }
        Some(word) => {
            // Most plain parapets are bare or capped in their own colour; a pale one keeps its
            // grey coping.
            let own = own_colour_slab(course);
            let roll = rng.random_range(0..10);
            if roll < 7 && !outshines(config.regional.as_ref(), course, config.roof_cover) {
                for &(_, (x, z)) in walled.iter().filter(|w| free(w.1)) {
                    match own.filter(|_| roll < 3) {
                        Some(s) => editor.set_block_with_properties_absolute(
                            bottom_slab(s),
                            x,
                            course_y + 1,
                            z,
                            None,
                            any,
                        ),
                        None => editor.clear_block_absolute(x, course_y + 1, z),
                    }
                }
            }
            if word != "plain" {
                raise_front(editor, site, word == "curved_gable", course, course_y);
            }
        }
        None => {}
    }
    street_slope(editor, site, ring, course_y);

    if unfinished {
        // A wall that goes on has no coping yet.
        for &(_, (x, z)) in walled.iter().filter(|w| free(w.1)) {
            editor.clear_block_absolute(x, course_y + 1, z);
        }
        let mut last: Option<(i32, i32)> = None;
        let apart = multiply_scale(6, site.scale).max(4);
        // Corners, and some of the columns between them.
        let spots: Vec<(i32, i32)> = ring
            .iter()
            .copied()
            .filter(|&c| {
                let far = last.is_none_or(|l| (l.0 - c.0).abs().max((l.1 - c.1).abs()) >= apart);
                let post = corners.contains(&c) || far;
                if post {
                    last = Some(c);
                }
                post && free(c) && (corners.contains(&c) || rng.random_bool(0.6))
            })
            .collect();
        for (x, z) in spots {
            let on_course = editor
                .get_block_absolute(x, course_y, z)
                .is_some_and(whole_block);
            let y = if on_course { course_y + 1 } else { course_y };
            editor.clear_block_absolute(x, y, z);
            place(editor, ANDESITE_WALL, x, y, z);
            place(editor, IRON_BARS, x, y + 1, z);
        }
    } else if !config.has_parapet
        && storeys <= LIVED_ROOF_STOREYS
        && wants.slab_eave
        && !has_cornice(config)
    {
        let own: FnvHashSet<(i32, i32)> = ring.iter().chain(site.floor).copied().collect();
        let trim = slab_true_colour(config.trim_block);
        let edge = make_top_slab(coping(config.regional.as_ref(), trim, config.roof_cover));
        for &(x, z) in ring {
            for (dx, dz) in ROOF_SIDES.iter().chain(ROOF_QUARTERS.iter()) {
                let (ox, oz) = (x + dx, z + dz);
                if !own.contains(&(ox, oz))
                    && !site.foreign(ox, oz)
                    && free((x, z))
                    && !(site.on_road(ox, oz) && config.building_height < 4)
                {
                    let y = course_y - 1;
                    editor.set_block_with_properties_absolute(edge.clone(), ox, y, oz, None, None);
                }
            }
        }
    }
}

/// Whether the walls end in a cornice, over which a slab eave would be a second ledge.
fn has_cornice(config: &BuildingConfig) -> bool {
    let cornice = config.walls.cornice;
    cornice.is_some_and(|c| c != super::walls::Cornice::None)
}

/// Share of the blocks of flats in a German town, but for the newest, with a strip of tile along
/// the street.
const STREET_SLOPE_SHARE: f64 = 0.7;

/// The Berlin roof: flat, with three rows of tile that climb from the street front.
fn street_slope(editor: &mut WorldEditor, site: &Site, ring: &[(i32, i32)], course_y: i32) {
    let config = site.config;
    let town_flats = config.regional.is_some_and(|l| {
        crate::regional_style::style_name(l.style).starts_with("de-")
            && matches!(l.place, Place::OldTown | Place::InnerCity)
            && l.age != Age::Since1990
            && matches!(l.usage, Use::Flats | Use::Shop | Use::Office)
    });
    if !town_flats
        || site.roof_type != RoofType::Flat
        || config.storey_rows() < 4 * config.floor_cycle
        || !element_rng(config.style_seed ^ 0xBE21_0000_0000_0003).random_bool(STREET_SLOPE_SHARE)
    {
        return;
    }
    // Every wall on the best street: bays and corners break a front into short pieces.
    let nodes = &site.element.nodes;
    let walls = site.facade.segments.iter().zip(nodes.windows(2));
    let on_street = walls.filter_map(|(seg, ends)| {
        let seg = seg.as_ref().filter(|s| s.class == FacadeClass::Street)?;
        Some((seg.rank, &ends[0], &ends[1]))
    });
    let on_street = Vec::from_iter(on_street);
    let best = on_street.iter().map(|w| w.0).filter(|&rank| rank > 0).min();
    let mut front: Vec<(i32, i32)> = Vec::new();
    let (mut ux, mut uz) = (0.0, 0.0);
    for (_, a, b) in on_street.iter().filter(|w| Some(w.0) == best) {
        let line = bresenham_line(a.x, 0, a.z, b.x, 0, b.z).into_iter();
        front.extend(line.map(|(x, _, z)| (x, z)));
        ux += f64::from(b.x - a.x);
        uz += f64::from(b.z - a.z);
    }
    front.sort_unstable();
    front.dedup();
    let len = f64::hypot(ux, uz);
    if front.len() < 8 || len < 1.0 {
        return;
    }
    let (ux, uz) = (ux / len, uz / len);
    let side = f64::from(outward_side(nodes));
    let (ix, iz) = (uz * side, -ux * side);
    let on_grid = ux.abs().max(uz.abs()) > 0.98;
    let stair = cached_prop_block(
        stairs_true_colour(BRICK),
        &[(
            "facing",
            facing_for_normal(ix.round() as i32, iz.round() as i32),
        )],
    );
    let any: Option<&[Block]> = Some(&[]);
    for &(x, z) in ring.iter().chain(site.floor) {
        let off = |&(a, b): &(i32, i32)| f64::from((x - a).pow(2) + (z - b).pow(2)).sqrt();
        let row = front.iter().map(off).fold(f64::MAX, f64::min).round() as i32;
        if row > 3 {
            continue;
        }
        let taken = |y: i32| editor.get_block_absolute(x, y, z).is_some_and(|b| b != AIR);
        if row > 0 && !site.facade.is_party(x, z) && (course_y..course_y + 4).any(taken) {
            continue;
        }
        for y in course_y..course_y + 4 {
            editor.clear_block_absolute(x, y, z);
        }
        for y in course_y..course_y + row {
            let behind = if y == course_y + 2 {
                SMOOTH_STONE
            } else {
                config.wall_block
            };
            let block = if row == 3 { behind } else { BRICK };
            editor.set_block_absolute(block, x, y, z, None, any);
        }
        if row < 3 {
            let top = if on_grid {
                stair.clone()
            } else {
                bottom_slab(BRICK_SLAB)
            };
            editor.set_block_with_properties_absolute(top, x, course_y + row, z, None, any);
        }
    }
}

/// A flat roof's street front, raised in steps or a curve to its middle.
fn raise_front(editor: &mut WorldEditor, site: &Site, curved: bool, course: Block, course_y: i32) {
    let Some(i) = site.facade.front_segment else {
        return;
    };
    let nodes = &site.element.nodes;
    let (Some(a), Some(b)) = (nodes.get(i), nodes.get(i + 1)) else {
        return;
    };
    let cells: Vec<(i32, i32)> = bresenham_line(a.x, 0, a.z, b.x, 0, b.z)
        .into_iter()
        .map(|(x, _, z)| (x, z))
        .collect();
    let len = cells.len() as i32;
    let standing = |&(x, z): &(i32, i32)| {
        !site.facade.is_party(x, z) && editor.get_block_absolute(x, course_y, z) == Some(course)
    };
    if len < 5 || !cells.iter().all(standing) {
        return;
    }
    let tops: Vec<i32> = (0..len).map(|i| course_y + front_rise(i, len)).collect();
    cap_gable(
        editor,
        &cells,
        &tops,
        course,
        site.config.trim_block,
        curved,
        |_| course_y,
    );
}

/// Fills a gable's cells up to `tops` over `from` and caps them: slabs on steps, stairs that
/// climb with a curve.
fn cap_gable(
    editor: &mut WorldEditor,
    cells: &[(i32, i32)],
    tops: &[i32],
    wall: Block,
    trim: Block,
    curved: bool,
    from: impl Fn(usize) -> i32,
) {
    let any: Option<&[Block]> = Some(&[]);
    let last = cells[cells.len() - 1];
    let (rx, rz) = (last.0 - cells[0].0, last.1 - cells[0].1);
    let (dx, dz) = if rx.abs() >= rz.abs() {
        (rx.signum(), 0)
    } else {
        (0, rz.signum())
    };
    for (i, &(x, z)) in cells.iter().enumerate() {
        for y in from(i) + 1..=tops[i] {
            editor.set_block_absolute(wall, x, y, z, None, any);
        }
        let higher = |j: Option<usize>| j.and_then(|j| tops.get(j)).is_some_and(|&t| t > tops[i]);
        let (before, after) = (higher(i.checked_sub(1)), higher(Some(i + 1)));
        let cap = if curved && before != after {
            let (ux, uz) = if after { (dx, dz) } else { (-dx, -dz) };
            cached_prop_block(
                stairs_true_colour(trim),
                &[("facing", facing_for_normal(ux, uz))],
            )
        } else {
            bottom_slab(slab_true_colour(trim))
        };
        editor.set_block_with_properties_absolute(cap, x, tops[i] + 1, z, None, any);
    }
}

/// Raises the gable walls of a pitched roof a block over it: stepped ones at every gable, curved
/// ones towards the street.
fn raise_gables(editor: &mut WorldEditor, site: &Site, curved: bool) {
    let config = site.config;
    let base = config.start_y_offset + config.building_height + config.abs_terrain_offset;
    let nodes = &site.element.nodes;
    for w in nodes.windows(2) {
        let (a, b) = (&w[0], &w[1]);
        let cells: Vec<(i32, i32)> = bresenham_line(a.x, 0, a.z, b.x, 0, b.z)
            .into_iter()
            .map(|(x, _, z)| (x, z))
            .collect();
        let len = cells.len();
        let middle = cells[len / 2];
        if len < 5
            || (curved && site.facade.has_any_street && !site.facade.is_street(middle.0, middle.1))
        {
            continue;
        }
        let roof: Vec<i32> = cells
            .iter()
            .map(|&(x, z)| {
                editor
                    .highest_block_between(x, z, base, base + 16)
                    .unwrap_or(base)
            })
            .collect();
        // A chimney stands on one side only.
        let mut even: Vec<i32> = (0..len).map(|i| roof[i].min(roof[len - 1 - i])).collect();
        // A slanted wall crosses the slope unevenly: a block's dip is still a gable.
        let mut dip = 0;
        for i in 1..=len / 2 {
            dip = dip.max(even[i - 1] - even[i]);
            even[i] = even[i].max(even[i - 1]);
            even[len - 1 - i] = even[i];
        }
        let peak = even[len / 2];
        if dip > 1 || peak < even[0] + 2 {
            continue;
        }
        let step = (peak - even[0] + 2) / 3;
        let tops: Vec<i32> = even
            .iter()
            .map(|&y| {
                if curved {
                    y + 1
                } else {
                    // Few level steps, each over the highest roof under it.
                    even[0] + (y - even[0] + step - 1) / step * step + 1
                }
            })
            .collect();
        let wall = plain_stone(config.wall_block);
        cap_gable(
            editor,
            &cells,
            &tops,
            wall,
            config.trim_block,
            curved,
            |i| even[i] - 1,
        );
    }
}

/// Panels in the sunny slope of a pitched roof, flush with its covering; in warm countries the
/// heater's tank lies over them.
fn lay_panels(editor: &mut WorldEditor, site: &Site) {
    let config = site.config;
    let base = config.start_y_offset + config.building_height + config.abs_terrain_offset + 1;
    // Half-block level and height of a slope cell in stairs or slabs.
    let mut slope: FnvHashMap<(i32, i32), (i32, i32)> = FnvHashMap::default();
    for &(x, z) in site.floor {
        let Some(y) = editor.highest_block_between(x, z, base, base + 16) else {
            continue;
        };
        let Some(block) = editor.get_block_absolute(x, y, z) else {
            continue;
        };
        let bottom = editor
            .block_properties_absolute(x, y, z)
            .and_then(|p| match p {
                fastnbt::Value::Compound(mut c) => c.remove("type"),
                _ => None,
            })
            .is_none_or(|t| t == fastnbt::Value::String("bottom".into()));
        if block.name().ends_with("_stairs") {
            slope.insert((x, z), (2 * y + 1, y));
        } else if block.name().ends_with("_slab") {
            slope.insert((x, z), (2 * y + i32::from(!bottom), y));
        }
    }
    let lat = editor.geo_anchor().0;
    let north: i32 = if lat >= 0.0 { -1 } else { 1 };
    let len = multiply_scale(3 + (config.style_seed % 3) as i32, site.scale).max(2);
    // Uphill away from the sun, else a slope to the east or west.
    for (ux, uz) in [(0i32, north), (1, 0), (-1, 0)] {
        let (ax, az) = (uz.abs(), ux.abs());
        let rows = 2;
        let patch = |x: i32, z: i32| -> Option<Vec<(i32, i32)>> {
            // A cell of plain slope all round, for a rim of tile.
            let at = |i: i32, k: i32| slope.get(&(x + ax * i + ux * k, z + az * i + uz * k));
            let first = at(0, 0)?.0;
            let step = at(0, 1)?.0 - first;
            let even = (1..=2).contains(&step)
                && (-1..=len).all(|i| {
                    (-1..=rows).all(|k| at(i, k).is_some_and(|l| l.0 == first + step * k))
                });
            even.then(|| {
                (0..rows)
                    .flat_map(|k| (0..len).map(move |i| (x + ax * i + ux * k, z + az * i + uz * k)))
                    .collect()
            })
        };
        // The highest place, then the first.
        let best = site
            .floor
            .iter()
            .filter_map(|&(x, z)| Some((slope.get(&(x, z))?.0, (x, z), patch(x, z)?)))
            .max_by_key(|&(l, (x, z), _)| (l, -x, -z));
        let Some((_, _, cells)) = best else { continue };
        crate::element_processing::buildings::roof_details::tally("solar", cells[0].0, cells[0].1);
        for &(x, z) in &cells {
            let y = slope[&(x, z)].1;
            let props = editor.block_properties_absolute(x, y, z);
            let stairs = editor
                .get_block_absolute(x, y, z)
                .is_some_and(|b| b.name().ends_with("_stairs"));
            let panel = if stairs {
                DEEPSLATE_TILE_STAIRS
            } else {
                DEEPSLATE_TILE_SLAB
            };
            let panel = BlockWithProperties::new(panel, props);
            editor.set_block_with_properties_absolute(panel, x, y, z, None, Some(&[]));
        }
        if lat.abs() <= HEATER_LATITUDE {
            for &(x, z) in &cells[cells.len() - len as usize..][..2] {
                let y = slope[&(x, z)].1 + 1;
                place_props(editor, bottom_slab(SMOOTH_QUARTZ_SLAB), x, y, z);
            }
        }
        return;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coordinate_system::cartesian::XZBBox;
    use crate::element_processing::building_test_support::{rect_way, test_editor};

    const WALLS: i32 = 6;

    fn plain() -> Wants {
        Wants {
            country: "pe",
            place: Place::Suburb,
            usage: Use::House,
            stair_head: false,
            tank: false,
            solar: false,
            terrace: false,
            rebar: false,
            slab_eave: false,
            parapet: None,
        }
    }

    fn cells() -> Vec<(i32, i32)> {
        (10..=22)
            .flat_map(|x| (10..=20).map(move |z| (x, z)))
            .collect()
    }

    /// A flat-roofed house of 13 by 11 blocks with a parapet, dressed as `wants` says; `foreign`
    /// is a neighbour's cell. Every block over the roof slab or outside the walls.
    fn dressed(wants: &Wants, parapet: bool, seed: u64) -> HashMap<(i32, i32, i32), Block> {
        let xz = XZBBox::rect_from_xz_lengths(40.0, 40.0).unwrap();
        let mut editor = test_editor(&xz);
        let way = rect_way(seed, 10, 10, 22, 20, &[("building", "house")]);
        let mut config = super::super::super::style_tests::test_config(WALLS, false, false);
        config.floor_cycle = 3;
        config.style_seed = seed;
        config.has_parapet = parapet;
        let cells = cells();
        let top = WALLS + 1;
        for &(x, z) in &cells {
            editor.set_block_absolute(SMOOTH_STONE, x, top, z, None, None);
        }
        let mut facade = FacadePlan::empty();
        facade.segments = (0..4).map(|_| None).collect();
        facade.front_segment = Some(0);
        let coping = ParapetCap::Coping(SMOOTH_STONE_SLAB);
        generate_parapet(&mut editor, &way, &config, &cells, &facade, coping);
        let mut deck = RoofDeck::new(&cells, top).unwrap();
        let brief = RooftopBrief {
            region: config.region,
            materials: config.materials,
            category: config.category,
            era: config.era,
            height: WALLS,
            floor_cycle: 3,
            wall: BRICK,
            scale: 1.0,
            seed,
            residential: true,
            whole_building: true,
            sparse: true,
            green: false,
            car_deck: false,
            whole: None,
            own_water: true,
            own_solar: true,
        };
        lay_plant(&mut editor, &mut deck, &brief, &config, &facade, wants);
        let none = CoordinateBitmap::new_empty();
        let mut footprints = CoordinateBitmap::new(&xz);
        footprints.set(23, 15);
        let own: FnvHashSet<(i32, i32)> = cells.iter().copied().collect();
        let site = Site {
            element: &way,
            outline: &way,
            config: &config,
            facade: &facade,
            passages: &none,
            road_mask: &none,
            footprints: &footprints,
            own_cells: &own,
            floor: &cells,
            entrances: &[],
            roof_type: RoofType::Flat,
            scale: 1.0,
        };
        dress_rim(&mut editor, &site, wants, &ring_of(&way.nodes));
        let mut out = HashMap::new();
        for x in 0..40 {
            for z in 0..40 {
                for y in 0..30 {
                    if let Some(b) = editor.get_block_absolute(x, y, z) {
                        if b != AIR && !(own.contains(&(x, z)) && y <= top) {
                            out.insert((x, y, z), b);
                        }
                    }
                }
            }
        }
        out
    }

    #[test]
    fn nothing_leaves_the_outline_but_the_slab_eave() {
        let all = Wants {
            stair_head: true,
            tank: true,
            solar: true,
            terrace: true,
            rebar: true,
            ..plain()
        };
        for seed in 1..40 {
            for word in [
                "plain",
                "balustrade",
                "pierced",
                "crenellated",
                "corner_horns",
                "stepped_gable",
                "curved_gable",
            ] {
                let world = dressed(
                    &Wants {
                        parapet: Some(word),
                        ..all
                    },
                    true,
                    seed,
                );
                assert!(world
                    .keys()
                    .all(|&(x, _, z)| (10..=22).contains(&x) && (10..=20).contains(&z)));
            }
            let world = dressed(
                &Wants {
                    slab_eave: true,
                    ..plain()
                },
                false,
                seed,
            );
            let out: Vec<_> = world
                .keys()
                .filter(|&&(x, _, z)| !(10..=22).contains(&x) || !(10..=20).contains(&z))
                .collect();
            assert_eq!(
                out.len(),
                2 * (13 + 11) + 4 - 1,
                "one ring but the neighbour's cell"
            );
            assert!(!world.contains_key(&(23, WALLS + 1, 15)));
        }
    }

    #[test]
    fn each_thing_stands_on_the_roof() {
        let y = WALLS + 2;
        let has = |wants: Wants, block: Block| {
            (1..20).all(|seed| dressed(&wants, true, seed).values().any(|&b| b == block))
        };
        assert!(
            has(
                Wants {
                    solar: true,
                    ..plain()
                },
                DAYLIGHT_DETECTOR
            ),
            "54 degrees north"
        );
        assert!(has(
            Wants {
                rebar: true,
                ..plain()
            },
            IRON_BARS
        ));
        for seed in 1..20 {
            let tank = Wants {
                tank: true,
                ..plain()
            };
            let world = dressed(&tank, true, seed);
            assert!(world
                .values()
                .any(|&b| b == BLACK_CONCRETE || b == BLUE_CONCRETE));
            // A tank with a stair head stands on it.
            let world = dressed(
                &Wants {
                    stair_head: true,
                    ..tank
                },
                true,
                seed,
            );
            let high = world
                .iter()
                .find(|(_, &b)| b == BLACK_CONCRETE || b == BLUE_CONCRETE)
                .unwrap();
            assert!(high.0 .1 >= y + 3, "{high:?}");
            let bare = dressed(&plain(), true, seed);
            assert!(bare.values().all(|&b| b == BRICK || b == SMOOTH_STONE_SLAB));
        }
    }

    /// Blocks over a flat roof of 60 by 60 with everything a kit may ask for, `held` cells kept
    /// for a crown; the engine's own plant follows.
    fn planted(usage: Use, held: &[(i32, i32)], seed: u64) -> HashMap<(i32, i32, i32), Block> {
        let xz = XZBBox::rect_from_xz_lengths(80.0, 80.0).unwrap();
        let mut editor = test_editor(&xz);
        let mut config = super::super::super::style_tests::test_config(WALLS, false, false);
        config.floor_cycle = 3;
        config.style_seed = seed;
        let cells: Vec<(i32, i32)> = (10..70)
            .flat_map(|x| (10..70).map(move |z| (x, z)))
            .collect();
        let mut deck = RoofDeck::new(&cells, WALLS + 1).unwrap();
        deck.reserve_cells(held.iter().copied());
        let brief = RooftopBrief {
            region: config.region,
            materials: config.materials,
            category: config.category,
            era: config.era,
            height: WALLS,
            floor_cycle: 3,
            wall: BRICK,
            scale: 1.0,
            seed,
            residential: true,
            whole_building: true,
            sparse: false,
            green: false,
            car_deck: false,
            whole: None,
            own_water: true,
            own_solar: true,
        };
        let wants = Wants {
            usage,
            stair_head: true,
            tank: true,
            solar: true,
            terrace: true,
            ..plain()
        };
        let facade = FacadePlan::empty();
        lay_plant(&mut editor, &mut deck, &brief, &config, &facade, &wants);
        crate::element_processing::rooftops::fit_out_roof(&mut editor, &mut deck, &brief);
        let mut out = HashMap::new();
        for &(x, z) in &cells {
            for y in WALLS + 2..WALLS + 20 {
                if let Some(b) = editor.get_block_absolute(x, y, z).filter(|&b| b != AIR) {
                    out.insert((x, y, z), b);
                }
            }
        }
        out
    }

    #[test]
    fn a_crown_keeps_its_cells() {
        let held: Vec<(i32, i32)> = (25..50)
            .flat_map(|x| (25..50).map(move |z| (x, z)))
            .collect();
        for seed in 1..30 {
            let world = planted(Use::Flats, &held, seed);
            assert!(world.len() > 20);
            for (x, y, z) in world.keys() {
                assert!(!held.contains(&(*x, *z)), "{seed}: {:?}", (x, y, z));
            }
        }
    }

    #[test]
    fn a_large_roof_has_a_few_lines_and_rows() {
        let count = |world: &HashMap<_, Block>, ends: &str| {
            world.values().filter(|b| b.name().ends_with(ends)).count()
        };
        assert_eq!([90, 200, 40_000].map(washing_lines), [1, 2, MOST_LINES]);
        for seed in 1..30 {
            let flats = planted(Use::Flats, &[], seed);
            // The engine's fans carry the same block as a grille, a block higher.
            let panels = flats
                .iter()
                .filter(|(&(_, y, _), &b)| y == WALLS + 2 && b == DAYLIGHT_DETECTOR)
                .count();
            assert!((1..=3 * 8).contains(&panels), "{panels}");
            assert!(count(&flats, "spruce_stairs") > 0);
            let shop = planted(Use::Shop, &[], seed);
            assert_eq!(
                count(&shop, "spruce_stairs"),
                0,
                "nobody lives on a shop's roof"
            );
        }
    }

    #[test]
    fn only_a_low_house_waits_for_its_next_storey() {
        let rebar = Wants {
            rebar: true,
            ..plain()
        };
        let world = dressed(&rebar, true, 3);
        let coping = |w: &HashMap<_, Block>| w.values().any(|&b| b == SMOOTH_STONE_SLAB);
        assert!(!coping(&world), "no coping under the posts");
        let flats = Wants {
            usage: Use::Flats,
            ..rebar
        };
        assert_eq!(
            dressed(&flats, true, 3),
            dressed(
                &Wants {
                    rebar: false,
                    ..flats
                },
                true,
                3
            )
        );
    }

    #[test]
    fn parapets_take_their_shapes() {
        let world = |word| {
            dressed(
                &Wants {
                    parapet: Some(word),
                    ..plain()
                },
                true,
                7,
            )
        };
        let y = WALLS + 2;
        assert_eq!(world("balustrade").get(&(12, y, 10)), Some(&ANDESITE_WALL));
        assert_eq!(world("pierced").get(&(12, y, 10)), Some(&BRICK_WALL));
        let horns = world("corner_horns");
        for corner in [(10, 10), (22, 10), (22, 20), (10, 20)] {
            assert_eq!(horns.get(&(corner.0, y + 2, corner.1)), Some(&BRICK_WALL));
        }
        assert_eq!(horns.get(&(15, y + 1, 10)), None);
        let teeth = world("crenellated");
        assert_eq!(teeth.get(&(12, y + 1, 10)), Some(&BRICK));
        assert_eq!(teeth.get(&(13, y + 1, 10)), None);
        // The front rises to its middle, the back stays level.
        let front = world("stepped_gable");
        assert_eq!(front.get(&(16, y + 3, 10)), Some(&BRICK));
        assert_eq!(front.get(&(16, y + 1, 20)).filter(|&&b| b == BRICK), None);
    }

    #[test]
    fn a_mapped_roof_and_a_part_are_left_alone() {
        let tags = HashMap::from([(TAG.to_string(), "0 0 0 0".to_string())]);
        let mut config = super::super::super::style_tests::test_config(WALLS, false, false);
        config.regional = of(&tags, 3);
        let way = |tags: &[(&str, &str)]| rect_way(1, 10, 10, 22, 20, tags);
        assert!(unmapped(&config, &way(&[("building", "house")])).is_some());
        for tag in [("roof:shape", "gabled"), ("building:part", "yes")] {
            let way = way(&[("building", "house"), tag]);
            assert!(unmapped(&config, &way).is_none(), "{tag:?}");
            assert_eq!(dormers(&config, &way, RoofType::Gabled), None);
        }
        config.condition = BuildingCondition::Ruined;
        assert!(unmapped(&config, &way(&[("building", "house")])).is_none());
    }

    #[test]
    fn a_slanted_gable_is_raised_in_steps() {
        let xz = XZBBox::rect_from_xz_lengths(40.0, 40.0).unwrap();
        for (a, b) in [((10, 10), (18, 10)), ((10, 10), (17, 14))] {
            let mut editor = test_editor(&xz);
            let cells: Vec<(i32, i32)> = bresenham_line(a.0, 0, a.1, b.0, 0, b.1)
                .into_iter()
                .map(|(x, _, z)| (x, z))
                .collect();
            let len = cells.len() as i32;
            let tops: Vec<i32> = (0..len).map(|i| 9 + front_rise(i, len)).collect();
            cap_gable(
                &mut editor,
                &cells,
                &tops,
                BRICK,
                SMOOTH_STONE,
                false,
                |_| 8,
            );
            for (i, &(x, z)) in cells.iter().enumerate() {
                assert_eq!(editor.get_block_absolute(x, tops[i], z), Some(BRICK));
                let cap = editor.get_block_absolute(x, tops[i] + 1, z);
                assert_eq!(cap, Some(slab_true_colour(SMOOTH_STONE)));
            }
        }
    }

    /// Copenhagen, Helsinki, Vienna: whole quarters of undated town blocks had gone flat.
    #[test]
    fn an_undated_block_of_a_pitched_town_is_pitched() {
        let flat = |dated, height| {
            let ctx = RoofContext {
                materials: MaterialRegion::Central,
                dated,
                ..RoofContext::default()
            };
            let looks =
                (0..50).map(|s| Regional::new(0, Place::InnerCity, Age::To1990, Use::Flats, s));
            let kind = BuildingCategory::Residential;
            let built = looks.map(|l| shape(Some(l), kind, height, 2000, 30.0, &ctx));
            built
                .filter(|b| matches!(b, Some((RoofType::Flat, _))))
                .count()
        };
        assert_eq!(flat(false, 20), 0);
        assert_eq!(flat(true, 20), 50);
        assert_eq!(flat(false, 26), 50);
    }

    /// Alberobello: a house wide enough for rooms has a cone to each, a hut one of its own.
    #[test]
    fn a_large_house_has_a_flock_of_cones() {
        let xz = XZBBox::rect_from_xz_lengths(60.0, 60.0).unwrap();
        let peaks = |w: i32, d: i32| {
            let mut editor = test_editor(&xz);
            let cells: Vec<_> = (10..10 + w)
                .flat_map(|x| (10..10 + d).map(move |z| (x, z)))
                .collect();
            let config = RoofConfig::from_roof_area(&cells, 1, 0, 3, COBBLESTONE, 0);
            if !cones(&mut editor, &cells, &config) {
                return 0;
            }
            let top = |x: i32, z: i32| {
                let solid = |y: &i32| {
                    editor
                        .get_block_absolute(x, *y, z)
                        .is_some_and(|b| b != AIR)
                };
                (1..30).rev().find(solid).unwrap_or(0)
            };
            let peak = |&&(x, z): &&(i32, i32)| {
                let around = ROOF_SIDES.map(|(dx, dz)| top(x + dx, z + dz));
                around.iter().all(|&t| t < top(x, z))
            };
            cells.iter().filter(peak).count()
        };
        assert_eq!(peaks(8, 8), 0);
        let (small, large) = (peaks(9, 16), peaks(18, 18));
        assert!(small >= 2 && large > small, "{small} {large}");
    }

    #[test]
    fn a_village_keeps_to_its_clay() {
        let new = [
            (RED_NETHER_BRICKS, 26),
            (NETHER_BRICK, 24),
            (TERRACOTTA, 20),
            (POLISHED_DEEPSLATE, 12),
        ];
        let old = [(BRICK, 38), (TERRACOTTA, 34), (MUD_BRICKS, 28)];
        let village = tiles(&new, Some(&old));
        assert_eq!(village[..3], old);
        assert_eq!(village[3..], [(POLISHED_ANDESITE, 4)]);
        let suburb = tiles(&new, None);
        assert!(!suburb
            .iter()
            .any(|p| [RED_NETHER_BRICKS, NETHER_BRICK].contains(&p.0)));
        assert_eq!(tiles(&[(NETHER_BRICK, 9)], None), [(DARK_OAK_PLANKS, 9)]);
        // Painted sheet, with no clay beside it, keeps its red; a slate village its slate.
        let sheet = [(POLISHED_ANDESITE, 70), (RED_NETHER_BRICKS, 30)];
        assert_eq!(tiles(&sheet, Some(&sheet)), sheet);
    }

    /// Old streets of tall houses keep their kit's roofs; blocks of flats of today are flat, and
    /// in Japan old ones too.
    #[test]
    #[ignore = "needs the full table: ARNIS_REGIONAL_KITS=assets/regional/kits.bin"]
    fn an_old_city_keeps_its_roofs() {
        use crate::regional_style::style_at;
        let at = |(lat, lon): (f64, f64), materials, place, age, height| {
            // Of the roofs the kit pitches, how many are built flat.
            let (mut pitched, mut flat) = (0, 0);
            let Some(style) = style_at(lat, lon) else {
                return (pitched, flat);
            };
            let ctx = RoofContext {
                materials,
                ..RoofContext::default()
            };
            for seed in 0..200 {
                let look = Regional::new(style, place, age, Use::Flats, seed);
                if look.word(Field::RoofShape) == Some("flat") {
                    continue;
                }
                let category = if height > 28 {
                    BuildingCategory::TallBuilding
                } else {
                    BuildingCategory::Residential
                };
                let built = shape(Some(look), category, height, 300, 10.0, &ctx);
                pitched += 1;
                flat += i32::from(built.is_some_and(|b| b.0 == RoofType::Flat));
            }
            (pitched, flat)
        };
        for city in [
            (48.874, 2.34),
            (48.208, 16.372),
            (47.5, 19.055),
            (50.083, 14.425),
            (52.53, 13.41),
            (40.42, -3.70),
            (45.466, 9.19),
            (59.335, 18.06),
            (55.68, 12.575),
            (52.23, 21.01),
            (59.93, 30.33),
            (44.435, 26.1),
        ] {
            for age in [Age::Pre1900, Age::To1945] {
                for height in [20, 25, 32] {
                    for place in [Place::OldTown, Place::InnerCity] {
                        let materials = MaterialRegion::at(city.0, city.1);
                        assert_eq!(at(city, materials, place, age, height).1, 0, "{city:?}");
                    }
                }
            }
        }
        let budapest = |materials, age| at((47.5, 19.055), materials, Place::InnerCity, age, 22);
        for (materials, age) in [
            (MaterialRegion::Other, Age::To1990),
            (MaterialRegion::Japan, Age::Pre1900),
        ] {
            let (pitched, flat) = budapest(materials, age);
            assert!(pitched > 0 && flat == pitched, "{flat} of {pitched}");
        }
    }

    #[test]
    #[ignore = "needs the full table: ARNIS_REGIONAL_KITS=assets/regional/kits.bin"]
    fn a_rule_for_towers_roofs_them() {
        let ctx = RoofContext::default();
        let built = |look, height| {
            shape(
                Some(look),
                BuildingCategory::TallBuilding,
                height,
                300,
                10.0,
                &ctx,
            )
            .map(|b| b.0)
        };
        let mut towers = 0;
        for style in (0..2000).take_while(|&s| !crate::regional_style::style_name(s).is_empty()) {
            for (place, seed) in [Place::InnerCity, Place::Estate, Place::Suburb]
                .into_iter()
                .flat_map(|p| (0..40).map(move |seed| (p, seed)))
            {
                let look = Regional::new(style, place, Age::Since1990, Use::Flats, seed);
                if look.word(Field::RoofShape).is_none_or(|w| w == "flat") {
                    continue;
                }
                match look.rule_storeys(Field::RoofShape) {
                    Some((5.., most)) => {
                        assert!(built(look, 3 * most).is_some_and(|r| r != RoofType::Flat));
                        towers += 1;
                    }
                    // The rule holds the low houses of the quarter too.
                    _ if look.rule_scope(Field::RoofShape)
                        == (1 << place as u8, u8::MAX, u8::MAX)
                        && place != Place::Estate =>
                    {
                        assert_eq!(built(look, 24), Some(RoofType::Flat));
                    }
                    _ => {}
                }
            }
        }
        assert!(towers > 0);
    }

    #[test]
    fn a_front_rises_evenly_to_its_middle() {
        for len in 5..30 {
            let rows: Vec<i32> = (0..len).map(|i| front_rise(i, len)).collect();
            assert_eq!(rows[0], 0);
            assert!(rows.iter().eq(rows.iter().rev()), "{rows:?}");
            assert!(rows.windows(2).all(|w| (w[0] - w[1]).abs() <= 1));
            assert!(rows[len as usize / 2] >= 2, "{rows:?}");
        }
    }

    #[test]
    fn a_cottage_keeps_its_pitch() {
        let cells = cells();
        assert_eq!(rise_for("low", &cells, 3, 1.0), None);
        assert_eq!(rise_for("mid", &cells, 4, 1.0), Some(5));
        assert_eq!(rise_for("steep", &cells, 5, 1.0), Some(8));
        let hall: Vec<(i32, i32)> = (0..40).flat_map(|x| (0..40).map(move |z| (x, z))).collect();
        assert_eq!(rise_for("mid", &hall, 12, 1.0), None);
    }

    #[test]
    #[ignore = "needs the full table: ARNIS_REGIONAL_KITS=assets/regional/kits.bin"]
    fn a_wide_block_is_flat_unless_its_rule_means_blocks() {
        use crate::regional_style::style_at;
        // Flat ones among 200 buildings the kit pitches, 24 m wide.
        let flat = |at: (f64, f64), place, age, usage, height| {
            let ctx = RoofContext {
                materials: MaterialRegion::at(at.0, at.1),
                ..RoofContext::default()
            };
            let looks = (0..200)
                .map(|seed| Regional::new(style_at(at.0, at.1).unwrap(), place, age, usage, seed))
                .filter(|l| l.word(Field::RoofShape) != Some("flat"));
            let built: Vec<_> = looks
                .map(|l| {
                    let kind = BuildingCategory::Commercial;
                    shape(Some(l), kind, height, 800, 24.0, &ctx).map(|b| b.0)
                })
                .collect();
            assert!(!built.is_empty());
            let flat = built.iter().filter(|b| **b == Some(RoofType::Flat)).count();
            100 * flat / built.len()
        };
        let (accra, houston, addis) = ((5.6, -0.2), (29.75, -95.4), (8.97, 38.70));
        let (vienna, iasi) = ((48.208, 16.372), (47.16, 27.59));
        // A rule for estates of low houses, and the kit's own base, which is houses.
        assert_eq!(
            flat(accra, Place::Estate, Age::Since1990, Use::Flats, 17),
            100
        );
        assert_eq!(flat(accra, Place::Suburb, Age::To1945, Use::Flats, 17), 100);
        assert_eq!(
            flat(houston, Place::Suburb, Age::Since1990, Use::Shop, 9),
            100
        );
        // Rules for quarters of blocks.
        assert_eq!(
            flat(addis, Place::Estate, Age::Since1990, Use::Flats, 20),
            0
        );
        assert_eq!(flat(iasi, Place::Estate, Age::To1990, Use::Flats, 17), 100);
        assert_eq!(
            flat(vienna, Place::InnerCity, Age::Pre1900, Use::Flats, 21),
            0
        );
        assert_eq!(
            flat(vienna, Place::InnerCity, Age::To1990, Use::Flats, 16),
            0
        );
    }

    #[test]
    fn a_wide_roof_is_no_hill() {
        let look = |age: u8| {
            let tags = HashMap::from([(TAG.to_string(), format!("0 2 {age} 1"))]);
            of(&tags, 3)
        };
        let kind = BuildingCategory::Residential;
        let (house, block) = (
            rect_way(1, 0, 0, 24, 11, &[("building", "yes")]),
            rect_way(1, 0, 0, 40, 30, &[("building", "yes")]),
        );
        let most = |way, walls| most_rise(look(3), kind, way, walls, 1.0);
        assert_eq!(most(&house, 14), None);
        assert_eq!(most_rise(look(0), kind, &block, 18, 1.0), None);
        assert_eq!((most(&block, 6), most(&block, 18)), (Some(4), Some(6)));
        assert_eq!(low_pitch(look(3), kind, &block, 6, 1.0), Some(true));

        let mut config = super::super::super::style_tests::test_config(WALLS, false, false);
        config.regional = look(3);
        config.category = kind;
        config.building_height = 14;
        let cells: Vec<_> = (0..=40)
            .flat_map(|x| (0..=30).map(move |z| (x, z)))
            .collect();
        let trim = RoofTrim::default();
        let dressed = dress(&config, &block, RoofType::Hipped, &cells, None, 1.0, trim);
        assert_eq!((dressed.most_rise, dressed.attic), (Some(4), Some(4)));
    }

    #[test]
    fn roofs_follow_the_weights_and_share_only_a_shade() {
        let pool = [
            (POLISHED_ANDESITE, 70),
            (DEEPSLATE_TILES, 10),
            (BRICK, 10),
            (TERRACOTTA, 10),
        ];
        let (mut all, mut clay) = (HashMap::new(), 0);
        for quarter in 0..400 {
            let roofs: Vec<_> = (0..50)
                .map(|n| {
                    let mut own = element_rng(quarter * 50 + n + 1);
                    covering(&pool, &mut element_rng(quarter ^ 0xABCD), &mut own)
                })
                .collect();
            let count = |b: Block| roofs.iter().filter(|r| **r == b).count();
            clay += count(BRICK).max(count(TERRACOTTA));
            for (block, _) in pool {
                *all.entry(block).or_insert(0) += count(block);
            }
        }
        for (block, weight) in pool {
            let share = 100.0 * all[&block] as f64 / 20_000.0;
            assert!(
                (share - f64::from(weight)).abs() < 2.0,
                "{share} of {weight}"
            );
        }
        // In each quarter one of the two clays leads by more than chance.
        assert!(clay * 100 > 65 * (all[&BRICK] + all[&TERRACOTTA]));
        assert!(!tiles(
            &[(ORANGE_TERRACOTTA, 90), (BRICK, 10)],
            Some(&[(ORANGE_TERRACOTTA, 1)])
        )
        .iter()
        .all(|t| t.0 != ORANGE_TERRACOTTA));
    }

    #[test]
    #[ignore = "needs the full table: ARNIS_REGIONAL_KITS=assets/regional/kits.bin"]
    fn a_slab_is_no_old_house() {
        use crate::regional_style::style_at;
        let built = |at: (f64, f64), dated, place, age, height, cells, width| -> Vec<bool> {
            let ctx = RoofContext {
                materials: MaterialRegion::at(at.0, at.1),
                dated,
                ..RoofContext::default()
            };
            (0..300)
                .map(|seed| {
                    Regional::new(style_at(at.0, at.1).unwrap(), place, age, Use::Flats, seed)
                })
                .filter(|l| l.word(Field::RoofShape) != Some("flat"))
                .map(|l| {
                    let kind = BuildingCategory::Residential;
                    let roof = shape(Some(l), kind, height, cells, width, &ctx).map(|b| b.0);
                    roof == Some(RoofType::Flat)
                })
                .collect()
        };
        // Four storeys in a town whose houses have two, with and without a date.
        let iasi = |dated, age, height, cells| {
            let at = (47.16, 27.59);
            built(at, dated, Place::Suburb, age, height, cells, 11.0)
        };
        for age in [Age::Pre1900, Age::To1990] {
            assert!(!iasi(false, age, 14, 478).is_empty());
            assert!(iasi(false, age, 14, 478).iter().all(|flat| *flat));
            assert!(iasi(false, age, 8, 478).iter().all(|flat| !flat));
            assert!(iasi(false, age, 14, 120).iter().all(|flat| !flat));
        }
        assert!(iasi(true, Age::Pre1900, 14, 478).iter().all(|flat| !flat));
        // Flats of nearly a hundred metres in Craiova, whose estates have some sloping roofs, and
        // short blocks of the same rule.
        let estate =
            |at, height, cells| built(at, false, Place::Estate, Age::To1990, height, cells, 9.0);
        let craiova = (44.32, 23.8);
        assert!(!estate(craiova, 14, 864).is_empty());
        assert!(estate(craiova, 14, 864).iter().all(|flat| *flat));
        assert!(estate(craiova, 14, 300).iter().all(|flat| *flat));
        assert!(estate(craiova, 14, 200).iter().all(|flat| !flat));
        // Panel blocks: Craiova, Bucharest, Berlin, Warsaw, Stockholm, Moscow, Sofia, Seoul.
        for at in [
            craiova,
            (44.4176, 26.0262),
            (52.54, 13.55),
            (52.15, 21.05),
            (59.28, 18.08),
            (55.66, 37.5),
            (42.65, 23.38),
            (37.55, 127.05),
        ] {
            assert!(estate(at, 17, 200).iter().all(|flat| *flat), "{at:?}");
        }
        // In a Saxon town a block round a court is an old house, a slab is not.
        let brasov = |width| {
            let at = (45.6412, 25.593);
            let kind = (Place::Estate, Age::To1990);
            built(at, false, kind.0, kind.1, 17, 747, width)
        };
        assert!(!brasov(28.0).is_empty() && brasov(28.0).iter().all(|flat| !flat));
        assert!(brasov(11.0).iter().all(|flat| *flat));
        // A long block in an old town keeps a tile roof unless the map dates it to our days.
        let sibiu = |dated| {
            let at = (45.797, 24.1528);
            built(at, dated, Place::OldTown, Age::To1990, 14, 1900, 18.0)
        };
        assert!(!sibiu(false).is_empty() && sibiu(false).iter().all(|flat| !flat));
        assert!(sibiu(true).iter().all(|flat| *flat));
        // Forty metres long, and a house, by the list for houses.
        let accra = |height, cells, width| {
            let at = (5.6, -0.2);
            built(
                at,
                false,
                Place::InnerCity,
                Age::Since1990,
                height,
                cells,
                width,
            )
        };
        assert!(!accra(9, 395, 8.0).is_empty() && accra(9, 395, 8.0).iter().all(|flat| *flat));
        assert!(accra(6, 150, 9.0).iter().all(|flat| !flat));
    }

    #[test]
    #[ignore = "needs the full table: ARNIS_REGIONAL_KITS=assets/regional/kits.bin"]
    fn sloping_roofs_are_cut_from_blocks_with_stairs() {
        use crate::regional_style::style_at;
        for at in [
            (45.797, 24.1528),
            (41.9, 12.5),
            (39.9, 116.4),
            (-33.9, 151.2),
        ] {
            for place in [Place::OldTown, Place::Suburb, Place::Village] {
                let look = Regional::new(
                    style_at(at.0, at.1).unwrap(),
                    place,
                    Age::To1990,
                    Use::House,
                    1,
                );
                let pool = pool(Some(look), BuildingCategory::House, 90.0).unwrap_or_default();
                for (block, _) in pool {
                    assert!(
                        !block.name().ends_with("terracotta"),
                        "{at:?} {}",
                        block.name()
                    );
                }
            }
        }
        for clay in [
            TERRACOTTA,
            RED_TERRACOTTA,
            BROWN_TERRACOTTA,
            ORANGE_TERRACOTTA,
            CINNABAR_BRICKS,
        ] {
            let tile = cut_for_slopes(clay);
            assert_ne!(tile, CINNABAR_BRICKS);
            assert_eq!(full_block_like_its_stairs(tile, true), tile);
        }
    }

    #[test]
    fn a_sheet_roof_does_not_come_out_white() {
        for pale in [POLISHED_DIORITE, crate::block_definitions::CLAY] {
            assert_eq!(cut_for_slopes(pale), POLISHED_ANDESITE);
        }
        assert_eq!(cut_for_slopes(WHITE_CONCRETE), WHITE_CONCRETE);
    }

    /// The towers of a town wall lost their tiles to the flat share of a kit made for houses.
    #[test]
    fn a_tower_of_the_town_wall_keeps_its_roof() {
        use super::super::super::{
            element_rng, BuildingStyle, BuildingStylePreset, Climate, DetailTier,
        };
        let tags = [
            ("building", "yes"),
            ("man_made", "tower"),
            ("tower:type", "defensive"),
        ];
        let roof = |materials: MaterialRegion, seed: u64| {
            let look = Regional::new(0, Place::OldTown, Age::Pre1900, Use::Civic, seed);
            let category = BuildingCategory::Historic;
            BuildingStyle::resolve(
                &BuildingStylePreset::for_category(category),
                &rect_way(seed, 0, 0, 7, 6, &tags),
                "yes",
                category,
                ArchEra::HistoricOrnate,
                Climate::Temperate,
                DetailTier::Standard,
                13,
                true,
                56,
                seed,
                RoofContext {
                    region: BuildingRegion::Europe,
                    materials,
                    regional: Some(look),
                    ..RoofContext::default()
                },
                &mut element_rng(seed),
            )
            .roof_type
        };
        for seed in 0..60 {
            for region in [MaterialRegion::Central, MaterialRegion::BrickNorth] {
                assert_eq!(roof(region, seed), RoofType::Pyramidal, "{seed}");
            }
        }
    }

    #[test]
    fn a_court_between_wings_stays_open() {
        let strip = |x0: i32, x1: i32, slant: i32| -> Vec<(i32, i32)> {
            (0..30)
                .flat_map(|z| (x0..x1).map(move |x| (x + z * slant, z)))
                .collect()
        };
        for slant in [0, 1] {
            for (gap, eaves) in [(1, false), (3, false), (5, false), (11, true)] {
                let cells = FnvHashSet::from_iter(strip(0, 8, slant));
                let other = FnvHashSet::from_iter(strip(8 + gap, 16 + gap, slant));
                let mut blocked = FnvHashSet::default();
                open_courts(&cells, &mut blocked, |c| other.contains(&c), |_| false);
                let beside = (8 + 15 * slant, 15);
                assert_eq!(
                    !blocked.contains(&beside),
                    eaves,
                    "{gap} wide, slant {slant}"
                );
            }
        }
    }

    /// A building over the closed ring of `corners`, with the tags of `more`.
    fn ring(id: u64, corners: &[(i32, i32)], more: &[(&str, &str)]) -> ProcessedWay {
        let mut way = rect_way(id, 0, 0, 1, 1, &[("building", "residential")]);
        let more = more.iter().map(|(k, v)| (k.to_string(), v.to_string()));
        way.tags.extend(more);
        let node = way.nodes[0].clone();
        way.nodes = corners
            .iter()
            .chain(&corners[..1])
            .enumerate()
            .map(|(i, &(x, z))| ProcessedNode {
                id: id * 100 + (i % corners.len()) as u64,
                x,
                z,
                ..node.clone()
            })
            .collect();
        way
    }

    /// The blocks of `ways` built together at `(lat, lon)`, in 60 by 60 cells and rows 1 to 60.
    fn town(
        ways: &[ProcessedWay],
        (lat, lon): (f64, f64),
        on: bool,
    ) -> HashMap<(i32, i32, i32), Block> {
        use super::super::super::{
            generate_buildings, no_inset_plan, no_neighbour_heights, no_party_tops, no_row_runs,
            BuildingContext,
        };
        use crate::coordinate_system::geographic::LLBBox;
        use crate::element_processing::building_test_support::{flat_ground_args, test_editor_at};
        use crate::regional_style::RegionalStyle;
        let xz = XZBBox::rect_from_xz_lengths(60.0, 60.0).unwrap();
        let place = LLBBox::new(lat, lon, lat + 0.0005, lon + 0.0007).unwrap();
        let mut editor = test_editor_at(&xz, place);
        let mut args = flat_ground_args();
        args.regional_style = if on {
            RegionalStyle::On
        } else {
            RegionalStyle::Off
        };
        let mut footprints = CoordinateBitmap::new(&xz);
        for way in ways {
            let outline: Vec<(i32, i32)> = way.nodes.iter().map(|n| (n.x, n.z)).collect();
            for (x, z) in crate::floodfill::flood_fill_area(&outline, None) {
                footprints.set(x, z);
            }
        }
        let (cache, none) = (Default::default(), CoordinateBitmap::new_empty());
        let ctx = BuildingContext {
            flood_fill_cache: &cache,
            building_passages: &none,
            rail_passages: crate::element_processing::railways::RailPassages::none(),
            road_mask: &none,
            building_footprints: &footprints,
            group_members: &Default::default(),
            relation_part_groups: &Default::default(),
            neighbour_heights: no_neighbour_heights(),
            party_tops: no_party_tops(),
            inset_plan: no_inset_plan(),
            row_runs: no_row_runs(),
            interior_uses:
                crate::element_processing::subprocessor::interior::InteriorUseIndex::empty(),
            streets: None,
            eras: None,
            bridge_decks: None,
        };
        for way in ways {
            let mut way = way.clone();
            if on {
                // An old house of the first kit; the run itself marks the buildings of a map.
                way.tags.insert(TAG.to_string(), "0 0 0 0".to_string());
            }
            generate_buildings(&mut editor, &way, &args, None, None, &ctx, way.id);
        }
        (0..60 * 60 * 60)
            .map(|i| (i % 60, 1 + i / 3600, i / 60 % 60))
            .filter_map(|(x, y, z)| {
                let block = editor.get_block_absolute(x, y, z).filter(|&b| b != AIR)?;
                Some(((x, y, z), block))
            })
            .collect()
    }

    /// The highest block of a column of [`town`].
    fn top(world: &HashMap<(i32, i32, i32), Block>, x: i32, z: i32) -> Option<(i32, Block)> {
        (1..=60)
            .rev()
            .find_map(|y| Some((y, *world.get(&(x, y, z))?)))
    }

    const VENICE: (f64, f64) = (45.4380, 12.3350);
    const SIBIU: (f64, f64) = (45.796, 24.152);

    /// A row off the grid, its party walls stepped: tile runs on from house to house, with no
    /// block of another stone between them, and mapped red tile is the kit's own brick.
    #[test]
    fn no_line_runs_between_the_roofs_of_a_block() {
        let shape = [
            ("building:levels", "3"),
            ("roof:shape", "gabled"),
            ("roof:colour", "#8f3d2e"),
        ];
        let row: Vec<ProcessedWay> = (0..4)
            .map(|i| {
                let (x, z) = (8 + i * 9, 10 + i * 3);
                let corners = [(x, z), (x + 9, z + 3), (x + 4, z + 18), (x - 5, z + 15)];
                ring(5 + i as u64, &corners, &shape)
            })
            .collect();
        let world = town(&row, VENICE, true);
        let mut tile = 0;
        for (x, z) in (0..60).flat_map(|x| (0..60).map(move |z| (x, z))) {
            let Some((y, block)) = top(&world, x, z).filter(|t| t.0 > 9) else {
                continue;
            };
            assert_ne!(block.name(), "andesite", "{x} {y} {z}");
            assert_ne!(block.name(), "andesite_slab", "{x} {y} {z}");
            assert!(!block.name().starts_with("cinnabar"), "{x} {y} {z}");
            assert_ne!(block.name(), "red_terracotta", "{x} {y} {z}");
            tile += i32::from(block.name().starts_with("brick_"));
        }
        assert!(tile > 300, "{tile} cells of tile");
    }

    /// Flat houses in a dense row: only a free edge of a roof seven cells wide or more has a rim.
    #[test]
    fn a_flat_roof_has_its_rim_on_the_free_side_only() {
        let shape = [
            ("building:levels", "2"),
            ("roof:shape", "flat"),
            ("roof:colour", "#606060"),
        ];
        let rim = |wide: i32, on: bool| {
            let house = |id: u64, x: i32| {
                let corners = [(x, 10), (x + wide, 10), (x + wide, 30), (x, 30)];
                ring(id, &corners, &shape)
            };
            let row = [house(5, 8), house(6, 8 + wide), house(7, 8 + 2 * wide)];
            let world = town(&row, VENICE, on);
            let deck = top(&world, 8 + wide + wide / 2, 14).unwrap().0;
            let high = |x: i32, z: i32| top(&world, x, z).is_some_and(|t| t.0 > deck);
            let street = (9 + wide..7 + 2 * wide).filter(|&x| high(x, 10)).count();
            let party = (13..28).filter(|&z| high(8 + wide, z)).count();
            (street, party)
        };
        assert_eq!(rim(5, true), (0, 0));
        let (street, party) = rim(12, true);
        assert!(street > 8 && party == 0, "{street} {party}");
    }

    /// Two houses, or the wings of one, with a yard between them: the style may roof over no more
    /// of the yard than the same houses do without it.
    #[test]
    fn the_style_closes_no_court() {
        // Sibiu, inside the walls.
        let sky = |ways: &[ProcessedWay], yard: &[(i32, i32)], on: bool| {
            let world = town(ways, SIBIU, on);
            let open = |&&(x, z): &&(i32, i32)| (4..40).all(|y| !world.contains_key(&(x, y, z)));
            yard.iter().filter(open).count()
        };
        let ring = |id: u64, corners: &[(i32, i32)], shape: Option<&str>| {
            let shape = shape.map(|s| ("roof:shape", s));
            let tags: Vec<_> = [("building:levels", "2")]
                .into_iter()
                .chain(shape)
                .collect();
            ring(id, corners, &tags)
        };
        for shape in [None, Some("gabled"), Some("hipped")] {
            for wide in 1..8 {
                let (a, b) = (20, 20 + wide + 1);
                let yard: Vec<(i32, i32)> = (a + 1..b)
                    .flat_map(|x| (18..38).map(move |z| (x, z)))
                    .collect();
                let two = [
                    ring(5, &[(8, 8), (a, 8), (a, 42), (8, 42)], shape),
                    ring(6, &[(b, 8), (b + 12, 8), (b + 12, 42), (b, 42)], shape),
                ];
                let wings = [
                    (8, 8),
                    (b + 12, 8),
                    (b + 12, 42),
                    (b, 42),
                    (b, 17),
                    (a, 17),
                    (a, 42),
                    (8, 42),
                ];
                for ways in [&two[..], &[ring(7, &wings, shape)]] {
                    let (off, on) = (sky(ways, &yard, false), sky(ways, &yard, true));
                    assert!(
                        on >= off,
                        "{shape:?} {wide} wide, {}: {on} < {off}",
                        ways.len()
                    );
                }
            }
        }
    }

    #[test]
    fn a_bare_dome_stands_on_its_church() {
        use crate::element_processing::building_test_support::tag_map;
        let xz = XZBBox::rect_from_xz_lengths(60.0, 60.0).unwrap();
        let mut editor = test_editor(&xz);
        let ground = editor.get_ground_level(20, 20);
        for x in 10..30 {
            for z in 10..30 {
                editor.set_block_absolute(STONE, x, ground + 14, z, None, None);
            }
        }
        let cells = |from: i32| Vec::from_iter((from..from + 8).map(|x| (x, 20)));
        let seat = |tags: &[(&str, &str)], from| dome_seat(&editor, &tag_map(tags), &cells(from));
        let dome = ("roof:shape", "dome");
        assert_eq!(seat(&[dome], 15), Some(ground + 14 + DRUM));
        assert_eq!(seat(&[dome], 25), None, "half over the street");
        assert_eq!(seat(&[dome, ("min_height", "20")], 15), None);
        assert_eq!(seat(&[("roof:shape", "flat")], 15), None);
        let part = rect_way(5, 15, 15, 23, 23, &[("building:part", "roof"), dome]);
        drum(&mut editor, &part.nodes, ground + 14 + DRUM);
        let wall = |y: i32| editor.get_block_absolute(15, ground + y, 19) == Some(SMOOTH_SANDSTONE);
        assert!((15..=14 + DRUM).all(wall) && !wall(13));
    }

    #[test]
    fn a_covered_shopping_street_gets_its_glass_vault() {
        let xz = XZBBox::rect_from_xz_lengths(60.0, 60.0).unwrap();
        let vault = |extra: &[(&str, &str)]| {
            let mut editor = test_editor(&xz);
            let mut way = rect_way(3, 30, 5, 31, 55, &[("highway", "pedestrian")]);
            way.nodes.truncate(1);
            let mut end = way.nodes[0].clone();
            end.z = 55;
            way.nodes.push(end);
            for (k, v) in extra {
                way.tags.insert(k.to_string(), v.to_string());
            }
            let mut houses = CoordinateBitmap::new(&xz);
            (5..55).for_each(|z| houses.set(33, z));
            // The same roof mapped as a building of its own.
            let ground = editor.get_ground_level(30, 20);
            for z in 5..55 {
                houses.set(28, z);
                editor.set_block_absolute(STONE_BRICK_SLAB, 28, ground + 6, z, None, None);
            }
            arcade(&mut editor, &way, &houses);
            let over = |x: i32| {
                (ground + 1..ground + 20)
                    .find(|&y| {
                        editor
                            .get_block_absolute(x, y, 20)
                            .is_some_and(|b| b != AIR)
                    })
                    .map(|y| y - ground)
            };
            let sheet = editor.get_block_absolute(28, ground + 6, 20) == Some(STONE_BRICK_SLAB);
            ([over(27), over(30), over(32), over(33)], sheet)
        };
        let covered = [("covered", "yes"), ("name", "寺町通")];
        let ([edge, middle, by_house, house], sheet) = vault(&covered);
        assert_eq!(edge, Some(ARCADE_EAVE));
        assert!(!sheet, "the mapped sheet gives way to the vault");
        assert!(middle > edge && by_house.is_some() && house.is_none());
        let open = ([None; 4], true);
        assert_eq!(vault(&covered[1..]), open);
        assert_eq!(vault(&[covered[0], covered[1], ("level", "-1")]), open);
    }

    /// A slab of flats in Berlin, seen from the street: tile over its front, none over its court.
    #[test]
    #[ignore = "needs the full table: ARNIS_REGIONAL_KITS=assets/regional/kits.bin"]
    fn old_berlin_flats_carry_tile_along_the_street() {
        let berlin = (0..2000)
            .find(|&s| crate::regional_style::style_name(s) == "de-berlin")
            .unwrap();
        let xz = XZBBox::rect_from_xz_lengths(60.0, 60.0).unwrap();
        let way = rect_way(4, 10, 10, 30, 24, &[("building", "apartments")]);
        let cells: Vec<(i32, i32)> = (10..=30)
            .flat_map(|x| (10..=24).map(move |z| (x, z)))
            .collect();
        let mut strips = 0;
        for seed in 0..20 {
            let mut editor = test_editor(&xz);
            let mut config = super::super::super::style_tests::test_config(16, false, false);
            config.style_seed = seed;
            config.floor_cycle = 4;
            config.regional = Some(Regional::new(
                berlin,
                Place::InnerCity,
                Age::Pre1900,
                Use::Flats,
                seed,
            ));
            let mut facade = FacadePlan::empty();
            facade.segments = (0..4).map(|_| None).collect();
            facade.segments[0] = Some(crate::element_processing::building_facade::SegmentFacade {
                class: FacadeClass::Street,
                road_dist: Some(3),
                way_dist: Some(3),
                normal: (0, -1),
                tangent: (1, 0),
                len: 20,
                rank: 1,
            });
            let none = CoordinateBitmap::new_empty();
            let own: FnvHashSet<(i32, i32)> = cells.iter().copied().collect();
            let site = Site {
                element: &way,
                outline: &way,
                config: &config,
                facade: &facade,
                passages: &none,
                road_mask: &none,
                footprints: &none,
                own_cells: &own,
                floor: &cells,
                entrances: &[],
                roof_type: RoofType::Flat,
                scale: 1.0,
            };
            street_slope(&mut editor, &site, &ring_of(&way.nodes), 20);
            let top = |z: i32| {
                (20..30)
                    .rev()
                    .find(|&y| editor.get_block_absolute(20, y, z).is_some())
            };
            let tops = [10, 11, 12, 13, 14, 24].map(top);
            if tops[0].is_some() {
                strips += 1;
                assert_eq!(tops, [Some(20), Some(21), Some(22), Some(22), None, None]);
            }
        }
        assert!((8..20).contains(&strips), "{strips}");
    }

    #[test]
    fn a_saxon_house_has_a_steep_roof_of_its_own() {
        let plot = |w: i32| -> Vec<(i32, i32)> {
            (0..w).flat_map(|x| (0..60).map(move |z| (x, z))).collect()
        };
        assert_eq!(plot_rise(&plot(15), 1.0), Some(7));
        assert_eq!(plot_rise(&plot(39), 1.0), Some(12));
        assert_eq!(plot_rise(&plot(2), 1.0), None);
    }

    #[test]
    fn a_rambling_roof_shows_no_wall_above_its_eave() {
        // Two wings off the grid, their walls to the court at no right angle.
        let corners = [
            (0, 0),
            (40, 0),
            (40, 34),
            (28, 34),
            (20, 12),
            (12, 30),
            (0, 30),
        ];
        let (sin, cos) = 20f64.to_radians().sin_cos();
        let outline: Vec<(f64, f64)> = corners
            .iter()
            .map(|&(x, z)| (f64::from(x), f64::from(z)))
            .map(|(x, z)| (14.0 + x * cos - z * sin, 5.0 + x * sin + z * cos))
            .collect();
        let mut way = rect_way(
            7,
            5,
            4,
            45,
            40,
            &[("building", "yes"), ("roof:shape", "gabled")],
        );
        let node = way.nodes[0].clone();
        way.nodes = (0..=outline.len())
            .map(|i| ProcessedNode {
                id: (i % outline.len()) as u64,
                x: outline[i % outline.len()].0.round() as i32,
                z: outline[i % outline.len()].1.round() as i32,
                ..node.clone()
            })
            .collect();
        let inside = |x: i32, z: i32| {
            let (px, pz) = (f64::from(x), f64::from(z));
            (0..outline.len())
                .filter(|&i| {
                    let (a, b) = (outline[i], outline[(i + 1) % outline.len()]);
                    (a.1 > pz) != (b.1 > pz) && px < a.0 + (pz - a.1) * (b.0 - a.0) / (b.1 - a.1)
                })
                .count()
                % 2
                == 1
        };
        let cells: Vec<(i32, i32)> = (0..60)
            .flat_map(|x| (0..60).map(move |z| (x, z)))
            .filter(|&(x, z)| inside(x, z))
            .collect();
        assert!(roof_wings(&way.nodes, &[], cells.len(), None).is_none());
        let xz = XZBBox::rect_from_xz_lengths(60.0, 60.0).unwrap();
        for regional in [false, true] {
            let mut editor = test_editor(&xz);
            let trim = RoofTrim {
                gable_block: Some(WHITE_CONCRETE),
                true_colours: regional,
                turned: regional,
                ..RoofTrim::default()
            };
            generate_roof(
                &mut editor,
                &way,
                0,
                10,
                &RoofMembrane::uniform(STONE),
                WHITE_CONCRETE,
                None,
                Some(BRICK),
                RoofType::Gabled,
                &cells,
                0,
                false,
                7,
                false,
                None,
                1.0,
                None,
                trim,
                &[],
            );
            let walls: Vec<(i32, i32, i32)> = cells
                .iter()
                .flat_map(|&(x, z)| (11..30).map(move |y| (x, y, z)))
                .filter(|&(x, y, z)| editor.get_block_absolute(x, y, z) == Some(WHITE_CONCRETE))
                // Only wall that meets the open sky shows; the attic's does not.
                .filter(|&(x, y, z)| {
                    ROOF_SIDES.iter().any(|s| {
                        (y..34).all(|y| {
                            let b = editor.get_block_absolute(x + s.0, y, z + s.1);
                            b.is_none_or(|b| b == AIR)
                        })
                    })
                })
                .collect();
            assert_eq!(walls.is_empty(), regional, "{walls:?}");
        }
    }

    #[test]
    fn no_flat_roof_has_a_bright_rim() {
        let tags = HashMap::from([(TAG.to_string(), "0 0 0 0".to_string())]);
        let look = of(&tags, 3);
        let look = look.as_ref();
        for (cover, rim) in [
            (STONE, STONE_BRICK_SLAB),
            (SMOOTH_STONE, SMOOTH_STONE_SLAB),
            (GRAY_CONCRETE, COBBLED_DEEPSLATE_SLAB),
            (PACKED_MUD, MUD_BRICK_SLAB),
            (SMOOTH_SANDSTONE, SMOOTH_SANDSTONE_SLAB),
            (BRICK, BRICK_SLAB),
            (MANGROVE_PLANKS, BRICK_SLAB),
        ] {
            assert_eq!(
                coping(look, QUARTZ_SLAB_TOP, cover),
                rim,
                "{}",
                cover.name()
            );
            assert_eq!(coping(None, QUARTZ_SLAB_TOP, cover), QUARTZ_SLAB_TOP);
        }
        assert!(outshines(look, WHITE_TERRACOTTA, STONE));
        assert!(!outshines(look, MUD_BRICKS, PACKED_MUD));
        assert!(!outshines(None, WHITE_TERRACOTTA, STONE));
    }

    #[test]
    #[ignore = "needs the full table: ARNIS_REGIONAL_KITS=assets/regional/kits.bin"]
    fn strong_colours_stay_on_small_roofs() {
        let strong = |place, area| {
            (-30..60)
                .step_by(5)
                .flat_map(|lat| (-120..150).step_by(5).map(move |lon| (lat, lon)))
                .filter_map(|(lat, lon)| {
                    crate::regional_style::style_at(f64::from(lat), f64::from(lon))
                })
                .filter(|&style| {
                    let look = Regional::new(style, place, Age::Since1990, Use::House, 1);
                    let pool = pool(Some(look), BuildingCategory::House, area).unwrap_or_default();
                    pool.iter().any(|p| loud(p.0)) && pool.iter().any(|p| !loud(p.0) && p.1 > 0)
                })
                .count()
        };
        assert_eq!(strong(Place::Suburb, 250.0), 0);
        assert!(strong(Place::Suburb, 150.0) > 0);
        assert!(strong(Place::Industrial, 250.0) > 0);
    }

    #[test]
    fn a_box_on_a_square_is_a_stall() {
        let tags = HashMap::from([(TAG.to_string(), "0 0 0 0".to_string())]);
        let look = of(&tags, 3);
        let xz = XZBBox::rect_from_xz_lengths(40.0, 40.0).unwrap();
        let cells = &cells()[..60];
        let paving = |n: usize| move |x: i32, z: i32| cells[..n].contains(&(x, z));
        let way = |tags: &[(&str, &str)]| rect_way(1, 10, 10, 15, 19, tags);
        let yes = way(&[("building", "yes")]);
        assert!(is_stall(look.as_ref(), &yes, cells, paving(60), 1.0));
        assert!(!is_stall(look.as_ref(), &yes, cells, paving(30), 1.0));
        assert!(!is_stall(None, &yes, cells, paving(60), 1.0));
        let church = way(&[("building", "yes"), ("historic", "church")]);
        assert!(!is_stall(look.as_ref(), &church, cells, paving(60), 1.0));

        let mut editor = test_editor(&xz);
        stall(&mut editor, &yes, cells, 4);
        assert_eq!(
            editor.get_block_absolute(12, 7, 12),
            Some(WHITE_CONCRETE_SLAB)
        );
        assert_eq!(editor.get_block_absolute(10, 6, 10), Some(SPRUCE_FENCE));
        assert_eq!(editor.get_block_absolute(12, 6, 12), None);
    }
}
