//! Halászbástya (Fisherman's Bastion, Wikidata Q493117), Buda Castle hill, Budapest, at one block per metre, x east, y up, z south.
//!
//! Real: neo-Romanesque terraces, arcaded walkways and seven cone-capped turrets by Frigyes Schulek, built 1895-1902 on the
//! old castle wall (en/hu/de Wikipedia, Budavar). Danube-facing front about 140 m; south covered wing about 40 m, north wing
//! 65-67 m, central ornate parapet about 35 m; one large tower (the old "Communication bastion", with its own stair tower)
//! at the north end and five small turrets on the wings (est.: small 5 m across, main 7 m; cones 7 to 9 m); covered corridors
//! 5 m high with an open arcade on the Danube side. White Hungarian limestone. OSM relation 17948384 (151 x 43 m outline).
//! The statues and Matthias Church are not part of the model.
//!
//! Plan: the OSM outer ring is rasterised directly in world cells (no turn of the body, so no resampling seams on the front wall):
//! north wing, a spur west to the stair tower, the 3 m central strip (the V of Schulek flights, a low stepped walk with
//! balustrade), the south wing bending toward the river and the south bastion. Zones and the arcade rhythm use the wall-frame
//! coordinates u (along the wall) and d (toward the river). The wings stand on a 10-layer limestone footing carried down to the
//! slope; the river side of each wing is an open round-headed arcade. The seven turrets and their smooth cones are solids of
//! revolution. Placed with `on_terrain`.

use super::kit::*;
use std::collections::HashSet;

/// Point on the ground the model anchor is pinned to: centroid of the OSM relation (3.8 m east, 3.1 m north of the site point).
pub const LAT: f64 = 47.5022281;
pub const LON: f64 = 19.0348502;
/// OSM elements the model replaces besides those tagged `wikidata=Q493117` (the relation itself).
pub const OSM_IDS: &[(&str, u64)] = &[("relation", 17948384)];
/// Model XZ that lands on (`LAT`, `LON`): the pin in the world cell grid (checked by the test).
pub const ANCHOR_X: f64 = 64.0;
pub const ANCHOR_Z: f64 = 97.0;
/// Model layer at ground level (layers below are footings dug down to the slope) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 10;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides (turned long box; church stays).
pub const SUPPRESS_HALF_X: f64 = 80.0;
pub const SUPPRESS_HALF_Z: f64 = 30.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 86;
pub const HEIGHT: i32 = 31;

/// OSM outer ring, metres east / south of the site point (47.5022, 19.0348).
const RING: [(f64, f64); 50] = [
    (15.0, 63.8),
    (19.6, 57.4),
    (26.3, 53.3),
    (36.1, 47.3),
    (40.6, 48.7),
    (44.2, 43.4),
    (41.3, 39.6),
    (37.2, 39.9),
    (22.4, 17.5),
    (18.7, 12.1),
    (11.4, 14.0),
    (2.7, 15.2),
    (2.1, 8.2),
    (0.3, 1.1),
    (-1.5, -5.5),
    (-10.9, -17.8),
    (-5.9, -21.0),
    (-1.4, -21.9),
    (2.1, -24.0),
    (2.7, -29.2),
    (1.8, -32.6),
    (-1.8, -71.2),
    (0.4, -78.3),
    (-4.8, -87.8),
    (-12.6, -86.7),
    (-15.3, -83.0),
    (-40.4, -77.3),
    (-42.2, -72.6),
    (-37.8, -70.1),
    (-34.8, -73.8),
    (-24.5, -76.1),
    (-22.6, -70.9),
    (-18.6, -66.3),
    (-12.7, -63.4),
    (-8.0, -62.7),
    (-6.0, -28.2),
    (-5.0, -25.5),
    (-10.3, -22.5),
    (-13.6, -20.6),
    (-3.6, -4.3),
    (0.6, 8.8),
    (0.9, 19.4),
    (12.2, 18.5),
    (15.9, 21.6),
    (31.0, 43.3),
    (16.9, 53.3),
    (9.2, 54.4),
    (7.8, 57.0),
    (9.5, 62.6),
    (15.0, 63.8),
];
/// Centre of the ring and the bearing of its long axis (deg clockwise from east toward south).
const RING_C: (f64, f64) = (2.4277, -22.0852);
const TURN_DEG: f64 = 80.0;
/// The point the model is pinned to, in ring metres.
#[cfg(test)]
const PIN: (f64, f64) = (3.8, -3.1);
/// World cell grid: cell (x, z) has ring metres (x + 0.5 - OX, z + 0.5 - OZ); the body is rasterised straight into it (no turn).
const OX: f64 = 60.2;
const OZ: f64 = 100.1;
/// Wall frame (used only for the along-wall coordinate u and the river-ward coordinate d): x = u + XO, z = ZO - d.
const XO: f64 = 75.0;
const ZO: f64 = 45.0;

