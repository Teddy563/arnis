//! Catedrala Episcopală Curtea de Argeș (Biserica Mănăstirii Argeșului, Q1151535) at one block per metre, x east,
//! y up, z south. Church of the Assumption, built 1512-17 for Neagoe Basarab, rebuilt 1875-86 by A. Lecomte du Noüy.
//!
//! Real size: the OSM way 167051371 (the church itself) is 30.7 x 15.9 m (west porch 3 m deep and 8.4 m wide, body
//! 15 x 16.7 m, polygonal east apse 12 m deep), on a stone platform about 2 m high; en Wikipedia gives 30 m high, Wikidata
//! 25 m (indicative). Heights are estimates (est.): walls 11 m above the platform, main tower to the cross tip 31 m,
//! east tower 28 m, the two twisted pronaos towers 26 m. Sources: en/ro Wikipedia "Curtea de Argeș Monastery",
//! Wikidata Q1151535, OpenStreetMap (ODbL).
//! Parts: raised plinth with steps, walls of cream dressed stone with a base moulding, rosettes, slit windows,
//! blind arcade band, a cable-moulding girdle and a cornice; stepped stone roofs; plain west entrance bay (the aghiasmatar shrine in front is a separate building); main tower over the naos (octagonal base, windowed drum, pear helmet); two twisted towers on the
//! west corners (rope-twisted shafts, pear helmets); a tower over the apse. Helmets are leaded blue-grey with gilt crosses.
//! The walls are built square (altar east on +x) and turned onto the outline's bearing; the towers are drawn straight
//! into the world grid at the turned centres, so their twist and domes stay clean.

use super::kit::*;
use std::collections::{HashMap, HashSet};
use std::f64::consts::PI;

/// Point on the ground the model anchor is pinned to: centroid of the OSM way 167051371.
pub const LAT: f64 = 45.156790;
pub const LON: f64 = 24.675468;
/// OSM elements the model replaces besides those tagged `wikidata=Q1151535`.
pub const OSM_IDS: &[(&str, u64)] = &[];
/// Model XZ that lands on (`LAT`, `LON`) (the turn pivot, checked by the test).
pub const ANCHOR_X: f64 = 17.0;
pub const ANCHOR_Z: f64 = 9.0;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 16.0;
pub const SUPPRESS_HALF_Z: f64 = 9.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 18;
pub const HEIGHT: i32 = 31;

/// Wall bearing of the outline (degrees clockwise from east toward south): the south wall runs at -3.0 deg.
const TURN_DEG: f64 = -3.0;
/// Cell offsets of the outline centroid in the model; the turn pivot sits one cell before it (fpcheck best shift).
const OU: i32 = 18;
const OV: i32 = 10;
const PIVOT: (f64, f64) = (OU as f64 - 1.0, OV as f64 - 1.0);
/// First wall layer: the plinth fills layers 1 and 2 (2 m), layer 0 is the footing.
const PT: i32 = 3;
/// Wall course layers above `PT`: base 0, girdle 5, arcade 9, cornice 10; the ceiling is layer 11.
const GIRDLE: i32 = 5;
const CORNICE: i32 = 10;

/// Stone: dressed cream limestone with white trim; helmets leaded blue-grey; crosses gilt.
const WALL: Block = SMOOTH_SANDSTONE;
const TRIM: Block = SMOOTH_QUARTZ;
const FLUTE: Block = CUT_SANDSTONE;
const HELMET: Block = POLISHED_ANDESITE;
const ROOF: Block = SMOOTH_STONE;

/// Footprint of the body and apse (porch excluded), cells (u, v) around the centroid; v is centred on the axis.
fn footprint() -> HashSet<(i32, i32)> {
    let mut f = HashSet::new();
    for u in -13..2 {
        for v in -8..8 {
            f.insert((u, v));
        }
    }
    // Seven-sided apse from the OSM outline (m east/south of the centroid, axis rotated and centred).
    let poly: [(f64, f64); 11] = [
        (1.9, -5.3),
        (2.3, -5.3),
        (5.3, -7.4),
        (9.7, -7.3),
        (12.9, -5.4),
        (14.8, -2.8),
        (14.9, 1.9),
        (13.1, 4.8),
        (10.4, 6.8),
        (5.7, 6.9),
        (2.4, 5.4),
    ];
    for u in 2..16 {
        for v in -8..8 {
            if inside(&poly, f64::from(u) + 0.5, f64::from(v) + 0.5) {
                f.insert((u, v));
            }
        }
    }
    f
}

/// Point in polygon (even-odd rule).
fn inside(poly: &[(f64, f64)], x: f64, y: f64) -> bool {
    let mut c = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (a, bb) = (poly[i], poly[j]);
        if (a.1 > y) != (bb.1 > y) && x < (bb.0 - a.0) * (y - a.1) / (bb.1 - a.1) + a.0 {
            c = !c;
        }
        j = i;
    }
    c
}

