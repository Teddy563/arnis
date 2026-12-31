//! Walls: material, bands, corners, cornice and pattern (`walls.*`).
//!
//! `plan` settles everything per building in a [`Kit`]. What follows rows is chosen cell by cell
//! in `block_at`; what follows bays and corners is laid over the plain wall by `build`.

use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Pattern {
    /// The kit leaves the pattern to the generator.
    #[default]
    Open,
    Plain,
    /// Timber posts and beams.
    HalfTimber,
    /// Concrete posts and slab edges round bare masonry.
    Frame,
    /// Painted boards edged in trim boards.
    Boards,
    /// Every third row a tone off, as laid stone.
    Courses,
    /// Joints of large panels, storey by storey and up some piers.
    Joints,
    /// Sheets of another wall of the quarter, a storey high.
    Sheets,
    /// Damp at the foot of the wall and below its flat top.
    Stains,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) enum Corners {
    Plain,
    /// Stones long and short in turn.
    Quoins,
    /// One flush strip up a free corner.
    Strips,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) enum Cornice {
    None,
    Slab,
    Stepped,
    Heavy,
    Teeth,
    Brackets,
}

/// Where rainwater comes down the front.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) enum Pipes {
    None,
    /// At the line between two houses.
    Party,
    /// At a free corner.
    Corner,
}

/// The walls of one building after the kits. Where `corners`, `cornice` or `pipes` is set, the
/// generator's own is left out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in super::super) struct Kit {
    /// `block_at` has something to choose.
    rows: bool,
    pattern: Pattern,
    /// Second block of the pattern.
    tone: Option<Block>,
    /// Wall of the ground storey.
    ground: Option<Block>,
    /// Masonry of the sides, where only the street front is rendered.
    bare: Option<Block>,
    plinth_rows: i32,
    pub(in super::super) corners: Option<Corners>,
    /// Stone of the corners and strips.
    edge: Option<Block>,
    /// Flush strips up the piers.
    strips: bool,
    pub(in super::super) cornice: Option<Cornice>,
    /// Block of the cornice where it is not of the trim.
    crown: Option<Block>,
    pub(in super::super) pipes: Option<Pipes>,
    /// Trim course over the ground storey.
    course: bool,
}

/// How far along a wall, in blocks, a bay or balcony counts towards what a window may carry. The
/// far end of a long wall may lie in another piece of the world, which knows nothing of this one.
const BESIDE: i32 = 8;

/// What a front may still carry once walls, bays and balconies stand: points of
/// [`relief_budget`], spent in the order door hood, window hoods, bars and coolers.
pub(super) struct Purse {
    left: i32,
    /// Bays and balconies that were built, by run: position and cost.
    built: FnvHashMap<usize, Vec<(i32, i32)>>,
    door: i32,
    hoods: i32,
}

impl Purse {
    /// `None` where the walls have no kit, whose fronts stay as they are. `hung` holds the cells
    /// of the bays and balconies of the look, each with its cost.
    pub(super) fn of(
        editor: &WorldEditor,
        site: &Site,
        hung: &FnvHashMap<(i32, i32), i32>,
    ) -> Option<Self> {
        let config = site.config;
        let kit = config.walls;
        if kit == Kit::default() {
            return None;
        }
        let storeys = config.storeys();
        let front = front_width(site.element, site.facade);
        // Under a pitched roof the eave is the cornice, and one storey has none.
        let flush = site.roof_type != RoofType::Flat && kit.cornice != Some(Cornice::Brackets);
        let cornice = if storeys < 2 || flush {
            0
        } else {
            kit.cornice_cost()
        };
        let pilasters = 2 * i32::from(config.pilasters.is_some());
        let first = config.start_y_offset + config.grammar_anchor() + config.floor_cycle;
        let top = config.start_y_offset + config.building_height;
        let mut built: FnvHashMap<usize, Vec<(i32, i32)>> = FnvHashMap::default();
        for wc in facade_columns(&site.element.nodes, config).iter() {
            let (x, z) = (wc.x + wc.normal.0, wc.z + wc.normal.1);
            // The generator's own balconies are told by their floors.
            let floor = |h: i32| {
                editor
                    .get_block_absolute(x, h + config.abs_terrain_offset, z)
                    .is_some_and(|b| b != AIR && !b.name().ends_with("_trapdoor"))
            };
            let cost = hung.get(&(x, z)).copied().or_else(|| {
                (site.facade.is_balcony_front(wc.x, wc.z)
                    && !site.foreign(x, z)
                    && (first..top - 1)
                        .step_by(config.floor_cycle.max(1) as usize)
                        .any(floor))
                .then_some(1)
            });
            if let Some(cost) = cost {
                built.entry(wc.run).or_default().push((wc.pos, cost));
            }
        }
        Some(Self {
            left: relief_budget(front, storeys, config.category) - cornice - pilasters,
            built,
            door: 0,
            hoods: 0,
        })
    }

    /// Points left at a place on a wall; a window asks at its first column, so that all of it
    /// gets one answer.
    fn at(&self, run: usize, pos: i32) -> i32 {
        let near = |cost: i32| {
            self.built.get(&run).is_some_and(|b| {
                b.iter()
                    .any(|&(p, c)| c == cost && (p - pos).abs() <= BESIDE)
            })
        };
        self.left - 2 * i32::from(near(2)) - i32::from(near(1))
    }

    fn at_window(&self, wc: &WallColumn) -> i32 {
        let k = match wc.slot() {
            BaySlot::Window { k, .. } => k,
            _ => 0,
        };
        self.at(wc.run, wc.pos - k)
    }

    /// Whether the hood of a door in the wall at (x, z) may hang, and its point.
    pub(super) fn hangs_door(&self, site: &Site, (x, z): (i32, i32)) -> bool {
        facade_columns(&site.element.nodes, site.config)
            .iter()
            .find(|wc| (wc.x, wc.z) == (x, z))
            .is_none_or(|wc| self.at(wc.run, wc.pos) > 0)
    }

    pub(super) fn door_hooded(&mut self) {
        self.door = 1;
    }

    /// Whether bars on the ground storey may stand before a window.
    pub(super) fn bars(&self, wc: &WallColumn) -> bool {
        self.at_window(wc) > 0
    }

    /// Whether what comes last, upper bars and coolers, may.
    pub(super) fn rest(&self, wc: &WallColumn) -> bool {
        self.at_window(wc) - self.door - self.hoods > 0
    }
}

/// The hoods over the windows, once it is known what else stands out of the front.
pub(super) fn window_hoods(editor: &mut WorldEditor, site: &Site, purse: &mut Purse) {
    let config = site.config;
    let storeys = config.storeys();
    let hooded_front = hooded_front(config);
    let rows = config.row.is_some_and(|r| r.heads);
    let every = config.kit.segmental
        || rows
        || hooded_front
        || (config.window_archetype == WindowArchetype::Hooded
            && config.region != BuildingRegion::Europe);
    // On one storey over the ground, or on all.
    let cost = if every { (storeys - 1).clamp(1, 2) } else { 1 };
    let may = |wc: &WallColumn| purse.at_window(wc) - purse.door >= cost;
    let mut some = false;
    if dresses_windows(config) {
        let part_probe = site.is_part().then_some((site.footprints, site.own_cells));
        for wc in facade_columns(&site.element.nodes, config).iter() {
            if may(wc) && !front_blocked(wc, config, site.passages, site.facade, part_probe) {
                let col = wc.facade(site.facade);
                lay_window_hoods(editor, site.element, config, wc, col, hooded_front);
                some |= config.dressed || config.kit.segmental;
            }
        }
    }
    row_houses::window_heads(
        editor,
        site.element,
        config,
        site.facade,
        site.passages,
        may,
    );
    if (every || config.window_archetype == WindowArchetype::Hooded || config.piano_nobile)
        && (some || rows)
    {
        purse.hoods = cost;
    }
}

impl Kit {
    fn cornice_cost(&self) -> i32 {
        match self.cornice {
            Some(Cornice::Heavy | Cornice::Teeth) => 2,
            Some(Cornice::None) | None => 0,
            _ => 1,
        }
    }

    /// Flush tones beside the wall block: posts, foot, corners and storey bands.
    pub(super) fn tones(&self, config: &BuildingConfig) -> i32 {
        [
            self.tone.is_some(),
            self.has_foot(),
            self.corners.is_some() || self.strips,
            config.floor_band.is_some(),
        ]
        .into_iter()
        .map(i32::from)
        .sum()
    }

    /// The ground storey has a wall or plinth of its own.
    pub(super) fn has_foot(&self) -> bool {
        self.ground.is_some() || self.plinth_rows > 0
    }
}

/// The wall blocks of an ordinary building.
pub(in super::super) fn pool(
    look: Option<Regional>,
    category: BuildingCategory,
) -> Option<WallPool> {
    look.filter(|_| ordinary(category))?.pool(Field::WallsWall)
}

/// The wall of a church, mosque or temple nobody mapped a material or colour for: the plaster
/// or mud most houses around it have. `None` where the kit's houses are mostly of something else.
pub(in super::super) fn of_worship(
    look: Option<Regional>,
    category: BuildingCategory,
) -> Option<Block> {
    let look = look.filter(|l| category == BuildingCategory::Religious && l.clads_worship)?;
    look.block_among(
        Field::WallsWall,
        &main_plaster(look.pool(Field::WallsWall)?),
    )
}

/// A great church is of stone where the houses are plastered, so it keeps the generator's
/// blocks; where the houses are of mud the great mosque is too.
pub(in super::super) fn of_its_size(look: Regional, great: bool) -> Regional {
    let mut look = look;
    look.clads_worship = !great || look.pool(Field::WallsWall).is_some_and(of_mud);
    look
}

/// Storeys from which a shop or a house is built as an office is, not of the old town's planks.
const NO_TIMBER_STOREYS: i32 = 6;

