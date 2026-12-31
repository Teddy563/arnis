//! Which water by a river's line is the river, for the vanilla bed. A tidal river mapped by
//! coastline has nothing but that line. Water is river where a bank stands on both sides
//! across the line; where one side is open it is the sea. Past a line's end there is no river.

use super::{LandCoverData, LC_WATER};
use crate::coordinate_system::cartesian::XZBBox;
use crate::water_depth::patched;
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};

/// How far past a job the lines and banks are read. A place `REACH_M` outside still colours
/// the job, looks that far again for its bank, and needs the mouth back along the line; with
/// less than this, jobs of different sizes disagree.
pub(crate) const READ_PAST_M: f64 = 2.0 * REACH_M + 800.0;

/// The farthest a bank may stand from the line, in metres, on each side.
pub const REACH_M: f64 = 1000.0;
/// The cell of the bank grid, in blocks.
pub const BANK_CELL: i32 = 4;
/// Land no wider than this does not stop a look across: bridges, piers, islets.
const SKIP_LAND: f64 = 40.0;
/// Blocks between the places along a line where the river is measured.
const SPACING: f64 = 16.0;
/// A coastline crossing the line closes a mouth if the water opens to this many times its
/// width, and by this many blocks, within `MOUTH_BACK` places after it. The river ends there.
const MOUTH_OPENS: f64 = 1.6;
const MOUTH_BY: f64 = 150.0;
const MOUTH_BACK: usize = 40;
/// Places over which the river thins out before a mouth.
const RAMP: usize = 4;
/// How far to each side of a line running on in open water its drawn channel is broken up into
/// patches, in metres, and the share of river in them on the line itself.
const FADE_M: f64 = 72.0;
const FADE_SHARE: f64 = 0.6;
/// The most water, in cells of the bank grid, that a dock or side arm off a river holds.
const SIDE_WATER: usize = 250_000 / (BANK_CELL * BANK_CELL) as usize;

/// Land and coastline around a job, on a world lattice of `BANK_CELL` blocks.
pub struct Banks {
    x0: i32,
    z0: i32,
    w: usize,
    h: usize,
    pub reach: f64,
    pub land: Vec<bool>,
    coast: Vec<bool>,
}

impl Banks {
    /// Water all over, from `min` to `max` in world blocks.
    pub fn new(min: (i32, i32), max: (i32, i32), reach: f64) -> Self {
        let (x0, z0) = (min.0.div_euclid(BANK_CELL), min.1.div_euclid(BANK_CELL));
        let w = (max.0.div_euclid(BANK_CELL) - x0 + 1) as usize;
        let h = (max.1.div_euclid(BANK_CELL) - z0 + 1) as usize;
        Self {
            x0,
            z0,
            w,
            h,
            reach,
            land: vec![false; w * h],
            coast: vec![false; w * h],
        }
    }

    /// The world x of each column's middle and the world z of each row's.
    pub fn centres(&self) -> (Vec<i32>, Vec<i32>) {
        let at = |c0: i32, n: usize| {
            (0..n as i32)
                .map(|i| (c0 + i) * BANK_CELL + BANK_CELL / 2)
                .collect()
        };
        (at(self.x0, self.w), at(self.z0, self.h))
    }

    /// A coastline, two cells wide so that no look slips through it at a slant.
    pub fn draw_coast(&mut self, line: &[(i32, i32)]) {
        for pair in line.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let n = (a.0 - b.0).abs().max((a.1 - b.1).abs()) / 2 + 1;
            for k in 0..=n {
                let t = f64::from(k) / f64::from(n);
                let x = f64::from(a.0) + f64::from(b.0 - a.0) * t;
                let z = f64::from(a.1) + f64::from(b.1 - a.1) * t;
                for side in [0.0, f64::from(BANK_CELL)] {
                    if let Some(i) = self.index(x + side, z) {
                        self.coast[i] = true;
                    }
                }
            }
        }
    }

    /// A world position in cells, a whole number at a cell's middle.
    fn cell(&self, p: (f64, f64)) -> (f64, f64) {
        let size = f64::from(BANK_CELL);
        (
            p.0 / size - f64::from(self.x0) - 0.5,
            p.1 / size - f64::from(self.z0) - 0.5,
        )
    }

    fn index(&self, x: f64, z: f64) -> Option<usize> {
        let i = (x.floor() as i32).div_euclid(BANK_CELL) - self.x0;
        let j = (z.floor() as i32).div_euclid(BANK_CELL) - self.z0;
        (i >= 0 && j >= 0 && (i as usize) < self.w && (j as usize) < self.h)
            .then(|| j as usize * self.w + i as usize)
    }

    /// How far from `p` towards `n` the bank stands; None where the water is open that far.
    fn bank(&self, p: (f64, f64), n: (f64, f64)) -> Option<f64> {
        let (mut run, mut t) = (0.0, 0.0);
        while t <= self.reach {
            if let Some(i) = self.index(p.0 + n.0 * t, p.1 + n.1 * t) {
                if self.coast[i] {
                    return Some(t - run);
                }
                run = if self.land[i] { run + 2.0 } else { 0.0 };
                if run > SKIP_LAND {
                    return Some(t - run);
                }
            }
            t += 2.0;
        }
        None
    }
}

