//! Milan Cathedral (Duomo di Milano) (Milan, Q18068) at one block per metre, x east, y up, z south.
//!
//! The Candoglia-marble cathedral on Piazza del Duomo: a five-aisled Latin cross, 158.6 m long and 92 m
//! across the transept (Wikipedia), a gabled "hut" west facade with six buttress-pillars, five portals and
//! Baroque window pediments (about 56 m high), terraced low roofs (outer aisles lowest), a polygonal
//! apse in the east and, over the crossing, the octagonal tiburio with the main spire (guglia maggiore)
//! carrying the gilded Madonnina, 108.5 m above the piazza. 135 slender spires stand along the buttresses
//! and the roof edges; the model has the pier pinnacles, the needles over the aisle walls and the nave
//! eaves, the flying buttresses, roof-edge needles and the crossing spire.
//!
//! OSM (relation 18017026, 88 outer segments) lies W-E within half a degree (west front toward the
//! piazza), about 157 m x 89 m, so the model is built axis-aligned with no turn: model x = metres east
//! of the site point + 1, model z = metres south of it + 70. The nave axis runs along z = `ZC`, the
//! crossing centre is x = `XC`. Everything stays within the mapped outline (the notches between the
//! mapped buttresses are about 1-2 m deep). The model is hollow: walls, roofs and floor only.

use super::kit::*;

/// Point on the ground the model anchor is pinned to (centroid of the OSM relation).
pub const LAT: f64 = 45.4641794;
pub const LON: f64 = 9.1915092;
/// OSM elements the model replaces besides those tagged `wikidata=Q18068`.
pub const OSM_IDS: &[(&str, u64)] = &[];
/// Model XZ that lands on (`LAT`, `LON`).
pub const ANCHOR_X: f64 = 73.7;
pub const ANCHOR_Z: f64 = 46.5;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 2;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 88.0;
pub const SUPPRESS_HALF_Z: f64 = 50.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 92;
pub const HEIGHT: i32 = 109;

/// Nave axis (cell row) and crossing centre (cell column).
const ZC: i32 = 45;
const XC: i32 = 104;
const GY: i32 = GROUND_Y;

/// Real heights (m) of the nave eaves, the inner aisle roofs and the outer aisle roofs.
const NAVE_EAVE: i32 = 37;
const INNER_ROOF: i32 = 31;
const OUTER_ROOF: i32 = 25;

fn wall() -> Part {
    b(SMOOTH_QUARTZ)
}
fn trim() -> Part {
    b(QUARTZ_BRICKS)
}
fn dark() -> Part {
    b(BLACK_STAINED_GLASS)
}
fn needle() -> Part {
    Part::Joined(DIORITE_WALL)
}

/// Sets the cell `l` metres above the ground.
fn put(g: &mut Grid, x: i32, l: i32, z: i32, p: Part) {
    g.set(x, GY + l, z, p);
}

/// Outline half width of the polygonal apse at column `x`.
fn apse_hw(x: i32) -> f64 {
    // Choir end, a step in, two clean 45 degree facets and the flat tip.
    if x <= 143 {
        29.0
    } else if x <= 156 {
        f64::from(22 - (x - 144))
    } else {
        10.0
    }
}

/// Wall-line footprint: the cells inside the outer wall (piers stand outside it).
fn core(x: i32, z: i32) -> bool {
    let dz = (z - ZC).abs();
    if (6..=126).contains(&x) && dz <= 29 {
        return true;
    }
    if (83..=125).contains(&x) && dz <= 37 {
        return true;
    }
    if (127..=142).contains(&x) && dz <= 29 {
        return true;
    }
    (143..=158).contains(&x) && f64::from(dz) <= apse_hw(x) - 2.0
}

fn ext_edge(x: i32, z: i32) -> bool {
    [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)]
        .iter()
        .any(|&(a, c)| !core(a, c))
}

/// Roof height (half metres) across one arm at distance `d` from its axis: gabled nave, inner and outer aisles.
fn profile(d: i32) -> i32 {
    if d <= 8 {
        2 * NAVE_EAVE + (8 - d)
    } else if d <= 16 {
        2 * INNER_ROOF
    } else {
        2 * OUTER_ROOF
    }
}

