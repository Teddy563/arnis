//! London Eye (London, Q160659) at one block per metre, x east, y up, z south.
//!
//! The 135 m cantilevered observation wheel on the Thames South Bank (Marks Barfield, 1999). Sources:
//! Wikipedia "London Eye" (height 135 m, wheel diameter 120 m, 32 ovoidal capsules on the outer
//! circumference, A-frame on one side only, rim held by tensioned steel cables); OSM way 204068874
//! and its building:parts (wheel plane axis, lowest point 1.5 m and top 136.5 m, 8 x 4 m capsules,
//! 10 m spindle at 67-71 m, A-frame legs inclined about 65 degrees with feet 30 m off the plane,
//! boarding deck 153273222).
//!
//! The model is built square in the wheel's own frame (u along the wheel plane, v across it, A-frame
//! on the +v side, river and capsule side on -v), then turned onto the OSM axis with `kit::turn`.
//! Parts: white two-tube rim truss with a zig-zag web, 32 glass capsules on stubs, 2 x 24 cable
//! spokes (iron bars), hub drum with flanges and the spindle, two tapering A-frame legs on concrete
//! feet, and the boarding deck with its queue strip and canopy.

use super::kit::*;
use std::f64::consts::PI;

/// Point on the ground the model anchor is pinned to: the wheel centre on the ground.
pub const LAT: f64 = 51.503342;
pub const LON: f64 = -0.1196764;
/// OSM elements the model replaces besides those tagged `wikidata=Q160659`.
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 1133014008),
    ("way", 1133013783),
    ("way", 1133013970),
    ("way", 1133013761),
    ("way", 1133013820),
    ("way", 1133014004),
    ("way", 1133014022),
    ("way", 1133013955),
    ("way", 1133013946),
    ("way", 1133013793),
    ("way", 1133013743),
    ("way", 1133013767),
    ("way", 1133013777),
    ("way", 1133013977),
    ("way", 1133013815),
    ("way", 1133013926),
    ("way", 1133013889),
    ("way", 1133013909),
    ("way", 1133013834),
    ("way", 1133013892),
    ("way", 1133013869),
    ("way", 1133013821),
    ("way", 1133013764),
    ("way", 1133007220),
    ("way", 1133013744),
    ("way", 1133013828),
    ("way", 1133013879),
    ("way", 1133013801),
    ("way", 1133013899),
    ("way", 1133013845),
    ("way", 1133013913),
    ("way", 1133013738),
    ("way", 1133013956),
    ("way", 1133013860),
    ("way", 1133013861),
    ("way", 1133013811),
    ("way", 1133013918),
    ("way", 1133013844),
    ("way", 1133013937),
    ("way", 1133013929),
    ("way", 1133014023),
    ("way", 1133013947),
    ("way", 1133014014),
    ("way", 1133013912),
    ("way", 153273222),
    ("way", 1133013902),
    ("way", 1133013806),
    ("way", 1133013995),
    ("way", 1133013959),
    ("way", 1133013748),
    ("way", 1133013805),
    ("way", 1133013739),
    ("way", 1133009835),
    ("way", 1133009857),
    ("way", 1133013928),
    ("way", 1133013873),
    ("way", 1133013996),
    ("way", 1133007270),
    ("way", 1133007259),
    ("way", 1133009833),
    ("way", 1133007202),
    ("way", 1133007304),
    ("way", 1133007201),
    ("way", 1133013883),
    ("way", 1133013870),
    ("way", 1133013941),
    ("way", 1133013850),
    ("way", 1133007303),
    ("way", 1133013888),
    ("way", 1133013791),
    ("way", 1133013802),
    ("way", 1133007246),
    ("way", 1133007227),
    ("way", 1133007233),
    ("way", 1133007217),
    ("way", 1133009848),
    ("way", 1133009858),
    ("way", 1133007274),
    ("way", 1133013790),
    ("way", 1133013980),
    ("way", 1133007292),
    ("way", 1133013986),
    ("way", 1133007264),
    ("way", 1133007281),
    ("way", 1133013858),
    ("way", 1133007230),
    ("way", 1133007206),
    ("way", 1133013735),
    ("way", 1133013841),
    ("way", 1133007207),
    ("way", 1133007193),
    ("way", 1133013985),
    ("way", 1133009836),
    ("way", 1133009842),
    ("way", 1133007195),
    ("way", 1133007249),
    ("way", 1133013754),
    ("way", 1133013774),
    ("way", 1133013993),
    ("way", 1133007252),
    ("way", 1133007237),
    ("way", 1133007238),
    ("way", 1133007239),
    ("way", 1133013917),
    ("way", 1133007228),
    ("way", 1133007297),
    ("way", 1133013831),
    ("way", 1133013779),
    ("way", 1133013773),
    ("way", 1133009855),
    ("way", 1133007285),
    ("way", 1133009856),
    ("way", 1133013778),
    ("way", 1133007284),
    ("way", 1133013967),
    ("way", 1133007275),
    ("way", 1133007226),
    ("way", 1133013908),
    ("way", 1133014009),
    ("way", 1133007214),
    ("way", 1133013753),
    ("way", 1133007215),
    ("way", 1133007204),
    ("way", 1133007218),
    ("way", 1133013942),
    ("way", 1133007260),
    ("way", 1133013840),
    ("way", 1133007208),
    ("way", 1133013885),
    ("way", 1133007247),
    ("way", 1133013982),
    ("way", 1133007262),
    ("way", 1133013976),
    ("way", 1133014013),
    ("way", 1133007288),
    ("way", 1133009863),
    ("way", 1133007250),
    ("way", 1133013874),
    ("way", 1133007277),
    ("way", 1133007191),
    ("way", 1133014007),
    ("way", 1133007219),
    ("way", 1133007295),
    ("way", 1133009845),
    ("way", 1133009852),
    ("way", 1133013952),
    ("way", 1133013849),
    ("way", 1133009844),
    ("way", 1133007209),
    ("way", 1133014005),
    ("way", 1133009838),
    ("way", 1133007235),
    ("way", 1133007265),
    ("way", 1133013855),
    ("way", 1133009865),
    ("way", 1133007224),
    ("way", 1133009839),
    ("way", 1133009861),
    ("way", 1133009843),
    ("way", 1133007253),
    ("way", 1133013938),
    ("way", 1133009849),
    ("way", 1133007266),
    ("way", 1133013782),
    ("way", 1133007194),
    ("way", 1133013914),
    ("way", 1133013810),
    ("way", 1133007255),
    ("way", 1133007298),
    ("way", 1133009859),
    ("way", 1133007196),
    ("way", 1133007257),
    ("way", 1133013948),
    ("way", 1133007299),
    ("way", 1133013817),
    ("way", 1133013975),
    ("way", 1133007244),
    ("way", 1133014019),
    ("way", 1133007241),
    ("way", 1133013737),
    ("way", 1133007301),
    ("way", 1133009854),
    ("way", 1133013846),
    ("way", 1133007229),
    ("way", 1133007198),
    ("way", 1133009840),
    ("way", 1133009850),
    ("way", 1133007290),
    ("way", 1133009864),
    ("way", 1133009862),
    ("way", 1133009853),
    ("way", 1133013880),
    ("way", 1133007287),
    ("way", 1133007231),
    ("way", 1133009866),
    ("way", 1133013990),
    ("way", 1133013788),
    ("way", 1133009834),
    ("way", 1133013940),
    ("way", 1133007276),
    ("way", 1133007221),
    ("way", 1133013750),
    ("way", 1133013884),
    ("way", 1133009860),
    ("way", 1133007232),
    ("way", 1133009846),
    ("way", 1133013776),
    ("way", 1133007278),
    ("way", 1133007222),
    ("way", 1133007279),
    ("way", 1133007267),
    ("way", 1133009841),
    ("way", 1133013816),
    ("way", 1133009837),
    ("way", 1133013893),
    ("way", 1133007190),
    ("way", 1133007268),
    ("way", 1133013772),
    ("way", 1133013766),
    ("way", 1133013878),
    ("way", 1133013731),
    ("way", 1133007211),
    ("way", 1133013923),
    ("way", 1133007294),
    ("way", 1133009851),
    ("way", 1133007234),
    ("way", 1133007199),
    ("way", 1133013969),
    ("way", 1133014000),
    ("way", 1133007256),
    ("way", 1133009847),
    ("way", 1133007223),
    ("way", 1133013797),
    ("way", 1133013825),
    ("way", 1133007243),
    ("way", 1133014003),
    ("way", 1133007280),
    ("way", 1133013804),
    ("way", 1133007283),
    ("way", 1133007269),
    ("way", 1133013835),
    ("way", 1133007272),
    ("way", 1133007212),
    ("way", 1133013963),
    ("way", 1133013843),
    ("way", 1133007213),
    ("way", 1133013795),
    ("way", 1133007200),
    ("way", 1133013865),
    ("way", 1133007203),
    ("way", 1133013758),
    ("way", 1133013998),
    ("way", 1133007273),
    ("way", 1133007258),
    ("way", 1133013768),
    ("way", 1133013836),
    ("way", 1133013812),
    ("way", 1133007245),
    ("way", 1133013896),
    ("way", 1133007263),
    ("way", 1133013933),
    ("way", 1133007302),
    ("way", 1133007205),
    ("way", 1133013833),
    ("way", 1133007291),
    ("way", 1133007248),
    ("way", 1133007192),
    ("way", 1133007251),
    ("way", 1133013740),
    ("way", 1133013872),
    ("way", 1133013891),
    ("way", 1133007236),
    ("way", 1133007293),
    ("way", 1133007240),
    ("way", 1133013729),
    ("way", 1133013745),
    ("way", 1133013769),
    ("way", 1133013943),
    ("way", 1133007282),
    ("way", 1133013749),
    ("way", 1133013978),
    ("way", 1133007210),
    ("way", 1133013972),
    ("way", 1133007296),
    ("way", 1133014010),
    ("way", 1133007197),
    ("way", 1133013863),
    ("way", 1133007254),
    ("way", 1133013907),
    ("way", 1133007286),
    ("way", 1133013875),
    ("way", 1133013901),
    ("way", 1133013921),
    ("way", 1133007225),
    ("way", 1133013981),
    ("way", 1133013823),
    ("way", 1133013904),
    ("way", 1133013842),
    ("way", 1133013813),
    ("way", 1133013807),
    ("way", 1133007271),
    ("way", 1133013910),
    ("way", 1133013839),
    ("way", 1133013958),
    ("way", 1133013971),
    ("way", 1133014016),
    ("way", 1133013950),
    ("way", 1133013931),
    ("way", 1133013853),
    ("way", 1133013919),
    ("way", 1133013890),
    ("way", 1133013746),
    ("way", 1133013920),
    ("way", 1133013949),
    ("way", 1133013903),
    ("way", 1133013987),
    ("way", 1133013988),
    ("way", 1133013852),
    ("way", 1133013979),
    ("way", 1133014025),
    ("way", 1133013882),
    ("way", 1133013960),
    ("way", 1133013881),
    ("way", 1133013755),
    ("way", 1133013785),
    ("way", 1133013854),
    ("way", 1133013851),
    ("way", 1133013800),
    ("way", 1133013822),
    ("way", 1133013862),
    ("way", 1133013945),
    ("way", 1133014017),
    ("way", 1133013911),
    ("way", 1133013736),
    ("way", 1133013756),
    ("way", 1133013794),
    ("way", 1133013765),
    ("way", 1133013957),
    ("way", 1133013787),
    ("way", 1133013997),
    ("way", 1133013832),
    ("way", 1133013974),
    ("way", 1133013747),
    ("way", 1133013871),
    ("way", 1133013864),
    ("way", 1133013877),
    ("way", 1133013734),
    ("way", 1133013784),
    ("way", 1133013786),
    ("way", 1133013930),
    ("way", 1133013900),
    ("way", 1133014026),
    ("way", 1133013775),
    ("way", 1133014011),
    ("way", 1133014002),
    ("way", 1133013968),
    ("way", 1133014012),
    ("way", 1133013906),
    ("way", 1133014006),
    ("way", 1133013741),
    ("way", 1133013814),
    ("way", 1133013847),
    ("way", 1133013973),
    ("way", 1133013796),
    ("way", 1133013803),
    ("way", 1133013936),
    ("way", 1133013733),
    ("way", 1133014018),
    ("way", 1133013808),
    ("way", 1133013859),
    ("way", 1133013905),
    ("way", 1133013935),
    ("way", 1133013742),
    ("way", 1133014015),
    ("way", 1133013751),
    ("way", 1133013876),
    ("way", 1133013994),
    ("way", 1133013826),
    ("way", 1133013781),
    ("way", 1133013939),
    ("way", 1133013770),
    ("way", 1133013983),
    ("way", 1133013886),
    ("way", 1133013944),
    ("way", 1133013965),
    ("way", 1133013824),
    ("way", 1133013953),
    ("way", 1133013771),
    ("way", 1133013856),
    ("way", 1133013897),
    ("way", 1133013818),
    ("way", 1133013999),
    ("way", 1133013780),
    ("way", 1133013732),
    ("way", 1133013809),
    ("way", 1133013887),
    ("way", 1133014020),
    ("way", 1133014024),
    ("way", 1133013759),
    ("way", 1133013951),
    ("way", 1133013829),
    ("way", 1133013868),
    ("way", 1133013799),
    ("way", 1133013916),
    ("way", 1133013830),
    ("way", 1133013964),
    ("way", 1133013984),
    ("way", 1133013798),
    ("way", 1133013792),
    ("way", 1133013789),
    ("way", 1133013915),
    ("way", 1133013934),
    ("way", 1133013838),
    ("way", 1133013894),
    ("way", 1133013866),
    ("way", 1133013819),
    ("way", 1133013989),
    ("way", 1133013927),
    ("way", 1133013760),
    ("way", 1133013848),
    ("way", 1133014001),
    ("way", 1133013924),
    ("way", 1133013966),
    ("way", 1133013867),
    ("way", 1133013762),
    ("way", 1133013954),
    ("way", 1133013932),
    ("way", 1133013757),
    ("way", 1133013837),
    ("way", 1133013752),
    ("way", 1133013961),
    ("way", 1133013895),
    ("way", 1133013991),
    ("way", 1133014021),
    ("way", 1133013763),
    ("way", 1133013925),
    ("way", 1133013730),
    ("way", 1133013992),
    ("way", 1133013922),
    ("way", 1133013898),
    ("way", 1133013827),
    ("way", 1133013857),
    ("way", 1133013962),
];
/// Model XZ that lands on (`LAT`, `LON`).
pub const ANCHOR_X: f64 = 14.0;
pub const ANCHOR_Z: f64 = 69.0;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 12.0;
pub const SUPPRESS_HALF_Z: f64 = 69.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 72;
pub const HEIGHT: i32 = 137;

