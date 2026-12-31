//! Hanul lui Manuc (Manuc's Inn, Old Town, Bucharest, Q1159652) at one block per metre, x east, y up, z south.
//!
//! The 1808 caravanserai of Manuc Bei (Wikipedia "Manuc's Inn": built 1808 as a khan, "massive, multiply balconied"
//! courtyard; OSM relation 19803024: building:levels 2, hipped roof, white walls, brick, LMI B-II-m-A-18788).
//! Real plan: the OSM multipolygon (outer ring 70.7 x 61.9 m on a bearing of ~10 deg, inner ring = the courtyard,
//! about 45 x 26 m), embedded below in metres east / south of the site point. Two storeys around the courtyard:
//! ground-floor stone arcades, an upper wooden gallery (dark-oak columns, spruce railings) facing the courtyard,
//! whitewashed outer walls with windows, a steep dark-brown wooden-shingle hipped roof, a carriage gate on the north side.
//! The plan is rasterised in a frame turned `TURN_DEG` from east-west, then turned onto its real bearing with
//! `kit::turn`. Heights: ground storey 4 m, upper storey 5 m, eaves 10 m, ridges ~19 m (OSM roof parts of the
//! neighbouring wing: height 12.5 m + 3.5 m roof; the heights are estimates, no source gives the inn's height).

use super::kit::*;

/// Point on the ground the model anchor is pinned to (the OSM site point, inside the courtyard).
pub const LAT: f64 = 44.429556;
pub const LON: f64 = 26.102050;
/// OSM elements the model replaces besides those tagged `wikidata=Q1159652` (the multipolygon's outer and inner way).
pub const OSM_IDS: &[(&str, u64)] = &[("way", 1448236124), ("way", 1448236123)];
/// Model XZ that lands on (`LAT`, `LON`).
pub const ANCHOR_X: f64 = 31.0;
pub const ANCHOR_Z: f64 = 29.0;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 8.0;
pub const SUPPRESS_HALF_Z: f64 = 8.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 65;
pub const HEIGHT: i32 = 19;

/// Bearing of the plan's long axis, degrees clockwise from east (south edge 7.9, min-rectangle 10.4).
const TURN_DEG: f64 = 9.0;
/// Frame origin: the pivot (the site point) sits here in the square frame.
const PIVOT: f64 = 100.0;
/// Cells of the square working frame.
const N: usize = 220;

/// OSM outer ring (east, south) in metres from the site point.
const OUTER: &[(f64, f64)] = &[
    (39.0, 39.1),
    (-28.6, 29.7),
    (-29.4, 29.3),
    (-29.6, 28.8),
    (-29.6, 28.1),
    (-20.5, -9.8),
    (-20.1, -10.4),
    (-19.6, -10.8),
    (-18.9, -10.8),
    (-16.0, -10.3),
    (-15.3, -10.4),
    (-15.0, -10.7),
    (-13.6, -25.7),
    (-13.2, -26.5),
    (-12.5, -27.2),
    (-11.5, -27.5),
    (4.1, -26.0),
    (4.9, -25.5),
    (5.5, -24.9),
    (5.5, -24.0),
    (5.2, -21.2),
    (5.7, -20.7),
    (8.3, -20.4),
    (10.6, -20.1),
    (11.2, -20.4),
    (11.8, -23.8),
    (12.3, -24.6),
    (13.0, -25.0),
    (14.2, -25.0),
    (22.8, -23.7),
    (50.1, -14.7),
    (45.0, 7.5),
    (45.5, 7.6),
    (42.2, 25.7),
    (41.3, 25.6),
];
/// OSM inner ring: the courtyard.
const COURT: &[(f64, f64)] = &[
    (32.4, 23.9),
    (36.6, -1.0),
    (30.4, -3.4),
    (29.7, -1.6),
    (25.8, -3.2),
    (26.4, -4.9),
    (18.8, -7.6),
    (9.7, -9.0),
    (7.1, -9.3),
    (4.3, -9.8),
    (3.8, -9.5),
    (3.5, -7.1),
    (3.3, -6.5),
    (2.9, -6.2),
    (2.3, -6.0),
    (-5.9, -6.5),
    (-6.4, -6.2),
    (-6.6, -5.8),
    (-8.2, 0.9),
    (-12.1, 17.1),
    (-12.0, 17.6),
    (-11.6, 17.9),
    (2.4, 19.7),
    (2.8, 16.9),
    (3.3, 16.4),
    (3.9, 16.2),
    (8.2, 16.8),
    (8.7, 17.2),
    (9.0, 17.9),
    (8.9, 20.8),
];

