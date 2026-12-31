//! Ponte Vecchio (Florence, Q208633) at one block per metre, x east, y up, z south.
//!
//! Real size: three segmental stone arches over the Arno, spans 27 / 30 / 27 m, rises 3.5-4.4 m (span:rise about 5-6.5),
//! 95 m long, about 20 m wide (en.wikipedia "Ponte Vecchio"; it.wikipedia "Ponte Vecchio": lunghezza 95 m, larghezza 20 m,
//! luce massima 30 m, arco ribassato, pietraforte; Wikidata Q208633). Lined on both sides with goldsmiths' shops (ochre
//! facades, dark green shutters, red tile roofs), their back shops (retrobotteghe) cantilevered over the river on wooden
//! brackets, the Vasari Corridor (1565) along the upstream (east) side on top of the shops, and an open central stretch
//! with a loggia of three arches on the east side and a terrace on the west side.
//!
//! The OSM bridge way 24999532 (end nodes 102 m apart, bearing 118.0 deg) gives the axis; the OSM bridge outline (relation
//! 5342094) gives the 22 m width (v -11..+11 from the axis, east side at v < 0), the shop rows, the 8 m street between them
//! and the jags where the back shops hang out. The model is built SQUARE with the axis along +x (x = metres from the
//! north abutment, z = 24 + v) and turned onto its bearing with `kit::turn`.
//!
//! Heights (the street continues seamlessly into the OSM approach streets). In the generated map the north
//! street surface is the layer below `GROUND_Y`, the south street one layer higher, and the river surface is level with the
//! north street. The paving therefore starts at street level at both abutments (tangent), eases up to `DECK` blocks over the
//! arches and tilts one block from north to south. The arches spring from the water surface.

use super::kit::*;
use std::f64::consts::PI;

/// Point on the ground the model anchor is pinned to: the axis origin, 1.35 m east-of-axis offset from the north end node of
/// OSM bridge way 24999532 (1.2 m west, 0.6 m north of it) so that the 116.5 deg axis passes the street centre lines at both
/// abutments within 1.4 m on either side.
pub const LAT: f64 = 43.7684253;
pub const LON: f64 = 11.2534291;
/// OSM elements the model replaces besides those tagged `wikidata=Q208633`: the bridge deck way and its two sidewalks, the
/// pedestrian bridge area and the Vasari Corridor building part. The approach ways 23298792 and 24999537 stay.
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 24_999_532),
    ("way", 774_705_941),
    ("way", 774_705_951),
    ("relation", 2_302_813),
    ("way", 1_570_365_121),
];
/// Model XZ that lands on (`LAT`, `LON`): the turned model's pivot, set in `build`.
pub const ANCHOR_X: f64 = 58.0;
pub const ANCHOR_Z: f64 = 6.0;
/// Model layer at ground level (the street surface is the layer below).
pub const GROUND_Y: i32 = GY;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// The anchor cell only (it samples the ground level); the bridge ways are removed through `OSM_IDS`.
pub const SUPPRESS_HALF_X: f64 = 1.0;
pub const SUPPRESS_HALF_Z: f64 = 1.0;
pub const REACH_M: i32 = 104;
pub const HEIGHT: i32 = 23;

/// Model layer at ground level; the street surface at the north abutment is `GY - 1`.
const GY: i32 = 8;
/// Length of the bridge along its axis (distance between the OSM bridge way's end nodes), m.
const LEN: i32 = 102;
/// Model z of the axis (v = 0); v grows to the west (downstream), z = ZC + v.
const ZC: i32 = 24;
/// Bearing of the axis, degrees clockwise from east (north end node to south end node).
const BEARING: f64 = 116.5;

/// Paving height over the street at the arches, blocks, the length over which it eases up, and the north-south tilt.
const DECK: f64 = 6.5;
const RAMP: f64 = 22.0;
const TILT: f64 = 1.0;
/// Street (8 m) and the shop rows beside it: v of the outer wall and of the street facade.
const ROAD: (i32, i32) = (-4, 3);
const EAST: (i32, i32) = (-11, -5);
const WEST: (i32, i32) = (4, 10);
/// The three arches: first and last x of the opening and the rise.
const ARCHES: [(i32, i32, f64); 3] = [(4, 31, 3.5), (34, 64, 4.4), (67, 94, 3.5)];
/// Pier x ranges (end exclusive).
const PIERS: [(i32, i32); 2] = [(31, 34), (64, 67)];
/// Shop bays by x edges: north shops, south shops. The stretch between is the open centre.
const NORTH_EDGES: [i32; 7] = [1, 7, 14, 20, 27, 33, 40];
const SOUTH_EDGES: [i32; 7] = [60, 67, 74, 81, 88, 95, 102];
const CENTRE: (i32, i32) = (40, 60);
/// Wall storeys: floor layers over the base and the cornice layer.
const WEST_FLOORS: [i32; 3] = [0, 4, 7];
const WEST_TOP: i32 = 10;
const EAST_TOP: i32 = 8;

