//! Taj Mahal (Agra, Q9141) at one block per metre, x east, y up, z south.
//!
//! The white marble mausoleum: a 95 m square plinth, the 57 m octagonal-plan tomb (chamfered corners,
//! a pointed-arch iwan with its black inscription band on each face, two-storey blind niches, corner
//! pinnacles), the 7 m drum and the onion dome with its gilded finial, four chhatris, and the
//! four leaning three-balcony minarets at the plinth corners. The mosque and guesthouse are other buildings.
//! Everything is built around the plinth centre (`CX`, `CZ`); the four faces share one south-facing
//! routine that is turned in quarter turns (u runs east along the face, v out of it).
//! Sources: Wikipedia (plinth ~95 m, tomb 57 m, iwans 33 m, dome 35 m on a 7 m drum, minarets 40 m, total 73 m)
//! and the OSM footprint (way 375257537, aligned north-south to within 1 degree).

use std::f64::consts::PI;

use super::kit::*;

/// Point on the ground the model anchor is pinned to.
pub const LAT: f64 = 27.17502;
pub const LON: f64 = 78.04216;
/// OSM elements the model replaces besides those tagged `wikidata=Q9141`.
pub const OSM_IDS: &[(&str, u64)] = &[];
/// Model XZ that lands on (`LAT`, `LON`): the OSM footprint centroid (way 375257537) lies 4.5 m west and 0.5 m north of that point (fpcheck best shift).
pub const ANCHOR_X: f64 = 60.5;
pub const ANCHOR_Z: f64 = 56.5;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 61.0;
pub const SUPPRESS_HALF_Z: f64 = 57.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 80;
pub const HEIGHT: i32 = 73;

/// Model cell of the plinth centre.
const CX: i32 = 56;
const CZ: i32 = 56;

/// Plinth: 95 m square (half 47), layers 1..=7 (6.7 m).
const PLINTH_HALF: i32 = 47;
const DECK: i32 = 7;
/// Tomb: 57 m square (half 28) with chamfered corners, standing on the deck; top layer of the walls.
const TOMB_HALF: i32 = 28;
const TOMB_SUM: i32 = 47;
const TOMB_FIRST: i32 = DECK + 1;
const ROOF: i32 = 33;
/// Pishtaq frame: half width and top layer; its arch recess spans 17 m and springs at layer 27.
const FRAME_HALF: i32 = 11;
const FRAME_TOP: i32 = 40;
/// Drum (7 m, radius 8.5) and the onion dome of 21 layers whose bulge reaches radius 11.5.
const DRUM_R: f64 = 8.5;
const DOME_Y0: i32 = 41;
const DOME_N: i32 = 21;
const DOME_RMAX: f64 = 11.5;
/// Chhatri centres around the dome, and minaret centres at the plinth corners (offsets from the centre).
const CHHATRI_AT: i32 = 19;
const MINARET_AT: i32 = 47;
/// Layer where the minarets start to lean away from the tomb.
const LEAN_FROM: i32 = 14;

/// Marble in three nearly white tones, scattered deterministically so flat walls are not dead.
fn tone(x: i32, y: i32, z: i32) -> Block {
    let h = (x.wrapping_mul(73856093) ^ y.wrapping_mul(19349663) ^ z.wrapping_mul(83492791))
        .rem_euclid(100);
    match h {
        0..=61 => SMOOTH_QUARTZ,
        62..=87 => QUARTZ_BLOCK,
        _ => CALCITE,
    }
}

fn solid(g: &mut Grid, x: i32, y: i32, z: i32) {
    g.set(x, y, z, b(tone(x, y, z)));
}

/// A cell given relative to the plinth centre.
fn at(g: &mut Grid, dx: i32, y: i32, dz: i32, part: Part) {
    g.set(CX + dx, y, CZ + dz, part);
}

