//! Hungarian Parliament Building (Orszaghaz, Budapest, Q11819) at one block per metre, x east, y up, z south.
//!
//! Sources: OSM relation 3199085 (outline 265.7 x 118.4 m on a 96.4 degree axis, i.e. the long axis runs
//! almost due north-south along the Danube; eight inner rings are the courtyards) plus its building:part
//! ways and relation 20591495 (heights: 27 m body, 31 m gables, 48.5 m chamber hips with 56.2 m corner
//! towers, 44 m end turrets, the two river-front octagon towers to 66.2 m, dome 75 m, spire 96 m);
//! en.wikipedia.org/wiki/Hungarian_Parliament_Building (268 x 123 m, 96 m high, Gothic Revival with a
//! Renaissance dome, 10 courtyards, main facade on the Danube); white limestone walls, red-orange
//! Zsolnay tile roofs (OSM roof:colour #bb7063, photographs).
//!
//! The plan is built square in its own frame (u along the long axis = +x, v toward the Danube = +z)
//! as a roof height field: narrow wings with 45 degree roofs measured from every wall (courtyards cut
//! out), cross gables, hip roofs, stone tower shafts; drawn as hollow one-block shells and turned onto
//! the real bearing with `kit::turn`. Everything slender or round (pinnacles, tower pyramids, octagon
//! cones, the dome with its drum, ribs, lantern and spire) is drawn afterwards in the world grid.

use super::kit::*;
use std::f64::consts::PI;

/// Point on the ground the model anchor is pinned to: the outline centroid.
pub const LAT: f64 = 47.507016;
pub const LON: f64 = 19.0457289;
/// Building parts of the landmark (they carry no `wikidata=Q11819`), replaced by the model.
pub const OSM_IDS: &[(&str, u64)] = &[
    ("relation", 20591495),
    ("way", 1503074708),
    ("way", 1503074697),
    ("way", 1503074704),
    ("way", 1503074625),
    ("way", 1503074709),
    ("way", 1503074705),
    ("way", 1503074645),
    ("way", 237397586),
    ("way", 1503074602),
    ("way", 237397585),
    ("way", 1503074701),
    ("way", 1503074699),
    ("way", 1503074646),
    ("way", 1503074711),
    ("way", 1503074712),
    ("way", 1503074647),
    ("way", 1503074700),
    ("way", 1503074663),
    ("way", 1503074644),
    ("way", 237520084),
    ("way", 237520079),
    ("way", 1503074643),
    ("way", 1503074702),
    ("way", 237520082),
    ("way", 1503074648),
    ("way", 1503074642),
    ("way", 237599083),
    ("way", 1503074710),
    ("way", 1503074662),
    ("way", 1503074706),
    ("way", 1308786810),
    ("way", 1503074614),
    ("way", 1503074698),
    ("way", 1503074641),
    ("way", 1503074707),
    ("way", 1503074683),
    ("way", 1503074703),
    ("way", 1308786811),
    ("way", 1503074696),
    ("way", 1503074640),
    ("way", 1503074695),
    ("way", 1503074639),
    ("way", 1503074684),
    ("way", 1503074649),
    ("way", 1503074665),
    ("way", 237599084),
    ("way", 1503074638),
    ("way", 1503074685),
    ("way", 1503074650),
    ("way", 1503074666),
    ("way", 1503074637),
    ("way", 237520069),
    ("way", 237520075),
    ("way", 1503074615),
    ("way", 237520072),
    ("way", 1503074624),
    ("way", 237599082),
    ("way", 1503074686),
    ("way", 1503074651),
    ("way", 1503074664),
    ("way", 1503074636),
    ("way", 1503074677),
    ("way", 1308786812),
    ("way", 1308786813),
    ("way", 1503074687),
    ("way", 1503074678),
    ("way", 1503074693),
    ("way", 1503074635),
    ("way", 1503074613),
    ("way", 1503074694),
    ("way", 1503074676),
    ("way", 1503074679),
    ("way", 1503074688),
    ("way", 1503074652),
    ("way", 1503074634),
    ("way", 1503074661),
    ("way", 1503074675),
    ("way", 1503074682),
    ("way", 1308786817),
    ("way", 1503074653),
    ("way", 1308786816),
    ("way", 1503074660),
    ("way", 1503074681),
    ("way", 1503074689),
    ("way", 1503074690),
    ("way", 1503074621),
    ("way", 1503074654),
    ("way", 1503074680),
    ("way", 1503074618),
    ("way", 1503074659),
    ("way", 237599085),
    ("way", 1503074622),
    ("way", 1503074633),
    ("way", 1503074674),
    ("way", 1503074655),
    ("way", 1503074658),
    ("way", 1503074623),
    ("way", 1503074619),
    ("way", 1503074632),
    ("way", 1503074673),
    ("way", 1503074656),
    ("way", 1503074657),
    ("way", 1503074631),
    ("way", 1503074672),
    ("way", 1503074620),
    ("way", 1308786814),
    ("way", 1308786815),
    ("way", 1503074610),
    ("way", 1503074691),
    ("way", 1503074692),
    ("way", 1503074611),
    ("way", 1503074630),
    ("way", 1503074671),
    ("way", 1503074604),
    ("way", 1503074629),
    ("way", 1503074670),
    ("way", 1503074616),
    ("way", 1503074628),
    ("way", 1503074669),
    ("way", 1503074609),
    ("way", 1503074612),
    ("way", 1503074627),
    ("way", 1503074668),
    ("way", 1503074626),
    ("way", 1503074667),
    ("way", 1503074608),
    ("way", 1503074607),
    ("way", 1503074603),
    ("way", 1503074617),
    ("way", 1503074605),
    ("way", 1503074606),
];
/// Model XZ that lands on (`LAT`, `LON`).
pub const ANCHOR_X: f64 = 55.0;
pub const ANCHOR_Z: f64 = 143.0;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 80.0;
pub const SUPPRESS_HALF_Z: f64 = 146.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 146;
pub const HEIGHT: i32 = 96;

const G: i32 = GROUND_Y;
/// Bearing of the long axis (degrees from east toward south) and the model-frame centroid.
const AXIS_DEG: f64 = 96.4;
const PIVOT: (f64, f64) = (150.0, 80.0);
const NX: i32 = 290;
const NZ: i32 = 132;

