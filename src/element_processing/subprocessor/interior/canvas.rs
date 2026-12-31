//! One storey as a grid of cells, with the placement helpers the furnishers share.
//!
//! Layout decisions come from the footprint alone and the world is only read per
//! cell, so tiles building parts of one building agree.

use crate::block_definitions::*;
use crate::element_processing::buildings::cached_prop_block;
use crate::world_editor::WorldEditor;
use fnv::{FnvHashMap, FnvHashSet};
use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Cell {
    /// Not part of this storey.
    Out,
    /// Taken by the shell or by a partition.
    Solid,
    /// An interior door.
    Door,
    /// Walkable and empty.
    Free,
    /// Walkable and to stay empty: inside doors and at the ladder.
    Keep,
    /// Furnished.
    Used,
}

/// Rooms at least this tall get lamps hung lower than the ceiling.
const CHANDELIER_MIN_HEADROOM: i32 = 6;
/// Height above the floor a chandelier hangs at.
const CHANDELIER_DROP: i32 = 4;

/// Blocks that light a room.
fn is_light(b: Block) -> bool {
    matches!(
        b,
        GLOWSTONE | SEA_LANTERN | SHROOMLIGHT | LANTERN | SOUL_LANTERN | END_ROD | LIGHT
    )
}

/// Each cell with the one before it on the way from a start.
type WayBack = FnvHashMap<(i32, i32), (i32, i32)>;

/// The four neighbours, in a fixed order so every tie breaks the same way.
pub(super) const DIRS: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Bounds {
    pub min_x: i32,
    pub min_z: i32,
    pub max_x: i32,
    pub max_z: i32,
}

impl Bounds {
    pub fn width(&self) -> i32 {
        self.max_x - self.min_x + 1
    }
    pub fn depth(&self) -> i32 {
        self.max_z - self.min_z + 1
    }
    pub fn long_x(&self) -> bool {
        self.width() >= self.depth()
    }
}

/// The walkable cell just inside a door, and the direction into the unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Entry {
    pub cell: (i32, i32),
    pub inward: (i32, i32),
}

/// A unit's own coordinates: `v` runs from its front wall (0) to the back, `u` across.
#[derive(Clone, Copy, Debug)]
pub(super) struct Frame {
    ox: i32,
    oz: i32,
    /// From the front towards the back.
    pub n: (i32, i32),
    /// Across, from `u = 0` to `u = width - 1`.
    pub t: (i32, i32),
    pub width: i32,
    pub depth: i32,
    /// Cosine and sine of the angle the frame's grid is turned by against the blocks'.
    turn: Option<(f64, f64)>,
}

impl Frame {
    pub fn new(b: Bounds, n: (i32, i32)) -> Self {
        let t = (-n.1, n.0);
        let ox = if n.0 + t.0 > 0 { b.min_x } else { b.max_x };
        let oz = if n.1 + t.1 > 0 { b.min_z } else { b.max_z };
        let (width, depth) = if t.0 != 0 {
            (b.width(), b.depth())
        } else {
            (b.depth(), b.width())
        };
        Self {
            ox,
            oz,
            n,
            t,
            width,
            depth,
            turn: None,
        }
    }

    /// A block's cell in a grid turned by `turn`.
    pub fn turned((x, z): (i32, i32), (c, s): (f64, f64)) -> (i32, i32) {
        let (x, z) = (f64::from(x), f64::from(z));
        (
            (x * c + z * s).round() as i32,
            (z * c - x * s).round() as i32,
        )
    }

    /// As `new`, over bounds measured in the turned grid: `local` answers in that grid. The
    /// turn is under an eighth, so `n` and `t` still point the frame's way in the blocks'.
    pub fn with_turn(self, turn: (f64, f64)) -> Self {
        Self {
            turn: Some(turn),
            ..self
        }
    }

    pub fn world(&self, u: i32, v: i32) -> (i32, i32) {
        (
            self.ox + self.t.0 * u + self.n.0 * v,
            self.oz + self.t.1 * u + self.n.1 * v,
        )
    }

    pub fn local(&self, x: i32, z: i32) -> (i32, i32) {
        let (x, z) = self.turn.map_or((x, z), |turn| Self::turned((x, z), turn));
        let (dx, dz) = (x - self.ox, z - self.oz);
        (dx * self.t.0 + dz * self.t.1, dx * self.n.0 + dz * self.n.1)
    }

    /// A direction given in frame terms, as a world direction.
    pub fn dir(&self, du: i32, dv: i32) -> (i32, i32) {
        (self.t.0 * du + self.n.0 * dv, self.t.1 * du + self.n.1 * dv)
    }

    pub fn back(&self) -> (i32, i32) {
        self.n
    }

    pub fn front(&self) -> (i32, i32) {
        (-self.n.0, -self.n.1)
    }
}

/// Distance of every open cell of a unit from its nearest wall, 1 against the wall.
pub(super) struct Depth {
    min_x: i32,
    min_z: i32,
    w: i32,
    dist: Vec<i32>,
}

impl Depth {
    pub fn get(&self, x: i32, z: i32) -> i32 {
        let (dx, dz) = (x - self.min_x, z - self.min_z);
        if dx < 0 || dz < 0 || dx >= self.w {
            return 0;
        }
        self.dist
            .get((dz * self.w + dx) as usize)
            .copied()
            .unwrap_or(0)
    }
}

/// What a drawn plan makes of a cell.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Drawn {
    Hall,
    Wall,
    Room(usize),
}

/// Cells of the storey people get to.
struct Reached {
    /// The grid's corner and size.
    at: (i32, i32, i32, i32),
    on: Vec<bool>,
}

impl Reached {
    fn idx(&self, (x, z): (i32, i32)) -> Option<usize> {
        let (dx, dz) = (x - self.at.0, z - self.at.1);
        (dx >= 0 && dz >= 0 && dx < self.at.2 && dz < self.at.3)
            .then(|| (dz * self.at.2 + dx) as usize)
    }
    fn contains(&self, p: &(i32, i32)) -> bool {
        self.idx(*p).is_some_and(|i| self.on[i])
    }
    /// Whether the cell is new. One with a unit is always on the grid.
    fn insert(&mut self, p: (i32, i32)) -> bool {
        self.idx(p)
            .is_some_and(|i| !std::mem::replace(&mut self.on[i], true))
    }
}

/// Rooms off a corridor.
pub(super) struct Corridor {
    pub hall: u16,
    pub rooms: Vec<u16>,
}

pub(super) struct Canvas<'e, 'w> {
    pub editor: &'e mut WorldEditor<'w>,
    min_x: i32,
    min_z: i32,
    w: i32,
    h: i32,
    cells: Vec<Cell>,
    zones: Vec<u16>,
    entries: Vec<Option<Entry>>,
    /// Absolute Y of the floor slab.
    pub floor_y: i32,
    /// Absolute Y of the highest air row under the ceiling.
    pub top: i32,
    /// Block interior walls are built from.
    pub partition: Block,
    /// The lowest row of the partitions, where it differs.
    pub base: Option<Block>,
    /// Lower and upper half of the inner doors.
    pub leaf: (Block, Block),
    /// The unit being furnished: nothing is placed outside it. 0 places anywhere.
    focus: u16,
    /// Interior walls asked for, built or not, and the doors through them.
    planned: FnvHashSet<(i32, i32)>,
    built: FnvHashSet<(i32, i32)>,
    doors: FnvHashSet<(i32, i32)>,
    /// `planned` and `doors` again, a bit for each at every cell of the grid.
    lines: Vec<u8>,
    /// Cells `cuts` has walked, by the number of the walk.
    walked: RefCell<(u32, Vec<u32>)>,
    /// Outer walls and stairs, which no door goes through.
    fixed: FnvHashSet<(i32, i32)>,
    /// Holes in the floor, over the stairs from below.
    holes: FnvHashSet<(i32, i32)>,
    /// Cells beside a hole, where a fence goes if no way needs them.
    edges: FnvHashSet<(i32, i32)>,
    /// Where people come in: inside the outer doors, at the ladder.
    starts: Vec<(i32, i32)>,
    /// Cells of each unit, filled on demand and dropped when units change.
    by_zone: RefCell<FnvHashMap<u16, Vec<(i32, i32)>>>,
    /// The outer wall stands on the outline's own cells, rather than round them.
    edge_walls: bool,
    /// The ladder's cell, kept open to climb through from below, and the landings of stairs.
    shaft: Vec<(i32, i32)>,
    /// Cells whose floor slab has been relaid.
    floored: FnvHashSet<(i32, i32)>,
    /// The floor slab may be relaid: it is no ceiling of a storey below.
    relay_floor: bool,
    /// The outer doors, for rooms split off after they were handed out.
    outer: Vec<Entry>,
    /// Keep a way free from every start to every door and landing.
    clear_ways: bool,
    /// The cells of each stair.
    wells: Vec<Vec<(i32, i32)>>,
    /// Walls went up since the ways were last cleared.
    stale: bool,
    /// Rooms in which nothing is put that would cut their open floor in two.
    whole: FnvHashSet<u16>,
}

const PLANNED: u8 = 1;
const DOOR: u8 = 2;

impl<'e, 'w> Canvas<'e, 'w> {
    fn has_line(&self, p: (i32, i32), line: u8) -> bool {
        match self.idx(p.0, p.1) {
            Some(i) => self.lines[i] & line != 0,
            None if line == DOOR => self.doors.contains(&p),
            None => self.planned.contains(&p),
        }
    }

    fn is_planned(&self, p: (i32, i32)) -> bool {
        self.has_line(p, PLANNED)
    }

    fn is_door(&self, p: (i32, i32)) -> bool {
        self.has_line(p, DOOR)
    }

    fn plan_wall(&mut self, p: (i32, i32)) {
        self.planned.insert(p);
        if let Some(i) = self.idx(p.0, p.1) {
            self.lines[i] |= PLANNED;
        }
    }

    fn drop_wall(&mut self, p: (i32, i32)) {
        self.planned.remove(&p);
        if let Some(i) = self.idx(p.0, p.1) {
            self.lines[i] &= !PLANNED;
        }
    }

    fn plan_door(&mut self, p: (i32, i32)) {
        self.doors.insert(p);
        if let Some(i) = self.idx(p.0, p.1) {
            self.lines[i] |= DOOR;
        }
    }

