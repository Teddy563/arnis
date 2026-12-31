//! Frauenkirche Dresden (Dresden, Q157229) at one block per metre, x east, y up, z south.
//!
//! Baroque central-plan church by George Bahr (1726-43, rebuilt 1994-2005), 91.24 m to the cross tip:
//! a near-square body with rounded corners and three window tiers on a low plinth, four corner stair
//! towers with small cupolas, a pediment bay on each side, the east chancel (a half ellipse), the
//! square-to-round roof mass, the eight-ribbed stone dome ("Steinerne Glocke", 26.15 m wide at its
//! shoulder, a bell: flare from the roof mass, full radius from about 40 to 52 m, curving in to the
//! 67 m viewing platform) with eight lucarne windows, the lantern, its onion cap and the gilded
//! cross. Pale sandstone with sparse dark original blocks set flush (more of them low down).
//! The body, chancel and pediments are built square and turned with `kit::turn`; the radially
//! symmetric or small parts (roof mass, octagonal stair towers, dome, lantern) are drawn after the
//! turn straight in the world grid from the turned frame, so their curves stay clean.
//!
//! Sources: Wikipedia (de/en) Frauenkirche (Dresden): height 91.24 m, length 50.02 m (west-east, chancel
//! included), width 41.96 m, dome outer diameter 26.15 m, dome 24 m high from about 40 m, viewing platform
//! 67.06 m, cross 8 m; Wikidata Q157229; OSM way 23040893 (outline 43 m square body + chancel, main axis
//! 13.2 degrees from east toward south) and its building:part ways (dome centre = way 23040895; stair towers: pyramidal part 0-39 m, onion 28-49 m).
//! Built square (long axis along x), then turned onto the OSM axis with `kit::turn`.

use super::kit::*;
use std::f64::consts::PI;

/// Point on the ground the model anchor is pinned to: the dome centre (OSM way 23040895).
pub const LAT: f64 = 51.051957;
pub const LON: f64 = 13.741584;
/// OSM building:part ways inside the church outline (the outline way itself carries the wikidata tag).
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 1572316415),
    ("way", 1573181531),
    ("way", 1573181532),
    ("way", 462406702),
    ("way", 462406694),
    ("way", 462406695),
    ("way", 462406699),
    ("way", 462406698),
    ("way", 23040896),
    ("way", 462406693),
    ("way", 462406696),
    ("way", 462406697),
    ("way", 462406692),
    ("way", 23040895),
    ("way", 1572316412),
    ("way", 1573181529),
    ("way", 1573181527),
    ("way", 23040894),
    ("way", 1572311184),
    ("way", 1573181534),
    ("way", 1572316413),
    ("way", 1579954648),
    ("way", 1572311185),
    ("way", 1573181530),
    ("way", 1573181533),
    ("way", 1579954649),
    ("way", 467241922),
    ("way", 1579954647),
    ("way", 1572311180),
    ("way", 1572316414),
    ("way", 1572311182),
    ("way", 1572316418),
    ("way", 1572316416),
    ("way", 1579954650),
    ("way", 1572316417),
    ("way", 1579954654),
    ("way", 462645945),
    ("way", 1572311183),
    ("way", 1572311160),
    ("way", 1572311176),
    ("way", 1572311161),
    ("way", 1572311159),
    ("way", 1572311162),
    ("way", 1572311179),
    ("way", 1572311177),
    ("way", 1572311178),
    ("way", 387503008),
    ("way", 1572311163),
    ("way", 1579954651),
    ("way", 1579954653),
    ("way", 1572311175),
    ("way", 1572311164),
    ("way", 1579954652),
    ("way", 1198594104),
    ("way", 1198594101),
    ("way", 1572311181),
    ("way", 1573181523),
    ("way", 1573181526),
    ("way", 1572311172),
    ("way", 1572311165),
    ("way", 1572311166),
    ("way", 1572311170),
    ("way", 1572311158),
    ("way", 1572311167),
    ("way", 1572311168),
    ("way", 1572311157),
    ("way", 1572311173),
    ("way", 1572311171),
    ("way", 1573181525),
    ("way", 1572311169),
    ("way", 1573181524),
    ("way", 1572311174),
];
/// Model XZ that lands on (`LAT`, `LON`) after the turn: the pivot lands at (25, 25); 0.9 m less moves the church onto the OSM outline.
pub const ANCHOR_X: f64 = 24.1;
pub const ANCHOR_Z: f64 = 24.1;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 29.0;
pub const SUPPRESS_HALF_Z: f64 = 26.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 32;
pub const HEIGHT: i32 = 91;

