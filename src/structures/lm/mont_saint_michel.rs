//! Mont-Saint-Michel Abbey (tidal island, Normandy) (Q651388) at one block per metre, x east, y up, z south.
//!
//! Sources: OSM building:part ways of the abbey (church 322437078, nave/transept/choir roofs, crossing tower,
//! La Merveille 322436982, cloister relation 4491639, logis, Belle Chaise, Tour Perrine; ODbL); en/fr
//! Wikipedia (Romanesque church, Flamboyant choir 1446-1523, La Merveille 1211-1228 about 40 m high,
//! Paul Gout's neo-Gothic spire 1892-1897 with Fremiet's gilded St Michael, 3.5 m, spire 32 m);
//! Wikidata Q651388 (CC0). Heights above the highest rock under each part (est. where OSM has none).
//! This version rasterises the OSM
//! polygons straight into the world grid (the church axis is 19 degrees off the cardinal axes, no turn),
//! so facing is right by construction. The rock itself is terrain (on_terrain).

use super::kit::*;

pub const LAT: f64 = 48.63611;
pub const LON: f64 = -1.51139;
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 322437078),
    ("way", 322436985),
    ("way", 949676060),
    ("way", 949661736),
    ("way", 322436982),
    ("way", 322437048),
    ("way", 322437049),
    ("way", 322437000),
    ("way", 777804804),
    ("way", 777804806),
    ("way", 777804807),
    ("way", 777804808),
    ("way", 777804809),
    ("way", 777804810),
    ("way", 777857363),
    ("way", 777857365),
    ("way", 777857366),
    ("way", 778037045),
    ("way", 778234244),
    ("way", 778234245),
    ("way", 778234246),
    ("way", 778234247),
    ("way", 778234248),
    ("way", 778234249),
    ("way", 778234250),
    ("way", 778234251),
    ("way", 778234252),
    ("way", 949661739),
    ("way", 949676058),
    ("way", 777857362),
    ("way", 777857364),
    ("way", 322437071),
    ("way", 322436984),
    ("relation", 4491648),
    ("relation", 4491639),
];
/// Model cell of the site point: east + OX, south + OZ.
const OX: i32 = 80;
const OZ: i32 = 64;
pub const ANCHOR_X: f64 = OX as f64;
pub const ANCHOR_Z: f64 = OZ as f64;
pub const GROUND_Y: i32 = 2;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
pub const SUPPRESS_HALF_X: f64 = 0.0;
pub const SUPPRESS_HALF_Z: f64 = 0.0;
pub const REACH_M: i32 = 70;
pub const HEIGHT: i32 = 82;

const WALL: Block = STONE_BRICKS;
const TRIM: Block = POLISHED_ANDESITE;
const PLINTH: Block = STONE_BRICKS;
const ROOF: Block = DEEPSLATE_TILES;
const ROOF_SLAB: Block = DEEPSLATE_TILE_SLAB;
const GLASS: Block = BLACK_STAINED_GLASS;
const GOLD: Block = GOLD_BLOCK;

/// One OSM building part: polygon (east, south m from the site point), its min-area rectangle
/// (centre, long-axis bearing, half extents), height above the rock, roof shape
/// (G gable, C cone, F flat), roof height.
struct P {
    id: u64,
    poly: &'static [(f64, f64)],
    c: (f64, f64),
    ang: f64,
    hu: f64,
    hv: f64,
    h: f64,
    minh: f64,
    rh: f64,
    shape: char,
    across: bool,
}

/// Cloister courtyard (relation 4491639): open to the sky inside La Merveille.
const CLOISTER: &[(f64, f64)] = &[
    (-37.4, -24.4),
    (-37.8, -22.9),
    (-35.8, -19.6),
    (-33.9, -13.6),
    (-35.8, -8.4),
    (-35.1, -4.1),
    (-32.4, -4.8),
    (-31.7, -5.0),
    (-6.6, -12.1),
    (-6.9, -13.7),
    (-7.0, -14.5),
    (-8.8, -24.0),
    (-9.1, -25.4),
    (-10.5, -32.7),
    (-36.0, -27.6),
];

