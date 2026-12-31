//! The biome of every water's surface (`--regional-style on` with the vanilla bed), on the game's
//! 4 x 4 cells. A river, a lake, a bay or a harbour has one colour throughout. A lukewarm or a
//! cold sea takes its own only in open water, on a winding line far from every shore; a warm one
//! has it from the beach on and fades to a river's in steps round the river's mouth.
//! One table a job, read by the chunk writer, the bed, the reefs and the wrecks alike.

use crate::climate::Climate;
use crate::coordinate_system::cartesian::{XZBBox, XZPoint};
use crate::coordinate_system::geographic::LLBBox;
use crate::ground::Ground;
use crate::land_cover::LC_WATER;
use crate::water_depth::{chamfer_3_4_dt, noise};
use rayon::prelude::*;

/// Blocks a side of a biome cell.
const CELL: i32 = 4;
/// Least water columns of a cell's 16 for the cell to be water: with one left to the land, a
/// row of teeth in the land's water colour stood along every shore of a warm sea.
const WET: usize = 1;
/// A reef lies within this many blocks of water that is this far from any shore: in no harbour,
/// creek or river's mouth. Together less than those 96.
const REEF: (u8, u8) = (40, 50);
/// How far from a river's water a warm sea turns lukewarm, and warm.
const MOUTH: (f32, f32) = (34.0, 52.0);

/// Where the sea is warm enough for reefs all year: (longitude, southern, northern latitude),
/// a curve through the known limits of coral, read off by hand. Cold currents cut it short off
/// Peru, Namibia, Morocco and California; the Red Sea, the Gulf and Japan reach past 23.5.
const WARM: [(f64, f64, f64); 26] = [
    (-180.0, -26.0, 28.0),
    (-155.0, -24.0, 22.5),
    (-130.0, -24.0, 20.0),
    (-112.0, -20.0, 23.5),
    (-97.0, -10.0, 26.0),
    (-82.0, -4.0, 27.0),
    (-78.0, -4.0, 28.0),
    (-64.0, -20.0, 32.5),
    (-48.0, -24.0, 24.0),
    (-35.0, -18.0, 20.0),
    (-22.0, -12.0, 17.0),
    (-15.0, -9.0, 14.5),
    (5.0, -8.0, 12.0),
    (13.0, -13.0, 14.0),
    (30.0, -28.5, 29.8),
    (35.0, -28.0, 29.8),
    (48.0, -26.0, 30.3),
    (57.0, -24.0, 26.0),
    (72.0, -24.0, 23.0),
    (92.0, -24.0, 22.5),
    (113.0, -29.0, 22.5),
    (122.0, -19.0, 26.0),
    (131.0, -16.0, 32.5),
    (142.0, -18.0, 30.0),
    (153.0, -28.0, 28.0),
    (180.0, -26.0, 28.0),
];

