//! People's Salvation Cathedral (Catedrala Mantuirii Neamului, Bucharest, Q1428093) at one block per
//! metre, x east, y up, z south.
//!
//! Romanian neo-Byzantine church of white Vratsa limestone under Tecu Gold (brass) roofs and gilded
//! domes, modelled with the real tall, slender proportions: a central tower (square base with mansard,
//! round drum with tall arched windows, belvedere deck, upper drum, a gold dome, lantern and cross),
//! four slender domed turrets round it, a west front with two flanking domed towers and the bell tower
//! (square shaft, round belfry, gold onion dome), the west portals under a gold mosaic arch with the
//! tall Ascension window, and a long nave with side apses and a large east apse, on a stepped podium.
//! Roofs and domes are full gold blocks (smooth profiles of revolution, no stairs, so turning is clean).
//!
//! Dimensions and sources:
//! - length 126 m, width 67.7 m at the apses, 127 m high from the zero level to the lantern top (the
//!   Patriarchate's page <https://catedrala-nationala.ro/conceptul-catedralei/>); 149 m from the
//!   foundation. en.wikipedia "People's Salvation Cathedral": 126.1 m (140.7 m with stairs) long,
//!   67.7 m wide, dome 120.3 m, lantern top 126.3 m, belvedere 97.8 m, bell tower 86.8 m without its
//!   cross, 133 m with the 7 m cross installed 8 April 2025, six towers round the dome plus the bell
//!   tower, main-window glass 11.45 m x 1.35 m, Ascension window 5.5 m x 15 m at the entrance, Tecu
//!   Gold roof. Decision: the model includes the 7 m cross, so the top is 133 m above the floor
//!   (the 127 m of the Patriarchate is the lantern top, 126.3 m here). Wikidata 120 m = the dome.
//! - catedrala-nationala.ro (towers' heights not given there), OSM building:parts and a review of renders
//!   ("too squat") set the tall drum (72-96 m, 26 m across), upper drum (to 108 m, 21.6 m across),
//!   turret domes at 80 m and flanking-tower domes at 76 m, bell tower shaft 44-65 m, belfry to 76 m.
//!
//! The plan follows the OSM outline of way 232332568 (120.8 m long) and its building:parts, built
//! square and then turned onto the outline's 4.8 degree bearing with `kit::turn`.

use super::kit::*;

/// Point on the ground the model anchor is pinned to: the centre of the crossing.
pub const LAT: f64 = 44.425920;
pub const LON: f64 = 26.082474;
/// OSM elements the model replaces besides those tagged `wikidata=Q1428093`: the building:parts.
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 1282747246),
    ("way", 1282747252),
    ("way", 1282747254),
    ("way", 1282747251),
    ("way", 1282747253),
    ("way", 1282747249),
    ("way", 1282747250),
    ("way", 1283287485),
    ("way", 1283287488),
    ("way", 1283287483),
    ("way", 1283287484),
    ("way", 1282747248),
    ("way", 1282747247),
    ("way", 1283287487),
    ("way", 1283287486),
    ("way", 1283287482),
    ("way", 1283287480),
    ("way", 1282747245),
    ("way", 1282739666),
    ("way", 1283287481),
    ("way", 1282739667),
    ("way", 1283287489),
];
/// Model XZ that lands on (`LAT`, `LON`).
pub const ANCHOR_X: f64 = 77.0;
pub const ANCHOR_Z: f64 = 37.0;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 0;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 77.0;
pub const SUPPRESS_HALF_Z: f64 = 42.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 95;
pub const HEIGHT: i32 = 134;

/// Bearing of the long axis (altar east), degrees clockwise from east seen from above.
const BEARING: f64 = 4.8;
/// Local frame: u east along the nave, w south across it, origin at the crossing; cell (x, z) covers
/// u in [x - OFF_U, x - OFF_U + 1).
const OFF_U: i32 = 78;
const OFF_W: i32 = 40;
const NX: usize = 128;
const NZ: usize = 82;
const NY: usize = 142;
/// Layer of the floor (zero level); layer 0 is the plinth step.
const Y0: i32 = 1;

