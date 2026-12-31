//! United States Capitol (Washington, D.C., Q54109) at one block per metre, x east, y up, z south.
//!
//! The plan is rasterised from the mapped outline (OSM way 66418809, 229 x 108 m, axis-aligned to
//! north) and its building parts: the Senate (north) and House (south) wings with hipped copper
//! roofs, the two hyphens and the central block (all 21.2 m), the three 8 m east porticoes, the
//! east pediment, and the rotunda. The cast-iron dome is built from the OSM parts' heights: base
//! 27 m, 36-column peristyle to 39.3 m, upper tier to 49.4 m, attic to 51.8 m, shell to 67.3 m,
//! tholos to 76.2 m, Statue of Freedom to 87.6 m. Walls are hollow shells (floor, 2 m wall, roof).

use super::kit::*;
// In order: where two parts write one block the last stays, so it must be the same each run.
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;

/// Point on the ground the model anchor is pinned to: the Statue of Freedom (way 507832690).
pub const LAT: f64 = 38.889_804_8;
pub const LON: f64 = -77.009_071_6;
/// Building parts of the landmark (they carry no `wikidata=Q54109`), replaced by the model.
/// The 1 m west terrace (way 904789847) is left to the generator.
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 311_181_726),
    ("way", 311_181_727),
    ("way", 507_459_309),
    ("way", 507_459_310),
    ("way", 507_459_311),
    ("way", 507_459_312),
    ("way", 507_459_313),
    ("way", 507_459_314),
    ("way", 507_459_315),
    ("way", 507_459_316),
    ("way", 507_459_318),
    ("way", 507_459_319),
    ("way", 507_459_320),
    ("way", 507_459_321),
    ("way", 507_459_322),
    ("way", 507_459_324),
    ("way", 507_832_690),
    ("way", 507_842_343),
    ("way", 657_315_658),
    ("way", 1_301_380_219),
    ("way", 1_301_380_220),
    ("way", 1_301_380_221),
];
/// Model XZ that lands on (`LAT`, `LON`): the dome axis (centre of cell `DX`, `DZ`).
pub const ANCHOR_X: f64 = 46.5;
pub const ANCHOR_Z: f64 = 118.5;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 2;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides. Small: the
/// parts are listed in `OSM_IDS`, and the west terrace (centroid 21 m west) must survive.
pub const SUPPRESS_HALF_X: f64 = 12.0;
pub const SUPPRESS_HALF_Z: f64 = 12.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 134;
pub const HEIGHT: i32 = 88;

const G: i32 = GROUND_Y;

/// Cell under the dome's axis.
const DX: i32 = 46;
const DZ: i32 = 118;

// Palette: white-painted stone and the weathered copper roofs.
const WALL: Block = SMOOTH_QUARTZ;
const BAND: Block = QUARTZ_BRICKS;
const TRIM: Block = CALCITE;
const SHAFT: Block = QUARTZ_PILLAR;
const CAPITAL: Block = CHISELED_QUARTZ_BLOCK;
const STEP: Block = QUARTZ_STAIRS;
const ROOF: Block = WAXED_OXIDIZED_COPPER;
const RAIL: Block = DIORITE_WALL;
const WINDOW: Block = TINTED_GLASS;
const BRONZE: Block = GOLD_BLOCK;

// Layers above ground (the block at layer h spans h to h+1 m).
/// Roof layer of the wings, hyphens and central block (21.2 m).
const TOP: i32 = 21;
const BASE_TOP: i32 = 5;
/// Last layer of the rotunda base (27 m), peristyle cornice (39.3 m), upper tier (49.4 m), attic (51.8 m).
const OCT_TOP: i32 = 26;
const COL0: i32 = 27;
const COL1: i32 = 34;
const CAP_Y: i32 = 35;
const ENT0: i32 = 36;
const ENT1: i32 = 37;
const CORN: i32 = 38;
const UP0: i32 = 39;
const UP_CAP: i32 = 46;
const UP_ENT: i32 = 47;
const UP_CORN: i32 = 48;
const ATTIC0: i32 = 49;
/// First layer of the dome shell (51.8 m); the neck is straight to `CURVE0`, then it curves to 67.3 m.
const DOME0: i32 = 52;
const CURVE0: i32 = 55;
const SHELL_R: f64 = 13.4;
const SHELL_H: f64 = 12.0;
const SHELL_IN_R: f64 = 12.1;
const SHELL_IN_H: f64 = 11.0;
const SHELL_N: f64 = 2.2;
const SECT: f64 = 2.0 * PI / 36.0;
/// Tholos plinth (65.3 m), lantern base (67.3), lantern (70.2), entablature (74.8), globe (76.2), statue.
const PLINTH: i32 = 65;
const LANT0: i32 = 67;
const LANT_COL: i32 = 70;
const LANT_ENT: i32 = 74;
const GLOBE: i32 = 76;
const STATUE: i32 = 81;

