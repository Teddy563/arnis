//! Casa Mița Biciclista (Bucharest, Q26257200) at one block per metre, x east, y up, z south.
//!
//! The 1898-1900 corner house of Maria "Mița Biciclista" Mihăescu at Strada Biserica Amzei 9, on the
//! corner with Strada General Christian Tell (LMI B-II-m-A-18146): white stucco, ground floor
//! rusticated with arched openings, a piano nobile with oriels, wrought-iron balconies and
//! cartouches, a heavy ornamented frieze and cornice, an attic floor whose windows rise into
//! lucarnes with scrolled pediments and statues, a slate mansard and a steep truncated-pyramid
//! tower over the rounded corner, with a cresting and a finial.
//!
//! Dimensions: the OSM outline (way 131269865) gives the 21 m front on Biserica Amzei, the
//! bearing (16.5 degrees north of east) and the cut corner (18.6 m along the front to 2.6 m
//! back on the Christian Tell side); the mapped depth is 7.3 m, drawn 9 m so the side facade
//! keeps its two bays (Wikimedia Commons, category "Mița the Cyclist House, Bucharest").
//! Heights from the photographs against the 5 m ground floor: main cornice 13 m, attic cornice
//! 16 m, mansard deck 22 m, tower cornice 24 m, finial 27 m (OSM: building:levels 3; the
//! photographs read a little lower, about 15 / 19.5 / 21.5 / 24 m).
//!
//! The house is described in its own frame (`x` along the front from the party wall, `z` from
//! the courtyard wall to the street front) and drawn straight onto the world grid: every model
//! cell is turned back into that frame and asked what it holds, so the round corner, the
//! diamond-set tower and the stairs come out without resampling.
//!
//! Seasonal variants (`Decor`): the plain house is the default; `ARNIS_LANDMARK_SEASON=christmas`
//! adds the Christmas dressing of the house (fairy lights, gingerbread figures and house,
//! peppermint spheres, striped awnings, snowflakes, lit trees, the golden birdcage on the corner
//! balcony and the bicycles), `christmas-snow` adds snow on roofs, ledges, awnings and the
//! pavement as well. Light sources are emissive blocks (end rods, glowstone, shroomlight, sea
//! lanterns, lanterns).

use super::kit::*;
use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2};

/// Point on the ground the model anchor is pinned to: the middle of the house (frame x 10.5,
/// z 4.5) on the OSM outline's front line.
pub const LAT: f64 = 44.444_810_0;
pub const LON: f64 = 26.093_883_2;
/// OSM elements the model replaces besides those tagged `wikidata=Q26257200`.
pub const OSM_IDS: &[(&str, u64)] = &[];
/// Model XZ that lands on (`LAT`, `LON`).
pub const ANCHOR_X: f64 = 14.784;
pub const ANCHOR_Z: f64 = 12.197;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides: the house,
/// short of No. 5-7 west of it and the courtyard buildings behind.
pub const SUPPRESS_HALF_X: f64 = 6.0;
pub const SUPPRESS_HALF_Z: f64 = 4.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 20;
pub const HEIGHT: i32 = 27;

/// Which dressing the house wears.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Decor {
    Plain,
    Christmas,
    ChristmasSnow,
}

impl Decor {
    /// `ARNIS_LANDMARK_SEASON`: `christmas`, `christmas-snow` (or `winter`); anything else is plain.
    pub fn from_env() -> Decor {
        match std::env::var("ARNIS_LANDMARK_SEASON")
            .as_deref()
            .map(str::trim)
        {
            Ok("christmas") => Decor::Christmas,
            Ok("christmas-snow") | Ok("winter") => Decor::ChristmasSnow,
            _ => Decor::Plain,
        }
    }
}

// ---------------------------------------------------------------- frame

/// Front length, depth and corner radius of the house frame (m).
const W: f64 = 21.0;
const D: f64 = 9.0;
const R: f64 = 3.5;
/// Facade coordinate `s` (m along the street faces): straight front, round corner, side.
const FL: f64 = W - R;
const AL: f64 = FRAC_PI_2 * R;
/// Front direction (east, south) from the OSM outline, and the outward normal of the front.
const DIR: (f64, f64) = (0.958_607_7, -0.284_730_0);
const NRM: (f64, f64) = (0.284_730_0, 0.958_607_7);
/// Model XZ of the front's west end (frame x 0, z `D`).
const FW: (f64, f64) = (6.0, 19.5);
/// Frame XZ (and half size) of the room the model covers, decorations and pavement included.
const BOX: ((f64, f64), (f64, f64)) = ((-2.0, -2.0), (W + 7.0, D + 7.0));

// Heights (layers; ground floor from `GROUND_Y`).
const BAND: i32 = 6;
const SILL: i32 = 7;
const FRIEZE: i32 = 12;
const CORNICE: i32 = 13;
const ATTIC_CORNICE: i32 = 16;
/// First roof layer.
const ROOF: i32 = ATTIC_CORNICE + 1;
const DECK: i32 = ROOF + 5;
/// Layer of the mansard's slope stair (0 the wall skin) at each layer from 18, deck at `DECK`.
const SLOPE: [i32; 6] = [0, -1, -2, -2, -3, -4];
/// Tower: centre in the frame, half size of the diamond at each layer from 18.
const TOWER: (f64, f64) = (
    W - R + (R - 2.6) * FRAC_1_SQRT_2,
    D - R + (R - 2.6) * FRAC_1_SQRT_2,
);
const TOWER_H: [f64; 7] = [2.6, 2.5, 2.35, 2.2, 2.05, 1.9, 1.75];
const TOWER_TOP: i32 = ROOF + 7;

