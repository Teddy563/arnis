//! Doors between a building and one whose outline stands on its floor, under
//! `--regional-style on`: what the smaller one leaves of a storey is often too thin for a
//! stair, so it opens into the rooms next to it. Cut when the second of the two is built,
//! and placed by the plans of both, which every tile makes alike.

use super::canvas::Canvas;
use super::*;
use fnv::{FnvHashMap, FnvHashSet};

type Cell2 = (i32, i32);

/// Pieces smaller than this stay shut.
const MIN_CELLS: usize = 6;
/// Two walls and what may lie between them.
const MAX_WALL: i32 = 3;

struct Floor {
    y: i32,
    top: i32,
    /// Cells one can stand in, and whether furniture may stand there.
    open: FnvHashMap<Cell2, bool>,
    doors: FnvHashSet<Cell2>,
    /// Where a stair or a street door leads in.
    served: Vec<Cell2>,
}

/// The storeys of a building that stands, for the ones still to be built.
pub struct Storeys {
    rings: Vec<Vec<Cell2>>,
    bounds: (Cell2, Cell2),
    walls: FnvHashSet<Cell2>,
    slab: Block,
    floors: Vec<Floor>,
    /// Its stairs, and what their rows count from.
    ways: Option<(regional_stairs::Stairs, i32)>,
}

impl Storeys {
    pub(super) fn of(req: &InteriorRequest) -> Self {
        Self {
            rings: req.claims.iter().map(|c| c.ring.clone()).collect(),
            bounds: req.bounds,
            walls: req.walls.iter().copied().collect(),
            slab: req.floor_block,
            floors: Vec::new(),
            ways: None,
        }
    }

    pub(super) fn climbed_by(&mut self, stairs: regional_stairs::Stairs, abs: i32) {
        self.ways = Some((stairs, abs));
    }

    pub(super) fn add(&mut self, c: &Canvas, y: i32, served: Vec<Cell2>) {
        let (open, doors) = c.plan();
        self.floors.push(Floor {
            y,
            top: c.top,
            open,
            doors,
            served,
        });
    }

    fn holds(&self, other: &Storeys) -> bool {
        let stands = |cell: &Cell2| {
            self.rings
                .iter()
                .any(|ring| index::covers(ring, cell.0, cell.1))
        };
        !self.rings.is_empty()
            && other
                .floors
                .first()
                .is_some_and(|f| f.open.keys().any(stands))
    }
}

impl Floor {
    /// The pieces of the floor no stair and no street door leads into.
    fn cut_off(&self) -> Vec<FnvHashSet<Cell2>> {
        let mut seen: FnvHashSet<Cell2> = FnvHashSet::default();
        let mut out = Vec::new();
        let mut cells: Vec<Cell2> = self.open.keys().copied().collect();
        cells.sort_unstable();
        for first in cells {
            if !seen.insert(first) {
                continue;
            }
            let mut piece = FnvHashSet::from_iter([first]);
            let mut queue = vec![first];
            while let Some(c) = queue.pop() {
                for d in DIRS {
                    let n = (c.0 + d.0, c.1 + d.1);
                    if (self.open.contains_key(&n) || self.doors.contains(&n)) && seen.insert(n) {
                        piece.insert(n);
                        queue.push(n);
                    }
                }
            }
            if piece.len() >= MIN_CELLS && !self.served.iter().any(|c| piece.contains(c)) {
                out.push(piece);
            }
        }
        out
    }

    /// Where a wall between a cell of `piece` and one of `other` is thinnest: the cell, the way
    /// through and the number of cells in between.
    fn way_to(&self, piece: &FnvHashSet<Cell2>, other: &Floor) -> Option<(Cell2, Cell2, i32)> {
        let inside = |f: &Floor, c: Cell2| f.open.contains_key(&c) || f.doors.contains(&c);
        let ways = piece.iter().filter_map(|&a| {
            let used = *self.open.get(&a)?;
            DIRS.into_iter()
                .filter_map(|d| {
                    let at = |k: i32| (a.0 + d.0 * k, a.1 + d.1 * k);
                    let k = (1..=MAX_WALL + 1)
                        .find(|&k| inside(self, at(k)) || inside(other, at(k)))?;
                    let there = *other.open.get(&at(k))?;
                    let cost = i32::from(used) + i32::from(there) + k;
                    (k > 1).then_some(((cost, mix(a.0, a.1, 0xD00B), d), (a, d, k - 1)))
                })
                .min()
        });
        ways.min().map(|w| w.1)
    }
}

fn met(a: (Cell2, Cell2), b: (Cell2, Cell2)) -> bool {
    a.0 .0 <= b.1 .0 && b.0 .0 <= a.1 .0 && a.0 .1 <= b.1 .1 && b.0 .1 <= a.1 .1
}

