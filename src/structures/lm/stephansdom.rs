//! St Stephen's Cathedral (Stephansdom) (Vienna, Q5943) at one block per metre.
//!
//! A Gothic hall church: one steep roof (38 m high, 111 m long, glazed tiles in chevron bands, the
//! double-headed eagle on the south slope of the choir and the Vienna and Austria arms on the north
//! slope) over nave and choir, the two Romanesque Heathen Towers (65 m) beside the Giant's Door on the
//! west front, the south tower (136.44 m, openwork spire) and the unfinished north tower (68 m, with a
//! Renaissance cap). Dimensions: length 107 m, width 40 m, roof 111 x 38 m, south tower 136.44 m,
//! north tower 68 m, Heathen Towers 65 m (Wikipedia and Wikidata Q5943; OSM way 212496461 and its
//! building:part ways for the plan, bay spacing and tier heights).
//!
//! Designed in the cathedral's own frame (u along the nave from the west front toward the apse, v across
//! it to the south, h up; the origin is the mapped site point) and turned 35.1 degrees (east toward
//! south, the OSM outline's main axis) onto the real bearing at the end.

use super::kit::*;

/// Point on the ground the model anchor is pinned to: the OSM site point (the u, v origin).
pub const LAT: f64 = 48.208427;
pub const LON: f64 = 16.373256;
/// OSM elements the model replaces besides those tagged `wikidata=Q5943`: the cathedral's building:part ways (towers, roofs, chapels, pinnacles).
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 664610117),
    ("way", 664610109),
    ("way", 664361943),
    ("way", 664612363),
    ("way", 664612376),
    ("way", 252281935),
    ("way", 664607077),
    ("way", 664607078),
    ("way", 664607075),
    ("way", 664607076),
    ("way", 664680635),
    ("way", 664610120),
    ("way", 664194115),
    ("way", 664610118),
    ("way", 665004863),
    ("way", 664610111),
    ("way", 664610115),
    ("way", 664680636),
    ("way", 665004859),
    ("way", 664194118),
    ("way", 664612364),
    ("way", 664607079),
    ("way", 485310800),
    ("way", 485310801),
    ("way", 664612375),
    ("way", 664607080),
    ("way", 664680632),
    ("way", 664680639),
    ("way", 664610121),
    ("way", 664610114),
    ("way", 664610112),
    ("way", 664612365),
    ("way", 665004866),
    ("way", 664612374),
    ("way", 664610119),
    ("way", 664680637),
    ("way", 664428496),
    ("way", 664612979),
    ("way", 664428495),
    ("way", 664428494),
    ("way", 664612367),
    ("way", 664612373),
    ("way", 664431655),
    ("way", 664612372),
    ("way", 664612366),
    ("way", 664610122),
    ("way", 664610113),
    ("way", 664680633),
    ("way", 664610116),
    ("way", 664610110),
    ("way", 664680634),
    ("way", 664612368),
    ("way", 664612371),
    ("way", 664431657),
    ("way", 664431656),
    ("way", 664431658),
    ("way", 664680631),
    ("way", 664680638),
    ("way", 664612370),
    ("way", 664612369),
    ("way", 665015834),
    ("way", 665015836),
    ("way", 665015832),
    ("way", 664361938),
    ("way", 665015831),
    ("way", 664361940),
    ("way", 664194121),
    ("way", 664084521),
    ("way", 1177966228),
    ("way", 664084522),
    ("way", 1177966226),
    ("way", 1177966227),
    ("way", 1177966225),
    ("way", 664194120),
    ("way", 664194119),
    ("way", 664361939),
    ("way", 664361941),
    ("way", 664194124),
    ("way", 665015833),
    ("way", 664084520),
    ("way", 664194122),
    ("way", 664194123),
    ("way", 664361936),
    ("way", 664428501),
    ("way", 664428497),
    ("way", 664361934),
    ("way", 665015835),
    ("way", 664361932),
    ("way", 664428499),
    ("way", 664194117),
    ("way", 664194116),
    ("way", 666848583),
];
/// Model XZ that lands on (`LAT`, `LON`).
pub const ANCHOR_X: f64 = 63.0;
pub const ANCHOR_Z: f64 = 54.0;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 6.0;
pub const SUPPRESS_HALF_Z: f64 = 6.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 75;
pub const HEIGHT: i32 = 137;