/// The lines joined end to start, so that a river is followed from way to way.
fn chains(lines: &[Vec<(i32, i32)>]) -> Vec<Vec<(i32, i32)>> {
    let mut lines: Vec<_> = lines.iter().filter(|l| l.len() > 1).collect();
    // One order for every job, whatever order the archive gave.
    lines.sort();
    let mut from: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    let ends: HashSet<_> = lines.iter().map(|l| l[l.len() - 1]).collect();
    for (i, line) in lines.iter().enumerate() {
        from.entry(line[0]).or_default().push(i);
    }
    let mut used = vec![false; lines.len()];
    let heads = (0..lines.len()).filter(|&i| !ends.contains(&lines[i][0]));
    let mut out = Vec::new();
    for start in heads.chain(0..lines.len()) {
        if used[start] {
            continue;
        }
        used[start] = true;
        let mut chain = lines[start].clone();
        while let Some(&next) = from
            .get(&chain[chain.len() - 1])
            .and_then(|at| at.iter().find(|&&i| !used[i]))
        {
            used[next] = true;
            chain.extend_from_slice(&lines[next][1..]);
        }
        out.push(chain);
    }
    out
}

/// A place along a line where the river is measured.
struct At {
    p: (f64, f64),
    n: (f64, f64),
    /// The banks to either side, where both stand.
    banks: Option<(f64, f64)>,
    /// A coastline crossed the line on the way here from the place before.
    crossed: bool,
}

/// The places along a chain. They are set out segment by segment, the same in every job.
fn places(chain: &[(i32, i32)], banks: &Banks) -> Vec<At> {
    let mut spots = Vec::new();
    for pair in chain.windows(2) {
        let a = (f64::from(pair[0].0), f64::from(pair[0].1));
        let d = (f64::from(pair[1].0) - a.0, f64::from(pair[1].1) - a.1);
        let len = d.0.hypot(d.1);
        if len == 0.0 {
            continue;
        }
        let count = (len / SPACING).ceil() as usize;
        for k in 0..count {
            let t = (k as f64 + 0.5) / count as f64;
            spots.push(((a.0 + d.0 * t, a.1 + d.1 * t), (d.0 / len, d.1 / len)));
        }
    }
    (0..spots.len())
        .into_par_iter()
        .map(|i| {
            let p = spots[i].0;
            // Across the line as it runs over some hundred blocks, not across each bend.
            let (tx, tz) = spots[i.saturating_sub(4)..(i + 5).min(spots.len())]
                .iter()
                .fold((0.0, 0.0), |s, (_, t)| (s.0 + t.0, s.1 + t.1));
            let len = f64::hypot(tx, tz).max(1e-9);
            let n = (-tz / len, tx / len);
            let crossed = i > 0 && {
                let q = spots[i - 1].0;
                let steps = (f64::hypot(p.0 - q.0, p.1 - q.1) / 2.0).ceil().max(1.0);
                (0..=steps as usize).any(|s| {
                    let t = s as f64 / steps;
                    banks
                        .index(q.0 + (p.0 - q.0) * t, q.1 + (p.1 - q.1) * t)
                        .is_some_and(|c| banks.coast[c])
                })
            };
            At {
                p,
                n,
                banks: banks.bank(p, n).zip(banks.bank(p, (-n.0, -n.1))),
                crossed,
            }
        })
        .collect()
}

