//! The grid toolkit landmark models share: the Brandenburger Tor's `Grid`, parts and `finish`, and
//! `turn`, which sets a model built square in its own frame onto its real bearing.

pub(in crate::structures) use super::super::brandenburger_tor::{
    b, finish, hung, stair, Dir, Grid, Part,
};
pub(in crate::structures) use super::super::schematic::PalettizedSchematic;
pub(in crate::structures) use crate::block_definitions::*;

use std::collections::{BTreeMap, HashSet};

/// The direction nearest to `d` turned `deg` clockwise seen from above (east toward south).
fn turn_dir(d: Dir, deg: f64) -> Dir {
    let (dx, dz) = d.step();
    let (s, c) = deg.to_radians().sin_cos();
    let (x, z) = (
        c * f64::from(dx) - s * f64::from(dz),
        s * f64::from(dx) + c * f64::from(dz),
    );
    if x.abs() >= z.abs() {
        if x > 0.0 {
            Dir::E
        } else {
            Dir::W
        }
    } else if z > 0.0 {
        Dir::S
    } else {
        Dir::N
    }
}

fn turn_part(p: Part, deg: f64) -> Part {
    match p {
        Part::Stair(blk, d, top) => Part::Stair(blk, turn_dir(d, deg), top),
        Part::Door(d, left, upper) => Part::Door(turn_dir(d, deg), left, upper),
        other => other,
    }
}

/// Whether a cell has an empty horizontal neighbour, so it shows on a facade.
fn exposed(cells: &BTreeMap<(i32, i32, i32), Part>, x: i32, y: i32, z: i32) -> bool {
    Dir::ALL.iter().any(|d| {
        let (dx, dz) = d.step();
        !cells.contains_key(&(x + dx, y, z + dz))
    })
}

/// Turns `src`, built square in its own frame (u along x, v along z), by `deg` clockwise seen from
/// above (+x toward +z, the bearing convention of `work/landmarks/fpcheck.py`) about `pivot` (u, v),
/// and shifts it so every cell is at x, z >= 0. Returns the grid and where `pivot` lands, the
/// model XZ to use as the anchor.
///
/// Each destination cell takes the source cell under its centre (nearest neighbour, no holes). A
/// cell that ends up on a facade but came from inside a wall takes the nearest facade cell of the
/// source instead, so joint courses, pilasters and window reveals do not alias into stripes along
/// a turned wall. Stairs and trapdoors face the nearest quarter of their turned direction.
pub(in crate::structures) fn turn(src: &Grid, deg: f64, pivot: (f64, f64)) -> (Grid, (f64, f64)) {
    let (s, c) = deg.to_radians().sin_cos();
    let fwd = |u: f64, v: f64| {
        let (a, b) = (u - pivot.0, v - pivot.1);
        (c * a - s * b, s * a + c * b)
    };
    let back = |x: f64, z: f64| (c * x + s * z + pivot.0, -s * x + c * z + pivot.1);
    let (mut x0, mut x1, mut z0, mut z1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    let mut layers: BTreeMap<i32, ()> = BTreeMap::new();
    for &(u, y, v) in src.cells.keys() {
        layers.insert(y, ());
        for (du, dv) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
            let (x, z) = fwd(f64::from(u) + du, f64::from(v) + dv);
            (x0, x1, z0, z1) = (x0.min(x), x1.max(x), z0.min(z), z1.max(z));
        }
    }
    if src.cells.is_empty() {
        return (Grid::default(), pivot);
    }
    let (ox, oz) = (x0.floor() as i32 - 1, z0.floor() as i32 - 1);
    let (nx, nz) = (x1.ceil() as i32 + 1, z1.ceil() as i32 + 1);
    let src_skin: HashSet<(i32, i32, i32)> = src
        .cells
        .keys()
        .filter(|&&(u, y, v)| exposed(&src.cells, u, y, v))
        .copied()
        .collect();
    let mut out = Grid::default();
    let mut from: BTreeMap<(i32, i32, i32), (f64, f64)> = BTreeMap::new();
    for &y in layers.keys() {
        for z in oz..=nz {
            for x in ox..=nx {
                let (u, v) = back(f64::from(x) + 0.5, f64::from(z) + 0.5);
                if let Some(p) = src.get(u.floor() as i32, y, v.floor() as i32) {
                    out.set(x - ox, y, z - oz, turn_part(p, deg));
                    from.insert((x - ox, y, z - oz), (u, v));
                }
            }
        }
    }
    // Facade clean-up: a destination facade cell sampled from inside a wall takes the nearest
    // source facade cell within 1.5 cells.
    let mut fix: Vec<((i32, i32, i32), Part)> = Vec::new();
    for (&(x, y, z), &(u, v)) in &from {
        let (su, sv) = (u.floor() as i32, v.floor() as i32);
        if !exposed(&out.cells, x, y, z) || src_skin.contains(&(su, y, sv)) {
            continue;
        }
        let mut best: Option<(f64, Part)> = None;
        for dv in -2..=2 {
            for du in -2..=2 {
                let (cu, cv) = (su + du, sv + dv);
                if !src_skin.contains(&(cu, y, cv)) {
                    continue;
                }
                let d = (f64::from(cu) + 0.5 - u).hypot(f64::from(cv) + 0.5 - v);
                if d <= 1.5 && best.is_none_or(|(bd, _)| d < bd) {
                    best = src.get(cu, y, cv).map(|p| (d, p));
                }
            }
        }
        if let Some((_, p)) = best {
            fix.push(((x, y, z), turn_part(p, deg)));
        }
    }
    for ((x, y, z), p) in fix {
        out.set(x, y, z, p);
    }
    (out, (-f64::from(ox), -f64::from(oz)))
}

