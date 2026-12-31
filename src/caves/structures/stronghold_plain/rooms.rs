//! The rooms of the stronghold, each drawn in its own frame: `c` counts from the left wall, `h` from
//! the floor (0 is the floor itself) and `f` from the wall one enters through.
//!
//! Sources, all on minecraft.wiki:
//! - Sizes and where each thing stands: measured on the layer plans under "Stronghold/Blueprints"
//!   (Portal Room, Library, Large Room, Five-way Crossing, Spiral Staircase, Straight Staircase, Jail Cell,
//!   Loot Altar, Corridors, Doors, Filler Corridor). The tests check the totals of "Stronghold", section
//!   "Structure Pieces".
//! - Shares of mossy, cracked and infested brick, torches in corridors (10 %), cobwebs in libraries (7 % of
//!   the air in the lowest four layers), eyes in frames (10 %): page "Stronghold". That floors are mixed
//!   like walls: the picture of the portal room on that page.
//! - Iron doors in cells: Java has them, Bedrock's cells do not (same page); both get them here.
//!
//! Our own, as the wiki gives nothing:
//! - which way chests, doors and the storeroom's torch face (the torch hangs on the cobblestone there);
//! - missing wall blocks in corridors and turns;
//! - the fountain's water is drawn as it stands once it has flowed, as Bedrock is not told to let it flow.

use super::{hash, Cell, Door, Extra, Kind, Room};
use std::collections::BTreeMap;

pub(super) type Blocks = BTreeMap<(i32, i32, i32), Cell>;

/// Percent of the wall blocks of corridors and turns that are missing.
const GAPS: u64 = 2;

/// A direction in a room's frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Way {
    Fwd,
    Back,
    Left,
    Right,
}
use Way::{Back, Fwd, Left, Right};

/// Width, height, length, then the middle column of the entrance and the height of its floor.
pub(super) fn size(kind: Kind) -> (i32, i32, i32, i32, i32) {
    match kind {
        Kind::Corridor => (5, 5, 7, 2, 0),
        Kind::TurnLeft | Kind::TurnRight => (5, 5, 5, 2, 0),
        Kind::SpiralStairs => (5, 11, 5, 2, 6),
        Kind::StraightStairs => (5, 11, 8, 2, 6),
        Kind::FiveWay => (10, 9, 11, 4, 2),
        Kind::Prison => (9, 5, 11, 6, 0),
        Kind::Altar => (5, 5, 7, 2, 0),
        Kind::Plain | Kind::Fountain | Kind::Pillar | Kind::Store => (11, 7, 11, 5, 0),
        Kind::LibraryLarge => (14, 11, 15, 10, 0),
        Kind::LibrarySmall => (14, 6, 15, 10, 0),
        Kind::Portal => (11, 8, 16, 5, 0),
        // Drawn from the exit it fills, not from this table.
        Kind::Filler => (5, 5, 1, 2, 0),
    }
}

/// Ways out besides the entrance: middle of the opening (c, f), its floor, the way it leads.
pub(super) fn exits(kind: Kind) -> &'static [(i32, i32, i32, Way)] {
    match kind {
        Kind::Corridor => &[(2, 6, 0, Fwd), (0, 3, 0, Left), (4, 3, 0, Right)],
        Kind::TurnLeft => &[(0, 2, 0, Left)],
        Kind::TurnRight => &[(4, 2, 0, Right)],
        Kind::SpiralStairs => &[(2, 4, 0, Fwd)],
        Kind::StraightStairs => &[(2, 7, 0, Fwd)],
        Kind::FiveWay => &[
            (3, 10, 0, Fwd),
            (0, 2, 2, Left),
            (9, 2, 2, Right),
            (0, 8, 4, Left),
            (9, 8, 4, Right),
        ],
        Kind::Prison => &[(6, 10, 0, Fwd)],
        Kind::Altar => &[(2, 6, 0, Fwd)],
        Kind::Plain | Kind::Fountain | Kind::Pillar | Kind::Store => {
            &[(5, 10, 0, Fwd), (0, 5, 0, Left), (10, 5, 0, Right)]
        }
        Kind::LibraryLarge | Kind::LibrarySmall | Kind::Portal | Kind::Filler => &[],
    }
}

/// One coordinate or a run of them, both ends inside.
struct Span(i32, i32);
impl From<i32> for Span {
    fn from(v: i32) -> Self {
        Span(v, v)
    }
}
impl From<(i32, i32)> for Span {
    fn from((a, b): (i32, i32)) -> Self {
        Span(a, b)
    }
}