fn at_solid(g: &mut Grid, dx: i32, y: i32, dz: i32) {
    solid(g, CX + dx, y, CZ + dz);
}

/// Quarter turn clockwise seen from above, `k` times: south face to west face to north face to east face.
fn rot(k: u8, x: i32, z: i32) -> (i32, i32) {
    match k % 4 {
        0 => (x, z),
        1 => (-z, x),
        2 => (-x, -z),
        _ => (z, -x),
    }
}

fn rot_dir(k: u8, d: Dir) -> Dir {
    (0..k % 4).fold(d, |d, _| match d {
        Dir::S => Dir::W,
        Dir::W => Dir::N,
        Dir::N => Dir::E,
        Dir::E => Dir::S,
    })
}

/// Sets a cell of the south-facing frame (u east, v south) in the face turned `k` times.
fn put(g: &mut Grid, k: u8, u: i32, v: i32, y: i32, part: Part) {
    let (x, z) = rot(k, u, v);
    let part = match part {
        Part::Stair(blk, d, top) => Part::Stair(blk, rot_dir(k, d), top),
        p => p,
    };
    at(g, x, y, z, part);
}

fn put_solid(g: &mut Grid, k: u8, u: i32, v: i32, y: i32) {
    let (x, z) = rot(k, u, v);
    at_solid(g, x, y, z);
}

fn clear(g: &mut Grid, k: u8, u: i32, v: i32, y: i32) {
    let (x, z) = rot(k, u, v);
    g.clear(CX + x, y, CZ + z);
}

/// A pointed (two-centre) arch opening: vertical sides from `base` to `spring`, then two arcs of radius
/// `rho` meeting in the apex. `hw` is the half width in cells; `u` is a cell offset from the centre.
struct Arch {
    hw: f64,
    base: i32,
    spring: i32,
    rho: f64,
}

impl Arch {
    /// Whether the cell is inside the opening grown by `grow` cells all round.
    fn hit(&self, u: f64, y: i32, grow: f64) -> bool {
        let au = u.abs();
        if au > self.hw + grow || y < self.base {
            return false;
        }
        if y < self.spring {
            return true;
        }
        let w = self.hw + 0.5 + grow;
        let rho = self.rho + grow;
        let inner = rho - w + au;
        let t2 = rho * rho - inner * inner;
        t2 > 0.0 && f64::from(y - self.spring) + 0.5 <= t2.sqrt()
    }

    fn top(&self) -> i32 {
        self.spring + (self.rho + self.hw) as i32 + 2
    }
}

/// Carves `arch` (centred on u0) into the face from depth `v_deep` to `v_out`, lines the deepest layer
/// with `end` if given, and cuts the soffit with upside-down stairs so the arch edge is stair-stepped.
fn recess(g: &mut Grid, k: u8, u0: i32, arch: &Arch, v_deep: i32, v_out: i32, end: Option<Block>) {
    let span = arch.hw as i32 + 2;
    for y in arch.base..=arch.top() {
        for u in (u0 - span)..=(u0 + span) {
            let du = f64::from(u - u0);
            if arch.hit(du, y, 0.0) {
                for v in v_deep..=v_out {
                    clear(g, k, u, v, y);
                }
                if let Some(blk) = end {
                    put(g, k, u, v_deep, y, b(blk));
                }
            } else if y > arch.base && arch.hit(du, y - 1, 0.0) && u != u0 {
                // A ceiling step: upside-down stair, tall back toward the wall, when air lies toward the centre.
                let toward = if u < u0 { 1.0 } else { -1.0 };
                if arch.hit(du + toward, y, 0.0) {
                    let back = if u < u0 { Dir::W } else { Dir::E };
                    for v in v_deep..=v_out {
                        put(g, k, u, v, y, hung(SMOOTH_QUARTZ_STAIRS, back));
                    }
                }
            }
        }
    }
}