    /// Reads the storey: a cell is free unless the shell fills it. `skip` drops cells.
    pub fn new(
        editor: &'e mut WorldEditor<'w>,
        footprint: &[(i32, i32)],
        floor_y: i32,
        top: i32,
        partition: Block,
        skip: &dyn Fn(i32, i32) -> bool,
        edge_walls: bool,
    ) -> Self {
        let min_x = footprint.iter().map(|c| c.0).min().unwrap_or(0);
        let max_x = footprint.iter().map(|c| c.0).max().unwrap_or(-1);
        let min_z = footprint.iter().map(|c| c.1).min().unwrap_or(0);
        let max_z = footprint.iter().map(|c| c.1).max().unwrap_or(-1);
        let w = (max_x - min_x + 1).max(0);
        let h = (max_z - min_z + 1).max(0);
        let mut cells = vec![Cell::Out; (w * h) as usize];
        let mut zones = vec![0u16; (w * h) as usize];
        for &(x, z) in footprint {
            if skip(x, z) {
                continue;
            }
            let i = ((z - min_z) * w + (x - min_x)) as usize;
            cells[i] = if editor.get_block_absolute(x, floor_y + 1, z).is_some() {
                Cell::Solid
            } else {
                Cell::Free
            };
            zones[i] = 1;
        }
        Self {
            editor,
            min_x,
            min_z,
            w,
            h,
            cells,
            zones,
            entries: vec![None, None],
            floor_y,
            top,
            partition,
            base: None,
            leaf: (DARK_OAK_DOOR_LOWER, DARK_OAK_DOOR_UPPER),
            focus: 0,
            planned: FnvHashSet::default(),
            built: FnvHashSet::default(),
            doors: FnvHashSet::default(),
            lines: vec![0; (w * h) as usize],
            walked: RefCell::new((0, vec![0; (w * h) as usize])),
            fixed: FnvHashSet::default(),
            holes: FnvHashSet::default(),
            edges: FnvHashSet::default(),
            starts: Vec::new(),
            by_zone: RefCell::new(FnvHashMap::default()),
            edge_walls,
            shaft: Vec::new(),
            floored: FnvHashSet::default(),
            relay_floor: true,
            outer: Vec::new(),
            clear_ways: false,
            wells: Vec::new(),
            stale: false,
            whole: FnvHashSet::default(),
        }
    }

    /// The ladder's cell, which nothing may cover.
    pub fn set_shaft(&mut self, cell: (i32, i32)) {
        self.shaft.push(cell);
        self.keep(cell.0, cell.1);
    }

    /// From here on furniture leaves a way free to every door and landing.
    pub fn clear_ways(&mut self) {
        (self.clear_ways, self.stale) = (true, true);
    }

    /// The shortest ways from the starts to every door and landing stay empty. Found on the
    /// outline and the planned walls, as in `connect`, so tiles agree.
    fn keep_ways(&mut self) {
        self.stale = false;
        // Past a hole in the floor only where nothing else leads there.
        let safe = (!self.edges.is_empty()).then(|| self.ways(true).0);
        // The farthest cell too, or a storey of one room could be filled up round its landing.
        let (all, far) = self.ways(false);
        let goals = self.doors.iter().chain(&self.shaft).copied().chain(far);
        // A room kept whole needs no way kept in it, but past a hole in its floor.
        let holed: FnvHashSet<u16> = self
            .edges
            .iter()
            .map(|&(x, z)| self.zone_of(x, z))
            .collect();
        for goal in goals.collect::<Vec<_>>() {
            let safe = safe.as_ref().filter(|safe| safe.contains_key(&goal));
            let from = safe.unwrap_or(&all);
            let mut c = goal;
            while let Some(&back) = from.get(&c).filter(|&&back| back != c) {
                c = back;
                let zone = self.zone_of(c.0, c.1);
                if !self.is_whole(zone) || holed.contains(&zone) {
                    self.keep(c.0, c.1);
                }
            }
        }
    }

    /// The way back from every cell to a start, and the farthest cell.
    fn ways(&self, off_edges: bool) -> (WayBack, Option<(i32, i32)>) {
        let mut from = WayBack::default();
        let mut queue: VecDeque<(i32, i32)> = self.starts.iter().copied().collect();
        from.extend(queue.iter().map(|&c| (c, c)));
        let mut far = None;
        while let Some(c) = queue.pop_front() {
            far = Some(c);
            for (dx, dz) in DIRS {
                let n = (c.0 + dx, c.1 + dz);
                let open = !from.contains_key(&n)
                    && self.zone_of(n.0, n.1) != 0
                    && (!self.is_planned(n) || self.is_door(n))
                    && !(off_edges && self.edges.contains(&n));
                if open {
                    from.insert(n, c);
                    queue.push_back(n);
                }
            }
        }
        (from, far)
    }

    /// A cell nobody walks through, for the way every part of the storey is reached.
    pub fn shut(&mut self, x: i32, z: i32) {
        self.plan_wall((x, z));
        self.fixed.insert((x, z));
    }

    /// Cells where the floor is open to the stairs below.
    pub fn open_floor(&mut self, holes: Vec<(i32, i32)>) {
        self.holes = holes.into_iter().collect();
        for &(x, z) in &self.holes {
            self.edges.extend(DIRS.map(|d| (x + d.0, z + d.1)));
        }
        self.edges.retain(|c| !self.holes.contains(c));
    }

    /// The floor beside the holes over the stairs.
    pub fn edges(&self) -> &FnvHashSet<(i32, i32)> {
        &self.edges
    }

    /// Fences the holes where no wall, no furniture and no way is.
    pub fn fence_holes(&mut self, fence: Block) {
        if self.stale {
            self.keep_ways();
        }
        let free = |c: &Self, p: (i32, i32)| c.cell(p.0, p.1) == Cell::Free && !c.is_planned(p);
        let mut line: FnvHashSet<(i32, i32)> = self
            .edges
            .iter()
            .copied()
            .filter(|&p| free(self, p))
            .collect();
        // Round a corner too, or one slips through between two posts.
        let corners: Vec<(i32, i32)> = self
            .holes
            .iter()
            .flat_map(|&(x, z)| [(1, 1), (1, -1), (-1, 1), (-1, -1)].map(|d| ((x, z), d)))
            .filter(|&((x, z), d)| line.contains(&(x + d.0, z)) && line.contains(&(x, z + d.1)))
            .map(|((x, z), d)| (x + d.0, z + d.1))
            .filter(|&p| free(self, p))
            .collect();
        line.extend(corners);
        for &(x, z) in &line {
            // Joined to the next fence and to walls; posts alone would let people through.
            let arms: Vec<(&str, &str)> = [(1, 0), (0, -1), (0, 1), (-1, 0)]
                .into_iter()
                .filter(|d| {
                    let n = (x + d.0, z + d.1);
                    let wall = self.is_planned(n) && !self.is_door(n) && !self.holes.contains(&n);
                    wall || line.contains(&n)
                })
                .map(|d| (facing(d), "true"))
                .collect();
            // In place of a carpet, which leaves its cell free.
            self.editor.set_block_with_properties_absolute(
                cached_prop_block(fence, &arms),
                x,
                self.floor_y + 1,
                z,
                None,
                Some(&[]),
            );
            self.set_cell(x, z, Cell::Used);
        }
    }

    /// Takes a cell off the floor, as under a stair.
    pub fn block(&mut self, x: i32, z: i32) {
        self.shut(x, z);
        if self.cell(x, z) != Cell::Out {
            self.set_cell(x, z, Cell::Solid);
        }
    }

    /// The blind corners of a hall of columns `h0..=h1` before and behind its stairs, on whose
    /// other side one walks past.
    pub fn nooks(&self, f: &Frame, (h0, h1): (i32, i32), (v0, v1): (i32, i32)) -> Vec<Nook> {
        let local = |c: &(i32, i32)| f.local(c.0, c.1);
        let within = |c: &(i32, i32)| (h0..=h1).contains(&c.0) && (v0..=v1).contains(&c.1);
        let well: Vec<_> = self
            .wells
            .iter()
            .flatten()
            .map(local)
            .filter(within)
            .collect();
        let ways: Vec<_> = self.shaft.iter().map(local).filter(within).collect();
        let span = |of: &dyn Fn(&(i32, i32)) -> i32| {
            Some((well.iter().map(of).min()?, well.iter().map(of).max()?))
        };
        let (Some((a0, a1)), Some((b0, b1))) = (span(&|c| c.0), span(&|c| c.1)) else {
            return Vec::new();
        };
        let (low, high) = (a0 - h0, h1 - a1);
        if low.max(high) < 1 {
            return Vec::new();
        }
        let (side, u) = if low >= high {
            (1, (a0, h1))
        } else {
            (0, (h0, a1))
        };
        let mut out = Vec::new();
        if v1 - b1 >= 2 && !ways.iter().any(|c| c.1 > b1) {
            out.push(Nook {
                side,
                u,
                v: (b1 + 1, v1),
                wall: b1 + 1,
            });
        }
        if b0 - v0 >= 2 && !ways.iter().any(|c| c.1 < b0) {
            out.push(Nook {
                side,
                u,
                v: (v0, b0 - 1),
                wall: b0 - 1,
            });
        }
        out.retain(|k| {
            (k.u.0..=k.u.1).all(|u| {
                (k.v.0..=k.v.1).all(|v| {
                    let (x, z) = f.world(u, v);
                    !matches!(self.cell(x, z), Cell::Keep | Cell::Door | Cell::Used)
                })
            })
        });
        out
    }

    /// Whether more of a hall lies behind its stairs than before them.
    fn far_end(&self, f: &Frame, zone: u16) -> bool {
        let rows = self
            .cells_any(zone)
            .into_iter()
            .map(|c| f.local(c.0, c.1).1);
        let (lo, hi) = rows.fold((i32::MAX, i32::MIN), |(a, b), v| (a.min(v), b.max(v)));
        let wells = self
            .wells
            .iter()
            .flatten()
            .filter(|c| self.zone_of(c.0, c.1) == zone);
        let (sum, n) = wells.fold((0, 0), |(s, n), c| (s + f.local(c.0, c.1).1, n + 1));
        n == 0 || sum * 2 <= n * (lo + hi)
    }

    /// The cells of a hall one goes to: at its doors and on its stairs.
    pub fn stops(&self, zone: u16) -> Vec<(i32, i32)> {
        self.cells_any(zone)
            .into_iter()
            .filter(|c| {
                self.shaft.contains(c)
                    || self.wells.iter().any(|w| w.contains(c))
                    || self.outer.iter().any(|e| e.cell == *c)
                    || DIRS.iter().any(|d| self.is_door((c.0 + d.0, c.1 + d.1)))
            })
            .collect()
    }

    /// The cells one stair stands on or over.
    pub fn well(&mut self, cells: Vec<(i32, i32)>) {
        self.wells.push(cells);
    }

    /// A cell people reach the storey from.
    pub fn add_start(&mut self, cell: (i32, i32)) {
        self.starts.push(cell);
    }

    /// Furnish only `zone` until told otherwise.
    pub fn focus(&mut self, zone: u16) {
        self.focus = zone;
    }

    fn in_focus(&self, x: i32, z: i32) -> bool {
        self.focus == 0 || self.zone_of(x, z) == self.focus
    }

    fn idx(&self, x: i32, z: i32) -> Option<usize> {
        let (dx, dz) = (x - self.min_x, z - self.min_z);
        (dx >= 0 && dz >= 0 && dx < self.w && dz < self.h).then(|| (dz * self.w + dx) as usize)
    }

