//! Schloss Schoenbrunn (Vienna, Q131330) at one block per metre, x east, y up, z south.
//!
//! The Habsburg summer palace, remodelled 1743-1763 by Nikolaus Pacassi for Maria Theresa (en/de
//! Wikipedia, UNESCO ref 786): a long main block with a taller central projection and two wings.
//! Light "Schoenbrunn yellow" walls, cream-white colossal pilasters and window dressings, a
//! balustraded cornice with statues and urns, low brown-red hipped roofs. Both main fronts are
//! built: the garden front with its arcade, terrace and two straight flights, the Ehrenhof front
//! with the two curved flights up to the first floor. Facade rhythm after photos (Commons,
//! "Wien - Schloss Schoenbrunn"): tall ground and first-floor windows, a mezzanine row, a top row,
//! arched windows in the centre and its attic.
//!
//! Numbers come from the OSM way 8756754 (179.7 m long, 59.4 m deep, outline traced below) and its
//! building:part ways. Cornice heights (wings 19 m, centre 23 m) are estimates ("est."). Garden
//! terraces, pavilions, the forecourt and the gate buildings are not part of the model.
//!
//! The long axis runs 19.9 degrees east toward south; the garden faces south-south-west. The model
//! is drawn straight into the world grid: each world cell is looked up in the (u, v) frame of that
//! axis (u along the front, v toward the garden), so no turned copy smears the window rhythm and
//! every recess and cornice steps along a world axis.

use super::kit::*;
use std::collections::{BTreeMap, VecDeque};

/// Outline centroid (OSM way 8756754) the anchor is pinned to.
pub const LAT: f64 = 48.1849399;
pub const LON: f64 = 16.3122632;
/// Palace building:part ways without their own wikidata tag (wings, centre, courtyard blocks, ramps).
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 807610167),
    ("way", 807610168),
    ("way", 807610172),
    ("way", 807610173),
    ("way", 807610174),
    ("way", 807610175),
    ("way", 807610176),
    ("way", 95454922),
    ("way", 95454928),
    ("way", 95454935),
    ("way", 807745171),
    ("way", 807745172),
    ("way", 807745173),
    ("way", 807745174),
    ("way", 807745175),
    ("way", 807745176),
    ("way", 807745177),
    ("way", 807745178),
    ("way", 807745179),
    ("way", 807745180),
    ("way", 807745181),
    ("way", 807745182),
    ("way", 807745183),
    ("way", 807745184),
];
/// Model XZ that lands on (`LAT`, `LON`).
pub const ANCHOR_X: f64 = 100.0;
pub const ANCHOR_Z: f64 = 72.0;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 2;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 90.0;
pub const SUPPRESS_HALF_Z: f64 = 30.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 110;
pub const HEIGHT: i32 = 29;

/// Clockwise turn (degrees, east toward south) of the (u, v) frame against the world.
const TURN_DEG: f64 = 19.9;
/// Outline centroid in (u, v) metres.
const PIVOT: (f64, f64) = (-1.14, -12.56);
/// Middle of the two main fronts along u.
const MID: f64 = 1.5;

/// Bamboo planks (as a double slab): the pale warm yellow that survives golden-hour light.
const WALL: Part = Part::Double(BAMBOO_SLAB);
const PILASTER: Block = SMOOTH_SANDSTONE;
const WHITE: Block = SMOOTH_QUARTZ;
const BASE: Block = CUT_SANDSTONE;
const ROOF: Block = MUD_BRICKS;
const ROOF_SLAB: Block = MUD_BRICK_SLAB;
const RAIL: Block = DIORITE_WALL;
const GLASS: Block = GRAY_STAINED_GLASS;
const DARK: Block = POLISHED_DEEPSLATE;

