//! Sultan Ahmed Mosque, the Blue Mosque (Istanbul, Q80541), at one block per metre, x east, y up, z south.
//!
//! The mosque is turned 44.3 degrees: its long axis runs from the forecourt in the north-west to the
//! prayer hall and qibla wall in the south-east (OSM relation 18055570). Every part is described in a
//! local frame (`u` along that axis towards the qibla, `v` across it) and each model cell is sampled
//! back into it, so the walls, domes and minarets keep their true proportions on the diagonal.
//!
//! Dimensions (Wikipedia, Wikidata, OSM footprint): footprint 113 x 64 m; prayer hall 64 x 72 m
//! with its porch; central dome 23.5 m across and 43 m high inside, carried by four 5 m piers and
//! four semi-domes plus corner domes; six pencil minarets (four of 64 m with three balconies at the
//! hall corners, two with two balconies at the forecourt corners); a forecourt as wide as the hall,
//! ringed by a domed arcade (30 small domes) around an ablution fountain.

use std::f64::consts::PI;

use super::kit::{turn as turn_grid, *};

/// Point on the ground the model anchor is pinned to (centre of the OSM footprint).
pub const LAT: f64 = 41.005409;
pub const LON: f64 = 28.976644;
/// OSM elements the model replaces besides those tagged `wikidata=Q80541`.
pub const OSM_IDS: &[(&str, u64)] = &[];
/// Model XZ that lands on (`LAT`, `LON`).
pub const ANCHOR_X: f64 = 64.0;
pub const ANCHOR_Z: f64 = 64.0;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 66.0;
pub const SUPPRESS_HALF_Z: f64 = 66.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 67;
pub const HEIGHT: i32 = 64;

/// Model grid size and the turn of the long axis from east towards south.
const SIZE: i32 = 134;
const CENTRE: f64 = 67.0;
const AXIS_DEG: f64 = 44.3;

/// Layers: paving at ground level, walls from the layer above.
const FLOOR: i32 = 1;
const WALL_BASE: i32 = 2;
/// Top layer of the hall walls; the lead roof deck lies on it and the domes spring from the next layer.
const DECK: i32 = 20;
const SPRING: i32 = 21;

// Local frame (m): forecourt end, hall and its porch along `u`, half width across `v`.
const HALF_LEN: f64 = 56.3;
const HALF_W: f64 = 32.0;
const HALL_CU: f64 = 24.2;
const HALL_HALF: f64 = 32.0;
const HALL_FRONT: f64 = HALL_CU - HALL_HALF;
const PORTICO_DEPTH: f64 = 5.0;
const ARCADE: f64 = 8.5;
const WALL_T: i32 = 3;
const BAY: f64 = 8.0;

// Dome system (m) in the hall frame.
const DOME_R: f64 = 11.75;
const PIER: f64 = DOME_R + 2.5;
const SHELL: f64 = 1.3;
const TOWER_TOP: i32 = 29;
const DRUM_TOP: i32 = 35;
const DRUM_WINDOWS: f64 = 28.0;
const CAP_SPRING: i32 = 36;
const CAP_RISE: f64 = 8.5;
const CORNER_R: f64 = 6.0;
const CORNER_CENTRES: [(f64, f64); 4] =
    [(21.0, 21.0), (-21.0, 21.0), (21.0, -21.0), (-21.0, -21.0)];

const ARCADE_DECK: i32 = 10;
const COURT_C: (f64, f64) = (-28.0, 0.0);

const MAIN: Block = POLISHED_DIORITE;
const PILASTER: Block = CALCITE;
const BAND: Block = SMOOTH_SANDSTONE;
const TRIM: Block = SMOOTH_QUARTZ;
const GLAZING: Block = LIGHT_BLUE_STAINED_GLASS;
const LEAD: Skin = Skin {
    full: POLISHED_ANDESITE,
    slab: POLISHED_ANDESITE_SLAB,
};

/// Block and matching slab a lead dome is laid in.
struct Skin {
    full: Block,
    slab: Block,
}

