//! Waterfalls, weirs and dams (`--regional-style on`).
//!
//! The height data smears a fall over many metres. `gather` puts the drop back at one brink in
//! the ground, before any water is laid; `curtains` hangs the falling water in front of it in the
//! finished blocks, in the states the game itself settles on, so nothing moves on a block update.

use crate::block_definitions::*;
use crate::bresenham::bresenham_line;
use crate::coordinate_system::cartesian::{XZBBox, XZPoint};
use crate::element_processing::waterways::{channel_walk, is_channel, ChannelShape};
use crate::floodfill_cache::CoordinateBitmap;
use crate::ground::Ground;
use crate::land_cover::osm_land_override::{
    fill_rings, get_bit, mapped_water_areas, stamp_line, GridMap,
};
use crate::land_cover::{coord_hash, LandCoverData, LC_BARE, LC_WATER};
use crate::osm_parser::{ProcessedElement, ProcessedNode};
use crate::water_depth::bed::noise;
use crate::world_editor::WorldEditor;
use rayon::prelude::*;

/// How far a cell of a smeared fall looks for its upper and lower end, in blocks. With the land
/// beside it well inside the 96 blocks every job sees past its edge.
const REACH: usize = 40;
/// Longest slope over falling cells that is one drop, and the same at a mapped fall.
const WHOLE: usize = 56;
const REACH_SITE: usize = 128;
/// How far on from there a long slope runs out.
const TOE: usize = 24;
/// How far off the shape it is mapped with the slope of a fall may begin.
const SITE_ROOM: i32 = 12;
/// Fewer level cells than this on the slope of a mapped fall are not the pool at its foot.
const PUDDLE: usize = 300;
/// Rounds in which level water between falling cells joins them.
const GAP: usize = 4;
/// How far up its drop the brink of a fall mapped as an area lies: the heights go down from there
/// over its boulders. That of any other is the middle of the smear.
const BRINK_SITE: f32 = 0.88;
/// How far around the edge of a brink is made smooth.
const SMOOTH: i32 = 4;
/// How far around the levels over a brink are counted.
const CREST_ROOM: i32 = 12;
/// How high the ledges of a long slope are.
const LEDGE: f32 = 7.0;
const BROOK_LEDGE: f32 = 3.0;
/// How far the foot of a fall is one pool, near a mapped one and else, and most its heights stand
/// over it.
const FOOT_SITE: i32 = 90;
const FOOT: i32 = 20;
const FOOT_RISE: f32 = 8.0;
/// How high the steps from pool to pool are down a gorge.
const TERRACE: f32 = 4.0;
/// Least drop with boulders, and how far from the falling water they begin.
const BOULDERS: f32 = 12.0;
const CLEAR: i32 = 2;
/// How much of the drop the heights still stand over the pool where its foot is a slope of rock,
/// and how far from the banks stones lie.
const TALUS: f32 = 0.66;
const BANK_STONES: i32 = 4;
/// How high the pools on such a slope lie one over the other.
const SHELF: i32 = 3;
/// Cells either way the slope of a water surface is measured over.
const WINDOW: i32 = 8;
/// Shortest run of water a slope is read from, and how far around a brink levels are kept.
const LEAST_RUN: i32 = 4;
const BRINK: i32 = 4;
/// Least slope of a falling surface and least drop gathered; the second pair near a mapped fall.
const FALLING: (f32, f32) = (0.1, 3.0);
/// A brook that only runs down a hillside keeps its small steps.
const FALLING_STREAM: (f32, f32) = (0.3, 3.0);
const FALLING_MAPPED: (f32, f32) = (0.06, 1.5);
/// The same of a brook over a rock face.
const CLIFFS: (f32, f32) = (1.5, 8.0);
/// How far a mapped fall reaches.
const MAPPED_REACH: i32 = 40;
/// And how far around it no water is a lake.
const NO_LAKE: i32 = 160;
/// How far from a road a brook is left alone.
const ROAD_ROOM: i32 = 8;
/// Half the ground a road takes.
const ROAD_HALF: i32 = 5;
/// Water this wide is no brook.
const BROOK: i32 = 14;
/// How much steeper the drop gets.
const SHARPEN: f32 = 12.0;
/// How far beside the water the cliff follows.
const CLIFF: i32 = 12;
/// Most ground a lake is cut into where its outline runs up the bank.
const LAKE_CUT: f32 = 40.0;
/// How wide its bank is where the land beside it lies lower.
const LAKE_BANK: i32 = 3;
/// Widest and highest bump of the heights in a river.
const HUMP: i32 = 48;
const HUMP_CUT: f32 = 12.0;
/// How far either side of a mapped line across the water the drop is gathered at it.
const LINE_REACH: i32 = 16;
/// Half the thickness of a dam mapped as a line.
const DAM_HALF: i32 = 3;
/// How far a dam looks for its reservoir, and how high its crest stands over it.
const DAM_REACH: i32 = 12;
/// Half the length of the row of gates.
const GATE_REACH: i32 = 6;
/// How wide the crest of one mapped as an area is.
const CREST: i32 = 4;
/// How far its wall is smeared over the valley below.
const FOOT_REACH: i32 = 24;
/// And how far the sloping face of a high dam goes down.
const FACE_REACH: i32 = 56;
const FREEBOARD: f32 = 2.0;

/// What `gather` made, in blocks from the area's corner.
pub struct Falls {
    /// Columns at a brink: their water keeps its own level (`Ground::water_level`).
    pub brinks: CoordinateBitmap,
    /// The columns of dams.
    pub dams: CoordinateBitmap,
    /// Those of their gates.
    pub gates: CoordinateBitmap,
    /// The boulders at the foot of falls.
    pub rocks: CoordinateBitmap,
    /// How white the water there is, 0 to 255.
    pub white: fnv::FnvHashMap<(i32, i32), u8>,
}

fn tag<'a>(e: &'a ProcessedElement, key: &str) -> Option<&'a str> {
    e.tags().get(key).map(String::as_str)
}

fn lines<'a>(
    elements: &'a [ProcessedElement],
    of: impl Fn(&ProcessedElement) -> bool + 'a,
) -> impl Iterator<Item = &'a [ProcessedNode]> + 'a {
    elements
        .iter()
        .filter(move |e| of(e))
        .filter_map(|e| match e {
            ProcessedElement::Way(way) if way.nodes.len() > 1 => Some(way.nodes.as_slice()),
            _ => None,
        })
}

/// A cell beside a line: how far from it, on which side, and the way straight there from it.
struct Beside {
    x: i32,
    z: i32,
    far: f32,
    side: bool,
    away: (f32, f32),
}

/// Where (x, z) lies beside the line. None past the ends: ground beyond them is neither above
/// nor below the line.
fn beside(nodes: &[ProcessedNode], x: i32, z: i32) -> Option<Beside> {
    let mut best: Option<(Beside, bool)> = None;
    let last = nodes.len() - 2;
    for (k, pair) in nodes.windows(2).enumerate() {
        let (ax, az) = (pair[0].x as f32, pair[0].z as f32);
        let (dx, dz) = (pair[1].x as f32 - ax, pair[1].z as f32 - az);
        let (px, pz) = (x as f32 - ax, z as f32 - az);
        let len = dx * dx + dz * dz;
        if len == 0.0 {
            continue;
        }
        let t = (px * dx + pz * dz) / len;
        let past = (k == 0 && t < 0.0) || (k == last && t > 1.0);
        let t = t.clamp(0.0, 1.0);
        let away = (px - t * dx, pz - t * dz);
        let far = away.0.hypot(away.1);
        if best.as_ref().is_none_or(|b| far < b.0.far) {
            best = Some((
                Beside {
                    x,
                    z,
                    far,
                    side: dx * pz - dz * px > 0.0,
                    away,
                },
                past,
            ));
        }
    }
    best.filter(|b| !b.1).map(|b| b.0)
}

/// The value a `part`th of them lies under.
fn quantile(mut v: Vec<f32>, part: usize) -> Option<f32> {
    v.sort_unstable_by(f32::total_cmp);
    v.get(v.len() / part).copied()
}

/// Share of the drop left at share `t` of it, with the drop gathered in the middle.
fn sharpen(t: f32) -> f32 {
    ((t - 0.5) * SHARPEN + 0.5).clamp(0.0, 1.0)
}

/// What becomes of a falling cell.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Stays,
    /// It goes to the level above or below its one brink.
    Drop,
    /// A slope too long for one brink comes down in ledges.
    Ledges,
}

/// The ends of the slope a falling cell lies on.
#[derive(Clone, Copy)]
struct Ends {
    up: f32,
    down: f32,
    /// The level water above and below: how far off, and its height.
    above: Option<(u16, f32)>,
    below: Option<(u16, f32)>,
}

impl Ends {
    /// How far up the drop height `h` lies.
    fn share(&self, h: f32) -> f32 {
        let (up, down) = self.levels().unwrap_or((self.up, self.down));
        (h - down) / (up - down).max(0.01)
    }

    fn levels(&self) -> Option<(f32, f32)> {
        Some((self.above?.1, self.below?.1))
    }
}

/// Most the heights of one pool differ under a fall of `drop` blocks, in spray and foam.
fn pool_noise(drop: f32) -> f32 {
    (drop * 0.15).max(1.5)
}

/// The water at the foot of falls: x, z, its level, how white it is, and the boulder on it.
#[derive(Default)]
struct Foot {
    cells: Vec<(i32, i32, f32, f32, i32)>,
}

