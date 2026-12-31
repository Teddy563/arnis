//! Castel Sant'Angelo (Rome, Q486382) at one block per metre, x east, y up, z south.
//!
//! Hadrian's mausoleum (AD 139): a brick drum 64 m across and 21 m high on a square base, with the papal
//! apartments on top and the bronze Archangel Michael at the summit, 48 m above the ground
//! (en.wikipedia.org/wiki/Castel_Sant'Angelo; it.wikipedia.org/wiki/Castel_Sant'Angelo). The base is the
//! square curtain wall (the mapped wall ways span about 88 m) with a round bastion on each corner.
//! Around it stands the pentagon of Pope Pius IV (Bastioni di San Giovanni, San Marco, San Luca and
//! San Matteo, 16th c.), drawn along the mapped wall ways (inner wall way 128817395 with its bastion
//! hooks, retaining wall way 317486711), and the first stretch of the Passetto di Borgo (relation
//! 12043626) running west from the north-west bastion. The moat and the park are not modelled.
//!
//! Bearing: the three mapped curtain-wall ways (263043367, 263043370, 263043372) all run -2.85 degrees
//! (counter-clockwise) from the grid, the Ponte Sant'Angelo deck (relation/way 134399943, parapet ways
//! 128385156 and 1300714844) runs 2.88 degrees east of south, and the pentagon is symmetric about the
//! same axis (apex 13.8 m west of the line through the drum centre at 246 m): one bearing, -2.9.
//! The south gate sits on the bridge centre line (1 cell east of the drum axis).
//!
//! OSM (way 8035487, relation 2720817 and the part ways/relations around the drum): drum centre about
//! 4.7 m east / 1 m south of the site point, drum 66 m across with parapet, curtain walls 16 m with 18 m
//! merlons, the tower block 41-43 m, the north block 42 m, the south block 36-37 m. The walls run
//! about 3 degrees counter-clockwise of the grid (the north wall falls 2.4 m over 59 m); the model is
//! built square and turned by `kit::turn`, and the round parts (drum, bastions, angel) are drawn
//! straight into the world grid around the turned centre so they stay clean.
//!
//! Parts: curtain-wall square with merlons and a south gate ramp, four round bastions, the drum with
//! plinth, string course, cornice and slit windows, a crenellated parapet, the north wing and block,
//! the central tower with merlons, the south block with the Loggia of Julius II facing the Tiber
//! (south), terracotta roofs and the bronze angel on a travertine pedestal.

use super::kit::*;
use std::f64::consts::TAU;