/// A minaret at a local position: podium top, balcony layers, cone base and tip layers.
struct Minaret {
    u: f64,
    v: f64,
    podium: i32,
    balconies: &'static [i32],
    cone: i32,
    tip: i32,
}

const HALL_BALCONIES: &[i32] = &[26, 38, 48];
const COURT_BALCONIES: &[i32] = &[27, 40];
const MINARETS: [Minaret; 6] = [
    // Hall corners: three balconies, 64 m.
    Minaret {
        u: HALL_FRONT + 3.6,
        v: -28.4,
        podium: 11,
        balconies: HALL_BALCONIES,
        cone: 54,
        tip: 64,
    },
    Minaret {
        u: HALL_FRONT + 3.6,
        v: 28.4,
        podium: 11,
        balconies: HALL_BALCONIES,
        cone: 54,
        tip: 64,
    },
    Minaret {
        u: HALL_CU + HALL_HALF - 3.6,
        v: -28.4,
        podium: 11,
        balconies: HALL_BALCONIES,
        cone: 54,
        tip: 64,
    },
    Minaret {
        u: HALL_CU + HALL_HALF - 3.6,
        v: 28.4,
        podium: 11,
        balconies: HALL_BALCONIES,
        cone: 54,
        tip: 64,
    },
    // Outer forecourt corners: two balconies.
    Minaret {
        u: -HALF_LEN + 4.5,
        v: -27.5,
        podium: 11,
        balconies: COURT_BALCONIES,
        cone: 48,
        tip: 58,
    },
    Minaret {
        u: -HALF_LEN + 4.5,
        v: 27.5,
        podium: 11,
        balconies: COURT_BALCONIES,
        cone: 48,
        tip: 58,
    },
];

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    for x in 0..SIZE {
        for z in 0..SIZE {
            let (u, v) = local(x, z);
            foundation(&mut g, x, z, u, v);
            forecourt(&mut g, x, z, u, v);
            hall(&mut g, x, z, u - HALL_CU, v);
            for m in &MINARETS {
                minaret(&mut g, x, z, u - m.u, v - m.v, m);
            }
        }
    }
    finials(&mut g);
    let (turned, _) = turn_grid(&g, AXIS_DEG, (CENTRE, CENTRE));
    finish(&turned)
}

/// Local `(u, v)` of a model cell centre.
fn local(x: i32, z: i32) -> (f64, f64) {
    let (dx, dz) = (f64::from(x) + 0.5 - CENTRE, f64::from(z) + 0.5 - CENTRE);
    (dx, dz)
}

/// Model cell holding a local point.
fn cell(u: f64, v: f64) -> (i32, i32) {
    ((CENTRE + u).floor() as i32, (CENTRE + v).floor() as i32)
}

/// Angle of a point round an axis as a fraction of a turn, 0 to 1.
fn turn(a: f64, b: f64) -> f64 {
    b.atan2(a).rem_euclid(2.0 * PI) / (2.0 * PI)
}

/// Stone foundation under the whole site and the paving of the forecourt and hall floor.
fn foundation(g: &mut Grid, x: i32, z: i32, u: f64, v: f64) {
    if u.abs() > HALF_LEN + 1.0 || v.abs() > HALF_W + 1.0 {
        return;
    }
    g.set(x, 0, z, b(STONE_BRICKS));
    let apron = u.abs() > HALF_LEN || v.abs() > HALF_W;
    let checker = ((u / 4.0).floor() as i32 + (v / 4.0).floor() as i32) & 1 == 0;
    let paving = if apron {
        STONE_BRICKS
    } else if checker {
        SMOOTH_STONE
    } else {
        POLISHED_ANDESITE
    };
    g.set(x, FLOOR, z, b(paving));
}

// ---------------------------------------------------------------------------------------------
// Prayer hall
// ---------------------------------------------------------------------------------------------