/// Wall height to the cornice (m) and the highest rise of the wing roofs above it (ridge 27 m, OSM body height).
const EAVE: i32 = 19;
const WING_RISE: i32 = 8;
/// Gable ridge height (m, OSM 31 m) and the slope of the gable flanks.
const GABLE_TOP: f64 = 31.0;
const GABLE_SLOPE: f64 = 1.6;
/// Dome: axis, terrace the drum stands on, drum apothem and top, dome springing radius and
/// apex (m), lantern base radius, lantern top, spire tip.
const DOME: (f64, f64) = (142.5, 87.5);
const TERRACE: i32 = 27;
const TERRACE_R: f64 = 13.6;
const DRUM_R: f64 = 12.7;
const DRUM_TOP: i32 = 48;
const DOME_R: f64 = 11.6;
const DOME_APEX: f64 = 75.0;
const LANTERN_R: f64 = 2.5;
const LANTERN_TOP: i32 = 82;
const SPIRE_TOP: i32 = 96;
/// Octagon tower spires on the river front: base and tip height (m), base radius.
const OCT_SPIRE: (i32, i32, f64) = (44, 66, 3.0);

// Palette.
const WALL: Block = CALCITE;
const TRIM: Block = SMOOTH_QUARTZ;
const BAND: Block = QUARTZ_BRICKS;
const PLINTH: Block = POLISHED_ANDESITE;
const ROOF: Block = BRICK;
const ROOF_STAIR: Block = BRICK_STAIRS;
const WINDOW: Block = TINTED_GLASS;
const SPIRE: Block = SMOOTH_QUARTZ;
const DOME_RIB: Block = SMOOTH_QUARTZ;
const DOME_PANEL: Block = CALCITE;
const GILT: Block = GOLD_BLOCK;

const K_ROOF: u8 = 1;
const K_STONE: u8 = 2;

type Pt = (f64, f64);

/// Mapped outline of relation 3199085 in the model frame (u along the long axis, v toward the Danube).
const OUTLINE: &[(f64, f64)] = &[
    (127.7, 7.0),
    (156.5, 7.1),
    (156.4, 12.6),
    (180.9, 12.5),
    (180.9, 27.9),
    (174.5, 28.0),
    (174.5, 33.5),
    (174.5, 39.0),
    (174.4, 44.6),
    (174.4, 50.1),
    (174.4, 55.6),
    (174.5, 61.2),
    (178.3, 61.1),
    (178.3, 65.6),
    (183.9, 65.5),
    (245.1, 65.5),
    (245.1, 55.8),
    (268.9, 55.9),
    (268.9, 65.5),
    (268.9, 80.6),
    (275.0, 80.6),
    (275.0, 88.0),
    (275.0, 95.4),
    (269.0, 95.3),
    (268.9, 110.8),
    (269.0, 120.5),
    (245.2, 120.4),
    (245.2, 114.4),
    (245.2, 113.0),
    (245.2, 110.9),
    (204.4, 110.8),
    (202.8, 110.9),
    (184.0, 111.0),
    (167.4, 111.0),
    (167.3, 113.2),
    (167.3, 115.0),
    (167.4, 116.6),
    (168.4, 116.6),
    (168.3, 117.6),
    (168.4, 124.4),
    (168.4, 125.4),
    (167.4, 125.4),
    (160.5, 125.4),
    (159.5, 125.4),
    (116.2, 125.5),
    (116.2, 116.6),
    (117.2, 116.6),
    (117.2, 111.1),
    (100.5, 111.0),
    (95.5, 111.1),
    (87.5, 111.2),
    (79.4, 111.1),
    (39.3, 111.0),
    (39.3, 120.7),
    (15.5, 120.7),
    (15.5, 111.1),
    (15.5, 95.6),
    (9.4, 95.7),
    (9.3, 80.7),
    (15.4, 80.7),
    (15.4, 65.6),
    (15.4, 55.9),
    (39.5, 55.9),
    (39.5, 65.6),
    (100.5, 65.6),
    (106.1, 65.6),
    (106.1, 61.2),
    (109.9, 61.1),
    (109.9, 27.9),
    (103.5, 28.0),
    (103.5, 12.6),
    (110.0, 12.5),
    (127.8, 12.5),
];

/// The eight inner rings (courtyards) of relation 3199085 in the model frame; the ninth and tenth,
/// the open ends of the entrance hall, are the cut-outs of the outline itself.
const COURTS: &[&[(f64, f64)]] = &[
    &[
        (61.0, 78.8),
        (61.0, 97.4),
        (39.3, 97.6),
        (27.9, 97.6),
        (27.9, 95.7),
        (27.9, 80.9),
        (27.9, 78.6),
        (39.5, 78.6),
    ],
    &[
        (124.8, 93.7),
        (127.3, 98.0),
        (127.3, 102.5),
        (100.6, 102.6),
        (100.6, 93.8),
    ],
    &[
        (124.8, 81.8),
        (127.3, 77.5),
        (127.3, 73.0),
        (100.6, 73.0),
        (100.6, 81.8),
    ],
    &[(122.2, 27.6), (122.2, 60.6), (133.7, 60.6), (133.7, 27.6)],
    &[(150.7, 60.6), (162.2, 60.6), (162.2, 27.6), (150.7, 27.6)],
    &[
        (157.2, 77.5),
        (159.6, 81.7),
        (183.9, 81.7),
        (183.9, 72.9),
        (157.2, 73.0),
    ],
    &[
        (183.9, 102.5),
        (157.2, 102.5),
        (157.2, 98.0),
        (159.6, 93.7),
        (183.9, 93.7),
    ],
    &[
        (223.5, 78.7),
        (245.1, 78.7),
        (256.3, 78.7),
        (256.3, 80.7),
        (256.3, 95.3),
        (256.3, 97.2),
        (245.2, 97.2),
        (223.5, 97.2),
    ],
];

/// Axes of the two octagonal river-front towers.
const OCTS: &[(f64, f64)] = &[(164.0, 121.0), (120.5, 121.1)];

