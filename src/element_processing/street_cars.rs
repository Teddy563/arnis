//! Cars parked along streets, with `--regional-style on`: only where the map gives a parking row
//! along the kerb, and only as the models `--moving-vehicles` drives. No car of blocks stands on
//! a road: those keep to the stalls of car parks (`parking_lots`). At least three blocks of road
//! stay clear beside a parked car.
//!
//! The spots come from the map alone. Whether one is free is read from what stands around it
//! once a tile's elements are built.

use super::highways::highway_block_range;
use super::regional_streets::{drives_on_left, place, unpainted};
use super::road_width::{kerb_sides, parking_orientation};
use super::street_room::crowdable;
use crate::bresenham::bresenham_line;
use crate::land_cover::coord_hash;
use crate::osm_parser::ProcessedElement;
use crate::world_editor::WorldEditor;
use fnv::{FnvHashMap, FnvHashSet};

/// A car's length and the blocks from one spot to the next along the street.
const LENGTH: i32 = 4;
const SPACING: i32 = 6;
/// Blocks of road that stay clear beside a car.
const CLEAR: i32 = 3;
/// Metres kept free either side of the mouth of a street or driveway, and of a crossing.
const CORNER_M: f64 = 5.0;
/// Blocks kept free around a bus stop, and beside the middle of a tram's track.
const BUS_STOP: i32 = 9;
const TRAM: i32 = 2;

/// Where a car may stand: its cells from the nose to the tail, two a row, and the way from the
/// road to the kerb.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Spot {
    rows: [[(i32, i32); 2]; LENGTH as usize],
    out: (i32, i32),
    /// The way the nose points, as Minecraft yaw.
    yaw: f64,
}

/// How many of a hundred spots of a mapped row hold a car.
const SHARE: u64 = 60;

