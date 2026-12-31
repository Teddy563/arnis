//! Old Town Hall with the Astronomical Clock tower (Prague, Q2332231) at one block per metre,
//! x east, y up, z south.
//!
//! Built square in the hall's own frame (long axis along x, the Old Town Square front facing +z)
//! and then turned onto its real bearing with `kit::turn`.
//!
//! Dimensions: the Gothic tower is 69.5 m high (Wikipedia / orloj.eu; OSM `height` 41-60 m only
//! covers the lower stages), a square of about 11 x 11 m (OSM tower outline 11.3 x 10.8 m), with
//! four slender corner turrets (OSM parts, 2.1 m round, shaft to 52 m) and a steep central helm.
//! The tower is dark grey-brown weathered sandstone; helm and turret caps are near-black slate with
//! small gilded finials; the Gothic chapel oriel sits on its east face beside the Orloj.
//! The hall wing west of it is about 68 m long and 4-5 storeys (OSM outline 67.8 x 30 m, height
//! 22 m) and reads as a row of houses with different pastel fronts, red roofs and the sgraffito
//! Minute House at its far corner. The Orloj sits on the tower's south face: astronomical dial about 2.6 m (outer ring 3 m),
//! calendar dial below it, Apostles windows above, golden rooster on top. The dials are drawn
//! 5 blocks across, slightly larger than life so they read as blocks. Footprints come from the
//! OSM outline and building:part ways around the tower.

use super::kit::*;

/// Point on the ground the model anchor is pinned to: the tower's centre.
pub const LAT: f64 = 50.087047;
pub const LON: f64 = 14.420671;
/// OSM elements the model replaces besides those tagged `wikidata=Q2332231`: the tower's parts
/// (shaft, helm, four turrets) and the hall's houses and annexes.
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 481986574),
    ("way", 481986569),
    ("way", 481986572),
    ("way", 481986573),
    ("way", 481986570),
    ("way", 481986571),
    ("way", 462411198),
    ("way", 462411199),
    ("way", 754559124),
    ("way", 754559123),
    ("way", 754559121),
    ("way", 479289484),
    ("way", 479289485),
    ("way", 479289486),
    ("way", 479289487),
    ("way", 479289488),
    ("way", 1229641326),
];
/// Model XZ that lands on (`LAT`, `LON`).
pub const ANCHOR_X: f64 = 63.0;
pub const ANCHOR_Z: f64 = 17.0;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 0;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 2.0;
pub const SUPPRESS_HALF_Z: f64 = 2.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 64;
pub const HEIGHT: i32 = 69;

/// Clockwise turn (deg, east toward south) of the hall's long axis: the OSM tower and hall edges run at -24.5.
const TURN_DEG: f64 = -24.5;
/// Hall frame grid size and the tower's centre cell in it.
const NU: i32 = 72;
const NV: i32 = 36;
const TU: i32 = 60;
const TV: i32 = 24;
/// OSM point (metres east / south of the site point) the tower centre sits on.
const TOWER_E: f64 = 4.6;
const TOWER_S: f64 = 6.8;

// --- tower dimensions (cells) ---
const SHAFT_TOP: i32 = 43; // first layer above the plain shaft (the corbel stairs at 42 stand on it)
const DECK_Y: i32 = 44; // gallery deck on the corbels
const STAGE_TOP: i32 = 55; // last layer of the upper stage
const ROOF_Y: i32 = 56; // first layer of the helm