/// A high building whose storeys are not mapped was taken for a shop or a house of the old
/// town. Where those are of timber it takes what the kit has for offices.
pub(in super::super) fn of_its_height(look: Regional, storeys: i32) -> Regional {
    let timber =
        || (look.pool(Field::WallsWall)).is_some_and(|p| p.iter().any(|&(b, _)| is_timber(b)));
    if storeys < NO_TIMBER_STOREYS || !matches!(look.usage, Use::House | Use::Shop) || !timber() {
        return look;
    }
    let mut office = Regional::new(look.style, look.place, look.age, Use::Office, look.seed);
    office.clads_worship = look.clads_worship;
    office
}

/// Whether two walls in five or more are of mud: some mud among stone and brick is a barn.
fn of_mud(pool: &[(Block, u8)]) -> bool {
    let weight = |mud: bool| -> u32 {
        let of = |p: &&(Block, u8)| !mud || matches!(p.0, PACKED_MUD | MUD_BRICKS);
        pool.iter().filter(of).map(|p| u32::from(p.1)).sum()
    };
    5 * weight(true) >= 2 * weight(false)
}

/// The plaster and mud a pool is mostly of, none where it is mostly of brick, stone or wood.
fn main_plaster(pool: &[(Block, u8)]) -> Vec<(Block, u8)> {
    let sum = |pool: &[(Block, u8)]| pool.iter().map(|p| u32::from(p.1)).sum::<u32>();
    let mut plaster = pool.to_vec();
    plaster.retain(|p| is_plaster(p.0));
    if 2 * sum(&plaster) < sum(pool) {
        return Vec::new();
    }
    let most = plaster.iter().map(|p| p.1).max().unwrap_or(0);
    plaster.retain(|p| 2 * u32::from(p.1) >= u32::from(most));
    plaster
}

/// Mud or a rendered wall.
fn is_plaster(block: Block) -> bool {
    matches!(
        block,
        PACKED_MUD | MUD_BRICKS | STRIPPED_POPLAR_LOG | BONE_BLOCK
    ) || FACADE_TONES
        .iter()
        .any(|&(b, _, made)| b == block && made & RENDERED != 0)
}

/// The kit's plinth for a wall, which may be the wall's own block.
pub(in super::super) fn plinth(look: Option<Regional>, wall: Block) -> Option<Block> {
    beside(look, Field::WallsPlinth, wall)
        .or_else(|| look?.block(Field::WallsPlinth).filter(|&b| b == wall))
}

/// The kit's block for a trim, an accent, a shop frame or a plinth, unless the wall is of the
/// same or, plinths aside, the two clash.
pub(in super::super) fn beside(look: Option<Regional>, field: Field, wall: Block) -> Option<Block> {
    let base = matches!(field, Field::WallsPlinth | Field::WallsGroundWall);
    let block = match (field, look?.block(field)?) {
        // Plain black reads as a hole.
        (Field::GroundFrame, BLACK_CONCRETE) => GRAY_CONCRETE,
        (_, block) => block,
    };
    Some(block).filter(|&b| b != wall && b != AIR && (base || goes(wall, b)))
}

/// The block of one wall cell, `block` as the generator chose it. Called for every cell of
/// every wall, so it stays cheap: decide per building in `plan`.
#[inline]
pub(in super::super) fn block_at(
    block: Block,
    h: i32,
    config: &BuildingConfig,
    col: ColumnFacade,
) -> Block {
    // Glass, doors, bands and shop fronts stay as they are.
    if !config.walls.rows || block != config.wall_block {
        return block;
    }
    wall_cell(h, config, col)
}

fn wall_cell(h: i32, config: &BuildingConfig, col: ColumnFacade) -> Block {
    let kit = &config.walls;
    let row = h - config.start_y_offset;
    let low = h <= config.ground_floor_top();
    if row <= kit.plinth_rows {
        return config.plinth;
    }
    if let Some(ground) = kit.ground.filter(|_| low) {
        return ground;
    }
    let wall = config.wall_block;
    if config.party_at(h, col) {
        return wall;
    }
    if let Some(bare) = kit.bare.filter(|_| !col.street) {
        let slab = !low && config.floor_row(h) == 0;
        return kit.tone.filter(|_| slab).unwrap_or(bare);
    }
    let Some(tone) = kit.tone else { return wall };
    let toned = match kit.pattern {
        Pattern::Courses => row % 3 == 0,
        Pattern::Sheets => {
            let storey = storey_of(config, h);
            rooftops::hash2(
                config.style_seed,
                (col.wall_u + 2 * storey).div_euclid(4),
                storey,
            )
            .is_multiple_of(4)
        }
        Pattern::Stains => {
            let base = i32::from(config.base_course_block.is_some());
            let up = row - kit.plinth_rows.max(base);
            let down = config.building_height - row;
            let at = up.min(down);
            // Two rows at most, the second on half of the runs.
            at <= 1 + i32::from(up < down) && {
                let roll = rooftops::hash2(
                    config.style_seed ^ u64::from(up < down),
                    col.wall_u.div_euclid(3),
                    0,
                );
                let wet = roll.is_multiple_of(3);
                let deep = roll.is_multiple_of(2);
                wet && (at == i32::from(up < down) || deep)
            }
        }
        _ => false,
    };
    if toned {
        tone
    } else {
        wall
    }
}

/// Mean colours of blocks the kits set beside each other that `FACADE_TONES` leaves out.
const MORE_TONES: [(Block, (u8, u8, u8)); 36] = [
    (CUT_SANDSTONE, (218, 206, 159)),
    (COBBLESTONE, (128, 127, 128)),
    (STONE, (126, 126, 126)),
    (ANDESITE, (136, 136, 137)),
    (GRANITE, (149, 103, 86)),
    (GRAY_CONCRETE, (55, 58, 62)),
    (OAK_PLANKS, (162, 131, 79)),
    (SPRUCE_PLANKS, (115, 85, 49)),
    (BIRCH_PLANKS, (192, 175, 121)),
    (DARK_OAK_PLANKS, (67, 43, 20)),
    (DARK_OAK_LOG, (60, 47, 26)),
    (SPRUCE_LOG, (59, 38, 17)),
    (DIORITE, (189, 188, 189)),
    (POLISHED_BLACKSTONE, (53, 49, 57)),
    (BLACK_CONCRETE, (8, 10, 15)),
    (BLACK_TERRACOTTA, (37, 23, 16)),
    (BROWN_CONCRETE, (96, 60, 32)),
    (PINK_TERRACOTTA, (162, 78, 79)),
    (RED_CONCRETE, (142, 33, 33)),
    (ORANGE_CONCRETE, (224, 97, 1)),
    (YELLOW_CONCRETE, (241, 175, 21)),
    (GREEN_CONCRETE, (73, 91, 36)),
    (LIME_CONCRETE, (94, 169, 24)),
    (LIME_TERRACOTTA, (103, 117, 52)),
    (GREEN_STAINED_HARDENED_CLAY, (76, 83, 42)),
    (WAXED_OXIDIZED_COPPER, (82, 163, 133)),
    (DARK_PRISMARINE, (51, 91, 75)),
    (PRISMARINE, (99, 156, 151)),
    (CYAN_CONCRETE, (21, 119, 136)),
    (LIGHT_BLUE_CONCRETE, (36, 137, 199)),
    (BLUE_CONCRETE, (45, 47, 143)),
    (BLUE_TERRACOTTA, (74, 60, 91)),
    (PURPLE_CONCRETE, (100, 32, 156)),
    (MAGENTA_CONCRETE, (169, 48, 159)),
    (DEEPSLATE, (80, 80, 83)),
    (COBBLED_DEEPSLATE, (77, 77, 81)),
];

fn tone(block: Block) -> Option<(u8, u8, u8)> {
    let tones = FACADE_TONES.iter().map(|&(t, c, _)| (t, c));
    tones.chain(MORE_TONES).find(|t| t.0 == block).map(|t| t.1)
}

/// The colour of a block in Oklab, if listed.
pub(super) fn colour(block: Block) -> Option<(f32, f32, f32)> {
    tone(block).map(|c| crate::colors::oklab_components(&c))
}

/// How bright a block is, 0 to 255, by the tones here or else those of the map.
pub(super) fn brightness(block: Block) -> Option<f32> {
    let (r, g, b) =
        tone(block).or_else(|| crate::map_renderer::lut_color(block).map(|c| c.0.into()))?;
    Some(0.299 * f32::from(r) + 0.587 * f32::from(g) + 0.114 * f32::from(b))
}

/// Whether a block can be told from the wall it lies in. A colour not listed passes.
fn reads(wall: Block, block: Block) -> bool {
    const LEAST: f32 = 0.05;
    block != wall
        && match (colour(wall), colour(block)) {
            (Some(a), Some(b)) => crate::colors::oklab_distance_lab(a, b) >= LEAST * LEAST,
            _ => true,
        }
}

/// Whether a trim suits its wall. Greys, creams and timber suit any, and a white wall takes any
/// paint; beyond that the hues have to be near and the trim not loud. A colour not listed passes.
fn goes(wall: Block, trim: Block) -> bool {
    const GREY: f32 = 0.04;
    let (Some(w), Some(t)) = (colour(wall), colour(trim)) else {
        return true;
    };
    let (strong_w, strong_t) = (w.1.hypot(w.2), t.1.hypot(t.2));
    let pale = |c: (f32, f32, f32)| c.0 > 0.78;
    if is_timber(trim) || strong_t < GREY || (pale(t) && strong_t < 0.08) {
        return true;
    }
    if pale(w) {
        return strong_w < 0.02 || strong_t < 0.12;
    }
    if strong_w < GREY {
        return strong_t < 0.1;
    }
    let apart = (w.1 * t.1 + w.2 * t.2) / (strong_w * strong_t);
    strong_t < 0.13 && apart > 45_f32.to_radians().cos()
}

