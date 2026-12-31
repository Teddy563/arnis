//! What stands where, seen from above: the same plan the world is built from, one cell at
//! a time, for the live map. No I/O, and nothing but `infinite_city_plan` and its sister
//! files, so it builds as wasm. Each thread keeps the city blocks it has drawn.

use crate::infinite_city_air as air;
use crate::infinite_city_column::{Column, Mat};
use crate::infinite_city_glitch as glitch;
use crate::infinite_city_plan::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// What a cell is.
pub mod kind {
    pub const STREET: u8 = 0;
    pub const AVENUE: u8 = 1;
    pub const LANE: u8 = 2;
    pub const PAVEMENT: u8 = 3;
    pub const YARD: u8 = 4;
    pub const PARK: u8 = 5;
    pub const WATER: u8 = 6;
    /// A house with a flat (or low) roof.
    pub const BUILDING: u8 = 7;
    /// A block of endless rooms.
    pub const ROOMS: u8 = 8;
    pub const WAREHOUSE: u8 = 9;
    pub const TOWER: u8 = 10;
    /// An overpass deck.
    pub const DECK: u8 = 11;
    /// A footbridge, covered walkway or canal bridge.
    pub const BRIDGE: u8 = 12;
    pub const STAIRS: u8 = 13;
    /// Part of a glitch district, or one of the small wrong things.
    pub const GLITCH: u8 = 14;
    // The open sections of Arnis Infinite.
    pub const FOREST: u8 = 15;
    pub const MEADOW: u8 = 16;
    /// A park or forest path.
    pub const PATH: u8 = 17;
    /// A swimming pool.
    pub const POOL: u8 = 18;
    pub const RIVER: u8 = 19;
    pub const LAKE: u8 = 20;
    /// Farmland and allotments.
    pub const FIELD: u8 = 21;
    /// A rail yard's tracks.
    pub const RAIL: u8 = 22;
    /// A sports ground or playground.
    pub const SPORT: u8 = 23;
    /// A car park.
    pub const PARKING: u8 = 24;
}

/// A tree, on the cell of its trunk: `part` 1 and about this high.
const TREE_HEIGHT: u8 = 7;

/// A house of this many floors counts as a tower.
const TOWER_FLOORS: i64 = 16;

/// One cell as seen from above.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MapCell {
    /// One of [`kind`].
    pub kind: u8,
    /// Blocks above the street of the highest thing on the cell; 0 is the ground.
    pub height: u8,
    /// Detail for colouring: a house's style (0 old brick, 1 plaster, 2 concrete, 3 glass
    /// and dark stone, 4 sheds), 1 for the edge (railing, parapet) of a deck or bridge.
    pub part: u8,
    /// 0, or the wrong thing here: `glitch::Glitch` as 1..=9, the older anomalies 20..=26.
    pub glitch: u8,
}

const fn cell(kind: u8, height: u8, part: u8) -> MapCell {
    MapCell {
        kind,
        height,
        part,
        glitch: 0,
    }
}

/// The height of a house of `floors` floors, to the top of its flat roof.
pub fn house_height(floors: i64) -> u8 {
    (floors * 4 + 1).clamp(0, 255) as u8
}

/// Whether `x, z` lies in the outline: its edges and everything inside them.
pub fn in_outline(outline: &[Point], x: i64, z: i64) -> bool {
    let mut inside = false;
    for (n, &a) in outline.iter().enumerate() {
        let b = outline[(n + 1) % outline.len()];
        // on the edge, as a drawn line would be
        let (dx, dz) = (b.0 - a.0, b.1 - a.1);
        let long = dx.abs().max(dz.abs()).max(1);
        if x >= a.0.min(b.0)
            && x <= a.0.max(b.0)
            && z >= a.1.min(b.1)
            && z <= a.1.max(b.1)
            && ((x - a.0) * dz - (z - a.1) * dx).abs() * 2 <= long
        {
            return true;
        }
        if (a.1 > z) != (b.1 > z) && ((x - a.0) * dz < (z - a.1) * dx) == (dz > 0) {
            inside = !inside;
        }
    }
    inside
}

/// Distance from `x, z` to the line piece `a`..`b`.
fn off_line(a: Point, b: Point, x: i64, z: i64) -> f64 {
    let (dx, dz) = ((b.0 - a.0) as f64, (b.1 - a.1) as f64);
    let (px, pz) = ((x - a.0) as f64, (z - a.1) as f64);
    let t = ((px * dx + pz * dz) / (dx * dx + dz * dz).max(1.0)).clamp(0.0, 1.0);
    (px - t * dx).hypot(pz - t * dz)
}

/// The inside of one city block, drawn once.
struct Drawn {
    x0: i64,
    z0: i64,
    w: i64,
    h: i64,
    cells: Vec<MapCell>,
}

impl Drawn {
    fn at(&self, x: i64, z: i64) -> Option<MapCell> {
        let (u, v) = (x - self.x0, z - self.z0);
        (u >= 0 && v >= 0 && u < self.w && v < self.h)
            .then(|| self.cells[(v * self.w + u) as usize])
    }

    fn paint(
        &mut self,
        [x0, z0, x1, z1]: [i64; 4],
        mut what: impl FnMut(i64, i64) -> Option<MapCell>,
    ) {
        for z in z0.max(self.z0)..=z1.min(self.z0 + self.h - 1) {
            for x in x0.max(self.x0)..=x1.min(self.x0 + self.w - 1) {
                if let Some(c) = what(x, z) {
                    self.cells[((z - self.z0) * self.w + x - self.x0) as usize] = c;
                }
            }
        }
    }
}

