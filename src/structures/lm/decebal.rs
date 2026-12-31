//! Chipul regelui Decebal (Rock sculpture of Decebalus, Q80374) on the Danube, at one block per metre, x east, y up, z south.
//!
//! Real size: head 55 m high x 25 m wide (Wikidata P2048/P2049, en/ro Wikipedia; the official site decebalusrex.ro gives
//! 42.9 x 31.6 m and Thorpe about 40 x 25 m, the Wikidata figures are used), eyes about 4.3 m long, nose 7 m long x 4 m
//! wide (est. relief 4 m), carved 1994-2004 into the limestone cliff of Mraconia bay (Iron Gates I lake), left bank, with an
//! inscription tablet "DECEBALUS REX - DRAGAN FECIT" below the chin. Depth of the carved relief est. 11 m on a rock mass.
//! Parts: rock massif (strata of stone and andesite) that rises on the bank and slopes back into the hillside and out to
//! both sides; the head as a relief on its front: Dacian cap (pileus) with a hem band, forehead with a wrinkle, heavy
//! brow ridges, deep eye sockets with dark eyes, long nose with nostrils (lightest block, cement-repaired in reality),
//! cheekbones, drooping moustache with the mouth line, full beard with vertical strands; dark inscription tablet below the chin.
//! The letters themselves do not read at one block per metre (28 characters would be over 100 m wide), so the tablet is a
//! plain dark panel with a pale frame.
//! Built square in its own frame (face toward +x), then turned 20 deg toward the south (face looks east-south-east).
//! Placed with `on_terrain`: only the front strip of the base meets the ground layer, so the chin stands near the lake
//! surface while the rear columns sit deeper in the rising hillside.

use super::kit::*;

/// Point on the ground the model anchor is pinned to: the lake shore in front of the OSM node (886309359) on the cliff.
pub const LAT: f64 = 44.641072;
pub const LON: f64 = 22.292018;
/// OSM elements the model replaces besides those tagged `wikidata=Q80374` (none: node and cliff way are not buildings).
pub const OSM_IDS: &[(&str, u64)] = &[];
/// Model XZ that lands on (`LAT`, `LON`) (the turn pivot, checked by the test).
pub const ANCHOR_X: f64 = 76.0;
pub const ANCHOR_Z: f64 = 65.0;
/// Model layer at ground level (layers below are footings) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 3;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 2.0;
pub const SUPPRESS_HALF_Z: f64 = 2.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 78;
pub const HEIGHT: i32 = 60;

/// Bearing of the face (deg clockwise from east toward south).
const TURN_DEG: f64 = 20.0;
/// Rock front plane (x) the head stands out of; the face relief reaches 11 beyond it.
const P: i32 = 56;
/// Centre column (z) of the head.
const ZC: i32 = 44;
/// Layer of the chin (the tablet fills the layers between ground and chin).
const Y0: i32 = 8;
/// Head height, m.
const HEAD_H: i32 = 55;
/// Front of the tablet and plinth (relative to `P`).
const PLINTH: i32 = 6;
/// Size of the square frame.
const SIZE_X: i32 = P + 12;
const SIZE_Z: i32 = 2 * ZC + 1;
/// Highest layer of the crown (exclusive).
const CROWN: f64 = (Y0 + HEAD_H) as f64;

#[derive(Clone, Copy, PartialEq)]
enum Tone {
    Face,
    Ridge,
    Nose,
    Recess,
    Strand,
    Eye,
    Cap,
}

/// Half width of the head by height above the chin (linear between the points).
fn half_width(yf: f64) -> f64 {
    const T: [(f64, f64); 9] = [
        (0.0, 7.0),
        (3.0, 9.0),
        (8.0, 10.5),
        (14.0, 11.5),
        (20.0, 12.5),
        (27.0, 12.0),
        (43.0, 12.0),
        (50.0, 11.0),
        (55.0, 7.0),
    ];
    for w in T.windows(2) {
        if yf <= w[1].0 {
            return w[0].1 + (w[1].1 - w[0].1) * (yf - w[0].0) / (w[1].0 - w[0].0);
        }
    }
    T[8].1
}

/// Dome of the crown: concentric stepped rings about the head's vertical axis (`r` in m from it).
fn dome_top(r: f64) -> i32 {
    // rings every 2 m of radius, each one block lower: clean steps, no loose cells
    if r > 13.0 {
        return 0;
    }
    CROWN as i32 - (r / 2.0).floor() as i32 * 7 / 6
}

