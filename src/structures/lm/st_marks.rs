//! St Mark's Basilica (Venice, Q172988) at one block per metre, x east, y up, z south.
//!
//! Greek-cross church of five lead-sheathed bulbous domes (centre and the four arms; central top about
//! 44 m with lantern and cross), brick/marble body with barrel-vault lead roofs, and the west front on
//! Piazza San Marco: five deep round-arched portals with clustered coloured columns and gold mosaic
//! lunettes, the terrace with the four gilded horses over the central portal, and the upper register
//! of five arched mosaic lunettes crowned by crocketed gables, pinnacles and statues.
//!
//! Plan from the mapped outline (OSM way 138800932, about 90 x 66 m with the narthex and east
//! chapels) and the mapped dome circles: the nave axis runs 16.45 degrees north of east
//! (bearing -16.45 east toward south) and the west front faces the piazza. The model is built square
//! (u along the nave toward the apse, v to the south arm, origin at the centre of the central dome),
//! then turned by `kit::turn`; the domes are radially symmetric and are drawn afterwards straight into
//! the world grid. Real figures: ~76.5 m long, 62.6 m wide (Wikipedia, Basilica di San Marco).

use super::kit::*;
use std::f64::consts::TAU;

/// Point on the ground the model anchor is pinned to (centre of the central dome).
pub const LAT: f64 = 45.4345626;
pub const LON: f64 = 12.3399052;
/// OSM elements the model replaces besides those tagged `wikidata=Q172988`: the mapped building:parts
/// (domes, drums, lanterns, roofs) that lie inside the outline.
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 397821850),
    ("way", 431003552),
    ("way", 431003481),
    ("way", 431003692),
    ("way", 431003697),
    ("way", 431003733),
    ("way", 431003597),
    ("way", 431003661),
    ("way", 431003634),
    ("way", 431003644),
    ("way", 397821852),
    ("way", 431003521),
    ("way", 431003467),
    ("way", 397821853),
    ("way", 431003543),
    ("way", 431003494),
    ("way", 431003649),
    ("way", 431003673),
    ("way", 431003639),
    ("way", 431003619),
    ("way", 431003685),
    ("way", 431003581),
    ("way", 431003574),
    ("way", 431003666),
    ("way", 431003626),
    ("way", 397821855),
    ("way", 431003567),
    ("way", 431003508),
    ("way", 431003614),
    ("way", 431003602),
    ("way", 431003534),
    ("way", 397821856),
    ("way", 431003559),
];
/// Model XZ (cell of the central dome centre after the turn) that lands on (`LAT`, `LON`).
pub const ANCHOR_X: f64 = ANCH.0 as f64;
pub const ANCHOR_Z: f64 = ANCH.1 as f64;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 2;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides (the parts are
/// listed in `OSM_IDS`; the box stays small so the Doge's Palace and the Procuratie are left alone).
pub const SUPPRESS_HALF_X: f64 = 20.0;
pub const SUPPRESS_HALF_Z: f64 = 20.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 50;
pub const HEIGHT: i32 = 45;

/// World cell of the central dome centre after the turn (checked in `build`).
const ANCH: (i32, i32) = (49, 36);
/// Clockwise turn (degrees, east toward south) of the square model onto the real bearing.
const TURN_DEG: f64 = -16.45;
/// Square frame: cell x = u + OX, z = v + OZ; u runs along the nave toward the apse (east), v toward the south arm.
const OX: i32 = 50;
const OZ: i32 = 40;
/// Mapped outline in (u, v) metres from the centre of the central dome.
const OUTLINE: [(f64, f64); 165] = [
    (15.7, -25.5),
    (12.8, -25.5),
    (12.8, -15.6),
    (19.2, -15.7),
    (24.5, -15.7),
    (34.9, -15.7),
    (34.8, -15.2),
    (35.5, -15.2),
    (35.4, -13.4),
    (40.0, -13.3),
    (39.9, -11.4),
    (43.4, -11.4),
    (43.2, -2.2),
    (31.9, -1.7),
    (32.0, 1.5),
    (31.1, 4.0),
    (29.6, 6.1),
    (29.5, 13.8),
    (29.4, 15.2),
    (13.3, 15.1),
    (13.2, 20.6),
    (14.2, 20.6),
    (14.1, 21.4),
    (13.7, 21.5),
    (13.4, 21.7),
    (13.2, 21.9),
    (13.2, 22.5),
    (13.1, 23.0),
    (13.2, 23.5),
    (13.4, 23.9),
    (13.7, 24.1),
    (14.0, 24.2),
    (14.3, 24.2),
    (14.3, 25.8),
    (13.7, 25.8),
    (13.4, 26.0),
    (13.2, 26.3),
    (13.2, 26.7),
    (13.1, 27.3),
    (13.2, 27.8),
    (13.5, 28.2),
    (13.9, 28.4),
    (14.3, 28.4),
    (14.3, 31.4),
    (13.3, 31.3),
    (6.3, 31.3),
    (-5.7, 31.0),
    (-18.4, 30.9),
    (-18.4, 31.6),
    (-24.3, 31.5),
    (-24.4, 27.7),
    (-24.2, 23.4),
    (-25.9, 23.3),
    (-25.9, 23.7),
    (-28.2, 23.7),
    (-28.2, 23.3),
    (-32.9, 23.1),
    (-32.9, 23.4),
    (-43.3, 23.3),
    (-43.3, 23.0),
    (-45.8, 22.9),
    (-45.7, 21.0),
    (-44.8, 21.0),
    (-44.2, 20.8),
    (-43.5, 20.7),
    (-43.1, 20.3),
    (-42.9, 19.9),
    (-42.7, 19.3),
    (-42.6, 18.7),
    (-42.7, 16.4),
    (-42.8, 15.8),
    (-43.3, 15.2),
    (-43.8, 14.8),
    (-44.3, 14.5),
    (-45.0, 14.4),
    (-45.7, 14.5),
    (-45.6, 13.3),
    (-42.6, 13.4),
    (-42.6, 6.7),
    (-45.8, 6.7),
    (-45.7, 4.3),
    (-45.1, 4.4),
    (-44.4, 4.3),
    (-43.9, 4.1),
    (-43.5, 3.9),
    (-43.1, 3.6),
    (-42.9, 3.3),
    (-42.6, 2.8),
    (-42.6, 2.4),
    (-42.5, 1.7),
    (-42.6, 1.1),
    (-42.7, -2.7),
    (-42.7, -3.4),
    (-42.9, -4.1),
    (-43.2, -4.7),
    (-43.6, -5.0),
    (-44.1, -5.4),
    (-44.6, -5.7),
    (-45.3, -5.8),
    (-46.0, -5.7),
    (-46.0, -8.2),
    (-42.9, -8.3),
    (-43.0, -14.7),
    (-46.1, -14.7),
    (-46.1, -15.7),
    (-45.4, -15.7),
    (-45.0, -15.8),
    (-44.5, -15.9),
    (-44.2, -16.1),
    (-43.9, -16.3),
    (-43.6, -16.5),
    (-43.4, -16.9),
    (-43.1, -17.2),
    (-43.0, -17.8),
    (-43.0, -18.3),
    (-43.1, -18.8),
    (-43.0, -19.9),
    (-43.1, -20.4),
    (-43.2, -21.2),
    (-43.4, -21.8),
    (-43.8, -22.2),
    (-44.3, -22.6),
    (-44.9, -22.8),
    (-45.6, -22.8),
    (-46.2, -22.8),
    (-46.3, -24.9),
    (-43.8, -24.9),
    (-43.8, -26.8),
    (-42.3, -26.9),
    (-42.3, -25.6),
    (-36.2, -25.7),
    (-36.1, -27.0),
    (-34.5, -27.1),
    (-34.5, -25.7),
    (-29.5, -25.7),
    (-29.5, -27.2),
    (-28.1, -27.2),
    (-28.1, -25.7),
    (-23.3, -25.6),
    (-23.3, -27.3),
    (-21.7, -27.3),
    (-21.7, -25.7),
    (-14.9, -25.7),
    (-14.9, -27.5),
    (-12.8, -27.6),
    (-12.7, -31.9),
    (-12.8, -32.5),
    (-7.4, -32.3),
    (-7.3, -34.8),
    (-5.2, -34.8),
    (-5.3, -33.0),
    (-4.5, -33.0),
    (-4.5, -32.4),
    (3.8, -32.4),
    (3.9, -33.0),
    (4.5, -33.1),
    (4.5, -34.7),
    (6.5, -34.8),
    (7.3, -34.7),
    (7.4, -32.3),
    (9.4, -32.3),
    (13.3, -32.3),
    (13.3, -31.9),
    (15.4, -32.0),
    (15.4, -31.8),
];
/// Cells stay this far inside the outline (m).
const MARGIN: f64 = 0.6;

/// Roof levels (layers above the ground): west narthex band, arms, corner bays, east chapels.
const T_NARTHEX: i32 = 12;
const T_ARM: i32 = 21;
const T_BAY: i32 = 18;
const T_EAST: i32 = 15;
/// West end of the body behind the front; the front plane itself.
const U_BODY: i32 = -34;
const U_FRONT: i32 = -42;
/// Half width of the arms (m) and the extent of the arms along their axes.
const ARM_HALF: f64 = 7.5;

const WALL: Block = QUARTZ_BRICKS;
const MARBLE: Block = SMOOTH_QUARTZ;
const TRIM: Block = POLISHED_DIORITE;
const LEAD: Block = ANDESITE;
const LEAD_SLAB: Block = ANDESITE_SLAB;
const GLASS_DARK: Block = TINTED_GLASS;
const GOLD: Block = GOLD_BLOCK;
const BRONZE: Block = RAW_GOLD_BLOCK;

fn put(g: &mut Grid, u: i32, rel: i32, v: i32, part: Part) {
    g.set(OX + u, GROUND_Y + rel, OZ + v, part);
}

/// How far inside the mapped outline a point is (negative outside) and whether the nearest edge runs along u.
fn depth(u: f64, v: f64) -> (f64, bool) {
    let n = OUTLINE.len();
    let mut inside = false;
    let mut best = (f64::MAX, true);
    for i in 0..n {
        let ((x1, z1), (x2, z2)) = (OUTLINE[i], OUTLINE[(i + 1) % n]);
        if (z1 > v) != (z2 > v) && u < (x2 - x1) * (v - z1) / (z2 - z1) + x1 {
            inside = !inside;
        }
        let (ex, ez) = (x2 - x1, z2 - z1);
        let t = (((u - x1) * ex + (v - z1) * ez) / (ex * ex + ez * ez)).clamp(0.0, 1.0);
        let d = f64::hypot(u - (x1 + t * ex), v - (z1 + t * ez));
        if d < best.0 {
            best = (d, ex.abs() >= ez.abs());
        }
    }
    (if inside { best.0 } else { -best.0 }, best.1)
}

fn arm_we(u: i32, v: i32) -> bool {
    f64::from(v).abs() <= ARM_HALF && (U_BODY..=29).contains(&u)
}

fn arm_ns(u: i32, v: i32) -> bool {
    f64::from(u).abs() <= ARM_HALF && (-33..=31).contains(&v)
}

/// Roof level of the body over a cell.
fn top_at(u: i32, v: i32) -> i32 {
    if u < U_BODY {
        T_NARTHEX
    } else if arm_we(u, v) || arm_ns(u, v) {
        T_ARM
    } else if u > 29 {
        T_EAST
    } else {
        T_BAY
    }
}

/// Barrel-vault rise of the arm roofs in half blocks (0 to 4), flat roofs 0.
fn rise(u: i32, v: i32, d_out: f64) -> i32 {
    let q = |d: i32| {
        let t = f64::from(d) / (ARM_HALF + 0.5);
        (5.0 * (1.0 - t * t)).floor().max(0.0) as i32
    };
    let mut r = 0;
    if arm_we(u, v) {
        r = r.max(q(v.abs()));
    }
    if arm_ns(u, v) {
        r = r.max(q(u.abs()));
    }
    if top_at(u, v) == T_BAY {
        // corner bays: lead roofs rising gently from the walls toward the middle
        let to_arm = (f64::from(u.abs()) - ARM_HALF).min(f64::from(v.abs()) - ARM_HALF);
        r = (d_out.min(to_arm) - 2.6).floor().clamp(0.0, 3.0) as i32;
    }
    r
}

/// Window rows (layers above ground) by roof level.
fn window_rows(top: i32) -> &'static [(i32, i32)] {
    match top {
        T_ARM => &[(5, 9), (13, 16)],
        T_BAY => &[(5, 9), (12, 14)],
        T_EAST => &[(5, 8)],
        _ => &[(4, 7)],
    }
}

