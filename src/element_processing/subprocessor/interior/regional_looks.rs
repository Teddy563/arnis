//! What a home is built and furnished in under `--regional-style on`: walls, floors, wood, doors
//! and lamps, seat, carpet, bed and worktop colours and a few pieces of its own. One home keeps
//! one look, its neighbours have others.

use super::canvas::{facing, hanging_lantern, Canvas, Wood};
use super::*;
use crate::block_definitions::BlockWithProperties;
use crate::element_processing::buildings::cached_prop_block;
use crate::regional_style::{Age, Place, Regional};
use std::collections::HashMap;

pub(super) struct Look {
    #[cfg(test)]
    pub name: &'static str,
    pub sofas: &'static [Block],
    pub rugs: &'static [Block],
    pub beds: &'static [Block],
    pub counters: &'static [Block],
    /// Set along the walls of the living room.
    pub pieces: &'static [Block],
    pub shell: Shell,
}

/// The room itself.
#[derive(Clone, Copy)]
pub(super) struct Shell {
    /// Inner walls, and their lowest row where that differs.
    pub wall: Block,
    pub base: Option<Block>,
    /// Living rooms and bedrooms, in a checkerboard where the two differ.
    pub floor: (Block, Block),
    /// Kitchen and bath.
    pub tiles: (Block, Block),
    pub wood: Wood,
    /// Lower and upper half.
    pub door: (Block, Block),
    pub lamp: Lamp,
    /// Carpet from wall to wall in the bedrooms, else only a rug in the middle.
    pub carpeted: bool,
}

#[derive(Clone, Copy)]
pub(super) enum Lamp {
    Lantern,
    Chandelier,
    /// A plain rod under the ceiling.
    Rod,
    /// A glowing block, like a lamp of paper.
    Paper(Block),
}

impl Lamp {
    /// Hangs over (`x`, `z`), the lights round a chandelier as far as they have room.
    pub fn hang(self, c: &mut Canvas, x: i32, z: i32) -> bool {
        let rod = |towards| cached_prop_block(END_ROD, &[("facing", towards)]);
        match self {
            Lamp::Lantern => c.hang(x, z, hanging_lantern()),
            Lamp::Rod => c.hang(x, z, rod("down")),
            Lamp::Paper(b) => c.hang(x, z, BlockWithProperties::simple(b)),
            Lamp::Chandelier => {
                let hung = c.hang(x, z, hanging_lantern());
                if hung {
                    for d in DIRS {
                        c.hang(x + d.0, z + d.1, rod(facing(d)));
                    }
                }
                hung
            }
        }
    }
}

const fn wood(planks: Block, stairs: Block, slab: Block, fence: Block) -> Wood {
    Wood {
        planks,
        stairs,
        slab,
        fence,
    }
}
const OAK: Wood = wood(OAK_PLANKS, OAK_STAIRS, OAK_SLAB, OAK_FENCE);
const SPRUCE: Wood = wood(SPRUCE_PLANKS, SPRUCE_STAIRS, SPRUCE_SLAB, SPRUCE_FENCE);
const DARK_OAK: Wood = wood(
    DARK_OAK_PLANKS,
    DARK_OAK_STAIRS,
    DARK_OAK_SLAB,
    DARK_OAK_FENCE,
);
const BIRCH: Wood = wood(BIRCH_PLANKS, BIRCH_STAIRS, BIRCH_SLAB, BIRCH_FENCE);
const PALE_OAK: Wood = wood(
    PALE_OAK_PLANKS,
    PALE_OAK_STAIRS,
    PALE_OAK_SLAB,
    PALE_OAK_FENCE,
);
const JUNGLE: Wood = wood(JUNGLE_PLANKS, JUNGLE_STAIRS, JUNGLE_SLAB, JUNGLE_FENCE);
const RED_WOOD: Wood = wood(
    MANGROVE_PLANKS,
    MANGROVE_STAIRS,
    MANGROVE_SLAB,
    DARK_OAK_FENCE,
);

