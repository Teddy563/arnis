//! Mitropolia Moldovei, the Metropolitan Cathedral of Iasi (Q8273856), at one block per metre, x east, y up, z south.
//!
//! Late-baroque / neoclassical basilica of St Paraskeva (1833-1887): a three-aisled nave with a transept, no central
//! dome (Orascu replaced it with four vaults under the one nave roof), a rounded altar apse, a hexastyle portico with
//! a pediment and a relief panel in front of the main facade, which faces Bulevardul Stefan cel Mare, and four tall
//! belfry towers at the corners of the plan (two flanking the facade, two flanking the apse). Cream-white walls, grey
//! metal roofs over nave, aisles and transept, grey zinc domed helmets on the towers.
//!
//! Sources: Wikipedia / Wikidata Q8273856 (56.7 m long, 34.15 m wide, 52.92 m high to the tower crosses); the OSM
//! outline (way 203149116, 55.8 x 38.2 m including the tower bases) and the four OSM building:part tower ways
//! (211027132..211027135, 52.9 m, about 8 x 8 m each). The middle band of the outline (nave and aisles) is 30 m wide;
//! the towers and porches widen the two ends to 37 m, which the quoted 34.15 m averages.
//!
//! The model is built square (x along the axis: entrance at x = 0, altar toward +x), then
//! turned by `kit::turn` 149.3 degrees (east toward south) so the entrance faces east-north-east, toward the boulevard
//! (the boulevard runs along the outline's north-east side, 95 m out).

use super::kit::*;
use std::collections::BTreeMap;

/// Point on the ground the model anchor is pinned to: centroid of the OSM outline (way 203149116).
pub const LAT: f64 = 47.1614968;
pub const LON: f64 = 27.5820364;
/// OSM elements the model replaces besides those tagged `wikidata=Q8273856`: the four tower parts.
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 211027132),
    ("way", 211027133),
    ("way", 211027134),
    ("way", 211027135),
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
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 34.0;
pub const SUPPRESS_HALF_Z: f64 = 34.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 35;
pub const HEIGHT: i32 = 53;

/// World cell of the pivot after the turn (checked in `build`).
const ANCH: (i32, i32) = (33, 30);
const GY: i32 = 2;
/// Clockwise turn (degrees, east toward south) of the square model onto the outline's axis.
const TURN_DEG: f64 = 149.3;
/// Outline centroid in the square frame (x along the axis from the facade, z across).
const PIVOT: (f64, f64) = (29.5, 19.8);

// Plan, cell ranges inclusive. The plan is mirrored about z = 20 (cell z -> 39 - z).
const NAVE_X: (i32, i32) = (3, 46);
const NAVE_Z: (i32, i32) = (11, 28);
const BODY_X: (i32, i32) = (12, 46);
const BODY_Z: (i32, i32) = (5, 34);
const TRANS_X: (i32, i32) = (22, 35);
const W_TOWER_X: i32 = 4;
const E_TOWER_X: i32 = 47;
const TOWER_Z: [i32; 2] = [3, 29];
const APSE: (f64, f64, f64) = (47.0, 20.0, 8.5);

// Heights above the ground layer.
const SOCLE: i32 = 3;
const AISLE_TOP: i32 = 12;
const NAVE_TOP: i32 = 20;

// Materials.
const WALL: Block = CALCITE;
const TRIM: Block = SMOOTH_QUARTZ;
const PILASTER: Block = QUARTZ_BLOCK;
const BASE: Block = STONE_BRICKS;
const ROOF: Block = STONE;
const ROOF_STAIR: Block = STONE_STAIRS;
const ROOF_SLAB: Block = STONE_BLOCK_SLAB;
/// Grey zinc of the tower helmets and the apse half-dome.
const CAP: Block = POLISHED_ANDESITE;
const GLASS_DARK: Block = GRAY_STAINED_GLASS;

fn put(g: &mut Grid, x: i32, h: i32, z: i32, p: Part) {
    g.set(x, GY + h, z, p);
}

fn fillh(g: &mut Grid, x: (i32, i32), h: (i32, i32), z: (i32, i32), p: Part) {
    g.fill(x, (GY + h.0, GY + h.1), z, p);
}

