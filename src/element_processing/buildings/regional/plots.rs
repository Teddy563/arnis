//! Plots: whose land the open ground between the buildings is.
//!
//! The map hardly ever has them. Real ones lie square to their street, meet the neighbour's about
//! halfway between the houses and the plots of the next street in the middle of the block. So
//! every main building gets a box square to its street, and each pair of neighbours one straight
//! line that both keep to; a plot is what these lines leave of the box.
//!
//! No step looks at a block of land as a whole. A plot reaches at most `DEEP_M` from its house, and
//! nothing farther than about 200 blocks from a cell can change whose it is. A block of any size
//! therefore comes out the same in every piece of a job, and a huge one costs no more than its
//! houses.

use super::*;
use crate::land_cover::coord_hash;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::OnceLock;

/// The farthest a plot reaches past the walls of its house to the side, in metres.
const FAR_M: f64 = 44.0;
/// The same behind it: long strips are as deep.
const DEEP_M: f64 = 60.0;
/// A house this near to a street fronts it.
const FRONTING_M: f64 = 18.0;
/// How far off a house looks for the street it belongs to.
const STREET_M: f64 = 45.0;
/// Two neighbours that would leave no more than this between their plots both reach the line.
const SLIVER_M: f64 = 8.0;
/// The same beside a corner house, up to the other street.
const CORNER_M: f64 = 20.0;
/// Cells left over between plots go to the nearest one up to here, in blocks.
const SEAM: f64 = 4.0;
/// Side of the squares things are looked up by, in blocks.
const SQUARE: i32 = 32;

/// How far from a building the ground still goes by it, in blocks.
const CLOSE: f64 = 40.0;
/// From this size in square blocks a shop is a store with a yard of its own, which begins this
/// far from the houses round it.
const STORE: f64 = 900.0;
const OFF_HOUSES: f64 = 9.0;

/// The owner of common land.
pub(super) const NOBODY: u32 = u32::MAX;
/// A cell of `Plots::owners` nobody has asked about yet.
const UNASKED: u32 = NOBODY - 1;

type P = (f64, f64);

fn dot(a: P, b: P) -> f64 {
    a.0 * b.0 + a.1 * b.1
}

fn unit(a: P) -> P {
    let l = a.0.hypot(a.1).max(1e-9);
    (a.0 / l, a.1 / l)
}

/// The nearest point to `p` on a stretch.
fn on_stretch(p: P, (a, b): (P, P)) -> P {
    let d = (b.0 - a.0, b.1 - a.1);
    let len = dot(d, d);
    let t = if len > 0.0 {
        (dot((p.0 - a.0, p.1 - a.1), d) / len).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (a.0 + t * d.0, a.1 + t * d.1)
}

/// How a way counts for the plots beside it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Way {
    /// Plots front it.
    Street,
    /// A drive, an alley or a path: leads to a house that has no street of its own.
    Lane,
}

pub(super) fn way_kind(tags: &HashMap<String, String>) -> Option<Way> {
    let get = |k: &str| tags.get(k).map(String::as_str);
    if get("tunnel").is_some_and(|t| t != "no") || get("area") == Some("yes") {
        return None;
    }
    match get("highway")? {
        "motorway" | "motorway_link" | "trunk" | "trunk_link" | "primary" | "primary_link"
        | "secondary" | "secondary_link" | "tertiary" | "tertiary_link" | "unclassified"
        | "residential" | "living_street" | "pedestrian" | "road" => Some(Way::Street),
        "service" if get("service") == Some("parking_aisle") => None,
        "service" | "track" | "footway" | "path" | "steps" | "cycleway" => Some(Way::Lane),
        _ => None,
    }
}

/// What a building is to the land around it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Role {
    /// Has a plot.
    Main,
    /// Stands on the plot of the house before it.
    Annex,
    /// Flats, schools, churches: their ground is shared and has no borders of its own, but the
    /// plots of others end before it.
    Shared,
}

/// A building in the box square to its street. `v` grows toward the street, `u` along it.
struct Lot {
    id: u64,
    role: Role,
    look: Regional,
    out: P,
    along: P,
    u: P,
    v: P,
    /// The middle of the street it fronts, as a `v`.
    street: Option<f64>,
    /// How far its plot reaches past the box: the low and high end of `u`, back, front.
    reach: [f64; 4],
    /// The lines it keeps to: what lies under `d` along the direction, or not under it.
    lines: Vec<Border>,
}

type Border = (P, f64, bool);

/// The four sides of a lot, as `Lot::reach` has them.
const LOW: usize = 0;
const HIGH: usize = 1;
const BACK: usize = 2;
const FRONT: usize = 3;

impl Lot {
    /// First and last of the building's box along a direction.
    fn span(&self, d: P) -> P {
        let (a, o) = (dot(self.along, d), dot(self.out, d));
        let (u, v) = ((self.u.0 * a, self.u.1 * a), (self.v.0 * o, self.v.1 * o));
        (u.0.min(u.1) + v.0.min(v.1), u.0.max(u.1) + v.0.max(v.1))
    }

    fn at(&self, u: f64, v: f64) -> P {
        (
            self.along.0 * u + self.out.0 * v,
            self.along.1 * u + self.out.1 * v,
        )
    }

    fn middle(&self) -> P {
        self.at(self.u.0.midpoint(self.u.1), self.v.0.midpoint(self.v.1))
    }

    /// The side of the lot a direction leaves by.
    fn side(&self, d: P) -> usize {
        let (a, o) = (dot(self.along, d), dot(self.out, d));
        match (a.abs() > o.abs(), a > 0.0, o > 0.0) {
            (true, false, _) => LOW,
            (true, true, _) => HIGH,
            (false, _, false) => BACK,
            (false, _, true) => FRONT,
        }
    }

