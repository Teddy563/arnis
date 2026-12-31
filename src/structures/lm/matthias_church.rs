//! Mátyás-templom (Matthias Church, Budavári Nagyboldogasszony-templom, Q493133), Buda Castle Hill, at one block per metre,
//! x east, y up, z south.
//!
//! Real: Gothic three-aisle church (13th c., rebuilt by Frigyes Schulek 1874-96) of pale limestone. A steep nave roof of
//! glazed Zsolnay tiles in zigzag bands (orange, yellow, green, dark), transverse gables over the aisle bays, a polygonal
//! apse, the tall south-west Béla tower (80 m: square body, octagonal belfry with corner turrets, open Gothic stone spire)
//! and a shorter north-west tower with a pointed helm, a rose window and a pointed portal on the west front. Sources:
//! en/hu Wikipedia (Matthias Church: Béla tower 80 m, Zsolnay roof), Wikidata Q493133, OSM way 37135081 (outline 61 x 41 m,
//! axis 158.4 deg) and its building:part ways for the plan; roof/wall heights, the north tower helm and the chapels are
//! estimates ("est.", the OSM `height` tags are stale: nave 18-24 m, tower 60-77 m).
//!
//! Designed in the church's frame (u along the nave from the west front to the apse, v across it to the south, h up; origin
//! = outline centroid) and turned -21.6 degrees (the nave runs west-south-west to east-north-east) onto the real bearing.

use super::kit::*;

pub const LAT: f64 = 47.5020142;
pub const LON: f64 = 19.0342698;
/// The building:part ways of the church (no wikidata tag of their own).
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 1547492618),
    ("way", 1547492610),
    ("way", 1547492588),
    ("way", 1547492593),
    ("way", 1547492591),
    ("way", 1547492611),
    ("way", 1547492587),
    ("way", 1547492592),
    ("way", 1547492589),
    ("way", 1547492594),
    ("way", 1547492613),
    ("way", 1547492590),
    ("way", 1547492595),
    ("way", 1547492619),
    ("way", 1547492597),
    ("way", 1547492596),
    ("way", 1547492614),
    ("way", 1547492603),
    ("way", 1547492599),
    ("way", 1547492616),
    ("way", 1547492585),
    ("way", 1547492586),
    ("way", 1456696049),
    ("way", 1547492606),
    ("way", 1547492601),
    ("way", 1547492607),
    ("way", 1547492608),
    ("way", 1547492609),
    ("way", 1547492617),
    ("way", 1547492600),
    ("way", 1547492604),
    ("way", 1547492612),
    ("way", 1547492615),
    ("way", 1547492598),
    ("way", 1547492602),
    ("way", 1547492605),
];
pub const ANCHOR_X: f64 = 33.0;
pub const ANCHOR_Z: f64 = 29.0;
pub const GROUND_Y: i32 = 4;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
pub const SUPPRESS_HALF_X: f64 = 33.0;
pub const SUPPRESS_HALF_Z: f64 = 29.0;
pub const REACH_M: i32 = 48;
pub const HEIGHT: i32 = 80;

/// Turn of the nave axis from east toward south (the apse points east-north-east).
const TURN_DEG: f64 = -21.6;
/// Offsets that keep the design cells non-negative; layer GY is height 0 (four footing layers below).
const UO: i32 = 40;
const VO: i32 = 30;
const GY: i32 = 4;

/// Nave walls and ridge (est.): walls 21 m, ridge 32 m, 63 degree Zsolnay roof.
const NAVE_WALL: i32 = 21;
const AISLE_WALL: i32 = 11;
/// Béla tower: centre cell, body top, belfry top, spire tip (80 m with the finial).
const BELA_C: (i32, i32) = (-25, 11);
const BELA_BODY: i32 = 40;
const BELA_BELFRY: i32 = 56;
const BELA_TOP: i32 = 79;
/// North-west tower: centre cell, body top and helm tip (est.).
const NORTH_C: (i32, i32) = (-25, -7);
const NORTH_BODY: i32 = 26;
const NORTH_TIP: i32 = 41;

