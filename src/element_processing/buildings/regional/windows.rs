//! Windows: rhythm, glass, frames, shutters, sunshades, bars and screens (`windows.*`).

use super::*;
use crate::element_processing::building_facade::YardFront;

mod bays;

/// Metres of ground to a block, as `mark` left it: more than 1 toward the equator, where the
/// Mercator map packs more ground into a block. Never less, as nothing here is drawn larger.
pub(in super::super) fn metres_to_a_block(tags: &HashMap<String, String>) -> f64 {
    tags.get(BLOCK_CM)
        .and_then(|cm| cm.parse::<f64>().ok())
        .map_or(1.0, |cm| (cm / 100.0).clamp(1.0, 2.0))
}

/// Width in metres of the usual window of a building of the last eighty years, in the quarters
/// where the map has flats, offices and new houses; none for the rest, whose kits have counted
/// their small windows. Residential blocks measure 1.5 to 1.8 m (World Housing Encyclopedia:
/// China report 9, 1.8 m in every 3.1 m of wall; Kyrgyzstan report 40, 1.8 m).
fn modern_window(look: &Regional) -> Option<f64> {
    if !matches!(look.age, Age::To1990 | Age::Since1990)
        || matches!(look.place, Place::Informal | Place::Industrial)
        || look.word(Field::WindowsShape) == Some("small_high")
    {
        return None;
    }
    match look.usage {
        Use::Office | Use::Civic => Some(2.2),
        Use::Flats | Use::Shop => Some(1.7),
        // Old lanes and villages keep the small windows their kits were given on purpose.
        Use::House if !matches!(look.place, Place::Village | Place::OldTown) => Some(1.4),
        _ => None,
    }
}

/// Whether a building has the generator's window grid: from four storeys up, and from three where
/// it is no house of an old town or village.
pub(in super::super) fn several(
    look: Option<Regional>,
    category: BuildingCategory,
    storeys: i32,
) -> bool {
    let high_rise = matches!(
        category,
        BuildingCategory::MasonrySkyscraper
            | BuildingCategory::ContemporarySkyscraper
            | BuildingCategory::GridSkyscraper
            | BuildingCategory::ModernSkyscraper
    );
    let small = look.is_some_and(|l| {
        matches!(l.usage, Use::House | Use::Farm)
            || matches!(l.place, Place::OldTown | Place::Village | Place::Informal)
    });
    high_rise || (ordinary(category) && storeys >= 3 + i32::from(small))
}

/// One glass that shows on its wall: pale glass is lost in a pale front, bronze in a dark one.
pub(in super::super) fn contrasting(wall: Block, glass: Block) -> Block {
    match glass {
        GLASS if is_pale_wall(wall) || is_light_stone(wall) => GRAY_STAINED_GLASS,
        WHITE_STAINED_GLASS | LIGHT_GRAY_STAINED_GLASS if !is_dark_wall(wall) => GRAY_STAINED_GLASS,
        BROWN_STAINED_GLASS if is_dark_wall(wall) => GRAY_STAINED_GLASS,
        _ => glass,
    }
}

/// Least difference in brightness, of 255, between glass and what lies around it.
const TOLD_APART: f32 = 25.0;

/// How bright a window reads, with the dark lining behind its glass.
fn glass_brightness(glass: Block) -> f32 {
    match glass {
        BLACK_STAINED_GLASS => 30.0,
        GRAY_STAINED_GLASS | BLUE_STAINED_GLASS => 62.0,
        BROWN_STAINED_GLASS => 70.0,
        CYAN_STAINED_GLASS => 80.0,
        LIGHT_BLUE_STAINED_GLASS => 110.0,
        LIGHT_GRAY_STAINED_GLASS => 140.0,
        WHITE_STAINED_GLASS => 200.0,
        _ => 95.0,
    }
}

/// Whether a wall or band reads beside a glass. Dark glass wants a lighter one: two darks run
/// together in the shade of a set-back window.
fn told_apart(block: Block, glass: Block) -> bool {
    const PALE_GLASS: f32 = 90.0;
    let g = glass_brightness(glass);
    walls::brightness(block)
        .is_some_and(|b| b >= g + TOLD_APART || (g >= PALE_GLASS && b <= g - TOLD_APART))
}

/// Keeps the windows of a front of several storeys from running together: its glass can be told
/// from the wall, and the bands between two storeys from the glass. Walls of glass stay.
pub(in super::super) fn tell_apart(config: &mut BuildingConfig) {
    let wall = config.wall_block;
    if !config.several || !config.has_windows || is_glass_wall(wall) {
        return;
    }
    if walls::brightness(wall).is_some() && !told_apart(wall, config.window_block) {
        let glass = [LIGHT_GRAY_STAINED_GLASS, GRAY_STAINED_GLASS]
            .into_iter()
            .find(|&g| told_apart(wall, g));
        if let Some(glass) = glass {
            config.window_block = glass;
            config.window_pane = config.window_pane.and_then(|_| pane_of(glass));
        }
    }
    let glass = config.window_block;
    let band = [walls::soft(wall), Some(config.trim_block)]
        .into_iter()
        .flatten()
        .find(|&b| told_apart(b, glass))
        .unwrap_or(wall);
    let settle = |block: Block| {
        if told_apart(block, glass) {
            block
        } else {
            band
        }
    };
    // Between pale piers a middle tone keeps the piers running up the shaft; brick runs on.
    if !told_apart(config.spandrel_block, glass) {
        let middle = if is_warm_stone(wall) {
            LIGHT_GRAY_TERRACOTTA
        } else {
            POLISHED_ANDESITE
        };
        let pale = walls::brightness(wall).is_some_and(|b| b > 170.0);
        config.spandrel_block = if pale && told_apart(middle, glass) {
            middle
        } else {
            wall
        };
    }
    if config.use_accent_lines || config.use_horizontal_windows {
        config.accent_block = settle(config.accent_block);
    }
    config.floor_band = config.floor_band.map(settle);
}

/// A length in blocks as one of the two whole numbers about it, the nearer more often.
fn whole(look: &Regional, length: f64, salt: u64) -> i32 {
    let up = element_rng(look.seed ^ salt).random_bool(length.fract().clamp(0.0, 1.0));
    length.floor() as i32 + i32::from(up)
}

/// Bays with the kit's window and pier widths, the pier still wide enough for its dressing.
/// The kits count blocks of about a metre; in the newer quarters, where a block is `metre` metres
/// wide, the wall between two windows is fewer blocks. Old towns, villages and informal quarters
/// keep the wall their kits ask for, and windows the kit's width.
pub(in super::super) fn bays(
    look: Option<Regional>,
    category: BuildingCategory,
    archetype: WindowArchetype,
    bays: BayRhythm,
    dressing: i32,
    metre: f64,
) -> BayRhythm {
    let Some(look) = look.filter(|_| {
        ordinary(category)
            && matches!(
                archetype,
                WindowArchetype::Portrait
                    | WindowArchetype::Spaced
                    | WindowArchetype::Wide
                    | WindowArchetype::Hooded
            )
    }) else {
        return bays;
    };
    // A hood's two stairs meet over a window two wide.
    let window = look
        .count(Field::WindowsWidth)
        .filter(|_| archetype != WindowArchetype::Hooded)
        .unwrap_or(bays.window);
    let window = match modern_window(&look) {
        Some(width) if window == 1 => whole(
            &look,
            (width / metre).clamp(1.0, 2.0),
            0x71DE_0000_0000_0001,
        ),
        _ => window,
    };
    let old = matches!(
        look.place,
        Place::OldTown | Place::Village | Place::Informal
    ) || look.usage == Use::Farm;
    let metre = if old { 1.0 } else { metre };
    let pier = look.count(Field::WindowsGap).map_or(bays.pier, |g| {
        let blocks = whole(&look, f64::from(g) / metre, 0x71DE_0000_0000_0002);
        blocks.max(1 + dressing)
    });
    BayRhythm {
        window,
        pier,
        ..bays
    }
}