/// Outline of the building (OSM way 232332568) in the local frame, metres (u, w).
const OUTLINE: &[(f64, f64)] = &[
    (-74.4, -16.5),
    (-74.5, 15.6),
    (-65.2, 15.6),
    (-65.2, 26.2),
    (-62.2, 29.2),
    (-50.7, 29.2),
    (-47.4, 26.2),
    (-47.4, 22.4),
    (-26.7, 22.5),
    (-26.7, 27.3),
    (-25.1, 29.4),
    (-9.7, 29.4),
    (-8.8, 31.0),
    (-7.2, 32.8),
    (-5.5, 34.2),
    (-3.8, 35.0),
    (-1.4, 35.6),
    (1.6, 35.6),
    (4.6, 34.6),
    (6.8, 33.1),
    (8.3, 31.5),
    (8.8, 30.8),
    (9.7, 29.5),
    (25.2, 29.5),
    (27.5, 26.6),
    (27.5, 18.4),
    (30.8, 18.1),
    (34.0, 17.2),
    (38.2, 14.9),
    (41.4, 12.1),
    (43.8, 8.8),
    (45.8, 4.2),
    (46.3, 0.0),
    (45.9, -4.6),
    (44.2, -9.4),
    (40.9, -14.0),
    (40.1, -14.6),
    (36.4, -17.3),
    (31.6, -19.1),
    (27.3, -19.7),
    (27.3, -26.6),
    (24.6, -29.6),
    (9.5, -29.6),
    (8.4, -31.4),
    (6.6, -33.3),
    (3.6, -34.8),
    (0.3, -35.4),
    (-3.5, -34.6),
    (-6.0, -33.3),
    (-8.5, -31.1),
    (-9.8, -29.8),
    (-23.4, -29.7),
    (-26.2, -27.4),
    (-26.2, -21.6),
    (-47.7, -21.7),
    (-47.8, -26.9),
    (-50.4, -29.7),
    (-62.8, -29.8),
    (-65.1, -27.3),
    (-65.1, -16.5),
];

// Material ids of the volume.
const WALL: u8 = 1;
const ROOF: u8 = 2;
const GOLD: u8 = 3;
const STEP: u8 = 4;
const TRIM: u8 = 6;

/// Relief of one wall zone, laid on the exposed faces of its cells.
#[derive(Clone, Copy)]
struct Style {
    /// Radial wall around this centre (u, w) with nominal radius `r`; flat wall when `None`.
    center: Option<(f64, f64)>,
    r: f64,
    /// Bay pitch (m) along the wall.
    pitch: f64,
    /// Window band (m above the floor) and window width.
    win: (f64, f64),
    win_w: f64,
    /// A second, tinted window band (belfries, tower arcades) and its width.
    win2: (f64, f64),
    win2_w: f64,
    /// Pilaster band, protruding on flat walls.
    pilaster: (f64, f64),
    /// Top of the wall: a cornice is drawn just under it (negative = none).
    cornice: f64,
    /// Height of the stone base band.
    base: f64,
}

const NO_STYLE: Style = Style {
    center: None,
    r: 0.0,
    pitch: 6.0,
    win: (0.0, 0.0),
    win_w: 0.0,
    win2: (0.0, 0.0),
    win2_w: 0.0,
    pilaster: (0.0, 0.0),
    cornice: -1.0,
    base: 0.0,
};

const Z_BODY: u8 = 1;
const Z_APSE_E: u8 = 2;
const Z_APSE_N: u8 = 3;
const Z_APSE_S: u8 = 4;
const Z_TOWER: u8 = 5;
const Z_BELL: u8 = 6;
const Z_CENTRAL: u8 = 7;
/// 8..=11, one per crossing turret.
const Z_TURRET: u8 = 8;
/// 12..=13, drums of the west towers.
const Z_WTOWER: u8 = 12;
const Z_DRUM: u8 = 14;
const Z_DRUM_A: u8 = 16;
/// Square shaft and round belfry of the bell tower.
const Z_BSHAFT: u8 = 18;
const Z_BELFRY: u8 = 19;

/// Crossing turrets and west tower drums (u, w).
const TURRETS: [(f64, f64); 4] = [(-17.0, -23.3), (17.0, -23.3), (-17.0, 23.3), (17.0, 23.3)];
const WTOWERS: [(f64, f64); 2] = [(-56.4, -21.6), (-56.4, 21.6)];

