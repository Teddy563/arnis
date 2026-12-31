//! Lucian Blaga National Theatre and Romanian Opera (Cluj-Napoca, Q1414007) at one block per metre,
//! x east, y up, z south.
//!
//! The Fellner & Helmer neo-baroque theatre of 1904-1906 on Piata Avram Iancu / Piata Stefan cel Mare
//! (Wikipedia "Cluj-Napoca National Theatre", ro.wikipedia "Teatrul National din Cluj-Napoca",
//! Wikidata Q1414007; 928-1000 seats, three tiers of boxes). Modelled: the front block with a
//! rusticated ground floor and three arched entrances, a first-floor loggia of four columns under an
//! entablature and a curved baroque crown with scrolled shoulders, statue niches in the end piers and
//! the towers, two corner towers with green copper cupolas, the auditorium block with a central
//! risalit and side entrance on each long side under a low grey roof, a low copper dome on a drum
//! with a glazed lantern, the taller stage house with lunette windows under a grey gable roof with
//! lower side annexes, and a low rear block. Facades are cream and ochre sandstone with white quartz
//! string courses, cornices and window lintels.
//!
//! Dimensions: the plan (88.6 x 32.2 m) is the single mapped OSM outline, way 202370085 (Wikidata
//! tag, `building=yes`, no height tag). No public source gives the heights: the cornice at 19 m,
//! towers at 25 m (cupolas to 40 m), stage house eaves at 24 m (ridge 28 m) and the central dome to
//! about 37 m (lantern rod 41 m) are estimates from photographs and the usual Fellner & Helmer proportions. Not verified
//! against photographs: whether the auditorium roof is a true dome (a low elliptical one is built)
//! and the exact metal colour of the roofs (dark grey for the pitched roofs, weathered copper green
//! for the domes and cupolas).
//!
//! OSM outline: long axis 67.3 degrees east toward south (parallel to Piata Stefan cel Mare along the
//! west side); the 27 m front faces north-north-west toward Piata Avram Iancu, with a 5 x 5 m cut at
//! its east corner that the model follows. The model is built square (front toward -x, drawn 1 m
//! inside the outline so it keeps off the service road that touches the front) and turned by
//! `kit::turn` about the outline's bounding-rectangle centre. All curved parts (dome, drum, lantern,
//! tower cupolas) are drawn afterwards in the world grid around their turned centres, stair-free.

use super::kit::*;
use std::f64::consts::TAU;

/// Point on the ground the model anchor is pinned to (centre of the outline's bounding rectangle).
pub const LAT: f64 = 46.770147958;
pub const LON: f64 = 23.597481034;
/// OSM elements the model replaces besides those tagged `wikidata=Q1414007`.
pub const OSM_IDS: &[(&str, u64)] = &[];
/// Model XZ that lands on (`LAT`, `LON`): the pivot after the turn.
pub const ANCHOR_X: f64 = 33.0;
pub const ANCHOR_Z: f64 = 46.0;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 33.0;
pub const SUPPRESS_HALF_Z: f64 = 48.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 49;
pub const HEIGHT: i32 = 41;

/// Clockwise turn (degrees, east toward south) of the square model onto the outline's long axis.
const TURN_DEG: f64 = 67.3;
/// Centre of the outline's bounding rectangle in the square frame (x along the long axis, z across), m.
const PIVOT: (f64, f64) = (44.3, 16.1);
/// The building is drawn from x = 0 and moved this far from the front line of the outline before turning.
const SHIFT_X: i32 = 1;