/// Mapped outline of way 66418809, metres east / south of the dome axis.
const OUTLINE: &[(f64, f64)] = &[
    (20.3, -112.3),
    (31.4, -112.3),
    (36.5, -112.2),
    (38.3, -112.2),
    (38.3, -111.4),
    (40.8, -111.4),
    (40.8, -102.0),
    (42.5, -102.0),
    (44.1, -102.0),
    (45.2, -102.0),
    (46.6, -102.0),
    (47.7, -102.0),
    (48.8, -102.0),
    (52.9, -102.0),
    (53.0, -105.5),
    (58.3, -105.5),
    (64.4, -105.5),
    (64.2, -90.2),
    (64.3, -74.9),
    (58.4, -74.9),
    (53.0, -75.0),
    (53.0, -78.4),
    (48.9, -78.4),
    (47.7, -78.4),
    (46.4, -78.4),
    (44.9, -78.4),
    (44.0, -78.5),
    (43.1, -78.4),
    (40.9, -78.4),
    (41.0, -68.8),
    (37.6, -68.8),
    (37.6, -68.3),
    (36.5, -68.3),
    (23.7, -68.3),
    (23.7, -61.5),
    (23.7, -54.2),
    (29.7, -54.1),
    (29.7, -53.0),
    (30.5, -53.0),
    (30.5, -51.6),
    (30.5, -42.8),
    (30.5, -37.3),
    (30.4, -28.1),
    (30.4, -26.0),
    (34.1, -26.0),
    (34.1, -12.6),
    (37.1, -12.6),
    (40.0, -12.5),
    (42.3, -12.5),
    (47.5, -12.5),
    (47.5, -11.4),
    (52.1, -11.4),
    (52.3, -0.5),
    (52.4, 9.8),
    (47.6, 9.9),
    (47.7, 11.2),
    (42.0, 11.1),
    (40.0, 11.2),
    (37.0, 11.2),
    (33.7, 11.1),
    (33.7, 25.0),
    (29.8, 25.0),
    (29.8, 27.7),
    (29.8, 36.5),
    (29.8, 41.9),
    (29.7, 51.2),
    (29.7, 52.8),
    (23.6, 52.7),
    (23.6, 59.8),
    (23.6, 66.7),
    (37.4, 66.7),
    (37.4, 67.0),
    (40.9, 67.0),
    (40.9, 76.4),
    (43.6, 76.4),
    (44.4, 76.4),
    (44.9, 76.4),
    (46.3, 76.4),
    (47.7, 76.3),
    (48.7, 76.3),
    (52.9, 76.3),
    (53.0, 73.2),
    (58.4, 73.2),
    (64.4, 73.1),
    (64.4, 88.1),
    (64.3, 103.5),
    (58.2, 103.4),
    (52.4, 103.4),
    (52.4, 99.2),
    (48.7, 99.3),
    (47.8, 99.3),
    (46.3, 99.3),
    (45.0, 99.3),
    (44.0, 99.3),
    (42.3, 99.3),
    (40.7, 99.7),
    (40.7, 105.3),
    (40.6, 110.2),
    (38.0, 110.2),
    (36.1, 110.2),
    (34.3, 110.1),
    (19.1, 110.1),
    (19.1, 113.8),
    (0.7, 113.7),
    (-17.6, 113.7),
    (-17.6, 110.6),
    (-36.0, 110.5),
    (-35.9, 105.3),
    (-39.2, 105.3),
    (-39.2, 95.0),
    (-39.2, 88.5),
    (-39.0, 72.2),
    (-36.0, 72.3),
    (-36.0, 66.4),
    (-7.5, 66.5),
    (-7.5, 60.1),
    (-7.4, 52.8),
    (-17.8, 52.8),
    (-17.7, 39.4),
    (-17.7, 37.5),
    (-17.7, 26.2),
    (-39.7, 26.1),
    (-39.6, 16.0),
    (-43.5, 15.9),
    (-43.5, 1.2),
    (-43.5, -0.6),
    (-43.5, -1.2),
    (-43.4, -3.3),
    (-43.4, -17.0),
    (-40.0, -17.0),
    (-40.0, -27.3),
    (-17.9, -27.2),
    (-17.8, -42.4),
    (-17.8, -53.9),
    (-7.3, -53.8),
    (-7.2, -61.0),
    (-7.2, -68.5),
    (-36.0, -68.6),
    (-35.9, -73.0),
    (-39.4, -73.1),
    (-39.2, -106.4),
    (-36.1, -106.4),
    (-36.0, -112.2),
    (-18.2, -112.1),
    (-18.1, -115.5),
    (0.3, -115.4),
    (20.3, -115.4),
];