fn style(zone: u8) -> Style {
    let mut s = NO_STYLE;
    let body = |s: &mut Style| {
        s.win = (11.0, 38.0);
        s.win_w = 3.0;
        s.pilaster = (6.0, 46.0);
        s.cornice = 52.0;
        s.base = 5.0;
    };
    match zone {
        Z_BODY => {
            s.pitch = 7.0;
            body(&mut s);
        }
        Z_APSE_E => {
            s.center = Some((27.5, 0.0));
            s.r = 17.0;
            body(&mut s);
        }
        Z_APSE_N | Z_APSE_S => {
            let sg = if zone == Z_APSE_N { 1.0 } else { -1.0 };
            s.center = Some((0.0, sg * 27.5));
            s.r = 8.5;
            body(&mut s);
        }
        Z_TOWER => {
            s.pitch = 5.0;
            s.win = (10.0, 30.0);
            s.win_w = 2.0;
            s.win2 = (33.0, 43.0);
            s.win2_w = 2.0;
            s.pilaster = (6.0, 44.0);
            s.cornice = 48.0;
            s.base = 5.0;
        }
        Z_BELL => {
            s.pitch = 6.0;
            s.pilaster = (6.0, 40.0);
            s.cornice = 44.0;
            s.base = 5.0;
        }
        Z_BSHAFT => {
            s.pitch = 5.0;
            s.win = (50.0, 60.0);
            s.win_w = 2.0;
            s.pilaster = (44.0, 61.0);
            s.cornice = 64.0;
        }
        Z_BELFRY => {
            s.center = Some((-60.5, 0.0));
            s.r = 8.5;
            s.pitch = 4.3;
            s.win = (66.0, 74.0);
            s.win_w = 2.0;
            s.cornice = 76.0;
        }
        Z_CENTRAL => {
            s.pitch = 6.0;
            s.win = (53.0, 57.0);
            s.win_w = 2.0;
            s.pilaster = (52.0, 56.0);
            s.cornice = 58.0;
        }
        Z_TURRET..=11 => {
            s.center = Some(TURRETS[usize::from(zone - Z_TURRET)]);
            s.r = 4.05;
            s.pitch = 3.2;
            s.win = (57.0, 69.0);
            s.win_w = 1.2;
            s.cornice = 72.0;
        }
        Z_WTOWER | 13 => {
            s.center = Some(WTOWERS[usize::from(zone - Z_WTOWER)]);
            s.r = 5.75;
            s.pitch = 4.5;
            s.win = (53.0, 64.0);
            s.win_w = 1.5;
            s.cornice = 66.0;
        }
        Z_DRUM => {
            s.center = Some((0.0, 0.0));
            s.r = 13.0;
            s.pitch = 5.4;
            s.win = (77.0, 94.0);
            s.win_w = 3.0;
            s.cornice = 96.0;
        }
        Z_DRUM_A => {
            s.center = Some((0.0, 0.0));
            s.r = 10.8;
            s.pitch = 4.2;
            s.win = (99.0, 107.0);
            s.win_w = 2.0;
            s.cornice = 108.0;
        }
        _ => {}
    }
    s
}

/// The dense working volume: a material and a style zone per cell.
struct Vol {
    mat: Vec<u8>,
    zone: Vec<u8>,
}

impl Vol {
    fn new() -> Vol {
        Vol {
            mat: vec![0; NX * NY * NZ],
            zone: vec![0; NX * NY * NZ],
        }
    }

    fn idx(x: i32, y: i32, z: i32) -> Option<usize> {
        if x < 0 || y < 0 || z < 0 || x >= NX as i32 || y >= NY as i32 || z >= NZ as i32 {
            None
        } else {
            Some((y as usize * NZ + z as usize) * NX + x as usize)
        }
    }

    fn put(&mut self, x: i32, y: i32, z: i32, m: u8, zone: u8) {
        if let Some(i) = Vol::idx(x, y, z) {
            self.mat[i] = m;
            self.zone[i] = zone;
        }
    }

    fn get(&self, x: i32, y: i32, z: i32) -> u8 {
        Vol::idx(x, y, z).map_or(0, |i| self.mat[i])
    }

    fn zone(&self, x: i32, y: i32, z: i32) -> u8 {
        Vol::idx(x, y, z).map_or(0, |i| self.zone[i])
    }

