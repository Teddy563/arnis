//! Trevi Fountain (Rome, Q185382) at one block per metre, x east, y up, z south.
//!
//! Real: the fountain (Nicola Salvi 1732-62, finished by Giuseppe Pannini) is built against the south front of Palazzo Poli;
//! the fountain front is 26.3 m high and 49.15 m wide (en.wikipedia "Trevi Fountain"). A triumphal-arch central bay with four
//! giant Corinthian columns frames the niche of Oceanus on a shell chariot drawn by two sea-horses led by tritons; the side
//! niches hold Abundance and Salubrity under relief panels; the attic carries four statues and the papal arms. The wings are
//! three-storey palace bays with pilasters and windows under the same cornice and balustrade. The scogliera (travertine
//! rocks) cascades into a wide, low basin whose rim is stepped.
//!
//! OSM (local dump): relation 13448560 (the fountain area, wikidata Q185382, 47 x 29 m, axis 160.5 deg) and way 131235596
//! (Palazzo Poli, axis 160.4 deg, 49.8 m of front on the shared line). The facade faces south-south-east onto the piazza
//! (normal 19.5 deg east of south). The model is built in the facade frame (u along the front, v out of it, the front line at
//! v = 0, the palace behind at v < 0, the basin at v > 0) from the two OSM outlines and turned by -19.5 deg with `kit::turn`.
//! The columns and the statues are drawn after the turn straight into the world grid.

use super::kit::*;

/// Point on the ground the model anchor is pinned to: the site point, 25.0 m along and 15.6 m out of the front line
/// (the middle of the fountain area, on the axis of the central niche).
pub const LAT: f64 = 41.900932;
pub const LON: f64 = 12.483313;
/// OSM elements the model replaces besides those tagged `wikidata=Q185382`: Palazzo Poli.
pub const OSM_IDS: &[(&str, u64)] = &[("way", 131_235_596)];
/// Model XZ that lands on (`LAT`, `LON`): the turned model's pivot.
pub const ANCHOR_X: f64 = 39.0;
pub const ANCHOR_Z: f64 = 57.0;
/// Model layer at ground level (the piazza surface is the layer below).
pub const GROUND_Y: i32 = GY;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// The anchor cell only; the buildings are removed through `OSM_IDS` and the wikidata tag.
pub const SUPPRESS_HALF_X: f64 = 1.0;
pub const SUPPRESS_HALF_Z: f64 = 1.0;
pub const REACH_M: i32 = 56;
pub const HEIGHT: i32 = 26;

/// Model layer at ground level; the basin floor lies 4 layers below.
const GY: i32 = 6;
/// Offsets that keep the facade-frame cells at x, z >= 0 (u, v are metres in the facade frame).
const PX: i32 = 2;
const PZ: i32 = 40;
/// Turn of the facade frame onto the map, degrees clockwise from east (the front runs 19.5 deg north of east).
const TURN: f64 = -19.5;
/// The pivot (the site point) in the unturned model frame (corner coordinates).
const PIVOT: (f64, f64) = (25.0 + PX as f64, 15.6 + PZ as f64);

/// Facade width in cells (49.15 m real; the OSM front line is 49.8 m), wing width, centre line of the facade.
/// Depth of the facade slab built before the turn; the mass behind is drawn in the world grid.
const FRONT_SLAB: f64 = -3.0;
const WIDTH: i32 = 50;
const WING: i32 = 11;
const MID: f64 = 25.0;

/// Heights above the ground layer (h = 0 is the first air layer).
/// Wing cornice, balustrade, the central cornice over the entablature, the niche floor and the attic cap.
const CORNICE: i32 = 17;
const BALUSTRADE: i32 = 18;
const CENTRAL_CORNICE: i32 = 19;
const NICHE_FLOOR: i32 = 3;
const ATTIC_CAP: i32 = 23;