/// Half-metre roof height of the body at a column (0 outside).
fn roof2(x: i32, z: i32) -> i32 {
    if !core(x, z) {
        return 0;
    }
    let mut h = profile((z - ZC).abs());
    if (83..=125).contains(&x) {
        h = h.max(profile((x - XC).abs()));
    }
    h
}

/// Facade screen height (m) at distance `d` from the axis: the "hut" profile, stepping down by bay.
fn facade_top2(d: i32) -> i32 {
    112 - (d * 39 + 12) / 25
}

fn is_pillar(d: i32) -> bool {
    (8..=10).contains(&d) || (19..=21).contains(&d) || (30..=32).contains(&d)
}

/// A slender 2x2 spire (guglia): shaft with a statue niche, 1x1 needle, tip.
fn spire2(g: &mut Grid, x: i32, z: i32, l0: i32, top: i32) {
    let shaft = l0 + (top - l0) / 4;
    for l in l0..=shaft {
        for (dx, dz) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            put(g, x + dx, l, z + dz, trim());
        }
    }
    for l in shaft + 1..top - 2 {
        put(
            g,
            x,
            l,
            z,
            if l == shaft + 3 {
                b(CHISELED_QUARTZ_BLOCK)
            } else {
                trim()
            },
        );
    }
    put(g, x, top - 2, z, needle());
    put(g, x, top - 1, z, b(CHISELED_QUARTZ_BLOCK));
    put(g, x, top, z, Part::Slab(SMOOTH_QUARTZ_SLAB, false));
}

/// A slim 1x1 needle with a statue tip.
fn spire1(g: &mut Grid, x: i32, z: i32, l0: i32, top: i32) {
    for l in l0..top - 1 {
        put(
            g,
            x,
            l,
            z,
            if l == top - 5 {
                b(CHISELED_QUARTZ_BLOCK)
            } else {
                trim()
            },
        );
    }
    put(g, x, top - 1, z, b(CHISELED_QUARTZ_BLOCK));
    put(g, x, top, z, Part::Slab(SMOOTH_QUARTZ_SLAB, false));
}

/// A 3x3 pinnacle with a tapering spire on top (centre `x`, `z`).
fn spire3(g: &mut Grid, x: i32, z: i32, l0: i32, top: i32) {
    let k1 = l0 + (top - l0) / 5;
    let k2 = l0 + (top - l0) * 2 / 5;
    for l in l0..=k1 {
        for dx in -1..=1 {
            for dz in -1..=1 {
                put(g, x + dx, l, z + dz, trim());
            }
        }
    }
    for l in k1 + 1..=k2 {
        for (dx, dz) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] {
            put(g, x + dx, l, z + dz, trim());
        }
        if l == k1 + 2 {
            for (dx, dz) in [(1, 1), (-1, 1), (1, -1), (-1, -1)] {
                put(g, x + dx, l, z + dz, needle());
            }
        }
    }
    for l in k2 + 1..top - 2 {
        put(
            g,
            x,
            l,
            z,
            if l == k2 + 3 {
                b(CHISELED_QUARTZ_BLOCK)
            } else {
                trim()
            },
        );
    }
    put(g, x, top - 2, z, needle());
    put(g, x, top - 1, z, b(CHISELED_QUARTZ_BLOCK));
    put(g, x, top, z, Part::Slab(SMOOTH_QUARTZ_SLAB, false));
}

/// Solid buttress pier, 3 wide along x (or z) and 2 deep, from the foundation to `top` m.
fn pier(g: &mut Grid, x: i32, z: i32, along_x: bool, top: i32) {
    let (wx, wz) = if along_x { (3, 2) } else { (2, 3) };
    for dx in 0..wx {
        for dz in 0..wz {
            for l in -GY..top {
                put(g, x + dx, l, z + dz, if l < 3 { trim() } else { wall() });
            }
        }
    }
}

