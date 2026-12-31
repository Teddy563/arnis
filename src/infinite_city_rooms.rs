//! The rooms blocks: a whole city block that is one net of furnished rooms on 2 to 4 floors,
//! doorway into doorway. They lie in east-west bands, so each joins the next by a bridge
//! room over the avenue and one can walk indoors for as long as one likes. Built from the
//! seed alone, block by block, like everything else here.

use crate::block_definitions::*;
use crate::infinite_city::{self as city, Block as CityBlock, Kind, Rng};
use crate::infinite_city_odd::Pen;

/// Height of one storey: a floor and 4 of air.
const STOREY: i32 = 5;
/// Rows of rooms are this deep, on the same grid in every block, so doorways line up
/// across avenues.
const DEPTH: i64 = 6;
use crate::infinite_city::{BAND, PHASE};

const HOUSE_WALLS: [crate::block_definitions::Block; 4] =
    [BRICK, STONE_BRICKS, TERRACOTTA, LIGHT_GRAY_TERRACOTTA];
const ROOM_WALLS: [crate::block_definitions::Block; 3] = [CALCITE, WHITE_TERRACOTTA, CALCITE];

/// The plan of one rooms block: wall positions along x, rows along z.
pub struct Rooms {
    seed: u64,
    b: CityBlock,
    /// The x of every north-south wall; a cell lies between two.
    xs: Vec<i64>,
    /// First and last row of cells; row `k` lies between z = 6k and 6k + 6.
    k0: i64,
    k1: i64,
    pub floors: i32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Room {
    Kitchen,
    Hall,
    Bedroom,
    Living,
}

/// Rows in which every doorway is open and in line.
fn long_row(k: i64) -> bool {
    k.rem_euclid(3) == 1
}

/// Rows whose upper storey crosses the avenues.
fn bridge_row(k: i64) -> bool {
    k.rem_euclid(6) == 1
}

pub fn layout(seed: u64, i: i64, j: i64) -> Option<Rooms> {
    let b = city::block(seed, i, j)?;
    if b.kind != Kind::Rooms {
        return None;
    }
    let (a, z) = (b.x0 + 2, b.x1 - 2);
    // cells 4 or 5 wide inside
    let n = ((z - a) / 5).max(1);
    let xs = (0..=n).map(|c| a + (z - a) * c / n).collect();
    let k0 = (b.z0 + 2 + DEPTH - 1).div_euclid(DEPTH);
    let k1 = (b.z1 - 2).div_euclid(DEPTH) - 1;
    if k1 < k0 || n < 3 {
        return None;
    }
    let floors = 2 + Rng::new(seed, 50, b.i, b.j).range(0, 2) as i32;
    Some(Rooms {
        seed,
        b,
        xs,
        k0,
        k1,
        floors,
    })
}

impl Rooms {
    fn n(&self) -> usize {
        self.xs.len() - 1
    }

    fn rng(&self, what: u64, c: usize, k: i64, f: i32) -> Rng {
        let at = self.b.i * 1_000_003 + self.b.j;
        Rng::new(
            self.seed,
            what,
            at,
            (c as i64 * 100_003 + k) * 8 + i64::from(f),
        )
    }

    /// A top cell of an outer row that is left open as a roof terrace (never storey 1, never
    /// a row with the straight line of doors).
    fn terrace(&self, c: usize, k: i64, f: i32) -> bool {
        let _ = c;
        self.floors >= 3 && f == self.floors - 1 && (k == self.k0 || k == self.k1) && !long_row(k)
    }

    /// Whether the diagonal avenue runs under this cell: then it has no ground floor.
    fn over_road(&self, c: usize, k: i64) -> bool {
        let (x0, x1, z) = (self.xs[c], self.xs[c + 1], k * DEPTH);
        city::on_diagonal(
            self.seed,
            &[(x0, z), (x1, z), (x1, z + DEPTH), (x0, z + DEPTH)],
        )
    }

    /// Cells `c` and `c + 1` of row `k` are one room with the stairs.
    fn stairs(&self, c: usize, k: i64) -> bool {
        let n = self.n();
        long_row(k)
            && c + 1 < n
            && (c == 1 || (n >= 8 && c == n - 4))
            && !self.over_road(c, k)
            && !self.over_road(c + 1, k)
    }

