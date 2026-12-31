//! Offices, hotels and high blocks: glass, colour fields, blank ends, bases, condensers and
//! crowns (place `business`, and flats above eight storeys).
//!
//! In the order they are called: `category` and `front` pick wall and front before any other
//! feature plans, `plan` the balconies, closed ends and the storeys a crown takes, `crown`
//! builds on the roof before its plant and reserves the deck, `balconies` hangs those of the
//! second long front, and `build` paints. Paint goes over cells of the wall and accent blocks
//! only, so glass, bands and joints stay as they are.
//! The kits name no crowns or colour fields, so those come from the table in `habit`, by country.

use super::*;
use crate::element_processing::rooftops::RoofDeck;

/// What another feature has put on the building already, which is then left out here.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Taken {
    pub base: bool,
    pub corners: bool,
    /// Flush tones the walls carry beside their own block.
    pub tones: i32,
    pub cap: bool,
    pub coolers: bool,
}

/// Most flush tones on a wall beside its own block.
const MOST_TONES: i32 = 3;

/// What `plan` settled, kept with the building.
#[derive(Clone, Debug, Default)]
pub(in super::super) struct Kit {
    /// Runs of wall that have no windows, by their number along the ring.
    pub(in super::super) blind_runs: Vec<usize>,
    /// The crown and how many storeys high it is.
    crown: Option<(Crown, i32)>,
    /// Storeys the crown took out of the building.
    given: i32,
    flat_roof: bool,
    /// The glass of a high tower's curtain wall, where it has one.
    tint: Option<Block>,
}

impl Kit {
    pub(in super::super) fn on(roof: RoofType) -> Self {
        Self {
            flat_roof: roof == RoofType::Flat,
            ..Self::default()
        }
    }
}

/// Storeys from which a block of flats is a tower here.
const TALL: i32 = 8;
/// Storeys from which a slab in a panel estate takes a colour field.
const PANEL_SLAB: i32 = 4;
/// Storeys from which a roof carries a crown.
const CROWNED: i32 = 12;
/// Widest end wall, in blocks, that a slab closes.
const END_WALL: f64 = 15.0;
/// Storeys from which a tower may be walled in glass.
const GLASS_TOWER: i32 = 25;
/// Blue, teal, grey and bronze.
/// Blue, teal and light grey, and bronze for one tower in ten. Two cells side by side or one
/// above the other in the map's plane never take the same entry twice.
const TINTS: [Block; 10] = [
    LIGHT_BLUE_STAINED_GLASS,
    CYAN_STAINED_GLASS,
    LIGHT_GRAY_STAINED_GLASS,
    LIGHT_BLUE_STAINED_GLASS,
    CYAN_STAINED_GLASS,
    LIGHT_GRAY_STAINED_GLASS,
    LIGHT_BLUE_STAINED_GLASS,
    BROWN_STAINED_GLASS,
    CYAN_STAINED_GLASS,
    LIGHT_GRAY_STAINED_GLASS,
];
/// Blocks a side of the squares the tints are dealt over, about a tower and its plaza.
const TINT_CELL: i32 = 48;

/// Countries that build high in one manner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Land {
    Soviet,
    Panel,
    Korea,
    Japan,
    HongKong,
    China,
    SouthEast,
    India,
    Gulf,
    Brazil,
    /// Spanish America and the eastern Mediterranean.
    Warm,
    Africa,
    NewWorld,
    West,
}

impl Land {
    /// The country leads every style's name.
    fn of(style: &str) -> Self {
        let (country, rest) = style.split_once('-').unwrap_or((style, ""));
        match country {
            "ru" | "ua" | "by" | "kz" | "kg" | "tj" | "tm" | "uz" | "ge" | "am" | "az" | "mn" => {
                Self::Soviet
            }
            "ro" | "md" | "bg" | "pl" | "cz" | "sk" | "hu" | "rs" | "ba" | "me" | "mk" | "xk"
            | "al" | "hr" | "si" | "ee" | "lv" | "lt" | "example" => Self::Panel,
            "kr" | "kp" => Self::Korea,
            "jp" => Self::Japan,
            "hk" | "mo" => Self::HongKong,
            "cn" if rest == "guangdong" => Self::HongKong,
            "cn" => Self::China,
            "tw" | "sg" | "id" | "my" | "bn" | "th" | "ph" | "vn" | "kh" | "la" | "mm" | "tl" => {
                Self::SouthEast
            }
            "in" | "bd" | "pk" | "lk" | "np" | "mv" | "bt" => Self::India,
            "ae" | "qa" | "kw" | "bh" | "sa" | "om" | "ye" | "gulf" | "iq" | "ir" => Self::Gulf,
            "br" => Self::Brazil,
            "mx" | "gt" | "sv" | "hn" | "ni" | "cr" | "pa" | "bz" | "central" | "co" | "ve"
            | "ec" | "pe" | "bo" | "py" | "cl" | "ar" | "uy" | "cu" | "do" | "ht" | "pr" | "jm"
            | "il" | "lb" | "tr" | "jo" | "ps" | "sy" | "cy" | "af" => Self::Warm,
            "us" | "ca" | "au" | "nz" => Self::NewWorld,
            "wac" | "ke" | "ug" | "tz" | "rw" | "bi" | "et" | "so" | "dj" | "er" | "sd" | "ss"
            | "za" | "na" | "bw" | "ls" | "sz" | "zw" | "zm" | "mw" | "mz" | "ao" | "cd" | "cg"
            | "ga" | "cm" | "gh" | "ng" | "ci" | "sn" | "ml" | "mg" | "eg" | "ly" | "dz" | "tn"
            | "ma" | "cf" | "bf" | "ne" | "td" | "mr" | "gq" | "st" | "gm" | "cv" | "mu" | "km"
            | "re" | "yt" | "sc" | "eh" => Self::Africa,
            _ => Self::West,
        }
    }
}

/// Where the second tone goes on a front.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Motif {
    Plain,
    /// Both ends of every long front.
    Corners,
    /// One field up the middle of every front.
    Middle,
    /// The spandrels of every other stack of windows.
    Stacks,
    /// The stairs, or a stack every sixteen blocks.
    Stairs,
    /// Every storey line.
    Lines,
    /// The end walls of a slab.
    Ends,
    /// Fields two bays wide and three storeys high in two tones.
    Patches,
    /// The bands under the windows alone, where the wall itself is mapped.
    Spandrels,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Crown {
    None,
    /// Lift heads along a slab.
    Heads,
    /// A plant room in the middle with a tank on top.
    Tank,
    /// An open frame along the roof's edge.
    Frame,
    /// A plant room with a mast.
    Spire,
}

/// How a land builds its high flats and offices. Shares are 0 to 1, the other numbers weights.
struct Habit {
    motifs: &'static [(Motif, u32)],
    /// Light to mid tones: near-black bands on pale towers are rare in life.
    tones: &'static [Block],
    blank_ends: f64,
    /// A base of two storeys or more in a darker stone.
    base: f64,
    bases: &'static [Block],
    /// Dark rows along the top.
    cap: f64,
    /// Flats that show condensers.
    units: f64,
    crowns: &'static [(Crown, u32)],
    office_crowns: &'static [(Crown, u32)],
}

/// Storey lines run round the whole house, where a strong tone shouts.
const LINE_TONES: &[Block] = &[SMOOTH_STONE, STRIPPED_POPLAR_LOG];
const DARK_BASES: &[Block] = &[POLISHED_ANDESITE, CYAN_TERRACOTTA];
const WARM_BASES: &[Block] = &[POLISHED_GRANITE, LIGHT_GRAY_TERRACOTTA];

