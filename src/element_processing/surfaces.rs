use crate::block_definitions::{
    Block, BRICK, COBBLED_DEEPSLATE_SLAB, COBBLED_DEEPSLATE_STAIRS, COBBLESTONE, CYAN_CONCRETE,
    CYAN_CONCRETE_SLAB, CYAN_CONCRETE_STAIRS, CYAN_TERRACOTTA, DIRT, GRASS_BLOCK, GRAVEL,
    GRAY_CONCRETE, GRAY_CONCRETE_POWDER, GRAY_CONCRETE_SLAB, GRAY_CONCRETE_STAIRS, GREEN_WOOL,
    IRON_BLOCK, MANGROVE_SLAB, MANGROVE_STAIRS, MUD, OAK_PLANKS, PACKED_ICE, PODZOL,
    POLISHED_DEEPSLATE_SLAB, POLISHED_DEEPSLATE_STAIRS, POLISHED_TUFF_SLAB, POLISHED_TUFF_STAIRS,
    RED_CONCRETE, RED_CONCRETE_SLAB, RED_CONCRETE_STAIRS, RED_TERRACOTTA, SAND, SMOOTH_QUARTZ_SLAB,
    SMOOTH_QUARTZ_STAIRS, STONE, STONE_BLOCK_SLAB, STONE_BRICKS, STONE_STAIRS, TERRACOTTA,
    WAXED_OXIDIZED_COPPER, WAXED_OXIDIZED_CUT_COPPER_SLAB, WAXED_OXIDIZED_CUT_COPPER_STAIRS,
    WHITE_CONCRETE, WHITE_CONCRETE_SLAB, WHITE_CONCRETE_STAIRS, YELLOW_CONCRETE,
    YELLOW_CONCRETE_SLAB, YELLOW_CONCRETE_STAIRS,
};
use crate::osm_parser::ProcessedWay;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

/// Red paving for bicycle paths, the way the Netherlands, Denmark and much of Germany lay
/// them: brick-red asphalt flecked with a deeper red, the same speckle the road mix uses.
pub const CYCLEWAY_MIX: &[Block] = &[RED_TERRACOTTA, RED_TERRACOTTA, RED_CONCRETE];

/// What `--bike-lanes` asks of cycle paths and lanes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, clap::ValueEnum)]
pub enum BikeLanes {
    /// With `--regional-style on`, the paint the country lays; the map's colour wins.
    #[default]
    Realistic,
    /// Red wherever a path or lane is paved.
    Red,
    /// As Arnis has it: paved cycle paths red unless mapped another colour, no lanes on streets.
    Arnis,
}

// Process-wide like `ROAD_SURFACE`.
static BIKE_LANES: AtomicU8 = AtomicU8::new(0);

/// Sets `--bike-lanes` for the next generation.
pub fn set_bike_lanes(mode: BikeLanes) {
    BIKE_LANES.store(mode as u8, Ordering::Relaxed);
}

pub(crate) fn bike_lanes() -> BikeLanes {
    match BIKE_LANES.load(Ordering::Relaxed) {
        1 => BikeLanes::Red,
        2 => BikeLanes::Arnis,
        _ => BikeLanes::Realistic,
    }
}

/// The country's cycle paint on a way, `red`, `green` or `plain` (off the road), left by
/// `--regional-style on`. A way without it is laid as Arnis lays it.
pub(crate) const CYCLE_TAG: &str = "arnis:cycle";

pub(crate) const GREEN_LANE: &[Block] = &[WAXED_OXIDIZED_COPPER];
const BLUE_LANE: &[Block] = &[CYAN_CONCRETE];
/// Unpainted cycle paving: clearly lighter than the road.
pub(crate) const GREY_LANE: &[Block] = &[STONE];
/// One red for a whole lane; the speckled mix is Arnis' own.
pub(crate) const RED_LANE: &[Block] = &[RED_TERRACOTTA];

/// The paint of a colour tag's value.
fn paint_of(value: &str) -> &'static [Block] {
    if is_red_colour(value) {
        return RED_LANE;
    }
    match crate::colors::color_text_to_rgb_tuple(value) {
        Some((r, g, b)) if b > r && b >= g && b - r > 40 => BLUE_LANE,
        Some((r, g, b)) if g > r && g > b && g - r.min(b) > 30 => GREEN_LANE,
        _ => GREY_LANE,
    }
}

