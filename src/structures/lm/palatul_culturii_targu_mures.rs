//! Palatul Culturii (Kultúrpalota), Târgu Mureș (Q1121823) at one block per metre, x east, y up, z south.
//!
//! Hungarian Secession palace by Marcell Komor and Dezső Jakab, built 1911-1913 on the Piața Trandafirilor
//! (Rózsák tere), next to the Prefecture palace (Palatul Administrativ, its 55 m clock tower is NOT part of this
//! model). Sources: ro/en/hu Wikipedia (roof of Zsolnay glazed tiles in blue, red and white; mosaic
//! "Hódolat Hungáriának" by Aladár Körösfői-Kriesch on the main facade; Sala Mare 45 m), Wikimedia Commons
//! (Category:Culture Palace, Târgu Mureș: "Culture Palace of Targu Mures.jpeg", "Cultural Palace in Târgu Mureş
//! 3.JPG", "Târgu Mureș - Palau de la Cultura - Façana.jpg": grey rusticated stone base, a brick-red band with
//! arched windows, a white wall, a khaki band with small windows under the roof, four oriels with grey-green copper
//! domes and bronze reliefs over the glass canopy of the entrance, the framed mosaic above the lettering, steep
//! roofs of red tiles with a blue band (the lozenges read as blotches at block scale), hipped pavilions with finials at the corners).
//! Heights: OSM building:part data (ways 3657083xx-3657084xx, ODbL) gives wall tops 21 m, roof ridges 28 m and
//! corner pavilions to 29 m; the palace has no tall tower (the ~50 m tower sometimes named is the neighbouring
//! Prefecture's, OSM way 2361350xx, which stays OSM). Plan: the 60 OSM parts rotated into the frame of the long
//! walls (bearing 30.6 degrees east toward south, the front faces +v = south-south-west), polygons embedded below.
//! The model is rasterised straight on the world grid from continuous frame coordinates (no resampling stripes).

use super::kit::*;

pub const LAT: f64 = 46.5433438;
pub const LON: f64 = 24.5580512;
pub const OSM_IDS: &[(&str, u64)] = &[
    ("relation", 5437041),
    ("way", 365708387),
    ("way", 365708332),
    ("way", 365708408),
    ("way", 365708441),
    ("way", 365708418),
    ("way", 365708431),
    ("way", 365708389),
    ("way", 365708425),
    ("way", 365708395),
    ("way", 365708435),
    ("way", 365708439),
    ("way", 365708335),
    ("way", 365708368),
    ("way", 365708362),
    ("way", 365708413),
    ("way", 365708361),
    ("way", 365708404),
    ("way", 365708364),
    ("way", 365708360),
    ("way", 365708392),
    ("way", 365708424),
    ("way", 365708344),
    ("way", 365708442),
    ("way", 365708427),
    ("way", 365708371),
    ("way", 365708365),
    ("way", 365708381),
    ("way", 365708423),
    ("way", 365708417),
    ("way", 365708421),
    ("way", 365708416),
    ("way", 365708409),
    ("way", 365708436),
    ("way", 365708426),
    ("way", 365708370),
    ("way", 365708386),
    ("way", 365708405),
    ("way", 365708415),
    ("way", 365708412),
    ("way", 365708440),
    ("way", 365708385),
    ("way", 365708420),
    ("way", 365708331),
    ("way", 365708372),
    ("way", 365708443),
    ("way", 365708401),
    ("way", 365708382),
    ("way", 365708406),
    ("way", 365708359),
    ("way", 365708397),
    ("way", 365708339),
    ("way", 365708375),
    ("way", 365708346),
    ("way", 365708363),
    ("way", 365708379),
    ("way", 365708367),
    ("way", 365708433),
    ("way", 365708366),
    ("way", 365708407),
    ("way", 365708388),
    ("way", 365708396),
    ("way", 365708437),
    ("way", 365708391),
    ("way", 365708400),
    ("way", 365708403),
    ("way", 365708358),
    ("way", 365708330),
    ("way", 365708411),
    ("way", 365708428),
    ("way", 365708384),
    ("way", 365708373),
    ("way", 365708383),
    ("way", 365708342),
    ("way", 365708410),
    ("way", 365708402),
    ("way", 365708357),
    ("way", 365708376),
    ("way", 365708393),
    ("way", 365708380),
    ("way", 365708419),
    ("way", 365708350),
    ("way", 365708354),
    ("way", 365708398),
    ("way", 365708394),
    ("way", 365708422),
    ("way", 365708399),
    ("way", 365708356),
    ("way", 365708438),
    ("way", 365708414),
    ("way", 365708377),
];
pub const ANCHOR_X: f64 = 60.0;
pub const ANCHOR_Z: f64 = 54.0;
pub const GROUND_Y: i32 = 0;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
pub const SUPPRESS_HALF_X: f64 = 3.0;
pub const SUPPRESS_HALF_Z: f64 = 3.0;
pub const REACH_M: i32 = 58;
pub const HEIGHT: i32 = 31;

/// Frame: u along the long walls (bearing 30.6 deg, east toward south), v toward the front; the site point.
const TURN_DEG: f64 = 30.6;
const PIV: (f64, f64) = (48.634, 27.065);
const GRID_W: i32 = 120;
const GRID_D: i32 = 108;