/// Point on the ground the model anchor is pinned to (centre of the drum).
pub const LAT: f64 = 41.903037;
pub const LON: f64 = 12.466362;
/// OSM elements the model replaces besides those tagged `wikidata=Q486382`: every building and building:part of the
/// castle (the drum, apartments, bastions and merlon domes), the curtain-wall ways, and the pentagon wall ways.
pub const OSM_IDS: &[(&str, u64)] = &[
    ("relation", 3533071),
    ("relation", 3533072),
    ("relation", 3533073),
    ("relation", 3533074),
    ("relation", 3533076),
    ("relation", 3533077),
    ("relation", 3533078),
    ("relation", 3533079),
    ("relation", 3533080),
    ("relation", 3533081),
    ("relation", 3533082),
    ("relation", 3533083),
    ("way", 128817393),
    ("way", 128817394),
    ("way", 128817395),
    ("way", 128817397),
    ("way", 128817400),
    ("way", 128817401),
    ("way", 128817408),
    ("way", 263043346),
    ("way", 263043347),
    ("way", 263043348),
    ("way", 263043349),
    ("way", 263043350),
    ("way", 263043351),
    ("way", 263043352),
    ("way", 263043354),
    ("way", 263043355),
    ("way", 263043359),
    ("way", 263043362),
    ("way", 263043365),
    ("way", 263043366),
    ("way", 263043367),
    ("way", 263043370),
    ("way", 263043371),
    ("way", 263043372),
    ("way", 263043374),
    ("way", 263043375),
    ("way", 263043376),
    ("way", 263043377),
    ("way", 263043378),
    ("way", 263043379),
    ("way", 263043380),
    ("way", 263043381),
    ("way", 263043382),
    ("way", 263043383),
    ("way", 263043384),
    ("way", 263043385),
    ("way", 263043386),
    ("way", 263043387),
    ("way", 263043388),
    ("way", 263043389),
    ("way", 263043390),
    ("way", 263043391),
    ("way", 263043393),
    ("way", 263043394),
    ("way", 263043395),
    ("way", 263043396),
    ("way", 263043397),
    ("way", 263043398),
    ("way", 263043399),
    ("way", 263043400),
    ("way", 263043401),
    ("way", 263043402),
    ("way", 263043403),
    ("way", 263043404),
    ("way", 263043405),
    ("way", 263043406),
    ("way", 263043407),
    ("way", 263043408),
    ("way", 263043409),
    ("way", 263043410),
    ("way", 263043411),
    ("way", 263043412),
    ("way", 263043413),
    ("way", 263043415),
    ("way", 263043416),
    ("way", 263043417),
    ("way", 263043418),
    ("way", 263043419),
    ("way", 263043420),
    ("way", 263043421),
    ("way", 263043422),
    ("way", 263043423),
    ("way", 263043425),
    ("way", 263043426),
    ("way", 263043427),
    ("way", 263043428),
    ("way", 263043429),
    ("way", 263043430),
    ("way", 263043431),
    ("way", 263043432),
    ("way", 263043433),
    ("way", 263043434),
    ("way", 263043435),
    ("way", 263043436),
    ("way", 263043437),
    ("way", 263043439),
    ("way", 263043440),
    ("way", 263043441),
    ("way", 263043442),
    ("way", 263043443),
    ("way", 263043444),
    ("way", 263043445),
    ("way", 263043446),
    ("way", 263043447),
    ("way", 263043448),
    ("way", 263043449),
    ("way", 263043450),
    ("way", 263043451),
    ("way", 263043452),
    ("way", 263043453),
    ("way", 263043454),
    ("way", 263043455),
    ("way", 263043456),
    ("way", 263043457),
    ("way", 263043458),
    ("way", 263043459),
    ("way", 263043460),
    ("way", 263043461),
    ("way", 263043462),
    ("way", 263043463),
    ("way", 263043464),
    ("way", 263043466),
    ("way", 263043468),
    ("way", 263043470),
    ("way", 263043472),
    ("way", 263043473),
    ("way", 263043474),
    ("way", 263043475),
    ("way", 263043476),
    ("way", 263043477),
    ("way", 263043478),
    ("way", 263043479),
    ("way", 263043480),
    ("way", 263043481),
    ("way", 263043482),
    ("way", 263043483),
    ("way", 263043484),
    ("way", 263043485),
    ("way", 263043486),
    ("way", 263043487),
    ("way", 263043488),
    ("way", 263043489),
    ("way", 263043490),
    ("way", 263043491),
    ("way", 263043492),
    ("way", 263043493),
    ("way", 263043494),
    ("way", 263043495),
    ("way", 263043496),
    ("way", 263043497),
    ("way", 263043498),
    ("way", 263043500),
    ("way", 263043503),
    ("way", 263043505),
    ("way", 263043506),
    ("way", 263043507),
    ("way", 263043508),
    ("way", 263043509),
    ("way", 263043510),
    ("way", 263043511),
    ("way", 263043512),
    ("way", 263043513),
    ("way", 263043514),
    ("way", 263043515),
    ("way", 263043516),
    ("way", 263043517),
    ("way", 263043518),
    ("way", 263043519),
    ("way", 263043520),
    ("way", 263043521),
    ("way", 263043522),
    ("way", 263043523),
    ("way", 263043524),
    ("way", 263043525),
    ("way", 263043526),
    ("way", 263043527),
    ("way", 263043528),
    ("way", 263043529),
    ("way", 263043530),
    ("way", 263043531),
    ("way", 263043532),
    ("way", 263043533),
    ("way", 263043534),
    ("way", 263043535),
    ("way", 263043536),
    ("way", 263043537),
    ("way", 263043538),
    ("way", 263043539),
    ("way", 263043540),
    ("way", 263043541),
    ("way", 263043542),
    ("way", 263043543),
    ("way", 263043544),
    ("way", 263043545),
    ("way", 263043546),
    ("way", 263043547),
    ("way", 263043548),
    ("way", 263043551),
    ("way", 263043552),
    ("way", 263043553),
    ("way", 263043558),
    ("way", 263043561),
    ("way", 263043562),
    ("way", 263043564),
    ("way", 263043566),
    ("way", 263043567),
    ("way", 263043569),
    ("way", 263043573),
    ("way", 263043576),
    ("way", 263043577),
    ("way", 263043578),
    ("way", 263043579),
    ("way", 263043580),
    ("way", 263043581),
    ("way", 263043582),
    ("way", 263043583),
    ("way", 263043584),
    ("way", 263043585),
    ("way", 263043586),
    ("way", 263043587),
    ("way", 263043588),
    ("way", 263043589),
    ("way", 263043590),
    ("way", 263043591),
    ("way", 263043592),
    ("way", 263043593),
    ("way", 263043594),
    ("way", 263043595),
    ("way", 263043596),
    ("way", 263043597),
    ("way", 263043598),
    ("way", 263043599),
    ("way", 263043600),
    ("way", 263043601),
    ("way", 263043602),
    ("way", 263043603),
    ("way", 263043605),
    ("way", 263043606),
    ("way", 263043607),
    ("way", 263043608),
    ("way", 263043609),
    ("way", 263043610),
    ("way", 263043611),
    ("way", 317486711),
    ("way", 317486712),
    ("way", 629813896),
    ("way", 629813934),
    ("way", 629814073),
    ("way", 881608011),
    ("way", 1547803491),
    ("way", 1547803496),
    ("way", 1547803501),
];
/// Model XZ (cell of the drum centre) that lands on (`LAT`, `LON`); `build` checks it.
pub const ANCHOR_X: f64 = ANCH_X as f64;
pub const ANCHOR_Z: f64 = ANCH_Z as f64;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 60.0;
pub const SUPPRESS_HALF_Z: f64 = 60.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 270;
pub const HEIGHT: i32 = 48;