    /// Whether the cell is a full block of the volume (not empty, not a roof slab).
    fn solid(&self, x: i32, y: i32, z: i32) -> bool {
        self.get(x, y, z) != 0
    }
}

/// Model-frame centre of cell column x / z, metres from the crossing.
fn cu(x: i32) -> f64 {
    f64::from(x) + 0.5 - f64::from(OFF_U)
}

fn cw(z: i32) -> f64 {
    f64::from(z) + 0.5 - f64::from(OFF_W)
}

/// Layer of height `h` m above the floor.
fn ly(h: f64) -> i32 {
    Y0 + h.round() as i32
}

fn inside(poly: &[(f64, f64)], u: f64, w: f64) -> bool {
    let mut c = false;
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        if (a.1 > w) != (b.1 > w) && u < (b.0 - a.0) * (w - a.1) / (b.1 - a.1) + a.0 {
            c = !c;
        }
    }
    c
}

/// Distance from a point to the polygon's edges.
fn edge_dist(poly: &[(f64, f64)], u: f64, w: f64) -> f64 {
    let n = poly.len();
    (0..n)
        .map(|i| {
            let (a, b) = (poly[i], poly[(i + 1) % n]);
            let (dx, dz) = (b.0 - a.0, b.1 - a.1);
            let t = (((u - a.0) * dx + (w - a.1) * dz) / (dx * dx + dz * dz)).clamp(0.0, 1.0);
            (u - a.0 - t * dx).hypot(w - a.1 - t * dz)
        })
        .fold(f64::MAX, f64::min)
}

/// Fills the layers `h0..h1` (m above the floor) of every column whose centre passes `pred`.
fn fill_cols(v: &mut Vol, h0: f64, h1: f64, m: u8, zone: u8, pred: impl Fn(f64, f64) -> bool) {
    for z in 0..NZ as i32 {
        for x in 0..NX as i32 {
            if pred(cu(x), cw(z)) {
                for y in ly(h0)..ly(h1) {
                    v.put(x, y, z, m, zone);
                }
            }
        }
    }
}

fn cylinder(v: &mut Vol, c: (f64, f64), r: f64, h0: f64, h1: f64, m: u8, zone: u8) {
    fill_cols(v, h0, h1, m, zone, |u, w| (u - c.0).hypot(w - c.1) <= r);
}

/// A solid of revolution of full gold blocks: radius `prof(t)` for t = 0..1 over the layers `h0..h1`.
fn revolve(v: &mut Vol, c: (f64, f64), h0: f64, h1: f64, prof: impl Fn(f64) -> f64) {
    let (y0, y1) = (ly(h0), ly(h1));
    for y in y0..y1 {
        let t = (f64::from(y - y0) + 0.5) / f64::from(y1 - y0);
        let r = prof(t);
        for z in 0..NZ as i32 {
            for x in 0..NX as i32 {
                if (cu(x) - c.0).hypot(cw(z) - c.1) <= r {
                    v.put(x, y, z, GOLD, 0);
                }
            }
        }
    }
}

fn hemi(t: f64) -> f64 {
    (1.0 - t * t).max(0.0).sqrt()
}

/// A stilted dome profile: a rounded shoulder, a taller-than-round crown.
fn dome(t: f64) -> f64 {
    (1.0 - t.powf(2.4)).max(0.0).sqrt()
}

/// An onion dome: slight bulge over the drum, then a tapering crown.
fn onion(t: f64) -> f64 {
    (0.95 + 0.1 * (std::f64::consts::PI * t.powf(0.6)).sin()) * (1.0 - t.powf(1.8)).max(0.0).sqrt()
}

/// The stepped plinth, the white walls of the body with their roofs, and the west front masses.
fn body(v: &mut Vol) {
    for z in 0..NZ as i32 {
        for x in 0..NX as i32 {
            let (u, w) = (cu(x), cw(z));
            if !inside(OUTLINE, u, w) {
                continue;
            }
            v.put(x, 0, z, STEP, 0);
            let d = edge_dist(OUTLINE, u, w);
            if d < 2.0 {
                continue;
            }
            let (top, zone) = column(u, w);
            let yt = top.floor() as i32;
            let roofed = d >= 3.0 && zone != Z_BELL && zone != Z_TOWER;
            for y in Y0..Y0 + yt {
                let m = if roofed && y >= Y0 + yt - 2 {
                    ROOF
                } else {
                    WALL
                };
                v.put(x, y, z, m, zone);
            }
        }
    }
}

