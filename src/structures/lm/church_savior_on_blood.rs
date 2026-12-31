//! Church of the Savior on Blood (Saint Petersburg, Q215208) at one block per metre, x east, y up, z south.
//!
//! Alexander III's Russian Revival memorial church (1883-1907, 81 m): a red-brick cube topped by a
//! central octagonal tent with a striped onion dome, four patterned onion domes on drums around it, a
//! tall bell tower on the west (canal) side with a gilded dome and three gilded apses on the east.
//! Sources: en/ru Wikipedia, Wikidata P2048 81 m, OSM way 28966446 (outline 57.8 x 39.5 m, long axis
//! 11.9 degrees east toward south). Heights of the bell tower and the domes are estimates.
//!
//! The square body is built in its own frame and turned by `kit::turn`; the round and octagonal parts
//! (belfry, tent, domes, apses) are drawn straight into the world grid by frame coordinates, so they
//! stay clean.

use super::kit::*;
use std::f64::consts::{PI, TAU};

/// Outline centroid (OSM way 28966446).
pub const LAT: f64 = 59.9400542;
pub const LON: f64 = 30.3289099;
pub const OSM_IDS: &[(&str, u64)] = &[];
pub const ANCHOR_X: f64 = 34.0;
pub const ANCHOR_Z: f64 = 26.0;
/// Layer 0 is the footing under the walls, layer 1 the floor at pavement level.
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 2;
pub const SUPPRESS_HALF_X: f64 = 30.0;
pub const SUPPRESS_HALF_Z: f64 = 22.0;
pub const REACH_M: i32 = 30;
pub const HEIGHT: i32 = 81;

/// Clockwise turn (degrees, east toward south) onto the real bearing.
const TURN_DEG: f64 = 11.9;
/// Frame metres (u west to east, v north to south, origin = centre of the main block) to cells.
const OX: i32 = 40;
const OZ: i32 = 30;
/// Turn pivot in frame metres: the outline centroid (frame origin is the tent centre; the mapped outline is 20 m offset west-heavy).
const PIVOT: (f64, f64) = (0.5, 0.0);
/// Layer of the floor: frame heights are metres above the pavement, plus this.
const G: i32 = 1;

const WALL: Block = BRICK;
const TRIM: Block = QUARTZ_BLOCK;
const PLINTH: Block = POLISHED_ANDESITE;
const ROOF: Block = POLISHED_ANDESITE;
const BLUE: Block = BLUE_CONCRETE;
const GREEN: Block = GREEN_CONCRETE;
const WHITE: Block = WHITE_CONCRETE;
const GILD: Block = GOLD_BLOCK;
const GLASSY: Block = TINTED_GLASS;

/// Where frame metres land on the world grid after the turn.
struct Fr {
    ax: f64,
    az: f64,
    c: f64,
    s: f64,
}

impl Fr {
    fn new(anchor: (f64, f64)) -> Fr {
        let (s, c) = TURN_DEG.to_radians().sin_cos();
        Fr {
            ax: anchor.0,
            az: anchor.1,
            c,
            s,
        }
    }

    /// World position (continuous) of a frame point.
    fn world(&self, u: f64, v: f64) -> (f64, f64) {
        let (rx, rz) = (u - PIVOT.0, v - PIVOT.1);
        (
            self.ax + self.c * rx - self.s * rz,
            self.az + self.s * rx + self.c * rz,
        )
    }

    /// Frame metres of the centre of a world cell.
    fn frame(&self, x: i32, z: i32) -> (f64, f64) {
        let (dx, dz) = (f64::from(x) + 0.5 - self.ax, f64::from(z) + 0.5 - self.az);
        (
            PIVOT.0 + self.c * dx + self.s * dz,
            PIVOT.1 - self.s * dx + self.c * dz,
        )
    }

    fn cell(&self, u: f64, v: f64) -> (i32, i32) {
        let (x, z) = self.world(u, v);
        (x.floor() as i32, z.floor() as i32)
    }