/// A block one soft step off a wall: joints, courses and stains.
pub(super) fn soft(wall: Block) -> Option<Block> {
    Some(match wall {
        WHITE_CONCRETE | CALCITE | SMOOTH_QUARTZ | QUARTZ_BLOCK | QUARTZ_BRICKS => MUSHROOM_STEM,
        MUSHROOM_STEM => WHITE_TERRACOTTA,
        POLISHED_DIORITE | DIORITE => SMOOTH_STONE,
        SMOOTH_SANDSTONE | SANDSTONE | CUT_SANDSTONE => MUSHROOM_STEM,
        END_STONE_BRICKS => SMOOTH_SANDSTONE,
        WHITE_TERRACOTTA => MUSHROOM_STEM,
        BRICK | GRANITE | POLISHED_GRANITE => TERRACOTTA,
        TERRACOTTA => BRICK,
        ORANGE_TERRACOTTA => TERRACOTTA,
        MUD_BRICKS => LIGHT_GRAY_TERRACOTTA,
        LIGHT_GRAY_TERRACOTTA => MUD_BRICKS,
        SMOOTH_STONE | LIGHT_GRAY_CONCRETE_POWDER => POLISHED_ANDESITE,
        LIGHT_GRAY_CONCRETE => SMOOTH_STONE,
        STONE_BRICKS | STONE => ANDESITE,
        ANDESITE | POLISHED_ANDESITE => STONE_BRICKS,
        COBBLESTONE => STONE_BRICKS,
        TUFF => ANDESITE,
        GRAY_CONCRETE => POLISHED_DEEPSLATE,
        DEEPSLATE_BRICKS | COBBLED_DEEPSLATE => DEEPSLATE,
        _ => return None,
    })
}

/// Bare masonry, which is never taken for render.
fn stone(wall: Block) -> bool {
    matches!(
        wall,
        SANDSTONE
            | SMOOTH_SANDSTONE
            | CUT_SANDSTONE
            | END_STONE_BRICKS
            | STONE_BRICKS
            | STONE
            | COBBLESTONE
            | ANDESITE
            | POLISHED_ANDESITE
            | GRANITE
            | POLISHED_GRANITE
            | DIORITE
            | POLISHED_DIORITE
            | TUFF
            | DEEPSLATE_BRICKS
            | COBBLED_DEEPSLATE
    )
}

fn bricks(wall: Block) -> bool {
    matches!(
        wall,
        BRICK | TERRACOTTA | MUD_BRICKS | GRANITE | NETHER_BRICK | RED_NETHER_BRICKS
    )
}

/// The kit's timber: the block of the posts and that of the beams.
fn timbers(look: &Regional, wall: Block) -> Option<(Block, Block)> {
    let own = [Field::WallsTrim, Field::WallsAccent]
        .into_iter()
        .filter_map(|f| look.block(f))
        .find(|&b| is_timber(b));
    [own, Some(DARK_OAK_LOG), Some(SPRUCE_PLANKS)]
        .into_iter()
        .flatten()
        .find(|&b| reads(wall, b))
        .map(|b| match b {
            DARK_OAK_LOG | DARK_OAK_PLANKS => (DARK_OAK_LOG, DARK_OAK_PLANKS),
            // Its bark has the tone of dark oak boards.
            SPRUCE_LOG => (SPRUCE_LOG, DARK_OAK_PLANKS),
            b => (b, b),
        })
}

/// What may stand out of a front, in points, so that no front gets every ornament at once. A
/// cornice costs 1, its brackets 1, pilasters 2; a wall away from the street has half.
pub(super) fn relief_budget(front: i32, storeys: i32, category: BuildingCategory) -> i32 {
    if matches!(
        category,
        BuildingCategory::Farm | BuildingCategory::Industrial | BuildingCategory::Warehouse
    ) {
        return 1;
    }
    let tall = match storeys {
        ..=1 => 1,
        2 => 2,
        3 | 4 => 3,
        _ => 4,
    };
    let wide = match front {
        ..=4 => 1,
        5..=7 => 2,
        _ => 4,
    };
    tall.min(wide)
}

/// Blocks along the longest wall no neighbour stands against.
fn front_width(element: &ProcessedWay, facade: &FacadePlan) -> i32 {
    let party = |i: usize| {
        let segment = facade.segments.get(i).and_then(|s| s.as_ref());
        segment.is_some_and(|s| s.class == FacadeClass::Party)
    };
    let walls = element.nodes.windows(2).enumerate();
    walls
        .filter(|&(i, _)| !party(i))
        .map(|(_, w)| f64::from(w[1].x - w[0].x).hypot(f64::from(w[1].z - w[0].z)) as i32 + 1)
        .max()
        .unwrap_or(0)
}

/// The country a style begins with, as the kits name them.
pub(super) fn country(look: &Regional) -> &'static str {
    let name = style::style_name(look.style);
    match name.split('-').next() {
        Some("finland") => "fi",
        Some(code) if code.len() == 2 => code,
        _ => "",
    }
}

fn old(look: &Regional) -> bool {
    matches!(look.age, Age::Pre1900 | Age::To1945)
}

/// Pipes on fronts of before 1945: houses in 100 with one at the house line, and at a corner.
fn pipe_shares(country: &str) -> Option<(u32, u32)> {
    Some(match country {
        "de" => (70, 0),
        "fr" | "cz" | "hu" | "sk" | "si" | "hr" | "pl" | "gb" | "it" | "be" | "nl" | "se"
        | "no" | "fi" | "dk" | "ee" | "lv" | "lt" => (60, 0),
        "ro" => (50, 20),
        "ru" | "by" | "ua" | "kz" => (20, 60),
        "in" | "bd" => (20, 40),
        "jp" => (45, 0),
        "br" => (25, 0),
        "us" => (0, 10),
        "ca" => (0, 20),
        _ => return None,
    })
}

fn pipes(look: &Regional, seed: u64) -> Option<Pipes> {
    let (party, corner) = pipe_shares(country(look)).filter(|_| old(look))?;
    let roll = element_rng(seed ^ 0x91BE_0000_0000_0001).random_range(0..100);
    Some(if roll < party {
        Pipes::Party
    } else if roll < party + corner {
        Pipes::Corner
    } else {
        Pipes::None
    })
}

/// Painted metal and wood of the cornices on American rows, darker than their stone.
fn painted_cornice(look: &Regional, wall: Block, seed: u64) -> Option<Block> {
    const PAINTS: [Block; 6] = [
        DARK_OAK_PLANKS,
        POLISHED_BLACKSTONE,
        DARK_PRISMARINE,
        POLISHED_DEEPSLATE,
        SMOOTH_STONE,
        SMOOTH_QUARTZ,
    ];
    if country(look) != "us" || !old(look) || is_timber(wall) {
        return None;
    }
    let paint = PAINTS[element_rng(seed ^ 0xC0A1_0000_0000_0001).random_range(0..PAINTS.len())];
    Some(paint).filter(|&b| reads(wall, b))
}

/// Concrete between brick, new and weathered. Light gray concrete is olive, andesite too
/// grainy, and powder would fall from over a window.
const FRAME_TONES: [Block; 2] = [SMOOTH_STONE, STONE];

/// Whether a brick house shows the posts of its frame, and the block of its slabs: a third shows
/// both, a third the slabs alone, a third neither. In one manner a street is a single grid.
fn frame_look(id: u64, face: Block) -> (bool, Option<Block>) {
    let mut rng = element_rng(id ^ 0xF4A3_0000_0000_0001);
    let manner = rng.random_range(0..3);
    let from = rng.random_range(0..FRAME_TONES.len());
    let tones = FRAME_TONES
        .iter()
        .cycle()
        .skip(from)
        .take(FRAME_TONES.len());
    let tone = tones.copied().find(|&b| reads(face, b));
    (manner == 0, tone.filter(|_| manner < 2))
}

/// The kit's words for one building.
#[derive(Clone, Copy, Debug, Default)]
struct Words {
    pattern: Option<&'static str>,
    corners: Option<&'static str>,
    cornice: Option<&'static str>,
    relief: Option<&'static str>,
}

/// Changes the plan before a block is set.
pub(super) fn plan(
    config: &mut BuildingConfig,
    element: &ProcessedWay,
    facade: &FacadePlan,
    look: &Regional,
) {
    let words = Words {
        pattern: look.word(Field::WallsPattern),
        corners: look.word(Field::WallsCorners),
        cornice: look.word(Field::WallsCornice),
        relief: look.word(Field::WallsRelief),
    };
    settle(config, element, front_width(element, facade), look, words);
}

