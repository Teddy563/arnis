//! Palatul Regal / Muzeul National de Arta al Romaniei (Bucharest, Q3361220) at one block per metre,
//! x east, y up, z south.
//!
//! The 1930s Royal Palace on Calea Victoriei facing Piata Revolutiei, drawn from its mapped outline
//! (OSM way 232472401, a U about 250 m along the street) and the OSM building parts inside it:
//! cream stucco walls on a rusticated ground floor, white pilasters, string courses and cornice, window
//! bays on four storeys (wall heights 12 to 15.7 m, up to 18 m under the roof zones), the colonnades with
//! their balcony slabs and entablatures on pedestals, balustraded roofs and polished-andesite stepped
//! mansard roof zones. The shell is hollow with floors every 4 m.
//!
//! The street axis is 67.8 degrees (east toward south, from the long edges of the outline); the model is built
//! square along it (u along the street, v toward the rear, the front facing -v) and turned by `kit::turn`.

use super::kit::*;

/// Point on the ground the model anchor is pinned to (centroid of the mapped outline).
pub const LAT: f64 = 44.439609;
pub const LON: f64 = 26.095885;
/// OSM building parts of the palace (no wikidata tag of their own) that the model replaces.
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 1476782271),
    ("way", 1476782272),
    ("way", 1476782274),
    ("way", 1476790706),
    ("way", 1476795653),
    ("way", 1476795654),
    ("way", 1476795655),
    ("way", 1476795656),
    ("way", 1476795657),
    ("way", 1476795658),
    ("way", 1476812769),
    ("way", 1477373042),
    ("way", 1477373043),
    ("way", 1477373044),
    ("way", 1477373045),
    ("way", 1477373046),
    ("way", 1477373047),
    ("way", 1477373048),
    ("way", 1477373049),
    ("way", 1477373050),
    ("way", 1477373051),
    ("way", 1477373052),
    ("way", 1477373053),
    ("way", 1477373054),
    ("way", 1477373055),
    ("way", 1477373056),
    ("way", 1477373057),
    ("way", 1477373058),
    ("way", 1477373059),
    ("way", 1477373060),
    ("way", 1477373061),
    ("way", 1477373062),
    ("way", 1477373063),
    ("way", 1477373064),
    ("way", 1477373065),
    ("way", 1477373066),
    ("way", 1477373067),
    ("way", 1477373068),
    ("way", 1477373069),
    ("way", 1477373070),
    ("way", 1477373071),
    ("way", 1477373072),
    ("way", 1477373073),
    ("way", 1477373074),
    ("way", 1477373075),
    ("way", 1477373076),
    ("way", 1477373077),
    ("way", 1477373078),
    ("way", 1477373079),
    ("way", 1477373080),
    ("way", 1477373081),
    ("way", 1477373082),
    ("way", 1477373083),
    ("way", 1477373084),
    ("way", 1477373085),
    ("way", 1477373086),
    ("way", 1477373087),
    ("way", 1477373088),
    ("way", 1477373089),
    ("way", 1477373090),
    ("way", 1477373091),
    ("way", 1477373092),
    ("way", 1477373093),
    ("way", 1477373094),
    ("way", 1477373095),
    ("way", 1477373096),
    ("way", 1477373097),
    ("way", 1477373098),
    ("way", 1477373099),
    ("way", 1477373100),
    ("way", 1477373101),
    ("way", 1477373102),
    ("way", 1477373103),
    ("way", 1477382120),
    ("way", 1478822229),
    ("way", 1478822230),
    ("way", 1478822231),
    ("way", 1478822232),
    ("way", 1478822233),
    ("way", 1478822234),
    ("way", 1492310375),
    ("way", 1492310376),
    ("way", 1492310377),
    ("way", 1492310378),
    ("way", 1492310379),
    ("way", 1492310380),
    ("way", 1492310381),
    ("way", 1492310382),
    ("way", 1492310383),
    ("way", 1492310384),
    ("way", 1492310385),
    ("way", 1492310386),
    ("way", 1492310387),
    ("way", 1492335849),
    ("way", 1492335850),
    ("way", 1492335851),
    ("way", 1492335852),
    ("way", 1492335853),
    ("way", 1492335854),
    ("way", 1492335855),
    ("way", 1492335856),
    ("way", 1492335857),
    ("way", 1492335858),
    ("way", 1492335859),
    ("way", 1492335860),
    ("way", 1492335861),
    ("way", 1492335862),
    ("way", 1492335863),
    ("way", 1492335864),
    ("way", 1492785677),
    ("way", 1492785678),
    ("way", 1492785679),
    ("way", 1492785680),
    ("way", 1492785681),
    ("way", 1492785682),
    ("way", 1492785683),
    ("way", 1492785684),
    ("way", 1492785685),
    ("way", 1492785686),
    ("way", 1492785687),
    ("way", 1492785688),
    ("way", 1492785689),
    ("way", 1492785690),
    ("way", 1492785691),
    ("way", 1492785692),
    ("way", 1492785693),
    ("way", 1492785694),
    ("way", 1492785695),
    ("way", 1492785696),
    ("way", 1492785697),
    ("way", 1492785698),
    ("way", 1492785699),
    ("way", 1492785700),
    ("way", 1492785701),
    ("way", 1492785702),
    ("way", 1492785703),
    ("way", 1492785704),
    ("way", 1492790103),
    ("way", 1492847189),
    ("way", 1492880806),
    ("way", 1492883156),
    ("way", 1492883157),
    ("way", 1493152069),
    ("way", 1493152070),
    ("way", 1493152071),
    ("way", 1493152072),
    ("way", 1493152073),
    ("way", 1493152074),
    ("way", 1493152075),
    ("way", 1493152076),
    ("way", 1493152077),
    ("way", 1493152078),
    ("way", 1493152079),
    ("way", 1493152080),
    ("way", 1493152081),
    ("way", 1493152082),
    ("way", 1493152083),
    ("way", 1493152084),
    ("way", 1493152085),
    ("way", 1493152086),
    ("way", 1493152087),
    ("way", 1493152088),
    ("way", 1493152089),
    ("way", 1493152090),
    ("way", 1493152091),
    ("way", 1493152092),
    ("way", 1493152093),
    ("way", 1493152094),
    ("way", 1493152095),
    ("way", 1493152096),
    ("way", 1493152097),
    ("way", 1493152098),
    ("way", 1493152099),
    ("way", 1493152100),
    ("way", 1493152101),
    ("way", 1493152102),
    ("way", 1493152103),
    ("way", 1493152104),
    ("way", 1493152105),
    ("way", 1493152106),
    ("way", 1493152107),
    ("way", 1493152108),
    ("way", 1493152109),
    ("way", 1493152110),
    ("way", 1493152111),
    ("way", 1493152112),
    ("way", 1493152113),
    ("way", 1493152114),
    ("way", 1493152115),
    ("way", 1493152116),
    ("way", 1493152117),
    ("way", 1493404575),
    ("way", 1493404576),
    ("way", 1493404577),
    ("way", 1493404578),
    ("way", 1493404583),
    ("way", 1493404584),
    ("way", 1493404585),
    ("way", 1493404586),
    ("way", 1493404587),
    ("way", 1493404588),
    ("way", 1493404589),
    ("way", 1493404590),
    ("way", 1493404591),
    ("way", 1493404592),
    ("way", 1493404593),
    ("way", 1493404594),
    ("way", 1493404595),
    ("way", 1493404596),
    ("way", 1493404597),
    ("way", 1493404598),
    ("way", 1493404599),
    ("way", 1493404600),
    ("way", 1493404601),
    ("way", 1493404602),
    ("way", 1493404603),
    ("way", 1493404604),
    ("way", 1493404605),
    ("way", 1493404606),
    ("way", 1493404607),
    ("way", 1493404608),
    ("way", 1493404935),
    ("way", 1493404936),
    ("way", 1493404937),
    ("way", 1493404938),
    ("way", 1494286948),
];
/// Model XZ (the turn pivot's cell corner) that lands on (`LAT`, `LON`); `build` checks it.
pub const ANCHOR_X: f64 = ANCH.0 as f64;
pub const ANCHOR_Z: f64 = ANCH.1 as f64;
/// Model layer at ground level (layer 0 is the buried foundation and ground floor).
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides (the parts are listed).
pub const SUPPRESS_HALF_X: f64 = 1.0;
pub const SUPPRESS_HALF_Z: f64 = 1.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 150;
pub const HEIGHT: i32 = 20;

