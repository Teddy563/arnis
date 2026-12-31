//! Regional looks (`--regional-style on`): what kind of quarter, age and use each building is,
//! and the features the kits ask for beyond the generator's own, one file each.
//!
//! `mark` reads the whole map once and leaves its finding on each building as a tag; without the
//! tag nothing here runs. Each feature is called from one place in `generate_buildings` with a
//! [`Site`], or from the rooms through `InteriorRequest::regional`.

use super::*;
use crate::coordinate_system::cartesian::XZBBox;
use crate::element_processing::{building_eras, landuse};
use crate::floodfill_cache::CoarseMask;
use crate::osm_parser::{PartGroups, ProcessedElement, ProcessedMemberRole};
use crate::regional_style::{self as style, Age, Field, Place, Regional, Use};

mod backs;
pub(super) mod balconies;
mod commons;
pub(super) mod courts;
pub(super) mod entrances;
mod fabric;
pub mod grounds;
pub(super) mod heights;
pub mod lanes;
pub(super) mod plots;
pub mod reality;
pub(crate) mod roofs;
pub(super) mod shop_fronts;
mod steps;
pub(super) mod towers;
pub(super) mod walls;
pub(super) mod windows;
pub mod yards;

use fabric::Around;

/// Style, place, age, use and country of a building, as `mark` found them.
pub(crate) const TAG: &str = "arnis:regional";
/// Centimetres a block measures on the ground where the building stands.
pub(crate) const BLOCK_CM: &str = "arnis:block_cm";
/// Blocks from floor to floor of a building whose storeys are not mapped with its height.
pub(super) const STOREY: &str = "arnis:storey";

/// Left where the storeys of `levels_around::TAG` are `mark`'s own.
const CHOSEN: &str = "arnis:regional_storeys";

/// The places in the order of their numbers, for the log.
const PLACES: [&str; 8] = [
    "old towns",
    "inner cities",
    "estates",
    "suburbs",
    "villages",
    "business quarters",
    "industrial land",
    "self-built quarters",
];

/// Half the side of the square whose built share tells dense from loose, in metres.
const DENSITY_REACH_M: f64 = 48.0;
/// Houses narrower than this, in metres, carry few storeys unless the kit says otherwise.
const NARROW_M: f64 = 12.0;
/// Where hardly a height is mapped the kit's tail is left out, but not below these storeys.
const LOW_TOWN: f64 = 4.0;
/// Mapped storeys nearby say what is usual there from this weight on.
const TELLING: f64 = 0.35;
/// Houses smaller than this, in square metres, stand low whatever is mapped around: the map
/// gives storeys to the high ones first.
const SMALL_HOUSE_M2: f64 = 150.0;
/// How far a maze of lanes in the middle of a town is its oldest quarter, in kilometres.
const OLD_TOWN_KM: f64 = 2.0;
/// Radii of the nearest town past which the land is country.
const OUT_OF_TOWN: f64 = 1.2;
/// Side of the cells one style is chosen for on a `--mini-earth` map, in blocks.
const MINI_CELL_BLOCKS: i32 = 128;
/// How far around a building the streets of an old core are looked for, in blocks.
const LANES_REACH: i32 = 64;
/// Share of the streets paved in stone, or closed to cars, in an old core.
const OLD_LANES: f64 = 0.35;
/// The same beside a town wall.
const WALLED_LANES: f64 = 0.10;
/// Share of the undated buildings of one cell built in the same age.
const SAME_AGE_SHARE: f64 = 0.7;

/// Everything a feature needs of the building it dresses.
#[allow(dead_code)] // The features that read them are still to come.
pub(super) struct Site<'a> {
    pub element: &'a ProcessedWay,
    /// The outline as mapped; `element` is stepped in under an eave.
    pub outline: &'a ProcessedWay,
    pub config: &'a BuildingConfig,
    pub facade: &'a FacadePlan,
    pub passages: &'a CoordinateBitmap,
    pub road_mask: &'a CoordinateBitmap,
    pub footprints: &'a CoordinateBitmap,
    /// The building's own cells, its eave strip among them.
    pub own_cells: &'a FnvHashSet<(i32, i32)>,
    /// Cells inside the walls.
    pub floor: &'a [(i32, i32)],
    pub entrances: &'a [EntrancePlan],
    pub roof_type: RoofType,
    pub scale: f64,
}

#[allow(dead_code)]
impl Site<'_> {
    /// A part of a building modelled in several: its neighbours are its own walls.
    pub fn is_part(&self) -> bool {
        self.element.tags.contains_key("building:part")
    }

    /// Whether another building stands on a cell.
    pub fn foreign(&self, x: i32, z: i32) -> bool {
        self.footprints.contains(x, z) && !self.own_cells.contains(&(x, z))
    }

    /// Whether a street or path runs over a cell.
    pub fn on_road(&self, x: i32, z: i32) -> bool {
        self.road_mask.contains(x, z)
    }
}

/// Whether the storeys of a building are as tall as its kit has them, or as those of a home.
pub(super) fn settles_storey(tags: &HashMap<String, String>) -> bool {
    tags.contains_key(STOREY) || chose_storeys(tags)
}

/// Whether `mark` set the storeys: it asked the row and all others around already.
pub(super) fn chose_storeys(tags: &HashMap<String, String>) -> bool {
    tags.contains_key(CHOSEN)
}

/// Lets every feature change the plan of the building before a block is set.
pub(super) fn plan(config: &mut BuildingConfig, element: &ProcessedWay, facade: &FacadePlan) {
    let Some(look) = config.regional else { return };
    if config.condition != BuildingCondition::Normal {
        return;
    }
    // Walls and windows plan on the wall and the front it picks.
    towers::front(config, element, &look);
    walls::plan(config, element, facade, &look);
    windows::plan(config, element, facade, &look);
    entrances::plan(config, element, facade, &look);
    balconies::plan(config, element, facade, &look);
    shop_fronts::plan(config, element, facade, &look);
    roofs::plan(config, element, facade, &look);
    towers::plan(config, element, facade, &look, taken(config, &look));
}

/// What the towers leave to other features: the walls come first, and the kit's own share of
/// coolers is hung by the windows.
fn taken(config: &BuildingConfig, look: &Regional) -> towers::Taken {
    towers::Taken {
        base: config.walls.has_foot(),
        corners: config.walls.corners.is_some(),
        tones: config.walls.tones(config),
        cap: config.walls.cornice.is_some(),
        coolers: look.share(Field::WindowsAcUnits).is_some(),
    }
}

/// Whether `build` lays the hoods over the windows, once bays and balconies stand, in place of
/// the engine's own dressing.
pub(super) fn settles_hoods(config: &BuildingConfig) -> bool {
    builds(config) && config.walls != walls::Kit::default()
}

fn builds(config: &BuildingConfig) -> bool {
    config.regional.is_some()
        && config.condition == BuildingCondition::Normal
        && config.is_ground_level
}

/// Lets every feature build on the finished building: walls, windows, roof and rooms stand.
///
/// `court` is the yard inside the house that its kit asked for.
pub(super) fn build(editor: &mut WorldEditor, site: &Site, court: Option<&HolePolygon>) {
    let Some(look) = site.config.regional.filter(|_| builds(site.config)) else {
        return;
    };
    towers::balconies(editor, site, &look);
    walls::build(editor, site, &look);
    steps::close(editor, site);
    let doors = entrances::build(editor, site, &look);
    let hung = balconies::build(editor, site, &look);
    // What may be left out comes after the balconies: one bar or cooler in the way of a stack
    // would cost all of it.
    let mut purse = walls::Purse::of(editor, site, &hung);
    entrances::hoods(editor, site, &look, &doors, purse.as_mut());
    if let Some(purse) = &mut purse {
        walls::window_hoods(editor, site, purse);
    }
    windows::build(editor, site, &look, purse.as_ref());
    shop_fronts::build(editor, site, &look);
    roofs::build(editor, site, &look);
    towers::build(editor, site, &look, taken(site.config, &look));
    let stair = courts::build(editor, site, &look, court);
    yards::build(editor, site, &look, stair);
}

/// Categories the kits speak of: the ordinary buildings of a town or village.
pub(super) fn ordinary(category: BuildingCategory) -> bool {
    matches!(
        category,
        BuildingCategory::House
            | BuildingCategory::Residential
            | BuildingCategory::Default
            | BuildingCategory::Commercial
            | BuildingCategory::Office
            | BuildingCategory::Hotel
            | BuildingCategory::School
            | BuildingCategory::Hospital
            | BuildingCategory::Farm
            | BuildingCategory::Industrial
            | BuildingCategory::Warehouse
            | BuildingCategory::TallBuilding
    )
}

/// The look `mark` left on a building.
pub(super) fn of(tags: &HashMap<String, String>, group_seed: u64) -> Option<Regional> {
    let mut parts = tags.get(TAG)?.split(' ').map(|p| p.parse::<u16>().ok());
    let mut next = || parts.next().flatten();
    let (id, place, age, usage) = (next()?, next()?, next()?, next()?);
    use {Age as A, Place as P, Use as U};
    let place = *[
        P::OldTown,
        P::InnerCity,
        P::Estate,
        P::Suburb,
        P::Village,
        P::Business,
        P::Industrial,
        P::Informal,
    ]
    .get(usize::from(place))?;
    let age =
        *[A::Pre1900, A::To1945, A::To1990, A::Since1990, A::Unknown].get(usize::from(age))?;
    let usage = *[
        U::House,
        U::Flats,
        U::Shop,
        U::Office,
        U::Civic,
        U::Hall,
        U::Farm,
    ]
    .get(usize::from(usage))?;
    Some(Regional::new(id, place, age, usage, group_seed))
}

