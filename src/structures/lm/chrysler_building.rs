//! Chrysler Building (Q11274), x east, y up, z south.
//!
//! 319 m Art Deco tower (William Van Alen, 1930): black granite shop fronts, a white marble and
//! brick base over the lot, setbacks at floors 16/20/24/31, the shaft with its dark window strips
//! and banded corners, the hubcap frieze with the radiator caps on the 31st floor, the steel
//! eagles of the 61st, and the stainless crown (200-276 m): seven nested arches on every side
//! with their triangular windows lit from inside, then the needle to 319 m.
//!
//! Drawn in world blocks like the Empire State Building (see there): on every front one block is
//! one step, so arches, windows and piers come out even, though the building stands at 29 degrees.
//! Sources: en Wikipedia, Wikidata Q11274 (P2048 318.9 m), OSM way 42500770 + building:parts.

use super::empire_state::{bay_at, hash, sealed, wall, walls, Blocks, Turned, Wall, K};
use super::kit::*;

pub const LAT: f64 = 40.7516017;
pub const LON: f64 = -73.9753313;
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 196647416),
    ("way", 196647417),
    ("way", 196647423),
    ("way", 260904068),
    ("way", 260904069),
    ("way", 260904070),
    ("way", 260904071),
    ("way", 260904072),
    ("way", 260904073),
    ("way", 260904074),
    ("way", 260904075),
    ("way", 260904077),
    ("way", 260904078),
    ("way", 260904079),
    ("way", 260904080),
    ("way", 260904081),
    ("way", 260904082),
    ("way", 260904084),
    ("way", 260904086),
    ("way", 260904088),
    ("way", 260904089),
    ("way", 260904090),
    ("way", 260904091),
    ("way", 260904092),
    ("way", 260904093),
    ("way", 260904094),
    ("way", 260904095),
    ("way", 260904096),
    ("way", 260904097),
    ("way", 260904098),
    ("way", 260904100),
    ("way", 260904101),
    ("way", 260904104),
    ("way", 260904105),
    ("way", 260904107),
    ("way", 260904108),
    ("way", 260904109),
    ("way", 260904110),
    ("way", 260904111),
    ("way", 260904112),
    ("way", 260904113),
    ("way", 260904114),
    ("way", 260914102),
    ("way", 260914103),
    ("way", 260914104),
    ("way", 260914105),
    ("way", 260914106),
    ("way", 260914108),
    ("way", 260914109),
    ("way", 260914110),
    ("way", 260914111),
    ("way", 260914112),
    ("way", 260914114),
    ("way", 260914115),
    ("way", 260914116),
    ("way", 260914117),
    ("way", 260914118),
    ("way", 260914119),
    ("way", 260914120),
    ("way", 260914121),
    ("way", 260914122),
    ("way", 260914123),
    ("way", 260914124),
    ("way", 260914125),
    ("way", 260914126),
    ("way", 260914127),
    ("way", 260914128),
    ("way", 260914129),
    ("way", 260914130),
    ("way", 260914131),
    ("way", 260914132),
    ("way", 260914133),
    ("way", 260914134),
    ("way", 260914135),
    ("way", 260914136),
    ("way", 260914137),
    ("way", 260914138),
    ("way", 260914141),
    ("way", 260914143),
];
pub const ANCHOR_X: f64 = 52.0;
pub const ANCHOR_Z: f64 = 52.0;
pub const GROUND_Y: i32 = 2;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
pub const SUPPRESS_HALF_X: f64 = 40.0;
pub const SUPPRESS_HALF_Z: f64 = 40.0;
pub const REACH_M: i32 = 54;
pub const HEIGHT: i32 = 319;

const TURN_DEG: f64 = 119.1;

