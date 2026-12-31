//! Prejmer fortified church (Prejmer / Tartlau, Q16745669) at one block per metre, x east, y up, z south.
//!
//! The largest fortified church of south-east Europe (Teutonic Knights, 1211-18, UNESCO 1999): an oval
//! ring wall about 83 x 78 m and 12 m high with four levels of rooms behind it, two round flanking
//! towers, the long vaulted gate passage with its barbican in the south, and inside the Greek-cross
//! church with its octagonal bell tower over the crossing. Sources: en/ro Wikipedia, OSM church way
//! 266834556 and the ring / tower / gate ways listed in `OSM_IDS`. Church, tower and gate heights are
//! estimates (no source gives them).
//!
//! Every shape is sampled onto the world grid by frame coordinates (north up, metres from the church
//! centroid) turned by 7.6 degrees, so the ring and the cone roofs are not resampled twice. The
//! courtyard stays empty (no moat, no lawn).

use super::kit::*;
use std::f64::consts::{PI, TAU};

/// Church centroid (OSM way 266834556).
pub const LAT: f64 = 45.7220085;
pub const LON: f64 = 25.7737642;
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 1093771745),
    ("way", 1093771744),
    ("way", 1093771743),
    ("way", 1093771748),
    ("way", 1093771749),
    ("way", 1093771750),
    ("way", 1093771751),
    ("way", 1093771752),
    ("way", 1093771746),
    ("way", 1093771747),
    ("way", 1093771733),
    ("way", 1093771734),
    ("way", 1093771735),
    ("way", 1093771736),
    ("way", 1093771737),
    ("way", 1093771738),
    ("way", 1093771739),
    ("way", 1093771740),
    ("way", 1093771741),
    ("way", 1093771742),
    ("way", 266837723),
    ("way", 266834579),
    ("way", 266834581),
    ("way", 266834580),
];
pub const ANCHOR_X: f64 = 60.0;
pub const ANCHOR_Z: f64 = 50.0;
/// Layer 0 is a stone footing, layer 1 the courtyard level.
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 1;
pub const SUPPRESS_HALF_X: f64 = 48.0;
pub const SUPPRESS_HALF_Z: f64 = 85.0;
pub const REACH_M: i32 = 80;
pub const HEIGHT: i32 = 34;

/// The church axes run this many degrees east toward south of the map axes; ring, gate and round
/// towers are given in map (north-up) metres, the church in its own axis-aligned frame.
const TURN_DEG: f64 = 7.6;
const G: i32 = GROUND_Y;

/// Outer and inner oval of the ring wall: centre and radii (m), from the OSM outline (82 x 78 m outside).
const OUTER: ((f64, f64), (f64, f64)) = ((1.0, 2.0), (41.5, 39.0));
const INNER: ((f64, f64), (f64, f64)) = ((0.0, -0.5), (28.5, 27.5));
/// Crossing centre of the church and the arm half width; arm tips west, east, north, south.
const CROSS: (f64, f64) = (1.2, -0.3);
const AW: f64 = 4.8;
const TIPS: (f64, f64, f64, f64) = (-20.0, 15.9, -14.0, 15.8);
/// Round towers: centre, radius, height of the wall, height of the cone.
const TOWERS: [((f64, f64), f64, i32, i32); 2] =
    [((-22.0, -30.0), 4.0, 16, 5), ((-45.0, 19.0), 6.0, 18, 6)];