fn settle(
    config: &mut BuildingConfig,
    element: &ProcessedWay,
    front: i32,
    look: &Regional,
    words: Words,
) {
    let wall = config.wall_block;
    if !ordinary(config.category) || config.timber.is_some() || is_glass_wall(wall) {
        return;
    }
    let mapped = |keys: &[&str]| keys.iter().any(|k| element.tags.contains_key(*k));
    let material = mapped(&WALL_MATERIAL_KEYS);
    let colour = mapped(&["building:colour", "colour"]);
    let storeys = config.storeys();
    let trim = config.trim_block;
    // The kit's band and edge blocks that show on this wall, the likeliest first.
    let shown = |fields: [Field; 2]| {
        let drawn = fields.into_iter().filter_map(|f| look.block(f));
        drawn
            .chain([trim])
            .find(|&b| b != AIR && !is_glass_wall(b) && reads(wall, b) && goes(wall, b))
    };
    let mut kit = Kit {
        edge: shown([Field::WallsTrim, Field::WallsAccent]),
        ..Kit::default()
    };
    let mut points = relief_budget(front, storeys, config.category);
    let tower = config.is_tall_building || config.storey_rows() > 12 * config.floor_cycle;
    if !tower {
        kit.cornice = words
            .cornice
            .filter(|_| config.top_band.is_none())
            .map(|word| match word {
                // Teeth and brackets over one or two storeys are noise; rafter ends are not.
                "heavy" if storeys >= 4 && points >= 2 => Cornice::Heavy,
                "heavy" | "stepped" => Cornice::Stepped,
                "brick_teeth" if storeys >= 3 && points >= 2 => Cornice::Teeth,
                "slab" | "brick_teeth" => Cornice::Slab,
                "timber_brackets" => Cornice::Brackets,
                _ => Cornice::None,
            });
        points -= kit.cornice_cost();
        kit.crown = painted_cornice(look, wall, config.style_seed).filter(|_| storeys >= 2);
        // A chain is street detail, lost higher up.
        kit.pipes = pipes(look, config.element_id).filter(|_| storeys <= 6);
    }

    if config.is_ground_level && config.has_windows {
        if let Some(rows) = look.between(Field::WallsPlinthRows) {
            // A low house keeps wall between its base and its windows' heads.
            let rows = if storeys < 2 { rows.min(2) } else { rows };
            kit.plinth_rows = if config.plinth == wall { 0 } else { rows };
            config.base_course_block = (kit.plinth_rows > 0).then_some(config.plinth);
        }
        if storeys >= 2 && !material && !colour {
            kit.ground = beside(Some(*look), Field::WallsGroundWall, wall);
            config.rustication &= kit.ground.is_none();
        }
    }

    match words.relief {
        Some("flat") => {
            config.pilasters = None;
            config.coursed = false;
            config.rustication = false;
        }
        Some("bands") => {
            config.floor_band = config.floor_band.or(kit.edge.filter(|_| storeys >= 2));
        }
        Some("pilasters") if config.shutters.is_none() && !config.surrounds => {
            // Out of the wall on a big old front only, else a strip of paint.
            let proud = storeys >= 4 && front >= 12 && config.dressed && points >= 2;
            if proud {
                config.pilasters = config.pilasters.or(kit.edge.map(|b| (2, b)));
            } else {
                config.pilasters = None;
                kit.strips = storeys >= 2;
            }
        }
        Some("ornate") => {
            kit.course = storeys >= 2;
            kit.corners = Some(Corners::Strips);
        }
        _ => {}
    }

    let word = words.pattern.filter(|_| !material);
    kit.pattern = match word {
        Some("plain") => Pattern::Plain,
        Some("half_timber") => Pattern::HalfTimber,
        Some("confined_frame") => Pattern::Frame,
        Some("timber_boards") => Pattern::Boards,
        Some("stone_courses") if stone(wall) || bricks(wall) => Pattern::Courses,
        Some("panel_joints") => Pattern::Joints,
        Some("patched") if look.place == Place::Informal => Pattern::Sheets,
        Some("patched") => Pattern::Stains,
        Some(
            "stone_courses" | "storey_bands" | "brick_bands" | "tile_panels" | "corner_stones",
        ) => Pattern::Plain,
        _ => Pattern::Open,
    };
    if kit.pattern != Pattern::Open {
        config.use_accent_lines = false;
        if words.relief != Some("bands") {
            config.floor_band = None;
        }
    }
    let banded = storeys >= 2 && !config.use_horizontal_windows;
    match (kit.pattern, word) {
        (_, Some("storey_bands")) if banded => {
            config.floor_band = shown([Field::WallsAccent, Field::WallsTrim]);
        }
        (_, Some("brick_bands")) if banded => {
            config.floor_band = Some(match kit.edge {
                Some(b) if bricks(wall) => b,
                _ if bricks(wall) => SMOOTH_SANDSTONE,
                _ => BRICK,
            });
        }
        // The cladding of a front in tiles, between the windows of one column.
        (_, Some("tile_panels")) => {
            config.window_panel = shown([Field::WallsAccent, Field::WallsTrim]).or(soft(wall));
        }
        (_, Some("corner_stones")) => kit.corners = Some(Corners::Quoins),
        // Render grooved as ashlar on the ground storey.
        (Pattern::Plain, Some("stone_courses")) => {
            if let Some(groove) = soft(wall).filter(|_| storeys >= 2 && kit.ground.is_none()) {
                config.rustication = true;
                config.rustic_block = groove;
            }
        }
        (Pattern::Courses | Pattern::Stains, _) => kit.tone = soft(wall),
        (Pattern::Joints, _) => {
            kit.tone = soft(wall);
            config.floor_band = kit.tone.filter(|_| banded);
        }
        (Pattern::Sheets, _) => {
            kit.tone = look
                .reseeded(config.style_seed ^ 0x9A7C_4ED0_0000_0001)
                .block(Field::WallsWall)
                .filter(|&b| reads(wall, b));
        }
        (Pattern::HalfTimber, _) => match timbers(look, wall) {
            Some((post, beam)) => {
                kit.tone = Some(post);
                config.floor_band = Some(beam);
                kit.corners = Some(Corners::Plain);
                config.rustication = false;
            }
            None => kit.pattern = Pattern::Plain,
        },
        (Pattern::Frame, _) => {
            let masonry = bricks(wall) || stone(wall);
            // The street sees the render, the sides wait for theirs. A paint that clashes with
            // brick would stand beside it as a strip, so that house is rendered all round.
            kit.bare = Some(BRICK).filter(|&b| !masonry && goes(wall, b));
            let shows = masonry || kit.bare.is_some();
            let (frame, tone) = frame_look(config.element_id, kit.bare.unwrap_or(wall));
            kit.tone = tone.filter(|_| shows);
            if !frame || !shows {
                kit.pattern = Pattern::Plain;
            }
            config.floor_band = kit.tone.filter(|_| masonry && banded);
            kit.corners = Some(Corners::Plain);
        }
        (Pattern::Boards, _) => kit.corners = Some(Corners::Strips),
        _ => {}
    }
    // A strong band at every storey of a tall front stripes it, and on a slanted wall reads as a
    // check. Joints a soft step off the wall and timber beams stay.
    if storeys >= 4 && !config.use_horizontal_windows && kit.pattern != Pattern::HalfTimber {
        let strong = |b: Block| soft(wall) != Some(b);
        config.floor_band = config.floor_band.filter(|&b| !strong(b));
        config.use_accent_lines &= !strong(config.accent_block);
    }
    // The generator's own corner boards would also stand between two houses, so half of the
    // fronts that may have them get strips.
    let dressed = kit.pattern == Pattern::Open
        && (config.dressed && storeys >= 3 || config.category == BuildingCategory::House)
        && element_rng(config.element_id ^ 0xC024_0000_0000_0001).random_bool(0.5);
    let own = if dressed {
        Corners::Strips
    } else {
        Corners::Plain
    };
    if tower {
        // Towers keep the crown and piers of their own.
        kit.corners = Some(own);
        kit.strips = false;
    } else {
        if kit.corners.is_none() {
            kit.corners = Some(words.corners.map_or(own, |word| match word {
                "quoins" => Corners::Quoins,
                "pilasters" => Corners::Strips,
                // Those two are drawn by the outline of the house where they are real.
                "rounded" | "cut" => Corners::Plain,
                _ => Corners::Plain,
            }));
        }
        kit.course |=
            config.dressed && storeys >= 3 && words.relief.is_some_and(|relief| relief != "flat");
    }
    // One trim on a front: strips and stones are of the block of its bands.
    if let Some(band) = config.floor_band.filter(|&b| reads(wall, b)) {
        kit.edge = Some(band);
    }
    kit.rows = kit.plinth_rows > 1
        || kit.ground.is_some()
        || kit.bare.is_some()
        || (kit.tone.is_some()
            && matches!(
                kit.pattern,
                Pattern::Courses | Pattern::Sheets | Pattern::Stains
            ));
    config.walls = kit;
}

/// The columns of a run from its start, with the solid stretches between its windows.
fn stretches(run: &[&WallColumn]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut from = None;
    for (i, wc) in run.iter().enumerate() {
        if wc.slot().is_window() {
            if let Some(a) = from.take() {
                out.push((a, i - 1));
            }
        } else {
            from.get_or_insert(i);
        }
    }
    if let Some(a) = from {
        out.push((a, run.len() - 1));
    }
    out
}

/// Where the posts of a timber frame stand in a run: at its ends, on every second narrow pier,
/// and on both sides of the wide ones with more between them where a panel gets too wide.
fn timber_posts(run: &[&WallColumn]) -> Vec<usize> {
    const PANEL: usize = 3;
    let mut posts = Vec::new();
    let all = stretches(run);
    for (i, &(a, b)) in all.iter().enumerate() {
        // Counted alike from both ends; a post at every pier is more timber than wall.
        if b - a < 2 && i.min(all.len() - 1 - i) % 2 == 1 {
            continue;
        }
        // Two posts side by side would close the panel: a narrow end has its corner post alone.
        if b - a < 2 {
            posts.push(if a == 0 { a } else { b });
            continue;
        }
        posts.extend([a, b]);
        let parts = (b - a).div_ceil(PANEL + 1);
        posts.extend((1..parts).map(|k| a + (b - a) * k / parts));
    }
    posts
}

/// Columns of a concrete frame: the ends of a run and the piers six blocks and more apart.
fn frame_posts(run: &[&WallColumn]) -> Vec<usize> {
    const BAY: usize = 6;
    let last = run.len() - 1;
    let mut posts = vec![0];
    for (i, wc) in run.iter().enumerate() {
        if !wc.slot().is_window() && i - posts[posts.len() - 1] >= BAY && last - i >= BAY - 1 {
            posts.push(i);
        }
    }
    posts.push(last);
    posts
}

/// The middle of every second pier, counted alike from both ends.
fn strip_piers(run: &[&WallColumn]) -> Vec<usize> {
    let all = stretches(run);
    let n = all.len();
    (1..n.saturating_sub(1))
        .filter(|i| i.min(&(n - 1 - i)) % 2 == 0 && n > 4)
        .flat_map(|i| {
            let (a, b) = all[i];
            [(a + b) / 2, (a + b).div_ceil(2)]
        })
        .collect()
}

/// Cells where two long walls of a ring meet at a sharp angle, outward corners only.
fn sharp_corners(nodes: &[ProcessedNode]) -> Vec<(i32, i32)> {
    let outward = outward_side(nodes);
    let turn = |p: (i32, i32), c: (i32, i32), q: (i32, i32)| {
        let (ax, az) = (f64::from(c.0 - p.0), f64::from(c.1 - p.1));
        let (bx, bz) = (f64::from(q.0 - c.0), f64::from(q.1 - c.1));
        let (la, lb) = (ax.hypot(az), bx.hypot(bz));
        ((ax * bz - az * bx).abs() / (la * lb).max(1e-9), la.min(lb))
    };
    let around = |ring: &[(i32, i32)], i: usize| {
        let n = ring.len();
        (ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n])
    };
    // Nodes part way along a wall go first, so it is measured from corner to corner.
    let ring = ring_vertices(nodes);
    let bends: Vec<(i32, i32)> = (0..ring.len())
        .filter(|&i| {
            let (p, c, q) = around(&ring, i);
            turn(p, c, q).0 > 0.2
        })
        .map(|i| ring[i])
        .collect();
    (0..bends.len())
        .filter(|&i| {
            let (p, c, q) = around(&bends, i);
            let (sin, short) = turn(p, c, q);
            sin >= 0.6 && short >= 4.0 && corner_is_convex(p, c, q, outward)
        })
        .map(|i| bends[i])
        .collect()
}