/// Roof parts (ridge height m, polygon): gables, pavilions, hall hips.
const ROOFS: &[(f64, &[(f64, f64)])] = &[
    (
        31.0,
        &[(167.6, 110.7), (172.8, 110.7), (172.6, 98.3), (167.5, 98.4)],
    ),
    (
        31.0,
        &[(173.3, 110.9), (178.4, 110.8), (178.2, 98.4), (173.2, 98.4)],
    ),
    (
        31.0,
        &[(178.5, 110.8), (183.6, 110.7), (183.4, 98.3), (178.4, 98.3)],
    ),
    (
        31.0,
        &[(177.9, 78.4), (182.9, 78.4), (182.8, 66.0), (177.7, 66.0)],
    ),
    (
        31.0,
        &[
            (154.7, 125.3),
            (159.7, 125.2),
            (159.6, 112.7),
            (154.5, 112.8),
        ],
    ),
    (
        31.0,
        &[
            (149.9, 125.2),
            (155.0, 125.1),
            (154.8, 112.7),
            (149.7, 112.7),
        ],
    ),
    (
        31.0,
        &[(183.9, 110.9), (188.9, 110.9), (188.7, 98.4), (183.7, 98.5)],
    ),
    (
        31.0,
        &[
            (145.0, 125.1),
            (150.0, 125.1),
            (149.8, 112.6),
            (144.8, 112.7),
        ],
    ),
    (
        31.0,
        &[(183.2, 78.4), (188.4, 78.3), (188.2, 65.9), (183.1, 65.9)],
    ),
    (
        31.0,
        &[
            (140.0, 125.3),
            (145.0, 125.2),
            (144.9, 112.8),
            (139.8, 112.8),
        ],
    ),
    (
        31.0,
        &[(174.0, 61.3), (174.1, 55.9), (162.8, 55.7), (162.8, 61.3)],
    ),
    (
        31.0,
        &[
            (135.0, 125.3),
            (140.1, 125.3),
            (139.9, 112.8),
            (134.9, 112.9),
        ],
    ),
    (
        31.0,
        &[
            (129.7, 125.2),
            (134.8, 125.2),
            (134.7, 112.8),
            (129.6, 112.9),
        ],
    ),
    (
        31.0,
        &[(173.9, 55.6), (174.0, 50.0), (162.8, 50.0), (162.7, 55.4)],
    ),
    (
        31.0,
        &[(196.2, 110.5), (201.2, 110.5), (201.1, 98.0), (196.0, 98.1)],
    ),
    (
        31.0,
        &[(194.9, 78.3), (200.0, 78.2), (199.8, 65.8), (194.8, 65.8)],
    ),
    (
        31.0,
        &[
            (124.8, 125.3),
            (129.8, 125.2),
            (129.7, 112.8),
            (124.6, 112.8),
        ],
    ),
    (
        31.0,
        &[(174.0, 49.8), (174.0, 44.4), (162.8, 44.3), (162.7, 49.8)],
    ),
    (
        31.0,
        &[(201.6, 110.5), (206.7, 110.5), (206.6, 98.0), (201.4, 98.1)],
    ),
    (
        31.0,
        &[(200.3, 78.4), (205.5, 78.3), (205.3, 65.9), (200.2, 65.9)],
    ),
    (
        31.0,
        &[(112.0, 110.6), (117.1, 110.6), (116.9, 98.1), (111.8, 98.2)],
    ),
    (
        31.0,
        &[(174.0, 44.4), (174.0, 39.0), (162.8, 38.9), (162.7, 44.4)],
    ),
    (
        31.0,
        &[(207.1, 110.6), (212.2, 110.6), (212.0, 98.1), (207.0, 98.2)],
    ),
    (
        31.0,
        &[(205.9, 78.4), (210.9, 78.3), (210.7, 65.8), (205.7, 65.9)],
    ),
    (
        31.0,
        &[(106.5, 110.6), (111.7, 110.7), (111.5, 98.2), (106.5, 98.3)],
    ),
    (
        31.0,
        &[(121.7, 61.7), (121.7, 56.2), (110.5, 56.2), (110.4, 61.6)],
    ),
    (
        31.0,
        &[(173.9, 38.7), (174.0, 33.2), (162.8, 33.1), (162.8, 38.6)],
    ),
    (
        31.0,
        &[(121.6, 55.9), (121.6, 50.5), (110.4, 50.3), (110.4, 55.9)],
    ),
    (
        31.0,
        &[(101.2, 110.6), (106.3, 110.6), (106.1, 98.1), (101.1, 98.2)],
    ),
    (
        31.0,
        &[(101.2, 78.5), (106.3, 78.5), (106.2, 66.0), (101.0, 66.1)],
    ),
    (
        31.0,
        &[(121.6, 50.3), (121.7, 44.7), (110.4, 44.7), (110.4, 50.1)],
    ),
    (
        31.0,
        &[(173.9, 32.9), (174.0, 27.5), (162.7, 27.5), (162.7, 32.9)],
    ),
    (
        31.0,
        &[(218.3, 110.8), (223.3, 110.7), (223.2, 98.3), (218.1, 98.3)],
    ),
    (
        31.0,
        &[(96.0, 110.7), (101.1, 110.6), (100.9, 98.2), (95.8, 98.3)],
    ),
    (
        31.0,
        &[(219.0, 78.9), (224.0, 78.8), (223.9, 66.4), (218.8, 66.4)],
    ),
    (
        31.0,
        &[(95.8, 78.6), (100.9, 78.6), (100.7, 66.1), (95.7, 66.2)],
    ),
    (
        31.0,
        &[(121.6, 44.8), (121.7, 39.4), (110.4, 39.3), (110.4, 44.8)],
    ),
    (
        31.0,
        &[(223.6, 111.0), (228.7, 110.9), (228.5, 98.5), (223.5, 98.5)],
    ),
    (
        31.0,
        &[(224.4, 79.1), (229.5, 79.0), (229.3, 66.6), (224.3, 66.6)],
    ),
    (
        31.0,
        &[(121.6, 39.1), (121.6, 33.6), (110.5, 33.5), (110.4, 39.0)],
    ),
    (
        31.0,
        &[(228.9, 110.7), (234.0, 110.6), (233.8, 98.2), (228.8, 98.2)],
    ),
    (
        31.0,
        &[(121.6, 33.4), (121.6, 27.9), (110.4, 27.8), (110.4, 33.3)],
    ),
    (
        31.0,
        &[(229.8, 78.8), (234.8, 78.7), (234.6, 66.3), (229.6, 66.3)],
    ),
    (
        31.0,
        &[(81.8, 111.1), (86.9, 111.0), (86.7, 98.6), (81.7, 98.6)],
    ),
    (
        31.0,
        &[(82.4, 78.8), (87.5, 78.8), (87.4, 66.4), (82.3, 66.5)],
    ),
    (
        31.0,
        &[(234.3, 110.8), (239.4, 110.7), (239.2, 98.3), (234.1, 98.3)],
    ),
    (
        31.0,
        &[(235.0, 78.9), (240.1, 78.8), (239.9, 66.4), (234.9, 66.4)],
    ),
    (
        31.0,
        &[(76.4, 111.0), (81.5, 110.9), (81.3, 98.5), (76.3, 98.5)],
    ),
    (
        31.0,
        &[(77.1, 78.8), (82.1, 78.8), (82.0, 66.3), (76.9, 66.4)],
    ),
    (
        31.0,
        &[(239.6, 110.7), (244.7, 110.6), (244.5, 98.2), (239.5, 98.2)],
    ),
    (
        31.0,
        &[(240.4, 78.8), (245.5, 78.8), (245.3, 66.4), (240.3, 66.5)],
    ),
    (
        31.0,
        &[(71.2, 111.1), (76.3, 111.0), (76.1, 98.6), (71.1, 98.6)],
    ),
    (
        31.0,
        &[(71.9, 78.9), (76.9, 78.8), (76.7, 66.4), (71.7, 66.4)],
    ),
    (
        31.0,
        &[(60.5, 110.8), (65.6, 110.7), (65.4, 98.2), (60.4, 98.3)],
    ),
    (
        31.0,
        &[(61.2, 78.6), (66.2, 78.5), (66.0, 66.1), (61.0, 66.1)],
    ),
    (
        31.0,
        &[(55.2, 110.9), (60.4, 110.8), (60.2, 98.3), (55.1, 98.4)],
    ),
    (
        31.0,
        &[(55.9, 78.7), (61.0, 78.6), (60.8, 66.2), (55.8, 66.2)],
    ),
    (
        31.0,
        &[(49.9, 110.8), (54.9, 110.8), (54.8, 98.3), (49.7, 98.4)],
    ),
    (
        31.0,
        &[(50.5, 78.7), (55.7, 78.6), (55.5, 66.2), (50.3, 66.2)],
    ),
    (
        31.0,
        &[(44.6, 110.7), (49.6, 110.7), (49.4, 98.3), (44.4, 98.4)],
    ),
    (
        31.0,
        &[(45.2, 78.6), (50.2, 78.5), (50.1, 66.0), (45.0, 66.1)],
    ),
    (
        31.0,
        &[(39.2, 110.8), (44.4, 110.8), (44.2, 98.3), (39.2, 98.4)],
    ),
    (
        31.0,
        &[(40.0, 78.7), (45.0, 78.6), (44.9, 66.1), (39.8, 66.2)],
    ),
    (
        32.0,
        &[(103.5, 28.0), (103.5, 12.6), (180.9, 12.5), (180.9, 27.9)],
    ),
    (
        35.0,
        &[
            (245.2, 120.4),
            (245.2, 114.4),
            (245.2, 113.0),
            (245.2, 110.9),
            (245.2, 97.2),
            (256.3, 97.3),
            (256.3, 95.3),
            (256.3, 80.7),
            (256.3, 78.6),
            (245.1, 78.7),
            (245.1, 65.5),
            (245.1, 55.8),
            (268.9, 55.9),
            (268.9, 65.5),
            (268.9, 80.6),
            (275.0, 80.6),
            (275.0, 88.0),
            (275.0, 95.4),
            (269.0, 95.3),
            (268.9, 110.8),
            (269.0, 120.5),
        ],
    ),
    (
        35.0,
        &[
            (15.5, 120.7),
            (39.3, 120.7),
            (39.3, 111.0),
            (39.3, 97.6),
            (27.9, 97.6),
            (27.9, 95.7),
            (27.9, 80.9),
            (27.9, 78.6),
            (39.6, 78.6),
            (39.5, 65.6),
            (39.5, 55.9),
            (15.4, 55.9),
            (15.4, 65.6),
            (15.4, 80.7),
            (9.3, 80.7),
            (9.4, 95.7),
            (15.5, 95.6),
        ],
    ),
    (
        37.0,
        &[(159.6, 93.7), (159.7, 81.7), (183.9, 81.7), (183.9, 93.7)],
    ),
    (
        37.0,
        &[(133.7, 60.6), (133.7, 27.6), (150.7, 27.6), (150.7, 60.6)],
    ),
    (
        37.0,
        &[(100.5, 93.8), (100.5, 81.8), (124.8, 81.8), (124.9, 93.8)],
    ),
    (
        37.0,
        &[(174.5, 28.0), (180.9, 27.9), (181.0, 12.5), (174.4, 12.6)],
    ),
    (
        37.0,
        &[(127.7, 7.0), (127.7, 21.6), (156.4, 21.7), (156.5, 7.1)],
    ),
    (
        37.0,
        &[(103.5, 28.0), (109.9, 27.9), (110.0, 12.5), (103.5, 12.6)],
    ),
    (
        37.0,
        &[(275.0, 95.4), (256.3, 95.3), (256.3, 80.7), (275.0, 80.6)],
    ),
    (
        37.0,
        &[(9.4, 95.7), (27.9, 95.7), (27.9, 80.9), (9.3, 80.7)],
    ),
    (
        42.0,
        &[(150.1, 22.4), (156.5, 22.5), (156.6, 7.1), (150.1, 7.0)],
    ),
    (
        42.0,
        &[(127.6, 22.3), (134.1, 22.3), (134.2, 6.9), (127.6, 6.9)],
    ),
    (
        48.5,
        &[
            (187.9, 102.5),
            (187.8, 95.4),
            (187.9, 80.2),
            (187.8, 72.9),
            (195.3, 72.9),
            (210.1, 73.0),
            (217.5, 72.9),
            (217.5, 80.2),
            (217.5, 95.3),
            (217.5, 102.5),
            (209.9, 102.6),
            (195.3, 102.5),
        ],
    ),
    (
        48.5,
        &[
            (96.6, 102.6),
            (96.6, 95.4),
            (96.5, 80.3),
            (96.5, 73.0),
            (89.1, 73.0),
            (74.2, 73.0),
            (66.9, 73.0),
            (66.9, 80.1),
            (66.9, 95.4),
            (66.9, 102.6),
            (74.2, 102.6),
            (87.4, 102.6),
            (89.1, 102.5),
            (95.4, 102.5),
        ],
    ),
];

