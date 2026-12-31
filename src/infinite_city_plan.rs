//! What stands where in the Infinite City: a pure function of the seed and a cell. A cell is
//! the ground between two avenues and two cross streets; its district decides how it is
//! filled. Houses are never cut: a lot the diagonal avenue runs into is left out whole.

//! This file and `infinite_city_map` use nothing else of the program, so they build as wasm.

/// Mean distance of the north-south avenues and of the cross streets between them.
pub const AVENUE: i64 = 84;
pub const CROSS: i64 = 80;
/// One block row in so many is a band of rooms (about one block in six).
pub const BAND: i64 = 6;
/// The band beside the spawn.
pub const PHASE: i64 = 3;

/// The random stream of one thing: a seed, what it is, and where.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64, what: u64, i: i64, j: i64) -> Self {
        Rng(mix(mix(mix(mix(seed) ^ what) ^ i as u64) ^ j as u64))
    }
    pub fn next(&mut self) -> u64 {
        self.0 = mix(self.0);
        self.0
    }
    pub fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() % (hi - lo + 1) as u64) as i64
    }
    /// True once in `n`.
    pub fn one_in(&mut self, n: u64) -> bool {
        self.next().is_multiple_of(n)
    }
    pub fn pick<T: Copy>(&mut self, of: &[T]) -> T {
        of[(self.next() % of.len() as u64) as usize]
    }
}

/// An avenue is drawn in straight pieces this long, short enough to read as a curve.
pub const BEND: i64 = 32;
/// Distance between the diagonal avenues, and half the ground each keeps clear.
const DIAGONAL: f64 = 720.0;
const DIAGONAL_CLEAR: f64 = 9.0;
/// Size of the patches that districts are picked for.
const DISTRICT: i64 = 420;

pub mod salt {
    pub const AVENUE: u64 = 1;
    pub const BEND: u64 = 2;
    pub const CROSS: u64 = 3;
    pub const BLOCK: u64 = 4;
    pub const HEIGHT: u64 = 5;
    pub const QUARTER: u64 = 6;
    pub const STREET: u64 = 7;
    pub const DISTRICT: u64 = 8;
    pub const MERGE: u64 = 9;
    pub const DIAGONAL: u64 = 10;
    pub const CANAL: u64 = 11;
    pub const REGION: u64 = 12;
    pub const RIVER: u64 = 20;
    pub const POOL: u64 = 24;
}

/// The version of the city's rules. Raise it whenever the plan or the buildings of the same
/// seed change: a world is only continued (more regions, live mode) with the version it has.
pub const CITY_RULES: u32 = 4;

pub fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Smooth noise in 0..1 with features `wave` blocks across.
pub fn noise(seed: u64, what: u64, x: i64, z: i64, wave: i64) -> f64 {
    let (i, j) = (x.div_euclid(wave), z.div_euclid(wave));
    let ease = |t: i64| {
        let t = t as f64 / wave as f64;
        t * t * (3.0 - 2.0 * t)
    };
    let (u, v) = (ease(x.rem_euclid(wave)), ease(z.rem_euclid(wave)));
    let at = |a, b| (Rng::new(seed, what, a, b).next() % 10_000) as f64 / 10_000.0;
    let top = at(i, j) + (at(i + 1, j) - at(i, j)) * u;
    let low = at(i, j + 1) + (at(i + 1, j + 1) - at(i, j + 1)) * u;
    top + (low - top) * v
}

/// Smooth sideways drift of a street, up to `by` blocks either way.
fn drift(seed: u64, what: u64, x: i64, z: i64, wave: i64, by: f64) -> i64 {
    ((noise(seed, what, x, z, wave) - 0.5) * 2.0 * by).round() as i64
}

fn avenue_point(seed: u64, i: i64, k: i64) -> i64 {
    i * AVENUE
        + Rng::new(seed, salt::AVENUE, i, 0).range(-6, 6)
        + drift(seed, salt::BEND, i * AVENUE, k * BEND, 210, 27.0)
}

/// Answers that are asked for again and again, kept per thread: `what` says which, the
/// slot is overwritten by whatever else hashes there.
#[allow(clippy::type_complexity)]
pub struct Memo<T> {
    slots: std::cell::RefCell<Vec<Option<((u64, i64, i64), T)>>>,
}

impl<T: Copy> Memo<T> {
    pub fn new() -> Self {
        Memo {
            slots: Default::default(),
        }
    }
    pub fn get(&self, key: (u64, i64, i64), make: impl FnOnce() -> T) -> T {
        const SLOTS: usize = 1 << 13;
        let at = (key.0
            ^ (key.1 as u64).wrapping_mul(0x9E37_79B9)
            ^ (key.2 as u64).wrapping_mul(0x85EB_CA6B)) as usize
            % SLOTS;
        if let Some(Some((k, v))) = self.slots.borrow().get(at) {
            if *k == key {
                return *v;
            }
        }
        let v = make();
        let mut slots = self.slots.borrow_mut();
        slots.resize(SLOTS, None);
        slots[at] = Some((key, v));
        v
    }
}

thread_local! {
    static AVENUES: Memo<i64> = Memo::new();
    static CROSSES: Memo<i64> = Memo::new();
    static MERGED: Memo<bool> = Memo::new();
    static BLOCKS: Memo<Option<Block>> = Memo::new();
}

/// The middle of avenue `i` at row `z`: straight pieces between bend points.
pub fn avenue_x(seed: u64, i: i64, z: i64) -> i64 {
    AVENUES.with(|m| m.get((seed, i, z), || avenue_x_of(seed, i, z)))
}

fn avenue_x_of(seed: u64, i: i64, z: i64) -> i64 {
    let k = z.div_euclid(BEND);
    let (a, b) = (avenue_point(seed, i, k), avenue_point(seed, i, k + 1));
    a + ((b - a) as f64 * z.rem_euclid(BEND) as f64 / BEND as f64).round() as i64
}

/// Every strip keeps a street in one row of so many, even across open land.
const LINK: i64 = 8;

thread_local! {
    static KEPT: Memo<bool> = Memo::new();
}

/// Whether there is a road along cross street `j` of strip `i`. It is there whole, from
/// avenue to avenue, or not at all: kept where any of it runs through the city, and, so that
/// no avenue is ever cut off, one row in `LINK` of each strip (its own row, so no grid shows).
pub fn cross_street(seed: u64, i: i64, j: i64) -> bool {
    KEPT.with(|m| {
        m.get((seed ^ u64::from(city_share()) << 52, i, j), || {
            if no_street(seed, i, j) {
                return false;
            }
            let phase = Rng::new(seed, salt::CROSS + 200, i, 0).range(0, LINK - 1);
            let linked = |c: i64| c.rem_euclid(LINK) == phase;
            // the row below takes the link over where this one has no street
            if linked(j) || linked(j - 1) && no_street(seed, i, j - 1) {
                return true;
            }
            let z = cross_z(seed, i, j);
            let (a, b) = (avenue_x(seed, i, z), avenue_x(seed, i + 1, z));
            (a..=b)
                .step_by(4)
                .chain([b])
                .any(|x| !open_land(seed, x, z))
        })
    })
}

/// Half the paved width of avenue `i`: every few are wide.
pub fn avenue_half(seed: u64, i: i64) -> i64 {
    if Rng::new(seed, salt::STREET, i, 0).one_in(5) {
        6
    } else {
        4
    }
}

/// The cross street `j` of the strip between avenues `i` and `i + 1`.
pub fn cross_z(seed: u64, i: i64, j: i64) -> i64 {
    CROSSES.with(|m| m.get((seed, i, j), || cross_z_of(seed, i, j)))
}

