//! Pantheon (Rome, Q99309) at one block per metre, x east, y up, z south.
//!
//! The rotunda (inner diameter and height to the oculus 43.3 m, oculus 8.2 m; outer drum about 58 m
//! with three cornices; seven step rings at the base of the dome; lead-grey dome), the tall
//! intermediate block with its second pediment, and the octastyle portico (16 grey granite
//! columns of 11.9 m with white capitals, entablature with the AGRIPPA inscription, pediment, grey
//! roof). Sources: Wikipedia "Pantheon, Rome" (rotunda 43.3 m, oculus 8.2 m, portico 16 columns
//! 11.9 m, portico about 33 x 15.5 m), OSM relation 3374342 and parts for the outline.
//!
//! The portico front looks north-north-west: the OSM pronaos outline (relation 3373279) runs 3.6
//! degrees counter-clockwise from east-west. The square part (block + portico) is built in a frame
//! with u east and the front toward -z, then turned by `kit::turn`; the rotunda and the columns
//! are drawn directly into the world grid around the turned rotunda centre, so they stay clean.

use super::kit::*;
use std::f64::consts::TAU;

/// Point on the ground the model anchor is pinned to: the rotunda centre (OSM drum circle centre).
pub const LAT: f64 = 41.8985549;
pub const LON: f64 = 12.4768335;
/// OSM building parts of the Pantheon that carry no wikidata tag.
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 23840631),
    ("relation", 3373281),
    ("relation", 3373283),
    ("relation", 3373286),
    ("way", 30967221),
    ("way", 251373429),
    ("way", 251373435),
    ("way", 251373430),
    ("way", 251373432),
    ("relation", 3373289),
    ("way", 251373431),
    ("way", 251373433),
    ("relation", 3373284),
    ("relation", 3373285),
    ("relation", 3373316),
    ("way", 251373427),
    ("way", 245621144),
    ("relation", 3373282),
    ("relation", 3373280),
    ("relation", 3373088),
    ("relation", 3373279),
    ("relation", 3374343),
    ("way", 251373434),
    ("way", 251373451),
    ("way", 251373449),
    ("relation", 3373288),
    ("relation", 3373287),
];
/// Model XZ of the rotunda centre (checked in `build`).
pub const ANCHOR_X: f64 = 31.0;
pub const ANCHOR_Z: f64 = 53.0;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 2;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 31.0;
pub const SUPPRESS_HALF_Z: f64 = 50.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 52;
pub const HEIGHT: i32 = 44;

/// Clockwise turn (degrees, east toward south) of the square frame onto the real bearing.
const TURN_DEG: f64 = -3.6;
/// Square frame: model x = u + OX, z = OZ - w (u east, w toward the portico front, north), m.
const OX: i32 = 30;
const OZ: i32 = 56;
/// Cells added on every side of the turned grid so the rotunda fits at x, z >= 0.
const PAD: i32 = 3;

/// Layers: ground plinth 0, floor 1 (walking level is the top of layer 1).
const FLOOR: i32 = 1;
/// Rotunda (m): outer drum wall and cornice radii, inner radius (= dome springline height), oculus.
const WALL_R: f64 = 28.2;
const CORNICE_R: f64 = 28.9;
const IN_R: f64 = 21.65;
const OCULUS_R: f64 = 4.1;
/// Cornice layers (tops at 14, 22 and 30 m) and the seven dome step rings above the last one.
const CORNICES: [i32; 3] = [15, 23, 31];
const STEP_FIRST: i32 = 32;
const STEP_LAST: i32 = 38;
const STEP_R0: f64 = 28.0;
/// Outer dome cap: sphere radius and apex height (m above the floor top).
const CAP_RC: f64 = 35.0;
const APEX: f64 = 44.0;
const TOP_LAYER: i32 = 45;

/// Portico (frame metres): stylobate half width, front and back faces, column rows and centres.
const PORT_HALF: f64 = 17.0;
const PORT_FRONT: f64 = 48.0;
const PORT_BACK: f64 = 33.0;
const COL_ROWS: [f64; 3] = [46.0, 41.0, 36.0];
const COL_U: [i32; 8] = [-15, -11, -7, -3, 3, 7, 11, 15];
/// Layers of the column (base, shaft, capital) and the entablature.
const COL_BASE: i32 = 2;
const SHAFT: (i32, i32) = (3, 11);
const CAP_LO: i32 = 12;
const CAP_HI: i32 = 13;
const ARCHITRAVE: i32 = 14;
const FRIEZE: (i32, i32) = (15, 16);
const CORNICE_PORT: i32 = 17;
const PORT_RISE: f64 = 6.0;
/// Intermediate block between portico and rotunda: half width, back, eaves layer, pediment rise.
const BLK_HALF: f64 = 15.0;
const BLK_BACK: f64 = 21.0;
const BLK_EAVE: i32 = 24;
const BLK_RISE: f64 = 5.0;