const STONE: Block = ANDESITE;
const RED: Block = PINK_TERRACOTTA;
const ROOF_RED: Block = RED_TERRACOTTA;
const CREAM: Block = SMOOTH_QUARTZ;
const KHAKI: Block = SANDSTONE;
const TRIM: Block = CUT_SANDSTONE;
const GLASS_DARK: Block = BLACK_STAINED_GLASS;
const COPPER: Block = LIGHT_GRAY_CONCRETE;
const GLAZE_BLUE: Block = LIGHT_BLUE_CONCRETE;

/// One OSM building:part in frame metres: polygon, top height, roof height, roof shape
/// (0 box, 1 flat, 2 skillion, 3 gabled, 4 hipped, 5 pyramidal), skillion descent angle or gable "across" flag.
struct P {
    poly: &'static [(f32, f32)],
    hi: f32,
    rh: f32,
    shape: u8,
    ang: f32,
}

const PARTS: &[P] = &[
    P {
        poly: &[(44.7, 24.6), (44.8, 21.6), (49.0, 21.5), (48.9, 24.6)],
        hi: 24.0,
        rh: 1.5,
        shape: 5,
        ang: 0.0,
    },
    P {
        poly: &[
            (36.9, 30.5),
            (36.8, 23.6),
            (36.8, 18.1),
            (36.9, 15.7),
            (39.5, 15.6),
            (54.2, 15.6),
            (56.8, 15.6),
            (56.8, 18.1),
            (56.8, 23.6),
            (56.8, 30.5),
            (54.2, 30.5),
            (39.5, 30.5),
        ],
        hi: 23.0,
        rh: 5.0,
        shape: 5,
        ang: 0.0,
    },
    P {
        poly: &[
            (39.5, 42.5),
            (39.5, 33.3),
            (39.5, 30.5),
            (54.2, 30.5),
            (54.2, 33.3),
            (54.1, 42.6),
        ],
        hi: 28.0,
        rh: 10.0,
        shape: 2,
        ang: -90.0,
    },
    P {
        poly: &[
            (54.2, 33.3),
            (54.2, 30.5),
            (56.8, 30.5),
            (56.8, 23.6),
            (65.5, 23.6),
            (70.1, 24.1),
            (70.1, 33.3),
            (65.6, 33.3),
        ],
        hi: 28.0,
        rh: 7.0,
        shape: 2,
        ang: -90.0,
    },
    P {
        poly: &[
            (16.0, 23.6),
            (9.6, 23.5),
            (9.5, 19.5),
            (9.6, 15.3),
            (6.8, 15.3),
            (2.1, 15.3),
            (2.1, 2.6),
            (6.8, 2.5),
            (16.2, 2.6),
            (16.2, 10.9),
            (18.8, 10.9),
            (18.8, 15.3),
            (20.2, 15.3),
            (23.6, 11.9),
            (23.6, 3.6),
            (27.0, 3.6),
            (30.4, 3.7),
            (30.4, 7.8),
            (39.6, 7.8),
            (39.5, 13.0),
            (39.5, 15.6),
            (36.9, 15.7),
            (36.8, 18.1),
            (29.8, 18.1),
            (26.3, 21.6),
            (28.4, 23.6),
            (36.8, 23.6),
            (36.9, 30.5),
            (39.5, 30.5),
            (39.5, 33.3),
            (39.5, 42.5),
            (54.1, 42.6),
            (54.2, 33.3),
            (54.2, 30.5),
            (56.8, 30.5),
            (56.8, 23.6),
            (65.5, 23.6),
            (70.1, 24.1),
            (74.9, 24.7),
            (74.9, 30.4),
            (74.8, 36.2),
            (63.7, 36.2),
            (63.7, 47.4),
            (54.5, 47.3),
            (54.1, 47.4),
            (51.2, 47.4),
            (50.9, 47.4),
            (50.7, 47.3),
            (49.1, 47.3),
            (48.9, 47.4),
            (48.7, 47.4),
            (47.1, 47.4),
            (46.8, 47.4),
            (46.6, 47.4),
            (45.0, 47.4),
            (44.8, 47.3),
            (44.6, 47.3),
            (43.0, 47.4),
            (42.8, 47.4),
            (42.4, 47.4),
            (39.5, 47.4),
            (39.3, 47.4),
            (30.0, 47.4),
            (30.0, 36.2),
            (18.8, 36.2),
            (18.9, 26.4),
        ],
        hi: 21.0,
        rh: 0.0,
        shape: 1,
        ang: 0.0,
    },
    P {
        poly: &[
            (39.5, 15.6),
            (39.5, 13.0),
            (39.6, 7.8),
            (54.2, 7.8),
            (54.2, 15.6),
            (54.1, 19.3),
            (39.5, 19.3),
        ],
        hi: 20.0,
        rh: 2.0,
        shape: 3,
        ang: 1.0,
    },
    P {
        poly: &[(56.8, 18.1), (56.8, 11.4), (60.4, 11.4), (60.4, 18.1)],
        hi: 23.1,
        rh: 2.1,
        shape: 4,
        ang: 0.0,
    },
    P {
        poly: &[
            (54.2, 15.6),
            (54.2, 10.2),
            (62.3, 10.1),
            (62.3, 15.6),
            (60.5, 15.6),
            (58.6, 15.7),
            (56.8, 15.6),
        ],
        hi: 23.1,
        rh: 2.1,
        shape: 3,
        ang: 0.0,
    },
    P {
        poly: &[
            (70.1, 33.3),
            (70.1, 42.6),
            (54.1, 42.6),
            (54.2, 33.3),
            (65.6, 33.3),
        ],
        hi: 28.0,
        rh: 0.0,
        shape: 1,
        ang: 0.0,
    },
    P {
        poly: &[
            (36.9, 30.5),
            (39.5, 30.5),
            (39.5, 33.3),
            (28.4, 33.2),
            (23.6, 33.3),
            (23.6, 25.0),
            (28.4, 23.6),
            (36.8, 23.6),
        ],
        hi: 28.0,
        rh: 7.0,
        shape: 2,
        ang: -90.0,
    },
    P {
        poly: &[
            (70.1, 24.1),
            (70.1, 33.3),
            (70.1, 42.6),
            (65.6, 36.2),
            (65.6, 33.3),
            (65.5, 23.6),
            (67.0, 22.5),
            (67.2, 20.4),
        ],
        hi: 28.0,
        rh: 7.0,
        shape: 2,
        ang: 180.0,
    },
    P {
        poly: &[
            (54.2, 15.6),
            (54.2, 10.2),
            (58.6, 10.1),
            (58.6, 7.8),
            (65.0, 7.8),
            (67.3, 7.8),
            (67.2, 8.4),
            (66.9, 11.7),
            (66.4, 15.7),
            (62.3, 15.6),
            (60.5, 15.6),
            (60.4, 18.1),
            (56.8, 18.1),
            (56.8, 15.6),
        ],
        hi: 21.0,
        rh: 0.0,
        shape: 0,
        ang: 0.0,
    },
    P {
        poly: &[
            (70.1, 42.6),
            (54.1, 42.6),
            (39.5, 42.5),
            (23.5, 42.6),
            (30.0, 47.4),
            (39.3, 47.4),
            (39.5, 47.4),
            (42.4, 47.4),
            (42.8, 47.4),
            (43.0, 47.4),
            (44.6, 47.3),
            (44.8, 47.3),
            (45.0, 47.4),
            (46.6, 47.4),
            (46.8, 47.4),
            (47.1, 47.4),
            (48.7, 47.4),
            (48.9, 47.4),
            (49.1, 47.3),
            (50.7, 47.3),
            (50.9, 47.4),
            (51.2, 47.4),
            (54.1, 47.4),
            (54.5, 47.3),
            (63.7, 47.4),
        ],
        hi: 28.0,
        rh: 7.0,
        shape: 2,
        ang: 90.0,
    },
    P {
        poly: &[
            (39.5, 13.0),
            (30.8, 13.0),
            (29.8, 18.1),
            (36.8, 18.1),
            (36.9, 15.7),
            (39.5, 15.6),
        ],
        hi: 24.0,
        rh: 3.0,
        shape: 2,
        ang: 90.0,
    },
    P {
        poly: &[
            (39.5, 33.3),
            (39.5, 42.5),
            (23.5, 42.6),
            (23.6, 33.3),
            (28.4, 33.2),
        ],
        hi: 28.0,
        rh: 0.0,
        shape: 1,
        ang: 0.0,
    },
    P {
        poly: &[
            (58.6, 15.7),
            (62.3, 11.8),
            (66.9, 11.7),
            (70.7, 11.7),
            (70.2, 15.7),
            (66.4, 15.7),
            (62.3, 15.6),
            (60.5, 15.6),
        ],
        hi: 24.0,
        rh: 3.0,
        shape: 2,
        ang: 90.0,
    },
    P {
        poly: &[(58.6, 7.8), (58.6, 15.7), (62.3, 11.8)],
        hi: 24.0,
        rh: 3.0,
        shape: 2,
        ang: 180.0,
    },
    P {
        poly: &[
            (67.0, 22.5),
            (65.5, 23.6),
            (66.4, 15.7),
            (66.9, 11.7),
            (67.2, 8.4),
            (67.3, 7.8),
            (68.4, 9.2),
            (67.2, 20.4),
        ],
        hi: 23.5,
        rh: 2.5,
        shape: 2,
        ang: 186.4,
    },
    P {
        poly: &[(70.1, 24.1), (67.2, 20.4), (75.0, 18.3)],
        hi: 28.0,
        rh: 7.0,
        shape: 2,
        ang: -90.0,
    },
    P {
        poly: &[
            (75.1, 23.4),
            (75.0, 24.0),
            (74.9, 24.7),
            (70.1, 24.1),
            (65.5, 23.6),
            (67.0, 22.5),
        ],
        hi: 23.5,
        rh: 2.5,
        shape: 2,
        ang: 96.4,
    },
    P {
        poly: &[
            (70.1, 42.6),
            (70.1, 33.3),
            (70.1, 24.1),
            (75.0, 18.3),
            (74.8, 24.0),
            (74.9, 24.7),
            (74.9, 30.4),
            (74.8, 36.2),
        ],
        hi: 28.0,
        rh: 7.0,
        shape: 2,
        ang: 0.0,
    },
    P {
        poly: &[(69.9, 20.3), (70.8, 12.0), (71.8, 13.2), (71.2, 19.3)],
        hi: 23.5,
        rh: 2.5,
        shape: 2,
        ang: 186.4,
    },
    P {
        poly: &[
            (58.6, 7.8),
            (62.3, 11.8),
            (66.9, 11.7),
            (70.7, 11.7),
            (71.1, 8.8),
            (67.3, 7.8),
            (65.0, 7.8),
        ],
        hi: 24.0,
        rh: 3.0,
        shape: 2,
        ang: -90.0,
    },
    P {
        poly: &[
            (63.7, 36.2),
            (63.7, 47.4),
            (64.3, 47.4),
            (64.2, 47.6),
            (64.2, 48.2),
            (64.9, 48.2),
            (65.1, 48.1),
            (73.8, 48.2),
            (75.7, 46.3),
            (75.6, 36.8),
            (74.8, 36.8),
            (74.8, 36.2),
        ],
        hi: 6.0,
        rh: 0.0,
        shape: 0,
        ang: 0.0,
    },
    P {
        poly: &[(30.4, 7.8), (39.6, 7.8), (39.5, 13.0), (30.8, 13.0)],
        hi: 24.0,
        rh: 3.0,
        shape: 2,
        ang: -90.0,
    },
    P {
        poly: &[
            (63.7, 36.2),
            (63.7, 47.4),
            (64.3, 47.4),
            (65.1, 48.1),
            (74.8, 48.2),
            (75.6, 47.4),
            (75.6, 36.8),
            (74.8, 36.8),
            (74.8, 36.2),
        ],
        hi: 15.0,
        rh: 0.0,
        shape: 0,
        ang: 0.0,
    },
    P {
        poly: &[
            (23.6, 25.0),
            (28.4, 23.6),
            (28.4, 33.2),
            (28.3, 36.2),
            (23.5, 42.6),
        ],
        hi: 28.0,
        rh: 7.0,
        shape: 2,
        ang: 0.0,
    },
    P {
        poly: &[(64.8, 47.8), (64.8, 37.4), (75.3, 37.3), (75.3, 47.8)],
        hi: 29.0,
        rh: 5.5,
        shape: 5,
        ang: 0.0,
    },
    P {
        poly: &[
            (75.1, 23.4),
            (76.5, 10.1),
            (75.9, 10.0),
            (68.4, 9.2),
            (67.2, 20.4),
            (67.0, 22.5),
        ],
        hi: 29.0,
        rh: 5.5,
        shape: 5,
        ang: 0.0,
    },
    P {
        poly: &[
            (71.2, 19.3),
            (76.1, 19.8),
            (77.2, 21.1),
            (76.5, 21.0),
            (69.9, 20.3),
        ],
        hi: 23.5,
        rh: 2.5,
        shape: 2,
        ang: 96.4,
    },
    P {
        poly: &[
            (76.3, 23.5),
            (76.2, 23.1),
            (76.0, 22.6),
            (75.6, 22.3),
            (75.1, 22.2),
            (74.7, 22.2),
            (74.2, 22.4),
            (73.9, 22.8),
            (73.8, 23.2),
            (73.9, 23.8),
            (74.0, 24.2),
            (74.4, 24.5),
            (74.9, 24.7),
            (75.4, 24.6),
            (75.7, 24.4),
            (76.1, 24.0),
        ],
        hi: 23.5,
        rh: 2.5,
        shape: 5,
        ang: 0.0,
    },
    P {
        poly: &[(71.2, 19.3), (71.8, 13.2), (76.8, 13.8), (76.1, 19.8)],
        hi: 27.0,
        rh: 3.5,
        shape: 5,
        ang: 0.0,
    },
    P {
        poly: &[
            (63.7, 36.2),
            (63.7, 47.4),
            (64.3, 47.4),
            (64.2, 47.6),
            (64.2, 48.2),
            (64.9, 48.2),
            (65.1, 48.1),
            (73.8, 48.2),
            (74.8, 48.2),
            (75.0, 48.2),
            (75.6, 48.2),
            (75.6, 47.6),
            (75.6, 47.4),
            (75.7, 46.3),
            (75.6, 36.8),
            (74.8, 36.8),
            (74.8, 36.2),
        ],
        hi: 12.3,
        rh: 0.0,
        shape: 0,
        ang: 0.0,
    },
    P {
        poly: &[
            (76.8, 13.3),
            (77.3, 13.4),
            (77.0, 15.4),
            (76.7, 18.3),
            (76.4, 20.4),
            (76.0, 20.3),
            (75.6, 23.4),
            (75.6, 23.7),
            (75.4, 23.9),
            (75.2, 24.0),
            (75.0, 24.0),
            (74.8, 24.0),
            (74.9, 24.7),
            (70.1, 24.1),
            (65.5, 23.6),
            (66.4, 15.7),
            (66.9, 11.7),
            (67.2, 8.4),
            (74.8, 9.3),
            (76.6, 9.5),
            (77.2, 9.6),
            (77.1, 10.1),
        ],
        hi: 12.0,
        rh: 0.0,
        shape: 0,
        ang: 0.0,
    },
    P {
        poly: &[(20.2, 21.6), (26.3, 21.6), (29.8, 18.1), (29.8, 11.9)],
        hi: 23.0,
        rh: 2.0,
        shape: 2,
        ang: 45.0,
    },
    P {
        poly: &[
            (76.8, 13.3),
            (77.3, 13.4),
            (77.0, 15.4),
            (76.7, 18.3),
            (76.4, 20.4),
            (76.0, 20.3),
            (75.6, 23.4),
            (75.6, 23.7),
            (75.4, 23.9),
            (75.2, 24.0),
            (75.0, 24.0),
            (74.8, 24.0),
            (74.9, 24.7),
            (70.1, 24.1),
            (65.5, 23.6),
            (66.4, 15.7),
            (66.9, 11.7),
            (67.2, 8.4),
            (74.8, 9.3),
            (76.6, 9.5),
            (76.9, 9.6),
            (77.0, 9.7),
            (77.1, 9.9),
            (77.1, 10.1),
        ],
        hi: 21.0,
        rh: 0.0,
        shape: 0,
        ang: 0.0,
    },
    P {
        poly: &[
            (75.0, 48.2),
            (75.3, 48.1),
            (75.5, 48.0),
            (75.7, 47.8),
            (75.6, 47.6),
            (75.6, 47.4),
            (75.7, 46.3),
            (75.6, 36.8),
            (74.8, 36.8),
            (74.8, 36.2),
            (65.6, 36.2),
            (63.7, 36.2),
            (63.7, 47.4),
            (64.3, 47.4),
            (64.2, 47.6),
            (64.3, 47.7),
            (64.5, 48.0),
            (64.7, 48.1),
            (64.9, 48.2),
            (65.1, 48.1),
            (73.8, 48.2),
            (74.8, 48.2),
        ],
        hi: 21.0,
        rh: 0.0,
        shape: 0,
        ang: 0.0,
    },
    P {
        poly: &[(30.4, 7.8), (27.0, 9.1), (29.8, 11.9), (30.8, 13.0)],
        hi: 24.0,
        rh: 3.0,
        shape: 2,
        ang: -45.0,
    },
    P {
        poly: &[
            (23.6, 11.9),
            (29.8, 18.1),
            (30.8, 13.0),
            (29.8, 11.9),
            (27.0, 9.1),
        ],
        hi: 24.0,
        rh: 3.0,
        shape: 2,
        ang: 135.0,
    },
    P {
        poly: &[
            (76.3, 23.5),
            (75.6, 23.4),
            (75.1, 23.4),
            (76.5, 10.1),
            (77.1, 10.1),
            (77.7, 10.2),
            (77.4, 12.7),
            (76.5, 21.0),
        ],
        hi: 23.5,
        rh: 2.5,
        shape: 2,
        ang: 6.4,
    },
    P {
        poly: &[
            (70.8, 12.0),
            (77.4, 12.7),
            (78.1, 12.8),
            (76.8, 13.8),
            (71.8, 13.2),
        ],
        hi: 23.5,
        rh: 2.5,
        shape: 2,
        ang: -83.6,
    },
    P {
        poly: &[
            (18.1, 19.4),
            (20.2, 15.3),
            (26.3, 21.6),
            (28.4, 23.6),
            (23.6, 25.0),
            (20.2, 21.6),
        ],
        hi: 28.0,
        rh: 7.0,
        shape: 2,
        ang: -45.0,
    },
    P {
        poly: &[
            (30.0, 36.2),
            (28.3, 36.2),
            (18.8, 36.2),
            (18.8, 36.8),
            (18.0, 36.8),
            (18.0, 47.4),
            (18.8, 48.2),
            (28.6, 48.2),
            (29.4, 47.4),
            (30.0, 47.4),
        ],
        hi: 15.0,
        rh: 0.0,
        shape: 0,
        ang: 0.0,
    },
    P {
        poly: &[
            (77.2, 21.1),
            (76.1, 19.8),
            (76.8, 13.8),
            (78.1, 12.8),
            (77.7, 16.4),
            (77.5, 17.5),
        ],
        hi: 23.5,
        rh: 2.5,
        shape: 2,
        ang: 6.4,
    },
    P {
        poly: &[(20.2, 21.6), (20.2, 15.3), (23.6, 11.9), (29.8, 11.9)],
        hi: 23.0,
        rh: 2.0,
        shape: 2,
        ang: 225.0,
    },
    P {
        poly: &[(18.8, 36.2), (18.9, 26.4), (23.6, 25.0), (23.5, 42.6)],
        hi: 28.0,
        rh: 7.0,
        shape: 2,
        ang: 180.0,
    },
    P {
        poly: &[(30.4, 7.8), (30.4, 3.7), (27.0, 3.6), (27.0, 9.1)],
        hi: 24.0,
        rh: 3.0,
        shape: 2,
        ang: 0.0,
    },
    P {
        poly: &[
            (30.0, 36.2),
            (28.3, 36.2),
            (18.8, 36.2),
            (18.8, 36.8),
            (18.0, 36.8),
            (18.0, 47.4),
            (18.0, 47.5),
            (18.0, 48.2),
            (18.6, 48.2),
            (18.8, 48.2),
            (28.6, 48.2),
            (28.8, 48.2),
            (29.4, 48.2),
            (29.4, 47.5),
            (29.4, 47.4),
            (30.0, 47.4),
        ],
        hi: 12.3,
        rh: 0.0,
        shape: 0,
        ang: 0.0,
    },
    P {
        poly: &[
            (76.5, 10.1),
            (75.9, 10.0),
            (68.4, 9.2),
            (67.3, 7.8),
            (76.7, 8.9),
            (76.6, 9.5),
        ],
        hi: 23.5,
        rh: 2.5,
        shape: 2,
        ang: -83.6,
    },
    P {
        poly: &[
            (30.0, 36.2),
            (28.3, 36.2),
            (18.8, 36.2),
            (18.8, 36.8),
            (18.0, 36.8),
            (18.0, 47.4),
            (18.0, 47.5),
            (18.0, 47.8),
            (18.1, 48.0),
            (18.3, 48.1),
            (18.6, 48.2),
            (18.8, 48.2),
            (28.6, 48.2),
            (28.8, 48.2),
            (29.0, 48.1),
            (29.2, 48.0),
            (29.4, 47.7),
            (29.4, 47.5),
            (29.4, 47.4),
            (30.0, 47.4),
        ],
        hi: 21.0,
        rh: 0.0,
        shape: 0,
        ang: 0.0,
    },
    P {
        poly: &[(18.4, 47.8), (18.4, 37.4), (28.8, 37.4), (28.8, 47.8)],
        hi: 29.0,
        rh: 5.5,
        shape: 5,
        ang: 0.0,
    },
    P {
        poly: &[
            (16.0, 23.6),
            (18.1, 19.4),
            (20.2, 21.6),
            (23.6, 25.0),
            (18.9, 26.4),
        ],
        hi: 28.0,
        rh: 7.0,
        shape: 2,
        ang: 135.0,
    },
    P {
        poly: &[(23.6, 11.9), (23.6, 3.6), (27.0, 3.6), (27.0, 9.1)],
        hi: 24.0,
        rh: 3.0,
        shape: 2,
        ang: 180.0,
    },
    P {
        poly: &[
            (77.7, 10.2),
            (77.7, 9.8),
            (77.6, 9.6),
            (77.5, 9.3),
            (77.1, 9.0),
            (76.7, 8.9),
            (76.1, 8.9),
            (75.7, 9.1),
            (75.4, 9.5),
            (75.2, 9.9),
            (75.3, 10.5),
            (75.5, 10.8),
            (75.9, 11.2),
            (76.4, 11.3),
            (76.8, 11.3),
            (77.3, 11.1),
            (77.6, 10.6),
        ],
        hi: 23.5,
        rh: 2.5,
        shape: 5,
        ang: 0.0,
    },
    P {
        poly: &[
            (9.5, 19.5),
            (9.6, 15.3),
            (16.1, 15.3),
            (18.8, 15.3),
            (20.2, 15.3),
            (18.1, 19.4),
            (16.1, 19.4),
        ],
        hi: 28.0,
        rh: 7.0,
        shape: 2,
        ang: -90.0,
    },
    P {
        poly: &[
            (9.5, 19.5),
            (16.1, 19.4),
            (18.1, 19.4),
            (16.0, 23.6),
            (9.6, 23.5),
        ],
        hi: 28.0,
        rh: 7.0,
        shape: 2,
        ang: 90.0,
    },
    P {
        poly: &[
            (16.1, 15.3),
            (16.1, 19.4),
            (9.5, 19.5),
            (9.6, 15.3),
            (6.8, 15.3),
            (6.8, 2.5),
            (16.2, 2.6),
            (16.2, 10.9),
        ],
        hi: 28.0,
        rh: 7.0,
        shape: 2,
        ang: 0.0,
    },
    P {
        poly: &[
            (2.1, 15.3),
            (6.8, 15.3),
            (9.6, 15.3),
            (9.5, 19.5),
            (9.6, 23.5),
            (2.1, 23.6),
        ],
        hi: 18.0,
        rh: 0.0,
        shape: 1,
        ang: 0.0,
    },
    P {
        poly: &[(2.1, 15.3), (2.1, 2.6), (6.8, 2.5), (6.8, 15.3)],
        hi: 28.0,
        rh: 7.0,
        shape: 2,
        ang: 180.0,
    },
];