fn habit(land: Land) -> Habit {
    use {Crown as C, Motif as M};
    let quiet = Habit {
        motifs: &[
            (M::Plain, 60),
            (M::Stacks, 15),
            (M::Stairs, 15),
            (M::Ends, 10),
        ],
        tones: &[
            SMOOTH_STONE,
            POLISHED_ANDESITE,
            LIGHT_GRAY_TERRACOTTA,
            WHITE_CONCRETE,
        ],
        blank_ends: 0.15,
        base: 0.2,
        bases: DARK_BASES,
        cap: 0.0,
        units: 0.0,
        crowns: &[(C::None, 60), (C::Heads, 40)],
        office_crowns: &[(C::None, 60), (C::Tank, 25), (C::Frame, 15)],
    };
    match land {
        Land::Soviet => Habit {
            motifs: &[
                (M::Patches, 30),
                (M::Stacks, 25),
                (M::Stairs, 15),
                (M::Ends, 15),
                (M::Lines, 20),
            ],
            tones: &[
                TERRACOTTA,
                BRICK,
                LIGHT_BLUE_TERRACOTTA,
                LIGHT_GRAY_TERRACOTTA,
                SMOOTH_STONE,
            ],
            blank_ends: 0.4,
            base: 0.25,
            cap: 0.35,
            units: 0.3,
            crowns: &[(C::Heads, 80), (C::None, 20)],
            ..quiet
        },
        Land::Panel => Habit {
            motifs: &[
                (M::Lines, 15),
                (M::Stairs, 25),
                (M::Ends, 25),
                (M::Stacks, 25),
                (M::Plain, 10),
            ],
            tones: &[
                PINK_TERRACOTTA,
                TERRACOTTA,
                LIGHT_GRAY_TERRACOTTA,
                SMOOTH_STONE,
            ],
            blank_ends: 0.4,
            units: 0.2,
            crowns: &[(C::Heads, 80), (C::None, 20)],
            ..quiet
        },
        Land::Korea => Habit {
            motifs: &[(M::Ends, 70), (M::Corners, 30)],
            tones: &[
                LIGHT_GRAY_TERRACOTTA,
                LIGHT_BLUE_TERRACOTTA,
                POLISHED_ANDESITE,
                CYAN_TERRACOTTA,
            ],
            blank_ends: 0.75,
            base: 0.5,
            crowns: &[(C::Heads, 70), (C::Frame, 30)],
            ..quiet
        },
        Land::Japan => Habit {
            motifs: &[(M::Plain, 70), (M::Ends, 20), (M::Corners, 10)],
            tones: &[
                LIGHT_GRAY_TERRACOTTA,
                WHITE_CONCRETE,
                POLISHED_ANDESITE,
                SMOOTH_STONE,
            ],
            ..quiet
        },
        Land::HongKong => Habit {
            motifs: &[(M::Stacks, 60), (M::Middle, 20), (M::Corners, 20)],
            tones: &[
                PINK_TERRACOTTA,
                YELLOW_TERRACOTTA,
                WHITE_TERRACOTTA,
                LIGHT_BLUE_TERRACOTTA,
                ORANGE_TERRACOTTA,
                LIME_TERRACOTTA,
            ],
            blank_ends: 0.0,
            base: 0.85,
            units: 0.9,
            crowns: &[(C::Tank, 80), (C::None, 20)],
            office_crowns: &[(C::None, 40), (C::Frame, 40), (C::Tank, 20)],
            ..quiet
        },
        Land::China => Habit {
            motifs: &[
                (M::Corners, 50),
                (M::Middle, 15),
                (M::Stacks, 15),
                (M::Lines, 10),
                (M::Plain, 10),
            ],
            tones: &[BRICK, TERRACOTTA, LIGHT_GRAY_TERRACOTTA, YELLOW_TERRACOTTA],
            base: 0.7,
            bases: WARM_BASES,
            units: 0.7,
            crowns: &[(C::Frame, 45), (C::Tank, 40), (C::Heads, 15)],
            office_crowns: &[(C::Frame, 50), (C::Tank, 20), (C::None, 30)],
            ..quiet
        },
        Land::SouthEast => Habit {
            motifs: &[
                (M::Middle, 40),
                (M::Corners, 25),
                (M::Lines, 15),
                (M::Plain, 20),
            ],
            tones: &[
                LIGHT_GRAY_TERRACOTTA,
                TERRACOTTA,
                POLISHED_ANDESITE,
                SMOOTH_STONE,
            ],
            base: 0.6,
            units: 0.5,
            crowns: &[(C::Tank, 70), (C::Frame, 15), (C::None, 15)],
            office_crowns: &[(C::Frame, 35), (C::Spire, 15), (C::Tank, 25), (C::None, 25)],
            ..quiet
        },
        Land::India => Habit {
            motifs: &[
                (M::Middle, 30),
                (M::Lines, 25),
                (M::Stacks, 20),
                (M::Corners, 25),
            ],
            tones: &[
                LIGHT_GRAY_TERRACOTTA,
                TERRACOTTA,
                YELLOW_TERRACOTTA,
                POLISHED_ANDESITE,
            ],
            base: 0.5,
            units: 0.6,
            crowns: &[(C::Tank, 80), (C::Frame, 10), (C::None, 10)],
            ..quiet
        },
        Land::Gulf => Habit {
            motifs: &[(M::Corners, 40), (M::Middle, 35), (M::Plain, 25)],
            tones: &[
                SMOOTH_SANDSTONE,
                WHITE_CONCRETE,
                LIGHT_GRAY_TERRACOTTA,
                SMOOTH_STONE,
            ],
            blank_ends: 0.0,
            base: 0.6,
            bases: &[SMOOTH_SANDSTONE, POLISHED_GRANITE, POLISHED_ANDESITE],
            units: 0.1,
            crowns: &[(C::Frame, 40), (C::Spire, 25), (C::Tank, 25), (C::None, 10)],
            office_crowns: &[(C::Frame, 45), (C::Spire, 25), (C::None, 30)],
            ..quiet
        },
        Land::Brazil => Habit {
            motifs: &[
                (M::Middle, 45),
                (M::Corners, 25),
                (M::Ends, 15),
                (M::Plain, 15),
            ],
            tones: &[
                BRICK,
                RED_TERRACOTTA,
                LIGHT_GRAY_TERRACOTTA,
                POLISHED_ANDESITE,
                TERRACOTTA,
            ],
            blank_ends: 0.4,
            units: 0.2,
            crowns: &[(C::Tank, 85), (C::None, 15)],
            ..quiet
        },
        Land::Warm => Habit {
            motifs: &[
                (M::Middle, 25),
                (M::Corners, 20),
                (M::Lines, 20),
                (M::Plain, 35),
            ],
            tones: &[
                BRICK,
                LIGHT_GRAY_TERRACOTTA,
                POLISHED_ANDESITE,
                SMOOTH_STONE,
                WHITE_CONCRETE,
            ],
            units: 0.15,
            crowns: &[(C::Tank, 60), (C::None, 40)],
            ..quiet
        },
        Land::Africa => Habit {
            motifs: &[
                (M::Middle, 30),
                (M::Lines, 30),
                (M::Corners, 15),
                (M::Plain, 25),
            ],
            tones: &[STRIPPED_POPLAR_LOG, SMOOTH_SANDSTONE, SMOOTH_STONE],
            units: 0.4,
            crowns: &[(C::Tank, 65), (C::None, 35)],
            ..quiet
        },
        Land::NewWorld | Land::West => quiet,
    }
}

/// Everything the build pass adds to one building.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Dress {
    motif: Motif,
    tone: Block,
    /// Third tone of the patches.
    other: Block,
    /// Stone of the base and its storeys.
    base: Option<(Block, i32)>,
    cap: Option<Block>,
    units: bool,
}

/// Whether a tone can be told from the wall. A block with no known colour passes.
fn stands_out(wall: Block, tone: Block) -> bool {
    let lab = |b: Block| {
        let known = FACADE_TONES.iter().find(|t| t.0 == b)?;
        Some(crate::colors::oklab_components(&known.1))
    };
    wall != tone
        && lab(wall)
            .zip(lab(tone))
            .is_none_or(|(a, b)| crate::colors::oklab_distance_lab(a, b) >= 0.1 * 0.1)
}

/// Storeys of a building, those a crown took among them, so every step decides alike.
fn storeys(config: &BuildingConfig) -> i32 {
    config.storeys() + config.towers.given
}

fn roll(config: &BuildingConfig, salt: u64) -> impl RngExt {
    element_rng(config.style_seed ^ (0x70E3_0000_0000_0000 | salt))
}

fn weighted<T: Copy>(rng: &mut impl RngExt, list: &[(T, u32)]) -> T {
    let total: u32 = list.iter().map(|v| v.1).sum();
    let mut at = rng.random_range(0..total);
    for &(value, weight) in list {
        if at < weight {
            return value;
        }
        at -= weight;
    }
    list[0].0
}

/// Whether the building holds flats. One with no type of its own and over thirty storeys is
/// taken for an office.
fn is_flats(look: &Regional, tags: &HashMap<String, String>, storeys: i32) -> bool {
    look.usage == Use::Flats && (typed_flats(tags) || storeys <= 30)
}