/// Turn of the nave axis from east toward south (the apse points east-south-east).
const TURN_DEG: f64 = 35.1;
/// Design-frame offsets that keep every cell non-negative, and the layer of height 0.
const UO: i32 = 62;
const VO: i32 = 38;
const GY: i32 = 1;

// Plan, in design cells (u from the site point along the nave, v across, both whole metres).
/// Nave: west gable plane to the east gable, outer wall faces (walls are two cells thick).
const NAVE_U: (i32, i32) = (-59, 9);
const NAVE_V: (i32, i32) = (-19, 17);
/// Choir: east of the nave, narrower, its east end hipped.
const CHOIR_U: (i32, i32) = (10, 44);
const CHOIR_V: (i32, i32) = (-17, 16);
/// West-front columns (v) between the outer faces of the two Heathen Towers; the gable wall stands here.
const WEST_GABLE_V: (i32, i32) = (-14, 12);
/// Eave height (first roof layer) of both roofs.
const EAVE: i32 = 22;
/// Nave bays: first cell of each (eight wide, a buttress of two cells between them).
const NAVE_BAYS: [i32; 4] = [-45, -35, -25, -15];
/// Choir bays: first cell and width.
const CHOIR_BAYS: [(i32, i32); 4] = [(12, 7), (21, 7), (30, 7), (39, 4)];
/// South tower: centre cell and the half widths of its four tiers with their top heights.
const SOUTH_C: (i32, i32) = (-2, 23);
const SOUTH_TIERS: [(i32, i32); 4] = [(9, 31), (8, 46), (6, 61), (4, 76)];
/// North tower: centre cell, the half extents (u, v) of its tiers with top heights.
const NORTH_C: (i32, i32) = (-2, -26);
const NORTH_TIERS: [(i32, i32, i32); 3] = [(10, 9, 18), (9, 7, 36), (8, 6, 53)];
/// Heathen Towers: u range of both, v range of the south and the north one, shaft top and tip.
const HEATHEN_U: (i32, i32) = (-59, -52);
const HEATHEN_V: [(i32, i32); 2] = [(5, 12), (-14, -7)];
const HEATHEN_SHAFT: i32 = 49;
const HEATHEN_TIP: i32 = 65;
/// Last layer of the south spire.
const SPIRE_TOP: i32 = 136;

fn hash(u: i32, h: i32, v: i32) -> u32 {
    let mut x = (u.wrapping_mul(73_856_093)
        ^ h.wrapping_mul(19_349_663)
        ^ v.wrapping_mul(83_492_791)) as u32;
    x ^= x >> 13;
    x = x.wrapping_mul(0x5bd1_e995);
    x ^ (x >> 15)
}

/// Weathered limestone of the walls: mostly stone bricks with grey and sandy patches.
fn stone(u: i32, h: i32, v: i32) -> Part {
    b(match hash(u, h, v) % 12 {
        0 | 1 => ANDESITE,
        2 => CRACKED_STONE_BRICKS,
        3 => SMOOTH_SANDSTONE,
        4 => POLISHED_ANDESITE,
        _ => STONE_BRICKS,
    })
}

/// Lighter dressed stone of the towers, buttresses and gables.
fn lime(u: i32, h: i32, v: i32) -> Part {
    b(match hash(u, h, v) % 10 {
        0 | 1 => SANDSTONE,
        2 => ANDESITE,
        3 | 4 => CUT_SANDSTONE,
        _ => SMOOTH_SANDSTONE,
    })
}

struct M {
    g: Grid,
}

impl M {
    fn put(&mut self, u: i32, h: i32, v: i32, p: Part) {
        self.g.set(u + UO, h + GY, v + VO, p);
    }

    fn clear(&mut self, u: i32, h: i32, v: i32) {
        self.g.clear(u + UO, h + GY, v + VO);
    }