/// The paint of a cycle path or lane under `mode`; `colour` is what the map says of it.
pub(crate) fn cycle_paint(
    mode: BikeLanes,
    colour: Option<&str>,
    country: Option<&str>,
) -> Option<&'static [Block]> {
    let arnis = || match colour {
        Some(c) if !is_red_colour(c) => None,
        _ => Some(CYCLEWAY_MIX),
    };
    match mode {
        BikeLanes::Red => Some(RED_LANE),
        BikeLanes::Arnis => arnis(),
        BikeLanes::Realistic => match (country, colour) {
            (None, _) => arnis(),
            (Some(_), Some(c)) => Some(paint_of(c)),
            (Some("red"), None) => Some(RED_LANE),
            (Some("green"), None) => Some(GREEN_LANE),
            // A lane painted on a road is painted wherever it is.
            (Some(_), None) => Some(RED_LANE),
        },
    }
}

/// A cycle path people walk on too, not split: it looks like the pavement.
pub(crate) fn shared_with_walkers(tags: &HashMap<String, String>) -> bool {
    let tag = |k: &str| tags.get(k).map(String::as_str);
    matches!(tag("foot"), Some("designated" | "yes")) && tag("segregated") != Some("yes")
}

/// Palette of a `highway=cycleway` wherever it is paved, and when the surface is not tagged
/// at all. An unpaved surface keeps its own blocks.
pub fn cycleway_palette(tags: &HashMap<String, String>) -> Option<&'static [Block]> {
    let tag = |k: &str| tags.get(k).map(String::as_str);
    let colour = tag("cycleway:surface:colour")
        .or_else(|| tag("surface:colour"))
        .or_else(|| tag("colour"));
    let mode = bike_lanes();
    let country = tag(CYCLE_TAG);
    let realistic = mode == BikeLanes::Realistic && country.is_some();
    // Where the path crosses a road the road keeps its surface, unless the crossing is painted.
    let crossing = tag("cycleway") == Some("crossing") || tags.contains_key("crossing");
    if crossing && !(realistic && colour.is_some()) {
        return None;
    }
    if realistic && colour.is_none() && shared_with_walkers(tags) {
        return None;
    }
    // Off the road (a park path, a greenway): plain asphalt.
    if realistic && colour.is_none() && country == Some("plain") {
        return None;
    }
    match tag("surface") {
        None
        | Some(
            "asphalt" | "paved" | "concrete" | "concrete:plates" | "concrete:lanes" | "cement"
            | "chipseal" | "bitmac" | "paving_stones" | "sett" | "bricks" | "brick",
        ) => cycle_paint(mode, colour, country),
        _ => None,
    }
}

/// Whether an OSM colour value (a name or `#rgb`/`#rrggbb`) is a red.
fn is_red_colour(value: &str) -> bool {
    let value = value.trim().to_ascii_lowercase();
    if let Some(hex) = value.strip_prefix('#') {
        // Also keeps the byte slicing below on character boundaries.
        if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return false;
        }
        let len = match hex.len() {
            3 => 1,
            6 => 2,
            _ => return false,
        };
        let channel = |i: usize| {
            let v = u32::from_str_radix(&hex[i * len..(i + 1) * len], 16).unwrap_or(0);
            if len == 1 {
                v * 17
            } else {
                v
            }
        };
        let (r, g, b) = (channel(0), channel(1), channel(2));
        return r >= 0x80 && 2 * r > 3 * g && 2 * r > 3 * b;
    }
    value.contains("red") || matches!(value.as_str(), "maroon" | "crimson" | "brick")
}

