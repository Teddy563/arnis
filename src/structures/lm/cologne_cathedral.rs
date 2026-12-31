//! Kölner Dom (Cologne Cathedral) (Q4176) at one block per metre, x east, y up, z south.
//!
//! The Gothic cathedral: two west towers (157.38 m) with octagonal open-work spires, crockets and
//! finials; a five-aisled nave and choir under one steep roof (ridge 61.1 m, vault 43.35 m) with
//! two tiers of flying buttresses and pinnacles on every bay; a transept with two gabled fronts;
//! the slender ridge turret over the crossing (109.89 m); and the polygonal east end with its ring
//! of seven chapels. Dimensions: length 144.58 m, width across the transept 86.25 m, west front
//! 61.54 m, towers 157.38 m, nave roof ridge 61.1 m, crossing turret 109.89 m (Wikipedia, Wikidata
//! Q4176, OSM way 4532022 and its building:part ways, which also give the bays, the aisle roofs
//! at 23 m, the buttress piers at 49 m and the tower tiers at 20.3 / 45.8 / 71 m).
//!
//! The body is designed in the cathedral's own frame (u along the nave toward the east end, v
//! across it to the south, h up; the origin is the site point) and turned -1.3 degrees (the OSM
//! outline's axis leans that far north of east) at the end. Everything round (the spires, the
//! turret, the apse, the pinnacle posts) is drawn after the turn straight into the world grid.

use super::kit::*;

/// Point on the ground the model anchor is pinned to: the OSM site point (the u, v origin).
pub const LAT: f64 = 50.94129;
pub const LON: f64 = 6.95811;
/// OSM building:part ways of the cathedral (they carry no wikidata tag).
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 207377041),
    ("way", 207377040),
    ("way", 691952287),
    ("way", 313133612),
    ("way", 691486340),
    ("way", 691247255),
    ("way", 1233649406),
    ("way", 691486339),
    ("way", 207377043),
    ("way", 691247263),
    ("way", 691247257),
    ("way", 691239667),
    ("way", 691226041),
    ("way", 691486338),
    ("way", 691247260),
    ("way", 691239666),
    ("way", 691239654),
    ("way", 691486337),
    ("way", 691226040),
    ("way", 691239658),
    ("way", 691239664),
    ("way", 691239655),
    ("way", 691226037),
    ("way", 691226039),
    ("way", 691239651),
    ("way", 691239657),
    ("way", 691239653),
    ("way", 691239659),
    ("way", 691226036),
    ("way", 691270874),
    ("way", 691239656),
    ("way", 239682230),
    ("way", 691226038),
    ("way", 691486335),
    ("way", 416846358),
    ("way", 416846330),
    ("way", 691247253),
    ("way", 416846360),
    ("way", 691247254),
    ("way", 691486332),
    ("way", 416846335),
    ("way", 691486331),
    ("way", 416846342),
    ("way", 416846333),
    ("way", 416846345),
    ("way", 416846348),
    ("way", 416846385),
    ("way", 416846392),
    ("way", 416846334),
    ("way", 416846355),
    ("way", 416846377),
    ("way", 416846372),
    ("way", 416846366),
    ("way", 416846382),
    ("way", 416846380),
    ("way", 416846374),
    ("way", 416846369),
    ("way", 416846331),
    ("way", 691247252),
    ("way", 691247251),
    ("way", 691486333),
    ("way", 416846388),
    ("way", 416846336),
    ("way", 691486334),
    ("way", 416846351),
    ("way", 207377042),
    ("way", 416846340),
    ("way", 416846363),
    ("way", 691486336),
    ("way", 691247250),
    ("way", 691247247),
    ("way", 222920854),
    ("way", 416846338),
    ("way", 207377045),
    ("way", 416846400),
    ("way", 416846415),
    ("way", 416846395),
    ("way", 416846407),
    ("way", 416846329),
    ("way", 416846337),
    ("way", 206020152),
    ("way", 416846339),
    ("way", 416846332),
];
/// Model XZ that lands on (`LAT`, `LON`).
pub const ANCHOR_X: f64 = 71.0;
pub const ANCHOR_Z: f64 = 42.0;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides (the parts are in `OSM_IDS`).
pub const SUPPRESS_HALF_X: f64 = 4.0;
pub const SUPPRESS_HALF_Z: f64 = 4.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 80;
pub const HEIGHT: i32 = 158;

/// Turn of the nave axis from east toward south (the choir leans a little north of east).
const TURN_DEG: f64 = -1.3;
/// Design-frame offsets that keep every cell non-negative, and the layer of height 0.
const UO: i32 = 76;
const VO: i32 = 50;
const GY: i32 = 1;

// ---- plan (design cells; u east along the nave, v south across it, the nave axis is v = -2) --------

/// Aisle roof layer (the aisle walls end one below, with a cornice course).
const AISLE_ROOF: i32 = 22;
/// Clerestory wall top; the central roof starts above it.
const WALL_TOP: i32 = 45;
/// Central vessel (nave, choir): cells v from -10 to 5; the transept vessel: cells u from -1 to 14.
const VESSEL_V: (i32, i32) = (-10, 5);
const VESSEL_U: (i32, i32) = (-1, 14);
/// Flying-buttress piers of the nave (u centre cell) and the choir.
const NAVE_P: [i32; 4] = [-39, -31, -24, -16];
const CHOIR_P: [i32; 3] = [29, 37, 44];
/// Pilasters of the central vessel walls: nave and choir.
const NAVE_PIL: [i32; 5] = [-39, -31, -24, -16, -8];
const CHOIR_PIL: [i32; 4] = [22, 29, 37, 44];
/// Transept arm piers (centre cell along v), north and south arm.
const ARM_N: [i32; 2] = [-35, -29];
const ARM_S: [i32; 2] = [26, 32];
/// West towers: u range, v range of the north and the south tower; the gap between holds the front.
const TOWER_U: (i32, i32) = (-67, -48);
const TOWER_V: [(i32, i32); 2] = [(-28, -9), (4, 23)];
/// Top layer of the square tower shaft (the octagon stage starts above it).
const TOWER_SHAFT: i32 = 70;
/// Centre of the apse (u, v in metres), where the polygonal east end starts.
const APSE_C: (f64, f64) = (49.0, -2.0);
/// Crossing turret centre (metres).
const TURRET_C: (f64, f64) = (7.0, -2.0);

