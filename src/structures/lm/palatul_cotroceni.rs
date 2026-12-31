//! Palatul Cotroceni (Bucharest, Q733838), the Romanian presidential palace, at one block per metre, x east, y up, z south.
//!
//! The footprint is the mapped building itself: OSM relation 2272921 (outer way 23557098 minus the two courtyards, 170952565
//! west and 170952564 main, where the Cotroceni church stands as its own building), split into the 20 `building:part` ways
//! that carry `building:levels` and `roof:shape`. Every cell is extruded from its part: 4.5 m per level (an estimate; no
//! published eaves height), hollow two-block walls with recessed windows, string courses, quoins and a cornice, and the part's
//! roof (hipped with a flat top, pyramidal on the turrets and the tower, flat with a parapet). On top of that: the tower on
//! the south front (part 1455947185), the hemicycle colonnade with the pediment on the main courtyard front, and the spire.
//! The church is not part of the tagged element and is left to the generator. The outline runs 1 degree off north-south
//! (OSM min-rectangle axis 91 deg) and is rasterised exactly, so the model is not turned.
//! Sources: Wikipedia "Cotroceni Palace" (Paul Gottereau, 1893-95; Cerchez north wing 1915-26), OSM relation 2272921.

use super::kit::*;

/// Ground point the anchor is pinned to: the centroid of the OSM outline.
pub const LAT: f64 = 44.4340558;
pub const LON: f64 = 26.0618493;
/// OSM building:part ways of the palace (they carry no wikidata tag). The church and its parts are not listed.
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 1185313187),
    ("way", 1185313201),
    ("way", 1455947184),
    ("way", 1455947185),
    ("way", 1455947186),
    ("way", 1455947187),
    ("way", 1455947188),
    ("way", 1455947189),
    ("way", 1455947190),
    ("way", 1455947191),
    ("way", 1455947192),
    ("way", 1455947193),
    ("way", 1455947194),
    ("way", 1455947195),
    ("way", 1455947196),
    ("way", 1455947197),
    ("way", 1455947198),
    ("way", 1455947199),
    ("way", 1455947201),
    ("way", 1455947202),
];
/// Model XZ that lands on (`LAT`, `LON`): the outline centroid (14.3 m east, 5.8 m south of the site point, model origin at -88, -59).
pub const ANCHOR_X: f64 = 102.3;
pub const ANCHOR_Z: f64 = 64.8;
pub const GROUND_Y: i32 = 0;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// All palace parts are listed in `OSM_IDS`; a suppress box would also hide the church in the courtyard.
pub const SUPPRESS_HALF_X: f64 = 0.0;
pub const SUPPRESS_HALF_Z: f64 = 0.0;
pub const REACH_M: i32 = 104;
pub const HEIGHT: i32 = 34;

const W: usize = 176;
const D: usize = 142;
/// Metres per building level (estimate) and the plinth / base courses.
const LEVEL_H: f64 = 4.5;
const BASE_ROWS: i32 = 2;

#[derive(Clone, Copy, PartialEq)]
enum Roof {
    Flat,
    Hipped,
    Pyramid,
}

/// Hemicycle colonnade on the main courtyard front: centre, radius, and the pediment span above the chord.
const PORTICO: (f32, f32, f32) = (86.3, 98.5, 6.8);
const TOWER_ID: u64 = 1455947185;
/// OSM gives the tower 4 levels like its neighbours; it is drawn one storey taller so it stands out above the 3-level wings.
const TOWER_LEVELS: i32 = 5;

