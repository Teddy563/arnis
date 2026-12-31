//! Casa Presei Libere (House of the Free Press, ex Casa Scanteii), Bucharest, Q2642991, at one block per metre,
//! x east, y up, z south. Stalinist "Seven Sisters" style, architect Horia Maicu, 1952-1956.
//!
//! Real size: 104 m with the spire (OSM `height` 104; the tower body is 91.6 m, Wikipedia / Wikidata Q2642991),
//! about 280 x 260 m on the ground with the long wings (OSM relation 15922160, min rectangle 261 x 280 m).
//! Built from the mapped `building:part` outlines: every part is a hollow shell (2 m walls, a floor slab each 4 m)
//! between its `min_height` and `height`: the 50 m central block (D), the 70 m tier, the 92 m tower with its stepped
//! stone crown (red star removed, a bare metal needle to 104 m), the four 57 m corner turrets with stone caps and metal
//! tips, four 24 m wings per side with 25 m end pavilions stepping to 45 m spires, and the low front block. The wall is
//! cream stone with tall recessed windows (1 wide between 2-wide piers); the 24 m wings stand on an open colonnade. The model is built square in its own
//! frame (u along the 70.2 degree axis of the outline, v across it), then turned by `kit::turn`.

use super::kit::*;
use std::collections::{HashMap, HashSet};

/// Point on the ground the model anchor is pinned to: the centroid of the outline (OSM relation 15922160).
pub const LAT: f64 = 44.4812705;
pub const LON: f64 = 26.071083;
/// OSM elements the model replaces besides those tagged `wikidata=Q2642991`: the untagged `building:part` ways.
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 202520870),
    ("way", 1177639748),
    ("way", 1177639749),
    ("way", 1177639732),
    ("way", 1186238115),
    ("way", 1186238114),
    ("way", 1186238113),
    ("way", 1186238112),
    ("way", 1177639730),
    ("way", 421276055),
    ("way", 1177639731),
    ("way", 421276049),
    ("way", 421276050),
    ("way", 1177639733),
    ("way", 421276047),
    ("way", 421276052),
    ("way", 421276051),
    ("way", 421276048),
    ("way", 1177639735),
    ("way", 1188643016),
    ("way", 1177639745),
    ("way", 1188643017),
    ("way", 1188643015),
    ("way", 1177639744),
    ("way", 1186238111),
    ("way", 1177639747),
    ("way", 1186238110),
    ("way", 1186238109),
    ("way", 1188643012),
    ("way", 1177639746),
    ("way", 1188643013),
    ("way", 1188643014),
    ("way", 1186238106),
    ("way", 1186238108),
    ("way", 1186238107),
    ("way", 1177639734),
    ("way", 421276059),
    ("way", 421276061),
    ("way", 421276063),
    ("way", 1177639736),
    ("way", 1177639737),
];
/// Model XZ that lands on (`LAT`, `LON`) (the turn pivot, checked in `build`).
pub const ANCHOR_X: f64 = 139.0;
pub const ANCHOR_Z: f64 = 176.0;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 0;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides (the parts are listed in `OSM_IDS`).
pub const SUPPRESS_HALF_X: f64 = 1.0;
pub const SUPPRESS_HALF_Z: f64 = 1.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 190;
pub const HEIGHT: i32 = 104;

/// Real bearing (degrees clockwise from east toward south) of the model's +u axis: the outline's main axis.
const TURN_DEG: f64 = 70.2;
/// The centroid in the square frame (u, v), where the turn is pivoted.
const PIVOT: (f64, f64) = (166.0, 146.0);
/// Floor-to-floor height (m) of the slabs and window rows.
const FLOOR: i32 = 4;
/// Height (m) of the stone plinth ring.
const PLINTH: i32 = 4;
/// Top of the tower shaft (m); the spire stands on it. Tower body 91.6 m in reality.
const SPIRE_Y: i32 = 92;
/// Half width (cells) of the spire's square at each layer from `SPIRE_Y` up: stepped stone crown, then the needle.
const SPIRE: [i32; 12] = [3, 3, 2, 2, 2, 1, 1, 1, 0, 0, 0, 0];

