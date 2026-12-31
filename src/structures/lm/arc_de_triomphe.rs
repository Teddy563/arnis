//! Arc de Triomphe (Paris, Q64436) at one block per metre, x east, y up, z south.
//!
//! The monument is built square in its own frame: the long side (45 m, across the avenue) runs along
//! +x, the depth along z (`a` = -z runs along the Champs-Elysees axis, `c` = x across it). `kit::turn`
//! then sets it on the avenue's bearing (WNW-ESE, 25.5 degrees south of east, from the OSM avenue
//! ways and the building outline). 45 m wide (across the avenue), 22 m deep, 50 m high;
//! the main arch (29.19 x 14.62 m) goes through along `a`, the transverse arches (18.68 x 8.44 m)
//! along `c`. Vaults are coffered, the four sculpture groups stand on the two long faces,
//! a frieze runs round the monument under a heavy cornice, the attic carries 30 shields.

use std::collections::HashSet;

use super::kit::*;

/// Point on the ground the model anchor is pinned to.
pub const LAT: f64 = 48.8737664;
pub const LON: f64 = 2.2950287;
/// OSM elements the model replaces besides those tagged `wikidata=Q64436`.
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 226520145),
    ("way", 226520146),
    ("way", 226413522),
    ("way", 226413514),
    ("way", 226413509),
    ("way", 226413512),
    ("way", 226413515),
    ("way", 226413510),
    ("way", 226413517),
    ("way", 226413516),
    ("way", 226413513),
    ("way", 226413511),
    ("way", 226413520),
    ("way", 226413519),
    ("way", 226413521),
];
/// Model XZ (after `kit::turn`) that lands on (`LAT`, `LON`): the centre of the monument.
pub const ANCHOR_X: f64 = 26.0;
pub const ANCHOR_Z: f64 = 32.0;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 2;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 27.0;
pub const SUPPRESS_HALF_Z: f64 = 30.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 31;
pub const HEIGHT: i32 = 50;

/// Footprint half depth (along the avenue) and half width (across it), m.
const HA: f64 = 11.0;
const HC: f64 = 22.5;
/// Main arch: half width and spring line (centre of its semicircle); crown at 29.19 m.
const MAIN_R: f64 = 7.31;
const MAIN_SPRING: f64 = 29.19 - 7.31;
/// Transverse arches: half width and spring line; crown at 18.68 m.
const SIDE_R: f64 = 4.22;
const SIDE_SPRING: f64 = 18.68 - 4.22;
/// Turn of the square model (long axis +x) onto the real bearing: the long side lies 25.5 degrees
/// off the avenue's normal, i.e. 115.5 degrees clockwise from east (avenue 25.5 degrees south of east).
const TURN_DEG: f64 = 115.5;
/// Model grid size (cells) and the grid coordinate of the monument's centre (x: cell centre).
const SIZE: i32 = 64;
const CENTRE_X: f64 = 32.5;
const CENTRE_Z: f64 = 32.0;
/// Top layer of the model above ground (the parapet).
const TOP: i32 = 49;

/// A cell before stairs get their direction from the neighbours.
enum Cell {
    P(Part),
    /// Stair facing a free side near the local outward normal `n` ((0, 0) = the nearest face's
    /// normal); `fallback` fills the cell when no side is free.
    S {
        block: Block,
        fallback: Block,
        hung: bool,
        n: (f64, f64),
        soffit: bool,
    },
}

/// Cell to the monument's (`a`, `c`): `a` along the avenue (toward Concorde = -z), `c` across (+x).
fn local(x: i32, z: i32) -> (f64, f64) {
    (CENTRE_Z - f64::from(z) - 0.5, f64::from(x) + 0.5 - CENTRE_X)
}

/// Normal in (`a`, `c`) to the grid's (x, z).
fn to_world(n: (f64, f64)) -> (f64, f64) {
    (n.1, -n.0)
}

