//! Village options. All off by default, so a run without them is unchanged.

use crate::villages::PlaceKind;
use clap::ArgAction;
use std::path::{Path, PathBuf};

/// Whether fields get enclosed water, one well per 9x9 box, and how it looks.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, clap::ValueEnum)]
pub enum FieldWater {
    #[default]
    Off,
    /// A water block in the field.
    Open,
    /// Waterlogged leaves under the field's crop, held by a small datapack in the world.
    /// Java 26.1 and later; `open` for every other target.
    Hidden,
}

/// Which fields `--field-water` waters.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, clap::ValueEnum)]
pub enum FieldWaterWhere {
    #[default]
    All,
    /// Only fields inside a village.
    Villages,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, clap::ValueEnum)]
pub enum FieldCrops {
    /// The preset's mix everywhere
    #[default]
    Classic,
    /// What grows in the place's climate
    Climate,
}

/// Living villages.
#[derive(clap::Args, Debug)]
pub struct VillageArgs {
    /// Water on farmland: enclosed source blocks that keep the fields wet and cannot spill.
    #[arg(long, value_enum, default_value_t)]
    pub field_water: FieldWater,

    /// Which fields `--field-water` waters.
    #[arg(long, value_enum, default_value_t)]
    pub field_water_where: FieldWaterWhere,

    /// Java only: villagers, bells and work blocks in villages and hamlets, never in towns
    /// or cities. Needs --interior.
    #[arg(long, default_value_t = false, action = ArgAction::Set, num_args = 0..=1, default_missing_value = "true")]
    pub villages: bool,

    /// Which mapped places count as villages.
    #[arg(
        long,
        value_enum,
        value_delimiter = ',',
        default_value = "village,hamlet"
    )]
    pub village_places: Vec<PlaceKind>,

    /// A village mapped with more people than this counts as a town.
    #[arg(long, default_value_t = 2_000, value_parser = clap::value_parser!(u32).range(100..=10_000))]
    pub village_max_people: u32,

    /// Server land: the world's places, one `id lat lon kind people radius_m houses` per
    /// line. Without it the place points of the area's own OSM data are used.
    #[arg(long, value_name = "FILE")]
    pub village_table: Option<PathBuf>,

    /// Villagers in percent of 4 for every 64x64 blocks of a village; 0 builds the beds,
    /// bells and work blocks only.
    #[arg(long, default_value_t = 100, value_parser = clap::value_parser!(u32).range(0..=200))]
    pub villagers: u32,

    /// Farmers, composters and animals in fenced yards.
    #[arg(long, default_value_t = true, action = ArgAction::Set, num_args = 0..=1, default_missing_value = "true")]
    pub village_farms: bool,

    /// Dimension the villagers' memories name, where it is not the one Arnis writes.
    #[arg(long, value_name = "ID")]
    pub village_dimension: Option<String>,

    /// What the fields grow (not with `--fields classic`).
    #[arg(long, value_enum, default_value_t = FieldCrops::Classic)]
    pub field_crops: FieldCrops,
}

impl crate::args::Args {
    /// The dimension a village's villagers live in.
    pub fn village_dimension(&self) -> String {
        self.villages.village_dimension.clone().unwrap_or_else(|| {
            let storey = self.storey_run.as_ref();
            run_dimension(
                storey.map(|run| crate::storeys::storey_name(run.k).to_string()),
                self.cell_run.as_ref().map(|run| run.dir.as_path()),
            )
        })
    }
}

/// A storey's or cell's chunks are a dimension of their own.
fn run_dimension(storey: Option<String>, cell_dir: Option<&Path>) -> String {
    let ns = crate::storeys::NAMESPACE;
    match (storey, cell_dir.and_then(Path::file_name)) {
        (Some(name), _) => format!("{ns}:storey_{name}"),
        // `<world>/dimensions/mineplus/cell_<id>`.
        (None, Some(cell)) => format!("{ns}:{}", cell.to_string_lossy()),
        (None, None) => "minecraft:overworld".to_string(),
    }
}

/// As clap leaves them, for the GUI.
impl Default for VillageArgs {
    fn default() -> Self {
        Self {
            field_water: FieldWater::Off,
            field_water_where: FieldWaterWhere::All,
            villages: false,
            village_places: vec![PlaceKind::Village, PlaceKind::Hamlet],
            village_max_people: 2_000,
            village_table: None,
            villagers: 100,
            village_farms: true,
            village_dimension: None,
            field_crops: FieldCrops::Classic,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn villagers_remember_places_in_their_own_dimension() {
        let cell = Path::new("w/dimensions/mineplus/cell_7");
        assert_eq!(run_dimension(None, Some(cell)), "mineplus:cell_7");
        assert_eq!(run_dimension(Some("0".into()), None), "mineplus:storey_0");
        assert_eq!(run_dimension(None, None), "minecraft:overworld");
    }

    #[test]
    fn a_one_world_village_needs_the_table() {
        use clap::Parser;
        let args = |extra: &[&str]| {
            let base = [
                "arnis",
                "--output-dir",
                ".",
                "--bbox",
                "1,2,3,4",
                "--interior",
            ];
            crate::args::Args::try_parse_from(base.iter().chain(extra)).unwrap()
        };
        let refused = |extra: &[&str]| {
            crate::args::validate_args(&args(extra)).is_err_and(|e| e.contains("--village-table"))
        };
        assert!(refused(&["--one-world", "--villages", "true"]));
        assert!(!refused(&["--villages", "true"]));
        assert!(!refused(&[
            "--one-world",
            "--villages",
            "true",
            "--village-table",
            "v.txt"
        ]));
    }
}