/// Palazzo Poli outline (OSM way 131235596) in the facade frame (u, v), metres.
const PALAZZO: &[(f64, f64)] = &[
    (0.0, 0.0),
    (0.1, -12.8),
    (0.1, -22.9),
    (0.2, -26.8),
    (17.1, -26.6),
    (17.0, -23.8),
    (19.3, -23.8),
    (19.2, -11.4),
    (26.6, -11.4),
    (26.8, -23.9),
    (26.8, -25.1),
    (32.7, -25.0),
    (33.1, -36.0),
    (43.8, -35.7),
    (47.0, -35.2),
    (44.0, -26.6),
    (52.8, -26.0),
    (52.2, -20.8),
    (50.4, -20.6),
    (49.8, 0.0),
    (43.0, 0.0),
    (12.7, 0.0),
    (12.2, 0.1),
    (2.7, 0.1),
];
/// Fountain area outline (OSM relation 13448560); the first five points are the shared front line.
const FOUNTAIN: &[(f64, f64)] = &[
    (49.8, 0.0),
    (43.0, 0.0),
    (12.7, 0.0),
    (12.2, 0.1),
    (2.7, 0.1),
    (3.6, 4.7),
    (4.2, 6.1),
    (4.4, 6.7),
    (4.9, 8.1),
    (5.8, 20.8),
    (6.0, 21.7),
    (6.5, 23.2),
    (7.0, 23.8),
    (7.3, 24.3),
    (8.4, 25.2),
    (9.6, 26.1),
    (11.0, 26.9),
    (12.7, 27.7),
    (14.2, 28.2),
    (15.8, 28.4),
    (19.2, 28.5),
    (26.7, 28.6),
    (33.8, 28.7),
    (38.0, 28.5),
    (39.7, 28.2),
    (41.3, 27.6),
    (42.3, 27.0),
    (43.2, 26.3),
    (43.8, 25.5),
];

/// Palette: warm cream travertine as sandstone with quartz accents and white statues, rocks of sandstone, dark glass, grey roofs.
const WALL: Block = SMOOTH_SANDSTONE;
const TRIM: Block = QUARTZ_BLOCK;
const RUSTIC: Block = CUT_SANDSTONE;
const SHADE: Block = QUARTZ_BRICKS;
const GLASS: Block = POLISHED_DEEPSLATE;

fn in_poly(poly: &[(f64, f64)], x: f64, y: f64) -> bool {
    let mut inside = false;
    for i in 0..poly.len() {
        let (a, c) = (poly[i], poly[(i + 1) % poly.len()]);
        if (a.1 > y) != (c.1 > y) && x < (c.0 - a.0) * (y - a.1) / (c.1 - a.1) + a.0 {
            inside = !inside;
        }
    }
    inside
}

/// Distance from a point to the fountain outline, not counting the front line.
fn edge_dist(x: f64, y: f64) -> f64 {
    let n = FOUNTAIN.len();
    (4..n)
        .map(|i| {
            let (a, c) = (FOUNTAIN[i], FOUNTAIN[(i + 1) % n]);
            let (dx, dy) = (c.0 - a.0, c.1 - a.1);
            let t = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
            (x - a.0 - t * dx).hypot(y - a.1 - t * dy)
        })
        .fold(f64::MAX, f64::min)
}

/// Smooth deterministic undulation in about -1..1, a sum of sines (no per-cell hashing).
fn wave(a: f64, b: f64, c: f64) -> f64 {
    ((a * 0.9 + (b * 0.55).sin() * 1.7).sin()
        + (b * 0.8 + (c * 0.7).sin() * 1.3).sin()
        + ((a + b) * 0.42 + c * 0.6).sin())
        / 3.0
}

/// Setter in facade-frame cells (u, v) and height h above the ground layer.
fn put(g: &mut Grid, u: i32, h: i32, v: i32, p: Part) {
    g.set(u + PX, GY + h, v + PZ, p);
}

fn take(g: &mut Grid, u: i32, h: i32, v: i32) {
    g.clear(u + PX, GY + h, v + PZ);
}

fn has(g: &Grid, u: i32, h: i32, v: i32) -> bool {
    g.get(u + PX, GY + h, v + PZ).is_some()
}

fn fill(g: &mut Grid, u: (i32, i32), h: (i32, i32), v: (i32, i32), p: Part) {
    for uu in u.0..=u.1 {
        for hh in h.0..=h.1 {
            for vv in v.0..=v.1 {
                put(g, uu, hh, vv, p);
            }
        }
    }
}

