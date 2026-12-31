//! Barajul Vidraru (Vidraru Dam), Arges, Romania (Q1545678) at one block per metre, x east, y up, z south.
//!
//! Real: double-curvature concrete arch dam on the Arges, 166.6 m high (crest 834.00 m, foundation about 667.4 m),
//! crest 305 m long and 6 m wide, 25 m thick at the base, 480 000 m3 of concrete, normal lake level 830.00 m
//! (the crest road, DN7C, runs over the dam), built 1960-1966. Sources: ro.wikipedia "Barajul Vidraru"
//! (infobox: 166.60 m, 305 m, crest 834.00 m, base width 25.00 m), en.wikipedia "Vidraru Dam" (166 m, 305 m,
//! 830 m retention level), Hidroelectrica / press pages for the 6 m crest width; OSM way 86100335 (waterway=dam,
//! 237 m chord outline, upstream face radius 147 m by circle fit, chord bearing 6.8 deg).
//!
//! Modelled: the arch shell with its true height, crest length and thickness (6 m at the crest growing to 25 m at the
//! base, estimated cubic-ish law), horizontal arches that tighten and narrow with depth between the gorge walls
//! (est.: the gorge is 12 m wide at the foot and 251 m wide at the crest), the crest road with kerbs and
//! parapets, concrete lift courses, and the gorge itself: the generator's terrain here is a smooth ~30 m elevation
//! model with the valley only about 70 blocks deep (terrain heights are 0.4255 of a metre per block while buildings
//! are 1:1), so below the dam the model digs a V gorge in rock whose floor starts at the dam foot and climbs
//! downstream until it daylights in the terrain (cap taken from the BEFORE run's ground heights, table TERRAIN).
//! The arch ends embed into that rock; where the hillside is above the crest the crest road runs in a cut.
//! Not modelled: Prometheus statue (Electricitate, 10 m, left bank), intake tower, spillway tunnel, underground power
//! station, the stair tower and shelter at the right end.
//!
//! The model is rasterised straight into the turned frame (no resampling), so horizontal courses never stripe.
//! Frame: u along the chord (east at bearing 6.84 deg toward south), v downstream, origin = crest upstream-face apex.
//! The placement sets layer GROUND_Y (lake surface, 830 m) on the median ground of the suppress box; GROUND_OFFSET
//! is tuned to this generator's terrain data (box median is 2 blocks below the lake surface).

use super::kit::*;

/// Crest upstream-face apex (circle fit of OSM way 86100335), the model anchor.
pub const LAT: f64 = 45.366748;
pub const LON: f64 = 24.630713;
/// OSM elements the model replaces besides those tagged `wikidata=Q1545678`.
pub const OSM_IDS: &[(&str, u64)] = &[];
/// Model XZ that lands on (`LAT`, `LON`).
pub const ANCHOR_X: f64 = 190.0;
pub const ANCHOR_Z: f64 = 30.0;
/// Model layer at ground level (the first air layer over the 830 m lake surface) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 163;
pub const GROUND_OFFSET: i32 = 2;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides (and where the ground is sampled).
pub const SUPPRESS_HALF_X: f64 = 60.0;
pub const SUPPRESS_HALF_Z: f64 = 30.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 268;
pub const HEIGHT: i32 = 62;

/// Layer of the invisible top marker: 59 layers over the lake surface, above any ground the gorge cuts into.
const TOP_MARK: i32 = GROUND_Y + 59;

/// Bearing of the chord, degrees clockwise from east (OSM outline chord 6.8).
const TURN_DEG: f64 = 6.84;
/// Grid size (cells) of the turned frame.
const W: i32 = 340;
const D: i32 = 340;

/// Dam height in layers (166.6 m): layer 0 is the foundation, layer 166 the road, 167 the parapet.
const H: f64 = 167.0;
const DECK: i32 = 166;
/// Upstream-face radius at the crest, thickness at crest and base (m).
const R_CREST: f64 = 147.0;
const T_CREST: f64 = 6.0;
const T_BASE: f64 = 25.0;
/// Half chord of the crest (305 m of arc), and the gorge half width: 12 m at the foot, widening faster upward (est.).
const HW_CREST: f64 = 125.5;
const HW_FOOT: f64 = 12.0;
const HW_LIN: f64 = 0.30;
/// Lake surface layer (top water block).
const LAKE_TOP: i32 = GROUND_Y - 1;
/// Downstream floor: flat to the toe, then climbing at this rate (blocks per m) until it daylights.
const TOE_V: f64 = 26.0;
const FLOOR_SLOPE: f64 = 0.55;
/// Rock stays this far below the generator's ground so it never stands proud of it.
const CAP_MARGIN: i32 = 3;

