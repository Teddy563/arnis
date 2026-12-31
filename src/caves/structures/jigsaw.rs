//! Joining templates at their connector blocks, our own algorithm after minecraft.wiki "Jigsaw
//! Block" and "Jigsaw structure", with the pool and alias files as in "Template pool" and in the
//! user's own `worldgen/template_pool` and `worldgen/structure`.
//!
//! - A connector holds `name`, `target`, `pool`, `joint` and two priorities; its block state
//!   `orientation` gives the face it points to and its top.
//! - Another piece joins it with a connector facing back, whose `name` is the first one's
//!   `target`; on a floor or ceiling an `aligned` joint also asks for the same top. Pieces turn
//!   about the vertical only. The two connectors end up side by side.
//! - Connectors of a piece go by selection priority, pieces wait in a queue by placement priority.
//! - Candidates are drawn by weight from the pool, then from its fallback; at the full depth only
//!   the fallback is used. An empty element ends the connector.
//! - A piece stays within the bounds, where the world takes it, and meets no other piece; one that joins a
//!   connector pointing into its parent stays inside the parent.
//!
//! Only `single_pool_element`, `legacy_single_pool_element` and `empty_pool_element` are read:
//! the trial chamber pools hold no other kinds.

use super::Bbox;
use rand::rngs::ChaCha8Rng;
use rand::RngExt;
use serde_json::Value;
use std::collections::HashMap;

/// A direction as a unit step; y is up.
pub(super) type Face = [i32; 3];

pub(super) fn face(name: &str) -> Option<Face> {
    Some(match name {
        "down" => [0, -1, 0],
        "up" => [0, 1, 0],
        "north" => [0, 0, -1],
        "south" => [0, 0, 1],
        "west" => [-1, 0, 0],
        "east" => [1, 0, 0],
        _ => return None,
    })
}