const OUTER: &[(f32, f32)] = &[
    (3.5, 14.1),
    (13.4, 14.4),
    (13.4, 13.3),
    (20.4, 13.6),
    (20.4, 14.6),
    (25.9, 14.8),
    (26.3, 3.8),
    (32.1, 4.0),
    (32.2, 1.3),
    (44.0, 1.7),
    (43.9, 5.4),
    (65.8, 6.1),
    (65.5, 15.9),
    (70.5, 16.1),
    (70.5, 14.2),
    (76.7, 14.4),
    (76.6, 19.2),
    (104.7, 20.1),
    (106.3, 20.2),
    (106.4, 17.4),
    (111.1, 17.5),
    (111.2, 15.5),
    (112.2, 13.9),
    (113.8, 13.3),
    (117.8, 13.5),
    (118.2, 2.8),
    (119.0, 2.8),
    (128.6, 3.2),
    (129.4, 3.2),
    (128.9, 14.4),
    (133.2, 14.6),
    (132.8, 21.7),
    (156.4, 22.5),
    (156.6, 19.1),
    (164.0, 19.4),
    (163.9, 22.3),
    (169.7, 22.5),
    (169.6, 25.2),
    (171.0, 25.2),
    (170.7, 33.6),
    (168.7, 33.5),
    (168.7, 36.1),
    (172.3, 36.2),
    (171.8, 54.3),
    (167.5, 54.2),
    (167.4, 57.6),
    (171.0, 57.7),
    (170.7, 67.0),
    (167.2, 66.9),
    (166.8, 77.7),
    (165.2, 77.7),
    (165.1, 81.1),
    (162.5, 81.0),
    (161.9, 100.4),
    (164.4, 100.5),
    (164.4, 102.4),
    (165.7, 103.1),
    (165.5, 107.1),
    (164.1, 107.9),
    (163.5, 126.2),
    (163.3, 134.2),
    (160.5, 134.2),
    (160.5, 135.1),
    (160.5, 136.0),
    (145.8, 135.7),
    (145.9, 133.9),
    (143.7, 133.9),
    (143.7, 131.0),
    (142.7, 131.0),
    (142.9, 124.1),
    (135.8, 123.9),
    (135.6, 130.4),
    (135.1, 130.4),
    (103.4, 129.7),
    (103.6, 122.8),
    (102.3, 122.7),
    (92.9, 122.5),
    (92.6, 139.0),
    (77.8, 138.6),
    (77.9, 133.0),
    (78.2, 122.8),
    (73.6, 122.7),
    (73.5, 123.9),
    (73.5, 125.4),
    (58.5, 125.1),
    (58.6, 123.5),
    (58.7, 122.1),
    (54.3, 122.0),
    (54.6, 109.0),
    (58.7, 109.1),
    (58.7, 107.1),
    (60.4, 107.1),
    (60.5, 102.2),
    (0.7, 100.6),
    (1.6, 65.8),
    (0.6, 64.8),
    (0.7, 58.4),
    (1.9, 57.8),
    (3.3, 19.8),
    (2.4, 19.8),
    (2.5, 15.6),
    (3.4, 15.6),
];
const COURT_W: &[(f32, f32)] = &[
    (18.7, 29.1),
    (58.1, 30.9),
    (57.0, 56.8),
    (60.1, 57.0),
    (60.1, 59.0),
    (59.8, 69.8),
    (59.7, 71.9),
    (56.5, 71.9),
    (55.8, 87.1),
    (55.4, 87.1),
    (49.2, 86.9),
    (19.6, 86.1),
    (16.6, 86.0),
    (17.3, 67.0),
    (15.2, 67.0),
    (14.4, 67.1),
    (14.5, 65.2),
    (14.7, 59.2),
    (14.8, 56.9),
    (15.7, 56.9),
    (17.7, 57.0),
    (18.0, 49.2),
    (18.3, 42.3),
    (22.4, 42.2),
    (22.6, 35.1),
    (18.4, 35.0),
];
const COURT_C: &[(f32, f32)] = &[
    (72.5, 32.2),
    (99.4, 33.1),
    (99.3, 36.8),
    (104.2, 37.0),
    (114.5, 37.3),
    (114.6, 35.6),
    (117.1, 35.7),
    (117.0, 37.5),
    (127.9, 37.9),
    (127.9, 36.0),
    (147.9, 36.7),
    (147.5, 48.0),
    (144.5, 47.9),
    (144.3, 52.6),
    (144.1, 59.8),
    (146.7, 59.9),
    (146.5, 65.7),
    (144.6, 65.6),
    (144.4, 72.4),
    (146.1, 72.5),
    (146.0, 76.7),
    (147.9, 76.7),
    (147.8, 79.3),
    (147.8, 80.4),
    (149.7, 80.6),
    (149.1, 100.0),
    (146.7, 99.9),
    (146.6, 101.1),
    (139.7, 100.8),
    (139.7, 99.1),
    (101.0, 97.7),
    (101.0, 98.5),
    (99.1, 98.5),
    (96.2, 98.5),
    (93.9, 98.4),
    (93.0, 98.4),
    (93.1, 96.6),
    (92.6, 94.6),
    (91.4, 92.8),
    (89.7, 91.4),
    (87.7, 90.7),
    (85.6, 90.6),
    (83.5, 91.2),
    (81.8, 92.4),
    (80.4, 94.0),
    (79.7, 96.1),
    (79.7, 98.2),
    (78.6, 98.1),
    (78.5, 97.4),
    (69.1, 97.1),
    (70.1, 71.9),
    (71.4, 71.9),
    (71.5, 70.1),
    (71.6, 65.7),
    (71.7, 61.4),
    (71.8, 59.3),
    (71.9, 58.0),
    (71.1, 57.9),
];
/// Cerchez's north wing: the Hurezi-style loggia (OSM part 1185313201) and a second columned pavilion (id 1, no OSM part: it
/// is cut out of the hall part 1185313187 on the north face) are drawn open, on columns under a hipped roof.
const PAVILIONS: &[u64] = &[1185313201, 1];
#[allow(clippy::type_complexity)]
const PARTS: &[(u64, u8, Roof, &[(f32, f32)])] = &[
    (
        1,
        1,
        Roof::Hipped,
        &[(32.1, 1.3), (44.0, 1.7), (43.9, 5.4), (32.1, 5.4)],
    ),
    (
        1185313187,
        2,
        Roof::Flat,
        &[
            (26.3, 3.8),
            (25.9, 14.8),
            (30.6, 14.9),
            (30.9, 5.7),
            (38.6, 6.0),
            (38.3, 15.0),
            (65.5, 15.9),
            (65.8, 6.1),
            (43.9, 5.4),
            (44.0, 1.7),
            (32.2, 1.3),
            (32.1, 4.0),
        ],
    ),
    (
        1185313201,
        1,
        Roof::Hipped,
        &[(119.0, 2.8), (118.7, 9.7), (128.3, 10.1), (128.6, 3.2)],
    ),
    (
        1455947184,
        2,
        Roof::Flat,
        &[
            (128.9, 15.6),
            (128.9, 14.4),
            (129.4, 3.2),
            (128.6, 3.2),
            (119.0, 2.8),
            (118.2, 2.8),
            (117.8, 13.5),
            (117.7, 14.9),
            (119.6, 15.0),
            (119.7, 13.5),
            (127.1, 13.8),
            (127.0, 15.5),
        ],
    ),
    (
        1455947185,
        4,
        Roof::Hipped,
        &[
            (80.0, 116.4),
            (79.8, 122.8),
            (79.7, 126.5),
            (81.6, 128.2),
            (89.5, 128.5),
            (91.2, 126.9),
            (91.5, 116.7),
            (89.8, 115.0),
            (81.9, 114.7),
        ],
    ),
    (
        1455947186,
        2,
        Roof::Flat,
        &[(73.5, 123.9), (58.6, 123.5), (58.5, 125.1), (73.5, 125.4)],
    ),
    (
        1455947187,
        2,
        Roof::Hipped,
        &[
            (106.3, 20.2),
            (106.4, 17.4),
            (111.1, 17.5),
            (111.2, 15.5),
            (112.2, 13.9),
            (113.8, 13.3),
            (117.8, 13.5),
            (117.7, 14.9),
            (117.5, 20.6),
            (109.7, 20.3),
        ],
    ),
    (
        1455947188,
        2,
        Roof::Hipped,
        &[
            (128.9, 14.4),
            (133.2, 14.6),
            (132.8, 21.7),
            (128.7, 21.6),
            (128.9, 15.6),
        ],
    ),
    (
        1455947189,
        2,
        Roof::Hipped,
        &[
            (107.8, 115.3),
            (107.5, 122.5),
            (129.1, 123.4),
            (129.4, 116.2),
        ],
    ),
    (
        1455947190,
        3,
        Roof::Hipped,
        &[
            (2.0, 66.2),
            (1.6, 65.8),
            (0.6, 64.8),
            (0.7, 58.4),
            (1.9, 57.8),
            (2.4, 57.5),
            (13.1, 57.9),
            (14.7, 59.2),
            (14.5, 65.2),
            (13.0, 66.5),
        ],
    ),
    (
        1455947191,
        3,
        Roof::Pyramid,
        &[
            (66.3, 24.0),
            (67.5, 24.1),
            (68.5, 23.3),
            (68.6, 21.9),
            (67.8, 21.1),
            (66.5, 21.0),
            (65.6, 21.7),
            (65.5, 23.2),
        ],
    ),
    (
        1455947192,
        2,
        Roof::Flat,
        &[
            (79.7, 126.5),
            (79.8, 122.8),
            (78.2, 122.8),
            (77.8, 138.6),
            (92.6, 139.0),
            (92.9, 122.5),
            (102.3, 122.7),
            (103.6, 122.8),
            (103.4, 129.7),
            (135.1, 130.4),
            (135.6, 130.4),
            (135.8, 123.9),
            (142.9, 124.1),
            (142.9, 119.3),
            (134.5, 118.6),
            (134.8, 111.5),
            (132.1, 111.3),
            (132.0, 112.2),
            (128.3, 111.9),
            (128.4, 111.1),
            (122.1, 110.9),
            (122.1, 111.7),
            (118.4, 111.5),
            (118.4, 110.8),
            (112.3, 110.5),
            (112.3, 111.3),
            (108.6, 111.1),
            (108.7, 110.4),
            (106.1, 110.3),
            (106.2, 113.2),
            (104.1, 113.0),
            (104.0, 117.6),
            (91.5, 116.7),
            (91.2, 126.9),
            (89.5, 128.5),
            (81.6, 128.2),
        ],
    ),
    (
        1455947193,
        2,
        Roof::Hipped,
        &[
            (71.5, 70.1),
            (71.4, 71.9),
            (70.1, 71.9),
            (69.1, 97.1),
            (69.2, 102.4),
            (60.5, 102.2),
            (0.7, 100.6),
            (1.6, 65.8),
            (2.0, 66.2),
            (13.0, 66.5),
            (14.5, 65.2),
            (14.4, 67.1),
            (15.2, 67.0),
            (17.3, 67.0),
            (16.6, 86.0),
            (19.6, 86.1),
            (49.2, 86.9),
            (55.4, 87.1),
            (55.8, 87.1),
            (56.5, 71.9),
            (59.7, 71.9),
            (59.8, 69.8),
        ],
    ),
    (
        1455947194,
        2,
        Roof::Flat,
        &[(161.9, 100.4), (162.5, 81.0), (149.7, 80.6), (149.1, 100.0)],
    ),
    (
        1455947195,
        2,
        Roof::Hipped,
        &[
            (1.9, 57.8),
            (3.3, 19.8),
            (2.4, 19.8),
            (2.5, 15.6),
            (3.4, 15.6),
            (3.5, 14.1),
            (13.4, 14.4),
            (13.4, 13.3),
            (20.4, 13.6),
            (20.4, 14.6),
            (25.9, 14.8),
            (30.6, 14.9),
            (30.9, 5.7),
            (38.6, 6.0),
            (38.3, 15.0),
            (65.5, 15.9),
            (70.5, 16.1),
            (70.0, 32.1),
            (72.5, 32.2),
            (71.1, 57.9),
            (71.9, 58.0),
            (71.8, 59.3),
            (60.1, 59.0),
            (60.1, 57.0),
            (57.0, 56.8),
            (58.1, 30.9),
            (18.7, 29.1),
            (18.4, 35.0),
            (22.6, 35.1),
            (22.4, 42.2),
            (18.3, 42.3),
            (18.0, 49.2),
            (17.7, 57.0),
            (15.7, 56.9),
            (14.8, 56.9),
            (14.7, 59.2),
            (13.1, 57.9),
            (2.4, 57.5),
        ],
    ),
    (
        1455947196,
        3,
        Roof::Pyramid,
        &[
            (60.1, 59.0),
            (59.8, 69.8),
            (71.5, 70.1),
            (71.6, 65.7),
            (71.7, 61.4),
            (71.8, 59.3),
        ],
    ),
    (
        1455947197,
        4,
        Roof::Pyramid,
        &[
            (62.8, 102.7),
            (61.5, 104.1),
            (61.5, 106.1),
            (62.6, 107.5),
            (64.8, 107.6),
            (66.2, 106.3),
            (66.4, 104.3),
            (65.1, 102.8),
        ],
    ),
    (
        1455947198,
        4,
        Roof::Hipped,
        &[
            (78.1, 114.3),
            (81.5, 114.3),
            (82.6, 113.2),
            (82.7, 109.0),
            (81.5, 107.6),
            (78.1, 107.6),
            (76.8, 108.9),
            (76.7, 113.1),
        ],
    ),
    (
        1455947199,
        2,
        Roof::Flat,
        &[
            (164.4, 102.4),
            (164.1, 107.9),
            (165.5, 107.1),
            (165.7, 103.1),
        ],
    ),
    (
        1455947201,
        3,
        Roof::Hipped,
        &[
            (76.7, 14.4),
            (70.5, 14.2),
            (70.5, 16.1),
            (70.0, 32.1),
            (72.5, 32.2),
            (99.4, 33.1),
            (99.3, 36.8),
            (104.2, 37.0),
            (114.5, 37.3),
            (114.6, 35.6),
            (117.1, 35.7),
            (117.0, 37.5),
            (127.9, 37.9),
            (127.9, 36.0),
            (147.9, 36.7),
            (147.5, 48.0),
            (144.5, 47.9),
            (144.3, 52.6),
            (144.1, 59.8),
            (146.7, 59.9),
            (146.5, 65.7),
            (144.6, 65.6),
            (144.4, 72.4),
            (146.1, 72.5),
            (146.0, 76.7),
            (147.9, 76.7),
            (147.8, 79.3),
            (147.8, 80.4),
            (149.7, 80.6),
            (162.5, 81.0),
            (165.1, 81.1),
            (165.2, 77.7),
            (166.8, 77.7),
            (167.2, 66.9),
            (170.7, 67.0),
            (171.0, 57.7),
            (167.4, 57.6),
            (167.5, 54.2),
            (171.8, 54.3),
            (172.3, 36.2),
            (168.7, 36.1),
            (168.7, 33.5),
            (170.7, 33.6),
            (171.0, 25.2),
            (169.6, 25.2),
            (169.7, 22.5),
            (163.9, 22.3),
            (164.0, 19.4),
            (156.6, 19.1),
            (156.4, 22.5),
            (132.8, 21.7),
            (128.7, 21.6),
            (128.9, 15.6),
            (127.0, 15.5),
            (127.1, 13.8),
            (119.7, 13.5),
            (119.6, 15.0),
            (117.7, 14.9),
            (117.5, 20.6),
            (109.7, 20.3),
            (106.3, 20.2),
            (104.7, 20.1),
            (76.6, 19.2),
        ],
    ),
    (
        1455947202,
        3,
        Roof::Hipped,
        &[
            (164.1, 107.9),
            (164.4, 102.4),
            (164.4, 100.5),
            (161.9, 100.4),
            (149.1, 100.0),
            (146.7, 99.9),
            (146.6, 101.1),
            (139.7, 100.8),
            (139.7, 99.1),
            (101.0, 97.7),
            (101.0, 98.5),
            (99.1, 98.5),
            (96.2, 98.5),
            (93.9, 98.4),
            (93.0, 98.4),
            (93.1, 96.6),
            (92.6, 94.6),
            (91.4, 92.8),
            (89.7, 91.4),
            (87.7, 90.7),
            (85.6, 90.6),
            (83.5, 91.2),
            (81.8, 92.4),
            (80.4, 94.0),
            (79.7, 96.1),
            (79.7, 98.2),
            (78.6, 98.1),
            (78.5, 97.4),
            (69.1, 97.1),
            (69.2, 102.4),
            (60.5, 102.2),
            (60.4, 107.1),
            (58.7, 107.1),
            (58.7, 109.1),
            (54.6, 109.0),
            (54.3, 122.0),
            (58.7, 122.1),
            (58.6, 123.5),
            (73.5, 123.9),
            (73.6, 122.7),
            (78.2, 122.8),
            (79.8, 122.8),
            (80.0, 116.4),
            (81.9, 114.7),
            (89.8, 115.0),
            (91.5, 116.7),
            (104.0, 117.6),
            (104.1, 113.0),
            (106.2, 113.2),
            (106.1, 110.3),
            (108.7, 110.4),
            (108.6, 111.1),
            (112.3, 111.3),
            (112.3, 110.5),
            (118.4, 110.8),
            (118.4, 111.5),
            (122.1, 111.7),
            (122.1, 110.9),
            (128.4, 111.1),
            (128.3, 111.9),
            (132.0, 112.2),
            (132.1, 111.3),
            (134.8, 111.5),
            (134.5, 118.6),
            (142.9, 119.3),
            (142.9, 124.1),
            (142.7, 131.0),
            (143.7, 131.0),
            (143.7, 133.9),
            (145.9, 133.9),
            (145.8, 135.7),
            (160.5, 136.0),
            (160.5, 134.2),
            (163.3, 134.2),
        ],
    ),
];

