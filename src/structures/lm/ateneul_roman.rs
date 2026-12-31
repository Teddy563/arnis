//! Ateneul Român (Bucharest, Q755457) at one block per metre, x east, y up, z south.
//!
//! The 1888 concert hall: a round hall (drum, ribbed grey zinc dome with a lantern, 41 m to the finial,
//! OSM `height=41`) inside a rectangular low body, a stage block behind and the hexastyle Ionic portico
//! with its pediment. Design of the first version, fitted into the mapped outline (OSM way 16291602,
//! dome part 1493112469, portico columns 1493065632..39).
//!
//! Built square with the portico facing +x (u runs from the portico toward the rear along -x, v toward
//! Strada Benjamin Franklin along -z), then turned by `kit::turn` onto the real axis: the long axis points
//! 34.3 degrees north of east, so the portico faces west-south-west over the garden toward Piata George
//! Enescu and Calea Victoriei; Benjamin Franklin (SSE) and Constantin Esarcu (NNW) run along the long
//! sides, Nicolae Golescu behind. The drum and dome are drawn on the world grid after the turn.

use super::kit::*;
use std::f64::consts::TAU;

/// Point on the ground the model anchor is pinned to: centre of the OSM dome part (way 1493112469).
pub const LAT: f64 = 44.4413047;
pub const LON: f64 = 26.0972885;
/// OSM elements the model replaces besides those tagged `wikidata=Q755457`: its building parts.
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 1192148712),
    ("way", 1493065626),
    ("way", 1493065627),
    ("way", 1493065628),
    ("way", 1493065629),
    ("way", 1493065630),
    ("way", 1493065631),
    ("way", 1493065632),
    ("way", 1493065633),
    ("way", 1493065634),
    ("way", 1493065635),
    ("way", 1493065636),
    ("way", 1493065637),
    ("way", 1493065638),
    ("way", 1493065639),
    ("way", 1493065640),
    ("way", 1493111073),
    ("way", 1493111074),
    ("way", 1493111075),
    ("way", 1493111076),
    ("way", 1493111077),
    ("way", 1493111078),
    ("way", 1493111079),
    ("way", 1493111080),
    ("way", 1493111081),
    ("way", 1493111082),
    ("way", 1493111083),
    ("way", 1493111084),
    ("way", 1493112469),
    ("way", 1493204404),
    ("way", 1493204405),
];
/// Model XZ that lands on (`LAT`, `LON`): the centre of the rotunda's centre cell; `build` checks it.
pub const ANCHOR_X: f64 = ANCH_X;
pub const ANCHOR_Z: f64 = ANCH_Z;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 2;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 38.0;
pub const SUPPRESS_HALF_Z: f64 = 43.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 49;
pub const HEIGHT: i32 = 41;

/// Anchor cell centre in the turned model (checked in `build`).
const ANCH_X: f64 = 29.5;
const ANCH_Z: f64 = 44.5;

/// Centre of the rotunda in the square model, and the turn (degrees clockwise from east toward south)
/// that puts the portico (+x) on the west-south-west end of the real axis, 34.3 degrees north of east.
const CX: i32 = 42;
const CZ: i32 = 30;
const TURN_DEG: f64 = 180.0 - 34.3;
/// Mapped outline (way 16291602) without the portico steps, in (u, v) metres from the rotunda centre
/// (u toward the rear, v toward the SSE), and the portico steps box (u range, v range).
const OUTLINE: [(f64, f64); 4] = [(-16.9, -24.8), (-16.8, 25.0), (31.1, 24.8), (41.1, -25.3)];
const STEPS_U: (f64, f64) = (-25.7, -16.0);
const STEPS_V: (f64, f64) = (-12.5, 13.9);
/// Cells stay this far inside the outline (m), which covers the nearest-neighbour turn.
const MARGIN: f64 = 0.7;

/// Low body of the building (x range, z range).
const BODY_X: (i32, i32) = (2, 58);
const BODY_Z: (i32, i32) = (CZ - 24, CZ + 24);

/// Outer radii (m): drum, dome; walls are 2 thick.
const DRUM_R: f64 = 14.5;
const DOME_R: f64 = 13.5;
const DOME_H: i32 = 11;
/// Layers: floor, ring top, drum top cornice, dome base.
const FLOOR: i32 = 2;
const RING_TOP: i32 = 13;
const DRUM_TOP: i32 = 24;
const DOME_Y: i32 = 26;