fn typed_flats(tags: &HashMap<String, String>) -> bool {
    ["building", "building:part"].iter().any(|k| {
        tags.get(*k)
            .is_some_and(|v| matches!(v.as_str(), "apartments" | "residential" | "dormitory"))
    })
}

/// Whether the map names the colour of the walls or a material that shows. Concrete, panels and
/// render take any paint.
fn mapped_walls(tags: &HashMap<String, String>) -> bool {
    let painted = |v: &String| {
        matches!(
            v.as_str(),
            "concrete" | "reinforced_concrete" | "panel" | "panels" | "plaster" | "cement_block"
        )
    };
    ["building:colour", "colour"]
        .iter()
        .any(|k| tags.contains_key(*k))
        || [
            "building:material",
            "building:facade:material",
            "facade:material",
        ]
        .iter()
        .any(|k| tags.get(*k).is_some_and(|v| !painted(v)))
}

/// Whether the condensers here are this package's.
fn hangs_units(config: &BuildingConfig, land: Land, flats: bool, taken: Taken) -> bool {
    flats
        && !taken.coolers
        && storeys(config) >= TALL
        && roll(config, 7).random_bool(habit(land).units)
}

/// The crown drawn for a building, whatever its height.
fn crown_of(config: &BuildingConfig, habit: &Habit, flats: bool) -> Crown {
    let list = if flats {
        habit.crowns
    } else {
        habit.office_crowns
    };
    weighted(&mut roll(config, 1), list)
}

fn dress(config: &BuildingConfig, look: &Regional, land: Land, flats: bool, taken: Taken) -> Dress {
    let habit = habit(land);
    let wall = config.wall_block;
    let mut rng = roll(config, 2);
    let mut pick = |list: &[Block], not: Block| {
        let clear = |b: &Block| *b != not && stands_out(wall, *b);
        let clear: Vec<Block> = list.iter().copied().filter(clear).collect();
        let list = if clear.is_empty() { list } else { &clear };
        list[rng.random_range(0..list.len())]
    };
    let own = pick(habit.tones, AIR);
    let other = pick(habit.tones, own);
    let base = pick(habit.bases, AIR);
    let tone = walls::beside(Some(*look), Field::WallsAccent, wall)
        // Yellow terracotta is mustard, too loud for a tower.
        .filter(|&b| b != YELLOW_TERRACOTTA && stands_out(wall, b))
        .filter(|_| roll(config, 3).random_bool(0.6))
        .unwrap_or(own);
    let n = storeys(config);
    let glass = is_glass_wall(wall);
    let mut motif = weighted(&mut roll(config, 4), habit.motifs);
    // Rainscreen panels in three tones came with this century.
    let new = look.age == Age::Since1990 || (look.age == Age::Unknown && n >= 16);
    if motif == Motif::Patches && !new {
        motif = Motif::Stacks;
    }
    // Offices keep to one tone but for the odd dark corner.
    if glass
        || (!flats && !matches!(motif, Motif::Corners | Motif::Middle))
        || (taken.corners && motif == Motif::Corners)
    {
        motif = Motif::Plain;
    }
    // Past three tones a front is a patchwork.
    let room = MOST_TONES - taken.tones;
    if room < 1 {
        motif = Motif::Plain;
    }
    let room = room - i32::from(motif != Motif::Plain);
    let line = pick(LINE_TONES, AIR);
    let tone = if motif == Motif::Lines { line } else { tone };
    let share = |salt: u64, p: f64| roll(config, salt).random_bool(p);
    Dress {
        motif,
        tone,
        other,
        base: (!glass && !taken.base && room > 0 && n >= TALL && share(5, habit.base))
            .then_some((base, if n >= 25 { 3 } else { 2 })),
        cap: (flats && !glass && !taken.cap && room > 1 && n >= TALL && share(6, habit.cap))
            .then_some(LIGHT_GRAY_TERRACOTTA),
        units: hangs_units(config, land, flats, taken),
    }
}

/// The families the engine draws from thirty storeys up.
fn drawn(category: BuildingCategory) -> bool {
    matches!(
        category,
        BuildingCategory::GlassySkyscraper
            | BuildingCategory::GlassCornerSkyscraper
            | BuildingCategory::GridSkyscraper
            | BuildingCategory::ContemporarySkyscraper
            | BuildingCategory::ModernSkyscraper
    )
}

/// The category of a tower. Mapped flats of any height are flats, and an office whose region
/// builds in bands or all of glass keeps only the drawn families that look so.
pub(in super::super) fn category(
    look: Option<Regional>,
    category: BuildingCategory,
    tags: &HashMap<String, String>,
) -> BuildingCategory {
    use crate::osm_parser::{building_style_hint, StyleHint};
    use BuildingCategory as C;
    let Some(look) = look.filter(|_| drawn(category)) else {
        return category;
    };
    if building_style_hint(tags) != StyleHint::None {
        return category;
    }
    let keeps = if typed_flats(tags) && look.usage == Use::Flats {
        false
    } else if tags.contains_key("building:part")
        || tags.contains_key("roof:shape")
        || mapped_walls(tags)
        || prewar(&look)
    {
        true
    } else {
        match look.word(Field::WindowsShape) {
            Some("ribbon") => category == C::ModernSkyscraper,
            Some("full_wall") => {
                matches!(category, C::GlassySkyscraper | C::GlassCornerSkyscraper)
            }
            _ => true,
        }
    };
    if keeps {
        category
    } else {
        C::TallBuilding
    }
}

fn prewar(look: &Regional) -> bool {
    matches!(look.age, Age::Pre1900 | Age::To1945)
}

/// Wall and front, before any other feature plans on them.
pub(super) fn front(config: &mut BuildingConfig, element: &ProcessedWay, look: &Regional) {
    front_in(
        config,
        element,
        look,
        Land::of(style::style_name(look.style)),
    );
}

fn front_in(config: &mut BuildingConfig, element: &ProcessedWay, look: &Regional, land: Land) {
    let Some(flats) = concerns(config, element, look) else {
        return;
    };
    let glass = tower_tint(config, element, look, land);
    if let Some(tint) = glass.filter(|_| drawn_glass(config, element)) {
        curtain_tower(config, tint);
        return;
    }
    if config.several || mapped_walls(&element.tags) || drawn(config.category) {
        return;
    }
    if !flats {
        plan_office(config, look);
        return;
    }
    // High flats stand painted white even where the streets around are brick.
    if land == Land::Korea && storeys(config) >= CROWNED && look.place != Place::Estate {
        let estate = Regional::new(
            look.style,
            Place::Estate,
            look.age,
            look.usage,
            config.style_seed,
        );
        if let Some(wall) = estate.block(Field::WallsWall) {
            config.wall_block = wall;
        }
    }
}

/// Whether the generator or the map has the walls of glass; other towers keep their grid.
fn drawn_glass(config: &BuildingConfig, element: &ProcessedWay) -> bool {
    use BuildingCategory as C;
    !config.several
        || matches!(
            config.category,
            C::GlassySkyscraper | C::GlassCornerSkyscraper | C::GridSkyscraper
        )
        || walls_mapped_glass(&element.tags) == Some(true)
}

/// How many in a hundred high towers of a land are all glass, of those built since 1990.
fn glass_share(land: Land) -> u32 {
    match land {
        Land::Gulf => 85,
        Land::West | Land::NewWorld => 75,
        Land::China | Land::HongKong | Land::SouthEast => 70,
        Land::Africa => 65,
        Land::India | Land::Warm => 60,
        Land::Panel => 60,
        Land::Soviet | Land::Japan | Land::Brazil => 50,
        Land::Korea => 40,
    }
}

