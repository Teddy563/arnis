//! The Atomium (Brussels, Q180901) at one block per metre, x east, y up, z south: nine 18 m
//! stainless-steel spheres at the corners and centre of a body-centred cube standing on one corner
//! (102 m tall, cube edge 48.5 m), 3 m tubes along the 12 edges and from the centre to the 8
//! corners, and three bipods under the lower spheres. In plan (OSM relation 19189218) the six ring spheres
//! sit at 60 degree steps around the central sphere, with one pointing due east and one due west; the three
//! lower ones (and their bipods) are at 60, 180 and 300 degrees (east toward south), as the mapped feet show.

use super::kit::*;

/// Point on the ground the model anchor is pinned to (the central sphere: centre of the six ring-sphere circles fitted to the OSM relation 19189218 outline).
pub const LAT: f64 = 50.894908;
pub const LON: f64 = 4.341532;
/// OSM elements the model replaces besides those tagged `wikidata=Q180901`.
pub const OSM_IDS: &[(&str, u64)] = &[];
/// Model XZ that lands on (`LAT`, `LON`): the central sphere.
pub const ANCHOR_X: f64 = CX;
pub const ANCHOR_Z: f64 = CZ;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 0;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 20.0;
pub const SUPPRESS_HALF_Z: f64 = 20.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 70;
pub const HEIGHT: i32 = 102;

/// Sphere diameter radius, cube edge and tube radius in metres.
const SPHERE_R: f64 = 9.0;
const EDGE: f64 = 48.5;
const TUBE_R: f64 = 1.5;
/// Height of the central sphere's centre: the bottom sphere touches the ground, 9 m radius, half the diagonal above.
const CENTRE_Y: f64 = SPHERE_R + EDGE * 0.866_025_4;
/// Model centre of the central sphere in plan.
const CX: f64 = 57.0;
const CZ: f64 = 57.0;
const SIZE: i32 = 114;
/// Bipod feet: metres beyond the sphere centre along the radial line, and either side of it.
const FOOT_OUT: f64 = 10.4;
const FOOT_SIDE: f64 = 6.3;

type V = (f64, f64, f64);

/// Centres of the eight corner spheres plus the central one (index 0).
fn centres() -> Vec<V> {
    let rise = EDGE / 3f64.sqrt(); // vertical gap between the corner levels: 28 m
    let ring = (EDGE * EDGE - rise * rise).sqrt(); // plan radius of the ring spheres
    let h = EDGE * 3f64.sqrt() / 2.0; // half the body diagonal
    let mut v = vec![
        (CX, CENTRE_Y, CZ),
        (CX, CENTRE_Y + h, CZ),
        (CX, CENTRE_Y - h, CZ),
    ];
    for i in 0..6 {
        // Upper spheres at 0, 120, 240 degrees; lower ones (with the bipods) at 60, 180, 300.
        let a = (i as f64) * 60f64.to_radians();
        let y = if i % 2 == 0 { rise / 2.0 } else { -rise / 2.0 };
        v.push((CX + ring * a.cos(), CENTRE_Y + y, CZ + ring * a.sin()));
    }
    v
}

/// The 12 edges and 8 spokes as index pairs into `centres()`.
fn tubes() -> Vec<(usize, usize)> {
    let mut t = Vec::new();
    for i in 1..9 {
        t.push((0, i)); // spokes
    }
    for k in 0..6 {
        t.push((3 + k, 3 + (k + 1) % 6)); // zigzag between upper and lower ring
        t.push((if k % 2 == 0 { 1 } else { 2 }, 3 + k)); // top to upper, bottom to lower
    }
    t
}

/// Distance from a point to the segment a-b.
fn seg_dist(p: V, a: V, b: V) -> (f64, f64) {
    let ab = (b.0 - a.0, b.1 - a.1, b.2 - a.2);
    let ap = (p.0 - a.0, p.1 - a.1, p.2 - a.2);
    let l2 = ab.0 * ab.0 + ab.1 * ab.1 + ab.2 * ab.2;
    let t = ((ap.0 * ab.0 + ap.1 * ab.1 + ap.2 * ab.2) / l2).clamp(0.0, 1.0);
    let d = (ap.0 - t * ab.0, ap.1 - t * ab.1, ap.2 - t * ab.2);
    ((d.0 * d.0 + d.1 * d.1 + d.2 * d.2).sqrt(), t * l2.sqrt())
}

fn dist(a: V, b: V) -> f64 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2) + (a.2 - b.2).powi(2)).sqrt()
}

/// A tube cell: plain stainless steel, like the real 3 m tubes.
fn tube_block(_along: f64) -> Part {
    b(IRON_BLOCK)
}