/// The spots along the streets of an area that hold a car.
pub(crate) fn spots(elements: &[ProcessedElement], scale: f64) -> Vec<Spot> {
    // Cars are drawn block for metre.
    if scale < 0.9 {
        return Vec::new();
    }
    let ways = || {
        elements.iter().filter_map(|e| match e {
            ProcessedElement::Way(way) if way.tags.contains_key("highway") => Some(way),
            _ => None,
        })
    };
    // The stretches of road that lead away from a node: where to, how far beside its middle the
    // road reaches, and whose it is.
    #[allow(clippy::type_complexity)]
    let mut arms: FnvHashMap<u64, Vec<((i32, i32), i32, u64)>> = FnvHashMap::default();
    for way in ways() {
        let half = highway_block_range(&way.tags["highway"], &way.tags, scale);
        for w in way.nodes.windows(2) {
            for (from, to) in [(&w[0], &w[1]), (&w[1], &w[0])] {
                arms.entry(from.id)
                    .or_default()
                    .push(((to.x, to.z), half, way.id));
            }
        }
    }
    let barred = barred(elements);
    let mut out = Vec::new();
    for way in ways() {
        let Some(kind) = crowdable(way) else { continue };
        if place(&way.tags).is_none() || unpainted(&way.tags) {
            continue;
        }
        let shares = ["left", "right"].map(|side| {
            let row = parking_orientation(&way.tags, side);
            if row == Some("parallel") {
                SHARE
            } else {
                0
            }
        });
        if shares == [0, 0] {
            continue;
        }
        let kerbs = kerb_sides(kind, &way.tags, scale);
        let left = drives_on_left(&way.tags) == Some(true);
        let half = f64::from(highway_block_range(kind, &way.tags, scale));
        // The side streets, driveways and paths that open into this one, and what is mapped on it:
        // from where to where, and how far off a car stays.
        #[allow(clippy::type_complexity)]
        let mut mouths: Vec<((i32, i32), (i32, i32), f64)> = Vec::new();
        for (i, n) in way.nodes.iter().enumerate() {
            let here = (n.x, n.z);
            if n.tags.contains_key("highway") {
                mouths.push((here, here, half.hypot(CORNER_M * scale + 1.0)));
            }
            for &(to, reach, _) in arms[&n.id].iter().filter(|a| a.2 != way.id) {
                // The same street, which the map cuts here.
                let goes_on = [i.checked_sub(1), Some(i + 1)]
                    .into_iter()
                    .flatten()
                    .filter_map(|k| way.nodes.get(k))
                    .any(|o| {
                        let (a, b) = ((o.x - n.x, o.z - n.z), (to.0 - n.x, to.1 - n.z));
                        let (a, b) = (
                            (f64::from(a.0), f64::from(a.1)),
                            (f64::from(b.0), f64::from(b.1)),
                        );
                        let ends = i == 0 || i + 1 == way.nodes.len();
                        ends && a.0 * b.0 + a.1 * b.1 < -0.85 * a.0.hypot(a.1) * b.0.hypot(b.1)
                    });
                if !goes_on {
                    mouths.push((here, to, f64::from(reach) + CORNER_M * scale + 0.5));
                }
            }
        }
        for w in way.nodes.windows(2) {
            let (a, b) = ((w[0].x, w[0].z), (w[1].x, w[1].z));
            let (dx, dz) = (f64::from(b.0 - a.0), f64::from(b.1 - a.1));
            let len = dx.hypot(dz);
            if len < f64::from(2 * LENGTH) {
                continue;
            }
            let (ux, uz) = (dx / len, dz / len);
            // Along the axis the street runs nearer to, on the world's own grid, so a street cut
            // elsewhere has its cars at the same places.
            let along_x = dx.abs() >= dz.abs();
            let (from, to) = if along_x { (a.0, b.0) } else { (a.1, b.1) };
            let (lo, hi) = (from.min(to) + LENGTH, from.max(to) - LENGTH);
            for first in (lo..=hi).filter(|v| v.rem_euclid(SPACING) == 0) {
                // The middle line's other coordinate at `v`.
                let line = |v: f64| {
                    let t = (v - f64::from(from)) / f64::from(to - from);
                    if along_x {
                        f64::from(a.1) + dz * t
                    } else {
                        f64::from(a.0) + dx * t
                    }
                };
                for (side, share) in [-1i32, 1].into_iter().zip(shares) {
                    // Row by row beside the middle line, so the car lies along a slanting kerb.
                    let mid: [i32; LENGTH as usize] =
                        std::array::from_fn(|i| line(f64::from(first + i as i32)).round() as i32);
                    let at = |v: i32, across: i32| if along_x { (v, across) } else { (across, v) };
                    let h = coord_hash(first * 3 + side, way.id as i32);
                    if h % 100 >= share {
                        continue;
                    }
                    let (own, other) = if side < 0 {
                        (kerbs.0, kerbs.1)
                    } else {
                        (kerbs.1, kerbs.0)
                    };
                    // How far right of the way a cell lies, times the side.
                    let off = |(x, z): (i32, i32)| {
                        f64::from(side) * (f64::from(z - a.1) * ux - f64::from(x - a.0) * uz)
                    };
                    // Which way across leads to this side's kerb.
                    let step = if off(at(first, mid[0] + 1)) > off(at(first, mid[0])) {
                        1
                    } else {
                        -1
                    };
                    let taken = if shares[usize::from(side < 0)] > 0 {
                        2
                    } else {
                        0
                    };
                    let spot = (0..=own + 1).rev().find_map(|k| {
                        let rows = std::array::from_fn(|i| {
                            [k - 1, k].map(|k| at(first + i as i32, mid[i] + step * k))
                        });
                        let cells = || rows.iter().flatten().map(|&c| off(c));
                        let most = cells().fold(f64::MIN, f64::max);
                        let least = cells().fold(f64::MAX, f64::min);
                        (most <= f64::from(own) + 0.5
                            && least + f64::from(other - taken) >= f64::from(CLEAR) - 0.5)
                            .then_some(Spot {
                                rows,
                                out: at(0, step),
                                yaw: 0.0,
                            })
                    });
                    let Some(mut spot) = spot else { continue };
                    let kept_free = spot.rows.iter().flatten().any(|c| {
                        barred.contains(c)
                            || mouths
                                .iter()
                                .any(|&(p, q, keep)| from_line(*c, p, q) < keep)
                    });
                    if kept_free {
                        continue;
                    }
                    // The nose points where the traffic of this side goes, mostly.
                    let on = if (h >> 8 & 7 != 0) == ((side > 0) != left) {
                        1.0
                    } else {
                        -1.0
                    };
                    spot.yaw = (-ux * on).atan2(uz * on).to_degrees();
                    out.push(spot);
                }
            }
        }
    }
    out
}