/// A stone brick of the mix, by its place.
pub(super) fn brick(seed: u64, at: (i32, i32, i32)) -> Cell {
    Cell::new(match hash(seed, at, 1) % 100 {
        0..=44 => "stone_bricks",
        45..=74 => "mossy_stone_bricks",
        75..=94 => "cracked_stone_bricks",
        _ => "infested_stone_bricks",
    })
}

struct Pen<'a> {
    room: &'a Room,
    seed: u64,
    out: &'a mut Blocks,
}

impl Pen<'_> {
    fn each(
        &mut self,
        c: impl Into<Span>,
        h: impl Into<Span>,
        f: impl Into<Span>,
        cell: impl Fn(u64, (i32, i32, i32)) -> Cell,
    ) {
        let (c, h, f) = (c.into(), h.into(), f.into());
        for c in c.0..=c.1 {
            for h in h.0..=h.1 {
                for f in f.0..=f.1 {
                    let at = self.room.at(c, h, f);
                    self.out.insert(at, cell(self.seed, at));
                }
            }
        }
    }

    fn brick(&mut self, c: impl Into<Span>, h: impl Into<Span>, f: impl Into<Span>) {
        self.each(c, h, f, brick);
    }

    fn put(
        &mut self,
        c: impl Into<Span>,
        h: impl Into<Span>,
        f: impl Into<Span>,
        name: &'static str,
    ) {
        self.each(c, h, f, |_, _| Cell::new(name));
    }

    fn air(&mut self, c: impl Into<Span>, h: impl Into<Span>, f: impl Into<Span>) {
        self.put(c, h, f, "air");
    }

    /// A block that looks one way.
    fn facing(
        &mut self,
        c: impl Into<Span>,
        h: impl Into<Span>,
        f: impl Into<Span>,
        name: &'static str,
        way: Way,
    ) {
        let facing = self.room.compass(way);
        self.each(c, h, f, |_, _| Cell::new(name).with("facing", facing));
    }

    fn slab(
        &mut self,
        c: impl Into<Span>,
        h: i32,
        f: impl Into<Span>,
        name: &'static str,
        kind: &'static str,
    ) {
        self.each(c, h, f, |_, _| Cell::new(name).with("type", kind));
    }

    /// Stairs; `up` is the way one climbs.
    fn stairs(&mut self, c: impl Into<Span>, h: i32, f: i32, name: &'static str, up: Way) {
        let facing = self.room.compass(up);
        self.each(c, h, f, |_, _| {
            Cell::new(name)
                .with("facing", facing)
                .with("half", "bottom")
                .with("shape", "straight")
        });
    }

    fn door(&mut self, c: i32, h: i32, f: i32, name: &'static str, way: Way) {
        let facing = self.room.compass(way);
        for (h, half) in [(h, "lower"), (h + 1, "upper")] {
            self.each(c, h, f, |_, _| {
                Cell::new(name)
                    .with("facing", facing)
                    .with("half", half)
                    .with("hinge", "left")
                    .with("open", "false")
                    .with("powered", "false")
            });
        }
    }

    fn chest(&mut self, c: i32, h: i32, f: i32, way: Way, table: &'static str) {
        let facing = self.room.compass(way);
        self.each(c, h, f, |_, _| {
            let mut chest = Cell::new("chest")
                .with("facing", facing)
                .with("type", "single");
            chest.extra = Extra::Loot(table);
            chest
        });
    }

    /// Outer walls, floor and roof, and air inside.
    fn shell(&mut self) {
        let (w, h, l, ..) = size(self.room.kind);
        self.brick((0, w - 1), (0, h - 1), (0, l - 1));
        self.air((1, w - 2), (1, h - 2), (1, l - 2));
    }

    /// The openings of three by three, and the door in the entrance.
    fn openings(&mut self) {
        let (_, _, l, c, base) = size(self.room.kind);
        self.air((c - 1, c + 1), (base + 1, base + 3), 0);
        for (i, &(c, f, base, way)) in exits(self.room.kind).iter().enumerate() {
            if self.room.open & (1 << i) == 0 {
                continue;
            }
            match way {
                Fwd | Back => self.air((c - 1, c + 1), (base + 1, base + 3), l - 1),
                Left | Right => self.air(c, (base + 1, base + 3), (f - 1, f + 1)),
            }
        }
        let h = base + 1;
        match self.room.door {
            Door::Opening => {}
            Door::Grates => self.grate(c, h),
            Door::Wood => {
                self.brick((c - 1, c + 1), (h, h + 2), 0);
                self.door(c, h, 0, "oak_door", Fwd);
            }
            Door::Iron => {
                self.brick((c - 1, c + 1), (h, h + 2), 0);
                self.door(c, h, 0, "iron_door", Fwd);
                for (f, way) in [(-1, Back), (1, Fwd)] {
                    let facing = self.room.compass(way);
                    self.each(c - 1, h + 1, f, |_, _| {
                        Cell::new("stone_button")
                            .with("face", "wall")
                            .with("facing", facing)
                            .with("powered", "false")
                    });
                }
            }
        }
    }

    fn grate(&mut self, c: i32, h: i32) {
        self.put((c - 1, c + 1), (h, h + 2), 0, "iron_bars");
        self.air(c, (h, h + 1), 0);
    }

    /// Now and then a block is missing from the side walls, never beside an opening or behind a torch.
    fn gaps(&mut self) {
        let (w, _, l, ..) = size(self.room.kind);
        let kept: &[i32] = if self.room.kind == Kind::Corridor {
            &[1, 5]
        } else {
            &[]
        };
        for c in [0, w - 1] {
            for f in (1..l - 1).filter(|f| !kept.contains(f)) {
                for h in 1..=3 {
                    let at = self.room.at(c, h, f);
                    if hash(self.seed, at, 2) % 100 < GAPS {
                        self.out.insert(at, Cell::new("air"));
                    }
                }
            }
        }
    }

    fn corridor(&mut self) {
        for f in [1, 5] {
            for (c, way) in [(1, Right), (3, Left)] {
                if hash(self.seed, self.room.at(c, 2, f), 3) % 100 < 10 {
                    self.facing(c, 2, f, "wall_torch", way);
                }
            }
        }
    }

    /// Down by half blocks, once and a half round a well.
    fn spiral(&mut self) {
        let slab = "smooth_stone_slab";
        self.brick(2, 6, 1);
        self.slab(3, 6, 1, slab, "bottom");
        self.brick(3, 5, (1, 2));
        self.slab(3, 5, 3, slab, "bottom");
        self.brick((2, 3), 4, 3);
        self.slab(1, 4, 3, slab, "bottom");
        self.brick(1, 3, (2, 3));
        self.slab(1, 3, 1, slab, "bottom");
        self.brick((1, 2), 2, 1);
        self.slab(3, 2, 1, slab, "bottom");
        self.brick(3, 1, (1, 2));
        self.slab(3, 1, 3, slab, "bottom");
    }

    fn straight(&mut self) {
        for h in 1..=6 {
            self.stairs((1, 3), h, 7 - h, "cobblestone_stairs", Back);
            if h < 6 {
                self.brick((1, 3), h, 6 - h);
            }
        }
    }

    /// The hall at the entrance's height, a way down ahead on the left, steps up on the right and from
    /// there a bridge over the way down.
    fn five_way(&mut self) {
        let slab = "smooth_stone_slab";
        self.brick((1, 8), 2, (1, 6));
        // the way down
        for c in [1, 5] {
            self.brick(c, 1, (5, 9));
            self.brick(c, (2, 4), (7, 9));
        }
        self.brick(1, 3, (5, 6));
        self.brick(1, 4, (5, 6));
        self.brick(5, 4, (5, 6));
        self.brick((2, 4), 1, (7, 8));
        self.slab((2, 4), 1, 9, slab, "bottom");
        self.slab((2, 4), 2, 7, slab, "bottom");
        // the steps up
        self.slab((6, 8), 3, 4, slab, "bottom");
        self.brick((5, 8), 3, (5, 6));
        self.slab((6, 8), 4, 6, slab, "bottom");
        self.brick((6, 8), 4, (7, 9));
        // the bridge
        self.slab(5, 5, (7, 9), slab, "bottom");
        self.slab((2, 4), 5, (7, 9), slab, "double");
        self.slab(1, 5, (7, 9), slab, "bottom");
        self.facing(3, 5, 6, "wall_torch", Back);
    }

    /// Two cells on the left of the passage, bars between them.
    fn prison(&mut self) {
        self.brick(4, (1, 3), (1, 9));
        self.put(4, (1, 3), (4, 6), "iron_bars");
        self.put((1, 3), (1, 3), 5, "iron_bars");
        for f in [2, 8] {
            self.door(4, 1, f, "iron_door", Left);
            self.put(4, 3, f, "iron_bars");
        }
    }

    fn altar(&mut self) {
        let slab = "stone_brick_slab";
        self.slab(1, 1, 1, slab, "bottom");
        self.slab(1, 1, 5, slab, "bottom");
        self.brick(1, 1, (2, 4));
        self.slab(2, 1, (2, 4), slab, "bottom");
        self.slab(1, 2, 2, slab, "bottom");
        self.slab(1, 2, 4, slab, "bottom");
        self.chest(1, 2, 3, Right, "stronghold_corridor");
    }

    fn pillar(&mut self) {
        self.slab((4, 6), 1, (4, 6), "smooth_stone_slab", "bottom");
        self.brick(5, (1, 3), 5);
        self.facing(5, 3, 6, "wall_torch", Fwd);
        self.facing(5, 3, 4, "wall_torch", Back);
        self.facing(4, 3, 5, "wall_torch", Left);
        self.facing(6, 3, 5, "wall_torch", Right);
    }

    fn fountain(&mut self) {
        self.brick((3, 7), 1, (3, 7));
        let flow = |level: &'static str| {
            move |_: u64, _: (i32, i32, i32)| Cell::new("water").with("level", level)
        };
        self.each((4, 6), 1, (4, 6), flow("1"));
        for (c, f) in [(4, 5), (6, 5), (5, 4), (5, 6)] {
            self.each(c, (1, 3), f, flow("8"));
            self.each(c, 4, f, flow("1"));
        }
        self.brick(5, (1, 3), 5);
        self.each(5, 4, 5, flow("0"));
    }

    /// A loft of planks on a hollow cobblestone pier, the chest up there.
    fn store(&mut self) {
        self.put((1, 9), 3, (1, 9), "cobblestone");
        self.put((2, 8), 3, (2, 8), "oak_planks");
        self.put((4, 6), (1, 3), (4, 6), "cobblestone");
        self.air(5, (1, 3), 5);
        for (c, f) in [(4, 5), (6, 5), (5, 4), (5, 6)] {
            self.air(c, 2, f);
        }
        self.facing(5, 3, 5, "wall_torch", Right);
        self.facing(1, (1, 3), 2, "ladder", Right);
        self.chest(7, 4, 8, Back, "stronghold_crossing");
    }

    fn library(&mut self, large: bool) {
        for (low, high) in [(1, 4), (6, 9)] {
            if low > 1 && !large {
                break;
            }
            for c in [1, 12] {
                self.put(c, (low, high), (1, 13), "bookshelf");
                for f in [1, 5, 9, 13] {
                    self.put(c, (low, high), f, "oak_planks");
                }
            }
        }
        for f in [3, 5, 7, 9, 11] {
            for c in [3, 6, 9] {
                self.put((c, c + 1), (1, 3), f, "bookshelf");
            }
        }
        for f in [1, 5, 9, 13] {
            self.facing(2, 3, f, "wall_torch", Right);
            self.facing(11, 3, f, "wall_torch", Left);
        }
        self.chest(10, 3, 5, Right, "stronghold_library");
        if large {
            self.gallery();
        }
        for c in 1..=12 {
            for h in 1..=4 {
                for f in 1..=13 {
                    let at = self.room.at(c, h, f);
                    if hash(self.seed, at, 4) % 100 < 7 && self.out[&at].name == "air" {
                        self.out.insert(at, Cell::new("cobweb"));
                    }
                }
            }
        }
    }

    /// The upper floor round a hole, its rail, the chandelier over the hole and the second chest.
    fn gallery(&mut self) {
        let fence = "oak_fence";
        self.put((1, 12), 5, (1, 13), "oak_planks");
        self.air((4, 9), 5, (3, 9));
        self.air((5, 9), 5, 10);
        self.air((6, 9), 5, 11);
        self.put((3, 10), 6, 2, fence);
        self.put(3, 6, (3, 10), fence);
        self.put(10, 6, (3, 12), fence);
        self.put(4, 6, (10, 11), fence);
        self.put(5, 6, (11, 12), fence);
        self.put((6, 9), 6, 12, fence);
        self.facing(3, (1, 7), 13, "ladder", Back);

        self.put((6, 7), (8, 9), 7, fence);
        self.put((5, 8), 7, 7, fence);
        self.put((6, 7), 7, 6, fence);
        self.put((6, 7), 7, 8, fence);
        self.put((6, 7), 8, 6, "torch");
        self.put((6, 7), 8, 8, "torch");
        self.put(5, 8, 7, "torch");
        self.put(8, 8, 7, "torch");

        self.chest(1, 8, 1, Right, "stronghold_library");
        self.air(1, 9, 1);
    }

    /// The portal lies flat over a pool of lava; the stairs with the spawner lead up from the door.
    fn portal(&mut self) {
        let bars = "iron_bars";
        // the roof steps down along the walls
        self.brick((1, 9), 6, (1, 13));
        self.brick((1, 9), 6, 14);
        self.air((2, 8), 6, (3, 13));
        // windows
        for c in [2, 4, 6, 8] {
            self.put(c, (3, 4), 15, bars);
        }
        for f in [3, 5, 7, 9, 11, 13] {
            self.put(0, (3, 4), f, bars);
            self.put(10, (3, 4), f, bars);
        }
        self.grate(5, 1);
        // the pool
        self.brick((3, 7), 1, (8, 12));
        self.put((4, 6), 1, (9, 11), "lava");
        // a trough of lava on either side of the door
        for (wall, inner) in [(1, 2), (9, 8)] {
            self.brick(inner, 1, (1, 4));
            self.brick(wall, 1, 4);
            self.put(wall, 1, (1, 3), "lava");
        }
        // the stairs
        self.brick((4, 6), 1, (5, 7));
        self.brick((4, 6), 2, (6, 7));
        self.brick((4, 6), 3, 7);
        for h in 1..=3 {
            self.stairs((4, 6), h, 3 + h, "stone_brick_stairs", Fwd);
        }
        self.each(5, 3, 6, |_, _| {
            let mut spawner = Cell::new("spawner");
            spawner.extra = Extra::Silverfish;
            spawner
        });
        // the frames, each looking at the middle
        for i in -1..=1 {
            for (c, f, way) in [
                (5 + i, 12, Back),
                (5 + i, 8, Fwd),
                (3, 10 + i, Right),
                (7, 10 + i, Left),
            ] {
                let facing = self.room.compass(way);
                self.each(c, 3, f, |seed, at| {
                    let eye = hash(seed, at, 5).is_multiple_of(10);
                    Cell::new("end_portal_frame")
                        .with("eye", if eye { "true" } else { "false" })
                        .with("facing", facing)
                });
            }
        }
    }
}

