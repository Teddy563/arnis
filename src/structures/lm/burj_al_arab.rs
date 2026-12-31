//! Burj Al Arab (Dubai, Q62939) at one block per metre, x east, y up, z south.
//!
//! Plan from the OSM footprint: a wedge (V) of two straight hotel wings that meet in a spine at the
//! back, closed at the front by the curved "sail" (a circle arc). The wings are glass curtain walls
//! under a white X-braced exoskeleton; the sail is white fabric panels. Above the 205 m roof the
//! plan shrinks toward the spine into the tapering sail, ending in the mast (321 m in all).
//! The island ground comes from OSM, so nothing is drawn beyond the outline but the braces' reveal.
//! Al Muntaha restaurant and the helipad project from the two wings at about 200 and 210 m.
//! The OSM arc faces south-east, toward the shore and the access bridge, so the sail is built there.

use super::kit::*;

/// Point on the ground the model anchor is pinned to.
pub const LAT: f64 = 25.14125;
pub const LON: f64 = 55.1853;
/// OSM elements the model replaces besides those tagged `wikidata=Q62939`.
pub const OSM_IDS: &[(&str, u64)] = &[("way", 1173799867)];
/// Model XZ that lands on (`LAT`, `LON`).
pub const ANCHOR_X: f64 = ORG_X as f64;
pub const ANCHOR_Z: f64 = ORG_Z as f64;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 3;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 60.0;
pub const SUPPRESS_HALF_Z: f64 = 58.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 92;
pub const HEIGHT: i32 = TOP + 1;

/// Model cell of the OSM point (0, 0).
const ORG_X: i32 = 75;
const ORG_Z: i32 = 78;
/// Model extent in OSM metres around the anchor, x east, z south.
const X_RANGE: (i32, i32) = (-70, 65);
const Z_RANGE: (i32, i32) = (-72, 60);

/// Plan in metres from the anchor: spine tip, the two wing ends and the sail circle.
const V: (f64, f64) = (-50.0, -48.0);
const P_NORTH: (f64, f64) = (47.0, -23.0);
const P_SOUTH: (f64, f64) = (1.0, 40.0);
const SAIL_C: (f64, f64) = (-10.23, -15.97);
const SAIL_R: f64 = 57.44;

/// Heights above the deck.
const WING_TOP: i32 = 205;
const TAPER_FROM: i32 = 110;
const SHELL_TOP: i32 = 270;
const TOP: i32 = 321;
const FLOOR: i32 = 6;
const UPPER_FLOOR: i32 = 15;
const PODIUM_H: i32 = 9;
/// Widths in metres.
const WING_W: f64 = 13.0;
const SPINE_LEN: f64 = 14.0;
const LEG_W: f64 = 3.2;
/// Exoskeleton bays along a wing and up the tower.
const BAY_W: f64 = 33.0;
const BAY_H: i32 = 50;
const BRACE_TOP: i32 = 250;

const FABRIC: Block = WHITE_CONCRETE;
const FRAME: Block = SMOOTH_QUARTZ;
const GLASS_WING: Block = LIGHT_BLUE_STAINED_GLASS;
const SLAB: Block = SMOOTH_STONE;

type P = (f64, f64);

fn sub(a: P, b: P) -> P {
    (a.0 - b.0, a.1 - b.1)
}

fn unit(a: P) -> P {
    let l = a.0.hypot(a.1);
    (a.0 / l, a.1 / l)
}

fn cross(a: P, b: P) -> f64 {
    a.0 * b.1 - a.1 * b.0
}

fn dot(a: P, b: P) -> f64 {
    a.0 * b.0 + a.1 * b.1
}

/// Scale of the sail circle: 1 up to `TAPER_FROM`, then the sail draws in toward the spine.
fn scale(h: i32) -> f64 {
    if h <= TAPER_FROM {
        return 1.0;
    }
    let t = f64::from(h - TAPER_FROM) / f64::from(SHELL_TOP - TAPER_FROM);
    1.0 - 0.88 * t.min(1.0).powf(1.7)
}

/// Signed distances (m, positive inside) of a point from the two wing faces and the sail arc.
struct Frame {
    wing_n: f64,
    wing_s: f64,
    sail: f64,
    /// Distance from the spine tip along the plan axis.
    u: f64,
    /// Position along the north / south wing face from the spine tip.
    t_n: f64,
    t_s: f64,
    /// Angle round the sail circle centre.
    theta: f64,
}

struct Plan {
    e_n: P,
    e_s: P,
    axis: P,
}

