//! Empire State Building (Q9188), x east, y up, z south.
//!
//! 443.1 m Art Deco tower (Shreve, Lamb & Harmon, 1931): a 5-storey base over the lot, a limestone
//! shaft with stepped setbacks (floors 21/25/30/72/81/85), the 86th-floor observation deck at 320 m,
//! the winged mooring mast (340-368 m), the 102nd-floor drum and the antenna to 443 m.
//!
//! Drawn for close views, so in the blocks of the world and not in metres: a map of this Earth
//! has `K` blocks per metre here, and at that scale a one-metre pier drawn in the model's own cells
//! would come and go along the wall. `Blocks` holds the drawing in world blocks, and `to_model`
//! hands every model cell the block its middle falls in, which the placement turns back into
//! exactly that block. In a world of another scale the pattern widens but stays whole.
//! Sources: en Wikipedia, OSM building:parts (setbacks), photos for the bays.

use super::kit::*;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};

pub const LAT: f64 = 40.7484226;
pub const LON: f64 = -73.9856643;
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 137425125),
    ("way", 137425127),
    ("way", 137425128),
    ("way", 137425129),
    ("way", 137425131),
    ("way", 137425133),
    ("way", 137425142),
    ("way", 137425144),
    ("way", 137425145),
    ("way", 265932618),
    ("relation", 2098969),
];
pub const ANCHOR_X: f64 = 76.0;
pub const ANCHOR_Z: f64 = 76.0;
pub const GROUND_Y: i32 = 2;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
pub const SUPPRESS_HALF_X: f64 = 70.0;
pub const SUPPRESS_HALF_Z: f64 = 40.0;
pub const REACH_M: i32 = 78;
pub const HEIGHT: i32 = 443;

/// Red and green lights on the top floors, the crown and the antenna: set by the prescan for a
/// run with `--christmas`.
pub static SEASON: AtomicBool = AtomicBool::new(false);

/// Whether the festive lights are on. `LANDMARK_SEASON` turns them on for a dump.
pub(super) fn season() -> bool {
    SEASON.load(Ordering::Relaxed) || std::env::var_os("LANDMARK_SEASON").is_some()
}

/// World blocks per metre at Manhattan's latitude, as `landmarks::ground_scale` measures it.
pub(super) const K: f64 = 0.763;

const TURN_DEG: f64 = 29.1;

// Bone block stays warm in blue dusk; smooth sandstone turns green there.
const STONE_: Block = BONE_BLOCK;
const CARVED: Block = CHISELED_SANDSTONE;
const GLASS: Block = GRAY_STAINED_GLASS;
const STEEL: Block = IRON_BLOCK;
const SPANDREL: Block = POLISHED_DEEPSLATE;
const GRANITE: Block = POLISHED_BLACKSTONE;
const FLOOR: Block = SMOOTH_STONE;
const LAMP: Block = GLOWSTONE;

/// A drawing in world blocks round the anchor: block (0, h, 0) is the one the axis stands in,
/// h = 0 the first layer over the street.
#[derive(Default)]
pub(super) struct Blocks {
    cells: HashMap<(i32, i32), HashMap<i32, Part>>,
}

impl Blocks {
    pub(super) fn set(&mut self, x: i32, h: i32, z: i32, part: Part) {
        self.cells.entry((x, z)).or_default().insert(h, part);
    }
    /// Sets the block where there is none yet.
    pub(super) fn add(&mut self, x: i32, h: i32, z: i32, part: Part) {
        self.cells
            .entry((x, z))
            .or_default()
            .entry(h)
            .or_insert(part);
    }

    /// The model in metre cells: each takes the block its middle falls in. `anchor` is a whole
    /// number of cells and the same on both axes.
    pub(super) fn to_model(&self, anchor: f64, ground_y: i32) -> Grid {
        let mut g = Grid::default();
        let n = 2 * anchor as i32;
        let block = |c: i32| ((f64::from(c) + 0.5 - anchor) * K).floor() as i32;
        for x in 0..n {
            for z in 0..n {
                if let Some(column) = self.cells.get(&(block(x), block(z))) {
                    for (&h, &part) in column {
                        g.set(x, h + ground_y, z, part);
                    }
                }
            }
        }
        g
    }
}