/// Whether the cell centre lies inside the footprint grown by `p` metres.
fn in_box(a: f64, c: f64, p: f64) -> bool {
    a.abs() <= HA + p && c.abs() <= HC + p
}

/// Whether the point (offset `x` across, `hy` up) lies in an arch of half width `r` springing at `spring`.
fn in_arch(x: f64, hy: f64, r: f64, spring: f64) -> bool {
    x.abs() <= r && (hy <= spring || x * x + (hy - spring) * (hy - spring) <= r * r)
}

fn is_open(a: f64, c: f64, h: i32) -> bool {
    let hy = f64::from(h) + 0.5;
    in_arch(c, hy, MAIN_R, MAIN_SPRING) || in_arch(a, hy, SIDE_R, SIDE_SPRING)
}

/// Plain wall: pale limestone with a joint course every fifth layer.
fn wall(h: i32) -> Block {
    if h % 5 == 4 {
        CUT_SANDSTONE
    } else {
        SMOOTH_SANDSTONE
    }
}

/// Dominant face at a point: `true` for the long faces (normal along the avenue).
fn long_face(a: f64, c: f64) -> bool {
    a.abs() - HA > c.abs() - HC
}

/// Outward normal in the local frame, picking the dominant face.
fn outward(a: f64, c: f64) -> (f64, f64) {
    if long_face(a, c) {
        (a.signum(), 0.0)
    } else {
        (0.0, c.signum())
    }
}

fn rim_stair(hung: bool) -> Cell {
    Cell::S {
        block: SMOOTH_SANDSTONE_STAIRS,
        fallback: SMOOTH_SANDSTONE,
        hung,
        n: (0.0, 0.0),
        soffit: false,
    }
}

/// Plinth, cornice and terrace-edge profile outside the body: (grown by, outer-ring cell) per layer.
fn rim(h: i32) -> Option<(f64, Cell)> {
    match h {
        0 => Some((1.0, Cell::P(b(SMOOTH_STONE)))),
        1 => Some((1.0, rim_stair(false))),
        35 | 47 => Some((1.0, rim_stair(true))),
        36 => Some((1.0, Cell::P(b(CUT_SANDSTONE)))),
        37 => Some((2.0, Cell::P(b(SMOOTH_SANDSTONE)))),
        38 => Some((2.0, rim_stair(false))),
        48 => Some((1.0, Cell::P(b(SMOOTH_SANDSTONE)))),
        _ => None,
    }
}

/// Sculpture group on a pillar face at lateral offset `u` from the pillar centre and height `y`:
/// (depth in cells, figure mass). `v` picks the group (Departure, Resistance, Triumph, Peace).
/// A pedestal from 3 m, a backdrop, then big connected figure masses up to ~19 m.
fn relief_depth(u: f64, y: f64, v: usize) -> (i32, bool) {
    if y < 3.0 {
        return (0, false);
    }
    let au = u.abs();
    if y < 5.5 {
        return (if au <= 6.2 { 2 } else { 0 }, false); // pedestal
    }
    let mut d = 0;
    let mut fig = false;
    // Plain backdrop panel behind the group.
    if (au / 6.4).powi(2) + ((y - 12.5) / 7.5).powi(2) <= 1.0 {
        d = 1;
    }
    let mut put = |dd: i32| {
        if dd > d || !fig {
            d = d.max(dd);
        }
        fig = true;
    };
    let head = [17.0, 16.0, 17.0, 16.0][v];
    let winged = v == 0 || v == 2;
    // Ground mass: fallen figures, horses, trophies.
    if y < 9.5 && au <= 5.8 {
        put(if au <= 2.5 && y < 8.0 { 3 } else { 2 });
    }
    // Central figure: body and head.
    if au <= 2.0 && (9.5..head - 2.0).contains(&y) {
        put(3);
    }
    if au <= 1.6 && (head - 2.0..head + 0.5).contains(&y) {
        put(3);
    }
    if winged {
        // Spread wings of the genius.
        if (head - 6.0..head + 2.5).contains(&y) && au <= 1.5 + (y - (head - 6.0)) * 0.45 {
            put(2);
        }
    } else {
        // Raised arm with a sword.
        let s = if v == 1 { 1.0 } else { -1.0 };
        if (head - 4.0..head + 3.0).contains(&y)
            && (u - s * (2.6 + (y - head + 4.0) * 0.25)).abs() <= 1.0
        {
            put(2);
        }
    }
    // Two flanking figures with helmets and raised weapons.
    for s in [-1.0_f64, 1.0] {
        let uc = s * 4.0;
        if (u - uc).abs() <= 1.4 && (9.5..head - 3.0).contains(&y) {
            put(2);
        }
        if (u - uc).abs() <= 1.2 && (head - 3.0..head - 0.5).contains(&y) {
            put(3);
        }
        if (u - s * 5.3).abs() <= 1.0 && (head - 2.0..head + 2.5).contains(&y) {
            put(2);
        }
    }
    (d, fig)
}