const BRICK: Block = QUARTZ_BLOCK;
const MARBLE: Block = SMOOTH_QUARTZ;
const BAND: Block = LIGHT_GRAY_CONCRETE;
const GRANITE: Block = POLISHED_BLACKSTONE;
const GLASS_: Block = GRAY_STAINED_GLASS;
const SPANDREL: Block = POLISHED_DEEPSLATE;
const STEEL: Block = IRON_BLOCK;
const PANEL: Block = SMOOTH_STONE;
const FLOOR: Block = SMOOTH_STONE;
const LAMP: Block = GLOWSTONE;
/// Blocks from the axis to look at.
const R: i32 = 38;

/// Lot outline: the trapezoid of the block between E 42nd and E 43rd St, east side slanted.
fn in_lot(u: f64, v: f64) -> bool {
    // East side (-v): OSM way 42500770 corners in the model frame, metres from the crown axis.
    const SIDE: [(f64, f64); 10] = [
        (-30.6, -31.6),
        (-21.9, -31.6),
        (-12.1, -28.8),
        (2.2, -24.7),
        (6.6, -23.4),
        (13.4, -22.4),
        (23.0, -21.0),
        (26.0, -20.5),
        (29.6, -20.0),
        (32.3, -19.6),
    ];
    if !(-30.6..=32.3).contains(&u) || v > 32.0 {
        return false;
    }
    let vmin = SIDE
        .windows(2)
        .find(|w| u <= w[1].0)
        .map_or(SIDE[9].1, |w| {
            w[0].1 + (w[1].1 - w[0].1) * (u - w[0].0) / (w[1].0 - w[0].0)
        });
    v >= vmin
}

/// The setbacks (first layer, last layer + 1); `plan` tells their outlines. Floors are four layers.
const TIERS: [(i32, i32); 7] = [
    (0, 56),
    (56, 68),
    (68, 80),
    (80, 88),
    (88, 116),
    (116, 188),
    (188, 200),
];

fn plan(tier: usize, u: f64, v: f64) -> bool {
    let (a, c) = (u.abs(), v.abs());
    let shaft = a <= 17.5 && c <= 14.5;
    match tier {
        0 => in_lot(u, v),
        1 => shaft || (in_lot(u, v) && (13.0..=26.0).contains(&a)),
        2 => shaft || (in_lot(u, v) && (13.0..=21.5).contains(&a)),
        3 => shaft || (in_lot(u, v) && (10.0..=17.5).contains(&a) && c <= 24.0),
        4 => shaft,
        // The corners of the shaft fall back over the frieze.
        5 => shaft && (17.5 - a) + (14.5 - c) >= 4.0,
        _ => a <= 14.0 && c <= 14.0 && (14.0 - a) + (14.0 - c) >= 2.0,
    }
}

/// How far the shaft's front stands from the axis on the side `out`.
fn front(tier: usize, out: (i32, i32)) -> f64 {
    match (tier, out.0) {
        (6, _) => 14.0,
        (_, 0) => 14.5,
        _ => 17.5,
    }
}

