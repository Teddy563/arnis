//! Széchenyi Chain Bridge (Q465534, Budapest) at one block per metre, x east, y up, z south.
//!
//! Suspension bridge over the Danube (Clark, 1839-49, rebuilt 1913-15 and 1947-49, renovated 2021-23): 375 m long,
//! main span 202.5 m between the two stone triumphal-arch gates (OSM pylon centres), 14.8 m wide (7 m carriageway,
//! two footways), deck 7 m above the water, gate tops 36 m above the water; a slate blue-grey chain on each side,
//! vertical hangers every 3.5 m (est.), side spans about 86 m to abutments at +-188 m with two Marschalko lions
//! each. Sources: Wikipedia (en, hu), Wikidata, OSM (bridge way 197110386, pylons 197110387/8).
//!
//! Built square (deck on the x axis, Buda at -x, pylons at x = +-101.25, deck centre line z = 0), then turned by
//! -15.9 degrees onto the OSM axis. The deck runs to the ends of the OSM bridge ways (x -207 .. +216) so the
//! generated approach roads meet it; the bridge ways are in `OSM_IDS` so the generator draws no second deck.

use super::kit::*;

/// Point on the ground the model anchor is pinned to.
pub const LAT: f64 = 47.498968;
pub const LON: f64 = 19.043661;
/// OSM elements the model replaces besides those tagged `wikidata=Q465534`.
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 197110387),
    ("way", 197110388),
    ("way", 172699280),
    ("way", 1360894869),
    ("way", 156974370),
    ("way", 463836166),
    ("way", 6064697),
    ("way", 463836162),
];
/// Model XZ that lands on (`LAT`, `LON`).
pub const ANCHOR_X: f64 = 203.0;
pub const ANCHOR_Z: f64 = 69.0;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 10;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 12.0;
pub const SUPPRESS_HALF_Z: f64 = 12.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y`.
pub const REACH_M: i32 = 220;
pub const HEIGHT: i32 = 37;

const WEST_END: i32 = -207; // deck ends (OSM bridge ways)
const EAST_END: i32 = 216;
const ABUT: i32 = 188; // abutment centre (+-)
const PIER_X: i32 = 101; // pylon centre x (+-); the real 101.25
const BED: i32 = 7;
const DECK: i32 = GROUND_Y + 7; // road surface layer
const TOP: i32 = GROUND_Y + 36; // gate crown layer

fn set(g: &mut Grid, x: i32, y: i32, z: i32, blk: Block) {
    g.set(x, y, z, b(blk));
}

/// Road surface layer at x: level over the bridge, then falling to the generated plaza roads at the ends (BEFORE run:
/// Clark Adam ter 4 m and Szechenyi ter 5 m over the water, deck 6 m at the Buda end and 8 m at the Pest end of the
/// OSM bridge ways), so the deck ends meet them: 5 m at x = -207, 6 m at x = 216.
fn dk(x: i32) -> i32 {
    if x < -ABUT {
        DECK - (2.0 * f64::from(-ABUT - x) / f64::from(WEST_END.abs() - ABUT)).round() as i32
    } else if x > ABUT {
        DECK - (f64::from(x - ABUT) / f64::from(EAST_END - ABUT)).round() as i32
    } else {
        DECK
    }
}

/// Carriageway, kerbs, footways, railings, the 2 m girders under both edges, and the solid approach below the
/// ends of the deck (the generator digs out every covered column, so no pits are left under the ramps).
fn deck(g: &mut Grid) {
    for x in WEST_END..=EAST_END {
        let ramp = x.abs() > ABUT - 4;
        let d = dk(x);
        for z in -7i32..=7 {
            set(g, x, d - 1, z, LIGHT_GRAY_CONCRETE);
            set(
                g,
                x,
                d,
                z,
                if z.abs() <= 3 {
                    GRAY_CONCRETE
                } else {
                    SMOOTH_STONE
                },
            );
            if ramp {
                for y in GROUND_Y + 1..d - 1 {
                    set(g, x, y, z, SMOOTH_SANDSTONE);
                }
            }
        }
        for z in [-4, 4] {
            g.set(x, d + 1, z, Part::Slab(SMOOTH_STONE_SLAB, false));
        }
        for z in [-7, 7] {
            g.set(x, d + 1, z, Part::Joined(IRON_BARS));
            if x.abs() <= ABUT {
                set(g, x, d - 2, z, LIGHT_GRAY_CONCRETE);
                set(g, x, d - 3, z, LIGHT_GRAY_CONCRETE);
            }
        }
        if ramp {
            for z in [-8, 8] {
                for y in GROUND_Y + 1..=d {
                    set(g, x, y, z, SMOOTH_SANDSTONE);
                }
                set(g, x, d + 1, z, CUT_SANDSTONE);
            }
        }
    }
}

fn arch_half(y: i32) -> i32 {
    // Carriageway opening: 7 wide, 13 high, semicircular head (layers DECK+1 ..= DECK+13).
    match y - DECK {
        1..=11 => 3,
        12 => 2,
        13 => 1,
        _ => -1,
    }
}

fn pylon(g: &mut Grid, cx: i32) {
    // Pier from the river bed to the deck, 11 x 33 (OSM 10.9 x 32), courses at the waterline and below the deck.
    for x in cx - 5..=cx + 5 {
        for z in -16i32..=16 {
            for y in BED..=DECK {
                let course = y == GROUND_Y + 1 || y == DECK - 3 || y == DECK;
                set(
                    g,
                    x,
                    y,
                    z,
                    if course {
                        CUT_SANDSTONE
                    } else {
                        SMOOTH_SANDSTONE
                    },
                );
            }
        }
    }
    // Gate body: 11 x 21, rusticated lower stage, string course, panelled upper stage.
    for x in cx - 5..=cx + 5 {
        for z in -10i32..=10 {
            for y in DECK + 1..=TOP - 4 {
                let k = y - DECK;
                let blk = if k <= 9 && k % 2 == 0 {
                    CUT_SANDSTONE
                } else if k == 10 {
                    QUARTZ_BLOCK
                } else {
                    SMOOTH_SANDSTONE
                };
                set(g, x, y, z, blk);
            }
        }
    }
    // Corner quoins, 2 wide on each face, over the whole upper stage.
    for sx in [-1i32, 1] {
        for sz in [-1i32, 1] {
            for y in DECK + 11..=TOP - 4 {
                for d in 0..2 {
                    set(g, cx + sx * 5, y, sz * (10 - d), CUT_SANDSTONE);
                    set(g, cx + sx * (5 - d), y, sz * 10, CUT_SANDSTONE);
                }
            }
        }
    }
    // Recessed panels above the string course on both faces and both sides.
    for sx in [-1, 1] {
        for y in DECK + 13..=TOP - 6 {
            for z in -7i32..=7 {
                if y == DECK + 13 || y == TOP - 6 || z.abs() == 7 {
                    set(g, cx + 5 * sx, y, z, QUARTZ_BLOCK);
                } else {
                    set(g, cx + 5 * sx, y, z, CUT_SANDSTONE);
                    g.clear(cx + 5 * sx, y, z);
                    set(g, cx + 4 * sx, y, z, CUT_SANDSTONE);
                }
            }
        }
    }
    // Openings: round-headed carriageway arch and the two footway passages.
    for x in cx - 5..=cx + 5 {
        for y in DECK + 1..=DECK + 13 {
            let h = arch_half(y);
            for z in -h..=h {
                if h >= 0 {
                    g.clear(x, y, z);
                }
            }
        }
        for s in [-1, 1] {
            for y in DECK + 1..=DECK + 5 {
                for z in 5..=7 {
                    if y < DECK + 5 || z == 6 {
                        g.clear(x, y, s * z);
                    }
                }
            }
        }
    }
    // Archivolt round the carriageway opening on both faces.
    for sx in [-1, 1] {
        let x = cx + 5 * sx;
        for y in DECK + 1..=DECK + 13 {
            let h = arch_half(y);
            set(g, x, y, -(h + 1), QUARTZ_BLOCK);
            set(g, x, y, h + 1, QUARTZ_BLOCK);
        }
        for z in -1i32..=1 {
            set(g, x, DECK + 14, z, QUARTZ_BLOCK);
        }
    }
    // Cornice, attic and crown.
    for x in cx - 6..=cx + 6 {
        for z in -11i32..=11 {
            set(g, x, TOP - 3, z, CUT_SANDSTONE);
            set(g, x, TOP - 2, z, QUARTZ_BLOCK);
        }
    }
    for x in cx - 4..=cx + 4 {
        for z in -9i32..=9 {
            set(g, x, TOP - 1, z, SMOOTH_SANDSTONE);
        }
    }
    for x in cx - 5..=cx + 5 {
        for z in -10i32..=10 {
            set(g, x, TOP, z, CUT_SANDSTONE);
        }
    }
}

/// Chain bottom layer at x (the chain is two blocks deep): parabola over the main span, straight down the side
/// spans to the abutments.
fn chain_y(x: i32) -> i32 {
    let ax = f64::from(x.abs());
    let low = f64::from(DECK + 2);
    let high = f64::from(TOP - 5);
    let px = 101.25;
    let y = if ax <= px {
        low + (high - low) * (ax / px).powi(2)
    } else {
        high - (high - low) * (ax - px) / (f64::from(ABUT) - px)
    };
    y.round() as i32
}

fn chains(g: &mut Grid) {
    for x in -ABUT..=ABUT {
        let y = chain_y(x);
        for z in [-8, -7, 7, 8] {
            for yy in y..=y + 1 {
                set(g, x, yy, z, CYAN_TERRACOTTA);
            }
        }
    }
    // Hangers every 3.5 m, out of the gate bodies.
    for i in 0..=54 {
        let ax = (f64::from(i) * 3.5).round() as i32;
        for x in if ax == 0 { vec![0] } else { vec![-ax, ax] } {
            if (x.abs() - PIER_X).abs() <= 6 || x.abs() > ABUT - 2 {
                continue;
            }
            for z in [-7, 7] {
                for y in DECK + 1..chain_y(x) {
                    g.set(x, y, z, Part::Joined(IRON_BARS));
                }
            }
        }
    }
}

fn lion(g: &mut Grid, x0: i32, z0: i32, out: i32) {
    // Recumbent lion looking along the road away from the bridge: body 4 long, 2 wide, head raised.
    let y0 = DECK + 3;
    for d in -2..=1 {
        for z in z0..z0 + 2 {
            for y in y0..=y0 + 1 {
                set(g, x0 + out * d, y, z, SMOOTH_SANDSTONE);
            }
        }
    }
    for z in z0..z0 + 2 {
        set(g, x0 + out * 2, y0, z, CUT_SANDSTONE); // forepaws
        set(g, x0 + out, y0 + 2, z, CUT_SANDSTONE); // head
        set(g, x0 + out * 2, y0 + 1, z, SMOOTH_SANDSTONE); // muzzle
        set(g, x0, y0 + 2, z, SMOOTH_SANDSTONE); // mane
        set(g, x0 - out * 3, y0, z, SMOOTH_SANDSTONE); // tail
    }
    set(g, x0 + out, y0 + 3, z0, CUT_SANDSTONE);
    set(g, x0 + out, y0 + 3, z0 + 1, CUT_SANDSTONE);
}

fn abutments(g: &mut Grid) {
    for out in [-1, 1] {
        let x0 = out * ABUT;
        for sz in [-1, 1] {
            // Portal pier flanking the road: wing wall to the deck, then the lion's pedestal.
            for x in x0 - 4..=x0 + 4 {
                for z in 8..=10 {
                    for y in GROUND_Y + 1..=DECK {
                        set(
                            g,
                            x,
                            y,
                            sz * z,
                            if y == DECK - 3 || y == GROUND_Y + 1 {
                                CUT_SANDSTONE
                            } else {
                                SMOOTH_SANDSTONE
                            },
                        );
                    }
                }
            }
            for x in x0 - 3..=x0 + 3 {
                for z in 8..=10 {
                    set(g, x, DECK + 1, sz * z, CUT_SANDSTONE);
                    set(g, x, DECK + 2, sz * z, SMOOTH_SANDSTONE);
                    set(g, x, DECK + 3, sz * z, CUT_SANDSTONE);
                }
            }
            let zl = if sz > 0 { 9 } else { -10 }; // lion z0..z0+1 stays within |z| 9..10
            lion(g, x0, zl, out);
        }
    }
}

/// Arched passage through the Buda ramp and wing piers where Sztehlo Gabor rakpart (OSM secondary, 9 m wide) runs
/// under the bridgehead: road width + 2 m, 5 layers clear above the ground with a stepped round head under the deck slab.
fn passage(g: &mut Grid, cx: i32) {
    for x in cx - 5..=cx + 5 {
        for z in -14i32..=14 {
            for y in GROUND_Y + 1..=GROUND_Y + 5 {
                let k = y - GROUND_Y;
                let shrink = if k == 5 {
                    2
                } else if k == 4 {
                    1
                } else {
                    0
                };
                if (x - cx).abs() <= 5 - shrink {
                    g.clear(x, y, z);
                }
            }
        }
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    deck(&mut g);
    chains(&mut g);
    for cx in [-PIER_X, PIER_X] {
        pylon(&mut g, cx);
    }
    abutments(&mut g);
    passage(&mut g, -186);
    let (t, _anchor) = turn(&g, -15.9, (0.0, 0.0));
    finish(&t)
}
