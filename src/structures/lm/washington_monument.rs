//! The Washington Monument (Washington, D.C., Q178114) at one block per metre, x east, y up, z south.
//!
//! A hollow marble obelisk, 169 m tall: the shaft tapers from 16.8 m square at the base to 10.5 m at
//! 152 m (a one-block setback each time the odd block width loses a block per side: 17, 15, 13, 11 cells), and a
//! 17 m pyramidion with an aluminium tip crowns it. The lower ~46 m is a warmer marble than the upper shaft.
//! Only a small plinth stands around the shaft (the plaza and mound come from OSM); a ring of 50 flagpoles surrounds it; the entrance
//! is on the east face. Real figures: 169.29 m, 16.8 m base, 10.5 m at 152 m (Wikipedia / NPS).

use super::kit::*;

/// Point on the ground the model anchor is pinned to.
pub const LAT: f64 = 38.889_475_3;
pub const LON: f64 = -77.035_242_5;
/// OSM elements the model replaces besides those tagged `wikidata=Q178114`.
pub const OSM_IDS: &[(&str, u64)] = &[];
/// Model XZ that lands on (`LAT`, `LON`): the centre cell of the shaft.
pub const ANCHOR_X: f64 = C as f64 + 0.5;
pub const ANCHOR_Z: f64 = C as f64 + 0.5;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 2;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 12.0;
pub const SUPPRESS_HALF_Z: f64 = 12.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 43;
pub const HEIGHT: i32 = SHAFT_H + PYRAMID_H;

/// Centre cell of the shaft in both horizontal axes.
const C: i32 = 43;
/// Shaft height to where the pyramidion starts (500 ft), and the pyramidion height.
const SHAFT_H: i32 = 152;
const PYRAMID_H: i32 = 17;
/// Shaft width (m) at the base and at the top of the shaft.
const BASE_W: f64 = 16.8;
const TOP_W: f64 = 10.5;
/// Height of the visible marble colour change.
const COLOUR_CHANGE: i32 = 46;
/// Observation floor layer; the two rows of windows sit just above it.
const OBS_FLOOR: i32 = 146;
/// Ring of 50 flagpoles around the monument (radius in m), pole height and flag count.
const FLAG_RING_R: f64 = 40.0;
const FLAG_COUNT: i32 = 50;
const POLE_H: i32 = 8;
/// Poles that would stand on a mapped footway are left out.
const SKIP_POLES: [i32; 2] = [9, 41];
/// Half width (cells around the centre cell) of the shaft at height `h` above ground.
fn half_width(h: i32) -> i32 {
    let w = BASE_W - (BASE_W - TOP_W) * (f64::from(h) + 0.5) / f64::from(SHAFT_H);
    ((w - 1.0) / 2.0).round() as i32
}

/// Wall thickness of the hollow shaft: heavy at the base, thin at the top.
fn thickness(h: i32) -> i32 {
    match h {
        0..=49 => 3,
        _ => 2,
    }
}

/// Cheap repeatable noise for subtle block variation.
fn hash(x: i32, y: i32, z: i32) -> u32 {
    let mut n =
        (x.wrapping_mul(73856093) ^ y.wrapping_mul(19349663) ^ z.wrapping_mul(83492791)) as u32;
    n ^= n >> 13;
    n = n.wrapping_mul(0x5bd1e995);
    n ^ (n >> 15)
}

/// Marble of the shaft at a cell: warmer below the colour change, greyer above, with a diorite course at the join.
fn marble(x: i32, h: i32, z: i32) -> Part {
    let r = hash(x, h, z) % 100;
    if h == 0 || h == COLOUR_CHANGE {
        return b(POLISHED_DIORITE);
    }
    if h < COLOUR_CHANGE {
        b(if r < 22 { QUARTZ_BLOCK } else { SMOOTH_QUARTZ })
    } else {
        b(if r < 18 { SMOOTH_QUARTZ } else { CALCITE })
    }
}

fn ring_dist(dx: i32, dz: i32) -> i32 {
    dx.abs().max(dz.abs())
}

/// The hollow shaft: walls, a stair bevel where the width steps in, ground and observation floors, windows, door.
fn shaft(g: &mut Grid) {
    for h in 0..SHAFT_H {
        let hw = half_width(h);
        let inner = hw - thickness(h);
        for dx in -hw..=hw {
            for dz in -hw..=hw {
                let d = ring_dist(dx, dz);
                let (x, y, z) = (C + dx, GROUND_Y + h, C + dz);
                if d <= inner {
                    if h == 0 || h == OBS_FLOOR {
                        g.set(x, y, z, b(SMOOTH_STONE));
                    }
                    continue;
                }
                g.set(x, y, z, marble(x, h, z));
            }
        }
    }
    windows(g);
    entrance(g);
}

