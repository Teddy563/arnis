//! CN Tower (Toronto, Q134883) at one block per metre, x east, y up, z south.
//!
//! 553 m: a Y-shaped concrete shaft (three lobes round a hexagonal core, each lobe with a
//! vertical slot) that tapers up to the Main Pod (7 storeys, ~335-366 m), the hexagonal shaft
//! continuing to the SkyPod at 440 m and the steel antenna above it. The low podium at the foot
//! follows the mapped OSM outline (way 32742038). Dimensions: Wikipedia / Wikidata (553.3 m) and the OSM building parts (main pod 330-370 m, radius ~23 m; SkyPod 440-457 m).
//! The three lobes point NE, S and NW as mapped in OSM (skillion lobe parts 288273458/459/460, tips at bearings 46, 167 and 287 degrees, 29.5 m out, 9.4 m wide at the core and 5.9 m at the tip).

use super::kit::*;

/// Point on the ground the model anchor is pinned to.
pub const LAT: f64 = 43.642588;
pub const LON: f64 = -79.387085;
/// OSM elements the model replaces besides those tagged `wikidata=Q134883`.
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 288273451),
    ("way", 288273452),
    ("way", 288273453),
    ("way", 288273454),
    ("way", 288273455),
    ("way", 288273456),
    ("way", 288273458),
    ("way", 288273459),
    ("way", 288273460),
    ("way", 288273461),
    ("way", 288273793),
    ("way", 288273794),
    ("way", 288273795),
];
/// Model XZ that lands on (`LAT`, `LON`): the shaft axis.
pub const ANCHOR_X: f64 = 40.0;
pub const ANCHOR_Z: f64 = 40.0;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 2;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides. Kept small so
/// the untagged base building (way 237587647, centroid 15.6 m W / 22 m N) stays.
pub const SUPPRESS_HALF_X: f64 = 10.0;
pub const SUPPRESS_HALF_Z: f64 = 10.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 40;
pub const HEIGHT: i32 = TOTAL_H;

/// Total height (m), the antenna tip.
const TOTAL_H: i32 = 553;
/// Shaft axis in model cells.
const C: i32 = 40;
/// Heights (m above ground) of the main parts.
const LOBES_END: f64 = 330.0;
const SHAFT_TOP: i32 = 440;
const POD_BOTTOM: i32 = 332;
const POD_TOP: i32 = 361;
const SKYPOD_TOP: i32 = 454;
/// Observation floor of the SkyPod.
const SKYPOD_FLOOR: i32 = 447;
/// Shaft core radius just under the pod and just above it (photo: upper shaft ~0.68 of the lower).
const CORE_POD: f64 = 8.6;
const CORE_ABOVE: f64 = 6.2;
/// Bearings (degrees clockwise from north) the three lobes point at (mean of the mapped lobe tips).
const LOBE_BEARINGS: [f64; 3] = [46.5, 166.5, 286.5];
/// Podium roof height, lobe tip distance, lobe half width at the core / at the tip, core radius.
const PODIUM_H: i32 = 9;
const BASE_TIP: f64 = 29.5;
const HALF_ROOT: f64 = 4.7;
const HALF_TIP: f64 = 2.95;
const LOBE_ROOT_U: f64 = 10.0;
const CORE_R0: f64 = 10.4;
const CORE_R1: f64 = 5.6;
/// OSM outline of the tower (way 32742038), metres east / south of the shaft axis.
const OUTLINE: [(f64, f64); 34] = [
    (-23.0, -3.5),
    (-23.4, -0.5),
    (-22.8, 5.0),
    (-21.0, 10.3),
    (-17.9, 15.0),
    (-13.7, 18.8),
    (-8.8, 21.5),
    (-3.4, 22.9),
    (2.0, 23.0),
    (3.7, 28.3),
    (9.3, 26.8),
    (8.5, 21.4),
    (12.7, 19.3),
    (16.9, 15.7),
    (20.2, 11.1),
    (22.3, 5.9),
    (23.1, 0.4),
    (22.5, -5.2),
    (20.6, -10.5),
    (18.7, -13.3),
    (23.1, -18.2),
    (18.9, -22.3),
    (14.0, -18.4),
    (13.4, -19.0),
    (8.5, -21.7),
    (3.1, -23.1),
    (-2.5, -23.2),
    (-8.0, -22.0),
    (-13.0, -19.5),
    (-17.3, -15.8),
    (-20.5, -11.3),
    (-21.0, -10.1),
    (-27.3, -11.4),
    (-28.7, -5.7),
];

