//! Mănăstirea Voroneț, church of St George (Suceava, Q384463) at one block per metre, x east, y up, z south.
//!
//! Stephen the Great's church of 1488 with the 1547 closed porch: triconch plan (altar apse east, two
//! side apses), a steep shingle roof, one round tower over the naos and the famous "Voroneț blue"
//! frescoed west and south walls. Sources: en/ro Wikipedia, romaniadategeografice.net. The documented
//! walls are 29.5 m long and 7.7 to 10.5 m wide; the mapped outline (OSM way 1147442325, 32.3 x 16.7 m,
//! it traces the plinth and buttresses) is wider, so the walls here are 13 m over the buttresses. Roof,
//! tower and ridge heights are estimates (no source).
//!
//! Plan (frame metres from the outline centroid, u east): porch u -17..-12, nave u -11..4, altar apse
//! centre u 7.5 r 6, side apses centre u 2.5 v +-6. The square parts are turned by -6 degrees with
//! `kit::turn`; apses, tower and cones go straight into the world grid by frame coordinates.

use super::kit::*;
use std::f64::consts::TAU;

/// Outline centroid (OSM way 1147442325).
pub const LAT: f64 = 47.5172285;
pub const LON: f64 = 25.864213;
pub const OSM_IDS: &[(&str, u64)] = &[];
pub const ANCHOR_X: f64 = 20.0;
pub const ANCHOR_Z: f64 = 10.0;
pub const GROUND_Y: i32 = 0;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
pub const SUPPRESS_HALF_X: f64 = 19.0;
pub const SUPPRESS_HALF_Z: f64 = 12.0;
pub const REACH_M: i32 = 22;
pub const HEIGHT: i32 = 32;

const TURN_DEG: f64 = -6.0;
/// Frame metres to cells.
const OX: i32 = 26;
const OZ: i32 = 16;

const CREAM: Block = SMOOTH_SANDSTONE;
const TRIM: Block = CUT_SANDSTONE;
const PLINTH: Block = STONE_BRICKS;
const BLUE: Block = LIGHT_BLUE_CONCRETE;
const DEEP: Block = BLUE_CONCRETE;
const ROOF: Block = DARK_OAK_PLANKS;
const ROOF_STAIR: Block = DARK_OAK_PLANKS;
/// Eave overhang past the walls (cells) and rise (layers) before the ridge goes flat.
const OVER: i32 = 2;
const CAP: i32 = 6;
const GLASSY: Block = TINTED_GLASS;

/// Wall tops (layers); the roofs start on the layer above.
const PORCH_TOP: i32 = 6;
const NAVE_TOP: i32 = 8;
const APSE_TOP: i32 = 8;
const SIDE_TOP: i32 = 7;
const DRUM_TOP: i32 = 22;
const TOWER_C: (f64, f64) = (-3.0, 0.0);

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

    fn world(&self, u: f64, v: f64) -> (f64, f64) {
        (
            self.ax + self.c * u - self.s * v,
            self.az + self.s * u + self.c * v,
        )
    }

    fn frame(&self, x: i32, z: i32) -> (f64, f64) {
        let (dx, dz) = (f64::from(x) + 0.5 - self.ax, f64::from(z) + 0.5 - self.az);
        (self.c * dx + self.s * dz, -self.s * dx + self.c * dz)
    }

    fn around(&self, c: (f64, f64), r: f64, mut f: impl FnMut(i32, i32, f64, f64)) {
        let (wx, wz) = self.world(c.0, c.1);
        let n = r.ceil() as i32 + 2;
        for x in wx.floor() as i32 - n..=wx.floor() as i32 + n {
            for z in wz.floor() as i32 - n..=wz.floor() as i32 + n {
                let (u, v) = self.frame(x, z);
                f(x, z, u, v);
            }
        }
    }
}

/// Fills layers `ys` of a shape around `c`: `f(y, u, v)` gets absolute frame metres of the cell centre.
fn spin(
    g: &mut Grid,
    fr: &Fr,
    c: (f64, f64),
    rmax: f64,
    ys: (i32, i32),
    f: &dyn Fn(i32, f64, f64) -> Option<Part>,
) {
    fr.around(c, rmax, |x, z, u, v| {
        for y in ys.0..=ys.1 {
            if let Some(p) = f(y, u, v) {
                g.set(x, y, z, p);
            }
        }
    });
}

fn cell(u: i32, v: i32) -> (i32, i32) {
    (u + OX, v + OZ)
}

