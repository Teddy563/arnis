//! Tokyo Tower (Tokyo, Q183536), x east, y up, z south.
//!
//! 332.9 m lattice tower in international orange and white bands: four box girders flaring to an 85 m square
//! (mapped footings), an arch between each pair of feet, a two-storey Main Deck at 150 m, a round Top Deck
//! at 249.6 m and an antenna above, with the 5-storey FootTown (76 x 46 m, mapped outline) between the
//! legs. The square is turned 33.7 degrees against north, measured from the footings and FootTown.
//! The curve of the legs, the lattice, the bands and the decks are read off photographs (Wikimedia Commons).
//!
//! The map shows Tokyo at `MAP_SCALE` blocks per metre, so members one metre thick would alias. The tower is
//! laid out in map blocks and `spread` stretches that layout to metres: the map then shows it cell by cell.

use super::kit::*;
use std::collections::{HashMap, HashSet};

/// Centre of the tower square (mean of the four mapped footings).
pub const LAT: f64 = 35.658594;
pub const LON: f64 = 139.745452;
/// OSM elements the model replaces besides those tagged `wikidata=Q183536`: the decks, antenna
/// sections, footings and the mapped lattice members.
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 313815246),
    ("way", 313815247),
    ("way", 1244966979),
    ("way", 1244966985),
    ("way", 1244966986),
    ("way", 1244966987),
    ("way", 1244966988),
    ("way", 1244966989),
    ("way", 1244966990),
    ("way", 1244967004),
    ("way", 1244967005),
    ("way", 1244967006),
    ("way", 1244967007),
    ("way", 1244967008),
    ("way", 1244967009),
    ("way", 1245318714),
    ("way", 1245318715),
    ("way", 1245318716),
    ("way", 1245318717),
    ("way", 1245318720),
    ("way", 1245318721),
    ("way", 1245318724),
    ("way", 1245318725),
    ("way", 1245318726),
    ("way", 1245318727),
    ("way", 1245318728),
    ("way", 1245318729),
    ("way", 1245318730),
    ("way", 1245318731),
    ("way", 1245318734),
    ("way", 1245318735),
    ("way", 1245318736),
    ("way", 1245318737),
    ("way", 1245318738),
    ("way", 1245318739),
    ("way", 1245318742),
    ("way", 1245318743),
    ("way", 1245337009),
    ("way", 1245337010),
    ("way", 1245337011),
];
/// Model XZ that lands on (`LAT`, `LON`): the centre of cell (70, 70).
pub const ANCHOR_X: f64 = 70.5;
pub const ANCHOR_Z: f64 = 70.5;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 2;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides (the parts are
/// listed by id, so only a small box is needed and the neighbouring buildings stay).
pub const SUPPRESS_HALF_X: f64 = 6.0;
pub const SUPPRESS_HALF_Z: f64 = 6.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 66;
pub const HEIGHT: i32 = 333;

/// Map blocks per metre in Tokyo, and the layout cell that lands on the anchor.
const MAP_SCALE: f64 = 0.712;
const PIVOT: i32 = 48;
const C: f64 = PIVOT as f64 + 0.5;
/// Angle of the local u axis from east towards south, degrees.
const TURN_DEG: f64 = 33.7;
/// OSM offset of the tower centre from (35.65858, 139.74543), metres east / south.
const OSM_CENTRE: (f64, f64) = (2.0, -1.5);

/// Half distance between leg centres at the ground: the mapped footing pads are centred 42.65 m
/// from the axis (85.3 m between neighbours; ja.wikipedia gives 88 m between leg centres).
const BASE_HALF: f64 = 42.65;
/// Half distances under the Main Deck, above it and at the Top Deck.
const DECK_HALF: f64 = 10.0;
const NECK_HALF: f64 = 7.5;
const TOP_HALF: f64 = 3.4;
const DECK_Y: f64 = 143.0;
const TOP_DECK_Y: f64 = 245.0;
const TOP_Y: i32 = 332;

/// Main Deck and FootTown outlines from OSM, metres east / south of the point (35.65858, 139.74543).
const MAIN_DECK: &[(f64, f64)] = &[
    (1.7, 16.7),
    (0.6, 16.0),
    (-14.3, 5.9),
    (-14.9, 5.5),
    (-16.2, -1.4),
    (-6.5, -15.8),
    (-5.4, -17.5),
    (1.5, -18.8),
    (2.6, -18.1),
    (16.3, -8.9),
    (17.9, -7.8),
    (19.1, -0.9),
    (18.1, 0.5),
    (8.4, 14.9),
];
const FOOT_TOWN: &[(f64, f64)] = &[
    (45.6, 1.4),
    (-17.8, -41.1),
    (-43.7, -3.3),
    (1.9, 27.8),
    (0.0, 30.6),
    (1.2, 35.0),
    (16.3, 44.7),
];

/// Top of each paint band (m above ground), orange at the foot and at the tip: seven bands (ja.wikipedia).
/// The top three are mapped (OSM), the others measured on a photograph.
const BANDS: [f64; 6] = [178.0, 203.0, 227.0, 251.0, 274.0, 301.0];

/// Belts under the Main Deck (the arches end below the first), and from it up to the Top Deck.
const LOWER_BELTS: [f64; 9] = [31.0, 47.0, 62.0, 76.0, 90.0, 103.0, 115.0, 127.0, 137.0];
const UPPER_BELTS: [f64; 10] = [
    154.0, 163.0, 171.0, 179.0, 187.0, 195.0, 203.0, 211.0, 219.0, 227.0,
];

fn paint(y: f64) -> Part {
    let band = BANDS.iter().take_while(|&&top| y >= top).count();
    b(if band % 2 == 0 {
        ORANGE_CONCRETE
    } else {
        WHITE_CONCRETE
    })
}

/// Local (u, v) metres from the tower axis to a point of the layout, in blocks.
fn world(u: f64, v: f64) -> (f64, f64) {
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    (
        C + (u * c - v * s) * MAP_SCALE,
        C + (u * s + v * c) * MAP_SCALE,
    )
}

/// Local (u, v) in metres of the centre of a layout cell.
fn local(x: i32, z: i32) -> (f64, f64) {
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    let (dx, dz) = (
        (f64::from(x) + 0.5 - C) / MAP_SCALE,
        (f64::from(z) + 0.5 - C) / MAP_SCALE,
    );
    (dx * c + dz * s, dz * c - dx * s)
}

fn put(g: &mut Grid, x: i32, y: i32, z: i32, part: Part) {
    g.set(x, GROUND_Y + y, z, part);
}

// ---- legs and lattice ------------------------------------------------------------------------

/// Half distance between the leg centres at height `y`, fitted to the widths on a level photograph.
fn leg_half(y: f64) -> f64 {
    if y <= DECK_Y {
        DECK_HALF + (BASE_HALF - DECK_HALF) * (1.0 - y / DECK_Y).powf(3.1)
    } else {
        TOP_HALF
            + (NECK_HALF - TOP_HALF) * ((TOP_DECK_Y - y).max(0.0) / (TOP_DECK_Y - DECK_Y)).powf(1.5)
    }
}

/// A point of the lattice: metres along u and v, height.
type Node = (f64, f64, f64);

/// Point at `t` (-1..1) along a face of half width `half`, faces in turn round the tower.
fn on_face(face: usize, half: f64, t: f64, y: f64) -> Node {
    match face {
        0 => (half, t * half, y),
        1 => (-t * half, half, y),
        2 => (-half, -t * half, y),
        _ => (t * half, -half, y),
    }
}

/// A straight member between two nodes, `thick` blocks square.
fn member(g: &mut Grid, a: Node, c: Node, thick: i32) {
    let ((ax, az), (cx, cz)) = (world(a.0, a.1), world(c.0, c.1));
    let n = ((cx - ax).abs().max((cz - az).abs()).max((c.2 - a.2).abs()) * 2.0)
        .ceil()
        .max(1.0);
    // Odd widths lie round the line, even ones on the side of the tower axis.
    let from = |w: f64| {
        if thick % 2 == 1 {
            -(thick / 2)
        } else if w > C {
            1 - thick
        } else {
            0
        }
    };
    let (ox, oz) = (from((ax + cx) / 2.0), from((az + cz) / 2.0));
    for i in 0..=n as i32 {
        let t = f64::from(i) / n;
        let (x, z, y) = (
            ax + (cx - ax) * t,
            az + (cz - az) * t,
            a.2 + (c.2 - a.2) * t,
        );
        for dx in ox..ox + thick {
            for dz in oz..oz + thick {
                put(
                    g,
                    x.floor() as i32 + dx,
                    y.floor() as i32,
                    z.floor() as i32 + dz,
                    paint(y),
                );
            }
        }
    }
}

/// The four box girders, from the footings to the Top Deck.
fn legs(g: &mut Grid) {
    for corner in 0..4 {
        for y in 0..TOP_DECK_Y as i32 {
            let at = |y: f64| on_face(corner, leg_half(y), 1.0, y);
            let thick = if y < 47 {
                3
            } else if y < 144 {
                2
            } else {
                1
            };
            member(g, at(f64::from(y)), at(f64::from(y) + 1.0), thick);
        }
        // Footings: concrete pads 7 m square (as mapped), dug 2 m in and 1 m up.
        for x in 0..2 * PIVOT {
            for z in 0..2 * PIVOT {
                let ((u, v), foot) = (local(x, z), on_face(corner, BASE_HALF, 1.0, 0.0));
                if (u - foot.0).abs() <= 3.7 && (v - foot.1).abs() <= 3.7 {
                    (-2..=0).for_each(|y| put(g, x, y, z, b(LIGHT_GRAY_CONCRETE)));
                }
            }
        }
    }
}

const FOOT_STEPS: i32 = 12;

/// Point `i` of the arch across a face, from the foot on one side to the crown in the middle.
fn arch(face: usize, side: f64, i: i32) -> Node {
    let a = f64::from(i) / f64::from(FOOT_STEPS) * std::f64::consts::FRAC_PI_2;
    let y = 1.0 + (LOWER_BELTS[0] - 3.0) * a.sin();
    on_face(
        face,
        leg_half(y),
        side * (BASE_HALF - 4.5) * a.cos() / leg_half(y),
        y,
    )
}

/// The feet: the arches, webbed to the girders beside them, so every leg is a lattice fork.
fn arches(g: &mut Grid) {
    for face in 0..4 {
        for side in [-1.0, 1.0] {
            let girder = |i: i32| {
                let y = 1.0 + (LOWER_BELTS[0] - 1.0) * f64::from(i) / f64::from(FOOT_STEPS);
                on_face(face, leg_half(y), side, y)
            };
            for i in 0..FOOT_STEPS {
                member(g, arch(face, side, i), arch(face, side, i + 1), 2);
                if i % 2 == 0 && i > 0 {
                    member(g, girder(i), arch(face, side, i), 1);
                    member(g, girder(i + 2), arch(face, side, i), 1);
                }
            }
        }
    }
}

/// Belts round the tower and the bracing of the panels between them: two crosses a panel where the faces
/// are wide, one where they are slim.
fn lattice(g: &mut Grid, belts: &[f64]) {
    for (i, &y) in belts.iter().enumerate() {
        let half = leg_half(y);
        // Slim faces take one diagonal a panel, turning at every belt.
        let slim = y > 200.0;
        for face in 0..4 {
            let thick = if y < 100.0 { 2 } else { 1 };
            member(
                g,
                on_face(face, half, -1.0, y),
                on_face(face, half, 1.0, y),
                thick,
            );
            let Some(&up) = belts.get(i + 1) else {
                continue;
            };
            let node = |t: f64, y: f64| on_face(face, leg_half(y), t, y);
            let bays: &[f64] = if half > 11.0 {
                &[-1.0, 0.0, 1.0]
            } else {
                &[-1.0, 1.0]
            };
            for w in bays.windows(2) {
                if !slim || i % 2 == 0 {
                    member(g, node(w[0], y), node(w[1], up), 1);
                }
                if !slim || i % 2 == 1 {
                    member(g, node(w[1], y), node(w[0], up), 1);
                }
            }
        }
        // A deck of braces inside the belt, from the middle of each face to the next.
        if y < DECK_Y {
            for face in 0..4 {
                member(
                    g,
                    on_face(face, half, 0.0, y),
                    on_face((face + 1) % 4, half, 0.0, y),
                    1,
                );
            }
        }
    }
}

/// Lift shaft on the axis: an open cage round a glowing spine, the heart of the winter illumination.
fn shaft(g: &mut Grid) {
    for y in 1..245 {
        let r: i32 = if y < 160 { 2 } else { 1 };
        for dx in -r..=r {
            for dz in -r..=r {
                let part = match (dx.abs() == r, dz.abs() == r) {
                    (true, true) => paint(f64::from(y)),
                    _ if y % 8 == 0 => paint(f64::from(y)),
                    (false, false) if dx.abs() + dz.abs() < r => b(GLOWSTONE),
                    _ => continue,
                };
                put(g, PIVOT + dx, y, PIVOT + dz, part);
            }
        }
    }
}

/// The winter illumination: rows of round lamps in the belts, glowing braces behind them and lamps in the
/// webs of the feet, so the steel glows from within.
fn lights(g: &mut Grid) {
    let mut row = |a: Node, c: Node, every: f64| {
        let n = ((c.0 - a.0).hypot(c.1 - a.1) * MAP_SCALE / every)
            .round()
            .max(2.0) as i32;
        for i in 0..n {
            let t = (f64::from(i) + 0.5) / f64::from(n);
            let (x, z) = world(a.0 + (c.0 - a.0) * t, a.1 + (c.1 - a.1) * t);
            put(
                g,
                x.floor() as i32,
                (a.2 + (c.2 - a.2) * t) as i32,
                z.floor() as i32,
                b(GLOWSTONE),
            );
        }
    };
    for &y in LOWER_BELTS.iter().chain(&UPPER_BELTS) {
        let half = leg_half(y);
        for face in 0..4 {
            row(
                on_face(face, half, -1.0, y),
                on_face(face, half, 1.0, y),
                3.0,
            );
            if y < DECK_Y {
                row(
                    on_face(face, half, 0.0, y),
                    on_face((face + 1) % 4, half, 0.0, y),
                    1.0,
                );
            }
        }
    }
    for face in 0..4 {
        for side in [-1.0, 1.0] {
            for i in (0..FOOT_STEPS).step_by(2) {
                let (x, y, z) = arch(face, side, i);
                row((x, y, z), (x, y, z), 1.0);
            }
        }
    }
}

// ---- footprints ------------------------------------------------------------------------------

type Cells = HashSet<(i32, i32)>;

/// Layout cells whose centre passes the test, given in metres east and south of the axis.
fn cells(test: impl Fn(f64, f64) -> bool) -> Cells {
    let m = |i: i32| (f64::from(i) + 0.5 - C) / MAP_SCALE;
    (0..2 * PIVOT)
        .flat_map(|x| (0..2 * PIVOT).map(move |z| (x, z)))
        .filter(|&(x, z)| test(m(x), m(z)))
        .collect()
}

fn outline_of(poly: &[(f64, f64)]) -> Cells {
    cells(|x, z| {
        let (x, z) = (x + OSM_CENTRE.0, z + OSM_CENTRE.1);
        let mut hit = false;
        let mut j = poly.len() - 1;
        for i in 0..poly.len() {
            let (a, c) = (poly[i], poly[j]);
            if (a.1 > z) != (c.1 > z) && x < (c.0 - a.0) * (z - a.1) / (c.1 - a.1) + a.0 {
                hit = !hit;
            }
            j = i;
        }
        hit
    })
}

/// A round set, its radius in blocks.
fn disc(r: f64) -> Cells {
    cells(|x, z| x.hypot(z) * MAP_SCALE <= r)
}

const SIDES: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

fn rim(set: &Cells) -> Cells {
    set.iter()
        .copied()
        .filter(|&(x, z)| SIDES.iter().any(|&(a, c)| !set.contains(&(x + a, z + c))))
        .collect()
}

fn shrink(set: &Cells, k: i32) -> Cells {
    (0..k).fold(set.clone(), |s, _| &s - &rim(&s))
}

fn grow(set: &Cells) -> Cells {
    set.iter()
        .flat_map(|&(x, z)| [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)].map(|(a, c)| (x + a, z + c)))
        .collect()
}