/// The body: foundation, walls two thick with window bays, barrel-vault lead roofs, all inside the outline.
fn body(g: &mut Grid) {
    for u in -46..=44 {
        for v in -36..=33 {
            let (d, along_u) = depth(f64::from(u), f64::from(v));
            if d < MARGIN || u < U_FRONT {
                continue;
            }
            let top = top_at(u, v);
            put(g, u, -2, v, b(STONE_BRICKS));
            put(g, u, -1, v, b(STONE_BRICKS));
            let lower = [(2, 0), (-2, 0), (0, 2), (0, -2)].iter().any(|&(du, dv)| {
                depth(f64::from(u + du), f64::from(v + dv)).0 >= MARGIN
                    && top_at(u + du, v + dv) < top
            });
            let outer = d < MARGIN + 1.0;
            if outer || d < MARGIN + 2.0 || lower {
                let col = if along_u { u } else { v };
                let bay = col.rem_euclid(5) <= 1;
                for rel in 0..top {
                    let glass =
                        outer && bay && window_rows(top).iter().any(|r| rel >= r.0 && rel <= r.1);
                    let p = if glass {
                        b(GLASS_DARK)
                    } else if rel == 0 {
                        b(TRIM)
                    } else {
                        b(WALL)
                    };
                    put(g, u, rel, v, p);
                }
                put(g, u, top, v, b(TRIM));
                if outer {
                    put(g, u, top + 1, v, Part::Slab(SMOOTH_QUARTZ_SLAB, false));
                }
            } else {
                // roof: lead, a shallow barrel over the arms (full blocks and slabs, no stairs)
                let r = rise(u, v, d);
                for rel in top..top + r / 2 {
                    put(g, u, rel, v, b(LEAD));
                }
                put(g, u, top + r / 2, v, b(LEAD));
                if r % 2 == 1 {
                    put(g, u, top + r / 2 + 1, v, Part::Slab(LEAD_SLAB, false));
                }
            }
        }
    }
}