const PARTS: &[P] = &[
    P {
        id: 778234244,
        poly: &[(-22.4, 28.6), (-16.8, 26.7), (-15.3, 31.2), (-20.9, 33.0)],
        c: (-18.85, 29.88),
        ang: 161.6,
        hu: 2.96,
        hv: 2.37,
        h: 6.0,
        minh: 0.0,
        rh: 0.0,
        shape: 'F',
        across: false,
    },
    P {
        id: 322437000,
        poly: &[
            (25.4, 5.1),
            (28.9, 5.2),
            (29.9, 5.3),
            (30.8, 5.3),
            (38.4, 4.8),
            (38.8, 4.3),
            (45.6, 6.3),
            (45.6, 5.8),
            (45.9, 1.7),
            (46.4, -6.4),
            (44.1, -6.7),
            (44.3, -5.0),
            (43.7, -5.0),
            (42.4, -5.0),
            (40.9, -5.1),
            (39.2, -5.2),
            (39.3, -6.6),
            (38.8, -6.7),
            (37.9, -6.7),
            (38.0, -6.3),
            (36.8, -6.4),
            (36.0, -6.4),
            (34.0, -6.4),
            (34.1, -6.0),
            (33.6, -6.0),
            (32.3, -6.1),
            (32.3, -5.8),
            (27.5, -6.1),
            (27.0, -5.6),
            (27.5, -5.0),
            (26.4, -3.9),
            (26.7, -3.2),
            (27.8, -3.2),
            (27.7, -2.1),
            (26.7, -2.3),
            (26.2, -1.3),
            (27.2, 0.1),
            (26.5, 0.6),
            (25.7, -0.1),
            (24.4, 0.5),
            (23.6, 1.8),
            (23.7, 2.0),
            (24.7, 3.5),
            (25.7, 3.6),
        ],
        c: (34.91, -0.78),
        ang: 3.4,
        hu: 11.14,
        hv: 6.44,
        h: 9.0,
        minh: 0.0,
        rh: 3.0,
        shape: 'G',
        across: false,
    },
    P {
        id: 949661739,
        poly: &[
            (-13.7, 26.3),
            (-12.2, 25.9),
            (-8.0, 24.9),
            (-7.4, 27.1),
            (-6.4, 26.8),
            (-6.1, 27.8),
            (-7.1, 28.1),
            (-6.9, 28.7),
            (-5.9, 29.5),
            (-6.3, 30.2),
            (-7.0, 29.7),
            (-8.9, 30.3),
            (-8.8, 30.9),
            (-9.6, 31.1),
            (-9.7, 30.5),
            (-11.7, 31.0),
            (-11.9, 31.7),
            (-13.1, 31.3),
            (-12.4, 30.3),
            (-13.5, 27.0),
            (-13.6, 26.7),
        ],
        c: (-9.90, 28.29),
        ang: 166.6,
        hu: 3.81,
        hv: 2.86,
        h: 9.0,
        minh: 0.0,
        rh: 3.0,
        shape: 'G',
        across: false,
    },
    P {
        id: 949676058,
        poly: &[
            (-40.8, 33.3),
            (-39.8, 32.9),
            (-39.2, 32.7),
            (-38.7, 32.5),
            (-29.9, 29.3),
            (-30.2, 28.4),
            (-28.0, 27.9),
            (-26.8, 31.7),
            (-25.4, 36.1),
            (-24.4, 39.2),
            (-24.2, 39.7),
            (-28.2, 40.1),
            (-29.4, 36.3),
            (-35.9, 39.5),
            (-37.4, 40.2),
        ],
        c: (-32.71, 35.83),
        ang: 162.1,
        hu: 6.92,
        hv: 6.30,
        h: 9.0,
        minh: 0.0,
        rh: 3.0,
        shape: 'G',
        across: false,
    },
    P {
        id: 322437048,
        poly: &[
            (25.0, 16.2),
            (25.9, 14.5),
            (29.1, 8.1),
            (30.4, 5.8),
            (30.8, 5.3),
            (38.4, 4.8),
            (36.5, 8.1),
            (35.8, 9.5),
            (35.4, 10.2),
            (35.1, 10.7),
            (34.9, 11.0),
            (33.6, 13.7),
            (32.0, 16.8),
            (29.4, 21.8),
            (24.8, 18.7),
            (25.4, 18.0),
            (25.5, 17.1),
        ],
        c: (30.95, 11.74),
        ang: 117.9,
        hu: 9.62,
        hv: 3.34,
        h: 10.0,
        minh: 0.0,
        rh: 3.0,
        shape: 'G',
        across: false,
    },
    P {
        id: 322437049,
        poly: &[
            (-10.3, 38.2),
            (-10.4, 37.9),
            (-10.7, 36.4),
            (-10.7, 36.1),
            (-9.7, 35.9),
            (-9.2, 35.8),
            (-1.2, 34.3),
            (0.4, 33.7),
            (4.4, 32.2),
            (5.2, 31.9),
            (5.4, 32.2),
            (7.2, 31.1),
            (11.9, 28.2),
            (17.8, 23.4),
            (23.6, 18.7),
            (24.8, 18.7),
            (29.4, 21.8),
            (28.6, 23.2),
            (30.5, 25.3),
            (31.6, 26.5),
            (32.4, 27.4),
            (19.7, 36.9),
            (19.2, 36.3),
            (19.8, 35.7),
            (17.4, 32.8),
            (8.3, 37.9),
            (5.9, 39.0),
            (6.5, 40.4),
            (5.6, 40.8),
            (5.0, 39.4),
            (2.3, 40.6),
            (0.9, 39.6),
            (-1.0, 40.3),
            (-1.3, 42.1),
            (-8.4, 43.3),
            (-8.1, 44.8),
            (-9.1, 44.9),
            (-9.4, 43.4),
            (-10.8, 43.7),
            (-11.0, 42.7),
            (-9.5, 42.4),
        ],
        c: (9.75, 33.26),
        ang: 155.4,
        hu: 23.03,
        hv: 7.46,
        h: 10.0,
        minh: 0.0,
        rh: 3.0,
        shape: 'G',
        across: false,
    },
    P {
        id: 777857362,
        poly: &[(-44.4, 11.5), (-47.6, 2.8), (-36.6, -1.2), (-33.4, 7.5)],
        c: (-40.50, 5.15),
        ang: 160.0,
        hu: 5.87,
        hv: 4.63,
        h: 10.0,
        minh: 0.0,
        rh: 3.0,
        shape: 'G',
        across: false,
    },
    P {
        id: 322437071,
        poly: &[
            (36.5, 8.1),
            (36.9, 8.8),
            (37.3, 9.4),
            (38.0, 9.4),
            (38.6, 9.0),
            (40.7, 9.5),
            (40.0, 11.0),
            (42.8, 12.1),
            (43.0, 10.8),
            (41.6, 10.2),
            (42.4, 6.2),
            (45.6, 6.3),
            (38.8, 4.3),
            (38.4, 4.8),
        ],
        c: (40.81, 7.72),
        ang: 25.0,
        hu: 3.74,
        hv: 3.31,
        h: 12.0,
        minh: 0.0,
        rh: 5.0,
        shape: 'C',
        across: false,
    },
    P {
        id: 322436982,
        poly: &[
            (32.9, -22.5),
            (32.0, -23.8),
            (32.7, -24.7),
            (33.2, -22.7),
            (35.0, -21.5),
            (36.2, -21.7),
            (37.6, -22.0),
            (38.6, -23.9),
            (38.2, -26.0),
            (36.1, -27.0),
            (34.0, -26.6),
            (32.4, -26.5),
            (31.6, -30.9),
            (32.7, -31.0),
            (32.7, -32.5),
            (31.1, -32.3),
            (30.3, -36.6),
            (32.0, -37.0),
            (31.7, -38.5),
            (30.1, -38.1),
            (29.5, -39.8),
            (28.2, -39.5),
            (28.4, -38.2),
            (-1.8, -33.0),
            (-3.6, -32.7),
            (-4.8, -32.4),
            (-5.4, -32.3),
            (-7.4, -31.7),
            (-7.6, -34.2),
            (-9.8, -33.8),
            (-9.5, -32.9),
            (-10.5, -32.7),
            (-12.8, -32.3),
            (-13.2, -33.7),
            (-14.7, -33.5),
            (-14.2, -32.0),
            (-16.8, -31.5),
            (-17.0, -33.1),
            (-18.7, -32.7),
            (-18.2, -31.3),
            (-20.6, -30.7),
            (-20.9, -32.5),
            (-22.1, -32.2),
            (-21.7, -30.4),
            (-24.6, -30.0),
            (-24.9, -32.1),
            (-30.2, -31.1),
            (-29.9, -29.2),
            (-32.3, -28.7),
            (-32.7, -30.5),
            (-33.9, -30.4),
            (-33.7, -28.5),
            (-36.0, -27.6),
            (-36.3, -29.6),
            (-43.8, -28.2),
            (-43.5, -27.0),
            (-42.8, -24.0),
            (-42.7, -23.3),
            (-40.4, -24.4),
            (-39.8, -22.1),
            (-37.8, -22.9),
            (-37.5, -22.2),
            (-36.9, -20.6),
            (-36.0, -18.5),
            (-33.9, -13.6),
            (-36.8, -12.0),
            (-43.6, -8.6),
            (-41.5, -1.5),
            (-36.5, 8.2),
            (-34.0, 7.3),
            (-33.0, 7.0),
            (-29.0, 5.7),
            (-27.3, 5.1),
            (-23.1, 3.7),
            (-21.7, 3.3),
            (-18.2, 2.1),
            (-16.8, 1.6),
            (-15.0, 1.0),
            (-18.3, -8.2),
            (-8.8, -11.4),
            (-6.7, -5.7),
            (-1.5, -6.7),
            (-1.6, -7.9),
            (-1.8, -8.6),
            (-1.6, -8.9),
            (-2.2, -9.4),
            (-2.5, -9.1),
            (-2.9, -9.4),
            (-3.2, -9.5),
            (-3.7, -9.6),
            (-4.1, -9.5),
            (-4.1, -9.9),
            (-3.5, -9.9),
            (-3.6, -10.4),
            (1.7, -11.4),
            (1.7, -11.0),
            (2.4, -11.0),
            (2.3, -11.5),
            (6.4, -12.2),
            (6.5, -11.8),
            (7.2, -11.9),
            (7.1, -12.3),
            (11.5, -13.1),
            (11.6, -12.6),
            (12.2, -12.7),
            (12.2, -13.2),
            (15.6, -13.9),
            (15.7, -13.3),
            (16.2, -13.4),
            (16.2, -14.0),
            (27.0, -15.9),
            (26.2, -20.7),
            (28.3, -21.2),
            (28.6, -21.3),
            (29.2, -21.5),
            (30.8, -21.9),
            (32.1, -22.3),
        ],
        c: (-4.37, -21.91),
        ang: 161.6,
        hu: 41.68,
        hv: 18.44,
        h: 13.0,
        minh: 0.0,
        rh: 6.0,
        shape: 'G',
        across: false,
    },
    P {
        id: 322437078,
        poly: &[
            (-1.5, -6.7),
            (-0.6, -7.0),
            (-0.9, -8.1),
            (0.6, -8.6),
            (0.9, -7.7),
            (3.3, -8.4),
            (2.9, -9.5),
            (4.3, -10.1),
            (4.7, -9.0),
            (7.5, -10.0),
            (7.9, -10.1),
            (8.5, -10.9),
            (9.3, -10.4),
            (9.8, -10.5),
            (9.9, -10.2),
            (13.9, -9.8),
            (14.7, -9.7),
            (14.9, -10.8),
            (16.5, -11.0),
            (16.6, -10.0),
            (18.0, -10.1),
            (18.4, -11.1),
            (19.6, -10.7),
            (19.2, -9.8),
            (20.2, -8.7),
            (21.2, -9.3),
            (22.0, -8.1),
            (21.0, -7.5),
            (21.2, -6.3),
            (21.7, -6.2),
            (21.7, -5.9),
            (21.8, -5.7),
            (22.1, -5.6),
            (22.5, -5.5),
            (23.3, -5.5),
            (23.3, -6.4),
            (24.7, -6.3),
            (24.6, -5.2),
            (25.8, -4.7),
            (26.7, -5.8),
            (27.0, -5.6),
            (27.5, -5.0),
            (26.4, -3.9),
            (26.7, -3.2),
            (27.8, -3.2),
            (27.7, -2.1),
            (26.7, -2.3),
            (26.2, -1.3),
            (27.2, 0.1),
            (26.5, 0.6),
            (25.7, -0.1),
            (24.4, 0.5),
            (23.6, 1.8),
            (23.7, 2.0),
            (24.7, 3.5),
            (25.7, 3.6),
            (25.4, 5.1),
            (25.0, 6.3),
            (26.0, 6.8),
            (25.3, 8.0),
            (24.3, 7.3),
            (23.0, 8.2),
            (23.4, 9.1),
            (22.5, 9.4),
            (22.6, 10.9),
            (23.7, 11.4),
            (23.3, 12.5),
            (21.3, 11.8),
            (20.6, 12.6),
            (21.8, 14.3),
            (20.8, 15.0),
            (20.3, 14.1),
            (19.2, 14.5),
            (18.7, 15.6),
            (17.7, 15.1),
            (14.4, 16.3),
            (14.8, 17.8),
            (14.3, 18.8),
            (13.2, 18.3),
            (12.7, 17.0),
            (10.3, 17.7),
            (10.8, 19.1),
            (10.4, 20.1),
            (9.6, 19.7),
            (9.0, 18.2),
            (8.7, 18.3),
            (9.3, 19.8),
            (9.0, 20.6),
            (8.6, 20.5),
            (8.2, 21.9),
            (9.2, 24.8),
            (8.2, 25.2),
            (8.6, 26.3),
            (6.7, 27.0),
            (6.3, 25.8),
            (3.2, 27.0),
            (3.5, 28.0),
            (1.7, 28.7),
            (1.3, 27.6),
            (-1.7, 28.8),
            (-1.4, 29.7),
            (-4.3, 30.7),
            (-5.0, 28.1),
            (-4.2, 27.9),
            (-5.0, 24.9),
            (-5.3, 23.8),
            (-6.3, 21.3),
            (-6.0, 20.4),
            (-6.3, 19.7),
            (-6.8, 19.4),
            (-7.5, 17.5),
            (-8.4, 17.8),
            (-10.1, 18.4),
            (-19.5, 21.8),
            (-29.2, 25.3),
            (-30.5, 25.7),
            (-30.8, 24.7),
            (-31.0, 24.7),
            (-31.2, 24.3),
            (-31.6, 24.4),
            (-31.8, 23.7),
            (-31.4, 23.6),
            (-31.5, 23.4),
            (-31.3, 23.4),
            (-31.5, 22.9),
            (-31.6, 22.4),
            (-31.8, 22.5),
            (-31.9, 22.3),
            (-32.2, 22.5),
            (-32.4, 21.8),
            (-32.1, 21.7),
            (-32.2, 21.4),
            (-32.0, 21.4),
            (-32.6, 19.6),
            (-32.9, 18.5),
            (-33.2, 17.7),
            (-33.4, 17.8),
            (-33.5, 17.6),
            (-33.8, 17.7),
            (-34.0, 17.1),
            (-33.7, 17.0),
            (-33.8, 16.8),
            (-33.8, 16.2),
            (-33.9, 15.8),
            (-34.1, 15.9),
            (-34.1, 15.7),
            (-34.5, 15.8),
            (-34.7, 15.1),
            (-34.4, 15.0),
            (-34.5, 14.5),
            (-34.3, 14.5),
            (-35.4, 11.5),
            (-35.8, 11.1),
            (-36.0, 11.2),
            (-36.4, 10.5),
            (-36.0, 10.3),
            (-36.1, 10.0),
            (-35.9, 9.8),
            (-36.5, 8.2),
            (-34.0, 7.3),
            (-33.0, 7.0),
            (-29.0, 5.7),
            (-27.3, 5.1),
            (-23.1, 3.7),
            (-21.7, 3.3),
            (-16.8, 1.6),
            (-15.0, 1.0),
            (-18.3, -8.2),
            (-8.8, -11.4),
            (-6.7, -5.7),
        ],
        c: (-4.35, 9.65),
        ang: 0.0,
        hu: 32.15,
        hv: 21.05,
        h: 13.0,
        minh: 0.0,
        rh: 0.0,
        shape: 'F',
        across: false,
    },
    P {
        id: 777857363,
        poly: &[
            (-3.0, 22.6),
            (-12.8, -4.7),
            (2.3, -10.3),
            (9.9, -8.8),
            (16.0, -3.9),
            (18.5, 3.0),
            (17.3, 10.9),
            (12.1, 16.7),
        ],
        c: (4.68, 4.33),
        ang: 70.1,
        hu: 14.56,
        hv: 13.45,
        h: 13.0,
        minh: 0.0,
        rh: 0.0,
        shape: 'F',
        across: false,
    },
    P {
        id: 777857365,
        poly: &[(-37.6, 30.5), (-44.4, 11.5), (-22.7, 3.7), (-15.9, 22.7)],
        c: (-30.15, 17.10),
        ang: 160.2,
        hu: 11.54,
        hv: 10.09,
        h: 17.0,
        minh: 0.0,
        rh: 6.5,
        shape: 'G',
        across: false,
    },
    P {
        id: 777857364,
        poly: &[(-41.0, 15.6), (-37.6, 25.1), (-39.3, 25.7), (-42.7, 16.2)],
        c: (-40.15, 20.65),
        ang: 70.3,
        hu: 5.05,
        hv: 0.90,
        h: 21.0,
        minh: 0.0,
        rh: 4.0,
        shape: 'G',
        across: false,
    },
    P {
        id: 777804806,
        poly: &[(-14.5, -9.3), (-1.4, 27.3), (-12.8, 31.4), (-25.9, -5.2)],
        c: (-13.65, 11.05),
        ang: 70.3,
        hu: 19.45,
        hv: 6.06,
        h: 24.0,
        minh: 0.0,
        rh: 8.0,
        shape: 'G',
        across: false,
    },
    P {
        id: 778234245,
        poly: &[(-9.1, -5.4), (0.8, 20.3), (-0.1, 20.6), (-9.9, -5.1)],
        c: (-4.59, 7.62),
        ang: 68.9,
        hu: 13.77,
        hv: 0.47,
        h: 26.0,
        minh: 0.0,
        rh: 0.0,
        shape: 'F',
        across: false,
    },
    P {
        id: 778234246,
        poly: &[(-3.2, -7.5), (6.7, 18.2), (5.8, 18.5), (-4.0, -7.2)],
        c: (1.31, 5.52),
        ang: 68.9,
        hu: 13.77,
        hv: 0.47,
        h: 26.0,
        minh: 0.0,
        rh: 0.0,
        shape: 'F',
        across: false,
    },
    P {
        id: 778234247,
        poly: &[(6.2, 6.6), (16.9, 9.4), (16.7, 10.2), (6.0, 7.4)],
        c: (11.45, 8.40),
        ang: 14.7,
        hu: 5.53,
        hv: 0.41,
        h: 26.0,
        minh: 0.0,
        rh: 0.0,
        shape: 'F',
        across: false,
    },
    P {
        id: 778234248,
        poly: &[(3.3, 1.0), (9.9, -8.1), (10.7, -7.5), (4.0, 1.5)],
        c: (7.00, -3.26),
        ang: 126.0,
        hu: 5.62,
        hv: 0.50,
        h: 26.0,
        minh: 0.0,
        rh: 0.0,
        shape: 'F',
        across: false,
    },
    P {
        id: 778234249,
        poly: &[(0.9, 0.8), (2.2, -9.1), (3.1, -8.9), (1.7, 0.9)],
        c: (2.01, -4.09),
        ang: 97.5,
        hu: 4.99,
        hv: 0.46,
        h: 26.0,
        minh: 0.0,
        rh: 0.0,
        shape: 'F',
        across: false,
    },
    P {
        id: 778234250,
        poly: &[(4.6, 8.6), (12.1, 15.4), (11.5, 16.0), (4.0, 9.3)],
        c: (8.04, 12.34),
        ang: 42.2,
        hu: 5.06,
        hv: 0.46,
        h: 26.0,
        minh: 0.0,
        rh: 0.0,
        shape: 'F',
        across: false,
    },
    P {
        id: 778234251,
        poly: &[(5.9, 3.0), (5.4, 2.2), (15.2, -3.7), (15.7, -3.0)],
        c: (10.55, -0.40),
        ang: 148.5,
        hu: 5.75,
        hv: 0.47,
        h: 26.0,
        minh: 0.0,
        rh: 0.0,
        shape: 'F',
        across: false,
    },
    P {
        id: 778234252,
        poly: &[(6.4, 4.4), (17.7, 2.7), (17.9, 3.6), (6.5, 5.2)],
        c: (12.14, 3.94),
        ang: 172.0,
        hu: 5.76,
        hv: 0.46,
        h: 26.0,
        minh: 0.0,
        rh: 0.0,
        shape: 'F',
        across: false,
    },
    P {
        id: 777804810,
        poly: &[(-41.0, 15.6), (-21.1, 8.4), (-17.7, 17.9), (-37.6, 25.1)],
        c: (-29.35, 16.75),
        ang: 160.1,
        hu: 10.60,
        hv: 5.05,
        h: 27.0,
        minh: 0.0,
        rh: 6.0,
        shape: 'G',
        across: false,
    },
    P {
        id: 777804807,
        poly: &[(-11.2, -0.4), (-4.5, 18.7), (-15.9, 22.7), (-22.7, 3.7)],
        c: (-13.55, 11.18),
        ang: 70.4,
        hu: 10.12,
        hv: 6.10,
        h: 28.0,
        minh: 0.0,
        rh: 7.0,
        shape: 'G',
        across: false,
    },
    P {
        id: 778037045,
        poly: &[
            (-17.6, 22.2),
            (-16.3, 21.7),
            (-14.9, 22.3),
            (-14.4, 23.6),
            (-14.9, 25.0),
            (-16.3, 25.5),
            (-17.6, 24.9),
            (-18.2, 23.6),
        ],
        c: (-16.26, 23.62),
        ang: 23.2,
        hu: 1.79,
        hv: 1.75,
        h: 28.0,
        minh: 0.0,
        rh: 5.0,
        shape: 'C',
        across: false,
    },
    P {
        id: 777804804,
        poly: &[
            (1.3, 0.6),
            (3.7, 1.0),
            (5.7, 2.6),
            (6.6, 4.8),
            (6.2, 7.3),
            (4.6, 9.2),
            (2.3, 10.1),
            (-0.2, 9.7),
            (-2.2, 8.1),
            (-3.0, 5.9),
            (-2.6, 3.5),
            (-1.1, 1.5),
        ],
        c: (1.81, 5.36),
        ang: 9.5,
        hu: 4.65,
        hv: 4.61,
        h: 38.0,
        minh: 0.0,
        rh: 6.0,
        shape: 'C',
        across: false,
    },
    P {
        id: 777804808,
        poly: &[(-5.9, 13.1), (-9.0, 4.5), (0.1, 1.0), (3.4, 9.7)],
        c: (-2.88, 7.11),
        ang: 159.2,
        hu: 4.95,
        hv: 4.65,
        h: 38.0,
        minh: 0.0,
        rh: 6.0,
        shape: 'G',
        across: false,
    },
    P {
        id: 777804809,
        poly: &[(-17.9, 19.0), (-22.0, 7.7), (-9.5, 3.2), (-5.5, 14.5)],
        c: (-13.71, 11.11),
        ang: 160.2,
        hu: 6.64,
        hv: 6.01,
        h: 47.0,
        minh: 0.0,
        rh: 0.0,
        shape: 'F',
        across: false,
    },
];

