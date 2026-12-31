//! Luxor Las Vegas pyramid and sphinx (Q637389) at one block per metre, x east, y up, z south.
//!
//! Sources: en Wikipedia / Wikidata (pyramid 350 ft = 107 m to the apex, sphinx 32 m high, 80 m long, 24 m wide),
//! OSM way 27858544 (183 m square base, axis-aligned) and ways 118344867/69/70 (sphinx, dome, annex).
//! The pyramid is a hollow shell whose faces climb in half-block (slab) steps; the sphinx lies on the
//! east-west axis facing east with an 8 x 8 m porte-cochere under its body.

use super::kit::*;

pub const LAT: f64 = 36.0954716;
pub const LON: f64 = -115.1758026;
pub const OSM_IDS: &[(&str, u64)] = &[("way", 118344867), ("way", 118344869), ("way", 118344870)];
pub const ANCHOR_X: f64 = 100.5;
pub const ANCHOR_Z: f64 = 100.5;
pub const GROUND_Y: i32 = 2;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
pub const SUPPRESS_HALF_X: f64 = 100.0;
pub const SUPPRESS_HALF_Z: f64 = 100.0;
pub const REACH_M: i32 = 182;
pub const HEIGHT: i32 = 110;

const OX: i32 = 100; // pyramid centre cell x
const OZ: i32 = 100; // pyramid centre cell z
/// Half base (m) and apex height (m) of the pyramid; the faces rise 107 m over 91.5 m.
const HALF: f64 = 91.5;
const APEX: f64 = 107.0;
/// Vertical thickness of the shell, in layers.
const SHELL: i32 = 3;
/// Layers between window-frame bands.
const BAND: i32 = 14;

/// Surface height (layers above ground, in half-block steps) of the pyramid at offset (k) cells from the axis.
fn surface(k: i32) -> f64 {
    let h = (HALF - k as f64) / HALF * APEX;
    (h * 2.0).round() / 2.0
}

fn pyramid(g: &mut Grid) {
    let (glass, glass_slab) = (
        b(BLACK_CONCRETE),
        Part::Slab(POLISHED_BLACKSTONE_SLAB, false),
    );
    let (frame, frame_slab) = (b(GRAY_CONCRETE), Part::Slab(COBBLED_DEEPSLATE_SLAB, false));
    let (band_b, band_slab) = (b(BLACKSTONE), Part::Slab(BLACKSTONE_SLAB, false));
    for dx in -91..=91 {
        for dz in -91..=91 {
            let (x, z) = (OX + dx, OZ + dz);
            let k = dx.abs().max(dz.abs());
            let q = surface(k);
            let full = q.floor() as i32;
            let half = q - q.floor() > 0.25;
            // foundation and the solid floor slab at ground layer (no pit)
            g.set(x, 0, z, glass);
            g.set(x, 1, z, glass);
            g.set(x, GROUND_Y, z, glass);
            // arrises (corner edges, inclinator tracks) on the diagonals
            let arris = (dx.abs() - dz.abs()).abs() <= 1 && k > 2;
            let top = GROUND_Y + full; // first layer above the full blocks
            for y in (top - SHELL + 1).max(GROUND_Y + 1)..top {
                let band = (y - GROUND_Y) % BAND == BAND - 1;
                g.set(
                    x,
                    y,
                    z,
                    if arris {
                        frame
                    } else if band {
                        band_b
                    } else {
                        glass
                    },
                );
            }
            if half && top > GROUND_Y {
                let band = (top - GROUND_Y) % BAND == BAND - 1;
                g.set(
                    x,
                    top,
                    z,
                    if arris {
                        frame_slab
                    } else if band {
                        band_slab
                    } else {
                        glass_slab
                    },
                );
            } else if half {
                g.set(x, top, z, if arris { frame_slab } else { glass_slab });
            }
        }
    }
    // apex: 3 x 3 block and a 1 m tip
    let top = GROUND_Y + APEX as i32;
    for x in (OX - 1)..=(OX + 1) {
        for z in (OZ - 1)..=(OZ + 1) {
            g.set(x, top, z, b(IRON_BLOCK));
            g.set(x, top + 1, z, b(IRON_BLOCK));
        }
    }
    g.set(OX, top + 2, OZ, b(WHITE_CONCRETE));
}