/// How much of the water across each place is river, 0 to 1: nothing where a side is open or
/// past a mouth, thinning out towards either.
fn shares(at: &[At]) -> Vec<f64> {
    let width = |i: usize| at[i].banks.map(|(l, r)| l + r);
    // Once a mouth has opened, the line runs on in the sea.
    let mut past_mouth = false;
    let open: Vec<bool> = (0..at.len())
        .map(|i| {
            let Some(w) = width(i) else { return true };
            // The latest coastline across the line, not so far back.
            past_mouth |= (i.saturating_sub(MOUTH_BACK)..=i)
                .rev()
                .find(|&j| at[j].crossed)
                .is_some_and(|mut j| {
                    // The width as the line came to it.
                    while j > 0 && at[j - 1].crossed {
                        j -= 1;
                    }
                    let mut before: Vec<f64> = (j.saturating_sub(5)..j).filter_map(width).collect();
                    before.sort_by(f64::total_cmp);
                    before
                        .get(before.len() / 2)
                        .is_some_and(|&c| w > MOUTH_OPENS * c && w > c + MOUTH_BY)
                });
            past_mouth
        })
        .collect();
    let mut left = vec![RAMP; at.len()];
    for order in [false, true] {
        let mut since = RAMP;
        for k in 0..at.len() {
            let i = if order { at.len() - 1 - k } else { k };
            since = if open[i] { 0 } else { (since + 1).min(RAMP) };
            left[i] = left[i].min(since);
        }
    }
    left.iter().map(|&k| k as f64 / RAMP as f64).collect()
}

/// Marks the river water of a job. `lines` are the rivers' lines in world blocks, running
/// downstream, and they and `banks` reach past the reach on every side of the job, so every
/// job marks the same.
#[allow(clippy::needless_range_loop)]
pub fn mark_river_water(
    land_cover: &mut LandCoverData,
    (world_width, world_height): (usize, usize),
    xzbbox: &XZBBox,
    lines: &[Vec<(i32, i32)>],
    banks: &Banks,
) {
    let (width, height) = (land_cover.width, land_cover.height);
    if width < 2 || height < 2 || world_width < 2 || world_height < 2 {
        return;
    }
    // The share of river of each cell of the bank grid, in 255ths.
    let mut share = vec![0u8; banks.w * banks.h];
    // And how much of it stays patched where the line has left the river.
    let mut fade = vec![0u8; banks.w * banks.h];
    let scale_x = (width as f64 - 1.0) / (world_width as f64 - 1.0);
    let scale_z = (height as f64 - 1.0) / (world_height as f64 - 1.0);
    // Whether the line is drawn as water of its own there: only that leaves a stripe.
    let drawn = |(x, z): (f64, f64)| {
        let (gx, gz) = (
            ((x - f64::from(xzbbox.min_x())) * scale_x).round(),
            ((z - f64::from(xzbbox.min_z())) * scale_z).round(),
        );
        gx >= 0.0 && gz >= 0.0 && land_cover.inland_water.near(gx as usize, gz as usize)
    };
    for chain in chains(lines) {
        let at = places(&chain, banks);
        let shares = shares(&at);
        for (place, _) in at
            .iter()
            .zip(&shares)
            .filter(|(place, &s)| s == 0.0 && drawn(place.p))
        {
            fade_round(&mut fade, banks, place.p, FADE_M * banks.reach / REACH_M);
        }
        for (i, pair) in at.windows(2).enumerate() {
            let (a, b) = (&pair[0], &pair[1]);
            let (Some(da), Some(db)) = (a.banks, b.banks) else {
                continue;
            };
            let value = (shares[i].min(shares[i + 1]) * 255.0) as u8;
            if value == 0 {
                continue;
            }
            for (side, la, lb) in [(1.0, da.0, db.0), (-1.0, da.1, db.1)] {
                let far = |s: &At, d: f64| {
                    let d = side * (d + f64::from(BANK_CELL));
                    (s.p.0 + s.n.0 * d, s.p.1 + s.n.1 * d)
                };
                let (fa, fb) = (far(a, la), far(b, lb));
                for corners in [[a.p, b.p, fb], [a.p, fb, fa]] {
                    fill(&mut share, banks.w, corners.map(|c| banks.cell(c)), value);
                }
            }
        }
    }
    take_side_waters(&mut share, banks);
    let inland = &mut land_cover.inland_water;
    for z in 0..height {
        for x in 0..width {
            if land_cover.grid[z][x] != LC_WATER {
                continue;
            }
            let (wx, wz) = (
                f64::from(xzbbox.min_x()) + (x as f64 / scale_x).round(),
                f64::from(xzbbox.min_z()) + (z as f64 / scale_z).round(),
            );
            let (s, f) = banks.index(wx, wz).map_or((0, 0), |c| (share[c], fade[c]));
            let river = (s > 0 && patched(wx, wz, 0.8, 110, f64::from(s) / 255.0))
                || (f > 0 && patched(wx, wz, 0.5, 111, f64::from(f) / 255.0));
            if river {
                inland.set(x, z);
                if let Some(near) = inland.near_mut() {
                    near.set(x, z);
                }
            } else if f > 0 && s < u8::MAX {
                inland.unset(x, z);
            }
        }
    }
}

