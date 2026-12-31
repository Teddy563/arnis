//! Sydney Harbour Bridge (Sydney, Q54495) at one block per metre, x east, y up, z south.
//!
//! The steel through-arch: a 503 m span of two parallel trusses (top and bottom chord, verticals and
//! X bracing, 134 m at the crown, 57 m deep at the bearings and 18 m deep at the crown), braced
//! across the top, with 28 pairs of hangers carrying the 49 m high, 49 m wide deck (cycleway, two
//! rail tracks, eight road lanes, footway). Four granite-faced pylons, 89 m tall, stand at the
//! mapped OSM pylon footprints (271 to 296 m from the arch centre, 25 m x 11 m) on granite abutment
//! towers that carry the arch bearings. The 1149 m total length is the 503 m arch plus approach
//! viaducts of 323 m each side: the deck stays at 49 m through the pylons and then falls on granite
//! piers to the level of the generated OSM approach deck. The OSM bridge axis runs 27.4 degrees
//! east of north. The deck, hangers and arch are rasterised analytically in a frame (`s` along the
//! bridge, `u` across it); the pylons, abutment towers and piers are built square and turned with
//! `kit::turn`. The OSM road and rail ways are not tagged with the wikidata id and stay in the
//! generator beyond the model; inside it the model deck replaces them.

use super::kit::*;

/// Arch centre on the deck axis (OSM: 4 m south of the middle of the bridge outline, 11 m across).
pub const LAT: f64 = -33.852_286;
pub const LON: f64 = 151.210_674;
/// OSM elements the model replaces besides those tagged `wikidata=Q54495` (the bridge outline).
/// The four pylon parts, the two pylon-pair buildings and the pylon-pair part the generator would
/// otherwise raise as 89 m boxes.
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 142_518_160),
    ("way", 142_518_161),
    ("way", 142_518_162),
    ("way", 142_518_163),
    ("way", 156_584_774),
    ("way", 382_401_361),
    ("way", 1_169_740_768),
];
/// Model XZ that lands on (`LAT`, `LON`): the arch centre, `s = 0`, `u = 0`.
pub const ANCHOR_X: f64 = CX as f64 + 0.5;
pub const ANCHOR_Z: f64 = CZ as f64 + 0.5;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = G;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides (none stand on the bridge).
pub const SUPPRESS_HALF_X: f64 = 10.0;
pub const SUPPRESS_HALF_Z: f64 = 10.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 600;
pub const HEIGHT: i32 = 134;

/// Layers dug below the water line, and the model cell of the arch centre.
const G: i32 = 4;
const CX: i32 = 300;
const CZ: i32 = 545;
const SIZE_X: i32 = 2 * CX + 1;
const SIZE_Z: i32 = 2 * CZ + 1;