const G: i32 = GROUND_Y;
/// Plan cells: x 0..LEN (front to rear), z 0..WID.
const LEN: i32 = 87;
const WID: i32 = 32;
/// The front corner x <= 4, z <= 4 lies outside the mapped outline.
const CUT: i32 = 4;
/// Cell column of the facade axis, and the auditorium dome centre (corner coordinates).
const AXIS_Z: i32 = 18;
const DOME_C: (f64, f64) = (29.5, 16.0);
/// Wall tops (m above ground) of the front block, towers, stage house, annexes and rear block.
const H_FRONT: i32 = 19;
const H_TOWER: i32 = 25;
const H_STAGE: i32 = 24;
const H_ANNEX: i32 = 13;
const H_REAR: i32 = 15;
/// Section limits along x (last cell of the front block, auditorium and stage house).
const FRONT_END: i32 = 13;
const AUD_END: i32 = 44;
const STAGE_END: i32 = 76;
/// Cells (x) of the central risalit of the long sides, and its attic height above the cornice.
const RIS: (i32, i32) = (24, 35);
const RIS_UP: i32 = 1;
/// Flat deck of the auditorium roof: the layer of its top blocks above the cornice.
const AUD_RISE: i32 = 2;
/// Tower cupola centres (square frame, corner coordinates).
const TOWER_C: [(f64, f64); 2] = [(3.0, 8.0), (3.0, 29.0)];

const ROOF: Block = DEEPSLATE_TILES;
const ROOF_SLAB: Block = DEEPSLATE_TILE_SLAB;
const COPPER: Block = WAXED_OXIDIZED_COPPER;
const COPPER_SLAB: Block = WAXED_OXIDIZED_CUT_COPPER_SLAB;

fn put(g: &mut Grid, x: i32, h: i32, z: i32, p: Part) {
    g.set(x, h + G, z, p);
}

fn free(g: &Grid, x: i32, h: i32, z: i32) -> bool {
    g.get(x, h + G, z).is_none()
}

fn glass() -> Part {
    Part::Joined(GRAY_STAINED_GLASS_PANE)
}

fn clear_pane() -> Part {
    Part::Joined(GLASS_PANE)
}

/// Whether the long-side wall row z = 0 / WID - 1 is pulled in by one cell beside the risalit.
fn recessed(x: i32, z: i32) -> bool {
    (z == 0 || z == WID - 1)
        && (FRONT_END + 1..=AUD_END).contains(&x)
        && !(RIS.0..=RIS.1).contains(&x)
}

fn in_plan(x: i32, z: i32) -> bool {
    (0..LEN).contains(&x) && (0..WID).contains(&z) && !(x <= CUT && z <= CUT) && !recessed(x, z)
}

/// Corner tower cell: 6 x 6 at both front corners.
fn tower(x: i32, z: i32) -> bool {
    x <= 5 && ((5..=10).contains(&z) || (26..=31).contains(&z))
}

/// Cell of the central risalit (outer two rows of the long sides).
fn risalit(x: i32, z: i32) -> bool {
    (RIS.0..=RIS.1).contains(&x) && (z <= 1 || z >= WID - 2)
}

/// Wall top of a cell (0 outside the plan).
fn wall_h(x: i32, z: i32) -> i32 {
    if !in_plan(x, z) {
        0
    } else if x <= FRONT_END {
        if tower(x, z) {
            H_TOWER
        } else {
            H_FRONT
        }
    } else if x <= AUD_END {
        if risalit(x, z) {
            H_FRONT + RIS_UP
        } else {
            H_FRONT
        }
    } else if x <= STAGE_END {
        if (2..=WID - 3).contains(&z) {
            H_STAGE
        } else {
            H_ANNEX
        }
    } else {
        H_REAR
    }
}

/// Facade cell of a wall with its top at `top`: bays of five (pilaster, wall, two-wide window, wall).
fn facade(h: i32, m: i32, top: i32) -> Part {
    let win = m == 2 || m == 3;
    if h >= top - 1 {
        return b(SMOOTH_QUARTZ);
    }
    if h == top - 2 {
        return b(if m == 0 { CUT_SANDSTONE } else { SANDSTONE });
    }
    match h {
        0 => b(POLISHED_ANDESITE),
        1 => b(STONE_BRICKS),
        2..=7 => {
            if win && (3..=5).contains(&h) {
                glass()
            } else if win && (h == 2 || h == 6) {
                b(SMOOTH_QUARTZ)
            } else {
                b(if h % 2 == 0 { SANDSTONE } else { CUT_SANDSTONE })
            }
        }
        8 => b(SMOOTH_QUARTZ),
        17 if top > H_FRONT => b(SMOOTH_QUARTZ),
        _ => {
            let (lo, hi) = if h <= 16 {
                (10, 14.min(top - 4))
            } else {
                (19, top - 4)
            };
            let has_windows = hi >= lo;
            if win && has_windows && (lo..=hi).contains(&h) {
                glass()
            } else if win && has_windows && (h == lo - 1 || h == hi + 1) {
                b(SMOOTH_QUARTZ)
            } else if m == 0 {
                b(CUT_SANDSTONE)
            } else {
                b(SMOOTH_SANDSTONE)
            }
        }
    }
}