/// Roof tiles (coppi): warm orange terracotta, a smooth red sandstone variant on every fourth bay, slabs in the same orange.
const TILE: Block = ORANGE_TERRACOTTA;
const TILE_SLAB: Block = SMOOTH_RED_SANDSTONE_SLAB;

fn tile(k: usize) -> Block {
    if k % 4 == 2 {
        SMOOTH_RED_SANDSTONE
    } else {
        TILE
    }
}

/// Depth of the back shops over the river (cells beyond the outer wall) at column `x`: the OSM outline jags out at
/// u 31-34 and u 64-69 (v about 14 and 15), elsewhere two cells.
fn annex_depth(x: i32) -> i32 {
    match x {
        31..=33 => 3,
        64..=68 => 4,
        63 | 69..=71 => 3,
        _ => 2,
    }
}

/// Deterministic scatter in 0..100 for subtle block variation.
fn noise(x: i32, y: i32, z: i32) -> i32 {
    let h = (x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663) ^ z.wrapping_mul(83_492_791))
        as u32;
    ((h ^ (h >> 13)).wrapping_mul(0x85eb_ca6b) >> 16) as i32 % 100
}

/// Cell column for the street coordinate v (grows west).
fn zv(v: i32) -> i32 {
    ZC + v
}

/// Height of the paving surface over the north street surface at the centre of cell `x`, blocks.
fn deck_height(x: i32) -> f64 {
    let t = f64::from(x) + 0.5;
    let e = t.min(f64::from(LEN) - t);
    let s = if e >= RAMP {
        1.0
    } else {
        (1.0 - (PI * e / RAMP).cos()) / 2.0
    };
    DECK * s + TILT * t / f64::from(LEN)
}

/// Layer of the top paving of column `x`, and whether it is a bottom slab (half block) on that layer.
fn deck_top(x: i32) -> (i32, bool) {
    let k = (deck_height(x) * 2.0).round() as i32;
    if k % 2 == 0 {
        (GY - 1 + k / 2, false)
    } else {
        (GY + (k - 1) / 2, true)
    }
}

/// Soffit height over the water surface (`GY`) at column `x`, if it lies under an arch.
fn soffit(x: i32) -> Option<f64> {
    let t = f64::from(x) + 0.5;
    ARCHES.iter().find_map(|&(a, b, rise)| {
        let (a, b) = (f64::from(a), f64::from(b));
        if t <= a || t >= b {
            return None;
        }
        let half = (b - a) / 2.0;
        let rho = (half * half + rise * rise) / (2.0 * rise);
        let d = t - (a + b) / 2.0;
        Some((rho * rho - d * d).sqrt() - (rho - rise))
    })
}

/// Pietraforte ashlar: sandstone with cut courses and a few stone bricks.
fn ashlar(x: i32, y: i32, z: i32) -> Part {
    let n = noise(x / 2, y, z / 2);
    if n >= 93 {
        b(STONE_BRICKS)
    } else if y % 3 == 0 || n < 12 {
        b(CUT_SANDSTONE)
    } else {
        b(SANDSTONE)
    }
}