/// Clockwise turn from the square frame onto the street axis.
const TURN_DEG: f64 = 67.8;
/// World cell of the pivot after the turn (checked in `build`).
const ANCH: (i32, i32) = (81, 104);

const NU: usize = 254;
const NV: usize = 97;

/// Turn pivot in the square frame (outline area centroid).
const PIVOT: (f64, f64) = (106.74, 48.24);

/// The mapped outline (OSM way 232472401) in the square frame: u along the axis, v toward the rear.
const OUTLINE: &[P] = &[
    (6.2, 79.9),
    (5.8, 58.5),
    (5.5, 42.6),
    (4.4, 42.7),
    (4.3, 40.6),
    (3.2, 40.6),
    (3.0, 31.5),
    (4.6, 31.4),
    (4.3, 29.4),
    (6.6, 29.1),
    (5.7, 25.2),
    (17.6, 21.1),
    (18.1, 22.2),
    (19.7, 21.6),
    (20.1, 22.8),
    (65.3, 8.5),
    (65.0, 7.6),
    (67.3, 6.8),
    (67.0, 5.9),
    (74.2, 3.2),
    (74.5, 4.0),
    (75.9, 3.5),
    (79.2, 3.0),
    (79.9, 4.7),
    (80.7, 4.2),
    (87.1, 19.9),
    (86.1, 20.4),
    (86.7, 21.8),
    (83.9, 23.3),
    (85.4, 27.1),
    (86.4, 26.7),
    (88.1, 31.2),
    (90.2, 36.4),
    (89.0, 36.9),
    (91.8, 44.2),
    (93.3, 44.1),
    (94.5, 44.1),
    (96.3, 44.8),
    (97.7, 45.8),
    (99.1, 47.5),
    (99.8, 49.7),
    (103.8, 49.7),
    (104.9, 49.7),
    (107.8, 49.7),
    (108.9, 49.8),
    (113.6, 49.8),
    (113.6, 46.1),
    (113.6, 44.1),
    (122.0, 44.0),
    (124.9, 44.0),
    (124.9, 46.4),
    (125.9, 46.4),
    (128.3, 46.3),
    (129.3, 46.3),
    (132.8, 46.4),
    (133.8, 46.4),
    (137.7, 46.4),
    (138.6, 46.4),
    (142.6, 46.4),
    (143.6, 46.4),
    (147.2, 46.4),
    (148.1, 46.5),
    (152.1, 46.5),
    (153.1, 46.4),
    (153.1, 45.9),
    (153.1, 44.1),
    (155.4, 44.0),
    (160.9, 44.0),
    (164.1, 44.0),
    (164.1, 45.9),
    (164.1, 49.8),
    (165.1, 49.8),
    (168.2, 49.9),
    (169.3, 49.9),
    (172.4, 49.9),
    (173.4, 49.9),
    (176.4, 49.9),
    (176.6, 49.9),
    (177.5, 49.9),
    (178.0, 48.7),
    (178.6, 47.8),
    (179.1, 46.9),
    (180.1, 46.0),
    (181.8, 45.4),
    (183.4, 45.3),
    (185.7, 45.5),
    (187.8, 39.8),
    (186.7, 39.4),
    (187.6, 37.0),
    (189.2, 32.8),
    (190.4, 29.7),
    (191.5, 30.1),
    (193.9, 23.8),
    (191.2, 22.8),
    (192.0, 20.7),
    (191.1, 20.3),
    (196.9, 5.1),
    (198.1, 5.6),
    (198.5, 4.6),
    (210.0, 9.2),
    (209.5, 10.4),
    (238.2, 21.5),
    (238.5, 20.9),
    (239.9, 21.5),
    (240.3, 20.7),
    (250.6, 24.8),
    (249.4, 27.6),
    (250.6, 28.1),
    (246.3, 39.0),
    (247.0, 39.3),
    (249.4, 40.2),
    (249.2, 40.6),
    (248.0, 43.7),
    (247.8, 44.0),
    (245.6, 43.2),
    (244.7, 42.9),
    (241.0, 52.4),
    (239.9, 52.0),
    (239.1, 54.4),
    (237.1, 53.6),
    (236.7, 54.5),
    (226.3, 50.4),
    (226.7, 49.5),
    (225.2, 48.9),
    (226.5, 45.7),
    (217.5, 42.3),
    (220.8, 34.1),
    (211.4, 30.4),
    (209.2, 29.5),
    (206.6, 36.1),
    (208.8, 37.0),
    (204.8, 46.9),
    (202.1, 45.9),
    (199.7, 52.2),
    (202.4, 53.3),
    (199.0, 61.8),
    (197.5, 61.2),
    (194.7, 68.3),
    (191.3, 67.0),
    (191.4, 71.9),
    (185.3, 72.3),
    (185.5, 79.1),
    (163.8, 79.2),
    (163.8, 77.6),
    (161.0, 77.5),
    (158.6, 77.5),
    (141.5, 77.2),
    (130.9, 77.0),
    (113.1, 76.8),
    (110.2, 76.8),
    (110.1, 70.0),
    (101.2, 70.4),
    (101.2, 71.5),
    (92.6, 71.5),
    (85.9, 71.7),
    (57.9, 72.2),
    (58.0, 71.0),
    (32.2, 71.1),
    (32.3, 75.7),
    (25.7, 75.8),
    (25.6, 79.5),
    (26.6, 79.5),
    (26.6, 81.9),
    (27.8, 81.8),
    (28.0, 90.5),
    (26.7, 90.6),
    (26.9, 91.9),
    (24.9, 92.0),
    (24.8, 93.1),
    (6.9, 93.5),
    (6.8, 91.7),
    (5.3, 91.8),
    (5.3, 90.1),
    (4.0, 90.1),
    (3.9, 81.1),
    (5.1, 81.2),
    (5.1, 79.9),
];