/// OSM tower and hall outline, metres east / south of the site point.
const HALL_OUTLINE: &[(f64, f64)] = &[
    (1.5, 14.1),
    (0.6, 14.6),
    (-6.0, 18.0),
    (-6.2, 17.8),
    (-10.4, 19.9),
    (-10.4, 20.2),
    (-13.4, 21.8),
    (-13.5, 21.6),
    (-16.4, 23.1),
    (-18.6, 24.4),
    (-18.6, 24.6),
    (-21.2, 26.0),
    (-21.0, 26.2),
    (-22.2, 26.9),
    (-22.4, 26.6),
    (-22.9, 26.9),
    (-23.2, 26.4),
    (-27.2, 28.5),
    (-26.7, 29.0),
    (-26.7, 29.4),
    (-27.9, 30.0),
    (-28.1, 29.7),
    (-28.4, 29.2),
    (-31.2, 30.7),
    (-30.9, 31.2),
    (-32.2, 31.8),
    (-32.4, 31.4),
    (-35.4, 32.9),
    (-35.1, 33.3),
    (-35.0, 33.6),
    (-36.2, 34.1),
    (-36.4, 33.9),
    (-44.0, 37.5),
    (-48.1, 30.1),
    (-51.5, 23.8),
    (-54.4, 18.4),
    (-54.8, 17.8),
    (-57.0, 10.6),
    (-54.5, 9.3),
    (-52.5, 13.7),
    (-51.0, 16.8),
    (-45.4, 14.3),
    (-45.7, 13.3),
    (-44.6, 12.7),
    (-44.1, 13.6),
    (-38.3, 10.7),
    (-31.2, 7.1),
    (-19.4, 1.2),
    (-12.3, -2.4),
    (-5.4, -5.8),
    (-4.2, -3.0),
    (-2.0, -3.9),
    (-1.8, -3.5),
    (-0.7, -3.4),
    (6.4, -6.5),
    (6.1, -7.2),
    (6.3, -7.7),
    (6.1, -8.2),
    (7.1, -8.6),
    (7.6, -7.3),
    (8.1, -7.4),
    (8.6, -6.4),
    (8.1, -6.2),
    (9.7, -2.4),
    (10.2, -2.6),
    (10.6, -1.8),
    (7.2, -0.3),
    (-2.9, 4.3),
    (1.0, 13.1),
];

/// A house or wing of the hall: outline, wall height (m), whether the roof is gabled along the
/// facade, and the wall tone.
struct Wing {
    poly: &'static [(f64, f64)],
    wall: i32,
    gable: bool,
    tone: usize,
}

/// Wings in paint order (later ones win where outlines overlap). OSM building:part outlines.
const WINGS: &[Wing] = &[
    // 754559121: far west house, five storeys
    Wing {
        poly: &[
            (-35.3, 32.8),
            (-40.4, 23.4),
            (-45.4, 14.3),
            (-44.1, 13.6),
            (-38.3, 10.7),
            (-37.0, 10.0),
            (-35.1, 9.1),
            (-31.2, 7.1),
            (-26.4, 16.2),
            (-21.2, 26.0),
            (-22.4, 26.6),
            (-22.9, 26.9),
            (-23.2, 26.4),
            (-27.2, 28.5),
            (-26.7, 29.0),
            (-28.1, 29.7),
            (-28.4, 29.2),
            (-31.2, 30.7),
            (-30.9, 31.2),
            (-32.2, 31.8),
            (-32.4, 31.4),
        ],
        wall: 17,
        gable: true,
        tone: 0,
    },
    // 754559123: middle house
    Wing {
        poly: &[
            (-10.4, 19.9),
            (-10.4, 20.2),
            (-13.4, 21.8),
            (-13.5, 21.6),
            (-16.4, 23.1),
            (-18.6, 24.4),
            (-18.6, 24.6),
            (-21.2, 26.0),
            (-26.4, 16.2),
            (-31.2, 7.1),
            (-19.4, 1.2),
            (-15.0, 10.5),
        ],
        wall: 13,
        gable: true,
        tone: 2,
    },
    // 754559124: house against the tower
    Wing {
        poly: &[
            (-19.4, 1.2),
            (-12.3, -2.4),
            (-9.8, 2.7),
            (-3.7, 0.1),
            (-2.9, 4.3),
            (1.5, 14.1),
            (-6.0, 18.0),
            (-6.2, 17.8),
            (-10.4, 19.9),
            (-15.0, 10.5),
        ],
        wall: 16,
        gable: true,
        tone: 4,
    },
    // 462411199: low north annex
    Wing {
        poly: &[
            (-5.4, -5.8),
            (-12.3, -2.4),
            (-9.8, 2.7),
            (-3.7, 0.1),
            (-4.2, -3.0),
        ],
        wall: 7,
        gable: false,
        tone: 3,
    },
    // 462411198: flat four-storey block north and east of the tower
    Wing {
        poly: &[
            (-4.2, -3.0),
            (-3.7, 0.1),
            (-2.9, 4.3),
            (7.2, -0.3),
            (10.6, -1.8),
            (10.2, -2.6),
            (9.7, -2.4),
            (8.1, -6.2),
            (8.6, -6.4),
            (8.1, -7.4),
            (7.6, -7.3),
            (7.1, -8.6),
            (6.1, -8.2),
            (6.3, -7.7),
            (6.1, -7.2),
            (6.4, -6.5),
            (-0.7, -3.4),
            (-1.8, -3.5),
            (-2.0, -3.9),
        ],
        wall: 18,
        gable: false,
        tone: 1,
    },
    // 479289488: low west end
    Wing {
        poly: &[
            (-57.0, 10.6),
            (-54.5, 9.3),
            (-52.5, 13.7),
            (-51.0, 16.8),
            (-54.4, 18.4),
            (-54.8, 17.8),
        ],
        wall: 9,
        gable: false,
        tone: 3,
    },
    // 1229641326: small annex
    Wing {
        poly: &[(-48.6, 19.3), (-46.2, 18.0), (-43.5, 22.9), (-45.9, 24.2)],
        wall: 10,
        gable: false,
        tone: 3,
    },
    // Minute House: split off the far west house in `build_hall`
    Wing {
        poly: &[],
        wall: 15,
        gable: true,
        tone: 1,
    },
];