/// Vertical layout (model layers).
const FLOOR: i32 = 1; // ground floor slab, at ground level
const G0: i32 = 2; // first ground-storey layer
const SLAB: i32 = 6; // upper floor
const U0: i32 = 7; // first upper-storey layer
const CORNICE: i32 = 10; // top wall course
const EAVE: i32 = 11; // roof starts
/// Roof height at the ridge in half blocks (ridge about 9 m above the eave).
const RIDGE_HALF: i32 = 18;
/// Roof rise per cell of run: 45 degrees.
const SLOPE: f64 = 1.0;

/// Plaster of the outer walls: one white block (a whitewash colour, no mixing).
const PLASTER: Block = WHITE_CONCRETE;

/// Point in polygon (even-odd) in the frame.
fn inside(poly: &[(f64, f64)], u: f64, v: f64) -> bool {
    let mut c = false;
    let mut k = poly.len() - 1;
    for m in 0..poly.len() {
        let (a, b) = (poly[m], poly[k]);
        if (a.1 > v) != (b.1 > v) && u < (b.0 - a.0) * (v - a.1) / (b.1 - a.1) + a.0 {
            c = !c;
        }
        k = m;
    }
    c
}

/// The plan in the square frame: cell classes and distances.
struct Plan {
    bld: Vec<bool>,
    /// 4-neighbour and 8-neighbour distances to the outside and to the courtyard (1 = next to it).
    out4: Vec<u16>,
    out8: Vec<u16>,
    ct4: Vec<u16>,
    ct8: Vec<u16>,
    /// Distance to the nearest eave line, blurred so small kinks of the mapped outline do not reach the roof.
    ridge: Vec<f32>,
}

fn idx(i: i32, j: i32) -> Option<usize> {
    (0..N as i32)
        .contains(&i)
        .then_some(())
        .and((0..N as i32).contains(&j).then_some(()))
        .map(|()| j as usize * N + i as usize)
}

/// Breadth-first distance from the `src` cells (distance 0).
fn dist(src: &[bool], eight: bool) -> Vec<u16> {
    let mut d = vec![u16::MAX; N * N];
    let mut q = std::collections::VecDeque::new();
    for (k, &s) in src.iter().enumerate() {
        if s {
            d[k] = 0;
            q.push_back((k % N, k / N));
        }
    }
    while let Some((i, j)) = q.pop_front() {
        let dk = d[j * N + i];
        for dj in -1i32..=1 {
            for di in -1i32..=1 {
                if (di == 0 && dj == 0) || (!eight && di != 0 && dj != 0) {
                    continue;
                }
                if let Some(n) = idx(i as i32 + di, j as i32 + dj) {
                    if d[n] == u16::MAX {
                        d[n] = dk + 1;
                        q.push_back((n % N, n / N));
                    }
                }
            }
        }
    }
    d
}

/// Euclidean distance between cell centres to the nearest `src` cell, searched within 12 cells.
fn euclid(src: &[bool]) -> Vec<f32> {
    const R: i32 = 12;
    let mut d = vec![99.0f32; N * N];
    for j in 0..N as i32 {
        for i in 0..N as i32 {
            let k = j as usize * N + i as usize;
            let mut best = 99.0f32;
            for dj in -R..=R {
                for di in -R..=R {
                    if idx(i + di, j + dj).is_some_and(|n| src[n]) {
                        best = best.min(((di * di + dj * dj) as f32).sqrt());
                    }
                }
            }
            d[k] = best;
        }
    }
    d
}

/// Box blur of a field with the given radius (cells).
fn blur(f: &[f32], r: i32) -> Vec<f32> {
    let mut out = vec![0.0f32; N * N];
    for j in 0..N as i32 {
        for i in 0..N as i32 {
            let (mut sum, mut n) = (0.0f32, 0.0f32);
            for dj in -r..=r {
                for di in -r..=r {
                    if let Some(k) = idx(i + di, j + dj) {
                        sum += f[k];
                        n += 1.0;
                    }
                }
            }
            out[j as usize * N + i as usize] = sum / n;
        }
    }
    out
}

