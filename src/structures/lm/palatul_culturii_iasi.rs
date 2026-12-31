//! Palatul Culturii (Palace of Culture), Iasi (Q2522104), at one block per metre, x east, y up, z south.
//!
//! Neo-Gothic palace (I. D. Berindei, 1906-1925): a ring of wings round two inner courtyards, with
//! the 55 m clock tower (donjon with the entrance portal, clock dials of 3.25 m on three sides,
//! crenellated gallery, pointed helm and eagle) in the middle of the north-west front.
//! Sources: Wikipedia "Palace of Culture (Iasi)" (height 55 m, 3.25 m clock dials, two entrance
//! towers, watch tower on the right) and OSM: relation 399268 / way 173929238 (outline 137 x 66 m
//! body, two courtyards) and way 1126933586 (tower part, height=55). Eaves (15 m) and ridge heights
//! are estimated from photographs.
//!
//! The model is built square in its own frame (u along the front, v toward the back, tower on the
//! -v side) and then turned onto the OSM bearing with `kit::turn`.

use super::kit::*;

/// Centre of the OSM outline (way 173929238).
pub const LAT: f64 = 47.1574622;
pub const LON: f64 = 27.5868826;
/// OSM elements the model replaces besides those tagged `wikidata=Q2522104`: the tower part.
pub const OSM_IDS: &[(&str, u64)] = &[("way", 1_126_933_586)];
/// Model XZ that lands on (`LAT`, `LON`).
pub const ANCHOR_X: f64 = 79.0;
pub const ANCHOR_Z: f64 = 38.0;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 2;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 90.0;
pub const SUPPRESS_HALF_Z: f64 = 75.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 88;
pub const HEIGHT: i32 = 55;

const G: i32 = GROUND_Y;
/// The front runs along this bearing (degrees, east toward south): OSM min-rectangle axis 158.5 = -21.5.
const TURN_DEG: f64 = -21.5;
/// Pivot of the turn in the square frame (u, v metres): the OSM outline centre.
const PIVOT: (f64, f64) = (-1.8, -9.3);
/// Square-frame offsets so that every cell is at x, z >= 0.
const OU: i32 = 90;
const OV: i32 = 40;
/// Plan grid size (cells).
const NU: i32 = 180;
const NV: i32 = 90;

/// Body block: u0, u1, v0, v1 (end exclusive), metres from the square frame's origin.
const BODY: [i32; 4] = [-71, 66, -22, 44];
/// West end wing (lapidarium) and east end wing (watch tower).
const WEST: [i32; 4] = [-83, -71, -14, 2];
const EAST: [i32; 4] = [66, 79, -12, -2];
/// The two inner courtyards.
const COURT_A: [i32; 4] = [-44, -17, -3, 31];
const COURT_B: [i32; 4] = [11, 37, -2, 30];
/// Clock tower footprint (10 m proud of the front wall) and its centre line.
const TOWER: [i32; 4] = [-9, 3, -32, -20];
const TOWER_U: i32 = -3;
/// Entrance gates in the front wall (centre u).
const GATES: [i32; 2] = [-31, 24];

/// Wall height (eave course) and where the roofs start, and the rise before they flatten.
const EAVE: i32 = 15;
const ROOF_Y: i32 = 16;
const ROOF_CAP: i32 = 9;
/// The east wing runs up as the watch tower.
const WATCH_TOP: i32 = 31;

const WALL: Block = SMOOTH_SANDSTONE;
const WALL_SL: Block = CUT_SANDSTONE_SLAB;
const TRIM: Block = SMOOTH_QUARTZ;
const TRIM_ST: Block = SMOOTH_QUARTZ_STAIRS;
const TRIM_SL: Block = SMOOTH_QUARTZ_SLAB;
const PLINTH: Block = STONE_BRICKS;
const ROOF: Block = DEEPSLATE_TILES;
const ROOF_ST: Block = DEEPSLATE_TILE_STAIRS;
const PANE: Block = GRAY_STAINED_GLASS;
const GOLD: Block = GOLD_BLOCK;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Reg {
    None,
    Body,
    West,
    East,
}

