//! Options for vanilla structures, in their own group like `WaterArgs`. All off unless asked for,
//! so the GUI runs on `StructureArgs::default()` and a run without them writes what it wrote before.

/// The farthest a building can be seen from a structure's box: the halo of a piece.
const SEEN: u16 = 90;

impl StructureArgs {
    /// The blocks to keep from buildings for a kind whose own distance is `own`.
    pub fn building_distance(&self, own: i32) -> i32 {
        self.structure_min_distance
            .map_or(own, |n| n.min(SEEN) as i32)
    }
}

/// Vanilla structures and strongholds.
#[derive(clap::Args, Debug, Default, Clone)]
pub struct StructureArgs {
    /// Vanilla structures, `name=percent,...`: 100 is Minecraft's own rate, 0 off, up to 300, a
    /// bare name is 100; `all` or `none`. Names: mineshaft, dungeon, trialchamber, ruinedportal,
    /// shipwreck, oceanruin, buriedtreasure, desertpyramid, jungletemple, igloo, swamphut, desertwell, fossil. The underground ones need --caves; trialchamber,
    /// ruinedportal, shipwreck and oceanruin need --structure-data.
    #[arg(long = "structures", value_name = "LIST")]
    pub structures: Option<String>,
    /// Strongholds under chosen cities: off (default), one, capitals, largest:N, random:N, list.
    /// The built-in table has 100 big cities: capitals are its 56, largest:N and random:N (N over
    /// 100 gives 100) choose from all of them. `one` is the largest table city of the first area,
    /// else its largest mapped place (a job run in pieces only reads the table), else its centre.
    /// Needs --fillground or --caves.
    #[arg(long = "strongholds", value_name = "MODE")]
    pub strongholds: Option<String>,
    /// Blocks kept between a structure on land or at sea and the nearest building, in place of each
    /// kind's own distance. Over 90 counts as 90: a piece of a job sees no farther.
    #[arg(long = "structure-min-distance", value_name = "BLOCKS", value_parser = clap::value_parser!(u16).range(0..=2000))]
    pub structure_min_distance: Option<u16>,
    /// A mini world's places file: cave and rare surface biomes, pale garden caverns, a
    /// mushroom island and the stronghold places. Java only.
    #[arg(long, value_name = "FILE")]
    pub adventure: Option<std::path::PathBuf>,
    /// Own stronghold places, "lat,lon;lat,lon", added to any other choice.
    #[arg(long = "stronghold-places", value_name = "LAT,LON;...")]
    pub stronghold_places: Option<String>,
    /// An own city table in place of the built-in one: tab separated `name lat lon people capital(0|1)`.
    #[arg(long = "city-table", value_name = "FILE")]
    pub city_table: Option<std::path::PathBuf>,
}