const CONCRETE: Block = LIGHT_GRAY_CONCRETE;

fn set_h(g: &mut Grid, x: i32, h: i32, z: i32, part: Part) {
    g.set(x, h + GROUND_Y, z, part);
}

/// Unit vector (x east, z south) of a compass bearing.
fn dir_of(bearing: f64) -> (f64, f64) {
    let a = bearing.to_radians();
    (a.sin(), -a.cos())
}

/// A lobe hit: which lobe, and the point's distance along it (u) and across it (v).
type LobeHit = (usize, f64, f64);

/// Whether (x, z) cells east / south of the axis lie inside the mapped tower outline.
fn in_outline(dx: f64, dz: f64) -> bool {
    let mut inside = false;
    let n = OUTLINE.len();
    for i in 0..n {
        let (x1, z1) = OUTLINE[i];
        let (x2, z2) = OUTLINE[(i + 1) % n];
        if (z1 > dz) != (z2 > dz) && dx < x1 + (dz - z1) / (z2 - z1) * (x2 - x1) {
            inside = !inside;
        }
    }
    inside
}

/// Cross-section of the shaft: three tapering lobes of tip distance `tip` (their width scaled by
/// `s`) round a core hexagon of radius `core`, all shrunk by `e` cells. Returns whether the point
/// is inside, and the lobe frame when it is in a lobe.
fn section(dx: f64, dz: f64, tip: f64, s: f64, core: f64, e: f64) -> (bool, Option<LobeHit>) {
    let mut inside = false;
    let mut lobe = None;
    for (i, &bearing) in LOBE_BEARINGS.iter().enumerate() {
        let (ux, uz) = dir_of(bearing);
        let u = dx * ux + dz * uz;
        let v = -dx * uz + dz * ux;
        let t = ((u - LOBE_ROOT_U) / (BASE_TIP - LOBE_ROOT_U)).clamp(0.0, 1.0);
        let half = (HALF_ROOT + (HALF_TIP - HALF_ROOT) * t) * s;
        if u >= 0.0 && u <= tip - e && v.abs() <= half - e {
            inside = true;
            lobe = Some((i, u, v));
        }
    }
    // Core hexagon: vertices 26 degrees either side of each lobe, as mapped (way 288273461).
    let verts: Vec<(f64, f64)> = (0..6)
        .map(|k| {
            let bearing = LOBE_BEARINGS[k / 2] + if k % 2 == 0 { -26.0 } else { 26.0 };
            let (x, z) = dir_of(bearing);
            (x * core, z * core)
        })
        .collect();
    let hex = (0..6).all(|k| {
        let (x1, z1) = verts[k];
        let (x2, z2) = verts[(k + 1) % 6];
        let (ex, ez) = (x2 - x1, z2 - z1);
        let len = ex.hypot(ez);
        // Left of each edge (clockwise on screen) is the inside.
        ((dx - x1) * -ez + (dz - z1) * ex) / len >= e
    });
    (inside || hex, lobe)
}

/// Shaft size at height `h`: (tip distance, lobe width scale, core radius).
fn shaft_size(h: f64) -> (f64, f64, f64) {
    let core = if h < POD_TOP as f64 {
        CORE_R0 - (CORE_R0 - CORE_POD) * h / POD_BOTTOM as f64
    } else {
        CORE_ABOVE - (CORE_ABOVE - CORE_R1) * (h - POD_TOP as f64) / (SHAFT_TOP - POD_TOP) as f64
    };
    if h >= LOBES_END {
        return (0.0, 0.0, core);
    }
    let k = h / LOBES_END;
    (BASE_TIP - (BASE_TIP - core) * k, 1.0 - 0.3 * k, core)
}