fn pip(poly: &[(f32, f32)], x: f32, z: f32) -> bool {
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let ((xi, zi), (xj, zj)) = (poly[i], poly[j]);
        if (zi > z) != (zj > z) && x < (xj - xi) * (z - zi) / (zj - zi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn area(poly: &[(f32, f32)]) -> f32 {
    let mut a = 0.0;
    for i in 0..poly.len() {
        let (p, q) = (poly[i], poly[(i + 1) % poly.len()]);
        a += p.0 * q.1 - q.0 * p.1;
    }
    a.abs() / 2.0
}

/// Floor level `k` of a part: y of the slab that closes storey `k - 1` (level 0 is the ground slab).
fn floor_y(k: i32) -> i32 {
    1 + (f64::from(k) * LEVEL_H).round() as i32
}

/// Per-cell data of the footprint.
struct Site {
    fp: Vec<bool>,
    /// Index into `PARTS` (or `usize::MAX` where no part covers the cell).
    owner: Vec<usize>,
    portico: Vec<bool>,
    /// Top layer of the walls, and the top layer of the roof.
    wall: Vec<i32>,
    top: Vec<i32>,
}

impl Site {
    fn at(&self, x: i32, z: i32) -> Option<usize> {
        (x >= 0 && z >= 0 && (x as usize) < W && (z as usize) < D)
            .then(|| z as usize * W + x as usize)
    }

    fn wall_at(&self, x: i32, z: i32) -> i32 {
        self.at(x, z)
            .map_or(0, |i| if self.fp[i] { self.wall[i] } else { 0 })
    }

    fn top_at(&self, x: i32, z: i32) -> i32 {
        self.at(x, z)
            .map_or(0, |i| if self.fp[i] { self.top[i] } else { 0 })
    }

    fn levels(&self, i: usize) -> i32 {
        PARTS.get(self.owner[i]).map_or(2, |p| {
            if p.0 == TOWER_ID {
                TOWER_LEVELS
            } else {
                i32::from(p.1)
            }
        })
    }

    fn pavilion(&self, i: usize) -> bool {
        PARTS
            .get(self.owner[i])
            .is_some_and(|p| PAVILIONS.contains(&p.0))
    }

    /// The big hall of the north wing (OSM part 1185313187), flat with a balustraded terrace on top.
    fn hall(&self, i: usize) -> bool {
        PARTS.get(self.owner[i]).is_some_and(|p| p.0 == 1185313187)
    }

    fn roof(&self, i: usize) -> Roof {
        PARTS.get(self.owner[i]).map_or(Roof::Flat, |p| p.2)
    }

    /// Chebyshev distance (1 on the edge) to the nearest cell of another part or outside the footprint, up to `max`.
    fn edge_dist(&self, x: i32, z: i32, max: i32) -> i32 {
        let me = self.owner[self.at(x, z).unwrap()];
        for r in 1..=max {
            for dz in -r..=r {
                for dx in -r..=r {
                    if dx.abs().max(dz.abs()) != r {
                        continue;
                    }
                    let other = match self.at(x + dx, z + dz) {
                        Some(i) => !self.fp[i] || self.owner[i] != me,
                        None => true,
                    };
                    if other {
                        return r;
                    }
                }
            }
        }
        max + 1
    }

    /// Directions in which a lower wall (or open air) lies next to the cell at layer `y`.
    fn open_dirs(&self, x: i32, z: i32, y: i32) -> Vec<Dir> {
        Dir::ALL
            .into_iter()
            .filter(|d| {
                let (dx, dz) = d.step();
                self.wall_at(x + dx, z + dz) < y
            })
            .collect()
    }

    /// A cell of the two-block skin: open to a lower wall at distance 1 or 2.
    fn skin(&self, x: i32, z: i32, y: i32) -> bool {
        Dir::ALL.into_iter().any(|d| {
            let (dx, dz) = d.step();
            self.wall_at(x + dx, z + dz) < y || self.wall_at(x + 2 * dx, z + 2 * dz) < y
        })
    }
}

fn site() -> Site {
    let mut order: Vec<usize> = (0..PARTS.len()).collect();
    order.sort_by(|&a, &b| area(PARTS[b].3).total_cmp(&area(PARTS[a].3)));
    let n = W * D;
    let mut s = Site {
        fp: vec![false; n],
        owner: vec![usize::MAX; n],
        portico: vec![false; n],
        wall: vec![0; n],
        top: vec![0; n],
    };
    let (pc, pz, pr) = PORTICO;
    for z in 0..D {
        for x in 0..W {
            let (cx, cz) = (x as f32 + 0.5, z as f32 + 0.5);
            let i = z * W + x;
            let ring =
                pip(OUTER, cx, cz) as u8 + pip(COURT_W, cx, cz) as u8 + pip(COURT_C, cx, cz) as u8;
            s.fp[i] = ring % 2 == 1;
            if !s.fp[i] {
                continue;
            }
            for &p in &order {
                if pip(PARTS[p].3, cx, cz) {
                    s.owner[i] = p;
                }
            }
            s.portico[i] = cz < pz && (cx - pc).hypot(cz - pz) <= pr;
        }
    }
    for i in 0..n {
        if s.fp[i] {
            s.wall[i] = floor_y(s.levels(i)) + if s.pavilion(i) { 2 } else { 0 };
        }
    }
    for z in 0..D as i32 {
        for x in 0..W as i32 {
            let i = z as usize * W + x as usize;
            if !s.fp[i] {
                continue;
            }
            let hw = s.wall[i];
            s.top[i] = match s.roof(i) {
                Roof::Flat => hw,
                Roof::Hipped => {
                    let cap = if s.levels(i) >= 3 { 5 } else { 4 };
                    hw + s.edge_dist(x, z, cap).min(cap)
                }
                Roof::Pyramid => {
                    let pitch = if PARTS.get(s.owner[i]).is_some_and(|p| p.0 == TOWER_ID) {
                        1.5
                    } else {
                        1.8
                    };
                    hw + (f64::from(s.edge_dist(x, z, 10)) * pitch).round() as i32
                }
            };
            if s.portico[i] {
                // Half cone over the colonnade, two storeys up.
                let r = (x as f32 + 0.5 - pc).hypot(z as f32 + 0.5 - pz);
                s.wall[i] = floor_y(2) + 1;
                s.top[i] = s.wall[i] + 1 + ((pr - r) * 0.9) as i32;
            }
        }
    }
    s
}

pub fn build() -> PalettizedSchematic {
    let s = site();
    let mut g = Grid::default();
    for z in 0..D as i32 {
        for x in 0..W as i32 {
            let i = z as usize * W + x as usize;
            if !s.fp[i] {
                continue;
            }
            if s.pavilion(i) {
                pavilion_cell(&mut g, &s, x, z, i);
            } else if s.portico[i] {
                portico_cell(&mut g, x, z);
            } else {
                walls(&mut g, &s, x, z, i);
            }
            roof(&mut g, &s, x, z, i);
        }
    }
    windows(&mut g, &s);
    portico_columns(&mut g, &s);
    pediment(&mut g, &s);
    spire(&mut g, &s);
    finish(&g)
}

fn is_axis(d: Dir) -> bool {
    matches!(d, Dir::N | Dir::S)
}

/// Walls of one cell: plinth, sandstone storeys with string courses and quoins, cornice, floors.
fn walls(g: &mut Grid, s: &Site, x: i32, z: i32, i: usize) {
    let hw = s.wall[i];
    let levels = s.levels(i);
    g.set(x, 0, z, b(STONE_BRICKS));
    let floors: Vec<i32> = (1..=levels).map(floor_y).collect();
    for y in 1..=hw {
        let open = s.open_dirs(x, z, y);
        let skin = !open.is_empty() || s.skin(x, z, y);
        if y == hw {
            let part = match open.first() {
                Some(d) if s.skin(x, z, y) => hung(SMOOTH_QUARTZ_STAIRS, d.back()),
                _ if skin => b(SMOOTH_QUARTZ),
                _ if s.hall(i) => b(SMOOTH_QUARTZ),
                _ => b(SMOOTH_STONE),
            };
            g.set(x, y, z, part);
        } else if skin {
            let corner = open.iter().any(|d| is_axis(*d)) && open.iter().any(|d| !is_axis(*d));
            let part = if y <= BASE_ROWS {
                b(STONE_BRICKS)
            } else if floors.contains(&y) || corner {
                b(CALCITE)
            } else if y < floor_y(1) {
                b(QUARTZ_BRICKS)
            } else {
                b(SMOOTH_QUARTZ)
            };
            g.set(x, y, z, part);
        } else if floors.contains(&y) {
            g.set(x, y, z, b(SMOOTH_STONE));
        }
    }
    let edge = if s.hall(i) {
        s.open_dirs(x, z, hw)
    } else {
        s.open_dirs(x, z, hw + 1)
    };
    if s.roof(i) == Roof::Flat && s.wall_at(x, z) == hw && !edge.is_empty() {
        let rail = if s.hall(i) {
            Part::Joined(DIORITE_WALL)
        } else {
            Part::Slab(STONE_BRICK_SLAB, false)
        };
        g.set(x, hw + 1, z, rail);
    }
}

/// Brick roof: a two-block shell, stairs on the slope, blocks on the plateau.
fn roof(g: &mut Grid, s: &Site, x: i32, z: i32, i: usize) {
    if s.top[i] <= s.wall[i] {
        return;
    }
    let t = s.top[i];
    let mut low: Option<(i32, Dir)> = None;
    for d in Dir::ALL {
        let (dx, dz) = d.step();
        let nt = s.top_at(x + dx, z + dz);
        if nt < t && low.is_none_or(|(lt, _)| nt < lt) {
            low = Some((nt, d));
        }
    }
    // Down to the lowest neighbour's top course (at least one cell), so a steep roof ring meets the ring below.
    let from = low.map_or(t - 1, |(nt, _)| nt.min(t - 1));
    for y in from.max(s.wall[i] + 1)..t {
        g.set(x, y, z, b(BRICK));
    }
    g.set(
        x,
        t,
        z,
        low.map_or(b(BRICK), |(_, d)| stair(BRICK_STAIRS, d.back())),
    );
}

/// One cell of the hemicycle: stylobate, recessed wall with windows, entablature (the columns come later).
fn portico_cell(g: &mut Grid, x: i32, z: i32) {
    let (pc, pz, _) = PORTICO;
    let (dx, dz) = (x as f32 + 0.5 - pc, pz - (z as f32 + 0.5));
    let r = dx.hypot(dz);
    let top = floor_y(2);
    g.set(x, 0, z, b(STONE_BRICKS));
    g.set(x, 1, z, b(SMOOTH_STONE));
    if r <= 4.6 {
        let sector = (dz.atan2(dx) / (std::f32::consts::PI / 8.0)).floor() as i32;
        let win = sector.rem_euclid(2) == 0 && r > 3.6;
        for y in 2..=top {
            let glass = win && ((4..=6).contains(&y) || (8..=9).contains(&y));
            g.set(
                x,
                y,
                z,
                if glass {
                    b(LIGHT_GRAY_STAINED_GLASS)
                } else if y == 2 {
                    b(STONE_BRICKS)
                } else {
                    b(SMOOTH_QUARTZ)
                },
            );
        }
    }
    g.set(x, top + 1, z, b(CALCITE));
}

/// Quartz columns on the arc in front of the hemicycle wall.
fn portico_columns(g: &mut Grid, s: &Site) {
    let (pc, pz, _) = PORTICO;
    let top = floor_y(2);
    for k in 0..=8 {
        let th = k as f32 * std::f32::consts::PI / 8.0;
        let (x, z) = (
            (pc + 5.7 * th.cos()).floor() as i32,
            (pz - 5.7 * th.sin()).floor() as i32,
        );
        if s.at(x, z).is_none_or(|i| !s.portico[i]) {
            continue;
        }
        g.set(x, 2, z, b(STONE_BRICKS));
        for y in 3..top {
            g.set(x, y, z, b(QUARTZ_PILLAR));
        }
        g.set(x, top, z, b(CHISELED_QUARTZ_BLOCK));
    }
}

/// Triangular pediment over the main courtyard front, standing on the eaves behind the colonnade.
fn pediment(g: &mut Grid, s: &Site) {
    let (pc, pz, _) = PORTICO;
    let z0 = pz.floor() as i32;
    let half = 7.4_f32;
    let rise = 4.0_f32;
    for x in (pc - half).ceil() as i32..=(pc + half).floor() as i32 {
        let hgt = (rise * (1.0 - (x as f32 + 0.5 - pc).abs() / half)).round() as i32;
        let Some(i) = s.at(x, z0) else { continue };
        let base = s.wall[i] + 1;
        for y in base..=base + hgt {
            let top_row = y == base + hgt;
            g.set(
                x,
                y,
                z0,
                if top_row {
                    Part::Slab(SMOOTH_QUARTZ_SLAB, false)
                } else {
                    b(CALCITE)
                },
            );
            g.set(x, y, z0 + 1, b(SMOOTH_QUARTZ));
        }
    }
}

/// Recessed windows in the skin: the face cell is removed and a dark pane sits behind it.
fn windows(g: &mut Grid, s: &Site) {
    for z in 0..D as i32 {
        for x in 0..W as i32 {
            let Some(i) = s.at(x, z) else { continue };
            if !s.fp[i] || s.portico[i] || s.pavilion(i) {
                continue;
            }
            let levels = s.levels(i);
            for k in 0..levels {
                for y in floor_y(k) + 2..floor_y(k + 1) {
                    let open = s.open_dirs(x, z, y);
                    let [d] = open[..] else { continue };
                    let along = if is_axis(d) { x } else { z };
                    if along.rem_euclid(3) != 0 || y > s.wall[i] - 1 {
                        continue;
                    }
                    let (dx, dz) = d.step();
                    let behind = (x - dx, z - dz);
                    if g.get(x, y, z).is_none() || s.wall_at(behind.0, behind.1) < y {
                        continue;
                    }
                    if g.get(behind.0, y, behind.1).is_some() {
                        g.clear(x, y, z);
                        g.set(behind.0, y, behind.1, b(LIGHT_GRAY_STAINED_GLASS));
                    } else {
                        g.set(x, y, z, b(LIGHT_GRAY_STAINED_GLASS));
                    }
                }
            }
        }
    }
}

/// Gilded finial on the tower.
fn spire(g: &mut Grid, s: &Site) {
    let Some(p) = PARTS.iter().position(|p| p.0 == TOWER_ID) else {
        return;
    };
    let (mut best, mut at) = (0, (0, 0));
    for z in 0..D as i32 {
        for x in 0..W as i32 {
            if s.at(x, z).is_some_and(|i| s.owner[i] == p) && s.top_at(x, z) > best {
                best = s.top_at(x, z);
                at = (x, z);
            }
        }
    }
    g.set(at.0, best + 1, at.1, b(GOLD_BLOCK));
    for y in best + 2..=best + 4 {
        g.set(at.0, y, at.1, b(LIGHTNING_ROD));
    }
}

/// Open loggia cell: podium, stone columns with a low balustrade between them, entablature; the hipped roof closes it.
fn pavilion_cell(g: &mut Grid, s: &Site, x: i32, z: i32, i: usize) {
    let hw = s.wall[i];
    g.set(x, 0, z, b(STONE_BRICKS));
    let ring = s.edge_dist(x, z, 2) == 1;
    g.set(x, 1, z, b(if ring { STONE_BRICKS } else { SMOOTH_STONE }));
    if !ring {
        return;
    }
    let open = s.open_dirs(x, z, 3);
    let corner = open.iter().any(|d| is_axis(*d)) && open.iter().any(|d| !is_axis(*d));
    let column = corner || (x + z).rem_euclid(3) == 0;
    g.set(x, 2, z, b(POLISHED_DIORITE));
    for y in 3..hw {
        if column {
            g.set(x, y, z, b(POLISHED_DIORITE));
        } else if y == 3 {
            g.set(x, y, z, Part::Joined(DIORITE_WALL));
        }
    }
    g.set(x, hw, z, b(CALCITE));
}
