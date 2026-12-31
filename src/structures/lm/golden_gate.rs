//! The Golden Gate Bridge (San Francisco, Q44440) at one block per metre, x east, y up, z south.
//!
//! The suspension bridge from the Marin side (north) to the Presidio (south): two 227 m International
//! Orange towers (two legs with notched corners, vertical fluting and setbacks, four X-braced portal
//! struts above the deck and a braced portal below it) 1280 m apart, two 0.92 m main cables sagging
//! from the saddles to just above the roadway at midspan, a suspender every 15.24 m, and the 7.6 m
//! deep Warren stiffening truss under the 27.4 m wide deck (six lanes, two footways). The side spans
//! end at two concrete pylons, the Fort Point steel arch carries the deck on to the south viaduct,
//! which bends away east. The OSM deck (tagged with the bridge's wikidata id), its four sidewalk ways and the
//! bridge outline relation are replaced end to end (the generator would otherwise draw its own ramped
//! decks, piers and red cable lines for them). The deck follows the midline of the two OSM carriageways and
//! comes down from the main span to the height of the generated approach roads at both ends.
//!
//! The OSM ways tagged with the bridge's wikidata id run well past the pylons (400 m of Marin viaduct to
//! the north, 100 m of south approach), and the landmark hides every one of them, so the model carries the
//! deck over all of them: level on piers over the Marin viaduct until the generated Redwood Highway takes
//! over, and a one-way spur at road level along the south carriageway to the generated Presidio Parkway.
//!
//! The axis runs 5.3 degrees east of south (north tower to south tower, from the OSM tower parts), so
//! everything is built in a frame (`s` along the bridge, south positive; `u` across, east positive) and
//! every cell is rasterised back into it. Deck parts use the curved centre line `t`, `n` of the approach.

use super::kit::*;

/// Mid-span between the towers on the deck axis (OSM: midpoint of the two tower rings).
pub const LAT: f64 = 37.819_760_8;
pub const LON: f64 = -122.478_563_6;
/// OSM elements the model replaces besides those tagged `wikidata=Q44440`: the tower building parts
/// (piers, legs, portal struts), the Fort Point arch and the south approach viaduct.
pub const OSM_IDS: &[(&str, u64)] = &[
    // The bridge outline (relation and its outer way) and the four sidewalk/cycleway bridge ways: each carries
    // bridge:structure=suspension, so the generator would draw its own decks, piers and cable lines for them.
    ("relation", 21407754),
    ("way", 370672707),
    ("way", 368033990),
    ("way", 368049578),
    ("way", 970229713),
    ("way", 1267474226),
    ("way", 1495249486),
    ("way", 1560010150),
    // The Marin approach viaduct's own parts, none of them tagged with the bridge's wikidata id: its outline
    // relation and way, the four sidewalk ways (each also bridge:structure=suspension, so each would get its own
    // towers of cable), "Pylon N2" (the housings' ends) and the 13 m pylon parts under the two towers.
    ("relation", 21407755),
    ("way", 1560010148),
    ("way", 1560010153),
    ("way", 1560010154),
    ("way", 1560010155),
    ("way", 1560010156),
    ("way", 1560010158),
    ("way", 1560010159),
    ("way", 1560010160),
    ("way", 1329971884),
    ("way", 1330832681),
    // "North Anchor": a ring that also closes over the roadway between the two housings, a 16 m wall across the deck end.
    ("way", 1560010149),
    ("way", 1560010162),
    ("way", 1560010163),
    ("way", 1329545860),
    ("way", 1329549315),
    ("way", 1329549317),
    ("way", 1329550017),
    ("way", 1329550151),
    ("way", 1329558939),
    ("way", 1329761876),
    ("way", 1329761877),
    ("way", 1329761878),
    ("way", 1329761879),
    ("way", 1329761880),
    ("way", 1329761881),
    ("way", 1330049620),
    ("way", 1330350431),
    ("way", 1330829528),
    ("way", 1330830769),
    ("way", 1330830988),
    ("way", 1330831175),
    ("way", 1330832664),
    ("way", 1330832665),
    ("way", 1330832667),
    ("way", 1330832669),
    ("way", 1330832670),
    ("way", 1330832671),
    ("way", 1330832673),
    ("way", 1330832674),
    ("way", 1330832677),
    ("way", 1330832678),
    ("way", 1330832679),
    ("way", 1330832680),
    ("way", 1330832682),
    ("way", 1330832684),
    ("way", 1330832685),
    ("way", 1330832687),
    ("way", 1330832688),
    ("way", 1330832689),
    ("way", 1560010161),
    ("way", 1560010166),
];
/// Model XZ that lands on (`LAT`, `LON`): `s = 0`, `u = 0`.
pub const ANCHOR_X: f64 = CX as f64;
pub const ANCHOR_Z: f64 = CZ as f64;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = G;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides (the parts are listed above).
pub const SUPPRESS_HALF_X: f64 = 12.0;
pub const SUPPRESS_HALF_Z: f64 = 12.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 1470;
pub const HEIGHT: i32 = TOP;

/// Layers dug below the water line, and the model cell of the bridge centre.
const G: i32 = 4;
const CX: i32 = 230;
const CZ: i32 = 1460;
const SIZE_X: i32 = 520;
const SIZE_Z: i32 = 2960;