/// How high a boulder stands at world column (x, z), 0 for none: rounded stones of any size, in
/// groups with gaps, `share` of them on open ground, up to `most` high.
fn boulder(x: i32, z: i32, share: f32, most: f32) -> i32 {
    const CELL: i32 = 5;
    let mut top = 0.0f32;
    let (cx, cz) = (x.div_euclid(CELL), z.div_euclid(CELL));
    for gz in cz - 1..=cz + 1 {
        for gx in cx - 1..=cx + 1 {
            let part = |n: i32| (coord_hash(gx * 5 + n, gz * 7 - n * 3) % 1000) as f32 / 1000.0;
            let (px, pz) = (
                (gx as f32 + part(1)) * CELL as f32,
                (gz as f32 + part(2)) * CELL as f32,
            );
            let group = noise(f64::from(px), f64::from(pz), 26.0, 0xb0) as f32;
            if part(3) > share + group * 2.2 {
                continue;
            }
            let size = 1.1 + part(4).powi(4) * 4.4;
            let (dx, dz) = (x as f32 - px, z as f32 - pz);
            // Longer one way than the other, at any angle.
            let (sin, cos) = (part(5) * std::f32::consts::PI).sin_cos();
            let (along, across) = (dx * cos + dz * sin, dz * cos - dx * sin);
            let d = ((along / size).powi(2) + (across / (size * 0.72)).powi(2)).sqrt();
            if d < 1.0 {
                top = top.max((1.0 - d * d).sqrt() * (size * 0.95).min(most) + 0.3);
            }
        }
    }
    top.round() as i32
}

struct Grid<'a> {
    heights: &'a mut [Vec<f32>],
    lc: &'a mut LandCoverData,
    width: i32,
    height: i32,
    min: (i32, i32),
    /// Streams mapped as a line, which are no land cover water where they are steep.
    streams: CoordinateBitmap,
    /// Water mapped as an area, the same, and the part of it that stands still.
    areas: Vec<u64>,
    lakes: Vec<u64>,
    /// Falls mapped as an area, from the brink to the end of their boulders.
    sites: Vec<u64>,
    /// The roads on the ground, which keep it whatever water is mapped over them, and all that
    /// lies near one.
    roads: (Vec<u64>, Vec<u64>),
}