/// OSM outline of the church (way 37135081) in the church frame, metres (u east along the nave, v south).
const OUTLINE: [(f64, f64); 41] = [
    (-20.2, -13.7),
    (-20.2, -18.6),
    (-16.6, -18.6),
    (3.1, -18.5),
    (12.4, -18.5),
    (18.1, -18.5),
    (26.6, -18.6),
    (28.6, -17.0),
    (28.6, -14.1),
    (26.8, -12.4),
    (25.2, -12.4),
    (25.3, -4.3),
    (27.5, -3.9),
    (29.6, -2.5),
    (30.9, -0.4),
    (31.5, 2.0),
    (31.0, 4.4),
    (29.6, 6.5),
    (27.5, 7.9),
    (25.1, 8.4),
    (19.2, 8.5),
    (19.1, 14.7),
    (13.3, 14.6),
    (13.4, 15.6),
    (-13.2, 15.5),
    (-13.3, 21.0),
    (-13.3, 21.8),
    (-16.9, 21.7),
    (-20.4, 21.7),
    (-20.4, 15.5),
    (-22.6, 16.0),
    (-26.6, 16.0),
    (-29.5, 15.9),
    (-29.5, 13.2),
    (-29.4, 9.0),
    (-29.2, 2.5),
    (-29.2, -1.8),
    (-29.1, -12.0),
    (-24.2, -11.9),
    (-24.2, -13.5),
    (-23.1, -14.6),
];

/// Whether the cell (u, v) has its centre inside the mapped outline (a small margin for the wall edge).
fn inside(u: i32, v: i32) -> bool {
    let (x, y) = (f64::from(u) + 0.5, f64::from(v) + 0.5);
    let mut poly = OUTLINE.to_vec();
    poly.push((-21.2, -14.6));
    let mut c = false;
    for i in 0..poly.len() {
        let (a, bb) = (poly[i], poly[(i + 1) % poly.len()]);
        if (a.1 > y) != (bb.1 > y) && x < (bb.0 - a.0) * (y - a.1) / (bb.1 - a.1) + a.0 {
            c = !c;
        }
    }
    c
}

struct M {
    g: Grid,
}

impl M {
    fn put(&mut self, u: i32, h: i32, v: i32, p: Part) {
        self.g.set(u + UO, h + GY, v + VO, p);
    }
    fn clear(&mut self, u: i32, h: i32, v: i32) {
        self.g.clear(u + UO, h + GY, v + VO);
    }
}

/// Limestone of the walls: cream, with a plinth course and a white cornice course under the eaves.
fn wall(h: i32, top: i32) -> Part {
    b(if h < 2 {
        CUT_SANDSTONE
    } else if h == top - 1 {
        SMOOTH_QUARTZ
    } else {
        SMOOTH_SANDSTONE
    })
}

/// Zsolnay tile: zigzag bands of period 12 along the ridge, three layers per band (orange, yellow, green, dark).
fn tile(s: i32, h: i32) -> Block {
    let p = s.rem_euclid(12);
    let zig = p.min(12 - p) / 2;
    match ((h + zig) / 3).rem_euclid(6) {
        0 | 1 | 4 => ORANGE_CONCRETE,
        2 => YELLOW_CONCRETE,
        3 => GREEN_CONCRETE,
        _ => BLACK_CONCRETE,
    }
}

#[derive(Clone, Copy)]
enum Roof {
    /// Ridge along u (true) or v (false): rise `slope` per cell, `gable` stone cells at the two ends.
    Ridge {
        along_u: bool,
        slope: f64,
        gable: i32,
        lift: i32,
    },
    #[allow(dead_code)] // completes the roof kinds; matched where roofs are built
    Flat,
}

struct Bld {
    u: (i32, i32),
    v: (i32, i32),
    wall: i32,
    roof: Roof,
}