    pub fn cell(&self, x: i32, z: i32) -> Cell {
        self.idx(x, z).map_or(Cell::Out, |i| self.cells[i])
    }

    fn set_cell(&mut self, x: i32, z: i32, cell: Cell) {
        if let Some(i) = self.idx(x, z) {
            self.cells[i] = cell;
        }
    }

    pub fn zone_of(&self, x: i32, z: i32) -> u16 {
        self.idx(x, z).map_or(0, |i| self.zones[i])
    }

    /// Air rows between the floor and the ceiling.
    pub fn headroom(&self) -> i32 {
        self.top - self.floor_y
    }

    /// Free, and part of the unit being furnished.
    pub fn is_free(&self, x: i32, z: i32) -> bool {
        self.bare(x, z) && !self.cuts(&[(x, z)])
    }

    /// From here on the open floor of these rooms stays in one piece, whatever is put there.
    pub fn keep_whole(&mut self, rooms: impl Iterator<Item = u16>) {
        self.whole.extend(rooms);
    }

    /// Whether the floor of a unit stays in one piece.
    pub fn is_whole(&self, zone: u16) -> bool {
        self.whole.contains(&zone)
    }

    /// Whether something on all of `cells` would part the rest of a room kept whole.
    pub fn cuts(&self, cells: &[(i32, i32)]) -> bool {
        let zone = self.zone_of(cells[0].0, cells[0].1);
        if !self.is_whole(zone) {
            return false;
        }
        let floor = |p: (i32, i32)| {
            matches!(self.cell(p.0, p.1), Cell::Free | Cell::Keep) && self.floor_cell(p.0, p.1)
        };
        let open =
            |p: (i32, i32)| self.zone_of(p.0, p.1) == zone && floor(p) && !cells.contains(&p);
        // A door, or a gap to another unit, where neither wall nor door is between them.
        let gap = |p: (i32, i32)| {
            self.is_door(p) || ![0, zone].contains(&self.zone_of(p.0, p.1)) && floor(p)
        };
        if cells
            .iter()
            .any(|&(x, z)| DIRS.iter().any(|d| gap((x + d.0, z + d.1))))
        {
            return true;
        }
        // Mostly the cells right round it already join its open sides.
        if let [(x, z)] = *cells {
            const RING: [(i32, i32); 8] = [
                (1, 0),
                (1, 1),
                (0, 1),
                (-1, 1),
                (-1, 0),
                (-1, -1),
                (0, -1),
                (1, -1),
            ];
            let ring = RING.map(|d| open((x + d.0, z + d.1)));
            let sides = (0..8).step_by(2).filter(|&i| ring[i]).count();
            let joined = (0..8)
                .step_by(2)
                .filter(|&i| ring[i] && ring[i + 1] && ring[(i + 2) % 8])
                .count();
            if sides <= joined + 1 {
                return false;
            }
        }
        let mut beside: Vec<(i32, i32)> = cells
            .iter()
            .flat_map(|&(x, z)| DIRS.map(|d| (x + d.0, z + d.1)))
            .filter(|&p| open(p))
            .collect();
        beside.sort_unstable();
        beside.dedup();
        let Some(&first) = beside.first() else {
            return false;
        };
        let mut walked = self.walked.borrow_mut();
        let (walk, walked) = &mut *walked;
        *walk += 1;
        let mut new = |p: (i32, i32)| {
            self.idx(p.0, p.1)
                .is_some_and(|i| std::mem::replace(&mut walked[i], *walk) != *walk)
        };
        new(first);
        let mut seen = vec![first];
        let mut i = 0;
        while i < seen.len() {
            let (x, z) = seen[i];
            i += 1;
            beside.retain(|&p| p != (x, z));
            if beside.is_empty() {
                return false;
            }
            for n in DIRS.map(|d| (x + d.0, z + d.1)) {
                if new(n) && open(n) {
                    seen.push(n);
                }
            }
        }
        true
    }

    fn bare(&self, x: i32, z: i32) -> bool {
        self.cell(x, z) == Cell::Free && self.in_focus(x, z)
    }

    pub fn walkable(&self, x: i32, z: i32) -> bool {
        matches!(self.cell(x, z), Cell::Free | Cell::Keep)
    }

    /// Open space of one unit, furnished or not.
    fn open_in(&self, zone: u16, x: i32, z: i32) -> bool {
        self.zone_of(x, z) == zone
            && matches!(self.cell(x, z), Cell::Free | Cell::Keep | Cell::Used)
    }

    pub fn keep(&mut self, x: i32, z: i32) {
        if self.cell(x, z) == Cell::Free {
            self.set_cell(x, z, Cell::Keep);
        }
    }

    /// Open cells of a unit, row by row.
    pub fn cells(&self, zone: u16) -> Vec<(i32, i32)> {
        self.cells_any(zone)
            .into_iter()
            .filter(|&(x, z)| matches!(self.cell(x, z), Cell::Free | Cell::Keep | Cell::Used))
            .collect()
    }

    /// Every cell of a unit regardless of contents, which differ between tiles.
    pub fn cells_any(&self, zone: u16) -> Vec<(i32, i32)> {
        self.with_cells(zone, <[_]>::to_vec)
    }

    fn with_cells<T>(&self, zone: u16, of: impl FnOnce(&[(i32, i32)]) -> T) -> T {
        let mut cache = self.by_zone.borrow_mut();
        if cache.is_empty() {
            for dz in 0..self.h {
                for dx in 0..self.w {
                    let i = (dz * self.w + dx) as usize;
                    if self.zones[i] != 0 && self.cells[i] != Cell::Out {
                        cache
                            .entry(self.zones[i])
                            .or_default()
                            .push((self.min_x + dx, self.min_z + dz));
                    }
                }
            }
        }
        of(cache.get(&zone).map_or(&[], Vec::as_slice))
    }

    /// The storey as planned: cells to stand in, whether furnished, and the doors.
    #[allow(clippy::type_complexity)]
    pub fn plan(&self) -> (FnvHashMap<(i32, i32), bool>, FnvHashSet<(i32, i32)>) {
        let at = |i: usize| {
            (
                self.min_x + i as i32 % self.w,
                self.min_z + i as i32 / self.w,
            )
        };
        let open = self.cells.iter().enumerate().filter_map(|(i, cell)| {
            let open = matches!(cell, Cell::Free | Cell::Keep | Cell::Used);
            open.then(|| (at(i), *cell == Cell::Used))
        });
        (open.collect(), self.doors.iter().copied().collect())
    }

    /// Moves a cell to another unit.
    fn set_zone(&mut self, i: usize, zone: u16) {
        self.zones[i] = zone;
        self.by_zone.get_mut().clear();
    }

    /// Size of a unit in cells, for the decisions that depend on it.
    pub fn area(&self, zone: u16) -> usize {
        self.with_cells(zone, <[_]>::len)
    }

    pub fn bounds(&self, zone: u16) -> Option<Bounds> {
        self.with_cells(zone, |cells| {
            Some(Bounds {
                min_x: cells.iter().map(|c| c.0).min()?,
                min_z: cells.iter().map(|c| c.1).min()?,
                max_x: cells.iter().map(|c| c.0).max()?,
                max_z: cells.iter().map(|c| c.1).max()?,
            })
        })
    }

    fn add_zone(&mut self) -> u16 {
        self.entries.push(None);
        (self.entries.len() - 1) as u16
    }

    pub fn entry(&self, zone: u16) -> Option<Entry> {
        self.entries.get(zone as usize).copied().flatten()
    }

    /// Keeps the way in clear before walls go up.
    pub fn reserve_entrances(&mut self, doors: &[Entry]) {
        for door in doors {
            let (x, z) = door.cell;
            self.keep(x, z);
            self.keep(x + door.inward.0, z + door.inward.1);
        }
    }

    /// Outer doors; the first one into a unit becomes its entry.
    pub fn add_entrances(&mut self, doors: &[Entry]) {
        let mut claimed: Vec<u16> = Vec::new();
        for door in doors {
            let zone = self.zone_of(door.cell.0, door.cell.1);
            if zone == 0 {
                continue;
            }
            let (x, z) = door.cell;
            self.keep(x, z);
            self.keep(x + door.inward.0, z + door.inward.1);
            self.starts.push((x, z));
            self.outer.push(*door);
            if !claimed.contains(&zone) {
                claimed.push(zone);
                if let Some(slot) = self.entries.get_mut(zone as usize) {
                    *slot = Some(*door);
                }
            }
        }
    }

    /// Keep the cells inside every door in the shell clear, mapped or not.
    pub fn clear_doorways(&mut self) {
        let mut keep = Vec::new();
        for (x, z) in self.cells_all() {
            if self.cell(x, z) != Cell::Free {
                continue;
            }
            for (dx, dz) in DIRS {
                let door = self
                    .editor
                    .get_block_absolute(x + dx, self.floor_y + 1, z + dz)
                    .is_some_and(|b| b.name().ends_with("_door"));
                if door && self.cell(x + dx, z + dz) != Cell::Door {
                    keep.push((x, z));
                    keep.push((x - dx, z - dz));
                }
            }
        }
        for (x, z) in keep {
            self.keep(x, z);
        }
    }

    fn cells_all(&self) -> Vec<(i32, i32)> {
        let mut out = Vec::new();
        for dz in 0..self.h {
            for dx in 0..self.w {
                if self.cells[(dz * self.w + dx) as usize] != Cell::Out {
                    out.push((self.min_x + dx, self.min_z + dz));
                }
            }
        }
        out
    }

    /// Facing of the unit: from its entry inwards, else along its long axis.
    pub fn frame(&self, zone: u16) -> Option<Frame> {
        let b = self.bounds(zone)?;
        let n = match self.entry(zone) {
            Some(e) => e.inward,
            None if b.long_x() => (1, 0),
            None => (0, 1),
        };
        Some(Frame::new(b, n))
    }

    /// Facing along the long axis, with the entry at the front end.
    pub fn long_frame(&self, zone: u16) -> Option<Frame> {
        let b = self.bounds(zone)?;
        let positive = if b.long_x() { (1, 0) } else { (0, 1) };
        let frame = Frame::new(b, positive);
        let n = match self.entry(zone) {
            Some(e) if frame.local(e.cell.0, e.cell.1).1 > frame.depth / 2 => {
                (-positive.0, -positive.1)
            }
            _ => positive,
        };
        Some(Frame::new(b, n))
    }

    /// True when the neighbour at `d` closes this unit off: shell, partition or another unit.
    pub fn closed_towards(&self, zone: u16, x: i32, z: i32, d: (i32, i32)) -> bool {
        !self.open_in(zone, x + d.0, z + d.1)
    }

    /// Direction into the unit from a wall the free cell stands against.
    pub fn edge_normal(&self, zone: u16, x: i32, z: i32) -> Option<(i32, i32)> {
        if self.zone_of(x, z) != zone {
            return None;
        }
        DIRS.iter()
            .find(|&&d| self.closed_towards(zone, x, z, d))
            .map(|&(dx, dz)| (-dx, -dz))
    }