/// The building's own frame: u along the long side, v across, metres from the axis.
pub(super) struct Turned {
    s: f64,
    c: f64,
}

impl Turned {
    pub(super) fn new(deg: f64) -> Self {
        let (s, c) = deg.to_radians().sin_cos();
        Turned { s, c }
    }
    pub(super) fn uv(&self, x: i32, z: i32) -> (f64, f64) {
        let (x, z) = (f64::from(x) / K, f64::from(z) / K);
        (self.c * x + self.s * z, -self.s * x + self.c * z)
    }
}

/// Where a block stands in a wall: `depth` whole blocks behind the front, `bay` its place along
/// the front (one block per step), `corner` at an outer edge.
#[derive(Clone, Copy)]
pub(super) struct Wall {
    pub(super) depth: i32,
    pub(super) bay: i32,
    pub(super) corner: bool,
    /// Outward in the building's frame: (1, 0), (-1, 0), (0, 1) or (0, -1).
    pub(super) out: (i32, i32),
}

/// The wall place of block (x, z) in a plan, `None` outside it; `depth` stops at 9.
pub(super) fn wall(t: &Turned, inside: &dyn Fn(f64, f64) -> bool, x: i32, z: i32) -> Option<Wall> {
    let (u, v) = t.uv(x, z);
    if !inside(u, v) {
        return None;
    }
    let mut best = (f64::MAX, (0, 0));
    let mut near = [f64::MAX; 2];
    for (axis, du, dv) in [(0, 1, 0), (0, -1, 0), (1, 0, 1), (1, 0, -1)] {
        for i in 1..=48 {
            let d = f64::from(i) * 0.25;
            if !inside(u + d * f64::from(du), v + d * f64::from(dv)) {
                near[axis] = near[axis].min(d);
                if d < best.0 {
                    best = (d, (du, dv));
                }
                break;
            }
        }
    }
    let out = best.1;
    if out == (0, 0) {
        return Some(Wall {
            depth: 9,
            bay: 0,
            corner: false,
            out,
        });
    }
    // The world direction nearest to outward: a front seen that way has one block per step.
    let (wx, wz) = (
        t.c * f64::from(out.0) - t.s * f64::from(out.1),
        t.s * f64::from(out.0) + t.c * f64::from(out.1),
    );
    let (sx, sz) = if wx.abs() > wz.abs() {
        (wx.signum() as i32, 0)
    } else {
        (0, wz.signum() as i32)
    };
    let mut depth = 0;
    while depth < 9 {
        let (a, bb) = t.uv(x + sx * (depth + 1), z + sz * (depth + 1));
        if !inside(a, bb) {
            break;
        }
        depth += 1;
    }
    let bay = if sx == 0 { x } else { z };
    // Just behind an inner corner every way out runs into a wing and only the diagonal is open. On
    // a straight front that happens to the glass alone, which closes the wall itself.
    let nook = (-1..=1).any(|dx| {
        (-1..=1).any(|dz| {
            let (a, bb) = t.uv(x + dx, z + dz);
            !inside(a, bb)
        })
    });
    if depth >= 2 && nook {
        return Some(Wall {
            depth: 1,
            bay,
            corner: true,
            out,
        });
    }
    // Beside an inner corner the way straight out runs into the other wing: solid there.
    let true_depth = (best.0 * K) as i32;
    if depth > true_depth + 1 && true_depth <= 2 {
        return Some(Wall {
            depth: true_depth,
            bay,
            corner: true,
            out,
        });
    }
    Some(Wall {
        depth,
        bay,
        corner: near[0] < 2.3 && near[1] < 2.3,
        out,
    })
}