/// Height (layers above ground) of the sphinx and its entrance annex at offset (u east, v south) from the
/// pyramid centre, or 0 where there is none.
fn sphinx_height(u: i32, v: i32) -> i32 {
    let a = v.abs();
    // entrance annex between pyramid face and sphinx
    if (92..100).contains(&u) && a <= 17 {
        return 9;
    }
    // body and haunches (24 m wide, 22 m roof, barrel-rounded, easing down toward the tail end)
    if (100..142).contains(&u) && a <= 12 {
        let ease = if u < 108 { (108 - u) / 3 } else { 0 };
        let round = match a {
            12 => 3,
            11 => 1,
            _ => 0,
        };
        return 22 - ease - round;
    }
    // chest
    if (142..160).contains(&u) && a <= 10 {
        return 18 - if a >= 9 { 2 } else { 0 };
    }
    // paws, two forelimbs reaching 30 m past the chest line
    if (160..=178).contains(&u) && (5..=11).contains(&a) {
        return if u >= 176 { 4 } else { 6 };
    }
    // sphinx's chest between the paws
    if (160..166).contains(&u) && a <= 4 {
        return 4;
    }
    0
}

/// Centres (u) of the three mapped north-south service lanes that cross the sphinx; each gets an 8 x 8 m passage.
const LANES: [i32; 3] = [114, 130, 142];

fn in_lane(u: i32) -> bool {
    LANES.iter().any(|c| (c - 4..c + 4).contains(&u))
}

fn sphinx(g: &mut Grid) {
    let skin = b(SMOOTH_SANDSTONE);
    let cut = b(CUT_SANDSTONE);
    for u in 92..=178 {
        for v in -17..=17 {
            let h = sphinx_height(u, v);
            if h == 0 {
                continue;
            }
            let (x, z) = (OX + u, OZ + v);
            g.set(x, 0, z, skin);
            g.set(x, 1, z, skin);
            for y in GROUND_Y..GROUND_Y + h {
                // porte-cochere: 8 m x 8 m passage under annex and body along the east-west axis
                if u < 142 && (-4..=3).contains(&v) && y < GROUND_Y + 8 {
                    continue;
                }
                // service lanes: 8 m wide, 8 m high passages across the whole strip
                if in_lane(u) && y < GROUND_Y + 8 {
                    continue;
                }
                // one cut-sandstone course along the body
                let course = (y - GROUND_Y) == 11 && u >= 100;
                g.set(x, y, z, if course { cut } else { skin });
            }
            // floor of the passage
            if (u < 142 && (-4..=3).contains(&v)) || in_lane(u) {
                g.set(x, GROUND_Y, z, skin);
            }
        }
    }
    // head (u 146..158, 15 m wide, to 32 m): nemes headdress in cut sandstone sitting on the chest (top 18 m)
    for u in 146..=158 {
        for v in -7_i32..=7 {
            let a = v.abs();
            let top = match a {
                7 => 26,
                6 => 29,
                5 => 31,
                _ => 32,
            };
            for y in GROUND_Y + 18..GROUND_Y + top {
                // lappets: the 3 m flaps beside the face (|v| 5..7) carry a smooth stripe every 2 m
                let stripe = a >= 5 && u >= 150 && (y - GROUND_Y) % 2 == 0 && y < GROUND_Y + 29;
                g.set(OX + u, y, OZ + v, if stripe { skin } else { cut });
            }
        }
    }
    // face, 1 m proud of the headdress front (u 158): u 159, |v| <= 4, y 18..27, headband above
    for v in -4_i32..=4 {
        for y in GROUND_Y + 18..GROUND_Y + 28 {
            g.set(OX + 159, y, OZ + v, skin);
        }
        g.set(OX + 159, GROUND_Y + 28, OZ + v, cut); // headband
        g.set(OX + 160, GROUND_Y + 26, OZ + v, cut); // brow ridge
    }
    for v in -2_i32..=2 {
        g.set(OX + 160, GROUND_Y + 18, OZ + v, skin); // chin
        g.set(OX + 160, GROUND_Y + 19, OZ + v, skin);
    }
    for v in -1_i32..=1 {
        g.set(OX + 159, GROUND_Y + 21, OZ + v, cut); // mouth line
    }
    for y in GROUND_Y + 21..GROUND_Y + 26 {
        g.set(OX + 160, y, OZ, skin); // nose
    }
    for y in GROUND_Y + 22..GROUND_Y + 24 {
        g.set(OX + 161, y, OZ, skin); // nose tip
    }
    for v in [-3, -2, 2, 3] {
        g.set(OX + 159, GROUND_Y + 24, OZ + v, b(BLACK_CONCRETE)); // eyes
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    pyramid(&mut g);
    sphinx(&mut g);
    finish(&g)
}