/// World cell of the drum centre after the turn (checked in `build`).
const ANCH_X: i32 = 200;
const ANCH_Z: i32 = 275;
/// Clockwise turn (degrees, east toward south) of the square model onto the real bearing.
const TURN_DEG: f64 = -2.9;
/// Gate offset (cells, east in the square frame) so the portal sits on the bridge centre line.
const GATE_U: i32 = 1;
/// Drum centre cell in the square frame.
const CX: i32 = 66;
const CZ: i32 = 66;

/// Curtain-wall half size (cells from the centre cell to the outer wall row) and wall thickness.
const WALL_HALF: i32 = 42;
const WALL_T: i32 = 3;
/// Heights above ground (layer 0 is the ground surface): curtain wall walkway, courtyard floor.
const WALL_TOP: i32 = 18;
const COURT: i32 = 7;
/// Corner bastions (OSM tower polygons 629813934, 629814073, 629813896 and the south-east cluster): centre east
/// and south of the drum centre and radius (m); walkway layer.
const BASTIONS: [(f64, f64, f64); 4] = [
    (-49.3, -43.9, 15.0),
    (43.4, -49.4, 16.0),
    (-43.1, 45.6, 12.0),
    (45.5, 42.1, 10.0),
];
const BAST_TOP: i32 = 18;
/// Pentagon inner wall top and the Passetto top (layers above ground).
const PENT_TOP: i32 = 13;
const PASSETTO_TOP: i32 = 14;
/// Drum: outer radius (m) and top deck layer; the apartments stand on the deck.
const DRUM_R: f64 = 32.4;
const DECK: i32 = 29;
/// Inner edge of the drum parapet; apartments stay inside it.
const PARAPET_IN: f64 = 30.8;

const BRICK_WALL: Block = MUD_BRICKS;
const TRAVERTINE: Block = CUT_SANDSTONE;
const PLASTER: Block = WHITE_TERRACOTTA;
const ROOF: Block = BRICK;
const FLOOR: Block = COBBLESTONE;
const GLASSY: Block = TINTED_GLASS;
const BRONZE: Block = POLISHED_BLACKSTONE;

/// Model layer of a height above ground.
fn y(h: i32) -> i32 {
    h + GROUND_Y
}

/// The drum centre on the world grid (cell), cell-centred distances from it.
#[derive(Clone, Copy)]
struct Hall {
    x: i32,
    z: i32,
}

impl Hall {
    fn dist(self, x: i32, z: i32) -> f64 {
        f64::hypot(f64::from(x - self.x), f64::from(z - self.z))
    }

    /// Angular sector of a cell out of `n`.
    fn sector(self, x: i32, z: i32, n: i32) -> i32 {
        let a = f64::atan2(f64::from(z - self.z), f64::from(x - self.x)).rem_euclid(TAU);
        (a / TAU * f64::from(n)) as i32
    }

    /// Whether a cell lies on one of `n` evenly spaced radial lines (about one cell wide).
    fn on_ray(self, x: i32, z: i32, n: i32) -> bool {
        let d = self.dist(x, z);
        let a = f64::atan2(f64::from(z - self.z), f64::from(x - self.x)).rem_euclid(TAU);
        let step = TAU / f64::from(n);
        let off = (a % step).min(step - a % step);
        d * off.sin() < 0.6
    }
}

/// Fills a rectangle (inclusive u, v offsets from the centre cell) over layers `h.0..=h.1` in the square frame.
fn fill(g: &mut Grid, u: (i32, i32), v: (i32, i32), h: (i32, i32), p: Part) {
    g.fill(
        (CX + u.0, CX + u.1),
        (y(h.0), y(h.1)),
        (CZ + v.0, CZ + v.1),
        p,
    );
}