/// Estimated height of the hillside above the plinth foot, in model cells. The generated hillside of the site rises
/// about 0.55 blocks per block backward and 0.40 toward +z (BEFORE run), which is 0.31 and 0.46 per model metre after
/// the 0.81 ground scale of the latitude and the 20 deg turn.
fn ter(x: i32, z: i32) -> f64 {
    0.31 * (f64::from(P + PLINTH) - f64::from(x)).max(0.0) + 0.46 * f64::from(z - ZC)
}

/// Top of the rock that carries the face into the hillside: it stands about 50 m above the local ground at the
/// head, 35 m at the shoulders and thins to 3 m over about 45 m behind and 46 m to the sides, so the cliff wings and
/// the back merge into the slope instead of ending as a block. Ledges every 3 m.
fn ridge_top(x: i32, z: i32, a: f64) -> i32 {
    let dd = (f64::from(P) - f64::from(x)).max(0.0);
    let side = ((a - 10.0).max(0.0) / 36.0).min(1.0);
    let c = (50.0 * (1.0 - side * side) - dd * 0.95).max(3.0);
    let t = f64::from(GROUND_Y) + ter(x, z) + c;
    ((t / 3.0).floor() as i32 * 3).clamp(0, CROWN as i32)
}

/// Front of the rock plane at lateral offset `a`: the cliff continues beside the head, peeling back slowly so the wings read
/// as one rock wall.
fn rock_front(a: f64) -> f64 {
    let back = ((a - 16.0).max(0.0) * 0.5).round().min(4.0);
    f64::from(P) - back
}

/// Front of the plinth under the head and the tablet.
fn plinth_front(a: f64) -> f64 {
    f64::from(P + PLINTH) - (a - 18.0).max(0.0) * 3.0
}

/// Relief of the face (cells in front of `P`) at height `yf` above the chin and lateral offset `a`, or `None` outside the head.
fn relief(yf: f64, a: f64) -> Option<(f64, Tone)> {
    if !(0.0..f64::from(HEAD_H)).contains(&yf) {
        return None;
    }
    let hw = half_width(yf);
    if a > hw + 1.5 {
        return None;
    }
    let mut r = 6.0;
    let mut tone = Tone::Face;
    if yf < 17.0 {
        // beard: full, bulging, with vertical strands every fourth column
        r = 7.5 + 1.5 * (1.0 - (yf - 7.0).abs() / 9.0).max(0.0);
        if (a as i32) % 4 == 3 && yf < 15.0 {
            r -= 1.5;
            tone = Tone::Strand;
        }
        if yf >= 15.5 && a <= 3.5 {
            r = 5.0;
            tone = Tone::Recess;
        }
    }
    // moustache: a ridge drooping from the centre to the sides, with a shadow groove under it
    if a <= 11.5 {
        let d = yf - (20.0 - 0.45 * a);
        if d.abs() <= 1.8 {
            r = 10.0 - a * 0.12;
            tone = Tone::Ridge;
        } else if (-3.0..-1.8).contains(&d) && a > 3.5 {
            r = 5.5;
            tone = Tone::Recess;
        }
    }
    if (21.0..43.0).contains(&yf) {
        if yf <= 36.5 {
            r = r.max(7.0 + 1.2 * (1.0 - (a - 7.0).abs() / 5.0).max(0.0));
        }
        if a > 9.5 {
            r = 5.5; // hair and temples set back
            tone = Tone::Recess;
        }
    }
    if (36.5..43.0).contains(&yf) && a <= 9.5 {
        r = 7.6 + 0.8 * (1.0 - (a / 12.0).powi(2));
        tone = Tone::Face;
        if (yf - 40.0).abs() < 0.6 && a < 9.0 {
            r -= 1.2; // forehead wrinkle
            tone = Tone::Strand;
        }
    }
    // nose: ridge from the bridge to the tip, widening toward the base
    if (24.5..=37.0).contains(&yf) {
        let hn = 1.3 + (37.0 - yf) / 12.5 * 2.2;
        if a <= hn {
            let h = 1.2 + (37.0 - yf) * 0.24;
            r = r.max(7.0 + h - (a / hn).powi(2) * 0.8).min(11.0);
            tone = Tone::Nose;
        }
    } else if (22.0..24.5).contains(&yf) && a <= 2.9 {
        if a < 1.0 && yf >= 23.0 {
            r = 8.0;
            tone = Tone::Nose;
        } else if a >= 1.0 {
            r = if yf >= 23.0 { 10.0 } else { 6.2 };
            tone = if yf >= 23.0 { Tone::Nose } else { Tone::Recess };
        }
    }
    // brow ridges and eye sockets
    if (33.3..=36.0).contains(&yf) && (1.5..=10.5).contains(&a) {
        r = r.max(9.3);
        tone = Tone::Ridge;
    }
    let e = ((a - 5.2) / 2.6).powi(2) + ((yf - 31.3) / 1.6).powi(2);
    if e <= 1.0 {
        r = 3.0;
        tone = if e <= 0.4 { Tone::Eye } else { Tone::Recess };
    }
    // cap (pileus): hem band over the forehead, body leaning back
    if yf >= 43.0 {
        r = if yf < 45.0 {
            9.0
        } else {
            9.0 - (yf - 45.0) * 0.55
        };
        r -= (a / hw).powi(2) * 2.5;
        tone = if yf < 45.0 { Tone::Ridge } else { Tone::Cap };
        if (yf - 47.0).abs() < 0.6 {
            r -= 1.0;
            tone = Tone::Recess;
        }
    }
    // cheek curve and rim of the silhouette
    r -= (a / hw).powi(3) * 1.5;
    r = r.min(2.0 * (hw + 1.5 - a));
    Some((r, tone))
}

