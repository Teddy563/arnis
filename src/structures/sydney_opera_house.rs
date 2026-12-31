//! The Sydney Opera House on Bennelong Point at one block per metre: ten shells, every one a
//! spherical triangle cut from one sphere of 75.2 m, on the granite podium with the Monumental
//! Steps, and the broadwalk round the point on its sandstone seawall, out to the mapped shore.
//!
//! Heights are metres above the harbour: layer 0 is the water's top layer, which is also the
//! generated quay ground the broadwalk ramps down to where it meets the map.

use std::collections::{BTreeMap, HashMap, HashSet};

use super::brandenburger_tor::{finish as finish_grid, Dir, Grid, Part};
use super::schematic::PalettizedSchematic;
use crate::block_definitions::*;

const RADIUS: f64 = 75.2;
/// Plan metres east and south of 33.8568 S, 151.2153 E; model cells are these plus the origin.
const ORIGIN_X: i32 = 106;
const ORIGIN_Z: i32 = 83;
const MIN_X: i32 = -106;
const MAX_X: i32 = 64;
const MIN_Z: i32 = -83;
const MAX_Z: i32 = 152;
/// Foot of the seawall in the harbour bed.
const FOOT: i32 = -5;
/// Model layer of the harbour's top water layer, the generated ground of the quays.
pub const GROUND: i32 = -FOOT;
/// The broadwalk, 3 m above the water.
const BROADWALK: i32 = 2;
/// The podium deck, 13 m above the water.
const DECK: i32 = 12;
/// Plan point pinned to the landmark's latitude and longitude, mid-podium.
const PIN: (i32, i32) = (-10, 25);
pub const ANCHOR_X: f64 = (PIN.0 + ORIGIN_X) as f64;
pub const ANCHOR_Z: f64 = (PIN.1 + ORIGIN_Z) as f64;

/// Bennelong Point's mapped shore (the edge of the harbour polygons), from the Circular Quay
/// side round the point to the Farm Cove side.
const SHORE: &[(f64, f64)] = &[
    (-97.2, 70.4),
    (-83.2, 8.3),
    (-68.6, -52.8),
    (-65.9, -64.3),
    (-64.9, -68.3),
    (-63.8, -69.5),
    (-62.8, -70.4),
    (-60.8, -70.3),
    (-58.9, -70.0),
    (-56.2, -69.1),
    (-51.3, -67.7),
    (-46.4, -66.4),
    (-44.6, -67.4),
    (-36.3, -70.1),
    (-24.0, -74.0),
    (-18.1, -75.7),
    (-10.2, -76.7),
    (-4.2, -76.9),
    (4.1, -76.3),
    (13.2, -74.6),
    (23.8, -71.7),
    (31.0, -68.9),
    (36.0, -65.9),
    (40.9, -61.8),
    (45.3, -57.0),
    (49.2, -50.6),
    (51.8, -44.3),
    (56.4, -24.8),
    (60.4, -24.0),
    (53.1, 6.9),
    (40.0, 24.2),
    (37.1, 37.5),
    (19.3, 117.0),
    (21.9, 117.7),
    (24.6, 136.2),
    (25.1, 139.7),
    (26.4, 149.4),
];

/// Where the model hands over to the map: the forecourt's edge, the foot of the Monumental Steps,
/// the podium's west wall and the end of the Western Broadwalk at Circular Quay.
const LANDWARD: &[(f64, f64)] = &[
    (21.7, 148.3),
    (-1.0, 143.0),
    (-40.3, 133.6),
    (-84.8, 123.1),
    (-80.7, 106.0),
    (-79.0, 99.4),
    (-74.6, 80.8),
    (-90.6, 72.0),
];

/// The podium, the mapped outline of the building.
const PODIUM: &[(f64, f64)] = &[
    (-74.6, 80.8),
    (-71.7, 68.8),
    (-69.8, 60.9),
    (-68.6, 55.8),
    (-63.2, 32.9),
    (-59.4, 16.5),
    (-58.5, 12.8),
    (-56.2, 3.0),
    (-56.4, 1.6),
    (-56.9, -0.8),
    (-57.4, -3.1),
    (-59.2, -12.8),
    (-56.1, -24.6),
    (-54.4, -31.2),
    (-59.6, -32.3),
    (-57.7, -40.2),
    (-57.5, -41.4),
    (-57.2, -42.4),
    (-55.3, -50.9),
    (-51.1, -52.4),
    (-44.3, -53.7),
    (-38.7, -54.6),
    (-32.1, -55.1),
    (-25.4, -54.9),
    (-19.1, -54.2),
    (-8.9, -51.8),
    (-0.7, -48.9),
    (-0.1, -45.1),
    (1.1, -38.3),
    (1.8, -29.8),
    (-1.7, -29.3),
    (-0.7, -22.2),
    (0.2, -15.3),
    (4.7, -14.0),
    (19.6, -33.7),
    (22.9, -33.3),
    (27.4, -33.1),
    (33.8, -31.7),
    (38.6, -29.8),
    (43.5, -27.5),
    (47.7, -24.9),
    (51.1, -22.5),
    (54.5, -18.7),
    (47.7, 10.0),
    (38.3, 23.2),
    (24.1, 82.8),
    (21.0, 94.4),
    (20.0, 98.1),
    (18.2, 105.4),
    (8.8, 103.2),
    (5.3, 118.1),
    (3.1, 125.8),
    (-36.5, 116.4),
    (-45.4, 114.3),
    (-76.9, 106.9),
    (-80.7, 106.0),
    (-79.0, 99.4),
];

