//! Mănăstirea Săpânța-Peri wooden church (Maramureș, Q18549623) at one block per metre, x east, y up, z south.
//!
//! Claimed tallest wooden church in the world: 78 m with its cross (en.wikipedia "Săpânța-Peri Monastery", the
//! OSM building carries height=78; the en list of tallest wooden buildings says 75 m), built 1998-2003 to plans by
//! architect Dorel Cordoș; the gilded cross alone is 7 m. Wooden-church type of Maramureș: a low plinth of river
//! stone, an open timber gallery with a balustrade all round, a double-tier shingle roof, and a very steep
//! shingle pyramid over the tower that carries a plank belfry, a projecting roof and a slender octagonal spire.
//! Shapes after Commons: "Biserica Peri.jpg", "Peri monastery seen from the entrance, Săpânța, 2017.jpg",
//! "RO MM Sapanta Peri monastery by TMR 5.jpg".
//!
//! Plan: OSM way 608112934 (about 28 x 13.6 m plus a chamfered apse at the east end, long axis 17.2 degrees
//! east toward south). Tower at the west end, nave and altar apse to the east (est.). Heights are est. from
//! photos scaled to 78 m: plinth 4, gallery 4, lower roof to ~14, nave roof ~23, tower pyramid to 33,
//! belfry 34-37, belfry roof 38-40, spire to 71, cross 72-78.
//! The body is built square (long axis +x) and turned by `kit::turn`; belfry, roof and spire are drawn
//! straight on the world grid (rotated squares and discs) so the tower stays clean.
//! Sources: Wikipedia, Wikidata Q18549623, Wikimedia Commons Category:Peri Monastery, OSM (ODbL).

use super::kit::*;

/// Tower centre (a cell corner in the square frame, cell centre after the turn).
pub const LAT: f64 = 47.9831784;
pub const LON: f64 = 23.7006875;
pub const OSM_IDS: &[(&str, u64)] = &[("way", 608112934)];
pub const ANCHOR_X: f64 = ANCH.0 as f64;
pub const ANCHOR_Z: f64 = ANCH.1 as f64;
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
pub const SUPPRESS_HALF_X: f64 = 22.0;
pub const SUPPRESS_HALF_Z: f64 = 22.0;
pub const REACH_M: i32 = 30;
pub const HEIGHT: i32 = 78;

/// World cell of the tower centre after the turn (checked in `build`).
const ANCH: (i32, i32) = (11, 10);
/// Clockwise turn (degrees, east toward south) of the square model onto the real bearing.
const TURN_DEG: f64 = 17.2;
/// Square frame: model x = u + OX, z = v + OZ (u along the long axis, v across; metres).
const OX: i32 = 20;
const OZ: i32 = 8;
/// Tower centre in (u, v): a cell corner, so the pyramid is cell aligned.
const TOWER_UV: (f64, f64) = (-9.0, 1.0);
/// Mapped outline (OSM way 608112934) in (u, v) metres, centroid origin, long axis 17.2 degrees.
const OUTLINE: [(f64, f64); 6] = [
    (-17.4, -5.7),
    (10.7, -5.7),
    (14.9, -1.5),
    (15.3, 3.3),
    (11.5, 7.3),
    (-17.3, 7.9),
];
/// Plinth stays this far inside the outline (m): covers the nearest-neighbour turn.
const MARGIN: f64 = 1.1;

// Layers (y = GROUND_Y is the first layer at ground).
const PLINTH_TOP: i32 = 4;
const FLOOR_Y: i32 = 5;
const GALLERY_TOP: i32 = 9;
const ROOF1_Y: i32 = 10;
const TIER2_TOP: i32 = 14;
const ROOF2_Y: i32 = 15;
const PYR_BASE_Y: i32 = 12;
const PYR_TOP: i32 = 33;
const BELFRY_Y: (i32, i32) = (34, 37);
const SPIRE_Y: (i32, i32) = (41, 71);
const CROSS_Y: (i32, i32) = (72, 78);
/// Pyramid half width at its foot and top (m).
const PYR_HW: (f64, f64) = (4.0, 2.0);
/// First u (cell) east of the tower pyramid: the nave roof tier starts here.
const NAVE_U: i32 = -4;

fn cell_uv(x: i32, z: i32) -> (f64, f64) {
    (f64::from(x - OX) + 0.5, f64::from(z - OZ) + 0.5)
}

