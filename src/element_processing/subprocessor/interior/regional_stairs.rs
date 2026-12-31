//! Stairs between storeys, for homes and everything else that has more than one (`rooms.stair`).
//!
//! One step a cell, each facing the way one arrives, with three free rows over every step: a
//! player climbs them without a jump. Steps run round a ring of cells, which leaves that room
//! for any storey height from a ring of four on, or straight along a wall. Where neither fits,
//! a ladder climbs between two storeys. All of it is chosen from the outline, never from the
//! world, so the jobs that share a building agree.

use super::canvas::Wood;
use super::*;
use crate::regional_style::{Age, Field, Place, Regional};
use fnv::FnvHashMap;
use std::cell::OnceCell;
use std::hash::{Hash, Hasher};
use std::sync::{LazyLock, Mutex};

type Cell2 = (i32, i32);

/// Free rows over a step from which one climbs on: the head is over the next one already.
const HEAD: i32 = 3;
/// Fewer cells cut off by another outline stay without a stair.
const PIECE_MIN_CELLS: usize = 12;
/// Candidates walked through before a shape is given up.
const TRIES: usize = 300;
/// Storeys from which the stair runs round a lift shaft.
const LIFT_STOREYS: usize = 9;
/// Floor of a storey from which its stair is walled in, homes aside.
const BOXED_MIN_CELLS: usize = 110;
/// Floor of a block with flats on either side of its stair.
const OFF_STAIR_MIN_CELLS: usize = 90;

/// A set of cells inside the building's bounds.
#[derive(Clone, PartialEq, Hash)]
struct Grid {
    min: Cell2,
    w: i32,
    h: i32,
    bits: Vec<bool>,
}

impl Grid {
    fn new(cells: &[Cell2]) -> Self {
        let x = cells.iter().map(|c| c.0);
        let z = cells.iter().map(|c| c.1);
        let min = (x.clone().min().unwrap_or(0), z.clone().min().unwrap_or(0));
        let (w, h) = (
            x.max().unwrap_or(-1) - min.0 + 1,
            z.max().unwrap_or(-1) - min.1 + 1,
        );
        Self {
            min,
            w,
            h,
            bits: vec![false; (w * h) as usize],
        }
    }
    fn at(&self, c: Cell2) -> Option<usize> {
        let (x, z) = (c.0 - self.min.0, c.1 - self.min.1);
        (x >= 0 && z >= 0 && x < self.w && z < self.h).then_some((z * self.w + x) as usize)
    }
    fn has(&self, c: Cell2) -> bool {
        self.at(c).is_some_and(|i| self.bits[i])
    }
    fn set(&mut self, c: Cell2, on: bool) {
        if let Some(i) = self.at(c) {
            self.bits[i] = on;
        }
    }
    fn cells(&self) -> impl Iterator<Item = Cell2> + '_ {
        (0..self.h)
            .flat_map(move |z| (0..self.w).map(move |x| (x, z)))
            .filter(|&(x, z)| self.bits[(z * self.w + x) as usize])
            .map(|(x, z)| (x + self.min.0, z + self.min.1))
    }
    fn count(&self) -> usize {
        self.bits.iter().filter(|&&b| b).count()
    }
    /// The cells one walks to from `from`, itself among them.
    fn walk(&self, from: Cell2) -> Grid {
        let mut seen = Grid {
            bits: vec![false; self.bits.len()],
            ..*self
        };
        let Some(start) = self.at(from).filter(|&i| self.bits[i]) else {
            return seen;
        };
        let (w, len) = (self.w as usize, self.bits.len());
        seen.bits[start] = true;
        // Places in `bits`, each with its column.
        let mut todo = Vec::with_capacity(64);
        todo.push((start, start % w));
        while let Some((i, x)) = todo.pop() {
            let mut go = |i: usize, x: usize| {
                if self.bits[i] && !seen.bits[i] {
                    seen.bits[i] = true;
                    todo.push((i, x));
                }
            };
            if x > 0 {
                go(i - 1, x - 1);
            }
            if x + 1 < w {
                go(i + 1, x + 1);
            }
            if i >= w {
                go(i - w, x);
            }
            if i + w < len {
                go(i + w, x);
            }
        }
        seen
    }
}

/// The parts of a storey's floor one cannot walk between: the part of each cell, from 1, and
/// how many cells each part has.
struct Parts {
    of: Vec<u32>,
    cells: Vec<usize>,
}

impl Parts {
    fn new(floor: &Grid) -> Self {
        let (mut of, mut cells) = (vec![0; floor.bits.len()], vec![0]);
        for c in floor.cells() {
            let at = floor.at(c).expect("a cell of the grid");
            if of[at] == 0 {
                let part = floor.walk(c);
                for (of, _) in of.iter_mut().zip(&part.bits).filter(|(_, &on)| on) {
                    *of = cells.len() as u32;
                }
                cells.push(part.count());
            }
        }
        Self { of, cells }
    }
}

fn add(a: Cell2, d: Cell2) -> Cell2 {
    (a.0 + d.0, a.1 + d.1)
}
fn sub(a: Cell2, b: Cell2) -> Cell2 {
    (a.0 - b.0, a.1 - b.1)
}

/// A stair block: its cell, its row and the way one climbs over it; `flat` is a full block of
/// a half landing.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Step {
    cell: Cell2,
    row: i32,
    dir: Cell2,
    flat: bool,
}

/// What a way up needs of one storey.
#[derive(Clone, Default, Debug, PartialEq)]
struct Taken {
    /// Under or over the steps: nothing stands or walks here.
    closed: Vec<Cell2>,
    /// Where one comes up or starts, and the cell before it: stays empty.
    kept: Vec<Cell2>,
    /// Where the storey is entered from below, then where it is left, each with the way into
    /// the room.
    ways: Vec<(Cell2, Cell2)>,
    /// Walls round the stair.
    boxed: Vec<Cell2>,
}

/// One way up through some of the storeys, `from` the lowest of them.
#[derive(Clone)]
struct Way {
    from: usize,
    steps: Vec<Step>,
    /// Cells to open besides those over the steps, with their row.
    open: Vec<(Cell2, i32)>,
    /// The middle of a ring, closed from the lowest floor to the highest.
    core: Vec<Cell2>,
    ladder: Option<(Cell2, Cell2)>,
    taken: Vec<Taken>,
    hall: Option<Hall>,
}

/// All ways up in a building.
pub(super) struct Stairs {
    ways: Vec<Way>,
    /// Rows of the floors one can reach, as in the request.
    levels: Vec<i32>,
    /// Highest free row of the last of them.
    top: i32,
    walls: Vec<Cell2>,
    tread: Block,
    /// The half landings.
    flat: Block,
    rail: Block,
    core: Block,
    /// No door leads in from the ground, as in a part raised off it.
    no_door: bool,
    halls: Vec<Hall>,
}

#[derive(Clone, Copy, PartialEq, Debug, Hash)]
enum Shape {
    Ring(i32, i32),
    Straight,
    /// Up one lane to a half landing and back down the other lane's line, so that every storey
    /// is entered and left at the same end.
    Switchback,
    /// The same with a lane two wide in the middle and one back on either side.
    Grand,
}

/// Where a shape goes: a ring's corner, its turn and the step it starts from, or the upper end
/// of a straight flight.
#[derive(Clone, Copy)]
enum Spot {
    Ring {
        corner: Cell2,
        turned: bool,
        first: usize,
        back: bool,
        dir: Cell2,
    },
    Straight {
        end: Cell2,
        dir: Cell2,
    },
    /// The landing's cell before the outermost lane, the way up and the way to the other lanes.
    Lanes {
        at: Cell2,
        dir: Cell2,
        side: Cell2,
    },
}

/// The way up a building: its steps, and the cells before a first step, each with its storey
/// and the way to the step.
type Climb = (Vec<Step>, Vec<(usize, Cell2, Cell2)>);

/// The cells of a ring of `a` by `b` in walking order, and those it goes round.
fn ring(a: i32, b: i32, corner: Cell2, turned: bool) -> (Vec<Cell2>, Vec<Cell2>) {
    let mut out: Vec<Cell2> = (0..a).map(|x| (x, 0)).collect();
    out.extend((1..b).map(|z| (a - 1, z)));
    out.extend((0..a - 1).rev().map(|x| (x, b - 1)));
    out.extend((1..b - 1).rev().map(|z| (0, z)));
    let core = (1..a - 1).flat_map(|x| (1..b - 1).map(move |z| (x, z)));
    let place = |(x, z): Cell2| add(corner, if turned { (z, x) } else { (x, z) });
    (
        out.into_iter().map(place).collect(),
        core.map(place).collect(),
    )
}

/// The cell of step `k`, from 1 on, of a ring walked from `first`.
fn step_cell(cells: &[Cell2], first: usize, back: bool, k: i32) -> Cell2 {
    let n = cells.len();
    let k = (k - 1).rem_euclid(n as i32) as usize;
    cells[if back { first + n - k } else { first + k } % n]
}

/// The shapes to try, the wanted one first.
fn shapes(look: &Regional, home: bool, grand: bool, storeys: usize) -> Vec<Shape> {
    use Shape::{Grand, Ring, Straight, Switchback};
    let mut out = match regional_rooms::word(look, Field::RoomsStair) {
        _ if grand => vec![Grand, Switchback, Ring(4, 2)],
        Some("open_well") => vec![Ring(3, 3), Ring(4, 2)],
        // A stair outside is the yard's; inside it runs along a wall as that one would.
        Some("straight" | "outside") if storeys <= 4 => vec![Straight],
        _ if home => vec![Switchback],
        _ if storeys >= LIFT_STOREYS => vec![Ring(3, 3), Switchback, Ring(4, 2)],
        _ => vec![Switchback, Ring(4, 2)],
    };
    for s in [Ring(3, 2), Ring(2, 2)] {
        if !out.contains(&s) {
            out.push(s);
        }
    }
    out
}

/// Columns of the floor from front to back that hold a stair, its landings and a way past it:
/// the hall behind the door, the same on every storey. `x`: they are columns along x.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Hall {
    pub lo: i32,
    pub hi: i32,
    pub x: bool,
    /// Flats open onto it, not the rooms of one home.
    pub shared: bool,
}

impl Hall {
    fn along(self, c: Cell2) -> i32 {
        if self.x {
            c.0
        } else {
            c.1
        }
    }
    fn has(self, c: Cell2) -> bool {
        (self.lo..=self.hi).contains(&self.along(c))
    }
}

/// The corridor of the storeys, rooms on it: its rows across the building.
#[derive(Clone, Copy, Hash)]
struct Aisle {
    lo: i32,
    hi: i32,
    /// It runs along x.
    x: bool,
}

impl Aisle {
    /// Of the storeys with a corridor the topmost, as the ground floor may hold a lobby or shops.
    fn of(req: &InteriorRequest, look: &Regional, flats: bool, storeys: usize) -> Option<Self> {
        let ((x0, z0), (x1, z1)) = req.bounds;
        let x = x1 - x0 >= z1 - z0;
        let (c0, c1) = if x { (z0, z1) } else { (x0, x1) };
        let floor = storeys - 1;
        let units = req.plan.floors.get(floor).or(req.plan.floors.last())?;
        let [unit] = units.as_slice() else {
            return None;
        };
        let depth = match unit.use_ {
            Use::Home if flats && req.footprint.len() >= homes::FLATS_MIN_CELLS => {
                homes::flat_depth(c1 - c0 + 1)
            }
            Use::Home => None,
            Use::Office if regional_civic::is_town_hall(req.tags) => Some(regional_civic::OFFICE),
            Use::Office if !req.abandoned => commerce::cellular(look, floor),
            use_ => civic::room_depth(use_, floor),
        }?;
        let (lo, hi) = canvas::corridor_rows(c0, c1, depth)?;
        Some(Self { lo, hi, x })
    }
    fn has(self, c: Cell2) -> bool {
        (self.lo..=self.hi).contains(&if self.x { c.1 } else { c.0 })
    }

