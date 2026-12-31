//! What grows and lives where: street trees, crops, hedges, flowers and animals by country,
//! box, ecoregion and height, from `assets/regional/nature.tsv` (`tools/regional_nature.py`).
//! Only with `--regional-style on`; everything here follows from the position alone.

pub mod animals;
pub mod biomes;
pub mod fields;
pub mod forests;
pub mod leaves;
pub mod plants;
pub mod streets;
pub mod trees;

use crate::celestial::EARTH_RADIUS_M;
use crate::coordinate_system::cartesian::{XZBBox, XZPoint};
use crate::ground::Ground;
use crate::land_cover::coord_hash;
use crate::osm_parser::ProcessedElement;
use once_cell::sync::Lazy;
use rayon::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Feature {
    Street,
    Crop,
    Paddy,
    Hedge,
    Bush,
    Garden,
    Meadow,
    Wetland,
    Bamboo,
    Turtles,
    Never,
    Pasture,
    Yard,
    Orchard,
    Home,
    /// Trees of a town without a reading of the canopy map, and how tall a grown street tree is.
    Crowns,
    Grave,
}

const NAMES: [&str; 17] = [
    "street", "crop", "paddy", "hedge", "bush", "garden", "meadow", "wetland", "bamboo", "turtles",
    "never", "pasture", "yard", "orchard", "home", "crowns", "grave",
];

/// Weighted names, as one line of the table lists them.
pub struct Mix {
    items: Vec<(&'static str, u32)>,
    total: u32,
}

impl Mix {
    fn parse(s: &'static str) -> Option<Mix> {
        let items: Vec<(&str, u32)> = s
            .split(' ')
            .map(|w| {
                let (name, weight) = w.split_once(':')?;
                Some((name, weight.parse().ok()?))
            })
            .collect::<Option<_>>()?;
        let total = items.iter().map(|i| i.1).sum();
        (total > 0).then_some(Mix { items, total })
    }

    /// The name `roll` falls on, any number.
    pub fn pick(&self, roll: u64) -> &'static str {
        let mut r = (roll % u64::from(self.total)) as u32;
        for &(name, w) in &self.items {
            if r < w {
                return name;
            }
            r -= w;
        }
        self.items[0].0
    }

    /// A roll in `0..of` stretched over all the weights.
    pub fn spread(&self, roll: u64, of: u64) -> u64 {
        if roll < of {
            roll * u64::from(self.total) / of
        } else {
            roll
        }
    }

    pub fn weight(&self, name: &str) -> u32 {
        self.items.iter().find(|i| i.0 == name).map_or(0, |i| i.1)
    }

    pub fn names(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.items.iter().map(|i| i.0)
    }
}

struct Rule {
    feature: usize,
    countries: Vec<&'static str>,
    above_m: Option<f64>,
    boxes: Vec<[f64; 4]>,
    ecoregions: Vec<u16>,
    mix: Mix,
}

static RULES: Lazy<Vec<Rule>> = Lazy::new(|| {
    include_str!("../../assets/regional/nature.tsv")
        .lines()
        .chain(include_str!("../../assets/regional/home.tsv").lines())
        .filter_map(parse_rule)
        .collect()
});

fn parse_rule(line: &'static str) -> Option<Rule> {
    let mut f = line.split('\t');
    let mut next = || f.next();
    let feature = next()?;
    Some(Rule {
        feature: NAMES.iter().position(|&n| n == feature)?,
        countries: next()?.split(' ').collect(),
        above_m: next()?.parse().ok(),
        boxes: next()?
            .split(';')
            .filter_map(|b| {
                let v: Vec<f64> = b.split(' ').filter_map(|v| v.parse().ok()).collect();
                v.try_into().ok()
            })
            .collect(),
        ecoregions: next()?
            .split(' ')
            .filter_map(|v| v.parse::<u16>().ok())
            .collect(),
        mix: Mix::parse(next()?)?,
    })
}

/// The rule each feature follows at a place, as index + 1.
type Place = [u16; NAMES.len()];

/// Countries and territories the studies left out, and the neighbour that plants and sows alike.
/// The others follow `country::like`; islands in the tropics do not plant as Paris does.
const LIKE: [(&str, &str); 16] = [
    ("PL CZ", "DE"),
    ("SK", "AT"),
    ("HU", "RO"),
    ("EE", "FI"),
    ("LV LT", "SE"),
    ("FK", "GB"),
    ("GI", "ES"),
    ("GL", "IS"),
    ("PM", "CA"),
    ("HK MO", "CN"),
    ("BM TC KY", "BS"),
    ("AG AI AW BL BQ CW DM GP KN LC MF MQ MS SX VC VG VI", "BB"),
    ("NF", "NC"),
    ("PN", "PF"),
    ("CC IO", "NR"),
    ("CX", "ID"),
];