/// One block of a wall or floor of the lower building.
fn tier_block(t: &Turned, tier: usize, w: Wall, h: i32) -> Option<Block> {
    let (h0, h1) = TIERS[tier];
    let floor = h % 4 == 0;
    let brick = match h {
        0..=7 => GRANITE,
        8..=19 => MARBLE,
        _ => BRICK,
    };
    // Steps from the middle of the front; the base counts from the axis.
    let p = w.bay
        - bay_at(
            t,
            front(tier, w.out) * f64::from(w.out.0),
            front(tier, w.out) * f64::from(w.out.1),
            w.out,
        );
    if h == h1 - 1 {
        return Some(if w.depth > 0 {
            FLOOR
        } else if tier >= 4 {
            STEEL
        } else {
            MARBLE
        });
    }
    if w.depth <= 1 && (h >= h1 - 3 || (h == h0 && h0 > 0)) {
        return Some(brick);
    }
    // The hubcap frieze under the 31st floor setback: steel discs on a grey band.
    if tier == 4 && (106..=112).contains(&h) && w.depth <= 1 {
        let disc = (108..=110).contains(&h) && p.rem_euclid(4) != 0;
        return Some(match (h, p.rem_euclid(4)) {
            (106 | 112, _) => STEEL,
            (109, 2) => GRANITE,
            _ if disc => STEEL,
            _ => GRAY_CONCRETE,
        });
    }
    let room = |all: bool| {
        // Rooms where somebody is at home; the shops on the street are all lit.
        let on = all || hash(w.bay.div_euclid(6), h / 4, w.out.0 * 3 + w.out.1 + 20) < 0.6;
        if w.depth == 3 && w.bay.rem_euclid(6) == 2 && on {
            LAMP
        } else {
            FLOOR
        }
    };
    if w.depth >= 2 {
        return match w.depth {
            2 if w.corner => Some(brick),
            2..=5 if floor => Some(room(h <= 8)),
            6 => Some(FLOOR),
            _ => None,
        };
    }
    if w.corner {
        // Grey courses round the white corners, every floor.
        return Some(if floor && h >= 20 { BAND } else { brick });
    }
    if h < 8 {
        // Shop fronts: granite piers, tall glass, a steel edge over it.
        return match (w.depth, w.bay.rem_euclid(4)) {
            (_, 0) => Some(GRANITE),
            (0, 2) if h == 5 => Some(LIGHT),
            (0, _) if h == 6 => Some(STEEL),
            (0, _) if h == 7 => Some(GRANITE),
            (0, _) => None,
            _ => Some(if h == 0 || h == 7 { GRANITE } else { GLASS_ }),
        };
    }
    let middle = match tier {
        0..=3 => h >= 20 && w.bay.rem_euclid(16) >= 6,
        _ => p.abs() <= if w.out.0 == 0 { 7 } else { 5 },
    };
    if middle {
        // Unbroken strips: white piers in front, glass and dark spandrels one block behind.
        let pier = if tier >= 4 {
            p.rem_euclid(3) == 1
        } else {
            w.bay.rem_euclid(3) == 1
        };
        return match (w.depth, pier) {
            (_, true) => Some(brick),
            (0, _) => None,
            _ => Some(if floor { SPANDREL } else { GLASS_ }),
        };
    }
    // Windows of their own, two wide, in banded brick.
    let window = !floor
        && h % 4 != 3
        && if tier >= 4 {
            p.abs() % 3 != 2
        } else {
            w.bay.rem_euclid(4) >= 2
        };
    match (w.depth, window) {
        (0, true) => None,
        (_, true) => Some(GLASS_),
        _ => Some(if floor && h >= 20 { BAND } else { brick }),
    }
}

/// The Lexington Avenue doorway: three storeys of glass under a stepped granite frame.
fn portal(t: &Turned, w: Wall, h: i32) -> Option<Option<Block>> {
    if w.out != (0, 1) || w.depth > 1 || !(0..24).contains(&h) {
        return None;
    }
    let d = (w.bay - bay_at(t, 0.0, 32.0, w.out)).abs();
    let half = if h < 12 { 5 } else { 5 - (h - 10) / 2 };
    Some(match w.depth {
        _ if d > half + 2 || h > 21 => return None,
        _ if d > half || h > 19 => Some(GRANITE),
        0 if h % 4 == 1 && d % 2 == 0 => Some(LIGHT),
        0 => None,
        _ if h == 5 || h == 11 => Some(STEEL),
        _ if d % 2 == 1 && h > 5 => Some(STEEL),
        _ if h == 0 => Some(GRANITE),
        _ => Some(GLASS_),
    })
}