/// Senate wing (way 311181727), metres east / south of the dome axis.
const WING_N: &[(f64, f64)] = &[
    (-7.2, -68.5),
    (23.7, -68.3),
    (36.5, -68.3),
    (37.6, -68.3),
    (37.6, -68.8),
    (41.0, -68.8),
    (40.9, -78.4),
    (43.1, -78.4),
    (44.0, -78.5),
    (44.0, -80.3),
    (44.0, -82.1),
    (44.0, -87.6),
    (44.1, -90.2),
    (44.1, -98.0),
    (44.1, -100.1),
    (44.1, -102.0),
    (42.5, -102.0),
    (40.8, -102.0),
    (40.8, -107.1),
    (40.8, -111.4),
    (38.3, -111.4),
    (38.3, -112.2),
    (36.5, -112.2),
    (31.4, -112.3),
    (20.3, -112.3),
    (20.3, -115.4),
    (0.3, -115.4),
    (-18.1, -115.5),
    (-18.2, -112.1),
    (-36.0, -112.2),
    (-36.1, -106.4),
    (-39.2, -106.4),
    (-39.4, -73.1),
    (-35.9, -73.0),
    (-36.0, -68.6),
];

/// House wing (way 311181726), metres east / south of the dome axis.
const WING_S: &[(f64, f64)] = &[
    (23.6, 66.7),
    (-7.5, 66.5),
    (-36.0, 66.4),
    (-36.0, 72.3),
    (-39.0, 72.2),
    (-39.2, 88.5),
    (-39.2, 95.0),
    (-39.2, 105.3),
    (-35.9, 105.3),
    (-36.0, 110.5),
    (-17.6, 110.6),
    (-17.6, 113.7),
    (0.7, 113.7),
    (19.1, 113.8),
    (19.1, 110.1),
    (34.3, 110.1),
    (36.1, 110.2),
    (38.0, 110.2),
    (40.6, 110.2),
    (40.7, 105.3),
    (40.7, 99.7),
    (42.3, 99.3),
    (44.0, 99.3),
    (44.1, 97.0),
    (44.1, 94.8),
    (44.1, 89.4),
    (44.2, 87.9),
    (44.3, 80.2),
    (44.3, 78.2),
    (44.4, 76.4),
    (43.6, 76.4),
    (40.9, 76.4),
    (40.9, 67.0),
    (37.4, 67.0),
    (37.4, 66.7),
];

/// 21.2 m base: central block and hyphens (way 657315658), metres east / south of the dome axis.
const BASE: &[(f64, f64)] = &[
    (-7.5, 66.5),
    (23.6, 66.7),
    (23.6, 59.8),
    (23.6, 52.7),
    (29.7, 52.8),
    (29.7, 51.2),
    (29.8, 41.9),
    (29.8, 36.5),
    (29.8, 27.7),
    (29.8, 25.0),
    (33.7, 25.0),
    (33.7, 11.1),
    (37.0, 11.2),
    (37.0, 8.9),
    (37.0, 6.9),
    (37.0, -0.6),
    (37.1, -10.6),
    (37.1, -12.6),
    (34.1, -12.6),
    (34.1, -26.0),
    (30.4, -26.0),
    (30.4, -28.1),
    (30.5, -37.3),
    (30.5, -42.8),
    (30.5, -51.6),
    (30.5, -53.0),
    (29.7, -53.0),
    (29.7, -54.1),
    (23.7, -54.2),
    (23.7, -61.5),
    (23.7, -68.3),
    (-7.2, -68.5),
    (-7.2, -61.0),
    (-7.3, -53.8),
    (-17.8, -53.9),
    (-17.8, -42.4),
    (-17.9, -27.2),
    (-40.0, -27.3),
    (-40.0, -17.0),
    (-43.4, -17.0),
    (-43.4, -3.3),
    (-43.5, -1.2),
    (-43.5, -0.6),
    (-43.5, 1.2),
    (-43.5, 15.9),
    (-39.6, 16.0),
    (-39.7, 26.1),
    (-17.7, 26.2),
    (-17.7, 37.5),
    (-17.7, 39.4),
    (-17.8, 52.8),
    (-7.4, 52.8),
    (-7.5, 60.1),
];

/// East pediment over the central block (way 507459309), metres east / south of the dome axis.
const GABLE: &[(f64, f64)] = &[
    (37.0, 11.2),
    (33.7, 11.1),
    (21.1, 10.9),
    (21.1, -12.7),
    (34.1, -12.6),
    (37.1, -12.6),
    (37.1, -10.6),
    (37.1, -8.7),
    (37.0, -0.6),
    (37.0, 6.9),
    (37.0, 8.9),
];