const WALL: Block = LIGHT_GRAY_TERRACOTTA;
const BAND: Block = WHITE_TERRACOTTA;
const PLINTH: Block = STONE_BRICKS;
const STEP: Block = STONE_BRICKS;
const STEP_SLAB: Block = STONE_BRICK_SLAB;
const LEAD: Block = ANDESITE;
const LEAD_SLAB: Block = ANDESITE_SLAB;
const MARBLE: Block = SMOOTH_QUARTZ;
const MARBLE_SLAB: Block = SMOOTH_QUARTZ_SLAB;
const SHAFT_BLOCK: Block = POLISHED_ANDESITE;
const INSIDE: Block = SMOOTH_SANDSTONE;
const INSIDE_ALT: Block = CUT_SANDSTONE;
const BRONZE: Block = WAXED_EXPOSED_COPPER;

/// The turned rotunda centre in the world grid (continuous cell-edge coordinates).
#[derive(Clone, Copy)]
struct Hall {
    x: f64,
    z: f64,
}

impl Hall {
    fn dist(self, x: i32, z: i32) -> f64 {
        f64::hypot(f64::from(x) + 0.5 - self.x, f64::from(z) + 0.5 - self.z)
    }

    /// Frame (u, w) of a world cell centre.
    fn frame(self, x: i32, z: i32) -> (f64, f64) {
        let (s, c) = TURN_DEG.to_radians().sin_cos();
        let (dx, dz) = (f64::from(x) + 0.5 - self.x, f64::from(z) + 0.5 - self.z);
        (c * dx + s * dz, s * dx - c * dz)
    }

    /// World position (cell-edge coordinates) of a frame point (u, w).
    fn world(self, u: f64, w: f64) -> (f64, f64) {
        let (s, c) = TURN_DEG.to_radians().sin_cos();
        let v = -w;
        (self.x + c * u - s * v, self.z + s * u + c * v)
    }
}

/// Visits every frame cell north of the rotunda centre with its centre (u east, w north).
fn each(mut f: impl FnMut(i32, i32, f64, f64)) {
    for i in 0..2 * OX {
        for k in 0..OZ {
            f(i, k, f64::from(i - OX) + 0.5, f64::from(OZ - k) - 0.5);
        }
    }
}

fn column(g: &mut Grid, i: i32, k: i32, y: (i32, i32), p: Part) {
    for yy in y.0..=y.1 {
        g.set(i, yy, k, p);
    }
}

/// Gable over a box: solid prism with a gentle slope, grey roof, white raking cornice on the two
/// front rows and a tympanum recessed one cell behind it.
struct Gable {
    u_half: f64,
    w: (f64, f64),
    y0: i32,
    rise: f64,
}

fn gable(g: &mut Grid, p: &Gable) {
    each(|i, k, u, w| {
        if w < p.w.0 || w > p.w.1 || u.abs() >= p.u_half {
            return;
        }
        let h = p.rise * (1.0 - u.abs() / p.u_half) + 0.4;
        let n = h.floor() as i32;
        let slab = h - h.floor() >= 0.5;
        let (front, tympanum) = (w > p.w.1 - 2.0, w > p.w.1 - 1.0);
        let top = p.y0 + n - 1;
        if !tympanum {
            for y in p.y0..top {
                g.set(i, y, k, b(BAND));
            }
        }
        if n >= 1 {
            g.set(i, top, k, b(if front { MARBLE } else { LEAD }));
        }
        if slab {
            g.set(
                i,
                top + 1,
                k,
                Part::Slab(if front { MARBLE_SLAB } else { LEAD_SLAB }, false),
            );
        }
    });
}

