//! Which village a building belongs to. One list of places for the whole run: the rows of
//! `--village-table` for server land, else the place points in the area's own OSM data.
//! Cities, towns and suburbs are never villages, nor is anything inside them.

use crate::args::Args;
use crate::coordinate_system::geographic::{LLBBox, LLPoint};
use crate::osm_parser::{ProcessedElement, ProcessedWay};

/// People per square kilometre of built-up land, for a radius from a head count.
const DENSITY: f64 = 2_500.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug, clap::ValueEnum)]
pub enum PlaceKind {
    Village,
    Hamlet,
    /// An isolated dwelling.
    Dwelling,
    #[value(skip)]
    City,
    #[value(skip)]
    Town,
    #[value(skip)]
    Suburb,
}

impl PlaceKind {
    fn of(tag: &str) -> Option<Self> {
        Some(match tag {
            "village" => Self::Village,
            "hamlet" => Self::Hamlet,
            "isolated_dwelling" | "dwelling" => Self::Dwelling,
            "city" => Self::City,
            "town" => Self::Town,
            "suburb" | "borough" => Self::Suburb,
            _ => return None,
        })
    }

    fn is_urban(self) -> bool {
        matches!(self, Self::City | Self::Town | Self::Suburb)
    }

    /// Radius in metres, from the head count where it is known.
    fn radius_m(self, people: u32) -> f64 {
        let by_people = (f64::from(people) / DENSITY / std::f64::consts::PI).sqrt() * 1_000.0;
        match self {
            Self::Village if people > 0 => by_people.clamp(250.0, 800.0),
            Self::Village => 400.0,
            Self::Hamlet => 150.0,
            Self::Dwelling => 60.0,
            _ if people > 0 => by_people.clamp(250.0, 25_000.0),
            Self::City => 4_000.0,
            Self::Town => 1_500.0,
            Self::Suburb => 800.0,
        }
    }
}

/// A mapped place, in blocks.
#[derive(Clone, Debug)]
pub struct Point {
    pub id: u64,
    pub kind: PlaceKind,
    pub x: f64,
    pub z: f64,
    pub people: u32,
    /// Metres; 0 for the radius of its kind.
    pub radius_m: f64,
    /// Buildings inside, where counted.
    pub houses: Option<u32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Village {
    pub id: u64,
    pub x: f64,
    pub z: f64,
    /// Blocks.
    pub radius: f64,
    pub houses: u32,
}

#[derive(Debug, Default)]
pub struct Villages {
    list: Vec<Village>,
}

impl Villages {
    pub fn new(points: &[Point], blocks_per_m: f64, places: &[PlaceKind], max_people: u32) -> Self {
        let reach = |p: &Point| {
            let m = if p.radius_m > 0.0 {
                p.radius_m
            } else {
                p.kind.radius_m(p.people)
            };
            m * blocks_per_m
        };
        let urban: Vec<(&Point, f64)> = points
            .iter()
            .filter(|p| p.kind.is_urban())
            .map(|p| (p, reach(p)))
            .collect();
        let mut list: Vec<Village> = points
            .iter()
            .filter(|p| !p.kind.is_urban() && places.contains(&p.kind))
            .filter(|p| p.people <= max_people)
            // A village needs somebody to meet.
            .filter(|p| p.houses.is_none_or(|h| h >= 5))
            .filter(|p| urban.iter().all(|(u, r)| (p.x - u.x).hypot(p.z - u.z) > *r))
            .map(|p| Village {
                id: p.id,
                x: p.x,
                z: p.z,
                radius: reach(p),
                houses: p.houses.unwrap_or(0),
            })
            .collect();
        list.sort_by_key(|v| v.id);
        Self { list }
    }

    pub fn list(&self) -> &[Village] {
        &self.list
    }

    /// The village whose radius holds (x, z): the nearest by share of its radius, then
    /// the lower id.
    pub fn at(&self, x: i32, z: i32) -> Option<&Village> {
        let share = |v: &Village| (f64::from(x) - v.x).hypot(f64::from(z) - v.z) / v.radius;
        self.list
            .iter()
            .map(|v| (share(v), v))
            .filter(|(s, _)| *s <= 1.0)
            .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.id.cmp(&b.1.id)))
            .map(|(_, v)| v)
    }
}

/// A table row, in degrees.
pub struct Row {
    pub lat: f64,
    pub lon: f64,
    pub point: Point,
}

