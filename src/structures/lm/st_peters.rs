//! St. Peter's Basilica (Vatican City, Q12512) at one block per metre, x east, y up, z south.
//!
//! Built on the mapped OSM outline (way 244159210, about 217 m by 157 m; the nave axis runs due
//! east and the facade faces St Peter's Square). Heights follow the published figures: facade
//! 114.7 m wide and 45.5 m high, dome 42 m across, cross 136.6 m above the square. Walls are
//! hollow shells (floor, 3 m wall, flat lead roof) so the voxel count stays small; the dome is a
//! true double shell with ribs, lucarnes, a 16-window drum and the lantern.

use super::kit::*;
use std::collections::HashMap;
use std::f64::consts::PI;

/// Point on the ground the model anchor is pinned to (centroid of the OSM outline).
pub const LAT: f64 = 41.902154;
pub const LON: f64 = 12.453730;
/// OSM elements the model replaces besides those tagged `wikidata=Q12512`.
pub const OSM_IDS: &[(&str, u64)] = &[];
/// Model XZ that lands on (`LAT`, `LON`): `OFF_X + 27.35`, `OFF_Z + 4.0`.
pub const ANCHOR_X: f64 = 115.35;
pub const ANCHOR_Z: f64 = 86.0;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 2;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 112.0;
pub const SUPPRESS_HALF_Z: f64 = 82.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 125;
pub const HEIGHT: i32 = 136;

/// Model x and z of the local origin (41.90219 N, 12.4534 E): local x east, z south, in metres.
const OFF_X: i32 = 88;
const OFF_Z: i32 = 82;
/// Cell under the dome's axis (local 0.5, 3.5): the crossing, on the facade axis.
const DOME_X: i32 = OFF_X;
const DOME_Z: i32 = OFF_Z + 3;
/// East-most cell column of the facade and half its width: 115 cells, 114.7 m in the record.
const FX: i32 = OFF_X + 134;
const FACADE_HALF: i32 = 57;

const G: i32 = GROUND_Y;

// Heights in metres above the floor.
/// Roof layer of the main body (walls 43 m; the balustrade tops it out at 45.5 m like the facade).
const TOP: i32 = 43;
/// Roof layer of the low service passages.
const LOW_TOP: i32 = 21;
/// Giant pilasters 27 m high on a 3 m plinth, capitals, then the entablature and the attic.
const PLINTH: i32 = 3;
const SHAFT_TOP: i32 = 30;
const ARCHITRAVE: i32 = 32;
const CORNICE: i32 = 35;
const ATTIC_CORNICE: i32 = 42;

// Dome (metres): drum 42.6 m across at the spring, 16 window bays.
const SOCLE_R: f64 = 25.0;
const DRUM_IN: f64 = 19.3;
const DRUM_OUT: f64 = 21.3;
const DRUM_Y0: i32 = 53;
const SPRING: i32 = 80;
const DOME_H: f64 = 33.0;
const INNER_SPRING: i32 = 76;
const INNER_R: f64 = 19.3;
const INNER_H: f64 = 32.0;
const LANTERN_Y0: i32 = 112;

// Palette: travertine tones, lead grey, gilt.
const BED: Block = SMOOTH_SANDSTONE;
const BED_STAIR: Block = SMOOTH_SANDSTONE_STAIRS;
const PILASTER: Block = CUT_SANDSTONE;
const TRIM: Block = SMOOTH_QUARTZ;
const TRIM_SLAB: Block = SMOOTH_QUARTZ_SLAB;
const CAPITAL: Block = CHISELED_SANDSTONE;
const LEAD: Block = SMOOTH_STONE;
const LEAD_SLAB: Block = SMOOTH_STONE_SLAB;
const GLASS_DARK: Block = TINTED_GLASS;
const RAIL: Block = SANDSTONE_WALL;