/// Porch cells: 3 m deep plus the wall line, 8 m wide, on the west face.
fn porch() -> HashSet<(i32, i32)> {
    let mut f = HashSet::new();
    for u in -16..-13 {
        for v in -4..4 {
            f.insert((u, v));
        }
    }
    f
}

/// Cells of `f` whose four neighbours are all in `f`.
fn erode(f: &HashSet<(i32, i32)>) -> HashSet<(i32, i32)> {
    f.iter()
        .copied()
        .filter(|&(u, v)| open_side(f, u, v, 1).is_none())
        .collect()
}

/// First empty horizontal neighbour direction of a cell, if at least `min` neighbours are empty.
fn open_side(f: &HashSet<(i32, i32)>, u: i32, v: i32, min: usize) -> Option<Dir> {
    let open: Vec<Dir> = Dir::ALL
        .into_iter()
        .filter(|d| {
            let (dx, dz) = d.step();
            !f.contains(&(u + dx, v + dz))
        })
        .collect();
    if open.len() >= min {
        open.first().copied()
    } else {
        None
    }
}

/// Wall block for layer `h` (above the plinth) at position `a` along the face, `corner` for quoins.
fn wall_block(a: i32, h: i32, corner: bool) -> Part {
    let bay = a.rem_euclid(4);
    if h == 0 {
        return b(TRIM);
    }
    if corner {
        return b(TRIM);
    }
    match h {
        GIRDLE => b(if a.rem_euclid(2) == 0 { TRIM } else { WALL }), // cable moulding
        CORNICE => b(TRIM),
        9 => b(if a.rem_euclid(2) == 0 {
            CHISELED_SANDSTONE
        } else {
            WALL
        }), // blind arcade band
        6..=8 => match bay {
            0 => b(BLACK_STAINED_GLASS),          // slit window
            1 | 3 => b(TRIM),                     // carved frame
            _ if h == 7 => b(CHISELED_SANDSTONE), // rosette
            _ => b(WALL),
        },
        3 if bay == 2 => b(CHISELED_SANDSTONE), // lower rosette
        2..=3 if bay == 0 && a.rem_euclid(8) == 4 => b(BLACK_STAINED_GLASS),
        _ => b(WALL),
    }
}

/// Plinth, walls, cornice, ceiling, roofs, porch.
fn square() -> Grid {
    let f = footprint();
    let w = erode(&f);
    let pf = porch();
    let mut g = Grid::default();
    // Footing, plinth (two courses) and the moulding on the plinth ring.
    for &(u, v) in f.iter().chain(pf.iter()) {
        let (x, z) = (u + OU, v + OV);
        g.set(x, 0, z, b(STONE_BRICKS));
        g.set(x, 1, z, b(CUT_SANDSTONE));
        g.set(x, 2, z, b(SMOOTH_QUARTZ));
        if !w.contains(&(u, v)) && !pf.contains(&(u, v)) {
            g.set(x, PT, z, Part::Slab(CUT_SANDSTONE_SLAB, false));
        }
    }
    // West steps: the front row is one course, with a stair above it.
    for v in -4..4 {
        g.clear(-16 + OU, 2, v + OV);
        g.set(-16 + OU, 2, v + OV, stair(SMOOTH_SANDSTONE_STAIRS, Dir::E));
    }
    // Walls on the eroded footprint.
    for &(u, v) in &w {
        let Some(d) = open_side(&w, u, v, 1) else {
            continue;
        };
        let corner = open_side(&w, u, v, 2).is_some();
        let a = if matches!(d, Dir::N | Dir::S) { u } else { v };
        for h in 0..=CORNICE {
            g.set(u + OU, PT + h, v + OV, wall_block(a, h, corner));
        }
    }
    // Cornice overhang on the plinth ring, then the ceiling and the stepped stone roofs.
    for &(u, v) in &f {
        if !w.contains(&(u, v)) {
            g.set(
                u + OU,
                PT + CORNICE,
                v + OV,
                Part::Slab(SMOOTH_QUARTZ_SLAB, true),
            );
        }
    }
    roofs(&mut g, &w);
    // West entrance in the wall behind the porch (two wide).
    for v in [-1, 0] {
        for h in 0..=4 {
            g.set(-12 + OU, PT + h, v + OV, b(BLACK_STAINED_GLASS));
        }
        g.set(-12 + OU, PT + 5, v + OV, b(CHISELED_SANDSTONE));
    }
    porch_build(&mut g, &pf);
    g
}