// ---- materials ---------------------------------------------------------------------------------------

fn hash(a: i32, b: i32, c: i32) -> u32 {
    let mut x = (a.wrapping_mul(73_856_093)
        ^ b.wrapping_mul(19_349_663)
        ^ c.wrapping_mul(83_492_791)) as u32;
    x ^= x >> 13;
    x = x.wrapping_mul(0x5bd1_e995);
    x ^ (x >> 15)
}

/// Weathered dark Drachenfels stone: sooty deepslate bricks, a darker course every 14 m and a few
/// large patches of lighter, restored stone.
fn wall(u: i32, h: i32, v: i32) -> Part {
    if h < 3 {
        return b(COBBLED_DEEPSLATE);
    }
    if hash(u.div_euclid(10), h.div_euclid(12), v.div_euclid(10)).is_multiple_of(9) {
        return b(TUFF);
    }
    if h % 14 == 13 {
        return b(COBBLED_DEEPSLATE);
    }
    b(DEEPSLATE_BRICKS)
}

fn trim() -> Part {
    b(STONE_BRICKS)
}

fn roof() -> Part {
    b(DEEPSLATE_TILES)
}

fn glass() -> Part {
    b(TINTED_GLASS)
}

/// A thin pinnacle post.
fn post_block() -> Part {
    Part::Joined(POLISHED_DEEPSLATE_WALL)
}

// ---- model grid --------------------------------------------------------------------------------------

/// A slender post (pinnacle needle) drawn after the turn so no cell is lost to resampling.
struct Post {
    u: i32,
    v: i32,
    h0: i32,
    h1: i32,
    stubs: Vec<i32>,
}

struct M {
    g: Grid,
    posts: Vec<Post>,
}

impl M {
    fn put(&mut self, u: i32, h: i32, v: i32, p: Part) {
        self.g.set(u + UO, h + GY, v + VO, p);
    }

    fn clear(&mut self, u: i32, h: i32, v: i32) {
        self.g.clear(u + UO, h + GY, v + VO);
    }

    fn solid(&mut self, u: (i32, i32), h: (i32, i32), v: (i32, i32)) {
        for uu in u.0..=u.1 {
            for hh in h.0..=h.1 {
                for vv in v.0..=v.1 {
                    self.put(uu, hh, vv, wall(uu, hh, vv));
                }
            }
        }
    }

    fn fill(&mut self, u: (i32, i32), h: (i32, i32), v: (i32, i32), p: Part) {
        for uu in u.0..=u.1 {
            for hh in h.0..=h.1 {
                for vv in v.0..=v.1 {
                    self.put(uu, hh, vv, p);
                }
            }
        }
    }

    fn post(&mut self, u: i32, v: i32, h0: i32, h1: i32, stubs: &[i32]) {
        self.posts.push(Post {
            u,
            v,
            h0,
            h1,
            stubs: stubs.to_vec(),
        });
    }
}

fn in_lower(u: i32, v: i32) -> bool {
    ((-48..=60).contains(&u) && (-26..=21).contains(&v))
        || ((-9..=22).contains(&u) && (-40..=37).contains(&v))
}

fn in_vessel(u: i32, v: i32) -> bool {
    ((-67..=60).contains(&u) && (VESSEL_V.0..=VESSEL_V.1).contains(&v))
        || ((VESSEL_U.0..=VESSEL_U.1).contains(&u) && (-40..=37).contains(&v))
}

/// Whether a cell of the region `inside` stands within two cells of its outside (the wall band).
fn on_edge(inside: fn(i32, i32) -> bool, u: i32, v: i32) -> bool {
    const NB: [(i32, i32); 12] = [
        (1, 0),
        (-1, 0),
        (0, 1),
        (0, -1),
        (1, 1),
        (1, -1),
        (-1, 1),
        (-1, -1),
        (2, 0),
        (-2, 0),
        (0, 2),
        (0, -2),
    ];
    NB.iter().any(|&(du, dv)| !inside(u + du, v + dv))
}

/// Free runs between pier cells (each pier is three cells wide) inside `lo..=hi`.
fn bays(lo: i32, hi: i32, piers: &[i32]) -> Vec<(i32, i32)> {
    let mut out = Vec::new();
    let mut start = lo;
    for &p in piers {
        if p - 2 - start >= 2 {
            out.push((start, p - 2));
        }
        start = start.max(p + 2);
    }
    if hi - start >= 2 {
        out.push((start, hi));
    }
    out
}

/// Window slots (start, width) in a free run: one five-cell window per eight cells, evenly spread.
fn slots(a: i32, z: i32) -> Vec<(i32, i32)> {
    let len = z - a + 1;
    let n = ((len + 2) / 8).max(1);
    (0..n)
        .map(|k| {
            let w = (len / n - 2).clamp(3, 5).min(len);
            let centre = a + (2 * k + 1) * len / (2 * n);
            (centre - w / 2, w)
        })
        .collect()
}