/// The five portals of the west front: (left v, right v, arch spring layer, door height), inclusive cells.
const PORTALS: [(i32, i32, i32, i32); 5] = [
    (-22, -16, 4, 3),
    (-13, -8, 4, 3),
    (-5, 3, 5, 4),
    (6, 11, 4, 3),
    (14, 20, 4, 3),
];
/// North and south ends of the front (inclusive v).
const FRONT_V: (i32, i32) = (-25, 22);
/// Front plane layers: cornice under the terrace, terrace deck.
const CORNICE: i32 = 11;
const TERRACE: i32 = 12;
/// Upper register: screen wall cells (u), arch spring layer, plain wall top, gable tips.
const SCREEN: (i32, i32) = (-36, -35);
const UP_SPRING: i32 = 18;
const UP_BASE: i32 = 21;

/// Whether a cell (offset from the arch centre, layer above the spring) lies in the round-headed opening.
fn in_arch(w: i32, dv: f64, above: i32) -> bool {
    let r = f64::from(w) / 2.0;
    above < 0 || dv * dv + (f64::from(above) + 0.5).powi(2) <= r * r
}

fn column_block(i: usize, side: i32) -> Block {
    [POLISHED_GRANITE, POLISHED_ANDESITE, POLISHED_DIORITE][(i + (side + 1) as usize) % 3]
}