/// Top layer (exclusive) of the roof column of `b` at (u, v).
fn roof_top(bd: &Bld, u: i32, v: i32) -> i32 {
    match bd.roof {
        Roof::Flat => bd.wall,
        Roof::Ridge {
            along_u,
            slope,
            lift,
            ..
        } => {
            let (a0, a1, x) = if along_u {
                (bd.v.0, bd.v.1, v)
            } else {
                (bd.u.0, bd.u.1, u)
            };
            let half = f64::from(a1 - a0) / 2.0;
            let d = (f64::from(x) + 0.5 - (f64::from(a0) + half)).abs();
            bd.wall + lift + ((half - d).max(0.0) * slope).floor() as i32
        }
    }
}

/// A walled block with its roof; everything outside the outline is left out.
fn building(m: &mut M, bd: &Bld) {
    for u in bd.u.0..bd.u.1 {
        for v in bd.v.0..bd.v.1 {
            if !inside(u, v) {
                continue;
            }
            for h in 0..bd.wall {
                m.put(u, h, v, wall(h, bd.wall));
            }
            let top = roof_top(bd, u, v);
            let end = match bd.roof {
                Roof::Ridge {
                    along_u: true,
                    gable,
                    ..
                } => u < bd.u.0 + gable || u >= bd.u.1 - gable,
                Roof::Ridge {
                    along_u: false,
                    gable,
                    ..
                } => v < bd.v.0 + gable || v >= bd.v.1 - gable,
                Roof::Flat => true,
            };
            let s = if matches!(bd.roof, Roof::Ridge { along_u: true, .. }) {
                u
            } else {
                v
            };
            for h in bd.wall..top {
                let p = if end || h < top - 2 {
                    b(SMOOTH_SANDSTONE)
                } else {
                    b(tile(s, h))
                };
                m.put(u, h, v, p);
            }
            if matches!(bd.roof, Roof::Flat) {
                m.put(u, bd.wall, v, b(SMOOTH_QUARTZ));
            }
        }
    }
}

/// A pointed (lancet) window three cells wide, recessed one cell; `out` is the outward step of the wall face.
fn lancet(m: &mut M, u: i32, v: i32, out: (i32, i32), h0: i32, h1: i32) {
    let side = (out.1.abs(), out.0.abs());
    for k in -1..=1 {
        let (cu, cv) = (u + side.0 * k, v + side.1 * k);
        let top = if k == 0 { h1 } else { h1 - 2 };
        for h in h0..=top {
            m.clear(cu, h, cv);
            m.put(cu - out.0, h, cv - out.1, b(TINTED_GLASS));
        }
    }
    // Sill and a pale head over the opening.
    for k in -1..=1 {
        m.put(u + side.0 * k, h0 - 1, v + side.1 * k, b(SMOOTH_QUARTZ));
    }
    m.put(u, h1 + 1, v, b(SMOOTH_QUARTZ));
}

// ---- body of the church ----------------------------------------------------------------------------------------------

fn nave_and_aisles(m: &mut M) {
    // Nave and choir under one ridge from the west front to the apse (the apse cone follows).
    building(
        m,
        &Bld {
            u: (-29, 25),
            v: (-3, 8),
            wall: NAVE_WALL,
            roof: Roof::Ridge {
                along_u: true,
                slope: 2.0,
                gable: 2,
                lift: 0,
            },
        },
    );
    // Aisle bays with transverse gables (ridges along v).
    let cuts = [-20, -13, -6, 1, 8, 14];
    for w in cuts.windows(2) {
        for (v0, v1) in [(-11, -3), (8, 15)] {
            let bay = Bld {
                u: (w[0], w[1]),
                v: (v0, v1),
                wall: AISLE_WALL,
                roof: Roof::Ridge {
                    along_u: false,
                    slope: 1.5,
                    gable: 1,
                    lift: 1,
                },
            };
            building(m, &bay);
            let c = (w[0] + w[1]) / 2;
            let (fv, out) = if v0 < 0 {
                (v0, (0, -1))
            } else {
                (v1 - 1, (0, 1))
            };
            lancet(m, c, fv, out, 4, 9);
        }
    }
    // Apse: half cone about (25, 2.5).
    for u in 25..33 {
        for v in -5..10 {
            let (x, z) = (f64::from(u) + 0.5 - 25.0, f64::from(v) + 0.5 - 2.5);
            let r = x.hypot(z);
            if r > 6.2 || !inside(u, v) {
                continue;
            }
            for h in 0..NAVE_WALL {
                m.put(u, h, v, wall(h, NAVE_WALL));
            }
            let top = NAVE_WALL + 1 + ((6.2 - r) * 1.8).floor() as i32;
            for h in NAVE_WALL..top {
                let p = if h < top - 2 {
                    b(SMOOTH_SANDSTONE)
                } else {
                    b(tile(u + v, h))
                };
                m.put(u, h, v, p);
            }
        }
    }
    // Clerestory lancets on the nave walls over the aisle gables, and in the apse.
    for c in [-16, -9, -2, 5, 12, 18] {
        lancet(m, c, -3, (0, -1), 16, 20);
        lancet(m, c, 7, (0, 1), 16, 20);
    }
    for h in 8..=16 {
        m.clear(30, h, 2);
        m.put(29, h, 2, b(TINTED_GLASS));
    }
}