/// A pointed window; `cell(i, layer)` gives the model cell at face position `i` and wall depth
/// `layer` (0 outside). The outer layers are cut away, the innermost holds the glass; a transom
/// row keeps the tracery. `k` is how fast the arch falls toward its springing.
fn window(
    m: &mut M,
    cell: &dyn Fn(i32, i32) -> (i32, i32),
    width: i32,
    h0: i32,
    h1: i32,
    k: i32,
    thick: i32,
) {
    let transom = h0 + 2 * (h1 - h0) / 3;
    for i in 0..width {
        let dist = (2 * i - (width - 1)).abs();
        let top = h1 - dist * k / 2;
        let mull = width >= 6 && dist <= 1;
        for h in h0..=top {
            if mull && h < h1 - 8 {
                continue;
            }
            for layer in 0..thick {
                let (u, v) = cell(i, layer);
                if layer == thick - 1 {
                    let p = if h == transom && width >= 4 {
                        wall(u, h, v)
                    } else {
                        glass()
                    };
                    m.put(u, h, v, p);
                } else {
                    m.clear(u, h, v);
                }
            }
        }
    }
}

/// Windows in every free bay of a wall run along u (`outer_v` the outside layer, `inward` +1 or -1).
fn windows_u(
    m: &mut M,
    outer_v: i32,
    inward: i32,
    run: (i32, i32),
    piers: &[i32],
    h0: i32,
    h1: i32,
) {
    for (a, z) in bays(run.0, run.1, piers) {
        for (start, w) in slots(a, z) {
            window(
                m,
                &|i, l| (start + i, outer_v + inward * l),
                w,
                h0,
                h1,
                2,
                2,
            );
        }
    }
}

/// Windows in every free bay of a wall run along v (`outer_u` the outside layer).
fn windows_v(
    m: &mut M,
    outer_u: i32,
    inward: i32,
    run: (i32, i32),
    piers: &[i32],
    h0: i32,
    h1: i32,
) {
    for (a, z) in bays(run.0, run.1, piers) {
        for (start, w) in slots(a, z) {
            window(
                m,
                &|i, l| (outer_u + inward * l, start + i),
                w,
                h0,
                h1,
                2,
                2,
            );
        }
    }
}

// ---- pinnacles and piers ----------------------------------------------------------------------------

/// A pinnacle on a 3 x 3 shaft: stone to `shaft`, a trim cap, then a needle post to `top` with crocket stubs.
fn pinnacle(m: &mut M, u: i32, v: i32, h0: i32, shaft: i32, top: i32) {
    m.solid((u - 1, u + 1), (h0, shaft), (v - 1, v + 1));
    m.fill(
        (u - 1, u + 1),
        (shaft + 1, shaft + 1),
        (v - 1, v + 1),
        trim(),
    );
    m.fill((u, u), (shaft + 2, shaft + 2), (v, v), trim());
    m.post(u, v, shaft + 3, top, &[shaft + 5, shaft + 8]);
}

/// Pilaster against the clerestory wall (three wide, two deep) with a small pinnacle.
fn pilaster(m: &mut M, at: &dyn Fn(i32, i32) -> (i32, i32)) {
    for a in -1..=1 {
        for d in 1..=2 {
            let (u, v) = at(a, d);
            for h in AISLE_ROOF..=WALL_TOP + 3 {
                m.put(u, h, v, wall(u, h, v));
            }
            m.put(u, WALL_TOP + 4, v, trim());
        }
    }
    let (pu, pv) = at(0, 1);
    m.post(pu, pv, WALL_TOP + 5, WALL_TOP + 11, &[WALL_TOP + 8]);
}

/// Flying buttress set at one bay: `at(a, d)` maps lateral offset and distance from the vessel wall
/// to the cell. `double` is the nave / choir pair of arches over two aisles; otherwise one arch.
fn buttress(m: &mut M, at: &dyn Fn(i32, i32) -> (i32, i32), double: bool) {
    pilaster(m, at);
    let arch = |m: &mut M, d0: i32, h0: i32, d1: i32, h1: i32| {
        let n = (d1 - d0).abs().max(1);
        let step = if d1 >= d0 { 1 } else { -1 };
        for j in 0..=n {
            let d = d0 + step * j;
            let h = h0 + (h1 - h0) * j / n;
            for a in -1..=1 {
                let (u, v) = at(a, d);
                m.put(u, h, v, wall(u, h, v));
                m.put(u, h - 1, v, wall(u, h - 1, v));
            }
        }
    };
    if double {
        // Outer pier over the aisle wall, inner pier on the division between the aisles.
        for a in -1..=1 {
            for d in (16..=19).chain(7..=9) {
                let (u, v) = at(a, d);
                m.solid((u, u), (0, 36), (v, v));
            }
        }
        let (u, v) = at(0, 18);
        pinnacle(m, u, v, 37, 41, 51);
        let (u, v) = at(0, 8);
        pinnacle(m, u, v, 37, 40, 47);
        arch(m, 15, 32, 10, 36);
        arch(m, 6, 38, 3, 41);
    } else {
        for a in -1..=1 {
            for d in 9..=12 {
                let (u, v) = at(a, d);
                m.solid((u, u), (0, 36), (v, v));
            }
        }
        let (u, v) = at(0, 11);
        pinnacle(m, u, v, 37, 41, 51);
        arch(m, 8, 34, 3, 41);
    }
}

// ---- lower mass, vessels, roofs --------------------------------------------------------------------

/// Aisle block (nave, choir, transept arms): floor, 22 m walls with a cornice, flat lead roof.
fn lower_mass(m: &mut M) {
    for u in -48..=48 {
        for v in -40..=37 {
            if !in_lower(u, v) {
                continue;
            }
            m.put(u, 0, v, b(COBBLED_DEEPSLATE));
            if in_vessel(u, v) {
                continue;
            }
            if on_edge(in_lower, u, v) {
                for h in 1..AISLE_ROOF {
                    m.put(u, h, v, wall(u, h, v));
                }
                m.put(u, AISLE_ROOF, v, trim());
                m.put(u, 3, v, trim());
            } else {
                m.put(u, AISLE_ROOF, v, roof());
            }
        }
    }
}

