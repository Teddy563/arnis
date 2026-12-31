//! Galata Tower (Istanbul, Q91274) at one block per metre, x east, y up, z south: the round
//! rubble-stone shaft (62.59 m with its cone, 16.45 m across at the base, walls 3.75 m thick) with
//! rows of small arched windows, the wider upper storey with its ring of arched restaurant windows,
//! the corbelled balcony with railing, the short lantern drum, the lead cone with its gilt finial.
//! The entrance lean-to is left out (it stands in a street). The tower is round, so it needs no turn.
//! Heights `h` below count from ground level.

use super::kit::*;
use std::f64::consts::PI;

/// Point on the ground the model anchor is pinned to.
pub const LAT: f64 = 41.025625;
pub const LON: f64 = 28.974220;
/// OSM elements the model replaces besides those tagged `wikidata=Q91274`.
pub const OSM_IDS: &[(&str, u64)] = &[];
/// Model XZ that lands on (`LAT`, `LON`): the middle of the shaft.
pub const ANCHOR_X: f64 = 12.5;
pub const ANCHOR_Z: f64 = 12.5;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 11.0;
pub const SUPPRESS_HALF_Z: f64 = 13.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 13;
pub const HEIGHT: i32 = 63;

/// Model cell of the tower's axis.
const C: i32 = 12;
/// Outer radius of the shaft at the foot and under the cornice (16.45 m across at the base).
const SHAFT_R0: f64 = 8.22;
const SHAFT_R1: f64 = 7.6;
/// Wall thickness of the shaft.
const WALL: f64 = 3.75;
/// Last layer of the shaft; the cornice follows, then the upper storey.
const SHAFT_TOP: i32 = 39;
const CORNICE_R: f64 = 8.4;
const UPPER_R: f64 = 7.5;
const UPPER_WALL: f64 = 2.3;
/// Balcony deck layer (about 51 m up) and its outer radius.
const DECK: i32 = 50;
const DECK_R: f64 = 9.5;
/// Lantern drum above the balcony.
const DRUM_TOP: i32 = 52;
const DRUM_R: f64 = 5.9;
const DRUM_WALL: f64 = 1.4;
/// Cone: first layer and the radius it starts with, then the loss per layer.
const CONE_BASE: i32 = 53;
const CONE_R: f64 = 6.6;
const CONE_STEP: f64 = 0.78;
const CONE_LAYERS: i32 = 8;
const TOP: i32 = 62;

const SHAFT_ROWS: [i32; 6] = [5, 11, 17, 23, 29, 35];
const FLOORS: [i32; 5] = [0, 8, 16, 24, 32];

/// Distance and offsets of a cell from the axis.
fn polar(x: i32, z: i32) -> (f64, f64, f64) {
    let (dx, dz) = ((x - C) as f64, (z - C) as f64);
    (dx.hypot(dz), dx, dz)
}

/// The cardinal direction a cell lies in from the axis.
fn outward(dx: f64, dz: f64) -> Dir {
    if dx.abs() >= dz.abs() {
        if dx > 0.0 {
            Dir::E
        } else {
            Dir::W
        }
    } else if dz > 0.0 {
        Dir::S
    } else {
        Dir::N
    }
}

/// How far a cell sits off the nearest of `n` evenly spaced radial lines (offset by `phase` steps).
fn off_line(dx: f64, dz: f64, n: i32, phase: f64) -> f64 {
    let step = 2.0 * PI / n as f64;
    let a = dz.atan2(dx) / step - phase;
    let delta = (a - a.round()) * step;
    dx.hypot(dz) * delta.sin().abs()
}

fn hash(x: i32, y: i32, z: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(73856093)
        ^ (y as u32).wrapping_mul(19349663)
        ^ (z as u32).wrapping_mul(83492791);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1e995);
    h ^ (h >> 15)
}

/// Warm tan-grey rubble in courses and large patches: a coarse cell (two layers high, about four
/// blocks around the shaft) picks the block, so the wall reads as laid stone, not as noise.
fn rubble(x: i32, y: i32, z: i32) -> Part {
    let (dx, dz) = ((x - C) as f64, (z - C) as f64);
    let sector = ((dz.atan2(dx) + PI) / (2.0 * PI) * 22.0) as i32;
    b(match hash(sector, y.div_euclid(2), 7) % 10 {
        0..=2 => DRIPSTONE_BLOCK,
        3..=6 => ANDESITE,
        7 | 8 => STONE,
        _ => TUFF,
    })
}

