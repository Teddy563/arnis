//! Cazinoul din Constanta (Constanta Casino, Q12723726) at one block per metre, x east, y up, z south.
//!
//! The Art Nouveau casino on the Black Sea promenade (Daniel Renard, built 1905-1910, opened
//! 15 August 1910, "the white casino"): a long white main hall with tall windows under a hipped
//! copper roof with a glazed skylight, a rounded sea-facing front with one great arched window under
//! a shell-shaped demi-rosette, flanked by two slender corner towers with small copper caps, and lower stepped wings toward the south-west terrace end.
//!
//! Sources: Wikipedia (Constanta Casino / Cazinoul din Constanta: Renard, Art Nouveau with a shell-like
//! demi-rosette motif, 1910, S+P+1E+M, seaside terrace), Wikidata Q12723726, OSM way 24786437
//! (1557 m2 outline, `wikidata=Q12723726`, 55 x 33 m in its own axes). No public source gives
//! heights: eaves 9 m, great front 12 m, turret bodies 13 m, slender cap tops near 22 m, roof deck
//! 15 m and skylight 18 m are estimates from photographs (no central dome: a hipped roof with a skylight).
//!
//! OSM outline: long axis -29.5 degrees (150.5, east toward south); the outline's flat 14 m front at
//! its north-east end faces the sea, its two rounded corners carry the turrets, the stepped
//! south-west end is the lower terrace wing. The model is built square in the outline frame (long
//! axis along +x, front toward +x) with the outline centroid at `PIVOT`, then turned by
//! `kit::turn`. Every cell stays on the mapped outline, so the promenade ring around the building
//! is untouched.

use super::kit::*;
use std::collections::{HashMap, HashSet};
use std::f64::consts::TAU;

/// Point on the ground the model anchor is pinned to (centroid of the OSM outline).
pub const LAT: f64 = 44.170492216;
pub const LON: f64 = 28.663504074;
/// OSM elements the model replaces besides those tagged `wikidata=Q12723726`.
pub const OSM_IDS: &[(&str, u64)] = &[];
/// Model XZ that lands on (`LAT`, `LON`): the centroid after the turn.
pub const ANCHOR_X: f64 = 30.0;
pub const ANCHOR_Z: f64 = 26.0;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 2;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 29.0;
pub const SUPPRESS_HALF_Z: f64 = 25.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 31;
pub const HEIGHT: i32 = 27;

/// Clockwise turn (degrees, east toward south) of the square model onto the outline's long axis.
const TURN_DEG: f64 = -29.5;
/// Outline centroid in the square frame (cell corner coordinates).
const PIVOT: (f64, f64) = (30.0, 17.5);

const G: i32 = GROUND_Y;

/// OSM outline in the square frame, metres from the centroid (u along the long axis, v toward the back).
const OUTLINE: [(f64, f64); 23] = [
    (24.1, 9.2),
    (26.1, 5.5),
    (26.6, -8.4),
    (24.5, -8.5),
    (25.3, -10.2),
    (25.3, -12.3),
    (24.3, -14.1),
    (22.4, -15.6),
    (19.4, -15.9),
    (17.2, -14.8),
    (-22.0, -15.8),
    (-22.5, -8.2),
    (-28.4, -8.5),
    (-28.1, 6.0),
    (-23.6, 5.9),
    (-23.6, 11.1),
    (-16.6, 11.0),
    (-16.6, 16.7),
    (15.8, 16.4),
    (18.0, 14.2),
    (20.9, 13.9),
    (22.7, 12.7),
    (23.6, 11.1),
];

/// Turret circles (u, v, radius) on the two front corners, metres from the centroid.
const TURRETS: [(f64, f64, f64); 2] = [(20.6, -11.4, 4.6), (20.2, 9.0, 4.6)];
/// Great front: face at u = 26.4, window axis v and half width (m).
const FRONT_V: f64 = -1.9;
const FRONT_HALF: f64 = 3.5;
/// Roof skylight centre (u, v) from the centroid and half extents along u and v.
const SKY_C: (f64, f64) = (2.0, 0.0);
const SKY_HALF: (f64, f64) = (6.0, 2.5);
/// Slender tower tops: drum radius and cap radius (m).
const DRUM_R: f64 = 3.1;
const CAP_R: f64 = 2.8;

