//! Piata Mare, the Great Square of Sibiu (Wikidata Q6675722), at one block per metre, x east, y up, z south:
//! the Brukenthal Palace (Piata Mare 4, baroque, 1779-88), the Roman Catholic (Jesuit) church of the Holy
//! Trinity (1726-33) and the Primaria (City Hall). The Council Tower has its own model, and the town houses
//! round the square are built by the regional rules like the rest of the old town.
//!
//! Footprints are the mapped OSM outlines (ODbL) in metres east/south of the square's mapped centre (45.79690,
//! 24.15170); the model is axis-aligned in the world. Roofs are brick stairs and slabs with an eave one block
//! out: a hip round the palace and its court, a low hip on the Primaria, a gabled nave with its ridge along the
//! square. Walls: pastel plaster, plinth, string courses, bays of dark windows. Real photos (Wikimedia Commons
//! categories "Piata Mare (Sibiu)", "Brukenthal Palace", "Biserica Romano-Catolica Sfanta Treime din Sibiu");
//! storeys from the OSM building:levels.

use super::kit::*;
// In order: where two houses meet the last block written stays, so it must be the same each run.
use std::collections::BTreeSet;

pub const LAT: f64 = 45.79690;
pub const LON: f64 = 24.15170;
/// OSM elements the model replaces (none is tagged with the QID).
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 40124717),
    ("way", 40253668),
    ("way", 440974340),
    ("relation", 6565010),
];
/// Model XZ (cell corner) that lands on (`LAT`, `LON`).
pub const ANCHOR_X: f64 = OX as f64 - 0.5;
pub const ANCHOR_Z: f64 = OZ as f64 - 0.5;
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// The buildings are listed in `OSM_IDS`; the box around the anchor (open square) holds none.
pub const SUPPRESS_HALF_X: f64 = 1.0;
pub const SUPPRESS_HALF_Z: f64 = 1.0;
pub const REACH_M: i32 = 160;
pub const HEIGHT: i32 = 26;

/// Model cell of the mapped centre of the square.
const OX: i32 = 151;
const OZ: i32 = 91;

const PLINTH: Block = STONE_BRICKS;
const TRIM: Block = SMOOTH_QUARTZ;
const GLASS: Block = TINTED_GLASS;
const FLOOR: Block = SMOOTH_STONE;

#[derive(PartialEq)]
enum Roof {
    /// Rises from every side.
    Hip,
    /// The same at half the pitch.
    LowHip,
    /// The ridge runs along the front, the end walls stand up to the roof.
    Gable,
}

struct House {
    pts: &'static [(f64, f64)],
    holes: &'static [&'static [(f64, f64)]],
    levels: i32,
    wall: Block,
    eave: i32,
    roof: Roof,
    /// Index of the ring edge (pts[fe] to pts[fe + 1]) that faces the square.
    fe: usize,
}