/// Height (surface, in layers above the ground layer) of the rock mass at a cell: a flat ledge at the foot of the facade
/// carrying the niche floor, falling away toward the piazza, lower and shorter toward the wings.
fn rock_top(u: i32, v: i32) -> f64 {
    let (fu, fv) = (f64::from(u) + 0.5, f64::from(v) + 0.5);
    let ad = (fu - MID).abs();
    let hc = if ad <= 8.0 {
        3.4
    } else {
        3.4 - 0.2 * (ad - 8.0)
    };
    let v0 = if ad <= 8.0 {
        8.0
    } else {
        (8.0 - 0.4 * (ad - 8.0)).max(1.0)
    };
    let dv = (fv - v0).max(0.0);
    let bump = wave(fu, fv, 0.0) * 1.8 * (dv / 3.0).min(1.0);
    let mut r = hc - 0.6 * dv + bump;
    if (10.5..39.5).contains(&fu) && fv <= 5.5 {
        r = r.max(3.4);
    }
    r
}

/// Rock blocks: warm travertine with grey and white patches, in large soft patches.
fn rock(u: i32, h: i32, v: i32) -> Part {
    let n = wave(f64::from(u) / 2.5, f64::from(h) / 2.0, f64::from(v) / 2.5);
    if n > 0.62 {
        b(DIORITE)
    } else if n < -0.3 {
        b(CUT_SANDSTONE)
    } else {
        b(SMOOTH_SANDSTONE)
    }
}

/// The basin and the rocks inside the OSM fountain outline.
fn basin(g: &mut Grid) {
    for v in 0..30 {
        for u in 0..52 {
            let (fu, fv) = (f64::from(u) + 0.5, f64::from(v) + 0.5);
            if !in_poly(FOUNTAIN, fu, fv) {
                continue;
            }
            let d = edge_dist(fu, fv);
            let top = rock_top(u, v).floor() as i32 - 1;
            put(g, u, -4, v, b(SMOOTH_STONE));
            if top >= -2 && !(d < 1.0 && top < 0) {
                for h in -3..=top {
                    put(g, u, h, v, rock(u, h, v));
                }
            } else if d < 1.0 {
                fill(g, (u, u), (-3, -1), (v, v), b(SMOOTH_QUARTZ));
            } else if d < 2.0 {
                fill(g, (u, u), (-3, -2), (v, v), b(CUT_SANDSTONE));
            } else {
                put(g, u, -3, v, b(WATER));
            }
        }
    }
    cascades(g);
}

/// Water sheets down the rocks: a wide one from the niche ledge, two narrower beside it and one at each end.
fn cascades(g: &mut Grid) {
    let channels: [(i32, i32, i32); 7] = [
        (23, 26, 6),
        (15, 16, 3),
        (34, 35, 3),
        (20, 21, 8),
        (28, 29, 8),
        (7, 8, 2),
        (42, 43, 2),
    ];
    for &(u0, u1, v0) in &channels {
        for u in u0..=u1 {
            for v in v0..30 {
                let (fu, fv) = (f64::from(u) + 0.5, f64::from(v) + 0.5);
                if !in_poly(FOUNTAIN, fu, fv) || edge_dist(fu, fv) < 2.0 {
                    continue;
                }
                let top = rock_top(u, v).floor() as i32 - 1;
                if top >= 0 {
                    // The channel lies one layer below its banks, with water in it.
                    take(g, u, top, v);
                    put(g, u, top - 1, v, b(WATER));
                }
            }
        }
    }
}

/// Palazzo Poli: the front slab (3 m deep) behind the facade; the rest of the mass is drawn after the turn (`World::mass`).
fn palazzo(g: &mut Grid) {
    for v in -40..1 {
        for u in -2..56 {
            let (fu, fv) = (f64::from(u) + 0.5, f64::from(v) + 0.5);
            if !in_poly(PALAZZO, fu, fv) {
                continue;
            }
            if fv < FRONT_SLAB {
                // Only the foundation layer: it keeps the turned frame as large as the outline.
                put(g, u, -4, v, b(WALL));
                continue;
            }
            for h in -4..=CORNICE {
                put(g, u, h, v, b(WALL));
            }
        }
    }
}

fn wing_cols() -> impl Iterator<Item = i32> {
    (0..WING).chain(WIDTH - WING..WIDTH)
}