fn clearh(g: &mut Grid, x: (i32, i32), h: (i32, i32), z: (i32, i32)) {
    for xx in x.0..=x.1 {
        for hh in h.0..=h.1 {
            for zz in z.0..=z.1 {
                g.clear(xx, GY + hh, zz);
            }
        }
    }
}

/// Hollow rectangular wall of the given thickness from `h.0` to `h.1`.
fn shell(g: &mut Grid, x: (i32, i32), z: (i32, i32), h: (i32, i32), thick: i32, p: Part) {
    for xx in x.0..=x.1 {
        for zz in z.0..=z.1 {
            let edge = xx - x.0 < thick || x.1 - xx < thick || zz - z.0 < thick || z.1 - zz < thick;
            if edge {
                for hh in h.0..=h.1 {
                    put(g, xx, hh, zz, p);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Walls, windows, trim

/// A wall face: which side of the box it is, and the coordinate of its outer cell row.
#[derive(Clone, Copy)]
struct Face {
    side: Dir,
    o: i32,
}

impl Face {
    /// Cell `a` along the face, `d` cells in from the outer one.
    fn cell(self, a: i32, d: i32) -> (i32, i32) {
        match self.side {
            Dir::N => (a, self.o + d),
            Dir::S => (a, self.o - d),
            Dir::W => (self.o + d, a),
            Dir::E => (self.o - d, a),
        }
    }

    /// Directions toward smaller and larger `a`.
    fn lo_hi(self) -> (Dir, Dir) {
        match self.side {
            Dir::N | Dir::S => (Dir::W, Dir::E),
            Dir::W | Dir::E => (Dir::N, Dir::S),
        }
    }
}

/// Recessed window `w` wide over `h0..=h1` starting at `a`: the outer wall cell is cut out, dark glass sits behind,
/// the top corners are chamfered with upside-down stairs and the jambs and lintel are trimmed in quartz.
fn window(g: &mut Grid, f: Face, a: i32, w: i32, h0: i32, h1: i32, arched: bool) {
    let (lo, hi) = f.lo_hi();
    for i in 0..w {
        for h in h0..=h1 {
            let (x, z) = f.cell(a + i, 0);
            g.clear(x, GY + h, z);
            let (x, z) = f.cell(a + i, 1);
            put(g, x, h, z, b(GLASS_DARK));
        }
    }
    for aa in a - 1..=a + w {
        let (x, z) = f.cell(aa, 0);
        put(g, x, h1 + 1, z, b(TRIM));
    }
    if arched {
        let (x, z) = f.cell(a, 0);
        put(g, x, h1, z, hung(SMOOTH_QUARTZ_STAIRS, lo));
        let (x, z) = f.cell(a + w - 1, 0);
        put(g, x, h1, z, hung(SMOOTH_QUARTZ_STAIRS, hi));
    }
    for aa in a..a + w {
        let (x, z) = f.cell(aa, 0);
        put(g, x, h0 - 1, z, Part::Slab(SMOOTH_QUARTZ_SLAB, true));
    }
}

/// Pilaster strip flush with the wall, in a slightly different stone.
fn pilaster(g: &mut Grid, f: Face, a: i32, h0: i32, h1: i32) {
    for h in h0..=h1 {
        let (x, z) = f.cell(a, 0);
        put(g, x, h, z, b(PILASTER));
    }
}

/// A run of bays along a face: a pilaster every 5 cells and a 3-wide window after each.
fn bays(g: &mut Grid, f: Face, a0: i32, a1: i32, wh: (i32, i32), ph: (i32, i32), arched: bool) {
    let mut a = a0;
    while a <= a1 {
        pilaster(g, f, a, ph.0, ph.1);
        if a + 4 <= a1 {
            window(g, f, a + 1, 3, wh.0, wh.1, arched);
        }
        a += 5;
    }
}

/// Projecting cornice: a top slab against every cell of layer `h` that has a free side.
fn cornice(g: &mut Grid, h: i32) {
    let y = GY + h;
    let walls: Vec<(i32, i32)> = g
        .cells
        .iter()
        .filter(|((_, yy, _), p)| *yy == y && matches!(p, Part::Block(_)))
        .map(|((x, _, z), _)| (*x, *z))
        .collect();
    for (x, z) in walls {
        for d in Dir::ALL {
            let (dx, dz) = d.step();
            let (nx, nz) = (x + dx, z + dz);
            if g.get(nx, y, nz).is_none() && g.get(nx, y + 1, nz).is_none() {
                g.set(nx, y, nz, Part::Slab(SMOOTH_QUARTZ_SLAB, true));
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Roofs: a height field of stairs over a solid fill, so crossing gables merge into valleys.

#[derive(Clone, Copy)]
struct RoofCell {
    top: i32,
    facing: Dir,
    gable: bool,
}

#[derive(Default)]
struct Roof {
    cells: BTreeMap<(i32, i32), RoofCell>,
}

impl Roof {
    fn add(&mut self, x: i32, z: i32, c: RoofCell) {
        match self.cells.get(&(x, z)) {
            Some(old) if old.top >= c.top => {}
            _ => {
                self.cells.insert((x, z), c);
            }
        }
    }

    /// Gable roof over the box with its ridge along x (`along_x`) or z, 45 degrees, eaves at `h0`;
    /// the cells within 2 of each end are wall-filled gable ends.
    fn gable(&mut self, x: (i32, i32), z: (i32, i32), h0: i32, along_x: bool) {
        let (a, c) = if along_x { (x, z) } else { (z, x) };
        let half = (c.1 - c.0 + 1) / 2;
        for cc in c.0..=c.1 {
            let rise = (cc - c.0).min(c.1 - cc);
            let lower_half = cc - c.0 < half;
            let facing = match (along_x, lower_half) {
                (true, true) => Dir::S,
                (true, false) => Dir::N,
                (false, true) => Dir::E,
                (false, false) => Dir::W,
            };
            for aa in a.0..=a.1 {
                let gable = aa - a.0 < 2 || a.1 - aa < 2;
                let (xx, zz) = if along_x { (aa, cc) } else { (cc, aa) };
                self.add(
                    xx,
                    zz,
                    RoofCell {
                        top: h0 + rise,
                        facing,
                        gable,
                    },
                );
            }
        }
    }

    fn emit(&self, g: &mut Grid, h0: i32, stair_block: Block, fill: Block, wall: Block) {
        for (&(x, z), c) in &self.cells {
            for h in h0..c.top {
                put(g, x, h, z, b(if c.gable { wall } else { fill }));
            }
            put(g, x, c.top, z, stair(stair_block, c.facing));
        }
    }
}

/// Lean-to aisle roof in slabs: one half block above `h0` at the eave, one more per cell toward the nave.
fn lean_to(g: &mut Grid, x: (i32, i32), z: (i32, i32), h0: i32, north_side: bool) {
    for zz in z.0..=z.1 {
        let n = if north_side { zz - z.0 } else { z.1 - zz } + 1;
        for xx in x.0..=x.1 {
            for k in 0..n / 2 {
                put(g, xx, h0 + k, zz, b(ROOF));
            }
            if n % 2 == 1 {
                put(g, xx, h0 + n / 2, zz, Part::Slab(ROOF_SLAB, false));
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Round things (domes, drums, apse, tower caps) are rasterised analytically on the turned grid, so they stay crisp.

/// The turn from the square frame to the world grid.
struct Frame {
    c: f64,
    s: f64,
    anchor: (f64, f64),
}

impl Frame {
    /// Square-frame position (u, v) under the centre of world cell (x, z).
    fn local(&self, x: i32, z: i32) -> (f64, f64) {
        let (a, bb) = (
            f64::from(x) + 0.5 - self.anchor.0,
            f64::from(z) + 0.5 - self.anchor.1,
        );
        (
            self.c * a + self.s * bb + PIVOT.0,
            -self.s * a + self.c * bb + PIVOT.1,
        )
    }

    /// World cell holding the square-frame point (u, v).
    fn cell(&self, u: f64, v: f64) -> (i32, i32) {
        let (a, bb) = (u - PIVOT.0, v - PIVOT.1);
        (
            (self.anchor.0 + self.c * a - self.s * bb).floor() as i32,
            (self.anchor.1 + self.s * a + self.c * bb).floor() as i32,
        )
    }

    /// Visits the world cells within `r` of the square-frame point `c` with their offset (du, dv) from it.
    fn around(&self, c: (f64, f64), r: f64, mut f: impl FnMut(i32, i32, f64, f64)) {
        let (cx, cz) = self.cell(c.0, c.1);
        let n = r.ceil() as i32 + 2;
        for x in cx - n..=cx + n {
            for z in cz - n..=cz + n {
                let (u, v) = self.local(x, z);
                if x >= 0 && z >= 0 {
                    f(x, z, u - c.0, v - c.1);
                }
            }
        }
    }
}

/// Domed cap: radius `r` shrinking like an ellipse of height `hgt` from layer `h0`, a shell about 1.3 cells thick;
/// `keep` filters offsets (a half dome).
fn dome(
    g: &mut Grid,
    fr: &Frame,
    c: (f64, f64),
    r: f64,
    h0: i32,
    hgt: i32,
    keep: &dyn Fn(f64, f64) -> bool,
) {
    let rad = |k: i32| {
        r * (1.0 - (f64::from(k) / f64::from(hgt)).powi(2))
            .max(0.0)
            .sqrt()
    };
    for k in 0..hgt {
        let (rk, rn) = (rad(k), rad(k + 1));
        fr.around(c, r, |x, z, du, dv| {
            let d = du.hypot(dv);
            if d <= rk && (d > rn - 1.3 || k == hgt - 1) && keep(du, dv) {
                put(g, x, h0 + k, z, b(CAP));
            }
        });
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Parts

/// Underground foundation and the two plinth layers, solid under the whole footprint.
fn plinth(g: &mut Grid) {
    let mut rects = vec![(BODY_X, BODY_Z), (NAVE_X, NAVE_Z), ((0, 2), (10, 29))];
    for tz in TOWER_Z {
        rects.push(((W_TOWER_X, W_TOWER_X + 7), (tz, tz + 7)));
        rects.push(((E_TOWER_X, E_TOWER_X + 7), (tz, tz + 7)));
    }
    for (x, z) in rects {
        fillh(g, x, (-GY, 1), z, b(BASE));
    }
}

/// Nave, aisles and transept as hollow walls, with the stone socle at the foot.
fn body(g: &mut Grid) {
    shell(g, BODY_X, BODY_Z, (2, AISLE_TOP), 2, b(WALL));
    shell(g, NAVE_X, NAVE_Z, (2, NAVE_TOP), 2, b(WALL));
    shell(g, TRANS_X, BODY_Z, (2, NAVE_TOP), 2, b(WALL));
    // the nave interior runs through the crossing
    clearh(
        g,
        (NAVE_X.0 + 2, NAVE_X.1 - 2),
        (2, NAVE_TOP),
        (NAVE_Z.0 + 2, NAVE_Z.1 - 2),
    );
    shell(g, BODY_X, BODY_Z, (2, SOCLE), 2, b(BASE));
    shell(g, NAVE_X, NAVE_Z, (2, SOCLE), 2, b(BASE));
}

/// Roofs: grey metal over nave, transept and aisles.
fn roofs(g: &mut Grid) {
    let h0 = NAVE_TOP + 1;
    let mut r = Roof::default();
    r.gable(NAVE_X, NAVE_Z, h0, true);
    r.emit(g, h0, ROOF_STAIR, ROOF, WALL);
    // transept arms: lean-to roofs against the nave wall; the nave roof runs on over the crossing
    lean_to(g, TRANS_X, (BODY_Z.0, NAVE_Z.0 - 1), h0, true);
    lean_to(g, TRANS_X, (NAVE_Z.1 + 1, BODY_Z.1), h0, false);
    for xr in [(BODY_X.0, TRANS_X.0 - 1), (TRANS_X.1 + 1, BODY_X.1)] {
        lean_to(g, xr, (BODY_Z.0, NAVE_Z.0 - 1), AISLE_TOP + 1, true);
        lean_to(g, xr, (NAVE_Z.1 + 1, BODY_Z.1), AISLE_TOP + 1, false);
    }
}

/// Window bays on the aisle, transept and clerestory walls.
fn bays_all(g: &mut Grid) {
    for (side, o) in [(Dir::N, BODY_Z.0), (Dir::S, BODY_Z.1)] {
        let f = Face { side, o };
        bays(
            g,
            f,
            BODY_X.0,
            TRANS_X.0 - 2,
            (6, 11),
            (4, AISLE_TOP - 1),
            true,
        );
        bays(
            g,
            f,
            TRANS_X.1 + 2,
            BODY_X.1,
            (6, 11),
            (4, AISLE_TOP - 1),
            true,
        );
        // the transept end: wall to the nave height with windows below and a tall one in the gable
        bays(g, f, TRANS_X.0, TRANS_X.1, (6, 11), (4, NAVE_TOP - 1), true);
        window(g, f, 28, 2, 14, 18, true);
    }
    for (side, o) in [(Dir::N, NAVE_Z.0), (Dir::S, NAVE_Z.1)] {
        let f = Face { side, o };
        bays(
            g,
            f,
            BODY_X.0,
            TRANS_X.0 - 2,
            (17, 19),
            (16, NAVE_TOP - 1),
            false,
        );
        bays(
            g,
            f,
            TRANS_X.1 + 2,
            BODY_X.1 - 2,
            (17, 19),
            (16, NAVE_TOP - 1),
            false,
        );
    }
}

/// The west facade: the portico with six columns and a pediment, doors and a rose window over it.
fn portico(g: &mut Grid) {
    // doors in the facade wall (x = 3): one tall central door, two small side doors
    let f = Face { side: Dir::W, o: 3 };
    for (a, w, h) in [(18, 4, 8), (13, 2, 5), (25, 2, 5)] {
        for i in 0..w {
            for hh in 2..=h {
                let (x, z) = f.cell(a + i, 0);
                put(g, x, hh, z, b(DARK_OAK_PLANKS));
            }
        }
        for hh in 2..=h + 1 {
            for aa in [a - 1, a + w] {
                let (x, z) = f.cell(aa, 0);
                put(g, x, hh, z, b(TRIM));
            }
        }
        for aa in a - 1..=a + w {
            let (x, z) = f.cell(aa, 0);
            put(g, x, h + 2, z, b(TRIM));
        }
        let (x, z) = f.cell(a, 0);
        put(g, x, h + 1, z, hung(SMOOTH_QUARTZ_STAIRS, Dir::N));
        let (x, z) = f.cell(a + w - 1, 0);
        put(g, x, h + 1, z, hung(SMOOTH_QUARTZ_STAIRS, Dir::S));
    }
    // upper windows over the portico
    for a in [14, 17, 21, 24] {
        window(g, f, a, 2, 17, 21, true);
    }
    // rose window high in the nave gable
    for z in 13..=26 {
        for h in 22..=29 {
            let (dz, dh) = (f64::from(z) + 0.5 - 20.0, f64::from(h) + 0.5 - 25.5);
            let d = dz.hypot(dh);
            if d <= 2.6 {
                g.clear(3, GY + h, z);
                put(g, 4, h, z, b(GLASS_DARK));
            } else if d <= 3.4 {
                put(g, 3, h, z, b(TRIM));
            }
        }
    }
    // stylobate, columns, entablature, pediment
    fillh(g, (0, 2), (2, 2), (10, 29), b(BASE));
    for z in [12, 15, 18, 21, 24, 27] {
        put(g, 1, 3, z, b(TRIM));
        for h in 4..=12 {
            put(g, 1, h, z, b(QUARTZ_PILLAR));
        }
        put(g, 1, 13, z, b(CHISELED_QUARTZ_BLOCK));
    }
    fillh(g, (0, 2), (14, 15), (10, 29), b(TRIM));
    for x in 0..=2 {
        for z in 10..=29 {
            put(g, x, 16, z, Part::Slab(SMOOTH_QUARTZ_SLAB, false));
        }
    }
    for z in 10..=29 {
        let dist = (z - 10).min(29 - z);
        let c = (f64::from(dist + 1) * 0.7).round() as i32;
        for x in 0..=2 {
            for k in 0..c / 2 {
                put(g, x, 17 + k, z, b(TRIM));
            }
            if c % 2 == 1 {
                put(g, x, 17 + c / 2, z, Part::Slab(SMOOTH_QUARTZ_SLAB, false));
            }
        }
    }
    // relief panel (the Presentation of the Lord) in the tympanum, flush with the pediment face
    for z in 15..=24 {
        for h in 17..=18 {
            if g.get(0, GY + h, z)
                .is_some_and(|p| matches!(p, Part::Block(_)))
            {
                put(g, 0, h, z, b(CHISELED_SANDSTONE));
            }
        }
    }
}

/// One corner tower 8 x 8 on `(x0, z0)`: shaft, balustraded roof, open belfry, bulbous green cap, lantern and cross.
/// `free` says which faces (N, S, W, E) stand clear of the nave and aisles.
fn tower(g: &mut Grid, x0: i32, z0: i32, free: [bool; 4]) {
    let (xs, zs) = ((x0, x0 + 7), (z0, z0 + 7));
    shell(g, xs, zs, (2, 26), 2, b(WALL));
    shell(g, xs, zs, (2, SOCLE), 2, b(BASE));
    let faces = [
        (Dir::N, z0, x0, free[0]),
        (Dir::S, z0 + 7, x0, free[1]),
        (Dir::W, x0, z0, free[2]),
        (Dir::E, x0 + 7, z0, free[3]),
    ];
    for (side, o, a0, open) in faces {
        let f = Face { side, o };
        pilaster(g, f, a0, 4, 25);
        pilaster(g, f, a0 + 7, 4, 25);
        for a in a0..=a0 + 7 {
            let (x, z) = f.cell(a, 0);
            put(g, x, 17, z, b(PILASTER));
        }
        if open {
            window(g, f, a0 + 3, 2, 8, 15, true);
        }
        window(g, f, a0 + 3, 2, 20, 23, true);
    }
    cornice(g, 26);
    // roof of the shaft with a balustrade and corner pinnacles
    fillh(g, xs, (27, 27), zs, b(WALL));
    for x in x0..=x0 + 7 {
        for z in z0..=z0 + 7 {
            let rim = x == x0 || x == x0 + 7 || z == z0 || z == z0 + 7;
            let corner = (x == x0 || x == x0 + 7) && (z == z0 || z == z0 + 7);
            if corner {
                for h in 28..=30 {
                    put(g, x, h, z, b(QUARTZ_PILLAR));
                }
                put(g, x, 31, z, b(GOLD_BLOCK));
            } else if rim {
                put(g, x, 28, z, Part::Joined(SANDSTONE_WALL));
            }
        }
    }
    // belfry: 6 x 6 with four corner piers and a 4-wide arched opening on each face
    let (bx, bz) = ((x0 + 1, x0 + 6), (z0 + 1, z0 + 6));
    shell(g, bx, bz, (28, 38), 2, b(WALL));
    for (side, o, a0) in [
        (Dir::N, bz.0, bx.0),
        (Dir::S, bz.1, bx.0),
        (Dir::W, bx.0, bz.0),
        (Dir::E, bx.1, bz.0),
    ] {
        let f = Face { side, o };
        let (lo, hi) = f.lo_hi();
        for a in a0 + 1..=a0 + 4 {
            for h in 30..=36 {
                for d in 0..2 {
                    let (x, z) = f.cell(a, d);
                    g.clear(x, GY + h, z);
                }
            }
        }
        for h in 28..=38 {
            for a in [a0, a0 + 5] {
                let (x, z) = f.cell(a, 0);
                put(g, x, h, z, b(QUARTZ_PILLAR));
            }
        }
        let (x, z) = f.cell(a0 + 1, 0);
        put(g, x, 36, z, hung(SMOOTH_QUARTZ_STAIRS, lo));
        let (x, z) = f.cell(a0 + 4, 0);
        put(g, x, 36, z, hung(SMOOTH_QUARTZ_STAIRS, hi));
        for a in a0 + 1..=a0 + 4 {
            let (x, z) = f.cell(a, 0);
            put(g, x, 37, z, b(TRIM));
        }
    }
    fillh(g, xs, (39, 39), zs, b(TRIM));
    cornice(g, 39);
}

/// Grey zinc domed helmet, lantern, small cap and a gold cross of the tower on `(x0, z0)`.
fn tower_cap(g: &mut Grid, fr: &Frame, x0: i32, z0: i32) {
    let c = (f64::from(x0) + 4.0, f64::from(z0) + 4.0);
    for (k, r) in [3.7, 4.0, 3.9, 3.5, 2.9, 2.1, 1.4].iter().enumerate() {
        fr.around(c, 4.0, |x, z, du, dv| {
            if du.hypot(dv) <= *r {
                put(g, x, 40 + k as i32, z, b(CAP));
            }
        });
    }
    for h in 47..=48 {
        fr.around(c, 2.0, |x, z, du, dv| {
            if du.hypot(dv) <= 1.3 {
                put(
                    g,
                    x,
                    h,
                    z,
                    b(if h == 48 { GLASS_DARK } else { SMOOTH_QUARTZ }),
                );
            }
        });
    }
    fr.around(c, 3.0, |x, z, du, dv| {
        if du.hypot(dv) <= 1.8 {
            put(g, x, 49, z, b(CAP));
        }
    });
    cross(g, fr, c, 50);
}

/// Gold cross standing from layer `h0` at square-frame point `c`: a post three high with arms along the facade.
fn cross(g: &mut Grid, fr: &Frame, c: (f64, f64), h0: i32) {
    let (x, z) = fr.cell(c.0, c.1);
    for h in h0..h0 + 3 {
        put(g, x, h, z, b(GOLD_BLOCK));
    }
    for du in [-1.0, 1.0] {
        let (x, z) = fr.cell(c.0 + du, c.1);
        put(g, x, h0 + 1, z, b(GOLD_BLOCK));
    }
}

fn towers(g: &mut Grid) {
    tower(g, W_TOWER_X, TOWER_Z[0], [true, false, true, false]);
    tower(g, W_TOWER_X, TOWER_Z[1], [false, true, true, false]);
    tower(g, E_TOWER_X, TOWER_Z[0], [true, false, false, true]);
    tower(g, E_TOWER_X, TOWER_Z[1], [false, true, false, true]);
}

/// Rounded altar apse with five windows and a green half-dome.
fn apse(g: &mut Grid, fr: &Frame) {
    let c = (APSE.0, APSE.1);
    let east = |du: f64, _dv: f64| du >= 0.0;
    fr.around(c, APSE.2 + 1.0, |x, z, du, dv| {
        let d = du.hypot(dv);
        if !east(du, dv) {
            return;
        }
        if d <= APSE.2 {
            fillh(g, (x, x), (-GY, 1), (z, z), b(BASE));
        }
        if d <= APSE.2 && d > APSE.2 - 2.0 {
            for h in 2..=17 {
                put(g, x, h, z, b(if h <= SOCLE { BASE } else { WALL }));
            }
            let ang = dv.atan2(du).to_degrees();
            if [-45.0, -22.5, 0.0, 22.5, 45.0]
                .iter()
                .any(|a: &f64| (a - ang).abs() < 4.0)
            {
                for h in 7..=13 {
                    if d > APSE.2 - 1.0 {
                        g.clear(x, GY + h, z);
                    } else {
                        put(g, x, h, z, b(GLASS_DARK));
                    }
                }
            }
        }
        if d > APSE.2 && d <= APSE.2 + 1.0 && g.get(x, GY + 17, z).is_none() {
            put(g, x, 17, z, Part::Slab(SMOOTH_QUARTZ_SLAB, true));
        }
    });
    dome(g, fr, c, APSE.2, 18, 6, &east);
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    plinth(&mut g);
    body(&mut g);
    bays_all(&mut g);
    cornice(&mut g, AISLE_TOP);
    cornice(&mut g, NAVE_TOP);
    roofs(&mut g);
    portico(&mut g);
    towers(&mut g);
    let (mut world, anchor) = turn(&g, TURN_DEG, PIVOT);
    debug_assert_eq!(
        (anchor.0.round() as i32, anchor.1.round() as i32),
        ANCH,
        "pivot moved: update ANCH"
    );
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    let fr = Frame { c, s, anchor };
    apse(&mut world, &fr);
    for tz in TOWER_Z {
        tower_cap(&mut world, &fr, W_TOWER_X, tz);
        tower_cap(&mut world, &fr, E_TOWER_X, tz);
    }
    // The turn can leave a cross arm touching its shaft only at a corner: bridge it.
    tie_small(&mut world, GROUND_Y, 8);
    finish(&world)
}