/// How far a cell lies from the line between two others.
fn from_line(c: (i32, i32), p: (i32, i32), q: (i32, i32)) -> f64 {
    let (dx, dz) = (f64::from(q.0 - p.0), f64::from(q.1 - p.1));
    let (cx, cz) = (f64::from(c.0 - p.0), f64::from(c.1 - p.1));
    let len2 = dx * dx + dz * dz;
    let t = if len2 > 0.0 {
        ((cx * dx + cz * dz) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (cx - dx * t).hypot(cz - dz * t)
}

/// Cells no car stands on: around bus and tram stops and along a tram's track.
fn barred(elements: &[ProcessedElement]) -> FnvHashSet<(i32, i32)> {
    let mut out = FnvHashSet::default();
    let mut bar = |(x, z): (i32, i32), r: i32| {
        out.extend((-r..=r).flat_map(|dx| (-r..=r).map(move |dz| (x + dx, z + dz))));
    };
    for element in elements {
        let tags = element.tags();
        let stop = tags.get("highway").is_some_and(|v| v == "bus_stop")
            || tags.get("railway").is_some_and(|v| v == "tram_stop")
            || tags
                .get("public_transport")
                .is_some_and(|v| v == "platform" || v == "stop_position");
        match element {
            ProcessedElement::Node(n) if stop => bar((n.x, n.z), BUS_STOP),
            ProcessedElement::Way(way) => {
                if stop {
                    way.nodes.iter().for_each(|n| bar((n.x, n.z), BUS_STOP));
                }
                if tags.get("railway").is_some_and(|v| v == "tram") {
                    for w in way.nodes.windows(2) {
                        for (x, _, z) in bresenham_line(w[0].x, 0, w[0].z, w[1].x, 0, w[1].z) {
                            bar((x, z), TRAM);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// Parks the cars of the area `(min_x, max_x, min_z, max_z)` where nothing is in the way.
pub(crate) fn park(
    editor: &mut WorldEditor,
    spots: &[Spot],
    (min_x, max_x, min_z, max_z): (i32, i32, i32, i32),
) {
    if !editor.parked_car_models() || !editor.place_prop(crate::structures::Prop::Car) {
        return;
    }
    for spot in spots {
        // By one cell, so a car over the edge of two tiles is there once.
        let (cx, cz) = spot.rows[2][0];
        if !(min_x..=max_x).contains(&cx) || !(min_z..=max_z).contains(&cz) {
            continue;
        }
        let y = editor.get_absolute_y(cx, 1, cz);
        if free(editor, spot, y) {
            let cells = || spot.rows.iter().flatten();
            let n = f64::from(2 * LENGTH);
            let x = cells().map(|c| f64::from(c.0)).sum::<f64>() / n + 0.5;
            let z = cells().map(|c| f64::from(c.1)).sum::<f64>() / n + 0.5;
            crate::structures::car::park_model_at(
                editor,
                (x, z),
                y,
                spot.yaw,
                coord_hash(cx, cz),
                f64::MAX,
            );
        }
    }
}

/// Whether a car fits a spot with its floor at `y`: level road the walls leave to the street,
/// nothing on it, lanes to drive past, no crossing by it and no door or gate before it. The
/// row itself lies beside the lanes, so it is no carriageway.
fn free(editor: &WorldEditor, spot: &Spot, y: i32) -> bool {
    let road = |x: i32, z: i32| {
        editor
            .street_room()
            .is_none_or(|r| !r.gives_up(x, z) && !r.footway().contains(x, z))
            && !editor.on_mapped_path(x, z)
            && (0..3).all(|dy| editor.get_block_absolute(x, y + dy, z).is_none())
    };
    let gate = |x: i32, z: i32| {
        editor.is_barrier(x, z)
            && (-1..=2).any(|dy| {
                editor
                    .get_block_absolute(x, y + dy, z)
                    .is_some_and(|b| b.name().ends_with("_fence_gate"))
            })
    };
    spot.rows.iter().flatten().all(|&(x, z)| {
        let (ox, oz) = spot.out;
        (0..=CLEAR).all(|k| road(x - ox * k, z - oz * k))
            && editor.on_carriageway(x - ox * CLEAR, z - oz * CLEAR)
            && editor.get_absolute_y(x, 1, z) == y
            && !editor.near_crossing(x, z)
            && (0..=5).all(|k| {
                let c = (x + ox * k, z + oz * k);
                !editor.in_door_way(c.0, c.1) && !gate(c.0, c.1)
            })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::element_processing::building_test_support::tag_map;
    use crate::osm_parser::{ProcessedNode, ProcessedWay};

    fn street(id: u64, points: &[(i32, i32)], tags: &[(&str, &str)]) -> ProcessedElement {
        ProcessedElement::Way(ProcessedWay {
            id,
            nodes: points
                .iter()
                .map(|&(x, z)| ProcessedNode {
                    // One id a place, so ways that touch share the node.
                    id: 1 + coord_hash(x, z) % 1_000_000,
                    tags: Default::default(),
                    x,
                    z,
                })
                .collect(),
            tags: tag_map(tags),
        })
    }

    const TOWN: (&str, &str) = ("arnis:road", "RO t");
    const HOME: (&str, &str) = ("highway", "residential");

    #[test]
    fn models_stand_in_mapped_rows_and_leave_the_road_clear() {
        let row = [
            HOME,
            TOWN,
            ("parking:right", "lane"),
            ("parking:left", "no"),
        ];
        for to in [(400, 0), (400, 60), (0, 400), (-90, -400)] {
            let cars = spots(&[street(1, &[(0, 0), to], &row)], 1.0);
            assert!(cars.len() > 20, "{to:?}: {}", cars.len());
            let len = f64::from(to.0).hypot(f64::from(to.1));
            let kerb = f64::from(kerb_sides("residential", &tag_map(&row), 1.0).1);
            for &(x, z) in cars.iter().flat_map(|c| c.rows.iter().flatten()) {
                let right = (f64::from(z * to.0) - f64::from(x * to.1)) / len;
                assert!(right > 0.0 && right <= kerb + 0.51, "{to:?}: {right}");
            }
            let cells: std::collections::HashSet<_> =
                cars.iter().flat_map(|c| c.rows.iter().flatten()).collect();
            assert_eq!(cells.len(), cars.len() * 8, "cars overlap");
        }
    }

    #[test]
    fn a_street_cut_elsewhere_keeps_its_cars() {
        let tags = [HOME, TOWN, ("parking:right", "lane")];
        let whole = spots(&[street(1, &[(0, 0), (400, 0)], &tags)], 1.0);
        let part = spots(&[street(1, &[(100, 0), (400, 0)], &tags)], 1.0);
        let east = |cars: &[Spot]| {
            let far = |c: &&Spot| c.rows.iter().flatten().all(|&(x, _)| x > 120);
            cars.iter().filter(far).cloned().collect::<Vec<_>>()
        };
        assert!(!east(&whole).is_empty());
        assert_eq!(east(&whole), east(&part));
    }

    #[test]
    fn no_car_where_the_map_gives_no_row_nor_at_a_corner() {
        let count =
            |tags: &[(&str, &str)]| spots(&[street(1, &[(0, 0), (3000, 0)], tags)], 1.0).len();
        let lane = ("parking:both", "lane");
        assert!(count(&[HOME, TOWN, lane]) > 100);
        assert_eq!(count(&[HOME, TOWN]), 0, "nothing mapped");
        assert_eq!(count(&[HOME, TOWN, ("parking:both", "no")]), 0);
        assert_eq!(count(&[HOME, lane]), 0, "without the style");
        assert_eq!(count(&[("highway", "pedestrian"), TOWN, lane]), 0);
        let row = [HOME, TOWN, ("parking:right", "lane")];
        let cars = spots(
            &[
                street(1, &[(0, 0), (100, 0), (200, 0)], &row),
                street(2, &[(100, 0), (100, 60)], &[("highway", "footway")]),
            ],
            1.0,
        );
        assert!(!cars.is_empty());
        assert!(cars
            .iter()
            .flat_map(|c| c.rows.iter().flatten())
            .all(|c| (c.0 - 100).abs() > 5));
    }

    #[test]
    fn cars_keep_off_bus_stops_tram_tracks_and_the_mouths_of_wide_streets() {
        let row = [HOME, TOWN, ("parking:right", "lane")];
        let along = |others: &[ProcessedElement]| -> Vec<(i32, i32)> {
            let mut all = vec![street(1, &[(0, 0), (100, 0), (200, 0)], &row)];
            all.extend(others.iter().cloned());
            let cars = spots(&all, 1.0);
            cars.iter()
                .flat_map(|c| c.rows.iter().flatten().copied())
                .collect()
        };
        assert!(along(&[]).iter().any(|c| (c.0 - 50).abs() < 6));
        let stop = ProcessedElement::Node(ProcessedNode {
            id: 9,
            tags: crate::osm_parser::NodeTags::from(tag_map(&[("highway", "bus_stop")])),
            x: 50,
            z: 6,
        });
        let near_stop = along(&[stop]);
        assert!(!near_stop.is_empty() && near_stop.iter().all(|c| (c.0 - 50).abs() > BUS_STOP));
        let tram = street(3, &[(0, 1), (200, 1)], &[("railway", "tram")]);
        assert!(along(&[tram]).iter().all(|c| c.1 > 1 + TRAM));
        let wide = [("highway", "primary"), TOWN, ("lanes", "6")];
        let half = highway_block_range("primary", &tag_map(&wide), 1.0);
        let by_wide = along(&[street(2, &[(100, 0), (100, 90)], &wide)]);
        assert!(!by_wide.is_empty() && by_wide.iter().all(|c| (c.0 - 100).abs() >= half + 5));
        // Where a street comes in at a sharp angle the corner lies far from the junction.
        let side = [("highway", "secondary"), TOWN];
        let sharp = along(&[street(2, &[(100, 0), (160, 30)], &side)]);
        let half = f64::from(highway_block_range("secondary", &tag_map(&side), 1.0));
        assert!(sharp
            .iter()
            .all(|&c| from_line(c, (100, 0), (160, 30)) >= half + 5.0));
        // The map cuts a street where it likes: that is no corner.
        let cut = spots(
            &[
                street(1, &[(0, 0), (52, 0)], &row),
                street(2, &[(52, 0), (200, 0)], &row),
            ],
            1.0,
        );
        assert!(cut
            .iter()
            .flat_map(|c| c.rows.iter().flatten())
            .any(|c| (c.0 - 52).abs() < 8));
    }

    #[test]
    fn a_car_lies_along_its_kerb() {
        let row = [HOME, TOWN, ("parking:right", "lane")];
        for to in [(400, 0), (400, 130), (400, 390), (-90, 400)] {
            let len = f64::from(to.0).hypot(f64::from(to.1));
            for car in spots(&[street(1, &[(0, 0), to], &row)], 1.0) {
                let off = car.rows.map(|r| {
                    let o = r.map(|(x, z)| (f64::from(z * to.0) - f64::from(x * to.1)) / len);
                    o[0].max(o[1])
                });
                let spread = off.iter().fold(f64::MIN, |a, &b| a.max(b))
                    - off.iter().fold(f64::MAX, |a, &b| a.min(b));
                assert!(spread <= 1.0, "{to:?}: {off:?}");
            }
        }
    }

    #[test]
    fn a_street_holds_models_and_never_a_block_of_a_car() {
        let row = [HOME, TOWN, ("parking:both", "lane")];
        let cars = spots(&[street(1, &[(10, 50), (190, 50)], &row)], 1.0);
        let area = crate::coordinate_system::cartesian::XZBBox::rect_from_xz_lengths(200.0, 100.0)
            .unwrap();
        let ll = crate::coordinate_system::geographic::LLBBox::new(0.0, 0.0, 1.0, 1.0).unwrap();
        for models in [false, true] {
            let mut editor = WorldEditor::new("test_world".into(), &area, ll);
            let mut road = crate::floodfill_cache::CoordinateBitmap::new(&area);
            // The lanes; the rows lie beside them.
            let kerb = kerb_sides("residential", &tag_map(&row), 1.0).1;
            for x in 0..200 {
                for z in 52 - kerb..=48 + kerb {
                    road.set(x, z);
                }
            }
            editor.set_carriageway(std::sync::Arc::new(road));
            editor.set_parked_car_models(models);
            park(&mut editor, &cars, (0, 200, 0, 100));
            for x in 0..200 {
                for z in 0..100 {
                    for y in 1..5 {
                        assert!(editor
                            .get_block_absolute(x, editor.get_absolute_y(x, y, z), z)
                            .is_none());
                    }
                }
            }
            assert_eq!(
                editor.entities_of("minecraft:item_display").len() > 5,
                models
            );
        }
    }
}