/// The tint of a high tower walled in glass, if this one is. What the map says of its walls
/// always wins: a colour, or a material that is not glass.
fn tower_tint(
    config: &BuildingConfig,
    element: &ProcessedWay,
    look: &Regional,
    land: Land,
) -> Option<Block> {
    use BuildingCategory as C;
    let tags = &element.tags;
    let coloured = ["building:colour", "colour"]
        .iter()
        .any(|k| tags.contains_key(*k));
    let glass_already = matches!(
        config.category,
        C::GlassySkyscraper | C::GlassCornerSkyscraper | C::GridSkyscraper
    );
    if coloured
        || walls_mapped_glass(tags) == Some(false)
        || storeys(config) < GLASS_TOWER
        || prewar(look)
    {
        return None;
    }
    if !glass_already && walls_mapped_glass(tags).is_none() {
        let mut share = glass_share(land);
        // Offices that high are reclad or built new; only older flats mostly keep their walls.
        if offices(tags) {
            share = share.max(90);
        } else if look.age == Age::To1990 {
            share /= 2;
        }
        // Homes keep their walls more often than offices.
        if typed_flats(tags) {
            share /= 3;
        }
        if !roll(config, 10).random_bool(f64::from(share) / 100.0) {
            return None;
        }
    }
    // The parts of one building take one tint; towers beside each other take different ones.
    let index = if tags.contains_key("building:part") || element.nodes.is_empty() {
        roll(config, 11).random_range(0..TINTS.len())
    } else {
        let n = element.nodes.len() as i64;
        let x = (element.nodes.iter().map(|p| i64::from(p.x)).sum::<i64>() / n) as i32;
        let z = (element.nodes.iter().map(|p| i64::from(p.z)).sum::<i64>() / n) as i32;
        (x.div_euclid(TINT_CELL) + 2 * z.div_euclid(TINT_CELL)).rem_euclid(TINTS.len() as i32)
            as usize
    };
    Some(TINTS[index])
}

fn curtain_tower(config: &mut BuildingConfig, tint: Block) {
    config.towers.tint = Some(tint);
    match config.category {
        // Drawn as glass already: only the colour is settled here.
        BuildingCategory::GlassySkyscraper | BuildingCategory::GlassCornerSkyscraper => {
            config.wall_block = tint;
        }
        BuildingCategory::GridSkyscraper => {
            config.wall_block = tint;
            config.window_block = tint;
        }
        _ => {
            let mut rng = roll(config, 8);
            strip_dressing(config);
            curtain(config, tint, &mut rng);
            // Bronze reads heavy: a pale frame lightens it.
            if tint == BROWN_STAINED_GLASS {
                config.accent_block = LIGHT_GRAY_CONCRETE;
            }
        }
    }
}

fn offices(tags: &HashMap<String, String>) -> bool {
    ["building", "building:use", "building:part"]
        .iter()
        .any(|k| {
            matches!(
                tags.get(*k).map(String::as_str),
                Some("office" | "commercial")
            )
        })
}

/// The dressing of a masonry wall has no place on a front of glass or bands.
fn strip_dressing(config: &mut BuildingConfig) {
    config.wall_depth_style = WallDepthStyle::None;
    config.window_frame = None;
    config.window_reveal = None;
    config.window_head = None;
    config.window_pane = None;
    config.window_panel = None;
    config.floor_band = None;
    config.pilasters = None;
    config.shutters = None;
    config.sunshade = None;
    config.coursed = false;
    config.surrounds = false;
    config.rustication = false;
    config.dressed = false;
    config.top_treatment = false;
    config.piano_nobile = false;
    config.axis = None;
}

/// The whole wall of glass, with a thin frame.
fn curtain(config: &mut BuildingConfig, glass: Block, rng: &mut impl RngExt) {
    config.wall_block = glass;
    config.window_block = glass;
    config.accent_block = if rng.random_bool(0.5) {
        curtain_frame_for(glass)
    } else {
        GRAY_CONCRETE
    };
    config.has_windows = false;
    config.use_accent_lines = true;
    if config.recess_windows {
        config.shell_glass = ShellGlass::Backed;
        config.bays = curtain_rhythm(config.style_seed, config.era);
    }
}

/// An office front in bands or all of glass, as the kit has it.
fn plan_office(config: &mut BuildingConfig, look: &Regional) {
    let bands = match look.word(Field::WindowsShape) {
        Some("full_wall") => false,
        Some("ribbon") => true,
        _ => return,
    };
    if storeys(config) < 5 || prewar(look) {
        return;
    }
    let mut rng = roll(config, 8);
    strip_dressing(config);
    if bands {
        config.window_archetype = WindowArchetype::Ribbon;
        config.bays = WindowArchetype::Ribbon.rhythm();
        // One row of wall a storey on some, two on the rest.
        config.use_horizontal_windows = rng.random_bool(0.5);
        config.accent_block = config.wall_block;
        config.use_accent_lines = false;
        return;
    }
    let window = config.window_block;
    let glass = curtain_glass(window);
    curtain(config, glass, &mut rng);
    config.window_block = window;
}

/// The glass of the windows as a whole wall, where it is one.
fn curtain_glass(glass: Block) -> Block {
    if glass != GLASS && is_glass_wall(glass) {
        glass
    } else {
        GRAY_STAINED_GLASS
    }
}

/// Balconies of a high block of flats, which the engine leaves to lower ones.
fn plan_balconies(config: &mut BuildingConfig, look: &Regional) {
    let wall_kit = config.balcony_kit;
    let Some((band, kit, french)) = balconies::pick(
        Some(*look),
        BuildingCategory::Residential,
        storeys(config),
        true,
        true,
        PALE_PARAPET,
    ) else {
        return;
    };
    config.balcony_band = band;
    config.balcony_kit = kit.unwrap_or(wall_kit);
    config.french_windows = french;
    config.balcony_flats = true;
    config.balconies_before = None;
}

/// Whether anything here is for the building, and whether it holds flats.
fn concerns(config: &BuildingConfig, element: &ProcessedWay, look: &Regional) -> Option<bool> {
    if !config.is_ground_level
        || !(ordinary(config.category) || drawn(config.category))
        || !config.facade_shell.is_empty()
    {
        return None;
    }
    let n = storeys(config);
    let flats = is_flats(look, &element.tags, n);
    let office = !flats
        && n >= 5
        && (look.place == Place::Business
            || look.usage == Use::Office
            || (look.usage == Use::Flats && n > 30));
    let slab = flats && look.place == Place::Estate && n >= PANEL_SLAB;
    (office || slab || (flats && n >= TALL)).then_some(flats)
}

/// Balconies, closed ends and the storeys of the crown, once every other feature has planned.
pub(super) fn plan(
    config: &mut BuildingConfig,
    element: &ProcessedWay,
    facade: &FacadePlan,
    look: &Regional,
    taken: Taken,
) {
    plan_in(
        config,
        element,
        facade,
        look,
        Land::of(style::style_name(look.style)),
        taken,
    );
}

fn plan_in(
    config: &mut BuildingConfig,
    element: &ProcessedWay,
    facade: &FacadePlan,
    look: &Regional,
    land: Land,
    taken: Taken,
) {
    let Some(flats) = concerns(config, element, look) else {
        return;
    };
    let habit = habit(land);
    let n = storeys(config);
    if flats {
        let banded = matches!(
            config.balcony_band,
            BalconyBand::EveryBay | BalconyBand::Alternating | BalconyBand::Run
        );
        if n >= TALL
            && !(banded && config.balcony_housing())
            && config.punched_windows()
            && balcony_label(&element.tags).is_none()
        {
            plan_balconies(config, look);
        }
        // Single balconies need five straight blocks, which a wall off the grid seldom has. A
        // run follows it up to a slope; past that the odd stack would be all there is.
        if n >= TALL
            && matches!(
                config.balcony_band,
                BalconyBand::EveryBay | BalconyBand::Alternating
            )
        {
            let slope = slope(&element.nodes);
            let steepest = f64::from(RUN_MAX_SLOPE.0) / f64::from(RUN_MAX_SLOPE.1);
            if slope > steepest {
                config.balcony_band = BalconyBand::Bare;
            } else if slope >= 1.0 / 20.0 {
                config.balcony_band = BalconyBand::Run;
            }
        }
        // The rooms look out over the long fronts alone.
        if !element.tags.contains_key("building:part")
            && n >= PANEL_SLAB
            && roll(config, 9).random_bool(habit.blank_ends)
        {
            config.towers.blind_runs = end_walls(element, config, facade);
        }
        if hangs_units(config, land, flats, taken) {
            config.split_units = false;
        }
    } else if config.towers.tint.is_none()
        && !config.has_windows
        && is_glass_wall(config.wall_block)
        && !drawn(config.category)
    {
        // The windows may have tinted their glass since `front`.
        config.wall_block = curtain_glass(config.window_block);
    }
    plan_crown(config, element, look, &habit, flats);
}