/// Body shell: foundation, walls where the roof drops or the building ends, hollow in between.
fn body(g: &mut Grid) {
    for x in 0..170 {
        for z in 0..95 {
            let h = roof2(x, z);
            if h == 0 {
                continue;
            }
            let top = h / 2; // full layers above ground
            let nb = [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)];
            let outer = ext_edge(x, z) || nb.iter().any(|&(a, c)| core(a, c) && ext_edge(a, c));
            let drop = nb.iter().any(|&(a, c)| roof2(a, c) + 2 <= h);
            let solid = outer || drop;
            for l in -GY..top {
                let roof_layer = l >= top - 2;
                let p = if l < 3 {
                    trim()
                } else if roof_layer && !outer {
                    b(QUARTZ_BLOCK)
                } else if l == 9 || l == 24 {
                    b(WHITE_TERRACOTTA)
                } else {
                    wall()
                };
                if solid || roof_layer || l < 0 {
                    put(g, x, l, z, p);
                }
            }
            if h % 2 == 1 {
                put(g, x, top, z, Part::Slab(SMOOTH_QUARTZ_SLAB, false));
            }
        }
    }
}

/// Parapet and roof-edge needles (statues on the real cathedral) along the outer terraces.
fn roof_edges(g: &mut Grid) {
    for x in 0..170 {
        for z in 0..95 {
            if roof2(x, z) != 2 * OUTER_ROOF || !ext_edge(x, z) {
                continue;
            }
            put(g, x, OUTER_ROOF, z, trim());
            let on_x_wall = !core(x, z + 1) || !core(x, z - 1);
            let idx = if on_x_wall { x } else { z };
            if idx % 3 == 0 {
                put(g, x, OUTER_ROOF + 1, z, needle());
                put(g, x, OUTER_ROOF + 2, z, needle());
                put(
                    g,
                    x,
                    OUTER_ROOF + 3,
                    z,
                    Part::Slab(SMOOTH_QUARTZ_SLAB, false),
                );
            }
        }
    }
}

/// Gothic window in a 2-thick wall: outer cell open, inner cell dark; pointed head.
fn window(g: &mut Grid, x: i32, z: i32, face: Dir, w: i32, l0: i32, l1: i32) {
    let (ox, oz) = face.step();
    let (ax, az) = (oz.abs(), ox.abs());
    for l in l0..=l1 {
        let head = l1 - l;
        let half = if head < 3 {
            (w / 2 - (3 - head) / 2).max(0)
        } else {
            w / 2
        };
        for s in -half..=half {
            let (cx, cz) = (x + s * ax, z + s * az);
            g.clear(cx, GY + l, cz);
            put(g, cx - ox, l, cz - oz, dark());
        }
    }
}

/// Window rows along the side walls between the piers, clerestory panes, apse windows.
fn windows(g: &mut Grid) {
    let mut xs: Vec<i32> = (0..8).map(|k| 13 + 9 * k + 4).collect();
    xs.extend([135]);
    for &x in &xs {
        for (z, face) in [(ZC + 29, Dir::S), (ZC - 29, Dir::N)] {
            window(g, x, z, face, 3, 9, 21);
        }
    }
    for (dx, w) in [(0, 5), (-9, 3), (9, 3), (-18, 3), (18, 3)] {
        for (z, face) in [(ZC + 37, Dir::S), (ZC - 37, Dir::N)] {
            window(g, XC + dx, z, face, w, 9, 24);
        }
    }
    for dz in [33, 35] {
        for (x, face) in [(83, Dir::W), (125, Dir::E)] {
            for sz in [ZC + dz, ZC - dz] {
                window(g, x, sz, face, 1, 9, 20);
            }
        }
    }
    // Clerestory panes above the aisle roofs.
    for k in 0..8 {
        let x = 13 + 9 * k + 4;
        for z in [ZC + 8, ZC - 8] {
            for s in -1..=1 {
                for l in INNER_ROOF + 1..INNER_ROOF + 5 {
                    put(g, x + s, l, z, dark());
                }
            }
        }
        for z in [ZC + 16, ZC - 16] {
            for s in -1..=1 {
                for l in OUTER_ROOF + 1..OUTER_ROOF + 4 {
                    put(g, x + s, l, z, dark());
                }
            }
        }
    }
    // Three huge apse windows: the tip and the two facets next to it.
    for x in 140..170 {
        for z in 0..95 {
            if !core(x, z) || !ext_edge(x, z) {
                continue;
            }
            let tip = x >= 157 && (z - ZC).abs() <= 3;
            let facet = (150..=153).contains(&x) && (z - ZC).abs() > 10;
            if tip || facet {
                for l in 8..=26 {
                    put(g, x, l, z, dark());
                }
            }
        }
    }
}

