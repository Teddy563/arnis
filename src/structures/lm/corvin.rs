//! Castelul Corvinilor / Corvin Castle (Hunedoara, Q126576) at one block per metre, x east, y up, z south.
//!
//! Plan: the OSM outline of the castle (way 1327914056, 4200 m2) and the named OSM wings and towers inside it,
//! rasterised straight from their metre coordinates (the model is north-up, so no turning). Dimensions: the castle
//! is about 120 m long north-south and up to 50 m wide on a ~7000 m2 rock above the Zlasti stream (ro.wikipedia
//! "Castelul Corvinilor"; en.wikipedia "Corvin Castle"); the footprint comes from OSM. Heights are estimates from
//! photographs: towers 19-24 m to the eaves with 12-20 m needle roofs (Neboisa the tallest), wings 11-14 m.
//!
//! Parts: rock base (6 layers, rough stone), curtain wall with merlons around the courtyard, the Knights' Hall wing
//! with buttresses, the Neboisa tower and its gallery, round Buzdugan (red/white), Tobosarilor, White (Regal),
//! Capistrano and Singuratic towers, the Matia, Bethlen, administrative, neo-Gothic and east wings, the chapel, the
//! gate tower. Needle-sharp cone/pyramid roofs on the towers and steep gables on the wings in plain red tile (glazed patterns unverified, left out), windows as dark glass, a gate opening
//! where the wooden bridge arrives (the wooden footway bridge, OSM way 23984319, ends at the outline corner (-4.8, -51.8) and is drawn by the generator).

use super::kit::*;
use std::collections::HashMap;

/// Point on the ground the model anchor is pinned to (the OSM site point; model metres are measured from it).
pub const LAT: f64 = 45.749100;
pub const LON: f64 = 22.888300;
/// OSM elements the model replaces besides those tagged `wikidata=Q126576`: the named wings and towers.
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 253868802),
    ("way", 253875243),
    ("way", 253875244),
    ("way", 253875245),
    ("way", 253876966),
    ("way", 253876968),
    ("way", 253876969),
    ("way", 253876970),
    ("way", 253876971),
    ("way", 253889752),
    ("way", 253889753),
    ("way", 253889754),
    ("way", 253898597),
    ("way", 253898598),
    ("way", 253898599),
    ("way", 253898600),
    ("way", 253898601),
    ("way", 253898603),
];
/// Model cell of the site point (metres east/south of it are added to these).
const OFF_X: i32 = 64;
const OFF_Z: i32 = 60;
/// Model XZ that lands on (`LAT`, `LON`).
pub const ANCHOR_X: f64 = OFF_X as f64 - 0.5;
pub const ANCHOR_Z: f64 = OFF_Z as f64 - 0.5;
/// Model layer at ground level (layers below are the rock base, dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 6;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 64.0;
pub const SUPPRESS_HALF_Z: f64 = 58.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - `GROUND_Y`).
pub const REACH_M: i32 = 70;
pub const HEIGHT: i32 = 48;

const G: i32 = GROUND_Y;
type Pt = (f32, f32);