/// The era the palettes go by for an age no tag and no neighbour gave.
pub(super) fn era(look: &Regional) -> ArchEra {
    match (look.age, look.place) {
        (Age::Unknown, _) => ArchEra::Unknown,
        (Age::Pre1900, Place::OldTown | Place::InnerCity) => ArchEra::HistoricOrnate,
        (Age::Pre1900 | Age::To1945, _) => ArchEra::TraditionalPreWar,
        (Age::To1990, _) => ArchEra::PostWarPanel,
        (Age::Since1990, _) => ArchEra::Contemporary,
    }
}

/// What `mark` knows of a building when it decides.
struct Facts {
    usage: Use,
    /// Its type is only guessed from its size.
    untyped: bool,
    /// Typed as a block of flats.
    flats: bool,
    area_m2: f64,
    levels: Option<f64>,
    /// Share of its own walls close to another building.
    closed: f64,
    /// Distance to the middle of the town, in the town's radius and in kilometres.
    town: (f64, f64),
    industrial: bool,
    commercial: bool,
    farmland: bool,
    residential: bool,
    knows_informal: bool,
    /// The kit builds self-built quarters as high as city blocks: Cairo, the villages in the
    /// cities of southern China.
    high_informal: bool,
    around: fabric::Around,
    /// In a medieval core, by its lanes and walls.
    old_core: bool,
    /// Among many crooked lanes.
    maze: bool,
    /// The storeys mapped around, from the lowest, with their weights.
    known: Vec<(f64, f64)>,
}

impl std::fmt::Display for Facts {
    /// For `reality`: the numbers, then the kinds of land and the rest as a word each, and after
    /// a bar what stands around.
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(
            f,
            "{:.3} {:.2} {:.2}",
            self.around.built, self.town.1, self.town.0
        )?;
        for (is, word) in [
            (self.untyped, "untyped"),
            (self.industrial, "industrial"),
            (self.commercial, "commercial"),
            (self.farmland, "farmland"),
            (self.residential, "residential"),
            (self.old_core, "core"),
        ] {
            if is {
                write!(f, " {word}")?;
            }
        }
        let a = &self.around;
        write!(
            f,
            " | {} {:.2} {:.2} {} {} {:.0} ",
            a.lots, a.closed, self.closed, a.houses, a.flats, a.area_m2
        )?;
        for (metres, area_m2, levels) in &a.levels {
            write!(f, "{metres:.0}:{area_m2:.0}:{levels:.0};")?;
        }
        Ok(())
    }
}

impl Facts {
    /// The storeys usual around it, where enough are mapped.
    fn usual(&self) -> Option<f64> {
        let weight: f64 = self.known.iter().map(|k| k.1).sum();
        fabric::at_share(&self.known, 0.5).filter(|_| weight >= TELLING && self.known.len() > 1)
    }

    /// Whether blocks of flats stand here, by the storeys or the types on the map.
    fn high(&self) -> bool {
        let a = &self.around;
        self.levels.is_some_and(|l| l >= 4.0)
            || self.usual().is_some_and(|l| l >= 4.0)
            || (a.flats >= 2 && a.flats as f64 >= 0.3 * a.lots as f64)
    }

    fn place(&self) -> Place {
        let storeys = self.levels.unwrap_or(0.0);
        let Around {
            built,
            closed,
            lots,
            houses,
            ..
        } = self.around;
        let (town, town_km) = self.town;
        let high = self.high();
        let alone = self.closed < 0.25;
        // The nearer the middle, the more gaps a town has between its closed fronts.
        let dense = built >= 0.30 + 0.22 * (town - 0.15).clamp(0.0, 1.0)
            || (closed >= 0.47 && built >= 0.28);
        let dense = if high {
            dense || (closed >= 0.12 && built >= 0.25)
        } else {
            dense && 2 * houses < lots.max(1)
        };
        // Streets of five storeys all along came after the walls fell.
        let low = storeys <= 5.0 && self.usual().is_none_or(|l| l < 4.5);
        // The middle alone says little: most large cities built theirs anew. A maze of tiny plots
        // is old where nobody mapped what its lanes are paved with.
        let warren = town < 0.2 && town_km < OLD_TOWN_KM && self.maze && self.around.area_m2 < 70.0;
        if self.usage == Use::Farm || self.farmland {
            Place::Village
        } else if self.usage == Use::Hall || self.industrial {
            Place::Industrial
        } else if self.usage == Use::Flats
            && (self.flats || high)
            && alone
            && self.area_m2 >= 250.0
            && built < 0.38
            && closed < 0.35
        {
            Place::Estate
        } else if matches!(self.usage, Use::Office | Use::Shop)
            && alone
            && (storeys >= 7.0 || self.area_m2 >= 1500.0 || self.commercial)
        {
            Place::Business
        } else if self.knows_informal
            && self.untyped
            && self.levels.is_none()
            && !high
            && self.area_m2 < 60.0
            && built >= 0.38
            && closed >= 0.45
            && town < 1.5
        {
            Place::Informal
        } else if dense && town > OUT_OF_TOWN {
            if closed >= 0.4 && low {
                Place::OldTown
            } else if closed >= 0.4 {
                Place::InnerCity
            } else {
                Place::Village
            }
        } else if dense {
            if low && closed >= 0.35 && self.area_m2 < 900.0 && (self.old_core || warren) {
                Place::OldTown
            } else {
                Place::InnerCity
            }
        } else if self.high_informal
            && self.untyped
            && self.levels.is_none()
            && town < 0.8
            && 2 * houses < lots.max(1)
        {
            // Half of the houses are missing on the map there, so it looks loose.
            if self.around.area_m2 < 100.0 {
                Place::Informal
            } else {
                Place::InnerCity
            }
        } else if town <= 1.15 || (self.residential && town < 2.5 && built >= 0.1) {
            Place::Suburb
        } else {
            Place::Village
        }
    }

    /// The most storeys its ground carries where the map gives none. `width_m` is the narrow
    /// side, `kit` what is usual in the kit, `narrow` the kit's own limit for fronts under
    /// `NARROW_M`.
    fn most_storeys(&self, place: Place, width_m: f64, kit: f64, narrow: Option<i32>) -> f64 {
        let low = matches!(
            place,
            Place::OldTown | Place::Suburb | Place::Village | Place::Informal
        );
        // Rows and closed blocks stand as high as the kit has them on as little ground.
        let row = match place {
            Place::Informal => true,
            Place::OldTown => self.around.closed >= 0.35,
            _ => !low && (self.closed >= 0.35 || self.high_informal),
        };
        let kit = if row { kit } else { 0.0 };
        let by_ground = match self.area_m2 {
            // Blocks of eleven storeys stand on 250 to 300 square metres in the estates.
            a if place == Place::Estate && a >= 200.0 => width_m.floor().clamp(8.0, 12.0),
            a if a < 120.0 || (low && a < 200.0) => kit.max(3.0),
            a if a < 200.0 => kit.max(4.0),
            a if a < 300.0 => kit.max(4.0) + 1.0,
            // Real towers have their height on the map.
            _ => width_m.floor().clamp(8.0, 12.0),
        };
        match narrow.filter(|_| width_m < NARROW_M && self.area_m2 < 300.0) {
            Some(own) => f64::from(own).min(8.0),
            None if width_m < 9.0 => by_ground.min(width_m.floor().max(3.0).max(kit)),
            None => by_ground,
        }
    }

    /// Outside every town, as `place` has it, with no storeys mapped nearby.
    fn country(&self) -> bool {
        self.town.0 > OUT_OF_TOWN && self.usual().is_none()
    }

    /// The share of a kit's storeys an unmapped building may reach: the middle, but more where
    /// a quarter the map hardly knows is built high.
    fn kit_share(&self, place: Place) -> f64 {
        let high = self.high_informal && matches!(place, Place::Informal | Place::InnerCity);
        if high {
            0.75
        } else {
            0.5
        }
    }

    /// The most storeys of a slim building that stands free among old houses.
    fn slim(&self, place: Place, width_m: f64) -> f64 {
        if place == Place::OldTown && self.closed < 0.35 {
            (0.6 * width_m).round().max(3.0)
        } else {
            f64::MAX
        }
    }

    /// The most storeys of a small house in town that no row of taller ones holds up: the slabs
    /// beside it say nothing of it, only buildings of its size do. `house` is what the kit has
    /// for the houses of the suburbs: where two storeys are usual, a third is no surprise.
    fn small_house(&self, place: Place, house: f64, kit: f64) -> f64 {
        let a = &self.around;
        let row =
            self.closed >= 0.35 && a.closed >= 0.35 && (kit >= 4.0 || a.area_m2 >= SMALL_HOUSE_M2);
        let mut like: Vec<(f64, f64)> = a
            .levels
            .iter()
            // One flight of a tower is as small on the map.
            .filter(|l| l.1 < 1.5 * self.area_m2 && l.2 <= kit + 1.0)
            .map(|l| (l.2, 1.0))
            .collect();
        like.sort_by(|a, b| a.0.total_cmp(&b.0));
        if house < 2.0
            && matches!(place, Place::InnerCity | Place::Suburb)
            && self.area_m2 < SMALL_HOUSE_M2
            && !self.flats
            && !self.high_informal
            && !row
            && (like.len() < 2 || fabric::at_share(&like, 0.5).is_none_or(|l| l <= 2.0))
        {
            2.0
        } else {
            f64::MAX
        }
    }

