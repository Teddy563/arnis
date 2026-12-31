//! The gates of locks, and the water between two of them.

use super::AROUND;
use crate::bresenham::bresenham_line;
use crate::coordinate_system::cartesian::XZBBox;
use crate::osm_parser::ProcessedElement;
use crate::water_depth::BigWaterField;
use fnv::{FnvHashMap, FnvHashSet};

type Cell = (i32, i32);

/// The widest lock a gate drawn as a point closes, in blocks to a side.
const HALF: i32 = 24;
/// The biggest chamber that is known by its gates alone, in columns.
const CHAMBER: usize = 900;

/// The water columns the mapped gates stand in, joined side to side. A gate that is a point
/// goes the shortest way across.
pub(super) fn gates(
    elements: &[ProcessedElement],
    field: &BigWaterField,
    area: &XZBBox,
) -> FnvHashSet<Cell> {
    let mut out = FnvHashSet::default();
    let wet = |x: i32, z: i32| field.dist_at(x, z) > 0;
    let mut draw = |a: Cell, b: Cell| {
        let mut last: Option<Cell> = None;
        for (x, _, z) in bresenham_line(a.0, 0, a.1, b.0, 0, b.1) {
            // Water passes between two columns that meet at a corner.
            let corner = last.filter(|l| l.0 != x && l.1 != z).map(|l| (l.0, z));
            out.extend(
                corner
                    .into_iter()
                    .chain([(x, z)])
                    .filter(|&(x, z)| wet(x, z)),
            );
            last = Some((x, z));
        }
    };
    let is_gate = |e: &ProcessedElement| e.tags().get("waterway").is_some_and(|w| w == "lock_gate");
    for element in elements.iter().filter(|e| is_gate(e)) {
        match element {
            ProcessedElement::Way(way) => {
                for pair in way.nodes.windows(2) {
                    draw((pair[0].x, pair[0].z), (pair[1].x, pair[1].z));
                }
            }
            ProcessedElement::Node(n) => {
                // The mapped point may lie beside the drawn water.
                let near = (-3..=3).flat_map(|dz| (-3..=3).map(move |dx| (n.x + dx, n.z + dz)));
                let Some((x, z)) = near
                    .filter(|&(x, z)| wet(x, z))
                    .min_by_key(|&(x, z)| ((x - n.x).pow(2) + (z - n.z).pow(2), x, z))
                else {
                    continue;
                };
                if x - area.min_x() < 2
                    || area.max_x() - x < 2
                    || z - area.min_z() < 2
                    || area.max_z() - z < 2
                {
                    continue;
                }
                let end = |dx: f64, dz: f64| {
                    (1..=HALF).find_map(|t| {
                        let t = f64::from(t);
                        let p = (x + (dx * t).round() as i32, z + (dz * t).round() as i32);
                        (!wet(p.0, p.1)).then_some((p, t))
                    })
                };
                let across = (0..16).filter_map(|k| {
                    let (dz, dx) = (f64::from(k) * std::f64::consts::PI / 16.0).sin_cos();
                    let ((a, m), (b, n)) = (end(dx, dz)?, end(-dx, -dz)?);
                    Some((m + n, a, b))
                });
                if let Some((_, a, b)) = across.min_by(|p, q| p.0.total_cmp(&q.0)) {
                    draw(a, b);
                }
            }
            ProcessedElement::Relation(_) => {}
        }
    }
    out
}

/// The water closed in between two gates or more, with no lock mapped round it.
pub(super) fn chambers(gates: &FnvHashSet<Cell>, field: &BigWaterField) -> FnvHashSet<Cell> {
    // Which gate a column belongs to: those that touch are one.
    let mut gate_of: FnvHashMap<Cell, usize> = FnvHashMap::default();
    let mut sorted: Vec<Cell> = gates.iter().copied().collect();
    sorted.sort_unstable();
    for (id, &cell) in sorted.iter().enumerate() {
        let mut open = vec![cell];
        while let Some((x, z)) = open.pop() {
            if gates.contains(&(x, z)) && !gate_of.contains_key(&(x, z)) {
                gate_of.insert((x, z), id);
                open.extend(super::RING.iter().map(|(dx, dz)| (x + dx, z + dz)));
            }
        }
    }
    let mut out = FnvHashSet::default();
    let mut seen: FnvHashSet<Cell> = FnvHashSet::default();
    for &(gx, gz) in &sorted {
        for (dx, dz) in AROUND {
            let start = (gx + dx, gz + dz);
            if seen.contains(&start)
                || gates.contains(&start)
                || field.dist_at(start.0, start.1) == 0
            {
                continue;
            }
            let (mut room, mut open): (FnvHashSet<Cell>, Vec<Cell>) =
                (Default::default(), vec![start]);
            let mut doors: FnvHashSet<usize> = Default::default();
            while let Some((x, z)) = open.pop().filter(|_| room.len() <= CHAMBER) {
                if let Some(&gate) = gate_of.get(&(x, z)) {
                    doors.insert(gate);
                } else if field.dist_at(x, z) > 0 && room.insert((x, z)) {
                    open.extend(AROUND.iter().map(|(dx, dz)| (x + dx, z + dz)));
                }
            }
            seen.extend(&room);
            if room.len() <= CHAMBER && doors.len() >= 2 {
                out.extend(room);
            }
        }
    }
    out
}