// Outlines in metres east/south of the site point, from OSM.
const OUTLINE: &[Pt] = &[
    (-4.9, -41.4),
    (-21.5, -20.3),
    (-28.4, -17.6),
    (-25.5, -14.4),
    (-21.6, -14.8),
    (-21.7, -12.2),
    (-25.9, -12.6),
    (-26.6, -12.5),
    (-27.3, -12.1),
    (-27.8, -11.3),
    (-27.9, -10.2),
    (-27.6, -9.1),
    (-27.2, -8.1),
    (-26.5, -7.3),
    (-25.7, -6.8),
    (-25.1, -6.5),
    (-24.3, -6.7),
    (-23.8, -7.2),
    (-23.7, -8.2),
    (-23.6, -9.1),
    (-21.3, -9.3),
    (-20.6, -6.3),
    (-20.4, -5.7),
    (-23.1, -3.5),
    (-23.8, -3.8),
    (-24.7, -3.9),
    (-25.5, -3.7),
    (-26.1, -3.2),
    (-26.6, -2.5),
    (-26.9, -1.8),
    (-26.9, -0.9),
    (-26.6, -0.2),
    (-28.1, 1.2),
    (-28.6, 0.5),
    (-51.4, 19.9),
    (-51.8, 23.1),
    (-50.4, 24.6),
    (-57.0, 22.1),
    (-58.2, 29.0),
    (-61.3, 33.4),
    (-56.4, 34.4),
    (-49.5, 35.9),
    (-48.3, 26.8),
    (-47.2, 28.0),
    (-46.7, 27.6),
    (-43.8, 25.3),
    (-41.9, 23.8),
    (-41.0, 23.1),
    (-26.9, 10.1),
    (-25.0, 10.1),
    (-20.4, 13.5),
    (-19.2, 17.0),
    (-20.3, 17.0),
    (-21.4, 17.4),
    (-22.4, 18.2),
    (-23.0, 19.2),
    (-23.2, 20.3),
    (-23.1, 21.5),
    (-22.6, 22.6),
    (-21.8, 23.4),
    (-20.7, 24.0),
    (-18.4, 23.9),
    (-17.4, 23.3),
    (-16.6, 22.4),
    (-16.1, 21.3),
    (-16.1, 20.1),
    (-5.5, 17.1),
    (-2.1, 26.1),
    (-1.6, 27.5),
    (-1.5, 28.8),
    (-1.2, 30.1),
    (-0.6, 31.3),
    (0.2, 32.3),
    (1.2, 33.2),
    (2.3, 33.9),
    (3.5, 34.3),
    (4.8, 34.5),
    (6.1, 34.5),
    (7.4, 34.3),
    (8.6, 33.8),
    (9.5, 33.2),
    (10.6, 32.1),
    (11.4, 31.1),
    (11.9, 29.9),
    (12.3, 28.6),
    (12.3, 27.3),
    (12.2, 26.0),
    (11.8, 24.8),
    (11.1, 23.6),
    (10.3, 22.6),
    (8.8, 21.5),
    (8.5, 20.9),
    (14.7, 16.5),
    (26.2, -1.2),
    (27.6, -1.2),
    (28.9, -1.8),
    (30.0, -2.7),
    (30.6, -3.9),
    (30.9, -5.3),
    (30.6, -6.7),
    (36.6, -17.6),
    (46.3, -23.9),
    (42.9, -45.6),
    (40.2, -50.2),
    (32.3, -48.9),
    (33.1, -46.3),
    (33.6, -45.1),
    (33.7, -43.8),
    (33.7, -42.5),
    (26.4, -41.0),
    (24.3, -47.8),
    (25.6, -48.0),
    (26.7, -48.6),
    (27.6, -49.6),
    (28.1, -52.1),
    (27.6, -53.6),
    (26.6, -54.7),
    (25.2, -55.3),
    (23.7, -55.3),
    (22.3, -54.8),
    (18.1, -53.2),
    (14.0, -46.5),
    (8.1, -42.1),
    (5.2, -48.1),
    (4.1, -47.2),
    (-0.3, -54.4),
    (-4.8, -51.8),
    (-10.0, -48.7),
];
const TURNUL_NOU: &[Pt] = &[
    (-4.9, -41.4),
    (-1.4, -35.8),
    (1.8, -37.6),
    (8.1, -42.1),
    (5.2, -48.1),
    (4.1, -47.2),
    (-0.3, -54.4),
    (-4.8, -51.8),
    (-10.0, -48.7),
];
const SALA_CAVALERILOR: &[Pt] = &[
    (-13.8, -7.9),
    (-4.2, -22.6),
    (1.3, -31.4),
    (-1.4, -35.8),
    (-4.9, -41.4),
    (-21.5, -20.3),
    (-28.4, -17.6),
    (-25.5, -14.4),
    (-21.6, -14.8),
    (-21.7, -12.2),
    (-25.9, -12.6),
    (-26.6, -12.5),
    (-27.3, -12.1),
    (-27.8, -11.3),
    (-27.9, -10.2),
    (-27.6, -9.1),
    (-27.2, -8.1),
    (-26.5, -7.3),
    (-25.7, -6.8),
    (-25.1, -6.5),
    (-24.3, -6.7),
    (-23.8, -7.2),
    (-23.7, -8.2),
    (-23.6, -9.1),
    (-21.3, -9.3),
    (-20.6, -6.3),
    (-20.4, -5.7),
    (-15.2, -7.0),
];
const BUZDUGAN: &[Pt] = &[
    (26.6, -54.7),
    (25.2, -55.3),
    (23.7, -55.3),
    (22.3, -54.8),
    (21.1, -53.6),
    (20.6, -52.2),
    (20.8, -50.3),
    (22.1, -48.6),
    (24.3, -47.8),
    (25.6, -48.0),
    (26.7, -48.6),
    (27.6, -49.6),
    (28.1, -52.1),
    (27.6, -53.6),
];
const TOBOSARILOR: &[Pt] = &[
    (24.7, -8.7),
    (26.0, -9.2),
    (27.4, -9.2),
    (28.7, -8.8),
    (29.8, -7.9),
    (30.6, -6.7),
    (30.9, -5.3),
    (30.6, -3.9),
    (30.0, -2.7),
    (28.9, -1.8),
    (27.6, -1.2),
    (26.2, -1.2),
    (24.9, -1.7),
    (23.8, -2.5),
    (23.0, -3.8),
    (22.8, -5.1),
    (23.0, -6.5),
    (23.6, -7.7),
];
const MATIA: &[Pt] = &[
    (14.0, -46.5),
    (18.1, -53.2),
    (22.3, -54.8),
    (21.1, -53.6),
    (20.6, -52.2),
    (20.8, -50.3),
    (22.1, -48.6),
    (24.3, -47.8),
    (26.4, -41.0),
    (27.5, -37.5),
    (23.7, -37.5),
    (24.2, -34.8),
    (27.2, -34.3),
    (28.1, -25.9),
    (18.4, -30.0),
    (16.9, -31.8),
    (15.8, -33.4),
    (15.0, -34.3),
    (13.6, -34.4),
    (12.4, -34.2),
    (11.9, -33.5),
    (10.9, -33.6),
    (9.5, -33.6),
    (8.4, -33.4),
    (4.0, -33.5),
    (1.8, -37.6),
    (8.1, -42.1),
];
const GALERIA: &[Pt] = &[
    (3.7, 12.4),
    (14.9, -11.6),
    (17.1, -17.0),
    (15.1, -17.8),
    (13.6, -18.4),
    (13.8, -18.9),
    (14.2, -19.8),
    (13.5, -22.9),
    (27.7, -16.8),
    (30.1, -16.2),
    (29.9, -14.6),
    (29.5, -12.5),
    (27.5, -12.3),
    (25.8, -16.2),
    (24.4, -15.4),
    (21.6, -17.0),
    (21.1, -15.9),
    (16.2, -4.0),
    (5.4, 15.4),
];
const ADMIN: &[Pt] = &[
    (-20.4, 13.5),
    (-19.2, 17.0),
    (-18.0, 17.3),
    (-17.1, 18.0),
    (-16.4, 19.0),
    (-16.1, 20.1),
    (-5.5, 17.1),
    (-7.7, 11.2),
    (-15.2, -7.0),
    (-20.4, -5.7),
    (-23.1, -3.5),
    (-22.4, -2.8),
    (-22.1, -2.3),
    (-22.0, -1.7),
    (-22.0, -1.1),
    (-22.1, -0.6),
    (-22.6, 0.2),
    (-23.2, 0.8),
    (-24.8, 8.5),
    (-25.0, 10.1),
];
const EAST: &[Pt] = &[
    (38.6, -23.4),
    (36.7, -23.1),
    (36.6, -24.6),
    (38.3, -25.0),
    (38.8, -25.4),
    (39.0, -26.0),
    (39.2, -26.7),
    (39.1, -28.4),
    (38.9, -29.8),
    (38.9, -30.7),
    (39.3, -31.5),
    (38.7, -31.8),
    (38.3, -32.2),
    (38.0, -33.1),
    (37.9, -33.8),
    (37.9, -34.7),
    (38.0, -35.5),
    (38.3, -36.3),
    (38.6, -37.0),
    (39.7, -39.2),
    (39.5, -41.1),
    (34.1, -40.1),
    (33.7, -42.5),
    (33.7, -43.8),
    (33.6, -45.1),
    (33.1, -46.3),
    (32.3, -48.9),
    (40.2, -50.2),
    (44.0, -28.1),
    (43.9, -27.6),
    (43.5, -27.4),
    (41.4, -26.5),
    (41.1, -26.3),
    (40.8, -25.8),
    (39.7, -24.0),
    (39.2, -23.6),
];
const BETHLEN: &[Pt] = &[
    (5.4, 15.4),
    (16.2, -4.0),
    (23.0, -3.8),
    (23.8, -2.5),
    (24.9, -1.7),
    (26.2, -1.2),
    (14.7, 16.5),
    (8.5, 20.9),
    (7.6, 19.3),
];
const CAPISTRANO: &[Pt] = &[
    (-26.1, -3.2),
    (-25.5, -3.7),
    (-24.7, -3.9),
    (-23.8, -3.8),
    (-23.1, -3.5),
    (-22.4, -2.8),
    (-22.1, -2.3),
    (-22.0, -1.7),
    (-22.0, -1.1),
    (-22.1, -0.6),
    (-22.6, 0.2),
    (-23.2, 0.8),
    (-23.9, 1.0),
    (-24.6, 1.1),
    (-25.3, 0.9),
    (-26.6, -0.2),
    (-26.9, -0.9),
    (-26.9, -1.8),
    (-26.6, -2.5),
];
const TURNUL_VECHI: &[Pt] = &[
    (8.5, 20.9),
    (7.6, 19.3),
    (5.4, 15.4),
    (3.7, 12.4),
    (1.1, 7.7),
    (-3.3, 9.3),
    (-7.7, 11.2),
    (-5.5, 17.1),
    (-2.1, 26.1),
    (-1.6, 27.5),
    (-1.5, 26.5),
    (-1.3, 25.6),
    (-1.0, 24.8),
    (-0.7, 24.1),
    (0.4, 22.7),
    (1.1, 22.0),
    (2.1, 21.4),
    (3.1, 21.0),
    (4.2, 20.7),
    (5.2, 20.6),
    (6.2, 20.6),
    (7.2, 20.9),
    (8.8, 21.5),
];
const CAPELA: &[Pt] = &[
    (18.4, -30.0),
    (16.8, -28.0),
    (13.5, -22.9),
    (27.7, -16.8),
    (28.2, -19.3),
    (28.1, -25.9),
];
const NEBOISA_GAL: &[Pt] = &[
    (-48.3, 26.8),
    (-47.2, 28.0),
    (-46.7, 27.6),
    (-43.8, 25.3),
    (-41.9, 23.8),
    (-41.0, 23.1),
    (-26.9, 10.1),
    (-28.7, 7.4),
    (-25.3, 4.7),
    (-27.0, 2.6),
    (-28.1, 1.2),
    (-28.6, 0.5),
    (-51.4, 19.9),
    (-51.8, 23.1),
    (-50.4, 24.6),
    (-49.2, 25.9),
];
const NEBOISA: &[Pt] = &[
    (-57.0, 22.1),
    (-58.2, 29.0),
    (-61.3, 33.4),
    (-56.4, 34.4),
    (-49.5, 35.9),
    (-48.3, 26.8),
    (-49.2, 25.9),
    (-50.4, 24.6),
];
const TURNUL_ALB: &[Pt] = &[
    (-1.6, 27.5),
    (-1.5, 28.8),
    (-1.2, 30.1),
    (-0.6, 31.3),
    (0.2, 32.3),
    (1.2, 33.2),
    (2.3, 33.9),
    (3.5, 34.3),
    (4.8, 34.5),
    (6.1, 34.5),
    (7.4, 34.3),
    (8.6, 33.8),
    (9.5, 33.2),
    (9.7, 33.1),
    (10.6, 32.1),
    (11.4, 31.1),
    (11.9, 29.9),
    (12.3, 28.6),
    (12.3, 27.3),
    (12.2, 26.0),
    (11.8, 24.8),
    (11.1, 23.6),
    (10.3, 22.6),
    (8.8, 21.5),
    (7.2, 20.9),
    (6.2, 20.6),
    (5.2, 20.6),
    (4.2, 20.7),
    (3.1, 21.0),
    (2.1, 21.4),
    (1.1, 22.0),
    (0.4, 22.7),
    (-0.7, 24.1),
    (-1.0, 24.8),
    (-1.3, 25.6),
    (-1.5, 26.5),
];
const SINGURATIC: &[Pt] = &[
    (-19.2, 17.0),
    (-18.0, 17.3),
    (-17.1, 18.0),
    (-16.4, 19.0),
    (-16.1, 20.1),
    (-16.1, 21.3),
    (-16.6, 22.4),
    (-17.4, 23.3),
    (-18.4, 23.9),
    (-19.5, 24.1),
    (-20.7, 24.0),
    (-21.8, 23.4),
    (-22.6, 22.6),
    (-23.1, 21.5),
    (-23.2, 20.3),
    (-23.0, 19.2),
    (-22.4, 18.2),
    (-21.4, 17.4),
    (-20.3, 17.0),
];