    /// How far outside its plot a point lies; not over 0 inside. Past `most` it is any number
    /// over `most`.
    fn beyond_to(&self, p: P, most: f64) -> f64 {
        let (u, v) = (dot(p, self.along), dot(p, self.out));
        let r = &self.reach;
        let own = (self.u.0 - r[LOW] - u)
            .max(u - self.u.1 - r[HIGH])
            .max(self.v.0 - r[BACK] - v)
            .max(v - self.v.1 - r[FRONT]);
        if own > most {
            return own;
        }
        self.lines.iter().fold(own, |far, &(d, at, under)| {
            let s = dot(p, d) - at;
            // A cell on the line itself goes to the side that is not under it.
            far.max(match under {
                true if s >= 0.0 => s.max(1e-6),
                true => s,
                false => -s,
            })
        })
    }

    fn corners(&self, more: f64) -> [P; 4] {
        let r = &self.reach;
        let (u0, u1) = (self.u.0 - r[LOW] - more, self.u.1 + r[HIGH] + more);
        let (v0, v1) = (self.v.0 - r[BACK] - more, self.v.1 + r[FRONT] + more);
        [(u0, v0), (u1, v0), (u1, v1), (u0, v1)].map(|(u, v)| self.at(u, v))
    }
}

/// The squares of the world a box round some points touches.
fn squares(points: &[P], more: f64) -> impl Iterator<Item = (i32, i32)> + use<> {
    let b = points.iter().fold(
        [f64::MAX, f64::MAX, f64::MIN, f64::MIN],
        |b: [f64; 4], p| [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)],
    );
    let at = |v: f64| (v.floor() as i32).div_euclid(SQUARE);
    let x = at(b[0] - more)..=at(b[2] + more);
    let z = at(b[1] - more)..=at(b[3] + more);
    z.flat_map(move |z| x.clone().map(move |x| (x, z)))
}

type Index = FnvHashMap<(i32, i32), Vec<u32>>;

/// A field behind the plots of a village: whole beds, square to the lot it is laid out from.
struct Croft {
    lot: u32,
    /// Its first corner along the street and out to it, and its sides.
    at: P,
    side: P,
    roll: i32,
}

/// The place of a cell in its field.
pub(super) struct InField {
    pub id: u64,
    pub look: Regional,
    /// From 0 to 59, the same all over the field.
    pub roll: i32,
    /// Blocks from its first corner along the street and out to it.
    pub across: i32,
    pub deep: i32,
}

/// Of a hundred pieces of a village's open land so many are fields.
const FIELDS: i32 = 60;

/// What the squares of a box hold, each number once and in order.
fn listed(index: &Index, points: &[P], more: f64) -> Vec<u32> {
    let mut found: Vec<u32> = squares(points, more)
        .filter_map(|q| index.get(&q))
        .flatten()
        .copied()
        .collect();
    found.sort_unstable();
    found.dedup();
    found
}

#[derive(Default)]
pub(super) struct Plots {
    scale: f64,
    /// In the order of their buildings' numbers.
    lots: Vec<Lot>,
    /// Lots with a plot by the squares it may touch.
    near: Index,
    /// The owner of each cell of those squares, filled as asked: the yards of neighbours ask
    /// for the same cells again and again.
    owners: FnvHashMap<(i32, i32), OnceLock<Box<[AtomicU32]>>>,
    /// All lots by the squares within `CLOSE` of their buildings.
    round: Index,
    of: FnvHashMap<u64, u32>,
    annexes: FnvHashSet<u64>,
    fields: Vec<Croft>,
    in_square: Index,
}

/// The building nearest to a cell.
pub(super) struct Close {
    pub id: u64,
    pub look: Regional,
    /// Blocks between the cell and the box of the building.
    pub far: f64,
    /// The cell along the street and out to it.
    pub u: f64,
    pub v: f64,
    /// Whether the cell is the yard of a store: near one, and near no other building.
    pub store: bool,
}

/// A plot as the yards read it.
#[derive(Clone, Copy)]
pub(super) struct Plot<'a> {
    plots: &'a Plots,
    index: u32,
}

/// The square of the world asked about last and the owners of its cells, for many questions close
/// together.
pub(super) type LastSquare<'a> = Option<((i32, i32), Option<&'a [AtomicU32]>)>;

impl<'a> Plot<'a> {
    pub fn index(&self) -> u32 {
        self.index
    }

    /// How far outside the plot a cell lies; not over 0 on it. Past `most`, which is no less than
    /// `owner_at` looks at, it is any number over `most`.
    pub fn beyond(&self, x: i32, z: i32, most: f64) -> f64 {
        let most = most.max(SEAM + 3.0);
        self.lot().beyond_to((f64::from(x), f64::from(z)), most)
    }

    /// Whose a cell `far` beyond the plot is, its own index for its own; farther off than the
    /// next plot's edge it says nobody's.
    pub fn owner_at(&self, x: i32, z: i32, far: f64, last: &mut LastSquare<'a>) -> u32 {
        if far <= 0.0 {
            self.index
        } else if far > SEAM + 3.0 {
            NOBODY
        } else {
            self.plots.owner_near(x, z, last).unwrap_or(NOBODY)
        }
    }

    fn lot(&self) -> &Lot {
        &self.plots.lots[self.index as usize]
    }

    /// Along the street and out to it, and the house's first and last along both.
    pub fn frame(&self) -> [P; 4] {
        let lot = self.lot();
        [lot.along, lot.out, lot.u, lot.v]
    }

    /// The house that settles what stands on the line to a neighbour, by its look and a seed, and
    /// whether that line is its back border. Both neighbours name the same one.
    pub fn border(&self, with: u32) -> (Regional, u64, P, bool) {
        let one = self.index.min(with);
        let lot = &self.plots.lots[one as usize];
        let other = self.plots.lots.get(self.index.max(with) as usize);
        let line = other.and_then(|o| between(lot, o, self.plots.scale));
        let back = line.is_some_and(|l| lot.side(l.d) == BACK);
        (lot.look, lot.id, lot.middle(), back)
    }

    /// The box of blocks it lies in, a few to spare.
    pub fn bounds(&self) -> [i32; 4] {
        let lot = self.lot();
        let mut b = [i32::MAX, i32::MAX, i32::MIN, i32::MIN];
        for (x, z) in lot.corners(SEAM) {
            let (x, z) = (x.round() as i32, z.round() as i32);
            b = [b[0].min(x), b[1].min(z), b[2].max(x), b[3].max(z)];
        }
        b
    }
}