/// Central risalit of a long side (12 cells): side entrance with a balcony on engaged columns, tall
/// windows above, a quartz attic course.
fn risalit_face(h: i32, x: i32, top: i32) -> Part {
    let dx = x - RIS.0;
    if h >= top - 2 {
        return b(SMOOTH_QUARTZ);
    }
    match h {
        0 => b(POLISHED_ANDESITE),
        1..=4 => match dx {
            5 | 6 => {
                if h <= 3 {
                    b(SPRUCE_PLANKS)
                } else {
                    glass()
                }
            }
            4 | 7 => b(CUT_SANDSTONE),
            3 | 8 => b(QUARTZ_PILLAR),
            1 | 2 | 9 | 10 if h >= 2 => glass(),
            _ => b(STONE_BRICKS),
        },
        5 => b(SMOOTH_QUARTZ),
        6..=12 => match dx {
            3 | 8 => b(QUARTZ_PILLAR),
            5 | 6 if h <= 11 => glass(),
            1 | 2 | 9 | 10 if (7..=11).contains(&h) => glass(),
            4 | 7 | 0 | 11 => b(CUT_SANDSTONE),
            _ => b(SMOOTH_SANDSTONE),
        },
        13 => b(if matches!(dx, 3 | 8) {
            CHISELED_QUARTZ_BLOCK
        } else {
            SMOOTH_QUARTZ
        }),
        14..=17 => match dx {
            5 | 6 if h <= 16 => glass(),
            _ => b(SMOOTH_SANDSTONE),
        },
        _ => b(SMOOTH_QUARTZ),
    }
}

/// Stage house side wall above the annex roof: a string course, tall windows and lunettes over them.
fn stage_face(h: i32, x: i32, top: i32) -> Part {
    let m = (x - AUD_END - 1).rem_euclid(6);
    let inside = (1..=4).contains(&m);
    match h {
        14 => b(SMOOTH_QUARTZ),
        15..=17 if inside => glass(),
        18 if (2..=3).contains(&m) => glass(),
        18 | 19 if inside => b(SMOOTH_QUARTZ),
        _ if h >= top - 1 => b(SMOOTH_QUARTZ),
        _ => b(if m == 0 {
            CUT_SANDSTONE
        } else {
            SMOOTH_SANDSTONE
        }),
    }
}

/// Position in the five-cell bay rhythm along a wall; each tower starts on a pilaster so it reads symmetric.
fn bay(x: i32, z: i32, d: Dir) -> i32 {
    match d {
        Dir::N | Dir::S => x.rem_euclid(5),
        _ if tower(x, z) => (if z <= AXIS_Z { z - 5 } else { z - 26 }) % 5,
        _ => z.rem_euclid(5),
    }
}