/// Bearing of the wheel plane (deg, east toward south), from the OSM outline of way 204068874.
const BEARING: f64 = 97.3;
/// Wheel centre height above the ground (m): lowest capsule at 1.5 m, top at 136.5 m.
const HUB_H: f64 = 69.0;
/// Rim truss centre-line radius (rim diameter 120 m).
const RIM_R: f64 = 60.0;
/// Radius of the capsule centres (capsule 4 m radially: 63.5 to 67.5 m).
const CAPSULE_R: f64 = 65.5;
const CAPSULES: i32 = 32;
/// Cable spokes per side of the wheel.
const SPOKES: i32 = 24;
/// Capsule semi-axes (m): in the wheel plane and across it (8 m long).
const CAP_A: f64 = 2.3;
const CAP_V: f64 = 4.4;
/// Phase of the capsule ring seen in OSM (deg from the top).
const CAP_PHASE: f64 = 2.8;
/// Spindle half length across the plane and radius.
const SPINDLE_V: i32 = 5;
const SPINDLE_R: f64 = 2.2;
/// A-frame legs: tilt from vertical along v and spread along u per metre of drop from the hub.
const LEG_TOP_V: f64 = 5.4;
const LEG_DV: f64 = 0.469;
const LEG_DU: f64 = 0.187;
/// Height where the legs end on their concrete feet.
const FOOT_H: f64 = 12.0;

