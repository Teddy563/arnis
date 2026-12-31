//! St Mark's Campanile (Venice, Q754194) at one block per metre, x east, y up, z south.
//!
//! The bell tower on Piazza San Marco, 98.6 m tall (Wikipedia, Campanile di San Marco; OSM height tag):
//! a 12 m square red-brown brick shaft (50 m) with shallow vertical pilaster panels and slit windows, a
//! white Istrian stone belfry loggia (four arches a side, 12.6 m), the cubic attic with its reliefs
//! (about 6.4 m), a green copper pyramid spire (about 24.5 m) and the gilded angel Gabriel on a ball
//! (about 5 m). The square is 12.4 x 12.6 m in OSM (way 252637693) with its sides 19.5 degrees off the
//! axes (bearing -19.5, east toward south). Shaft, belfry and attic are built square and turned by
//! `kit::turn`; the pyramid and the angel are drawn straight into the world grid so they stay clean.
//! The Loggetta at the foot is a separate mapped building (OSM way 252637694) and is left to the generator.

use super::kit::*;

/// Point on the ground the model anchor is pinned to (centre of the mapped tower square).
pub const LAT: f64 = 45.4340361;
pub const LON: f64 = 12.3390440;
/// OSM building:parts of the tower (shaft, belfry, attic, spire, plinth) besides those tagged `wikidata=Q754194`.
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 252637717),
    ("way", 398015281),
    ("way", 813983655),
    ("way", 252637763),
    ("way", 810570624),
    ("way", 810570622),
    ("way", 252637696),
    ("way", 810570623),
];
/// Model XZ (centre of the tower) that lands on (`LAT`, `LON`).
pub const ANCHOR_X: f64 = ANCH.0 as f64;
pub const ANCHOR_Z: f64 = ANCH.1 as f64;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 2;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 9.0;
pub const SUPPRESS_HALF_Z: f64 = 9.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 10;
pub const HEIGHT: i32 = 99;

/// World cell of the tower centre after the turn (checked in `build`).
const ANCH: (i32, i32) = (9, 9);
/// Clockwise turn (degrees, east toward south) of the square model onto the real bearing.
const TURN_DEG: f64 = -19.5;
/// Square frame: cell x = u + OX, z = v + OZ, u and v 0 to 11.
const OX: i32 = 4;
const OZ: i32 = 4;
const SIDE: i32 = 12;

/// Layers above the ground: shaft top, belfry top, attic top, spire apex, angel top.
const SHAFT: i32 = 50;
const BELFRY: i32 = 62;
const ATTIC: i32 = 69;
const SPIRE_H: i32 = 24;

const BRICK_WALL: Block = BRICK;
const STONE_WHITE: Block = SMOOTH_QUARTZ;
const STONE_TRIM: Block = QUARTZ_BRICKS;
const COPPER: Block = WAXED_OXIDIZED_COPPER;
const COPPER_SLAB: Block = WAXED_OXIDIZED_CUT_COPPER_SLAB;

fn put(g: &mut Grid, u: i32, rel: i32, v: i32, part: Part) {
    g.set(OX + u, GROUND_Y + rel, OZ + v, part);
}

/// Whether a cell of the 12 x 12 square lies on the outer ring of the given thickness.
fn ring(u: i32, v: i32, t: i32) -> bool {
    u < t || v < t || u >= SIDE - t || v >= SIDE - t
}

