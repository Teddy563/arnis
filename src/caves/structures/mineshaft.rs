//! Mineshafts. The layout is this project's own; what a mineshaft holds is from minecraft.wiki
//! "Mineshaft": corridors 3 wide and 3 high in lengths of 15 with wooden supports, torches,
//! cobwebs, rails in half of them, passages thick with cobwebs around a cave spider spawner,
//! crossings, stairs that go 4 down or up, a larger first room, plank bridges on log pillars across
//! caves, and solid blocks against water and lava. The loot table name is the one the game's data
//! has (`loot_table/chests/abandoned_mineshaft.json`); the 0.4% of chunks is
//! `worldgen/structure_set/mineshafts.json`. Chests stand as blocks, not in minecarts (own
//! choice). Bends and side branches are our own: a corridor never runs straight into the next, and
//! about every third one has a door in its side.

use super::{Bbox, Out, Plan, DIRS};
use crate::block_definitions::*;
use crate::caves::shape::Rect;
use crate::caves::vy;
use rand::rngs::ChaCha8Rng;
use rand::RngExt;

const SALT: u64 = 0x4D49_4E45;
/// One mineshaft at most per square of this many blocks, and it stays inside: two never meet.
const CELL: i32 = 192;
/// How far pieces reach from the first room.
const REACH: i32 = 72;
const MAX_PIECES: usize = 96;
const MAX_DEPTH: u32 = 14;
const CORRIDOR: i32 = 15;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Room,
    Corridor {
        rails: bool,
    },
    Spiders,
    Crossing,
    /// A square that only turns the way on.
    Bend {
        left: bool,
    },
    Stairs {
        rise: i32,
    },
}

/// A piece in its own frame: `a` blocks along `dir` from `at`, `s` blocks to the side.
#[derive(Clone, Copy, Debug)]
pub(super) struct Piece {
    pub kind: Kind,
    /// The first cell to stand in, in the middle of the near side.
    at: (i32, i32, i32),
    dir: usize,
    len: i32,
    half: i32,
    pub bb: Bbox,
    seed: (i32, i32),
}

impl Piece {
    fn new(kind: Kind, at: (i32, i32, i32), dir: usize, len: i32, seed: (i32, i32)) -> Self {
        let half = match kind {
            Kind::Room => 4,
            Kind::Crossing => 2,
            _ => 1,
        };
        let mut p = Piece {
            kind,
            at,
            dir,
            len,
            half,
            bb: Bbox {
                x0: 0,
                y0: 0,
                z0: 0,
                x1: 0,
                y1: 0,
                z1: 0,
            },
            seed,
        };
        let (ax, az) = p.pos(0, -half);
        let (bx, bz) = p.pos(len - 1, half);
        let ys = [p.level(0), p.level(len - 1)];
        p.bb = Bbox {
            x0: ax.min(bx),
            y0: ys[0].min(ys[1]) - 1,
            z0: az.min(bz),
            x1: ax.max(bx),
            y1: ys[0].max(ys[1]) + p.height(),
            z1: az.max(bz),
        };
        p
    }

    fn pos(&self, a: i32, s: i32) -> (i32, i32) {
        let (dx, dz, _) = DIRS[self.dir];
        (self.at.0 + a * dx - s * dz, self.at.2 + a * dz + s * dx)
    }

    /// Height of the cell to stand in, `a` blocks along: stairs step every second block.
    fn level(&self, a: i32) -> i32 {
        match self.kind {
            Kind::Stairs { rise } => self.at.1 + rise.signum() * ((a + 1) / 2).min(rise.abs()),
            _ => self.at.1,
        }
    }

    /// Cells of headroom.
    fn height(&self) -> i32 {
        match self.kind {
            Kind::Room => 5,
            Kind::Stairs { .. } => 4,
            _ => 3,
        }
    }

    fn cells(&self) -> impl Iterator<Item = (i32, i32)> + '_ {
        (0..self.len).flat_map(move |a| (-self.half..=self.half).map(move |s| (a, s)))
    }

    /// The `(a, s)` columns that carry the roof, and the floor where it spans a cave.
    fn posts(&self) -> Vec<(i32, i32)> {
        let h = self.half;
        let along: Vec<i32> = match self.kind {
            Kind::Corridor { .. } | Kind::Spiders => (2..self.len).step_by(5).collect(),
            Kind::Stairs { .. } => vec![1, self.len - 2],
            Kind::Room | Kind::Crossing | Kind::Bend { .. } => vec![0, self.len - 1],
        };
        along.into_iter().flat_map(|a| [(a, -h), (a, h)]).collect()
    }
}

pub(super) struct Mine {
    pub pieces: Vec<Piece>,
}

