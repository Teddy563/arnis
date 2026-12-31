//! Casa Sfatului + Turnul Trompetei (Council House, Brasov, Q439345) at one block per metre, x east, y up, z south.
//!
//! The old town hall in the middle of Piata Sfatului: a 30 x 24 m two-storey block under a steep tiled hip
//! roof (OSM way 865772451: 30.1 x 23.7 m, 18 m to the ridge, eaves about 8.5 m), a gabled entrance annex
//! on the west-south-west front with a three-bay open arcade and the city arms on the gable (way 865772450:
//! 14.7 x 9.7 m, 13.5 m), and the Trumpeters' Tower on the opposite (east-north-east) side, flush with the
//! wall and 4 m off centre toward the south-south-east (way 865772449). The tower has a corbelled trumpeters'
//! gallery at 23 m, four clock dials at 28 m, four corner turrets and a black and yellow tiled pyramid spire
//! with a ball and mast.
//!
//! Tower height: ro Wikipedia ("sapte etaje, 58 de metri") and structurae (190 ft) say 58 m; Wikidata P2048 and
//! Zile si Nopti say 49 m; OSM part says 40 m. The model uses 49 m (Wikidata, matches our facts list); 58 m would add 9 m of shaft. Sources: ro.wikipedia.org "Casa Sfatului din Brasov", Wikidata Q439345,
//! OSM (ODbL).
//!
//! Built square (long axis +x, annex on +z, tower on -z), then turned 65.9 degrees (long wall bearing from east
//! toward south) about the block centre. The spire and turrets are drawn after the turn straight into the world
//! grid so their pyramids stay clean.

use super::kit::*;

pub const LAT: f64 = 45.6423475;
pub const LON: f64 = 25.5888581;
pub const OSM_IDS: &[(&str, u64)] = &[("way", 865772449), ("way", 865772450), ("way", 865772451)];
pub const ANCHOR_X: f64 = 11.0;
pub const ANCHOR_Z: f64 = 23.0;
pub const GROUND_Y: i32 = 0;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
pub const SUPPRESS_HALF_X: f64 = 16.0;
pub const SUPPRESS_HALF_Z: f64 = 16.0;
pub const REACH_M: i32 = 18;
pub const HEIGHT: i32 = 49;

const PLASTER: Block = SMOOTH_SANDSTONE;
const TRIM: Block = CUT_SANDSTONE;
const STONE: Block = STONE_BRICKS;
const ROOF: Block = BRICK;
const GLASS: Block = TINTED_GLASS;
const SPIRE_DARK: Block = BLACK_CONCRETE;
const SPIRE_LIGHT: Block = YELLOW_TERRACOTTA;

/// Turn (degrees clockwise, east toward south) of the square frame onto the real bearing, and its pivot.
const TURN_DEG: f64 = 65.9;
/// The OSM outline centroid (the anchor point) in the square frame: the main block spans u -14.7..15.2 and
/// v -19.8..3.9 m around it, so the block centre (15, 12) sits 8 m toward the tower side of it.
const PIVOT: (f64, f64) = (14.75, 19.95);

/// Main block cells.
const MX1: i32 = 29;
const MZ1: i32 = 23;
const EAVES: i32 = 8;
/// Annex cells (protrudes 3 m on +z).
const AX0: i32 = 8;
const AX1: i32 = 22;
const AZ0: i32 = 17;
const AZ1: i32 = 26;
/// Tower cells: lower shaft 9 x 9, upper shaft (inside the gallery) 7 x 7.
const TX0: i32 = 13;
const TX1: i32 = 21;
const TZ1: i32 = 8;
const GALLERY_Y: i32 = 23;
const SHAFT_TOP: i32 = 33;
const SPIRE_Y: i32 = 34;
const SPIRE_H: i32 = 13;

fn window(g: &mut Grid, x: i32, z: i32, w: (i32, i32), ys: (i32, i32)) {
    for yy in ys.0..=ys.1 {
        for xx in x..x + w.0 {
            for zz in z..z + w.1 {
                g.set(xx, yy, zz, b(GLASS));
            }
        }
    }
}