/// Bearing of the bridge axis, degrees east of north (from the OSM road and rail ways).
const BEARING_DEG: f64 = 27.4;
/// Half the arch span between the bearing pins, m, and the 28 panels of the trusses.
const HALF_SPAN: f64 = 251.5;
const PANELS: i32 = 14;
const PANEL: f64 = HALF_SPAN / PANELS as f64;
/// Truss centre lines across the deck (30 m apart) and chord size (radius of the round brush).
const TRUSS_U: f64 = 15.0;
const CHORD_R: f64 = 1.6;
/// Centre lines of the chords (m above the water) at the bearings and at the crown.
const BOTTOM_END: f64 = 13.5;
const BOTTOM_CROWN: f64 = 116.5;
const TOP_END: f64 = 67.5;
const TOP_CROWN: f64 = 131.5;
/// Deck: top of the surface 49 m above the water, 48.8 m wide, cross girders below.
const DECK_TOP: f64 = 49.0;
const DECK_HALF: f64 = 24.5;
/// Approach viaducts: the deck stays at 49 m to the outer pylon face, then falls linearly to the
/// level of the deck the generator raises from the OSM approach ways (measured in the generated
/// world: the surface block of that deck sits 17 m above the water at the south-west end and 19 m
/// at the north-east end) and stays flat for the last `LEVEL_RUN` m, so the model deck meets the
/// OSM deck at the same height. 503 m arch + 2 x 323 m = 1149 m in all.
const RAMP_START: f64 = 296.0;
/// South-west approach: straight, 323 m beyond the arch.
const S_END_SW: f64 = 574.5;
/// North-east approach: the model ends where the OSM deck begins, 540 m along the axis, 80 m west of it.
const S_END_NE: f64 = 540.0;
const DECK_END_SW: f64 = 17.0;
const DECK_END_NE: f64 = 19.0;
const LEVEL_RUN: f64 = 8.0;
/// Pier centres along the bridge (signed `s`), chosen clear of the streets under the approaches, and
/// their distance from the middle of the deck.
const PIERS: [f64; 13] = [
    -330.0, -370.0, -410.0, -450.0, -490.0, -521.0, -552.0, 334.0, 376.0, 416.0, 456.0, 496.0,
    536.0,
];
const PIER_U: f64 = 17.0;
/// Centre lines of the OSM bridge ways that make up the deck, as (s, u) in the bridge frame
/// (s along the bridge, u across it, metres from the arch centre; positive u is to the east-south-east):
/// cycleway (Harbour Bridge Cycleway, ways 169914141, 142518156), Cahill Walk (1579152742, 142518146,
/// 142518149, 173190540), the two rail tracks (142518151, 142518159) and the Bradfield Highway
/// carriageways of four and two lanes (171978153, 1530530701; 388949144). The Cahill Expressway lanes
/// lie between the road and the walk. North of the arch every way bends west toward the Warringah
/// Freeway; the cycleway's jog at s = -346 in the OSM is smoothed out.
const CYCLE: [(f64, f64); 12] = [
    (-600.0, -21.7),
    (-295.9, -21.4),
    (304.3, -21.9),
    (357.4, -24.8),
    (415.2, -38.3),
    (439.3, -46.1),
    (466.7, -57.1),
    (512.9, -82.9),
    (536.9, -99.3),
    (570.7, -127.6),
    (590.0, -147.2),
    (600.0, -159.2),
];
const WALK: [(f64, f64); 12] = [
    (-600.0, 18.9),
    (-352.1, 18.6),
    (-296.4, 21.6),
    (270.4, 22.6),
    (310.2, 21.3),
    (326.7, 19.8),
    (361.1, 15.8),
    (435.0, -4.3),
    (491.5, -27.1),
    (536.2, -52.5),
    (579.2, -81.7),
    (600.0, -97.4),
];
const RAIL_W: [(f64, f64); 18] = [
    (-600.0, -17.9),
    (-400.3, -16.8),
    (-355.0, -16.1),
    (-332.4, -16.6),
    (-295.9, -18.7),
    (300.3, -20.2),
    (341.0, -20.8),
    (364.3, -23.0),
    (383.1, -26.0),
    (406.0, -31.5),
    (426.2, -37.3),
    (449.2, -46.1),
    (483.9, -61.3),
    (518.0, -80.6),
    (547.0, -100.7),
    (567.2, -117.2),
    (581.4, -130.7),
    (593.4, -143.0),
];
const RAIL_E: [(f64, f64); 19] = [
    (-600.0, -13.3),
    (-455.1, -13.2),
    (-296.0, -11.7),
    (259.0, -12.6),
    (299.8, -12.7),
    (318.5, -13.3),
    (340.6, -15.2),
    (361.4, -18.1),
    (383.6, -22.1),
    (405.1, -27.4),
    (426.5, -33.6),
    (451.2, -42.4),
    (487.5, -58.9),
    (505.2, -68.3),
    (520.7, -77.7),
    (537.8, -89.1),
    (553.5, -100.8),
    (568.0, -112.9),
    (600.0, -143.6),
];
const ROAD_W: [(f64, f64); 17] = [
    (-600.0, -4.7),
    (-294.7, -4.1),
    (-252.4, -4.6),
    (-112.8, -3.9),
    (293.0, -4.5),
    (320.8, -5.2),
    (356.4, -9.1),
    (384.6, -14.2),
    (413.3, -21.0),
    (435.6, -27.6),
    (458.8, -36.8),
    (481.2, -46.3),
    (518.8, -66.9),
    (534.6, -76.9),
    (549.8, -87.4),
    (565.4, -98.9),
    (583.9, -114.1),
];
const ROAD_E: [(f64, f64); 16] = [
    (-600.0, 3.9),
    (-392.7, 4.8),
    (-317.8, 4.0),
    (-193.7, 4.8),
    (259.4, 4.9),
    (317.4, 4.3),
    (337.8, 2.8),
    (384.0, -4.5),
    (409.4, -10.9),
    (431.0, -17.2),
    (462.9, -28.6),
    (482.4, -37.3),
    (507.4, -50.4),
    (523.2, -59.4),
    (536.5, -67.7),
    (552.8, -79.0),
];
/// Deck edge (outer parapet) beyond the cycleway and walk centre lines: 2.5 m on the arch, and where the
/// deck meets the OSM approach deck the 4.9 m and 5.1 m that the generated deck measures (a 6 m cycleway
/// and a 4 m wide walk side).
const EDGE_ARCH: f64 = 2.5;
const EDGE_END_LO: f64 = 4.9;
const EDGE_END_HI: f64 = 5.1;
/// Lane width of the OSM carriageways (the generator draws 3.3 m).
const LANE: f64 = 3.3;
/// Pylons (OSM building parts): centre along the bridge and across it, half sizes, height above the water.
const PYLON_S: f64 = 283.5;
const PYLON_U: f64 = 20.5;
const PYLON_HS: f64 = 12.5;
const PYLON_HU: f64 = 5.5;
const PYLON_H: i32 = 89;
/// Granite abutment towers between the arch bearings and the pylons: centre and half sizes, height.
const ABUT_S: f64 = 260.75;
const ABUT_U: f64 = 19.25;
const ABUT_HS: f64 = 9.75;
const ABUT_HU: f64 = 6.75;
const ABUT_H: i32 = 26;
/// `kit::turn` angle that carries the square frame (+x along the bridge, +z across) onto the bridge.
const TURN_DEG: f64 = BEARING_DEG - 90.0;

