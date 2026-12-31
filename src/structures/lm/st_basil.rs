//! Saint Basil's Cathedral (Moscow, Q129846) at one block per metre, x east, y up, z south.
//!
//! Ten churches on one brick basement: the central Church of the Intercession (octagon, stepped kokoshnik tiers, a tall
//! tent with a small gold onion, 65 m to the cross), four large axial churches with big patterned onion domes, four
//! small corner churches with smaller ones, the Chapel of St Basil (NE) with its own dome, the bell tower to the east
//! with a copper-green tent, and two stair towers with green tents. A low gallery runs around the basement.
//! Sizes, centres and heights of every tower and dome come from the OSM building:parts of relation 3224486 (Moscow's
//! heights above the square); the footprint is the outline of relation 3030568. Wikipedia and Wikidata give 47.5 m for the
//! tent roof and 65 m to the cross (museum figure); OSM maps 67 m including the cross.
//! The model frame is the OSM frame: model x = east + OX, model z = south + OZ (metres from the anchor point), so the
//! octagons keep their real turn of about -5 degrees (vertices at 130 degrees + n x 45, east toward south).

use super::kit::*;
use std::collections::HashSet;
use std::f64::consts::PI;

/// Point on the ground the model anchor is pinned to (centre of the cathedral, matches Wikidata P625).
pub const LAT: f64 = 55.752500;
pub const LON: f64 = 37.623056;
/// OSM elements the model replaces besides those tagged `wikidata=Q129846` (a stray building:part inside the cathedral).
pub const OSM_IDS: &[(&str, u64)] = &[("way", 227_681_971)];
/// Model XZ that lands on (`LAT`, `LON`).
pub const ANCHOR_X: f64 = OX;
pub const ANCHOR_Z: f64 = OZ;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 0;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 34.0;
pub const SUPPRESS_HALF_Z: f64 = 33.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 40;
pub const HEIGHT: i32 = 66;

/// Model cell of the anchor: x = east + OX, z = south + OZ.
const OX: f64 = 34.0;
const OZ: f64 = 30.0;

/// Turn of every octagon: a vertex at this angle (degrees from east toward south) plus multiples of 45.
const PHASE: f64 = 130.0;
/// Top of the brick basement and of the gallery roof (m above the square), from the OSM min_heights.
const BASEMENT: f64 = 7.0;
const GALLERY_ROOF: f64 = 11.0;

/// Outline of the cathedral (OSM relation 3030568), metres east / south of the anchor.
const RING: [(f64, f64); 91] = [
    (-1.2, 23.8),
    (-2.3, 21.6),
    (2.0, 19.3),
    (3.6, 18.0),
    (7.4, 19.3),
    (11.0, 17.5),
    (12.2, 13.7),
    (13.5, 13.7),
    (15.3, 12.7),
    (20.6, 10.7),
    (21.2, 10.4),
    (21.8, 10.1),
    (24.2, 9.5),
    (24.4, 10.2),
    (33.0, 7.9),
    (30.8, -0.3),
    (23.1, 1.7),
    (22.0, 0.2),
    (22.4, -1.2),
    (22.0, -2.5),
    (21.1, -3.6),
    (19.9, -3.9),
    (18.2, -3.7),
    (18.5, -5.3),
    (16.8, -8.7),
    (16.2, -8.9),
    (16.0, -10.8),
    (18.5, -12.2),
    (18.9, -13.2),
    (18.9, -15.1),
    (18.3, -16.5),
    (17.5, -17.8),
    (16.2, -18.6),
    (15.0, -18.7),
    (15.1, -19.5),
    (15.0, -20.3),
    (14.7, -21.3),
    (14.0, -22.2),
    (13.2, -22.8),
    (12.1, -23.0),
    (8.3, -20.9),
    (6.3, -24.9),
    (-0.7, -21.3),
    (1.7, -16.8),
    (-2.7, -14.5),
    (-5.6, -15.5),
    (-9.0, -13.8),
    (-10.2, -10.3),
    (-12.6, -9.9),
    (-17.5, -7.3),
    (-19.0, -10.4),
    (-18.5, -10.7),
    (-19.3, -12.4),
    (-21.1, -15.0),
    (-20.7, -15.1),
    (-21.6, -16.8),
    (-23.4, -15.9),
    (-25.9, -14.3),
    (-27.9, -13.6),
    (-27.0, -11.9),
    (-25.3, -9.3),
    (-24.6, -7.5),
    (-24.0, -7.8),
    (-23.3, -6.4),
    (-22.4, -4.8),
    (-21.9, -3.8),
    (-20.8, -1.7),
    (-20.2, -0.6),
    (-20.0, -0.1),
    (-17.7, 4.2),
    (-17.0, 4.7),
    (-18.3, 9.1),
    (-16.4, 13.0),
    (-12.2, 14.4),
    (-9.2, 19.1),
    (-6.6, 23.9),
    (-5.5, 26.0),
    (-5.9, 26.2),
    (-5.4, 27.6),
    (-5.2, 28.0),
    (-4.9, 27.8),
    (-3.8, 29.8),
    (-4.2, 30.0),
    (-3.2, 31.8),
    (-1.4, 30.8),
    (0.3, 29.5),
    (2.2, 28.7),
    (1.3, 27.0),
    (1.0, 27.2),
    (-0.0, 25.3),
    (-0.6, 23.5),
];

