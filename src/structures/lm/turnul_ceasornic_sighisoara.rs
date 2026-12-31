//! Turnul cu Ceas (Clock Tower) of Sighisoara (Q1557132) at one block per metre. 64 m tall, 12 x 8.66 m
//! plan (Wikipedia / Wikidata): a stone shaft with the gate passage through its base (the street,
//! Strada Turnului, runs under it), clock dials, the little figure balcony, the projecting wooden
//! gallery, and the steep pyramid roof of glazed coloured tiles rising straight from the gallery
//! eave, with four needle turrets, a baroque bulb, the small lantern and spire (rebuilt 1678).
//! Built square with the passage along +x, then turned onto the OSM bearing of the street axis.
//! Layer 0 is the foundation, ground level is layer 1 (`GROUND_Y`). Cell columns: x 3..14 is the
//! shaft (even width about x = 9), z 3..11 (odd width about z = 7).

use super::kit::*;

/// Point on the ground the model anchor is pinned to: the middle of the tower base.
pub const LAT: f64 = 46.219222;
pub const LON: f64 = 24.793356;
/// OSM elements the model replaces besides those tagged `wikidata=Q1557132`.
pub const OSM_IDS: &[(&str, u64)] = &[("way", 264045088)];
/// Model XZ that lands on (`LAT`, `LON`).
pub const ANCHOR_X: f64 = 8.0;
pub const ANCHOR_Z: f64 = 9.0;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 8.0;
pub const SUPPRESS_HALF_Z: f64 = 9.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 10;
pub const HEIGHT: i32 = 64;

/// Bearing of the gate passage (long axis), degrees clockwise from east, from the OSM street and outline.
const BEARING: f64 = 82.0;
/// Turning centre in model cell edges (the middle of the shaft).
const PIVOT: (f64, f64) = (9.0, 7.5);
/// Centre cells: x is mirrored about the edge x = 9, z about the cell z = 7.
const CX: i32 = 9;
const CZ: i32 = 7;

/// Shaft half widths (cells beyond the centre): 12 x 9 cells. Stone to `STONE_TOP`, plaster above.
const SHAFT: (i32, i32) = (6, 4);
const STONE_TOP: i32 = 13;
const SHAFT_TOP: i32 = 36;
/// Gallery floor layer.
const GALLERY: i32 = 37;
/// Eave skirt layer (lower skirt of the roof, the gallery pent) and the first and last pyramid layers.
const EAVE: i32 = GALLERY + 3;
const PYR_BASE: i32 = EAVE + 1;
const PYR_TOP: i32 = 52;
/// The top layer of the model.
const TOP: i32 = 64;

/// Glazed roof tile courses over a period of six layers.
const GLAZE: [Block; 6] = [
    GREEN_STAINED_HARDENED_CLAY,
    GREEN_STAINED_HARDENED_CLAY,
    YELLOW_TERRACOTTA,
    RED_TERRACOTTA,
    RED_TERRACOTTA,
    YELLOW_TERRACOTTA,
];

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    foundation(&mut g);
    shaft(&mut g);
    gate(&mut g);
    dials(&mut g);
    figure_balconies(&mut g);
    gallery(&mut g);
    roof(&mut g);
    turrets(&mut g);
    helm(&mut g);
    let (turned, _anchor) = turn(&g, BEARING, PIVOT);
    finish(&turned)
}

/// Solid cells of the rectangle `centre +- (n, m)` on layer `y` (x width 2n, z width 2m + 1).
fn slab(g: &mut Grid, y: i32, (n, m): (i32, i32), p: Part) {
    g.fill((CX - n, CX + n - 1), (y, y), (CZ - m, CZ + m), p);
}

/// Only the edge ring of the same rectangle.
fn ring(g: &mut Grid, y: i32, (n, m): (i32, i32), p: Part) {
    for x in CX - n..CX + n {
        for z in CZ - m..=CZ + m {
            if x == CX - n || x == CX + n - 1 || z == CZ - m || z == CZ + m {
                g.set(x, y, z, p);
            }
        }
    }
}

/// Foundation course of the shaft plan; the street surface runs through the gate on it.
fn foundation(g: &mut Grid) {
    slab(g, 0, SHAFT, b(STONE));
}