    /// Free cells standing against a wall of the unit, with the direction into the room.
    pub fn wall_cells(&self, zone: u16) -> Vec<((i32, i32), (i32, i32))> {
        self.cells(zone)
            .into_iter()
            .filter(|&(x, z)| self.cell(x, z) == Cell::Free)
            .filter_map(|(x, z)| self.edge_normal(zone, x, z).map(|n| ((x, z), n)))
            .collect()
    }

    pub fn depth(&self, zone: u16) -> Depth {
        let mut dist = vec![0i32; (self.w * self.h) as usize];
        let mut queue = VecDeque::new();
        for (x, z) in self.cells(zone) {
            if DIRS.iter().any(|&d| self.closed_towards(zone, x, z, d)) {
                let i = self.idx(x, z).unwrap();
                dist[i] = 1;
                queue.push_back((x, z));
            }
        }
        while let Some((x, z)) = queue.pop_front() {
            let here = dist[self.idx(x, z).unwrap()];
            for (dx, dz) in DIRS {
                let (nx, nz) = (x + dx, z + dz);
                if !self.open_in(zone, nx, nz) {
                    continue;
                }
                let i = self.idx(nx, nz).unwrap();
                if dist[i] == 0 {
                    dist[i] = here + 1;
                    queue.push_back((nx, nz));
                }
            }
        }
        Depth {
            min_x: self.min_x,
            min_z: self.min_z,
            w: self.w,
            dist,
        }
    }

    /// Places a block `dy` rows up. Standing height needs a free cell and furnishes it.
    pub fn put(&mut self, x: i32, dy: i32, z: i32, block: Block) -> bool {
        self.put_with(x, dy, z, BlockWithProperties::simple(block))
    }

    pub fn put_with(&mut self, x: i32, dy: i32, z: i32, block: BlockWithProperties) -> bool {
        if dy < 0 || dy > self.headroom() || !self.in_focus(x, z) {
            return false;
        }
        if self.stale {
            self.keep_ways();
        }
        match self.cell(x, z) {
            Cell::Free if (1..=2).contains(&dy) && self.cuts(&[(x, z)]) => return false,
            // Nobody walks under what hangs at head height.
            Cell::Free if dy == 1 || dy == 2 && self.is_whole(self.zone_of(x, z)) => {
                self.set_cell(x, z, Cell::Used)
            }
            // Nothing hangs at head height over a way.
            Cell::Keep if dy == 2 && self.clear_ways => return false,
            Cell::Free | Cell::Used | Cell::Keep if dy != 1 => {}
            _ => return false,
        }
        // Hidden light hung under the ceiling gives way to what stands there.
        self.editor.set_block_with_properties_absolute(
            block,
            x,
            self.floor_y + dy,
            z,
            Some(&[LIGHT]),
            None,
        );
        true
    }

    /// Stacks blocks upwards from standing height, stopping under the ceiling.
    pub fn stack(&mut self, x: i32, z: i32, blocks: &[Block]) -> bool {
        if !self.is_free(x, z) {
            return false;
        }
        for (i, &b) in blocks.iter().enumerate() {
            self.put(x, 1 + i as i32, z, b);
        }
        true
    }

    /// Keeps the floor slab as it is, being the ceiling of the storey below.
    pub fn hold_floor(&mut self) {
        self.relay_floor = false;
    }

    /// Replaces the floor slab under a cell, but not where the ladder comes up.
    pub fn floor(&mut self, x: i32, z: i32, block: Block) {
        if self.relay_floor
            && !self.shaft.contains(&(x, z))
            && self.in_focus(x, z)
            && matches!(self.cell(x, z), Cell::Free | Cell::Keep | Cell::Used)
        {
            self.editor
                .set_block_absolute(block, x, self.floor_y, z, None, Some(&[]));
            self.floored.insert((x, z));
        }
    }

    /// The floor of a home under a look, laid on upper storeys too: there its boards are the
    /// ceiling below.
    pub fn boards(&mut self, x: i32, z: i32, block: Block) {
        if self.shaft.contains(&(x, z))
            || !self.in_focus(x, z)
            || !matches!(self.cell(x, z), Cell::Free | Cell::Keep | Cell::Used)
        {
            return;
        }
        // Bamboo boards come as a full slab only.
        let laid = if block == BAMBOO_SLAB {
            cached_prop_block(block, &[("type", "double"), ("waterlogged", "false")])
        } else {
            BlockWithProperties::simple(block)
        };
        self.editor
            .set_block_with_properties_absolute(laid, x, self.floor_y, z, None, Some(&[]));
        self.floored.insert((x, z));
    }

    /// Whether a cell's floor has been relaid already.
    pub fn floored(&self, x: i32, z: i32) -> bool {
        self.floored.contains(&(x, z))
    }

    /// Zones so far, the unzoned 0 among them; rooms split off later number from here.
    pub fn zone_count(&self) -> u16 {
        self.entries.len() as u16
    }

    /// Tall enough for lamps hung on chains below the ceiling.
    pub fn tall(&self) -> bool {
        self.headroom() >= CHANDELIER_MIN_HEADROOM
    }

    /// A wall-mounted block above a free cell, kept only where a wall stands behind it.
    pub fn mount(&mut self, x: i32, dy: i32, z: i32, inward: (i32, i32), block: Block) -> bool {
        let behind = (x - inward.0, z - inward.1);
        let backed = !matches!(
            self.cell(behind.0, behind.1),
            Cell::Free | Cell::Keep | Cell::Used
        ) || self
            .editor
            .get_block_absolute(behind.0, self.floor_y + dy, behind.1)
            .is_some();
        backed && self.put(x, dy, z, block)
    }

    /// True when the wall behind an edge cell has a window at eye height.
    pub fn window_behind(&self, x: i32, z: i32, inward: (i32, i32)) -> bool {
        let (bx, bz) = (x - inward.0, z - inward.1);
        self.editor
            .get_block_absolute(bx, self.floor_y + 2, bz)
            .is_some_and(|b| {
                let name = b.name();
                name.contains("glass") || name.contains("pane")
            })
    }

    /// Chandeliers in tall rooms, and a light wherever a room has none nearby; an
    /// invisible one when `hidden`. Each cell decides from its own neighbourhood, so
    /// tiles agree.
    pub fn light_up(&mut self, slab: Block, slab_above: bool, hidden: bool) {
        let headroom = self.headroom();
        // Low rooms sink lights into a slab, under the roof into their own floor.
        let sunk = if slab_above {
            self.top + 1
        } else {
            self.floor_y
        };
        let open: Vec<(i32, i32)> = self
            .cells_all()
            .into_iter()
            .filter(|&(x, z)| {
                self.zone_of(x, z) != 0
                    && matches!(self.cell(x, z), Cell::Free | Cell::Keep | Cell::Used)
            })
            .collect();
        let mut lit: std::collections::HashSet<(i32, i32)> = open
            .iter()
            .copied()
            .filter(|&(x, z)| {
                [self.top, sunk].iter().any(|&y| {
                    self.editor
                        .get_block_absolute(x, y, z)
                        .is_some_and(is_light)
                })
            })
            .collect();

        if headroom >= CHANDELIER_MIN_HEADROOM {
            let chain = cached_prop_block(CHAIN_X, &[("axis", "y")]);
            for &(x, z) in &open {
                if x.rem_euclid(5) != 2 || z.rem_euclid(5) != 2 || !self.walkable(x, z) {
                    continue;
                }
                // In place of the hidden light hung there.
                for dy in CHANDELIER_DROP + 1..=headroom {
                    self.editor.set_block_with_properties_absolute(
                        chain.clone(),
                        x,
                        self.floor_y + dy,
                        z,
                        Some(&[LIGHT]),
                        None,
                    );
                }
                self.editor.set_block_with_properties_absolute(
                    hanging_lantern(),
                    x,
                    self.floor_y + CHANDELIER_DROP,
                    z,
                    Some(&[LIGHT]),
                    None,
                );
                lit.insert((x, z));
            }
        }

        for &(x, z) in &open {
            if (x + 2 * z).rem_euclid(5) != 0 {
                continue;
            }
            let zone = self.zone_of(x, z);
            let near = (-2..=2).any(|dx| {
                (-2..=2).any(|dz| {
                    lit.contains(&(x + dx, z + dz)) && self.zone_of(x + dx, z + dz) == zone
                })
            });
            if near {
                continue;
            }
            if hidden {
                self.editor
                    .set_block_absolute(LIGHT, x, self.top, z, None, None);
            } else if headroom >= 3 {
                self.editor
                    .set_block_absolute(GLOWSTONE, x, self.top, z, None, None);
            } else if sunk == self.floor_y && self.floored.contains(&(x, z)) {
                // Into the floor the room has relaid.
                self.editor
                    .set_block_absolute(GLOWSTONE, x, sunk, z, None, Some(&[]));
            } else {
                self.editor
                    .set_block_absolute(GLOWSTONE, x, sunk, z, Some(&[slab]), None);
            }
        }
    }

    /// Interior wall from floor to ceiling.
    pub fn partition(&mut self, x: i32, z: i32) {
        // A landing in a wall's line stays a gap in it.
        if self.clear_ways && self.shaft.contains(&(x, z)) {
            return;
        }
        self.plan_wall((x, z));
        self.stale = self.clear_ways;
        if self.cell(x, z) != Cell::Free {
            return;
        }
        self.built.insert((x, z));
        for y in self.floor_y + 1..=self.top {
            let row = self.base.filter(|_| y == self.floor_y + 1);
            let block = row.unwrap_or(self.partition);
            self.editor
                .set_block_absolute(block, x, y, z, Some(&[LIGHT]), None);
        }
        self.set_cell(x, z, Cell::Solid);
    }

    /// Interior door in a partition, passable along `across`.
    pub fn door(&mut self, x: i32, z: i32, across: (i32, i32)) {
        if self.fixed.contains(&(x, z)) {
            return;
        }
        // The wall round a stair may stand there already.
        if self.clear_ways && self.is_planned((x, z)) {
            self.open_wall((x, z), across);
            return;
        }
        self.plan_door((x, z));
        self.stale = self.clear_ways;
        if self.cell(x, z) != Cell::Free {
            return;
        }
        let facing = facing(across);
        let lower = cached_prop_block(
            self.leaf.0,
            &[("half", "lower"), ("facing", facing), ("hinge", "left")],
        );
        let upper = cached_prop_block(
            self.leaf.1,
            &[("half", "upper"), ("facing", facing), ("hinge", "left")],
        );
        self.editor.set_block_with_properties_absolute(
            lower,
            x,
            self.floor_y + 1,
            z,
            Some(&[LIGHT]),
            None,
        );
        if self.headroom() >= 2 {
            self.editor.set_block_with_properties_absolute(
                upper,
                x,
                self.floor_y + 2,
                z,
                Some(&[LIGHT]),
                None,
            );
        }
        for y in self.floor_y + 3..=self.top {
            self.editor
                .set_block_absolute(self.partition, x, y, z, Some(&[LIGHT]), None);
        }
        self.set_cell(x, z, Cell::Door);
        self.keep(x + across.0, z + across.1);
        self.keep(x - across.0, z - across.1);
    }