/// Cornice heights (m above the ground layer): wings and main body, centre block, courtyard blocks (OSM 13).
const H_WING: i32 = 19;
const H_CENTRE: i32 = 23;
const H_COURT: i32 = 13;
/// Roof rise above the cornice (m).
const RISE_WING: i32 = 5;
const RISE_CENTRE: i32 = 4;
/// Bay pitch along the facade: a pilaster cell, a wall cell, a 2-wide window, a wall cell.
const PITCH: i32 = 5;
/// Height of the first-floor terrace on both fronts.
const DECK: i32 = 6;

/// OSM way 8756754 in (u, v) metres, u along the 19.9 degree axis, v toward the garden.
const OUTLINE: [(f64, f64); 93] = [
    (-88.6, 5.0),
    (-88.3, -43.0),
    (-88.4, -47.7),
    (-65.3, -47.7),
    (-50.2, -47.7),
    (-50.2, -39.9),
    (-50.1, -25.9),
    (-33.3, -26.1),
    (-33.3, -12.2),
    (-13.8, -12.1),
    (-15.7, -12.8),
    (-17.2, -13.9),
    (-17.8, -15.1),
    (-17.8, -16.5),
    (-17.1, -17.8),
    (-15.8, -18.6),
    (-14.1, -19.9),
    (-13.2, -21.6),
    (-13.4, -23.8),
    (-10.8, -23.4),
    (-8.9, -22.2),
    (-10.0, -19.8),
    (-11.6, -17.6),
    (-13.7, -16.1),
    (-13.9, -15.7),
    (-13.7, -15.2),
    (-8.6, -15.3),
    (-8.6, -16.5),
    (-4.8, -16.5),
    (-4.8, -15.3),
    (-2.1, -15.3),
    (-1.4, -15.8),
    (-0.5, -16.0),
    (0.4, -16.2),
    (1.3, -16.3),
    (2.3, -16.3),
    (3.2, -16.2),
    (4.2, -15.8),
    (5.0, -15.2),
    (7.7, -15.2),
    (7.6, -16.5),
    (11.5, -16.5),
    (11.4, -15.2),
    (16.9, -15.2),
    (17.1, -15.7),
    (17.0, -16.0),
    (15.1, -17.4),
    (13.3, -19.6),
    (11.9, -22.1),
    (13.9, -23.3),
    (16.4, -23.6),
    (16.5, -21.5),
    (17.5, -19.6),
    (19.0, -18.5),
    (20.2, -17.6),
    (20.8, -16.3),
    (20.8, -14.8),
    (20.0, -13.4),
    (18.8, -12.4),
    (17.0, -12.0),
    (36.4, -11.9),
    (36.5, -25.3),
    (52.5, -25.1),
    (52.3, -47.7),
    (67.8, -47.7),
    (83.1, -47.6),
    (91.1, -47.8),
    (90.9, 5.6),
    (86.2, 5.5),
    (86.3, 7.7),
    (86.2, 9.9),
    (49.3, 9.9),
    (49.3, 6.3),
    (36.4, 6.2),
    (36.3, 7.2),
    (20.0, 7.1),
    (19.6, 8.8),
    (18.6, 10.1),
    (17.2, 10.7),
    (15.6, 11.0),
    (-12.6, 11.0),
    (-14.5, 10.7),
    (-15.8, 10.0),
    (-16.8, 8.6),
    (-17.1, 7.0),
    (-33.4, 7.0),
    (-33.5, 5.4),
    (-47.4, 5.6),
    (-47.5, 11.7),
    (-85.4, 11.7),
    (-85.5, 10.9),
    (-85.4, 9.6),
    (-85.4, 5.2),
];

/// Courtyard blocks (OSM parts 95454922, 95454928, 807610167/68, 95454935): `(u0, u1, v0, v1)`.
const COURTS: [(f64, f64, f64, f64); 3] = [
    (-69.4, -50.2, -15.6, -4.2),
    (-69.4, -61.3, -32.6, -26.4),
    (62.5, 80.5, -30.5, -7.0),
];
/// Centre block (OSM way 807610175): the entrance bay toward the Ehrenhof and the garden-side body.
const CENTRE: [(f64, f64, f64, f64); 2] = [(-13.0, 16.0, -12.3, -1.1), (-17.1, 20.1, -1.1, 11.2)];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Wing,
    Centre,
    Court,
}