/// All outer walls: wherever a cell is taller than a neighbour, its wall shows on that side.
fn walls(g: &mut Grid) {
    let mut trims: Vec<(i32, i32, i32, Part)> = Vec::new();
    for x in 0..LEN {
        for z in 0..WID {
            let hc = wall_h(x, z);
            if hc == 0 {
                continue;
            }
            put(g, x, -1, z, b(STONE_BRICKS));
            for h in 0..hc {
                let open: Vec<Dir> = Dir::ALL
                    .iter()
                    .copied()
                    .filter(|d| {
                        let (dx, dz) = d.step();
                        wall_h(x + dx, z + dz) <= h
                    })
                    .collect();
                let Some(&d) = open.first() else { continue };
                if open.len() > 1 {
                    // Corner quoins.
                    put(
                        g,
                        x,
                        h,
                        z,
                        b(if h < 8 { CUT_SANDSTONE } else { SMOOTH_QUARTZ }),
                    );
                    continue;
                }
                let along = matches!(d, Dir::N | Dir::S);
                let part = if along && risalit(x, z) {
                    risalit_face(h, x, hc)
                } else if along && hc == H_STAGE && h > H_ANNEX {
                    stage_face(h, x, hc)
                } else {
                    facade(h, bay(x, z, d), hc)
                };
                put(g, x, h, z, part);
                let (dx, dz) = d.step();
                if h == hc - 1 {
                    trims.push((x + dx, h, z + dz, Part::Slab(SMOOTH_QUARTZ_SLAB, true)));
                } else if h == 5 && along && risalit(x, z) && (RIS.0 + 3..=RIS.0 + 8).contains(&x) {
                    // Balcony over the side entrance, with a stone balustrade.
                    trims.push((x + dx, h, z + dz, Part::Slab(SMOOTH_QUARTZ_SLAB, true)));
                    trims.push((x + dx, h + 1, z + dz, Part::Joined(SANDSTONE_WALL)));
                } else if h == 8 && !risalit(x, z) {
                    trims.push((x + dx, h, z + dz, Part::Slab(SMOOTH_QUARTZ_SLAB, false)));
                }
            }
        }
    }
    for (x, h, z, p) in trims {
        if free(g, x, h, z) {
            put(g, x, h, z, p);
        }
    }
}

/// One cell of a slab-stepped roof plane: half a block of rise per cell inward, `d` cells from the
/// eaves, flat after `cap` blocks. Full blocks below, a slab on every odd step.
#[allow(clippy::too_many_arguments)]
fn roof_cell(g: &mut Grid, x: i32, z: i32, h0: i32, d: i32, cap: i32, full: Block, slab: Block) {
    let t = 1 + d.min(2 * cap);
    let top = h0 + (t - 1) / 2;
    for h in h0..top {
        put(g, x, h, z, b(full));
    }
    put(
        g,
        x,
        top,
        z,
        if t % 2 == 1 {
            Part::Slab(slab, false)
        } else {
            b(full)
        },
    );
}

/// Gentle gable over the stage house, ridge along x.
fn stage_roof(g: &mut Grid) {
    for x in AUD_END + 1..=STAGE_END {
        for z in 2..=WID - 3 {
            let d = (z - 2).min(WID - 3 - z);
            roof_cell(g, x, z, H_STAGE, d, 4, ROOF, ROOF_SLAB);
        }
    }
}

/// Low lean-to roofs of the stage annexes and the rear block, a slab-stepped hip.
fn lower_roofs(g: &mut Grid) {
    for x in AUD_END + 1..=STAGE_END {
        for (outer, inner) in [(0, 1), (WID - 1, WID - 2)] {
            put(g, x, H_ANNEX, outer, Part::Slab(ROOF_SLAB, false));
            put(g, x, H_ANNEX, inner, b(ROOF));
        }
    }
    for x in STAGE_END + 1..LEN {
        for z in 0..WID {
            let d = (x - STAGE_END - 1).min(LEN - 1 - x).min(z).min(WID - 1 - z);
            roof_cell(g, x, z, H_REAR, d, 3, ROOF, ROOF_SLAB);
        }
    }
}

/// Front block roof deck behind the crown, with a stone balustrade on its open edges.
fn front_roof(g: &mut Grid) {
    for x in 0..=FRONT_END {
        for z in 0..WID {
            if !in_plan(x, z) || tower(x, z) {
                continue;
            }
            put(g, x, H_FRONT, z, b(ROOF));
            let edge = Dir::ALL.iter().any(|d| {
                let (dx, dz) = d.step();
                wall_h(x + dx, z + dz) == 0
            });
            if edge && x > 0 {
                put(g, x, H_FRONT + 1, z, Part::Joined(SANDSTONE_WALL));
            }
        }
    }
}