    /// Best with its foot at the corridor, climbing away from it across from a door.
    fn score(self, doors: &[Entry], cells: &[Cell2], start: Cell2, dir: Cell2) -> i32 {
        if !self.has(start) || cells.iter().any(|&c| self.has(c)) {
            return -40;
        }
        let along = |c: Cell2| if self.x { c.0 } else { c.1 };
        let door = doors.iter().map(|e| {
            let facing = if e.inward == dir { 6 } else { 0 };
            facing - 2 * (along(e.cell) - along(start)).abs()
        });
        let away = if (dir.0 == 0) == self.x { 20 } else { 0 };
        away + door.max().unwrap_or(0).max(-40)
    }
}

/// What makes one spot of a stair better than another: the doors it serves and the extent of
/// the floor round it.
struct Setting {
    doors: Vec<Entry>,
    lo: Cell2,
    hi: Cell2,
    aisle: Option<Aisle>,
    /// Where the stair from below ends.
    goal: Option<Cell2>,
    /// Rows behind a street door the flight stays off.
    clear: i32,
}

impl Setting {
    /// The score of a stair on `cells`, `walls` of whose sides stand against one, and the hall it stands in. Best where one door leads
    /// straight to a flight that climbs away from it, along a wall, with room for rooms on
    /// either side of the hall.
    fn score(&self, walls: i32, cells: &[Cell2], start: Cell2, dir: Cell2) -> (i32, Option<Hall>) {
        if let Some(goal) = self.goal {
            let far = (goal.0 - start.0).abs() + (goal.1 - start.1).abs();
            return (walls - 3 * far, None);
        }
        // Steps short of the free floor wanted behind a street door.
        let away = |c: Cell2, d: Cell2| (c.0 - d.0).abs() + (c.1 - d.1).abs();
        let doors = self.doors.iter().map(|e| e.cell);
        let closest = doors
            .flat_map(|d| cells.iter().map(move |&c| away(c, d)))
            .min();
        let walls = walls - 3 * (self.clear - closest.unwrap_or(self.clear)).max(0);
        if let Some(aisle) = self.aisle {
            return (walls + aisle.score(&self.doors, cells, start, dir), None);
        }
        let by_door = self
            .doors
            .iter()
            .map(|e| self.by_door(e, cells, start, dir))
            .max_by_key(|d| d.0);
        if let Some((score, hall)) = by_door {
            return (score + walls, Some(hall));
        }
        let middle = ((self.lo.0 + self.hi.0) / 2, (self.lo.1 + self.hi.1) / 2);
        let far = (middle.0 - start.0).abs() + (middle.1 - start.1).abs();
        (walls * 2 - far.min(40), None)
    }

    fn by_door(&self, e: &Entry, cells: &[Cell2], start: Cell2, dir: Cell2) -> (i32, Hall) {
        let mut hall = Hall {
            lo: 0,
            hi: 0,
            x: e.inward.0 == 0,
            shared: false,
        };
        let (from, to) = (hall.along(self.lo), hall.along(self.hi));
        let (lo, hi) = (
            cells.iter().map(|&c| hall.along(c)).min().unwrap_or(0),
            cells.iter().map(|&c| hall.along(c)).max().unwrap_or(0),
        );
        let ends = [hall.along(start), hall.along(e.cell)];
        hall.lo = lo.min(ends[0]).min(ends[1]);
        hall.hi = hi.max(ends[0]).max(ends[1]);
        if (hall.lo, hall.hi) == (lo, hi) {
            // A free column to pass by, on the side with more floor.
            if to - hi > lo - from {
                hall.hi += 1;
            } else {
                hall.lo -= 1;
            }
        }
        let depth = (start.0 - e.cell.0) * e.inward.0 + (start.1 - e.cell.1) * e.inward.1;
        // A strip too narrow for a room is lost.
        let lost = |w: i32| if (1..4).contains(&w) { 8 + 2 * w } else { 0 };
        let onwards = if dir == e.inward { 6 } else { 0 };
        // Behind the door comes free floor first.
        let near = if depth < 1 {
            12 - 4 * depth
        } else {
            (depth - 2 - self.clear).max(0) * 2
        };
        let wide = (hall.hi - hall.lo - 2).max(0) * 4;
        let score = onwards - near - wide - lost(hall.lo - from) - lost(to - hall.hi);
        (score, hall)
    }
}

/// What the search works on.
struct Site<'a> {
    levels: &'a [i32],
    /// Floor one can walk on, storey by storey.
    free: Vec<Grid>,
    /// The parts each storey's floor is in, worked out when first asked for.
    parts: Vec<OnceCell<Parts>>,
    /// Cells of each storey no stair may stand on: inside doors and at other stairs.
    held: Vec<Vec<Cell2>>,
    /// Where each storey is entered.
    entered: Vec<Vec<Cell2>>,
    home: bool,
    /// Storeys whose stair is walled in.
    boxed: Vec<bool>,
    /// Flats lie on either side of the stair along the building, which runs along x or not.
    beside: Option<bool>,
    /// The street doors.
    doors: Vec<Entry>,
    /// The stair stands in a hall of its own where one fits.
    halled: bool,
    aisle: Option<Aisle>,
    /// Where the stair from below ends, for the next one up to start beside it.
    goal: Option<Cell2>,
    /// The stair is for a piece of floor cut off from the street doors.
    cut_off: bool,
    /// Nothing but a ladder is left: every spot is tried, and a stair may shut off a corner.
    narrow: bool,
}