    /// Calls `f(x, z, du, dv)` for the world cells near a frame point, with the frame offsets of the
    /// cell centre from it.
    fn around(&self, c: (f64, f64), r: f64, mut f: impl FnMut(i32, i32, f64, f64)) {
        let (wx, wz) = self.world(c.0, c.1);
        let n = r.ceil() as i32 + 2;
        for x in wx.floor() as i32 - n..=wx.floor() as i32 + n {
            for z in wz.floor() as i32 - n..=wz.floor() as i32 + n {
                let (u, v) = self.frame(x, z);
                f(x, z, u - c.0, v - c.1);
            }
        }
    }
}

/// Fills the layers `ys` (frame heights) of a shape around `c`: `f(y, du, dv)` gives the part.
fn spin(
    g: &mut Grid,
    fr: &Fr,
    c: (f64, f64),
    rmax: f64,
    ys: (i32, i32),
    f: &dyn Fn(i32, f64, f64) -> Option<Part>,
) {
    fr.around(c, rmax, |x, z, du, dv| {
        for y in ys.0..=ys.1 {
            if let Some(p) = f(y, du, dv) {
                g.set(x, y + G, z, p);
            }
        }
    });
}

fn ang(du: f64, dv: f64) -> f64 {
    dv.atan2(du).rem_euclid(TAU)
}

/// Octagon with flats facing the frame axes: (largest, second largest) projection on the 8 face
/// normals, the face index of the largest and the lateral offset along that face.
fn oct(du: f64, dv: f64) -> (f64, f64, usize, f64) {
    let mut best = (f64::MIN, f64::MIN, 0usize, 0.0);
    for k in 0..8 {
        let a = k as f64 * PI / 4.0;
        let (nx, nz) = (a.cos(), a.sin());
        let d = du * nx + dv * nz;
        if d > best.0 {
            best = (d, best.0, k, -du * nz + dv * nx);
        } else if d > best.1 {
            best.1 = d;
        }
    }
    best
}

/// Onion profile: radius at fraction `t` (0 base, 1 tip) of a dome with bulge radius `r`.
fn onion(t: f64, r: f64) -> f64 {
    let neck = 0.55 * r;
    if t < 0.25 {
        neck + (r - neck) * (t / 0.25 * PI / 2.0).sin()
    } else {
        r * (1.0 - ((t - 0.25) / 0.75).powf(1.6)).max(0.0).sqrt()
    }
}

/// Onion dome of height `h` from layer `y0`, patterned by `pat(row, angle)`.
fn dome(
    g: &mut Grid,
    fr: &Fr,
    c: (f64, f64),
    y0: i32,
    h: i32,
    r: f64,
    pat: &dyn Fn(i32, f64) -> Block,
) {
    spin(g, fr, c, r, (y0, y0 + h - 1), &|y, du, dv| {
        let t = f64::from(y - y0 + 1) / f64::from(h + 1);
        (du.hypot(dv) <= onion(t, r).max(0.75)).then(|| b(pat(y - y0, ang(du, dv))))
    });
}

/// Plus-shaped cross, vertical bar of height `h` from `y0`, arms along the frame u axis.
fn cross(g: &mut Grid, fr: &Fr, c: (f64, f64), y0: i32, h: i32) {
    let (x, z) = fr.cell(c.0, c.1);
    for y in y0..y0 + h {
        g.set(x, y + G, z, b(GILD));
    }
    for dx in [-1, 1] {
        g.set(x + dx, y0 + h - 2 + G, z, b(GILD));
    }
}

/// Round drum, brick with four window slits and a white cornice ring on top.
fn drum(g: &mut Grid, fr: &Fr, c: (f64, f64), y0: i32, y1: i32, r: f64) {
    spin(g, fr, c, r + 1.0, (y0, y1 + 1), &|y, du, dv| {
        let d = du.hypot(dv);
        if y == y1 + 1 {
            return (d <= r + 0.6).then(|| b(TRIM));
        }
        if d > r {
            return None;
        }
        let a = ang(du, dv) % (PI / 2.0);
        let slit = (a < 0.25 || a > PI / 2.0 - 0.25) && d > r - 1.2 && y >= y0 + 2 && y <= y1 - 3;
        Some(b(if slit {
            GLASSY
        } else if y == y0 {
            TRIM
        } else {
            WALL
        }))
    });
}