    /// Fills the box with the walls' stone (`kind` 0) or the dressed stone (1).
    fn masonry(&mut self, u: (i32, i32), h: (i32, i32), v: (i32, i32), kind: u8) {
        for uu in u.0..=u.1 {
            for hh in h.0..=h.1 {
                for vv in v.0..=v.1 {
                    let p = if kind == 0 {
                        stone(uu, hh, vv)
                    } else {
                        lime(uu, hh, vv)
                    };
                    self.put(uu, hh, vv, p);
                }
            }
        }
    }

    fn fill(&mut self, u: (i32, i32), h: (i32, i32), v: (i32, i32), p: Part) {
        for uu in u.0..=u.1 {
            for hh in h.0..=h.1 {
                for vv in v.0..=v.1 {
                    self.put(uu, hh, vv, p);
                }
            }
        }
    }

    /// Only the outline cells of the box at layer `h`.
    fn outline(&mut self, u: (i32, i32), h: i32, v: (i32, i32), p: Part) {
        for uu in u.0..=u.1 {
            for vv in v.0..=v.1 {
                if uu == u.0 || uu == u.1 || vv == v.0 || vv == v.1 {
                    self.put(uu, h, vv, p);
                }
            }
        }
    }
}

// ---- roof -------------------------------------------------------------------------------------------

/// Top cell of the nave roof at `d` cells in from the eave (two high per cell: 63 degrees).
fn nave_top(d: i32) -> i32 {
    EAVE + 1 + 2 * d
}

/// Top cell of the lower choir roof (three high per two cells).
fn choir_top(d: i32) -> i32 {
    EAVE + 1 + (3 * d + 1) / 2
}

/// Glazed tile of the roof: chevron bands, with the eagle and the arms on the choir slopes.
fn roof_tile(u: i32, d: i32, south: bool, choir: bool) -> Block {
    if choir {
        if let Some(c) = decal(u, d, south) {
            return c;
        }
    }
    let p = u.rem_euclid(12);
    let zig = if p < 6 { p / 2 } else { (12 - p) / 2 };
    match ((d + zig) / 3).rem_euclid(6) {
        0 | 2 | 4 => GREEN_CONCRETE,
        1 => YELLOW_CONCRETE,
        3 => WHITE_CONCRETE,
        _ => BLACK_CONCRETE,
    }
}

const EAGLE: [&str; 14] = [
    "yykkyyyyyyykkyy",
    "ykkkkyyyyykkkky",
    "yykkkyyyyykkkyy",
    "yyykkkyyykkkyyy",
    "kkyykkkkkkkyykk",
    "kykykkkrkkkykyk",
    "kkkkkkkkkkkkkkk",
    "ykykkkkkkkkkyky",
    "yykkkkkkkkkkkyy",
    "yyykkkkkkkkkyyy",
    "yyyykkkkkkkyyyy",
    "yyyyykkkkkyyyyy",
    "yyyykkykykkyyyy",
    "yyyyykyyykyyyyy",
];
const VIENNA: [&str; 11] = [
    "rrrwrrr", "rrrwrrr", "rrrwrrr", "wwwwwww", "rrrwrrr", "rrrwrrr", "rrrwrrr", ".rrwrr.",
    ".rrwrr.", "..rwr..", "...r...",
];
const AUSTRIA: [&str; 11] = [
    "yyykyyy", "yykkkyy", "kkkkkkk", "kkrrrkk", "kkwwwkk", "kkrrrkk", "kkkkkkk", "ykkkkky",
    "yykkkyy", "yykkkyy", "yykyyky",
];

fn pixel(map: &[&str], row: i32, col: i32) -> Option<Block> {
    let line = map.get(usize::try_from(row).ok()?)?;
    match line.as_bytes().get(usize::try_from(col).ok()?)? {
        b'y' => Some(YELLOW_CONCRETE),
        b'k' => Some(BLACK_CONCRETE),
        b'w' => Some(WHITE_CONCRETE),
        b'r' => Some(RED_CONCRETE),
        _ => None,
    }
}