/// The intermediate block and the portico shell (floor, side and back walls, entablature, roofs).
fn body(g: &mut Grid) {
    each(|i, k, u, w| {
        let au = u.abs();
        // intermediate block
        if au < BLK_HALF && w > BLK_BACK && w < PORT_BACK {
            column(g, i, k, (0, BLK_EAVE), b(WALL));
        }
        // back wall of the portico, full stylobate width
        if au < PORT_HALF && w > PORT_BACK - 2.0 && w < PORT_BACK {
            column(g, i, k, (0, CORNICE_PORT), b(WALL));
        }
        if au < PORT_HALF && (PORT_BACK..PORT_FRONT).contains(&w) {
            g.set(i, 0, k, b(PLINTH));
            if w > PORT_FRONT - 1.0 {
                // front step row, a half block up; the entablature runs on over it
                g.set(i, FLOOR, k, Part::Slab(MARBLE_SLAB, false));
            } else {
                g.set(i, FLOOR, k, b(MARBLE));
                // brick side walls behind the outer columns
                if au > PORT_HALF - 1.0 {
                    column(g, i, k, (FLOOR + 1, CAP_HI), b(WALL));
                }
            }
            g.set(i, ARCHITRAVE, k, b(MARBLE));
            column(g, i, k, FRIEZE, b(BAND));
            g.set(i, CORNICE_PORT, k, b(MARBLE));
        }
    });
    inscription(g);
    niches(g);
    gable(
        g,
        &Gable {
            u_half: PORT_HALF,
            w: (PORT_BACK, PORT_FRONT),
            y0: CORNICE_PORT + 1,
            rise: PORT_RISE,
        },
    );
    gable(
        g,
        &Gable {
            u_half: BLK_HALF,
            w: (BLK_BACK, PORT_BACK),
            y0: BLK_EAVE + 1,
            rise: BLK_RISE,
        },
    );
    // low round plinth of the rotunda: gives the turned grid its extent
    for i in 0..2 * OX {
        for k in OZ..OZ + 60 {
            let (u, v) = (f64::from(i - OX) + 0.5, f64::from(k - OZ) + 0.5);
            if u.hypot(v) <= 27.5 {
                g.set(i, 0, k, b(PLINTH));
                g.set(i, FLOOR, k, b(PLINTH));
            }
        }
    }
}

/// "M AGRIPPA L F COS TERTIVM FECIT" on the front of the frieze: every other cell of a word dark.
fn inscription(g: &mut Grid) {
    let text = "M AGRIPPA L F COS TERTIVM FECIT";
    for (n, ch) in text.chars().enumerate() {
        if ch != ' ' && n % 2 == 0 {
            g.set(
                OX - 15 + n as i32,
                FRIEZE.1,
                OZ - PORT_FRONT as i32,
                b(SHAFT_BLOCK),
            );
        }
    }
}

/// Two niches in the back wall at the end of the side aisles.
fn niches(g: &mut Grid) {
    for centre in [-11, 11] {
        for du in -2..=1 {
            for y in 3..=10 {
                g.clear(OX + centre + du, y, OZ - PORT_BACK as i32);
            }
        }
    }
}

/// Radius of the lead cap (m) at height m above the floor top.
fn cap_r(m: f64) -> f64 {
    let t = m - (APEX - CAP_RC);
    (CAP_RC * CAP_RC - t * t).max(0.0).sqrt()
}

/// Whether a cell is inside the hollow of the rotunda.
fn cavity(h: Hall, x: i32, y: i32, z: i32) -> bool {
    if y <= FLOOR {
        return false;
    }
    let d = h.dist(x, z);
    let m = f64::from(y) - 1.5;
    if m >= 43.0 {
        d < OCULUS_R
    } else if m <= IN_R {
        d < IN_R
    } else {
        let t = m - IN_R;
        d * d < IN_R * IN_R - t * t
    }
}

/// Outer shape of the rotunda at a layer: radius of full blocks, of bottom slabs, and the block.
fn outer(y: i32) -> (f64, f64, Block) {
    if y <= FLOOR {
        (CORNICE_R, CORNICE_R, PLINTH)
    } else if CORNICES.contains(&y) {
        (CORNICE_R, CORNICE_R, BAND)
    } else if (STEP_FIRST..=STEP_LAST).contains(&y) {
        let r = STEP_R0 - f64::from(y - STEP_FIRST);
        (r, r + 0.5, STEP)
    } else if y > STEP_LAST {
        (cap_r(f64::from(y) - 1.0), cap_r(f64::from(y) - 2.0), LEAD)
    } else {
        (WALL_R, WALL_R, WALL)
    }
}