/// Bearing of the church axis, degrees clockwise from east (OSM outline min-rectangle axis).
const BEARING: f64 = 13.2;
/// Body square (cells, inclusive): 41 m, a metre inside the 43 m OSM outline box (real wall plan 41.96 m).
const X0: i32 = 10;
const X1: i32 = 50;
const Z0: i32 = 4;
const Z1: i32 = 44;
/// Dome centre cell.
const CX: i32 = 30;
const CZ: i32 = 24;
/// Chancel: half ellipse east of the body, centre on the east face plane.
const APSE_CX: f64 = 51.0;
const APSE_RX: f64 = 8.5;
const APSE_RZ: f64 = 8.0;

/// Heights (m above ground).
const PLINTH_TOP: i32 = 2;
const CORNICE_TOP: i32 = 24;
const ROOF_TOP: i32 = 39;
const DOME_BASE: i32 = 40;
/// Top layer of the dome shell; the viewing platform deck is the layer above it.
const DOME_TOP: i32 = 65;
const PLATFORM: i32 = 66;
const CROSS_TOP: i32 = 90;
/// Corner stair towers: centre offset from the dome centre, square stage top, octagon top, cornice, lantern top.
const TOWER_OFF: f64 = 15.0;
const TOWER_SQUARE_TOP: i32 = 28;
const TOWER_OCT_TOP: i32 = 37;
const TOWER_LANTERN_TOP: i32 = 41;

fn y(h: i32) -> i32 {
    GROUND_Y + h
}

fn hash(x: i32, h: i32, z: i32) -> u32 {
    let mut v = (x as u32).wrapping_mul(73856093)
        ^ (h as u32).wrapping_mul(19349663)
        ^ (z as u32).wrapping_mul(83492791);
    v ^= v >> 13;
    v = v.wrapping_mul(0x5bd1e995);
    v ^ (v >> 15)
}

/// Dark original stone: sparse single blocks set flush, most of them low down where old stone was reused.
fn weathered(x: i32, h: i32, z: i32) -> Option<Block> {
    let per_mille = match h {
        ..=3 => 90,
        4..=25 => 60,
        26..=40 => 40,
        _ => 30,
    };
    let r = hash(x, h, z) % 1000;
    (r < per_mille).then(|| {
        if hash(z, h, x).is_multiple_of(3) {
            TUFF
        } else {
            ANDESITE
        }
    })
}

/// Facade courses: plinth and belt courses in cut sandstone.
fn is_course(h: i32) -> bool {
    h <= PLINTH_TOP || matches!(h, 4 | 10 | 16 | 22 | 23 | 24)
}

/// One wall block: smooth pale sandstone, cut sandstone courses, sparse dark original stones.
fn stone(x: i32, h: i32, z: i32) -> Part {
    if let Some(d) = weathered(x, h, z) {
        return b(d);
    }
    b(if is_course(h) {
        CUT_SANDSTONE
    } else {
        SMOOTH_SANDSTONE
    })
}

fn glass() -> Part {
    b(BLACK_STAINED_GLASS)
}

fn put(g: &mut Grid, x: i32, h: i32, z: i32) {
    g.set(x, y(h), z, stone(x, h, z));
}