/// Piers (with spires), needles on the roof terraces and flying buttresses.
fn buttresses(g: &mut Grid) {
    let nave_x: Vec<i32> = (0..8).map(|k| 13 + 9 * k).collect();
    let mut all_x = nave_x.clone();
    all_x.extend([131, 140]);
    for &x in &all_x {
        for (z0, zc) in [(ZC + 30, ZC + 30), (ZC - 31, ZC - 30)] {
            pier(g, x - 1, z0, true, OUTER_ROOF);
            spire3(g, x, zc, OUTER_ROOF, OUTER_ROOF + 15);
        }
        for s in [1i32, -1] {
            let zin = if s > 0 { ZC + 17 } else { ZC - 18 };
            spire2(g, x, zin, OUTER_ROOF, OUTER_ROOF + 21);
            let zeave = if s > 0 { ZC + 9 } else { ZC - 10 };
            spire2(g, x, zeave, INNER_ROOF, INNER_ROOF + 22);
            // Slim intermediate needles halfway between the bays.
            let (zi2, ze2) = if s > 0 {
                (ZC + 18, ZC + 10)
            } else {
                (ZC - 18, ZC - 10)
            };
            spire1(g, x + 4, zi2, OUTER_ROOF, OUTER_ROOF + 15);
            spire1(g, x + 4, ze2, INNER_ROOF, INNER_ROOF + 15);
            // Flying buttress from the aisle pinnacle (d = 17) up to the nave-eave pinnacle (d = 10).
            for k in 0..6 {
                let z = ZC + s * (16 - k);
                let yb = 33 + (k + 1) / 2;
                for xx in x..x + 2 {
                    put(g, xx, yb - 1, z, trim());
                    if k % 2 == 0 {
                        put(g, xx, yb, z, trim());
                    } else {
                        put(
                            g,
                            xx,
                            yb,
                            z,
                            stair(QUARTZ_STAIRS, if s > 0 { Dir::N } else { Dir::S }),
                        );
                    }
                }
            }
        }
    }
    // Transept ends: piers between the windows, spire lines on the aisle terraces.
    for dx in [-14, -5, 5, 14] {
        for (z0, zc) in [(ZC + 38, ZC + 38), (ZC - 39, ZC - 38)] {
            pier(g, XC + dx - 1, z0, true, OUTER_ROOF);
            spire3(g, XC + dx, zc, OUTER_ROOF, OUTER_ROOF + 15);
        }
    }
    for (x, z) in [(82, ZC + 38), (126, ZC + 38), (82, ZC - 38), (126, ZC - 38)] {
        spire3(g, x, z, OUTER_ROOF, OUTER_ROOF + 17);
    }
    for z in [ZC - 34, ZC + 33] {
        for (x, base, h) in [
            (XC - 18, OUTER_ROOF, 20),
            (XC + 17, OUTER_ROOF, 20),
            (XC - 10, INNER_ROOF, 22),
            (XC + 9, INNER_ROOF, 22),
        ] {
            spire2(g, x, z, base, base + h);
        }
    }
    // Apse needles on the facet corners.
    for (x, s) in [
        (145, 1),
        (145, -1),
        (149, 1),
        (149, -1),
        (154, 1),
        (154, -1),
    ] {
        let z = ZC + s * (apse_hw(x) as i32 - 3);
        if core(x, z) {
            spire2(
                g,
                x - 1,
                if s > 0 { z - 1 } else { z },
                OUTER_ROOF,
                OUTER_ROOF + 17,
            );
        }
    }
}