/// Wall parts (height m, outline).
const WALLS: &[(f32, &[P])] = &[
    (
        15.7,
        &[
            (153.1, 45.9),
            (164.1, 45.9),
            (164.1, 49.8),
            (164.1, 50.2),
            (176.4, 50.2),
            (177.5, 50.2),
            (177.5, 49.9),
            (178.1, 49.9),
            (191.5, 50.0),
            (191.4, 59.9),
            (191.3, 66.2),
            (191.3, 67.0),
            (191.4, 71.9),
            (185.3, 72.3),
            (185.5, 79.1),
            (163.8, 79.2),
            (163.8, 77.6),
            (161.0, 77.5),
            (158.6, 77.5),
            (141.5, 77.2),
            (130.9, 77.0),
            (113.1, 76.8),
            (110.2, 76.8),
            (110.1, 70.0),
            (101.2, 70.4),
            (101.2, 71.5),
            (92.6, 71.5),
            (92.6, 70.8),
            (92.5, 62.4),
            (86.9, 62.4),
            (86.8, 51.0),
            (86.9, 49.6),
            (98.2, 49.6),
            (99.0, 49.4),
            (99.8, 49.7),
            (99.8, 50.1),
            (112.5, 50.1),
            (113.6, 50.1),
            (113.6, 49.8),
            (113.6, 46.1),
            (124.9, 46.4),
            (124.9, 46.7),
            (124.9, 47.5),
            (124.9, 49.2),
            (153.1, 49.1),
            (153.1, 47.5),
            (153.1, 46.4),
        ],
    ),
    (
        10.0,
        &[
            (191.4, 59.9),
            (191.3, 66.2),
            (191.3, 67.0),
            (194.7, 68.3),
            (197.5, 61.2),
            (199.0, 61.8),
            (202.4, 53.3),
            (199.7, 52.2),
            (195.1, 50.4),
        ],
    ),
    (
        12.0,
        &[
            (195.1, 50.4),
            (199.7, 52.2),
            (202.1, 45.9),
            (204.8, 46.9),
            (208.8, 37.0),
            (206.6, 36.1),
            (209.2, 29.5),
            (208.8, 29.3),
            (204.1, 27.5),
            (195.3, 50.0),
        ],
    ),
    (
        15.7,
        &[
            (192.4, 19.6),
            (197.5, 6.5),
            (198.7, 7.1),
            (199.0, 6.1),
            (208.5, 9.7),
            (208.3, 10.2),
            (208.0, 11.2),
            (209.0, 11.4),
            (238.9, 23.0),
            (239.2, 22.4),
            (240.6, 23.0),
            (240.9, 22.1),
            (249.1, 25.3),
            (247.9, 28.5),
            (249.1, 29.0),
            (240.5, 50.9),
            (239.4, 50.4),
            (238.4, 53.0),
            (236.5, 52.2),
            (236.1, 53.1),
            (234.7, 52.6),
            (227.5, 49.8),
            (227.9, 48.9),
            (226.4, 48.3),
            (227.3, 46.1),
            (226.5, 45.7),
            (229.7, 37.6),
            (220.8, 34.1),
            (211.4, 30.4),
            (209.2, 29.5),
            (208.8, 29.3),
            (204.1, 27.5),
            (195.3, 50.0),
            (195.1, 50.4),
            (191.4, 59.9),
            (191.5, 50.0),
            (178.2, 49.9),
            (179.3, 47.7),
            (180.5, 46.8),
            (181.9, 46.3),
            (186.4, 46.3),
            (195.3, 23.0),
            (192.7, 22.1),
            (193.5, 20.0),
        ],
    ),
    (
        15.7,
        &[
            (98.2, 49.6),
            (97.8, 48.0),
            (96.8, 46.6),
            (95.0, 45.4),
            (93.2, 45.2),
            (91.2, 45.1),
            (87.9, 36.3),
            (88.8, 36.0),
            (85.9, 27.9),
            (84.7, 28.4),
            (82.6, 22.8),
            (85.5, 21.4),
            (85.0, 20.1),
            (86.1, 19.6),
            (80.3, 5.5),
            (79.5, 5.8),
            (78.8, 4.0),
            (76.1, 4.4),
            (74.2, 5.0),
            (73.8, 4.2),
            (68.0, 6.5),
            (68.2, 7.2),
            (66.2, 8.0),
            (66.5, 9.1),
            (19.7, 24.0),
            (19.2, 22.7),
            (17.6, 23.3),
            (17.1, 22.3),
            (6.5, 25.9),
            (7.3, 29.7),
            (5.0, 30.1),
            (5.3, 32.0),
            (3.9, 32.2),
            (4.3, 39.5),
            (5.0, 39.5),
            (5.2, 41.6),
            (6.4, 41.4),
            (7.2, 80.6),
            (7.1, 80.8),
            (6.1, 80.8),
            (6.1, 81.9),
            (4.9, 82.0),
            (5.0, 89.3),
            (6.1, 89.2),
            (6.2, 90.7),
            (7.8, 90.7),
            (7.7, 92.4),
            (23.6, 92.1),
            (24.0, 92.1),
            (24.0, 91.0),
            (25.8, 91.0),
            (25.8, 89.8),
            (27.1, 89.9),
            (27.0, 82.7),
            (25.7, 82.7),
            (25.6, 80.5),
            (24.7, 80.5),
            (24.6, 74.8),
            (31.4, 75.0),
            (31.3, 70.2),
            (58.7, 70.2),
            (58.7, 71.4),
            (85.6, 70.8),
            (92.6, 70.8),
            (92.5, 62.4),
            (86.9, 62.4),
            (86.8, 51.0),
            (86.9, 49.6),
        ],
    ),
    (
        14.0,
        &[(217.5, 42.3), (226.5, 45.7), (229.7, 37.6), (220.8, 34.1)],
    ),
];

