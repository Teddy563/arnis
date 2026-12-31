//! Turnul Sfatului, the Council Tower of Sibiu (Wikidata Q30675330, OSM way 40253784), at one block per
//! metre, x east, y up, z south. A 13th-century gate tower of the second town wall between Piata Mare and
//! Piata Mica, raised to seven storeys after the collapse of 1585, given its bulb roof in 1824-26.
//!
//! Plan (m): the OSM outline is 8.4 x 15.4 m with the long wall running 29.6 degrees from east toward south.
//! The model has a 9 x 9 m shaft plus full-width setbacks of 1 m steps at each end (three steps, 15 x 9 m
//! overall), and the 3 m wide vaulted passage that is open through both ends along the long axis.
//! Height: 45 m (est.). No authoritative figure in metres exists: ro.wikipedia, en.wikipedia, the city heritage
//! page (patrimoniu.sibiu.ro/fortificatii/turn/60), the city tourism page (turism.sibiu.ro/ro/fortificatie/
//! turnul-sfatului) and Wikidata (no P2048) are all silent. 73 m is the Evangelical Cathedral tower (73.34 m),
//! copied onto this tower by travel sites; 54 m has no traceable source. Estimate: 7 storeys and 141 steps to
//! the top floor (~0.2 m each) put that floor at ~28-30 m, plus a ~4 m top storey and the 1824-26 copper roof
//! (~10-12 m), so 42-47 m; 45 m is kept and marked est. The OSM generator column is 28 m high.
//! Look (Commons photos): white plastered shaft with pale string courses at the floor lines, narrow dark
//! slits, four teal copper clock dials with gold quarter marks high on the shaft, a top storey with paired
//! windows under a thin dark eave, a dark ogee bulb roof (1824-26) with ball and one mast, flanked by four
//! 2 x 2 corner pinnacles with dark pointed caps (turism.sibiu.ro), and plaster-ledged setbacks at the ends.
//! The bulb and the four pinnacles are drawn after the turn, straight into the world grid, so they stay round.

use super::kit::*;

/// Point on the ground the model anchor is pinned to: centroid of the OSM outline.
pub const LAT: f64 = 45.7976083;
pub const LON: f64 = 24.1521289;
/// OSM elements the model replaces besides those tagged `wikidata=Q30675330`.
pub const OSM_IDS: &[(&str, u64)] = &[("way", 40253784)];
/// Model XZ (cell of the shaft centre) that lands on (`LAT`, `LON`); `build` checks it.
pub const ANCHOR_X: f64 = ANCH.0 as f64;
pub const ANCHOR_Z: f64 = ANCH.1 as f64;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 0;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 9.0;
pub const SUPPRESS_HALF_Z: f64 = 9.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 10;
pub const HEIGHT: i32 = 45;

/// World cell of the shaft centre after the turn (checked in `build`).
const ANCH: (i32, i32) = (10, 9);
/// Clockwise turn (degrees, east toward south) of the square model onto the real bearing.
const TURN_DEG: f64 = 29.6;

/// Square frame: u along the passage (Piata Mica at 0, Piata Mare at 14), v across it (north 0, south 8).
const LEN: i32 = 14;
const WID: i32 = 8;
/// Shaft columns u 3..=11; the shaft centre cell.
const SHAFT: (i32, i32) = (3, 11);
const CENTRE: (i32, i32) = (7, 4);
/// Last shaft layer; the eave deck follows, then the bulb.
const SHAFT_TOP: i32 = 32;
/// String courses (floor lines).
const BANDS: [i32; 4] = [8, 14, 20, 26];

const WALL: Block = SMOOTH_QUARTZ;
const BAND: Block = CUT_SANDSTONE;
const DARK: Block = POLISHED_DEEPSLATE;
const ROOF: Block = DEEPSLATE_TILES;

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    shaft(&mut g);
    buttresses(&mut g);
    passage(&mut g);
    openings(&mut g);
    dials(&mut g);
    eave(&mut g);
    let pivot = pivot();
    let (mut world, anchor) = turn(&g, TURN_DEG, pivot);
    let at = (anchor.0.round() as i32, anchor.1.round() as i32);
    debug_assert_eq!(at, ANCH, "shaft centre cell moved: update ANCH, got {at:?}");
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    let corner = |u: f64, v: f64| -> (f64, f64) {
        let (a, d) = (u - pivot.0, v - pivot.1);
        (anchor.0 + c * a - s * d, anchor.1 + s * a + c * d)
    };
    turrets(&mut world, &corner);
    bulb(&mut world, at);
    world.cells.retain(|_, p| !matches!(p, Part::Block(AIR)));
    finish(&world)
}