/// Bridge axis: degrees east of south (+s runs south-south-east).
const BEARING_DEG: f64 = 5.297;
/// Tower and end pylon centres along the bridge (m from the anchor), from the OSM building parts:
/// the towers are 1284.25 m apart (the published main span is 1280 m), the side spans 345.7 m and 342.0 m.
const TOWER_N: f64 = -641.85;
const TOWER_S: f64 = 642.4;
const PYLON_N: f64 = -987.5;
const PYLON_S: f64 = 984.45;
/// Leg centres across the bridge (the legs are 27.2 m apart), and the pylon centres (OSM).
const LEG_U: f64 = 13.6;
const CABLE_U: f64 = 13.6;
const PYLON_U: f64 = 14.65;
/// Where the OSM roadway ends at the Marin pylon; the stretch north of it is `APPROACH_N`.
const DECK_START: f64 = -983.0;
/// North end of the deck: the last point of `APPROACH_N` (the QID-tagged OSM ways stop here and the
/// generated Redwood Highway ways go on, 1 m above the deck).
const DECK_NORTH: f64 = -1411.0;
/// Centre line of the Marin approach viaduct, north of the pylon (frame `s`, `u`; north first): the middle of
/// OSM ways 1560010151/2 (to s = -1090) and 1557712986/7, then of the merged 1321812310 / 1557712986 end.
const APPROACH_N: [(f64, f64); 11] = [
    (-1411.0, -64.0),
    (-1399.0, -56.0),
    (-1385.0, -47.0),
    (-1360.0, -32.0),
    (-1330.0, -20.0),
    (-1300.0, -11.5),
    (-1270.0, -5.0),
    (-1240.0, -1.5),
    (-1210.0, 0.0),
    (-1180.0, 0.5),
    (-1090.0, 0.0),
];
/// Centre line of the deck (frame `s`, `u`): the midpoints of the two OSM carriageways (ways 537838948 and
/// 595194543, 1560010146/7: +0.1 m at the north end, -0.2 m at s = 1100). South of that, the sweep to the
/// south-east, the middle of the OSM carriageway pair to the end of the OSM ways.
const APPROACH: [(f64, f64); 15] = [
    (1110.0, -0.2),
    (1131.9, -0.3),
    (1143.6, 0.1),
    (1155.6, 1.0),
    (1167.7, 2.3),
    (1179.0, 4.1),
    (1190.5, 6.4),
    (1203.4, 9.6),
    (1217.6, 13.9),
    (1230.6, 18.3),
    (1243.7, 23.4),
    (1256.0, 29.0),
    (1268.7, 35.3),
    (1283.3, 43.0),
    (1310.3, 58.9),
];

/// Centre line of the south carriageway beyond the paired deck (frame `s`, `u`): the QID-tagged OSM ways
/// 537838948 (end), 1560010118 and 1560010131, from the end of the deck to the generated Presidio Parkway.
const SPUR_S: [(f64, f64); 6] = [
    (1310.3, 53.0),
    (1314.0, 54.0),
    (1352.0, 78.0),
    (1376.0, 95.0),
    (1411.0, 119.0),
    (1419.0, 125.0),
];
/// Half width of that road (three lanes, as the generated Presidio Parkway ways).
const SPUR_HALF: f64 = 6.0;
/// Top of the north anchorage housings above the water (the OSM building as generated stood 36 m).
const HOUSING_TOP: i32 = 34;

/// Tower: top (m above the water = layer count), the cable height at the saddle and at mid-span.
const TOP: i32 = 227;
const CABLE_TOP: f64 = 224.5;
const CABLE_MID: f64 = 69.9;
/// Cable height where it enters the end pylons, suspender spacing (50 ft) and truss panel length.
const CABLE_END: f64 = 76.0;
const SUSPENDER: f64 = 15.24;
const PANEL: f64 = SUSPENDER / 2.0;

/// Deck surface (top block, m above the water): level over the main span and the tower pads, then falling
/// to the generated approach roads at both ends. The ends were measured in the generated world (the road
/// blocks of the Mineplus One World at the OSM way ends): 30 m at the north pylon, 24 m at the south end of
/// the viaduct; `RAMP_FROM` is how far past a tower the deck stays level, `BLEND` the length of the vertical
/// curves.
const DECK_MAIN: f64 = 66.0;
const DECK_END_N: f64 = 28.0;
const DECK_END_S: f64 = 22.4;
const RAMP_FROM: f64 = 40.0;
const BLEND: f64 = 60.0;
/// The truss stops this far from each end; the last stretch is a solid girder slab, as the deck is only a
/// few metres over the ground there.
const SLAB_N: f64 = 70.0;
const SLAB_S: f64 = 110.0;
/// Truss depth below the deck surface (bottom chord) and the slab's thickness.
const TRUSS_DROP: i32 = 8;
const SLAB_DROP: i32 = 3;
/// Half widths across the deck: roadway edge (the generated approach road is 3 + 3 lanes, 11 m to each
/// side), footway edge, outer truss edge.
const CURB: f64 = 10.4;
const WALK_OUT: f64 = 13.0;
const HALF_DECK: f64 = 14.0;
/// Lane width (three lanes each way between the median and the curb).
const LANE: f64 = (CURB - 0.6) / 3.0;

fn theta() -> f64 {
    BEARING_DEG.to_radians()
}

/// Model cell (float) of a point of the bridge frame.
fn to_cell(s: f64, u: f64) -> (f64, f64) {
    let (sn, cs) = theta().sin_cos();
    (
        f64::from(CX) + s * sn + u * cs,
        f64::from(CZ) + s * cs - u * sn,
    )
}

/// Bridge frame (along, across) of a model cell.
fn to_frame(x: i32, z: i32) -> (f64, f64) {
    let (sn, cs) = theta().sin_cos();
    let (dx, dz) = (f64::from(x - CX), f64::from(z - CZ));
    (dx * sn + dz * cs, dx * cs - dz * sn)
}