/// Main block: shell with plinth, quoins, courses, windows, floor.
fn main_walls(g: &mut Grid) {
    g.fill((0, MX1), (0, 0), (0, MZ1), b(STONE));
    for y in 1..=EAVES {
        for x in 0..=MX1 {
            for z in 0..=MZ1 {
                if x != 0 && x != MX1 && z != 0 && z != MZ1 {
                    continue;
                }
                let corner = (x == 0 || x == MX1) && (z == 0 || z == MZ1);
                let quoin = (x <= 1 || x >= MX1 - 1) && (z <= 1 || z >= MZ1 - 1) && y <= EAVES;
                let course = y == 4 || y == EAVES;
                let p = if course || corner || quoin {
                    b(TRIM)
                } else {
                    b(PLASTER)
                };
                g.set(x, y, z, p);
            }
        }
    }
    // windows: 2 wide, ground floor 3 tall and first floor 3 tall
    for &x in &[2, 5, 23, 26] {
        for &(zf, side) in &[(0, 0), (MZ1, 1)] {
            let _ = side;
            for ys in [(1, 3), (5, 7)] {
                window(g, x, zf, (2, 1), ys);
            }
        }
    }
    for &x in &[10, 11] {
        let _ = x;
    }
    for &z in &[3, 7, 11, 15, 19] {
        for &xf in &[0, MX1] {
            for ys in [(1, 3), (5, 7)] {
                window(g, xf, z, (1, 2), ys);
            }
        }
    }
    // -z face between the corner bays and the tower
    for ys in [(1, 3), (5, 7)] {
        window(g, 9, 0, (2, 1), ys);
    }
}

/// Steep hip roof, eaves 8.5 m to ridge 18 m, with dormers. Drawn after the turn straight into the world grid
/// from the continuous source-frame distance to the nearest eave, so the slopes step cleanly along the turned plan.
fn main_roof(world: &mut Grid, anchor: (f64, f64)) {
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    // dormers: (first x, front z, direction of depth); 4 wide with a 2 wide window, front on the roof plane at d = 2
    let dormers = [
        (3, 2, 1),
        (9, 2, 1),
        (23, 2, 1),
        (3, MZ1 - 2, -1),
        (23, MZ1 - 2, -1),
    ];
    for x in 0..=anchor.0 as i32 + 45 {
        for z in 0..=anchor.1 as i32 + 45 {
            let (a, bb) = (f64::from(x) + 0.5 - anchor.0, f64::from(z) + 0.5 - anchor.1);
            let (u, v) = (c * a + s * bb + PIVOT.0, -s * a + c * bb + PIVOT.1);
            let (w, l) = (f64::from(MX1 + 1), f64::from(MZ1 + 1));
            if u < 0.0 || u >= w || v < 0.0 || v >= l {
                continue;
            }
            let d = (u.min(w - u).min(v).min(l - v) - 0.5).max(0.0);
            let h = f64::from(EAVES + 1) + d * 0.75;
            let top = h.floor() as i32;
            for y in EAVES + 1..=top {
                if world.get(x, y, z).is_none() {
                    world.set(x, y, z, b(ROOF));
                }
            }
            if h - h.floor() >= 0.5 && world.get(x, top + 1, z).is_none() {
                world.set(x, top + 1, z, Part::Slab(BRICK_SLAB, false));
            }
            let (uc, vc) = (u.floor() as i32, v.floor() as i32);
            for &(x0, front, dz) in &dormers {
                let k = (vc - front) * dz;
                if !(x0..x0 + 4).contains(&uc) || !(0..3).contains(&k) {
                    continue;
                }
                let win = uc == x0 + 1 || uc == x0 + 2;
                for y in 10..=12 {
                    world.set(
                        x,
                        y,
                        z,
                        if k == 0 {
                            if win && y >= 11 {
                                b(GLASS)
                            } else {
                                b(PLASTER)
                            }
                        } else {
                            b(ROOF)
                        },
                    );
                }
                world.set(x, 13, z, Part::Slab(BRICK_SLAB, false));
            }
        }
    }
}