/// Patterns of the four onion domes: 0 NW blue/green stripes, 1 NE blue with gold crosses, 2 SW
/// diagonal squares, 3 SE squares with gold rhombi.
fn corner_pattern(k: usize, row: i32, a: f64) -> Block {
    let s12 = (a / TAU * 12.0) as i32;
    let s8 = (a / TAU * 8.0) as i32;
    match k {
        0 => {
            if s12 % 2 == 0 {
                BLUE
            } else {
                GREEN
            }
        }
        1 => {
            let gold = (s8 % 2 == 0 && matches!(row % 4, 1..=3)) || (s8 % 2 == 1 && row % 4 == 2);
            if gold {
                GILD
            } else {
                BLUE
            }
        }
        2 => [BLUE, GREEN, WHITE][(s12 + row / 2).rem_euclid(3) as usize],
        _ => {
            if s12 % 3 == 0 && row % 6 == 3 {
                GILD
            } else {
                [WHITE, BLUE, GREEN][(s12 + row / 2).rem_euclid(3) as usize]
            }
        }
    }
}

/// Kokoshnik row: arches six cells wide and three high along the listed cells, `step` cells deep.
fn kokoshniks(g: &mut Grid, y: i32, cells: &[(i32, i32)], step: (i32, i32)) {
    const H: [i32; 6] = [1, 2, 3, 3, 2, 1];
    for (pos, &(x, z)) in cells.iter().enumerate() {
        let (k, i) = (pos / 6, pos % 6);
        for r in 0..H[i] {
            let edge = r == H[i] - 1 || i == 0 || i == 5;
            let blk = if edge {
                TRIM
            } else if k % 2 == 0 {
                BLUE
            } else {
                GREEN
            };
            g.set(x, y + r + G, z, b(blk));
            g.set(x + step.0, y + r + G, z + step.1, b(blk));
        }
    }
}

/// Rectangular block, walls two thick: footing, floor, roof plate at `top`, brick with a white
/// plinth course, windows (frame heights `win`), an enamel band and a quartz cornice.
fn block_body(g: &mut Grid, x: (i32, i32), z: (i32, i32), top: i32, win: (i32, i32)) {
    for xx in x.0..=x.1 {
        for zz in z.0..=z.1 {
            g.set(xx, G - 1, zz, b(PLINTH));
            g.set(xx, G, zz, b(PLINTH));
            let (dx, dz) = ((xx - x.0).min(x.1 - xx), (zz - z.0).min(z.1 - zz));
            if dx > 1 && dz > 1 {
                g.set(xx, top + G, zz, b(ROOF));
                continue;
            }
            let (p, len) = if dz < dx {
                (xx - x.0, x.1 - x.0)
            } else {
                (zz - z.0, z.1 - z.0)
            };
            let corner = dx == dz || p < 3 || p > len - 3;
            let outer = dx.min(dz) == 0;
            let bay = outer && !corner && matches!(p % 8, 3 | 4);
            let col = (p / 3) % 2 == 0;
            for y in 1..=top {
                let blk = if y <= 1 {
                    PLINTH
                } else if y >= top - 1 {
                    TRIM
                } else if !corner && y == top - 5 {
                    WHITE
                } else if !corner && (top - 4..=top - 3).contains(&y) {
                    if col {
                        BLUE
                    } else {
                        GREEN
                    }
                } else if !corner && y == top - 2 {
                    WHITE
                } else if bay && (win.0..=win.1).contains(&y) {
                    GLASSY
                } else if bay && y == win.1 + 1 || (bay && p % 8 == 3 && y == win.1 + 2) {
                    TRIM
                } else {
                    WALL
                };
                g.set(xx, y + G, zz, b(blk));
            }
        }
    }
}