/// One column of the hall in its own frame (`hu` along the axis, `hv` across), centred on the dome.
fn hall(g: &mut Grid, x: i32, z: i32, hu: f64, hv: f64) {
    let edge = hu.abs().max(hv.abs());
    if edge <= HALL_HALF {
        let d = (HALL_HALF - edge) as i32;
        if d < WALL_T {
            let along_v = hu.abs() >= hv.abs();
            let s = if along_v { hv } else { hu };
            walls(g, x, z, d, s, along_v && hu < 0.0);
        }
        if d < WALL_T || !under_dome(hu, hv) {
            g.set(x, DECK, z, b(SMOOTH_STONE));
        }
    }
    piers(g, x, z, hu, hv);
    central_tower(g, x, z, hu, hv);
    domes(g, x, z, hu, hv);
}

/// A wall column `d` cells in from the outer face; `s` runs along the wall, `front` marks the forecourt face.
fn walls(g: &mut Grid, x: i32, z: i32, d: i32, s: f64, front: bool) {
    for y in WALL_BASE..=DECK {
        if let Some(p) = wall_block(d, y, s, front) {
            g.set(x, y, z, p);
        }
    }
    // Parapet slab, and a pinnacle over every pilaster.
    if d == 0 {
        let off = ((s + HALL_HALF).rem_euclid(BAY) - BAY / 2.0).abs();
        if off > 3.4 {
            g.set(x, DECK + 1, z, b(PILASTER));
            g.set(x, DECK + 2, z, Part::Slab(POLISHED_ANDESITE_SLAB, false));
        } else {
            g.set(x, DECK + 1, z, Part::Slab(SMOOTH_STONE_SLAB, false));
        }
    }
}

/// The block of the hall wall at depth `d`, layer `y` and bay position `s`: two tiers of recessed
/// arched windows between pilasters, string courses and a sandstone cornice.
fn wall_block(d: i32, y: i32, s: f64, front: bool) -> Option<Part> {
    let off = ((s + HALL_HALF).rem_euclid(BAY) - BAY / 2.0).abs();
    let niche = off < 2.0;
    let window = off < 1.0;
    // Great portal in the middle of the forecourt face.
    if front && s.abs() < 2.6 && (WALL_BASE..=13).contains(&y) {
        let narrow = y >= 11 && s.abs() > 1.4;
        if d <= 1 && !narrow {
            return None;
        }
        if d == 2 {
            return Some(b(GLAZING));
        }
    }
    let tier = if (3..=9).contains(&y) {
        Some((3, 9))
    } else if (13..=18).contains(&y) {
        Some((13, 18))
    } else {
        None
    };
    if let Some((lo, hi)) = tier {
        let recessed = if y == hi { window } else { niche };
        if recessed {
            if d == 0 {
                return None;
            }
            if window && y > lo && d <= 2 {
                return Some(b(GLAZING));
            }
        }
    }
    let block = if y == WALL_BASE {
        SMOOTH_STONE
    } else if y == 11 || y == 12 || y == DECK - 1 {
        BAND
    } else if off > 3.0 {
        PILASTER
    } else {
        MAIN
    };
    Some(b(block))
}

/// Whether a roof point lies inside a dome opening (central dome, semi-domes, corner domes).
fn under_dome(hu: f64, hv: f64) -> bool {
    let near = |cu: f64, cv: f64, r: f64| (hu - cu).hypot(hv - cv) < r;
    near(0.0, 0.0, DOME_R)
        || near(0.0, DOME_R, DOME_R)
        || near(0.0, -DOME_R, DOME_R)
        || near(DOME_R, 0.0, DOME_R)
        || near(-DOME_R, 0.0, DOME_R)
        || CORNER_CENTRES
            .iter()
            .any(|&(cu, cv)| near(cu, cv, CORNER_R))
}

/// The four round piers ("elephant feet") from floor to roof, under the central tower.
fn piers(g: &mut Grid, x: i32, z: i32, hu: f64, hv: f64) {
    let (pu, pv) = (hu.abs() - 14.25, hv.abs() - 14.25);
    if pu.hypot(pv) < 2.5 {
        for y in WALL_BASE..DECK {
            g.set(x, y, z, b(TRIM));
        }
    }
}