pub(super) fn draw(room: &Room, seed: u64, out: &mut Blocks) {
    let mut pen = Pen { room, seed, out };
    pen.shell();
    match room.kind {
        Kind::Corridor => {
            pen.gaps();
            pen.corridor();
        }
        Kind::TurnLeft | Kind::TurnRight => pen.gaps(),
        Kind::SpiralStairs => pen.spiral(),
        Kind::StraightStairs => pen.straight(),
        Kind::FiveWay => pen.five_way(),
        Kind::Prison => pen.prison(),
        Kind::Altar => pen.altar(),
        Kind::Plain => {}
        Kind::Pillar => pen.pillar(),
        Kind::Fountain => pen.fountain(),
        Kind::Store => pen.store(),
        Kind::LibraryLarge => pen.library(true),
        Kind::LibrarySmall => pen.library(false),
        Kind::Portal => {
            pen.portal();
            return;
        }
        Kind::Filler => {}
    }
    pen.openings();
}

/// Bars and fences join the blocks beside them; the game only does so when something changes there.
pub(super) fn join(out: &mut Blocks) {
    let joins = |name: &str| matches!(name, "iron_bars" | "oak_fence");
    let solid = |name: &str| {
        name.ends_with("stone_bricks") || matches!(name, "cobblestone" | "oak_planks" | "bookshelf")
    };
    let mut set = Vec::new();
    for (&(x, y, z), cell) in out.iter().filter(|(_, c)| joins(c.name)) {
        let mut cell = cell.clone();
        for (side, dx, dz) in [
            ("east", 1, 0),
            ("north", 0, -1),
            ("south", 0, 1),
            ("west", -1, 0),
        ] {
            let on = out
                .get(&(x + dx, y, z + dz))
                .is_some_and(|n| n.name == cell.name || solid(n.name));
            cell = cell.with(side, if on { "true" } else { "false" });
        }
        set.push(((x, y, z), cell));
    }
    out.extend(set);
}