#[derive(Clone, Copy, PartialEq)]
enum Wall {
    /// Grey stone and plaster of the wings.
    Stone,
    /// Light plaster (the Knights' Hall and the inner wings).
    Plaster,
    /// Red and white painted bands (Buzdugan).
    RedWhite,
}

/// One wing or tower: its outline, eave height, roof rise and styling.
struct Wing {
    poly: &'static [Pt],
    /// Wall height above the ground layer (m).
    wall: i32,
    /// Roof rise above the eaves (m); the roof peaks at the deepest point of the outline.
    rise: i32,
    #[allow(dead_code)]
    tile: u8,
    walls: Wall,
    /// Buttresses every 6 m along the walls.
    buttress: bool,
    /// Gold ball and rod on top of a tower roof.
    spire: bool,
    /// Cone/pyramid roof to a single apex (towers) instead of a steep gable with a ridge.
    needle: bool,
}

const fn wing(poly: &'static [Pt], wall: i32, rise: i32, tile: u8, walls: Wall) -> Wing {
    Wing {
        poly,
        wall,
        rise,
        tile,
        walls,
        buttress: false,
        spire: false,
        needle: false,
    }
}

fn wings() -> Vec<Wing> {
    let tower = |p, wall, rise, tile, walls| Wing {
        spire: true,
        needle: true,
        ..wing(p, wall, rise, tile, walls)
    };
    vec![
        tower(NEBOISA, 24, 20, 1, Wall::Stone),
        tower(TURNUL_ALB, 19, 18, 0, Wall::Stone),
        tower(BUZDUGAN, 19, 15, 0, Wall::RedWhite),
        tower(TOBOSARILOR, 20, 16, 0, Wall::Stone),
        tower(CAPISTRANO, 16, 11, 0, Wall::Stone),
        tower(SINGURATIC, 15, 12, 1, Wall::Stone),
        Wing {
            needle: true,
            ..wing(TURNUL_NOU, 20, 18, 1, Wall::Stone)
        },
        Wing {
            needle: true,
            ..wing(TURNUL_VECHI, 17, 15, 1, Wall::Stone)
        },
        Wing {
            buttress: true,
            ..wing(SALA_CAVALERILOR, 13, 13, 1, Wall::Plaster)
        },
        wing(MATIA, 14, 12, 1, Wall::Plaster),
        wing(GALERIA, 13, 9, 1, Wall::Plaster),
        wing(ADMIN, 12, 11, 0, Wall::Stone),
        wing(EAST, 11, 10, 1, Wall::Stone),
        wing(BETHLEN, 14, 12, 0, Wall::Stone),
        wing(CAPELA, 11, 11, 1, Wall::Plaster),
        wing(NEBOISA_GAL, 8, 7, 0, Wall::Stone),
    ]
}

