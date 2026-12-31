//! Carol I Mosque (Marea Moschee), Constanta (Q1044149) at one block per metre, x east, y up, z south.
//!
//! 1910-13, after the Konya Grand Mosque: a square prayer hall (14 m inside) under a concrete dome, a
//! narthex end with the stone portal, and a Moorish minaret of 47 m with one gallery. The mapped outline
//! (OSM way 272825919) is 17.4 x 28.7 m. Its long walls run at 49.8 degrees east toward south, which is the
//! qibla, so the mihrab end is south-east and the entrance with the minaret is north-west.
//!
//! The model is built square (long axis +x, entrance at -x, mihrab at +x) and turned by `kit::turn`.
//! Dome, drum and minaret are radial and drawn straight into the world grid afterwards.
//! Colours (est., photos not confirmed by the sources): cream stone walls with brick-red courses
//! every third layer, quartz trim, light grey concrete dome and minaret cap.

use super::kit::*;

/// Point on the ground the model anchor is pinned to (outline centre).
pub const LAT: f64 = 44.17334715;
pub const LON: f64 = 28.6597441;
/// OSM elements the model replaces besides those tagged `wikidata=Q1044149`.
pub const OSM_IDS: &[(&str, u64)] = &[];
/// Model XZ that lands on (`LAT`, `LON`): where `turn` puts `PIVOT` (checked in `build`).
pub const ANCHOR_X: f64 = 17.0;
pub const ANCHOR_Z: f64 = 18.0;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 2;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 16.0;
pub const SUPPRESS_HALF_Z: f64 = 12.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 22;
pub const HEIGHT: i32 = 47;

/// Clockwise turn (east toward south) of the square model onto the mapped outline.
const TURN_DEG: f64 = 49.8;
/// Outline centre in the square frame (cells u 0..28 along the long axis, v 0..16 across).
const PIVOT: (f64, f64) = (14.5, 8.5);
const ANCH: (f64, f64) = (ANCHOR_X, ANCHOR_Z);

/// Hall: u 12..28 (17 square, 14 m inside). Narthex: u 0..11.
const HALL_U0: i32 = 12;
const U_END: i32 = 28;
const V_END: i32 = 16;
const PORCH_U1: i32 = HALL_U0 - 1;
/// Layers: stone plinth 0..2, walls from 3, hall cornice and roof deck, porch cornice, parapet.
const WALL0: i32 = 3;
const HALL_TOP: i32 = 14;
const PORCH_TOP: i32 = 10;
const DRUM0: i32 = 17;
const DRUM_H: i32 = 5;
const DOME0: i32 = DRUM0 + DRUM_H + 1;
/// Gallery deck layer of the minaret.
const GAL: i32 = 36;

const CREAM: Block = SMOOTH_SANDSTONE;
const BAND: Block = BRICK;
const QUARTZ: Block = SMOOTH_QUARTZ;
const GREY: Block = SMOOTH_STONE;

/// Cream stone with a brick-red course every third layer (6, 9, 12, ...), regular, no dither.
fn wall(y: i32) -> Block {
    if y >= 6 && y % 3 == 0 {
        BAND
    } else {
        CREAM
    }
}

/// A wall run around a box's outline cells over layers `y0..=y1`, banded.
fn shell(g: &mut Grid, u: (i32, i32), v: (i32, i32), y0: i32, y1: i32) {
    for y in y0..=y1 {
        for x in u.0..=u.1 {
            for z in v.0..=v.1 {
                if x == u.0 || x == u.1 || z == v.0 || z == v.1 {
                    g.set(x, y, z, b(wall(y)));
                }
            }
        }
    }
}

/// Cornice (quartz block on the outline cells), stone roof deck inside, quartz slab parapet on top.
fn crown(g: &mut Grid, u: (i32, i32), v: (i32, i32), y: i32, parapet: bool) {
    for x in u.0..=u.1 {
        for z in v.0..=v.1 {
            let edge = x == u.0 || x == u.1 || z == v.0 || z == v.1;
            g.set(x, y, z, b(if edge { QUARTZ } else { GREY }));
            if edge && parapet {
                g.set(x, y + 1, z, Part::Slab(SMOOTH_QUARTZ_SLAB, false));
            }
        }
    }
}

/// A wide dark window recess, flush with the wall, no jambs: cells `i0..=i1` along the wall over layers
/// `y0..=y1`, plus a head row one cell narrower on each side. `at(i)` is the wall cell at offset `i`.
fn recess(g: &mut Grid, at: impl Fn(i32) -> (i32, i32), i0: i32, i1: i32, y0: i32, y1: i32) {
    for i in i0..=i1 {
        let (x, z) = at(i);
        for y in y0..=y1 {
            g.set(x, y, z, b(TINTED_GLASS));
        }
        if i > i0 && i < i1 {
            g.set(x, y1 + 1, z, b(TINTED_GLASS));
        }
    }
}