/// Wall material of a cell on the outer skin: `face` is 'S', 'N', 'W', 'E', or 'A' for the apses.
fn skin(face: char, u: i32, y: i32, top: i32) -> Block {
    if y == 0 {
        return PLINTH;
    }
    if y == top {
        return TRIM;
    }
    match face {
        // south wall: blue field with cream-framed windows and a deep band under the cornice
        'S' if (-10..=3).contains(&u) && (2..=7).contains(&y) => {
            let win = [-7, -1].contains(&u);
            let frame = [-7, -1].iter().any(|w| (u - w).abs() == 1) && (3..=6).contains(&y);
            if win && (4..=5).contains(&y) {
                GLASSY
            } else if frame || (win && y == 6) {
                CREAM
            } else if y == top - 1 {
                DEEP
            } else {
                BLUE
            }
        }
        // north wall: paler field, regular row of green and yellow ceramic discs under the eaves
        'N' if y == top - 1 && u % 3 == 0 => {
            if (u / 3) % 2 == 0 {
                LIME_TERRACOTTA
            } else {
                YELLOW_TERRACOTTA
            }
        }
        'N' if [-7, -1].contains(&u) && (4..=5).contains(&y) => GLASSY,
        'S' | 'N' if y == top - 1 => DEEP,
        _ => BLUE,
    }
}

/// Box of walls two thick from `x` and `z` ranges (frame cells), floor; layer `top` is the cornice.
fn shell(g: &mut Grid, x: (i32, i32), z: (i32, i32), top: i32, west_blue: bool) {
    for u in x.0..=x.1 {
        for v in z.0..=z.1 {
            let (cx, cz) = cell(u, v);
            g.set(cx, 0, cz, b(PLINTH));
            let (dx, dz) = ((u - x.0).min(x.1 - u), (v - z.0).min(z.1 - v));
            if dx > 1 && dz > 1 {
                continue;
            }
            let face = if dz < dx {
                if v < 0 {
                    'N'
                } else {
                    'S'
                }
            } else if west_blue && u - x.0 <= 1 {
                'W'
            } else {
                'E'
            };
            let outer = dx.min(dz) == 0;
            for y in 1..=top {
                let blk = if outer {
                    skin(face, u, y, top)
                } else if y == top {
                    TRIM
                } else {
                    CREAM
                };
                g.set(cx, y, cz, b(blk));
            }
        }
    }
}

/// Steep shingle roof, ridge along x: one stair per cell at 45 degrees, `OVER` cells of eave overhang past
/// the walls (`z` is the wall span), flat ridge once `CAP` layers are reached. The end columns in `end`
/// are solid gable walls.
fn gable(g: &mut Grid, x: (i32, i32), z: (i32, i32), y0: i32, end: &dyn Fn(i32, i32) -> Block) {
    let (z0, z1) = (z.0 - OVER, z.1 + OVER);
    for u in x.0..=x.1 {
        for v in z0..=z1 {
            let d = (v - z0).min(z1 - v);
            let top = y0 + d.min(CAP);
            let (cx, cz) = cell(u, v);
            let gable_end = (u == x.0 && end(u, 0) != ROOF) && v >= z.0 && v <= z.1;
            for y in y0..top {
                g.set(cx, y, cz, b(if gable_end { end(u, y) } else { ROOF }));
            }
            g.set(
                cx,
                top,
                cz,
                if d >= CAP {
                    b(ROOF)
                } else if gable_end {
                    b(end(u, top))
                } else if v < 0 {
                    stair(ROOF_STAIR, Dir::N)
                } else {
                    stair(ROOF_STAIR, Dir::S)
                },
            );
        }
    }
}

/// Buttress, one cell proud, `top` high with a stone cap.
fn buttress(g: &mut Grid, u: i32, v: i32, top: i32) {
    let (cx, cz) = cell(u, v);
    for y in 0..top {
        g.set(cx, y, cz, b(if y == 0 { PLINTH } else { CREAM }));
    }
    g.set(cx, top, cz, Part::Slab(STONE_BRICK_SLAB, false));
}

/// Square parts: porch, nave, roofs, buttresses, the south door.
fn body() -> Grid {
    let mut g = Grid::default();
    shell(&mut g, (-17, -12), (-6, 6), PORCH_TOP, true);
    shell(&mut g, (-11, 4), (-6, 6), NAVE_TOP, false);
    gable(&mut g, (-17, -12), (-6, 6), PORCH_TOP + 1, &|u, _| {
        if u < -16 {
            BLUE
        } else {
            ROOF
        }
    });
    gable(&mut g, (-11, 4), (-6, 6), NAVE_TOP + 1, &|_, _| ROOF);
    for (u, v) in [
        (-17, -7),
        (-17, 7),
        (-12, -7),
        (-12, 7),
        (-11, -7),
        (-11, 7),
        (-4, -7),
        (-4, 7),
        (4, -7),
        (4, 7),
    ] {
        buttress(&mut g, u, v, if u < -11 { PORCH_TOP } else { NAVE_TOP - 1 });
    }
    // the south door of the porch: pointed Gothic frame, dark leaf
    let (dx, dz) = cell(-14, 6);
    for (du, y, blk) in [
        (0, 1, GLASSY),
        (0, 2, GLASSY),
        (0, 3, GLASSY),
        (1, 1, GLASSY),
        (1, 2, GLASSY),
        (1, 3, TRIM),
        (-1, 1, TRIM),
        (-1, 2, TRIM),
        (-1, 3, TRIM),
        (0, 4, TRIM),
        (2, 1, TRIM),
        (2, 2, TRIM),
    ] {
        g.set(dx + du, y, dz, b(blk));
    }
    g
}