/// Paving: flagstones of grey stone.
fn paving(x: i32, y: i32, z: i32) -> Part {
    match noise(x, y, z) {
        0..=64 => b(SMOOTH_STONE),
        65..=84 => b(POLISHED_ANDESITE),
        85..=94 => b(STONE),
        _ => b(ANDESITE),
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    body(&mut g);
    cutwaters(&mut g);
    let east = Row { west: false };
    let west = Row { west: true };
    for (k, w) in NORTH_EDGES.windows(2).enumerate() {
        east.bay(&mut g, w[0], w[1], k, false);
        west.bay(&mut g, w[0], w[1], k, k >= 1);
    }
    for (k, w) in SOUTH_EDGES.windows(2).enumerate() {
        east.bay(&mut g, w[0], w[1], k + 6, k == 1);
        west.bay(&mut g, w[0], w[1], k + 6, k <= 1);
    }
    centre(&mut g);
    chimneys(&mut g);
    let (g, _anchor) = turn(&g, BEARING, (0.0, f64::from(ZC)));
    finish(&g)
}

/// The stone body: piers and abutments, the three arches with their rings, the water under them and the paving.
fn body(g: &mut Grid) {
    let (v0, v1) = (EAST.0, WEST.1);
    for x in 0..LEN {
        let (deck, slab) = deck_top(x);
        let solid_top = if slab { deck - 1 } else { deck };
        let under_water = (ARCHES[0].0..ARCHES[2].1).contains(&x);
        let (lo, hi) = if x == 0 || x == LEN - 1 {
            (ROAD.0, ROAD.1)
        } else {
            (v0, v1)
        };
        for v in lo..=hi {
            let z = zv(v);
            let bottom = if under_water { GY - 5 } else { GY - 1 };
            match soffit(x) {
                Some(ys) => {
                    let n = ys.floor() as i32;
                    for y in GY - 4..GY {
                        g.set(x, y, z, b(WATER));
                    }
                    let ring = GY + n;
                    if ys - f64::from(n) >= 0.5 {
                        g.set(x, ring, z, Part::Slab(CUT_SANDSTONE_SLAB, true));
                    } else {
                        g.set(x, ring, z, b(CUT_SANDSTONE));
                    }
                    // Voussoirs: a ring of cut stone about a block and a half thick on both faces.
                    let face = v == v0 || v == v1;
                    for y in ring + 1..=solid_top {
                        let near = f64::from(y - GY) <= ys + 1.4;
                        g.set(
                            x,
                            y,
                            z,
                            if face && near {
                                b(SMOOTH_SANDSTONE)
                            } else {
                                ashlar(x, y, z)
                            },
                        );
                    }
                }
                None => {
                    for y in bottom..=solid_top {
                        g.set(x, y, z, ashlar(x, y, z));
                    }
                }
            }
            if slab {
                g.set(x, deck, z, Part::Slab(SMOOTH_STONE_SLAB, false));
            } else {
                g.set(x, deck, z, paving(x, deck, z));
            }
        }
    }
}

/// Pointed cutwaters on both faces of the piers, capped with slabs just above the water.
fn cutwaters(g: &mut Grid) {
    for &(a, c) in &PIERS {
        let mid = (a + c) / 2;
        for sign in [-1, 1] {
            let base = if sign < 0 { zv(EAST.0) } else { zv(WEST.1) };
            for x in a..c {
                let z1 = base + sign;
                for y in GY - 5..=GY + 1 {
                    g.set(x, y, z1, ashlar(x, y, z1));
                }
                g.set(x, GY + 2, z1, Part::Slab(CUT_SANDSTONE_SLAB, false));
            }
            let z2 = base + 2 * sign;
            for y in GY - 5..=GY {
                g.set(mid, y, z2, ashlar(mid, y, z2));
            }
            g.set(mid, GY + 1, z2, Part::Slab(CUT_SANDSTONE_SLAB, false));
        }
    }
}

/// Which side a row of shops stands on.
struct Row {
    west: bool,
}

/// Facade colours of the bays: ochre, cream, pale and a touch of salmon.
const WALLS: [Block; 6] = [
    YELLOW_TERRACOTTA,
    SMOOTH_SANDSTONE,
    YELLOW_TERRACOTTA,
    WHITE_TERRACOTTA,
    SANDSTONE,
    ORANGE_TERRACOTTA,
];

impl Row {
    /// Street coordinate v of depth j (0 = outer wall on the river, 6 = facade on the street).
    fn v(&self, j: i32) -> i32 {
        if self.west {
            WEST.1 - j
        } else {
            EAST.0 + j
        }
    }

    fn out(&self) -> Dir {
        if self.west {
            Dir::S
        } else {
            Dir::N
        }
    }

    /// Layer of the bay's floor: the highest paving under it.
    fn floor(x0: i32, x1: i32) -> i32 {
        (x0..x1.min(LEN)).map(|x| deck_top(x).0).max().unwrap_or(GY)
    }

    /// One shop bay between x0 (its party wall) and x1.
    fn bay(&self, g: &mut Grid, x0: i32, x1: i32, k: usize, back_shop: bool) {
        let x1 = x1.min(LEN);
        let w = x1 - x0;
        let fb = Self::floor(x0, x1);
        let wall = WALLS[(k * 5 + usize::from(self.west) * 2) % WALLS.len()];
        let top = if self.west { WEST_TOP } else { EAST_TOP };
        for x in x0..x1 {
            let i = x - x0;
            for j in 0..=6 {
                let z = zv(self.v(j));
                let (deck, slab) = deck_top(x);
                // Solid foundation from the paving up to the floor layer.
                let start = if slab { deck } else { deck + 1 };
                for y in start..fb {
                    g.set(x, y, z, b(SANDSTONE));
                }
                for yy in 0..=top {
                    if let Some(p) = self.cell(i, j, yy, w, wall, x) {
                        g.set(x, fb + yy, z, p);
                    }
                }
            }
        }
        // Closing wall of the last bay of a run.
        if x1 < LEN && !(CENTRE.0..CENTRE.1).contains(&x1) {
            for j in 0..=6 {
                let z = zv(self.v(j));
                for yy in 0..=top {
                    g.set(x1, fb + yy, z, b(CUT_SANDSTONE));
                }
            }
        }
        self.roof(g, x0, x1, fb, k);
        if back_shop {
            self.back_shop(g, x0, x1, fb, wall, k);
        }
    }

    /// A block of the walls and floors at depth j, storey height yy, or None for air.
    fn cell(&self, i: i32, j: i32, yy: i32, w: i32, wall: Block, x: i32) -> Option<Part> {
        let face = j == 0 || j == 6;
        // The corridor on the east side is narrower: it ends at j = 4.
        if !self.west && yy >= 4 {
            return self.corridor_cell(j, yy, x);
        }
        if i == 0 {
            return Some(if face { b(CUT_SANDSTONE) } else { b(wall) });
        }
        if yy == 0 {
            return Some(if face { b(SANDSTONE) } else { b(SPRUCE_PLANKS) });
        }
        let top = if self.west { WEST_TOP } else { 3 };
        if (self.west && WEST_FLOORS.contains(&yy)) || yy == top {
            return Some(if face {
                b(CUT_SANDSTONE)
            } else {
                b(SPRUCE_PLANKS)
            });
        }
        if !face {
            return None;
        }
        let ww = if w >= 7 { 2 } else { 1 };
        let ws = (w - ww + 1) / 2;
        let is_window = i >= ws && i < ws + ww;
        let is_shutter = i == ws - 1 || i == ws + ww;
        if yy <= 3 {
            // Shopfront: wooden shutters with a display window.
            return Some(if (1..w - 1).contains(&i) && yy <= 2 {
                if is_window {
                    Part::Joined(GLASS_PANE)
                } else {
                    b(SPRUCE_PLANKS)
                }
            } else {
                b(wall)
            });
        }
        let floor_y = *WEST_FLOORS.iter().filter(|&&f| f < yy).max().unwrap_or(&0);
        if (1..=2).contains(&(yy - floor_y)) {
            if is_window {
                return Some(Part::Joined(GLASS_PANE));
            }
            if is_shutter {
                return Some(b(GREEN_STAINED_HARDENED_CLAY));
            }
        }
        Some(b(wall))
    }

    /// The Vasari Corridor above the east shops: j 0..=4 only, with small windows; j 5 and 6 carry the lean-to roof.
    fn corridor_cell(&self, j: i32, yy: i32, x: i32) -> Option<Part> {
        if j > 4 {
            return None;
        }
        let face = j == 0 || j == 4;
        if yy == 4 || yy == EAST_TOP {
            return Some(if face {
                b(CUT_SANDSTONE)
            } else {
                b(SPRUCE_PLANKS)
            });
        }
        if !face {
            return None;
        }
        if yy == 6 && x % 3 == 1 {
            return Some(Part::Joined(GLASS_PANE));
        }
        Some(b(YELLOW_TERRACOTTA))
    }

    /// Red tile roofs: a gable over the corridor and a lean-to over the street half of the east shops, or a shallow gable
    /// over each west bay.
    fn roof(&self, g: &mut Grid, x0: i32, x1: i32, fb: i32, k: usize) {
        let (t, slab) = (tile(k), TILE_SLAB);
        for x in x0..x1 {
            let put = |g: &mut Grid, j: i32, y: i32, p: Part| g.set(x, fb + y, zv(self.v(j)), p);
            if self.west {
                let r = WEST_TOP + 1;
                for j in 0..=6 {
                    put(g, j, r, b(t));
                }
                put(g, -1, r, Part::Slab(slab, false));
                put(g, 1, r + 1, Part::Slab(slab, false));
                put(g, 2, r + 1, b(t));
                put(g, 3, r + 1, b(t));
                put(g, 3, r + 2, Part::Slab(slab, false));
                put(g, 4, r + 1, b(t));
                put(g, 5, r + 1, Part::Slab(slab, false));
                put(g, 7, r, Part::Slab(slab, false));
            } else {
                let r = EAST_TOP + 1;
                for j in 0..=4 {
                    put(g, j, r, b(t));
                }
                put(g, -1, r, Part::Slab(slab, false));
                put(g, 1, r + 1, Part::Slab(slab, false));
                put(g, 2, r + 1, b(t));
                put(g, 2, r + 2, Part::Slab(slab, false));
                put(g, 3, r + 1, Part::Slab(slab, false));
                put(g, 5, r, Part::Slab(slab, false));
                // Lean-to over the street half of the ground floor shops.
                put(g, 5, 4, b(t));
                put(g, 6, 4, Part::Slab(slab, false));
                put(g, 7, 4, Part::Slab(slab, false));
            }
        }
    }

    /// Back shop hanging over the river on wooden brackets, `annex_depth` cells deep at the second storey.
    fn back_shop(&self, g: &mut Grid, x0: i32, x1: i32, fb: i32, wall: Block, k: usize) {
        let inn = self.out().back();
        for x in x0..x1.min(LEN) {
            let i = x - x0;
            let depth = annex_depth(x);
            // Party walls: at the bay's first column and where a neighbour column is shallower.
            let low = |n: i32| {
                if (x0..x1).contains(&n) {
                    annex_depth(n)
                } else {
                    depth
                }
            };
            let side = if i == 0 {
                0
            } else {
                low(x - 1).min(low(x + 1))
            };
            for d in 1..=depth {
                let z = zv(self.v(-d));
                // Floor beams and brackets.
                g.set(x, fb + 3, z, Part::Slab(DARK_OAK_SLAB, true));
                g.set(x, fb + 4, z, b(SPRUCE_PLANKS));
                if d == 1 && (i == 1 || i == x1 - x0 - 2) {
                    g.set(x, fb + 2, z, hung(DARK_OAK_STAIRS, inn));
                }
                if d == 2 && (i == 1 || i == x1 - x0 - 2) {
                    g.set(x, fb + 2, z, Part::Slab(DARK_OAK_SLAB, true));
                }
                // Roof of the annex, rising against the main wall in half-block steps.
                let r = depth - d;
                if r == 0 {
                    g.set(x, fb + 9, z, Part::Slab(TILE_SLAB, false));
                } else {
                    g.set(x, fb + 9, z, b(tile(k)));
                    if r >= 2 {
                        g.set(x, fb + 10, z, Part::Slab(TILE_SLAB, false));
                    }
                }
                if d > side {
                    for yy in 5..=8 {
                        g.set(x, fb + yy, z, b(wall));
                    }
                }
            }
            // Outer wall of the annex.
            let zo = zv(self.v(-depth));
            for yy in 5..=8 {
                let window = (1..(x1 - x0 - 1)).contains(&i) && (yy == 6 || yy == 7) && i % 2 == 0;
                g.set(
                    x,
                    fb + yy,
                    zo,
                    if window {
                        Part::Joined(GLASS_PANE)
                    } else {
                        b(wall)
                    },
                );
            }
        }
    }
}

/// The open centre: a loggia of three arches on the east side under the Vasari Corridor with its three tall windows,
/// and a balustraded terrace on the west side.
fn centre(g: &mut Grid) {
    let (c0, c1) = CENTRE;
    let fb = Row::floor(c0, c1);
    let piers = [(40, 41), (46, 47), (52, 53), (58, 59)];
    let in_pier = |x: i32| piers.iter().any(|&(a, c)| x >= a && x <= c);
    for x in c0..c1 {
        let (deck, slab) = deck_top(x);
        let start = if slab { deck } else { deck + 1 };
        for v in EAST.0..=EAST.1 {
            let z = zv(v);
            let j = v - EAST.0;
            for y in start..fb {
                g.set(x, y, z, b(SANDSTONE));
            }
            g.set(x, fb, z, paving(x, fb, z));
            // Ground floor: piers, parapet on the river side, open on the street side.
            for yy in 1..=3 {
                if in_pier(x) {
                    g.set(
                        x,
                        fb + yy,
                        z,
                        if j == 0 || j == 6 {
                            ashlar(x, fb + yy, z)
                        } else {
                            b(SANDSTONE)
                        },
                    );
                } else if j == 0 && yy == 1 {
                    g.set(x, fb + yy, z, Part::Joined(STONE_BRICK_WALL));
                }
            }
            // Round-headed arches: stairs in the corners at the head of every opening.
            if !in_pier(x) && (j == 0 || j == 6) {
                let (left, right) = (in_pier(x - 1), in_pier(x + 1));
                if left {
                    g.set(x, fb + 3, z, hung(STONE_BRICK_STAIRS, Dir::W));
                } else if right {
                    g.set(x, fb + 3, z, hung(STONE_BRICK_STAIRS, Dir::E));
                } else {
                    g.set(x, fb + 3, z, b(STONE_BRICKS));
                }
            }
            if j <= 4 {
                let face = j == 0 || j == 4;
                // Corridor floor over the loggia, then the walls with three tall windows over the openings.
                g.set(
                    x,
                    fb + 4,
                    z,
                    if face {
                        b(CUT_SANDSTONE)
                    } else {
                        b(SPRUCE_PLANKS)
                    },
                );
                for yy in 5..EAST_TOP {
                    if face {
                        let open = !in_pier(x) && x > c0 + 1 && x < c1 - 2 && (5..=7).contains(&yy);
                        g.set(
                            x,
                            fb + yy,
                            z,
                            if open {
                                Part::Joined(GLASS_PANE)
                            } else {
                                b(YELLOW_TERRACOTTA)
                            },
                        );
                    }
                }
                g.set(
                    x,
                    fb + EAST_TOP,
                    z,
                    if face {
                        b(CUT_SANDSTONE)
                    } else {
                        b(SPRUCE_PLANKS)
                    },
                );
            }
        }
        east_roof(g, x, fb);
        // West terrace: paving to the parapet, stone balustrade, posts with lanterns.
        for v in WEST.0..=WEST.1 {
            let z = zv(v);
            for y in start..=fb {
                g.set(
                    x,
                    y,
                    z,
                    if y == fb {
                        paving(x, y, z)
                    } else {
                        b(SANDSTONE)
                    },
                );
            }
        }
        let zo = zv(WEST.1);
        let mid = (c0 + c1) / 2;
        if x == c0 || x == c1 - 1 || x == mid - 5 || x == mid + 4 {
            g.set(x, fb + 1, zo, b(CUT_SANDSTONE));
            g.set(x, fb + 2, zo, b(CUT_SANDSTONE));
            g.set(x, fb + 3, zo, Part::Slab(CUT_SANDSTONE_SLAB, false));
            g.set(x, fb + 4, zo, b(LANTERN));
        } else {
            g.set(x, fb + 1, zo, Part::Joined(STONE_BRICK_WALL));
        }
    }
}

/// The corridor's gabled tile roof over the centre, and the street-side lean-to over the loggia.
fn east_roof(g: &mut Grid, x: i32, fb: i32) {
    let put = |g: &mut Grid, j: i32, y: i32, p: Part| g.set(x, fb + y, zv(EAST.0 + j), p);
    let r = EAST_TOP + 1;
    for j in 0..=4 {
        put(g, j, r, b(TILE));
    }
    put(g, -1, r, Part::Slab(TILE_SLAB, false));
    put(g, 1, r + 1, Part::Slab(TILE_SLAB, false));
    put(g, 2, r + 1, b(TILE));
    put(g, 2, r + 2, Part::Slab(TILE_SLAB, false));
    put(g, 3, r + 1, Part::Slab(TILE_SLAB, false));
    put(g, 5, r, Part::Slab(TILE_SLAB, false));
    put(g, 5, 4, b(TILE));
    put(g, 6, 4, Part::Slab(TILE_SLAB, false));
    put(g, 7, 4, Part::Slab(TILE_SLAB, false));
}

/// A few chimney stacks on the west roofs.
fn chimneys(g: &mut Grid) {
    let runs = NORTH_EDGES.windows(2).chain(SOUTH_EDGES.windows(2));
    for w in runs {
        if w[0] % 2 == 0 {
            continue;
        }
        let fb = Row::floor(w[0], w[1]);
        let (x, z) = (w[0] + 3, zv(WEST.1 - 3));
        for y in WEST_TOP + 4..=WEST_TOP + 5 {
            g.set(x, fb + y, z, b(STONE_BRICKS));
        }
        g.set(x, fb + WEST_TOP + 6, z, Part::Slab(STONE_BRICK_SLAB, false));
    }
}
