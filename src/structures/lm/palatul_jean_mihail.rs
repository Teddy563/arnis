//! Palatul Jean Mihail / Palatul Constantin Mihail, today the Muzeul de Artă Craiova (Q18545117) at one
//! block per metre, x east, y up, z south.
//!
//! The 1898-1907 French neo-Baroque palace of Paul Gottereau on Calea Unirii 15, Craiova (OSM way 292832237,
//! about 44 x 26 m with the projecting centre bay). Two storeys of cream-white stucco under a steep zinc
//! mansard with oeil-de-boeuf dormers; a central pavilion bay with paired columns, a balcony, an arched
//! portal and a tall pyramidal slate-grey roof with a dormer; four corner pavilions with their own
//! pyramidal roofs and finials. Heights are estimated from Commons photos (floor-to-cornice ~13 m, centre
//! roof ~24 m with its finial, "est."); the plan comes from the OSM outline.
//!
//! The front (centre bay, entrance and the garden with Aman's bust) faces the east-north-east; the long axis
//! runs 83.6 degrees east toward south (almost north-south). The model is built square with the long axis
//! along +x and the front toward -z, then turned 83.6 degrees by `kit::turn`. Cells stay about one metre
//! inside the mapped outline.

use super::kit::*;

/// Centroid of the mapped outline: the point the turn pivot is pinned to.
pub const LAT: f64 = 44.3191873;
pub const LON: f64 = 23.7952756;
/// OSM elements the model replaces besides those tagged `wikidata=Q18545117`.
pub const OSM_IDS: &[(&str, u64)] = &[];
/// Model XZ that lands on (`LAT`, `LON`): the turn pivot (17, 21) moved one cell west to centre the mapped outline.
pub const ANCHOR_X: f64 = 16.0;
pub const ANCHOR_Z: f64 = 21.0;
/// Model layer at ground level (the foundation layer sits below).
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 26.0;
pub const SUPPRESS_HALF_Z: f64 = 30.0;
/// Farthest model cell from the anchor (m), and the height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 28;
pub const HEIGHT: i32 = 26;

/// Clockwise turn (degrees, east toward south) of the square model onto the outline's axis.
const TURN_DEG: f64 = 83.6;
/// Square frame: model x = u + OX, z = v + OZ; u along the long axis, v toward the rear (front is -v).
const OX: i32 = 24;
const OZ: i32 = 16;

/// Main block cells (inclusive): u along the front, v front to rear (outline minus about a metre).
const MAIN_U: (i32, i32) = (-19, 23);
const MAIN_V: (i32, i32) = (-8, 12);
/// Central bay (projects 3 cells at the front) and the footprint of its pyramid roof.
const BAY_U: (i32, i32) = (-3, 6);
const BAY_V: (i32, i32) = (-11, -8);
const BAY_ROOF_V: (i32, i32) = (-11, -2);
/// Corner pavilions: 9 x 9 cells at the four corners of the main block.
const PAV: i32 = 9;

/// Heights above the ground layer (m): wall top / cornice, mansard deck, string course.
const CORNICE: i32 = 12;
const DECK: i32 = 16;
const STRING: i32 = 6;

const WALL: Block = SMOOTH_QUARTZ;
const RUSTIC: Block = QUARTZ_BRICKS;
const TRIM: Block = SMOOTH_SANDSTONE;
const GLASS: Block = TINTED_GLASS;
const ROOF: Block = SMOOTH_STONE;
const ROOF_EDGE: Block = POLISHED_ANDESITE;

type Rect = ((i32, i32), (i32, i32));

fn y(h: i32) -> i32 {
    GROUND_Y + h
}

fn in_rect(u: i32, v: i32, r: Rect) -> bool {
    u >= r.0 .0 && u <= r.0 .1 && v >= r.1 .0 && v <= r.1 .1
}

/// Plan occupancy: main block plus the central bay.
fn plan(u: i32, v: i32) -> bool {
    in_rect(u, v, (MAIN_U, MAIN_V)) || in_rect(u, v, (BAY_U, BAY_V))
}