/// Stage block (rear) and front block x ranges, front half width in z.
const REAR_X: (i32, i32) = (2, 27);
const REAR_WALL_TOP: i32 = 19;
const FRONT_X: (i32, i32) = (57, 58);
const FRONT_HALF: i32 = 16;
const FRONT_WALL_TOP: i32 = 24;

/// Portico: podium, column row, entablature layers, its centre row in z and half width.
const PORT_X: (i32, i32) = (59, 65);
const PCZ: i32 = CZ - 1;
const PORT_HALF: i32 = 11;
const COL_X: i32 = 64;
/// Lower cell (offset from CZ) of each 2 x 2 column, at the OSM column positions.
const COL_OFFSETS: [i32; 6] = [-11, -7, -2, 2, 5, 9];
const COL_BASE: i32 = 5;
const COL_CAP: i32 = 14;
const ARCHITRAVE: i32 = 15;
const FRIEZE: i32 = 16;
const CORNICE: i32 = 17;
const PEDIMENT: i32 = 18;

const WALL: Block = SMOOTH_SANDSTONE;
const WALL_ALT: Block = CUT_SANDSTONE;
const TRIM: Block = SMOOTH_QUARTZ;
const SLATE: Block = DEEPSLATE_TILES;
const DOME_SHELL: Block = POLISHED_DEEPSLATE;
const DOME_RIB: Block = POLISHED_ANDESITE;

/// How far inside the outline a square-model cell is (negative outside).
fn depth(x: i32, z: i32) -> f64 {
    let (u, v) = ((CX - x) as f64, (CZ - z) as f64);
    let n = OUTLINE.len();
    let mut inside = false;
    let mut best = f64::MAX;
    for i in 0..n {
        let ((x1, z1), (x2, z2)) = (OUTLINE[i], OUTLINE[(i + 1) % n]);
        if (z1 > v) != (z2 > v) && u < (x2 - x1) * (v - z1) / (z2 - z1) + x1 {
            inside = !inside;
        }
        let (ex, ez) = (x2 - x1, z2 - z1);
        let t = (((u - x1) * ex + (v - z1) * ez) / (ex * ex + ez * ez)).clamp(0.0, 1.0);
        best = best.min(f64::hypot(u - (x1 + t * ex), v - (z1 + t * ez)));
    }
    if inside {
        best
    } else {
        -best
    }
}

/// Whether a square-model cell may be built: inside the outline or on the portico steps box.
fn allowed(x: i32, z: i32) -> bool {
    let (u, v) = ((CX - x) as f64, (CZ - z) as f64);
    depth(x, z) >= MARGIN - 1e-6
        || (u >= STEPS_U.0 + MARGIN - 1e-6
            && u <= STEPS_U.1
            && v >= STEPS_V.0 + MARGIN - 1e-6
            && v <= STEPS_V.1 - MARGIN + 1e-6)
}

/// Direction of the centre as seen from a cell, for stairs whose back lies against the wall.
fn inward(c: (i32, i32), x: i32, z: i32) -> Dir {
    let (dx, dz) = (c.0 - x, c.1 - z);
    if dx.abs() >= dz.abs() {
        if dx > 0 {
            Dir::E
        } else {
            Dir::W
        }
    } else if dz > 0 {
        Dir::S
    } else {
        Dir::N
    }
}

fn dist(c: (i32, i32), x: i32, z: i32) -> f64 {
    f64::hypot((x - c.0) as f64, (z - c.1) as f64)
}

/// Angular sector of a cell out of `n`.
fn sector(c: (i32, i32), x: i32, z: i32, n: i32) -> i32 {
    let a = f64::atan2((z - c.1) as f64, (x - c.0) as f64).rem_euclid(TAU);
    (a / TAU * n as f64) as i32
}

/// Ring of cells with distance in (r - w, r].
fn ring(c: (i32, i32), x: i32, z: i32, r: f64, w: f64) -> bool {
    let d = dist(c, x, z);
    d <= r && d > r - w
}

/// A box with walls two thick, floor not included, roof not.
fn shell_box(g: &mut Grid, x: (i32, i32), z: (i32, i32), y: (i32, i32), part: Part) {
    for xx in x.0..=x.1 {
        for zz in z.0..=z.1 {
            if xx <= x.0 + 1 || xx >= x.1 - 1 || zz <= z.0 + 1 || zz >= z.1 - 1 {
                for yy in y.0..=y.1 {
                    g.set(xx, yy, zz, part);
                }
            }
        }
    }
}

