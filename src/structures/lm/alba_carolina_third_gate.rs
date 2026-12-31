//! Third Gate of the Alba Carolina citadel (Poarta a III-a, Alba Iulia; no Wikidata item, placeholder
//! Q999000301) at one block per metre, x east, y up, z south.
//!
//! Main entrance of the Vauban fortress (Giovanni Morando Visconti, gate 1715-1728), built as a Roman
//! triumphal arch with three round-headed passages (large central carriageway, two small pedestrian
//! ones), paired rusticated pilasters, a Doric frieze with trophies, a two-headed eagle on the front
//! cornice, relief panels over the side passages, a concave-sided edicule with an inscription cartouche
//! and, on top, the equestrian statue of Charles VI with trophy groups on the corners. The inner (city)
//! face carries four atlantes under the entablature. Sources: ro/en Wikipedia (Cetatea Alba Carolina),
//! infocons.ro, adevarul.ro; shape and proportions from Commons photos "Alba Iulia Poarta a III-a a
//! Cetatii (1)/(6)/(9)/(12)/(14)", "Poarta a III-a a Cetatii Alba Carolina.JPG" and "Alba Iulia - Poarta a
//! III-a, Cetatea Alba Carolina" (front, three-quarter, close-ups, inner reliefs). No source gives
//! heights: the 19 m total, 9 m cornice and 5 m central opening are estimates (est.) read off the photos.
//! Footprint 5.9 x 17.6 m (OSM way 216878111; 150 m2 in the tender notice). Built square (long axis
//! +x, exterior face at -z, city face at +z), then turned onto the OSM bearing with `kit::turn`.

use super::kit::*;

/// Point on the ground the model anchor is pinned to (centroid of OSM way 216878111).
pub const LAT: f64 = 46.0671153;
pub const LON: f64 = 23.574575;
/// OSM elements the model replaces: the gate way has no wikidata tag.
pub const OSM_IDS: &[(&str, u64)] = &[("way", 216878111)];
/// Model XZ that lands on (`LAT`, `LON`).
pub const ANCHOR_X: f64 = 8.0;
pub const ANCHOR_Z: f64 = 10.0;
/// Model layer at ground level (the bridge approach surface) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 0;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
/// Foundation layers carried below the plinth so the lower east edge does not float.
pub const GROUND_OVERLAP: i32 = 2;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 10.0;
pub const SUPPRESS_HALF_Z: f64 = 10.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 12;
pub const HEIGHT: i32 = 19;

/// Turn of the long axis, clockwise seen from above (east toward south): OSM long walls at 103.4 degrees.
const TURN_DEG: f64 = 103.4;
/// Frame offsets: cell `gx = u + OFF_X` for `u` in -9..=9 along the front, `gz = zc + OFF_Z` for the depth `zc` 0..=5
/// (exterior face at `zc` 0, city face at 5; cornice and atlantes project to -1 and 6).
const OFF_X: i32 = 12;
const OFF_Z: i32 = 2;
/// Pivot of the turn (cell coordinates): 2 m north of the model middle, so the model sits that much further along the
/// outline axis (the OSM strip runs 1.1 m further south of its centroid than north).
const PIVOT: (f64, f64) = (10.5, 5.0);

// Stone (photos: pale grey pilasters in rusticated courses, whitish walls, white sculpture): polished diorite,
// smooth quartz, quartz; the eagle and shield one tone darker.
const PIER: Block = POLISHED_DIORITE;
const WALL: Block = SMOOTH_QUARTZ;
const TRIM: Block = CHISELED_QUARTZ_BLOCK;
const FLOOR: Block = SMOOTH_STONE;
const WHITE: Block = QUARTZ_BLOCK;
const WHITE_SLAB: Block = SMOOTH_QUARTZ_SLAB;
const DARK: Block = SMOOTH_STONE;

// Layers: floor/road 0, shafts 1..=6, architrave 7, frieze 8, cornice 9, edicule 10..=13 (top layer = pedestal), statue 14..=18.
const SHAFT_TOP: i32 = 6;
const ARCHITRAVE: i32 = 7;
const FRIEZE: i32 = 8;
const CORNICE: i32 = 9;
const EDICULE: i32 = 10;
/// Springing line (m above the floor layer's bottom) and radius of the round central arch: 5 m wide, 5 m clear.
const SPRING: f64 = 4.0;
const RADIUS: f64 = 2.5;
/// Atlantes on the city face, in front of the pilasters.
const ATLANTES: [i32; 4] = [-8, -3, 3, 8];

fn gx(u: i32) -> i32 {
    u + OFF_X
}

fn gz(zc: i32) -> i32 {
    zc + OFF_Z
}

fn put(g: &mut Grid, u: i32, y: i32, zc: i32, part: Part) {
    g.set(gx(u), y, gz(zc), part);
}