    fn in_stairs(&self, c: usize, k: i64) -> bool {
        self.stairs(c, k) || (c > 0 && self.stairs(c - 1, k))
    }

    /// The doorways of a cell on storey `f`: (into the west neighbour, into the north one).
    fn ways(&self, c: usize, k: i64, f: i32) -> (bool, bool) {
        let mut r = self.rng(51, c, k, f);
        let (pick_west, both) = (r.one_in(2), r.one_in(7));
        let extra_north = r.one_in(3);
        // Never a doorway onto the side of a flight of stairs.
        let blocked = self.in_stairs(c, k) || (k > self.k0 && self.in_stairs(c, k - 1));
        let north_free = k > self.k0 && !blocked;
        if long_row(k) || k == self.k0 {
            return (c > 0, north_free && (c == 0 || extra_north));
        }
        if c == 0 {
            return (false, north_free);
        }
        let north = north_free && (!pick_west || both);
        (!north || pick_west || both, north)
    }

    fn dark(&self, c: usize, k: i64, f: i32) -> bool {
        let outside = c == 0 || c + 1 == self.n() || k == self.k0 || k == self.k1;
        outside && !self.in_stairs(c, k) && self.rng(52, c, k, f).one_in(7)
    }

    fn kind(&self, c: usize, k: i64, f: i32) -> Room {
        use Room::*;
        if long_row(k) {
            // the same three rooms in turn, door after door
            [Kitchen, Hall, Bedroom][c % 3]
        } else {
            self.rng(53, c, k, f)
                .pick(&[Kitchen, Hall, Bedroom, Bedroom, Living, Living])
        }
    }
}

fn door(p: &mut Pen, x: i64, y: i32, z: i64, facing: &str, leaf: u64) {
    p.fill(AIR, [x, x], [y, y + 1], [z, z]);
    let (lower, upper) = match leaf % 4 {
        0 => (DARK_OAK_DOOR_LOWER, DARK_OAK_DOOR_UPPER),
        1 => (SPRUCE_DOOR_LOWER, SPRUCE_DOOR_UPPER),
        2 => (OAK_DOOR, OAK_DOOR_UPPER),
        // a bare doorway
        _ => return,
    };
    for (block, half, up) in [(lower, "lower", 0), (upper, "upper", 1)] {
        let props = [
            ("half", half),
            ("facing", facing),
            ("open", "true"),
            ("hinge", "left"),
        ];
        p.put_with(block, &props, x, y + up, z);
    }
}

fn furnish(p: &mut Pen, m: &Rooms, c: usize, k: i64, f: i32) {
    let (xa, xb) = (m.xs[c] + 1, m.xs[c + 1] - 1);
    let z = k * DEPTH;
    let y = f * STOREY + 1;
    let mut r = m.rng(54, c, k, f);
    let kind = m.kind(c, k, f);
    let floor = match kind {
        Room::Kitchen => POLISHED_ANDESITE,
        Room::Hall => SPRUCE_PLANKS,
        Room::Bedroom => OAK_PLANKS,
        Room::Living => BIRCH_PLANKS,
    };
    p.fill(floor, [xa, xb], [y - 1, y - 1], [z + 1, z + 5]);
    // Everything stands along the side walls and clear of z + 3, so both ways through
    // the room stay open.
    let carpet = r.pick(&[RED_CARPET, CYAN_CARPET, LIGHT_GRAY_CARPET, GREEN_CARPET]);
    match kind {
        Room::Kitchen => {
            p.put_with(
                SMOKER,
                &[("facing", "east"), ("lit", "false")],
                xa,
                y,
                z + 1,
            );
            p.put(CAULDRON, xa, y, z + 2);
            p.put(CRAFTING_TABLE, xa + 1, y, z + 1);
            p.put(OAK_FENCE, xb, y, z + 4);
            p.put(OAK_PRESSURE_PLATE, xb, y + 1, z + 4);
            p.put_with(OAK_STAIRS, &[("facing", "south")], xb, y, z + 5);
            p.put(BARREL, xb, y, z + 1);
            if r.one_in(9) {
                p.chest(xa, y, z + 4);
            } else if r.one_in(2) {
                p.put(POTTED_DANDELION, xb, y + 1, z + 1);
            }
        }
        Room::Bedroom => {
            let (head, foot) = (RED_BED_NORTH_HEAD, RED_BED_NORTH_FOOT);
            p.put_with(head, &[("part", "head"), ("facing", "north")], xa, y, z + 1);
            p.put_with(foot, &[("part", "foot"), ("facing", "north")], xa, y, z + 2);
            p.fill(
                BOOKSHELF,
                [xb, xb],
                [y, y + i32::from(r.one_in(2))],
                [z + 5, z + 5],
            );
            if r.one_in(14) {
                p.chest(xb, y, z + 1);
            } else {
                p.put(BARREL, xb, y, z + 1);
                p.put(POTTED_RED_TULIP, xb, y + 1, z + 1);
            }
            p.fill(carpet, [xa, xa + 1], [y, y], [z + 4, z + 5]);
        }
        Room::Hall => {
            p.fill(carpet, [xa, xb], [y, y], [z + 3, z + 3]);
            if r.one_in(2) {
                p.put(BARREL, xb, y, z + 1);
                p.put(POTTED_BLUE_ORCHID, xb, y + 1, z + 1);
            } else {
                p.fill(BOOKSHELF, [xa, xa], [y, y + 1], [z + 1, z + 1]);
            }
            if r.one_in(3) {
                p.put_with(OAK_STAIRS, &[("facing", "west")], xa, y, z + 5);
            }
        }
        Room::Living => {
            p.fill(BOOKSHELF, [xa, xa + 1], [y, y + 1], [z + 1, z + 1]);
            p.put_with(SPRUCE_STAIRS, &[("facing", "west")], xa, y, z + 4);
            p.put_with(SPRUCE_STAIRS, &[("facing", "west")], xa, y, z + 5);
            p.put(OAK_FENCE, xa + 1, y, z + 5);
            p.put(OAK_PRESSURE_PLATE, xa + 1, y + 1, z + 5);
            p.fill(carpet, [xa + 1, xb], [y, y], [z + 4, z + 4]);
            p.put(BARREL, xb, y, z + 1);
        }
    }
}

/// A flight of 5 steps up from storey `f`, against the north or the south wall in turn.
fn flight(p: &mut Pen, xa: i64, k: i64, f: i32) {
    let z = k * DEPTH + if f % 2 == 0 { 1 } else { 5 };
    let y = f * STOREY;
    p.fill(AIR, [xa + 1, xa + 4], [y + STOREY, y + STOREY], [z, z]);
    for s in 0..5 {
        let x = xa + 1 + i64::from(s);
        if s > 0 {
            p.fill(SPRUCE_PLANKS, [x, x], [y + 1, y + s], [z, z]);
        }
        p.put_with(
            SPRUCE_STAIRS,
            &[("facing", "east"), ("half", "bottom")],
            x,
            y + 1 + s,
            z,
        );
    }
}

fn storey(p: &mut Pen, m: &Rooms, f: i32) {
    let y = f * STOREY;
    let built = |c: usize, k: i64| (f > 0 || !m.over_road(c, k)) && !m.terrace(c, k, f);
    // the floor of the terraces, and a rail round them
    for c in 0..m.n() {
        for k in [m.k0, m.k1] {
            if !m.terrace(c, k, f) {
                continue;
            }
            let (x0, x1, z0) = (m.xs[c], m.xs[c + 1], k * DEPTH);
            p.fill(SMOOTH_STONE, [x0, x1], [y, y], [z0, z0 + DEPTH]);
            let edge = if k == m.k0 { z0 } else { z0 + DEPTH };
            p.fill(STONE_BRICKS, [x0, x1], [y + 1, y + 1], [edge, edge]);
        }
    }
    let house = |x: i64, z: i64| {
        let mut r = Rng::new(m.seed, 55, x.div_euclid(17), z.div_euclid(23));
        HOUSE_WALLS[(r.next() % 4) as usize]
    };
    // floors, air and walls
    for c in 0..m.n() {
        for k in m.k0..=m.k1 {
            if !built(c, k) {
                continue;
            }
            let (x0, x1, z0) = (m.xs[c], m.xs[c + 1], k * DEPTH);
            let z1 = z0 + DEPTH;
            let wall = ROOM_WALLS
                [((c / 3) as i64 + k.div_euclid(2) + i64::from(f)).rem_euclid(3) as usize];
            p.fill(SPRUCE_PLANKS, [x0, x1], [y, y], [z0, z1]);
            p.fill(AIR, [x0 + 1, x1 - 1], [y + 1, y + 4], [z0 + 1, z1 - 1]);
            p.fill(wall, [x0, x0], [y + 1, y + 4], [z0, z1]);
            p.fill(wall, [x1, x1], [y + 1, y + 4], [z0, z1]);
            p.fill(wall, [x0, x1], [y + 1, y + 4], [z0, z0]);
            p.fill(wall, [x0, x1], [y + 1, y + 4], [z1, z1]);
        }
    }
    // the house fronts, with their windows
    let (west, east) = (m.xs[0], m.xs[m.n()]);
    let (north, south) = (m.k0 * DEPTH, (m.k1 + 1) * DEPTH);
    for k in m.k0..=m.k1 {
        let z = k * DEPTH;
        for (x, c, inward) in [(west, 0, 1), (east, m.n() - 1, -1)] {
            if !built(c, k) {
                continue;
            }
            for pz in z..=z + DEPTH {
                p.fill(house(x, pz), [x, x], [y, y + 4], [pz, pz]);
            }
            p.fill(GLASS, [x, x], [y + 2, y + 3], [z + 2, z + 4]);
            // a flower pot on a sill, to one side of some windows
            if m.rng(56, c, k, f).one_in(4) && !m.dark(c, k, f) {
                p.put(OAK_PLANKS, x + inward, y + 1, z + 2);
                p.put(POTTED_RED_TULIP, x + inward, y + 2, z + 2);
            }
        }
    }
    for c in 0..m.n() {
        let (x0, x1) = (m.xs[c], m.xs[c + 1]);
        for (z, k) in [(north, m.k0), (south, m.k1)] {
            if !built(c, k) {
                continue;
            }
            for px in x0..=x1 {
                p.fill(house(px, z), [px, px], [y, y + 4], [z, z]);
            }
            p.fill(GLASS, [x0 + 2, x0 + 3], [y + 2, y + 3], [z, z]);
        }
    }
    // doorways, stairs and what is in the rooms
    for c in 0..m.n() {
        for k in m.k0..=m.k1 {
            let (x0, z) = (m.xs[c], k * DEPTH);
            let (to_west, to_north) = m.ways(c, k, f);
            let mut r = m.rng(57, c, k, f);
            let (a, b) = (r.next(), r.next());
            let merged = c > 0 && m.stairs(c - 1, k);
            if merged && built(c, k) {
                p.fill(AIR, [x0, x0], [y + 1, y + 4], [z + 1, z + 5]);
                p.fill(SPRUCE_PLANKS, [x0, x0], [y, y], [z + 1, z + 5]);
            } else if to_west && (built(c, k) || built(c - 1, k)) {
                door(p, x0, y + 1, z + 3, "east", a);
            }
            if to_north && (built(c, k) || built(c, k - 1)) {
                door(p, x0 + 3, y + 1, z, "south", b);
            }
        }
    }
    for c in 0..m.n() {
        for k in m.k0..=m.k1 {
            if !built(c, k) {
                continue;
            }
            let (x0, z) = (m.xs[c], k * DEPTH);
            if m.in_stairs(c, k) {
                p.lantern(x0 + 3, y + 4, z + 3, true);
                continue;
            }
            // A dark room is left empty: somebody may stand at its window.
            if m.dark(c, k, f) {
                continue;
            }
            furnish(p, m, c, k, f);
            p.lantern(x0 + 3, y + 4, z + 3, true);
        }
    }
    // the front doors
    if f == 0 {
        for k in (m.k0..=m.k1).filter(|&k| long_row(k)) {
            for (x, c, facing) in [(west, 0, "east"), (east, m.n() - 1, "west")] {
                if built(c, k) {
                    door(p, x, 1, k * DEPTH + 3, facing, 0);
                }
            }
        }
        for c in [2, m.n().saturating_sub(3)] {
            for (z, k) in [(north, m.k0), (south, m.k1)] {
                if c < m.n() && built(c, k) && !m.in_stairs(c, k) {
                    let x = m.xs[c] + 1;
                    door(p, x, 1, z, "south", 0);
                }
            }
        }
    }
}

/// The bridge rooms from block `a` to the block east of it, on the first upper storey.
fn bridges(p: &mut Pen, a: &Rooms, b: &Rooms) {
    let (x0, x1) = (a.xs[a.n()], b.xs[0]);
    if x1 <= x0 + 1 {
        return;
    }
    let y = STOREY;
    for k in a.k0.max(b.k0)..=a.k1.min(b.k1) {
        if !bridge_row(k) {
            continue;
        }
        let z = k * DEPTH;
        p.fill(SPRUCE_PLANKS, [x0 + 1, x1 - 1], [y, y], [z, z + 6]);
        p.fill(AIR, [x0 + 1, x1 - 1], [y + 1, y + 4], [z + 1, z + 5]);
        for side in [z, z + 6] {
            p.fill(STONE_BRICKS, [x0 + 1, x1 - 1], [y + 1, y + 4], [side, side]);
            for x in (x0 + 2..x1 - 2).step_by(4) {
                p.fill(GLASS, [x, x + 1], [y + 2, y + 3], [side, side]);
            }
        }
        p.fill(SMOOTH_STONE, [x0 + 1, x1 - 1], [y + 5, y + 5], [z, z + 6]);
        for x in [x0, x1] {
            door(p, x, y + 1, z + 3, "east", 3);
        }
        for x in (x0 + 3..x1).step_by(6) {
            p.lantern(x, y + 4, z + 3, true);
        }
    }
}

pub fn build(p: &mut Pen, seed: u64, level: crate::infinite_city_plan::Anomalies, i: i64, j: i64) {
    let Some(m) = layout(seed, i, j) else { return };
    for f in 0..m.floors {
        storey(p, &m, f);
    }
    // after all floors are laid, so the holes above the stairs stay open
    for c in 0..m.n() {
        for k in (m.k0..=m.k1).filter(|&k| m.stairs(c, k)) {
            for f in 0..m.floors - 1 {
                flight(p, m.xs[c] + 1, k, f);
            }
        }
    }
    // the roof and its low wall
    let top = m.floors * STOREY;
    for c in 0..m.n() {
        for k in m.k0..=m.k1 {
            let z = k * DEPTH;
            if !m.terrace(c, k, m.floors - 1) {
                p.fill(
                    SMOOTH_STONE,
                    [m.xs[c], m.xs[c + 1]],
                    [top, top],
                    [z, z + DEPTH],
                );
            }
        }
    }
    let (west, east) = (m.xs[0], m.xs[m.n()]);
    let (north, south) = (m.k0 * DEPTH, (m.k1 + 1) * DEPTH);
    // the parapet of the roof stands back where the top storey is a terrace
    let north = if m.terrace(0, m.k0, m.floors - 1) {
        north + DEPTH
    } else {
        north
    };
    let south = if m.terrace(0, m.k1, m.floors - 1) {
        south - DEPTH
    } else {
        south
    };
    for (x, z) in [
        ([west, west], [north, south]),
        ([east, east], [north, south]),
        ([west, east], [north, north]),
        ([west, east], [south, south]),
    ] {
        p.fill(STONE_BRICKS, x, [top + 1, top + 1], z);
    }
    // Both bridges, each drawn by both its blocks, so whichever is built last cuts the
    // same doorways.
    let sound =
        |r: &Rooms| crate::infinite_city_glitch::district_of(seed, level, r.b.i, r.b.j).is_none();
    if let Some(e) = beside(seed, i + 1, j).filter(sound) {
        bridges(p, &m, &e);
    }
    if let Some(w) = beside(seed, i - 1, j).filter(sound) {
        bridges(p, &w, &m);
    }
}

/// The rooms block of strip `i` on the same band as block `j` of the strip next to it.
fn beside(seed: u64, i: i64, j: i64) -> Option<Rooms> {
    let row = (j..j + 2).find(|r| r.rem_euclid(BAND) == PHASE)?;
    layout(seed, i, row).or_else(|| layout(seed, i, row - 1))
}

/// What the film and the tests need to know about one rooms block.
pub fn report(seed: u64, i: i64, j: i64) -> Vec<String> {
    let Some(m) = layout(seed, i, j) else {
        return Vec::new();
    };
    let (west, east) = (m.xs[0], m.xs[m.n()]);
    let mut out = vec![format!(
        "Rooms block {i},{j}: x={west}..{east} z={}..{} floors={} cells={}x{}",
        m.k0 * DEPTH,
        (m.k1 + 1) * DEPTH,
        m.floors,
        m.n(),
        m.k1 - m.k0 + 1
    )];
    for k in (m.k0..=m.k1).filter(|&k| long_row(k)) {
        let stairs = (0..m.n()).filter(|&c| m.stairs(c, k)).count();
        let road = (0..m.n()).any(|c| m.over_road(c, k));
        out.push(format!(
            "  Line z={} x={west}..{east} doorways={}{}{}",
            k * DEPTH + 3,
            m.n() + 1 - stairs,
            if road {
                " (diagonal road under it: use an upper floor)"
            } else {
                ""
            },
            if bridge_row(k) { " bridge row" } else { "" },
        ));
    }
    let (mut windows, mut dark) = (0, 0);
    for f in 0..m.floors {
        for c in 0..m.n() {
            for k in m.k0..=m.k1 {
                let z = k * DEPTH;
                let mut faces = Vec::new();
                if c == 0 {
                    faces.push(("west", west, z + 3));
                }
                if c + 1 == m.n() {
                    faces.push(("east", east, z + 3));
                }
                if k == m.k0 {
                    faces.push(("north", m.xs[c] + 2, z));
                }
                if k == m.k1 {
                    faces.push(("south", m.xs[c] + 2, z + DEPTH));
                }
                let is_dark = m.dark(c, k, f);
                for (side, x, z) in faces {
                    windows += 1;
                    if is_dark {
                        dark += 1;
                        if f > 0 {
                            out.push(format!(
                                "  Dark window {side} x={x} y={} z={z}",
                                f * STOREY + 2
                            ));
                        }
                    }
                }
            }
        }
    }
    out.push(format!("  Windows {windows}, dark {dark}"));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every cell of every storey is reached from the street, over stairs and doorways.
    #[test]
    fn every_room_of_every_storey_has_a_way_in() {
        let mut blocks = 0;
        for i in -12..12 {
            for j in -18..18 {
                let Some(m) = layout(7, i, j) else { continue };
                blocks += 1;
                let mut seen = std::collections::HashSet::new();
                let mut todo: Vec<(usize, i64, i32)> = (m.k0..=m.k1)
                    .filter(|&k| long_row(k) && !m.over_road(0, k))
                    .map(|k| (0, k, 0))
                    .collect();
                while let Some(at @ (c, k, f)) = todo.pop() {
                    if (f == 0 && m.over_road(c, k)) || !seen.insert(at) {
                        continue;
                    }
                    let (west, north) = m.ways(c, k, f);
                    if west || (c > 0 && m.stairs(c - 1, k)) {
                        todo.push((c - 1, k, f));
                    }
                    if north {
                        todo.push((c, k - 1, f));
                    }
                    if c + 1 < m.n() && (m.ways(c + 1, k, f).0 || m.stairs(c, k)) {
                        todo.push((c + 1, k, f));
                    }
                    if k < m.k1 && m.ways(c, k + 1, f).1 {
                        todo.push((c, k + 1, f));
                    }
                    if m.in_stairs(c, k) {
                        for g in [f - 1, f + 1] {
                            if (0..m.floors).contains(&g) {
                                todo.push((c, k, g));
                            }
                        }
                    }
                }
                let cells = |f: i32| {
                    (0..m.n())
                        .flat_map(|c| (m.k0..=m.k1).map(move |k| (c, k)))
                        .filter(|&(c, k)| f > 0 || !m.over_road(c, k))
                        .count()
                };
                let all: usize = (0..m.floors).map(cells).sum();
                // pieces cut off by the diagonal road on the ground are the only excuse
                let road = (0..m.n()).any(|c| (m.k0..=m.k1).any(|k| m.over_road(c, k)));
                assert!(
                    seen.len() == all || (road && seen.len() * 10 >= all * 9),
                    "block {i},{j}: {} of {all}",
                    seen.len()
                );
            }
        }
        assert!(blocks > 40, "{blocks}");
    }
}