    /// Gives each cell to its nearest anchor and walls the units apart, one door per
    /// border. Returns unit ids in anchor order.
    pub fn split_nearest(&mut self, anchors: &[(i32, i32)]) -> Vec<u16> {
        let ids: Vec<u16> = anchors.iter().map(|_| self.add_zone()).collect();
        if ids.len() < 2 {
            for z in &ids {
                self.relabel(1, *z);
            }
            return ids;
        }
        for (x, z) in self.cells_all() {
            let i = self.idx(x, z).unwrap();
            if self.zones[i] != 1 {
                continue;
            }
            let nearest = anchors
                .iter()
                .enumerate()
                .min_by_key(|(_, a)| {
                    let (dx, dz) = ((x - a.0) as i64, (z - a.1) as i64);
                    dx * dx + dz * dz
                })
                .map(|(k, _)| k)
                .unwrap_or(0);
            self.set_zone(i, ids[nearest]);
        }
        self.wall_between_zones();
        self.connect();
        ids
    }

    fn relabel(&mut self, from: u16, to: u16) {
        for z in self.zones.iter_mut() {
            if *z == from {
                *z = to;
            }
        }
        self.by_zone.get_mut().clear();
    }

    /// Walls on every border between units, with a door in its middle.
    fn wall_between_zones(&mut self) {
        // (lower zone, higher zone) -> wall cells of that border, row by row.
        let mut borders: BTreeMap<(u16, u16), Vec<(i32, i32)>> = BTreeMap::new();
        for (x, z) in self.cells_all() {
            let here = self.zone_of(x, z);
            for (dx, dz) in DIRS {
                let (nx, nz) = (x + dx, z + dz);
                let there = self.zone_of(nx, nz);
                if there == 0 || there == here || self.cell(nx, nz) == Cell::Out {
                    continue;
                }
                if here > there {
                    let cells = borders.entry((there, here)).or_default();
                    if !cells.contains(&(x, z)) {
                        cells.push((x, z));
                    }
                }
            }
        }
        for ((low, high), cells) in borders {
            let door = self.pick_door(&cells, low, high);
            for &(x, z) in &cells {
                if Some((x, z)) != door.map(|d| d.0) {
                    self.partition(x, z);
                }
            }
            if let Some(((x, z), across)) = door {
                self.door(x, z, across);
                self.set_entry_if_none(high, (x + across.0, z + across.1), across);
                self.set_entry_if_none(low, (x - across.0, z - across.1), (-across.0, -across.1));
            }
        }
    }

    /// Hands rooms split off after the outer doors went out the door that opens into them.
    pub fn claim_entries(&mut self, zones: &[u16]) {
        for door in self.outer.clone() {
            let zone = self.zone_of(door.cell.0, door.cell.1);
            if zones.contains(&zone) {
                self.set_entry_if_none(zone, door.cell, door.inward);
            }
        }
    }

    fn set_entry_if_none(&mut self, zone: u16, cell: (i32, i32), inward: (i32, i32)) {
        if let Some(slot) = self.entries.get_mut(zone as usize) {
            slot.get_or_insert(Entry { cell, inward });
        }
    }

    /// A border cell with `low` on one side and `high` across, nearest the middle.
    fn pick_door(
        &self,
        cells: &[(i32, i32)],
        low: u16,
        high: u16,
    ) -> Option<((i32, i32), (i32, i32))> {
        let mid = cells.len() / 2;
        let mut order: Vec<usize> = (0..cells.len()).collect();
        order.sort_by_key(|&i| (i as i64 - mid as i64).abs());
        for i in order {
            let (x, z) = cells[i];
            for (dx, dz) in DIRS {
                let (bx, bz) = (x - dx, z - dz);
                let (fx, fz) = (x + dx, z + dz);
                if self.zone_of(bx, bz) == low
                    && self.walkable(bx, bz)
                    && self.zone_of(fx, fz) == high
                    && self.walkable(fx, fz)
                {
                    return Some(((x, z), (dx, dz)));
                }
            }
        }
        None
    }

    /// True for a cell of the storey inside its outer wall: off the outline where the
    /// wall stands on it. From the footprint, so tiles agree.
    pub fn inner(&self, x: i32, z: i32) -> bool {
        // A wall standing inside the outline, as on a slanting edge, is no floor either.
        !matches!(self.cell(x, z), Cell::Out | Cell::Solid)
            && (!self.edge_walls
                || DIRS
                    .iter()
                    .all(|&(dx, dz)| self.cell(x + dx, z + dz) != Cell::Out))
    }

    /// Room floor from the footprint: off the outer wall and clear of interior walls and doors.
    pub fn floor_cell(&self, x: i32, z: i32) -> bool {
        !self.has_line((x, z), PLANNED | DOOR) && self.inner(x, z)
    }

    /// Hangs a lamp from the ceiling over an open cell, in place of hidden light there.
    pub fn hang(&mut self, x: i32, z: i32, lamp: BlockWithProperties) -> bool {
        if !self.in_focus(x, z)
            || !matches!(self.cell(x, z), Cell::Free | Cell::Keep | Cell::Used)
            || self.headroom() < 3
        {
            return false;
        }
        let block = lamp.block;
        self.editor
            .set_block_with_properties_absolute(lamp, x, self.top, z, Some(&[LIGHT]), None);
        self.editor.get_block_absolute(x, self.top, z) == Some(block)
    }

    /// Lays a carpet or another flat block on a walkable cell, leaving it walkable.
    pub fn cover(&mut self, x: i32, z: i32, block: Block) -> bool {
        if !self.in_focus(x, z)
            || !matches!(self.cell(x, z), Cell::Free | Cell::Keep)
            || self.shaft.contains(&(x, z))
        {
            return false;
        }
        self.editor
            .set_block_absolute(block, x, self.floor_y + 1, z, None, None);
        true
    }

    /// Parts the unit on `zone` along row `v_wall` of `f` with a wall and no door: the cells
    /// past it become a unit of their own, which is returned.
    pub fn split_apart(&mut self, zone: u16, f: &Frame, v_wall: i32) -> Option<u16> {
        let back = self.add_zone();
        let cells = self.cells_any(zone);
        for &(x, z) in &cells {
            if f.local(x, z).1 > v_wall {
                let i = self.idx(x, z).unwrap();
                self.set_zone(i, back);
            }
        }
        if self.area(back) < 6 {
            self.relabel(back, zone);
            return None;
        }
        for (x, z) in cells {
            if f.local(x, z).1 == v_wall && self.floor_cell(x, z) {
                self.partition(x, z);
            }
        }
        Some(back)
    }

    /// Walls `walls` off in `zone` and makes each of the `count` rooms `room_at` names a unit,
    /// with a door to what stays `zone` where one fits.
    pub fn split_rooms(
        &mut self,
        zone: u16,
        count: usize,
        room_at: &dyn Fn(i32, i32) -> Option<usize>,
        walls: &[(i32, i32)],
    ) -> Vec<u16> {
        let ids: Vec<u16> = (0..count).map(|_| self.add_zone()).collect();
        for (x, z) in self.cells_any(zone) {
            if let Some(room) = room_at(x, z) {
                let i = self.idx(x, z).unwrap();
                self.set_zone(i, ids[room]);
            }
        }
        // A door goes where one can stand on both sides of it: from the hall, else, where a
        // slanting wall leaves no such spot, through another room.
        let door_from = |c: &Self, from_zone: &dyn Fn(u16) -> bool, id: u16| {
            let fits: Vec<((i32, i32), (i32, i32))> = walls
                .iter()
                .flat_map(|&w| DIRS.map(|d| (w, d)))
                .filter(|&((x, z), (dx, dz))| {
                    let (from, to) = ((x - dx, z - dz), (x + dx, z + dz));
                    c.walkable(x, z)
                        && from_zone(c.zone_of(from.0, from.1))
                        && c.walkable(from.0, from.1)
                        && c.zone_of(to.0, to.1) == id
                        && c.walkable(to.0, to.1)
                })
                .collect();
            fits.get(fits.len() / 2).copied()
        };
        #[allow(clippy::type_complexity)]
        let doors: Vec<((i32, i32), (i32, i32), u16)> = ids
            .iter()
            .filter_map(|&id| {
                door_from(self, &|z| z == zone, id)
                    .or_else(|| door_from(self, &|z| z != id && ids.contains(&z), id))
                    .map(|(w, d)| (w, d, id))
            })
            .collect();
        // A room without a door stays part of the hall, its walls unbuilt.
        let shut: Vec<u16> = ids
            .iter()
            .copied()
            .filter(|&id| doors.iter().all(|d| d.2 != id))
            .collect();
        let open: FnvHashSet<(i32, i32)> = walls
            .iter()
            .copied()
            .filter(|&(x, z)| {
                DIRS.iter()
                    .any(|d| shut.contains(&self.zone_of(x + d.0, z + d.1)))
            })
            .collect();
        for &id in &shut {
            self.relabel(id, zone);
        }
        for &(x, z) in walls {
            if !open.contains(&(x, z)) && !doors.iter().any(|d| d.0 == (x, z)) {
                self.partition(x, z);
            }
        }
        for ((x, z), n, id) in doors {
            self.door(x, z, n);
            self.set_entry_if_none(id, (x + n.0, z + n.1), n);
        }
        ids
    }