fn inside(r: [i32; 4], u: i32, v: i32) -> bool {
    u >= r[0] && u < r[1] && v >= r[2] && v < r[3]
}

fn region(u: i32, v: i32) -> Reg {
    if inside(EAST, u, v) {
        Reg::East
    } else if inside(WEST, u, v) {
        Reg::West
    } else if inside(BODY, u, v) && !inside(COURT_A, u, v) && !inside(COURT_B, u, v) {
        Reg::Body
    } else {
        Reg::None
    }
}

/// Plan of the palace: region and Chebyshev distance to the outside, over the whole mask (`d`,
/// walls and windows) and within its own region (`dr`, roof rings).
struct Plan {
    reg: Vec<Reg>,
    d: Vec<i32>,
    dr: Vec<i32>,
}

impl Plan {
    fn new() -> Plan {
        let n = (NU * NV) as usize;
        let mut reg = vec![Reg::None; n];
        for iv in 0..NV {
            for iu in 0..NU {
                reg[(iv * NU + iu) as usize] = region(iu - OU, iv - OV);
            }
        }
        let mut p = Plan {
            reg,
            d: vec![0; n],
            dr: vec![0; n],
        };
        p.d = p.distance(false);
        p.dr = p.distance(true);
        p
    }

    fn at(u: i32, v: i32) -> Option<usize> {
        let (iu, iv) = (u + OU, v + OV);
        ((0..NU).contains(&iu) && (0..NV).contains(&iv)).then(|| (iv * NU + iu) as usize)
    }

    fn reg(&self, u: i32, v: i32) -> Reg {
        Self::at(u, v).map_or(Reg::None, |i| self.reg[i])
    }

    fn d(&self, u: i32, v: i32) -> i32 {
        Self::at(u, v).map_or(0, |i| self.d[i])
    }

    fn dr(&self, u: i32, v: i32) -> i32 {
        Self::at(u, v).map_or(0, |i| self.dr[i])
    }

    /// Chebyshev distance of each mask cell to the nearest cell outside (of its region if `by_region`).
    fn distance(&self, by_region: bool) -> Vec<i32> {
        let n = self.reg.len();
        let same = |a: usize, b: usize| {
            if by_region {
                self.reg[a] == self.reg[b]
            } else {
                self.reg[b] != Reg::None
            }
        };
        let mut d: Vec<i32> = (0..n)
            .map(|i| if self.reg[i] == Reg::None { 0 } else { 999 })
            .collect();
        loop {
            let mut changed = false;
            for iv in 0..NV {
                for iu in 0..NU {
                    let i = (iv * NU + iu) as usize;
                    if self.reg[i] == Reg::None {
                        continue;
                    }
                    let mut best = 999;
                    for (du, dv) in [
                        (-1, -1),
                        (0, -1),
                        (1, -1),
                        (-1, 0),
                        (1, 0),
                        (-1, 1),
                        (0, 1),
                        (1, 1),
                    ] {
                        let (ju, jv) = (iu + du, iv + dv);
                        let nb = if !(0..NU).contains(&ju) || !(0..NV).contains(&jv) {
                            0
                        } else {
                            let j = (jv * NU + ju) as usize;
                            if same(i, j) {
                                d[j]
                            } else {
                                0
                            }
                        };
                        best = best.min(nb + 1);
                    }
                    if best < d[i] {
                        d[i] = best;
                        changed = true;
                    }
                }
            }
            if !changed {
                return d;
            }
        }
    }
}

fn put(g: &mut Grid, u: i32, h: i32, v: i32, p: Part) {
    g.set(u + OU, G + h, v + OV, p);
}

fn clear(g: &mut Grid, u: i32, h: i32, v: i32) {
    g.clear(u + OU, G + h, v + OV);
}

