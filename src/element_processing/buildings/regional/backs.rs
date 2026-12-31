//! Back houses: small ones in a yard, behind the houses that face the street. They are sheds,
//! workshops and extensions, and take one storey or two whatever the street in front has.

use super::*;

/// No way comes this close to the walls of a back house, in metres.
const FAR_M: f64 = 18.0;
/// The house in front has one this close,
const FRONT_M: f64 = 14.0;
/// and its middle is this close to the back house's.
const BEHIND_M: f64 = 40.0;
/// Largest footprint of a back house of one storey, and of two, in square metres.
const ONE_STOREY_M2: f64 = 60.0;
const TWO_STOREYS_M2: f64 = 110.0;

/// Points on the streets and paths of the map, by squares of `CELL` blocks.
pub(super) struct Ways {
    points: FnvHashMap<(i32, i32), Vec<(i32, i32)>>,
    scale: f64,
}

impl Ways {
    const CELL: i32 = 32;

    pub fn new(elements: &[ProcessedElement], scale: f64) -> Self {
        let mut points: FnvHashMap<_, Vec<_>> = FnvHashMap::default();
        for e in elements {
            let ProcessedElement::Way(way) = e else {
                continue;
            };
            let tag = |k: &str| way.tags.get(k).map(String::as_str);
            // Lanes and alleys the map calls service roads are streets too, driveways are not.
            let walked = tag("highway").is_some_and(|h| {
                !matches!(h, "proposed" | "construction" | "corridor")
                    && (h != "service" || tag("service").is_none_or(|s| s == "alley"))
            });
            if !walked || tag("tunnel").is_some_and(|t| t != "no") {
                continue;
            }
            for w in way.nodes.windows(2) {
                let (dx, dz) = (w[1].x - w[0].x, w[1].z - w[0].z);
                let steps = (dx.abs().max(dz.abs()) / 2).max(1);
                for i in 0..=steps {
                    let (x, z) = (w[0].x + dx * i / steps, w[0].z + dz * i / steps);
                    let cell = (x.div_euclid(Self::CELL), z.div_euclid(Self::CELL));
                    points.entry(cell).or_default().push((x, z));
                }
            }
        }
        Self { points, scale }
    }

    /// Whether a way comes within `metres` of a box.
    fn near(&self, (x0, z0, x1, z1): (i32, i32, i32, i32), metres: f64) -> bool {
        let reach = metres * self.scale;
        let r = reach.ceil() as i32;
        let cells =
            |a: i32, b: i32| (a - r).div_euclid(Self::CELL)..=(b + r).div_euclid(Self::CELL);
        cells(x0, x1)
            .flat_map(|cx| cells(z0, z1).map(move |cz| (cx, cz)))
            .filter_map(|cell| self.points.get(&cell))
            .flatten()
            .any(|&(x, z)| {
                let (dx, dz) = (x - x.clamp(x0, x1), z - z.clamp(z0, z1));
                f64::from(dx).hypot(f64::from(dz)) < reach
            })
    }

    /// The most storeys of a building that stands behind another; None where it is no back house.
    pub fn most_storeys(
        &self,
        fabric: &fabric::Fabric,
        extent: (i32, i32, i32, i32),
        area_m2: f64,
    ) -> Option<f64> {
        if area_m2 >= TWO_STOREYS_M2 || self.near(extent, FAR_M) {
            return None;
        }
        let front = |lot: &fabric::Lot| lot.area_m2 > area_m2 && self.near(lot.extent, FRONT_M);
        let most = if area_m2 < ONE_STOREY_M2 { 1.0 } else { 2.0 };
        fabric
            .within(extent, BEHIND_M * self.scale)
            .any(front)
            .then_some(most)
    }
}