/// The OSM outline in local metres (x east, z south of the local origin).
const OUTLINE: [(f64, f64); 144] = [
    (116.0, -35.1),
    (105.1, -34.9),
    (96.9, -35.0),
    (73.2, -35.2),
    (72.9, -37.3),
    (72.8, -46.2),
    (50.0, -45.9),
    (49.8, -48.7),
    (49.6, -50.6),
    (40.7, -50.6),
    (40.8, -48.7),
    (39.0, -48.8),
    (38.9, -47.4),
    (30.3, -47.6),
    (28.7, -51.6),
    (23.1, -55.2),
    (18.7, -58.5),
    (16.7, -58.5),
    (14.6, -61.9),
    (13.2, -64.8),
    (11.6, -67.3),
    (10.0, -69.7),
    (7.9, -71.7),
    (5.4, -73.4),
    (2.1, -74.8),
    (-1.4, -75.4),
    (-4.8, -75.3),
    (-8.1, -74.4),
    (-10.9, -73.1),
    (-11.4, -72.6),
    (-12.3, -72.1),
    (-13.3, -71.5),
    (-14.1, -70.9),
    (-15.0, -70.3),
    (-15.8, -69.7),
    (-16.6, -68.9),
    (-17.4, -68.1),
    (-17.4, -67.5),
    (-18.2, -66.4),
    (-19.0, -65.3),
    (-19.9, -64.0),
    (-20.5, -62.8),
    (-21.2, -61.5),
    (-21.7, -61.2),
    (-22.3, -60.1),
    (-24.8, -60.0),
    (-32.0, -54.5),
    (-32.6, -54.5),
    (-34.5, -52.9),
    (-34.5, -52.3),
    (-35.3, -51.2),
    (-36.0, -50.1),
    (-36.5, -50.1),
    (-36.5, -49.8),
    (-42.7, -49.7),
    (-42.7, -50.2),
    (-43.9, -50.2),
    (-44.0, -51.5),
    (-60.3, -51.4),
    (-60.6, -38.1),
    (-57.3, -38.3),
    (-57.5, -30.7),
    (-59.0, -30.5),
    (-59.1, -28.5),
    (-62.2, -28.0),
    (-68.8, -18.8),
    (-68.0, -15.6),
    (-71.3, -14.6),
    (-75.2, -12.3),
    (-78.8, -8.8),
    (-80.8, -5.5),
    (-82.1, -1.9),
    (-82.7, 1.8),
    (-82.5, 5.6),
    (-81.7, 9.0),
    (-80.2, 12.1),
    (-76.1, 17.1),
    (-70.6, 20.3),
    (-67.9, 21.4),
    (-68.0, 23.9),
    (-60.0, 34.0),
    (-57.3, 34.1),
    (-56.1, 36.7),
    (-55.1, 44.8),
    (-56.3, 45.0),
    (-56.2, 57.5),
    (-44.3, 57.9),
    (-42.5, 56.3),
    (-35.2, 56.3),
    (-33.6, 60.4),
    (-25.1, 65.4),
    (-19.1, 66.9),
    (-18.1, 70.3),
    (-16.5, 73.4),
    (-14.3, 76.4),
    (-11.5, 78.6),
    (-8.3, 80.3),
    (-4.9, 81.4),
    (-0.0, 81.7),
    (4.7, 80.7),
    (10.1, 77.8),
    (13.4, 74.2),
    (15.7, 69.7),
    (16.5, 66.6),
    (22.1, 63.9),
    (22.0, 70.9),
    (21.9, 76.0),
    (27.0, 75.8),
    (26.8, 70.2),
    (26.9, 61.1),
    (31.3, 57.1),
    (31.9, 55.3),
    (35.7, 55.1),
    (38.8, 54.9),
    (40.8, 56.8),
    (49.0, 56.5),
    (49.7, 76.5),
    (54.2, 76.4),
    (53.8, 56.3),
    (53.7, 55.4),
    (60.7, 55.0),
    (60.7, 53.5),
    (62.5, 52.3),
    (73.8, 52.2),
    (73.8, 51.6),
    (77.4, 51.6),
    (77.5, 41.1),
    (82.2, 40.8),
    (84.3, 41.5),
    (97.2, 41.3),
    (98.4, 40.5),
    (104.3, 40.3),
    (106.8, 41.2),
    (111.7, 41.1),
    (111.7, 48.0),
    (111.8, 58.5),
    (116.9, 61.8),
    (132.6, 61.3),
    (134.6, 60.9),
    (133.5, -54.3),
    (117.4, -54.0),
    (117.6, -40.5),
    (115.9, -40.5),
    (116.0, -35.2),
];

/// What the outline says about a cell: inside distance to the edge, the way out, and where along the edge.
struct Probe {
    d: f64,
    out: Dir,
    s: f64,
}

/// Per-cell outline data for every cell whose centre lies inside the footprint.
fn probes() -> HashMap<(i32, i32), Probe> {
    let n = OUTLINE.len();
    let mut cum = vec![0.0; n + 1];
    for i in 0..n {
        let (a, b) = (OUTLINE[i], OUTLINE[(i + 1) % n]);
        cum[i + 1] = cum[i] + (b.0 - a.0).hypot(b.1 - a.1);
    }
    let mut out = HashMap::new();
    for x in 0..=OFF_X + 140 {
        for z in 0..=OFF_Z + 86 {
            let (px, pz) = ((x - OFF_X) as f64 + 0.5, (z - OFF_Z) as f64 + 0.5);
            let mut inside = false;
            let mut best = (f64::MAX, 0.0, 0.0, 0.0);
            for i in 0..n {
                let (a, b) = (OUTLINE[i], OUTLINE[(i + 1) % n]);
                if (a.1 > pz) != (b.1 > pz) && px < (b.0 - a.0) * (pz - a.1) / (b.1 - a.1) + a.0 {
                    inside = !inside;
                }
                let (ex, ez) = (b.0 - a.0, b.1 - a.1);
                let len2 = ex * ex + ez * ez;
                let t = (((px - a.0) * ex + (pz - a.1) * ez) / len2).clamp(0.0, 1.0);
                let (qx, qz) = (a.0 + t * ex, a.1 + t * ez);
                let d = (qx - px).hypot(qz - pz);
                if d < best.0 {
                    best = (d, qx - px, qz - pz, cum[i] + t * len2.sqrt());
                }
            }
            if inside {
                out.insert(
                    (x, z),
                    Probe {
                        d: best.0,
                        out: heading(best.1, best.2, true),
                        s: best.3,
                    },
                );
            }
        }
    }
    out
}