/// The Y-shaped (then hexagonal) concrete shaft from the ground to the SkyPod.
fn shaft(g: &mut Grid) {
    for h in 0..SHAFT_TOP {
        let (tip, scale, core) = shaft_size(h as f64);
        let r = (tip.max(core) + 2.0).ceil() as i32;
        for x in C - r..=C + r {
            for z in C - r..=C + r {
                let (dx, dz) = ((x - C) as f64, (z - C) as f64);
                let (inside, lobe) = section(dx, dz, tip, scale, core, 0.0);
                if !inside || (h <= PODIUM_H && !in_outline(dx, dz)) {
                    continue;
                }
                let (hollow, _) = section(dx, dz, tip, scale, core, 2.0);
                // Hollow core with a floor every 60 m and a cap at the top.
                if hollow && h % 60 != 0 && h < SHAFT_TOP - 1 {
                    continue;
                }
                set_h(g, x, h, z, shaft_block(h, lobe, tip));
            }
        }
    }
}

/// Wall block: smooth concrete with joint courses, a slot down every lobe tip and the glass
/// elevator shaft on the southern lobe.
fn shaft_block(h: i32, lobe: Option<LobeHit>, tip: f64) -> Part {
    if let Some((i, u, v)) = lobe {
        if u >= tip - 2.0 {
            if v.abs() <= 0.5 && u >= tip - 1.0 {
                return b(POLISHED_ANDESITE);
            }
            if i == 1 && v.abs() <= 2.5 && h > 3 && u >= tip - 2.0 {
                return b(TINTED_GLASS);
            }
        }
    }
    match h % 24 {
        0 => b(SMOOTH_STONE),
        1..=11 => b(CONCRETE),
        _ => b(LIGHT_GRAY_CONCRETE),
    }
}

/// Podium round the foot: the mapped outline, glazed storeys between concrete piers.
fn podium(g: &mut Grid) {
    let inside = |x: i32, z: i32, e: f64| {
        let (dx, dz) = ((x - C) as f64, (z - C) as f64);
        in_outline(dx, dz)
            && [(e, 0.0), (-e, 0.0), (0.0, e), (0.0, -e)]
                .iter()
                .all(|(a, c)| in_outline(dx + a, dz + c))
    };
    for x in C - 42..=C + 42 {
        for z in C - 42..=C + 42 {
            if !inside(x, z, 0.0) {
                continue;
            }
            set_h(g, x, -2, z, b(STONE_BRICKS));
            set_h(g, x, -1, z, b(SMOOTH_STONE));
            set_h(g, x, 0, z, b(SMOOTH_STONE));
            set_h(g, x, PODIUM_H, z, b(SMOOTH_STONE));
            if inside(x, z, 1.0) {
                continue;
            }
            for h in 1..PODIUM_H {
                let pier = (x + z) % 5 == 0 || h == 4;
                set_h(g, x, h, z, if pier { b(CONCRETE) } else { b(TINTED_GLASS) });
            }
        }
    }
}

/// One horizontal disc layer: a ring of `thick` cells up to radius `r` (the whole disc if `whole`),
/// the wall chosen by the angle as a fraction of the circle.
fn ring(g: &mut Grid, h: i32, r: f64, thick: f64, whole: bool, wall: fn(f64) -> Part, fill: Part) {
    let n = r.ceil() as i32 + 1;
    for x in C - n..=C + n {
        for z in C - n..=C + n {
            let (dx, dz) = ((x - C) as f64, (z - C) as f64);
            let d = dx.hypot(dz);
            if d > r {
                continue;
            }
            if d >= r - thick {
                let a = dz.atan2(dx).rem_euclid(std::f64::consts::TAU) / std::f64::consts::TAU;
                set_h(g, x, h, z, wall(a));
            } else if whole {
                set_h(g, x, h, z, fill);
            }
        }
    }
}

/// Window band: tinted glass between concrete mullions, 96 to the circle.
fn glazed(a: f64) -> Part {
    if (a * 48.0).fract() < 0.2 {
        b(WHITE_CONCRETE)
    } else {
        b(TINTED_GLASS)
    }
}