/// Clerestory walls of the nave, choir and transept vessels up to the eaves, with a corbel course.
fn vessel_walls(m: &mut M) {
    for u in -48..=48 {
        for v in -40..=37 {
            if !in_vessel(u, v) || !on_edge(in_vessel, u, v) {
                continue;
            }
            for h in 1..=WALL_TOP {
                m.put(u, h, v, wall(u, h, v));
            }
            m.put(u, WALL_TOP - 1, v, trim());
            m.put(u, WALL_TOP, v, trim());
        }
    }
}

/// Steep roofs of the nave / choir and transept (two cells up per cell in, 61 m ridge), joined at the crossing.
fn roofs(m: &mut M) {
    let top = |d: i32| WALL_TOP + 2 + 2 * d;
    for u in -67..=48 {
        for v in -40..=37 {
            let mut t = -1;
            if (VESSEL_V.0..=VESSEL_V.1).contains(&v) {
                t = t.max(top((v - VESSEL_V.0).min(VESSEL_V.1 - v)));
            }
            if (VESSEL_U.0..=VESSEL_U.1).contains(&u) {
                t = t.max(top((u - VESSEL_U.0).min(VESSEL_U.1 - u)));
            }
            if t < 0 {
                continue;
            }
            for h in WALL_TOP + 1..=t {
                m.put(u, h, v, roof());
            }
            if t == top(7) {
                m.put(u, t, v, b(COBBLED_DEEPSLATE));
            }
        }
    }
}

// ---- walls: windows and buttresses ------------------------------------------------------------------

fn walls_detail(m: &mut M) {
    // Aisle windows (outer walls) and clerestory windows (vessel walls), nave and choir sides.
    for (outer, inward) in [(-26, 1), (21, -1)] {
        windows_u(m, outer, inward, (-47, -10), &NAVE_P, 5, 18);
        windows_u(m, outer, inward, (23, 48), &CHOIR_P, 5, 18);
    }
    for (outer, inward) in [(VESSEL_V.0, 1), (VESSEL_V.1, -1)] {
        windows_u(m, outer, inward, (-47, -3), &NAVE_PIL, 25, 43);
        windows_u(m, outer, inward, (16, 48), &CHOIR_PIL, 25, 43);
    }
    // Transept arms: outer walls and the vessel's side walls.
    for (arm, piers) in [((-37, -28), ARM_N), ((22, 35), ARM_S)] {
        windows_v(m, -9, 1, arm, &piers, 5, 18);
        windows_v(m, 22, -1, arm, &piers, 5, 18);
        let high = if arm.0 < 0 { (-36, -12) } else { (8, 36) };
        windows_v(m, VESSEL_U.0, 1, high, &piers, 25, 43);
        windows_v(m, VESSEL_U.1, -1, high, &piers, 25, 43);
    }
    // Pilasters and flying buttresses.
    for &p in NAVE_P.iter().chain(CHOIR_P.iter()) {
        buttress(m, &|a, d| (p + a, VESSEL_V.0 - d), true);
        buttress(m, &|a, d| (p + a, VESSEL_V.1 + d), true);
    }
    for &p in NAVE_PIL
        .iter()
        .chain(CHOIR_PIL.iter())
        .filter(|p| !NAVE_P.contains(p) && !CHOIR_P.contains(p))
    {
        pilaster(m, &|a, d| (p + a, VESSEL_V.0 - d));
        pilaster(m, &|a, d| (p + a, VESSEL_V.1 + d));
    }
    for &p in ARM_N.iter().chain(ARM_S.iter()) {
        buttress(m, &|a, d| (VESSEL_U.0 - d, p + a), false);
        buttress(m, &|a, d| (VESSEL_U.1 + d, p + a), false);
    }
}

// ---- transept fronts and west front -----------------------------------------------------------------

/// North (`north`) or south front of the transept: a 3 m wall with the portal and the great window,
/// flanking buttress turrets with pinnacles, the gable above.
fn transept_front(m: &mut M, north: bool) {
    let (v0, v1, inward) = if north { (-40, -38, 1) } else { (35, 37, -1) };
    // Wall across the whole front: low over the aisles, to the eaves over the vessel.
    m.solid((-13, 26), (0, 33), (v0, v1));
    m.solid((VESSEL_U.0 - 2, VESSEL_U.1 + 2), (34, WALL_TOP), (v0, v1));
    m.fill((-13, 26), (34, 34), (v0, v1), trim());
    // Turrets at both corners.
    let cv = if north { v0 + 1 } else { v1 - 1 };
    for (u0, u1) in [(-13, -10), (23, 26)] {
        m.solid((u0, u1), (35, 49), (v0, v1));
        pinnacle(m, (u0 + u1) / 2, cv, 50, 56, 66);
    }
    // Portal, great window and gable window, cut through the wall (and the gable above).
    let outer = if north { v0 } else { v1 };
    let cell = move |s: i32| move |i: i32, l: i32| (s + i, outer + inward * l);
    window(m, &cell(4), 6, 1, 15, 2, 3);
    window(m, &cell(2), 10, 20, 44, 5, 3);
    window(m, &cell(4), 6, 49, 57, 4, 3);
    // Pinnacle on the gable apex.
    pinnacle(m, 6, cv, 62, 64, 74);
}

