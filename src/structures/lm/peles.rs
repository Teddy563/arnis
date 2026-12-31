//! Castelul Peles / Peles Castle (Sinaia, Q917702) at one block per metre, x east, y up, z south.
//!
//! Neo-Renaissance summer residence of King Carol I, built 1873-1914 (Wikipedia, Wikidata Q917702):
//! a stone ground floor, cream plastered walls, dark-oak half-timbered (Fachwerk) upper storeys under
//! steep slate roofs, an inner courtyard, many turrets and a 66 m main tower with four cross gables,
//! four corner turrets and a slender spire. A small round tower with a copper dome, a lantern and a
//! needle spire stands at the east end of the front.
//!
//! Plan and heights come from the OSM building parts (the two ways tagged Q917702 and the
//! `building:part` ways in `OSM_IDS`): the outline is about 112 m east-west and 74 m north-south, the
//! stone base 4 m, the plaster storey 8 m, the half-timbered wings 14-19 m, the central skylit hall
//! 19 m, the east tower 35 m; the 66 m main tower height is the published figure (OSM stops at 39).
//! The building lies 6 degrees east toward south off the grid, so the model is built square in its own
//! frame (u along the long axis, v toward the south front) and turned by `kit::turn`. Ground plan:
//! both OSM outline ways are embedded in the frame and every column is clipped to them.

use super::kit::*;

/// Outline centroid (OSM way 1454368027 and its south range 1454368026) the anchor is pinned to.
pub const LAT: f64 = 45.3600371;
pub const LON: f64 = 25.5427676;
/// OSM elements the model replaces besides those tagged `wikidata=Q917702` (the building:part ways).
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 394405788),
    ("way", 1453992523),
    ("way", 1453992527),
    ("way", 1453992529),
    ("way", 1454010037),
    ("way", 1454010039),
    ("way", 1454368028),
    ("way", 1454368029),
    ("way", 1454368030),
    ("way", 1454368033),
    ("way", 1454368734),
    ("way", 1454370548),
    ("way", 1454370549),
    ("way", 1454370550),
    ("way", 1454370551),
    ("way", 1454370552),
    ("way", 1454474412),
    ("way", 1454640501),
    ("way", 1454758778),
    ("way", 1454758779),
    ("way", 1454758780),
    ("way", 1454758781),
    ("way", 1454758782),
    ("way", 1454758783),
    ("way", 1454758784),
    ("way", 1454758785),
    ("way", 1454758786),
    ("way", 1454914093),
    ("way", 1454914094),
    ("way", 1454914095),
    ("way", 1454914096),
    ("way", 1454914097),
    ("way", 1454914098),
    ("way", 1454914099),
    ("way", 1454914100),
    ("way", 1454914101),
    ("way", 1454920724),
    ("way", 1454926049),
    ("way", 1454928760),
    ("way", 1454928761),
    ("way", 1454928762),
    ("way", 1454928763),
    ("way", 1454928764),
    ("way", 1454928765),
    ("way", 1454928766),
    ("way", 1454930361),
    ("way", 1454930362),
    ("way", 1455110961),
    ("way", 1455110962),
    ("way", 1455111265),
    ("way", 1455141244),
    ("way", 1455141245),
    ("way", 1455141246),
    ("way", 1455141247),
    ("way", 1455141248),
    ("way", 1455141249),
    ("way", 1455212601),
    ("way", 1455212602),
    ("way", 1456729720),
    ("way", 1456746985),
    ("way", 1456746986),
    ("way", 1457101914),
    ("way", 1457463023),
    ("way", 1457604874),
    ("way", 1458528214),
    ("way", 1488773729),
    ("way", 1488773730),
    ("way", 1488773731),
    ("way", 1488773732),
    ("way", 1488773733),
    ("way", 1488773734),
    ("way", 1488773735),
    ("way", 1488773736),
    ("way", 1488773737),
    ("way", 1488773738),
    ("way", 1488773739),
    ("way", 1488773740),
    ("way", 1488773741),
    ("way", 1488773743),
    ("way", 1488773744),
    ("way", 1488773745),
    ("way", 1488773746),
    ("way", 1488773747),
    ("way", 1488773748),
    ("way", 1518865542),
    ("way", 1518865543),
    ("way", 1518865544),
    ("way", 1518865545),
];
/// Model XZ that lands on (`LAT`, `LON`).
pub const ANCHOR_X: f64 = 51.0;
pub const ANCHOR_Z: f64 = 37.0;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 6;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 64.0;
pub const SUPPRESS_HALF_Z: f64 = 38.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 70;
pub const HEIGHT: i32 = 66;