/// Glass of an ordinary building: the kit's, or that of its years on an office the kit leaves open.
pub(in super::super) fn glass(look: Option<Regional>, category: BuildingCategory) -> Option<Block> {
    let look = look.filter(|_| ordinary(category))?;
    if let Some(glass) = kit_glass(&look) {
        return Some(glass);
    }
    let pool: &[(Block, u32)] = match (look.usage, look.age) {
        (Use::Office, Age::To1990) => &[
            (GRAY_STAINED_GLASS, 50),
            (BROWN_STAINED_GLASS, 25),
            (CYAN_STAINED_GLASS, 25),
        ],
        (Use::Office, Age::Since1990) => &[
            (CYAN_STAINED_GLASS, 45),
            (GRAY_STAINED_GLASS, 40),
            (LIGHT_GRAY_STAINED_GLASS, 15),
        ],
        _ => return None,
    };
    let mut roll = glass_rng(&look).random_range(0..100);
    pool.iter()
        .find(|v| {
            let hit = roll < v.1;
            roll = roll.saturating_sub(v.1);
            hit
        })
        .map(|v| v.0)
}

fn glass_rng(look: &Regional) -> impl RngExt {
    element_rng(look.seed ^ 0x61A5_5000_0000_0001)
}

/// The kit's glass in the blocks that look like it. Real blue glass is a soft teal, which is the
/// game's cyan; its blue is a royal blue no window has. Tinted glass is black in daylight and
/// keeps the light of the rooms in.
fn kit_glass(look: &Regional) -> Option<Block> {
    let pool = look.pool(Field::WindowsGlass)?;
    let glass = look.block(Field::WindowsGlass)?;
    let mut rng = glass_rng(look);
    Some(match glass {
        BLUE_STAINED_GLASS => CYAN_STAINED_GLASS,
        LIGHT_BLUE_STAINED_GLASS => {
            if !home(look) && rng.random_bool(0.3) {
                LIGHT_BLUE_STAINED_GLASS
            } else {
                CYAN_STAINED_GLASS
            }
        }
        TINTED_GLASS => BLACK_STAINED_GLASS,
        // One glass in a whole land would make every pane of a street alike.
        GLASS if pool.len() == 1 && rng.random_bool(0.3) => LIGHT_GRAY_STAINED_GLASS,
        _ => glass,
    })
}

fn home(look: &Regional) -> bool {
    matches!(look.usage, Use::House | Use::Flats | Use::Farm)
}

/// The kit's glass on a building walled in glass, whose colour the map does not give.
pub(in super::super) fn skin(
    look: Option<Regional>,
    element: &ProcessedWay,
    wall: Block,
    window: Block,
) -> (Block, Block) {
    let tint = look
        .filter(|_| is_glass_wall(wall) && mapped_colour(&element.tags).is_none())
        .and_then(|look| glass(Some(look), BuildingCategory::Office));
    match tint {
        // A clear skin would show the bare floors, and a pale one is lost behind its fins.
        Some(GLASS | LIGHT_GRAY_STAINED_GLASS) => (GRAY_STAINED_GLASS, window),
        Some(tint) if window == wall => (tint, tint),
        Some(tint) => (tint, window),
        None => (wall, window),
    }
}

/// What stands behind the glass of a tower without rooms. Stained glass hides under half of it,
/// so white behind it washes the tint out and teal behind teal reads as paint.
pub(in super::super) fn backing(look: Option<Regional>, glass: Block) -> Option<GlassBacking> {
    look?;
    let (panel, alt, spandrel) = match glass {
        CYAN_STAINED_GLASS | LIGHT_BLUE_STAINED_GLASS => {
            (GRAY_CONCRETE, CYAN_TERRACOTTA, BLACK_CONCRETE)
        }
        GLASS | LIGHT_GRAY_STAINED_GLASS => (CYAN_TERRACOTTA, GRAY_CONCRETE, GRAY_CONCRETE),
        _ => return None,
    };
    Some(GlassBacking {
        panel,
        alt,
        spandrel,
    })
}

/// Rows of glass in a storey where the kit sets them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in super::super) struct GlassRows {
    /// Rows of glass, 0 for the generator's own.
    rows: i32,
    /// Right under the lintel, as the small windows of dry and cold lands sit.
    high: bool,
    /// A railing across the lowest row of the upper windows.
    rail: bool,
}

impl GlassRows {
    /// Whether open row `row` (1 is the first over the floor) of an upper storey is glass.
    pub(in super::super) fn upper(self, row: i32, cycle: i32) -> Option<bool> {
        let open = cycle - 1;
        (self.rows > 0).then_some(if self.high {
            row > open - self.rows.min(open)
        } else if self.rows == 1 {
            // At the height of the eyes.
            row == 2.min(open)
        } else {
            (1..=self.rows).contains(&row)
        })
    }

    /// The lowest and highest glass row of the ground floor, counted from its floor.
    pub(in super::super) fn ground(self, cycle: i32) -> Option<(i32, i32)> {
        // A row of wall stays over the windows of a ground floor.
        let top = if self.high { cycle } else { 1 + self.rows };
        (self.rows > 0).then_some(((top - self.rows + 1).max(2), top))
    }
}

/// The kit's front toward the yard.
pub(in super::super) fn yard_front(
    look: Option<Regional>,
    category: BuildingCategory,
) -> Option<YardFront> {
    let look = look.filter(|look| ordinary(category) && home(look))?;
    let window = look.count(Field::WindowsYardWidth)?;
    let wall = look.block(Field::WindowsYardWall)?;
    Some(YardFront {
        window,
        pier: look.count(Field::WindowsYardGap).unwrap_or(1),
        rows: look.count(Field::WindowsYardHeight).unwrap_or(2),
        wall,
        post: look.block(Field::WindowsYardPost).unwrap_or(wall),
    })
}

/// The kit's shutters: `Some(None)` for a building without.
pub(in super::super) fn shutters(
    look: Option<Regional>,
    fits: bool,
    fallback: Block,
) -> Option<Option<Block>> {
    let look = look.filter(|_| fits)?;
    let hung = look.is(Field::WindowsShutters)? && shutter_kind(&look) != Some("roller_box");
    let leaf = look
        .block(Field::WindowsShutter)
        .filter(|&b| b != AIR)
        .unwrap_or(fallback);
    Some(hung.then_some(leaf))
}

/// The kit's frame in the reveal of windows without shutters: `Some(None)` for a bare one.
pub(in super::super) fn frame(
    look: Option<Regional>,
    category: BuildingCategory,
    shutters: Option<Block>,
) -> Option<Option<Block>> {
    let frame = look
        .filter(|_| ordinary(category) && shutters.is_none())?
        .block(Field::WindowsFrame)?;
    Some((frame != AIR).then_some(frame))
}

