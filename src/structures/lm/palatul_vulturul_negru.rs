//! Palatul Vulturul Negru (Black Eagle Palace), Oradea (Q12737440) at one block per metre.
//!
//! Hungarian Secession palace by Marcell Komor and Dezső Jakab, 1907-1908, on Piața Unirii: two unequal
//! blocks round an open forecourt, a green-spired clock tower on the smaller one, and the glass-roofed
//! passage in Y shape between Piața Unirii, Strada Independenței and Strada Vasile Alecsandri, open to walk
//! through. Plan, bearing (long walls 15.6 degrees, east toward south), light courts and the passage's course:
//! OpenStreetMap relation 19826329 and ways 312206813, 813282448, 560117120 (ODbL). Heights are estimates
//! measured on a frontal photograph against the mapped 50 m west side: balustrade 15 m, eaves 18.5 m, main
//! gable and ridge 27 m, tower clock 25 m, spire 34 m, its finial 39 m. The rear parts and the
//! Alecsandri front are drawn from the plan and the street photographs (est.).
//!
//! Frame: x along the long walls from the square, z from Strada Independenței toward Strada Vasile
//! Alecsandri; layer 0 is the pavement, set flush in the ground.

use super::facade::*;
use super::kit::*;
use std::collections::BTreeSet;

pub const LAT: f64 = 47.054_694_5;
pub const LON: f64 = 21.930_077_9;
pub const OSM_IDS: &[(&str, u64)] = &[
    ("relation", 19_826_329),
    ("way", 41_415_013),
    ("way", 1_450_001_938),
];
pub const ANCHOR_X: f64 = 61.0;
pub const ANCHOR_Z: f64 = 50.0;
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
pub const SUPPRESS_HALF_X: f64 = 3.0;
pub const SUPPRESS_HALF_Z: f64 = 3.0;
pub const REACH_M: i32 = 82;
pub const HEIGHT: i32 = 41;

const TURN_DEG: f64 = 15.6;
/// Frame point pinned to LAT/LON.
const PIVOT: (f64, f64) = (60.0, 40.0);

const WALL: Block = WHITE_TERRACOTTA;
const TRIM: Block = SMOOTH_QUARTZ;
const TRIM_STAIRS: Block = SMOOTH_QUARTZ_STAIRS;
const TRIM_SLAB: Block = SMOOTH_QUARTZ_SLAB;
const PLINTH: Block = POLISHED_GRANITE;
const GLASS_DARK: Block = GRAY_STAINED_GLASS;
const FRAME: Block = MANGROVE_PLANKS;
const GREEN: Block = WAXED_WEATHERED_CUT_COPPER;
const GREEN_SLAB: Block = WAXED_WEATHERED_CUT_COPPER_SLAB;
const GREEN_STAIRS: Block = WAXED_WEATHERED_CUT_COPPER_STAIRS;
const TILES: Block = MANGROVE_PLANKS;
const TILE_SLAB: Block = MANGROVE_SLAB;
const RAIL: Block = PALE_OAK_FENCE;
const FLOOR: Block = BIRCH_PLANKS;

const SIDE_X: i32 = 124;
const SIDE_Z: i32 = 98;
/// Layers of the floors above the ground floor, and the soffit over the passage's gates.
const FLOORS: [i32; 4] = [7, 11, 15, 19];
const GATE_SOFFIT: i32 = 11;
const CORNICE: i32 = 15;

fn within(v: i32, a: i32, b: i32) -> bool {
    (a..=b).contains(&v)
}

/// The passage and its rotunda: covered walks at ground level.
fn passage(x: i32, z: i32) -> bool {
    let (dx, dz) = (f64::from(x) - 89.0, f64::from(z) - 37.0);
    within(x, 27, 89) && within(z, 34, 40)
        || within(x, 86, 92) && within(z, 5, 58)
        || dx.hypot(dz) <= 7.3
        || within(x, 86, 117) && within(z, 52, 58)
        || within(x, 111, 117) && within(z, 52, 94)
}

/// Passage cells under upper floors: the gates to the three streets.
fn gate(x: i32, z: i32) -> bool {
    passage(x, z) && (x <= 34 || z <= 16 || z >= 83)
}

fn outside_arc(x: i32, z: i32, c: (f64, f64), r: f64, west: bool, north: bool) -> bool {
    let (dx, dz) = (f64::from(x) + 0.5 - c.0, f64::from(z) + 0.5 - c.1);
    (dx < 0.0) == west && (dz < 0.0) == north && dx.hypot(dz) > r
}

const NW: ((f64, f64), f64) = ((13.5, 13.5), 8.6);
const SW: ((f64, f64), f64) = ((10.6, 28.4), 5.6);
const TOWER_BAY: ((f64, f64), f64) = ((8.6, 45.6), 4.6);

/// The palace's ground plan without the passage and the light courts.
fn plan(x: i32, z: i32) -> bool {
    let north = within(x, 5, 100)
        && within(z, 5, 33)
        && !outside_arc(x, z, NW.0, NW.1, true, true)
        && !outside_arc(x, z, SW.0, SW.1, true, false)
        && !(within(x, 18, 30) && within(z, 17, 22))
        && !(within(x, 62, 64) && within(z, 22, 26));
    let south = within(x, 4, 35)
        && within(z, 41, 56)
        && !outside_arc(x, z, TOWER_BAY.0, TOWER_BAY.1, true, true);
    let link = within(x, 36, 98) && within(z, 34, 48);
    let rear = within(x, 82, 119) && within(z, 49, 94);
    (north || south || link || rear) && !passage(x, z)
}