type Cell = (i32, i32);
const N4: [Cell; 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

fn ring_has(poly: &[(f64, f64)], x: f64, z: f64) -> bool {
    let mut inside = false;
    for w in poly.windows(2) {
        let ((x1, z1), (x2, z2)) = (w[0], w[1]);
        if (z1 > z) != (z2 > z) && x < (x2 - x1) * (z - z1) / (z2 - z1) + x1 {
            inside = !inside;
        }
    }
    inside
}

fn in_house(h: &House, x: f64, z: f64) -> bool {
    ring_has(h.pts, x, z) && !h.holes.iter().any(|r| ring_has(r, x, z))
}

/// Metres east/south of the anchor of the centre of cell `c`.
fn centre(c: Cell) -> (f64, f64) {
    (
        f64::from(c.0) + 0.5 - f64::from(OX),
        f64::from(c.1) + 0.5 - f64::from(OZ),
    )
}

fn set(g: &mut Grid, x: i32, y: i32, z: i32, p: Part) {
    g.set(x, y + 1, z, p);
}

/// Every ring edge with its start point and unit direction, the wall a cell belongs to.
#[allow(clippy::type_complexity)]
fn edges(h: &House) -> Vec<((f64, f64), (f64, f64), f64)> {
    let mut v = Vec::new();
    for r in std::iter::once(h.pts).chain(h.holes.iter().copied()) {
        for w in r.windows(2) {
            let (dx, dz) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
            let l = dx.hypot(dz);
            if l > 0.01 {
                v.push((w[0], (dx / l, dz / l), l));
            }
        }
    }
    v
}

/// (distance, along-edge position) of point `p` against its nearest edge.
#[allow(clippy::type_complexity)]
fn nearest_edge(es: &[((f64, f64), (f64, f64), f64)], p: (f64, f64)) -> (f64, f64) {
    let mut best = (f64::MAX, 0.0);
    for &(a, d, l) in es {
        let t = ((p.0 - a.0) * d.0 + (p.1 - a.1) * d.1).clamp(0.0, l);
        let q = (a.0 + d.0 * t, a.1 + d.1 * t);
        let dist = (p.0 - q.0).hypot(p.1 - q.1);
        if dist < best.0 {
            best = (dist, t);
        }
    }
    best
}

pub fn build() -> PalettizedSchematic {
    finish(&model())
}

/// The cells whose middle lies in `inside`.
fn raster(pts: &[(f64, f64)], inside: impl Fn(f64, f64) -> bool) -> BTreeSet<Cell> {
    let span = |at: fn(&(f64, f64)) -> f64, o: i32| {
        let v = pts.iter().map(at);
        let (lo, hi) = (
            v.clone().fold(f64::MAX, f64::min),
            v.fold(f64::MIN, f64::max),
        );
        (lo.floor() as i32 + o - 1)..=(hi.ceil() as i32 + o + 1)
    };
    span(|p| p.1, OZ)
        .flat_map(|z| span(|p| p.0, OX).map(move |x| (x, z)))
        .filter(|&c| {
            let (x, z) = centre(c);
            inside(x, z)
        })
        .collect()
}

fn model() -> Grid {
    let near: BTreeSet<Cell> = NEAR
        .iter()
        .flat_map(|ring| raster(ring, |x, z| ring_has(ring, x, z)))
        .collect();
    let mut g = Grid::default();
    for h in HOUSES {
        one_house(&mut g, h, &raster(h.pts, |x, z| in_house(h, x, z)), &near);
    }
    g
}

fn one_house(g: &mut Grid, h: &House, cells: &BTreeSet<Cell>, near: &BTreeSet<Cell>) {
    let ev = h.eave;
    let es = edges(h);
    let is_wall = |c: Cell| N4.iter().any(|d| !cells.contains(&(c.0 + d.0, c.1 + d.1)));

    // Frame of the square-facing wall: origin a, along d, inward normal n.
    let (a, e) = (h.pts[h.fe], h.pts[h.fe + 1]);
    let fl = (e.0 - a.0).hypot(e.1 - a.1).max(0.01);
    let d = ((e.0 - a.0) / fl, (e.1 - a.1) / fl);
    // The interior lies to the left of the travel direction when the ring's signed area is positive.
    let area: f64 = h
        .pts
        .windows(2)
        .map(|w| w[0].0 * w[1].1 - w[1].0 * w[0].1)
        .sum();
    let n = if area > 0.0 { (-d.1, d.0) } else { (d.1, -d.0) };
    let depth = |c: Cell| {
        let p = centre(c);
        (p.0 - a.0) * n.0 + (p.1 - a.1) * n.1
    };
    let smax = cells.iter().map(|&c| depth(c)).fold(1.0f64, f64::max);
    let shell: Vec<Cell> = cells.iter().copied().filter(|&c| is_wall(c)).collect();
    // Metres in from the eave, and the way up the slope.
    let slope = |c: Cell| -> (f64, (f64, f64)) {
        if h.roof == Roof::Gable {
            let s = depth(c);
            return if s <= smax - s {
                (s, n)
            } else {
                (smax - s, (-n.0, -n.1))
            };
        }
        let from = |q: Cell| (f64::from(c.0 - q.0), f64::from(c.1 - q.1));
        let len = |v: (f64, f64)| v.0.hypot(v.1);
        let up = shell
            .iter()
            .map(|&q| from(q))
            .min_by(|v, w| len(*v).total_cmp(&len(*w)));
        up.map_or((0.0, n), |v| (len(v), v))
    };
    // Courses up the roof; 0.85 a metre makes one a block on the map, which is smaller here.
    let course = |c: Cell| (slope(c).0.max(0.0) * 0.85).floor() as i32;
    let top_of = |c: Cell| {
        ev + 1
            + if h.roof == Roof::LowHip {
                course(c) / 2
            } else {
                course(c)
            }
    };
    let tile = |c: Cell| -> Part {
        let k = course(c);
        if h.roof == Roof::LowHip {
            return if k % 2 == 0 {
                Part::Slab(BRICK_SLAB, false)
            } else {
                b(BRICK)
            };
        }
        if N4.iter().all(|d| {
            let q = (c.0 + d.0, c.1 + d.1);
            cells.contains(&q) && course(q) <= k
        }) {
            return Part::Slab(BRICK_SLAB, false);
        }
        let mut up = slope(c).1;
        if up == (0.0, 0.0) {
            // A wall cell rises away from its open side.
            for d in N4
                .iter()
                .filter(|d| !cells.contains(&(c.0 + d.0, c.1 + d.1)))
            {
                up = (up.0 - f64::from(d.0), up.1 - f64::from(d.1));
            }
        }
        let dir = match up {
            (x, z) if x.abs() >= z.abs() => {
                if x >= 0.0 {
                    Dir::E
                } else {
                    Dir::W
                }
            }
            (_, z) => {
                if z >= 0.0 {
                    Dir::S
                } else {
                    Dir::N
                }
            }
        };
        stair(BRICK_STAIRS, dir)
    };

    // Window bays: spacing, from, to, height and the first course above the floor.
    let (per, bay0, bay1, win_h, win_lo) = match h.roof {
        Roof::Gable => (6.0, 1.5, 4.5, 6, 3),
        Roof::Hip => (5.0, 1.0, 4.0, 3, 2),
        Roof::LowHip => (4.0, 1.0, 3.0, 2, 2),
    };
    let levels = h.levels.max(1);
    let floors: Vec<i32> = (0..levels)
        .map(|k| (f64::from(k * ev) / f64::from(levels)).round() as i32)
        .collect();

    for &c in cells {
        let (x, z) = c;
        let top = top_of(c);
        set(g, x, top, z, tile(c));
        if !is_wall(c) {
            set(g, x, 0, z, b(FLOOR));
            set(g, x, top - 1, z, b(BRICK));
            continue;
        }
        let (dist, t) = nearest_edge(&es, centre(c));
        let outside = N4.iter().any(|d| {
            let q = (x + d.0, z + d.1);
            !cells.contains(&q) && !near.contains(&q)
        });
        let m = (t + 0.5).rem_euclid(per);
        let bay = m >= bay0 && m < bay1 && dist < 1.2;
        set(g, x, -1, z, b(h.wall));
        for y in 0..top {
            let floor = floors.iter().rposition(|&f| f <= y).unwrap_or(0);
            let above = y - floors[floor];
            let blk = if y <= 1 {
                PLINTH
            } else if above == 0 {
                TRIM
            } else if outside && bay && y <= ev - 2 && (win_lo..win_lo + win_h).contains(&above) {
                GLASS
            } else {
                h.wall
            };
            set(g, x, y, z, b(blk));
        }
    }

    // The eave and the verge, one block out where no house is built against the wall.
    let rim: BTreeSet<Cell> = shell
        .iter()
        .flat_map(|c| N4.map(|d| (c.0 + d.0, c.1 + d.1)))
        .filter(|q| !cells.contains(q) && !near.contains(q))
        .collect();
    for c in rim {
        let s = depth(c);
        if h.roof == Roof::Gable && s > 0.0 && s < smax {
            set(g, c.0, top_of(c), c.1, tile(c));
        } else {
            set(g, c.0, ev, c.1, Part::Slab(BRICK_SLAB, true));
        }
    }
}

/// Outlines of the generated houses built against these three: no window and no eave on that side.
const NEAR: &[&[(f64, f64)]] = &[
    // way 59734074, beside the town hall
    &[
        (-120.5, -6.7),
        (-120.7, -10.0),
        (-107.7, -29.3),
        (-103.5, -30.1),
        (-89.0, -25.6),
        (-93.3, -15.0),
        (-98.8, -17.0),
        (-102.9, -10.8),
        (-96.3, -7.7),
        (-101.1, 3.9),
        (-117.9, -5.3),
        (-120.5, -6.7),
    ],
    // way 1426472700, at the foot of the church
    &[
        (-49.5, -4.6),
        (-45.4, 1.2),
        (-43.3, -0.2),
        (-39.9, -2.7),
        (-44.1, -8.5),
        (-47.3, -6.2),
        (-49.5, -4.6),
    ],
    // way 439886232, the parish house
    &[
        (-25.2, -54.3),
        (1.3, -72.7),
        (3.4, -69.9),
        (14.6, -54.5),
        (18.6, -57.4),
        (22.8, -52.3),
        (30.4, -42.0),
        (2.7, -22.4),
        (-11.5, -42.4),
        (-14.7, -40.2),
        (-25.2, -54.3),
    ],
    // way 436688932, Casa Albastra
    &[
        (-99.7, 105.4),
        (-100.6, 104.7),
        (-114.5, 93.6),
        (-67.9, 49.6),
        (-55.8, 63.9),
        (-57.6, 65.4),
        (-99.7, 105.4),
    ],
    // way 437426774, Casa Mövert
    &[
        (-91.0, 22.6),
        (-104.2, 14.2),
        (-110.0, 21.1),
        (-117.6, 30.4),
        (-124.0, 38.2),
        (-127.1, 41.9),
        (-129.3, 44.7),
        (-133.9, 50.2),
        (-137.5, 54.6),
        (-142.8, 61.1),
        (-135.6, 69.1),
        (-91.0, 22.6),
    ],
];

static COURT: [(f64, f64); 5] = [
    (-101.1, 44.5),
    (-90.7, 55.5),
    (-113.8, 79.7),
    (-124.0, 69.5),
    (-101.1, 44.5),
];

static HOUSES: &[House] = &[
    House {
        // way 40124717 (Primăria Municipiului Sibiu)
        pts: &[
            (-89.0, -25.6),
            (-93.3, -15.0),
            (-96.3, -7.7),
            (-101.1, 3.9),
            (-100.0, 4.4),
            (-73.0, 17.9),
            (-55.0, 17.8),
            (-52.2, 16.8),
            (-49.6, 15.1),
            (-47.8, 13.2),
            (-46.6, 11.0),
            (-46.1, 8.5),
            (-46.2, 6.6),
            (-47.4, 2.9),
            (-61.8, -17.3),
            (-64.3, -18.6),
            (-89.0, -25.6),
        ],
        holes: &[],
        levels: 2,
        wall: WHITE_TERRACOTTA,
        eave: 12,
        roof: Roof::LowHip,
        fe: 4,
    },
    House {
        // way 40253668 (Biserica Romano Catolică "Sfânta Treime")
        pts: &[
            (-39.9, -2.7),
            (-34.9, 4.3),
            (2.7, -22.4),
            (-11.5, -42.4),
            (-14.7, -40.2),
            (-49.2, -15.7),
            (-44.1, -8.5),
            (-39.9, -2.7),
        ],
        holes: &[],
        levels: 1,
        wall: CUT_SANDSTONE,
        eave: 12,
        roof: Roof::Gable,
        fe: 1,
    },
    House {
        // way 440974340 (Palatul Brukenthal)
        pts: &[
            (-138.5, 72.3),
            (-131.2, 78.8),
            (-120.2, 88.6),
            (-114.5, 93.6),
            (-67.9, 49.6),
            (-65.9, 47.7),
            (-89.8, 21.4),
            (-91.0, 22.6),
            (-138.5, 72.3),
        ],
        holes: &[&COURT],
        levels: 3,
        wall: CUT_SANDSTONE,
        eave: 15,
        roof: Roof::Hip,
        fe: 5,
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn height_reach_and_size() {
        let g = model();
        let top = g.cells.keys().map(|k| k.1).max().unwrap();
        assert_eq!(top + 1 - GROUND_Y, HEIGHT);
        assert!(g.cells.len() < 800_000);
        let far = g
            .cells
            .keys()
            .map(|k| (f64::from(k.0) - ANCHOR_X).hypot(f64::from(k.2) - ANCHOR_Z))
            .fold(0.0, f64::max);
        assert!(far <= f64::from(REACH_M), "reach {far}");
    }
}