/// The usual width and depth of a plot in metres where the kit gives none.
fn usual_plot(place: Place, usage: Use) -> (P, P) {
    match (place, usage) {
        (_, Use::Shop | Use::Office | Use::Hall) => ((16.0, 40.0), (25.0, 60.0)),
        (Place::OldTown, _) => ((7.0, 16.0), (20.0, 45.0)),
        (Place::InnerCity, _) => ((12.0, 24.0), (25.0, 45.0)),
        (Place::Informal, _) => ((5.0, 12.0), (8.0, 20.0)),
        (Place::Village, _) => ((16.0, 28.0), (35.0, 70.0)),
        (Place::Business | Place::Industrial, _) => ((25.0, 60.0), (35.0, 80.0)),
        (Place::Suburb | Place::Estate, _) => ((14.0, 24.0), (25.0, 45.0)),
    }
}

/// The streets and lanes of the map, stretch by stretch.
pub(super) struct Ways {
    lines: Vec<((P, P), Way, u64)>,
    near: Index,
}

/// Where a building comes nearest to a way.
#[derive(Clone, Copy)]
pub(super) struct Near {
    far: f64,
    own: P,
    way: P,
}

impl Ways {
    pub fn collect(elements: &[ProcessedElement]) -> Self {
        let mut ways = Self {
            lines: Vec::new(),
            near: Index::default(),
        };
        for e in elements {
            let ProcessedElement::Way(w) = e else {
                continue;
            };
            let Some(kind) = way_kind(&w.tags) else {
                continue;
            };
            let name = w.tags.get("name").map_or(0, |n| name_key(n));
            for s in w.nodes.windows(2) {
                let at = |n: &ProcessedNode| (f64::from(n.x), f64::from(n.z));
                let (a, b) = (at(&s[0]), at(&s[1]));
                let index = ways.lines.len() as u32;
                ways.lines.push(((a, b), kind, name));
                // Long stretches piece by piece, or a slanting one fills its whole box.
                let steps = ((b.0 - a.0).hypot(b.1 - a.1) / f64::from(SQUARE))
                    .ceil()
                    .max(1.0);
                let p = |k: i32| {
                    let t = f64::from(k) / steps;
                    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
                };
                for k in 0..steps as i32 {
                    for q in squares(&[p(k), p(k + 1)], 0.0) {
                        let list = ways.near.entry(q).or_default();
                        if list.last() != Some(&index) {
                            list.push(index);
                        }
                    }
                }
            }
        }
        ways
    }

    /// The way of a kind nearest to an outline, up to `reach` off. One of the wanted name counts
    /// for half as far.
    pub fn nearest(&self, ring: &[P], kind: Way, reach: f64, name: u64) -> Option<Near> {
        let mut best: Option<([f64; 3], Near)> = None;
        for i in listed(&self.near, ring, reach) {
            let (s, k, n) = self.lines[i as usize];
            if k != kind {
                continue;
            }
            let mut near = Near {
                far: f64::MAX,
                own: ring[0],
                way: ring[0],
            };
            for w in ring.windows(2) {
                for (own, way) in [
                    (w[0], on_stretch(w[0], s)),
                    (on_stretch(s.0, (w[0], w[1])), s.0),
                    (on_stretch(s.1, (w[0], w[1])), s.1),
                ] {
                    let far = (own.0 - way.0).hypot(own.1 - way.1);
                    if far < near.far {
                        near = Near { far, own, way };
                    }
                }
            }
            if near.far > reach {
                continue;
            }
            let named = name != 0 && n == name;
            // Of two streets as near as each other the first by its place, not by its number.
            let key = [
                near.far * if named { 0.5 } else { 1.0 },
                near.way.0,
                near.way.1,
            ];
            if best.as_ref().is_none_or(|b| key < b.0) {
                best = Some((key, near));
            }
        }
        best.map(|b| b.1)
    }

    /// How far along `d` from `p` the first way of a kind crosses, up to `reach`.
    fn ahead(&self, p: P, d: P, reach: f64, wanted: Way) -> Option<f64> {
        let end = (p.0 + d.0 * reach, p.1 + d.1 * reach);
        listed(&self.near, &[p, end], 0.0)
            .into_iter()
            .filter_map(|i| {
                let ((a, b), kind, _) = self.lines[i as usize];
                let e = (b.0 - a.0, b.1 - a.1);
                let cross = d.0 * e.1 - d.1 * e.0;
                if kind != wanted || cross.abs() < 1e-9 {
                    return None;
                }
                let w = (a.0 - p.0, a.1 - p.1);
                let t = (w.0 * e.1 - w.1 * e.0) / cross;
                let s = (w.0 * d.1 - w.1 * d.0) / cross;
                ((0.0..=reach).contains(&t) && (0.0..=1.0).contains(&s)).then_some(t)
            })
            .min_by(f64::total_cmp)
    }
}

/// The number a building is built under.
pub(super) fn built_as(e: &ProcessedElement) -> u64 {
    match e {
        ProcessedElement::Relation(r) => relation_ring_id(r.id, 0),
        _ => e.id(),
    }
}

/// A name as a number, never 0.
fn name_key(name: &str) -> u64 {
    name.bytes().fold(0xCBF2_9CE4_8422_2325, |h: u64, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01B3)
    }) | 1
}

/// The direction of most wall, up to a quarter turn.
fn axis_of(ring: &[P]) -> P {
    let sides: Vec<P> = ring
        .windows(2)
        .map(|w| (w[1].0 - w[0].0, w[1].1 - w[0].1))
        .filter(|d| d.0.hypot(d.1) >= 1.0)
        .collect();
    let mut best = (0.0, (1.0, 0.0));
    for &d in &sides {
        let d = unit(d);
        let along: f64 = sides
            .iter()
            .map(|&s| {
                let (c, x) = (dot(s, d).abs(), (s.0 * d.1 - s.1 * d.0).abs());
                // Walls within about 10 degrees of it or of its square.
                if c.min(x) <= 0.18 * c.max(x) {
                    c.max(x)
                } else {
                    0.0
                }
            })
            .sum();
        if along > best.0 + 1e-6 {
            best = (along, d);
        }
    }
    best.1
}