    /// Walls `zone` as drawn: `label` names each cell a room, a wall or neither, `doors` each
    /// room with what lies before its door and where on the plan the door is. Doors stand
    /// where one can walk through them, as near to that as may be. `None`, and nothing
    /// built, where a room has no such place.
    #[allow(clippy::type_complexity)]
    pub fn split_drawn(
        &mut self,
        zone: u16,
        label: &dyn Fn(i32, i32) -> Drawn,
        doors: &[(Option<usize>, &dyn Fn(i32, i32) -> i32)],
    ) -> Option<Vec<u16>> {
        let cells = self.cells_any(zone);
        let walls: Vec<(i32, i32)> = cells
            .iter()
            .copied()
            .filter(|&(x, z)| self.floor_cell(x, z) && label(x, z) == Drawn::Wall)
            .collect();
        let taken = |c: Cell| matches!(c, Cell::Keep | Cell::Door | Cell::Used);
        if walls.iter().any(|&(x, z)| taken(self.cell(x, z))) {
            return None;
        }
        let room = |c: &Self, x: i32, z: i32| {
            (c.zone_of(x, z) == zone && c.floor_cell(x, z)).then(|| match label(x, z) {
                Drawn::Room(k) => Some(Some(k)),
                Drawn::Hall => Some(None),
                Drawn::Wall => None,
            })?
        };
        let mut set: Vec<((i32, i32), (i32, i32))> = Vec::new();
        for (k, (from, far)) in doors.iter().enumerate() {
            let spot = walls
                .iter()
                .flat_map(|&w| DIRS.map(|d| (w, d)))
                .filter(|&((x, z), (dx, dz))| {
                    // `door` leaves a wall that carries something as it is.
                    self.walkable(x, z)
                        && !self.fixed.contains(&(x, z))
                        && self.walkable(x - dx, z - dz)
                        && self.walkable(x + dx, z + dz)
                        && room(self, x - dx, z - dz) == Some(*from)
                        && room(self, x + dx, z + dz) == Some(Some(k))
                        && set.iter().all(|s| s.0 != (x, z))
                })
                .min_by_key(|&((x, z), d)| (far(x, z), x, z, d))?;
            set.push(spot);
        }
        let ids: Vec<u16> = doors.iter().map(|_| self.add_zone()).collect();
        for (x, z) in cells {
            if !self.floor_cell(x, z) {
                continue;
            }
            if let (Drawn::Room(k), Some(i)) = (label(x, z), self.idx(x, z)) {
                self.set_zone(i, ids[k]);
            }
        }
        for &(x, z) in &walls {
            if !set.iter().any(|d| d.0 == (x, z)) {
                self.partition(x, z);
            }
        }
        for (((x, z), n), &id) in set.into_iter().zip(&ids) {
            self.door(x, z, n);
            self.set_entry_if_none(id, (x + n.0, z + n.1), n);
        }
        self.connect();
        Some(ids)
    }

    /// Walls off the cells past row `v_wall` of `f` as rooms side by side, split at the
    /// `cuts` columns, each with a door into `zone`. `None`, and nothing built, when a
    /// wall would run through a doorway or the ladder. Walls stay part of `zone`.
    pub fn split_strip(
        &mut self,
        zone: u16,
        f: &Frame,
        v_wall: i32,
        cuts: &[i32],
    ) -> Option<Vec<u16>> {
        let segment = |u: i32| cuts.iter().filter(|&&c| c < u).count();
        let mut walls: Vec<(i32, i32)> = Vec::new();
        let mut members: Vec<Vec<usize>> = vec![Vec::new(); cuts.len() + 1];
        for (x, z) in self.cells_any(zone) {
            let (u, v) = f.local(x, z);
            if v < v_wall {
                continue;
            }
            if v == v_wall || cuts.contains(&u) {
                walls.push((x, z));
            } else if let Some(i) = self.idx(x, z) {
                members[segment(u)].push(i);
            }
        }
        if walls
            .iter()
            .any(|&(x, z)| matches!(self.cell(x, z), Cell::Keep | Cell::Door | Cell::Used))
        {
            return None;
        }
        let ids: Vec<u16> = members.iter().map(|_| self.add_zone()).collect();
        for (cells, &id) in members.iter().zip(&ids) {
            for &i in cells {
                self.set_zone(i, id);
            }
        }
        // A door per room on the dividing row, nearest the middle of its stretch.
        let n = f.n;
        let mut doors: Vec<((i32, i32), u16)> = Vec::new();
        for (k, &id) in ids.iter().enumerate() {
            let lo = if k == 0 { i32::MIN } else { cuts[k - 1] + 1 };
            let hi = if k == cuts.len() {
                i32::MAX
            } else {
                cuts[k] - 1
            };
            let mut row: Vec<(i32, i32)> = walls
                .iter()
                .copied()
                .filter(|&(x, z)| {
                    let (u, v) = f.local(x, z);
                    v == v_wall && u >= lo && u <= hi
                })
                .collect();
            if row.is_empty() {
                continue;
            }
            let us: Vec<i32> = row.iter().map(|&(x, z)| f.local(x, z).0).collect();
            let mid = (us.iter().min().unwrap() + us.iter().max().unwrap()) / 2;
            row.sort_by_key(|&(x, z)| ((f.local(x, z).0 - mid).abs(), f.local(x, z).0));
            let door = row.into_iter().find(|&(x, z)| {
                let (fx, fz) = (x - n.0, z - n.1);
                let (bx, bz) = (x + n.0, z + n.1);
                self.zone_of(fx, fz) == zone
                    && self.inner(fx, fz)
                    && self.walkable(fx, fz)
                    && self.zone_of(bx, bz) == id
                    && self.inner(bx, bz)
                    && self.walkable(bx, bz)
            });
            if let Some(d) = door {
                doors.push((d, id));
            }
        }
        for &(x, z) in &walls {
            if !doors.iter().any(|(d, _)| *d == (x, z)) {
                self.partition(x, z);
            }
        }
        for ((x, z), id) in doors {
            self.door(x, z, n);
            self.set_entry_if_none(id, (x + n.0, z + n.1), n);
        }
        self.connect();
        Some(ids)
    }

    /// Walls the hall of columns `h0..=h1` off from the rooms on either side of it, which are
    /// cut at the rows of `cuts`, each with a door to the hall where one fits. The hall stays
    /// `zone`. `None`, and nothing built, when a wall would run through a doorway.
    pub fn split_hall(
        &mut self,
        zone: u16,
        f: &Frame,
        (h0, h1): (i32, i32),
        cuts: &[Vec<i32>; 2],
        nooks: &[Nook],
    ) -> Option<Vec<u16>> {
        let mut walls: Vec<(i32, i32)> = Vec::new();
        let mut members: BTreeMap<(usize, usize), Vec<usize>> = BTreeMap::new();
        for (x, z) in self.cells_any(zone) {
            let (u, v) = f.local(x, z);
            let nook = nooks.iter().find(|k| v >= k.v.0 && v <= k.v.1);
            let nook = nook.filter(|k| u >= k.u.0 - 1 && u <= k.u.1 + 1);
            let (side, walled) = match nook {
                Some(k) if (k.u.0..=k.u.1).contains(&u) => {
                    let edge = if k.side == 0 { k.u.1 } else { k.u.0 };
                    (k.side, u == edge || v == k.wall)
                }
                // Open to the room beside it, the aisle aside.
                Some(k) if (u > k.u.1) == (k.side == 1) => (k.side, v == k.wall),
                _ if (h0..=h1).contains(&u) => continue,
                _ => (usize::from(u > h1), u == h0 - 1 || u == h1 + 1),
            };
            if walled || cuts[side].contains(&v) {
                walls.push((x, z));
            } else if let Some(i) = self.idx(x, z) {
                let room = cuts[side].iter().filter(|&&cut| cut < v).count();
                members.entry((side, room)).or_default().push(i);
            }
        }
        let taken = |c: Cell| matches!(c, Cell::Keep | Cell::Door | Cell::Used);
        if members.is_empty() || walls.iter().any(|&(x, z)| taken(self.cell(x, z))) {
            return None;
        }
        let mut ids = Vec::new();
        let mut doors = Vec::new();
        for ((side, room), cells) in members {
            // Too small for a cupboard: solid.
            if cells.len() < 3 {
                walls.extend(cells.iter().map(|&i| {
                    let i = i as i32;
                    (self.min_x + i % self.w, self.min_z + i / self.w)
                }));
                continue;
            }
            let id = self.add_zone();
            ids.push(id);
            for i in cells {
                self.set_zone(i, id);
            }
            let n = f.dir(if side == 0 { -1 } else { 1 }, 0);
            let lo = if room == 0 {
                i32::MIN
            } else {
                cuts[side][room - 1]
            };
            let hi = cuts[side].get(room).copied().unwrap_or(i32::MAX);
            let mut row: Vec<(i32, i32)> = walls
                .iter()
                .copied()
                .filter(|&(x, z)| {
                    let v = f.local(x, z).1;
                    let (hx, hz) = (x - n.0, z - n.1);
                    let (rx, rz) = (x + n.0, z + n.1);
                    v > lo
                        && v < hi
                        && self.zone_of(hx, hz) == zone
                        && self.inner(hx, hz)
                        && self.walkable(hx, hz)
                        && self.zone_of(rx, rz) == id
                        && self.inner(rx, rz)
                        && self.walkable(rx, rz)
                })
                .collect();
            row.sort_by_key(|&(x, z)| f.local(x, z).1);
            // At the hall's ends first, so that none runs on past its last door.
            let (first, last) = (room == 0, room == cuts[side].len());
            let at = match (first, last) {
                (true, true) => usize::from(self.far_end(f, zone)) * row.len().saturating_sub(1),
                (true, false) => 0,
                (false, true) => row.len().saturating_sub(1),
                _ => row.len() / 2,
            };
            if let Some(&door) = row.get(at) {
                doors.push((door, n, id));
            }
        }
        for &(x, z) in &walls {
            if !doors.iter().any(|d| d.0 == (x, z)) {
                self.partition(x, z);
            }
        }
        for ((x, z), n, id) in doors {
            self.door(x, z, n);
            self.set_entry_if_none(id, (x + n.0, z + n.1), n);
        }
        self.connect();
        Some(ids)
    }

    /// Walls off the part behind row `v_wall` as its own unit, with a door.
    pub fn split_back(&mut self, zone: u16, f: &Frame, v_wall: i32) -> Option<u16> {
        let back = self.add_zone();
        let mut wall = Vec::new();
        for (x, z) in self.cells_any(zone) {
            let v = f.local(x, z).1;
            if v > v_wall {
                let i = self.idx(x, z).unwrap();
                self.set_zone(i, back);
            } else if v == v_wall {
                wall.push((x, z));
            }
        }
        if self.area(back) < 6 || wall.is_empty() {
            self.relabel(back, zone);
            return None;
        }
        let mid = f.width / 2;
        wall.sort_by_key(|&(x, z)| (f.local(x, z).0 - mid).abs());
        let n = f.n;
        let door = wall.iter().copied().find(|&(x, z)| {
            let (fx, fz) = (x - n.0, z - n.1);
            let (bx, bz) = (x + n.0, z + n.1);
            self.zone_of(fx, fz) == zone
                && self.walkable(fx, fz)
                && self.zone_of(bx, bz) == back
                && self.walkable(bx, bz)
        });
        let Some(door) = door else {
            self.relabel(back, zone);
            return None;
        };
        for &(x, z) in &wall {
            if (x, z) != door {
                self.partition(x, z);
            }
        }
        self.door(door.0, door.1, n);
        self.set_entry_if_none(back, (door.0 + n.0, door.1 + n.1), n);
        self.connect();
        Some(back)
    }

    /// Rooms off a corridor along the long axis, on one or both sides. `None` if the
    /// unit is too narrow.
    pub fn split_corridor(
        &mut self,
        zone: u16,
        room_len: i32,
        room_depth: i32,
    ) -> Option<Corridor> {
        self.split_corridor_with(zone, room_len, room_depth, false)
    }