type Cell3 = (i32, i32, i32);

/// The groups of face-connected cells of `g`.
fn groups(g: &Grid) -> Vec<Vec<Cell3>> {
    const FACES: [Cell3; 6] = [
        (1, 0, 0),
        (-1, 0, 0),
        (0, 1, 0),
        (0, -1, 0),
        (0, 0, 1),
        (0, 0, -1),
    ];
    // One byte per cell of the box round them: 0 empty, 1 to do, 2 in a group.
    let (mut lo, mut hi) = (
        (i32::MAX, i32::MAX, i32::MAX),
        (i32::MIN, i32::MIN, i32::MIN),
    );
    for &(x, y, z) in g.cells.keys() {
        lo = (lo.0.min(x), lo.1.min(y), lo.2.min(z));
        hi = (hi.0.max(x), hi.1.max(y), hi.2.max(z));
    }
    if g.cells.is_empty() {
        return Vec::new();
    }
    let span = |a: i32, b: i32| (b - a + 1) as usize;
    let (sx, sy, sz) = (span(lo.0, hi.0), span(lo.1, hi.1), span(lo.2, hi.2));
    let at = |(x, y, z): Cell3| {
        let inside =
            (lo.0..=hi.0).contains(&x) && (lo.1..=hi.1).contains(&y) && (lo.2..=hi.2).contains(&z);
        inside.then(|| span(lo.0, x) - 1 + sx * (span(lo.1, y) - 1 + sy * (span(lo.2, z) - 1)))
    };
    let mut state = vec![0u8; sx * sy * sz];
    for &k in g.cells.keys() {
        state[at(k).unwrap_or(0)] = 1;
    }
    let mut take = |k: Cell3| match at(k) {
        Some(i) if state[i] == 1 => {
            state[i] = 2;
            true
        }
        _ => false,
    };
    let mut out = Vec::new();
    for &k in g.cells.keys() {
        if !take(k) {
            continue;
        }
        let mut group = vec![k];
        let mut i = 0;
        while i < group.len() {
            let (x, y, z) = group[i];
            i += 1;
            for (dx, dy, dz) in FACES {
                let n = (x + dx, y + dy, z + dz);
                if take(n) {
                    group.push(n);
                }
            }
        }
        out.push(group);
    }
    out
}

/// Joins every group of at most `max` cells that does not reach layer `ground_y` and touches the rest only
/// along an edge: one bridge cell (a copy of a cell of the group) between the group and the nearest cell it
/// touches that way. This holds together the thin features (a one-cell rib, post or slab course) that the
/// turn left diagonal.
pub(in crate::structures) fn tie_small(g: &mut Grid, ground_y: i32, max: usize) {
    for group in groups(g)
        .into_iter()
        .filter(|c| c.len() <= max && c.iter().all(|k| k.1 > ground_y))
    {
        let inside: HashSet<Cell3> = group.iter().copied().collect();
        'tie: for &(x, y, z) in &group {
            for (dx, dy, dz) in (-1..=1)
                .flat_map(|dx| (-1..=1).flat_map(move |dy| (-1..=1).map(move |dz| (dx, dy, dz))))
            {
                let far = (x + dx, y + dy, z + dz);
                if i32::abs(dx) + i32::abs(dy) + i32::abs(dz) != 2
                    || inside.contains(&far)
                    || g.get(far.0, far.1, far.2).is_none()
                {
                    continue;
                }
                for (bx, by, bz) in [(dx, 0, 0), (0, dy, 0), (0, 0, dz)] {
                    let at = (x + bx, y + by, z + bz);
                    if at != (x, y, z) && g.get(at.0, at.1, at.2).is_none() {
                        if let Some(part) = g.get(x, y, z) {
                            g.set(at.0, at.1, at.2, part);
                        }
                        break 'tie;
                    }
                }
            }
        }
    }
}