/// Depth (cells) of a raised relief panel (upper pier panels, end panels over the transverse
/// arches) at lateral offset `u` from its centre (half width `half`) and layer `h`:
/// mouldings at 21 and 29, the plain slab between.
fn panel_depth(u: f64, half: f64, h: i32) -> i32 {
    let au = u.abs();
    match h {
        21 | 29 if au <= half + 0.5 => 2,
        22..=28 if au <= half => 1,
        _ => 0,
    }
}

/// Coffered vault soffit of an arch of half width `r` springing at `spring`, at offset `x` across
/// the opening and height `hy`; `along` runs through the passage. `None`: not in the soffit,
/// `Some(None)`: a coffer recess (air), `Some(Some(_))`: rib or coffer back.
fn soffit(
    x: f64,
    hy: f64,
    along: f64,
    r: f64,
    spring: f64,
    h: i32,
    lateral_is_a: bool,
) -> Option<Option<Cell>> {
    let dy = hy - spring;
    let d = (x * x + dy * dy).sqrt();
    if dy <= 0.0 || d < r || d >= r + 2.0 {
        return None;
    }
    // Arc length from the crown.
    let s = (std::f64::consts::FRAC_PI_2 - dy.atan2(x.abs())).abs() * r;
    let coffer = s.rem_euclid(3.0) < 2.0 && along.rem_euclid(3.0) < 2.0 && s > 0.8;
    if d >= r + 1.0 {
        // Back of the coffer: a lighter block.
        return Some(Some(Cell::P(b(if coffer { CALCITE } else { wall(h) }))));
    }
    if coffer {
        return Some(None);
    }
    // Rib between coffers; corbel it to a hung stair where the soffit steps down.
    let lateral = -x / d;
    if lateral.abs() > 0.4 {
        let n = if lateral_is_a {
            (lateral.signum(), 0.0)
        } else {
            (0.0, lateral.signum())
        };
        Some(Some(Cell::S {
            block: SMOOTH_SANDSTONE_STAIRS,
            fallback: CALCITE,
            hung: true,
            n,
            soffit: true,
        }))
    } else {
        Some(Some(Cell::P(b(CALCITE))))
    }
}