fn bounds(points: &[Point]) -> [i64; 4] {
    points
        .iter()
        .fold([i64::MAX, i64::MAX, i64::MIN, i64::MIN], |b, p| {
            [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]
        })
}

fn draw(seed: u64, level: Anomalies, b: &Block) -> Drawn {
    let (w, h) = ((b.x1 - b.x0 + 1).max(0), (b.z1 - b.z0 + 1).max(0));
    let mut d = Drawn {
        x0: b.x0,
        z0: b.z0,
        w,
        h,
        cells: vec![cell(kind::PAVEMENT, 0, 0); (w * h) as usize],
    };
    if b.kind == Kind::Rooms && glitch::district_of(seed, level, b.i, b.j).is_none() {
        if let Some(rooms) = rooms_area(seed, b) {
            let [x0, z0, x1, z1, _floors] = rooms;
            let mut col = Column::default();
            d.paint([x0, z0, x1, z1], |x, z| {
                Some(air::rooftop(seed, rooms, x, z, &mut col))
            });
        }
    }
    if glitch::district_of(seed, level, b.i, b.j).is_some() {
        return d;
    }
    let plan = plan(seed, b);
    let site = crate::infinite_city_family::site(seed, level, b.i, b.j);
    let taken = |points: &[Point]| {
        let [x0, _, x1, _] = bounds(points);
        site.as_ref()
            .is_some_and(|s| crate::infinite_city_family::takes(s, x0, x1))
    };
    for (points, tags) in plan.lines.iter().filter(|l| !taken(&l.0)) {
        if tags.iter().any(|t| t.0 == "highway") {
            for p in points.windows(2) {
                let r = bounds(p);
                d.paint([r[0] - 1, r[1] - 1, r[2] + 1, r[3] + 1], |x, z| {
                    (off_line(p[0], p[1], x, z) <= 1.0).then_some(cell(kind::LANE, 0, 0))
                });
            }
        }
    }
    for yard in &plan.yards {
        d.paint(yard.rect, |_, _| Some(cell(kind::YARD, 0, 0)));
        if let Some(pool) = yard_pool(seed, yard) {
            d.paint(pool, |_, _| Some(cell(kind::POOL, 0, 0)));
        }
    }
    let style = style_number(seed, b) as u8;
    for lot in plan.lots.iter().filter(|l| !taken(&l.outline)) {
        let tag = |key: &str| lot.tags.iter().find(|t| t.0 == key).map(|t| t.1.as_str());
        let floors: i64 = tag("building:levels")
            .and_then(|v| v.parse().ok())
            .unwrap_or(2);
        let k = if tag("building") == Some("warehouse") {
            kind::WAREHOUSE
        } else if floors >= TOWER_FLOORS {
            kind::TOWER
        } else {
            kind::BUILDING
        };
        let at = cell(k, house_height(floors), style);
        d.paint(bounds(&lot.outline), |x, z| {
            in_outline(&lot.outline, x, z).then_some(at)
        });
    }
    let mut trees = Vec::new();
    if b.kind == Kind::Square && plan.yards.len() == 1 {
        trees.extend(square_trees(b));
    } else {
        for green in green_yards(seed, level, b, &plan) {
            d.paint(green.rect, |_, _| Some(cell(kind::PARK, 0, 0)));
            if let Some(pool) = plan
                .yards
                .iter()
                .find(|y| y.rect == green.rect)
                .and_then(|y| yard_pool(seed, y))
            {
                d.paint(pool, |_, _| Some(cell(kind::POOL, 0, 0)));
            }
            trees.extend(green.trees.into_iter().filter(|t| {
                !plan
                    .yards
                    .iter()
                    .filter_map(|y| yard_pool(seed, y))
                    .any(|p| t.0 >= p[0] && t.0 <= p[2] && t.1 >= p[1] && t.1 <= p[3])
            }));
        }
    }
    for (x, z) in trees {
        d.paint([x, z, x, z], |_, _| Some(cell(kind::PARK, TREE_HEIGHT, 1)));
    }
    if let Some((what, x, z)) = odd_of(seed, level, b.i, b.j) {
        let half = if what == Odd::HangingTower { 13 } else { 5 };
        let at = if what == Odd::HangingTower {
            (z - 12, 65)
        } else {
            (z, 1)
        };
        d.paint([x - half, at.0 - half, x + half, at.0 + half], |_, _| {
            Some(MapCell {
                glitch: 20 + what as u8,
                ..cell(kind::GLITCH, at.1, 0)
            })
        });
    }
    d
}

/// The rooms of a block seen from above: its outer walls and its floors.
pub fn rooms_area(seed: u64, b: &Block) -> Option<[i64; 5]> {
    const DEPTH: i64 = 6;
    let (a, z) = (b.x0 + 2, b.x1 - 2);
    let k0 = (b.z0 + 2 + DEPTH - 1).div_euclid(DEPTH);
    let k1 = (b.z1 - 2).div_euclid(DEPTH) - 1;
    if k1 < k0 || (z - a) / 5 < 3 {
        return None;
    }
    let floors = 2 + Rng::new(seed, 50, b.i, b.j).range(0, 2);
    Some([a, k0 * DEPTH, z, (k1 + 1) * DEPTH, floors])
}