/// The axis direction a vector points along; `away` picks it as is, otherwise reversed.
fn heading(dx: f64, dz: f64, away: bool) -> Dir {
    let d = if dx.abs() >= dz.abs() {
        if dx > 0.0 {
            Dir::E
        } else {
            Dir::W
        }
    } else if dz > 0.0 {
        Dir::S
    } else {
        Dir::N
    };
    if away {
        d
    } else {
        d.back()
    }
}

fn put(g: &mut Grid, x: i32, h: i32, z: i32, part: Part) {
    g.set(x, G + h, z, part);
}

fn fill_h(g: &mut Grid, x: i32, z: i32, h: (i32, i32), part: Part) {
    for hh in h.0..=h.1 {
        put(g, x, hh, z, part);
    }
}

fn carve(g: &mut Grid, x: i32, z: i32, h: (i32, i32)) {
    for hh in h.0..=h.1 {
        g.clear(x, G + hh, z);
    }
}

/// Local coordinates of a cell centre.
fn local(x: i32, z: i32) -> (f64, f64) {
    ((x - OFF_X) as f64 + 0.5, (z - OFF_Z) as f64 + 0.5)
}

fn in_facade(x: i32, z: i32) -> bool {
    x >= FX - 6 && (z - DOME_Z).abs() <= FACADE_HALF
}