/// Builds on the finished house.
pub(super) fn build(editor: &mut WorldEditor, site: &Site, _look: &Regional) {
    let config = site.config;
    let kit = config.walls;
    if kit == Kit::default() {
        return;
    }
    let columns = facade_columns(&site.element.nodes, config);
    let mut ordered: Vec<&WallColumn> = columns.iter().filter(|c| c.normal != (0, 0)).collect();
    ordered.sort_by_key(|c| (c.run, c.pos));
    let corners = sharp_corners(&site.element.nodes);
    let runs = || ordered.chunk_by(|a, b| a.run == b.run);
    // The long stones need wall between them and the window, on both sides alike.
    let tight: Vec<(i32, i32)> = runs()
        .flat_map(|run| {
            let last = run.len() - 1;
            let at = |i: usize| (run[i].x, run[i].z);
            let window = |i: usize| run.len() < 9 || run[i].slot().is_window();
            [
                window(last.min(2)).then(|| at(0)),
                window(last.saturating_sub(2)).then(|| at(last)),
            ]
        })
        .flatten()
        .collect();
    // A strip at either end would be a third of a narrow front, and its sides share the corner.
    let narrow: Vec<(i32, i32)> = runs()
        .filter(|run| run.len() < 8)
        .flat_map(|run| [run[0], run[run.len() - 1]])
        .map(|wc| (wc.x, wc.z))
        .collect();
    let edged: Vec<(i32, i32)> = corners
        .iter()
        .filter(|c| !narrow.contains(c))
        .copied()
        .collect();
    for run in runs() {
        dress_run(editor, site, run, &edged, &tight);
    }
    if kit.cornice.is_some_and(|c| c != Cornice::None) || kit.course {
        crown(editor, site, &ordered);
    }
    if kit.pipes.is_some_and(|p| p != Pipes::None) {
        for run in runs() {
            hang_pipes(editor, site, run, &corners);
        }
    }
}

/// The pipe of one front: at its end on the right hand of the house, so that two houses share
/// the one at their line, and a second near the middle of a wide front.
fn hang_pipes(editor: &mut WorldEditor, site: &Site, run: &[&WallColumn], corners: &[(i32, i32)]) {
    const WIDE: usize = 15;
    let config = site.config;
    let last = run.len() - 1;
    if run.len() < 4 || !street_segment(site.facade, run[last / 2].seg) {
        return;
    }
    let along = |wc: &WallColumn| wc.z * wc.normal.0 - wc.x * wc.normal.1;
    let (end, inward) = if along(run[last]) > along(run[0]) {
        (last, -1)
    } else {
        (0, 1)
    };
    let cell = (run[end].x, run[end].z);
    let party = site.facade.is_party(cell.0, cell.1);
    let here = match config.walls.pipes {
        Some(Pipes::Party) => party,
        Some(Pipes::Corner) => !party && corners.contains(&cell),
        _ => false,
    };
    if !here {
        return;
    }
    let near = |i: usize, by: i32| usize::try_from(i as i32 + by).ok().filter(|&i| i <= last);
    let _ = [0, inward]
        .into_iter()
        .filter_map(|by| near(end, by))
        .any(|i| hang_pipe(editor, site, run[i]));
    if run.len() >= WIDE {
        let _ = [0, 1, -1, 2, -2]
            .into_iter()
            .filter_map(|by| near(last / 2, by))
            .any(|i| hang_pipe(editor, site, run[i]));
    }
}

/// Hangs a pipe before one column from under the eave to over the ground, if nothing is in its way.
fn hang_pipe(editor: &mut WorldEditor, site: &Site, wc: &WallColumn) -> bool {
    let config = site.config;
    let abs = config.abs_terrain_offset;
    let top = config.start_y_offset + config.building_height;
    let (x, z) = (wc.x + wc.normal.0, wc.z + wc.normal.1);
    let col = wc.facade(site.facade);
    // The roof's own wall goes on over the eave on a gable, where no gutter runs.
    let gable = site.roof_type != RoofType::Flat
        && editor.get_block_absolute(wc.x, top + 2 + abs, wc.z) == Some(config.wall_block);
    let rows = config.start_y_offset + 1..config.end_row();
    // Beside a neighbour's wall its hoods and sills could stand here, or not yet.
    let shared = [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)]
        .iter()
        .any(|&(dx, dz)| site.foreign(x + dx, z + dz));
    if gable
        || shared
        || site.on_road(x, z)
        || site.passages.contains(wc.x, wc.z)
        || config.is_flat_column(wc.x, wc.z)
        || site.facade.is_bay(wc.x, wc.z)
        || site.facade.is_door(wc.x, wc.z)
        || rows.clone().any(|h| {
            glazed_at(h, config, col)
                // The cornice may close the top two rows.
                || (h < top - 1
                    && editor
                        .get_block_absolute(x, h + abs, z)
                        .is_some_and(|b| b != AIR))
        })
    {
        return false;
    }
    for h in rows {
        editor.set_block_absolute(CHAIN_Y, x, h + abs, z, Some(&[AIR]), None);
    }
    true
}

/// Posts, joints, strips and corner stones of one run of wall, flush in place of its wall block.
fn dress_run(
    editor: &mut WorldEditor,
    site: &Site,
    run: &[&WallColumn],
    corners: &[(i32, i32)],
    tight: &[(i32, i32)],
) {
    let config = site.config;
    let kit = config.walls;
    let first = config.start_y_offset + 1;
    let top = config.start_y_offset + config.building_height;
    let upper = config.ground_floor_top() + 1;
    let over_ground = if kit.ground.is_some() { upper } else { first };
    let last = run.len() - 1;
    let mut wall = vec![config.wall_block];
    wall.extend(kit.ground);
    wall.extend(kit.bare);
    let mut lay = |i: usize, block: Block, from: i32, every: i32| {
        let wc = run[i];
        if config.is_flat_column(wc.x, wc.z) || site.passages.contains(wc.x, wc.z) {
            return;
        }
        // Towards the street a front of render hides its frame.
        if kit.bare.is_some() && wc.facade(site.facade).street {
            return;
        }
        for h in (from..=top).filter(|h| (h - first) % every == 0) {
            let y = h + config.abs_terrain_offset;
            editor.set_block_absolute(block, wc.x, y, wc.z, Some(&wall), None);
        }
    };
    let party = |i: usize| site.facade.is_party(run[i].x, run[i].z);
    // The mask holds the inside of a house and not all of its wall, hence two cells.
    let joined =
        |wc: &WallColumn| (-2..=2).any(|dx| (-2..=2).any(|dz| site.foreign(wc.x + dx, wc.z + dz)));
    if let Some(tone) = kit.tone {
        let posts = match kit.pattern {
            Pattern::HalfTimber => timber_posts(run),
            Pattern::Frame => frame_posts(run),
            // Joints up the piers of raw panels; painted ones show the storeys alone.
            Pattern::Joints if raw_panel(config.wall_block) => frame_posts(run),
            _ => Vec::new(),
        };
        // A pale post at the line of two houses reads as a gap; timber ones each house has.
        let gap = |i: usize| {
            kit.pattern != Pattern::HalfTimber && (i == 0 || i == last) && joined(run[i])
        };
        for i in posts {
            if !party(i) && !gap(i) {
                lay(i, tone, over_ground, 1);
            }
        }
        // The head beam under the eave.
        if matches!(kit.pattern, Pattern::HalfTimber | Pattern::Frame) {
            let beam = config.floor_band.unwrap_or(tone);
            for i in (0..run.len()).filter(|&i| !party(i)) {
                lay(i, beam, top, 1);
            }
        }
    }
    let Some(edge) = kit.edge else { return };
    if kit.strips {
        for i in strip_piers(run) {
            lay(i, edge, upper, 1);
        }
    }
    if run.len() < 8 {
        return;
    }
    // Between the grooves of a ground storey a strip would come out in single blocks.
    let base = if config.rustication {
        upper
    } else {
        first + kit.plinth_rows
    };
    for (end, next) in [(0, 1), (last, last - 1)] {
        // At the line of two houses a dressed corner reads as a gap between them.
        let free = corners.contains(&(run[end].x, run[end].z)) && !joined(run[end]);
        match kit.corners {
            Some(Corners::Quoins) if free && !tight.contains(&(run[end].x, run[end].z)) => {
                lay(end, edge, base, 1);
                lay(next, edge, base, 2);
            }
            // Without its long stones a corner is a strip too.
            Some(Corners::Quoins | Corners::Strips) if free => lay(end, edge, base, 1),
            _ => {}
        }
    }
}

/// Bare concrete, which shows the joints of its panels both ways.
fn raw_panel(wall: Block) -> bool {
    matches!(
        wall,
        LIGHT_GRAY_CONCRETE | LIGHT_GRAY_CONCRETE_POWDER | SMOOTH_STONE | LIGHT_GRAY_TERRACOTTA
    )
}