fn inside_poly(u: f64, v: f64) -> bool {
    let mut inside = false;
    let n = OUTLINE.len();
    for i in 0..n {
        let (a, b) = (OUTLINE[i], OUTLINE[(i + 1) % n]);
        if (a.1 > v) != (b.1 > v) && u < (b.0 - a.0) * (v - a.1) / (b.1 - a.1) + a.0 {
            inside = !inside;
        }
    }
    inside
}

fn in_rect(r: (f64, f64, f64, f64), u: f64, v: f64) -> bool {
    u >= r.0 && u < r.1 && v >= r.2 && v < r.3
}

/// The Ehrenhof terrace and flights (OSM building:part ramps) lie in front of the centre.
fn in_ramp(u: f64, v: f64) -> bool {
    v < -12.3 && (-18.5..21.5).contains(&u) && inside_poly(u, v)
}

fn kind_uv(u: f64, v: f64) -> Option<Kind> {
    if !inside_poly(u, v) || in_ramp(u, v) {
        return None;
    }
    if CENTRE.iter().any(|&r| in_rect(r, u, v)) {
        return Some(Kind::Centre);
    }
    if COURTS.iter().any(|&r| in_rect(r, u, v)) {
        return Some(Kind::Court);
    }
    Some(Kind::Wing)
}

fn height_of(k: Option<Kind>) -> i32 {
    match k {
        Some(Kind::Wing) => H_WING,
        Some(Kind::Centre) => H_CENTRE,
        Some(Kind::Court) => H_COURT,
        None => 0,
    }
}

/// (u, v) of the centre of the world cell (x, z).
fn uv(x: i32, z: i32) -> (f64, f64) {
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    let (dx, dz) = (f64::from(x) + 0.5 - ANCHOR_X, f64::from(z) + 0.5 - ANCHOR_Z);
    (c * dx + s * dz + PIVOT.0, -s * dx + c * dz + PIVOT.1)
}

fn gy(h: i32) -> i32 {
    GROUND_Y + h
}

/// The world step closest to the (u, v) direction.
fn step(du: f64, dv: f64) -> Dir {
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    let (x, z) = (c * du - s * dv, s * du + c * dv);
    if x.abs() > z.abs() {
        if x > 0.0 {
            Dir::E
        } else {
            Dir::W
        }
    } else if z > 0.0 {
        Dir::S
    } else {
        Dir::N
    }
}

fn back(d: Dir) -> Dir {
    match d {
        Dir::N => Dir::S,
        Dir::S => Dir::N,
        Dir::E => Dir::W,
        Dir::W => Dir::E,
    }
}

fn shift(x: i32, z: i32, d: Dir, n: i32) -> (i32, i32) {
    let (dx, dz) = d.step();
    (x + dx * n, z + dz * n)
}

type Plan = BTreeMap<(i32, i32), Kind>;

fn plan() -> Plan {
    let mut p = Plan::new();
    for x in 0..=210 {
        for z in 0..=145 {
            let (u, v) = uv(x, z);
            if let Some(k) = kind_uv(u, v) {
                p.insert((x, z), k);
            }
        }
    }
    p
}

/// The face a surface cell shows at height `h`: outward (u, v) normal, or None for a corner.
fn face(u: f64, v: f64, h: i32) -> Option<(f64, f64)> {
    let open = |du: f64, dv: f64| height_of(kind_uv(u + du, v + dv)) < h;
    let ends = |d: f64| (open(0.0, d), open(d, 0.0));
    let (vp, up) = ends(1.3);
    let (vm, um) = ends(-1.3);
    match (vp || vm, up || um) {
        (true, false) => Some((0.0, if vp { 1.0 } else { -1.0 })),
        (false, true) => Some((if up { 1.0 } else { -1.0 }, 0.0)),
        _ => None,
    }
}