/// Opening in the facade screen: clears `x0..=x1` over `zlo..=zhi`, dark glass at `x1 + 1`, pointed head.
fn opening(g: &mut Grid, zlo: i32, zhi: i32, l0: i32, l1: i32, x0: i32, x1: i32) {
    let wide = zhi - zlo >= 6;
    for l in l0..=l1 {
        let sh = match (l1 - l, wide) {
            (0, true) => 2,
            (1, true) | (0, false) => 1,
            _ => 0,
        };
        for z in zlo + sh..=zhi - sh {
            for x in x0..=x1 {
                g.clear(x, GY + l, z);
            }
            put(g, x1 + 1, l, z, dark());
        }
    }
}

/// The west facade: gabled screen with six pillars, five portals, pediment windows and Gothic upper windows.
fn facade(g: &mut Grid) {
    for z in ZC - 32..=ZC + 32 {
        let d = (z - ZC).abs();
        let pillar = is_pillar(d);
        let c = if d >= 30 {
            31
        } else if d >= 19 {
            20
        } else {
            9
        };
        let top2 = if pillar {
            facade_top2(c - 3) + 8
        } else {
            facade_top2(d)
        };
        let top = top2 / 2;
        let x_front = if pillar { 4 } else { 6 };
        for x in x_front..=10 {
            for l in -GY..top {
                let p = if l < 3 {
                    trim()
                } else if l == 15 || l == 33 {
                    b(WHITE_TERRACOTTA)
                } else {
                    wall()
                };
                put(g, x, l, z, p);
            }
            if top2 % 2 == 1 {
                put(g, x, top, z, Part::Slab(SMOOTH_QUARTZ_SLAB, false));
            }
        }
        if d == 0 {
            // Apex statue on the gable.
            for l in top..top + 7 {
                put(g, 6, l, z, trim());
            }
            put(g, 6, top + 7, z, b(CHISELED_QUARTZ_BLOCK));
            put(g, 6, top + 8, z, Part::Slab(SMOOTH_QUARTZ_SLAB, false));
        }
        // Statue niches on the pillar fronts.
        if d == 9 || d == 20 || d == 31 {
            for l in [8, 17, 26] {
                if l + 4 < top - 3 {
                    put(g, 4, l, z, b(CHISELED_QUARTZ_BLOCK));
                    put(g, 4, l + 1, z, b(CHISELED_QUARTZ_BLOCK));
                }
            }
            spire3(g, 6, z, top, top + if d == 9 { 24 } else { 20 });
        }
    }
    // Portals (|d| ranges: centre 0..4, inner 13..16, outer 24..27) with calcite jambs.
    let portals = [
        (-4, 4, 14),
        (13, 16, 12),
        (-16, -13, 12),
        (24, 27, 12),
        (-27, -24, 12),
    ];
    for (lo, hi, h) in portals {
        let (zlo, zhi) = (ZC + lo, ZC + hi);
        opening(g, zlo, zhi, 0, h, 6, 8);
        for l in 0..h - 2 {
            put(g, 6, l, zlo - 1, b(CALCITE));
            put(g, 6, l, zhi + 1, b(CALCITE));
        }
    }
    // Baroque windows above the portals with sill and triangular pediment.
    let wins = [
        (-3, 3, 18, 29),
        (13, 16, 18, 27),
        (-16, -13, 18, 27),
        (24, 27, 18, 27),
        (-27, -24, 18, 27),
    ];
    for (lo, hi, l0, l1) in wins {
        let (zlo, zhi) = (ZC + lo, ZC + hi);
        opening(g, zlo, zhi, l0, l1, 6, 7);
        for z in zlo - 1..=zhi + 1 {
            put(g, 5, l0 - 1, z, b(CALCITE));
            put(g, 6, l0 - 1, z, b(CALCITE));
        }
        let w = zhi - zlo + 3;
        for r in 0..(w + 1) / 2 {
            for z in zlo - 1 + r..=zhi + 1 - r {
                put(g, 5, l1 + 1 + r, z, b(CALCITE));
                put(g, 6, l1 + 1 + r, z, b(CALCITE));
            }
        }
    }
    // Gothic upper window in the central bay, small slits in the inner bays.
    opening(g, ZC - 2, ZC + 2, 36, 50, 6, 8);
    for (lo, hi) in [(14, 15), (-15, -14)] {
        opening(g, ZC + lo, ZC + hi, 32, 36, 6, 8);
    }
}