/// Black marble inscription band on the front plane (v) following the arch outline two cells out.
fn inlay(g: &mut Grid, k: u8, arch: &Arch, v: i32, y_max: i32) {
    for y in arch.base..=y_max {
        for u in -(arch.hw as i32 + 3)..=(arch.hw as i32 + 3) {
            let du = f64::from(u);
            if arch.hit(du, y, 2.0) && !arch.hit(du, y, 1.0) {
                put(g, k, u, v, y, b(POLISHED_BLACKSTONE));
            }
        }
    }
}

// ---- plinth ----

/// The marble plinth: base course, panelled sides with small pointed blind arches, a coping and the deck.
fn plinth(g: &mut Grid) {
    let n = PLINTH_HALF;
    for x in -n..=n {
        for z in -n..=n {
            at(g, x, 0, z, b(STONE_BRICKS));
            for y in 1..=DECK {
                at_solid(g, x, y, z);
            }
        }
    }
    // Plinth edge: base course, coping bands and the deck rim in plain smooth marble.
    for i in -n..=n {
        for (x, z) in [(i, -n), (i, n), (-n, i), (n, i)] {
            at(g, x, 1, z, b(SMOOTH_QUARTZ));
            at(g, x, 2, z, b(QUARTZ_BRICKS));
            at(g, x, 6, z, b(CHISELED_QUARTZ_BLOCK));
            at(g, x, DECK, z, b(SMOOTH_QUARTZ));
        }
    }
    // Blind arched panels, every sixth cell, on all four sides (not at the minaret corners).
    let panel = Arch {
        hw: 1.0,
        base: 3,
        spring: 4,
        rho: 2.0,
    };
    for k in 0..4 {
        for u0 in (-36..=36).step_by(6) {
            recess(g, k, u0, &panel, n, n, None);
        }
    }
    // Seven wide steps up the south face.
    for j in 1..=7 {
        for u in -7..=7 {
            let y = 8 - j;
            for yy in 1..y {
                put_solid(g, 0, u, n + j, yy);
            }
            put(g, 0, u, n + j, y, stair(SMOOTH_QUARTZ_STAIRS, Dir::N));
        }
    }
}

// ---- tomb ----

fn in_tomb(x: i32, z: i32) -> bool {
    x.abs() <= TOMB_HALF && z.abs() <= TOMB_HALF && x.abs() + z.abs() <= TOMB_SUM
}

fn on_tomb_edge(x: i32, z: i32) -> bool {
    in_tomb(x, z)
        && !(in_tomb(x - 1, z) && in_tomb(x + 1, z) && in_tomb(x, z - 1) && in_tomb(x, z + 1))
}

/// The tomb body, then per face the pishtaq frame with its iwan, the flank niches and the chamfer niches.
fn tomb(g: &mut Grid) {
    for x in -TOMB_HALF..=TOMB_HALF {
        for z in -TOMB_HALF..=TOMB_HALF {
            if in_tomb(x, z) {
                for y in TOMB_FIRST..=ROOF {
                    at_solid(g, x, y, z);
                }
            }
            // Skirting course, a chiseled band and the cornice course along the outline.
            if on_tomb_edge(x, z) {
                at(g, x, TOMB_FIRST, z, b(QUARTZ_BRICKS));
                at(g, x, ROOF - 1, z, b(CHISELED_QUARTZ_BLOCK));
                at(g, x, ROOF, z, b(SMOOTH_QUARTZ));
            }
        }
    }
    for k in 0..4 {
        face(g, k);
        chamfer(g, k);
    }
    roof_edge(g);
}

fn iwan_arch() -> Arch {
    Arch {
        hw: 8.0,
        base: TOMB_FIRST,
        spring: 27,
        rho: 10.2,
    }
}