/// Wall blocks by tone: ochre, peach, cream, grey, rose.
const TONES: [Block; 5] = [
    YELLOW_TERRACOTTA,
    WHITE_TERRACOTTA,
    SMOOTH_SANDSTONE,
    LIGHT_GRAY_TERRACOTTA,
    PINK_TERRACOTTA,
];
/// Index of the Minute House (sgraffito) in `WINGS`, carved from the west end of the far west house.
const MINUTE: usize = 7;
/// Width (cells along the facade) of the Minute House.
const MINUTE_W: i32 = 9;
/// Sgraffito: large regular white / dark checker on the Minute House skin.
fn sgraffito(u: i32, y: i32, v: i32) -> Block {
    if ((u + v).div_euclid(3) + y.div_euclid(2)) % 2 == 0 {
        WHITE_CONCRETE
    } else {
        GRAY_TERRACOTTA
    }
}

/// Maps an OSM point (m east / south of the site point) into the hall frame (cells u, v).
fn to_frame(e: f64, s: f64) -> (f64, f64) {
    let (sn, c) = (-TURN_DEG).to_radians().sin_cos();
    let (de, ds) = (e - TOWER_E, s - TOWER_S);
    (
        f64::from(TU) + 0.5 + c * de - sn * ds,
        f64::from(TV) + 0.5 + sn * de + c * ds,
    )
}

/// Even-odd point-in-polygon test in the hall frame.
fn inside(poly: &[(f64, f64)], x: f64, y: f64) -> bool {
    let mut odd = false;
    let n = poly.len();
    for i in 0..n {
        let (a, b2) = (poly[i], poly[(i + 1) % n]);
        if (a.1 > y) != (b2.1 > y) && x < (b2.0 - a.0) * (y - a.1) / (b2.1 - a.1) + a.0 {
            odd = !odd;
        }
    }
    odd
}

fn frame_poly(p: &[(f64, f64)]) -> Vec<(f64, f64)> {
    p.iter().map(|&(e, s)| to_frame(e, s)).collect()
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    let roofs = build_hall(&mut g);
    build_tower(&mut g);
    let pivot = (f64::from(TU) + 0.5, f64::from(TV) + 0.5);
    let (mut turned, anchor) = turn(&g, TURN_DEG, pivot);
    add_roofs(&mut turned, &roofs, anchor, pivot);
    add_finials(&mut turned, anchor, pivot);
    // The oriel's outer edge can touch the wall only at a corner after the turn: bridge it.
    tie_small(&mut turned, GROUND_Y, 20);
    finish(&turned)
}

// ---------------------------------------------------------------------------------------------
// Hall
// ---------------------------------------------------------------------------------------------

fn idx(u: i32, v: i32) -> usize {
    (u * NV + v) as usize
}

fn in_tower_square(u: i32, v: i32) -> bool {
    (u - TU).abs() <= 5 && (v - TV).abs() <= 5
}

/// What the roof pass needs from the hall frame: footprint, owning wing and per-column extent.
struct Roofs {
    occ: Vec<bool>,
    owner: Vec<i32>,
    vmin: Vec<i32>,
    vmax: Vec<i32>,
}