fn annexes(m: &mut M) {
    // North chapels and sacristies (10-16 m, est.), low roofs along u.
    let low = Roof::Ridge {
        along_u: true,
        slope: 1.0,
        gable: 1,
        lift: 1,
    };
    building(
        m,
        &Bld {
            u: (-20, 3),
            v: (-19, -11),
            wall: 8,
            roof: low,
        },
    );
    building(
        m,
        &Bld {
            u: (3, 12),
            v: (-19, -11),
            wall: 14,
            roof: Roof::Ridge {
                along_u: true,
                slope: 1.3,
                gable: 1,
                lift: 1,
            },
        },
    );
    building(
        m,
        &Bld {
            u: (12, 26),
            v: (-12, -4),
            wall: 9,
            roof: Roof::Ridge {
                along_u: false,
                slope: 0.7,
                gable: 1,
                lift: 1,
            },
        },
    );
    building(
        m,
        &Bld {
            u: (12, 29),
            v: (-19, -12),
            wall: 10,
            roof: low,
        },
    );
    // South: the Mary porch (gable to the south) and the chapel by the choir.
    building(
        m,
        &Bld {
            u: (-20, -13),
            v: (15, 22),
            wall: 10,
            roof: Roof::Ridge {
                along_u: false,
                slope: 1.6,
                gable: 1,
                lift: 1,
            },
        },
    );
    building(
        m,
        &Bld {
            u: (13, 19),
            v: (8, 15),
            wall: 10,
            roof: Roof::Ridge {
                along_u: false,
                slope: 1.3,
                gable: 1,
                lift: 1,
            },
        },
    );
    // Buttresses on the aisle walls, between the bays.
    for u in [-13, -6, 1, 8] {
        for v in [-12, 15] {
            if !inside(u, v) {
                continue;
            }
            for h in 0..10 {
                if v < 0 && !inside(u, v + 1) {
                    continue;
                }
                m.put(u, h, v, b(SMOOTH_SANDSTONE));
            }
            m.put(u, 10, v, b(CUT_SANDSTONE_SLAB));
        }
    }
}

// ---- west front -------------------------------------------------------------------------------------------------------