/// Entrance annex: three-bay open arcade on +z, gable roof, city arms.
fn annex(g: &mut Grid) {
    // solid body above the arcade, plaster face
    for x in AX0..=AX1 {
        let dx = f64::from((x - 15).abs());
        let gable = EAVES + (5.0 * (1.0 - dx / 7.5)).round() as i32;
        for z in AZ0..=AZ1 {
            for y in 4..=gable.max(EAVES) {
                let front = z == AZ1;
                let side = (x == AX0 || x == AX1) && z > MZ1;
                let p = if y > EAVES {
                    if front {
                        b(PLASTER)
                    } else {
                        b(ROOF)
                    }
                } else if front || side {
                    b(if y == 4 || y == EAVES { TRIM } else { PLASTER })
                } else {
                    b(PLASTER)
                };
                if z > MZ1 || y > EAVES {
                    g.set(x, y, z, p);
                }
            }
        }
    }
    // gable coping, sloping edge in trim
    for x in AX0..=AX1 {
        let dx = f64::from((x - 15).abs());
        let gable = EAVES + (5.0 * (1.0 - dx / 7.5)).round() as i32;
        if gable > EAVES {
            g.set(x, gable, AZ1, b(TRIM));
        }
    }
    // arcade: floor, piers, bays 3 wide 3 tall, haunch slabs, spandrel band at y 4
    g.fill((AX0, AX1), (0, 0), (MZ1 + 1, AZ1), b(STONE));
    for z in MZ1 + 1..=AZ1 {
        for x in AX0..=AX1 {
            let bay = (10..=12).contains(&x) || (14..=16).contains(&x) || (18..=20).contains(&x);
            let pier = !bay;
            let outer = z == AZ1;
            for y in 1..=3 {
                if bay {
                    // open: haunch slabs at the top corners of each bay on the front only
                    if outer
                        && y == 3
                        && (x == 10 || x == 12 || x == 14 || x == 16 || x == 18 || x == 20)
                    {
                        g.set(x, y, z, Part::Slab(STONE_BRICK_SLAB, true));
                    }
                } else if pier {
                    g.set(x, y, z, b(STONE));
                }
            }
        }
    }
    // door and flanking windows in the loggia back wall (main wall z = 23)
    for y in 1..=3 {
        for x in 14..=16 {
            g.set(x, y, MZ1, b(GLASS));
        }
    }
    window(g, 10, MZ1, (3, 1), (1, 3));
    window(g, 18, MZ1, (3, 1), (1, 3));
    // first-floor window on the front, arms on the gable
    window(g, 14, AZ1, (3, 1), (5, 7));
    for x in 14..=16 {
        g.set(x, 11, AZ1, b(YELLOW_CONCRETE));
        g.set(x, 10, AZ1, b(RED_CONCRETE));
        g.set(x, 9, AZ1, b(RED_CONCRETE));
    }
}

/// Tower shell: lower shaft, gallery, upper shaft with dials. Spire is added after the turn.
fn tower(g: &mut Grid) {
    for y in 1..=GALLERY_Y - 1 {
        for x in TX0..=TX1 {
            for z in 0..=TZ1 {
                if x == TX0 || x == TX1 || z == 0 || z == TZ1 {
                    let corner = (x == TX0 || x == TX1) && (z == 0 || z == TZ1);
                    g.set(x, y, z, if corner { b(TRIM) } else { b(PLASTER) });
                }
            }
        }
    }
    // belt courses and slit-like windows on all four faces
    for x in TX0..=TX1 {
        for z in 0..=TZ1 {
            if x == TX0 || x == TX1 || z == 0 || z == TZ1 {
                g.set(x, 10, z, b(TRIM));
                g.set(x, 16, z, b(TRIM));
                g.set(x, 21, z, b(TRIM));
            }
        }
    }
    for ys in [(12, 14), (18, 19)] {
        window(g, 16, 0, (3, 1), ys);
        window(g, 16, TZ1, (3, 1), ys);
        window(g, TX0, 3, (1, 3), ys);
        window(g, TX1, 3, (1, 3), ys);
    }
    // gallery slab over the whole footprint, low parapet on the rim
    for x in TX0..=TX1 {
        for z in 0..=TZ1 {
            g.set(x, GALLERY_Y, z, b(TRIM));
            if x == TX0 || x == TX1 || z == 0 || z == TZ1 {
                g.set(x, GALLERY_Y + 1, z, Part::Slab(STONE_BRICK_SLAB, false));
            }
        }
    }
    // upper shaft 7 x 7 inside the gallery
    for y in GALLERY_Y + 1..=SHAFT_TOP {
        for x in TX0 + 1..=TX1 - 1 {
            for z in 1..=TZ1 - 1 {
                if x == TX0 + 1 || x == TX1 - 1 || z == 1 || z == TZ1 - 1 {
                    g.set(x, y, z, b(PLASTER));
                }
            }
        }
    }
    // clock dials: 3 x 3 white with black hands, one per face, centre y 28
    for y in 27..=29 {
        for i in 0..3 {
            let (cx, cz) = (16 + i, 3 + i);
            g.set(cx, y, 1, b(WHITE_CONCRETE));
            g.set(cx, y, TZ1 - 1, b(WHITE_CONCRETE));
            g.set(TX0 + 1, y, cz, b(WHITE_CONCRETE));
            g.set(TX1 - 1, y, cz, b(WHITE_CONCRETE));
        }
    }
    for &(x, z) in &[(17, 1), (17, TZ1 - 1), (TX0 + 1, 4), (TX1 - 1, 4)] {
        g.set(x, 28, z, b(BLACK_CONCRETE));
        g.set(x, 29, z, b(BLACK_CONCRETE));
    }
    for &(x, z) in &[(18, 1), (16, TZ1 - 1), (TX0 + 1, 5), (TX1 - 1, 3)] {
        g.set(x, 28, z, b(BLACK_CONCRETE));
    }
    // cornice under the spire
    for x in TX0 + 1..=TX1 - 1 {
        for z in 1..=TZ1 - 1 {
            if x == TX0 + 1 || x == TX1 - 1 || z == 1 || z == TZ1 - 1 {
                g.set(x, SHAFT_TOP, z, b(TRIM));
            }
        }
    }
    // cap over the shaft so the spire sits on a deck
    for x in TX0 + 1..=TX1 - 1 {
        for z in 1..=TZ1 - 1 {
            g.set(x, SHAFT_TOP, z, b(TRIM));
        }
    }
}

