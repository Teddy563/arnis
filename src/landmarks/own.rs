//! Our own finished models, each as its two files `model.json` and `model.schem`: one line in
//! `MODELS` per model. They stand on their mapped place at the map's ground scale, level where
//! their record says so, instead of our older model of the same building.
//!
//! Models that must never be handed on are not in the program: `--own-use-models` names the
//! folder they lie in.

use super::*;
use std::path::Path;
use std::sync::{LazyLock, RwLock};

/// Record and drawing of each bundled model. This source carries none; `--own-use-models` reads them
/// from a folder.
const MODELS: &[(&str, &[u8])] = &[];

#[derive(serde::Deserialize)]
struct Record {
    name: String,
    #[serde(default)]
    wikidata: Option<String>,
    #[serde(default)]
    levelled: bool,
    turn: f64,
    size: [i32; 3],
    origin: [i32; 3],
    anchor: Anchor,
    replaces: Vec<Replaced>,
}

#[derive(serde::Deserialize)]
struct Anchor {
    lat: f64,
    lon: f64,
}

#[derive(serde::Deserialize)]
struct Replaced {
    r#type: String,
    id: u64,
}

/// The landmark a record and its drawing make, kept for the process.
fn read(record: &str, schem: Vec<u8>) -> Result<&'static Landmark, String> {
    let r: Record = serde_json::from_str(record).map_err(|e| e.to_string())?;
    let inside = r
        .origin
        .iter()
        .zip(&r.size)
        .all(|(o, s)| (0..*s).contains(o));
    let sized = r
        .size
        .iter()
        .zip(MAX_DRAWING_SIZE)
        .all(|(s, most)| *s <= most);
    if !inside || !sized {
        return Err("its size or its origin is not a building's".to_string());
    }
    let ids: Vec<(&'static str, u64)> = r
        .replaces
        .iter()
        .map(|e| match e.r#type.as_str() {
            "way" => Ok(("way", e.id)),
            "relation" => Ok(("relation", e.id)),
            other => Err(format!("it replaces a {other}")),
        })
        .collect::<Result<_, _>>()?;
    let (size, [ox, oy, oz]) = (r.size, r.origin);
    let run: Run = Run::new(Box::new(move || {
        RunDrawing::read(&schem, size, oy).unwrap_or_else(|e| panic!("{e}"))
    }));
    let far = |o: i32, s: i32| f64::from(o.max(s - o));
    Ok(Box::leak(Box::new(Landmark {
        name: Box::leak(r.name.into_boxed_str()),
        qid: r.wikidata.map_or("", |q| Box::leak(q.into_boxed_str())),
        osm_ids: Box::leak(ids.into_boxed_slice()),
        model: Source::Drawing {
            run: Box::leak(Box::new(run)),
            credits: "",
            levelled: r.levelled,
            own: true,
        },
        lat: r.anchor.lat,
        lon: r.anchor.lon,
        anchor_x: f64::from(ox),
        anchor_z: f64::from(oz),
        ground_y: oy,
        ground_offset: 0,
        interior_marker: &[],
        ground_overlap: 0,
        suppress_half_x: 0.0,
        suppress_half_z: 0.0,
        ground_ring_m: 0.0,
        reach_m: far(ox, size[0]).hypot(far(oz, size[2])).ceil() as i32,
        height: size[1] - oy,
        shared_walls: None,
        turn: Some(r.turn),
    })))
}

static BUNDLED: LazyLock<Vec<&'static Landmark>> = LazyLock::new(|| {
    let of = |&(record, schem): &(&str, &[u8])| read(record, schem.to_vec());
    MODELS
        .iter()
        .map(|m| of(m).expect("a bundled model holds"))
        .collect()
});

/// Every folder in `dir` that holds a model.
fn in_folder(dir: &Path) -> Result<Vec<&'static Landmark>, String> {
    let list = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut folders: Vec<_> = list
        .filter_map(|e| Some(e.ok()?.path()))
        .filter(|p| p.join("model.json").is_file())
        .collect();
    folders.sort();
    let of = |p: &std::path::PathBuf| {
        let record = std::fs::read_to_string(p.join("model.json")).map_err(|e| e.to_string())?;
        let schem = std::fs::read(p.join("model.schem")).map_err(|e| e.to_string())?;
        read(&record, schem)
    };
    folders
        .iter()
        .map(|p| of(p).map_err(|e| format!("{}: {e}", p.display())))
        .collect()
}

/// This run's own models.
static ROWS: RwLock<&'static [&'static Landmark]> = RwLock::new(&[]);

/// Takes the own models `args` asks for, for the runs of this process from here on.
pub fn choose(args: &Args) -> Result<(), String> {
    let mut rows = match args.places_own_models() {
        true => BUNDLED.clone(),
        false => Vec::new(),
    };
    if let Some(dir) = &args.own_use_models {
        rows.extend(in_folder(dir).map_err(|e| format!("--own-use-models: {e}"))?);
    }
    *ROWS.write().unwrap_or_else(|e| e.into_inner()) = match rows.is_empty() {
        true => &[],
        false => Box::leak(rows.into_boxed_slice()),
    };
    Ok(())
}

pub(super) fn rows() -> &'static [&'static Landmark] {
    *ROWS.read().unwrap_or_else(|e| e.into_inner())
}

/// Takes the road tunnels the own models replace off the map before anything is cut for them.
pub fn leave_out_replaced_tunnels(elements: &mut Vec<ProcessedElement>, args: &Args) {
    if placed(args) {
        leave_out_tunnels(rows(), elements);
    }
}