/// One south-facing face: the pishtaq frame with the iwan, its door and window, and the flank niches.
fn face(g: &mut Grid, k: u8) {
    // Frame, one cell proud of the wall; above the roof it is ten cells deep so the arch has a back.
    for u in -FRAME_HALF..=FRAME_HALF {
        for y in TOMB_FIRST..=FRAME_TOP {
            let deep = if y > ROOF { 20 } else { 25 };
            for v in deep..=TOMB_HALF + 1 {
                put_solid(g, k, u, v, y);
            }
        }
    }
    // Engaged pillars on the frame edges.
    for y in TOMB_FIRST..=FRAME_TOP {
        for u in [-FRAME_HALF, FRAME_HALF] {
            put(g, k, u, TOMB_HALF + 1, y, b(QUARTZ_PILLAR));
        }
    }
    // Capping pinnacles on the frame.
    for u in [-FRAME_HALF, FRAME_HALF] {
        put(g, k, u, 27, FRAME_TOP + 1, b(QUARTZ_PILLAR));
        put(g, k, u, 27, FRAME_TOP + 2, b(QUARTZ_PILLAR));
        put(
            g,
            k,
            u,
            27,
            FRAME_TOP + 3,
            Part::Slab(SMOOTH_QUARTZ_SLAB, false),
        );
    }
    let iwan = iwan_arch();
    inlay(g, k, &iwan, TOMB_HALF + 1, FRAME_TOP);
    recess(g, k, 0, &iwan, 22, TOMB_HALF + 1, None);
    // Door and window arches in the back wall, lined with black marble.
    let door = Arch {
        hw: 3.0,
        base: TOMB_FIRST,
        spring: 15,
        rho: 4.2,
    };
    recess(g, k, 0, &door, 19, 21, Some(POLISHED_BLACKSTONE));
    let window = Arch {
        hw: 3.0,
        base: 21,
        spring: 25,
        rho: 4.2,
    };
    recess(g, k, 0, &window, 19, 21, Some(POLISHED_BLACKSTONE));
    // Two-storey pointed niches either side of the iwan, one block deep.
    let (lower, upper) = niche_arches();
    for u0 in [-16, 16] {
        recess(
            g,
            k,
            u0,
            &lower,
            TOMB_HALF - 1,
            TOMB_HALF,
            Some(SMOOTH_QUARTZ),
        );
        recess(
            g,
            k,
            u0,
            &upper,
            TOMB_HALF - 1,
            TOMB_HALF,
            Some(SMOOTH_QUARTZ),
        );
    }
}

fn niche_arches() -> (Arch, Arch) {
    (
        Arch {
            hw: 2.0,
            base: TOMB_FIRST + 2,
            spring: 15,
            rho: 3.2,
        },
        Arch {
            hw: 2.0,
            base: 21,
            spring: 26,
            rho: 3.2,
        },
    )
}

/// The chamfer at the south-east corner of this face's frame: pointed niches inlaid in the diagonal in a slightly greyer marble,
/// and a pinnacle on each of its two corner vertices.
fn chamfer(g: &mut Grid, k: u8) {
    let (lower, upper) = niche_arches();
    for s in (-3..=3).step_by(2) {
        let (x, z) = ((TOMB_SUM + s) / 2, (TOMB_SUM - s) / 2);
        let u = f64::from(s) / 2.0;
        for y in TOMB_FIRST..=ROOF - 2 {
            if lower.hit(u, y, 0.0) || upper.hit(u, y, 0.0) {
                put(g, k, x, z, y, b(POLISHED_DIORITE));
            }
        }
    }
    let (a, c) = (TOMB_SUM - TOMB_HALF, TOMB_HALF);
    for (u, v) in [(a, c), (c, a)] {
        put(g, k, u, v, ROOF + 1, b(QUARTZ_PILLAR));
        put(g, k, u, v, ROOF + 2, b(QUARTZ_PILLAR));
        put(g, k, u, v, ROOF + 3, Part::Slab(SMOOTH_QUARTZ_SLAB, false));
    }
}

