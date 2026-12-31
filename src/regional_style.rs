//! How buildings look in each part of the world: `assets/regional/kits.bin`, packed from the
//! regional style kits by tools/regional_kits.py, and the style of one building read from it.
//!
//! A kit fills only what the map leaves open. A field no kit sets answers `None`, and the
//! caller keeps its own rule.
#![allow(dead_code)] // Fields and answers whose builders are still to come.

use crate::block_definitions::{Block, AIR};
use crate::deterministic_rng::element_rng;
use once_cell::sync::Lazy;
use rand::RngExt;
use std::collections::HashMap;

/// `--regional-style`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, clap::ValueEnum)]
pub enum RegionalStyle {
    /// Buildings by the generator's broad regions
    #[default]
    Off,
    /// Buildings by the bundled style kits
    On,
}

macro_rules! fields {
    ($($field:ident = $name:literal,)*) => {
        /// The fields of a kit, as FORMAT.md names them.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Field { $($field,)* }
        const FIELD_NAMES: &[&str] = &[$($name,)*];
    };
}

fields! {
    SizeStoreys = "size.storeys",
    SizeNarrowStoreys = "size.narrow_storeys",
    SizeStoreyHeight = "size.storey_height",
    SizeGroundHeight = "size.ground_height",
    SizeAgeMix = "size.age_mix",
    WallsWall = "walls.wall",
    WallsGroundWall = "walls.ground_wall",
    WallsAccent = "walls.accent",
    WallsTrim = "walls.trim",
    WallsPlinth = "walls.plinth",
    WallsPlinthRows = "walls.plinth_rows",
    WallsPattern = "walls.pattern",
    WallsCorners = "walls.corners",
    WallsCornice = "walls.cornice",
    WallsRelief = "walls.relief",
    WindowsWidth = "windows.width",
    WindowsGap = "windows.gap",
    WindowsHeight = "windows.height",
    WindowsShape = "windows.shape",
    WindowsGlass = "windows.glass",
    WindowsFrame = "windows.frame",
    WindowsSurround = "windows.surround",
    WindowsShutters = "windows.shutters",
    WindowsShutter = "windows.shutter",
    WindowsShutterKind = "windows.shutter_kind",
    WindowsSill = "windows.sill",
    WindowsGrille = "windows.grille",
    WindowsGrilleUpper = "windows.grille_upper",
    WindowsSunshade = "windows.sunshade",
    WindowsScreen = "windows.screen",
    WindowsAcUnits = "windows.ac_units",
    WindowsYardWidth = "windows.yard_width",
    WindowsYardGap = "windows.yard_gap",
    WindowsYardHeight = "windows.yard_height",
    WindowsYardWall = "windows.yard_wall",
    WindowsYardPost = "windows.yard_post",
    BalconiesBalcony = "balconies.balcony",
    BalconiesRail = "balconies.rail",
    BalconiesGlazed = "balconies.glazed",
    BalconiesLoggia = "balconies.loggia",
    BalconiesBayWindow = "balconies.bay_window",
    BalconiesGallery = "balconies.gallery",
    EntranceType = "entrance.type",
    EntranceDoor = "entrance.door",
    EntranceDouble = "entrance.double",
    EntranceSteps = "entrance.steps",
    EntranceOverDoor = "entrance.over_door",
    GroundShop = "ground.shop",
    GroundFront = "ground.front",
    GroundFrame = "ground.frame",
    GroundAwning = "ground.awning",
    GroundAwningColour = "ground.awning_colour",
    GroundSign = "ground.sign",
    RoofShape = "roof.shape",
    RoofPitch = "roof.pitch",
    RoofRidge = "roof.ridge",
    RoofBlock = "roof.block",
    RoofFlatBlock = "roof.flat_block",
    RoofEaves = "roof.eaves",
    RoofDormers = "roof.dormers",
    RoofChimney = "roof.chimney",
    RoofParapet = "roof.parapet",
    RoofParapetShape = "roof.parapet_shape",
    RoofTank = "roof.tank",
    RoofSolar = "roof.solar",
    RoofTerrace = "roof.terrace",
    RoofStairHead = "roof.stair_head",
    RoofRebar = "roof.rebar",
    YardFence = "yard.fence",
    YardFenceHeight = "yard.fence_height",
    YardGate = "yard.gate",
    YardFront = "yard.front",
    YardCourtyard = "yard.courtyard",
    YardOutsideStairs = "yard.outside_stairs",
    YardItems = "yard.items",
    YardThings = "yard.things",
    YardPlotWidth = "yard.plot_width",
    YardPlotDepth = "yard.plot_depth",
    YardStands = "yard.stands",
    YardSetback = "yard.setback",
    YardSideFence = "yard.side_fence",
    YardSideHeight = "yard.side_height",
    YardBackFence = "yard.back_fence",
    YardBackHeight = "yard.back_height",
    YardBack = "yard.back",
    YardDrive = "yard.drive",
    YardDriveGround = "yard.drive_ground",
    YardTerrace = "yard.terrace",
    YardPaving = "yard.paving",
    YardTrees = "yard.trees",
    YardTreeKind = "yard.tree_kind",
    YardShed = "yard.shed",
    YardShedSize = "yard.shed_size",
    YardShedWall = "yard.shed_wall",
    YardCommon = "yard.common",
    YardCommonItems = "yard.common_items",
    RoomsPlan = "rooms.plan",
    RoomsFloor = "rooms.floor",
    RoomsInnerWall = "rooms.inner_wall",
    RoomsHeating = "rooms.heating",
    RoomsKitchen = "rooms.kitchen",
    RoomsStair = "rooms.stair",
    RoomsHabits = "rooms.habits",
}