/// The 4-neighbour directions with their (du, dv) steps (N = -v, S = +v, W = -u, E = +u).
fn steps() -> [(Dir, i32, i32); 4] {
    [
        (Dir::S, 0, 1),
        (Dir::N, 0, -1),
        (Dir::E, 1, 0),
        (Dir::W, -1, 0),
    ]
}

/// Window rows of the floors: (first, last) layer.
fn window_row(h: i32, tall: bool) -> Option<(i32, i32)> {
    let rows: &[(i32, i32)] = if tall {
        &[(19, 23), (26, 30)]
    } else {
        &[(2, 6), (9, 13)]
    };
    rows.iter().copied().find(|&(a, z)| h >= a && h <= z)
}

/// One wall cell on the outer face; `None` clears it (window reveal). `t` runs along the wall.
fn face_part(h: i32, t: i32, out: Dir, quoin: bool, tall: bool, blind: bool) -> Option<Part> {
    if h <= 1 {
        return Some(b(PLINTH));
    }
    let bay = t.rem_euclid(4);
    let windowed = (1..=2).contains(&bay) && !quoin && !blind;
    if let (true, Some((a, z))) = (windowed, window_row(h, tall)) {
        return if h == z {
            Some(hung(TRIM_ST, out.back()))
        } else if h == a {
            Some(Part::Slab(TRIM_SL, false))
        } else {
            None
        };
    }
    Some(if h == EAVE && !tall || h == WATCH_TOP && tall {
        b(TRIM)
    } else if h == EAVE - 1 && !tall {
        hung(TRIM_ST, out.back())
    } else if h == 7 && !tall || quoin {
        b(TRIM)
    } else {
        b(WALL)
    })
}

/// Foundation, walls with windows and string courses, glass behind every opened window.
fn walls(g: &mut Grid, plan: &Plan) {
    let mut opened: Vec<(i32, i32, i32, Dir)> = Vec::new();
    for v in -OV..NV - OV {
        for u in -OU..NU - OU {
            let d = plan.d(u, v);
            if d == 0 {
                continue;
            }
            for h in -G..0 {
                put(g, u, h, v, b(PLINTH));
            }
            let east = plan.reg(u, v) == Reg::East;
            for h in 0..=(if east { WATCH_TOP } else { EAVE }) {
                // the watch tower's upper stage is walled by its own region
                let tall = h > EAVE;
                let dd = if tall { plan.dr(u, v) } else { d };
                if dd == 0 || dd > 2 {
                    continue;
                }
                if dd == 2 {
                    put(g, u, h, v, b(WALL));
                    continue;
                }
                let pick = |same: bool| {
                    steps()
                        .iter()
                        .find(|&&(_, du, dv)| {
                            if same {
                                plan.reg(u + du, v + dv) != plan.reg(u, v)
                            } else {
                                plan.d(u + du, v + dv) == 0
                            }
                        })
                        .map(|&(dir, ..)| dir)
                };
                let Some(out) = pick(tall) else {
                    // concave corner: only a diagonal is outside
                    put(g, u, h, v, b(if h > 1 { TRIM } else { PLINTH }));
                    continue;
                };
                let (du, dv) = out.step();
                let blind = plan.d(u + du, v + dv) > 0;
                let n_out = steps()
                    .iter()
                    .filter(|&&(_, a, c)| plan.d(u + a, v + c) == 0)
                    .count();
                let t = if matches!(out, Dir::N | Dir::S) {
                    u - TOWER_U
                } else {
                    v
                };
                match face_part(h, t, out, n_out > 1, tall || east && h > EAVE, blind) {
                    Some(p) => put(g, u, h, v, p),
                    None => opened.push((u, h, v, out)),
                }
            }
        }
    }
    for (u, h, v, out) in opened {
        let (du, dv) = out.back().step();
        put(g, u + du, h, v + dv, b(PANE));
    }
}