const BRICKS: Block = BRICK;
const TRIM: Block = QUARTZ_BLOCK;
const WINDOW: Block = TINTED_GLASS;
const GOLD: Block = GOLD_BLOCK;
const GREEN_ROOF: Block = WAXED_OXIDIZED_COPPER;

/// Onion dome profile of the four large churches: (height above the dome base, radius), 4.8 m at the bulge.
const BIG_DOME: [(f64, f64); 21] = [
    (0.0, 3.3),
    (0.5, 3.8),
    (1.0, 4.2),
    (1.5, 4.5),
    (2.0, 4.7),
    (2.5, 4.8),
    (3.0, 4.8),
    (3.5, 4.7),
    (4.0, 4.4),
    (4.5, 3.95),
    (5.0, 3.6),
    (5.5, 3.2),
    (6.0, 2.8),
    (6.5, 2.4),
    (7.0, 2.05),
    (7.5, 1.55),
    (8.0, 1.3),
    (8.5, 1.0),
    (9.0, 0.75),
    (9.5, 0.5),
    (9.8, 0.1),
];
/// The four corner churches: 6.2 m wide over a 4.8 m drum.
const SMALL_DOME: [(f64, f64); 12] = [
    (0.0, 2.4),
    (0.5, 2.5),
    (1.0, 2.7),
    (1.5, 3.0),
    (2.0, 3.1),
    (2.5, 2.9),
    (3.0, 2.3),
    (3.5, 1.6),
    (4.0, 1.0),
    (4.5, 0.7),
    (5.0, 0.35),
    (5.3, 0.1),
];
/// The chapel of St Basil: 5.5 m wide.
const CHAPEL_DOME: [(f64, f64); 10] = [
    (0.0, 2.2),
    (0.5, 2.4),
    (1.0, 2.7),
    (1.5, 2.75),
    (2.0, 2.65),
    (2.5, 2.4),
    (3.0, 1.45),
    (3.5, 0.9),
    (4.0, 0.65),
    (5.0, 0.1),
];
/// The small gold onion on the central tent (3.7 m wide).
const TENT_ONION: [(f64, f64); 11] = [
    (0.0, 1.1),
    (0.5, 1.4),
    (1.0, 1.7),
    (1.5, 1.85),
    (2.0, 1.85),
    (2.5, 1.5),
    (3.0, 1.0),
    (3.5, 0.7),
    (4.0, 0.4),
    (4.5, 0.25),
    (5.5, 0.1),
];