/// Removes every group of at most `max` cells that has no cell on or below layer `ground_y`: small
/// leftovers of a turned or clipped feature that hang in the air.
pub(in crate::structures) fn drop_floating(g: &mut Grid, ground_y: i32, max: usize) {
    for group in groups(g)
        .into_iter()
        .filter(|c| c.len() <= max && c.iter().all(|k| k.1 > ground_y))
    {
        for (x, y, z) in group {
            g.clear(x, y, z);
        }
    }
}

/// Puts back cells a hollowing took out when something above them would otherwise float: every cell not
/// held from layer `ground_y` (through face contacts) gets back the removed cell under it, until none is
/// left to give back. `removed` holds the cells and parts the hollowing took away.
pub(in crate::structures) fn restore_under_floating(
    g: &mut Grid,
    removed: &std::collections::HashMap<Cell3, Part>,
    ground_y: i32,
) {
    const FACES: [Cell3; 6] = [
        (1, 0, 0),
        (-1, 0, 0),
        (0, 1, 0),
        (0, -1, 0),
        (0, 0, 1),
        (0, 0, -1),
    ];
    for _ in 0..24 {
        let mut held: HashSet<Cell3> = g
            .cells
            .keys()
            .copied()
            .filter(|k| k.1 <= ground_y)
            .collect();
        let mut stack: Vec<Cell3> = held.iter().copied().collect();
        while let Some((x, y, z)) = stack.pop() {
            for (dx, dy, dz) in FACES {
                let n = (x + dx, y + dy, z + dz);
                if g.get(n.0, n.1, n.2).is_some() && held.insert(n) {
                    stack.push(n);
                }
            }
        }
        let give: Vec<(Cell3, Part)> = g
            .cells
            .keys()
            .filter(|k| !held.contains(k))
            .filter_map(|&(x, y, z)| removed.get(&(x, y - 1, z)).map(|&p| ((x, y - 1, z), p)))
            .filter(|&((x, y, z), _)| g.get(x, y, z).is_none())
            .collect();
        if give.is_empty() {
            return;
        }
        for ((x, y, z), p) in give {
            g.set(x, y, z, p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quarter_turn_keeps_every_cell_and_faces_stairs_round() {
        let mut g = Grid::default();
        g.fill((0, 9), (0, 2), (0, 3), b(STONE));
        g.set(0, 3, 0, stair(STONE, Dir::E));
        let (t, at) = turn(&g, 90.0, (5.0, 2.0));
        assert_eq!(t.cells.len(), g.cells.len());
        assert!(t
            .cells
            .values()
            .any(|p| *p == Part::Stair(STONE, Dir::S, false)));
        assert!(at.0 >= 0.0 && at.1 >= 0.0);
        assert!(t.cells.keys().all(|&(x, _, z)| x >= 0 && z >= 0));
    }

    #[test]
    fn a_turned_wall_keeps_its_facade_material() {
        // A 3-thick wall, calcite skin on both faces, stone inside; at 25 degrees no stone shows.
        let mut g = Grid::default();
        g.fill((0, 40), (0, 0), (0, 2), b(STONE));
        g.fill((0, 40), (0, 0), (0, 0), b(CALCITE));
        g.fill((0, 40), (0, 0), (2, 2), b(CALCITE));
        g.fill((0, 0), (0, 0), (0, 2), b(CALCITE));
        g.fill((40, 40), (0, 0), (0, 2), b(CALCITE));
        let (t, _) = turn(&g, 25.0, (20.0, 1.0));
        let shows_stone = t
            .cells
            .iter()
            .any(|(&(x, y, z), p)| *p == b(STONE) && exposed(&t.cells, x, y, z));
        assert!(!shows_stone);
    }
}