/// Picks the crown, if the roof takes one, and the storeys it comes out of.
fn plan_crown(
    config: &mut BuildingConfig,
    element: &ProcessedWay,
    look: &Regional,
    habit: &Habit,
    flats: bool,
) {
    let tags = &element.tags;
    let n = storeys(config);
    let crown = crown_of(config, habit, flats);
    let storeys = match crown {
        Crown::None => return,
        Crown::Heads => 1,
        Crown::Frame => 1 + i32::from(n >= 30),
        Crown::Tank | Crown::Spire => 1 + i32::from(n >= 20),
    };
    if n < (if crown == Crown::Heads { TALL } else { CROWNED })
        || !config.towers.flat_roof
        || tags.contains_key("building:part")
        || tags.contains_key("roof:shape")
        || config.category == BuildingCategory::Hospital
        || prewar(look)
    {
        return;
    }
    let mapped = parse_building_height_tag(tags).is_some();
    // Storeys mapped with the height leave a crown none to take, and out of the drawn families
    // the engine carves its own. What every roof carries may still stand there.
    let fixed = mapped && (tags.contains_key("building:levels") || drawn(config.category));
    if crown == Crown::Frame {
        if fixed || drawn(config.category) || !config.has_parapet {
            return;
        }
        // The frame stands where the parapet would.
        config.has_parapet = false;
    }
    if mapped && !fixed {
        config.building_height -= storeys * config.floor_cycle;
        config.towers.given = storeys;
    }
    config.towers.crown = Some((crown, if fixed { 1 } else { storeys }));
}

/// Builds the crown on a flat roof ahead of its plant, and takes its cells off the deck.
pub(in super::super) fn crown(
    editor: &mut WorldEditor,
    deck: &mut RoofDeck,
    config: &BuildingConfig,
    element: &ProcessedWay,
    cells: &[(i32, i32)],
) {
    if let Some(look) = config.regional {
        let land = Land::of(style::style_name(look.style));
        for (x, z) in crown_in(editor, config, element, cells, &look, land) {
            deck.reserve(x, z, 1, 1);
        }
    }
}

/// Builds the crown; the cells it stands on.
fn crown_in(
    editor: &mut WorldEditor,
    config: &BuildingConfig,
    element: &ProcessedWay,
    cells: &[(i32, i32)],
    look: &Regional,
    land: Land,
) -> Vec<(i32, i32)> {
    let Some((crown, storeys)) = config.towers.crown else {
        return Vec::new();
    };
    let flats = is_flats(look, &element.tags, 0);
    let dress = dress(config, look, land, flats, super::taken(config, look));
    let tone = if dress.motif == Motif::Plain || mapped_walls(&element.tags) {
        crown_block(config)
    } else {
        dress.tone
    };
    let mut roof = Roof {
        editor,
        config,
        element,
        cells,
        y: config.start_y_offset + config.building_height + config.abs_terrain_offset + 2,
        rows: storeys * config.floor_cycle.max(3),
        built: Vec::new(),
    };
    match crown {
        Crown::Frame => roof.frame(),
        Crown::Heads => roof.heads(tone),
        Crown::Tank => roof.plant(tone, false),
        Crown::Spire => roof.plant(tone, true),
        Crown::None => {}
    }
    roof.built
}

/// Whether the long fronts step off the grid, as rise over length.
fn slope(nodes: &[ProcessedNode]) -> f64 {
    let (.., (ux, uz)) = long_axis(nodes);
    ux.abs().min(uz.abs()) / ux.abs().max(uz.abs())
}

/// The runs of the end walls of a slab away from its street, which it closes.
fn end_walls(element: &ProcessedWay, config: &BuildingConfig, facade: &FacadePlan) -> Vec<usize> {
    let columns = facade_columns(&element.nodes, config);
    let (long, deep, _) = long_axis(&element.nodes);
    if deep > END_WALL || long < 1.8 * deep {
        return Vec::new();
    }
    let kept =
        |c: &WallColumn| (facade.is_front(c.x, c.z) && !c.corner()) || facade.is_door(c.x, c.z);
    let street: FnvHashSet<usize> = columns.iter().filter(|c| kept(c)).map(|c| c.run).collect();
    let mut runs: Vec<usize> = columns
        .iter()
        .filter(|c| f64::from(c.upper.len) < 0.55 * long && c.upper.len >= 5)
        .map(|c| c.run)
        .filter(|run| !street.contains(run))
        .collect();
    runs.sort_unstable();
    runs.dedup();
    runs
}

/// Hangs the balconies of the second long front, before anything asks where balconies hang.
pub(super) fn balconies(editor: &mut WorldEditor, site: &Site, look: &Regional) {
    if !site.is_part()
        && concerns(site.config, site.element, look) == Some(true)
        && storeys(site.config) >= TALL
    {
        let columns = facade_columns(&site.element.nodes, site.config);
        hang_on_the_back(editor, site, &columns);
    }
}

/// Paints the finished house.
pub(super) fn build(editor: &mut WorldEditor, site: &Site, look: &Regional, taken: Taken) {
    build_in(
        editor,
        site,
        look,
        Land::of(style::style_name(look.style)),
        taken,
    );
}

fn build_in(editor: &mut WorldEditor, site: &Site, look: &Regional, land: Land, taken: Taken) {
    let config = site.config;
    // The drawn families come with a front of their own.
    // So does a wall of glass, which tones and fields would paint over.
    if site.is_part() || drawn(config.category) || config.towers.tint.is_some() {
        return;
    }
    let Some(flats) = concerns(config, site.element, look) else {
        return;
    };
    let mut dress = dress(config, look, land, flats, taken);
    if mapped_walls(&site.element.tags) {
        dress.motif = if flats && config.accent_block != config.wall_block {
            Motif::Spandrels
        } else {
            Motif::Plain
        };
        dress.base = None;
        dress.cap = None;
    }
    let columns = facade_columns(&site.element.nodes, config);
    paint(editor, site, &columns, &dress);
    if dress.units {
        hang_units(editor, site, &columns);
    }
}

/// Free-standing flats have two long fronts: the balconies of the one the engine picked hang
/// on the side across from it too.
fn hang_on_the_back(editor: &mut WorldEditor, site: &Site, columns: &[WallColumn]) {
    // The longest front the engine gave balconies, by the way it faces.
    let mut fronts: Vec<((i32, i32), usize)> = Vec::new();
    for c in columns.iter().filter(|c| c.normal != (0, 0)) {
        if site.facade.is_balcony_front(c.x, c.z) {
            match fronts.iter_mut().find(|f| f.0 == c.normal) {
                Some(f) => f.1 += 1,
                None => fronts.push((c.normal, 1)),
            }
        }
    }
    let Some(&((nx, nz), _)) = fronts.iter().max_by_key(|f| (f.1, f.0)) else {
        return;
    };
    let (long, ..) = long_axis(&site.element.nodes);
    let mut back = FacadePlan::empty();
    back.has_any_street = true;
    back.sun_columns = columns
        .iter()
        .filter(|c| {
            c.normal == (-nx, -nz)
                // Not the end walls of a slab.
                && f64::from(c.upper.len) >= (0.35 * long).max(10.0)
                && !site.facade.is_balcony_front(c.x, c.z)
                && !site.facade.is_party(c.x, c.z)
                && !site.facade.is_stair(c.x, c.z)
        })
        .map(|c| (c.x, c.z))
        .collect();
    if back.sun_columns.is_empty() {
        return;
    }
    hang_balconies(
        Some(editor),
        site.element,
        site.config,
        site.passages,
        &back,
        Some(site.footprints),
        None,
        false,
    );
}

/// Whether the second tone covers a wall cell, and which.
fn tone_at(
    dress: &Dress,
    config: &BuildingConfig,
    c: &WallColumn,
    stair: bool,
    closed: bool,
    h: i32,
) -> Option<Block> {
    let len = c.upper.len;
    let from_middle = (2 * c.pos + 1 - len).abs();
    let hit = match dress.motif {
        Motif::Plain => false,
        Motif::Corners => len >= 10 && c.pos.min(len - 1 - c.pos) < 2 + i32::from(len >= 24),
        // A run of twelve gets four, one of thirty six.
        Motif::Middle => len >= 8 && from_middle <= (len / 5).clamp(3, 7),
        Motif::Stacks => matches!(c.slot(), BaySlot::Window { bay, .. } if bay % 2 == 0),
        Motif::Stairs => stair || (len >= 24 && (c.pos - 6).rem_euclid(16) < 3),
        Motif::Lines => config.floor_row(h) == 0,
        Motif::Ends => closed,
        Motif::Spandrels => true,
        Motif::Patches => {
            let field = (c.pos.div_euclid(6), storey_of(config, h).div_euclid(3));
            let at = coord_rng(field.0 + 64 * c.run as i32, field.1, config.style_seed)
                .random_range(0..100);
            return match at {
                0..30 => Some(dress.tone),
                30..42 => Some(dress.other),
                _ => None,
            };
        }
    };
    hit.then_some(dress.tone)
}

