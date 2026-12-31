//! Podul Anghel Saligny / Podul Regele Carol I (Q3657086), Cernavoda over the Danube, at one block per metre.
//!
//! Single-track railway bridge of 1890-95 (Anghel Saligny): the Danube bridge is five cast-steel Gerber cantilever truss
//! spans, 140 + 140 + 190 + 140 + 140 = 750 m, deck 30 m above high water (the generated map's deck is lower, see
//! below), girders up to 32 m above the piers; a 15 x 60.85 m steel truss viaduct (913 m) carries the line on from the
//! western bank. Two bronze dorobanti by Leon Pilet stand at the Cernavoda end. Sources: Wikipedia (en, ro), Wikidata
//! Q3657086, OSM bridge way 171375123 (the whole 1.67 km, Danube spans 747 m + viaduct 926 m).
//! The 1987 parallel bridge 30-80 m upstream is separate and untouched.
//!
//! Frame: `s` along the bridge (metres, 0 at the west end of the Danube spans, east = Cernavoda), `v` across (positive
//! south-west). Every model cell is drawn from its own (`s`, `v`), so nothing is resampled after the 19.1 degree
//! bearing. The OSM way carries the QID and is removed as a whole, so the viaduct is modelled too (plain Warren truss).
//! Estimates (est.): panel length 10 m, truss spacing 6.8 m, truss heights between piers, pier size, portal towers.
//!
//! Heights: the generated deck (OSM) is level at the rail bed 15 m over the water; the model deck follows it
//! (layer `DECK`), so the main trusses are true size above the deck but the clearance below is only about 15 m.

use super::kit::*;