fn inside(poly: &[(f32, f32)], u: f32, v: f32) -> bool {
    let mut c = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[j]);
        if (a.1 > v) != (b.1 > v) && u < (b.0 - a.0) * (v - a.1) / (b.1 - a.1) + a.0 {
            c = !c;
        }
        j = i;
    }
    c
}

/// Top height (m above ground) of one part at (u, v).
fn part_top(p: &P, u: f32, v: f32) -> f32 {
    let (mut u0, mut u1, mut v0, mut v1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
    for &(a, b) in p.poly {
        u0 = u0.min(a);
        u1 = u1.max(a);
        v0 = v0.min(b);
        v1 = v1.max(b);
    }
    let wall = p.hi - p.rh;
    let (du, dv) = (u1 - u0, v1 - v0);
    let (cu, cv) = ((u0 + u1) / 2.0, (v0 + v1) / 2.0);
    match p.shape {
        2 => {
            let (dx, dy) = p.ang.to_radians().sin_cos();
            let (dy, dx) = (dx, dy);
            let (mut lo, mut hi) = (f32::MAX, f32::MIN);
            for &(a, b) in p.poly {
                let t = a * dx + b * dy;
                lo = lo.min(t);
                hi = hi.max(t);
            }
            let t = ((u * dx + v * dy - lo) / (hi - lo).max(0.1)).clamp(0.0, 1.0);
            p.hi - p.rh * t
        }
        3 | 4 => {
            let along_u = (du >= dv) != (p.ang > 0.5);
            let (a, c, a0, a1, hw) = if along_u {
                (u, v, u0, u1, dv / 2.0)
            } else {
                (v, u, v0, v1, du / 2.0)
            };
            let cc = (c - if along_u { cv } else { cu }).abs();
            let mut k = 1.0 - cc / hw;
            if p.shape == 4 {
                k = k.min(((a - a0).min(a1 - a)) / hw);
            }
            wall + p.rh * k.clamp(0.0, 1.0)
        }
        5 => {
            let k = 1.0 - ((u - cu).abs() / (du / 2.0)).max((v - cv).abs() / (dv / 2.0));
            wall + p.rh * k.clamp(0.0, 1.0)
        }
        _ => p.hi,
    }
}

/// Column top (layers) at frame point (u, v); 0 outside the palace.
fn top_at(u: f32, v: f32) -> i32 {
    let mut t = 0.0f32;
    for p in PARTS {
        if inside(p.poly, u, v) {
            t = t.max(part_top(p, u, v));
        }
    }
    (t + 0.5).floor() as i32
}

const MOSAIC_U: (f32, f32) = (40.8, 52.8);
const FRONT_V: f64 = 47.4;

/// Mosaic over the entrance (frame u 40.8..52.8, layers 15..19): trim frame, gold field, figure bars 2 m wide.
fn mosaic(u: f32, v: f32, y: i32) -> Option<Block> {
    if !(15..=19).contains(&y)
        || f64::from(v) <= FRONT_V - 2.2
        || f64::from(v) >= FRONT_V + 0.3
        || u < MOSAIC_U.0
        || u >= MOSAIC_U.1
    {
        return None;
    }
    let bar = ((u - MOSAIC_U.0) / 2.0).floor() as i32 & 1;
    Some(
        if y == 15 || y == 19 || u < MOSAIC_U.0 + 1.0 || u >= MOSAIC_U.1 - 1.0 {
            TRIM
        } else if y == 16 {
            YELLOW_TERRACOTTA
        } else if y == 18 {
            [GLAZE_BLUE, CYAN_TERRACOTTA][bar as usize]
        } else if bar == 0 {
            ORANGE_TERRACOTTA
        } else {
            GLAZE_BLUE
        },
    )
}

fn wall_block(y: i32) -> Block {
    match y {
        0..=4 => STONE,
        5..=10 => RED,
        11 => TRIM,
        12..=16 => CREAM,
        _ => KHAKI,
    }
}

pub fn build() -> PalettizedSchematic {
    let (sn, cs) = TURN_DEG.to_radians().sin_cos();
    let to_frame = |x: i32, z: i32| {
        let (a, bb) = (f64::from(x) + 0.5 - ANCHOR_X, f64::from(z) + 0.5 - ANCHOR_Z);
        (
            (cs * a + sn * bb + PIV.0) as f32,
            (-sn * a + cs * bb + PIV.1) as f32,
        )
    };
    let to_world = |u: f64, v: f64| {
        let (a, bb) = (u - PIV.0, v - PIV.1);
        (
            (cs * a - sn * bb + ANCHOR_X).floor() as i32,
            (sn * a + cs * bb + ANCHOR_Z).floor() as i32,
        )
    };
    let idx = |x: i32, z: i32| (z * GRID_W + x) as usize;
    let mut top = vec![0i32; (GRID_W * GRID_D) as usize];
    for z in 0..GRID_D {
        for x in 0..GRID_W {
            let (u, v) = to_frame(x, z);
            top[idx(x, z)] = top_at(u, v);
        }
    }
    // Soften single-cell spikes and pits of the rasterised OSM roof planes (interior cells only).
    let raw = top.clone();
    for z in 1..GRID_D - 1 {
        for x in 1..GRID_W - 1 {
            let mut acc = 0;
            let mut full = true;
            for dz in -1..=1 {
                for dx in -1..=1 {
                    let t = raw[idx(x + dx, z + dz)];
                    full &= t > 0;
                    acc += t * (4 >> (dx.abs() + dz.abs()));
                }
            }
            if full {
                top[idx(x, z)] = (acc + 8) / 16;
            }
        }
    }
    let t_at = |x: i32, z: i32| {
        if x < 0 || z < 0 || x >= GRID_W || z >= GRID_D {
            0
        } else {
            top[idx(x, z)]
        }
    };
    let mut g = Grid::default();
    let maxy = top.iter().copied().max().unwrap_or(0);
    for y in 0..maxy {
        // Per layer: depth-1 cells (an air neighbour), their facing and whether a window opens there.
        let mut d1 = vec![false; (GRID_W * GRID_D) as usize];
        let mut open = vec![false; (GRID_W * GRID_D) as usize];
        for z in 0..GRID_D {
            for x in 0..GRID_W {
                if t_at(x, z) <= y {
                    continue;
                }
                let (mut ax, mut az) = (0i32, 0i32);
                for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    if t_at(x + dx, z + dz) <= y {
                        ax += dx;
                        az += dz;
                    }
                }
                if ax == 0 && az == 0 {
                    continue;
                }
                d1[idx(x, z)] = true;
                let (u, v) = to_frame(x, z);
                let (fu, fv) = (
                    cs * f64::from(ax) + sn * f64::from(az),
                    -sn * f64::from(ax) + cs * f64::from(az),
                );
                let (along, front) = if fv.abs() >= fu.abs() {
                    (u, fv > 0.0)
                } else {
                    (v, false)
                };
                let m = (along.floor() as i32).rem_euclid(4);
                let rows = (7..=8).contains(&y) || (13..=14).contains(&y) || (18..=19).contains(&y);
                let door = front
                    && f64::from(v) > FRONT_V - 1.8
                    && (44.8..48.8).contains(&u)
                    && (1..=4).contains(&y);
                if (rows && (1..=2).contains(&m) && y < t_at(x, z) - 2) || door {
                    open[idx(x, z)] = true;
                }
            }
        }
        for z in 0..GRID_D {
            for x in 0..GRID_W {
                let t = t_at(x, z);
                if t <= y {
                    continue;
                }
                let (u, v) = to_frame(x, z);
                let outer = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .iter()
                    .any(|&(dx, dz)| t_at(x + dx, z + dz) == 0);
                let roofy = y >= 21 || (y >= t - 2 && !outer);
                let near = |p: &Vec<bool>| {
                    [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(dx, dz)| {
                        let (nx, nz) = (x + dx, z + dz);
                        nx >= 0 && nz >= 0 && nx < GRID_W && nz < GRID_D && p[idx(nx, nz)]
                    })
                };
                if y == 0 {
                    g.set(x, 0, z, b(STONE));
                } else if roofy {
                    // Red glazed tile with one blue band at layer 21 (the lozenge pattern read as blotches on the stepped roofs).
                    let blk = if y == 21 && t > 21 {
                        GLAZE_BLUE
                    } else {
                        ROOF_RED
                    };
                    // Roof skin two thick, hollow below, solid where it is a wall of the roof volume.
                    if y >= t - 2 || d1[idx(x, z)] || near(&d1) {
                        g.set(x, y, z, b(blk));
                    }
                } else if d1[idx(x, z)] {
                    let mut blk = if open[idx(x, z)] {
                        GLASS_DARK
                    } else if y == 20 {
                        TRIM
                    } else {
                        wall_block(y)
                    };
                    if let Some(m) = mosaic(u, v, y) {
                        blk = m;
                    }
                    g.set(x, y, z, b(blk));
                } else if near(&d1) {
                    // Second wall layer: dark glass behind an open window cell, wall block elsewhere.
                    g.set(x, y, z, b(mosaic(u, v, y).unwrap_or(wall_block(y))));
                }
            }
        }
    }
    // Four oriels with copper domes over the entrance canopy, and the canopy itself.
    let put_frame = |g: &mut Grid, u0: f64, u1: f64, v0: f64, v1: f64, y: i32, blk: Block| {
        let mut u = u0;
        while u < u1 {
            let mut v = v0;
            while v < v1 {
                let (x, z) = to_world(u, v);
                g.set(x, y, z, b(blk));
                v += 0.5;
            }
            u += 0.5;
        }
    };
    for cu in [42.5, 45.5, 48.5, 51.5] {
        for y in 5..=10 {
            let blk = match y {
                5 | 10 => TRIM,
                _ => GLASS_DARK,
            };
            put_frame(&mut g, cu - 1.3, cu + 1.3, FRONT_V, FRONT_V + 1.6, y, blk);
        }
        for (y, r) in [(11, 1.5f64), (12, 0.8)] {
            let mut du = -r;
            while du <= r {
                let mut dv = -r;
                while dv <= r {
                    if du * du + dv * dv <= r * r {
                        let (x, z) = to_world(cu + du, FRONT_V + 0.8 + dv);
                        g.set(x, y, z, b(COPPER));
                    }
                    dv += 0.5;
                }
                du += 0.5;
            }
        }
    }
    put_frame(
        &mut g,
        42.7,
        50.9,
        FRONT_V,
        FRONT_V + 2.6,
        4,
        GRAY_STAINED_GLASS,
    );
    // Gilded finials on the corner pavilion pyramids.
    for (u, v) in [(23.6, 42.6), (70.05, 42.55)] {
        let (x, z) = to_world(u, v);
        let t = t_at(x, z);
        for y in t..t + 3 {
            g.set(x, y, z, b(GOLD_BLOCK));
        }
    }
    finish(&g)
}