/// Roof zones above the wall top (min m, max m, outline).
const ZONES: &[(f32, f32, &[P])] = &[
    (
        16.0,
        18.0,
        &[
            (183.5, 70.8),
            (189.9, 70.5),
            (189.7, 51.4),
            (162.8, 51.2),
            (162.9, 46.0),
            (155.2, 45.9),
            (154.6, 45.9),
            (154.5, 47.9),
            (123.7, 47.8),
            (123.7, 46.3),
            (114.8, 46.1),
            (114.7, 51.2),
            (98.8, 51.2),
            (86.8, 51.0),
            (86.9, 62.4),
            (92.5, 62.4),
            (92.6, 70.8),
            (100.4, 70.6),
            (100.4, 69.4),
            (111.0, 69.1),
            (111.2, 75.7),
            (165.1, 76.2),
            (165.3, 77.7),
            (183.8, 77.5),
        ],
    ),
    (
        16.0,
        17.0,
        &[
            (160.9, 73.0),
            (181.2, 72.4),
            (181.1, 70.9),
            (181.0, 65.4),
            (160.8, 66.0),
        ],
    ),
    (
        12.0,
        13.5,
        &[
            (195.1, 50.4),
            (199.7, 52.2),
            (202.1, 45.9),
            (204.8, 46.9),
            (208.8, 37.0),
            (206.6, 36.1),
            (209.2, 29.5),
            (208.8, 29.3),
            (206.1, 36.3),
            (208.3, 37.2),
            (204.6, 46.5),
            (201.9, 45.4),
            (199.4, 51.7),
            (195.3, 50.0),
        ],
    ),
    (
        16.0,
        17.5,
        &[
            (227.8, 48.1),
            (238.2, 52.1),
            (247.9, 26.8),
            (201.5, 8.8),
            (186.7, 47.4),
            (181.8, 47.5),
            (180.7, 48.0),
            (179.8, 48.9),
            (178.4, 52.8),
            (190.8, 56.3),
            (203.0, 25.2),
            (232.2, 36.7),
        ],
    ),
    (
        16.0,
        18.0,
        &[(193.7, 21.9), (201.7, 25.1), (207.5, 10.2), (199.5, 7.0)],
    ),
];