/// `--village-table`: one place per line, `id lat lon kind people radius_m houses`,
/// separated by spaces or tabs; 0 where unknown; `#` starts a comment.
pub fn parse_table(text: &str) -> Result<Vec<Row>, String> {
    let mut rows = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.split('#').next().unwrap_or_default();
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.is_empty() {
            continue;
        }
        let row = (|| {
            let &[id, lat, lon, kind, people, radius, houses] = &f[..] else {
                return None;
            };
            let houses: u32 = houses.parse().ok()?;
            Some(Row {
                lat: lat.parse().ok()?,
                lon: lon.parse().ok()?,
                point: Point {
                    id: id.parse().ok()?,
                    kind: PlaceKind::of(kind)?,
                    x: 0.0,
                    z: 0.0,
                    people: people.parse().ok()?,
                    radius_m: radius.parse().ok()?,
                    houses: (houses > 0).then_some(houses),
                },
            })
        })();
        rows.push(row.ok_or_else(|| {
            format!(
                "line {}: expected `id lat lon kind people radius_m houses`",
                n + 1
            )
        })?);
    }
    Ok(rows)
}

fn middle(way: &ProcessedWay) -> Option<(f64, f64)> {
    let (mut x0, mut x1, mut z0, mut z1) = (i32::MAX, i32::MIN, i32::MAX, i32::MIN);
    for n in &way.nodes {
        (x0, x1) = (x0.min(n.x), x1.max(n.x));
        (z0, z1) = (z0.min(n.z), z1.max(n.z));
    }
    (!way.nodes.is_empty()).then(|| (f64::from(x0 + x1) / 2.0, f64::from(z0 + z1) / 2.0))
}

/// Metres of ground in a thousandth of a degree of latitude.
const M_PER_MILLIDEGREE: f64 = 111.195;

/// The run's villages: from `--village-table`, else from the area's place points.
pub fn load(
    args: &Args,
    elements: &[ProcessedElement],
    llbbox: &LLBBox,
) -> Result<Villages, String> {
    let spec = crate::projection::ProjectionSpec::from_args(args);
    let (transformer, frame) = spec.transformer(llbbox)?;
    // The elements come turned already; places from a list are turned here, as the map is.
    let turned = |x: f64, z: f64| {
        crate::map_transformation::rotate::rotate_xz_f64(x, z, args.rotation, &frame)
    };
    let block = |lat: f64, lon: f64| -> Result<(f64, f64), String> {
        Ok(transformer.transform_point_f64(LLPoint::new(lat, lon)?))
    };
    let lat = (llbbox.min().lat() + llbbox.max().lat()) / 2.0;
    let lon = (llbbox.min().lng() + llbbox.max().lng()) / 2.0;
    let blocks_per_m = (block(lat + 0.001, lon)?.1 - block(lat, lon)?.1).abs() / M_PER_MILLIDEGREE;
    let mini = args
        .mini_earth
        .as_deref()
        .filter(|d| d.join("places.json").exists());
    let points = match &args.villages.village_table {
        // A mini world knows all its villages: the same list for every piece of it.
        None if mini.is_some() => {
            let mut points = mini_points(mini.unwrap_or(std::path::Path::new("")))?;
            // Its blocks are the mini grid's: a direct run counts from its own area.
            if !args.one_world {
                let (dx, dz) = block(0.0, 0.0)?;
                for p in &mut points {
                    (p.x, p.z) = turned(p.x + dx, p.z + dz);
                }
            }
            points
        }
        None => points_from_elements(elements, blocks_per_m),
        Some(path) => {
            let fail = |e: String| format!("--village-table {}: {e}", path.display());
            let text = std::fs::read_to_string(path).map_err(|e| fail(e.to_string()))?;
            parse_table(&text)
                .map_err(fail)?
                .into_iter()
                .map(|row| {
                    let (x, z) = block(row.lat, row.lon)?;
                    let (x, z) = turned(x, z);
                    Ok(Point { x, z, ..row.point })
                })
                .collect::<Result<_, String>>()?
        }
    };
    let v = &args.villages;
    Ok(Villages::new(
        &points,
        blocks_per_m,
        &v.village_places,
        v.village_max_people,
    ))
}