/// Lower register: solid front, five deep arched portals, columns, mosaics, piers, cornice, terrace.
fn lower_front(g: &mut Grid) {
    // solid narthex block under the terrace
    for u in U_FRONT..=U_BODY - 1 {
        for v in FRONT_V.0..=FRONT_V.1 {
            for rel in 0..CORNICE {
                put(g, u, rel, v, b(MARBLE));
            }
            put(
                g,
                u,
                CORNICE,
                v,
                b(if u == U_FRONT { TRIM } else { MARBLE }),
            );
            put(g, u, TERRACE, v, b(SMOOTH_STONE));
        }
    }
    // piers: coloured columns on the front plane between the portals
    for v in FRONT_V.0..=FRONT_V.1 {
        if PORTALS.iter().any(|p| v >= p.0 && v <= p.1) {
            continue;
        }
        let blk = if v.rem_euclid(2) == 0 {
            POLISHED_GRANITE
        } else {
            POLISHED_ANDESITE
        };
        for rel in 1..=9 {
            put(g, U_FRONT, rel, v, b(blk));
        }
        put(g, U_FRONT, 10, v, b(QUARTZ_BRICKS));
    }
    for (i, &(l, r, spring, door)) in PORTALS.iter().enumerate() {
        let w = r - l + 1;
        let cv = f64::from(l + r) / 2.0;
        // recess three deep
        for u in U_FRONT..=U_FRONT + 2 {
            for v in l..=r {
                for rel in 0..CORNICE {
                    if in_arch(w, f64::from(v) - cv, rel - spring) {
                        g.clear(OX + u, GROUND_Y + rel, OZ + v);
                    }
                }
            }
        }
        // back plane: dark doors below the lintel, gold mosaic lunette above
        let ub = U_FRONT + 3;
        for v in l..=r {
            for rel in 0..CORNICE {
                if in_arch(w, f64::from(v) - cv, rel - spring) {
                    put(
                        g,
                        ub,
                        rel,
                        v,
                        b(if rel < door {
                            BLACKSTONE
                        } else if rel == door {
                            MARBLE
                        } else {
                            GOLD
                        }),
                    );
                }
            }
        }
        // clustered columns at both sides, two deep, capitals at the spring
        for (side, v) in [(-1, l), (1, r)] {
            for u in [U_FRONT, U_FRONT + 1] {
                let blk = column_block(i, side + u.rem_euclid(2) * 2);
                for rel in 1..spring {
                    put(g, u, rel, v, b(blk));
                }
                put(g, u, 0, v, b(MARBLE));
                put(g, u, spring, v, b(QUARTZ_BRICKS));
            }
        }
        // archivolts: two rings of marble round the opening on the front plane
        for u in [U_FRONT, U_FRONT + 1] {
            for v in l - 1..=r + 1 {
                for rel in spring..CORNICE {
                    let (dv, a) = (f64::from(v) - cv, f64::from(rel - spring) + 0.5);
                    let d = f64::hypot(dv, a);
                    let rad = f64::from(w) / 2.0;
                    if d > rad && d <= rad + 1.4 && g.get(OX + u, GROUND_Y + rel, OZ + v).is_some()
                    {
                        put(
                            g,
                            u,
                            rel,
                            v,
                            b(if u == U_FRONT { TRIM } else { QUARTZ_BRICKS }),
                        );
                    }
                }
            }
        }
    }
}