    /// As `split_corridor`; with `narrow_lobby` the lobby is only the three cells
    /// across from the outside door, the rest of its stretch rooms of their own.
    pub fn split_corridor_with(
        &mut self,
        zone: u16,
        room_len: i32,
        room_depth: i32,
        narrow_lobby: bool,
    ) -> Option<Corridor> {
        let b = self.bounds(zone)?;
        let along_x = b.long_x();
        let (a0, a1, c0, c1) = if along_x {
            (b.min_x, b.max_x, b.min_z, b.max_z)
        } else {
            (b.min_z, b.max_z, b.min_x, b.max_x)
        };
        let hall = corridor_rows(c0, c1, room_depth)?;
        // Per side the wall row and the direction to the corridor.
        let sides: Vec<(i32, i32)> = if hall.0 > c0 {
            vec![(hall.0 - 1, 1), (hall.1 + 1, -1)]
        } else {
            vec![(hall.1 + 1, -1)]
        };
        let length = a1 - a0 + 1;
        let count = ((length + 1) / (room_len + 1)).max(1) as usize;
        // Room k spans [starts[k], starts[k + 1] - 1), its last cell being a wall.
        let starts: Vec<i32> = (0..=count as i32)
            .map(|k| a0 + (k * (length + 1)) / count as i32)
            .collect();
        let side_of = |c: i32| -> Option<usize> {
            if c >= hall.0 && c <= hall.1 {
                None
            } else if sides.len() == 1 || c < hall.0 {
                Some(0)
            } else {
                Some(1)
            }
        };
        // The room an outside door opens into becomes part of the hall, as its lobby.
        let door_at = self.entry(zone).and_then(|e| {
            let (a, c) = if along_x {
                e.cell
            } else {
                (e.cell.1, e.cell.0)
            };
            Some((side_of(c)?, a))
        });
        // Stairs come up in a lobby too, never in a room.
        let mut lobby_at: Vec<(usize, i32)> = door_at.into_iter().collect();
        if self.clear_ways {
            lobby_at.extend(
                self.shaft
                    .iter()
                    .filter(|&&(x, z)| self.zone_of(x, z) == zone)
                    .map(|&(x, z)| if along_x { (x, z) } else { (z, x) })
                    .filter_map(|(a, c)| Some((side_of(c)?, a))),
            );
        }
        // Each side's stretches; a narrow lobby gets three cells of its own, lobbies close
        // to each other are one.
        let mut side_starts: Vec<Vec<i32>> = vec![starts.clone(); sides.len()];
        let mut narrow = lobby_at.clone();
        if !narrow_lobby && door_at.is_some() {
            narrow.remove(0);
        }
        let mut wanted: Vec<(usize, i32, i32)> =
            narrow.iter().map(|&(s, a)| (s, a - 1, a + 3)).collect();
        // A stair with its foot at the corridor has a bay to itself.
        for well in &self.wells {
            let at = |&(x, z): &(i32, i32)| if along_x { (x, z) } else { (z, x) };
            let side = well.first().and_then(|c| side_of(at(c).1));
            let Some(side) = side.filter(|_| well.iter().all(|c| side_of(at(c).1) == side)) else {
                continue;
            };
            let along = || well.iter().map(|c| at(c).0);
            let (lo, hi) = (along().min().unwrap_or(0), along().max().unwrap_or(0));
            if self.zone_of(well[0].0, well[0].1) == zone {
                lobby_at.push((side, lo));
                wanted.push((side, lo, hi + 2));
            }
        }
        wanted.sort_unstable();
        let mut spans: Vec<(usize, i32, i32)> = Vec::new();
        for (side, lo, hi) in wanted {
            match spans.last_mut() {
                Some(s) if s.0 == side && lo <= s.2 + 3 => s.2 = s.2.max(hi),
                _ => spans.push((side, lo, hi)),
            }
        }
        for (side, lo, hi) in spans {
            let (first, last) = (starts[0], starts[count]);
            let s = &mut side_starts[side];
            s.retain(|&v| v == first || v == last || v < lo - 3 || v > hi + 3);
            if lo > first + 2 {
                s.push(lo);
            }
            if hi < last - 3 {
                s.push(hi);
            }
            s.sort_unstable();
            s.dedup();
        }
        let lobbies: Vec<(usize, usize)> = lobby_at
            .iter()
            .filter_map(|&(side, a)| {
                let k = side_starts[side]
                    .windows(2)
                    .position(|w| a >= w[0] && a < w[1])?;
                Some((side, k))
            })
            .collect();
        let room_ids: Vec<Vec<u16>> = side_starts
            .iter()
            .map(|s| (0..s.len() - 1).map(|_| self.add_zone()).collect())
            .collect();

        let mut walls: Vec<(i32, i32)> = Vec::new();
        for (x, z) in self.cells_any(zone) {
            let (a, c) = if along_x { (x, z) } else { (z, x) };
            let Some(side) = side_of(c) else {
                continue;
            };
            let wall_row = sides[side].0;
            let starts = &side_starts[side];
            let count = starts.len() - 1;
            let k = starts
                .windows(2)
                .position(|w| a >= w[0] && a < w[1])
                .unwrap_or(count - 1);
            let in_lobby = lobbies.contains(&(side, k));
            if c == wall_row {
                if !in_lobby {
                    walls.push((x, z));
                }
                continue;
            }
            if in_lobby {
                if k + 1 < count && a == starts[k + 1] - 1 {
                    walls.push((x, z));
                }
                continue;
            }
            let i = self.idx(x, z).unwrap();
            self.set_zone(i, room_ids[side][k]);
            if k + 1 < count && a == starts[k + 1] - 1 {
                walls.push((x, z));
            }
        }

        // One door per room, mid-wall: (wall cell, into the room, room).
        type Door = ((i32, i32), (i32, i32), u16);
        let mut doors: Vec<Door> = Vec::new();
        for (side, &(wall_row, toward_hall)) in sides.iter().enumerate() {
            let d = if along_x {
                (0, toward_hall)
            } else {
                (toward_hall, 0)
            };
            let starts = &side_starts[side];
            for k in 0..starts.len() - 1 {
                if lobbies.contains(&(side, k)) {
                    continue;
                }
                let room = room_ids[side][k];
                let (lo, hi) = (starts[k], starts[k + 1] - 2);
                // Where stairs keep their ways, the outermost doors end the corridor.
                let mid = match k {
                    0 if self.clear_ways => lo,
                    _ if self.clear_ways && k + 2 == starts.len() => hi,
                    _ => (lo + hi) / 2,
                };
                let wide = if self.clear_ways { 2 } else { 1 };
                let found = (0..=wide * (hi - lo).max(0)).find_map(|off| {
                    let a = if off % 2 == 0 {
                        mid + off / 2
                    } else {
                        mid - off / 2 - 1
                    };
                    if a < lo || a > hi {
                        return None;
                    }
                    let w = if along_x {
                        (a, wall_row)
                    } else {
                        (wall_row, a)
                    };
                    let room_side = (w.0 - d.0, w.1 - d.1);
                    let hall_side = (w.0 + d.0, w.1 + d.1);
                    (walls.contains(&w)
                        && self.zone_of(room_side.0, room_side.1) == room
                        && self.walkable(room_side.0, room_side.1)
                        && self.zone_of(hall_side.0, hall_side.1) == zone
                        && self.walkable(hall_side.0, hall_side.1))
                    .then_some(w)
                });
                if let Some(w) = found {
                    doors.push((w, (-d.0, -d.1), room));
                }
            }
        }

        for &(x, z) in &walls {
            if !doors.iter().any(|(w, _, _)| *w == (x, z)) {
                self.partition(x, z);
            }
        }
        for (w, into_room, room) in doors {
            self.door(w.0, w.1, into_room);
            self.set_entry_if_none(room, (w.0 + into_room.0, w.1 + into_room.1), into_room);
        }
        // Rooms the corridor could not reach get a door from a neighbour.
        self.connect();
        let rooms = room_ids
            .into_iter()
            .flatten()
            .filter(|&room| self.area(room) >= 6)
            .collect();
        Some(Corridor { hall: zone, rooms })
    }

    /// Opens a door into every part its walls shut off. Reach is worked out on the
    /// outline and the planned walls, so tiles agree.
    pub fn connect(&mut self) {
        let cells = self.cells_all();
        let passable = |c: &Self, p: (i32, i32)| {
            c.zone_of(p.0, p.1) != 0 && (!c.is_planned(p) || c.is_door(p))
        };
        // With no way in, as in a part raised off the ground, the rooms are still joined
        // to each other from the first open cell.
        let mut starts = self.starts.clone();
        if starts.is_empty() {
            match cells
                .iter()
                .copied()
                .find(|&p| passable(self, p) && self.walkable(p.0, p.1))
            {
                Some(first) => starts.push(first),
                None => return,
            }
        }
        for _ in 0..64 {
            let mut reached = Reached {
                at: (self.min_x, self.min_z, self.w, self.h),
                on: vec![false; self.cells.len()],
            };
            let mut queue: VecDeque<(i32, i32)> = starts
                .iter()
                .copied()
                .filter(|&p| passable(self, p))
                .collect();
            for &p in &queue {
                reached.insert(p);
            }
            while let Some((x, z)) = queue.pop_front() {
                for (dx, dz) in DIRS {
                    let n = (x + dx, z + dz);
                    if passable(self, n) && reached.insert(n) {
                        queue.push_back(n);
                    }
                }
            }
            // Shut-off parts, each labelled with its first cell.
            let mut part: BTreeMap<(i32, i32), (i32, i32)> = BTreeMap::new();
            for &c in &cells {
                if !passable(self, c) || reached.contains(&c) || part.contains_key(&c) {
                    continue;
                }
                part.insert(c, c);
                let mut queue = VecDeque::from([c]);
                while let Some((x, z)) = queue.pop_front() {
                    for (dx, dz) in DIRS {
                        let n = (x + dx, z + dz);
                        if passable(self, n) && !reached.contains(&n) && !part.contains_key(&n) {
                            part.insert(n, c);
                            queue.push_back(n);
                        }
                    }
                }
            }
            if part.is_empty() {
                return;
            }
            // Per part, the wall cell with reach on one side, nearest the part's middle.
            let mut sums: BTreeMap<(i32, i32), (i64, i64, i64)> = BTreeMap::new();
            for (&(x, z), &label) in &part {
                let e = sums.entry(label).or_default();
                e.0 += x as i64;
                e.1 += z as i64;
                e.2 += 1;
            }
            // Not the walls that were built: those depend on what the editor holds.
            let mut walls: Vec<(i32, i32)> = if self.clear_ways {
                self.planned.difference(&self.fixed).copied().collect()
            } else {
                self.built.iter().copied().collect()
            };
            walls.sort_unstable();
            // Per part: (distance, wall cell, direction into the part).
            type Opening = (i64, (i32, i32), (i32, i32));
            let mut best: BTreeMap<(i32, i32), Opening> = BTreeMap::new();
            for w in walls {
                if self.is_door(w) {
                    continue;
                }
                for d in DIRS {
                    let from = (w.0 - d.0, w.1 - d.1);
                    let into = (w.0 + d.0, w.1 + d.1);
                    let Some(&label) = part.get(&into) else {
                        continue;
                    };
                    if !reached.contains(&from) {
                        continue;
                    }
                    let (sx, sz, n) = sums[&label];
                    let (mx, mz) = (sx / n, sz / n);
                    let dist = (w.0 as i64 - mx).pow(2) + (w.1 as i64 - mz).pow(2);
                    if best.get(&label).is_none_or(|b| dist < b.0) {
                        best.insert(label, (dist, w, d));
                    }
                }
            }
            if best.is_empty() {
                if self.clear_ways && self.open_corner(&cells, &reached, &part) {
                    continue;
                }
                return;
            }
            for (_, (_, w, d)) in best {
                self.open_wall(w, d);
            }
        }
    }