/// Every block of a plan with its wall place.
pub(super) fn walls(
    t: &Turned,
    inside: &dyn Fn(f64, f64) -> bool,
    reach: i32,
) -> HashMap<(i32, i32), Wall> {
    (-reach..=reach)
        .flat_map(|x| (-reach..=reach).map(move |z| (x, z)))
        .filter_map(|(x, z)| Some(((x, z), wall(t, inside, x, z)?)))
        .collect()
}

/// Whether an empty block behind the wall would open to the outside: where two fronts meet, the
/// steps of one may leave a gap beside the glass of the other.
pub(super) fn sealed(
    walls: &HashMap<(i32, i32), Wall>,
    (x, z): (i32, i32),
    w: Wall,
    h: i32,
    part: &dyn Fn(Wall, i32) -> Option<Block>,
) -> bool {
    w.depth >= 1
        && [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(dx, dz)| {
            match walls.get(&(x + dx, z + dz)) {
                None => true,
                Some(n) => n.depth == 0 && matches!(part(*n, h), None | Some(LIGHT)),
            }
        })
}

/// The `bay` in the middle of a front: the block where the outward line from (u, v) metres meets it.
pub(super) fn bay_at(t: &Turned, u: f64, v: f64, out: (i32, i32)) -> i32 {
    let (x, z) = ((t.c * u - t.s * v) * K, (t.s * u + t.c * v) * K);
    let wx = t.c * f64::from(out.0) - t.s * f64::from(out.1);
    let wz = t.s * f64::from(out.0) + t.c * f64::from(out.1);
    if wx.abs() > wz.abs() {
        z.round() as i32
    } else {
        x.round() as i32
    }
}

/// A repeatable 0..1 number for a room.
pub(super) fn hash(a: i32, b: i32, c: i32) -> f64 {
    let mut n = (a as u32).wrapping_mul(0x9E37_79B1)
        ^ (b as u32).wrapping_mul(0x85EB_CA77)
        ^ (c as u32).wrapping_mul(0xC2B2_AE3D);
    n ^= n >> 15;
    n = n.wrapping_mul(0x2C1B_3C6D);
    n ^= n >> 13;
    f64::from(n & 0xFFFF) / 65536.0
}

/// One setback: layers h0..h1 over the plan, a union of rectangles (u0, u1, v0, v1) in metres.
/// Floors are four layers, so h0 and h1 are multiples of four.
struct Tier {
    h0: i32,
    h1: i32,
    plan: &'static [(f64, f64, f64, f64)],
    chamfer: f64,
}

const TIERS: [Tier; 10] = [
    Tier {
        h0: 0,
        h1: 24,
        plan: &[(-65.0, 65.0, -32.0, 28.0)],
        chamfer: 0.0,
    },
    Tier {
        h0: 24,
        h1: 76,
        plan: &[
            (-47.0, 47.0, -20.0, 20.5),
            (-47.0, -36.0, -25.0, 25.5),
            (-14.0, 14.0, -25.0, 25.5),
            (36.0, 47.0, -25.0, 25.5),
        ],
        chamfer: 0.0,
    },
    Tier {
        h0: 76,
        h1: 92,
        plan: &[(-36.0, 35.0, -20.0, 20.5), (-14.0, 14.0, -25.0, 25.5)],
        chamfer: 0.0,
    },
    Tier {
        h0: 92,
        h1: 116,
        plan: &[(-35.0, 34.0, -14.5, 14.5), (-28.0, 27.0, -20.0, 20.5)],
        chamfer: 0.0,
    },
    Tier {
        h0: 116,
        h1: 256,
        plan: &[
            (-29.0, 28.0, -14.5, 14.5),
            (-22.5, -10.0, -20.0, 20.5),
            (9.5, 22.0, -20.0, 20.5),
        ],
        chamfer: 0.0,
    },
    Tier {
        h0: 256,
        h1: 292,
        plan: &[
            (-27.0, 26.0, -14.5, 14.5),
            (-27.0, -12.0, -18.0, 18.5),
            (11.5, 26.0, -18.0, 18.5),
        ],
        chamfer: 0.0,
    },
    Tier {
        h0: 292,
        h1: 312,
        plan: &[(-23.0, 23.0, -14.0, 14.5)],
        chamfer: 3.0,
    },
    Tier {
        h0: 312,
        h1: 320,
        plan: &[(-21.0, 21.0, -12.5, 13.0)],
        chamfer: 3.0,
    },
    Tier {
        h0: 320,
        h1: 332,
        plan: &[(-17.5, 17.5, -10.0, 10.5)],
        chamfer: 2.0,
    },
    Tier {
        h0: 332,
        h1: 340,
        plan: &[(-11.0, 11.0, -9.0, 9.0)],
        chamfer: 2.5,
    },
];
/// From this layer up the tower is floodlit: the 72nd floor.
const FLOODLIT: i32 = 256;