/// Gable shape over an upper arch: top layer of the screen at offset `dv` from the arch centre.
fn gable(w: i32, tip: i32, dv: f64) -> i32 {
    let half = f64::from(w) / 2.0 + 2.5;
    let t = (dv.abs() / half).min(1.0);
    UP_BASE + (f64::from(tip - UP_BASE) * (1.0 - t.powf(1.5))).round() as i32
}

/// Upper register: terrace balustrade, the four horses, the screen wall with five arched mosaic
/// lunettes, crocketed gables, pinnacles and the statue of the evangelist.
fn upper_front(g: &mut Grid) {
    let balustrade = Part::Joined(DIORITE_WALL);
    for v in FRONT_V.0..=FRONT_V.1 {
        put(g, U_FRONT, TERRACE + 1, v, balustrade);
    }
    for u in U_FRONT + 1..SCREEN.0 {
        for v in [FRONT_V.0, FRONT_V.1] {
            put(g, u, TERRACE + 1, v, balustrade);
        }
    }
    // the four gilded horses over the central portal, facing the piazza
    let cv = (PORTALS[2].0 + PORTALS[2].1) / 2;
    for k in [-3, -1, 1, 3] {
        let v = cv + k;
        for u in [-40, -38] {
            put(g, u, TERRACE + 1, v, b(BRONZE));
        }
        for u in -40..=-38 {
            put(g, u, TERRACE + 2, v, b(BRONZE));
        }
        put(g, -41, TERRACE + 2, v, b(BRONZE));
        put(g, -41, TERRACE + 3, v, b(BRONZE));
        put(g, -42, TERRACE + 3, v, b(BRONZE));
        put(g, -38, TERRACE + 3, v, b(BRONZE));
    }
    // screen wall: baseline, gables, arch openings
    let arches: Vec<(i32, i32, i32)> = PORTALS
        .iter()
        .enumerate()
        .map(|(i, p)| (p.0, p.1, if i == 2 { 27 } else { 25 }))
        .collect();
    let top_of = |v: i32| {
        let mut t = UP_BASE;
        for &(l, r, tip) in &arches {
            let (w, cv) = (r - l + 1, f64::from(l + r) / 2.0);
            if f64::from(v - l) >= -2.6 && f64::from(r - v) >= -2.6 {
                t = t.max(gable(w, tip, f64::from(v) - cv));
            }
        }
        t
    };
    for v in FRONT_V.0..=FRONT_V.1 {
        let t = top_of(v);
        for u in SCREEN.0..=SCREEN.1 {
            for rel in TERRACE + 1..=t {
                put(g, u, rel, v, b(MARBLE));
            }
            put(g, u, TERRACE + 1, v, b(TRIM));
        }
        // crockets on the gable slopes
        if t > UP_BASE && v.rem_euclid(2) == 0 {
            put(g, SCREEN.0 - 1, t, v, b(QUARTZ_BRICKS));
        }
    }
    for (i, &(l, r, _)) in arches.iter().enumerate() {
        let w = r - l + 1;
        let cvf = f64::from(l + r) / 2.0;
        for v in l..=r {
            for rel in TERRACE + 1..=UP_BASE + 6 {
                if in_arch(w, f64::from(v) - cvf, rel - UP_SPRING) {
                    let center = i == 2;
                    g.clear(OX + SCREEN.0, GROUND_Y + rel, OZ + v);
                    let back = if center && rel < UP_SPRING {
                        GLASS_DARK
                    } else if rel >= TERRACE + 3 {
                        GOLD
                    } else {
                        WALL
                    };
                    put(g, SCREEN.1, rel, v, b(back));
                }
            }
        }
        // archivolt on the screen front
        for v in l - 1..=r + 1 {
            for rel in UP_SPRING..UP_BASE + 8 {
                let (dv, a) = (f64::from(v) - cvf, f64::from(rel - UP_SPRING) + 0.5);
                let d = f64::hypot(dv, a);
                let rad = f64::from(w) / 2.0;
                if d > rad
                    && d <= rad + 1.2
                    && g.get(OX + SCREEN.0, GROUND_Y + rel, OZ + v).is_some()
                {
                    put(g, SCREEN.0, rel, v, b(TRIM));
                }
            }
        }
    }
    // pinnacles on the piers and the ends, statue of St Mark on the central gable
    let mut piers: Vec<(i32, i32)> = vec![(FRONT_V.0 + 1, 26), (FRONT_V.1 - 1, 26)];
    for pair in PORTALS.windows(2) {
        piers.push(((pair[0].1 + pair[1].0) / 2, 26));
    }
    for (v, h) in piers {
        for rel in top_of(v) + 1..=h {
            put(g, SCREEN.0, rel, v, b(QUARTZ_BRICKS));
        }
        put(g, SCREEN.0, h + 1, v, b(GOLD));
    }
    let top = top_of(cv);
    put(g, SCREEN.0, top + 1, cv, b(MARBLE));
    put(g, SCREEN.0, top + 2, cv, b(MARBLE));
    put(g, SCREEN.0, top + 3, cv, b(GOLD));
}