/// A building before its role is known.
struct Found {
    lot: Lot,
    ring: Vec<P>,
    area: f64,
    /// Distance to the way it fronts.
    far: f64,
    typed: bool,
    address: bool,
    /// A mapped way of its own leads to it.
    lane: bool,
}

impl Plots {
    pub fn collect(
        elements: &[ProcessedElement],
        scale: f64,
        is_shed: impl Fn(&ProcessedElement) -> bool,
    ) -> Self {
        let mut out = Self {
            scale,
            ..Self::default()
        };
        if scale < 0.7 {
            return out;
        }
        let ways = Ways::collect(elements);
        let m = |v: f64| v * scale;
        let mut all: Vec<Found> = elements
            .iter()
            .filter(|e| e.tags().contains_key(TAG) && !e.tags().contains_key("building:part"))
            .filter(|e| !is_shed(e))
            .filter_map(|e| Found::of(e, &ways, scale))
            .collect();
        // The order of the elements hangs on the piece, that of the numbers does not.
        all.sort_by_key(|f| f.lot.id);
        all.dedup_by_key(|f| f.lot.id);
        let mut near = Index::default();
        for (i, f) in all.iter().enumerate() {
            for q in squares(&f.ring, 0.0) {
                near.entry(q).or_default().push(i as u32);
            }
        }

        let hosted: Vec<bool> = all
            .iter()
            .map(|f| {
                let hosts = listed(&near, &f.ring, m(24.0));
                hosts
                    .iter()
                    .any(|&i| f.stands_with(&all[i as usize], scale))
            })
            .collect();
        for (f, annex) in all.iter_mut().zip(hosted) {
            if annex {
                f.lot.role = Role::Annex;
            }
        }
        // How far each would like to reach, before it meets anybody.
        for f in &mut all {
            f.lot.reach = f.wish(&ways, scale);
        }

        // One line for each pair of neighbours, worked out from the two alone.
        let mut lines: Vec<Vec<Border>> = vec![Vec::new(); all.len()];
        let mut reach: Vec<[f64; 4]> = all.iter().map(|f| f.lot.reach).collect();
        for (i, a) in all.iter().enumerate() {
            if a.lot.role == Role::Annex {
                continue;
            }
            for j in listed(&near, &a.ring, m(2.0 * DEEP_M)) {
                let j = j as usize;
                let b = &all[j];
                let shared = [a.lot.role, b.lot.role] == [Role::Shared; 2];
                if j <= i || b.lot.role == Role::Annex || shared {
                    continue;
                }
                let Some(line) = between(&a.lot, &b.lot, scale) else {
                    continue;
                };
                let (d, at) = (line.d, line.at);
                lines[i].push((d, at, true));
                lines[j].push((d, at, false));
                let (sa, sb) = (a.lot.side(d), b.lot.side((-d.0, -d.1)));
                // Back to back they share all the land between them; to the side both reach the
                // line where little would be left over.
                let wanted = a.lot.reach[sa] + b.lot.reach[sb] + m(SLIVER_M);
                let back = (sa, sb) == (BACK, BACK);
                if back || line.gap <= wanted.min(m(FAR_M)) {
                    let (ea, eb) = (a.lot.span(d).1, b.lot.span(d).0);
                    let most = |side: usize| m(if side == BACK { DEEP_M } else { FAR_M });
                    reach[i][sa] = reach[i][sa].max((at - ea + 1.0).min(most(sa)));
                    reach[j][sb] = reach[j][sb].max((eb - at + 1.0).min(most(sb)));
                }
            }
        }

        for ((f, reach), lines) in all.into_iter().zip(reach).zip(lines) {
            let mut lot = f.lot;
            match lot.role {
                Role::Annex => {
                    out.annexes.insert(lot.id);
                    continue;
                }
                Role::Shared => {
                    out.index_round(&lot);
                    out.lots.push(lot);
                    continue;
                }
                Role::Main => out.index_round(&lot),
            }
            lot.reach = reach;
            // Only the lines that cut the box.
            let corners = lot.corners(SEAM + 1.0);
            let cuts = |l: &Border| corners.iter().any(|&c| (dot(c, l.0) >= l.1) == l.2);
            lot.lines = lines.into_iter().filter(cuts).collect();
            let n = out.lots.len() as u32;
            for q in squares(&corners, 0.0) {
                out.near.entry(q).or_default().push(n);
            }
            out.of.insert(lot.id, n);
            out.lots.push(lot);
        }
        out.lay_fields();
        out.owners = out.near.keys().map(|&q| (q, OnceLock::new())).collect();
        out
    }

    /// Lays out the fields round each house of a village. A field belongs to the building nearest
    /// to its middle and lies as a whole within `CLOSE` of it, so none is cut off in a curve
    /// where another building comes nearer.
    fn lay_fields(&mut self) {
        for (n, lot) in self.lots.iter().enumerate() {
            if lot.look.place != Place::Village {
                continue;
            }
            let (w, d) = super::yards::Beds::field(lot.id);
            let side = (f64::from(w), f64::from(d));
            let own = (lot.id ^ 3).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 33;
            let count = |span: P, side: f64| {
                let past = (CLOSE / side).ceil() as i32;
                -past..((span.1 - span.0) / side).ceil() as i32 + past
            };
            for (p, q) in
                count(lot.v, side.1).flat_map(|q| count(lot.u, side.0).map(move |p| (p, q)))
            {
                let roll = (coord_hash(p ^ own as i32, q) % 100) as i32;
                let at = (
                    lot.u.0 + f64::from(p) * side.0,
                    lot.v.0 + f64::from(q) * side.1,
                );
                let du = (lot.u.0 - at.0).max(at.0 + side.0 - lot.u.1).max(0.0);
                let dv = (lot.v.0 - at.1).max(at.1 + side.1 - lot.v.1).max(0.0);
                if roll >= FIELDS || du.hypot(dv) > CLOSE {
                    continue;
                }
                let (u, v) = (at.0 + side.0 / 2.0, at.1 + side.1 / 2.0);
                let middle = lot.at(u, v);
                let nearest = self.close(middle.0.round() as i32, middle.1.round() as i32);
                if nearest.is_none_or(|c| c.id != lot.id) {
                    continue;
                }
                let end = (at.0 + side.0, at.1 + side.1);
                let corners = [at, (end.0, at.1), end, (at.0, end.1)].map(|c| lot.at(c.0, c.1));
                for s in squares(&corners, 0.0) {
                    let list = self.in_square.entry(s).or_default();
                    list.push(self.fields.len() as u32);
                }
                self.fields.push(Croft {
                    lot: n as u32,
                    at,
                    side,
                    roll,
                });
            }
        }
    }