fn west_front(m: &mut M) {
    // Rose window: recessed glass in a quartz ring with eight spokes.
    let (vc, hc) = (2, 17);
    for dv in -4..=4_i32 {
        for dh in -4..=4_i32 {
            let r = f64::from(dv).hypot(f64::from(dh));
            if r > 3.7 {
                continue;
            }
            if r > 2.5 || dv == 0 || dh == 0 || dv.abs() == dh.abs() {
                m.put(-29, hc + dh, vc + dv, b(SMOOTH_QUARTZ));
            } else {
                m.clear(-29, hc + dh, vc + dv);
                m.put(-28, hc + dh, vc + dv, b(TINTED_GLASS));
            }
        }
    }
    // Pointed portal, five wide, with a pale frame.
    for dv in -3..=3_i32 {
        let hw = if dv.abs() == 3 {
            8
        } else if dv.abs() == 2 {
            7
        } else if dv.abs() == 1 {
            9
        } else {
            10
        };
        for h in 0..hw {
            if dv.abs() == 3 {
                m.put(-29, h, 2 + dv, b(SMOOTH_QUARTZ));
            } else {
                m.clear(-29, h, 2 + dv);
                m.clear(-28, h, 2 + dv);
                m.put(
                    -27,
                    h,
                    2 + dv,
                    b(if h < 6 { DARK_OAK_PLANKS } else { TINTED_GLASS }),
                );
            }
        }
    }
    // Pale string course across the front.
    for v in -2..7 {
        m.put(-29, 11, v, b(SMOOTH_QUARTZ));
    }
}

// ---- towers ---------------------------------------------------------------------------------------------------------

#[allow(clippy::approx_constant)]
fn octagon(du: i32, dv: i32, a: f64) -> bool {
    let (x, z) = (f64::from(du.abs()), f64::from(dv.abs()));
    x.max(z).max((x + z) * 0.7071) <= a
}

fn oct_ring(m: &mut M, c: (i32, i32), h: i32, a: f64, p: impl Fn(i32, i32) -> Option<Part>) {
    let r = a.ceil() as i32 + 1;
    for du in -r..=r {
        for dv in -r..=r {
            if octagon(du, dv, a) && (a < 1.6 || !octagon(du, dv, a - 1.0)) {
                if let Some(part) = p(du, dv) {
                    m.put(c.0 + du, h, c.1 + dv, part);
                }
            }
        }
    }
}

fn vertex(du: i32, dv: i32) -> bool {
    let ang = f64::from(dv)
        .atan2(f64::from(du))
        .to_degrees()
        .rem_euclid(45.0);
    (ang - 22.5).abs() < 9.0 && du.abs() + dv.abs() > 0
}

/// Square tower body (half 4), with corner quoins and string courses.
fn tower_body(m: &mut M, c: (i32, i32), top: i32) {
    for h in 0..top {
        for du in -4..=4_i32 {
            for dv in -4..=4_i32 {
                let corner = du.abs() >= 3 && dv.abs() >= 3;
                let course = h % 13 == 12 || h < 2;
                let p = if course || corner {
                    b(CUT_SANDSTONE)
                } else {
                    b(SMOOTH_SANDSTONE)
                };
                m.put(c.0 + du, h, c.1 + dv, p);
            }
        }
    }
    for du in -4..=4_i32 {
        for dv in -4..=4_i32 {
            m.put(c.0 + du, top - 1, c.1 + dv, b(SMOOTH_QUARTZ));
        }
    }
}