fn inside(poly: &[(f64, f64)], x: f64, z: f64) -> bool {
    let mut in_ = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[j]);
        if (a.1 > z) != (b.1 > z) && x < (b.0 - a.0) * (z - a.1) / (b.1 - a.1) + a.0 {
            in_ = !in_;
        }
        j = i;
    }
    in_
}

impl P {
    fn eave(&self) -> f64 {
        self.h - self.rh
    }

    /// Local (u along the long axis, v across) metres of a world point.
    fn local(&self, x: f64, z: f64) -> (f64, f64) {
        let (s, c) = self.ang.to_radians().sin_cos();
        let (dx, dz) = (x - self.c.0, z - self.c.1);
        (c * dx + s * dz, -s * dx + c * dz)
    }

    /// Roof height in metres above the eave at a point.
    fn roof_at(&self, x: f64, z: f64) -> f64 {
        let (mut u, mut v) = self.local(x, z);
        let (mut hu, mut hv) = (self.hu, self.hv);
        if self.across && self.shape == 'G' {
            (u, v, hu, hv) = (v, u, hv, hu);
        }
        let (nu, nv) = ((u / hu).abs().min(1.0), (v / hv).abs().min(1.0));
        let k = match self.shape {
            'G' => 1.0 - nv,
            'C' => 1.0 - (nu * nu + nv * nv).sqrt().min(1.0),
            _ => 0.0,
        };
        self.rh * k
    }
}

