//! Podul Minciunilor (Bridge of Lies) (Sibiu, Q12738249) at one block per metre, x east, y up, z south.
//!
//! The 1859-60 cast-iron footbridge, the first in Romania, joins Piata Mica and Piata Huet over Str. Ocnei:
//! a shallow cast-iron arch on four ribs (Friedrichshutte components) between two stone abutments, with
//! a neo-Gothic cast-iron parapet. The street passes UNDER the span and stays open.
//! Sources: en.wikipedia.org/wiki/Bridge_of_Lies (length 10.4 m, width 6 m, four cast-iron arches), OSM way
//! 898073994 (man_made=bridge, 11.7 x 6.3 m outline) and way 30679830 (the bridge=yes footway, bearing ~128 deg).
//! Cast-iron fascia girders, a smooth solid soffit and a continuous neo-Gothic railing carry the look.
//! Built square (span along +x, street along z), then turned onto the footway's bearing with `kit::turn`.

use super::kit::*;

/// Point on the ground the model anchor is pinned to (centroid of OSM way 898073994).
pub const LAT: f64 = 45.798324;
pub const LON: f64 = 24.1508058;
/// OSM elements the model replaces besides those tagged `wikidata=Q12738249`: the bridge=yes footway.
pub const OSM_IDS: &[(&str, u64)] = &[("way", 30_679_830)];
/// Model XZ that lands on (`LAT`, `LON`).
pub const ANCHOR_X: f64 = 7.0;
pub const ANCHOR_Z: f64 = 7.0;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 0;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 7.0;
pub const SUPPRESS_HALF_Z: f64 = 7.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 8;
pub const HEIGHT: i32 = 9;

/// Span length along the walkway (x) and deck width along the street (z), in metres.
const LEN: i32 = 12;
const WID: i32 = 6;
/// Bearing of the walkway axis, degrees clockwise from east (OSM outline 125.2, footway 128; fpcheck axis 123.5).
const BEARING: f64 = 124.0;
/// Stone abutment depth at each end, so the opening under the arch is `LEN - 2 * ABUT` = 8 m.
const ABUT: i32 = 2;
/// Deck surface layer; the street opening under the soffit is 3 m clear (y 1-3), the soffit starts at y 4.
const DECK_Y: i32 = 6;
/// Cast-iron ribs (z cells), shown as a second tone on the soffit.
const RIBS: [i32; 4] = [0, 2, 3, 5];

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    abutments(&mut g);
    girders(&mut g);
    deck(&mut g);
    railing(&mut g);
    let pivot = (f64::from(LEN) / 2.0, f64::from(WID) / 2.0);
    let (mut g, _anchor) = turn(&g, BEARING, pivot);
    close_rail_gaps(&mut g);
    finish(&g)
}

/// Rusticated stone abutments at both ends, y 0-4 under the girder.
fn abutments(g: &mut Grid) {
    for x in (0..ABUT).chain(LEN - ABUT..LEN) {
        for z in 0..WID {
            g.set(x, 0, z, b(COBBLESTONE));
            for y in 1..=3 {
                g.set(x, y, z, b(STONE_BRICKS));
            }
            g.set(x, 4, z, b(SMOOTH_STONE));
        }
    }
}

/// Soffit height at span cell `x`: 4 at the springings, a half step at 4.5, then 5 over the crown.
fn soffit(x: i32) -> f64 {
    let d = (x - ABUT).min(LEN - ABUT - 1 - x);
    match d {
        0 | 1 => 4.0,
        2 => 4.5,
        _ => 5.0,
    }
}

/// The arch as one dark cast-iron body: solid from a smooth soffit up to y 5, so each side face is a
/// continuous girder (fascia) 1-2 m deep with the deck edge above it.
fn girders(g: &mut Grid) {
    for x in 0..LEN {
        let low = if (ABUT..LEN - ABUT).contains(&x) {
            soffit(x)
        } else {
            5.0
        };
        for z in 0..WID {
            let iron = if RIBS.contains(&z) {
                POLISHED_BLACKSTONE
            } else {
                BLACKSTONE
            };
            if low.fract() > 0.0 {
                g.set(x, low as i32, z, Part::Slab(POLISHED_BLACKSTONE_SLAB, true));
            }
            for y in (low.ceil() as i32)..=5 {
                g.set(x, y, z, b(iron));
            }
        }
    }
}

/// Paved walking surface; the two outer lines are the iron deck edge.
fn deck(g: &mut Grid) {
    for x in 0..LEN {
        for z in 0..WID {
            let paving = if z == 0 || z == WID - 1 {
                POLISHED_BLACKSTONE
            } else if (x / 2 + z) % 2 == 0 {
                POLISHED_ANDESITE
            } else {
                ANDESITE
            };
            g.set(x, DECK_Y, z, b(paving));
        }
    }
}

/// Neo-Gothic cast-iron railing on both deck edges, drawn square so `turn` carries it: posts every 2 m
/// (walls, two high), and between them a lower tracery bar and a top rail.
fn railing(g: &mut Grid) {
    for z in [0, WID - 1] {
        for x in 0..LEN {
            let post = x % 2 == 0 || x == LEN - 1;
            for y in [DECK_Y + 1, DECK_Y + 2] {
                g.set(
                    x,
                    y,
                    z,
                    Part::Joined(if post { BLACKSTONE_WALL } else { IRON_BARS }),
                );
            }
        }
    }
}

/// `turn` samples the 1 m rail on a slant, leaving corner-to-corner steps; add the missing cell on the
/// deck so the bars join into one line.
fn close_rail_gaps(g: &mut Grid) {
    for y in [DECK_Y + 1, DECK_Y + 2] {
        let rail: Vec<(i32, i32)> = g
            .cells
            .keys()
            .filter(|&&(_, cy, _)| cy == y)
            .map(|&(x, _, z)| (x, z))
            .collect();
        for &(x, z) in &rail {
            for (dx, dz) in [(1, 1), (1, -1)] {
                if !rail.contains(&(x + dx, z + dz))
                    || rail.contains(&(x + dx, z))
                    || rail.contains(&(x, z + dz))
                {
                    continue;
                }
                let spot = [(x + dx, z), (x, z + dz)]
                    .into_iter()
                    .find(|&(a, c)| g.get(a, DECK_Y, c).is_some());
                if let Some((a, c)) = spot {
                    g.set(a, y, c, Part::Joined(IRON_BARS));
                }
            }
        }
    }
}