/// The houses and wings west and north of the tower: hollow walls two cells thick, gabled or flat roofs.
fn build_hall(g: &mut Grid) -> Roofs {
    let outline = frame_poly(HALL_OUTLINE);
    let wings: Vec<Vec<(f64, f64)>> = WINGS.iter().map(|w| frame_poly(w.poly)).collect();
    let n = (NU * NV) as usize;
    let mut occ = vec![false; n];
    let mut owner = vec![-1i32; n];
    for u in 0..NU {
        for v in 0..NV {
            let (x, y) = (f64::from(u) + 0.5, f64::from(v) + 0.5);
            if inside(&outline, x, y) && !in_tower_square(u, v) {
                occ[idx(u, v)] = true;
                for (i, w) in wings.iter().enumerate() {
                    if inside(w, x, y) {
                        owner[idx(u, v)] = i as i32;
                    }
                }
            }
        }
    }
    // Cells inside the outline but in no wing take the nearest wing.
    for _ in 0..8 {
        let snapshot = owner.clone();
        for u in 0..NU {
            for v in 0..NV {
                if occ[idx(u, v)] && snapshot[idx(u, v)] < 0 {
                    for (du, dv) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                        let (a, c) = (u + du, v + dv);
                        if a >= 0 && c >= 0 && a < NU && c < NV && snapshot[idx(a, c)] >= 0 {
                            owner[idx(u, v)] = snapshot[idx(a, c)];
                            break;
                        }
                    }
                }
            }
        }
    }
    for o in owner.iter_mut() {
        *o = (*o).max(0);
    }
    let umin = (0..NU)
        .find(|&u| (0..NV).any(|v| occ[idx(u, v)] && owner[idx(u, v)] == 0))
        .unwrap_or(0);
    for u in umin..umin + MINUTE_W {
        for v in 0..NV {
            if occ[idx(u, v)] && owner[idx(u, v)] == 0 {
                owner[idx(u, v)] = MINUTE as i32;
            }
        }
    }
    let solid = |u: i32, v: i32| -> bool {
        u >= 0 && v >= 0 && u < NU && v < NV && (occ[idx(u, v)] || in_tower_square(u, v))
    };
    // Wall depth: 1 = on the outside, 2 = second layer, 0 = interior.
    let mut depth = vec![0i32; n];
    let free_nb = |u: i32, v: i32| {
        [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .iter()
            .any(|&(du, dv)| !solid(u + du, v + dv))
    };
    for u in 0..NU {
        for v in 0..NV {
            if occ[idx(u, v)] && free_nb(u, v) {
                depth[idx(u, v)] = 1;
            }
        }
    }
    for u in 0..NU {
        for v in 0..NV {
            if occ[idx(u, v)] && depth[idx(u, v)] == 0 {
                let near = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(du, dv)| {
                    let (a, c) = (u + du, v + dv);
                    a >= 0 && c >= 0 && a < NU && c < NV && depth[idx(a, c)] == 1
                });
                if near {
                    depth[idx(u, v)] = 2;
                }
            }
        }
    }
    // Facade-wise extent of each wing per column (ridge along u).
    let mut vmin = vec![i32::MAX; WINGS.len() * NU as usize];
    let mut vmax = vec![i32::MIN; WINGS.len() * NU as usize];
    for u in 0..NU {
        for v in 0..NV {
            let o = owner[idx(u, v)];
            if occ[idx(u, v)] && o >= 0 {
                let k = o as usize * NU as usize + u as usize;
                vmin[k] = vmin[k].min(v);
                vmax[k] = vmax[k].max(v);
            }
        }
    }
    for u in 0..NU {
        for v in 0..NV {
            if !occ[idx(u, v)] {
                continue;
            }
            let wing_i = owner[idx(u, v)].max(0) as usize;
            let wing = &WINGS[wing_i];
            let top = wing.wall;
            let wall = TONES[wing.tone];
            let wall_zone = depth[idx(u, v)] > 0;
            // Floor and plinth.
            g.set(
                u,
                0,
                v,
                b(if wall_zone {
                    STONE_BRICKS
                } else {
                    SMOOTH_STONE
                }),
            );
            if wall_zone {
                for y in 1..top {
                    let base = if y <= 1 {
                        b(STONE_BRICKS)
                    } else if y == wing.wall - 1 && !wing.gable {
                        b(SMOOTH_STONE)
                    } else if wing_i == MINUTE && depth[idx(u, v)] == 1 {
                        b(sgraffito(u, y, v))
                    } else {
                        b(wall)
                    };
                    g.set(u, y, v, base);
                }
            } else if wing.gable {
                g.set(u, top - 1, v, b(SMOOTH_STONE));
            }
            // Flat roofs are drawn here; gabled ones are added after the turn (`add_roofs`).
            if !wing.gable {
                if wall_zone {
                    g.set(u, top, v, b(STONE_BRICKS));
                } else {
                    g.set(u, top - 1, v, b(SMOOTH_STONE));
                }
            }
        }
    }
    // Windows and doors on the outer facades.
    for u in 0..NU {
        for v in 0..NV {
            if !occ[idx(u, v)] || depth[idx(u, v)] != 1 {
                continue;
            }
            let outs: Vec<(i32, i32)> = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                .into_iter()
                .filter(|&(du, dv)| !solid(u + du, v + dv))
                .collect();
            if outs.len() != 1 {
                continue;
            }
            let (du, dv) = outs[0];
            let t = if du != 0 { v } else { u };
            if t.rem_euclid(3) != 1 {
                continue;
            }
            let wing = &WINGS[owner[idx(u, v)].max(0) as usize];
            let floors = wing.wall / 4 + 1;
            for f in 0..floors {
                let y0 = 2 + f * 4 - (f / 3);
                if y0 + 2 > wing.wall - 2 {
                    break;
                }
                for y in y0..y0 + 2 {
                    g.set(u, y, v, b(GRAY_STAINED_GLASS));
                    g.set(u - du, y, v - dv, b(GRAY_STAINED_GLASS));
                }
            }
        }
    }
    // String courses under every floor's windows and a cornice under the eaves, on the facade skin.
    for u in 0..NU {
        for v in 0..NV {
            if !occ[idx(u, v)] || depth[idx(u, v)] != 1 {
                continue;
            }
            let wing = &WINGS[owner[idx(u, v)] as usize];
            for f in 1..4 {
                let y = 2 + f * 4 - (f / 3) - 1;
                if y < wing.wall - 2 && g.get(u, y, v) != Some(b(GRAY_STAINED_GLASS)) {
                    g.set(u, y, v, b(SMOOTH_STONE));
                }
            }
            g.set(u, wing.wall - 1, v, b(SMOOTH_STONE));
        }
    }
    Roofs {
        occ,
        owner,
        vmin,
        vmax,
    }
}