/// The two wings: three storeys of rusticated base, windows between pilasters, cornice and balustrade.
fn wings(g: &mut Grid) {
    const WINDOWS: [(i32, i32); 3] = [(1, 3), (6, 9), (13, 15)];
    for u in wing_cols() {
        let wu = u.min(WIDTH - 1 - u);
        let pilaster = matches!(wu, 0 | 1 | 5 | 9 | 10);
        let window = (2..=4).contains(&wu) || (6..=8).contains(&wu);
        for h in -1..CORNICE {
            put(g, u, h, -1, b(if h <= 4 { RUSTIC } else { WALL }));
        }
        if pilaster {
            for h in -4..CORNICE {
                put(g, u, h, 0, b(RUSTIC));
            }
        }
        if window {
            for &(h0, h1) in &WINDOWS {
                for h in h0..=h1 {
                    take(g, u, h, -1);
                    put(g, u, h, -2, b(GLASS));
                }
                if h0 >= 6 {
                    // Sill and a hood over the window.
                    put(g, u, h0 - 1, 0, Part::Slab(SMOOTH_QUARTZ_SLAB, true));
                    put(g, u, h1 + 1, 0, Part::Slab(SMOOTH_QUARTZ_SLAB, false));
                }
            }
        }
        if !pilaster {
            for h in [4, 11] {
                put(g, u, h, 0, Part::Slab(SMOOTH_QUARTZ_SLAB, false));
            }
        }
        // Cornice and balustrade under the one line the whole front shares.
        fill(g, (u, u), (CORNICE, CORNICE), (-1, 0), b(TRIM));
        put(g, u, CORNICE, 1, Part::Slab(SMOOTH_QUARTZ_SLAB, false));
        put(g, u, BALUSTRADE, 0, Part::Joined(SANDSTONE_WALL));
    }
}

/// The central bay: face plane at v = 1, niches, relief panels, the entablature, the attic and its statues' cap.
fn central(g: &mut Grid) {
    let (c0, c1) = (WING, WIDTH - 1 - WING);
    for u in c0..=c1 {
        // Podium under the bay, and the wall up to the cornice.
        for v in 0..=1 {
            for h in -4..NICHE_FLOOR {
                put(g, u, h, v, rock(u, h, v));
            }
            for h in NICHE_FLOOR..CORNICE {
                put(g, u, h, v, b(if h < 5 { RUSTIC } else { WALL }));
            }
        }
        // Entablature over the columns, cornice, attic.
        fill(g, (u, u), (17, 17), (0, 4), b(TRIM));
        fill(g, (u, u), (18, 18), (0, 4), b(WALL));
        fill(
            g,
            (u, u),
            (CENTRAL_CORNICE, CENTRAL_CORNICE),
            (-1, 4),
            b(TRIM),
        );
        put(
            g,
            u,
            CENTRAL_CORNICE,
            5,
            Part::Slab(SMOOTH_QUARTZ_SLAB, false),
        );
        fill(g, (u, u), (20, 22), (-1, 2), b(WALL));
        fill(
            g,
            (u, u),
            (ATTIC_CAP, ATTIC_CAP),
            (-1, 3),
            Part::Slab(SMOOTH_QUARTZ_SLAB, false),
        );
    }
    // Inscription band on the attic.
    fill(g, (19, 30), (21, 21), (2, 2), b(SHADE));
    // The central niche is cut through the wall: a barrel vault with a round head.
    let (cx, cy, r) = (MID, 10.0, 5.0);
    for u in 20..30 {
        for h in NICHE_FLOOR..15 {
            let hy = f64::from(h) + 0.5 - cy;
            let hw = if hy <= 0.0 {
                r
            } else {
                (r * r - hy * hy).sqrt()
            };
            if (f64::from(u) + 0.5 - cx).abs() <= hw {
                for v in -4..=1 {
                    take(g, u, h, v);
                }
            }
        }
    }
    // Archivolt around the central niche, standing proud of the wall.
    for u in 18..32 {
        for h in 10..=16 {
            let (dx, dy) = (f64::from(u) + 0.5 - cx, f64::from(h) + 0.5 - cy);
            let d = dx.hypot(dy);
            if (r..r + 1.3).contains(&d) && !has(g, u, h, 2) {
                put(g, u, h, 2, b(CHISELED_QUARTZ_BLOCK));
            }
        }
    }
    // Side niches (Abundance, Salubrity) with relief panels above.
    for (u0, u1) in [(14, 16), (33, 35)] {
        for u in u0..=u1 {
            for h in NICHE_FLOOR..11 {
                if h == 10 && u != (u0 + u1) / 2 {
                    continue;
                }
                for v in -2..=1 {
                    take(g, u, h, v);
                }
            }
            for h in 12..=14 {
                take(g, u, h, 1);
                put(g, u, h, 0, b(SHADE));
            }
        }
    }
}