/// Octagonal footprint test: `r` is the flat-to-centre radius, centre at (cx, cz).
#[allow(clippy::approx_constant)]
fn octagon(x: i32, z: i32, cx: f64, cz: f64, r: f64) -> bool {
    let (dx, dz) = (
        (f64::from(x) + 0.5 - cx).abs(),
        (f64::from(z) + 0.5 - cz).abs(),
    );
    dx <= r && dz <= r && dx + dz <= r * 1.4142 + 0.25
}

/// The tiburio over the crossing and the main spire with the Madonnina.
fn tiburio(g: &mut Grid) {
    let (cx, cz) = (f64::from(XC) + 0.5, f64::from(ZC) + 0.5);
    let base = NAVE_EAVE + 4; // top of the gabled crossing roofs
    for (l0, l1, r) in [(base, base + 10, 8.4), (base + 11, base + 16, 6.4)] {
        for l in l0..=l1 {
            for x in XC - 10..=XC + 10 {
                for z in ZC - 10..=ZC + 10 {
                    if !octagon(x, z, cx, cz, r) {
                        continue;
                    }
                    let rim = l == l1 || (l == l0 + 5 && r > 7.0);
                    if octagon(x, z, cx, cz, r - 2.0) && !rim {
                        continue;
                    }
                    let ext = !octagon(x + 1, z, cx, cz, r)
                        || !octagon(x - 1, z, cx, cz, r)
                        || !octagon(x, z + 1, cx, cz, r)
                        || !octagon(x, z - 1, cx, cz, r);
                    let slit_face = ext
                        && r > 7.0
                        && (l0 + 2..=l0 + 8).contains(&l)
                        && ((x - XC).abs() <= 1 || (z - ZC).abs() <= 1);
                    put(
                        g,
                        x,
                        l,
                        z,
                        if rim {
                            b(CALCITE)
                        } else if slit_face {
                            dark()
                        } else {
                            wall()
                        },
                    );
                }
            }
        }
    }
    // Eight pinnacles at the corners of the lower drum.
    for (dx, dz) in [
        (7, 3),
        (7, -4),
        (-8, 3),
        (-8, -4),
        (3, 7),
        (-4, 7),
        (3, -8),
        (-4, -8),
    ] {
        spire2(g, XC + dx, ZC + dz, base + 11, base + 30);
    }
    // The main spire: an octagonal needle narrowing to the Madonnina.
    let spire0 = base + 17;
    let spire_top = 104;
    for l in spire0..=spire_top {
        let t = f64::from(l - spire0) / f64::from(spire_top - spire0);
        let r = (4.2 * (1.0 - t).powf(1.15)).max(0.5);
        for x in XC - 6..=XC + 6 {
            for z in ZC - 6..=ZC + 6 {
                if octagon(x, z, cx, cz, r) {
                    let hollow = r > 2.6 && octagon(x, z, cx, cz, r - 1.6) && l % 6 != 0;
                    if !hollow {
                        put(g, x, l, z, if r > 1.6 { wall() } else { trim() });
                    }
                }
            }
        }
    }
    // Madonnina: gilded statue on top (108.5 m).
    for l in 105..=108 {
        put(g, XC, l, ZC, b(GOLD_BLOCK));
    }
    put(g, XC, 107, ZC + 1, b(GOLD_BLOCK));
    put(g, XC, 107, ZC - 1, b(GOLD_BLOCK));
    put(g, XC + 1, 106, ZC, b(GOLD_BLOCK));
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    body(&mut g);
    roof_edges(&mut g);
    facade(&mut g);
    windows(&mut g);
    buttresses(&mut g);
    tiburio(&mut g);
    finish(&g)
}