/// The eagle on the south slope; the Vienna and Austria arms on the north slope (two cells per pixel).
fn decal(u: i32, d: i32, south: bool) -> Option<Block> {
    if u < 13 {
        return None;
    }
    if south {
        pixel(&EAGLE, 15 - d, (u - 13) / 2)
    } else {
        pixel(&VIENNA, 14 - d, (u - 13) / 2).or_else(|| {
            if u >= 29 {
                pixel(&AUSTRIA, 14 - d, (u - 29) / 2)
            } else {
                None
            }
        })
    }
}

fn roofs(m: &mut M) {
    // Nave: walls and the roof wedge; gable walls of stone at both ends.
    for u in NAVE_U.0..=NAVE_U.1 {
        for v in NAVE_V.0..=NAVE_V.1 {
            m.masonry((u, u), (0, EAVE - 1), (v, v), 0);
            let d = (v - NAVE_V.0).min(NAVE_V.1 - v);
            let gable = u == NAVE_U.1
                || (u <= NAVE_U.0 + 2 && (WEST_GABLE_V.0..=WEST_GABLE_V.1).contains(&v));
            let shoulder = u <= NAVE_U.0 + 2 && !gable;
            for h in EAVE..=nave_top(d) {
                let p = if gable || (shoulder && h <= EAVE + 10) {
                    lime(u, h, v)
                } else {
                    b(roof_tile(u, d, v > -1, false))
                };
                m.put(u, h, v, p);
            }
            if v == NAVE_V.0 || v == NAVE_V.1 {
                m.put(u, EAVE - 1, v, lime(u, EAVE, v));
                m.put(u, 3, v, lime(u, 3, v));
            }
            if v == -1 && !gable {
                m.put(u, nave_top(d), v, b(ANDESITE));
            }
        }
    }
    // Choir: lower roof, hipped at the east end.
    for u in CHOIR_U.0..=CHOIR_U.1 {
        for v in CHOIR_V.0..=CHOIR_V.1 {
            m.masonry((u, u), (0, EAVE - 1), (v, v), 0);
            let dv = (v - CHOIR_V.0).min(CHOIR_V.1 - v);
            let d = dv.min(CHOIR_U.1 - u);
            for h in EAVE..=choir_top(d) {
                m.put(u, h, v, b(roof_tile(u, dv, v > -1, true)));
            }
            if (v == -1 || v == 0) && d == dv && dv == 16 {
                m.put(u, choir_top(d), v, b(ANDESITE));
            }
        }
    }
}

// ---- west front -------------------------------------------------------------------------------------

/// Aisle-end shoulders, the two Heathen Towers and the Giant's Door.
fn west_front(m: &mut M) {
    for (v0, v1) in [(-22, -20), (18, 21)] {
        m.masonry((-59, -46), (0, EAVE - 1), (v0, v1), 0);
        for u in -59..=-46 {
            m.masonry((u, u), (EAVE, 32 - (u + 59) / 2), (v0, v1), 0);
        }
    }
    for (v0, v1) in HEATHEN_V {
        m.masonry(HEATHEN_U, (0, HEATHEN_SHAFT), (v0, v1), 1);
        for h in [14, 28, 42] {
            m.outline(
                (HEATHEN_U.0 - 1, HEATHEN_U.1 + 1),
                h,
                (v0 - 1, v1 + 1),
                b(SMOOTH_SANDSTONE),
            );
        }
        // Pyramid helm, one cell narrower every four layers.
        for h in HEATHEN_SHAFT + 1..=HEATHEN_TIP {
            let i = (h - HEATHEN_SHAFT - 1) / 4;
            m.fill(
                (HEATHEN_U.0 + i, HEATHEN_U.1 - i),
                (h, h),
                (v0 + i, v1 - i),
                b(ANDESITE),
            );
        }
        // Lancet slits on the west and outer faces.
        let outer = if v0 > 0 { v1 } else { v0 };
        for h in [18, 32] {
            for k in 0..8 {
                for (u, v) in [
                    (HEATHEN_U.0, v0 + 2),
                    (HEATHEN_U.0, v1 - 2),
                    (-57, outer),
                    (-54, outer),
                ] {
                    m.put(u, h + k, v, b(TINTED_GLASS));
                }
            }
        }
    }
    // Great pointed window in the west gable between the towers.
    let cells: Vec<(i32, i32)> = (-3..=2).map(|v| (-59, v)).collect();
    face_window(m, &cells, (1, 0), 28, 48);
    // Giant's Door: gabled portal in front of the west wall.
    m.masonry((-60, -59), (0, 15), (-5, 4), 1);
    for k in 0..5 {
        m.masonry((-60, -59), (16 + k, 16 + k), (-5 + k, 4 - k), 1);
    }
    for v in -2..=1 {
        m.fill((-60, -59), (1, 9), (v, v), b(DEEPSLATE_TILES));
    }
    m.fill((-60, -59), (10, 11), (-1, 0), b(DEEPSLATE_TILES));
}