/// The OSM plan carried into the frame (inverse of the turn: u = c x + s z, v = -s x + c z).
fn plan() -> Plan {
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    let frame = |ring: &[(f64, f64)]| -> Vec<(f64, f64)> {
        ring.iter()
            .map(|&(x, z)| (c * x + s * z + PIVOT, -s * x + c * z + PIVOT))
            .collect()
    };
    let (outer, court) = (frame(OUTER), frame(COURT));
    let mut in_out = vec![false; N * N];
    let mut in_ct = vec![false; N * N];
    for j in 0..N {
        for i in 0..N {
            let (u, v) = (i as f64 + 0.5, j as f64 + 0.5);
            in_out[j * N + i] = inside(&outer, u, v);
            in_ct[j * N + i] = inside(&court, u, v);
        }
    }
    Plan::from_masks(&in_out, &in_ct)
}

/// Roof plan of a turned model: its ground-floor cells are the building, the empty cells the outer ring
/// cannot be reached from the border are the courtyard.
fn plan_of(g: &Grid) -> Plan {
    let mut bld = vec![false; N * N];
    for &(x, y, z) in g.cells.keys() {
        if y == FLOOR {
            bld[z as usize * N + x as usize] = true;
        }
    }
    let mut outside = vec![false; N * N];
    let mut q = std::collections::VecDeque::from([(0usize, 0usize)]);
    outside[0] = true;
    while let Some((i, j)) = q.pop_front() {
        for (di, dj) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
            if let Some(n) = idx(i as i32 + di, j as i32 + dj) {
                if !bld[n] && !outside[n] {
                    outside[n] = true;
                    q.push_back((n % N, n / N));
                }
            }
        }
    }
    let in_out: Vec<bool> = (0..N * N).map(|k| bld[k] || !outside[k]).collect();
    let in_ct: Vec<bool> = (0..N * N).map(|k| !bld[k] && !outside[k]).collect();
    Plan::from_masks(&in_out, &in_ct)
}

impl Plan {
    fn from_masks(in_out: &[bool], in_ct: &[bool]) -> Plan {
        let outside: Vec<bool> = in_out.iter().map(|&o| !o).collect();
        let (eo, ec) = (euclid(&outside), euclid(in_ct));
        Plan {
            ridge: blur(&(0..N * N).map(|k| eo[k].min(ec[k])).collect::<Vec<_>>(), 3),
            out4: dist(&outside, false),
            out8: dist(&outside, true),
            ct4: dist(in_ct, false),
            ct8: dist(in_ct, true),
            bld: (0..N * N).map(|k| in_out[k] && !in_ct[k]).collect(),
        }
    }
    fn is(&self, i: i32, j: i32) -> bool {
        idx(i, j).is_some_and(|k| self.bld[k])
    }
    fn o4(&self, i: i32, j: i32) -> u16 {
        idx(i, j).map_or(0, |k| self.out4[k])
    }
    fn o8(&self, i: i32, j: i32) -> u16 {
        idx(i, j).map_or(0, |k| self.out8[k])
    }
    fn c4(&self, i: i32, j: i32) -> u16 {
        idx(i, j).map_or(0, |k| self.ct4[k])
    }
    fn c8(&self, i: i32, j: i32) -> u16 {
        idx(i, j).map_or(0, |k| self.ct8[k])
    }
    /// Outer wall cell (closed at convex corners).
    fn outer_wall(&self, i: i32, j: i32) -> bool {
        self.o4(i, j) == 1 || (self.o4(i, j) == 2 && self.o8(i, j) == 1)
    }
    /// Cell on the courtyard edge (the arcade / gallery line).
    fn court_line(&self, i: i32, j: i32) -> bool {
        self.c4(i, j) == 1 || (self.c4(i, j) == 2 && self.c8(i, j) == 1)
    }
    /// Which way a facade at (i, j) runs: along x (its neighbour toward `near` lies north or south) or along z.
    /// Returns the coordinate along the facade.
    fn along(&self, i: i32, j: i32, outward: bool) -> i32 {
        let val = |a: i32, b: i32| {
            if outward {
                self.o4(a, b)
            } else {
                self.c4(a, b)
            }
        };
        let here = val(i, j);
        let ns = val(i, j - 1) < here || val(i, j + 1) < here;
        if ns {
            i
        } else {
            j
        }
    }
    /// Distance (cells) to the nearest eave line (outside or courtyard) at frame point (u, v), bilinear so the
    /// contours stay straight and smooth.
    fn eave_dist(&self, u: f64, v: f64) -> f64 {
        let (fu, fv) = (u - 0.5, v - 0.5);
        let (i0, j0) = (fu.floor() as i32, fv.floor() as i32);
        let (tu, tv) = (fu - f64::from(i0), fv - f64::from(j0));
        let at = |i: i32, j: i32| f64::from(idx(i, j).map_or(0.0, |k| self.ridge[k]));
        let top = at(i0, j0) * (1.0 - tu) + at(i0 + 1, j0) * tu;
        let bottom = at(i0, j0 + 1) * (1.0 - tu) + at(i0 + 1, j0 + 1) * tu;
        top * (1.0 - tv) + bottom * tv
    }
}

