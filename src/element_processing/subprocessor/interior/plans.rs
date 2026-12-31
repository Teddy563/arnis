//! Plans of homes, drawn afresh for the floor at hand: many ways to wall it are tried and
//! the one that keeps best to the rules is taken. The rules are proportions only: which rooms
//! need a window, how large each is, how long a hall, what lies over what. Their numbers come
//! from room statistics (Swiss Dwellings, Archilyse AG, CC BY 4.0) and the space standard of
//! England (OGL v3); no plan is stored or copied.

use fnv::FnvHashMap;
use std::collections::HashSet;
use std::sync::{LazyLock, Mutex};

/// What a room of a plan is for.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Kind {
    Living,
    Bed,
    Kitchen,
    Bath,
    Dining,
    Study,
    Store,
}

/// Which rooms a floor is to hold.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Holds {
    /// A whole home.
    Whole,
    /// The day rooms of a house.
    Day,
    /// Its bedrooms.
    Night,
}

/// The floor of one home on a grid of `w` by `h` cells, row by row.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Site {
    pub w: usize,
    pub h: usize,
    /// Cells that are floor now, to be room, hall or wall.
    pub floor: Vec<bool>,
    /// Cells right behind a window.
    pub light: Vec<bool>,
    /// Cells people come in by: they stay in the hall.
    pub way: Vec<bool>,
    /// Cells no wall may stand on.
    pub free: Vec<bool>,
    /// Cells beside the hole of a stair.
    pub stair: Vec<bool>,
    /// Cells over a bathroom or kitchen of the storey below.
    pub wet: Vec<bool>,
    pub holds: Holds,
    /// Whether the kitchen is a room of its own.
    pub kitchen: bool,
    pub seed: u64,
}

/// A door in a wall cell, from the hall, or the room `from`, into `room`.
#[derive(Clone, Copy, Debug)]
pub struct Door {
    pub at: usize,
    pub from: Option<usize>,
    pub room: usize,
}

#[derive(Clone, Debug)]
pub struct Plan {
    /// Per cell: `HALL`, `WALL`, `OUT` or the room's number.
    pub label: Vec<u8>,
    pub kinds: Vec<Kind>,
    pub doors: Vec<Door>,
    /// The hall is the living room.
    #[cfg(test)]
    pub hall_is_living: bool,
    pub cost: f64,
}

pub const HALL: u8 = 253;
pub const WALL: u8 = 254;
pub const OUT: u8 = 255;

/// Every wall cell is floor lost: of two plans the one with fewer, larger rooms is the better.
const WALL_COST: f64 = 0.5;

const LIT_BATH: f64 = 32.0;
const LIT_STORE: f64 = 50.0;

/// Tries for one home, and more of them for each hundred cells.
const TRIES: usize = 600;
const MORE_TRIES: usize = 300;
const MOST_ROOMS: usize = 11;
const DIRS: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

/// Floor blocks a room of a kind has, and the least across and in all that its furniture
/// stands in with a way past it. Blocks and not metres: a block is up to one and a half
/// metres on the ground, and a true copy of a real room is too small to walk in.
fn range(kind: Kind) -> (f64, f64, i32, i32) {
    match kind {
        Kind::Living => (25.0, 38.0, 4, 16),
        Kind::Bed => (13.0, 24.0, 3, 9),
        Kind::Kitchen => (10.0, 18.0, 2, 6),
        Kind::Bath => (6.0, 9.0, 2, 4),
        Kind::Dining => (12.0, 24.0, 3, 9),
        Kind::Study => (12.0, 20.0, 3, 9),
        Kind::Store => (2.0, 8.0, 1, 2),
    }
}

/// Floor blocks, walls apart, under which a home is one room with a bath.
const OPEN_PLAN: f64 = 45.0;

/// Bedrooms, or rooms for them, that a home of so many floor blocks has.
fn beds_for(net: f64, holds: Holds) -> i32 {
    let steps: &[f64] = match holds {
        Holds::Whole => &[OPEN_PLAN, 68.0, 96.0, 126.0, 158.0],
        Holds::Night => &[0.0, 38.0, 58.0, 80.0, 104.0],
        Holds::Day => &[],
    };
    steps.iter().filter(|&&s| net >= s).count() as i32
}

/// Draws, written down so that a good plan can be tried again with one of them changed.
struct Rng {
    state: u64,
    tape: Vec<u64>,
    at: usize,
}

impl Rng {
    fn new(state: u64) -> Self {
        Self {
            state,
            tape: Vec::new(),
            at: 0,
        }
    }
    fn next(&mut self) -> u64 {
        if self.at == self.tape.len() {
            self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.state;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            self.tape.push(z ^ (z >> 31));
        }
        self.at += 1;
        self.tape[self.at - 1]
    }
    /// From `lo` to `hi`, both possible.
    fn between(&mut self, lo: i32, hi: i32) -> i32 {
        lo + (self.next() % (hi - lo + 1).max(1) as u64) as i32
    }
    fn chance(&mut self, percent: u64) -> bool {
        self.next() % 100 < percent
    }
}

#[derive(Clone, Copy, Debug)]
struct Rect {
    x0: i32,
    x1: i32,
    z0: i32,
    z1: i32,
}

impl Rect {
    fn w(self) -> i32 {
        self.x1 - self.x0 + 1
    }
    fn h(self) -> i32 {
        self.z1 - self.z0 + 1
    }
    fn has(self, (x, z): (i32, i32)) -> bool {
        x >= self.x0 && x <= self.x1 && z >= self.z0 && z <= self.z1
    }
    /// Across `x` when `along_x`, the rows from `a` to `b`.
    fn part(self, along_x: bool, a: i32, b: i32) -> Rect {
        if along_x {
            Rect {
                x0: a,
                x1: b,
                ..self
            }
        } else {
            Rect {
                z0: a,
                z1: b,
                ..self
            }
        }
    }
    fn span(self, along_x: bool) -> (i32, i32) {
        if along_x {
            (self.x0, self.x1)
        } else {
            (self.z0, self.z1)
        }
    }
}

struct Draft<'a> {
    site: &'a Site,
    ways: &'a [(i32, i32)],
    /// Where no wall may stand.
    free: &'a [(i32, i32)],
    rng: Rng,
    rooms: Vec<Rect>,
    halls: Vec<Rect>,
    /// The hall is a room of its own shape: the living room or a landing.
    hub: Option<Rect>,
}