impl Mine {
    pub fn bounds(&self) -> Bbox {
        self.pieces
            .iter()
            .skip(1)
            .fold(self.pieces[0].bb, |b, p| b.join(&p.bb))
    }

    pub fn meets(&self, bb: &Bbox) -> bool {
        self.pieces.iter().any(|p| p.bb.meets(bb))
    }
}

struct Exit {
    at: (i32, i32, i32),
    dir: usize,
    depth: u32,
    /// Straight out of the end of a corridor: the way on has to turn, climb or cross.
    after_corridor: bool,
    /// Index of the piece it leads out of.
    from: usize,
}

fn exits(p: &Piece, from: usize, depth: u32, rng: &mut ChaCha8Rng) -> Vec<Exit> {
    let exit = |a: i32, s: i32, dir: usize| {
        let (x, z) = p.pos(a, s);
        Exit {
            at: (x, p.level(p.len - 1), z),
            dir,
            depth,
            from,
            after_corridor: dir == p.dir && matches!(p.kind, Kind::Corridor { .. } | Kind::Spiders),
        }
    };
    let (fwd, left, right) = (p.dir, (p.dir + 3) % 4, (p.dir + 1) % 4);
    let mid = p.len / 2;
    let out = p.half + 1;
    match p.kind {
        Kind::Room => vec![
            exit(p.len, 0, fwd),
            exit(mid, -out, left),
            exit(mid, out, right),
            exit(-1, 0, (p.dir + 2) % 4),
        ],
        Kind::Crossing => vec![
            exit(p.len, 0, fwd),
            exit(mid, -out, left),
            exit(mid, out, right),
        ],
        Kind::Bend { left: true } => vec![exit(mid, -out, left)],
        Kind::Bend { left: false } => vec![exit(mid, out, right)],
        Kind::Corridor { .. } if p.len == CORRIDOR && rng.random_bool(0.35) => {
            // Between two supports.
            let a = [4, 9][rng.random_range(0..2)];
            let side = if rng.random_bool(0.5) {
                exit(a, -out, left)
            } else {
                exit(a, out, right)
            };
            vec![exit(p.len, 0, fwd), side]
        }
        _ => vec![exit(p.len, 0, fwd)],
    }
}

/// The mineshaft of one cell. Pieces grow out of the first room one exit at a time; a piece
/// that does not fit is left out with everything that would hang on it.
fn mine(plan: &Plan, (cx, cz): (i32, i32), rate: u16, keep_off: &[Bbox]) -> Option<Mine> {
    let mut rng = plan.rng(SALT, cx, cz);
    let chance = (0.004 * f64::from((CELL / 16).pow(2)) * f64::from(rate) / 100.0).min(1.0);
    if !rng.random_bool(chance) {
        return None;
    }
    let x = cx * CELL + rng.random_range(REACH + 2..CELL - REACH - 2);
    let z = cz * CELL + rng.random_range(REACH + 2..CELL - REACH - 2);
    let (low, high) = (vy(-44), ((plan.surface)(x, z) - 16).min(vy(48)));
    if high < low {
        return None;
    }
    let y = rng.random_range(low..=high);
    let dir = rng.random_range(0..4);
    let (dx, dz, _) = DIRS[dir];
    let room = Piece::new(Kind::Room, (x - 4 * dx, y, z - 4 * dz), dir, 9, (x, z));
    let free = |b: &Bbox| !keep_off.iter().any(|k| k.meets(b)) && plan.sound(b);
    if !free(&room.bb) {
        return None;
    }
    let mut queue: std::collections::VecDeque<Exit> = exits(&room, 0, 1, &mut rng).into();
    let mut pieces = vec![room];
    let mut parent = vec![0];
    while let Some(e) = queue.pop_front() {
        if pieces.len() >= MAX_PIECES || e.depth > MAX_DEPTH {
            continue;
        }
        let seed = (x + pieces.len() as i32, z + queue.len() as i32);
        let mut roll = rng.random_range(0..100);
        if e.after_corridor {
            roll = roll.max(45);
        }
        // A stair opens its level with a crossing.
        if matches!(pieces[e.from].kind, Kind::Stairs { .. }) {
            roll = 65;
        }
        let left = rng.random_bool(0.5);
        let rails = rng.random_bool(0.5);
        let rise = if rng.random_bool(0.6) { -4 } else { 4 };
        let (kind, len) = match roll {
            0..35 => (Kind::Corridor { rails }, CORRIDOR),
            35..45 => (Kind::Spiders, CORRIDOR),
            45..65 => (Kind::Bend { left }, 3),
            65..80 => (Kind::Crossing, 5),
            _ => (Kind::Stairs { rise }, 8),
        };
        let fits = |p: &Piece| {
            let b = p.bb;
            (b.x0 - x).abs() <= REACH
                && (b.x1 - x).abs() <= REACH
                && (b.z0 - z).abs() <= REACH
                && (b.z1 - z).abs() <= REACH
                && !pieces.iter().any(|o| o.bb.meets(&b))
                && free(&b)
        };
        // Where the drawn piece has no room, a bend may.
        let short = Kind::Bend { left };
        let found = [(kind, len), (short, 3)]
            .into_iter()
            .map(|(k, l)| Piece::new(k, e.at, e.dir, l, seed))
            .find(|p| fits(p));
        if let Some(p) = found {
            queue.extend(exits(&p, pieces.len(), e.depth + 1, &mut rng));
            pieces.push(p);
            parent.push(e.from);
        }
    }
    // Stairs that lead nowhere go; children come after their parents, so one pass back will do.
    let mut leads = vec![false; pieces.len()];
    let mut keep = vec![true; pieces.len()];
    for i in (1..pieces.len()).rev() {
        keep[i] = leads[i] || !matches!(pieces[i].kind, Kind::Stairs { .. });
        leads[parent[i]] |= keep[i];
    }
    let mut keep = keep.into_iter();
    pieces.retain(|_| keep.next() == Some(true));
    Some(Mine { pieces })
}