/// None of the generator's slabs over the windows where a kit speaks of shades: a slab as wide as
/// one window reads as a lump. `build` hangs thin ones.
pub(in super::super) fn sunshade(look: Option<Regional>) -> Option<Option<Block>> {
    look?.share(Field::WindowsSunshade).map(|_| None)
}

fn shutter_kind(look: &Regional) -> Option<&'static str> {
    look.word(Field::WindowsShutterKind)
}

/// Changes the plan before a block is set.
pub(super) fn plan(
    config: &mut BuildingConfig,
    _element: &ProcessedWay,
    _facade: &FacadePlan,
    look: &Regional,
) {
    if !ordinary(config.category) || !config.punched_windows() {
        return;
    }
    let punched = matches!(
        config.window_archetype,
        WindowArchetype::Portrait
            | WindowArchetype::Spaced
            | WindowArchetype::Wide
            | WindowArchetype::Hooded
    );
    if punched && !config.several {
        shape(config, look);
    }
    // The generator's railing before a narrow window is a lone post; `build` sets a whole one.
    let mut french = std::mem::take(&mut config.french_windows);
    if let Some(before) = &mut config.balconies_before {
        french |= std::mem::take(&mut before.2);
    }
    config.glass_rows.rail =
        !config.several && (french || look.word(Field::WindowsShape) == Some("french"));
    // The generator's odd dark panel under every window belongs to no kit.
    config.window_panel = None;
    // Bronze glass vanishes in a brick wall.
    if config.window_block == BROWN_STAINED_GLASS && is_dark_wall(config.wall_block) {
        config.window_block = GRAY_STAINED_GLASS;
    }
    // Glass flush with a furnished house's wall is a flat patch; a pane stands back in it.
    if !config.recess_windows && !config.is_tall_building {
        config.window_pane = pane_of(config.window_block);
    }
    // The kit's own share of condensers, in `build`, replaces the odd one everywhere.
    if look.share(Field::WindowsAcUnits).is_some() {
        config.split_units = false;
    }
}

/// Bays and rows of the kit's window shape and height.
fn shape(config: &mut BuildingConfig, look: &Regional) {
    let word = look.word(Field::WindowsShape).unwrap_or("plain");
    let rows = look.count(Field::WindowsHeight).unwrap_or(0);
    // A window of 1.3 to 1.5 m in a storey of 2.7 to 3, and the balcony doors beside it: two rows
    // are nearer than one.
    let rows = match modern_window(look) {
        Some(_) if rows == 1 && look.usage != Use::House => whole(look, 1.8, 0x71DE_0000_0000_0003),
        _ => rows,
    };
    let high = |rows| GlassRows {
        rows,
        high: true,
        rail: false,
    };
    let up_to = |rows| GlassRows {
        rows,
        high: false,
        rail: false,
    };
    config.glass_rows = match word {
        "small_high" => high(rows.clamp(1, 2)),
        "tall" | "bay" | "paired" | "arched" | "round_head" => up_to(rows.max(3)),
        "french" | "full_wall" => up_to(9),
        // A single pane to a window is a hole in the wall, not a window.
        _ if rows == 1 && config.bays.window == 1 => up_to(2),
        _ => up_to(rows),
    };
    let bare = |config: &mut BuildingConfig| {
        config.shutters = None;
        config.surrounds = false;
        config.window_reveal = None;
    };
    match word {
        "ribbon" if config.building_height > config.floor_cycle => {
            config.window_archetype = WindowArchetype::Ribbon;
            config.bays = WindowArchetype::Ribbon.rhythm();
            config.glass_rows = GlassRows::default();
            bare(config);
        }
        "full_wall" => {
            config.bays = BayRhythm {
                window: config.bays.window.max(3),
                pier: 1,
                corner: 1,
            };
            bare(config);
        }
        // Two stairs make the arch, one to each side.
        "arched" | "round_head" => config.bays.window = config.bays.window.max(2),
        "small_high" => config.bays.window = config.bays.window.min(2),
        // Broad and tall, as the front of a bay; the bay itself would need the yard before it.
        "bay" => config.bays.window = config.bays.window.max(3),
        // Two lights and the pier between, which `build` sets.
        "paired" => config.bays.window = 3,
        _ => {}
    }
    // A lattice over a single cell is a stick.
    if flush_screen(look) {
        config.bays.window = config.bays.window.max(2);
        config.glass_rows = up_to(rows.max(2));
    }
}

/// The pane of a glass, where the game has one.
fn pane_of(glass: Block) -> Option<Block> {
    Some(match glass {
        GLASS => GLASS_PANE,
        GRAY_STAINED_GLASS => GRAY_STAINED_GLASS_PANE,
        LIGHT_GRAY_STAINED_GLASS => LIGHT_GRAY_STAINED_GLASS_PANE,
        BLACK_STAINED_GLASS => BLACK_STAINED_GLASS_PANE,
        BROWN_STAINED_GLASS => BROWN_STAINED_GLASS_PANE,
        CYAN_STAINED_GLASS => CYAN_STAINED_GLASS_PANE,
        LIGHT_BLUE_STAINED_GLASS => LIGHT_BLUE_STAINED_GLASS_PANE,
        WHITE_STAINED_GLASS => WHITE_STAINED_GLASS_PANE,
        _ => return None,
    })
}

/// What hangs before the windows of one building.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Fittings {
    /// A railing across the foot of the upper windows, which reach the floor.
    rail: bool,
    /// Bars before the ground floor and before the storey over it.
    grille: (bool, bool),
    /// Lattice before some of the upper windows.
    screen: Option<Screen>,
    /// Roller shutter, let down to a different height at each window.
    roller: Option<Block>,
    /// Hinged leaves, closed over some of the windows.
    leaf: Option<Block>,
    /// Ledge under each window, with greenery on some.
    sill: Option<(Block, bool)>,
    /// Thin ledge over each window and the piers beside it.
    shade: Option<Block>,
    /// Round heads of the wall's own stone.
    arch: bool,
    /// A pier in the middle of each window.
    paired: bool,
    /// Share of the stacks of flats with a column of air conditioners.
    cooled: f64,
    /// A house has one at most, and not on the street.
    one_cooler: bool,
}

/// Every so many bays of a front of several storeys carry its extra.
const EXTRA_BAYS: i32 = 6;
const EXTRA_SALT: u64 = 0x5C12_EE00_0000_0006;

impl Fittings {
    /// What a front of several storeys keeps of them: one kind, and none on a third of the
    /// buildings. Bars stand before the ground floor, the rest hangs in one column of windows
    /// in six.
    fn one_kind(self, seed: u64) -> Self {
        let none = Self::default();
        let mut kinds: Vec<Self> = Vec::new();
        if self.grille.0 {
            kinds.push(Self {
                grille: (true, false),
                ..none
            });
        }
        if self.sill.is_some_and(|s| s.1) {
            kinds.push(Self {
                sill: self.sill,
                ..none
            });
        }
        if self.screen.is_some_and(|s| !s.ground) {
            kinds.push(Self {
                screen: self.screen,
                ..none
            });
        }
        if self.cooled > 0.0 {
            kinds.push(Self {
                cooled: 1.0,
                ..none
            });
        }
        let mut rng = element_rng(seed ^ EXTRA_SALT);
        if kinds.is_empty() || rng.random_ratio(1, 3) {
            return none;
        }
        kinds[rng.random_range(0..kinds.len())]
    }
}