/// Lays the base, the colour field, the cap and the fins over plain wall cells.
fn paint(editor: &mut WorldEditor, site: &Site, columns: &[WallColumn], dress: &Dress) {
    let config = site.config;
    let wall = config.wall_block;
    let abs = config.abs_terrain_offset;
    let top = config.start_y_offset + config.building_height;
    let shaft = config.ground_floor_top() + 1;
    let base_top = dress
        .base
        .map_or(shaft - 1, |(_, n)| shaft - 1 + (n - 1) * config.floor_cycle);
    let glass = is_glass_wall(wall);
    let (long, _, _) = long_axis(&site.element.nodes);
    // Fins in the plane of a curtain wall whose glass stands in it too.
    let fin = (glass && !config.finned_curtain()).then(|| {
        let mut rng = roll(config, 10);
        let block = curtain_frame_for(wall);
        (block, [0, 3, 4, 6][rng.random_range(0..4)])
    });
    for c in columns {
        if c.normal == (0, 0) || site.facade.is_party(c.x, c.z) || site.passages.contains(c.x, c.z)
        {
            continue;
        }
        if let Some((block, every)) = fin {
            if every > 0 && !c.corner() && c.pos % every == 0 {
                for h in config.lobby_top() + 1..=top {
                    editor.set_block_absolute(
                        block,
                        c.x,
                        h + abs,
                        c.z,
                        Some(&[wall, config.accent_block]),
                        None,
                    );
                }
            }
            continue;
        }
        let stair = site.facade.is_stair(c.x, c.z);
        let closed = config.towers.blind_runs.contains(&c.run)
            || (f64::from(c.upper.len) < 0.4 * long && c.upper.len <= 18);
        for h in config.start_y_offset + 1..=top {
            let block = if h <= base_top {
                dress.base.map(|b| b.0)
            } else if h > top - 2 && dress.cap.is_some() {
                dress.cap
            } else {
                tone_at(dress, config, c, stair, closed, h)
            };
            if let Some(block) = block {
                let over = [wall, config.accent_block];
                // A base is laid on the wall alone, the tones on its spandrels too.
                let over = match dress.motif {
                    _ if h <= base_top => &over[..1],
                    Motif::Spandrels => &over[1..],
                    _ => &over[..],
                };
                editor.set_block_absolute(block, c.x, h + abs, c.z, Some(over), None);
            }
        }
    }
}

/// Condensers in straight columns under every other window stack, some storeys without.
fn hang_units(editor: &mut WorldEditor, site: &Site, columns: &[WallColumn]) {
    let config = site.config;
    let abs = config.abs_terrain_offset;
    let from = config.ground_floor_top() + 1 + config.floor_cycle;
    let top = config.end_row();
    let clear =
        |editor: &WorldEditor, x, y, z| editor.get_block_absolute(x, y, z).is_none_or(|b| b == AIR);
    for c in columns {
        let BaySlot::Window { k: 0, bay, .. } = c.slot() else {
            continue;
        };
        if bay % 2 == 0 || front_blocked(c, config, site.passages, site.facade, None) {
            continue;
        }
        let (x, z) = (c.x + c.normal.0, c.z + c.normal.1);
        if site.foreign(x, z) {
            continue;
        }
        for h in (from..top).filter(|&h| config.floor_row(h) == 0) {
            let y = h + abs;
            if coord_rng(x, z, config.style_seed ^ h as u64).random_bool(0.6)
                && (y - 1..=y + 1).all(|y| clear(editor, x, y, z))
            {
                editor.set_block_absolute(SMOOTH_STONE, x, y, z, Some(&[AIR]), None);
            }
        }
    }
}

/// What a crown is built of: the wall, or the frame of a glass one.
fn crown_block(config: &BuildingConfig) -> Block {
    if is_glass_wall(config.wall_block) {
        curtain_frame_for(config.wall_block)
    } else {
        config.wall_block
    }
}

/// The roof a crown goes up on.
struct Roof<'a, 'e> {
    editor: &'a mut WorldEditor<'e>,
    config: &'a BuildingConfig,
    element: &'a ProcessedWay,
    cells: &'a [(i32, i32)],
    /// First free row.
    y: i32,
    /// Rows the crown fills: whole storeys.
    rows: i32,
    /// Cells the crown stands on.
    built: Vec<(i32, i32)>,
}

impl Roof<'_, '_> {
    fn set(&mut self, block: Block, x: i32, y: i32, z: i32) {
        self.editor
            .set_block_absolute(block, x, y, z, None, Some(&[]));
    }

    /// Posts along the edge of the roof under a beam.
    fn frame(&mut self) {
        let rows = self.rows;
        let block = crown_block(self.config);
        for c in facade_columns(&self.element.nodes, self.config).iter() {
            let post = c.corner() || c.pos % 4 == 0;
            for k in 0..rows {
                if post || k == 0 || k == rows - 1 {
                    self.set(block, c.x, self.y + k, c.z);
                }
            }
            self.built.push((c.x, c.z));
        }
    }

    /// A flat-topped room of `rows` rows of wall over `cells`.
    fn room(&mut self, cells: &FnvHashSet<(i32, i32)>, y: i32, rows: i32, wall: Block) {
        let mut sorted: Vec<_> = cells.iter().copied().collect();
        sorted.sort_unstable();
        for &(x, z) in &sorted {
            let edge = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                .iter()
                .any(|&(dx, dz)| !cells.contains(&(x + dx, z + dz)));
            for k in 0..if edge { rows } else { 0 } {
                self.set(wall, x, y + k, z);
            }
            self.set(SMOOTH_STONE, x, y + rows, z);
        }
        self.built.extend(sorted);
    }

    /// How far along and across the long axis a cell lies from the middle of the roof.
    fn axes(&self) -> impl Fn(i32, i32) -> (f64, f64) {
        let (.., (ux, uz)) = long_axis(&self.element.nodes);
        let span = |f: &dyn Fn(f64, f64) -> f64| {
            let v = || self.cells.iter().map(|&(x, z)| f(x.into(), z.into()));
            (v().fold(f64::MAX, f64::min) + v().fold(f64::MIN, f64::max)) / 2.0
        };
        let along = span(&|x, z| x * ux + z * uz);
        let across = span(&|x, z| z * ux - x * uz);
        move |x, z| {
            let (x, z) = (f64::from(x), f64::from(z));
            (x * ux + z * uz - along, z * ux - x * uz - across)
        }
    }

    /// Lift heads along the ridge of a slab, one a section.
    fn heads(&mut self, wall: Block) {
        let (long, _, _) = long_axis(&self.element.nodes);
        let at = self.axes();
        let dist = roof_edge_distances(self.cells);
        let count = (long / 22.0).round().max(1.0);
        let step = long / count;
        let rows = (self.rows - 1).min(3);
        for i in 0..count as i32 {
            let middle = (f64::from(i) + 0.5 - count / 2.0) * step;
            let cells: FnvHashSet<_> = self
                .cells
                .iter()
                .copied()
                .filter(|&(x, z)| {
                    let (along, across) = at(x, z);
                    dist.get(x, z) >= 2 && (along - middle).abs() <= 2.5 && across.abs() <= 2.0
                })
                .collect();
            if cells.len() >= 9 {
                self.room(&cells, self.y, rows, wall);
            }
        }
    }