/// Curtain wall height around the courtyard (m).
const CURTAIN: i32 = 9;

fn inside(poly: &[Pt], x: f32, z: f32) -> bool {
    let mut c = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[j]);
        if (a.1 > z) != (b.1 > z) && x < (b.0 - a.0) * (z - a.1) / (b.1 - a.1) + a.0 {
            c = !c;
        }
        j = i;
    }
    c
}

/// Distance from (x, z) to the outline and the arc position along the nearest edge.
fn edge(poly: &[Pt], x: f32, z: f32) -> (f32, f32) {
    let mut best = (f32::MAX, 0.0);
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        let (dx, dz) = (b.0 - a.0, b.1 - a.1);
        let len2 = (dx * dx + dz * dz).max(1e-6);
        let t = (((x - a.0) * dx + (z - a.1) * dz) / len2).clamp(0.0, 1.0);
        let d = ((x - a.0 - t * dx).powi(2) + (z - a.1 - t * dz).powi(2)).sqrt();
        if d < best.0 {
            best = (d, t * len2.sqrt());
        }
    }
    best
}

fn area(poly: &[Pt]) -> f32 {
    let mut s = 0.0;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        s += a.0 * b.1 - b.0 * a.1;
    }
    s.abs() / 2.0
}

fn hash(x: i32, y: i32, z: i32) -> u32 {
    let h = (x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663) ^ z.wrapping_mul(83_492_791))
        as u32;
    (h ^ (h >> 13)).wrapping_mul(0x5bd1_e995) >> 8
}