/// The country whose rows of the table count at a place.
fn planting_country(lat: f64, lon: f64) -> Option<&'static str> {
    let code = crate::country::of_place(lat, lon)?;
    let street = Feature::Street as usize;
    if RULES
        .iter()
        .any(|r| r.feature == street && r.countries.contains(&code))
    {
        return Some(code);
    }
    let alike = LIKE.iter().find(|l| l.0.split(' ').any(|c| c == code));
    alike.map(|l| l.1).or_else(|| crate::country::like(code))
}

fn in_box(&[s, w, n, e]: &[f64; 4], lat: f64, lon: f64) -> bool {
    (s..=n).contains(&lat) && (w..=e).contains(&lon)
}

fn place_at(
    lat: f64,
    lon: f64,
    ecoregion: Option<u16>,
    higher_than: impl Fn(f64) -> bool,
) -> Place {
    let mut place = Place::default();
    let Some(country) = planting_country(lat, lon) else {
        return place;
    };
    for (i, r) in RULES.iter().enumerate() {
        let slot = &mut place[r.feature];
        if *slot != 0 {
            continue;
        }
        if r.countries.contains(&country)
            && (r.boxes.is_empty() || r.boxes.iter().any(|b| in_box(b, lat, lon)))
            && (r.ecoregions.is_empty() || ecoregion.is_some_and(|e| r.ecoregions.contains(&e)))
            && r.above_m.is_none_or(&higher_than)
        {
            *slot = i as u16 + 1;
        }
    }
    place
}

/// Blocks across one place cell, on the world lattice.
const CELL: i32 = 64;

/// The places of a job, and its streets.
pub struct NatureMap {
    x0: i32,
    z0: i32,
    width: i32,
    places: Vec<Place>,
    /// Latitude and longitude of the middle of each cell.
    centres: Vec<(f64, f64)>,
    forests: Vec<forests::Place>,
    woods: leaves::Woods,
    /// North-west corner of the area.
    corner: (i32, i32),
    /// Metres one block is wide in each cell: on the Mercator map of a whole Earth fewer
    /// towards the poles.
    metres: Vec<f64>,
    pub streets: streets::Streets,
}

impl NatureMap {
    /// One place all over, with a building in every lattice cell of `town`.
    #[cfg(test)]
    pub(crate) fn of_town(
        lat: f64,
        lon: f64,
        town: &crate::coordinate_system::cartesian::XZBBox,
    ) -> Self {
        let mut streets = streets::Streets::build(&[], 1.0);
        for x in (town.min_x()..=town.max_x()).step_by(16) {
            for z in (town.min_z()..=town.max_z()).step_by(16) {
                streets.settle(x, z);
            }
        }
        NatureMap {
            x0: 0,
            z0: 0,
            width: 1,
            places: vec![place_at(lat, lon, None, |_| false)],
            centres: vec![(lat, lon)],
            forests: vec![forests::place_at(lat, lon, None)],
            woods: Default::default(),
            corner: (0, 0),
            metres: vec![1.0],
            streets,
        }
    }

    pub fn build(
        ground: &Ground,
        area: &XZBBox,
        elements: &[ProcessedElement],
        scale: f64,
        geo_at: impl Fn(i32, i32) -> (f64, f64) + Sync,
    ) -> NatureMap {
        let (x0, z0) = (area.min_x().div_euclid(CELL), area.min_z().div_euclid(CELL));
        let width = area.max_x().div_euclid(CELL) - x0 + 1;
        let depth = area.max_z().div_euclid(CELL) - z0 + 1;
        let ((places, forests), (centres, metres)) = (0..width * depth)
            .into_par_iter()
            .map(|i| {
                let x = (x0 + i % width) * CELL + CELL / 2;
                let z = (z0 + i / width) * CELL + CELL / 2;
                let (lat, lon) = geo_at(x, z);
                let p = XZPoint::new(x - area.min_x(), z - area.min_z());
                let level = f64::from(ground.level(p));
                let affine = ground.elevation_affine();
                let ecoregion = ground.ecoregion(p).map(|e| e.id);
                let place = place_at(lat, lon, ecoregion, |m| {
                    affine.as_ref().is_some_and(|a| {
                        level >= a.y_for_metres(m - crate::mini_earth::alt_at(x, z))
                    })
                });
                let forest = forests::place_at(lat, lon, ecoregion);
                // Along both axes, for a turned map.
                let (lat2, lon2) = geo_at(x + CELL, z);
                let east = (lon2 - lon) * lat.to_radians().cos();
                let metres = crate::mini_earth::block_metres(
                    east.hypot(lat2 - lat).to_radians() * EARTH_RADIUS_M / f64::from(CELL),
                    scale,
                );
                ((place, forest), ((lat, lon), metres))
            })
            .unzip();
        NatureMap {
            x0,
            z0,
            width,
            places,
            centres,
            forests,
            woods: leaves::Woods::build(
                elements,
                [area.min_x(), area.min_z(), area.max_x(), area.max_z()],
            ),
            corner: (area.min_x(), area.min_z()),
            metres,
            streets: streets::Streets::build(elements, scale),
        }
    }