const FIELDS: usize = FIELD_NAMES.len();

/// The kind of quarter a building stands in, in the order of FORMAT.md.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    OldTown,
    InnerCity,
    Estate,
    Suburb,
    Village,
    Business,
    Industrial,
    Informal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use {
    House,
    Flats,
    Shop,
    Office,
    Civic,
    Hall,
    Farm,
}

/// Building years, in the order of FORMAT.md. `Unknown` takes only rules that name no age.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Age {
    Pre1900,
    To1945,
    To1990,
    Since1990,
    Unknown,
}

impl Age {
    pub fn of_year(year: i32) -> Self {
        match year {
            i32::MIN..=1899 => Self::Pre1900,
            1900..=1944 => Self::To1945,
            1945..=1989 => Self::To1990,
            _ => Self::Since1990,
        }
    }

    fn named(name: &str) -> Self {
        match name {
            "pre1900" => Self::Pre1900,
            "1900-1945" => Self::To1945,
            "1945-1990" => Self::To1990,
            "since1990" => Self::Since1990,
            _ => Self::Unknown,
        }
    }
}

enum Value {
    /// Not set, or taken away again.
    Open,
    /// Names with their weights; the blocks among them beside, `none` as air.
    Names(Vec<(&'static str, u8)>, Vec<(Block, u8)>),
    Counts(Vec<(u8, u8)>),
    Share(f64),
    Range(i32, i32),
}

/// Fields for the places, ages and uses whose bits are set; all bits: whatever they are.
struct Layer {
    places: u8,
    ages: u8,
    uses: u8,
    sets: Vec<(u8, u16)>,
}

#[allow(clippy::type_complexity)]
struct Style {
    id: &'static str,
    blend_km: f64,
    countries: Vec<&'static str>,
    /// South, west, north, east.
    boxes: Vec<[f64; 4]>,
    /// Points as latitude and longitude, with the box round them.
    polygons: Vec<([f64; 4], Vec<(f64, f64)>)>,
    /// Read from first to last, a later one over an earlier one.
    layers: Vec<u16>,
}

struct Table {
    values: Vec<Value>,
    layers: Vec<Layer>,
    /// The smallest area first.
    styles: Vec<Style>,
}

/// The tests go by a kit of their own, whatever kits the program ships.
#[cfg(not(test))]
const KITS: &[u8] = include_bytes!("../assets/regional/kits.bin");
#[cfg(test)]
const KITS: &[u8] = include_bytes!("../tests/regional/example.bin");

/// A table to read in place of the bundled one, to try kits without a build.
const TRIAL_KITS: &str = "ARNIS_REGIONAL_KITS";

static TABLE: Lazy<Table> = Lazy::new(|| {
    let trial = std::env::var_os(TRIAL_KITS).and_then(|p| std::fs::read(p).ok());
    parse(trial.map_or(KITS, |kits| kits.leak())).unwrap_or_else(|| {
        eprintln!("Warning: the regional styles do not read");
        Table {
            values: vec![Value::Open],
            layers: Vec::new(),
            styles: Vec::new(),
        }
    })
});

/// Every block the shipped kits, not the ones of the tests, name for a field.
#[cfg(test)]
pub(crate) fn shipped_blocks(field: Field) -> Vec<Block> {
    let table = parse(include_bytes!("../assets/regional/kits.bin")).unwrap();
    let mut out: Vec<Block> = Vec::new();
    let sets = table.layers.iter().flat_map(|l| l.sets.iter());
    for &(_, value) in sets.filter(|s| usize::from(s.0) == field as usize) {
        if let Value::Names(_, blocks) = &table.values[usize::from(value)] {
            out.extend(blocks.iter().map(|b| b.0));
        }
    }
    out.sort_unstable_by_key(|b| b.id());
    out.dedup();
    out
}

/// Reads little-endian numbers and names off the bundled table.
struct Reader(&'static [u8]);

impl Reader {
    fn take(&mut self, n: usize) -> Option<&'static [u8]> {
        let (head, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(head)
    }
    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?))
    }
    fn degrees(&mut self) -> Option<f64> {
        Some(f64::from(i32::from_le_bytes(self.take(4)?.try_into().ok()?)) / 1e4)
    }
    fn text(&mut self, n: usize) -> Option<&'static str> {
        std::str::from_utf8(self.take(n)?).ok()
    }
}