    /// The storeys of a building the map gives none: drawn from those mapped around it, the
    /// generator's own guess `base` and the kit's `shares`, a large footprint more from the high
    /// end. `draw` is even between 0 and 1.
    fn storeys(&self, place: Place, base: f64, shares: &[(f64, f64)], most: f64, draw: f64) -> f64 {
        let trade = matches!(self.usage, Use::Office | Use::Shop);
        let small = self.area_m2 < SMALL_HOUSE_M2 && !self.flats;
        let kit = fabric::at_share(shares, self.kit_share(place)).unwrap_or(base);
        let country = self.country();
        let most = match self.usual() {
            Some(usual) if !small => most.max(usual),
            Some(_) => most,
            None => most.min(kit.max(LOW_TOWN)),
        };
        let most = if self.flats && !country {
            most.max(base)
        } else {
            most
        };
        // Towers are the first to be mapped: an outline nobody described beside them is none.
        let most = if self.untyped {
            most.min(LOW_TOWN.max(kit + 1.0))
        } else {
            most
        };
        let low = small || self.untyped || self.usual().is_none();
        let least = if self.flats && self.usage == Use::Flats {
            if country {
                2.0
            } else {
                3.0
            }
        } else {
            1.0
        };
        // The kit's shares speak of homes. Where a height is mapped nearby, and for the blocks
        // of an estate, the generator's guess steadies them.
        let (by_kit, by_base) = if trade {
            (0.0, 0.1)
        } else if !country && (!self.known.is_empty() || place == Place::Estate) {
            (0.1, 0.2)
        } else {
            (0.1, 0.04)
        };
        // A kit tells of the streets worth a picture. Where no height is mapped, the generator's
        // guess keeps to its lowest storeys and draws the plain houses between them down.
        let blind = self.known.is_empty();
        let base = if blind && !trade {
            shares.first().map_or(base, |s| base.max(s.0))
        } else {
            base
        };
        // That guess goes by the footprint alone, so it stays among the kit's middle half: blocks
        // of eleven storeys are no larger than those of four.
        let at = |share| fabric::at_share(shares, share).unwrap_or(base);
        let block = self.flats && self.usage == Use::Flats;
        let town = matches!(place, Place::OldTown | Place::InnerCity | Place::Estate);
        let base = if trade {
            base
        } else if country {
            base.min(at(0.75))
        } else if block || (town && (self.untyped || self.usage != Use::House)) {
            let low = if blind && !block { 0.0 } else { 0.25 };
            base.clamp(at(low), at(0.75))
        } else {
            base
        };
        let total: f64 = shares.iter().map(|s| s.1).sum();
        let mut all: Vec<(f64, f64)> = shares
            .iter()
            .map(|s| (s.0.min(most).max(least), by_kit * s.1 / total))
            .collect();
        all.push(if trade || shares.is_empty() {
            (
                if small || country {
                    base.min(most)
                } else {
                    base
                },
                0.1,
            )
        } else {
            (base.min(most).max(least), by_base)
        });
        all.extend(self.known.iter().map(|k| {
            let levels = k.0.round();
            (if low { levels.min(most) } else { levels }, k.1)
        }));
        all.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        // The more is mapped, the nearer to what is usual.
        let mapped: f64 = self.known.iter().map(|k| k.1).sum();
        let guessed = by_kit + by_base;
        let size = self.area_m2 / (self.area_m2 + usual_m2(place));
        // A large outline nobody described may as well be a low hall.
        let size = if self.untyped && self.usual().is_none() {
            size.min(0.5)
        } else {
            size
        };
        // And neighbours differ more than their footprints say.
        let by_size = if blind { 0.33 } else { 0.5 };
        let own = size * by_size + draw * (1.0 - by_size);
        let at = 0.5 + (own - 0.5) * guessed / (guessed + mapped);
        fabric::at_share(&all, at).unwrap_or(base).max(1.0)
    }
}

/// The footprint of a common building of a kind of quarter, in square metres.
fn usual_m2(place: Place) -> f64 {
    match place {
        Place::Informal => 60.0,
        Place::Village => 110.0,
        Place::Suburb => 120.0,
        Place::OldTown => 130.0,
        Place::InnerCity => 200.0,
        Place::Estate => 600.0,
        Place::Industrial => 800.0,
        Place::Business => 900.0,
    }
}

/// The use of a building, and whether its type is only guessed from its size.
fn use_of(tags: &HashMap<String, String>, area_m2: f64, levels: Option<f64>) -> (Use, bool) {
    let kind = tags.get("building").map_or("yes", String::as_str);
    let typed = match untaken_type(kind, tags) {
        "house" | "detached" | "semidetached_house" | "terrace" | "bungalow" | "villa"
        | "cabin" | "static_caravan" => Use::House,
        // Typed as flats, a small block is still one: those of 100 to 200 square metres have four
        // to five storeys where they are mapped.
        "apartments" if area_m2 >= 100.0 => Use::Flats,
        "apartments" | "residential" if area_m2 < 200.0 && levels.is_none_or(|l| l <= 3.0) => {
            Use::House
        }
        "apartments" | "residential" | "dormitory" => Use::Flats,
        // Offices, hotels and department stores are mapped so; a plain shop is not that high.
        "commercial" | "retail" if levels.is_some_and(|l| l >= 5.0) => Use::Office,
        "retail" | "shop" | "supermarket" | "kiosk" | "commercial" => Use::Shop,
        "office" | "hotel" => Use::Office,
        "industrial" | "warehouse" | "hangar" | "manufacture" => Use::Hall,
        "farm" => Use::Farm,
        t if is_farm_building(t) => Use::Farm,
        "school" | "kindergarten" | "college" | "university" | "hospital" | "public" | "civic"
        | "government" | "church" | "cathedral" | "chapel" | "mosque" | "synagogue" | "temple"
        | "train_station" => Use::Civic,
        _ => {
            let civic = [
                "school",
                "hospital",
                "townhall",
                "university",
                "place_of_worship",
            ];
            let usage = if tags.get("amenity").is_some_and(|a| civic.contains(&&**a)) {
                Use::Civic
            } else if tags.contains_key("office") {
                Use::Office
            } else if (tags.contains_key("shop") && levels.is_none_or(|l| l < 5.0))
                || tags.get("amenity").is_some_and(|a| a == "marketplace")
            {
                Use::Shop
            } else if levels.is_some_and(|l| l >= 4.0) {
                Use::Flats
            } else if area_m2 < 300.0 {
                Use::House
            } else if area_m2 > 1200.0 && levels.is_none() {
                Use::Hall
            } else {
                Use::Flats
            };
            return (usage, true);
        }
    };
    (typed, false)
}

/// Age from the building's own date or named style, else what its dated neighbours agree on.
fn mapped_age(
    tags: &HashMap<String, String>,
    (x, z): (i32, i32),
    area_m2: f64,
    eras: Option<&building_eras::EraIndex>,
) -> Option<Age> {
    let year = crate::osm_parser::building_start_year(tags);
    if let Some(year) = year {
        return Some(Age::of_year(year));
    }
    match crate::osm_parser::building_arch_era_dated(tags, None) {
        ArchEra::HistoricOrnate => Some(Age::Pre1900),
        ArchEra::TraditionalPreWar => Some(Age::To1945),
        ArchEra::PostWarPanel => Some(Age::To1990),
        ArchEra::Contemporary => Some(Age::Since1990),
        ArchEra::Unknown if building_eras::takes_neighbours_era(tags, area_m2) => {
            eras?.infer(x, z).map(|(_, year)| Age::of_year(year))
        }
        ArchEra::Unknown => None,
    }
}

/// Whether a building is a town wall, whose outline may hold a whole town.
fn is_town_wall(tags: &HashMap<String, String>) -> bool {
    use crate::element_processing::fortifications::{kind, Kind};
    kind(tags) == Some(Kind::Wall)
}

/// The ground a building covers in square blocks, its courts left out.
fn covered(e: &ProcessedElement) -> f64 {
    // From the first corner, back to it where an outline comes in pieces.
    let area = |ring: &[ProcessedNode]| {
        let Some(o) = ring.first() else { return 0.0 };
        let at = |n: &ProcessedNode| (i64::from(n.x - o.x), i64::from(n.z - o.z));
        let twice: i64 = ring
            .windows(2)
            .map(|w| (at(&w[0]), at(&w[1])))
            .map(|(a, b)| a.0 * b.1 - b.0 * a.1)
            .sum();
        twice.unsigned_abs() as f64 / 2.0
    };
    let outer: f64 = levels_around::rings(e).into_iter().map(area).sum();
    let courts: f64 = match e {
        ProcessedElement::Relation(r) => r
            .members
            .iter()
            .filter(|m| m.role == ProcessedMemberRole::Inner)
            .map(|m| area(&m.way.nodes))
            .sum(),
        _ => 0.0,
    };
    (outer - courts).max(0.0)
}