/// The west front between the towers: gable wall, portal block with its gable, great west window.
fn west_front(m: &mut M) {
    m.fill((-67, -48), (0, 0), (-8, 3), b(COBBLED_DEEPSLATE));
    // Wall plane across the gap up to the eaves (the roof's end face above).
    m.solid((-67, -65), (1, WALL_TOP), (-8, 3));
    // Portal block in front of the wall, with its pointed gable.
    m.solid((-69, -68), (0, 13), (-7, 2));
    for j in 0..5 {
        for h in [14 + 2 * j, 15 + 2 * j] {
            for u in -69..=-68 {
                for v in (-7 + j)..=(2 - j) {
                    m.put(u, h, v, if h % 2 == 0 { trim() } else { wall(u, h, v) });
                }
            }
        }
    }
    m.fill((-69, -68), (24, 24), (-3, -2), trim());
    // Main portal, great window, string course under it.
    window(m, &|i, l| (-69 + l, -5 + i), 6, 1, 13, 2, 4);
    window(m, &|i, l| (-67 + l, -6 + i), 8, 21, 54, 3, 3);
    m.fill((-67, -65), (20, 20), (-8, 3), trim());
}

// ---- west towers --------------------------------------------------------------------------------------

/// A window cut `start` cells along a tower face panel.
fn face_window(
    m: &mut M,
    cell: &dyn Fn(i32, i32) -> (i32, i32),
    start: i32,
    width: i32,
    h0: i32,
    h1: i32,
) {
    window(m, &|i, l| cell(start + i, l), width, h0, h1, 2, 3);
}

fn tower(m: &mut M, vr: (i32, i32)) {
    let (u0, u1) = TOWER_U;
    let (v0, v1) = vr;
    // Floor, 3 m walls, cap plate.
    m.fill((u0, u1), (0, 0), (v0, v1), b(COBBLED_DEEPSLATE));
    for u in u0..=u1 {
        for v in v0..=v1 {
            let edge = u < u0 + 3 || u > u1 - 3 || v < v0 + 3 || v > v1 - 3;
            if edge {
                for h in 1..TOWER_SHAFT - 1 {
                    m.put(u, h, v, wall(u, h, v));
                }
            }
            for h in TOWER_SHAFT - 1..=TOWER_SHAFT {
                m.put(u, h, v, wall(u, h, v));
            }
        }
    }
    // Recessed panels between the corner buttresses, one cell deep; the bands stand proud.
    const BANDS: [i32; 6] = [20, 21, 44, 45, 67, 68];
    let recess = |m: &mut M, u: i32, v: i32| {
        for h in 3..TOWER_SHAFT - 2 {
            if !BANDS.contains(&h) {
                m.clear(u, h, v);
            }
        }
    };
    for v in v0 + 3..=v1 - 3 {
        recess(m, u0, v);
        recess(m, u1, v);
    }
    for u in u0 + 3..=u1 - 3 {
        recess(m, u, v0);
        recess(m, u, v1);
    }
    for h in BANDS {
        for u in u0..=u1 {
            for v in v0..=v1 {
                if u == u0 || u == u1 || v == v0 || v == v1 {
                    m.put(u, h, v, trim());
                }
            }
        }
    }
    // Windows on the four faces (west, east, north, south); the portal on the west face.
    #[allow(clippy::type_complexity)]
    let faces: [Box<dyn Fn(i32, i32) -> (i32, i32)>; 4] = [
        Box::new(move |i, l| (u0 + l, v0 + 3 + i)),
        Box::new(move |i, l| (u1 - l, v0 + 3 + i)),
        Box::new(move |i, l| (u0 + 3 + i, v0 + l)),
        Box::new(move |i, l| (u0 + 3 + i, v1 - l)),
    ];
    for (n, cell) in faces.iter().enumerate() {
        match n {
            0 => face_window(m, cell.as_ref(), 4, 6, 1, 14),
            1 => {}
            _ => {
                face_window(m, cell.as_ref(), 1, 4, 7, 17);
                face_window(m, cell.as_ref(), 9, 4, 7, 17);
            }
        }
        for h in [(24, 42), (48, 65)] {
            face_window(m, cell.as_ref(), 0, 5, h.0, h.1);
            face_window(m, cell.as_ref(), 8, 5, h.0, h.1);
        }
    }
}

// ---- assemble -----------------------------------------------------------------------------------------

fn design() -> M {
    let mut m = M {
        g: Grid::default(),
        posts: Vec::new(),
    };
    lower_mass(&mut m);
    vessel_walls(&mut m);
    roofs(&mut m);
    walls_detail(&mut m);
    transept_front(&mut m, true);
    transept_front(&mut m, false);
    west_front(&mut m);
    for vr in TOWER_V {
        tower(&mut m, vr);
    }
    m
}

// ---- after the turn: round parts ------------------------------------------------------------------------

/// The turned grid with the conversions between metres from the site point and model cells.
struct W {
    g: Grid,
    ax: f64,
    az: f64,
    c: f64,
    s: f64,
}

impl W {
    fn world(&self, u: f64, v: f64) -> (f64, f64) {
        (
            self.ax + self.c * u - self.s * v,
            self.az + self.s * u + self.c * v,
        )
    }

    fn design(&self, x: f64, z: f64) -> (f64, f64) {
        let (dx, dz) = (x - self.ax, z - self.az);
        (self.c * dx + self.s * dz, -self.s * dx + self.c * dz)
    }

    fn put(&mut self, x: i32, h: i32, z: i32, p: Part) {
        self.g.set(x, h + GY, z, p);
    }

    /// A post at the world cell holding the design point (u, v), with crocket stubs at layers `stubs`.
    fn post(&mut self, u: f64, v: f64, h0: i32, h1: i32, stubs: &[i32]) {
        let (x, z) = self.world(u, v);
        let (x, z) = (x.floor() as i32, z.floor() as i32);
        self.needle(x, z, h0, h1, stubs);
    }