/// Gate passage (north-up metres): lateral range, runs south from inside the ring through the gate house.
const TUNNEL_U: (f64, f64) = (-13.5, -9.5);
/// Gate house, passage block, barbican and outer rooms south of the ring (OSM ways 1093771733-42,
/// north-up metres from the church centroid) with their assumed heights (m).
const GATE: [(&[(f64, f64)], i32); 10] = [
    (
        &[
            (-15.0, 35.2),
            (-21.0, 56.5),
            (-18.3, 58.4),
            (-16.3, 58.5),
            (-7.6, 59.1),
            (-3.2, 40.3),
            (-2.7, 38.3),
            (-5.1, 37.9),
            (-8.5, 37.3),
            (-10.1, 36.8),
        ],
        9,
    ),
    (
        &[
            (-16.3, 58.5),
            (-15.2, 70.6),
            (-8.6, 79.4),
            (-7.6, 78.5),
            (-6.7, 76.9),
            (-6.3, 70.6),
            (-6.8, 66.7),
            (-7.6, 59.1),
        ],
        8,
    ),
    (
        &[
            (-23.1, 71.7),
            (-25.4, 80.7),
            (-12.7, 80.8),
            (-10.5, 80.8),
            (-8.6, 79.4),
            (-15.2, 70.6),
        ],
        7,
    ),
    (
        &[(-27.8, 68.3), (-31.9, 77.6), (-25.4, 80.7), (-23.1, 71.7)],
        7,
    ),
    (
        &[
            (-21.0, 56.5),
            (-23.1, 56.1),
            (-23.5, 60.0),
            (-29.8, 60.3),
            (-34.1, 64.0),
            (-29.2, 67.0),
            (-18.3, 58.4),
        ],
        7,
    ),
    (
        &[
            (-26.3, 51.9),
            (-32.5, 56.5),
            (-29.8, 60.3),
            (-23.5, 60.0),
            (-23.1, 56.1),
        ],
        7,
    ),
    (
        &[
            (-46.2, 24.8),
            (-47.1, 24.5),
            (-46.6, 28.9),
            (-43.9, 62.5),
            (-37.8, 63.6),
            (-35.5, 63.9),
            (-38.2, 28.7),
            (-43.0, 29.1),
            (-43.4, 24.6),
            (-44.8, 24.8),
        ],
        7,
    ),
    (
        &[
            (-43.9, 62.5),
            (-46.5, 67.6),
            (-39.9, 78.2),
            (-35.8, 74.6),
            (-39.6, 68.7),
            (-37.8, 63.6),
        ],
        7,
    ),
    (
        &[
            (-34.1, 64.0),
            (-35.5, 63.9),
            (-37.8, 63.6),
            (-39.6, 68.7),
            (-35.8, 74.6),
            (-31.9, 77.6),
            (-27.8, 68.3),
            (-29.2, 67.0),
        ],
        7,
    ),
    (
        &[
            (-35.8, 74.6),
            (-39.9, 78.2),
            (-48.4, 89.1),
            (-43.1, 93.1),
            (-36.4, 83.8),
            (-31.9, 77.6),
        ],
        7,
    ),
];

const WALL: Block = SMOOTH_SANDSTONE;
const FOOT: Block = STONE_BRICKS;
const TILE: Block = BRICK;
const TILE_SLAB: Block = BRICK_SLAB;
const TIMBER: Block = DARK_OAK_PLANKS;
const GLASSY: Block = TINTED_GLASS;

struct Fr {
    c: f64,
    s: f64,
}

impl Fr {
    fn new() -> Fr {
        let (s, c) = TURN_DEG.to_radians().sin_cos();
        Fr { c, s }
    }

    fn frame(&self, x: i32, z: i32) -> (f64, f64) {
        let (dx, dz) = (f64::from(x) + 0.5 - ANCHOR_X, f64::from(z) + 0.5 - ANCHOR_Z);
        (self.c * dx + self.s * dz, -self.s * dx + self.c * dz)
    }
}

fn oval(o: ((f64, f64), (f64, f64)), u: f64, v: f64) -> f64 {
    (((u - o.0 .0) / o.1 .0).powi(2) + ((v - o.0 .1) / o.1 .1).powi(2)).sqrt()
}

/// A solid stack of `WALL` from the footing up to height `h` metres (half metres allowed) with a roof
/// tile on top when `tile` (a slab on a half metre), else a plain top.
fn stack(g: &mut Grid, x: i32, z: i32, h: f64, tile: bool) {
    let h2 = (h * 2.0).round() as i32;
    let full = h2 / 2;
    g.set(x, 0, z, b(FOOT));
    for y in G..G + full {
        g.set(x, y, z, b(if y < G + 2 { FOOT } else { WALL }));
    }
    if tile {
        if h2 % 2 == 1 {
            g.set(x, G + full, z, Part::Slab(TILE_SLAB, false));
        } else if full > 0 {
            g.set(x, G + full - 1, z, b(TILE));
        }
    } else if h2 % 2 == 1 {
        g.set(x, G + full, z, Part::Slab(CUT_SANDSTONE_SLAB, false));
    }
}

