//! Palatul CEC (Casa de Economii si Consemnatiuni, Bucharest, Q5010221) at one block per metre,
//! x east, y up, z south.
//!
//! The 1897-1900 savings-bank palace by Paul Gottereau (Beaux-Arts / eclectic, Calea Victoriei 13,
//! facing the Postal Palace across the street): a rusticated base, two floors of recessed windows
//! between flush piers, string courses and a quartz cornice, a mansard roof with small dormers,
//! four corner pavilions with gables, coats of arms and copper cupolas, a central portal (two pairs
//! of composite columns carrying an entablature and a semicircular pediment) and, over the central
//! hall, a glass-and-metal dome on a drum with a small glazed lantern and a finial.
//!
//! Sources: Wikipedia (CEC Palace, Palatul CEC: architects, 1897-1900, portal arch on paired
//! composite columns, glass-and-metal dome, corner domes), Wikidata Q5010221, OSM way 973712798
//! (60.6 x 45.2 m outline, `building=public`, heritage LMI B-II-m-A-19845). No public source gives the
//! dome height: cornice 20 m, roof 24 m and a dome crown near 34 m (finial 41 m) are estimates from
//! photographs.
//!
//! OSM outline: long axis 102 degrees east toward south (parallel to Calea Victoriei, which runs
//! north-north-east), the 17 m portal block projecting 4 m from the east front. The model is built
//! square (long axis along +x, front toward -z) and turned by `kit::turn` about the outline centroid.
//! Cells stay on the mapped outline, so streets and the forecourt around it stay free.

use super::kit::*;
use std::f64::consts::TAU;

/// Point on the ground the model anchor is pinned to (centroid of the OSM outline).
pub const LAT: f64 = 44.432024664;
pub const LON: f64 = 26.09646327;
/// OSM elements the model replaces besides those tagged `wikidata=Q5010221` (its building:part ways).
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 657898086),
    ("way", 657898095),
    ("way", 657898083),
    ("relation", 13104091),
    ("way", 657898087),
    ("way", 657898056),
    ("way", 657898053),
    ("way", 657898093),
    ("way", 657898085),
    ("way", 657898096),
    ("way", 657898094),
    ("way", 657898097),
    ("way", 657898115),
    ("way", 657898079),
    ("way", 657898114),
    ("way", 657898077),
    ("way", 657898098),
    ("way", 657898074),
    ("relation", 13104092),
    ("way", 657898090),
    ("way", 657898091),
    ("way", 657898081),
    ("way", 657898088),
    ("way", 657898092),
    ("way", 657898117),
    ("way", 657898089),
    ("way", 657898068),
    ("way", 657898065),
    ("way", 657898072),
    ("way", 657898116),
    ("way", 657898099),
    ("way", 657898070),
    ("way", 657898118),
    ("way", 657898124),
    ("way", 657898100),
    ("way", 657898120),
    ("way", 657898101),
    ("way", 657898182),
    ("way", 657898213),
    ("way", 657898202),
    ("way", 657898123),
    ("way", 657898180),
    ("way", 657898181),
    ("way", 657898201),
    ("way", 657898212),
    ("way", 657898194),
    ("way", 657898214),
    ("way", 657898178),
    ("way", 657898174),
    ("way", 657898179),
    ("way", 657898232),
    ("way", 657898119),
    ("way", 657898185),
    ("way", 657898233),
    ("way", 657898122),
    ("way", 657898193),
    ("way", 657898200),
    ("way", 657898215),
    ("way", 657898121),
    ("way", 657898231),
    ("way", 657898219),
    ("way", 657898170),
    ("way", 657898184),
    ("way", 657898169),
    ("way", 657898197),
    ("way", 657898234),
    ("way", 657898177),
    ("way", 657898173),
    ("way", 657898218),
    ("way", 657898189),
    ("way", 657898209),
    ("way", 657898217),
    ("way", 657898176),
    ("way", 657898230),
    ("way", 657898199),
    ("way", 657898210),
    ("way", 657898172),
    ("way", 657898192),
    ("way", 657898198),
    ("way", 657898143),
    ("way", 657898171),
    ("way", 657898211),
    ("way", 657898222),
    ("way", 657898235),
    ("way", 657898175),
    ("way", 657898138),
    ("way", 657898216),
    ("way", 657898247),
    ("way", 657898221),
    ("relation", 13104229),
    ("way", 657898139),
    ("way", 657898144),
    ("way", 657898136),
    ("way", 657898137),
    ("way", 657898246),
    ("way", 657898187),
    ("way", 657898220),
    ("way", 657898190),
    ("way", 657898141),
    ("way", 657898236),
    ("way", 657898142),
    ("way", 657898191),
    ("way", 657898188),
    ("way", 657898207),
    ("way", 657898228),
    ("way", 657898227),
    ("way", 657898208),
    ("way", 657898140),
    ("way", 657898206),
    ("way", 657898229),
    ("way", 657898186),
    ("way", 657898226),
    ("way", 657898245),
    ("way", 657898131),
    ("way", 657898145),
    ("way", 657898205),
    ("way", 657898153),
    ("way", 657898130),
    ("way", 657898132),
    ("way", 657898223),
    ("way", 657898225),
    ("way", 657898154),
    ("way", 657898149),
    ("relation", 13104230),
    ("way", 657898129),
    ("relation", 13104090),
    ("way", 657898152),
    ("way", 657898244),
    ("way", 657898126),
    ("way", 657898125),
    ("way", 657898147),
    ("way", 657898224),
    ("way", 657898148),
    ("way", 657898127),
    ("way", 657898150),
    ("way", 657898134),
    ("way", 657898128),
    ("way", 657898151),
    ("way", 657898238),
    ("way", 657898239),
    ("way", 657898237),
    ("way", 657898167),
    ("way", 657898243),
    ("way", 657898156),
    ("way", 657898240),
    ("way", 657898183),
    ("way", 657898133),
    ("way", 657898155),
    ("way", 657898162),
    ("way", 657898164),
    ("way", 657898241),
    ("way", 657898163),
    ("relation", 13104231),
    ("way", 657898159),
    ("way", 657898158),
    ("way", 657898242),
    ("way", 657898161),
    ("way", 657898166),
    ("way", 657898160),
    ("way", 657898165),
];
/// Model XZ that lands on (`LAT`, `LON`): the centroid after the turn.
pub const ANCHOR_X: f64 = 27.0;
pub const ANCHOR_Z: f64 = 35.0;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 28.0;
pub const SUPPRESS_HALF_Z: f64 = 36.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 38;
pub const HEIGHT: i32 = 45;