/// National capitals by their real names: a data set does not mark them.
const CAPITALS: &str = "Abu Dhabi,Abuja,Accra,Addis Ababa,Algiers,Amman,Amsterdam,Andorra la Vella,\
Ankara,Antananarivo,Apia,Ashgabat,Asmara,Astana,Asunción,Athens,Baghdad,Baku,Bamako,Bandar Seri Begawan,\
Bangkok,Bangui,Banjul,Beijing,Beirut,Belgrade,Belmopan,Berlin,Bern,Bishkek,Bissau,Bogotá,Brasília,\
Bratislava,Brazzaville,Bridgetown,Brussels,Bucharest,Budapest,Buenos Aires,Cairo,Canberra,Caracas,Chișinău,\
Colombo,Conakry,Copenhagen,Dakar,Damascus,Dhaka,Dili,Djibouti,Doha,Dublin,Dushanbe,Freetown,Gaborone,\
Georgetown,Guatemala City,Hanoi,Harare,Havana,Helsinki,Islamabad,Jakarta,Jerusalem,Juba,Kabul,Kampala,\
Kathmandu,Khartoum,Kigali,Kingston,Kinshasa,Kuala Lumpur,Kuwait City,Kyiv,La Paz,Libreville,Lilongwe,Lima,\
Lisbon,Ljubljana,Lomé,London,Luanda,Lusaka,Luxembourg,Madrid,Malabo,Malé,Managua,Manama,Manila,Maputo,\
Maseru,Mbabane,Mexico City,Minsk,Mogadishu,Monaco,Monrovia,Montevideo,Moroni,Moscow,Muscat,N'Djamena,\
Nairobi,Nassau,Naypyidaw,New Delhi,Niamey,Nicosia,Nouakchott,Nukuʻalofa,Nur-Sultan,Oslo,Ottawa,\
Ouagadougou,Panama City,Paramaribo,Paris,Phnom Penh,Podgorica,Port Louis,Port Moresby,Port Vila,\
Port-au-Prince,Porto-Novo,Prague,Praia,Pretoria,Pristina,Pyongyang,Quito,Rabat,Reykjavík,Riga,Riyadh,Rome,\
San José,San Marino,San Salvador,Sanaa,Santiago,Santo Domingo,Sarajevo,Seoul,Singapore,Skopje,Sofia,\
Stockholm,Suva,Taipei,Tallinn,Tashkent,Tbilisi,Tegucigalpa,Tehran,Thimphu,Tirana,Tokyo,Tripoli,Tunis,\
Ulaanbaatar,Vaduz,Valletta,Vienna,Vientiane,Vilnius,Warsaw,Washington,Wellington,Windhoek,Yamoussoukro,\
Yaoundé,Yerevan,Zagreb";

/// A place to write on a map.
pub struct MapName {
    pub capital: bool,
    pub name: String,
    pub x: i32,
    pub z: i32,
}

/// The places of a mini data set in blocks of the run's world: capitals first, then by size,
/// then the places only the map data has.
pub fn map_names(
    args: &crate::args::Args,
    llbbox: &LLBBox,
    elements: &[ProcessedElement],
) -> Result<Vec<MapName>, String> {
    let Some(at) = args.mini_earth.as_deref() else {
        return Ok(Vec::new());
    };
    let dir = &crate::mini_earth::files_dir(at);
    let (mut scale, mut offset, mut frame) = (100.0, (0.0, 0.0), None);
    // Its blocks are the mini grid's: a direct run counts from its own area.
    if !args.one_world {
        let spec = crate::projection::ProjectionSpec::from_args(args);
        let (transformer, f) = spec.transformer(llbbox)?;
        offset = transformer.transform_point_f64(LLPoint::new(0.0, 0.0)?);
        frame = Some(f);
    }
    if let Some(s) = read_json(dir, "manifest.json")?["scale"].as_f64() {
        scale = s;
    }
    // Not every data set has the list: its map data still has the places.
    let list = read_json(dir, "places.json").unwrap_or_default();
    let list = list
        .as_array()
        .or_else(|| list["places"].as_array())
        .map_or(&[][..], Vec::as_slice);
    // Real name -> invented name, as the map data has it; places.json lacks some.
    let invented = read_json(dir, "names.json").unwrap_or_default();
    let mut found: Vec<(bool, f64, MapName)> = list
        .iter()
        .filter_map(|p| {
            let real = p["name"].as_str()?;
            let mut tags =
                std::collections::HashMap::from([("name:real".into(), real.to_string())]);
            let listed = invented["places"][real].as_str();
            if let Some(invented) = listed.or(p["name:invented"].as_str()) {
                tags.insert("name".into(), invented.to_string());
            }
            crate::mini_earth::pick_name(&mut tags, args.mini_names);
            if !matches!(p["kind"].as_str()?, "city" | "town" | "village") {
                return None;
            }
            let (mut x, mut z) = mini_block(p["x"].as_f64()?, p["y"].as_f64()?, scale);
            if let Some(frame) = &frame {
                (x, z) = crate::map_transformation::rotate::rotate_xz_f64(
                    x + offset.0,
                    z + offset.1,
                    args.rotation,
                    frame,
                );
            }
            let capital = CAPITALS.split(',').any(|c| c == real);
            let name = tags.remove("name")?;
            let across = p["across_m"].as_f64().unwrap_or(160.0);
            Some((
                capital,
                across,
                MapName {
                    capital,
                    name,
                    x: x as i32,
                    z: z as i32,
                },
            ))
        })
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.total_cmp(&a.1)));
    let mut names: Vec<MapName> = found.into_iter().map(|f| f.2).collect();
    for (name, x, z) in crate::datapack::discoveries::towns(elements) {
        if !names.iter().any(|n| n.name == name) {
            names.push(MapName {
                capital: false,
                name,
                x,
                z,
            });
        }
    }
    Ok(names)
}