/// Column of the bay (0 pilaster, 2..=3 window) and bay number at facade coordinate `s`.
fn bay(s: f64) -> (i32, i32) {
    let r = (s - MID + 3.0).floor() as i32;
    (r.rem_euclid(PITCH), r.div_euclid(PITCH))
}

/// What one facade cell of the upper wall is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Cell {
    Wall,
    Trim,
    Pilaster,
    Window(i32),
    /// A ground arcade opening, two cells deep.
    Open,
}

fn design(k: Kind, h: i32, m: i32) -> Cell {
    use Cell::*;
    let glass = m == 2 || m == 3;
    if h == 1 {
        return Wall;
    }
    if h == DECK {
        return Trim;
    }
    if h < DECK {
        if k == Kind::Centre {
            return match (h, m) {
                (2..=4, 1..=3) => Open,
                (5, 2) => Open,
                (_, 0 | 4) => Trim,
                _ => Wall,
            };
        }
        return if glass && (2..=4).contains(&h) {
            Window(0)
        } else {
            Wall
        };
    }
    let top = height_of(Some(k));
    if h == top
        || (k == Kind::Wing && h == top - 1)
        || (k == Kind::Centre && (h == 17 || h == 18 || h == 22))
    {
        return Trim;
    }
    if m == 0 {
        return Pilaster;
    }
    match k {
        Kind::Centre => match h {
            7..=11 if glass => Window(1),
            12 if glass => Trim,
            11 if m == 1 || m == 4 => Trim,
            14 | 15 if glass => Window(2),
            16 if glass => Trim,
            19..=20 if glass => Window(3),
            21 if glass => Trim,
            _ => Wall,
        },
        Kind::Wing => match h {
            7..=10 if glass => Window(1),
            12 | 13 if glass => Window(2),
            15 | 16 if glass => Window(3),
            11 | 14 | 17 if glass => Trim,
            _ => Wall,
        },
        Kind::Court => match h {
            7..=9 if glass => Window(1),
            11 if glass => Window(2),
            _ => Wall,
        },
    }
}