/// A sphere cell at offset `p` from its centre: one smooth stainless-steel shell (iron block), no seams or
/// stripes; the top sphere gets the restaurant window band with a calcite mullion every 20 degrees.
fn sphere_block(p: V, top: bool) -> Part {
    if top && p.1.abs() < 1.6 {
        let ang = p.2.atan2(p.0).to_degrees().rem_euclid(20.0);
        return if ang < 3.0 {
            b(CALCITE)
        } else {
            b(TINTED_GLASS)
        };
    }
    b(IRON_BLOCK)
}

/// Fills every cell within `r` of the segment a-b with `pick(distance along the segment)`.
fn cylinder(g: &mut Grid, a: V, b_: V, r: f64, pick: impl Fn(f64) -> Part) {
    let (lo, hi) = (
        (
            a.0.min(b_.0) - r - 1.0,
            a.1.min(b_.1) - r - 1.0,
            a.2.min(b_.2) - r - 1.0,
        ),
        (
            a.0.max(b_.0) + r + 1.0,
            a.1.max(b_.1) + r + 1.0,
            a.2.max(b_.2) + r + 1.0,
        ),
    );
    for x in lo.0.floor().max(0.0) as i32..=hi.0.ceil() as i32 {
        for y in lo.1.floor().max(0.0) as i32..=hi.1.ceil() as i32 {
            for z in lo.2.floor().max(0.0) as i32..=hi.2.ceil() as i32 {
                let p = (x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5);
                let (d, along) = seg_dist(p, a, b_);
                if d <= r + 0.2 {
                    g.set(x, y, z, pick(along));
                }
            }
        }
    }
}

/// The twelve edge tubes and eight spoke tubes, hollow along their axis.
fn add_tubes(g: &mut Grid, c: &[V]) {
    for (i, j) in tubes() {
        cylinder(g, c[i], c[j], TUBE_R, tube_block);
    }
}

/// One 1 m thick spherical shell; the inside is emptied, which also opens the tubes' ends into it.
fn add_sphere(g: &mut Grid, c: V, top: bool) {
    let r = SPHERE_R;
    for x in (c.0 - r - 1.0).floor() as i32..=(c.0 + r + 1.0).ceil() as i32 {
        for y in (c.1 - r - 1.0).floor() as i32..=(c.1 + r + 1.0).ceil() as i32 {
            for z in (c.2 - r - 1.0).floor() as i32..=(c.2 + r + 1.0).ceil() as i32 {
                let p = (
                    x as f64 + 0.5 - c.0,
                    y as f64 + 0.5 - c.1,
                    z as f64 + 0.5 - c.2,
                );
                let d = (p.0 * p.0 + p.1 * p.1 + p.2 * p.2).sqrt();
                if d <= r - 1.6 {
                    g.clear(x, y, z);
                } else if d <= r {
                    g.set(x, y, z, sphere_block(p, top));
                }
            }
        }
    }
}

/// Inverted-V bipod under each lower sphere: the legs lean outward to feet 10.4 m beyond the sphere centre and
/// 6.3 m either side of its radial line, where OSM maps the feet.
fn add_bipods(g: &mut Grid, c: &[V]) {
    for k in [4usize, 6, 8] {
        let s = c[k];
        let (rx, rz) = (s.0 - CX, s.2 - CZ);
        let l = rx.hypot(rz);
        let (ux, uz) = (rx / l, rz / l);
        let (tx, tz) = (-uz, ux);
        for sign in [-1.0, 1.0] {
            let top = (
                s.0 + ux * 1.5 + tx * sign * 2.0,
                s.1 - 7.5,
                s.2 + uz * 1.5 + tz * sign * 2.0,
            );
            let foot = (
                s.0 + ux * FOOT_OUT + tx * sign * FOOT_SIDE,
                1.0,
                s.2 + uz * FOOT_OUT + tz * sign * FOOT_SIDE,
            );
            cylinder(g, top, foot, 1.5, |_| b(IRON_BLOCK));
            let (fx, fz) = (foot.0.floor() as i32, foot.2.floor() as i32);
            for dx in 0..2 {
                for dz in 0..2 {
                    g.set(fx + dx, 0, fz + dz, b(SMOOTH_STONE));
                }
            }
        }
    }
}

/// Small stone pad where the bottom sphere touches the ground.
fn add_plinth(g: &mut Grid, c: V) {
    for x in 0..SIZE {
        for z in 0..SIZE {
            let d = ((x as f64 + 0.5 - c.0).powi(2) + (z as f64 + 0.5 - c.2).powi(2)).sqrt();
            if d <= 4.0 {
                g.set(
                    x,
                    0,
                    z,
                    b(if d <= 2.5 {
                        POLISHED_ANDESITE
                    } else {
                        SMOOTH_STONE
                    }),
                );
            }
        }
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    let c = centres();
    add_tubes(&mut g, &c);
    for (i, &s) in c.iter().enumerate() {
        add_sphere(&mut g, s, i == 1);
    }
    add_bipods(&mut g, &c);
    add_plinth(&mut g, c[2]);
    debug_assert!(dist(c[0], c[1]) > 0.0);
    finish(&g)
}