pub fn get_blocks_for_surface(surface_type: &str) -> Option<&'static [Block]> {
    match surface_type {
        "clay" => Some(&[TERRACOTTA]),
        "sand" => Some(&[SAND]),
        "tartan" => Some(&[RED_TERRACOTTA]),
        "grass" | "grass_paver" => Some(&[GRASS_BLOCK]),
        "artificial_turf" => Some(&[GREEN_WOOL]),
        // `unpaved` is the second most common surface value in OSM; it and its
        // synonyms render as bare dirt like tracks and fields.
        "dirt" | "ground" | "earth" | "soil" | "unpaved" => Some(&[DIRT]),
        "mud" => Some(&[MUD]),
        "mulch" | "woodchips" => Some(&[PODZOL]),
        "sett" => Some(&[STONE_BRICKS]),
        "pebblestone" | "cobblestone" | "unhewn_cobblestone" | "stepping_stones" => {
            Some(&[COBBLESTONE])
        }
        "stone" | "rock" => Some(&[STONE]),
        "ice" => Some(&[PACKED_ICE]),
        // Paving-stones and poured concrete roads render with the
        // same asphalt mix as `surface=asphalt`. Using the mix directly
        // (rather than a palette that also includes stone_bricks /
        // light_gray_concrete) is what guarantees these surfaces never
        // place L/S blocks that could later show up as islands inside
        // adjacent major roads — the road-overwrite blacklist already
        // protects the asphalt mix, so overlap resolves cleanly. `paved`,
        // `concrete:*`, `cement`, `chipseal` and `bitmac` are all hard road
        // surfaces and share the mix for the same reason.
        "paving_stones" | "paved" | "cement" | "chipseal" | "bitmac" | "concrete:plates"
        | "concrete:lanes" => Some(ASPHALT_MIX),
        "bricks" | "brick" => Some(&[BRICK]),
        "metal" => Some(&[IRON_BLOCK]),
        "wood" => Some(&[OAK_PLANKS]),
        "asphalt" => Some(ASPHALT_MIX),
        "gravel" | "fine_gravel" | "compacted" => Some(&[GRAVEL]),
        "concrete" => Some(ASPHALT_MIX),
        _ => super::regional_streets::surface(surface_type),
    }
}

/// Returns the block slice for a way's `surface=*` tag, or `default` when
/// the tag is missing or unknown. Takes and returns `&[Block]` so the hot
/// paths don't allocate — the tables in `get_blocks_for_surface` are all
/// `&'static [Block]`.
pub fn get_blocks_for_surface_way<'a>(way: &ProcessedWay, default: &'a [Block]) -> &'a [Block] {
    way.tags
        .get("surface")
        .and_then(|s| get_blocks_for_surface(s))
        .unwrap_or(default)
}

/// Pick a surface block deterministically from `block_types` based on
/// coordinates. The same `(x, z)` always returns the same block (so a
/// later overwrite pass sees a stable result), while adjacent cells
/// scatter across the palette for a varied, speckled look.
/// A 1-element slice effectively returns that single block everywhere.
/// With `--surface-patches` the palette is laid in patches a few blocks across
/// instead (see [`patch_surface`]).
#[inline]
pub fn semirandom_surface(x: i32, z: i32, block_types: &[Block]) -> Block {
    if block_types == ASPHALT_MIX && road_surface() != RoadSurface::Arnis {
        return ASPHALT_MIX[0];
    }
    if block_types.len() > 1 && patches() {
        return patch_surface(x, z, block_types);
    }
    // Combine coordinates into a single value and apply bit mixing for a scattered look
    let mut h = (x as u32).wrapping_mul(0x9E3779B9)
        ^ (z as u32).wrapping_mul(0x517CC1B7)
        ^ crate::deterministic_rng::seeded_v2(0) as u32;
    h ^= h >> 16;
    h = h.wrapping_mul(0x45D9F3B);
    h ^= h >> 16;
    block_types[(h as usize) % block_types.len()]
}

/// The two greys asphalt is laid in.
pub(crate) const ASPHALT_MIX: &[Block] = &[GRAY_CONCRETE_POWDER, CYAN_TERRACOTTA];

/// What asphalt roads are laid in (`--road-surface`). Every other surface keeps its own blocks.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default, clap::ValueEnum)]
pub enum RoadSurface {
    /// Gray concrete powder and cyan terracotta mixed.
    #[default]
    Arnis,
    /// Gray concrete only.
    Concrete,
    /// Gray concrete powder only.
    Powder,
    /// Cyan terracotta only.
    Terracotta,
}

impl RoadSurface {
    /// The one block of a plain surface.
    pub(crate) fn block(self) -> Option<Block> {
        match self {
            RoadSurface::Arnis => None,
            RoadSurface::Concrete => Some(GRAY_CONCRETE),
            RoadSurface::Powder => Some(GRAY_CONCRETE_POWDER),
            RoadSurface::Terracotta => Some(CYAN_TERRACOTTA),
        }
    }
}

// `--fit-road-slabs`, process-wide like `PATCHES` below.
static FIT_SLABS: AtomicBool = AtomicBool::new(false);