#[derive(Clone, Debug)]
pub(super) struct Connector {
    pub pos: [i32; 3],
    pub front: Face,
    pub top: Face,
    pub name: String,
    pub target: String,
    pub pool: String,
    pub aligned: bool,
    pub select: i32,
    pub place: i32,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Shape {
    pub size: [i32; 3],
    pub connectors: Vec<Connector>,
}

/// A quarter turn clockwise seen from above, `turns` times.
pub(super) fn turn(v: Face, turns: u8) -> Face {
    (0..turns).fold(v, |v, _| [-v[2], v[1], v[0]])
}

/// Where a cell of a template of `size` lies after turning, from the turned box's low corner.
pub(super) fn turned(pos: [i32; 3], size: [i32; 3], turns: u8) -> [i32; 3] {
    let [x, y, z] = pos;
    let [w, _, l] = size;
    match turns % 4 {
        0 => [x, y, z],
        1 => [l - 1 - z, y, x],
        2 => [w - 1 - x, y, l - 1 - z],
        _ => [z, y, w - 1 - x],
    }
}

fn boxed(at: [i32; 3], size: [i32; 3], turns: u8) -> Bbox {
    let (w, l) = if turns.is_multiple_of(2) {
        (size[0], size[2])
    } else {
        (size[2], size[0])
    };
    Bbox {
        x0: at[0],
        y0: at[1],
        z0: at[2],
        x1: at[0] + w - 1,
        y1: at[1] + size[1] - 1,
        z1: at[2] + l - 1,
    }
}

fn holds(outer: &Bbox, b: &Bbox) -> bool {
    outer.x0 <= b.x0
        && outer.y0 <= b.y0
        && outer.z0 <= b.z0
        && outer.x1 >= b.x1
        && outer.y1 >= b.y1
        && outer.z1 >= b.z1
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Element {
    /// The template, or `None` for an empty element.
    pub location: Option<String>,
    /// The processor list: its id, or the list itself.
    pub processors: Value,
}

#[derive(Default)]
pub(super) struct Pool {
    pub elements: Vec<(Element, u32)>,
    pub fallback: String,
}

fn with_namespace(id: &str) -> String {
    if id.contains(':') {
        id.to_string()
    } else {
        format!("minecraft:{id}")
    }
}

impl Pool {
    pub fn parse(json: &Value) -> Option<Pool> {
        let elements = json["elements"]
            .as_array()?
            .iter()
            .map(|e| {
                let element = &e["element"];
                let element = Element {
                    location: element["location"].as_str().map(with_namespace),
                    processors: element["processors"].clone(),
                };
                (element, e["weight"].as_u64().unwrap_or(1) as u32)
            })
            .collect();
        Some(Pool {
            elements,
            fallback: with_namespace(json["fallback"].as_str().unwrap_or("empty")),
        })
    }

    /// Every element once, in an order drawn by weight.
    fn order(&self, rng: &mut ChaCha8Rng) -> Vec<Element> {
        let mut left: Vec<&(Element, u32)> = self.elements.iter().filter(|e| e.1 > 0).collect();
        let mut out = Vec::with_capacity(left.len());
        while !left.is_empty() {
            let mut at = rng.random_range(0..left.iter().map(|e| e.1).sum::<u32>());
            let i = left.iter().position(|e| {
                let here = at < e.1;
                at = at.wrapping_sub(e.1);
                here
            });
            out.push(left.remove(i.unwrap_or(0)).0.clone());
        }
        out
    }
}

/// What the joining reads. Ids carry their namespace.
pub(super) trait Library {
    fn pool(&self, id: &str) -> Option<&Pool>;
    fn shape(&self, template: &str) -> Option<&Shape>;
}

/// The `pool_aliases` of a structure file, decided once per structure.
pub(super) fn aliases(list: &Value, rng: &mut ChaCha8Rng) -> HashMap<String, String> {
    fn pick<'a>(list: &'a Value, rng: &mut ChaCha8Rng) -> Option<&'a Value> {
        let list = list.as_array()?;
        let total: u64 = list.iter().filter_map(|e| e["weight"].as_u64()).sum();
        let mut at = rng.random_range(0..total.max(1));
        list.iter().find_map(|e| {
            let w = e["weight"].as_u64().unwrap_or(0);
            let here = at < w;
            at = at.wrapping_sub(w);
            here.then_some(&e["data"])
        })
    }
    let mut out = HashMap::new();
    let mut todo: Vec<&Value> = list.as_array().into_iter().flatten().collect();
    todo.reverse();
    while let Some(entry) = todo.pop() {
        let kind = entry["type"].as_str().unwrap_or("");
        let target = match kind.rsplit(':').next() {
            Some("direct") => entry["target"].as_str(),
            Some("random") => pick(&entry["targets"], rng).and_then(Value::as_str),
            Some("random_group") => {
                let group = pick(&entry["groups"], rng).and_then(Value::as_array);
                todo.extend(group.into_iter().flatten().rev());
                None
            }
            _ => None,
        };
        if let (Some(alias), Some(target)) = (entry["alias"].as_str(), target) {
            out.insert(with_namespace(alias), with_namespace(target));
        }
    }
    out
}

/// A placed template.
#[derive(Clone, Debug)]
pub(super) struct Placed {
    pub element: Element,
    /// Low corner of the turned box.
    pub at: [i32; 3],
    pub turns: u8,
    pub bb: Bbox,
}

pub(super) struct Rules<'a> {
    pub start_pool: &'a str,
    /// The structure's `size`: how many pieces deep a branch may go.
    pub depth: u32,
    /// Every piece stays in here.
    pub outer: Bbox,
    pub aliases: &'a HashMap<String, String>,
    /// Whether the world takes a piece there.
    pub allowed: &'a dyn Fn(&Bbox) -> bool,
}

struct Space {
    outer: Bbox,
    taken: Vec<Bbox>,
}

struct Waiting {
    piece: usize,
    depth: u32,
    priority: i32,
    space: usize,
}

