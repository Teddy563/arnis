//! Biserica Trei Ierarhi (Church of the Three Hierarchs, Iasi; the OSM way carrying Q668463 is the church itself),
//! at one block per metre, x east, y up, z south. Built 1637-1639 for Vasile Lupu.
//!
//! Real size: the mapped outline (OSM way 42251470) is about 33 m long and 9 to 11 m wide; the exact measured length,
//! width and tower heights are not given on Wikipedia/Wikidata/monumenteiasi.ro, so the footprint comes from OSM and the
//! heights are estimates (walls about 10 m, naos tower about 35 m, pronaos tower about 31 m).
//! Sources for the form: en/ro Wikipedia "Trei Ierarhi Monastery"; djc.monumenteiasi.ro/monument_de_arhitectura.php?id=314
//! (triconic plan with polygonal outer apses, narthex, pronaos, naos and altar of one width, towers over the pronaos and
//! the naos, limestone ashlar, about thirty carved bands covering every facade from the plinth to the cornice).
//! Parts: plinth, walls of banded carved stone lace (chiseled/cut/smooth sandstone courses with a checker of carved
//! cells and polished-andesite recesses), tall narrow windows, doors, polygonal altar apse and the two shallow side
//! apses of the naos, hipped dark grey roof (blocks and slabs), two octagonal drum towers on two-tier star bases with steep dark pyramids and iron crosses.
//! Built square in its own frame (altar east on +x), then turned onto the outline's bearing.

use super::kit::*;
use std::collections::HashSet;

/// Point on the ground the model anchor is pinned to: the centroid of the outline (OSM way 42251470).
pub const LAT: f64 = 47.1596923;
pub const LON: f64 = 27.5844678;
/// OSM elements the model replaces besides those tagged `wikidata=Q668463`.
pub const OSM_IDS: &[(&str, u64)] = &[];
/// Model XZ that lands on (`LAT`, `LON`) (the turn pivot, checked by the test).
pub const ANCHOR_X: f64 = 19.0;
pub const ANCHOR_Z: f64 = 11.0;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 2.0;
pub const SUPPRESS_HALF_Z: f64 = 2.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 20;
pub const HEIGHT: i32 = 41;

/// Bearing (degrees clockwise from east toward south) of the model's +x axis: the outline's long sides run at
/// -20.7 and -25.7 deg (west end to the south, altar to the east-north-east).
const TURN_DEG: f64 = -22.0;
/// Centre of the footprint in the square frame (cell corner coordinates), where the turn is pivoted.
const PIVOT: (f64, f64) = (OU as f64, OV as f64);
/// Cell offsets that put the outline centre at the origin of the grid's positive quadrant.
const OU: i32 = 18;
const OV: i32 = 8;

/// Wall height: plinth layer 0, walls from layer 1 up to the cornice course at `CORNICE`.
const CORNICE: i32 = 11;
/// Layer of the twisted cable band at mid-height of the wall.
const CABLE: i32 = 6;
/// Round tower on the roof: centre (u, v) in metres from the outline centre, radius, drum top, cone height, finial.
struct Tower {
    u: f64,
    r: f64,
    drum_top: i32,
    cone: i32,
}
const NAOS: Tower = Tower {
    u: 0.0,
    r: 3.4,
    drum_top: 25,
    cone: 11,
};
const PRONAOS: Tower = Tower {
    u: -8.5,
    r: 2.7,
    drum_top: 22,
    cone: 9,
};
/// Axis of the building across its width (centre line is at v = -0.5 m).
const VC: f64 = -0.5;

/// Footprint cells (u, v), cell coordinates around the outline centre: the 9 m wide body from the narthex to the
/// altar, the naos side apses and the tapering altar apse.
fn footprint() -> HashSet<(i32, i32)> {
    let mut f = HashSet::new();
    for u in -17..=11 {
        for v in -5..=3 {
            f.insert((u, v));
        }
    }
    // Side apses of the naos (trefoil plan), one row deep, faceted.
    for u in -2..=2 {
        f.insert((u, -6));
        f.insert((u, 4));
    }
    // Altar apse: three faces narrowing to 4 m.
    for (u, v0, v1) in [(12, -4, 3), (13, -3, 2), (14, -3, 2), (15, -2, 1)] {
        for v in v0..=v1 {
            f.insert((u, v));
        }
    }
    f
}

/// Sandstone-family course for a facade layer `y`: about thirty horizontal registers of carved bands, the same all
/// along the wall (so a turned facade shows clean rows). `a` only alternates inside the mid-height cable band.
fn lace(a: i32, y: i32) -> Block {
    if y == CABLE {
        // Twisted torus (cable) band: pairs of light and shaded blocks.
        return if a.rem_euclid(2) == 0 {
            SANDSTONE
        } else {
            CUT_SANDSTONE
        };
    }
    match y.rem_euclid(6) {
        0 => CHISELED_SANDSTONE,
        1 => SMOOTH_SANDSTONE,
        2 => CUT_SANDSTONE,
        3 => POLISHED_ANDESITE, // dark recessed course
        4 => CUT_SANDSTONE,
        _ => SMOOTH_SANDSTONE,
    }
}