/// The Monumental Steps: head along the podium's south edge, foot on the forecourt.
const STEPS: [(f64, f64); 4] = [(-80.7, 106.0), (3.1, 125.8), (-1.0, 143.0), (-84.8, 123.1)];
/// The stair up the notch between the halls at the north end, from the broadwalk to the deck.
const NOTCH: [(f64, f64); 4] = [(1.8, -29.8), (19.6, -33.7), (4.7, -14.0), (0.2, -15.3)];

/// Broadwalk paving, the seawall's coping and courses, the podium's reconstituted granite.
const PAVING: Block = SMOOTH_STONE;
const COPING: Block = SMOOTH_SANDSTONE;
/// Dark bronze-tinted glass of the mouths and foyers.
const PANE: Block = TINTED_GLASS;
/// Dark bronze framing of the glass walls.
const MULLION: Block = POLISHED_BLACKSTONE;

#[derive(Clone, Copy, PartialEq)]
enum Mouth {
    /// Glazed from the mouth's edge down to the deck, leaning out at the foot.
    Glazed,
    /// Glass set back under the shell, so its ribs show.
    Recessed,
    /// Under the next shell of a nested run.
    Covered,
}

/// One shell: tip and ridge end on its axis (metres above the water), then its two pedestals.
struct Shell {
    tip: [f64; 3],
    back: [f64; 3],
    feet: [(f64, f64); 2],
    mouth: Mouth,
    /// Concert Hall, Joan Sutherland Theatre, Bennelong restaurant.
    hall: usize,
}

const fn shell(
    tip: (f64, f64, f64),
    back: (f64, f64, f64),
    feet: [(f64, f64); 2],
    mouth: Mouth,
    hall: usize,
) -> Shell {
    Shell {
        tip: [tip.0, tip.1, tip.2],
        back: [back.0, back.1, back.2],
        feet,
        mouth,
        hall,
    }
}

/// Halls, numbered as in `Shell::hall`.
const CONCERT_HALL: usize = 0;
const THEATRE: usize = 1;
const RESTAURANT: usize = 2;

const A4: usize = 0;
const A3: usize = 1;
const A2: usize = 2;
const A1: usize = 3;
const B4: usize = 4;
const B3: usize = 5;
const B2: usize = 6;
const B1: usize = 7;
const C2: usize = 8;
const C1: usize = 9;

/// Plan corners from the mapped shell parts; the Concert Hall's A2 peaks 67 m above the harbour,
/// the other heights are read from photographs.
const SHELLS: [Shell; 10] = [
    shell(
        (-27.3, 41.0, -51.9),
        (-28.35, 36.5, -25.0),
        [(-51.9, -34.7), (-4.1, -33.0)],
        Mouth::Glazed,
        CONCERT_HALL,
    ),
    shell(
        (-28.2, 53.0, -27.8),
        (-29.05, 48.0, -4.3),
        [(-55.6, -13.3), (-1.5, -12.5)],
        Mouth::Covered,
        CONCERT_HALL,
    ),
    shell(
        (-28.85, 67.0, -9.9),
        (-30.35, 34.0, 33.35),
        [(-54.3, 8.0), (-4.8, 9.7)],
        Mouth::Covered,
        CONCERT_HALL,
    ),
    shell(
        (-31.8, 43.0, 72.55),
        (-30.55, 33.0, 37.9),
        [(-46.4, 57.4), (-16.1, 58.5)],
        Mouth::Recessed,
        CONCERT_HALL,
    ),
    shell(
        (39.15, 39.0, -27.75),
        (30.95, 34.0, -9.75),
        [(16.2, -22.5), (50.3, -7.1)],
        Mouth::Glazed,
        THEATRE,
    ),
    shell(
        (31.35, 47.0, -10.6),
        (24.25, 47.0, 5.0),
        [(7.0, -7.6), (46.6, 8.0)],
        Mouth::Covered,
        THEATRE,
    ),
    shell(
        (25.5, 58.0, 2.35),
        (11.2, 32.0, 33.85),
        [(2.4, 7.1), (37.1, 22.9)],
        Mouth::Covered,
        THEATRE,
    ),
    shell(
        (-1.25, 37.0, 61.25),
        (9.6, 32.0, 37.4),
        [(-6.8, 46.6), (13.4, 55.7)],
        Mouth::Recessed,
        THEATRE,
    ),
    shell(
        (-51.85, 26.0, 60.1),
        (-55.45, 22.0, 75.35),
        [(-64.55, 68.3), (-44.0, 72.5)],
        Mouth::Glazed,
        RESTAURANT,
    ),
    shell(
        (-61.7, 28.0, 101.65),
        (-55.45, 22.0, 75.35),
        [(-71.0, 80.5), (-44.2, 86.0)],
        Mouth::Recessed,
        RESTAURANT,
    ),
];

/// Each shell's back edge rises to the mouth of the shell behind it, closed by louvre shells.
const NESTED: [(usize, usize); 4] = [(A4, A3), (A3, A2), (B4, B3), (B3, B2)];
/// Shells set back to back, joined by side shells along their back edges.
const BACK_TO_BACK: [(usize, usize); 3] = [(A2, A1), (B2, B1), (C2, C1)];

/// What wins where two parts claim a cell.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Layer {
    /// Half steps smoothing a shell's upper face; only where nothing else stands.
    Trim,
    HallWall,
    Ground,
    Infill,
    Mullion,
    Underside,
    Tiles,
    Pedestal,
}

#[derive(Clone, Copy)]
struct V(f64, f64, f64);