    /// The field a cell lies in. Where two overlap, that of the lower building number.
    pub fn field(&self, x: i32, z: i32) -> Option<InField> {
        let p = (f64::from(x), f64::from(z));
        let square = (x.div_euclid(SQUARE), z.div_euclid(SQUARE));
        self.in_square.get(&square)?.iter().find_map(|&i| {
            let field = &self.fields[i as usize];
            let lot = &self.lots[field.lot as usize];
            let (u, v) = (dot(p, lot.along) - field.at.0, dot(p, lot.out) - field.at.1);
            let inside = (0.0..field.side.0).contains(&u) && (0.0..field.side.1).contains(&v);
            inside.then_some(InField {
                id: lot.id,
                look: lot.look,
                roll: field.roll,
                across: u as i32,
                deep: v as i32,
            })
        })
    }

    /// Whose plot a cell is on, if anybody's.
    pub fn owner(&self, x: i32, z: i32) -> Option<u32> {
        self.owner_near(x, z, &mut None)
    }

    fn owner_near<'a>(&'a self, x: i32, z: i32, last: &mut LastSquare<'a>) -> Option<u32> {
        let square = (x.div_euclid(SQUARE), z.div_euclid(SQUARE));
        let cells = match *last {
            Some((at, cells)) if at == square => cells,
            _ => {
                let cells = self.owners.get(&square).map(|slot| {
                    let new = || (0..SQUARE * SQUARE).map(|_| AtomicU32::new(UNASKED));
                    &slot.get_or_init(|| new().collect())[..]
                });
                *last = Some((square, cells));
                cells
            }
        }?;
        let cell = &cells[(z.rem_euclid(SQUARE) * SQUARE + x.rem_euclid(SQUARE)) as usize];
        // Every thread works out the same answer, so no order is needed.
        match cell.load(Ordering::Relaxed) {
            UNASKED => {
                let owner = self.owner_of(x, z);
                cell.store(owner.unwrap_or(NOBODY), Ordering::Relaxed);
                owner
            }
            owner => Some(owner).filter(|&o| o != NOBODY),
        }
    }

    fn owner_of(&self, x: i32, z: i32) -> Option<u32> {
        let square = (x.div_euclid(SQUARE), z.div_euclid(SQUARE));
        let p = (f64::from(x), f64::from(z));
        let mut close: [(f64, u32); 2] = [(f64::MAX, 0); 2];
        for &i in self.near.get(&square)? {
            let far = self.lots[i as usize].beyond_to(p, SEAM + 1.0);
            if far <= 0.0 {
                return Some(i);
            }
            if far > SEAM + 1.0 {
                continue;
            }
            if far < close[0].0 {
                close = [(far, i), close[0]];
            } else if far < close[1].0 {
                close[1] = (far, i);
            }
        }
        // What is left between two plots goes to the nearer one.
        (close[0].0 <= SEAM && close[1].0 <= SEAM + 1.0).then_some(close[0].1)
    }

    /// Notes the next lot to be pushed in the squares round its building.
    fn index_round(&mut self, lot: &Lot) {
        let n = self.lots.len() as u32;
        let walls = [
            lot.at(lot.u.0, lot.v.0),
            lot.at(lot.u.1, lot.v.0),
            lot.at(lot.u.1, lot.v.1),
            lot.at(lot.u.0, lot.v.1),
        ];
        for q in squares(&walls, CLOSE) {
            self.round.entry(q).or_default().push(n);
        }
    }

    /// The building a cell is nearest to, up to `CLOSE` off.
    pub fn close(&self, x: i32, z: i32) -> Option<Close> {
        let p = (f64::from(x), f64::from(z));
        let is_store = |lot: &Lot| {
            matches!(lot.look.usage, Use::Shop | Use::Hall)
                && (lot.u.1 - lot.u.0) * (lot.v.1 - lot.v.0) >= STORE
        };
        let mut store = false;
        let mut best: Option<(f64, &Lot, P)> = None;
        for &i in self
            .round
            .get(&(x.div_euclid(SQUARE), z.div_euclid(SQUARE)))?
        {
            let lot = &self.lots[i as usize];
            let (u, v) = (dot(p, lot.along), dot(p, lot.out));
            let du = (lot.u.0 - u).max(u - lot.u.1).max(0.0);
            let dv = (lot.v.0 - v).max(v - lot.v.1).max(0.0);
            // Most are too far along one side alone, or straight before one.
            let least = du.max(dv);
            let nearer = best.is_none_or(|b| least < b.0);
            if least > CLOSE || !nearer && (store || !is_store(lot)) {
                continue;
            }
            let far = if du == 0.0 || dv == 0.0 {
                least
            } else {
                du.hypot(dv)
            };
            store |= far <= CLOSE && is_store(lot);
            if far <= CLOSE && best.is_none_or(|b| far < b.0) {
                best = Some((far, lot, (u, v)));
            }
        }
        best.map(|(far, lot, (u, v))| Close {
            id: lot.id,
            look: lot.look,
            far,
            u,
            v,
            store: store && (is_store(lot) || far > OFF_HOUSES),
        })
    }

    pub fn of(&self, id: u64) -> Option<Plot<'_>> {
        let index = *self.of.get(&id)?;
        Some(Plot { plots: self, index })
    }

    /// Whether a building stands on the plot of another.
    pub fn is_annex(&self, id: u64) -> bool {
        self.annexes.contains(&id)
    }
}