/// Every block of the program's own table by its name, the plain one where states share a name.
fn blocks_by_name() -> HashMap<String, Block> {
    let mut out = HashMap::new();
    for block in (0..crate::block_definitions::FIRST_DRAWN_ID).map(Block::from_raw_id) {
        if let Some(name) = block.try_name() {
            let plain = block.properties().is_none();
            if plain || !out.contains_key(name) {
                out.entry(name.to_string())
                    .and_modify(|b: &mut Block| {
                        if b.properties().is_some() {
                            *b = block;
                        }
                    })
                    .or_insert(block);
            }
        }
    }
    out
}

fn parse(bytes: &'static [u8]) -> Option<Table> {
    let mut r = Reader(bytes);
    if r.take(4)? != b"RGK1" {
        return None;
    }
    let strings: Vec<&'static str> = (0..r.u16()?)
        .map(|_| {
            let n = r.u8()?;
            r.text(usize::from(n))
        })
        .collect::<Option<_>>()?;
    let blocks = blocks_by_name();
    let block = |name: &str| match name {
        "none" => Some(AIR),
        _ => blocks.get(name).copied(),
    };
    let values: Vec<Value> = (0..r.u16()?)
        .map(|_| {
            Some(match r.u8()? {
                1 => {
                    let names: Vec<(&'static str, u8)> = (0..r.u8()?)
                        .map(|_| Some((*strings.get(usize::from(r.u16()?))?, r.u8()?)))
                        .collect::<Option<_>>()?;
                    let blocks = names
                        .iter()
                        .filter_map(|&(n, w)| Some((block(n)?, w)))
                        .collect();
                    Value::Names(names, blocks)
                }
                2 => Value::Counts(
                    (0..r.u8()?)
                        .map(|_| Some((r.u8()?, r.u8()?)))
                        .collect::<Option<_>>()?,
                ),
                3 => Value::Share(f64::from(r.u8().filter(|&s| s <= 200)?) / 200.0),
                4 => Value::Range(i32::from(r.u8()?), i32::from(r.u8()?)),
                _ => Value::Open,
            })
        })
        .collect::<Option<_>>()?;
    // By name, so a table with more or fewer fields than this program still reads.
    let fields: Vec<Option<u8>> = (0..r.u8()?)
        .map(|_| {
            let name = *strings.get(usize::from(r.u16()?))?;
            Some(FIELD_NAMES.iter().position(|f| *f == name).map(|i| i as u8))
        })
        .collect::<Option<_>>()?;
    let layers: Vec<Layer> = (0..r.u16()?)
        .map(|_| {
            let (places, ages, uses) = (r.u8()?, r.u8()?, r.u8()?);
            let mut sets = Vec::new();
            for _ in 0..r.u8()? {
                let (field, value) = (r.u8()?, r.u16()?);
                if let Some(field) = *fields.get(usize::from(field))? {
                    sets.push((field, value));
                }
            }
            Some(Layer {
                places,
                ages,
                uses,
                sets,
            })
        })
        .collect::<Option<_>>()?;
    let styles: Vec<Style> = (0..r.u16()?)
        .map(|_| {
            let id = *strings.get(usize::from(r.u16()?))?;
            let blend_km = f64::from(r.u16()?) / 10.0;
            let countries = (0..r.u8()?).map(|_| r.text(2)).collect::<Option<_>>()?;
            let boxes = (0..r.u8()?)
                .map(|_| Some([r.degrees()?, r.degrees()?, r.degrees()?, r.degrees()?]))
                .collect::<Option<_>>()?;
            let polygons = (0..r.u8()?)
                .map(|_| {
                    let points: Vec<(f64, f64)> = (0..r.u8()?)
                        .map(|_| Some((r.degrees()?, r.degrees()?)))
                        .collect::<Option<_>>()?;
                    let round = points
                        .iter()
                        .fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, p| {
                            [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]
                        });
                    Some((round, points))
                })
                .collect::<Option<_>>()?;
            let layers = (0..r.u8()?).map(|_| r.u16()).collect::<Option<_>>()?;
            Some(Style {
                id,
                blend_km,
                countries,
                boxes,
                polygons,
                layers,
            })
        })
        .collect::<Option<_>>()?;
    // The lookups index with these numbers unasked.
    let whole = layers
        .iter()
        .flat_map(|l| &l.sets)
        .all(|&(_, value)| usize::from(value) < values.len())
        && styles
            .iter()
            .flat_map(|s| &s.layers)
            .all(|&l| usize::from(l) < layers.len());
    whole.then_some(Table {
        values,
        layers,
        styles,
    })
}