/// One bulbous lead dome on a drum, drawn straight into the world grid around (`cx`, `cz`).
#[derive(Clone, Copy)]
struct Dome {
    cx: f64,
    cz: f64,
    /// Outer radius of the drum and of the dome at its base (m).
    drum_r: f64,
    dome_r: f64,
    /// Layers: drum top (cornice), dome height, lantern height.
    drum_top: i32,
    dome_h: i32,
    lantern: i32,
}

/// Radius of the lead shell relative to its base radius at height fraction t: swells, then an ogee point.
fn bulb(t: f64) -> f64 {
    const PROFILE: [(f64, f64); 11] = [
        (0.0, 1.0),
        (0.12, 1.04),
        (0.25, 1.07),
        (0.38, 1.03),
        (0.5, 0.94),
        (0.62, 0.80),
        (0.74, 0.62),
        (0.85, 0.42),
        (0.94, 0.24),
        (1.0, 0.16),
        (1.1, 0.16),
    ];
    for w in PROFILE.windows(2) {
        if t <= w[1].0 {
            let f = (t - w[0].0) / (w[1].0 - w[0].0);
            return w[0].1 + f * (w[1].1 - w[0].1);
        }
    }
    0.16
}

impl Dome {
    fn dist(self, x: i32, z: i32) -> f64 {
        f64::hypot(f64::from(x) + 0.5 - self.cx, f64::from(z) + 0.5 - self.cz)
    }