/// The cornice of the kit and the course over the ground storey.
fn crown(editor: &mut WorldEditor, site: &Site, columns: &[&WallColumn]) {
    let config = site.config;
    let kit = config.walls;
    let abs = config.abs_terrain_offset;
    let top = config.start_y_offset + config.building_height;
    // The row over the last windows, which the cornice hangs before.
    let end = config.end_row();
    let course = config.ground_floor_top() + 1;
    let sloped = site.roof_type != RoofType::Flat;
    let trim = kit.crown.unwrap_or(config.trim_block);
    let shows = reads(config.wall_block, trim);
    let (stair, slab) = (stairs_true_colour(trim), slab_true_colour(trim));
    let ledge = make_top_slab(slab);
    let cap = rooftops::bottom_slab(slab);
    let brick = if bricks(config.wall_block) {
        config.wall_block
    } else {
        trim
    };
    let timber = kit
        .edge
        .filter(|&b| is_timber(b))
        .unwrap_or(DARK_OAK_PLANKS);
    let part_probe = site.is_part().then_some((site.footprints, site.own_cells));
    let storeys = config.storeys();
    let front = front_width(site.element, site.facade);
    let budget = relief_budget(front, storeys, config.category);
    // A ledge runs the length of its wall or not at all: in pieces it reads as loose boards.
    let whole: FnvHashSet<usize> = columns
        .chunk_by(|a, b| a.run == b.run)
        .filter(|run| {
            storeys >= 2
                && run.len() >= 5
                && !run.iter().any(|wc| {
                    !site.facade.is_party(wc.x, wc.z)
                        && site.foreign(wc.x + wc.normal.0, wc.z + wc.normal.1)
                })
        })
        .map(|run| run[0].run)
        .collect();
    let mut placed: Vec<(i32, i32, i32)> = Vec::new();
    for wc in columns {
        if front_blocked(wc, config, site.passages, site.facade, part_probe) {
            continue;
        }
        let (lx, lz) = (wc.x + wc.normal.0, wc.z + wc.normal.1);
        let flush = |editor: &mut WorldEditor, h: i32| {
            if shows {
                let wall = [config.wall_block];
                editor.set_block_absolute(trim, wc.x, h + abs, wc.z, Some(&wall), None);
            }
        };
        let has_course = kit.course && course < top - 1;
        // A ledge on a wall that steps every few blocks reads as a comb.
        if wc.stepped || !whole.contains(&wc.run) {
            if kit.cornice.is_some_and(|c| c != Cornice::None) {
                flush(editor, top);
            }
            if has_course {
                flush(editor, course);
            }
            continue;
        }
        if has_course {
            flush(editor, course);
        }
        if site.foreign(lx, lz) || site.facade.is_false_front(wc.x, wc.z) {
            continue;
        }
        // Under a pitched roof the eave is the cornice, but for the rafter ends below it.
        if sloped && !matches!(kit.cornice, None | Some(Cornice::None | Cornice::Brackets)) {
            flush(editor, top);
            continue;
        }
        let class = site.facade.segments.get(wc.seg).and_then(|s| s.as_ref());
        // Half the points of a small front are none.
        if budget < 2 && class.is_some_and(|s| s.class == FacadeClass::Rear) {
            continue;
        }
        let facing = facing_for_normal(wc.normal.0, wc.normal.1);
        let second = wc.pos.min(wc.upper.len - 1 - wc.pos) % 2 == 0;
        // Round the corner to a neighbour's wall, whose outline is no footprint, the cap would lie
        // loose on that roof.
        let (ax, az) = (wc.normal.1.abs(), wc.normal.0.abs());
        let hangs =
            !config.flush || !(site.foreign(lx + ax, lz + az) || site.foreign(lx - ax, lz - az));
        let mut place = |editor: &mut WorldEditor, block: BlockWithProperties, h: i32| {
            placed.push((lx, h + abs, lz));
            editor.set_block_with_properties_absolute(block, lx, h + abs, lz, Some(&[AIR]), None);
        };
        match kit.cornice {
            Some(Cornice::Slab) => place(editor, ledge.clone(), end),
            Some(Cornice::Stepped | Cornice::Heavy) => {
                place(editor, upside_down_stair(stair, facing), end);
                if hangs {
                    place(editor, cap.clone(), end + 1);
                }
                if kit.cornice == Some(Cornice::Heavy) {
                    flush(editor, end - 1);
                    if second {
                        place(editor, ledge.clone(), end - 1);
                    }
                }
            }
            Some(Cornice::Teeth) => {
                if second {
                    place(
                        editor,
                        upside_down_stair(stairs_true_colour(brick), facing),
                        end - 1,
                    );
                }
                let ledge = make_top_slab(slab_true_colour(brick));
                place(editor, ledge, end);
            }
            Some(Cornice::Brackets) => {
                let at = if sloped { top } else { end - 1 };
                if second && !(config.flush && glazed_at(at, config, wc.facade(site.facade))) {
                    place(
                        editor,
                        upside_down_stair(stairs_true_colour(timber), facing),
                        at,
                    );
                }
                if !sloped {
                    place(editor, make_top_slab(slab_true_colour(timber)), end);
                }
            }
            Some(Cornice::None) | None => {}
        }
    }
    settle_stair_corners(editor, &placed);
}

#[cfg(test)]
mod tests {
    use super::super::super::style_tests::test_config;
    use super::*;
    use crate::coordinate_system::cartesian::XZBBox;
    use crate::element_processing::building_test_support::test_editor;

    #[test]
    fn a_church_takes_the_main_plaster_of_the_houses() {
        let mud = [
            (PACKED_MUD, 34),
            (STRIPPED_POPLAR_LOG, 28),
            (MUD_BRICKS, 10),
            (SMOOTH_STONE, 8),
        ];
        assert_eq!(
            main_plaster(&mud),
            [(PACKED_MUD, 34), (STRIPPED_POPLAR_LOG, 28)]
        );
        assert!(main_plaster(&[(BRICK, 60), (WHITE_CONCRETE, 40)]).is_empty());
        assert!(main_plaster(&[]).is_empty());
        assert_eq!(of_worship(None, BuildingCategory::Religious), None);
        // The tests' own table has no mud: a great church keeps its stone there.
        let style = crate::regional_style::style_at(44.43, 26.10).unwrap();
        let look = Regional::new(style, Place::OldTown, Age::Pre1900, Use::Civic, 3);
        let wall = |great| of_worship(Some(of_its_size(look, great)), BuildingCategory::Religious);
        assert!(wall(false).is_some() && wall(true).is_none());
        // Djenne, and a village in Castile with its adobe barns.
        let djenne = [
            (PACKED_MUD, 34),
            (STRIPPED_POPLAR_LOG, 28),
            (WHITE_TERRACOTTA, 28),
            (MUD_BRICKS, 10),
        ];
        let castile = [(SMOOTH_SANDSTONE, 46), (BRICK, 39), (MUD_BRICKS, 15)];
        assert!(of_mud(&djenne) && !of_mud(&castile));
    }

    #[test]
    fn a_high_shop_is_not_of_planks() {
        let places = [(44.43, 26.10), (46.22, 24.79), (35.0, 135.77)];
        for style in places.map(|(lat, lon)| crate::regional_style::style_at(lat, lon)) {
            let Some(style) = style else { continue };
            let look = Regional::new(style, Place::OldTown, Age::Pre1900, Use::Shop, 3);
            let pool = look.pool(Field::WallsWall).unwrap();
            let planks = pool.iter().any(|&(b, _)| is_timber(b));
            assert_eq!(of_its_height(look, 3).usage, Use::Shop);
            assert_eq!(of_its_height(look, 8).usage == Use::Office, planks);
        }
    }

    #[test]
    fn a_plinth_of_the_walls_own_block_is_no_other_stone() {
        let style = crate::regional_style::style_at(44.43, 26.10).unwrap();
        for seed in 0..40 {
            let look = Regional::new(style, Place::Suburb, Age::To1990, Use::House, seed);
            let drawn = look.block(Field::WallsPlinth).unwrap();
            assert_eq!(plinth(Some(look), drawn), Some(drawn));
        }
        assert_eq!(plinth(None, PACKED_MUD), None);
    }

    /// A house of `w` by `d` at (10, 10), its walls and then its kit built.
    fn house(
        size: (i32, i32),
        wall: Block,
        words: Words,
        check: impl Fn(&WorldEditor, &BuildingConfig, &[WallColumn]),
    ) {
        house_site(size, wall, words, |editor, site, columns| {
            check(editor, site.config, columns);
        });
    }

    fn house_site(
        size: (i32, i32),
        wall: Block,
        words: Words,
        check: impl Fn(&mut WorldEditor, &Site, &[WallColumn]),
    ) {
        house_beside(&[], size, wall, words, check);
    }

    /// The same with cells of other houses round it.
    fn house_beside(
        others: &[(i32, i32)],
        (w, d): (i32, i32),
        wall: Block,
        words: Words,
        check: impl Fn(&mut WorldEditor, &Site, &[WallColumn]),
    ) {
        let node = |i: usize, (x, z): (i32, i32)| ProcessedNode {
            id: i as u64,
            tags: Default::default(),
            x,
            z,
        };
        let ring = [
            (10, 10),
            (10 + w, 10),
            (10 + w, 10 + d),
            (10, 10 + d),
            (10, 10),
        ];
        let way = ProcessedWay {
            id: 7,
            nodes: ring.iter().enumerate().map(|(i, &p)| node(i, p)).collect(),
            tags: [("building".to_string(), "house".to_string())].into(),
        };
        let look = Regional::new(u16::MAX, Place::Suburb, Age::Pre1900, Use::House, 7);
        let mut config = test_config(15, false, false);
        config.wall_block = wall;
        config.trim_block = if wall == WHITE_CONCRETE {
            SMOOTH_STONE
        } else {
            WHITE_CONCRETE
        };
        if words.pattern == Some("confined_frame") {
            config.element_id = framed();
        }
        settle(&mut config, &way, w + 1, &look, words);
        let bbox = XZBBox::rect_from_min_max(0, 0, 63, 63).unwrap();
        let mut editor = test_editor(&bbox);
        let facade = FacadePlan::empty();
        let columns = facade_columns(&way.nodes, &config);
        for wc in columns.iter() {
            for h in 1..=config.building_height {
                let plain =
                    determine_wall_block_at_position_pristine(h, &config, wc.facade(&facade));
                let block = block_at(plain, h, &config, wc.facade(&facade));
                editor.set_block_absolute(
                    block,
                    wc.x,
                    h + config.abs_terrain_offset,
                    wc.z,
                    None,
                    None,
                );
            }
        }
        let cells = CoordinateBitmap::new(&bbox);
        let mut footprints = CoordinateBitmap::new(&bbox);
        for &(x, z) in others {
            footprints.set(x, z);
        }
        let site = Site {
            element: &way,
            outline: &way,
            config: &config,
            facade: &facade,
            passages: &cells,
            road_mask: &cells,
            footprints: &footprints,
            own_cells: &Default::default(),
            floor: &[],
            entrances: &[],
            roof_type: RoofType::Flat,
            scale: 1.0,
        };
        build(&mut editor, &site, &look);
        check(&mut editor, &site, &columns);
    }