    fn cell(&self, x: i32, z: i32) -> usize {
        let cx = (x.div_euclid(CELL) - self.x0).clamp(0, self.width - 1);
        let depth = self.places.len() as i32 / self.width;
        let cz = (z.div_euclid(CELL) - self.z0).clamp(0, depth - 1);
        (cz * self.width + cx) as usize
    }

    /// Metres one block is wide at a point of the `Ground` grid.
    pub fn block_metres(&self, p: XZPoint) -> f64 {
        self.metres[self.cell(p.x + self.corner.0, p.z + self.corner.1)]
    }

    /// What the table says of `feature` at a world block.
    pub fn mix(&self, feature: Feature, x: i32, z: i32) -> Option<&'static Mix> {
        let rule = self.places[self.cell(x, z)][feature as usize];
        (rule != 0).then(|| &RULES[rule as usize - 1].mix)
    }

    /// Every name the job's places list under `feature`.
    pub fn all_names(&self, feature: Feature) -> Vec<&'static str> {
        let mut rules: Vec<u16> = self.places.iter().map(|p| p[feature as usize]).collect();
        rules.sort_unstable();
        rules.dedup();
        let mut names: Vec<&str> = rules
            .into_iter()
            .filter(|&r| r != 0)
            .flat_map(|r| RULES[r as usize - 1].mix.names())
            .collect();
        names.sort_unstable();
        names.dedup();
        names
    }
}

/// A roll of its own for each use at a world block.
fn roll(x: i32, z: i32, salt: i32) -> u64 {
    coord_hash(x ^ salt, z.wrapping_add(salt.rotate_left(16)))
}