/// Turns `--fit-road-slabs` on or off for the next generation.
pub fn set_fit_slabs(on: bool) {
    FIT_SLABS.store(on, Ordering::Relaxed);
}

pub(crate) fn fit_slabs() -> bool {
    FIT_SLABS.load(Ordering::Relaxed)
}

/// The half step in the colour of a road surface or its paint; None for any other block.
/// `newest` is a 26.3 world, which has concrete slabs. Picked by Lab distance between the
/// 26.3 textures and by eye.
pub(crate) fn fitted_slab(block: Block, road: RoadSurface, newest: bool) -> Option<Block> {
    let pick = |new: Block, old: Block| if newest { new } else { old };
    // Not deepslate tiles, which read as black tiles beside gray concrete.
    let concrete = pick(GRAY_CONCRETE_SLAB, POLISHED_DEEPSLATE_SLAB);
    let asphalt = match road {
        RoadSurface::Concrete => concrete,
        // Polished tuff reads closest to the mix beside it; the darker deepslates stand out.
        RoadSurface::Arnis | RoadSurface::Powder | RoadSurface::Terracotta => POLISHED_TUFF_SLAB,
    };
    Some(match block {
        GRAY_CONCRETE => concrete,
        GRAY_CONCRETE_POWDER | CYAN_TERRACOTTA => asphalt,
        WHITE_CONCRETE => pick(WHITE_CONCRETE_SLAB, SMOOTH_QUARTZ_SLAB),
        // No older slab is yellow: the line stops at the step.
        YELLOW_CONCRETE => pick(YELLOW_CONCRETE_SLAB, asphalt),
        RED_TERRACOTTA | RED_CONCRETE => pick(RED_CONCRETE_SLAB, MANGROVE_SLAB),
        WAXED_OXIDIZED_COPPER => WAXED_OXIDIZED_CUT_COPPER_SLAB,
        // Saved as warped slab before 26.3 (`block_before_26_3`).
        CYAN_CONCRETE => CYAN_CONCRETE_SLAB,
        STONE => STONE_BLOCK_SLAB,
        _ => return None,
    })
}

/// The stairs of a fitted slab's family.
pub(crate) fn stairs_of(slab: Block) -> Option<Block> {
    Some(match slab {
        GRAY_CONCRETE_SLAB => GRAY_CONCRETE_STAIRS,
        POLISHED_DEEPSLATE_SLAB => POLISHED_DEEPSLATE_STAIRS,
        COBBLED_DEEPSLATE_SLAB => COBBLED_DEEPSLATE_STAIRS,
        POLISHED_TUFF_SLAB => POLISHED_TUFF_STAIRS,
        WHITE_CONCRETE_SLAB => WHITE_CONCRETE_STAIRS,
        SMOOTH_QUARTZ_SLAB => SMOOTH_QUARTZ_STAIRS,
        YELLOW_CONCRETE_SLAB => YELLOW_CONCRETE_STAIRS,
        RED_CONCRETE_SLAB => RED_CONCRETE_STAIRS,
        MANGROVE_SLAB => MANGROVE_STAIRS,
        WAXED_OXIDIZED_CUT_COPPER_SLAB => WAXED_OXIDIZED_CUT_COPPER_STAIRS,
        CYAN_CONCRETE_SLAB => CYAN_CONCRETE_STAIRS,
        STONE_BLOCK_SLAB => STONE_STAIRS,
        _ => return None,
    })
}

/// `fitted_slab` for the run's road surface and target version.
pub(crate) fn road_slab(block: Block) -> Option<Block> {
    let newest = crate::java_version::target() == crate::java_version::JavaVersion::V26_3;
    fitted_slab(block, road_surface(), newest)
        .map(|slab| slab_for(slab, crate::java_version::target()))
}

/// 1.20.1 has no tuff slab: the mix keeps cobbled deepslate there.
fn slab_for(slab: Block, version: crate::java_version::JavaVersion) -> Block {
    if slab == POLISHED_TUFF_SLAB && version == crate::java_version::JavaVersion::V1_20_1 {
        COBBLED_DEEPSLATE_SLAB
    } else {
        slab
    }
}

// Process-wide like `PATCHES` below. A plain surface is laid in powder, which everything that
// asks what a road is made of knows, and turned into its own block when a region is finished
// (`WorldEditor::lay_road_surface`).
static ROAD_SURFACE: AtomicU8 = AtomicU8::new(0);