/// Rough rock under the castle: grey stone with large andesite patches.
fn rock(x: i32, y: i32, z: i32) -> Part {
    if hash(x / 4, y / 3, z / 4).is_multiple_of(5) {
        b(ANDESITE)
    } else {
        b(STONE)
    }
}

/// Courtyard paving: cobblestone with stone-brick patches on a regular 4 m grid.
fn paving(x: i32, z: i32) -> Part {
    if (x.div_euclid(4) + z.div_euclid(4)) % 2 == 0 {
        b(STONE_BRICKS)
    } else {
        b(COBBLESTONE)
    }
}

/// Wall block: a stone plinth, then one main block per style (plain stone, light plaster, red/white bands).
fn wall_block(style: Wall, rel: i32, top: bool) -> Part {
    if rel < 2 {
        return b(ANDESITE);
    }
    if top {
        return match style {
            Wall::RedWhite => b(WHITE_TERRACOTTA),
            _ => b(POLISHED_ANDESITE),
        };
    }
    match style {
        Wall::Stone => b(STONE_BRICKS),
        Wall::Plaster => {
            if rel < 5 {
                b(STONE_BRICKS)
            } else {
                b(CALCITE)
            }
        }
        Wall::RedWhite => {
            if (rel / 2) % 2 == 0 {
                b(RED_TERRACOTTA)
            } else {
                b(WHITE_TERRACOTTA)
            }
        }
    }
}