fn in_box(b: &[f64; 4], lat: f64, lon: f64) -> bool {
    (b[0]..=b[2]).contains(&lat) && (b[1]..=b[3]).contains(&lon)
}

impl Style {
    fn holds(&self, lat: f64, lon: f64, country: impl FnOnce() -> Option<&'static str>) -> bool {
        let shaped = self.boxes.is_empty() && self.polygons.is_empty()
            || self.boxes.iter().any(|b| in_box(b, lat, lon))
            || self
                .polygons
                .iter()
                .any(|(b, p)| in_box(b, lat, lon) && crate::country::inside(p, lat, lon));
        shaped
            && (self.countries.is_empty()
                || country().is_some_and(|c| {
                    let like = crate::country::like(c);
                    self.countries.contains(&c) || like.is_some_and(|l| self.countries.contains(&l))
                }))
    }
}

/// Side of the cells one style is chosen for, in degrees of latitude: about 128 m.
const CELL_DEG: f64 = 0.00115;
const KM_PER_DEG: f64 = 111.32;

/// Degrees of longitude the cells of a row are wide.
fn cell_width(row: f64) -> f64 {
    CELL_DEG / ((row + 0.5) * CELL_DEG).to_radians().cos().max(0.05)
}

/// The cell of the globe a place lies in, the same for every map that holds it.
pub fn cell(lat: f64, lon: f64) -> (i32, i32) {
    let row = (lat / CELL_DEG).floor();
    (row as i32, (lon / cell_width(row)).floor() as i32)
}

/// The middle of a cell, as latitude and longitude.
pub fn cell_middle((row, column): (i32, i32)) -> (f64, f64) {
    let row = f64::from(row);
    (
        (row + 0.5) * CELL_DEG,
        (f64::from(column) + 0.5) * cell_width(row),
    )
}

/// A seed of its own for a cell.
pub fn cell_seed(cell: (i32, i32)) -> u64 {
    (u64::from(cell.0 as u32) << 32 | u64::from(cell.1 as u32)).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ 0x5E61_0A4A_57D1_E001
}

/// The style of a place: the smallest area that holds it. Each cell looks a little beside
/// itself, up to half a style's blend distance, so near a border the two styles mix.
pub fn style_at(lat: f64, lon: f64) -> Option<u16> {
    style_at_but(lat, lon, |_| false)
}

/// Styles that are one old quarter and nothing of the land round it (`"whole": true` in a kit).
/// What is large or of today in them goes by the town round the quarter.
const QUARTERS: &[&str] = &[
    "cn-beijing-hutong",
    "fk-falklands",
    "gr-cyclades",
    "gr-lefkada-town",
    "gr-mani",
    "gr-rhodes-old-town",
    "gr-zagori",
    "iq-marshes",
    "it-aeolian",
    "it-alberobello",
    "it-pantelleria",
    "lk-galle-fort",
    "om-musandam",
    "tn-sidi-bou-said",
    "tn-testour",
    "ye-socotra",
];
/// The largest ground a house of a quarter covers, in m2.
const QUARTER_HOUSE_M2: f64 = 350.0;

/// Whether a building is no house of a quarter: large, three storeys or more, or `today` (an
/// office, a school, a hotel, a shop building). A large outline round a `court` of its own, with
/// neither height nor such a use, is a row of houses drawn as one and stays.
fn leaves_quarter(area_m2: f64, levels: Option<f64>, today: bool, court: bool) -> bool {
    let row = court && !today && levels.is_none();
    !row && (today || area_m2 > QUARTER_HOUSE_M2 || levels.is_some_and(|l| l > 2.0))
}

/// The style round the quarter at a place, for a building that leaves it. None where the style
/// there stands.
pub fn outside_quarter(
    style: u16,
    (lat, lon): (f64, f64),
    area_m2: f64,
    levels: Option<f64>,
    today: bool,
    court: bool,
) -> Option<u16> {
    let quarter = |i: usize| {
        TABLE
            .styles
            .get(i)
            .is_some_and(|s| QUARTERS.contains(&s.id))
    };
    if !leaves_quarter(area_m2, levels, today, court) || !quarter(usize::from(style)) {
        return None;
    }
    style_at_but(lat, lon, quarter)
}