/// Ground height above the lake surface (blocks) from the BEFORE run, 20 m grid: rows v = 0..280, columns u = -160..160
/// (model frame, minimum of 3x3 samples).
const TERRAIN: [[i8; 17]; 15] = [
    [
        33, 25, 17, 8, 5, 2, -1, -3, -5, -5, -5, -5, -5, -5, -4, 0, 2,
    ],
    [32, 24, 16, 8, 5, 4, 1, -2, -3, -4, -4, -4, -4, -3, 0, 2, 4],
    [32, 24, 17, 9, 7, 5, 2, 0, -6, -5, -5, -4, -3, -1, 1, 4, 9],
    [
        34, 26, 22, 14, 11, 7, 4, 2, -6, -6, -6, -5, -3, 2, 7, 10, 13,
    ],
    [
        37, 32, 20, 19, 13, 9, 5, 3, -5, -6, -6, -5, -1, 8, 12, 15, 20,
    ],
    [
        40, 34, 28, 21, 14, 10, 6, 2, -6, -6, -6, -4, -1, 8, 15, 18, 20,
    ],
    [
        42, 34, 29, 23, 16, 11, 4, -2, -8, -9, -9, -7, -1, 8, 13, 17, 18,
    ],
    [
        38, 33, 27, 22, 16, 10, 2, -4, -10, -13, -13, -12, -5, 3, 7, 11, 14,
    ],
    [
        31, 26, 22, 18, 14, 9, 1, -7, -13, -17, -18, -17, -12, -4, 4, 8, 11,
    ],
    [
        25, 20, 17, 12, 9, 6, -2, -10, -17, -22, -23, -21, -18, -10, 0, 5, 10,
    ],
    [
        15, 14, 11, 6, 2, 0, -4, -12, -22, -26, -27, -24, -19, -13, -4, 3, 8,
    ],
    [
        16, 11, 5, -1, -5, -7, -9, -15, -27, -28, -29, -26, -21, -14, -7, 0, 7,
    ],
    [
        12, 7, 0, -6, -11, -14, -15, -19, -30, -29, -31, -27, -22, -16, -9, 0, 5,
    ],
    [
        8, 2, -6, -12, -17, -20, -22, -23, -30, -33, -31, -27, -22, -16, -9, -2, 5,
    ],
    [
        2, -4, -11, -16, -22, -25, -27, -27, -30, -35, -30, -27, -22, -15, -9, -2, 5,
    ],
];

/// Mapped roads that run through the gorge (OSM DN7C, DJ704I and the base service roads, at-grade ways only), as
/// (half width in cells, polyline in model grid x, z). The cut ends this far plus SHELF short of each, so the road keeps
/// its natural ground (a rock shelf) instead of ending at a cliff edge.
const SHELF: f64 = 2.5;
const ROADS: &[(f64, &[(f64, f64)])] = &[
    (
        3.0,
        &[
            (70.0, 93.0),
            (63.0, 82.0),
            (60.0, 76.0),
            (58.0, 68.0),
            (56.0, 62.0),
            (55.0, 55.0),
            (52.0, 41.0),
            (53.0, 30.0),
            (54.0, 20.0),
            (55.0, 15.0),
        ],
    ),
    (
        3.0,
        &[
            (22.0, 206.0),
            (16.0, 221.0),
            (15.0, 224.0),
            (12.0, 229.0),
            (7.0, 238.0),
            (1.0, 245.0),
            (-6.0, 251.0),
        ],
    ),
    (
        3.0,
        &[
            (346.0, 106.0),
            (339.0, 110.0),
            (331.0, 114.0),
            (325.0, 117.0),
            (319.0, 119.0),
            (314.0, 120.0),
            (307.0, 121.0),
        ],
    ),
    (
        3.0,
        &[
            (307.0, 121.0),
            (303.0, 120.0),
            (299.0, 120.0),
            (294.0, 118.0),
            (289.0, 114.0),
            (283.0, 108.0),
            (271.0, 96.0),
            (260.0, 85.0),
            (247.0, 74.0),
            (234.0, 66.0),
            (219.0, 58.0),
            (205.0, 53.0),
            (189.0, 49.0),
            (174.0, 47.0),
            (160.0, 47.0),
            (146.0, 49.0),
            (134.0, 51.0),
            (124.0, 54.0),
            (114.0, 57.0),
            (104.0, 62.0),
            (96.0, 67.0),
            (87.0, 73.0),
            (81.0, 78.0),
            (77.0, 83.0),
            (74.0, 87.0),
        ],
    ),
    (
        2.0,
        &[
            (117.0, 313.0),
            (120.0, 305.0),
            (124.0, 297.0),
            (125.0, 286.0),
            (123.0, 275.0),
            (119.0, 248.0),
            (116.0, 229.0),
            (117.0, 222.0),
            (122.0, 218.0),
            (131.0, 214.0),
            (141.0, 209.0),
            (148.0, 202.0),
            (151.0, 194.0),
            (154.0, 179.0),
            (160.0, 158.0),
            (171.0, 131.0),
            (182.0, 107.0),
            (184.0, 94.0),
            (185.0, 69.0),
        ],
    ),
    (3.0, &[(74.0, 87.0), (70.0, 93.0)]),
    (3.0, &[(70.0, 93.0), (66.0, 103.0)]),
    (
        2.0,
        &[
            (15.0, 224.0),
            (18.0, 227.0),
            (20.0, 233.0),
            (18.0, 240.0),
            (14.0, 248.0),
            (10.0, 253.0),
            (-3.0, 261.0),
        ],
    ),
    (2.0, &[(16.0, 221.0), (27.0, 216.0), (45.0, 214.0)]),
];