fn layer(g: &mut Grid, set: &Cells, y: i32, part: Part) {
    for &(x, z) in set {
        put(g, x, y, z, part);
    }
}

/// Place along the nearer side of a wall in the turned frame, in blocks: the rhythm of posts and windows.
fn along(x: i32, z: i32, set: &Cells) -> i32 {
    let (u, v) = local(x, z);
    let near = |du: f64, dv: f64| {
        let (a, c) = world(u + du, v + dv);
        set.contains(&(a.floor() as i32, c.floor() as i32))
    };
    // On a side that faces u the wall runs along v.
    let faces_u = near(2.2, 0.0) != near(-2.2, 0.0);
    ((if faces_u { v } else { u }) * MAP_SCALE + 200.0).floor() as i32
}

// ---- FootTown and decks ----------------------------------------------------------------------

/// The five-storey FootTown: glazed ground floor under a lit canopy, window bands, brown cladding with white
/// lines above them, and the roof terrace between the legs.
fn foot_town(g: &mut Grid) {
    let area = outline_of(FOOT_TOWN);
    let (wall, back) = (rim(&area), rim(&shrink(&area, 1)));
    layer(g, &area, 0, b(SMOOTH_STONE));
    for (x, z) in &wall {
        let (x, z) = (*x, *z);
        let bay = along(x, z, &area).rem_euclid(6);
        for y in 1..=21 {
            let part = match y {
                1..=4 if bay == 0 => QUARTZ_PILLAR,
                4 if bay == 3 => WHITE_CONCRETE,
                1..=4 => GLASS,
                5 | 9 | 13 => WHITE_CONCRETE,
                6..=8 | 10..=12 if bay == 0 => LIGHT_GRAY_CONCRETE,
                6..=8 | 10..=12 if bay % 2 == 1 => GLASS,
                6 | 10 => WHITE_CONCRETE,
                6..=8 | 10..=12 => GLASS,
                17 | 21 => WHITE_CONCRETE,
                15 if bay == 3 => GLASS,
                19 if bay == 3 => GLASS,
                _ => BROWN_TERRACOTTA,
            };
            put(g, x, y, z, b(part));
        }
        put(g, x, 22, z, Part::Joined(IRON_BARS));
    }
    for floor in [5, 9, 13, 17, 21] {
        for &(x, z) in &shrink(&area, 1) {
            let lamp = (x + 2 * z).rem_euclid(5) == 0 && floor < 21;
            put(
                g,
                x,
                floor,
                z,
                b(if lamp {
                    SHROOMLIGHT
                } else if floor == 21 {
                    SMOOTH_STONE
                } else {
                    WHITE_CONCRETE
                }),
            );
        }
    }
    // Canopy over the ground floor, lamps under its edge.
    let first = &grow(&area) - &area;
    let second = &grow(&grow(&area)) - &grow(&area);
    layer(g, &first, 5, Part::Slab(SMOOTH_QUARTZ_SLAB, true));
    for &(x, z) in &second {
        put(
            g,
            x,
            5,
            z,
            if along(x, z, &grow(&area)).rem_euclid(6) == 3 {
                b(SHROOMLIGHT)
            } else {
                Part::Slab(SMOOTH_QUARTZ_SLAB, true)
            },
        );
    }
    // Terrace lights, plant rooms and the glazed head of the stairs.
    for &(x, z) in &back {
        if along(x, z, &area).rem_euclid(6) == 0 {
            put(g, x, 22, z, b(LANTERN));
        }
    }
    let inner = shrink(&area, 5);
    for &(x, z) in &inner {
        let (u, v) = local(x, z);
        let room =
            |u0: f64, u1: f64, v0: f64, v1: f64| (u0..u1).contains(&u) && (v0..v1).contains(&v);
        let h = if room(12.0, 26.0, -8.0, 6.0) {
            4
        } else if room(-28.0, -16.0, -6.0, 8.0) {
            3
        } else {
            0
        };
        for y in 22..22 + h {
            put(
                g,
                x,
                y,
                z,
                b(if y == 21 + h {
                    WHITE_CONCRETE
                } else if h == 3 {
                    GLASS
                } else {
                    LIGHT_GRAY_CONCRETE
                }),
            );
        }
        if h == 3 && (x + 2 * z).rem_euclid(5) == 0 {
            put(g, x, 22, z, b(SHROOMLIGHT));
        }
    }
}