fn bela_tower(m: &mut M) {
    let c = BELA_C;
    tower_body(m, c, BELA_BODY);
    // Lancets on the west and south faces, two tiers.
    for (h0, h1) in [(6, 13), (17, 26), (30, 37)] {
        lancet(m, c.0 - 4, c.1, (-1, 0), h0, h1);
        lancet(m, c.0, c.1 + 4, (0, 1), h0, h1);
        lancet(m, c.0 + 3, c.1 + 4, (0, 1), h0, h1);
        lancet(m, c.0 - 3, c.1 + 4, (0, 1), h0, h1);
    }
    // Corner turrets (square, with pointed caps) rising from the body corners.
    for (su, sv) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
        let (tu, tv) = (c.0 + su * 3, c.1 + sv * 3);
        for h in BELA_BODY..BELA_BODY + 12 {
            for (a, bb) in [(0, 0), (su, 0), (0, sv), (su, sv)] {
                m.put(
                    tu + a,
                    h,
                    tv + bb,
                    b(if h % 6 == 5 {
                        SMOOTH_QUARTZ
                    } else {
                        SMOOTH_SANDSTONE
                    }),
                );
            }
        }
        for k in 0..6 {
            m.put(
                tu + su / 2,
                BELA_BODY + 12 + k,
                tv + sv / 2,
                b(if k < 2 {
                    SMOOTH_SANDSTONE
                } else {
                    QUARTZ_PILLAR
                }),
            );
        }
    }
    // Octagonal belfry with tall open louvre bays on the four faces.
    for h in BELA_BODY..BELA_BELFRY {
        let k = h - BELA_BODY;
        oct_ring(m, c, h, 3.5, |du, dv| {
            let bay = (4..=12).contains(&k) && !vertex(du, dv);
            if bay {
                Some(b(TINTED_GLASS))
            } else if k == 15 {
                Some(b(SMOOTH_QUARTZ))
            } else {
                Some(b(SMOOTH_SANDSTONE))
            }
        });
    }
    // Filled floor of the belfry platform.
    for du in -3..=3 {
        for dv in -3..=3 {
            if octagon(du, dv, 3.5) {
                m.put(c.0 + du, BELA_BODY, c.1 + dv, b(SMOOTH_SANDSTONE));
            }
        }
    }
    // Open Gothic spire: tapering octagon, slotted every nine layers, crockets on the ribs.
    let (start, end) = (BELA_BELFRY, BELA_TOP - 4);
    for h in start..=end {
        let t = f64::from(h - start) / f64::from(end - start);
        let a = 3.6 - 3.2 * t;
        let k = (h - start) % 9;
        oct_ring(m, c, h, a, |du, dv| {
            if a > 1.9 && (2..=6).contains(&k) && !vertex(du, dv) {
                None
            } else if vertex(du, dv) {
                Some(b(SMOOTH_QUARTZ))
            } else {
                Some(b(SMOOTH_SANDSTONE))
            }
        });
        if (h - start) % 7 == 3 && a > 1.5 {
            let r = a.floor() as i32 + 1;
            for (du, dv) in [(r, 0), (-r, 0), (0, r), (0, -r)] {
                m.put(c.0 + du, h, c.1 + dv, b(SMOOTH_QUARTZ));
            }
        }
    }
    // Finial: gilded ball, shaft, cross.
    for h in end + 1..=BELA_TOP {
        let p = if h == end + 1 || h >= BELA_TOP - 1 {
            b(GOLD_BLOCK)
        } else {
            Part::Joined(STONE_BRICK_WALL)
        };
        m.put(c.0, h, c.1, p);
    }
    m.put(c.0 - 1, BELA_TOP - 1, c.1, b(GOLD_BLOCK));
    m.put(c.0 + 1, BELA_TOP - 1, c.1, b(GOLD_BLOCK));
}

fn north_tower(m: &mut M) {
    let c = NORTH_C;
    tower_body(m, c, NORTH_BODY);
    for (h0, h1) in [(6, 12), (15, 21)] {
        lancet(m, c.0 - 4, c.1, (-1, 0), h0, h1);
        lancet(m, c.0, c.1 - 4, (0, -1), h0, h1);
    }
    // Pointed helm: stepped square pyramid in Zsolnay tile.
    for h in NORTH_BODY..NORTH_TIP {
        let half =
            (4.0 * f64::from(NORTH_TIP - h) / f64::from(NORTH_TIP - NORTH_BODY)).ceil() as i32 - 1;
        let half = half.max(0);
        for du in -half..=half {
            for dv in -half..=half {
                let ring = du.abs() == half || dv.abs() == half;
                let p = if ring {
                    b(tile(c.0 + du + dv, h))
                } else {
                    b(SMOOTH_SANDSTONE)
                };
                m.put(c.0 + du, h, c.1 + dv, p);
            }
        }
    }
    m.put(c.0, NORTH_TIP, c.1, b(GOLD_BLOCK));
}

fn foundation(m: &mut M) {
    let cols: Vec<(i32, i32)> =
        m.g.cells
            .keys()
            .filter(|k| k.1 == GY)
            .map(|k| (k.0, k.2))
            .collect();
    for (x, z) in cols {
        for y in 0..GY {
            m.g.set(x, y, z, b(STONE_BRICKS));
        }
    }
}