/// Clockwise turn (degrees, east toward south) of the square model onto the outline's long axis.
const TURN_DEG: f64 = 102.0;
/// Outline centroid in the square frame (u along the long axis, v toward the back), m.
const PIVOT: (f64, f64) = (30.14, 23.59);

const G: i32 = GROUND_Y;
/// Main block cells: u 0..=59 along the front, v 5..=42 (front to back).
const U_MAX: i32 = 59;
const V_FRONT: i32 = 5;
const V_BACK: i32 = 42;
/// Portal block cells: u 22..=38, v 1..=4 (projecting 4 m from the front).
const PORCH_U: (i32, i32) = (22, 38);
const PORCH_V: (i32, i32) = (1, 4);
/// Axis of the portal and of the central dome (corner coordinates).
const AXIS_U: f64 = 30.5;
/// Central dome centre (u, v), corner coordinates.
const DOME_C: (f64, f64) = (AXIS_U, 23.5);
/// Corner pavilion cupola centres (u, v).
const CUPOLAS: [(f64, f64); 4] = [(6.0, 11.0), (54.0, 11.0), (6.0, 37.0), (54.0, 37.0)];
/// Heights (m above ground): top of the cornice, top of the roof layer.
const ROOF_Y: i32 = 23;

fn put(g: &mut Grid, u: i32, h: i32, v: i32, p: Part) {
    g.set(u, h + G, v, p);
}

fn unput(g: &mut Grid, u: i32, h: i32, v: i32) {
    g.clear(u, h + G, v);
}

fn main_cell(u: i32, v: i32) -> bool {
    (0..=U_MAX).contains(&u) && (V_FRONT..=V_BACK).contains(&v)
}