/// Whether a corner cell is cut off, `i` and `j` counting cells in from the corner (radius about 3.5 m).
fn rounded(i: i32, j: i32) -> bool {
    i < 4 && j < 4 && (3 - i).pow(2) + (3 - j).pow(2) > 9
}

fn corner_cut(x: i32, z: i32) -> bool {
    rounded((x - X0).min(X1 - x), (z - Z0).min(Z1 - z))
}

fn in_apse(x: i32, z: i32, scale: f64) -> bool {
    let u = (f64::from(x) + 0.5 - APSE_CX) / (APSE_RX * scale);
    let v = (f64::from(z) - f64::from(CZ)) / (APSE_RZ * scale);
    f64::from(x) + 0.5 >= APSE_CX && u * u + v * v <= 1.0
}

/// Face `f` (0 N, 1 S, 2 W, 3 E): cell at position `s` along the face and depth `d` from the outside.
fn face_cell(f: usize, s: i32, d: i32) -> (i32, i32) {
    match f {
        0 => (X0 + s, Z0 + d),
        1 => (X0 + s, Z1 - d),
        2 => (X0 + d, Z0 + s),
        _ => (X1 - d, Z0 + s),
    }
}

/// Last face position (faces are 41 cells, positions 0..=40, middle at 20).
const SIDE: i32 = X1 - X0;

/// Position inside the corner tower (0..=10) of face position `s`, or None in the middle section.
fn tower_pos(s: i32) -> Option<i32> {
    let t = s.min(SIDE - s);
    (t <= 10).then_some(t)
}

/// Whether a facade cell on the outer plane (d = 0) stays: plinth, belt courses, cornice, pilasters.
fn keep_outer(s: i32, h: i32) -> bool {
    if is_course(h) {
        return true;
    }
    match tower_pos(s) {
        Some(t) => t == 2 || t == 8,
        None => matches!(s, 11 | 16 | 24 | 29),
    }
}

fn window_col(s: i32) -> bool {
    match tower_pos(s) {
        Some(t) => (4..=6).contains(&t),
        None => matches!(s, 13 | 14 | 19 | 20 | 21 | 26 | 27),
    }
}

fn window_row(h: i32) -> bool {
    matches!(h, 5..=9 | 11..=15 | 17..=21)
}

fn door_col(s: i32) -> bool {
    (19..=21).contains(&s)
}

/// Plinth, three window tiers with belt courses, pilasters, doors and the cornice, on all four faces.
fn body(g: &mut Grid) {
    for z in Z0..=Z1 {
        for x in X0..=X1 {
            if corner_cut(x, z) {
                continue;
            }
            g.set(x, 0, z, b(STONE_BRICKS)); // foundation course below ground
            for h in 0..=CORNICE_TOP {
                put(g, x, h, z);
            }
        }
    }
    for f in 0..4 {
        let back = [Dir::S, Dir::N, Dir::E, Dir::W][f];
        for s in 0..=SIDE {
            for h in 0..=CORNICE_TOP {
                let (x, z) = face_cell(f, s, 0);
                let (xi, zi) = face_cell(f, s, 1);
                let door = f != 3 && door_col(s) && h <= 8;
                if door || !keep_outer(s, h) {
                    g.clear(x, y(h), z);
                }
                if door {
                    g.set(xi, y(h), zi, b(DARK_OAK_PLANKS));
                } else if window_col(s) && window_row(h) && g.get(xi, y(h), zi).is_some() {
                    g.set(xi, y(h), zi, glass());
                }
                if g.get(x, y(h), z).is_none() {
                    continue;
                }
                // Cove under the cornice (hung stair, back to the wall) and a slab on top of it.
                if h == 22 {
                    g.set(x, y(h), z, hung(SMOOTH_SANDSTONE_STAIRS, back));
                } else if h == CORNICE_TOP {
                    g.set(x, y(h), z, Part::Slab(CUT_SANDSTONE_SLAB, false));
                }
            }
        }
    }
}