/// Square tower parts (tip height m, polygon).
const TOWERS: &[(f64, &[(f64, f64)])] = &[
    (
        56.2,
        &[(187.9, 102.5), (187.8, 95.4), (195.3, 95.4), (195.3, 102.5)],
    ),
    (
        50.0,
        &[(172.8, 61.2), (172.8, 66.7), (178.3, 66.6), (178.2, 61.1)],
    ),
    (
        56.2,
        &[(187.9, 80.2), (187.8, 72.9), (195.3, 72.9), (195.3, 80.2)],
    ),
    (
        34.0,
        &[
            (188.1, 110.6),
            (196.1, 110.6),
            (196.1, 102.1),
            (188.0, 102.1),
        ],
    ),
    (
        34.0,
        &[(186.8, 74.6), (194.9, 74.5), (194.8, 66.0), (186.8, 66.0)],
    ),
    (
        56.2,
        &[(209.9, 102.6), (210.0, 95.3), (217.5, 95.3), (217.5, 102.5)],
    ),
    (
        56.2,
        &[(210.1, 80.2), (210.1, 73.0), (217.5, 72.9), (217.5, 80.2)],
    ),
    (
        34.0,
        &[
            (211.3, 110.6),
            (219.3, 110.6),
            (219.3, 102.0),
            (211.2, 102.0),
        ],
    ),
    (
        50.0,
        &[(106.2, 61.4), (106.3, 66.8), (111.8, 66.8), (111.8, 61.3)],
    ),
    (
        34.0,
        &[(210.8, 74.6), (218.8, 74.5), (218.8, 65.9), (210.7, 65.9)],
    ),
    (
        56.2,
        &[(89.2, 80.3), (89.1, 73.0), (96.5, 73.0), (96.5, 80.3)],
    ),
    (
        34.0,
        &[(87.5, 111.2), (95.5, 111.1), (95.4, 102.5), (87.4, 102.6)],
    ),
    (
        34.0,
        &[(87.8, 74.4), (95.7, 74.3), (95.7, 65.8), (87.7, 65.9)],
    ),
    (
        56.2,
        &[(66.9, 102.6), (66.9, 95.4), (74.2, 95.3), (74.2, 102.6)],
    ),
    (
        56.2,
        &[(66.9, 80.1), (66.9, 73.0), (74.2, 73.0), (74.2, 80.0)],
    ),
    (
        44.0,
        &[
            (245.3, 115.0),
            (245.3, 120.4),
            (250.8, 120.4),
            (250.8, 115.0),
        ],
    ),
    (
        34.0,
        &[(64.3, 110.9), (72.4, 110.8), (72.3, 102.4), (64.3, 102.4)],
    ),
    (
        34.0,
        &[(65.2, 74.4), (73.3, 74.4), (73.2, 65.9), (65.2, 65.9)],
    ),
    (
        44.0,
        &[(245.0, 56.0), (245.1, 61.4), (250.6, 61.4), (250.5, 55.9)],
    ),
    (
        44.0,
        &[
            (263.3, 115.0),
            (263.4, 120.4),
            (268.8, 120.4),
            (268.8, 115.0),
        ],
    ),
    (
        44.0,
        &[(263.3, 56.0), (263.3, 61.5), (268.9, 61.4), (268.8, 56.0)],
    ),
    (
        44.0,
        &[(33.7, 115.2), (33.8, 120.6), (39.2, 120.6), (39.2, 115.2)],
    ),
    (
        44.0,
        &[(33.8, 56.1), (33.8, 61.5), (39.4, 61.5), (39.3, 56.1)],
    ),
    (
        44.0,
        &[(15.6, 115.3), (15.6, 120.7), (21.1, 120.7), (21.0, 115.3)],
    ),
    (
        44.0,
        &[(15.6, 56.1), (15.6, 61.6), (21.0, 61.6), (21.0, 56.1)],
    ),
    (
        56.2,
        &[(89.1, 102.5), (89.1, 95.4), (96.6, 95.4), (96.6, 102.6)],
    ),
];