impl Draft<'_> {
    /// Tells drafts apart by all their rectangles, in order.
    fn key(&self) -> u128 {
        let ends = [self.rooms.len() as u64, self.halls.len() as u64];
        let rects = self.rooms.iter().chain(&self.halls).chain(&self.hub);
        let words = rects.map(|r| {
            [r.x0, r.x1, r.z0, r.z1]
                .iter()
                .fold(0, |w, &v| w << 16 | u64::from(v as u16))
        });
        let mut key = 0u128;
        for w in ends.into_iter().chain(words) {
            // Odd, so that no step loses what came before.
            key = (key ^ u128::from(w)).wrapping_mul(0x2360_ED05_1FC6_5DA4_4385_DF64_9FCC_F645);
            key ^= key >> 64;
        }
        key
    }

    fn ways_in(&self, r: Rect) -> usize {
        self.ways.iter().filter(|&&p| r.has(p)).count()
    }

    fn cut(&mut self, r: Rect, depth: u32) {
        // The draft is thrown away.
        if self.rooms.len() > MOST_ROOMS {
            return;
        }
        let area = r.w() * r.h();
        let ways = self.ways_in(r);
        if ways > 0 {
            let fits = match self.site.holds {
                Holds::Night => area < 10,
                _ => area < 60 && r.w().min(r.h()) >= 3,
            };
            if fits && self.hub.is_none() && (self.rng.chance(45) || depth > 3) {
                self.hub = Some(r);
                return;
            }
            if self.rng.chance(60) && self.strip(r, depth) {
                return;
            }
        } else {
            // The larger, the likelier it is cut again.
            let stop =
                r.w().max(r.h()) < 5 || self.rng.chance(((34 - area) * 5).clamp(6, 95) as u64);
            if stop || depth > 5 {
                self.rooms.push(r);
                return;
            }
            // A large part has a hall of its own, off the first one.
            if area > 70 && self.rng.chance(40) && self.strip(r, depth) {
                return;
            }
        }
        for _ in 0..6 {
            let along_x = if r.w() > 2 * r.h() {
                true
            } else if r.h() > 2 * r.w() {
                false
            } else {
                self.rng.chance(50)
            };
            let (a, b) = r.span(along_x);
            if b - a < 3 {
                continue;
            }
            let at = self.rng.between(a + 1, b - 1);
            if !self.wall_fits(r.part(along_x, at, at)) {
                continue;
            }
            self.cut(r.part(along_x, a, at - 1), depth + 1);
            self.cut(r.part(along_x, at + 1, b), depth + 1);
            return;
        }
        if ways > 0 && self.hub.is_none() {
            self.hub = Some(r);
        } else {
            self.rooms.push(r);
        }
    }

    fn wall_fits(&self, wall: Rect) -> bool {
        self.ways_in(wall) == 0 && !self.free.iter().any(|&p| wall.has(p))
    }

    /// A hall right across the rectangle, through a way in where it has one, with rooms on
    /// both sides.
    fn strip(&mut self, r: Rect, depth: u32) -> bool {
        let through = match self.ways_in(r) as i32 {
            // Mostly in line with a hall there is, to run into it.
            0 if self.rng.chance(75) => {
                let k = self.rng.next() as usize;
                let (x, z) = match self.halls.len() + usize::from(self.hub.is_some()) {
                    0 => self.ways[k % self.ways.len()],
                    n => {
                        let hall = self.halls.get(k % n).copied().or(self.hub).unwrap_or(r);
                        (
                            self.rng.between(hall.x0, hall.x1),
                            self.rng.between(hall.z0, hall.z1),
                        )
                    }
                };
                (x.clamp(r.x0, r.x1), z.clamp(r.z0, r.z1))
            }
            0 => (self.rng.between(r.x0, r.x1), self.rng.between(r.z0, r.z1)),
            n => {
                let k = self.rng.between(0, n - 1) as usize;
                let mut inside = self.ways.iter().filter(|&&p| r.has(p));
                *inside.nth(k).expect("one of the ways in it")
            }
        };
        let along_x = self.rng.chance(50);
        let (a, b) = r.span(along_x);
        let mid = if along_x { through.0 } else { through.1 };
        let (lo, hi) = (mid, mid);
        // The strip beside a wall leaves the wall out; one cell between is no room.
        if lo - a == 1 || lo - a == 2 || b - hi == 1 || b - hi == 2 {
            return false;
        }
        for (wall, there) in [(lo - 1, lo > a), (hi + 1, hi < b)] {
            if there && !self.wall_fits(r.part(along_x, wall, wall)) {
                return false;
            }
        }
        self.halls.push(r.part(along_x, lo, hi));
        if lo > a {
            self.cut(r.part(along_x, a, lo - 2), depth + 1);
        }
        if hi < b {
            self.cut(r.part(along_x, hi + 2, b), depth + 1);
        }
        true
    }
}

/// What the rules look at in a room.
#[derive(Clone, Debug)]
pub struct Measured {
    pub cells: i32,
    /// The least width across, and how much longer than wide.
    pub short: i32,
    pub ratio: f64,
    /// Its floor blocks behind a window.
    pub light: i32,
    /// How badly it fills its rectangle, 0 to 1.
    pub ragged: f64,
    /// The share of it over a bathroom or kitchen, where there is one below.
    pub wet: Option<f64>,
    /// A stair comes up in it.
    pub stair: bool,
    /// On the hall.
    pub hall: bool,
    /// The rooms beside it, a bit for each.
    pub beside: u32,
    /// Right by the way into the home.
    pub near: bool,
}

/// What a storey is to hold, however it is walled.
#[derive(Clone, Copy)]
pub struct Brief {
    pub holds: Holds,
    pub kitchen: bool,
}

const KINDS: [Kind; 7] = [
    Kind::Living,
    Kind::Bed,
    Kind::Kitchen,
    Kind::Bath,
    Kind::Dining,
    Kind::Study,
    Kind::Store,
];

