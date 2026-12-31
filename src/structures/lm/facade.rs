//! Facade and roof helpers for buildings drawn square in their own frame and turned onto their bearing:
//! a `Face` writes along one wall whatever way it looks, and `Turned` lays roofs straight onto the
//! turned grid from continuous frame coordinates, so their slopes carry no resampling steps.

use super::kit::*;

/// One wall in the square frame: `a` runs along it from the origin, `d` is metres out of its outer
/// skin (0 the skin itself, negative inside).
#[derive(Clone, Copy)]
pub(in crate::structures) struct Face {
    pub x: i32,
    pub z: i32,
    pub along: Dir,
    pub out: Dir,
}

/// How a window opening ends at its top.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::structures) enum Head {
    Flat,
    /// Hung stairs in both upper corners.
    Arch,
}

impl Face {
    pub fn cell(&self, a: i32, d: i32) -> (i32, i32) {
        let ((ax, az), (ox, oz)) = (self.along.step(), self.out.step());
        (self.x + ax * a + ox * d, self.z + az * a + oz * d)
    }

    pub fn put(&self, g: &mut Grid, a: i32, y: i32, d: i32, p: Part) {
        let (x, z) = self.cell(a, d);
        g.set(x, y, z, p);
    }

    pub fn clear(&self, g: &mut Grid, a: i32, y: i32, d: i32) {
        let (x, z) = self.cell(a, d);
        g.clear(x, y, z);
    }

    pub fn fill(&self, g: &mut Grid, a: (i32, i32), y: (i32, i32), d: i32, p: Part) {
        for aa in a.0..=a.1 {
            for yy in y.0..=y.1 {
                self.put(g, aa, yy, d, p);
            }
        }
    }

    /// Glass `deep` metres back behind an open reveal; `stairs` cuts the arch.
    #[allow(clippy::too_many_arguments)]
    pub fn window(
        &self,
        g: &mut Grid,
        a: (i32, i32),
        y: (i32, i32),
        deep: i32,
        glass: Block,
        head: Head,
        stairs: Block,
    ) {
        for aa in a.0..=a.1 {
            for yy in y.0..=y.1 {
                for d in 0..deep {
                    self.clear(g, aa, yy, -d);
                }
                self.put(g, aa, yy, -deep, b(glass));
            }
        }
        if head == Head::Arch && a.1 > a.0 {
            self.put(g, a.0, y.1, 0, hung(stairs, self.along.back()));
            self.put(g, a.1, y.1, 0, hung(stairs, self.along));
        }
    }

    /// A one-metre balcony: its slab under layer `y`, a railing round it.
    pub fn balcony(&self, g: &mut Grid, a: (i32, i32), y: i32, slab: Block, rail: Block) {
        for aa in a.0..=a.1 {
            self.put(g, aa, y - 1, 1, Part::Slab(slab, true));
            self.put(g, aa, y, 1, Part::Joined(rail));
        }
    }

    /// A closed dark oak door in an opening `deep` metres back, its two layers from `y`.
    pub fn door(&self, g: &mut Grid, a: i32, y: i32, deep: i32, left: bool) {
        self.put(g, a, y, -deep, Part::Door(self.out.back(), left, false));
        self.put(g, a, y + 1, -deep, Part::Door(self.out.back(), left, true));
        for d in 0..deep {
            self.clear(g, a, y, -d);
            self.clear(g, a, y + 1, -d);
        }
    }
}

/// A square-frame grid turned onto its bearing, with the way back from its cells to the frame.
pub(in crate::structures) struct Turned {
    pub grid: Grid,
    pub anchor: (f64, f64),
    pivot: (f64, f64),
    sin: f64,
    cos: f64,
}

impl Turned {
    pub fn new(src: &Grid, deg: f64, pivot: (f64, f64)) -> Self {
        let (grid, anchor) = turn(src, deg, pivot);
        let (sin, cos) = deg.to_radians().sin_cos();
        Self {
            grid,
            anchor,
            pivot,
            sin,
            cos,
        }
    }

    /// Frame position of the middle of cell column (x, z).
    pub fn frame(&self, x: i32, z: i32) -> (f64, f64) {
        let (a, c) = (
            f64::from(x) + 0.5 - self.anchor.0,
            f64::from(z) + 0.5 - self.anchor.1,
        );
        (
            self.cos * a + self.sin * c + self.pivot.0,
            -self.sin * a + self.cos * c + self.pivot.1,
        )
    }