fn leave_out_tunnels(rows: &[&Landmark], elements: &mut Vec<ProcessedElement>) {
    if rows.is_empty() {
        return;
    }
    elements.retain(|e| {
        let tags = e.tags();
        let tunnel = tags.contains_key("highway") && tags.get("tunnel").is_some_and(|t| t != "no");
        !(tunnel && rows.iter().any(|l| l.lists(e.kind(), e.id())))
    });
}

/// What an own model takes: what it lists, buildings mostly under it, and walls, sports grounds
/// and roof pieces on it. A neighbour it only touches stays.
pub(super) fn suppressed_by(
    placement: &LandmarkPlacement,
    run: &RunDrawing,
    elements: &[ProcessedElement],
    args: &Args,
) -> HashSet<(&'static str, u64)> {
    use crate::models_3d::footprint::{line_of, mostly_in, Bbox};
    let landmark = placement.landmark;
    let drawn: HashSet<(i32, i32)> = super::Laid::of(placement, args).columns(run).collect();
    let extent = [0, run.size[0] - 1, 0, run.size[2] - 1];
    let (x0, x1, z0, z1) = footprint_bounds(placement, args, extent);
    let on_it = |e: &ProcessedElement| {
        let line = line_of(e);
        let near = |&&(x, z): &&(i32, i32)| {
            (-1..=1).any(|a| (-1..=1).any(|b| drawn.contains(&(x + a, z + b))))
        };
        2 * line.iter().filter(near).count() > line.len()
    };
    let mut out: HashSet<(&'static str, u64)> = HashSet::new();
    for e in elements {
        let key = (e.kind(), e.id());
        let tags = e.tags();
        // Not whatever shares its Wikidata item: the houses of a churchyard may carry it too.
        if landmark.osm_ids.contains(&key) {
            out.insert(key);
            continue;
        }
        let near = Bbox::of(e)
            .is_some_and(|b| b.min_x <= x1 && b.max_x >= x0 && b.min_z <= z1 && b.max_z >= z0);
        if !near {
            continue;
        }
        let building = tags.contains_key("building") || tags.contains_key("building:part");
        let goes = if building {
            mostly_in(e, &drawn)
        } else if is_replaceable(e) {
            crate::models_3d::element_anchor(e).is_some_and(|at| drawn.contains(&at))
        } else {
            (is_footprint_element(e) || stands_on_a_roof(tags)) && on_it(e)
        };
        if goes {
            if args.debug {
                println!("  {} takes {}/{} too", landmark.name, key.0, key.1);
            }
            out.insert(key);
        }
    }
    take_relations_of(elements, &mut out);
    out
}

/// How far in from a model's edge its columns may stay under the ground, in blocks.
const BURIED_EDGE: usize = 4;

/// The columns in from the edge of the box whose highest block, `top`, lies under the ground
/// there: a flight of steps drawn for lower land. A pitch behind its stands is never reached.
pub(super) fn buried_edge(
    (x0, x1, z0, z1): (i32, i32, i32, i32),
    top: &dyn Fn(i32, i32) -> Option<i32>,
    ground: &dyn Fn(i32, i32) -> i32,
) -> HashSet<(i32, i32)> {
    let round = |(x, z): (i32, i32)| [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)];
    let mut edge: Vec<(i32, i32)> = (z0 - 1..=z1 + 1)
        .flat_map(|z| (x0 - 1..=x1 + 1).map(move |x| (x, z)))
        .filter(|&(x, z)| top(x, z).is_none())
        .collect();
    let mut buried = HashSet::new();
    for _ in 0..BURIED_EDGE {
        let under = |&(x, z): &(i32, i32)| top(x, z).is_some_and(|y| y < ground(x, z));
        edge = edge
            .into_iter()
            .flat_map(round)
            .filter(|at| !buried.contains(at) && under(at))
            .collect();
        edge.sort_unstable();
        edge.dedup();
        buried.extend(edge.iter().copied());
    }
    buried
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outer_steps_under_the_ground_stay_there_and_a_sunk_pitch_is_dug() {
        // A stand of 10 high round a pitch 3 under the ground, two steps down before it.
        let top = |x: i32, z: i32| {
            let inside = (0..20).contains(&x) && (0..20).contains(&z);
            inside.then(|| match x.min(z).min(19 - x).min(19 - z) {
                0 => 4,
                1 => 5,
                2 | 3 => 16,
                _ => 3,
            })
        };
        let got = buried_edge((0, 19, 0, 19), &top, &|_, _| 6);
        assert!(got.contains(&(0, 7)) && got.contains(&(1, 7)));
        assert!(!got.contains(&(2, 7)) && !got.contains(&(10, 10)));
        assert!(buried_edge((0, 19, 0, 19), &top, &|_, _| 4).is_empty());
    }

    fn way(id: u64, tags: &[(&str, &str)], pts: &[(i32, i32)]) -> ProcessedElement {
        ProcessedElement::Way(crate::osm_parser::ProcessedWay {
            id,
            tags: tags
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            nodes: pts
                .iter()
                .enumerate()
                .map(|(i, &(x, z))| crate::osm_parser::ProcessedNode {
                    id: id * 100 + (i % (pts.len() - 1)) as u64,
                    tags: Default::default(),
                    x,
                    z,
                })
                .collect(),
        })
    }
}