/// Sets `--road-surface` for the next generation.
pub fn set_road_surface(surface: RoadSurface) {
    ROAD_SURFACE.store(surface as u8, Ordering::Relaxed);
}

pub(crate) fn road_surface() -> RoadSurface {
    match ROAD_SURFACE.load(Ordering::Relaxed) {
        1 => RoadSurface::Concrete,
        2 => RoadSurface::Powder,
        3 => RoadSurface::Terracotta,
        _ => RoadSurface::Arnis,
    }
}

// Process-wide like `net::set_offline`: set from `Args` at the start of each generation.
static PATCHES: AtomicBool = AtomicBool::new(false);

/// Turns `--surface-patches` on or off for the next generation.
pub fn set_patches(on: bool) {
    PATCHES.store(on, Ordering::Relaxed);
}

/// Whether `--surface-patches` is on.
pub fn patches() -> bool {
    PATCHES.load(Ordering::Relaxed)
}

// Set per generation from where the area lies, like `PATCHES`.
static CONCRETE_PAVEMENTS: AtomicBool = AtomicBool::new(false);

/// Pavements of poured concrete (North America and most of the world) or of stone flags (Europe).
pub fn set_concrete_pavements(on: bool) {
    CONCRETE_PAVEMENTS.store(on, Ordering::Relaxed);
}

/// The pavement of the place at (x, z): in a Mini Earth each column's own, else the area's.
pub fn concrete_pavements_at(x: i32, z: i32) -> bool {
    use crate::element_processing::buildings::{BuildingRegion, MaterialRegion};
    match crate::mini_earth::place_at(x, z) {
        Some((lat, lon)) => {
            // off for Hytale, as the area's choice is
            MaterialRegion::at(lat, lon).building_region() != BuildingRegion::Europe
        }
        None => concrete_pavements(),
    }
}

pub fn concrete_pavements() -> bool {
    CONCRETE_PAVEMENTS.load(Ordering::Relaxed)
}