/// Fades out from `FADE_SHARE` at `p` to nothing `radius` blocks away, on the bank grid.
fn fade_round(fade: &mut [u8], banks: &Banks, p: (f64, f64), radius: f64) {
    let (cx, cz) = banks.cell(p);
    let r = radius / f64::from(BANK_CELL);
    let span =
        |c: f64, n: usize| (c - r).max(0.0) as usize..((c + r).ceil().max(0.0) as usize + 1).min(n);
    for z in span(cz, banks.h) {
        for x in span(cx, banks.w) {
            let d = f64::hypot(x as f64 - cx, z as f64 - cz) / r;
            let value = (FADE_SHARE * (1.0 - d).max(0.0) * 255.0) as u8;
            let cell = &mut fade[z * banks.w + x];
            *cell = (*cell).max(value);
        }
    }
}

/// Docks and side arms: small water closed in by land and the river is river too. The open
/// sea runs on to the grid's edge or holds too much.
fn take_side_waters(share: &mut [u8], banks: &Banks) {
    let (w, h) = (banks.w, banks.h);
    let water = |i: usize, share: &[u8]| !banks.land[i] && !banks.coast[i] && share[i] == 0;
    let mut seen = vec![false; w * h];
    for start in 0..w * h {
        if seen[start] || !water(start, share) {
            continue;
        }
        seen[start] = true;
        let (mut cells, mut next) = (vec![start], 0);
        let (mut at_edge, mut at_river) = (false, false);
        while next < cells.len() {
            let i = cells[next];
            next += 1;
            let (x, z) = (i % w, i / w);
            at_edge |= x == 0 || z == 0 || x + 1 == w || z + 1 == h;
            let around = [
                (x > 0).then(|| i - 1),
                (x + 1 < w).then(|| i + 1),
                (z > 0).then(|| i - w),
                (z + 1 < h).then(|| i + w),
            ];
            for j in around.into_iter().flatten() {
                at_river |= share[j] == u8::MAX;
                if !seen[j] && water(j, share) {
                    seen[j] = true;
                    cells.push(j);
                }
            }
        }
        if at_river && !at_edge && cells.len() <= SIDE_WATER {
            for i in cells {
                share[i] = u8::MAX;
            }
        }
    }
}