// Layers: footing y 0..9; terrace level y 10; open arcade y 11..15 (4 m bays + round heads); corridor roof deck y 16.
const FLOOR: i32 = GROUND_Y;
const DECK: i32 = 16;
/// u of the middle landing of the V of flights (OSM steps 544121478/479 meet at u 18.5).
const LANDING_U: f64 = 18.5;

const WALL: Block = QUARTZ_BRICKS;
const TRIM: Block = QUARTZ_BLOCK;
const CONE: Block = SMOOTH_QUARTZ;
const CONE_SLAB: Block = SMOOTH_QUARTZ_SLAB;
/// Footing courses under the terrace (below the slope they are mostly buried).
const FOOT: Block = SMOOTH_SANDSTONE;
const STEP: Block = POLISHED_ANDESITE;
const RAIL: Block = DIORITE_WALL;
const GLASS: Block = TINTED_GLASS;

/// Wall-frame point (continuous x, z) of ring metres: the ring turned back by the bearing (only for u, d and the zones).
fn frame(e: f64, s: f64) -> (f64, f64) {
    let (sn, cs) = TURN_DEG.to_radians().sin_cos();
    let (a, b) = (e - RING_C.0, s - RING_C.1);
    (cs * a + sn * b + XO, -sn * a + cs * b + ZO)
}

/// Ring metres of a wall-frame point (inverse of `frame`).
fn unframe(fx: f64, fz: f64) -> (f64, f64) {
    let (sn, cs) = TURN_DEG.to_radians().sin_cos();
    let (a, b) = (fx - XO, fz - ZO);
    (cs * a - sn * b + RING_C.0, sn * a + cs * b + RING_C.1)
}

/// Ring metres of a world cell centre.
fn ring_of(x: i32, z: i32) -> (f64, f64) {
    (f64::from(x) + 0.5 - OX, f64::from(z) + 0.5 - OZ)
}

fn in_poly(poly: &[(f64, f64)], x: f64, z: f64) -> bool {
    let mut inside = false;
    for i in 0..poly.len() - 1 {
        let ((x1, z1), (x2, z2)) = (poly[i], poly[i + 1]);
        if (z1 > z) != (z2 > z) && x < (x2 - x1) * (z - z1) / (z2 - z1) + x1 {
            inside = !inside;
        }
    }
    inside
}

/// Footprint cells of the OSM outline, rasterised in world cells.
fn footprint() -> HashSet<(i32, i32)> {
    let mut cells = HashSet::new();
    for z in 0..190 {
        for x in 0..130 {
            let (e, s) = ring_of(x, z);
            if in_poly(&RING, e, s) {
                cells.insert((x, z));
            }
        }
    }
    cells
}

/// Metres along the wall (u, south positive) and toward the river (d) of a world cell.
fn ud(x: i32, z: i32) -> (f64, f64) {
    let (e, s) = ring_of(x, z);
    let (fx, fz) = frame(e, s);
    (fx - XO, ZO - fz)
}

/// Whole metres one can walk from the cell toward the river (sign 1) or away from it (sign -1) before leaving the outline.
fn depth(x: i32, z: i32, sign: f64) -> i32 {
    let (sn, cs) = TURN_DEG.to_radians().sin_cos();
    let (e, s) = ring_of(x, z);
    (1..40)
        .take_while(|&t| {
            in_poly(
                &RING,
                e + sign * sn * f64::from(t),
                s - sign * cs * f64::from(t),
            )
        })
        .count() as i32
}

#[derive(Clone, Copy, PartialEq)]
enum Zone {
    /// Terrace west of the north wing leading to the stair tower.
    Spur,
    /// Base of the main tower.
    Keep,
    North,
    /// The V of flights and the low central parapet.
    Centre,
    South,
    Bastion,
}

fn zone(x: i32, z: i32) -> Zone {
    let (u, d) = ud(x, z);
    if u < -50.0 && d < -8.0 {
        Zone::Spur
    } else if u < -52.0 {
        Zone::Keep
    } else if u < -8.0 {
        Zone::North
    } else if u < 38.0 {
        Zone::Centre
    } else if u < 67.0 {
        Zone::South
    } else {
        Zone::Bastion
    }
}