impl V {
    fn of(a: [f64; 3]) -> V {
        V(a[0], a[1], a[2])
    }
    fn plus(self, o: V) -> V {
        V(self.0 + o.0, self.1 + o.1, self.2 + o.2)
    }
    fn minus(self, o: V) -> V {
        V(self.0 - o.0, self.1 - o.1, self.2 - o.2)
    }
    fn scale(self, k: f64) -> V {
        V(self.0 * k, self.1 * k, self.2 * k)
    }
    fn dot(self, o: V) -> f64 {
        self.0 * o.0 + self.1 * o.1 + self.2 * o.2
    }
    fn cross(self, o: V) -> V {
        V(
            self.1 * o.2 - self.2 * o.1,
            self.2 * o.0 - self.0 * o.2,
            self.0 * o.1 - self.1 * o.0,
        )
    }
    fn norm(self) -> f64 {
        self.dot(self).sqrt()
    }
    fn unit(self) -> V {
        self.scale(1.0 / self.norm())
    }
}

/// One half of a shell on its sphere.
struct Half {
    foot: V,
    tip: V,
    back: V,
    centre: V,
    /// Unit direction from the centre to the foot.
    p: V,
    /// Planes through the centre bounding the half: the mouth rib and the back rib.
    mouth_n: V,
    back_n: V,
    /// Horizontal normal of the ridge plane, toward the foot.
    ridge_n: V,
    /// Tangents at the foot toward the tip and the back, and the angle between them.
    to_tip: V,
    fan: f64,
    middle: V,
}

impl Half {
    fn new(foot: V, tip: V, back: V) -> Half {
        let centre = sphere_centre(foot, tip, back);
        let dir = |q: V| q.minus(centre).unit();
        let (p, t, b) = (dir(foot), dir(tip), dir(back));
        let toward = |n: V, q: V| if n.dot(q) < 0.0 { n.scale(-1.0) } else { n };
        let axis = V(back.0 - tip.0, 0.0, back.2 - tip.2);
        let ridge_n = toward(V(-axis.2, 0.0, axis.0).unit(), foot.minus(tip));
        let tangent = |q: V| q.minus(p.scale(p.dot(q))).unit();
        let (to_tip, to_back) = (tangent(t), tangent(b));
        Half {
            foot,
            tip,
            back,
            centre,
            p,
            mouth_n: toward(p.cross(t), b),
            back_n: toward(p.cross(b), t),
            ridge_n,
            to_tip,
            fan: to_tip.dot(to_back).clamp(-1.0, 1.0).acos(),
            middle: p.plus(t).plus(b).unit(),
        }
    }

    /// Great-circle arc from `a` to `b` on this half's sphere.
    fn arc(&self, a: V, b: V, s: f64) -> V {
        let (u, w) = (a.minus(self.centre), b.minus(self.centre));
        let angle = (u.dot(w) / (u.norm() * w.norm())).clamp(-1.0, 1.0).acos();
        if angle < 1e-9 {
            return a;
        }
        let k = 1.0 / angle.sin();
        self.centre
            .plus(u.scale(((1.0 - s) * angle).sin() * k))
            .plus(w.scale((s * angle).sin() * k))
    }

    fn mouth(&self, s: f64) -> V {
        self.arc(self.foot, self.tip, s)
    }

    fn back_edge(&self, s: f64) -> V {
        self.arc(self.foot, self.back, s)
    }

    /// A point on the sphere, moved in to the middle of the shell's thickness.
    fn inset(&self, q: V) -> V {
        self.centre
            .plus(q.minus(self.centre).scale((RADIUS - 0.9) / RADIUS))
    }

    /// Unit vector along the plan axis, out of the mouth.
    fn forward(&self) -> V {
        V(self.tip.0 - self.back.0, 0.0, self.tip.2 - self.back.2).unit()
    }

    fn bounds(&self) -> ([i32; 3], [i32; 3]) {
        let mut lo = [f64::MAX; 3];
        let mut hi = [f64::MIN; 3];
        let mut grow = |q: V| {
            for (i, c) in [q.0, q.1, q.2].into_iter().enumerate() {
                lo[i] = lo[i].min(c);
                hi[i] = hi[i].max(c);
            }
        };
        for i in 0..=12 {
            for j in 0..=12 - i {
                let (u, w) = (i as f64 / 12.0, j as f64 / 12.0);
                let q = self
                    .foot
                    .plus(self.tip.minus(self.foot).scale(u))
                    .plus(self.back.minus(self.foot).scale(w))
                    .minus(self.centre);
                grow(self.centre.plus(q.unit().scale(RADIUS)));
            }
        }
        for i in 0..=40 {
            let s = i as f64 / 40.0;
            grow(self.mouth(s));
            grow(self.back_edge(s));
        }
        (
            lo.map(|c| c.floor() as i32 - 2),
            hi.map(|c| c.ceil() as i32 + 2),
        )
    }
}

/// Centre of the radius-75.2 sphere through three points, the one below them.
fn sphere_centre(a: V, b: V, c: V) -> V {
    let (u, w) = (b.minus(a), c.minus(a));
    let n = u.cross(w);
    let nn = n.dot(n);
    let circ = a.plus(
        n.cross(u)
            .scale(w.dot(w))
            .plus(w.cross(n).scale(u.dot(u)))
            .scale(0.5 / nn),
    );
    let h = (RADIUS * RADIUS - circ.minus(a).dot(circ.minus(a)))
        .max(0.0)
        .sqrt();
    let n = n.unit();
    let (c1, c2) = (circ.plus(n.scale(h)), circ.minus(n.scale(h)));
    if c1.1 < c2.1 {
        c1
    } else {
        c2
    }
}

fn split(s: &Shell) -> [Half; 2] {
    let (tip, back) = (V::of(s.tip), V::of(s.back));
    let foot = |(x, z): (f64, f64)| V(x, f64::from(DECK + 1), z);
    [
        Half::new(foot(s.feet[0]), tip, back),
        Half::new(foot(s.feet[1]), tip, back),
    ]
}