/// Ring wall with its room band: outer wall 4 m thick with merlons and slits, a red pent roof over
/// the rooms sloping to the courtyard, timber gallery lines and dark openings on the inner face.
fn ring(g: &mut Grid, x: i32, z: i32, u: f64, v: f64) {
    let (ro, ri) = (oval(OUTER, u, v), oval(INNER, u, v));
    if ro > 1.0 || ri <= 1.0 {
        return;
    }
    let (d_out, d_in) = ((1.0 - ro) * 40.0, (ri - 1.0) * 28.0);
    let theta = (v - OUTER.0 .1).atan2(u - OUTER.0 .0).rem_euclid(TAU);
    if d_out < 4.0 {
        stack(g, x, z, 12.0, false);
        if d_out < 1.4 {
            if ((theta / TAU * 84.0) as i32) % 2 == 0 {
                g.set(x, G + 12, z, b(WALL));
            }
            if (theta / TAU * 42.0).fract() < 0.2 {
                for y in G + 6..=G + 7 {
                    g.set(x, y, z, b(GLASSY));
                }
            }
        }
        return;
    }
    let h = 12.0 - 3.0 * ((d_out - 4.0) / 9.0).clamp(0.0, 1.0);
    stack(g, x, z, h, true);
    if d_in < 1.3 {
        // courtyard face: four timber gallery lines and dark openings every 4 m
        let sector = (theta / TAU * 64.0) as i32;
        for m in [2, 5, 8] {
            g.set(x, G + m, z, b(TIMBER));
            if sector % 2 == 0 && m < 8 {
                g.set(x, G + m + 1, z, b(GLASSY));
            }
        }
    }
}

/// Church: a stack of walls and roofs per arm, buttresses, windows and the two chapels.
fn church(g: &mut Grid, x: i32, z: i32, u: f64, v: f64) {
    let (du, dv) = (u - CROSS.0, v - CROSS.1);
    // arm: lateral distance from its axis, distance from the crossing, tip distance
    let arm = if du.abs() <= AW && dv.abs() <= AW {
        Some((du.abs().max(dv.abs()) * 0.9, 99.0, 0))
    } else if dv.abs() <= AW && du < -AW && u >= TIPS.0 {
        Some((dv.abs(), u - TIPS.0, 1))
    } else if dv.abs() <= AW && du > AW && u <= TIPS.1 {
        Some((dv.abs(), TIPS.1 - u, 2))
    } else if du.abs() <= AW && dv < -AW && v >= TIPS.2 {
        Some((du.abs(), v - TIPS.2, 3))
    } else if du.abs() <= AW && dv > AW && v <= TIPS.3 {
        Some((du.abs(), TIPS.3 - v, 4))
    } else {
        None
    };
    if let Some((lat, tip, kind)) = arm {
        // gable roof: eaves 9 m at the walls, ridge 16 m on the axis; the tip is a cream gable wall
        let h = 9.0 + 7.0 * (1.0 - lat / AW);
        stack(g, x, z, h, tip >= 1.0);
        if kind > 0 && lat > AW - 1.0 {
            let along = if kind <= 2 { u } else { v };
            if (along.floor() as i32).rem_euclid(4) == 1 {
                for y in G + 3..=G + 7 {
                    g.set(x, y, z, b(GLASSY));
                }
            }
        }
        return;
    }
    // buttresses against the arm walls, one in five metres
    let west_east = dv.abs() > AW
        && dv.abs() <= AW + 1.0
        && ((du < -AW && u >= TIPS.0) || (du > AW && u <= TIPS.1));
    let north_south = du.abs() > AW
        && du.abs() <= AW + 1.0
        && ((dv < -AW && v >= TIPS.2) || (dv > AW && v <= TIPS.3));
    if (west_east && (u.floor() as i32).rem_euclid(5) == 2)
        || (north_south && (v.floor() as i32).rem_euclid(5) == 2)
    {
        stack(g, x, z, 7.0, false);
        return;
    }
    // two low chapels beside the choir
    if (8.0..=13.5).contains(&u) && ((-8.8..-5.1).contains(&v) || (4.5..8.2).contains(&v)) {
        stack(g, x, z, 4.0, false);
        g.set(x, G + 3, z, Part::Slab(TILE_SLAB, false));
    }
}