/// Square frame origin: wheel centre cell.
const XC: i32 = 72;
const ZC: i32 = 44;

const WHITE: Part = Part::Block(WHITE_CONCRETE);
const GREY: Part = Part::Block(LIGHT_GRAY_CONCRETE);

/// Outline of the boarding deck (OSM way 153273222), metres (u along the plane, v toward the A-frame)
/// from the hub, before centring on the wheel plane.
const DECK: [(f64, f64); 42] = [
    (31.4, 12.2),
    (24.9, 12.2),
    (24.9, 13.0),
    (21.0, 13.0),
    (21.0, 12.2),
    (4.7, 12.2),
    (4.7, 13.0),
    (-5.3, 13.0),
    (-5.3, 12.2),
    (-29.6, 12.2),
    (-29.6, 7.9),
    (-31.5, 7.9),
    (-31.4, 3.5),
    (-28.6, 3.5),
    (-28.6, -4.9),
    (-31.4, -4.9),
    (-31.5, -9.3),
    (-17.5, -9.3),
    (-17.4, -4.9),
    (-22.1, -4.9),
    (-22.1, 3.5),
    (-17.4, 3.5),
    (-17.5, 4.8),
    (-15.3, 4.8),
    (-15.3, 3.2),
    (14.7, 3.2),
    (14.7, 4.8),
    (16.8, 4.8),
    (16.8, 3.5),
    (21.4, 3.6),
    (21.4, -4.9),
    (16.8, -4.9),
    (16.8, -9.3),
    (30.7, -9.3),
    (30.8, -4.9),
    (27.9, -4.9),
    (28.0, 3.5),
    (30.8, 3.5),
    (30.8, 6.2),
    (31.4, 6.2),
    (31.4, 12.2),
    (31.4, 12.2),
];
/// OSM hub centre to the wheel's centre plane (the outline is 0.4 m off in u, 0.7 m in v).
const DECK_SHIFT: (f64, f64) = (0.4, 0.7);