#[derive(Default)]
struct Model {
    cells: BTreeMap<(i32, i32, i32), (Layer, Part)>,
    /// Lowest roof cell over each column, per hall, for the walls under its edge.
    roofs: [HashMap<(i32, i32), i32>; 3],
}

impl Model {
    fn put(&mut self, x: i32, y: i32, z: i32, layer: Layer, part: Part) {
        let cell = self.cells.entry((x, y, z)).or_insert((layer, part));
        if layer >= cell.0 {
            *cell = (layer, part);
        }
    }

    fn block(&mut self, x: i32, y: i32, z: i32, block: Block) {
        self.put(x, y, z, Layer::Ground, Part::Block(block));
    }

    fn roof(&mut self, hall: usize, x: i32, y: i32, z: i32) {
        let low = self.roofs[hall].entry((x, z)).or_insert(y);
        *low = (*low).min(y);
    }
}

pub fn build() -> PalettizedSchematic {
    finish(model())
}

fn model() -> Model {
    let mut m = Model::default();
    ground(&mut m);
    let halves: Vec<[Half; 2]> = SHELLS.iter().map(split).collect();
    for (shell, pair) in SHELLS.iter().zip(&halves) {
        // Keep the walls under a mouth behind its glass.
        let clear = match shell.mouth {
            Mouth::Recessed => 5.0,
            Mouth::Glazed => 2.0,
            Mouth::Covered => 0.0,
        };
        for half in pair {
            tiles(&mut m, half, shell.hall, clear);
        }
    }
    for &(front, back) in &NESTED {
        for (a, b) in halves[front].iter().zip(&halves[back]) {
            infill(
                &mut m,
                SHELLS[front].hall,
                |s| a.inset(a.back_edge(1.0 - s)),
                |s| b.inset(b.mouth(1.0 - s)),
            );
        }
    }
    for &(a, b) in &BACK_TO_BACK {
        for (ha, hb) in halves[a].iter().zip(&halves[b]) {
            infill(
                &mut m,
                SHELLS[a].hall,
                |s| ha.inset(ha.back_edge(s)),
                |s| hb.inset(hb.back_edge(s)),
            );
        }
    }
    for (shell, pair) in SHELLS.iter().zip(&halves) {
        for half in pair {
            glazing(&mut m, half, shell.mouth);
        }
    }
    hall_walls(&mut m);
    m
}

/// Even-odd point in polygon.
fn inside(poly: &[(f64, f64)], x: f64, z: f64) -> bool {
    let mut odd = false;
    let mut prev = poly[poly.len() - 1];
    for &(x1, z1) in poly {
        let (x2, z2) = prev;
        if (z1 > z) != (z2 > z) && x < x1 + (z - z1) * (x2 - x1) / (z2 - z1) {
            odd = !odd;
        }
        prev = (x1, z1);
    }
    odd
}

/// Distance from a point to an open polyline.
fn to_line(line: &[(f64, f64)], x: f64, z: f64) -> f64 {
    line.windows(2)
        .map(|w| {
            let ((ax, az), (bx, bz)) = (w[0], w[1]);
            let (dx, dz) = (bx - ax, bz - az);
            let t = (((x - ax) * dx + (z - az) * dz) / (dx * dx + dz * dz)).clamp(0.0, 1.0);
            (x - ax - t * dx).hypot(z - az - t * dz)
        })
        .fold(f64::MAX, f64::min)
}

/// Fraction of the way from the edge `a`-`b` toward the opposite point `c`.
fn across(a: (f64, f64), b: (f64, f64), c: (f64, f64), x: f64, z: f64) -> f64 {
    let (dx, dz) = (b.0 - a.0, b.1 - a.1);
    let n = (-dz, dx);
    let d = |p: (f64, f64)| (p.0 - a.0) * n.0 + (p.1 - a.1) * n.1;
    d((x, z)) / d(c)
}

/// Broadwalk height in half metres above the water: 3 m round the point, ramping down to the
/// generated quays at Circular Quay (west) and the forecourt (south-east).
fn broadwalk_half_metres(x: f64, z: f64) -> i32 {
    let t = if x < -40.0 {
        (z - 48.0) / 24.0
    } else {
        (z - 98.0) / 42.0
    };
    (6.0 - 4.0 * t.clamp(0.0, 1.0)).round() as i32
}

/// Level of the Monumental Steps' tread `t` of the way up from the forecourt: three flights of
/// four risers with two landings.
fn step_level(t: f64) -> i32 {
    const FLIGHTS: [(f64, f64, i32); 3] = [(0.0, 0.28, 0), (0.36, 0.64, 4), (0.72, 1.0, 8)];
    let t = t.clamp(0.0, 1.0);
    let rise = DECK / 3;
    for (i, &(a, b, base)) in FLIGHTS.iter().enumerate() {
        if t < a {
            return FLIGHTS[i - 1].2 + rise;
        }
        if t <= b {
            return base
                + ((t - a) / (b - a) * f64::from(rise))
                    .floor()
                    .min(f64::from(rise - 1)) as i32
                + 1;
        }
    }
    DECK
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// Broadwalk round the point; `true` on the seawall.
    Walk(bool),
    Podium,
    /// A stair climbing toward the direction.
    Stair(Dir),
}

#[derive(Clone, Copy)]
struct Column {
    kind: Kind,
    /// Highest full layer.
    top: i32,
    /// A bottom slab on top of it.
    half: bool,
}