/// Ceiling at layer 11 and a stepped hip of slabs and blocks one layer per two cells in, up to three layers.
fn roofs(g: &mut Grid, w: &HashSet<(i32, i32)>) {
    let mut depth = HashMap::new();
    let mut cur = w.clone();
    let mut k = 0;
    while !cur.is_empty() {
        for &c in &cur {
            depth.insert(c, k);
        }
        cur = erode(&cur);
        k += 1;
    }
    for (&(u, v), &k) in &depth {
        let (x, z) = (u + OU, v + OV);
        g.set(x, PT + CORNICE + 1, z, b(TRIM)); // ceiling course (wall cells: first roof course)
        if k == 0 {
            continue;
        }
        let kk = k.min(6);
        let rise = (kk + 1) / 2;
        for y in 0..rise - 1 {
            g.set(x, PT + CORNICE + 2 + y, z, b(ROOF));
        }
        let top = PT + CORNICE + 1 + rise;
        if kk % 2 == 1 {
            g.set(x, top, z, Part::Slab(SMOOTH_STONE_SLAB, false));
        } else {
            g.set(x, top, z, b(ROOF));
        }
    }
}

/// Plain entrance bay: a solid projecting block of wall with a recessed door and a flat cornice roof.
fn porch_build(g: &mut Grid, pf: &HashSet<(i32, i32)>) {
    let mut cells: Vec<(i32, i32)> = pf.iter().copied().collect();
    for v in -4..4 {
        cells.push((-13, v));
    }
    for (u, v) in cells {
        for h in 0..=6 {
            g.set(u + OU, PT + h, v + OV, b(if h == 0 { TRIM } else { WALL }));
        }
        g.set(u + OU, PT + 7, v + OV, b(TRIM));
        g.set(
            u + OU,
            PT + 8,
            v + OV,
            Part::Slab(SMOOTH_QUARTZ_SLAB, false),
        );
    }
    for v in [-1, 0] {
        for h in 1..=4 {
            g.set(-16 + OU, PT + h, v + OV, b(BLACK_STAINED_GLASS));
        }
        g.set(-16 + OU, PT + 5, v + OV, b(CHISELED_SANDSTONE));
    }
    for v in [-2, 1] {
        for h in 1..=5 {
            g.set(-16 + OU, PT + h, v + OV, b(TRIM));
        }
    }
}

// ---------------------------------------------------------------- towers (world grid)

/// Where a tower stands in the world grid after the turn.
#[derive(Clone, Copy)]
struct Site {
    cx: f64,
    cz: f64,
}

/// Tower: centre (u, v) metres from the centroid on the model axis, shaft radius and layers, helmet height,
/// octagonal base layers; `twist` for the rope-twisted shafts.
struct Tower {
    u: f64,
    v: f64,
    r: f64,
    shaft: i32,
    helmet: i32,
    base: i32,
    twist: bool,
}

const MAIN: Tower = Tower {
    u: -3.0,
    v: 0.0,
    r: 3.4,
    shaft: 4,
    helmet: 6,
    base: 1,
    twist: false,
};
const EAST: Tower = Tower {
    u: 6.5,
    v: 0.0,
    r: 2.8,
    shaft: 4,
    helmet: 5,
    base: 0,
    twist: true,
};
const WEST_N: Tower = Tower {
    u: -9.5,
    v: -4.8,
    r: 2.4,
    shaft: 5,
    helmet: 4,
    base: 0,
    twist: true,
};
const WEST_S: Tower = Tower {
    u: -9.5,
    v: 4.8,
    r: 2.4,
    shaft: 5,
    helmet: 4,
    base: 0,
    twist: true,
};

/// Fills the cells of one layer inside radius `r` (or the octagon of apothem `r`).
fn disc(g: &mut Grid, s: &Site, y: i32, r: f64, oct: bool, p: Part) {
    let reach = r.ceil() as i32 + 2;
    for z in (s.cz as i32 - reach)..=(s.cz as i32 + reach) {
        for x in (s.cx as i32 - reach)..=(s.cx as i32 + reach) {
            let (dx, dz) = (f64::from(x) + 0.5 - s.cx, f64::from(z) + 0.5 - s.cz);
            let hit = if oct {
                (0..4).all(|k| {
                    let ph = TURN_DEG.to_radians() + f64::from(k) * PI / 4.0;
                    (dx * ph.cos() + dz * ph.sin()).abs() <= r
                })
            } else {
                dx.hypot(dz) <= r
            };
            if hit {
                g.set(x, y, z, p);
            }
        }
    }
}

/// Pear-shaped helmet of base radius `r` and `h` layers from layer `y0`: bulges a little, then draws in to the tip.
fn helmet(g: &mut Grid, s: &Site, y0: i32, r: f64, h: i32) {
    let rad = |t: f64| (r * (1.0 - t.powf(1.4)) * (1.0 + 0.35 * (PI * t.powf(0.7)).sin())).max(0.4);
    for i in 0..h {
        let mid = rad((f64::from(i) + 0.5) / f64::from(h));
        // One clean ring per layer; the last layer is a slab tip.
        if i == h - 1 {
            disc(
                g,
                s,
                y0 + i,
                mid,
                false,
                Part::Slab(POLISHED_ANDESITE_SLAB, false),
            );
        } else {
            disc(g, s, y0 + i, mid, false, b(HELMET));
        }
    }
}