/// Pivot of the turn, picked so the shaft centre lands on a cell centre (as the Ateneul model does).
fn pivot() -> (f64, f64) {
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    let (hx, hz) = (f64::from(CENTRE.0) + 0.5, f64::from(CENTRE.1) + 0.5);
    (hx - (c * 0.5 + s * 0.5), hz - (-s * 0.5 + c * 0.5))
}

fn on_shaft_skin(u: i32, v: i32) -> bool {
    u == SHAFT.0 || u == SHAFT.1 || v == 0 || v == WID
}

/// The 9 x 9 plastered shaft with plinth, string courses at the floor lines and its top deck.
fn shaft(g: &mut Grid) {
    g.fill((SHAFT.0, SHAFT.1), (0, SHAFT_TOP), (0, WID), b(WALL));
    for u in SHAFT.0..=SHAFT.1 {
        for v in 0..=WID {
            if !on_shaft_skin(u, v) {
                continue;
            }
            g.set(u, 0, v, b(SMOOTH_STONE));
            for y in BANDS {
                g.set(u, y, v, b(BAND));
            }
        }
    }
    g.fill(
        (SHAFT.0, SHAFT.1),
        (SHAFT_TOP + 1, SHAFT_TOP + 1),
        (0, WID),
        b(ROOF),
    );
}

/// Setbacks on both ends: three full-width steps (the whole tower face), each with a smooth plaster ledge.
fn buttresses(g: &mut Grid) {
    for end in [false, true] {
        let m = |u: i32| if end { LEN - u } else { u };
        // (outer u of the tier, top layer)
        for (u, top) in [(0, 8), (1, 14), (2, 20)] {
            g.fill(
                (m(u).min(m(2)), m(u).max(m(2))),
                (0, top),
                (0, WID),
                b(WALL),
            );
            for v in 0..=WID {
                g.set(m(u), 0, v, b(SMOOTH_STONE));
                g.set(m(u), top + 1, v, Part::Slab(SMOOTH_QUARTZ_SLAB, false));
            }
            for uu in u..=2 {
                for v in [0, WID] {
                    g.set(m(uu), 0, v, b(SMOOTH_STONE));
                }
            }
        }
        // The relief lions of the late 16th century sit on the southern face.
        for y in [4, 5] {
            g.set(m(0), y, 7, b(ANDESITE));
        }
    }
}

/// The vaulted passage between the squares: 3 m wide, 4 m high, open through both ends.
fn passage(g: &mut Grid) {
    for u in 0..=LEN {
        for y in 0..=3 {
            for v in 3..=5 {
                g.clear(u, y, v);
            }
        }
        g.set(u, 3, 3, hung(SMOOTH_SANDSTONE_STAIRS, Dir::N));
        g.set(u, 3, 5, hung(SMOOTH_SANDSTONE_STAIRS, Dir::S));
    }
}

/// Dark window recesses on the four faces: narrow slits, and the paired windows of the top storey.
fn openings(g: &mut Grid) {
    for y in [10, 16] {
        for (u, v) in [
            (CENTRE.0, 0),
            (CENTRE.0, WID),
            (SHAFT.0, CENTRE.1),
            (SHAFT.1, CENTRE.1),
        ] {
            for dy in 0..2 {
                for w in 0..2 {
                    if v == 0 || v == WID {
                        g.set(u - w, y + dy, v, b(DARK));
                    } else {
                        g.set(u, y + dy, v - w, b(DARK));
                    }
                }
            }
        }
    }
    for y in 28..=30 {
        for u in [4, 5, 9, 10] {
            g.set(u, y, 0, b(DARK));
            g.set(u, y, WID, b(DARK));
        }
        for v in [1, 2, 6, 7] {
            g.set(SHAFT.0, y, v, b(DARK));
            g.set(SHAFT.1, y, v, b(DARK));
        }
    }
}