/// Cell (i, j) centre in metres from the outline centroid.
fn centred(i: i32, j: i32) -> (f64, f64) {
    (f64::from(i) + 0.5 - PIVOT.0, f64::from(j) + 0.5 - PIVOT.1)
}

fn inside_outline(u: f64, v: f64) -> bool {
    let mut inside = false;
    for k in 0..OUTLINE.len() {
        let (a, b) = (OUTLINE[k], OUTLINE[(k + 1) % OUTLINE.len()]);
        if (a.1 > v) != (b.1 > v) && u < a.0 + (v - a.1) / (b.1 - a.1) * (b.0 - a.0) {
            inside = !inside;
        }
    }
    inside
}

/// One volume of the building: its cells, wall height, window rows and roof pitch limit.
struct Mass {
    cells: HashSet<(i32, i32)>,
    /// Layers of wall (h 0..wall), the top one a cornice.
    wall: i32,
    /// Window rows (h from, h to), both inclusive.
    rows: &'static [(i32, i32)],
    /// Highest hip-roof step above the eaves.
    pitch: i32,
}

fn mass(
    wall: i32,
    rows: &'static [(i32, i32)],
    pitch: i32,
    keep: impl Fn(f64, f64) -> bool,
) -> Mass {
    let mut cells = HashSet::new();
    for j in 0..40 {
        for i in 0..62 {
            let (u, v) = centred(i, j);
            if inside_outline(u, v) && keep(u, v) {
                cells.insert((i, j));
            }
        }
    }
    Mass {
        cells,
        wall,
        rows,
        pitch,
    }
}

fn in_circle(c: (f64, f64, f64), u: f64, v: f64) -> bool {
    (u - c.0).hypot(v - c.1) <= c.2
}

/// Index of the sea front mass in `masses()`; the turrets follow it.
const FRONT: usize = 3;

fn masses() -> Vec<Mass> {
    let mut m = vec![
        // main hall
        mass(10, &[(2, 5), (7, 8)], 4, |u, _| (-9.0..=17.5).contains(&u)),
        // west wing and the low terrace end
        mass(6, &[(2, 4)], 2, |u, _| (-22.7..-9.0).contains(&u)),
        mass(5, &[(2, 3)], 1, |u, _| u < -22.7),
        // rounded sea front
        mass(12, &[(2, 5), (7, 9)], 2, |u, v| {
            u >= 14.0 && (-9.2..=5.4).contains(&v)
        }),
    ];
    for t in TURRETS {
        m.push(mass(13, &[(3, 5), (7, 9)], 0, move |u, v| {
            in_circle(t, u, v)
        }));
    }
    m
}

fn put(g: &mut Grid, i: i32, h: i32, j: i32, p: Part) {
    g.set(i, h + G, j, p);
}

/// The directions in which a cell has an empty neighbour (its outer faces).
fn exposed_dirs(covered: &HashSet<(i32, i32)>, i: i32, j: i32) -> Vec<Dir> {
    Dir::ALL
        .into_iter()
        .filter(|d| {
            let (dx, dz) = d.step();
            !covered.contains(&(i + dx, j + dz))
        })
        .collect()
}

/// Plain white wall block (one main material; trims and the socle are the only contrast).
fn wall_block() -> Part {
    b(CALCITE)
}

/// Plinth under the whole footprint: two dug-in courses and the ground floor.
fn plinth(g: &mut Grid, outline: &HashSet<(i32, i32)>) {
    for &(i, j) in outline {
        for y in 0..G {
            g.set(i, y, j, b(STONE_BRICKS));
        }
        put(g, i, 0, j, b(SMOOTH_STONE));
    }
}

