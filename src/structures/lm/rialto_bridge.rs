//! Rialto Bridge (Ponte di Rialto, Venice, Q52505) at one block per metre, x east, y up, z south.
//!
//! Real size (en/it.wikipedia "Rialto Bridge" / "Ponte di Rialto", Wikidata Q52505): a single stone arch over the Grand
//! Canal of 28.8 m span and about 7.5 m rise over the water, 48 m long and 22.9 m wide (rebuilt 1588-91 by Antonio da
//! Ponte in white Istrian stone). Two inclined ramps climb to a central portico with a pediment on both canal faces and
//! are lined with two rows of shops (one storey, grey lead roofs); three walkways: a wide stepped central one between the
//! shop rows and two narrow outer ones along the balustrades. The arch has rusticated voussoirs.
//!
//! Rebuilt directly on the world grid: every world cell is mapped back to the bridge frame (u along the axis, v across)
//! and its column is computed from smooth functions of (u, v), so the arch soffit, the ramp and the portico arch stay
//! clean at the 39.9 deg bearing (no `kit::turn` resampling of thin members).
//!
//! OSM (relation 2289364 plus the bridge ways and the retail building:parts, local dump): the deck runs along a bearing of
//! 39.9 deg (east toward south), 23 m wide (v -29.9..-6.9 in the bridge frame), roof outline 47.5 m long. The shop rows are
//! 4.9 m deep (v -26.6..-21.7 and -15.2..-10.3), each half row is three OSM parts of 6.7 m (here six bays of 3-4 m), the
//! crown pavilions are 7.6 m wide (u 10.5..18.1) and the central walkway is 6.5 m wide. The model is built SQUARE with the
//! axis along +x (x = metres from the north-west end, z = across, canal side z = 0 north) and turned with `kit::turn`.
//!
//! Heights: the generated map is flat, so the walkways start level with the Riva del Vin and the Riva del Ferro (street
//! surface = layer `GROUND_Y - 1`), climb in half-block steps to `CROWN` blocks over the street at the portico and leave
//! room for the arch (soffit crown 7 blocks over the springing layer, water one block under the street).

use super::kit::*;

/// Point on the ground the model anchor is pinned to: the bridge axis 1.3 m inside the north-west end.
pub const LAT: f64 = 45.438185;
pub const LON: f64 = 12.335705;
/// OSM elements the model replaces besides those tagged `wikidata=Q52505`: the bridge ways of the ramps and walkways,
/// the retail and crown building:parts, the roof parts, the bridge building and the pedestrian area.
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 1_287_188_470),
    ("way", 815_190_428),
    ("way", 815_190_430),
    ("way", 815_190_431),
    ("way", 815_190_432),
    ("way", 815_190_433),
    ("way", 815_190_434),
    ("way", 815_190_435),
    ("way", 815_190_436),
    ("way", 815_190_440),
    ("way", 815_190_441),
    ("way", 815_190_442),
    ("way", 815_190_443),
    ("way", 815_190_444),
    ("way", 815_190_445),
    ("way", 815_397_720),
    ("way", 815_397_722),
    ("way", 815_397_724),
    ("way", 527_586_724),
    ("way", 450_089_470),
    ("way", 450_089_476),
    ("way", 121_674_081),
    ("way", 166_489_459),
    ("way", 450_089_441),
    ("way", 450_089_447),
    ("way", 450_089_450),
    ("way", 450_089_455),
    ("way", 450_089_487),
    ("way", 450_089_484),
    ("way", 450_089_490),
    ("way", 450_089_491),
    ("way", 450_089_466),
    ("way", 162_359_340),
    ("way", 162_359_341),
];
/// Model XZ that lands on (`LAT`, `LON`): the turned model's pivot, set in `build`.
pub const ANCHOR_X: f64 = 16.0;
pub const ANCHOR_Z: f64 = 20.0;
/// Model layer at ground level; the street surface is the layer below.
pub const GROUND_Y: i32 = GY;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// The anchor cell only (it samples the ground level); the bridge parts are removed through `OSM_IDS`.
pub const SUPPRESS_HALF_X: f64 = 1.0;
pub const SUPPRESS_HALF_Z: f64 = 1.0;
pub const REACH_M: i32 = 72;
pub const HEIGHT: i32 = 21;