/// Takes the outer wall of either out of the rooms of the other where a building just built and
/// one that stands share floor, as the wings of a hospital mapped over one another do, and cuts
/// the stairs anew it has laid its floors and roof through.
pub fn clear_stairs(
    editor: &mut WorldEditor,
    bounds: (Cell2, Cell2),
    floor: &dyn Fn(Cell2) -> bool,
) {
    let standing = std::mem::take(editor.storeys());
    let mine = standing.last().filter(|m| m.bounds == bounds);
    let near = |o: &&Storeys| met(bounds, o.bounds) && mine.is_none_or(|m| !std::ptr::eq(m, *o));
    if let Some(mine) = mine {
        for other in standing.iter().filter(near) {
            // What the new one has furnished stands where the old wall was.
            clear_walls(editor, &mine.walls, &other.floors, true);
            clear_walls(editor, &other.walls, &mine.floors, false);
        }
    }
    let crossed = |cell: Cell2| floor(cell) || mine.is_some_and(|m| m.walls.contains(&cell));
    for other in standing.iter().filter(near) {
        if let Some((stairs, abs)) = &other.ways {
            if stairs.stands_on(&crossed) {
                stairs.build(editor, *abs);
            }
        }
    }
    if let Some((stairs, abs)) = mine.and_then(|m| m.ways.as_ref()) {
        let walled = |cell: Cell2| {
            standing
                .iter()
                .filter(near)
                .any(|o| o.walls.contains(&cell))
        };
        if stairs.stands_on(&walled) {
            stairs.build(editor, *abs);
        }
    }
    *editor.storeys() = standing;
}

fn clear_walls(
    editor: &mut WorldEditor,
    walls: &FnvHashSet<Cell2>,
    floors: &[Floor],
    furnished: bool,
) {
    for floor in floors {
        let inside = |c: &&Cell2| floor.open.get(c).is_some_and(|&used| furnished || !used);
        for &(x, z) in walls.iter().filter(inside) {
            for y in floor.y + 1..=floor.top {
                editor.set_block_absolute(AIR, x, y, z, None, Some(&[]));
            }
        }
    }
}

/// Notes a building's storeys and opens those cut off from its stairs to the neighbour's.
pub(super) fn join(editor: &mut WorldEditor, mine: Storeys) {
    let mut standing = std::mem::take(editor.storeys());
    for other in &standing {
        if !met(mine.bounds, other.bounds) || !(mine.holds(other) || other.holds(&mine)) {
            continue;
        }
        for a in &mine.floors {
            let Some(b) = other.floors.iter().find(|b| b.y == a.y) else {
                continue;
            };
            for (from, to) in [(a, b), (b, a)] {
                for piece in from.cut_off() {
                    if let Some(way) = from.way_to(&piece, to) {
                        open(editor, way, a.y, mine.slab);
                    }
                }
            }
        }
    }
    standing.push(mine);
    *editor.storeys() = standing;
}

/// A door in the first cell of the wall, air through the rest and on both sides.
fn open(editor: &mut WorldEditor, (from, d, thick): (Cell2, Cell2, i32), y: i32, slab: Block) {
    for k in 0..=thick + 1 {
        let (x, z) = (from.0 + d.0 * k, from.1 + d.1 * k);
        editor.set_block_absolute(slab, x, y, z, None, None);
        for (row, half, door) in [
            (1, "lower", DARK_OAK_DOOR_LOWER),
            (2, "upper", DARK_OAK_DOOR_UPPER),
        ] {
            let block = if k == 1 {
                cached_prop_block(
                    door,
                    &[("half", half), ("facing", facing(d)), ("hinge", "left")],
                )
            } else {
                BlockWithProperties::simple(AIR)
            };
            editor.set_block_with_properties_absolute(block, x, y + row, z, None, Some(&[]));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn floor(xs: std::ops::Range<i32>, served: Vec<Cell2>) -> Floor {
        let cells = xs.flat_map(|x| (0..10).map(move |z| ((x, z), false)));
        Floor {
            y: 4,
            top: 7,
            open: cells.collect(),
            doors: FnvHashSet::default(),
            served,
        }
    }

    #[test]
    fn a_strip_without_a_stair_opens_through_the_wall_beside_it() {
        let strip = floor(0..2, Vec::new());
        let tower = floor(3..12, vec![(6, 5)]);
        let pieces = strip.cut_off();
        assert_eq!(pieces.len(), 1);
        let ((x, _), d, thick) = strip.way_to(&pieces[0], &tower).unwrap();
        assert_eq!((x, d, thick), (1, (1, 0), 1));
        assert!(tower.cut_off().is_empty(), "the tower has its stair");
        assert!(floor(0..2, vec![(0, 0)]).cut_off().is_empty());
        let beyond = floor(2 + MAX_WALL + 1..12, Vec::new());
        assert!(strip.way_to(&pieces[0], &beyond).is_none(), "too far");
    }
}