/// Whether `p` is inside the polygon.
fn inside(p: Pt, poly: &[Pt]) -> bool {
    let mut c = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[j]);
        if (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0 {
            c = !c;
        }
        j = i;
    }
    c
}

/// Distance from `p` to the nearest polygon edge.
fn edge_dist(p: Pt, poly: &[Pt]) -> f64 {
    let mut best = f64::MAX;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (a, b) = (poly[j], poly[i]);
        let (dx, dz) = (b.0 - a.0, b.1 - a.1);
        let l2 = dx * dx + dz * dz;
        let t = if l2 > 0.0 {
            (((p.0 - a.0) * dx + (p.1 - a.1) * dz) / l2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        best = best.min((p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dz));
        j = i;
    }
    best
}

fn bounds(poly: &[Pt]) -> (i32, i32, i32, i32) {
    let x0 = poly.iter().map(|p| p.0).fold(f64::MAX, f64::min).floor() as i32;
    let x1 = poly.iter().map(|p| p.0).fold(f64::MIN, f64::max).ceil() as i32;
    let z0 = poly.iter().map(|p| p.1).fold(f64::MAX, f64::min).floor() as i32;
    let z1 = poly.iter().map(|p| p.1).fold(f64::MIN, f64::max).ceil() as i32;
    (x0.max(0), x1.min(NX - 1), z0.max(0), z1.min(NZ - 1))
}

/// Roof height field: the top (exclusive, metres above ground) of every column, and what it is.
struct Field {
    h: Vec<i32>,
    kind: Vec<u8>,
}

impl Field {
    fn at(&self, x: i32, z: i32) -> i32 {
        if (0..NX).contains(&x) && (0..NZ).contains(&z) {
            self.h[(z * NX + x) as usize]
        } else {
            0
        }
    }
    fn kind(&self, x: i32, z: i32) -> u8 {
        if (0..NX).contains(&x) && (0..NZ).contains(&z) {
            self.kind[(z * NX + x) as usize]
        } else {
            0
        }
    }
    /// Raises a column to `h` (never lowers it) when it lies inside the building.
    fn raise(&mut self, x: i32, z: i32, h: i32, kind: u8) {
        let i = (z * NX + x) as usize;
        if self.h[i] > 0 && h >= self.h[i] {
            self.h[i] = h;
            self.kind[i] = kind;
        }
    }
    fn force(&mut self, x: i32, z: i32, h: i32, kind: u8) {
        let i = (z * NX + x) as usize;
        if self.h[i] > 0 {
            self.h[i] = h;
            self.kind[i] = kind;
        }
    }
}

fn centre(x: i32, z: i32) -> Pt {
    (f64::from(x) + 0.5, f64::from(z) + 0.5)
}

/// The wings: walls to the cornice, then a 45 degree roof from every wall (outer and courtyard)
/// inward, so each wing gets its own ridge and the wings meet in clean hips and valleys.
fn body(f: &mut Field) {
    for z in 0..NZ {
        for x in 0..NX {
            let c = centre(x, z);
            if !inside(c, OUTLINE) || COURTS.iter().any(|ring| inside(c, ring)) {
                continue;
            }
            let d = COURTS
                .iter()
                .fold(edge_dist(c, OUTLINE), |d, ring| d.min(edge_dist(c, ring)));
            let rise = (d.floor() as i32).min(WING_RISE);
            f.h[(z * NX + x) as usize] = EAVE + rise;
            f.kind[(z * NX + x) as usize] = K_ROOF;
        }
    }
}

/// A cross gable: a ridge along the long side of the part at `GABLE_TOP`, flanks falling on both sides.
fn gable(f: &mut Field, poly: &[Pt]) {
    let (x0, x1, z0, z1) = bounds(poly);
    let along_x = x1 - x0 > z1 - z0;
    let mid = if along_x {
        f64::from(z0 + z1 + 1) / 2.0
    } else {
        f64::from(x0 + x1 + 1) / 2.0
    };
    for z in z0..=z1 {
        for x in x0..=x1 {
            let c = centre(x, z);
            if inside(c, poly) {
                let off = if along_x {
                    (c.1 - mid).abs()
                } else {
                    (c.0 - mid).abs()
                };
                let h = GABLE_TOP - (GABLE_SLOPE * (off - 0.5).max(0.0)).round();
                f.raise(x, z, h as i32, K_ROOF);
            }
        }
    }
}

/// Gables, pavilions and hall hips: a hip roof rising from the cornice to the part's ridge height.
fn roofs(f: &mut Field) {
    for &(top, poly) in ROOFS {
        if top == GABLE_TOP {
            gable(f, poly);
            continue;
        }
        let (x0, x1, z0, z1) = bounds(poly);
        let eave = f64::from(EAVE);
        let mut hw: f64 = 1.0;
        for z in z0..=z1 {
            for x in x0..=x1 {
                if inside(centre(x, z), poly) {
                    hw = hw.max(edge_dist(centre(x, z), poly));
                }
            }
        }
        let slope = (top - eave) / (hw - 0.5).max(1.0);
        for z in z0..=z1 {
            for x in x0..=x1 {
                let c = centre(x, z);
                if inside(c, poly) {
                    let h = (eave + slope * (edge_dist(c, poly) - 0.5).max(0.0)).min(top);
                    f.raise(x, z, h.round() as i32, K_ROOF);
                }
            }
        }
    }
}

/// Height (m) at which a tower's stone pyramid starts below its tip `top`.
fn spire_height(top: f64) -> f64 {
    (0.5 * (top - f64::from(EAVE))).clamp(6.0, 18.0)
}

/// Square towers and turrets: a plain stone shaft up to the foot of the pyramid (drawn later).
fn towers(f: &mut Field) {
    for &(top, poly) in TOWERS {
        let (x0, x1, z0, z1) = bounds(poly);
        let h = (top - spire_height(top)).round() as i32;
        for z in z0..=z1 {
            for x in x0..=x1 {
                f.raise(x, z, h, K_STONE);
            }
        }
    }
}

/// Distance in an octagon-shaped norm.
#[allow(clippy::approx_constant)]
fn oct_norm(dx: f64, dz: f64) -> f64 {
    dx.abs().max(dz.abs()).max((dx.abs() + dz.abs()) * 0.7071)
}

/// The two octagon towers on the river front: stone tiers to 28, 38.5 and 44 m (spire drawn later).
fn octagon_towers(f: &mut Field) {
    for &(u, v) in OCTS {
        let (cx, cz) = (u.floor() as i32, v.floor() as i32);
        for z in cz - 6..=cz + 6 {
            for x in cx - 6..=cx + 6 {
                let n = oct_norm(f64::from(x - cx), f64::from(z - cz));
                let h = if n <= 3.5 {
                    OCT_SPIRE.0
                } else if n <= 4.4 {
                    38
                } else if n <= 5.0 {
                    28
                } else {
                    continue;
                };
                f.raise(x, z, h, K_STONE);
            }
        }
    }
}

/// The terrace the dome drum stands on: a flat stone disc at `TERRACE`.
fn terrace(f: &mut Field) {
    let (cx, cz) = (DOME.0.floor() as i32, DOME.1.floor() as i32);
    for z in cz - 15..=cz + 15 {
        for x in cx - 15..=cx + 15 {
            let c = centre(x, z);
            if (c.0 - DOME.0).hypot(c.1 - DOME.1) <= TERRACE_R {
                f.force(x, z, TERRACE, K_STONE);
            }
        }
    }
}

fn height_field() -> Field {
    let mut f = Field {
        h: vec![0; (NX * NZ) as usize],
        kind: vec![0; (NX * NZ) as usize],
    };
    body(&mut f);
    roofs(&mut f);
    towers(&mut f);
    octagon_towers(&mut f);
    terrace(&mut f);
    f
}

/// Facade block of a wall cell at height `y` (m above ground): plinth, string courses, pointed
/// window slots on a 3 m rhythm, pilasters every 6 m and at every corner, and the pointed-arch
/// arcade of the ground floor on the Danube front (the +v side).
fn wall_block(f: &Field, x: i32, y: i32, z: i32) -> Part {
    let open = |dx: i32, dz: i32| f.at(x + dx, z + dz) <= y;
    let (n, e, s, w) = (open(0, -1), open(1, 0), open(0, 1), open(-1, 0));
    if y < 3 {
        return b(PLINTH);
    }
    let corner = (n || s) && (e || w);
    let run = if n || s { x } else { z };
    if s && !corner && z >= 109 && (4..=9).contains(&y) {
        // Arcade bay of six: piers at the ends, four-wide opening with a pointed head.
        let k = x.rem_euclid(6);
        return match (y, k) {
            (_, 0 | 5) => b(TRIM),
            (4..=7, _) => b(WINDOW),
            (8, 2 | 3) => b(WINDOW),
            (8, 1) => Part::Stair(SMOOTH_QUARTZ_STAIRS, Dir::W, true),
            (8, _) => Part::Stair(SMOOTH_QUARTZ_STAIRS, Dir::E, true),
            _ => b(TRIM),
        };
    }
    let windows = (4..=8).contains(&y) || (11..=15).contains(&y) || (y >= 22 && (y - 22) % 8 < 4);
    if y == 3 || y == 10 {
        b(BAND)
    } else if windows && run.rem_euclid(3) == 1 && !corner && (n || e || s || w) {
        b(WINDOW)
    } else if corner || run.rem_euclid(6) == 0 {
        b(TRIM)
    } else {
        b(WALL)
    }
}

/// The top layer of a column: roof stairs on every slope, cornice at the eave, flat ridge blocks.
fn top_block(f: &Field, x: i32, z: i32) -> Part {
    let h = f.at(x, z);
    if f.kind(x, z) == K_STONE {
        return b(TRIM);
    }
    let dirs = Dir::ALL.map(|d| {
        let (dx, dz) = d.step();
        (d, f.at(x + dx, z + dz))
    });
    if let Some(&(d, _)) = dirs.iter().find(|&&(_, hn)| hn > 0 && hn < h) {
        let up = dirs
            .iter()
            .find(|&&(_, hn)| hn > h)
            .map_or(d.back(), |&(u, _)| u);
        return stair(ROOF_STAIR, up);
    }
    if dirs.iter().any(|&(_, hn)| hn == 0) {
        return b(if h <= EAVE + 1 { BAND } else { TRIM });
    }
    b(ROOF)
}

/// Side-wall cell of a column: facade walls, tile roof where a slope steps down, stone shafts.
fn side_block(f: &Field, x: i32, y: i32, z: i32) -> Part {
    let outside = Dir::ALL.iter().any(|d| {
        let (dx, dz) = d.step();
        f.at(x + dx, z + dz) == 0
    });
    if f.kind(x, z) == K_ROOF && y >= EAVE && !outside {
        b(ROOF)
    } else {
        wall_block(f, x, y, z)
    }
}

/// Draws every column of the height field as a one-block shell with a floor.
fn draw(f: &Field) -> Grid {
    let mut g = Grid::default();
    for z in 0..NZ {
        for x in 0..NX {
            let h = f.at(x, z);
            if h == 0 {
                continue;
            }
            g.set(x, 0, z, b(PLINTH));
            let lo = [(0, -1), (1, 0), (0, 1), (-1, 0)]
                .iter()
                .map(|&(dx, dz)| f.at(x + dx, z + dz))
                .fold(h - 1, i32::min)
                .max(0);
            if lo > 0 {
                g.set(x, G, z, b(PLINTH));
            }
            // A step down to a lower roof: reach one cell lower, beside the neighbour's top block, so the
            // wall meets it face to face instead of only at the corner.
            let from = if lo > 0 && lo < h - 1 { lo - 1 } else { lo };
            for y in from..h {
                let part = if y == h - 1 {
                    top_block(f, x, z)
                } else {
                    side_block(f, x, y, z)
                };
                g.set(x, G + y, z, part);
            }
        }
    }
    g
}

/// The turn of the model frame onto the world grid, for parts drawn after `kit::turn`.
struct View {
    c: f64,
    s: f64,
}

impl View {
    fn new() -> View {
        let (s, c) = AXIS_DEG.to_radians().sin_cos();
        View { c, s }
    }

    /// World position of a model-frame point.
    fn world(&self, p: Pt) -> Pt {
        let (a, b) = (p.0 - PIVOT.0, p.1 - PIVOT.1);
        (
            ANCHOR_X + self.c * a - self.s * b,
            ANCHOR_Z + self.s * a + self.c * b,
        )
    }

    /// Calls `f(world x, world z, du, dv)` for the world cells within `r` of a model-frame point;
    /// `du`, `dv` are the cell centre's offset from the point along the model axes.
    fn around(&self, p: Pt, r: f64, mut f: impl FnMut(i32, i32, f64, f64)) {
        let (cx, cz) = self.world(p);
        let n = r.ceil() as i32 + 1;
        let (ix, iz) = (cx.floor() as i32, cz.floor() as i32);
        for wz in iz - n..=iz + n {
            for wx in ix - n..=ix + n {
                let (dx, dz) = (f64::from(wx) + 0.5 - cx, f64::from(wz) + 0.5 - cz);
                f(
                    wx,
                    wz,
                    self.c * dx + self.s * dz,
                    -self.s * dx + self.c * dz,
                );
            }
        }
    }
}

/// Slender pinnacles on the cornice buttresses: a needle on every third cell of every eave, tall
/// on the pilaster cells (every sixth) and on corners and gable peaks.
fn pinnacles(f: &Field, v: &View, g: &mut Grid) {
    for z in 0..NZ {
        for x in 0..NX {
            let h = f.at(x, z);
            if h == 0 || f.kind(x, z) != K_ROOF {
                continue;
            }
            let air = |dx: i32, dz: i32| f.at(x + dx, z + dz) == 0;
            let (n, e, s, w) = (air(0, -1), air(1, 0), air(0, 1), air(-1, 0));
            if !(n || e || s || w) {
                continue;
            }
            let corner = (n || s) && (e || w);
            let (run, lat) = if n || s {
                (x, (f.at(x - 1, z), f.at(x + 1, z)))
            } else {
                (z, (f.at(x, z - 1), f.at(x, z + 1)))
            };
            let peak = h >= EAVE + 5 && lat.0 <= h && lat.1 <= h && (lat.0 < h || lat.1 < h);
            let k = run.rem_euclid(6);
            let tall = corner || peak;
            if !(tall || k == 0 || k == 3) {
                continue;
            }
            // Pilasters get the full needle, the cells between them a short one.
            let len = if corner {
                7
            } else if peak || k == 0 {
                5
            } else {
                3
            };
            let (wx, wz) = v.world(centre(x, z));
            let base = G + h;
            let spot = [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)]
                .iter()
                .map(|&(dx, dz)| (wx.floor() as i32 + dx, wz.floor() as i32 + dz))
                .find(|&(px, pz)| {
                    g.get(px, base - 1, pz).is_some() && g.get(px, base, pz).is_none()
                });
            if let Some((px, pz)) = spot {
                for i in 0..len {
                    let part = match i {
                        0 if len > 3 => b(TRIM),
                        i if i == len - 1 => Part::Block(END_ROD),
                        _ => Part::Joined(DIORITE_WALL),
                    };
                    g.set(px, base + i, pz, part);
                }
            }
        }
    }
}