/// Steps from a plan cell until the plan ends going one way.
fn run(u: i32, v: i32, du: i32, dv: i32) -> i32 {
    let mut n = 0;
    while plan(u + du * n, v + dv * n) {
        n += 1;
    }
    n
}

const DIRS: [(i32, i32); 4] = [(0, -1), (0, 1), (-1, 0), (1, 0)];

/// Directions in which a cell touches the outside, as (du, dv).
fn outside_dirs(u: i32, v: i32) -> Vec<(i32, i32)> {
    DIRS.into_iter()
        .filter(|&(du, dv)| !plan(u + du, v + dv))
        .collect()
}

/// Wall depth: 0 on the outer skin, 1 behind it, larger inside.
fn depth(u: i32, v: i32) -> i32 {
    DIRS.into_iter()
        .map(|(du, dv)| run(u, v, du, dv) - 1)
        .min()
        .unwrap_or(0)
}

/// The four corner pavilions as (u0, u1, v0, v1).
fn pavilions() -> [(i32, i32, i32, i32); 4] {
    let (u0, u1) = (MAIN_U.0, MAIN_U.1 - PAV + 1);
    let (v0, v1) = (MAIN_V.0, MAIN_V.1 - PAV + 1);
    [(u0, v0), (u1, v0), (u0, v1), (u1, v1)].map(|(a, c)| (a, a + PAV - 1, c, c + PAV - 1))
}

fn pavilion(u: i32, v: i32) -> Option<(i32, i32, i32, i32)> {
    pavilions()
        .into_iter()
        .find(|&(u0, u1, v0, v1)| in_rect(u, v, ((u0, u1), (v0, v1))))
}

/// Inset of a cell from a rectangle's edge (Chebyshev), 0 on the edge ring.
fn inset(u: i32, v: i32, u0: i32, u1: i32, v0: i32, v1: i32) -> i32 {
    (u - u0).min(u1 - u).min(v - v0).min(v1 - v)
}

/// First cell of each 2-wide window pair along a wing: pairs every 4 cells, one in from the pier at the end.
fn pair_start(u: i32) -> bool {
    if u < BAY_U.0 {
        (u - MAIN_U.0).rem_euclid(4) == 1
    } else if u > BAY_U.1 {
        (u - (BAY_U.1 + 1)).rem_euclid(4) == 1
    } else {
        false
    }
}

/// Whether a skin cell on a front/rear face (position `u`) is in a window pair.
fn window_u(u: i32, rear: bool) -> bool {
    if (BAY_U.0..=BAY_U.1).contains(&u) {
        return rear && matches!(u, -2 | -1 | 4 | 5);
    }
    pair_start(u) || pair_start(u - 1)
}

/// Window pairs on the end faces (v along the face).
fn window_v(v: i32) -> bool {
    matches!((v - MAIN_V.0).rem_euclid(4), 1 | 2)
}

/// Top layer (height) of the roof over a plan cell.
fn roof_top(u: i32, v: i32) -> i32 {
    if in_rect(u, v, (BAY_U, BAY_ROOF_V)) {
        // centre pyramid: about 2.3 m up per metre in (photo)
        return CORNICE + 1 + 23 * inset(u, v, BAY_U.0, BAY_U.1, BAY_ROOF_V.0, BAY_ROOF_V.1) / 10;
    }
    if let Some((u0, u1, v0, v1)) = pavilion(u, v) {
        return CORNICE + 1 + inset(u, v, u0, u1, v0, v1) * 2;
    }
    match inset(u, v, MAIN_U.0, MAIN_U.1, MAIN_V.0, MAIN_V.1) {
        0 => CORNICE + 1,
        1 => CORNICE + 3,
        _ => DECK,
    }
}