/// A box with walls `t` thick and an open interior over layers `h.0..=h.1`.
fn shell(g: &mut Grid, u: (i32, i32), v: (i32, i32), h: (i32, i32), t: i32, wall: Block) {
    fill(g, u, v, h, b(wall));
    for hh in h.0..=h.1 {
        for x in u.0 + t..=u.1 - t {
            for z in v.0 + t..=v.1 - t {
                g.clear(CX + x, y(hh), CZ + z);
            }
        }
    }
}

/// Dark window bays (`wide` cells wide, repeated every `period`) on the outer faces of a shell, away
/// from the corners; `skip` lists faces (N, S, E, W) that stay plain.
fn windows(
    g: &mut Grid,
    u: (i32, i32),
    v: (i32, i32),
    h: (i32, i32),
    period: i32,
    wide: i32,
    skip: &str,
) {
    let faces = [
        ('N', true, v.0),
        ('S', true, v.1),
        ('W', false, u.0),
        ('E', false, u.1),
    ];
    for (name, along_u, fixed) in faces {
        if skip.contains(name) {
            continue;
        }
        let (lo, hi) = if along_u { u } else { v };
        for c in lo + 2..=hi - 2 {
            if (c - lo).rem_euclid(period) >= wide {
                continue;
            }
            for hh in h.0..=h.1 {
                let (x, z) = if along_u { (c, fixed) } else { (fixed, c) };
                if g.get(CX + x, y(hh), CZ + z).is_some() {
                    g.set(CX + x, y(hh), CZ + z, b(GLASSY));
                }
            }
        }
    }
}

/// Gabled roof over a box, stair-free so it survives the turn: a half block of rise per cell across,
/// bottom slabs on the even steps and full blocks on the odd ones, solid below.
fn gable(g: &mut Grid, u: (i32, i32), v: (i32, i32), h0: i32, ridge_x: bool) {
    let (lo, hi) = if ridge_x { v } else { u };
    let n = hi - lo + 1;
    for i in 0..n {
        let d = i.min(n - 1 - i);
        let j = d / 2;
        let top = if d % 2 == 1 || d == (n - 1) / 2 {
            b(ROOF)
        } else {
            Part::Slab(BRICK_SLAB, false)
        };
        let (ur, vr) = if ridge_x {
            (u, (lo + i, lo + i))
        } else {
            ((lo + i, lo + i), v)
        };
        for hh in h0..h0 + j {
            fill(g, ur, vr, (hh, hh), b(BRICK_WALL));
        }
        fill(g, ur, vr, (h0 + j, h0 + j), top);
    }
}

/// Curtain-wall square: foundation, walls with a travertine string course and cornice, merlons, the
/// courtyard floor and the south gate with its ramp.
fn base(g: &mut Grid) {
    let wh = WALL_HALF;
    fill(g, (-wh, wh), (-wh, wh), (-1, -1), b(BRICK_WALL));
    for u in -wh..=wh {
        for v in -wh..=wh {
            let ring = u.abs().max(v.abs());
            if ring > wh - WALL_T {
                fill(g, (u, u), (v, v), (0, WALL_TOP), b(BRICK_WALL));
                if ring == wh {
                    fill(g, (u, u), (v, v), (11, 11), b(TRAVERTINE));
                    fill(
                        g,
                        (u, u),
                        (v, v),
                        (WALL_TOP + 1, WALL_TOP + 1),
                        b(TRAVERTINE),
                    );
                    let c = if u.abs() >= v.abs() { v } else { u };
                    if c.rem_euclid(4) < 2 {
                        fill(
                            g,
                            (u, u),
                            (v, v),
                            (WALL_TOP + 2, WALL_TOP + 3),
                            b(BRICK_WALL),
                        );
                    }
                }
            } else {
                fill(g, (u, u), (v, v), (0, COURT - 1), b(BRICK_WALL));
                fill(g, (u, u), (v, v), (COURT, COURT), b(FLOOR));
            }
        }
    }
    gate(g);
}