// ---- walls: buttresses, windows, gables ------------------------------------------------------------

/// A pointed lancet window: glass in the inner wall cell, the outer cell recessed.
fn lancet(m: &mut M, u0: i32, width: i32, h0: i32, h1: i32, outer: i32, inner: i32) {
    for i in 0..width {
        let dist = (2 * i - (width - 1)).abs();
        for h in h0..=h1 - dist {
            let mullion = dist <= 1 && width >= 6 && h < h0 + 8;
            m.clear(u0 + i, h, outer);
            m.put(
                u0 + i,
                h,
                inner,
                if mullion {
                    lime(u0 + i, h, inner)
                } else {
                    b(TINTED_GLASS)
                },
            );
            if mullion {
                m.put(u0 + i, h, outer, lime(u0 + i, h, outer));
            }
        }
    }
}

/// A pointed window cut into a wall face: `cells` run along the face, glass sits one cell `inward`.
fn face_window(m: &mut M, cells: &[(i32, i32)], inward: (i32, i32), h0: i32, h1: i32) {
    let n = cells.len() as i32;
    for (i, &(u, v)) in cells.iter().enumerate() {
        let dist = (2 * i as i32 - (n - 1)).abs();
        for h in h0..=h1 - dist {
            m.clear(u, h, v);
            m.put(u + inward.0, h, v + inward.1, b(TINTED_GLASS));
        }
    }
}

/// Two-cell buttress ending in a pinnacle, standing against the wall face at `wall` (outward `out`).
fn buttress(m: &mut M, u: i32, wall: i32, out: i32, depth: i32) {
    for k in 1..=depth {
        m.masonry(
            (u, u + 1),
            (0, EAVE + 3),
            (wall + out * k, wall + out * k),
            1,
        );
    }
    let v = wall + out * depth;
    m.masonry((u, u + 1), (EAVE + 4, EAVE + 7), (v, v), 1);
    m.fill(
        (u, u + 1),
        (EAVE + 8, EAVE + 8),
        (v, v),
        Part::Slab(STONE_BRICK_SLAB, false),
    );
}

/// Tall pointed gable over one nave bay, reaching 14 m above the eave, running back into the roof.
fn gable(m: &mut M, s: i32, v_wall: i32, inward: i32) {
    for h in EAVE..=EAVE + 14 {
        let lim = 0.5 + 3.0 * (1.0 - f64::from(h - EAVE) / 14.0);
        for i in 0..8 {
            if (f64::from(i) - 3.5).abs() > lim {
                continue;
            }
            for k in 0..7 {
                let v = v_wall + inward * k;
                let d = (v - NAVE_V.0).min(NAVE_V.1 - v);
                if k == 0 {
                    m.put(s + i, h, v, lime(s + i, h, v));
                } else if h > nave_top(d) {
                    m.put(s + i, h, v, stone(s + i, h, v));
                }
            }
        }
    }
    m.fill(
        (s + 3, s + 4),
        (EAVE + 15, EAVE + 15),
        (v_wall, v_wall),
        b(SMOOTH_SANDSTONE),
    );
}

fn nave_sides(m: &mut M) {
    for (outer, inner, out) in [(-19, -18, -1), (17, 16, 1)] {
        for s in NAVE_BAYS {
            // Annexes cover the lower wall from the third bay on.
            let covered = s >= -35;
            lancet(
                m,
                s + 1,
                6,
                if covered { 16 } else { 4 },
                if covered { 21 } else { 19 },
                outer,
                inner,
            );
            gable(m, s, outer, -out);
        }
        for s in [-47, -37, -27, -17, -7] {
            buttress(m, s, outer, out, 2);
        }
    }
}