/// Dome colouring: stripes that twist up the dome, or diamonds.
#[derive(Clone, Copy)]
enum Pat {
    Twist(Block, Block, f64, f64),
    Diamond(Block, Block, f64, f64),
    Plain(Block),
}

/// What one cell of a tower layer is: its height layer, whether it is on the outside, and where it sits
/// around the centre (degrees from a vertex, 0..360).
struct Skin {
    y: i32,
    edge: bool,
    ang: f64,
}

impl Skin {
    /// Position within one 45 degree face sector: 0 at a vertex, 0.5 mid-face.
    fn frac(&self) -> f64 {
        (self.ang / 45.0).fract()
    }
    fn vertex(&self, w: f64) -> bool {
        self.frac() < w || self.frac() > 1.0 - w
    }
    fn mid(&self, w: f64) -> bool {
        (self.frac() - 0.5).abs() < w
    }
}

fn cell_e(x: i32) -> f64 {
    f64::from(x) + 0.5 - OX
}

fn cell_s(z: i32) -> f64 {
    f64::from(z) + 0.5 - OZ
}

fn cell_of(c: (f64, f64)) -> (i32, i32) {
    ((c.0 + OX).floor() as i32, (c.1 + OZ).floor() as i32)
}

/// Plain red brick: one wall block, the relief comes from courses and trims.
fn brick(_: &Skin) -> Part {
    b(BRICKS)
}

/// Cells whose centre lies in the regular polygon of circumradius `r` with a vertex at `phase` degrees.
fn ngon(c: (f64, f64), r: f64, sides: u32, phase: f64) -> HashSet<(i32, i32)> {
    let half = PI / f64::from(sides);
    let mut out = HashSet::new();
    let reach = r.ceil() as i32 + 1;
    let (cx, cz) = cell_of(c);
    for x in cx - reach..=cx + reach {
        for z in cz - reach..=cz + reach {
            let (de, ds) = (cell_e(x) - c.0, cell_s(z) - c.1);
            let a = (ds.atan2(de) - phase.to_radians()).rem_euclid(2.0 * half);
            if de.hypot(ds) * (a - half).cos() <= r * half.cos() {
                out.insert((x, z));
            }
        }
    }
    if out.is_empty() {
        out.insert((cx, cz));
    }
    out
}

/// Layers whose centre lies in [y0, y1).
fn layers(y0: f64, y1: f64) -> impl Iterator<Item = i32> {
    let first = (y0 - 0.5).ceil() as i32;
    (first..).take_while(move |&y| f64::from(y) + 0.5 < y1)
}

/// A solid polygonal prism from `y0` to `y1` m, each cell coloured by `skin`.
fn prism(
    g: &mut Grid,
    c: (f64, f64),
    r: f64,
    sides: u32,
    (y0, y1): (f64, f64),
    skin: &dyn Fn(&Skin) -> Part,
) {
    let cells = ngon(c, r, sides, PHASE);
    for y in layers(y0, y1) {
        for &(x, z) in &cells {
            let edge = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                .iter()
                .any(|&(dx, dz)| !cells.contains(&(x + dx, z + dz)));
            let ang = (cell_s(z) - c.1).atan2(cell_e(x) - c.0).to_degrees() - PHASE;
            g.set(
                x,
                y,
                z,
                skin(&Skin {
                    y,
                    edge,
                    ang: ang.rem_euclid(360.0),
                }),
            );
        }
    }
}

/// A thin cornice line: one ring of top slabs on the first layer of `ys` (brick inside).
fn band(g: &mut Grid, c: (f64, f64), r: f64, sides: u32, ys: (f64, f64), mat: Block) {
    let y = layers(ys.0, ys.1).next().unwrap_or(0);
    prism(g, c, r, sides, (f64::from(y), f64::from(y) + 1.0), &|k| {
        if k.edge {
            Part::Slab(mat, true)
        } else {
            b(BRICKS)
        }
    });
}