/// Clockwise turn (degrees, east toward south) of the square model onto the real axis.
const TURN_DEG: f64 = 6.0;
/// Square frame: model x = u + OU, z = v + OV; u along the long axis (east), v toward the south front.
const OU: f64 = 53.0;
const OV: f64 = 73.0;
const XN: i32 = 114;
const ZN: i32 = 78;
/// Frame position of the outline centroid, the turn pivot.
const PIVOT: (f64, f64) = (-4.47 + OU, -34.83 + OV);

/// Stone base and plaster storey heights (m) of an ordinary wing.
const STONE_TO: i32 = 4;
const PLASTER_TO: i32 = 8;
/// Roof pitch of the wings in metres rise per metre run (about 56 degrees, as the real slate roofs).
const PITCH: f64 = 1.5;
/// Main tower: shaft to 20 m, timbered belfry to 25 m, gables to 39 m, spire tip at 66 m.
const TOWER_BELFRY: i32 = 20;
const TOWER_EAVE: i32 = 25;
const TOWER_GABLE: i32 = 39;
const TOWER_TOP: i32 = 66;
/// Main tower rectangle and the courtyard hole of the plan (frame metres u0, u1, v0, v1).
const TOWER: (f64, f64, f64, f64) = (-14.9, -3.8, -9.2, 1.6);
const COURT: (f64, f64, f64, f64) = (-34.6, -16.4, -28.1, -13.8);
/// East tower axis (frame metres).
const ETOWER: (f64, f64) = (24.35, -4.95);

const STONE_BASE: Block = DIORITE;
const PLASTER: Block = SMOOTH_SANDSTONE;
const INFILL: Block = SMOOTH_SANDSTONE;
const TIMBER: Block = DARK_OAK_PLANKS;
const GLAZING: Block = TINTED_GLASS;
const SLATE: Block = DEEPSLATE_TILES;
const SLATE_SLAB: Block = DEEPSLATE_TILE_SLAB;
const COPPER: Block = WAXED_OXIDIZED_COPPER;

type Rect = (f64, f64, f64, f64);

/// OSM outline of the north part (way 1454368027) in the frame, metres.
const OUTLINE_N: &[(f64, f64)] = &[
    (-46.1, -13.8),
    (-46.1, -23.5),
    (-48.1, -23.5),
    (-48.1, -28.0),
    (-46.1, -28.0),
    (-41.9, -28.0),
    (-42.1, -39.4),
    (-32.1, -39.5),
    (-22.2, -39.6),
    (-22.2, -44.3),
    (-15.4, -44.2),
    (-15.4, -47.9),
    (-3.7, -47.8),
    (-3.6, -50.9),
    (0.1, -50.9),
    (3.5, -50.7),
    (3.5, -54.8),
    (3.6, -71.1),
    (21.1, -71.0),
    (21.0, -62.8),
    (21.1, -57.9),
    (21.0, -54.6),
    (21.0, -52.3),
    (20.9, -50.5),
    (21.0, -49.8),
    (20.9, -44.9),
    (20.9, -43.9),
    (24.8, -43.9),
    (26.1, -44.0),
    (27.1, -43.0),
    (27.0, -33.3),
    (58.3, -33.2),
    (58.2, -29.5),
    (27.0, -29.6),
    (26.9, -13.8),
    (22.0, -13.8),
    (19.6, -13.7),
    (17.0, -13.7),
    (-15.0, -13.8),
    (-16.3, -13.8),
    (-17.3, -13.8),
    (-17.9, -13.8),
    (-18.0, -17.9),
    (-16.4, -17.9),
    (-16.5, -28.1),
    (-22.1, -28.1),
    (-34.6, -28.0),
    (-34.6, -23.5),
    (-37.1, -23.5),
    (-37.0, -13.8),
];
/// OSM outline of the south range (way 1454368026) in the frame, metres.
const OUTLINE_S: &[(f64, f64)] = &[
    (-49.9, -13.8),
    (-50.0, -10.9),
    (-50.0, -7.5),
    (-51.3, -7.5),
    (-51.3, -3.2),
    (-46.1, -3.2),
    (-39.5, -3.2),
    (-36.9, -3.2),
    (-36.9, -3.7),
    (-36.0, -4.3),
    (-36.1, -6.6),
    (-36.9, -7.0),
    (-37.0, -7.5),
    (-36.1, -7.5),
    (-34.6, -7.4),
    (-32.6, -7.4),
    (-23.5, -7.5),
    (-21.3, -7.4),
    (-19.8, -7.5),
    (-17.6, -7.5),
    (-17.6, -2.8),
    (-17.7, -2.3),
    (-17.7, -1.7),
    (-17.4, -1.1),
    (-17.0, -0.7),
    (-16.5, -0.4),
    (-16.0, -0.2),
    (-15.4, -0.2),
    (-14.9, -0.2),
    (-14.9, 1.1),
    (-14.9, 1.7),
    (-14.4, 1.7),
    (-13.3, 1.7),
    (-13.1, 1.7),
    (-13.1, 2.9),
    (-11.5, 2.8),
    (-9.9, 2.8),
    (-8.2, 2.8),
    (-6.4, 2.8),
    (-6.5, 1.6),
    (-6.3, 1.6),
    (-3.9, 1.5),
    (-3.7, 1.6),
    (-3.7, -0.3),
    (-2.8, -0.3),
    (-2.5, -0.4),
    (-2.3, -0.5),
    (-1.8, -0.8),
    (-1.3, -1.3),
    (-1.1, -1.8),
    (-1.1, -2.5),
    (-1.1, -2.8),
    (6.9, -2.8),
    (8.0, -2.9),
    (9.1, -2.9),
    (17.2, -2.8),
    (22.2, -2.8),
    (22.9, -2.8),
    (22.9, -3.1),
    (23.2, -2.7),
    (24.0, -2.5),
    (24.7, -2.5),
    (25.3, -2.8),
    (26.0, -3.1),
    (26.5, -3.7),
    (26.7, -4.3),
    (26.8, -5.0),
    (26.6, -5.7),
    (26.4, -6.4),
    (26.9, -6.3),
    (28.0, -6.4),
    (29.4, -6.4),
    (32.3, -6.4),
    (32.3, -10.9),
    (32.3, -11.3),
    (26.9, -11.4),
    (26.9, -13.8),
    (22.0, -13.8),
    (19.6, -13.7),
    (17.0, -13.7),
    (-15.0, -13.8),
    (-16.3, -13.8),
    (-17.3, -13.8),
    (-17.9, -13.8),
    (-18.6, -13.8),
    (-19.9, -13.8),
    (-21.4, -13.8),
    (-23.6, -13.8),
    (-32.5, -13.8),
    (-34.4, -13.8),
    (-35.9, -13.8),
    (-37.0, -13.8),
    (-46.1, -13.8),
];