/// Whether grid cell (x, z) lies on a road or on its shelf.
fn near_road(x: f64, z: f64) -> bool {
    ROADS.iter().any(|(half, pts)| {
        pts.windows(2).any(|w| {
            let (dx, dz) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
            let l2 = (dx * dx + dz * dz).max(1e-9);
            let t = (((x - w[0].0) * dx + (z - w[0].1) * dz) / l2).clamp(0.0, 1.0);
            (x - (w[0].0 + t * dx)).hypot(z - (w[0].1 + t * dz)) <= half + SHELF
        })
    })
}

/// Half width of the arch (the gorge at the dam) at height `h` above the foot.
fn hw(h: f64) -> f64 {
    let quad = (HW_CREST - HW_FOOT - HW_LIN * H) / (H * H);
    HW_FOOT + HW_LIN * h + quad * h * h
}

/// Half width of the narrower canyon the river has cut below the dam, at height `h` above its floor (est.).
fn canyon_hw(h: f64) -> f64 {
    HW_FOOT + 0.25 * h + 0.0004 * h * h
}

/// Height above the floor at which a wall with half width `f(h)` stands at |u|.
fn wall_h(u: f64, f: fn(f64) -> f64) -> f64 {
    let (mut lo, mut hi) = (0.0, H + 120.0);
    if u <= HW_FOOT {
        return 0.0;
    }
    for _ in 0..40 {
        let mid = (lo + hi) / 2.0;
        if f(mid) < u {
            lo = mid
        } else {
            hi = mid
        }
    }
    hi
}

fn radius(h: f64) -> f64 {
    R_CREST * (0.55 + 0.45 * h / H)
}

fn thick(h: f64) -> f64 {
    T_CREST + (T_BASE - T_CREST) * (1.0 - h / H).max(0.0).powf(1.5)
}

/// Rock surface layer of the gorge floor/walls at (u, v), downstream of the foot.
fn floor_layer(u: f64, v: f64) -> f64 {
    let f = if v <= TOE_V {
        0.0
    } else {
        (v - TOE_V) * FLOOR_SLOPE
    };
    f + wall_h(u.abs(), canyon_hw)
}

/// Ground layer of the generator's terrain at model (u, v) (bilinear on the table).
fn ground_layer(u: f64, v: f64) -> f64 {
    let fu = ((u + 160.0) / 20.0).clamp(0.0, 16.0);
    let fv = (v / 20.0).clamp(0.0, 14.0);
    let (iu, iv) = ((fu.floor() as usize).min(15), (fv.floor() as usize).min(13));
    let (au, av) = (fu - iu as f64, fv - iv as f64);
    let t = |r: usize, c: usize| f64::from(TERRAIN[r][c]);
    let top = t(iv, iu) * (1.0 - au) + t(iv, iu + 1) * au;
    let bot = t(iv + 1, iu) * (1.0 - au) + t(iv + 1, iu + 1) * au;
    f64::from(LAKE_TOP) + top * (1.0 - av) + bot * av
}

/// Upstream-face radius of layer `y`.
fn r_centre(y: i32) -> f64 {
    radius(f64::from(y) + 0.5)
}

/// Whether layer `y` of the arch shell covers (u, v), and the radial distance from the downstream face.
fn shell(u: f64, v: f64, y: i32) -> Option<(f64, f64)> {
    let h = f64::from(y) + 0.5;
    let t = thick(h);
    let r_up = radius(h);
    if u.abs() > hw(h) + 1.5 || v > r_up {
        return None;
    }
    let r = u.hypot(v - r_up);
    if r > r_up || r < r_up - t {
        return None;
    }
    Some((r_up - r, t))
}