fn theta() -> f64 {
    BEARING_DEG.to_radians()
}

/// Model cell (float) of a point of the bridge frame.
fn to_cell(s: f64, u: f64) -> (f64, f64) {
    let (sn, cs) = theta().sin_cos();
    (
        f64::from(CX) + s * sn + u * cs,
        f64::from(CZ) - s * cs + u * sn,
    )
}

/// Bridge frame (along, across) of a model cell.
fn to_frame(x: i32, z: i32) -> (f64, f64) {
    let (sn, cs) = theta().sin_cos();
    let (dx, dz) = (f64::from(x - CX), f64::from(z - CZ));
    (dx * sn - dz * cs, dx * cs + dz * sn)
}

/// Layer of a height in metres above the water.
fn layer(h: f64) -> i32 {
    G + h.round() as i32
}

/// Parabolic arch curve: `end` at the bearings, `crown` in the middle.
fn arch(s: f64, end: f64, crown: f64) -> f64 {
    let r = s / HALF_SPAN;
    end + (crown - end) * (1.0 - r * r)
}

fn bottom_chord(s: f64) -> f64 {
    arch(s, BOTTOM_END, BOTTOM_CROWN)
}

fn top_chord(s: f64) -> f64 {
    arch(s, TOP_END, TOP_CROWN)
}

