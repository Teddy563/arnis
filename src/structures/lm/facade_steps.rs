//! Facades of buildings that stand at an angle to the world's grid, one world row or column per
//! step: a window drawn one or two steps wide keeps that width, and a reveal one block deep keeps
//! that depth, all along the wall.

use super::kit::*;

/// One step of a facade: the front cell of the wall, the way out of it, which side of the path it
/// belongs to, and its number along that side (of `count`).
#[derive(Clone, Copy, Debug)]
pub(in crate::structures) struct Step {
    pub x: i32,
    pub z: i32,
    pub out: Dir,
    pub side: usize,
    pub i: i32,
    #[allow(dead_code)] // part of what a step says about its side
    pub count: i32,
    /// Metres from the start of the side.
    pub s: f64,
}

impl Step {
    /// The cell `k` blocks out of the wall's front cell (negative: behind it).
    pub fn at(&self, k: i32) -> (i32, i32) {
        let (dx, dz) = self.out.step();
        (self.x + dx * k, self.z + dz * k)
    }

    /// Steps from the middle of the side; the two middle steps of an even count are both 0.
    #[allow(clippy::wrong_self_convention)]
    #[cfg(test)]
    pub fn from_middle(&self) -> i32 {
        let (m, odd) = (self.count / 2, self.count % 2);
        if self.i < m {
            m - 1 - self.i + odd
        } else {
            self.i - m
        }
    }
}

/// The steps of an open path of corners in model coordinates, walked with the building on its left
/// as a map shows it (x east, z south), so the street lies on the right.
pub(in crate::structures) fn steps(path: &[(f64, f64)]) -> Vec<Step> {
    let mut out = Vec::new();
    for (side, w) in path.windows(2).enumerate() {
        let ((ax, az), (cx, cz)) = (w[0], w[1]);
        let (dx, dz) = (cx - ax, cz - az);
        let len = dx.hypot(dz);
        // Right of the walk, seen from above with z south.
        let (nx, nz) = (-dz / len, dx / len);
        let mut found: Vec<Step> = Vec::new();
        let columns = nz.abs() >= nx.abs();
        let (from, to, run) = if columns { (ax, cx, dx) } else { (az, cz, dz) };
        let (lo, hi) = (
            (from.min(to) - 0.5).ceil() as i32,
            (from.max(to) - 0.5).ceil() as i32,
        );
        for q in lo..hi {
            let t = (f64::from(q) + 0.5 - from) / run;
            let (dir, wall) = if columns {
                (if nz > 0.0 { Dir::S } else { Dir::N }, az + dz * t)
            } else {
                (if nx > 0.0 { Dir::E } else { Dir::W }, ax + dx * t)
            };
            // The last cell whose middle is still behind the wall line.
            let front = match dir {
                Dir::S | Dir::E => (wall - 0.5).floor() as i32,
                Dir::N | Dir::W => (wall - 0.5).ceil() as i32,
            };
            let (x, z) = if columns { (q, front) } else { (front, q) };
            found.push(Step {
                x,
                z,
                out: dir,
                side,
                i: 0,
                count: 0,
                s: t * len,
            });
        }
        found.sort_by(|a, c| a.s.total_cmp(&c.s));
        let count = found.len() as i32;
        out.extend(found.into_iter().enumerate().map(|(i, st)| Step {
            i: i as i32,
            count,
            ..st
        }));
    }
    out
}

/// Lays a side out in flat panels of the given widths (in steps, from its start): the steps of a panel
/// move onto one plane, the mean of the wall behind them. The wall then turns only between panels.
pub(in crate::structures) fn panels(all: &mut [Step], side: usize, widths: &[i32]) {
    let of: Vec<usize> = (0..all.len()).filter(|&n| all[n].side == side).collect();
    let mut from = 0;
    for &wide in widths {
        let to = (from + wide as usize).min(of.len());
        let panel = &of[from..to];
        from = to;
        if panel.is_empty() {
            break;
        }
        let mean = |f: fn(&Step) -> i32| {
            (f64::from(panel.iter().map(|&n| f(&all[n])).sum::<i32>()) / panel.len() as f64).round()
                as i32
        };
        let (x, z) = (mean(|s| s.x), mean(|s| s.z));
        for &n in panel {
            match all[n].out {
                Dir::E | Dir::W => all[n].x = x,
                Dir::N | Dir::S => all[n].z = z,
            }
        }
    }
}

/// Which panel a step stands in, and its place there from the start.
pub(in crate::structures) fn place(widths: &[i32], i: i32) -> (usize, i32) {
    let mut left = i;
    for (n, &wide) in widths.iter().enumerate() {
        if left < wide {
            return (n, left);
        }
        left -= wide;
    }
    (widths.len() - 1, widths[widths.len() - 1] - 1)
}

/// Whether a point lies in a closed polygon.
pub(in crate::structures) fn inside(poly: &[(f64, f64)], x: f64, z: f64) -> bool {
    let n = poly.len();
    (0..n).fold(false, |odd, i| {
        let ((ax, az), (cx, cz)) = (poly[i], poly[(i + 1) % n]);
        odd != ((az > z) != (cz > z) && x < (cx - ax) * (z - az) / (cz - az) + ax)
    })
}

/// Distance from a point to a segment.
pub(in crate::structures) fn distance(
    (ax, az): (f64, f64),
    (cx, cz): (f64, f64),
    x: f64,
    z: f64,
) -> f64 {
    let (dx, dz) = (cx - ax, cz - az);
    let t = (((x - ax) * dx + (z - az) * dz) / (dx * dx + dz * dz)).clamp(0.0, 1.0);
    (x - ax - dx * t).hypot(z - az - dz * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panels_are_flat_and_keep_every_step() {
        let mut st = steps(&[(20.0, 10.0), (0.0, 16.0)]);
        panels(&mut st, 0, &[4, 6, 10]);
        assert_eq!(st.len(), 20);
        assert!(
            st[0..4].iter().all(|s| s.z == st[0].z) && st[4..10].iter().all(|s| s.z == st[4].z)
        );
        assert_ne!(st[0].z, st[10].z);
        assert_eq!(
            (place(&[4, 6, 10], 3), place(&[4, 6, 10], 4)),
            ((0, 3), (1, 0))
        );
    }

    #[test]
    fn a_slanting_wall_has_one_step_a_column_and_looks_to_its_street() {
        // Along the north side of a building from east to west: the street is on the right, north.
        let st = steps(&[(20.0, 10.0), (0.0, 16.0), (0.0, 30.0)]);
        let north: Vec<_> = st.iter().filter(|s| s.side == 0).collect();
        assert_eq!(north.len(), 20);
        assert!(north.iter().all(|s| s.out == Dir::N && s.count == 20));
        let west: Vec<_> = st.iter().filter(|s| s.side == 1).collect();
        assert_eq!(west.len(), 14);
        assert!(west.iter().all(|s| s.out == Dir::W && s.x == 0));
        assert_eq!(west[6].from_middle(), 0);
        assert_eq!(west[7].from_middle(), 0);
    }
}