/// Footing, terrace, covered corridors with their arcades, parapets.
fn body(g: &mut Grid, fp: &HashSet<(i32, i32)>) {
    let has = |x: i32, z: i32| fp.contains(&(x, z));
    for &(x, z) in fp {
        let zn = zone(x, z);
        let edge = !has(x - 1, z) || !has(x + 1, z) || !has(x, z - 1) || !has(x, z + 1);
        if zn == Zone::Centre {
            centre_cell(g, x, z, edge);
            continue;
        }
        let (k, j) = (depth(x, z, 1.0), depth(x, z, -1.0));
        // Footing: sandstone courses at the bottom, white limestone retaining wall above, carried down to the slope.
        for y in 0..FLOOR {
            g.set(x, y, z, b(if y < 3 { FOOT } else { WALL }));
        }
        g.set(x, FLOOR, z, b(WALL));
        match zn {
            Zone::Spur => {
                g.fill((x, x), (FLOOR + 1, FLOOR + 2), (z, z), b(WALL));
                if edge {
                    g.set(x, FLOOR + 3, z, Part::Joined(RAIL));
                }
            }
            Zone::Keep => {
                g.fill((x, x), (FLOOR + 1, DECK), (z, z), b(WALL));
                if edge {
                    g.set(x, DECK + 1, z, Part::Joined(RAIL));
                }
            }
            Zone::Bastion => {
                g.fill((x, x), (FLOOR + 1, FLOOR + 3), (z, z), b(WALL));
                g.set(x, FLOOR + 4, z, b(TRIM));
                if edge {
                    g.set(x, FLOOR + 5, z, Part::Joined(RAIL));
                }
            }
            _ => wing_cell(g, x, z, k, j),
        }
    }
}

/// One cell of a covered corridor. The river side is an open round-headed arcade 5 m tall: 3-wide bays between 1 m piers
/// (period 4 along the wall, counted in world rows because the wall runs within 10 degrees of north-south), a recessed dark back
/// wall, heads of upside-down quartz stairs with a quartz keystone row; solid walls with dark windows behind; roof deck at
/// y 16 with a balustrade.
fn wing_cell(g: &mut Grid, x: i32, z: i32, k: i32, j: i32) {
    let phase = z.rem_euclid(4);
    let pier = phase == 0;
    let (lo, hi) = (FLOOR + 1, DECK - 1);
    if k <= 2 {
        if k == 0 {
            if pier {
                g.fill((x, x), (lo, hi), (z, z), b(TRIM));
            } else {
                let head = match phase {
                    1 => hung(QUARTZ_STAIRS, Dir::N),
                    3 => hung(QUARTZ_STAIRS, Dir::S),
                    _ => b(TRIM),
                };
                g.set(x, hi, z, head);
            }
        } else {
            g.set(x, hi, z, b(WALL));
        }
    } else {
        g.fill((x, x), (lo, hi), (z, z), b(WALL));
        if k == 3 && !pier {
            // the dark back wall of the arcade, seen through the bays
            g.fill((x, x), (lo, hi - 1), (z, z), b(GLASS));
        } else if j == 0 && !pier {
            g.fill((x, x), (lo + 1, lo + 3), (z, z), b(GLASS));
        }
    }
    g.set(x, DECK, z, b(if k == 0 { TRIM } else { WALL }));
    if k == 0 || j == 0 {
        g.set(x, DECK + 1, z, Part::Joined(RAIL));
    }
}

/// Central strip: the 3 m wide V of Schulek flights between the wings, standing on its own footing. The walk surface climbs from
/// the middle landing (block y 12) to the wing decks in steps of full blocks and half slabs, with a low balustrade
/// on both edges; the main flight leaves the landing toward the river.
fn centre_cell(g: &mut Grid, x: i32, z: i32, edge: bool) {
    for y in 0..FLOOR {
        g.set(x, y, z, b(if y < 3 { FOOT } else { WALL }));
    }
    let (u, _) = ud(x, z);
    let n = ((u - LANDING_U).abs() / 4.5) as i32;
    let top = FLOOR + 2 + n / 2;
    g.fill((x, x), (FLOOR, top - 1), (z, z), b(WALL));
    g.set(
        x,
        top,
        z,
        if n % 2 == 0 {
            b(STEP)
        } else {
            Part::Slab(POLISHED_ANDESITE_SLAB, false)
        },
    );
    if edge {
        g.set(
            x,
            top + 1,
            z,
            if z % 4 == 0 {
                b(TRIM)
            } else {
                Part::Joined(RAIL)
            },
        );
    }
}