/// Blocks drawn on this thread, by seed, setting and block number.
type Cache = HashMap<(u64, Anomalies, i64, i64), Option<(Block, Rc<Drawn>)>>;

thread_local! {
    static DRAWN: RefCell<Cache> = RefCell::default();
    static COLUMN: RefCell<Column> = RefCell::default();
}

fn drawn(seed: u64, level: Anomalies, i: i64, j: i64) -> Option<(Block, Rc<Drawn>)> {
    DRAWN.with(|c| {
        let mut c = c.borrow_mut();
        // a browser must not keep a whole journey
        if c.len() > 4096 {
            c.clear();
        }
        c.entry((seed ^ u64::from(city_share()) << 48, level, i, j))
            .or_insert_with(|| block(seed, i, j).map(|b| (b, Rc::new(draw(seed, level, &b)))))
            .clone()
    })
}

/// The strip between two avenues that `x, z` lies in.
fn strip_of(seed: u64, x: i64, z: i64) -> i64 {
    let mut i = x.div_euclid(AVENUE);
    while x < avenue_x(seed, i, z) {
        i -= 1;
    }
    while x >= avenue_x(seed, i + 1, z) {
        i += 1;
    }
    i
}

/// The ground and houses of a cell, without what runs above the city.
pub fn ground(seed: u64, level: Anomalies, x: i64, z: i64) -> MapCell {
    let i = strip_of(seed, x, z);
    let mut j = z.div_euclid(CROSS) - 1;
    while z >= cross_z(seed, i, j + 1) {
        j += 1;
    }
    while z < cross_z(seed, i, j) {
        j -= 1;
    }
    // houses across a street stand over it
    for c in [j, j + 1] {
        if let Some(([x0, z0, x1, z1], floors, _, _)) = street_house(seed, level, i, c) {
            if x >= x0 && x <= x1 && z >= z0 && z <= z1 {
                return cell(kind::BUILDING, house_height(floors), 1);
            }
        }
    }
    let row = if no_street(seed, i, j) { j - 1 } else { j };
    let inside = drawn(seed, level, i, row).and_then(|(_, d)| d.at(x, z));
    if let Some(c) = inside {
        if c.height > 0 || c.glitch > 0 {
            return c;
        }
    }
    // the roads
    for a in [i, i + 1] {
        let half = if avenue_half(seed, a) > 4 { 4 } else { 2 };
        if (x - avenue_x(seed, a, z)).abs() <= half {
            return cell(kind::AVENUE, 0, 0);
        }
    }
    if diagonal(seed, x, z).0.abs() <= 4.5 {
        return cell(kind::AVENUE, 0, 0);
    }
    for c in [j, j + 1] {
        if (z - cross_z(seed, i, c)).abs() <= 2 && cross_street(seed, i, c) {
            return cell(kind::STREET, 0, 0);
        }
    }
    inside.unwrap_or(cell(kind::PAVEMENT, 0, 0))
}

/// Everything that stands above (or in) the ground at a cell: the blocks into `col`, and
/// the cell as seen from above.
pub fn above(seed: u64, level: Anomalies, x: i64, z: i64, col: &mut Column) -> MapCell {
    let below = ground(seed, level, x, z);
    let i = strip_of(seed, x, z);
    let j = row_of(seed, i, z);
    // walkways first: an overpass's ramp cuts its own headroom through them
    if let Some((g, b)) = glitch::at(seed, level, x, z, 0) {
        glitch::build(seed, g, &b, x, z, col);
        let high = col
            .ops
            .iter()
            .filter(|o| o.mat != Mat::Air)
            .map(|o| o.y1)
            .max();
        if let Some(y) = high {
            return MapCell {
                kind: kind::GLITCH,
                height: y.clamp(0, 255) as u8,
                part: 0,
                glitch: g as u8,
            };
        }
    }
    // a family block holds no plain houses; what stands there is built here
    let mut family_cell = None;
    if let Some(s) = crate::infinite_city_family::at(seed, level, x, z, i, j) {
        let from = col.ops.len();
        crate::infinite_city_family::build(seed, &s, x, z, col);
        let high = col.ops[from..]
            .iter()
            .filter(|o| o.mat != Mat::Air)
            .map(|o| o.y1)
            .max()
            .unwrap_or(0);
        let k = if high > 2 { kind::BUILDING } else { kind::YARD };
        family_cell = Some(MapCell {
            kind: k,
            height: high.clamp(0, 255) as u8,
            part: s.family as u8,
            glitch: 0,
        });
    }
    // open land and rivers replace what the city would have had on the ground
    let below = crate::infinite_city_land::land(seed, x, z, below, col).unwrap_or(below);
    // the canal first: it digs, the rest is built over it
    let below = crate::infinite_city_land::canal(seed, x, z, below, col).unwrap_or(below);
    let walk = air::walks(seed, level, i, j, x, z, col);
    let deck = air::overpass(seed, level, x, z, below, col);
    let mut top = family_cell.unwrap_or(below);
    if let Some(w) = walk {
        if w.height >= top.height {
            top = w;
        }
    }
    if let Some(d) = deck {
        // a house no taller than the opening is cut away down to the deck
        if d.height + 6 >= top.height {
            top = d;
        }
    }
    top
}