/// The sea's biome at a place, whatever the shore: smooth curves over the globe, winding by a
/// few hundred blocks, so no cell of a climate map shows in the water.
fn sea_at(lat: f64, lon: f64, x: i32, z: i32) -> &'static str {
    let (fx, fz) = (f64::from(x), f64::from(z));
    let wind = 0.003
        * (noise(fx, fz, 900.0, 7001)
            + 0.4 * noise(fx, fz, 230.0, 7002)
            + 0.08 * noise(fx, fz, 41.0, 7003));
    let lat = lat + wind;
    let lon = lon.clamp(-180.0, 179.999);
    let i = WARM
        .partition_point(|w| w.0 <= lon)
        .clamp(1, WARM.len() - 1);
    let (a, b) = (WARM[i - 1], WARM[i]);
    let t = (lon - a.0) / (b.0 - a.0);
    let t = t * t * (3.0 - 2.0 * t);
    if lat > a.1 + (b.1 - a.1) * t && lat < a.2 + (b.2 - a.2) * t {
        "minecraft:warm_ocean"
    } else if lat.abs() < 40.0 {
        "minecraft:lukewarm_ocean"
    } else if lat.abs() < 52.0 {
        "minecraft:ocean"
    } else {
        "minecraft:cold_ocean"
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Water {
    Dry,
    Inland,
    Sea,
}

#[derive(Clone, Copy)]
struct Cell {
    surface: &'static str,
    /// The sea's own biome under it.
    sea: &'static str,
    open: bool,
}

pub struct WaterBiomes {
    /// World cell of the first entry.
    x0: i32,
    z0: i32,
    width: usize,
    /// World position of the ground's first column.
    origin: (i32, i32),
    /// None on land.
    cells: Vec<Option<Cell>>,
}

impl WaterBiomes {
    pub fn find(ground: &Ground, area: &XZBBox, bbox: &LLBBox) -> Self {
        let origin = (area.min_x(), area.min_z());
        let (x0, z0) = (origin.0.div_euclid(CELL), origin.1.div_euclid(CELL));
        let width = (area.max_x().div_euclid(CELL) - x0 + 1) as usize;
        let height = (area.max_z().div_euclid(CELL) - z0 + 1) as usize;
        let at = |x: i32, z: i32| XZPoint::new(x - origin.0, z - origin.1);
        let sea_y = ground.sea_surface_max_y();
        let kinds: Vec<Water> = (0..width * height)
            .into_par_iter()
            .map(|i| {
                let (cx, cz) = (x0 + (i % width) as i32, z0 + (i / width) as i32);
                let (mut wet, mut inland) = (0, 0);
                for k in 0..16 {
                    let (x, z) = (cx * CELL + k % 4, cz * CELL + k / 4);
                    if x < area.min_x() || x > area.max_x() || z < area.min_z() || z > area.max_z()
                    {
                        continue;
                    }
                    let c = at(x, z);
                    let water = ground.cover_class(c) == LC_WATER
                        || ground.water_mapped(c) && ground.slope(c) <= 4;
                    if water {
                        wet += 1;
                        let high = sea_y.is_some_and(|s| ground.level(c) > s);
                        inland += usize::from(high || ground.inland_water_near(c));
                    }
                }
                match wet {
                    0..WET => Water::Dry,
                    _ if inland * 2 >= wet => Water::Inland,
                    _ => Water::Sea,
                }
            })
            .collect();
        // In thirds of a cell.
        let far = |seed: &(dyn Fn(usize) -> bool + Sync)| {
            let mut d: Vec<u8> = (0..width * height)
                .into_par_iter()
                .map(|i| if seed(i) { 0 } else { u8::MAX })
                .collect();
            chamfer_3_4_dt(&mut d, width, height);
            d
        };
        let thirds = |blocks: u8| blocks / CELL as u8 * 3;
        let shore = far(&|i| kinds[i] != Water::Sea);
        let open = far(&|i| shore[i] >= thirds(REEF.1));
        // A ditch at the beach is no river's mouth: three cells wide at least.
        let river = far(&|i| {
            let (x, z) = (i % width, i / width);
            let beside = [i.wrapping_sub(1), i + 1, i.wrapping_sub(width), i + width];
            (1..width - 1).contains(&x)
                && (1..height - 1).contains(&z)
                && kinds[i] == Water::Inland
                && beside.iter().all(|&n| kinds[n] != Water::Dry)
        });
        let river = smooth(&river, width, height);
        let place = |x: i32, z: i32| {
            ground.position(at(x, z)).unwrap_or_else(|| {
                let u =
                    f64::from(x - area.min_x()) / f64::from((area.max_x() - area.min_x()).max(1));
                let v =
                    f64::from(z - area.min_z()) / f64::from((area.max_z() - area.min_z()).max(1));
                crate::mini_earth::real_place(
                    bbox.max().lat() + (bbox.min().lat() - bbox.max().lat()) * v,
                    bbox.min().lng() + (bbox.max().lng() - bbox.min().lng()) * u,
                )
            })
        };
        let cells = (0..width * height)
            .into_par_iter()
            .map(|i| {
                if kinds[i] == Water::Dry {
                    return None;
                }
                let x = (x0 + (i % width) as i32) * CELL + 2;
                let z = (z0 + (i / width) as i32) * CELL + 2;
                let (lat, lon) = place(x, z);
                let (fx, fz) = (f64::from(x), f64::from(z));
                // A frozen country's edge winds too.
                let sway = |salt| (40.0 * noise(fx, fz, 60.0, salt)) as i32;
                let frozen = lat.abs() >= 60.0
                    && matches!(
                        ground.climate_at(at(x + sway(7004), z + sway(7005))),
                        Climate::Tundra | Climate::IceCap
                    );
                let sea = if frozen {
                    "minecraft:frozen_ocean"
                } else {
                    sea_at(lat, lon, x, z)
                };
                let wind = (14.0 * noise(fx, fz, 88.0, 7006)
                    + 10.0 * noise(fx, fz, 31.0, 7007)
                    + 10.0 * noise(fx, fz, 9.0, 7008)) as f32;
                let surface = match (kinds[i], sea) {
                    (Water::Inland, "minecraft:frozen_ocean") => "minecraft:frozen_river",
                    (Water::Inland, _) => "minecraft:river",
                    (_, "minecraft:frozen_ocean") => sea,
                    (_, "minecraft:warm_ocean") => match river[i] + wind {
                        d if d < MOUTH.0 => "minecraft:ocean",
                        d if d < MOUTH.1 => "minecraft:lukewarm_ocean",
                        _ => sea,
                    },
                    _ => sea,
                };
                Some(Cell {
                    surface,
                    sea,
                    open: open[i] <= thirds(REEF.0),
                })
            })
            .collect();
        Self {
            x0,
            z0,
            width,
            origin,
            cells,
        }
    }

    fn cell(&self, coord: XZPoint) -> Option<Cell> {
        let i = (coord.x + self.origin.0).div_euclid(CELL) - self.x0;
        let j = (coord.z + self.origin.1).div_euclid(CELL) - self.z0;
        if i < 0 || j < 0 || i as usize >= self.width {
            return None;
        }
        *self.cells.get(j as usize * self.width + i as usize)?
    }

    /// The biome of the water's surface over a ground coordinate, none on land.
    pub fn surface(&self, coord: XZPoint) -> Option<&'static str> {
        self.cell(coord).map(|c| c.surface)
    }

    /// The sea's own biome there, whatever the surface shows.
    pub fn sea(&self, coord: XZPoint) -> Option<&'static str> {
        self.cell(coord).map(|c| c.sea)
    }

    /// Whether a reef may grow there: a warm sea, open or on an open coast.
    pub fn holds_reef(&self, coord: XZPoint) -> bool {
        self.cell(coord)
            .is_some_and(|c| c.open && c.surface == "minecraft:warm_ocean")
    }
}