fn porch_cell(u: i32, v: i32) -> bool {
    (PORCH_U.0..=PORCH_U.1).contains(&u) && (PORCH_V.0..=PORCH_V.1).contains(&v)
}

fn in_footprint(u: i32, v: i32) -> bool {
    main_cell(u, v) || porch_cell(u, v)
}

/// Corner pavilion cell (12 x 12 at each corner of the main block).
fn pavilion(u: i32, v: i32) -> bool {
    main_cell(u, v) && (u <= 11 || u >= 48) && (v <= 16 || v >= 31)
}

/// Directions in which the cell borders the outside.
fn outward(u: i32, v: i32) -> Vec<Dir> {
    Dir::ALL
        .iter()
        .copied()
        .filter(|d| {
            let (dx, dz) = d.step();
            !in_footprint(u + dx, v + dz)
        })
        .collect()
}

/// Facade block of a course (hm above ground) on the plain wall.
fn wall_row(h: i32) -> Block {
    match h {
        0 => POLISHED_ANDESITE,
        1 | 3 => SANDSTONE,
        2 | 4 => CUT_SANDSTONE,
        5 | 12 | 19 => SMOOTH_QUARTZ,
        6 | 13 | 18 => CUT_SANDSTONE,
        _ => SMOOTH_SANDSTONE,
    }
}

/// Whether the facade opens a (recessed) window at this row; `centre` is the middle cell of the bay.
fn opening(h: i32, centre: bool) -> bool {
    match h {
        2 | 3 | 7..=10 | 14..=17 => true,
        4 | 11 => centre,
        _ => false,
    }
}

fn skin(g: &mut Grid, u: i32, v: i32, d: Dir) {
    let (dx, _) = d.step();
    // front and back walls run along u (bays centred on the axis), the side walls along v
    let (s, c0, lo, hi) = if dx == 0 {
        (u, 30, 2, 57)
    } else {
        (v, 23, 6, 41)
    };
    let t = (s - c0).rem_euclid(5);
    let win = (s >= lo && s <= hi) && matches!(t, 4 | 0 | 1);
    for h in 0..=19 {
        // windows sit flush with the wall: a recess would zig-zag once the model is turned off the grid
        if win && opening(h, t == 0) {
            put(g, u, h, v, b(TINTED_GLASS));
        } else {
            put(g, u, h, v, b(wall_row(h)));
        }
    }
}

/// Wall corners: quartz quoins above the base.
fn corner(g: &mut Grid, u: i32, v: i32) {
    for h in 0..=19 {
        let blk = if (6..=17).contains(&h) {
            SMOOTH_QUARTZ
        } else {
            wall_row(h)
        };
        put(g, u, h, v, b(blk));
    }
}

/// The main block: foundation, solid mass, facade relief.
fn body(g: &mut Grid) {
    for v in V_FRONT..=V_BACK {
        for u in 0..=U_MAX {
            for h in -1..=19 {
                put(g, u, h, v, b(if h < 0 { STONE } else { SANDSTONE }));
            }
            let out = outward(u, v);
            match out.len() {
                0 => {}
                1 => skin(g, u, v, out[0]),
                _ => corner(g, u, v),
            }
        }
    }
}

/// Attic of a corner pavilion: gables with a gold coat of arms on its two outer faces.
fn attic(g: &mut Grid, u: i32, v: i32) {
    for h in 20..=ROOF_Y - 1 {
        put(g, u, h, v, b(SMOOTH_SANDSTONE));
    }
    let out = outward(u, v);
    if out.is_empty() {
        put(g, u, ROOF_Y, v, b(DEEPSLATE_TILES));
        return;
    }
    put(g, u, ROOF_Y, v, b(SMOOTH_QUARTZ));
    for h in 20..=22 {
        unput(g, u, h, v);
    }
    if out.len() == 1 {
        let d = out[0];
        let (s, p0) = if d.step().0 == 0 {
            (u, if u <= 11 { 0 } else { 48 })
        } else {
            (v, if v <= 16 { 5 } else { 31 })
        };
        let i = s - p0;
        for h in 20..=22 {
            let k = h - 20;
            let (a, z) = (1 + k, 10 - k);
            if i < a || i > z {
                continue;
            }
            let blk = if h >= 21 && (5..=6).contains(&i) {
                GOLD_BLOCK
            } else if i == a || i == z {
                SMOOTH_QUARTZ
            } else {
                SMOOTH_SANDSTONE
            };
            put(g, u, h, v, b(blk));
        }
    }
}