// Materials.
const WALL: Block = SMOOTH_QUARTZ;
const RUST: Block = QUARTZ_BRICKS;
const TRIM: Block = CHISELED_QUARTZ_BLOCK;
const PIL: Block = QUARTZ_PILLAR;
const LEDGE: Block = SMOOTH_QUARTZ_SLAB;
const MOULD: Block = SMOOTH_QUARTZ_STAIRS;
const STATUE: Block = CALCITE;
const PLINTH: Block = POLISHED_DIORITE;
const PARTY: Block = CALCITE;
const SLATE: Block = DEEPSLATE_TILES;
const SLATE_ST: Block = DEEPSLATE_TILE_STAIRS;
const FLOOR: Block = DARK_OAK_PLANKS;

#[derive(Clone, Copy, PartialEq)]
enum Ground {
    Gate,
    Window,
    Big,
    Door,
    Narrow,
}

#[derive(Clone, Copy, PartialEq)]
enum Upper {
    Plain,
    Balcony,
    Oriel,
}

#[derive(Clone, Copy, PartialEq)]
enum Attic {
    Lucarne,
    Statues,
    Corner,
    None,
}

/// One window axis: centre `s`, half width of its openings, and what each floor has there.
#[derive(Clone, Copy)]
struct Bay {
    c: f64,
    hw: f64,
    ground: Ground,
    upper: Upper,
    attic: Attic,
}

/// Mid of the round corner.
const CORNER_C: f64 = FL + AL / 2.0;
const BAYS: [Bay; 7] = [
    Bay {
        c: 2.0,
        hw: 1.0,
        ground: Ground::Gate,
        upper: Upper::Balcony,
        attic: Attic::Lucarne,
    },
    Bay {
        c: 6.0,
        hw: 1.0,
        ground: Ground::Window,
        upper: Upper::Plain,
        attic: Attic::Statues,
    },
    Bay {
        c: 10.0,
        hw: 1.0,
        ground: Ground::Window,
        upper: Upper::Balcony,
        attic: Attic::Lucarne,
    },
    Bay {
        c: 14.5,
        hw: 1.5,
        ground: Ground::Big,
        upper: Upper::Oriel,
        attic: Attic::Statues,
    },
    Bay {
        c: CORNER_C,
        hw: 1.5,
        ground: Ground::Door,
        upper: Upper::Oriel,
        attic: Attic::Corner,
    },
    Bay {
        c: FL + AL + 2.5,
        hw: 1.0,
        ground: Ground::Window,
        upper: Upper::Plain,
        attic: Attic::Statues,
    },
    Bay {
        c: FL + AL + 4.0,
        hw: 0.5,
        ground: Ground::Narrow,
        upper: Upper::Plain,
        attic: Attic::None,
    },
];
/// Pilasters (s ranges) at the party wall and either side of the corner pavilion.
const PILASTERS: [(f64, f64); 3] = [(0.0, 1.0), (16.0, 17.0), (FL + AL - 0.1, FL + AL + 0.5)];
/// Cartouches on the piers between the front windows, and the slate oculi above them.
const PIERS: [f64; 3] = [4.0, 8.0, 12.0];

/// Which face of the house a frame point belongs to.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Side {
    Front,
    Corner,
    East,
    /// The party wall to No. 5-7 and the courtyard wall: plain.
    Party,
}

/// A frame point seen from the facade: its layer by signed distance to the outline (0 the wall
/// skin, 1 the first layer outside), `s`, the face, outward normal and the direction of growing `s`.
#[derive(Clone, Copy)]
struct Spot {
    k: i32,
    s: f64,
    side: Side,
    n: (f64, f64),
    t: (f64, f64),
}

fn spot(lx: f64, lz: f64) -> Spot {
    let (qx, qz) = (lx - (W - R), lz - (D - R));
    let (sd, s, side, n, t) = if qx > 0.0 && qz > 0.0 {
        let r = qx.hypot(qz);
        (
            r - R,
            FL + R * qx.atan2(qz),
            Side::Corner,
            (qx / r, qz / r),
            (qz / r, -qx / r),
        )
    } else {
        let (f, e, w, bk) = (lz - D, lx - W, -lx, -lz);
        let sd = f.max(e).max(w).max(bk);
        if f >= sd {
            (sd, lx, Side::Front, (0.0, 1.0), (1.0, 0.0))
        } else if e >= sd {
            (
                sd,
                FL + AL + (D - R - lz),
                Side::East,
                (1.0, 0.0),
                (0.0, -1.0),
            )
        } else {
            (
                sd,
                0.0,
                Side::Party,
                if w >= sd { (-1.0, 0.0) } else { (0.0, -1.0) },
                (0.0, 0.0),
            )
        }
    };
    Spot {
        k: sd.ceil() as i32,
        s,
        side,
        n,
        t,
    }
}

/// Frame point of a model cell centre.
fn to_frame(x: i32, z: i32) -> (f64, f64) {
    let (qx, qz) = (f64::from(x) + 0.5 - FW.0, f64::from(z) + 0.5 - FW.1);
    (qx * DIR.0 + qz * DIR.1, D + qx * NRM.0 + qz * NRM.1)
}

/// Model cell holding a frame point.
fn to_cell(lx: f64, lz: f64) -> (i32, i32) {
    let (x, z) = (
        FW.0 + lx * DIR.0 + (lz - D) * NRM.0,
        FW.1 + lx * DIR.1 + (lz - D) * NRM.1,
    );
    (x.floor() as i32, z.floor() as i32)
}