fn masses_and_facades(g: &mut Grid, p: &Plan) {
    for (&(x, z), &k) in p {
        for y in 0..=GROUND_Y {
            g.set(x, y, z, b(BASE));
        }
        for h in 1..=height_of(Some(k)) {
            g.set(x, gy(h), z, WALL);
        }
    }
    let mut edits: Vec<((i32, i32, i32), Option<Part>)> = Vec::new();
    let mut deep: Vec<((i32, i32, i32), Part)> = Vec::new();
    let mut out: Vec<((i32, i32, i32), Part)> = Vec::new();
    for (&(x, z), &k) in p {
        let (u, v) = uv(x, z);
        for h in 1..=height_of(Some(k)) {
            let y = gy(h);
            let bare = Dir::ALL.iter().any(|&d| {
                let n = shift(x, z, d, 1);
                height_of(p.get(&n).copied()) < h
            });
            if !bare {
                continue;
            }
            let Some((nu, nv)) = face(u, v, h) else {
                g.set(x, y, z, b(WHITE));
                continue;
            };
            let dir = step(nu, nv);
            let s = if nv == 0.0 { v } else { u };
            let (m, n) = bay(s);
            // The bay must lie flat along this face to get openings.
            let lo = (n * PITCH) as f64 + MID - 3.0;
            let whole = [1.5, 3.9].iter().all(|&at| {
                let (pu, pv) = if nv == 0.0 {
                    (u, lo + at)
                } else {
                    (lo + at, v)
                };
                (-2..=2).any(|t| {
                    let t = f64::from(t) * 0.5;
                    let (a, b) = (pu + nu * t, pv + nv * t);
                    height_of(kind_uv(a, b)) >= h
                        && height_of(kind_uv(a + nu * 1.6, b + nv * 1.6)) < h
                })
            });
            let mut c = design(k, h, m);
            if !whole && matches!(c, Cell::Window(_) | Cell::Open) {
                c = Cell::Wall;
            }
            let out_at = shift(x, z, dir, 1);
            let in1 = shift(x, z, back(dir), 1);
            let in2 = shift(x, z, back(dir), 2);
            match c {
                Cell::Wall => {
                    if h < DECK && h % 2 == 1 {
                        g.set(x, y, z, b(BASE));
                    }
                }
                Cell::Trim => g.set(x, y, z, b(WHITE)),
                Cell::Pilaster => g.set(x, y, z, b(PILASTER)),
                Cell::Window(floor) => {
                    if p.contains_key(&in1) {
                        edits.push(((x, y, z), None));
                        deep.push(((in1.0, y, in1.1), b(GLASS)));
                        // Every third room is lit.
                        let lit = (n * 2 + floor).rem_euclid(3) == 0;
                        if p.contains_key(&in2) {
                            deep.push(((in2.0, y, in2.1), b(if lit { GLOWSTONE } else { DARK })));
                        }
                    }
                }
                Cell::Open => {
                    let in3 = shift(x, z, back(dir), 3);
                    if p.contains_key(&in2) && p.contains_key(&in3) {
                        edits.push(((x, y, z), None));
                        edits.push(((in1.0, y, in1.1), None));
                        deep.push((
                            (in2.0, y, in2.1),
                            b(if h == 4 && m == 2 { GLOWSTONE } else { DARK }),
                        ));
                    }
                }
            }
            // Relief in front of the wall.
            let top = height_of(Some(k));
            let cornice = h == top || (k == Kind::Centre && h == 18);
            if cornice {
                out.push((
                    (out_at.0, y, out_at.1),
                    hung(SMOOTH_SANDSTONE_STAIRS, back(dir)),
                ));
            } else if h == DECK {
                out.push((
                    (out_at.0, y, out_at.1),
                    Part::Slab(SMOOTH_QUARTZ_SLAB, true),
                ));
            } else if m == 0 && (h == top - 2 || (k == Kind::Centre && h == 16)) {
                out.push((
                    (out_at.0, y, out_at.1),
                    hung(SMOOTH_SANDSTONE_STAIRS, back(dir)),
                ));
            } else if c == Cell::Trim && (m == 2 || m == 3) && h == 11 {
                // hood over the tall first-floor windows
                out.push((
                    (out_at.0, y, out_at.1),
                    Part::Slab(SMOOTH_QUARTZ_SLAB, false),
                ));
            }
            // Balconies on the two end bays of the garden front.
            if h == DECK + 1 && nv > 0.0 && (1..=4).contains(&m) && (n == 15 || n == -15) {
                out.push(((out_at.0, y, out_at.1), Part::Joined(RAIL)));
            }
        }
    }
    for (c, part) in deep {
        g.set(c.0, c.1, c.2, part);
    }
    for (c, part) in edits {
        match part {
            Some(part) => g.set(c.0, c.1, c.2, part),
            None => g.clear(c.0, c.1, c.2),
        }
    }
    for (c, part) in out {
        if g.get(c.0, c.1, c.2).is_none() && !p.contains_key(&(c.0, c.2)) {
            g.set(c.0, c.1, c.2, part);
        }
    }
}

/// Chebyshev distance (cells) from each plan cell of kind `k` to the nearest cell that is not of that kind.
fn depth(p: &Plan, k: Kind) -> BTreeMap<(i32, i32), i32> {
    let mut d = BTreeMap::new();
    let mut q = VecDeque::new();
    for (&(x, z), &kk) in p {
        if kk != k {
            continue;
        }
        let edge = (-1..=1).any(|dz| (-1..=1).any(|dx| p.get(&(x + dx, z + dz)) != Some(&k)));
        if edge {
            d.insert((x, z), 1);
            q.push_back((x, z));
        }
    }
    while let Some((x, z)) = q.pop_front() {
        let dd = d[&(x, z)];
        for dz in -1..=1 {
            for dx in -1..=1 {
                let c = (x + dx, z + dz);
                if p.get(&c) == Some(&k) && !d.contains_key(&c) {
                    d.insert(c, dd + 1);
                    q.push_back(c);
                }
            }
        }
    }
    d
}