/// Four round dials of 5 m, teal copper with gold quarter marks and black hands, flat on the walls.
fn dials(g: &mut Grid) {
    let cy = 23;
    let dial = |g: &mut Grid, cell: &dyn Fn(i32) -> (i32, i32)| {
        for dy in -2..=2i32 {
            for da in -2..=2i32 {
                let d = f64::from(da * da + dy * dy).sqrt();
                if d > 2.3 {
                    continue;
                }
                let hand =
                    (da == 0 && (-1..=0).contains(&dy)) || (dy == 0 && (0..=1).contains(&da));
                let mark = d > 1.9 && (da == 0 || dy == 0);
                let blk = if hand {
                    BLACK_CONCRETE
                } else if mark {
                    GOLD_BLOCK
                } else {
                    WAXED_OXIDIZED_COPPER
                };
                let (u, v) = cell(da);
                g.set(u, cy - dy, v, b(blk));
            }
        }
    };
    dial(g, &|a| (CENTRE.0 + a, 0));
    dial(g, &|a| (CENTRE.0 + a, WID));
    dial(g, &|a| (SHAFT.0, CENTRE.1 + a));
    dial(g, &|a| (SHAFT.1, CENTRE.1 + a));
}

/// Thin dark overhanging eave of the sheet-metal roof, one block out around the deck.
fn eave(g: &mut Grid) {
    for u in SHAFT.0 - 1..=SHAFT.1 + 1 {
        for v in -1..=WID + 1 {
            if g.get(u, SHAFT_TOP + 1, v).is_none() {
                g.set(u, SHAFT_TOP + 1, v, Part::Slab(DEEPSLATE_TILE_SLAB, false));
            }
        }
    }
}

/// Four corner pinnacles on the eave corners: 2 x 2 white shafts, 3 m high, with dark pointed caps.
/// `corner` gives the world position of a square-frame point (cell edges, not centres).
fn turrets(world: &mut Grid, corner: &dyn Fn(f64, f64) -> (f64, f64)) {
    for (u, v) in [
        (f64::from(SHAFT.0), 0.0),
        (f64::from(SHAFT.1 + 1), 0.0),
        (f64::from(SHAFT.0), f64::from(WID + 1)),
        (f64::from(SHAFT.1 + 1), f64::from(WID + 1)),
    ] {
        let (cx, cz) = corner(u, v);
        let (x, z) = (cx.round() as i32 - 1, cz.round() as i32 - 1);
        let y = SHAFT_TOP + 2;
        world.fill((x, x + 1), (y, y + 2), (z, z + 1), b(WALL));
        world.fill((x, x + 1), (y + 3, y + 3), (z, z + 1), b(ROOF));
        for (dx, dz) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            world.set(
                x + dx,
                y + 4,
                z + dz,
                Part::Slab(DEEPSLATE_TILE_SLAB, false),
            );
        }
    }
}

/// Radius (m) of the bulb at height `h` m above the eave deck: a small flare to the widest point, then
/// a steeper ogee drawing in to a narrow neck.
fn bulb_radius(h: f64) -> f64 {
    const PEAK_H: f64 = 1.6;
    const NECK_H: f64 = 6.6;
    if h <= PEAK_H {
        3.8 + 0.5 * (std::f64::consts::FRAC_PI_2 * h / PEAK_H).sin()
    } else {
        let t = ((h - PEAK_H) / (NECK_H - PEAK_H)).min(1.0);
        0.7 + 3.6 * (std::f64::consts::FRAC_PI_2 * t).cos().powf(1.5)
    }
}

/// Bulb (onion) roof, a profile of revolution in full blocks (one disc per layer), then a neck, a gold
/// ball and one thin mast.
fn bulb(world: &mut Grid, at: (i32, i32)) {
    let base = SHAFT_TOP + 2;
    let layers = 7;
    for k in 0..layers {
        let y = base + k;
        let r = bulb_radius(f64::from(k) + 0.5);
        let reach = r.ceil() as i32 + 1;
        for dz in -reach..=reach {
            for dx in -reach..=reach {
                if f64::from(dx).hypot(f64::from(dz)) <= r {
                    world.set(at.0 + dx, y, at.1 + dz, b(ROOF));
                }
            }
        }
    }
    let top = base + layers;
    world.set(at.0, top, at.1, b(ROOF));
    world.set(at.0, top + 1, at.1, b(GOLD_BLOCK));
    for y in top + 2..=top + 3 {
        world.set(at.0, y, at.1, b(IRON_BARS));
    }
}