/// Square lower stage of the four stair towers above the cornice (the octagons rise after the turn).
fn tower_stages(g: &mut Grid) {
    for (ox, oz, sx, sz) in [
        (X0, Z0, 1, 1),
        (X1, Z0, -1, 1),
        (X0, Z1, 1, -1),
        (X1, Z1, -1, -1),
    ] {
        let at = |i: i32, j: i32| (ox + sx * i, oz + sz * j);
        for h in CORNICE_TOP + 1..=TOWER_SQUARE_TOP {
            let lo = i32::from(h != TOWER_SQUARE_TOP);
            for j in lo..=10 - lo {
                for i in lo..=10 - lo {
                    if rounded(i - lo, j - lo) {
                        continue;
                    }
                    let (x, z) = at(i, j);
                    put(g, x, h, z);
                    let slit = (i == 1 && (4..=6).contains(&j)) || (j == 1 && (4..=6).contains(&i));
                    if slit && (26..=27).contains(&h) {
                        g.set(x, y(h), z, glass());
                    }
                }
            }
        }
    }
}

/// Attic with a pediment above the middle section of each face.
fn pediments(g: &mut Grid) {
    for f in 0..4 {
        for d in 1..=3 {
            for s in 11..=29 {
                let (x, z) = face_cell(f, s, d);
                for h in CORNICE_TOP + 1..=CORNICE_TOP + 4 {
                    put(g, x, h, z);
                }
            }
        }
        for d in 0..=3 {
            for s in 10..=30 {
                let (x, z) = face_cell(f, s, d);
                put(g, x, CORNICE_TOP + 5, z);
            }
        }
        // Triangular gable, base 13 wide, rising one cell per side per layer.
        for k in 0..=6 {
            for d in 1..=3 {
                for s in 14 + k..=26 - k {
                    let (x, z) = face_cell(f, s, d);
                    let h = CORNICE_TOP + 6 + k;
                    put(g, x, h, z);
                    if d == 1 && k == 1 && (19..=21).contains(&s) {
                        g.set(x, y(h), z, glass());
                    }
                }
            }
        }
    }
}

/// East chancel: a half-elliptic apse with two window tiers, a cornice and a stepped half-cone roof.
fn chancel(g: &mut Grid) {
    for z in Z0 + 10..=Z1 - 10 {
        for x in X1 + 1..=X1 + 9 {
            if !in_apse(x, z, 1.0) {
                continue;
            }
            g.set(x, 0, z, b(STONE_BRICKS));
            let rim = !in_apse(x, z, 0.9);
            let ang = (f64::from(z) - f64::from(CZ)).atan2(f64::from(x) + 0.5 - APSE_CX);
            let col = ((ang + PI / 2.0) / (PI / 5.0)).fract().abs();
            for h in 0..=22 {
                let win = rim && (0.4..0.6).contains(&col) && window_row(h) && h < 17;
                if win {
                    g.set(x, y(h), z, glass());
                } else {
                    put(g, x, h, z);
                }
            }
            for h in 23..=28 {
                if in_apse(x, z, 0.95 - 0.14 * f64::from(h - 23)) {
                    put(g, x, h, z);
                }
            }
        }
    }
}

/// The turned frame: where the pivot (dome centre) landed and the turn's sine and cosine, to
/// rasterise shapes defined in the church's own frame straight into world cells.
struct Frame {
    ax: f64,
    az: f64,
    s: f64,
    c: f64,
}

impl Frame {
    fn new(a: (f64, f64)) -> Self {
        let (s, c) = BEARING.to_radians().sin_cos();
        Frame {
            ax: a.0,
            az: a.1,
            s,
            c,
        }
    }