/// Two small observation windows per face just below the pyramidion.
fn windows(g: &mut Grid) {
    let hw = half_width(OBS_FLOOR + 1);
    for h in [OBS_FLOOR + 2, OBS_FLOOR + 3] {
        let y = GROUND_Y + h;
        for o in [-3, 3] {
            g.set(C + o, y, C - hw, b(TINTED_GLASS));
            g.set(C + o, y, C + hw, b(TINTED_GLASS));
            g.set(C - hw, y, C + o, b(TINTED_GLASS));
            g.set(C + hw, y, C + o, b(TINTED_GLASS));
        }
    }
}

/// Doorway through the east wall, framed in polished diorite.
fn entrance(g: &mut Grid) {
    let hw = half_width(0);
    for x in (C + hw - 3)..=(C + hw) {
        for dz in -1..=1 {
            for h in 1..=3 {
                g.clear(x, GROUND_Y + h, C + dz);
            }
            g.set(x, GROUND_Y + 4, C + dz, b(POLISHED_DIORITE));
        }
        for h in 1..=3 {
            g.set(x, GROUND_Y + h, C - 2, b(POLISHED_DIORITE));
            g.set(x, GROUND_Y + h, C + 2, b(POLISHED_DIORITE));
        }
    }
}

/// Solid pyramidion in smooth quartz: bevelled tiers narrowing to an aluminium tip.
fn pyramidion(g: &mut Grid) {
    let tier = |k: i32| (f64::from(PYRAMID_H - k) * 5.0 / f64::from(PYRAMID_H)).round() as i32;
    for k in 0..PYRAMID_H {
        let (hw, y) = (tier(k), GROUND_Y + SHAFT_H + k);
        for dx in -hw..=hw {
            for dz in -hw..=hw {
                let (x, z) = (C + dx, C + dz);
                if k == PYRAMID_H - 1 {
                    g.set(x, y, z, b(IRON_BLOCK));
                } else {
                    g.set(x, y, z, b(SMOOTH_QUARTZ));
                }
            }
        }
    }
}

/// Foundation under the base and a ring of steps up to the shaft.
fn foundation(g: &mut Grid) {
    let r = half_width(0) + 1;
    g.fill(
        (C - r, C + r),
        (0, GROUND_Y - 1),
        (C - r, C + r),
        b(STONE_BRICKS),
    );
    for dx in -r..=r {
        for dz in -r..=r {
            if ring_dist(dx, dz) == r {
                let dir = if dx.abs() >= dz.abs() {
                    if dx > 0 {
                        Dir::W
                    } else {
                        Dir::E
                    }
                } else if dz > 0 {
                    Dir::N
                } else {
                    Dir::S
                };
                g.set(C + dx, GROUND_Y, C + dz, stair(SMOOTH_QUARTZ_STAIRS, dir));
            }
        }
    }
}

/// Ring of 50 flagpoles (48 where a footway crosses) standing on the ground, each with a blue and a white flag block streaming outward.
fn flagpoles(g: &mut Grid) {
    for i in (0..FLAG_COUNT).filter(|i| !SKIP_POLES.contains(i)) {
        let a = f64::from(i) / f64::from(FLAG_COUNT) * std::f64::consts::TAU;
        let (x, z) = (
            C + (FLAG_RING_R * a.cos()).round() as i32,
            C + (FLAG_RING_R * a.sin()).round() as i32,
        );
        for h in 0..POLE_H {
            g.set(x, GROUND_Y + h, z, b(END_ROD));
        }
        let out = if a.cos().abs() >= a.sin().abs() {
            (a.cos().signum() as i32, 0)
        } else {
            (0, a.sin().signum() as i32)
        };
        g.set(x + out.0, GROUND_Y + POLE_H - 1, z + out.1, b(BLUE_WOOL));
        g.set(
            x + 2 * out.0,
            GROUND_Y + POLE_H - 1,
            z + 2 * out.1,
            b(WHITE_WOOL),
        );
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    foundation(&mut g);
    shaft(&mut g);
    pyramidion(&mut g);
    flagpoles(&mut g);
    finish(&g)
}