const OAK_DOORS: (Block, Block) = (OAK_DOOR, OAK_DOOR_UPPER);
const SPRUCE_DOORS: (Block, Block) = (SPRUCE_DOOR_LOWER, SPRUCE_DOOR_UPPER);
const DARK_DOORS: (Block, Block) = (DARK_OAK_DOOR_LOWER, DARK_OAK_DOOR_UPPER);
const BIRCH_DOORS: (Block, Block) = (BIRCH_DOOR, BIRCH_DOOR);
const PALE_DOORS: (Block, Block) = (PALE_OAK_DOOR, PALE_OAK_DOOR);

macro_rules! look {
    ($id:ident, $name:literal, $sofas:expr, $rugs:expr, $beds:expr, $counters:expr, $pieces:expr, $shell:expr) => {
        static $id: Look = Look {
            #[cfg(test)]
            name: $name,
            sofas: &$sofas,
            rugs: &$rugs,
            beds: &$beds,
            counters: &$counters,
            pieces: &$pieces,
            shell: $shell,
        };
    };
}

look!(
    FARM,
    "farmhouse",
    [SPRUCE_STAIRS, OAK_STAIRS],
    [RED_CARPET, GREEN_CARPET],
    [RED_BED_NORTH_HEAD, WHITE_BED],
    [OAK_PLANKS, SPRUCE_PLANKS],
    [BARREL, LOOM, COMPOSTER, DECORATED_POT],
    Shell {
        wall: MUSHROOM_STEM,
        base: Some(SPRUCE_PLANKS),
        floor: (SPRUCE_PLANKS, SPRUCE_PLANKS),
        tiles: (STONE_BRICKS, STONE_BRICKS),
        wood: SPRUCE,
        door: SPRUCE_DOORS,
        lamp: Lamp::Lantern,
        carpeted: false
    }
);
look!(
    TOWN,
    "town flat before 1945",
    [DARK_OAK_STAIRS, RED_NETHER_BRICK_STAIRS],
    [RED_CARPET, GREEN_CARPET],
    [BROWN_BED, GREEN_BED],
    [SMOOTH_STONE, DARK_OAK_PLANKS],
    [BOOKSHELF, NOTE_BLOCK, BOOKSHELF, POTTED_ALLIUM],
    Shell {
        wall: WHITE_CONCRETE,
        base: Some(DARK_OAK_PLANKS),
        floor: (OAK_PLANKS, SPRUCE_PLANKS),
        tiles: (WHITE_CONCRETE, BLACK_CONCRETE),
        wood: DARK_OAK,
        door: PALE_DOORS,
        lamp: Lamp::Chandelier,
        carpeted: false
    }
);
look!(
    PANEL,
    "flat of the 1970s",
    [
        ORANGE_CONCRETE_STAIRS,
        BROWN_CONCRETE_STAIRS,
        GREEN_CONCRETE_STAIRS
    ],
    [RED_CARPET, CYAN_CARPET, GREEN_CARPET],
    [ORANGE_BED, BROWN_BED],
    [BIRCH_PLANKS, WHITE_CONCRETE],
    [BOOKSHELF, NOTE_BLOCK, POTTED_RED_TULIP, BARREL],
    Shell {
        wall: STRIPPED_BIRCH_LOG,
        base: None,
        floor: (BIRCH_PLANKS, BIRCH_PLANKS),
        tiles: (LIGHT_BLUE_TERRACOTTA, WHITE_CONCRETE),
        wood: BIRCH,
        door: BIRCH_DOORS,
        lamp: Lamp::Paper(GLOWSTONE),
        carpeted: true
    }
);
look!(
    MODERN,
    "modern flat",
    [
        LIGHT_GRAY_CONCRETE_STAIRS,
        GRAY_CONCRETE_STAIRS,
        WHITE_CONCRETE_STAIRS
    ],
    [LIGHT_GRAY_CARPET, WHITE_CARPET],
    [WHITE_BED, LIGHT_GRAY_BED, GRAY_BED],
    [QUARTZ_BLOCK, WHITE_CONCRETE, POLISHED_ANDESITE],
    [AZALEA, BOOKSHELF, FLOWERING_AZALEA],
    Shell {
        wall: WHITE_CONCRETE,
        base: None,
        floor: (PALE_OAK_PLANKS, PALE_OAK_PLANKS),
        tiles: (POLISHED_ANDESITE, POLISHED_ANDESITE),
        wood: PALE_OAK,
        door: PALE_DOORS,
        lamp: Lamp::Rod,
        carpeted: false
    }
);
look!(
    SOUTH,
    "Mediterranean",
    [SMOOTH_SANDSTONE_STAIRS, QUARTZ_STAIRS],
    [LIGHT_BLUE_CARPET, WHITE_CARPET],
    [BLUE_BED, WHITE_BED],
    [QUARTZ_BLOCK, SMOOTH_SANDSTONE],
    [DECORATED_POT, FLOWERING_AZALEA, BARREL, POTTED_RED_TULIP],
    Shell {
        wall: WHITE_CONCRETE,
        base: Some(LIGHT_BLUE_TERRACOTTA),
        floor: (TERRACOTTA, TERRACOTTA),
        tiles: (TERRACOTTA, WHITE_TERRACOTTA),
        wood: OAK,
        door: OAK_DOORS,
        lamp: Lamp::Lantern,
        carpeted: false
    }
);
look!(
    MAGHREB,
    "North African",
    [CYAN_CONCRETE_STAIRS, RED_CONCRETE_STAIRS],
    [RED_CARPET, CYAN_CARPET],
    [CYAN_BED, RED_BED_NORTH_HEAD],
    [SMOOTH_SANDSTONE, TERRACOTTA],
    [
        DECORATED_POT,
        BROWN_GLAZED_TERRACOTTA,
        DECORATED_POT,
        POTTED_DEAD_BUSH
    ],
    Shell {
        wall: SMOOTH_SANDSTONE,
        base: Some(CYAN_CONCRETE),
        floor: (TERRACOTTA, WHITE_TERRACOTTA),
        tiles: (CYAN_CONCRETE, WHITE_CONCRETE),
        wood: DARK_OAK,
        door: DARK_DOORS,
        lamp: Lamp::Lantern,
        carpeted: false
    }
);
look!(
    GULF,
    "Gulf",
    [SMOOTH_SANDSTONE_STAIRS, BROWN_CONCRETE_STAIRS],
    [RED_CARPET, WHITE_CARPET],
    [BROWN_BED, WHITE_BED],
    [QUARTZ_BLOCK, SMOOTH_QUARTZ],
    [DECORATED_POT, CHEST_LIKE, POTTED_DEAD_BUSH],
    Shell {
        wall: SMOOTH_SANDSTONE,
        base: Some(SMOOTH_QUARTZ),
        floor: (POLISHED_DIORITE, SMOOTH_QUARTZ),
        tiles: (SMOOTH_QUARTZ, POLISHED_ANDESITE),
        wood: DARK_OAK,
        door: DARK_DOORS,
        lamp: Lamp::Chandelier,
        carpeted: false
    }
);
look!(
    INDIA,
    "Indian",
    [MANGROVE_STAIRS, ORANGE_CONCRETE_STAIRS],
    [RED_CARPET, GREEN_CARPET],
    [ORANGE_BED, YELLOW_BED],
    [POLISHED_ANDESITE, SMOOTH_STONE],
    [
        CHEST_LIKE,
        DECORATED_POT,
        POTTED_ALLIUM,
        RED_GLAZED_TERRACOTTA
    ],
    Shell {
        wall: LIGHT_BLUE_CONCRETE,
        base: None,
        floor: (POLISHED_DIORITE, POLISHED_DIORITE),
        tiles: (POLISHED_GRANITE, POLISHED_DIORITE),
        wood: JUNGLE,
        door: OAK_DOORS,
        lamp: Lamp::Rod,
        carpeted: false
    }
);
look!(
    JAPAN,
    "Japanese",
    [SPRUCE_STAIRS, LIGHT_GRAY_CONCRETE_STAIRS],
    [GREEN_CARPET, LIGHT_GRAY_CARPET],
    [WHITE_BED, LIGHT_GRAY_BED],
    [SPRUCE_PLANKS, WHITE_CONCRETE],
    [CHEST_LIKE, POTTED_BLUE_ORCHID, BOOKSHELF],
    Shell {
        wall: MUSHROOM_STEM,
        base: None,
        floor: (BAMBOO_SLAB, BAMBOO_SLAB),
        tiles: (SPRUCE_PLANKS, SPRUCE_PLANKS),
        wood: SPRUCE,
        door: PALE_DOORS,
        lamp: Lamp::Paper(SEA_LANTERN),
        carpeted: false
    }
);
look!(
    LATIN,
    "Latin American",
    [YELLOW_CONCRETE_STAIRS, RED_CONCRETE_STAIRS, MANGROVE_STAIRS],
    [RED_CARPET, CYAN_CARPET, GREEN_CARPET],
    [YELLOW_BED, BLUE_BED],
    [TERRACOTTA, WHITE_CONCRETE],
    [
        DECORATED_POT,
        FLOWERING_AZALEA,
        RED_GLAZED_TERRACOTTA,
        NOTE_BLOCK
    ],
    Shell {
        wall: YELLOW_TERRACOTTA,
        base: Some(RED_TERRACOTTA),
        floor: (RED_TERRACOTTA, RED_TERRACOTTA),
        tiles: (TERRACOTTA, WHITE_TERRACOTTA),
        wood: JUNGLE,
        door: OAK_DOORS,
        lamp: Lamp::Lantern,
        carpeted: false
    }
);
look!(
    SUBURB,
    "North American house",
    [
        BLUE_CONCRETE_STAIRS,
        BROWN_CONCRETE_STAIRS,
        LIGHT_GRAY_CONCRETE_STAIRS
    ],
    [LIGHT_GRAY_CARPET, WHITE_CARPET, LIGHT_BLUE_CARPET],
    [BLUE_BED, WHITE_BED],
    [OAK_PLANKS, QUARTZ_BLOCK],
    [BOOKSHELF, BARREL, AZALEA, BOOKSHELF],
    Shell {
        wall: SMOOTH_SANDSTONE,
        base: Some(WHITE_CONCRETE),
        floor: (OAK_PLANKS, OAK_PLANKS),
        tiles: (WHITE_CONCRETE, LIGHT_GRAY_CONCRETE),
        wood: OAK,
        door: BIRCH_DOORS,
        lamp: Lamp::Rod,
        carpeted: true
    }
);