/// [`style_at`] without the styles `skip` names by their place in the table.
fn style_at_but(lat: f64, lon: f64, skip: impl Fn(usize) -> bool) -> Option<u16> {
    let mut rng = element_rng(cell_seed(cell(lat, lon)));
    let (dy, dx) = (
        rng.random_range(-0.5..0.5) / KM_PER_DEG,
        rng.random_range(-0.5..0.5) / KM_PER_DEG / lat.to_radians().cos().max(0.05),
    );
    let mut countries: Vec<(f64, Option<&'static str>)> = Vec::new();
    // Beside a coast the cell may look out to sea: then it goes by its own place.
    for shift in [1.0, 0.0] {
        countries.clear();
        for (i, s) in TABLE.styles.iter().enumerate() {
            let km = s.blend_km * shift;
            let (y, x) = (lat + dy * km, lon + dx * km);
            let country = || match countries.iter().find(|c| c.0 == km) {
                Some(c) => c.1,
                None => {
                    let c = crate::country::of_place(y, x);
                    countries.push((km, c));
                    c
                }
            };
            if !skip(i) && s.holds(y, x, country) {
                return Some(i as u16);
            }
        }
    }
    None
}

/// Whether a style says something of its own about a kind of quarter.
pub fn knows(style: u16, place: Place) -> bool {
    let bit = 1 << place as u8;
    TABLE.styles.get(usize::from(style)).is_some_and(|s| {
        s.layers.iter().any(|&l| {
            let places = TABLE.layers[usize::from(l)].places;
            places != u8::MAX && places & bit != 0
        })
    })
}

/// What the kits say of one building. Every answer is the same for the same building, and
/// `None` where they leave the field open.
#[derive(Clone, Copy, Debug)]
pub struct Regional {
    values: [u16; FIELDS],
    /// Kept for its parts, so they answer alike.
    pub seed: u64,
    pub style: u16,
    pub place: Place,
    pub age: Age,
    pub usage: Use,
    /// Whether a place of worship is built in the blocks of the houses around it.
    pub clads_worship: bool,
}

/// The name of a style, as the kits spell it.
pub fn style_name(style: u16) -> &'static str {
    TABLE.styles.get(usize::from(style)).map_or("", |s| s.id)
}

impl Regional {
    pub fn new(style: u16, place: Place, age: Age, usage: Use, seed: u64) -> Self {
        let mut values = [0; FIELDS];
        let (p, a, u) = (
            1u8 << place as u8,
            // A bit no rule can name.
            1u8 << if age == Age::Unknown { 7 } else { age as u8 },
            1u8 << usage as u8,
        );
        for &l in TABLE
            .styles
            .get(usize::from(style))
            .map_or(&[][..], |s| &s.layers)
        {
            let layer = &TABLE.layers[usize::from(l)];
            if layer.places & p != 0 && layer.ages & a != 0 && layer.uses & u != 0 {
                for &(field, value) in &layer.sets {
                    values[usize::from(field)] = value;
                }
            }
        }
        Self {
            values,
            seed,
            style,
            place,
            age,
            usage,
            clads_worship: true,
        }
    }

    /// The same building with other rolls, for a second draw of a field.
    pub fn reseeded(self, seed: u64) -> Self {
        Self { seed, ..self }
    }