/// How far a room's size lies from the usual for its kind, 0 inside it.
fn off_size(cells: i32, kind: Kind) -> f64 {
    const KNOWN: usize = 256;
    static BY_SIZE: LazyLock<Vec<[f64; 7]>> = LazyLock::new(|| {
        let of = |cells: usize| KINDS.map(|kind| off(cells as i32, kind));
        (0..KNOWN).map(of).collect()
    });
    fn off(cells: i32, kind: Kind) -> f64 {
        let (lo, hi, ..) = range(kind);
        let cells = f64::from(cells);
        (lo / cells).ln().max((cells / hi).ln()).max(0.0)
    }
    match BY_SIZE.get(cells as usize) {
        Some(row) => row[kind as usize],
        None => off(cells, kind),
    }
}

/// What a room costs as a room of that kind.
fn cost(m: &Measured, kind: Kind) -> f64 {
    let (_, hi, across, least) = range(kind);
    let cells = f64::from(m.cells);
    let off = off_size(m.cells, kind);
    let mut c = 45.0 * off + 60.0 * (off - 0.5).max(0.0).powi(2);
    if m.cells < least || m.short < across {
        c += 70.0;
    }
    // Room to walk past what stands along the walls.
    c += match (kind, m.short) {
        (Kind::Living, ..=4) => 14.0,
        (Kind::Bed, ..=3) => 7.0,
        (Kind::Kitchen, ..=2) => 16.0,
        _ => 0.0,
    };
    let dark = m.light == 0;
    c += match kind {
        Kind::Living if dark => 150.0,
        Kind::Bed if dark => 130.0,
        Kind::Kitchen if dark => 48.0,
        Kind::Dining | Kind::Study if dark => 60.0,
        // The middle of a building is for what needs no window; each one it takes is lost.
        Kind::Bath => f64::from(8 * m.light).min(LIT_BATH),
        Kind::Store => f64::from(10 * m.light).min(LIT_STORE),
        _ => 0.0,
    };
    if kind == Kind::Bath {
        c += 5.0 * (cells - hi).max(0.0);
    }
    if kind == Kind::Bed && m.near {
        c += 8.0;
    }
    if kind != Kind::Store {
        c += 14.0 * (m.ratio - 1.6).max(0.0) + 25.0 * m.ragged;
        c += if m.ratio > 2.5 { 50.0 } else { 0.0 };
    }
    if let (Kind::Bath | Kind::Kitchen, Some(wet)) = (kind, m.wet) {
        c += 60.0 * (1.0 - wet);
    }
    if m.stair && !matches!(kind, Kind::Living | Kind::Dining | Kind::Study) {
        c += 60.0;
    }
    if !m.hall {
        c += match kind {
            Kind::Kitchen | Kind::Dining => 3.0,
            Kind::Study | Kind::Store => 8.0,
            Kind::Bed => 14.0,
            Kind::Bath => 30.0,
            Kind::Living => 200.0,
        };
    }
    c
}

/// As `draw`, remembering what was drawn: every tile a building reaches into draws the same
/// homes, and so do storeys alike.
pub fn recall(site: &Site) -> Option<Plan> {
    type Known = FnvHashMap<Box<[u8]>, Option<Plan>>;
    const SHELVES: usize = 64;
    /// Plans on a shelf before it is emptied, about a kilobyte each.
    const MOST_KNOWN: usize = 2048;
    static KNOWN: LazyLock<Vec<Mutex<Known>>> =
        LazyLock::new(|| (0..SHELVES).map(|_| Mutex::default()).collect());
    let cells = (0..site.w * site.h).map(|i| {
        let of = [
            site.floor[i],
            site.light[i],
            site.way[i],
            site.free[i],
            site.stair[i],
            site.wet[i],
        ];
        of.iter().fold(0, |byte, &is| byte << 1 | u8::from(is))
    });
    let head = site.seed.to_le_bytes().into_iter();
    let head = head.chain((site.w as u32).to_le_bytes());
    let head = head.chain([site.holds as u8, u8::from(site.kitchen)]);
    let key: Box<[u8]> = head.chain(cells).collect();
    let shelf = &KNOWN[site.seed as usize % SHELVES];
    let known = || shelf.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(plan) = known().get(&key) {
        return plan.clone();
    }
    let plan = draw(site);
    let mut known = known();
    if known.len() >= MOST_KNOWN {
        known.clear();
    }
    known.insert(key, plan.clone());
    plan
}

/// The best plan found for a floor, `None` where none is worth its walls.
pub fn draw(site: &Site) -> Option<Plan> {
    let floor = site.floor.iter().filter(|&&f| f).count();
    if floor < 12 || !site.floor.iter().zip(&site.way).any(|(&f, &w)| f && w) {
        return None;
    }
    let cells = |of: &dyn Fn(usize) -> bool| -> Vec<(i32, i32)> {
        (0..site.w * site.h)
            .filter(|&i| of(i))
            .map(|i| ((i % site.w) as i32, (i / site.w) as i32))
            .collect()
    };
    let ways = cells(&|i| site.way[i] && site.floor[i]);
    let free = cells(&|i| site.free[i]);
    let mut board = Board::new(site, &ways);
    // The hall holds every way in, in one piece.
    board.joined(board.ways[0]);
    if board.ways.iter().any(|&c| board.seen[c] != board.walk) {
        return None;
    }
    board.sum_up();
    let mut judged: HashSet<u128> = HashSet::new();
    let mut rng = Rng::new(site.seed);
    let mut best: Option<(Plan, Vec<u64>)> = None;
    let tries = TRIES + MORE_TRIES * floor / 100;
    let mut since = 0;
    let mut draft = Draft {
        site,
        ways: &ways,
        free: &free,
        rng: Rng::new(0),
        rooms: Vec::new(),
        halls: Vec::new(),
        hub: None,
    };
    for k in 0..tries {
        // A plan that long stayed the best is good enough.
        since += 1;
        if since > tries / 4 && best.as_ref().is_some_and(|b| b.0.cost < 70.0) {
            break;
        }
        let draws = &mut draft.rng;
        (draws.state, draws.at) = (rng.next(), 0);
        draws.tape.clear();
        // The second half only changes the best so far.
        if let Some((_, tape)) = best.as_ref().filter(|b| k * 2 > tries && !b.1.is_empty()) {
            draws.tape.clone_from(tape);
            for _ in 0..1 + rng.next() % 2 {
                let i = (rng.next() % tape.len() as u64) as usize;
                draws.tape[i] = rng.next();
            }
        }
        draft.rooms.clear();
        draft.halls.clear();
        draft.hub = None;
        let all = Rect {
            x0: 0,
            x1: site.w as i32 - 1,
            z0: 0,
            z1: site.h as i32 - 1,
        };
        draft.cut(all, 0);
        if draft.rooms.len() > MOST_ROOMS {
            continue;
        }
        // Judged before, it was no plan or none better than the best by now.
        if !judged.insert(draft.key()) {
            continue;
        }
        let most = best.as_ref().map_or(f64::MAX, |b| b.0.cost);
        if let Some(plan) = judge(site, &draft, &mut board, most) {
            best = Some((plan, draft.rng.tape[..draft.rng.at].to_vec()));
            since = 0;
        }
    }
    best.map(|b| b.0)
}