/// Column centres (14 m shafts on 5 m pedestals).
const COLUMNS: &[P] = &[
    (133.3, 46.9),
    (138.1, 46.9),
    (128.8, 46.9),
    (143.1, 46.9),
    (125.4, 46.9),
    (124.2, 45.8),
    (147.6, 46.9),
    (123.2, 45.8),
    (152.7, 46.9),
    (113.1, 50.2),
    (153.9, 45.3),
    (115.3, 45.6),
    (154.8, 45.3),
    (114.3, 45.6),
    (108.4, 50.3),
    (164.6, 50.4),
    (162.5, 45.4),
    (163.4, 45.5),
    (104.4, 50.2),
    (168.7, 50.4),
    (100.3, 50.3),
    (99.6, 70.6),
    (98.3, 70.6),
    (97.7, 48.7),
    (173.0, 50.5),
    (93.8, 70.7),
    (94.8, 45.9),
    (177.0, 50.3),
    (178.8, 49.7),
    (92.4, 45.4),
    (180.3, 47.4),
    (88.6, 70.8),
    (90.1, 42.9),
    (184.2, 46.7),
    (88.5, 39.0),
    (83.6, 70.9),
    (186.9, 46.0),
    (87.8, 33.8),
    (78.8, 70.9),
    (86.5, 30.4),
    (188.8, 40.8),
    (190.1, 37.2),
    (74.9, 71.0),
    (84.0, 27.0),
    (191.4, 33.5),
    (82.7, 23.8),
    (85.6, 18.8),
    (192.9, 29.7),
    (85.2, 18.0),
    (69.9, 71.1),
    (194.4, 25.6),
    (83.8, 14.4),
    (65.1, 71.2),
    (192.6, 18.6),
    (193.0, 17.7),
    (82.2, 10.7),
    (194.1, 14.8),
    (60.1, 71.2),
    (80.9, 7.4),
    (80.5, 6.5),
    (57.5, 70.2),
    (195.4, 11.2),
    (196.6, 8.3),
    (196.9, 7.3),
    (52.5, 70.2),
    (73.2, 4.6),
    (72.2, 5.0),
    (200.8, 6.6),
    (69.5, 5.9),
    (201.7, 7.0),
    (68.6, 6.3),
    (65.5, 9.5),
    (48.5, 70.2),
    (206.5, 8.8),
    (208.6, 11.1),
    (207.4, 9.2),
    (61.2, 11.0),
    (44.5, 70.3),
    (56.3, 12.4),
    (214.4, 13.4),
    (228.8, 50.4),
    (40.8, 70.2),
    (229.6, 50.8),
    (51.8, 13.8),
    (221.2, 15.9),
    (47.5, 15.3),
    (233.5, 52.4),
    (36.5, 70.1),
    (234.4, 52.7),
    (43.0, 16.7),
    (32.8, 70.1),
    (230.2, 19.4),
    (31.2, 74.3),
    (38.6, 18.1),
    (30.3, 74.9),
    (240.9, 50.1),
    (241.3, 49.3),
    (242.5, 45.9),
    (34.2, 19.5),
    (26.2, 74.9),
    (27.0, 83.4),
    (243.9, 42.5),
    (238.5, 22.5),
    (27.0, 84.4),
    (27.1, 88.2),
    (24.6, 76.2),
    (27.1, 89.2),
    (24.7, 79.4),
    (29.9, 20.8),
    (245.5, 38.7),
    (242.4, 22.5),
    (243.4, 22.9),
    (247.1, 34.5),
    (23.1, 92.1),
    (25.2, 22.3),
    (22.2, 92.2),
    (248.6, 30.8),
    (247.0, 24.4),
    (248.9, 29.9),
    (247.9, 24.6),
];

type P = (f32, f32);

fn pip(x: f64, y: f64, poly: &[P]) -> bool {
    let mut inside = false;
    for i in 0..poly.len() {
        let (x1, y1) = (f64::from(poly[i].0), f64::from(poly[i].1));
        let (x2, y2) = (
            f64::from(poly[(i + 1) % poly.len()].0),
            f64::from(poly[(i + 1) % poly.len()].1),
        );
        if (y1 > y) != (y2 > y) && x < (x2 - x1) * (y - y1) / (y2 - y1) + x1 {
            inside = !inside;
        }
    }
    inside
}

/// Distance from a point to the polygon edge, and that edge's direction.
fn edge_dist(x: f64, y: f64, poly: &[P], min_len: f64) -> (f64, (f64, f64)) {
    let mut best = (f64::MAX, (1.0, 0.0));
    for i in 0..poly.len() {
        let (ax, ay) = (f64::from(poly[i].0), f64::from(poly[i].1));
        let (bx, by) = (
            f64::from(poly[(i + 1) % poly.len()].0),
            f64::from(poly[(i + 1) % poly.len()].1),
        );
        let (dx, dy) = (bx - ax, by - ay);
        let len2 = dx * dx + dy * dy;
        if len2 < min_len * min_len {
            continue;
        }
        let t = (((x - ax) * dx + (y - ay) * dy) / len2).clamp(0.0, 1.0);
        let d = (x - ax - t * dx).hypot(y - ay - t * dy);
        if d < best.0 {
            let l = len2.sqrt();
            let dir = if dx > 0.0 || (dx == 0.0 && dy > 0.0) {
                (dx / l, dy / l)
            } else {
                (-dx / l, -dy / l)
            };
            best = (d, dir);
        }
    }
    best
}

/// Rounded layer count of a height in metres.
fn layers(m: f32) -> i32 {
    m.round() as i32
}

/// Grid of cells over the square frame.
struct Plan {
    inside: Vec<bool>,
    /// Wall top layer; 0 for a portico cell (inside the outline but outside every wall part).
    wall: Vec<i32>,
    /// Roof zone over a cell: layers above the wall top.
    zone: Vec<i32>,
    /// Portico cell: layer of its entablature, 0 when no wall stands beside it.
    gal: Vec<i32>,
    /// Flat-roofed cell of the big north-west wing (gets the mansard ring and inner deck).
    wedge: Vec<bool>,
}

impl Plan {
    fn at(i: i32, j: i32) -> Option<usize> {
        (i >= 0 && j >= 0 && (i as usize) < NU && (j as usize) < NV)
            .then(|| j as usize * NU + i as usize)
    }

    fn open(&self, i: i32, j: i32) -> bool {
        Plan::at(i, j).is_none_or(|q| !self.inside[q])
    }

    fn portico(&self, i: i32, j: i32) -> bool {
        Plan::at(i, j).is_some_and(|q| self.inside[q] && self.wall[q] == 0)
    }
}

fn centre(i: usize, j: usize) -> (f64, f64) {
    (i as f64 + 0.5, j as f64 + 0.5)
}