impl Found {
    fn of(e: &ProcessedElement, ways: &Ways, scale: f64) -> Option<Self> {
        let tags = e.tags();
        if is_underground_building(tags) {
            return None;
        }
        let look = super::of(tags, built_as(e))?;
        let rings: Vec<Vec<P>> = match crate::models_3d::footprint::whole_ring(tags) {
            Some(r) => vec![r.iter().map(|p| (p[0], p[1])).collect()],
            None => levels_around::rings(e)
                .iter()
                .map(|r| r.iter().map(|n| (f64::from(n.x), f64::from(n.z))).collect())
                .collect(),
        };
        let area = |r: &Vec<P>| {
            // From the first corner: products of whole coordinates lose the small digits.
            let o = *r.first().unwrap_or(&(0.0, 0.0));
            let cross = |w: &[P]| (w[0].0 - o.0) * (w[1].1 - o.1) - (w[1].0 - o.0) * (w[0].1 - o.1);
            r.windows(2).map(cross).sum::<f64>().abs() / 2.0
        };
        let total: f64 = rings.iter().map(area).sum();
        // The ways of one long outline come in pieces; of several buildings the largest speaks.
        let mut ring = if rings.iter().all(|r| r.first() == r.last()) {
            rings
                .into_iter()
                .max_by(|a, b| area(a).total_cmp(&area(b)))?
        } else {
            rings.concat()
        };
        if ring.len() < 3 {
            return None;
        }
        if ring.first() != ring.last() {
            ring.push(ring[0]);
        }
        let name = tags.get("addr:street").map_or(0, |s| name_key(s));
        let street = ways.nearest(&ring, Way::Street, STREET_M * scale, name);
        let lane = ways.nearest(&ring, Way::Lane, 12.0 * scale, 0);
        // A house behind others fronts the way that leads to it.
        let fronted = match (street, lane) {
            (Some(s), Some(l)) if s.far > FRONTING_M * scale && l.far < s.far => Some(l),
            (s, l) => s.or(l),
        };
        let axis = axis_of(&ring);
        let turns = [
            axis,
            (-axis.1, axis.0),
            (-axis.0, -axis.1),
            (axis.1, -axis.0),
        ];
        let to = fronted
            .filter(|n| n.far >= 0.5)
            .map_or(axis, |n| unit((n.way.0 - n.own.0, n.way.1 - n.own.1)));
        let out = turns
            .into_iter()
            .max_by(|a, b| dot(*a, to).total_cmp(&dot(*b, to)))?;
        let along = (-out.1, out.0);
        let span = |d: P| {
            ring.iter().fold((f64::MAX, f64::MIN), |s, &p| {
                let v = dot(p, d);
                (s.0.min(v), s.1.max(v))
            })
        };
        let (u, v) = (span(along), span(out));
        let kind = tags.get("building").map_or("yes", String::as_str);
        // Land the studies do not cut into plots has a width of none.
        let shared = look.place == Place::Estate
            || look.range(Field::YardPlotWidth) == Some((0, 0))
            || look.usage == Use::Civic
            || (look.usage == Use::Flats && total > 900.0 * scale * scale);
        Some(Self {
            lot: Lot {
                id: built_as(e),
                role: if shared { Role::Shared } else { Role::Main },
                look,
                out,
                along,
                u,
                v,
                street: fronted.map(|n| dot(n.way, out)),
                reach: [0.0; 4],
                lines: Vec::new(),
            },
            ring,
            area: total,
            far: fronted.map_or(f64::MAX, |n| n.far),
            typed: !matches!(kind, "yes" | "residential"),
            address: tags.contains_key("addr:housenumber"),
            lane: lane.is_some_and(|l| l.far <= 6.0 * scale),
        })
    }

    fn fronts(&self, scale: f64) -> bool {
        self.far <= FRONTING_M * scale
    }

    /// Nothing says that it is more than an outbuilding.
    fn small(&self, scale: f64) -> bool {
        !self.typed && !self.address && self.area < 60.0 * scale * scale
    }

    /// Whether it stands on the plot of `host`: behind it with no way of its own, or a garage
    /// beside it. Only houses at the street take others in, and of those at the street only the
    /// small are taken in, so no answer waits for another.
    fn stands_with(&self, host: &Self, scale: f64) -> bool {
        let m = |v: f64| v * scale;
        let main = |f: &Self| f.lot.role == Role::Main;
        if self.lot.id == host.lot.id
            || !main(self)
            || !main(host)
            || !host.fronts(scale)
            || host.small(scale)
        {
            return false;
        }
        let (own, h) = (&self.lot, &host.lot);
        let mid = own.middle();
        let (u, v) = (dot(mid, h.along), dot(mid, h.out));
        let beside = (h.u.0 - u).max(u - h.u.1).max(0.0);
        if self.fronts(scale) {
            return self.small(scale)
                && self.area < 0.45 * host.area
                && beside <= m(9.0)
                && v < h.v.1 + m(3.0);
        }
        let behind = h.v.0 - own.span(h.out).1;
        !self.lane && beside <= m(4.0) && behind <= m(22.0) && v < h.v.0
    }