/// Auditorium roof: slab-stepped slopes down both long sides to a flat deck that carries the drum,
/// and a small gable crowning each risalit.
fn auditorium_roof(g: &mut Grid) {
    for x in FRONT_END + 1..=AUD_END {
        for z in 0..WID {
            if !in_plan(x, z) || wall_h(x, z) > H_FRONT {
                continue;
            }
            let lo = if in_plan(x, 0) { 0 } else { 1 };
            let hi = if in_plan(x, WID - 1) {
                WID - 1
            } else {
                WID - 2
            };
            roof_cell(
                g,
                x,
                z,
                H_FRONT,
                (z - lo).min(hi - z),
                AUD_RISE,
                ROOF,
                ROOF_SLAB,
            );
        }
    }
    // Risalit gables: quartz, two cells thick, rising half a block per cell from each end.
    for x in RIS.0..=RIS.1 {
        let k = (x - RIS.0).min(RIS.1 - x);
        let top = H_FRONT + RIS_UP + k / 2;
        for z in [0, 1, WID - 2, WID - 1] {
            for h in H_FRONT + RIS_UP..top {
                put(g, x, h, z, b(SMOOTH_QUARTZ));
            }
            put(
                g,
                x,
                top,
                z,
                if k % 2 == 1 {
                    Part::Slab(SMOOTH_QUARTZ_SLAB, false)
                } else {
                    b(SMOOTH_QUARTZ)
                },
            );
        }
    }
}

/// Curved baroque crown over the loggia, two cells thick: half-blocks of height per offset from
/// the axis, a tall bell in the middle, concave shoulders and a scroll pier with a gilded ball at each end.
fn crown(g: &mut Grid) {
    const HALF: [i32; 8] = [18, 18, 17, 16, 14, 11, 8, 11];
    for d in -7i32..=7 {
        let z = AXIS_Z + d;
        let hu = HALF[d.unsigned_abs() as usize];
        for h in 0..hu / 2 {
            let top = h == hu / 2 - 1 && hu % 2 == 0;
            put(
                g,
                0,
                H_FRONT + h,
                z,
                b(if top { SMOOTH_QUARTZ } else { CUT_SANDSTONE }),
            );
            put(
                g,
                1,
                H_FRONT + h,
                z,
                b(if top { SMOOTH_QUARTZ } else { SMOOTH_SANDSTONE }),
            );
        }
        if hu % 2 == 1 {
            put(
                g,
                0,
                H_FRONT + hu / 2,
                z,
                Part::Slab(SMOOTH_QUARTZ_SLAB, false),
            );
            put(
                g,
                1,
                H_FRONT + hu / 2,
                z,
                Part::Slab(SMOOTH_QUARTZ_SLAB, false),
            );
        }
    }
    // Cartouche and round windows in the bell, gilded balls on the scroll piers.
    put(g, 0, H_FRONT + 3, AXIS_Z, b(GOLD_BLOCK));
    put(g, 0, H_FRONT + 4, AXIS_Z, b(GOLD_BLOCK));
    for dz in [-1, 1] {
        put(g, 0, H_FRONT + 4, AXIS_Z + dz, b(QUARTZ_BLOCK));
        put(g, 0, H_FRONT + 5, AXIS_Z + dz, glass());
    }
    for d in [-7, 7] {
        put(g, 1, H_FRONT + 6, AXIS_Z + d, b(GOLD_BLOCK));
    }
}

/// Offsets from the facade axis inside the three entrance and loggia bays: -5..-3, -1..1, 3..5.
fn in_bay(d: i32) -> bool {
    matches!(d.abs(), 0 | 1 | 3..=5)
}