/// Whether the cell column `u` at layer `y` lies in one of the three passages.
fn opening(u: i32, y: i32) -> bool {
    let au = u.abs();
    if au <= 2 && y >= 1 {
        return y < 4 || f64::from(au).hypot(f64::from(y) + 0.5 - SPRING) < RADIUS;
    }
    (5..=6).contains(&au) && (1..=3).contains(&y)
}

/// Ring of arch stones round the central opening (projects like a pilaster).
fn archivolt(u: i32, y: i32) -> bool {
    let d = f64::from(u.abs()).hypot(f64::from(y) + 0.5 - SPRING);
    u.abs() <= 2 && y >= 4 && (RADIUS..RADIUS + 1.0).contains(&d)
}

/// How many cells the face at layer `y`, column `u` is cut back from the full depth (0 = pilaster plane).
fn carve(u: i32, y: i32) -> i32 {
    if y == 1 {
        return 0;
    }
    match u.abs() {
        // Outer pier: pilaster, narrow groove, pilaster.
        7 | 9 => 0,
        8 => 1,
        // Inner pier beside the central arch.
        3 | 4 => 0,
        // Side bays: arch hood over the small passage, recessed relief panel above it.
        5 | 6 => match y {
            4 => 0,
            5 | 6 => 2,
            _ => 1,
        },
        _ => i32::from(!archivolt(u, y)),
    }
}

/// Block on a face cell of column `u`, layer `y`, cut back `c` cells.
fn face_block(u: i32, y: i32, c: i32) -> Block {
    if archivolt(u, y) {
        // Keystone on the axis, voussoirs otherwise.
        return if u == 0 { TRIM } else { PIER };
    }
    match c {
        0 => match (u.abs(), y) {
            (5 | 6, 4) => TRIM,
            (_, 1) => WALL,
            (_, SHAFT_TOP) => TRIM,
            _ if y % 2 == 1 => PIER,
            _ => WALL,
        },
        2 => PIER,
        _ => WALL,
    }
}

/// Raised relief on the 2 x 2 panel over each side passage (rows from the top).
const RELIEF: [&str; 2] = [".X", "XX"];

/// The gate in its own square frame, before the turn.
fn model() -> Grid {
    let mut g = Grid::default();
    floor(&mut g);
    shafts(&mut g);
    entablature(&mut g);
    atlantes(&mut g);
    edicule(&mut g);
    corner_groups(&mut g);
    statue(&mut g);
    g
}

pub fn build() -> PalettizedSchematic {
    let (turned, _) = turn(&model(), TURN_DEG, PIVOT);
    finish(&turned)
}

/// Ground course: footing and passage floors (road material), plus the atlantes' footing.
fn floor(g: &mut Grid) {
    for u in -9..=9 {
        for zc in 0..=5 {
            put(g, u, 0, zc, b(FLOOR));
        }
    }
    for u in ATLANTES {
        put(g, u, 0, 6, b(FLOOR));
    }
}

/// Piers, bays and the wall over the arches from the plinth to the capitals, with the three passages.
fn shafts(g: &mut Grid) {
    for u in -9..=9 {
        for y in 1..=SHAFT_TOP {
            if opening(u, y) {
                continue;
            }
            let c = carve(u, y);
            for zc in c..=5 - c {
                let skin = zc == c || zc == 5 - c;
                let block = if skin { face_block(u, y, c) } else { WALL };
                put(g, u, y, zc, b(block));
            }
            // Raised relief standing out of the panel back on both faces.
            if (5..=6).contains(&u.abs()) && c == 2 {
                let row = RELIEF[(SHAFT_TOP - y) as usize].as_bytes();
                if row[usize::from(u.abs() == 6)] == b'X' {
                    put(g, u, y, 1, b(WHITE));
                    put(g, u, y, 4, b(WHITE));
                }
            }
        }
    }
}

/// Architrave, Doric frieze with trophy metopes, projecting cornice, front eagle and city-face shield.
fn entablature(g: &mut Grid) {
    for u in -9..=9 {
        for zc in 0..=5 {
            put(g, u, ARCHITRAVE, zc, b(WALL));
            let metope = (u + 9) % 3 == 0 && (zc == 0 || zc == 5);
            put(g, u, FRIEZE, zc, b(if metope { TRIM } else { WALL }));
            put(g, u, CORNICE, zc, b(WALL));
        }
        for zc in [-1, 6] {
            put(g, u, CORNICE, zc, Part::Slab(POLISHED_DIORITE_SLAB, true));
        }
    }
    // Capitals above the atlantes carry the entablature on the city face.
    for u in ATLANTES {
        put(g, u, ARCHITRAVE, 6, b(TRIM));
    }
    // Crowned two-headed eagle over the central arch, wings spread along the frieze.
    for u in -1..=1 {
        put(g, u, ARCHITRAVE, -1, b(DARK));
    }
    for u in -3..=3 {
        put(g, u, FRIEZE, -1, b(DARK));
    }
    // Shield with the emperor's emblem on the ogee cornice of the city face.
    for u in -1..=1 {
        put(g, u, FRIEZE, 6, b(DARK));
    }
    put(g, 0, ARCHITRAVE, 6, b(DARK));
}