/// Spire, corner turrets, ball and mast, in world cells around the turned tower centre.
fn spire(world: &mut Grid, centre: (f64, f64)) {
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    let half = 3.6;
    let band = |y: i32| (y - SPIRE_Y) / 4 % 2 == 0;
    let (cx, cz) = (centre.0.floor() as i32, centre.1.floor() as i32);
    for x in cx - 7..=cx + 7 {
        for z in cz - 7..=cz + 7 {
            let (rx, rz) = (f64::from(x) + 0.5 - centre.0, f64::from(z) + 0.5 - centre.1);
            let (u, v) = (c * rx + s * rz, -s * rx + c * rz);
            let k = u.abs().max(v.abs()) / half;
            for y in SPIRE_Y..SPIRE_Y + SPIRE_H {
                let t = f64::from(y - SPIRE_Y + 1) / f64::from(SPIRE_H);
                if k <= 1.0 - t + 0.08 {
                    world.set(x, y, z, b(if band(y) { SPIRE_DARK } else { SPIRE_LIGHT }));
                }
            }
            // corner turrets: 1 cell columns at the shaft corners, 3 m plus a black cap
            let (au, av) = (u.abs() - (half - 0.5), v.abs() - (half - 0.5));
            if au.abs() <= 0.5 && av.abs() <= 0.5 {
                for y in SPIRE_Y..SPIRE_Y + 3 {
                    world.set(x, y, z, b(PLASTER));
                }
                world.set(x, SPIRE_Y + 3, z, b(SPIRE_DARK));
                world.set(x, SPIRE_Y + 4, z, Part::Slab(BLACKSTONE_SLAB, false));
            }
        }
    }
    // solid mast core so the ball and rod always touch the spire
    for y in SPIRE_Y..SPIRE_Y + SPIRE_H {
        world.set(cx, y, cz, b(if band(y) { SPIRE_DARK } else { SPIRE_LIGHT }));
    }
    world.set(cx, SPIRE_Y + SPIRE_H, cz, b(WAXED_COPPER_BLOCK));
    world.set(cx, SPIRE_Y + SPIRE_H + 1, cz, b(LIGHTNING_ROD));
}

/// Tower centre in the turned frame (corner coordinates), from the anchor the turn returns.
fn tower_centre(anchor: (f64, f64)) -> (f64, f64) {
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    let (a, bb) = (17.5 - PIVOT.0, 4.5 - PIVOT.1);
    (anchor.0 + c * a - s * bb, anchor.1 + s * a + c * bb)
}

fn turned() -> (Grid, (f64, f64)) {
    let mut g = Grid::default();
    main_walls(&mut g);
    annex(&mut g);
    tower(&mut g);
    let (mut world, anchor) = turn(&g, TURN_DEG, PIVOT);
    main_roof(&mut world, anchor);
    spire(&mut world, tower_centre(anchor));
    (world, anchor)
}

pub fn build() -> PalettizedSchematic {
    let (world, anchor) = turned();
    debug_assert_eq!(
        anchor,
        (ANCHOR_X, ANCHOR_Z),
        "turn pivot landed elsewhere: update ANCHOR_X/Z"
    );
    finish(&world)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchor_matches_turn() {
        let (g, (ax, az)) = turned();
        let ymax = g.cells.keys().map(|k| k.1).max().unwrap();
        eprintln!("CASA anchor {ax} {az} top {ymax}");
        assert_eq!((ANCHOR_X, ANCHOR_Z), (ax, az));
        assert_eq!(ymax + 1 - GROUND_Y, HEIGHT);
    }
}