/// The grid the drafts of one floor are tried on: two cells of `OUT` lie all round it, so that
/// what is beside a cell needs no look at the edges, and its lists are used again.
struct Board {
    /// Cells from one row to the next.
    row: usize,
    /// The floor with nothing on it.
    bare: Vec<u8>,
    /// The floor, row by row: each cell's place, where it is, and what it is to the rules:
    /// `LIT`, `NEAR`, `STAIR`, `WET`.
    cells: Vec<(usize, i32, i32, u8)>,
    ways: Vec<usize>,
    /// Whether any cell is over a bathroom or kitchen.
    below: bool,
    label: Vec<u8>,
    /// Cells already walked, by the number of the walk.
    seen: Vec<u32>,
    walk: u32,
    todo: Vec<usize>,
    rects: Vec<(u8, Rect)>,
    /// Up to each cell from the first one, how much floor there is and how much of it one cannot
    /// walk to from the ways in; a row and a column more than the site.
    sums: Vec<(i32, i32)>,
}

const LIT: u8 = 1;
/// Within three steps of a way in.
const NEAR: u8 = 2;
const STAIR: u8 = 4;
const WET: u8 = 8;
const PAD: usize = 2;
/// Cells of floor under which a part is no room.
const SLIVER: i32 = 3;

impl Board {
    fn new(site: &Site, ways: &[(i32, i32)]) -> Self {
        let row = site.w + 2 * PAD;
        let size = row * (site.h + 2 * PAD);
        let mut bare = vec![OUT; size];
        let mut cells = Vec::new();
        for i in 0..site.w * site.h {
            let (x, z) = (i % site.w, i / site.w);
            let c = (z + PAD) * row + x + PAD;
            if !site.floor[i] {
                continue;
            }
            bare[c] = WALL;
            let near = |w: &(i32, i32)| (w.0 - x as i32).abs() + (w.1 - z as i32).abs() <= 3;
            let marks = [
                (site.light[i], LIT),
                (ways.iter().any(near), NEAR),
                (site.stair[i], STAIR),
                (site.wet[i], WET),
            ];
            let marks = marks.iter().filter(|m| m.0).fold(0, |all, m| all | m.1);
            cells.push((c, x as i32, z as i32, marks));
        }
        let at = |&(x, z): &(i32, i32)| (z as usize + PAD) * row + x as usize + PAD;
        Self {
            row,
            label: bare.clone(),
            bare,
            cells,
            ways: ways.iter().map(at).collect(),
            below: site.wet.iter().any(|&w| w),
            seen: vec![0; size],
            walk: 0,
            todo: Vec::new(),
            rects: Vec::new(),
            sums: Vec::new(),
        }
    }

    /// The cell at `x`, `z` of the site, or up to two outside it.
    fn at(&self, x: i32, z: i32) -> usize {
        (z + PAD as i32) as usize * self.row + (x + PAD as i32) as usize
    }

    /// The four neighbours, in the order of `DIRS`.
    fn beside(&self, c: usize) -> [usize; 4] {
        [c + 1, c - 1, c + self.row, c - self.row]
    }

    /// Adds up the floor. The last walk was from a way in.
    fn sum_up(&mut self) {
        let w = self.row - 2 * PAD + 1;
        self.sums = vec![(0, 0); w * (self.bare.len() / self.row - 2 * PAD + 1)];
        for &(c, x, z, _) in &self.cells {
            let stray = i32::from(self.seen[c] != self.walk);
            self.sums[(z as usize + 1) * w + x as usize + 1] = (1, stray);
        }
        for i in w..self.sums.len() {
            if i % w > 0 {
                let (left, up, both) = (self.sums[i - 1], self.sums[i - w], self.sums[i - w - 1]);
                self.sums[i].0 += left.0 + up.0 - both.0;
                self.sums[i].1 += left.1 + up.1 - both.1;
            }
        }
    }

    /// The floor in a rectangle, and how much of it is out of reach.
    fn sum(&self, r: Rect) -> (i32, i32) {
        let w = self.row - 2 * PAD + 1;
        let at = |x: i32, z: i32| self.sums[z as usize * w + x as usize];
        let (a, b) = (at(r.x0, r.z0), at(r.x1 + 1, r.z0));
        let (c, d) = (at(r.x0, r.z1 + 1), at(r.x1 + 1, r.z1 + 1));
        (d.0 - b.0 - c.0 + a.0, d.1 - b.1 - c.1 + a.1)
    }

    fn paint(&mut self, r: Rect, id: u8) {
        for z in r.z0..=r.z1 {
            let line = self.at(r.x0, z)..=self.at(r.x1, z);
            for l in &mut self.label[line] {
                *l = if *l == OUT { OUT } else { id };
            }
        }
    }

    /// The cells of a label joined to the cell `from`.
    fn joined(&mut self, from: usize) -> usize {
        let id = self.label[from];
        self.walk += 1;
        self.todo.clear();
        self.todo.push(from);
        self.seen[from] = self.walk;
        let mut n = 0;
        while let Some(c) = self.todo.pop() {
            n += 1;
            for next in self.beside(c) {
                if self.label[next] == id && self.seen[next] != self.walk {
                    self.seen[next] = self.walk;
                    self.todo.push(next);
                }
            }
        }
        n
    }

    /// The labels of the site alone.
    fn plain(&self, site: &Site) -> Vec<u8> {
        let rows = self.label.chunks_exact(self.row).skip(PAD).take(site.h);
        rows.flat_map(|l| &l[PAD..PAD + site.w]).copied().collect()
    }