/// The stone and plaster shaft: rough stone with alternating quoins below, pale plaster above, string
/// courses, narrow slit windows.
fn shaft(g: &mut Grid) {
    let (n, m) = SHAFT;
    for y in 1..=SHAFT_TOP {
        for x in CX - n..CX + n {
            for z in CZ - m..=CZ + m {
                let corner = (x == CX - n || x == CX + n - 1) && (z == CZ - m || z == CZ + m);
                let skin = x == CX - n || x == CX + n - 1 || z == CZ - m || z == CZ + m;
                if !skin {
                    g.set(x, y, z, b(STONE_BRICKS));
                    continue;
                }
                let p = if y <= STONE_TOP {
                    if corner && y % 2 == 0 {
                        b(ANDESITE)
                    } else if (x * 7 + z * 13 + y * 5) % 11 == 0 {
                        b(CRACKED_STONE_BRICKS)
                    } else if (x + y * 3 + z) % 9 == 0 {
                        b(ANDESITE)
                    } else {
                        b(STONE_BRICKS)
                    }
                } else if corner {
                    if y % 2 == 0 {
                        b(SMOOTH_STONE)
                    } else {
                        b(CALCITE)
                    }
                } else if y % 12 == 0 {
                    b(SMOOTH_STONE)
                } else {
                    b(CALCITE)
                };
                g.set(x, y, z, p);
            }
        }
    }
    // Ledge at the foot of the plaster, and a cornice under the gallery.
    ring(g, STONE_TOP + 1, (n, m), b(STONE_BRICKS));
    ring(g, SHAFT_TOP - 1, (n, m), b(SMOOTH_STONE));
    ring(g, SHAFT_TOP, (n, m), b(STONE_BRICKS));
    // Arrow slits on every face, two rows.
    for &(y0, xs, zs) in &[(17, [6, 11], [5, 9]), (25, [7, 10], [6, 8])] {
        for y in [y0, y0 + 1] {
            for x in xs {
                g.set(x, y, CZ - m, b(TINTED_GLASS));
                g.set(x, y, CZ + m, b(TINTED_GLASS));
            }
            for z in zs {
                g.set(CX - n, y, z, b(TINTED_GLASS));
                g.set(CX + n - 1, y, z, b(TINTED_GLASS));
            }
        }
    }
}

/// The gate passage along x through the base, a vault of stairs and a stone frame on both faces.
fn gate(g: &mut Grid) {
    let (n, _) = SHAFT;
    for x in CX - n..CX + n {
        for y in 1..=5 {
            for z in CZ - 2..=CZ + 2 {
                g.clear(x, y, z);
            }
        }
        for z in CZ - 2..=CZ + 2 {
            g.set(x, 0, z, b(COBBLESTONE));
        }
        // Vault: hung stairs at the springing, full block crown.
        g.set(x, 5, CZ - 2, hung(STONE_BRICK_STAIRS, Dir::N));
        g.set(x, 5, CZ + 2, hung(STONE_BRICK_STAIRS, Dir::S));
        for z in CZ - 1..=CZ + 1 {
            g.set(x, 6, z, b(STONE_BRICKS));
        }
    }
    // Cut-stone frame around each mouth.
    for x in [CX - n, CX + n - 1] {
        for y in 1..=5 {
            g.set(x, y, CZ - 3, b(POLISHED_ANDESITE));
            g.set(x, y, CZ + 3, b(POLISHED_ANDESITE));
        }
        for z in CZ - 3..=CZ + 3 {
            g.set(x, 6, z, b(POLISHED_ANDESITE));
        }
        g.set(x, 5, CZ - 2, hung(POLISHED_ANDESITE_STAIRS, Dir::N));
        g.set(x, 5, CZ + 2, hung(POLISHED_ANDESITE_STAIRS, Dir::S));
    }
}