    /// World point (continuous) of the model offset (`u`, `v`) from the pivot.
    fn world(&self, u: f64, v: f64) -> (f64, f64) {
        (
            self.ax + self.c * u - self.s * v,
            self.az + self.s * u + self.c * v,
        )
    }

    /// World cell containing the model offset (`u`, `v`).
    fn cell(&self, u: f64, v: f64) -> (i32, i32) {
        let (x, z) = self.world(u, v);
        (x.floor() as i32, z.floor() as i32)
    }

    /// Calls `f(x, z, u, v)` for every world cell within `r` of the model offset (`cu`, `cv`), with
    /// (`u`, `v`) the cell centre in the church frame relative to that offset.
    fn each(&self, cu: f64, cv: f64, r: f64, mut f: impl FnMut(i32, i32, f64, f64)) {
        let (wx, wz) = self.world(cu, cv);
        let n = r.ceil() as i32 + 1;
        for z in wz.floor() as i32 - n..=wz.floor() as i32 + n {
            for x in wx.floor() as i32 - n..=wx.floor() as i32 + n {
                let (dx, dz) = (f64::from(x) + 0.5 - wx, f64::from(z) + 0.5 - wz);
                f(x, z, self.c * dx + self.s * dz, -self.s * dx + self.c * dz);
            }
        }
    }
}

/// Square-to-round roof mass from the cornice to the foot of the dome, a superellipse that rounds
/// from the square plan (half width 18, exponent 4) to a circle of radius 14.5 at the top.
fn roof(g: &mut Grid, fr: &Frame) {
    fr.each(0.0, 0.0, 20.0, |x, z, u, v| {
        for h in CORNICE_TOP + 1..ROOF_TOP {
            let t = f64::from(h - CORNICE_TOP - 1) / f64::from(ROOF_TOP - CORNICE_TOP - 2);
            let a = 14.5 + 3.5 * (1.0 - t).powf(1.6);
            let n = 2.0 + 2.0 * (1.0 - t).powf(1.2);
            if u.abs().powf(n) + v.abs().powf(n) <= a.powf(n) {
                put(g, x, h, z);
            }
        }
        if u.hypot(v) <= 14.3 {
            put(g, x, ROOF_TOP, z);
        }
    });
}

/// Outer radius of the stone dome at height `h` m: a bell flaring from the roof mass, full radius
/// (13.07 m, 26.15 m across) from about 40 to 52 m, then curving in to the platform at 66 m.
fn dome_r(h: f64) -> f64 {
    if h < 46.0 {
        13.07 - 1.4 * ((46.0 - h) / 6.0).powi(2)
    } else if h < 52.0 {
        13.07 - 0.4 * ((h - 46.0) / 6.0).powi(2)
    } else {
        let u = ((h - 52.0) / 14.0).min(1.0);
        6.8 + 5.87 * (1.0 - u * u).max(0.0).powf(0.8)
    }
}

/// Angular offset (rad) of `phi` from the nearest of the eight directions at `phase` + k * 45 degrees.
fn off_ray(phi: f64, phase: f64) -> f64 {
    let k = (phi - phase) / (PI / 4.0);
    (k - k.round()) * (PI / 4.0)
}