/// The row of cross streets of strip `i` that `z` lies in.
fn row_of(seed: u64, i: i64, z: i64) -> i64 {
    let mut j = z.div_euclid(CROSS) - 1;
    while z >= cross_z(seed, i, j + 1) {
        j += 1;
    }
    while z < cross_z(seed, i, j) {
        j -= 1;
    }
    j
}

/// The cell at `x, z` of the city of `seed` with the wrong things set to `level`.
#[cfg(test)]
pub fn map_cell_at(seed: u64, level: Anomalies, x: i64, z: i64) -> MapCell {
    COLUMN.with(|c| {
        let mut col = c.borrow_mut();
        col.ops.clear();
        above(seed, level, x, z, &mut col)
    })
}

/// The cell at `x, z` with the usual settings.
#[cfg(test)]
pub fn map_cell(seed: i64, x: i32, z: i32) -> MapCell {
    map_cell_at(seed as u64, Anomalies::Normal, i64::from(x), i64::from(z))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_map_shows_the_city_and_is_the_same_from_any_order() {
        let area = |from: i32| -> Vec<MapCell> {
            (0..512 * 512)
                .map(|n| {
                    let n = if from == 0 { n } else { 512 * 512 - 1 - n };
                    (n, map_cell(7, n % 512 - 256, n / 512 - 256))
                })
                .collect::<std::collections::BTreeMap<_, _>>()
                .into_values()
                .collect()
        };
        let a = area(0);
        assert_eq!(a, area(1));
        for k in [kind::STREET, kind::AVENUE, kind::PAVEMENT, kind::BUILDING] {
            assert!(a.iter().filter(|c| c.kind == k).count() > 500, "kind {k}");
        }
    }
    /// For the comparison with a generated world: `CITY_MAP=file,seed,x0,z0,x1,z1` writes
    /// kind, height, part, glitch per cell, rows along x.
    #[test]
    #[ignore]
    fn dump() {
        let Ok(spec) = std::env::var("CITY_MAP") else {
            return;
        };
        let v: Vec<&str> = spec.split(',').collect();
        let n: Vec<i32> = v[1..].iter().map(|p| p.parse().unwrap()).collect();
        let mut out = Vec::new();
        for z in n[2]..=n[4] {
            for x in n[1]..=n[3] {
                let c = map_cell(i64::from(n[0]), x, z);
                out.extend([c.kind, c.height, c.part, c.glitch]);
            }
        }
        std::fs::write(v[0], out).unwrap();
    }

    /// Everything built above the streets can be walked to from them: half blocks and
    /// stairs, two high clear.
    #[test]
    fn walkways_and_decks_are_reached_from_the_street() {
        use std::collections::{HashMap, HashSet};
        const A: i64 = 560;
        for seed in [7u64, 11] {
            let mut solid: HashMap<(i64, i32, i64), Mat> = HashMap::new();
            let mut col = Column::default();
            for x in -A..A {
                for z in -A..A {
                    col.ops.clear();
                    above(seed, Anomalies::Normal, x, z, &mut col);
                    for op in &col.ops {
                        for y in op.y0..=op.y1 {
                            if op.solid_only && !solid.contains_key(&(x, y, z)) {
                                continue;
                            }
                            if op.mat == Mat::Air {
                                solid.remove(&(x, y, z));
                            } else {
                                solid.insert((x, y, z), op.mat);
                            }
                        }
                    }
                }
            }
            // where one can stand, as (cell, feet in half blocks)
            let block = |x, y, z| solid.get(&(x, y, z)).copied();
            let floor = |m: Mat| {
                !matches!(
                    m,
                    Mat::Lantern
                        | Mat::HangingLantern
                        | Mat::Fence
                        | Mat::Railing
                        | Mat::FenceX
                        | Mat::FenceZ
                        | Mat::BarsX
                        | Mat::BarsZ
                        | Mat::RailX
                        | Mat::RailZ
                )
            };
            let stands = |x: i64, h: i32, z: i64| -> bool {
                let y = h.div_euclid(2);
                let under = if h % 2 != 0 {
                    block(x, y, z) == Some(Mat::Slab)
                } else {
                    y == 1 || block(x, y - 1, z).is_some_and(|m| floor(m) && m != Mat::Slab)
                };
                let head = |k| block(x, k, z).is_none_or(|m| m == Mat::Lantern && k > y + 1);
                let free = if h % 2 != 0 {
                    head(y + 1) && head(y + 2)
                } else {
                    head(y) && head(y + 1)
                };
                under && free
            };
            let mut seen: HashSet<(i64, i32, i64)> = HashSet::new();
            let mut todo: Vec<(i64, i32, i64)> = Vec::new();
            for x in -A..A {
                for z in -A..A {
                    if stands(x, 2, z) {
                        seen.insert((x, 2, z));
                        todo.push((x, 2, z));
                    }
                }
            }
            while let Some((x, h, z)) = todo.pop() {
                for (nx, nz) in [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)] {
                    if !(-A..A).contains(&nx) || !(-A..A).contains(&nz) {
                        continue;
                    }
                    for nh in h - 2..=h + 2 {
                        // a whole block up or down only by stairs
                        let y = nh.max(h).div_euclid(2) - 1;
                        let stair = |x: i64, z: i64| {
                            matches!(
                                block(x, y, z),
                                Some(Mat::StairE | Mat::StairW | Mat::StairS | Mat::StairN)
                            )
                        };
                        if (nh - h).abs() > 1 && !stair(x, z) && !stair(nx, nz) {
                            continue;
                        }
                        if stands(nx, nh, nz) && seen.insert((nx, nh, nz)) {
                            todo.push((nx, nh, nz));
                        }
                    }
                }
            }
            // every floor of the walkways and every deck
            let (mut all, mut reached) = ([0u32; 2], [0u32; 2]);
            for (&(x, y, z), &m) in &solid {
                let which = match m {
                    Mat::Planks | Mat::WalkStone | Mat::WalkConcrete => 0,
                    Mat::Road | Mat::RoadLine => 1,
                    _ => continue,
                };
                // the floors of a family house are not walkways
                let i = strip_of(seed, x, z);
                let family = crate::infinite_city_family::at(
                    seed,
                    Anomalies::Normal,
                    x,
                    z,
                    i,
                    row_of(seed, i, z),
                )
                .is_some();
                if family || x.abs() > A - 80 || z.abs() > A - 80 || !stands(x, 2 * (y + 1), z) {
                    continue;
                }
                all[which] += 1;
                reached[which] += u32::from(seen.contains(&(x, 2 * (y + 1), z)));
            }
            println!(
                "seed {seed}: walkway floor reached {}/{}, deck {}/{}",
                reached[0], all[0], reached[1], all[1]
            );
            assert!(all[0] > 1000 && all[1] > 1000);
            assert!(reached[0] * 10 >= all[0] * 9, "walkways");
            assert!(reached[1] * 10 >= all[1] * 6, "decks");
        }
    }
}