/// The box round a building's outlines: west, north, east, south.
fn extent(e: &ProcessedElement) -> Option<(i32, i32, i32, i32)> {
    levels_around::rings(e)
        .iter()
        .flat_map(|r| r.iter())
        .map(|n| (n.x, n.z, n.x, n.z))
        .reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)))
}

/// The cells a building fills, its outline among them, as the generator counts them to tell a
/// hut from a house: a house of 30 square metres fills 42.
fn filled_cells(rings: &[&[ProcessedNode]]) -> f64 {
    rings
        .iter()
        .map(|ring| {
            let outline: i32 = ring
                .windows(2)
                .map(|w| (w[1].x - w[0].x).abs().max((w[1].z - w[0].z).abs()))
                .sum();
            ring_area_blocks(ring) + f64::from(outline) / 2.0 + 1.0
        })
        .sum()
}

/// The narrow side of a building's largest outline: what its area leaves of its longest wall
/// direction, so wings count as if they were laid end to end.
pub(super) fn width_blocks(rings: &[&[ProcessedNode]]) -> f64 {
    let Some(ring) = rings
        .iter()
        .max_by(|a, b| ring_area_blocks(a).total_cmp(&ring_area_blocks(b)))
    else {
        return 0.0;
    };
    let wall = |w: &&[ProcessedNode]| {
        let (dx, dz) = (f64::from(w[1].x - w[0].x), f64::from(w[1].z - w[0].z));
        (dx.hypot(dz), dx, dz)
    };
    let Some((len, dx, dz)) = ring
        .windows(2)
        .map(|w| wall(&w))
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .filter(|w| w.0 > 0.0)
    else {
        return 0.0;
    };
    let along = |n: &ProcessedNode| (f64::from(n.x) * dx + f64::from(n.z) * dz) / len;
    let across = |n: &ProcessedNode| (f64::from(n.z) * dx - f64::from(n.x) * dz) / len;
    let span = |of: &dyn Fn(&ProcessedNode) -> f64| {
        let (lo, hi) = ring
            .iter()
            .map(of)
            .fold((f64::MAX, f64::MIN), |b, v| (b.0.min(v), b.1.max(v)));
        (hi - lo).max(1.0)
    };
    let (a, b) = (span(&along), span(&across));
    (ring_area_blocks(ring) / a.max(b)).min(a.min(b))
}

/// What is counted of the ways in one cell of `Lanes`, all in blocks of length.
#[derive(Default)]
struct Ways {
    streets: f64,
    /// Streets paved in stone or closed to cars.
    old: f64,
    /// Streets and footpaths, but no pavements along a street.
    all: f64,
    /// Their directions, a right angle for a full turn: ways of one grid add up, others cancel.
    grid: (f64, f64),
    /// Whether a town wall or gate stands here.
    wall: bool,
}

/// The ways of the land by cells of `Lanes::CELL` blocks.
#[derive(Default)]
struct Lanes(FnvHashMap<(i32, i32), Ways>);

impl Lanes {
    const CELL: i32 = 16;

    fn new(elements: &[ProcessedElement]) -> Self {
        let mut lanes = Self::default();
        for e in elements {
            let ProcessedElement::Way(way) = e else {
                continue;
            };
            let tag = |key: &str| way.tags.get(key).map(String::as_str);
            let wall = tag("barrier") == Some("city_wall")
                || matches!(tag("historic"), Some("citywalls" | "city_gate"));
            let line = tag("area") != Some("yes");
            let street = line
                && matches!(
                    tag("highway"),
                    Some(
                        "residential"
                            | "living_street"
                            | "pedestrian"
                            | "unclassified"
                            | "tertiary"
                            | "secondary"
                            | "primary"
                    )
                );
            let path = line
                && matches!(tag("highway"), Some("footway" | "path" | "steps"))
                && tag("footway").is_none();
            if !wall && !street && !path {
                continue;
            }
            let old = tag("highway") == Some("pedestrian")
                || tag("surface").is_some_and(|s| s == "sett" || s.contains("cobblestone"));
            for w in way.nodes.windows(2) {
                let (dx, dz) = (f64::from(w[1].x - w[0].x), f64::from(w[1].z - w[0].z));
                let steps = dx.hypot(dz).ceil().max(1.0);
                let step = dx.hypot(dz) / steps;
                let turn = 4.0 * dz.atan2(dx);
                for i in 0..steps as i32 {
                    let at = (f64::from(i) + 0.5) / steps;
                    let x = (f64::from(w[0].x) + dx * at).floor() as i32;
                    let z = (f64::from(w[0].z) + dz * at).floor() as i32;
                    let cell = (x.div_euclid(Self::CELL), z.div_euclid(Self::CELL));
                    let ways = lanes.0.entry(cell).or_default();
                    ways.wall |= wall;
                    if street {
                        ways.streets += step;
                        ways.old += if old { step } else { 0.0 };
                    }
                    if street || path {
                        ways.all += step;
                        ways.grid.0 += step * turn.cos();
                        ways.grid.1 += step * turn.sin();
                    }
                }
            }
        }
        lanes
    }

    /// Whether the lanes around a place are those of a medieval core, and whether they are a maze.
    fn around(&self, x: i32, z: i32) -> (bool, bool) {
        let cells = |at: i32| {
            (at - LANES_REACH).div_euclid(Self::CELL)..=(at + LANES_REACH).div_euclid(Self::CELL)
        };
        let (mut sum, mut hectares) = (Ways::default(), 0.0);
        for cell in cells(x).flat_map(|cx| cells(z).map(move |cz| (cx, cz))) {
            hectares += f64::from(Self::CELL * Self::CELL) / 10_000.0;
            if let Some(ways) = self.0.get(&cell) {
                sum.streets += ways.streets;
                sum.old += ways.old;
                sum.all += ways.all;
                sum.grid.0 += ways.grid.0;
                sum.grid.1 += ways.grid.1;
                sum.wall |= ways.wall;
            }
        }
        let share = if sum.wall { WALLED_LANES } else { OLD_LANES };
        let one_grid = sum.grid.0.hypot(sum.grid.1) / sum.all.max(1.0);
        let dense = sum.all / hectares;
        // A main street closed to cars among the wide blocks of a planned town is not old.
        let old = sum.streets >= 20.0
            && sum.old >= sum.streets * share
            && (dense >= 200.0 || one_grid < 0.8);
        (old, dense >= 350.0 && one_grid < 0.75)
    }
}

/// Takes a building relation out that says nothing of a building itself where its outline is a
/// building of its own: it would lay a low roof through the storeys of the real one.
fn drop_doubles(elements: &mut [ProcessedElement]) {
    let built = |tags: &HashMap<String, String>| {
        ["building", "building:part"]
            .iter()
            .any(|k| tags.get(*k).is_some_and(|v| v != "no"))
    };
    for e in elements {
        let ProcessedElement::Relation(r) = e else {
            continue;
        };
        if r.tags.get("type").is_none_or(|t| t != "building") || built(&r.tags) {
            continue;
        }
        let mut outlines = r
            .members
            .iter()
            .filter(|m| m.role == ProcessedMemberRole::Outer)
            .peekable();
        if outlines.peek().is_some()
            && outlines.all(|m| {
                let ends = (m.way.nodes.first(), m.way.nodes.last());
                built(&m.way.tags) && ends.0.map(|n| n.id) == ends.1.map(|n| n.id)
            })
        {
            r.tags.remove("type");
        }
    }
}