fn lower(g: &mut Blocks, t: &Turned) {
    for (tier, &(h0, h1)) in TIERS.iter().enumerate() {
        let walls = walls(t, &|u, v| plan(tier, u, v), R);
        let part = |w: Wall, h: i32| match portal(t, w, h).filter(|_| tier == 0) {
            Some(p) => p,
            None => tier_block(t, tier, w, h),
        };
        for (&(x, z), &w) in &walls {
            if tier == 0 {
                g.set(x, -2, z, b(GRANITE));
                g.set(x, -1, z, b(GRANITE));
            }
            for h in h0..h1 {
                if let Some(p) =
                    part(w, h).or_else(|| sealed(&walls, (x, z), w, h, &part).then_some(BRICK))
                {
                    g.set(x, h, z, b(p));
                }
            }
            let over = |x: i32, z: i32| {
                let (u, v) = t.uv(x, z);
                if tier < 6 {
                    plan(tier + 1, u, v)
                } else {
                    u.abs().max(v.abs()) <= arch_w(0)
                }
            };
            if over(x, z) {
                continue;
            }
            if w.depth == 0 {
                g.set(x, h1, z, b(if tier >= 4 { STEEL } else { MARBLE }));
            } else if [(1, 0), (-1, 0), (0, 1), (0, -1)]
                .iter()
                .any(|&(dx, dz)| over(x + dx, z + dz))
                && (x + z) % 3 == 0
            {
                g.set(x, h1, z, b(LIGHT));
                g.set(x, h1 + 1, z, b(LIGHT));
            }
        }
    }
}

// ---- the crown -----------------------------------------------------------------------------------

const ARCHES: usize = 7;
/// Half-width of arch `k` in metres and the height it springs from. Each is two crossed vaults.
fn arch_w(k: usize) -> f64 {
    13.5 - 1.5 * k as f64
}
fn arch_s(k: usize) -> f64 {
    200.0 + 12.0 * k as f64
}
/// Height of arch `k` at `m` metres from its middle.
fn arch_top(k: usize, m: f64) -> f64 {
    let w = arch_w(k);
    if m.abs() > w {
        f64::MIN
    } else {
        arch_s(k) + (w * w - m * m).sqrt()
    }
}

/// Whether arch `k` holds the place (u, v) at layer h.
fn in_arch(k: usize, u: f64, v: f64, h: i32) -> bool {
    let w = arch_w(k);
    u.abs() <= w && v.abs() <= w && f64::from(h) + 0.5 <= arch_top(k, u).max(arch_top(k, v))
}

/// The steel front of arch `k`, `p` steps from its middle, its triangles of `warm` lamps.
fn arch_front(k: usize, p: i32, h: i32, warm: Block) -> Block {
    /// Metres along the front that one step is.
    const STEP: f64 = 1.4976;
    let (m, y) = (f64::from(p) * STEP, f64::from(h) + 0.5);
    let top = arch_top(k, m);
    // The rib: the last block under the arch, and what the next step outward no longer reaches.
    if y + 1.0 > top || y > arch_top(k, m.abs() + STEP) {
        return STEEL;
    }
    if k == 0 && m.abs() < 8.5 && y < 199.0 + (8.5 * 8.5 - m * m).sqrt() {
        // The tall windows in the lowest arch.
        return if p % 2 == 0 && h > 201 { GLASS } else { STEEL };
    }
    // Triangles along the arch, wide at the foot, those at the sides leaning outward: the middle
    // of each in steps, and its half-widths from the foot up.
    const LARGE: &[i32] = &[2, 1, 1, 0, 0, 0];
    const BROAD: &[i32] = &[1, 1, 0, 0, 0];
    const THIN: &[i32] = &[0, 0, 0, 0];
    let rows: &[(i32, &[i32])] = match k {
        0 => &[(0, BROAD), (4, BROAD), (7, THIN)],
        1 | 2 => &[(0, LARGE), (5, BROAD)],
        3 => &[(0, LARGE), (5, THIN)],
        4 => &[(0, BROAD), (3, THIN)],
        5 => &[(0, BROAD)],
        _ => &[(0, THIN)],
    };
    let lit = rows.iter().any(|&(at, half)| {
        let m = f64::from(at) * STEP;
        let foot = match k {
            0 if m >= 8.5 => 201.0,
            0 => 200.0 + (8.5 * 8.5 - m * m).sqrt(),
            _ => arch_top(k - 1, m),
        };
        let row = h - (foot + 1.0).round() as i32;
        let Some(&half) = usize::try_from(row).ok().and_then(|r| half.get(r)) else {
            return false;
        };
        let at = if at > 0 && half == 0 && row > 1 {
            at + 1
        } else {
            at
        };
        y + 2.0 <= top && (p.abs() - at).abs() <= half
    });
    if lit {
        warm
    } else {
        PANEL
    }
}