/// Broadwalk, seawall, podium, the Monumental Steps and the north stair.
fn ground(m: &mut Model) {
    let mut cols: HashMap<(i32, i32), Column> = HashMap::new();
    let land: Vec<(f64, f64)> = SHORE.iter().chain(LANDWARD).copied().collect();
    let [head, head_e, _, foot] = STEPS;
    let [notch_a, notch_b, notch_c, _] = NOTCH;
    for x in MIN_X..MAX_X {
        for z in MIN_Z..MAX_Z {
            let (cx, cz) = (f64::from(x) + 0.5, f64::from(z) + 0.5);
            let on_land = inside(&land, cx, cz);
            let shore = to_line(SHORE, cx, cz);
            // The seawall straddles the mapped shore, 2 m out, so no generated beach shows past
            // it (the generated water starts up to 2 m outside the mapped line).
            let seawall = shore < if on_land { 1.6 } else { 2.0 };
            if !on_land && !seawall {
                continue;
            }
            let col = if !seawall && inside(&STEPS, cx, cz) {
                let t = 1.0 - across(head, head_e, foot, cx, cz);
                Column {
                    kind: Kind::Stair(Dir::N),
                    top: step_level(t),
                    half: false,
                }
            } else if !seawall && inside(&NOTCH, cx, cz) {
                let t = across(notch_a, notch_b, notch_c, cx, cz).clamp(0.0, 1.0);
                let rise = f64::from(DECK - BROADWALK);
                let top = BROADWALK + (t * rise).round() as i32;
                Column {
                    kind: Kind::Stair(Dir::S),
                    top,
                    half: false,
                }
            } else if !seawall && inside(PODIUM, cx, cz) {
                Column {
                    kind: Kind::Podium,
                    top: DECK,
                    half: false,
                }
            } else {
                let h = broadwalk_half_metres(cx, cz);
                Column {
                    kind: Kind::Walk(seawall),
                    top: h / 2 - 1,
                    half: h % 2 == 1,
                }
            };
            cols.insert((x, z), col);
        }
    }
    let surface = |c: &Column| c.top + i32::from(c.half);
    let mut keys: Vec<(i32, i32)> = cols.keys().copied().collect();
    keys.sort_unstable();
    for &(x, z) in &keys {
        let col = cols[&(x, z)];
        let around: Vec<((i32, i32), Option<Column>)> = Dir::ALL
            .iter()
            .map(|d| {
                let (dx, dz) = d.step();
                ((dx, dz), cols.get(&(x + dx, z + dz)).copied())
            })
            .collect();
        match col.kind {
            Kind::Walk(on_wall) => walk(m, x, z, col, on_wall, &around),
            Kind::Stair(dir) => {
                let (dx, dz) = dir.back().step();
                // The forecourt beyond the foot is the generated ground, layer 0.
                let lower = Some(cols.get(&(x + dx, z + dz)).map_or(0, surface));
                // Fill to the ground; pale granite treads, a polished nosing where the next tread is a
                // step down.
                for y in 0..col.top {
                    m.block(x, y, z, SMOOTH_SANDSTONE);
                }
                let tread = if lower == Some(col.top - 1) {
                    Part::Stair(POLISHED_GRANITE_STAIRS, dir, false)
                } else {
                    Part::Block(WHITE_TERRACOTTA)
                };
                m.put(x, col.top, z, Layer::Ground, tread);
                // Cheek walls where the flight meets lower ground at its sides.
                let side = around.iter().any(|&((dx, dz), n)| {
                    (dx, dz) != dir.step()
                        && (dx, dz) != dir.back().step()
                        && n.is_none_or(|n| surface(&n) < col.top - 1)
                });
                if side {
                    m.block(x, col.top, z, SMOOTH_SANDSTONE);
                    m.put(
                        x,
                        col.top + 1,
                        z,
                        Layer::Ground,
                        Part::Slab(POLISHED_GRANITE_SLAB, false),
                    );
                }
            }
            Kind::Podium => podium(m, x, z, &around, &cols),
        }
    }
    lamps(m, &cols);
}

/// One broadwalk column: paving over fill, or the seawall from the harbour bed with its rail.
fn walk(
    m: &mut Model,
    x: i32,
    z: i32,
    col: Column,
    on_wall: bool,
    around: &[((i32, i32), Option<Column>)],
) {
    let from = if on_wall { FOOT } else { 0 };
    for y in from..=col.top {
        let block = if !on_wall {
            if y == col.top {
                PAVING
            } else {
                STONE
            }
        } else if y == col.top && !col.half {
            COPING
        } else if y <= 0 {
            // Weathered courses at and under the waterline.
            SANDSTONE
        } else if (y + (x + z).div_euclid(3)).rem_euclid(2) == 0 {
            CUT_SANDSTONE
        } else {
            SMOOTH_SANDSTONE
        };
        m.block(x, y, z, block);
    }
    if col.half {
        let slab = if on_wall {
            CUT_SANDSTONE_SLAB
        } else {
            SMOOTH_STONE_SLAB
        };
        m.put(x, col.top + 1, z, Layer::Ground, Part::Slab(slab, false));
    }
    // An iron rail along the harbour edge.
    if on_wall && around.iter().any(|(_, n)| n.is_none()) {
        let y = col.top + 1 + i32::from(col.half);
        m.put(x, y, z, Layer::Ground, Part::Joined(IRON_BARS));
    }
}

/// Lamp posts along the broadwalk, a little in from the rail.
fn lamps(m: &mut Model, cols: &HashMap<(i32, i32), Column>) {
    const EVERY: f64 = 16.0;
    const IN: f64 = 2.6;
    let mut next = EVERY / 2.0;
    let mut run = 0.0;
    for w in SHORE.windows(2) {
        let ((ax, az), (bx, bz)) = (w[0], w[1]);
        let len = (bx - ax).hypot(bz - az);
        let (ux, uz) = ((bx - ax) / len, (bz - az) / len);
        while next <= run + len {
            let s = next - run;
            let (px, pz) = (ax + ux * s - uz * IN, az + uz * s + ux * IN);
            let (x, z) = (px.floor() as i32, pz.floor() as i32);
            if let Some(col) = cols.get(&(x, z)).filter(|c| c.kind == Kind::Walk(false)) {
                let base = col.top + 1 + i32::from(col.half);
                for y in base..base + 3 {
                    m.put(x, y, z, Layer::Ground, Part::Joined(BLACKSTONE_WALL));
                }
                m.block(x, base + 3, z, LANTERN);
            }
            next += EVERY;
        }
        run += len;
    }
}