/// The model direction nearest to a frame vector.
fn wdir(v: (f64, f64)) -> Dir {
    let (x, z) = (v.0 * DIR.0 + v.1 * NRM.0, v.0 * DIR.1 + v.1 * NRM.1);
    if x.abs() >= z.abs() {
        if x > 0.0 {
            Dir::E
        } else {
            Dir::W
        }
    } else if z > 0.0 {
        Dir::S
    } else {
        Dir::N
    }
}

fn neg(v: (f64, f64)) -> (f64, f64) {
    (-v.0, -v.1)
}

/// Frame point at facade coordinate `s`, `o` metres out from the wall face.
fn on_facade(s: f64, o: f64) -> (f64, f64) {
    if s <= FL {
        (s, D + o)
    } else if s < FL + AL {
        let a = (s - FL) / R;
        (W - R + (R + o) * a.sin(), D - R + (R + o) * a.cos())
    } else {
        (W + o, D - R - (s - FL - AL))
    }
}

/// Tangent of the facade at `s` (direction of growing `s`).
fn tangent_at(s: f64) -> (f64, f64) {
    if s <= FL {
        (1.0, 0.0)
    } else if s < FL + AL {
        let a = (s - FL) / R;
        (a.cos(), -a.sin())
    } else {
        (0.0, -1.0)
    }
}

fn hash(a: i32, b: i32, c: i32) -> u32 {
    let mut h =
        (a.wrapping_mul(73_856_093)) ^ (b.wrapping_mul(19_349_663)) ^ (c.wrapping_mul(83_492_791));
    h = h.wrapping_mul(0x045d_9f3b) ^ (h >> 15);
    (h as u32) % 1000
}

// ---------------------------------------------------------------- the house

pub fn build() -> PalettizedSchematic {
    build_variant(Decor::from_env())
}

pub fn build_variant(decor: Decor) -> PalettizedSchematic {
    finish(&grid(decor))
}

fn grid(decor: Decor) -> Grid {
    let mut g = Grid::default();
    let (x0, z0, x1, z1) = model_box();
    for z in z0..=z1 {
        for x in x0..=x1 {
            let (lx, lz) = to_frame(x, z);
            if lx < BOX.0 .0 || lx > BOX.1 .0 || lz < BOX.0 .1 || lz > BOX.1 .1 {
                continue;
            }
            let sp = spot(lx, lz);
            for y in 0..=TOWER_TOP + 1 {
                if let Some(p) = house(&sp, (lx, lz), y) {
                    g.set(x, y, z, p);
                }
            }
        }
    }
    // Finial on the tower's middle cell.
    let (fx, fz) = to_cell(TOWER.0, TOWER.1);
    g.set(fx, TOWER_TOP + 1, fz, Part::Joined(BLACKSTONE_WALL));
    g.set(fx, TOWER_TOP + 2, fz, Part::Joined(BLACKSTONE_WALL));
    g.set(fx, TOWER_TOP + 3, fz, Part::Joined(IRON_BARS));
    if decor != Decor::Plain {
        christmas(&mut g);
    }
    if decor == Decor::ChristmasSnow {
        snow(&mut g);
    }
    g
}