/// One glazed storey: white mullions and sill, lamps in the ceiling behind them.
fn storey(g: &mut Grid, area: &Cells, floor: i32, glass: i32, post: impl Fn(i32, i32) -> bool) {
    layer(g, area, floor, b(WHITE_CONCRETE));
    for &(x, z) in &rim(area) {
        for y in floor + 1..=floor + glass {
            put(
                g,
                x,
                y,
                z,
                b(if post(x, z) { WHITE_CONCRETE } else { GLASS }),
            );
        }
    }
    for &(x, z) in &shrink(area, 1) {
        let lamp = (x + 2 * z).rem_euclid(5) == 0;
        put(
            g,
            x,
            floor + glass + 1,
            z,
            b(if lamp { SHROOMLIGHT } else { WHITE_CONCRETE }),
        );
    }
    layer(g, &rim(area), floor + glass + 1, b(WHITE_CONCRETE));
}

/// The two-storey Main Deck on struts, with its railed roof and the white plant room on it.
fn main_deck(g: &mut Grid) {
    let area = outline_of(MAIN_DECK);
    // Underside: a flat soffit with a sloping skirt, lit from below.
    layer(g, &shrink(&area, 2), 142, b(SMOOTH_STONE));
    layer(g, &shrink(&area, 1), 143, b(SMOOTH_STONE));
    for floor in [144, 148] {
        storey(g, &area, floor, 3, |x, z| {
            along(x, z, &area).rem_euclid(3) == 0
        });
    }
    for (x, z) in rim(&area) {
        put(g, x, 153, z, Part::Joined(IRON_BARS));
    }
    for face in 0..4 {
        for t in [-0.7, 0.0, 0.7] {
            let y = LOWER_BELTS[8];
            let (from, to) = (
                on_face(face, leg_half(y), t, y - 3.0),
                on_face(face, leg_half(y) + 5.0, t, 142.0),
            );
            member(g, from, to, 1);
        }
    }
    let plant = cells(|x, z| {
        let (s, c) = TURN_DEG.to_radians().sin_cos();
        (x * c + z * s).abs() < 5.0 && (z * c - x * s).abs() < 5.0
    });
    for y in 153..=158 {
        for &(x, z) in &rim(&plant) {
            put(
                g,
                x,
                y,
                z,
                b(if y == 156 {
                    LIGHT_GRAY_CONCRETE
                } else {
                    WHITE_CONCRETE
                }),
            );
        }
    }
    layer(g, &plant, 159, b(WHITE_CONCRETE));
}