/// A brick tower layer with white pilasters on the vertices and a dark window on each face in layers `win`.
fn tower(g: &mut Grid, c: (f64, f64), r: f64, sides: u32, ys: (f64, f64), win: Option<(i32, i32)>) {
    prism(g, c, r, sides, ys, &|s| {
        if !s.edge {
            return b(BRICKS);
        }
        if s.vertex(0.06) {
            return b(TRIM);
        }
        if let Some((a, z)) = win {
            if s.y >= a && s.y <= z && s.mid(0.17) {
                return b(WINDOW);
            }
        }
        brick(s)
    });
}

/// Pointed arches (kokoshniks) on every face: base on layer `y0`, `h` layers tall, `width` m across, against the wall at
/// apothem `ra`. White rim, red field.
fn kokoshniks(g: &mut Grid, c: (f64, f64), ra: f64, y0: i32, h: i32, width: f64) {
    for k in 0..8 {
        let a = (PHASE + (f64::from(k) + 0.5) * 45.0).to_radians();
        let (u, v) = (a.cos(), a.sin());
        for dy in 0..h {
            let half = width / 2.0 * (1.0 - (f64::from(dy) / f64::from(h)).powf(1.6));
            let mut t = -half;
            while t <= half + 1e-9 {
                for rr in [ra, ra + 0.5] {
                    let (x, z) = cell_of((c.0 + u * rr - v * t, c.1 + v * rr + u * t));
                    let rim = t.abs() > half - 0.5 || dy == h - 1;
                    g.set(x, y0 + dy, z, b(if rim { TRIM } else { RED_TERRACOTTA }));
                }
                t += 0.4;
            }
        }
    }
}

fn profile(p: &[(f64, f64)], h: f64) -> Option<f64> {
    let last = p.last()?;
    if h < 0.0 || h > last.0 {
        return None;
    }
    let i = p
        .iter()
        .position(|q| q.0 >= h)
        .unwrap_or(p.len() - 1)
        .max(1);
    let (a, bb) = (p[i - 1], p[i]);
    Some(a.1 + (bb.1 - a.1) * ((h - a.0) / (bb.0 - a.0)).clamp(0.0, 1.0))
}

fn dome_block(p: Pat, theta: f64, h: f64) -> Block {
    match p {
        Pat::Plain(m) => m,
        Pat::Twist(a, bb, n, tw) => {
            if ((theta / (2.0 * PI) * n + h * tw).floor() as i64).rem_euclid(2) == 0 {
                a
            } else {
                bb
            }
        }
        Pat::Diamond(a, bb, n, k) => {
            let u = theta / (2.0 * PI) * n;
            if (((u + h * k).floor() + (u - h * k).floor()) as i64).rem_euclid(2) == 0 {
                a
            } else {
                bb
            }
        }
    }
}

/// An onion dome from layer height `y0`: radius from `prof` (scaled `rs` across, `hs` up), coloured by `pat`.
fn onion(
    g: &mut Grid,
    c: (f64, f64),
    y0: f64,
    prof: &[(f64, f64)],
    (rs, hs): (f64, f64),
    pat: Pat,
) {
    let top = prof.last().map_or(0.0, |p| p.0) * hs;
    let (cx, cz) = cell_of(c);
    for y in layers(y0, y0 + top) {
        let h = (f64::from(y) + 0.5 - y0) / hs;
        let Some(r) = profile(prof, h) else { continue };
        let r = r * rs;
        let reach = r.ceil() as i32 + 1;
        let mut any = false;
        for x in cx - reach..=cx + reach {
            for z in cz - reach..=cz + reach {
                let (de, ds) = (cell_e(x) - c.0, cell_s(z) - c.1);
                if de.hypot(ds) <= r {
                    any = true;
                    g.set(x, y, z, b(dome_block(pat, ds.atan2(de), h * hs)));
                }
            }
        }
        if !any {
            g.set(cx, y, cz, b(dome_block(pat, 0.0, h * hs)));
        }
    }
}