/// Every name any place lists under `feature`.
#[cfg(test)]
pub fn every_name(feature: Feature) -> Vec<&'static str> {
    let of = RULES.iter().filter(|r| r.feature == feature as usize);
    let mut names: Vec<&str> = of.flat_map(|r| r.mix.names()).collect();
    names.sort_unstable();
    names.dedup();
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_block_of_the_tropics_is_wider_and_its_hills_flatter() {
        let area = XZBBox::rect_from_min_max(100, 100, 299, 299).unwrap();
        // Blocks as wide as a metre at 54.6 degrees, on ground that rises 45 degrees in blocks.
        let slope = |lat: f64| {
            let degrees = (1.0 / EARTH_RADIUS_M).to_degrees() / 54.6f64.to_radians().cos();
            let geo_at = |x: i32, z: i32| {
                let up = f64::from(z) * degrees * lat.to_radians().cos();
                (lat - up, f64::from(x) * degrees)
            };
            let rows = vec![(0..200).map(|x| x as f32).collect(); 200];
            let ground = Ground::new_elevation_test(rows, 200, 200);
            let map = NatureMap::build(&ground, &area, &[], 1.0, geo_at);
            ground.set_nature(map);
            ground.slope_and_gradient(XZPoint::new(100, 100)).0
        };
        assert!((slope(54.6) - 8.0).abs() < 0.05);
        assert!((slope(0.0) - 8.0 * 54.6f64.to_radians().cos()).abs() < 0.05);
    }

    // Every place of the shared list has street trees, the islands those of the tropics. The
    // studies name none for the far islands left out here; they keep the trees of their nature.
    #[test]
    fn small_islands_plant_like_their_neighbours() {
        let mut bare = Vec::new();
        for line in include_str!("../../tests/regional/places.txt").lines() {
            let f: Vec<&str> = line.split(' ').collect();
            let (lat, lon) = (f[2].parse().unwrap(), f[3].parse().unwrap());
            if at(lat, lon, None, 0.0, Feature::Street).is_none() {
                bare.push(f[1]);
            }
        }
        bare.retain(|p| {
            !"Chatham Raoul LordHowe ThursdayI Jamestown Ascension Tristan Grytviken".contains(p)
        });
        assert_eq!(bare, Vec::<&str>::new());
        let trees = |lat, lon| {
            let mix = at(lat, lon, None, 0.0, Feature::Street).unwrap();
            mix.names().collect::<Vec<_>>()
        };
        let never = |lat, lon, animal| {
            at(lat, lon, None, 0.0, Feature::Never)
                .unwrap()
                .weight(animal)
        };
        let north = ["Tilia", "Acer", "Platanus", "Quercus", "Betula", "Fraxinus"];
        // Martinique, Guadeloupe, Saint Thomas, Male, Port Louis, Singapore, Cayenne, Christmas I.
        for (lat, lon) in [
            (14.6, -61.07),
            (16.24, -61.53),
            (18.34, -64.93),
            (4.175, 73.51),
            (-20.16, 57.5),
            (1.3, 103.85),
            (4.93, -52.33),
            (-10.42, 105.68),
        ] {
            assert!(
                !trees(lat, lon).iter().any(|t| north.contains(t)),
                "{lat} {lon}"
            );
            assert!(never(lat, lon, "panda") > 0, "{lat} {lon}");
            assert!(never(lat, lon, "polar_bear") > 0, "{lat} {lon}");
        }
        assert_eq!(trees(49.19, -2.11), trees(51.5, -0.12), "Jersey as Britain");
        assert_eq!(trees(42.51, 1.52), trees(40.42, -3.7), "Andorra as Spain");
    }

    fn at(lat: f64, lon: f64, eco: Option<u16>, height: f64, f: Feature) -> Option<&'static Mix> {
        let r = place_at(lat, lon, eco, |m| height >= m)[f as usize];
        (r != 0).then(|| &RULES[r as usize - 1].mix)
    }

    #[test]
    fn a_town_without_a_canopy_reading_has_the_usual_trees_of_its_country() {
        let crowns = |lat, lon| at(lat, lon, None, 0.0, Feature::Crowns).unwrap();
        for r in RULES
            .iter()
            .filter(|r| r.feature == Feature::Crowns as usize)
        {
            assert!(
                (1..=100).contains(&r.mix.weight("Street")),
                "{:?}",
                r.countries
            );
            assert!(
                (1..=100).contains(&r.mix.weight("Yards")),
                "{:?}",
                r.countries
            );
            assert!(
                (6..=16).contains(&r.mix.weight("Grown")),
                "{:?}",
                r.countries
            );
        }
        let (mumbai, riyadh) = (crowns(19.06, 72.83), crowns(24.7, 46.7));
        assert!(mumbai.weight("Yards") > 3 * riyadh.weight("Yards"));
    }

    #[test]
    fn every_line_of_the_table_reads() {
        let lines = [
            include_str!("../../assets/regional/nature.tsv"),
            include_str!("../../assets/regional/home.tsv"),
        ];
        let lines = lines.iter().flat_map(|t| t.lines());
        let lines = lines.filter(|l| !l.starts_with('#')).count();
        assert_eq!(RULES.len(), lines);
        assert!(RULES
            .iter()
            .all(|r| r.countries.iter().all(|c| c.len() == 2)));
    }

    #[test]
    fn places_follow_country_box_and_height() {
        let bucharest = at(44.43, 26.10, None, 80.0, Feature::Street).unwrap();
        assert!(bucharest.weight("Tilia") > 10);
        assert_eq!(bucharest.weight("Delonix"), 0);
        // Two boxes of one country, and one country at two heights.
        let new_york = at(40.75, -73.98, None, 10.0, Feature::Street).unwrap();
        assert!(new_york.weight("Platanus") > 10);
        let miami = at(25.9, -80.3, None, 3.0, Feature::Street).unwrap();
        assert!(miami.weight("Sabal") > 10);
        let bogota = at(4.65, -74.08, None, 2550.0, Feature::Street).unwrap();
        let cali = at(3.45, -76.53, None, 1000.0, Feature::Street).unwrap();
        assert!(bogota.weight("Sambucus") > 0 && cali.weight("Sambucus") == 0);
    }

    #[test]
    fn a_mix_rolls_by_weight() {
        let m = Mix::parse("a:3 b:1").unwrap();
        let a = (0..4).filter(|&r| m.pick(r) == "a").count();
        assert_eq!((a, m.pick(3)), (3, "b"));
    }
}