/// Whether the extra of a front of several storeys hangs at this opening.
fn takes_extra(config: &BuildingConfig, o: &Opening) -> bool {
    let run = o.cols[0].run as i32;
    let at = coord_rng(run, 0, config.style_seed ^ EXTRA_SALT).random_range(0..EXTRA_BAYS);
    o.storey <= 0 || o.bay.rem_euclid(EXTRA_BAYS) == at
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Screen {
    lattice: Block,
    /// Roof and floor of a box that stands out; without, the lattice alone.
    boxed: Option<Block>,
    /// Before the ground floor and not over it, or the other way round.
    ground: bool,
}

/// Builds on the finished house.
pub(super) fn build(
    editor: &mut WorldEditor,
    site: &Site,
    look: &Regional,
    purse: Option<&walls::Purse>,
) {
    if !ordinary(site.config.category) || !site.config.punched_windows() {
        return;
    }
    bays::ground(editor, site, look);
    let fittings = fittings(site.config, look);
    #[cfg(test)]
    let fittings = tests::HUNG.get().unwrap_or(fittings);
    let fittings = if site.config.several {
        fittings.one_kind(site.config.style_seed)
    } else {
        fittings
    };
    if fittings != Fittings::default() {
        fit(editor, site, &fittings, purse);
    }
}

fn fittings(config: &BuildingConfig, look: &Regional) -> Fittings {
    let storeys = config.storeys();
    let house = matches!(look.usage, Use::House | Use::Farm);
    let low = !config.is_tall_building && config.window_archetype != WindowArchetype::Ribbon;
    let is = |field| look.is(field) == Some(true);
    let leaf = look.block(Field::WindowsShutter).filter(|&b| b != AIR);
    let screen = is(Field::WindowsScreen) && low;
    let kind = shutter_kind(look);
    let cooled = if look.age == Age::Pre1900 && storeys < 3 || storeys > 16 {
        0.0
    } else {
        let aged = if look.age == Age::Since1990 { 0.6 } else { 1.0 };
        look.share(Field::WindowsAcUnits).unwrap_or(0.0) * aged
    };
    Fittings {
        rail: low && config.glass_rows.rail,
        // Bars belong to homes; a shop has its roller front.
        grille: if low && !screen && (home(look) || look.usage == Use::Civic) {
            let upper = is(Field::WindowsGrilleUpper);
            (upper || is(Field::WindowsGrille), upper)
        } else {
            (false, false)
        },
        screen: screen.then(|| screen_of(look)),
        roller: (low && kind == Some("roller_box") && is(Field::WindowsShutters))
            .then(|| leaf.unwrap_or(PALE_OAK_TRAPDOOR)),
        leaf: config.shutters.filter(|_| kind == Some("louvred")),
        // On a tall front a sill per window is a grid of dots; with a surround it has one.
        sill: match look.word(Field::WindowsSill) {
            Some(word @ ("slab" | "planter"))
                if low
                    && !config.surrounds
                    && (storeys <= 3 || (config.several && storeys <= 8 && word == "planter")) =>
            {
                Some((thin_board(config.trim_block), word == "planter"))
            }
            _ => None,
        },
        shade: (is(Field::WindowsSunshade) && low).then(|| thin_board(config.trim_block)),
        cooled,
        one_cooler: house && cooled > 0.0,
        arch: matches!(
            look.word(Field::WindowsShape),
            Some("arched" | "round_head")
        ),
        paired: look.word(Field::WindowsShape) == Some("paired") && config.bays.window == 3,
    }
}

/// A trapdoor, the one block as thin as a sill or a shade, in the tone of the trim.
fn thin_board(trim: Block) -> Block {
    let name = trim.name();
    if name.contains("sandstone") {
        BIRCH_TRAPDOOR
    } else if name.contains("plank") || name.contains("log") {
        SPRUCE_TRAPDOOR
    } else {
        IRON_TRAPDOOR
    }
}

/// East Asia's lattice, flat before the windows of the ground floor.
fn flush_screen(look: &Regional) -> bool {
    let style = crate::regional_style::style_name(look.style);
    look.is(Field::WindowsScreen) == Some(true)
        && ["jp-", "kr-", "kp-", "cn-"]
            .iter()
            .any(|s| style.starts_with(s))
}

/// Lattice in the material of the land: carved stone in north-west India, pierced blocks on the
/// concrete of the tropics after the war, else timber.
fn screen_of(look: &Regional) -> Screen {
    let style = crate::regional_style::style_name(look.style);
    let old = matches!(look.place, Place::OldTown | Place::Village)
        && !matches!(look.age, Age::To1990 | Age::Since1990);
    if ["in-raj", "in-jai"].iter().any(|s| style.starts_with(s)) {
        return Screen {
            lattice: SANDSTONE_WALL,
            boxed: Some(CUT_SANDSTONE_SLAB),
            ground: false,
        };
    }
    let timber = look
        .block(Field::WindowsFrame)
        .or_else(|| look.block(Field::WindowsShutter));
    let (lattice, slab) = match timber {
        Some(DARK_OAK_TRAPDOOR) => (DARK_OAK_FENCE, DARK_OAK_SLAB),
        _ => (SPRUCE_FENCE, SPRUCE_SLAB),
    };
    if flush_screen(look) {
        Screen {
            lattice,
            boxed: None,
            ground: true,
        }
    } else if old {
        Screen {
            lattice,
            boxed: Some(slab),
            ground: false,
        }
    } else {
        Screen {
            lattice: DIORITE_WALL,
            boxed: None,
            ground: false,
        }
    }
}

/// One window: its cells in the wall from side to side, and its rows.
struct Opening<'a> {
    cols: Vec<&'a WallColumn>,
    normal: (i32, i32),
    /// Its place among the windows of a storey, round the house.
    bay: i32,
    street: bool,
    storey: i32,
    from: i32,
    to: i32,
}

impl Opening<'_> {
    /// Cells a block before the window.
    fn front(&self) -> impl Iterator<Item = (i32, i32)> + Clone + '_ {
        let (nx, nz) = self.normal;
        self.cols.iter().map(move |c| (c.x + nx, c.z + nz))
    }

    /// Its first and last cell with the way from each to the pier beside it.
    fn sides(&self) -> [(&WallColumn, (i32, i32)); 2] {
        let (first, last) = (self.cols[0], self.cols[self.cols.len() - 1]);
        let (ax, az) = (-self.normal.1, self.normal.0);
        let back = (last.x - first.x) * ax + (last.z - first.z) * az < 0;
        let s = if back { -1 } else { 1 };
        [(first, (-ax * s, -az * s)), (last, (ax * s, az * s))]
    }

    fn roll(&self, config: &BuildingConfig, salt: u64) -> f64 {
        window_rng(config, self.cols[0], self.storey, salt).map_or(1.0, |mut r| r.random::<f64>())
    }
}

/// Height over the ground, in blocks, from which a fixture may hang over a street.
const CLEAR_OF_STREET: i32 = 4;
const LEAF_SALT: u64 = 0x5C12_EE00_0000_0002;
const COOLED_SALT: u64 = 0x5C12_EE00_0000_0003;
const PLANTER_SALT: u64 = 0x5C12_EE00_0000_0005;