#[cfg(test)]
mod speed {
    use super::*;

    /// `cargo test ... map_speed -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn map_speed() {
        for (n, (x0, z0)) in [(0, 0), (2000, -1500)].into_iter().enumerate() {
            let t = std::time::Instant::now();
            let mut sum = 0u64;
            for x in x0..x0 + 280 {
                for z in z0..z0 + 280 {
                    sum += u64::from(map_cell_at(7, Anomalies::Normal, x, z).height);
                }
            }
            println!("tile {n}: {:?} ({sum})", t.elapsed());
            let time = |name: &str, f: &mut dyn FnMut(i64, i64, &mut Column)| {
                let t = std::time::Instant::now();
                let mut col = Column::default();
                for x in x0..x0 + 280 {
                    for z in z0..z0 + 280 {
                        col.ops.clear();
                        f(x, z, &mut col);
                    }
                }
                println!("tile {n}  {name}: {:?}", t.elapsed());
            };
            let l = Anomalies::Normal;
            let g = MapCell {
                kind: 0,
                height: 0,
                part: 0,
                glitch: 0,
            };
            time("ground", &mut |x, z, _| {
                std::hint::black_box(ground(7, l, x, z));
            });
            time("glitch", &mut |x, z, _| {
                std::hint::black_box(glitch::at(7, l, x, z, 0).is_some());
            });
            time("family", &mut |x, z, _| {
                let i = strip_of(7, x, z);
                std::hint::black_box(
                    crate::infinite_city_family::at(7, l, x, z, i, row_of(7, i, z)).is_some(),
                );
            });
            time("land", &mut |x, z, c| {
                std::hint::black_box(crate::infinite_city_land::land(7, x, z, g, c));
            });
            time("canal", &mut |x, z, c| {
                std::hint::black_box(crate::infinite_city_land::canal(7, x, z, g, c));
            });
            time("walks", &mut |x, z, c| {
                let i = strip_of(7, x, z);
                std::hint::black_box(air::walks(7, l, i, row_of(7, i, z), x, z, c));
            });
            time("deck", &mut |x, z, c| {
                std::hint::black_box(air::overpass(7, l, x, z, g, c));
            });
        }
    }
}

/// The street net measured on the plan, as the ground of the city shows it.
#[cfg(test)]
mod streets {
    use super::*;

    /// Whether one can go along a street at `x, z`: a road is there, or something that is
    /// meant to stand in it (a wrong thing, a house one passes under or that shuts it).
    fn open(seed: u64, x: i64, z: i64) -> bool {
        let level = Anomalies::Normal;
        let below = ground(seed, level, x, z);
        let i = strip_of(seed, x, z);
        let j = row_of(seed, i, z);
        if glitch::at(seed, level, x, z, 0).is_some() {
            return true;
        }
        if [j, j + 1].iter().any(|&c| {
            street_house(seed, level, i, c).is_some_and(|([x0, z0, x1, z1], ..)| {
                (x0..=x1).contains(&x) && (z0..=z1).contains(&z)
            })
        }) {
            return true;
        }
        let mut col = Column::default();
        if let Some(s) = crate::infinite_city_family::at(seed, level, x, z, i, j) {
            crate::infinite_city_family::build(seed, &s, x, z, &mut col);
            if col
                .ops
                .iter()
                .any(|o| o.mat != Mat::Air && o.y0 <= 2 && o.y1 >= 1)
            {
                return false;
            }
        }
        let below = crate::infinite_city_land::land(seed, x, z, below, &mut col).unwrap_or(below);
        let below = crate::infinite_city_land::canal(seed, x, z, below, &mut col).unwrap_or(below);
        matches!(below.kind, kind::STREET | kind::AVENUE | kind::BRIDGE)
    }

