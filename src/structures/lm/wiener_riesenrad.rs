//! Wiener Riesenrad (Vienna, Prater, Q697578) at one block per metre, x east, y up, z south.
//!
//! Sources: Wikipedia en/de "Wiener Riesenrad" (built 1896-97, overall height 64.75 m, 60.96 m over the
//! cabin axes, rim 55.78 m outer / 49.68 m inner diameter, 30-sided rim, 10.78 m axle, 15 of the original
//! 30 cabins since 1947), Wikidata Q697578, OSM way 97979331 (wheel strip, bearing 96.4 deg) and its
//! untagged 3D building:parts (rim top 62.5 m). Estimates: cabin size, trestle feet, 8 m wheel spacing.
//!
//! Drawn straight into the world grid along the 96.4 deg wheel plane (no `kit::turn`, which would
//! stagger the thin members): two white 30-gon lattice rims, 30 iron-bar spokes per wheel, the axle on
//! two A-frame trestles with braces, and 15 red cabins hanging from the rim brackets. Every member is a
//! 1-cell 3D line from the plane point (u, y) at depth v: world = centre + rot(u, v).

use super::kit::*;

/// Point on the ground the model anchor is pinned to.
pub const LAT: f64 = 48.216648;
pub const LON: f64 = 16.395893;
/// OSM elements the model replaces besides those tagged `wikidata=Q697578`.
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 1023795811),
    ("way", 1023795812),
    ("way", 1023795813),
    ("way", 1023795814),
    ("way", 1023795815),
    ("way", 1023795816),
    ("way", 1023795817),
    ("way", 1023795818),
    ("way", 1023795819),
    ("way", 1023795820),
    ("way", 1023795821),
    ("way", 1023795822),
    ("way", 1023795823),
    ("way", 1023795824),
    ("way", 1023795825),
    ("way", 1023795826),
    ("way", 1023795827),
    ("way", 1023795828),
    ("way", 1023795829),
    ("way", 1023795830),
    ("way", 1023795831),
    ("way", 1023795832),
    ("way", 1023795833),
    ("way", 1023795834),
    ("way", 1023795835),
    ("way", 1023795836),
    ("way", 1023795837),
    ("way", 1023795838),
    ("way", 1023795839),
    ("way", 1023795840),
    ("way", 1023795841),
    ("way", 1023795842),
    ("way", 1023795843),
    ("way", 1023795844),
    ("way", 1023795845),
    ("way", 1023795846),
    ("way", 1023795847),
    ("way", 1023795848),
    ("way", 1023795849),
    ("way", 1023795850),
    ("way", 1023795851),
    ("way", 1023795852),
    ("way", 1023795853),
    ("way", 1023795854),
    ("way", 1023795855),
    ("way", 1023795856),
    ("way", 1023795857),
    ("way", 1023795858),
    ("way", 1023795859),
    ("way", 1023795860),
    ("way", 1023795861),
    ("way", 1023795862),
    ("way", 1023795863),
    ("way", 1023795864),
    ("way", 1023795865),
    ("way", 1023795866),
    ("way", 1023795867),
    ("way", 1023795868),
    ("way", 1023795869),
    ("way", 1023795870),
    ("way", 1023795871),
    ("way", 1023795872),
    ("way", 1023795873),
    ("way", 1023795874),
    ("way", 1023795875),
    ("way", 1023795876),
    ("way", 1023795877),
    ("way", 1023795878),
    ("way", 1023795879),
    ("way", 1023795880),
    ("way", 1023795881),
    ("way", 1023800612),
    ("way", 1023800613),
    ("way", 1023800614),
    ("way", 1023800615),
    ("way", 1023800616),
    ("way", 1023800617),
    ("way", 1023800618),
    ("way", 1023800619),
    ("way", 1023800620),
    ("way", 1023800621),
    ("way", 1023800622),
    ("way", 1023800623),
    ("way", 1023800624),
    ("way", 1023800625),
    ("way", 1023800626),
    ("way", 1023800627),
    ("way", 1023800628),
    ("way", 1023800629),
    ("way", 1023800630),
    ("way", 1023800631),
    ("way", 1023800632),
    ("way", 1023800633),
    ("way", 1023800634),
    ("way", 1023800635),
    ("way", 1023800636),
    ("way", 1023800637),
    ("way", 1023800638),
    ("way", 1023800639),
    ("way", 1023800640),
    ("way", 1023800641),
    ("way", 1023800642),
    ("way", 1023800643),
    ("way", 1023800644),
    ("way", 1023800645),
    ("way", 1023800646),
    ("way", 1023800647),
    ("way", 1023800648),
    ("way", 1023800649),
    ("way", 1023800650),
    ("way", 1023800651),
    ("way", 1023800652),
    ("way", 1023800653),
    ("way", 1023800654),
    ("way", 1023800655),
    ("way", 1023800656),
    ("way", 1023800657),
    ("way", 1023800658),
    ("way", 1023800659),
    ("way", 1023800660),
    ("way", 1023800661),
    ("way", 1023800662),
    ("way", 1023800663),
    ("way", 1023800664),
    ("way", 1023800665),
    ("way", 1023800666),
    ("way", 1023800667),
    ("way", 1023800668),
    ("way", 1023800669),
    ("way", 1023800670),
    ("way", 1023800671),
    ("way", 1023800672),
    ("way", 1023800673),
    ("way", 1023800674),
    ("way", 1023800675),
    ("way", 1023800676),
    ("way", 1023800677),
    ("way", 1023800678),
    ("way", 1023800679),
    ("way", 1023800680),
    ("way", 1023953680),
    ("way", 1023953681),
    ("way", 1023953682),
    ("way", 1023953683),
    ("way", 1023953684),
    ("way", 1023953685),
    ("way", 1023953686),
    ("way", 1023953687),
    ("way", 1023953688),
    ("way", 1023953689),
    ("way", 1023953690),
    ("way", 1023953691),
    ("way", 1023953692),
    ("way", 1023953693),
    ("way", 1023953694),
    ("way", 1023953695),
    ("way", 1023953696),
    ("way", 1023953697),
    ("way", 1023953698),
    ("way", 1023953699),
    ("way", 1023953700),
    ("way", 1023953701),
    ("way", 1023953702),
    ("way", 1023953703),
    ("way", 1023953704),
    ("way", 1023953705),
    ("way", 1023953706),
    ("way", 1023953707),
    ("way", 1023953708),
    ("way", 1023953709),
    ("way", 1023953710),
    ("way", 1023953711),
    ("way", 1023953712),
    ("way", 1023953713),
    ("way", 1023953714),
    ("way", 1023953715),
    ("way", 1023953716),
    ("way", 1023953717),
    ("way", 1023953718),
    ("way", 1023953719),
    ("way", 1023953720),
    ("way", 1023953721),
    ("way", 1023953722),
    ("way", 1023953723),
    ("way", 1023953724),
    ("way", 1023953725),
    ("way", 1023953726),
    ("way", 1023953727),
    ("way", 1023953728),
    ("way", 1023953729),
    ("way", 1023953730),
    ("way", 1023953731),
    ("way", 1023953732),
    ("way", 1023953733),
    ("way", 1023953734),
    ("way", 1023953735),
    ("way", 1023953736),
    ("way", 1023953737),
    ("way", 1023953738),
    ("way", 1023953739),
    ("way", 1023953740),
    ("way", 1023953741),
    ("way", 1023953742),
    ("way", 1023953743),
    ("way", 1023953744),
    ("way", 1023953745),
    ("way", 1023953746),
    ("way", 1023953747),
    ("way", 1023953748),
    ("way", 1023953749),
    ("way", 1023953750),
    ("way", 1023953751),
    ("way", 1023953752),
    ("way", 1023953753),
    ("way", 1023953754),
    ("way", 1023953755),
    ("way", 1023953756),
    ("way", 1023953757),
    ("way", 1023953758),
    ("way", 1024000857),
    ("way", 1024000858),
    ("way", 1024000859),
    ("way", 1024000860),
];
/// Model XZ that lands on (`LAT`, `LON`).
pub const ANCHOR_X: f64 = 14.5;
pub const ANCHOR_Z: f64 = 40.5;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 2;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 6.0;
pub const SUPPRESS_HALF_Z: f64 = 33.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 36;
pub const HEIGHT: i32 = 66;