    /// Grid position of a frame point.
    pub fn world(&self, u: f64, v: f64) -> (f64, f64) {
        let (a, c) = (u - self.pivot.0, v - self.pivot.1);
        (
            self.cos * a - self.sin * c + self.anchor.0,
            self.sin * a + self.cos * c + self.anchor.1,
        )
    }

    pub fn world_cell(&self, u: f64, v: f64) -> (i32, i32) {
        let (x, z) = self.world(u, v);
        (x.floor() as i32, z.floor() as i32)
    }

    /// Lays a roof over the frame box: `top` gives the roof's upper surface at a frame point (in layers)
    /// and the layer it starts from; half metres become slabs. Cells already there stay. Where the roof
    /// ends or drops, its open side is closed with `wall` down to the start layer.
    pub fn roof(
        &mut self,
        span: (f64, f64, f64, f64),
        full: Block,
        slab: Block,
        wall: Block,
        top: &dyn Fn(f64, f64) -> Option<(f64, i32)>,
    ) {
        let at: Vec<(f64, f64)> = [
            (span.0, span.2),
            (span.1, span.2),
            (span.0, span.3),
            (span.1, span.3),
        ]
        .iter()
        .map(|p| self.world(p.0, p.1))
        .collect();
        let low =
            |f: fn(&(f64, f64)) -> f64| at.iter().map(f).fold(f64::MAX, f64::min).floor() as i32;
        let high =
            |f: fn(&(f64, f64)) -> f64| at.iter().map(f).fold(f64::MIN, f64::max).ceil() as i32;
        for z in low(|p| p.1)..=high(|p| p.1) {
            for x in low(|p| p.0)..=high(|p| p.0) {
                if x < 0 || z < 0 {
                    continue;
                }
                let (u, v) = self.frame(x, z);
                let Some((h, base)) = top(u, v) else { continue };
                let half = (h * 2.0).round() as i32;
                let full_top = half.div_euclid(2) - 1;
                let drop = Dir::ALL.iter().any(|d| {
                    let (dx, dz) = d.step();
                    let (nu, nv) = self.frame(x + dx, z + dz);
                    top(nu, nv).is_none_or(|(nh, _)| nh < h - 2.0)
                });
                let from = if drop { base } else { base.max(full_top - 2) };
                for y in from..=full_top {
                    if self.grid.get(x, y, z).is_none() {
                        self.grid.set(
                            x,
                            y,
                            z,
                            b(if drop && y < full_top - 1 { wall } else { full }),
                        );
                    }
                }
                if half.rem_euclid(2) == 1
                    && full_top + 1 >= base
                    && self.grid.get(x, full_top + 1, z).is_none()
                {
                    self.grid.set(x, full_top + 1, z, Part::Slab(slab, false));
                }
            }
        }
    }
}

/// A hipped roof over a frame rectangle: `slope` gives its height over the eaves at each metre in from
/// the edges, `gable` marks the sides (west, east, north, south) that end upright instead.
#[derive(Clone, Copy)]
pub(in crate::structures) struct Hip {
    pub rect: (f64, f64, f64, f64),
    pub eave: i32,
    pub slope: fn(f64) -> f64,
    pub cap: f64,
    pub gable: [bool; 4],
}

impl Hip {
    pub fn top(&self, u: f64, v: f64) -> Option<(f64, i32)> {
        let (x0, x1, z0, z1) = self.rect;
        if u < x0 || u > x1 || v < z0 || v > z1 {
            return None;
        }
        let sides = [u - x0, x1 - u, v - z0, z1 - v];
        let d = sides
            .iter()
            .zip(self.gable)
            .filter(|(_, g)| !g)
            .map(|(s, _)| *s)
            .fold(f64::MAX, f64::min);
        Some((
            f64::from(self.eave) + (self.slope)(d).min(self.cap),
            self.eave,
        ))
    }
}

/// The highest of several roofs at a frame point.
pub(in crate::structures) fn highest(roofs: &[Hip], u: f64, v: f64) -> Option<(f64, i32)> {
    roofs
        .iter()
        .filter_map(|r| r.top(u, v))
        .max_by(|a, b| a.0.total_cmp(&b.0))
}