/// Mansard roof: 45 degree stairs ring by ring, flat top at `ROOF_Y`, small dormers on the long sides.
fn roof(g: &mut Grid) {
    for v in V_FRONT..=V_BACK {
        for u in 0..=U_MAX {
            if pavilion(u, v) {
                attic(g, u, v);
                continue;
            }
            let edges = [
                (u, Dir::W),
                (U_MAX - u, Dir::E),
                (v - V_FRONT, Dir::N),
                (V_BACK - v, Dir::S),
            ];
            let d = edges.iter().map(|e| e.0).min().unwrap();
            let top = 20 + d.min(3);
            for h in 20..top.min(ROOF_Y) {
                put(g, u, h, v, b(DEEPSLATE_TILES));
            }
            if d >= 4 {
                put(g, u, ROOF_Y, v, b(DEEPSLATE_TILES));
                continue;
            }
            let out = edges.iter().find(|e| e.0 == d).unwrap().1;
            let on_long_side = (v - V_FRONT).min(V_BACK - v) == d;
            let dormer =
                d == 1 && on_long_side && (u - 30).rem_euclid(5) == 0 && (2..=57).contains(&u);
            if dormer {
                put(g, u, top, v, b(TINTED_GLASS));
                put(g, u, top + 1, v, Part::Slab(SMOOTH_QUARTZ_SLAB, false));
            } else {
                put(g, u, top, v, stair(DEEPSLATE_TILE_STAIRS, out.back()));
            }
        }
    }
}

/// The central portal: podium with the entrance, two pairs of composite columns, entablature and
/// semicircular pediment with a gilt coat of arms, and the great arched window behind.
fn portal(g: &mut Grid) {
    let (u0, u1) = PORCH_U;
    for v in PORCH_V.0..=PORCH_V.1 {
        for u in u0..=u1 {
            for h in -1..=5 {
                put(g, u, h, v, b(if h < 0 { STONE } else { SANDSTONE }));
            }
            let out = outward(u, v);
            if !out.is_empty() {
                for h in 0..=5 {
                    put(g, u, h, v, b(wall_row(h)));
                }
            }
            // entablature: architrave, frieze, cornice (flat roof at 19)
            put(g, u, 17, v, b(SMOOTH_QUARTZ));
            put(g, u, 18, v, b(CUT_SANDSTONE));
            put(g, u, 19, v, b(SMOOTH_QUARTZ));
        }
    }
    // entrance: arched doorway cut through the podium, glazed doors in the facade behind
    for v in 1..=5 {
        for u in 28..=32 {
            for h in 1..=4 {
                let arch = h == 4 && !(29..=31).contains(&u);
                if arch {
                    continue;
                }
                if v == 5 {
                    put(g, u, h, v, b(TINTED_GLASS));
                } else {
                    unput(g, u, h, v);
                }
            }
            if v < 5 {
                put(g, u, 0, v, b(POLISHED_ANDESITE));
            }
        }
    }
    // wall behind the terrace, great arched window
    for u in u0..=u1 {
        for h in 6..=18 {
            put(
                g,
                u,
                h,
                V_FRONT,
                b(if h == 6 || h == 18 {
                    SMOOTH_QUARTZ
                } else {
                    SMOOTH_SANDSTONE
                }),
            );
        }
    }
    for u in 27..=33 {
        put(g, u, 7, V_FRONT, b(SMOOTH_QUARTZ));
        for h in 8..=13 {
            put(g, u, h, V_FRONT, b(TINTED_GLASS));
        }
    }
    for (h, a, z) in [(14, 28, 32), (15, 29, 31), (16, 30, 30)] {
        for u in a..=z {
            put(g, u, h, V_FRONT, b(TINTED_GLASS));
        }
    }
    // end piers, column pairs with capitals, balustrade
    for v in 1..=4 {
        for u in [u0, u1] {
            for h in 6..=16 {
                put(g, u, h, v, b(SMOOTH_QUARTZ));
            }
        }
    }
    for u in [24, 26, 34, 36] {
        put(g, u, 6, 1, b(CHISELED_QUARTZ_BLOCK));
        for h in 7..=15 {
            put(g, u, h, 1, b(QUARTZ_PILLAR));
        }
        put(g, u, 16, 1, b(CHISELED_QUARTZ_BLOCK));
    }
    for u in [23, 25, 27, 28, 29, 30, 31, 32, 33, 35, 37] {
        put(g, u, 6, 1, Part::Joined(SANDSTONE_WALL));
    }
    // semicircular pediment: moulding ring on two layers, recessed tympanum, gold shield
    for v in 1..=2 {
        for u in u0..=u1 {
            for h in 20..=29 {
                let r = ((f64::from(u) + 0.5 - AXIS_U).powi(2)
                    + (f64::from(h) + 0.5 - 20.0).powi(2))
                .sqrt();
                if r > 8.6 {
                    continue;
                }
                if r >= 6.6 {
                    put(g, u, h, v, b(SMOOTH_QUARTZ));
                } else if v == 2 {
                    put(g, u, h, v, b(CUT_SANDSTONE));
                }
            }
        }
    }
    for u in 29..=31 {
        for h in 22..=24 {
            put(g, u, h, 1, b(GOLD_BLOCK));
        }
    }
}