    /// Takes down the fewest interior walls between what is reached and a part shut off behind a
    /// corner, where no single door leads in.
    fn open_corner(
        &mut self,
        cells: &[(i32, i32)],
        reached: &Reached,
        part: &BTreeMap<(i32, i32), (i32, i32)>,
    ) -> bool {
        let mut queue: VecDeque<(i32, i32)> = cells
            .iter()
            .copied()
            .filter(|c| reached.contains(c))
            .collect();
        let mut from: FnvHashMap<(i32, i32), (i32, i32)> = queue.iter().map(|&c| (c, c)).collect();
        while let Some(c) = queue.pop_front() {
            if part.contains_key(&c) {
                let mut w = from[&c];
                while !reached.contains(&w) {
                    if self.built.remove(&w) {
                        for y in self.floor_y + 1..=self.top {
                            self.editor
                                .set_block_absolute(AIR, w.0, y, w.1, None, Some(&[]));
                        }
                        self.set_cell(w.0, w.1, Cell::Keep);
                    }
                    self.drop_wall(w);
                    w = from[&w];
                }
                return true;
            }
            for (dx, dz) in DIRS {
                let n = (c.0 + dx, c.1 + dz);
                let wall = self.is_planned(n) && !self.fixed.contains(&n);
                let through = part.contains_key(&n) || wall;
                if through && !self.is_door(n) && !from.contains_key(&n) {
                    from.insert(n, c);
                    queue.push_back(n);
                }
            }
        }
        false
    }

    /// Turns an interior wall cell into a door passable along `across`.
    fn open_wall(&mut self, w: (i32, i32), across: (i32, i32)) {
        let (x, z) = w;
        let f = facing(across);
        let lower = cached_prop_block(
            self.leaf.0,
            &[("half", "lower"), ("facing", f), ("hinge", "left")],
        );
        let upper = cached_prop_block(
            self.leaf.1,
            &[("half", "upper"), ("facing", f), ("hinge", "left")],
        );
        // What the shell holds there stays, but every tile counts the door.
        if self.built.contains(&w) {
            self.editor.set_block_with_properties_absolute(
                lower,
                x,
                self.floor_y + 1,
                z,
                None,
                Some(&[]),
            );
            if self.headroom() >= 2 {
                self.editor.set_block_with_properties_absolute(
                    upper,
                    x,
                    self.floor_y + 2,
                    z,
                    None,
                    Some(&[]),
                );
            }
            self.set_cell(x, z, Cell::Door);
        }
        self.plan_door(w);
        self.stale = self.clear_ways;
        // Clear the way on both sides unless something already stands there.
        let into = (x + across.0, z + across.1);
        self.keep(into.0, into.1);
        self.keep(x - across.0, z - across.1);
        let zone = self.zone_of(into.0, into.1);
        self.set_entry_if_none(zone, into, across);
    }
}

/// Rows `v` of a hall's columns `u` that lie blind behind a stair: they go to the room on that
/// side, 0 before the hall's columns and 1 after them, `wall` being the row next to the stair.
pub struct Nook {
    side: usize,
    u: (i32, i32),
    v: (i32, i32),
    wall: i32,
}

/// The two rows a corridor takes of a storey from `c0` to `c1` across: down the middle with
/// rooms on both sides, else along one side. `None` if rooms so deep do not fit.
pub(super) fn corridor_rows(c0: i32, c1: i32, room_depth: i32) -> Option<(i32, i32)> {
    let span = c1 - c0 + 1;
    if span >= 2 * (room_depth + 1) + 2 {
        let h0 = c0 + (span - 2) / 2;
        Some((h0, h0 + 1))
    } else {
        (span >= room_depth + 3).then_some((c0, c0 + 1))
    }
}

/// Facing string for a horizontal direction.
pub(super) fn facing(d: (i32, i32)) -> &'static str {
    match d {
        (1, _) => "east",
        (-1, _) => "west",
        (_, 1) => "south",
        _ => "north",
    }
}

/// Stable per-cell hash, so variety does not depend on the order cells are visited.
pub(super) fn mix(x: i32, z: i32, salt: u64) -> u64 {
    let mut h = (x as u32 as u64) << 32 | (z as u32 as u64);
    h ^= crate::deterministic_rng::seeded_v2(salt).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^ (h >> 31)
}

pub(super) fn pick<T: Copy>(options: &[T], h: u64) -> T {
    options[(h % options.len() as u64) as usize]
}

/// A stair used as a seat, the sitter looking along `look`.
pub(super) fn seat(stairs: Block, look: (i32, i32)) -> BlockWithProperties {
    cached_prop_block(
        stairs,
        &[
            ("facing", facing((-look.0, -look.1))),
            ("half", "bottom"),
            ("shape", "straight"),
        ],
    )
}

pub(super) fn top_slab(slab: Block) -> BlockWithProperties {
    cached_prop_block(slab, &[("type", "top")])
}

/// Furnaces, smokers, looms and lecterns showing their front along `front`.
pub(super) fn facing_block(block: Block, front: (i32, i32)) -> BlockWithProperties {
    cached_prop_block(block, &[("facing", facing(front))])
}

/// A grindstone standing on the floor, its wheel turning along `front`.
pub(super) fn grindstone(front: (i32, i32)) -> BlockWithProperties {
    cached_prop_block(GRINDSTONE, &[("face", "floor"), ("facing", facing(front))])
}

pub(super) fn hanging_lantern() -> BlockWithProperties {
    cached_prop_block(LANTERN, &[("hanging", "true")])
}

/// A fence post joined to its neighbours along one axis.
pub(super) fn fence_run(fence: Block, along_x: bool) -> BlockWithProperties {
    if along_x {
        cached_prop_block(fence, &[("east", "true"), ("west", "true")])
    } else {
        cached_prop_block(fence, &[("north", "true"), ("south", "true")])
    }
}

/// One wood species for a building's furniture.
#[derive(Clone, Copy, Debug)]
pub(super) struct Wood {
    pub planks: Block,
    pub stairs: Block,
    pub slab: Block,
    pub fence: Block,
}

const WOODS: [Wood; 3] = [
    Wood {
        planks: OAK_PLANKS,
        stairs: OAK_STAIRS,
        slab: OAK_SLAB,
        fence: OAK_FENCE,
    },
    Wood {
        planks: SPRUCE_PLANKS,
        stairs: SPRUCE_STAIRS,
        slab: SPRUCE_SLAB,
        fence: SPRUCE_FENCE,
    },
    Wood {
        planks: DARK_OAK_PLANKS,
        stairs: DARK_OAK_STAIRS,
        slab: DARK_OAK_SLAB,
        fence: DARK_OAK_FENCE,
    },
];

pub(super) fn wood_for(seed: u64) -> Wood {
    WOODS[(mix(0, 0, seed ^ 0x3D00_D5E1) % WOODS.len() as u64) as usize]
}

/// A bed whose foot is at `foot` and whose head lies one cell along `toward_head`.
pub(super) fn bed(c: &mut Canvas, foot: (i32, i32), toward_head: (i32, i32), base: Block) -> bool {
    let head = (foot.0 + toward_head.0, foot.1 + toward_head.1);
    if !c.is_free(foot.0, foot.1) || !c.is_free(head.0, head.1) {
        return false;
    }
    if c.cuts(&[foot, head]) || c.cuts(&[foot]) {
        return false;
    }
    let f = facing(toward_head);
    let y = c.floor_y + 1;
    for (cell, part) in [(foot, "foot"), (head, "head")] {
        c.put_with(
            cell.0,
            1,
            cell.1,
            cached_prop_block(
                base,
                &[("facing", f), ("part", part), ("occupied", "false")],
            ),
        );
        if c.editor
            .get_block_absolute(cell.0, y, cell.1)
            .map(|b| b.id())
            == Some(base.id())
        {
            c.editor.set_bed_block_entity_absolute(cell.0, y, cell.1);
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_round_trip_in_every_direction() {
        let b = Bounds {
            min_x: 10,
            min_z: 20,
            max_x: 17,
            max_z: 24,
        };
        for n in DIRS {
            let f = Frame::new(b, n);
            for x in b.min_x..=b.max_x {
                for z in b.min_z..=b.max_z {
                    let (u, v) = f.local(x, z);
                    assert!(u >= 0 && u < f.width, "{n:?} u {u}");
                    assert!(v >= 0 && v < f.depth, "{n:?} v {v}");
                    assert_eq!(f.world(u, v), (x, z));
                }
            }
            // v grows towards the back.
            let (x0, z0) = f.world(0, 0);
            let (x1, z1) = f.world(0, 1);
            assert_eq!((x1 - x0, z1 - z0), n);
        }
    }

    /// Homes hang hidden light under the ceiling before their walls go up; walls,
    /// doors and furniture take its place instead of stopping short of it.
    #[test]
    fn walls_doors_and_furniture_replace_hidden_light() {
        use crate::coordinate_system::cartesian::XZBBox;
        use crate::element_processing::building_test_support::test_editor;
        let xz = XZBBox::rect_from_xz_lengths(20.0, 20.0).unwrap();
        let mut editor = test_editor(&xz);
        for (x, z) in [(5, 3), (6, 6), (3, 8)] {
            editor.set_block_absolute(LIGHT, x, 4, z, None, None);
        }
        let footprint: Vec<(i32, i32)> =
            (1..10).flat_map(|x| (1..10).map(move |z| (x, z))).collect();
        let mut c = Canvas::new(
            &mut editor,
            &footprint,
            0,
            4,
            STONE_BRICKS,
            &|_, _| false,
            false,
        );
        c.partition(5, 3);
        c.door(6, 6, (1, 0));
        c.put(3, 4, 8, BARREL);
        assert_eq!(c.editor.get_block_absolute(5, 4, 3), Some(STONE_BRICKS));
        assert_eq!(c.editor.get_block_absolute(6, 4, 6), Some(STONE_BRICKS));
        assert_eq!(c.editor.get_block_absolute(3, 4, 8), Some(BARREL));
    }

    #[test]
    fn mix_spreads_neighbouring_cells() {
        let a = mix(0, 0, 1);
        let b = mix(1, 0, 1);
        let c = mix(0, 1, 1);
        assert!(a != b && b != c && a != c);
    }
}