fn fit(editor: &mut WorldEditor, site: &Site, fittings: &Fittings, purse: Option<&walls::Purse>) {
    let config = site.config;
    let abs = config.abs_terrain_offset;
    let columns = facade_columns(&site.element.nodes, config);
    // Before a door, its step and the leaf that opens beside it.
    let mut doorways: FnvHashSet<(i32, i32)> = FnvHashSet::default();
    for door in site.entrances {
        let leaves = 1 + i32::from(door.double);
        for t in -1..=leaves {
            for d in 1..=2 {
                doorways.insert((
                    door.x + door.tangent.0 * t + door.normal.0 * d,
                    door.z + door.tangent.1 * t + door.normal.1 * d,
                ));
            }
        }
    }
    let air = |editor: &WorldEditor, (x, z): (i32, i32), h: i32| {
        editor
            .get_block_absolute(x, h + abs, z)
            .is_none_or(|b| b == AIR)
    };
    let free = |editor: &WorldEditor, c: (i32, i32), h: i32| {
        !site.foreign(c.0, c.1)
            && !site.passages.contains(c.0, c.1)
            && (h - config.ground_y > CLEAR_OF_STREET || !site.on_road(c.0, c.1))
            // The door and its head; a sill or rail on the storey above is in nobody's way.
            && (h - config.start_y_offset > 3 || !doorways.contains(&c))
            && air(editor, c, h)
    };

    let mut coolers = 0;
    for opening in openings(editor, site, &columns) {
        let o = &opening;
        if config.several && !takes_extra(config, o) {
            continue;
        }
        let ground = o.storey <= 0;
        let facing = facing_for_normal(o.normal.0, o.normal.1);
        let all_free = |editor: &WorldEditor, from: i32, to: i32| {
            (from..=to).all(|h| o.front().all(|c| free(editor, c, h)))
        };
        let own = [AIR, config.window_block, config.window_pane.unwrap_or(AIR)];
        // Two rows would leave a keyhole.
        if fittings.arch && o.cols.len() > 1 && o.to > o.from + 1 {
            for (c, d) in o.sides() {
                // Of the stone it springs from, which a pattern may have changed.
                let stone = editor
                    .get_block_absolute(c.x + d.0, o.to + abs, c.z + d.1)
                    .filter(|&b| b != AIR && !b.name().contains("glass"))
                    .unwrap_or(config.wall_block);
                editor.set_block_with_properties_absolute(
                    upside_down_stair(stairs_true_colour(stone), facing_for_normal(-d.0, -d.1)),
                    c.x,
                    o.to + abs,
                    c.z,
                    Some(&own),
                    None,
                );
            }
        }
        if fittings.paired && o.cols.len() == 3 {
            for h in o.from..=o.to {
                editor.set_block_absolute(
                    config.wall_block,
                    o.cols[1].x,
                    h + abs,
                    o.cols[1].z,
                    Some(&own),
                    None,
                );
            }
        }
        if let Some(board) = fittings.shade {
            let ends = o
                .sides()
                .map(|(c, d)| (c.x + o.normal.0 + d.0, c.z + o.normal.1 + d.1));
            let h = o.to + 1;
            for c in o.front().chain(ends) {
                if free(editor, c, h) {
                    put(
                        editor,
                        make_closed_trapdoor(board, facing, "bottom"),
                        c,
                        h + abs,
                    );
                }
            }
        }
        // A balcony, which reaches further out than a sill or a shade, is the one added thing here.
        let hung = !ground
            && (o.from - 2..o.from).any(|h| {
                o.front()
                    .any(|(x, z)| !air(editor, (x + o.normal.0, z + o.normal.1), h))
            });
        if hung || !all_free(editor, o.from, o.to) {
            continue;
        }

        // A yard front is its own dressing.
        if site.facade.yard.is_some() && !o.street {
            continue;
        }

        let screened = fittings.screen.filter(|s| s.ground == ground);
        // Out of a burglar's reach there are none.
        // Away from the street a wall has no order to keep.
        let purse = purse.filter(|_| o.street);
        let rest = purse.is_none_or(|p| p.rest(o.cols[0]));
        let barred = (ground && fittings.grille.0 && purse.is_none_or(|p| p.bars(o.cols[0])))
            || (o.storey == 1 && fittings.grille.1 && rest);
        let rolled = fittings.roller.map(|leaf| {
            let rows = o.to - o.from + 1;
            // A row of glass stays: a window wholly shut reads as a hatch in a blind wall.
            let down = if o.roll(config, LEAF_SALT) < 0.7 {
                0
            } else {
                ((rows + 1) / 2).min(rows - 1)
            };
            (leaf, down)
        });
        if let Some(screen) = screened {
            lattice(editor, o, screen.lattice, o.to, abs);
            if let Some(slab) = screen.boxed {
                for (x, z) in o.front() {
                    for (h, block) in [
                        (o.from - 1, make_top_slab(slab)),
                        (o.to + 1, rooftops::bottom_slab(slab)),
                    ] {
                        if free(editor, (x, z), h) {
                            put(editor, block, (x, z), h + abs);
                        }
                    }
                }
            }
        } else if barred && ground {
            // In the window itself: a grille out before it stands as a fence beside the doors.
            bar_window(editor, o, &own, abs);
        } else if barred {
            lattice(editor, o, IRON_BARS, o.to, abs);
        } else if fittings.rail && !ground {
            lattice(editor, o, IRON_BARS, o.from, abs);
        } else if let Some((leaf, down)) = rolled.filter(|r| r.1 > 0) {
            leaves(editor, o, leaf, facing, o.to - down + 1, abs);
        } else if let Some(leaf) = fittings
            .leaf
            .filter(|_| !barred && o.roll(config, LEAF_SALT) < 0.12)
            // On a wall whose steps leave no room for open leaves a closed one is a stray board.
            .filter(|&leaf| {
                o.sides().iter().any(|(c, d)| {
                    let (x, z) = (c.x + o.normal.0 + d.0, c.z + o.normal.1 + d.1);
                    editor.get_block_absolute(x, o.from + abs, z) == Some(leaf)
                })
            })
        {
            // Closed: the leaves leave the piers and cover the glass.
            for (c, d) in o.sides() {
                for h in o.from..=o.to {
                    let (x, z) = (c.x + o.normal.0 + d.0, c.z + o.normal.1 + d.1);
                    editor.set_block_absolute(AIR, x, h + abs, z, Some(&[leaf]), None);
                }
            }
            leaves(editor, o, leaf, facing, o.from, abs);
        }

        // One added thing to a window, or the front is clutter.
        let below = o.from - 1;
        let house_full = fittings.one_cooler && (coolers > 0 || o.street);
        if screened.is_none()
            && !barred
            && !house_full
            && rest
            && cooled(config, o, fittings.cooled)
        {
            let at = o
                .front()
                .next()
                .filter(|&c| !ground && free(editor, c, below) && air(editor, c, below - 1));
            if let Some((x, z)) = at {
                // A flat grille on the wall; a slab or a block reads as a lump.
                let unit = make_open_trapdoor(IRON_TRAPDOOR, facing);
                put(editor, unit, (x, z), below + abs);
                coolers += 1;
                continue;
            }
        }
        if let Some((board, planter)) = fittings.sill {
            if !all_free(editor, below, below)
                || (ground && (barred || below <= config.start_y_offset))
            {
                continue;
            }
            let green = planter
                && !barred
                && !ground
                && (config.several || o.roll(config, PLANTER_SALT) < 0.5);
            for (x, z) in o.front() {
                put(
                    editor,
                    make_closed_trapdoor(board, facing, "top"),
                    (x, z),
                    below + abs,
                );
                if green {
                    let bush = BlockWithProperties::simple(FLOWERING_AZALEA_LEAVES);
                    put(editor, bush, (x, z), o.from + abs);
                }
            }
        }
    }
}