/// Roof tile: plain red tile in one red (no speckle, no ridge band).
fn roof_tile() -> Part {
    b(RED_TERRACOTTA)
}

/// Where a cell belongs: `None` is the open courtyard / curtain wall of the outline.
struct Cell {
    owner: Option<usize>,
    /// Distance to the owner's outline (the outline's own for the courtyard) and the arc position.
    d: f32,
    t: f32,
}

pub fn build() -> PalettizedSchematic {
    let ws = wings();
    let areas: Vec<f32> = ws.iter().map(|w| area(w.poly)).collect();
    let (w, l) = (OFF_X + 50, OFF_Z + 40);
    let mut cells: HashMap<(i32, i32), Cell> = HashMap::new();
    for i in 0..=w {
        for k in 0..=l {
            let (px, pz) = ((i - OFF_X) as f32 + 0.5, (k - OFF_Z) as f32 + 0.5);
            let owner = (0..ws.len())
                .filter(|&n| inside(ws[n].poly, px, pz))
                .min_by(|&a, &c| areas[a].total_cmp(&areas[c]));
            let in_outline = inside(OUTLINE, px, pz);
            if owner.is_none() && !in_outline {
                continue;
            }
            let poly = owner.map_or(OUTLINE, |n| ws[n].poly);
            let (d, t) = edge(poly, px, pz);
            cells.insert((i, k), Cell { owner, d, t });
        }
    }
    // Deepest point of each outline, where its roof peaks.
    let mut maxd = vec![1.0_f32; ws.len()];
    let mut peak: Vec<(i32, i32)> = vec![(0, 0); ws.len()];
    for (&(i, k), c) in &cells {
        if let Some(n) = c.owner {
            if c.d > maxd[n] || (c.d == maxd[n] && (i, k) < peak[n]) {
                maxd[n] = c.d;
                peak[n] = (i, k);
            }
        }
    }
    // Cones/pyramids climb to their rise at the deepest point; gables are steep planes (2.2 up per m in)
    // that stop at a flat ridge 6 m in at most.
    let slope = |n: usize| {
        if ws[n].needle {
            ws[n].rise as f32 / maxd[n]
        } else {
            2.2
        }
    };
    let roof_h = |c: &Cell| -> i32 {
        let n = c.owner.unwrap();
        let reach = if ws[n].needle {
            maxd[n]
        } else {
            (maxd[n] * 0.9).min(6.0)
        };
        ((c.d.min(reach) * slope(n)).ceil() as i32).clamp(1, ws[n].rise)
    };
    let mut g = Grid::default();
    for (&(i, k), c) in &cells {
        for y in 0..G {
            g.set(i, y, k, rock(i, y, k));
        }
        match c.owner {
            None => {
                if c.d < 1.5 {
                    // Curtain wall with a merlon course on its outer cells.
                    for y in G..G + CURTAIN {
                        g.set(
                            i,
                            y,
                            k,
                            wall_block(Wall::Stone, y - G, y == G + CURTAIN - 1),
                        );
                    }
                    if c.d < 1.0 && (i + k) % 2 == 0 {
                        g.set(i, G + CURTAIN, k, b(STONE_BRICKS));
                    }
                } else {
                    g.set(i, G, k, paving(i, k));
                }
            }
            Some(n) => {
                let wg = &ws[n];
                let thick = if wg.buttress && (c.t.rem_euclid(6.0)) < 1.0 {
                    2.5
                } else {
                    1.5
                };
                let eave = G + wg.wall;
                let near = |dx: i32, dz: i32| cells.get(&(i + dx, k + dz));
                let open = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .iter()
                    .any(|&(dx, dz)| near(dx, dz).is_none_or(|o| o.owner.is_none()));
                if c.d < thick {
                    for y in G..eave {
                        let rel = y - G;
                        let mut part = wall_block(wg.walls, rel, y == eave - 1);
                        let window = open
                            && c.d < 1.5
                            && c.t.rem_euclid(3.0) < 1.0
                            && [5, 6, 11, 12, 17, 18].contains(&rel)
                            && rel < wg.wall - 2;
                        if window {
                            part = b(BLACKSTONE);
                        }
                        g.set(i, y, k, part);
                    }
                } else {
                    g.set(i, G, k, b(STONE_BRICKS));
                }
                // Steep roof skin from the eaves up; the column reaches down to its lower neighbours.
                let h = roof_h(c);
                let lowest = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .iter()
                    .map(|&(dx, dz)| match near(dx, dz) {
                        Some(o) if o.owner == Some(n) => roof_h(o),
                        _ => 0,
                    })
                    .min()
                    .unwrap();
                let bottom = (lowest.min(h) - 1).max(0);
                for r in bottom..h {
                    g.set(i, eave + r, k, roof_tile());
                }
                if wg.spire && (i, k) == peak[n] {
                    g.set(i, eave + h, k, b(GOLD_BLOCK));
                    for s in 1..4 {
                        g.set(i, eave + h + s, k, b(LIGHTNING_ROD));
                    }
                }
            }
        }
    }
    gate(&mut g);
    well(&mut g);
    finish(&g)
}

/// Gate opening in the gate tower's north wall where the bridge reaches the castle.
fn gate(g: &mut Grid) {
    let (cx, cz) = (OFF_X - 5, OFF_Z - 52);
    for x in cx - 1..=cx + 1 {
        for z in cz - 3..=cz + 3 {
            for y in G + 1..G + 4 {
                g.clear(x, y, z);
            }
            // Bars as the portcullis head, only where the wall stands.
            if g.get(x, G + 4, z).is_some() {
                g.set(x, G + 4, z, b(IRON_BARS));
            }
            if g.get(x, G, z).is_some() {
                g.set(x, G, z, b(DARK_OAK_PLANKS));
            }
        }
    }
}

/// Well in the courtyard.
fn well(g: &mut Grid) {
    let (cx, cz) = (OFF_X - 8, OFF_Z + 4);
    for x in cx - 1..=cx + 1 {
        for z in cz - 1..=cz + 1 {
            if (x, z) == (cx, cz) {
                g.set(x, G, z, b(WATER));
            } else {
                g.set(x, G + 1, z, b(STONE_BRICKS));
            }
        }
    }
}