/// Rasterises the outline, the wall heights from the OSM parts, the porticoes and the roof zones.
fn plan() -> Plan {
    let n = NU * NV;
    let mut p = Plan {
        inside: vec![false; n],
        wall: vec![0; n],
        zone: vec![0; n],
        gal: vec![0; n],
        wedge: vec![false; n],
    };
    for j in 0..NV {
        for i in 0..NU {
            let (x, y) = centre(i, j);
            let k = j * NU + i;
            if !pip(x, y, OUTLINE) {
                continue;
            }
            p.inside[k] = true;
            p.wall[k] = WALLS
                .iter()
                .filter(|(_, poly)| pip(x, y, poly))
                .map(|(h, _)| layers(*h))
                .max()
                .unwrap_or(0);
            for (min, max, poly) in ZONES {
                let n = (layers(*max) - layers(*min)).max(1);
                if layers(*min) == p.wall[k] && pip(x, y, poly) {
                    p.zone[k] = p.zone[k].max(n);
                }
            }
            p.wedge[k] = p.wall[k] == 16 && p.zone[k] == 0 && pip(x, y, WALLS[4].1);
        }
    }
    // a portico's entablature meets the cornice of the nearest wall
    for j in 0..NV as i32 {
        for i in 0..NU as i32 {
            if !p.portico(i, j) {
                continue;
            }
            let mut best = (i32::MAX, 0);
            for dj in -5..=5 {
                for di in -5..=5 {
                    if let Some(q) = Plan::at(i + di, j + dj) {
                        if p.wall[q] > 0 && di * di + dj * dj < best.0 {
                            best = (di * di + dj * dj, p.wall[q] - 1);
                        }
                    }
                }
            }
            p.gal[Plan::at(i, j).unwrap()] = best.1;
        }
    }
    p
}

/// Distance in cells (4-neighbourhood) to the nearest cell where `occ` is false; 1 on the edge.
fn depth(occ: &[bool]) -> Vec<u16> {
    let mut d = vec![0u16; occ.len()];
    let mut queue = std::collections::VecDeque::new();
    for j in 0..NV as i32 {
        for i in 0..NU as i32 {
            let k = Plan::at(i, j).unwrap();
            if !occ[k] {
                continue;
            }
            let edge = Dir::ALL.iter().any(|dr| {
                let (dx, dz) = dr.step();
                Plan::at(i + dx, j + dz).is_none_or(|q| !occ[q])
            });
            if edge {
                d[k] = 1;
                queue.push_back((i, j));
            }
        }
    }
    while let Some((i, j)) = queue.pop_front() {
        let dk = d[Plan::at(i, j).unwrap()];
        for dr in Dir::ALL {
            let (dx, dz) = dr.step();
            if let Some(q) = Plan::at(i + dx, j + dz) {
                if occ[q] && d[q] == 0 {
                    d[q] = dk + 1;
                    queue.push_back((i + dx, j + dz));
                }
            }
        }
    }
    d
}

/// Warm cream sandstone walls on a darker sandstone base, cut-sandstone trim, dark glass, slate roofs.
const WALL: Block = SMOOTH_SANDSTONE;
const RUSTIC: Block = SANDSTONE;
const TRIM: Block = CUT_SANDSTONE;
const GLAZING: Block = TINTED_GLASS;
const ROOF: Block = DEEPSLATE_TILES;
const ROOF_TOP: Block = POLISHED_DEEPSLATE;
const FLOOR_Y: [i32; 3] = [4, 8, 12];
/// Window bay (m) along the facade, and how many bays between pilasters.
const BAY: i32 = 5;
const PILASTER_EVERY: i32 = 10;

/// Roof deck: large two-tone panels (period 10 m).
fn deck(x: i32, z: i32) -> Part {
    b(
        if (x.div_euclid(10) + z.div_euclid(10)).rem_euclid(2) == 0 {
            SMOOTH_STONE
        } else {
            ANDESITE
        },
    )
}

/// Bay coordinate along the nearest long edge of a wall part.
fn bay(x: f64, y: f64) -> i32 {
    let dir = WALLS
        .iter()
        .map(|(_, poly)| edge_dist(x, y, poly, 6.0))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map_or((1.0, 0.0), |e| e.1);
    (x * dir.0 + y * dir.1).floor() as i32
}

/// Facade skin cell at layer `y` (1 ..= `top`): rusticated ground floor, string courses at 4, 8, 12,
/// tall dark windows in 5 m bays, a quartz pilaster every third bay and the cornice course at `top`.
fn facade(y: i32, top: i32, a: i32) -> Part {
    let k = a.rem_euclid(BAY);
    let window_bay = k == 2;
    if y == top {
        return b(TRIM);
    }
    if y == 4 {
        return b(BIRCH_PLANKS);
    }
    if y % 4 == 0 {
        return b(WALL);
    }
    if y < 4 {
        return if window_bay && (y == 2 || y == 3) {
            b(GLAZING)
        } else {
            b(RUSTIC)
        };
    }
    let floor = (y - 1) / 4 * 4;
    let last = (floor + 3).min(top - 1);
    if last - floor >= 2 && window_bay {
        return b(GLAZING);
    }
    if a.rem_euclid(PILASTER_EVERY) == 0 {
        return b(RUSTIC);
    }
    b(WALL)
}