/// The boxes trial chambers keep for themselves over a rectangle.
type Chambers<'a> = dyn Fn(&Rect) -> Vec<Bbox> + 'a;

/// Every mineshaft with a piece that can reach the tile or a monster room beside it.
pub(super) fn plan(plan: &Plan, tile: &Rect, rate: u16, chambers: &Chambers) -> Vec<Mine> {
    if rate == 0 {
        return Vec::new();
    }
    let t = tile.grow(64);
    let mut out = Vec::new();
    for cx in t.min_x.div_euclid(CELL)..=t.max_x.div_euclid(CELL) {
        for cz in t.min_z.div_euclid(CELL)..=t.max_z.div_euclid(CELL) {
            // The chambers' ground over the whole cell, so every tile grows the same mineshaft.
            let cell = Rect {
                min_x: cx * CELL,
                max_x: cx * CELL + CELL - 1,
                min_z: cz * CELL,
                max_z: cz * CELL + CELL - 1,
            };
            out.extend(mine(plan, (cx, cz), rate, &chambers(&cell)));
        }
    }
    out
}

/// Water and lava beside what is about to be opened turn to stone.
fn seal(out: &mut Out, p: &Piece) {
    for (a, s) in p.cells() {
        let (x, z) = p.pos(a, s);
        let y = p.level(a);
        for h in 0..p.height() {
            let beside = DIRS.iter().map(|d| (x + d.0, y + h, z + d.1));
            for (nx, ny, nz) in beside.chain([(x, y + h + 1, z), (x, y + h - 1, z)]) {
                if matches!(out.get(nx, ny, nz), Some(WATER) | Some(LAVA)) {
                    out.put(nx, ny, nz, STONE);
                }
            }
        }
    }
}

fn open(out: &mut Out, p: &Piece) {
    for (a, s) in p.cells() {
        let (x, z) = p.pos(a, s);
        let y = p.level(a);
        if out.passable(x, y - 1, z) {
            out.put(x, y - 1, z, OAK_PLANKS);
        }
        for h in 0..p.height() {
            out.put(x, y + h, z, AIR);
        }
        // Loose blocks would fall in at the first update.
        let top = y + p.height();
        if out.get(x, top, z).is_some_and(|b| {
            let n = b.name();
            n == "gravel" || n.ends_with("sand")
        }) {
            out.put(x, top, z, STONE);
        }
    }
}

/// A chest on the floor at the side of a corridor, turned to the middle.
fn side_chest(out: &mut Out, p: &Piece, a: i32, s: i32) {
    let (x, z) = p.pos(a, s);
    let facing = DIRS[(p.dir + if s < 0 { 1 } else { 3 }) % 4].2;
    out.chest((x, p.level(a), z), facing, "abandoned_mineshaft");
}