impl Plan {
    fn new() -> Plan {
        let e_n = unit(sub(P_NORTH, V));
        let e_s = unit(sub(P_SOUTH, V));
        Plan {
            e_n,
            e_s,
            axis: unit((e_n.0 + e_s.0, e_n.1 + e_s.1)),
        }
    }

    fn frame(&self, q: P, s: f64) -> Frame {
        let w = sub(q, V);
        let c = (V.0 + s * (SAIL_C.0 - V.0), V.1 + s * (SAIL_C.1 - V.1));
        let rel = sub(q, c);
        Frame {
            wing_n: cross(self.e_n, w),
            wing_s: cross(w, self.e_s),
            sail: s * SAIL_R - rel.0.hypot(rel.1),
            u: dot(w, self.axis),
            t_n: dot(w, self.e_n),
            t_s: dot(w, self.e_s),
            theta: rel.1.atan2(rel.0),
        }
    }
}

/// The white X bracing of the exoskeleton at position `t` along a wing face and height `h`.
fn brace(t: f64, h: i32) -> bool {
    if !(2..=BRACE_TOP).contains(&h) {
        return false;
    }
    let bt = t.rem_euclid(BAY_W);
    let bh = f64::from(h.rem_euclid(BAY_H));
    let rise = f64::from(BAY_H) / BAY_W;
    let chord = h.rem_euclid(BAY_H) < 2;
    let post = bt < 1.6;
    let d1 = (bh - bt * rise).abs() < 1.7;
    let d2 = (bh - (BAY_W - bt) * rise).abs() < 1.7;
    chord || post || d1 || d2
}

/// A wing face cell: glass between spandrels and mullions, or white fabric above the wing roof.
fn wing_skin(t: f64, h: i32) -> Part {
    if brace(t, h) {
        return b(FRAME);
    }
    if h > WING_TOP {
        return b(FABRIC);
    }
    if h % FLOOR == 0 {
        b(SMOOTH_QUARTZ)
    } else if (t as i32) % 8 == 0 {
        b(LIGHT_GRAY_CONCRETE)
    } else {
        b(GLASS_WING)
    }
}

/// A sail cell: fabric bands of two whites with quartz seams, glass lobby at the foot.
fn sail_skin(f: &Frame, h: i32) -> Part {
    let arc = f.theta * SAIL_R / 11.0;
    let band = arc.floor() as i32;
    if h < PODIUM_H {
        return if band.rem_euclid(2) == 0 {
            b(QUARTZ_PILLAR)
        } else {
            b(GLASS)
        };
    }
    if h == PODIUM_H {
        return b(GOLD_BLOCK);
    }
    if h % 24 == 0 {
        b(SMOOTH_QUARTZ)
    } else if band.rem_euclid(2) == 0 {
        b(FABRIC)
    } else {
        b(SMOOTH_QUARTZ)
    }
}

/// One cell of the tower body (wings, spine, sail and the shrinking top), or None outside it.
fn tower(plan: &Plan, q: P, h: i32) -> Option<Part> {
    if h > SHELL_TOP {
        return None;
    }
    let f = plan.frame(q, scale(h));
    let inside = f.wing_n > 0.0 && f.wing_s > 0.0 && f.sail > 0.0;
    if !inside {
        // The braces stand out of both wing faces.
        let near = |d: f64| d <= 0.0 && d > -1.5;
        if f.wing_s > 0.0 && f.sail > 0.0 && f.t_n >= 0.0 && near(f.wing_n) && brace(f.t_n, h) {
            return Some(b(FRAME));
        }
        if f.wing_n > 0.0 && f.sail > 0.0 && f.t_s >= 0.0 && near(f.wing_s) && brace(f.t_s, h) {
            return Some(b(FRAME));
        }
        return None;
    }
    if h < 0 {
        return Some(b(STONE_BRICKS));
    }
    if h == SHELL_TOP {
        return Some(b(FABRIC));
    }
    // Corner legs where each wing meets the sail, and the solid spine at the back.
    if (f.wing_n < LEG_W || f.wing_s < LEG_W) && f.sail < LEG_W {
        return Some(b(if h % 12 == 0 {
            QUARTZ_BRICKS
        } else {
            SMOOTH_QUARTZ
        }));
    }
    if f.u < SPINE_LEN {
        return Some(b(if h % 12 == 0 { QUARTZ_BRICKS } else { FABRIC }));
    }
    let wing_skin_t = if h > WING_TOP { 2.0 } else { 1.2 };
    let sail_skin_t = 1.8;
    if f.sail < sail_skin_t && f.sail <= f.wing_n.min(f.wing_s) + 0.6 {
        return Some(sail_skin(&f, h));
    }
    if f.wing_n < wing_skin_t && f.wing_n <= f.wing_s {
        return Some(wing_skin(f.t_n, h));
    }
    if f.wing_s < wing_skin_t {
        return Some(wing_skin(f.t_s, h));
    }
    interior(&f, h)
}