// ---------------------------------------------------------------------------------------------
// Tower
// ---------------------------------------------------------------------------------------------

/// Dark grey-brown weathered sandstone; corner quoins and string courses carry lighter grey stone.
fn tower_wall(du: i32, y: i32, dv: i32) -> Part {
    let (a, c) = (du.abs(), dv.abs());
    let corner = (a == 5 && c >= 4) || (c == 5 && a >= 4);
    if corner
        && (a == 5 && c == 5 || (y + i32::from(a == 5 && c == 4 || c == 5 && a == 4)) % 2 == 0)
    {
        return b(ANDESITE);
    }
    if y % 10 == 9 {
        return b(ANDESITE);
    }
    b(GRAY_TERRACOTTA)
}

fn build_tower(g: &mut Grid) {
    // Shaft: hollow, walls two thick, floors at 15 and 30.
    for y in 0..SHAFT_TOP {
        for du in -5..=5i32 {
            for dv in -5..=5i32 {
                let edge = (5 - du.abs()).min(5 - dv.abs());
                if edge < 2 {
                    let p = if y < 2 {
                        b(STONE_BRICKS)
                    } else {
                        tower_wall(du, y, dv)
                    };
                    g.set(TU + du, y, TV + dv, p);
                } else if y == 0 || y == 15 || y == 30 {
                    g.set(TU + du, y, TV + dv, b(SMOOTH_STONE));
                }
            }
        }
    }
    // Slit windows on the north, east and west faces.
    for &y in &[12, 20, 26, 34] {
        for yy in y..y + 2 {
            for &(du, dv, sx, sz) in &[(0, -5, 0, 1), (5, 0, -1, 0), (-5, 0, 1, 0)] {
                g.set(TU + du, yy, TV + dv, b(GRAY_STAINED_GLASS));
                g.set(TU + du + sx, yy, TV + dv + sz, b(GRAY_STAINED_GLASS));
            }
        }
    }
    // Slit windows above the Orloj on the south face.
    for &y in &[22, 28, 35] {
        for yy in y..y + 2 {
            g.set(TU, yy, TV + 5, b(GRAY_STAINED_GLASS));
            g.set(TU, yy, TV + 4, b(GRAY_STAINED_GLASS));
        }
    }
    // Corbelled gallery: stairs under a thirteen-wide deck.
    for du in -6..=6i32 {
        for dv in -6..=6i32 {
            let ext = du.abs().max(dv.abs());
            if ext == 6 {
                let dir = if du.abs() >= dv.abs() {
                    if du > 0 {
                        Dir::W
                    } else {
                        Dir::E
                    }
                } else if dv > 0 {
                    Dir::N
                } else {
                    Dir::S
                };
                g.set(TU + du, DECK_Y - 2, TV + dv, hung(ANDESITE_STAIRS, dir));
                g.set(TU + du, DECK_Y - 1, TV + dv, b(ANDESITE));
            }
            if (4..=5).contains(&ext) {
                g.set(TU + du, DECK_Y - 1, TV + dv, b(ANDESITE));
            }
            g.set(TU + du, DECK_Y, TV + dv, b(SMOOTH_STONE));
        }
    }
    // Parapet along the deck edge.
    for du in -6..=6i32 {
        for dv in -6..=6i32 {
            if du.abs().max(dv.abs()) == 6 && !(du.abs() >= 4 && dv.abs() >= 4) {
                g.set(TU + du, DECK_Y + 1, TV + dv, Part::Joined(STONE_BRICK_WALL));
            }
        }
    }
    upper_stage(g);
    oriel(g);
    for &(su, sv) in &[(-1, -1), (1, -1), (-1, 1), (1, 1)] {
        turret(g, TU + su * 5, TV + sv * 5);
    }
    helm(g);
    orloj(g);
}

