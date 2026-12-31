//! Catedrala Reintregirii / Coronation Cathedral (Alba Iulia, Q1257623) at one block per metre, x east, y up, z south.
//!
//! Neo-Byzantine (neo-Brancovenesc) Orthodox cathedral by Victor Stefanescu, built 1921-1922 for the coronation of
//! Ferdinand and Maria, inside the cloister of the Orthodox archdiocese. Plan: an inscribed Greek cross, entered
//! from the west through an open porch (platform, six front piers, arcades on all three sides), a narthex with a
//! small octagonal tower over each front corner, the crossing with the central dome on an octagonal drum, and a
//! semicircular apse to the east. White plaster walls with a socle, red-brick bands and quartz pilasters, grey
//! roofs, green onion domes, gilded crosses.
//!
//! The separate bell tower stands over the entrance gate of the enclosure (OSM way 24040825 and its parts, no
//! wikidata tag), 46 m west of the cathedral on the same axis: a gate block with a barrel-vaulted passage under a
//! green roof, a square shaft, a belfry stage, an open octagonal lantern on eight columns and a green dome with a cross.
//!
//! Sources: OSM way 24040912 (the cathedral outline, 40.6 x 18.8 m, axis 14.6 degrees east toward south) and its 29
//! building:part ways (porch columns and platform, narthex towers 28.5 m, nave and transept 16-20 m, central dome 30 m,
//! apse); OSM way 24040825 with 40 parts for the tower (plan 19.1 x 11 m, 41 m to the dome); en.wikipedia "Coronation
//! Cathedral, Alba Iulia" (bell tower 58 m, maximum height 40 m, three octagonal spires with eight windows each and
//! onion-dome roofs, inscribed Greek cross after the Targoviste princely church); ro.wikipedia "Catedrala Reintregirii
//! din Alba Iulia" (open porch with arcades, built 1921-1922). The OSM tower stops at 41 m; the model follows the 58 m
//! quoted by Wikipedia (the lantern and dome are lifted, the plan is the mapped one). The central dome is lifted
//! the same way to 40 m including the cross (OSM: 30 m to the dome apex).
//!
//! Built square (x along the axis: entrance at the porch steps, apse to +x), then turned by `kit::turn` onto the
//! outline's axis, 14.6 degrees east toward south: the entrance faces west-north-west to the gate tower.

use super::kit::*;