/// Rotunda base, 21.2 to 27 m (way 507459324), metres east / south of the dome axis.
const OCT: &[(f64, f64)] = &[
    (18.9, 10.9),
    (21.1, 10.9),
    (21.1, -12.7),
    (18.0, -12.7),
    (12.5, -18.5),
    (12.5, -21.5),
    (-12.0, -21.6),
    (-12.0, -18.5),
    (-17.8, -12.9),
    (-20.7, -12.9),
    (-20.8, 11.5),
    (-18.6, 11.6),
    (-12.1, 18.3),
    (-12.1, 20.3),
    (12.3, 20.4),
    (12.3, 17.7),
];

fn inside(poly: &[(f64, f64)], x: f64, z: f64) -> bool {
    let mut res = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let ((x1, z1), (x2, z2)) = (poly[j], poly[i]);
        if (z1 > z) != (z2 > z) && x < (x2 - x1) * (z - z1) / (z2 - z1) + x1 {
            res = !res;
        }
        j = i;
    }
    res
}

/// Cells of the plan, by what stands on them.
struct Plan {
    /// Roof layer of every wall-built cell (wings, hyphens, central block).
    tops: BTreeMap<(i32, i32), i32>,
    wing: BTreeSet<(i32, i32)>,
    /// Cells of the three east porticoes.
    porch: BTreeSet<(i32, i32)>,
}

fn plan() -> Plan {
    let mut p = Plan {
        tops: BTreeMap::new(),
        wing: BTreeSet::new(),
        porch: BTreeSet::new(),
    };
    for x in DX - 46..=DX + 66 {
        for z in DZ - 118..=DZ + 116 {
            let (fx, fz) = ((x - DX) as f64, (z - DZ) as f64);
            if !inside(OUTLINE, fx, fz) {
                continue;
            }
            if inside(WING_N, fx, fz) || inside(WING_S, fx, fz) {
                p.wing.insert((x, z));
            } else if !inside(BASE, fx, fz) {
                p.porch.insert((x, z));
                continue;
            }
            p.tops.insert((x, z), TOP);
        }
    }
    p
}

fn put(g: &mut Grid, x: i32, h: i32, z: i32, part: Part) {
    g.set(x, G + h, z, part);
}

fn fill_h(g: &mut Grid, x: i32, z: i32, h: (i32, i32), part: Part) {
    for hh in h.0..=h.1 {
        put(g, x, hh, z, part);
    }
}

fn free(g: &Grid, x: i32, h: i32, z: i32) -> bool {
    g.get(x, G + h, z).is_none()
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    let plan = plan();
    body(&mut g, &plan);
    stylobate(&mut g);
    pediment(&mut g);
    for (cx, cz, r, lr) in [(0.5, -39.35, 10.65, 3.05), (-0.85, 38.15, 11.65, 3.05)] {
        saucer_dome(&mut g, cx, cz, r, lr);
    }
    porticoes(&mut g, &plan);
    dome(&mut g);
    finish(&g)
}

fn top_at(tops: &BTreeMap<(i32, i32), i32>, x: i32, z: i32) -> i32 {
    tops.get(&(x, z)).copied().unwrap_or(-1)
}

/// Cells in a straight line from (x, z) toward `d` that stay in the set, up to 12.
fn run(set: &BTreeSet<(i32, i32)>, x: i32, z: i32, d: Dir) -> i32 {
    let (dx, dz) = d.step();
    (1..=12)
        .take_while(|&n| set.contains(&(x + dx * n, z + dz * n)))
        .count() as i32
}