/// Wall top height (m above the floor, with the roof slope) and style zone of the column at (u, w).
fn column(u: f64, w: f64) -> (f64, u8) {
    if u < -48.6 {
        return if w.abs() <= 14.0 {
            (44.0, Z_BELL)
        } else {
            (48.0, Z_TOWER)
        };
    }
    if u > 27.5 {
        let r = (u - 27.5).hypot(w);
        return (52.0 + 8.0 * hemi(r / 17.0), Z_APSE_E);
    }
    let mut top: f64 = 52.0;
    if w.abs() <= 17.5 {
        top = top.max(52.0 + (17.5 - w.abs()) * 0.617);
    }
    let mut zone = Z_BODY;
    if u.abs() <= 9.8 {
        top = top.max(52.0 + (9.8 - u.abs()) * 1.1);
        if w > 27.0 {
            zone = Z_APSE_N;
        } else if w < -27.0 {
            zone = Z_APSE_S;
        }
    }
    (top, zone)
}

/// The square block under the central tower with its mansard, and the four crossing turrets.
fn crossing(v: &mut Vol) {
    // Walls to 58 m, then the mansard slope in to a 14.5 m half-width deck at 68 m.
    for y in ly(52.0)..ly(68.0) {
        let h = f64::from(y - Y0) + 0.5;
        let hw = if h < 58.0 {
            18.9
        } else {
            18.9 - 4.4 * (h - 58.0) / 10.0
        };
        let (m, zone) = if h < 58.0 {
            (WALL, Z_CENTRAL)
        } else {
            (ROOF, 0)
        };
        for z in 0..NZ as i32 {
            for x in 0..NX as i32 {
                if cu(x).abs() <= hw && cw(z).abs() <= hw {
                    v.put(x, y, z, m, zone);
                }
            }
        }
    }
    // Slender turrets: tall arcaded shaft, cornice, gilded dome, lantern.
    for (i, &c) in TURRETS.iter().enumerate() {
        cylinder(v, c, 4.05, 52.0, 72.0, WALL, Z_TURRET + i as u8);
        cylinder(v, c, 4.7, 72.0, 73.0, TRIM, 0);
        revolve(v, c, 73.0, 80.0, |t| 4.5 * dome(t));
        cylinder(v, c, 1.5, 80.0, 83.0, GOLD, 0);
    }
}

/// The central tower: round base, tall arched drum, belvedere, upper drum, the gilded dome and lantern.
fn tower(v: &mut Vol) {
    let c = (0.0, 0.0);
    cylinder(v, c, 15.0, 68.0, 72.0, TRIM, 0);
    cylinder(v, c, 13.0, 72.0, 96.0, WALL, Z_DRUM);
    // Belvedere deck with its cornice.
    cylinder(v, c, 14.4, 96.0, 98.0, TRIM, 0);
    cylinder(v, c, 10.8, 98.0, 108.0, WALL, Z_DRUM_A);
    cylinder(v, c, 11.6, 108.0, 109.0, TRIM, 0);
    revolve(v, c, 109.0, 121.0, |t| 11.3 * dome(t));
    // Neck, lantern drum and its small dome (126.3 m).
    cylinder(v, c, 3.0, 120.0, 122.0, GOLD, 0);
    cylinder(v, c, 2.4, 122.0, 125.0, GOLD, 0);
    revolve(v, c, 125.0, 126.5, |t| 2.7 * dome(t));
}