/// Block of a head surface cell.
fn face_block(tone: Tone) -> Block {
    match tone {
        Tone::Face => DIORITE,
        Tone::Ridge => POLISHED_DIORITE,
        Tone::Nose => CALCITE,
        Tone::Recess => TUFF,
        Tone::Strand => ANDESITE,
        Tone::Eye => BLACK_CONCRETE,
        Tone::Cap => ANDESITE,
    }
}

/// Block of a rock surface cell: stone with regular andesite strata, cobblestone low on the bank.
fn rock_block(y: i32) -> Block {
    if y <= GROUND_Y + 1 {
        COBBLESTONE
    } else if (y - GROUND_Y).rem_euclid(7) < 2 {
        STONE
    } else {
        ANDESITE
    }
}

/// Front surface of the column (`y`, `z`): where the solid ends and what the surface is made of.
fn front(y: i32, z: i32) -> (f64, Option<Tone>) {
    let a = f64::from(z - ZC).abs();
    let mut x = rock_front(a);
    let mut tone = None;
    if y < Y0 {
        x = x.max(plinth_front(a));
    } else if let Some((r, t)) = relief(f64::from(y - Y0) + 0.5, a) {
        let xf = f64::from(P) + r;
        if xf > x {
            x = xf;
            tone = Some(t);
        }
    }
    (x, tone)
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    let (px, pz) = (f64::from(P + PLINTH) + 1.0, f64::from(ZC) + 0.5);
    for z in 0..SIZE_Z {
        let a = f64::from(z - ZC).abs();
        for x in 0..SIZE_X {
            // rear corners cut round so the model stays inside REACH_M of the anchor
            if (f64::from(x) + 0.5 - px).hypot(f64::from(z) + 0.5 - pz) > f64::from(REACH_M) - 2.0 {
                continue;
            }
            let r = (f64::from(x) + 0.5 - f64::from(P - 3)).hypot(a);
            let top = dome_top(r).max(ridge_top(x, z, a)).min(CROWN as i32);
            // columns on the lake side stand on the ground layer; columns inside the slope start on a footing
            // course and skip the ground layer, so only the shore strip sets the base height
            let t = ter(x, z);
            let low = if t < 1.0 {
                0
            } else if t < 3.0 {
                GROUND_Y - 1
            } else {
                GROUND_Y + 1
            };
            for y in low..top {
                if t >= 1.0 && y == GROUND_Y {
                    continue;
                }
                let (xf, tone) = front(y, z);
                let xc = f64::from(x) + 0.5;
                if xc > xf {
                    continue;
                }
                let skin = xc > xf - 1.0;
                let tablet =
                    (GROUND_Y..Y0).contains(&y) && xc > f64::from(P + PLINTH) - 1.0 && a < 18.0;
                let block = if tablet {
                    if y > GROUND_Y && y < Y0 - 1 && a < 17.0 {
                        GRAY_CONCRETE
                    } else {
                        DIORITE
                    }
                } else if let Some(t) = tone {
                    if skin {
                        face_block(t)
                    } else {
                        STONE
                    }
                } else if skin || y == top - 1 {
                    rock_block(y)
                } else {
                    STONE
                };
                g.set(x, y, z, b(block));
            }
        }
    }
    let (world, anchor) = turn(&g, TURN_DEG, (px, pz));
    if std::env::var_os("DECEBAL_ANCHOR").is_some() {
        println!("DECEBAL anchor {anchor:?}");
    }
    finish(&world)
}