/// Walls, windows and string courses of one mass; returns its exposed skin cells.
fn walls(g: &mut Grid, ms: &Mass, all: &[Mass], front_arch: bool) -> Vec<(i32, i32)> {
    // covered by a mass at least as tall: the wall there is not seen
    let mut covered: HashSet<(i32, i32)> = HashSet::new();
    let mut touching: HashSet<(i32, i32)> = HashSet::new();
    for o in all {
        if o.wall >= ms.wall {
            covered.extend(o.cells.iter().copied());
        }
        touching.extend(o.cells.iter().copied());
    }
    let skin: Vec<(i32, i32)> = ms
        .cells
        .iter()
        .copied()
        .filter(|&(i, j)| !exposed_dirs(&covered, i, j).is_empty())
        .collect();
    let skin_set: HashSet<(i32, i32)> = skin.iter().copied().collect();
    let h_top = ms.wall;
    for &(i, j) in &ms.cells {
        let is_skin = skin_set.contains(&(i, j));
        let second = !is_skin
            && Dir::ALL.iter().any(|d| {
                let (dx, dz) = d.step();
                skin_set.contains(&(i + dx, j + dz))
            });
        if !is_skin && !second {
            continue;
        }
        for h in 1..h_top {
            let p = if h == h_top - 1 {
                b(SMOOTH_SANDSTONE)
            } else if h == 1 {
                b(POLISHED_ANDESITE)
            } else {
                wall_block()
            };
            put(g, i, h, j, p);
        }
    }
    // piers and windows on the straight faces
    for &(i, j) in &skin {
        let ds = exposed_dirs(&covered, i, j);
        if ds.len() != 1 {
            // corner or round face: pilasters between flush glazed slits
            if (i + j).rem_euclid(3) == 0 {
                for h in 2..h_top - 1 {
                    put(g, i, h, j, b(QUARTZ_PILLAR));
                }
            } else {
                for &(h0, h1) in ms.rows.iter().filter(|r| r.1 < h_top - 1) {
                    for h in h0..=h1 {
                        put(g, i, h, j, b(BLACK_STAINED_GLASS));
                    }
                }
            }
            continue;
        }
        let d = ds[0];
        let (dx, dz) = d.step();
        let along = if dx == 0 { i } else { j };
        if along.rem_euclid(4) == 0 {
            for h in 2..h_top - 1 {
                put(g, i, h, j, b(QUARTZ_PILLAR));
            }
            continue;
        }
        // no windows where a lower mass leans against this wall
        let leaning = Dir::ALL.iter().any(|e| {
            let (ex, ez) = e.step();
            let n = (i + ex, j + ez);
            !ms.cells.contains(&n) && touching.contains(&n)
        });
        if leaning {
            continue;
        }
        let inner = (i - dx, j - dz);
        for &(h0, h1) in ms.rows {
            if h1 >= h_top - 1 {
                continue;
            }
            for h in h0..=h1 {
                if front_arch
                    && d == Dir::E
                    && centred(i, j).0 > 24.5
                    && arch_dist(centred(i, j).1, h) <= 2.6
                {
                    continue;
                }
                g.clear(i, h + G, j);
                put(g, inner.0, h, inner.1, b(BLACK_STAINED_GLASS));
            }
            put(g, i, h1 + 1, j, b(SMOOTH_SANDSTONE));
            put(g, i, h0 - 1, j, Part::Slab(SMOOTH_QUARTZ_SLAB, true));
        }
    }
    skin
}

/// Spring height (h) of the great window's round arch.
const SPRING: f64 = 5.5;
/// Outer radius of the shell fan around the arch.
const FAN_R: f64 = 5.6;
/// Rays of the shell fan.
const RAYS: f64 = 6.0;

/// Distance outside the arched opening (<= 0 inside) of the great window, for (v, h).
fn arch_dist(v: f64, h: i32) -> f64 {
    let dv = (v - FRONT_V).abs();
    let hh = f64::from(h) + 0.5;
    let d = if hh <= SPRING {
        dv - FRONT_HALF
    } else {
        dv.hypot(hh - SPRING) - FRONT_HALF
    };
    if hh < 2.0 {
        d.max(2.0 - hh)
    } else {
        d
    }
}