/// Point on the ground the model anchor is pinned to (deck centre line 7 m before the east end of the OSM way).
pub const LAT: f64 = 44.339466;
pub const LON: f64 = 28.020737;
/// OSM elements the model replaces besides those tagged `wikidata=Q3657086` (the bridge way itself).
pub const OSM_IDS: &[(&str, u64)] = &[];
/// Model XZ that lands on (`LAT`, `LON`).
pub const ANCHOR_X: f64 = 1590.0;
pub const ANCHOR_Z: f64 = 565.0;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 10;
pub const GROUND_OFFSET: i32 = -25;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 6.0;
pub const SUPPRESS_HALF_Z: f64 = 6.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y`.
pub const REACH_M: i32 = 1680;
pub const HEIGHT: i32 = 57;

/// Bearing of the bridge (OSM way), degrees clockwise from east.
const BEARING_DEG: f64 = 19.11;
/// `s` of the anchor cell and the extent of the model along the bridge.
const S_ANCHOR: f64 = 740.0;
const S_MIN: f64 = -930.0;
const S_MAX: f64 = 752.0;
/// Half width across the bridge that is scanned.
const V_MAX: f64 = 14.0;
/// Grid size (cells).
const NX: i32 = 1608;
const NZ: i32 = 584;

/// Deck (ballast top) layer: the OSM rail bed over the river. The water top is 15 layers under it.
const DECK: i32 = GROUND_Y + 24;
/// West end of the Danube spans (`s` of pier 0): the east end pier lands on the OSM way end (s = 747).
const S_W: f64 = -3.0;
/// Pier `sigma` (m from `S_W`) of the five spans: 140, 140, 190, 140, 140.
const PIERS: [f64; 6] = [0.0, 140.0, 280.0, 470.0, 610.0, 750.0];
/// Top chord height over the deck at the nodes (est.): highest over the two river piers, low in the suspended
/// girder of the central span (90 m between the 50 m cantilevers).
const TOP_H: [(f64, f64); 8] = [
    (0.0, 12.0),
    (140.0, 22.0),
    (280.0, 32.0),
    (330.0, 15.0),
    (420.0, 15.0),
    (470.0, 32.0),
    (610.0, 22.0),
    (750.0, 12.0),
];
const PANEL: f64 = 10.0;
/// Half distance between the two truss planes (est.).
const TRUSS_V: f64 = 3.4;
/// Viaduct: 15 spans between the west end of the Danube spans and the west end of the way.
const VIA_SPANS: i32 = 15;
const VIA_LEN: f64 = 926.0;
const VIA_DEPTH: i32 = 8;
const VIA_PANELS: i32 = 10;

fn steel() -> Part {
    b(GRAY_CONCRETE)
}

fn lerp_top(sigma: f64) -> f64 {
    for w in TOP_H.windows(2) {
        let (a, b) = (w[0], w[1]);
        if sigma >= a.0 && sigma <= b.0 {
            return a.1 + (b.1 - a.1) * (sigma - a.0) / (b.0 - a.0);
        }
    }
    TOP_H[0].1
}

/// Layers of a stadium-shaped pier (long axis across the bridge) at (`d` along, `v` across) from its centre.
fn stadium(d: f64, v: f64, w: f64, l: f64) -> bool {
    let r = w / 2.0;
    let straight = l / 2.0 - r;
    if v.abs() <= straight {
        d.abs() <= r
    } else {
        d * d + (v.abs() - straight).powi(2) <= r * r
    }
}

/// Stone pier from the layer `GROUND_Y` to just under the girders; (`d`, `v`) from the pier centre.
fn pier(d: f64, v: f64, y: i32, w_top: f64, l_top: f64) -> Option<Part> {
    let top = DECK - 4;
    if y > top || y < GROUND_Y {
        return None;
    }
    let below = f64::from(top - y);
    let (w, l) = (
        w_top + (below / 8.0).floor().min(3.0),
        l_top + (below / 8.0).floor().min(3.0),
    );
    if y >= top - 1 {
        // Cap course: a little wider, smooth stone.
        return stadium(d, v, w_top + 2.0, l_top + 2.0).then(|| b(SMOOTH_STONE));
    }
    if !stadium(d, v, w, l) {
        return None;
    }
    let course = (top - y) % 5 == 0;
    Some(b(if course { ANDESITE } else { STONE_BRICKS }))
}

/// Danube spans: through truss with polygonal top chord, floor plate, ballast and rails.
fn danube(sigma: f64, v: f64, y: i32) -> Option<Part> {
    let k = sigma / PANEL;
    let i = k.floor();
    let node = i * PANEL;
    let (s0, s1) = (node, node + PANEL);
    let (h0, h1) = (lerp_top(s0), lerp_top(s1));
    let yt = f64::from(DECK) + lerp_top(sigma);
    let yy = f64::from(y);
    let on_plane = (v.abs() - TRUSS_V).abs() <= 0.6;
    // Floor plate and the girder box under the deck.
    if y == DECK - 1 && v.abs() <= 3.9 {
        return Some(steel());
    }
    if y == DECK && v.abs() <= 2.8 {
        return Some(b(GRAVEL));
    }
    if y == DECK + 1 && ((v.abs() - 0.72).abs() <= 0.55) {
        return Some(Part::Slab(SMOOTH_STONE_SLAB, false));
    }
    if on_plane {
        // Bottom chord (girder, 5 rows) and top chord (2 rows).
        if (DECK - 3..=DECK + 1).contains(&y) {
            return Some(steel());
        }
        if yy >= yt - 1.0 && yy <= yt + 0.4 {
            return Some(steel());
        }
        if yy > f64::from(DECK + 1) && yy < yt - 1.0 {
            // Verticals at the nodes (double at the piers), Warren diagonals between them.
            let near = (sigma - s0).abs().min((sigma - s1).abs());
            let at_pier = PIERS.iter().any(|p| (sigma - p).abs() <= 1.6);
            if near <= if at_pier { 1.0 } else { 0.55 } {
                return Some(steel());
            }
            let rising = (i as i64) % 2 == 0;
            // Diagonal from the bottom of one node to the top of the other.
            let bot = f64::from(DECK + 2);
            let (top0, top1) = (f64::from(DECK) + h0 - 2.0, f64::from(DECK) + h1 - 2.0);
            let t = (sigma - s0) / PANEL;
            let (from, to) = if rising { (bot, top1) } else { (top0, bot) };
            let line = from + (to - from) * t;
            let slope = (to - from) / PANEL;
            if (yy - line).abs() <= 0.5 * (1.0 + slope * slope).sqrt() {
                return Some(steel());
            }
        }
        return None;
    }
    if v.abs() < TRUSS_V {
        // Sway struts across the top at every node, lateral X in the top plane.
        if (yy >= yt - 1.0 && yy <= yt + 0.4) || (yy == (yt - 2.0).round()) {
            let near = (sigma - s0).abs().min((sigma - s1).abs());
            if near <= 0.55 && yy >= yt - 1.0 {
                return Some(steel());
            }
            // Lateral diagonal (bottom row of the top chord level).
            if yy >= yt - 1.0 {
                let t = (sigma - s0) / PANEL;
                let vd = if (i as i64) % 2 == 0 {
                    -TRUSS_V + 2.0 * TRUSS_V * t
                } else {
                    TRUSS_V - 2.0 * TRUSS_V * t
                };
                let m = 2.0 * TRUSS_V / PANEL;
                if (v - vd).abs() <= 0.5 * (1.0 + m * m).sqrt() {
                    return Some(steel());
                }
            }
        }
    }
    None
}

/// Viaduct: parallel-chord Warren truss spans between stone piers.
fn viaduct(sigma: f64, v: f64, y: i32) -> Option<Part> {
    let span = VIA_LEN / f64::from(VIA_SPANS);
    let panel = span / f64::from(VIA_PANELS);
    let u = sigma.rem_euclid(span);
    let i = (u / panel).floor();
    let (s0, s1) = (i * panel, (i + 1.0) * panel);
    let yy = f64::from(y);
    let dy = y - DECK;
    if y == DECK - 1 && v.abs() <= 3.9 {
        return Some(steel());
    }
    if y == DECK && v.abs() <= 2.8 {
        return Some(b(GRAVEL));
    }
    if y == DECK + 1 && ((v.abs() - 0.72).abs() <= 0.55) {
        return Some(Part::Slab(SMOOTH_STONE_SLAB, false));
    }
    if (v.abs() - TRUSS_V).abs() <= 0.6 {
        if (-3..=1).contains(&dy) || dy == VIA_DEPTH || dy == VIA_DEPTH - 1 {
            return Some(steel());
        }
        if dy > 1 && dy < VIA_DEPTH - 1 {
            if (u - s0).abs().min((u - s1).abs()) <= 0.55 {
                return Some(steel());
            }
            let rising = (i as i64) % 2 == 0;
            let t = (u - s0) / panel;
            let (lo, hi) = (f64::from(DECK + 2), f64::from(DECK + VIA_DEPTH - 2));
            let line = if rising {
                lo + (hi - lo) * t
            } else {
                hi - (hi - lo) * t
            };
            let slope = (hi - lo) / panel;
            if (yy - line).abs() <= 0.5 * (1.0 + slope * slope).sqrt() {
                return Some(steel());
            }
        }
        return None;
    }
    if v.abs() < TRUSS_V
        && (dy == VIA_DEPTH - 1 || dy == VIA_DEPTH)
        && (u - s0).abs().min((u - s1).abs()) <= 0.55
    {
        return Some(steel());
    }
    None
}

/// Stone tower flanking the track at the Cernavoda end with a bronze dorobant on top (est.).
fn portal(s: f64, v: f64, y: i32) -> Option<Part> {
    const S0: f64 = 743.0; // centre along the bridge
    const V0: f64 = 7.5; // centre across
    let (d, e) = (s - S0, v.abs() - V0);
    let top = DECK + 9;
    if y < GROUND_Y || y > top + 14 {
        return None;
    }
    if y <= top {
        // Tower 6 x 5, a plinth ring at the deck and a corbelled crown with a notched parapet.
        let (hw, hv) = if y >= top - 1 || y == DECK + 1 {
            (3.5, 3.0)
        } else {
            (3.0, 2.5)
        };
        if d.abs() <= hw && e.abs() <= hv {
            let course = (y - DECK) % 4 == 0 || y == top - 1;
            if y == top && (((d + 3.5).floor() as i32 + (e + 3.0).floor() as i32) % 2 != 0) {
                return None;
            }
            return Some(b(if course { ANDESITE } else { STONE_BRICKS }));
        }
        return None;
    }
    // Pedestal then statue (dark bronze): legs, coat, head, rifle on the shoulder.
    let k = y - top;
    let (a, c) = (d.abs(), e.abs());
    match k {
        1..=3 if a <= 1.5 && c <= 1.5 => Some(b(if k == 1 { ANDESITE } else { STONE_BRICKS })),
        4..=5 if a <= 0.6 && c <= 1.0 => Some(b(POLISHED_BLACKSTONE)),
        6..=8 if a <= 0.9 && c <= 1.0 => Some(b(POLISHED_BLACKSTONE)),
        9 if a <= 0.6 && c <= 0.6 => Some(b(POLISHED_BLACKSTONE)),
        6..=11 if (d - 1.3).abs() <= 0.5 && c <= 0.6 => Some(b(POLISHED_BLACKSTONE)),
        _ => None,
    }
}

/// Block of the model at bridge coordinates (`s`, `v`, layer `y`).
fn sample(s: f64, v: f64, y: i32) -> Option<Part> {
    let sigma = s - S_W;
    let mut out = None;
    if (0.0..750.0).contains(&sigma) {
        out = danube(sigma, v, y);
    } else if sigma < 0.0 && s >= -VIA_LEN {
        out = viaduct(s - (-VIA_LEN), v, y).or(out);
    }
    if out.is_none() {
        out = portal(s, v, y);
    }
    if out.is_none() {
        // Piers of the Danube spans (stone, 8 x 15 m at the top, widening down) and of the viaduct (5 x 10 m).
        for p in PIERS {
            let d = sigma - p;
            if d.abs() < 10.0 {
                out = pier(d, v, y, 8.0, 15.0);
                if out.is_some() {
                    break;
                }
            }
        }
        if out.is_none() && sigma < 0.0 && s >= -VIA_LEN - 3.0 {
            let span = VIA_LEN / f64::from(VIA_SPANS);
            let u = (s + VIA_LEN).rem_euclid(span);
            let d = if u > span / 2.0 { u - span } else { u };
            out = pier(d, v, y, 5.0, 10.0);
        }
    }
    out
}

/// Fills the corner-only contacts the bearing leaves between diagonal neighbours so every part stays face-connected.
fn mend(g: &mut Grid) {
    let cells: Vec<_> = g.cells.iter().map(|(&k, &p)| (k, p)).collect();
    for ((x, y, z), p) in cells {
        for (a, c) in [(1, 0), (0, 1), (1, 1)] {
            for sgn in [-1, 1] {
                let (d1, d2) = match (a, c) {
                    (1, 0) => ((1, 0, 0), (0, sgn, 0)),
                    (0, 1) => ((0, 1, 0), (0, 0, sgn)),
                    _ => ((1, 0, 0), (0, 0, sgn)),
                };
                let (u, v) = (
                    (x + d1.0, y + d1.1, z + d1.2),
                    (x + d2.0, y + d2.1, z + d2.2),
                );
                let diag = (x + d1.0 + d2.0, y + d1.1 + d2.1, z + d1.2 + d2.2);
                if g.get(diag.0, diag.1, diag.2).is_some()
                    && g.get(u.0, u.1, u.2).is_none()
                    && g.get(v.0, v.1, v.2).is_none()
                {
                    g.set(v.0, v.1, v.2, p);
                }
            }
        }
    }
}

/// Joins floating pieces to the rest: each piece reaches along a short straight run of cells to the nearest grounded block.
fn attach(g: &mut Grid) {
    use std::collections::{HashMap, HashSet, VecDeque};
    const N6: [(i32, i32, i32); 6] = [
        (1, 0, 0),
        (-1, 0, 0),
        (0, 1, 0),
        (0, -1, 0),
        (0, 0, 1),
        (0, 0, -1),
    ];
    for _ in 0..6 {
        let mut ground: HashSet<(i32, i32, i32)> = g
            .cells
            .keys()
            .filter(|k| k.1 <= GROUND_Y)
            .copied()
            .collect();
        let mut q: VecDeque<_> = ground.iter().copied().collect();
        while let Some((x, y, z)) = q.pop_front() {
            for (a, c, d) in N6 {
                let n = (x + a, y + c, z + d);
                if g.cells.contains_key(&n) && ground.insert(n) {
                    q.push_back(n);
                }
            }
        }
        let mut comp: HashMap<(i32, i32, i32), usize> = HashMap::new();
        let mut comps: Vec<Vec<(i32, i32, i32)>> = Vec::new();
        for &k in g.cells.keys() {
            if ground.contains(&k) || comp.contains_key(&k) {
                continue;
            }
            let id = comps.len();
            let mut cells = vec![k];
            comp.insert(k, id);
            let mut i = 0;
            while i < cells.len() {
                let (x, y, z) = cells[i];
                i += 1;
                for (a, c, d) in N6 {
                    let n = (x + a, y + c, z + d);
                    if g.cells.contains_key(&n)
                        && !ground.contains(&n)
                        && comp.insert(n, id).is_none()
                    {
                        cells.push(n);
                    }
                }
            }
            comps.push(cells);
        }
        if comps.is_empty() {
            return;
        }
        for cells in comps {
            #[allow(clippy::type_complexity)]
            let mut best: Option<(i32, Vec<(i32, i32, i32)>, Part)> = None;
            for &(x, y, z) in &cells {
                for (a, c, d) in N6 {
                    for len in 1..=14 {
                        let end = (x + a * (len + 1), y + c * (len + 1), z + d * (len + 1));
                        if ground.contains(&end) {
                            if best.as_ref().is_none_or(|b| len < b.0) {
                                let run = (1..=len)
                                    .map(|i| (x + a * i, y + c * i, z + d * i))
                                    .collect();
                                best = Some((len, run, g.cells[&(x, y, z)]));
                            }
                            break;
                        }
                        if g.cells
                            .contains_key(&(x + a * len, y + c * len, z + d * len))
                        {
                            break;
                        }
                    }
                }
            }
            if let Some((_, run, p)) = best {
                for (x, y, z) in run {
                    g.set(x, y, z, p);
                }
            }
        }
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    let a = BEARING_DEG.to_radians();
    let (c, sn) = (a.cos(), a.sin());
    let (ax, az) = (ANCHOR_X as i32, ANCHOR_Z as i32);
    let top = DECK + 33;
    for x in 0..NX {
        let dx = f64::from(x - ax);
        let z_lo = (((-V_MAX - 1.0) + dx * sn) / c).floor() as i32 + az;
        let z_hi = (((V_MAX + 1.0) + dx * sn) / c).ceil() as i32 + az;
        for z in z_lo.max(0)..=z_hi.min(NZ - 1) {
            let dz = f64::from(z - az);
            let s = S_ANCHOR + dx * c + dz * sn;
            let v = -dx * sn + dz * c;
            if s < S_MIN || s > S_MAX || v.abs() > V_MAX {
                continue;
            }
            for y in GROUND_Y..=top {
                if let Some(p) = sample(s, v, y) {
                    g.set(x, y, z, p);
                }
            }
        }
    }
    mend(&mut g);
    attach(&mut g);
    finish(&g)
}
