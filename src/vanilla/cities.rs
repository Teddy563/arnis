//! Where strongholds go: the city table and `--strongholds`' modes.
//!
//! The table is a tab separated file, `name lat lon people capital(0 or 1)`, `#` for comments. The
//! built-in one (assets/cities.tsv, written by hand for this project) has 100 big cities over all
//! regions, 56 of them capitals; `--city-table` gives an own one instead. Every piece of a job reads
//! the same table and makes the same choice.

use crate::args::Args;
use crate::coordinate_system::cartesian::XZBBox;
use crate::coordinate_system::geographic::{LLBBox, LLPoint};
use crate::osm_parser::ProcessedElement;

#[derive(Clone, Debug, PartialEq)]
pub struct City {
    pub name: String,
    pub lat: f64,
    pub lon: f64,
    pub people: u64,
    pub capital: bool,
}

/// Cities of a `random:N` draw: capitals and those this large.
const BIG: u64 = 1_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Off,
    /// Under the largest place of the first area.
    One,
    Capitals,
    Largest(usize),
    Random(usize),
    /// Only `--stronghold-places`.
    List,
}

impl Mode {
    pub fn parse(s: &str) -> Result<Mode, String> {
        let n = |v: &str| {
            v.parse::<usize>()
                .ok()
                .filter(|n| *n > 0)
                .ok_or_else(|| format!("'{s}': a count of 1 or more"))
        };
        Ok(match s.trim() {
            "off" => Mode::Off,
            "one" => Mode::One,
            "capitals" => Mode::Capitals,
            "list" => Mode::List,
            t => match t.split_once(':') {
                Some(("largest", v)) => Mode::Largest(n(v)?),
                Some(("random", v)) => Mode::Random(n(v)?),
                _ => {
                    return Err(format!(
                        "unknown mode '{t}' (off, one, capitals, largest:N, random:N, list)"
                    ))
                }
            },
        })
    }
}

/// The table used without `--city-table`.
const SHIPPED: &str = include_str!("../../assets/cities.tsv");

pub fn parse_table(text: &str) -> Result<Vec<City>, String> {
    let mut out = Vec::new();
    for (n, line) in text.lines().enumerate() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let f: Vec<&str> = line.split('\t').map(str::trim).collect();
        let city = (|| {
            let [name, lat, lon, people, capital] = f[..] else {
                return None;
            };
            let (lat, lon) = point(lat, lon)?;
            let capital = match capital {
                "0" => false,
                "1" => true,
                _ => return None,
            };
            Some(City {
                name: name.to_string(),
                lat,
                lon,
                people: people.parse().ok()?,
                capital,
            })
        })();
        out.push(city.ok_or_else(|| {
            format!(
                "line {}: not `name lat lon people capital` with tabs",
                n + 1
            )
        })?);
    }
    Ok(out)
}

fn point(lat: &str, lon: &str) -> Option<(f64, f64)> {
    let (lat, lon) = (
        lat.trim().parse::<f64>().ok()?,
        lon.trim().parse::<f64>().ok()?,
    );
    (lat.abs() <= 90.0 && lon.abs() <= 180.0).then_some((lat, lon))
}

/// `--stronghold-places "lat,lon;lat,lon"`.
pub fn parse_places(s: &str) -> Result<Vec<(f64, f64)>, String> {
    s.split(';')
        .filter(|p| !p.trim().is_empty())
        .map(|p| {
            p.split_once(',')
                .and_then(|(a, b)| point(a, b))
                .ok_or_else(|| format!("'{p}': LAT,LON"))
        })
        .collect()
}

/// The places of a run: the own list first, then the table's choice in a fixed order. `one` is the
/// caller's (it depends on the area).
pub fn choose(mode: Mode, table: &[City], places: &[(f64, f64)], seed: i64) -> Vec<(f64, f64)> {
    let mut pool: Vec<&City> = table.iter().collect();
    // Largest first, so two cities in one tile give the larger one.
    pool.sort_by(|a, b| {
        b.people
            .cmp(&a.people)
            .then_with(|| a.name.cmp(&b.name))
            .then(a.lat.total_cmp(&b.lat))
    });
    match mode {
        Mode::Off => return Vec::new(),
        Mode::One | Mode::List => pool.clear(),
        Mode::Capitals => pool.retain(|c| c.capital),
        Mode::Largest(n) => pool.truncate(n),
        Mode::Random(n) => {
            pool.retain(|c| c.capital || c.people >= BIG);
            let draw = |c: &City| {
                let mut h = seed as u64 ^ 0xCBF2_9CE4_8422_2325;
                for b in c.name.bytes().chain(c.lat.to_bits().to_le_bytes()) {
                    h = (h ^ b as u64).wrapping_mul(0x100_0000_01B3);
                }
                h ^ (h >> 32)
            };
            pool.sort_by_key(|c| draw(c));
            pool.truncate(n);
        }
    }
    places
        .iter()
        .copied()
        .chain(pool.iter().map(|c| (c.lat, c.lon)))
        .collect()
}

