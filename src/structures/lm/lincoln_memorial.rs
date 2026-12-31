//! Lincoln Memorial (Washington, D.C., Q213559) at one block per metre, x east, y up, z south.
//!
//! Henry Bacon's Doric temple of Colorado Yule marble on a granite terrace. Built square (long side along
//! +x, the front on the -z side) and turned 90 degrees by `kit::turn`, so the long axis runs north-south and
//! the entrance, steps and the seated statue face east, toward the Reflecting Pool.
//!
//! Real figures (Wikipedia, NPS building statistics, OSM building parts of way 398769543): 57.8 x 36.1 m,
//! 30 m high; 36 fluted Doric columns 13.4 m tall and 2.3 m thick, 12 on each long face and 8 on each end
//! at 5 m centres, corners shared, and 2 more in antis at the entrance; entablature (4 m) with the frieze of
//! 36 state names; the set-back attic (48 names) with a slate roof and two glazed gables; chamber 18.3 x
//! 22.5 x 18.3 m between two rows of four 15 m Ionic columns, with Lincoln seated 5.8 m high on a 3 m
//! pedestal; terrace 57 x 79 m and 4.3 m high; stylobate top 7.3 m; front flight with pink marble cheek walls.
//! The park polygon (way 1332068226) shares the wikidata tag; the generator removes it, the model leaves it.

use super::kit::*;

/// Point on the ground the model anchor is pinned to: the bbox centre of the OSM building outline.
pub const LAT: f64 = 38.889_271_8;
pub const LON: f64 = -77.050_171_6;
/// OSM elements the model replaces besides those tagged `wikidata=Q213559`: the 52 building:part ways.
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 443679930),
    ("way", 443679931),
    ("way", 443679932),
    ("way", 443679933),
    ("way", 443679934),
    ("way", 443679935),
    ("way", 443679936),
    ("way", 443679937),
    ("way", 443679938),
    ("way", 443679939),
    ("way", 443679941),
    ("way", 443679943),
    ("way", 443679944),
    ("way", 443679945),
    ("way", 443679946),
    ("way", 443679947),
    ("way", 443679948),
    ("way", 443679949),
    ("way", 443679950),
    ("way", 443679951),
    ("way", 443679952),
    ("way", 443679953),
    ("way", 443679954),
    ("way", 443679955),
    ("way", 443679956),
    ("way", 443679957),
    ("way", 443679958),
    ("way", 443679959),
    ("way", 443679960),
    ("way", 443679961),
    ("way", 443679962),
    ("way", 443679963),
    ("way", 443679964),
    ("way", 443679965),
    ("way", 443679966),
    ("way", 443679967),
    ("way", 443679968),
    ("way", 443679969),
    ("way", 443679970),
    ("way", 443679971),
    ("way", 443679972),
    ("way", 443679973),
    ("way", 443679974),
    ("way", 443679975),
    ("way", 443679976),
    ("way", 443679977),
    ("way", 443679978),
    ("way", 443679979),
    ("way", 443679980),
    ("way", 443679981),
    ("way", 443679982),
    ("way", 443679983),
];
/// Model XZ that lands on (`LAT`, `LON`): the building centre cell after the turn.
pub const ANCHOR_X: f64 = 30.0;
pub const ANCHOR_Z: f64 = 41.0;
/// Model layer at ground level (the plaza; layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 2;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 40.0;
pub const SUPPRESS_HALF_Z: f64 = 40.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 45;
pub const HEIGHT: i32 = TOP + 1 - GROUND_Y;

/// Centre cell of the building in the unturned frame (u along the long side, v across, the front at -v).
const CX: i32 = 42;
const CZ: i32 = 40;
/// Layers: podium (terrace) top, stylobate courses, chamber floor, column, entablature, attic, roof.
const PODIUM_TOP: i32 = 5;
const FLOOR: i32 = 8;
const COL_TOP: i32 = 20;
const ARCH: i32 = 22;
const CORNICE: i32 = 25;
const ATTIC_TOP: i32 = 30;
const ROOF: i32 = 31;
const TOP: i32 = 32;

const COLUMN: Block = QUARTZ_PILLAR;
const MARBLE: Block = QUARTZ_BLOCK;
const TRIM: Block = SMOOTH_QUARTZ;
const GRANITE: Block = SMOOTH_STONE;
const PINK: Block = POLISHED_GRANITE;

/// Fills a box given relative to the centre cell.
fn fill(g: &mut Grid, x: (i32, i32), y: (i32, i32), z: (i32, i32), p: Part) {
    g.fill((CX + x.0, CX + x.1), y, (CZ + z.0, CZ + z.1), p);
}

fn clear(g: &mut Grid, x: (i32, i32), y: (i32, i32), z: (i32, i32)) {
    for xx in x.0..=x.1 {
        for yy in y.0..=y.1 {
            for zz in z.0..=z.1 {
                g.clear(CX + xx, yy, CZ + zz);
            }
        }
    }
}