/// Foundations, floors and storey slab of every building cell.
fn floors(g: &mut Grid, p: &Plan, cells: &[(i32, i32)]) {
    for &(i, j) in cells {
        g.set(i, FLOOR - 1, j, b(STONE_BRICKS));
        let gallery = p.c4(i, j) <= 3;
        g.set(
            i,
            FLOOR,
            j,
            if gallery {
                b(POLISHED_ANDESITE)
            } else {
                b(DARK_OAK_PLANKS)
            },
        );
        g.set(
            i,
            SLAB,
            j,
            if gallery {
                b(SPRUCE_PLANKS)
            } else {
                b(DARK_OAK_PLANKS)
            },
        );
    }
}

/// Outer walls: one stone base course, plain plaster, regular dark windows (two high per storey, every 4 m).
fn outer_walls(g: &mut Grid, p: &Plan, cells: &[(i32, i32)]) {
    for &(i, j) in cells.iter().filter(|&&(i, j)| p.outer_wall(i, j)) {
        let window_col = p.along(i, j, true).rem_euclid(4) == 2;
        g.set(i, G0, j, b(STONE_BRICKS));
        for y in G0 + 1..=CORNICE {
            let window = window_col && matches!(y, 3 | 4 | 8 | 9);
            g.set(i, y, j, b(if window { TINTED_GLASS } else { PLASTER }));
        }
    }
}

/// Back wall of the galleries (four cells in from the courtyard) with doors and windows.
fn gallery_back_wall(g: &mut Grid, p: &Plan, cells: &[(i32, i32)]) {
    for &(i, j) in cells
        .iter()
        .filter(|&&(i, j)| p.c4(i, j) == 4 && !p.outer_wall(i, j))
    {
        let k = p.along(i, j, false).rem_euclid(4);
        for y in G0..=CORNICE {
            let door = k == 1 && matches!(y, 2 | 3 | 7 | 8);
            let window = k == 3 && matches!(y, 3 | 4 | 8 | 9);
            g.set(
                i,
                y,
                j,
                b(if door {
                    DARK_OAK_PLANKS
                } else if window {
                    TINTED_GLASS
                } else {
                    PLASTER
                }),
            );
        }
    }
}

/// Courtyard galleries on the turned model, unbroken on all four sides: a stone arcade (piers every 3 m, two
/// arched bays between), a stone string course, then the wooden gallery (dark-oak posts at the piers,
/// continuous balustrade) under a dark-oak beam. The facade runs along the plan axis, not the world axes.
fn galleries(g: &mut Grid, p: &Plan, cells: &[(i32, i32)]) {
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    for &(i, j) in cells
        .iter()
        .filter(|&&(i, j)| p.court_line(i, j) && !p.outer_wall(i, j))
    {
        // Facade normal: toward the courtyard (the neighbour closest to it).
        let n = Dir::ALL
            .into_iter()
            .min_by_key(|d| {
                let (dx, dz) = d.step();
                p.c4(i + dx, j + dz)
            })
            .unwrap_or(Dir::N);
        let along_x = matches!(n, Dir::N | Dir::S);
        let (x, z) = (f64::from(i) + 0.5, f64::from(j) + 0.5);
        let a = if along_x {
            c * x + s * z
        } else {
            -s * x + c * z
        };
        let k = (a.floor() as i32).rem_euclid(3);
        if k == 0 {
            for y in G0..=G0 + 3 {
                g.set(i, y, j, b(STONE_BRICKS));
            }
            for y in U0..CORNICE {
                g.set(i, y, j, b(DARK_OAK_LOG));
            }
        } else {
            for y in G0..=G0 + 2 {
                g.clear(i, y, j);
            }
            // Arch springers: upside-down stairs leaning toward the pier on their side.
            let dir = match (k, along_x) {
                (1, true) => Dir::W,
                (1, false) => Dir::N,
                (_, true) => Dir::E,
                (_, false) => Dir::S,
            };
            g.set(i, G0 + 3, j, hung(STONE_BRICK_STAIRS, dir));
            g.set(i, U0, j, Part::Joined(DARK_OAK_FENCE));
        }
        g.set(i, SLAB, j, b(STONE_BRICKS));
        g.set(i, CORNICE, j, b(DARK_OAK_PLANKS));
    }
}