impl Grid<'_> {
    fn inside(&self, x: i32, z: i32) -> bool {
        (0..self.width).contains(&x) && (0..self.height).contains(&z)
    }
    fn h(&self, x: i32, z: i32) -> f32 {
        self.heights[z as usize][x as usize]
    }
    fn wet(&self, x: i32, z: i32) -> bool {
        self.inside(x, z)
            && !get_bit(&self.roads.0, (z * self.width + x) as usize)
            && (self.lc.grid[z as usize][x as usize] == LC_WATER
                || self.streams.contains(x, z)
                || get_bit(&self.areas, (z * self.width + x) as usize))
            && self.h(x, z).is_finite()
    }
    /// The grid cells within `reach` of the line.
    fn around(&self, nodes: &[ProcessedNode], reach: i32) -> Vec<Beside> {
        let xs = || nodes.iter().map(|n| n.x - self.min.0);
        let zs = || nodes.iter().map(|n| n.z - self.min.1);
        let lo = |v: Option<i32>| (v.unwrap_or(0) - reach).max(0);
        let hi = |v: Option<i32>, n: i32| (v.unwrap_or(0) + reach).min(n - 1);
        let (x0, x1) = (lo(xs().min()), hi(xs().max(), self.width));
        let (z0, z1) = (lo(zs().min()), hi(zs().max(), self.height));
        (z0..=z1)
            .into_par_iter()
            .flat_map_iter(|z| (x0..=x1).map(move |x| (x, z)))
            .filter_map(|(x, z)| {
                let at = beside(nodes, x + self.min.0, z + self.min.1)?;
                (at.far <= reach as f32).then_some(Beside { x, z, ..at })
            })
            .collect()
    }

    /// Steepest slope of the water surface over up to `WINDOW` wet cells either way.
    fn slope(&self, x: i32, z: i32) -> f32 {
        let mut steepest = 0.0f32;
        for (dx, dz) in [(1, 0), (0, 1), (1, 1), (1, -1)] {
            let end = |s: i32| {
                let on = |k: &i32| self.wet(x + s * k * dx, z + s * k * dz);
                (1..=WINDOW).take_while(on).last().unwrap_or(0)
            };
            let (a, b) = (end(1), end(-1));
            if a + b < LEAST_RUN {
                continue;
            }
            let drop = self.h(x + a * dx, z + a * dz) - self.h(x - b * dx, z - b * dz);
            let run = (a + b) as f32 * if dx * dz != 0 { 1.414 } else { 1.0 };
            steepest = steepest.max(drop.abs() / run);
        }
        steepest
    }

    /// Whether the water is a brook here, no wider than `BROOK` one way across.
    fn narrow(&self, x: i32, z: i32) -> bool {
        let run = |dx: i32, dz: i32| {
            let on = |k: &i32| self.wet(x + k * dx, z + k * dz);
            (1..BROOK).take_while(on).count() + (1..BROOK).map(|k| -k).take_while(on).count() + 1
        };
        run(1, 0).min(run(0, 1)) < BROOK as usize
    }

    /// Level water, as a pool between two steps, which keeps its place.
    fn pool(&self, x: i32, z: i32) -> bool {
        let (mut lo, mut hi) = (f32::INFINITY, f32::NEG_INFINITY);
        for dz in -2..=2 {
            for dx in -2..=2 {
                if self.wet(x + dx, z + dz) {
                    let h = self.h(x + dx, z + dz);
                    (lo, hi) = (lo.min(h), hi.max(h));
                }
            }
        }
        hi - lo < 0.3
    }

    /// The cells of falling water: the steep ones, those of a fall mapped as an area, and what
    /// little level water lies between them.
    fn falling_cells(&self, limits: &(dyn Fn(i32, i32) -> (f32, f32) + Sync)) -> Vec<(i32, i32)> {
        let mut is = vec![false; (self.width * self.height) as usize];
        is.par_iter_mut().enumerate().for_each(|(i, is)| {
            let (x, z) = (i as i32 % self.width, i as i32 / self.width);
            *is = self.wet(x, z)
                && (get_bit(&self.sites, i)
                    || self.slope(x, z) >= limits(x, z).0 && !self.pool(x, z));
        });
        if !is.contains(&true) {
            return Vec::new();
        }
        for _ in 0..GAP {
            let more: Vec<usize> = (0..is.len())
                .into_par_iter()
                .filter(|&i| {
                    let (x, z) = (i as i32 % self.width, i as i32 / self.width);
                    let on = |c: &&(i32, i32)| {
                        self.inside(x + c.0, z + c.1)
                            && is[((z + c.1) * self.width + x + c.0) as usize]
                    };
                    !is[i] && EIGHT.iter().filter(on).count() >= 5 && self.wet(x, z)
                })
                .collect();
            more.into_iter().for_each(|i| is[i] = true);
        }
        let at = |i: usize| (i as i32 % self.width, i as i32 / self.width);
        (0..is.len()).filter(|&i| is[i]).map(at).collect()
    }

    /// Puts the smeared drops at one brink. Gives the falling cells, and what lies at their feet.
    /// `cliffs`: only where a brook goes over a rock face, which then is one drop on its slope.
    fn gather_falls(
        &mut self,
        near_mapped: &CoordinateBitmap,
        cliffs: bool,
    ) -> (Vec<(i32, i32)>, Foot) {
        let limits = |x: i32, z: i32| {
            if cliffs {
                if self.narrow(x, z) {
                    CLIFFS
                } else {
                    (f32::INFINITY, f32::INFINITY)
                }
            } else if self.narrow(x, z) {
                FALLING_STREAM
            } else if near_mapped.contains(x, z) {
                FALLING_MAPPED
            } else {
                FALLING
            }
        };
        let faces = self.falling_cells(&limits);
        if faces.is_empty() {
            return Default::default();
        }
        let mut index = fnv::FnvHashMap::default();
        for (k, &c) in faces.iter().enumerate() {
            index.insert(c, k);
        }
        let beside: Vec<[u32; 8]> = faces
            .par_iter()
            .map(|&(x, z)| {
                EIGHT.map(|(dx, dz)| index.get(&(x + dx, z + dz)).map_or(NONE, |&j| j as u32))
            })
            .collect();
        // The slope at a fall mapped with its shape is one drop however long.
        let mut sited: Vec<bool> = faces
            .par_iter()
            .map(|&(x, z)| {
                near_mapped.contains(x, z) && !self.narrow(x, z)
                    || (-SITE_ROOM..=SITE_ROOM).step_by(4).any(|dz| {
                        (-SITE_ROOM..=SITE_ROOM).step_by(4).any(|dx| {
                            self.inside(x + dx, z + dz)
                                && get_bit(&self.sites, ((z + dz) * self.width + x + dx) as usize)
                        })
                    })
            })
            .collect();
        if sited.contains(&true) {
            for _ in 0..REACH_SITE {
                let on = |j: &u32| *j != NONE && sited[*j as usize];
                sited = (0..faces.len())
                    .into_par_iter()
                    .map(|k| sited[k] || beside[k].iter().any(on))
                    .collect();
            }
        }
        let site = |k: usize| sited[k];
        let reach = |k: usize| if site(k) { REACH_SITE } else { WHOLE };
        // The level water a cell touches.
        let grid = &*self;
        let touch = |k: usize| {
            let (x, z) = faces[k];
            EIGHT
                .iter()
                .zip(beside[k])
                .filter(move |&(&(dx, dz), j)| j == NONE && grid.wet(x + dx, z + dz))
                .map(move |(&(dx, dz), _)| grid.h(x + dx, z + dz))
        };
        // Of it, what may be the pool of a wide fall: no puddle on its slope.
        let mut wide: fnv::FnvHashSet<(i32, i32)> = Default::default();
        let mut seen: fnv::FnvHashSet<(i32, i32)> = Default::default();
        for k in (0..faces.len()).filter(|&k| site(k)) {
            let (x, z) = faces[k];
            for (dx, dz) in EIGHT {
                let start = (x + dx, z + dz);
                if index.contains_key(&start) || !self.wet(start.0, start.1) || !seen.insert(start)
                {
                    continue;
                }
                let mut pool = vec![start];
                let mut head = 0;
                while head < pool.len() {
                    let (x, z) = pool[head];
                    head += 1;
                    for (dx, dz) in AROUND {
                        let c = (x + dx, z + dz);
                        if !index.contains_key(&c) && self.wet(c.0, c.1) && seen.insert(c) {
                            pool.push(c);
                        }
                    }
                }
                if pool.len() >= PUDDLE {
                    wide.extend(pool);
                }
            }
        }
        let pools = |k: usize| {
            let (x, z) = faces[k];
            let all = !site(k);
            let wide = &wide;
            EIGHT
                .iter()
                .zip(beside[k])
                .filter_map(move |(&(dx, dz), j)| {
                    let c = (x + dx, z + dz);
                    (j == NONE && grid.wet(c.0, c.1) && (all || wide.contains(&c)))
                        .then(|| grid.h(c.0, c.1))
                })
        };
        // The highest and the lowest water within reach over falling cells.
        let mut ends: Vec<Ends> = (0..faces.len())
            .into_par_iter()
            .map(|k| {
                let h = self.h(faces[k].0, faces[k].1);
                let (up, down) = touch(k).fold((h, h), |e, h| (e.0.max(h), e.1.min(h)));
                Ends {
                    up,
                    down,
                    above: None,
                    below: None,
                }
            })
            .collect();
        for step in 1..REACH_SITE {
            ends = (0..faces.len())
                .into_par_iter()
                .map(|k| {
                    let mut e = ends[k];
                    if step < reach(k) {
                        for o in beside[k].iter().filter(|&&j| j != NONE) {
                            let o = &ends[*o as usize];
                            (e.up, e.down) = (e.up.max(o.up), e.down.min(o.down));
                        }
                    }
                    e
                })
                .collect();
        }
        // How far off the nearest level water above and below lies, and its height.
        for (k, e) in ends.iter_mut().enumerate() {
            let (up, down) = (e.up, e.down);
            let share = |h: f32| (h - down) / (up - down).max(0.01);
            let high = touch(k).filter(|&h| share(h) >= 0.7).reduce(f32::min);
            let most = (up - down) * 0.25;
            let low = pools(k).filter(|&h| h - down <= most).reduce(f32::min);
            (e.above, e.below) = (high.map(|h| (1, h)), low.map(|h| (1, h)));
        }
        for step in 2..=REACH_SITE {
            ends = (0..faces.len())
                .into_par_iter()
                .map(|k| {
                    let mut e = ends[k];
                    if step > reach(k) {
                        return e;
                    }
                    let (mut above, mut below): (Option<f32>, Option<f32>) = (None, None);
                    for o in beside[k].iter().filter(|&&j| j != NONE) {
                        let o = &ends[*o as usize];
                        if let Some((_, h)) = o.above {
                            above = Some(above.map_or(h, |a| a.min(h)));
                        }
                        if let Some((_, h)) = o.below {
                            below = Some(below.map_or(h, |b| b.min(h)));
                        }
                    }
                    e.above = e.above.or(above.map(|h| (step as u16, h)));
                    e.below = e.below.or(below.map(|h| (step as u16, h)));
                    e
                })
                .collect();
        }
        // Where the area ends on the slope of a mapped fall, the last heights stand for the water
        // beyond: the job next to this one sees that, and has its brink at the same place.
        for (k, e) in ends.iter_mut().enumerate() {
            let (x, z) = faces[k];
            let edge = x.min(z).min(self.width - 1 - x).min(self.height - 1 - z);
            if !site(k) || edge > REACH_SITE as i32 || e.above.is_some() == e.below.is_some() {
                continue;
            }
            e.above = e.above.or(Some((1, e.up)));
            e.below = e.below.or(Some((1, e.down)));
        }
        // A lake that is not level by now keeps its heights, and beside a road a brook stays in
        // its bed: gathered it would stand over the road.
        let kept = |x: i32, z: i32| {
            let i = (z * self.width + x) as usize;
            get_bit(&self.lakes, i) && !near_mapped.contains(x, z)
                || get_bit(&self.roads.1, i) && self.narrow(x, z)
        };
        // One drop where level water lies above and below within reach; a longer slope comes down
        // in ledges.
        let mut kind: Vec<Kind> = (0..faces.len())
            .into_par_iter()
            .map(|k| {
                let ((x, z), e) = (faces[k], &ends[k]);
                let least = limits(x, z).1;
                if kept(x, z) {
                    return Kind::Stays;
                }
                match (e.above, e.below) {
                    (Some((far, up)), Some((on, down)))
                        if site(k) || usize::from(far + on) <= WHOLE =>
                    {
                        if up - down >= least {
                            Kind::Drop
                        } else {
                            Kind::Stays
                        }
                    }
                    // A bank under a mapped river falls as well, but not from level water; only a
                    // stream may come down a slope without any.
                    _ if !cliffs
                        && e.up - e.down >= least
                        && self.slope(x, z) >= limits(x, z).0
                        && (e.above.is_some() || self.streams.contains(x, z)) =>
                    {
                        Kind::Ledges
                    }
                    _ => Kind::Stays,
                }
            })
            .collect();
        // The lower part of a long slope sees no level water above it.
        for _ in 0..TOE {
            let more: Vec<usize> = (0..faces.len())
                .into_par_iter()
                .filter(|&k| {
                    let (x, z) = faces[k];
                    kind[k] == Kind::Stays
                        && !kept(x, z)
                        && beside[k].iter().any(|&j| {
                            j != NONE && kind[j as usize] == Kind::Ledges && {
                                let (x1, z1) = faces[j as usize];
                                self.h(x, z) < self.h(x1, z1)
                            }
                        })
                })
                .collect();
            if more.is_empty() {
                break;
            }
            more.into_iter().for_each(|k| kind[k] = Kind::Ledges);
        }
        // Which side of the brink a cell lies on, as most of the water around it, so that the
        // edge is one smooth line.
        let brink = |k: usize| if site(k) { BRINK_SITE } else { 0.5 };
        let mut above: Vec<bool> = (0..faces.len())
            .map(|k| ends[k].share(self.h(faces[k].0, faces[k].1)) >= brink(k))
            .collect();
        let around: Vec<(i32, i32)> = (-SMOOTH..=SMOOTH)
            .flat_map(|dz| (-SMOOTH..=SMOOTH).map(move |dx| (dx, dz)))
            .filter(|(dx, dz)| dx * dx + dz * dz <= SMOOTH * SMOOTH + 1)
            .collect();
        for _ in 0..4 {
            above = (0..faces.len())
                .into_par_iter()
                .map(|k| {
                    if kind[k] != Kind::Drop {
                        return above[k];
                    }
                    let ((x, z), e) = (faces[k], &ends[k]);
                    let (mut up, mut all) = (0, 0);
                    for &(dx, dz) in &around {
                        let c = (x + dx, z + dz);
                        let high = match index.get(&c) {
                            Some(&j) if kind[j] == Kind::Drop => above[j],
                            Some(_) => continue,
                            None if self.wet(c.0, c.1) => e.share(self.h(c.0, c.1)) >= 0.5,
                            None => continue,
                        };
                        up += i32::from(high);
                        all += 1;
                    }
                    if up * 2 == all {
                        above[k]
                    } else {
                        up * 2 > all
                    }
                })
                .collect();
        }
        let ledge = |k: usize| {
            let ((x, z), e) = (faces[k], &ends[k]);
            let own = self.h(x, z);
            let (mut sum, mut n) = (0.0, 0.0);
            for dz in -2..=2 {
                for dx in -2..=2 {
                    if index.contains_key(&(x + dx, z + dz)) {
                        let h = self.h(x + dx, z + dz);
                        // Not over the edge of a cliff.
                        if (h - own).abs() <= LEDGE {
                            (sum, n) = (sum + h, n + 1.0);
                        }
                    }
                }
            }
            let h: f32 = sum / n;
            // A brook that no fall is mapped on keeps small steps.
            let step = if near_mapped.contains(x, z) || !self.narrow(x, z) {
                LEDGE
            } else {
                BROOK_LEDGE
            };
            let on = (h / step).floor() * step;
            let on = e.below.map_or(on, |(_, low)| on.max(low));
            e.above.map_or(on, |(_, up)| on.min(up))
        };
        // Over the brink the water stands as high as most of it there.
        let crest = |k: usize, up: f32| {
            let (x, z) = faces[k];
            let mut levels: std::collections::BTreeMap<i32, usize> = Default::default();
            for dz in (-CREST_ROOM..=CREST_ROOM).step_by(2) {
                for dx in (-CREST_ROOM..=CREST_ROOM).step_by(2) {
                    let Some(&j) = index.get(&(x + dx, z + dz)) else {
                        continue;
                    };
                    if let (Kind::Drop, true, Some((up, _))) = (kind[j], above[j], ends[j].levels())
                    {
                        *levels.entry(up.round() as i32).or_default() += 1;
                    }
                }
            }
            let most = levels.into_iter().max_by_key(|&(h, n)| (n, -h));
            most.map(|(h, _)| h as f32)
                .filter(|h| (h - up).abs() <= 2.0)
                .unwrap_or(up.round())
        };
        let moved: Vec<f32> = (0..faces.len())
            .into_par_iter()
            .map(|k| match (kind[k], ends[k].levels()) {
                (Kind::Drop, Some((up, down))) => {
                    if above[k] {
                        crest(k, up)
                    } else {
                        down.round()
                    }
                }
                (Kind::Ledges, _) => ledge(k),
                _ => self.h(faces[k].0, faces[k].1),
            })
            .collect();
        // The land beside a gathered drop follows it, less and less, so the cliff runs on.
        let mut land: fnv::FnvHashMap<(i32, i32), (i32, usize)> = Default::default();
        for (k, &(x, z)) in faces.iter().enumerate() {
            if kind[k] != Kind::Drop {
                continue;
            }
            let shore = AROUND
                .iter()
                .any(|&(dx, dz)| self.inside(x + dx, z + dz) && !self.wet(x + dx, z + dz));
            if !shore {
                continue;
            }
            for dz in -CLIFF..=CLIFF {
                for dx in -CLIFF..=CLIFF {
                    let (d, c) = (dx * dx + dz * dz, (x + dx, z + dz));
                    if d > CLIFF * CLIFF || !self.inside(c.0, c.1) || self.wet(c.0, c.1) {
                        continue;
                    }
                    let best = land.entry(c).or_insert((d, k));
                    *best = (*best).min((d, k));
                }
            }
        }
        for ((x, z), (d, k)) in land {
            // A road beside the water keeps its grade.
            if get_bit(&self.roads.0, (z * self.width + x) as usize) {
                continue;
            }
            let (h, e) = (self.h(x, z), &ends[k]);
            let Some((up, down)) = e.levels() else {
                continue;
            };
            if h.is_finite() && h > down && h < up {
                // The bank itself goes all the way, to hold the water.
                let by = 1.0 - ((d as f32).sqrt() - 3.0).max(0.0) / (CLIFF - 2) as f32;
                let to = down + (up - down) * sharpen((h - down) / (up - down).max(0.01));
                self.heights[z as usize][x as usize] = h + (to - h) * by.min(1.0);
            }
        }
        let foot = self.foot(&faces, &kind, &above, &ends, near_mapped);
        let mut out = Vec::new();
        for (k, (&(x, z), &to)) in faces.iter().zip(&moved).enumerate() {
            if kind[k] != Kind::Stays {
                self.heights[z as usize][x as usize] = to;
                // Mapped water too steep for the land cover to be water before.
                if get_bit(&self.areas, (z * self.width + x) as usize) {
                    self.lc.grid[z as usize][x as usize] = LC_WATER;
                }
                out.push((x, z));
            }
        }
        (out, foot)
    }

    /// The water under the drops: one level as far as it is white, and the boulders in it.
    fn foot(
        &self,
        faces: &[(i32, i32)],
        kind: &[Kind],
        above: &[bool],
        ends: &[Ends],
        near_mapped: &CoordinateBitmap,
    ) -> Foot {
        // Level, drop, and how far the slope of the heights still stood over the level.
        struct At {
            far: i32,
            level: f32,
            drop: f32,
            rise: f32,
            site: bool,
            /// The cell under the brink its water comes from.
            from: (i32, i32),
        }
        let mut foot: fnv::FnvHashMap<(i32, i32), At> = Default::default();
        let mut low: fnv::FnvHashMap<(i32, i32), usize> = Default::default();
        let mut high: fnv::FnvHashSet<(i32, i32)> = Default::default();
        for (k, &c) in faces
            .iter()
            .enumerate()
            .filter(|&(k, _)| kind[k] == Kind::Drop)
        {
            if above[k] {
                high.insert(c);
            } else {
                low.insert(c, k);
            }
        }
        let mut front: Vec<(i32, i32)> = Vec::new();
        for (&(x, z), &k) in &low {
            let Some((up, down)) = ends[k].levels() else {
                continue;
            };
            // The brink may lie at the edge of the falling cells.
            let over = |c: (i32, i32)| {
                high.contains(&c)
                    || !low.contains_key(&c)
                        && self.wet(c.0, c.1)
                        && self.h(c.0, c.1) >= (up + down) * 0.5
            };
            if EIGHT.iter().any(|&(dx, dz)| over((x + dx, z + dz))) {
                front.push((x, z));
                foot.insert(
                    (x, z),
                    At {
                        far: 1,
                        level: down.round(),
                        drop: up - down,
                        rise: 0.0,
                        site: near_mapped.contains(x, z),
                        from: (x, z),
                    },
                );
            }
        }
        front.sort_unstable();
        let mut far = 1;
        while !front.is_empty() && far < FOOT_SITE {
            far += 1;
            let mut next = Vec::new();
            for &(x, z) in &front {
                let (level, drop, site, from) = {
                    let at = &foot[&(x, z)];
                    (at.level, at.drop, at.site, at.from)
                };
                for (dx, dz) in EIGHT {
                    let c = (x + dx, z + dz);
                    if foot.contains_key(&c) || high.contains(&c) || !self.wet(c.0, c.1) {
                        continue;
                    }
                    let h = self.h(c.0, c.1);
                    let level = match low.get(&c).and_then(|&k| ends[k].levels()) {
                        Some((_, down)) => down.round(),
                        None => {
                            let most = if site { FOOT_SITE } else { FOOT };
                            let near = (-pool_noise(drop)..=(drop * 0.4).min(FOOT_RISE))
                                .contains(&(h - level));
                            if far > most || !near {
                                continue;
                            }
                            // Away from the fall the water only runs down.
                            level.min(h.round())
                        }
                    };
                    next.push(c);
                    foot.insert(
                        c,
                        At {
                            far,
                            level,
                            drop,
                            rise: (h - level).max(0.0),
                            site,
                            from,
                        },
                    );
                }
            }
            next.sort_unstable();
            front = next;
        }
        let low_cells = |c: &(i32, i32)| low.contains_key(c);
        // One pool, where the levels along it only differ by the noise of the heights.
        let mut left: Vec<(i32, i32)> = foot.keys().copied().collect();
        left.sort_unstable();
        let mut seen: fnv::FnvHashSet<(i32, i32)> = Default::default();
        for start in left {
            if !seen.insert(start) {
                continue;
            }
            let mut pool = vec![start];
            let mut head = 0;
            while head < pool.len() {
                let (x, z) = pool[head];
                head += 1;
                for (dx, dz) in AROUND {
                    let c = (x + dx, z + dz);
                    let at = &foot[&(x, z)];
                    let near = |o: &At| (o.level - at.level).abs() <= pool_noise(at.drop);
                    if foot.get(&c).is_some_and(near) && seen.insert(c) {
                        pool.push(c);
                    }
                }
            }
            let level = |c: &(i32, i32)| foot[c].level;
            let low = pool.iter().map(level).fold(f32::INFINITY, f32::min);
            let high = pool.iter().map(level).fold(f32::NEG_INFINITY, f32::max);
            // The level most of the river it runs into has.
            let mut river: std::collections::BTreeMap<i32, usize> = Default::default();
            for c in pool.iter().filter(|c| !low_cells(c)) {
                *river.entry(self.h(c.0, c.1).round() as i32).or_default() += 1;
            }
            let most = river.into_iter().max_by_key(|&(h, n)| (n, -h));
            let to = most.map_or(low, |(h, _)| (h as f32).clamp(low, high));
            let drop = pool.iter().map(|c| foot[c].drop).fold(0.0, f32::max);
            let one = high - low <= pool_noise(drop);
            // Down a gorge the pools lie in terraces, with edges as smooth as that of the brink.
            let terrace = |h: f32| ((h / TERRACE).floor() * TERRACE).max(low);
            for c in &pool {
                foot.entry(*c)
                    .and_modify(|at| at.level = if one { to } else { terrace(at.level) });
            }
            for _ in 0..if one { 0 } else { 5 } {
                let smooth: Vec<f32> = pool
                    .par_iter()
                    .map(|&(x, z)| {
                        let near = (-10i32..=10)
                            .step_by(2)
                            .flat_map(|dz| (-10i32..=10).step_by(2).map(move |dx| (dx, dz)));
                        let near = near.filter(|(dx, dz)| dx * dx + dz * dz <= 100);
                        let near = near.filter_map(|(dx, dz)| foot.get(&(x + dx, z + dz)));
                        let levels = near.map(|at| at.level).collect();
                        quantile(levels, 2).unwrap_or(foot[&(x, z)].level)
                    })
                    .collect();
                for (c, level) in pool.iter().zip(smooth) {
                    foot.entry(*c).and_modify(|at| at.level = level);
                }
            }
        }
        // Where the slope of the heights goes on far from the wall, a slope of rock lies there.
        let tile = |c: (i32, i32)| ((c.0 + self.min.0) >> 3, (c.1 + self.min.1) >> 3);
        let mut slopes: fnv::FnvHashSet<(i32, i32)> = Default::default();
        for at in foot.values() {
            if at.site && at.drop >= BOULDERS && at.far >= 14 && at.rise > at.drop * TALUS {
                slopes.insert(tile(at.from));
            }
        }
        let mut out = Foot::default();
        for (&(x, z), at) in &foot {
            let (wx, wz) = (x + self.min.0, z + self.min.1);
            // Churned under the fall, then streaks along the flow with open water between.
            let far = (at.far - 1) as f32;
            let swirl = noise(f64::from(wx), f64::from(wz), 6.0, 0xb1) as f32;
            let dense = 1.1 - far / (2.0 + at.drop / 12.0).min(5.0) + swirl * 0.5;
            let (fx, fz) = (
                f64::from(at.from.0 + self.min.0),
                f64::from(at.from.1 + self.min.1),
            );
            let bend = f64::from(swirl) * 2.0;
            let streak = noise(fx + bend, fz - bend, 5.0, 0xb2) as f32;
            let fade = far / (at.drop * 0.9).clamp(6.0, 46.0);
            let white = dense.max(0.52 + streak * 1.4 + swirl * 0.7 - fade * 0.8);
            // A slope of rock against the foot of the wall, with pools on it that run over into
            // the one below; else a few stones at the banks.
            let rise = at.rise / at.drop;
            let slope = rise > TALUS && slopes.contains(&tile(at.from));
            let bank = || {
                AROUND.iter().any(|&(dx, dz)| {
                    let c = (x + dx * BANK_STONES, z + dz * BANK_STONES);
                    self.inside(c.0, c.1) && !self.wet(c.0, c.1)
                })
            };
            let heap = noise(f64::from(wx), f64::from(wz), 15.0, 0xb3) as f32 + swirl * 0.4;
            let shelf = match heap {
                _ if !slope => 0,
                v if v > 0.3 && rise > 0.8 => 2 * SHELF,
                v if v > 0.02 => SHELF,
                _ => 0,
            };
            let rock = if at.drop < BOULDERS || at.far <= CLEAR {
                0
            } else if slope {
                let most = 2.0 + (rise - TALUS) / (1.0 - TALUS) * (at.drop * 0.12).min(5.0);
                boulder(wx, wz, 0.1 + f32::from(u8::from(shelf > 0)) * 0.15, most)
            } else if at.far < 24 && bank() {
                boulder(wx, wz, -0.05, 4.0)
            } else {
                0
            };
            let white = if shelf > 0 { 0.7 + swirl } else { white };
            let level = at.level + shelf as f32;
            out.cells.push((x, z, level, white.clamp(0.0, 1.0), rock));
        }
        out.cells.sort_unstable_by_key(|c| (c.1, c.0));
        out
    }

    /// Gathers the drop of the water at a line mapped across it: a weir or the brink of a fall.
    fn gather_at(&mut self, nodes: &[ProcessedNode], out: &mut Vec<(i32, i32)>) {
        let cells: Vec<_> = self
            .around(nodes, LINE_REACH)
            .into_iter()
            .filter(|c| self.wet(c.x, c.z))
            .collect();
        // The levels some way off on either side, by stretches of the line: a long brink is
        // not level.
        let part = |x: i32, z: i32| (x.div_euclid(LINE_REACH), z.div_euclid(LINE_REACH));
        let mut far: fnv::FnvHashMap<(i32, i32, bool), Vec<f32>> = Default::default();
        for c in cells.iter().filter(|c| c.far >= LINE_REACH as f32 * 0.6) {
            let (px, pz) = part(c.x, c.z);
            far.entry((px, pz, c.side))
                .or_default()
                .push(self.h(c.x, c.z));
        }
        let level = |x: i32, z: i32, side: bool| {
            let (px, pz) = part(x, z);
            let near = (-1..=1).flat_map(|dz| (-1..=1).map(move |dx| (px + dx, pz + dz, side)));
            quantile(
                near.filter_map(|k| far.get(&k))
                    .flatten()
                    .copied()
                    .collect(),
                2,
            )
        };
        // One side is the upper one along the whole line.
        let all = |s: bool| {
            let mean: Vec<f32> = far
                .iter()
                .filter(|(k, _)| k.2 == s)
                .flat_map(|(_, v)| v)
                .copied()
                .collect();
            quantile(mean, 2)
        };
        let (Some(a), Some(b)) = (all(true), all(false)) else {
            return;
        };
        let mut levels: fnv::FnvHashMap<(i32, i32), Option<(f32, f32)>> = Default::default();
        for &Beside { x, z, side, .. } in &cells {
            let ends = *levels.entry(part(x, z)).or_insert_with(|| {
                let (up, down) = (level(x, z, a > b)?, level(x, z, a <= b)?);
                // A big fall is gathered where it lies; the line only corrects low ones.
                (0.5..=8.0)
                    .contains(&(up - down))
                    .then(|| (up.round().max(down.round() + 1.0), down.round()))
            });
            let Some((up, down)) = ends else { continue };
            let h = &mut self.heights[z as usize][x as usize];
            // Water of another level beside the river, as a mill race, keeps its own.
            if (down - 1.5..=up + 1.5).contains(h) {
                *h = if side == (a > b) { up } else { down };
                out.push((x, z));
            }
        }
    }

    /// Levels every lake mapped at full pool over heights from another day.
    fn level_lakes(&mut self, near_mapped: &CoordinateBitmap) {
        let (w, h) = (self.width, self.height);
        let mut seen = vec![false; (w * h) as usize];
        for start in 0..w * h {
            if seen[start as usize] || !get_bit(&self.lakes, start as usize) {
                continue;
            }
            seen[start as usize] = true;
            let mut lake = vec![start];
            let mut head = 0;
            while head < lake.len() {
                let (x, z) = (lake[head] % w, lake[head] / w);
                head += 1;
                for (dx, dz) in AROUND {
                    let i = (z + dz) * w + x + dx;
                    if self.inside(x + dx, z + dz)
                        && !seen[i as usize]
                        && get_bit(&self.lakes, i as usize)
                    {
                        seen[i as usize] = true;
                        lake.push(i);
                    }
                }
            }
            let height = |&i: &i32| self.h(i % w, i / w);
            let falls = lake.iter().any(|&i| near_mapped.contains(i % w, i / w));
            let heights: Vec<f32> = lake.iter().map(height).filter(|h| h.is_finite()).collect();
            let Some(level) = quantile(heights.clone(), 2).filter(|_| !falls) else {
                continue;
            };
            // Only where most of it agrees: a job that sees another part then finds the same.
            let same = heights.iter().filter(|h| (*h - level).abs() <= 0.6).count();
            if same * 10 < heights.len() * 6 {
                continue;
            }
            for i in lake {
                for dz in -LAKE_BANK..=LAKE_BANK {
                    for dx in -LAKE_BANK..=LAKE_BANK {
                        let (x, z) = (i % w + dx, i / w + dz);
                        if !self.inside(x, z) || (self.h(x, z) - level).abs() > LAKE_CUT {
                            continue;
                        }
                        // Its own water, the first block beside it, where the drawn outline may
                        // still lay some, and a bank that holds it where the land lies lower.
                        let beside = !get_bit(&self.lakes, (z * w + x) as usize);
                        let far = dx.abs().max(dz.abs());
                        let h = &mut self.heights[z as usize][x as usize];
                        if far == 0 || beside && (far == 1 || *h < level) {
                            *h = level;
                        }
                    }
                }
            }
        }
    }

    /// Takes the humps out of flowing water: coarse heights leave bumps in a river, and water ran
    /// down all their sides. A hump is what stands over the water around it and is no wider than
    /// `HUMP`; a reach that a stream comes into is none.
    fn flatten_humps(&mut self) {
        let (w, h) = (self.width, self.height);
        let at = |i: u32| (i as i32 % w, i as i32 / w);
        let mut cells: Vec<u32> = (0..(w * h) as u32)
            .into_par_iter()
            .filter(|&i| {
                let (x, z) = at(i);
                self.wet(x, z) && !get_bit(&self.lakes, i as usize)
            })
            .collect();
        cells.par_sort_unstable_by(|&a, &b| {
            let height = |i: u32| self.h(at(i).0, at(i).1);
            height(b).total_cmp(&height(a)).then(a.cmp(&b))
        });
        // The water from the highest cell down, in bodies: None once one is no hump.
        struct Body {
            members: Option<Vec<u32>>,
            span: (i32, i32, i32, i32),
        }
        let mut body_of = vec![NONE; (w * h) as usize];
        let mut parent: Vec<u32> = Vec::new();
        let mut bodies: Vec<Body> = Vec::new();
        fn root(parent: &mut [u32], mut b: u32) -> u32 {
            while parent[b as usize] != b {
                parent[b as usize] = parent[parent[b as usize] as usize];
                b = parent[b as usize];
            }
            b
        }
        let mut lowered: Vec<(u32, f32)> = Vec::new();
        for i in cells {
            let (x, z) = at(i);
            let level = self.h(x, z);
            let edge = x == 0 || z == 0 || x == w - 1 || z == h - 1;
            let known = edge || self.streams.contains(x, z);
            let mut own = bodies.len() as u32;
            parent.push(own);
            bodies.push(Body {
                members: (!known).then(|| vec![i]),
                span: (x, x, z, z),
            });
            body_of[i as usize] = own;
            for dz in -1..=1 {
                for dx in -1..=1 {
                    if !self.inside(x + dx, z + dz) {
                        continue;
                    }
                    let n = body_of[((z + dz) * w + x + dx) as usize];
                    if n == NONE {
                        continue;
                    }
                    let n = root(&mut parent, n);
                    if n == own {
                        continue;
                    }
                    let a = std::mem::replace(
                        &mut bodies[own as usize],
                        Body {
                            members: None,
                            span: (0, 0, 0, 0),
                        },
                    );
                    let b = &mut bodies[n as usize];
                    let (p, q) = (a.span, b.span);
                    b.span = (p.0.min(q.0), p.1.max(q.1), p.2.min(q.2), p.3.max(q.3));
                    let wide = b.span.1 - b.span.0 >= HUMP || b.span.3 - b.span.2 >= HUMP;
                    b.members = match (a.members, b.members.take()) {
                        (Some(a), Some(b)) if !wide => {
                            let (mut long, short) = if a.len() > b.len() { (a, b) } else { (b, a) };
                            long.extend(short);
                            Some(long)
                        }
                        (a, b) => {
                            let settled = a.into_iter().chain(b).flatten();
                            lowered.extend(settled.map(|m| (m, level)));
                            None
                        }
                    };
                    parent[own as usize] = n;
                    own = n;
                }
            }
        }
        for (i, level) in lowered {
            let (x, z) = at(i);
            let h = &mut self.heights[z as usize][x as usize];
            if (0.75..=HUMP_CUT).contains(&(*h - level)) {
                *h = level;
            }
        }
    }

    /// A dam mapped as an area: its edge at the reservoir is raised to the crest, all of it is
    /// concrete.
    fn dam_area(
        &mut self,
        nodes: &[ProcessedNode],
        map: &GridMap,
        dams: &mut CoordinateBitmap,
    ) -> bool {
        let mut bits = vec![0u64; self.areas.len()];
        fill_rings(&mut bits, &[nodes.to_vec()], map);
        let inside = |x: i32, z: i32| get_bit(&bits, (z * self.width + x) as usize);
        let (xs, zs) = (
            nodes.iter().map(|n| n.x - self.min.0),
            nodes.iter().map(|n| n.z - self.min.1),
        );
        let clip = |v: Option<i32>, n: i32| v.unwrap_or(0).clamp(0, n - 1);
        let (x0, x1) = (
            clip(xs.clone().min(), self.width),
            clip(xs.max(), self.width),
        );
        let (z0, z1) = (
            clip(zs.clone().min(), self.height),
            clip(zs.max(), self.height),
        );
        let mut lake: fnv::FnvHashMap<(i32, i32), f32> = Default::default();
        for z in (z0 - CREST).max(0)..=(z1 + CREST).min(self.height - 1) {
            for x in (x0 - CREST).max(0)..=(x1 + CREST).min(self.width - 1) {
                if get_bit(&self.lakes, (z * self.width + x) as usize) && !inside(x, z) {
                    lake.insert((x, z), self.h(x, z));
                }
            }
        }
        let Some(level) = quantile(lake.values().copied().collect(), 2) else {
            return false;
        };
        let crest = level.round() + FREEBOARD;
        for z in z0..=z1 {
            for x in x0..=x1 {
                let h = self.h(x, z);
                if !inside(x, z) || !h.is_finite() {
                    continue;
                }
                let by_lake = (-CREST..=CREST)
                    .any(|dz| (-CREST..=CREST).any(|dx| lake.contains_key(&(x + dx, z + dz))));
                if by_lake && h < crest {
                    self.heights[z as usize][x as usize] = crest;
                }
                self.lc.grid[z as usize][x as usize] = LC_BARE;
                dams.set(x, z);
            }
        }
        true
    }

    /// Where the gates of a dam stand: at the river that runs through it, or in its middle.
    fn gate(&self, nodes: &[ProcessedNode]) -> (i32, i32) {
        let line: Vec<(i32, i32)> = nodes
            .windows(2)
            .flat_map(|p| bresenham_line(p[0].x, 0, p[0].z, p[1].x, 0, p[1].z))
            .map(|(x, _, z)| (x - self.min.0, z - self.min.1))
            .collect();
        let river = line.iter().find(|c| self.streams.contains(c.0, c.1));
        river
            .or(line.get(line.len() / 2))
            .copied()
            .unwrap_or_default()
    }

    /// Raises a dam to its crest over the reservoir and clears its foot of the smear of the wall.
    fn dam(
        &mut self,
        nodes: &[ProcessedNode],
        (dams, gates): (&mut CoordinateBitmap, &mut CoordinateBitmap),
    ) -> bool {
        let cells = self.around(nodes, FACE_REACH);
        let wet = |s: bool| {
            let near = cells.iter().filter(|c| c.side == s && self.wet(c.x, c.z));
            let near = near.filter(|c| c.far <= DAM_REACH as f32);
            // A mapped reservoir overlaps its banks, so not the middle one.
            quantile(near.map(|c| self.h(c.x, c.z)).collect(), 5)
        };
        let (a, b) = (wet(true), wet(false));
        let (reservoir, up) = match (a, b) {
            (Some(a), Some(b)) => (a.max(b), a > b),
            (Some(a), None) => (a, true),
            (None, Some(b)) => (b, false),
            _ => return false,
        };
        let crest = reservoir.round() + FREEBOARD;
        // The ground so far away from the wall, straight on from the cell.
        let beyond = |c: &Beside, far: i32| {
            let by = far as f32 / c.far.max(0.5);
            let (nx, nz) = (c.x as f32 - c.away.0, c.z as f32 - c.away.1);
            let (x, z) = ((nx + c.away.0 * by) as i32, (nz + c.away.1 * by) as i32);
            (self.inside(x, z) && self.h(x, z).is_finite()).then(|| self.h(x, z))
        };
        // A steep drop that is over by the end of the smear was a wall; one that goes on is the
        // sloping face of the dam itself, or an earth dam where it is flatter.
        let feet: Vec<Option<(f32, f32)>> = cells
            .iter()
            .map(|c| Some((beyond(c, FOOT_REACH)?, beyond(c, FACE_REACH)?)))
            .collect();
        let gate = self.gate(nodes);
        for (
            &Beside {
                x, z, far, side, ..
            },
            foot,
        ) in cells.iter().zip(feet)
        {
            let h = self.h(x, z);
            if !h.is_finite() {
                continue;
            }
            let (gx, gz) = (x as usize, z as usize);
            if far <= DAM_HALF as f32 + 0.5 {
                // Where the valley side stands higher the dam has ended.
                if h <= crest + 1.0 {
                    self.heights[gz][gx] = crest;
                    self.lc.grid[gz][gx] = LC_BARE;
                    dams.set(x, z);
                    if (x - gate.0).pow(2) + (z - gate.1).pow(2) <= GATE_REACH * GATE_REACH {
                        gates.set(x, z);
                    }
                }
            } else if side == up {
                if self.wet(x, z) && h < crest + 4.0 {
                    self.heights[gz][gx] = reservoir;
                }
            } else if let Some((foot, end)) = foot.filter(|_| h < crest) {
                let (drop, all) = (reservoir - foot, reservoir - end);
                if drop >= FOOT_REACH as f32 * 0.5 && drop >= all * 0.8 {
                    if far <= FOOT_REACH as f32 && foot < h {
                        let t = (far - DAM_HALF as f32) / (FOOT_REACH - DAM_HALF) as f32;
                        self.heights[gz][gx] = foot + (h - foot) * sharpen(t);
                    }
                } else if all >= FACE_REACH as f32 * 0.5 && h > end + all * 0.1 {
                    dams.set(x, z);
                }
            }
        }
        true
    }
}