look!(
    ROMANIA,
    "Romanian village house",
    [SPRUCE_STAIRS, OAK_STAIRS],
    [RED_CARPET, RED_CARPET, GREEN_CARPET],
    [RED_BED_NORTH_HEAD, WHITE_BED],
    [SPRUCE_PLANKS, OAK_PLANKS],
    [BARREL, LOOM, DECORATED_POT, POTTED_RED_TULIP],
    Shell {
        wall: WHITE_CONCRETE,
        base: Some(CLAY),
        floor: (SPRUCE_PLANKS, SPRUCE_PLANKS),
        tiles: (BRICK, BRICK),
        wood: SPRUCE,
        door: SPRUCE_DOORS,
        lamp: Lamp::Lantern,
        carpeted: false
    }
);
look!(
    TURKEY,
    "Turkish flat",
    [RED_CONCRETE_STAIRS, DARK_OAK_STAIRS],
    [RED_CARPET, CYAN_CARPET],
    [RED_BED_NORTH_HEAD, BROWN_BED],
    [POLISHED_DIORITE, WHITE_CONCRETE],
    [DECORATED_POT, BREWING_STAND, POTTED_RED_TULIP, BARREL],
    Shell {
        wall: MUSHROOM_STEM,
        base: Some(PRISMARINE_BRICKS),
        floor: (SPRUCE_PLANKS, SPRUCE_PLANKS),
        tiles: (CYAN_CONCRETE, WHITE_CONCRETE),
        wood: DARK_OAK,
        door: DARK_DOORS,
        lamp: Lamp::Chandelier,
        carpeted: false
    }
);
look!(
    CHINA,
    "Chinese and Korean flat",
    [MANGROVE_STAIRS, LIGHT_GRAY_CONCRETE_STAIRS],
    [RED_CARPET, LIGHT_GRAY_CARPET],
    [RED_BED_NORTH_HEAD, WHITE_BED],
    [WHITE_CONCRETE, POLISHED_ANDESITE],
    [POTTED_BLUE_ORCHID, DECORATED_POT, BARREL, BOOKSHELF],
    Shell {
        wall: WHITE_CONCRETE,
        base: None,
        floor: (POLISHED_DIORITE, POLISHED_DIORITE),
        tiles: (WHITE_CONCRETE, LIGHT_GRAY_CONCRETE),
        wood: RED_WOOD,
        door: DARK_DOORS,
        lamp: Lamp::Paper(SHROOMLIGHT),
        carpeted: false
    }
);