    fn sector(self, x: i32, z: i32, n: i32) -> i32 {
        let a =
            f64::atan2(f64::from(z) + 0.5 - self.cz, f64::from(x) + 0.5 - self.cx).rem_euclid(TAU);
        (a / TAU * f64::from(n)) as i32 % n
    }

    fn cells(self) -> impl Iterator<Item = (i32, i32)> {
        let (r, cx, cz) = (
            self.drum_r.ceil() as i32 + 3,
            self.cx.floor() as i32,
            self.cz.floor() as i32,
        );
        (cz - r..=cz + r).flat_map(move |z| (cx - r..=cx + r).map(move |x| (x, z)))
    }

    fn build(self, g: &mut Grid) {
        let y = |rel: i32| GROUND_Y + rel;
        let top = T_ARM;
        // clear the roof and anything the body put inside the drum
        for (x, z) in self.cells() {
            if self.dist(x, z) <= self.drum_r {
                for rel in top..self.drum_top + self.dome_h + self.lantern + 8 {
                    g.clear(x, y(rel), z);
                }
            }
        }
        for (x, z) in self.cells() {
            let d = self.dist(x, z);
            // drum: marble wall two thick, sixteen windows, a cornice ring with a slab lip
            if d <= self.drum_r && d > self.drum_r - 2.0 {
                let window = self.sector(x, z, 16) % 2 == 0;
                for rel in top..self.drum_top {
                    let glass = window && rel >= top + 2 && rel < self.drum_top - 1;
                    g.set(x, y(rel), z, b(if glass { GLASS_DARK } else { WALL }));
                }
                g.set(x, y(self.drum_top), z, b(TRIM));
            }
            if d > self.drum_r && d <= self.drum_r + 1.0 {
                g.set(
                    x,
                    y(self.drum_top),
                    z,
                    Part::Slab(SMOOTH_QUARTZ_SLAB, false),
                );
            }
            // The lead floor runs under the wall ring too (where nothing else is), so the drum stands on it.
            if d <= self.drum_r - 2.0 || (d <= self.drum_r && g.get(x, y(top - 1), z).is_none()) {
                g.set(x, y(top - 1), z, b(LEAD));
            }
            // the bulbous lead shell, 1.7 thick: full blocks, slabs on the half steps of the profile
            let hh = f64::from(self.dome_h);
            for k in 0..self.dome_h {
                let r = |h: f64| self.dome_r * bulb(h / hh);
                let (r0, r1, rm) = (
                    r(f64::from(k)),
                    r(f64::from(k) + 1.0),
                    r(f64::from(k) + 0.5),
                );
                let inner = (r0.min(r1) - 1.7).max(0.0);
                let ry = y(self.drum_top + 1 + k);
                if d > inner && d <= rm {
                    g.set(x, ry, z, b(LEAD));
                }
            }
            // lantern: glass ring with marble posts, lead cap
            let base = self.drum_top + self.dome_h + 1;
            if d <= 2.5 && d > 1.2 {
                let post = (x as f64 + 0.5 - self.cx).abs() < 0.6
                    || (z as f64 + 0.5 - self.cz).abs() < 0.6
                    || ((x as f64 + 0.5 - self.cx).abs() - (z as f64 + 0.5 - self.cz).abs()).abs()
                        < 0.6;
                for rel in base..base + self.lantern {
                    g.set(x, y(rel), z, b(if post { MARBLE } else { GLASS_DARK }));
                }
            }
            if d <= 2.6 {
                g.set(x, y(base + self.lantern), z, b(LEAD));
            }
            if d <= 1.6 {
                g.set(x, y(base + self.lantern + 1), z, b(LEAD));
            }
        }
        // gilded cross on the cap
        let (ix, iz) = (self.cx.floor() as i32, self.cz.floor() as i32);
        let cap = self.drum_top + self.dome_h + self.lantern + 2;
        for k in 0..3 {
            g.set(ix, y(cap + k), iz, b(GOLD));
        }
        g.set(ix - 1, y(cap + 1), iz, b(GOLD));
        g.set(ix + 1, y(cap + 1), iz, b(GOLD));
    }
}