/// The deck centre line: straight along `s`, then the bend of the south approach.
struct Axis {
    pts: Vec<(f64, f64)>,
    /// Arc length `t` at each point (equal to `s` on the straight part).
    cum: Vec<f64>,
}

impl Axis {
    fn new() -> Axis {
        let mut pts = APPROACH_N.to_vec();
        pts.push((DECK_START, 0.1));
        let pylon = pts.len() - 1;
        pts.extend_from_slice(&APPROACH);
        // `t` equals `s` along the bridge itself; the Marin bend and the south sweep are measured from there.
        let seg = |a: (f64, f64), b: (f64, f64)| ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
        let mut cum = vec![0.0; pts.len()];
        cum[pylon] = DECK_START;
        for i in pylon + 1..pts.len() {
            cum[i] = cum[i - 1] + seg(pts[i - 1], pts[i]);
        }
        for i in (0..pylon).rev() {
            cum[i] = cum[i + 1] - seg(pts[i], pts[i + 1]);
        }
        Axis { pts, cum }
    }

    /// A plain polyline with `t` counted from its first point.
    fn polyline(pts: Vec<(f64, f64)>) -> Axis {
        let mut cum = vec![0.0];
        for w in pts.windows(2) {
            cum.push(
                cum[cum.len() - 1] + ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt(),
            );
        }
        Axis { pts, cum }
    }

    /// Arc length of the north end of the deck.
    fn start(&self) -> f64 {
        self.cum[0]
    }

    fn end(&self) -> f64 {
        self.cum[self.cum.len() - 1]
    }

    /// Deck surface height (m above the water) before the vertical curves: level between the towers (and
    /// `RAMP_FROM` beyond them), a straight ramp from there to the road height at each end.
    fn ramp(&self, t: f64) -> f64 {
        let (a, b) = (TOWER_N - RAMP_FROM, TOWER_S + RAMP_FROM);
        if t < a {
            // Level at the road height from the Marin pylon on, over the viaduct.
            DECK_MAIN + (DECK_END_N - DECK_MAIN) * ((t - a) / (DECK_START - a)).min(1.0)
        } else if t <= b {
            DECK_MAIN
        } else {
            DECK_MAIN + (DECK_END_S - DECK_MAIN) * (t - b) / (self.end() - b)
        }
    }

    /// Deck surface height with the vertical curves (the ramp averaged over `BLEND` m).
    fn height(&self, t: f64) -> f64 {
        (0..9)
            .map(|k| self.ramp(t + (f64::from(k) / 8.0 - 0.5) * BLEND))
            .sum::<f64>()
            / 9.0
    }

    /// Model layer of the deck surface at arc length `t`.
    fn y(&self, t: f64) -> i32 {
        G + self.height(t).round() as i32
    }

    /// True on the stretches at both ends where the deck is a solid slab instead of a truss.
    fn slab(&self, t: f64) -> bool {
        t < DECK_START + SLAB_N || t > self.end() - SLAB_S
    }

    /// Layers from the deck surface down to the underside.
    fn drop(&self, t: f64) -> i32 {
        if self.slab(t) {
            SLAB_DROP
        } else {
            TRUSS_DROP
        }
    }

    /// Frame position of the point `n` m to the side of arc length `t`.
    fn pos(&self, t: f64, n: f64) -> (f64, f64) {
        let i = (0..self.pts.len() - 1)
            .find(|&i| t < self.cum[i + 1])
            .unwrap_or(self.pts.len() - 2);
        let (p, q) = (self.pts[i], self.pts[i + 1]);
        let len = self.cum[i + 1] - self.cum[i];
        let (dx, du) = ((q.0 - p.0) / len, (q.1 - p.1) / len);
        let a = t - self.cum[i];
        (p.0 + dx * a - du * n, p.1 + du * a + dx * n)
    }

    /// Arc length and lateral offset of a frame point, if it lies along the deck.
    fn project(&self, s: f64, u: f64) -> Option<(f64, f64)> {
        let last = self.pts.len() - 2;
        let mut best: Option<(f64, f64)> = None;
        for i in 0..=last {
            let (p, q) = (self.pts[i], self.pts[i + 1]);
            let len = self.cum[i + 1] - self.cum[i];
            let (dx, du) = ((q.0 - p.0) / len, (q.1 - p.1) / len);
            let (rx, ru) = (s - p.0, u - p.1);
            let tau = rx * dx + ru * du;
            let lo = if i == 0 { 0.0 } else { -15.0 };
            let hi = if i == last { len } else { len + 15.0 };
            if tau < lo || tau > hi {
                continue;
            }
            let n = -rx * du + ru * dx;
            if best.is_none_or(|(_, b)| n.abs() < b.abs()) {
                best = Some((self.cum[i] + tau, n));
            }
        }
        best
    }

    /// Model cell (float) of arc length `t`, offset `n`.
    fn cell(&self, t: f64, n: f64) -> (f64, f64) {
        let (s, u) = self.pos(t, n);
        to_cell(s, u)
    }
}