impl Site<'_> {
    /// Whether stop `k` of the way takes the same of the same floor as the one below: checked once.
    fn as_below(&self, way: &Way, k: usize) -> bool {
        k > 1
            && way.taken[k] == way.taken[k - 1]
            && self.free[way.from + k] == self.free[way.from + k - 1]
    }

    /// Whether every storey of the way can still be walked: from a door to the first step, from
    /// each step out to the next start, and over all but odd corners of the floor.
    fn walkable(&self, way: &Way) -> bool {
        way.taken.iter().enumerate().all(|(k, taken)| {
            if self.as_below(way, k) {
                return true;
            }
            let whole = &self.free[way.from + k];
            let mut rest = whole.clone();
            let mut shut = 0;
            for &c in taken.closed.iter().chain(&taken.boxed) {
                shut += usize::from(rest.has(c));
                rest.set(c, false);
            }
            let first = taken.ways[0].0;
            if !taken.ways.iter().all(|w| rest.has(add(w.0, w.1))) {
                return false;
            }
            let parts = self.parts[way.from + k].get_or_init(|| Parts::new(whole));
            let part = |c: Cell2| whole.at(c).map_or(0, |i| parts.of[i]);
            let piece = part(first);
            let seen = rest.walk(first);
            let (all, left) = (parts.cells[piece as usize], seen.count());
            let entered: Vec<Cell2> = self.entered[way.from + k]
                .iter()
                .copied()
                .filter(|&d| !self.cut_off || piece != 0 && part(d) == piece)
                .collect();
            left >= 2
                && all <= shut + left + if self.narrow { all / 5 } else { 2 }
                && taken.ways.iter().all(|w| seen.has(w.0))
                && (k > 0 || entered.is_empty() || entered.iter().any(|&d| seen.has(d)))
        })
    }

    /// A piece of storey `i` worth a stair that none of `ways` arrives in.
    fn unserved(&self, ways: &[Way], i: usize, tried: &Grid) -> Option<Grid> {
        let mut rest = self.free[i].clone();
        let arrive = ways.iter().filter(|w| w.from < i);
        for (cell, _) in arrive
            .filter_map(|w| w.taken.get(i - w.from))
            .flat_map(|t| &t.ways)
        {
            for c in rest.walk(*cell).cells() {
                rest.set(c, false);
            }
        }
        loop {
            let first = rest.cells().next()?;
            let piece = rest.walk(first);
            if piece.count() >= PIECE_MIN_CELLS && !tried.has(first) {
                return Some(piece);
            }
            for c in piece.cells() {
                rest.set(c, false);
            }
        }
    }

    /// Whether one walks from the door to the stair and past it without leaving the hall, and
    /// a room is left beside it.
    fn hall_open(&self, way: &Way) -> bool {
        let Some(hall) = way.hall else {
            return true;
        };
        let beside = way.taken.iter().enumerate().all(|(k, _)| {
            if k > 0 && self.free[way.from + k] == self.free[way.from + k - 1] {
                return true;
            }
            let cells = self.free[way.from + k].cells();
            cells.filter(|&c| !hall.has(c)).count() >= 12
        });
        beside
            && way.taken.iter().enumerate().all(|(k, taken)| {
                if self.as_below(way, k) {
                    return true;
                }
                let storey = way.from + k;
                let mut rest = self.free[storey].clone();
                for c in self.free[storey].cells() {
                    if !hall.has(c) || taken.closed.contains(&c) {
                        rest.set(c, false);
                    }
                }
                let seen = rest.walk(taken.ways[0].0);
                let entered = &self.entered[storey];
                taken.ways.iter().all(|w| seen.has(w.0))
                    && (k > 0 || entered.is_empty() || entered.iter().any(|&d| seen.has(d)))
            })
    }

    /// The way off a cell into the open, `on` first; none where all sides are shut.
    fn off(
        &self,
        storey: usize,
        cell: Cell2,
        on: Cell2,
        shut: &dyn Fn(Cell2) -> bool,
    ) -> Option<Cell2> {
        let free = |c: Cell2| self.free[storey].has(c) && !shut(c);
        [on, (-on.1, on.0), (on.1, -on.0)]
            .into_iter()
            .filter(|&d| free(add(cell, d)))
            .rev()
            .max_by_key(|&d| {
                let n = add(cell, d);
                DIRS.iter().filter(|&&e| free(add(n, e))).count()
            })
    }

    /// What a run of steps takes from every storey it passes; `None` where one cannot leave it.
    /// `starts` are the cells before a first step, each with its storey and the way to the step.
    fn way(
        &self,
        from: usize,
        steps: Vec<Step>,
        starts: &[(usize, Cell2, Cell2)],
        core: Vec<Cell2>,
        hall: Option<Hall>,
    ) -> Option<Way> {
        let last = steps.last()?.row;
        let to = self.levels.iter().position(|&l| l == last)?;
        let open: Vec<(Cell2, i32)> = starts
            .iter()
            .flat_map(|&(i, cell, _)| (1..=HEAD).map(move |r| (cell, self.levels[i] + r)))
            .collect();
        let mut taken = Vec::new();
        for i in from..=to {
            let floor = self.levels[i];
            let exits: Vec<&Step> = steps.iter().filter(|s| s.row == floor && !s.flat).collect();
            let mut t = Taken {
                closed: core.clone(),
                ..Default::default()
            };
            let shut = steps
                .iter()
                .filter(|s| {
                    let hole = s.row < floor && s.row + HEAD >= floor;
                    let over = i < to && s.row > floor && s.row <= self.levels[i + 1];
                    hole || over
                })
                .map(|s| s.cell)
                .chain(open.iter().filter(|o| o.1 == floor).map(|o| o.0));
            for c in shut {
                if exits.iter().all(|s| s.cell != c) && !t.closed.contains(&c) {
                    t.closed.push(c);
                }
            }
            let mut ways: Vec<(Cell2, Cell2)> = Vec::new();
            ways.extend(exits.iter().map(|s| (s.cell, s.dir)));
            ways.extend(
                starts
                    .iter()
                    .filter(|s| s.0 == i)
                    .map(|&(_, cell, dir)| (cell, (-dir.0, -dir.1))),
            );
            for (cell, on) in ways {
                let out = self.off(i, cell, on, &|c| {
                    t.closed.contains(&c) || hall.is_some_and(|h| !h.has(c))
                })?;
                t.kept.extend([cell, add(cell, out)]);
                t.ways.push((cell, out));
            }
            taken.push(t);
        }
        Some(Way {
            from,
            steps,
            open,
            core,
            ladder: None,
            taken,
            hall,
        })
    }

    /// The best way of one shape from storey `a` up to `b`, inside `area`.
    fn search(
        &self,
        shape: Shape,
        (a, b): (usize, usize),
        area: &dyn Fn(Cell2) -> bool,
    ) -> Option<Way> {
        let mut common = self.free[a].clone();
        for g in &self.free[a + 1..=b] {
            for (bit, other) in common.bits.iter_mut().zip(&g.bits) {
                *bit &= other;
            }
        }
        let room = common.cells().filter(|&c| area(c)).count();
        if room < least(shape, self.levels[a + 1] - self.levels[a]) {
            return None;
        }
        let mut site = common.clone();
        for &c in self.held[a..=b].iter().flatten() {
            site.set(c, false);
        }
        let place = self.setting(&common, area, a);
        let mut spots: Vec<(i32, Spot, Option<Hall>)> = Vec::new();
        for corner in site.cells().filter(|&c| area(c)) {
            match shape {
                Shape::Ring(w, d) => {
                    for turned in [false, true] {
                        if turned && w == d {
                            continue;
                        }
                        let (cells, core) = ring(w, d, corner, turned);
                        if !cells.iter().chain(&core).all(|&c| site.has(c)) {
                            continue;
                        }
                        let walls = walls(&cells, &common);
                        for first in 0..cells.len() {
                            for back in [false, true] {
                                let cell = step_cell(&cells, first, back, 1);
                                let on = sub(step_cell(&cells, first, back, 2), cell);
                                // Straight onto the first step, or from its side.
                                let start = [on, (-on.1, on.0), (on.1, -on.0)]
                                    .into_iter()
                                    .map(|dir| (dir, sub(cell, dir)))
                                    .find(|(_, s)| self.free[a].has(*s) && !cells.contains(s));
                                if let Some((dir, start)) = start {
                                    let (score, hall) = place.score(walls, &cells, start, on);
                                    spots.push((
                                        score + i32::from(dir == on),
                                        Spot::Ring {
                                            corner,
                                            turned,
                                            first,
                                            back,
                                            dir,
                                        },
                                        hall,
                                    ));
                                }
                            }
                        }
                    }
                }
                Shape::Straight => {
                    for dir in DIRS {
                        let (steps, starts) = self.flights(corner, dir, (a, b));
                        let cells: Vec<Cell2> = steps.iter().map(|s| s.cell).collect();
                        if cells.iter().all(|&c| site.has(c))
                            && starts.iter().all(|s| self.free[s.0].has(s.1))
                        {
                            let walls = walls(&cells, &common);
                            let (score, hall) = place.score(walls, &cells, starts[0].1, dir);
                            spots.push((score, Spot::Straight { end: corner, dir }, hall));
                        }
                    }
                }
                Shape::Switchback | Shape::Grand => {
                    let end = self.half_way((a, b))?;
                    let (lanes, first) = if shape == Shape::Grand {
                        (4, 1)
                    } else {
                        (2, 0)
                    };
                    for dir in DIRS {
                        for side in [(-dir.1, dir.0), (dir.1, -dir.0)] {
                            let at = |lane: i32, v: i32| {
                                (
                                    corner.0 + side.0 * lane + dir.0 * v,
                                    corner.1 + side.1 * lane + dir.1 * v,
                                )
                            };
                            // All of the landing's end stays free on every storey.
                            let box_of = |v0: i32| {
                                (0..lanes)
                                    .flat_map(move |lane| (v0..=end).map(move |v| at(lane, v)))
                            };
                            if !box_of(0).all(|c| site.has(c)) {
                                continue;
                            }
                            let cells: Vec<Cell2> = box_of(1).collect();
                            let walls = walls(&cells, &common);
                            let (score, hall) = place.score(walls, &cells, at(first, 0), dir);
                            let spot = Spot::Lanes {
                                at: corner,
                                dir,
                                side,
                            };
                            spots.push((score, spot, hall));
                        }
                    }
                }
            }
        }
        spots.sort_by_key(|s| std::cmp::Reverse(s.0));
        // In a hall of its own if one fits, else open in the room behind the door.
        let mut tries = spots
            .iter()
            .take(if self.narrow { usize::MAX } else { TRIES });
        let way = tries
            .clone()
            .filter(|_| self.halled)
            .find_map(|&(_, spot, hall)| self.stand(shape, spot, hall, (a, b)));
        way.or_else(|| tries.find_map(|&(_, spot, _)| self.stand(shape, spot, None, (a, b))))
    }

    /// The way at a spot, if one can walk to it and from it.
    fn stand(
        &self,
        shape: Shape,
        spot: Spot,
        hall: Option<Hall>,
        (a, b): (usize, usize),
    ) -> Option<Way> {
        // In a tower most spots fail on the lowest storeys already.
        if b > a + 2 {
            self.stand(shape, spot, hall, (a, a + 2))?;
        }
        let mut way = match (shape, spot) {
            (
                Shape::Ring(w, d),
                Spot::Ring {
                    corner,
                    turned,
                    first,
                    back,
                    dir,
                },
            ) => {
                let (cells, core) = ring(w, d, corner, turned);
                let start = sub(step_cell(&cells, first, back, 1), dir);
                let mut from = start;
                let steps = (1..=self.levels[b] - self.levels[a])
                    .map(|k| {
                        let cell = step_cell(&cells, first, back, k);
                        let dir = sub(cell, from);
                        from = cell;
                        Step {
                            cell,
                            row: self.levels[a] + k,
                            dir,
                            flat: false,
                        }
                    })
                    .collect();
                self.way(a, steps, &[(a, start, dir)], core, hall)?
            }
            (_, Spot::Straight { end, dir }) => {
                let (steps, starts) = self.flights(end, dir, (a, b));
                self.way(a, steps, &starts, Vec::new(), hall)?
            }
            (_, Spot::Lanes { .. }) => {
                let (steps, starts) = self.lanes(shape, spot, (a, b))?;
                self.way(a, steps, &starts, Vec::new(), hall)?
            }
            _ => return None,
        };
        if !self.walkable(&way) || !self.hall_open(&way) {
            return None;
        }
        if self.boxed[a..=b].contains(&true) {
            let cells: Vec<Cell2> = way.steps.iter().map(|s| s.cell).collect();
            for (k, t) in way.taken.iter_mut().enumerate() {
                if !self.boxed[a + k] {
                    continue;
                }
                t.boxed = self.free[a + k]
                    .cells()
                    .filter(|c| {
                        !cells.contains(c)
                            && !t.closed.contains(c)
                            && !t.kept.contains(c)
                            && !self.held[a + k].contains(c)
                            && cells
                                .iter()
                                .any(|s| (s.0 - c.0).abs() <= 1 && (s.1 - c.1).abs() <= 1)
                    })
                    .collect();
            }
            if !self.walkable(&way) {
                way.taken.iter_mut().for_each(|t| t.boxed.clear());
            }
        }
        Some(way)
    }

    /// Flights over each other in one line, the first arriving at `end` along `dir`, and the
    /// cell before each. Under a low storey the next is set back, or there is no head room.
    fn flights(&self, end: Cell2, dir: Cell2, (a, b): (usize, usize)) -> Climb {
        let at = |k: i32| (end.0 - dir.0 * k, end.1 - dir.1 * k);
        let (mut steps, mut starts, mut shift) = (Vec::new(), Vec::new(), 0);
        for i in a..b {
            let rise = self.levels[i + 1] - self.levels[i];
            if i > a {
                shift += (HEAD + 1 - rise).max(0);
            }
            starts.push((i, at(shift + rise), dir));
            steps.extend((1..=rise).map(|k| Step {
                cell: at(shift + rise - k),
                row: self.levels[i] + k,
                dir,
                flat: false,
            }));
        }
        (steps, starts)
    }

    /// Cells from the landing to the far edge of the half landings; `None` under a storey too low
    /// to turn in.
    fn half_way(&self, (a, b): (usize, usize)) -> Option<i32> {
        let mut rises = self.levels[a..=b].windows(2).map(|w| w[1] - w[0]);
        rises.try_fold(0, |end, rise| {
            (rise > HEAD).then_some(end.max(rise / 2 + 1))
        })
    }

    /// Flights with a half landing over each other: up the first lanes, back over the others.
    /// `None` under a storey too low to turn in.
    #[allow(clippy::needless_range_loop)]
    fn lanes(&self, shape: Shape, spot: Spot, (a, b): (usize, usize)) -> Option<Climb> {
        let Spot::Lanes { at, dir, side } = spot else {
            return None;
        };
        let (up, back): (&[i32], &[i32]) = match shape {
            Shape::Grand => (&[1, 2], &[0, 3]),
            _ => (&[0], &[1]),
        };
        let cell = |lane: i32, v: i32| {
            (
                at.0 + side.0 * lane + dir.0 * v,
                at.1 + side.1 * lane + dir.1 * v,
            )
        };
        let rise = |i: usize| self.levels[i + 1] - self.levels[i];
        let end = self.half_way((a, b))?;
        let (mut steps, mut starts) = (Vec::new(), Vec::new());
        for i in a..b {
            let (base, half, odd) = (self.levels[i], rise(i) / 2, rise(i) % 2);
            let mut put = |lanes: &[i32], v: i32, row: i32, dir: Cell2, flat: bool| {
                steps.extend(lanes.iter().map(|&lane| Step {
                    cell: cell(lane, v),
                    row: base + row,
                    dir,
                    flat,
                }));
            };
            starts.extend(up.iter().map(|&lane| (i, cell(lane, 0), dir)));
            for k in 1..=half {
                put(up, k, k, dir, false);
            }
            // An odd rise takes its last step up onto the landing.
            put(up, half + 1, half + odd, dir, odd == 0);
            put(back, half + 1, half + odd, dir, true);
            for v in half + 2..=end {
                put(&[up, back].concat(), v, half + odd, dir, true);
            }
            for k in 1..=half {
                let down = (-dir.0, -dir.1);
                put(back, half + 1 - k, half + odd + k, down, false);
            }
        }
        Some((steps, starts))
    }

    /// What a stair from storey `a` on is placed by, inside `area`.
    fn setting(&self, common: &Grid, area: &dyn Fn(Cell2) -> bool, a: usize) -> Setting {
        let by_door = a == 0;
        let doors: Vec<Entry> = self
            .doors
            .iter()
            .copied()
            .filter(|e| by_door && area(e.cell))
            .collect();
        let (mut lo, mut hi) = ((i32::MAX, i32::MAX), (i32::MIN, i32::MIN));
        for c in common.cells().filter(|&c| area(c)) {
            lo = (lo.0.min(c.0), lo.1.min(c.1));
            hi = (hi.0.max(c.0), hi.1.max(c.1));
        }
        Setting {
            doors,
            lo,
            hi,
            aisle: self.aisle,
            goal: self.goal,
            // A big hall is seen before its stair.
            clear: if self.halled || common.count() < 200 {
                0
            } else {
                5
            },
        }
    }

    /// A ladder from storey `i` to the next, on a wall that stands in both with a free cell
    /// before it; up the shaft of `below` if there is one.
    fn ladder(&self, i: usize, below: Option<Cell2>, area: &dyn Fn(Cell2) -> bool) -> Option<Way> {
        let (low, high) = (&self.free[i], &self.free[i + 1]);
        let mut found: Vec<(i32, Way)> = Vec::new();
        for c in low.cells().filter(|&c| high.has(c) && area(c)) {
            let held = self.held[i].contains(&c) || self.held[i + 1].contains(&c);
            if held && below != Some(c) {
                continue;
            }
            let side = DIRS.into_iter().find(|&d| {
                let (wall, before) = (add(c, d), sub(c, d));
                !low.has(wall) && !high.has(wall) && low.has(before) && high.has(before)
            });
            let Some(d) = side else { continue };
            let n = (-d.0, -d.1);
            let taken = Taken {
                kept: vec![c, add(c, n)],
                ways: vec![(c, n)],
                ..Default::default()
            };
            let far = self.held[0]
                .iter()
                .map(|e| (e.0 - c.0).abs() + (e.1 - c.1).abs())
                .min()
                .unwrap_or(9)
                .min(9);
            let score = walls(&[c], low) * 4 + far + if below == Some(c) { 40 } else { 0 };
            found.push((
                score,
                Way {
                    from: i,
                    steps: Vec::new(),
                    open: Vec::new(),
                    core: Vec::new(),
                    ladder: Some((c, n)),
                    taken: vec![taken.clone(), taken],
                    hall: None,
                },
            ));
        }
        found.sort_by_key(|f| std::cmp::Reverse(f.0));
        found
            .into_iter()
            .take(TRIES)
            .map(|f| f.1)
            .find(|w| self.walkable(w))
    }

    /// Ways from the lowest storey to the highest inside `area`: one stair as far as it goes,
    /// the next from there. Says whether they reach the top. Without `ladders` they end where no
    /// stair fits.
    fn climb(
        &mut self,
        shapes: &[Shape],
        area: &dyn Fn(Cell2) -> bool,
        ladders: bool,
    ) -> (Vec<Way>, bool) {
        let top = self.levels.len() - 1;
        let (mut a, mut all) = (0, true);
        let mut out: Vec<Way> = Vec::new();
        while a < top {
            self.goal = out.last().map(|w| w.taken[w.taken.len() - 1].ways[0].0);
            // Only storeys over which the floor changes are worth a stop.
            let mut ends: Vec<usize> = (a + 1..=top)
                .rev()
                .filter(|&b| b == top || self.free[b] != self.free[b + 1])
                .take(5)
                .collect();
            if ends.last() != Some(&(a + 1)) {
                ends.push(a + 1);
            }
            let below = out.last().and_then(|w| w.ladder).map(|l| l.0);
            let find = |site: &Self, shapes: &[Shape]| {
                ends.iter()
                    .find_map(|&b| shapes.iter().find_map(|&s| site.search(s, (a, b), area)))
            };
            let mut way = find(self, shapes);
            if way.is_none() && ladders {
                self.narrow = true;
                way = find(self, &[Shape::Ring(3, 2), Shape::Ring(2, 2)]);
                self.narrow = false;
                way = way.or_else(|| self.ladder(a, below, area));
            }
            if way.is_none() && !ladders {
                all = false;
                break;
            }
            let Some(way) = way else {
                (a, all) = (a + 1, false);
                continue;
            };
            for (k, t) in way.taken.iter().enumerate() {
                let i = way.from + k;
                for &c in t.closed.iter().chain(&t.boxed) {
                    self.free[i].set(c, false);
                    self.parts[i].take();
                }
                self.held[i].extend(&t.kept);
                if k > 0 {
                    self.entered[i].push(t.ways[0].0);
                }
            }
            a += way.taken.len() - 1;
            out.push(way);
        }
        self.goal = None;
        (out, all)
    }
}