/// Roof surface of a wing.
#[derive(Clone, Copy, PartialEq)]
enum Roof {
    Slate,
    Terrace,
}

/// Roof profile of a wing; heights are metres above the ground floor.
#[derive(Clone, Copy)]
enum Shape {
    /// Flat terrace whose surface is `top` m up.
    Flat(i32),
    /// Gable rising `slope` m per m from the eaves, cut at `ridge`; the ridge runs along u when `along_u`.
    Gable {
        eave: i32,
        ridge: i32,
        slope: f64,
        along_u: bool,
    },
    /// Hip roof rising `slope` m per m from the eaves to a plateau at `top`.
    Hip { eave: i32, top: i32, slope: f64 },
}

/// One rectangular wing of the castle in frame metres (u0, u1, v0, v1).
#[derive(Clone, Copy)]
struct Wing {
    r: Rect,
    shape: Shape,
    stone: i32,
    plaster: i32,
    roof: Roof,
    sky: bool,
    tower: bool,
}

impl Wing {
    fn new(r: Rect, shape: Shape) -> Wing {
        Wing {
            r,
            shape,
            stone: STONE_TO,
            plaster: PLASTER_TO,
            roof: Roof::Slate,
            sky: false,
            tower: false,
        }
    }
    fn flat(r: Rect, top: i32) -> Wing {
        Wing {
            roof: Roof::Terrace,
            ..Wing::new(r, Shape::Flat(top))
        }
    }
    fn gable(r: Rect, eave: i32, ridge: i32, along_u: bool) -> Wing {
        Wing::new(
            r,
            Shape::Gable {
                eave,
                ridge,
                slope: PITCH,
                along_u,
            },
        )
    }
    fn hip(r: Rect, eave: i32, top: i32, slope: f64) -> Wing {
        Wing::new(r, Shape::Hip { eave, top, slope })
    }
    fn base(mut self, stone: i32, plaster: i32) -> Wing {
        self.stone = stone;
        self.plaster = plaster;
        self
    }
    fn sky(mut self) -> Wing {
        self.sky = true;
        self
    }

    /// Surface height in half metres and the first roof layer of the column at frame point (u, v), if covered.
    fn column(&self, u: f64, v: f64) -> Option<(i32, i32)> {
        let (u0, u1, v0, v1) = self.r;
        if !in_rect(self.r, u, v) {
            return None;
        }
        // every pitch plane: a block at the eave, then `slope` m per m from the edge, in half metres
        let plane = |eave: i32, cap: i32, slope: f64, d: f64| {
            let rise = ((2.0 * slope * d).round() as i32).max(2);
            (2 * eave + rise).min(2 * cap)
        };
        Some(match self.shape {
            Shape::Flat(top) => (2 * top, top - 1),
            Shape::Gable {
                eave,
                ridge,
                slope,
                along_u,
            } => {
                let (c, c0, c1) = if along_u { (v, v0, v1) } else { (u, u0, u1) };
                (plane(eave, ridge, slope, (c - c0).min(c1 - c)), eave)
            }
            Shape::Hip { eave, top, slope } => {
                let d = (u - u0).min(u1 - u).min(v - v0).min(v1 - v);
                (plane(eave, top, slope, d), eave)
            }
        })
    }
}