/// Altar apse and the two side apses: round walls, blue fresco band, half-cone shingle roofs.
fn apses(g: &mut Grid, fr: &Fr) {
    let c = (7.5, 0.0);
    spin(g, fr, c, 8.0, (0, APSE_TOP + 6), &|y, u, v| {
        let (du, dv) = (u - c.0, v - c.1);
        let d = du.hypot(dv);
        if u < 4.5 || d > 6.0 {
            return None;
        }
        if y <= APSE_TOP {
            if y == 0 {
                return Some(b(PLINTH));
            }
            if d <= 4.2 {
                return None;
            }
            let a = dv.atan2(du).abs();
            let slit = a % 0.8 < 0.12 && d > 4.8 && (3..=5).contains(&y) && a < 1.5;
            return Some(b(if slit {
                GLASSY
            } else {
                skin('A', 0, y, APSE_TOP)
            }));
        }
        let r = 6.0 * (1.0 - f64::from(y - APSE_TOP) / 7.0);
        (d <= r.max(0.75)).then(|| b(ROOF))
    });
    for sv in [-6.0, 6.0] {
        let c = (2.5, sv);
        spin(g, fr, c, 4.0, (0, SIDE_TOP + 4), &|y, u, v| {
            let (du, dv) = (u - c.0, v - c.1);
            let d = du.hypot(dv);
            if v.abs() < 6.5 || d > 2.8 {
                return None;
            }
            if y <= SIDE_TOP {
                if y == 0 {
                    return Some(b(PLINTH));
                }
                if d <= 1.2 {
                    return None;
                }
                return Some(b(if y == SIDE_TOP { TRIM } else { BLUE }));
            }
            let r = 2.8 * (1.0 - f64::from(y - SIDE_TOP) / 5.0);
            (d <= r.max(0.75)).then(|| b(ROOF))
        });
    }
}

/// Tower over the naos: round drum with niches, cornice, brown cone, iron cross (est. 26 m).
fn tower(g: &mut Grid, fr: &Fr) {
    let c = TOWER_C;
    spin(g, fr, c, 4.0, (NAVE_TOP + 1, DRUM_TOP), &|y, u, v| {
        let (du, dv) = (u - c.0, v - c.1);
        let d = du.hypot(dv);
        if d > 2.6 {
            return None;
        }
        let sector = (dv.atan2(du).rem_euclid(TAU) / TAU * 16.0) as i32;
        let niche =
            sector % 2 == 0 && d > 1.6 && ((17..=18).contains(&y) || (20..=21).contains(&y));
        Some(b(if niche {
            GLASSY
        } else if y == DRUM_TOP {
            TRIM
        } else {
            BLUE
        }))
    });
    spin(g, fr, c, 4.0, (DRUM_TOP + 1, DRUM_TOP + 1), &|_, u, v| {
        ((u - c.0).hypot(v - c.1) <= 3.0).then(|| b(TRIM))
    });
    spin(g, fr, c, 4.0, (DRUM_TOP + 2, DRUM_TOP + 8), &|y, u, v| {
        let r = 3.0 * (1.0 - f64::from(y - DRUM_TOP - 1) / 8.0);
        ((u - c.0).hypot(v - c.1) <= r.max(0.75)).then(|| b(ROOF))
    });
    let (wx, wz) = fr.world(c.0, c.1);
    g.set(
        wx.floor() as i32,
        DRUM_TOP + 9,
        wz.floor() as i32,
        b(IRON_BARS),
    );
}

pub fn build() -> PalettizedSchematic {
    let g = body();
    let (mut world, anchor) = turn(&g, TURN_DEG, (f64::from(OX) + 0.5, f64::from(OZ) + 0.5));
    debug_assert_eq!(
        anchor,
        (ANCHOR_X, ANCHOR_Z),
        "anchor moved: update ANCHOR_X/Z"
    );
    let fr = Fr::new(anchor);
    apses(&mut world, &fr);
    tower(&mut world, &fr);
    finish(&world)
}