/// Hip roofs: one ring of stairs per region, each ring a metre higher and inset, flattening at the cap.
fn roofs(g: &mut Grid, plan: &Plan) {
    for v in -OV..NV - OV {
        for u in -OU..NU - OU {
            let reg = plan.reg(u, v);
            if reg == Reg::None {
                continue;
            }
            let (base, cap) = match reg {
                Reg::East => (WATCH_TOP + 1, 5),
                Reg::West => (ROOF_Y, 6),
                _ => (ROOF_Y, ROOF_CAP),
            };
            let d = plan.dr(u, v);
            let y = base + (d - 1).min(cap);
            let higher = steps()
                .iter()
                .filter(|&&(_, du, dv)| plan.dr(u + du, v + dv) > d)
                .max_by_key(|&&(_, du, dv)| plan.dr(u + du, v + dv))
                .map(|&(dir, ..)| dir);
            let part = match higher {
                Some(dir) if d <= cap => stair(ROOF_ST, dir),
                _ => b(ROOF),
            };
            // the flat top over the central hall is the glass roof
            let glass = d > cap + 1 && reg == Reg::Body && (-17..11).contains(&u);
            put(g, u, y, v, if glass { b(GLASS) } else { part });
            if g.get(u + OU, G + y - 1, v + OV).is_none() {
                put(g, u, y - 1, v, b(ROOF));
            }
            // dormer in the second ring above every first window bay
            if d == 2 && reg == Reg::Body {
                let ones: Vec<Dir> = steps()
                    .iter()
                    .filter(|&&(_, du, dv)| plan.dr(u + du, v + dv) == 1)
                    .map(|&(dir, ..)| dir)
                    .collect();
                if let [out] = ones[..] {
                    let t = if matches!(out, Dir::N | Dir::S) {
                        u - TOWER_U
                    } else {
                        v
                    };
                    if t.rem_euclid(4) == 1 {
                        put(g, u, y, v, b(PANE));
                        put(g, u, y + 1, v, stair(ROOF_ST, out.back()));
                    }
                }
            }
        }
    }
}

/// Pinnacle: a slim quartz shaft with a wall finial and a rod.
fn pinnacle(g: &mut Grid, u: i32, v: i32, h0: i32, len: i32) {
    for h in h0..h0 + len {
        put(g, u, h, v, b(QUARTZ_BRICKS));
    }
    put(g, u, h0 + len, v, Part::Joined(STONE_BRICK_WALL));
    put(g, u, h0 + len + 1, v, b(LIGHTNING_ROD));
}

/// Round turret on the cell (cu, cv): solid drum from `h0` to `top` with slits, conical slate roof, finial.
fn turret(g: &mut Grid, cu: i32, cv: i32, r: f64, (h0, top): (i32, i32), cone: i32) {
    let reach = r.ceil() as i32;
    for dv in -reach..=reach {
        for du in -reach..=reach {
            let dist = f64::from(du * du + dv * dv).sqrt();
            let (u, v) = (cu + du, cv + dv);
            if dist <= r {
                for h in h0..=top {
                    let rim = dist > r - 1.0;
                    let slit =
                        rim && h >= top - 6 && h <= top - 3 && (du == 0 || dv == 0) && h0 == 0;
                    let blk = if h < 2 && h0 == 0 {
                        PLINTH
                    } else if slit {
                        PANE
                    } else if h == top || h == EAVE && h0 == 0 {
                        TRIM
                    } else if rim && (h - h0) % 6 == 5 {
                        CALCITE
                    } else {
                        WALL
                    };
                    put(g, u, h, v, b(blk));
                }
            }
            for j in 0..cone {
                let rr = (r + 0.4) * (1.0 - f64::from(j) / f64::from(cone));
                if dist <= rr || dist == 0.0 {
                    put(g, u, top + 1 + j, v, b(ROOF));
                }
            }
        }
    }
    put(g, cu, top + 1 + cone, cv, b(GOLD));
    put(g, cu, top + 2 + cone, cv, b(LIGHTNING_ROD));
}