/// Gathers every fall, weir and dam of the area in its ground.
pub fn gather(
    lc: &mut LandCoverData,
    heights: &mut [Vec<f32>],
    (width, height): (usize, usize),
    elements: &[ProcessedElement],
    area: &XZBBox,
    channels: ChannelShape,
    has_model: &dyn Fn(&'static str, u64) -> bool,
) -> Option<Falls> {
    // Only where a cell is a block.
    if (lc.width, lc.height) != (width, height)
        || heights.len() < height
        || heights.iter().take(height).any(|r| r.len() < width)
    {
        return None;
    }
    let min = (area.min_x(), area.min_z());
    let local = XZBBox::rect_from_min_max(0, 0, width as i32 - 1, height as i32 - 1).ok()?;
    let mut mapped = CoordinateBitmap::new(&local);
    let is_fall = |e: &ProcessedElement| {
        tag(e, "waterway") == Some("waterfall") || tag(e, "natural") == Some("waterfall")
    };
    for e in elements.iter().filter(|e| is_fall(e)) {
        let nodes: &[ProcessedNode] = match e {
            ProcessedElement::Node(n) => std::slice::from_ref(n),
            ProcessedElement::Way(w) => &w.nodes,
            _ => continue,
        };
        for n in nodes {
            for dz in -MAPPED_REACH..=MAPPED_REACH {
                for dx in -MAPPED_REACH..=MAPPED_REACH {
                    mapped.set(n.x - min.0 + dx, n.z - min.1 + dz);
                }
            }
        }
    }
    let mut dams = CoordinateBitmap::new(&local);
    let mut gates = CoordinateBitmap::new(&local);
    let mut streams = CoordinateBitmap::new(&local);
    for e in elements {
        if let ProcessedElement::Way(way) = e {
            if is_channel(way) {
                let wide = channels.width(&way.tags["waterway"], &way.tags);
                let all = (area.min_x(), area.max_x(), area.min_z(), area.max_z());
                let height = |x: i32, z: i32| {
                    let row = usize::try_from(z - min.1).ok().and_then(|z| heights.get(z));
                    row.and_then(|r| r.get(usize::try_from(x - min.0).ok()?))
                        .copied()
                };
                let mut line: Vec<f32> = Vec::new();
                let mut cells: Vec<(usize, i32, i32)> = Vec::new();
                let mut last = None;
                channel_walk(&way.nodes, wide, channels.roads_at_grade, all, |c, x, z| {
                    if last != Some(c) {
                        last = Some(c);
                        line.push(height(c.x, c.z).unwrap_or(f32::NEG_INFINITY));
                    }
                    cells.push((line.len() - 1, x, z));
                });
                // Drawn over its bank a stream still runs no higher than it did upstream.
                let level: Vec<f32> = (0..line.len())
                    .map(|i| {
                        line[i.saturating_sub(REACH)..=i]
                            .iter()
                            .copied()
                            .fold(f32::INFINITY, f32::min)
                    })
                    .collect();
                for (at, x, z) in cells {
                    // Ground over every place of the line near by is its bank, not its bed.
                    let near = &level[at.saturating_sub(4)..(at + 5).min(line.len())];
                    let bed = near.iter().copied().fold(f32::NEG_INFINITY, f32::max) + 1.5;
                    if height(x, z).is_some_and(|h| h <= bed) {
                        streams.set(x - min.0, z - min.1);
                    }
                }
            }
        }
    }
    let map = GridMap {
        min_x: min.0,
        min_z: min.1,
        sx: 1.0,
        sz: 1.0,
        width,
        height,
        ox: 0.0,
        oz: 0.0,
    };
    let areas = mapped_water_areas(elements, &map, area);
    let flows = |e: &ProcessedElement| {
        let kind = ["river", "stream", "canal", "rapids", "ditch", "drain"];
        tag(e, "waterway").is_some() || tag(e, "water").is_some_and(|w| kind.contains(&w))
    };
    let area_of = |e: &&ProcessedElement| {
        tag(e, "natural") == Some("water") || tag(e, "landuse") == Some("reservoir")
    };
    let still: Vec<_> = elements
        .iter()
        .filter(area_of)
        .filter(|e| !flows(e))
        .cloned()
        .collect();
    let lakes = mapped_water_areas(&still, &map, area);
    // The roads on the ground, and all that lies near one.
    let mut roads = (vec![0u64; areas.len()], vec![0u64; areas.len()]);
    let on_ground = |e: &ProcessedElement| {
        let foot = [
            "footway",
            "path",
            "steps",
            "track",
            "bridleway",
            "cycleway",
            "corridor",
        ];
        tag(e, "highway").is_some_and(|h| !foot.contains(&h))
            && ["bridge", "tunnel"]
                .iter()
                .all(|k| tag(e, k).is_none_or(|v| v == "no"))
    };
    for nodes in lines(elements, on_ground) {
        stamp_line(&mut roads.0, nodes, ROAD_HALF, &map, area);
        stamp_line(&mut roads.1, nodes, ROAD_HALF + ROAD_ROOM, &map, area);
    }
    let mut sites = vec![0u64; areas.len()];
    for nodes in lines(elements, is_fall) {
        if nodes.len() > 3 && nodes.first().map(|n| n.id) == nodes.last().map(|n| n.id) {
            fill_rings(&mut sites, &[nodes.to_vec()], &map);
        }
    }
    // A river mapped as plain water is no lake around its falls.
    let mut lakes = lakes;
    for e in elements.iter().filter(|e| is_fall(e)) {
        let nodes: &[ProcessedNode] = match e {
            ProcessedElement::Node(n) => std::slice::from_ref(n),
            ProcessedElement::Way(w) => &w.nodes,
            _ => continue,
        };
        for n in nodes {
            let (x, z) = (n.x - min.0, n.z - min.1);
            let (x1, z1) = (width as i32 - 1, height as i32 - 1);
            for z in (z - NO_LAKE).max(0)..=(z + NO_LAKE).min(z1) {
                for x in (x - NO_LAKE).max(0)..=(x + NO_LAKE).min(x1) {
                    let i = z as usize * width + x as usize;
                    lakes[i / 64] &= !(1 << (i % 64));
                }
            }
        }
    }
    let mut grid = Grid {
        heights,
        lc,
        width: width as i32,
        height: height as i32,
        min,
        streams,
        areas,
        lakes,
        sites,
        roads,
    };
    let mut raised = false;
    grid.level_lakes(&mapped);
    let own_dam =
        |e: &ProcessedElement| tag(e, "waterway") == Some("dam") && !has_model("way", e.id());
    for nodes in lines(elements, own_dam) {
        let closed = nodes.first().map(|n| n.id) == nodes.last().map(|n| n.id);
        raised |= if closed {
            grid.dam_area(nodes, &map, &mut dams)
        } else {
            grid.dam(nodes, (&mut dams, &mut gates))
        };
    }
    grid.flatten_humps();
    let (mut cells, _) = grid.gather_falls(&mapped, true);
    let (more, foot) = grid.gather_falls(&mapped, false);
    cells.extend(more);
    // A long smear comes apart into terraces, which leave humps of their own.
    grid.flatten_humps();
    let across = |e: &ProcessedElement| is_fall(e) || tag(e, "waterway") == Some("weir");
    for nodes in lines(elements, across) {
        grid.gather_at(nodes, &mut cells);
    }
    let mut rocks = CoordinateBitmap::new(&local);
    let mut white = fnv::FnvHashMap::default();
    // What of the river still stands over its own pools comes down to them.
    for &(x, z, level, ..) in &foot.cells {
        grid.heights[z as usize][x as usize] = level;
    }
    grid.flatten_humps();
    for (x, z, level, is_white, rock) in foot.cells {
        let (gx, gz) = (x as usize, z as usize);
        grid.heights[gz][gx] = level + rock as f32;
        cells.push((x, z));
        if rock > 0 {
            rocks.set(x, z);
            grid.lc.grid[gz][gx] = LC_BARE;
            grid.lc.inland_water.clear(gx, gz);
        } else if is_white > 0.0 {
            white.insert((x, z), (is_white * 255.0) as u8);
        }
    }
    let mut brinks = CoordinateBitmap::new(&local);
    for &(x, z) in &cells {
        for dz in -BRINK..=BRINK {
            for dx in -BRINK..=BRINK {
                if grid.wet(x + dx, z + dz) {
                    brinks.set(x + dx, z + dz);
                }
            }
        }
    }
    if raised || !cells.is_empty() {
        lc.water_distance = crate::land_cover::compute_water_distance(&lc.grid, width, height);
        lc.invalidate_water_blend_grid();
    }
    (!brinks.is_empty() || raised).then_some(Falls {
        brinks,
        dams,
        gates,
        rocks,
        white,
    })
}

/// Water depth at the foot of a fall of `drop` blocks, `away` blocks from it.
pub fn plunge(drop: i32, away: i32) -> i32 {
    if drop < 2 {
        0
    } else {
        (2 + drop / 4).min(8) - away
    }
}

/// Faces the dams in `area` with concrete down to the ground beside them.
pub fn build_dams(
    editor: &mut WorldEditor,
    ground: &Ground,
    origin: (i32, i32),
    falls: &Falls,
    (x0, x1, z0, z1): (i32, i32, i32, i32),
) {
    for z in z0..=z1 {
        for x in x0..=x1 {
            let at = XZPoint::new(x - origin.0, z - origin.1);
            if !falls.dams.contains(at.x, at.z) {
                continue;
            }
            let crest = ground.level(at);
            let foot = AROUND
                .iter()
                .map(|&(dx, dz)| ground.level(XZPoint::new(at.x + dx, at.z + dz)));
            let foot = foot.min().unwrap_or(crest).min(crest) - 3;
            let face = AROUND
                .iter()
                .any(|&(dx, dz)| ground.level(XZPoint::new(at.x + dx, at.z + dz)) > crest);
            // A row of steel gates between piers under the crest of a high dam.
            let gates = crest - foot > 11 && !face && falls.gates.contains(at.x, at.z);
            for y in foot..=crest {
                // Bays of the wall, a lift of concrete at a time.
                let bay = y % 5 == 0 || (x + z).rem_euclid(12) == 0;
                let stone = if y == crest && !face {
                    SMOOTH_STONE
                } else if gates && (crest - 6..crest - 1).contains(&y) {
                    if (x + z).rem_euclid(4) == 0 {
                        STONE_BRICKS
                    } else {
                        IRON_BLOCK
                    }
                } else if bay {
                    ANDESITE
                } else {
                    LIGHT_GRAY_CONCRETE
                };
                editor.set_block_absolute(stone, x, y, z, Some(SOFT), None);
            }
        }
    }
}

const AROUND: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
const EIGHT: [(i32, i32); 8] = [
    (1, 0),
    (-1, 0),
    (0, 1),
    (0, -1),
    (1, 1),
    (1, -1),
    (-1, 1),
    (-1, -1),
];
const NONE: u32 = u32::MAX;

/// Natural ground a dam or a wet rock face takes the place of.
pub const SOFT: &[Block] = &[
    GRASS_BLOCK,
    DIRT,
    COARSE_DIRT,
    PODZOL,
    SAND,
    RED_SAND,
    SANDSTONE,
    GRAVEL,
    CLAY,
    MUD,
    MOSS_BLOCK,
    STONE,
    ANDESITE,
    DIORITE,
    GRANITE,
    TUFF,
    COBBLESTONE,
    MOSSY_COBBLESTONE,
    DEEPSLATE,
    COBBLED_DEEPSLATE,
    SNOW_BLOCK,
    WATER,
];

/// Clothes the boulders in `area` in rock down to the bed beside them.
pub fn build_boulders(
    editor: &mut WorldEditor,
    ground: &Ground,
    origin: (i32, i32),
    falls: &Falls,
    (x0, x1, z0, z1): (i32, i32, i32, i32),
) {
    if falls.rocks.is_empty() {
        return;
    }
    for z in z0..=z1 {
        for x in x0..=x1 {
            let at = XZPoint::new(x - origin.0, z - origin.1);
            if !falls.rocks.contains(at.x, at.z) {
                continue;
            }
            let top = ground.level(at);
            for y in top - 14..=top {
                editor.set_block_absolute(wet_rock(x, y, z), x, y, z, Some(SOFT), None);
            }
        }
    }
}

/// What `behind_water` is made of.
pub const PALE: &[Block] = &[LIGHT_GRAY_WOOL, WHITE_CONCRETE, WHITE_WOOL];

/// What stands behind falling water, at share `down` of the drop: pale under the brink, white
/// towards the foot, in long streaks some blocks wide. The water over them takes the edge off.
pub fn behind_water(x: i32, y: i32, z: i32, down: f32) -> Block {
    // Streaks bend a little on their way down.
    let bend = noise(f64::from(y), f64::from(x + z), 23.0, 0xfa) * 2.5;
    let (sx, sz) = (f64::from(x) + bend, f64::from(z) - bend);
    let streak = noise(sx, sz, 5.0, 0xfb) + noise(sx, sz, 13.0, 0xfc) * 0.8;
    match f64::from(down) * 2.6 + streak * 0.55 {
        v if v < 0.12 => LIGHT_GRAY_WOOL,
        v if v < 0.5 => WHITE_CONCRETE,
        _ => WHITE_WOOL,
    }
}

/// A stone of a wet rock face, in patches.
pub fn wet_rock(x: i32, y: i32, z: i32) -> Block {
    let up = f64::from(y) * 1.7;
    let patch = noise(f64::from(x) + up, f64::from(z) - up, 6.0, 0xfe);
    match patch {
        v if v < -0.22 => TUFF,
        v if v < 0.12 => STONE,
        v if v < 0.32 => ANDESITE,
        v if v < 0.42 => COBBLESTONE,
        _ => MOSSY_COBBLESTONE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land_cover::LC_GRASSLAND;
    use crate::osm_parser::ProcessedWay;

    const N: usize = 160;

    fn cover(wet: impl Fn(usize, usize) -> bool) -> LandCoverData {
        let class = |x, z| if wet(x, z) { LC_WATER } else { LC_GRASSLAND };
        LandCoverData {
            grid: (0..N)
                .map(|z| (0..N).map(|x| class(x, z)).collect())
                .collect(),
            water_distance: vec![vec![0; N]; N],
            water_blend_cache: once_cell::sync::OnceCell::new(),
            beach_tiles: once_cell::sync::OnceCell::new(),
            inland_water: Default::default(),
            width: N,
            height: N,
            cells_per_meter: 1.0,
        }
    }

    fn area() -> XZBBox {
        XZBBox::rect_from_min_max(0, 0, N as i32 - 1, N as i32 - 1).unwrap()
    }

    fn way(kind: &str, points: &[(i32, i32)]) -> ProcessedElement {
        let node = |(k, &(x, z)): (usize, &(i32, i32))| ProcessedNode {
            id: k as u64,
            tags: Default::default(),
            x,
            z,
        };
        ProcessedElement::Way(ProcessedWay {
            id: 1,
            nodes: points.iter().enumerate().map(node).collect(),
            tags: [("waterway".to_string(), kind.to_string())]
                .into_iter()
                .collect(),
        })
    }

    /// A river 40 wide that falls 20 blocks, smeared over 40, between banks at its own height.
    fn smeared(x: usize) -> f32 {
        50.0 - (x as f32 - 60.0).clamp(0.0, 40.0) * 0.5
    }

    #[test]
    fn a_smeared_fall_drops_at_one_brink_and_the_cliff_follows() {
        let mut lc = cover(|_, z| (60..100).contains(&z));
        let mut h: Vec<Vec<f32>> = (0..N).map(|_| (0..N).map(smeared).collect()).collect();
        let falls = gather(
            &mut lc,
            &mut h,
            (N, N),
            &[],
            &area(),
            ChannelShape::default(),
            &|_, _| false,
        )
        .unwrap();
        for z in [62, 80, 97] {
            assert!(
                (0..76).all(|x| h[z][x] == 50.0),
                "above, z {z}: {:?}",
                &h[z][55..105]
            );
            assert!(
                (85..N).all(|x| h[z][x] == 30.0),
                "below, z {z}: {:?}",
                &h[z][55..105]
            );
        }
        assert!(
            h[58][70] > smeared(70) + 3.0,
            "the cliff runs on beside the river"
        );
        assert_eq!(h[30][70], smeared(70), "land further off stays");
        assert!(falls.brinks.contains(80, 80) && !falls.brinks.contains(30, 80));
    }

    #[test]
    fn a_long_slope_at_a_mapped_fall_is_one_drop_into_one_pool() {
        // Down 45 over 90 blocks, into a river whose heights are up to 3 blocks off.
        let slope = |x: usize| 50.0 - (x as f32 - 40.0).clamp(0.0, 90.0) * 0.5;
        let noise = |x: usize, z: usize| if x > 130 { (z / 14 % 4) as f32 } else { 0.0 };
        let run = |elements: &[ProcessedElement]| {
            let mut lc = cover(|_, _| true);
            let mut h: Vec<Vec<f32>> = (0..N)
                .map(|z| (0..N).map(|x| slope(x) + noise(x, z)).collect())
                .collect();
            let falls = gather(
                &mut lc,
                &mut h,
                (N, N),
                elements,
                &area(),
                ChannelShape::default(),
                &|_, _| false,
            );
            (h, falls.unwrap())
        };
        let (h, falls) = run(&[way("waterfall", &[(45, 0), (45, 80), (45, 159)])]);
        let wet = |x: usize, z: usize| !falls.rocks.contains(x as i32, z as i32);
        for z in 20..140 {
            assert!(h[z][..40].iter().all(|&h| h == 50.0));
            let pool: Vec<f32> = (85..120).filter(|&x| wet(x, z)).map(|x| h[z][x]).collect();
            assert!(pool.iter().all(|&v| v == pool[0]), "row {z}: {pool:?}");
            let steps = (1..70).filter(|&x| h[z][x - 1] - h[z][x] > 20.0).count();
            assert_eq!(steps, 1, "row {z}");
        }
        assert!(!falls.rocks.is_empty() && !falls.white.is_empty());
        // Unmapped it comes down in ledges.
        let (h, _) = run(&[]);
        let most = h[80].windows(2).map(|w| w[0] - w[1]).fold(0.0, f32::max);
        assert!((2.0..=2.0 * LEDGE).contains(&most), "{most}");
    }

    #[test]
    fn a_brook_goes_over_a_cliff_in_one_drop() {
        let ground = |x: usize| {
            let x = x as f32;
            200.0 - x * 0.1 - (x - 70.0).clamp(0.0, 12.0) * 10.0
        };
        let mut lc = cover(|_, _| false);
        let mut h: Vec<Vec<f32>> = (0..N).map(|_| (0..N).map(ground).collect()).collect();
        let brook = way("stream", &[(0, 80), (159, 80)]);
        gather(
            &mut lc,
            &mut h,
            (N, N),
            &[brook],
            &area(),
            ChannelShape::default(),
            &|_, _| false,
        )
        .unwrap();
        let steps = h[80].windows(2).filter(|w| w[0] - w[1] > 9.0).count();
        assert_eq!(steps, 1, "{:?}", &h[80][60..95]);
        assert!(h[80].windows(2).any(|w| w[0] - w[1] > 100.0));
    }

    #[test]
    fn a_river_that_only_flows_stays_as_it_is() {
        let mut lc = cover(|_, z| (60..100).contains(&z));
        let bed = |x: usize| 50.0 - x as f32 * 0.05;
        let mut h: Vec<Vec<f32>> = (0..N).map(|_| (0..N).map(bed).collect()).collect();
        let before = h.clone();
        assert!(gather(
            &mut lc,
            &mut h,
            (N, N),
            &[],
            &area(),
            ChannelShape::default(),
            &|_, _| false
        )
        .is_none());
        assert_eq!(h, before);
    }

    #[test]
    fn a_bank_under_mapped_water_is_no_fall_but_a_stream_down_a_cliff_is() {
        // The river's area runs up its bank, which climbs 15 blocks to dry land.
        let mut lc = cover(|_, z| (60..100).contains(&z));
        let bank = |z: usize| 30.0 + (z as f32 - 85.0).clamp(0.0, 30.0) * 0.5;
        let mut h: Vec<Vec<f32>> = (0..N).map(|z| vec![bank(z); N]).collect();
        let before = h.clone();
        gather(
            &mut lc,
            &mut h,
            (N, N),
            &[],
            &area(),
            ChannelShape::default(),
            &|_, _| false,
        );
        assert_eq!(h, before);

        let mut lc = cover(|_, _| false);
        let mut h: Vec<Vec<f32>> = (0..N).map(|_| (0..N).map(smeared).collect()).collect();
        let stream = way("stream", &[(0, 80), (159, 80)]);
        gather(
            &mut lc,
            &mut h,
            (N, N),
            &[stream],
            &area(),
            ChannelShape::default(),
            &|_, _| false,
        )
        .unwrap();
        let steps = |z: usize| h[z].windows(2).filter(|w| w[0] - w[1] > 15.0).count();
        assert_eq!(steps(80), 1, "{:?}", &h[80][55..105]);
        assert!(
            (0..76).all(|x| h[82][x] >= 49.5),
            "its banks hold it: {:?}",
            &h[82][55..105]
        );
    }

    #[test]
    fn a_bump_in_the_heights_of_a_river_is_no_fall() {
        let mut lc = cover(|_, z| (40..120).contains(&z));
        let bump = |x: usize, z: usize| {
            let d = (x as f32 - 80.0).hypot(z as f32 - 80.0);
            30.0 + (15.0 - d).clamp(0.0, 8.0)
        };
        let mut h: Vec<Vec<f32>> = (0..N)
            .map(|z| (0..N).map(|x| bump(x, z)).collect())
            .collect();
        gather(
            &mut lc,
            &mut h,
            (N, N),
            &[],
            &area(),
            ChannelShape::default(),
            &|_, _| false,
        );
        let most = h.iter().flatten().copied().fold(0.0, f32::max);
        assert!(most <= 30.8, "{most}");
    }

    #[test]
    fn a_weir_holds_its_step_at_its_line() {
        let mut lc = cover(|_, z| (60..100).contains(&z));
        let bed = |x: usize| 21.6 - (x as f32 - 70.0).clamp(0.0, 20.0) * 0.08;
        let mut h: Vec<Vec<f32>> = (0..N).map(|_| (0..N).map(bed).collect()).collect();
        let weir = way("weir", &[(80, 55), (80, 105)]);
        gather(
            &mut lc,
            &mut h,
            (N, N),
            &[weir],
            &area(),
            ChannelShape::default(),
            &|_, _| false,
        )
        .unwrap();
        assert!((66..79).all(|x| h[80][x] == 22.0), "{:?}", &h[80][60..100]);
        assert!((82..95).all(|x| h[80][x] == 20.0), "{:?}", &h[80][60..100]);
    }

    #[test]
    fn a_dam_stands_over_its_reservoir_with_a_clear_foot() {
        // A lake to the west; the wall is smeared over the 16 blocks east of the line.
        let mut lc = cover(|x, _| x < 77);
        let ground = |x: usize| 60.0 - (x as f32 - 78.0).clamp(0.0, 16.0) * 2.5;
        let mut h: Vec<Vec<f32>> = (0..N).map(|_| (0..N).map(ground).collect()).collect();
        let dam = way("dam", &[(80, 0), (80, 159)]);
        let falls = gather(
            &mut lc,
            &mut h,
            (N, N),
            &[dam],
            &area(),
            ChannelShape::default(),
            &|_, _| false,
        )
        .unwrap();
        assert!((78..=82).all(|x| h[80][x] == 62.0 && falls.dams.contains(x as i32, 80)));
        assert_eq!(h[80][70], 60.0);
        assert!(h[80][84] < 25.0, "{:?}", &h[80][70..110]);
        assert_ne!(lc.grid[80][80], LC_WATER);
    }
}