/// Lays a 4-connected run of cells between two float cell positions (x, y, z).
fn line(g: &mut Grid, a: (f64, f64, f64), b: (f64, f64, f64), part: Part) {
    let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2) + (b.2 - a.2).powi(2)).sqrt();
    let steps = (len / 0.2).ceil().max(1.0) as i32;
    let mut last: Option<(i32, i32, i32)> = None;
    for i in 0..=steps {
        let t = f64::from(i) / f64::from(steps);
        let c = (
            (a.0 + (b.0 - a.0) * t).round() as i32,
            (a.1 + (b.1 - a.1) * t).round() as i32,
            (a.2 + (b.2 - a.2) * t).round() as i32,
        );
        let mut cur = last.unwrap_or(c);
        loop {
            g.set(cur.0, cur.1, cur.2, part);
            if cur == c {
                break;
            }
            if cur.0 != c.0 {
                cur.0 += (c.0 - cur.0).signum();
            } else if cur.1 != c.1 {
                cur.1 += (c.1 - cur.1).signum();
            } else {
                cur.2 += (c.2 - cur.2).signum();
            }
        }
        last = Some(c);
    }
}

/// A member between two points of the straight frame, `(s, u, layer)` each.
fn member(g: &mut Grid, a: (f64, f64, f64), b: (f64, f64, f64), part: Part) {
    let (ax, az) = to_cell(a.0, a.1);
    let (bx, bz) = to_cell(b.0, b.1);
    line(g, (ax, a.2, az), (bx, b.2, bz), part);
}

/// A member along the deck centre line at offset `n`, from `t0` to `t1`, `drop` layers under the surface.
fn along(g: &mut Grid, ax: &Axis, t0: f64, t1: f64, n: f64, drop: i32, part: Part) {
    let steps = ((t1 - t0) / 2.0).ceil().max(1.0) as i32;
    let at = |i: i32| t0 + (t1 - t0) * f64::from(i) / f64::from(steps);
    for i in 0..steps {
        let (xa, za) = ax.cell(at(i), n);
        let (xb, zb) = ax.cell(at(i + 1), n);
        let (ya, yb) = (ax.y(at(i)) - drop, ax.y(at(i + 1)) - drop);
        line(g, (xa, f64::from(ya), za), (xb, f64::from(yb), zb), part);
    }
}

/// A member across the deck at arc length `t`, from `n0` to `n1`, `drop` layers under the surface.
fn across(g: &mut Grid, ax: &Axis, t: f64, n0: f64, n1: f64, drop: i32, part: Part) {
    let (xa, za) = ax.cell(t, n0);
    let (xb, zb) = ax.cell(t, n1);
    let y = f64::from(ax.y(t) - drop);
    line(g, (xa, y, za), (xb, y, zb), part);
}

/// Main cable centre height (m above the water) at `s`: a parabola over the main span (lowest at
/// mid-span between the towers), then the flatter side span that falls to the end pylon.
fn cable_h(s: f64) -> f64 {
    let mid = (TOWER_N + TOWER_S) / 2.0;
    let half = (TOWER_S - TOWER_N) / 2.0;
    let slope = 2.0 * (CABLE_TOP - CABLE_MID) / half;
    if (s - mid).abs() <= half {
        return CABLE_MID + (CABLE_TOP - CABLE_MID) * ((s - mid) / half).powi(2);
    }
    let (tower, pylon) = if s > mid {
        (TOWER_S, PYLON_S)
    } else {
        (TOWER_N, PYLON_N)
    };
    let side = (pylon - tower).abs();
    let k = (CABLE_END - CABLE_TOP + slope * side) / (side * side);
    let d = (s - tower).abs();
    CABLE_TOP - slope * d + k * d * d
}

/// Cell layer of a cable centre height.
fn cable_layer(s: f64) -> i32 {
    G + (cable_h(s) - 0.5).round() as i32
}

// ---------------------------------------------------------------- deck

/// Surface block of the deck at arc length `t`, offset `n`: median, six lanes, curbs, footways, edge.
fn surface(t: f64, n: f64) -> Part {
    let an = n.abs();
    if an < 0.6 {
        return b(POLISHED_ANDESITE);
    }
    if an < CURB {
        let d = (an - 0.6) / LANE;
        let near_line =
            (d - d.round()).abs() * LANE < 0.55 && (1..=2).contains(&(d.round() as i32));
        return if near_line && t.rem_euclid(9.0) < 3.5 {
            b(WHITE_CONCRETE)
        } else {
            b(GRAY_CONCRETE)
        };
    }
    if an < CURB + 1.0 {
        return b(STONE_BRICKS);
    }
    if an < WALK_OUT {
        return b(SMOOTH_STONE);
    }
    b(RED_CONCRETE)
}

/// The deck slab, its underside, barriers and railings over the whole bridge.
fn deck(g: &mut Grid, ax: &Axis) {
    for x in 0..SIZE_X {
        for z in 0..SIZE_Z {
            let (s, u) = to_frame(x, z);
            if !(DECK_NORTH - 20.0..=1330.0).contains(&s) {
                continue;
            }
            let Some((t, n)) = ax.project(s, u) else {
                continue;
            };
            let an = n.abs();
            if an > HALF_DECK || t < ax.start() {
                continue;
            }
            let d = ax.y(t);
            // Solid abutment under the last few metres of both deck ends, down to the ground.
            if t < ax.start() + 4.0 || t > ax.end() - 3.0 {
                for y in 0..d - 1 {
                    g.set(x, y, z, b(LIGHT_GRAY_CONCRETE));
                }
            }
            g.set(x, d, z, surface(t, n));
            g.set(
                x,
                d - 1,
                z,
                if an >= WALK_OUT {
                    b(RED_CONCRETE)
                } else {
                    b(RED_TERRACOTTA)
                },
            );
            if ax.slab(t) {
                for k in 2..=SLAB_DROP {
                    g.set(
                        x,
                        d - k,
                        z,
                        b(if an >= WALK_OUT {
                            RED_CONCRETE
                        } else {
                            RED_TERRACOTTA
                        }),
                    );
                }
            }
            // Railing on the outer edge, and the barrier between road and footway.
            if (WALK_OUT..WALK_OUT + 1.0).contains(&an) {
                g.set(x, d + 1, z, Part::Joined(IRON_BARS));
            } else if (CURB..CURB + 1.0).contains(&an) {
                g.set(x, d + 1, z, Part::Joined(ANDESITE_WALL));
            }
        }
    }
}