fn body(g: &mut Grid) {
    for v in MAIN_V.0 - 4..=MAIN_V.1 + 1 {
        for u in MAIN_U.0 - 1..=MAIN_U.1 + 1 {
            if !plan(u, v) {
                continue;
            }
            let (x, z) = (u + OX, v + OZ);
            // foundation under every covered column
            g.set(x, y(0) - 1, z, b(STONE_BRICKS));
            let d = depth(u, v);
            for h in 0..=CORNICE {
                if d > 1 && h != CORNICE {
                    continue;
                }
                let blk = if h == CORNICE || h == STRING {
                    TRIM
                } else if h < STRING && h % 2 == 1 {
                    RUSTIC
                } else {
                    WALL
                };
                // hollow body: the ceiling inside is plain
                g.set(x, y(h), z, b(if d > 1 { ROOF } else { blk }));
            }
            // roof, solid up to its top layer
            let top = roof_top(u, v);
            for h in CORNICE + 1..=top {
                g.set(
                    x,
                    y(h),
                    z,
                    b(if h == top && top == DECK {
                        ROOF_EDGE
                    } else {
                        ROOF
                    }),
                );
            }
            let outs = outside_dirs(u, v);
            if d == 0 && outs.len() == 1 {
                window(g, u, v, outs[0]);
            }
        }
    }
}

/// Cuts a window recess into a skin cell: the skin cell is removed and tinted glass sits in the cell behind.
/// Ground windows h2..4 with sill (h1) and cap (h5), upper windows h8..10 with sill (h7) and lintel (h11).
fn window(g: &mut Grid, u: i32, v: i32, out: (i32, i32)) {
    let ok = match out {
        (0, -1) => !in_rect(u, v, (BAY_U, BAY_V)) && window_u(u, false),
        (0, 1) => window_u(u, true),
        _ => window_v(v) && !in_rect(u, v, ((BAY_U.0 - 1, BAY_U.1 + 1), BAY_V)),
    };
    if !ok || (out.0 == 0 && (u == MAIN_U.0 || u == MAIN_U.1)) {
        return;
    }
    let (x, z) = (u + OX, v + OZ);
    for h in [2, 3, 4, 8, 9, 10] {
        g.clear(x, y(h), z);
        g.set(x - out.0, y(h), z - out.1, b(GLASS));
    }
    for h in [1, 5, 7, 11] {
        g.set(x, y(h), z, b(TRIM));
        g.set(x - out.0, y(h), z - out.1, b(TRIM));
    }
}

/// Oeil-de-boeuf dormers on the front and rear mansards (between the pavilions) and finials.
fn roof_details(g: &mut Grid) {
    let h0 = CORNICE + 2;
    for v in [MAIN_V.0, MAIN_V.1] {
        for a in MAIN_U.0..MAIN_U.1 {
            if !pair_start(a) || pavilion(a - 1, v).is_some() || pavilion(a + 2, v).is_some() {
                continue;
            }
            let (x, z) = (a + OX, v + OZ);
            for dx in -1..=2 {
                g.set(x + dx, y(h0), z, b(WALL));
            }
            g.set(x - 1, y(h0 + 1), z, b(WALL));
            g.set(x, y(h0 + 1), z, b(GLASS));
            g.set(x + 1, y(h0 + 1), z, b(GLASS));
            g.set(x + 2, y(h0 + 1), z, b(WALL));
            g.set(x, y(h0 + 2), z, b(WALL));
            g.set(x + 1, y(h0 + 2), z, b(WALL));
        }
    }
    // pavilion finials: a gold block and a rod on each apex
    for (u0, u1, v0, v1) in pavilions() {
        let (cu, cv) = ((u0 + u1) / 2, (v0 + v1) / 2);
        let top = roof_top(cu, cv);
        let (x, z) = (cu + OX, cv + OZ);
        g.set(x, y(top + 1), z, b(GOLD_BLOCK));
        g.set(x, y(top + 2), z, b(LIGHTNING_ROD));
    }
    // centre roof: a small cap and two finials on the 2x2 apex
    let (cu, cv) = (BAY_U.0 + 4, BAY_ROOF_V.0 + 4);
    let top = roof_top(cu, cv);
    for (du, dv) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        g.set(cu + du + OX, y(top + 1), cv + dv + OZ, b(ROOF_EDGE));
    }
    for (du, dv) in [(0, 0), (1, 1)] {
        g.set(cu + du + OX, y(top + 2), cv + dv + OZ, b(GOLD_BLOCK));
        g.set(cu + du + OX, y(top + 3), cv + dv + OZ, b(LIGHTNING_ROD));
    }
}