/// Grid cell for a point given as (u, height above ground, v).
fn cell(u: f64, h: f64, v: f64) -> (i32, i32, i32) {
    (
        XC + u.round() as i32,
        (h + 0.5).round() as i32,
        ZC - v.round() as i32,
    )
}

/// Grid cells from `a` to `b` where consecutive cells share a face.
fn line6(a: (f64, f64, f64), b: (f64, f64, f64)) -> Vec<(i32, i32, i32)> {
    let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2) + (b.2 - a.2).powi(2)).sqrt();
    let n = (len * 3.0).ceil().max(1.0) as i32;
    let mut out = vec![cell(a.0, a.1, a.2)];
    for i in 1..=n {
        let t = f64::from(i) / f64::from(n);
        let want = cell(
            a.0 + (b.0 - a.0) * t,
            a.1 + (b.1 - a.1) * t,
            a.2 + (b.2 - a.2) * t,
        );
        let mut cur = *out.last().unwrap();
        while cur != want {
            if cur.0 != want.0 {
                cur.0 += (want.0 - cur.0).signum();
            } else if cur.1 != want.1 {
                cur.1 += (want.1 - cur.1).signum();
            } else {
                cur.2 += (want.2 - cur.2).signum();
            }
            out.push(cur);
        }
    }
    out
}