/// The unturned model: everything that is rectilinear in the facade frame.
fn frame() -> Grid {
    let mut g = Grid::default();
    basin(&mut g);
    palazzo(&mut g);
    wings(&mut g);
    central(&mut g);
    g
}

pub fn build() -> PalettizedSchematic {
    let (mut w, anchor) = turn(&frame(), TURN, PIVOT);
    World::new(anchor).sculpture(&mut w);
    // A statue limb the turn left touching the figure only at a corner: bridge it.
    tie_small(&mut w, GROUND_Y, 8);
    finish(&w)
}

/// The turned frame: maps facade-frame points to world cells for the parts drawn after the turn.
struct World {
    anchor: (f64, f64),
    c: f64,
    s: f64,
}

impl World {
    fn new(anchor: (f64, f64)) -> World {
        let (s, c) = TURN.to_radians().sin_cos();
        World { anchor, c, s }
    }

    /// World corner coordinates of the facade-frame point (u, v).
    fn at(&self, u: f64, v: f64) -> (f64, f64) {
        let (a, b) = (u + f64::from(PX) - PIVOT.0, v + f64::from(PZ) - PIVOT.1);
        (
            self.c * a - self.s * b + self.anchor.0,
            self.s * a + self.c * b + self.anchor.1,
        )
    }

    /// Facade-frame point under the centre of the world cell (x, z).
    fn local(&self, x: i32, z: i32) -> (f64, f64) {
        let (dx, dz) = (
            f64::from(x) + 0.5 - self.anchor.0,
            f64::from(z) + 0.5 - self.anchor.1,
        );
        let (a, b) = (self.c * dx + self.s * dz, -self.s * dx + self.c * dz);
        (a + PIVOT.0 - f64::from(PX), b + PIVOT.1 - f64::from(PZ))
    }

    /// Fills the box (u0..u1, v0..v1 in metres of the facade frame, layers h0..=h1) with the world cells whose centres
    /// fall inside it.
    fn bx(&self, g: &mut Grid, u: (f64, f64), v: (f64, f64), h: (i32, i32), p: Part) {
        let corners = [
            self.at(u.0, v.0),
            self.at(u.1, v.0),
            self.at(u.0, v.1),
            self.at(u.1, v.1),
        ];
        let x0 = corners.iter().map(|c| c.0).fold(f64::MAX, f64::min).floor() as i32 - 1;
        let x1 = corners.iter().map(|c| c.0).fold(f64::MIN, f64::max).ceil() as i32 + 1;
        let z0 = corners.iter().map(|c| c.1).fold(f64::MAX, f64::min).floor() as i32 - 1;
        let z1 = corners.iter().map(|c| c.1).fold(f64::MIN, f64::max).ceil() as i32 + 1;
        for z in z0..=z1 {
            for x in x0..=x1 {
                let (lu, lv) = self.local(x, z);
                if lu >= u.0 && lu <= u.1 && lv >= v.0 && lv <= v.1 {
                    for hh in h.0..=h.1 {
                        g.set(x, GY + hh, z, p);
                    }
                }
            }
        }
    }

    /// The palace mass behind the facade slab, rasterised straight from the OSM outline: flat walls and a low stone-grey roof (hidden behind the attic in reality).
    fn mass(&self, g: &mut Grid) {
        let pts: Vec<(f64, f64)> = PALAZZO.iter().map(|&(u, v)| self.at(u, v)).collect();
        let lo =
            |f: fn(&(f64, f64)) -> f64| pts.iter().map(f).fold(f64::MAX, f64::min).floor() as i32;
        let hi =
            |f: fn(&(f64, f64)) -> f64| pts.iter().map(f).fold(f64::MIN, f64::max).ceil() as i32;
        for z in lo(|p| p.1)..=hi(|p| p.1) {
            for x in lo(|p| p.0)..=hi(|p| p.0) {
                let (u, v) = self.local(x, z);
                if v >= FRONT_SLAB + 0.5 || !in_poly(PALAZZO, u, v) {
                    continue;
                }
                let main = v >= -26.9;
                let top = if main { CORNICE } else { 13 };
                for h in -4..=top {
                    g.set(x, GY + h, z, b(WALL));
                }
                if !main {
                    g.set(x, GY + top + 1, z, b(STONE_BRICKS));
                } else if v < -2.0 {
                    let halves =
                        ((2.0 * (1.0 - (v + 14.0).abs() / 12.5)).max(0.0) * 2.0).floor() as i32;
                    for k in 0..halves / 2 {
                        g.set(x, GY + CORNICE + 1 + k, z, b(STONE_BRICKS));
                    }
                    if halves % 2 == 1 {
                        g.set(
                            x,
                            GY + CORNICE + 1 + halves / 2,
                            z,
                            Part::Slab(STONE_BRICK_SLAB, false),
                        );
                    }
                }
            }
        }
    }