/// A low cupboard.
const CHEST_LIKE: Block = BARREL;

/// The looks of a place, the more common ones more than once.
fn looks(country: &str, place: Place, age: Age) -> [&'static Look; 4] {
    let own: Option<&'static Look> = match country {
        "gr" | "it" | "es" | "pt" | "mt" | "cy" | "hr" | "al" | "me" => Some(&SOUTH),
        "tr" | "az" => Some(&TURKEY),
        "ma" | "dz" | "tn" | "ly" | "eg" | "sy" | "lb" | "jo" | "ir" => Some(&MAGHREB),
        "sa" | "ae" | "qa" | "kw" | "bh" | "om" | "ye" | "iq" => Some(&GULF),
        "in" | "pk" | "bd" | "lk" | "np" => Some(&INDIA),
        "jp" => Some(&JAPAN),
        "kr" | "kp" | "cn" | "tw" | "hk" | "mo" | "sg" | "vn" => Some(&CHINA),
        "mx" | "gt" | "hn" | "sv" | "ni" | "cr" | "pa" | "cu" | "do" | "co" | "ve" | "ec"
        | "pe" | "bo" | "py" | "uy" | "ar" | "cl" | "br" => Some(&LATIN),
        "us" | "ca" | "au" | "nz" if !matches!(place, Place::InnerCity | Place::OldTown) => {
            Some(&SUBURB)
        }
        _ => None,
    };
    let farm = if matches!(country, "ro" | "md") {
        &ROMANIA
    } else {
        &FARM
    };
    let time = match (place, age) {
        (Place::Village, Age::Pre1900 | Age::To1945 | Age::Unknown) => farm,
        (_, Age::Pre1900 | Age::To1945) => &TOWN,
        (Place::Estate, Age::Unknown) | (_, Age::To1990) => &PANEL,
        (Place::OldTown, _) => &TOWN,
        _ => &MODERN,
    };
    match own {
        Some(own) => [own, own, own, &MODERN],
        // Old houses are lived in by people of today too.
        None => [
            time,
            time,
            &MODERN,
            if place == Place::Village {
                farm
            } else {
                &PANEL
            },
        ],
    }
}