/// A podium column: the deck, and on the edge the granite wall with its foyer glass recessed
/// under an overhang along the broadwalk, a cornice and a low parapet.
fn podium(
    m: &mut Model,
    x: i32,
    z: i32,
    around: &[((i32, i32), Option<Column>)],
    cols: &HashMap<(i32, i32), Column>,
) {
    // Pink granite paving, ruled every 8 m.
    let ruled = x.rem_euclid(8) == 0 || z.rem_euclid(8) == 0;
    m.block(
        x,
        DECK,
        z,
        if ruled {
            CUT_SANDSTONE
        } else {
            WHITE_TERRACOTTA
        },
    );
    let outside: Vec<((i32, i32), i32, bool)> = around
        .iter()
        .filter_map(|&(d, n)| match n {
            Some(Column {
                kind: Kind::Podium, ..
            }) => None,
            Some(c) => Some((
                d,
                c.top + i32::from(c.half),
                matches!(c.kind, Kind::Walk(_)),
            )),
            None => Some((d, 0, true)),
        })
        .collect();
    if outside.is_empty() {
        return;
    }
    let low = outside.iter().map(|o| o.1).min().unwrap_or(0);
    // The foyer band: 3 m of glass behind piers every 8 m, along the broadwalk only.
    let walk_side = outside.iter().find(|o| o.2).map(|o| o.0);
    let band = walk_side.map(|(dx, _)| {
        let along = if dx != 0 { z } else { x };
        (low + 1..=low + 3, along)
    });
    for y in 0..DECK {
        if let Some((rows, along)) = &band {
            if rows.contains(&y) && along.rem_euclid(8) != 0 {
                // Recessed: glass one cell in, the face left open.
                let (dx, dz) = walk_side.unwrap_or((0, 0));
                let (ix, iz) = (x - dx, z - dz);
                if matches!(cols.get(&(ix, iz)), Some(c) if c.kind == Kind::Podium) {
                    // The foyer floor behind the glass.
                    for fy in 0..=low {
                        m.block(ix, fy, iz, SMOOTH_SANDSTONE);
                    }
                    let mullion = along.rem_euclid(4) == 0 || y == low + 3;
                    m.block(ix, y, iz, if mullion { MULLION } else { PANE });
                }
                continue;
            }
        }
        let block = if y >= DECK - 1 {
            CUT_SANDSTONE
        } else if (y - low).rem_euclid(3) == 0 && y > low {
            // Joints between the 3 m panels.
            CUT_SANDSTONE
        } else {
            SMOOTH_SANDSTONE
        };
        m.block(x, y, z, block);
    }
    m.block(x, DECK, z, CUT_SANDSTONE);
    // No parapet where the stairs arrive.
    if outside.iter().all(|o| o.2) {
        m.put(
            x,
            DECK + 1,
            z,
            Layer::Ground,
            Part::Slab(POLISHED_GRANITE_SLAB, false),
        );
    }
    // A cornice stair hung off the deck edge over the broadwalk.
    for &((dx, dz), level, walk) in &outside {
        if walk && level < DECK - 3 {
            let dir = match (dx, dz) {
                (1, _) => Dir::W,
                (-1, _) => Dir::E,
                (_, 1) => Dir::N,
                _ => Dir::S,
            };
            m.put(
                x + dx,
                DECK,
                z + dz,
                Layer::Ground,
                Part::Stair(POLISHED_GRANITE_STAIRS, dir, true),
            );
        }
    }
}

/// Cell centre as a point.
fn centre(x: i32, y: i32, z: i32) -> V {
    V(f64::from(x) + 0.5, f64::from(y) + 0.5, f64::from(z) + 0.5)
}