/// Gothic chapel oriel on the east face beside the Orloj, standing on the east block's roof: a three-sided bay on a corbel, glazed, with a slate cap.
fn oriel(g: &mut Grid) {
    let x = TU + 5;
    // Plan: attached row (dv 1..3), tip one cell out; faces are the bay's three windows.
    let cells: [(i32, i32); 4] = [(1, 1), (1, 2), (1, 3), (2, 2)];
    for y in 20..=28 {
        for &(d, dv) in &cells {
            let glazed = (23..=26).contains(&y) && (d == 2 || dv != 2);
            let p = if glazed {
                b(GRAY_STAINED_GLASS)
            } else {
                b(GRAY_TERRACOTTA)
            };
            g.set(
                x + d,
                y,
                TV + dv,
                if y == 22 || y == 27 { b(ANDESITE) } else { p },
            );
        }
    }
    // Corbel below and the slate cap above.
    for &(d, dv) in &cells {
        g.set(x + d, 19, TV + dv, hung(ANDESITE_STAIRS, Dir::W));
        g.set(x + d, 29, TV + dv, b(DEEPSLATE_TILES));
    }
    g.set(x + 1, 30, TV + 2, b(DEEPSLATE_TILES));
    g.set(x + 1, 31, TV + 2, b(GOLD_BLOCK));
}

/// Belfry stage: nine-wide walls with lancet windows below an open arcade.
fn upper_stage(g: &mut Grid) {
    for y in DECK_Y + 1..=STAGE_TOP {
        for du in -4..=4i32 {
            for dv in -4..=4i32 {
                let edge = (4 - du.abs()).min(4 - dv.abs());
                if edge >= 2 {
                    continue;
                }
                let pier = du.abs().max(dv.abs()) == 4
                    && (du.rem_euclid(2) == 0 && dv.abs() == 4
                        || dv.rem_euclid(2) == 0 && du.abs() == 4);
                let p = if y >= STAGE_TOP - 3 {
                    // Arcade: piers on even offsets, bars between them on the outer face.
                    if edge == 0 && !pier && !(du.abs() == 4 && dv.abs() == 4) {
                        Part::Joined(IRON_BARS)
                    } else if edge == 1 && !(du.abs() >= 3 && dv.abs() >= 3) {
                        continue;
                    } else {
                        tower_wall(du, y, dv)
                    }
                } else if (47..=50).contains(&y)
                    && edge < 2
                    && (du.abs() == 2 || dv.abs() == 2)
                    && du.abs().max(dv.abs()) >= 3
                {
                    b(GRAY_STAINED_GLASS)
                } else {
                    tower_wall(du, y, dv)
                };
                g.set(TU + du, y, TV + dv, p);
            }
        }
    }
    // Upper cornice: hung stairs ring.
    for du in -5..=5i32 {
        for dv in -5..=5i32 {
            if du.abs().max(dv.abs()) == 5 && !(du.abs() >= 4 && dv.abs() >= 4) {
                let dir = if du.abs() >= dv.abs() {
                    if du > 0 {
                        Dir::W
                    } else {
                        Dir::E
                    }
                } else if dv > 0 {
                    Dir::N
                } else {
                    Dir::S
                };
                g.set(TU + du, STAGE_TOP, TV + dv, hung(ANDESITE_STAIRS, dir));
            }
        }
    }
    // Floor of the belfry.
    for du in -2..=2i32 {
        for dv in -2..=2i32 {
            g.set(TU + du, DECK_Y + 1, TV + dv, b(SMOOTH_STONE));
        }
    }
}