impl Tier {
    fn inside(&self, u: f64, v: f64) -> bool {
        self.plan.iter().any(|&(u0, u1, v0, v1)| {
            u >= u0
                && u <= u1
                && v >= v0
                && v <= v1
                && (u - u0).min(u1 - u) + (v - v0).min(v1 - v) >= self.chamfer
        })
    }
}

/// The glass, mullion and spandrel of the window strips at layer `h`.
fn strip(h: i32, festive: bool) -> (Block, Block, Block) {
    match h {
        292..312 if festive => (GLASS, LIME_CONCRETE, LIME_CONCRETE),
        312..332 if festive => (GLASS, RED_CONCRETE, RED_CONCRETE),
        332..340 if festive => (GLASS, LIME_CONCRETE, LIME_CONCRETE),
        _ => (GLASS, STEEL, SPANDREL),
    }
}

/// The layers with a hidden lamp in the recesses over a setback below the floodlit floors.
fn washed(t: &Tier, h: i32) -> bool {
    t.h0 > 0 && h < FLOODLIT && matches!(h - t.h0, 3 | 9 | 17)
}

/// One block of a setback's walls and floors. Bays of four: a limestone pier in front, and set
/// back one block a window, a steel mullion and a window, with a dark spandrel at every floor.
fn tier_block(t: &Tier, w: Wall, h: i32, festive: bool) -> Option<Block> {
    let (glass, mullion, spandrel) = strip(h, festive);
    let stone = if h < 8 { GRANITE } else { STONE_ };
    let floor = h % 4 == 0;
    let bay = w.bay.rem_euclid(4);
    if h == t.h1 - 1 {
        return Some(if w.depth == 0 { stone } else { FLOOR });
    }
    if w.depth <= 1 && (h >= t.h1 - 3 || (h == t.h0 && t.h0 > 0)) {
        return Some(if h == t.h1 - 2 && w.depth == 0 && bay == 2 {
            CARVED
        } else {
            stone
        });
    }
    if (w.corner || bay == 0) && w.depth <= 2 {
        return Some(stone);
    }
    match w.depth {
        // The floodlights stand in the recess, in front of the mullion, out of sight.
        0 if h >= FLOODLIT && bay == 2 && h % 3 == 0 => Some(LIGHT),
        0 if h < 8 && bay == 2 && h == 6 => Some(LIGHT),
        // Softer over each lower setback: the wash thins out upwards.
        0 if washed(t, h) && bay == 2 => Some(LIGHT),
        0 => None,
        1 if bay == 2 => Some(mullion),
        // Two layers deep where the festive colours are.
        1 if floor || (festive && h >= 292 && h % 4 == 1) => Some(spandrel),
        1 => Some(glass),
        // Rooms where somebody is at home: a lamp behind the mullion lights the window on either
        // side. On the street all of them.
        2 if bay == 2 && h % 4 == 2 => {
            let share = if h < 8 {
                1.0
            } else if h >= FLOODLIT {
                0.8
            } else {
                0.4
            };
            (hash(w.bay.div_euclid(4), h / 4, w.out.0 * 3 + w.out.1) < share).then_some(LAMP)
        }
        2..=5 if floor => Some(FLOOR),
        6 => Some(FLOOR),
        _ => None,
    }
}