/// Window bays on a wall line: glass through the two-thick wall; `fixed_z` walls run along x.
fn window_z(g: &mut Grid, along: &[i32], z: i32, inner: i32, y: (i32, i32)) {
    for &a in along {
        for yy in y.0..=y.1 {
            g.set(a, yy, z, b(GLASS));
            g.set(a, yy, z + inner, b(GLASS));
        }
    }
}

/// Gabled roof over the box; `ridge_x` runs the ridge east-west. The slope is 1 up per 2 across,
/// stairs on the eaves of each step, solid below so the gable ends are closed.
fn gable(
    g: &mut Grid,
    x: (i32, i32),
    z: (i32, i32),
    y0: i32,
    ridge_x: bool,
    stairs: Block,
    solid: Block,
) {
    let (lo, hi) = if ridge_x { z } else { x };
    let n = hi - lo + 1;
    for i in 0..n {
        let d = i.min(n - 1 - i);
        let j = d / 2;
        let top_part = if n % 2 == 1 && d == (n - 1) / 2 || d % 2 == 1 {
            b(solid_top(stairs, solid))
        } else {
            let low_side = i < n - 1 - i;
            let dir = match (ridge_x, low_side) {
                (true, true) => Dir::S,
                (true, false) => Dir::N,
                (false, true) => Dir::E,
                (false, false) => Dir::W,
            };
            stair(stairs, dir)
        };
        let (xr, zr) = if ridge_x {
            (x, (lo + i, lo + i))
        } else {
            ((lo + i, lo + i), z)
        };
        for yy in y0..y0 + j {
            g.fill(xr, (yy, yy), zr, b(solid));
        }
        g.fill(xr, (y0 + j, y0 + j), zr, top_part);
    }
}

/// Block that tops a roof step beside its stairs: the stair block's full-size form.
fn solid_top(stairs: Block, solid: Block) -> Block {
    if stairs == DEEPSLATE_TILE_STAIRS {
        DEEPSLATE_TILES
    } else {
        solid
    }
}

/// Foundation under everything: two layers of stone bricks plus the floor.
fn plinth(g: &mut Grid) {
    for x in 0..=72 {
        for z in 0..=60 {
            if allowed(x, z) {
                g.set(x, 0, z, b(STONE_BRICKS));
                g.set(x, 1, z, b(STONE_BRICKS));
                g.set(x, FLOOR, z, b(SMOOTH_STONE));
            }
        }
    }
}

/// The stage block behind the hall: plain walls, two window rows, a slate gable roof. The rear wall
/// follows the slanted mapped rear edge.
fn rear_block(g: &mut Grid) {
    let z = BODY_Z;
    let edge = |xx: i32, zz: i32| depth(xx, zz) < MARGIN + 2.0 || xx >= REAR_X.1 - 1;
    for xx in 0..=REAR_X.1 {
        for zz in z.0..=z.1 {
            if allowed(xx, zz) && edge(xx, zz) {
                for yy in FLOOR + 1..=REAR_WALL_TOP {
                    g.set(xx, yy, zz, b(WALL));
                }
                g.set(xx, REAR_WALL_TOP, zz, b(TRIM));
            }
        }
    }
    let cols: Vec<i32> = (REAR_X.0 + 7..REAR_X.1 - 2).step_by(4).collect();
    for rows in [(6, 9), (12, 15)] {
        window_z(g, &cols, z.0, 1, rows);
        window_z(g, &cols, z.1, -1, rows);
    }
    // windows on the slanted rear wall: glass through the two wall cells, in x
    for zz in (z.0 + 4..z.1 - 3).step_by(4) {
        let x0 = (0..=REAR_X.1)
            .find(|&xx| allowed(xx, zz))
            .unwrap_or(REAR_X.0);
        for rows in [(6, 9), (12, 15)] {
            for yy in rows.0..=rows.1 {
                g.set(x0, yy, zz, b(GLASS));
                g.set(x0 + 1, yy, zz, b(GLASS));
            }
        }
    }
    gable(
        g,
        (0, REAR_X.1),
        z,
        REAR_WALL_TOP + 1,
        false,
        DEEPSLATE_TILE_STAIRS,
        WALL,
    );
}