/// A low parapet of slabs along the roof outline wherever the pishtaq frames and pinnacles do not stand.
fn roof_edge(g: &mut Grid) {
    for x in -TOMB_HALF..=TOMB_HALF {
        for z in -TOMB_HALF..=TOMB_HALF {
            if on_tomb_edge(x, z) && g.get(CX + x, ROOF + 1, CZ + z).is_none() {
                at(g, x, ROOF + 1, z, Part::Slab(SMOOTH_QUARTZ_SLAB, false));
            }
        }
    }
}

// ---- domes ----

/// Onion profile at height fraction `t`: bulges out of the base radius to `rmax`, then narrows in a
/// concave sweep to the point.
fn onion_radius(t: f64, r0: f64, rmax: f64) -> f64 {
    let tb = 0.33;
    if t < tb {
        r0 + (rmax - r0) * (t / tb * PI / 2.0).sin()
    } else {
        let u = (t - tb) / (1.0 - tb);
        rmax * (u * PI / 2.0).cos().powf(1.3)
    }
}

/// An onion dome of `n` layers from `y0`: a shell if `hollow`, else solid. Returns the layer above it.
/// The surface is sampled continuously: each column holds the solid span where the profile reaches it, and
/// a span that ends (or starts) in the middle of a layer becomes a slab, so the curve is smoothed by half layers.
#[allow(clippy::too_many_arguments)]
fn onion(g: &mut Grid, cx: i32, cz: i32, y0: i32, n: i32, r0: f64, rmax: f64, hollow: bool) -> i32 {
    let nf = f64::from(n);
    let rad = |yy: f64| onion_radius((yy / nf).clamp(0.0, 1.0), r0, rmax);
    let steps = n * 24;
    let samples: Vec<(f64, f64)> = (0..=steps)
        .map(|i| {
            let yy = nf * f64::from(i) / f64::from(steps);
            (yy, rad(yy))
        })
        .collect();
    let reach = rmax.ceil() as i32 + 1;
    for dx in -reach..=reach {
        for dz in -reach..=reach {
            let d = f64::from(dx * dx + dz * dz).sqrt();
            let hit: Vec<f64> = samples.iter().filter(|s| s.1 >= d).map(|s| s.0).collect();
            let (Some(&lo), Some(&hi)) = (hit.first(), hit.last()) else {
                continue;
            };
            for i in 0..n {
                let (a, c) = (f64::from(i), f64::from(i + 1));
                let cov = (hi.min(c) - lo.max(a)).max(0.0);
                if cov < 0.25 {
                    continue;
                }
                // Hollow: leave the core open below a cap one layer under the outer surface.
                if hollow && d < (rad(c).min(rad(a)) - 1.5).max(0.0) && hi > c + 1.0 {
                    continue;
                }
                let part = if cov >= 0.75 {
                    b(tone(cx + dx, y0 + i, cz + dz))
                } else if hi < c {
                    Part::Slab(SMOOTH_QUARTZ_SLAB, false)
                } else if lo > a {
                    Part::Slab(SMOOTH_QUARTZ_SLAB, true)
                } else {
                    continue;
                };
                g.set(cx + dx, y0 + i, cz + dz, part);
            }
        }
    }
    y0 + n
}

/// A disc of the given radius in one layer.
fn disc(g: &mut Grid, cx: i32, cz: i32, y: i32, r: f64, part: impl Fn(i32, i32) -> Part) {
    let reach = r.ceil() as i32;
    for dx in -reach..=reach {
        for dz in -reach..=reach {
            if f64::from(dx * dx + dz * dz).sqrt() <= r {
                g.set(cx + dx, y, cz + dz, part(dx, dz));
            }
        }
    }
}