/// The wide main flight going down the slope from the middle landing toward the river (draped on its own ground).
fn main_flight(g: &mut Grid) {
    for z in 0..190 {
        for x in 0..130 {
            let (e, s) = ring_of(x, z);
            let (fx, fz) = frame(e, s);
            let (fx, fz) = (fx.floor() as i32, fz.floor() as i32);
            if !(90..=96).contains(&fx) || !(33..=50).contains(&fz) {
                continue;
            }
            let s = 50 - fz;
            let edge = fx == 90 || fx == 96;
            let tread = if s % 2 == 0 {
                b(STEP)
            } else {
                Part::Slab(POLISHED_ANDESITE_SLAB, false)
            };
            g.set(x, FLOOR, z, if edge { b(WALL) } else { tread });
            if edge {
                g.set(
                    x,
                    FLOOR + 1,
                    z,
                    if s % 4 == 0 {
                        b(TRIM)
                    } else {
                        Part::Joined(RAIL)
                    },
                );
            }
        }
    }
}

/// World cell position of a wall-frame point.
fn world(fx: f64, fz: f64) -> (f64, f64) {
    let (e, s) = unframe(fx, fz);
    (e + OX, s + OZ)
}

/// A cone-capped round turret on the deck, a solid of revolution drawn straight into the world grid: plinth, plain base,
/// an arcaded stage (tinted windows between quartz piers), a cornice, then a smooth one-tone cone (full blocks with slab
/// treads, each ring one cell in) with a 1-cell tip and a 1-block finial.
fn turret(
    t: &mut Grid,
    centre: (f64, f64),
    r: f64,
    base: i32,
    (shaft, cone, sectors): (i32, i32, i32),
) {
    let (cx, cz) = (centre.0.floor() + 0.5, centre.1.floor() + 0.5);
    let reach = (r + 2.0).ceil() as i32;
    let (ix, iz) = (cx.floor() as i32, cz.floor() as i32);
    for dz in -reach..=reach {
        for dx in -reach..=reach {
            let (x, z) = (ix + dx, iz + dz);
            let (ox, oz) = (f64::from(x) + 0.5 - cx, f64::from(z) + 0.5 - cz);
            let dist = ox.hypot(oz);
            let window = {
                let a = oz.atan2(ox) + std::f64::consts::PI;
                let w = std::f64::consts::TAU / f64::from(sectors);
                ((a / w).fract() - 0.5).abs() < 0.2
            };
            for rel in 0..shaft {
                let stage = rel >= 4 && rel < shaft - 2 && dist > r - 1.2;
                let block = if rel == 0 && dist <= r + 0.6 || rel == shaft - 1 && dist <= r + 1.0 {
                    Some(b(TRIM))
                } else if dist <= r {
                    Some(if stage && window && (5..shaft - 3).contains(&rel) {
                        b(GLASS)
                    } else if stage && !window {
                        b(TRIM)
                    } else {
                        b(WALL)
                    })
                } else {
                    None
                };
                if let Some(p) = block {
                    t.set(x, base + rel, z, p);
                }
            }
            // Cone: height of the surface of revolution in half blocks, whole blocks plus a slab tread.
            let half = (2.0 * f64::from(cone) * (1.0 - dist / (r + 0.5))).floor() as i32;
            if dist <= r + 0.5 && half > 0 {
                let full = half / 2;
                for i in 0..full {
                    t.set(x, base + shaft + i, z, b(CONE));
                }
                if half % 2 == 1 {
                    t.set(x, base + shaft + full, z, Part::Slab(CONE_SLAB, false));
                }
            }
            if dist < 0.6 {
                t.set(x, base + shaft + cone, z, Part::Joined(RAIL));
            }
        }
    }
}

pub fn build() -> PalettizedSchematic {
    let fp = footprint();
    let mut t = Grid::default();
    body(&mut t, &fp);
    main_flight(&mut t);
    // (u, d, radius, base layer, (shaft, cone, sectors)): the main tower at the north end on the keep, the stair tower at the
    // tip of the spur, two small turrets on the north wing and three along the south wing.
    let towers = [
        (-60.5, 0.5, 3.5, DECK + 1, (14, 9, 8)),
        (-58.0, -31.5, 2.5, FLOOR + 3, (10, 7, 6)),
        (-42.0, 0.0, 2.5, DECK + 1, (9, 8, 6)),
        (-24.0, -0.5, 2.5, DECK + 1, (9, 8, 6)),
        (47.0, 10.0, 2.5, DECK + 1, (9, 8, 6)),
        (56.0, 14.2, 2.5, DECK + 1, (9, 8, 6)),
        (65.0, 18.2, 2.5, DECK + 1, (9, 8, 6)),
    ];
    for (u, d, r, base, shape) in towers {
        turret(&mut t, world(u + XO, ZO - d), r, base, shape);
    }
    finish(&t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pin_lands_on_the_anchor() {
        assert!((PIN.0 + OX - ANCHOR_X).abs() < 1e-6 && (PIN.1 + OZ - ANCHOR_Z).abs() < 1e-6);
    }
}