/// Model cells spanned by the frame box.
fn model_box() -> (i32, i32, i32, i32) {
    let (mut x0, mut z0, mut x1, mut z1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for lx in [BOX.0 .0, BOX.1 .0] {
        for lz in [BOX.0 .1, BOX.1 .1] {
            let (x, z) = to_cell(lx, lz);
            (x0, z0, x1, z1) = (x0.min(x), z0.min(z), x1.max(x), z1.max(z));
        }
    }
    (x0.max(0), z0.max(0), x1, z1)
}

/// What the plain house holds at one cell.
fn house(sp: &Spot, p: (f64, f64), y: i32) -> Option<Part> {
    if sp.k > 3 || (p.0 < 0.0 && sp.k > 0) {
        return None;
    }
    if y > ATTIC_CORNICE {
        if let Some(part) = tower(p, y) {
            return Some(part);
        }
        if sp.side != Side::Party {
            if let Some(part) = lucarne(sp, y) {
                return Some(part);
            }
        }
        return roof(sp, y);
    }
    if sp.k <= -2 {
        // Inside: foundation and two timber floors, otherwise hollow.
        return match y {
            0 => Some(b(PLINTH)),
            SILL | CORNICE => Some(b(FLOOR)),
            _ => None,
        };
    }
    if sp.side == Side::Party {
        return match sp.k {
            0 | -1 => Some(b(if y == 0 { PLINTH } else { PARTY })),
            _ => None,
        };
    }
    facade(sp, y)
}

fn bay_at(s: f64) -> Option<Bay> {
    BAYS.iter().copied().find(|b| (s - b.c).abs() < b.hw + 0.5)
}

/// One cell of a street face, layers -1 (inner skin) to 2.
fn facade(sp: &Spot, y: i32) -> Option<Part> {
    let (s, k) = (sp.s, sp.k);
    let inward = wdir(neg(sp.n));
    let bay = bay_at(s);
    // Inside the window or door opening of the bay, and which way its arch leans.
    let opening = bay.filter(|b| (s - b.c).abs() < b.hw);
    let toward = |b: Bay| if s < b.c { wdir(neg(sp.t)) } else { wdir(sp.t) };
    let pilaster = PILASTERS.iter().any(|&(a, e)| s >= a && s < e);
    let pier = PIERS.iter().any(|&c| (s - c).abs() < 1.0);
    let oriel = bay.filter(|b| b.upper == Upper::Oriel && (s - b.c).abs() <= b.hw + 0.5 + 1e-6);
    match y {
        0 => (k <= 1).then(|| b(PLINTH)),
        1..=5 => ground_floor(sp, y, opening, toward, pilaster),
        BAND => match k {
            -1 | 0 => Some(b(WALL)),
            1 if oriel.is_some() => Some(hung(MOULD, inward)),
            1 if opening.is_some_and(|o| (s - o.c).abs() < 0.6 && o.ground != Ground::Narrow) => {
                Some(b(TRIM))
            }
            1 => Some(Part::Slab(LEDGE, true)),
            _ => None,
        },
        SILL..=11 => {
            if let Some(o) = oriel {
                return oriel_cell(o, s, k, y);
            }
            let open = opening.filter(|_| (8..=11).contains(&y));
            match (k, open) {
                (-1, Some(o)) => Some(if y == 11 && o.hw <= 1.0 {
                    hung(MOULD, toward(o))
                } else {
                    b(GLASS)
                }),
                (0, Some(o)) if y == 11 && (s - o.c).abs() > o.hw - 1.0 => {
                    Some(hung(MOULD, toward(o)))
                }
                (0, Some(_)) => None,
                (-1, None) | (0, None) => Some(b(WALL)),
                (1, _) => {
                    let balcony = bay.filter(|b| b.upper == Upper::Balcony);
                    if let Some(bc) = balcony {
                        let end = (s - bc.c).abs() >= bc.hw;
                        return match y {
                            SILL => Some(Part::Slab(LEDGE, true)),
                            8 if end => Some(b(STATUE)),
                            8 => Some(Part::Joined(IRON_BARS)),
                            9 if end => Some(Part::Slab(LEDGE, false)),
                            _ => None,
                        };
                    }
                    if pilaster {
                        return Some(if y == 11 { b(TRIM) } else { b(PIL) });
                    }
                    if pier && (9..=10).contains(&y) {
                        return Some(b(TRIM));
                    }
                    (y == SILL && opening.is_some()).then_some(Part::Slab(LEDGE, true))
                }
                _ => None,
            }
        }
        FRIEZE => match k {
            -1 => Some(b(WALL)),
            0 => Some(b(TRIM)),
            1 if oriel.is_some() || opening.is_some_and(|o| (s - o.c).abs() < 0.6) => Some(b(TRIM)),
            1 => Some(Part::Slab(LEDGE, true)),
            _ => None,
        },
        CORNICE => match k {
            -1..=1 => Some(b(WALL)),
            2 => Some(Part::Slab(LEDGE, true)),
            _ => None,
        },
        14..=ATTIC_CORNICE => attic(sp, y, bay, opening, toward),
        _ => None,
    }
}

fn ground_floor(
    sp: &Spot,
    y: i32,
    opening: Option<Bay>,
    toward: impl Fn(Bay) -> Dir,
    pilaster: bool,
) -> Option<Part> {
    let (s, k) = (sp.s, sp.k);
    let door = |o: Bay| matches!(o.ground, Ground::Gate | Ground::Door | Ground::Narrow);
    let open = opening.filter(|&o| match y {
        1 => door(o),
        2..=4 => true,
        _ => o.ground != Ground::Narrow,
    });
    let arch_side = open.is_some_and(|o| y == 5 && (s - o.c).abs() > o.hw - 1.0);
    match (k, open) {
        (-1, Some(o)) => Some(match o.ground {
            Ground::Gate => b(POLISHED_BLACKSTONE),
            Ground::Narrow => b(FLOOR),
            _ if arch_side => hung(MOULD, toward(o)),
            _ => b(GLASS),
        }),
        (0, Some(o)) if arch_side => Some(hung(MOULD, toward(o))),
        (0, Some(o)) if o.ground == Ground::Gate => Some(Part::Joined(IRON_BARS)),
        (0, Some(_)) => None,
        (-1, None) => Some(b(WALL)),
        (0, None) => Some(match y {
            1 => b(PLINTH),
            _ if y % 2 == 0 => b(WALL),
            _ => b(RUST),
        }),
        (1, _) if y == 1 && open.is_none() => Some(Part::Slab(POLISHED_DIORITE_SLAB, false)),
        (1, None) if pilaster => Some(b(RUST)),
        _ => None,
    }
}

/// A first-floor oriel: a glazed box one layer out on corbels.
fn oriel_cell(o: Bay, s: f64, k: i32, y: i32) -> Option<Part> {
    let glass = (s - o.c).abs() < o.hw && (8..=10).contains(&y);
    match k {
        -1 => (!(s - o.c).abs().lt(&o.hw) || y == SILL || y == 11).then(|| b(WALL)),
        0 => (!glass && ((s - o.c).abs() >= o.hw || y == SILL || y == 11)).then(|| b(WALL)),
        1 => Some(if glass {
            b(GLASS)
        } else if y == SILL || y == 11 {
            b(TRIM)
        } else {
            b(PIL)
        }),
        _ => None,
    }
}

/// Attic floor, layers 14-17: windows rising into the lucarnes, statues, the corner balcony.
fn attic(
    sp: &Spot,
    y: i32,
    bay: Option<Bay>,
    opening: Option<Bay>,
    toward: impl Fn(Bay) -> Dir,
) -> Option<Part> {
    let (s, k) = (sp.s, sp.k);
    let inward = wdir(neg(sp.n));
    let win = opening.filter(|o| o.attic != Attic::None);
    let top = |o: Bay| {
        if o.attic == Attic::Corner {
            ATTIC_CORNICE - 1
        } else {
            ATTIC_CORNICE
        }
    };
    match k {
        -1 | 0 => match win {
            Some(o) if (14..=top(o)).contains(&y) => {
                if k == -1 {
                    Some(b(GLASS))
                } else {
                    None
                }
            }
            Some(o) if o.attic == Attic::Corner && y == ATTIC_CORNICE && (s - o.c).abs() < o.hw => {
                Some(hung(MOULD, toward(o)))
            }
            _ => Some(b(WALL)),
        },
        1 | 2 => {
            if let Some(o) = bay.filter(|b| b.attic == Attic::Corner) {
                // Balcony on the corner oriel: balusters and an urn at each end.
                if y != 14 || k != 2 {
                    return None;
                }
                return Some(if (s - o.c).abs() >= o.hw {
                    b(TRIM)
                } else {
                    Part::Joined(DIORITE_WALL)
                });
            }
            if k == 2 {
                return None;
            }
            let statue = BAYS.iter().any(|b| {
                (b.attic == Attic::Statues)
                    && ((s - b.c).abs() - (b.hw + 0.5)).abs() < 0.5
                    && s < FL + AL + 3.5
            });
            if statue {
                return Some(match y {
                    14 => b(TRIM),
                    15 => Part::Joined(DIORITE_WALL),
                    _ => b(STATUE),
                });
            }
            (y == ATTIC_CORNICE && win.is_none_or(|o| o.attic == Attic::Corner))
                .then(|| hung(MOULD, inward))
        }
        _ => None,
    }
}

/// Lucarnes over the attic windows: the window's arch, a pediment and scrolls on the roof.
fn lucarne(sp: &Spot, y: i32) -> Option<Part> {
    let (s, k) = (sp.s, sp.k);
    let o = BAYS.iter().copied().find(|b| {
        matches!(b.attic, Attic::Lucarne | Attic::Statues) && (s - b.c).abs() < b.hw + 0.5
    })?;
    let d = (s - o.c).abs();
    let to_mid = if s < o.c { wdir(sp.t) } else { wdir(neg(sp.t)) };
    let away = if s < o.c { wdir(neg(sp.t)) } else { wdir(sp.t) };
    if d >= o.hw {
        // Scrolls either side of the window, on the roof slope.
        return (k == 0 && y == ROOF).then(|| stair(MOULD, to_mid));
    }
    match (k, y - ROOF) {
        (0, 0) if o.hw > 1.0 && d < 0.5 => Some(b(WALL)),
        (0, 0) => Some(hung(MOULD, away)),
        (-1, 0) => Some(if o.hw > 1.0 && d < 0.5 {
            b(GLASS)
        } else {
            b(WALL)
        }),
        (0, 1) | (-1, 1) => Some(b(TRIM)),
        (0, 2) if o.hw > 1.0 && d < 0.5 => Some(b(TRIM)),
        (0, 2) => Some(stair(MOULD, to_mid)),
        (0, 3) if o.hw > 1.0 && d < 0.5 => Some(Part::Slab(LEDGE, false)),
        (-1, 2) | (-2, 1) => Some(b(SLATE)),
        _ => None,
    }
}

/// Mansard over the street faces: three courses of slate stairs stepping in, a flat deck and a
/// zinc cresting; the party and courtyard walls rise straight to the deck.
fn roof(sp: &Spot, y: i32) -> Option<Part> {
    let k = sp.k;
    if y > DECK + 1 {
        return None;
    }
    if sp.side == Side::Party {
        return match (k, y) {
            (0 | -1, ..=DECK) => Some(b(PARTY)),
            (_, DECK) if k <= -2 => Some(b(SLATE)),
            _ => None,
        };
    }
    let slope = |y: i32| SLOPE.get((y - ROOF) as usize).copied();
    if y == DECK + 1 {
        return (k == SLOPE[5] - 1).then_some(Part::Joined(IRON_BARS));
    }
    let edge = slope(y)?;
    let oculus = PIERS.iter().any(|&c| (sp.s - (c - 0.5)).abs() < 0.5) && sp.side == Side::Front;
    if k == edge {
        if oculus && y == ROOF + 2 {
            return Some(b(POLISHED_BLACKSTONE));
        }
        // A stair where the slope steps in above, a full slate course where it rises straight.
        return Some(if slope(y + 1).is_some_and(|e| e == edge) {
            b(SLATE)
        } else {
            stair(SLATE_ST, wdir(neg(sp.n)))
        });
    }
    if oculus && y == ROOF + 3 && k == SLOPE[2] {
        return Some(Part::Slab(LEDGE, false));
    }
    if k < edge && (k >= edge - 1 || y == DECK) {
        return Some(b(SLATE));
    }
    None
}

/// The corner tower: a diamond-set truncated pyramid of slate on the corner pavilion, with an
/// oculus toward the crossing, a cornice and a cresting.
fn tower(p: (f64, f64), y: i32) -> Option<Part> {
    let (dx, dz) = (p.0 - TOWER.0, p.1 - TOWER.1);
    let (a, c) = ((dx + dz) * FRAC_1_SQRT_2, (dx - dz) * FRAC_1_SQRT_2);
    let m = a.abs().max(c.abs());
    let h = |y: i32| TOWER_H.get((y - ROOF) as usize).copied().unwrap_or(0.0);
    let top = ROOF + 6;
    match y {
        ROOF..=TOWER_TOP if y < TOWER_TOP => {
            if m >= h(y) {
                return None;
            }
            if m <= h(y) - 1.0 {
                return (y == top).then(|| b(SLATE));
            }
            if a > 0.0 && c.abs() < 0.75 && a >= c.abs() {
                if y == ROOF + 2 {
                    return Some(b(POLISHED_BLACKSTONE));
                }
                if y == ROOF + 3 || y == ROOF + 1 {
                    return Some(b(TRIM));
                }
            }
            if m < h(y + 1) || y == top {
                return Some(b(SLATE));
            }
            // Face stair, back toward the tower's axis.
            let v = if a.abs() >= c.abs() {
                (-a.signum() * FRAC_1_SQRT_2, -a.signum() * FRAC_1_SQRT_2)
            } else {
                (-c.signum() * FRAC_1_SQRT_2, c.signum() * FRAC_1_SQRT_2)
            };
            Some(stair(SLATE_ST, wdir(v)))
        }
        TOWER_TOP => (m < 2.1).then(|| if m > 1.3 { b(WALL) } else { b(SLATE) }),
        _ if y == TOWER_TOP + 1 => (m < 1.9 && m > 0.9).then(|| {
            if a.abs() > 1.0 && c.abs() > 1.0 {
                Part::Joined(BLACKSTONE_WALL)
            } else {
                Part::Joined(IRON_BARS)
            }
        }),
        _ => None,
    }
}

// ---------------------------------------------------------------- Christmas dressing

const GINGER: Block = TERRACOTTA;
const ICING: Block = WHITE_CONCRETE;
const PINE: Block = SPRUCE_LEAVES;

/// A flat figure on the facade: `rows` top first, one character a metre along `s` from `s0`,
/// bottom row at `y0`, `o` metres out from the wall face.
fn flat(g: &mut Grid, s0: f64, y0: i32, o: f64, rows: &[&str], ink: impl Fn(char) -> Option<Part>) {
    let n = rows.len() as i32;
    for (j, row) in rows.iter().enumerate() {
        let y = y0 + n - 1 - j as i32;
        for (i, ch) in row.chars().enumerate() {
            let Some(part) = ink(ch) else { continue };
            for f in [0.2, 0.5, 0.8] {
                let (lx, lz) = on_facade(s0 + i as f64 + f, o);
                let (x, z) = to_cell(lx, lz);
                g.set(x, y, z, part);
            }
        }
    }
}

/// Cells within `r` of a frame point, layers `y0..=y1`: `f` gets the frame offsets (dx, dy, dz)
/// from the point (dy from `y0`).
fn blob(
    g: &mut Grid,
    c: (f64, f64),
    y0: i32,
    y1: i32,
    r: f64,
    f: impl Fn(f64, f64, f64) -> Option<Part>,
) {
    let (cx, cz) = to_cell(c.0, c.1);
    let n = r.ceil() as i32 + 1;
    for z in cz - n..=cz + n {
        for x in cx - n..=cx + n {
            let (lx, lz) = to_frame(x, z);
            let (dx, dz) = (lx - c.0, lz - c.1);
            if dx.hypot(dz) > r + 0.01 {
                continue;
            }
            for y in y0..=y1 {
                if let Some(p) = f(dx, f64::from(y - y0), dz) {
                    if x >= 0 && z >= 0 {
                        g.set(x, y, z, p);
                    }
                }
            }
        }
    }
}

fn christmas(g: &mut Grid) {
    awnings(g);
    // Gingerbread figures: on the first-floor piers, on the corner balcony, on the side facade.
    for (s, y) in [
        (4.0, 7),
        (12.0, 7),
        (CORNER_C - 1.6, 14),
        (FL + AL + 1.2, 7),
    ] {
        gingerbread_man(g, s, y);
    }
    gingerbread_house(g, 14.5, 14);
    // Snowflakes on the middle pier and above the side door.
    for (s, y) in [(8.0, 8), (FL + AL + 4.0, 12)] {
        snowflake(g, s, y);
    }
    // Peppermint spheres on the cornice and on the pavement.
    for s in [1.0, 8.0, FL + AL + 1.5] {
        peppermint(g, on_facade(s, 1.5), 14);
    }
    for s in [8.0, 14.3, FL + AL + 5.4] {
        peppermint(g, on_facade(s, 2.0), 1);
    }
    // Lit trees by the doors and on the corner balcony.
    for s in [4.0, 12.2, 16.4, FL + AL + 3.2] {
        tree(g, on_facade(s, 2.0), 1, 6, 1.5);
    }
    tree(g, on_facade(CORNER_C + 1.3, 1.5), 14, 16, 0.9);
    birdcage(g, on_facade(CORNER_C - 0.2, 1.6), 14);
    // Vintage bicycles: a penny-farthing over the west balcony, a safety bicycle on the side.
    penny_farthing(g, 0.0, 8);
    bicycle(g, FL + AL + 0.3, 8);
    garlands(g);
    fairy_lights(g);
}

/// Red and white striped awnings over the ground-floor arches and two first-floor windows:
/// a sloped course of stairs against the wall and a slab lip one layer lower and further out.
fn awnings(g: &mut Grid) {
    for bay in BAYS.iter().filter(|b| b.ground != Ground::Gate) {
        awning(g, bay.c, bay.hw + 0.6, 5);
    }
    for i in [1, 5] {
        awning(g, BAYS[i].c, BAYS[i].hw + 0.6, 11);
    }
}

fn awning(g: &mut Grid, c: f64, hw: f64, y: i32) {
    let mut s = c - hw;
    while s < c + hw {
        let red = ((s - c + 100.0).floor() as i32).rem_euclid(2) == 0;
        let (st, sl) = if red {
            (RED_NETHER_BRICK_STAIRS, RED_NETHER_BRICK_SLAB)
        } else {
            (MOULD, LEDGE)
        };
        let t = tangent_at(s);
        let inward = wdir((t.1, -t.0));
        for (o, dy, part) in [
            (0.5, 1, stair(st, inward)),
            (1.5, 0, stair(st, inward)),
            (2.3, 0, Part::Slab(sl, false)),
        ] {
            let (lx, lz) = on_facade(s + 0.25, o);
            let (x, z) = to_cell(lx, lz);
            if g.get(x, y + dy, z).is_none() || o < 1.0 {
                g.set(x, y + dy, z, part);
            }
        }
        s += 0.5;
    }
}

const MAN: [&str; 5] = [".H.", "AHA", ".B.", ".H.", "L.L"];

fn gingerbread_man(g: &mut Grid, s: f64, y: i32) {
    flat(g, s - 1.5, y, 0.5, &MAN, |ch| match ch {
        'H' | 'A' | 'L' => Some(b(GINGER)),
        'B' => Some(b(ICING)),
        _ => None,
    });
}

/// A gingerbread house on the cornice in front of the oriel's lucarne.
fn gingerbread_house(g: &mut Grid, s: f64, y: i32) {
    let t = tangent_at(s);
    for i in -1..=1 {
        for o in [0.6, 1.4] {
            let (lx, lz) = on_facade(s + f64::from(i), o);
            let (x, z) = to_cell(lx, lz);
            let wall = if i == 0 && o > 1.0 {
                b(SHROOMLIGHT)
            } else {
                b(GINGER)
            };
            g.set(x, y, z, b(GINGER));
            g.set(x, y + 1, z, wall);
            let roof = match i {
                0 => b(ICING),
                -1 => stair(MOULD, wdir(t)),
                _ => stair(MOULD, wdir(neg(t))),
            };
            g.set(x, y + 2, z, roof);
            if i == 0 {
                g.set(x, y + 3, z, Part::Slab(LEDGE, false));
            }
        }
    }
}

const FLAKE: [&str; 3] = ["XRX", "RCR", "XRX"];

fn snowflake(g: &mut Grid, s: f64, y: i32) {
    flat(g, s - 1.5, y, 0.5, &FLAKE, |ch| match ch {
        'X' => Some(b(ICING)),
        'R' => Some(Part::Joined(IRON_BARS)),
        'C' => Some(b(SEA_LANTERN)),
        _ => None,
    });
}

/// A peppermint sphere resting on layer `y`: 3 x 3 x 3 without the corners, red and white
/// sectors swirling round a white axis.
fn peppermint(g: &mut Grid, c: (f64, f64), y: i32) {
    let (cx, cz) = to_cell(c.0, c.1);
    for j in -1..=1 {
        for k in -1..=1 {
            for i in -1..=1 {
                if i32::abs(i) + i32::abs(j) + i32::abs(k) == 3 {
                    continue;
                }
                // Equator: orthogonal cells red, diagonal white; poles: a white cap with two red
                // arms, turned a quarter between top and bottom, so the stripes swirl.
                let white = match j {
                    0 => i != 0 && k != 0,
                    1 => !(k == 0 && i != 0),
                    _ => !(i == 0 && k != 0),
                };
                g.set(
                    cx + i,
                    y + 1 + j,
                    cz + k,
                    b(if white { WHITE_CONCRETE } else { RED_CONCRETE }),
                );
            }
        }
    }
}

/// A spruce cone dotted with lights and a star on top.
fn tree(g: &mut Grid, c: (f64, f64), y0: i32, y1: i32, r: f64) {
    let hgt = f64::from(y1 - y0);
    blob(g, c, y0, y1 + 1, r, |dx, dy, dz| {
        let d = dx.hypot(dz);
        if dy > hgt {
            return (d < 0.5).then(|| b(GLOWSTONE));
        }
        if dy == 0.0 && d < 0.5 {
            return Some(b(SPRUCE_LOG));
        }
        let rr = r * (1.0 - dy / (hgt + 0.6)) + 0.15;
        if d > rr {
            return None;
        }
        let h = hash((dx * 7.0) as i32, dy as i32, (dz * 7.0) as i32);
        let lit = h.is_multiple_of(3) && d > rr - 1.0;
        Some(if lit {
            b(if h.is_multiple_of(2) {
                GLOWSTONE
            } else {
                SHROOMLIGHT
            })
        } else {
            b(PINE)
        })
    });
}

/// The golden birdcage on the corner balcony, a lantern inside.
fn birdcage(g: &mut Grid, c: (f64, f64), y: i32) {
    blob(g, c, y, y + 5, 1.5, |dx, dy, dz| {
        let d = dx.hypot(dz);
        match dy as i32 {
            0 => Some(b(GOLD_BLOCK)),
            1 if d < 0.5 => Some(b(LANTERN)),
            1..=3 if d > 0.8 => Some(Part::Joined(IRON_BARS)),
            4 => (d < 1.1).then(|| b(GOLD_BLOCK)),
            5 => (d < 0.5).then_some(Part::Joined(IRON_BARS)),
            _ => None,
        }
    });
}

const PENNY: [&str; 5] = ["..HS.", "OOOF.", "O.O.F", "O.OOO", "OOOO."];
const SAFETY: [&str; 4] = ["...H.", "OOSOO", "O.FFO", "OOOOO"];

fn bike_ink(ch: char) -> Option<Part> {
    match ch {
        // Wire wheels and frame, a gilt saddle and lamp.
        'O' | 'F' => Some(Part::Joined(IRON_BARS)),
        'H' | 'S' => Some(b(GOLD_BLOCK)),
        _ => None,
    }
}

fn penny_farthing(g: &mut Grid, s0: f64, y: i32) {
    flat(g, s0, y, 1.5, &PENNY, bike_ink);
}

fn bicycle(g: &mut Grid, s0: f64, y: i32) {
    flat(g, s0, y, 0.5, &SAFETY, bike_ink);
}

/// A pine garland sagging in swags under the frieze, a lantern every metre.
fn garlands(g: &mut Grid) {
    let mut s = 0.25;
    while s < FL + AL + 5.5 {
        let (lx, lz) = on_facade(s, 1.5);
        let (x, z) = to_cell(lx, lz);
        let phase = (s / 2.0).fract();
        let sag = ((phase * std::f64::consts::PI).sin() * 1.6) as i32;
        let y = FRIEZE - sag;
        if g.get(x, y, z).is_none() {
            let lamp = (s * 2.0) as i32 % 2 == 0;
            g.set(x, y, z, b(if lamp { LANTERN } else { PINE }));
        }
        s += 0.5;
    }
}

/// Warm fairy lights tracing the ledges: a lantern on most free ledge tops in front of the street
/// faces (band, sills, balconies, cornices), and invisible light blocks a little out from the walls
/// for the golden wash on the stucco.
fn fairy_lights(g: &mut Grid) {
    let (x0, z0, x1, z1) = model_box();
    let mut add = Vec::new();
    for z in z0..=z1 {
        for x in x0..=x1 {
            let (lx, lz) = to_frame(x, z);
            let sp = spot(lx, lz);
            if !(1..=3).contains(&sp.k) || sp.side == Side::Party || lx < 0.0 {
                continue;
            }
            for y in 2..=ATTIC_CORNICE + 1 {
                if g.get(x, y, z).is_some() {
                    continue;
                }
                let ledge = g
                    .get(x, y - 1, z)
                    .is_some_and(|p| holds_snow(p) && !matches!(p, Part::Block(b) if b == PINE));
                if sp.k <= 2 && ledge && hash(x, y, z) < 900 {
                    add.push((x, y, z, LANTERN));
                } else if sp.k == 3 && y % 4 == 1 && (x + z).rem_euclid(3) == 0 {
                    add.push((x, y, z, LIGHT));
                }
            }
        }
    }
    for (x, y, z, blk) in add {
        g.set(x, y, z, b(blk));
    }
}

// ---------------------------------------------------------------- snow

/// Snow on every top a snow layer can lie on (full blocks, top slabs, upside-down stairs), and a
/// snowy pavement along the street faces.
fn snow(g: &mut Grid) {
    let (x0, z0, x1, z1) = model_box();
    for z in z0..=z1 {
        for x in x0..=x1 {
            let (lx, lz) = to_frame(x, z);
            let sp = spot(lx, lz);
            if sp.side != Side::Party && sp.k >= 1 && sp.k <= 5 && lx >= 0.0 {
                g.cells.entry((x, 0, z)).or_insert(b(POLISHED_ANDESITE));
            }
        }
    }
    let tops: Vec<(i32, i32, i32)> = g
        .cells
        .iter()
        .filter(|(&(x, y, z), &p)| {
            y + 1 < GROUND_Y + HEIGHT && !g.cells.contains_key(&(x, y + 1, z)) && holds_snow(p)
        })
        .map(|(&c, _)| c)
        .collect();
    for (x, y, z) in tops {
        let depth = if y == 0 { 2 } else { 1 };
        g.set(x, y + 1, z, b(SNOW_LAYERS[depth]));
    }
}

fn holds_snow(p: Part) -> bool {
    match p {
        Part::Block(blk) => {
            ![END_ROD, LANTERN, SEA_LANTERN, GLASS, LIGHT].contains(&blk)
                && !SNOW_LAYERS.contains(&blk)
        }
        Part::Slab(_, top) => top,
        Part::Stair(_, _, top) => top,
        Part::Double(_) => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn top(g: &Grid) -> i32 {
        g.cells.keys().map(|c| c.1).max().unwrap()
    }

    #[test]
    fn every_variant_fits_the_plain_height() {
        for d in [Decor::Plain, Decor::Christmas, Decor::ChristmasSnow] {
            let g = grid(d);
            assert_eq!(top(&g) + 1 - GROUND_Y, HEIGHT, "{d:?}");
            assert!(g.cells.keys().all(|&(x, y, z)| x >= 0 && y >= 0 && z >= 0));
            assert!(g.cells.len() < 60_000, "{d:?}: {}", g.cells.len());
            finish(&g);
        }
    }

    #[test]
    fn the_anchor_is_the_middle_of_the_house() {
        let (lx, lz) = (10.5, 4.5);
        let (x, z) = (
            FW.0 + lx * DIR.0 + (lz - D) * NRM.0,
            FW.1 + lx * DIR.1 + (lz - D) * NRM.1,
        );
        assert!(
            (x - ANCHOR_X).abs() < 0.01 && (z - ANCHOR_Z).abs() < 0.01,
            "{x} {z}"
        );
    }

    #[test]
    fn christmas_adds_lights_and_plain_has_none() {
        let lights = |g: &Grid| {
            g.cells.values().filter(|p| matches!(p, Part::Block(b) if [END_ROD, GLOWSTONE, SHROOMLIGHT, SEA_LANTERN, LANTERN].contains(b))).count()
        };
        assert_eq!(lights(&grid(Decor::Plain)), 0);
        let n = lights(&grid(Decor::Christmas));
        assert!(n > 120, "{n} lights");
        let snowy = grid(Decor::ChristmasSnow);
        assert!(
            snowy
                .cells
                .values()
                .filter(|p| matches!(p, Part::Block(b) if SNOW_LAYERS.contains(b)))
                .count()
                > 300
        );
    }
}