/// Floors, roof lid and the gold-trimmed atrium walls behind the skin.
fn interior(f: &Frame, h: i32) -> Option<Part> {
    if h == 0 {
        return Some(b(SLAB));
    }
    if h == WING_TOP {
        return Some(b(SMOOTH_QUARTZ));
    }
    if h > WING_TOP {
        return (h % UPPER_FLOOR == 0).then(|| b(SLAB));
    }
    let in_wing = f.wing_n < WING_W || f.wing_s < WING_W;
    if in_wing {
        return (h % FLOOR == 0).then(|| b(SLAB));
    }
    // Atrium: only its inner wing walls, trimmed with gold balconies at every floor.
    let wall = (f.wing_n < WING_W + 1.0) || (f.wing_s < WING_W + 1.0);
    wall.then(|| {
        if h % FLOOR == 0 {
            b(GOLD_BLOCK)
        } else {
            b(WHITE_STAINED_GLASS)
        }
    })
}

fn at(g: &mut Grid, x: i32, h: i32, z: i32, part: Part) {
    g.set(x, h + GROUND_Y, z, part);
}

/// Model cell of an OSM point (metres east, south of the anchor).
fn cell(p: P) -> (i32, i32) {
    (
        (p.0 + f64::from(ORG_X)).floor() as i32,
        (p.1 + f64::from(ORG_Z)).floor() as i32,
    )
}

/// Straight run of cells between two (OSM x, z, height) points.
fn strut(g: &mut Grid, a: (f64, f64, f64), z: (f64, f64, f64), part: Part) {
    let n = ((z.0 - a.0)
        .abs()
        .max((z.1 - a.1).abs())
        .max((z.2 - a.2).abs())
        * 2.0)
        .ceil() as i32;
    for i in 0..=n {
        let k = f64::from(i) / f64::from(n.max(1));
        let p = (a.0 + (z.0 - a.0) * k, a.1 + (z.1 - a.1) * k);
        let (x, zz) = cell(p);
        let h = (a.2 + (z.2 - a.2) * k).round() as i32;
        at(g, x, h, zz, part);
        at(g, x + 1, h, zz, part);
        at(g, x, h, zz + 1, part);
    }
}

/// Helipad: a green disc with a white ring and H, cantilevered from the north wing and braced below.
fn helipad(g: &mut Grid, plan: &Plan) {
    const T: f64 = 46.0;
    const R: f64 = 13.0;
    const H: i32 = 210;
    let wall = (V.0 + T * plan.e_n.0, V.1 + T * plan.e_n.1);
    let out = (plan.e_n.1, -plan.e_n.0);
    let centre = (wall.0 + 12.0 * out.0, wall.1 + 12.0 * out.1);
    for x in X_RANGE.0..=X_RANGE.1 {
        for z in Z_RANGE.0..=Z_RANGE.1 {
            let (dx, dz) = (f64::from(x) + 0.5 - centre.0, f64::from(z) + 0.5 - centre.1);
            let r = dx.hypot(dz);
            if r > R {
                continue;
            }
            let (mx, mz) = (x + ORG_X, z + ORG_Z);
            at(g, mx, H - 1, mz, b(SMOOTH_QUARTZ));
            let ring = (11.0..12.2).contains(&r);
            let h_bar = (dx.abs() <= 4.0 && dz.abs() < 0.9)
                || (dx.abs() >= 3.0 && dx.abs() < 4.3 && dz.abs() <= 4.5);
            let deck = if r > R - 1.0 {
                b(SMOOTH_QUARTZ)
            } else if ring || h_bar {
                b(WHITE_CONCRETE)
            } else {
                b(GREEN_CONCRETE)
            };
            at(g, mx, H, mz, deck);
            if r > R - 1.0 && (dx.atan2(dz) * 6.0).rem_euclid(1.0) < 0.5 {
                at(g, mx, H + 1, mz, Part::Joined(IRON_BARS));
            }
        }
    }
    // Three girders from the wing face up to the underside.
    for tau in [-9.0, 0.0, 9.0] {
        let a = (wall.0 + tau * plan.e_n.0, wall.1 + tau * plan.e_n.1);
        let far = (a.0 + 20.0 * out.0, a.1 + 20.0 * out.1);
        strut(g, (a.0, a.1, 190.0), (far.0, far.1, 208.0), b(FRAME));
        strut(g, (a.0, a.1, 203.0), (far.0, far.1, 208.0), b(FRAME));
    }
}