/// Four atlantes on the city face: plinth, legs, torso, head with raised arms under the capital.
fn atlantes(g: &mut Grid) {
    for u in ATLANTES {
        put(g, u, 1, 6, b(WALL));
        for y in 2..=3 {
            put(g, u, y, 6, Part::Joined(STONE_BRICK_WALL));
        }
        for y in 4..=6 {
            put(g, u, y, 6, b(WHITE));
        }
        for s in [-1, 1] {
            put(g, u + s, 6, 6, Part::Slab(WHITE_SLAB, false));
        }
    }
}

/// Concave-sided edicule on the cornice: widest at the base, slab-stepped flanks, shallower at the top,
/// with the inscription cartouche (recessed).
fn edicule(g: &mut Grid) {
    // Half width (full blocks) per layer; the next cell out is a bottom slab for the curve.
    for (i, full) in [5_i32, 4, 3, 1].into_iter().enumerate() {
        let y = EDICULE + i as i32;
        for u in -full - 1..=full + 1 {
            let slab = u.abs() > full;
            for zc in 1..=4 {
                // The upper layers are shallower: front and rear rows are upper slabs on the third,
                // and the pedestal keeps the full depth only on the axis block row.
                let edge = y == EDICULE + 2 && (zc == 1 || zc == 4);
                let part = match (slab, edge) {
                    (false, false) => b(WHITE),
                    (false, true) => Part::Slab(WHITE_SLAB, true),
                    (true, _) => Part::Slab(WHITE_SLAB, false),
                };
                put(g, u, y, zc, part);
            }
        }
    }
    for u in -1..=1 {
        for zc in [1, 4] {
            g.clear(gx(u), EDICULE + 1, gz(zc));
        }
        for zc in [2, 3] {
            put(g, u, EDICULE + 1, zc, b(WALL));
        }
    }
}

/// Trophy groups (winged figure with a putto) on the four cornice corners.
fn corner_groups(g: &mut Grid) {
    for s in [-1, 1] {
        for zc in [1, 4] {
            for y in EDICULE..=EDICULE + 2 {
                put(g, 8 * s, y, zc, b(WHITE));
            }
            // Wings: a thin column standing on the cornice (not hung off the figure, so the turn keeps it joined).
            for y in EDICULE..=EDICULE + 2 {
                put(g, 9 * s, y, zc, Part::Joined(STONE_BRICK_WALL));
            }
            put(g, 7 * s, EDICULE, zc, b(WHITE));
            put(g, 7 * s, EDICULE + 1, zc, Part::Slab(WHITE_SLAB, false));
        }
    }
}

/// Charles VI on horseback, facing the bridge, on a rock pedestal with putti; every part touches the
/// block below it and the hooves are single columns standing on the pedestal.
fn statue(g: &mut Grid) {
    let top = EDICULE + 3;
    // Putti at the pedestal corners.
    for s in [-2, 2] {
        put(g, s, top, 3, b(WHITE));
        put(g, s, top + 1, 3, Part::Slab(WHITE_SLAB, false));
    }
    // Fallen Turks under the hooves.
    for s in [-1, 1] {
        put(g, s, top + 1, 2, Part::Slab(WHITE_SLAB, false));
    }
    let y = top + 1;
    // Hooves and body along the depth, head to the exterior (-z).
    put(g, 0, y, 1, b(WHITE));
    put(g, 0, y, 4, b(WHITE));
    for zc in 1..=4 {
        put(g, 0, y + 1, zc, b(WHITE));
    }
    // Neck and head, tail.
    put(g, 0, y + 2, 1, b(WHITE));
    put(g, 0, y + 3, 1, b(WHITE));
    put(g, 0, y + 3, 0, Part::Slab(WHITE_SLAB, false));
    put(g, 0, y + 2, 4, Part::Slab(WHITE_SLAB, false));
    // Rider: torso, head, cloak behind.
    put(g, 0, y + 2, 3, b(WHITE));
    put(g, 0, y + 3, 3, b(WHITE));
    put(g, 0, y + 4, 3, b(WHITE));
    put(g, 0, y + 3, 4, Part::Slab(WHITE_SLAB, false));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchor_matches_the_turn() {
        let (_, at) = turn(&model(), TURN_DEG, PIVOT);
        assert_eq!(at, (ANCHOR_X, ANCHOR_Z));
    }
}