    /// Gives the floor no room took to the rooms beside it, so that a single wall is left
    /// between any two: whole sides first, row by row in turn, then the odd corners.
    fn grow(&mut self, draft: &Draft) {
        let mut rects = std::mem::take(&mut self.rects);
        rects.clear();
        for (id, &r) in (0u8..).zip(&draft.rooms) {
            if self.sum(r).0 >= SLIVER {
                rects.push((id, r));
                continue;
            }
            // A sliver behind a slanting wall is wall.
            self.paint(r, WALL);
        }
        // A hall that is the living room is a room like the others.
        let hub = draft.hub.filter(|_| draft.site.holds != Holds::Night);
        rects.extend(hub.map(|r| (HALL, r)));
        // The larger room comes first: a bath or a store room is large enough as it was cut.
        rects.sort_unstable_by_key(|(id, r)| (std::cmp::Reverse(r.w() * r.h()), *id));
        // Floor is only ever taken, so a room that cannot grow never can again, and each is
        // grown as far as it goes before the next.
        for &(id, mut r) in &rects {
            let mut stuck = [false; 4];
            loop {
                let mut grew = false;
                for (side, stuck) in stuck.iter_mut().enumerate() {
                    if !*stuck {
                        grew |= self.push_side(id, &mut r, side, stuck);
                    }
                }
                if !grew {
                    break;
                }
            }
        }
        self.rects = rects;
        self.fill_corners();
    }

    /// Moves one side of a room, by its number in `DIRS`, out by a row where nothing but wall
    /// is there. `stuck` where that can never be.
    fn push_side(&mut self, id: u8, r: &mut Rect, side: usize, stuck: &mut bool) -> bool {
        // The first cell of the row beyond, the step along it and the step back to the room.
        let (first, along, cells) = match side {
            0 => (self.at(r.x1 + 1, r.z0), self.row, r.h()),
            1 => (self.at(r.x0 - 1, r.z0), self.row, r.h()),
            2 => (self.at(r.x0, r.z1 + 1), 1, r.w()),
            _ => (self.at(r.x0, r.z0 - 1), 1, r.w()),
        };
        let cells = cells as usize;
        let [out, back, ..] = match side {
            0 => [1, -1],
            1 => [-1, 1],
            2 => [self.row as isize, -(self.row as isize)],
            _ => [-(self.row as isize), self.row as isize],
        };
        // `WALL` and `OUT` are the two highest labels.
        let label = &self.label;
        let line = |from: usize| label[from..].iter().step_by(along);
        let clear = |from: usize| line(from).take(cells + 2).all(|&l| l >= WALL);
        let before = first - along;
        if !clear(before) || !clear(before.wrapping_add_signed(out)) {
            *stuck = true;
            return false;
        }
        let own = line(first.wrapping_add_signed(back));
        if !line(first)
            .zip(own)
            .take(cells)
            .any(|(&l, &o)| l == WALL && o == id)
        {
            return false;
        }
        for l in self.label[first..].iter_mut().step_by(along).take(cells) {
            *l = if *l == WALL { id } else { *l };
        }
        match side {
            0 => r.x1 += 1,
            1 => r.x0 -= 1,
            2 => r.z1 += 1,
            _ => r.z0 -= 1,
        }
        true
    }

    /// A corner goes to the one room round it; the hall takes what no room can.
    fn fill_corners(&mut self) {
        let mut open = std::mem::take(&mut self.todo);
        open.clear();
        let walls = self.cells.iter().filter(|c| self.label[c.0] == WALL);
        open.extend(walls.map(|c| c.0));
        for halls in [false, true] {
            let mut grew = true;
            while grew {
                grew = false;
                open.retain(|&c| {
                    let beside = self.beside(c).map(|n| self.label[n]);
                    let Some(id) = beside.into_iter().find(|&l| l < WALL) else {
                        return true;
                    };
                    let row = |c: usize| self.label[c - 1..=c + 1].iter();
                    let mut round = row(c - self.row).chain(row(c)).chain(row(c + self.row));
                    // Between two rooms it is wall for good.
                    if !round.all(|&l| l >= WALL || l == id) {
                        return false;
                    }
                    if (id == HALL) != halls {
                        return true;
                    }
                    self.label[c] = id;
                    grew = true;
                    false
                });
            }
        }
        self.todo = open;
    }
}