/// Gate bay in the front wall: pointed portal, stepped gable with pinnacles above the eave.
fn gate(g: &mut Grid, uc: i32) {
    for h in 0..=7 {
        let hw = if h <= 5 { 2 } else { 1 };
        for u in uc - hw..uc + hw {
            for v in [-22, -21] {
                clear(g, u, h, v);
            }
            put(g, u, h, -20, b(DARK_OAK_PLANKS));
        }
        for u in [uc - hw - 1, uc + hw] {
            put(g, u, h, -22, b(TRIM));
        }
    }
    for u in uc - 2..uc + 2 {
        put(g, u, 8, -22, b(TRIM));
    }
    // stepped gable
    let widths = [8, 8, 6, 6, 4, 4, 2, 2];
    for (i, &w) in widths.iter().enumerate() {
        let h = ROOF_Y + i as i32;
        for u in uc - w / 2..uc + w / 2 {
            for v in [-22, -21] {
                put(g, u, h, v, b(WALL));
            }
        }
        if i > 0 && w < widths[i - 1] {
            for u in [uc - widths[i - 1] / 2, uc + widths[i - 1] / 2 - 1] {
                if u < uc - w / 2 || u >= uc + w / 2 {
                    for v in [-22, -21] {
                        put(g, u, h, v, Part::Slab(WALL_SL, false));
                    }
                }
            }
        }
    }
    for u in [uc - 1, uc] {
        for h in ROOF_Y + 1..=ROOF_Y + 3 {
            clear(g, u, h, -22);
            put(g, u, h, -21, b(PANE));
        }
    }
    put(g, uc - 1, ROOF_Y + 8, -22, stair(TRIM_ST, Dir::E));
    put(g, uc, ROOF_Y + 8, -22, stair(TRIM_ST, Dir::W));
    pinnacle(g, uc - 5, -22, ROOF_Y, 4);
    pinnacle(g, uc + 4, -22, ROOF_Y, 4);
}

/// A clock dial on a tower face: 3.25 m white face in a gilt rim (6 m disc) inside a trim frame, flush with the wall.
/// `c` is the face's centre cell index along the wall.
fn dial(g: &mut Grid, face: Dir, c: i32, h: i32) {
    for dh in -4..=3 {
        for dc in -4..=3 {
            let r = ((f64::from(dc) + 0.5).powi(2) + (f64::from(dh) + 0.5).powi(2)).sqrt();
            let blk = if r <= 2.2 {
                if (-1..=0).contains(&dc) && (-1..=0).contains(&dh) {
                    BLACK_CONCRETE
                } else {
                    WHITE_CONCRETE
                }
            } else if r <= 3.1 {
                GOLD
            } else {
                TRIM
            };
            let (u, v) = match face {
                Dir::N => (c + dc, TOWER[2]),
                Dir::E => (TOWER[1] - 1, c + dc),
                _ => (TOWER[0], c + dc),
            };
            put(g, u, h + dh, v, b(blk));
        }
    }
}