/// The block between roof and drum that holds up the dome: four piers joined by pendentives, with
/// semicircular arches opening into the semi-domes, then the windowed drum and the turrets.
fn central_tower(g: &mut Grid, x: i32, z: i32, hu: f64, hv: f64) {
    let r = hu.hypot(hv);
    if hu.abs() <= PIER && hv.abs() <= PIER && r >= DOME_R {
        for y in SPRING..=TOWER_TOP {
            let h = f64::from(y) + 0.5 - f64::from(SPRING);
            let arch = |across: f64, along: f64| {
                across.abs() < DOME_R
                    && along.abs() >= DOME_R
                    && h < (DOME_R * DOME_R - across * across).sqrt()
            };
            if !arch(hu, hv) && !arch(hv, hu) {
                g.set(x, y, z, b(MAIN));
            }
        }
    }
    // Drum: a ring of 28 windows under the dome's skirt.
    if (DOME_R * DOME_R..(DOME_R + 1.0).powi(2)).contains(&(r * r)) {
        let bin = turn(hu, hv) * DRUM_WINDOWS;
        let slot = bin - bin.floor();
        for y in (TOWER_TOP + 1)..=DRUM_TOP {
            let glass = (TOWER_TOP + 3..DRUM_TOP).contains(&y) && (0.2..0.8).contains(&slot);
            let block = if glass {
                GLAZING
            } else if y == DRUM_TOP || y == TOWER_TOP + 1 {
                BAND
            } else {
                MAIN
            };
            g.set(x, y, z, b(block));
        }
    }
    // Turrets on the piers: round, with a small lead cone each.
    let tr = (hu.abs() - 14.25).hypot(hv.abs() - 14.25);
    for y in (TOWER_TOP + 1)..=(CAP_SPRING + 5) {
        let reach = if y <= CAP_SPRING {
            2.4
        } else {
            2.4 * (1.0 - f64::from(y - CAP_SPRING) / 6.0)
        };
        if tr < reach {
            let block = if y == CAP_SPRING {
                BAND
            } else if y < CAP_SPRING {
                MAIN
            } else {
                POLISHED_ANDESITE
            };
            g.set(x, y, z, b(block));
        }
    }
}

/// Central dome, four semi-domes and four corner domes.
fn domes(g: &mut Grid, x: i32, z: i32, hu: f64, hv: f64) {
    // Central dome: a shallow cap whose rim meets the drum.
    let rc = (DOME_R * DOME_R + CAP_RISE * CAP_RISE) / (2.0 * CAP_RISE);
    let cy = f64::from(CAP_SPRING) + CAP_RISE - rc;
    shell(
        g,
        x,
        z,
        hu * hu + hv * hv,
        cy,
        rc,
        rc + SHELL,
        CAP_SPRING,
        &LEAD,
    );
    // Semi-domes on the four sides, hemispheres whose flat side meets the central square.
    for (cu, cv, ou, ov) in [
        (0.0, DOME_R, 0.0, 1.0),
        (0.0, -DOME_R, 0.0, -1.0),
        (DOME_R, 0.0, 1.0, 0.0),
        (-DOME_R, 0.0, -1.0, 0.0),
    ] {
        let (du, dv) = (hu - cu, hv - cv);
        if du * ou + dv * ov >= 0.0 {
            shell(
                g,
                x,
                z,
                du * du + dv * dv,
                f64::from(SPRING),
                DOME_R,
                DOME_R + SHELL,
                SPRING,
                &LEAD,
            );
            // A ring of small windows low in the semi-dome.
            let t = turn(
                du * ov.abs() + dv * ou.abs(),
                -(du * ou.abs() + dv * ov.abs()),
            ) * 2.0
                * 14.0;
            for y in SPRING + 3..=SPRING + 4 {
                if (0.25..0.75).contains(&(t - t.floor()))
                    && g.get(x, y, z).is_some()
                    && du * du + dv * dv < (DOME_R + 1.0).powi(2)
                {
                    g.set(x, y, z, b(GLAZING));
                }
            }
        }
    }
    for (cu, cv) in CORNER_CENTRES {
        let (du, dv) = (hu - cu, hv - cv);
        shell(
            g,
            x,
            z,
            du * du + dv * dv,
            f64::from(SPRING),
            CORNER_R,
            CORNER_R + SHELL,
            SPRING,
            &LEAD,
        );
    }
}