fn judge(site: &Site, draft: &Draft, board: &mut Board, most: f64) -> Option<Plan> {
    // Floor out of reach is in no hall and in no room: neither would be one piece with a way in.
    let stray = |r: Rect, least: i32| {
        let (floor, stray) = board.sum(r);
        stray > 0 && floor >= least
    };
    let halls = draft.hub.iter().chain(&draft.halls);
    if draft.rooms.iter().any(|&r| stray(r, SLIVER)) || halls.into_iter().any(|&r| stray(r, 1)) {
        return None;
    }
    board.label.copy_from_slice(&board.bare);
    for (i, &r) in draft.rooms.iter().enumerate() {
        board.paint(r, i as u8);
    }
    for r in draft.hub.into_iter().chain(draft.halls.iter().copied()) {
        board.paint(r, HALL);
    }
    // Two halls, or a hall and the room it leads to, meet where a wall lay between them.
    for &r in &draft.halls {
        let (row, label) = (board.row, &mut board.label);
        let at = |x: i32, z: i32| (z + PAD as i32) as usize * row + (x + PAD as i32) as usize;
        let (ends, along, n) = if r.w() >= r.h() {
            let ends = [(at(r.x0 - 1, r.z0), -1), (at(r.x1 + 1, r.z0), 1)];
            (ends, row, r.h())
        } else {
            let ends = [
                (at(r.x0, r.z0 - 1), -(row as isize)),
                (at(r.x0, r.z1 + 1), row as isize),
            ];
            (ends, 1, r.w())
        };
        for (first, next) in ends {
            for c in (0..n as usize).map(|k| first + k * along) {
                if label[c] == WALL && label[c.wrapping_add_signed(next)] == HALL {
                    label[c] = HALL;
                }
            }
        }
    }
    if board.ways.iter().any(|&c| board.label[c] != HALL) {
        return None;
    }
    let living_hall = draft.hub.is_some() && site.holds != Holds::Night;
    board.grow(draft);
    let n = draft.rooms.len();
    /// A room's cells, extent, windows and neighbours, gathered in one pass over the grid.
    #[derive(Clone, Copy)]
    struct Seen {
        cells: i32,
        first: usize,
        x: (i32, i32),
        z: (i32, i32),
        lit: i32,
        wet: i32,
        marks: u8,
        on_hall: bool,
        beside: u32,
    }
    let none = Seen {
        cells: 0,
        first: 0,
        x: (i32::MAX, i32::MIN),
        z: (i32::MAX, i32::MIN),
        lit: 0,
        wet: 0,
        marks: 0,
        on_hall: false,
        beside: 0,
    };
    // The rooms by their numbers, then the hall.
    let mut seen = [none; MOST_ROOMS + 1];
    let (mut walls, mut solid) = (0usize, 0usize);
    let label = &board.label;
    for &(c, x, z, marks) in &board.cells {
        let id = match label[c] {
            WALL => {
                walls += 1;
                let beside = board.beside(c).map(|n| label[n]);
                solid += usize::from(beside.iter().all(|&l| l >= WALL));
                for (a, b) in [(beside[0], beside[1]), (beside[2], beside[3])] {
                    if a == b || a >= WALL || b >= WALL {
                        continue;
                    }
                    for (id, other) in [(a, b), (b, a)] {
                        match (id, other) {
                            (HALL, _) => {}
                            (id, HALL) => seen[usize::from(id)].on_hall = true,
                            (id, other) => seen[usize::from(id)].beside |= 1 << other,
                        }
                    }
                }
                continue;
            }
            HALL => n,
            id => usize::from(id),
        };
        let s = &mut seen[id];
        if s.cells == 0 {
            s.first = c;
        }
        s.cells += 1;
        s.x = (s.x.0.min(x), s.x.1.max(x));
        s.z = (s.z.0.min(z), z);
        s.lit += i32::from(marks & LIT != 0);
        s.wet += i32::from(marks & WET != 0);
        s.marks |= marks;
    }
    let Seen {
        cells: hall,
        lit: hall_light,
        x,
        z,
        ..
    } = seen[n];
    let hall = hall as usize;
    if draft.hub.is_none() && hall * 3 > site.w * site.h {
        return None;
    }
    let live = || seen[..n].iter().filter(|s| s.cells > 0);
    let net = f64::from(hall as i32 + live().map(|s| s.cells).sum::<i32>());
    let mut base = 0.0;
    if living_hall {
        let r = draft
            .hub
            .filter(|_| !draft.halls.is_empty())
            .unwrap_or(Rect {
                x0: x.0,
                x1: x.1,
                z0: z.0,
                z1: z.1,
            });
        let as_room = Measured {
            cells: hall as i32,
            short: r.w().min(r.h()),
            ratio: f64::from(r.w().max(r.h())) / f64::from(r.w().min(r.h())),
            light: hall_light,
            ragged: 1.0 - hall as f64 / f64::from((x.1 - x.0 + 1) * (z.1 - z.0 + 1)),
            wet: None,
            stair: false,
            hall: true,
            beside: 0,
            near: true,
        };
        // Ways through the living room cost it some of its walls.
        base += cost(&as_room, Kind::Living) + 4.0 + 3.0 * live().count() as f64;
        // Arms of hall off the living room are corridor too.
        let arms = 1.0 - f64::from(r.w() * r.h()) / hall as f64;
        base += 250.0 * (arms - 0.1).max(0.0);
    } else {
        base +=
            350.0 * (hall as f64 / net - 0.10).max(0.0) + 1.5 * (hall as f64 - 6.0).max(0.0).sqrt();
        if site.holds == Holds::Whole && net < OPEN_PLAN {
            base += 60.0;
        }
        if hall_light > 0 && site.holds != Holds::Night {
            base += 6.0;
        }
    }
    // Solid wall is lost floor.
    base += 2.0 * solid as f64;
    base += WALL_COST * walls as f64;
    // A room off the hall is a room; one off no hall needs the living room beside it.
    if base >= most || live().any(|s| !s.on_hall && s.beside == 0) {
        return None;
    }
    // The hall is one piece, and so is each room; one with all of its rectangle there is.
    if board.joined(board.ways[0]) != hall {
        return None;
    }
    let mut rooms: Vec<Option<Measured>> = Vec::with_capacity(n);
    for s in &seen[..n] {
        if s.cells == 0 {
            rooms.push(None);
            continue;
        }
        let cells = s.cells;
        let (a, b) = (s.x.1 - s.x.0 + 1, s.z.1 - s.z.0 + 1);
        if cells != a * b && board.joined(s.first) != cells as usize {
            return None;
        }
        rooms.push(Some(Measured {
            cells,
            short: a.min(b).min((cells + a.max(b) - 1) / a.max(b)),
            ratio: f64::from(a.max(b)) / f64::from(a.min(b)),
            light: s.lit,
            ragged: 1.0 - f64::from(cells) / f64::from(a * b),
            wet: board.below.then(|| f64::from(s.wet) / f64::from(cells)),
            stair: s.marks & STAIR != 0,
            hall: s.on_hall,
            beside: s.beside,
            near: s.marks & NEAR != 0,
        }));
    }
    let live: Vec<usize> = (0..n).filter(|&i| rooms[i].is_some()).collect();
    let m = |i: usize| rooms[i].as_ref().expect("a room that is there");

    let brief = Brief {
        holds: site.holds,
        kitchen: site.kitchen,
    };
    let living = living_hall.then_some((hall as i32, hall_light));
    let (cost, kinds) = allot(&rooms, brief, net, living, base, most)?;
    let mut label = board.plain(site);
    let living = kinds.iter().position(|&k| k == Kind::Living);
    let mut doors = Vec::new();
    for &i in &live {
        let from = if m(i).hall { HALL } else { living? as u8 };
        doors.push(door(site, &label, i, from, kinds[i] == Kind::Living)?);
    }
    // Numbers of slivers are taken out again.
    let place: Vec<Option<u8>> = (0..n)
        .map(|i| live.iter().position(|&l| l == i).map(|p| p as u8))
        .collect();
    for l in &mut label {
        if (*l as usize) < n {
            *l = place[*l as usize].unwrap_or(WALL);
        }
    }
    for d in &mut doors {
        d.room = usize::from(place[d.room]?);
        d.from = match d.from {
            Some(f) => Some(place[f]?.into()),
            None => None,
        };
    }
    Some(Plan {
        label,
        kinds: live.iter().map(|&i| kinds[i]).collect(),
        doors,
        #[cfg(test)]
        hall_is_living: living_hall,
        cost,
    })
}