/// Back of the semicircular pediment: a half-dome of slate under the roof line, so the arch has a
/// roof behind it instead of a bare slab.
fn pediment_back(g: &mut Grid) {
    let (rx, rv) = (8.6_f64, 6.0_f64);
    for v in 3..=10 {
        for u in PORCH_U.0..=PORCH_U.1 {
            for h in 20..=29 {
                let (du, dh, dv) = (
                    f64::from(u) + 0.5 - AXIS_U,
                    f64::from(h) + 0.5 - 20.0,
                    f64::from(v) + 0.5 - 3.0,
                );
                if (du / rx).powi(2) + (dh / rx).powi(2) + (dv / rv).powi(2) <= 1.0 {
                    put(g, u, h, v, b(DEEPSLATE_TILES));
                }
            }
        }
    }
}

fn polar(c: (f64, f64), u: i32, v: i32) -> (f64, f64) {
    let (x, z) = (f64::from(u) + 0.5 - c.0, f64::from(v) + 0.5 - c.1);
    (x.hypot(z), z.atan2(x))
}

/// Whether the cell lies on one of `n` radial ribs, `wd` cells wide (arc length at the cell's radius).
fn rib(r: f64, theta: f64, n: f64, wd: f64) -> bool {
    let f = (theta / TAU * n).rem_euclid(1.0);
    f.min(1.0 - f) / n * TAU * r < wd
}

/// Fills the cells of layer `h` whose radius lies in [ri, ro] with `pick(r, theta)`, around the
/// world-grid centre `c` (cell corner coordinates).
fn ring(g: &mut Grid, c: (f64, f64), h: i32, ri: f64, ro: f64, pick: impl Fn(f64, f64) -> Block) {
    let (cu, cv) = (c.0 as i32, c.1 as i32);
    let span = ro.ceil() as i32 + 1;
    for v in cv - span..=cv + span {
        for u in cu - span..=cu + span {
            let (r, th) = polar(c, u, v);
            if r >= ri && r <= ro {
                put(g, u, h, v, b(pick(r, th)));
            }
        }
    }
}

/// Square-frame point `c` on the world grid after the turn (`anchor` is where `PIVOT` landed).
fn turned_point(c: (f64, f64), anchor: (f64, f64)) -> (f64, f64) {
    let (s, co) = TURN_DEG.to_radians().sin_cos();
    let (a, d) = (c.0 - PIVOT.0, c.1 - PIVOT.1);
    (anchor.0 + co * a - s * d, anchor.1 + s * a + co * d)
}