/// Brick shaft: corner strips and a middle strip stand proud, the two panels between sit one cell back,
/// dark slits high up in the panels, white string course and floor at the top.
fn shaft(g: &mut Grid) {
    let strip = |c: i32| !(2..SIDE - 2).contains(&c) || (5..=6).contains(&c);
    for u in 0..SIDE {
        for v in 0..SIDE {
            // coordinate along the face the cell is on (corner cells count as proud)
            let along = if !(2..SIDE - 2).contains(&v) { u } else { v };
            let proud =
                strip(along) || (!(2..SIDE - 2).contains(&u) && !(2..SIDE - 2).contains(&v));
            let solid = ring(u, v, 2) && (proud || !ring(u, v, 1));
            put(g, u, -2, v, b(STONE_BRICKS));
            put(g, u, -1, v, b(STONE_BRICKS));
            for rel in 0..SHAFT - 1 {
                if !solid {
                    continue;
                }
                let p = if recessed_slit(u, v, rel) {
                    b(GLASS_SLIT)
                } else if rel < 2 {
                    b(STONE_TRIM)
                } else {
                    b(BRICK_WALL)
                };
                put(g, u, rel, v, p);
            }
            // floor of the lowest layer, string course and the floor under the belfry
            put(g, u, 0, v, b(STONE_TRIM));
            put(g, u, SHAFT - 1, v, b(STONE_TRIM));
            put(g, u, SHAFT, v, b(STONE_WHITE));
        }
    }
}

const GLASS_SLIT: Block = BLACK_STAINED_GLASS;

/// Slit window: the middle column of each 3-wide panel (cells 3 and 8 along a face), two layers tall.
fn recessed_slit(u: i32, v: i32, rel: i32) -> bool {
    let rows = [(10, 11), (20, 21), (30, 31), (40, 42), (45, 46)];
    if !rows.iter().any(|r| rel >= r.0 && rel <= r.1) {
        return false;
    }
    let mid = |c: i32| c == 3 || c == 8;
    (v == 1 && mid(u))
        || (v == SIDE - 2 && mid(u))
        || (u == 1 && mid(v))
        || (u == SIDE - 2 && mid(v))
}

/// Belfry loggia: stone corner piers, four one-cell arches on each side (cells 2, 4, 7, 9) open through
/// the tower, balustrade under, entablature above, ceiling under the attic.
fn belfry(g: &mut Grid) {
    let arch = |c: i32| matches!(c, 2 | 4 | 7 | 9);
    for u in 0..SIDE {
        for v in 0..SIDE {
            let corner = !(2..SIDE - 2).contains(&u) && !(2..SIDE - 2).contains(&v);
            let on_ring = ring(u, v, 1);
            for rel in SHAFT + 1..BELFRY {
                let k = rel - SHAFT;
                let p = if corner {
                    Some(b(if k == 1 || k == 11 {
                        STONE_TRIM
                    } else {
                        STONE_WHITE
                    }))
                } else if on_ring {
                    let c = if v == 0 || v == SIDE - 1 { u } else { v };
                    if (3..=9).contains(&k) && arch(c) {
                        None
                    } else if k <= 2 {
                        Some(Part::Joined(DIORITE_WALL))
                    } else if k == 10 {
                        Some(b(STONE_TRIM))
                    } else {
                        Some(b(STONE_WHITE))
                    }
                } else {
                    None
                };
                if let Some(p) = p {
                    put(g, u, rel, v, p);
                }
            }
            // ceiling of the loggia (the attic floor)
            put(g, u, BELFRY - 1, v, b(STONE_TRIM));
            // central bell chamber core, so the arches show a dark interior instead of the sky
            if (4..=7).contains(&u) && (4..=7).contains(&v) {
                for rel in SHAFT + 1..BELFRY - 1 {
                    put(
                        g,
                        u,
                        rel,
                        v,
                        b(if rel > SHAFT + 9 {
                            STONE_TRIM
                        } else {
                            DEEPSLATE_TILES
                        }),
                    );
                }
            }
        }
    }
}

/// Cubic attic: white stone walls with a recessed relief panel (gold lion of St Mark) on every face,
/// cornice on top.
fn attic(g: &mut Grid) {
    for u in 0..SIDE {
        for v in 0..SIDE {
            let on_ring = ring(u, v, 2);
            for rel in BELFRY..ATTIC {
                let k = rel - BELFRY;
                let mut p = if on_ring { Some(b(STONE_WHITE)) } else { None };
                if k == ATTIC - BELFRY - 1 {
                    p = Some(b(STONE_TRIM));
                }
                let c = if v == 0 || v == SIDE - 1 { u } else { v };
                if ring(u, v, 1) && (4..=7).contains(&c) && (2..=4).contains(&k) {
                    p = Some(b(GOLD_BLOCK));
                }
                if let Some(p) = p {
                    put(g, u, rel, v, p);
                }
            }
            put(g, u, ATTIC - 1, v, b(STONE_TRIM));
        }
    }
}

