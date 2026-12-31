//! Street, station and place names as data, for runs without map items: one small file per
//! region in `<world>/streets/`, which the server plugin shows as text to each player.
//! `r.<rx>.<rz>.json` is `{"v":1,"names":[[x, y, z, "kind", "name"], ...],"lines":{"name":
//! [[x, y, z, x, y, z], ...]}}`: kind `street`, `station`, `place` or `landmark`, lines the straight parts
//! of each named street, in the file of their middle. x and z are world blocks, y the ground
//! block in storey 0's frame: a layer world `k` has it at `y - k * step`.

use crate::osm_parser::ProcessedElement;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub const DIR: &str = "streets";
/// The same name this close (both axes) is written once: the nodes of one wide junction,
/// the platforms of one station.
const SAME_WITHIN: i32 = 32;
/// Bends of a street smaller than this are left out of its line.
const BEND: f64 = 3.0;
/// Longest straight part, so its heights follow the ground.
const PART: f64 = 64.0;

/// x, z, kind, name
pub type Point = (i32, i32, &'static str, String);

/// x, y, z, kind, name
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Name(pub i32, pub i32, pub i32, pub String, pub String);

/// A straight part of a street: name, x, z, x, z.
pub type Part = (String, [i32; 4]);
/// The same with heights: x, y, z, x, y, z.
pub type Line = (String, [i32; 6]);

#[derive(Serialize, Deserialize, Default)]
struct Tile {
    v: u32,
    #[serde(default)]
    names: BTreeSet<Name>,
    #[serde(default)]
    lines: BTreeMap<String, BTreeSet<[i32; 6]>>,
}

/// Douglas-Peucker: marks the points of `p[a..=b]` a line within `BEND` of all needs.
fn simplify(p: &[(i32, i32)], a: usize, b: usize, keep: &mut [bool]) {
    let (ax, az) = (f64::from(p[a].0), f64::from(p[a].1));
    let (dx, dz) = (f64::from(p[b].0) - ax, f64::from(p[b].1) - az);
    let len2 = dx * dx + dz * dz;
    let off = |q: (i32, i32)| {
        let (x, z) = (f64::from(q.0) - ax, f64::from(q.1) - az);
        let t = if len2 > 0.0 {
            ((x * dx + z * dz) / len2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (x - t * dx).hypot(z - t * dz)
    };
    let Some(far) = (a + 1..b).max_by(|&i, &j| off(p[i]).total_cmp(&off(p[j]))) else {
        return;
    };
    if off(p[far]) > BEND {
        keep[far] = true;
        simplify(p, a, far, keep);
        simplify(p, far, b, keep);
    }
}

/// The straight parts of every named street.
pub fn parts(elements: &[ProcessedElement]) -> Vec<Part> {
    let mut out = Vec::new();
    for element in elements {
        let ProcessedElement::Way(way) = element else {
            continue;
        };
        let Some(name) = crate::element_processing::signage::street_name(way) else {
            continue;
        };
        let p: Vec<(i32, i32)> = way.nodes.iter().map(|n| (n.x, n.z)).collect();
        if p.len() < 2 {
            continue;
        }
        let last = p.len() - 1;
        let mut keep = vec![false; p.len()];
        keep[0] = true;
        keep[last] = true;
        simplify(&p, 0, last, &mut keep);
        let mut kept = p.iter().zip(&keep).filter(|(_, k)| **k).map(|(q, _)| *q);
        let Some(mut from) = kept.next() else {
            continue;
        };
        for to in kept {
            let (dx, dz) = (f64::from(to.0 - from.0), f64::from(to.1 - from.1));
            let n = (dx.hypot(dz) / PART).ceil().max(1.0) as i32;
            let at = |i: i32| {
                let t = f64::from(i) / f64::from(n);
                (
                    from.0 + (dx * t).round() as i32,
                    from.1 + (dz * t).round() as i32,
                )
            };
            for i in 0..n {
                let (a, b) = (at(i), at(i + 1));
                if a != b {
                    out.push((name.clone(), [a.0, a.1, b.0, b.1]));
                }
            }
            from = to;
        }
    }
    out
}

fn middle(l: &[i32; 6]) -> (i32, i32, i32) {
    let mid = |a: i32, b: i32| (a + b).div_euclid(2);
    (mid(l[0], l[3]), mid(l[1], l[4]), mid(l[2], l[5]))
}

/// A named sight worth telling a player about as they come near: museums, attractions, castles, stadiums, big parks.
fn landmark(tags: &std::collections::HashMap<String, String>) -> bool {
    let tag = |k: &str| tags.get(k).map(String::as_str).unwrap_or("");
    matches!(
        tag("tourism"),
        "attraction" | "museum" | "zoo" | "theme_park" | "aquarium" | "viewpoint" | "gallery"
    ) || matches!(
        tag("historic"),
        "castle"
            | "monument"
            | "fort"
            | "ruins"
            | "archaeological_site"
            | "palace"
            | "city_gate"
            | "citywalls"
    ) || matches!(tag("leisure"), "stadium" | "park" | "nature_reserve")
        || matches!(tag("amenity"), "university" | "townhall")
        || matches!(tag("natural"), "peak" | "volcano")
        || tag("man_made") == "lighthouse"
}

/// Stations, stops and places of the area. Streets come from where their posts would stand.
pub fn places(elements: &[ProcessedElement]) -> BTreeSet<Point> {
    let mut out = BTreeSet::new();
    for element in elements {
        let tags = element.tags();
        let Some(name) = tags
            .get("name")
            .and_then(|n| crate::element_processing::signage::clean_name(n))
        else {
            continue;
        };
        let tag = |k: &str| tags.get(k).map(String::as_str).unwrap_or("");
        let kind = if matches!(
            tag("railway"),
            "station" | "halt" | "tram_stop" | "subway_entrance" | "platform"
        ) || matches!(tag("public_transport"), "station" | "platform")
            || tag("highway") == "bus_stop"
        {
            "station"
        } else if matches!(
            tag("place"),
            "city"
                | "town"
                | "village"
                | "hamlet"
                | "suburb"
                | "quarter"
                | "neighbourhood"
                | "isolated_dwelling"
                | "square"
                | "locality"
        ) {
            "place"
        } else if landmark(tags) {
            "landmark"
        } else {
            continue;
        };
        let (x, z) = match element {
            ProcessedElement::Node(n) => (n.x, n.z),
            ProcessedElement::Way(w) if !w.nodes.is_empty() => {
                let n = w.nodes.len() as i64;
                let sum = w.nodes.iter().fold((0i64, 0i64), |s, p| {
                    (s.0 + i64::from(p.x), s.1 + i64::from(p.z))
                });
                ((sum.0 / n) as i32, (sum.1 / n) as i32)
            }
            // ponytail: a station or place mapped only as a relation has no name here.
            _ => continue,
        };
        out.insert((x, z, kind, name));
    }
    out
}

/// Writes the names of one run. `owned` says which points this run decides: its own rectangle,
/// and in a layer world its own heights; older entries of those are replaced.
pub fn write(
    root: &Path,
    rect: (i32, i32, i32, i32),
    names: impl IntoIterator<Item = Name>,
    lines: impl IntoIterator<Item = Line>,
    owned: impl Fn(i32, i32, i32) -> bool,
) -> Result<usize, String> {
    let dir = root.join(DIR);
    let err = |e: std::io::Error| format!("streets: {e}");
    std::fs::create_dir_all(&dir).map_err(err)?;
    // Pieces of one job can share a region file.
    let lock = std::fs::File::create(dir.join(".lock")).map_err(err)?;
    fs2::FileExt::lock_exclusive(&lock).map_err(err)?;

    let mut tiles: BTreeMap<(i32, i32), Tile> = BTreeMap::new();
    let mut had = BTreeSet::new();
    for rx in (rect.0 >> 9) - 1..=(rect.2 >> 9) + 1 {
        for rz in (rect.1 >> 9) - 1..=(rect.3 >> 9) + 1 {
            let path = dir.join(format!("r.{rx}.{rz}.json"));
            if !path.exists() {
                continue;
            }
            let text = std::fs::read_to_string(&path).map_err(err)?;
            let mut tile: Tile = serde_json::from_str(&text)
                .map_err(|e| format!("streets: r.{rx}.{rz}.json: {e}"))?;
            had.insert((rx, rz));
            tile.names.retain(|n| !owned(n.0, n.1, n.2));
            for set in tile.lines.values_mut() {
                set.retain(|l| {
                    let (x, y, z) = middle(l);
                    !owned(x, y, z)
                });
            }
            tile.lines.retain(|_, set| !set.is_empty());
            tiles.insert((rx, rz), tile);
        }
    }
    let mut written = 0;
    let new: BTreeSet<Name> = names.into_iter().filter(|n| owned(n.0, n.1, n.2)).collect();
    for n in new {
        let near = |o: &Name| {
            o.3 == n.3
                && o.4 == n.4
                && (o.0 - n.0).abs() <= SAME_WITHIN
                && (o.2 - n.2).abs() <= SAME_WITHIN
        };
        let (rx, rz) = (n.0 >> 9, n.2 >> 9);
        let taken = (-1..=1).any(|i| {
            (-1..=1).any(|j| {
                tiles
                    .get(&(rx + i, rz + j))
                    .is_some_and(|t| t.names.iter().any(near))
            })
        });
        if !taken {
            tiles.entry((rx, rz)).or_default().names.insert(n);
            written += 1;
        }
    }
    for (name, l) in lines {
        let (x, y, z) = middle(&l);
        if owned(x, y, z) {
            let tile = tiles.entry((x >> 9, z >> 9)).or_default();
            tile.lines.entry(name).or_default().insert(l);
        }
    }
    for ((rx, rz), mut tile) in tiles {
        // Neighbour tiles were only read.
        if rx < rect.0 >> 9 || rx > rect.2 >> 9 || rz < rect.1 >> 9 || rz > rect.3 >> 9 {
            continue;
        }
        if tile.names.is_empty() && tile.lines.is_empty() && !had.contains(&(rx, rz)) {
            continue;
        }
        tile.v = 1;
        let text = serde_json::to_string(&tile).map_err(|e| format!("streets: {e}"))?;
        let tmp = dir.join(format!("r.{rx}.{rz}.json.tmp"));
        std::fs::write(&tmp, text).map_err(err)?;
        std::fs::rename(&tmp, dir.join(format!("r.{rx}.{rz}.json"))).map_err(err)?;
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(x: i32, y: i32, z: i32, n: &str) -> Name {
        Name(x, y, z, "street".into(), n.into())
    }

    #[test]
    fn runs_merge_replace_their_own_and_write_a_name_once() {
        let dir = tempfile::tempdir().unwrap();
        let rect = (-16, 0, 1023, 511);
        let all = [
            name(-5, 70, 3, "A"),
            name(20, 70, 3, "A"),
            name(600, 300, 9, "B"),
            name(2000, 1, 1, "out"),
        ];
        let inside = |x: i32, _: i32, z: i32| {
            (rect.0..=rect.2).contains(&x) && (rect.1..=rect.3).contains(&z)
        };
        let lines = [
            ("A".to_string(), [-40, 70, 3, 20, 71, 3]),
            ("B".to_string(), [600, 300, 9, 650, 302, 9]),
        ];
        // The second A is the first one's neighbour over a region line, "out" is not owned.
        assert_eq!(write(dir.path(), rect, all, lines, inside).unwrap(), 2);
        let path = |f: &str| dir.path().join(DIR).join(f);
        let read = |f: &str| std::fs::read_to_string(path(f)).unwrap();
        assert_eq!(
            read("r.-1.0.json"),
            r#"{"v":1,"names":[[-5,70,3,"street","A"]],"lines":{"A":[[-40,70,3,20,71,3]]}}"#
        );
        assert!(!path("r.0.0.json").exists());
        // Another layer's run over the same area leaves B (300) alone and renames A.
        let low = |x: i32, y: i32, z: i32| inside(x, y, z) && y < 244;
        assert_eq!(
            write(dir.path(), rect, [name(-5, 70, 3, "C\nD")], [], low).unwrap(),
            1
        );
        assert_eq!(
            read("r.-1.0.json"),
            r#"{"v":1,"names":[[-5,70,3,"street","C\nD"]],"lines":{}}"#
        );
        assert_eq!(
            read("r.1.0.json"),
            r#"{"v":1,"names":[[600,300,9,"street","B"]],"lines":{"B":[[600,300,9,650,302,9]]}}"#
        );
    }

    #[test]
    fn a_line_keeps_its_bends_and_is_cut_into_parts() {
        let node = |x, z| crate::osm_parser::ProcessedNode {
            id: 0,
            tags: Default::default(),
            x,
            z,
        };
        let way = crate::osm_parser::ProcessedWay {
            id: 1,
            tags: [("highway", "residential"), ("name", "A")]
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .into(),
            nodes: vec![node(0, 0), node(20, 1), node(40, 0), node(40, 100)],
        };
        assert_eq!(
            parts(&[ProcessedElement::Way(way)]),
            [[0, 0, 40, 0], [40, 0, 40, 50], [40, 50, 40, 100]].map(|l| ("A".to_string(), l))
        );
    }
}