/// Square tower spires: a straight stone pyramid from the shaft top to the tip, with a gilt cap.
fn tower_spires(v: &View, g: &mut Grid) {
    for &(top, poly) in TOWERS {
        let (x0, x1, z0, z1) = bounds(poly);
        let mid = (f64::from(x0 + x1 + 1) / 2.0, f64::from(z0 + z1 + 1) / 2.0);
        let (a, bb) = (f64::from(x1 - x0 + 1) / 2.0, f64::from(z1 - z0 + 1) / 2.0);
        let spire = spire_height(top);
        let y0 = (top - spire).round() as i32;
        let y1 = top.round() as i32;
        v.around(mid, a.max(bb) * 1.5, |wx, wz, du, dv| {
            for y in y0..y1 {
                let t = 1.0 - (f64::from(y - y0) + 0.5) / f64::from(y1 - y0);
                if du.abs() <= (a * t).max(0.5) && dv.abs() <= (bb * t).max(0.5) {
                    g.set(wx, G + y, wz, b(if y == y1 - 1 { GILT } else { SPIRE }));
                }
            }
        });
    }
}

/// Octagon tower spires: a slim stone cone on each river-front octagon.
fn octagon_spires(v: &View, g: &mut Grid) {
    let (y0, y1, r0) = OCT_SPIRE;
    for &oct in OCTS {
        v.around(oct, r0 + 2.0, |wx, wz, du, dv| {
            let r = du.hypot(dv);
            for y in y0..y1 {
                let t = (f64::from(y - y0) + 0.5) / f64::from(y1 - y0);
                if r <= (r0 * (1.0 - t)).max(0.5) + 0.2 {
                    g.set(wx, G + y, wz, b(if y == y1 - 1 { GILT } else { SPIRE }));
                }
            }
        });
    }
}