/// The block columns strongholds go under, the most wanted first: one tile takes the first of its
/// region. `area` is what the run builds for itself (a job's whole rectangle in a piece), so `one`
/// picks the same place in every piece.
pub fn sites(
    args: &Args,
    elements: &[ProcessedElement],
    llbbox: &LLBBox,
    area: &XZBBox,
) -> Result<Vec<(i32, i32)>, String> {
    let mode = args.stronghold_mode();
    if mode == Mode::Off {
        return Ok(Vec::new());
    }
    let table = match &args.structure.city_table {
        Some(p) => std::fs::read_to_string(p)
            .map_err(|e| e.to_string())
            .and_then(|t| parse_table(&t))
            .map_err(|e| format!("--city-table {}: {e}", p.display()))?,
        None => parse_table(SHIPPED)?,
    };
    let places = parse_places(args.structure.stronghold_places.as_deref().unwrap_or(""))?;
    let (transformer, frame) =
        crate::projection::ProjectionSpec::from_args(args).transformer(llbbox)?;
    let block = |(lat, lon): (f64, f64)| {
        let at = transformer.transform_point(LLPoint::new(lat, lon).ok()?);
        Some(crate::map_transformation::rotate::rotate_xz_point(
            at.x,
            at.z,
            args.rotation,
            &frame,
        ))
    };
    let mut out: Vec<(i32, i32)> = choose(mode, &table, &places, crate::caves::seed(args))
        .into_iter()
        .filter_map(block)
        .collect();
    if mode == Mode::One {
        out.extend(one(args, elements, &table, block, area)?);
    }
    Ok(out)
}

/// `one`: the world's remembered place, else the largest table city in the first area, else its
/// largest OpenStreetMap place (not in a job's pieces, which each see only a part), else its middle.
fn one(
    args: &Args,
    elements: &[ProcessedElement],
    table: &[City],
    block: impl Fn((f64, f64)) -> Option<(i32, i32)>,
    area: &XZBBox,
) -> Result<Option<(i32, i32)>, String> {
    let run = args.one_world_run.as_ref();
    let manifest = match run {
        Some(r) => crate::one_world::Manifest::load(&r.world_dir)?,
        None => None,
    };
    if let Some(at) = manifest.and_then(|m| m.stronghold_one) {
        return Ok(Some(at));
    }
    let inside = |(x, z): (i32, i32)| {
        (area.min_x()..=area.max_x()).contains(&x) && (area.min_z()..=area.max_z()).contains(&z)
    };
    let city = table
        .iter()
        .filter_map(|c| Some((c.people, block((c.lat, c.lon))?)))
        .filter(|(_, at)| inside(*at))
        .max_by_key(|c| c.0)
        .map(|c| c.1);
    let place = || {
        if run.is_some_and(|r| r.unit.is_some()) {
            return None;
        }
        elements
            .iter()
            .filter_map(|e| match e {
                ProcessedElement::Node(n) if n.tags.contains_key("place") && inside((n.x, n.z)) => {
                    let people = n
                        .tags
                        .get("population")
                        .and_then(|p| p.trim().parse::<u64>().ok())?;
                    Some((people, n.id, (n.x, n.z)))
                }
                _ => None,
            })
            .max_by_key(|p| (p.0, p.1))
            .map(|p| p.2)
    };
    let at = city.or_else(place).unwrap_or((
        (area.min_x() + area.max_x()) / 2,
        (area.min_z() + area.max_z()) / 2,
    ));
    if let Some(r) = run {
        crate::one_world::remember_stronghold(&r.world_dir, at)?;
    }
    Ok(Some(at))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes() {
        let t = parse_table(SHIPPED).unwrap();
        let largest = choose(Mode::Largest(2), &t, &[], 1);
        assert_eq!(largest, [(35.6895, 139.6917), (28.6139, 77.2090)]);
        let a = choose(Mode::Random(4), &t, &[], 1);
        assert_eq!(a.len(), 4);
        assert_eq!(a, choose(Mode::Random(4), &t, &[], 1));
        assert_ne!(a, choose(Mode::Random(4), &t, &[], 2));
        assert_eq!(choose(Mode::List, &t, &[(1.0, 2.0)], 1), [(1.0, 2.0)]);
        assert_eq!(
            choose(Mode::Largest(1), &t, &[(1.0, 2.0)], 1),
            [(1.0, 2.0), (35.6895, 139.6917)]
        );
        assert!(choose(Mode::Off, &t, &[(1.0, 2.0)], 1).is_empty());
    }

    #[test]
    fn the_shipped_table() {
        let t = parse_table(SHIPPED).unwrap();
        assert_eq!(t.len(), 100);
        assert_eq!(t.iter().filter(|c| c.capital).count(), 56);
        let names: std::collections::HashSet<&str> = t.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names.len(), 100);
        // One stronghold fits a tile: no two cities share one in a One World.
        let world = crate::projection::web_mercator::WebMercatorProjection::new(54.633, 9.933, 1.0);
        let tiles: std::collections::HashSet<(i64, i64)> = t
            .iter()
            .map(|c| {
                (
                    (world.x_for_lon(c.lon) / 512.0).floor() as i64,
                    (world.z_for_lat(c.lat) / 512.0).floor() as i64,
                )
            })
            .collect();
        assert_eq!(tiles.len(), 100);
        assert_eq!(choose(Mode::Capitals, &t, &[], 1).len(), 56);
        assert_eq!(choose(Mode::Largest(500), &t, &[], 1).len(), 100);
        assert_eq!(choose(Mode::Random(500), &t, &[], 1).len(), 100);
    }

    #[test]
    fn parsing() {
        assert_eq!(Mode::parse("largest:3"), Ok(Mode::Largest(3)));
        assert_eq!(Mode::parse("random:24"), Ok(Mode::Random(24)));
        for bad in ["largest:0", "largest", "all", "random:x"] {
            assert!(Mode::parse(bad).is_err(), "{bad}");
        }
        assert_eq!(parse_places("44.4,26.1; -6.2,106.8").unwrap().len(), 2);
        assert!(parse_places("44.4").is_err() && parse_places("91,0").is_err());
        assert!(parse_table("A\t1\t2\t3").is_err());
    }
}