/// The kinds that suit the rooms of a storey best, and their cost over `base`; `None` where it
/// comes to `most`. `net` is its floor in blocks; `living_hall` the size and the window blocks of
/// a hall that is the living room.
pub fn allot(
    rooms: &[Option<Measured>],
    brief: Brief,
    net: f64,
    living_hall: Option<(i32, i32)>,
    base: f64,
    most: f64,
) -> Option<(f64, Vec<Kind>)> {
    let n = rooms.len();
    if n > MOST_ROOMS + 1 {
        return None;
    }
    let live: Vec<usize> = (0..n).filter(|&i| rooms[i].is_some()).collect();
    let m = |i: usize| rooms[i].as_ref().expect("a room that is there");
    // The living room, bathroom and kitchen are tried in every room, the others follow.
    let none = usize::MAX;
    let livings: Vec<usize> = match (living_hall, brief.holds) {
        (Some(_), _) | (_, Holds::Night) => vec![none],
        _ => live.clone(),
    };
    let baths: Vec<usize> = live.iter().copied().chain([none]).collect();
    let cooks = brief.kitchen && brief.holds != Holds::Night;
    let kitchens: Vec<usize> = if cooks { baths.clone() } else { vec![none] };
    let want = beds_for(net, brief.holds);
    let table: Vec<[f64; 7]> = (0..n)
        .map(|i| {
            let mut row = [f64::MAX; 7];
            if rooms[i].is_some() {
                row = KINDS.map(|k| cost(m(i), k));
            }
            row
        })
        .collect();
    // Not even with every room at its cheapest.
    let least = |row: &[f64; 7]| row.iter().copied().fold(f64::MAX, f64::min);
    if base + live.iter().map(|&i| least(&table[i])).sum::<f64>() >= most {
        return None;
    }
    // The least a room costs that is none of the three.
    let other_least = |i: usize| {
        let t = &table[i];
        t[1].min(t[4]).min(t[5]).min(t[6])
    };
    let others: f64 = live.iter().map(|&i| other_least(i)).sum();
    let mut best: Option<(f64, Vec<Kind>)> = None;
    for &l in &livings {
        // Rooms off no hall hang on the living room, never on a bedroom.
        let hub = if l != none { 1u32 << l } else { 0 };
        let shut = live
            .iter()
            .any(|&i| !m(i).hall && (m(i).beside & hub == 0 || i == l));
        if shut {
            continue;
        }
        for &b in &baths {
            for &k in &kitchens {
                if (l != none && (l == b || l == k)) || (b != none && b == k) {
                    continue;
                }
                let mut sum = base;
                if l != none {
                    sum += table[l][0];
                }
                sum += match b {
                    b if b != none => table[b][3],
                    _ if net > 16.0 => 130.0,
                    _ => 40.0,
                };
                if cooks {
                    sum += match k {
                        k if k != none => table[k][2],
                        // Smaller homes cook in a corner of the living room.
                        _ if brief.holds == Holds::Day => 45.0,
                        _ => (1.3 * (net - OPEN_PLAN)).clamp(0.0, 60.0),
                    };
                }
                let limit = best.as_ref().map_or(most, |b| b.0.min(most));
                // The sums round differently, hence the margin.
                let taken = [l, b, k].into_iter().filter(|&i| i != none);
                let rest = others - taken.map(other_least).sum::<f64>();
                if sum >= limit || sum + rest - 1e-6 >= limit {
                    continue;
                }
                let (mut beds, mut dining, mut study, mut store) = (0, 0, 0, 0);
                let mut other = |i: usize| {
                    let t = &table[i];
                    let (cost, kind) = match brief.holds {
                        Holds::Day if dining == 0 => (t[4], Kind::Dining),
                        Holds::Day => (t[5] + 4.0 * f64::from(study), Kind::Study),
                        _ if beds < want => (t[1], Kind::Bed),
                        // With beds enough a large home has other rooms.
                        Holds::Whole if dining == 0 && t[4] < t[1] + 26.0 => (t[4], Kind::Dining),
                        _ => (t[5] + 6.0 + 4.0 * f64::from(study), Kind::Study),
                    };
                    let (cost, kind) = if cost <= t[6] {
                        (cost, kind)
                    } else {
                        (t[6] + 4.0 + 14.0 * f64::from(store), Kind::Store)
                    };
                    beds += i32::from(kind == Kind::Bed);
                    store += i32::from(kind == Kind::Store);
                    dining += i32::from(kind == Kind::Dining);
                    study += i32::from(kind == Kind::Study);
                    (cost, kind)
                };
                let mut kinds = [Kind::Store; MOST_ROOMS + 1];
                for &i in &live {
                    kinds[i] = if i == l {
                        Kind::Living
                    } else if i == b {
                        Kind::Bath
                    } else if i == k {
                        Kind::Kitchen
                    } else {
                        let (cost, kind) = other(i);
                        sum += cost;
                        kind
                    };
                }
                sum += match brief.holds {
                    Holds::Day => 6.0 * f64::from(study),
                    _ => {
                        // The larger the home, the odder it is without a bedroom.
                        let least = if want > 0 && beds == 0 {
                            60.0 + (1.5 * (net - OPEN_PLAN)).clamp(0.0, 60.0)
                        } else {
                            0.0
                        };
                        28.0 * f64::from((want - beds).max(0)) + least
                    }
                };
                // The living room is the largest and has the most light.
                let main = match (living_hall, l) {
                    (Some(size), _) => Some(size),
                    (None, l) if l != none => Some((m(l).cells, m(l).light)),
                    _ => None,
                };
                if let Some((cells, light)) = main {
                    let others = live.iter().filter(|&&i| i != l).map(|&i| m(i));
                    let (big, bright) =
                        others.fold((0, 0), |(c, l), o| (c.max(o.cells), l.max(o.light)));
                    sum += 2.0 * f64::from((big - cells).clamp(0, 15))
                        + 3.0 * f64::from((bright - light).clamp(0, 6));
                }
                // Water runs through one wall.
                if b != none && k != none && m(b).beside & (1 << k) == 0 {
                    sum += 14.0;
                }
                if sum < limit {
                    best = Some((sum, kinds[..n].to_vec()));
                }
            }
        }
    }
    best
}