/// The look of the home that `seed` stands for; `None` with the style off.
pub(super) fn of(ctx: &FloorCtx, seed: u64) -> Option<&'static Look> {
    Some(drawn(ctx.look.as_ref()?, ctx.tags, seed))
}

fn drawn(look: &Regional, tags: &HashMap<String, String>, seed: u64) -> &'static Look {
    let four = looks(regional_public::country_of(tags), look.place, look.age);
    four[(seed >> 8) as usize % four.len()]
}

/// The wood of a house's look, for its stairs.
pub(super) fn house_wood(req: &InteriorRequest, look: &Regional) -> Wood {
    let (origin, salt) = (origin(req), salt(req));
    drawn(look, req.tags, mix(origin.0, origin.1, salt.into()))
        .shell
        .wood
}

/// Corner of the area the house plans tile over.
pub(super) fn origin(req: &InteriorRequest) -> (i32, i32) {
    let ((min_x, min_z), _) = req.bounds;
    (min_x + 2, min_z + 2)
}

/// Loot salt, per building.
pub(super) fn salt(req: &InteriorRequest) -> u32 {
    let ((min_x, min_z), _) = req.bounds;
    (min_x as u32).wrapping_mul(0x9E37_79B1) ^ (min_z as u32)
}

/// What a home draws its look from: its place, and in a block of flats its storey too.
pub(super) fn key(ctx: &FloorCtx, at: (i32, i32)) -> u64 {
    let home = if ctx.flats { ctx.seed } else { ctx.salt.into() };
    mix(at.0, at.1, home)
}