/// Hollow shells of every part: floor, two-block walls with the facade relief, roofs, parapet.
fn body(g: &mut Grid, plan: &Plan) {
    let tops = &plan.tops;
    let mut overhang = Vec::new();
    for (&(x, z), &top) in tops {
        fill_h(g, x, z, (-2, -1), b(STONE_BRICKS));
        put(g, x, 0, z, b(SMOOTH_STONE));
        for y in 1..top {
            let exposed = |d: Dir, n: i32| {
                let (dx, dz) = d.step();
                top_at(tops, x + dx * n, z + dz * n) < y
            };
            let out: Vec<Dir> = Dir::ALL
                .iter()
                .copied()
                .filter(|&d| exposed(d, 1))
                .collect();
            if !out.is_empty() {
                let along = if out.contains(&Dir::E) || out.contains(&Dir::W) {
                    z
                } else {
                    x
                };
                put(g, x, y, z, facade(y, top, along, out.len() > 1));
            } else if Dir::ALL.iter().any(|&d| exposed(d, 2)) {
                put(g, x, y, z, b(WALL));
            }
        }
        // Copper roof; the wings are hipped: three metres of rise toward the middle.
        let rise = if plan.wing.contains(&(x, z)) {
            let d = Dir::ALL
                .iter()
                .map(|&d| run(&plan.wing, x, z, d))
                .min()
                .unwrap_or(0)
                + 1;
            ((d - 1) / 5).min(1)
        } else {
            0
        };
        // Low flat patinated roof, one tone; the lift is solid down to the wall top.
        fill_h(g, x, z, (top, top + rise), b(ROOF));
        let rim = Dir::ALL.iter().any(|d| {
            let (dx, dz) = d.step();
            top_at(tops, x + dx, z + dz) < top
        });
        if rim {
            put(g, x, top, z, b(BAND));
            put(g, x, top + 1, z, Part::Joined(RAIL));
        }
        // Cornice: an upside-down stair on the outside of every exposed wall at the frieze line.
        for d in Dir::ALL {
            let (dx, dz) = d.step();
            if top_at(tops, x + dx, z + dz) < top - 1 {
                overhang.push((x + dx, top - 1, z + dz, d));
            }
        }
    }
    for (x, y, z, out) in overhang {
        if free(g, x, y, z) {
            // The stair's tall back faces the wall, which is opposite the outward direction.
            put(g, x, y, z, hung(STEP, out.back()));
        }
    }
}

/// One exposed wall cell: rusticated base, pilasters, two rows of tall windows, frieze.
fn facade(y: i32, top: i32, along: i32, corner: bool) -> Part {
    let m = along.rem_euclid(6);
    let pilaster = m == 0 || corner;
    let window = (2..=3).contains(&m);
    let row2_top = top - 3;
    if y <= BASE_TOP {
        // Rusticated base with small basement windows.
        if window && (2..=3).contains(&y) {
            return b(WINDOW);
        }
        return b(if y % 2 == 0 { BAND } else { WALL });
    }
    if y == BASE_TOP + 1 || y == 14 {
        return b(BAND);
    }
    if y >= top - 2 {
        return b(if y == top - 2 { BAND } else { TRIM });
    }
    if pilaster {
        return b(if y == top - 3 { CAPITAL } else { SHAFT });
    }
    if window && ((8..=13).contains(&y) || (16..=row2_top).contains(&y)) {
        return b(WINDOW);
    }
    // Lintels over the first-floor windows.
    if (1..=4).contains(&m) && y == 15 {
        return b(TRIM);
    }
    b(WALL)
}

/// Rotunda base (27 m): two-block walls from the roof up, a deck round the drum, balustrade.
fn stylobate(g: &mut Grid) {
    for x in DX - 24..=DX + 24 {
        for z in DZ - 24..=DZ + 24 {
            let (fx, fz) = ((x - DX) as f64, (z - DZ) as f64);
            if !inside(OCT, fx, fz) {
                continue;
            }
            let depth = |n: f64| {
                [(n, 0.0), (-n, 0.0), (0.0, n), (0.0, -n)]
                    .iter()
                    .any(|&(a, c)| !inside(OCT, fx + a, fz + c))
            };
            let r = fx.hypot(fz);
            if r < 13.2 {
                g.clear(x, G + TOP, z);
                continue;
            }
            if depth(2.0) {
                for y in TOP + 1..OCT_TOP {
                    put(g, x, y, z, b(if y == TOP + 1 { BAND } else { WALL }));
                }
                put(g, x, OCT_TOP, z, b(TRIM));
                if depth(1.0) {
                    put(g, x, OCT_TOP + 1, z, Part::Joined(RAIL));
                }
            } else {
                put(g, x, OCT_TOP, z, b(WALL));
            }
        }
    }
}

/// Pediment on the east front of the central block (way 507459309): a 3.8 m gable, ridge east-west.
fn pediment(g: &mut Grid) {
    let (zc, half) = (-0.75, 12.0);
    for x in DX + 20..=DX + 37 {
        for z in DZ - 14..=DZ + 12 {
            let (fx, fz) = ((x - DX) as f64, (z - DZ) as f64);
            if !inside(GABLE, fx, fz) {
                continue;
            }
            let h = (3.8 * (1.0 - (fz - zc).abs() / half)).max(0.0);
            let top = TOP + h.floor() as i32;
            for y in TOP..TOP + 5 {
                g.clear(x, G + y, z);
            }
            put(g, x, top, z, b(ROOF));
            // Tympanum: solid triangle on the east face, raking cornice on its edge.
            if !inside(GABLE, fx + 1.0, fz) {
                fill_h(g, x, z, (TOP, top - 1), b(TRIM));
                put(g, x, top, z, b(BAND));
            } else if !inside(GABLE, fx, fz - 1.0) || !inside(GABLE, fx, fz + 1.0) {
                put(g, x, top, z, b(BAND));
            }
        }
    }
}