/// Fills every cell within `r` of a point of the frame (`h` metres above the water).
fn stamp(g: &mut Grid, s: f64, u: f64, h: f64, r: f64, part: Part) {
    let (fx, fz) = to_cell(s, u);
    let fy = f64::from(G) + h;
    let n = r.ceil() as i32;
    for dx in -n..=n {
        for dy in -n..=n {
            for dz in -n..=n {
                let (x, y, z) = (
                    fx.round() as i32 + dx,
                    fy.round() as i32 + dy,
                    fz.round() as i32 + dz,
                );
                let d = (f64::from(x) - fx).powi(2)
                    + (f64::from(y) - fy).powi(2)
                    + (f64::from(z) - fz).powi(2);
                if d <= r * r && y >= 0 {
                    g.set(x, y, z, part);
                }
            }
        }
    }
}

/// A round member between two points of the frame, `(s, u, height)` each.
fn member(g: &mut Grid, a: (f64, f64, f64), b: (f64, f64, f64), r: f64, part: Part) {
    let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2) + (b.2 - a.2).powi(2)).sqrt();
    let steps = (len / 0.3).ceil().max(1.0) as i32;
    for i in 0..=steps {
        let t = f64::from(i) / f64::from(steps);
        stamp(
            g,
            a.0 + (b.0 - a.0) * t,
            a.1 + (b.1 - a.1) * t,
            a.2 + (b.2 - a.2) * t,
            r,
            part,
        );
    }
}

/// Both truss centre lines.
fn trusses() -> [f64; 2] {
    [-TRUSS_U, TRUSS_U]
}

/// Top and bottom chord of both trusses: the heavy members, with the bearing shoes at the ends.
fn chords(g: &mut Grid) {
    for u in trusses() {
        let steps = (2.0 * HALF_SPAN / 0.3) as i32;
        for i in 0..=steps {
            let s = -HALF_SPAN + 0.3 * f64::from(i);
            stamp(g, s, u, bottom_chord(s), CHORD_R, b(POLISHED_ANDESITE));
            stamp(g, s, u, top_chord(s), CHORD_R, b(POLISHED_ANDESITE));
        }
        for end in [-HALF_SPAN, HALF_SPAN] {
            // Bearing shoe: the pin the lower chord pushes into.
            stamp(g, end, u, BOTTOM_END, 2.4, b(IRON_BLOCK));
        }
    }
}

/// Verticals and X bracing between the chords in every panel.
fn lattice(g: &mut Grid) {
    for u in trusses() {
        for i in -PANELS..=PANELS {
            let s = f64::from(i) * PANEL;
            member(
                g,
                (s, u, bottom_chord(s)),
                (s, u, top_chord(s)),
                0.85,
                b(ANDESITE),
            );
        }
        for i in -PANELS..PANELS {
            let (s0, s1) = (f64::from(i) * PANEL, f64::from(i + 1) * PANEL);
            member(
                g,
                (s0, u, bottom_chord(s0)),
                (s1, u, top_chord(s1)),
                0.8,
                b(ANDESITE),
            );
            member(
                g,
                (s0, u, top_chord(s0)),
                (s1, u, bottom_chord(s1)),
                0.8,
                b(ANDESITE),
            );
        }
    }
}

/// Struts across the top of the arch at every panel point, with X bracing in plan between them.
fn top_bracing(g: &mut Grid) {
    for i in -PANELS + 1..PANELS {
        let s = f64::from(i) * PANEL;
        member(
            g,
            (s, -TRUSS_U, top_chord(s)),
            (s, TRUSS_U, top_chord(s)),
            0.9,
            b(ANDESITE),
        );
    }
    for i in -PANELS + 1..PANELS - 1 {
        let (s0, s1) = (f64::from(i) * PANEL, f64::from(i + 1) * PANEL);
        member(
            g,
            (s0, -TRUSS_U, top_chord(s0)),
            (s1, TRUSS_U, top_chord(s1)),
            0.7,
            b(ANDESITE),
        );
        member(
            g,
            (s0, TRUSS_U, top_chord(s0)),
            (s1, -TRUSS_U, top_chord(s1)),
            0.7,
            b(ANDESITE),
        );
    }
}

/// Where the deck ends on the side of `s`.
fn s_end(s: f64) -> f64 {
    if s > 0.0 {
        S_END_NE
    } else {
        S_END_SW
    }
}