/// The five domes in the square frame: (du, dv, drum_r, dome_r, drum_top, dome_h, lantern), centre first.
const DOMES: [(f64, f64, f64, f64, i32, i32, i32); 5] = [
    (0.0, 0.0, 7.6, 7.0, 28, 9, 3),
    (-19.0, 0.0, 7.0, 6.6, 26, 8, 2),
    (18.0, 0.0, 7.0, 6.6, 26, 8, 2),
    (0.0, -20.0, 7.0, 6.6, 26, 8, 2),
    (0.0, 20.0, 7.0, 6.6, 26, 8, 2),
];

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    body(&mut g);
    lower_front(&mut g);
    upper_front(&mut g);
    // the central dome centre is the pivot (cell centre of the cell (OX, OZ))
    let (mut world, anchor) = turn(&g, TURN_DEG, (f64::from(OX) + 0.5, f64::from(OZ) + 0.5));
    debug_assert_eq!(
        (anchor.0.round() as i32, anchor.1.round() as i32),
        ANCH,
        "anchor moved: update ANCH"
    );
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    for &(du, dv, drum_r, dome_r, drum_top, dome_h, lantern) in &DOMES {
        let dome = Dome {
            cx: anchor.0 + c * du - s * dv,
            cz: anchor.1 + s * du + c * dv,
            drum_r,
            dome_r,
            drum_top,
            dome_h,
            lantern,
        };
        dome.build(&mut world);
    }
    // Trim and gilt pieces the turn left touching the rest only at a corner: bridge them.
    tie_small(&mut world, GROUND_Y, 8);
    finish(&world)
}