fn wall_part(_p: &P) -> Part {
    b(WALL)
}

fn roof_blocks(_p: &P) -> (Part, Part) {
    (b(ROOF), Part::Slab(ROOF_SLAB, false))
}

fn cell_centre(x: i32, z: i32) -> (f64, f64) {
    (f64::from(x - OX) + 0.5, f64::from(z - OZ) + 0.5)
}

fn y_of(h: f64) -> i32 {
    GROUND_Y + h.round() as i32
}

/// A wall cell remembered for the facade pass: its part, bay coordinate and level.
struct Wall {
    at: (i32, i32, i32),
    part: usize,
    bay: i32,
    rel: i32,
}

/// Walls of every part from `minh` to the eave, then its roof.
fn parts(g: &mut Grid) -> Vec<Wall> {
    let mut walls = Vec::new();
    for (i, p) in PARTS.iter().enumerate() {
        let r = p.hu.max(p.hv) + 1.5;
        let (x0, x1) = (
            (p.c.0 + f64::from(OX) - r).floor() as i32,
            (p.c.0 + f64::from(OX) + r).ceil() as i32,
        );
        let (z0, z1) = (
            (p.c.1 + f64::from(OZ) - r).floor() as i32,
            (p.c.1 + f64::from(OZ) + r).ceil() as i32,
        );
        let eave = p.eave();
        let (roof_full, roof_slab) = roof_blocks(p);
        for x in x0..=x1 {
            for z in z0..=z1 {
                let (wx, wz) = cell_centre(x, z);
                if !inside(p.poly, wx, wz) || (p.id == 322436982 && inside(CLOISTER, wx, wz)) {
                    continue;
                }
                let (u, v) = p.local(wx, wz);
                let round =
                    p.shape == 'C' || (p.hu < 5.0 && (p.hu - p.hv).abs() < 0.8 && p.poly.len() > 8);
                let bay = if round {
                    (v.atan2(u) * p.hu * 1.0).floor() as i32
                } else {
                    u.floor() as i32
                };
                // Footing under a part that stands on the ground.
                if p.minh < 0.5 {
                    for y in 0..GROUND_Y {
                        g.set(x, y, z, b(STONE));
                    }
                }
                let y_lo = y_of(p.minh);
                let y_hi = y_of(eave);
                let top_flat = p.shape == 'F';
                for y in y_lo..y_hi {
                    let rel = y - GROUND_Y;
                    let cap = top_flat && y == y_hi - 1;
                    let blk = if cap {
                        b(TRIM)
                    } else if rel < 3 && p.minh < 0.5 {
                        b(PLINTH)
                    } else {
                        wall_part(p)
                    };
                    g.set(x, y, z, blk);
                    if !cap {
                        walls.push(Wall {
                            at: (x, y, z),
                            part: i,
                            bay,
                            rel,
                        });
                    }
                }
                if p.rh > 0.0 {
                    let t = p.roof_at(wx, wz).min(p.rh - 0.01);
                    let n = t.floor() as i32;
                    for k in 0..n {
                        g.set(x, y_hi + k, z, roof_full);
                    }
                    if t - f64::from(n) >= 0.35 || n == 0 {
                        g.set(x, y_hi + n, z, roof_slab);
                    }
                }
            }
        }
    }
    walls
}