/// The drum with sixteen engaged pilasters, then the dome and its gilded finial.
fn dome(g: &mut Grid) {
    let r = DRUM_R;
    for y in ROOF + 1..DOME_Y0 {
        disc(g, CX, CZ, y, r, |dx, dz| {
            let band = y == ROOF + 1 || y == DOME_Y0 - 1;
            let d = f64::from(dx * dx + dz * dz).sqrt();
            let sector = f64::from(dz).atan2(f64::from(dx)) / (2.0 * PI) * 16.0;
            let rib = d > r - 1.2 && (sector - sector.round()).abs() < 0.12;
            if band {
                b(CHISELED_QUARTZ_BLOCK)
            } else if rib {
                b(QUARTZ_PILLAR)
            } else {
                b(tone(CX + dx, y, CZ + dz))
            }
        });
    }
    let top = onion(g, CX, CZ, DOME_Y0, DOME_N, DRUM_R, DOME_RMAX, true);
    finial(g, top);
}

/// Lotus base, gilded vase, three globes on a spindle and the crescent, reaching layer `HEIGHT`.
fn finial(g: &mut Grid, y0: i32) {
    let gold = b(GOLD_BLOCK);
    disc(g, CX, CZ, y0, 2.4, |_, _| b(CALCITE));
    disc(g, CX, CZ, y0 + 1, 1.6, |_, _| gold);
    disc(g, CX, CZ, y0 + 2, 1.6, |_, _| gold);
    disc(g, CX, CZ, y0 + 3, 1.0, |_, _| gold);
    for (y, r) in [(y0 + 5, 1.6), (y0 + 7, 1.0), (y0 + 9, 1.0)] {
        disc(g, CX, CZ, y, r, |_, _| gold);
    }
    for y in [y0 + 4, y0 + 6, y0 + 8] {
        at(g, 0, y, 0, gold);
    }
    // Crescent at the tip.
    for (dx, y) in [
        (-1, y0 + 10),
        (0, y0 + 10),
        (1, y0 + 10),
        (-1, y0 + 11),
        (1, y0 + 11),
    ] {
        at(g, dx, y, 0, gold);
    }
}

/// One chhatri: platform, eight columns, overhanging roof, small onion dome and a gilded tip.
fn chhatri(g: &mut Grid, dx: i32, dz: i32) {
    let (cx, cz) = (CX + dx, CZ + dz);
    let y = ROOF + 1;
    for x in -3..=3 {
        for z in -3..=3 {
            solid(g, cx + x, y, cz + z);
            solid(g, cx + x, y + 6, cz + z);
        }
    }
    for (x, z) in [(-3, -3), (3, -3), (-3, 3), (3, 3)] {
        for yy in y + 1..y + 6 {
            g.set(cx + x, yy, cz + z, b(QUARTZ_PILLAR));
        }
    }
    for (x, z) in [(0, -3), (0, 3), (-3, 0), (3, 0)] {
        for yy in y + 1..y + 6 {
            g.set(cx + x, yy, cz + z, Part::Joined(DIORITE_WALL));
        }
    }
    // Overhang of upside-down stairs, tall back to the roof.
    for i in -3..=3 {
        g.set(cx + i, y + 6, cz - 4, hung(SMOOTH_QUARTZ_STAIRS, Dir::S));
        g.set(cx + i, y + 6, cz + 4, hung(SMOOTH_QUARTZ_STAIRS, Dir::N));
        g.set(cx - 4, y + 6, cz + i, hung(SMOOTH_QUARTZ_STAIRS, Dir::E));
        g.set(cx + 4, y + 6, cz + i, hung(SMOOTH_QUARTZ_STAIRS, Dir::W));
    }
    let top = onion(g, cx, cz, y + 7, 6, 2.9, 3.9, false);
    for yy in top..top + 3 {
        g.set(cx, yy, cz, b(GOLD_BLOCK));
    }
}

// ---- minarets ----