/// The Fifth Avenue portal in the middle of the east end: three tall windows between piers.
fn portal(t: &Turned, w: Wall, h: i32) -> Option<Option<Block>> {
    if w.out != (1, 0) || !(1..22).contains(&h) {
        return None;
    }
    let d = (w.bay - bay_at(t, 65.0, -2.0, w.out)).abs();
    if d > 7 || w.depth > 2 {
        return None;
    }
    let pier = matches!(d, 2 | 6 | 7);
    Some(match (w.depth, h) {
        (0, 19) if d < 6 => Some(CARVED),
        (_, 18..=21) => Some(STONE_),
        (0, _) if pier => Some(STONE_),
        (0, 16) if d % 2 == 0 => Some(LIGHT),
        (0, 5) if d % 2 == 0 => Some(LIGHT),
        (0, _) => None,
        (1, _) if pier => Some(STONE_),
        (1, 4 | 5) => Some(GOLD_BLOCK),
        (1, 6..=17) if d == 0 || d == 4 => Some(STEEL),
        (1, _) => Some(GLASS),
        (2, 5 | 10 | 15) => Some(LAMP),
        _ => None,
    })
}

fn shaft(g: &mut Blocks, t: &Turned, festive: bool) {
    const R: i32 = 57;
    for (i, tier) in TIERS.iter().enumerate() {
        let walls = walls(t, &|u, v| tier.inside(u, v), R);
        let over = TIERS.get(i + 1);
        let part = |w: Wall, h: i32| match portal(t, w, h).filter(|_| i == 0) {
            Some(p) => p,
            None => tier_block(tier, w, h, festive),
        };
        for (&(x, z), &w) in &walls {
            let (u, v) = t.uv(x, z);
            if i == 0 {
                g.set(x, -2, z, b(GRANITE));
                g.set(x, -1, z, b(GRANITE));
            }
            for h in tier.h0..tier.h1 {
                if let Some(p) =
                    part(w, h).or_else(|| sealed(&walls, (x, z), w, h, &part).then_some(STONE_))
                {
                    g.set(x, h, z, b(p));
                }
            }
            // The parapet round the setback, the piers one block higher; floodlights at the
            // foot of the wall behind it.
            if over.is_some_and(|o| o.inside(u, v)) {
                continue;
            }
            if w.depth == 0 {
                g.set(x, tier.h1, z, b(STONE_));
                if w.corner || w.bay.rem_euclid(4) == 0 {
                    g.set(x, tier.h1 + 1, z, b(STONE_));
                }
            } else if let Some(o) = over {
                let beside = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(dx, dz)| {
                    let (a, bb) = t.uv(x + dx, z + dz);
                    o.inside(a, bb)
                });
                // The upper one stays when snow takes the cell over the roof.
                if beside && (x + z).rem_euclid(3) == 0 {
                    g.set(x, tier.h1, z, b(LIGHT));
                    g.set(x, tier.h1 + 1, z, b(LIGHT));
                }
            }
        }
    }
}