/// Cross streets lie on rows this far apart, so two that meet an avenue from both sides are
/// one crossing or clearly two, never a few blocks past each other.
const ROW: i64 = 12;

fn cross_z_of(seed: u64, i: i64, j: i64) -> i64 {
    (cross_row(seed, i, j) + ROW / 2).div_euclid(ROW) * ROW
}

fn cross_row(seed: u64, i: i64, j: i64) -> i64 {
    j * CROSS
        + Rng::new(seed, salt::CROSS, i, j).range(-13, 13)
        + drift(seed, salt::CROSS + 100, i * AVENUE, j * CROSS, 260, 16.0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum District {
    /// Houses around a yard, with towers where the city is high.
    Perimeter,
    /// Crooked lanes and small houses; no two angles alike.
    OldTown,
    /// Long blocks in rows with gaps.
    Slabs,
    /// Towers standing on low plinths.
    Towers,
    /// Sheds, walls and yards.
    Warehouses,
    /// Terraced houses with back gardens.
    Terraces,
}

/// The district of a place: patches with wandering borders.
pub fn district(seed: u64, x: i64, z: i64) -> District {
    let wx = x + (noise(seed, salt::DISTRICT + 1, x, z, 170) * 180.0) as i64;
    let wz = z + (noise(seed, salt::DISTRICT + 2, x, z, 170) * 180.0) as i64;
    let (i, j) = (wx.div_euclid(DISTRICT), wz.div_euclid(DISTRICT));
    use District::*;
    // Neighbouring patches always differ, so a short walk passes several kinds of district.
    let turn = (mix(seed) % 6) as i64;
    let mut r = Rng::new(seed, salt::DISTRICT, i, j);
    if r.one_in(5) {
        return Perimeter;
    }
    [Perimeter, OldTown, Slabs, Towers, Warehouses, Terraces]
        [(i + 2 * j + turn).rem_euclid(6) as usize]
}

/// Whether cross street `j` of strip `i` would be left out, so two cells make one long block.
fn would_merge(seed: u64, i: i64, j: i64) -> bool {
    let x = i * AVENUE + AVENUE / 2;
    matches!(
        district(seed, x, cross_z(seed, i, j)),
        District::Slabs | District::Warehouses | District::Terraces
    ) && Rng::new(seed, salt::MERGE, i, j).one_in(2)
        && cross_z(seed, i, j + 1) - cross_z(seed, i, j - 1) <= 170
}

/// Whether cross street `j` of strip `i` is missing (never two in a row).
pub fn no_street(seed: u64, i: i64, j: i64) -> bool {
    MERGED.with(|m| {
        m.get((seed, i, j), || {
            would_merge(seed, i, j) && !would_merge(seed, i, j - 1)
        })
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Houses,
    /// One net of furnished rooms (`infinite_city_rooms`).
    Rooms,
    /// Open paving with a well.
    Square,
}

/// One city block: the inside of the streets around it, in block coordinates.
#[derive(Clone, Copy, Debug)]
pub struct Block {
    pub i: i64,
    pub j: i64,
    pub x0: i64,
    pub z0: i64,
    pub x1: i64,
    pub z1: i64,
    /// The middles of the two avenues at their furthest from the block: where its paving ends.
    pub out: (i64, i64),
    pub district: District,
    pub kind: Kind,
}

/// Block `i, j`; none where the block above runs on through it.
pub fn block(seed: u64, i: i64, j: i64) -> Option<Block> {
    BLOCKS.with(|m| m.get((seed, i, j), || block_of(seed, i, j)))
}

fn block_of(seed: u64, i: i64, j: i64) -> Option<Block> {
    if no_street(seed, i, j) {
        return None;
    }
    let end = if no_street(seed, i, j + 1) {
        j + 2
    } else {
        j + 1
    };
    let (z0, z1) = (cross_z(seed, i, j) + 4, cross_z(seed, i, end) - 4);
    // The widest the avenues come inside the block, so houses stay square and off the road.
    let mut rows = vec![z0, z1];
    rows.extend((z0.div_euclid(BEND) + 1..=z1.div_euclid(BEND)).map(|k| k * BEND));
    let span = |i| {
        let at = rows.iter().map(|&z| avenue_x(seed, i, z));
        (at.clone().min().unwrap_or(0), at.max().unwrap_or(0))
    };
    let (west, east) = (span(i), span(i + 1));
    let x0 = west.1 + avenue_half(seed, i);
    let x1 = east.0 - avenue_half(seed, i + 1);
    let band = (j..end).any(|r| r.rem_euclid(BAND) == PHASE);
    // a canal through a rooms block would take its ground floor and its doors
    let kind =
        if band && !on_canal(seed, &[(x0, z0), (x1, z1)]) && !off_city(seed, &[(x0, z0), (x1, z1)])
        {
            Kind::Rooms
        } else if end == j + 1 && Rng::new(seed, salt::BLOCK, i, j).one_in(14) {
            Kind::Square
        } else {
            Kind::Houses
        };
    Some(Block {
        i,
        j,
        x0,
        z0,
        x1,
        z1,
        out: (west.0, east.1),
        district: district(seed, (x0 + x1) / 2, (z0 + z1) / 2),
        kind,
    })
}

// ---------------------------------------------------------------- heights and looks

/// Where the city is high (towards 1) and low.
fn height_field(seed: u64, x: i64, z: i64) -> f64 {
    0.7 * noise(seed, salt::HEIGHT, x, z, 330) + 0.3 * noise(seed, salt::HEIGHT + 100, x, z, 120)
}

/// Floors of a house at `x, z`: 2 to 5 in the low quarters, up to about 60 in the cores.
pub fn floors(seed: u64, x: i64, z: i64, r: &mut Rng) -> i64 {
    let core = ((height_field(seed, x, z) - 0.5) / 0.34).clamp(0.0, 1.0);
    let wave = noise(seed, salt::HEIGHT + 200, x, z, 70);
    let base = 2.0 + 6.0 * wave * wave + 46.0 * core * core;
    let mut n = base as i64 + r.range(-1, 2) + (core * r.range(-12, 14) as f64) as i64;
    // Now and then one far too tall.
    if r.one_in(60) {
        n += r.range(26, 44);
    } else if r.one_in(20) {
        n += r.range(8, 16);
    }
    n.clamp(2, 70)
}

pub struct Style {
    pub building: &'static str,
    pub colours: &'static [&'static str],
    pub material: Option<&'static str>,
    pub year: i64,
    pub paving: &'static str,
}

pub const STYLES: [Style; 5] = [
    // old brick
    Style {
        building: "house",
        colours: &["#8e5a48", "#9b6a55", "#7c5246", "#a3836b"],
        material: Some("brick"),
        year: 1895,
        paving: "cobblestone",
    },
    // old plaster
    Style {
        building: "apartments",
        colours: &["#c8bfa8", "#b7ad98", "#a9a39a", "#c2b49c"],
        material: Some("plaster"),
        year: 1912,
        paving: "stone",
    },
    // concrete
    Style {
        building: "apartments",
        colours: &["#9a9a96", "#8b8e90", "#b0aea6", "#7f8285"],
        material: Some("concrete"),
        year: 1968,
        paving: "sett",
    },
    // glass and dark stone
    Style {
        building: "office",
        colours: &["#6d7a84", "#59646e", "#8a949b", "#4d545b"],
        material: None,
        year: 2004,
        paving: "cobblestone",
    },
    // sheds
    Style {
        building: "warehouse",
        colours: &["#6e5348", "#77797a", "#5f5a55", "#84756a"],
        material: Some("brick"),
        year: 1931,
        paving: "stone",
    },
];

fn style(seed: u64, b: &Block) -> &'static Style {
    &STYLES[style_number(seed, b)]
}

/// Which of [`STYLES`] a block is built in.
pub fn style_number(seed: u64, b: &Block) -> usize {
    let (x, z) = ((b.x0 + b.x1) / 2, (b.z0 + b.z1) / 2);
    let wx = x + (noise(seed, salt::QUARTER + 1, x, z, 110) * 90.0) as i64;
    let wz = z + (noise(seed, salt::QUARTER + 2, x, z, 110) * 90.0) as i64;
    let mut r = Rng::new(seed, salt::QUARTER, wx.div_euclid(300), wz.div_euclid(300));
    match b.district {
        District::Perimeter => r.range(0, 3) as usize,
        District::OldTown => r.range(0, 1) as usize,
        District::Slabs => 2,
        District::Towers => 3,
        District::Warehouses => 4,
        District::Terraces => r.range(0, 1) as usize,
    }
}

// ---------------------------------------------------------------- the plan of a block

pub type Point = (i64, i64);

/// One building: its outline (not closed) and the tags of its way.
pub struct Lot {
    pub outline: Vec<Point>,
    pub tags: Vec<(&'static str, String)>,
}

/// Free ground inside a block.
#[derive(Clone, Copy, Debug)]
pub struct Yard {
    pub rect: [i64; 4],
    /// A back garden: grass, not paving.
    pub garden: bool,
}

#[allow(clippy::type_complexity)]
#[derive(Default)]
pub struct Plan {
    pub lots: Vec<Lot>,
    pub yards: Vec<Yard>,
    /// Lanes, fences and walls.
    pub lines: Vec<(Vec<Point>, Vec<(&'static str, &'static str)>)>,
    pub paving: &'static str,
}

fn corners([x0, z0, x1, z1]: [i64; 4]) -> Vec<Point> {
    vec![(x0, z0), (x1, z0), (x1, z1), (x0, z1)]
}

/// How far `x, z` lies from the nearest diagonal avenue, signed, and which one that is.
pub fn diagonal(seed: u64, x: i64, z: i64) -> (f64, i64) {
    let d = (7 * x + 10 * z) as f64 / 149f64.sqrt();
    // line `n` lies 310 past its share of the ground (`diagonal_at`)
    let n = ((d - 310.0) / DIAGONAL).round() as i64;
    (d - diagonal_at(seed, n), n)
}

pub fn diagonal_at(seed: u64, n: i64) -> f64 {
    n as f64 * DIAGONAL + Rng::new(seed, salt::DIAGONAL, n, 0).range(-90, 90) as f64 + 310.0
}

/// Whether an outline (or the ground of a rectangle) reaches the diagonal avenue.
pub fn on_diagonal(seed: u64, outline: &[Point]) -> bool {
    if on_canal(seed, outline) || off_city(seed, outline) {
        return true;
    }
    let all: Vec<(f64, i64)> = outline.iter().map(|&(x, z)| diagonal(seed, x, z)).collect();
    all.iter().any(|&(d, _)| d.abs() < DIAGONAL_CLEAR)
        || all
            .iter()
            .any(|&(d, n)| n == all[0].1 && d.signum() != all[0].0.signum())
}

// ---------------------------------------------------------------- canals

/// Distance between the canals, which run east-west.
const CANALS: i64 = 640;
/// Half the water of a canal and, outside it, its quay.
pub const CANAL_HALF: i64 = 5;
pub const QUAY: i64 = 4;

/// The middle of canal `n` at `x`.
pub fn canal_z(seed: u64, n: i64, x: i64) -> i64 {
    let base = n * CANALS + 200 + Rng::new(seed, salt::CANAL, n, 0).range(-90, 90);
    base + drift(seed, salt::CANAL + 1, x, n * CANALS, 480, 55.0)
}

/// How far south of the middle of the nearest canal `x, z` lies.
pub fn canal_off(seed: u64, x: i64, z: i64) -> i64 {
    let n = (z - 200).div_euclid(CANALS);
    let (a, b) = (z - canal_z(seed, n, x), z - canal_z(seed, n + 1, x));
    if a.abs() < b.abs() {
        a
    } else {
        b
    }
}

/// Whether an outline reaches a canal or its quay.
fn on_canal(seed: u64, outline: &[Point]) -> bool {
    let xs = outline.iter().map(|p| p.0);
    let zs = outline.iter().map(|p| p.1);
    let (x0, x1) = (xs.clone().min().unwrap_or(0), xs.max().unwrap_or(0));
    let (z0, z1) = (zs.clone().min().unwrap_or(0), zs.max().unwrap_or(0));
    let wide = CANAL_HALF + QUAY;
    (x0..=x1).any(|x| {
        let mid = (z0 + z1) / 2;
        let middle = mid - canal_off(seed, x, mid);
        (z0 - wide..=z1 + wide).contains(&middle)
    })
}

/// Whether an outline reaches open land or a river.
fn off_city(seed: u64, outline: &[Point]) -> bool {
    let [x0, z0, x1, z1] = outline
        .iter()
        .fold([i64::MAX, i64::MAX, i64::MIN, i64::MIN], |b, p| {
            [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]
        });
    let steps = |a: i64, b: i64| (a..b).step_by(6).chain([b]);
    steps(x0, x1).any(|x| {
        steps(z0, z1)
            .any(|z| open_land(seed, x, z) || river_off(seed, x, z).abs() <= RIVER_HALF + 6)
    })
}

struct Maker<'a> {
    seed: u64,
    plan: Plan,
    r: Rng,
    style: &'a Style,
}

impl Maker<'_> {
    /// A building of `levels` floors; left out if the diagonal avenue runs into it.
    fn house(&mut self, outline: Vec<Point>, levels: i64, extra: &[(&'static str, &str)]) {
        if on_diagonal(self.seed, &outline) {
            return;
        }
        let s = self.style;
        // A tall house is wider than a cottage: no needles.
        let kind = if levels > 8 && s.building == "house" {
            "apartments"
        } else {
            s.building
        };
        let roof = if levels <= 4 && s.year < 1940 && s.building != "warehouse" {
            self.r.pick(&["gabled", "gabled", "hipped", "flat"])
        } else {
            "flat"
        };
        let mut tags = vec![
            ("building", kind.to_string()),
            ("building:levels", levels.to_string()),
            ("building:colour", self.r.pick(s.colours).to_string()),
            ("roof:shape", roof.to_string()),
            ("start_date", (s.year + self.r.range(-6, 6)).to_string()),
        ];
        if let Some(m) = s.material {
            tags.push(("building:material", m.to_string()));
        }
        for &(k, v) in extra {
            tags.retain(|(key, _)| *key != k);
            tags.push((k, v.to_string()));
        }
        if extra.is_empty() && s.building != "warehouse" {
            self.shape(outline, levels, tags);
        } else {
            self.plan.lots.push(Lot { outline, tags });
        }
    }

    /// The one place where the mass of a house gets its shape: a list of parts (outline,
    /// from floor, to floor). Most stay a plain box, the pattern the rest deviates from.
    fn shape(&mut self, outline: Vec<Point>, levels: i64, mut tags: Vec<(&'static str, String)>) {
        let [x0, z0, x1, z1] = outline
            .iter()
            .fold([i64::MAX, i64::MAX, i64::MIN, i64::MIN], |b, p| {
                [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]
            });
        let square = outline.len() == 4
            && outline
                .iter()
                .all(|p| (p.0 == x0 || p.0 == x1) && (p.1 == z0 || p.1 == z1));
        let roll = self.r.range(0, 99);
        let side = self.r.range(0, 3);
        if square && roll < 25 && levels >= 4 && x1 - x0 >= 8 && z1 - z0 >= 8 {
            // the top one or two storeys stand back by 3 on one side
            let low = levels - self.r.range(1, 2);
            let top = match side {
                0 => [x0 + 3, z0, x1, z1],
                1 => [x0, z0 + 3, x1, z1],
                2 => [x0, z0, x1 - 3, z1],
                _ => [x0, z0, x1, z1 - 3],
            };
            let mut upper = tags.clone();
            upper.push(("building:min_level", low.to_string()));
            for t in &mut tags {
                if t.0 == "building:levels" {
                    t.1 = low.to_string();
                } else if t.0 == "roof:shape" {
                    t.1 = "flat".to_string();
                }
            }
            self.plan.lots.push(Lot { outline, tags });
            self.plan.lots.push(Lot {
                outline: corners(top),
                tags: upper,
            });
            return;
        }
        let outline = if square && roll >= 90 && x1 - x0 >= 10 && z1 - z0 >= 10 {
            // an L: one quarter left out
            let (mx, mz) = ((x0 + x1) / 2, (z0 + z1) / 2);
            match side {
                0 => vec![(x0, z0), (x1, z0), (x1, mz), (mx, mz), (mx, z1), (x0, z1)],
                1 => vec![(x0, z0), (x1, z0), (x1, z1), (mx, z1), (mx, mz), (x0, mz)],
                2 => vec![(mx, z0), (x1, z0), (x1, z1), (x0, z1), (x0, mz), (mx, mz)],
                _ => vec![(x0, z0), (mx, z0), (mx, mz), (x1, mz), (x1, z1), (x0, z1)],
            }
        } else {
            outline
        };
        self.plan.lots.push(Lot { outline, tags });
    }

    fn tall(&mut self, rect: [i64; 4]) {
        let n = floors(
            self.seed,
            (rect[0] + rect[2]) / 2,
            (rect[1] + rect[3]) / 2,
            &mut self.r,
        );
        self.house(corners(rect), n, &[]);
    }

    fn yard(&mut self, rect: [i64; 4], garden: bool) {
        if rect[2] - rect[0] >= 4
            && rect[3] - rect[1] >= 4
            && !on_diagonal(self.seed, &corners(rect))
        {
            self.plan.yards.push(Yard { rect, garden });
        }
    }

    /// Lots of 9 to 19 blocks along `a..=b`, now and then with an alley 3 wide between two.
    fn lots(&mut self, a: i64, b: i64) -> Vec<(i64, i64)> {
        let mut out = Vec::new();
        let mut at = a;
        while b - at >= 6 {
            let mut end = at + self.r.range(8, 18);
            if b - end < 9 {
                end = b;
            }
            out.push((at, end));
            // Neighbours share their wall column; an alley leaves 3 blocks open.
            at = if self.r.one_in(5) { end + 4 } else { end };
        }
        out
    }

    fn perimeter(&mut self, [x0, z0, x1, z1]: [i64; 4]) {
        let (w, h) = (x1 - x0, z1 - z0);
        let d = self.r.range(9, 13).min(h / 2).min(w / 2);
        if h < 2 * d + 7 || w < 2 * d + 7 {
            // Too narrow for a yard: rows of houses across the shorter side.
            if w >= h {
                for (a, c) in self.lots(x0, x1) {
                    self.tall([a, z0, c, z1]);
                }
            } else {
                for (a, c) in self.lots(z0, z1) {
                    self.tall([x0, a, x1, c]);
                }
            }
            return;
        }
        for (a, c) in self.lots(x0, x1) {
            if (a == x0 || c == x1) && self.r.one_in(7) {
                let n = floors(self.seed, (a + c) / 2, z0, &mut self.r) + self.r.range(1, 3);
                self.house(corners([a, z0, c, z0 + d]), n, &[]);
            } else {
                self.tall([a, z0, c, z0 + d]);
            }
        }
        for (a, c) in self.lots(x0, x1) {
            self.tall([a, z1 - d, c, z1]);
        }
        // The sides leave a passage into the yard at one end.
        for (a, c) in self.lots(z0 + d, z1 - d - 4) {
            self.tall([x0, a, x0 + d, c]);
        }
        for (a, c) in self.lots(z0 + d + 4, z1 - d) {
            self.tall([x1 - d, a, x1, c]);
        }
        self.yard([x0 + d + 2, z0 + d + 2, x1 - d - 2, z1 - d - 2], false);
    }

    fn towers(&mut self, [x0, z0, x1, z1]: [i64; 4]) {
        let tall_z = z1 - z0 >= x1 - x0;
        let long = if tall_z { z1 - z0 } else { x1 - x0 };
        let parts = if long >= 84 { 2 } else { 1 };
        for k in 0..parts {
            let (a, b) = (long * k / parts, long * (k + 1) / parts);
            let cell = if tall_z {
                [x0, z0 + a, x1, z0 + b - 6]
            } else {
                [x0 + a, z0, x0 + b - 6, z1]
            };
            let (cx, cz) = ((cell[0] + cell[2]) / 2, (cell[1] + cell[3]) / 2);
            let half = self
                .r
                .range(18, 27)
                .min((cell[2] - cell[0]) / 2)
                .min((cell[3] - cell[1]) / 2);
            let inner = (half - 6).clamp(6, 11);
            if half < 10 {
                self.tall(cell);
                continue;
            }
            let height = if self.r.one_in(14) {
                70
            } else {
                floors(self.seed, cx, cz, &mut self.r).max(16) + self.r.range(4, 14)
            }
            .min(70);
            let plinth = [cx - half, cz - half, cx + half, cz + half];
            if on_diagonal(self.seed, &corners(plinth)) {
                continue;
            }
            self.house(corners(plinth), 2, &[("roof:shape", "flat")]);
            self.house(
                corners([cx - inner, cz - inner, cx + inner, cz + inner]),
                height,
                &[("building:min_level", "2")],
            );
            for side in [
                [cell[0], cell[1], cell[2], cz - half - 3],
                [cell[0], cz + half + 3, cell[2], cell[3]],
                [cell[0], cz - half, cx - half - 3, cz + half],
                [cx + half + 3, cz - half, cell[2], cz + half],
            ] {
                self.yard(side, false);
            }
        }
    }

    fn slabs(&mut self, [x0, z0, x1, z1]: [i64; 4]) {
        let tall_z = z1 - z0 >= x1 - x0;
        // `u` runs along the slabs, `v` across the rows.
        let (u0, u1, v0, v1) = if tall_z {
            (z0, z1, x0, x1)
        } else {
            (x0, x1, z0, z1)
        };
        let rect = |a: i64, b: i64, c: i64, d: i64| {
            if tall_z {
                [c, a, d, b]
            } else {
                [a, c, b, d]
            }
        };
        let level = floors(self.seed, (x0 + x1) / 2, (z0 + z1) / 2, &mut self.r).clamp(7, 20)
            + self.r.range(0, 4);
        let mut v = v0;
        while v + 10 <= v1 {
            let depth = 11.min(v1 - v);
            let mut u = u0;
            while u1 - u >= 14 {
                let mut end = u + self.r.range(26, 60);
                if u1 - end < 22 {
                    end = u1;
                }
                let n = level + self.r.range(-1, 1);
                self.house(corners(rect(u, end, v, v + depth)), n, &[]);
                u = end + self.r.range(8, 14);
            }
            let next = v + depth + self.r.range(14, 20);
            self.yard(rect(u0, u1, v + depth + 2, (next - 2).min(v1)), false);
            v = next;
        }
    }

    fn warehouses(&mut self, [x0, z0, x1, z1]: [i64; 4]) {
        let mut z = z0 + 2;
        while z1 - z >= 16 {
            let depth = self.r.range(18, 34).min(z1 - z - 2);
            let mut x = x0 + 2;
            while x1 - x >= 14 {
                let mut width = self.r.range(16, 30).min(x1 - x - 2);
                if x1 - (x + width) < 14 {
                    width = x1 - x - 2;
                }
                if self.r.one_in(7) {
                    self.yard([x, z, x + width, z + depth], false);
                } else {
                    let n = self.r.range(2, 4);
                    self.house(corners([x, z, x + width, z + depth]), n, &[]);
                }
                x += width + self.r.range(5, 7);
            }
            let gap = self.r.range(6, 9);
            self.yard(
                [
                    x0 + 2,
                    z + depth + 2,
                    x1 - 2,
                    (z + depth + gap - 2).min(z1 - 2),
                ],
                false,
            );
            z += depth + gap;
        }
        // A wall round the yard, open in the middle of two sides.
        let mx = (x0 + x1) / 2;
        for (zz, gap) in [(z0, 5), (z1, 7)] {
            for part in [[(x0, zz), (mx - gap, zz)], [(mx + gap, zz), (x1, zz)]] {
                if !on_diagonal(self.seed, &part) {
                    self.plan
                        .lines
                        .push((part.to_vec(), vec![("barrier", "wall")]));
                }
            }
        }
    }

    fn terraces(&mut self, [x0, z0, x1, z1]: [i64; 4]) {
        let tall_z = z1 - z0 >= x1 - x0;
        let (u0, u1, v0, v1) = if tall_z {
            (z0, z1, x0, x1)
        } else {
            (x0, x1, z0, z1)
        };
        let rect = |a: i64, b: i64, c: i64, d: i64| {
            if tall_z {
                [c, a, d, b]
            } else {
                [a, c, b, d]
            }
        };
        let depth = 9.min((v1 - v0) / 3);
        let levels = self.r.range(2, 3);
        let mut u = u0;
        while u1 - u >= 7 {
            let mut end = u + self.r.range(6, 9);
            if u1 - end < 7 {
                end = u1;
            }
            self.house(corners(rect(u, end, v0, v0 + depth)), levels, &[]);
            self.house(corners(rect(u, end, v1 - depth, v1)), levels, &[]);
            // the back gardens, fenced
            let (a, b) = (v0 + depth + 1, v1 - depth - 1);
            if b - a >= 8 {
                let mid = (a + b) / 2;
                let line = rect(end, end, a, b);
                let fence = vec![(line[0], line[1]), (line[2], line[3])];
                if !on_diagonal(self.seed, &fence) {
                    self.plan.lines.push((fence, vec![("barrier", "fence")]));
                }
                self.yard(rect(u + 1, end - 1, a, mid - 1), true);
                self.yard(rect(u + 1, end - 1, mid + 1, b), true);
            }
            u = end;
        }
    }

    /// The old town: the block is split again and again by slanted lanes, and houses ring
    /// each piece. `q` is nw, ne, se, sw.
    fn old_town(&mut self, q: [Point; 4], depth: u32) {
        let lerp = |a: Point, b: Point, t: f64| {
            (
                (a.0 as f64 + (b.0 - a.0) as f64 * t).round() as i64,
                (a.1 as f64 + (b.1 - a.1) as f64 * t).round() as i64,
            )
        };
        let [nw, ne, se, sw] = q;
        let w = (ne.0 - nw.0).min(se.0 - sw.0);
        let h = (sw.1 - nw.1).min(se.1 - ne.1);
        if depth < 3 && w.max(h) > 44 {
            let t = self.r.range(38, 62) as f64 / 100.0;
            let u = t + self.r.range(-13, 13) as f64 / 100.0;
            let (a, b, first, second) = if w >= h {
                let (a, b) = (lerp(nw, ne, t), lerp(sw, se, u));
                (
                    a,
                    b,
                    [nw, (a.0 - 3, a.1), (b.0 - 3, b.1), sw],
                    [(a.0 + 3, a.1), ne, se, (b.0 + 3, b.1)],
                )
            } else {
                let (a, b) = (lerp(nw, sw, t), lerp(ne, se, u));
                (
                    a,
                    b,
                    [nw, ne, (b.0, b.1 - 3), (a.0, a.1 - 3)],
                    [(a.0, a.1 + 3), (b.0, b.1 + 3), se, sw],
                )
            };
            if !on_diagonal(self.seed, &[a, b]) {
                self.plan.lines.push((
                    vec![a, b],
                    vec![("highway", "footway"), ("surface", "cobblestone")],
                ));
            }
            self.old_town(first, depth + 1);
            self.old_town(second, depth + 1);
            return;
        }
        // The yard wall of the houses: each corner drawn in by the depth of a house.
        let d = self.r.range(8, 10).min(w / 2).min(h / 2);
        if w < 2 * d + 6 || h < 2 * d + 6 {
            let n = self.r.range(2, 4);
            self.house(q.to_vec(), n, &[]);
            return;
        }
        let inner = [
            (nw.0 + d, nw.1 + d),
            (ne.0 - d, ne.1 + d),
            (se.0 - d, se.1 - d),
            (sw.0 + d, sw.1 - d),
        ];
        for side in 0..4 {
            let next = (side + 1) % 4;
            let (o0, o1, i0, i1) = (q[side], q[next], inner[side], inner[next]);
            let long = (o1.0 - o0.0).abs().max((o1.1 - o0.1).abs());
            let n = (long / self.r.range(10, 15)).max(1);
            for k in 0..n {
                let (a, b) = (k as f64 / n as f64, (k + 1) as f64 / n as f64);
                let levels = self.r.range(2, 5);
                let outline = vec![
                    lerp(o0, o1, a),
                    lerp(o0, o1, b),
                    lerp(i0, i1, b),
                    lerp(i0, i1, a),
                ];
                self.house(outline, levels, &[]);
            }
        }
        self.yard(
            [
                inner[0].0.max(inner[3].0) + 1,
                inner[0].1.max(inner[1].1) + 1,
                inner[1].0.min(inner[2].0) - 1,
                inner[3].1.min(inner[2].1) - 1,
            ],
            false,
        );
    }
}

/// Everything that stands in block `b`, inside its sidewalk.
pub fn plan(seed: u64, b: &Block) -> Plan {
    let style = style(seed, b);
    let mut m = Maker {
        seed,
        plan: Plan {
            paving: style.paving,
            ..Plan::default()
        },
        r: Rng::new(seed, salt::BLOCK + 100, b.i, b.j),
        style,
    };
    let inner = [b.x0 + 2, b.z0 + 2, b.x1 - 2, b.z1 - 2];
    let [x0, z0, x1, z1] = inner;
    if x1 - x0 < 10 || z1 - z0 < 10 || b.kind == Kind::Rooms {
        return m.plan;
    }
    if b.kind == Kind::Square {
        m.yard(inner, false);
        return m.plan;
    }
    match b.district {
        District::Perimeter => {
            // Where the city is high, a tower stands in a large enough yard.
            m.perimeter(inner);
            if let Some(y) = m.plan.yards.first().copied() {
                let [a, c, d, e] = y.rect;
                if height_field(seed, (x0 + x1) / 2, (z0 + z1) / 2) > 0.66
                    && d - a >= 24
                    && e - c >= 24
                {
                    m.plan.yards.clear();
                    let (cx, cz) = ((a + d) / 2, (c + e) / 2);
                    let levels = m.r.range(48, 68);
                    m.style = &STYLES[3];
                    m.house(corners([cx - 9, cz - 9, cx + 9, cz + 9]), levels, &[]);
                }
            }
        }
        District::OldTown => {
            // Corners pulled in by different amounts, so no two walls run alike.
            let mut pull = || m.r.range(0, 5);
            let q = [
                (x0 + pull(), z0 + pull()),
                (x1 - pull(), z0 + pull()),
                (x1 - pull(), z1 - pull()),
                (x0 + pull(), z1 - pull()),
            ];
            m.old_town(q, 0);
        }
        District::Slabs => m.slabs(inner),
        District::Towers => m.towers(inner),
        District::Warehouses => m.warehouses(inner),
        District::Terraces => m.terraces(inner),
    }
    open_the_lanes(&mut m.plan);
    m.plan
}

/// No lane runs into a wall: a house that stands on one, or right past its end, is left out.
fn open_the_lanes(plan: &mut Plan) {
    const PAST: i64 = 3;
    let mut walked = Vec::new();
    for (points, tags) in &plan.lines {
        if !tags.iter().any(|t| t.0 == "highway") {
            continue;
        }
        for (n, p) in points.windows(2).enumerate() {
            let (dx, dz) = (p[1].0 - p[0].0, p[1].1 - p[0].1);
            let long = dx.abs().max(dz.abs()).max(1);
            let from = if n == 0 { -PAST } else { 0 };
            let to = if n + 2 == points.len() {
                long + PAST
            } else {
                long
            };
            walked.extend((from..=to).map(|t| {
                let at = |a: i64, by: i64| a + (by as f64 * t as f64 / long as f64).round() as i64;
                (at(p[0].0, dx), at(p[0].1, dz))
            }));
        }
    }
    if !walked.is_empty() {
        plan.lots.retain(|l| {
            !walked
                .iter()
                .any(|&(x, z)| crate::infinite_city_map::in_outline(&l.outline, x, z))
        });
    }
}

/// The largest yard of a block with room for something `side` blocks square.
pub fn roomy_yard(seed: u64, b: &Block, side: i64) -> Option<[i64; 4]> {
    plan(seed, b)
        .yards
        .into_iter()
        .map(|y| y.rect)
        .filter(|[a, c, d, e]| d - a >= side && e - c >= side)
        .max_by_key(|[a, c, d, e]| ((d - a) * (e - c), *a, *c))
}

// ---------------------------------------------------------------- the older wrong things

#[cfg_attr(not(target_family = "wasm"), derive(clap::ValueEnum))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Anomalies {
    Off,
    Low,
    #[default]
    Normal,
}

impl Anomalies {
    /// One block in so many holds one.
    fn one_in(self) -> Option<u64> {
        match self {
            Anomalies::Off => None,
            Anomalies::Low => Some(48),
            Anomalies::Normal => Some(20),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Odd {
    /// A tower hanging upside down from a slab, over a square whose well water stands up.
    HangingTower,
    /// Still water standing up out of the well.
    WaterColumn,
    /// Trees without a leaf.
    BareTrees,
    /// A small sand pyramid in a pool.
    Pyramid,
    /// A furnished room with windows and no door.
    SealedRoom,
    /// A house with one floor more inside than its windows show, one window lit.
    ExtraFloor,
    /// Stairs that go on below a floor of bedrock.
    DeepStair,
}

/// The wrong thing of block `i, j`, with where it stands (ground position of its middle).
pub fn odd_of(seed: u64, level: Anomalies, i: i64, j: i64) -> Option<(Odd, i64, i64)> {
    let one_in = level.one_in()?;
    let b = block(seed, i, j)?;
    if !calm(seed, level, i, j) {
        return None;
    }
    // a quarter of the blocks may, so each of them more often
    let one_in = (one_in / 4).max(1);
    let mut r = Rng::new(seed, 40, i, j);
    let (cx, cz) = ((b.x0 + b.x1) / 2, (b.z0 + b.z1) / 2);
    match b.kind {
        // Squares are few, so they hold one far more often.
        Kind::Square if r.one_in(one_in.div_ceil(2)) => {
            let what = if hangs(seed, one_in, i, j) {
                Odd::HangingTower
            } else {
                Odd::WaterColumn
            };
            Some((what, cx, cz))
        }
        Kind::Houses if r.one_in(one_in) => {
            let [x0, z0, x1, z1] = roomy_yard(seed, &b, 13)?;
            let kind = r.pick(&[
                Odd::BareTrees,
                Odd::Pyramid,
                Odd::SealedRoom,
                Odd::ExtraFloor,
                Odd::DeepStair,
            ]);
            Some((kind, (x0 + x1) / 2, (z0 + z1) / 2))
        }
        _ => None,
    }
}

/// Whether block `i, j` may hold something strange: only every other block both ways, so at
/// least a whole block lies between two such things, and never next to a glitch district.
pub fn calm(seed: u64, level: Anomalies, i: i64, j: i64) -> bool {
    i.rem_euclid(2) == 0
        && j.rem_euclid(2) == 0
        && (i - 1..=i + 1).all(|a| {
            (j - 1..=j + 1)
                .all(|b| crate::infinite_city_glitch::district_of(seed, level, a, b).is_none())
        })
}

/// Blocks along each side of the patch that holds one hanging tower: about a kilometre.
const TOWER_PATCH: i64 = 12;

/// One tower for each patch: it hangs over one of the squares that hold something.
fn hangs(seed: u64, one_in: u64, i: i64, j: i64) -> bool {
    let (ci, cj) = (
        i.div_euclid(TOWER_PATCH) * TOWER_PATCH,
        j.div_euclid(TOWER_PATCH) * TOWER_PATCH,
    );
    (ci..ci + TOWER_PATCH)
        .flat_map(|a| (cj..cj + TOWER_PATCH).map(move |b| (a, b)))
        .filter(|&(a, b)| {
            a % 2 == 0
                && b % 2 == 0
                && block(seed, a, b).is_some_and(|x| x.kind == Kind::Square)
                && Rng::new(seed, 40, a, b).one_in(one_in.div_ceil(2))
        })
        .min_by_key(|&(a, b)| Rng::new(seed, 45, a, b).next())
        == Some((i, j))
}

/// Whether cross street `j` east of avenue `i` ends in the same house front at both ends:
/// where the two fronts stand (the x of each).
pub fn twin_fronts(seed: u64, level: Anomalies, i: i64, j: i64) -> Option<(i64, i64, i64)> {
    let one_in = level.one_in()?;
    if no_street(seed, i, j)
        || !Rng::new(seed, 41, i, j).one_in((one_in * 3 / 4).max(1))
        || !calm(seed, level, i, j)
    {
        return None;
    }
    if odd_of(seed, level, i, j).is_some() {
        return None;
    }
    let z = cross_z(seed, i, j);
    let (a, b) = (avenue_x(seed, i, z), avenue_x(seed, i + 1, z));
    // the fronts stand at the end of a street that is there, and never in water or on a quay
    let dry = |x: i64| !on_diagonal(seed, &corners([x - 2, z - 3, x + 2, z + 3]));
    (cross_street(seed, i, j) && dry(a + 9) && dry(b - 9)).then_some((a + 9, b - 9, z))
}

/// Whether avenue `i` has a tunnel under it, 2 wide and 2 high, dead straight.
pub fn tunnel_x(seed: u64, level: Anomalies, i: i64) -> Option<i64> {
    let one_in = level.one_in()?;
    Rng::new(seed, 42, i, 0)
        .one_in(one_in)
        .then_some(i * AVENUE)
}

/// The house that stands across cross street `j` east of avenue `i`, now and then: its
/// rectangle, floors, the floor it starts on and its look.
pub fn street_house(seed: u64, level: Anomalies, i: i64, j: i64) -> Option<StreetHouse> {
    thread_local! {
        static HOUSES: Memo<Option<StreetHouse>> = Memo::new();
    }
    // asked for every cell of a map, and the look at the lanes is slow
    let key = (
        seed ^ (level as u64) << 40 ^ u64::from(city_share()) << 44,
        i,
        j,
    );
    HOUSES.with(|m| m.get(key, || raise_street_house(seed, level, i, j)))
}

/// `[x0, z0, x1, z1]`, floors, the lowest floor and the colour.
type StreetHouse = ([i64; 4], i64, i64, &'static str);

/// Whether a lane of a block beside `rect` ends at it, and would run into its wall.
fn lane_ends_at(seed: u64, i: i64, j: i64, [x0, z0, x1, z1]: [i64; 4]) -> bool {
    (j - 1..=j + 1).filter_map(|j| block(seed, i, j)).any(|b| {
        plan(seed, &b)
            .lines
            .iter()
            .filter(|l| l.1.iter().any(|t| t.0 == "highway"))
            .any(|(points, _)| {
                [points[0], points[points.len() - 1]]
                    .iter()
                    .any(|&(x, z)| x >= x0 - 4 && x <= x1 + 4 && z >= z0 - 4 && z <= z1 + 4)
            })
    })
}

fn raise_street_house(seed: u64, level: Anomalies, i: i64, j: i64) -> Option<StreetHouse> {
    if !cross_street(seed, i, j) {
        return None;
    }
    let z = cross_z(seed, i, j);
    let (a, b) = (avenue_x(seed, i, z), avenue_x(seed, i + 1, z));
    let mut r = Rng::new(seed, salt::STREET + 100, i, j);
    let roll = r.range(0, 99);
    if roll >= 14 || twin_fronts(seed, level, i, j).is_some() {
        return None;
    }
    let mid = (a + b) / 2 + r.range(-8, 8);
    // As deep as the gap between the two blocks, so it closes on their walls.
    let rect = [mid - 6, z - 6, mid + 6, z + 6];
    if on_diagonal(seed, &corners(rect)) || lane_ends_at(seed, i, j, rect) {
        return None;
    }
    let levels = r.range(3, 6);
    let style = r.range(0, 2) as usize;
    let colour = r.pick(STYLES[style].colours);
    Some((rect, levels, if roll < 9 { 2 } else { 0 }, colour))
}

// ---------------------------------------------------------------- what grows

/// The four trees round the well of a square.
pub fn square_trees(b: &Block) -> [Point; 4] {
    let (cx, cz, w, h) = (
        (b.x0 + b.x1) / 2,
        (b.z0 + b.z1) / 2,
        b.x1 - b.x0,
        b.z1 - b.z0,
    );
    [(-1, -1), (1, -1), (-1, 1), (1, 1)].map(|(dx, dz)| (cx + dx * w / 4, cz + dz * h / 4))
}

/// A yard under grass, and the trees in it.
pub struct Green {
    pub rect: [i64; 4],
    pub trees: Vec<Point>,
}

/// The yards of a block that are grass: its gardens, and some larger yards gone green.
pub fn green_yards(seed: u64, level: Anomalies, b: &Block, plan: &Plan) -> Vec<Green> {
    let odd_here = odd_of(seed, level, b.i, b.j).map(|(_, x, z)| (x, z));
    let mut r = Rng::new(seed, salt::BLOCK + 200, b.i, b.j);
    let mut out = Vec::new();
    for yard in &plan.yards {
        let [x0, z0, x1, z1] = yard.rect;
        // A yard with something wrong in it is left bare for it.
        if odd_here.is_some_and(|(x, z)| x >= x0 && x <= x1 && z >= z0 && z <= z1) {
            continue;
        }
        if yard.garden {
            out.push(Green {
                rect: yard.rect,
                trees: Vec::new(),
            });
        } else if x1 - x0 >= 12 && z1 - z0 >= 12 && r.one_in(3) {
            let trees = (0..1 + (x1 - x0) * (z1 - z0) / 220)
                .map(|_| (r.range(x0 + 2, x1 - 2), r.range(z0 + 2, z1 - 2)))
                .collect();
            out.push(Green {
                rect: yard.rect,
                trees,
            });
        }
    }
    out
}

// ---------------------------------------------------------------- the large regions

/// What a part of the world is, above the level of districts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Region {
    City,
    Park,
    Lake,
    Forest,
    Baths,
    Fields,
    Rail,
    Sport,
    Mall,
}

/// Share of the world that is city, in percent (`--city-share`).
static CITY_SHARE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(60);

pub fn set_city_share(share: f64) {
    CITY_SHARE.store(
        (share.clamp(0.0, 1.0) * 100.0).round() as u32,
        std::sync::atomic::Ordering::Relaxed,
    );
}

pub fn city_share() -> u32 {
    CITY_SHARE.load(std::sync::atomic::Ordering::Relaxed)
}

/// Mean width of one district of open land or city.
const REGION: i64 = 300;

/// Where a cell lies among the regions.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub region: Region,
    /// The middle of the district.
    pub at: Point,
    /// Roughly how far it is to the nearest border with another kind.
    pub inside: i64,
}

fn middle_of(seed: u64, a: i64, c: i64) -> (Point, Rng) {
    let mut r = Rng::new(seed, salt::REGION, a, c);
    (
        (
            a * REGION + r.range(50, REGION - 50),
            c * REGION + r.range(50, REGION - 50),
        ),
        r,
    )
}

/// Whether the district `a, c` belongs to the group of `least..=most` neighbouring districts
/// that the square of `side` districts round it may hold, and what that group is. The group
/// grows step by step from one district and never leaves its square, so no other square has
/// to be asked.
#[allow(clippy::too_many_arguments)]
fn group(
    seed: u64,
    what: u64,
    a: i64,
    c: i64,
    side: i64,
    percent: i64,
    least: i64,
    most: i64,
    kinds: &[Region],
) -> Option<Region> {
    let (p, q) = (a.div_euclid(side), c.div_euclid(side));
    let mut r = Rng::new(seed, what, p, q);
    if r.range(0, 99) >= percent {
        return None;
    }
    let want = r.range(least, most) as usize;
    let mut cells = vec![(r.range(1, side - 2), r.range(1, side - 2))];
    let start = (p * side + cells[0].0, q * side + cells[0].1);
    while cells.len() < want {
        let (i, j) = cells[r.range(0, cells.len() as i64 - 1) as usize];
        let (di, dj) = r.pick(&[(1, 0), (-1, 0), (0, 1), (0, -1)]);
        let next = ((i + di).clamp(0, side - 1), (j + dj).clamp(0, side - 1));
        if !cells.contains(&next) {
            cells.push(next);
        }
    }
    if !cells.contains(&(a - p * side, c - q * side)) {
        return None;
    }
    // a river that runs through leads into a lake
    let at = middle_of(seed, start.0, start.1).0;
    Some(if river_off(seed, at.0, at.1).abs() < 400 && r.one_in(2) {
        Region::Lake
    } else {
        r.pick(kinds)
    })
}

/// The rail yards lie along one line that runs east and west.
fn by_the_rails(seed: u64, (x, z): Point) -> bool {
    let line = 1500 + drift(seed, salt::REGION + 50, 0, x, 2400, 900.0);
    (z - line).abs() < 170
}

/// What district `a, c` is, and its middle.
fn district_region(seed: u64, share: u32, a: i64, c: i64) -> (Point, Region) {
    use Region::*;
    let (at, mut r) = middle_of(seed, a, c);
    // the city round the start is always city
    if (-2..=1).contains(&a) && (-2..=1).contains(&c) {
        return (at, City);
    }
    // 1 means the usual 40 in 100 of open land
    let open = (100 - share) as i64 * 100 / 40;
    let share_of = |percent: i64| (percent * open / 100).min(100);
    if by_the_rails(seed, at) && r.range(0, 99) < share_of(70) {
        return (at, Rail);
    }
    // now and then a very large wood or lake, to walk through for a while
    if let Some(region) = group(
        seed,
        salt::REGION + 51,
        a,
        c,
        10,
        share_of(60),
        8,
        15,
        &[Forest, Forest, Forest, Lake],
    ) {
        return (at, region);
    }
    if let Some(region) = group(
        seed,
        salt::REGION + 52,
        a,
        c,
        4,
        share_of(65),
        2,
        4,
        &[Park, Forest, Forest, Lake, Fields, Fields],
    ) {
        return (at, region);
    }
    let region = if r.range(0, 99) >= share_of(27) {
        City
    } else if river_off(seed, at.0, at.1).abs() < 260 {
        r.pick(&[Park, Park, Fields, Fields, Lake])
    } else {
        r.pick(&[
            Park, Park, Park, Forest, Forest, Lake, Baths, Baths, Fields, Sport, Sport, Mall, Mall,
        ])
    };
    (at, region)
}

fn site(seed: u64, share: u32, a: i64, c: i64) -> (Point, Region) {
    thread_local! {
        static SITES: Memo<(Point, Region)> = Memo::new();
    }
    // asked nine times for every cell
    SITES.with(|m| {
        m.get((seed ^ u64::from(share) << 52, a, c), || {
            district_region(seed, share, a, c)
        })
    })
}

/// The region of a cell: patches round scattered middles, their borders bent by noise.
pub fn place(seed: u64, x: i64, z: i64) -> Place {
    let share = city_share();
    let bend = |what, wave, by: f64| ((noise(seed, what, x, z, wave) - 0.5) * by) as i64;
    let wx = x + bend(salt::REGION + 1, 170, 150.0) + bend(salt::REGION + 3, 53, 36.0);
    let wz = z + bend(salt::REGION + 2, 170, 150.0) + bend(salt::REGION + 4, 53, 36.0);
    let (a, c) = (wx.div_euclid(REGION), wz.div_euclid(REGION));
    let mut best = (f64::MAX, (0, 0), Region::City);
    let mut all = [(f64::MAX, Region::City); 9];
    for (n, slot) in all.iter_mut().enumerate() {
        let (at, region) = site(seed, share, a + n as i64 % 3 - 1, c + n as i64 / 3 - 1);
        let d = ((wx - at.0) as f64).hypot((wz - at.1) as f64);
        *slot = (d, region);
        if d < best.0 {
            best = (d, at, region);
        }
    }
    let other = all
        .iter()
        .filter(|s| s.1 != best.2)
        .fold(f64::MAX, |m, s| m.min(s.0));
    Place {
        region: best.2,
        at: best.1,
        inside: ((other - best.0) / 2.0).min(300.0) as i64,
    }
}

/// Whether a cell is open land, not city.
pub fn open_land(seed: u64, x: i64, z: i64) -> bool {
    place(seed, x, z).region != Region::City
}

// ---------------------------------------------------------------- rivers and yard pools

/// Distance between the rivers, which run north-south.
const RIVERS: i64 = 1900;
pub const RIVER_HALF: i64 = 15;

/// How far east of the middle of the nearest river `x, z` lies.
pub fn river_off(seed: u64, x: i64, z: i64) -> i64 {
    let n = (x - 640).div_euclid(RIVERS);
    let middle = |n: i64| {
        n * RIVERS
            + 640
            + Rng::new(seed, salt::RIVER, n, 0).range(-200, 200)
            + drift(seed, salt::RIVER + 1, n * RIVERS, z, 610, 170.0)
    };
    let (a, b) = (x - middle(n), x - middle(n + 1));
    if a.abs() < b.abs() {
        a
    } else {
        b
    }
}

/// Some larger yards and gardens hold a swimming pool: its rectangle, rim included.
pub fn yard_pool(seed: u64, yard: &Yard) -> Option<[i64; 4]> {
    let [x0, z0, x1, z1] = yard.rect;
    if x1 - x0 < 8
        || z1 - z0 < 7
        || !Rng::new(seed, salt::POOL, x0, z0).one_in(if yard.garden { 9 } else { 5 })
    {
        return None;
    }
    let (cx, cz) = ((x0 + x1) / 2, (z0 + z1) / 2);
    let (w, h) = (((x1 - x0) / 2 - 1).min(6), ((z1 - z0) / 2 - 1).min(4));
    Some([cx - w, cz - h, cx + w, cz + h])
}

#[cfg(test)]
mod region_tests {
    use super::*;

    /// Many small open regions, some of a few districts, rarely a very large one.
    #[test]
    fn open_regions_come_in_many_sizes_and_keep_their_share() {
        const STEP: i64 = 50;
        const N: i64 = 600;
        let map: Vec<Region> = (0..N * N)
            .map(|k| place(7, (k % N - N / 2) * STEP, (k / N - N / 2) * STEP).region)
            .collect();
        let share = map.iter().filter(|&&r| r != Region::City).count() as f64 / map.len() as f64;
        // regions of one kind that touch, and their size in districts
        let mut seen = vec![false; map.len()];
        let mut sizes = [0u32; 5];
        for start in 0..map.len() {
            if seen[start] || map[start] == Region::City {
                continue;
            }
            seen[start] = true;
            let (mut todo, mut cells) = (vec![start as i64], 0);
            while let Some(k) = todo.pop() {
                cells += 1;
                for next in [k - 1, k + 1, k - N, k + N] {
                    if (0..N * N).contains(&next)
                        && !seen[next as usize]
                        && map[next as usize] == map[start]
                    {
                        seen[next as usize] = true;
                        todo.push(next);
                    }
                }
            }
            let districts = cells * STEP * STEP / (REGION * REGION);
            sizes[match districts {
                0 => 0,
                1 => 1,
                2..=4 => 2,
                5..=7 => 3,
                _ => 4,
            }] += 1;
        }
        println!("open share {share:.2}; regions by districts <1, 1, 2-4, 5-7, 8+: {sizes:?}");
        assert!((0.32..0.48).contains(&share), "{share}");
        let all: u32 = sizes.iter().sum();
        assert!(sizes[0] + sizes[1] > all / 2, "{sizes:?}");
        assert!(
            sizes[2] > all / 10 && sizes[4] > 0 && sizes[4] < all / 12,
            "{sizes:?}"
        );
    }
}

#[cfg(test)]
mod region_picture {
    use super::*;

    /// `REGIONS=file.ppm cargo test ... region_picture -- --ignored`: 24 km square, 20 blocks a pixel.
    #[test]
    #[ignore]
    fn region_picture() {
        let Ok(path) = std::env::var("REGIONS") else {
            return;
        };
        let t = std::time::Instant::now();
        let mut out = b"P6\n1200 1200\n255\n".to_vec();
        for j in 0..1200 {
            for i in 0..1200 {
                let (x, z) = ((i - 600) * 20, (j - 600) * 20);
                let rgb: [u8; 3] = if river_off(7, x, z).abs() <= RIVER_HALF {
                    [60, 110, 220]
                } else {
                    match place(7, x, z).region {
                        Region::City => [95, 95, 100],
                        Region::Park => [120, 190, 90],
                        Region::Lake => [50, 90, 200],
                        Region::Forest => [35, 110, 50],
                        Region::Baths => [120, 220, 230],
                        Region::Fields => [210, 190, 100],
                        Region::Rail => [150, 100, 70],
                        Region::Sport => [220, 110, 90],
                        Region::Mall => [230, 230, 230],
                    }
                };
                out.extend(rgb);
            }
        }
        println!("1.44 million cells in {:?}", t.elapsed());
        std::fs::write(path, out).unwrap();
    }
}