    /// A house that shows the posts of its frame.
    fn framed() -> u64 {
        (0..).find(|&id| frame_look(id, BRICK).0).unwrap()
    }

    fn pattern(name: &'static str) -> Words {
        Words {
            pattern: Some(name),
            ..Words::default()
        }
    }

    fn at(editor: &WorldEditor, config: &BuildingConfig, wc: &WallColumn, h: i32) -> Block {
        let y = h + config.abs_terrain_offset;
        editor.get_block_absolute(wc.x, y, wc.z).unwrap_or(AIR)
    }

    /// Blocks of the wall face, glass aside.
    fn face(editor: &WorldEditor, config: &BuildingConfig, columns: &[WallColumn]) -> Vec<Block> {
        let mut out: Vec<Block> = columns
            .iter()
            .flat_map(|wc| (1..=config.building_height).map(move |h| (wc, h)))
            .filter(|(wc, h)| !glazed_at(*h, config, wc.facade(&FacadePlan::empty())))
            .map(|(wc, h)| at(editor, config, wc, h))
            .collect();
        out.sort_by_key(|b| b.id());
        out.dedup();
        out
    }

    #[test]
    fn every_pattern_shows_and_leaves_the_windows_alone() {
        for (name, wall, sign) in [
            ("brick_bands", BRICK, WHITE_CONCRETE),
            (
                "confined_frame",
                BRICK,
                frame_look(framed(), BRICK).1.unwrap(),
            ),
            ("corner_stones", BRICK, WHITE_CONCRETE),
            ("half_timber", WHITE_CONCRETE, DARK_OAK_LOG),
            ("panel_joints", LIGHT_GRAY_CONCRETE, SMOOTH_STONE),
            ("patched", MUSHROOM_STEM, WHITE_TERRACOTTA),
            ("stone_courses", SANDSTONE, MUSHROOM_STEM),
            ("storey_bands", BRICK, WHITE_CONCRETE),
            ("timber_boards", SPRUCE_PLANKS, WHITE_CONCRETE),
        ] {
            house((20, 12), wall, pattern(name), |editor, config, columns| {
                let blocks = face(editor, config, columns);
                assert!(blocks.contains(&sign), "{name}: {blocks:?}");
                assert!(blocks.contains(&wall), "{name}: {blocks:?}");
                let mut glass = 0;
                for wc in columns {
                    let col = wc.facade(&FacadePlan::empty());
                    for h in 1..=config.building_height {
                        if glazed_at(h, config, col) {
                            glass += 1;
                            assert_eq!(at(editor, config, wc, h), config.window_block, "{name}");
                        }
                    }
                }
                assert!(glass > 40, "{name}: {glass}");
            });
        }
        house(
            (20, 12),
            BRICK,
            pattern("plain"),
            |editor, config, columns| {
                let blocks = face(editor, config, columns);
                assert!(
                    FRAME_TONES.iter().all(|b| !blocks.contains(b)),
                    "{blocks:?}"
                );
            },
        );
    }

    fn settled(id: u64, wall: Block, words: Words) -> BuildingConfig {
        let mut config = test_config(11, false, false);
        config.element_id = id;
        config.wall_block = wall;
        let way = ProcessedWay {
            id,
            nodes: Vec::new(),
            tags: Default::default(),
        };
        let look = Regional::new(u16::MAX, Place::Suburb, Age::Pre1900, Use::House, id);
        settle(&mut config, &way, 20, &look, words);
        config
    }

    #[test]
    fn a_tall_front_has_no_strong_band_at_every_storey() {
        let banded = |storeys: i32, band: Block| {
            let mut config = test_config(2 + storeys * 4, false, false);
            config.wall_block = MUSHROOM_STEM;
            config.floor_band = Some(band);
            let way = ProcessedWay {
                id: 1,
                nodes: Vec::new(),
                tags: Default::default(),
            };
            let look = Regional::new(u16::MAX, Place::Suburb, Age::Pre1900, Use::House, 1);
            settle(&mut config, &way, 20, &look, Words::default());
            config.floor_band
        };
        assert_eq!(banded(6, BROWN_TERRACOTTA), None);
        assert_eq!(banded(2, BROWN_TERRACOTTA), Some(BROWN_TERRACOTTA));
        assert_eq!(banded(6, WHITE_TERRACOTTA), Some(WHITE_TERRACOTTA));
    }

    #[test]
    fn concrete_frames_differ_along_a_street() {
        let kits: Vec<Kit> = (0..90)
            .map(|id| settled(id, BRICK, pattern("confined_frame")).walls)
            .collect();
        let count = |f: &dyn Fn(&Kit) -> bool| kits.iter().filter(|k| f(k)).count();
        assert!(count(&|k| k.pattern == Pattern::Frame && k.tone.is_some()) > 15);
        assert!(count(&|k| k.pattern == Pattern::Plain && k.tone.is_some()) > 15);
        assert!(count(&|k| k.tone.is_none()) > 15);
        for tone in FRAME_TONES {
            assert!(count(&|k| k.tone == Some(tone)) > 3, "{tone:?}");
        }
        // Render in front of brick, but no mint beside it.
        let bare = |wall| settled(1, wall, pattern("confined_frame")).walls.bare;
        assert_eq!(bare(WHITE_CONCRETE), Some(BRICK));
        assert_eq!(bare(WAXED_OXIDIZED_COPPER), None);
    }

    #[test]
    fn a_glass_wall_gets_no_masonry() {
        let words = Words {
            corners: Some("quoins"),
            cornice: Some("heavy"),
            ..pattern("storey_bands")
        };
        for glass in [GRAY_STAINED_GLASS, CYAN_STAINED_GLASS, GLASS] {
            assert_eq!(settled(1, glass, words).walls, Kit::default());
        }
    }

    #[test]
    fn stains_start_in_the_lowest_row() {
        let mut config = settled(1, MUSHROOM_STEM, pattern("patched"));
        for plinth_rows in [0, 1, 2] {
            config.walls.plinth_rows = plinth_rows;
            config.base_course_block = (plinth_rows > 0).then_some(config.plinth);
            let low = config.start_y_offset + plinth_rows + 1;
            let mut wet = 0;
            for u in 0..300 {
                let col = ColumnFacade {
                    wall_u: u,
                    ..ColumnFacade::default()
                };
                let stained = |h| wall_cell(h, &config, col) == WHITE_TERRACOTTA;
                assert!(!stained(low + 1) || stained(low), "{plinth_rows} rows, {u}");
                wet += i32::from(stained(low));
            }
            assert!(wet > 30, "{plinth_rows} rows: {wet}");
        }
    }

    #[test]
    fn colours_go_together() {
        for (wall, trim) in [
            (BRICK, WHITE_CONCRETE),
            (BRICK, SMOOTH_SANDSTONE),
            (WHITE_CONCRETE, BLUE_CONCRETE),
            (SANDSTONE, BRICK),
            (STONE_BRICKS, SPRUCE_PLANKS),
            (YELLOW_TERRACOTTA, WHITE_CONCRETE),
        ] {
            assert!(goes(wall, trim), "{wall:?} with {trim:?}");
        }
        for (wall, trim) in [
            (BRICK, WAXED_OXIDIZED_COPPER),
            (TERRACOTTA, WAXED_OXIDIZED_COPPER),
            (LIGHT_GRAY_CONCRETE, RED_TERRACOTTA),
            (TUFF, RED_CONCRETE),
            (SANDSTONE, BLUE_CONCRETE),
            (RED_TERRACOTTA, YELLOW_CONCRETE),
        ] {
            assert!(!goes(wall, trim), "{wall:?} with {trim:?}");
        }
    }

    #[test]
    fn corner_stones_agree_on_both_sides() {
        let words = Words {
            corners: Some("quoins"),
            ..Words::default()
        };
        let long = std::cell::Cell::new(0);
        for w in 12..24 {
            house((w, w), BRICK, words, |editor, config, _| {
                let edge = config.walls.edge.unwrap();
                for h in 2..=config.building_height {
                    let y = h + config.abs_terrain_offset;
                    let get = |x, z| editor.get_block_absolute(x, y, z) == Some(edge);
                    for (cx, cz, dx, dz) in [
                        (10, 10, 1, 1),
                        (10 + w, 10, -1, 1),
                        (10 + w, 10 + w, -1, -1),
                        (10, 10 + w, 1, -1),
                    ] {
                        assert!(get(cx, cz), "width {w}, row {h}");
                        assert_eq!(get(cx + dx, cz), get(cx, cz + dz), "width {w}, row {h}");
                        long.set(long.get() + i32::from(get(cx + dx, cz)));
                    }
                }
            });
        }
        assert!(long.get() > 0);
    }

    #[test]
    fn a_cornice_stands_in_front_of_the_top_row_only() {
        for (word, rows) in [("none", 0), ("slab", 1), ("stepped", 2), ("brick_teeth", 2)] {
            let words = Words {
                cornice: Some(word),
                ..Words::default()
            };
            house((20, 12), BRICK, words, |editor, config, _| {
                let out: Vec<i32> = (1..=config.building_height + 3)
                    .filter(|h| {
                        (11..30).any(|x| {
                            editor
                                .get_block_absolute(x, h + config.abs_terrain_offset, 9)
                                .is_some_and(|b| b != AIR)
                        })
                    })
                    .collect();
                assert_eq!(out.len(), rows, "{word}: {out:?}");
                assert!(out.iter().all(|&h| h >= config.building_height - 1));
            });
        }
    }