/// Pale dressed stone of the upper storey: plain light stone with a light course now and then.
fn dressed(_x: i32, y: i32, _z: i32) -> Part {
    b(if y % 4 == 0 {
        CALCITE
    } else {
        POLISHED_DIORITE
    })
}

fn at_y(h: i32) -> i32 {
    GROUND_Y + h
}

/// One layer of the hollow round wall, with its windows cut by `window`.
fn drum_layer(
    g: &mut Grid,
    h: i32,
    ro: f64,
    wall: f64,
    mat: fn(i32, i32, i32) -> Part,
    window: &dyn Fn(f64, f64, f64) -> Option<Part>,
) {
    let y = at_y(h);
    for x in 0..=2 * C {
        for z in 0..=2 * C {
            let (d, dx, dz) = polar(x, z);
            if d > ro || d <= ro - wall {
                continue;
            }
            let p = window(d, dx, dz).unwrap_or_else(|| mat(x, y, z));
            if !matches!(p, Part::Block(AIR)) {
                g.set(x, y, z, p);
            }
        }
    }
}

/// A flat disc of `part`, e.g. a floor or a roof slab.
fn disc(g: &mut Grid, h: i32, r: f64, part: Part) {
    for x in 0..=2 * C {
        for z in 0..=2 * C {
            if polar(x, z).0 <= r {
                g.set(x, at_y(h), z, part);
            }
        }
    }
}

fn shaft_radius(h: i32) -> f64 {
    SHAFT_R0 + (SHAFT_R1 - SHAFT_R0) * h as f64 / SHAFT_TOP as f64
}

/// Foundation: a solid stone disc below ground and a low stepped plinth ring.
fn foundation(g: &mut Grid) {
    for x in 0..=2 * C {
        for z in 0..=2 * C {
            let (d, _, _) = polar(x, z);
            if d <= SHAFT_R0 + 0.3 {
                g.set(x, 0, z, b(STONE_BRICKS));
            } else if d <= SHAFT_R0 + 0.6 {
                g.set(x, 0, z, Part::Slab(STONE_BRICK_SLAB, false));
            }
        }
    }
}

/// The rubble shaft: thick wall, floors inside, and rows of small arched windows.
fn shaft(g: &mut Grid) {
    for h in 0..=SHAFT_TOP {
        let ro = shaft_radius(h);
        let row = SHAFT_ROWS
            .iter()
            .find(|&&r| h >= r && h <= r + 2)
            .map(|&r| (r, h - r));
        let phase = row.map_or(0.0, |(r, _)| if (r / 6) % 2 == 0 { 0.0 } else { 0.5 });
        let window = move |d: f64, dx: f64, dz: f64| -> Option<Part> {
            let (_, k) = row?;
            if off_line(dx, dz, 8, phase) > 0.6 || d <= ro - 2.0 {
                return None;
            }
            match (k, d > ro - 1.0) {
                (0 | 1, true) => Some(b(AIR)),
                (0 | 1, false) => Some(b(TINTED_GLASS)),
                (_, true) => Some(hung(STONE_BRICK_STAIRS, outward(dx, dz).back())),
                _ => None,
            }
        };
        drum_layer(g, h, ro, WALL, rubble, &window);
        if FLOORS.contains(&h) {
            disc(g, h, ro - WALL + 0.5, b(SPRUCE_PLANKS));
        }
    }
    // Plain stone course lines at a third and two thirds, a slab ring proud of the wall.
    for h in [13, 27] {
        let ro = shaft_radius(h);
        for x in 0..=2 * C {
            for z in 0..=2 * C {
                let (d, _, _) = polar(x, z);
                if d > ro && d <= ro + 0.7 {
                    g.set(x, at_y(h), z, Part::Slab(STONE_BRICK_SLAB, true));
                }
            }
        }
    }
}

/// Cornice at the top of the shaft that carries the wider upper storey, and the storey's floor.
fn cornice(g: &mut Grid) {
    for x in 0..=2 * C {
        for z in 0..=2 * C {
            let (d, _, _) = polar(x, z);
            if d <= SHAFT_R1 {
                g.set(x, at_y(SHAFT_TOP + 1), z, b(SPRUCE_PLANKS));
            } else if d <= CORNICE_R - 0.2 {
                g.set(
                    x,
                    at_y(SHAFT_TOP + 1),
                    z,
                    Part::Slab(STONE_BRICK_SLAB, true),
                );
            }
            if d > SHAFT_R1 && d <= SHAFT_R1 + 0.8 {
                g.set(
                    x,
                    at_y(SHAFT_TOP),
                    z,
                    hung(STONE_BRICK_STAIRS, outward((x - C) as f64, (z - C) as f64)),
                );
            }
        }
    }
    // Solid cornice course: trim at the rim, dressed stone all the way across, so the storey above
    // rests face to face on it.
    for x in 0..=2 * C {
        for z in 0..=2 * C {
            let (d, _, _) = polar(x, z);
            if d <= SHAFT_R1 + 0.8 {
                g.set(x, at_y(SHAFT_TOP + 2), z, b(POLISHED_DIORITE));
            }
        }
    }
}