/// Low copper saucer dome over a hyphen (pyramidal part, 21.2 to 25 m) with its 27 m lantern.
fn saucer_dome(g: &mut Grid, cx: f64, cz: f64, rad: f64, lantern: f64) {
    for x in DX - 14..=DX + 14 {
        for z in DZ - 52..=DZ + 52 {
            let r = ((x - DX) as f64 - cx).hypot((z - DZ) as f64 - cz);
            if r > rad {
                continue;
            }
            if r > rad - 1.0 {
                put(g, x, TOP, z, b(BAND));
            }
            for h in 0..3 {
                let e = ((r / (rad - 0.5)).powi(2) + ((h as f64 + 0.5) / 3.4).powi(2)).sqrt();
                if e <= 1.0 {
                    put(g, x, TOP + 1 + h, z, b(ROOF));
                }
            }
            if r <= lantern {
                // Glazed lantern drum over the crown.
                let win = r > 1.6
                    && (((z - DZ) as f64 - cz).atan2((x - DX) as f64 - cx) / (PI / 4.0))
                        .rem_euclid(1.0)
                        > 0.3;
                put(g, x, TOP + 3, z, b(if r > 1.6 { WALL } else { ROOF }));
                if r > 1.6 {
                    put(g, x, TOP + 4, z, b(if win { WINDOW } else { WALL }));
                }
                put(g, x, TOP + 5, z, b(ROOF));
            }
        }
    }
}

/// The three east porticoes (ways 1301380219/20/21): podium with a step ring, rows of columns, an
/// entablature slab over the whole porch and a solid triangular pediment on the east face.
fn porticoes(g: &mut Grid, plan: &Plan) {
    // (z range relative to the dome axis, column height, pediment height, rows of columns)
    for (zlo, zhi, col_h, ped_h) in [(-110, -60, 12, 5), (-30, 30, 15, 7), (60, 110, 12, 5)] {
        let cells: Vec<(i32, i32)> = plan
            .porch
            .iter()
            .copied()
            .filter(|&(x, z)| (zlo..zhi).contains(&(z - DZ)) && x - DX > 36)
            .collect();
        if cells.is_empty() {
            continue;
        }
        let set: BTreeSet<(i32, i32)> = cells.iter().copied().collect();
        let (x0, x1) = (
            cells.iter().map(|c| c.0).min().unwrap(),
            cells.iter().map(|c| c.0).max().unwrap(),
        );
        let (z0, z1) = (
            cells.iter().map(|c| c.1).min().unwrap(),
            cells.iter().map(|c| c.1).max().unwrap(),
        );
        let cap = 2 + col_h;
        for &(x, z) in &cells {
            let open: Vec<Dir> = Dir::ALL
                .iter()
                .copied()
                .filter(|d| {
                    let (dx, dz) = d.step();
                    !set.contains(&(x + dx, z + dz)) && !plan.tops.contains_key(&(x + dx, z + dz))
                })
                .collect();
            fill_h(g, x, z, (-2, -1), b(STONE_BRICKS));
            put(g, x, 0, z, b(BAND));
            put(
                g,
                x,
                1,
                z,
                match open.first() {
                    Some(&d) => stair(STEP, d.back()),
                    None => b(WALL),
                },
            );
        }
        // Columns: front row and inner rows every six cells, spaced about three apart.
        let xs: Vec<i32> = (0..)
            .map(|k| x1 - 1 - 6 * k)
            .take_while(|&x| x > x0 + 2)
            .collect();
        let n = ((z1 - z0 - 2) as f64 / 3.0).ceil() as i32;
        let mut cols: BTreeSet<(i32, i32)> = BTreeSet::new();
        for &x in &xs {
            for i in 0..=n {
                let z = z0 + 1 + ((z1 - z0 - 2) as f64 * i as f64 / n as f64).round() as i32;
                if set.contains(&(x, z)) {
                    cols.insert((x, z));
                }
            }
        }
        for &(x, z) in &cols {
            put(g, x, 2, z, b(BAND));
            fill_h(g, x, z, (3, cap - 1), b(SHAFT));
            put(g, x, cap, z, b(CAPITAL));
        }
        // Entablature over the whole porch (architrave, frieze) tied to the wall behind.
        for &(x, z) in &cells {
            put(g, x, cap + 1, z, b(BAND));
            put(g, x, cap + 2, z, b(WALL));
        }
        // Solid pediment, raking cornice stepped in slabs.
        let (zc, half) = ((z0 + z1) as f64 / 2.0, (z1 - z0) as f64 / 2.0 + 0.5);
        for &(x, z) in &cells {
            let h = ped_h as f64 * (1.0 - (z as f64 - zc).abs() / half);
            let full = h.floor() as i32;
            let frame = x >= x1 - 1;
            for y in 0..full {
                put(g, x, cap + 3 + y, z, b(if frame { WALL } else { TRIM }));
            }
            if h - full as f64 >= 0.5 {
                put(g, x, cap + 3 + full, z, Part::Slab(WALL, false));
            }
        }
    }
}