/// Whether the main stair is one to be seen: of a school, a library, a museum or a town hall.
fn grand(req: &InteriorRequest) -> bool {
    let ground = req.plan.floors.first().and_then(|units| units.first());
    ground.is_some_and(|u| matches!(u.use_, Use::School | Use::Library | Use::Museum))
        || regional_civic::is_town_hall(req.tags)
}

/// Floor a storey needs before it gives a stair of this shape its cells.
fn least(shape: Shape, rise: i32) -> usize {
    match shape {
        Shape::Ring(2, 2) => 14,
        Shape::Ring(3, 2) => 21,
        Shape::Ring(4, 2) => 44,
        Shape::Ring(..) => 80,
        Shape::Switchback => 40,
        Shape::Grand => 110,
        Shape::Straight => 4 * rise as usize,
    }
}

/// `c`, or where a door's cell lies in a patch the lining of a slanted wall cuts off, the
/// nearest cell of the floor next to it.
fn into_floor(floor: &Grid, c: Cell2) -> Cell2 {
    let own = floor.walk(c).count();
    if own >= least(Shape::Switchback, 0) {
        return c;
    }
    let away = |n: Cell2| (n.0 - c.0).abs() + (n.1 - c.1).abs();
    let mut near: Vec<Cell2> = floor.cells().filter(|&n| away(n) <= 5).collect();
    near.sort_by_key(|&n| (away(n), n));
    near.into_iter()
        .find(|&n| floor.walk(n).count() > own * 2)
        .unwrap_or(c)
}

/// Sides of the cells that stand against a wall.
fn walls(cells: &[Cell2], common: &Grid) -> i32 {
    cells
        .iter()
        .flat_map(|&c| DIRS.map(|d| add(c, d)))
        .filter(|n| !common.has(*n))
        .count() as i32
}

/// Middles along the storey of the parts that get a stair each: a house of a row, a section of
/// a block of flats, every 30 blocks of anything else.
fn sections(first: &Grid, req: &InteriorRequest, home: bool, flats: bool) -> (bool, Vec<i32>) {
    let long_x = first.w >= first.h;
    let (from, across) = if long_x {
        (first.min.0, first.w)
    } else {
        (first.min.1, first.h)
    };
    let deep = first.count() as i32 / across.max(1);
    let even = |n: i32| {
        (0..n)
            .map(|k| from + (2 * k + 1) * across / (2 * n))
            .collect()
    };
    // As the rooms are cut, see `homes::split_row`.
    let least = if req.single_house { 32 } else { 18 };
    if home && across >= least && across * 2 >= deep * 5 {
        return (long_x, even(((across + 1) / 11).max(2)));
    }
    let mut doors: Vec<i32> = req
        .entrances
        .iter()
        .map(|e| if long_x { e.cell.0 } else { e.cell.1 })
        .collect();
    doors.sort_unstable();
    // One stair to a street door, elsewhere where the way to the last one gets long.
    let apart = if flats { 12 } else { 30 };
    doors.dedup_by(|b, a| *b - *a < apart);
    if doors.is_empty() {
        return (long_x, even((across / 30).max(1)));
    }
    let mut middles = doors.clone();
    for (lo, hi) in doors.windows(2).map(|w| (w[0], w[1])) {
        if hi - lo > 60 {
            middles.push((lo + hi) / 2);
        }
    }
    let (first, last) = (doors[0], doors[doors.len() - 1]);
    middles.extend((1..).map(|k| first - 30 * k).take_while(|m| m - from >= 10));
    middles.extend(
        (1..)
            .map(|k| last + 30 * k)
            .take_while(|m| from + across - m >= 10),
    );
    middles.sort_unstable();
    (long_x, middles)
}

/// Plans the ways up. `own_at` answers the cells of the storey whose floor lies at a row.
pub(super) fn plan(
    req: &InteriorRequest,
    look: &Regional,
    flats: bool,
    homes: &dyn Fn(usize) -> bool,
    own_at: &dyn Fn(i32) -> Vec<Cell2>,
) -> Stairs {
    let wanted = flats
        && !req.abandoned
        && regional_rooms::word(look, Field::RoomsPlan) != Some("flats_off_corridor");
    // Where the flats do not fit round the stairs, those stand walled off a corridor.
    wanted
        .then(|| lay(req, look, (flats, true), homes, own_at))
        .flatten()
        .or_else(|| lay(req, look, (flats, false), homes, own_at))
        .expect("stairs without halls always lie")
}

/// One attempt at the ways up; `None` where flats asked for round the stairs do not fit.
fn lay(
    req: &InteriorRequest,
    look: &Regional,
    (flats, round): (bool, bool),
    homes: &dyn Fn(usize) -> bool,
    own_at: &dyn Fn(i32) -> Vec<Cell2>,
) -> Option<Stairs> {
    let home = !flats && homes(0);
    let wood = if home {
        regional_looks::house_wood(req, look)
    } else {
        wood_for(req.seed)
    };
    let roof = req.start_y_offset + req.building_height;
    let over = |i: usize| req.floor_levels.get(i + 1).map_or(roof, |n| n - 1);
    // A storey too low to stand in is none, and nothing leads up to it.
    let storeys = (0..req.floor_levels.len())
        .take_while(|&i| over(i) - req.floor_levels[i] >= 2)
        .count();
    let levels = &req.floor_levels[..storeys];
    let mut stairs = Stairs {
        ways: Vec::new(),
        levels: levels.to_vec(),
        top: storeys.checked_sub(1).map_or(0, over),
        walls: req.walls.to_vec(),
        tread: tread(req, look, wood, home),
        flat: if home {
            wood.planks
        } else {
            match tread(req, look, wood, home) {
                STONE_BRICK_STAIRS => STONE_BRICKS,
                POLISHED_DIORITE_STAIRS => POLISHED_DIORITE,
                SMOOTH_QUARTZ_STAIRS => SMOOTH_QUARTZ,
                POLISHED_ANDESITE_STAIRS => POLISHED_ANDESITE,
                _ => wood.planks,
            }
        },
        rail: wood.fence,
        core: req.wall_block,
        no_door: req.entrances.is_empty(),
        halls: Vec::new(),
    };
    if storeys < 2 {
        return Some(stairs);
    }
    // A curtain wall reaches a block or two in from its line.
    let skin = if req.lined { 2 } else { 0 };
    let shell: HashSet<Cell2> = req
        .walls
        .iter()
        .flat_map(|&(x, z)| {
            (-skin..=skin).flat_map(move |dx| (-skin..=skin).map(move |dz| (x + dx, z + dz)))
        })
        .collect();
    let passage_top = req.start_y_offset + req.passage_height.min(req.building_height);
    let laid: HashSet<Cell2> = req.keep_out.iter().map(|c| c.0).collect();
    let free: Vec<Grid> = levels
        .iter()
        .map(|&level| {
            let mut g = Grid::new(req.footprint);
            for c in own_at(level) {
                let passage = level < passage_top && req.passages.contains(c.0, c.1);
                g.set(c, !passage && !shell.contains(&c) && !laid.contains(&c));
            }
            g
        })
        .collect();
    let mut held = vec![Vec::new(); storeys];
    held[0] = req
        .entrances
        .iter()
        .flat_map(|e| [e.cell, add(e.cell, e.inward)])
        .collect();
    let mut entered = vec![Vec::new(); storeys];
    // The first cell behind each door one can stand on, past a lining or a relief.
    entered[0] = req
        .entrances
        .iter()
        .filter_map(|e| {
            (0..4)
                .map(|k| (e.cell.0 + e.inward.0 * k, e.cell.1 + e.inward.1 * k))
                .find(|&c| free[0].has(c))
        })
        .map(|c| into_floor(&free[0], c))
        .collect();
    let off_stair = round && homes(storeys - 1) && free[0].count() >= OFF_STAIR_MIN_CELLS;
    if round && !off_stair {
        return None;
    }
    let aisle = Aisle::of(req, look, flats, storeys);
    // One home to a floor, whether a house or a small block's flat.
    let dwelling = home
        || flats
            && !round
            && homes(storeys - 1)
            && free[storeys - 1].count() < homes::FLATS_MIN_CELLS;
    let boxed = (0..storeys)
        .map(|i| {
            !home
                && aisle.is_none()
                && !req.abandoned
                && free[i].count() >= BOXED_MIN_CELLS
                && !(off_stair && homes(i))
        })
        .collect();
    let shapes = shapes(look, home, grand(req), storeys);
    let (long_x, middles) = sections(&free[0], req, home, flats && homes(storeys - 1));
    let site = Site {
        levels,
        parts: free.iter().map(|_| OnceCell::new()).collect(),
        free,
        held,
        entered,
        home,
        boxed,
        beside: off_stair.then_some(long_x),
        halled: dwelling || off_stair,
        doors: req.entrances.to_vec(),
        aisle: aisle.filter(|_| !off_stair),
        goal: None,
        cut_off: false,
        narrow: false,
    };
    let sections = round && super::section_flats::ours(look, req.tags);
    let asked = (round, dwelling, sections, req.floor_levels.len());
    (stairs.ways, stairs.halls) = recall(site, &shapes, (long_x, &middles), asked)?;
    Some(stairs)
}