/// `block_types` laid in patches about 5 blocks across, in the palette's shares. The
/// patches follow world coordinates, so One World pieces and overlapping ways agree.
pub fn patch_surface(x: i32, z: i32, block_types: &[Block]) -> Block {
    let n = crate::ground_generation::ground_noise(x, z, 5, 0x5A7F_ACE5);
    block_types[((n * block_types.len() as f64) as usize).min(block_types.len() - 1)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block_definitions::{DIRT, GRASS_BLOCK, GRAVEL};

    #[test]
    fn common_unmapped_surfaces_now_resolve() {
        // Previously fell through to None; these are high-use OSM surface values.
        assert_eq!(get_blocks_for_surface("unpaved"), Some(&[DIRT][..]));
        assert_eq!(get_blocks_for_surface("compacted"), Some(&[GRAVEL][..]));
        assert_eq!(
            get_blocks_for_surface("grass_paver"),
            Some(&[GRASS_BLOCK][..])
        );
    }

    #[test]
    fn hard_road_surfaces_share_the_asphalt_mix() {
        // Must stay identical to asphalt so they never place island-forming blocks.
        let asphalt = get_blocks_for_surface("asphalt");
        for s in [
            "paved",
            "concrete:plates",
            "concrete:lanes",
            "cement",
            "chipseal",
        ] {
            assert_eq!(
                get_blocks_for_surface(s),
                asphalt,
                "{s} should use the asphalt mix"
            );
        }
    }

    #[test]
    fn patches_are_coherent_and_keep_the_mix() {
        let mix = get_blocks_for_surface("asphalt").unwrap();
        let (mut dots, mut first) = (0, 0);
        for x in 0..200 {
            for z in 0..200 {
                let b = patch_surface(x, z, mix);
                first += usize::from(b == mix[0]);
                let around = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .map(|(dx, dz)| patch_surface(x + dx, z + dz, mix));
                dots += usize::from(around.iter().all(|&n| n != b));
            }
        }
        // Both blocks keep a fair share, and almost no block stands alone.
        assert!((12_000..28_000).contains(&first), "{first}");
        assert!(dots < 200, "{dots} single-block dots");
    }

    #[test]
    fn a_fitted_slab_follows_surface_paint_and_version() {
        use RoadSurface::*;
        let at = |b, r, newest| fitted_slab(b, r, newest).unwrap();
        for road in [Arnis, Concrete, Powder, Terracotta] {
            // No 26.3 block in an older world, but the blue lane, which is swapped on saving.
            for b in [
                GRAY_CONCRETE,
                GRAY_CONCRETE_POWDER,
                CYAN_TERRACOTTA,
                WHITE_CONCRETE,
                YELLOW_CONCRETE,
                RED_TERRACOTTA,
                WAXED_OXIDIZED_COPPER,
                STONE,
            ] {
                let old = at(b, road, false);
                assert!(!old.name().contains("concrete"), "{road:?} {}", old.name());
            }
        }
        assert_eq!(at(GRAY_CONCRETE_POWDER, Concrete, true), GRAY_CONCRETE_SLAB);
        assert_eq!(at(GRAY_CONCRETE_POWDER, Powder, true), POLISHED_TUFF_SLAB);
        assert_eq!(at(CYAN_TERRACOTTA, Terracotta, false), POLISHED_TUFF_SLAB);
        assert_eq!(
            at(YELLOW_CONCRETE, Concrete, false),
            POLISHED_DEEPSLATE_SLAB
        );
        // No road, in any version or on Bedrock, is saved with a tile or blackstone step.
        for road in [Arnis, Concrete, Powder, Terracotta] {
            for b in [GRAY_CONCRETE, GRAY_CONCRETE_POWDER, CYAN_TERRACOTTA] {
                let (new, old) = (at(b, road, true), at(b, road, false));
                let (new, slab) = (new.name(), old.name());
                let old = crate::java_version::block_before_26_3(slab).unwrap_or(slab);
                for name in [new, old] {
                    assert!(
                        !name.contains("deepslate_tile") && !name.contains("blackstone"),
                        "{road:?} {name}"
                    );
                    // The default surface keeps off the dark cobbled step too.
                    assert!(
                        road != Arnis || b == GRAY_CONCRETE || name == "polished_tuff_slab",
                        "{name}"
                    );
                }
            }
        }
        assert_eq!(at(YELLOW_CONCRETE, Concrete, true), YELLOW_CONCRETE_SLAB);
        assert_eq!(fitted_slab(DIRT, Arnis, true), None);
        use crate::java_version::JavaVersion;
        assert_eq!(
            slab_for(POLISHED_TUFF_SLAB, JavaVersion::V1_20_1),
            COBBLED_DEEPSLATE_SLAB
        );
        assert_eq!(
            slab_for(POLISHED_TUFF_SLAB, JavaVersion::V1_21_1),
            POLISHED_TUFF_SLAB
        );
        assert_eq!(
            crate::bedrock_block_map::to_bedrock_block_with_properties(POLISHED_TUFF_SLAB, None)
                .name,
            "minecraft:polished_tuff_slab"
        );
    }

    #[test]
    fn unknown_surface_still_returns_none() {
        assert_eq!(get_blocks_for_surface("definitely_not_a_surface"), None);
    }

    #[test]
    fn cycleways_are_red_where_paved_and_keep_other_surfaces() {
        let tags = |pairs: &[(&str, &str)]| -> HashMap<String, String> {
            pairs
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect()
        };
        for paved in [
            &[][..],
            &[("surface", "asphalt")],
            &[("surface", "paving_stones")],
        ] {
            assert_eq!(
                cycleway_palette(&tags(paved)),
                Some(CYCLEWAY_MIX),
                "{paved:?}"
            );
        }
        for unpaved in ["gravel", "compacted", "dirt", "grass", "sand"] {
            assert_eq!(cycleway_palette(&tags(&[("surface", unpaved)])), None);
        }
        // A mapped colour wins over the default red, whichever way it is written.
        for grey in ["grey", "#808080", "black", "green"] {
            assert_eq!(cycleway_palette(&tags(&[("surface:colour", grey)])), None);
        }
        for red in ["red", "darkred", "#c00", "#B03020", "maroon"] {
            assert_eq!(
                cycleway_palette(&tags(&[("surface:colour", red)])),
                Some(CYCLEWAY_MIX),
                "{red}"
            );
        }
        assert_eq!(cycleway_palette(&tags(&[("colour", "blue")])), None);
        // Nonsense never panics.
        assert!(!is_red_colour("#é1"));
        assert!(!is_red_colour("#12345"));
    }
}
