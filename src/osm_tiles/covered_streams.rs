//! Streams that run piped under a town but are mapped open: a short chain of them between
//! two culverts, with buildings close along it, is marked as a culvert itself.
//!
//! The answer must be the same in neighbouring runs, so it is taken from whole ways as the
//! archive holds them, before any clipping, and the tiles a chain or its surroundings reach
//! are read too.

use std::collections::{HashMap, HashSet};

use super::{Collected, Tags, COORD_SCALE, ZOOM};
use crate::coordinate_system::geographic::LLBBox;
use crate::overture::pmtiles;

/// A longer chain stays open: an open stream with a culvert at each end can be any length.
const MAX_CHAIN_M: f64 = 1000.0;
/// A point of the chain this close to a building counts as built along.
const NEAR_M: f64 = 8.0;
/// Share of a chain's length that must be built along.
const BUILT_SHARE: f64 = 0.45;
/// How far apart the chain is sampled.
const STEP_M: f64 = 3.0;

type Point = (i32, i32);

fn tag<'a>(tags: &'a Tags, key: &str) -> Option<&'a str> {
    tags.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

fn underground(tags: &Tags) -> bool {
    let tags: HashMap<String, String> = tags.iter().cloned().collect();
    crate::element_processing::waterways::is_underground_waterway(&tags)
}

fn open_stream(tags: &Tags) -> bool {
    matches!(
        tag(tags, "waterway"),
        Some("stream" | "ditch" | "drain" | "brook")
    ) && !underground(tags)
}

/// Metres east and north per coordinate unit at `lat`.
fn metres(lat: i32) -> (f64, f64) {
    let north = 111_320.0 / COORD_SCALE;
    (
        north * (f64::from(lat) / COORD_SCALE).to_radians().cos(),
        north,
    )
}

fn tile_of((lat, lon): Point) -> Option<(u32, u32)> {
    let (lat, lon) = (f64::from(lat) / COORD_SCALE, f64::from(lon) / COORD_SCALE);
    let point = LLBBox::new(lat, lon, lat + 1e-7, lon + 1e-7).ok()?;
    let (x, _, y, _) = pmtiles::tile_range(&point, ZOOM);
    Some((x, y))
}

fn length_m(points: &[Point]) -> f64 {
    points
        .windows(2)
        .map(|w| {
            let (east, north) = metres(w[0].0);
            (f64::from(w[1].1 - w[0].1) * east).hypot(f64::from(w[1].0 - w[0].0) * north)
        })
        .sum()
}

/// Everything read for judging chains: the area's own data and the tiles beyond it.
struct View<'a, F> {
    own: &'a Collected,
    more: Collected,
    loaded: HashSet<(u32, u32)>,
    load: F,
    /// Way end -> the waterways that end there.
    ends: HashMap<Point, Vec<u64>>,
}