/// Facade: stringcourses and dark window bays on exposed wall cells.
fn facade(g: &mut Grid, walls: &[Wall]) {
    for w in walls {
        let p = &PARTS[w.part];
        let (x, y, z) = w.at;
        if p.hv < 2.4 {
            continue;
        }
        let Some(cur) = g.get(x, y, z) else { continue };
        if cur != wall_part(p) {
            continue;
        }
        let open = Dir::ALL.iter().any(|d| {
            let (dx, dz) = d.step();
            g.get(x + dx, y, z + dz).is_none()
        });
        if !open {
            continue;
        }
        let top = y_of(p.eave()) - GROUND_Y;
        if w.rel > 6 && w.rel % 12 == 0 || w.rel == top - 1 {
            g.set(x, y, z, b(TRIM));
        } else if w.rel >= 6 && w.rel < top - 3 && (w.rel - 6) % 6 < 2 && w.bay.rem_euclid(4) < 2 {
            g.set(x, y, z, b(GLASS));
        }
    }
}

/// Cloister floor (open courtyard): paving at ground level so no pit is dug.
fn cloister(g: &mut Grid) {
    for x in 0..=2 * OX {
        for z in 0..=2 * OZ {
            let (wx, wz) = cell_centre(x, z);
            if inside(CLOISTER, wx, wz) {
                for y in 0..GROUND_Y {
                    g.set(x, y, z, b(STONE));
                }
                g.set(x, GROUND_Y, z, b(PLINTH));
            }
        }
    }
}