fn choir_sides(m: &mut M) {
    for (outer, inner, out) in [(-17, -16, -1), (16, 15, 1)] {
        for (s, w) in CHOIR_BAYS {
            lancet(m, s + 1, if w >= 7 { 5 } else { 2 }, 4, 18, outer, inner);
        }
        for s in [10, 19, 28, 37] {
            buttress(m, s, outer, out, 2);
        }
    }
}

/// Three polygonal apses at the east end.
fn apses(m: &mut M) {
    for (v0, v1) in [(-16, -7), (-5, 4), (6, 15)] {
        for (k, u) in (45..=47).enumerate() {
            let k = k as i32;
            m.masonry((u, u), (0, EAVE - 3), (v0 + k, v1 - k), 0);
            m.fill(
                (u, u),
                (EAVE - 2, EAVE - 2),
                (v0 + k, v1 - k),
                Part::Slab(STONE_BRICK_SLAB, false),
            );
        }
        for h in 3..=14 {
            m.put(46, h, (v0 + v1) / 2, b(TINTED_GLASS));
        }
    }
}

/// Low chapels and annexes beside the nave, flat-roofed at 15 m.
fn annexes(m: &mut M) {
    for (u, v) in [
        ((-35, -13), (18, 28)),
        ((8, 19), (18, 27)),
        ((-35, -13), (-35, -20)),
        ((8, 14), (-28, -20)),
    ] {
        m.masonry(u, (0, 13), v, 0);
        m.fill(u, (14, 14), v, Part::Slab(STONE_BRICK_SLAB, false));
    }
}

// ---- towers ---------------------------------------------------------------------------------------

/// Whether the offset (cells from the centre cell) is inside the octagon of apothem `a`.
#[allow(clippy::approx_constant)]
fn octagon(du: i32, dv: i32, a: f64) -> bool {
    let (x, z) = (f64::from(du.abs()), f64::from(dv.abs()));
    x.max(z).max((x + z) * 0.7071) <= a
}

/// A hollow octagonal ring of apothem `a` at layer `h` around `c` (solid when small); `p` picks the
/// part of each cell, or `None` to leave an opening.
fn ring(m: &mut M, c: (i32, i32), h: i32, a: f64, p: impl Fn(i32, i32) -> Option<Part>) {
    let r = a.ceil() as i32 + 1;
    for du in -r..=r {
        for dv in -r..=r {
            if octagon(du, dv, a) && (a < 1.6 || !octagon(du, dv, a - 1.0)) {
                if let Some(part) = p(du, dv) {
                    m.put(c.0 + du, h, c.1 + dv, part);
                }
            }
        }
    }
}

fn fill_octagon(m: &mut M, c: (i32, i32), h: i32, a: f64, p: Part) {
    let r = a.ceil() as i32 + 1;
    for du in -r..=r {
        for dv in -r..=r {
            if octagon(du, dv, a) {
                m.put(c.0 + du, h, c.1 + dv, p);
            }
        }
    }
}

/// A corner of the octagon: the angle to the nearest of the eight corners is small.
fn vertex(du: i32, dv: i32) -> bool {
    vertex_within(du, dv, 9.0)
}

/// The same with a wider corner band (degrees either side of the corner).
fn vertex_within(du: i32, dv: i32, band: f64) -> bool {
    let ang = f64::from(dv)
        .atan2(f64::from(du))
        .to_degrees()
        .rem_euclid(45.0);
    (ang - 22.5).abs() < band && du.abs() + dv.abs() > 0
}