/// Level of the OSM deck the model deck meets at its end on the side of `s` (m above the water).
fn deck_end(s: f64) -> f64 {
    if s > 0.0 {
        DECK_END_NE
    } else {
        DECK_END_SW
    }
}

/// Value of a polyline of (s, u) points at `s` (held beyond its ends).
fn along(t: &[(f64, f64)], s: f64) -> f64 {
    if s <= t[0].0 {
        return t[0].1;
    }
    t.windows(2)
        .find(|w| s <= w[1].0)
        .map_or(t[t.len() - 1].1, |w| {
            w[0].1 + (w[1].1 - w[0].1) * (s - w[0].0) / (w[1].0 - w[0].0)
        })
}

/// Factor that turns a width across a way into a width along `u` where the way is slanted in the frame.
fn slant(t: &[(f64, f64)], s: f64) -> f64 {
    let k = t
        .windows(2)
        .find(|w| s <= w[1].0)
        .map_or(0.0, |w| (w[1].1 - w[0].1) / (w[1].0 - w[0].0));
    k.hypot(1.0)
}

/// How far along the approach `s` is, 0 at the pylons and 1 at the end of the deck.
fn approach(s: f64) -> f64 {
    ((s.abs() - RAMP_START) / (s_end(s) - RAMP_START)).clamp(0.0, 1.0)
}

/// Edges of the deck (outer parapet cells included) at `s`, as `u`: the cycleway and the walk side
/// each plus their edge strip, which widens from the arch to the OSM deck at the end of the approach.
fn edges(s: f64) -> (f64, f64) {
    let g = approach(s);
    let lo = along(&CYCLE, s) - (EDGE_ARCH + (EDGE_END_LO - EDGE_ARCH) * g) * slant(&CYCLE, s);
    let hi = along(&WALK, s) + (EDGE_ARCH + (EDGE_END_HI - EDGE_ARCH) * g) * slant(&WALK, s);
    (lo, hi)
}

/// Middle of the deck at `s`.
fn centre_u(s: f64) -> f64 {
    let (lo, hi) = edges(s);
    0.5 * (lo + hi)
}

/// Deck top above the water at `s`: level through the arch and pylons, then falling to the level of the
/// OSM deck at the end of the approach and flat for the last `LEVEL_RUN` m.
fn deck_h(s: f64) -> f64 {
    let a = s.abs();
    if a <= RAMP_START {
        DECK_TOP
    } else {
        let run = s_end(s) - LEVEL_RUN - RAMP_START;
        DECK_TOP - (DECK_TOP - deck_end(s)) * ((a - RAMP_START) / run).min(1.0)
    }
}

/// Layer of the deck surface blocks at `s`.
fn deck_layer(s: f64) -> i32 {
    layer(deck_h(s)) - 1
}

/// The deck: surface bands across the 49 to 57 m, steel underside, cross girders, stringers and
/// railings; on the approach viaducts a three block slab that follows the ramp. Its edges, lanes,
/// tracks and cycleway follow the OSM ways.
fn deck(g: &mut Grid) {
    for x in 0..SIZE_X {
        for z in 0..SIZE_Z {
            let (s, u) = to_frame(x, z);
            let (lo, hi) = edges(s);
            if s.abs() > s_end(s) + 0.5 || u < lo || u > hi {
                continue;
            }
            let top = deck_layer(s);
            g.set(x, top - 1, z, b(ANDESITE));
            if s.abs() > HALF_SPAN + 1.1 {
                g.set(x, top - 2, z, b(ANDESITE));
            }
            g.set(x, top, z, deck_surface(s, u, x, z));
        }
    }
    for i in -PANELS..=PANELS {
        let s = f64::from(i) * PANEL;
        // Cross girder under the deck at every hanger.
        member(
            g,
            (s, -DECK_HALF + 0.5, DECK_TOP - 3.5),
            (s, DECK_HALF - 0.5, DECK_TOP - 3.5),
            1.1,
            b(ANDESITE),
        );
        member(
            g,
            (s, -DECK_HALF + 0.5, DECK_TOP - 2.5),
            (s, DECK_HALF - 0.5, DECK_TOP - 2.5),
            0.9,
            b(ANDESITE),
        );
    }
    // Longitudinal stringers under the deck.
    for u in [-23.5, 0.0, 23.5] {
        member(
            g,
            (-HALF_SPAN, u, DECK_TOP - 3.0),
            (HALF_SPAN, u, DECK_TOP - 3.0),
            1.0,
            b(ANDESITE),
        );
    }
    rails(g);
    railings(g);
}