/// One column of a spherical shell centred `cy` high: laid in blocks with half-block slabs on top.
#[allow(clippy::too_many_arguments)]
fn shell(
    g: &mut Grid,
    x: i32,
    z: i32,
    d2: f64,
    cy: f64,
    ri: f64,
    ro: f64,
    y_min: i32,
    skin: &Skin,
) {
    if d2 >= ro * ro {
        return;
    }
    let top = cy + (ro * ro - d2).sqrt();
    let bottom = if d2 < ri * ri {
        cy + (ri * ri - d2).sqrt()
    } else {
        f64::from(y_min)
    }
    .max(f64::from(y_min));
    let mut last = None;
    for y in y_min.. {
        if f64::from(y) + 0.5 > top {
            break;
        }
        if f64::from(y) + 0.5 >= bottom {
            g.set(x, y, z, b(skin.full));
            last = Some(y);
        }
    }
    if let Some(l) = last {
        let frac = top - f64::from(l);
        if frac < 0.75 {
            g.set(x, l, z, Part::Slab(skin.slab, false));
        } else if frac >= 1.25 {
            g.set(x, l + 1, z, Part::Slab(skin.slab, false));
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Forecourt, arcade and fountain
// ---------------------------------------------------------------------------------------------

/// Forecourt arcade on three sides, the hall's porch on the fourth, and the fountain.
fn forecourt(g: &mut Grid, x: i32, z: i32, u: f64, v: f64) {
    let nw_in = -HALF_LEN + ARCADE;
    let porch_u = HALL_FRONT - PORTICO_DEPTH;
    if (-HALF_LEN..=HALL_FRONT).contains(&u) && v.abs() <= HALF_W {
        let nw = u < nw_in;
        let side = v.abs() > HALF_W - ARCADE && u < porch_u;
        if nw || side {
            arcade(g, x, z, u, v, nw_in);
        } else if u >= porch_u {
            porch(g, x, z, u, v, porch_u);
        }
    }
    fountain(g, x, z, u - COURT_C.0, v - COURT_C.1);
}

/// Height (layers above the wall base) of the arch opening at distance `dd` from a column.
fn arch_open(dd: f64) -> i32 {
    if dd < 0.6 {
        0
    } else if dd < 1.5 {
        4
    } else if dd < 2.5 {
        5
    } else {
        6
    }
}

/// A colonnade column: quartz piers with stepped round arches, a sandstone course on top.
fn colonnade(g: &mut Grid, x: i32, z: i32, dd: f64) {
    let open = arch_open(dd);
    for y in WALL_BASE..ARCADE_DECK {
        if y < WALL_BASE + open {
            continue;
        }
        let block = if open == 0 && y < ARCADE_DECK - 1 {
            TRIM
        } else if y == ARCADE_DECK - 1 {
            BAND
        } else {
            MAIN
        };
        g.set(x, y, z, b(block));
    }
}

/// Arcade column: outer wall with barred windows, an inner colonnade of arches, roof deck and domes.
fn arcade(g: &mut Grid, x: i32, z: i32, u: f64, v: f64, nw_in: f64) {
    let dn = u + HALF_LEN;
    let ds = HALF_W - v.abs();
    let nw_face = dn < ds;
    let (outer, s, pitch, origin) = if nw_face {
        (dn, v, 6.4, -HALF_W)
    } else {
        (ds, u, 7.02, nw_in)
    };
    let pos = (s - origin).rem_euclid(pitch);
    let dd = pos.min(pitch - pos);
    if outer < 2.0 {
        let window_zone = (pitch / 2.0 - dd).abs() < 0.9 || dd > pitch / 2.0 - 0.9;
        for y in WALL_BASE..ARCADE_DECK {
            let window = window_zone && (4..=7).contains(&y);
            if window && outer < 1.0 {
                continue;
            }
            let block = if window {
                GLAZING
            } else if y == ARCADE_DECK - 1 || y == WALL_BASE {
                BAND
            } else {
                MAIN
            };
            g.set(x, y, z, b(block));
        }
    }
    // Inner colonnade line, facing the open court (not in the two outer corners).
    let inner_nw = nw_face && dn >= ARCADE - 1.0 && v.abs() <= HALF_W - ARCADE;
    let inner_side = !nw_face && ds >= ARCADE - 1.0 && u >= nw_in;
    if inner_nw || inner_side {
        colonnade(g, x, z, dd);
    }
    g.set(x, ARCADE_DECK, z, b(SMOOTH_STONE));
    // Small lead domes along the middle of the arcade.
    let mid = HALF_W - ARCADE / 2.0;
    let mut spot = |cu: f64, cv: f64| {
        let (du, dv) = (u - cu, v - cv);
        shell(
            g,
            x,
            z,
            du * du + dv * dv,
            f64::from(ARCADE_DECK + 1),
            2.0,
            3.3,
            ARCADE_DECK + 1,
            &LEAD,
        );
    };
    for k in 0..10 {
        spot(-HALF_LEN + ARCADE / 2.0, -HALF_W + 3.2 + 6.4 * f64::from(k));
    }
    for k in 0..5 {
        let cu = nw_in + 3.51 + 7.02 * f64::from(k);
        spot(cu, mid);
        spot(cu, -mid);
    }
}

/// The hall's porch: a colonnade of arches on the court side under ten small domes.
fn porch(g: &mut Grid, x: i32, z: i32, u: f64, v: f64, porch_u: f64) {
    g.set(x, ARCADE_DECK, z, b(SMOOTH_STONE));
    if u - porch_u < 1.0 {
        let pos = (v + HALF_W).rem_euclid(6.4);
        colonnade(g, x, z, pos.min(6.4 - pos));
    }
    let cu = porch_u + PORTICO_DEPTH / 2.0;
    for k in 0..10 {
        let (du, dv) = (u - cu, v + HALF_W - 3.2 - 6.4 * f64::from(k));
        shell(
            g,
            x,
            z,
            du * du + dv * dv,
            f64::from(ARCADE_DECK + 1),
            1.7,
            2.9,
            ARCADE_DECK + 1,
            &LEAD,
        );
    }
}

/// The ablution fountain: a basin, six columns and a small conical roof.
fn fountain(g: &mut Grid, x: i32, z: i32, du: f64, dv: f64) {
    let r = du.hypot(dv);
    if r < 4.6 {
        g.set(x, WALL_BASE, z, Part::Slab(SMOOTH_STONE_SLAB, false));
    }
    if (3.0..3.7).contains(&r) {
        g.set(x, WALL_BASE, z, b(POLISHED_DIORITE));
    }
    if r < 3.0 {
        g.set(x, WALL_BASE, z, b(WATER));
    }
    if r < 0.9 {
        g.set(x, WALL_BASE, z, b(POLISHED_DIORITE));
        g.set(x, WALL_BASE + 1, z, b(POLISHED_DIORITE));
        g.set(x, WALL_BASE + 2, z, b(WATER));
    }
    let a = turn(du, dv) * 6.0;
    if (3.0..3.9).contains(&r) && (a - a.round()).abs() * 2.0 * PI * r / 6.0 < 0.7 {
        for y in WALL_BASE + 1..=WALL_BASE + 4 {
            g.set(x, y, z, b(TRIM));
        }
    }
    for (k, reach) in [4.3, 3.3, 2.3, 1.3, 0.6].into_iter().enumerate() {
        if r < reach {
            g.set(x, WALL_BASE + 5 + k as i32, z, b(POLISHED_ANDESITE));
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Minarets
// ---------------------------------------------------------------------------------------------

/// One column of a minaret in its own frame: square podium, fluted pencil shaft, balconies with
/// corbels and railings, lead cone.
fn minaret(g: &mut Grid, x: i32, z: i32, du: f64, dv: f64, m: &Minaret) {
    let r = du.hypot(dv);
    if r > 5.0 {
        return;
    }
    let sq = du.abs().max(dv.abs());
    let flute = ((turn(du, dv) * 16.0).floor() as i32) & 1 == 0;
    if sq < 3.5 {
        for y in WALL_BASE..=m.podium {
            let block = if y == m.podium {
                BAND
            } else if y == WALL_BASE || (y - WALL_BASE) % 4 == 0 {
                SMOOTH_STONE
            } else {
                MAIN
            };
            g.set(x, y, z, b(block));
        }
    }
    let shaft_r = |y: i32| 2.9 - 1.2 * f64::from(y - m.podium) / f64::from(m.cone - m.podium);
    for y in (m.podium + 1)..m.cone {
        if r < shaft_r(y) {
            g.set(x, y, z, b(if flute { TRIM } else { MAIN }));
        }
    }
    for &yb in m.balconies {
        balcony(g, x, z, du, dv, yb, shaft_r(yb));
    }
    // Lead cone with a slight eave, topped by the gilded alem.
    let span = f64::from(m.tip - 2 - m.cone);
    for y in m.cone..=m.tip {
        if y < m.tip - 2 {
            let reach = (shaft_r(m.cone) + 0.5) * (1.0 - f64::from(y - m.cone) / span);
            if r < reach || r < 0.6 {
                g.set(x, y, z, b(POLISHED_ANDESITE));
            }
        } else if r < 0.6 {
            g.set(x, y, z, b(GOLD_BLOCK));
        }
    }
}

/// A minaret balcony at layer `yb`: slab, stepped corbels below, railing above.
fn balcony(g: &mut Grid, x: i32, z: i32, du: f64, dv: f64, yb: i32, shaft: f64) {
    let r = du.hypot(dv);
    if r < 3.7 {
        g.set(x, yb, z, b(CALCITE));
    }
    let toward = if du.abs() > dv.abs() {
        if du > 0.0 {
            Dir::W
        } else {
            Dir::E
        }
    } else if dv > 0.0 {
        Dir::N
    } else {
        Dir::S
    };
    if r >= shaft - 0.2 && r < 3.6 {
        g.set(x, yb - 1, z, hung(SMOOTH_SANDSTONE_STAIRS, toward));
    }
    if r >= shaft - 0.2 && r < 3.0 {
        g.set(x, yb - 2, z, hung(SMOOTH_SANDSTONE_STAIRS, toward));
    }
    if (3.2..3.7).contains(&r) {
        g.set(x, yb + 1, z, Part::Joined(IRON_BARS));
    }
}

/// Gilded finials: the central alem and the tips of the corner domes and turrets.
fn finials(g: &mut Grid) {
    let (cx, cz) = cell(HALL_CU, 0.0);
    let apex = CAP_SPRING + CAP_RISE as i32 + 2;
    for y in apex..apex + 5 {
        g.set(cx, y, cz, b(GOLD_BLOCK));
    }
    // Gilded ball low on the pole.
    for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        g.set(cx + dx, apex + 1, cz + dz, b(GOLD_BLOCK));
    }
    for (cu, cv) in CORNER_CENTRES {
        let (px, pz) = cell(HALL_CU + cu, cv);
        g.set(px, SPRING + CORNER_R as i32 + 2, pz, b(GOLD_BLOCK));
    }
    for (du, dv) in [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
        let (px, pz) = cell(HALL_CU + 14.25 * du, 14.25 * dv);
        for y in CAP_SPRING + 5..CAP_SPRING + 8 {
            g.set(px, y, pz, b(GOLD_BLOCK));
        }
    }
}