/// The Warren stiffening truss under the deck: chords, zigzag diagonals, verticals under every
/// suspender, cross girders and the longitudinal stringers.
fn truss(g: &mut Grid, ax: &Axis) {
    let (t0, t1) = (DECK_START + SLAB_N, ax.end() - SLAB_S);
    // Each side truss is two blocks thick (face-connected pair of planes); the bottom chord has two layers.
    for side in [-1.0, 1.0] {
        for dn in [0.0, -side] {
            let n = side * 13.2 + dn;
            for d in [TRUSS_DROP, TRUSS_DROP - 1] {
                along(g, ax, t0, t1, n, d, b(RED_CONCRETE));
            }
            along(g, ax, t0, t1, n, 2, b(RED_CONCRETE));
        }
    }
    let mid = (TOWER_N + TOWER_S) / 2.0;
    let i0 = ((t0 - mid) / PANEL).ceil() as i32;
    let i1 = ((t1 - mid) / PANEL).floor() as i32;
    for i in i0..=i1 {
        let t = mid + f64::from(i) * PANEL;
        let top = i.rem_euclid(2) == 0;
        // Floor beam under every panel point, lateral bracing along the bottom chord between the trusses.
        let (d0, d1) = (ax.y(t), ax.y(t + PANEL));
        across(g, ax, t, -13.2, 13.2, 2, b(RED_TERRACOTTA));
        if !top {
            across(g, ax, t, -13.2, 13.2, TRUSS_DROP, b(RED_TERRACOTTA));
        }
        for side in [-1.0, 1.0] {
            for dn in [0.0, -side] {
                let n = side * 13.2 + dn;
                let (here, next) = if top {
                    (d0 - 2, d1 - TRUSS_DROP + 1)
                } else {
                    (d0 - TRUSS_DROP + 1, d1 - 2)
                };
                if i < i1 {
                    let (xa, za) = ax.cell(t, n);
                    let (xb, zb) = ax.cell(t + PANEL, n);
                    line(
                        g,
                        (xa, f64::from(here), za),
                        (xb, f64::from(next), zb),
                        b(RED_CONCRETE),
                    );
                }
                // Verticals at every panel point, tying the chords.
                let (x, z) = ax.cell(t, n);
                line(
                    g,
                    (x, f64::from(d0 - TRUSS_DROP), z),
                    (x, f64::from(d0 - 1), z),
                    b(RED_CONCRETE),
                );
            }
        }
    }
    for n in [-9.0, -4.5, 0.0, 4.5, 9.0] {
        along(g, ax, t0, t1, n, 2, b(RED_TERRACOTTA));
    }
}

/// Wider deck around each tower leg and end pylon, so the footways can walk round them.
fn pads(g: &mut Grid, ax: &Axis) {
    let pads = [(TOWER_N, 9.6, 20.0), (TOWER_S, 9.6, 20.0)];
    for (s0, half_s, half_u) in pads {
        let d = ax.y(s0);
        let (cx, cz) = to_cell(s0, 0.0);
        let (cx, cz) = (cx.round() as i32, cz.round() as i32);
        for x in cx - 30..=cx + 30 {
            for z in cz - 30..=cz + 30 {
                let (s, u) = to_frame(x, z);
                let (ds, au) = ((s - s0).abs(), u.abs());
                if ds > half_s || au > half_u {
                    continue;
                }
                g.set(x, d, z, b(SMOOTH_STONE));
                g.set(x, d - 1, z, b(RED_TERRACOTTA));
                let rim = au >= half_u - 1.2 || (ds >= half_s - 1.2 && au > HALF_DECK);
                if rim {
                    g.set(x, d + 1, z, Part::Joined(IRON_BARS));
                }
            }
        }
    }
}

// ---------------------------------------------------------------- cables

/// Both main cables from pylon to pylon, with a suspender at every panel point.
fn cables(g: &mut Grid, ax: &Axis) {
    for side in [-1.0, 1.0] {
        let u = side * CABLE_U;
        let step = 0.25;
        let n = ((PYLON_S - PYLON_N) / step) as i32;
        let mut prev: Option<(f64, f64, f64)> = None;
        for i in 0..=n {
            let s = PYLON_N + step * f64::from(i);
            let (x, z) = to_cell(s, u);
            let p = (x, f64::from(cable_layer(s)), z);
            if let Some(q) = prev {
                line(g, q, p, b(RED_CONCRETE));
            }
            prev = Some(p);
        }
        for s in suspender_positions() {
            let (x, z) = to_cell(s, u);
            let (x, z) = (x.round() as i32, z.round() as i32);
            for y in ax.y(s) + 2..cable_layer(s) {
                g.set(x, y, z, b(CHAIN_Y));
            }
            g.set(x, cable_layer(s), z, b(RED_CONCRETE));
        }
    }
}