/// The structure that grows from the start pool at `at`; empty when the start does not fit.
pub(super) fn assemble(
    lib: &dyn Library,
    rules: &Rules,
    at: [i32; 3],
    rng: &mut ChaCha8Rng,
) -> Vec<Placed> {
    let start = lib
        .pool(rules.start_pool)
        .and_then(|p| p.order(rng).into_iter().next());
    let Some((element, shape)) = start.and_then(|e| {
        let shape = lib.shape(e.location.as_deref()?)?;
        Some((e, shape))
    }) else {
        return Vec::new();
    };
    let turns = rng.random_range(0..4u8);
    let bb = boxed(at, shape.size, turns);
    if !holds(&rules.outer, &bb) || !(rules.allowed)(&bb) {
        return Vec::new();
    }
    let mut spaces = vec![Space {
        outer: rules.outer,
        taken: vec![bb],
    }];
    let mut pieces = vec![Placed {
        element,
        at,
        turns,
        bb,
    }];
    let mut queue = vec![Waiting {
        piece: 0,
        depth: 0,
        priority: 0,
        space: 0,
    }];
    while !queue.is_empty() {
        // The highest priority, and of those the one that came first.
        let mut next = 0;
        for i in 1..queue.len() {
            if queue[i].priority > queue[next].priority {
                next = i;
            }
        }
        let parent = queue.remove(next);
        let piece = pieces[parent.piece].clone();
        let Some(shape) = piece.element.location.as_deref().and_then(|l| lib.shape(l)) else {
            continue;
        };
        let mut connectors: Vec<(u32, &Connector)> = shape
            .connectors
            .iter()
            .map(|c| (rng.random::<u32>(), c))
            .collect();
        connectors.sort_by_key(|(tie, c)| (-c.select, *tie));
        let mut inner: Option<usize> = None;
        for (_, from) in connectors {
            let p = turned(from.pos, shape.size, piece.turns);
            let front = turn(from.front, piece.turns);
            let top = turn(from.top, piece.turns);
            let here = [0, 1, 2].map(|i| piece.at[i] + p[i]);
            let there = [0, 1, 2].map(|i| here[i] + front[i]);
            let inward = holds(&piece.bb, &boxed(there, [1; 3], 0));
            let space = if inward {
                *inner.get_or_insert_with(|| {
                    spaces.push(Space {
                        outer: piece.bb,
                        taken: Vec::new(),
                    });
                    spaces.len() - 1
                })
            } else {
                parent.space
            };
            let id = rules.aliases.get(&from.pool).unwrap_or(&from.pool);
            let Some(pool) = lib.pool(id) else {
                continue;
            };
            let mut candidates = if parent.depth < rules.depth {
                pool.order(rng)
            } else {
                Vec::new()
            };
            candidates.extend(
                lib.pool(&pool.fallback)
                    .map(|f| f.order(rng))
                    .unwrap_or_default(),
            );
            // Inside its parent a piece is where the world already took one.
            let allowed = |b: &Bbox| space != 0 || (rules.allowed)(b);
            let found = fit(
                lib,
                &candidates,
                from,
                [there, front, top],
                &spaces[space],
                &allowed,
                rng,
            );
            if let Some((child, place)) = found {
                spaces[space].taken.push(child.bb);
                pieces.push(child);
                if parent.depth < rules.depth {
                    queue.push(Waiting {
                        piece: pieces.len() - 1,
                        depth: parent.depth + 1,
                        priority: place,
                        space,
                    });
                }
            }
        }
    }
    pieces
}