/// All wings; later entries win ties. Plan and heights follow the OSM parts (see module doc); the
/// roofs are the real steep pitch, with cross gables where the real wings have them.
fn wings() -> Vec<Wing> {
    let mut w = vec![
        // south terrace in front of the great hall and the loggia before it
        Wing::flat((-17.6, 32.3, -9.0, -3.3), 8),
        Wing::flat((-3.7, 17.2, -3.3, -0.3), 5),
        // front hall block behind the terrace, gabled along the front, with cross gables to the terrace
        Wing::gable((-18.6, 26.9, -13.8, -9.0), 15, 22, true),
        Wing::gable((-1.0, 5.0, -13.8, -9.0), 15, 22, false),
        Wing::gable((8.0, 14.0, -13.8, -9.0), 15, 22, false),
        // central hall block with the glazed skylight, and the pyramid-roofed block west of it
        Wing::hip((11.4, 27.0, -41.7, -13.8), 16, 26, PITCH).sky(),
        Wing::hip((-0.4, 11.4, -24.7, -13.8), 17, 25, PITCH),
        Wing::gable((-16.4, -0.4, -28.1, -13.8), 12, 22, false),
        // north-west wings around the courtyard
        Wing::gable((-22.2, 3.5, -44.3, -28.1), 14, 24, true),
        Wing::gable((-42.1, -16.2, -39.6, -28.0), 15, 24, true),
        Wing::gable((-30.0, -24.0, -39.6, -28.0), 16, 28, false),
        // north-east wing with cross gables
        Wing::gable((3.4, 21.1, -71.1, -34.3), 14, 24, false),
        Wing::gable((12.4, 21.1, -51.9, -44.9), 16, 26, true),
        Wing::gable((12.4, 21.1, -64.0, -57.0), 16, 26, true),
        Wing::gable((3.4, 12.4, -62.5, -56.0), 16, 26, true),
        Wing::gable((3.4, 12.4, -46.0, -39.5), 16, 26, true),
        // east end block with its steep gable, annexes
        Wing::gable((17.0, 22.2, -13.8, -2.8), 14, 22, false),
        Wing::flat((22.1, 26.9, -9.4, -5.8), 12),
        Wing::hip((25.9, 32.3, -11.4, -6.3), 8, 15, PITCH),
        // west wing, its cross wings, corner turret, front range and block
        Wing::gable((-46.1, -36.9, -28.0, -3.2), 13, 20, false),
        Wing::gable((-46.1, -36.9, -21.0, -15.0), 14, 22, true),
        Wing::gable((-48.1, -37.0, -28.0, -23.5), 15, 21, true),
        Wing::hip((-37.1, -34.6, -28.0, -23.5), 16, 24, 2.5),
        Wing::gable((-50.0, -15.0, -13.8, -7.5), 11, 18, true),
        Wing::gable((-27.0, -21.0, -13.8, -7.5), 12, 20, false),
        Wing::flat((-51.3, -35.9, -13.8, -3.2), 8),
        // north annex and the small north tower
        Wing::flat((-15.4, 0.1, -50.9, -44.1), 7),
        Wing::hip((0.0, 3.5, -50.9, -44.1), 15, 26, 3.0),
        // long low gallery running east: a terrace with an arcade
        Wing::flat((26.9, 58.3, -33.3, -29.5), 5),
    ];
    // main tower: stone to 3 m, plaster shaft to 20 m, timbered belfry, steep crossed gables
    for along_u in [true, false] {
        let shape = Shape::Gable {
            eave: TOWER_EAVE,
            ridge: TOWER_GABLE,
            slope: 2.6,
            along_u,
        };
        w.push(Wing {
            tower: true,
            ..Wing::new(TOWER, shape).base(3, TOWER_BELFRY)
        });
    }
    w
}

#[derive(Clone, Copy)]
struct Col {
    /// surface height in half metres
    h2: i32,
    eave: i32,
    wing: usize,
}

impl Col {
    /// Full blocks of the column.
    fn top(self) -> i32 {
        self.h2 / 2
    }
}