/// Tower centre and turn, for the parts drawn in the world grid.
struct Centre {
    cx: f64,
    cz: f64,
}

impl Centre {
    /// Offsets (u, v) of a cell centre in the tower frame.
    fn uv(&self, x: i32, z: i32) -> (f64, f64) {
        let (s, c) = TURN_DEG.to_radians().sin_cos();
        let (dx, dz) = (f64::from(x) + 0.5 - self.cx, f64::from(z) + 0.5 - self.cz);
        (c * dx + s * dz, -s * dx + c * dz)
    }
}

/// Half width (m) of the spire at height h above its base: a square pyramid.
fn spire_half(h: f64) -> f64 {
    5.9 * (1.0 - h / (f64::from(SPIRE_H) + 0.5)) + 0.45
}

/// Green copper pyramid: full blocks and bottom slabs on the half steps, shell 1.6 thick.
fn spire(g: &mut Grid, c: &Centre) {
    for z in 0..=2 * ANCH.1 {
        for x in 0..=2 * ANCH.0 {
            let (u, v) = c.uv(x, z);
            let n = u.abs().max(v.abs());
            for k in 0..SPIRE_H {
                let (h1, hm) = (
                    spire_half(f64::from(k) + 1.0),
                    spire_half(f64::from(k) + 0.5),
                );
                let inner = (h1 - 1.6).max(0.0);
                let y = GROUND_Y + ATTIC + k;
                if n > inner && n <= h1 {
                    g.set(x, y, z, b(COPPER));
                } else if n > inner && n <= hm {
                    g.set(x, y, z, Part::Slab(COPPER_SLAB, false));
                }
            }
        }
    }
}

/// Gilded angel on a ball at the apex: body, head, spread wings and a raised trumpet.
fn angel(g: &mut Grid, c: &Centre) {
    let (ix, iz) = (c.cx.floor() as i32, c.cz.floor() as i32);
    let y = |rel: i32| GROUND_Y + ATTIC + SPIRE_H + rel;
    g.set(ix, y(0), iz, b(GOLD_BLOCK));
    for rel in 1..=3 {
        g.set(ix, y(rel), iz, b(GOLD_BLOCK));
    }
    g.set(ix, y(4), iz, b(GOLD_BLOCK));
    // wings along the tower u axis
    let (s, co) = TURN_DEG.to_radians().sin_cos();
    for k in [-2_i32, -1, 1, 2] {
        let (wx, wz) = (
            (f64::from(k) * co).round() as i32,
            (f64::from(k) * s).round() as i32,
        );
        g.set(ix + wx, y(3), iz + wz, b(GOLD_BLOCK));
        if k.abs() == 2 {
            g.set(ix + wx, y(4), iz + wz, b(GOLD_BLOCK));
        }
    }
    g.set(ix, y(5), iz, b(GOLD_BLOCK));
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    shaft(&mut g);
    belfry(&mut g);
    attic(&mut g);
    let (mut world, anchor) = turn(
        &g,
        TURN_DEG,
        (f64::from(OX + SIDE / 2), f64::from(OZ + SIDE / 2)),
    );
    debug_assert_eq!(
        (anchor.0.round() as i32, anchor.1.round() as i32),
        ANCH,
        "anchor moved: update ANCH"
    );
    let c = Centre {
        cx: anchor.0,
        cz: anchor.1,
    };
    spire(&mut world, &c);
    angel(&mut world, &c);
    // The angel's wing tips touch the body only at a corner: bridge them.
    tie_small(&mut world, GROUND_Y, 8);
    finish(&world)
}