/// South gate: a five-wide passage through the wall and a stepped ramp up to the courtyard.
fn gate(g: &mut Grid) {
    let wh = WALL_HALF;
    for i in 1..=COURT {
        let v = wh + 1 - i;
        for u in GATE_U - 2..=GATE_U + 2 {
            // open the passage above the step (under the lintel at 8), then lay the step
            for hh in i + 1..=8 {
                g.clear(CX + u, y(hh), CZ + v);
            }
            for hh in 0..i {
                g.set(CX + u, y(hh), CZ + v, b(BRICK_WALL));
            }
            g.set(CX + u, y(i), CZ + v, stair(STONE_BRICK_STAIRS, Dir::N));
        }
    }
    // travertine jambs and a lintel course round the portal
    for v in wh - 2..=wh {
        for hh in 0..=8 {
            g.set(CX + GATE_U - 3, y(hh), CZ + v, b(TRAVERTINE));
            g.set(CX + GATE_U + 3, y(hh), CZ + v, b(TRAVERTINE));
        }
        for u in GATE_U - 3..=GATE_U + 3 {
            g.set(CX + u, y(9), CZ + v, b(TRAVERTINE));
        }
    }
}

/// The apartments on the drum top (in the square frame): north wing and block, tower, south block
/// and loggia.
fn apartments(g: &mut Grid) {
    let top = DECK + 1;
    // north wing (lower): walls 30..=35, gable ridge along x
    shell(g, (-8, 8), (-29, -21), (top, 35), 2, PLASTER);
    fill(g, (-8, 8), (-29, -21), (36, 36), b(BRICK_WALL));
    gable(g, (-8, 8), (-29, -21), 37, true);
    // north block: walls 30..=37, gable ridge along x up to 41
    shell(g, (-8, 8), (-20, -9), (top, 37), 2, PLASTER);
    fill(g, (-8, 8), (-20, -9), (38, 38), b(BRICK_WALL));
    gable(g, (-8, 8), (-20, -9), 39, true);
    // central tower: walls 30..=38, cornice at 39, terrace at 40 with merlons to 42
    shell(g, (-8, 8), (-8, 8), (top, 38), 2, PLASTER);
    for u in -8..=8i32 {
        for v in -8..=8i32 {
            if u.abs().max(v.abs()) == 8 {
                fill(g, (u, u), (v, v), (39, 40), b(TRAVERTINE));
                let c = if u.abs() >= v.abs() { v } else { u };
                if c.rem_euclid(4) < 2 {
                    fill(g, (u, u), (v, v), (41, 42), b(PLASTER));
                }
            } else {
                fill(g, (u, u), (v, v), (39, 39), b(BRICK_WALL));
                fill(g, (u, u), (v, v), (40, 40), b(FLOOR));
            }
        }
    }
    // south block: walls 30..=33, gable ridge along z; the Loggia of Julius II closes its south end
    shell(g, (-8, 8), (9, 26), (top, 33), 2, PLASTER);
    fill(g, (-8, 8), (9, 26), (34, 34), b(BRICK_WALL));
    gable(g, (-8, 8), (9, 26), 35, false);
    loggia(g);
    // low east and west wings beside the tower: walls 30..=32, flat tiled roof with a low rim
    for (u0, u1) in [(-22, -10), (10, 22)] {
        shell(g, (u0, u1), (-12, 12), (top, 32), 2, PLASTER);
        fill(g, (u0, u1), (-12, 12), (33, 33), b(ROOF));
        for u in u0..=u1 {
            for v in [-12, 12] {
                fill(g, (u, u), (v, v), (34, 34), b(TRAVERTINE));
            }
        }
        for v in -12..=12 {
            for u in [u0, u1] {
                fill(g, (u, u), (v, v), (34, 34), b(TRAVERTINE));
            }
        }
    }
    // dark windows
    windows(g, (-8, 8), (-8, 8), (33, 36), 4, 2, "NS");
    windows(g, (-8, 8), (-20, -9), (32, 35), 4, 2, "S");
    windows(g, (-8, 8), (-29, -21), (32, 34), 4, 2, "S");
    windows(g, (-8, 8), (9, 26), (31, 32), 4, 2, "N");
    windows(g, (-22, -10), (-12, 12), (31, 32), 4, 2, "E");
    windows(g, (10, 22), (-12, 12), (31, 32), 4, 2, "W");
}

/// Loggia of Julius II: an open arcade facing south, a flat roof over it.
fn loggia(g: &mut Grid) {
    let top = DECK + 1;
    // back wall: the plaster face of the south block's end, floor, front piers and lintel
    fill(g, (-8, 8), (27, 29), (top, top), b(TRAVERTINE));
    for u in -8..=8 {
        let pier = (u + 8) % 4 == 0;
        if pier {
            fill(g, (u, u), (29, 29), (top + 1, 34), b(TRAVERTINE));
        }
        fill(g, (u, u), (29, 29), (33, 34), b(TRAVERTINE));
        if !pier {
            // dark bay behind the arch
            fill(g, (u, u), (27, 27), (top + 1, 32), b(GLASSY));
        }
    }
    fill(g, (-8, 8), (27, 29), (35, 35), b(PLASTER));
    fill(
        g,
        (-8, 8),
        (27, 29),
        (36, 36),
        Part::Slab(MUD_BRICK_SLAB, false),
    );
}