/// Point-in-polygon test (even-odd) in frame metres.
fn inside(poly: &[(f64, f64)], u: f64, v: f64) -> bool {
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

fn in_outline(u: f64, v: f64) -> bool {
    inside(OUTLINE_N, u, v) || inside(OUTLINE_S, u, v)
}

fn in_rect(r: Rect, u: f64, v: f64) -> bool {
    u >= r.0 && u < r.1 && v >= r.2 && v < r.3
}

/// Frame position of the centre of model cell (x, z).
fn uv(x: i32, z: i32) -> (f64, f64) {
    (f64::from(x) + 0.5 - OU, f64::from(z) + 0.5 - OV)
}

/// The column map: for every cell of the plan inside the OSM outline, its height and wing.
fn columns(wings: &[Wing]) -> Vec<Option<Col>> {
    let mut cols = vec![None; (XN * ZN) as usize];
    for x in 0..XN {
        for z in 0..ZN {
            let (u, v) = uv(x, z);
            if !in_outline(u, v) {
                continue;
            }
            let mut best: Option<Col> = None;
            for (i, w) in wings.iter().enumerate() {
                if let Some((h2, eave)) = w.column(u, v) {
                    if best.is_none_or(|c| h2 >= c.h2) {
                        best = Some(Col { h2, eave, wing: i });
                    }
                }
            }
            // ground left uncovered by a wing is a low stone terrace
            let c = best.unwrap_or(Col {
                h2: 2 * STONE_TO,
                eave: STONE_TO - 1,
                wing: usize::MAX,
            });
            cols[(x * ZN + z) as usize] = Some(c);
        }
    }
    cols
}

struct Plan {
    wings: Vec<Wing>,
    cols: Vec<Option<Col>>,
}

impl Plan {
    fn col(&self, x: i32, z: i32) -> Option<Col> {
        if x < 0 || z < 0 || x >= XN || z >= ZN {
            return None;
        }
        self.cols[(x * ZN + z) as usize]
    }
    fn top(&self, x: i32, z: i32) -> i32 {
        self.col(x, z).map_or(0, Col::top)
    }
    fn wing(&self, c: Col) -> Wing {
        self.wings
            .get(c.wing)
            .copied()
            .unwrap_or(Wing::flat((0.0, 0.0, 0.0, 0.0), STONE_TO))
    }
}

/// Half-timbered (Fachwerk) panel of the upper storeys at height `yy` above the storey floor, position `t`:
/// oak beams every 4 m, posts every 4 m, and per panel either a window or a St Andrew's cross on cream infill.
fn fachwerk(yy: i32, t: i32, court: bool) -> Part {
    let (a, bb) = (t.rem_euclid(4), yy.rem_euclid(4));
    if bb == 0 || (a == 0 && t.rem_euclid(8) == 0) {
        return b(TIMBER);
    }
    if t.div_euclid(4).rem_euclid(2) == 0 {
        if a <= 2 && bb <= 2 {
            return b(GLAZING);
        }
        return b(if court && bb == 3 {
            LIGHT_BLUE_TERRACOTTA
        } else {
            INFILL
        });
    }
    b(if a == bb || a + bb == 4 {
        TIMBER
    } else {
        INFILL
    })
}

/// Terrace wall of height `h`: stone plinth, pilasters every 6 m, arched window bays, cornice.
fn terrace_wall(h: i32, y: i32, t: i32) -> Part {
    let a = t.rem_euclid(6);
    if y == h - 2 {
        return b(POLISHED_ANDESITE);
    }
    if y < 2 {
        return b(STONE_BASE);
    }
    if a == 0 {
        return b(CHISELED_STONE_BRICKS);
    }
    if (2..=3).contains(&a) && y <= h - 3 {
        return b(GLAZING);
    }
    b(PLASTER)
}

/// Wall block of a facade at height `y` (m above ground) and position `t` along the wall.
fn wall(w: &Wing, y: i32, t: i32, court: bool) -> Part {
    if let Shape::Flat(top) = w.shape {
        return terrace_wall(top, y, t);
    }
    let a = t.rem_euclid(4);
    if y < w.stone {
        // light stone ground floor with slit windows and a string course
        if y == w.stone - 1 {
            return b(POLISHED_ANDESITE);
        }
        if (1..=2).contains(&y) && a == 2 {
            return b(GLAZING);
        }
        return b(STONE_BASE);
    }
    if y < w.plaster {
        // plaster storey with windows (tall stacked ones on the tower)
        let yy = y - w.stone;
        let glaze = if w.tower {
            yy % 6 >= 2 && yy % 6 <= 4 && (1..=2).contains(&a)
        } else {
            (yy % 5 == 1 || yy % 5 == 2) && (a == 1 || a == 2)
        };
        if glaze {
            return b(GLAZING);
        }
        if court && yy % 4 == 3 {
            return b(ORANGE_TERRACOTTA);
        }
        return b(PLASTER);
    }
    fachwerk(y - w.plaster, t, court)
}

fn roof_block(r: Roof) -> Block {
    match r {
        Roof::Slate => SLATE,
        Roof::Terrace => SMOOTH_STONE,
    }
}

/// Surface block of a roof column: slate, the skylight glass inside a plateau.
fn roof_top(plan: &Plan, x: i32, z: i32, c: Col, w: &Wing) -> Part {
    if w.sky {
        let flat = Dir::ALL.iter().all(|d| {
            let (dx, dz) = d.step();
            plan.col(x + dx, z + dz).is_some_and(|n| n.h2 >= c.h2)
        });
        if flat {
            return b(GLASS);
        }
    }
    b(roof_block(w.roof))
}

/// Material of one filled cell (x, y, z), y metres above the ground floor.
fn cell(plan: &Plan, x: i32, y: i32, z: i32, c: Col) -> Part {
    let w = plan.wing(c);
    if y == c.top() - 1 && y >= c.eave {
        return roof_top(plan, x, z, c, &w);
    }
    // directions in which this cell faces open air
    let open: Vec<Dir> = Dir::ALL
        .iter()
        .copied()
        .filter(|d| {
            let (dx, dz) = d.step();
            plan.top(x + dx, z + dz) <= y
        })
        .collect();
    if y >= c.eave {
        // inside the roof: gable ends show the timbered wall, slopes show the roof
        let end = match w.shape {
            Shape::Gable { along_u, .. } => open
                .iter()
                .find(|d| (**d == Dir::E || **d == Dir::W) == along_u)
                .copied(),
            _ => None,
        };
        return match end {
            Some(d) => wall(&w, y, if d == Dir::E || d == Dir::W { z } else { x }, false),
            None => b(roof_block(w.roof)),
        };
    }
    match open.first() {
        None => b(PLASTER),
        Some(&d) => {
            let t = if d == Dir::E || d == Dir::W { z } else { x };
            let (dx, dz) = d.step();
            let (u, v) = uv(x + dx, z + dz);
            wall(&w, y, t, in_rect(COURT, u, v))
        }
    }
}

/// Where a frame point lands in the turned model (the pivot lands on `anchor`), as cell-space coordinates.
struct Rot {
    anchor: (f64, f64),
}

impl Rot {
    /// Cell centre nearest to the turned point.
    fn at(&self, p: (f64, f64)) -> (f64, f64) {
        let (s, c) = TURN_DEG.to_radians().sin_cos();
        let (a, bq) = (p.0 - PIVOT.0, p.1 - PIVOT.1);
        let (x, z) = (
            self.anchor.0 + c * a - s * bq,
            self.anchor.1 + s * a + c * bq,
        );
        (x.floor() + 0.5, z.floor() + 0.5)
    }
    /// Turned position of a frame (u, v) in metres.
    fn uv(&self, u: f64, v: f64) -> (f64, f64) {
        self.at((u + OU, v + OV))
    }
}

/// Fills a horizontal disc of radius `r` around the cell-space point `c` on layer y; `f` gets the offset from the centre.
fn disc(g: &mut Grid, c: (f64, f64), r: f64, y: i32, f: &dyn Fn(f64, f64) -> Part) {
    for x in (c.0 - r).floor() as i32 - 1..=(c.0 + r).ceil() as i32 + 1 {
        for z in (c.1 - r).floor() as i32 - 1..=(c.1 + r).ceil() as i32 + 1 {
            let (dx, dz) = (f64::from(x) + 0.5 - c.0, f64::from(z) + 0.5 - c.1);
            if dx.hypot(dz) <= r {
                g.set(x, GROUND_Y + y, z, f(dx, dz));
            }
        }
    }
}

/// A solid of revolution: radius runs linearly from `r0` at layer `y0` to `r1` at `y1`.
fn lathe(
    g: &mut Grid,
    c: (f64, f64),
    y0: i32,
    y1: i32,
    r0: f64,
    r1: f64,
    part: &dyn Fn(i32, f64, f64) -> Part,
) {
    for y in y0..y1 {
        let t = f64::from(y - y0) / f64::from((y1 - y0).max(1));
        disc(g, c, r0 + (r1 - r0) * t, y, &|dx, dz| part(y, dx, dz));
    }
}

/// Drum wall of a round turret: stone foot, then cream plaster in 6 sectors with oak posts, beams every 4 m and windows.
fn drum(y: i32, dx: f64, dz: f64) -> Part {
    if y < STONE_TO {
        return b(STONE_BASE);
    }
    let sector = (dz.atan2(dx) / std::f64::consts::TAU * 12.0 + 12.0).rem_euclid(2.0);
    let post = sector < 0.45;
    match (y % 4, post) {
        (0, _) | (_, true) => b(TIMBER),
        (2, false) if sector > 1.0 && sector < 1.45 => b(GLAZING),
        _ => b(INFILL),
    }
}

/// A pointed dark slate cap, base radius `r0` at layer `y0`, `h` m tall, with a small gilt tip.
fn slate_cone(g: &mut Grid, c: (f64, f64), y0: i32, h: i32, r0: f64) {
    lathe(g, c, y0, y0 + h, r0, 0.2, &|_, _, _| b(SLATE));
    g.set(
        c.0.floor() as i32,
        GROUND_Y + y0 + h,
        c.1.floor() as i32,
        b(GOLD_BLOCK),
    );
}

/// A round corner turret from the ground: drum to `wall` m, then a slate cone `cone` m tall.
fn turret(g: &mut Grid, rot: &Rot, at: (f64, f64), r: f64, wall: i32, cone: i32) {
    let c = rot.uv(at.0, at.1);
    lathe(g, c, 0, wall, r, r, &drum);
    lathe(g, c, wall, wall + 1, r + 0.5, r + 0.5, &|_, _, _| b(SLATE));
    slate_cone(g, c, wall + 1, cone, r + 0.4);
}

/// Main tower, drawn on the turned grid: the four slender corner spires and the central spire.
fn tower_top(g: &mut Grid, rot: &Rot) {
    let c = rot.uv((TOWER.0 + TOWER.1) / 2.0, (TOWER.2 + TOWER.3) / 2.0);
    // central spire: broad slate base among the gables narrowing to a needle, gilt finial and rod
    lathe(
        g,
        c,
        TOWER_GABLE - 6,
        TOWER_TOP - 4,
        3.2,
        0.5,
        &|_, _, _| b(SLATE),
    );
    disc(g, c, 0.5, TOWER_TOP - 4, &|_, _| b(GOLD_BLOCK));
    disc(g, c, 0.5, TOWER_TOP - 3, &|_, _| b(GOLD_BLOCK));
    disc(g, c, 0.5, TOWER_TOP - 2, &|_, _| b(GOLD_BLOCK));
    disc(g, c, 0.5, TOWER_TOP - 1, &|_, _| b(LIGHTNING_ROD));
    // four slim corner spires: timbered drum from the belfry, tall slate needle
    for (u, v) in [
        (TOWER.0 + 1.0, TOWER.2 + 1.0),
        (TOWER.1 - 1.0, TOWER.2 + 1.0),
        (TOWER.0 + 1.0, TOWER.3 - 1.0),
        (TOWER.1 - 1.0, TOWER.3 - 1.0),
    ] {
        let t = rot.uv(u, v);
        lathe(
            g,
            t,
            TOWER_BELFRY - 1,
            TOWER_EAVE + 5,
            1.4,
            1.4,
            &|y, dx, dz| drum(y + 1, dx, dz),
        );
        slate_cone(g, t, TOWER_EAVE + 5, 14, 1.8);
    }
}

/// The round east tower, drawn on the turned grid: stone and timber drum, belfry, dome, lantern and needle; and the corner turrets.
fn east_tower(g: &mut Grid, rot: &Rot) {
    let c = rot.uv(ETOWER.0, ETOWER.1);
    lathe(g, c, 0, 17, 2.2, 2.2, &drum);
    lathe(g, c, 17, 20, 2.5, 2.5, &|y, _, _| {
        if y == 17 || y == 19 {
            b(TIMBER)
        } else {
            b(GLAZING)
        }
    });
    // copper dome 20 to 24 m, the one copper roof of the castle
    for y in 20..24 {
        let t = f64::from(y - 20) / 4.0 + 0.125;
        disc(g, c, 2.5 * (1.0 - t * t).sqrt().max(0.5), y, &|_, _| {
            b(COPPER)
        });
    }
    // lantern 24 to 28 m: four posts round a glazed core
    for y in 24..28 {
        for dx in -1..=1 {
            for dz in -1..=1 {
                let (x, z) = (c.0.floor() as i32 + dx, c.1.floor() as i32 + dz);
                g.set(
                    x,
                    GROUND_Y + y,
                    z,
                    b(if dx != 0 && dz != 0 { TIMBER } else { GLAZING }),
                );
            }
        }
    }
    lathe(g, c, 28, 35, 1.6, 0.3, &|_, _, _| b(SLATE));
    g.set(
        c.0.floor() as i32,
        GROUND_Y + 35,
        c.1.floor() as i32,
        b(GOLD_BLOCK),
    );
    // corner turrets of the wings: NW, the two ends of the north-east wing, NE hall, west block
    turret(g, rot, (-40.6, -37.9), 1.5, 15, 9);
    turret(g, rot, (5.1, -69.6), 1.5, 14, 9);
    turret(g, rot, (19.6, -69.6), 1.5, 14, 9);
    turret(g, rot, (25.5, -42.4), 1.6, 17, 10);
    turret(g, rot, (-49.8, -4.7), 1.5, 14, 9);
}

/// A stone plinth under the whole plan and a balustrade along the terrace edges.
fn finishing(g: &mut Grid, plan: &Plan) {
    for x in 0..XN {
        for z in 0..ZN {
            let Some(c) = plan.col(x, z) else { continue };
            let w = plan.wing(c);
            for y in 0..GROUND_Y {
                g.set(x, y, z, b(STONE_BASE));
            }
            if matches!(w.shape, Shape::Flat(_)) && w.roof == Roof::Terrace && c.top() > STONE_TO {
                let edge = Dir::ALL.iter().any(|d| {
                    let (dx, dz) = d.step();
                    plan.top(x + dx, z + dz) < c.top()
                });
                if edge {
                    g.set(x, GROUND_Y + c.top(), z, Part::Joined(STONE_BRICK_WALL));
                }
            }
        }
    }
}

/// Entrance portal in the south face of the loggia.
fn portal(g: &mut Grid, plan: &Plan) {
    let x = (6.0 + OU) as i32;
    // southernmost filled column at that x
    let Some(z) = (0..ZN).rev().find(|&z| plan.top(x, z) > 0) else {
        return;
    };
    for dx in -2_i32..=2 {
        for y in 0..4 {
            let door = dx.abs() <= 1 && y < 3;
            let p = if door {
                b(DARK_OAK_PLANKS)
            } else {
                b(POLISHED_ANDESITE)
            };
            if g.get(x + dx, GROUND_Y + y, z).is_some() {
                g.set(x + dx, GROUND_Y + y, z, p);
            }
        }
    }
}

/// Tower details on the frame grid (before the turn): the arched entrance and the clock on the south face.
fn tower_face(g: &mut Grid, plan: &Plan) {
    let cu = (TOWER.0 + TOWER.1) / 2.0 + OU;
    let x = cu.floor() as i32;
    let Some(z) = (0..ZN)
        .rev()
        .find(|&z| plan.top(x, z) > 0 && in_rect(TOWER, uv(x, z).0, uv(x, z).1))
    else {
        return;
    };
    // entrance: arch 3 m wide cut through the low stone stub in front of the tower, oak doors on the tower face
    let zs = (0..ZN).rev().find(|&zz| plan.top(x, zz) > 0).unwrap_or(z);
    for zz in z + 1..=zs {
        for dx in -1..=1 {
            for y in 0..4 {
                g.clear(x + dx, GROUND_Y + y, zz);
            }
        }
    }
    for dx in -1..=1 {
        for y in 0..3 {
            g.set(x + dx, GROUND_Y + y, z, b(TIMBER));
        }
        g.set(x + dx, GROUND_Y + 3, z, b(GLAZING));
    }
    for zz in z + 1..=zs {
        for y in 0..5 {
            for dx in [-2, 2] {
                if g.get(x + dx, GROUND_Y + y, zz).is_some() || y < 4 {
                    g.set(x + dx, GROUND_Y + y, zz, b(POLISHED_ANDESITE));
                }
            }
        }
        g.set(
            x - 1,
            GROUND_Y + 3,
            zz,
            Part::Slab(POLISHED_ANDESITE_SLAB, true),
        );
        g.set(
            x + 1,
            GROUND_Y + 3,
            zz,
            Part::Slab(POLISHED_ANDESITE_SLAB, true),
        );
        g.set(x, GROUND_Y + 3, zz, b(POLISHED_ANDESITE));
    }
    // clock in the timbered belfry: white face, gilt rim, black hands and hour marks
    let cy = TOWER_BELFRY + 2;
    for dx in -3_i32..=3 {
        for dy in -3_i32..=3 {
            let d = f64::from(dx).hypot(f64::from(dy));
            if d > 2.7 {
                continue;
            }
            let p = if d > 2.0 {
                GOLD_BLOCK
            } else if (dx == 0 && dy >= 0)
                || (dy == 0 && (0..=1).contains(&dx))
                || (dx == 0 && dy == 0)
            {
                BLACK_CONCRETE
            } else {
                WHITE_CONCRETE
            };
            g.set(x + dx, GROUND_Y + cy + dy, z, b(p));
        }
    }
}

pub fn build() -> PalettizedSchematic {
    let wings = wings();
    let cols = columns(&wings);
    let plan = Plan { wings, cols };
    let mut g = Grid::default();
    for x in 0..XN {
        for z in 0..ZN {
            let Some(c) = plan.col(x, z) else { continue };
            for y in 0..c.top() {
                g.set(x, GROUND_Y + y, z, cell(&plan, x, y, z, c));
            }
            // odd half metre: a slate slab on top of the last block
            if c.h2 % 2 == 1 {
                g.set(x, GROUND_Y + c.top(), z, Part::Slab(SLATE_SLAB, false));
            }
        }
    }
    finishing(&mut g, &plan);
    portal(&mut g, &plan);
    tower_face(&mut g, &plan);
    let (mut g, anchor) = turn(&g, TURN_DEG, PIVOT);
    // round parts are drawn straight on the turned grid so their curves stay clean
    let rot = Rot { anchor };
    tower_top(&mut g, &rot);
    east_tower(&mut g, &rot);
    finish(&g)
}