fn read_json(dir: &std::path::Path, name: &str) -> Result<serde_json::Value, String> {
    let text = std::fs::read(dir.join(name)).map_err(|e| format!("{name}: {e}"))?;
    serde_json::from_slice(&text).map_err(|e| format!("{name}: {e}"))
}

/// A data set's (x, y), in km from the north west corner of its map, as blocks from the middle.
fn mini_block(x: f64, y: f64, scale: f64) -> (f64, f64) {
    // Size of the mini map in km, and blocks a map km (the game's earth radius over the tiles').
    let (w, h) = (367.99 * 100.0 / scale, 198.91 * 100.0 / scale);
    const BLOCKS: f64 = 1000.0 * 6_371_000.0 / 6_378_137.0;
    ((x - w / 2.0) * BLOCKS, (y - h / 2.0) * BLOCKS)
}

/// The settlements of kind village in a mini data set's places.json, in blocks of its world.
fn mini_points(dir: &std::path::Path) -> Result<Vec<Point>, String> {
    let scale = read_json(dir, "manifest.json")?["scale"]
        .as_f64()
        .unwrap_or(100.0);
    let list = read_json(dir, "places.json")?;
    let list = list
        .as_array()
        .or_else(|| list["places"].as_array())
        .ok_or("places.json: no list")?;
    Ok(village_points(list, scale))
}

fn village_points(list: &[serde_json::Value], scale: f64) -> Vec<Point> {
    list.iter()
        .enumerate()
        .filter(|(_, p)| p["kind"].as_str().or_else(|| p["class"].as_str()) == Some("village"))
        .filter_map(|(i, p)| {
            let (x, z) = mini_block(p["x"].as_f64()?, p["y"].as_f64()?, scale);
            Some(Point {
                id: i as u64 + 1,
                kind: PlaceKind::of("village")?,
                x,
                z,
                people: 0,
                radius_m: p["across_m"].as_f64().unwrap_or(160.0) / 2.0,
                houses: None,
            })
        })
        .collect()
}