/// The ways up and the halls round them.
type Planned = Option<(Vec<Way>, Vec<Hall>)>;

/// What is hashed, byte for byte.
#[derive(Default)]
struct Bytes(Vec<u8>);

impl Hasher for Bytes {
    fn write(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }
    fn finish(&self) -> u64 {
        0
    }
}

/// As `ways_up`, remembering what was planned: every tile a building reaches into asks the same.
fn recall(
    site: Site,
    shapes: &[Shape],
    middles: (bool, &[i32]),
    asked: (bool, bool, bool, usize),
) -> Planned {
    type Known = FnvHashMap<Vec<u8>, Planned>;
    const SHELVES: usize = 64;
    /// Plans on a shelf before it is emptied, some kilobytes each.
    const MOST_KNOWN: usize = 128;
    static KNOWN: LazyLock<Vec<Mutex<Known>>> =
        LazyLock::new(|| (0..SHELVES).map(|_| Mutex::default()).collect());
    // The rest of the site starts out the same for all.
    let floor = (site.levels, &site.free, &site.held, &site.entered);
    let kind = (site.home, &site.boxed, site.beside, site.halled, site.aisle);
    let mut key = Bytes::default();
    (floor, kind, &site.doors, shapes, middles, asked).hash(&mut key);
    let mut shelf = fnv::FnvHasher::default();
    key.0.hash(&mut shelf);
    let shelf = &KNOWN[shelf.finish() as usize % SHELVES];
    let known = || shelf.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(planned) = known().get(&key.0) {
        return planned.clone();
    }
    let planned = ways_up(site, shapes, middles, asked);
    let mut known = known();
    if known.len() >= MOST_KNOWN {
        known.clear();
    }
    known.insert(key.0, planned.clone());
    planned
}

/// Lays the ways up on `site`: `asked` says whether flats lie round them, whether each floor is
/// one home, whether the block is cut into sections, and how many floors it has.
fn ways_up(
    mut site: Site,
    shapes: &[Shape],
    (long_x, middles): (bool, &[i32]),
    (round, dwelling, sections, floors): (bool, bool, bool, usize),
) -> Planned {
    let storeys = site.levels.len();
    let mut ways: Vec<Way> = Vec::new();
    let mut whole = false;
    if middles.len() > 1 {
        for k in 0..middles.len() {
            let area = |c: Cell2| {
                let a = if long_x { c.0 } else { c.1 };
                let near = |m: i32| (a - m).abs();
                // Off the line between two parts, where a wall may go.
                middles
                    .iter()
                    .enumerate()
                    .all(|(j, &m)| j == k || near(m) > near(middles[k]) + 2)
            };
            let (more, all) = site.climb(shapes, &area, false);
            ways.extend(more);
            whole |= all;
        }
    }
    if !whole {
        let (more, all) = site.climb(shapes, &|_| true, true);
        ways.extend(more);
        whole = all;
    }
    if round {
        let ends = |x: bool| {
            let line = || {
                let cells = site.free[storeys - 1].cells();
                cells.map(move |c| if x { c.0 } else { c.1 })
            };
            (line().min().unwrap_or(0), line().max().unwrap_or(0))
        };
        let across = ends(!long_x);
        let halls = halls(&ways, &site.free, long_x);
        let block = sections
            .then(|| {
                let cells: Vec<Cell2> = site.free[storeys - 1].cells().collect();
                regional_rooms::block_halls_fit(&halls, &cells, floors)
            })
            .flatten();
        let fit = whole
            && block.unwrap_or_else(|| {
                regional_rooms::halls_fit(&halls, ends(long_x), across.1 - across.0 + 1)
            });
        return fit.then_some((ways, halls));
    }
    // Floor cut off by another outline standing in it has a stair of its own.
    let mut tried = Grid {
        bits: vec![false; site.free[0].bits.len()],
        ..site.free[0]
    };
    site.cut_off = true;
    for i in (1..storeys).rev() {
        while let Some(piece) = site.unserved(&ways, i, &tried) {
            piece.cells().for_each(|c| tried.set(c, true));
            let (more, _) = site.climb(shapes, &|c| piece.has(c), true);
            ways.extend(more);
        }
    }
    let mut halls = Vec::new();
    if dwelling {
        for hall in ways.iter().filter_map(|w| w.hall) {
            if !halls.contains(&hall) {
                halls.push(hall);
            }
        }
    }
    Some((ways, halls))
}

/// The stretch along the block each stair and its landings take, with a cell beside them to
/// pass by.
fn halls(ways: &[Way], free: &[Grid], long_x: bool) -> Vec<Hall> {
    let along = |c: Cell2| if long_x { c.0 } else { c.1 };
    let mut out: Vec<(i32, i32)> = Vec::new();
    for way in ways {
        if let Some(h) = way.hall.filter(|h| h.x == long_x) {
            merge(&mut out, h.lo, h.hi);
            continue;
        }
        let cells = || {
            let landings = way.taken.iter().flat_map(|t| &t.kept);
            way.steps
                .iter()
                .map(|s| &s.cell)
                .chain(landings)
                .map(|&c| along(c))
        };
        let (Some(lo), Some(hi)) = (cells().min(), cells().max()) else {
            continue;
        };
        let steps = || way.steps.iter().map(|s| along(s.cell));
        let bare = steps().min() == Some(lo) && steps().max() == Some(hi);
        let open = |a: i32| {
            free.iter()
                .map(|g| g.cells().filter(|&c| along(c) == a).count())
                .min()
        };
        let (lo, hi) = match bare {
            true if open(hi + 1) >= open(lo - 1) => (lo, hi + 1),
            true => (lo - 1, hi),
            false => (lo, hi),
        };
        merge(&mut out, lo, hi);
    }
    out.into_iter()
        .map(|(lo, hi)| Hall {
            lo,
            hi,
            x: long_x,
            shared: true,
        })
        .collect()
}

/// Adds a stretch, one with those it touches.
fn merge(out: &mut Vec<(i32, i32)>, lo: i32, hi: i32) {
    match out.iter_mut().find(|h| lo <= h.1 + 1 && hi >= h.0 - 1) {
        Some(h) => *h = (h.0.min(lo), h.1.max(hi)),
        None => out.push((lo, hi)),
    }
}

/// What the steps are made of: the home's wood, stone in houses many people share.
fn tread(req: &InteriorRequest, look: &Regional, wood: Wood, home: bool) -> Block {
    if home {
        return wood.stairs;
    }
    let h = mix(1, 7, req.seed);
    match (look.age, look.place) {
        (Age::Pre1900 | Age::To1945, Place::Village) => wood.stairs,
        (Age::Pre1900 | Age::To1945, _) => pick(
            &[
                STONE_BRICK_STAIRS,
                POLISHED_DIORITE_STAIRS,
                SMOOTH_QUARTZ_STAIRS,
            ],
            h,
        ),
        _ => pick(
            &[
                POLISHED_ANDESITE_STAIRS,
                POLISHED_ANDESITE_STAIRS,
                STONE_BRICK_STAIRS,
                POLISHED_DIORITE_STAIRS,
            ],
            h,
        ),
    }
}

/// A stair block climbed along `dir`, or the slope under one.
fn stair(block: Block, dir: Cell2, under: bool) -> crate::block_definitions::BlockWithProperties {
    let dir = if under { (-dir.0, -dir.1) } else { dir };
    cached_prop_block(
        block,
        &[
            ("facing", facing(dir)),
            ("half", if under { "top" } else { "bottom" }),
            ("shape", "straight"),
        ],
    )
}

impl Stairs {
    pub(super) fn halls(&self) -> &[Hall] {
        &self.halls
    }

    /// The ways through storey `i`, each with its place in the way.
    fn through(&self, i: usize) -> impl Iterator<Item = (usize, &Taken)> {
        self.ways
            .iter()
            .filter_map(move |w| Some((i.checked_sub(w.from)?, w)))
            .filter_map(|(k, w)| Some((k, w.taken.get(k)?)))
    }

    /// Where storey `i` is entered from below, or left from: the cell and the way into the room.
    pub(super) fn landing(&self, i: usize) -> Option<(Cell2, Cell2)> {
        self.through(i).next().map(|(_, t)| t.ways[0])
    }

    /// Where stairs one walks, not ladders, come by storey `i`.
    pub(super) fn arrivals(&self, i: usize) -> Vec<Cell2> {
        let ways = self.ways.iter().filter(|w| w.ladder.is_none());
        ways.filter_map(|w| w.taken.get(i.checked_sub(w.from)?))
            .map(|t| t.ways[0].0)
            .collect()
    }

    /// Keeps the rooms of storey `i` off the stairs and their landings.
    pub(super) fn reserve(&self, c: &mut Canvas, i: usize) {
        c.clear_ways();
        // Solid whether the editor holds them or not.
        for &(x, z) in &self.walls {
            c.block(x, z);
        }
        for (k, t) in self.through(i) {
            for &(x, z) in &t.closed {
                c.block(x, z);
            }
            for &(x, z) in &t.boxed {
                c.partition(x, z);
            }
            for &cell in &t.kept {
                c.set_shaft(cell);
            }
            c.well(t.closed.clone());
            if k > 0 || (i == 0 && self.no_door) {
                c.add_start(t.ways[0].0);
            }
        }
        c.open_floor(self.holes(i));
    }

    /// Fences the holes in the floor just furnished.
    pub(super) fn fence(&self, c: &mut Canvas) {
        c.fence_holes(self.rail);
    }

    /// The holes the stairs leave in the floor of storey `i`.
    fn holes(&self, i: usize) -> Vec<Cell2> {
        let Some(&row) = self.levels.get(i) else {
            return Vec::new();
        };
        self.ways
            .iter()
            .filter(|w| w.from < i)
            .flat_map(|w| {
                let over = w
                    .steps
                    .iter()
                    .filter(move |s| s.row < row && s.row + HEAD >= row);
                let open = w.open.iter().filter(move |o| o.1 == row).map(|o| o.0);
                over.map(|s| s.cell).chain(open)
            })
            .collect()
    }

    /// Whether a way up climbs over that floor.
    pub(super) fn stands_on(&self, floor: &dyn Fn(Cell2) -> bool) -> bool {
        self.ways
            .iter()
            .any(|w| w.steps.iter().any(|s| floor(s.cell)) || w.ladder.is_some_and(|l| floor(l.0)))
    }