fn south_tower(m: &mut M) {
    let (cu, cv) = SOUTH_C;
    let mut base = 0;
    for (half, top) in SOUTH_TIERS {
        m.masonry(
            (cu - half, cu + half),
            (base, top - 1),
            (cv - half, cv + half),
            1,
        );
        // Corner pinnacles on the setback of each tier.
        for (du, dv) in [(-half, -half), (half, -half), (-half, half), (half, half)] {
            for k in 0..(5 + half % 3) {
                m.put(cu + du, top + k, cv + dv, Part::Joined(STONE_BRICK_WALL));
            }
        }
        // Pointed windows on the faces that stand clear of the nave.
        let pairs = if half >= 6 {
            vec![-half / 2, half / 2]
        } else {
            vec![0]
        };
        let (h0, h1) = (base + 4 + if base == 0 { 4 } else { 0 }, top - 4);
        for off in pairs {
            let w = if half >= 6 { 2 } else { 3 };
            let span = |c: i32| -> Vec<i32> { (0..w).map(|i| c + off + i - w / 2).collect() };
            let south: Vec<(i32, i32)> = span(cu).into_iter().map(|u| (u, cv + half)).collect();
            face_window(m, &south, (0, -1), h0, h1);
            let west: Vec<(i32, i32)> = span(cv).into_iter().map(|v| (cu - half, v)).collect();
            face_window(m, &west, (1, 0), h0, h1);
            let east: Vec<(i32, i32)> = span(cv).into_iter().map(|v| (cu + half, v)).collect();
            face_window(m, &east, (-1, 0), h0, h1);
        }
        base = top;
    }
    spire(m, SOUTH_C);
}

/// Octagonal openwork lantern and the tapering spire of the south tower, up to the cross.
fn spire(m: &mut M, c: (i32, i32)) {
    let base = SOUTH_TIERS[3].1;
    for h in base..base + 20 {
        ring(m, c, h, 4.4, |du, dv| {
            let k = (h - base) % 10;
            let slot = (2..=7).contains(&k) && h > base + 3 && h < base + 18;
            if slot && !vertex_within(du, dv, 14.0) {
                None
            } else {
                Some(lime(du, h, dv))
            }
        });
    }
    let (start, end) = (base + 20, 128);
    for h in start..=end {
        let a = 4.4 - 3.8 * f64::from(h - start) / f64::from(end - start);
        ring(m, c, h, a, |du, dv| {
            let k = (h - start) % 9;
            if a > 2.2 && (3..=6).contains(&k) && !vertex_within(du, dv, 14.0) {
                None
            } else if vertex(du, dv) {
                Some(b(SMOOTH_SANDSTONE))
            } else {
                Some(lime(du, h, dv))
            }
        });
        // Crockets on the ribs.
        if (h - start) % 8 == 0 && a > 1.5 {
            let r = a.floor() as i32 + 1;
            for (du, dv) in [(r, 0), (-r, 0), (0, r), (0, -r)] {
                m.put(c.0 + du, h, c.1 + dv, b(SMOOTH_SANDSTONE));
            }
        }
    }
    // Finial: gilded ball, shaft, cross.
    for h in end + 1..=SPIRE_TOP {
        let p = if h == end + 1 || h >= SPIRE_TOP - 2 {
            b(GOLD_BLOCK)
        } else {
            Part::Joined(STONE_BRICK_WALL)
        };
        m.put(c.0, h, c.1, p);
    }
    m.put(c.0 - 1, SPIRE_TOP - 1, c.1, b(GOLD_BLOCK));
    m.put(c.0 + 1, SPIRE_TOP - 1, c.1, b(GOLD_BLOCK));
}