/// The monument's block at local position (`a`, `c`) and layer `h` above ground, if any.
fn cell(a: f64, c: f64, h: i32) -> Option<Cell> {
    let (ia, ic) = (a.abs(), c.abs());
    let hy = f64::from(h) + 0.5;
    let p = |blk: Block| Some(Cell::P(b(blk)));
    if h == -2 {
        return if in_box(a, c, 1.0) {
            p(STONE_BRICKS)
        } else {
            None
        };
    }
    if h == -1 {
        // Floor of the passages and the paved plinth round the arch.
        if !in_box(a, c, 4.0) {
            return None;
        }
        let checker = (a.floor() as i32 + c.floor() as i32) & 1 == 0;
        return p(if ia <= 2.0 && ic <= 1.0 {
            POLISHED_ANDESITE
        } else if checker {
            SMOOTH_STONE
        } else {
            STONE_BRICKS
        });
    }
    // Grave of the Unknown Soldier under the main arch, with its flame.
    if h == 0 && ia <= 2.0 && ic <= 1.0 {
        return Some(Cell::P(Part::Slab(POLISHED_ANDESITE_SLAB, false)));
    }
    if h == 1 && ia <= 0.6 && ic <= 0.6 {
        return p(LANTERN);
    }
    if is_open(a, c, h) {
        return None;
    }
    if !in_box(a, c, 0.0) {
        return outside(a, c, h);
    }
    if h == TOP - 1 {
        // Roof terrace.
        let checker = (a.floor() as i32 + c.floor() as i32) & 1 == 0;
        return p(if checker {
            SMOOTH_STONE
        } else {
            SMOOTH_SANDSTONE
        });
    }
    let _outer = !in_box(a, c, -1.0);
    // Archivolts and coffered vaults of the passages.
    if ic < MAIN_R + 2.0 && hy > MAIN_SPRING {
        let moulded = HA - ia < 2.0;
        let d = (c * c + (hy - MAIN_SPRING).powi(2)).sqrt();
        if moulded && (MAIN_R..MAIN_R + 1.6).contains(&d) {
            return p(CALCITE);
        }
        if !moulded {
            if let Some(out) = soffit(c, hy, a + HA, MAIN_R, MAIN_SPRING, h, false) {
                return out;
            }
        }
    }
    if ia < SIDE_R + 2.0 && hy > SIDE_SPRING {
        let moulded = HC - ic < 2.0;
        let d = (a * a + (hy - SIDE_SPRING).powi(2)).sqrt();
        if moulded && (SIDE_R..SIDE_R + 1.6).contains(&d) {
            return p(CALCITE);
        }
        if !moulded {
            if let Some(out) = soffit(a, hy, c + HC, SIDE_R, SIDE_SPRING, h, true) {
                return out;
            }
        }
    }
    // Jamb mouldings of the arches on the outer faces.
    if (HA - ia < 2.0 && (MAIN_R..MAIN_R + 1.6).contains(&ic) && hy <= MAIN_SPRING)
        || (HC - ic < 2.0 && (SIDE_R..SIDE_R + 1.6).contains(&ia) && hy <= SIDE_SPRING)
    {
        return p(CALCITE);
    }
    // Frieze: a broad flush band under the cornice (flat tones, no 1-cell recesses).
    if (31..=34).contains(&h) {
        return p(if h == 32 || h == 33 {
            CUT_SANDSTONE
        } else {
            SMOOTH_SANDSTONE
        });
    }
    // Corner quoins.
    if ia > HA - 1.5 && ic > HC - 2.0 && h % 2 == 0 && h > 1 {
        return p(CALCITE);
    }
    p(wall(h))
}