/// Roof layer of the wing a cell belongs to: the two narrow service passages on the south side are low.
fn top_of(x: i32, z: i32) -> i32 {
    let (lx, lz) = local(x, z);
    let passage = (20.0..29.0).contains(&lx) || (48.0..56.0).contains(&lx);
    if passage && lz > 58.0 {
        LOW_TOP
    } else {
        TOP
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    let plan = probes();
    body(&mut g, &plan);
    roofs(&mut g, &plan);
    passages(&mut g, &plan);
    facade(&mut g);
    main_dome(&mut g);
    for (dx, dz) in [(46, -48), (46, 48), (-50, -48), (-50, 48)] {
        small_dome(&mut g, OFF_X + dx, DOME_Z + dz);
    }
    for dz in [-26, 26] {
        for lx in [82, 96, 110] {
            aisle_lantern(&mut g, OFF_X + lx, DOME_Z + dz);
        }
    }
    finish(&g)
}

// ---- floor and walls ----

fn body(g: &mut Grid, plan: &HashMap<(i32, i32), Probe>) {
    for (&(x, z), p) in plan {
        // Foundation and floor under every cell.
        put(g, x, -1, z, b(STONE_BRICKS));
        put(g, x, 0, z, b(SMOOTH_STONE));
        if in_facade(x, z) {
            continue;
        }
        let top = top_of(x, z);
        let q = p.d.floor() as i32;
        if q < 3 {
            put(g, x, -2, z, b(STONE_BRICKS));
            if top == TOP {
                giant_wall(g, x, z, q, p);
            } else {
                low_wall(g, x, z, q, p, top);
            }
        }
        // Closes the side of a tall wing where it meets a low one.
        for d in Dir::ALL {
            let (sx, sz) = d.step();
            if plan.contains_key(&(x + sx, z + sz)) {
                let t2 = top_of(x + sx, z + sz);
                if t2 < top {
                    fill_h(g, x, z, (t2 + 1, top), b(BED));
                }
            }
        }
    }
}

/// One column of the 3 m thick outer wall of the main body.
/// `q` counts cells in from the outline; pilasters and window frames stand on the outer cell.
fn giant_wall(g: &mut Grid, x: i32, z: i32, q: i32, p: &Probe) {
    let k = (p.s.floor() as i32).rem_euclid(9);
    let pilaster = k < 3;
    let inward = p.out.back();
    match q {
        0 => {
            fill_h(g, x, z, (0, PLINTH - 1), b(TRIM));
            if pilaster {
                fill_h(g, x, z, (PLINTH, SHAFT_TOP - 1), b(PILASTER));
                fill_h(g, x, z, (SHAFT_TOP, SHAFT_TOP + 1), b(CAPITAL));
            } else {
                // A lintel over each lower window and a stepped pediment over each upper one.
                put(g, x, 12, z, b(PILASTER));
                put(g, x, 26, z, b(PILASTER));
                if (4..=7).contains(&k) {
                    put(g, x, 27, z, b(PILASTER));
                }
                if (5..=6).contains(&k) {
                    put(g, x, 28, z, b(PILASTER));
                }
            }
            put(g, x, ARCHITRAVE, z, b(PILASTER));
            fill_h(g, x, z, (ARCHITRAVE + 1, CORNICE - 1), b(BED));
            put(g, x, CORNICE, z, hung(BED_STAIR, inward));
            put(g, x, ATTIC_CORNICE, z, hung(BED_STAIR, inward));
            put(g, x, TOP, z, b(TRIM));
            put(g, x, TOP + 1, z, Part::Joined(RAIL));
        }
        _ => {
            let lower = (4..=7).contains(&k);
            let attic = (5..=6).contains(&k);
            for h in 0..TOP {
                let open = !pilaster
                    && ((lower && ((5..=11).contains(&h) || (16..=25).contains(&h)))
                        || (attic && (38..=41).contains(&h)));
                if open && q == 1 {
                    continue;
                }
                put(g, x, h, z, b(if open { GLASS_DARK } else { BED }));
            }
            put(g, x, TOP, z, b(LEAD));
        }
    }
}

/// The two low service blocks on the south side are mapped as building passages: the lane at local z 70
/// (Via del Governatorato side) runs through both, 4 m wide and 5 m clear, with a 2 m arch above.
fn passages(g: &mut Grid, plan: &HashMap<(i32, i32), Probe>) {
    for &(x, z) in plan.keys() {
        let lz = local(x, z).1;
        if top_of(x, z) != LOW_TOP || !(68.0..72.0).contains(&lz) {
            continue;
        }
        carve(g, x, z, (1, 5));
        if (68.5..71.5).contains(&lz) {
            carve(g, x, z, (6, 6));
        }
    }
}

/// Plain wall of a service passage.
fn low_wall(g: &mut Grid, x: i32, z: i32, q: i32, p: &Probe, top: i32) {
    fill_h(g, x, z, (0, top - 1), b(if q == 0 { TRIM } else { BED }));
    if q == 0 {
        put(g, x, top - 1, z, hung(BED_STAIR, p.out.back()));
    }
    put(g, x, top, z, b(LEAD));
}

// ---- roofs ----

/// Height above the flat roof (m) of the barrel vaults along the two arms of the cross and of the aisle domes.
fn roof_rise(x: i32, z: i32) -> f64 {
    let (lx, lz) = local(x, z);
    let barrel = |u: f64| {
        if u.abs() >= 14.5 {
            0.0
        } else {
            6.0 * (1.0 - (u / 14.5).powi(2))
        }
    };
    let mut rise: f64 = 0.0;
    if lx > -66.0 && lx < 118.0 {
        rise = rise.max(barrel(lz - 3.5));
    }
    if lz > -62.0 && lz < 72.0 {
        rise = rise.max(barrel(lx - 0.5));
    }
    for dz in [-26.0, 26.0] {
        for cx in [82.0, 96.0, 110.0] {
            let r = (lx - cx - 0.5).hypot(lz - 3.5 - dz);
            if r < 7.0 {
                rise = rise.max(4.5 * (1.0 - (r / 7.0).powi(2)).sqrt());
            }
        }
    }
    rise
}

/// Lead roofs: a flat layer everywhere, barrel vaults and saucer domes raised on top of it.
fn roofs(g: &mut Grid, plan: &HashMap<(i32, i32), Probe>) {
    let mut half: HashMap<(i32, i32), i32> = HashMap::new();
    for (&(x, z), p) in plan {
        if p.d < 3.0 || in_facade(x, z) || top_of(x, z) != TOP {
            continue;
        }
        let r = ((x - DOME_X) as f64).hypot((z - DOME_Z) as f64);
        if r < SOCLE_R {
            continue;
        }
        half.insert((x, z), (roof_rise(x, z) * 2.0).round() as i32);
    }
    for (&(x, z), &v) in &half {
        put(g, x, TOP, z, b(LEAD));
        let full = v / 2;
        let lowest = Dir::ALL
            .iter()
            .map(|d| {
                let (sx, sz) = d.step();
                half.get(&(x + sx, z + sz)).map_or(0, |n| n / 2)
            })
            .min()
            .unwrap_or(0);
        for j in 0..full {
            if j >= lowest || j == full - 1 {
                put(g, x, TOP + 1 + j, z, b(LEAD));
            }
        }
        if v % 2 == 1 {
            put(g, x, TOP + 1 + full, z, Part::Slab(LEAD_SLAB, false));
        }
    }
}

/// Small lantern on top of an aisle saucer dome.
fn aisle_lantern(g: &mut Grid, cx: i32, cz: i32) {
    let y = TOP + 5;
    for dx in -1..=1i32 {
        for dz in -1..=1i32 {
            if dx != 0 || dz != 0 {
                let part = if dx != 0 && dz != 0 {
                    b(PILASTER)
                } else {
                    b(GLASS_DARK)
                };
                fill_h(g, cx + dx, cz + dz, (y, y + 1), part);
            }
            put(g, cx + dx, y + 2, cz + dz, b(TRIM));
        }
    }
    put(g, cx, y, cz, b(PILASTER));
    put(g, cx, y + 1, cz, b(PILASTER));
    put(g, cx, y + 3, cz, b(GOLD_BLOCK));
}

// ---- facade ----

/// Offsets (cells from the axis) of the 8 columns and 4 pilasters of the giant order.
const COLUMNS: [i32; 8] = [-40, -29, -18, -7, 7, 18, 29, 40];
const PILASTERS: [i32; 4] = [-56, -49, 49, 56];
/// Offsets of the nine bay centres; the five middle ones carry the portals.
const BAYS: [f64; 9] = [-44.5, -34.5, -23.5, -12.5, 0.0, 12.5, 23.5, 34.5, 44.5];

/// The 114.7 m east front: stylobate, giant Corinthian order, entablature, attic with its statues,
/// five portals, nine upper windows and the central Loggia of the Benedictions.
fn facade(g: &mut Grid) {
    for k in -FACADE_HALF..=FACADE_HALF {
        let z = DOME_Z + k;
        put(g, FX, 0, z, b(TRIM));
        for x in FX - 2..=FX - 1 {
            fill_h(g, x, z, (0, PLINTH - 1), b(TRIM));
        }
        for x in FX - 6..=FX - 3 {
            fill_h(g, x, z, (0, TOP - 1), b(BED));
            put(g, x, TOP, z, b(LEAD));
        }
        for x in FX - 6..=FX - 1 {
            put(g, x, ARCHITRAVE, z, b(PILASTER));
            fill_h(g, x, z, (ARCHITRAVE + 1, CORNICE - 1), b(BED));
            put(g, x, CORNICE, z, b(TRIM));
        }
        put(g, FX, CORNICE, z, hung(BED_STAIR, Dir::W));
        for x in FX - 2..=FX - 1 {
            put(g, x, CORNICE + 1, z, Part::Slab(TRIM_SLAB, false));
        }
        put(g, FX - 2, ATTIC_CORNICE, z, hung(BED_STAIR, Dir::W));
        put(g, FX - 3, TOP + 1, z, Part::Joined(RAIL));
    }
    for &o in COLUMNS.iter().chain(PILASTERS.iter()) {
        corinthian(g, DOME_Z + o);
    }
    for (i, &c) in BAYS.iter().enumerate() {
        if c == 0.0 {
            loggia(g);
        } else {
            window_bay(g, c, c.abs() < 24.0, i % 2 == 0);
        }
    }
    pediment(g);
    statues(g);
    for s in [-1, 1] {
        clock_turret(g, DOME_Z + s * 53);
    }
}

/// Cell offsets from the axis within `half` cells of a (possibly half-integer) centre.
fn span(centre: f64, half: f64) -> impl Iterator<Item = i32> {
    (centre - half).ceil() as i32..=(centre + half).floor() as i32
}

/// One engaged giant column: pedestal, shaft, carved capital flaring at the top.
fn corinthian(g: &mut Grid, z: i32) {
    for x in FX - 2..=FX - 1 {
        for dz in -1..=1 {
            fill_h(g, x, z + dz, (PLINTH, SHAFT_TOP - 1), b(PILASTER));
            put(g, x, SHAFT_TOP, z + dz, b(CAPITAL));
        }
        for dz in -2..=2 {
            put(g, x, SHAFT_TOP + 1, z + dz, b(CAPITAL));
        }
    }
}

/// A portal (middle five bays only) and an upper window in one bay, with lintels and a stepped pediment.
fn window_bay(g: &mut Grid, centre: f64, portal: bool, triangular: bool) {
    for dz in span(centre, 1.6) {
        let z = DOME_Z + dz;
        for x in FX - 5..=FX - 3 {
            if portal {
                carve(g, x, z, (PLINTH, 12));
            }
            carve(g, x, z, (16, 25));
            carve(g, x, z, (38, 41));
        }
        if portal {
            fill_h(g, FX - 6, z, (PLINTH, 12), b(POLISHED_DEEPSLATE));
        }
        fill_h(g, FX - 5, z, (16, 25), b(GLASS_DARK));
        fill_h(g, FX - 5, z, (38, 41), b(GLASS_DARK));
    }
    // Frames stand a block proud of the wall, between the columns.
    for dz in span(centre, 3.0) {
        let z = DOME_Z + dz;
        let d = (dz as f64 - centre).abs();
        put(g, FX - 2, 26, z, b(PILASTER));
        if portal {
            put(g, FX - 2, 13, z, b(PILASTER));
            if d > 1.9 {
                fill_h(g, FX - 2, z, (PLINTH, 12), b(PILASTER));
            }
        }
        if triangular {
            if d < 2.1 {
                put(g, FX - 2, 27, z, b(PILASTER));
            }
            if d < 1.1 {
                put(g, FX - 2, 28, z, b(PILASTER));
            }
        } else if d < 2.1 {
            put(g, FX - 2, 27, z, Part::Slab(TRIM_SLAB, false));
        }
    }
}

/// The Loggia of the Benedictions: a tall arched opening over the central portal, with a balcony.
fn loggia(g: &mut Grid) {
    for dz in -5..=5i32 {
        let z = DOME_Z + dz;
        if dz.abs() <= 2 {
            for x in FX - 5..=FX - 3 {
                carve(g, x, z, (PLINTH, 12));
            }
            fill_h(g, FX - 6, z, (PLINTH, 12), b(POLISHED_DEEPSLATE));
            put(g, FX - 2, 13, z, b(PILASTER));
        } else if dz.abs() == 3 {
            fill_h(g, FX - 2, z, (PLINTH, 12), b(PILASTER));
        }
        // Arch: straight sides up to 22 m, then a half circle of radius 4.6.
        for h in 15..=28 {
            let arc = (dz * dz) as f64 + ((h - 22).max(0) as f64).powi(2);
            let inside = if h <= 22 {
                dz.abs() <= 4
            } else {
                arc <= 4.6 * 4.6
            };
            if inside {
                for x in FX - 4..=FX - 3 {
                    carve(g, x, z, (h, h));
                }
                put(g, FX - 5, h, z, b(GLASS_DARK));
            } else if h >= 22 && arc <= 5.8 * 5.8 {
                put(g, FX - 2, h, z, b(PILASTER));
            }
        }
        if dz.abs() == 5 {
            fill_h(g, FX - 2, z, (15, 22), b(PILASTER));
        }
        if dz.abs() <= 2 {
            for x in FX - 4..=FX - 3 {
                carve(g, x, z, (38, 41));
            }
            fill_h(g, FX - 5, z, (38, 41), b(GLASS_DARK));
        }
        // Balcony slab across the front.
        for x in FX - 2..=FX - 1 {
            put(g, x, 14, z, Part::Slab(TRIM_SLAB, false));
        }
    }
}

/// The central triangular pediment over the four middle columns, standing on the entablature below the attic.
fn pediment(g: &mut Grid) {
    let half: i32 = 15;
    let rise: f64 = 5.0;
    for dz in -half..=half {
        let top =
            CORNICE + 1 + (rise * (1.0 - dz.abs() as f64 / (half as f64 + 0.5))).round() as i32;
        let z = DOME_Z + dz;
        for x in FX - 2..=FX - 1 {
            fill_h(g, x, z, (CORNICE + 1, top - 1), b(BED));
            put(g, x, top, z, b(TRIM));
        }
        put(g, FX, CORNICE + 1, z, Part::Slab(TRIM_SLAB, false));
    }
}

/// A square clock turret rising from the attic at one end of the facade, with a clock face on the east side.
fn clock_turret(g: &mut Grid, cz: i32) {
    let (y0, y1) = (TOP + 1, TOP + 9);
    for x in FX - 5..=FX - 2 {
        for z in cz - 3..=cz + 3 {
            fill_h(g, x, z, (y0, y1), b(BED));
        }
    }
    for z in cz - 3..=cz + 3 {
        put(g, FX - 1, y0, z, b(TRIM));
        put(g, FX - 2, y0, z, b(TRIM));
        put(g, FX - 1, y1 + 1, z, b(TRIM));
        for x in FX - 5..=FX - 2 {
            put(g, x, y1 + 1, z, b(TRIM));
        }
    }
    // Clock face: 5 by 5 disc with hands.
    let (fx, fy) = (FX - 1, y0 + 4);
    for dz in -2..=2i32 {
        for dy in -2..=2i32 {
            if dz * dz + dy * dy <= 6 {
                let hand = (dz == 0 && dy >= 0) || (dy == 0 && (0..=1).contains(&dz));
                put(
                    g,
                    fx,
                    fy + dy,
                    cz + dz,
                    b(if hand { BLACK_CONCRETE } else { WHITE_CONCRETE }),
                );
            }
        }
    }
    // Cap: stepped roof, finial.
    for x in FX - 4..=FX - 3 {
        for z in cz - 2..=cz + 2 {
            put(g, x, y1 + 2, z, b(LEAD));
        }
    }
    put(g, FX - 4, y1 + 3, cz, b(GOLD_BLOCK));
    put(g, FX - 3, y1 + 3, cz, b(GOLD_BLOCK));
}

/// Christ, John the Baptist and eleven apostles on the attic: a connected 6 m robed figure each, Christ on a plinth.
fn statues(g: &mut Grid) {
    for i in -6..=6i32 {
        let z = DOME_Z + i * 8;
        let base = TOP + 1;
        let lift = i32::from(i == 0);
        for x in FX - 4..=FX - 3 {
            for dz in -1..=1 {
                fill_h(g, x, z + dz, (base, base + lift), b(TRIM));
            }
            let robe = base + 1 + lift;
            for dz in -1..=1 {
                fill_h(g, x, z + dz, (robe, robe + 2), b(BED));
            }
            for dz in -1..=1 {
                put(g, x, robe + 3, z + dz, b(BED));
            }
            fill_h(g, x, z, (robe + 4, robe + 5), b(BED));
        }
        // The central figure raises an arm in blessing, the others carry a book or cross.
        let robe = base + 1 + lift;
        let up = if i == 0 { 3 } else { 1 };
        for h in 0..=up {
            put(g, FX - 4, robe + 3 + h, z + 2, b(BED));
        }
    }
}

// ---- dome ----

/// Distance and angle bookkeeping for the 16 bays around a round drum.
struct Polar {
    r: f64,
    /// Tangential offset from the nearest window line (windows every 22.5 degrees, one due east).
    tw: f64,
    /// Tangential offset from the nearest pier/rib line (halfway between windows).
    tp: f64,
    /// Index of the nearest window, 0..16.
    k: i32,
    /// Axis direction toward the dome's axis.
    inward: Dir,
}

fn polar(dx: f64, dz: f64) -> Polar {
    let sector = PI / 8.0;
    let ang = dz.atan2(dx);
    let a = ang.rem_euclid(sector);
    let off_w = if a < sector / 2.0 { a } else { a - sector };
    let r = dx.hypot(dz);
    Polar {
        r,
        tw: r * off_w.sin(),
        tp: r * (a - sector / 2.0).sin(),
        k: ((ang / sector).round() as i32).rem_euclid(16),
        inward: heading(dx, dz, false),
    }
}

/// Round base, 16-bay drum with paired columns, entablature, ribbed double-shell dome, lantern, gilt cross.
fn main_dome(g: &mut Grid) {
    for x in DOME_X - 30..=DOME_X + 30 {
        for z in DOME_Z - 30..=DOME_Z + 30 {
            let p = polar((x - DOME_X) as f64, (z - DOME_Z) as f64);
            socle(g, x, z, &p);
            drum(g, x, z, &p);
            shells(g, x, z, &p);
            lantern(g, x, z, &p);
        }
    }
    cross(g);
}

/// Round base the drum stands on, rising out of the roofs of the four arms.
fn socle(g: &mut Grid, x: i32, z: i32, p: &Polar) {
    if (22.5..SOCLE_R).contains(&p.r) {
        fill_h(g, x, z, (TOP, 48), b(BED));
    }
    if (22.5..24.2).contains(&p.r) {
        fill_h(g, x, z, (49, 51), b(BED));
    }
    if (24.2..SOCLE_R).contains(&p.r) {
        put(g, x, 49, z, hung(BED_STAIR, p.inward));
    }
    if (DRUM_IN..24.6).contains(&p.r) {
        put(g, x, 52, z, b(BED));
    }
}

fn drum(g: &mut Grid, x: i32, z: i32, p: &Polar) {
    let r = p.r;
    // Wall with 16 windows.
    if (DRUM_IN..DRUM_OUT).contains(&r) {
        for h in DRUM_Y0..SPRING {
            let window = p.tw.abs() < 1.6 && (57..=68).contains(&h);
            put(g, x, h, z, if window { b(GLASS) } else { b(BED) });
        }
    }
    // Window sill, lintel and pediment: triangular on even windows, flat on odd.
    if (DRUM_OUT..22.1).contains(&r) {
        if p.tw.abs() < 2.0 {
            put(g, x, 56, z, b(TRIM));
        }
        if p.tw.abs() < 2.2 {
            put(g, x, 69, z, b(PILASTER));
        }
        let triangular = p.k % 2 == 0;
        if (triangular && p.tw.abs() < 1.5) || (!triangular && p.tw.abs() < 2.2) {
            put(g, x, 70, z, b(PILASTER));
        }
        if triangular && p.tw.abs() < 0.7 {
            put(g, x, 71, z, b(PILASTER));
        }
    }
    // Piers between the windows, each with a pair of columns in front.
    if (DRUM_OUT..22.6).contains(&r) && p.tp.abs() <= 1.5 {
        fill_h(g, x, z, (DRUM_Y0, 74), b(BED));
    }
    if (DRUM_OUT..23.9).contains(&r) && p.tp.abs() <= 1.6 {
        fill_h(g, x, z, (DRUM_Y0, DRUM_Y0 + 1), b(TRIM));
    }
    if (22.5..23.9).contains(&r) && (0.5..1.6).contains(&p.tp.abs()) {
        fill_h(g, x, z, (DRUM_Y0 + 2, 71), b(PILASTER));
        fill_h(g, x, z, (72, 74), b(CAPITAL));
    }
    // Entablature and the cornice ring above the drum.
    if (DRUM_OUT..23.9).contains(&r) {
        fill_h(g, x, z, (75, 76), b(PILASTER));
        put(g, x, 77, z, b(TRIM));
    }
    if (23.9..24.6).contains(&r) {
        put(g, x, 77, z, hung(BED_STAIR, p.inward));
    }
}

/// Height (m above the floor) of the outer lead surface at radius `r`: a half ellipse of revolution.
fn outer_h(r: f64) -> f64 {
    if r >= DRUM_OUT {
        SPRING as f64
    } else {
        SPRING as f64 + DOME_H * (1.0 - (r / DRUM_OUT).powi(2)).sqrt()
    }
}

/// Outer lead shell as a profile of revolution (full blocks, a slab for the top half block), 16 light stone
/// ribs flush with it, and the inner shell inside it.
fn shells(g: &mut Grid, x: i32, z: i32, p: &Polar) {
    let r = p.r;
    for h in INNER_SPRING..LANTERN_Y0 {
        let hc = h as f64 + 0.5;
        if r > 3.0 {
            let ei =
                ((r / INNER_R).powi(2) + ((hc - INNER_SPRING as f64) / INNER_H).powi(2)).sqrt();
            if (0.945..=1.0).contains(&ei) {
                put(g, x, h, z, b(BED));
            }
        }
    }
    if r >= DRUM_OUT {
        return;
    }
    let (dx, dz) = ((x - DOME_X) as f64, (z - DOME_Z) as f64);
    let hh = outer_h(r).min(LANTERN_Y0 as f64);
    let ht = hh.floor() as i32;
    // Fill down to the lowest neighbour so steep flanks stay closed.
    let lo = Dir::ALL
        .iter()
        .map(|d| {
            let (sx, sz) = d.step();
            outer_h((dx + sx as f64).hypot(dz + sz as f64)).floor() as i32
        })
        .min()
        .unwrap_or(SPRING)
        .min(ht)
        .saturating_sub(1)
        .max(SPRING);
    let rib = p.tp.abs() < 0.7 && r > 5.5;
    for h in lo..ht {
        put(g, x, h, z, b(if rib { BED } else { LEAD }));
    }
    if hh - ht as f64 >= 0.5 {
        put(
            g,
            x,
            ht,
            z,
            Part::Slab(if rib { CUT_SANDSTONE_SLAB } else { LEAD_SLAB }, false),
        );
    }
}

/// Lantern on the crown: plinth, 16 columns with windows between, entablature, cupola.
fn lantern(g: &mut Grid, x: i32, z: i32, p: &Polar) {
    let (r, y) = (p.r, LANTERN_Y0);
    if r < 6.3 {
        put(g, x, y, z, b(PILASTER));
    }
    if (4.5..6.3).contains(&r) {
        put(g, x, y + 1, z, b(TRIM));
    }
    if (4.6..5.7).contains(&r) {
        let part = if p.tw.abs() < 0.6 {
            b(PILASTER)
        } else {
            b(GLASS)
        };
        fill_h(g, x, z, (y + 2, y + 9), part);
    }
    if (4.2..6.3).contains(&r) {
        put(g, x, y + 10, z, b(TRIM));
    }
    if r < 6.0 {
        put(g, x, y + 11, z, b(PILASTER));
    }
    // Cupola: a dome 5.4 m across the base and 5.5 m high.
    for h in y + 12..y + 17 {
        let e = ((r / 5.4).powi(2) + ((h as f64 + 0.5 - (y + 12) as f64) / 5.5).powi(2)).sqrt();
        if e <= 1.0 {
            put(g, x, h, z, b(LEAD));
        }
    }
}

/// Gilt ball and cross at the top; the cross tops out 136.6 m over the square.
fn cross(g: &mut Grid) {
    let y = LANTERN_Y0 + 17;
    for dx in -1..=1i32 {
        for dz in -1..=1i32 {
            let plus = dx == 0 || dz == 0;
            put(g, DOME_X + dx, y + 1, DOME_Z + dz, b(GOLD_BLOCK));
            if plus {
                put(g, DOME_X + dx, y, DOME_Z + dz, b(GOLD_BLOCK));
                put(g, DOME_X + dx, y + 2, DOME_Z + dz, b(GOLD_BLOCK));
            }
        }
    }
    fill_h(g, DOME_X, DOME_Z, (y + 3, y + 6), b(GOLD_BLOCK));
    for dz in [-1, 1] {
        put(g, DOME_X, y + 5, DOME_Z + dz, b(GOLD_BLOCK));
    }
}

/// One of the four small Vignola domes: drum, eight windows, shell, lantern, ball and cross.
fn small_dome(g: &mut Grid, cx: i32, cz: i32) {
    let base = TOP + 1;
    for x in cx - 8..=cx + 8 {
        for z in cz - 8..=cz + 8 {
            let (dx, dz) = ((x - cx) as f64, (z - cz) as f64);
            let r = dx.hypot(dz);
            let a = dz.atan2(dx).rem_euclid(PI / 4.0);
            let off = if a < PI / 8.0 { a } else { a - PI / 4.0 };
            let tw = r * off.sin();
            if (4.3..6.6).contains(&r) {
                fill_h(g, x, z, (base, base + 1), b(TRIM));
            }
            if (4.3..5.5).contains(&r) {
                for h in base + 2..base + 9 {
                    let window = tw.abs() < 0.8 && (base + 3..=base + 6).contains(&h);
                    put(g, x, h, z, b(if window { GLASS } else { BED }));
                }
            }
            if (4.3..6.2).contains(&r) {
                put(g, x, base + 9, z, b(PILASTER));
            }
            // Shell: ellipsoid 5.4 m across the base, 8 m high, with eight ribs.
            for h in base + 10..base + 19 {
                let e = ((r / 5.4).powi(2) + ((h as f64 + 0.5 - (base + 10) as f64) / 8.0).powi(2))
                    .sqrt();
                if (0.8..=1.0).contains(&e) {
                    let rib = (a - PI / 8.0).abs() * r < 0.6 && r > 1.5 && e > 0.9;
                    put(g, x, h, z, b(if rib { PILASTER } else { LEAD }));
                }
            }
        }
    }
    let y = base + 18;
    for dx in -1..=1i32 {
        for dz in -1..=1i32 {
            if dx != 0 || dz != 0 {
                let part = if dx != 0 && dz != 0 {
                    b(PILASTER)
                } else {
                    b(GLASS)
                };
                fill_h(g, cx + dx, cz + dz, (y, y + 2), part);
            }
            put(g, cx + dx, y + 3, cz + dz, b(TRIM));
        }
    }
    fill_h(g, cx, cz, (y, y + 2), b(PILASTER));
    fill_h(g, cx, cz, (y + 4, y + 6), b(GOLD_BLOCK));
    put(g, cx - 1, y + 5, cz, b(GOLD_BLOCK));
    put(g, cx + 1, y + 5, cz, b(GOLD_BLOCK));
}