    fn wish(&self, ways: &Ways, scale: f64) -> [f64; 4] {
        let lot = &self.lot;
        let m = |v: f64| v * scale;
        if lot.role != Role::Main {
            return [m(4.0); 4];
        }
        let Some(street) = lot.street else {
            return [m(8.0); 4];
        };
        let (width, depth) = usual_plot(lot.look.place, lot.look.usage);
        let mut rng = element_rng(lot.id ^ 0x7A2D_0000_0000_0011);
        // The plots of one street were cut to one depth.
        let mid = lot.middle();
        let mut of_street = element_rng(district_seed(mid.0 as i32, mid.1 as i32, scale));
        let drawn = |field: Field, usual: P, at: f64| {
            let kit = lot.look.range(field);
            let (lo, hi) = kit.map_or(usual, |k| (f64::from(k.0), f64::from(k.1)));
            m(lo + (hi - lo) * at)
        };
        let width = drawn(Field::YardPlotWidth, width, rng.random_range(0.0..1.0));
        let depth = drawn(
            Field::YardPlotDepth,
            depth,
            of_street.random_range(0.0..1.0),
        );
        let side = ((width - (lot.u.1 - lot.u.0)) / 2.0).clamp(m(3.0), m(24.0));
        let front = (street - lot.v.1 + 1.0).clamp(1.0, m(FAR_M));
        let back = (depth - (street - lot.v.0)).clamp(m(4.0), m(DEEP_M));
        let mut reach = [side, side, back, front];
        // Up to a street on any other side.
        let half = |s: P| (s.1 - s.0) / 2.0;
        for (n, d, past, spare) in [
            (LOW, (-lot.along.0, -lot.along.1), half(lot.u), CORNER_M),
            (HIGH, lot.along, half(lot.u), CORNER_M),
            (BACK, (-lot.out.0, -lot.out.1), half(lot.v), SLIVER_M),
        ] {
            let far = past + reach[n] + m(spare);
            // A lane may be a drive of its own, so it only draws the border outward.
            let lane = || {
                let t = ways.ahead(lot.middle(), d, far, Way::Lane)?;
                (n != BACK && t > past + reach[n]).then_some(t)
            };
            let street = ways.ahead(lot.middle(), d, far, Way::Street);
            if let Some(t) = street.or_else(lane) {
                let most = if n == BACK { DEEP_M } else { FAR_M };
                reach[n] = (t - past + 1.0).clamp(1.0, m(most));
            }
        }
        reach
    }
}

/// The line between two plots: its direction from the first to the second, where along that it
/// lies, and the gap between the two buildings.
struct Line {
    d: P,
    at: f64,
    gap: f64,
}