/// One minaret at the plinth corner (`sx`, `sz` = +-1): corner podium, tapering shaft with three
/// balconies, and a domed kiosk on top; the upper part leans a block away from the tomb.
fn minaret(g: &mut Grid, sx: i32, sz: i32) {
    let (bx, bz) = (CX + sx * MINARET_AT, CZ + sz * MINARET_AT);
    // Outward lean in steps of one block per 12 layers above `LEAN_FROM`, two blocks at the top.
    let lean = |y: i32| {
        let k = ((y - LEAN_FROM) / 12).clamp(0, 2);
        (sx * k, sz * k)
    };
    // Podium, 9 m with cut corners, down to the ground.
    for dx in -4..=4i32 {
        for dz in -4..=4i32 {
            if dx.abs() + dz.abs() <= 6 {
                for y in 1..=8 {
                    solid(g, bx + dx, y, bz + dz);
                }
                g.set(bx + dx, 9, bz + dz, b(QUARTZ_BRICKS));
            }
        }
    }
    let sections: [(i32, i32, f64); 4] =
        [(10, 13, 4.3), (14, 20, 3.7), (22, 29, 3.4), (31, 37, 3.1)];
    for (y0, y1, r) in sections {
        for y in y0..=y1 {
            let (lx, lz) = lean(y);
            let band = y == y0 || y == y1;
            disc(g, bx + lx, bz + lz, y, r, |dx, dz| {
                b(if band {
                    CHISELED_QUARTZ_BLOCK
                } else {
                    tone(bx + dx, y, bz + dz)
                })
            });
        }
    }
    for balcony in [21, 30, 38] {
        let (lx, lz) = lean(balcony);
        let (cx, cz) = (bx + lx, bz + lz);
        disc(g, cx, cz, balcony - 1, 4.4, |_, _| b(QUARTZ_BRICKS));
        disc(g, cx, cz, balcony, 5.4, |_, _| b(SMOOTH_QUARTZ));
        // Railing along the outline of the balcony disc.
        let inside = |x: i32, z: i32| f64::from(x * x + z * z).sqrt() <= 5.4;
        for dx in -6..=6i32 {
            for dz in -6..=6i32 {
                let rim = !(inside(dx - 1, dz - 1)
                    && inside(dx + 1, dz + 1)
                    && inside(dx - 1, dz + 1)
                    && inside(dx + 1, dz - 1)
                    && inside(dx - 1, dz)
                    && inside(dx + 1, dz)
                    && inside(dx, dz - 1)
                    && inside(dx, dz + 1));
                if inside(dx, dz) && rim {
                    g.set(cx + dx, balcony + 1, cz + dz, Part::Joined(DIORITE_WALL));
                }
            }
        }
    }
    // Domed kiosk on the top balcony: core, eight columns, roof, onion dome and gilded tip.
    let (lx, lz) = lean(39);
    let (cx, cz) = (bx + lx, bz + lz);
    for y in 39..=42 {
        disc(g, cx, cz, y, 1.6, |_, _| b(SMOOTH_QUARTZ));
        for (x, z) in [
            (-3, 0),
            (3, 0),
            (0, -3),
            (0, 3),
            (-2, -2),
            (2, -2),
            (-2, 2),
            (2, 2),
        ] {
            g.set(cx + x, y, cz + z, Part::Joined(DIORITE_WALL));
        }
    }
    disc(g, cx, cz, 43, 3.6, |_, _| b(SMOOTH_QUARTZ));
    let top = onion(g, cx, cz, 44, 3, 3.0, 3.6, false);
    g.set(cx, top, cz, b(GOLD_BLOCK));
    g.set(cx, top + 1, cz, b(GOLD_BLOCK));
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    plinth(&mut g);
    tomb(&mut g);
    dome(&mut g);
    for (sx, sz) in [(1, 1), (-1, 1), (1, -1), (-1, -1)] {
        chhatri(&mut g, sx * CHHATRI_AT, sz * CHHATRI_AT);
        minaret(&mut g, sx, sz);
    }
    finish(&g)
}