/// The mooring mast, the 102nd floor and the antenna: round the axis, radii in blocks.
fn crown(g: &mut Blocks, t: &Turned, festive: bool) {
    let (stripe, wing) = if festive {
        (RED_CONCRETE, LIME_CONCRETE)
    } else {
        (STEEL, STEEL)
    };
    // How far the four wings reach at a layer, stepping in towards the top.
    let reach = |h: i32| match h {
        340..346 => 8.6,
        346..352 => 7.8,
        352..358 => 7.0,
        358..363 => 6.2,
        _ => 5.4,
    };
    for x in -10i32..=10 {
        for z in -10i32..=10 {
            let r = f64::from(x * x + z * z).sqrt();
            let (u, v) = t.uv(x, z);
            // Across and along the nearest diagonal of the building, in blocks.
            let along = (u.abs() + v.abs()) * K * std::f64::consts::FRAC_1_SQRT_2;
            let across = (u.abs() - v.abs()).abs() * K * std::f64::consts::FRAC_1_SQRT_2;
            for h in 340..368 {
                let block = if across <= 0.95 && r > 3.4 && along <= reach(h) {
                    // A bright steel edge on each wing.
                    if along > reach(h) - 1.0 || h + 1 == 368 {
                        STEEL
                    } else {
                        wing
                    }
                } else if r <= 4.6 && r > 3.6 {
                    // Tall glass between the wings, a stripe up the middle of each side.
                    match (h - 340) % 7 {
                        0 => STEEL,
                        _ if u.abs().min(v.abs()) * K <= 0.75 => stripe,
                        _ => GLASS,
                    }
                } else if r <= 3.6 && r > 2.5 && h % 3 == 0 {
                    SEA_LANTERN
                } else if r <= 2.5 || (r <= 3.6 && h % 7 == 4) {
                    FLOOR
                } else if r > 4.6 && r <= 5.6 && h % 5 == 2 {
                    LIGHT
                } else {
                    continue;
                };
                g.add(x, h, z, b(block));
            }
            // The deck of the 101st floor, the drum of the 102nd and the cone over it.
            for h in 368..387 {
                let (shell, block) = match h {
                    368 | 369 => (r <= 5.7, STEEL),
                    370 if r > 4.7 => (r <= 5.7, IRON_BARS),
                    370 => (r <= 3.0, FLOOR),
                    371..=378 if r > 3.0 => {
                        (r <= 4.1, if (h - 371) % 4 == 3 { STEEL } else { GLASS })
                    }
                    371..=378 => (
                        true,
                        if r > 2.0 && h % 2 == 0 {
                            SEA_LANTERN
                        } else {
                            FLOOR
                        },
                    ),
                    379 | 380 => (r <= 5.1, STEEL),
                    381 | 382 => (r <= 4.1, STEEL),
                    383 => (r <= 3.2, STEEL),
                    384 => (r <= 2.9, STEEL),
                    385 => (r <= 2.3, STEEL),
                    _ => (r <= 1.5, STEEL),
                };
                if shell {
                    let part = if block == IRON_BARS {
                        Part::Joined(IRON_BARS)
                    } else {
                        b(block)
                    };
                    g.add(x, h, z, part);
                } else if (370..379).contains(&h) && r <= 5.1 && h % 4 == 0 || h == 381 && r <= 5.1
                {
                    g.add(x, h, z, b(LIGHT));
                }
            }
        }
    }
    // The antenna: a cross of panels round a lit core, collars, then a thin pole and the rod.
    for h in 387..443 {
        for (x, z) in (-1i32..=1).flat_map(|x| (-1i32..=1).map(move |z| (x, z))) {
            let ring = x.abs() + z.abs();
            let collar = h < 424 && (h - 387) % 9 == 8;
            let part = match (h, ring) {
                (_, 0) if h < 424 => b(if festive || collar {
                    SEA_LANTERN
                } else {
                    STEEL
                }),
                (424..438, 0) => b(STEEL),
                (_, 0) => b(LIGHTNING_ROD),
                (_, _) if collar => b(STEEL),
                (_, 1) if h < 424 => match (festive, (h - 387) / 9 % 2) {
                    (true, 0) => b(RED_CONCRETE),
                    (true, _) => b(LIME_CONCRETE),
                    _ => b(LIGHT_GRAY_CONCRETE),
                },
                (424..434, 1) if h % 3 == 0 => Part::Joined(IRON_BARS),
                (_, 2) if h < 424 && h % 2 == 0 => b(LIGHT),
                (424, 1) => b(REDSTONE_BLOCK),
                _ => continue,
            };
            g.add(x, h, z, part);
        }
    }
}

pub fn build() -> PalettizedSchematic {
    let t = Turned::new(TURN_DEG);
    let mut g = Blocks::default();
    let festive = season();
    shaft(&mut g, &t, festive);
    crown(&mut g, &t, festive);
    finish(&g.to_model(ANCHOR_X, GROUND_Y))
}