/// Position inside one of the 16 sectors (0 at a rib, 1 at the next) of a point at angle `a`.
fn sector(du: f64, dv: f64) -> f64 {
    (dv.atan2(du).rem_euclid(2.0 * PI) / (2.0 * PI / 16.0)).fract()
}

/// Distance in metres from the nearest of the 16 rib lines at radius `r`.
fn rib_dist(du: f64, dv: f64) -> f64 {
    let p = sector(du, dv);
    p.min(1.0 - p) * du.hypot(dv) * 2.0 * PI / 16.0
}

/// Radius of the 16-sided drum norm (apothem) of a point; ribs sit at the corners.
fn drum_norm(du: f64, dv: f64) -> f64 {
    (0..16)
        .map(|k| {
            let a = (f64::from(k) + 0.5) * PI / 8.0;
            du * a.cos() + dv * a.sin()
        })
        .fold(f64::MIN, f64::max)
}

/// Outer radius of the dome shell at height `y` above the drum (profile of revolution).
fn dome_radius(y: f64) -> f64 {
    let tau = ((y - f64::from(DRUM_TOP)) / (DOME_APEX - f64::from(DRUM_TOP))).clamp(0.0, 1.0);
    DOME_R * (1.0 - tau.powf(2.2)).max(0.0).powf(0.55)
}