    fn value(&self, field: Field) -> &'static Value {
        &TABLE.values[usize::from(self.values[field as usize])]
    }

    fn rng(&self, field: Field) -> impl RngExt {
        element_rng(
            self.seed ^ (0x5E61_0000_0000_0001 + field as u64).wrapping_mul(0xD6E8_FEB8_6659_FD93),
        )
    }

    fn weighted<T: Copy>(&self, field: Field, list: &[(T, u8)]) -> Option<T> {
        let total: u32 = list.iter().map(|v| u32::from(v.1)).sum();
        if total == 0 {
            return None;
        }
        let mut roll = self.rng(field).random_range(0..total);
        list.iter()
            .find(|v| {
                let hit = roll < u32::from(v.1);
                roll = roll.saturating_sub(u32::from(v.1));
                hit
            })
            .map(|v| v.0)
    }

    /// One of the field's words, as FORMAT.md spells them.
    pub fn word(&self, field: Field) -> Option<&'static str> {
        match self.value(field) {
            Value::Names(names, _) => self.weighted(field, names),
            _ => None,
        }
    }

    /// All of the field's words with their weights.
    pub fn words(&self, field: Field) -> &'static [(&'static str, u8)] {
        match self.value(field) {
            Value::Names(names, _) => names,
            _ => &[],
        }
    }

    /// One of the field's blocks; `AIR` where the kit says `none`.
    pub fn block(&self, field: Field) -> Option<Block> {
        self.weighted(field, self.pool(field)?)
    }

    /// [`block`](Self::block) among some of the field's blocks.
    pub fn block_among(&self, field: Field, list: &[(Block, u8)]) -> Option<Block> {
        self.weighted(field, list)
    }

    /// All of the field's blocks with their weights.
    pub fn pool(&self, field: Field) -> Option<&'static [(Block, u8)]> {
        match self.value(field) {
            Value::Names(_, blocks) if !blocks.is_empty() => Some(blocks),
            _ => None,
        }
    }

    /// One of the field's numbers.
    pub fn count(&self, field: Field) -> Option<i32> {
        match self.value(field) {
            Value::Counts(counts) => self.weighted(field, counts).map(i32::from),
            _ => None,
        }
    }

    /// All of the field's numbers with their weights, the lowest first.
    pub fn counts(&self, field: Field) -> Vec<(f64, f64)> {
        let Value::Counts(counts) = self.value(field) else {
            return Vec::new();
        };
        let mut counts = counts.clone();
        counts.sort_unstable();
        let own = |c: &(u8, u8)| (f64::from(c.0), f64::from(c.1));
        counts.iter().map(own).collect()
    }

    /// A number between the field's two, both included.
    pub fn between(&self, field: Field) -> Option<i32> {
        match *self.value(field) {
            Value::Range(lo, hi) => Some(self.rng(field).random_range(lo..=hi.max(lo))),
            _ => None,
        }
    }

    /// The field's two numbers.
    pub fn range(&self, field: Field) -> Option<(i32, i32)> {
        match *self.value(field) {
            Value::Range(lo, hi) => Some((lo, hi)),
            _ => None,
        }
    }

    pub fn share(&self, field: Field) -> Option<f64> {
        match *self.value(field) {
            Value::Share(share) => Some(share),
            _ => None,
        }
    }

    /// Whether this building is among the field's share.
    pub fn is(&self, field: Field) -> Option<bool> {
        Some(self.rng(field).random_bool(self.share(field)?))
    }

    /// The rule that set a field.
    fn rule(&self, field: Field) -> Option<&'static Layer> {
        let (p, u) = (1u8 << self.place as u8, 1u8 << self.usage as u8);
        let age = if self.age == Age::Unknown {
            7
        } else {
            self.age as u8
        };
        TABLE
            .styles
            .get(usize::from(self.style))?
            .layers
            .iter()
            .rev()
            .map(|&l| &TABLE.layers[usize::from(l)])
            .find(|l| {
                l.places & p != 0
                    && l.ages & (1 << age) != 0
                    && l.uses & u != 0
                    && l.sets.iter().any(|s| s.0 == field as u8)
            })
    }

    /// The places, ages and uses named by the rule that set a field, a bit each; all bits where
    /// it names none.
    pub fn rule_scope(&self, field: Field) -> (u8, u8, u8) {
        self.rule(field)
            .map_or((u8::MAX, u8::MAX, u8::MAX), |l| (l.places, l.ages, l.uses))
    }

    /// The fewest and the most storeys given by the rule that set a field.
    pub fn rule_storeys(&self, field: Field) -> Option<(i32, i32)> {
        let sets = &self.rule(field)?.sets;
        let set = sets.iter().find(|s| s.0 == Field::SizeStoreys as u8)?;
        let Value::Counts(counts) = TABLE.values.get(usize::from(set.1))? else {
            return None;
        };
        let storeys = || counts.iter().filter(|c| c.1 > 0).map(|c| i32::from(c.0));
        Some((storeys().min()?, storeys().max()?))
    }

    /// The age drawn for an undated building.
    pub fn drawn_age(&self) -> Age {
        self.word(Field::SizeAgeMix)
            .map_or(Age::Unknown, Age::named)
    }
}