    /// A plant room in the middle of the roof, a tank room or a mast on it.
    fn plant(&mut self, tone: Block, spire: bool) {
        let dist = roof_edge_distances(self.cells);
        let at = self.axes();
        let edges = self.cells.iter().map(|&(x, z)| dist.get(x, z));
        let inset = (edges.max().unwrap_or(0) / 2).max(2);
        let (long, _, _) = long_axis(&self.element.nodes);
        let part = |inset: i32, reach: f64| -> FnvHashSet<(i32, i32)> {
            self.cells
                .iter()
                .copied()
                .filter(|&(x, z)| dist.get(x, z) >= inset && at(x, z).0.abs() <= reach)
                .collect()
        };
        let lower = part(inset, long * 0.25);
        let upper = part(inset + 2, long * 0.25 - 2.0);
        if lower.len() < 16 {
            return;
        }
        let wall = crown_block(self.config);
        let cycle = self.config.floor_cycle.max(3);
        let two = !spire && self.rows > cycle && upper.len() >= 9;
        // With its lid a storey; under a tank room the lid is that one's floor.
        let rows = if two { cycle } else { cycle - 1 };
        self.room(&lower, self.y, rows, wall);
        let y = self.y + rows + 1;
        if two {
            self.room(&upper, y, (cycle - 2).max(2), tone);
        }
        // A mast is no part of a mapped height.
        if let Some(&(x, z)) = lower.iter().filter(|_| spire).min_by_key(|&&(x, z)| {
            let (a, b) = at(x, z);
            ((a * a + b * b) as i64, x, z)
        }) {
            let height = (self.config.building_height / 5).clamp(8, 30);
            for k in 0..height {
                let block = if k < height / 2 { wall } else { ANDESITE_WALL };
                self.set(block, x, y + k, z);
            }
            self.set(LIGHTNING_ROD, x, y + height, z);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coordinate_system::cartesian::XZBBox;
    use crate::element_processing::building_test_support::{
        bitmap_with_rect, flat_ground_args, rect_way, test_editor,
    };
    use crate::element_processing::subprocessor::interior::InteriorUseIndex;

    const LANDS: [Land; 14] = [
        Land::Soviet,
        Land::Panel,
        Land::Korea,
        Land::Japan,
        Land::HongKong,
        Land::China,
        Land::SouthEast,
        Land::India,
        Land::Gulf,
        Land::Brazil,
        Land::Warm,
        Land::Africa,
        Land::NewWorld,
        Land::West,
    ];

    type World = HashMap<(i32, i32, i32), Block>;

    /// The outline of every building here.
    const RECT: (i32, i32, i32, i32) = (15, 22, 50, 36);

    fn flats_look(seed: u64) -> Regional {
        Regional::new(0, Place::Estate, Age::Since1990, Use::Flats, seed)
    }

    fn read(editor: &WorldEditor) -> World {
        let mut world = World::new();
        for x in 0..70 {
            for z in 0..60 {
                for y in 1..110 {
                    if let Some(b) = editor.get_block_absolute(x, y, z).filter(|&b| b != AIR) {
                        world.insert((x, y, z), b);
                    }
                }
            }
        }
        world
    }

    /// A building of the example style through the whole generator.
    fn generated(id: u64, usage: Use, tags: &[(&str, &str)]) -> World {
        let mark = format!("0 {} 3 {}", Place::Estate as u8, usage as u8);
        let mut tags = tags.to_vec();
        tags.push((TAG, &mark));
        let xz = XZBBox::rect_from_xz_lengths(70.0, 60.0).unwrap();
        let road = bitmap_with_rect(&xz, 0, 15, 69, 18);
        let (x0, z0, x1, z1) = RECT;
        let footprints = bitmap_with_rect(&xz, x0, z0, x1, z1);
        let way = rect_way(id, x0, z0, x1, z1, &tags);
        let mut editor = test_editor(&xz);
        let ctx = BuildingContext {
            flood_fill_cache: &FloodFillCache::new(),
            building_passages: &CoordinateBitmap::new_empty(),
            rail_passages: crate::element_processing::railways::RailPassages::none(),
            road_mask: &road,
            building_footprints: &footprints,
            group_members: &FnvHashMap::default(),
            relation_part_groups: &Default::default(),
            neighbour_heights: no_neighbour_heights(),
            party_tops: no_party_tops(),
            inset_plan: no_inset_plan(),
            row_runs: no_row_runs(),
            interior_uses: InteriorUseIndex::empty(),
            streets: None,
            eras: None,
            bridge_decks: None,
        };
        generate_buildings(&mut editor, &way, &flat_ground_args(), None, None, &ctx, id);
        read(&editor)
    }

    /// The bare walls of a block of flats, dressed as `land` does it. Both worlds, and the plan.
    fn dressed(land: Land, id: u64, tags: &[(&str, &str)]) -> (World, World, BuildingConfig) {
        let xz = XZBBox::rect_from_xz_lengths(70.0, 60.0).unwrap();
        let (x0, z0, x1, z1) = RECT;
        let way = rect_way(id, x0, z0, x1, z1, tags);
        let look = flats_look(id);
        let mut config = BuildingConfig {
            wall_block: WHITE_CONCRETE,
            window_block: GRAY_STAINED_GLASS,
            building_height: 74,
            is_tall_building: true,
            category: BuildingCategory::TallBuilding,
            style_seed: id,
            towers: Kit::on(RoofType::Flat),
            has_parapet: true,
            regional: Some(look),
            ..style_tests::test_config(74, false, false)
        };
        let mut facade = FacadePlan::empty();
        facade.has_any_street = true;
        front_in(&mut config, &way, &look, land);
        plan_in(&mut config, &way, &facade, &look, land, Taken::default());
        let mut editor = test_editor(&xz);
        let top = config.start_y_offset + config.building_height;
        for c in facade_columns(&way.nodes, &config).iter() {
            for h in 1..=top {
                let flat = config.is_flat_column(c.x, c.z);
                let block =
                    determine_wall_block_at_position(c.x, h, c.z, &config, c.facade(&facade), flat);
                editor.set_block_absolute(block, c.x, h, c.z, None, None);
            }
        }
        let bare = read(&editor);
        let floor: Vec<(i32, i32)> = (x0..=x1)
            .flat_map(|x| (z0..=z1).map(move |z| (x, z)))
            .collect();
        let site = Site {
            element: &way,
            outline: &way,
            config: &config,
            facade: &facade,
            passages: &CoordinateBitmap::new_empty(),
            road_mask: &CoordinateBitmap::new_empty(),
            footprints: &bitmap_with_rect(&xz, x0, z0, x1, z1),
            own_cells: &floor.iter().copied().collect(),
            floor: &floor,
            entrances: &[],
            roof_type: RoofType::Flat,
            scale: 1.0,
        };
        crown_in(&mut editor, &config, &way, &floor, &look, land);
        balconies(&mut editor, &site, &look);
        build_in(&mut editor, &site, &look, land, Taken::default());
        (bare, read(&editor), config)
    }

    const FLATS: &[(&str, &str)] = &[("building", "apartments"), ("building:levels", "18")];

    #[test]
    fn the_slope_of_a_slab_is_that_of_its_long_front() {
        let slab = |rise: i32| {
            let at = |id, x, z| ProcessedNode {
                id,
                tags: Default::default(),
                x,
                z,
            };
            [
                at(1, 0, 0),
                at(2, 60, rise),
                at(3, 60 - rise / 5, rise + 12),
                at(4, -rise / 5, 12),
                at(1, 0, 0),
            ]
        };
        assert!(slope(&slab(0)) < 0.02);
        assert!((0.2..0.3).contains(&slope(&slab(15))));
        assert!(slope(&slab(45)) > 0.6);
    }

    #[test]
    fn styles_tell_their_land() {
        for (style, land) in [
            ("ru-moscow", Land::Soviet),
            ("ro-transylvania", Land::Panel),
            ("hk", Land::HongKong),
            ("cn-guangdong", Land::HongKong),
            ("cn-beijing", Land::China),
            ("br-recife", Land::Brazil),
            ("us-new-york-city", Land::NewWorld),
            ("de-berlin", Land::West),
            ("cf", Land::Africa),
            ("ye", Land::Gulf),
            ("", Land::West),
        ] {
            assert_eq!(Land::of(style), land, "{style}");
        }
    }

    #[test]
    fn glass_stays_and_nothing_leaves_the_outline() {
        let (x0, z0, x1, z1) = RECT;
        for land in LANDS {
            for id in 1..9 {
                let (bare, after, config) = dressed(land, id, FLATS);
                let top = config.building_height + 1;
                for (cell, block) in &bare {
                    if *block != config.wall_block && *block != config.accent_block {
                        assert_eq!(after.get(cell), Some(block), "{land:?} {id} {cell:?}");
                    }
                }
                for (&(x, y, z), block) in after.iter().filter(|(c, _)| !bare.contains_key(c)) {
                    let out = (x0 - x).max(x - x1).max(z0 - z).max(z - z1);
                    if y > top {
                        assert!(
                            out <= 0,
                            "{land:?} {id}: {block:?} over the roof at {x},{z}"
                        );
                    } else {
                        assert!(
                            out <= BalconyKit::Glass.depth(),
                            "{land:?} {id}: {x},{y},{z}"
                        );
                        assert!(y > config.ground_floor_top(), "{land:?} {id}: {x},{y},{z}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_mapped_height_holds_the_crown() {
        let mapped: &[(&str, &str)] = &[("building", "apartments"), ("height", "74")];
        for (land, tags) in [
            (Land::Gulf, mapped),
            (Land::Brazil, mapped),
            (Land::Soviet, mapped),
            (Land::Gulf, &[FLATS, &[("height", "74")]].concat()),
        ] {
            let mut crowned = 0;
            for id in 1..30 {
                let (_, after, config) = dressed(land, id, tags);
                let Some((crown, storeys)) = config.towers.crown else {
                    assert_eq!(config.building_height, 74);
                    continue;
                };
                crowned += 1;
                let taken = 74 - config.building_height;
                let both = tags.len() > 2;
                assert_eq!(
                    taken,
                    if both {
                        0
                    } else {
                        storeys * config.floor_cycle
                    }
                );
                let over = after
                    .iter()
                    .filter(|(_, &b)| b != ANDESITE_WALL && b != LIGHTNING_ROD)
                    .map(|(c, _)| c.1)
                    .max()
                    .unwrap()
                    - 74;
                let most = if both { config.floor_cycle + 1 } else { 2 };
                assert!(
                    crown == Crown::Spire || over <= most,
                    "{land:?} {id}: {crown:?} {over}"
                );
            }
            assert!(crowned > 10, "{land:?}: {crowned}");
        }
    }

    /// The plant of the engine keeps off the crown.
    #[test]
    fn a_crown_takes_its_cells_off_the_deck() {
        let cells: Vec<(i32, i32)> = (15..=50)
            .flat_map(|x| (22..=36).map(move |z| (x, z)))
            .collect();
        let xz = XZBBox::rect_from_xz_lengths(70.0, 60.0).unwrap();
        let (x0, z0, x1, z1) = RECT;
        let way = rect_way(1, x0, z0, x1, z1, FLATS);
        let mut config = BuildingConfig {
            wall_block: WHITE_CONCRETE,
            regional: Some(flats_look(1)),
            ..style_tests::test_config(74, false, false)
        };
        for crown in [Crown::Heads, Crown::Tank] {
            config.towers.crown = Some((crown, 1));
            let mut editor = test_editor(&xz);
            let mut deck = RoofDeck::new(&cells, 75).unwrap();
            super::crown(&mut editor, &mut deck, &config, &way, &cells);
            let roofed = |x, z| (76..90).any(|y| editor.get_block_absolute(x, y, z).is_some());
            let built: Vec<_> = cells.iter().filter(|c| roofed(c.0, c.1)).collect();
            assert!(built.len() >= 9);
            assert!(built.iter().all(|c| deck.is_taken(c.0, c.1)), "{crown:?}");
        }
    }

    #[test]
    fn closed_ends_keep_their_plinth_and_lose_their_windows() {
        let mut closed = 0;
        for id in 1..20 {
            let (bare, _, config) = dressed(Land::Korea, id, FLATS);
            let (x0, z0, _, z1) = RECT;
            let end = |y: i32| (z0 + 2..z1 - 1).map(move |z| (x0, y, z));
            if config.towers.blind_runs.is_empty() {
                continue;
            }
            closed += 1;
            let glass = |c: (i32, i32, i32)| bare.get(&c).is_some_and(|&b| is_glass_wall(b));
            assert!((8..70).all(|y| !end(y).any(glass)), "{id}");
            assert!(config.facade_shell.is_empty());
        }
        assert!(closed > 5, "{closed}");
    }

    #[test]
    fn what_others_have_done_is_left_out() {
        let taken = Taken {
            base: true,
            corners: true,
            tones: 0,
            cap: true,
            coolers: true,
        };
        for land in LANDS {
            for id in 1..30 {
                let config = BuildingConfig {
                    wall_block: WHITE_CONCRETE,
                    style_seed: id,
                    ..style_tests::test_config(74, false, false)
                };
                let d = dress(&config, &flats_look(id), land, true, taken);
                assert!(d.base.is_none() && d.cap.is_none() && !d.units, "{d:?}");
                assert_ne!(d.motif, Motif::Corners);
            }
        }
    }

    #[test]
    fn lands_look_apart_and_a_street_is_mixed() {
        let marks = |land: Land| -> FnvHashSet<String> {
            (1..40)
                .map(|id| {
                    let config = BuildingConfig {
                        building_height: 74,
                        wall_block: WHITE_CONCRETE,
                        style_seed: id,
                        ..style_tests::test_config(74, false, false)
                    };
                    format!(
                        "{:?}",
                        dress(&config, &flats_look(id), land, true, Taken::default())
                    )
                })
                .collect()
        };
        for land in LANDS {
            assert!(marks(land).len() >= 12, "{land:?}: {}", marks(land).len());
        }
        let common = marks(Land::Soviet)
            .intersection(&marks(Land::HongKong))
            .count();
        assert!(common <= 2, "{common}");
    }

    #[test]
    fn a_part_and_a_painted_house_keep_their_walls() {
        for extra in [("building:part", "yes"), ("building:colour", "#ffffff")] {
            let tags = [FLATS, &[extra]].concat();
            for id in 1..20 {
                let (bare, after, config) = dressed(Land::Brazil, id, &tags);
                let part = extra.0 == "building:part";
                assert!(
                    bare.iter().all(|(c, b)| after.get(c) == Some(b)
                        || (!part && *b == config.accent_block && *b != config.wall_block)),
                    "{extra:?} {id}"
                );
                if part {
                    assert_eq!(bare.len(), after.len(), "{id}");
                }
            }
        }
    }

    /// Mapped flats of eighteen storeys hang rows of balconies, on both long fronts, and none
    /// over the pavement.
    #[test]
    fn high_flats_hang_balconies_on_both_fronts() {
        let (_, z0, _, z1) = RECT;
        let mut hung = 0;
        for id in 1..6 {
            let world = generated(id, Use::Flats, FLATS);
            let rows = |z: i32| -> FnvHashSet<i32> {
                world.keys().filter(|c| c.2 == z).map(|c| c.1).collect()
            };
            // The kit's own balconies reach two blocks out; some houses have none.
            let high = |z: i32| rows(z).iter().filter(|&&y| y > 6).count();
            let (front, back) = (high(z0 - 2), high(z1 + 2));
            assert!((front > 12) == (back > 12), "{id}: {front} {back}");
            hung += i32::from(front > 12);
            // The first hang three free blocks over it, as high as the ground floor.
            assert!((2..4).all(|y| !rows(z0 - 2).contains(&y)), "{id}");
        }
        assert!(hung >= 3, "{hung}");
        let part = [FLATS, &[("building:part", "yes")]].concat();
        assert!(!generated(1, Use::Flats, &part).is_empty());
    }

    #[test]
    fn only_untagged_flats_leave_the_glass_families() {
        use BuildingCategory as C;
        let tags =
            |t: &[(&str, &str)]| crate::element_processing::building_test_support::tag_map(t);
        let look = Some(flats_look(1));
        let glassy = C::GlassySkyscraper;
        assert_eq!(category(look, glassy, &tags(FLATS)), C::TallBuilding);
        assert_eq!(category(None, glassy, &tags(FLATS)), glassy);
        let plain = tags(&[("building", "yes")]);
        assert_eq!(category(look, glassy, &plain), glassy);
    }

    #[test]
    fn a_high_glass_tower_takes_its_tint_from_where_it_stands() {
        use crate::element_processing::building_test_support::rect_way;
        assert!(glass_share(Land::Gulf) > glass_share(Land::Korea));
        let at = |x| {
            let way = rect_way(1, x, 0, x + 20, 20, &[("building", "office")]);
            let mid =
                way.nodes.iter().map(|p| i64::from(p.x)).sum::<i64>() / way.nodes.len() as i64;
            (mid as i32)
                .div_euclid(TINT_CELL)
                .rem_euclid(TINTS.len() as i32)
        };
        assert_ne!(at(0), at(TINT_CELL));
        assert!(TINTS.iter().all(|t| is_glass_wall(*t)));
    }
}