impl<F: FnMut(&[(u32, u32)]) -> Option<Collected>> View<'_, F> {
    fn way(&self, id: u64) -> Option<&super::WayBody> {
        self.own.ways.get(&id).or_else(|| self.more.ways.get(&id))
    }

    fn index(&mut self) {
        let mut ends: HashMap<Point, Vec<u64>> = HashMap::new();
        let extra = self
            .more
            .ways
            .iter()
            .filter(|(id, _)| !self.own.ways.contains_key(id));
        for (&id, (_, tags, points)) in self.own.ways.iter().chain(extra) {
            if tag(tags, "waterway").is_some() && points.len() >= 2 {
                for p in [points[0], points[points.len() - 1]] {
                    ends.entry(p).or_default().push(id);
                }
            }
        }
        self.ends = ends;
    }

    /// Reads the tiles of `points` not read yet; false when they cannot be had.
    fn need(&mut self, points: impl IntoIterator<Item = Point>) -> bool {
        let mut missing: Vec<(u32, u32)> = points
            .into_iter()
            .filter_map(tile_of)
            .filter(|t| !self.loaded.contains(t))
            .collect();
        missing.sort_unstable();
        missing.dedup();
        if missing.is_empty() {
            return true;
        }
        let Some(got) = (self.load)(&missing) else {
            return false;
        };
        self.more.ways.extend(got.ways);
        self.more.relations.extend(got.relations);
        self.loaded.extend(missing);
        self.index();
        true
    }

    /// The open streams joined end to end with `seed`, and their length; `None` past
    /// [`MAX_CHAIN_M`] or where a tile cannot be read.
    fn chain(&mut self, seed: u64) -> (Vec<u64>, Option<f64>) {
        let mut chain = vec![seed];
        let mut length = 0.0;
        let mut at = 0;
        while at < chain.len() {
            let Some((_, _, points)) = self.way(chain[at]) else {
                break;
            };
            at += 1;
            length += length_m(points);
            let ends = [points[0], points[points.len() - 1]];
            if length > MAX_CHAIN_M || !self.need(ends) {
                return (chain, None);
            }
            for p in ends {
                for id in self.ends.get(&p).cloned().unwrap_or_default() {
                    if !chain.contains(&id) && self.way(id).is_some_and(|w| open_stream(&w.1)) {
                        chain.push(id);
                    }
                }
            }
        }
        (chain, Some(length))
    }

    /// Whether every loose end of `chain` runs into a culvert. A ring has none.
    fn between_culverts(&self, chain: &[u64]) -> bool {
        let mut count: HashMap<Point, usize> = HashMap::new();
        for points in chain.iter().filter_map(|&id| self.way(id)).map(|w| &w.2) {
            for p in [points[0], points[points.len() - 1]] {
                *count.entry(p).or_default() += 1;
            }
        }
        let loose: Vec<Point> = count
            .into_iter()
            .filter(|c| c.1 == 1)
            .map(|c| c.0)
            .collect();
        loose.len() >= 2
            && loose.iter().all(|p| {
                self.ends.get(p).is_some_and(|ids| {
                    ids.iter()
                        .any(|&id| self.way(id).is_some_and(|w| underground(&w.1)))
                })
            })
    }

    /// The share of `chain` within [`NEAR_M`] of a building; `None` where a tile cannot be read.
    fn built_share(&mut self, chain: &[u64]) -> Option<f64> {
        let mut samples: Vec<Point> = Vec::new();
        for id in chain {
            let points = self.way(*id)?.2.clone();
            for w in points.windows(2) {
                let n = (length_m(w) / STEP_M).ceil().max(1.0) as i32;
                for s in 0..n {
                    let f = (f64::from(s) + 0.5) / f64::from(n);
                    let mix = |a: i32, b: i32| a + (f64::from(b - a) * f) as i32;
                    samples.push((mix(w[0].0, w[1].0), mix(w[0].1, w[1].1)));
                }
            }
        }
        let (east, north) = metres(samples.first()?.0);
        let (dlat, dlon) = ((NEAR_M / north) as i32, (NEAR_M / east) as i32);
        let around = samples.iter().flat_map(|&(lat, lon)| {
            [(-1, -1), (-1, 1), (1, -1), (1, 1)].map(|(a, b)| (lat + a * dlat, lon + b * dlon))
        });
        if !self.need(around.collect::<Vec<_>>()) {
            return None;
        }

        // Only buildings that reach the chain's own extent.
        let extent = super::Extent::of(&samples)?;
        let extent = super::Extent {
            min_lat: extent.min_lat - dlat,
            min_lon: extent.min_lon - dlon,
            max_lat: extent.max_lat + dlat,
            max_lon: extent.max_lon + dlon,
        };
        let mut outlines: Vec<&[Point]> = Vec::new();
        for c in [self.own, &self.more] {
            let members: HashSet<u64> = c
                .relations
                .values()
                .filter(|(tags, _)| super::is_building(tags))
                .flat_map(|(_, m)| m.iter().map(|m| m.0))
                .collect();
            outlines.extend(c.ways.iter().filter_map(|(id, (_, tags, points))| {
                ((super::is_building(tags) || members.contains(id))
                    && super::Extent::of(points).is_some_and(|e| e.intersects(&extent)))
                .then_some(points.as_slice())
            }));
        }

        let near = |&(lat, lon): &Point| {
            let at = |p: Point| (f64::from(p.1 - lon) * east, f64::from(p.0 - lat) * north);
            outlines.iter().any(|ring| {
                let mut inside = false;
                let closed = ring.first() == ring.last();
                ring.windows(2).any(|w| {
                    let ((ax, ay), (bx, by)) = (at(w[0]), at(w[1]));
                    if closed && (ay > 0.0) != (by > 0.0) && 0.0 < (bx - ax) * -ay / (by - ay) + ax
                    {
                        inside = !inside;
                    }
                    let (dx, dy) = (bx - ax, by - ay);
                    let square = dx * dx + dy * dy;
                    let t = if square > 0.0 {
                        (-(ax * dx + ay * dy) / square).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    (ax + t * dx).hypot(ay + t * dy) <= NEAR_M
                }) || inside
            })
        };
        Some(samples.iter().filter(|p| near(p)).count() as f64 / samples.len() as f64)
    }
}