/// Direction of the first empty horizontal neighbour of a footprint cell, if any.
fn open_side(f: &HashSet<(i32, i32)>, u: i32, v: i32) -> Option<Dir> {
    Dir::ALL.into_iter().find(|d| {
        let (dx, dz) = d.step();
        !f.contains(&(u + dx, v + dz))
    })
}

/// Plinth, walls with banded lace, windows and doors.
fn walls(g: &mut Grid, f: &HashSet<(i32, i32)>) {
    for &(u, v) in f {
        g.set(u + OU, 0, v + OV, b(POLISHED_ANDESITE));
        let Some(d) = open_side(f, u, v) else {
            continue;
        };
        let along = if matches!(d, Dir::N | Dir::S) { u } else { v };
        for y in 1..=CORNICE {
            let mut p = if y == 1 {
                b(STONE_BRICKS)
            } else if y == CORNICE {
                b(CHISELED_SANDSTONE)
            } else {
                b(lace(along + u + v, y))
            };
            // Tall slit windows, one in four, between plinth and the carved cornice bands.
            let corner = Dir::ALL
                .iter()
                .filter(|dd| {
                    let (dx, dz) = dd.step();
                    !f.contains(&(u + dx, v + dz))
                })
                .count()
                > 1;
            if !corner && along.rem_euclid(4) == 1 && (4..=8).contains(&y) {
                p = Part::Joined(GLASS_PANE);
            } else if !corner && along.rem_euclid(4) == 1 && y == 9 {
                p = b(POLISHED_ANDESITE);
            }
            g.set(u + OU, y, v + OV, p);
        }
    }
    // West door of the narthex (two wide) and the north and south doors.
    for v in [-2, -1] {
        for y in 1..=3 {
            g.clear(-17 + OU, y, v + OV);
        }
        g.set(-17 + OU, 4, v + OV, b(CHISELED_SANDSTONE));
    }
    for (v, d) in [(-5, -1), (3, 1)] {
        let _ = d;
        for y in 1..=3 {
            g.clear(-13 + OU, y, v + OV);
        }
    }
}

/// Hipped roof from full blocks and slabs (no stairs, so the turn keeps it clean): each cell rises half a block
/// per cell of distance from the eaves.
fn roof(g: &mut Grid, f: &HashSet<(i32, i32)>) {
    let mut level: std::collections::HashMap<(i32, i32), i32> = std::collections::HashMap::new();
    let mut cur = f.clone();
    let mut k = 1;
    while !cur.is_empty() {
        for &c in &cur {
            level.insert(c, k);
        }
        cur = cur
            .iter()
            .copied()
            .filter(|&(u, v)| open_side(&cur, u, v).is_none())
            .collect();
        k += 1;
    }
    for (&(u, v), &k) in &level {
        let top = CORNICE + 1 + k / 2;
        for y in CORNICE + 1..top {
            g.set(u + OU, y, v + OV, b(ROOF));
        }
        if k % 2 == 1 {
            g.set(u + OU, top, v + OV, Part::Slab(ROOF, false));
        } else {
            g.set(u + OU, top, v + OV, b(ROOF));
        }
    }
}

/// Colour of all roofs: dark grey metal sheeting.
const ROOF: Block = DEEPSLATE_TILES;

/// Where a tower stands in the world grid after the turn.
#[derive(Clone, Copy)]
struct Site {
    cx: f64,
    cz: f64,
    off: f64,
}

/// Octagon of apothem `a` turned by `off` radians, around the cell centre.
fn octagon(s: &Site, x: i32, z: i32, a: f64) -> bool {
    let (dx, dz) = (f64::from(x) + 0.5 - s.cx, f64::from(z) + 0.5 - s.cz);
    (0..4).all(|k| {
        let ph = s.off + f64::from(k) * std::f64::consts::FRAC_PI_4;
        (dx * ph.cos() + dz * ph.sin()).abs() <= a
    })
}

/// Eight-pointed star with outer radius `r`, inner 0.74 r, one point on the angle `off`.
fn star(s: &Site, x: i32, z: i32, r: f64) -> bool {
    let (dx, dz) = (f64::from(x) + 0.5 - s.cx, f64::from(z) + 0.5 - s.cz);
    let th = (dz.atan2(dx) - s.off).rem_euclid(std::f64::consts::FRAC_PI_4)
        / std::f64::consts::FRAC_PI_4;
    let tri = (th - 0.5).abs() * 2.0;
    dx.hypot(dz) <= r * (0.74 + 0.26 * tri)
}

/// Fills a layer with the cells of `shape` inside the tower's box.
fn layer(g: &mut Grid, s: &Site, y: i32, reach: i32, shape: impl Fn(i32, i32) -> bool, p: Part) {
    for z in (s.cz as i32 - reach)..=(s.cz as i32 + reach) {
        for x in (s.cx as i32 - reach)..=(s.cx as i32 + reach) {
            if shape(x, z) {
                g.set(x, y, z, p);
            }
        }
    }
}