/// The glass-and-metal dome over the central hall, drawn straight into the world grid so its
/// circles stay clean: tall drum with a glazed band between piers, cornice ring, ribbed glass dome,
/// glazed lantern with a dark cap and a gilt finial.
fn great_dome(g: &mut Grid, c: (f64, f64)) {
    // drum: plinth (24), glazed band between 16 piers (25..=29), cornice (30)
    ring(g, c, 24, 8.9, 10.5, |_, _| SMOOTH_SANDSTONE);
    for h in 25..=29 {
        ring(g, c, h, 8.9, 10.5, |r, th| {
            if rib(r, th, 16.0, 0.9) {
                SMOOTH_QUARTZ
            } else {
                TINTED_GLASS
            }
        });
    }
    ring(g, c, 30, 8.9, 11.3, |_, _| SMOOTH_QUARTZ);
    // glass shell on the ellipsoid, 12 metal ribs
    let (r_base, rise) = (10.0_f64, 7.0_f64);
    let radius = |k: i32| r_base * (1.0 - (f64::from(k) / rise).powi(2)).max(0.0).sqrt();
    let mut k = 0;
    let top = loop {
        let h = 31 + k;
        let ro = radius(k);
        if ro < 4.6 {
            ring(g, c, h, 0.0, 3.2, |_, _| SMOOTH_QUARTZ);
            break h;
        }
        let ri = (radius(k + 1) - 0.4).max(0.0);
        ring(g, c, h, ri, ro, |r, th| {
            if rib(r, th, 12.0, 0.7) {
                SMOOTH_QUARTZ
            } else {
                GLASS
            }
        });
        k += 1;
    };
    // lantern: two glazed layers on eight posts, dark cap, gilt finial
    for h in top + 1..=top + 2 {
        ring(g, c, h, 1.2, 2.7, |r, th| {
            if rib(r, th, 8.0, 0.8) {
                SMOOTH_QUARTZ
            } else {
                GLASS
            }
        });
    }
    ring(g, c, top + 3, 0.0, 3.1, |_, _| POLISHED_DEEPSLATE);
    ring(g, c, top + 4, 0.0, 1.6, |_, _| POLISHED_DEEPSLATE);
    let (cu, cv) = (c.0 as i32, c.1 as i32);
    put(g, cu, top + 5, cv, b(GOLD_BLOCK));
    put(g, cu, top + 6, cv, b(LIGHTNING_ROD));
}

/// A dark metal cupola on a corner pavilion: one cladding, eight ribs, glazed lantern, gold ball and rod.
fn cupola(g: &mut Grid, c: (f64, f64)) {
    let (r_base, rise) = (5.2_f64, 6.6_f64);
    let mut k = 0;
    loop {
        let ro = r_base * (1.0 - (f64::from(k) / rise).powi(2)).max(0.0).sqrt();
        if ro < 2.0 {
            break;
        }
        ring(g, c, 24 + k, 0.0, ro, |r, th| {
            if rib(r, th, 8.0, 0.45) {
                BLACKSTONE
            } else {
                POLISHED_DEEPSLATE
            }
        });
        k += 1;
    }
    ring(g, c, 24 + k, 0.0, 1.7, |r, th| {
        if rib(r, th, 4.0, 0.7) {
            BLACKSTONE
        } else {
            GLASS
        }
    });
    ring(g, c, 25 + k, 0.0, 1.7, |r, th| {
        if rib(r, th, 4.0, 0.7) {
            BLACKSTONE
        } else {
            GLASS
        }
    });
    ring(g, c, 26 + k, 0.0, 2.1, |_, _| POLISHED_DEEPSLATE);
    let (cu, cv) = (c.0 as i32, c.1 as i32);
    put(g, cu, 27 + k, cv, b(GOLD_BLOCK));
    put(g, cu, 28 + k, cv, b(LIGHTNING_ROD));
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    body(&mut g);
    roof(&mut g);
    portal(&mut g);
    pediment_back(&mut g);
    let (mut world, anchor) = turn(&g, TURN_DEG, PIVOT);
    // the round parts go straight into the world grid so the turn does not jag them
    great_dome(&mut world, turned_point(DOME_C, anchor));
    for c in CUPOLAS {
        cupola(&mut world, turned_point(c, anchor));
    }
    debug_assert!(
        (anchor.0 - ANCHOR_X).abs() < 0.01 && (anchor.1 - ANCHOR_Z).abs() < 0.01,
        "anchor moved"
    );
    tie_small(&mut world, GROUND_Y, 8);
    finish(&world)
}