    #[test]
    fn no_strip_between_two_houses() {
        let words = Words {
            corners: Some("pilasters"),
            ..pattern("plain")
        };
        let next_door: Vec<(i32, i32)> = (10..=22).map(|z| (32, z)).collect();
        house_beside(&next_door, (20, 12), BRICK, words, |editor, site, _| {
            let y = 6 + site.config.abs_terrain_offset;
            let strip = |x, z| editor.get_block_absolute(x, y, z) == Some(WHITE_CONCRETE);
            assert!(strip(10, 10) && strip(10, 22));
            assert!(!strip(30, 10) && !strip(30, 22));
        });
    }

    #[test]
    fn a_ledge_runs_the_whole_wall_or_not_at_all() {
        house_site(
            (20, 12),
            BRICK,
            Words::default(),
            |editor, site, columns| {
                let mut config = test_config(15, false, false);
                config.wall_block = BRICK;
                config.trim_block = WHITE_CONCRETE;
                config.walls.cornice = Some(Cornice::Slab);
                // A neighbour before one cell of the north wall.
                let mut footprints =
                    CoordinateBitmap::new(&XZBBox::rect_from_min_max(0, 0, 63, 63).unwrap());
                footprints.set(14, 9);
                let site = Site {
                    config: &config,
                    footprints: &footprints,
                    ..*site
                };
                let ordered: Vec<&WallColumn> =
                    columns.iter().filter(|wc| wc.normal != (0, 0)).collect();
                crown(editor, &site, &ordered);
                let y = config.building_height + config.abs_terrain_offset;
                let ledge = |x, z| editor.get_block_absolute(x, y, z).is_some_and(|b| b != AIR);
                assert!((9..=31).all(|x| !ledge(x, 9)));
                assert!((12..=28).all(|x| ledge(x, 23)));
            },
        );
    }

    #[test]
    fn a_timber_front_is_the_same_from_both_ends() {
        for w in 6..30 {
            house(
                (w, 12),
                WHITE_CONCRETE,
                pattern("half_timber"),
                |editor, config, columns| {
                    let post = |x: i32| {
                        let wc = columns.iter().find(|wc| (wc.x, wc.z) == (x, 10)).unwrap();
                        (1..=config.building_height)
                            .all(|h| at(editor, config, wc, h) != WHITE_CONCRETE)
                    };
                    let mut posts: Vec<bool> = (10..=10 + w).map(post).collect();
                    // One post has no middle on a pier of two.
                    if w % 2 == 1 {
                        posts[w as usize / 2] |= posts[w as usize / 2 + 1];
                        posts[w as usize / 2 + 1] = posts[w as usize / 2];
                    }
                    let turned: Vec<bool> = posts.iter().rev().copied().collect();
                    assert!(posts[0]);
                    assert_eq!(posts, turned, "{w} wide");
                },
            );
        }
    }

    #[test]
    fn trim_leaves_the_wall_its_colour() {
        // Timber and concrete frames are the wall as much as its trim.
        for (name, most) in [
            ("half_timber", 48),
            ("confined_frame", 48),
            ("storey_bands", 34),
            ("corner_stones", 34),
            ("timber_boards", 34),
        ] {
            for w in [6, 9, 12, 20, 30] {
                house((w, 12), BRICK, pattern(name), |editor, config, columns| {
                    let front = || columns.iter().filter(|wc| wc.normal == (0, -1));
                    let rows = 1..=config.building_height;
                    let blocks = front().flat_map(|wc| rows.clone().map(move |h| (wc, h)));
                    let trim = blocks
                        .map(|(wc, h)| at(editor, config, wc, h))
                        .filter(|&b| b != BRICK && b != config.window_block)
                        .count();
                    let share = 100 * trim / (front().count() * rows.clone().count());
                    println!("{name} {w}: {share}%");
                    assert!(share <= most, "{name}, {w} wide: {share}%");
                });
            }
        }
    }

    #[test]
    fn a_front_has_one_trim() {
        let words = Words {
            corners: Some("quoins"),
            ..pattern("brick_bands")
        };
        house((20, 12), SANDSTONE, words, |_, config, _| {
            assert_eq!(config.floor_band, Some(BRICK));
            assert_eq!(config.walls.edge, Some(BRICK));
        });
    }

    #[test]
    fn mapped_walls_keep_their_material() {
        let mut config = test_config(11, false, false);
        config.wall_block = WHITE_CONCRETE;
        let way = ProcessedWay {
            id: 7,
            nodes: Vec::new(),
            tags: [("building:material".to_string(), "plaster".to_string())].into(),
        };
        let look = Regional::new(u16::MAX, Place::Suburb, Age::Pre1900, Use::House, 7);
        settle(&mut config, &way, 20, &look, pattern("half_timber"));
        assert_eq!(config.walls.pattern, Pattern::Open);
        assert_eq!(config.floor_band, None);
    }

    #[test]
    fn a_window_pays_for_the_balcony_beside_it_and_not_for_a_far_one() {
        house_site(
            (40, 12),
            BRICK,
            pattern("plain"),
            |editor, site, columns| {
                let free = Purse::of(editor, site, &FnvHashMap::default()).unwrap();
                let run = columns.iter().find(|c| c.upper.len > 30).unwrap().run;
                let at = |pos: i32| {
                    let c = columns
                        .iter()
                        .find(|c| (c.run, c.pos) == (run, pos))
                        .unwrap();
                    (c.x + c.normal.0, c.z + c.normal.1)
                };
                let hung = [(at(4), 1), (at(5), 2)].into_iter().collect();
                let paid = Purse::of(editor, site, &hung).unwrap();
                assert_eq!(paid.at(run, 4), free.at(run, 4) - 3);
                assert_eq!(paid.at(run, 13), free.at(run, 13) - 2);
                assert_eq!(paid.at(run, 14), free.at(run, 14));
            },
        );
    }

    #[test]
    fn nothing_pale_stands_at_the_line_of_two_houses() {
        let corner = |others: &[(i32, i32)], wall: Block, name: &'static str| {
            let seen = std::cell::Cell::new(AIR);
            house_beside(others, (20, 12), wall, pattern(name), |editor, site, _| {
                let y = 8 + site.config.abs_terrain_offset;
                seen.set(editor.get_block_absolute(10, y, 10).unwrap());
            });
            seen.get()
        };
        for (wall, name, tone) in [
            (LIGHT_GRAY_CONCRETE, "panel_joints", SMOOTH_STONE),
            (BRICK, "corner_stones", WHITE_CONCRETE),
        ] {
            assert_eq!(corner(&[], wall, name), tone, "{name}");
            assert_eq!(corner(&[(8, 10)], wall, name), wall, "{name}");
        }
    }

    #[test]
    fn a_front_pays_for_what_stands_out() {
        let budget = |front, storeys| relief_budget(front, storeys, BuildingCategory::House);
        assert_eq!(budget(4, 6), 1);
        assert_eq!(budget(20, 1), 1);
        assert_eq!(budget(6, 5), 2);
        assert_eq!(budget(20, 3), 3);
        assert_eq!(budget(20, 5), 4);
        assert_eq!(relief_budget(40, 5, BuildingCategory::Farm), 1);

        let way = ProcessedWay {
            id: 7,
            nodes: Vec::new(),
            tags: Default::default(),
        };
        let look = Regional::new(u16::MAX, Place::OldTown, Age::Pre1900, Use::Flats, 7);
        for front in [4, 6, 12, 24] {
            for height in [4, 8, 12, 16, 20, 24] {
                for cornice in ["heavy", "stepped", "brick_teeth", "timber_brackets", "slab"] {
                    let words = Words {
                        cornice: Some(cornice),
                        relief: Some("pilasters"),
                        ..Words::default()
                    };
                    let mut config = test_config(height, false, false);
                    config.dressed = true;
                    settle(&mut config, &way, front, &look, words);
                    let kit = config.walls;
                    let storeys = (height - config.grammar_anchor()) / config.floor_cycle;
                    let left = relief_budget(front, storeys, config.category) - kit.cornice_cost();
                    assert!(left >= 0, "{front} by {height}: {kit:?}");
                    if storeys < 3 {
                        assert_ne!(kit.cornice, Some(Cornice::Teeth));
                        assert_ne!(kit.cornice, Some(Cornice::Heavy));
                    }
                }
            }
        }
    }

    #[test]
    fn a_pipe_hangs_clear_of_the_windows_from_eave_to_ground() {
        let shares = pipe_shares("de").unwrap();
        assert!(shares.0 > 50 && pipe_shares("us").unwrap().0 == 0);
        assert_eq!(pipe_shares(""), None);

        house_site(
            (20, 12),
            BRICK,
            Words::default(),
            |editor, site, columns| {
                let config = site.config;
                let (mut hung, mut refused) = (0, 0);
                for wc in columns.iter().filter(|wc| wc.normal != (0, 0)) {
                    let col = wc.facade(site.facade);
                    let glass = (1..config.building_height).any(|h| glazed_at(h, config, col));
                    let (x, z) = (wc.x + wc.normal.0, wc.z + wc.normal.1);
                    let fresh = editor
                        .get_block_absolute(x, 5 + config.abs_terrain_offset, z)
                        .is_none();
                    let done = hang_pipe(editor, site, wc);
                    assert!(!(done && glass));
                    assert!(done || glass || !fresh);
                    if !done {
                        refused += 1;
                        continue;
                    }
                    hung += 1;
                    for h in 1..config.building_height {
                        let y = h + config.abs_terrain_offset;
                        assert_eq!(editor.get_block_absolute(x, y, z), Some(CHAIN_Y), "row {h}");
                    }
                }
                assert!(hung > 4 && refused > 10, "{hung} hung, {refused} refused");
            },
        );
    }

    #[test]
    fn trim_has_to_show() {
        assert!(!reads(MUSHROOM_STEM, POLISHED_DIORITE));
        assert!(!reads(SANDSTONE, SMOOTH_SANDSTONE));
        assert!(reads(BRICK, WHITE_CONCRETE));
        assert!(reads(YELLOW_TERRACOTTA, WHITE_CONCRETE));
    }
}