/// Finds the regional look of every building and leaves it on it as a tag, with the storeys and
/// the storey height where the map gives none. All of it hangs on the building, the land within
/// `DENSITY_REACH_M` and the cell of the globe it stands in. `xzbbox` is what the piece builds;
/// the land is looked at as far past it as elements are kept, so pieces built apart agree.
pub fn mark(
    elements: &mut [ProcessedElement],
    xzbbox: &XZBBox,
    scale: f64,
    part_groups: &PartGroups,
    eras: Option<&building_eras::EraIndex>,
    geo_at: impl Fn(i32, i32) -> (f64, f64),
) {
    drop_doubles(elements);
    yards::mark_dachas(elements, &geo_at);
    let pad = crate::one_world::CLIP_PAD_BLOCKS;
    let seen = XZBBox::rect_from_min_max(
        xzbbox.min_x() - pad,
        xzbbox.min_z() - pad,
        xzbbox.max_x() + pad,
        xzbbox.max_z() + pad,
    )
    .unwrap_or_else(|_| xzbbox.clone());
    let mask = |pick: &dyn Fn(&HashMap<String, String>) -> bool| {
        let mut mask = CoarseMask::new(&seen);
        landuse::area_spans(
            elements,
            &seen,
            |tags, _| pick(tags),
            |x0, x1, z| mask.set_span(x0, x1, z),
        );
        mask
    };
    let land = |values: &'static [&'static str]| {
        mask(&move |tags| tags.get("landuse").is_some_and(|v| values.contains(&&**v)))
    };
    let (fabric, lots) = fabric::Fabric::new(elements, &seen, scale, |tags| {
        levels_around::mapped_levels(tags)
            .or_else(|| parse_building_height_tag(tags).map(|h| (h / 3.3).round()))
    });
    let industrial = land(&["industrial", "port", "depot"]);
    let commercial = land(&["commercial", "retail"]);
    let farmland = land(&["farmyard"]);
    let dachas = mask(&|tags| tags.contains_key(yards::DACHAS));
    let residential = land(&["residential"]);

    let lanes = Lanes::new(elements);
    let ways = backs::Ways::new(elements, scale);

    let is_building = |e: &ProcessedElement| {
        let tags = e.tags();
        tags.contains_key("building") && !tags.contains_key("building:part") && !is_town_wall(tags)
    };

    type AtCell = (Option<u16>, (f64, f64), bool, String);
    let mut cells: FnvHashMap<(i32, i32), AtCell> = FnvHashMap::default();
    // The outline of a building in parts speaks for them all.
    let mut groups: FnvHashMap<u64, (f64, String)> = FnvHashMap::default();
    let mut marks: Vec<(usize, Vec<(&'static str, String)>)> = Vec::new();
    for parts in [false, true] {
        for (i, e) in elements.iter().enumerate() {
            let tags = e.tags();
            let is_part = tags.contains_key("building:part");
            if is_part != parts || !(is_part || is_building(e)) || is_underground_building(tags) {
                continue;
            }
            let group = part_groups
                .get(&e.id())
                .map(|&s| crate::osm_parser::group_key(s));
            if let Some((_, tag)) = group.filter(|_| is_part).and_then(|g| groups.get(&g)) {
                marks.push((i, vec![(TAG, tag.clone())]));
                continue;
            }
            let rings = levels_around::rings(e);
            let Some((x0, z0, x1, z1)) = extent(e) else {
                continue;
            };
            let (x, z) = (x0.midpoint(x1), z0.midpoint(z1));
            // A compressed map groups its houses by its own cells, not the real ones.
            let cell = match crate::mini_earth::on() {
                false => {
                    let (lat, lon) = geo_at(x, z);
                    style::cell(lat, lon)
                }
                true => (
                    x.div_euclid(MINI_CELL_BLOCKS),
                    z.div_euclid(MINI_CELL_BLOCKS),
                ),
            };
            // Asked at the middle of the cell, whichever building of it comes first.
            let (found, town, high_informal, land) = cells.entry(cell).or_insert_with(|| {
                let (lat, lon) = match crate::mini_earth::on() {
                    false => style::cell_middle(cell),
                    true => geo_at(
                        cell.0 * MINI_CELL_BLOCKS + MINI_CELL_BLOCKS / 2,
                        cell.1 * MINI_CELL_BLOCKS + MINI_CELL_BLOCKS / 2,
                    ),
                };
                let found = style::style_at(lat, lon);
                let high_informal = found.is_some_and(|f| {
                    let look = Regional::new(f, Place::Informal, Age::Unknown, Use::House, 0);
                    style::knows(f, Place::Informal)
                        && fabric::at_share(&look.counts(Field::SizeStoreys), 0.5) >= Some(5.0)
                });
                let land = crate::country::of_place(lat, lon).unwrap_or("");
                let town = style::town_distance(lat, lon);
                (found, town, high_informal, land.to_ascii_lowercase())
            });
            let (Some(found), town, high_informal) = (*found, *town, *high_informal) else {
                continue;
            };
            let area_m2 = covered(e) / (scale * scale);
            let levels = levels_around::mapped_levels(tags)
                .or_else(|| tags.get(levels_around::TAG)?.parse().ok())
                .or_else(|| parse_building_height_tag(tags).map(|h| (h / 3.3).round()));
            let kind = tags.get("building").map_or("yes", String::as_str);
            let (usage, untyped) = use_of(tags, area_m2, levels);
            let market = untyped && tags.get("amenity").is_some_and(|a| a == "marketplace");
            let own = lots.get(&i).copied();
            let around = fabric.around((x0, z0, x1, z1), own);
            let (old_core, maze) = lanes.around(x, z);
            let mut facts = Facts {
                usage,
                untyped,
                flats: matches!(untaken_type(kind, tags), "apartments" | "dormitory"),
                area_m2,
                levels,
                closed: own.map_or(0.0, |i| fabric.lots[i as usize].closed),
                town,
                industrial: industrial.contains(x, z),
                commercial: commercial.contains(x, z),
                farmland: farmland.contains(x, z) || dachas.contains(x, z),
                residential: residential.contains(x, z),
                knows_informal: style::knows(found, Place::Informal),
                high_informal,
                known: around.known(area_m2),
                around,
                old_core,
                maze,
            };
            // A villa is as large as a small block of flats, which stands among others.
            if untyped
                && usage == Use::Flats
                && area_m2 < 600.0
                && facts.closed < 0.4
                && !facts.high()
            {
                facts.usage = Use::House;
            }
            let usage = facts.usage;
            let today = !matches!(usage, Use::House | Use::Flats | Use::Farm)
                || ["building", "amenity", "tourism", "office", "shop"]
                    .iter()
                    .any(|k| {
                        tags.get(*k).is_some_and(|v| {
                            matches!(
                                v.as_str(),
                                "office"
                                    | "school"
                                    | "hospital"
                                    | "hotel"
                                    | "retail"
                                    | "commercial"
                                    | "university"
                                    | "college"
                                    | "kindergarten"
                            )
                        })
                    });
            // Large and late buildings of a quarter look like the town's, and stand as high as
            // the quarter's houses do.
            let court = rings.len() > 1;
            let middle = style::cell_middle(cell);
            let left = style::outside_quarter(found, middle, area_m2, levels, today, court);
            let quarter = left.map(|_| found);
            let found = left.unwrap_or(found);
            let place = facts.place();
            let seed = group.unwrap_or(e.id());
            let dated = mapped_age(tags, (x, z), area_m2, eras);
            let age = dated.unwrap_or_else(|| {
                // Neighbours were mostly built together.
                let alone = !element_rng(seed ^ 0x5E61_A6E0_0000_0001).random_bool(SAME_AGE_SHARE);
                let seed = if alone { seed } else { style::cell_seed(cell) };
                Regional::new(found, place, Age::Unknown, usage, seed).drawn_age()
            });
            let tag = format!(
                "{found} {} {} {} {land}",
                place as u8, age as u8, usage as u8
            );
            let look = Regional::new(found, place, age, usage, seed);
            // Rooms are sized in metres, and blocks shrink towards the poles.
            let north = (geo_at(x, z - 64).0 - geo_at(x, z + 64).0).abs() * 111_195.0 / 128.0;
            let north = crate::mini_earth::block_metres(north, scale);
            let block_cm = ((north * 100.0).round() as u32).clamp(40, 400);
            let mut set = vec![(TAG, tag.clone()), (BLOCK_CM, block_cm.to_string())];
            if reality::on() {
                set.push((reality::FACTS, facts.to_string()));
            }
            let open = !has_mapped_height(tags)
                && filled_cells(&rings) / (scale * scale) >= MIN_RISING_M2
                && may_rise_to_neighbours(kind, tags)
                && !landmark_neighbour(tags)
                && !lifted_off_the_ground(tags)
                && crate::models_3d::whole_footprint(tags).is_none()
                && !matches!(usage, Use::Hall | Use::Civic | Use::Farm);
            // Storeys mapped around tell more than the region.
            let around = tags
                .get(levels_around::TAG)
                .is_some_and(|l| l != levels_around::CLOSE);
            let quarter =
                quarter.filter(|_| levels.is_none() && !has_mapped_height(tags) && !is_part);
            // A back house takes nothing from the street before it. One mapped as a home is none.
            let home = matches!(
                kind,
                "house"
                    | "detached"
                    | "semidetached_house"
                    | "terrace"
                    | "apartments"
                    | "residential"
            );
            let behind = (open && !is_part && !market && !home)
                .then(|| ways.most_storeys(&fabric, (x0, z0, x1, z1), area_m2))
                .flatten();
            let most_behind = behind.unwrap_or(f64::MAX);
            if let Some(quarter) = quarter {
                let shares =
                    Regional::new(quarter, place, age, Use::House, seed).counts(Field::SizeStoreys);
                let draw = element_rng(seed ^ 0x57_0E15_0000_0002).random_range(0.0..1.0);
                let n = quarter_floors(&shares, today, draw).min(most_behind);
                set.push((levels_around::TAG, n.to_string()));
                set.push((CHOSEN, String::new()));
            } else if open && !around && !is_part {
                // A house for the cells it fills, however few lie inside its walls.
                let least = (MIN_RISING_M2 * scale * scale).ceil() as usize;
                let cells = rings.iter().map(|r| ring_inner_cells(r)).sum::<usize>();
                let cells = cells.max(least);
                let kind = if market { "supermarket" } else { kind };
                let base = infer_building_height(kind, tags, cells, scale, seed);
                if let InferredHeight::Levels(base) = base {
                    // Flats in the country are low, whatever an estate of a city has, and a block
                    // among the houses of a suburb is as high as those of an estate.
                    let among = match place {
                        _ if usage == Use::Flats && facts.country() => Place::Village,
                        Place::Suburb if usage == Use::Flats && facts.flats => Place::Estate,
                        _ => place,
                    };
                    // Slabs of one age are high, but here both type and age were only guessed.
                    let era = if untyped && usage == Use::Flats && dated.is_none() {
                        Age::Unknown
                    } else {
                        age
                    };
                    let shares =
                        Regional::new(found, among, era, usage, seed).counts(Field::SizeStoreys);
                    let width_m = width_blocks(&rings) / scale;
                    let most = facts.most_storeys(
                        place,
                        width_m,
                        fabric::at_share(&shares, facts.kit_share(place)).unwrap_or(base),
                        look.count(Field::SizeNarrowStoreys),
                    );
                    let draw = element_rng(seed ^ 0x57_0E15_0000_0001).random_range(0.0..1.0);
                    let median = |place| {
                        let look = Regional::new(found, place, age, Use::House, seed);
                        fabric::at_share(&look.counts(Field::SizeStoreys), 0.5).unwrap_or(2.0)
                    };
                    // A market hall is as low as a supermarket, whatever stands round it.
                    let n = if market {
                        base
                    } else {
                        facts.storeys(place, base, &shares, most, draw)
                    };
                    let n = n.min(facts.slim(place, width_m)).min(facts.small_house(
                        place,
                        median(Place::Suburb),
                        median(place),
                    ));
                    let n = n.min(most_behind);
                    set.push((levels_around::TAG, n.to_string()));
                    set.push((CHOSEN, String::new()));
                }
            } else if let Some(most) = behind {
                let n = tags[levels_around::TAG].parse().unwrap_or(most);
                set.push((levels_around::TAG, most.min(n).to_string()));
                set.push((CHOSEN, String::new()));
            }
            if let Some(n) = look.count(Field::SizeStoreyHeight).filter(|_| !is_part) {
                set.push((STOREY, n.to_string()));
            }
            marks.push((i, set));
            if let Some(g) = group.filter(|_| !is_part) {
                let best = groups.entry(g).or_insert((area_m2, tag.clone()));
                if area_m2 > best.0 {
                    *best = (area_m2, tag);
                }
            }
        }
    }
    let mut counts: std::collections::BTreeMap<(&str, u8), usize> = Default::default();
    for (i, set) in marks {
        let tags = match &mut elements[i] {
            ProcessedElement::Way(w) => &mut w.tags,
            ProcessedElement::Relation(r) => &mut r.tags,
            ProcessedElement::Node(_) => continue,
        };
        tags.extend(set.into_iter().map(|(k, v)| (k.to_string(), v)));
        if let Some((id, look)) = tags[TAG].split_once(' ') {
            let place = look.as_bytes()[0] - b'0';
            let id = id.parse().map_or("", style::style_name);
            *counts.entry((id, place)).or_default() += 1;
        }
    }
    for ((id, place), n) in counts {
        println!(
            "Regional style {id}: {n} buildings in {}",
            PLACES[usize::from(place)]
        );
    }
}

/// Floors of a large or late building among the houses of a quarter: one of the quarter's own
/// heights, a floor more for a school or an office, four at the most.
fn quarter_floors(shares: &[(f64, f64)], today: bool, draw: f64) -> f64 {
    let usual = fabric::at_share(shares, draw).unwrap_or(1.0);
    (usual + f64::from(u8::from(today))).clamp(1.0, 4.0)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_large_building_in_a_quarter_stands_as_high_as_its_houses() {
        let hutong = [(1.0, 92.0), (2.0, 8.0)];
        assert_eq!(super::quarter_floors(&hutong, false, 0.5), 1.0);
        assert_eq!(super::quarter_floors(&hutong, true, 0.5), 2.0);
        assert_eq!(super::quarter_floors(&[(6.0, 100.0)], true, 0.5), 4.0);
    }

    use super::*;

    fn house(id: u64, (x, z): (i32, i32), side: i32, tags: &[(&str, &str)]) -> ProcessedElement {
        let node = |i: u64, x, z| ProcessedNode {
            id: id * 10 + i,
            tags: Default::default(),
            x,
            z,
        };
        ProcessedElement::Way(ProcessedWay {
            id,
            nodes: vec![
                node(0, x, z),
                node(1, x + side, z),
                node(2, x + side, z + side),
                node(3, x, z + side),
                node(0, x, z),
            ],
            tags: tags.iter().map(|&(k, v)| (k.into(), v.into())).collect(),
        })
    }

    /// Blocks laid on the map round Bucharest, a metre each.
    fn bucharest(x: i32, z: i32) -> (f64, f64) {
        (
            44.43 - f64::from(z) / 111_320.0,
            26.10 + f64::from(x) / 79_500.0,
        )
    }

    fn marked(
        mut elements: Vec<ProcessedElement>,
        bbox: (i32, i32, i32, i32),
    ) -> Vec<ProcessedElement> {
        let bbox = XZBBox::rect_from_min_max(bbox.0, bbox.1, bbox.2, bbox.3).unwrap();
        mark(
            &mut elements,
            &bbox,
            1.0,
            &PartGroups::default(),
            None,
            bucharest,
        );
        elements
    }

    fn look(e: &ProcessedElement) -> Regional {
        of(e.tags(), e.id()).unwrap()
    }

    #[test]
    fn a_house_round_a_court_is_as_large_as_its_wings_and_a_town_wall_is_no_house() {
        let court = |tags: &[(&str, &str)], side: i32, wing: i32| {
            let ring = |id, at, side| match house(id, (at, at), side, &[]) {
                ProcessedElement::Way(w) => std::sync::Arc::new(w),
                _ => unreachable!(),
            };
            let member = |role, way| crate::osm_parser::ProcessedMember { role, way };
            ProcessedElement::Relation(crate::osm_parser::ProcessedRelation {
                id: 77,
                tags: tags.iter().map(|&(k, v)| (k.into(), v.into())).collect(),
                members: vec![
                    member(ProcessedMemberRole::Outer, ring(1, 0, side)),
                    member(ProcessedMemberRole::Inner, ring(2, wing, side - 2 * wing)),
                ],
            })
        };
        let yes = [("building", "yes")];
        assert_eq!(covered(&court(&yes, 36, 6)), 720.0);
        // A yard of 36 metres is no hall.
        let town = marked(vec![court(&yes, 36, 6)], (-300, -300, 300, 300));
        assert_ne!(look(&town[0]).usage, Use::Hall);
        let wall = [("building", "yes"), ("historic", "citywalls")];
        let town = marked(
            vec![court(&wall, 200, 6), house(9, (80, 80), 10, &yes)],
            (-300, -300, 300, 300),
        );
        assert!(of(town[0].tags(), 77).is_none());
        assert_eq!(look(&town[1]).usage, Use::House);
    }

    /// Dense rows of houses: a job that ends 32 blocks past a house says the same of it as one
    /// that sees the whole town.
    #[test]
    fn both_sides_of_a_seam_see_the_same_town() {
        let town = || -> Vec<ProcessedElement> {
            (0..24 * 24)
                .map(|i| {
                    let at = ((i / 24 - 12) * 14 - 5, (i % 24 - 12) * 14);
                    house(i as u64 + 1, at, 10, &[("building", "yes")])
                })
                .collect()
        };
        let whole = marked(town(), (-300, -300, 300, 300));
        let west = marked(town(), (-300, -300, 31, 300));
        let east = marked(town(), (-32, -300, 300, 300));
        let mut seen = 0;
        for ((whole, west), east) in whole.iter().zip(&west).zip(&east) {
            let ProcessedElement::Way(way) = whole else {
                unreachable!()
            };
            let x = way.nodes[0].x;
            for (part, builds) in [(west, x < 0), (east, x + 10 >= 0)] {
                if builds {
                    assert_eq!(whole.tags(), part.tags(), "house at {x}");
                    seen += 1;
                }
            }
        }
        assert!(seen > 24 * 24, "{seen}");
    }

    /// A cell on a border between two styles does not go by the building met first.
    #[test]
    fn the_order_of_the_map_changes_nothing() {
        // The Danube's bank, where the example kit's plain ends.
        let border = |x: i32, z: i32| {
            (
                44.0 - f64::from(z) / 111_320.0,
                25.0 + f64::from(x) / 79_500.0,
            )
        };
        let mark_all = |mut elements: Vec<ProcessedElement>| {
            let bbox = XZBBox::rect_from_min_max(-200, -1000, 2600, 1000).unwrap();
            mark(
                &mut elements,
                &bbox,
                1.0,
                &PartGroups::default(),
                None,
                border,
            );
            elements
        };
        let town = || -> Vec<ProcessedElement> {
            (0..60 * 40)
                .map(|i| {
                    let at = (i / 40 * 40, (i % 40 - 20) * 40);
                    house(i as u64 + 1, at, 10, &[("building", "house")])
                })
                .collect()
        };
        let forth = mark_all(town());
        let mut back = town();
        back.reverse();
        let mut back = mark_all(back);
        back.reverse();
        let mut styles = std::collections::BTreeSet::new();
        for (a, b) in forth.iter().zip(&back) {
            assert_eq!(a.tags().get(TAG), b.tags().get(TAG), "building {}", a.id());
            styles.extend(a.tags().get(TAG).and_then(|t| t.split(' ').next()));
        }
        assert!(styles.len() > 1, "no border here: {styles:?}");
    }

    #[test]
    fn a_building_keeps_what_the_map_says() {
        let e = marked(
            vec![
                house(1, (0, 0), 10, &[("building", "house")]),
                house(
                    2,
                    (40, 0),
                    10,
                    &[
                        ("building", "house"),
                        ("building:levels", "7"),
                        ("start_date", "1931"),
                    ],
                ),
                house(3, (80, 0), 20, &[("building", "industrial")]),
                house(4, (120, 0), 10, &[("highway", "footway")]),
                house(5, (160, 0), 20, &[("building", "apartments")]),
            ],
            (-100, -100, 300, 100),
        );
        // The seven storeys across the garden lift it, but no small house above three.
        let low: i32 = e[0].tags()[levels_around::TAG].parse().unwrap();
        assert!((1..=3).contains(&low), "{low}");
        assert!(!e[1].tags().contains_key(levels_around::TAG));
        assert_eq!(look(&e[1]).age, Age::To1945);
        assert_eq!(look(&e[2]).place, Place::Industrial);
        assert!(!e[2].tags().contains_key(levels_around::TAG));
        assert!(!e[3].tags().contains_key(TAG));
        let flats: i32 = e[4].tags()[levels_around::TAG].parse().unwrap();
        assert!(flats >= 3, "{flats}");
        assert!(
            of(&HashMap::new(), 1).is_none(),
            "nothing without the option"
        );
    }

    #[test]
    fn a_small_house_has_the_storeys_of_the_kit() {
        // 36 square metres on 49 cells are a house to the generator, 25 on 36 a hut.
        let small = house(1, (0, 0), 5, &[("building", "yes")]);
        let rings = levels_around::rings(&small);
        assert_eq!(filled_cells(&rings), 36.0);
        let homes = (0..40).map(|i| house(i + 1, (i as i32 * 9, 0), 6, &[("building", "yes")]));
        for e in marked(homes.collect(), (-100, -100, 500, 100)) {
            assert!(matches!(e.tags()[levels_around::TAG].as_str(), "1" | "2"));
        }
    }

    /// `closed` for the building itself and those around it, `town` in radii of 9 km.
    fn facts(usage: Use, area_m2: f64, closed: f64, built: f64, town: f64) -> Facts {
        Facts {
            usage,
            untyped: false,
            flats: usage == Use::Flats,
            area_m2,
            levels: None,
            closed,
            town: (town, town * 9.0),
            industrial: false,
            commercial: false,
            farmland: false,
            residential: false,
            knows_informal: false,
            high_informal: false,
            around: Around {
                built,
                lots: 20,
                closed,
                ..Default::default()
            },
            old_core: false,
            maze: false,
            known: Vec::new(),
        }
    }

    #[test]
    fn stone_lanes_and_walls_make_an_old_core() {
        let way = |id: u64, z, slope, tags: &[(&str, &str)]| {
            let node = |x, z| ProcessedNode {
                id: id * 10 + x as u64,
                tags: Default::default(),
                x,
                z,
            };
            ProcessedElement::Way(ProcessedWay {
                id,
                nodes: vec![node(0, z), node(100, z + slope)],
                tags: tags
                    .iter()
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect(),
            })
        };
        let lane = |z, slope, surface| {
            let tags = [("highway", "residential"), ("surface", surface)];
            way(z as u64, z, slope, &tags)
        };
        let core = |ways: &[ProcessedElement]| Lanes::new(ways).around(50, 10).0;
        assert!(core(&[lane(5, 0, "sett"), lane(20, 41, "asphalt")]));
        let planned = [lane(5, 0, "sett"), lane(60, 0, "asphalt")];
        assert!(!core(&planned), "Lodz: one paved street among wide blocks");
        let plain = [
            lane(5, 0, "sett"),
            lane(20, 41, "asphalt"),
            lane(30, 0, "asphalt"),
            lane(40, 41, "asphalt"),
        ];
        assert!(!core(&plain));
        let wall = way(6, 50, 0, &[("barrier", "city_wall")]);
        assert!(core(&[&plain[..], &[wall]].concat()));

        // One radius off the middle, as Brasov is, with houses of two to three storeys.
        let mut house = facts(Use::House, 160.0, 0.5, 0.55, 0.5);
        assert_eq!(house.place(), Place::InnerCity);
        house.old_core = true;
        assert_eq!(house.place(), Place::OldTown);
        house.known = vec![(5.0, 0.5), (6.0, 0.5)];
        assert_eq!(house.place(), Place::InnerCity, "Berlin has setts as well");
    }

    #[test]
    fn a_small_house_in_town_stays_low_but_in_a_row_of_taller_ones() {
        let mut small = facts(Use::House, 90.0, 0.1, 0.4, 0.3);
        assert_eq!(small.small_house(Place::InnerCity, 1.0, 3.0), 2.0);
        small.around.levels = vec![(20.0, 900.0, 8.0), (30.0, 700.0, 5.0)];
        assert_eq!(small.small_house(Place::InnerCity, 1.0, 3.0), 2.0);
        small.around.levels.push((25.0, 100.0, 9.0));
        small.around.levels.push((9.0, 100.0, 3.0));
        assert_eq!(small.small_house(Place::InnerCity, 1.0, 3.0), 2.0);
        small.around.levels.push((12.0, 100.0, 4.0));
        assert_eq!(small.small_house(Place::InnerCity, 1.0, 3.0), f64::MAX);
        small.around.levels.clear();
        small.closed = 0.6;
        small.around.closed = 0.6;
        small.around.area_m2 = 220.0;
        assert_eq!(small.small_house(Place::InnerCity, 1.0, 3.0), f64::MAX);
        let lima = facts(Use::House, 90.0, 0.1, 0.4, 0.3);
        assert_eq!(lima.small_house(Place::InnerCity, 2.0, 3.0), f64::MAX);
        let slab = facts(Use::House, 400.0, 0.1, 0.4, 0.3);
        assert_eq!(slab.small_house(Place::InnerCity, 1.0, 3.0), f64::MAX);
    }

    /// Iasi drew ten storeys for houses of 8 by 8 metres.
    #[test]
    fn no_small_house_becomes_a_tower() {
        let house = |area| facts(Use::House, area, 0.1, 0.45, 0.1);
        for place in [
            Place::OldTown,
            Place::InnerCity,
            Place::Suburb,
            Place::Village,
        ] {
            assert_eq!(house(64.0).most_storeys(place, 8.0, 7.0, None), 3.0);
        }
        let old = house(180.0);
        assert_eq!(old.most_storeys(Place::Village, 11.0, 7.0, None), 3.0);
        // A town house in a row, a tube house where the kit knows them, a block of flats.
        let row = facts(Use::House, 90.0, 0.5, 0.45, 0.1);
        assert_eq!(row.most_storeys(Place::InnerCity, 6.0, 5.0, None), 5.0);
        assert_eq!(row.most_storeys(Place::InnerCity, 6.0, 5.0, Some(8)), 8.0);
        let block = facts(Use::Flats, 700.0, 0.0, 0.2, 0.6);
        let on = |width, narrow| block.most_storeys(Place::Estate, width, 5.0, narrow);
        assert_eq!(on(40.0, None), 12.0, "a tower the map gives no height");
        assert_eq!(on(11.0, None), 11.0, "a slab, not a house");
        assert_eq!(on(13.0, Some(3)), 12.0, "not a narrow one");

        // Towers mapped all round do not lift the houses between them, but the flats.
        let towers = vec![(9.0, 1.0); 5];
        let shares = [(1.0, 30.0), (2.0, 60.0), (3.0, 10.0)];
        let house = Facts {
            known: towers.clone(),
            ..house(100.0)
        };
        let flats = Facts {
            known: towers,
            ..facts(Use::Flats, 500.0, 0.0, 0.2, 0.6)
        };
        let unknown = Facts {
            untyped: true,
            known: flats.known.clone(),
            ..facts(Use::House, 280.0, 0.1, 0.4, 0.1)
        };
        for draw in [0.0, 0.5, 1.0] {
            assert!(house.storeys(Place::Suburb, 2.0, &shares, 3.0, draw) <= 3.0);
            assert_eq!(flats.storeys(Place::Estate, 5.0, &shares, 8.0, draw), 9.0);
            // Nor what nobody described, as in the old centre of Bucharest.
            assert!(unknown.storeys(Place::OldTown, 3.0, &shares, 8.0, draw) <= 4.0);
        }
    }

    /// Agouza in Cairo: no storeys mapped nearby, 5 to 12 in the kit, five to seven in the street.
    #[test]
    fn a_street_nobody_mapped_is_no_row_of_towers() {
        let shares = [
            (5.0, 15.0),
            (6.0, 15.0),
            (7.0, 15.0),
            (8.0, 20.0),
            (9.0, 10.0),
            (10.0, 15.0),
            (12.0, 10.0),
        ];
        let house = Facts {
            untyped: true,
            high_informal: true,
            ..facts(Use::House, 200.0, 0.3, 0.4, 0.2)
        };
        let drawn: Vec<f64> = (0..=20)
            .map(|i| house.storeys(Place::InnerCity, 3.0, &shares, 12.0, f64::from(i) / 20.0))
            .collect();
        assert_eq!(drawn[9], 6.0, "{drawn:?}");
        assert!(drawn[0] == 5.0 && drawn[20] >= 8.0, "{drawn:?}");
    }

    #[test]
    fn flats_stay_low_in_the_country_and_slim_ones_among_old_houses() {
        let shares = [(3.0, 35.0), (4.0, 45.0), (5.0, 20.0)];
        let flats = |town| facts(Use::Flats, 600.0, 0.0, 0.15, town);
        for draw in [0.0, 0.5, 1.0] {
            let n = flats(8.0).storeys(Place::Estate, 6.0, &shares, 12.0, draw);
            assert!((2.0..=4.0).contains(&n), "{n}");
        }
        let town = [(5.0, 50.0), (6.0, 50.0)];
        assert_eq!(
            flats(0.6).storeys(Place::Estate, 6.0, &town, 12.0, 1.0),
            6.0
        );
        // One mapped height nearby is no evidence, two are.
        let mut known = flats(8.0);
        known.known = vec![(8.0, 1.0); 2];
        assert_eq!(known.storeys(Place::Estate, 4.0, &shares, 12.0, 0.5), 8.0);

        let tower = facts(Use::Flats, 180.0, 0.2, 0.4, 0.1);
        assert_eq!(tower.slim(Place::OldTown, 8.2), 5.0);
        assert_eq!(tower.slim(Place::Estate, 8.2), f64::MAX);
        let row = facts(Use::Flats, 180.0, 0.6, 0.4, 0.1);
        assert_eq!(row.slim(Place::OldTown, 8.2), f64::MAX);
    }

    /// The nearer and more alike neighbour counts for more, and where none is mapped a kit
    /// stays at what is usual in it.
    #[test]
    fn storeys_go_by_the_neighbours() {
        let around = Around {
            levels: vec![(15.0, 110.0, 2.0), (20.0, 90.0, 2.0), (45.0, 900.0, 10.0)],
            ..Default::default()
        };
        let shares = [(3.0, 40.0), (4.0, 40.0), (12.0, 20.0)];
        let mut house = facts(Use::House, 200.0, 0.0, 0.3, 0.6);
        house.known = around.known(100.0);
        assert_eq!(house.usual(), Some(2.0));
        assert_eq!(house.storeys(Place::Suburb, 2.0, &shares, 5.0, 0.5), 2.0);
        house.known = around.known(900.0);
        assert_eq!(house.usual(), None, "one far neighbour tells nothing");
        house.known.clear();
        for draw in [0.0, 0.5, 1.0] {
            let n = house.storeys(Place::InnerCity, 2.0, &shares, 8.0, draw);
            assert!((3.0..=4.0).contains(&n), "{n}");
        }
    }

    /// Drumul Taberei: a block without storeys on the map among the kit's five to eleven, one
    /// mapped neighbour of five. Viscri: a long house where nine of ten have one floor.
    #[test]
    fn the_size_of_an_outline_does_not_overrule_the_kit() {
        let shares = [(4.0, 5.0), (5.0, 35.0), (9.0, 20.0), (11.0, 40.0)];
        let mut block = facts(Use::Flats, 265.0, 0.0, 0.2, 0.4);
        block.flats = true;
        block.known = vec![(5.0, 0.2)];
        let most = block.most_storeys(Place::Estate, 13.0, 9.0, None);
        assert_eq!(most, 12.0);
        for draw in [0.0, 0.5, 1.0] {
            let n = block.storeys(Place::Estate, 3.0, &shares, most, draw);
            assert!((5.0..=11.0).contains(&n), "{n}");
        }
        let village = [(1.0, 94.0), (2.0, 6.0)];
        let mut long = facts(Use::House, 478.0, 0.0, 0.15, 8.0);
        long.untyped = true;
        assert_eq!(long.storeys(Place::Village, 3.0, &village, 3.0, 1.0), 1.0);
    }

    #[test]
    fn small_flats_are_flats_and_a_market_is_a_shop() {
        let tags = |list: &[(&str, &str)]| -> HashMap<String, String> {
            list.iter().map(|&(k, v)| (k.into(), v.into())).collect()
        };
        let flats = tags(&[("building", "apartments")]);
        assert_eq!(use_of(&flats, 196.0, None), (Use::Flats, false));
        assert_eq!(use_of(&flats, 80.0, None), (Use::House, false));
        let hall = tags(&[("building", "yes"), ("amenity", "marketplace")]);
        assert_eq!(use_of(&hall, 710.0, None), (Use::Shop, true));

        // Slabs of four storeys on two sides do not lift the market.
        let square = [("building", "yes"), ("amenity", "marketplace")];
        let slab = [("building", "apartments"), ("building:levels", "4")];
        let e = marked(
            vec![
                house(1, (100, 100), 27, &square),
                house(2, (140, 100), 20, &slab),
                house(3, (100, 140), 20, &slab),
            ],
            (0, 0, 300, 300),
        );
        let n: f64 = e[0].tags()[levels_around::TAG].parse().unwrap();
        assert!(n <= 2.0, "{n}");
    }

    #[test]
    fn the_narrow_side_of_an_outline() {
        let ring = |points: &[(i32, i32)]| -> Vec<ProcessedNode> {
            let node = |&(x, z): &(i32, i32)| ProcessedNode {
                id: 0,
                tags: Default::default(),
                x,
                z,
            };
            points.iter().map(node).collect()
        };
        let slab = ring(&[(0, 0), (40, 30), (34, 38), (-6, 8), (0, 0)]);
        let width = width_blocks(&[&slab]);
        assert!((width - 10.0).abs() < 0.2, "{width}");
        assert_eq!(width_blocks(&[]), 0.0);
    }

    #[test]
    fn places_follow_the_land_around() {
        use Place as P;
        for (f, place) in [
            (facts(Use::Flats, 700.0, 0.0, 0.2, 0.6), P::Estate),
            (facts(Use::Flats, 700.0, 0.6, 0.5, 0.6), P::InnerCity),
            // The middle of Athens: nothing but the distance speaks for an old town.
            (facts(Use::House, 150.0, 0.6, 0.6, 0.05), P::InnerCity),
            (facts(Use::House, 120.0, 0.0, 0.15, 0.7), P::Suburb),
            // Voluntari: villas close together at the edge of Bucharest.
            (facts(Use::House, 82.0, 0.34, 0.30, 0.98), P::Suburb),
            (facts(Use::House, 82.0, 0.43, 0.38, 0.98), P::Suburb),
            (facts(Use::House, 120.0, 0.0, 0.15, 6.0), P::Village),
            (facts(Use::House, 90.0, 0.6, 0.55, 4.0), P::OldTown),
            (facts(Use::Office, 3000.0, 0.0, 0.3, 0.3), P::Business),
            (facts(Use::Hall, 3000.0, 0.0, 0.3, 0.9), P::Industrial),
            (facts(Use::Farm, 300.0, 0.0, 0.3, 0.9), P::Village),
        ] {
            let what = f.to_string();
            assert_eq!(f.place(), place, "{what}");
        }
        // Thessaloniki: the nearest middle on our list is far off, but streets are high.
        let mut high = facts(Use::House, 90.0, 0.6, 0.55, 4.0);
        high.known = vec![(8.0, 0.5), (8.0, 0.5)];
        assert_eq!(high.place(), P::InnerCity);
        // Old Delhi: a maze of tiny plots, up to two kilometres from the middle.
        let mut far = facts(Use::House, 60.0, 0.6, 0.6, 0.15);
        far.maze = true;
        assert_eq!(far.place(), P::OldTown);
        far.town.1 = 3.0;
        assert_eq!(far.place(), P::InnerCity);
        let mut shack = facts(Use::House, 30.0, 0.6, 0.6, 0.6);
        shack.untyped = true;
        assert_ne!(shack.place(), P::Informal);
        shack.knows_informal = true;
        assert_eq!(shack.place(), P::Informal);
        // Ard El Lewa in Cairo: few of its houses are mapped.
        let mut brick = facts(Use::House, 79.0, 0.26, 0.17, 0.35);
        brick.untyped = true;
        brick.around.area_m2 = 74.0;
        assert_eq!(brick.place(), P::Suburb);
        brick.high_informal = true;
        assert_eq!(brick.place(), P::Informal);
        assert_eq!(brick.most_storeys(P::Informal, 8.0, 6.0, None), 6.0);
    }

    /// Two pieces of a One World, each seeing 96 blocks past its own land, agree on the
    /// buildings along their border.
    #[test]
    fn pieces_built_apart_agree() {
        let town: Vec<ProcessedElement> = (0..40)
            .flat_map(|i| (0..12).map(move |j| (i, j)))
            .map(|(i, j)| {
                let id = 1 + i as u64 * 100 + j as u64;
                house(
                    id,
                    (i * 14, j * 17),
                    6 + (i * 7 + j * 5) % 8,
                    &[("building", "yes")],
                )
            })
            .collect();
        let west = marked(town.clone(), (-600, -100, 256 + 96, 300));
        let east = marked(town, (256 - 96, -100, 900, 300));
        let mut seen = 0;
        for (a, b) in west.iter().zip(&east) {
            let ProcessedElement::Way(w) = a else {
                continue;
            };
            if (236..276).contains(&w.nodes[0].x) {
                assert_eq!(a.tags(), b.tags());
                seen += 1;
            }
        }
        assert!(seen > 20);
    }

    #[test]
    fn parts_share_the_look_of_their_outline() {
        let mut elements = vec![
            house(
                5,
                (0, 0),
                30,
                &[("building", "yes"), ("building:levels", "5")],
            ),
            house(
                6,
                (0, 0),
                6,
                &[("building:part", "yes"), ("building:levels", "7")],
            ),
        ];
        let bbox = XZBBox::rect_from_min_max(-100, -100, 100, 100).unwrap();
        let groups: PartGroups = [(5, 5), (6, 5)].into_iter().collect();
        mark(&mut elements, &bbox, 1.0, &groups, None, bucharest);
        assert_eq!(elements[0].tags()[TAG], elements[1].tags()[TAG]);
    }
}