/// Axle layer: 35 m above the ground layer, so the lowest cabin floor stands on `GROUND_Y`.
const HUB_Y: i32 = GROUND_Y + 35;
/// Rim circumradius (outer and inner chords), 30-gon; cabin axis radius.
const RIM_OUT: f64 = 27.9;
const RIM_IN: f64 = 24.8;
const AXIS_R: f64 = 30.5;
/// Wheel planes either side of the axle centre, axle half length, trestle plane.
const WHEEL_Z: i32 = 4;
const AXLE_Z: i32 = 5;
/// Bearing of the wheel plane (deg, east toward south), OSM way 97979331.
const BEARING: f64 = 96.4;

const WHITE: Part = Part::Block(WHITE_CONCRETE);
const GREY: Part = Part::Block(LIGHT_GRAY_CONCRETE);
const BARS: Part = Part::Block(GRAY_CONCRETE);

/// Wheel-plane frame: world cell centre of plane point (u, v) relative to the hub.
fn world(u: f64, v: f64) -> (f64, f64) {
    let (s, c) = BEARING.to_radians().sin_cos();
    (ANCHOR_X + c * u - s * v, ANCHOR_Z + s * u + c * v)
}

/// Inverse of `world` for a cell centre.
fn plane(x: i32, z: i32) -> (f64, f64) {
    let (s, c) = BEARING.to_radians().sin_cos();
    let (a, b) = (f64::from(x) + 0.5 - ANCHOR_X, f64::from(z) + 0.5 - ANCHOR_Z);
    (c * a + s * b, -s * a + c * b)
}