fn crown(g: &mut Blocks, t: &Turned) {
    // The sea lantern's rim reads green in a warm light.
    let warm = Block::drawn("ochre_froglight").unwrap_or(SEA_LANTERN);
    let highest = |u: f64, v: f64, h: i32| (0..ARCHES).rev().find(|&k| in_arch(k, u, v, h));
    for h in 200..278 {
        let inside = |u: f64, v: f64| highest(u, v, h).is_some();
        for x in -16..=16 {
            for z in -16..=16 {
                let (u, v) = t.uv(x, z);
                let Some(w) = wall(t, &inside, x, z) else {
                    // Floodlights on the ledges, at the foot of the next arch.
                    let ledge = highest(u, v, h - 1).is_some() || (h == 200 && plan(6, u, v));
                    let beside = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(dx, dz)| {
                        let (a, bb) = t.uv(x + dx, z + dz);
                        inside(a, bb)
                    });
                    if ledge && beside && (x + z).rem_euclid(2) == 0 {
                        g.add(x, h, z, b(LIGHT));
                        // Snow takes the cell over a ledge, not the one above it.
                        g.add(x, h + 1, z, b(LIGHT));
                    }
                    continue;
                };
                let k = highest(u, v, h).unwrap_or(0);
                let roof = !inside_at(&highest, u, v, h + 1);
                if w.depth > 3 && !roof && inside_at(&highest, u, v, h + 4) {
                    continue;
                }
                let far = u * f64::from(w.out.0) + v * f64::from(w.out.1);
                let on_front = far + f64::from(w.depth) * 1.2 > arch_w(k) - 1.6;
                let p = w.bay
                    - bay_at(
                        t,
                        arch_w(k) * f64::from(w.out.0),
                        arch_w(k) * f64::from(w.out.1),
                        w.out,
                    );
                let block = match w.depth {
                    _ if roof => STEEL,
                    0 if on_front => arch_front(k, p, h, warm),
                    0 => STEEL,
                    1 if on_front && arch_front(k, p, h, warm) == GLASS => LAMP,
                    _ => FLOOR,
                };
                g.set(x, h, z, b(block));
            }
        }
    }
    // The needle.
    for h in 270..319 {
        for (x, z) in (-1i32..=1).flat_map(|x| (-1i32..=1).map(move |z| (x, z))) {
            let ring = x.abs() + z.abs();
            let there = match h {
                270..284 => true,
                284..300 => ring <= 1,
                _ => ring == 0,
            };
            if there {
                g.set(x, h, z, b(if h >= 316 { LIGHTNING_ROD } else { STEEL }));
            } else if ring == 2 && h % 3 == 0 && h < 300 || ring == 1 && h % 4 == 0 && h < 316 {
                g.add(x, h, z, b(LIGHT));
            }
        }
    }
}

fn inside_at(highest: &dyn Fn(f64, f64, i32) -> Option<usize>, u: f64, v: f64, h: i32) -> bool {
    highest(u, v, h).is_some()
}