/// Merlon sectors alternate around a ring.
fn merlon(h: Hall, x: i32, z: i32, n: i32) -> bool {
    h.sector(x, z, n) % 2 == 0
}

/// The bronze angel on its travertine pedestal on the tower terrace (deck at 40).
fn angel(world: &mut Grid, h: Hall) {
    let (cx, cz) = (h.x, h.z);
    for dx in -1..=1 {
        for dz in -1..=1 {
            world.set(cx + dx, y(41), cz + dz, b(TRAVERTINE));
            world.set(cx + dx, y(42), cz + dz, b(TRAVERTINE));
        }
    }
    // legs, torso, head
    for hh in 43..=47 {
        world.set(cx, y(hh), cz, b(BRONZE));
    }
    // wings spread along the east-west line behind the shoulders
    for s in [-1, 1] {
        world.set(cx + s, y(45), cz, b(BRONZE));
        world.set(cx + s, y(46), cz, b(BRONZE));
        world.set(cx + 2 * s, y(46), cz, b(BRONZE));
        world.set(cx + 2 * s, y(47), cz, b(BRONZE));
    }
    // sword sheathed, hanging beside the body
    world.set(cx, y(45), cz + 1, b(IRON_BARS));
    world.set(cx, y(44), cz + 1, b(IRON_BARS));
}

/// The round parts, drawn into the world grid: drum with its parapet, the four bastions and the angel.
fn rotunda(world: &mut Grid, h: Hall) {
    let reach = DRUM_R as i32 + 2;
    for x in h.x - reach..=h.x + reach {
        for z in h.z - reach..=h.z + reach {
            let d = h.dist(x, z);
            if d > DRUM_R + 1.0 {
                continue;
            }
            if d <= DRUM_R {
                let edge = d > DRUM_R - 1.2;
                for hh in -1..=DECK - 2 {
                    let course = edge && (hh == 8 || hh == 18);
                    world.set(x, y(hh), z, b(if course { TRAVERTINE } else { BRICK_WALL }));
                }
                // slit windows, one every 22.5 degrees, three tall
                if edge && h.on_ray(x, z, 16) {
                    for hh in 21..=23 {
                        world.set(x, y(hh), z, b(GLASSY));
                    }
                }
            }
            // cornice: travertine band that overhangs by one cell, then the terrace deck
            if d > DRUM_R - 1.5 {
                world.set(x, y(DECK - 1), z, b(TRAVERTINE));
                world.set(x, y(DECK), z, b(TRAVERTINE));
            } else {
                world.set(x, y(DECK - 1), z, b(BRICK_WALL));
                world.set(x, y(DECK), z, b(FLOOR));
            }
            if d <= DRUM_R && d > PARAPET_IN {
                world.set(x, y(DECK + 1), z, b(BRICK_WALL));
                if merlon(h, x, z, 72) {
                    world.set(x, y(DECK + 2), z, b(BRICK_WALL));
                    world.set(x, y(DECK + 3), z, b(BRICK_WALL));
                }
            }
        }
    }
    bastions(world, h);
    angel(world, h);
}

/// The four corner bastions, centred on the mapped tower polygons.
fn bastions(world: &mut Grid, h: Hall) {
    for (east, south, r) in BASTIONS {
        let bh = Hall {
            x: h.x + east.round() as i32,
            z: h.z + south.round() as i32,
        };
        let sectors = 2 * ((r * 1.4) as i32).max(8);
        let reach = r as i32 + 1;
        for x in bh.x - reach..=bh.x + reach {
            for z in bh.z - reach..=bh.z + reach {
                let d = bh.dist(x, z);
                if d > r {
                    continue;
                }
                let edge = d > r - 1.5;
                for hh in -1..=BAST_TOP {
                    let course = edge && (hh == 11 || hh == BAST_TOP);
                    world.set(x, y(hh), z, b(if course { TRAVERTINE } else { BRICK_WALL }));
                }
                if edge {
                    world.set(x, y(BAST_TOP + 1), z, b(TRAVERTINE));
                    if merlon(bh, x, z, sectors) {
                        world.set(x, y(BAST_TOP + 2), z, b(BRICK_WALL));
                        world.set(x, y(BAST_TOP + 3), z, b(BRICK_WALL));
                    }
                } else {
                    world.set(x, y(BAST_TOP), z, b(FLOOR));
                }
            }
        }
    }
}