fn put(g: &mut Grid, p: (f64, i32, f64), part: Part) {
    let (x, z) = (p.0.floor() as i32, p.2.floor() as i32);
    if g.get(x, p.1, z).is_none() {
        g.set(x, p.1, z, part);
    }
}

/// 1-cell line (26-connected) from plane point a to b (u, dy above the hub) between depths va and vb.
fn line(g: &mut Grid, a: (f64, f64), b: (f64, f64), v: (f64, f64), part: Part) {
    let (wa, wb) = (world(a.0, v.0), world(b.0, v.1));
    let (ya, yb) = (f64::from(HUB_Y) + a.1, f64::from(HUB_Y) + b.1);
    let n = (wb.0 - wa.0)
        .abs()
        .max((wb.1 - wa.1).abs())
        .max((yb - ya).abs())
        .ceil()
        .max(1.0) as i32;
    let mut prev: Option<(i32, i32, i32)> = None;
    for i in 0..=n {
        let t = f64::from(i) / f64::from(n);
        let y = (ya + (yb - ya) * t).round() as i32;
        let (px, pz) = (wa.0 + (wb.0 - wa.0) * t, wa.1 + (wb.1 - wa.1) * t);
        let cur = (px.floor() as i32, y, pz.floor() as i32);
        // bridge diagonal steps so consecutive cells share a face
        if let Some(p) = prev {
            let (mut x, mut yy, mut z) = p;
            while (x, yy, z) != cur {
                if x != cur.0 {
                    x += (cur.0 - x).signum();
                } else if z != cur.2 {
                    z += (cur.2 - z).signum();
                } else {
                    yy += (cur.1 - yy).signum();
                }
                if (x, yy, z) != cur && g.get(x, yy, z).is_none() {
                    g.set(x, yy, z, part);
                }
            }
        }
        put(g, (px, y, pz), part);
        prev = Some(cur);
    }
}

/// Line within one plane at depth `v`.
fn pl(g: &mut Grid, a: (f64, f64), b: (f64, f64), v: i32, part: Part) {
    line(g, a, b, (f64::from(v), f64::from(v)), part);
}

/// Offset (u, y) of the point at radius `r`, `deg` degrees clockwise from the top.
fn polar(r: f64, deg: f64) -> (f64, f64) {
    let a = deg.to_radians();
    (r * a.sin(), r * a.cos())
}

/// One wheel at depth `z`: 30-gon lattice rim, hub disc, 30 spokes.
fn wheel(g: &mut Grid, z: i32) {
    for k in 0..30 {
        let (d0, d1) = (f64::from(k) * 12.0, f64::from(k + 1) * 12.0);
        let (o0, o1) = (polar(RIM_OUT, d0), polar(RIM_OUT, d1));
        let (i0, i1) = (polar(RIM_IN, d0), polar(RIM_IN, d1));
        pl(g, o0, o1, z, WHITE);
        pl(g, i0, i1, z, WHITE);
        // radial post at the joint and one diagonal per panel
        pl(g, o0, i0, z, WHITE);
        pl(g, i0, o1, z, WHITE);
        // spoke from the hub to the inner rim joint
        let start = if k % 2 == 0 { 0.0 } else { 9.0 };
        pl(g, polar(start, d0), polar(RIM_IN, d0), z, BARS);
    }
    for dy in -2..=2_i32 {
        let w = f64::from(3 - dy.abs()).min(2.0);
        pl(g, (-w, f64::from(dy)), (w, f64::from(dy)), z, WHITE);
    }
}

/// Axle with its hub collars.
fn axle(g: &mut Grid) {
    line(
        g,
        (0.0, 0.0),
        (0.0, 0.0),
        (-f64::from(AXLE_Z), f64::from(AXLE_Z)),
        GREY,
    );
    for z in [-WHEEL_Z, WHEEL_Z] {
        pl(g, (0.0, 0.0), (0.0, 0.0), z, WHITE);
    }
}