    /// Builds the stairs once every storey is furnished.
    pub(super) fn build(&self, editor: &mut WorldEditor, abs: i32) {
        for way in &self.ways {
            if let Some((cell, n)) = way.ladder {
                let ladder =
                    cached_prop_block(LADDER, &[("facing", facing(n)), ("waterlogged", "false")]);
                for y in self.levels[way.from] + 1..=self.levels[way.from + 1] {
                    editor.set_block_with_properties_absolute(
                        ladder.clone(),
                        cell.0,
                        y + abs,
                        cell.1,
                        None,
                        Some(&[]),
                    );
                }
                continue;
            }
            let Some(last) = way.steps.last().map(|s| s.row) else {
                continue;
            };
            let floor = self.levels[way.from];
            for &(x, z) in &way.core {
                for y in floor + 1..=last + 1 {
                    editor.set_block_absolute(self.core, x, y + abs, z, None, Some(&[]));
                }
            }
            let mut open: HashSet<(Cell2, i32)> = way.open.iter().copied().collect();
            for s in &way.steps {
                open.extend((1..=HEAD).map(|r| (s.cell, s.row + r)));
            }
            for &((x, z), row) in open.iter().filter(|o| o.1 <= self.top) {
                editor.set_block_absolute(AIR, x, row + abs, z, None, Some(&[LIGHT]));
            }
            // No window behind a flight: its glass would show the side of the steps.
            for s in &way.steps {
                for n in DIRS.map(|d| add(s.cell, d)) {
                    if !self.walls.contains(&n) {
                        continue;
                    }
                    for y in [s.row - 1, s.row].map(|row| row + abs) {
                        let here = editor.get_block_absolute(n.0, y, n.1);
                        if here.is_some_and(|b| b.name().contains("glass")) {
                            editor.set_block_absolute(self.core, n.0, y, n.1, None, Some(&[]));
                        }
                    }
                }
            }
            for s in &way.steps {
                let mut put = |row: i32, block| {
                    editor.set_block_with_properties_absolute(
                        block,
                        s.cell.0,
                        row + abs,
                        s.cell.1,
                        None,
                        Some(&[]),
                    );
                };
                if s.flat {
                    put(s.row, BlockWithProperties::simple(self.flat));
                    continue;
                }
                put(s.row, stair(self.tread, s.dir, false));
                let bare = |row: i32| {
                    row > floor && !self.levels.contains(&row) && !open.contains(&(s.cell, row))
                };
                if bare(s.row - 1) {
                    put(s.row - 1, stair(self.tread, s.dir, true));
                }
            }
        }
        for i in 1..self.levels.len() {
            self.rail_holes(editor, i, abs);
        }
    }

    /// A rail on every side of a hole that a way runs along, where no fence has room: a trapdoor
    /// standing open at the edge. One goes down over the last step, which is no hole.
    fn rail_holes(&self, editor: &mut WorldEditor, i: usize, abs: i32) {
        let row = self.levels[i];
        let mut holes = self.holes(i);
        holes.sort_unstable();
        holes.dedup();
        let steps: HashSet<Cell2> = self
            .ways
            .iter()
            .flat_map(|w| &w.steps)
            .filter(|s| s.row == row)
            .map(|s| s.cell)
            .collect();
        for &h in &holes {
            for d in DIRS {
                let c = add(h, d);
                let at = |editor: &WorldEditor, row: i32| {
                    editor
                        .get_block_absolute(c.0, row + abs, c.1)
                        .filter(|&b| b != AIR && b != LIGHT && !b.name().ends_with("_carpet"))
                };
                let walked = !holes.contains(&c)
                    && !steps.contains(&c)
                    && !self.walls.contains(&c)
                    && at(editor, row).is_some()
                    && at(editor, row + 1).is_none();
                if !walked {
                    continue;
                }
                // The hole's cell has one rail; for a second side it stands on the floor. A step of
                // the next flight there is the way up.
                let (at, side) = match editor.get_block_absolute(h.0, row + 1 + abs, h.1) {
                    None | Some(AIR) => (h, (-d.0, -d.1)),
                    Some(b) if b.name().ends_with("_trapdoor") => (c, d),
                    _ => continue,
                };
                editor.set_block_with_properties_absolute(
                    cached_prop_block(
                        leaf_like(self.rail),
                        &[
                            ("facing", facing(side)),
                            ("open", "true"),
                            ("half", "bottom"),
                        ],
                    ),
                    at.0,
                    row + 1 + abs,
                    at.1,
                    Some(&[AIR]),
                    None,
                );
            }
        }
    }
}