/// The great arched window: dark glass set back, mullions, jambs, and above the arch the
/// shell-shaped demi-rosette: a fan of rays, alternate rays white and cream, closed by a rim and keystone.
fn front_window(g: &mut Grid, skin: &[(i32, i32)]) {
    for &(i, j) in skin {
        let (u, v) = centred(i, j);
        if u < 24.5 || (v - FRONT_V).abs() > FRONT_HALF + 2.6 {
            continue;
        }
        for h in 1..11 {
            let d = arch_dist(v, h);
            let hh = f64::from(h) + 0.5;
            if d <= 0.0 && h >= 2 {
                g.clear(i, h + G, j);
                put(g, i - 1, h, j, b(BLACK_STAINED_GLASS));
                let k = (v - FRONT_V).round() as i32;
                if (k.abs() == 1 && hh < SPRING + 2.5) || h == 4 {
                    put(g, i, h, j, Part::Joined(IRON_BARS));
                }
            } else if hh > SPRING && h >= 2 {
                // shell fan: rays radiate from the arch centre
                let (dx, dy) = (v - FRONT_V, hh - SPRING);
                let r = dx.hypot(dy);
                if r <= FAN_R {
                    let ang = dy.atan2(dx).rem_euclid(std::f64::consts::PI);
                    let ray = (ang / std::f64::consts::PI * RAYS).floor() as i32;
                    if r > FAN_R - 0.9 {
                        put(g, i, h, j, b(SMOOTH_SANDSTONE));
                    } else if ray % 2 == 0 {
                        put(g, i, h, j, b(CHISELED_QUARTZ_BLOCK));
                    } else {
                        put(g, i, h, j, b(SMOOTH_SANDSTONE));
                    }
                }
            } else if d <= 1.0 && h >= 2 {
                put(g, i, h, j, b(SMOOTH_SANDSTONE));
            }
        }
        if (v - FRONT_V).abs() < 0.6 {
            put(g, i, 10, j, b(SMOOTH_SANDSTONE));
        }
    }
}

/// Distance from each cell of `ms` to the nearest exposed wall, in cells.
fn depths(ms: &Mass, skin: &[(i32, i32)]) -> HashMap<(i32, i32), f64> {
    ms.cells
        .iter()
        .map(|&(i, j)| {
            let d = skin
                .iter()
                .map(|&(a, c)| f64::from(i - a).hypot(f64::from(j - c)))
                .fold(f64::MAX, f64::min);
            ((i, j), d + 0.5)
        })
        .collect()
}

/// Hipped roof of copper: rises half a block per cell inward from the eaves up to `pitch` blocks,
/// then a flat deck. Full blocks and bottom slabs only (no stairs, so a turn leaves it clean).
fn roof(g: &mut Grid, ms: &Mass, skin: &[(i32, i32)]) {
    let half: HashMap<(i32, i32), i32> = depths(ms, skin)
        .into_iter()
        .map(|(c, v)| (c, ((v - 0.6).floor() as i32).clamp(0, 2 * ms.pitch) + 1))
        .collect();
    for (&(i, j), &hs) in &half {
        for k in 0..hs / 2 {
            put(g, i, ms.wall + k, j, b(WAXED_OXIDIZED_COPPER));
        }
        if hs % 2 == 1 {
            put(
                g,
                i,
                ms.wall + hs / 2,
                j,
                Part::Slab(WAXED_OXIDIZED_CUT_COPPER_SLAB, false),
            );
        }
    }
}

/// Glazed skylight on the main roof deck (square frame, before the turn): white curb, glass walls,
/// a flat glass top and a copper ridge band.
fn skylight(g: &mut Grid, deck: i32) {
    let c = (SKY_C.0 + PIVOT.0, SKY_C.1 + PIVOT.1);
    for j in 0..40 {
        for i in 0..62 {
            let (x, z) = (
                (f64::from(i) + 0.5 - c.0).abs(),
                (f64::from(j) + 0.5 - c.1).abs(),
            );
            if x > SKY_HALF.0 || z > SKY_HALF.1 {
                continue;
            }
            let edge = x > SKY_HALF.0 - 1.0 || z > SKY_HALF.1 - 1.0;
            put(g, i, deck, j, b(SMOOTH_QUARTZ));
            if edge {
                put(g, i, deck + 1, j, b(GLASS));
                put(g, i, deck + 2, j, b(GLASS));
                put(g, i, deck + 3, j, b(SMOOTH_SANDSTONE));
            } else {
                put(g, i, deck + 3, j, b(GLASS));
            }
        }
    }
}