/// Point (u, h) on a circle about the hub, angle in degrees from the top, clockwise seen along +v.
fn on_wheel(r: f64, deg: f64) -> (f64, f64) {
    let a = deg.to_radians();
    (r * a.sin(), HUB_H + r * a.cos())
}

fn in_polygon(p: &[(f64, f64)], u: f64, v: f64) -> bool {
    let mut inside = false;
    let mut j = p.len() - 1;
    for i in 0..p.len() {
        let ((ui, vi), (uj, vj)) = (p[i], p[j]);
        if (vi > v) != (vj > v) && u < (uj - ui) * (v - vi) / (vj - vi) + ui {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Boarding platform at the river edge: a plinth on the deck outline, a slab deck, the queue strip
/// and the canopy over the loading point.
fn deck(g: &mut Grid) {
    let poly: Vec<(f64, f64)> = DECK
        .iter()
        .map(|&(u, v)| (u + DECK_SHIFT.0, v + DECK_SHIFT.1))
        .collect();
    for u in -33..=33 {
        for v in -10..=14 {
            if in_polygon(&poly, f64::from(u), f64::from(v)) {
                let (x, _, z) = cell(f64::from(u), 0.0, f64::from(v));
                g.set(x, 0, z, GREY);
                g.set(x, 1, z, Part::Slab(SMOOTH_STONE_SLAB, false));
            }
        }
    }
    // Queue strip, 1 m above the deck.
    for u in -21..=21 {
        for v in 6..=9 {
            let (x, _, z) = cell(f64::from(u), 0.0, f64::from(v));
            g.set(x, 1, z, Part::Block(SMOOTH_STONE));
            g.set(x, 2, z, Part::Slab(SMOOTH_STONE_SLAB, false));
        }
    }
    // Canopy 4.6 m up on four posts, on the A-frame side of the capsules.
    let (u0, u1, v0, v1) = (-6, 6, 5, 7);
    for u in u0..=u1 {
        for v in v0..=v1 {
            let (x, _, z) = cell(f64::from(u), 0.0, f64::from(v));
            g.set(x, 5, z, Part::Slab(SMOOTH_QUARTZ_SLAB, false));
        }
    }
    for (u, v) in [(u0, v0), (u0, v1), (u1, v0), (u1, v1)] {
        let (x, _, z) = cell(f64::from(u), 0.0, f64::from(v));
        for y in 3..=4 {
            g.set(x, y, z, WHITE);
        }
    }
}

/// Rim: two white tube chords, a centre chord and a zig-zag web between them.
fn rim(g: &mut Grid) {
    const SECTORS: f64 = 128.0;
    for u in -63..=63 {
        for y in 1..=130 {
            let h = f64::from(y) - 0.5;
            let (du, dh) = (f64::from(u), h - HUB_H);
            let r = du.hypot(dh);
            if !(58.5..=61.5).contains(&r) {
                continue;
            }
            let sector = ((du.atan2(dh) + PI) / (2.0 * PI) * SECTORS) as i32;
            for v in -2_i32..=2 {
                let hit = match v.abs() {
                    2 => (59.0..61.0).contains(&r),
                    1 => (r - RIM_R).abs() <= 0.75 && (sector + (v > 0) as i32) % 2 == 0,
                    _ => (r - RIM_R).abs() <= 0.8,
                };
                if hit {
                    let (x, _, z) = cell(du, 0.0, f64::from(v));
                    g.set(x, y, z, WHITE);
                }
            }
        }
    }
}

/// Hub drum, flanges and the spindle through it.
fn hub(g: &mut Grid) {
    for u in -4..=4 {
        for y in (HUB_H as i32 - 3)..=(HUB_H as i32 + 5) {
            let (du, dh) = (f64::from(u), f64::from(y) - 0.5 - HUB_H);
            let r = du.hypot(dh);
            for v in -SPINDLE_V..=SPINDLE_V {
                let flange = (3..=4).contains(&v.abs()) && r <= 3.4;
                let drum = v.abs() <= 2 && r <= 3.2;
                let spindle = r <= SPINDLE_R;
                if flange || drum || spindle {
                    let (x, _, z) = cell(du, 0.0, f64::from(v));
                    g.set(
                        x,
                        y,
                        z,
                        if spindle && !drum && !flange {
                            GREY
                        } else {
                            WHITE
                        },
                    );
                }
            }
        }
    }
}

/// Cable spokes: 24 per side from the hub flange to the rim tube, running slightly off radial.
fn spokes(g: &mut Grid) {
    let bars = Part::Joined(IRON_BARS);
    for side in [-1.0, 1.0] {
        for k in 0..SPOKES {
            let psi = f64::from(k) * 360.0 / f64::from(SPOKES)
                + if side > 0.0 {
                    360.0 / f64::from(SPOKES) / 2.0
                } else {
                    0.0
                };
            let rim_deg = psi + side * 12.0;
            let (hu, hh) = on_wheel(3.1, psi);
            let (ru, rh) = on_wheel(59.6, rim_deg);
            for (x, y, z) in line6((hu, hh, side * 3.0), (ru, rh, side * 2.0)) {
                if g.get(x, y, z).is_none() {
                    g.set(x, y, z, bars);
                }
            }
        }
    }
}

/// One capsule: glass ovoid, white end caps, grey floor.
fn capsule(g: &mut Grid, cu: f64, ch: f64) {
    let inside = |u: f64, h: f64, v: f64| {
        ((u - cu) / CAP_A).powi(2) + ((h - ch) / CAP_A).powi(2) + (v / CAP_V).powi(2) <= 1.0
    };
    for u in (cu - 3.0) as i32..=(cu + 3.0) as i32 {
        for y in (ch - 3.0) as i32..=(ch + 4.0) as i32 {
            let h = f64::from(y) - 0.5;
            for v in -5_i32..=5 {
                let (du, dv) = (f64::from(u), f64::from(v));
                if !inside(du, h, dv) {
                    continue;
                }
                let skin = !inside(du + 1.0, h, dv)
                    || !inside(du - 1.0, h, dv)
                    || !inside(du, h + 1.0, dv)
                    || !inside(du, h - 1.0, dv)
                    || !inside(du, h, dv + 1.0)
                    || !inside(du, h, dv - 1.0);
                let floor = h <= ch - 1.0 && h > ch - 1.9;
                let part = if h < ch - 1.2 && skin {
                    GREY
                } else if skin && v.abs() >= 3 {
                    WHITE
                } else if skin {
                    Part::Block(GLASS)
                } else if floor {
                    GREY
                } else {
                    continue;
                };
                let (x, _, z) = cell(du, 0.0, dv);
                g.set(x, y, z, part);
            }
        }
    }
}

/// 32 capsules on the outer circumference, each on a short white stub from the rim.
fn capsules(g: &mut Grid) {
    for k in 0..CAPSULES {
        let deg = CAP_PHASE + f64::from(k) * 360.0 / f64::from(CAPSULES);
        let (cu, ch) = on_wheel(CAPSULE_R, deg);
        capsule(g, cu, ch);
        for dv in -1..=1 {
            let (au, ah) = on_wheel(60.5, deg);
            let (bu, bh) = on_wheel(64.5, deg);
            for (x, y, z) in line6((au, ah, f64::from(dv)), (bu, bh, f64::from(dv))) {
                if g.get(x, y, z).is_none() {
                    g.set(x, y, z, WHITE);
                }
            }
        }
    }
}

/// Centre of an A-frame leg at `h` metres: (u offset magnitude, v).
fn leg_at(h: f64) -> (f64, f64) {
    let s = HUB_H - h;
    (0.1 + LEG_DU * s, LEG_TOP_V + LEG_DV * s)
}

/// The two tapering tubular legs from the spindle end down to concrete feet.
fn a_frame(g: &mut Grid) {
    for y in 1..=70 {
        let h = f64::from(y) - 0.5;
        let s = HUB_H - h;
        for sign in [-1.0_f64, 1.0] {
            if h >= FOOT_H {
                let (lu, lv) = leg_at(h);
                let rho = (1.2 + 0.025 * s).min(2.3);
                for u in -14..=14 {
                    for v in 2..=38 {
                        let (du, dv) = (f64::from(u) - sign * lu, f64::from(v) - lv);
                        if (du / rho).powi(2) + (dv / (rho * 1.1)).powi(2) <= 1.0 {
                            let (x, _, z) = cell(f64::from(u), 0.0, f64::from(v));
                            g.set(x, y, z, WHITE);
                        }
                    }
                }
            } else {
                let (lu, lv) = leg_at(FOOT_H);
                for u in -14..=14 {
                    for v in 28..=36 {
                        if (f64::from(u) - sign * lu).abs() <= 2.0
                            && (f64::from(v) - lv).abs() <= 2.0
                        {
                            let (x, _, z) = cell(f64::from(u), 0.0, f64::from(v));
                            g.set(x, y, z, GREY);
                        }
                    }
                }
            }
        }
    }
    for sign in [-1.0_f64, 1.0] {
        let (lu, lv) = leg_at(FOOT_H);
        for u in -14..=14 {
            for v in 28..=36 {
                if (f64::from(u) - sign * lu).abs() <= 2.5 && (f64::from(v) - lv).abs() <= 2.5 {
                    let (x, _, z) = cell(f64::from(u), 0.0, f64::from(v));
                    g.set(x, 0, z, GREY);
                    g.set(x, 1, z, GREY);
                }
            }
        }
    }
}

/// Fills the corner-only contacts the turn leaves in one-block-thin lines so every part stays connected.
fn mend(g: &mut Grid) {
    let cells: Vec<_> = g.cells.iter().map(|(&k, &p)| (k, p)).collect();
    for ((x, y, z), p) in cells {
        for dz in [-1, 1] {
            if g.get(x + 1, y, z + dz).is_some()
                && g.get(x + 1, y, z).is_none()
                && g.get(x, y, z + dz).is_none()
            {
                g.set(x + 1, y, z, p);
            }
        }
    }
}

/// The turned grid and where the wheel centre lands.
fn model() -> (Grid, (f64, f64)) {
    let mut sq = Grid::default();
    deck(&mut sq);
    rim(&mut sq);
    hub(&mut sq);
    spokes(&mut sq);
    capsules(&mut sq);
    a_frame(&mut sq);
    let (mut g, at) = turn(&sq, BEARING, (f64::from(XC) + 0.5, f64::from(ZC) + 0.5));
    mend(&mut g);
    tie_small(&mut g, GROUND_Y, 8);
    (g, at)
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