/// The first candidate, turn and connector that fit, and the connector's placement priority.
#[allow(clippy::too_many_arguments)]
fn fit(
    lib: &dyn Library,
    candidates: &[Element],
    from: &Connector,
    [there, front, top]: [[i32; 3]; 3],
    space: &Space,
    allowed: &dyn Fn(&Bbox) -> bool,
    rng: &mut ChaCha8Rng,
) -> Option<(Placed, i32)> {
    for element in candidates {
        let location = element.location.as_deref()?;
        let Some(shape) = lib.shape(location) else {
            continue;
        };
        let first = rng.random_range(0..4u8);
        for turns in (0..4).map(|i| (first + i) % 4) {
            let mut joins: Vec<(u32, &Connector)> = shape
                .connectors
                .iter()
                .filter(|c| {
                    c.name == from.target
                        && turn(c.front, turns) == front.map(|v| -v)
                        && (front[1] == 0 || !from.aligned || turn(c.top, turns) == top)
                })
                .map(|c| (rng.random::<u32>(), c))
                .collect();
            joins.sort_by_key(|(tie, c)| (-c.select, *tie));
            for (_, c) in joins {
                let p = turned(c.pos, shape.size, turns);
                let at = [0, 1, 2].map(|i| there[i] - p[i]);
                let bb = boxed(at, shape.size, turns);
                if holds(&space.outer, &bb)
                    && !space.taken.iter().any(|t| t.meets(&bb))
                    && allowed(&bb)
                {
                    let child = Placed {
                        element: element.clone(),
                        at,
                        turns,
                        bb,
                    };
                    return Some((child, c.place));
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    use serde_json::json;

    struct Made {
        pools: HashMap<String, Pool>,
        shapes: HashMap<String, Shape>,
    }

    impl Library for Made {
        fn pool(&self, id: &str) -> Option<&Pool> {
            self.pools.get(id)
        }
        fn shape(&self, id: &str) -> Option<&Shape> {
            self.shapes.get(id)
        }
    }

    fn connector(pos: [i32; 3], front: &str, name: &str) -> Connector {
        Connector {
            pos,
            front: face(front).unwrap(),
            top: [0, 1, 0],
            name: name.into(),
            target: "a:in".into(),
            pool: "a:halls".into(),
            aligned: false,
            select: 0,
            place: 0,
        }
    }

    /// A start with one door and a hall with a door at each end.
    fn made() -> Made {
        let pool = |id: &str| {
            Pool::parse(&json!({"fallback": "minecraft:empty", "elements": [
                {"weight": 1, "element": {"element_type": "single_pool_element", "location": id}}
            ]}))
            .unwrap()
        };
        let start = Shape {
            size: [3, 3, 3],
            connectors: vec![connector([2, 0, 1], "east", "a:start")],
        };
        let hall = Shape {
            size: [5, 3, 3],
            connectors: vec![
                connector([0, 0, 1], "west", "a:in"),
                connector([4, 0, 1], "east", "a:out"),
            ],
        };
        Made {
            pools: [("a:start", pool("a:start")), ("a:halls", pool("a:hall"))]
                .map(|(k, v)| (k.to_string(), v))
                .into(),
            shapes: [("a:start", start), ("a:hall", hall)]
                .map(|(k, v)| (k.to_string(), v))
                .into(),
        }
    }

    #[test]
    fn turning_keeps_connectors_on_their_side() {
        let size = [5, 3, 3];
        for turns in 0..4 {
            let b = boxed([0; 3], size, turns);
            let p = turned([4, 0, 1], size, turns);
            let f = turn(face("east").unwrap(), turns);
            let out = [p[0] + f[0], p[1], p[2] + f[2]];
            assert!(holds(&b, &boxed(p, [1; 3], 0)));
            assert!(!holds(&b, &boxed(out, [1; 3], 0)), "turns {turns}");
        }
    }

    #[test]
    fn halls_chain_to_the_depth_and_reach_without_overlap() {
        let (lib, none) = (made(), HashMap::new());
        let of = |depth, reach: i32, seed| {
            let rules = Rules {
                start_pool: "a:start",
                depth,
                outer: Bbox {
                    x0: -reach,
                    y0: -reach,
                    z0: -reach,
                    x1: reach,
                    y1: reach,
                    z1: reach,
                },
                aliases: &none,
                allowed: &|_| true,
            };
            let mut rng = ChaCha8Rng::seed_from_u64(seed);
            assemble(&lib, &rules, [0; 3], &mut rng)
        };
        for seed in 0..8 {
            let pieces = of(4, 100, seed);
            assert_eq!(pieces.len(), 5);
            for (i, a) in pieces.iter().enumerate() {
                assert!(pieces[..i].iter().all(|b| !a.bb.meets(&b.bb)));
            }
            assert!(of(20, 12, seed).len() < 4);
        }
    }

    #[test]
    fn aliases_resolve_to_one_target_each() {
        let list = json!([
            {"type": "minecraft:direct", "alias": "a:x", "target": "a:y"},
            {"type": "random", "alias": "a:r", "targets": [{"data": "a:s", "weight": 1}]},
            {"type": "random_group", "groups": [{"weight": 1, "data": [
                {"type": "direct", "alias": "a:g", "target": "a:h"}]}]}
        ]);
        let got = aliases(&list, &mut ChaCha8Rng::seed_from_u64(1));
        assert_eq!(got["a:x"], "a:y");
        assert_eq!(got["a:r"], "a:s");
        assert_eq!(got["a:g"], "a:h");
    }
}