/// Whether the window has an air conditioner. They hang in straight columns up the wall, at most
/// one to four bays, so that a front keeps its order.
fn cooled(config: &BuildingConfig, o: &Opening, share: f64) -> bool {
    if config.several {
        return true;
    }
    let mut stack = coord_rng(o.bay.div_euclid(4), 0, config.style_seed ^ COOLED_SALT);
    // Rather at the back than on the street.
    let share = share * if o.street { 0.6 } else { 1.0 };
    stack.random_range(0..4) == o.bay.rem_euclid(4) && stack.random_bool(share.min(1.0))
}

/// Every window with its glass in place, storey by storey.
fn openings<'a>(editor: &WorldEditor, site: &Site, columns: &'a [WallColumn]) -> Vec<Opening<'a>> {
    let config = site.config;
    let abs = config.abs_terrain_offset;
    let mut bays: std::collections::BTreeMap<(usize, i32), Vec<&'a WallColumn>> =
        Default::default();
    for c in columns {
        if let BaySlot::Window { bay, .. } = c.slot() {
            bays.entry((c.run, bay)).or_default().push(c);
        }
    }
    let glass = |x: i32, h: i32, z: i32| {
        editor
            .get_block_absolute(x, h + abs, z)
            .is_some_and(|b| b.name().contains("glass"))
    };
    let mut out = Vec::new();
    for (bay, cols) in (0..).zip(bays.into_values()) {
        let (nx, nz) = cols[0].normal;
        // A window that turns a step of the wall has no one plane to hang things before.
        let plane = |c: &WallColumn| c.x * nx + c.z * nz;
        if (nx, nz) == (0, 0)
            || cols.iter().any(|c| {
                c.normal != (nx, nz)
                    || plane(c) != plane(cols[0])
                    || site.facade.is_stair(c.x, c.z)
                    || site.foreign(c.x + 2 * nx, c.z + 2 * nz)
                    || front_blocked(c, config, site.passages, site.facade, None)
            })
        {
            continue;
        }
        let first = cols[0];
        // The storeys over a door have windows like any other; its own keeps hood and portal.
        let door = cols.iter().any(|c| site.facade.is_door(c.x, c.z));
        let col = first.facade(site.facade);
        // The glass stands in the wall, or a block behind it in an empty shell.
        let glazed = |h: i32| {
            !(h <= config.lobby_top() && config.shopfront_column(col))
                && glazed_at(h, config, col)
                && (glass(first.x, h, first.z)
                    || (config.recess_windows && glass(first.x - nx, h, first.z - nz)))
        };
        let top = config.end_row();
        let mut h = config.start_y_offset + 1;
        while h < top {
            if !glazed(h) {
                h += 1;
                continue;
            }
            let from = h;
            while h + 1 < top
                && glazed(h + 1)
                && storey_of(config, h + 1).max(0) == storey_of(config, from).max(0)
            {
                h += 1;
            }
            let to = h;
            h += 1;
            let storey = storey_of(config, from).max(0);
            if door && storey == 0 {
                continue;
            }
            out.push(Opening {
                cols: cols.clone(),
                normal: (nx, nz),
                bay,
                street: site.facade.has_any_street && site.facade.is_street(first.x, first.z),
                storey,
                from,
                to,
            });
        }
    }
    out
}

/// Sets a block where nothing stands.
fn put(editor: &mut WorldEditor, block: BlockWithProperties, (x, z): (i32, i32), y: i32) {
    editor.set_block_with_properties_absolute(block, x, y, z, Some(&[AIR]), None);
}

/// Bars or lattice before the window up to row `to`, each joined to the next and out to the sides.
fn lattice(editor: &mut WorldEditor, o: &Opening, block: Block, to: i32, abs: i32) {
    use crate::element_processing::connected_blocks::joined;
    let along_x = o.normal.1 != 0;
    let piece = joined(block, [!along_x, !along_x, along_x, along_x]);
    for h in o.from..=to {
        for (x, z) in o.front() {
            put(editor, piece.clone(), (x, z), h + abs);
        }
    }
}

/// Iron bars where the glass of a window stands in the wall, or in the wall before recessed glass.
fn bar_window(editor: &mut WorldEditor, o: &Opening, own: &[Block], abs: i32) {
    use crate::element_processing::connected_blocks::joined;
    let along_x = o.normal.1 != 0;
    let piece = joined(IRON_BARS, [!along_x, !along_x, along_x, along_x]);
    for h in o.from..=o.to {
        for c in &o.cols {
            editor.set_block_with_properties_absolute(
                piece.clone(),
                c.x,
                h + abs,
                c.z,
                Some(own),
                None,
            );
        }
    }
}