/// Roofs behind a balustrade with a pedestal, urn or statue over every pilaster.
fn roofs(g: &mut Grid, p: &Plan) {
    for k in [Kind::Wing, Kind::Centre, Kind::Court] {
        let top = height_of(Some(k));
        for (&(x, z), &dd) in &depth(p, k) {
            let free = Dir::ALL
                .iter()
                .any(|&d| height_of(p.get(&shift(x, z, d, 1)).copied()) < top);
            if dd == 1 && free {
                let (u, v) = uv(x, z);
                let pedestal = face(u, v, top).map(|(_nu, nv)| {
                    let (m, n) = bay(if nv == 0.0 { v } else { u });
                    (m == 0).then_some(n)
                });
                match pedestal {
                    Some(Some(n)) if k != Kind::Court => {
                        g.set(x, gy(top + 1), z, b(WHITE));
                        g.set(x, gy(top + 2), z, Part::Joined(RAIL));
                        if n.rem_euclid(2) == 0 {
                            // statue: body and head
                            g.set(x, gy(top + 3), z, b(END_ROD));
                        } else {
                            g.set(x, gy(top + 3), z, Part::Slab(SMOOTH_QUARTZ_SLAB, false));
                        }
                    }
                    _ => g.set(x, gy(top + 1), z, Part::Joined(RAIL)),
                }
                continue;
            }
            let half = match k {
                Kind::Wing => (dd - 1).clamp(1, 2 * RISE_WING),
                Kind::Centre => (dd - 1).clamp(1, 2 * RISE_CENTRE),
                Kind::Court => 1,
            };
            for y in gy(top + 1)..gy(top + 1) + half / 2 {
                g.set(x, y, z, b(ROOF));
            }
            if half % 2 == 1 {
                g.set(x, gy(top + 1) + half / 2, z, Part::Slab(ROOF_SLAB, false));
            }
        }
    }
}

/// A column from the ground slab up to height `h`.
fn pier(g: &mut Grid, x: i32, z: i32, h: i32, part: Part) {
    for y in 0..=GROUND_Y {
        g.set(x, y, z, b(BASE));
    }
    for k in 1..=h {
        g.set(x, gy(k), z, part);
    }
}

/// A flight cell: `half` half blocks high, stepping up toward `up`, with its parapet if `rail`.
fn flight(g: &mut Grid, x: i32, z: i32, half: i32, up: Dir, rail: bool) {
    pier(g, x, z, half / 2, WALL);
    let t = gy(half / 2 + 1);
    if half % 2 == 1 {
        g.set(x, t, z, stair(SMOOTH_QUARTZ_STAIRS, up));
    } else {
        g.set(x, t - 1, z, b(WHITE));
    }
    if rail {
        let base = t + half % 2 - 1;
        g.set(x, base, z, b(WHITE));
        g.set(x, base + 1, z, Part::Joined(RAIL));
    }
}

/// Ehrenhof side: the first-floor terrace on columns and the two curved flights.
fn ehrenhof(g: &mut Grid, p: &Plan) {
    for x in 0..=210 {
        for z in 0..=145 {
            let (u, v) = uv(x, z);
            if !in_ramp(u, v) || p.contains_key(&(x, z)) {
                continue;
            }
            let edge = Dir::ALL.iter().any(|&d| {
                let n = shift(x, z, d, 1);
                let (a, b) = uv(n.0, n.1);
                !in_ramp(a, b) && !p.contains_key(&n)
            });
            if v >= -16.6 {
                g.set(x, gy(DECK), z, b(WHITE));
                for y in 0..=GROUND_Y {
                    g.set(x, y, z, b(BASE));
                }
                if edge {
                    g.set(x, gy(DECK + 1), z, Part::Joined(RAIL));
                    let (m, _) = bay(u);
                    if m == 0 || m == 4 {
                        pier(g, x, z, DECK - 1, b(QUARTZ_PILLAR));
                        g.set(x, gy(DECK + 2), z, b(LANTERN));
                    }
                }
            } else {
                let half = (2.0 * f64::from(DECK) * ((v + 23.9) / 7.3))
                    .round()
                    .clamp(1.0, 2.0 * f64::from(DECK)) as i32;
                flight(g, x, z, half, step(0.0, 1.0), edge && v > -23.0);
            }
        }
    }
}