/// A tower drawn in the world grid: two-tier star base, octagonal lace drum with slit windows, a cornice and a
/// steep dark pyramid with a gold ball and an iron cross.
fn tower(g: &mut Grid, s: &Site, t: &Tower) {
    let reach = (t.r * 1.5).ceil() as i32 + 2;
    let apo = t.r - 0.2;
    // Star base: lower tier, then the upper tier turned half a point.
    let s2 = Site {
        off: s.off + std::f64::consts::FRAC_PI_8,
        ..*s
    };
    for y in CORNICE + 1..=CORNICE + 4 {
        layer(
            g,
            s,
            y,
            reach,
            |x, z| star(s, x, z, t.r + 1.0),
            b(if y == CORNICE + 4 {
                CHISELED_SANDSTONE
            } else {
                lace(0, y)
            }),
        );
    }
    for y in CORNICE + 5..=CORNICE + 7 {
        layer(
            g,
            s,
            y,
            reach,
            |x, z| star(&s2, x, z, t.r + 0.4),
            b(if y == CORNICE + 7 {
                CHISELED_SANDSTONE
            } else {
                lace(0, y)
            }),
        );
    }
    // Drum.
    for y in CORNICE + 8..=t.drum_top {
        let window = (t.drum_top - 7..=t.drum_top - 3).contains(&y);
        for z in (s.cz as i32 - reach)..=(s.cz as i32 + reach) {
            for x in (s.cx as i32 - reach)..=(s.cx as i32 + reach) {
                if !octagon(s, x, z, apo) {
                    continue;
                }
                let (dx, dz) = (f64::from(x) + 0.5 - s.cx, f64::from(z) + 0.5 - s.cz);
                // Window on the middle of each face: cell nearest the face axis, rim cells only.
                let rim = !octagon(s, x + 1, z, apo - 0.9)
                    || !octagon(s, x - 1, z, apo - 0.9)
                    || !octagon(s, x, z + 1, apo - 0.9)
                    || !octagon(s, x, z - 1, apo - 0.9);
                let on_axis = (0..8).any(|k| {
                    let ph = s.off + f64::from(k) * std::f64::consts::FRAC_PI_4;
                    (dx * ph.sin() - dz * ph.cos()).abs() < 0.55
                        && dx * ph.cos() + dz * ph.sin() > 0.0
                });
                let p = if window && rim && on_axis {
                    Part::Joined(GRAY_STAINED_GLASS_PANE)
                } else {
                    b(lace(0, y))
                };
                g.set(x, y, z, p);
            }
        }
    }
    // Cornice ring, then the pyramid.
    let ring = t.drum_top + 1;
    layer(
        g,
        s,
        ring,
        reach,
        |x, z| octagon(s, x, z, apo + 0.7),
        b(CHISELED_SANDSTONE),
    );
    let base = ring + 1;
    // Cone: full blocks inside the radius at the layer top, a bottom slab where the half-step radius still reaches.
    let r0 = apo + 0.1;
    let cone_h = f64::from(t.cone);
    let rad = |t: f64| (r0 * (1.0 - t / cone_h) + 0.4).max(0.0);
    for i in 0..t.cone {
        let (r_top, r_mid) = (rad(f64::from(i + 1)), rad(f64::from(i) + 0.5));
        let disc = |x: i32, z: i32, r: f64| {
            (f64::from(x) + 0.5 - s.cx).hypot(f64::from(z) + 0.5 - s.cz) <= r
        };
        layer(
            g,
            s,
            base + i,
            reach,
            |x, z| disc(x, z, r_mid),
            Part::Slab(ROOF, false),
        );
        layer(g, s, base + i, reach, |x, z| disc(x, z, r_top), b(ROOF));
    }
    let (x, z) = (s.cx as i32, s.cz as i32);
    let top = base + t.cone;
    g.set(x, top, z, b(GOLD_BLOCK));
    for y in top + 1..=top + 3 {
        g.set(x, y, z, Part::Joined(IRON_BARS));
    }
}

fn square() -> Grid {
    let f = footprint();
    let mut g = Grid::default();
    walls(&mut g, &f);
    roof(&mut g, &f);
    g
}

fn turned() -> (Grid, (f64, f64)) {
    let (mut g, anchor) = turn(&square(), TURN_DEG, PIVOT);
    let (sn, cs) = TURN_DEG.to_radians().sin_cos();
    // Towers are radially symmetric: drawn straight into the world grid at the turned centres.
    for t in [&PRONAOS, &NAOS] {
        let (a, bb) = (OU as f64 + t.u - PIVOT.0, OV as f64 + VC - PIVOT.1);
        let (wx, wz) = (anchor.0 + cs * a - sn * bb, anchor.1 + sn * a + cs * bb);
        let s = Site {
            cx: wx.floor() + 0.5,
            cz: wz.floor() + 0.5,
            off: TURN_DEG.to_radians(),
        };
        tower(&mut g, &s, t);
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
            "TREI anchor {ax} {az} size {xmax} {zmax} top {ymax} cells {}",
            g.cells.len()
        );
        assert_eq!((ANCHOR_X, ANCHOR_Z), (ax, az));
        assert_eq!(HEIGHT, ymax + 1 - GROUND_Y);
    }
}