// ---- dome ----

/// Distance and angle bookkeeping for the 36 sectors around the dome.
struct Polar {
    r: f64,
    /// Arc length to the nearest column / rib line (sector centres).
    tc: f64,
    /// Arc length to the nearest window line (halfway between).
    tw: f64,
}

fn polar(dx: i32, dz: i32) -> Polar {
    let r = (dx as f64).hypot(dz as f64);
    let s = (dz as f64).atan2(dx as f64) / SECT;
    let d = s - s.round();
    Polar {
        r,
        tc: d.abs() * SECT * r,
        tw: (0.5 - d.abs()) * SECT * r,
    }
}

fn dome(g: &mut Grid) {
    for x in DX - 21..=DX + 21 {
        for z in DZ - 21..=DZ + 21 {
            let p = polar(x - DX, z - DZ);
            if p.r > 20.5 {
                continue;
            }
            drum(g, x, z, &p);
            shell(g, x, z, &p);
        }
    }
    peristyle_columns(g);
    tholos(g);
    statue(g);
}

/// Core wall with windows, peristyle entablature and cornice, upper tier, attic.
fn drum(g: &mut Grid, x: i32, z: i32, p: &Polar) {
    let r = p.r;
    // Lower core wall behind the columns, 36 tall windows.
    if (13.2..15.6).contains(&r) {
        for y in COL0..=CORN {
            let win = p.tw < 0.65 && (COL0 + 2..COL1).contains(&y);
            put(g, x, y, z, b(if win { WINDOW } else { BAND }));
        }
    }
    // Entablature over the peristyle and its cornice, then the deck with a balustrade.
    if (13.2..19.0).contains(&r) {
        put(g, x, ENT0, z, b(BAND));
        put(g, x, ENT1, z, b(WALL));
    }
    if (13.2..18.2).contains(&r) {
        put(g, x, CORN, z, b(WALL));
    }
    if (18.2..19.4).contains(&r) {
        put(g, x, CORN, z, hung(STEP, inward(x, z)));
    }
    if (17.4..18.2).contains(&r) {
        put(g, x, UP0, z, Part::Joined(RAIL));
    }
    // Upper tier: wall with windows, 36 pilasters, capitals, entablature and cornice.
    if (12.6..14.4).contains(&r) {
        for y in UP0..UP_CAP {
            let win = p.tw < 0.6 && (UP0 + 2..UP_CAP - 1).contains(&y);
            put(g, x, y, z, b(if win { WINDOW } else { WALL }));
        }
    }
    if (14.4..16.0).contains(&r) && p.tc < 0.6 {
        fill_h(g, x, z, (UP0, UP_CAP - 1), b(SHAFT));
        put(g, x, UP_CAP, z, b(CAPITAL));
    }
    if (12.6..16.0).contains(&r) {
        put(g, x, UP_ENT, z, b(BAND));
    }
    if (12.6..15.4).contains(&r) {
        put(g, x, UP_CORN, z, b(WALL));
    }
    if (15.4..16.4).contains(&r) {
        put(g, x, UP_CORN, z, hung(STEP, inward(x, z)));
    }
    if (14.85..15.8).contains(&r) {
        put(g, x, ATTIC0, z, Part::Joined(RAIL));
    }
    // Attic ring under the shell (r 14.75 in the OSM part).
    if (12.6..14.75).contains(&r) {
        fill_h(g, x, z, (ATTIC0, DOME0 - 1), b(WALL));
    }
}