/// Surface of the asphalt as the generator lays it: a hashed mix of two blocks.
fn asphalt(x: i32, z: i32) -> Part {
    let h = (x.wrapping_mul(73_856_093) ^ z.wrapping_mul(19_349_663)).rem_euclid(97);
    b(if h < 48 {
        GRAY_CONCRETE_POWDER
    } else {
        CYAN_TERRACOTTA
    })
}

/// Block of the deck surface at a point of the frame: cycleway (red), rail tracks, the lanes of the two
/// Bradfield Highway carriageways with their dashed lines, the Cahill Walk strip on the arch, and
/// asphalt in between, all placed from the OSM way lines.
fn deck_surface(s: f64, u: f64, x: i32, z: i32) -> Part {
    let g = approach(s);
    // Dashed white line every 6 m.
    let dash = s.rem_euclid(6.0) < 3.0;
    let on = |t: &[(f64, f64)], half: f64| (u - along(t, s)).abs() <= half * slant(t, s);
    // The cycleway is 3 m wide on the arch and the generator's 6 m on the approach.
    if on(&CYCLE, 1.5 + 1.5 * g) {
        return b(if (x + z).rem_euclid(2) == 0 {
            RED_TERRACOTTA
        } else {
            RED_CONCRETE
        });
    }
    for t in [&RAIL_W[..], &RAIL_E[..]] {
        if on(t, 1.5) {
            return if s.abs() <= RAMP_START {
                b(GRAVEL)
            } else {
                asphalt(x, z)
            };
        }
    }
    for (t, lanes) in [(&ROAD_W[..], 4), (&ROAD_E[..], 2)] {
        let c = along(t, s);
        let half = 0.5 * f64::from(lanes) * LANE * slant(t, s);
        if (u - c).abs() <= half {
            let d = (u - (c - half)) / slant(t, s);
            let line = (1..lanes).any(|k| (d - f64::from(k) * LANE).abs() < 0.3);
            return if line && dash {
                b(WHITE_CONCRETE)
            } else {
                asphalt(x, z)
            };
        }
    }
    if s.abs() <= RAMP_START && on(&WALK, 1.5) {
        return b(SMOOTH_STONE); // Cahill Walk
    }
    asphalt(x, z)
}

/// The two rail tracks: a rail block along each OSM track line, on the ballast or asphalt.
fn rails(g: &mut Grid) {
    for t in [&RAIL_W[..], &RAIL_E[..]] {
        let steps = ((S_END_SW + S_END_NE) / 0.3) as i32;
        for i in 0..=steps {
            let s = -S_END_SW + 0.3 * f64::from(i);
            let (fx, fz) = to_cell(s, along(t, s));
            g.set(
                fx.round() as i32,
                deck_layer(s) + 1,
                fz.round() as i32,
                b(RAIL_NORTH_SOUTH),
            );
        }
    }
}