/// Cells outside the body: plinth, cornices, parapet, shields and the four sculpture groups.
fn outside(a: f64, c: f64, h: i32) -> Option<Cell> {
    let (ia, ic) = (a.abs(), c.abs());
    if h == TOP {
        return if in_box(a, c, 1.0) {
            Some(Cell::P(Part::Joined(SANDSTONE_WALL)))
        } else {
            None
        };
    }
    if let Some((grow, outer_cell)) = rim(h) {
        if !in_box(a, c, grow) {
            return None;
        }
        if grow > 1.0 && in_box(a, c, grow - 1.0) {
            return Some(Cell::P(b(CUT_SANDSTONE)));
        }
        return Some(outer_cell);
    }
    // Shields on the attic, 9 per long face and 6 per short face.
    if (41..=44).contains(&h) && in_box(a, c, 1.0) {
        let long = long_face(a, c);
        let (s, len, n) = if long {
            (c, 2.0 * HC, 9.0)
        } else {
            (a, 2.0 * HA, 6.0)
        };
        let pitch = len / n;
        let k = ((s + len / 2.0) / pitch).floor();
        let sc = -len / 2.0 + (k + 0.5) * pitch;
        let hy = f64::from(h) + 0.5;
        let r2 = (s - sc).powi(2) + (hy - 43.0).powi(2);
        let on_face = if long { ic <= HC - 1.0 } else { ia <= HA - 1.0 };
        if on_face && r2 <= 2.3 * 2.3 {
            return Some(Cell::P(b(if r2 <= 0.8 {
                SMOOTH_QUARTZ
            } else {
                CHISELED_SANDSTONE
            })));
        }
    }
    // Sculpture groups and relief panels on the two long faces' pillars.
    if long_face(a, c) && (MAIN_R + 1.0..=HC - 0.5).contains(&ic) && h < 30 {
        let u = ic - (MAIN_R + HC) / 2.0;
        if u.abs() <= 6.6 {
            let v = usize::from(a > 0.0) * 2 + usize::from(c > 0.0);
            let (d, fig) = if h < 21 {
                relief_depth(u, f64::from(h) + 0.5, v)
            } else {
                (panel_depth(u, 6.2, h), false)
            };
            if d > 0 && ia - HA <= f64::from(d) {
                let blk = if fig { SMOOTH_QUARTZ } else { CUT_SANDSTONE };
                return Some(Cell::P(b(blk)));
            }
        }
    }
    // Relief panels over the transverse arches on the short faces.
    if !long_face(a, c) && (21..=29).contains(&h) && ia <= HA - 2.5 {
        let d = panel_depth(a, HA - 3.5, h);
        if d > 0 && ic - HC <= f64::from(d) {
            return Some(Cell::P(b(CUT_SANDSTONE)));
        }
    }
    None
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    let mut open: HashSet<(i32, i32, i32)> = HashSet::new();
    let mut pending: Vec<(i32, i32, i32, Cell)> = Vec::new();
    for x in 0..SIZE {
        for z in 0..SIZE {
            let (a, c) = local(x, z);
            for h in -2..=TOP {
                let y = h + GROUND_Y;
                match cell(a, c, h) {
                    Some(Cell::P(part)) => g.set(x, y, z, part),
                    Some(s) => {
                        if let Cell::S { fallback, .. } = &s {
                            g.set(x, y, z, b(*fallback));
                        }
                        pending.push((x, y, z, s));
                    }
                    None => {
                        if h >= 0 && is_open(a, c, h) {
                            open.insert((x, y, z));
                        }
                    }
                }
            }
        }
    }
    for (x, y, z, cell) in pending {
        let Cell::S {
            block,
            hung,
            n,
            soffit,
            ..
        } = cell
        else {
            continue;
        };
        let (a, c) = local(x, z);
        let n = if n == (0.0, 0.0) { outward(a, c) } else { n };
        let (nx, nz) = to_world(n);
        let free = |dx: i32, dy: i32, dz: i32| {
            let pos = (x + dx, y + dy, z + dz);
            if soffit {
                open.contains(&pos)
            } else {
                g.get(pos.0, pos.1, pos.2).is_none()
            }
        };
        if soffit && !free(0, -1, 0) {
            continue;
        }
        let mut best: Option<(f64, Dir)> = None;
        for d in Dir::ALL {
            let (dx, dz) = d.step();
            let dot = f64::from(dx) * nx + f64::from(dz) * nz;
            if dot > 0.3 && free(dx, 0, dz) && best.is_none_or(|(s, _)| dot > s) {
                best = Some((dot, d));
            }
        }
        if let Some((_, d)) = best {
            g.set(x, y, z, Part::Stair(block, d.back(), hung));
        }
    }
    let (turned, _anchor) = turn(&g, TURN_DEG, (CENTRE_X, CENTRE_Z));
    finish(&turned)
}