/// Terrace, stylobate courses, front flight, cheek walls and tripods.
fn terrace(g: &mut Grid) {
    fill(g, (-39, 39), (0, PODIUM_TOP), (-28, 28), b(GRANITE));
    // Coping course and a joint course on the retaining wall.
    fill(
        g,
        (-39, 39),
        (PODIUM_TOP, PODIUM_TOP),
        (-28, 28),
        b(STONE_BRICKS),
    );
    fill(
        g,
        (-38, 38),
        (PODIUM_TOP, PODIUM_TOP),
        (-27, 27),
        b(ANDESITE),
    );
    // Three stylobate courses, each one cell narrower.
    for (i, y) in (6..=FLOOR).enumerate() {
        let k = 2 - i as i32;
        fill(g, (-30 - k, 30 + k), (y, y), (-20 - k, 20 + k), b(TRIM));
    }
    // Front flight (model -z): two cells a tread, 24 m wide below, 28 m wide above.
    for (i, y) in (2..=PODIUM_TOP).enumerate() {
        let z0 = -36 + 2 * i as i32;
        let half = if i < 2 { 12 } else { 14 };
        fill(g, (-half, half), (y, y), (z0, z0 + 1), b(GRANITE));
    }
    fill(g, (-12, 12), (0, 1), (-36, -29), b(GRANITE));
    fill(g, (-14, 14), (2, 3), (-32, -29), b(GRANITE));
    // Cheek walls in pink marble, stepping up with the flight, and a tripod on each.
    for s in [-1, 1] {
        for (i, y) in (2..=PODIUM_TOP).enumerate() {
            let z0 = -36 + 2 * i as i32;
            let (a, c) = (15 * s, 17 * s);
            fill(g, (a.min(c), a.max(c)), (0, y), (z0, z0 + 1), b(GRANITE));
            fill(
                g,
                (a.min(c), a.max(c)),
                (y + 1, y + 1),
                (z0, z0 + 1),
                b(PINK),
            );
        }
        let m = 16 * s;
        fill(g, (m - 1, m + 1), (6, 6), (-30, -28), b(PINK));
        fill(g, (m, m), (7, 8), (-29, -29), b(PINK));
        fill(
            g,
            (m - 1, m + 1),
            (9, 9),
            (-30, -28),
            Part::Double(POLISHED_GRANITE_SLAB),
        );
    }
}

/// One fluted Doric column: 2 cells wide, a 4-cell abacus on top. `ux`, `uz` are its lower cells.
fn doric(g: &mut Grid, ux: i32, uz: i32) {
    fill(
        g,
        (ux, ux + 1),
        (FLOOR + 1, COL_TOP - 1),
        (uz, uz + 1),
        b(COLUMN),
    );
    fill(g, (ux, ux + 1), (COL_TOP, COL_TOP), (uz, uz + 1), b(TRIM));
    fill(
        g,
        (ux - 1, ux + 2),
        (COL_TOP + 1, COL_TOP + 1),
        (uz - 1, uz + 2),
        b(TRIM),
    );
}

fn colonnade(g: &mut Grid) {
    for k in 0..12 {
        let ux = -28 + 5 * k;
        doric(g, ux, -18);
        doric(g, ux, 17);
    }
    for j in 1..7 {
        let uz = -18 + 5 * j;
        doric(g, -28, uz);
        doric(g, 27, uz);
    }
}

/// Cella, entablature with its frieze, attic, roofs, and the carved chamber.
fn shell(g: &mut Grid) {
    let top_solid = TOP - 1;
    // Cella walls up to the attic.
    fill(g, (-22, 22), (FLOOR + 1, ARCH - 1), (-12, 12), b(MARBLE));
    // Entablature over the whole peristyle: architrave, frieze, cornice.
    fill(g, (-29, 29), (ARCH, ARCH), (-19, 19), b(TRIM));
    fill(g, (-29, 29), (ARCH + 1, ARCH + 2), (-19, 19), b(MARBLE));
    fill(g, (-29, 29), (CORNICE, CORNICE), (-19, 19), b(TRIM));
    fill(g, (-28, 28), (CORNICE, CORNICE), (-18, 18), b(TRIM));
    // Triglyph stripes over each column on the long faces.
    for k in 0..12 {
        let ux = -28 + 5 * k;
        for z in [-19, 19] {
            fill(g, (ux, ux + 1), (ARCH + 1, ARCH + 2), (z, z), b(COLUMN));
        }
    }
    for j in 0..8 {
        let uz = -18 + 5 * j;
        for x in [-29, 29] {
            fill(g, (x, x), (ARCH + 1, ARCH + 2), (uz, uz + 1), b(COLUMN));
        }
    }
    // Peristyle roof between the cornice and the attic: flat stone slabs.
    fill(
        g,
        (-27, 27),
        (CORNICE, CORNICE),
        (-17, 17),
        Part::Slab(SMOOTH_STONE_SLAB, false),
    );
    // Attic block with its parapet cornice.
    fill(
        g,
        (-26, 26),
        (CORNICE + 1, top_solid - 1),
        (-15, 15),
        b(MARBLE),
    );
    fill(g, (-26, 26), (ROOF, ROOF), (-15, 15), b(TRIM));
    fill(
        g,
        (-25, 25),
        (ROOF, ROOF),
        (-14, 14),
        Part::Slab(STONE_BRICK_SLAB, false),
    );
    attic_panels(g);
    // Overhanging cornice slabs around the attic top.
    for x in -27..=27 {
        for z in [-16, 16] {
            g.set(CX + x, ROOF, CZ + z, Part::Slab(SMOOTH_QUARTZ_SLAB, true));
        }
    }
    for z in -16..=16 {
        for x in [-27, 27] {
            g.set(CX + x, ROOF, CZ + z, Part::Slab(SMOOTH_QUARTZ_SLAB, true));
        }
    }
    // Low raised central roof sections (the real attic roof is flat, no visible gables).
    for zc in [-6, 6] {
        fill(g, (-9, 9), (ROOF, ROOF), (zc - 4, zc + 4), b(STONE_BRICKS));
        fill(
            g,
            (-9, 9),
            (TOP, TOP),
            (zc - 4, zc + 4),
            Part::Slab(STONE_BRICK_SLAB, false),
        );
    }
}