/// Model layer at ground level; the street surface is `GY - 1`.
const GY: i32 = 8;
/// Length along the axis (u) and width across it (v), metres.
const LEN: f64 = 48.0;
const WID: f64 = 23.0;
/// Bearing of the axis, degrees clockwise from east (OSM ramp ways and shop parts, 39.8-40.0).
const BEARING: f64 = 39.9;
/// Pivot in the bridge frame (1.0 m inside the north-west end, on the axis) that lands on the anchor.
const PIVOT: (f64, f64) = (1.0, 11.5);
/// Extent of the world grid, cells.
const GRID: (i32, i32) = (68, 71);
/// The Grand Canal either side of the bridge faces, as far as the model keeps water (the generated map has none at the bridge).
const APRON: f64 = 22.0;
/// Walking surface at the crown over the street surface, and the length of each ramp.
const CROWN: f64 = 9.0;
const RAMP: f64 = 20.0;
/// Arch: u range of the opening (28.8 m span), rise of the soffit over the springing layer.
const ARCH: (f64, f64) = (9.6, 38.4);
const RISE: f64 = 7.0;
/// Springing layer (the street surface) and bottom layer of the body (the canal bed).
const SP: i32 = GY - 1;
const BOT: i32 = GY - 4;
/// Top water layer under the arch (one block under the street).
const WATER_TOP: i32 = GY - 2;
/// Balustrade band width, first v of the north and south shop row, row depth, face band depth of a shop.
const PARAPET: f64 = 1.1;
const SHOP_N: f64 = 3.0;
const SHOP_S: f64 = 15.0;
const SHOP_D: f64 = 5.0;
const FACE: f64 = 1.3;
/// Crown portico: u range, wall height over the walking surface, pediment rise.
const PORT: (f64, f64) = (20.0, 28.0);
const PORT_H: i32 = 9;
const PED: f64 = 2.8;
/// Shop wall height over the walking surface (cornice layer) and bay length.
const SHOP_H: i32 = 5;
const BAY: f64 = 4.0;

/// Istrian stone: white, slightly warm.
const WALL: Block = QUARTZ_BLOCK;
const TRIM: Block = SMOOTH_QUARTZ;
const TRIM_SLAB: Block = SMOOTH_QUARTZ_SLAB;
const PIER: Block = QUARTZ_BRICKS;
const RING: Block = POLISHED_DIORITE;
const DARK: Block = POLISHED_BLACKSTONE;
const PAVING: Block = SMOOTH_STONE;
const PAVING_SLAB: Block = SMOOTH_STONE_SLAB;
const ROOF: Block = ANDESITE;
const ROOF_SLAB: Block = ANDESITE_SLAB;

/// Bridge-frame (u, v) of the centre of world cell (x, z): the turn about the pivot, nearest cell.
fn uv(x: i32, z: i32) -> (f64, f64) {
    let (s, c) = BEARING.to_radians().sin_cos();
    let (dx, dz) = (f64::from(x) + 0.5 - ANCHOR_X, f64::from(z) + 0.5 - ANCHOR_Z);
    (c * dx + s * dz + PIVOT.0, -s * dx + c * dz + PIVOT.1)
}