/// A statue niche two cells deep in the front wall, backed by the wall behind: pedestal, a white
/// figure, an arched head. `fill` first makes the wall solid behind it (towers are hollow).
fn niche(g: &mut Grid, z: i32, fill: bool) {
    if fill {
        for zz in z - 1..=z + 1 {
            for h in 9..=13 {
                for x in 0..=2 {
                    put(g, x, h, zz, b(SMOOTH_SANDSTONE));
                }
                put(
                    g,
                    0,
                    h,
                    zz,
                    b(if h == 13 {
                        SMOOTH_QUARTZ
                    } else {
                        CUT_SANDSTONE
                    }),
                );
            }
        }
    }
    for h in 9..=12 {
        g.clear(0, h + G, z);
        g.clear(1, h + G, z);
    }
    put(g, 1, 9, z, b(CUT_SANDSTONE));
    put(g, 1, 10, z, b(QUARTZ_BLOCK));
    put(g, 1, 11, z, b(QUARTZ_PILLAR));
    put(g, 1, 12, z, Part::Slab(SMOOTH_QUARTZ_SLAB, false));
    put(g, 0, 12, z, Part::Slab(SMOOTH_QUARTZ_SLAB, true));
}

/// Front: three entrances, first-floor loggia of four columns, back wall with tall windows,
/// entablature, the crown and statue niches.
fn front(g: &mut Grid) {
    // Entrances: openings cut in the rusticated wall with rounded heads, doors set back one cell.
    for d in -5..=5 {
        if !in_bay(d) {
            continue;
        }
        let z = AXIS_Z + d;
        for h in 1..=5 {
            g.clear(0, h + G, z);
            put(g, 1, h, z, if h <= 3 { b(SPRUCE_PLANKS) } else { glass() });
        }
        if matches!(d.abs(), 1 | 3 | 5) {
            put(g, 0, 5, z, Part::Slab(SMOOTH_QUARTZ_SLAB, true));
        }
    }
    // Loggia opening, deck, ceiling and the back wall with its windows.
    for d in -6..=6 {
        let z = AXIS_Z + d;
        for h in 7..=16 {
            g.clear(0, h + G, z);
        }
        for x in 1..=4 {
            put(g, x, 6, z, b(SMOOTH_SANDSTONE));
            put(g, x, 17, z, b(SMOOTH_QUARTZ));
        }
        put(g, 0, 17, z, b(SMOOTH_QUARTZ));
        for h in 7..=16 {
            let bay = in_bay(d);
            let part = if bay && (8..=14).contains(&h) {
                glass()
            } else if h == 15 {
                b(SMOOTH_QUARTZ)
            } else {
                b(SANDSTONE)
            };
            put(g, 4, h, z, part);
        }
    }
    // Piers at the ends of the loggia.
    for d in [-7, 7] {
        for h in 7..=16 {
            for x in 0..=4 {
                put(
                    g,
                    x,
                    h,
                    AXIS_Z + d,
                    b(if h % 4 == 3 {
                        SMOOTH_QUARTZ
                    } else {
                        CUT_SANDSTONE
                    }),
                );
            }
        }
    }
    // Four columns with bases and capitals, balustrade between them.
    for d in [-6, -2, 2, 6] {
        let z = AXIS_Z + d;
        put(g, 0, 7, z, b(SMOOTH_QUARTZ));
        for h in 8..=15 {
            put(g, 0, h, z, b(QUARTZ_PILLAR));
        }
        put(g, 0, 16, z, b(CHISELED_QUARTZ_BLOCK));
    }
    for d in -5..=5 {
        if !matches!(d, -2 | 2) {
            put(g, 0, 7, AXIS_Z + d, Part::Joined(SANDSTONE_WALL));
        }
    }
    crown(g);
    // Statue niches in both end piers and in the front face of each tower.
    for z in [AXIS_Z - 7, AXIS_Z + 7] {
        niche(g, z, false);
    }
    for c in TOWER_C {
        niche(g, c.1 as i32, true);
    }
}

/// Distance from a cell centre to a continuous centre.
fn dist(x: i32, z: i32, c: (f64, f64)) -> f64 {
    (f64::from(x) + 0.5 - c.0).hypot(f64::from(z) + 0.5 - c.1)
}