/// Walls, floors and the roof deck, for every layer of the mass; pilasters and the cornice lip stand 1 m proud.
fn mass(g: &mut Grid, p: &Plan) {
    let top = p.wall.iter().copied().max().unwrap_or(0);
    for j in 0..NV as i32 {
        for i in 0..NU as i32 {
            let k = Plan::at(i, j).unwrap();
            if p.inside[k] {
                g.set(i, 0, j, b(SANDSTONE));
            }
        }
    }
    for y in 1..=top {
        let occ: Vec<bool> = (0..NU * NV).map(|k| p.wall[k] >= y).collect();
        let dep = depth(&occ);
        for j in 0..NV {
            for i in 0..NU {
                let k = j * NU + i;
                if !occ[k] {
                    continue;
                }
                let (x, z) = (i as i32, j as i32);
                let ht = p.wall[k];
                let d = dep[k];
                if d == 1 {
                    let (cx, cy) = centre(i, j);
                    let part = facade(y, ht, bay(cx, cy));
                    g.set(x, y, z, part);
                    // a straight face looking out of the outline gets relief
                    let outs: Vec<Dir> = Dir::ALL
                        .iter()
                        .copied()
                        .filter(|dr| {
                            let (dx, dz) = dr.step();
                            Plan::at(x + dx, z + dz).is_none_or(|q| !occ[q])
                        })
                        .collect();
                    if let [o] = outs[..] {
                        let (dx, dz) = o.step();
                        if p.open(x + dx, z + dz) {
                            if y == ht {
                                g.set(x + dx, y, z + dz, Part::Slab(CUT_SANDSTONE_SLAB, true));
                            } else if part == b(RUSTIC) && y > 4 {
                                g.set(x + dx, y, z + dz, b(TRIM));
                            }
                        }
                    }
                } else if d == 2 {
                    // a wall cell behind a window stays open
                    let behind_window = y < ht
                        && Dir::ALL.iter().any(|dr| {
                            let (dx, dz) = dr.step();
                            let Some(q) = Plan::at(x + dx, z + dz) else {
                                return false;
                            };
                            dep[q] == 1 && occ[q] && g.get(x + dx, y, z + dz) == Some(b(GLAZING))
                        });
                    if y == ht {
                        g.set(x, y, z, deck(x, z));
                    } else if !behind_window {
                        g.set(x, y, z, b(WALL));
                    }
                } else if y == ht {
                    g.set(x, y, z, deck(x, z));
                } else if FLOOR_Y.contains(&y) {
                    g.set(x, y, z, b(BIRCH_PLANKS));
                }
            }
        }
    }
}

/// Porticoes: a stone-brick step, the balcony slab with its balustrade, and the entablature that carries the
/// roof balustrade. (The columns themselves are set after the turn, see `columns`.)
fn porticoes(g: &mut Grid, p: &Plan) {
    for j in 0..NV as i32 {
        for i in 0..NU as i32 {
            if !p.portico(i, j) {
                continue;
            }
            let gal = p.gal[Plan::at(i, j).unwrap()];
            let front = Dir::ALL.iter().any(|dr| {
                let (dx, dz) = dr.step();
                p.open(i + dx, j + dz)
            });
            g.set(i, 1, j, Part::Slab(CUT_SANDSTONE_SLAB, false));
            if gal == 0 {
                continue;
            }
            g.set(i, 5, j, Part::Slab(CUT_SANDSTONE_SLAB, false));
            if front {
                g.set(i, 6, j, Part::Joined(SANDSTONE_WALL));
                g.set(i, gal + 2, j, Part::Joined(SANDSTONE_WALL));
            }
            g.set(i, gal, j, b(TRIM));
            g.set(i, gal + 1, j, Part::Slab(CUT_SANDSTONE_SLAB, false));
        }
    }
}

/// Mansard roof zones in full blocks and slabs: a slab eave, one block step, then the full height.
fn roofs(g: &mut Grid, p: &Plan) {
    let zone_occ: Vec<bool> = p.zone.iter().map(|&n| n > 0).collect();
    let dz = depth(&zone_occ);
    for j in 0..NV as i32 {
        for i in 0..NU as i32 {
            let k = Plan::at(i, j).unwrap();
            let n = p.zone[k];
            if n == 0 {
                continue;
            }
            let d = i32::from(dz[k]);
            let base = p.wall[k];
            match d {
                1 => g.set(i, base + 1, j, Part::Slab(DEEPSLATE_TILE_SLAB, false)),
                2 => g.set(i, base + 1, j, b(ROOF)),
                _ => {
                    for layer in 1..=n {
                        g.set(
                            i,
                            base + layer,
                            j,
                            b(if layer == n { ROOF_TOP } else { ROOF }),
                        );
                    }
                }
            }
            let (cx, cy) = centre(i as usize, j as usize);
            dormer(g, i, j, base, d, bay(cx, cy));
            pavilion(g, i, j, base + n, d, cx, cy);
            firewall(g, i, j, base + n, cx, cy);
        }
    }
    crown(g, p);
    attic(g, p);
    wedge_roof(g, p);
}

/// Dormer window every fifth metre on the mansard slope: a dark pane in the slope, a cream cheek above it
/// capped with a quartz slab.
fn dormer(g: &mut Grid, i: i32, j: i32, base: i32, d: i32, a: i32) {
    if a.rem_euclid(2 * BAY) != 2 {
        return;
    }
    match d {
        2 => g.set(i, base + 1, j, b(GLAZING)),
        3 => {
            g.set(i, base + 2, j, b(WALL));
            g.set(i, base + 3, j, Part::Slab(CUT_SANDSTONE_SLAB, false));
        }
        _ => {}
    }
}

/// The throne-room block behind the central portico stands higher: the slate roof steps up in two
/// 4 m wide terraces to a flat top.
fn pavilion(g: &mut Grid, i: i32, j: i32, top: i32, d: i32, x: f64, y: f64) {
    if d < 3 || !(118.0..=160.0).contains(&x) || !(52.0..=70.0).contains(&y) {
        return;
    }
    let r = (x - 118.0).min(160.0 - x).min(y - 52.0).min(70.0 - y);
    let extra = if r >= 8.0 {
        2
    } else if r >= 4.0 {
        1
    } else {
        0
    };
    for layer in 1..=extra {
        g.set(
            i,
            top + layer,
            j,
            b(if layer == extra { ROOF_TOP } else { ROOF }),
        );
    }
}