/// The central bay: arched portal and steps, balcony on paired columns, tall arched window, roof dormer.
fn centre_bay(g: &mut Grid) {
    let (v_front, v_bal) = (BAY_V.0, BAY_V.0 - 1);
    let cx = |u: i32| u + OX;
    let cz = |v: i32| v + OZ;
    // portal u 0..3, h1..4 (arch cap h5 on the middle two), dark door set back two cells
    for u in 0..=3 {
        for v in v_front..=v_front + 1 {
            for h in 1..=4 {
                g.clear(cx(u), y(h), cz(v));
            }
        }
        g.set(cx(u), y(0), cz(v_front + 2), b(WALL));
        for h in 1..=4 {
            g.set(cx(u), y(h), cz(v_front + 2), b(GLASS));
        }
    }
    for u in 1..=2 {
        for v in v_front..=v_front + 1 {
            g.clear(cx(u), y(5), cz(v));
        }
        g.set(cx(u), y(5), cz(v_front + 2), b(GLASS));
    }
    // steps up to the portal
    for u in 0..=3 {
        g.set(cx(u), y(0), cz(v_bal), stair(SMOOTH_QUARTZ_STAIRS, Dir::S));
    }
    // balcony slab at the string course, paired columns, entablature, iron balustrade
    for u in -2..=5 {
        g.set(
            cx(u),
            y(STRING),
            cz(v_bal),
            Part::Slab(SMOOTH_QUARTZ_SLAB, false),
        );
        g.set(cx(u), y(CORNICE), cz(v_bal), b(TRIM));
    }
    for u in [-2, -1, 4, 5] {
        for h in STRING + 1..CORNICE {
            g.set(cx(u), y(h), cz(v_bal), b(QUARTZ_PILLAR));
        }
    }
    for u in 0..=3 {
        g.set(cx(u), y(STRING + 1), cz(v_bal), Part::Joined(IRON_BARS));
    }
    // tall arched window behind the columns, u 0..3, h8..10 (arch cap h11 on the middle two)
    for u in 0..=3 {
        for h in 8..=10 {
            g.clear(cx(u), y(h), cz(v_front));
            g.set(cx(u), y(h), cz(v_front + 1), b(GLASS));
        }
    }
    for u in 1..=2 {
        g.clear(cx(u), y(11), cz(v_front));
        g.set(cx(u), y(11), cz(v_front + 1), b(GLASS));
    }
    // dormer in the pyramid roof above the window, with its window and a slab cap
    for u in 0..=3 {
        for h in CORNICE + 1..=CORNICE + 4 {
            g.set(cx(u), y(h), cz(v_front), b(WALL));
            g.set(cx(u), y(h), cz(v_front + 1), b(WALL));
        }
        g.set(
            cx(u),
            y(CORNICE + 5),
            cz(v_front),
            Part::Slab(CUT_SANDSTONE_SLAB, false),
        );
    }
    for u in 1..=2 {
        for h in CORNICE + 2..=CORNICE + 3 {
            g.set(cx(u), y(h), cz(v_front), b(GLASS));
        }
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    body(&mut g);
    centre_bay(&mut g);
    roof_details(&mut g);
    // the pivot lands at (17, 21); the anchor sits one cell west of it (fpcheck best shift)
    let (world, _) = turn(&g, TURN_DEG, (f64::from(OX), f64::from(OZ)));
    finish(&world)
}