/// The west front: tower drums with domes over the flanking towers, the slender bell tower.
fn west(v: &mut Vol) {
    for (i, &c) in WTOWERS.iter().enumerate() {
        cylinder(v, c, 5.75, 48.0, 66.0, WALL, Z_WTOWER + i as u8);
        cylinder(v, c, 6.3, 66.0, 67.0, TRIM, 0);
        revolve(v, c, 67.0, 76.0, |t| 6.0 * dome(t));
        cylinder(v, c, 1.0, 76.0, 79.0, GOLD, 0);
    }
    // Bell tower: square shaft over the west block, cornice deck, round belfry, onion dome, lantern.
    let bc = (-60.5, 0.0);
    fill_cols(v, 44.0, 64.0, WALL, Z_BSHAFT, |u, w| {
        (u - bc.0).abs() <= 10.0 && w.abs() <= 10.0
    });
    fill_cols(v, 64.0, 65.0, TRIM, 0, |u, w| {
        (u - bc.0).abs() <= 10.8 && w.abs() <= 10.8
    });
    cylinder(v, bc, 8.5, 65.0, 75.0, WALL, Z_BELFRY);
    cylinder(v, bc, 9.3, 75.0, 76.0, TRIM, 0);
    revolve(v, bc, 76.0, 83.0, |t| 9.0 * onion(t));
    cylinder(v, bc, 1.8, 82.0, 87.0, GOLD, 0);
    // Four corner pinnacles on the shaft deck.
    for (du, dw) in [(-9.5, -9.5), (-9.5, 9.5), (9.5, -9.5), (9.5, 9.5)] {
        let c = (bc.0 + du, dw);
        cylinder(v, c, 1.6, 65.0, 68.0, TRIM, 0);
        revolve(v, c, 68.0, 71.0, |t| 1.9 * dome(t));
    }
}