/// A slender corner turret: three-wide shaft with a gilded copper spire.
fn turret(g: &mut Grid, cu: i32, cv: i32) {
    for y in DECK_Y + 1..=STAGE_TOP - 3 {
        for du in -1..=1i32 {
            for dv in -1..=1i32 {
                let corner = du != 0 && dv != 0;
                g.set(
                    cu + du,
                    y,
                    cv + dv,
                    if corner {
                        b(ANDESITE)
                    } else {
                        tower_wall(du + 5, y, dv + 5)
                    },
                );
            }
        }
    }
    // Slate cap: a block layer, then slabs round a centre block.
    for du in -1..=1i32 {
        for dv in -1..=1i32 {
            g.set(cu + du, STAGE_TOP - 2, cv + dv, b(DEEPSLATE_TILES));
            let p = if du == 0 && dv == 0 {
                b(DEEPSLATE_TILES)
            } else {
                Part::Slab(DEEPSLATE_TILE_SLAB, false)
            };
            g.set(cu + du, STAGE_TOP - 1, cv + dv, p);
        }
    }
    // The one-block finial above is added after the turn (`add_finials`): a single column can fall between samples.
}

/// Steep helm: a solid slate pyramid, two layers per ring with a slab on each ring, topped by a gilded ball and rod.
fn helm(g: &mut Grid) {
    for du in -4..=4i32 {
        for dv in -4..=4i32 {
            let ext = du.abs().max(dv.abs());
            let top = ROOF_Y + 2 * (4 - ext);
            for y in ROOF_Y..top {
                g.set(TU + du, y, TV + dv, b(DEEPSLATE_TILES));
            }
            let p = if ext == 0 {
                b(DEEPSLATE_TILES)
            } else {
                Part::Slab(DEEPSLATE_TILE_SLAB, false)
            };
            g.set(TU + du, top, TV + dv, p);
        }
    }
}

/// Single-block spires, placed on the turned grid: gilded rods on the four turrets and the helm.
fn add_finials(t: &mut Grid, anchor: (f64, f64), pivot: (f64, f64)) {
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    let mut at = |u: i32, v: i32, from: i32, copper_to: i32| {
        let (a, d) = (f64::from(u) + 0.5 - pivot.0, f64::from(v) + 0.5 - pivot.1);
        let (x, z) = (
            (c * a - s * d + anchor.0).floor() as i32,
            (s * a + c * d + anchor.1).floor() as i32,
        );
        for y in from..=copper_to {
            t.set(x, y, z, b(DEEPSLATE_TILES));
        }
        t.set(x, copper_to + 1, z, b(GOLD_BLOCK));
        t.set(x, copper_to + 2, z, b(LIGHTNING_ROD));
    };
    at(TU, TV, ROOF_Y + 6, ROOF_Y + 10);
    for (su, sv) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
        at(TU + su * 5, TV + sv * 5, STAGE_TOP - 1, STAGE_TOP + 1);
    }
}