/// One clock dial, flush in a face: white face, gold rim, black hands. `along_x` faces look along the
/// passage axis. `fixed` is the face coordinate, `u0` the dial centre cell along the face.
fn dial(g: &mut Grid, along_x: bool, fixed: i32, u0: i32, yc: i32) {
    for du in -3..=3 {
        for dy in -3..=3 {
            let r = f64::from(du * du + dy * dy).sqrt();
            if r > 3.05 {
                continue;
            }
            let p = if r > 2.1 {
                b(GOLD_BLOCK)
            } else if (du == 0 && dy >= 0) || (dy == 0 && (0..2).contains(&du)) {
                b(BLACK_CONCRETE)
            } else {
                b(WHITE_CONCRETE)
            };
            if along_x {
                g.set(fixed, yc + dy, u0 + du, p);
            } else {
                g.set(u0 + du, yc + dy, fixed, p);
            }
        }
    }
}

/// Dials high on the four faces of the shaft.
fn dials(g: &mut Grid) {
    let (n, m) = SHAFT;
    let yc = 31;
    dial(g, true, CX - n, CZ, yc);
    dial(g, true, CX + n - 1, CZ, yc);
    dial(g, false, CZ - m, CX, yc);
    dial(g, false, CZ + m, CX, yc);
}

/// The small wooden balcony of the figures on the two passage faces, on corbels, with a railing.
fn figure_balconies(g: &mut Grid) {
    let (n, _) = SHAFT;
    for (face, out) in [(CX - n, -1), (CX + n - 1, 1)] {
        let x = face + out;
        let toward_wall = if out < 0 { Dir::E } else { Dir::W };
        for z in CZ - 1..=CZ + 1 {
            g.set(x, 20, z, hung(DARK_OAK_STAIRS, toward_wall));
            g.set(x, 21, z, Part::Slab(DARK_OAK_SLAB, false));
            g.set(x, 22, z, Part::Joined(DARK_OAK_FENCE));
        }
        // Side rails and the two figures in the middle.
        for z in [CZ - 2, CZ + 2] {
            g.set(x, 21, z, b(DARK_OAK_PLANKS));
            g.set(x, 22, z, Part::Joined(DARK_OAK_FENCE));
        }
        g.set(x, 22, CZ, b(RED_TERRACOTTA));
    }
}

/// The projecting wooden gallery: planked floor on corbels, posts and rail, and the brick pent skirt
/// at the foot of the roof.
fn gallery(g: &mut Grid) {
    let out = (7, 5);
    slab(g, GALLERY, out, b(DARK_OAK_PLANKS));
    for x in CX - 7..CX + 7 {
        for z in CZ - 5..=CZ + 5 {
            let edge_x = x == CX - 7 || x == CX + 6;
            let edge_z = z == CZ - 5 || z == CZ + 5;
            if !(edge_x || edge_z) {
                continue;
            }
            // Corbel under the overhang, tall back against the shaft.
            let d = if edge_x {
                if x < CX {
                    Dir::E
                } else {
                    Dir::W
                }
            } else if z < CZ {
                Dir::S
            } else {
                Dir::N
            };
            g.set(x, GALLERY - 1, z, hung(DARK_OAK_STAIRS, d));
            // Posts every third cell with rail between.
            let corner = edge_x && edge_z;
            if corner || (x + z).rem_euclid(3) == 0 {
                g.set(x, GALLERY + 1, z, b(DARK_OAK_LOG));
                g.set(x, GALLERY + 2, z, b(DARK_OAK_LOG));
            } else {
                g.set(x, GALLERY + 1, z, Part::Joined(DARK_OAK_FENCE));
            }
        }
    }
    // Plastered core inside the gallery, one walkway cell wide.
    for y in GALLERY + 1..=GALLERY + 2 {
        g.fill((CX - 5, CX + 4), (y, y), (CZ - 3, CZ + 3), b(CALCITE));
    }
    // Pent skirt at the outer line: brick stairs rising inward, solid inside; the pyramid starts on it.
    for x in CX - 7..CX + 7 {
        for z in CZ - 5..=CZ + 5 {
            let ex = x == CX - 7 || x == CX + 6;
            let ez = z == CZ - 5 || z == CZ + 5;
            let p = if ex {
                stair(BRICK_STAIRS, if x < CX { Dir::E } else { Dir::W })
            } else if ez {
                stair(BRICK_STAIRS, if z < CZ { Dir::S } else { Dir::N })
            } else {
                b(RED_TERRACOTTA)
            };
            g.set(x, EAVE, z, p);
        }
    }
}