/// A half shell of tiles, one spherical triangle between its pedestal, tip and ridge end.
fn tiles(m: &mut Model, h: &Half, hall: usize, clear: f64) {
    const THICK: f64 = 1.8;
    const RIB_EVERY: f64 = 10.0;
    let (lo, hi) = h.bounds();
    let within = |q: V| {
        let u = q.minus(h.centre).unit();
        u.dot(h.mouth_n) >= 0.0
            && u.dot(h.back_n) >= 0.0
            && u.dot(h.middle) >= 0.5
            && q.minus(h.tip).dot(h.ridge_n) >= -0.6
    };
    let mut shell: Vec<((i32, i32, i32), V)> = Vec::new();
    for x in lo[0]..=hi[0] {
        for y in lo[1].max(DECK + 1)..=hi[1] {
            for z in lo[2]..=hi[2] {
                let q = centre(x, y, z);
                let r = q.minus(h.centre).norm();
                if (RADIUS - THICK..=RADIUS).contains(&r) && within(q) {
                    shell.push(((x, y, z), q));
                }
            }
        }
    }
    let cells: HashSet<(i32, i32, i32)> = shell.iter().map(|c| c.0).collect();
    let reach = shell
        .iter()
        .map(|(_, q)| {
            RADIUS
                * q.minus(h.centre)
                    .unit()
                    .dot(h.p)
                    .clamp(-1.0, 1.0)
                    .acos()
                    .sin()
        })
        .fold(0.0, f64::max);
    let ribs = ((h.fan * reach / RIB_EVERY).round() as i32).max(3);
    let step = h.fan / f64::from(ribs);
    for &((x, y, z), q) in &shell {
        let r = q.minus(h.centre).norm();
        let u = q.minus(h.centre).unit();
        // Angle round the pedestal from the mouth rib, and arc length up from the pedestal.
        let along = u.minus(h.p.scale(h.p.dot(u))).unit();
        let phi = along.dot(h.to_tip).clamp(-1.0, 1.0).acos();
        let theta = u.dot(h.p).clamp(-1.0, 1.0).acos();
        let width = RADIUS * theta.sin();
        let arc = RADIUS * theta;
        let nearest = (phi / step).round();
        let off_rib = (phi - nearest * step).abs() * width;
        let to_mouth = phi * width;
        let to_back = (h.fan - phi) * width;
        // Faces the outside if a free neighbour lies farther from the centre.
        let (mut outward, mut inward) = (false, false);
        for (dx, dy, dz) in [
            (1, 0, 0),
            (-1, 0, 0),
            (0, 1, 0),
            (0, -1, 0),
            (0, 0, 1),
            (0, 0, -1),
        ] {
            let n = (x + dx, y + dy, z + dz);
            if cells.contains(&n) {
                continue;
            }
            if centre(n.0, n.1, n.2).minus(h.centre).norm() > r {
                outward = true;
            } else {
                inward = true;
            }
        }
        let edge = q.minus(h.tip).dot(h.ridge_n) < 0.9 || to_mouth < 0.8 || to_back < 0.8;
        let (layer, block) = if inward && !outward {
            // The ribbed concrete underside, cream.
            let rib = off_rib < 0.9 || to_mouth < 1.2 || to_back < 1.2;
            (
                Layer::Underside,
                if rib { SMOOTH_QUARTZ } else { QUARTZ_BLOCK },
            )
        } else if edge {
            // The edge tiles drawing each shell's outline and ridge.
            (Layer::Tiles, POLISHED_DIORITE)
        } else if arc < 3.5 {
            // Matte cream round the pedestal.
            (Layer::Tiles, SMOOTH_QUARTZ)
        } else if off_rib < 0.5 {
            // The joint between two tile lids, radiating from the pedestal.
            (Layer::Tiles, WHITE_CONCRETE)
        } else {
            // Glossy white lids, crossed by chevrons of matte tiles every 3 m.
            let across = (phi - nearest * step).abs() * width;
            let chevron = (arc + 1.2 * across).rem_euclid(3.0) < 0.9;
            (Layer::Tiles, if chevron { CALCITE } else { QUARTZ_BLOCK })
        };
        m.put(x, y, z, layer, Part::Block(block));
        if to_mouth >= clear {
            m.roof(hall, x, y, z);
        }
        // A half step where the sphere rises well into the cell above.
        if outward && !cells.contains(&(x, y + 1, z)) {
            let (dx, dz) = (q.0 - h.centre.0, q.2 - h.centre.2);
            let rr = RADIUS * RADIUS - dx * dx - dz * dz;
            let above = centre(x, y + 1, z).minus(V(0.0, 0.25, 0.0));
            if rr > 0.0 && h.centre.1 + rr.sqrt() - f64::from(y + 1) >= 0.3 && within(above) {
                // Slabs, not stairs: stair scales read jagged on a curved shell.
                let part = Part::Slab(SMOOTH_QUARTZ_SLAB, false);
                if !m.cells.contains_key(&(x, y + 1, z)) {
                    m.put(x, y + 1, z, Layer::Trim, part);
                }
            }
        }
    }
    // The pedestal the ribs spring from.
    let (fx, fz) = (h.foot.0.floor() as i32, h.foot.2.floor() as i32);
    for (dx, dz) in [(-1, -1), (-1, 0), (0, -1), (0, 0)] {
        m.put(
            fx + dx,
            DECK + 1,
            fz + dz,
            Layer::Pedestal,
            Part::Block(SMOOTH_QUARTZ),
        );
    }
}

/// Fill between two edges: tiled where it lies shallow, louvre glass where it stands steep.
fn infill(m: &mut Model, hall: usize, a: impl Fn(f64) -> V, b: impl Fn(f64) -> V) {
    const N: usize = 80;
    for i in 0..=N {
        let s = i as f64 / N as f64;
        let (p, q) = (a(s), b(s));
        let along =
            a(((i + 1).min(N)) as f64 / N as f64).minus(a(i.saturating_sub(1) as f64 / N as f64));
        let n = along.cross(q.minus(p));
        let steep = n.norm() > 1e-9 && n.1.abs() / n.norm() < 0.5;
        let block = if steep { PANE } else { CALCITE };
        for (x, y, z) in line(p, q) {
            m.put(x, y, z, Layer::Infill, Part::Block(block));
            m.roof(hall, x, y, z);
        }
    }
}

/// Dark glass in the mouths: hung to the deck in front, set back under the south shells.
fn glazing(m: &mut Model, h: &Half, mouth: Mouth) {
    const N: usize = 120;
    if mouth == Mouth::Covered {
        return;
    }
    let fwd = h.forward();
    let foot_y = f64::from(DECK + 1) + 0.5;
    let pane = |s: f64| {
        let top = h.inset(h.mouth(s));
        let foot = V(top.0, foot_y, top.2);
        if mouth == Mouth::Glazed {
            // Leaning out at the foot, but not past the podium's edge.
            let mut lean = 0.12 * (top.1 - foot_y);
            while lean > 0.0 && !inside(PODIUM, foot.0 + fwd.0 * lean, foot.2 + fwd.2 * lean) {
                lean -= 0.25;
            }
            (top, foot.plus(fwd.scale(lean.max(0.0))))
        } else {
            let back = fwd.scale(-4.0);
            (top.plus(back).minus(V(0.0, 1.0, 0.0)), foot.plus(back))
        }
    };
    // Where a shell's edge overhangs the podium, the glass stops at the podium's edge.
    let over_deck =
        |&(x, _, z): &(i32, i32, i32)| inside(PODIUM, f64::from(x) + 0.5, f64::from(z) + 0.5);
    for i in 0..=N {
        let (from, to) = pane(i as f64 / N as f64);
        for (x, y, z) in line(from, to).filter(over_deck) {
            m.put(x, y, z, Layer::Infill, Part::Block(PANE));
        }
    }
    // Mullions every 5 m across the hung walls.
    if mouth == Mouth::Glazed {
        let span = h.foot.minus(h.tip).norm();
        for k in 1..(span / 5.0).ceil() as i32 {
            let (from, to) = pane(f64::from(k) * 5.0 / span);
            for (x, y, z) in line(from, to).filter(over_deck) {
                m.put(x, y, z, Layer::Mullion, Part::Block(MULLION));
            }
        }
    }
}