/// Raises the cells of a grid `w` wide inside a triangle to `value`.
fn fill(grid: &mut [u8], w: usize, c: [(f64, f64); 3], value: u8) {
    let h = grid.len() / w;
    let low = c[0].1.min(c[1].1).min(c[2].1).ceil().max(0.0) as usize;
    let high = c[0].1.max(c[1].1).max(c[2].1).floor().min(h as f64 - 1.0);
    let mut z = low;
    while z as f64 <= high {
        let (mut from, mut to) = (f64::MAX, f64::MIN);
        for (a, b) in [(c[0], c[1]), (c[1], c[2]), (c[2], c[0])] {
            let zf = z as f64;
            if (a.1 - zf) * (b.1 - zf) <= 0.0 && a.1 != b.1 {
                let x = a.0 + (b.0 - a.0) * (zf - a.1) / (b.1 - a.1);
                (from, to) = (from.min(x), to.max(x));
            }
        }
        let (from, to) = (from.floor().max(0.0), to.ceil().min(w as f64 - 1.0));
        if from <= to {
            for cell in &mut grid[z * w + from as usize..=z * w + to as usize] {
                *cell = (*cell).max(value);
            }
        }
        z += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::super::InlandWater;
    use super::*;

    #[test]
    fn the_read_past_a_job_covers_what_the_rule_looks_at() {
        // Colouring reach, the bank beyond it, and the mouth looked for back along the line.
        assert!(READ_PAST_M >= 2.0 * REACH_M + MOUTH_BACK as f64 * SPACING);
    }

    const SIDE: i32 = 1200;

    /// The water marked river on a square of water and land, with one river line.
    fn marked(
        land: impl Fn(i32, i32) -> bool,
        line: &[(i32, i32)],
        coast: &[Vec<(i32, i32)>],
    ) -> InlandWater {
        marked_over(land, line, coast, |_, _| false)
    }

    /// The same, with `channel` already marked, as a drawn channel is.
    fn marked_over(
        land: impl Fn(i32, i32) -> bool,
        line: &[(i32, i32)],
        coast: &[Vec<(i32, i32)>],
        channel: impl Fn(i32, i32) -> bool,
    ) -> InlandWater {
        let side = SIDE as usize;
        let grid = (0..SIDE)
            .map(|z| {
                (0..SIDE)
                    .map(|x| if land(x, z) { 30 } else { LC_WATER })
                    .collect()
            })
            .collect();
        let mut lc = LandCoverData {
            grid,
            water_distance: vec![vec![0; side]; side],
            water_blend_cache: Default::default(),
            beach_tiles: Default::default(),
            inland_water: InlandWater::new(side, side),
            width: side,
            height: side,
            cells_per_meter: 1.0,
        };
        for z in 0..SIDE {
            for x in (0..SIDE).filter(|&x| channel(x, z)) {
                lc.inland_water.set(x as usize, z as usize);
            }
        }
        let mut banks = Banks::new((-400, -400), (SIDE + 400, SIDE + 400), 300.0);
        let (xs, zs) = banks.centres();
        banks.land = zs
            .iter()
            .flat_map(|&z| xs.iter().map(move |&x| (x, z)))
            .map(|(x, z)| land(x, z))
            .collect();
        for c in coast {
            banks.draw_coast(c);
        }
        let bbox = XZBBox::rect_from_min_max(0, 0, SIDE - 1, SIDE - 1).unwrap();
        mark_river_water(&mut lc, (side, side), &bbox, &[line.to_vec()], &banks);
        lc.inland_water
    }

    /// A river 200 wide running east at z 500..700.
    fn banks_of_river(z: i32) -> bool {
        !(500..700).contains(&z)
    }

    #[test]
    fn a_river_is_river_from_bank_to_bank_but_not_past_its_line() {
        let w = marked(|_, z| banks_of_river(z), &[(0, 600), (600, 600)], &[]);
        assert!(w.get(300, 505) && w.get(300, 695));
        assert!(!w.get(700, 600), "past the end of the line");
    }

    #[test]
    fn a_line_in_the_open_sea_leaves_no_hard_stripe() {
        // Open water north of z 700, so the line at z 600 runs in the sea.
        let w = marked_over(
            |_, z| z >= 700,
            &[(0, 600), (1100, 600)],
            &[],
            |_, z| (592..608).contains(&z),
        );
        let river = |z0: i32, z1: i32| {
            (100..1000)
                .flat_map(|x| (z0..z1).map(move |z| (x, z)))
                .filter(|&(x, z)| w.get(x as usize, z as usize))
                .count()
        };
        // The drawn channel is broken up, with patches beside it, none past the fade.
        let (on, beside, far) = (river(592, 608), river(608, 624), river(640, 656));
        assert!(on > 1000 && on < 900 * 16, "{on}");
        assert!(beside > 0, "{beside}");
        assert!(far < on, "{far} {on}");
        assert_eq!(river(400, 520), 0);
    }

    #[test]
    fn an_open_side_is_sea() {
        // The north bank ends at x 600: east of it the line runs along an open beach.
        let w = marked(
            |x, z| z >= 700 || (z < 500 && x < 600),
            &[(0, 600), (1100, 600)],
            &[],
        );
        assert!(w.get(300, 600));
        assert!(!w.get(900, 600) && !w.get(900, 100));
    }

    #[test]
    fn sea_behind_a_spit_stays_sea() {
        // A spit 80 wide north of the river, open sea beyond it.
        let w = marked(
            |_, z| (420..500).contains(&z) || z >= 700,
            &[(0, 600), (1100, 600)],
            &[],
        );
        assert!(w.get(500, 510));
        assert!(!w.get(500, 300));
    }

    #[test]
    fn a_line_running_into_a_bay_past_a_closed_mouth_ends_there() {
        // A channel 80 wide, its mouth closed by coastline at x 500, a bay 500 wide beyond.
        let land = |x: i32, z: i32| {
            if x < 500 {
                !(560..640).contains(&z)
            } else {
                !(350..850).contains(&z)
            }
        };
        let line = [(0, 600), (1100, 600)];
        let w = marked(land, &line, &[vec![(500, 540), (500, 660)]]);
        assert!(w.get(200, 600));
        assert!(!w.get(800, 600) && !w.get(800, 400));
    }

    #[test]
    fn an_estuary_with_coastline_on_both_banks_is_river() {
        // Coastline along both banks, and across the line where the tide's mapping begins.
        let coast = [
            vec![(100, 500), (1200, 500)],
            vec![(100, 700), (1200, 700)],
            vec![(100, 500), (100, 700)],
        ];
        let w = marked(|_, z| banks_of_river(z), &[(0, 600), (1100, 600)], &coast);
        assert!(w.get(600, 520) && w.get(600, 680));
    }
}