/// Domed cap on a round base: a thin copper shell on a sphere profile, drawn straight in the world grid.
/// Returns the layer above its crown.
fn dome(g: &mut Grid, c: (f64, f64), base: i32, radius: f64, rise: i32) -> i32 {
    let r_at = |k: i32| {
        radius
            * (1.0 - (f64::from(k) / f64::from(rise)).powi(2))
                .max(0.0)
                .sqrt()
    };
    let span = radius.ceil() as i32 + 2;
    let (ci, cj) = (c.0.floor() as i32, c.1.floor() as i32);
    for k in 0..rise {
        let (ro, ri) = (r_at(k), (r_at(k + 1) - 1.0).max(0.0));
        for j in cj - span..=cj + span {
            for i in ci - span..=ci + span {
                let r = (f64::from(i) + 0.5 - c.0).hypot(f64::from(j) + 0.5 - c.1);
                if r <= ro + 0.3 && r >= ri {
                    put(g, i, base + k, j, b(WAXED_OXIDIZED_COPPER));
                }
            }
        }
    }
    base + rise
}

/// Slender tower top on the 13 m body: stepped cornice ring, narrow dark-glazed drum with white
/// piers, a small domed cap, a lantern and a gilt ball with rod. `c` is the world-grid centre.
fn tower_top(g: &mut Grid, c: (f64, f64), base: i32) {
    let span = 6;
    let (ci, cj) = (c.0.floor() as i32, c.1.floor() as i32);
    for j in cj - span..=cj + span {
        for i in ci - span..=ci + span {
            let (x, z) = (f64::from(i) + 0.5 - c.0, f64::from(j) + 0.5 - c.1);
            let r = x.hypot(z);
            if r <= DRUM_R + 0.7 {
                put(g, i, base, j, b(SMOOTH_SANDSTONE));
            }
            if r <= DRUM_R + 0.3 {
                let f = (z.atan2(x) / TAU * 8.0).rem_euclid(1.0);
                for h in 1..=4 {
                    if h > 1 && r < DRUM_R - 1.1 {
                        continue;
                    }
                    let p = if h == 4 {
                        b(SMOOTH_SANDSTONE)
                    } else if (0.3..=0.7).contains(&f) {
                        b(BLACK_STAINED_GLASS)
                    } else {
                        b(QUARTZ_PILLAR)
                    };
                    put(g, i, base + h, j, p);
                }
            }
        }
    }
    let top = dome(g, c, base + 5, CAP_R, 4);
    let (ci, cj) = (c.0.floor() as i32, c.1.floor() as i32);
    put(g, ci, top, cj, b(GLASS));
    put(g, ci, top + 1, cj, b(WAXED_OXIDIZED_COPPER));
    put(g, ci, top + 2, cj, b(GOLD_BLOCK));
    put(g, ci, top + 3, cj, b(LIGHTNING_ROD));
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    let all = masses();
    let outline: HashSet<(i32, i32)> = all.iter().flat_map(|m| m.cells.iter().copied()).collect();
    plinth(&mut g, &outline);
    let skins: Vec<Vec<(i32, i32)>> = all
        .iter()
        .enumerate()
        .map(|(n, m)| {
            let skin = walls(&mut g, m, &all, n == FRONT);
            if n == FRONT {
                front_window(&mut g, &skin);
            }
            skin
        })
        .collect();
    for (n, m) in all.iter().enumerate() {
        if n > FRONT {
            // a tower body: flat white deck under the slender top added after the turn
            for &(i, j) in &m.cells {
                put(&mut g, i, m.wall, j, b(SMOOTH_SANDSTONE));
            }
        } else {
            roof(&mut g, m, &skins[n]);
        }
    }
    skylight(&mut g, all[0].wall + all[0].pitch);
    let (mut world, anchor) = turn(&g, TURN_DEG, PIVOT);
    debug_assert!(
        (anchor.0 - ANCHOR_X).abs() < 0.01 && (anchor.1 - ANCHOR_Z).abs() < 0.01,
        "anchor moved"
    );
    // round tower tops are radially symmetric: draw them after the turn at the turned centres
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    for t in TURRETS {
        let c_w = (anchor.0 + c * t.0 - s * t.1, anchor.1 + s * t.0 + c * t.1);
        tower_top(&mut world, c_w, all[FRONT + 1].wall + 1);
    }
    finish(&world)
}