/// The clock tower: portal, bands and narrow windows, three dials, crenellated gallery, helm, eagle.
fn tower(g: &mut Grid) {
    let [u0, u1, v0, v1] = TOWER;
    let (shaft, gallery) = (39, 42);
    let vc = (v0 + v1) / 2;
    // solid shell two thick, hollow inside; the body's roof inside the footprint is cleared
    for v in v0..v1 {
        for u in u0..u1 {
            let side = (u - u0).min(u1 - 1 - u);
            let end = (v - v0).min(v1 - 1 - v);
            let dd = side.min(end) + 1;
            for h in -G..=shaft {
                if h < 0 {
                    put(g, u, h, v, b(PLINTH));
                } else if dd <= 2 {
                    let out = if v == v0 {
                        Dir::N
                    } else if v == v1 - 1 {
                        Dir::S
                    } else if u == u0 {
                        Dir::W
                    } else {
                        Dir::E
                    };
                    let blk = if h < 2 {
                        b(PLINTH)
                    } else if side < 2 && end < 2
                        || (dd == 1 && (u == u0 + 1 || u == u1 - 2) && v == v0)
                        || matches!(h, 16 | 28 | 38)
                    {
                        b(TRIM)
                    } else if h == shaft && dd == 1 {
                        hung(TRIM_ST, out.back())
                    } else {
                        b(WALL)
                    };
                    put(g, u, h, v, blk);
                } else {
                    clear(g, u, h, v);
                }
            }
        }
    }
    // front: three pointed windows over the portal, slits on the flanks
    for u in [TOWER_U - 4, TOWER_U + 3] {
        for h in 18..=25 {
            clear(g, u, h, v0);
            put(g, u, h, v0 + 1, b(PANE));
        }
    }
    for h in 18..=24 {
        for u in [TOWER_U - 1, TOWER_U] {
            clear(g, u, h, v0);
            put(g, u, h, v0 + 1, b(PANE));
        }
    }
    for u in [TOWER_U - 1, TOWER_U] {
        put(g, u, 25, v0, hung(TRIM_ST, Dir::S));
    }
    for v in [vc - 3, vc + 1] {
        for h in 20..=26 {
            for (uf, ui) in [(u0, u0 + 1), (u1 - 1, u1 - 2)] {
                clear(g, uf, h, v);
                put(g, ui, h, v, b(PANE));
            }
        }
    }
    // pointed portal, 6 wide, through the tower and the body's front wall
    let rows = [6, 6, 6, 6, 6, 6, 6, 6, 4, 4, 2];
    for (h, &w) in rows.iter().enumerate() {
        let h = h as i32;
        for u in TOWER_U - w / 2..TOWER_U + w / 2 {
            for v in v0..v1 + 2 {
                clear(g, u, h, v);
            }
        }
        for u in [TOWER_U - w / 2 - 1, TOWER_U + w / 2] {
            put(g, u, h, v0, b(TRIM));
        }
    }
    for u in TOWER_U - 1..TOWER_U + 1 {
        put(g, u, 11, v0, b(TRIM));
    }
    // dials on the front and both flanks
    dial(g, Dir::N, TOWER_U - 1, 35);
    dial(g, Dir::E, vc - 1, 35);
    dial(g, Dir::W, vc - 1, 35);
    // gallery floor, crenellated parapet, corner turrets
    for v in v0..v1 {
        for u in u0..u1 {
            let edge = u == u0 || u == u1 - 1 || v == v0 || v == v1 - 1;
            put(g, u, shaft + 1, v, b(if edge { TRIM } else { ROOF }));
            if edge && (u + v).rem_euclid(2) == 0 {
                for h in shaft + 2..=gallery {
                    put(g, u, h, v, b(TRIM));
                }
            }
        }
    }
    for (cu, cv) in [
        (u0 + 1, v0 + 1),
        (u1 - 2, v0 + 1),
        (u0 + 1, v1 - 2),
        (u1 - 2, v1 - 2),
    ] {
        turret(g, cu, cv, 1.5, (shaft + 2, shaft + 6), 3);
    }
    // belfry and pointed helm
    let (b0u, b1u, b0v, b1v) = (TOWER_U - 4, TOWER_U + 4, vc - 4, vc + 4);
    for h in gallery..gallery + 5 {
        for v in b0v..b1v {
            for u in b0u..b1u {
                let edge = u == b0u || u == b1u - 1 || v == b0v || v == b1v - 1;
                let slit = (gallery + 1..gallery + 4).contains(&h)
                    && ((u == b0u + 2 || u == b0u + 3) && (v == b0v || v == b1v - 1)
                        || (v == b0v + 2 || v == b0v + 3) && (u == b0u || u == b1u - 1));
                put(
                    g,
                    u,
                    h,
                    v,
                    if slit {
                        b(PANE)
                    } else if edge {
                        b(WALL)
                    } else {
                        b(ROOF)
                    },
                );
            }
        }
    }
    let base = gallery + 5;
    for k in 0..4 {
        for v in b0v + k..b1v - k {
            for u in b0u + k..b1u - k {
                let dir = if v == b0v + k {
                    Dir::S
                } else if v == b1v - 1 - k {
                    Dir::N
                } else if u == b0u + k {
                    Dir::E
                } else if u == b1u - 1 - k {
                    Dir::W
                } else {
                    Dir::S
                };
                let edge = u == b0u + k || u == b1u - 1 - k || v == b0v + k || v == b1v - 1 - k;
                put(
                    g,
                    u,
                    base + k,
                    v,
                    if edge { stair(ROOF_ST, dir) } else { b(ROOF) },
                );
            }
        }
    }
    let (cu, cv) = (TOWER_U - 1, vc - 1);
    for (du, dv) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        put(g, cu + du, base + 4, cv + dv, b(ROOF));
    }
    // needle and the eagle with open wings (the wing tips and head are the 55 m)
    put(g, cu, base + 5, cv, Part::Joined(STONE_BRICK_WALL));
    for du in -2..=3 {
        put(g, cu + du, base + 6, cv, b(GOLD));
    }
    put(g, cu, base + 7, cv, b(GOLD));
    put(g, cu + 1, base + 7, cv, b(GOLD));
}