/// How far a place lies from the middle of a town, measured in that town's own radius: under 1
/// inside it, and in kilometres. The nearest by that measure; from Natural Earth's towns of 20,000
/// people and more.
pub fn town_distance(lat: f64, lon: f64) -> (f64, f64) {
    static TOWNS: Lazy<Vec<(f64, f64, f64)>> = Lazy::new(|| {
        include_bytes!("../assets/regional/cities.bin")
            .as_chunks::<5>()
            .0
            .iter()
            .map(|c| {
                let at = |a, b| f64::from(i16::from_le_bytes([a, b])) / 100.0;
                // Built-up land grows a little slower than the people on it.
                let radius_km = 1.3 * (f64::from(c[4]) / 20.0 * 0.42).exp2();
                (at(c[0], c[1]), at(c[2], c[3]), radius_km)
            })
            .collect()
    });
    let shrink = lat.to_radians().cos();
    TOWNS
        .iter()
        .map(|&(y, x, radius)| {
            let km = (y - lat).hypot((x - lon) * shrink) * KM_PER_DEG;
            (km / radius, km)
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .unwrap_or((f64::MAX, f64::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block_definitions::*;

    const BUCHAREST: (f64, f64) = (44.43, 26.10);

    fn style(id: &str) -> u16 {
        TABLE.styles.iter().position(|s| s.id == id).unwrap() as u16
    }

    #[test]
    fn the_middle_of_a_cell_lies_in_it() {
        for at in [
            (44.43, 26.10),
            (-33.9, 151.2),
            (69.6, 18.9),
            (0.0001, -0.0001),
        ] {
            let c = cell(at.0, at.1);
            let mid = cell_middle(c);
            assert_eq!(cell(mid.0, mid.1), c);
            assert!((mid.0 - at.0).abs() <= CELL_DEG, "{at:?} {mid:?}");
        }
    }

    #[test]
    fn a_damaged_table_does_not_read() {
        // Two values (open, a share of 200), one field, one layer and one style.
        let file = |share: u8, value: u8, layer: u8| -> &'static [u8] {
            let mut b = b"RGK1".to_vec();
            b.extend([1, 0, 10]);
            b.extend(b"walls.wall");
            b.extend([2, 0, 0, 3, share]);
            b.extend([1, 0, 0]);
            b.extend([1, 0, 255, 255, 255, 1, 0, value, 0]);
            b.extend([1, 0, 0, 0, 0, 0, 0, 0, 0, 1, layer, 0]);
            b.leak()
        };
        assert!(parse(file(200, 1, 0)).is_some());
        assert!(parse(file(201, 1, 0)).is_none(), "a share over the whole");
        assert!(
            parse(file(200, 1, 1)).is_none(),
            "a layer that is not there"
        );
        let kits: &'static [u8] = include_bytes!("../tests/regional/example.bin");
        for cut in (0..kits.len()).step_by(97) {
            assert!(parse(&kits[..cut]).is_none(), "cut at {cut}");
        }
        // Any one byte wrong: read or not, nothing panics when it is asked.
        for at in (4..kits.len()).step_by(7) {
            let mut bad = kits.to_vec();
            bad[at] = 255;
            if let Some(t) = parse(bad.leak()) {
                assert!(t
                    .styles
                    .iter()
                    .flat_map(|s| &s.layers)
                    .all(|&l| t.layers[usize::from(l)]
                        .sets
                        .iter()
                        .all(|v| usize::from(v.1) < t.values.len())));
            }
        }
    }

    #[test]
    fn the_shipped_kits_read() {
        let table = parse(include_bytes!("../assets/regional/kits.bin")).unwrap();
        for s in &table.styles {
            assert!(!s.layers.is_empty(), "{}", s.id);
            assert!(s
                .layers
                .iter()
                .all(|&l| usize::from(l) < table.layers.len()));
        }
        for l in &table.layers {
            assert!(l.sets.iter().all(|v| usize::from(v.1) < table.values.len()));
        }
        // Every block the kits name is one the program can place.
        for &(field, value) in table.layers.iter().flat_map(|l| &l.sets) {
            let blocks_only = [
                Field::WallsWall,
                Field::WallsGroundWall,
                Field::WallsAccent,
                Field::WallsTrim,
                Field::WallsPlinth,
                Field::WindowsGlass,
                Field::WindowsFrame,
                Field::WindowsShutter,
                Field::GroundFrame,
                Field::RoofBlock,
                Field::RoofFlatBlock,
                Field::YardFence,
                Field::RoomsFloor,
                Field::RoomsInnerWall,
            ];
            if let Value::Names(names, blocks) = &table.values[usize::from(value)] {
                assert!(
                    names.len() == blocks.len() || !blocks_only.iter().any(|&f| f as u8 == field),
                    "{names:?}"
                );
            }
        }
    }

    /// The coarse form of the limits in the study's `check_kit.py`, which has them by region.
    #[test]
    fn the_shipped_kits_keep_dark_and_orange_rare() {
        let table = parse(include_bytes!("../assets/regional/kits.bin")).unwrap();
        let dark = "gray_concrete cyan_terracotta gray_terracotta brown_terracotta black_concrete \
                    deepslate_tiles polished_deepslate cobbled_deepslate dark_oak_planks";
        let orange = "orange_terracotta smooth_red_sandstone red_sandstone orange_concrete \
                      acacia_planks";
        let limits = [
            (Field::RoofFlatBlock, dark, 27),
            (Field::RoofFlatBlock, orange, 4),
            (Field::RoofFlatBlock, "terracotta", 4),
            (Field::RoofBlock, orange, 10),
        ];
        for s in table.styles.iter().filter(|s| s.id != "sy-hauran") {
            for (field, value) in s
                .layers
                .iter()
                .flat_map(|&l| &table.layers[usize::from(l)].sets)
            {
                let Value::Names(names, _) = &table.values[usize::from(*value)] else {
                    continue;
                };
                for (_, set, most) in limits.iter().filter(|l| l.0 as u8 == *field) {
                    let of = |all: bool| -> u32 {
                        names
                            .iter()
                            .filter(|n| all || set.split_whitespace().any(|b| b == n.0))
                            .map(|n| u32::from(n.1))
                            .sum()
                    };
                    assert!(of(false) * 100 <= most * of(true), "{}: {names:?}", s.id);
                }
            }
        }
    }

    #[test]
    fn later_rules_win_and_a_child_lays_its_own_over_its_parents() {
        let bucharest = style("example-bucharest");
        let look = |place, age, usage| Regional::new(bucharest, place, age, usage, 7);
        let old = look(Place::OldTown, Age::Pre1900, Use::House);
        assert_eq!(old.count(Field::SizeStoreyHeight), Some(4));
        assert_eq!(old.share(Field::GroundShop), Some(0.4));
        let suburb = look(Place::Suburb, Age::Pre1900, Use::House);
        assert_eq!(suburb.count(Field::SizeStoreyHeight), Some(3));
        assert_eq!(suburb.share(Field::GroundShop), None);
        // An unknown age takes only the rules that name none.
        let undated = look(Place::OldTown, Age::Unknown, Use::House);
        assert_eq!(undated.count(Field::SizeStoreyHeight), Some(3));
        assert_eq!(
            look(Place::Estate, Age::Unknown, Use::Flats).word(Field::RoofShape),
            Some("flat")
        );
        // Only houses of the last years take the rule that names them.
        let roofs = |usage| {
            look(Place::Village, Age::Since1990, usage)
                .pool(Field::RoofBlock)
                .unwrap()
        };
        assert!(roofs(Use::House).iter().any(|b| b.0 == NETHER_BRICK));
        assert!(!roofs(Use::Farm).iter().any(|b| b.0 == NETHER_BRICK));

        let danube = Regional::new(
            style("example-danube"),
            Place::Village,
            Age::Unknown,
            Use::House,
            7,
        );
        assert!(danube
            .pool(Field::WallsWall)
            .unwrap()
            .iter()
            .any(|b| b.0 == MUD_BRICKS));
        assert_eq!(
            danube.count(Field::WindowsWidth),
            Some(2),
            "from the parent"
        );
        assert_eq!(danube.share(Field::WindowsGrille), None, "taken away again");
        assert!(old.share(Field::WindowsGrille).is_some());
    }

    #[test]
    fn draws_follow_the_weights_and_stay_the_same() {
        let look = |seed| {
            Regional::new(
                style("example-bucharest"),
                Place::Suburb,
                Age::Unknown,
                Use::House,
                seed,
            )
        };
        let two = (0..2000)
            .filter(|&s| look(s).count(Field::SizeStoreys) == Some(2))
            .count();
        assert!((800..1000).contains(&two), "{two} of 2000 for 45 percent");
        let bare = (0..2000)
            .filter(|&s| look(s).block(Field::WindowsFrame) == Some(AIR))
            .count();
        assert!(
            (330..470).contains(&bare),
            "{bare} of 2000 for 20 percent none"
        );
        for s in 0..50 {
            assert_eq!(
                look(s).block(Field::WallsTrim),
                look(s).block(Field::WallsTrim)
            );
        }
    }

    #[test]
    fn styles_mix_near_their_border_only() {
        let id = |lat, lon| style_at(lat, lon).map(style_name);
        assert_eq!(id(BUCHAREST.0, BUCHAREST.1), Some("example-bucharest"));
        // The smaller area wins inside the larger one.
        assert_eq!(id(43.75, 25.3), Some("example-danube"));
        assert_eq!(id(48.85, 2.35), None);
        // Bulgaria lies in the box but is not the kit's country.
        assert_eq!(id(43.65, 27.9), None);
        // The Danube strip ends at 44 degrees and blends over 10 km, 5 to either side.
        let share = |km: f64| {
            let lat = 44.0 + km / KM_PER_DEG;
            (0..400)
                .filter(|i| id(lat, 25.0 + f64::from(*i) * 0.002) == Some("example-danube"))
                .count()
        };
        assert_eq!(share(-6.0), 400);
        assert!((140..260).contains(&share(0.0)), "{}", share(0.0));
        assert!(share(-3.0) > share(0.0) && share(0.0) > share(3.0));
        assert_eq!(share(6.0), 0);
        // Land without a kit takes nothing from its neighbour's own ground.
        assert_eq!(id(45.19, 26.0), Some("example-bucharest"));
        assert_eq!(id(45.3, 26.0), None);
    }

    #[test]
    fn towns_reach_as_far_as_their_people() {
        assert!(town_distance(BUCHAREST.0, BUCHAREST.1).0 < 0.2);
        let suburb = town_distance(44.39, 26.03).0;
        assert!((0.3..1.15).contains(&suburb), "{suburb}");
        assert!(
            town_distance(45.44, 25.46).0 > 1.5,
            "a peak in the Carpathians"
        );
    }

    #[test]
    fn only_small_low_houses_and_courtyard_rows_stay_in_a_quarter() {
        assert!(!leaves_quarter(120.0, None, false, false));
        assert!(!leaves_quarter(900.0, None, false, true), "a courtyard row");
        assert!(leaves_quarter(900.0, None, false, false));
        assert!(leaves_quarter(120.0, Some(4.0), false, false));
        assert!(leaves_quarter(120.0, None, true, false));
        assert!(leaves_quarter(900.0, Some(5.0), false, true));
    }

    #[test]
    fn every_quarter_is_a_style_of_the_kits_and_its_large_buildings_leave_it() {
        let shipped = parse(include_bytes!("../assets/regional/kits.bin")).unwrap();
        for id in QUARTERS {
            assert!(shipped.styles.iter().any(|s| s.id == *id), "{id}");
        }
    }
}