/// Shutter leaves flat before the glass, from row `from` up.
fn leaves(editor: &mut WorldEditor, o: &Opening, leaf: Block, facing: &str, from: i32, abs: i32) {
    let leaf = make_open_trapdoor(leaf, facing);
    for h in from..=o.to {
        for (x, z) in o.front() {
            put(editor, leaf.clone(), (x, z), h + abs);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coordinate_system::cartesian::XZBBox;
    use crate::coordinate_system::geographic::LLBBox;
    use crate::element_processing::building_test_support::{
        bitmap_with_rect, rect_way, test_editor_at,
    };
    use clap::Parser as _;
    use std::cell::Cell;

    thread_local! {
        /// Fittings every building gets, in place of its kit's.
        pub(super) static HUNG: Cell<Option<Fittings>> = const { Cell::new(None) };
    }

    type World = HashMap<(i32, i32, i32), Block>;
    /// The building, the wall of its neighbour and the edge of the street.
    const HOUSE: (i32, i32, i32, i32) = (20, 20, 44, 34);
    const NEIGHBOUR: (i32, i32, i32, i32) = (46, 20, 60, 34);
    const ROAD_EDGE: i32 = 19;

    /// Where a block is a metre and a half of ground, the wall between windows is fewer blocks,
    /// and flats of the last eighty years have no slits in either place.
    #[test]
    fn windows_never_run_together_in_any_kit() {
        let mut walls = crate::regional_style::shipped_blocks(Field::WallsWall);
        walls.retain(|&b| !is_glass_wall(b));
        assert!(walls.len() > 20, "{}", walls.len());
        let unlisted: Vec<&str> = walls
            .iter()
            .filter(|&&b| super::walls::brightness(b).is_none())
            .map(|b| b.name())
            .collect();
        assert!(unlisted.is_empty(), "no brightness for {unlisted:?}");
        let bands = [
            POLISHED_BLACKSTONE,
            BLACK_TERRACOTTA,
            POLISHED_DEEPSLATE,
            BROWN_TERRACOTTA,
            GRAY_TERRACOTTA,
            WHITE_CONCRETE,
            SMOOTH_STONE,
        ];
        let glasses = [
            GLASS,
            GRAY_STAINED_GLASS,
            LIGHT_GRAY_STAINED_GLASS,
            BLACK_STAINED_GLASS,
            BROWN_STAINED_GLASS,
            CYAN_STAINED_GLASS,
        ];
        for &wall in &walls {
            for band in bands {
                for glass in glasses {
                    let mut config = BuildingConfig {
                        wall_block: wall,
                        window_block: contrasting(wall, glass),
                        spandrel_block: band,
                        accent_block: band,
                        floor_band: Some(band),
                        use_accent_lines: true,
                        trim_block: band,
                        several: true,
                        ..style_tests::test_config(40, false, false)
                    };
                    tell_apart(&mut config);
                    let glass = config.window_block;
                    let say = format!("{} {} {}", wall.name(), band.name(), glass.name());
                    assert!(told_apart(wall, glass), "{say}");
                    for b in [config.spandrel_block, config.accent_block] {
                        assert!(told_apart(b, glass), "{say}: {}", b.name());
                    }
                    assert!(told_apart(config.floor_band.unwrap(), glass), "{say}");
                }
            }
        }
    }

    #[test]
    fn a_front_of_several_storeys_has_one_kind_of_extra_at_most() {
        let all = Fittings {
            rail: true,
            grille: (true, true),
            sill: Some((IRON_TRAPDOOR, true)),
            shade: Some(IRON_TRAPDOOR),
            cooled: 0.5,
            ..Fittings::default()
        };
        let mut bare = 0;
        for seed in 0..600 {
            let kept = all.one_kind(seed);
            let kinds = [kept.grille.0, kept.sill.is_some(), kept.cooled > 0.0];
            assert!(kinds.iter().filter(|&&k| k).count() <= 1, "{kept:?}");
            assert!(!kept.rail && !kept.grille.1 && kept.shade.is_none());
            bare += i32::from(kept == Fittings::default());
        }
        assert!((140..260).contains(&bare), "{bare}");
        assert_eq!(Fittings::default().one_kind(3), Fittings::default());
    }

    #[test]
    fn kits_count_in_metres() {
        let mean = |metre: f64, usage: Use, age: Age, part: fn(BayRhythm) -> i32| -> f64 {
            let draw = |seed: u64| {
                let look = Regional::new(0, Place::InnerCity, age, usage, seed);
                let own = WindowArchetype::Portrait.rhythm();
                part(bays(
                    Some(look),
                    BuildingCategory::Residential,
                    WindowArchetype::Portrait,
                    own,
                    0,
                    metre,
                ))
            };
            (0..4000).map(|s| f64::from(draw(s))).sum::<f64>() / 4000.0
        };
        let gap = |metre| mean(metre, Use::Flats, Age::To1990, |b| b.pier);
        assert!(gap(1.5) < gap(1.0), "{} {}", gap(1.5), gap(1.0));
        assert!(gap(1.5) >= 1.0);
        let width = |age| mean(1.0, Use::Flats, age, |b| b.window);
        assert!(width(Age::To1990) >= 1.6, "{}", width(Age::To1990));
        let village = |metre| {
            bays(
                Some(Regional::new(
                    0,
                    Place::Village,
                    Age::Pre1900,
                    Use::House,
                    3,
                )),
                BuildingCategory::House,
                WindowArchetype::Portrait,
                WindowArchetype::Portrait.rhythm(),
                0,
                metre,
            )
        };
        assert_eq!(village(1.0), village(1.5));
        // Nothing is widened for the houses whose windows were counted.
        assert!(modern_window(&Regional::new(
            0,
            Place::Village,
            Age::Pre1900,
            Use::Farm,
            1
        ))
        .is_none());
    }

    /// A house right at a street, a neighbour one block from its east wall.
    fn world(id: u64, tags: &[(&str, &str)], interior: bool, hung: Fittings) -> World {
        HUNG.set(Some(hung));
        let xz = XZBBox::rect_from_xz_lengths(80.0, 60.0).unwrap();
        let road = bitmap_with_rect(&xz, 0, ROAD_EDGE - 4, 79, ROAD_EDGE);
        let mut footprints = bitmap_with_rect(&xz, HOUSE.0, HOUSE.1, HOUSE.2, HOUSE.3);
        for x in NEIGHBOUR.0..=NEIGHBOUR.2 {
            for z in NEIGHBOUR.1..=NEIGHBOUR.3 {
                footprints.set(x, z);
            }
        }
        let way = rect_way(id, HOUSE.0, HOUSE.1, HOUSE.2, HOUSE.3, tags);
        let mut element = crate::osm_parser::ProcessedElement::Way(way);
        super::super::mark(
            std::slice::from_mut(&mut element),
            &xz,
            1.0,
            &Default::default(),
            None,
            |_, _| (44.43, 26.10),
        );
        let crate::osm_parser::ProcessedElement::Way(way) = element else {
            unreachable!()
        };
        let mut editor = test_editor_at(&xz, LLBBox::new(44.42, 26.09, 44.43, 26.10).unwrap());
        let cache = FloodFillCache::new();
        let passages = CoordinateBitmap::new_empty();
        let groups = FnvHashMap::default();
        let ctx = BuildingContext {
            flood_fill_cache: &cache,
            building_passages: &passages,
            rail_passages: crate::element_processing::railways::RailPassages::none(),
            road_mask: &road,
            building_footprints: &footprints,
            group_members: &groups,
            relation_part_groups: &Default::default(),
            neighbour_heights: no_neighbour_heights(),
            party_tops: no_party_tops(),
            inset_plan: no_inset_plan(),
            interior_uses:
                crate::element_processing::subprocessor::interior::InteriorUseIndex::empty(),
            row_runs: crate::element_processing::buildings::no_row_runs(),
            streets: None,
            eras: None,
            bridge_decks: None,
        };
        let mut args = Args::parse_from([
            "arnis",
            "--bbox",
            "1,2,3,4",
            "--mode",
            "geo-only",
            "--ground-level",
            "0",
        ]);
        args.interior = interior;
        generate_buildings(&mut editor, &way, &args, None, None, &ctx, way.id);
        HUNG.set(None);
        let mut out = World::new();
        for x in 0..80 {
            for z in 0..60 {
                for y in -2..60 {
                    if let Some(b) = editor.get_block_absolute(x, y, z).filter(|&b| b != AIR) {
                        out.insert((x, y, z), b);
                    }
                }
            }
        }
        out
    }

    fn everything() -> [Fittings; 4] {
        let none = Fittings::default();
        [
            Fittings {
                grille: (true, true),
                cooled: 1.0,
                sill: Some((IRON_TRAPDOOR, true)),
                ..none
            },
            Fittings {
                screen: Some(Screen {
                    lattice: SPRUCE_FENCE,
                    boxed: Some(SPRUCE_SLAB),
                    ground: true,
                }),
                ..none
            },
            Fittings {
                roller: Some(PALE_OAK_TRAPDOOR),
                shade: Some(IRON_TRAPDOOR),
                rail: true,
                ..none
            },
            Fittings {
                leaf: Some(SPRUCE_TRAPDOOR),
                cooled: 1.0,
                ..none
            },
        ]
    }

    #[test]
    fn fittings_take_only_air_and_leave_door_street_and_neighbour_free() {
        let mut hung = [0; 4];
        for id in 1..=12u64 {
            for interior in [false, true] {
                let tags: &[(&str, &str)] = if id % 2 == 0 {
                    &[("building", "house"), ("building:levels", "2")]
                } else {
                    &[("building", "apartments"), ("building:levels", "5")]
                };
                let bare = world(id, tags, interior, Fittings::default());
                let doors: Vec<_> = bare
                    .iter()
                    .filter(|(_, b)| b.name().ends_with("_door"))
                    .map(|(&c, _)| c)
                    .collect();
                assert!(!doors.is_empty(), "building {id} has no door");
                for (i, fittings) in everything().into_iter().enumerate() {
                    let dressed = world(id, tags, interior, fittings);
                    for (cell, was) in &bare {
                        let now = dressed.get(cell);
                        // The yard comes last and leaves out what no longer has room.
                        let outside = cell.0 < HOUSE.0
                            || cell.0 > HOUSE.2
                            || cell.2 < HOUSE.1
                            || cell.2 > HOUSE.3;
                        // A shutter that closes leaves the pier it was folded back on.
                        let closing = fittings.leaf == Some(*was);
                        let barred = fittings.grille.0
                            && was.name().contains("glass")
                            && now == Some(&IRON_BARS);
                        if barred {
                            continue;
                        }
                        if now.is_none() && outside && (cell.1 <= 3 || closing) {
                            continue;
                        }
                        assert_eq!(now, Some(was), "{i} changed {cell:?} of {id}");
                    }
                    for (&(x, y, z), b) in dressed.iter().filter(|(c, _)| !bare.contains_key(c)) {
                        hung[i] += 1;
                        assert!(
                            !(x >= NEIGHBOUR.0 && (NEIGHBOUR.1..=NEIGHBOUR.3).contains(&z)),
                            "{b:?} in the neighbour of {id}"
                        );
                        assert!(
                            z > ROAD_EDGE || y > CLEAR_OF_STREET,
                            "{b:?} at {y} in the street"
                        );
                        assert!(
                            !doors.iter().any(|d| {
                                (d.0 - x).abs() + (d.2 - z).abs() <= 1 && (y - d.1).abs() <= 1
                            }),
                            "{b:?} at {x} {y} {z} before a door of {id}"
                        );
                    }
                }
            }
        }
        assert!(hung.iter().all(|&n| n > 50), "{hung:?}");
    }

    #[test]
    fn the_windows_over_a_door_are_fitted_like_the_others() {
        let shaded = Fittings {
            shade: Some(IRON_TRAPDOOR),
            ..Fittings::default()
        };
        let tags: &[(&str, &str)] = &[("building", "apartments"), ("building:levels", "4")];
        let (mut windows, mut fitted) = (0, 0);
        for id in 1..25 {
            let bare = world(id, tags, false, Fittings::default());
            let after = world(id, tags, false, shaded);
            let doors: Vec<_> = bare
                .iter()
                .filter(|(c, b)| c.2 == HOUSE.1 && b.name().ends_with("_door"))
                .map(|(c, _)| *c)
                .collect();
            let glass = |x: i32, y: i32| {
                (HOUSE.1..HOUSE.1 + 2).any(|z| {
                    bare.get(&(x, y, z))
                        .is_some_and(|b| b.name().contains("glass"))
                })
            };
            for (x, y, z) in doors {
                // Heads of the windows over the ground storey, with nothing before them yet.
                for h in y + 6..y + 20 {
                    let head = glass(x, h - 1) && !glass(x, h);
                    if head && !bare.contains_key(&(x, h, z - 1)) {
                        windows += 1;
                        fitted += i32::from(after.contains_key(&(x, h, z - 1)));
                    }
                }
                for h in y..y + 3 {
                    let at = (x, h, z - 1);
                    assert_eq!(bare.get(&at), after.get(&at), "way {id} at {at:?}");
                }
            }
        }
        assert!(
            windows > 20 && fitted * 10 >= windows * 8,
            "{fitted} of {windows}"
        );
    }

    #[test]
    fn an_arch_takes_the_upper_corners_of_a_window_and_nothing_else() {
        let tags: &[(&str, &str)] = &[("building", "apartments"), ("building:levels", "3")];
        let arch = Fittings {
            arch: true,
            ..Fittings::default()
        };
        let mut arches = 0;
        for id in 1..=8 {
            let bare = world(id, tags, true, Fittings::default());
            let arched = world(id, tags, true, arch);
            for (&(x, y, z), was) in &bare {
                let now = arched[&(x, y, z)];
                if now != *was {
                    arches += 1;
                    assert!(was.name().contains("glass") && now.name().ends_with("_stairs"));
                    let above = bare.get(&(x, y + 1, z));
                    assert!(above.is_none_or(|b| !b.name().contains("glass")));
                }
            }
            assert_eq!(bare.len(), arched.len());
        }
        assert!(arches > 20, "{arches}");
    }

    #[test]
    fn rows_of_glass_stay_inside_the_storey() {
        for cycle in 3..=5 {
            for rows in 1..=9 {
                for high in [false, true] {
                    let own = GlassRows {
                        rows,
                        high,
                        rail: false,
                    };
                    let glass: Vec<i32> = (1..cycle)
                        .filter(|&r| own.upper(r, cycle) == Some(true))
                        .collect();
                    assert!(!glass.is_empty());
                    if high {
                        assert_eq!(glass.last(), Some(&(cycle - 1)));
                    }
                    let (from, to) = own.ground(cycle).unwrap();
                    assert!(from >= 2 && to >= from, "{own:?} {cycle}: {from}..{to}");
                }
            }
        }
        assert_eq!(GlassRows::default().upper(1, 3), None);
        assert_eq!(GlassRows::default().ground(3), None);
    }

    #[test]
    fn a_sill_over_a_low_wall_still_leaves_a_window() {
        // Three rows of wall, and a kit whose small high windows start on the fourth.
        let mut c = crate::element_processing::buildings::style_tests::test_config(3, false, false);
        (c.flush, c.ground_extra) = (true, 0);
        c.glass_rows = GlassRows {
            rows: 1,
            high: true,
            rail: false,
        };
        let col = ColumnFacade {
            slot: BaySlot::Window {
                k: 0,
                width: 1,
                bay: 0,
            },
            ..ColumnFacade::default()
        };
        let glazed = |h| determine_wall_block_at_position_pristine(h, &c, col) == c.window_block;
        assert_eq!((1..=3).filter(|&h| glazed(h)).collect::<Vec<_>>(), vec![3]);
    }

    #[test]
    fn every_glass_of_a_window_has_its_pane() {
        for glass in [
            GLASS,
            GRAY_STAINED_GLASS,
            LIGHT_GRAY_STAINED_GLASS,
            BLACK_STAINED_GLASS,
            BROWN_STAINED_GLASS,
            CYAN_STAINED_GLASS,
            LIGHT_BLUE_STAINED_GLASS,
            WHITE_STAINED_GLASS,
        ] {
            let pane = pane_of(glass).unwrap();
            assert_eq!(pane.name(), format!("{}_pane", glass.name()));
        }
        assert_eq!(pane_of(STONE), None);
    }
}