/// The Parliament dome, drawn in the world grid on the turned axis: 16-sided drum with tall
/// windows, corner piers and abutments, a ring of pinnacles on the cornice, a 16-ribbed dome,
/// lantern and gilt spire to 96 m.
fn dome(f: &Field, v: &View, g: &mut Grid) {
    v.around(DOME, 24.0, |wx, wz, du, dv| {
        let r = du.hypot(dv);
        let nd = drum_norm(du, dv);
        let rib = rib_dist(du, dv);
        // Drum: wall 1.3 thick, piers on the corners, window slots on every facet.
        if nd <= DRUM_R + 1.0 {
            for y in TERRACE..DRUM_TOP {
                let pier = rib < 0.8;
                let wall = nd > DRUM_R - 1.3 && (nd <= DRUM_R || pier);
                if !wall {
                    continue;
                }
                let slot = !pier && rib > 1.4 && (TERRACE + 4..DRUM_TOP - 3).contains(&y);
                g.set(
                    wx,
                    G + y,
                    wz,
                    b(if slot {
                        WINDOW
                    } else if pier || y >= DRUM_TOP - 2 {
                        DOME_RIB
                    } else {
                        DOME_PANEL
                    }),
                );
            }
        }
        // Cornice ring over the drum and the gilt ring under the dome.
        if nd <= DRUM_R + 0.8 && nd > DRUM_R - 1.3 {
            g.set(wx, G + DRUM_TOP, wz, b(GILT));
        } else if nd <= DRUM_R - 1.3 && nd > DRUM_R - 2.3 {
            g.set(wx, G + DRUM_TOP, wz, b(TRIM));
        }
        // Dome shell from the drum top; ribs and gilt band on the panels.
        for y in DRUM_TOP + 1..DOME_APEX as i32 {
            let ro = dome_radius(f64::from(y) + 0.5);
            if ro < LANTERN_R {
                break;
            }
            let ri = (ro - 1.2).min(dome_radius(f64::from(y) + 1.5) - 0.3);
            let on_rib = rib < 0.7;
            if r <= ro && r > ri {
                let lucarne = !on_rib && rib > 1.1 && (54..=57).contains(&y);
                let band = y == 64;
                let blk = if lucarne {
                    WINDOW
                } else if band {
                    GILT
                } else if on_rib {
                    DOME_RIB
                } else {
                    DOME_PANEL
                };
                g.set(wx, G + y, wz, b(blk));
            }
        }
        // Lantern: a 5 wide stone cage with windows, a gilt cap and the spire.
        let cheb = du.abs().max(dv.abs());
        let lantern_base = (0..)
            .find(|&k| dome_radius(f64::from(DRUM_TOP + k)) < LANTERN_R)
            .map_or(DOME_APEX as i32 - 1, |k| DRUM_TOP + k - 1);
        for y in lantern_base..LANTERN_TOP {
            if cheb <= 2.5 && cheb > 1.4 {
                let post = du.abs() > 1.4 && dv.abs() > 1.4;
                g.set(
                    wx,
                    G + y,
                    wz,
                    b(if post || y == lantern_base {
                        DOME_RIB
                    } else {
                        WINDOW
                    }),
                );
            }
        }
        if cheb <= 2.5 {
            g.set(wx, G + LANTERN_TOP, wz, b(GILT));
        }
        if cheb <= 1.0 {
            g.set(wx, G + LANTERN_TOP + 1, wz, b(GILT));
        }
        if cheb < 0.5 {
            for y in LANTERN_TOP + 2..SPIRE_TOP - 6 {
                g.set(wx, G + y, wz, b(GILT));
            }
        }
        if cheb < 0.5 {
            for y in SPIRE_TOP - 6..SPIRE_TOP {
                g.set(
                    wx,
                    G + y,
                    wz,
                    if y == SPIRE_TOP - 1 {
                        b(END_ROD)
                    } else {
                        Part::Joined(DIORITE_WALL)
                    },
                );
            }
        }
    });
    drum_pinnacles(v, g);
    abutments(f, v, g);
}

/// Sixteen needle pinnacles on the drum cornice, one over each pier.
fn drum_pinnacles(v: &View, g: &mut Grid) {
    for k in 0..16 {
        let a = f64::from(k) * PI / 8.0;
        let (wx, wz) = v.world((DOME.0 + 12.9 * a.cos(), DOME.1 + 12.9 * a.sin()));
        let (px, pz) = (wx.floor() as i32, wz.floor() as i32);
        for i in 0..6 {
            let part = match i {
                0 => b(TRIM),
                5 => b(END_ROD),
                _ => Part::Joined(DIORITE_WALL),
            };
            g.set(px, G + DRUM_TOP + 1 + i, pz, part);
        }
    }
}

/// Sixteen stepped abutments leaning on the drum piers, in full blocks and bottom slabs.
fn abutments(f: &Field, v: &View, g: &mut Grid) {
    for k in 0..16 {
        let a = f64::from(k) * PI / 8.0;
        for step in 0..3 {
            let r = DRUM_R + 1.6 + f64::from(step) * 1.0;
            let top = DRUM_TOP - 9 - 3 * step;
            let (u, w) = (DOME.0 + r * a.cos(), DOME.1 + r * a.sin());
            let ground = f.at(u.floor() as i32, w.floor() as i32);
            if ground == 0 {
                continue;
            }
            let (wx, wz) = v.world((u, w));
            let (px, pz) = (wx.floor() as i32, wz.floor() as i32);
            for y in ground.min(top)..top {
                g.set(px, G + y, pz, b(DOME_RIB));
            }
            g.set(px, G + top, pz, Part::Slab(SMOOTH_QUARTZ_SLAB, false));
        }
    }
}

pub fn build() -> PalettizedSchematic {
    let f = height_field();
    let g = draw(&f);
    let (mut turned, anchor) = turn(&g, AXIS_DEG, PIVOT);
    debug_assert!((anchor.0 - ANCHOR_X).abs() < 0.01 && (anchor.1 - ANCHOR_Z).abs() < 0.01);
    let v = View::new();
    pinnacles(&f, &v, &mut turned);
    tower_spires(&v, &mut turned);
    octagon_spires(&v, &mut turned);
    dome(&f, &v, &mut turned);
    finish(&turned)
}