/// Parapets along both deck edges (iron bars on the arch, the generator's brick wall on the approach)
/// and, on the arch, fences on the inner side of the cycleway and the walk.
fn railings(g: &mut Grid) {
    let steps = ((S_END_SW + S_END_NE) / 0.3) as i32;
    for line in 0..4 {
        for i in 0..=steps {
            let s = -S_END_SW + 0.3 * f64::from(i);
            let arch = s.abs() <= RAMP_START;
            let (lo, hi) = edges(s);
            let u = match line {
                0 => lo + 0.3,
                1 => hi - 0.3,
                2 if arch => along(&CYCLE, s) + 1.7,
                3 if arch => along(&WALK, s) - 1.7,
                _ => continue,
            };
            let (fx, fz) = to_cell(s, u);
            let (x, z) = (fx.round() as i32, fz.round() as i32);
            let y = deck_layer(s) + 1;
            if arch {
                g.set(x, y, z, Part::Joined(IRON_BARS));
                if line < 2 {
                    g.set(x, y + 1, z, Part::Joined(IRON_BARS));
                }
            } else {
                g.set(x, y, z, Part::Joined(STONE_BRICK_WALL));
            }
        }
    }
}

/// Hangers from the bottom chord to the deck girders, where the deck is slung below the arch.
fn hangers(g: &mut Grid) {
    let girder = DECK_TOP - 2.0;
    for u in trusses() {
        for i in -PANELS..=PANELS {
            let s = f64::from(i) * PANEL;
            let lo = bottom_chord(s);
            if lo > girder + 4.0 {
                member(g, (s, u, girder), (s, u, lo), 1.15, b(ANDESITE));
            }
        }
    }
}

/// Pastes a turned part so that its pivot lands on the bridge frame point (`s`, `u`).
fn paste(g: &mut Grid, part: &(Grid, (f64, f64)), s: f64, u: f64) {
    let (fx, fz) = to_cell(s, u);
    let (ox, oz) = (
        (fx + 0.5 - part.1 .0).round() as i32,
        (fz + 0.5 - part.1 .1).round() as i32,
    );
    for (&(x, y, z), &cell) in &part.0.cells {
        g.set(x + ox, y, z + oz, cell);
    }
}

/// Four granite pylons on the mapped footprints, with an abutment tower inboard of each.
fn pylons(g: &mut Grid) {
    let pylon = pylon_part();
    let tower = abutment_part();
    for sign in [-1.0, 1.0] {
        for side in [-1.0, 1.0] {
            paste(g, &tower, sign * ABUT_S, side * ABUT_U);
            paste(g, &pylon, sign * PYLON_S, side * PYLON_U);
        }
    }
}

/// One pylon built square (+x along the bridge) about its centre, then turned onto the bridge.
fn pylon_part() -> (Grid, (f64, f64)) {
    let mut sq = Grid::default();
    for x in 0..32 {
        for z in 0..22 {
            let (ds, du) = (f64::from(x) + 0.5 - 16.0, f64::from(z) + 0.5 - 11.0);
            for h in -3..=PYLON_H {
                if let Some(part) = pylon_block(ds, du, h) {
                    sq.set(x, G + h, z, part);
                }
            }
        }
    }
    turn(&sq, TURN_DEG, (16.0, 11.0))
}

/// Pylon block at an offset (`ds` along, `du` across) from the pylon centre, `h` m above the water:
/// podium, tapering shaft with string courses, quoins and slit windows, cornice, crenellated top.
fn pylon_block(ds: f64, du: f64, h: i32) -> Option<Part> {
    let hf = f64::from(h);
    let (hs, hu) = if h <= 11 {
        (PYLON_HS + 1.5, PYLON_HU + 1.5)
    } else if h <= 80 {
        // Setbacks every 12 m rather than a smooth batter.
        let k = ((hf - 12.0) / 12.0).floor() * 12.0 / 68.0;
        (PYLON_HS - 1.6 * k, PYLON_HU - 1.0 * k)
    } else if h <= 82 {
        (PYLON_HS - 0.2, PYLON_HU + 0.2)
    } else {
        (PYLON_HS - 1.7, PYLON_HU - 0.8)
    };
    let (edge_s, edge_u) = (hs - ds.abs(), hu - du.abs());
    if edge_s < 0.0 || edge_u < 0.0 {
        return None;
    }
    if h < 0 {
        return Some(b(STONE_BRICKS));
    }
    if h >= 83 {
        if h == 83 {
            return Some(b(CUT_SANDSTONE));
        }
        if edge_s >= 1.4 && edge_u >= 1.4 {
            return None;
        }
        // Merlons: every other 2 m block of the ring in the top two layers.
        if h >= 87 && ((ds * 0.5).floor() as i32 + (du * 0.5).floor() as i32).rem_euclid(2) != 0 {
            return None;
        }
        return Some(b(STONE_BRICKS));
    }
    if (80..=82).contains(&h) {
        return Some(b(if h == 81 {
            SMOOTH_SANDSTONE
        } else {
            CUT_SANDSTONE
        }));
    }
    if h == 11 || h % 14 == 0 {
        return Some(b(STONE_BRICKS));
    }
    if h > 11 && edge_s < 1.6 && edge_u < 1.6 {
        return Some(b(SMOOTH_SANDSTONE));
    }
    // Slit windows between the string courses, on the faces across the bridge.
    if h > 16 && h < 76 && (4..=10).contains(&(h % 14)) && edge_u < 1.1 && edge_s > 3.0 {
        let across = ds.rem_euclid(5.0) - 2.5;
        if across.abs() < 0.7 {
            return Some(b(GRAY_STAINED_GLASS));
        }
    }
    Some(b(if h <= 11 { STONE_BRICKS } else { SMOOTH_STONE }))
}