/// A steel eagle's head on a long neck, reaching out from a corner: `f` blocks forward, `s` to
/// the side. One block wide from the neck on, so that it stays slim from every side.
fn eagle(g: &mut Blocks, at: (i32, i32), h: i32, ahead: (i32, i32)) {
    let mut put = |f: i32, s: i32, y: i32, part: Block| {
        g.set(
            at.0 + f * ahead.0 - s * ahead.1,
            h + y,
            at.1 + f * ahead.1 + s * ahead.0,
            b(part),
        );
    };
    // The shoulders, closed against the wall, narrowing to the neck.
    for f in -4i32..=2 {
        let half = if f <= 0 { 2 } else { 1 };
        for s in -half..=half {
            for y in 0..=3 {
                if f <= 0 || (1..=2).contains(&y) || (f == 1 && y < 3) {
                    put(f, s, y, STEEL);
                }
            }
        }
    }
    const HEAD: &[(i32, i32)] = &[
        (2, 3),
        (3, 1),
        (3, 2),
        (3, 3),
        (4, 2),
        (4, 3),
        (4, 4),
        (5, 3),
        (5, 4),
        (5, 5),
        (6, 3),
        (6, 4),
        (6, 5),
        (7, 3),
        (7, 4),
    ];
    for &(f, y) in HEAD {
        put(f, 0, y, STEEL);
    }
    // The beak, hooked down.
    put(8, 0, 4, PANEL);
    put(8, 0, 3, PANEL);
    put(9, 0, 3, PANEL);
    for (f, s, y) in [(4, 0, 1), (6, 0, 2), (8, 0, 2), (5, 1, 3), (5, -1, 3)] {
        put(f, s, y, LIGHT);
    }
}

/// A winged radiator cap on a corner of the 31st floor.
fn radiator_cap(g: &mut Blocks, at: (i32, i32), h: i32, ahead: (i32, i32)) {
    let mut put = |f: i32, s: i32, y: i32, part: Block| {
        g.set(
            at.0 + f * ahead.0 - s * ahead.1,
            h + y,
            at.1 + f * ahead.1 + s * ahead.0,
            b(part),
        );
    };
    for y in 0..=5 {
        let r: i32 = [1, 1, 0, 1, 1, 0][y as usize];
        for f in -r..=r {
            for s in -r..=r {
                put(f, s, y, STEEL);
            }
        }
    }
    for i in 1..=4 {
        for s in [-1, 1] {
            put(-i, s * (1 + i / 2), 3 + i / 2, STEEL);
            put(-i, s * (1 + i / 2), 4 + i / 2, STEEL);
            put(-i, s * (i / 2).max(1), 3 + i / 2, STEEL);
        }
    }
    put(2, 0, 2, LIGHT);
    put(1, 0, 2, STEEL);
}

/// The corner (u, v) of the building in blocks, and the world direction nearest to outward there.
fn corner(t: &Turned, u: f64, v: f64) -> ((i32, i32), (i32, i32)) {
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    let (x, z) = ((c * u - s * v) * K, (s * u + c * v) * K);
    debug_assert!((t.uv(x.round() as i32, z.round() as i32).0 - u).abs() < 2.0);
    let ahead = if x.abs() > z.abs() {
        (x.signum() as i32, 0)
    } else {
        (0, z.signum() as i32)
    };
    ((x.round() as i32, z.round() as i32), ahead)
}

pub fn build() -> PalettizedSchematic {
    let t = Turned::new(TURN_DEG);
    let mut g = Blocks::default();
    lower(&mut g, &t);
    crown(&mut g, &t);
    for (su, sv) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        let (at, _) = corner(&t, 14.0 * su, 14.0 * sv);
        // Both corners of one side may look the same way, so the diagonal decides.
        let (_, ahead) = corner(&t, 10.0 * su, 10.0 * sv);
        eagle(&mut g, at, 193, ahead);
        let (at, _) = corner(&t, 15.5 * su, 12.5 * sv);
        radiator_cap(&mut g, at, 116, ahead);
    }
    let mut model = g.to_model(ANCHOR_X, GROUND_Y);
    // Single blocks inside the vaults that touch the rest only along an edge.
    drop_floating(&mut model, GROUND_Y, 40);
    finish(&model)
}