/// The "Steinerne Glocke": a smooth profile of revolution in cut sandstone (full blocks, slabs where
/// the surface sits within a block), eight smooth-sandstone ribs set flush and eight windows near the foot.
fn dome(g: &mut Grid, fr: &Frame) {
    // Ring cornice at the foot.
    fr.each(0.0, 0.0, 15.0, |x, z, u, v| {
        if u.hypot(v) <= 14.9 {
            g.set(x, y(ROOF_TOP), z, b(CUT_SANDSTONE));
        }
    });
    for h in DOME_BASE..=DOME_TOP {
        let hf = f64::from(h);
        fr.each(0.0, 0.0, 14.5, |x, z, u, v| {
            let d = u.hypot(v);
            let phi = v.atan2(u);
            let rib = h >= 44 && d * off_ray(phi, 0.0).sin().abs() < 0.8;
            let (lo, hi) = (dome_r(hf + 0.25), dome_r(hf + 0.75));
            if d > lo.max(hi) {
                return;
            }
            let rm = dome_r(hf + 0.5);
            let wphi = off_ray(phi, PI / 8.0);
            let window =
                (42..=46).contains(&h) && d * wphi.sin().abs() < if h == 46 { 0.6 } else { 1.1 };
            if window && d > rm - 1.0 {
                return;
            }
            if window && d > rm - 2.0 {
                g.set(x, y(h), z, glass());
            } else if d <= lo.min(hi) {
                let part = match weathered(x, h, z) {
                    Some(dark) => b(dark),
                    None if rib => b(SMOOTH_SANDSTONE),
                    None => b(CUT_SANDSTONE),
                };
                g.set(x, y(h), z, part);
            } else {
                g.set(x, y(h), z, Part::Slab(CUT_SANDSTONE_SLAB, hi > lo));
            }
        });
    }
}

/// Viewing platform with railing, columned lantern, onion cap, gilded ball and cross.
fn lantern(g: &mut Grid, fr: &Frame) {
    fr.each(0.0, 0.0, 8.0, |x, z, u, v| {
        let d = u.hypot(v);
        if d <= 7.4 {
            g.set(x, y(PLATFORM), z, b(CUT_SANDSTONE));
        }
        if (6.4..7.4).contains(&d) {
            g.set(x, y(PLATFORM + 1), z, Part::Joined(SANDSTONE_WALL));
        }
        // Lantern: eight posts with dark glass between, open inside.
        if (2.6..4.4).contains(&d) {
            let post = d * off_ray(v.atan2(u), 0.0).sin().abs() < 0.9;
            for h in PLATFORM + 1..PLATFORM + 7 {
                g.set(x, y(h), z, if post { stone(x, h, z) } else { glass() });
            }
        }
        if d <= 5.2 {
            g.set(x, y(PLATFORM + 7), z, b(CUT_SANDSTONE));
        }
        // Onion cap.
        for (i, r) in [4.0, 4.3, 4.3, 3.9, 3.2, 2.4, 1.6, 0.9]
            .into_iter()
            .enumerate()
        {
            if d <= r {
                g.set(x, y(PLATFORM + 8 + i as i32), z, b(SMOOTH_SANDSTONE));
            }
        }
        // Gilded ball.
        if d <= 1.2 {
            g.set(x, y(PLATFORM + 18), z, b(GOLD_BLOCK));
            g.set(x, y(PLATFORM + 19), z, b(GOLD_BLOCK));
        }
    });
    // Neck, then cross with its arm along the church axis (one cell thick).
    let (cx, cz) = fr.cell(0.0, 0.0);
    for h in PLATFORM + 16..=PLATFORM + 17 {
        g.set(cx, y(h), cz, b(SMOOTH_SANDSTONE));
    }
    for h in PLATFORM + 20..=CROSS_TOP {
        g.set(cx, y(h), cz, b(GOLD_BLOCK));
    }
    for du in [-1.0, 1.0] {
        let (ax, az) = fr.cell(du, 0.0);
        g.set(ax, y(CROSS_TOP - 2), az, b(GOLD_BLOCK));
        // The turned frame can put the arm diagonal to the shaft: bridge the corner.
        if ax != cx && az != cz {
            g.set(ax, y(CROSS_TOP - 2), cz, b(GOLD_BLOCK));
        }
    }
}

/// Slender octagonal stair tower on the square stage: windowed shaft, cornice, small glazed lantern,
/// onion cap and gilded spike. Octagon of apothem `a` at layer `h`, tested in the tower frame.
#[allow(clippy::approx_constant)]
fn in_octagon(u: f64, v: f64, a: f64) -> bool {
    u.abs() <= a && v.abs() <= a && u.abs() + v.abs() <= a * 1.4142
}