/// The Orloj on the south face: calendar dial below, astronomical dial above, Apostles windows,
/// a stone case and the golden rooster. All flush with the wall.
fn orloj(g: &mut Grid) {
    let z = TV + 5;
    let put = |g: &mut Grid, du: i32, y: i32, blk: Block| {
        g.set(TU + du, y, z, b(blk));
        g.set(TU + du, y, z - 1, b(blk));
    };
    // Case: columns either side and a pointed canopy.
    for y in 1..=13 {
        for du in [-3, 3] {
            put(
                g,
                du,
                y,
                if y % 4 == 0 {
                    CHISELED_SANDSTONE
                } else {
                    POLISHED_ANDESITE
                },
            );
        }
    }
    for du in -3..=3 {
        put(g, du, 14, POLISHED_ANDESITE);
    }
    for du in -2..=2 {
        put(g, du, 15, POLISHED_ANDESITE);
    }
    for du in -1..=1 {
        put(g, du, 16, POLISHED_ANDESITE);
    }
    put(g, 0, 17, POLISHED_ANDESITE);
    g.set(TU, 18, z, b(GOLD_BLOCK));
    g.set(TU, 19, z, b(YELLOW_CONCRETE));
    // Apostles windows and the sill.
    for du in -2..=2 {
        put(g, du, 11, STONE_BRICKS);
    }
    for du in [-1, 1] {
        put(g, du, 12, TINTED_GLASS);
        put(g, du, 13, TINTED_GLASS);
    }
    put(g, 0, 12, GOLD_BLOCK);
    put(g, 0, 13, GOLD_BLOCK);
    for du in [-2, 2] {
        put(g, du, 12, STONE_BRICKS);
        put(g, du, 13, STONE_BRICKS);
    }
    // Astronomical dial: gold ring, blue sky above the horizon, black below, red at the horizon.
    for y in 6..=10 {
        for du in -2..=2 {
            let r2 = du * du + (y - 8) * (y - 8);
            if r2 > 6 {
                put(g, du, y, STONE_BRICKS);
            } else if r2 > 3 {
                put(g, du, y, GOLD_BLOCK);
            } else if du == 0 && y == 8 {
                put(g, du, y, LIGHT_BLUE_CONCRETE);
            } else if y == 8 {
                put(g, du, y, RED_CONCRETE);
            } else if y > 8 {
                put(
                    g,
                    du,
                    y,
                    if du == -1 && y == 9 {
                        YELLOW_CONCRETE
                    } else {
                        BLUE_CONCRETE
                    },
                );
            } else {
                put(
                    g,
                    du,
                    y,
                    if du == 1 && y == 7 {
                        WHITE_CONCRETE
                    } else {
                        BLACK_CONCRETE
                    },
                );
            }
        }
    }
    // Calendar dial: blue medallion ring with gold quarters, white-and-orange centre.
    for y in 1..=5 {
        for du in -2..=2 {
            let r2 = du * du + (y - 3) * (y - 3);
            if r2 > 6 {
                put(g, du, y, STONE_BRICKS);
            } else if r2 > 3 {
                put(
                    g,
                    du,
                    y,
                    if du == 0 || y == 3 {
                        GOLD_BLOCK
                    } else {
                        BLUE_CONCRETE
                    },
                );
            } else if du == 0 && y == 3 {
                put(g, du, y, WHITE_CONCRETE);
            } else {
                put(
                    g,
                    du,
                    y,
                    if (du + y) % 2 == 0 {
                        ORANGE_CONCRETE
                    } else {
                        RED_CONCRETE
                    },
                );
            }
        }
    }
}

/// Gabled roofs, ridge along the facade, drawn on the turned grid so slopes stay smooth: half-block
/// steps (bricks and brick slabs) rising 0.75 per block from the eaves.
fn add_roofs(t: &mut Grid, r: &Roofs, anchor: (f64, f64), pivot: (f64, f64)) {
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    let (mx, mz) = t
        .cells
        .keys()
        .fold((0, 0), |m, &(x, _, z)| (m.0.max(x), m.1.max(z)));
    for z in 0..=mz {
        for x in 0..=mx {
            let (px, pz) = (f64::from(x) - anchor.0 + 0.5, f64::from(z) - anchor.1 + 0.5);
            let (u, v) = (c * px + s * pz + pivot.0, -s * px + c * pz + pivot.1);
            let (iu, iv) = (u.floor() as i32, v.floor() as i32);
            if iu < 0 || iv < 0 || iu >= NU || iv >= NV || !r.occ[idx(iu, iv)] {
                continue;
            }
            let o = r.owner[idx(iu, iv)] as usize;
            let wing = &WINGS[o];
            if !wing.gable {
                continue;
            }
            let k = o * NU as usize + iu as usize;
            let d = (v - f64::from(r.vmin[k]))
                .min(f64::from(r.vmax[k] + 1) - v)
                .max(0.0);
            let height = f64::from(wing.wall) + 0.5 + (0.75 * d).min(8.0);
            let n = height.floor() as i32;
            for y in wing.wall..n {
                t.set(x, y, z, b(BRICK));
            }
            if height - f64::from(n) >= 0.5 {
                t.set(x, n, z, Part::Slab(BRICK_SLAB, false));
            }
        }
    }
}