/// Marks as culverts the covered streams of `collected` that reach `bbox`. `loaded` are the
/// tiles it was read from and `load` reads more. Returns the chains marked, and those left
/// open because they are too long to judge or a tile could not be read.
pub(super) fn mark(
    collected: &mut Collected,
    bbox: &LLBBox,
    loaded: HashSet<(u32, u32)>,
    load: impl FnMut(&[(u32, u32)]) -> Option<Collected>,
) -> (usize, usize) {
    let area = super::Extent::around(bbox);
    let mut seeds: Vec<u64> = collected
        .ways
        .iter()
        .filter(|(_, (_, tags, points))| {
            points.len() >= 2
                && open_stream(tags)
                && super::Extent::of(points).is_some_and(|e| e.intersects(&area))
        })
        .map(|(&id, _)| id)
        .collect();
    if seeds.is_empty() {
        return (0, 0);
    }
    seeds.sort_unstable();

    let mut view = View {
        own: collected,
        more: Collected::default(),
        loaded,
        load,
        ends: HashMap::new(),
    };
    view.index();
    let (mut covered, mut unjudged) = (Vec::new(), 0);
    let (mut judged, mut open_long) = (HashSet::new(), 0);
    for seed in seeds {
        if judged.contains(&seed) {
            continue;
        }
        let (chain, length) = view.chain(seed);
        let seen = chain.iter().any(|id| judged.contains(id));
        judged.extend(chain.iter().copied());
        if length.is_none() {
            open_long += usize::from(!seen);
        } else if view.between_culverts(&chain) {
            match view.built_share(&chain) {
                Some(share) if share >= BUILT_SHARE => covered.push(chain),
                Some(_) => {}
                None => unjudged += 1,
            }
        }
    }
    let marked = covered.len();
    for id in covered.into_iter().flatten() {
        if let Some((_, tags, _)) = collected.ways.get_mut(&id) {
            tags.retain(|(k, _)| k != "tunnel");
            tags.push(("tunnel".to_string(), "culvert".to_string()));
        }
    }
    (marked, unjudged + open_long)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A way through points given in metres east and north of (41 N, 28.8 E).
    fn way(tags: &[(&str, &str)], points: &[(f64, f64)]) -> super::super::WayBody {
        let (east, north) = metres(410_000_000);
        let tags = tags
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        let points = points
            .iter()
            .map(|&(x, y)| {
                (
                    410_000_000 + (y / north).round() as i32,
                    288_000_000 + (x / east).round() as i32,
                )
            })
            .collect();
        (false, tags, points)
    }

    const CULVERT: &[(&str, &str)] = &[("waterway", "stream"), ("tunnel", "culvert")];
    const STREAM: &[(&str, &str)] = &[("waterway", "stream")];

    /// A stream of `length` m between two culverts, with houses 5 m off its first `built` m.
    fn town(length: f64, built: f64) -> Collected {
        let mut c = Collected::default();
        c.ways.insert(1, way(CULVERT, &[(-50.0, 0.0), (0.0, 0.0)]));
        c.ways.insert(2, way(STREAM, &[(0.0, 0.0), (length, 0.0)]));
        c.ways
            .insert(3, way(CULVERT, &[(length, 0.0), (length + 50.0, 0.0)]));
        c.ways.insert(
            4,
            way(
                &[("building", "yes")],
                &[
                    (0.0, 5.0),
                    (built, 5.0),
                    (built, 15.0),
                    (0.0, 15.0),
                    (0.0, 5.0),
                ],
            ),
        );
        c
    }

    fn bbox() -> LLBBox {
        LLBBox::new(40.99, 28.79, 41.01, 28.83).unwrap()
    }

    fn run(
        c: &mut Collected,
        load: impl FnMut(&[(u32, u32)]) -> Option<Collected>,
    ) -> (usize, usize) {
        let loaded = c
            .ways
            .values()
            .flat_map(|w| w.2.iter().copied())
            .filter_map(tile_of)
            .collect();
        mark(c, &bbox(), loaded, load)
    }

    fn hidden(c: &Collected) -> bool {
        underground(&c.ways[&2].1)
    }

    #[test]
    fn a_built_over_stream_between_culverts_is_covered() {
        let mut c = town(200.0, 150.0);
        assert_eq!(run(&mut c, |_| Some(Collected::default())), (1, 0));
        assert!(hidden(&c));
    }

    #[test]
    fn a_stream_in_the_open_or_with_one_culvert_stays() {
        let mut bare = town(200.0, 40.0);
        assert_eq!(run(&mut bare, |_| Some(Collected::default())), (0, 0));
        assert!(!hidden(&bare));
        let mut one = town(200.0, 150.0);
        one.ways.remove(&3);
        assert_eq!(run(&mut one, |_| Some(Collected::default())), (0, 0));
        assert!(!hidden(&one));
    }

    #[test]
    fn the_far_end_is_read_from_its_tile_and_a_long_chain_stays_open() {
        // The stream and its far culvert lie in a tile not read yet.
        let mut c = town(900.0, 800.0);
        // 1.9 km east, across the z13 tile border at 28.828125 E.
        let (east, _) = metres(410_000_000);
        for way in c.ways.values_mut() {
            for p in &mut way.2 {
                p.1 += (1900.0 / east) as i32;
            }
        }
        let far = c.ways.remove(&3).unwrap();
        let loaded: HashSet<(u32, u32)> = tile_of(c.ways[&2].2[0]).into_iter().collect();
        assert_ne!(tile_of(far.2[0]), tile_of(c.ways[&2].2[0]));
        let marked = mark(&mut c, &bbox(), loaded, |_| {
            let mut more = Collected::default();
            more.ways.insert(3, far.clone());
            Some(more)
        });
        assert_eq!(marked, (1, 0));
        let mut long = town(1200.0, 1100.0);
        assert_eq!(run(&mut long, |_| Some(Collected::default())), (0, 1));
        assert!(!hidden(&long));
    }
}