/// Piers and flush bays on the attic walls: 2-cell piers, 4-cell bays, a base and a top course.
fn attic_panels(g: &mut Grid) {
    let (y0, y1) = (CORNICE + 1, ATTIC_TOP);
    for y in y0..=y1 {
        let band = y == y0 || y == y1;
        for x in -26_i32..=26 {
            for z in [-15, 15] {
                let pier = (x + 26).rem_euclid(6) < 2;
                g.set(
                    CX + x,
                    y,
                    CZ + z,
                    b(if band || pier { TRIM } else { MARBLE }),
                );
            }
        }
        for z in -15_i32..=15 {
            for x in [-26, 26] {
                let pier = (z + 15).rem_euclid(6) < 2;
                g.set(
                    CX + x,
                    y,
                    CZ + z,
                    b(if band || pier { TRIM } else { MARBLE }),
                );
            }
        }
    }
}

/// The hollow chamber, the open east front with its two antis columns, the Ionic rows and the statue.
fn interior(g: &mut Grid) {
    clear(g, (-20, 20), (FLOOR + 1, ATTIC_TOP - 4), (-10, 10));
    fill(g, (-20, 20), (FLOOR, FLOOR), (-10, 10), b(TRIM));
    // Open front: three central bays, 15 m wide, 12 m high; two columns in antis in the opening.
    clear(g, (-7, 7), (FLOOR + 1, COL_TOP), (-12, -11));
    for ux in [-5, 4] {
        fill(
            g,
            (ux, ux + 1),
            (FLOOR + 1, COL_TOP - 1),
            (-12, -11),
            b(COLUMN),
        );
        fill(g, (ux - 1, ux + 2), (COL_TOP, COL_TOP), (-13, -10), b(TRIM));
    }
    // Two rows of four Ionic columns, 15 m, with a beam over each row.
    for ux in [-10, 9] {
        for uz in [-8, -3, 2, 7] {
            fill(
                g,
                (ux, ux + 1),
                (FLOOR + 1, FLOOR + 14),
                (uz, uz + 1),
                b(COLUMN),
            );
            fill(
                g,
                (ux - 1, ux + 2),
                (FLOOR + 15, FLOOR + 15),
                (uz - 1, uz + 2),
                b(CHISELED_QUARTZ_BLOCK),
            );
        }
        fill(
            g,
            (ux - 1, ux + 2),
            (FLOOR + 16, FLOOR + 18),
            (-10, 10),
            b(MARBLE),
        );
    }
    statue(g);
}

/// Lincoln seated on a throne, facing -z, on a polished pedestal.
fn statue(g: &mut Grid) {
    fill(
        g,
        (-2, 2),
        (FLOOR + 1, FLOOR + 3),
        (-2, 2),
        b(POLISHED_DIORITE),
    );
    let s = FLOOR + 4;
    fill(g, (-2, 2), (s, s + 1), (0, 2), b(TRIM));
    fill(g, (-2, 2), (s + 2, s + 5), (2, 2), b(TRIM));
    fill(g, (-2, -2), (s + 2, s + 2), (0, 1), b(TRIM));
    fill(g, (2, 2), (s + 2, s + 2), (0, 1), b(TRIM));
    fill(g, (-1, 1), (s, s + 1), (-2, -2), b(MARBLE));
    fill(g, (-1, 1), (s + 2, s + 2), (-2, 1), b(MARBLE));
    fill(g, (-1, 1), (s + 3, s + 4), (0, 1), b(MARBLE));
    fill(g, (0, 0), (s + 5, s + 5), (0, 1), b(MARBLE));
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    terrace(&mut g);
    shell(&mut g);
    colonnade(&mut g);
    interior(&mut g);
    let (turned, _anchor) = turn(&g, 90.0, (f64::from(CX) + 0.5, f64::from(CZ) + 0.5));
    finish(&turned)
}