/// The low body around the hall (rooms, foyers): walls with bays of windows, a flat slate roof, cornice.
fn low_body(g: &mut Grid) {
    let x = (REAR_X.1 + 1, BODY_X.1);
    let z = BODY_Z;
    shell_box(g, x, z, (FLOOR + 1, RING_TOP), b(WALL));
    for xx in x.0..=x.1 {
        for zz in z.0..=z.1 {
            let edge = xx <= x.0 + 1 || xx >= x.1 - 1 || zz <= z.0 + 1 || zz >= z.1 - 1;
            if edge {
                g.set(xx, FLOOR + 1, zz, b(TRIM));
                g.set(xx, RING_TOP - 1, zz, b(TRIM));
            }
            g.set(xx, RING_TOP + 1, zz, b(SLATE));
        }
    }
    // pilaster bays: alternate cut sandstone strips, tall windows between
    let cols: Vec<i32> = (x.0 + 3..x.1 - 3).step_by(4).collect();
    window_z(g, &cols, z.0, 1, (6, 11));
    window_z(g, &cols, z.1, -1, (6, 11));
    for &c in &cols {
        for yy in 6..=11 {
            g.set(c + 2, yy, z.0, b(WALL_ALT));
            g.set(c + 2, yy, z.1, b(WALL_ALT));
        }
    }
    // cornice stairs on the top of the long walls
    for xx in x.0..=x.1 {
        g.set(xx, RING_TOP, z.0, hung(QUARTZ_STAIRS, Dir::S));
        g.set(xx, RING_TOP, z.1, hung(QUARTZ_STAIRS, Dir::N));
    }
}

/// The tall front block behind the portico, with a flat roof and a cornice.
fn front_block(g: &mut Grid) {
    let z = (CZ - FRONT_HALF, CZ + FRONT_HALF);
    shell_box(g, FRONT_X, z, (FLOOR + 1, FRONT_WALL_TOP), b(WALL));
    for x in FRONT_X.0..=FRONT_X.1 {
        for zz in z.0..=z.1 {
            g.set(x, FRONT_WALL_TOP + 1, zz, b(SLATE));
            g.set(x, FRONT_WALL_TOP, zz, b(TRIM));
        }
    }
    for zz in z.0..=z.1 {
        g.set(
            FRONT_X.1 + 1,
            FRONT_WALL_TOP,
            zz,
            hung(QUARTZ_STAIRS, Dir::W),
        );
    }
    // windows on the flanks beside the portico
    for zz in [z.0 + 3, z.1 - 3] {
        for yy in 16..=20 {
            g.set(FRONT_X.1, yy, zz, b(GLASS));
            g.set(FRONT_X.1 - 1, yy, zz, b(GLASS));
        }
    }
}