/// Pentagon of Pius IV: inner wall (OSM way 128817395 and the arcs at the north apex), runs cut where roads cross.
const INNER: &[&[(f32, f32)]] = &[
    &[
        (129.5, 25.2),
        (131.7, 16.2),
        (131.3, 12.8),
        (130.2, 9.8),
        (127.9, 7.8),
        (123.9, 7.0),
        (119.8, 8.3),
        (117.1, 12.6),
        (114.5, 21.0),
        (107.4, 18.9),
        (130.1, -80.9),
        (136.3, -79.1),
        (135.4, -65.2),
        (137.6, -62.7),
        (141.1, -62.1),
    ],
    &[
        (174.8, -132.9),
        (111.1, -150.5),
        (107.5, -150.5),
        (104.8, -149.2),
        (104.0, -146.0),
        (105.0, -142.4),
        (111.8, -137.0),
        (107.2, -129.6),
        (13.6, -186.9),
        (18.2, -193.5),
        (28.6, -188.9),
        (31.0, -189.2),
        (33.1, -190.6),
        (34.5, -193.1),
        (34.4, -195.9),
        (-13.8, -245.5),
        (-52.4, -191.7),
        (-53.0, -189.2),
        (-52.4, -186.9),
        (-51.6, -185.5),
        (-48.8, -183.7),
        (-46.9, -183.6),
        (-36.6, -190.4),
        (-29.6, -183.6),
        (-121.8, -106.0),
        (-127.7, -112.0),
        (-117.6, -120.5),
        (-116.1, -123.2),
        (-116.5, -126.1),
        (-118.1, -128.0),
        (-120.7, -128.9),
        (-123.9, -128.3),
        (-182.3, -97.4),
        (-149.8, -41.2),
        (-147.6, -40.0),
        (-145.1, -40.1),
        (-142.7, -41.6),
        (-141.7, -45.5),
        (-144.0, -57.1),
        (-136.3, -59.4),
        (-101.6, 42.5),
        (-111.7, 45.6),
        (-116.3, 35.9),
        (-119.4, 34.3),
        (-123.1, 34.7),
        (-125.3, 36.4),
        (-126.1, 37.7),
        (-126.8, 40.2),
        (-126.3, 45.7),
        (-126.7, 49.3),
        (-128.8, 52.7),
    ],
    &[
        (-29.4, -187.4),
        (-23.9, -191.6),
        (-21.2, -192.9),
        (-14.3, -195.2),
        (-11.0, -195.6),
        (-4.3, -195.6),
        (-0.5, -194.8),
        (8.8, -190.7),
    ],
    &[
        (-26.5, -184.0),
        (-19.4, -188.7),
        (-13.4, -190.8),
        (-10.6, -191.1),
        (-4.8, -191.1),
        (-1.8, -190.5),
        (6.7, -186.7),
    ],
];
/// Pentagon outer retaining walls (ways 317486711, 317486712, 1547803491/496/501).
const OUTER: &[&[(f32, f32)]] = &[
    &[(-189.8, -100.9), (-107.6, -147.4)],
    &[(-64.9, -190.0), (-14.0, -262.1), (69.4, -175.8)],
    &[(74.3, -172.8), (75.8, -172.3)],
    &[(94.4, -166.6), (189.5, -137.2), (157.4, -61.0)],
    &[(142.7, -22.5), (143.8, 22.5)],
    &[(137.7, -23.4), (142.7, -22.5)],
    &[(143.5, -28.6), (138.9, -29.5)],
    &[(-101.6, 42.5), (-95.2, 54.8)],
];
/// Passetto di Borgo stub: centreline (east, south of the drum centre, m), then the arch spans over mapped paths.
const PASSETTO: &[(f32, f32)] = &[
    (-58.0, -41.5),
    (-62.0, -41.4),
    (-67.0, -41.4),
    (-72.0, -41.1),
    (-77.0, -40.9),
    (-82.0, -40.6),
    (-87.0, -40.3),
    (-92.0, -40.0),
    (-97.0, -39.7),
    (-102.0, -39.6),
    (-107.0, -39.5),
    (-112.0, -39.3),
    (-117.0, -39.2),
    (-122.0, -39.0),
    (-127.0, -38.8),
    (-132.0, -38.6),
    (-137.0, -38.5),
    (-142.0, -38.3),
    (-147.0, -38.1),
    (-152.0, -38.0),
];
const PASSETTO_ARCHES: &[(f32, f32)] = &[
    (-75.5, -80.0),
    (-88.0, -92.5),
    (-110.0, -120.0),
    (-149.5, -150.0),
];