/// White balconies with dishes on the band above the Main Deck.
fn balconies(g: &mut Grid) {
    for (i, y) in [179.0, 187.0, 195.0].into_iter().enumerate() {
        let half = leg_half(y) + 2.4;
        let inside = leg_half(y) - 1.0;
        let ring = cells(|x, z| {
            let (s, c) = TURN_DEG.to_radians().sin_cos();
            let far = (x * c + z * s).abs().max((z * c - x * s).abs());
            (inside..=half).contains(&far)
        });
        layer(g, &ring, y as i32, b(WHITE_CONCRETE));
        for face in 0..4 {
            let t = if (face + i) % 2 == 0 { 0.6 } else { -0.6 };
            let p = on_face(face, half, t, y);
            let (x, z) = world(p.0, p.1);
            for dy in 1..=2 {
                put(
                    g,
                    x.floor() as i32,
                    y as i32 + dy,
                    z.floor() as i32,
                    b(LIGHT_GRAY_CONCRETE),
                );
            }
        }
    }
}

/// The service ring at 230 m and the round Top Deck: white bowl, glazed storey, striped drum.
fn top_deck(g: &mut Grid) {
    for (y, r) in [
        (229, 3.4),
        (230, 4.5),
        (231, 4.5),
        (232, 4.5),
        (233, 4.0),
        (241, 3.4),
        (242, 4.0),
        (243, 4.5),
        (244, 5.0),
    ] {
        let part = if y == 231 {
            LIGHT_GRAY_CONCRETE
        } else {
            WHITE_CONCRETE
        };
        layer(g, &disc(r), y, b(part));
    }
    let deck = disc(5.0);
    storey(g, &deck, 245, 4, |x, z| (x + z).rem_euclid(4) == 0);
    for y in 251..=257 {
        let part = b(if y > 251 && y % 2 == 0 {
            ORANGE_CONCRETE
        } else {
            WHITE_CONCRETE
        });
        layer(g, &rim(&deck), y, part);
    }
    layer(g, &deck, 258, b(ORANGE_CONCRETE));
    layer(g, &disc(3.4), 259, b(ORANGE_CONCRETE));
}