/// Hexastyle Ionic portico on a stepped podium, with a pediment.
fn portico(g: &mut Grid) {
    let z = (PCZ - PORT_HALF, PCZ + PORT_HALF);
    // podium and steps
    g.fill(
        (PORT_X.0, PORT_X.1),
        (FLOOR + 1, FLOOR + 2),
        (z.0, z.1),
        b(WALL),
    );
    g.fill(
        (PORT_X.1 + 1, PORT_X.1 + 1),
        (FLOOR + 1, FLOOR + 1),
        (z.0 - 1, z.1 + 1),
        b(WALL),
    );
    for zz in z.0 - 1..=z.1 + 1 {
        g.set(PORT_X.1 + 1, FLOOR + 2, zz, stair(QUARTZ_STAIRS, Dir::W));
        g.set(PORT_X.1 + 2, FLOOR + 1, zz, stair(QUARTZ_STAIRS, Dir::W));
        g.set(PORT_X.1 + 2, FLOOR, zz, b(WALL));
    }
    let top = FLOOR + 2;
    // columns: base, fluted-looking pillar shaft, chiselled Ionic capital
    for off in COL_OFFSETS {
        let z0 = CZ + off;
        for dx in 0..2 {
            for dz in 0..2 {
                let (xx, zz) = (COL_X - dx, z0 + dz);
                g.set(xx, top, zz, b(SMOOTH_QUARTZ));
                g.set(xx, COL_BASE, zz, b(CHISELED_QUARTZ_BLOCK));
                for yy in COL_BASE + 1..COL_CAP {
                    g.set(xx, yy, zz, b(QUARTZ_PILLAR));
                }
                g.set(xx, COL_CAP, zz, b(CHISELED_QUARTZ_BLOCK));
            }
        }
        // matching pilasters on the back wall
        for dz in 0..2 {
            let zz = z0 + dz;
            g.set(PORT_X.0, top, zz, b(SMOOTH_QUARTZ));
            g.set(PORT_X.0, COL_BASE, zz, b(SMOOTH_QUARTZ));
            for yy in COL_BASE + 1..COL_CAP {
                g.set(PORT_X.0, yy, zz, b(QUARTZ_PILLAR));
            }
            g.set(PORT_X.0, COL_CAP, zz, b(CHISELED_QUARTZ_BLOCK));
        }
    }
    // back wall: doors and round medallions between the columns
    let mids: Vec<i32> = COL_OFFSETS
        .windows(2)
        .map(|w| CZ + (w[0] + w[1] + 1).div_euclid(2))
        .collect();
    for &mz in &mids {
        for yy in COL_BASE..=COL_BASE + 3 {
            g.set(FRONT_X.1, yy, mz, b(TINTED_GLASS));
        }
        g.set(FRONT_X.1, COL_BASE + 4, mz, b(TRIM));
        let cy = COL_BASE + 7;
        for (dy, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            g.set(FRONT_X.1, cy + dy, mz + dz, b(POLISHED_ANDESITE));
        }
        g.set(FRONT_X.1, cy, mz, b(GOLD_BLOCK));
    }
    // entablature: architrave, frieze, cornice with hung stairs
    for xx in PORT_X.0..=PORT_X.1 {
        for zz in z.0..=z.1 {
            g.set(xx, ARCHITRAVE, zz, b(TRIM));
            g.set(xx, FRIEZE, zz, b(WALL_ALT));
            g.set(xx, CORNICE, zz, b(TRIM));
        }
    }
    for zz in z.0..=z.1 {
        g.set(PORT_X.1, CORNICE, zz, hung(QUARTZ_STAIRS, Dir::W));
    }
    for xx in PORT_X.0..=PORT_X.1 {
        g.set(xx, CORNICE, z.0, hung(QUARTZ_STAIRS, Dir::S));
        g.set(xx, CORNICE, z.1, hung(QUARTZ_STAIRS, Dir::N));
    }
    // pediment: slate roof over a recessed tympanum; the front face is a quartz raking cornice
    gable(g, PORT_X, z, PEDIMENT, true, DEEPSLATE_TILE_STAIRS, WALL);
    let n = z.1 - z.0 + 1;
    for i in 0..n {
        let d = i.min(n - 1 - i);
        let h = PEDIMENT + d / 2;
        let zz = z.0 + i;
        for yy in PEDIMENT..=h {
            g.clear(PORT_X.1, yy, zz);
        }
        let front = if d % 2 == 0 && d != (n - 1) / 2 {
            stair(QUARTZ_STAIRS, if i < n - 1 - i { Dir::S } else { Dir::N })
        } else {
            b(TRIM)
        };
        g.set(PORT_X.1, h, zz, front);
    }
    g.set(PORT_X.1 - 1, PEDIMENT + 2, PCZ, b(GOLD_BLOCK));
}

/// Drum, inner hall wall and dome of the hall, on the world grid around the rotunda centre `c`.
fn rotunda(g: &mut Grid, c: (i32, i32)) {
    let reach = DRUM_R as i32 + 3;
    for x in c.0 - reach..=c.0 + reach {
        for z in c.1 - reach..=c.1 + reach {
            let d = dist(c, x, z);
            if d <= DRUM_R {
                for y in FLOOR + 1..=DOME_Y + DOME_H + 6 {
                    g.clear(x, y, z);
                }
            }
            if d <= DRUM_R && d > DRUM_R - 2.0 {
                for y in FLOOR + 1..=RING_TOP + 1 {
                    g.set(x, y, z, b(WALL));
                }
            }
            drum(g, c, x, z);
        }
    }
    dome(g, c);
}