/// The trapdoor of a fence's wood.
fn leaf_like(fence: Block) -> Block {
    match fence {
        SPRUCE_FENCE => SPRUCE_TRAPDOOR,
        DARK_OAK_FENCE => DARK_OAK_TRAPDOOR,
        BIRCH_FENCE => BIRCH_TRAPDOOR,
        PALE_OAK_FENCE => PALE_OAK_TRAPDOOR,
        JUNGLE_FENCE => JUNGLE_TRAPDOOR,
        _ => OAK_TRAPDOOR,
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::tests::{bbox, build, poly};
    use super::*;
    use crate::coordinate_system::cartesian::XZBBox;
    use crate::osm_parser::{ProcessedElement, ProcessedWay};
    use fnv::FnvHashSet;

    /// Style, place, age and use, as `buildings::regional::mark` leaves them.
    pub(in super::super) const TAG: (&str, &str) = ("arnis:regional", "0 3 2 0");

    fn passes(b: Option<Block>) -> bool {
        b.is_none_or(|b| {
            matches!(b, AIR | LIGHT | LADDER | TRIPWIRE_HOOK)
                || ["_door", "_carpet", "_banner", "_plate"]
                    .iter()
                    .any(|n| b.name().ends_with(n))
        })
    }

    /// Whether a trapdoor stands open on the side `d` of a cell.
    fn railed(editor: &WorldEditor, c: Cell2, y: i32, d: Cell2) -> bool {
        editor
            .get_block_absolute(c.0, y, c.1)
            .is_some_and(|b| b.name().ends_with("_trapdoor"))
            && editor
                .block_properties_absolute(c.0, y, c.1)
                .is_some_and(|p| {
                    let p = format!("{p:?}");
                    p.contains(&format!("\"{}\"", facing((-d.0, -d.1)))) && p.contains("\"true\"")
                })
    }

    /// Everywhere a player two blocks high walks to from outside, without a jump: on the level,
    /// over stairs climbed the way they face, on ladders. Cells with the row of the floor.
    pub(in super::super) fn walk(
        editor: &WorldEditor,
        inside: &dyn Fn(Cell2) -> bool,
        doors: &[Cell2],
    ) -> FnvHashSet<(Cell2, i32)> {
        let at = |c: Cell2, y: i32| editor.get_block_absolute(c.0, y, c.1);
        let free = |c: Cell2, rows: std::ops::RangeInclusive<i32>| {
            rows.into_iter()
                .all(|y| passes(at(c, y)) || DIRS.iter().any(|&d| railed(editor, c, y, d)))
        };
        let is_stair = |c: Cell2, y: i32, d: Cell2| {
            at(c, y).is_some_and(|b| b.name().ends_with("_stairs"))
                && editor
                    .block_properties_absolute(c.0, y, c.1)
                    .is_some_and(|p| {
                        let p = format!("{p:?}");
                        p.contains(&format!("\"{}\"", facing(d))) && p.contains("\"bottom\"")
                    })
        };
        let ladder = |c: Cell2, y: i32| at(c, y) == Some(LADDER);
        let mut seen: FnvHashSet<(Cell2, i32)> = doors.iter().map(|&d| (d, 0)).collect();
        let mut queue: std::collections::VecDeque<(Cell2, i32)> = seen.iter().copied().collect();
        while let Some((c, y)) = queue.pop_front() {
            let mut next = Vec::new();
            for d in DIRS {
                let n = add(c, d);
                let back = (-d.0, -d.1);
                if !inside(n)
                    || (y + 1..=y + 2)
                        .any(|y| railed(editor, c, y, d) || railed(editor, n, y, back))
                {
                    continue;
                }
                let floor = !passes(at(n, y)) || ladder(n, y);
                if floor && free(n, y + 1..=y + 2) {
                    next.push((n, y));
                }
                if is_stair(n, y + 1, d) && free(n, y + 2..=y + 3) && free(c, y + 1..=y + 3) {
                    next.push((n, y + 1));
                }
                if is_stair(c, y, (-d.0, -d.1)) && !passes(at(n, y - 1)) && free(n, y..=y + 2) {
                    next.push((n, y - 1));
                }
            }
            if ladder(c, y + 1) && free(c, y + 2..=y + 3) {
                next.push((c, y + 1));
            }
            if ladder(c, y) {
                next.push((c, y - 1));
            }
            for n in next {
                if seen.insert(n) {
                    queue.push_back(n);
                }
            }
        }
        seen
    }

    /// A rectangle turned by some degrees.
    pub(in super::super) fn turned(
        id: u64,
        w: i32,
        d: i32,
        deg: f64,
        tags: &[(&str, &str)],
    ) -> ProcessedWay {
        let (s, c) = deg.to_radians().sin_cos();
        let corners: Vec<Cell2> = [(0, 0), (w, 0), (w, d), (0, d)]
            .iter()
            .map(|&(u, v)| {
                let (u, v) = (u as f64, v as f64);
                (
                    (70.0 + u * c - v * s).round() as i32,
                    (20.0 + u * s + v * c).round() as i32,
                )
            })
            .collect();
        poly(id, &corners, tags)
    }

    /// What a player finds in a finished building.
    #[derive(Default)]
    pub(in super::super) struct Tour {
        pub storeys: usize,
        pub reached: usize,
        /// The storeys with less than half their floor in reach.
        pub note: String,
        /// Cells of the ground floor one could stand on, and those one comes to.
        pub ground: (usize, usize),
        /// Inner doors, and those one comes to.
        pub doors: (usize, usize),
        /// Landings over the ground floor, and those in a room somebody cooks or sleeps in.
        pub landings: (usize, usize),
        /// Sides of holes in a floor one can step off, and those behind a fence.
        pub falls: (usize, usize),
        /// Fences side by side that do not join.
        pub gaps: usize,
        /// Blocks inside and on the walls, by name.
        pub blocks: std::collections::BTreeMap<String, usize>,
    }

    fn climbed(way: &ProcessedWay) -> (usize, usize, String) {
        let t = tour(way);
        (t.storeys, t.reached, t.note)
    }

    pub(in super::super) fn tour(way: &ProcessedWay) -> Tour {
        let xz = XZBBox::rect_from_xz_lengths(160.0, 160.0).unwrap();
        let editor = build(&xz, &[ProcessedElement::Way(way.clone())]);
        let ring: Vec<Cell2> = way.nodes.iter().map(|n| (n.x, n.z)).collect();
        let (x0, x1, z0, z1) = bbox(way);
        let all: Vec<Cell2> = (z0..=z1)
            .flat_map(|z| (x0..=x1).map(move |x| (x, z)))
            .collect();
        let inside: HashSet<Cell2> = all
            .iter()
            .copied()
            .filter(|&(x, z)| index::covers(&ring, x, z) || ring.contains(&(x, z)))
            .collect();
        let at = |c: Cell2, y: i32| editor.get_block_absolute(c.0, y, c.1);
        // Doors in the outer wall: open air of the street on one side.
        let doors: Vec<Cell2> = all
            .iter()
            .copied()
            .filter(|&c| at(c, 1).is_some_and(|b| b.name().ends_with("_door")))
            .filter(|&c| {
                DIRS.iter().any(|&d| {
                    let mut o = add(c, d);
                    (0..3).any(|_| {
                        let out = !inside.contains(&o) && passes(at(o, 2));
                        o = add(o, d);
                        out
                    })
                })
            })
            .collect();
        let seen = walk(&editor, &|c| inside.contains(&c), &doors);
        let core: Vec<Cell2> = inside
            .iter()
            .copied()
            .filter(|&c| DIRS.iter().all(|&d| inside.contains(&add(add(c, d), d))))
            .collect();
        let mut found = Tour::default();
        for &(c, y) in seen.iter().filter(|s| s.1 > 1) {
            let named =
                |c: Cell2, y: i32, end: &str| at(c, y).is_some_and(|b| b.name().ends_with(end));
            let arrives = named(c, y, "_stairs")
                && DIRS.iter().any(|&d| named(add(c, d), y - 1, "_stairs"))
                && DIRS.iter().any(|&d| {
                    let n = add(c, d);
                    seen.contains(&(n, y)) && !named(n, y, "_stairs")
                });
            if !arrives {
                continue;
            }
            let (mut room, mut queue) = (HashSet::from([c]), vec![c]);
            let mut lived_in = false;
            while let Some(p) = queue.pop() {
                for n in DIRS.map(|d| add(p, d)) {
                    lived_in |= ["_bed", "furnace", "smoker"]
                        .iter()
                        .any(|k| named(n, y + 1, k));
                    let open = seen.contains(&(n, y)) && !named(n, y + 1, "_door");
                    if open && room.insert(n) {
                        queue.push(n);
                    }
                }
            }
            found.landings.0 += 1;
            found.landings.1 += usize::from(lived_in);
        }
        // A drop of two rows and more, with no ladder down it.
        let hole = |c: Cell2, y: i32| {
            let rows = [y - 1, y];
            rows.iter()
                .all(|&y| passes(at(c, y)) && at(c, y) != Some(LADDER))
        };
        let sides = |c: Cell2, y: i32| {
            DIRS.iter()
                .filter(|&&d| {
                    let n = add(c, d);
                    let rail =
                        railed(&editor, n, y + 1, (-d.0, -d.1)) || railed(&editor, c, y + 1, d);
                    inside.contains(&n) && hole(n, y) && !rail
                })
                .count()
        };
        for &c in &inside {
            for y in 2..40 {
                let floor = at(c, y).is_some_and(|b| !b.name().ends_with("_stairs"));
                if floor && at(c, y + 1).is_some_and(|b| b.name().ends_with("_fence")) {
                    found.falls.1 += sides(c, y);
                    for (d, arm) in [((1, 0), "east"), ((0, 1), "south")] {
                        let n = add(c, d);
                        let next = at(n, y + 1).is_some_and(|b| b.name().ends_with("_fence"));
                        let joined = editor
                            .block_properties_absolute(c.0, y + 1, c.1)
                            .is_some_and(|p| format!("{p:?}").contains(arm));
                        let rail = sides(c, y) > 0 && sides(n, y) > 0;
                        found.gaps += usize::from(rail && next && !joined);
                    }
                } else if floor && seen.contains(&(c, y)) {
                    found.falls.0 += sides(c, y);
                }
            }
        }
        for &c in &inside {
            if !passes(at(c, 0)) && passes(at(c, 1)) && passes(at(c, 2)) {
                found.ground.0 += 1;
                found.ground.1 += usize::from(seen.contains(&(c, 0)));
            }
            for y in 0..70 {
                if let Some(b) = at(c, y) {
                    *found.blocks.entry(b.name().to_string()).or_default() += 1;
                    let lower = b.name().ends_with("_door") && at(c, y + 1) == Some(b);
                    if lower && !doors.contains(&c) {
                        found.doors.0 += 1;
                        found.doors.1 += usize::from(seen.contains(&(c, y - 1)));
                    }
                }
            }
        }
        let (mut storeys, mut reached, mut note) = (0, 0, String::new());
        for y in 1..70 {
            let stand = |c: &&Cell2| {
                let c = **c;
                !passes(at(c, y))
                    && passes(at(c, y + 1))
                    && passes(at(c, y + 2))
                    && (y + 3..y + 12).any(|y| !passes(at(c, y)))
            };
            let slab = core.iter().filter(|&&c| !passes(at(c, y))).count();
            let floor: Vec<&Cell2> = core.iter().filter(stand).collect();
            // An attic is no storey.
            let levels = way.tags["building:levels"].parse().unwrap_or(1);
            if slab * 10 < core.len() * 6 || floor.len() * 3 < core.len() || storeys >= levels {
                continue;
            }
            storeys += 1;
            let there = floor.iter().filter(|&&&c| seen.contains(&(c, y))).count();
            if there * 2 >= floor.len() {
                reached += 1;
            } else {
                note += &format!(" row {y}: {there} of {};", floor.len());
                if std::env::var_os("STAIRS").is_some() {
                    for y in y - 3..y + 3 {
                        note += &format!("\n    row {y}\n");
                        for z in z0..=z1 {
                            for x in x0..=x1 {
                                let b = at((x, z), y);
                                let name = b.map_or(" ".into(), |b| b.name().to_string());
                                let seen = seen.contains(&((x, z), y - 1));
                                note.push(match name.as_str() {
                                    _ if seen => ',',
                                    " " | "air" | "light" => ' ',
                                    n if n.ends_with("_stairs") => '/',
                                    n if n.ends_with("_door") => 'D',
                                    n if n.contains("glass") => 'g',
                                    n if n.ends_with("carpet") => '.',
                                    "ladder" => '^',
                                    n if n.contains("terracotta") || n.contains("concrete") => '#',
                                    n => n.chars().next().unwrap().to_ascii_uppercase(),
                                });
                            }
                            note.push('\n');
                        }
                    }
                }
            }
        }
        Tour {
            storeys,
            reached,
            note,
            ..found
        }
    }

    #[test]
    fn stairs_of_a_block_come_up_outside_its_flats() {
        let (mut all, mut lived_in) = (0, 0);
        for (k, (w, d)) in [(26, 20), (52, 13), (40, 19), (30, 24), (34, 15)]
            .into_iter()
            .enumerate()
        {
            for (j, deg) in [0.0, 12.0, 45.0].into_iter().enumerate() {
                let tags = [("building", "apartments"), ("building:levels", "5"), TAG];
                let t = tour(&turned((k * 10 + j + 1) as u64, w, d, deg, &tags));
                println!("{w}x{d} {deg}: {:?}", t.landings);
                all += t.landings.0;
                lived_in += t.landings.1;
            }
        }
        assert!(all >= 60, "{all} landings");
        assert!(lived_in * 10 <= all, "{lived_in} of {all} in a flat");
    }

    /// What differs inside a building 240 long between one world and two that end part way
    /// along it, 64 blocks and more from what is compared.
    fn cut_apart(styles: &[u16], (kind, levels, d, usage): (&str, i32, i32, u8)) -> Vec<String> {
        let world = XZBBox::rect_from_xz_lengths(320.0, 160.0).unwrap();
        let west = XZBBox::rect_from_min_max(0, 0, 190, 160).unwrap();
        let east = XZBBox::rect_from_min_max(170, 0, 320, 160).unwrap();
        let mut differ = Vec::new();
        for (s, style) in styles.iter().enumerate() {
            for deg in [0.0, 12.0] {
                let (look, storeys) = (format!("{style} 1 2 {usage}"), levels.to_string());
                let tags = [
                    ("building", kind),
                    ("building:levels", storeys.as_str()),
                    (TAG.0, look.as_str()),
                ];
                let way = turned((s * 10 + 1) as u64 + u64::from(usage), 240, d, deg, &tags);
                let ring: Vec<Cell2> = way.nodes.iter().map(|n| (n.x, n.z)).collect();
                let covered = |c: Cell2| index::covers(&ring, c.0, c.1);
                let elements = [ProcessedElement::Way(way)];
                let whole = build(&world, &elements);
                for (cut, xs) in [(&west, 60..=126), (&east, 234..=312)] {
                    let part = build(cut, &elements);
                    // Balconies and roofs are not the rooms'.
                    let cells: Vec<(Cell2, i32)> = xs
                        .flat_map(|x| (0..=125).map(move |z| (x, z)))
                        .filter(|&c| covered(c) && DIRS.iter().all(|&d| covered(add(c, d))))
                        .flat_map(|c| (0..4 * levels).map(move |y| (c, y)))
                        .filter(|&((x, z), y)| {
                            whole.get_block_absolute(x, y, z) != part.get_block_absolute(x, y, z)
                        })
                        .collect();
                    if let Some(first) = cells.first() {
                        differ.push(format!(
                            "{style} {kind} {levels} {deg}: {} {first:?}",
                            cells.len()
                        ));
                    }
                }
            }
        }
        differ
    }

    const LONG: [(&str, i32, i32, u8); 6] = [
        ("office", 4, 18, 3),
        ("apartments", 4, 16, 1),
        ("school", 3, 20, 4),
        ("hotel", 3, 24, 2),
        ("office", 8, 30, 3),
        ("retail", 2, 22, 2),
    ];

    /// The same for the walls, balconies and roof, from the ground up. `None` is no look.
    fn fronts_apart(
        style: Option<u16>,
        (kind, levels, d, usage): (&str, i32, i32, u8),
    ) -> Vec<String> {
        let world = XZBBox::rect_from_xz_lengths(320.0, 160.0).unwrap();
        let west = XZBBox::rect_from_min_max(0, 0, 190, 160).unwrap();
        let east = XZBBox::rect_from_min_max(170, 0, 320, 160).unwrap();
        let mut differ = Vec::new();
        for id in 1..=3 {
            for deg in [0.0, 12.0] {
                let look = format!("{} 1 2 {usage}", style.unwrap_or(0));
                let storeys = levels.to_string();
                let mut tags = vec![("building", kind), ("building:levels", storeys.as_str())];
                if style.is_some() {
                    tags.push((TAG.0, look.as_str()));
                }
                let elements = [ProcessedElement::Way(turned(id, 240, d, deg, &tags))];
                let ring: Vec<Cell2> = match &elements[0] {
                    ProcessedElement::Way(w) => w.nodes.iter().map(|n| (n.x, n.z)).collect(),
                    _ => unreachable!(),
                };
                let covered = |c: Cell2| index::covers(&ring, c.0, c.1);
                let whole = build(&world, &elements);
                for (cut, xs) in [(&west, 60..=126), (&east, 234..=312)] {
                    let part = build(cut, &elements);
                    let mut pairs: std::collections::BTreeMap<String, (usize, (Cell2, i32))> =
                        Default::default();
                    for c in xs.flat_map(|x| (0..=159).map(move |z| (x, z))) {
                        let inner = covered(c) && DIRS.iter().all(|&d| covered(add(c, d)));
                        for y in if inner {
                            4 * levels..4 * levels + 40
                        } else {
                            0..4 * levels + 40
                        } {
                            let name = |e: &WorldEditor| {
                                e.get_block_absolute(c.0, y, c.1)
                                    .map_or("air".to_string(), |b| b.name().to_string())
                            };
                            let (a, b) = (name(&whole), name(&part));
                            if a != b {
                                pairs.entry(format!("{a} -> {b}")).or_insert((0, (c, y))).0 += 1;
                            }
                        }
                    }
                    if !pairs.is_empty() {
                        differ.push(format!(
                            "{style:?} way {id} {kind} {levels} {deg}: {pairs:?}"
                        ));
                    }
                }
            }
        }
        differ
    }

    #[test]
    fn a_cut_world_holds_the_same_fronts() {
        let styles = [None, Some(57), Some(140), Some(260)];
        let found: Vec<String> = std::thread::scope(|scope| {
            let runs = [
                LONG[1],
                LONG[3],
                ("apartments", 8, 14, 1),
                ("terrace", 2, 10, 0),
            ]
            .map(|long| {
                scope.spawn(move || {
                    styles
                        .iter()
                        .flat_map(|&s| fronts_apart(s, long))
                        .collect::<Vec<_>>()
                })
            });
            runs.into_iter().flat_map(|r| r.join().unwrap()).collect()
        });
        assert!(found.is_empty(), "{found:#?}");
    }

    #[test]
    fn a_cut_world_holds_the_same_rooms() {
        for long in &LONG[1..4] {
            assert_eq!(cut_apart(&[57], *long), Vec::<String>::new());
        }
    }

    #[test]
    #[ignore = "takes minutes: every use in eight styles"]
    fn a_cut_world_holds_the_same_rooms_in_many_styles() {
        let styles = [0, 23, 57, 91, 140, 203, 260, 311];
        let found: Vec<String> = std::thread::scope(|scope| {
            let runs = LONG.map(|long| scope.spawn(move || cut_apart(&styles, long)));
            runs.into_iter().flat_map(|r| r.join().unwrap()).collect()
        });
        assert!(found.is_empty(), "{found:#?}");
    }

    #[test]
    fn a_fence_stands_round_the_holes() {
        let (mut open, mut fenced) = (0, 0);
        for (k, (kind, levels, w, d)) in [
            ("house", "2", 8, 7),
            ("house", "2", 10, 9),
            ("house", "3", 9, 12),
            ("detached", "2", 14, 11),
            ("terrace", "2", 46, 10),
            ("apartments", "4", 18, 13),
            ("apartments", "5", 52, 13),
        ]
        .into_iter()
        .enumerate()
        {
            for (j, deg) in [0.0, 12.0, 45.0].into_iter().enumerate() {
                let tags = [("building", kind), ("building:levels", levels), TAG];
                let t = tour(&turned((k * 10 + j + 1) as u64, w, d, deg, &tags));
                println!("{kind} {w}x{d} {deg}: {:?}", t.falls);
                assert_eq!(t.gaps, 0, "{kind} {w}x{d} {deg}");
                open += t.falls.0;
                fenced += t.falls.1;
            }
        }
        println!("sides of holes: {open} open, {fenced} fenced");
        assert!(open <= 64 && fenced > open, "{fenced} fenced, {open} open");
    }

    #[test]
    fn a_player_reaches_every_storey() {
        let kinds: [(&str, &str, i32, i32); 14] = [
            ("house", "2", 8, 7),
            ("house", "2", 10, 9),
            ("house", "3", 9, 12),
            ("terrace", "3", 6, 12),
            ("terrace", "2", 46, 10),
            ("detached", "2", 14, 11),
            ("apartments", "4", 18, 13),
            ("apartments", "5", 52, 13),
            ("apartments", "10", 26, 20),
            ("office", "3", 14, 12),
            ("office", "6", 30, 18),
            ("school", "3", 40, 15),
            ("hotel", "4", 24, 16),
            ("yes", "2", 12, 8),
        ];
        let (mut before, mut after, mut houses) = (0, 0, 0);
        let mut short = Vec::new();
        for (k, &(kind, levels, w, d)) in kinds.iter().enumerate() {
            for (j, deg) in [0.0, 5.0, 12.0, 30.0, 45.0, 70.0].into_iter().enumerate() {
                let id = (k * 10 + j + 1) as u64;
                let tags = [("building", kind), ("building:levels", levels)];
                let plain = climbed(&turned(id, w, d, deg, &tags));
                let ours = climbed(&turned(id, w, d, deg, &[tags[0], tags[1], TAG]));
                houses += 1;
                before += usize::from(plain.0 == plain.1);
                after += usize::from(ours.0 == ours.1);
                if ours.0 != ours.1 || ours.0 == 0 {
                    short.push(format!(
                        "{kind} {levels} {w}x{d} {deg}: {} of {},{}",
                        ours.1, ours.0, ours.2
                    ));
                }
            }
        }
        println!("every storey reached: {before} of {houses} with ladders, {after} with stairs");
        for s in &short {
            println!("  {s}");
        }
        assert_eq!(after, houses);
    }

    /// Inner cells of an outline, its wall cells, and doors in the middle of each side.
    fn outline(shape: &str, w: i32, d: i32) -> (Vec<Cell2>, Vec<Cell2>) {
        let (cx, cz) = (f64::from(w) / 2.0, f64::from(d) / 2.0);
        let keep = |x: i32, z: i32| {
            let (fx, fz) = (f64::from(x) - cx, f64::from(z) - cz);
            match shape {
                "L" => x <= w / 2 || z <= d / 2,
                "U" => x <= w / 3 || x >= w - w / 3 || z <= d / 2,
                "round" => (fx / cx).powi(2) + (fz / cz).powi(2) <= 1.0,
                "slanted" => {
                    let (s, c) = 25f64.to_radians().sin_cos();
                    let (u, v) = (fx * c + fz * s, fz * c - fx * s);
                    u.abs() <= cx * 0.8 && v.abs() <= cz * 0.8
                }
                _ => true,
            }
        };
        let inside = |c: Cell2| (0..=w).contains(&c.0) && (0..=d).contains(&c.1) && keep(c.0, c.1);
        let all: Vec<Cell2> = (0..=d)
            .flat_map(|z| (0..=w).map(move |x| (x, z)))
            .filter(|&c| inside(c))
            .collect();
        let edge = |c: Cell2| (-1..=1).any(|dx| (-1..=1).any(|dz| !inside((c.0 + dx, c.1 + dz))));
        let walls = all.iter().copied().filter(|&c| edge(c)).collect();
        let at = |c: &Cell2| (c.0 + 20, c.1 + 20);
        let walls: Vec<Cell2> = walls;
        (all.iter().map(at).collect(), walls.iter().map(at).collect())
    }

    /// The hard rules, on the bare shell: every storey is climbed to from the street door and
    /// back without a jump, by one stair that keeps its place, by a ladder only where no ring fits.
    #[test]
    fn stairs_keep_the_rules_in_every_outline() {
        use crate::regional_style::{Place, Use as Usage};
        let outlines = [
            ("box", 7, 6),
            ("box", 9, 8),
            ("box", 12, 9),
            ("box", 6, 14),
            ("box", 5, 16),
            ("box", 60, 12),
            ("box", 34, 20),
            ("L", 18, 16),
            ("U", 30, 18),
            ("round", 14, 14),
            ("round", 26, 26),
            ("slanted", 18, 14),
            ("slanted", 40, 22),
        ];
        let tags = std::collections::HashMap::new();
        let passages = CoordinateBitmap::new_empty();
        let xz = XZBBox::rect_from_xz_lengths(120.0, 120.0).unwrap();
        let mut wrong: Vec<String> = Vec::new();
        let (mut cases, mut ladders, mut same) = (0, 0, 0);
        for (shape, w, d) in outlines {
            let (cells, walls) = outline(shape, w, d);
            let wall_set: HashSet<Cell2> = walls.iter().copied().collect();
            let inner: HashSet<Cell2> = cells
                .iter()
                .copied()
                .filter(|c| !wall_set.contains(c))
                .collect();
            for inward in DIRS {
                // The street door: the wall cell in the middle of the side one enters by.
                let along = |c: Cell2| {
                    (
                        c.0 * inward.0 + c.1 * inward.1,
                        c.0 * inward.1 + c.1 * inward.0,
                    )
                };
                let front: Vec<Cell2> = walls
                    .iter()
                    .copied()
                    .filter(|&c| {
                        inner.contains(&add(c, inward)) && !inner.contains(&sub(c, inward))
                    })
                    .collect();
                let Some(low) = front.iter().map(|&c| along(c).0).min() else {
                    continue;
                };
                let mut row: Vec<Cell2> = front
                    .into_iter()
                    .filter(|&c| along(c).0 <= low + 1)
                    .collect();
                row.sort_by_key(|&c| along(c).1);
                let door = add(row[row.len() / 2], inward);
                for (levels, use_, flats) in [
                    (2, Use::Home, false),
                    (3, Use::Home, false),
                    (4, Use::Home, true),
                    (3, Use::School, false),
                    (6, Use::Office, false),
                    (15, Use::Home, true),
                    (40, Use::Office, false),
                ] {
                    if levels > 6 && cells.len() < 200 {
                        continue;
                    }
                    for rise in 3..=5 {
                        cases += 1;
                        let what = format!(
                            "{shape} {w}x{d} from {inward:?}, {levels} of {rise}, {use_:?}"
                        );
                        let floors: Vec<i32> = (0..levels)
                            .map(|k| if k == 0 { 0 } else { k * rise + 2 })
                            .collect();
                        let entry = Entry { cell: door, inward };
                        let plan = InteriorPlan {
                            floors: vec![vec![uses::Unit { use_, anchor: door }]],
                            open_hall: false,
                        };
                        let look = Regional::new(
                            0,
                            Place::Suburb,
                            Age::To1990,
                            if flats { Usage::Flats } else { Usage::House },
                            cases,
                        );
                        let xs = cells.iter().map(|c| c.0);
                        let zs = cells.iter().map(|c| c.1);
                        let req = InteriorRequest {
                            footprint: &cells,
                            floor_levels: &floors,
                            start_y_offset: 0,
                            building_height: levels * rise + 1,
                            abs_terrain_offset: 0,
                            wall_block: STONE,
                            plan: &plan,
                            abandoned: false,
                            passages: &passages,
                            passage_height: 0,
                            entrances: &[entry],
                            bounds: (
                                (xs.clone().min().unwrap(), zs.clone().min().unwrap()),
                                (xs.max().unwrap(), zs.max().unwrap()),
                            ),
                            claims: &[],
                            scale: 1.0,
                            floor_block: STONE,
                            seed: cases,
                            outdoor: &[],
                            outdoor_from: 0,
                            keep_out: &[],
                            flats: Some(flats),
                            ground_level: true,
                            walls_on_outline: true,
                            single_house: false,
                            village: None,
                            regional: Some(look),
                            walls: &walls,
                            lined: false,
                            tags: &tags,
                            windows: &[],
                        };
                        let home = |_: usize| use_ == Use::Home;
                        let stairs = super::plan(&req, &look, flats, &home, &|_| cells.clone());
                        let mut editor =
                            crate::element_processing::building_test_support::test_editor(&xz);
                        let top = levels * rise + 2;
                        for &(x, z) in &cells {
                            for y in 0..=top {
                                let slab = floors.contains(&y) || y == top;
                                if slab || wall_set.contains(&(x, z)) {
                                    editor.set_block_absolute(STONE, x, y, z, None, None);
                                }
                            }
                        }
                        stairs.build(&mut editor, 0);
                        ladders += stairs.ways.iter().filter(|w| w.ladder.is_some()).count();
                        let all = |w: &Way| w.from == 0 && w.taken.len() == floors.len();
                        if stairs.ways.iter().any(|w| all(w) && w.ladder.is_none()) {
                            same += 1;
                        } else {
                            wrong.push(format!("{what}: no stair through all floors"));
                        }
                        let inside = |c: Cell2| inner.contains(&c);
                        let seen = walk(&editor, &inside, &[door]);
                        for (i, &row) in floors.iter().enumerate() {
                            let shut: usize = stairs.through(i).map(|(_, t)| t.closed.len()).sum();
                            let there = inner.iter().filter(|&&c| seen.contains(&(c, row))).count();
                            if there + shut + 2 < inner.len() {
                                wrong.push(format!(
                                    "{what}: storey {i} walked {there} of {}, {shut} under stairs",
                                    inner.len()
                                ));
                                break;
                            }
                        }
                        // And back down from where the last flight ends.
                        for w in stairs.ways.iter().filter(|w| all(w)) {
                            let top = w.taken.last().unwrap().ways[0].0;
                            let step = |y: i32| editor.get_block_absolute(top.0, y, top.1);
                            let last = floors[floors.len() - 1];
                            if !step(last).is_some_and(|b| b.name().ends_with("_stairs")) {
                                wrong.push(format!("{what}: no step at the top"));
                            }
                        }
                        // The way from the door.
                        let first = stairs.ways.iter().map(|w| w.taken[0].ways[0].0);
                        let near = first
                            .map(|c| (c.0 - door.0).abs() + (c.1 - door.1).abs())
                            .min()
                            .unwrap_or(99);
                        let most = if cells.len() <= 220 { 12 } else { 20 };
                        if (use_ == Use::Home && !flats || flats && shape == "box") && near > most {
                            wrong.push(format!("{what}: {near} steps from the door"));
                        }
                    }
                }
            }
        }
        println!("{cases} buildings, {same} with one stair through all floors, {ladders} ladders");
        let mut kinds: std::collections::BTreeMap<String, usize> = Default::default();
        for w in &wrong {
            *kinds
                .entry(
                    w.split(": ")
                        .last()
                        .unwrap()
                        .chars()
                        .filter(|c| !c.is_ascii_digit())
                        .collect(),
                )
                .or_default() += 1;
        }
        for w in wrong.iter().take(60) {
            println!("  {w}");
        }
        assert!(wrong.is_empty(), "{} broken: {kinds:?}", wrong.len());
    }
}