/// Suspender positions: every 15.24 m from mid-span, out to 12 m short of the towers in the main span
/// and 8 m short of the end pylons in the side spans.
fn suspender_positions() -> Vec<f64> {
    let mid = (TOWER_N + TOWER_S) / 2.0;
    let mut v = Vec::new();
    let mut k = -80;
    while k <= 80 {
        let s = mid + f64::from(k) * SUSPENDER;
        let near_tower = (s - TOWER_N).abs() < 12.0 || (s - TOWER_S).abs() < 12.0;
        if !near_tower && s > PYLON_N + 8.0 && s < PYLON_S - 8.0 {
            v.push(s);
        }
        k += 1;
    }
    v
}

// ---------------------------------------------------------------- towers

/// Half sizes (along the bridge, across it) of a tower leg at a height above the water.
fn leg_dims(h: i32) -> (f64, f64) {
    match h {
        i32::MIN..=20 => (7.85, 4.8),
        21..=73 => (6.9, 3.75),
        74..=122 => (5.9, 3.75),
        123..=161 => (4.9, 3.75),
        162..=194 => (4.9, 2.7),
        _ => (3.8, 1.65),
    }
}

/// Half sizes of an end pylon column: the OSM pylon parts are 9.4 to 10.1 m by 4.6 m.
fn pylon_dims(h: i32) -> (f64, f64) {
    if h <= 72 {
        (4.8, 2.3)
    } else {
        (4.2, 1.9)
    }
}

/// A hollow column with a two-block wall, notched corners, vertical flutes and a cap at every setback.
struct Column {
    s: f64,
    u: f64,
    /// Lowest and one past the highest layer above the water; layers below `solid_to` are solid.
    bottom: i32,
    top: i32,
    solid_to: i32,
    dims: fn(i32) -> (f64, f64),
    /// Block of the solid foot.
    base: Block,
    /// Face block, recess block, cap block.
    palette: (Block, Block, Block),
}

impl Column {
    fn build(&self, g: &mut Grid) {
        let (cx, cz) = to_cell(self.s, self.u);
        let (cx, cz) = (cx.round() as i32, cz.round() as i32);
        for x in cx - 12..=cx + 12 {
            for z in cz - 12..=cz + 12 {
                let (s, u) = to_frame(x, z);
                let (ds, du) = (s - self.s, u - self.u);
                for h in self.bottom..self.top {
                    let (a, c) = (self.dims)(h);
                    let (ea, ec) = (a - ds.abs(), c - du.abs());
                    if ea < 0.0 || ec < 0.0 {
                        continue;
                    }
                    let y = G + h;
                    g.clear(x, y, z);
                    if h < self.solid_to {
                        g.set(x, y, z, b(self.base));
                        continue;
                    }
                    let big = c > 2.5;
                    if big && ea < 1.0 && ec < 1.0 {
                        continue; // notched corner
                    }
                    let cap = h == self.top - 1 || (self.dims)(h + 1) != (a, c);
                    let e = ea.min(ec);
                    if e >= 2.0 && !cap {
                        continue; // hollow
                    }
                    if big && !cap && e < 1.0 {
                        let flute = |p: f64, half: f64| {
                            let k = (p + half).rem_euclid(3.0);
                            (1.0..2.0).contains(&k) && p.abs() < half - 1.5
                        };
                        if (ea < ec && flute(du, c)) || (ea >= ec && flute(ds, a)) {
                            continue;
                        }
                    }
                    let block = if cap && e >= 1.0 {
                        self.palette.2
                    } else if e < 1.0 {
                        self.palette.0
                    } else {
                        self.palette.1
                    };
                    g.set(x, y, z, b(block));
                }
            }
        }
    }
}

/// OSM outline (`s`, `u`) of the 13 m concrete pier under each tower: two footings for the legs with
/// chamfered outer corners, joined by a narrower web.
const PIER_N: [(f64, f64); 16] = [
    (-652.0, 18.9),
    (-652.0, 9.3),
    (-651.1, 9.3),
    (-651.1, -8.6),
    (-652.0, -8.6),
    (-652.0, -18.2),
    (-646.0, -20.6),
    (-637.8, -20.7),
    (-631.8, -18.2),
    (-631.8, -8.5),
    (-632.7, -8.5),
    (-632.7, 9.3),
    (-631.8, 9.3),
    (-631.7, 18.9),
    (-637.7, 21.3),
    (-646.0, 21.3),
];
const PIER_S: [(f64, f64); 16] = [
    (632.3, 18.4),
    (632.3, 8.8),
    (633.2, 8.8),
    (633.2, -9.1),
    (632.3, -9.1),
    (632.3, -18.7),
    (638.3, -21.1),
    (646.5, -21.2),
    (652.5, -18.7),
    (652.5, -9.0),
    (651.6, -9.0),
    (651.6, 8.8),
    (652.5, 8.8),
    (652.6, 18.3),
    (646.6, 20.8),
    (638.3, 20.8),
];

/// Even-odd point in polygon test in the bridge frame.
fn inside(poly: &[(f64, f64)], s: f64, u: f64) -> bool {
    let mut odd = false;
    for i in 0..poly.len() {
        let (a, c) = (poly[i], poly[(i + 1) % poly.len()]);
        if (a.1 > u) != (c.1 > u) && s < a.0 + (u - a.1) / (c.1 - a.1) * (c.0 - a.0) {
            odd = !odd;
        }
    }
    odd
}