/// The antenna: a square lattice mast lit from inside, the closed mast and the pole above it.
fn antenna(g: &mut Grid) {
    for y in 259..=TOP_Y {
        let colour = paint(f64::from(y) + 0.5);
        for dx in -1..=1i32 {
            for dz in -1..=1i32 {
                let part = match (dx.abs() + dz.abs(), y) {
                    (0, TOP_Y) => b(LIGHTNING_ROD),
                    (0, 314..) => colour,
                    (_, 314..) => continue,
                    (_, 301..) => colour,
                    (2, _) => colour,
                    (0, _) if y % 6 == 0 => b(GLOWSTONE),
                    (1, _) if y % 3 == 0 => colour,
                    _ => continue,
                };
                put(g, PIVOT + dx, y, PIVOT + dz, part);
            }
        }
    }
    for y in [274, 301] {
        layer(g, &disc(2.4), y, b(WHITE_CONCRETE));
    }
    for (dx, dz) in SIDES {
        put(g, PIVOT + 2 * dx, 302, PIVOT + 2 * dz, b(LANTERN));
        put(g, PIVOT + 2 * dx, 275, PIVOT + 2 * dz, b(LANTERN));
        put(g, PIVOT + dx, 314, PIVOT + dz, b(LANTERN));
    }
}