/// Gilt cross, one cell thick: a 3 m pole with a 3-wide bar at the second cell, arms along the x axis.
fn cross(g: &mut Grid, s: &Site, y: i32) {
    let (x, z) = (s.cx as i32, s.cz as i32);
    for dy in 0..=2 {
        g.set(x, y + dy, z, b(GOLD_BLOCK));
    }
    for d in [-1, 1] {
        g.set(x + d, y + 1, z, b(GOLD_BLOCK));
    }
}

fn tower(g: &mut Grid, s: &Site, t: &Tower) {
    let y0 = PT + CORNICE + 2;
    // Octagonal base (main tower only), then a trim ring.
    for k in 0..t.base {
        disc(
            g,
            s,
            y0 + k,
            t.r + 1.1,
            true,
            b(if k == t.base - 1 { TRIM } else { WALL }),
        );
    }
    let ys = y0 + t.base;
    disc(g, s, ys, t.r + 0.6, false, b(TRIM));
    // Shaft: a drum with windows, or a rope-twisted shaft (two strands, one turn per 8 layers).
    for k in 1..=t.shaft {
        let y = ys + k;
        for z in (s.cz as i32 - 6)..=(s.cz as i32 + 6) {
            for x in (s.cx as i32 - 6)..=(s.cx as i32 + 6) {
                let (dx, dz) = (f64::from(x) + 0.5 - s.cx, f64::from(z) + 0.5 - s.cz);
                let d = dx.hypot(dz);
                if d > t.r {
                    continue;
                }
                let ang = dz.atan2(dx);
                let p = if t.twist {
                    let phase = ang / (2.0 * PI) * 3.0 - f64::from(k) / 8.0 * 3.0;
                    b(if phase.rem_euclid(1.0) < 0.4 {
                        FLUTE
                    } else {
                        WALL
                    })
                } else if d > t.r - 1.0 && (2..t.shaft).contains(&k) {
                    // Eight windows, one cell wide, between piers.
                    let a8 = ((ang - TURN_DEG.to_radians()) / (PI / 4.0)).rem_euclid(1.0);
                    let near = a8.min(1.0 - a8) * (PI / 4.0) * d < 0.62;
                    b(if near { BLACK_STAINED_GLASS } else { WALL })
                } else {
                    b(WALL)
                };
                g.set(x, y, z, p);
            }
        }
    }
    let top = ys + t.shaft + 1;
    disc(g, s, top, t.r + 0.7, false, b(TRIM)); // cornice under the helmet
    disc(g, s, top + 1, t.r + 0.4, false, b(CHISELED_SANDSTONE));
    helmet(g, s, top + 2, t.r + 0.2, t.helmet);
    cross(g, s, top + 2 + t.helmet);
}

fn world(anchor: (f64, f64), u: f64, v: f64) -> Site {
    let (sn, cs) = TURN_DEG.to_radians().sin_cos();
    let (a, bb) = (f64::from(OU) + u - PIVOT.0, f64::from(OV) + v - PIVOT.1);
    let (wx, wz) = (anchor.0 + cs * a - sn * bb, anchor.1 + sn * a + cs * bb);
    Site {
        cx: wx.floor() + 0.5,
        cz: wz.floor() + 0.5,
    }
}

fn turned() -> (Grid, (f64, f64)) {
    let (mut g, anchor) = turn(&square(), TURN_DEG, PIVOT);
    for t in [&MAIN, &EAST, &WEST_N, &WEST_S] {
        tower(&mut g, &world(anchor, t.u, t.v), t);
    }
    (g, anchor)
}

pub fn build() -> PalettizedSchematic {
    let (g, anchor) = turned();
    debug_assert_eq!(
        anchor,
        (ANCHOR_X, ANCHOR_Z),
        "turn pivot landed elsewhere: update ANCHOR_X/Z"
    );
    finish(&g)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchor_matches_turn() {
        let (g, (ax, az)) = turned();
        let (mut xmax, mut zmax, mut ymax) = (0, 0, 0);
        for &(x, y, z) in g.cells.keys() {
            xmax = xmax.max(x);
            zmax = zmax.max(z);
            ymax = ymax.max(y);
        }
        eprintln!(
            "CURTEA anchor {ax} {az} size {xmax} {zmax} top {ymax} cells {}",
            g.cells.len()
        );
        assert_eq!((ANCHOR_X, ANCHOR_Z), (ax, az));
        assert_eq!(HEIGHT, ymax + 1 - GROUND_Y);
    }
}