fn between(a: &Lot, b: &Lot, scale: f64) -> Option<Line> {
    let m = |v: f64| v * scale;
    let gap = |d: P| {
        let (s, t) = (a.span(d), b.span(d));
        (t.0 - s.1).max(s.0 - t.1)
    };
    let (ma, mb) = (a.middle(), b.middle());
    let to = (mb.0 - ma.0, mb.1 - ma.1);
    let toward = |d: P| if dot(d, to) < 0.0 { (-d.0, -d.1) } else { d };
    let half = |d: P| (a.span(d).1 + b.span(d).0) / 2.0;
    let facing = dot(a.out, b.out);
    // Neighbours on one street: the line runs square to it, whatever stands farther back.
    if facing > 0.85 && a.street.is_some() && b.street.is_some() {
        let d = toward(unit((a.along.0 + b.along.0, a.along.1 + b.along.1)));
        let out = unit((a.out.0 + b.out.0, a.out.1 + b.out.1));
        let gap = gap(d);
        if gap >= m(-3.0) && (a.span(out).1 - b.span(out).1).abs() <= m(20.0) {
            let line = Line {
                d,
                at: half(d),
                gap,
            };
            return (gap <= m(2.0 * FAR_M)).then_some(line);
        }
    }
    // Else square to the side on which the two stand farthest apart.
    let mut best = (f64::MIN, a.out);
    for d in [a.out, a.along, b.out, b.along] {
        let g = gap(d);
        if g > best.0 + 0.01 {
            best = (g, d);
        }
    }
    let (g, d) = best;
    if g > m(2.0 * DEEP_M) {
        return None;
    }
    // Back to back: one line for the whole row, in the middle between the two streets.
    let back = facing < -0.85 && dot(d, a.out).abs() > 0.8;
    let d = if back {
        toward(unit((a.out.0 - b.out.0, a.out.1 - b.out.1)))
    } else {
        toward(d)
    };
    let (ea, eb) = (a.span(d).1, b.span(d).0);
    let streets = a.street.zip(b.street).filter(|_| back).map(|(sa, sb)| {
        let on = |l: &Lot, s: f64| dot(l.at(l.u.0.midpoint(l.u.1), s), d);
        (on(a, sa) + on(b, sb)) / 2.0
    });
    let share = match (a.role, b.role) {
        // Shared ground gives way.
        (Role::Main, Role::Shared) => 0.7,
        (Role::Shared, Role::Main) => 0.3,
        _ => 0.5,
    };
    let at = streets
        .filter(|s| (ea + m(3.0)..=eb - m(3.0)).contains(s))
        .unwrap_or(ea + (eb - ea) * share);
    Some(Line { d, at, gap: g })
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    fn way(id: u64, tags: &[(&str, &str)], at: &[(i32, i32)]) -> ProcessedElement {
        let node = |(i, &(x, z)): (usize, &(i32, i32))| ProcessedNode {
            id: id * 100 + i as u64,
            tags: Default::default(),
            x,
            z,
        };
        ProcessedElement::Way(ProcessedWay {
            id,
            nodes: at.iter().enumerate().map(node).collect(),
            tags: tags.iter().map(|&(k, v)| (k.into(), v.into())).collect(),
        })
    }

    /// Style 0, a suburb, no age, a house.
    pub(in super::super) const HOUSE: (&str, &str) = (TAG, "0 3 4 0 ro");

    fn house(id: u64, x: i32, z: i32, w: i32, d: i32) -> ProcessedElement {
        let ring = [(x, z), (x + w, z), (x + w, z + d), (x, z + d), (x, z)];
        way(id, &[("building", "house"), HOUSE], &ring)
    }

    fn street(id: u64, a: (i32, i32), b: (i32, i32)) -> ProcessedElement {
        way(id, &[("highway", "residential")], &[a, b])
    }

    /// Two streets 80 apart, a row of houses on either.
    pub(in super::super) fn block((x, z): (i32, i32), first: u64) -> Vec<ProcessedElement> {
        let mut all = vec![
            street(first + 1, (x - 20, z), (x + 140, z)),
            street(first + 2, (x - 20, z + 80), (x + 140, z + 80)),
        ];
        for i in 0..6 {
            let dx = i as i32 * 20;
            all.push(house(first + 10 + i, x + dx, z + 9, 10, 9));
            all.push(house(first + 20 + i, x + dx + 4, z + 62, 11, 9));
        }
        all
    }

    fn plots(elements: &[ProcessedElement]) -> Plots {
        Plots::collect(elements, 1.0, |_| false)
    }

    fn on(p: &Plots, x: i32, z: i32) -> Option<u64> {
        p.owner(x, z).map(|i| p.lots[i as usize].id)
    }

    #[test]
    fn a_block_is_divided_square_to_its_streets() {
        let p = plots(&block((0, 0), 0));
        assert_eq!(p.lots.len(), 12);
        // The line runs halfway between the walls, from the street to the middle of the block.
        for z in 4..38 {
            assert_eq!(
                (on(&p, 34, z), on(&p, 36, z)),
                (Some(11), Some(12)),
                "z {z}"
            );
        }
        for x in 5..110 {
            let (near, far) = (on(&p, x, 38), on(&p, x, 42));
            assert!(near.is_some_and(|i| i < 20), "x {x}: {near:?}");
            assert!(far.is_some_and(|i| i >= 20), "x {x}: {far:?}");
        }
    }

    /// A piece of a job knows only what lies near it, and in another order.
    #[test]
    fn a_piece_of_the_map_divides_the_land_as_the_whole_does() {
        for (x0, z0) in [(0, 0), (-16_000_003, -8_000_001), (16_000_001, 7_999_999)] {
            let all: Vec<_> = (0..4)
                .flat_map(|k| block((x0, z0 + 80 * k), 1000 * k as u64))
                .collect();
            let known = |e: &&ProcessedElement| match e {
                ProcessedElement::Way(w) => w.nodes.iter().any(|n| n.z <= z0 + 100 + 130),
                _ => false,
            };
            let near: Vec<_> = all.iter().rev().filter(known).cloned().collect();
            assert!(near.len() < all.len());
            let (whole, piece) = (plots(&all), plots(&near));
            for x in x0 - 20..x0 + 140 {
                for z in z0..z0 + 100 {
                    assert_eq!(on(&whole, x, z), on(&piece, x, z), "{x} {z}");
                }
            }
        }
    }

    /// Every field is a whole rectangle on the village's land, and a piece of a job lays out the
    /// same ones.
    #[test]
    fn fields_have_straight_sides_and_do_not_hang_on_the_piece() {
        let village = |mut e: ProcessedElement| {
            if let ProcessedElement::Way(w) = &mut e {
                let tag = w.tags.entry(TAG.into());
                tag.and_modify(|t| *t = "0 4 2 0 ro".into());
            }
            e
        };
        let all: Vec<_> = (0..4)
            .flat_map(|k| block((0, 80 * k), 1000 * k as u64))
            .map(village)
            .collect();
        let known = |e: &&ProcessedElement| match e {
            ProcessedElement::Way(w) => w.nodes.iter().any(|n| n.z <= 100 + 96),
            _ => false,
        };
        let near: Vec<_> = all.iter().rev().filter(known).cloned().collect();
        assert!(near.len() < all.len());
        let (whole, piece) = (plots(&all), plots(&near));
        let at = |p: &Plots, x, z| p.field(x, z).map(|f| (f.id, f.roll, f.across, f.deep));
        let mut cells = 0;
        for (x, z) in (-60..180).flat_map(|x| (0..100).map(move |z| (x, z))) {
            assert_eq!(at(&whole, x, z), at(&piece, x, z), "{x} {z}");
            cells += i32::from(whole.field(x, z).is_some());
        }
        assert!(cells > 1000, "{cells}");
        for f in &whole.fields {
            let lot = &whole.lots[f.lot as usize];
            let corner = |a: f64, b: f64| lot.at(f.at.0 + a * f.side.0, f.at.1 + b * f.side.1);
            let close = |p: P| whole.close(p.0.round() as i32, p.1.round() as i32);
            assert_eq!(close(corner(0.5, 0.5)).map(|c| c.id), Some(lot.id));
            for (a, b) in [(0.02, 0.02), (0.98, 0.02), (0.02, 0.98), (0.98, 0.98)] {
                assert!(close(corner(a, b)).is_some(), "it runs out of the village");
            }
        }
    }

    #[test]
    fn a_building_behind_the_house_stands_on_its_plot() {
        let mut all = block((0, 0), 0);
        let ring = [(21, 24), (28, 24), (28, 32), (21, 32), (21, 24)];
        all.push(way(50, &[("building", "yes"), HOUSE], &ring));
        let p = plots(&all);
        assert!(p.is_annex(50) && p.of(50).is_none());
        assert_eq!(on(&p, 24, 28), Some(11));
        // With a drive of its own it is a house behind another.
        let drive = [(33, 0), (33, 28), (30, 28)];
        all.push(way(51, &[("highway", "service")], &drive));
        assert!(!plots(&all).is_annex(50));
    }

    #[test]
    fn plots_never_overlap_however_the_houses_stand() {
        let mut rng = element_rng(77);
        for round in 0..20 {
            let mut all = vec![
                street(1, (0, 0), (200, 30)),
                street(2, (0, 0), (20, 200)),
                street(3, (20, 200), (210, 190)),
            ];
            for i in 0..25 {
                let mut r = |a: i32, b: i32| rng.random_range(a..b);
                all.push(house(10 + i, r(5, 180), r(10, 180), r(6, 18), r(6, 18)));
            }
            let p = plots(&all);
            for x in (0..210).step_by(3) {
                for z in (0..210).step_by(3) {
                    let at = (f64::from(x), f64::from(z));
                    let held = p
                        .lots
                        .iter()
                        .filter(|l| l.beyond_to(at, 0.0) <= 0.0)
                        .count();
                    assert!(held <= 1, "round {round}: {held} plots at {x} {z}");
                }
            }
        }
    }
}