fn layout() -> Grid {
    let mut g = Grid::default();
    foot_town(&mut g);
    shaft(&mut g);
    legs(&mut g);
    arches(&mut g);
    lattice(&mut g, &LOWER_BELTS);
    lattice(&mut g, &UPPER_BELTS);
    main_deck(&mut g);
    balconies(&mut g);
    top_deck(&mut g);
    antenna(&mut g);
    lights(&mut g);
    // Twice: a loose member may hang on another one.
    tie_small(&mut g, GROUND_Y, 400);
    tie_small(&mut g, GROUND_Y, 400);
    drop_floating(&mut g, GROUND_Y, 40);
    g
}

/// Stretches the layout to metres: every model cell takes the layout cell that the map shows there.
fn spread(g: &Grid) -> Grid {
    let mut columns: HashMap<(i32, i32), Vec<(i32, Part)>> = HashMap::new();
    for (&(x, y, z), &p) in &g.cells {
        columns.entry((x, z)).or_default().push((y, p));
    }
    let shown =
        |m: i32, anchor: f64| ((f64::from(m) + 0.5 - anchor) * MAP_SCALE).floor() as i32 + PIVOT;
    let mut out = Grid::default();
    for x in 0..2 * ANCHOR_X as i32 {
        for z in 0..2 * ANCHOR_Z as i32 {
            for &(y, p) in columns
                .get(&(shown(x, ANCHOR_X), shown(z, ANCHOR_Z)))
                .into_iter()
                .flatten()
            {
                out.set(x, y, z, p);
            }
        }
    }
    out
}

pub fn build() -> PalettizedSchematic {
    finish(&spread(&layout()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_layout_cell_is_shown_and_the_bands_alternate() {
        let (g, out) = (layout(), spread(&layout()));
        let shown = |m: i32| ((f64::from(m) + 0.5 - ANCHOR_X) * MAP_SCALE).floor() as i32 + PIVOT;
        let seen: HashSet<_> = out
            .cells
            .keys()
            .map(|&(x, y, z)| (shown(x), y, shown(z)))
            .collect();
        assert_eq!(seen.len(), g.cells.len());
        assert_eq!(
            out.cells.keys().map(|c| c.1).max(),
            Some(GROUND_Y + HEIGHT - 1)
        );
        assert!(
            paint(10.0) == b(ORANGE_CONCRETE)
                && paint(190.0) == b(WHITE_CONCRETE)
                && paint(320.0) == b(ORANGE_CONCRETE)
        );
    }
}