/// Signed distance (m) from (u, v) to the outline, positive inside.
fn sd(u: f64, v: f64) -> f64 {
    let n = OUTLINE.len();
    let mut inside = false;
    let mut best = f64::MAX;
    for i in 0..n {
        let (x0, y0) = OUTLINE[i];
        let (x1, y1) = OUTLINE[(i + 1) % n];
        if (y0 > v) != (y1 > v) && u < (x1 - x0) * (v - y0) / (y1 - y0) + x0 {
            inside = !inside;
        }
        let (dx, dy) = (x1 - x0, y1 - y0);
        let t = (((u - x0) * dx + (v - y0) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        best = best.min((u - x0 - t * dx).hypot(v - y0 - t * dy));
    }
    if inside {
        best
    } else {
        -best
    }
}

/// Fills one roof column: full blocks from `y0` plus a slab on top for a half-block height.
fn roof_col(g: &mut Grid, x: i32, z: i32, y0: i32, h: f64, full: Block, slab: Block) {
    let half = (h * 2.0).round() as i32;
    for y in 0..half / 2 {
        g.set(x, y0 + y, z, b(full));
    }
    if half % 2 == 1 {
        g.set(x, y0 + half / 2, z, Part::Slab(slab, false));
    }
}

fn in_pyramid(u: f64, v: f64, hw: f64) -> bool {
    (u - TOWER_UV.0).abs() <= hw && (v - TOWER_UV.1).abs() <= hw
}

/// Stone plinth, timber gallery with its balustrade and posts, inner walls.
fn base(g: &mut Grid) {
    for x in 0..=50 {
        for z in 0..=24 {
            let (u, v) = cell_uv(x, z);
            let d = sd(u, v);
            if d < MARGIN {
                continue;
            }
            let k = (d - MARGIN).floor() as i32;
            for y in GROUND_Y..=PLINTH_TOP {
                g.set(x, y, z, b(ANDESITE));
            }
            if k == 0 {
                g.set(x, PLINTH_TOP, z, b(POLISHED_ANDESITE));
            }
            if k <= 1 {
                g.set(x, FLOOR_Y, z, b(DARK_OAK_PLANKS));
            } else {
                for y in FLOOR_Y..=GALLERY_TOP {
                    g.set(x, y, z, b(DARK_OAK_PLANKS));
                }
            }
            if k == 0 {
                // balustrade all round, posts every fourth cell
                if (x + z).rem_euclid(4) == 0 {
                    for y in FLOOR_Y + 1..=GALLERY_TOP {
                        g.set(x, y, z, b(SPRUCE_PLANKS));
                    }
                } else {
                    g.set(x, FLOOR_Y + 1, z, Part::Joined(SPRUCE_FENCE));
                }
            }
        }
    }
}

/// Lower hip roof over the whole outline, nave tier and its steep hip roof east of the tower.
fn roofs(g: &mut Grid) {
    for x in 0..=50 {
        for z in 0..=24 {
            let (u, v) = cell_uv(x, z);
            let d = sd(u, v);
            if d < 0.0 {
                continue;
            }
            let i = d.floor();
            roof_col(
                g,
                x,
                z,
                ROOF1_Y,
                0.67 * (i + 1.0),
                DARK_OAK_PLANKS,
                DARK_OAK_SLAB,
            );
            if f64::from(x - OX) >= f64::from(NAVE_U) {
                if d >= 3.6 {
                    for y in ROOF1_Y..=TIER2_TOP {
                        g.set(x, y, z, b(DARK_OAK_PLANKS));
                    }
                }
                if d >= 3.0 {
                    let i2 = (d - 3.0).floor();
                    for y in ROOF1_Y..ROOF2_Y {
                        g.set(x, y, z, b(DARK_OAK_PLANKS));
                    }
                    roof_col(
                        g,
                        x,
                        z,
                        ROOF2_Y,
                        1.75 * (i2 + 1.0),
                        COBBLED_DEEPSLATE,
                        COBBLED_DEEPSLATE_SLAB,
                    );
                }
            }
        }
    }
}

/// Steep square pyramid over the tower, narrowing from 8 m to 4 m (full blocks, no stairs).
fn pyramid(g: &mut Grid) {
    for y in ROOF1_Y..=PYR_TOP {
        let t = f64::from((y - PYR_BASE_Y).max(0)) / f64::from(PYR_TOP - PYR_BASE_Y);
        let hw = PYR_HW.0 + (PYR_HW.1 - PYR_HW.0) * t;
        for x in 0..=50 {
            for z in 0..=24 {
                let (u, v) = cell_uv(x, z);
                if in_pyramid(u, v, hw) {
                    g.set(x, y, z, b(COBBLED_DEEPSLATE));
                }
            }
        }
    }
}

/// Wooden entrance stair along the south wall, rising east to the gallery floor.
fn stair(g: &mut Grid) {
    let u0 = -4;
    for j in 0..FLOOR_Y {
        let u = u0 + j;
        // outermost plinth cell of this column, the stair stands in the cell outside it
        let Some(z) = (0..=24).rev().find(|&z| {
            let (uu, vv) = cell_uv(u + OX, z);
            sd(uu, vv) >= MARGIN
        }) else {
            continue;
        };
        let zs = z + 1;
        for y in GROUND_Y..j + GROUND_Y {
            g.set(u + OX, y, zs, b(SPRUCE_PLANKS));
        }
        g.set(
            u + OX,
            j + GROUND_Y,
            zs,
            Part::Stair(SPRUCE_STAIRS, Dir::E, false),
        );
    }
    // open the balustrade at the landing
    let u = u0 + FLOOR_Y - 1;
    if let Some(z) = (0..=24).rev().find(|&z| {
        let (uu, vv) = cell_uv(u + OX, z);
        sd(uu, vv) >= MARGIN
    }) {
        g.clear(u + OX, FLOOR_Y + 1, z);
    }
}

/// Rotated-square test in the world grid: (dx, dz) from the tower centre cell.
fn local(dx: i32, dz: i32) -> (f64, f64) {
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    let (dx, dz) = (f64::from(dx), f64::from(dz));
    (c * dx + s * dz, -s * dx + c * dz)
}

/// Belfry box, its projecting roof, the spire and the gilded cross, drawn straight on the world grid.
fn top(w: &mut Grid, ax: i32, az: i32) {
    let reach = 7;
    let sq = |w: &mut Grid, y: i32, hw: f64, p: Part| {
        for dx in -reach..=reach {
            for dz in -reach..=reach {
                let (a, bb) = local(dx, dz);
                if a.abs() <= hw && bb.abs() <= hw {
                    w.set(ax + dx, y, az + dz, p);
                }
            }
        }
    };
    // plank belfry (light wood), dark overhanging roof in three tiers
    for y in BELFRY_Y.0..=BELFRY_Y.1 {
        sq(w, y, 3.0, b(SPRUCE_PLANKS));
    }
    sq(w, BELFRY_Y.1 + 1, 4.6, b(DEEPSLATE_TILES));
    sq(w, BELFRY_Y.1 + 2, 3.6, b(DEEPSLATE_TILES));
    sq(w, BELFRY_Y.1 + 3, 2.6, b(DEEPSLATE_TILES));
    // spire: round taper (octagon at this size), 2.7 m radius at the foot
    let n = f64::from(SPIRE_Y.1 - SPIRE_Y.0);
    for y in SPIRE_Y.0..=SPIRE_Y.1 {
        let r = 2.9 * (1.0 - f64::from(y - SPIRE_Y.0) / (n + 1.0)).powf(0.65);
        for dx in -3..=3 {
            for dz in -3..=3 {
                if f64::from(dx * dx + dz * dz).sqrt() <= r {
                    w.set(ax + dx, y, az + dz, b(COBBLED_DEEPSLATE));
                }
            }
        }
    }
    // three-bar gilded cross, 7 m
    for y in CROSS_Y.0..=CROSS_Y.1 {
        w.set(ax, y, az, b(GOLD_BLOCK));
    }
    for d in [-2, -1, 1, 2] {
        w.set(ax, CROSS_Y.0 + 3, az + d, b(GOLD_BLOCK));
    }
    for d in [-1, 1] {
        w.set(ax, CROSS_Y.1 - 1, az + d, b(GOLD_BLOCK));
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    base(&mut g);
    roofs(&mut g);
    pyramid(&mut g);
    stair(&mut g);
    // pivot chosen so the tower centre lands on a cell centre after the turn
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    let pivot = (
        f64::from(OX) + TOWER_UV.0 - (c * 0.5 + s * 0.5),
        f64::from(OZ) + TOWER_UV.1 - (-s * 0.5 + c * 0.5),
    );
    let (mut world, anchor) = turn(&g, TURN_DEG, pivot);
    let (ax, az) = (anchor.0.round() as i32, anchor.1.round() as i32);
    debug_assert_eq!((ax, az), ANCH, "tower centre cell moved: update ANCH");
    top(&mut world, ax, az);
    finish(&world)
}