/// Whether a kit's inner wall is plain plaster, which a look paints; log, stone and earth stay.
pub(super) fn plastered(wall: Block) -> bool {
    matches!(
        wall,
        WHITE_CONCRETE
            | WHITE_TERRACOTTA
            | MUSHROOM_STEM
            | SMOOTH_SANDSTONE
            | BONE_BLOCK
            | CALCITE
            | CLAY
            | LIGHT_BLUE_TERRACOTTA
            | LIGHT_GRAY_TERRACOTTA
            | YELLOW_TERRACOTTA
            | LIGHT_BLUE_CONCRETE
            | BIRCH_PLANKS
            | OAK_PLANKS
    )
}

/// The look's floors, boards upstairs as well; earth and mud stay as the kit lays them.
pub(super) fn floors(
    c: &mut Canvas,
    zone: u16,
    rooms: &[(u16, homes::Room)],
    shell: &Shell,
    laid: (bool, bool),
    ctx: &FloorCtx,
) {
    for (room, kind) in std::iter::once((zone, homes::Room::Living)).chain(rooms.iter().copied()) {
        let wet = matches!(kind, homes::Room::Bath | homes::Room::Kitchen);
        if !wet && (laid.0 || (laid.1 && room == zone)) {
            continue;
        }
        let (a, b) = if wet { shell.tiles } else { shell.floor };
        c.focus(room);
        for (x, z) in homes::room_floor(c, room) {
            // Upstairs one block, as it shows as a ceiling.
            let even = !ctx.ground || (x + z).rem_euclid(2) == 0;
            c.boards(x, z, if even { a } else { b });
        }
    }
    c.focus(zone);
}

/// Two or three pieces of the look along the walls of a living room.
pub(super) fn furnish(c: &mut Canvas, zone: u16, look: &Look, seed: u64) {
    for k in 0..(c.area(zone) / 25).clamp(1, 3) as i32 {
        if let Some((cells, _)) = regional_rooms::wall_spot(c, zone, 1, 1, mix(k, 0x100C, seed)) {
            let (x, z) = cells[0];
            c.put(x, 1, z, pick(look.pieces, mix(k, 0x100D, seed)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbours_differ_and_places_have_their_own() {
        let name = |country: &str, place, age| looks(country, place, age).map(|l| l.name);
        assert!(name("jp", Place::Suburb, Age::Since1990).contains(&"Japanese"));
        assert!(name("ro", Place::Estate, Age::To1990).contains(&"flat of the 1970s"));
        assert!(name("ro", Place::Village, Age::Pre1900).contains(&"Romanian village house"));
        for country in ["ro", "jp", "eg", "us", "br", "in", "sa", "gr", ""] {
            for place in [Place::OldTown, Place::Estate, Place::Village, Place::Suburb] {
                let mut four = name(country, place, Age::To1945).to_vec();
                four.sort_unstable();
                four.dedup();
                assert!(four.len() > 1, "{country} {place:?}: {four:?}");
            }
        }
    }
}