/// Octagonal bell tower over the crossing and its tall pointed tile roof (est. 33 m).
fn tower(g: &mut Grid, x: i32, z: i32, u: f64, v: f64) {
    let (du, dv) = (u - CROSS.0, v - CROSS.1);
    let (mut best, mut face, mut lat) = (f64::MIN, 0usize, 0.0);
    for k in 0..8 {
        let a = k as f64 * PI / 4.0;
        let d = du * a.cos() + dv * a.sin();
        if d > best {
            (best, face, lat) = (d, k, -du * a.sin() + dv * a.cos());
        }
    }
    if best > 3.5 {
        return;
    }
    for m in 9..=26 {
        let open = (22..=25).contains(&m) && face % 2 == 0 && lat.abs() < 1.0 && best > 2.0;
        g.set(
            x,
            G + m,
            z,
            b(if open {
                GLASSY
            } else if m == 26 {
                FOOT
            } else {
                WALL
            }),
        );
    }
    for k in 0..7 {
        let apothem = 4.0 * (1.0 - f64::from(k) / 7.0);
        if best <= apothem.max(0.6) {
            g.set(x, G + 27 + k, z, b(TILE));
        }
    }
}

/// Round flanking towers with conical red roofs.
fn towers(g: &mut Grid, x: i32, z: i32, u: f64, v: f64) {
    for &(c, r, h, ch) in &TOWERS {
        let d = (u - c.0).hypot(v - c.1);
        if d <= r {
            stack(g, x, z, f64::from(h), false);
            if d > r - 1.2
                && ((v - c.1).atan2(u - c.0).rem_euclid(TAU) / TAU * 16.0) as i32 % 2 == 0
            {
                g.set(x, G + h, z, b(WALL));
            }
        }
        for k in 0..ch {
            let rr = (r + 0.8) * (1.0 - f64::from(k) / f64::from(ch));
            if d <= rr.max(0.75) {
                g.set(x, G + h + 1 + k, z, b(TILE));
            }
        }
    }
}

/// Point in polygon.
fn inside(p: &[(f64, f64)], u: f64, v: f64) -> bool {
    let mut ins = false;
    for i in 0..p.len() {
        let ((x1, z1), (x2, z2)) = (p[i], p[(i + 1) % p.len()]);
        if (z1 > v) != (z2 > v) && u < (x2 - x1) * (v - z1) / (z2 - z1) + x1 {
            ins = !ins;
        }
    }
    ins
}

/// Gate house, passage block, barbican and outer rooms: flat stone blocks with red tile caps; the gate
/// house carries a smaller second wall over the passage. The passage is carved by `tunnel`.
fn gate(g: &mut Grid, x: i32, z: i32, u: f64, v: f64) {
    for (k, &(p, h)) in GATE.iter().enumerate() {
        if inside(p, u, v) {
            stack(g, x, z, f64::from(h), false);
            if k == 0 && (-15.0..-8.0).contains(&u) && (44.0..56.0).contains(&v) {
                for y in G + h..G + h + 3 {
                    g.set(x, y, z, b(WALL));
                }
            }
            g.set(x, G + h - 1, z, b(TILE));
            return;
        }
    }
}

fn tunnel(g: &mut Grid, x: i32, z: i32, u: f64, v: f64) {
    if !(20.0..=82.0).contains(&v) || u < TUNNEL_U.0 || u >= TUNNEL_U.1 {
        return;
    }
    let narrow = u >= TUNNEL_U.0 + 1.0 && u < TUNNEL_U.1 - 1.0;
    for y in G + 1..=G + 5 {
        if y <= G + 4 || narrow {
            g.clear(x, y, z);
        }
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    let fr = Fr::new();
    // (cell, north-up metres from the anchor, church-aligned frame metres)
    let cells: Vec<_> = (0..=125)
        .flat_map(|x| (0..=150).map(move |z| (x, z)))
        .map(|(x, z)| {
            (
                x,
                z,
                (f64::from(x) + 0.5 - ANCHOR_X, f64::from(z) + 0.5 - ANCHOR_Z),
                fr.frame(x, z),
            )
        })
        .filter(|&(_, _, (n, m), _)| n > -52.0 && n < 47.0 && m > -42.0 && m < 95.0)
        .collect();
    for &(x, z, (n, m), (u, v)) in &cells {
        ring(&mut g, x, z, n, m);
        gate(&mut g, x, z, n, m);
        towers(&mut g, x, z, n, m);
        church(&mut g, x, z, u, v);
    }
    for &(x, z, (n, m), (u, v)) in &cells {
        tower(&mut g, x, z, u, v);
        tunnel(&mut g, x, z, n, m);
    }
    finish(&g)
}