/// Al Muntaha: a glazed half-ellipse restaurant on the south wing, carried on slanting girders.
fn restaurant(g: &mut Grid, plan: &Plan) {
    const T0: f64 = 55.0;
    const HALF_W: f64 = 17.0;
    const DEPTH: f64 = 26.0;
    const FLOOR_H: i32 = 195;
    const ROOF_H: i32 = 203;
    for x in X_RANGE.0..=X_RANGE.1 {
        for z in Z_RANGE.0..=Z_RANGE.1 {
            let q = (f64::from(x) + 0.5, f64::from(z) + 0.5);
            let f = plan.frame(q, 1.0);
            let d = -f.wing_s;
            if d < 0.5 {
                continue;
            }
            let rho = (((f.t_s - T0) / HALF_W).powi(2) + (d / DEPTH).powi(2)).sqrt();
            if rho > 1.0 {
                continue;
            }
            let (mx, mz) = (x + ORG_X, z + ORG_Z);
            at(g, mx, FLOOR_H - 1, mz, b(SMOOTH_QUARTZ));
            at(g, mx, FLOOR_H, mz, b(SLAB));
            at(g, mx, ROOF_H, mz, b(SMOOTH_QUARTZ));
            if rho > 0.93 {
                for h in FLOOR_H + 1..ROOF_H {
                    let mullion = (f.t_s as i32) % 4 == 0;
                    let glass = if mullion {
                        b(QUARTZ_PILLAR)
                    } else {
                        b(LIGHT_BLUE_STAINED_GLASS)
                    };
                    at(g, mx, h, mz, glass);
                }
                at(g, mx, ROOF_H + 1, mz, b(SMOOTH_QUARTZ));
            }
        }
    }
    let out = (-plan.e_s.1, plan.e_s.0);
    let wall = (V.0 + T0 * plan.e_s.0, V.1 + T0 * plan.e_s.1);
    for tau in [-14.0, -7.0, 0.0, 7.0, 14.0] {
        let a = (wall.0 + tau * plan.e_s.0, wall.1 + tau * plan.e_s.1);
        let reach = DEPTH * 0.8 * (1.0 - (tau / HALF_W).powi(2)).max(0.3).sqrt();
        let far = (a.0 + reach * out.0, a.1 + reach * out.1);
        strut(g, (a.0, a.1, 172.0), (far.0, far.1, 193.0), b(FRAME));
    }
}

/// Mast on top of the spine: a thick white base, a thinner shaft and a rod tip.
fn mast(g: &mut Grid, plan: &Plan) {
    let p = (V.0 + 8.0 * plan.axis.0, V.1 + 8.0 * plan.axis.1);
    let (mx, mz) = cell(p);
    let side = (-plan.axis.1, plan.axis.0);
    for h in SHELL_TOP + 1..=TOP {
        if h <= 296 {
            // Thick base, then a V: two legs that lean in from 3 m out and meet at the shaft.
            if h <= 288 {
                for dx in -1..=1 {
                    for dz in -1..=1 {
                        at(g, mx + dx, h, mz + dz, b(FRAME));
                    }
                }
            } else {
                let o = 2 - (h - 281) * 2 / 15;
                let (sx, sz) = if side.0.abs() > side.1.abs() {
                    (side.0.signum() as i32, 0)
                } else {
                    (0, side.1.signum() as i32)
                };
                for k in o..=(o + 1).min(2) {
                    for sgn in [-1, 1] {
                        at(g, mx + sgn * k * sx, h, mz + sgn * k * sz, b(FRAME));
                    }
                }
            }
            continue;
        }
        let (half, block) = match h {
            ..=312 => (0, b(FRAME)),
            313..=319 => (0, b(IRON_BLOCK)),
            _ => (0, b(END_ROD)),
        };
        for dx in -half..=half {
            for dz in -half..=half {
                at(g, mx + dx, h, mz + dz, block);
            }
        }
    }
}

pub fn build() -> PalettizedSchematic {
    let plan = Plan::new();
    let mut g = Grid::default();
    for x in X_RANGE.0..=X_RANGE.1 {
        for z in Z_RANGE.0..=Z_RANGE.1 {
            let q = (f64::from(x) + 0.5, f64::from(z) + 0.5);
            let (mx, mz) = (x + ORG_X, z + ORG_Z);
            for h in -GROUND_Y..=SHELL_TOP {
                let part = tower(&plan, q, h);
                if let Some(part) = part {
                    at(&mut g, mx, h, mz, part);
                }
            }
        }
    }
    helipad(&mut g, &plan);
    restaurant(&mut g, &plan);
    mast(&mut g, &plan);
    finish(&g)
}