/// Cells whose centres lie within `half` metres of the polyline (offsets from the drum centre cell), each once,
/// with the arc length at its nearest sample and the distance to that sample.
fn stroke(run: &[(f32, f32)], half: f64, mut cell: impl FnMut(i32, i32, f64, f64)) {
    let mut seen: std::collections::HashMap<(i32, i32), (f64, f64)> =
        std::collections::HashMap::new();
    let mut s0 = 0.0f64;
    for w in run.windows(2) {
        let (a, b) = (
            (f64::from(w[0].0), f64::from(w[0].1)),
            (f64::from(w[1].0), f64::from(w[1].1)),
        );
        let len = f64::hypot(b.0 - a.0, b.1 - a.1);
        let n = ((len * 2.0).ceil() as i32).max(1);
        for k in 0..=n {
            let f = f64::from(k) / f64::from(n);
            let (px, pz) = (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f);
            let r = half.ceil() as i32 + 1;
            for i in px.round() as i32 - r..=px.round() as i32 + r {
                for j in pz.round() as i32 - r..=pz.round() as i32 + r {
                    let d = f64::hypot(f64::from(i) - px, f64::from(j) - pz);
                    if d <= half {
                        let e = seen.entry((i, j)).or_insert((s0 + len * f, d));
                        if d < e.1 {
                            *e = (s0 + len * f, d);
                        }
                    }
                }
            }
        }
        s0 += len;
    }
    for ((i, j), (s, d)) in seen {
        cell(i, j, s, d);
    }
}

/// One column of a brick wall: courses from below ground to `top`, a travertine cordon and cap, and merlons.
fn wall_column(world: &mut Grid, x: i32, z: i32, top: i32, cordon: i32, merlons: bool) {
    for hh in -1..top {
        world.set(
            x,
            y(hh),
            z,
            b(if hh == cordon { TRAVERTINE } else { BRICK_WALL }),
        );
    }
    world.set(x, y(top), z, b(TRAVERTINE));
    if merlons {
        world.set(x, y(top + 1), z, b(BRICK_WALL));
        world.set(x, y(top + 2), z, b(BRICK_WALL));
    }
}

/// The pentagon of Pius IV along the mapped wall ways: a tall inner wall with a crenellated parapet and the
/// lower outer retaining wall; both stop where roads and paths cross.
fn pentagon(world: &mut Grid, h: Hall) {
    for run in INNER {
        stroke(run, 1.2, |i, j, s, _| {
            let m = (s as i32).rem_euclid(4) < 2;
            wall_column(world, h.x + i, h.z + j, PENT_TOP, 8, m);
        });
    }
    for run in OUTER {
        stroke(run, 1.0, |i, j, _, _| {
            wall_column(world, h.x + i, h.z + j, PENT_TOP - 3, 6, false)
        });
    }
}

/// The Passetto di Borgo: a three-wide brick corridor wall on the mapped line, merlons on both edges,
/// arched openings (4 high) over the paths it crosses.
fn passetto(world: &mut Grid, h: Hall) {
    stroke(PASSETTO, 1.5, |i, j, s, d| {
        let arch = PASSETTO_ARCHES
            .iter()
            .any(|&(a, b)| (i as f32) <= a && (i as f32) >= b);
        let (x, z) = (h.x + i, h.z + j);
        for hh in if arch { 4 } else { -1 }..PASSETTO_TOP {
            world.set(
                x,
                y(hh),
                z,
                b(if hh == 9 { TRAVERTINE } else { BRICK_WALL }),
            );
        }
        world.set(x, y(PASSETTO_TOP), z, b(TRAVERTINE));
        if d > 0.7 && (s as i32).rem_euclid(4) < 2 {
            world.set(x, y(PASSETTO_TOP + 1), z, b(BRICK_WALL));
            world.set(x, y(PASSETTO_TOP + 2), z, b(BRICK_WALL));
        }
    });
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    base(&mut g);
    apartments(&mut g);
    // rotating about the centre cell's centre lands that centre on a cell centre
    let (turned, anchor) = turn(&g, TURN_DEG, (f64::from(CX) + 0.5, f64::from(CZ) + 0.5));
    // the pentagon reaches far past the turned square: move everything so the drum centre lands on (ANCH_X, ANCH_Z)
    let (sx, sz) = (
        ANCH_X - anchor.0.floor() as i32,
        ANCH_Z - anchor.1.floor() as i32,
    );
    let mut world = Grid::default();
    for (&(x, yy, z), &p) in &turned.cells {
        world.set(x + sx, yy, z + sz, p);
    }
    let hall = Hall {
        x: ANCH_X,
        z: ANCH_Z,
    };
    pentagon(&mut world, hall);
    passetto(&mut world, hall);
    rotunda(&mut world, hall);
    finish(&world)
}