/// Distances in blocks from thirds of a cell, their creases smoothed over 3 cells either way.
fn smooth(d: &[u8], width: usize, height: usize) -> Vec<f32> {
    let mut out: Vec<f32> = d
        .iter()
        .map(|&d| f32::from(d) / 3.0 * CELL as f32)
        .collect();
    for (len, lines, step, next) in [(width, height, 1, width), (height, width, width, 1)] {
        let mut line = vec![0.0; len];
        for l in 0..lines {
            for (k, v) in line.iter_mut().enumerate() {
                *v = out[l * next + k * step];
            }
            for k in 0..len {
                let (a, b) = (k.saturating_sub(3), (k + 3).min(len - 1));
                out[l * next + k * step] = line[a..=b].iter().sum::<f32>() / (b - a + 1) as f32;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warm_seas_are_where_corals_grow() {
        let at = |lat, lon| sea_at(lat, lon, 0, 0).trim_start_matches("minecraft:");
        for (lat, lon) in [
            (12.1, -68.9),  // Willemstad
            (-6.16, 39.19), // Zanzibar
            (27.2, 33.9),   // Hurghada
            (-16.9, 145.8), // Cairns
            (24.55, -81.8), // Key West
            (26.2, 127.7),  // Okinawa
        ] {
            assert_eq!(at(lat, lon), "warm_ocean", "{lat} {lon}");
        }
        for (lat, lon) in [
            (36.8, -2.4),   // Almeria, a dry coast but no coral
            (-12.1, -77.1), // Lima
            (-22.9, 14.4),  // Walvis Bay
            (31.5, -9.8),   // Essaouira
            (35.5, 24.0),   // Chania
            (-33.9, 151.2), // Sydney
        ] {
            assert_eq!(at(lat, lon), "lukewarm_ocean", "{lat} {lon}");
        }
        assert_eq!(at(44.2, 28.7), "ocean");
        assert_eq!(at(57.0, -4.0), "cold_ocean");
    }

    /// A coast with a river's mouth, 700 x 500: land north of z = 120, a river 40 wide in it.
    fn coast(lat: f64, lon: f64) -> (WaterBiomes, impl Fn(i32, i32) -> bool) {
        let river = |x: i32, z: i32| z < 120 && (330..370).contains(&x);
        let ground = crate::ground::test_support::ground_with_sea_and_river(
            700,
            500,
            |x, z| z >= 120 || river(x as i32, z as i32),
            |x, z| river(x as i32, z as i32),
        );
        let area = XZBBox::rect_from_min_max(0, 0, 699, 499).unwrap();
        let bbox = LLBBox::new(lat, lon, lat + 0.004, lon + 0.006).unwrap();
        (WaterBiomes::find(&ground, &area, &bbox), river)
    }

    #[test]
    fn a_cool_sea_is_one_colour_from_the_shore_out() {
        for (lat, lon) in [(36.8, -2.4), (57.0, -4.0)] {
            let (map, _) = coast(lat, lon);
            let at = |x, z| map.surface(XZPoint::new(x, z));
            assert_eq!(at(60, 126), at(60, 480), "{lat}");
            assert_eq!(at(350, 50), Some("minecraft:river"));
        }
    }

    #[test]
    fn a_warm_sea_is_warm_from_the_beach_and_plain_by_a_river() {
        let (map, river) = coast(12.1, -68.9);
        let at = |x, z| map.surface(XZPoint::new(x, z));
        assert_eq!(at(60, 126), Some("minecraft:warm_ocean"));
        assert_eq!(at(350, 126), Some("minecraft:ocean"));
        assert_eq!(at(350, 50), Some("minecraft:river"));
        assert_eq!(at(350, 300), Some("minecraft:warm_ocean"));
        assert_eq!(at(200, 40), None);
        for z in (0..110).step_by(4) {
            assert!(
                river(350, z) && at(350, z) == Some("minecraft:river"),
                "one colour"
            );
        }
        assert_eq!(map.sea(XZPoint::new(350, 50)), Some("minecraft:warm_ocean"));
        assert!(map.holds_reef(XZPoint::new(60, 140)) && map.holds_reef(XZPoint::new(350, 300)));
        assert!(!map.holds_reef(XZPoint::new(350, 50)) && !map.holds_reef(XZPoint::new(350, 130)));
    }
}