    fn needle(&mut self, x: i32, z: i32, h0: i32, h1: i32, stubs: &[i32]) {
        for h in h0..=h1 {
            self.put(x, h, z, post_block());
        }
        for &s in stubs {
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                self.put(x + dx, s, z + dz, trim());
            }
        }
        self.put(x, h1, z, trim());
    }

    fn solid3(&mut self, x: i32, z: i32, h0: i32, h1: i32) {
        for hh in h0..=h1 {
            for dx in -1..=1 {
                for dz in -1..=1 {
                    self.put(x + dx, hh, z + dz, wall(x + dx, hh, z + dz));
                }
            }
        }
    }

    /// A 3 x 3 trim cap.
    fn cap3(&mut self, x: i32, z: i32, h: i32) {
        for dx in -1..=1 {
            for dz in -1..=1 {
                self.put(x + dx, h, z + dz, trim());
            }
        }
    }
}

/// Signed distance to the octagon of apothem `a` (flats facing the compass points) and the position
/// `t` (-1..1) along the face the cell is nearest.
fn octagon(dx: f64, dz: f64, a: f64) -> (f64, f64) {
    let mut best = (f64::MIN, 0.0);
    for k in 0..8 {
        let th = f64::from(k) * std::f64::consts::FRAC_PI_4;
        let d = dx * th.cos() + dz * th.sin();
        if d > best.0 {
            let s = -dx * th.sin() + dz * th.cos();
            best = (d, s / (a * 0.4142));
        }
    }
    (best.0 - a, best.1)
}

/// An octagonal open-work stage: ring of stone with regular pointed openings between corner ribs,
/// bands every `period` layers and sparse crockets on the ribs.
struct Stage {
    h0: i32,
    h1: i32,
    a0: f64,
    a1: f64,
    period: i32,
    /// Half width (fraction of the face) of the openings, and the smallest apothem that has any.
    lw: f64,
    open_a: f64,
    crockets: bool,
}

fn stage(w: &mut W, cx: f64, cz: f64, s: &Stage) {
    for h in s.h0..=s.h1 {
        let a = s.a0 + (s.a1 - s.a0) * f64::from(h - s.h0) / f64::from((s.h1 - s.h0).max(1));
        let th = if a > 6.0 {
            1.5
        } else if a > 3.2 {
            1.3
        } else {
            99.0
        };
        let r = a * 1.1 + 3.0;
        let y = (h - s.h0) % s.period;
        for x in (cx - r).floor() as i32..=(cx + r).ceil() as i32 {
            for z in (cz - r).floor() as i32..=(cz + r).ceil() as i32 {
                let (dx, dz) = (f64::from(x) + 0.5 - cx, f64::from(z) + 0.5 - cz);
                let (sdf, t) = octagon(dx, dz, a);
                if sdf > 0.0 || sdf <= -th {
                    continue;
                }
                let rib = t.abs() > 0.84;
                let mut solid = y < 2 || rib || a < s.open_a;
                if !solid {
                    let head = s.period - 5;
                    let wd = if y <= head {
                        s.lw
                    } else {
                        s.lw - 0.13 * f64::from(y - head)
                    };
                    let mull = a > 7.5 && t.abs() < 0.09 && y < head;
                    solid = mull || t.abs() >= wd;
                }
                if solid {
                    w.put(x, h, z, wall(x, h, z));
                    if s.crockets && rib && y == s.period / 2 && a > 4.5 {
                        let (sx, sz) = if dx.abs() >= dz.abs() {
                            (dx.signum() as i32, 0)
                        } else {
                            (0, dz.signum() as i32)
                        };
                        w.put(x + sx, h, z + sz, trim());
                    }
                }
            }
        }
    }
}

/// A solid octagonal taper (finial roots, the turret's belfry foot).
fn solid_taper(w: &mut W, cx: f64, cz: f64, h0: i32, h1: i32, a0: f64, a1: f64) {
    for h in h0..=h1 {
        let a = a0 + (a1 - a0) * f64::from(h - h0) / f64::from((h1 - h0).max(1));
        let r = a * 1.1 + 2.0;
        for x in (cx - r).floor() as i32..=(cx + r).ceil() as i32 {
            for z in (cz - r).floor() as i32..=(cz + r).ceil() as i32 {
                let (dx, dz) = (f64::from(x) + 0.5 - cx, f64::from(z) + 0.5 - cz);
                if octagon(dx, dz, a).0 <= 0.0 {
                    w.put(x, h, z, wall(x, h, z));
                }
            }
        }
    }
}

/// Top of one west tower: corner turrets, the open octagon stage with its eight vertex pinnacles
/// (tips at 109.89 m) and the open-work spire to the 157.38 m finial.
fn tower_top(w: &mut W, cu: f64, cv: f64) {
    let (cx, cz) = w.world(cu, cv);
    // Eight pinnacles at the octagon corners.
    for k in 0..8 {
        let th = (22.5 + 45.0 * f64::from(k)).to_radians();
        let (ix, iz) = (
            (cx + 9.0 * th.cos()).floor() as i32,
            (cz + 9.0 * th.sin()).floor() as i32,
        );
        w.solid3(ix, iz, TOWER_SHAFT + 1, 94);
        w.cap3(ix, iz, 95);
        w.put(ix, 96, iz, trim());
        w.needle(ix, iz, 97, 109, &[99, 103]);
    }
    // Corner turrets on the square corners.
    for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let (ix, iz) = (
            (cx + sx * 8.5).floor() as i32,
            (cz + sz * 8.5).floor() as i32,
        );
        w.solid3(ix, iz, TOWER_SHAFT + 1, 80);
        w.cap3(ix, iz, 81);
        w.needle(ix, iz, 82, 90, &[85]);
    }
    // Octagon stage of the belfry, then the open-work spire.
    stage(
        w,
        cx,
        cz,
        &Stage {
            h0: TOWER_SHAFT + 1,
            h1: 99,
            a0: 9.0,
            a1: 8.7,
            period: 14,
            lw: 0.55,
            open_a: 5.0,
            crockets: false,
        },
    );
    stage(
        w,
        cx,
        cz,
        &Stage {
            h0: 100,
            h1: 149,
            a0: 8.7,
            a1: 2.6,
            period: 12,
            lw: 0.72,
            open_a: 4.4,
            crockets: true,
        },
    );
    // Finial: a solid taper, the cross-flower bulb and the needle (tip 157.38 m).
    solid_taper(w, cx, cz, 150, 152, 2.4, 1.4);
    let (ix, iz) = (cx.floor() as i32, cz.floor() as i32);
    w.cap3(ix, iz, 153);
    for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        w.put(ix + dx, 154, iz + dz, trim());
    }
    w.put(ix, 154, iz, trim());
    w.needle(ix, iz, 155, 157, &[]);
}