/// A thin copper stem of `neck` blocks from `y0` m, then a gold cross 3 blocks tall with 1-block arms.
fn finial(g: &mut Grid, c: (f64, f64), y0: f64, neck: i32) {
    let (x, z) = cell_of(c);
    let y_start = (y0 - 0.5).ceil() as i32;
    for y in y_start..y_start + neck {
        g.set(x, y, z, b(LIGHTNING_ROD));
    }
    let base = y_start + neck;
    for k in 0..3 {
        g.set(x, base + k, z, b(GOLD));
    }
    g.set(x - 1, base + 1, z, b(GOLD));
    g.set(x + 1, base + 1, z, b(GOLD));
}

/// Point in the outline.
#[allow(clippy::needless_range_loop)]
fn in_ring(e: f64, s: f64) -> bool {
    let mut inside = false;
    let mut j = RING.len() - 1;
    for i in 0..RING.len() {
        let (a, bb) = (RING[i], RING[j]);
        if (a.1 > s) != (bb.1 > s) && e < (bb.0 - a.0) * (s - a.1) / (bb.1 - a.1) + a.0 {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Distance along the outline (m) of the point on it nearest to (`e`, `s`): the rhythm of the arcade follows the wall.
fn ring_arc(e: f64, s: f64) -> f64 {
    let (mut best, mut arc, mut run) = (f64::MAX, 0.0, 0.0);
    for i in 0..RING.len() {
        let (a, bb) = (RING[i], RING[(i + 1) % RING.len()]);
        let (dx, dz) = (bb.0 - a.0, bb.1 - a.1);
        let len = dx.hypot(dz);
        let t = (((e - a.0) * dx + (s - a.1) * dz) / (len * len)).clamp(0.0, 1.0);
        let d = (e - a.0 - t * dx).hypot(s - a.1 - t * dz);
        if d < best {
            (best, arc) = (d, run + t * len);
        }
        run += len;
    }
    arc
}

/// Basement (solid brick with a white string course), the open arcade of the gallery around it and the gallery roof, all
/// on the OSM outline.
fn basement(g: &mut Grid) {
    let (x0, x1, z0, z1) = (0, 2 * OX as i32, 0, 2 * OZ as i32);
    let cells: HashSet<(i32, i32)> = (x0..x1)
        .flat_map(|x| (z0..z1).map(move |z| (x, z)))
        .filter(|&(x, z)| in_ring(cell_e(x), cell_s(z)))
        .collect();
    for &(x, z) in &cells {
        let edge = [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .iter()
            .any(|&(dx, dz)| !cells.contains(&(x + dx, z + dz)));
        let sk = |y: i32| Skin { y, edge, ang: 0.0 };
        for y in 0..layers(0.0, BASEMENT).count() as i32 {
            let part = if y <= 1 && edge {
                b(STONE_BRICKS)
            } else if y == 6 && edge {
                Part::Slab(TRIM, true)
            } else {
                brick(&sk(y))
            };
            g.set(x, y, z, part);
        }
        let top = GALLERY_ROOF as i32;
        if edge {
            // Arcade: a 1 m pier every 4 m, 3 m wide openings 3 layers tall, the top layer of each opening narrowed
            // to its middle metre like a round arch, a brick lintel above.
            let ph = (ring_arc(cell_e(x), cell_s(z)) / 4.0).fract() * 4.0;
            let pier = ph < 1.0;
            let arch = (1.5..2.5).contains(&ph);
            for y in BASEMENT as i32..top {
                let open = !pier && (y < 9 || (y == 9 && arch));
                if !open {
                    g.set(x, y, z, brick(&sk(y)));
                }
            }
        }
        g.set(
            x,
            top,
            z,
            if edge {
                Part::Slab(TRIM, false)
            } else {
                b(POLISHED_ANDESITE)
            },
        );
    }
}

/// One of the four large axial churches.
struct Big {
    c: (f64, f64),
    /// Body octagon circumradius, top of body, top of drum, dome base layer height, and the dome (across, up) scale.
    r_body: f64,
    body_top: f64,
    drum_top: f64,
    drum_r: f64,
    dome: (f64, f64),
    pat: Pat,
}

fn big_church(g: &mut Grid, s: &Big) {
    let c = s.c;
    // Lower body, the walls through the gallery, then the white string course and the main body with windows.
    tower(g, c, s.r_body + 0.4, 8, (BASEMENT, 12.5), Some((9, 10)));
    band(g, c, s.r_body + 0.55, 8, (12.5, 13.0), TRIM);
    tower(g, c, s.r_body, 8, (13.0, s.body_top - 1.0), Some((14, 16)));
    tower(g, c, s.r_body, 8, (s.body_top - 1.0, s.body_top), None);
    band(
        g,
        c,
        s.r_body + 0.5,
        8,
        (s.body_top, s.body_top + 0.7),
        TRIM,
    );
    // Kokoshnik ring around the drum, then the drum with white ribs and windows, then two cornices.
    let drum_base = s.body_top + 0.7;
    kokoshniks(g, c, s.drum_r * 0.92, drum_base.ceil() as i32, 2, 3.4);
    let ds = s.drum_r;
    prism(g, c, ds, 16, (drum_base, s.drum_top - 0.9), &|k| {
        if k.edge && k.vertex(0.07) {
            b(TRIM)
        } else if k.edge
            && k.y >= drum_base as i32 + 3
            && k.y <= drum_base as i32 + 5
            && k.mid(0.15)
        {
            b(WINDOW)
        } else {
            brick(k)
        }
    });
    band(
        g,
        c,
        ds + 0.5,
        16,
        (s.drum_top - 0.9, s.drum_top + 0.6),
        TRIM,
    );
    let dome_y = s.drum_top + 0.6;
    // The cornice is one layer; close the gap up to the first dome layer with drum brick.
    let band_y = layers(s.drum_top - 0.9, s.drum_top + 0.6)
        .next()
        .unwrap_or(0);
    let dome_first = layers(dome_y, dome_y + 1.0).next().unwrap_or(band_y + 1);
    for y in band_y + 1..dome_first {
        prism(g, c, ds, 16, (f64::from(y), f64::from(y) + 1.0), &brick);
    }
    onion(g, c, dome_y, &BIG_DOME, s.dome, s.pat);
    finial(g, c, dome_y + 9.8 * s.dome.1, 2);
}

/// One of the four small corner churches.
fn small_church(g: &mut Grid, c: (f64, f64), pat: Pat) {
    tower(g, c, 3.0, 8, (BASEMENT, 12.3), None);
    // Three stepped rows of kokoshniks around the base of the drum.
    for (r, y0, y1) in [(3.6, 12.3, 14.0), (3.2, 14.0, 15.4), (2.8, 15.4, 16.7)] {
        tower(g, c, r, 8, (y0, y1 - 1.0), None);
        band(g, c, r, 8, (y1 - 1.0, y1), TRIM);
    }
    tower(g, c, 2.33, 8, (16.7, 20.5), Some((18, 19)));
    band(g, c, 2.75, 8, (20.5, 21.0), TRIM);
    onion(g, c, 21.0, &SMALL_DOME, (1.15, 1.15), pat);
    finial(g, c, 27.0, 1);
}

/// The Chapel of St Basil, north-east.
fn chapel(g: &mut Grid, c: (f64, f64), pat: Pat) {
    tower(g, c, 2.2, 8, (BASEMENT, 10.0), Some((8, 9)));
    tower(g, c, 2.08, 8, (10.0, 13.5), Some((11, 12)));
    band(g, c, 2.35, 8, (13.5, 14.0), TRIM);
    onion(g, c, 14.0, &CHAPEL_DOME, (1.15, 1.15), pat);
    finial(g, c, 19.7, 1);
}

/// The stair towers: an octagon with a green pyramid roof.
fn stair_tower(g: &mut Grid, c: (f64, f64)) {
    tower(g, c, 2.22, 8, (BASEMENT, 13.5), Some((9, 11)));
    band(g, c, 2.45, 8, (13.0, 13.5), TRIM);
    for y in layers(13.5, 19.5) {
        let r = 2.4 * (1.0 - (f64::from(y) + 0.5 - 13.5) / 6.0).max(0.1);
        band(g, c, r, 8, (f64::from(y), f64::from(y) + 1.0), GREEN_ROOF);
    }
    let (x, z) = cell_of(c);
    g.set(x, 19, z, b(GOLD));
}

/// The bell tower: octagon base, belfry with arched openings, copper tent with a gold finial.
fn bell_tower(g: &mut Grid) {
    let c = (27.49, 5.03);
    tower(g, c, 3.74, 8, (BASEMENT, 13.6), Some((9, 12)));
    band(g, c, 4.0, 8, (13.0, 13.6), TRIM);
    // Belfry: dark openings on the faces between white corner posts.
    prism(g, c, 3.29, 8, (13.6, 20.0), &|k| {
        if !k.edge {
            return b(BRICKS);
        }
        if k.vertex(0.06) {
            return b(TRIM);
        }
        if k.y >= 15 && k.y <= 18 && k.mid(0.2) {
            return b(WINDOW);
        }
        brick(k)
    });
    band(g, c, 3.65, 8, (20.0, 20.8), TRIM);
    let base = 20.8;
    let top = 30.0;
    for y in layers(base, top) {
        let r = 3.0 - 2.7 * ((f64::from(y) + 0.5 - base) / (top - base));
        prism(g, c, r, 8, (f64::from(y), f64::from(y) + 1.0), &|k| {
            if k.edge && k.vertex(0.07) {
                b(TRIM)
            } else {
                b(GREEN_ROOF)
            }
        });
    }
    onion(
        g,
        c,
        30.0,
        &[(0.0, 0.5), (0.6, 0.75), (1.4, 0.6), (2.4, 0.1)],
        (1.0, 1.0),
        Pat::Plain(GOLD),
    );
    finial(g, c, 32.4, 1);
}

/// The central Church of the Intercession: octagon body, kokoshnik tiers, the drum and the tall slim tent.
fn central(g: &mut Grid) {
    let c = (0.45, 1.6);
    tower(g, c, 8.0, 8, (BASEMENT, 12.5), Some((9, 10)));
    band(g, c, 8.4, 8, (12.5, 13.0), TRIM);
    tower(g, c, 8.0, 8, (13.0, 15.5), Some((13, 14)));
    band(g, c, 8.3, 8, (15.5, 16.5), TRIM);
    kokoshniks(g, c, 7.0, 17, 2, 5.5);
    tower(g, c, 7.46, 8, (16.5, 21.0), Some((18, 20)));
    band(g, c, 7.8, 8, (21.0, 22.0), TRIM);
    tower(g, c, 6.84, 8, (22.0, 27.5), Some((24, 26)));
    tower(g, c, 7.0, 8, (27.5, 29.7), None);
    band(g, c, 7.4, 8, (27.5, 28.0), TRIM);
    // Stepped tiers of kokoshniks hugging the drum.
    for (r, y0, y1, ra, kh) in [
        (6.4, 29.7, 32.2, 5.9, 2),
        (5.9, 32.2, 33.4, 5.4, 1),
        (5.4, 33.4, 34.4, 4.9, 1),
        (5.0, 34.4, 35.2, 4.6, 0),
    ] {
        tower(g, c, r, 8, (y0, y1), None);
        if kh > 0 {
            kokoshniks(g, c, ra, y1.ceil() as i32 - kh, kh, 3.6);
        }
    }
    prism(g, c, 4.7, 16, (29.7, 40.4), &|k| {
        if k.edge && k.vertex(0.07) {
            b(TRIM)
        } else if k.edge && k.y >= 36 && k.y <= 38 && k.mid(0.15) {
            b(WINDOW)
        } else {
            brick(k)
        }
    });
    band(g, c, 5.4, 16, (40.4, 41.0), TRIM);
    // The tent: octagon shrinking to the lantern, thin white ribs on the vertices.
    let (t0, t1, r0) = (41.0, 56.0, 4.0);
    for y in layers(t0, t1) {
        let r = (r0 * (1.0 - (f64::from(y) + 0.5 - t0) / (t1 - t0))).max(0.3);
        prism(g, c, r, 8, (f64::from(y), f64::from(y) + 1.0), &|k| {
            if k.edge && r > 1.2 && k.vertex(0.1) {
                b(TRIM)
            } else {
                b(BRICKS)
            }
        });
    }
    prism(g, c, 1.1, 8, (55.0, 57.0), &|k| {
        if k.y == 55 {
            b(WINDOW)
        } else {
            b(TRIM)
        }
    });
    onion(g, c, 57.0, &TENT_ONION, (0.9, 0.9), Pat::Plain(GOLD));
    finial(g, c, 62.0, 1);
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    basement(&mut g);
    central(&mut g);
    let red_white = Pat::Twist(RED_CONCRETE, WHITE_CONCRETE, 8.0, 0.25);
    let green_yellow = Pat::Diamond(GREEN_CONCRETE, YELLOW_CONCRETE, 8.0, 0.5);
    let blue_white = Pat::Diamond(BLUE_CONCRETE, WHITE_CONCRETE, 8.0, 0.5);
    let green_orange = Pat::Twist(GREEN_CONCRETE, ORANGE_CONCRETE, 8.0, 0.25);
    // The four large axial churches (OSM centres).
    let big = |c, r_body, body_top, drum_top, drum_r, dome, pat| Big {
        c,
        r_body,
        body_top,
        drum_top,
        drum_r,
        dome,
        pat,
    };
    for s in [
        big(
            (13.33, -4.86),
            4.23,
            19.0,
            26.4,
            3.6,
            (1.1, 1.2),
            green_yellow,
        ),
        big((-5.29, -10.5), 4.23, 19.0, 26.4, 3.6, (1.1, 1.2), red_white),
        big(
            (7.0, 14.05),
            4.23,
            19.0,
            26.4,
            3.6,
            (1.1, 1.2),
            green_orange,
        ),
        big(
            (-12.57, 8.61),
            3.96,
            20.0,
            28.3,
            3.4,
            (1.0, 1.1),
            blue_white,
        ),
    ] {
        big_church(&mut g, &s);
    }
    // The four small corner churches.
    small_church(
        &mut g,
        (4.76, -8.87),
        Pat::Twist(BLUE_CONCRETE, WHITE_CONCRETE, 8.0, 0.3),
    );
    small_church(
        &mut g,
        (11.62, 4.35),
        Pat::Twist(GREEN_CONCRETE, YELLOW_CONCRETE, 8.0, 0.3),
    );
    small_church(
        &mut g,
        (-10.4, -1.06),
        Pat::Diamond(RED_CONCRETE, WHITE_CONCRETE, 8.0, 0.6),
    );
    small_church(
        &mut g,
        (-3.55, 12.12),
        Pat::Diamond(GREEN_CONCRETE, ORANGE_CONCRETE, 8.0, 0.6),
    );
    chapel(
        &mut g,
        (11.6, -12.56),
        Pat::Diamond(YELLOW_CONCRETE, ORANGE_CONCRETE, 8.0, 0.6),
    );
    bell_tower(&mut g);
    stair_tower(&mut g, (-23.11, -12.13));
    stair_tower(&mut g, (-1.89, 27.51));
    finish(&g)
}