/// The drum with its window ring and cornice.
fn drum(g: &mut Grid, c: (i32, i32), x: i32, z: i32) {
    if ring(c, x, z, DRUM_R, 2.0) {
        let window = sector(c, x, z, 32) % 2 == 0;
        for y in RING_TOP + 2..=DRUM_TOP {
            let p = if window && (17..=22).contains(&y) {
                b(GLASS)
            } else if y == DRUM_TOP || y == RING_TOP + 2 {
                b(TRIM)
            } else if window {
                b(WALL)
            } else {
                b(WALL_ALT)
            };
            g.set(x, y, z, p);
        }
    }
    let d = dist(c, x, z);
    if d > DRUM_R && d <= DRUM_R + 1.0 {
        g.set(x, DRUM_TOP, z, hung(QUARTZ_STAIRS, inward(c, x, z)));
    }
    if d <= DRUM_R && d > DRUM_R - 2.0 {
        g.set(x, DRUM_TOP + 1, z, b(TRIM));
    }
}

/// Ribbed grey zinc dome (ellipsoid shell with 16 raised light ribs) and the lantern.
fn dome(g: &mut Grid, c: (i32, i32)) {
    let r = DOME_R;
    let h = DOME_H as f64;
    let inside = |dx: f64, dz: f64, k: f64, rr: f64, hh: f64| {
        (dx * dx + dz * dz) / (rr * rr) + k * k / (hh * hh) <= 1.0
    };
    for x in c.0 - 19..=c.0 + 19 {
        for z in c.1 - 19..=c.1 + 19 {
            let (dx, dz) = ((x - c.0) as f64, (z - c.1) as f64);
            let a = f64::atan2(dz, dx).rem_euclid(TAU);
            let rad = dx.hypot(dz);
            let rib_step = TAU / 16.0;
            let off = (a % rib_step).min(rib_step - a % rib_step);
            let on_rib = rad * off.sin() < 0.55;
            for k in 0..DOME_H + 2 {
                let kc = k as f64 + 0.5;
                let outer = inside(dx, dz, kc, r, h);
                let inner = inside(dx, dz, kc, r - 1.6, h - 1.6);
                let raised = inside(dx, dz, kc, r + 0.6, h + 0.6);
                let y = DOME_Y + k;
                if outer && !inner {
                    g.set(x, y, z, b(if on_rib { DOME_RIB } else { DOME_SHELL }));
                } else if raised && !outer && on_rib && rad > 2.5 {
                    g.set(x, y, z, b(DOME_RIB));
                }
            }
        }
    }
    // lantern: glass drum with quartz posts, grey cap, gilded finial
    let top = DOME_Y + DOME_H - 1;
    for x in c.0 - 3..=c.0 + 3 {
        for z in c.1 - 3..=c.1 + 3 {
            let d = dist(c, x, z);
            if d <= 3.0 {
                g.set(x, top, z, b(DOME_SHELL));
            }
            if ring(c, x, z, 2.6, 1.6) {
                let post = (x - c.0).abs() == (z - c.1).abs() || x == c.0 || z == c.1;
                for y in top + 1..=top + 3 {
                    g.set(x, y, z, b(if post { TRIM } else { GLASS }));
                }
            }
            if d <= 2.8 {
                g.set(x, top + 4, z, b(DOME_RIB));
            }
        }
    }
    g.set(c.0, top + 5, c.1, b(GOLD_BLOCK));
    g.set(c.0, top + 6, c.1, b(LIGHTNING_ROD));
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    plinth(&mut g);
    rear_block(&mut g);
    low_body(&mut g);
    front_block(&mut g);
    portico(&mut g);
    g.cells.retain(|&(x, _, z), _| allowed(x, z));
    // `turn` lands the pivot on a cell corner; shift the pivot so the rotunda centre lands on a cell centre.
    let (sn, cs) = TURN_DEG.to_radians().sin_cos();
    let pivot = (
        CX as f64 + 0.5 + 0.5 * cs + 0.5 * sn,
        CZ as f64 + 0.5 - 0.5 * sn + 0.5 * cs,
    );
    let (mut world, anchor) = turn(&g, TURN_DEG, pivot);
    let (hx, hz) = (anchor.0.round() as i32 - 1, anchor.1.round() as i32 - 1);
    assert!(
        (hx as f64 + 0.5 - ANCH_X).abs() < 1e-9 && (hz as f64 + 0.5 - ANCH_Z).abs() < 1e-9,
        "rotunda centre cell moved: {hx} {hz}"
    );
    rotunda(&mut world, (hx, hz));
    finish(&world)
}