/// Turning resamples diagonal joints apart: a block left without a face-joined path to the ground gets the
/// shortest chain (at most `max` cells) of its own part across empty cells to the grounded model.
fn reconnect(g: &mut Grid, max: usize) {
    use std::collections::{HashMap, HashSet, VecDeque};
    const N: [(i32, i32, i32); 6] = [
        (1, 0, 0),
        (-1, 0, 0),
        (0, 1, 0),
        (0, -1, 0),
        (0, 0, 1),
        (0, 0, -1),
    ];
    let mut grounded: HashSet<(i32, i32, i32)> =
        g.cells.keys().filter(|k| k.1 <= GY).copied().collect();
    let mut q: VecDeque<_> = grounded.iter().copied().collect();
    while let Some((x, y, z)) = q.pop_front() {
        for (dx, dy, dz) in N {
            let n = (x + dx, y + dy, z + dz);
            if g.cells.contains_key(&n) && grounded.insert(n) {
                q.push_back(n);
            }
        }
    }
    let floating: Vec<_> = g
        .cells
        .keys()
        .filter(|k| !grounded.contains(*k))
        .copied()
        .collect();
    for start in floating {
        if grounded.contains(&start) {
            continue;
        }
        // 0-1 BFS: cells of the floating piece cost nothing, each empty cell on the way costs one.
        #[allow(clippy::type_complexity)]
        let mut dist: HashMap<(i32, i32, i32), (usize, (i32, i32, i32))> =
            HashMap::from([(start, (0, start))]);
        let mut q = VecDeque::from([start]);
        let mut hit = None;
        'bfs: while let Some(c) = q.pop_front() {
            let d = dist[&c].0;
            for (dx, dy, dz) in N {
                let n = (c.0 + dx, c.1 + dy, c.2 + dz);
                if grounded.contains(&n) {
                    hit = Some(c);
                    break 'bfs;
                }
                if dist.get(&n).is_some_and(|e| e.0 <= d) {
                    continue;
                }
                if g.cells.contains_key(&n) {
                    dist.insert(n, (d, c));
                    q.push_front(n);
                } else if d < max {
                    dist.insert(n, (d + 1, c));
                    q.push_back(n);
                }
            }
        }
        let part = g.cells[&start];
        let mut path = Vec::new();
        let mut c = hit;
        while let Some(cur) = c {
            path.push(cur);
            c = (cur != start).then(|| dist[&cur].1);
        }
        for cur in path {
            g.cells.entry(cur).or_insert(part);
        }
        // Everything now joined to the ground counts as grounded.
        let mut q: VecDeque<_> = [start].into();
        grounded.insert(start);
        while let Some((x, y, z)) = q.pop_front() {
            for (dx, dy, dz) in N {
                let n = (x + dx, y + dy, z + dz);
                if g.cells.contains_key(&n) && grounded.insert(n) {
                    q.push_back(n);
                }
            }
        }
    }
}

pub fn build() -> PalettizedSchematic {
    let mut m = M { g: Grid::default() };
    nave_and_aisles(&mut m);
    annexes(&mut m);
    west_front(&mut m);
    bela_tower(&mut m);
    north_tower(&mut m);
    foundation(&mut m);
    // The anchor this turn returns is ANCHOR_X/ANCHOR_Z.
    let (mut g, _anchor) = turn(&m.g, TURN_DEG, (f64::from(UO), f64::from(VO)));
    reconnect(&mut g, 3);
    finish(&g)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchor_matches_the_turn() {
        let mut m = M { g: Grid::default() };
        nave_and_aisles(&mut m);
        annexes(&mut m);
        west_front(&mut m);
        bela_tower(&mut m);
        north_tower(&mut m);
        foundation(&mut m);
        let (_g, a) = turn(&m.g, TURN_DEG, (f64::from(UO), f64::from(VO)));
        eprintln!("ANCHOR {} {}", a.0, a.1);
        assert!((a.0 - ANCHOR_X).abs() < 1e-6 && (a.1 - ANCHOR_Z).abs() < 1e-6);
    }
}