/// Square body: main block with its roofs and kokoshniks, the low west annex, the bell tower base with
/// the west portal. Plan from the mapped outline (frame metres, tent centre at 0,0): block x -16..17,
/// z -14..14; annex x -27..-17, z -19..19; bell tower x -31..-19, z -6..6.
fn body() -> Grid {
    let mut g = Grid::default();
    let o = |u: i32, v: i32| (u + OX, v + OZ);
    let (mx0, mz0) = o(-16, -14);
    let (mx1, mz1) = o(17, 14);
    let (ax0, az0) = o(-27, -19);
    let (ax1, az1) = o(-17, 19);
    block_body(&mut g, (ax0, ax1), (az0, az1), 12, (3, 6));
    block_body(&mut g, (mx0, mx1), (mz0, mz1), 22, (5, 12));
    for xx in mx0 + 2..=mx1 - 2 {
        for zz in mz0 + 2..=mz1 - 2 {
            g.set(xx, 23 + G, zz, b(ROOF));
        }
    }
    for xx in mx0 + 4..=mx1 - 4 {
        for zz in mz0 + 4..=mz1 - 4 {
            g.set(xx, 24 + G, zz, b(ROOF));
        }
    }
    let row_x = |z: i32| (mx0..=mx1).map(|x| (x, z)).collect::<Vec<_>>();
    let col_z = |x: i32| (mz0..=mz1).map(|z| (x, z)).collect::<Vec<_>>();
    kokoshniks(&mut g, 23, &row_x(mz0), (0, 1));
    kokoshniks(&mut g, 23, &row_x(mz1), (0, -1));
    kokoshniks(&mut g, 23, &col_z(mx0), (1, 0));
    kokoshniks(&mut g, 23, &col_z(mx1), (-1, 0));

    let (bx0, bz0) = o(-31, -6);
    let (bx1, bz1) = o(-19, 6);
    block_body(&mut g, (bx0, bx1), (bz0, bz1), 28, (13, 20));
    for xx in bx0..=bx1 {
        for zz in bz0..=bz1 {
            g.set(xx, 29 + G, zz, b(TRIM));
        }
    }
    // west portal: arched recess with a dark door and a quartz surround
    let (px, pz) = o(-31, 0);
    for dz in -3..=3i32 {
        for y in 2..=9 {
            let half = if y <= 6 {
                2
            } else if y <= 8 {
                1
            } else {
                0
            };
            let blk = if dz.abs() <= half {
                GLASSY
            } else if dz.abs() <= half + 1 {
                TRIM
            } else {
                continue;
            };
            g.set(px, y + G, pz + dz, b(blk));
            if blk == GLASSY {
                g.set(px + 1, y + G, pz + dz, b(blk));
            }
        }
    }
    g
}

/// Central octagonal tent, lantern, striped dome and cross (81 m in all).
fn tent(g: &mut Grid, fr: &Fr) {
    let c = (0.0, 0.0);
    let apothem = |y: i32| 8.5 - 6.3 * f64::from(y - 25) / 32.0;
    spin(g, fr, c, 9.0, (25, 57), &|y, du, dv| {
        let (m, m2, k, t) = oct(du, dv);
        let a = apothem(y);
        if m > a {
            return None;
        }
        let blk = if m - m2 < 0.35 && m > a - 1.0 {
            TRIM
        } else if (26..=29).contains(&y) && m > a - 1.2 && t.abs() < 0.9 && k % 2 == 0 {
            GLASSY
        } else if (y - 25) % 6 < 2 {
            [BLUE, GREEN, WHITE][((y - 25) / 6) as usize % 3]
        } else {
            WALL
        };
        Some(b(blk))
    });
    // eight small dormers up the tent
    spin(g, fr, c, 10.0, (38, 41), &|y, du, dv| {
        let (m, _, _, t) = oct(du, dv);
        let a = apothem(y);
        (m > a && m <= a + 1.1 && t.abs() < 0.6).then(|| b(if y == 39 { GLASSY } else { TRIM }))
    });
    spin(g, fr, c, 3.0, (58, 65), &|y, du, dv| {
        let d = du.hypot(dv);
        if d > 2.4 {
            return None;
        }
        let a = ang(du, dv) % (PI / 2.0);
        let slit = (a < 0.35 || a > PI / 2.0 - 0.35) && d > 1.2 && (61..=63).contains(&y);
        Some(b(if slit {
            GLASSY
        } else if y == 58 || y == 65 {
            GILD
        } else {
            WHITE
        }))
    });
    dome(g, fr, c, 66, 10, 3.3, &|row, a| {
        [WHITE, GREEN, BLUE]
            [(((a / TAU * 12.0) + f64::from(row) * 0.45) as i32).rem_euclid(3) as usize]
    });
    cross(g, fr, c, 76, 5);
}