/// Square model, before the turn.
fn square() -> Grid {
    let mut g = Grid::default();
    let plan = Plan::new();
    walls(&mut g, &plan);
    roofs(&mut g, &plan);
    for uc in GATES {
        gate(&mut g, uc);
    }
    // corner turrets of the body
    for (cu, cv) in [
        (BODY[0] + 2, BODY[2] + 2),
        (BODY[1] - 3, BODY[2] + 2),
        (BODY[0] + 2, BODY[3] - 3),
        (BODY[1] - 3, BODY[3] - 3),
    ] {
        turret(&mut g, cu, cv, 2.6, (0, 24), 9);
    }
    // small turrets at the ends of the west wing and on the watch tower
    for (cu, cv) in [(WEST[0] + 1, WEST[2] + 1), (WEST[0] + 1, WEST[3] - 2)] {
        turret(&mut g, cu, cv, 1.5, (0, EAVE + 4), 4);
    }
    for (cu, cv) in [(EAST[1] - 2, EAST[2] + 1), (EAST[1] - 2, EAST[3] - 2)] {
        turret(&mut g, cu, cv, 1.5, (0, WATCH_TOP + 4), 4);
    }
    tower(&mut g);
    g
}

/// The square model turned onto the OSM bearing, and where the pivot landed.
fn turned() -> (Grid, (f64, f64)) {
    turn(
        &square(),
        TURN_DEG,
        (PIVOT.0 + f64::from(OU), PIVOT.1 + f64::from(OV)),
    )
}

pub fn build() -> PalettizedSchematic {
    let (mut g, anchor) = turned();
    // The turn can leave a cross arm touching its shaft only at a corner: bridge it.
    tie_small(&mut g, GROUND_Y, 8);
    debug_assert!(
        (anchor.0 - ANCHOR_X).abs() < 0.5 && (anchor.1 - ANCHOR_Z).abs() < 0.5,
        "update ANCHOR to {anchor:?}"
    );
    finish(&g)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prints_anchor() {
        let (g, anchor) = turned();
        let ymax = g.cells.keys().map(|k| k.1).max().unwrap();
        let reach = g
            .cells
            .keys()
            .map(|k| (f64::from(k.0) - anchor.0).hypot(f64::from(k.2) - anchor.1))
            .fold(0.0, f64::max);
        eprintln!(
            "ANCHOR {anchor:?} cells {} ymax {ymax} reach {reach}",
            g.cells.len()
        );
    }
}