/// Steep hipped roof of dark-oak planks and slabs (courses of brown terracotta every third layer, a regular
/// shingle motif). Its height is a field over the plan: distance to the nearest eave line (outer wall or
/// courtyard) from the plan frame, so hips and valleys come out straight on the turned grid. A two-cell eave
/// overhangs the courtyard galleries.
fn roof(g: &mut Grid, p: &Plan, fp: &Plan, anchor: (f64, f64), cells: &[(i32, i32)]) {
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    let tile = |y: i32| {
        if (y - EAVE) % 3 == 2 {
            b(BROWN_TERRACOTTA)
        } else {
            b(DARK_OAK_PLANKS)
        }
    };
    for &(i, j) in cells {
        let (x, z) = (f64::from(i) + 0.5 - anchor.0, f64::from(j) + 0.5 - anchor.1);
        let d = fp.eave_dist(c * x + s * z + PIVOT, -s * x + c * z + PIVOT);
        let h = (((d - 0.6).max(0.0) * 2.0 * SLOPE).floor() as i32 + 1).min(RIDGE_HALF);
        for y in EAVE..EAVE + h / 2 {
            g.set(i, y, j, tile(y));
        }
        let top = EAVE + h / 2;
        g.set(
            i,
            top,
            j,
            if h % 2 == 1 {
                Part::Slab(DARK_OAK_SLAB, false)
            } else {
                tile(top)
            },
        );
        for dj in -2i32..=2 {
            for di in -2i32..=2 {
                let (ni, nj) = (i + di, j + dj);
                if di * di + dj * dj <= 5
                    && idx(ni, nj).is_some()
                    && p.c4(ni, nj) == 0
                    && !p.is(ni, nj)
                    && g.get(ni, EAVE, nj).is_none()
                {
                    g.set(ni, EAVE, nj, Part::Slab(DARK_OAK_SLAB, false));
                }
            }
        }
    }
}

/// Carriage gate through the north wing, where the outline steps in (world x 4..12, z about -22).
fn gate(g: &mut Grid) {
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    for zi in -34..-8 {
        for xi in 5..12 {
            let (x, z) = (f64::from(xi) + 0.5, f64::from(zi) + 0.5);
            let (u, v) = (c * x + s * z + PIVOT, -s * x + c * z + PIVOT);
            let (ci, cj) = (u.floor() as i32, v.floor() as i32);
            if g.get(ci, G0, cj).is_some() || g.get(ci, G0 + 1, cj).is_some() {
                let high = if (7..=9).contains(&xi) {
                    G0 + 3
                } else {
                    G0 + 2
                };
                for y in G0..=high {
                    g.clear(ci, y, cj);
                }
            }
        }
    }
}

pub fn build() -> PalettizedSchematic {
    finish(&turned().0)
}

/// The turned model and the anchor where the site point lands.
fn turned() -> (Grid, (f64, f64)) {
    let p = plan();
    let cells: Vec<(i32, i32)> = (0..N as i32)
        .flat_map(|j| (0..N as i32).map(move |i| (i, j)))
        .filter(|&(i, j)| p.is(i, j))
        .collect();
    let mut g = Grid::default();
    floors(&mut g, &p, &cells);
    outer_walls(&mut g, &p, &cells);
    gallery_back_wall(&mut g, &p, &cells);
    gate(&mut g);
    let (mut t, anchor) = turn(&g, TURN_DEG, (PIVOT, PIVOT));
    // The roof is laid on the turned footprint so its stairs and slabs run true to the world axes.
    let q = plan_of(&t);
    let roof_cells: Vec<(i32, i32)> = (0..N as i32)
        .flat_map(|j| (0..N as i32).map(move |i| (i, j)))
        .filter(|&(i, j)| q.is(i, j))
        .collect();
    galleries(&mut t, &q, &roof_cells);
    roof(&mut t, &q, &p, anchor, &roof_cells);
    (t, anchor)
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
        eprintln!("MANUC anchor {ax} {az} size {xmax} {zmax} top {ymax}");
        assert_eq!((ANCHOR_X, ANCHOR_Z), (ax, az));
        assert_eq!(HEIGHT, ymax + 1 - GROUND_Y);
    }
}