/// The concrete piers under the towers, filled up to 13 m above the water.
fn piers(g: &mut Grid) {
    for (ts, poly) in [(TOWER_N, &PIER_N), (TOWER_S, &PIER_S)] {
        let (cx, cz) = to_cell(ts, 0.0);
        let (cx, cz) = (cx.round() as i32, cz.round() as i32);
        for x in cx - 30..=cx + 30 {
            for z in cz - 30..=cz + 30 {
                let (s, u) = to_frame(x, z);
                // Kept 0.7 m inside the outline so the scaled-down footprint never spills over it.
                let snug = [(0.7, 0.7), (0.7, -0.7), (-0.7, 0.7), (-0.7, -0.7)]
                    .iter()
                    .all(|(ds, du)| inside(poly, s + ds, u + du));
                if !snug {
                    continue;
                }
                for y in 0..G + 13 {
                    g.set(x, y, z, b(LIGHT_GRAY_CONCRETE));
                }
            }
        }
    }
}

fn towers(g: &mut Grid) {
    for ts in [TOWER_N, TOWER_S] {
        for uc in [-LEG_U, LEG_U] {
            Column {
                s: ts,
                u: uc,
                bottom: -G,
                top: TOP,
                solid_to: 13,
                dims: leg_dims,
                base: LIGHT_GRAY_CONCRETE,
                palette: (RED_CONCRETE, RED_TERRACOTTA, RED_CONCRETE),
            }
            .build(g);
        }
    }
}

fn pylons(g: &mut Grid) {
    for ps in [PYLON_N, PYLON_S] {
        for uc in [-PYLON_U, PYLON_U] {
            Column {
                s: ps,
                u: uc,
                bottom: -G,
                top: 79,
                solid_to: 8,
                dims: pylon_dims,
                base: LIGHT_GRAY_CONCRETE,
                palette: (LIGHT_GRAY_CONCRETE, GRAY_CONCRETE, SMOOTH_STONE),
            }
            .build(g);
        }
    }
}

/// A horizontal portal strut between the two legs of a tower: chords top and bottom and X panels
/// between, about `panel` m wide, `chord` layers thick.
fn strut(g: &mut Grid, ts: f64, h0: i32, h1: i32, panel: f64, chord: i32) {
    // Chords reach across the whole leg depth, the posts and X members are a lattice 3 m deep.
    let depth = leg_dims(h0).0 - 0.8;
    let (cx, cz) = to_cell(ts, 0.0);
    let (cx, cz) = (cx.round() as i32, cz.round() as i32);
    // Reach one block into each leg wall.
    let half = LEG_U - leg_dims(h0).1 + 1.0;
    let panels = ((2.0 * half) / panel).round().max(1.0);
    let pw = 2.0 * half / panels;
    let height = h1 - h0;
    let inner = f64::from(height - 2 * chord);
    for x in cx - 14..=cx + 14 {
        for z in cz - 14..=cz + 14 {
            let (s, u) = to_frame(x, z);
            if (s - ts).abs() > depth || u.abs() > half {
                continue;
            }
            let p = (u + half).rem_euclid(pw);
            for h in h0..h1 {
                let rel = h - h0;
                let hh = f64::from(rel - chord) + 0.5;
                let post = p < 1.5 || p > pw - 1.5;
                let slope = inner / pw;
                let diag = (0.0..=inner).contains(&hh)
                    && ((hh - p * slope).abs() <= 1.5 || (hh - inner + p * slope).abs() <= 1.5);
                if rel < chord || rel >= height - chord || (post || diag) && (s - ts).abs() <= 1.6 {
                    g.set(x, G + h, z, b(RED_CONCRETE));
                }
            }
        }
    }
}

fn struts(g: &mut Grid) {
    for ts in [TOWER_N, TOWER_S] {
        // Braced portal under the deck (OSM bars at 24-26 and 50-52 m), then the four portal struts above it.
        strut(g, ts, 24, 52, 40.0, 3);
        for (h0, h1) in [(111, 121), (151, 161), (185, 193), (215, 223)] {
            strut(g, ts, h0, h1, 5.0, 3);
        }
    }
}

// ---------------------------------------------------------------- approaches

/// The Fort Point steel arch under the deck between the end pylon and the south viaduct.
fn fort_point_arch(g: &mut Grid, ax: &Axis) {
    let (s0, s1) = (989.0, 1093.0);
    let mid = (s0 + s1) / 2.0;
    // The crown just touches the underside of the truss at mid-arch.
    let (spring, crown) = (f64::from(G + 18), f64::from(ax.y(mid) - TRUSS_DROP - 1));
    let half = (s1 - s0) / 2.0 - 6.0;
    let rib = |s: f64| spring + (crown - spring) * (1.0 - ((s - mid) / half).powi(2));
    // Concrete abutments at both ends.
    for (a0, a1) in [(s0 - 2.0, s0 + 6.0), (s1 - 6.0, s1 + 2.0)] {
        let (cx, cz) = to_cell((a0 + a1) / 2.0, 0.0);
        let (cx, cz) = (cx.round() as i32, cz.round() as i32);
        for x in cx - 20..=cx + 20 {
            for z in cz - 20..=cz + 20 {
                let (s, u) = to_frame(x, z);
                if s >= a0 && s <= a1 && u.abs() <= 14.5 {
                    for y in 0..=G + 20 {
                        g.set(x, y, z, b(LIGHT_GRAY_CONCRETE));
                    }
                }
            }
        }
    }
    for side in [-1.0, 1.0] {
        let u = side * 12.2;
        let steps = ((2.0 * half) / 0.5) as i32;
        let mut prev: Option<f64> = None;
        for i in 0..=steps {
            let s = mid - half + 0.5 * f64::from(i);
            let y = rib(s);
            if let Some(p) = prev {
                for du in [-0.6, 0.6] {
                    for dy in [0.0, -1.0] {
                        member(
                            g,
                            (s - 0.5, u + du, p + dy),
                            (s, u + du, y + dy),
                            b(RED_CONCRETE),
                        );
                    }
                }
            }
            prev = Some(y);
        }
        // Spandrel posts from the rib up to the truss.
        let mut s = mid - half + 6.0;
        while s < mid + half - 5.0 {
            member(
                g,
                (s, u, rib(s)),
                (s, u, f64::from(ax.y(s) - TRUSS_DROP)),
                b(RED_CONCRETE),
            );
            s += 11.5;
        }
    }
    // Cross braces between the ribs at every post.
    let mut s = mid - half + 6.0;
    while s < mid + half - 5.0 {
        member(g, (s, -12.2, rib(s)), (s, 12.2, rib(s)), b(RED_TERRACOTTA));
        s += 11.5;
    }
}