/// The door of a room: at the end of its wall, so that the rest takes furniture; a living
/// room's in the middle. Not where the way in or a window is.
fn door(site: &Site, label: &[u8], room: usize, from: u8, middle: bool) -> Option<Door> {
    let (w, h) = (site.w as i32, site.h as i32);
    let get = |x: i32, z: i32| {
        if x < 0 || z < 0 || x >= w || z >= h {
            OUT
        } else {
            label[(z * w + x) as usize]
        }
    };
    let id = room as u8;
    let mut fits: Vec<(i32, Door)> = Vec::new();
    for z in 0..h {
        for x in 0..w {
            if get(x, z) != WALL {
                continue;
            }
            for into in DIRS {
                let (a, b) = ((x - into.0, z - into.1), (x + into.0, z + into.1));
                if get(a.0, a.1) != from || get(b.0, b.1) != id {
                    continue;
                }
                // How far the room runs on either side of the door.
                let t = (into.1, into.0);
                let run = |s: i32| {
                    (1..)
                        .take_while(|k| get(b.0 + t.0 * s * k, b.1 + t.1 * s * k) == id)
                        .count() as i32
                };
                let end = run(1).min(run(-1));
                fits.push((
                    if middle { -end } else { end },
                    Door {
                        at: (z * w + x) as usize,
                        from: (from != HALL).then_some(from.into()),
                        room,
                    },
                ));
            }
        }
    }
    fits.into_iter()
        .min_by_key(|(score, d)| (*score, d.at))
        .map(|f| f.1)
}

#[cfg(test)]
pub fn picture(site: &Site, plan: &Plan) -> String {
    let mut out = String::new();
    for z in 0..site.h {
        for x in 0..site.w {
            let i = z * site.w + x;
            out.push(match plan.label[i] {
                OUT => ' ',
                WALL if plan.doors.iter().any(|d| d.at == i) => '+',
                WALL => '#',
                HALL if site.way[i] => 'E',
                HALL if plan.hall_is_living => 'l',
                HALL => '.',
                r => match plan.kinds[r as usize] {
                    Kind::Living => 'l',
                    Kind::Bed => 'b',
                    Kind::Kitchen => 'k',
                    Kind::Bath => 'w',
                    Kind::Dining => 'd',
                    Kind::Study => 's',
                    Kind::Store => 'o',
                },
            });
            if site.light[i] {
                let c = out.pop().unwrap().to_ascii_uppercase();
                out.push(c);
            }
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A bare floor with windows over some sides (north, south, west, east) and a way in.
    #[allow(clippy::needless_range_loop)]
    fn site(w: usize, h: usize, sides: &str, way: (usize, usize), holds: Holds) -> Site {
        let n = w * h;
        let mut light = vec![false; n];
        for i in 0..n {
            let (x, z) = (i % w, i / w);
            light[i] = (sides.contains('n') && z == 0 && x % 4 != 0)
                || (sides.contains('s') && z == h - 1 && x % 4 != 0)
                || (sides.contains('w') && x == 0 && z % 4 != 0)
                || (sides.contains('e') && x == w - 1 && z % 4 != 0);
        }
        let mut in_by = vec![false; n];
        in_by[way.1 * w + way.0] = true;
        Site {
            w,
            h,
            floor: vec![true; n],
            light,
            free: in_by.clone(),
            way: in_by,
            wet: vec![false; n],
            stair: vec![false; n],
            holds,
            kitchen: true,
            seed: 7,
        }
    }

    #[test]
    fn homes_of_every_size_are_lit_and_reached() {
        for (w, h, sides, way, holds) in [
            (10, 6, "s", (5, 0), Holds::Whole),
            (10, 7, "s", (1, 0), Holds::Whole),
            (12, 9, "ns", (0, 4), Holds::Whole),
            (8, 9, "ns", (0, 4), Holds::Whole),
            (6, 6, "s", (2, 0), Holds::Whole),
            (8, 8, "s", (4, 0), Holds::Whole),
            (15, 10, "ns", (0, 5), Holds::Whole),
            (10, 7, "ns", (4, 6), Holds::Night),
            (10, 7, "ns", (4, 6), Holds::Day),
            (14, 9, "nsew", (6, 8), Holds::Night),
            (14, 9, "nsew", (6, 8), Holds::Day),
            (14, 9, "nsew", (6, 8), Holds::Whole),
        ] {
            let s = site(w, h, sides, way, holds);
            let p = draw(&s).expect("a plan");
            println!(
                "{w}x{h} {sides} {holds:?} cost {:.0}\n{}",
                p.cost,
                picture(&s, &p)
            );
            for (r, k) in p.kinds.iter().enumerate() {
                let lit = (0..w * h).any(|i| p.label[i] == r as u8 && s.light[i]);
                if matches!(k, Kind::Living | Kind::Bed) {
                    assert!(lit, "{k:?} in the dark");
                }
                assert!(p.doors.iter().any(|d| d.room == r), "{k:?} with no door");
            }
            let wall = |x: usize, z: usize| p.label[z * w + x] == WALL;
            let thick =
                (0..w - 2).any(|x| (0..h - 2).any(|z| (0..9).all(|k| wall(x + k % 3, z + k / 3))));
            assert!(!thick, "a wall three thick\n{}", picture(&s, &p));
        }
    }

    #[test]
    fn one_seed_draws_one_plan_and_another_seed_another() {
        let a = site(13, 9, "ns", (0, 4), Holds::Whole);
        let mut b = a.clone();
        b.seed = 8;
        let label = |s: &Site| draw(s).expect("a plan").label;
        assert_eq!(label(&a), label(&a));
        assert_ne!(label(&a), label(&b));
    }

    #[test]
    fn a_bath_goes_over_the_one_below() {
        let mut s = site(12, 9, "ns", (0, 4), Holds::Whole);
        let below = draw(&s).expect("a plan");
        let piped = |p: &Plan| -> Vec<bool> {
            let wet = |l: u8| {
                let kind = p.kinds.get(usize::from(l));
                matches!(kind, Some(Kind::Bath | Kind::Kitchen))
            };
            p.label.iter().map(|&l| wet(l)).collect()
        };
        s.wet = piped(&below);
        s.seed = 99;
        let above = draw(&s).expect("a plan");
        let over = piped(&above);
        let stacked = over.iter().zip(&s.wet).filter(|(&a, &b)| a && b).count();
        let all = over.iter().filter(|&&a| a).count();
        assert!(stacked * 2 > all, "{}", picture(&s, &above));
    }
}