/// The Main Pod (photo proportions: ~2.9x the shaft just below it): a white concrete torus
/// underside, two dark glass bands between white slabs, the outdoor deck ring, a narrower white
/// drum with a red band and a stepped cap. All profiles of revolution.
fn main_pod(g: &mut Grid) {
    let b0 = POD_BOTTOM;
    // Torus underside (8 m), quarter ellipse from r 12 out to r 23.
    let mut prev = 0.0;
    for h in b0..b0 + 8 {
        let t = (h - b0 + 1) as f64 / 8.0;
        let r = 12.0 + 11.0 * (1.0 - (1.0 - t) * (1.0 - t)).sqrt();
        let thick = (r - prev + 2.0).ceil().max(3.0);
        ring(g, h, r, thick, h == b0, solid_white, b(WHITE_CONCRETE));
        prev = r;
    }
    let f = b0 + 8;
    ring(g, f, 26.0, 3.0, true, solid_white, b(WHITE_CONCRETE));
    for h in f + 1..=f + 3 {
        ring(g, h, 24.0, 1.0, false, glazed, b(WHITE_CONCRETE));
    }
    ring(g, f + 4, 26.0, 3.0, true, solid_white, b(WHITE_CONCRETE));
    for h in f + 5..=f + 8 {
        ring(g, h, 24.5, 1.0, false, glazed, b(WHITE_CONCRETE));
    }
    // Outdoor deck ring, then the narrower drum with its red band.
    ring(g, f + 9, 25.0, 3.0, true, solid_white, b(WHITE_CONCRETE));
    ring(g, f + 10, 19.0, 2.0, false, red_band, b(WHITE_CONCRETE));
    for h in f + 11..=f + 16 {
        ring(g, h, 19.0, 2.0, false, solid_white, b(WHITE_CONCRETE));
    }
    ring(g, f + 17, 18.0, 3.0, true, solid_white, b(WHITE_CONCRETE));
    for (i, r) in [15.0, 12.0, 9.0].iter().enumerate() {
        ring(
            g,
            f + 18 + i as i32,
            *r,
            3.0,
            true,
            solid_white,
            b(WHITE_CONCRETE),
        );
    }
    debug_assert!(f + 20 <= POD_TOP);
}

fn solid_white(_a: f64) -> Part {
    b(WHITE_CONCRETE)
}

fn red_band(_a: f64) -> Part {
    b(RED_CONCRETE)
}

/// The SkyPod (OSM part 288273454: 440-457 m, observation floor at 447 m): a small bulb on the
/// thin shaft (width ~1.4x the shaft), then the antenna.
fn sky_pod_and_mast(g: &mut Grid) {
    for h in SHAFT_TOP..SKYPOD_FLOOR {
        let r = 5.8 + (h - SHAFT_TOP) as f64 * 0.25;
        ring(g, h, r, 3.0, h == SHAFT_TOP, solid_white, b(WHITE_CONCRETE));
    }
    ring(
        g,
        SKYPOD_FLOOR,
        7.5,
        3.0,
        true,
        solid_white,
        b(WHITE_CONCRETE),
    );
    for h in SKYPOD_FLOOR + 1..=SKYPOD_FLOOR + 3 {
        ring(g, h, 7.5, 1.0, false, glazed, b(WHITE_CONCRETE));
    }
    ring(
        g,
        SKYPOD_FLOOR + 4,
        7.5,
        3.0,
        true,
        solid_white,
        b(WHITE_CONCRETE),
    );
    for (i, r) in [6.5, 5.5, 4.5].iter().enumerate() {
        ring(
            g,
            SKYPOD_FLOOR + 5 + i as i32,
            *r,
            3.0,
            true,
            solid_white,
            b(WHITE_CONCRETE),
        );
    }
    // Antenna: white, thin red bands only in the top quarter.
    for h in SKYPOD_TOP + 1..TOTAL_H {
        let r: f64 = match h {
            ..=490 => 3.5,
            491..=516 => 2.6,
            517..=541 => 1.6,
            _ => 1.0,
        };
        let top = h == TOTAL_H - 1;
        let red = matches!(h, 489..=490 | 516..=517 | 546..=547);
        let part = if top {
            b(LIGHTNING_ROD)
        } else if red {
            b(RED_CONCRETE)
        } else {
            b(WHITE_CONCRETE)
        };
        let n = r.ceil() as i32;
        for x in C - n..=C + n {
            for z in C - n..=C + n {
                let d = ((x - C) as f64).hypot((z - C) as f64);
                if d <= r && !(top && (x != C || z != C)) {
                    set_h(g, x, h, z, part);
                }
            }
        }
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    shaft(&mut g);
    podium(&mut g);
    main_pod(&mut g);
    sky_pod_and_mast(&mut g);
    finish(&g)
}