/// Where a square-frame point (corner coordinates, before the shift) lands in the turned grid.
fn to_world(anchor: (f64, f64), p: (f64, f64)) -> (f64, f64) {
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    let (a, bb) = (p.0 + f64::from(SHIFT_X) - PIVOT.0, p.1 - PIVOT.1);
    (anchor.0 + c * a - s * bb, anchor.1 + s * a + c * bb)
}

/// A solid of revolution on layer `h0`: per layer a radius up to which it is a full block and a larger
/// one up to which a bottom slab is placed (a smooth stepped profile without stairs).
fn lathe(g: &mut Grid, c: (f64, f64), h0: i32, layers: &[(f64, f64, Block, Block)]) {
    for (k, &(full, slab, blk, slab_blk)) in layers.iter().enumerate() {
        let r = full.max(slab).ceil() as i32 + 1;
        for x in c.0 as i32 - r..=c.0 as i32 + r {
            for z in c.1 as i32 - r..=c.1 as i32 + r {
                let d = dist(x, z, c);
                if d <= full {
                    put(g, x, h0 + k as i32, z, b(blk));
                } else if d <= slab {
                    put(g, x, h0 + k as i32, z, Part::Slab(slab_blk, false));
                }
            }
        }
    }
}

/// Sector fraction (0..1) of a cell around a centre, for `n` windows or pilasters round the turn.
fn sector(x: i32, z: i32, c: (f64, f64), n: f64) -> f64 {
    let a = (f64::from(z) + 0.5 - c.1).atan2(f64::from(x) + 0.5 - c.0);
    (a.rem_euclid(TAU) / TAU * n).fract()
}

/// Low copper dome on a windowed drum over the auditorium, with a glazed lantern, in the world grid.
fn great_dome(g: &mut Grid, c: (f64, f64)) {
    const R_OUT: f64 = 11.5;
    const RISE: f64 = 7.0;
    let base = H_FRONT + AUD_RISE + 1;
    // Drum: quartz plinth, pilasters and windows, a projecting quartz cornice, solid inside.
    for x in c.0 as i32 - 14..=c.0 as i32 + 14 {
        for z in c.1 as i32 - 14..=c.1 as i32 + 14 {
            let d = dist(x, z, c);
            if d > R_OUT + 1.0 {
                continue;
            }
            let s = sector(x, z, c, 24.0);
            for k in 0..4 {
                let p = if d <= R_OUT {
                    match k {
                        0 | 3 => b(SMOOTH_QUARTZ),
                        _ if d <= R_OUT - 2.0 => b(SMOOTH_SANDSTONE),
                        _ if (0.25..0.75).contains(&s) && d > R_OUT - 1.5 => glass(),
                        _ => b(if (0.1..0.9).contains(&s) {
                            SMOOTH_SANDSTONE
                        } else {
                            CUT_SANDSTONE
                        }),
                    }
                } else if k == 0 || k == 3 {
                    Part::Slab(SMOOTH_QUARTZ_SLAB, k == 3)
                } else {
                    continue;
                };
                put(g, x, base + k, z, p);
            }
        }
    }
    // Shell: an ellipse of revolution, one slab step per half block.
    let r_at = |y: f64| 10.8 * (1.0 - (y / RISE).powi(2)).max(0.0).sqrt();
    let layers: Vec<_> = (0..RISE as usize)
        .map(|k| {
            (
                r_at(k as f64 + 1.0),
                r_at(k as f64 + 0.5),
                COPPER,
                COPPER_SLAB,
            )
        })
        .collect();
    let dome0 = base + 4;
    lathe(g, c, dome0, &layers);
    // Lantern: ring of eight quartz posts and panes, a copper cap, gilded ball and rod.
    let top = dome0 + RISE as i32;
    for x in c.0 as i32 - 3..=c.0 as i32 + 3 {
        for z in c.1 as i32 - 3..=c.1 as i32 + 3 {
            let d = dist(x, z, c);
            if (1.2..2.1).contains(&d) {
                let post = (sector(x, z, c, 8.0) - 0.5).abs() > 0.4;
                for h in top - 1..top + 3 {
                    put(
                        g,
                        x,
                        h,
                        z,
                        if post { b(SMOOTH_QUARTZ) } else { clear_pane() },
                    );
                }
            }
        }
    }
    lathe(
        g,
        c,
        top + 3,
        &[
            (2.4, 2.9, COPPER, COPPER_SLAB),
            (1.4, 1.9, COPPER, COPPER_SLAB),
            (0.6, 0.9, COPPER, COPPER_SLAB),
        ],
    );
    let (cx, cz) = (c.0 as i32, c.1 as i32);
    put(g, cx, top + 6, cz, b(GOLD_BLOCK));
    put(g, cx, top + 7, cz, b(LIGHTNING_ROD));
}