    /// A box given by its centre and half extents.
    fn cb(&self, g: &mut Grid, c: (f64, f64), half: (f64, f64), h: (i32, i32), p: Part) {
        self.bx(
            g,
            (c.0 - half.0, c.0 + half.0),
            (c.1 - half.1, c.1 + half.1),
            h,
            p,
        );
    }

    /// The four giant columns, the sculpture of the central niche, the side niches and the attic.
    fn sculpture(&self, g: &mut Grid) {
        for cu in [12.5, 18.5, 31.5, 37.5] {
            self.column(g, cu);
            self.attic_statue(g, cu);
        }
        self.mass(g);
        self.oceanus(g);
        for (cu, sign) in [(21.5, -1.0), (28.5, 1.0)] {
            self.sea_horse(g, cu, sign);
            self.triton(g, cu + sign * 1.6);
        }
        for cu in [15.5, 34.5] {
            self.niche_statue(g, cu);
        }
        self.arms(g);
    }

    /// A giant Corinthian column: plinth, shaft, flared capital; 2 x 2 cells in world axes, centred at the frame point.
    fn column(&self, g: &mut Grid, cu: f64) {
        let (px, pz) = self.at(cu, 2.5);
        let (x, z) = (px.round() as i32, pz.round() as i32);
        let sq = |g: &mut Grid, r: i32, h: (i32, i32), p: Part| {
            for xx in x - r..x + r {
                for zz in z - r..z + r {
                    for hh in h.0..=h.1 {
                        g.set(xx, GY + hh, zz, p);
                    }
                }
            }
        };
        sq(g, 2, (NICHE_FLOOR, NICHE_FLOOR), b(TRIM));
        sq(
            g,
            2,
            (NICHE_FLOOR + 1, NICHE_FLOOR + 1),
            b(CHISELED_QUARTZ_BLOCK),
        );
        sq(g, 1, (NICHE_FLOOR + 2, 14), b(QUARTZ_PILLAR));
        sq(g, 2, (15, 15), b(TRIM));
        sq(g, 2, (16, 16), b(CHISELED_QUARTZ_BLOCK));
    }

    /// A statue on the attic cap above a column.
    fn attic_statue(&self, g: &mut Grid, cu: f64) {
        let c = (cu, 1.0);
        self.cb(g, c, (0.8, 0.8), (ATTIC_CAP, ATTIC_CAP), b(TRIM));
        self.cb(
            g,
            c,
            (0.5, 0.45),
            (ATTIC_CAP + 1, ATTIC_CAP + 1),
            b(SMOOTH_QUARTZ),
        );
        self.cb(
            g,
            c,
            (0.4, 0.4),
            (ATTIC_CAP + 2, ATTIC_CAP + 2),
            b(SMOOTH_QUARTZ),
        );
    }

    /// Oceanus standing on a shell chariot in the central niche.
    fn oceanus(&self, g: &mut Grid) {
        let f = NICHE_FLOOR;
        // Shell: a base and a fan behind.
        self.cb(g, (MID, -0.5), (2.6, 1.8), (f, f + 1), b(TRIM));
        for h in f + 2..f + 9 {
            let hy = (f64::from(h) + 0.5 - f64::from(f + 4)).max(0.0);
            let w = (4.6f64 * 4.6 - hy * hy).max(0.0).sqrt();
            let p = if h % 2 == 0 {
                b(CHISELED_QUARTZ_BLOCK)
            } else {
                b(TRIM)
            };
            self.cb(g, (MID, -2.5), (w, 0.6), (h, h), p);
        }
        // The figure: legs, drapery, torso, head, the raised arm.
        self.cb(g, (MID, -1.0), (0.7, 0.5), (f + 2, f + 4), b(SMOOTH_QUARTZ));
        self.cb(g, (MID, -1.4), (1.3, 0.5), (f + 3, f + 8), b(TRIM));
        self.cb(
            g,
            (MID, -1.0),
            (0.9, 0.55),
            (f + 5, f + 8),
            b(SMOOTH_QUARTZ),
        );
        self.cb(
            g,
            (MID, -1.0),
            (0.45, 0.45),
            (f + 9, f + 10),
            b(SMOOTH_QUARTZ),
        );
        self.cb(
            g,
            (MID + 1.3, -1.0),
            (0.35, 0.35),
            (f + 8, f + 11),
            b(SMOOTH_QUARTZ),
        );
        self.cb(
            g,
            (MID - 1.3, -0.6),
            (0.35, 0.35),
            (f + 5, f + 7),
            b(SMOOTH_QUARTZ),
        );
    }