fn plinth(g: &mut Grid) {
    g.fill((0, U_END), (0, 2), (0, V_END), b(STONE_BRICKS));
}

fn hall(g: &mut Grid) {
    let (u, v) = ((HALL_U0, U_END), (0, V_END));
    shell(g, u, v, WALL0, HALL_TOP - 1);
    crown(g, u, v, HALL_TOP, true);
    // Cream square base under the drum, two layers above the cornice.
    g.fill((13, 27), (HALL_TOP + 1, HALL_TOP + 2), (1, 15), b(CREAM));
    // Two 5-wide recesses per long wall, two on the mihrab wall, two over the narthex roof.
    for &(a, c) in &[(14, 18), (22, 26)] {
        recess(g, |i| (i, 0), a, c, 5, 10);
        recess(g, |i| (i, V_END), a, c, 5, 10);
    }
    for &(a, c) in &[(2, 6), (10, 14)] {
        recess(g, |i| (U_END, i), a, c, 5, 10);
        recess(g, |i| (HALL_U0, i), a, c, PORCH_TOP + 2, HALL_TOP - 1);
    }
}

fn porch(g: &mut Grid) {
    let (u, v) = ((0, PORCH_U1), (0, V_END));
    shell(g, u, v, WALL0, PORCH_TOP - 1);
    crown(g, u, v, PORCH_TOP, true);
    // Side bays; the minaret stands in front of the north-east wall's first two.
    for &(a, c) in &[(1, 4), (7, 10)] {
        recess(g, |i| (i, V_END), a, c, 5, 7);
    }
    recess(g, |i| (i, 0), 7, 10, 5, 7);
    // Attic over the portal.
    g.fill((0, 1), (PORCH_TOP + 1, PORCH_TOP + 2), (6, 12), b(CREAM));
    g.fill((0, 1), (PORCH_TOP + 3, PORCH_TOP + 3), (6, 12), b(QUARTZ));
    g.fill(
        (0, 1),
        (PORCH_TOP + 4, PORCH_TOP + 4),
        (7, 11),
        Part::Slab(SMOOTH_QUARTZ_SLAB, false),
    );
    // Portal: 5 wide pointed opening in the front wall, black door behind, quartz frame around it.
    let open = |y: i32, z: i32| match y {
        3..=5 => (7..=11).contains(&z),
        6 => (8..=10).contains(&z),
        7 => z == 9,
        _ => false,
    };
    for y in 2..=9 {
        for z in 5..=13 {
            let near = (-1..=1).any(|dy| (-1..=1).any(|dz| open(y + dy, z + dz)));
            if open(y, z) {
                g.clear(0, y, z);
                g.set(1, y, z, b(POLISHED_BLACKSTONE));
            } else if near && y >= WALL0 {
                g.set(0, y, z, b(QUARTZ));
            }
        }
    }
    for z in 6..=12 {
        g.set(0, 2, z, b(QUARTZ));
    }
}

/// Square-frame cell (u, v) as a world coordinate on the turned grid.
fn world(u: f64, v: f64) -> (f64, f64) {
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    let (a, d) = (u - PIVOT.0, v - PIVOT.1);
    (c * a - s * d + ANCH.0, s * a + c * d + ANCH.1)
}

/// Snaps a world point to the centre of its cell so round parts come out symmetric.
fn snap((x, z): (f64, f64)) -> (f64, f64) {
    (x.floor() + 0.5, z.floor() + 0.5)
}

/// Distance of a cell's centre from `(cx, cz)`.
fn dist(x: i32, z: i32, cx: f64, cz: f64) -> f64 {
    f64::hypot(f64::from(x) + 0.5 - cx, f64::from(z) + 0.5 - cz)
}

/// Cells of the box around the centre with their distance, for round parts.
fn disc(cx: f64, cz: f64, r: f64) -> Vec<(i32, i32, f64)> {
    let n = r.ceil() as i32 + 1;
    let (x0, z0) = (cx.floor() as i32, cz.floor() as i32);
    let mut out = Vec::new();
    for x in x0 - n..=x0 + n {
        for z in z0 - n..=z0 + n {
            let d = dist(x, z, cx, cz);
            if d <= r {
                out.push((x, z, d));
            }
        }
    }
    out
}