/// Tower cupola: quartz plinth, a ring of panes, a cornice, an onion-shaped copper bell, lantern, gilded ball.
fn cupola(g: &mut Grid, c: (f64, f64)) {
    let h0 = H_TOWER + 1;
    let q = (SMOOTH_QUARTZ, SMOOTH_QUARTZ_SLAB);
    let cu = (COPPER, COPPER_SLAB);
    let rows: [(f64, f64, (Block, Block)); 11] = [
        (2.7, 3.2, q),
        (2.4, 2.4, q),
        (2.4, 2.4, q),
        (2.6, 3.0, q),
        (2.6, 3.0, cu),
        (2.7, 2.9, cu),
        (2.3, 2.6, cu),
        (1.8, 2.1, cu),
        (1.3, 1.6, cu),
        (0.9, 1.1, cu),
        (0.5, 0.7, cu),
    ];
    let layers: Vec<_> = rows
        .iter()
        .map(|&(f, s, (blk, sl))| (f, s, blk, sl))
        .collect();
    lathe(g, c, h0, &layers);
    // Windows in the drum: a ring of panes between quartz posts (inner part stays solid).
    for x in c.0 as i32 - 3..=c.0 as i32 + 3 {
        for z in c.1 as i32 - 3..=c.1 as i32 + 3 {
            let d = dist(x, z, c);
            if (1.5..2.5).contains(&d) && (sector(x, z, c, 8.0) - 0.5).abs() < 0.4 {
                for h in h0 + 1..=h0 + 2 {
                    put(g, x, h, z, glass());
                }
            }
        }
    }
    let (cx, cz) = (c.0 as i32, c.1 as i32);
    for h in h0 + 11..h0 + 13 {
        put(g, cx, h, cz, glass());
    }
    put(g, cx, h0 + 13, cz, b(GOLD_BLOCK));
    put(g, cx, h0 + 14, cz, b(LIGHTNING_ROD));
}

/// Moves a grid `SHIFT_X` cells toward the rear.
fn shifted(g: &Grid) -> Grid {
    let mut out = Grid::default();
    for (&(x, y, z), &p) in &g.cells {
        out.set(x + SHIFT_X, y, z, p);
    }
    out
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    walls(&mut g);
    front_roof(&mut g);
    auditorium_roof(&mut g);
    stage_roof(&mut g);
    lower_roofs(&mut g);
    front(&mut g);
    // Flat decks that carry the tower cupolas.
    for c in TOWER_C {
        for x in 0..=5 {
            for z in c.1 as i32 - 3..c.1 as i32 + 3 {
                put(&mut g, x, H_TOWER, z, b(ROOF));
            }
        }
    }
    let (mut world, anchor) = turn(&shifted(&g), TURN_DEG, PIVOT);
    debug_assert!(
        (anchor.0 - ANCHOR_X).abs() < 0.01 && (anchor.1 - ANCHOR_Z).abs() < 0.01,
        "anchor moved: {anchor:?}"
    );
    tie_small(&mut world, GROUND_Y, 8);
    // Round parts go straight into the world grid around their turned centres.
    great_dome(&mut world, to_world(anchor, DOME_C));
    for c in TOWER_C {
        cupola(&mut world, to_world(anchor, c));
    }
    finish(&world)
}