/// The slender ridge turret over the crossing: an octagonal belfry, a lantern and a needle to 109.89 m.
fn crossing_turret(w: &mut W) {
    let (cx, cz) = w.world(TURRET_C.0, TURRET_C.1);
    solid_taper(w, cx, cz, 56, 63, 4.2, 4.2);
    stage(
        w,
        cx,
        cz,
        &Stage {
            h0: 64,
            h1: 79,
            a0: 4.2,
            a1: 4.0,
            period: 8,
            lw: 0.5,
            open_a: 3.6,
            crockets: false,
        },
    );
    solid_taper(w, cx, cz, 80, 98, 2.8, 2.2);
    solid_taper(w, cx, cz, 99, 103, 1.6, 1.0);
    let (ix, iz) = (cx.floor() as i32, cz.floor() as i32);
    w.needle(ix, iz, 104, 109, &[]);
    // Four small pinnacles at the foot of the belfry.
    for (dx, dz) in [(-5, -5), (5, -5), (-5, 5), (5, 5)] {
        w.solid3(ix + dx, iz + dz, 58, 70);
        w.cap3(ix + dx, iz + dz, 71);
        w.needle(ix + dx, iz + dz, 72, 79, &[75]);
    }
}

/// Polar position of a design point about the apse centre: (r, angle in degrees from east, + toward south).
fn polar(u: f64, v: f64) -> (f64, f64) {
    let (ru, rv) = (u - APSE_C.0, v - APSE_C.1);
    (ru.hypot(rv), rv.atan2(ru).to_degrees())
}

/// Nearest of the eight chapel-division angles (-90 + 25.714 k): (k, tangential distance in cells).
fn division(r: f64, ang: f64) -> (i32, f64) {
    let step = 180.0 / 7.0;
    let k = ((ang + 90.0) / step).round().clamp(0.0, 7.0);
    (k as i32, r * (ang - (-90.0 + step * k)).to_radians())
}

/// Tangential distance (cells) to the centre of the chapel bay the angle is in.
fn bay_arc(r: f64, ang: f64) -> f64 {
    let step = 180.0 / 7.0;
    let j = ((ang + 90.0) / step).floor().clamp(0.0, 6.0);
    r * (ang - (-90.0 + step * (j + 0.5))).to_radians()
}

/// The polygonal east end drawn about the apse centre: aisle ring with chapel windows and pier
/// pilasters, the clerestory ring with its roof cone, and a flying buttress between each pair of chapels.
fn apse(w: &mut W) {
    let (cx, cz) = w.world(APSE_C.0, APSE_C.1);
    let reach = 26;
    for x in (cx.floor() as i32 - reach)..=(cx.ceil() as i32 + reach) {
        for z in (cz.floor() as i32 - reach)..=(cz.ceil() as i32 + reach) {
            let (u, v) = w.design(f64::from(x) + 0.5, f64::from(z) + 0.5);
            if u < APSE_C.0 - 0.3 {
                continue;
            }
            let (r, ang) = polar(u, v);
            if r >= 23.5 || ang.abs() > 90.5 {
                continue;
            }
            let (k, arc) = division(r, ang);
            let on_div = arc.abs() <= 1.5;
            let inner = (1..=6).contains(&k);
            let bc = bay_arc(r, ang);
            let (xu, zv) = (u.floor() as i32, v.floor() as i32);
            w.put(x, 0, z, b(COBBLED_DEEPSLATE));
            // Aisle ring wall with chapel windows; the aisle roof inside it.
            if (19.5..21.5).contains(&r) {
                for h in 1..AISLE_ROOF {
                    let open = bc.abs() <= 2.5
                        && (5..=18 - (bc.abs() as i32)).contains(&h)
                        && h != 14
                        && !on_div;
                    if !open {
                        w.put(x, h, z, wall(xu, h, zv));
                    } else if r < 20.5 {
                        w.put(x, h, z, glass());
                    }
                }
                w.put(x, AISLE_ROOF, z, trim());
            } else if (8.0..19.5).contains(&r) {
                w.put(x, AISLE_ROOF, z, roof());
            }
            // Pier at each chapel division: outer pier, inner pier, clerestory pilaster, two arches.
            if on_div && inner {
                if (20.5..23.5).contains(&r) || (13.5..16.0).contains(&r) {
                    for h in 1..=36 {
                        w.put(x, h, z, wall(xu, h, zv));
                    }
                }
                if (8.0..10.0).contains(&r) {
                    for h in AISLE_ROOF..=WALL_TOP + 3 {
                        w.put(x, h, z, wall(xu, h, zv));
                    }
                    w.put(x, WALL_TOP + 4, z, trim());
                }
                let arch = if (16.0..20.5).contains(&r) {
                    Some(36 - ((r - 16.0) * 4.0 / 4.5).round() as i32)
                } else if (10.0..13.5).contains(&r) {
                    Some(41 - ((r - 10.0) * 3.0 / 3.5).round() as i32)
                } else {
                    None
                };
                if let Some(h) = arch {
                    w.put(x, h, z, wall(xu, h, zv));
                    w.put(x, h - 1, z, wall(xu, h - 1, zv));
                }
            }
            // Clerestory ring with windows between the pilasters.
            if (6.0..8.0).contains(&r) {
                for h in 1..=WALL_TOP {
                    let open =
                        bc.abs() <= 1.6 && (25..=43 - (bc.abs() as i32)).contains(&h) && !on_div;
                    if !open {
                        w.put(x, h, z, wall(xu, h, zv));
                    } else if r < 7.0 {
                        w.put(x, h, z, glass());
                    }
                }
                w.put(x, WALL_TOP - 1, z, trim());
                w.put(x, WALL_TOP, z, trim());
            }
            // Roof cone over the apse, meeting the ridge at 61 m.
            if r < 8.0 {
                let t = (WALL_TOP + 3 + 2 * (8.0 - r).floor() as i32).min(61);
                for h in WALL_TOP + 1..=t {
                    w.put(x, h, z, roof());
                }
            }
        }
    }
    // Pinnacle posts on the outer piers, the inner piers and the pilasters.
    let step = 180.0 / 7.0;
    for k in 1..=6 {
        let a = (-90.0 + step * f64::from(k)).to_radians();
        let at = |r: f64| (APSE_C.0 + r * a.cos(), APSE_C.1 + r * a.sin());
        let (u, v) = at(22.0);
        w.post(u, v, 37, 49, &[41, 45]);
        let (u, v) = at(14.5);
        w.post(u, v, 37, 46, &[41]);
        let (u, v) = at(9.0);
        w.post(u, v, WALL_TOP + 5, WALL_TOP + 11, &[WALL_TOP + 8]);
    }
}