/// Garden side: the terrace over the arcade, its columns and the two straight flights.
fn garden_terrace(g: &mut Grid, p: &Plan) {
    for x in 0..=210 {
        for z in 0..=145 {
            let (u, v) = uv(x, z);
            let a = (u - MID).abs();
            if p.contains_key(&(x, z)) {
                continue;
            }
            if a <= 15.5 && (11.0..14.6).contains(&v) {
                g.set(x, gy(DECK), z, b(WHITE));
                for y in 0..=GROUND_Y {
                    g.set(x, y, z, b(BASE));
                }
                if v >= 13.4 {
                    g.set(x, gy(DECK + 1), z, Part::Joined(RAIL));
                    let (m, _) = bay(u);
                    if m == 0 || m == 4 {
                        pier(g, x, z, DECK - 1, b(QUARTZ_PILLAR));
                        g.set(x, gy(DECK + 2), z, b(LANTERN));
                    }
                }
            } else if a > 15.5 && a < 26.0 && (11.0..14.6).contains(&v) {
                let half = (2.0 * f64::from(DECK) * (26.0 - a) / 10.5).round().max(1.0) as i32;
                let up = step(if u > MID { -1.0 } else { 1.0 }, 0.0);
                flight(g, x, z, half, up, v >= 13.4 || v < 12.0);
            }
        }
    }
}

/// The attic crest of both centre fronts: a white cartouche with the golden eagle.
fn crests(g: &mut Grid, p: &Plan) {
    for (front, sign) in [(10.4, 1.0), (-11.5, -1.0)] {
        for (&(x, z), &k) in p {
            let (u, v) = uv(x, z);
            let a = (u - MID).abs();
            let in_row = (v - front) * sign <= 0.0 && (v - front) * sign > -1.2;
            if k != Kind::Centre || !in_row || a > 5.0 {
                continue;
            }
            let rise = if a <= 1.5 {
                4
            } else if a <= 3.0 {
                3
            } else {
                1
            };
            for h in H_CENTRE + 1..=H_CENTRE + rise {
                g.set(x, gy(h), z, b(WHITE));
            }
            // the eagle: a small gilt body with raised wings
            if a <= 0.6 {
                g.set(x, gy(H_CENTRE + 5), z, b(GOLD_BLOCK));
            } else if a <= 1.5 {
                g.set(
                    x,
                    gy(H_CENTRE + 5),
                    z,
                    Part::Slab(SMOOTH_QUARTZ_SLAB, false),
                );
            }
        }
    }
}

/// Chimneys on the wing roofs, a sparse regular grid.
fn chimneys(g: &mut Grid, p: &Plan) {
    for (&(x, z), &dd) in &depth(p, Kind::Wing) {
        let (u, v) = uv(x, z);
        if dd >= 10
            && (u.floor() as i32).rem_euclid(18) < 2
            && (v.floor() as i32).rem_euclid(12) < 1
        {
            for y in gy(H_WING + 3)..=gy(H_WING + RISE_WING + 2) {
                g.set(x, y, z, b(WHITE));
            }
        }
    }
}

pub fn build() -> PalettizedSchematic {
    let p = plan();
    let mut g = Grid::default();
    masses_and_facades(&mut g, &p);
    roofs(&mut g, &p);
    ehrenhof(&mut g, &p);
    garden_terrace(&mut g, &p);
    crests(&mut g, &p);
    chimneys(&mut g, &p);
    finish(&g)
}