/// Drum with eight tinted windows, a quartz cornice and the dome as a profile of revolution: full blocks
/// plus a smooth-stone slab on the odd half steps, height from the ring radius. Finial with a gold crescent.
fn dome(g: &mut Grid, cx: f64, cz: f64) {
    const R: f64 = 6.5;
    for (x, z, d) in disc(cx, cz, R) {
        let ang = (f64::from(z) + 0.5 - cz).atan2(f64::from(x) + 0.5 - cx) - TURN_DEG.to_radians();
        let k = (ang / std::f64::consts::FRAC_PI_4).rem_euclid(1.0);
        let window = d > R - 1.0 && (k < 0.2 || k > 0.8);
        for y in DRUM0..DOME0 - 1 {
            let glass = window && y > DRUM0 && y < DRUM0 + DRUM_H - 1;
            let blk = if glass {
                TINTED_GLASS
            } else if y == DRUM0 + DRUM_H - 1 {
                BAND
            } else {
                CREAM
            };
            g.set(x, y, z, b(blk));
        }
    }
    for (x, z, _) in disc(cx, cz, R + 0.4) {
        g.set(x, DOME0 - 1, z, b(QUARTZ));
    }
    for (x, z, d) in disc(cx, cz, R - 0.1) {
        // Height from the ring (whole-cell radius), so each ring is one clean terrace.
        let ring = d.round();
        let half = (2.0 * (R * R - ring * ring).sqrt()).round() as i32;
        for y in DOME0..DOME0 + half / 2 {
            g.set(x, y, z, b(GREY));
        }
        if half % 2 == 1 {
            g.set(x, DOME0 + half / 2, z, Part::Slab(SMOOTH_STONE_SLAB, false));
        }
    }
    // Finial: 1 wide, 3 m, gold crescent on top.
    let (lx, lz) = (cx.floor() as i32, cz.floor() as i32);
    let top = DOME0 + R as i32 + 1;
    g.set(lx, top, lz, b(GREY));
    g.set(lx, top + 1, lz, b(IRON_BARS));
    g.set(lx, top + 2, lz, b(GOLD_BLOCK));
}

/// Octagonal base, round shaft in two stages, gallery with rail, short upper shaft and conical cap.
fn minaret(g: &mut Grid, cx: f64, cz: f64) {
    // Octagon, seven across, on the world grid.
    for (x, z, _) in disc(cx, cz, 5.0) {
        let (dx, dz) = (
            (f64::from(x) + 0.5 - cx).abs(),
            (f64::from(z) + 0.5 - cz).abs(),
        );
        if dx <= 3.1 && dz <= 3.1 && dx + dz <= 4.1 {
            for y in WALL0..=13 {
                g.set(x, y, z, b(wall(y)));
            }
            g.set(x, 14, z, b(QUARTZ));
        }
    }
    for y in 15..=GAL {
        let r = if y <= 26 { 2.3 } else { 1.6 };
        for (x, z, d) in disc(cx, cz, 2.4) {
            if d <= r {
                g.set(x, y, z, b(wall(y)));
            }
        }
    }
    for (x, z, d) in disc(cx, cz, 2.4) {
        g.set(x, 27, z, b(QUARTZ)); // collar where the shaft narrows
        if d <= 1.6 {
            g.set(x, GAL, z, b(QUARTZ));
        }
    }
    // Gallery: corbel, deck, rail.
    for (x, z, d) in disc(cx, cz, 3.2) {
        if d <= 2.7 {
            g.set(x, GAL, z, b(QUARTZ));
        }
        g.set(x, GAL + 1, z, b(QUARTZ));
        if d > 2.4 {
            g.set(x, GAL + 2, z, Part::Slab(SMOOTH_QUARTZ_SLAB, false));
        }
    }
    for (x, z, d) in disc(cx, cz, 1.6) {
        for y in GAL + 2..=GAL + 5 {
            let (dx, dz) = (x as f64 + 0.5 - cx, z as f64 + 0.5 - cz);
            let face = (dx.abs() < 0.1) != (dz.abs() < 0.1);
            g.set(
                x,
                y,
                z,
                b(if face && (GAL + 3..=GAL + 4).contains(&y) && d > 0.5 {
                    TINTED_GLASS
                } else {
                    CREAM
                }),
            );
        }
    }
    // Smooth cone of revolution: radius 2.4 m falling linearly to the tip over 5 layers, then a 1-wide
    // finial with a gold crescent.
    for k in 0..5 {
        let r = 2.4 - 0.48 * f64::from(k);
        for (x, z, _) in disc(cx, cz, r) {
            g.set(x, GAL + 6 + k, z, b(GREY));
        }
    }
    let (fx, fz) = (cx.floor() as i32, cz.floor() as i32);
    g.set(fx, GAL + 11, fz, b(IRON_BARS));
    g.set(fx, GAL + 12, fz, b(GOLD_BLOCK));
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    plinth(&mut g);
    hall(&mut g);
    porch(&mut g);
    let (mut t, anchor) = turn(&g, TURN_DEG, PIVOT);
    debug_assert!((anchor.0 - ANCHOR_X).abs() < 1e-6 && (anchor.1 - ANCHOR_Z).abs() < 1e-6);
    let _ = anchor;
    let (dx, dz) = snap(world(20.5, 8.5));
    dome(&mut t, dx, dz);
    let (mx, mz) = snap(world(3.5, 3.5));
    minaret(&mut t, mx, mz);
    finish(&t)
}