/// Glazed tile of the pyramid: horizontal courses, green pairs with a yellow and a red course between.
fn glaze(_x: i32, y: i32, _z: i32) -> Part {
    b(GLAZE[(y - PYR_BASE).rem_euclid(6) as usize])
}

/// Solid layer of the rectangle `centre +- (hx, hz)` measured to the cell centres.
fn tiled_layer(g: &mut Grid, y: i32, hx: f64, hz: f64) {
    for x in 0..2 * CX {
        for z in 0..2 * CZ + 1 {
            if (f64::from(x - CX) + 0.5).abs() <= hx && f64::from(z - CZ).abs() <= hz {
                g.set(x, y, z, glaze(x, y, z));
            }
        }
    }
}

/// The steep tiled pyramid from the skirt up to the waist of the bulb.
fn roof(g: &mut Grid) {
    for y in PYR_BASE..=PYR_TOP {
        let t = f64::from(y - PYR_BASE);
        tiled_layer(g, y, 6.1 - 0.37 * t, 4.6 - 0.31 * t);
    }
}

/// One needle spirelet, 2 x 2 cells at a roof corner: plastered body with a slit, tiled spire,
/// single-cell needle on the inner cell and a gilt tip. Tops out at `EAVE + 10`.
fn turret(g: &mut Grid, x0: i32, z0: i32) {
    let (ix, iz) = (
        if x0 < CX { x0 + 1 } else { x0 },
        if z0 < CZ { z0 + 1 } else { z0 },
    );
    for y in PYR_BASE..=EAVE + 4 {
        g.fill((x0, x0 + 1), (y, y), (z0, z0 + 1), b(CALCITE));
    }
    for (dx, dz) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        let (x, z) = (x0 + dx, z0 + dz);
        if x != ix || z != iz {
            g.set(x, EAVE + 3, z, b(TINTED_GLASS));
        }
    }
    for y in EAVE + 5..=EAVE + 8 {
        for x in x0..=x0 + 1 {
            for z in z0..=z0 + 1 {
                g.set(x, y, z, glaze(x, y, z));
            }
        }
    }
    g.set(ix, EAVE + 9, iz, b(GREEN_STAINED_HARDENED_CLAY));
    g.set(ix, EAVE + 10, iz, b(GOLD_BLOCK));
}

/// The four corner turrets, standing on the skirt at the roof base corners.
fn turrets(g: &mut Grid) {
    for x0 in [CX - 6, CX + 4] {
        for z0 in [CZ - 4, CZ + 3] {
            turret(g, x0, z0);
        }
    }
}

/// Baroque bulb, lantern, cap and the needle with its gilt ball.
fn helm(g: &mut Grid) {
    // Waist and bulb: (layer, half widths, tile).
    let bulb: [(i32, (i32, i32), Block); 5] = [
        (53, (1, 1), GREEN_STAINED_HARDENED_CLAY),
        (54, (2, 1), YELLOW_TERRACOTTA),
        (55, (3, 2), GREEN_STAINED_HARDENED_CLAY),
        (56, (3, 2), GREEN_STAINED_HARDENED_CLAY),
        (57, (2, 1), YELLOW_TERRACOTTA),
    ];
    for (y, nm, blk) in bulb {
        slab(g, y, nm, b(blk));
    }
    // Lantern: four posts, glazed openings, plastered core.
    for y in 58..=59 {
        for x in CX - 2..CX + 2 {
            for z in CZ - 1..=CZ + 1 {
                let post = (x == CX - 2 || x == CX + 1) && (z == CZ - 1 || z == CZ + 1);
                let skin = x == CX - 2 || x == CX + 1 || z == CZ - 1 || z == CZ + 1;
                let p = if post {
                    b(CALCITE)
                } else if skin {
                    b(TINTED_GLASS)
                } else {
                    b(CALCITE)
                };
                g.set(x, y, z, p);
            }
        }
    }
    slab(g, 60, (2, 1), b(RED_TERRACOTTA));
    slab(g, 61, (1, 1), b(GREEN_STAINED_HARDENED_CLAY));
    for x in [CX - 1, CX] {
        g.set(x, 62, CZ, b(YELLOW_TERRACOTTA));
        g.set(x, 63, CZ, b(GOLD_BLOCK));
    }
    g.set(CX, TOP, CZ, b(END_ROD));
}