fn towers(g: &mut Grid, fr: &Frame) {
    for (su, sv) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let (cu, cv) = (su * TOWER_OFF, sv * TOWER_OFF);
        fr.each(cu, cv, 6.5, |x, z, u, v| {
            let d = u.hypot(v);
            for h in TOWER_SQUARE_TOP + 1..=TOWER_OCT_TOP {
                if in_octagon(u, v, 4.2) {
                    let shell = !in_octagon(u, v, 3.2);
                    // Window in the middle of each of the eight faces; corners stay stone.
                    let k = (v.atan2(u) / (PI / 4.0)).round() * (PI / 4.0);
                    let along = d * (v.atan2(u) - k).sin();
                    if shell && along.abs() < 1.0 && (31..=35).contains(&h) {
                        g.set(x, y(h), z, glass());
                    } else {
                        put(g, x, h, z);
                    }
                }
            }
            // Cornice, then the lantern with posts at the corners and glass between.
            if in_octagon(u, v, 5.0) {
                g.set(x, y(TOWER_OCT_TOP + 1), z, b(CUT_SANDSTONE));
            }
            if in_octagon(u, v, 2.7) {
                for h in TOWER_OCT_TOP + 2..=TOWER_LANTERN_TOP {
                    let shell = !in_octagon(u, v, 1.7);
                    let k = (v.atan2(u) / (PI / 4.0)).round() * (PI / 4.0);
                    let along = d * (v.atan2(u) - k).sin();
                    g.set(
                        x,
                        y(h),
                        z,
                        if shell && along.abs() < 0.8 {
                            glass()
                        } else {
                            stone(x, h, z)
                        },
                    );
                }
            }
            // Onion cap.
            for (i, r) in [3.2, 3.4, 3.0, 2.3, 1.5, 0.8].into_iter().enumerate() {
                if d <= r {
                    g.set(
                        x,
                        y(TOWER_LANTERN_TOP + 1 + i as i32),
                        z,
                        b(SMOOTH_SANDSTONE),
                    );
                }
            }
        });
        let (sx, sz) = fr.cell(cu, cv);
        for h in TOWER_LANTERN_TOP + 7..=TOWER_LANTERN_TOP + 8 {
            g.set(sx, y(h), sz, b(GOLD_BLOCK));
        }
    }
}

/// Body, chancel, pediments and tower stages, built square.
fn model() -> Grid {
    let mut g = Grid::default();
    body(&mut g);
    chancel(&mut g);
    pediments(&mut g);
    tower_stages(&mut g);
    g
}

/// The finished model: the square part turned onto the church axis, then the roof mass, towers,
/// dome and lantern drawn in the turned frame.
fn turned() -> (Grid, (f64, f64)) {
    let pivot = (f64::from(CX) + 0.5, f64::from(CZ) + 0.5);
    let (mut g, a) = turn(&model(), BEARING, pivot);
    let fr = Frame::new(a);
    roof(&mut g, &fr);
    towers(&mut g, &fr);
    dome(&mut g, &fr);
    lantern(&mut g, &fr);
    (g, a)
}

pub fn build() -> PalettizedSchematic {
    finish(&turned().0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchor_and_height_match_the_turned_model() {
        let (t, a) = turned();
        let top = t.cells.keys().map(|c| c.1).max().unwrap();
        let reach = t
            .cells
            .keys()
            .map(|&(x, _, z)| (f64::from(x) - a.0).hypot(f64::from(z) - a.1))
            .fold(0.0, f64::max);
        assert_eq!(
            (25.0, 25.0),
            a,
            "reach {reach} top {top} cells {}",
            t.cells.len()
        );
        assert_eq!(top + 1 - GROUND_Y, HEIGHT);
        assert!(reach <= f64::from(REACH_M));
        assert!(t.cells.keys().all(|&(x, _, z)| x >= 0 && z >= 0));
    }
}
