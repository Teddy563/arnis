//! Biomes that let in the wrong animals, swapped for one that looks the same.

use super::{Feature, NatureMap};

/// Lowest latitude polar bears live at.
const BEARS_FROM: f64 = 66.0;

/// `name`, or a biome of the same grass colour whose animals do live here. Savanna keeps its
/// armadillos: every biome without them would turn its yellow grass green.
pub fn fit(map: &NatureMap, name: &'static str, x: i32, z: i32) -> &'static str {
    let (lat, lon) = map.centres[map.cell(x, z)];
    let never = |animal: &str| {
        let mix = map.mix(Feature::Never, x, z);
        mix.is_some_and(|m| m.weight(animal) > 0)
    };
    match name {
        // Foxes and hares instead of bears.
        "minecraft:snowy_plains" if lat < BEARS_FROM || never("polar_bear") => "minecraft:grove",
        // A jungle stays one with its rare panda: a sparse jungle has wolves.
        "minecraft:forest" if never("wolf") => "minecraft:flower_forest",
        // Nothing spawns on the sand of a plain; a beach hatches turtles.
        "minecraft:beach"
            if map
                .mix(Feature::Turtles, x, z)
                .is_none_or(|m| m.weight("turtle") == 0) =>
        {
            "minecraft:plains"
        }
        // The Black Sea has no tropical fish.
        "minecraft:lukewarm_ocean"
            if (40.9..47.3).contains(&lat) && (27.3..42.0).contains(&lon) =>
        {
            "minecraft:ocean"
        }
        _ => name,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(lat: f64, lon: f64, name: &'static str) -> &'static str {
        let map = NatureMap {
            x0: 0,
            z0: 0,
            width: 1,
            places: vec![super::super::place_at(lat, lon, None, |_| false)],
            centres: vec![(lat, lon)],
            forests: vec![Default::default()],
            corner: (0, 0),
            metres: vec![1.0],
            woods: Default::default(),
            streets: super::super::streets::Streets::build(&[], 1.0),
        };
        fit(&map, name, 5, 5)
    }

    #[test]
    fn wrong_animals_lose_their_biome() {
        let snow = "minecraft:snowy_plains";
        assert_eq!(at(45.5, 25.5, snow), "minecraft:grove");
        assert_eq!(at(74.0, -90.0, snow), snow);
        let jungle = "minecraft:jungle";
        // Wolves live in a sparse jungle, and nowhere in Borneo.
        assert_eq!(at(1.0, 114.0, jungle), jungle);
        assert_eq!(at(-3.0, -62.0, jungle), jungle);
        let forest = "minecraft:forest";
        let borneo = at(1.0, 114.0, forest);
        assert_eq!(borneo, "minecraft:flower_forest");
        assert_eq!(at(45.5, 25.5, forest), forest);
        let desert = "minecraft:desert";
        assert_eq!(at(30.0, 31.0, desert), desert);
    }
}