/// Cream firewalls with a quartz cap cross the slate roof where the central block meets the wings.
fn firewall(g: &mut Grid, i: i32, j: i32, top: i32, x: f64, y: f64) {
    if ((114.0..115.5).contains(&x) || (162.5..164.0).contains(&x)) && (51.0..77.0).contains(&y) {
        g.set(i, top + 1, j, b(WALL));
        g.set(i, top + 2, j, Part::Slab(CUT_SANDSTONE_SLAB, false));
    }
}

/// The north-west wing: a dark slate mansard ring (eave slab, then a stepped slope with
/// dormers up to a crest 4 m up), a lighter flat roof sunk inside it and a glass skylight over the middle (d >= 26).
fn wedge_roof(g: &mut Grid, p: &Plan) {
    let dw = depth(&p.wedge);
    for j in 0..NV as i32 {
        for i in 0..NU as i32 {
            let k = Plan::at(i, j).unwrap();
            if !p.wedge[k] {
                continue;
            }
            let d = i32::from(dw[k]);
            let base = p.wall[k];
            let (cx, cy) = centre(i as usize, j as usize);
            match d {
                1 => g.set(i, base + 1, j, Part::Slab(DEEPSLATE_TILE_SLAB, false)),
                2..=8 => {
                    let top = (d / 2 + 1).min(4);
                    for layer in 1..=top {
                        g.set(
                            i,
                            base + layer,
                            j,
                            b(if layer == top { ROOF_TOP } else { ROOF }),
                        );
                    }
                }
                9..=25 => g.set(i, base + 1, j, b(if d == 25 { TRIM } else { SMOOTH_STONE })),
                _ => g.set(i, base, j, b(GLASS)),
            }
            if d <= 3 {
                dormer(g, i, j, base, d, bay(cx, cy));
            }
        }
    }
}

/// A low raised crown on the wide flat decks (not mapped as a roof zone): a slab ramp, then a block layer.
fn crown(g: &mut Grid, p: &Plan) {
    let flat: Vec<bool> = (0..NU * NV)
        .map(|k| p.inside[k] && p.zone[k] == 0 && p.wall[k] == 16 && !p.wedge[k])
        .collect();
    let dd = depth(&flat);
    for j in 0..NV as i32 {
        for i in 0..NU as i32 {
            let k = Plan::at(i, j).unwrap();
            if !flat[k] || dd[k] < 5 {
                continue;
            }
            let y = p.wall[k] + 1;
            g.set(
                i,
                y,
                j,
                if dd[k] < 7 {
                    Part::Slab(POLISHED_ANDESITE_SLAB, false)
                } else {
                    b(POLISHED_ANDESITE)
                },
            );
        }
    }
}

/// The attic of the central block over the colonnade: pale wall and balustrade instead of slate.
fn attic(g: &mut Grid, p: &Plan) {
    for j in 0..NV as i32 {
        for i in 0..NU as i32 {
            let k = Plan::at(i, j).unwrap();
            let (x, y) = centre(i as usize, j as usize);
            if p.zone[k] == 0 || !(113.5..=164.2).contains(&x) || !(46.0..51.5).contains(&y) {
                continue;
            }
            let base = p.wall[k];
            let bayk = i.rem_euclid(BAY);
            g.set(i, base + 1, j, b(WALL));
            g.set(i, base + 2, j, b(if bayk == 2 { GLAZING } else { WALL }));
            g.set(i, base + 3, j, b(TRIM));
            g.set(i, base + 4, j, Part::Joined(SANDSTONE_WALL));
        }
    }
}

/// Balustrade along the roof edge where no roof zone stands.
fn parapet(g: &mut Grid, p: &Plan) {
    for j in 0..NV as i32 {
        for i in 0..NU as i32 {
            let k = Plan::at(i, j).unwrap();
            if p.wall[k] == 0 || p.zone[k] > 0 || p.wedge[k] {
                continue;
            }
            let ht = p.wall[k];
            let edge = Dir::ALL.iter().any(|dr| {
                let (dx, dz) = dr.step();
                p.open(i + dx, j + dz)
                    || Plan::at(i + dx, j + dz).is_some_and(|q| p.wall[q] > 0 && p.wall[q] < ht)
            });
            if edge {
                g.set(i, ht + 1, j, Part::Joined(SANDSTONE_WALL));
            }
        }
    }
}

/// Columns in the turned world grid (round shafts must not be resampled): a quartz-brick pedestal, fluted
/// shaft and chiseled capital under the entablature, at the mapped column centres.
fn columns(g: &mut Grid, anchor: (f64, f64)) -> usize {
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    let mut n = 0;
    for &(u, v) in COLUMNS {
        let (a, bb) = (f64::from(u) - PIVOT.0, f64::from(v) - PIVOT.1);
        let (i, j) = (
            (anchor.0 + c * a - s * bb).floor() as i32,
            (anchor.1 + s * a + c * bb).floor() as i32,
        );
        g.set(i, 0, j, b(SANDSTONE));
        for y in 1..=4 {
            g.set(i, y, j, b(CUT_SANDSTONE));
        }
        for y in 5..=13 {
            g.set(i, y, j, b(SMOOTH_SANDSTONE));
        }
        g.set(i, 14, j, b(CHISELED_SANDSTONE));
        g.set(i, 15, j, b(TRIM));
        n += 1;
    }
    n
}

pub fn build() -> PalettizedSchematic {
    let p = plan();
    let mut g = Grid::default();
    mass(&mut g, &p);
    porticoes(&mut g, &p);
    roofs(&mut g, &p);
    parapet(&mut g, &p);
    let (mut world, anchor) = turn(&g, TURN_DEG, PIVOT);
    debug_assert_eq!(
        (anchor.0.round() as i32, anchor.1.round() as i32),
        ANCH,
        "pivot cell moved: update ANCH"
    );
    columns(&mut world, anchor);
    // Portico end cells whose column the turn lost: bridge the diagonal ones, drop the rest.
    tie_small(&mut world, GROUND_Y, 8);
    drop_floating(&mut world, 1, 8);
    finish(&world)
}