/// Axis direction pointing from a cell toward the dome axis, for stair backs.
fn inward(x: i32, z: i32) -> Dir {
    let (dx, dz) = (DX - x, DZ - z);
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

/// 36 columns of the peristyle on a ring.
fn peristyle_columns(g: &mut Grid) {
    for k in 0..36 {
        let a = k as f64 * SECT;
        let x = DX + (17.8 * a.cos()).round() as i32;
        let z = DZ + (17.8 * a.sin()).round() as i32;
        put(g, x, COL0, z, b(BAND));
        fill_h(g, x, z, (COL0 + 1, COL1), b(SHAFT));
        put(g, x, CAP_Y, z, b(CAPITAL));
    }
}

/// Whether the shell cell is plain wall (not a window) and may take the rib colour.
fn free_rib(g: &Grid, x: i32, h: i32, z: i32) -> bool {
    g.get(x, G + h, z) == Some(b(WALL))
}

/// Ribbed shell with two tiers of small windows: straight neck, then a steep curved dome.
fn shell(g: &mut Grid, x: i32, z: i32, p: &Polar) {
    let r = p.r;
    for h in DOME0..PLINTH + 2 {
        let (eo, ei) = if h < CURVE0 {
            let neck = if (SHELL_IN_R..SHELL_R).contains(&r) {
                1.0
            } else {
                2.0
            };
            (neck, 0.0)
        } else {
            let hc = (h - CURVE0) as f64 + 0.5;
            let o = (r / SHELL_R).powf(SHELL_N) + (hc / SHELL_H).powf(SHELL_N);
            let i = (r / SHELL_IN_R).powf(SHELL_N) + (hc / SHELL_IN_H).powf(SHELL_N);
            (o, i)
        };
        let in_shell = if h < CURVE0 {
            eo <= 1.0
        } else {
            eo <= 1.0 && ei > 1.0
        };
        if in_shell && (r > 5.4 || h < PLINTH) {
            put(g, x, h, z, b(WALL));
            let hc = h as f64 - CURVE0 as f64 + 0.5;
            for (lo, hi) in [(-2.5, -0.5), (1.5, 3.5), (6.0, 8.0)] {
                if p.tw < 0.55 && hc > lo && hc < hi {
                    put(g, x, h, z, b(WINDOW));
                }
            }
        }
        // 36 ribs: calcite bands up the shell between the windows.
        if in_shell && p.tc < 0.5 && r > 6.0 && h >= CURVE0 && free_rib(g, x, h, z) {
            let outer = (r / SHELL_R).powf(SHELL_N)
                + (((h - CURVE0) as f64 + 0.5) / SHELL_H).powf(SHELL_N)
                > 0.8;
            if outer {
                put(g, x, h, z, b(TRIM));
            }
        }
    }
    // Plinth of the tholos on the crown (65.3 m).
    if r < 5.4 {
        fill_h(g, x, z, (PLINTH, PLINTH + 1), b(BAND));
    }
}

/// Lantern: base, twelve columns round a glazed core, entablature and cornice (to 76.2 m).
fn tholos(g: &mut Grid) {
    let sector = 2.0 * PI / 12.0;
    for x in DX - 5..=DX + 5 {
        for z in DZ - 5..=DZ + 5 {
            let r = ((x - DX) as f64).hypot((z - DZ) as f64);
            let s = ((z - DZ) as f64).atan2((x - DX) as f64) / sector;
            let tw = (0.5 - (s - s.round()).abs()) * sector * r;
            if r < 3.7 {
                // Base (r 3.7), then the glazed core.
                fill_h(
                    g,
                    x,
                    z,
                    (LANT0, LANT_COL - 1),
                    b(if r > 3.0 { BAND } else { WALL }),
                );
                if r < 2.6 {
                    for y in LANT_COL..LANT_ENT {
                        put(g, x, y, z, b(if tw < 0.6 { WINDOW } else { WALL }));
                    }
                }
                put(g, x, LANT_ENT, z, b(BAND));
                put(g, x, LANT_ENT + 1, z, b(if r > 3.0 { TRIM } else { WALL }));
            }
        }
    }
    for k in 0..12 {
        let a = k as f64 * sector;
        let x = DX + (3.1 * a.cos()).round() as i32;
        let z = DZ + (3.1 * a.sin()).round() as i32;
        fill_h(g, x, z, (LANT_COL, LANT_ENT - 1), b(SHAFT));
    }
}

/// The bronze Statue of Freedom on its globe: robe, shield arm, head with the crested helmet.
fn statue(g: &mut Grid) {
    // Globe pedestal (way 507459314), r 1.5 narrowing upward.
    for (i, rad) in [1.6, 1.6, 1.6, 1.2, 0.8].iter().enumerate() {
        for dx in -1..=1i32 {
            for dz in -1..=1i32 {
                if (dx as f64).hypot(dz as f64) <= *rad {
                    put(g, DX + dx, GLOBE + i as i32, DZ + dz, b(BRONZE));
                }
            }
        }
    }
    // Robe, then torso with the shield arm, head, and the crested helmet.
    for dx in -1..=1 {
        for dz in -1..=1 {
            if dx == 0 || dz == 0 {
                put(g, DX + dx, STATUE, DZ + dz, b(BRONZE));
            }
        }
    }
    fill_h(g, DX, DZ, (STATUE, STATUE + 6), b(BRONZE));
    put(g, DX + 1, STATUE + 1, DZ, b(BRONZE));
    put(g, DX - 1, STATUE + 2, DZ, b(BRONZE));
    put(g, DX - 1, STATUE + 3, DZ, b(BRONZE));
    put(g, DX + 1, STATUE + 3, DZ, b(BRONZE));
}