/// An abutment tower: the granite mass the arch bearings sit in, between the arch end and the pylon.
fn abutment_part() -> (Grid, (f64, f64)) {
    let mut sq = Grid::default();
    for x in 0..20 {
        for z in 0..14 {
            let (ds, du) = (f64::from(x) + 0.5 - 10.0, f64::from(z) + 0.5 - 7.0);
            if ds.abs() > ABUT_HS || du.abs() > ABUT_HU {
                continue;
            }
            for h in -3..=ABUT_H {
                let part = if h == ABUT_H {
                    b(CUT_SANDSTONE)
                } else if h % 9 == 8 {
                    b(STONE_BRICKS)
                } else {
                    b(SMOOTH_STONE)
                };
                sq.set(x, G + h, z, part);
            }
        }
    }
    turn(&sq, TURN_DEG, (10.0, 7.0))
}

/// Piers of the approach viaducts: two granite columns under each side of the deck, down from the deck
/// and turned to the bearing of the deck there.
fn piers(g: &mut Grid) {
    for s in PIERS {
        // The deck is highest on the arch side of the 4 m pier.
        let top = deck_layer(s - 2.0 * s.signum()) - 2;
        // Bearing of the deck centre line (east of north) from the slope of its edges.
        let (a, c) = (edges(s - 5.0), edges(s + 5.0));
        let bearing = BEARING_DEG + (0.5 * (c.0 + c.1 - a.0 - a.1) / 10.0).atan().to_degrees();
        let pier = pier_part(top, bearing - 90.0);
        for side in [-1.0, 1.0] {
            paste(g, &pier, s, side * PIER_U + centre_u(s));
        }
    }
}

/// One pier column (4 m along, 6 m across) from the ground layer up to `top`, with string courses and a cap.
fn pier_part(top: i32, turn_deg: f64) -> (Grid, (f64, f64)) {
    let mut sq = Grid::default();
    for x in 0..8 {
        for z in 0..10 {
            let (ds, du) = (f64::from(x) + 0.5 - 4.0, f64::from(z) + 0.5 - 5.0);
            if ds.abs() > 2.0 || du.abs() > 3.0 {
                continue;
            }
            for y in G - 3..=top {
                let part = if y == top {
                    b(CUT_SANDSTONE)
                } else if (y - G) % 10 == 9 {
                    b(STONE_BRICKS)
                } else {
                    b(SMOOTH_STONE)
                };
                sq.set(x, y, z, part);
            }
        }
    }
    turn(&sq, turn_deg, (4.0, 5.0))
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    deck(&mut g);
    pylons(&mut g);
    piers(&mut g);
    chords(&mut g);
    lattice(&mut g);
    top_bracing(&mut g);
    hangers(&mut g);
    finish(&g)
}