    /// A sea-horse rearing toward the piazza on a wave of rock; `sign` is the side of the niche.
    fn sea_horse(&self, g: &mut Grid, cu: f64, sign: f64) {
        let f = NICHE_FLOOR;
        self.cb(g, (cu, 4.5), (1.0, 2.8), (f, f + 1), b(CALCITE));
        self.cb(g, (cu, 3.0), (0.7, 1.6), (f + 2, f + 3), b(SMOOTH_QUARTZ));
        self.cb(g, (cu, 5.0), (0.6, 0.9), (f + 3, f + 5), b(SMOOTH_QUARTZ));
        self.cb(g, (cu, 5.9), (0.5, 0.8), (f + 5, f + 6), b(SMOOTH_QUARTZ));
        self.cb(g, (cu, 6.9), (0.4, 0.7), (f + 6, f + 6), b(SMOOTH_QUARTZ));
        // Raised foreleg and a curling tail.
        self.cb(
            g,
            (cu + sign * 0.5, 6.4),
            (0.25, 0.6),
            (f + 3, f + 4),
            b(SMOOTH_QUARTZ),
        );
        self.cb(g, (cu, 1.0), (0.4, 0.5), (f + 4, f + 6), b(TRIM));
    }

    /// A triton leading the horse.
    fn triton(&self, g: &mut Grid, cu: f64) {
        let f = NICHE_FLOOR;
        self.cb(g, (cu, 8.5), (0.6, 0.6), (f - 1, f), b(CALCITE));
        self.cb(g, (cu, 8.5), (0.5, 0.5), (f + 1, f + 3), b(SMOOTH_QUARTZ));
        self.cb(g, (cu, 8.5), (0.4, 0.4), (f + 4, f + 4), b(SMOOTH_QUARTZ));
    }

    /// Abundance and Salubrity in the side niches.
    fn niche_statue(&self, g: &mut Grid, cu: f64) {
        let f = NICHE_FLOOR;
        self.cb(g, (cu, -0.5), (0.7, 0.6), (f, f + 1), b(TRIM));
        self.cb(g, (cu, -0.5), (0.45, 0.4), (f + 2, f + 5), b(SMOOTH_QUARTZ));
        self.cb(g, (cu, -0.5), (0.4, 0.4), (f + 6, f + 6), b(SMOOTH_QUARTZ));
    }

    /// The papal arms on the middle of the attic: a shield with a gilded tiara.
    fn arms(&self, g: &mut Grid) {
        let c = (MID, 1.0);
        self.cb(g, c, (1.6, 0.8), (ATTIC_CAP, ATTIC_CAP), b(TRIM));
        self.cb(
            g,
            c,
            (1.0, 0.45),
            (ATTIC_CAP + 1, ATTIC_CAP + 1),
            b(SMOOTH_QUARTZ),
        );
        self.cb(
            g,
            c,
            (0.5, 0.45),
            (ATTIC_CAP + 2, ATTIC_CAP + 2),
            b(GOLD_BLOCK),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Prints the anchor and reach to paste into the constants.
    #[test]
    #[ignore]
    fn print_anchor() {
        let (w, a) = turn(&frame(), TURN, PIVOT);
        let reach = w
            .cells
            .keys()
            .map(|&(x, _, z)| (f64::from(x) + 0.5 - a.0).hypot(f64::from(z) + 0.5 - a.1))
            .fold(0.0, f64::max);
        eprintln!(
            "ANCHOR {} {} REACH {} CELLS {}",
            a.0,
            a.1,
            reach,
            w.cells.len()
        );
    }
}