/// Removes the interior: a cell stays when anything two cells away (along an axis) is empty, so
/// walls and roofs are two thick; the floor layers stay.
fn hollow(v: &mut Vol) {
    let keep: Vec<bool> = (0..NX * NY * NZ)
        .map(|i| {
            let (x, rest) = ((i % NX) as i32, i / NX);
            let (z, y) = ((rest % NZ) as i32, (rest / NZ) as i32);
            v.solid(x, y, z)
                && (y <= Y0
                    || [
                        (2, 0, 0),
                        (-2, 0, 0),
                        (0, 2, 0),
                        (0, -2, 0),
                        (0, 0, 2),
                        (0, 0, -2),
                    ]
                    .iter()
                    .any(|&(dx, dy, dz)| !v.solid(x + dx, y + dy, z + dz)))
        })
        .collect();
    let (orig_mat, orig_zone) = (v.mat.clone(), v.zone.clone());
    for (i, k) in keep.iter().enumerate() {
        if !k {
            v.mat[i] = 0;
        }
    }
    // Rings that sat on a removed core (the drum on the trim ledge, the lantern on the dome) touch the
    // rest only diagonally: give every floating cell back the removed cell under it until it is held.
    for _ in 0..16 {
        let mut held = vec![false; v.mat.len()];
        let mut stack: Vec<(i32, i32, i32)> = Vec::new();
        for z in 0..NZ as i32 {
            for x in 0..NX as i32 {
                for y in 0..=Y0 {
                    if v.solid(x, y, z) {
                        held[Vol::idx(x, y, z).unwrap()] = true;
                        stack.push((x, y, z));
                    }
                }
            }
        }
        while let Some((x, y, z)) = stack.pop() {
            for (dx, dy, dz) in [
                (1, 0, 0),
                (-1, 0, 0),
                (0, 1, 0),
                (0, -1, 0),
                (0, 0, 1),
                (0, 0, -1),
            ] {
                if let Some(j) = Vol::idx(x + dx, y + dy, z + dz) {
                    if v.mat[j] != 0 && !held[j] {
                        held[j] = true;
                        stack.push((x + dx, y + dy, z + dz));
                    }
                }
            }
        }
        let mut changed = false;
        for i in 0..v.mat.len() {
            if v.mat[i] != 0 && !held[i] && i >= NX * NZ {
                let j = i - NX * NZ;
                if v.mat[j] == 0 && orig_mat[j] != 0 {
                    v.mat[j] = orig_mat[j];
                    v.zone[j] = orig_zone[j];
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
}

fn mat_part(m: u8) -> Part {
    match m {
        WALL => b(CALCITE),
        ROOF => b(GOLD_BLOCK),
        GOLD => b(GOLD_BLOCK),
        STEP => b(SMOOTH_STONE),
        TRIM => b(QUARTZ_BRICKS),
        _ => b(STONE),
    }
}

/// Relief on every exposed wall face: stone base, pilasters, windows and the cornice.
fn relief(v: &Vol, g: &mut Grid) {
    let mut sets: Vec<((i32, i32, i32), Part, bool)> = Vec::new();
    let mut clears: Vec<(i32, i32, i32)> = Vec::new();
    for y in 0..NY as i32 {
        for z in 0..NZ as i32 {
            for x in 0..NX as i32 {
                let zone = v.zone(x, y, z);
                if v.get(x, y, z) != WALL || zone == 0 {
                    continue;
                }
                let st = style(zone);
                let h = f64::from(y - Y0) + 0.5;
                let Some(face) = Dir::ALL.into_iter().find(|d| {
                    let (dx, dz) = d.step();
                    !v.solid(x + dx, y, z + dz)
                }) else {
                    continue;
                };
                let (dx, dz) = face.step();
                let (u, w) = (cu(x), cw(z));
                // Position along the wall, in metres.
                let s = match st.center {
                    Some(c) => {
                        let a = (w - c.1).atan2(u - c.0) / std::f64::consts::TAU + 1.0;
                        let n = (std::f64::consts::TAU * st.r / st.pitch).round().max(1.0);
                        (a * n).fract() * st.pitch
                    }
                    None => (if dx == 0 { u } else { w }).rem_euclid(st.pitch),
                };
                // Windows: recessed one cell with glass behind, arched at the top.
                let mut windowed = false;
                for (band, width, glass) in [
                    (st.win, st.win_w, TINTED_GLASS),
                    (st.win2, st.win2_w, TINTED_GLASS),
                ] {
                    if h >= band.0 && h < band.1 && width > 0.0 {
                        let from_top = band.1 - h;
                        let hw = width / 2.0
                            - if from_top < 1.0 {
                                0.9
                            } else if from_top < 2.0 {
                                0.45
                            } else {
                                0.0
                            };
                        if (s - st.pitch / 2.0).abs() < hw.max(0.3)
                            && v.get(x - dx, y, z - dz) == WALL
                        {
                            clears.push((x, y, z));
                            sets.push(((x - dx, y, z - dz), b(glass), false));
                            windowed = true;
                        }
                    }
                }
                if windowed {
                    continue;
                }
                if h < st.base {
                    sets.push(((x, y, z), b(STONE_BRICKS), false));
                    continue;
                }
                // String courses over the base and over the window band.
                if st.win_w > 0.0
                    && ((h > st.base && h < st.base + 1.0)
                        || (h > st.win.1 + 1.5 && h < st.win.1 + 2.5))
                {
                    sets.push(((x, y, z), b(QUARTZ_BRICKS), false));
                }
                // Pilasters between the bays: protruding on flat walls, flush on curves.
                if h >= st.pilaster.0 && h < st.pilaster.1 && s < 1.0 {
                    if st.center.is_none() {
                        sets.push(((x + dx, y, z + dz), b(QUARTZ_PILLAR), true));
                    } else {
                        sets.push(((x, y, z), b(QUARTZ_PILLAR), false));
                    }
                }
                // Cornice: quartz courses with a stair corbel under the roof line.
                if st.cornice > 0.0 && h > st.cornice - 3.0 && h < st.cornice {
                    let part = if h < st.cornice - 2.0 {
                        b(QUARTZ_BRICKS)
                    } else {
                        b(SMOOTH_QUARTZ)
                    };
                    sets.push(((x, y, z), part, false));
                    if st.center.is_none() && h > st.cornice - 1.0 {
                        sets.push((
                            (x + dx, y, z + dz),
                            hung(SMOOTH_QUARTZ_STAIRS, face.back()),
                            true,
                        ));
                    }
                }
            }
        }
    }
    for (x, y, z) in clears {
        g.clear(x, y, z);
    }
    for ((x, y, z), p, only_empty) in sets {
        if !only_empty || g.get(x, y, z).is_none() {
            g.set(x, y, z, p);
        }
    }
}

/// The west front of the bell tower block: three bronze-door portals, the gold mosaic arch over the
/// main one and the tall Ascension window above it.
fn portals(v: &Vol, g: &mut Grid) {
    // West-most wall cell of the row (x, or None when the row is empty).
    let face = |y: i32, z: i32| (0..NX as i32).find(|&x| v.get(x, y, z) == WALL);
    for (c, hw, hh) in [(0.0, 3.0, 14.0), (-9.0, 2.2, 10.0), (9.0, 2.2, 10.0)] {
        for z in 0..NZ as i32 {
            let w = cw(z);
            for y in Y0 + 1..Y0 + 16 {
                let h = f64::from(y - Y0) + 0.5;
                let arch = if hh - h < 2.0 {
                    hw - 1.2 * (2.0 - (hh - h)) / 2.0
                } else {
                    hw
                };
                if h > hh || (w - c).abs() >= arch {
                    continue;
                }
                if let Some(x) = face(y, z) {
                    let door = if h < hh - 3.0 {
                        WAXED_OXIDIZED_COPPER
                    } else {
                        TINTED_GLASS
                    };
                    g.clear(x, y, z);
                    g.set(x + 1, y, z, b(door));
                }
            }
        }
    }
    // Mosaic panel (gold with yellow tesserae) round the 5.5 m x 15 m window.
    for z in 0..NZ as i32 {
        let w = cw(z).abs();
        for y in Y0 + 15..Y0 + 38 {
            let h = f64::from(y - Y0) + 0.5;
            let rise = if h > 35.0 { (h - 35.0) * 1.1 } else { 0.0 };
            if w >= 4.5 - rise || h < 15.0 {
                continue;
            }
            let Some(x) = face(y, z) else { continue };
            let win_top = 33.0;
            let in_win = h >= 18.0
                && h < win_top
                && w < 2.75
                    - if win_top - h < 2.5 {
                        (2.5 - (win_top - h)) * 0.8
                    } else {
                        0.0
                    };
            if in_win {
                g.clear(x, y, z);
                g.set(x + 1, y, z, b(BLUE_STAINED_GLASS));
            } else {
                let tess = (y + z) % 5 == 0;
                g.set(
                    x,
                    y,
                    z,
                    b(if tess { YELLOW_TERRACOTTA } else { GOLD_BLOCK }),
                );
            }
        }
    }
}

/// Crosses: thin gold parts laid straight into the grid.
fn extras(g: &mut Grid) {
    let cell = |u: f64, w: f64| (u.floor() as i32 + OFF_U, w.floor() as i32 + OFF_W);
    // A cross: a shaft `h` layers tall and an arm two thirds up, `wide` for the 2 x 2 main crosses.
    let cross = |g: &mut Grid, u: f64, w: f64, h0: f64, h: i32, wide: bool| {
        let (x, z) = cell(u, w);
        let t = if wide { 2 } else { 1 };
        for y in ly(h0)..ly(h0) + h {
            for dx in 0..t {
                for dz in 0..t {
                    g.set(x + dx, y, z + dz, b(GOLD_BLOCK));
                }
            }
        }
        let ya = ly(h0) + h * 2 / 3;
        for d in -t..=2 * t - 1 {
            g.set(x, ya, z + d, b(GOLD_BLOCK));
        }
    };
    // Main cross: 7 m, installed 2025, on top of the 126.3 m lantern.
    cross(g, -1.0, -1.0, 126.0, 7, true);
    for &(u, w) in &TURRETS {
        cross(g, u - 0.5, w - 0.5, 83.0, 4, false);
    }
    for &(u, w) in &WTOWERS {
        cross(g, u - 0.5, w - 0.5, 79.0, 4, false);
    }
    cross(g, -61.0, -1.0, 86.0, 6, true);
}

pub fn build() -> PalettizedSchematic {
    let mut v = Vol::new();
    body(&mut v);
    crossing(&mut v);
    tower(&mut v);
    west(&mut v);
    hollow(&mut v);
    let mut g = Grid::default();
    for (i, &m) in v.mat.iter().enumerate() {
        if m != 0 {
            let (x, rest) = ((i % NX) as i32, i / NX);
            g.set(x, (rest / NZ) as i32, (rest % NZ) as i32, mat_part(m));
        }
    }
    relief(&v, &mut g);
    portals(&v, &mut g);
    extras(&mut g);
    let (g, anchor) = turn(&g, BEARING, (f64::from(OFF_U), f64::from(OFF_W)));
    eprintln!(
        "SC anchor {:?} cells {} top {}",
        anchor,
        g.cells.len(),
        g.cells.keys().map(|c| c.1).max().unwrap_or(0)
    );
    finish(&g)
}