/// Concrete piers carrying the Marin viaduct (north of the pylon) and the bent south viaduct.
fn viaduct(g: &mut Grid, ax: &Axis) {
    let runs = [
        (ax.start() + 6.0, DECK_START - 40.0),
        (1118.0, ax.end() - 6.0),
    ];
    for (t0, t1) in runs {
        viaduct_piers(g, ax, t0, t1);
    }
}

fn viaduct_piers(g: &mut Grid, ax: &Axis, t0: f64, t1: f64) {
    let mut t = t0;
    while t < t1 {
        let top = ax.y(t) - ax.drop(t);
        for n in [-8.0, 8.0] {
            let (fx, fz) = ax.cell(t, n);
            let (cx, cz) = (fx.round() as i32, fz.round() as i32);
            for x in cx - 1..=cx + 1 {
                for z in cz - 1..=cz + 1 {
                    for y in 0..top {
                        g.set(x, y, z, b(LIGHT_GRAY_CONCRETE));
                    }
                }
            }
        }
        // Cap beam across the pier tops.
        across(g, ax, t, -9.5, 9.5, ax.drop(t) + 1, b(LIGHT_GRAY_CONCRETE));
        t += 22.0;
    }
}

/// The two anchorage housings of the Marin side, flanking the viaduct behind the pylon (outlines from the OSM
/// ring "North Anchor", pulled 2 m off the deck edge): light concrete blocks standing on the hillside.
fn anchor_housings(g: &mut Grid) {
    const EAST: [(f64, f64); 10] = [
        (-1012.0, 14.5),
        (-1012.0, 19.0),
        (-1046.0, 19.0),
        (-1046.0, 22.0),
        (-1082.0, 23.0),
        (-1082.0, 24.0),
        (-1092.0, 24.0),
        (-1092.0, 20.0),
        (-1090.0, 20.0),
        (-1090.0, 14.5),
    ];
    let west: Vec<(f64, f64)> = EAST.iter().map(|&(s, u)| (s, -u)).collect();
    let top = G + HOUSING_TOP;
    for x in 0..SIZE_X {
        for z in 0..SIZE_Z {
            let (s, u) = to_frame(x, z);
            if !(-1095.0..=-1010.0).contains(&s) || u.abs() < 14.0 || u.abs() > 25.0 {
                continue;
            }
            if !(inside(&EAST, s, u) || inside(&west, s, u)) {
                continue;
            }
            for y in 0..top {
                g.set(x, y, z, b(LIGHT_GRAY_CONCRETE));
            }
            g.set(x, top, z, b(SMOOTH_STONE));
        }
    }
}

/// One-way road of the south carriageway past the end of the paired deck: the QID-tagged OSM ways
/// 537838948 (end), 1560010118 and 1560010131 that the landmark hides, level with the generated roads (the
/// Presidio Parkway way 1564594100 takes over at its end).
fn south_spur(g: &mut Grid, ax: &Axis) {
    let spur = Axis::polyline(SPUR_S.to_vec());
    for x in 0..SIZE_X {
        for z in 0..SIZE_Z {
            let (s, u) = to_frame(x, z);
            if !(1290.0..=1430.0).contains(&s) {
                continue;
            }
            let Some((t, n)) = spur.project(s, u) else {
                continue;
            };
            let an = n.abs();
            // Overlaps with the paired deck are left to it.
            if an > SPUR_HALF
                || ax
                    .project(s, u)
                    .is_some_and(|(dt, dn)| dt <= ax.end() && dn.abs() <= HALF_DECK)
            {
                continue;
            }
            let d = G + DECK_END_S.round() as i32;
            let part = if an > SPUR_HALF - 1.0 {
                b(STONE_BRICKS)
            } else if (an - 1.9).abs() < 0.3 && t.rem_euclid(9.0) < 3.5 {
                b(WHITE_CONCRETE)
            } else {
                b(GRAY_CONCRETE)
            };
            g.set(x, d, z, part);
            g.set(x, d - 1, z, b(RED_TERRACOTTA));
            // Pier walls every 14 m and an abutment at the end, down to the ground.
            if t.rem_euclid(14.0) < 2.0 || t > spur.end() - 2.0 {
                for y in 0..d - 1 {
                    g.set(x, y, z, b(LIGHT_GRAY_CONCRETE));
                }
            }
        }
    }
}

pub fn build() -> PalettizedSchematic {
    let ax = Axis::new();
    let mut g = Grid::default();
    deck(&mut g, &ax);
    truss(&mut g, &ax);
    pads(&mut g, &ax);
    fort_point_arch(&mut g, &ax);
    viaduct(&mut g, &ax);
    south_spur(&mut g, &ax);
    anchor_housings(&mut g);
    cables(&mut g, &ax);
    piers(&mut g);
    towers(&mut g);
    pylons(&mut g);
    struts(&mut g);
    finish(&g)
}