fn north_tower(m: &mut M) {
    let (cu, cv) = NORTH_C;
    let mut base = 0;
    for (hu, hv, top) in NORTH_TIERS {
        m.masonry((cu - hu, cu + hu), (base, top - 1), (cv - hv, cv + hv), 1);
        for (du, dv) in [(-hu, -hv), (hu, -hv), (-hu, hv), (hu, hv)] {
            for k in 0..4 {
                m.put(cu + du, top + k, cv + dv, Part::Joined(STONE_BRICK_WALL));
            }
        }
        // Pointed windows on the faces that stand clear of the nave.
        let (h0, h1) = (base + 3 + if base == 0 { 3 } else { 0 }, top - 3);
        for off in [-4, 3] {
            let north: Vec<(i32, i32)> = (0..2).map(|i| (cu + off + i, cv - hv)).collect();
            face_window(m, &north, (0, 1), h0, h1);
        }
        for off in [-3, 2] {
            let west: Vec<(i32, i32)> = (0..2).map(|i| (cu - hu, cv + off + i)).collect();
            face_window(m, &west, (1, 0), h0, h1);
            let east: Vec<(i32, i32)> = (0..2).map(|i| (cu + hu, cv + off + i)).collect();
            face_window(m, &east, (-1, 0), h0, h1);
        }
        base = top;
    }
    // Octagonal drum, the copper Renaissance cap, lantern and finial.
    let top = NORTH_TIERS[2].2;
    for h in top..top + 5 {
        ring(m, NORTH_C, h, 5.4, |du, dv| {
            Some(if vertex(du, dv) {
                b(SMOOTH_SANDSTONE)
            } else {
                lime(du, h, dv)
            })
        });
    }
    let dome = [5.9, 5.9, 5.5, 4.9, 4.1, 3.2, 2.4, 1.8];
    for (k, a) in dome.iter().enumerate() {
        let h = top + 5 + k as i32;
        ring(m, NORTH_C, h, *a, |_, _| Some(b(WAXED_OXIDIZED_COPPER)));
        if *a < 2.5 {
            fill_octagon(m, NORTH_C, h, *a, b(WAXED_OXIDIZED_COPPER));
        }
    }
    let lh = top + 5 + dome.len() as i32;
    for h in lh..lh + 3 {
        ring(m, NORTH_C, h, 1.6, |du, dv| {
            Some(if du == 0 || dv == 0 {
                b(GOLD_BLOCK)
            } else {
                b(TINTED_GLASS)
            })
        });
    }
    fill_octagon(m, NORTH_C, lh + 3, 1.6, b(WAXED_OXIDIZED_COPPER));
    for h in lh + 4..=lh + 5 {
        m.put(cu, h, cv, b(GOLD_BLOCK));
    }
}

// ---- assembly ---------------------------------------------------------------------------------------

/// Removes the interior of the solid masses, keeping a two-cell skin and the floor.
fn hollow(g: &mut Grid) {
    let solid = |g: &Grid, x: i32, y: i32, z: i32| matches!(g.get(x, y, z), Some(Part::Block(_)));
    let mut gone = Vec::new();
    for (&(x, y, z), part) in &g.cells {
        if !matches!(part, Part::Block(_)) {
            continue;
        }
        let deep = [
            (1, 0, 0),
            (-1, 0, 0),
            (0, 1, 0),
            (0, -1, 0),
            (0, 0, 1),
            (0, 0, -1),
        ]
        .iter()
        .all(|&(dx, dy, dz)| {
            solid(g, x + dx, y + dy, z + dz) && solid(g, x + 2 * dx, y + 2 * dy, z + 2 * dz)
        });
        if deep {
            gone.push((x, y, z));
        }
    }
    let mut removed = std::collections::HashMap::new();
    for (x, y, z) in gone {
        if let Some(p) = g.get(x, y, z) {
            removed.insert((x, y, z), p);
        }
        g.clear(x, y, z);
    }
    // A wall that stands on the inner edge of a tier below sat on cells the hollowing took: give them back.
    restore_under_floating(g, &removed, GY);
}

/// A course of stone under every column that reaches the ground.
fn foundation(m: &mut M) {
    let cols: Vec<(i32, i32)> =
        m.g.cells
            .keys()
            .filter(|k| k.1 == GY)
            .map(|k| (k.0, k.2))
            .collect();
    for (x, z) in cols {
        m.g.set(x, GY - 1, z, b(STONE_BRICKS));
    }
}

pub fn build() -> PalettizedSchematic {
    let mut m = M { g: Grid::default() };
    roofs(&mut m);
    west_front(&mut m);
    annexes(&mut m);
    apses(&mut m);
    south_tower(&mut m);
    north_tower(&mut m);
    nave_sides(&mut m);
    choir_sides(&mut m);
    foundation(&mut m);
    hollow(&mut m.g);
    // The anchor this turn returns is ANCHOR_X/ANCHOR_Z.
    let (mut g, _anchor) = turn(&m.g, TURN_DEG, (f64::from(UO) + 0.5, f64::from(VO) + 0.5));
    // The north tower drum stands on its tier edge only at a corner after the turn: bridge each such group.
    tie_small(&mut g, GY, 400);
    finish(&g)
}