/// Point on the ground the model anchor is pinned to: centroid of the OSM outline (way 24040912).
pub const LAT: f64 = 46.0683533;
pub const LON: f64 = 23.5698119;
/// OSM elements the model replaces besides those tagged `wikidata=Q1257623`: the cathedral's building:part ways
/// and the bell tower with its parts.
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 1447898897),
    ("way", 1447904358),
    ("way", 1447898895),
    ("way", 1447903063),
    ("way", 1447898898),
    ("way", 1447904357),
    ("way", 1447903060),
    ("way", 1447903061),
    ("way", 1447904359),
    ("way", 1447903064),
    ("way", 1447903065),
    ("way", 1447903062),
    ("way", 1447932948),
    ("way", 1447904356),
    ("way", 1447982417),
    ("way", 1447981881),
    ("way", 1447998092),
    ("way", 1447903066),
    ("way", 1447998091),
    ("way", 1447981878),
    ("way", 1447981883),
    ("way", 1447932949),
    ("way", 1447898893),
    ("way", 1448150902),
    ("way", 1447949224),
    ("way", 1447947194),
    ("way", 1447998090),
    ("way", 1447949223),
    ("way", 1447898894),
    // bell tower
    ("way", 24040825),
    ("way", 1448051375),
    ("way", 1449885872),
    ("way", 1448051380),
    ("way", 1449885873),
    ("way", 1448051376),
    ("way", 1449977665),
    ("way", 1449977666),
    ("way", 1448150906),
    ("way", 1449977664),
    ("way", 1449977667),
    ("way", 1449977672),
    ("way", 1449891780),
    ("way", 1448051378),
    ("way", 1448051370),
    ("way", 1449891779),
    ("way", 1449977660),
    ("way", 1449977659),
    ("way", 1448150905),
    ("way", 1448194249),
    ("way", 1448051369),
    ("way", 1449602916),
    ("way", 1449977663),
    ("way", 1449977668),
    ("way", 1448051372),
    ("way", 1447986040),
    ("way", 1449977671),
    ("way", 1448051371),
    ("way", 1447986041),
    ("way", 1449977662),
    ("way", 1448051377),
    ("way", 1448150904),
    ("way", 1449977661),
    ("way", 1449977670),
    ("way", 1448051374),
    ("way", 1448150903),
    ("way", 1448051373),
    ("way", 1449885870),
    ("way", 1448051379),
    ("way", 1449885871),
];
/// Model XZ that lands on (`LAT`, `LON`); `build` checks it.
pub const ANCHOR_X: f64 = ANCH.0 as f64;
pub const ANCHOR_Z: f64 = ANCH.1 as f64;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = GY;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides (the cathedral only; the
/// tower's ways are listed in `OSM_IDS`).
pub const SUPPRESS_HALF_X: f64 = 24.0;
pub const SUPPRESS_HALF_Z: f64 = 14.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 86;
pub const HEIGHT: i32 = 58;

/// World cell of the pivot after the turn (checked in `build`).
const ANCH: (i32, i32) = (81, 30);
const GY: i32 = 2;
/// Clockwise turn (degrees, east toward south) of the square model onto the outline's axis.
const TURN_DEG: f64 = 14.6;
/// Cell (i, j) is at x = i + XO, z = j + ZO.
const XO: i32 = 58;
const ZO: i32 = 1;
/// Outline centroid in the square frame (corner coordinates).
const PIVOT: (f64, f64) = (22.85 + XO as f64, 9.23 + ZO as f64);

// Materials.
const WALL: Block = QUARTZ_BLOCK;
const PIL: Block = SMOOTH_QUARTZ;
const PIL_STAIRS: Block = SMOOTH_QUARTZ_STAIRS;
const SOCLE: Block = POLISHED_ANDESITE;
const BAND: Block = BRICK;
const WIN: Block = TINTED_GLASS;
const FOUND: Block = STONE_BRICKS;
const COLUMN: Block = QUARTZ_PILLAR;
const GREEN: Block = WAXED_OXIDIZED_COPPER;
const GREEN_SLAB: Block = WAXED_OXIDIZED_CUT_COPPER_SLAB;
const ROOF: Block = ANDESITE;
const ROOF_SLAB: Block = ANDESITE_SLAB;
/// Painted porch vault.
const VAULT: Block = LIGHT_BLUE_TERRACOTTA;
const GILT: Block = GOLD_BLOCK;

/// Apse circle centre (m along the axis, m across) and radius.
const APSE_C: (f64, f64) = (35.3, 9.4);
const APSE_R: f64 = 4.95;

/// Wall styles of a facade cell.
#[derive(Clone, Copy, PartialEq)]
enum K {
    Corner,
    Pilaster,
    Window,
    Plain,
}

/// Grid in building cells: i along the axis (entrance side at low i), j across, h layers above the ground layer.
struct M {
    g: Grid,
}

impl M {
    fn set(&mut self, i: i32, h: i32, j: i32, p: Part) {
        self.g.set(i + XO, GY + h, j + ZO, p);
    }

    fn fill(&mut self, i: (i32, i32), h: (i32, i32), j: (i32, i32), p: Part) {
        for ii in i.0..=i.1 {
            for hh in h.0..=h.1 {
                for jj in j.0..=j.1 {
                    self.set(ii, hh, jj, p);
                }
            }
        }
    }

    fn clear(&mut self, i: i32, h: i32, j: i32) {
        self.g.clear(i + XO, GY + h, j + ZO);
    }

    /// Roof column over a wall of top layer `w`: `hh` half blocks of rise (full blocks, then a bottom slab on odd
    /// rises). `end` fills the column with wall material, so a gable end closes as a triangle. Stair-free:
    /// it stays clean after the turn.
    fn roof_cell(&mut self, i: i32, j: i32, w: i32, hh: i32, end: bool, green: bool) {
        let (full, slab) = if green {
            (GREEN, GREEN_SLAB)
        } else {
            (ROOF, ROOF_SLAB)
        };
        let f = hh / 2;
        for h in w..w + f {
            let top = h == w + f - 1 && hh % 2 == 0;
            self.set(i, h, j, b(if end && !top { WALL } else { full }));
        }
        if hh % 2 == 1 {
            self.set(i, w + f, j, Part::Slab(slab, false));
        }
    }

    /// Hollow rectangular walls from `h0` to `wh` (exclusive) dressed like the cathedral: socle on the
    /// ground, brick band, pilasters, windows and a quartz cornice. `wide` makes windows three cells wide.
    #[allow(clippy::too_many_arguments)]
    fn rect_walls(
        &mut self,
        i: (i32, i32),
        j: (i32, i32),
        h0: i32,
        wh: i32,
        c: (i32, i32),
        win: (i32, i32),
        band: i32,
        wide: bool,
    ) {
        for ii in i.0..=i.1 {
            for jj in j.0..=j.1 {
                let ns = jj == j.0 || jj == j.1;
                let ew = ii == i.0 || ii == i.1;
                if !ns && !ew {
                    continue;
                }
                let k = if ns && ew {
                    K::Corner
                } else {
                    let r = if ns { ii - c.0 } else { jj - c.1 };
                    if wide && r.abs() <= 1 {
                        K::Window
                    } else {
                        match r.rem_euclid(4) {
                            0 if !wide => K::Window,
                            2 => K::Pilaster,
                            _ => K::Plain,
                        }
                    }
                };
                for h in h0..wh {
                    self.set(ii, h, jj, wall(h, wh, k, win, (band, band + 1), h0 == 0));
                }
            }
        }
    }
}

/// One wall cell by height and style. `band` is the two brick layers, `win` the window layers.
fn wall(h: i32, wh: i32, k: K, win: (i32, i32), band: (i32, i32), socle: bool) -> Part {
    if socle && h <= 1 {
        return b(SOCLE);
    }
    if h == wh - 1 {
        return b(PIL);
    }
    if h == band.0 || h == band.1 {
        return b(BAND);
    }
    if matches!(k, K::Corner | K::Pilaster) {
        return b(PIL);
    }
    if k == K::Window && h >= win.0 && h <= win.1 {
        return b(WIN);
    }
    b(WALL)
}

// ---- cathedral plan -------------------------------------------------------------------------------------

/// Whether the cell is inside the cathedral body (narthex, arms, corner blocks, apse).
fn in_f(i: i32, j: i32) -> bool {
    let body = (9..=34).contains(&i) && (0..=18).contains(&j) && !(i == 34 && (j == 0 || j == 18));
    body || apse_dist(i, j).is_some()
}

/// Distance of the cell centre from the apse centre when inside the apse half circle.
fn apse_dist(i: i32, j: i32) -> Option<f64> {
    if i < 35 {
        return None;
    }
    let dx = f64::from(i) + 0.5 - APSE_C.0;
    let dz = f64::from(j) + 0.4 - APSE_C.1;
    let d = (dx * dx + dz * dz).sqrt();
    (d <= APSE_R).then_some(d)
}

fn in_l_arm(i: i32, j: i32) -> bool {
    (9..=34).contains(&i) && (5..=13).contains(&j)
}

fn in_t_arm(i: i32, j: i32) -> bool {
    (17..=25).contains(&i) && (0..=18).contains(&j)
}

fn in_crossing(i: i32, j: i32) -> bool {
    (17..=25).contains(&i) && (5..=13).contains(&j)
}

fn in_shaft(i: i32, j: i32) -> bool {
    (10..=14).contains(&i) && ((3..=7).contains(&j) || (11..=15).contains(&j))
}

/// Wall height (layers above the ground layer) of a cathedral cell, `None` outside.
fn wh(i: i32, j: i32) -> Option<i32> {
    if !in_f(i, j) {
        None
    } else if in_shaft(i, j) {
        Some(20)
    } else if in_crossing(i, j) {
        Some(21)
    } else if in_l_arm(i, j) || in_t_arm(i, j) {
        Some(16)
    } else {
        Some(13)
    }
}

/// Roof over a cathedral wall cell: half blocks of rise and whether the column is a gable end. `None` under the
/// towers. Nave and transept are gables (ridge along each arm), the corner blocks lean against the nave, the apse
/// is a half cone.
fn roof_hh(i: i32, j: i32) -> Option<(i32, bool)> {
    match wh(i, j)? {
        16 if in_l_arm(i, j) => Some(((j - 5).min(13 - j) + 1, i == 9 || i == 34)),
        16 => Some(((i - 17).min(25 - i) + 1, j == 0 || j == 18)),
        13 => match apse_dist(i, j) {
            Some(d) => Some((((APSE_R - d) * 0.8).floor() as i32 + 1, false)),
            None => Some(((j.min(18 - j) + 1).min(5), false)),
        },
        _ => None,
    }
}

/// Window / pilaster rhythm of a wall run is centred here: the axis, or the middle of a narthex tower.
fn centre(i: i32, j: i32) -> (i32, i32) {
    if in_shaft(i, j) {
        (12, if j <= 7 { 5 } else { 13 })
    } else {
        (21, 9)
    }
}

/// Style of a cathedral facade cell from its exposed sides (north, east, south, west).
fn cell_kind(i: i32, j: i32, ex: [bool; 4]) -> K {
    if i >= 35 {
        let dx = f64::from(i) + 0.5 - APSE_C.0;
        let dz = f64::from(j) + 0.4 - APSE_C.1;
        let a = dz.atan2(dx).to_degrees().abs();
        return if a < 14.0 || (a - 52.0).abs() < 9.0 {
            K::Window
        } else if (a - 26.0).abs() < 6.0 || a > 76.0 {
            K::Pilaster
        } else {
            K::Plain
        };
    }
    let ns = ex[0] || ex[2];
    let ew = ex[1] || ex[3];
    if ns && ew {
        return K::Corner;
    }
    let (ci, cj) = centre(i, j);
    let r = if ns { i - ci } else { j - cj };
    match r.rem_euclid(4) {
        0 => K::Window,
        2 => K::Pilaster,
        _ => K::Plain,
    }
}

/// Cathedral body: foundation, hollow walls with facade and ceiling, tower caps, gable roofs, then the portal.
fn body(m: &mut M) {
    let cells: Vec<(i32, i32)> = (0..=42)
        .flat_map(|i| (0..=18).map(move |j| (i, j)))
        .filter(|&(i, j)| in_f(i, j))
        .collect();
    let sides = [(0, -1), (1, 0), (0, 1), (-1, 0)];
    for &(i, j) in &cells {
        let w = wh(i, j).unwrap();
        m.fill((i, i), (-GY, 0), (j, j), b(FOUND));
        for h in 0..w {
            let ex = sides.map(|(di, dj)| {
                !in_f(i + di, j + dj) || (h < w && wh(i + di, j + dj).is_some_and(|n| n <= h))
            });
            let exposed = ex.iter().any(|&e| e);
            if h == w - 1 && w >= 20 {
                m.set(i, h, j, b(if exposed { PIL } else { WALL }));
                continue;
            }
            if !exposed {
                if h == 0 {
                    m.set(i, 0, j, b(SMOOTH_STONE));
                } else if h == w - 1 {
                    m.set(i, h, j, b(WALL));
                }
                continue;
            }
            let (win, band) = match w {
                20 => ((16, 18), (14, 15)),
                21 => ((0, -1), (17, 18)),
                _ => ((3, (w - 6).min(8)), (w - 4, w - 3)),
            };
            m.set(i, h, j, wall(h, w, cell_kind(i, j, ex), win, band, true));
        }
        if let Some((hh, end)) = roof_hh(i, j) {
            m.roof_cell(i, j, w, hh, end, false);
        }
    }
    portal(m);
}

/// Main door in the narthex front wall (behind the porch): oak leaves in a quartz frame with a small arch.
fn portal(m: &mut M) {
    m.fill((9, 9), (1, 4), (8, 10), b(DARK_OAK_PLANKS));
    m.set(9, 5, 8, hung(PIL_STAIRS, Dir::N));
    m.set(9, 5, 9, b(PIL));
    m.set(9, 5, 10, hung(PIL_STAIRS, Dir::S));
    m.fill((9, 9), (6, 6), (7, 11), b(QUARTZ_BRICKS));
    m.fill((9, 9), (1, 5), (7, 7), b(PIL));
    m.fill((9, 9), (1, 5), (11, 11), b(PIL));
}

// ---- porch ----------------------------------------------------------------------------------------------

/// Open porch before the narthex: platform and steps, podium blocks in the corners, six front piers,
/// arcades with keystones on the three open sides, a painted vault, cornice, hipped grey roof.
fn porch(m: &mut M) {
    for i in 1..=8 {
        for j in 0..=18 {
            m.fill((i, i), (-GY, -1), (j, j), b(FOUND));
            m.set(i, 0, j, b(SOCLE));
        }
    }
    for js in [(0, 6), (12, 18)] {
        m.fill((1, 8), (1, 1), js, b(STONE_BRICKS));
    }
    for j in 7..=11 {
        m.set(0, 0, j, stair(SMOOTH_QUARTZ_STAIRS, Dir::E));
    }
    // Columns: front piers (pillar, niche, pillar at j 4-6 and 12-14), corner columns, side columns; base and capital.
    let col = |m: &mut M, i: i32, j: i32, h0: i32| {
        for h in h0..=7 {
            m.set(i, h, j, b(if h == h0 || h == 7 { PIL } else { COLUMN }));
        }
    };
    for &j in &[0, 4, 6, 12, 14, 18] {
        col(m, 1, j, 2);
    }
    m.fill((1, 1), (2, 7), (5, 5), b(WALL));
    m.fill((1, 1), (2, 7), (13, 13), b(WALL));
    for &i in &[5, 8] {
        for &j in &[0, 18] {
            col(m, i, j, 2);
        }
    }
    let rail = Part::Joined(STONE_BRICK_WALL);
    for (j0, j1) in [(1, 3), (7, 11), (15, 17)] {
        bay(m, j0, j1, true, 1, j0 != 7, rail);
    }
    for &j in &[0, 18] {
        for (i0, i1) in [(2, 4), (6, 7)] {
            bay(m, i0, i1, false, j, true, rail);
        }
    }
    // Entablature of quartz brick, brick band as cornice, and the ceiling.
    for i in 1..=8 {
        for j in 0..=18 {
            let edge = i == 1 || i == 8 || j == 0 || j == 18;
            m.set(i, 9, j, b(if edge { BAND } else { PIL }));
            if edge {
                m.set(i, 8, j, b(QUARTZ_BRICKS));
            }
        }
    }
    vault(m);
    // Hipped roof, half a block of rise per cell.
    for i in 1..=8 {
        for j in 0..=18 {
            let d = (i - 1).min(8 - i).min(j).min(18 - j).min(3);
            m.roof_cell(i, j, 10, d + 1, false, false);
        }
    }
}

/// Painted vault under the porch ceiling: light blue field with quartz ribs, gilded bosses at the crossings, and
/// a coved edge of upside-down stairs along the arcades.
fn vault(m: &mut M) {
    for i in 2..=7 {
        for j in 1..=17 {
            let rib_j = j == 6 || j == 12;
            let rib_i = i == 2 || i == 5 || i == 7;
            let p = if rib_j && rib_i {
                GILT
            } else if rib_j || rib_i {
                PIL
            } else {
                VAULT
            };
            m.set(i, 8, j, b(p));
        }
    }
    for j in 2..=16 {
        m.set(2, 7, j, hung(PIL_STAIRS, Dir::W));
    }
    for i in 3..=7 {
        for j in [1, 17] {
            m.set(
                i,
                7,
                j,
                hung(PIL_STAIRS, if j == 1 { Dir::N } else { Dir::S }),
            );
        }
    }
}

/// One arcade bay between two columns: low rail when `railed`, arch ring of quartz (springers as upside-down
/// stairs), a brick keystone, plaster spandrel course. `along_j` is true for bays of the front (running along
/// j at i = `fixed`), false for side bays (along i at j = `fixed`).
fn bay(m: &mut M, a: i32, z: i32, along_j: bool, fixed: i32, railed: bool, rail: Part) {
    let put = |m: &mut M, s: i32, h: i32, p: Part| {
        if along_j {
            m.set(fixed, h, s, p);
        } else {
            m.set(s, h, fixed, p);
        }
    };
    let (back_lo, back_hi) = if along_j {
        (Dir::N, Dir::S)
    } else {
        (Dir::W, Dir::E)
    };
    let ring = PIL_STAIRS;
    let spring = 6;
    for s in a..=z {
        if railed {
            put(m, s, 2, rail);
        }
        put(m, s, spring + 2, b(WALL));
    }
    put(m, a, spring, hung(ring, back_lo));
    put(m, z, spring, hung(ring, back_hi));
    if z - a >= 4 {
        put(m, a, spring + 1, b(PIL));
        put(m, z, spring + 1, b(PIL));
        put(m, a + 1, spring + 1, hung(ring, back_lo));
        put(m, z - 1, spring + 1, hung(ring, back_hi));
        put(m, (a + z) / 2, spring + 2, b(BAND));
    } else {
        for s in a..=z {
            put(m, s, spring + 1, b(PIL));
        }
    }
}

// ---- bell tower -----------------------------------------------------------------------------------------

/// Bell tower over the gate: gate block with a vaulted passage, shaft, belfry, wing roofs. The octagonal lantern
/// and the dome are drawn after the turn (`spires`).
fn tower(m: &mut M) {
    let (i0, i1) = (-57, -47);
    let c = (-52, 10);
    for i in i0..=i1 {
        for j in 1..=19 {
            m.fill((i, i), (-GY, -1), (j, j), b(FOUND));
        }
    }
    // Gate block 19 x 11 m, 12 m to the cornice; shaft 11 x 11 m to 24 m; belfry 9 x 9 m to 36 m.
    m.rect_walls((i0, i1), (1, 19), 0, 12, c, (3, 6), 8, false);
    m.rect_walls((i0, i1), (5, 15), 12, 24, c, (14, 18), 20, false);
    m.fill((i0 + 1, i1 - 1), (23, 23), (6, 14), b(WALL));
    m.rect_walls((i0 + 1, i1 - 1), (6, 14), 24, 36, c, (26, 31), 32, true);
    m.fill((i0 + 2, i1 - 2), (35, 35), (7, 13), b(WALL));
    // Green deck ring around the belfry.
    for i in i0..=i1 {
        for j in 5..=15 {
            if !((i0 + 1..=i1 - 1).contains(&i) && (6..=14).contains(&j)) {
                m.set(i, 24, j, Part::Slab(GREEN_SLAB, false));
            }
        }
    }
    // Lean-to roofs over the wings, rising to the shaft, closed at both ends.
    for i in i0..=i1 {
        for j in 1..=4 {
            m.roof_cell(i, j, 12, j, i == i0 || i == i1, true);
        }
        for j in 16..=19 {
            m.roof_cell(i, j, 12, 20 - j, i == i0 || i == i1, true);
        }
    }
    // Vaulted passage through the gate block along the axis.
    for i in i0..=i1 {
        for h in 0..=3 {
            for j in 8..=12 {
                m.clear(i, h, j);
            }
        }
        m.set(i, 4, 8, hung(PIL_STAIRS, Dir::N));
        m.set(i, 4, 12, hung(PIL_STAIRS, Dir::S));
        for j in 9..=11 {
            m.clear(i, 4, j);
        }
        m.set(i, 5, 8, b(PIL));
        m.set(i, 5, 12, b(PIL));
        m.set(i, 5, 9, hung(PIL_STAIRS, Dir::N));
        m.set(i, 5, 11, hung(PIL_STAIRS, Dir::S));
        m.clear(i, 5, 10);
        m.fill((i, i), (6, 6), (8, 12), b(PIL));
    }
}

// ---- round parts, drawn in the world grid after the turn ---------------------------------------------------

/// World position (corner coordinates) of the building-cell point (`i`, `j`), cell corners at integers.
fn world_pt(anchor: (f64, f64), i: f64, j: f64) -> (f64, f64) {
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    let (a, d) = (i + f64::from(XO) - PIVOT.0, j + f64::from(ZO) - PIVOT.1);
    (anchor.0 + c * a - s * d, anchor.1 + s * a + c * d)
}

/// Offset of a cell centre from a centre in the turned frame (a along the axis, d across).
fn local(c: (f64, f64), x: i32, z: i32) -> (f64, f64) {
    let (s, co) = TURN_DEG.to_radians().sin_cos();
    let (dx, dz) = (f64::from(x) + 0.5 - c.0, f64::from(z) + 0.5 - c.1);
    (co * dx + s * dz, -s * dx + co * dz)
}

/// Whether a local offset is inside the regular octagon of apothem `r` with flats on the axes.
fn in_oct(a: f64, d: f64, r: f64) -> bool {
    a.abs() <= r && d.abs() <= r && a.abs() + d.abs() <= r * std::f64::consts::SQRT_2
}

/// World cells whose centres lie within `r` of the centre `c`.
fn around(c: (f64, f64), r: f64) -> impl Iterator<Item = (i32, i32)> {
    let n = r.ceil() as i32 + 2;
    let (cx, cz) = (c.0.floor() as i32, c.1.floor() as i32);
    (cx - n..=cx + n).flat_map(move |x| (cz - n..=cz + n).map(move |z| (x, z)))
}

/// Octagonal drum (apothem `r`) between layers `h0` and `h1`: a base ring, a one-thick wall with piers at the
/// corners and a window of half width `ww` on each face over the rows `win`, and a solid cap that is also the
/// cornice. `glass` None leaves the windows open (belfry lantern).
fn drum(
    w: &mut Grid,
    c: (f64, f64),
    r: f64,
    h: (i32, i32),
    win: (i32, i32),
    ww: f64,
    glass: Option<Block>,
) {
    for (x, z) in around(c, r + 2.0) {
        let (a, d) = local(c, x, z);
        let outer = in_oct(a, d, r);
        let wall_ring = outer && !in_oct(a, d, r - 1.05);
        let face = (a.abs() > r - 1.1 && d.abs() <= ww)
            || (d.abs() > r - 1.1 && a.abs() <= ww)
            || ((a.abs() + d.abs()) / std::f64::consts::SQRT_2 > r - 1.1
                && (a.abs() - d.abs()).abs() / std::f64::consts::SQRT_2 <= ww);
        for y in h.0..=h.1 {
            let p = if y == h.0 {
                (in_oct(a, d, r + 0.6) && !in_oct(a, d, r - 1.05)).then_some(b(PIL))
            } else if y == h.1 {
                in_oct(a, d, r + 0.9).then_some(b(PIL))
            } else if wall_ring {
                if (win.0..=win.1).contains(&y) && face {
                    glass.map(b)
                } else if (win.0..=win.1).contains(&y) {
                    Some(b(pier(a, d, r)))
                } else {
                    Some(b(WALL))
                }
            } else {
                None
            };
            if let Some(p) = p {
                w.set(x, GY + y, z, p);
            }
        }
    }
}

/// Pier material of a drum wall cell: quartz at the eight corners, plaster elsewhere.
fn pier(a: f64, d: f64, r: f64) -> Block {
    let k = (a.abs() - d.abs()).abs();
    let corner = (a.abs() + d.abs()) / std::f64::consts::SQRT_2 > r - 1.1
        && k > r * 0.35
        && k < r * 0.5 + 1.0;
    if corner {
        PIL
    } else {
        WALL
    }
}

/// Onion dome of `h` layers from layer `y0`: a profile of revolution (neck radius `rn`, belly `rm` at a third of the
/// height, ogee taper to the tip) in full blocks and bottom/top slabs, a shell about a block thick.
fn onion(w: &mut Grid, c: (f64, f64), y0: i32, h: i32, rn: f64, rm: f64) {
    let radius = |t: f64| {
        let r = if t < 0.32 {
            rn + (rm - rn) * (t / 0.32 * std::f64::consts::FRAC_PI_2).sin()
        } else {
            rm * ((t - 0.32) / 0.68 * std::f64::consts::FRAC_PI_2)
                .cos()
                .powf(1.4)
        };
        r.max(0.9)
    };
    for k in 0..h {
        let r_lo = radius((f64::from(k) + 0.25) / f64::from(h));
        let r_hi = radius((f64::from(k) + 0.75) / f64::from(h));
        let inner = r_lo.min(r_hi) - 1.15;
        for (x, z) in around(c, rm) {
            let d = (f64::from(x) + 0.5 - c.0).hypot(f64::from(z) + 0.5 - c.1);
            let p = if d <= r_lo.min(r_hi) {
                (d > inner).then_some(b(GREEN))
            } else if d <= r_lo {
                Some(Part::Slab(GREEN_SLAB, false))
            } else if d <= r_hi {
                Some(Part::Slab(GREEN_SLAB, true))
            } else {
                None
            };
            if let Some(p) = p {
                w.set(x, GY + y0 + k, z, p);
            }
        }
    }
}

/// Gilded finial block and cross (`n` layers tall, bars across the axis) over the dome centre.
fn cross(w: &mut Grid, c: (f64, f64), y0: i32, n: i32) {
    let (x, z) = (c.0.floor() as i32, c.1.floor() as i32);
    let y = GY + y0;
    w.fill((x, x), (y - 1, y + n - 1), (z, z), b(GILT));
    let (bar, half) = if n >= 6 { (n - 3, 2) } else { (n - 2, 1) };
    w.fill((x, x), (y + bar, y + bar), (z - half, z + half), b(GILT));
    if n >= 6 {
        w.fill((x, x), (y + n - 1, y + n - 1), (z - 1, z + 1), b(GILT));
    }
}

/// The spires: the two narthex towers, the central dome and the bell tower lantern with its dome.
fn spires(w: &mut Grid, anchor: (f64, f64)) {
    // Narthex towers over the two front corners (drum 20-23, dome 24-30, cross 32-35).
    for j in [5.5, 13.5] {
        let c = world_pt(anchor, 12.5, j);
        drum(w, c, 2.2, (20, 23), (21, 22), 0.6, Some(WIN));
        onion(w, c, 24, 7, 2.0, 2.9);
        cross(w, c, 32, 4);
    }
    // Central dome over the crossing (drum 21-24, dome 25-33, cross 35-39: 40 m).
    let c = world_pt(anchor, 21.5, 9.5);
    drum(w, c, 3.6, (21, 24), (22, 23), 0.9, Some(WIN));
    onion(w, c, 25, 9, 3.4, 4.4);
    cross(w, c, 35, 5);
    // Bell tower: open octagonal lantern (36-41) on the belfry, dome 42-50, cross 52-57.
    let c = world_pt(anchor, -51.5, 10.5);
    drum(w, c, 4.0, (36, 41), (37, 40), 1.1, None);
    onion(w, c, 42, 9, 3.6, 4.3);
    cross(w, c, 52, 6);
}

pub fn build() -> PalettizedSchematic {
    let mut m = M { g: Grid::default() };
    porch(&mut m);
    body(&mut m);
    tower(&mut m);
    let (mut world, anchor) = turn(&m.g, TURN_DEG, PIVOT);
    debug_assert_eq!(
        (anchor.0.round() as i32, anchor.1.round() as i32),
        ANCH,
        "pivot moved: update ANCH"
    );
    spires(&mut world, anchor);
    finish(&world)
}