/// One A-frame trestle at depth `z`: two legs from the axle to feet 13 m off, cross brace, footings.
fn trestle(g: &mut Grid, z: i32) {
    let foot_h = f64::from(GROUND_Y + 2 - HUB_Y);
    for side in [-1.0_f64, 1.0] {
        let foot = side * 13.0;
        let (top, bot) = ((side, 0.0), (foot, foot_h));
        pl(g, top, bot, z, WHITE);
        pl(g, (top.0 + side, top.1), (bot.0 + side, bot.1), z, WHITE);
        for dy in 0..2 {
            pl(
                g,
                (foot - 2.0, f64::from(GROUND_Y + dy - HUB_Y)),
                (foot + 2.0, f64::from(GROUND_Y + dy - HUB_Y)),
                z,
                GREY,
            );
        }
    }
    // horizontal braces 12 m and 22 m above the ground, diagonal cross between them
    let leg_x = |off: f64| (1.0 + 12.0 * -off / -foot_h).round();
    let (y12, y22) = (12.0 - 35.0, 22.0 - 35.0);
    let (x12, x22) = (leg_x(y12), leg_x(y22));
    for (y, x) in [(y12, x12), (y22, x22)] {
        pl(g, (-x, y), (x, y), z, WHITE);
    }
    pl(g, (-x12, y12), (x22, y22), z, WHITE);
    pl(g, (x12, y12), (-x22, y22), z, WHITE);
}

/// One red cabin hanging below its axis point (cx, cy), 3 across the wheel plane, 7 along the axle.
fn cabin(g: &mut Grid, cx: i32, cy: i32) {
    for z in 0..90 {
        for x in 0..40 {
            let (u, v) = plane(x, z);
            let (i, k) = ((u - f64::from(cx)).round() as i32, v.round() as i32);
            if i.abs() > 1 || k.abs() > 3 || (u - f64::from(cx)).abs() > 1.6 || v.abs() > 3.6 {
                continue;
            }
            let edge = k.abs() == 3;
            let window = if i.abs() == 1 { k.abs() <= 2 } else { k == 0 };
            g.set(x, cy - 3, z, Part::Block(BROWN_TERRACOTTA));
            g.set(
                x,
                cy - 2,
                z,
                if window && !edge {
                    Part::Block(BLACK_STAINED_GLASS)
                } else {
                    Part::Block(RED_CONCRETE)
                },
            );
            g.set(x, cy - 1, z, Part::Block(RED_CONCRETE));
            // pitched cream roof: slabs at the eaves, block ridge
            g.set(
                x,
                cy,
                z,
                if i == 0 {
                    Part::Block(SMOOTH_SANDSTONE)
                } else {
                    Part::Slab(CUT_SANDSTONE_SLAB, false)
                },
            );
        }
    }
    // suspension axis through the roof
    line(
        g,
        (f64::from(cx), f64::from(cy + 1 - HUB_Y)),
        (f64::from(cx), f64::from(cy + 1 - HUB_Y)),
        (-f64::from(WHEEL_Z), f64::from(WHEEL_Z)),
        GREY,
    );
}

fn cabins(g: &mut Grid) {
    for k in 0..15 {
        let deg = f64::from(k) * 24.0;
        let (ax, ay) = polar(AXIS_R, deg);
        let (cx, cy) = (ax.round() as i32, HUB_Y + ay.round() as i32 - 2);
        cabin(g, cx, cy);
        // brackets from the rim joints to the axis, on both wheels
        for z in [-WHEEL_Z, WHEEL_Z] {
            pl(
                g,
                polar(RIM_OUT, deg),
                (f64::from(cx), ay.round() - 1.0),
                z,
                WHITE,
            );
        }
    }
}

/// The wheel centre lands at the anchor.
fn model() -> (Grid, (f64, f64)) {
    let mut g = Grid::default();
    for z in [-WHEEL_Z, WHEEL_Z] {
        wheel(&mut g, z);
    }
    axle(&mut g);
    for z in [-AXLE_Z, AXLE_Z] {
        trestle(&mut g, z);
    }
    cabins(&mut g);
    (g, (ANCHOR_X, ANCHOR_Z))
}

pub fn build() -> PalettizedSchematic {
    finish(&model().0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchor_and_height_match_the_model() {
        let (g, at) = model();
        eprintln!("ANCHOR {} {} cells {}", at.0, at.1, g.cells.len());
        assert_eq!((at.0, at.1), (ANCHOR_X, ANCHOR_Z));
        let top = g.cells.keys().map(|k| k.1).max().unwrap();
        assert_eq!(top + 1 - GROUND_Y, HEIGHT);
    }
}