/// Crossing tower top at 47 m; the neo-Gothic spire (32 m, 1897) rises from it as an octagonal taper,
/// then Fremiet's gilded Saint Michael (about 3.5 m) on the tip.
fn spire(g: &mut Grid) {
    let (cx, cz) = (-13.9_f64, 10.8_f64);
    let (ix, iz) = (cx.floor() as i32 + OX, cz.floor() as i32 + OZ);
    for k in 0..32 {
        let r = 3.6 * (1.0 - f64::from(k) / 34.0);
        let n = r.ceil() as i32;
        for dx in -n..=n {
            for dz in -n..=n {
                let (a, c) = (f64::from(dx.abs()), f64::from(dz.abs()));
                if a.max(c) <= r && a + c <= r * 1.45 {
                    g.set(ix + dx, y_of(47.0) + k, iz + dz, b(WALL));
                }
            }
        }
    }
    let top = y_of(47.0) + 32;
    for k in 0..3 {
        g.set(ix, top + k, iz, b(GOLD));
    }
    g.set(ix - 1, top + 1, iz, b(GOLD));
    g.set(ix + 1, top + 1, iz, b(GOLD));
}

fn model() -> Grid {
    let mut g = Grid::default();
    cloister(&mut g);
    let walls = parts(&mut g);
    facade(&mut g, &walls);
    spire(&mut g);
    g
}

pub fn build() -> PalettizedSchematic {
    finish(&model())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn height_matches() {
        let g = model();
        let ymax = g.cells.keys().map(|k| k.1).max().unwrap();
        assert_eq!(ymax + 1 - GROUND_Y, HEIGHT);
    }
}