/// First roof layer over a cell.
fn eave(x: i32, z: i32) -> i32 {
    if within(x, 19, 35) && z >= 49 {
        13
    } else if x <= 62 && z <= 48 || x <= 35 {
        20
    } else {
        17
    }
}

fn solid(x: i32, y: i32, z: i32) -> bool {
    y < eave(x, z) && (plan(x, z) || y >= GATE_SOFFIT && gate(x, z))
}

/// Walls that touch the neighbours or face no yard: no windows.
fn blank(x: i32, z: i32, out: Dir) -> bool {
    match out {
        Dir::E => x >= 97,
        Dir::S => z >= 56 && x <= 35,
        Dir::W => x == 82 && z > 60,
        Dir::N => false,
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    shell(&mut g);
    passage_roof(&mut g);
    square_front(&mut g);
    tower_front(&mut g);
    forecourt(&mut g);
    independentei_front(&mut g);
    alecsandri_front(&mut g);
    let mut t = Turned::new(&g, TURN_DEG, PIVOT);
    debug_assert!(t.anchor == (ANCHOR_X, ANCHOR_Z), "anchor {:?}", t.anchor);
    for (u, v) in [(3.0, 12.0), (3.0, 25.0), (2.0, 48.0)] {
        free_portal(&mut t, u, v);
    }
    roofs(&mut t);
    tower(&mut t);
    let mut out = t.grid;
    tie_small(&mut out, 0, 40);
    drop_floating(&mut out, 0, 60);
    finish(&out)
}

/// Sets a portal's double door again in one line after the turn, its opening two metres wide from frame
/// point (u, v), and clears what the turn left standing before it.
fn free_portal(t: &mut Turned, u: f64, v: f64) {
    let rows = [
        t.world_cell(u + 2.5, v + 0.5),
        t.world_cell(u + 2.5, v + 1.5),
    ];
    let (x, z) = (rows[0].0.max(rows[1].0), t.world_cell(u + 0.5, v + 0.5).1);
    for (k, left) in [(0, true), (1, false)] {
        for y in 1..=3 {
            for front in x - 4..x {
                t.grid.clear(front, y, z + k);
            }
            t.grid.set(
                x,
                y,
                z + k,
                if y == 3 {
                    b(GLASS_DARK)
                } else {
                    Part::Door(Dir::E, left, y == 2)
                },
            );
            t.grid.clear(x + 1, y, z + k);
        }
    }
}

/// Whether a skin cell lies on a street or forecourt front, whose windows are drawn by hand.
fn fronted(x: i32, z: i32, out: Dir) -> bool {
    match out {
        Dir::N => z <= 13 || x <= 26 && (41..46).contains(&z),
        Dir::W => x <= 13 || x == 27,
        Dir::S => z == 94 || x <= 26 && within(z, 28, 33),
        Dir::E => false,
    }
}

/// Walls two metres thick, floors, partitions, and the plain windows of the yards and the passage.
fn shell(g: &mut Grid) {
    let mut openings: BTreeSet<(i32, i32, i32, Dir, bool)> = BTreeSet::new();
    for x in 0..SIDE_X {
        for z in 0..SIDE_Z {
            if plan(x, z) || passage(x, z) {
                let paving = if passage(x, z) && (x + z).rem_euclid(6) == 0 {
                    CUT_SANDSTONE
                } else {
                    SMOOTH_SANDSTONE
                };
                g.set(x, 0, z, b(paving));
            }
            for y in 1..eave(x, z) {
                if !solid(x, y, z) {
                    continue;
                }
                let edge = Dir::ALL.into_iter().find(|d| {
                    let (dx, dz) = d.step();
                    !solid(x + dx, y, z + dz)
                });
                let near =
                    (-2..=2).any(|dx: i32| (-2..=2).any(|dz: i32| !solid(x + dx, y, z + dz)));
                if let Some(out) = edge {
                    g.set(x, y, z, b(if y == 1 { PLINTH } else { WALL }));
                    if !fronted(x, z, out) && !blank(x, z, out) {
                        let (dx, dz) = out.step();
                        let walk = passage(x + dx, z + dz);
                        let along = if dx == 0 { x } else { z };
                        let c = along.rem_euclid(6);
                        let shop = walk && within(c, 1, 4) && within(y, 1, 3);
                        let rows = if walk {
                            within(y, 8, 10) || within(y, 17, 18)
                        } else {
                            within(y, 3, 4)
                                || within(y, 8, 9)
                                || within(y, 12, 13)
                                || within(y, 17, 18)
                        };
                        if (shop || rows && within(c, 2, 3))
                            && y < eave(x, z) - 1
                            && y != GATE_SOFFIT
                        {
                            openings.insert((x, y, z, out, shop));
                        }
                    }
                } else if near {
                    g.set(x, y, z, b(WALL));
                } else if FLOORS.contains(&y) || y == eave(x, z) - 1 {
                    g.set(x, y, z, b(FLOOR));
                } else {
                    // Partitions with doorways; a lantern under each ceiling between them.
                    let storey = FLOORS.iter().rev().find(|&&f| f < y).copied().unwrap_or(0);
                    let doorway = z.rem_euclid(6) == 2 && y - storey <= 2;
                    if x.rem_euclid(12) == 4 && !doorway {
                        g.set(x, y, z, b(WALL));
                    } else if x.rem_euclid(12) == 10
                        && z.rem_euclid(6) == 2
                        && (FLOORS.contains(&(y + 1)) || y + 2 == eave(x, z))
                    {
                        g.set(x, y, z, b(GLOWSTONE));
                    }
                }
                if gate(x, z) && y == GATE_SOFFIT {
                    g.set(x, y, z, b(WALL));
                }
            }
        }
    }
    for (x, y, z, out, shop) in openings {
        let (dx, dz) = out.step();
        if g.get(x - dx, y, z - dz).is_some() {
            g.clear(x, y, z);
            g.set(x - dx, y, z - dz, b(GLASS_DARK));
            if shop && y == 3 {
                g.set(x, 4, z, b(FRAME));
                // The shop's lamp behind its fascia, seen through the glass.
                g.set(x - dx, 4, z - dz, b(GLOWSTONE));
                if solid(x - 5 * dx, 1, z - 5 * dz) {
                    for yy in 1..=5 {
                        g.set(
                            x - 4 * dx,
                            yy,
                            z - 4 * dz,
                            b(if yy == 5 {
                                GLOWSTONE
                            } else if yy == 4 {
                                WALL
                            } else {
                                BOOKSHELF
                            }),
                        );
                    }
                }
            } else if !shop && [3, 8, 12, 17].contains(&y) {
                g.set(x, y, z, Part::Slab(TRIM_SLAB, false));
            }
        }
    }
}

/// The curved glass vault over the passage, its pale ribs, its lanterns and the lamps on its piers.
fn passage_roof(g: &mut Grid) {
    let covered = |x: i32, z: i32| passage(x, z) && !gate(x, z);
    for x in 0..SIDE_X {
        for z in 0..SIDE_Z {
            if !covered(x, z) {
                continue;
            }
            let reach = (1..6)
                .find(|r| {
                    (-r..=*r).any(|dx: i32| (-r..=*r).any(|dz: i32| !passage(x + dx, z + dz)))
                })
                .unwrap_or(6)
                .min(5);
            let rib = if within(z, 34, 40) && x < 82 || within(x, 93, 110) {
                x.rem_euclid(12) == 1
            } else {
                z.rem_euclid(12) == 1
            };
            let (low, high) =
                [(12, 13), (13, 14), (14, 15), (15, 15), (15, 15)][reach as usize - 1];
            for y in low..=high {
                g.set(x, y, z, b(if rib { TRIM } else { WHITE_STAINED_GLASS }));
            }
            let mid = z == 37 && x < 82 && x.rem_euclid(6) == 4
                || x == 89 && z.rem_euclid(6) == 4
                || z == 55 && x > 92 && x < 111 && x.rem_euclid(6) == 4
                || x == 114 && z > 58 && z.rem_euclid(6) == 4
                || (x, z) == (89, 37);
            if mid {
                for y in 10..low.max(14) {
                    g.set(
                        x,
                        y,
                        z,
                        Part::Block(if y == 10 { LANTERN } else { CHAIN_Y }),
                    );
                }
            }
            // A lamp on a bracket at every pier between the shops.
            if let Some(wall) = Dir::ALL
                .into_iter()
                .find(|d| plan(x + d.step().0, z + d.step().1))
            {
                let along = if wall.step().0 == 0 { x } else { z };
                if reach == 1 && along.rem_euclid(6) == 0 {
                    g.set(x, 4, z, Part::Slab(TRIM_SLAB, true));
                    g.set(x, 5, z, b(LANTERN));
                }
            }
        }
    }
}

/// A closed wall's window: dark glass a metre back, a pale sill, a pale arch where it is two wide;
/// `behind` metres of wall cleared inside it. Some have their white blinds half down.
fn win(f: &Face, g: &mut Grid, a: (i32, i32), y: (i32, i32), head: Head, behind: i32) {
    f.window(g, a, y, 1, GLASS_DARK, head, TRIM_STAIRS);
    for aa in a.0..=a.1 {
        for yy in y.0..=y.1 {
            for d in 2..2 + behind {
                f.clear(g, aa, yy, -d);
            }
        }
        f.put(g, aa, y.0, 0, Part::Slab(TRIM_SLAB, false));
        if head == Head::Flat && y.1 - y.0 == 2 && (a.0 * 7 + y.0 * 3).rem_euclid(5) < 2 {
            f.put(g, aa, y.1, -1, b(TRIM));
        }
    }
}

/// Shop front between two columns: glass a metre back in brown frames, the fascia, a transom light over
/// it, a white awning, warm light inside.
fn shop(f: &Face, g: &mut Grid, a: (i32, i32)) {
    f.window(g, a, (1, 3), 1, GLASS_DARK, Head::Flat, TRIM_STAIRS);
    f.window(g, a, (5, 6), 1, GLASS_DARK, Head::Flat, TRIM_STAIRS);
    f.fill(g, a, (4, 4), 0, b(FRAME));
    f.fill(g, a, (4, 4), -1, b(GLOWSTONE));
    let mid = (a.0 + a.1) / 2;
    f.fill(g, (mid, mid), (1, 6), -1, b(FRAME));
    for aa in a.0..=a.1 {
        f.put(g, aa, 4, 1, stair(TRIM_STAIRS, f.out.back()));
        // Shelves close the shop at the back.
        f.fill(
            g,
            (aa, aa),
            (1, 3),
            -4,
            b(if aa % 2 == 0 { BOOKSHELF } else { FRAME }),
        );
        f.fill(g, (aa, aa), (4, 6), -4, b(WALL));
    }
}

/// Two windows under one arch, a slim pier between them.
fn pair(f: &Face, g: &mut Grid, c: i32, y: (i32, i32), head: Head) {
    win(f, g, (c - 1, c + 1), y, head, 0);
    f.fill(g, (c, c), y, 0, b(WALL));
    f.fill(g, (c, c), y, -1, b(WALL));
}

/// One ordinary bay of the fronts, `c` its middle: shop, two floors of paired windows, the top floor.
fn bay(f: &Face, g: &mut Grid, c: i32, balconies: bool, top: bool) {
    shop(f, g, (c - 2, c + 2));
    pair(f, g, c, (8, 10), Head::Flat);
    pair(f, g, c, (12, 14), Head::Arch);
    if top {
        pair(f, g, c, (17, 18), Head::Flat);
    }
    if balconies {
        for y in [8, 12] {
            f.balcony(g, (c - 2, c + 2), y, TRIM_SLAB, IRON_BARS);
        }
    }
}

/// How a gable's outline ends over a column: a stair rising toward the middle, or a half metre.
#[derive(Clone, Copy)]
enum Cope {
    Rise(i32),
    Half(i32),
}

/// A soft round-shouldered gable from layer `foot`: `line` gives its outline from either end to the
/// middle, one metre of green coping on it, the wall two metres thick.
fn gable(f: &Face, g: &mut Grid, a: (i32, i32), foot: i32, line: &[Cope]) {
    let layer = |i: usize| match line[i] {
        Cope::Rise(y) | Cope::Half(y) => y,
    };
    for aa in a.0..=a.1 {
        let i = ((aa - a.0).min(a.1 - aa) as usize).min(line.len() - 1);
        let (top, below) = (layer(i), if i == 0 { foot } else { layer(i - 1) });
        for d in [0, -1] {
            f.fill(g, (aa, aa), (foot, top - 1), d, b(WALL));
        }
        f.fill(g, (aa, aa), (below + 1, top - 1), 0, b(GREEN));
        let inward = if aa - a.0 <= a.1 - aa {
            f.along
        } else {
            f.along.back()
        };
        f.put(
            g,
            aa,
            top,
            0,
            match line[i] {
                Cope::Rise(_) => stair(GREEN_STAIRS, inward),
                Cope::Half(_) => Part::Slab(GREEN_SLAB, false),
            },
        );
    }
}

/// The thin cornice with its balustrade and the green gutter along a front, a metre out.
fn courses(f: &Face, g: &mut Grid, a: (i32, i32), balustrade: bool, gutter: i32) {
    for aa in a.0..=a.1 {
        f.put(g, aa, CORNICE, 1, Part::Slab(TRIM_SLAB, true));
        if balustrade {
            f.put(g, aa, CORNICE + 1, 1, Part::Joined(RAIL));
        }
        f.put(g, aa, gutter, 1, Part::Slab(GREEN_SLAB, true));
    }
}

/// A gabled projection six metres wide from `a`, a metre out: the portal under its carved hood, one window
/// on each floor with a carved panel between the main ones, the oval gable window, the round gable.
fn risalit(f: &Face, g: &mut Grid, a: i32, portal: bool) {
    let p = Face {
        x: f.cell(0, 1).0,
        z: f.cell(0, 1).1,
        ..*f
    };
    let (end, mid) = (a + 5, (a + 2, a + 3));
    p.fill(g, (a, end), (2, 19), 0, b(WALL));
    p.fill(g, (a, end), (1, 1), 0, b(PLINTH));
    f.fill(g, (a, end), (1, 19), 0, b(WALL));
    win(&p, g, mid, (8, 10), Head::Flat, 1);
    p.fill(g, mid, (11, 11), 0, b(CHISELED_QUARTZ_BLOCK));
    win(&p, g, mid, (12, 14), Head::Arch, 1);
    win(&p, g, mid, (17, 18), Head::Flat, 1);
    for aa in a..=end {
        p.put(g, aa, CORNICE, 1, Part::Slab(TRIM_SLAB, true));
        p.put(g, aa, CORNICE + 1, 1, Part::Joined(RAIL));
    }
    gable(
        &p,
        g,
        (a, end),
        19,
        &[Cope::Rise(21), Cope::Rise(23), Cope::Half(24)],
    );
    p.window(
        g,
        mid,
        (22, 22),
        1,
        BLACK_STAINED_GLASS,
        Head::Flat,
        TRIM_STAIRS,
    );
    f.fill(g, mid, (22, 22), -1, b(TILES));
    p.fill(g, mid, (20, 20), 0, b(CHISELED_QUARTZ_BLOCK));
    if portal {
        // An arched doorway between short columns, the hood swinging up over it.
        p.window(g, mid, (1, 4), 1, GLASS_DARK, Head::Arch, TRIM_STAIRS);
        p.door(g, mid.0, 1, 1, true);
        p.door(g, mid.1, 1, 1, false);
        for aa in [mid.0, mid.1] {
            for y in 1..=4 {
                f.clear(g, aa, y, -1);
            }
        }
        for (side, inward) in [(a + 1, f.along), (a + 4, f.along.back())] {
            p.fill(g, (side, side), (1, 1), 1, b(PLINTH));
            p.fill(g, (side, side), (2, 4), 1, b(WALL));
            p.put(g, side, 5, 1, stair(TRIM_STAIRS, inward));
        }
        p.fill(g, mid, (5, 5), 1, b(WALL));
        p.fill(g, mid, (6, 6), 1, Part::Slab(TRIM_SLAB, false));
        p.fill(g, mid, (6, 6), 0, b(WALL));
    } else {
        shop(&p, g, (a + 1, a + 4));
        for aa in a + 1..=a + 4 {
            for y in [1, 2, 3, 5, 6] {
                f.clear(g, aa, y, -1);
            }
        }
    }
}

/// A rounded corner bay: windows at the given bearings (degrees, east toward south), balconies on two floors,
/// the cornice and gutter carried round.
fn corner(g: &mut Grid, (c, r): ((f64, f64), f64), sweep: (f64, f64), windows: &[f64]) {
    let reach = r as i32 + 3;
    let (cx, cz) = (c.0 as i32, c.1 as i32);
    let mut skin = Vec::new();
    let mut ring = Vec::new();
    for z in cz - reach..=cz + reach {
        for x in cx - reach..=cx + reach {
            let (dx, dz) = (f64::from(x) + 0.5 - c.0, f64::from(z) + 0.5 - c.1);
            let ang = dz.atan2(dx).to_degrees().rem_euclid(360.0);
            if ang < sweep.0 || ang > sweep.1 {
                continue;
            }
            let open = Dir::ALL
                .iter()
                .any(|d| !plan(x + d.step().0, z + d.step().1));
            if plan(x, z) && open {
                skin.push((x, z, ang));
            } else if !plan(x, z) && dx.hypot(dz) < r + 1.35 {
                ring.push((x, z, ang));
            }
        }
    }
    let lit = |ang: f64| {
        windows
            .iter()
            .any(|w| (ang - w).abs().to_radians() * r <= 0.95)
    };
    for &(x, z, ang) in &skin {
        for y in 1..=19 {
            g.set(x, y, z, b(if y == 1 { PLINTH } else { WALL }));
        }
        if !lit(ang) {
            continue;
        }
        // Dark glass on every inner neighbour, so no reveal looks past it.
        for (low, high) in [(1, 6), (8, 10), (12, 14), (17, 18)] {
            for y in low..=high {
                g.clear(x, y, z);
                for d in Dir::ALL {
                    let n = (x + d.step().0, z + d.step().1);
                    if plan(n.0, n.1) && !skin.iter().any(|s| (s.0, s.1) == n) {
                        g.set(n.0, y, n.1, b(GLASS_DARK));
                    }
                }
            }
            if low >= 8 {
                g.set(x, low, z, Part::Slab(TRIM_SLAB, false));
            }
        }
    }
    for &(x, z, _) in &ring {
        g.set(x, CORNICE, z, Part::Slab(TRIM_SLAB, true));
        g.set(x, CORNICE + 1, z, Part::Joined(RAIL));
        g.set(x, 19, z, Part::Slab(GREEN_SLAB, true));
        for y in [8, 12] {
            g.set(x, y - 1, z, Part::Slab(TRIM_SLAB, true));
            g.set(x, y, z, Part::Joined(IRON_BARS));
        }
    }
}

/// The square front of the larger block: two gabled projections either side of the loggias, the great
/// gable, both rounded corners.
fn square_front(g: &mut Grid) {
    let f = Face {
        x: 5,
        z: 0,
        along: Dir::S,
        out: Dir::W,
    };
    corner(g, NW, (180.0, 270.0), &[193.0, 213.0, 237.0, 257.0]);
    corner(g, SW, (90.0, 180.0), &[112.0, 158.0]);
    f.fill(g, (10, 28), (2, 19), 0, b(WALL));
    f.fill(g, (10, 28), (2, 19), -1, b(WALL));
    courses(&f, g, (16, 22), true, 19);
    shop(&f, g, (16, 22));
    // Two loggias a metre deep, each with a pair of windows in its closed back wall.
    let back = Face { x: 6, ..f };
    for y in [8, 12] {
        for a in 16..=22 {
            for yy in y..=y + 2 {
                f.clear(g, a, yy, 0);
                f.put(g, a, yy, -1, b(WALL));
                f.put(g, a, yy, -2, b(WALL));
            }
        }
        for a in [(17, 18), (20, 21)] {
            win(&back, g, a, (y, y + 2), Head::Arch, 1);
        }
    }
    for a in 16..=22 {
        f.put(g, a, 7, 1, Part::Slab(TRIM_SLAB, true));
        f.put(g, a, 8, 0, Part::Slab(TRIM_SLAB, false));
        // The wavy hood over the lower loggia, the sill of the upper one.
        f.put(
            g,
            a,
            11,
            1,
            if a % 2 == 1 {
                hung(TRIM_STAIRS, Dir::E)
            } else {
                Part::Slab(TRIM_SLAB, true)
            },
        );
        f.put(g, a, 12, 0, Part::Slab(TRIM_SLAB, false));
    }
    // The upper loggia's one wide arch.
    for (a, side) in [(16, Dir::N), (22, Dir::S)] {
        f.put(g, a, 14, 0, b(WALL));
        f.put(g, a, 13, 0, hung(TRIM_STAIRS, side));
        f.put(g, a - side.step().1, 14, 0, hung(TRIM_STAIRS, side));
    }
    for a in [(17, 18), (20, 21)] {
        win(&f, g, a, (17, 18), Head::Flat, 0);
    }
    // The great gable: three attic windows, the rosette.
    let main = [
        Cope::Rise(24),
        Cope::Rise(26),
        Cope::Half(27),
        Cope::Half(27),
        Cope::Half(27),
    ];
    gable(&f, g, (15, 23), 19, &main);
    for a in [17, 19, 21] {
        f.window(
            g,
            (a, a),
            (21, 22),
            1,
            BLACK_STAINED_GLASS,
            Head::Flat,
            TRIM_STAIRS,
        );
        f.put(g, a, 21, 0, Part::Slab(TRIM_SLAB, false));
    }
    for (a, y) in [(18, 24), (19, 24), (20, 24), (19, 25)] {
        f.window(
            g,
            (a, a),
            (y, y),
            1,
            BLACK_STAINED_GLASS,
            Head::Flat,
            TRIM_STAIRS,
        );
    }
    f.fill(g, (16, 22), (20, 25), -2, b(TILES));
    risalit(&f, g, 10, true);
    risalit(&f, g, 23, true);
}

/// The smaller block's front: the tower's rounded bay, a gabled projection, one plain bay.
fn tower_front(g: &mut Grid) {
    let f = Face {
        x: 4,
        z: 0,
        along: Dir::S,
        out: Dir::W,
    };
    corner(g, TOWER_BAY, (180.0, 270.0), &[202.0, 248.0]);
    f.fill(g, (46, 56), (2, 19), 0, b(WALL));
    f.fill(g, (46, 56), (2, 19), -1, b(WALL));
    courses(&f, g, (47, 56), false, 19);
    risalit(&f, g, 46, true);
    bay(&f, g, 54, true, true);
}

/// The forecourt: three balconied bays on each side and the gate to the passage at its end, with
/// the stained-glass eagle in the head of its arch.
fn forecourt(g: &mut Grid) {
    let north = Face {
        x: 0,
        z: 33,
        along: Dir::E,
        out: Dir::S,
    };
    let south = Face {
        x: 0,
        z: 41,
        along: Dir::E,
        out: Dir::N,
    };
    for (f, from) in [(&north, 11), (&south, 9)] {
        f.fill(g, (from, 26), (19, 19), 1, Part::Slab(GREEN_SLAB, true));
        f.fill(
            g,
            (from, 26),
            (CORNICE, CORNICE),
            1,
            Part::Slab(TRIM_SLAB, true),
        );
        for c in [13, 18, 23] {
            bay(f, g, c, true, true);
        }
    }
    let f = Face {
        x: 27,
        z: 0,
        along: Dir::S,
        out: Dir::W,
    };
    arch(&f, g, 37, true);
    f.fill(
        g,
        (34, 40),
        (CORNICE, CORNICE),
        1,
        Part::Slab(TRIM_SLAB, true),
    );
    f.fill(g, (34, 40), (19, 19), 1, Part::Slab(GREEN_SLAB, true));
    pair(&f, g, 37, (12, 14), Head::Arch);
    pair(&f, g, 37, (17, 18), Head::Flat);
    // The small curved gable with its round window.
    gable(
        &f,
        g,
        (35, 39),
        19,
        &[Cope::Rise(21), Cope::Half(23), Cope::Half(23)],
    );
    f.window(
        g,
        (37, 37),
        (21, 21),
        1,
        BLACK_STAINED_GLASS,
        Head::Flat,
        TRIM_STAIRS,
    );
}

/// An arched gateway seven metres wide in a wall, `c` its middle, glass in its head: at the square's
/// gate the stained-glass eagle, rows from the top, half of each from its middle outward.
fn arch(f: &Face, g: &mut Grid, c: i32, eagle: bool) {
    const PICTURE: [[Block; 4]; 5] = [
        [BLUE_STAINED_GLASS, BLUE_STAINED_GLASS, WALL, WALL],
        [
            BLUE_STAINED_GLASS,
            BLACK_STAINED_GLASS,
            BLACK_STAINED_GLASS,
            WALL,
        ],
        [
            BLACK_STAINED_GLASS,
            LIGHT_BLUE_STAINED_GLASS,
            LIGHT_BLUE_STAINED_GLASS,
            LIME_STAINED_GLASS,
        ],
        [
            ORANGE_STAINED_GLASS,
            RED_STAINED_GLASS,
            ORANGE_STAINED_GLASS,
            LIME_STAINED_GLASS,
        ],
        [
            LIME_STAINED_GLASS,
            LIME_STAINED_GLASS,
            LIME_STAINED_GLASS,
            LIME_STAINED_GLASS,
        ],
    ];
    for a in c - 3..=c + 3 {
        for y in 1..GATE_SOFFIT {
            if y < 6 {
                f.clear(g, a, y, 0);
                continue;
            }
            let block = PICTURE[(10 - y) as usize][(a - c).unsigned_abs() as usize];
            f.put(
                g,
                a,
                y,
                0,
                b(if eagle || block == WALL {
                    block
                } else {
                    WHITE_STAINED_GLASS
                }),
            );
        }
    }
}

/// Strada Independenței: the corner block's bays between two gabled projections, the tall gabled section
/// under the pyramid roof, the lower wing with the passage's north gate.
fn independentei_front(g: &mut Grid) {
    let f = Face {
        x: 0,
        z: 5,
        along: Dir::E,
        out: Dir::N,
    };
    f.fill(g, (13, 100), (2, 6), 0, b(WALL));
    courses(&f, g, (19, 32), true, 19);
    risalit(&f, g, 13, false);
    for c in [20, 25, 30] {
        bay(&f, g, c, true, true);
    }
    risalit(&f, g, 33, true);
    // The tall section: piers through both main floors, three arched windows, a high rounded gable.
    f.fill(g, (39, 62), (19, 19), 1, Part::Slab(GREEN_SLAB, true));
    for c in [41, 59] {
        shop(&f, g, (c - 2, c + 2));
        pair(&f, g, c, (8, 10), Head::Flat);
        pair(&f, g, c, (12, 14), Head::Arch);
        pair(&f, g, c, (17, 18), Head::Flat);
        f.balcony(g, (c - 2, c + 2), 8, TRIM_SLAB, IRON_BARS);
    }
    let p = Face { z: 4, ..f };
    p.fill(g, (44, 56), (7, 19), 0, b(WALL));
    p.fill(g, (44, 56), (7, 7), 1, Part::Slab(TRIM_SLAB, true));
    let line = [
        Cope::Rise(21),
        Cope::Rise(23),
        Cope::Rise(24),
        Cope::Half(25),
        Cope::Rise(25),
        Cope::Half(26),
        Cope::Half(26),
    ];
    gable(&p, g, (44, 56), 19, &line);
    f.fill(g, (45, 55), (20, 22), -1, b(TILES));
    for c in [46, 50, 54] {
        shop(&f, g, (c - 1, c + 1));
        win(&p, g, (c - 1, c), (8, 10), Head::Flat, 1);
        p.fill(g, (c - 1, c), (12, 12), 0, b(CHISELED_QUARTZ_BLOCK));
        win(&p, g, (c - 1, c), (13, 16), Head::Arch, 1);
    }
    for (a, y) in [(48, 21), (49, 21), (51, 21), (52, 21), (50, 22), (50, 21)] {
        p.window(
            g,
            (a, a),
            (y, y),
            1,
            BLACK_STAINED_GLASS,
            Head::Flat,
            TRIM_STAIRS,
        );
    }
    // The lower wing: tall arched windows under oval ones, piers that rise through the eaves.
    f.fill(g, (63, 100), (16, 16), 1, Part::Slab(GREEN_SLAB, true));
    for a in [63, 69, 75, 81, 97] {
        f.fill(g, (a, a), (1, 18), 1, b(WALL));
        f.fill(g, (a, a), (16, 18), 0, b(WALL));
        f.put(g, a, 19, 1, Part::Slab(GREEN_SLAB, false));
        f.put(g, a, 19, 0, Part::Slab(GREEN_SLAB, false));
    }
    for c in [66, 72, 78, 84, 94] {
        shop(&f, g, (c - 1, c + 1));
        win(&f, g, (c - 1, c), (8, 11), Head::Arch, 0);
        win(&f, g, (c - 1, c), (13, 14), Head::Flat, 0);
    }
    arch(&f, g, 89, false);
    pair(&f, g, 89, (12, 14), Head::Arch);
}

/// Strada Vasile Alecsandri: four storeys, the passage's south gate under a curved gable (est.).
fn alecsandri_front(g: &mut Grid) {
    let f = Face {
        x: 0,
        z: 94,
        along: Dir::E,
        out: Dir::S,
    };
    f.fill(g, (82, 119), (16, 16), 1, Part::Slab(GREEN_SLAB, true));
    for c in [85, 90, 95, 100, 105] {
        bay(&f, g, c, c % 10 == 0, false);
    }
    arch(&f, g, 114, false);
    pair(&f, g, 114, (12, 14), Head::Arch);
    let line = [
        Cope::Rise(18),
        Cope::Rise(20),
        Cope::Rise(21),
        Cope::Half(22),
        Cope::Half(22),
    ];
    gable(&f, g, (110, 118), 16, &line);
    f.window(
        g,
        (113, 115),
        (19, 19),
        1,
        BLACK_STAINED_GLASS,
        Head::Flat,
        TRIM_STAIRS,
    );
}

/// The mansard of the street wings, in whole rows of tiles: three steep ones, then half a metre to the row.
fn mansard(d: f64) -> f64 {
    let row = d.max(0.0).floor();
    if row < 3.0 {
        row + 1.0
    } else {
        3.0 + 0.5 * (row - 2.0)
    }
}

fn steep(d: f64) -> f64 {
    d.max(0.0).floor() + 1.0
}

const NO_GABLE: [bool; 4] = [false; 4];

fn hip(rect: (f64, f64, f64, f64), eave: i32, cap: f64) -> Hip {
    Hip {
        rect,
        eave,
        slope: mansard,
        cap,
        gable: NO_GABLE,
    }
}

fn roofs(t: &mut Turned) {
    let roofs = [
        hip((5.0, 24.0, 5.0, 34.0), 20, 7.0),
        hip((5.0, 47.0, 5.0, 17.0), 20, 5.0),
        hip((5.0, 63.0, 23.0, 34.0), 20, 5.0),
        hip((31.0, 44.0, 5.0, 34.0), 20, 5.0),
        Hip {
            slope: steep,
            ..hip((39.0, 62.0, 5.0, 25.0), 20, 9.0)
        },
        hip((60.0, 101.0, 5.0, 17.0), 17, 4.5),
        hip((60.0, 86.0, 23.0, 34.0), 17, 4.5),
        hip((93.0, 101.0, 5.0, 49.0), 17, 4.0),
        Hip {
            gable: [false, false, false, true],
            ..hip((4.0, 19.0, 41.0, 57.0), 20, 6.0)
        },
        hip((4.0, 63.0, 41.0, 49.0), 20, 4.0),
        hip((60.0, 86.0, 41.0, 49.0), 17, 4.0),
        hip((82.0, 120.0, 83.0, 95.0), 17, 4.5),
        hip((82.0, 94.0, 49.0, 95.0), 17, 4.5),
        hip((27.0, 35.0, 30.0, 45.0), 20, 4.0),
    ];
    let top = |u: f64, v: f64| {
        let (x, z) = (u.floor() as i32, v.floor() as i32);
        let y = eave(x, z);
        // The gables stand in front of the tiles, their windows look into the dark.
        let gable = within(x, 5, 6) && within(z, 10, 28)
            || x == 4 && within(z, 46, 51)
            || x == 27 && within(z, 35, 39)
            || z == 5 && (within(x, 13, 18) || within(x, 33, 38) || within(x, 44, 56))
            || z == 94 && within(x, 110, 118);
        if gable || !solid(x, y - 1, z) {
            return None;
        }
        // Between the wings a flat deck, one layer over the walls.
        // Round the clock tower only a low skirt of tiles.
        let skirt = 20.6 + ((u - TOWER.0).hypot(v - TOWER.1) - 6.0).max(0.0);
        highest(&roofs, u, v)
            .filter(|r| r.1 == y)
            .map(|r| {
                (
                    if y == 20 && v > 40.0 {
                        r.0.min(skirt)
                    } else {
                        r.0
                    },
                    r.1,
                )
            })
            .or(Some((f64::from(y) + 0.6, y)))
    };
    let deck = |u: f64, v: f64| {
        highest(&roofs, u, v).is_none_or(|r| r.1 != eave(u.floor() as i32, v.floor() as i32))
    };
    let span = (0.0, f64::from(SIDE_X), 0.0, f64::from(SIDE_Z));
    t.roof(
        span,
        LIGHT_GRAY_CONCRETE,
        SMOOTH_STONE_SLAB,
        WALL,
        &|u, v| top(u, v).filter(|_| deck(u, v)),
    );
    t.roof(span, TILES, TILE_SLAB, WALL, &|u, v| {
        top(u, v).filter(|_| !deck(u, v))
    });
    // The two iron finials of the pavilion ridge and the garland between them, the gilt knob on the pyramid.
    for v in [16.0, 23.0] {
        let (x, z) = t.world_cell(14.5, v);
        t.grid.set(x, 27, z, b(GREEN));
        for y in 28..=30 {
            t.grid.set(x, y, z, Part::Joined(IRON_BARS));
        }
    }
    let (x, z) = t.world_cell(50.5, 15.0);
    for (y, p) in [(29, b(GOLD_BLOCK)), (30, Part::Joined(IRON_BARS))] {
        t.grid.set(x, y, z, p);
    }
}

const TOWER: (f64, f64) = (8.6, 45.6);

/// The clock tower: a slim round shaft seven metres across with a ring of arched windows, the mosaic
/// band with a clock on every side, the slender green spire and its finial.
fn tower(t: &mut Turned) {
    let (x, z) = t.world_cell(TOWER.0, TOWER.1);
    let radius = |y: i32| match y {
        ..=26 => 3.3,
        27 => 2.9,
        28 | 29 => 2.5,
        30 | 31 => 2.1,
        32 | 33 => 1.5,
        34..=36 => 1.1,
        _ => 0.5,
    };
    for y in 18..=38 {
        for dz in -4..=4i32 {
            for dx in -4..=4i32 {
                let dist = f64::from(dx).hypot(f64::from(dz));
                if dist > radius(y) || y < 27 && dist < 1.9 {
                    continue;
                }
                let light = matches!((dx.abs(), dz.abs()), (3, 0) | (0, 3) | (2, 2));
                let block = match y {
                    21 | 22 if light => BLACK_STAINED_GLASS,
                    23 => TRIM,
                    24..=26 => WAXED_OXIDIZED_CUT_COPPER,
                    27.. => GREEN,
                    _ => WALL,
                };
                t.grid.set(x + dx, y, z + dz, b(block));
            }
        }
    }
    for y in 39..=41 {
        t.grid.set(x, y, z, Part::Joined(IRON_BARS));
    }
    // Clock faces three metres across standing out of the band, their corners cut, dark hands at three o'clock.
    for out in Dir::ALL {
        let face = Face {
            x: x + out.step().0 * 4,
            z: z + out.step().1 * 4,
            along: if out.step().0 == 0 { Dir::E } else { Dir::S },
            out,
        };
        for a in -1..=1i32 {
            for y in 24..=26 {
                let inward = if a < 0 { face.along } else { face.along.back() };
                let part = match (a, y) {
                    (0, _) | (_, 25) => b(TRIM),
                    (_, 26) => stair(TRIM_STAIRS, inward),
                    _ => hung(TRIM_STAIRS, inward),
                };
                face.put(&mut t.grid, a, y, 0, part);
            }
        }
        let right = if matches!(out, Dir::E | Dir::N) {
            -1
        } else {
            1
        };
        face.put(&mut t.grid, 0, 26, 1, Part::Joined(DARK_OAK_FENCE));
        face.put(&mut t.grid, 0, 25, 1, Part::Joined(DARK_OAK_FENCE));
        face.put(
            &mut t.grid,
            right,
            25,
            1,
            b(if out.step().0 == 0 { CHAIN_X } else { CHAIN_Z }),
        );
    }
}