    fn why(seed: u64, x: i64, z: i64) -> &'static str {
        if canal_off(seed, x, z).abs() <= CANAL_HALF + QUAY {
            "canal"
        } else if river_off(seed, x, z).abs() <= RIVER_HALF + 5 {
            "river"
        } else if open_land(seed, x, z) {
            "open land"
        } else {
            "other"
        }
    }

    fn find(p: &mut [u32], mut a: u32) -> u32 {
        while p[a as usize] != a {
            p[a as usize] = p[p[a as usize] as usize];
            a = p[a as usize];
        }
        a
    }

    #[derive(Default)]
    pub struct Net {
        pub streets: u64,
        /// Cross streets open at one end or in the middle only, by what stops them.
        pub stubs: std::collections::BTreeMap<&'static str, u64>,
        pub avenue_cuts: std::collections::BTreeMap<&'static str, u64>,
        /// Two cross streets that meet an avenue from both sides a few blocks apart.
        pub jogs: u64,
        /// Pieces of the net that reach no edge of the window.
        pub islands: u64,
        /// (open length, x, z) of the stubs, for pictures.
        pub worst: Vec<(i64, i64, i64)>,
    }

    /// The square of `size` blocks from `x0, z0`.
    #[allow(clippy::needless_range_loop)]
    pub fn measure(seed: u64, x0: i64, z0: i64, size: i64) -> Net {
        let mut net = Net::default();
        let (i0, i1) = (x0.div_euclid(AVENUE), (x0 + size).div_euclid(AVENUE));
        let (w, h) = ((i1 - i0 + 1) as usize, size as usize);
        // one node per row of each avenue
        let mut parent: Vec<u32> = (0..(w * h) as u32).collect();
        let mut there = vec![false; w * h];
        for i in i0..=i1 {
            let a = (i - i0) as usize * h;
            let mut was = false;
            for k in 0..size {
                let z = z0 + k;
                let x = avenue_x(seed, i, z);
                let now = open(seed, x, z);
                there[a + k as usize] = now;
                if now && was {
                    let (p, q) = (
                        find(&mut parent, (a + k as usize) as u32),
                        find(&mut parent, (a + k as usize - 1) as u32),
                    );
                    parent[p as usize] = q;
                }
                if !now && (was || k == 0) {
                    *net.avenue_cuts.entry(why(seed, x, z)).or_default() += 1;
                }
                was = now;
            }
        }
        for i in i0..i1 {
            for j in z0.div_euclid(CROSS) - 1..=(z0 + size).div_euclid(CROSS) + 1 {
                let z = cross_z(seed, i, j);
                if !cross_street(seed, i, j) || z < z0 || z >= z0 + size {
                    continue;
                }
                let (a, b) = (avenue_x(seed, i, z), avenue_x(seed, i + 1, z));
                let blocked: Vec<i64> = (a..=b).filter(|&x| !open(seed, x, z)).collect();
                net.streets += 1;
                if let Some(&x) = blocked.first() {
                    *net.stubs.entry(why(seed, x, z)).or_default() += 1;
                    net.worst.push((b - a + 1 - blocked.len() as i64, x, z));
                } else {
                    let row = (z - z0) as usize;
                    let (p, q) = ((i - i0) as usize * h + row, (i - i0 + 1) as usize * h + row);
                    if there[p] && there[q] {
                        let (p, q) = (find(&mut parent, p as u32), find(&mut parent, q as u32));
                        parent[p as usize] = q;
                    }
                }
                if i > i0 {
                    let near = (j - 1..=j + 1).any(|c| {
                        cross_street(seed, i - 1, c)
                            && (5..=10).contains(&(z - cross_z(seed, i - 1, c)).abs())
                    });
                    net.jogs += u64::from(near);
                }
            }
        }
        let mut edge = std::collections::HashSet::new();
        for i in 0..w {
            for k in [0, h - 1] {
                if there[i * h + k] {
                    edge.insert(find(&mut parent, (i * h + k) as u32));
                }
            }
        }
        for k in 0..h {
            for i in [0, w - 1] {
                if there[i * h + k] {
                    edge.insert(find(&mut parent, (i * h + k) as u32));
                }
            }
        }
        let mut closed = std::collections::HashSet::new();
        for n in 0..w * h {
            if there[n] {
                let root = find(&mut parent, n as u32);
                if !edge.contains(&root) {
                    closed.insert(root);
                }
            }
        }
        net.islands = closed.len() as u64;
        net
    }

    /// Every street ends on another one, avenues go on for ever, nothing is an island,
    /// and no two streets miss each other by a few blocks across an avenue.
    #[test]
    fn the_street_net_is_one_piece() {
        for seed in 1..=10 {
            let at = if seed > 8 { 1_000_000 } else { -1024 };
            let n = measure(seed, at, at, 2048);
            assert!(n.streets > 300, "seed {seed}: {}", n.streets);
            assert!(
                n.stubs.is_empty() && n.avenue_cuts.is_empty(),
                "seed {seed}: {:?} {:?}",
                n.stubs,
                n.avenue_cuts
            );
            assert_eq!((n.islands, n.jogs), (0, 0), "seed {seed}");
        }
    }

    #[test]
    #[ignore]
    fn measure_the_net() {
        let size = 8192;
        let mut all = Net::default();
        let mut worst = Vec::new();
        let runs: Vec<(u64, i64)> = (1..=20)
            .map(|s| (s, -size / 2))
            .chain((1..=4).map(|s| (s, 1_000_000)))
            .collect();
        let done: Vec<(u64, Net)> = std::thread::scope(|t| {
            let h: Vec<_> = runs
                .chunks(3)
                .map(|c| {
                    t.spawn(move || {
                        c.iter()
                            .map(|&(s, at)| (s, measure(s, at, at, size)))
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            h.into_iter().flat_map(|h| h.join().unwrap()).collect()
        });
        for (seed, n) in done {
            all.streets += n.streets;
            all.jogs += n.jogs;
            all.islands += n.islands;
            for (k, v) in n.stubs {
                *all.stubs.entry(k).or_default() += v;
            }
            for (k, v) in n.avenue_cuts {
                *all.avenue_cuts.entry(k).or_default() += v;
            }
            worst.extend(n.worst.into_iter().map(|w| (w, seed)));
        }
        let per = |v: u64| v as f64 * 1000.0 / all.streets as f64;
        println!("streets {}", all.streets);
        for (k, v) in &all.stubs {
            println!("cross streets cut ({k}): {v} = {:.1} per 1000", per(*v));
        }
        for (k, v) in &all.avenue_cuts {
            println!("avenue cuts ({k}): {v} = {:.2} per 1000", per(*v));
        }
        println!(
            "near misses across an avenue: {} = {:.1} per 1000",
            all.jogs,
            per(all.jogs)
        );
        println!("closed islands: {}", all.islands);
        // the worst: the longest roads that end in nothing
        worst.sort_by_key(|w| std::cmp::Reverse(w.0 .0));
        let mut seen = std::collections::HashSet::new();
        for ((len, x, z), seed) in worst {
            if seen.insert((seed, x.div_euclid(600), z.div_euclid(600))) && seen.len() <= 10 {
                println!("worst: seed {seed} at {x},{z}, {len} blocks open");
            }
        }
    }
}

/// Loose ends of what is not a street: lanes in blocks, paths in parks, walkways.
#[cfg(test)]
mod loose_ends {
    use super::*;
    use std::collections::{HashMap, HashSet};

    #[test]
    #[ignore]
    fn measure_loose_ends() {
        const A: i64 = 1024;
        let level = Anomalies::Normal;
        let wet = |k: u8| matches!(k, kind::WATER | kind::RIVER | kind::LAKE | kind::POOL);
        let walled = |k: u8| {
            matches!(
                k,
                kind::BUILDING | kind::TOWER | kind::WAREHOUSE | kind::ROOMS
            )
        };
        let (mut ends, mut in_wall, mut in_water) = (0u64, 0u64, 0u64);
        let (mut paths, mut wet_paths) = (0u64, 0u64);
        let (mut walk, mut drops) = (0u64, 0u64);
        for seed in 1..=10u64 {
            for i in -A / AVENUE..A / AVENUE {
                for j in -A / CROSS..A / CROSS {
                    let Some(b) = block(seed, i, j) else { continue };
                    if open_land(seed, (b.x0 + b.x1) / 2, (b.z0 + b.z1) / 2)
                        || glitch::district_of(seed, level, i, j).is_some()
                    {
                        continue;
                    }
                    let site = crate::infinite_city_family::site(seed, level, i, j);
                    for (points, tags) in &plan(seed, &b).lines {
                        let x = points.iter().map(|p| p.0);
                        let (from, to) = (x.clone().min().unwrap_or(0), x.max().unwrap_or(0));
                        if !tags.iter().any(|t| t.0 == "highway")
                            || site
                                .is_some_and(|s| crate::infinite_city_family::takes(&s, from, to))
                        {
                            continue;
                        }
                        for (end, before) in [
                            (points[0], points[1]),
                            (points[points.len() - 1], points[points.len() - 2]),
                        ] {
                            ends += 1;
                            let (dx, dz) = (end.0 - before.0, end.1 - before.1);
                            let long = dx.abs().max(dz.abs()).max(1) as f64;
                            // the first thing past the end that is not the lane itself
                            let past = (2..=4).map(|n| {
                                let at = |from: i64, by: i64| {
                                    from + (by as f64 * n as f64 / long).round() as i64
                                };
                                map_cell_at(seed, level, at(end.0, dx), at(end.1, dz)).kind
                            });
                            let past: Vec<u8> = past.collect();
                            in_wall += u64::from(walled(past[0]));
                            in_water += u64::from(past.iter().any(|&k| wet(k)) && !walled(past[0]));
                        }
                    }
                }
            }
            // park paths that meet water, and walkway edges that lead into the air
            let mut floor: HashMap<(i64, i32, i64), Mat> = HashMap::new();
            let mut cells = Vec::with_capacity((2 * A * 2 * A) as usize);
            let mut col = Column::default();
            for z in -A / 2..A / 2 {
                for x in -A / 2..A / 2 {
                    col.ops.clear();
                    let c = above(seed, level, x, z, &mut col);
                    cells.push(c.kind);
                    for op in &col.ops {
                        for y in op.y0.max(3)..=op.y1.min(13) {
                            if op.solid_only && !floor.contains_key(&(x, y, z)) {
                                continue;
                            }
                            if op.mat == Mat::Air {
                                floor.remove(&(x, y, z));
                            } else {
                                floor.insert((x, y, z), op.mat);
                            }
                        }
                    }
                }
            }
            let at = |x: i64, z: i64| cells[((z + A / 2) * A + x + A / 2) as usize];
            let mut seen = HashSet::new();
            for z in 1 - A / 2..A / 2 - 1 {
                for x in 1 - A / 2..A / 2 - 1 {
                    if at(x, z) != kind::PATH || place(seed, x, z).region == Region::Lake {
                        continue;
                    }
                    paths += 1;
                    if [(1, 0), (-1, 0), (0, 1), (0, -1)]
                        .iter()
                        .any(|d| wet(at(x + d.0, z + d.1)))
                        && seen.insert((x / 8, z / 8))
                    {
                        wet_paths += 1;
                    }
                }
            }
            for (&(x, y, z), &m) in &floor {
                if !matches!(y, 4 | 8 | 12)
                    || !matches!(
                        m,
                        Mat::Planks | Mat::WalkStone | Mat::WalkConcrete | Mat::Ledge
                    )
                    || x.abs() >= A / 2 - 1
                    || z.abs() >= A / 2 - 1
                    || floor.contains_key(&(x, y + 1, z))
                {
                    continue;
                }
                let i = strip_of(seed, x, z);
                // walkway floors only: inside blocks' rings
                if crate::infinite_city_family::at(seed, level, x, z, i, row_of(seed, i, z))
                    .is_some()
                {
                    continue;
                }
                walk += 1;
                let open = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|d| {
                    let (a, b) = (x + d.0, z + d.1);
                    // no floor, rail, step or house front beside it
                    !(y - 1..=y + 1).any(|h| floor.contains_key(&(a, h, b)))
                        && !walled(ground(seed, level, a, b).kind)
                });
                drops += u64::from(open);
            }
        }
        println!("lane ends {ends}: into a wall {in_wall}, into water {in_water}");
        println!("park path cells {paths}: places where a path meets water {wet_paths}");
        println!("walkway floor cells {walk}: with an unguarded edge {drops}");
    }
}

#[cfg(test)]
mod water_edges {
    use super::*;
    use crate::infinite_city_land::{deck, Deck};

    fn scraps(seed: u64) -> usize {
        const A: i64 = 768;
        let at = |x: i64, z: i64| ((x + A) * 2 * A + z + A) as usize;
        let mut open = vec![false; (4 * A * A) as usize];
        for x in -A..A {
            for z in -A..A {
                open[at(x, z)] = (canal_off(seed, x, z).abs() <= CANAL_HALF
                    || river_off(seed, x, z).abs() <= RIVER_HALF)
                    && deck(seed, x, z) == Deck::None;
            }
        }
        let mut scraps = 0;
        for x in -A..A {
            for z in -A..A {
                if !std::mem::take(&mut open[at(x, z)]) {
                    continue;
                }
                let (mut piece, mut whole, mut near) = (vec![(x, z)], true, false);
                let mut n = 0;
                while n < piece.len() {
                    let (x, z) = piece[n];
                    n += 1;
                    near = near
                        || (-6..=6)
                            .any(|a| (-6..=6).any(|b| deck(seed, x + a, z + b) == Deck::Road));
                    for (a, b) in [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)] {
                        if !(-A..A).contains(&a) || !(-A..A).contains(&b) {
                            whole = false;
                        } else if std::mem::take(&mut open[at(a, b)]) {
                            piece.push((a, b));
                        }
                    }
                }
                if whole && near && piece.len() < 60 {
                    if scraps < 3 {
                        println!("SCRAP seed {seed} {x} {z} cells {}", piece.len());
                    }
                    scraps += 1;
                }
            }
        }
        scraps
    }

    /// No house on a canal, a quay or a river walk, and no hole in a road bridge.
    #[test]
    #[ignore]
    fn water_stays_clear() {
        let level = Anomalies::Normal;
        let (mut wet, mut houses, mut over, mut holes) = (0u64, 0u64, 0u64, 0u64);
        for seed in 1..=20u64 {
            for x in -768..768i64 {
                for z in -768..768i64 {
                    let canal = canal_off(seed, x, z).abs();
                    let river = river_off(seed, x, z).abs();
                    if canal > CANAL_HALF + QUAY && river > RIVER_HALF + 4 {
                        continue;
                    }
                    wet += 1;
                    let k = ground(seed, level, x, z).kind;
                    if matches!(
                        k,
                        kind::BUILDING | kind::TOWER | kind::WAREHOUSE | kind::ROOMS
                    ) {
                        // houses built over a street are there on purpose
                        let i = strip_of(seed, x, z);
                        let j = (z + CROSS / 2).div_euclid(CROSS);
                        if (z - cross_z(seed, i, j)).abs() <= 2 {
                            over += 1;
                        } else {
                            if houses < 8 {
                                println!("HOUSE seed {seed} {x} {z} kind {k}");
                            }
                            houses += 1;
                        }
                    }
                    if (canal <= CANAL_HALF || river <= RIVER_HALF)
                        && deck(seed, x, z) == Deck::None
                    {
                        let around = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                            .iter()
                            .filter(|d| deck(seed, x + d.0, z + d.1) != Deck::None)
                            .count();
                        holes += u64::from(around >= 3);
                    }
                }
            }
        }
        let scraps: usize = (1..=20u64).map(scraps).sum();
        println!("pieces of open water under 60 cells beside a road: {scraps}");
        println!("water and quay cells {wet}, houses on them {houses}, over a street {over}, holes in bridges {holes}");
        assert_eq!(houses, 0);
    }
}