fn assemble() -> (Grid, (f64, f64)) {
    let m = design();
    let (turned, anchor) = turn(&m.g, TURN_DEG, (f64::from(UO), f64::from(VO)));
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    let mut w = W {
        g: turned,
        ax: anchor.0,
        az: anchor.1,
        c,
        s,
    };
    for p in &m.posts {
        w.post(
            f64::from(p.u) + 0.5,
            f64::from(p.v) + 0.5,
            p.h0,
            p.h1,
            &p.stubs,
        );
    }
    for v in [-18.0, 14.0] {
        tower_top(&mut w, -57.0, v);
    }
    crossing_turret(&mut w);
    apse(&mut w);
    (w.g, anchor)
}

/// A block left without a face-joined path to the ground gets the
/// shortest chain (at most `max` cells) of its own part across empty cells to the grounded model.
fn reconnect(g: &mut Grid, max: usize) {
    use std::collections::{HashMap, HashSet, VecDeque};
    const N: [(i32, i32, i32); 6] = [
        (1, 0, 0),
        (-1, 0, 0),
        (0, 1, 0),
        (0, -1, 0),
        (0, 0, 1),
        (0, 0, -1),
    ];
    let mut grounded: HashSet<(i32, i32, i32)> =
        g.cells.keys().filter(|k| k.1 <= GY).copied().collect();
    let mut q: VecDeque<_> = grounded.iter().copied().collect();
    while let Some((x, y, z)) = q.pop_front() {
        for (dx, dy, dz) in N {
            let n = (x + dx, y + dy, z + dz);
            if g.cells.contains_key(&n) && grounded.insert(n) {
                q.push_back(n);
            }
        }
    }
    let floating: Vec<_> = g
        .cells
        .keys()
        .filter(|k| !grounded.contains(*k))
        .copied()
        .collect();
    for start in floating {
        if grounded.contains(&start) {
            continue;
        }
        // 0-1 BFS: cells of the floating piece cost nothing, each empty cell on the way costs one.
        #[allow(clippy::type_complexity)]
        let mut dist: HashMap<(i32, i32, i32), (usize, (i32, i32, i32))> =
            HashMap::from([(start, (0, start))]);
        let mut q = VecDeque::from([start]);
        let mut hit = None;
        'bfs: while let Some(c) = q.pop_front() {
            let d = dist[&c].0;
            for (dx, dy, dz) in N {
                let n = (c.0 + dx, c.1 + dy, c.2 + dz);
                if grounded.contains(&n) {
                    hit = Some(c);
                    break 'bfs;
                }
                if dist.get(&n).is_some_and(|e| e.0 <= d) {
                    continue;
                }
                if g.cells.contains_key(&n) {
                    dist.insert(n, (d, c));
                    q.push_front(n);
                } else if d < max {
                    dist.insert(n, (d + 1, c));
                    q.push_back(n);
                }
            }
        }
        let part = g.cells[&start];
        let mut path = Vec::new();
        let mut c = hit;
        while let Some(cur) = c {
            path.push(cur);
            c = (cur != start).then(|| dist[&cur].1);
        }
        for cur in path {
            g.cells.entry(cur).or_insert(part);
        }
        // Everything now joined to the ground counts as grounded.
        let mut q: VecDeque<_> = [start].into();
        grounded.insert(start);
        while let Some((x, y, z)) = q.pop_front() {
            for (dx, dy, dz) in N {
                let n = (x + dx, y + dy, z + dz);
                if g.cells.contains_key(&n) && grounded.insert(n) {
                    q.push_back(n);
                }
            }
        }
    }
}

pub fn build() -> PalettizedSchematic {
    let (mut g, _) = assemble();
    reconnect(&mut g, 70);
    finish(&g)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchor_matches_turn() {
        let (_, a) = assemble();
        eprintln!("ANCHOR {:.3} {:.3}", a.0, a.1);
        assert!(
            (a.0 - ANCHOR_X).abs() < 0.01 && (a.1 - ANCHOR_Z).abs() < 0.01,
            "anchor {a:?}"
        );
    }
}