/// Upper storey with its ring of 16 arched windows, then the balcony corbels.
fn upper_storey(g: &mut Grid) {
    for h in SHAFT_TOP + 3..=DECK - 1 {
        let window = move |d: f64, dx: f64, dz: f64| -> Option<Part> {
            if !(44..=47).contains(&h) || off_line(dx, dz, 16, 0.5) > 0.62 || d <= UPPER_R - 2.0 {
                return None;
            }
            match (h, d > UPPER_R - 1.0) {
                (44..=46, true) => Some(b(AIR)),
                (44..=46, false) => Some(b(GLASS)),
                (_, true) => Some(hung(STONE_BRICK_STAIRS, outward(dx, dz).back())),
                _ => None,
            }
        };
        drum_layer(g, h, UPPER_R, UPPER_WALL, dressed, &window);
    }
    // Floors of the restaurant levels.
    for h in [SHAFT_TOP + 3, 46] {
        disc(g, h, UPPER_R - UPPER_WALL + 0.5, b(SPRUCE_PLANKS));
    }
    // Corbelled balcony: two widening rings of dressed stone under the deck.
    for (h, r) in [(DECK - 2, UPPER_R + 0.9), (DECK - 1, UPPER_R + 1.5)] {
        for x in 0..=2 * C {
            for z in 0..=2 * C {
                let (d, dx, dz) = polar(x, z);
                if d > UPPER_R && d <= r {
                    g.set(
                        x,
                        at_y(h),
                        z,
                        hung(STONE_BRICK_STAIRS, outward(dx, dz).back()),
                    );
                }
            }
        }
    }
}

/// Balcony deck with its low railing.
fn balcony(g: &mut Grid) {
    for x in 0..=2 * C {
        for z in 0..=2 * C {
            let (d, _, _) = polar(x, z);
            if d <= DECK_R {
                g.set(x, at_y(DECK), z, b(POLISHED_DIORITE));
            }
            if d > DECK_R - 0.6 && d <= DECK_R {
                g.set(x, at_y(DECK + 1), z, Part::Joined(DEEPSLATE_TILE_WALL));
            }
        }
    }
}

/// Short lantern drum standing inside the balcony railing, with eight open arches.
fn lantern_drum(g: &mut Grid) {
    for h in DECK + 1..=DRUM_TOP {
        let window = move |_d: f64, dx: f64, dz: f64| -> Option<Part> {
            if h == DECK + 1 || off_line(dx, dz, 8, 0.0) > 0.6 {
                return None;
            }
            Some(b(AIR))
        };
        drum_layer(g, h, DRUM_R, DRUM_WALL, dressed, &window);
    }
}

/// Lead cone: stacked discs of mid-grey stone, rim ring of bottom slabs (a profile of revolution),
/// then the gilt finial.
fn cone(g: &mut Grid) {
    let radius = |k: i32| {
        if k >= CONE_LAYERS {
            0.3
        } else {
            CONE_R - CONE_STEP * k as f64
        }
    };
    for k in 0..CONE_LAYERS {
        let (r, next) = (radius(k), radius(k + 1));
        let y = at_y(CONE_BASE + k);
        for x in 0..=2 * C {
            for z in 0..=2 * C {
                let (d, _, _) = polar(x, z);
                if d > r {
                    continue;
                }
                if d > next && d > 0.0 {
                    g.set(x, y, z, Part::Slab(ANDESITE_SLAB, false));
                } else {
                    g.set(x, y, z, b(ANDESITE));
                }
            }
        }
    }
    g.set(C, at_y(CONE_BASE + CONE_LAYERS), C, b(GOLD_BLOCK));
    g.set(C, at_y(TOP), C, b(LIGHTNING_ROD));
}

/// Small gabled entrance building against the south foot, with an arched door.
pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    foundation(&mut g);
    shaft(&mut g);
    cornice(&mut g);
    upper_storey(&mut g);
    balcony(&mut g);
    lantern_drum(&mut g);
    cone(&mut g);
    g.cells.retain(|_, p| !matches!(p, Part::Block(AIR)));
    finish(&g)
}