/// The place points of the area's own data, with the buildings counted round each.
pub fn points_from_elements(elements: &[ProcessedElement], blocks_per_m: f64) -> Vec<Point> {
    let buildings: Vec<(f64, f64)> = elements
        .iter()
        .filter_map(|e| match e {
            ProcessedElement::Way(w) if w.tags.contains_key("building") => middle(w),
            _ => None,
        })
        .collect();
    elements
        .iter()
        .filter_map(|e| {
            let ProcessedElement::Node(node) = e else {
                return None;
            };
            let kind = PlaceKind::of(node.tags.get("place")?)?;
            let people = node
                .tags
                .get("population")
                .and_then(|p| p.replace([',', ' '], "").parse().ok())
                .unwrap_or(0);
            let (x, z) = (f64::from(node.x), f64::from(node.z));
            let reach = kind.radius_m(people) * blocks_per_m;
            let houses = (!kind.is_urban()).then(|| {
                buildings
                    .iter()
                    .filter(|b| (b.0 - x).hypot(b.1 - z) <= reach)
                    .count() as u32
            });
            Some(Point {
                id: node.id,
                kind,
                x,
                z,
                people,
                radius_m: 0.0,
                houses,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(id: u64, kind: PlaceKind, x: f64, people: u32) -> Point {
        Point {
            id,
            kind,
            x,
            z: 0.0,
            people,
            radius_m: 0.0,
            houses: None,
        }
    }

    const DEFAULT: &[PlaceKind] = &[PlaceKind::Village, PlaceKind::Hamlet];

    #[test]
    fn table_villages_turn_with_the_area() {
        use clap::Parser;
        let table = std::env::temp_dir().join(format!("arnis-villages-{}.txt", std::process::id()));
        // A village north east of the middle of the area.
        std::fs::write(&table, "1 0.0030 0.0030 village 0 100 0\n").unwrap();
        let at = |turn: &str| {
            let args = Args::parse_from([
                "arnis",
                "--bbox",
                "-0.005,-0.005,0.005,0.005",
                "--rotation",
                turn,
                "--village-table",
                table.to_str().unwrap(),
            ]);
            let bbox = args.bbox.unwrap();
            let (_, frame) = crate::projection::ProjectionSpec::from_args(&args)
                .transformer(&bbox)
                .unwrap();
            let v = load(&args, &[], &bbox).unwrap().list()[0].clone();
            let mid = |a: i32, b: i32| f64::from(a + b) / 2.0;
            (
                v.x - mid(frame.min_x(), frame.max_x()),
                v.z - mid(frame.min_z(), frame.max_z()),
            )
        };
        let (x, z) = at("0");
        assert!(x > 300.0 && z < -300.0, "{x},{z}");
        for turn in ["30", "90"] {
            let (s, c) = turn.parse::<f64>().unwrap().to_radians().sin_cos();
            // Clockwise: east goes to south.
            let (tx, tz) = at(turn);
            assert!(
                (tx - (x * c - z * s)).abs() < 2.0 && (tz - (x * s + z * c)).abs() < 2.0,
                "{turn}: {tx},{tz}"
            );
        }
        std::fs::remove_file(table).unwrap();
    }

    #[test]
    fn a_mini_village_lands_on_its_blocks() {
        let list = [
            serde_json::json!({"kind": "city", "x": 1.0, "y": 1.0}),
            serde_json::json!({"kind": "village", "x": 19.5321, "y": 5.9708, "across_m": 180}),
        ];
        let p = village_points(&list, 1000.0);
        assert_eq!(
            (p.len(), p[0].x.round(), p[0].z.round(), p[0].radius_m),
            (1, 1131.0, -3970.0, 90.0)
        );
    }

    #[test]
    fn a_building_belongs_to_the_nearest_village_by_share_of_radius() {
        let v = Villages::new(
            &[
                point(2, PlaceKind::Village, 0.0, 0),
                point(1, PlaceKind::Hamlet, 500.0, 0),
            ],
            1.0,
            DEFAULT,
            2_000,
        );
        assert_eq!(v.at(100, 0).unwrap().id, 2);
        assert_eq!(v.at(450, 0).unwrap().id, 1);
        assert!(v.at(900, 0).is_none());
    }

    #[test]
    fn big_places_and_their_insides_are_no_villages() {
        let points = [
            point(1, PlaceKind::City, 0.0, 2_000_000),
            point(2, PlaceKind::Village, 3_000.0, 0),
            point(3, PlaceKind::Village, 40_000.0, 5_000),
            point(4, PlaceKind::Village, 60_000.0, 1_500),
            point(5, PlaceKind::Town, 90_000.0, 0),
            point(6, PlaceKind::Dwelling, 120_000.0, 0),
        ];
        let v = Villages::new(&points, 1.0, DEFAULT, 2_000);
        assert_eq!(v.list().iter().map(|v| v.id).collect::<Vec<_>>(), [4]);
    }

    #[test]
    fn a_table_reads_rows_and_names_the_bad_line() {
        let rows =
            parse_table("# places\n7 44.5 26.1 village 900 0 120\n8 44 26 town 0 0 0\n").unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].point.houses, Some(120));
        assert_eq!(rows[1].point.kind, PlaceKind::Town);
        assert!(parse_table("7 44.5 26.1 castle 0 0 0")
            .err()
            .unwrap()
            .contains("line 1"));
    }
}