fn ease(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Walking surface height over the street surface at `u`, in half blocks.
fn deck_half(u: f64) -> i32 {
    let s = (u.min(LEN - u) / RAMP).clamp(0.0, 1.0);
    (2.0 * CROWN * (0.7 * s + 0.3 * ease(s))).round() as i32
}

/// Layer of the walking surface block at `u`, and whether it is a bottom slab (half block) on that layer.
fn deck(u: f64) -> (i32, bool) {
    let k = deck_half(u);
    if k % 2 == 0 {
        (SP + k / 2, false)
    } else {
        (SP + (k + 1) / 2, true)
    }
}

/// Soffit height over the springing layer at `u`, if it lies under the arch (a circular segment).
fn soffit(u: f64) -> Option<f64> {
    if u <= ARCH.0 || u >= ARCH.1 {
        return None;
    }
    let half = (ARCH.1 - ARCH.0) / 2.0;
    let rho = (half * half + RISE * RISE) / (2.0 * RISE);
    let d = u - (ARCH.0 + ARCH.1) / 2.0;
    Some((rho * rho - d * d).sqrt() - (rho - RISE))
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    for z in 0..GRID.1 {
        for x in 0..GRID.0 {
            let (u, v) = uv(x, z);
            if (0.0..LEN).contains(&u) && (0.0..WID).contains(&v) {
                column(&mut g, x, z, u, v);
            } else if u > ARCH.0 && u < ARCH.1 && (-APRON..WID + APRON).contains(&v) {
                canal(&mut g, x, z);
            }
        }
    }
    finish(&g)
}

/// Canal column outside the bridge: bed and water level with the water under the arch.
fn canal(g: &mut Grid, x: i32, z: i32) {
    g.set(x, BOT, z, b(STONE_BRICKS));
    for y in BOT + 1..=WATER_TOP {
        g.set(x, y, z, b(WATER));
    }
}

/// One column of the bridge: the stone body with the arch (water under it), the walking surface with its balustrade,
/// then the shop rows or the portico.
fn column(g: &mut Grid, x: i32, z: i32, u: f64, v: f64) {
    let (d, slab) = deck(u);
    let edge = v < PARAPET || v >= WID - PARAPET;
    body(g, x, z, u, edge, d);
    // Walking surface; the balustrade stands on a coping of trim.
    if edge {
        g.set(x, d, z, b(TRIM));
        g.set(x, d + 1, z, b(TRIM));
        g.set(x, d + 2, z, Part::Slab(TRIM_SLAB, false));
        return;
    }
    if slab {
        g.set(x, d, z, Part::Slab(PAVING_SLAB, false));
    } else {
        g.set(x, d, z, b(PAVING));
    }
    if u >= PORT.0 && u < PORT.1 && (SHOP_N..SHOP_S + SHOP_D).contains(&v) {
        portico(g, x, z, u, v, d);
    } else if (SHOP_N..SHOP_N + SHOP_D).contains(&v) || (SHOP_S..SHOP_S + SHOP_D).contains(&v) {
        shop(g, x, z, u, v, d, slab);
    }
}

/// The stone under the walking surface: abutments, and the arch with its voussoir ring and the water under it.
fn body(g: &mut Grid, x: i32, z: i32, u: f64, edge: bool, d: i32) {
    // The face band of the spandrel: the outer cells at each canal face.
    let face = |y: i32, ys: f64| -> Block {
        if edge && f64::from(y - SP) <= ys + 1.5 {
            RING
        } else {
            WALL
        }
    };
    match soffit(u) {
        Some(ys) => {
            g.set(x, BOT, z, b(STONE_BRICKS));
            for y in BOT + 1..=WATER_TOP {
                g.set(x, y, z, b(WATER));
            }
            let n = ys.floor() as i32;
            let r = SP + n;
            if ys - f64::from(n) >= 0.5 {
                g.set(x, r, z, Part::Slab(TRIM_SLAB, true));
            } else {
                g.set(x, r, z, b(RING));
            }
            for y in r + 1..d {
                g.set(
                    x,
                    y,
                    z,
                    b(if y == d - 1 && edge {
                        PIER
                    } else {
                        face(y, ys)
                    }),
                );
            }
        }
        None => {
            for y in BOT..d {
                g.set(
                    x,
                    y,
                    z,
                    b(if y < SP {
                        STONE_BRICKS
                    } else if y == d - 1 && edge {
                        PIER
                    } else {
                        WALL
                    }),
                );
            }
        }
    }
}

/// Shop bays of a half row: piers between bays, arched dark openings (3 m wide, round-headed) in both faces, a trim
/// cornice at the wall top that follows the ramp and a low lead roof.
fn shop(g: &mut Grid, x: i32, z: i32, u: f64, v: f64, d: i32, slab: bool) {
    let hu = u.min(LEN - u);
    let rv = if v < SHOP_S {
        v - SHOP_N
    } else {
        SHOP_S + SHOP_D - v
    };
    let bay = (hu / BAY).floor();
    let pb = hu - bay * BAY;
    // Level of the walking surface at the foot of the bay: the arch heads are level along it.
    let foot = SP + deck_half(bay * BAY) / 2;
    let cl = d + SHOP_H;
    let t = (pb - 2.5) / 1.5;
    let head = 3.0 + 1.6 * (1.0 - t * t).max(0.0).sqrt();
    let face = rv < FACE || rv > SHOP_D - FACE;
    let open = face && pb >= 1.0 && t.abs() <= 1.0;
    for y in (if slab { d } else { d + 1 })..cl {
        let dark = open && y > d && f64::from(y - foot) <= head;
        g.set(
            x,
            y,
            z,
            b(if dark {
                DARK
            } else if pb < 1.0 && face {
                PIER
            } else {
                WALL
            }),
        );
    }
    g.set(x, cl, z, b(TRIM));
    // Low lead roof: slabs on the eaves, blocks over the middle, a slab ridge.
    if rv < 1.0 || rv > SHOP_D - 1.0 {
        g.set(x, cl + 1, z, Part::Slab(ROOF_SLAB, false));
    } else {
        g.set(x, cl + 1, z, b(ROOF));
        if (rv - SHOP_D / 2.0).abs() < 0.8 {
            g.set(x, cl + 2, z, Part::Slab(ROOF_SLAB, false));
        }
    }
}

/// The crown portico over both shop rows and the central walkway: a barrel-vaulted passage along the bridge, a big
/// round-headed loggia arch with a moulding on each canal face, a cornice and a pediment with lead roof between.
fn portico(g: &mut Grid, x: i32, z: i32, u: f64, v: f64, d: i32) {
    let rv = if v < 11.5 {
        v - SHOP_N
    } else {
        SHOP_S + SHOP_D - v
    };
    let face = rv < FACE;
    let hall = (SHOP_N + SHOP_D..SHOP_S).contains(&v);
    let hall_h = 4.5 + 1.6 * (1.0 - ((v - 11.5) / 3.5).powi(2)).max(0.0).sqrt();
    let dx = u - (PORT.0 + PORT.1) / 2.0;
    // Loggia arch of the canal face: 6 m wide, springing 5.5 m over the walking surface.
    for yy in 1..=PORT_H {
        let yf = f64::from(yy);
        let top = 5.5 + (9.0 - dx * dx).max(0.0).sqrt();
        let rad = (dx.abs()).hypot((yf - 5.5).max(0.0));
        let part = if yy == PORT_H {
            Some(b(TRIM))
        } else if hall {
            (yf > hall_h).then(|| b(WALL))
        } else if face && dx.abs() < 3.0 && yf <= top - 0.5 {
            Some(b(DARK))
        } else if face && rad < 4.2 && dx.abs() < 4.2 && yf <= 5.5 + 4.2 {
            Some(b(RING))
        } else {
            Some(b(WALL))
        };
        if let Some(p) = part {
            g.set(x, d + yy, z, p);
        }
    }
    // Pediment over the cornice: ridge across the bridge, white tympanum on the faces, lead between.
    let p = PED * (1.0 - dx.abs() / ((PORT.1 - PORT.0) / 2.0));
    let n = p.floor() as i32;
    for k in 1..=n {
        g.set(x, d + PORT_H + k, z, b(if face { WALL } else { ROOF }));
    }
    if p - f64::from(n) >= 0.5 {
        g.set(
            x,
            d + PORT_H + n + 1,
            z,
            Part::Slab(if face { TRIM_SLAB } else { ROOF_SLAB }, false),
        );
    }
}