/// One `building:part` outline in the square frame (u, v), between two heights.
struct Part {
    min: i32,
    h: i32,
    /// Top layers stepped inward into a stone cap (metal tip on top).
    cap: i32,
    /// The tower: the spire is added on top.
    spire: bool,
    pts: &'static [(f32, f32)],
}

/// Outlines of the OSM parts rotated into the square frame (OSM heights; the three unmarked pavilions 24 m, the long low
/// annex 5 m).
const PARTS: &[Part] = &[
    Part {
        min: 0,
        h: 50,
        cap: 0,
        spire: false,
        pts: &[
            (212.9, 191.3),
            (200.4, 191.2),
            (196.7, 191.3),
            (196.7, 176.8),
            (203.3, 176.9),
            (203.3, 172.0),
            (201.6, 172.0),
            (201.6, 156.7),
            (201.6, 136.7),
            (201.6, 120.9),
            (203.4, 120.9),
            (203.4, 114.3),
            (196.8, 114.2),
            (196.8, 100.9),
            (199.6, 100.8),
            (211.2, 100.8),
            (227.8, 100.9),
            (227.8, 114.6),
            (220.5, 114.6),
            (220.4, 119.1),
            (223.4, 119.2),
            (223.4, 171.8),
            (220.4, 171.7),
            (220.4, 176.7),
            (226.9, 176.7),
            (226.9, 191.3),
        ],
    },
    Part {
        min: 50,
        h: 70,
        cap: 0,
        spire: false,
        pts: &[
            (217.3, 159.5),
            (217.2, 163.7),
            (207.9, 163.7),
            (207.9, 159.1),
            (203.7, 159.0),
            (203.8, 133.2),
            (208.1, 133.2),
            (208.1, 128.8),
            (216.8, 128.8),
            (216.9, 133.1),
            (221.9, 133.1),
            (221.8, 159.5),
        ],
    },
    Part {
        min: 70,
        h: 92,
        cap: 0,
        spire: true,
        pts: &[
            (218.2, 151.4),
            (209.2, 151.5),
            (209.1, 142.3),
            (218.2, 142.2),
        ],
    },
    Part {
        min: 0,
        h: 10,
        cap: 0,
        spire: false,
        pts: &[
            (201.6, 156.7),
            (159.2, 156.7),
            (159.3, 154.1),
            (155.1, 154.1),
            (154.8, 139.3),
            (159.3, 139.3),
            (159.3, 136.9),
            (201.6, 136.7),
        ],
    },
    Part {
        min: 50,
        h: 57,
        cap: 3,
        spire: false,
        pts: &[
            (207.6, 188.4),
            (198.4, 188.3),
            (198.4, 178.4),
            (207.6, 178.6),
        ],
    },
    Part {
        min: 50,
        h: 57,
        cap: 3,
        spire: false,
        pts: &[
            (225.6, 188.7),
            (216.4, 188.6),
            (216.4, 178.7),
            (225.6, 178.9),
        ],
    },
    Part {
        min: 50,
        h: 57,
        cap: 3,
        spire: false,
        pts: &[
            (207.8, 112.5),
            (198.6, 112.4),
            (198.7, 102.5),
            (207.8, 102.7),
        ],
    },
    Part {
        min: 50,
        h: 57,
        cap: 3,
        spire: false,
        pts: &[
            (225.8, 112.8),
            (216.6, 112.7),
            (216.6, 102.9),
            (225.8, 103.0),
        ],
    },
    Part {
        min: 0,
        h: 16,
        cap: 0,
        spire: false,
        pts: &[
            (212.9, 202.1),
            (200.3, 202.0),
            (200.4, 191.2),
            (212.9, 191.3),
        ],
    },
    Part {
        min: 0,
        h: 24,
        cap: 0,
        spire: false,
        pts: &[
            (155.1, 192.9),
            (170.6, 192.9),
            (170.6, 202.1),
            (167.3, 202.1),
            (167.3, 217.1),
            (152.1, 217.2),
            (134.5, 217.2),
            (134.6, 194.6),
            (134.2, 177.2),
            (134.2, 112.0),
            (134.2, 97.0),
            (134.1, 74.8),
            (151.8, 74.7),
            (168.0, 74.9),
            (168.2, 90.6),
            (169.8, 90.5),
            (169.8, 100.5),
            (154.7, 100.6),
            (154.8, 139.3),
            (155.1, 154.1),
            (155.0, 168.2),
        ],
    },
    Part {
        min: 0,
        h: 16,
        cap: 0,
        spire: false,
        pts: &[(211.2, 100.8), (199.6, 100.8), (199.6, 90.3), (211.2, 90.1)],
    },
    Part {
        min: 0,
        h: 24,
        cap: 0,
        spire: false,
        pts: &[
            (265.6, 218.5),
            (250.8, 218.5),
            (167.0, 218.3),
            (167.3, 217.1),
            (167.3, 202.1),
            (170.6, 202.1),
            (200.3, 202.0),
            (212.9, 202.1),
            (265.7, 202.2),
        ],
    },
    Part {
        min: 0,
        h: 24,
        cap: 0,
        spire: false,
        pts: &[
            (168.2, 90.6),
            (169.8, 90.5),
            (199.6, 90.3),
            (211.2, 90.1),
            (264.5, 89.6),
            (264.3, 73.9),
            (250.3, 74.1),
            (168.0, 74.9),
        ],
    },
    Part {
        min: 0,
        h: 12,
        cap: 0,
        spire: false,
        pts: &[(134.6, 194.6), (77.8, 194.5), (77.8, 177.2), (134.2, 177.2)],
    },
    Part {
        min: 0,
        h: 24,
        cap: 0,
        spire: false,
        pts: &[
            (150.5, 286.0),
            (168.9, 286.1),
            (168.9, 283.3),
            (168.9, 267.8),
            (166.9, 267.8),
            (167.0, 218.3),
            (167.3, 217.1),
            (152.1, 217.2),
            (152.0, 267.8),
            (150.5, 267.8),
        ],
    },
    Part {
        min: 0,
        h: 24,
        cap: 0,
        spire: false,
        pts: &[
            (168.0, 74.9),
            (151.8, 74.7),
            (151.8, 25.8),
            (150.1, 25.8),
            (150.1, 6.6),
            (169.9, 6.5),
            (169.9, 14.3),
            (169.9, 25.8),
            (167.5, 25.8),
        ],
    },
    Part {
        min: 0,
        h: 24,
        cap: 0,
        spire: false,
        pts: &[
            (250.3, 74.1),
            (249.9, 25.3),
            (248.5, 25.2),
            (248.3, 13.7),
            (248.3, 7.7),
            (266.3, 7.5),
            (266.4, 25.0),
            (263.5, 25.1),
            (264.3, 73.9),
        ],
    },
    Part {
        min: 0,
        h: 24,
        cap: 0,
        spire: false,
        pts: &[
            (249.2, 285.9),
            (249.2, 282.7),
            (249.2, 268.4),
            (250.9, 268.4),
            (250.8, 218.5),
            (265.6, 218.5),
            (265.8, 268.3),
            (266.5, 268.3),
            (266.6, 285.7),
        ],
    },
    Part {
        min: 0,
        h: 10,
        cap: 0,
        spire: false,
        pts: &[
            (134.2, 112.0),
            (43.1, 112.1),
            (40.5, 112.1),
            (29.1, 112.0),
            (29.4, 97.1),
            (134.2, 97.0),
        ],
    },
    Part {
        min: 30,
        h: 40,
        cap: 0,
        spire: false,
        pts: &[
            (163.9, 280.2),
            (155.4, 280.2),
            (155.3, 272.1),
            (162.4, 272.1),
            (163.9, 272.2),
        ],
    },
    Part {
        min: 0,
        h: 25,
        cap: 0,
        spire: false,
        pts: &[
            (168.9, 286.1),
            (150.5, 286.0),
            (150.5, 267.8),
            (152.0, 267.8),
            (166.9, 267.8),
            (168.9, 267.8),
            (168.9, 283.3),
        ],
    },
    Part {
        min: 40,
        h: 45,
        cap: 2,
        spire: false,
        pts: &[
            (158.4, 277.6),
            (158.3, 274.8),
            (160.9, 274.8),
            (160.8, 277.5),
        ],
    },
    Part {
        min: 25,
        h: 30,
        cap: 0,
        spire: false,
        pts: &[
            (165.4, 282.0),
            (153.9, 282.1),
            (153.7, 270.5),
            (165.3, 270.4),
        ],
    },
    Part {
        min: 0,
        h: 25,
        cap: 0,
        spire: false,
        pts: &[
            (169.9, 25.8),
            (167.5, 25.8),
            (150.1, 25.8),
            (150.1, 6.6),
            (169.9, 6.5),
            (169.9, 14.3),
        ],
    },
    Part {
        min: 40,
        h: 45,
        cap: 2,
        spire: false,
        pts: &[
            (256.7, 277.8),
            (256.7, 275.0),
            (259.2, 275.0),
            (259.2, 277.8),
        ],
    },
    Part {
        min: 0,
        h: 25,
        cap: 0,
        spire: false,
        pts: &[
            (266.6, 285.7),
            (249.2, 285.9),
            (249.2, 282.7),
            (249.2, 268.4),
            (250.9, 268.4),
            (265.8, 268.3),
            (266.5, 268.3),
        ],
    },
    Part {
        min: 30,
        h: 40,
        cap: 0,
        spire: false,
        pts: &[
            (262.3, 280.4),
            (253.6, 280.4),
            (253.7, 272.4),
            (262.3, 272.4),
        ],
    },
    Part {
        min: 25,
        h: 30,
        cap: 0,
        spire: false,
        pts: &[
            (263.7, 282.3),
            (252.1, 282.3),
            (252.0, 270.7),
            (263.7, 270.6),
        ],
    },
    Part {
        min: 25,
        h: 30,
        cap: 0,
        spire: false,
        pts: &[(165.4, 21.9), (153.8, 21.9), (153.7, 10.3), (165.3, 10.3)],
    },
    Part {
        min: 0,
        h: 25,
        cap: 0,
        spire: false,
        pts: &[
            (266.4, 25.0),
            (263.5, 25.1),
            (249.9, 25.3),
            (248.5, 25.2),
            (248.3, 13.7),
            (248.3, 7.7),
            (266.3, 7.5),
        ],
    },
    Part {
        min: 30,
        h: 40,
        cap: 0,
        spire: false,
        pts: &[
            (164.0, 20.0),
            (155.5, 20.0),
            (155.4, 12.0),
            (162.4, 12.0),
            (164.0, 12.0),
        ],
    },
    Part {
        min: 40,
        h: 45,
        cap: 2,
        spire: false,
        pts: &[(158.3, 17.3), (158.4, 14.5), (160.8, 14.6), (160.9, 17.4)],
    },
    Part {
        min: 25,
        h: 30,
        cap: 0,
        spire: false,
        pts: &[(262.7, 22.0), (251.1, 22.1), (251.0, 10.5), (262.6, 10.4)],
    },
    Part {
        min: 40,
        h: 45,
        cap: 2,
        spire: false,
        pts: &[(255.6, 17.6), (255.5, 14.8), (258.1, 14.7), (258.1, 17.6)],
    },
    Part {
        min: 30,
        h: 40,
        cap: 0,
        spire: false,
        pts: &[
            (261.2, 20.2),
            (252.6, 20.2),
            (252.6, 12.2),
            (259.7, 12.2),
            (261.1, 12.2),
        ],
    },
    Part {
        min: 0,
        h: 5,
        cap: 0,
        spire: false,
        pts: &[(77.8, 194.5), (29.2, 194.4), (29.1, 177.1), (77.8, 177.2)],
    },
    Part {
        min: 0,
        h: 24,
        cap: 0,
        spire: false,
        pts: &[
            (134.6, 194.6),
            (77.8, 194.5),
            (29.2, 194.4),
            (7.5, 194.4),
            (5.3, 194.3),
            (5.3, 216.9),
            (8.0, 217.0),
            (8.0, 220.0),
            (29.2, 220.0),
            (29.2, 217.1),
            (134.5, 217.2),
        ],
    },
    Part {
        min: 0,
        h: 24,
        cap: 0,
        spire: false,
        pts: &[
            (134.2, 97.0),
            (29.4, 97.1),
            (7.7, 97.2),
            (5.8, 97.1),
            (5.8, 75.2),
            (7.8, 75.2),
            (7.8, 72.4),
            (29.6, 72.4),
            (29.5, 75.0),
            (134.1, 74.8),
        ],
    },
    Part {
        min: 0,
        h: 26,
        cap: 0,
        spire: false,
        pts: &[
            (7.5, 194.4),
            (29.2, 194.4),
            (29.1, 177.1),
            (29.1, 112.0),
            (29.4, 97.1),
            (7.7, 97.2),
        ],
    },
    Part {
        min: 0,
        h: 24,
        cap: 0,
        spire: false,
        pts: &[
            (29.1, 220.0),
            (8.0, 220.0),
            (8.0, 217.0),
            (5.3, 216.9),
            (5.3, 194.3),
            (7.5, 194.4),
            (29.2, 194.4),
        ],
    },
    Part {
        min: 0,
        h: 24,
        cap: 0,
        spire: false,
        pts: &[
            (29.4, 97.1),
            (7.7, 97.2),
            (5.8, 97.1),
            (5.8, 75.2),
            (7.8, 75.2),
            (7.8, 72.4),
            (29.4, 72.5),
        ],
    },
];