/// Four drums with onion domes around the tent.
fn corners(g: &mut Grid, fr: &Fr) {
    for (k, c) in [(-11.0, -10.5), (11.0, -10.5), (-11.0, 10.5), (11.0, 10.5)]
        .into_iter()
        .enumerate()
    {
        drum(g, fr, c, 25, 32, 3.0);
        dome(g, fr, c, 34, 9, 3.8, &|row, a| corner_pattern(k, row, a));
        cross(g, fr, c, 43, 5);
    }
}

/// Bell tower on the west: octagonal belfry with open bays, tent, gilded dome, cross (63 m).
fn bell_tower(g: &mut Grid, fr: &Fr) {
    let c = (-25.0, 0.0);
    spin(g, fr, c, 8.0, (30, 43), &|y, du, dv| {
        let (m, _, _, t) = oct(du, dv);
        if y == 30 {
            return (m <= 5.6).then(|| b(TRIM));
        }
        if m > 5.6 || m <= 3.6 {
            return None;
        }
        let half = if y <= 38 { 1.6 } else { 0.7 };
        if (33..=40).contains(&y) && t.abs() < half {
            return None;
        }
        Some(b(if y >= 42 || y == 31 || (y % 3 == 0 && t.abs() > 2.5) {
            TRIM
        } else {
            WALL
        }))
    });
    let apothem = |y: i32| 5.6 - 4.0 * f64::from(y - 44) / 10.0;
    spin(g, fr, c, 8.0, (44, 54), &|y, du, dv| {
        let (m, m2, k, _) = oct(du, dv);
        if m > apothem(y) {
            return None;
        }
        Some(b(if m - m2 < 0.35 {
            TRIM
        } else if (y - 44) % 4 == 0 {
            [BLUE, GREEN][k % 2]
        } else {
            WALL
        }))
    });
    dome(g, fr, c, 55, 7, 2.9, &|_, _| GILD);
    cross(g, fr, c, 62, 4);
}

/// Three semicircular apses on the east face, each with a small gilded onion dome.
fn apses(g: &mut Grid, fr: &Fr) {
    for &(uc, zc, r, dh) in &[
        (19.0, 0.0, 7.5, 3),
        (17.5, -9.5, 5.0, 0),
        (17.5, 9.5, 5.0, 0),
    ] {
        let c = (uc, zc);
        let top = 16 + dh;
        spin(g, fr, c, r + 1.0, (0, top + 1), &|y, du, dv| {
            let d = du.hypot(dv);
            if d > r || c.0 + du < 17.5 {
                return None;
            }
            if y == 0 {
                return Some(b(PLINTH));
            }
            if y == top + 1 {
                return Some(b(ROOF));
            }
            if d <= r - 2.0 {
                return None;
            }
            let a = dv.atan2(du);
            let slit = [-0.9, 0.0, 0.9].iter().any(|s| (a - s).abs() < 0.14) && d > r - 1.2;
            Some(b(if y <= 1 {
                PLINTH
            } else if y >= top - 1 {
                TRIM
            } else if slit && (5..=10).contains(&y) {
                GLASSY
            } else {
                WALL
            }))
        });
        let cc = (c.0 + 1.0, c.1);
        spin(g, fr, cc, 2.0, (top + 2, top + 3), &|_, du, dv| {
            (du.hypot(dv) <= 1.6).then(|| b(WHITE))
        });
        dome(g, fr, cc, top + 4, 6, 2.5, &|_, _| GILD);
        cross(g, fr, cc, top + 10, 3);
    }
}

pub fn build() -> PalettizedSchematic {
    let g = body();
    let pivot = (f64::from(OX) + PIVOT.0 + 0.5, f64::from(OZ) + PIVOT.1 + 0.5);
    let (mut world, anchor) = turn(&g, TURN_DEG, pivot);
    debug_assert_eq!(
        anchor,
        (ANCHOR_X, ANCHOR_Z),
        "anchor moved: update ANCHOR_X/Z"
    );
    let fr = Fr::new(anchor);
    apses(&mut world, &fr);
    bell_tower(&mut world, &fr);
    tent(&mut world, &fr);
    corners(&mut world, &fr);
    finish(&world)
}