/// Drum, step rings and dome cap straight into the world grid, then the hollow with its skin.
fn rotunda(g: &mut Grid, h: Hall) {
    let (x0, x1) = ((h.x - 31.0).floor() as i32, (h.x + 31.0).ceil() as i32);
    let (z0, z1) = ((h.z - 31.0).floor() as i32, (h.z + 31.0).ceil() as i32);
    for x in x0..=x1 {
        for z in z0..=z1 {
            let d = h.dist(x, z);
            for y in 0..=TOP_LAYER {
                let (full, part, blk) = outer(y);
                if d <= full {
                    g.set(x, y, z, b(blk));
                } else if d <= part && y >= STEP_FIRST {
                    g.set(
                        x,
                        y,
                        z,
                        Part::Slab(if y > STEP_LAST { LEAD_SLAB } else { STEP_SLAB }, false),
                    );
                }
            }
        }
    }
    // hollow
    for x in x0..=x1 {
        for z in z0..=z1 {
            for y in FLOOR + 1..=TOP_LAYER + 1 {
                if cavity(h, x, y, z) {
                    g.clear(x, y, z);
                }
            }
        }
    }
    // inner skin: cream marble, coffers in the dome, a chequered floor
    for x in x0..=x1 {
        for z in z0..=z1 {
            let d = h.dist(x, z);
            let (dx, dz) = (f64::from(x) + 0.5 - h.x, f64::from(z) + 0.5 - h.z);
            let sector = (f64::atan2(dz, dx).rem_euclid(TAU) / TAU * 28.0) as i32;
            if d < IN_R {
                let on = ((dx.floor() as i32).div_euclid(6) + (dz.floor() as i32).div_euclid(6))
                    .rem_euclid(2)
                    == 0;
                g.set(
                    x,
                    FLOOR,
                    z,
                    b(if on { SMOOTH_QUARTZ } else { SMOOTH_STONE }),
                );
            }
            for y in FLOOR + 2..=TOP_LAYER {
                if !matches!(g.get(x, y, z), Some(Part::Block(_))) {
                    continue;
                }
                let touches = [
                    (1, 0, 0),
                    (-1, 0, 0),
                    (0, 1, 0),
                    (0, -1, 0),
                    (0, 0, 1),
                    (0, 0, -1),
                ]
                .iter()
                .any(|&(a, c, e)| cavity(h, x + a, y + c, z + e));
                if touches {
                    let dome = f64::from(y) - 1.5 > IN_R;
                    let alt = dome && (sector + y / 3) % 2 == 0;
                    g.set(x, y, z, b(if alt { INSIDE_ALT } else { INSIDE }));
                }
            }
            // bronze ring of the oculus
            if (OCULUS_R..OCULUS_R + 1.2).contains(&d) {
                for y in [TOP_LAYER, TOP_LAYER - 1] {
                    if g.get(x, y, z).is_some() {
                        g.set(x, y, z, b(BRONZE));
                        break;
                    }
                }
            }
        }
    }
}

/// The great doorway from the portico into the rotunda.
fn doorway(g: &mut Grid, h: Hall) {
    for x in (h.x - 36.0) as i32..=(h.x + 36.0) as i32 {
        for z in (h.z - 56.0) as i32..=(h.z + 4.0) as i32 {
            let (u, w) = h.frame(x, z);
            if u.abs() < 2.0 && w > 19.0 && w < PORT_BACK + 0.5 {
                for y in FLOOR + 1..=FLOOR + 7 {
                    g.clear(x, y, z);
                }
                g.set(x, FLOOR, z, b(SMOOTH_QUARTZ));
            }
        }
    }
}

/// One granite column: 2 x 2 shaft with base and capital, centred on the cell corner nearest to `pos`.
fn granite_column(g: &mut Grid, pos: (f64, f64)) {
    let (cx, cz) = (pos.0.round() as i32, pos.1.round() as i32);
    for x in cx - 2..=cx + 1 {
        for z in cz - 2..=cz + 1 {
            let corner = (x == cx - 2 || x == cx + 1) && (z == cz - 2 || z == cz + 1);
            if !corner {
                g.set(x, COL_BASE, z, b(SMOOTH_STONE));
                g.set(x, CAP_LO, z, b(MARBLE));
            }
            g.set(x, CAP_HI, z, b(MARBLE));
        }
    }
    for x in cx - 1..=cx {
        for z in cz - 1..=cz {
            for y in SHAFT.0..=SHAFT.1 {
                g.set(x, y, z, b(SHAFT_BLOCK));
            }
        }
    }
}

/// Eight columns across the front; two files of four behind the middle ones.
fn granite_columns(g: &mut Grid, h: Hall) {
    for (r, &w) in COL_ROWS.iter().enumerate() {
        for &u in &COL_U {
            if r > 0 && u.abs() > 7 {
                continue;
            }
            granite_column(g, h.world(f64::from(u), w));
        }
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    body(&mut g);
    let (turned, anchor) = turn(&g, TURN_DEG, (f64::from(OX), f64::from(OZ)));
    let mut world = Grid::default();
    for (&(x, y, z), &p) in &turned.cells {
        world.set(x + PAD, y, z + PAD, p);
    }
    let h = Hall {
        x: anchor.0 + f64::from(PAD),
        z: anchor.1 + f64::from(PAD),
    };
    debug_assert!(
        (h.x - ANCHOR_X).abs() < 0.01 && (h.z - ANCHOR_Z).abs() < 0.01,
        "rotunda centre moved"
    );
    rotunda(&mut world, h);
    doorway(&mut world, h);
    granite_columns(&mut world, h);
    finish(&world)
}