/// Concrete of a shell cell: light warm grey (smooth stone, lighter pours in polished diorite), with a darker lift joint every 12 layers and, on the downstream skin,
/// a vertical monolith joint every 15 m of arc.
fn concrete(y: i32, on_skin: bool, arc: f64) -> Part {
    if y % 12 == 11 || (on_skin && arc.rem_euclid(15.0) < 0.7) {
        b(LIGHT_GRAY_CONCRETE)
    } else if (y / 12) % 2 == 1 {
        // alternate pours read a little lighter
        b(POLISHED_DIORITE)
    } else {
        b(SMOOTH_STONE)
    }
}

/// Rock of the gorge: stone with large andesite patches, gravel on the river bed.
fn rock(u: f64, v: f64, y: i32) -> Part {
    if y <= 3 {
        return b(GRAVEL);
    }
    let w = (u * 0.045 + v * 0.03).sin() + (u * 0.02 - v * 0.05).cos();
    if w > 1.15 {
        b(ANDESITE)
    } else {
        b(STONE)
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    let mut top = 0;
    for z in 0..D {
        for x in 0..W {
            let (dx, dz) = (f64::from(x) + 0.5 - ANCHOR_X, f64::from(z) + 0.5 - ANCHOR_Z);
            let (u, v) = (c * dx + s * dz, -s * dx + c * dz);
            if u.abs() > HW_CREST + 12.0 || !(-1.0..=300.0).contains(&v) {
                continue;
            }
            let mut in_shell = false;
            for y in 0..=DECK + 1 {
                let Some((from_down, t)) = shell(u, v, y) else {
                    continue;
                };
                in_shell = true;
                let part = if y == DECK + 1 {
                    // parapet along both edges of the road
                    if from_down < 1.0 || from_down > t - 1.0 {
                        b(POLISHED_DIORITE)
                    } else {
                        continue;
                    }
                } else if y == DECK {
                    if from_down < 1.0 || from_down > t - 1.0 {
                        b(POLISHED_DIORITE)
                    } else {
                        b(LIGHT_GRAY_CONCRETE)
                    }
                } else {
                    let arc = (u / (r_centre(y) - v)).atan() * (r_centre(y) - t / 2.0);
                    concrete(y, from_down > t - 1.2, arc)
                };
                if y == DECK + 1 {
                    // the footprint shifts per layer: make sure the parapet stands on a deck cell
                    g.set(x, DECK, z, b(POLISHED_DIORITE));
                    // abutment: the road ends rest on a concrete column down to the lake layer
                    if u.abs() > hw(f64::from(DECK) - 4.0) {
                        for yy in GROUND_Y..DECK {
                            g.set(x, yy, z, b(SMOOTH_STONE));
                        }
                    }
                }
                g.set(x, y, z, part);
                top = top.max(y);
                // Lamp masts on the downstream kerb, one per 25 m of crest.
                if y == DECK + 1 && from_down > t - 1.0 {
                    let s = (u / (r_centre(y) - v)).atan() * (R_CREST - t / 2.0);
                    if (s.rem_euclid(25.0) - 12.5).abs() < 0.5 {
                        for k in 1..=3 {
                            g.set(x, y + k, z, b(END_ROD));
                        }
                        top = top.max(y + 3);
                    }
                }
            }
            if in_shell || v < 0.0 {
                continue;
            }
            // Gorge below the dam: only downstream of the arch's furthest reach at this u.
            if v < downstream_reach(u) {
                continue;
            }
            if near_road(f64::from(x) + 0.5, f64::from(z) + 0.5) {
                continue;
            }
            let yf = floor_layer(u, v).floor();
            let cap = ground_layer(u, v) - f64::from(CAP_MARGIN);
            if yf <= cap {
                // fill down to the lake layer so neighbouring columns at different heights stay connected
                for y in (yf as i32).min(GROUND_Y)..=yf as i32 {
                    g.set(x, y, z, rock(u, v, y));
                }
                top = top.max(cap.ceil() as i32);
            }
        }
    }
    // One invisible cell at the top makes the placement clear the ground above the gorge to that layer.
    g.set(0, TOP_MARK, 0, b(AIR));
    debug_assert!(top < TOP_MARK);
    finish(&g)
}

/// Furthest v the arch shell reaches downstream at this u (its toe on the walls).
fn downstream_reach(u: f64) -> f64 {
    let mut best = f64::MIN;
    for y in 0..=DECK {
        let h = f64::from(y) + 0.5;
        if u.abs() > hw(h) + 1.5 {
            continue;
        }
        let rd = radius(h) - thick(h);
        let rr = rd * rd - u * u;
        let v = if rr > 0.0 {
            radius(h) - rr.sqrt()
        } else {
            radius(h)
        };
        best = best.max(v);
    }
    if best == f64::MIN {
        f64::MAX
    } else {
        best
    }
}