/// Cells along a segment, above the deck.
fn line(from: V, to: V) -> impl Iterator<Item = (i32, i32, i32)> {
    let steps = ((to.minus(from).norm() * 2.5) as usize).max(2);
    (0..=steps).filter_map(move |j| {
        let q = from.plus(to.minus(from).scale(j as f64 / steps as f64));
        let (x, y, z) = (q.0.floor() as i32, q.1.floor() as i32, q.2.floor() as i32);
        (y > DECK).then_some((x, y, z))
    })
}

/// Dark glass under the edge of each hall's roof, and a timber auditorium well inside it.
fn hall_walls(m: &mut Model) {
    const FOYER: usize = 9;
    for (hall, roof) in std::mem::take(&mut m.roofs).into_iter().enumerate() {
        let edge = |cells: &HashMap<(i32, i32), i32>, x: i32, z: i32| {
            [(1, 0), (-1, 0), (0, 1), (0, -1)]
                .iter()
                .any(|(dx, dz)| !cells.contains_key(&(x + dx, z + dz)))
        };
        for (&(x, z), &low) in &roof {
            if edge(&roof, x, z) {
                for y in DECK + 1..low.min(DECK + 46) {
                    m.put(x, y, z, Layer::HallWall, Part::Block(PANE));
                }
            }
        }
        if hall == RESTAURANT {
            continue;
        }
        let mut core = roof;
        for _ in 0..FOYER {
            let rim: Vec<(i32, i32)> = core
                .keys()
                .filter(|&&(x, z)| edge(&core, x, z))
                .copied()
                .collect();
            for cell in rim {
                core.remove(&cell);
            }
        }
        let top = |low: i32| (low - 4).min(DECK + 22);
        for (&(x, z), &low) in &core {
            // Down to the lowest neighbouring ceiling, so the stepped ceiling stays closed.
            let from = if edge(&core, x, z) {
                DECK + 1
            } else {
                [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .iter()
                    .filter_map(|(dx, dz)| core.get(&(x + dx, z + dz)))
                    .map(|&l| top(l))
                    .fold(top(low), i32::min)
            };
            let top = top(low);
            for y in from..=top {
                m.put(x, y, z, Layer::HallWall, Part::Block(SPRUCE_PLANKS));
            }
        }
    }
}

fn finish(m: Model) -> PalettizedSchematic {
    let mut grid = Grid::default();
    for ((x, y, z), (_, part)) in m.cells {
        grid.set(x + ORIGIN_X, y + GROUND, z + ORIGIN_Z, part);
    }
    finish_grid(&grid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shell_fits_one_sphere() {
        for shell in &SHELLS {
            for half in split(shell) {
                for corner in [half.foot, half.tip, half.back] {
                    let r = corner.minus(half.centre).norm();
                    assert!((r - RADIUS).abs() < 1e-6, "corner {r} m from the centre");
                }
            }
        }
    }

    #[test]
    fn the_concert_hall_peaks_at_67_metres_above_the_sea() {
        let model = build();
        let top = model.voxels.iter().map(|v| v.1).max().unwrap();
        assert_eq!(i32::from(top) + 1 - GROUND, 67);
        // Only the tip of A2 reaches the top layer.
        for v in model.voxels.iter().filter(|v| v.1 == top) {
            let x = f64::from(i32::from(v.0) - ORIGIN_X) + 0.5;
            let z = f64::from(i32::from(v.2) - ORIGIN_Z) + 0.5;
            let off = (x - SHELLS[A2].tip[0]).hypot(z - SHELLS[A2].tip[2]);
            assert!(off < 6.0, "top cell {off} m from A2's tip");
        }
    }

    #[test]
    fn glass_and_infill_stand_on_the_deck() {
        let m = model();
        let stray: Vec<_> = m
            .cells
            .iter()
            .filter(|&(_, &(layer, _))| matches!(layer, Layer::Infill | Layer::Mullion))
            .filter(|&(&(x, y, z), _)| {
                y <= DECK || !inside(PODIUM, f64::from(x) + 0.5, f64::from(z) + 0.5)
            })
            .map(|(k, _)| *k)
            .collect();
        assert!(
            stray.is_empty(),
            "{} cells off the deck: {:?}",
            stray.len(),
            &stray[..stray.len().min(12)]
        );
    }

    #[test]
    fn the_steps_climb_from_the_forecourt_to_the_deck() {
        assert_eq!(step_level(0.0), 1);
        assert_eq!(step_level(0.32), 4);
        assert_eq!(step_level(0.68), 8);
        assert_eq!(step_level(1.0), DECK);
        let mut last = 0;
        for i in 0..=100 {
            let l = step_level(f64::from(i) / 100.0);
            assert!(l >= last && l - last <= 1, "step {i}: {last} -> {l}");
            last = l;
        }
    }
}