type Cell = (i32, i32);

/// Warm cream stone of the piers.
const WALL: Block = END_STONE_BRICKS;
/// Slightly darker band at each floor.
const SPANDREL: Block = SMOOTH_SANDSTONE;
const CORNICE: Block = SMOOTH_QUARTZ;
const BASE: Block = STONE_BRICKS;
/// Dark window glass, set one block behind the pier face.
const GLAZING: Block = BLACK_STAINED_GLASS;
const FLOOR_SLAB: Block = SMOOTH_STONE;
const ROOF: Block = LIGHT_GRAY_CONCRETE;
/// Light stone of the caps and the crown.
const CAP: Block = SMOOTH_QUARTZ;
/// Colonnade columns.
const COLUMN: Block = QUARTZ_PILLAR;
/// Open colonnade at the foot of the 24 m wings: columns from y = 1 to `ARCADE_TOP`, lintel above.
const ARCADE_TOP: i32 = 6;
/// Column spacing (cells) of the colonnade.
const COLUMN_STEP: i32 = 4;

/// Cells whose centre lies inside the outline (even-odd rule).
fn mask(pts: &[(f32, f32)]) -> HashSet<Cell> {
    let (mut u0, mut u1, mut v0, mut v1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
    for &(u, v) in pts {
        (u0, u1, v0, v1) = (u0.min(u), u1.max(u), v0.min(v), v1.max(v));
    }
    let mut out = HashSet::new();
    for cv in v0.floor() as i32..=v1.ceil() as i32 {
        for cu in u0.floor() as i32..=u1.ceil() as i32 {
            let (x, y) = (cu as f32 + 0.5, cv as f32 + 0.5);
            let mut inside = false;
            for i in 0..pts.len() {
                let ((ax, ay), (bx, by)) = (pts[i], pts[(i + 1) % pts.len()]);
                if (ay > y) != (by > y) && x < (bx - ax) * (y - ay) / (by - ay) + ax {
                    inside = !inside;
                }
            }
            if inside {
                out.insert((cu, cv));
            }
        }
    }
    out
}

/// The mask pulled in by `k` cells on every side (square); never emptier than one cell of it.
fn erode(m: &HashSet<Cell>, k: i32) -> HashSet<Cell> {
    let mut cur = m.clone();
    for _ in 0..k {
        let next: HashSet<Cell> = cur
            .iter()
            .copied()
            .filter(|&(u, v)| (-1..=1).all(|dv| (-1..=1).all(|du| cur.contains(&(u + du, v + dv)))))
            .collect();
        if next.is_empty() {
            break;
        }
        cur = next;
    }
    cur
}

/// Occupied cells of every layer, plus for each capped column the layer where its copper roof starts.
struct Mass {
    layers: Vec<HashSet<Cell>>,
    cap_from: HashMap<Cell, i32>,
    /// Metal tips: centre cell and first layer of each turret cap.
    tips: Vec<(Cell, i32)>,
    /// Centre cell of the tower.
    tower: Cell,
}

fn mass() -> Mass {
    let mut layers: Vec<HashSet<Cell>> = vec![HashSet::new(); HEIGHT as usize];
    let mut cap_from = HashMap::new();
    let mut tips = Vec::new();
    let mut tower = (0, 0);
    for p in PARTS {
        let m = mask(p.pts);
        let shaft_top = if p.cap > 0 { p.h - p.cap } else { p.h };
        for y in p.min..shaft_top {
            layers[y as usize].extend(m.iter().copied());
        }
        for j in 0..p.cap {
            layers[(shaft_top + j) as usize].extend(erode(&m, j + 1));
        }
        if p.cap > 0 || p.spire {
            for &c in &m {
                cap_from.insert(c, p.h - p.cap.max(1) - 1);
            }
        }
        if p.cap > 0 {
            let (u0, u1) = (
                m.iter().map(|c| c.0).min().unwrap_or(0),
                m.iter().map(|c| c.0).max().unwrap_or(0),
            );
            let (v0, v1) = (
                m.iter().map(|c| c.1).min().unwrap_or(0),
                m.iter().map(|c| c.1).max().unwrap_or(0),
            );
            tips.push((((u0 + u1) / 2, (v0 + v1) / 2), p.h));
        }
        if p.spire {
            let (u0, u1) = (
                m.iter().map(|c| c.0).min().unwrap_or(0),
                m.iter().map(|c| c.0).max().unwrap_or(0),
            );
            let (v0, v1) = (
                m.iter().map(|c| c.1).min().unwrap_or(0),
                m.iter().map(|c| c.1).max().unwrap_or(0),
            );
            tower = ((u0 + u1) / 2, (v0 + v1) / 2);
        }
    }
    // The crown steps in, then the bare needle.
    for (j, &half) in SPIRE.iter().enumerate() {
        for v in tower.1 - half..=tower.1 + half {
            for u in tower.0 - half..=tower.0 + half {
                layers[SPIRE_Y as usize + j].insert((u, v));
            }
        }
    }
    // Close one-cell cracks between abutting parts.
    for l in &mut layers {
        let gaps: Vec<Cell> = l
            .iter()
            .flat_map(|&(u, v)| [(u + 1, v), (u, v + 1)])
            .filter(|&(u, v)| {
                !l.contains(&(u, v))
                    && ((l.contains(&(u - 1, v)) && l.contains(&(u + 1, v)))
                        || (l.contains(&(u, v - 1)) && l.contains(&(u, v + 1))))
            })
            .collect();
        l.extend(gaps);
    }
    Mass {
        layers,
        cap_from,
        tips,
        tower,
    }
}

/// Distance class of a cell from the open air in its layer: 1 on the facade, 2 behind it, 3 deeper.
fn depth(l: &HashSet<Cell>, (u, v): Cell) -> u8 {
    let open = |c: Cell| !l.contains(&c);
    let edge = |u: i32, v: i32| {
        open((u + 1, v)) || open((u - 1, v)) || open((u, v + 1)) || open((u, v - 1))
    };
    if edge(u, v) {
        1
    } else if edge(u + 1, v) || edge(u - 1, v) || edge(u, v + 1) || edge(u, v - 1) {
        2
    } else {
        3
    }
}

/// What a facade cell (distance 1 from the open air) becomes.
enum Wall {
    /// A solid block.
    Solid(Block),
    /// Left open: a recessed window (glass one block behind) or a colonnade bay.
    Open { glass: bool },
}

/// Facade at a wall cell: stone plinth, 1-wide recessed windows between 2-wide piers, a spandrel band at each floor,
/// a cornice under the roof; the low wings get an open colonnade instead of the plinth and lower windows.
fn facade(
    y: i32,
    (u, v): Cell,
    l: &HashSet<Cell>,
    below_roof: i32,
    cap: bool,
    arcade: bool,
) -> Wall {
    if cap {
        return Wall::Solid(CAP);
    }
    let across_u = !l.contains(&(u + 1, v)) || !l.contains(&(u - 1, v));
    let across_v = !l.contains(&(u, v + 1)) || !l.contains(&(u, v - 1));
    let corner = across_u && across_v;
    // Along the wall the bay index runs with v when the wall faces u, else with u.
    let along = if across_u { v } else { u };
    if arcade && y <= ARCADE_TOP {
        if y == 0 {
            return Wall::Solid(BASE);
        }
        return if corner || along.rem_euclid(COLUMN_STEP) == 0 {
            Wall::Solid(COLUMN)
        } else {
            Wall::Open {
                glass: (2..ARCADE_TOP).contains(&y),
            }
        };
    }
    if y < PLINTH && !arcade {
        return Wall::Solid(BASE);
    }
    if below_roof <= 2 || (arcade && y == ARCADE_TOP + 1) {
        return Wall::Solid(CORNICE);
    }
    if corner {
        return Wall::Solid(WALL);
    }
    if y % FLOOR == 0 {
        Wall::Solid(SPANDREL)
    } else if along.rem_euclid(3) == 0 {
        Wall::Open { glass: true }
    } else {
        Wall::Solid(WALL)
    }
}

/// The cell one step inward from a facade cell (opposite its single open side), if there is exactly one.
fn inward(l: &HashSet<Cell>, (u, v): Cell) -> Option<Cell> {
    let open: Vec<(i32, i32)> = [(1, 0), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .filter(|&(du, dv)| !l.contains(&(u + du, v + dv)))
        .collect();
    match open[..] {
        [(du, dv)] => Some((u - du, v - dv)),
        _ => None,
    }
}

pub fn build() -> PalettizedSchematic {
    let m = mass();
    // Columns of the 24 m wings (and the 12/16 m blocks) that stand on the colonnade.
    let height_of = |c: Cell| {
        m.layers
            .iter()
            .rposition(|l| l.contains(&c))
            .map_or(0, |y| y as i32 + 1)
    };
    let mut g = Grid::default();
    let mut glass: HashSet<(Cell, i32)> = HashSet::new();
    for (y, l) in m.layers.iter().enumerate() {
        let y = y as i32;
        let layer_at = |yy: i32| m.layers.get(yy as usize).filter(|_| yy >= 0);
        for &c in l {
            let cap = m.cap_from.get(&c).is_some_and(|&f| y >= f);
            let top = !layer_at(y + 1).is_some_and(|a| a.contains(&c));
            let bottom = !layer_at(y - 1).is_some_and(|a| a.contains(&c));
            let d = depth(l, c);
            // Layers up to the roof of this column, 1 at the roof cell.
            let to_roof = if top {
                1
            } else if !layer_at(y + 2).is_some_and(|a| a.contains(&c)) {
                2
            } else {
                3
            };
            let block = if top {
                if cap {
                    CAP
                } else if d == 1 {
                    CORNICE
                } else {
                    ROOF
                }
            } else if bottom
                || (d == 3
                    && (y % FLOOR == 0
                        || layer_at(y + 1).is_some_and(|a| a.contains(&c) && depth(a, c) < 3)))
            {
                // A slab also carries the walls of a storey or turret that starts above (not only every FLOOR layers).
                FLOOR_SLAB
            } else if d == 1 {
                let arcade = matches!(height_of(c), 12..=24) && !bottom;
                match facade(y, c, l, to_roof, cap, arcade) {
                    Wall::Solid(b) => b,
                    Wall::Open { glass: true } => {
                        if let Some(n) = inward(l, c) {
                            glass.insert((n, y));
                        }
                        continue;
                    }
                    Wall::Open { glass: false } => continue,
                }
            } else if d == 2 {
                if cap {
                    CAP
                } else {
                    WALL
                }
            } else {
                continue;
            };
            g.set(c.0, y, c.1, b(block));
        }
    }
    // Window glass sits behind the open facade cell, replacing the pier block that was placed there.
    for &((u, v), y) in &glass {
        if g.get(u, y, v).is_some() {
            g.set(u, y, v, b(GLAZING));
        }
    }
    // Metal tips on the turret caps and the needle of the tower.
    for &((u, v), top) in &m.tips {
        g.set(u, top, v, b(IRON_BARS));
        g.set(u, top + 1, v, b(IRON_BARS));
        g.set(u, top + 2, v, b(LIGHTNING_ROD));
    }
    let needle: Vec<usize> = (0..SPIRE.len()).filter(|&j| SPIRE[j] == 0).collect();
    for (k, &j) in needle.iter().enumerate() {
        let part = if k < 2 { IRON_BLOCK } else { IRON_BARS };
        g.set(m.tower.0, SPIRE_Y + j as i32, m.tower.1, b(part));
    }
    g.set(m.tower.0, HEIGHT - 1, m.tower.1, b(LIGHTNING_ROD));
    let (turned, anchor) = turn(&g, TURN_DEG, PIVOT);
    debug_assert_eq!(
        anchor,
        (ANCHOR_X, ANCHOR_Z),
        "turn pivot landed elsewhere: update ANCHOR_X/Z"
    );
    finish(&turned)
}