/// Every random draw happens whatever the tile holds, so all tiles draw alike.
fn furnish(out: &mut Out, p: &Piece) {
    let mut rng: ChaCha8Rng = crate::deterministic_rng::coord_rng(p.seed.0, p.seed.1, SALT);
    let y = p.at.1;
    match p.kind {
        Kind::Room | Kind::Crossing => {
            for (a, s) in p.posts() {
                let (x, z) = p.pos(a, s);
                for h in 0..p.height() {
                    out.put(x, y + h, z, OAK_LOG);
                }
            }
            // A torch on each near post, facing across.
            for (s, face) in [(1 - p.half, 1), (p.half - 1, 3)] {
                let (x, z) = p.pos(0, s);
                out.facing(x, y + 1, z, WALL_TORCH, DIRS[(p.dir + face) % 4].2);
            }
            if p.kind == Kind::Room {
                side_chest(out, p, p.len / 2 + 2, -p.half);
            }
        }
        Kind::Corridor { .. } | Kind::Spiders => {
            let spiders = p.kind == Kind::Spiders;
            for a in (2..p.len).step_by(5) {
                for s in -1..=1 {
                    let (x, z) = p.pos(a, s);
                    out.put(x, y + 2, z, OAK_PLANKS);
                    if s != 0 {
                        out.put(x, y, z, OAK_FENCE);
                        out.put(x, y + 1, z, OAK_FENCE);
                    }
                }
                if rng.random_bool(0.3) && a + 1 < p.len {
                    let (x, z) = p.pos(a + 1, 0);
                    out.facing(x, y + 2, z, WALL_TORCH, DIRS[p.dir].2);
                }
                for (da, s) in [(-1, -1), (-1, 1), (1, -1), (1, 1)] {
                    if rng.random_bool(0.25) && (0..p.len).contains(&(a + da)) {
                        let (x, z) = p.pos(a + da, s);
                        out.put(x, y + 2, z, COBWEB);
                    }
                }
            }
            let rails = p.kind == Kind::Corridor { rails: true };
            let shape = if p.dir.is_multiple_of(2) {
                "north_south"
            } else {
                "east_west"
            };
            for a in 0..p.len {
                if rails && rng.random_bool(0.75) {
                    let (x, z) = p.pos(a, 0);
                    let props = fastnbt::nbt!({ "shape": shape });
                    out.set(x, y, z, BlockWithProperties::new(RAIL, Some(props)));
                }
                if spiders && a % 5 != 2 {
                    for (s, h) in [(-1, 0), (0, 0), (1, 0), (-1, 1), (1, 1)] {
                        // A web hangs on the floor or on the web under it.
                        if rng.random_bool(0.3) {
                            let (x, z) = p.pos(a, s);
                            if h == 1 {
                                out.put(x, y, z, COBWEB);
                            }
                            out.put(x, y + h, z, COBWEB);
                        }
                    }
                }
            }
            if spiders {
                let (x, z) = p.pos(9, 0);
                out.spawner((x, y, z), "cave_spider");
            }
            // Between the supports, so never where a post stands.
            let a = [0, 4, 5, 9, 10, 14][rng.random_range(0..6)];
            let s = if rng.random_bool(0.5) { -1 } else { 1 };
            if rng.random_bool(0.3) && a < p.len {
                side_chest(out, p, a, s);
            }
        }
        Kind::Bend { left } => {
            // The outer corner carries the roof.
            let (x, z) = p.pos(p.len - 1, if left { 1 } else { -1 });
            for h in 0..p.height() {
                out.put(x, y + h, z, OAK_LOG);
            }
        }
        Kind::Stairs { rise } => {
            // Going up the step is the floor itself, going down it lies on the floor.
            let (lift, face) = if rise > 0 {
                (-1, p.dir)
            } else {
                (0, (p.dir + 2) % 4)
            };
            for (a, s) in p.cells() {
                let (x, z) = p.pos(a, s);
                if a > 0 && p.level(a) != p.level(a - 1) {
                    let level = p.level(a) + lift;
                    out.facing(x, level, z, OAK_STAIRS, DIRS[face].2);
                    if out.passable(x, level - 1, z) {
                        out.put(x, level - 1, z, OAK_PLANKS);
                    }
                }
            }
        }
    }
}

pub(super) fn build(out: &mut Out, mines: &[Mine]) {
    for m in mines {
        m.pieces.iter().for_each(|p| seal(out, p));
    }
    for m in mines {
        m.pieces.iter().for_each(|p| open(out, p));
        m.pieces.iter().for_each(|p| furnish(out, p));
    }
}

/// Log pillars under the posts, down to the first block that carries them. Last, so that no
/// later piece cuts one.
pub(super) fn pillars(out: &mut Out, mines: &[Mine]) {
    for p in mines.iter().flat_map(|m| &m.pieces) {
        for (a, s) in p.posts() {
            let (x, z) = p.pos(a, s);
            if !out.tile.contains(x, z) {
                continue;
            }
            let mut y = p.level(a) - 2;
            // Under a step the floor is two thick.
            if out.get(x, y, z) == Some(OAK_PLANKS) {
                y -= 1;
            }
            while y > crate::world_editor::terrain_floor_y() && out.passable(x, y, z) {
                out.put(x, y, z, OAK_LOG);
                y -= 1;
            }
        }
    }
}
