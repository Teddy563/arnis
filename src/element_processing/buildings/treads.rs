//! Windows on walls off the grid (`--regional-style on`). Such a wall climbs in treads of a few
//! blocks. Laid out by the run, windows and piers fell across the steps and the front hung like
//! a curtain; here every window keeps to one tread, and what is left is solid wall.

use super::*;

/// How far [`WallColumn::slot_at`] is asked along the wall.
const REACH: i32 = 3;
/// Widest shop opening laid over one window.
const SHOP_OPENING_MAX: i32 = 5;

/// Slots of one column on a stepped run, in place of its run's `BayLayout`.
#[derive(Clone, Copy)]
pub(super) struct TreadBays {
    near: [BaySlot; (2 * REACH + 1) as usize],
    pub shop: BaySlot,
    /// Columns of the tread.
    pub tread: i32,
    /// The windows beside the column have both jambs on their treads, as nearly all of the wall
    /// have, and are dressed like a straight wall's; else none of the wall is.
    pub framed: bool,
}

impl TreadBays {
    pub fn slot_at(&self, d: i32) -> BaySlot {
        usize::try_from(d + REACH)
            .ok()
            .and_then(|i| self.near.get(i))
            .copied()
            .unwrap_or(BaySlot::End)
    }
}

/// A wall as a row of treads, and which tread each of its columns is on.
struct Steps {
    of: Vec<usize>,
    /// First column of each tread and the one past its last.
    ends: Vec<(i32, i32)>,
    /// Whether a tread stands proud of its neighbour at either end, where glass would show
    /// its side.
    proud: Vec<(bool, bool)>,
}

impl Steps {
    fn new(treads: &[i32], proud: Vec<(bool, bool)>) -> Self {
        let mut steps = Self {
            of: Vec::new(),
            ends: Vec::with_capacity(treads.len()),
            proud,
        };
        for (i, &len) in treads.iter().enumerate() {
            let from = steps.of.len() as i32;
            steps.of.resize((from + len) as usize, i);
            steps.ends.push((from, from + len));
        }
        steps
    }

    fn len(&self) -> i32 {
        self.of.len() as i32
    }

    fn tread(&self, p: i32) -> (i32, i32) {
        self.ends[self.of[p as usize]]
    }

    /// Whether `width` columns from `p` stand on one tread, clear of both corners of the wall.
    fn holds(&self, p: i32, width: i32) -> bool {
        p >= 1 && p + width < self.len() && self.tread(p).1 >= p + width
    }

    /// Whether they leave a jamb where their tread stands proud.
    fn sheltered(&self, p: i32, width: i32) -> bool {
        let (from, to) = self.tread(p);
        let proud = self.proud[self.of[p as usize]];
        (p > from || !proud.0) && (p + width < to || !proud.1)
    }

    /// Whether they stand against a step though their tread has room for a jamb on both sides.
    fn cramped(&self, p: i32, width: i32) -> bool {
        let (from, to) = self.tread(p);
        to - from >= width + 2 && !self.framed(p, width)
    }

    /// Whether they also leave a jamb on the tread at either side.
    fn framed(&self, p: i32, width: i32) -> bool {
        let (from, to) = self.tread(p);
        p > from && p + width < to
    }
}

/// The windows a wall asks for, before its steps are looked at.
#[derive(Clone, Copy, Debug)]
struct Asked {
    window: i32,
    pier: i32,
    /// Blocks of real wall to a column: 1 along the grid, 1.41 on the diagonal.
    stretch: f64,
}

/// First columns of `count` windows `width` wide, their distances as near `apart` as the steps
/// allow and each as near its place on a grid that starts at `first`.
fn settle(
    steps: &Steps,
    (count, width, gap): (i32, i32, i32),
    first: f64,
    apart: f64,
) -> Option<Vec<i32>> {
    /// Columns a window may leave its place by.
    const STRAY: i32 = 3;
    /// Weight of leaving the grid against an uneven distance.
    const GRID: f64 = 0.15;
    /// Of glass that shows its side.
    const BARE: f64 = 1.5;
    /// Of a window that stands against a step without need.
    const CRAMPED: f64 = 0.8;
    let place = |i: i32| first + f64::from(i) * apart;
    let states = (2 * STRAY + 1) as usize;
    let mut best: Vec<f64> = Vec::new();
    let mut came: Vec<Vec<usize>> = Vec::with_capacity(count as usize);
    let column = |i: i32, s: usize| place(i).round() as i32 - STRAY + s as i32;
    for i in 0..count {
        let mut next = vec![f64::INFINITY; states];
        let mut from = vec![0; states];
        for (s, cost) in next.iter_mut().enumerate() {
            let p = column(i, s);
            if !steps.holds(p, width) {
                continue;
            }
            let off = f64::from(p) - place(i);
            let bare = f64::from(u8::from(!steps.sheltered(p, width)));
            let cramped = f64::from(u8::from(steps.cramped(p, width)));
            let here = GRID * off * off + BARE * bare + CRAMPED * cramped;
            if i == 0 {
                *cost = here;
                continue;
            }
            for (q, before) in best.iter().enumerate() {
                let d = p - column(i - 1, q);
                if d < width + gap || !before.is_finite() {
                    continue;
                }
                let uneven = f64::from(d) - apart;
                let sum = before + here + uneven * uneven;
                if sum < *cost {
                    (*cost, from[s]) = (sum, q);
                }
            }
        }
        best = next;
        came.push(from);
    }
    let mut at = (0..states).min_by(|&a, &b| best[a].total_cmp(&best[b]))?;
    if !best[at].is_finite() {
        return None;
    }
    let mut starts = vec![0; count as usize];
    for i in (0..count).rev() {
        starts[i as usize] = column(i, at);
        at = came[i as usize][at];
    }
    Some(starts)
}

/// How far a front is from an even row of the windows asked for; less is better.
fn fault(steps: &Steps, asked: Asked, floor: i32, width: i32, starts: &[i32]) -> f64 {
    let len = f64::from(steps.len());
    let gaps: Vec<f64> = starts
        .windows(2)
        .map(|w| f64::from(w[1] - w[0] - width))
        .collect();
    let mean = gaps.iter().sum::<f64>() / gaps.len().max(1) as f64;
    let spread = if gaps.is_empty() {
        0.0
    } else {
        let var = gaps.iter().map(|g| (g - mean).powi(2)).sum::<f64>() / gaps.len() as f64;
        // By the distance of the windows: a step makes any gap a column more or less.
        var.sqrt() / (mean + f64::from(width))
    };
    // On the diagonal the piers asked for are fewer columns, but never under `floor`.
    let pier = (f64::from(asked.pier) / asked.stretch).max(f64::from(floor));
    let window = f64::from(asked.window) / asked.stretch.min(1.2);
    let share = window / (window + pier);
    let glass = f64::from(starts.len() as i32 * width) / len;
    let dark = ((share - glass) / share).max(0.0);
    let bright = ((glass - share) / share).max(0.0);
    let narrow = f64::from(asked.window - width) / f64::from(asked.window);
    // One column is a slit where two or more were asked for; two for three are still a window.
    let narrow = if width > 1 { 0.5 } else { 0.8 } * narrow;
    let sparse = (mean - pier - 1.0).max(0.0);
    // Room for one more window between two.
    let longest = gaps.iter().fold(0.0, |a: f64, &g| a.max(g));
    let hole = (longest - 2.0 * pier - f64::from(width)).max(0.0);
    let last = starts.last().map_or(0, |p| p + width);
    let lopsided = f64::from((starts.first().copied().unwrap_or(0) - (steps.len() - last)).abs());
    let bare = starts
        .iter()
        .filter(|&&p| !steps.sheltered(p, width))
        .count() as f64
        / starts.len().max(1) as f64;
    let cramped = starts.iter().filter(|&&p| steps.cramped(p, width)).count() as f64
        / starts.len().max(1) as f64;
    // A wall with room for it turns its corners on two columns, as a straight one does.
    let ends = [starts.first().copied().unwrap_or(2), steps.len() - last];
    let thin = if steps.len() < 3 * (asked.window + asked.pier) {
        0.0
    } else {
        ends.iter().filter(|&&e| e < 2).count() as f64
    };
    // An end left blank for longer than the pier between two windows, by its columns.
    let pause = if gaps.is_empty() { pier } else { mean };
    let blank: f64 = ends
        .iter()
        .map(|&e| (f64::from(e) - pause - 1.0).max(0.0))
        .sum();
    // Of two rows alike, the one that sits in the middle of its treads.
    let off_tread = starts
        .iter()
        .map(|&p| {
            let (from, to) = steps.tread(p);
            f64::from((2 * p + width - from - to).abs())
        })
        .sum::<f64>()
        / starts.len().max(1) as f64;
    2.5 * spread
        + 1.5 * dark
        + 0.5 * bright
        + narrow
        + 0.2 * sparse
        + 0.2 * hole
        + 0.08 * lopsided
        + 0.35 * bare
        + 0.4 * cramped
        + 0.1 * thin
        + 0.12 * blank
        + 0.01 * off_tread
}

/// Windows along a wall of steps: all of one width, each on one tread, on a grid along the
/// real wall. As their first columns and their width.
fn grid(steps: &Steps, asked: Asked) -> Option<(Vec<i32>, i32)> {
    let len = steps.len();
    // Windows as wide as most treads hold with a jamb: wider ones fit on a few and leave the
    // rest of the wall blank.
    let mut lengths: Vec<i32> = steps
        .of
        .iter()
        .map(|&t| steps.ends[t].1 - steps.ends[t].0)
        .collect();
    lengths.sort_unstable();
    let usual = lengths.get(lengths.len() / 2).copied().unwrap_or(1);
    let asked = Asked {
        window: asked.window.min((usual - 1).max(2)),
        ..asked
    };
    // Short treads make a pier of one column read as a fold in a curtain.
    let floor = if len < 3 * steps.ends.len() as i32 {
        2
    } else {
        1
    };
    // A wall as long as three bays has two windows at least, a longer one two for every three.
    // By its true length: on the diagonal nine columns are twelve blocks and more.
    let bays = f64::from(len) * asked.stretch / f64::from(asked.window + asked.pier);
    let least = if bays >= 2.9 {
        ((bays * 0.7) as i32).max(2)
    } else {
        1
    };
    let mut best: Option<(f64, Vec<i32>, i32)> = None;
    for width in (1..=asked.window).rev() {
        // Narrower windows stand closer.
        let pier = f64::from(asked.pier) / asked.stretch;
        let pier = (pier * f64::from(width) / f64::from(asked.window)).max(f64::from(floor));
        let fits = (f64::from(len - 2) + pier) / (f64::from(width) + pier);
        let most = fits.ceil() as i32 + 1;
        for count in (most - 5).max(1)..=most {
            for end in [2, 3, 4, 5, 6, 8] {
                // Half columns of solid wall at either end.
                let first = f64::from(end) / 2.0;
                let (first, apart) = if count == 1 {
                    (f64::from(len - width) / 2.0, 0.0)
                } else {
                    let span = f64::from(len - width) - 2.0 * first;
                    (first, span / f64::from(count - 1))
                };
                if count > 1 && apart < f64::from(width + floor) {
                    continue;
                }
                let Some(starts) = settle(steps, (count, width, floor), first, apart) else {
                    continue;
                };
                // By its share: a few wide windows on a long wall beat many slits.
                let missing = f64::from((least - count).max(0)) / f64::from(least)
                    + if count == 1 && least > 1 { 0.8 } else { 0.0 };
                let fault = fault(steps, asked, floor, width, &starts) + missing;
                if best.as_ref().is_none_or(|b| fault < b.0 - 1e-9) {
                    best = Some((fault, starts, width));
                }
                if count == 1 {
                    break;
                }
            }
        }
    }
    best.map(|(_, starts, width)| (starts, width))
}

/// Shop openings about the windows over them: as wide as three walls in four allow, the rest as
/// wide as they can be. Each holds the whole window over it. As first columns and widths.
fn openings(steps: &Steps, starts: &[i32], width: i32) -> Vec<(i32, i32)> {
    let widest = SHOP_OPENING_MAX.max(width);
    let lay = |wide: i32| -> Vec<(i32, i32)> {
        let mut out: Vec<(i32, i32)> = Vec::with_capacity(starts.len());
        for (i, &p) in starts.iter().enumerate() {
            let from = out.last().map_or(1, |&(q, w)| q + w + 1);
            // The next opening keeps the window over it and a pier.
            let to = starts.get(i + 1).map_or(steps.len() - 1, |n| n - 1);
            let best = (width..=wide).rev().find_map(|w| {
                (p + width - w..=p)
                    .filter(|&q| q >= from && q + w <= to && steps.holds(q, w))
                    .min_by_key(|&q| (!steps.sheltered(q, w), (2 * q + w - 2 * p - width).abs()))
                    .map(|q| (q, w))
            });
            out.push(best.unwrap_or((p, width)));
        }
        out
    };
    (width + 1..=widest)
        .rev()
        .map(|wide| (wide, lay(wide)))
        .find(|(wide, laid)| {
            let full = laid.iter().filter(|(_, w)| w == wide).count();
            full * 4 >= laid.len() * 3
        })
        .map_or_else(|| lay(width), |(_, laid)| laid)
}

/// As a slot per column.
fn slots(len: i32, windows: &[(i32, i32)]) -> Vec<BaySlot> {
    let mut out = vec![BaySlot::End; len as usize];
    if let (Some(first), Some(last)) = (windows.first(), windows.last()) {
        out[first.0 as usize..last.0 as usize].fill(BaySlot::Pier);
    }
    for (bay, &(from, width)) in (0..).zip(windows) {
        for k in 0..width {
            out[(from + k) as usize] = BaySlot::Window { k, width, bay };
        }
    }
    out
}

/// A shopfront whose frame stands beside its openings; the middle of a wide pier is wall, and
/// so are all piers between openings of one column, which a frame would outweigh.
fn framed_piers(shop: &[BaySlot]) -> Vec<BaySlot> {
    let open = |i: usize| shop.get(i).is_some_and(|s| s.is_wide_window());
    (0..shop.len())
        .map(|i| match shop[i] {
            BaySlot::Pier if !open(i + 1) && !(i > 0 && open(i - 1)) => BaySlot::End,
            slot => slot,
        })
        .collect()
}

/// Blocks of real wall to a column. By pieces, as a run may bend.
fn stretch(line: &[(i32, i32)]) -> f64 {
    const PIECE: usize = 12;
    let mut real = 0.0;
    let mut from = 0;
    while from + 1 < line.len() {
        let to = (from + PIECE).min(line.len() - 1);
        let (a, b) = (line[from], line[to]);
        real += f64::from(b.0 - a.0).hypot(f64::from(b.1 - a.1));
        from = to;
    }
    (real / (line.len().max(2) - 1) as f64).clamp(1.0, std::f64::consts::SQRT_2)
}

/// Whether the building's windows are holes in a wall, which this file lays out.
fn applies(config: &BuildingConfig) -> bool {
    config.whole_bays
        && !config.several
        && config.has_windows
        && config.punched_windows()
        && !is_glass_wall(config.wall_block)
}

/// Gives the columns of every stepped run their windows by the tread.
pub(super) fn lay(columns: &mut [WallColumn], config: &BuildingConfig) {
    if !applies(config) {
        return;
    }
    let runs = columns.iter().map(|c| c.run + 1).max().unwrap_or(0);
    let mut members: Vec<Vec<usize>> = vec![Vec::new(); runs];
    for (i, c) in columns.iter().enumerate() {
        members[c.run].push(i);
    }
    for mut run in members {
        run.sort_by_key(|&i| columns[i].pos);
        // Loggias and an axis are laid out for the run they stand on.
        let own = |&i: &usize| {
            let c = &columns[i];
            c.loggia || config.axis.is_some_and(|a| a.seg == c.seg)
        };
        // Where the map doubles a point, the column has no direction and takes its neighbour's.
        let Some(mut facing) = run
            .iter()
            .map(|&i| columns[i].normal)
            .find(|&n| n != (0, 0))
        else {
            continue;
        };
        if run.iter().any(own) {
            continue;
        }
        let mut line = run.clone();
        line.dedup_by_key(|i| columns[*i].pos);
        let mut treads = vec![1];
        let mut proud = vec![(false, false)];
        for pair in line.windows(2) {
            let (a, b) = (&columns[pair[0]], &columns[pair[1]]);
            let turned = b.normal != (0, 0) && b.normal != facing;
            let out = (b.x - a.x) * facing.0 + (b.z - a.z) * facing.1;
            let level = !turned && out == 0;
            if turned {
                facing = b.normal;
            }
            match treads.last_mut() {
                Some(n) if level => *n += 1,
                _ => {
                    treads.push(1);
                    if let Some(before) = proud.last_mut() {
                        before.1 = out <= 0;
                    }
                    proud.push((out >= 0, false));
                }
            }
        }
        // A short run with a step or none keeps its bays, as does one whose positions have gaps.
        if treads.len() < 2 || line.len() as i32 != columns[line[0]].upper.len {
            continue;
        }
        let laid = columns[line[0]].upper;
        let wall: Vec<(i32, i32)> = line.iter().map(|&i| (columns[i].x, columns[i].z)).collect();
        let asked = Asked {
            window: laid.window.max(config.bays.window),
            pier: laid.pier.max(1),
            stretch: stretch(&wall),
        };
        let steps = Steps::new(&treads, proud);
        let (starts, width) = grid(&steps, asked).unwrap_or_default();
        let windows: Vec<(i32, i32)> = starts.iter().map(|&p| (p, width)).collect();
        let upper = slots(steps.len(), &windows);
        let shop = if config.masonry_lobby() {
            upper.clone()
        } else {
            framed_piers(&slots(steps.len(), &openings(&steps, &starts, width)))
        };
        let jambed = starts.iter().filter(|&&p| steps.framed(p, width)).count();
        let framed = jambed * 4 >= starts.len() * 3;
        let dressed = |p: i32| {
            framed
                && windows
                    .iter()
                    .filter(|&&(q, w)| q - 1 <= p && p <= q + w)
                    .all(|&(q, w)| steps.framed(q, w))
        };
        let gap = starts
            .windows(2)
            .map(|w| w[1] - w[0] - width)
            .min()
            .unwrap_or(asked.pier);
        // A pier of two has room for a shutter of either window.
        let gap = if gap >= 2 {
            gap.max(config.bays.pier)
        } else {
            gap
        };
        for i in run {
            let c = &mut columns[i];
            let at = |p: i32| {
                usize::try_from(p)
                    .ok()
                    .and_then(|p| upper.get(p))
                    .copied()
                    .unwrap_or(BaySlot::End)
            };
            let (from, to) = steps.tread(c.pos);
            c.treads = Some(TreadBays {
                near: std::array::from_fn(|d| at(c.pos + d as i32 - REACH)),
                shop: shop[c.pos as usize],
                tread: to - from,
                framed: dressed(c.pos) && c.normal != (0, 0),
            });
            c.upper.count = starts.len() as i32;
            c.upper.window = width.max(1);
            c.upper.pier = gap;
        }
    }
}

/// Walls stepped in under the eave take the windows of the outline a block out. Runs that do not
/// follow it keep their own.
pub(super) fn follow_outline(columns: &mut [WallColumn], outline: &[WallColumn]) {
    let facing: FnvHashMap<(i32, i32, (i32, i32)), &WallColumn> = outline
        .iter()
        .filter(|c| c.treads.is_some())
        .map(|c| ((c.x, c.z, c.normal), c))
        .collect();
    let runs = columns.iter().map(|c| c.run + 1).max().unwrap_or(0);
    // By run: the outline's run and how far along it, while all columns agree.
    let mut found: Vec<Option<(usize, i32)>> = vec![None; runs];
    let mut broken = vec![false; runs];
    for c in columns.iter() {
        let o = facing.get(&(c.x + c.normal.0, c.z + c.normal.1, c.normal));
        let here = o.map(|o| (o.run, o.pos - c.pos));
        // No glass on the corner a shorter wall ends at.
        let corner =
            c.corner() && o.is_some_and(|o| o.slot().is_window() || o.shop_slot().is_window());
        broken[c.run] |= here.is_none() || corner || found[c.run].is_some_and(|f| Some(f) != here);
        found[c.run] = here;
    }
    for c in columns.iter_mut().filter(|c| !broken[c.run]) {
        if let Some(o) = facing.get(&(c.x + c.normal.0, c.z + c.normal.1, c.normal)) {
            c.treads = o.treads;
            c.upper.count = o.upper.count;
            c.upper.window = o.upper.window;
            c.upper.pier = o.upper.pier;
        }
    }
}

/// The columns balconies are planned on: the outline's, and the built wall's own (`true`) where
/// it goes by treads, so each hangs before the window that is there.
pub(super) fn balcony_columns(
    outline: &[WallColumn],
    wall: &[WallColumn],
    stepped_in: bool,
) -> Vec<(WallColumn, bool)> {
    let own = wall.iter().filter(|c| stepped_in && c.treads.is_some());
    outline
        .iter()
        .map(|&c| (c, false))
        .chain(own.map(|&c| (c, true)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::style_tests::test_config;
    use super::*;

    /// A wall whose every tread but the first stands proud of the one before it.
    fn climbing(treads: &[i32]) -> Steps {
        let proud = (0..treads.len()).map(|i| (i > 0, false)).collect();
        Steps::new(treads, proud)
    }

    /// The upper windows of a wall, treads apart, and the shop openings under them.
    fn drawn(treads: &[i32], window: i32, pier: i32, stretch: f64) -> (String, String) {
        let steps = climbing(treads);
        let asked = Asked {
            window,
            pier,
            stretch,
        };
        let (starts, width) = grid(&steps, asked).unwrap_or_default();
        let windows: Vec<(i32, i32)> = starts.iter().map(|&p| (p, width)).collect();
        let shop = openings(&steps, &starts, width);
        let draw = |windows: &[(i32, i32)]| {
            let slots = slots(steps.len(), windows);
            let tread = |&(from, to): &(i32, i32)| -> String {
                slots[from as usize..to as usize]
                    .iter()
                    .map(|s| if s.is_window() { '=' } else { '#' })
                    .collect()
            };
            steps.ends.iter().map(tread).collect::<Vec<_>>().join("|")
        };
        (draw(&windows), draw(&shop))
    }

    #[test]
    fn windows_keep_to_their_treads_and_to_their_distance() {
        let upper = |treads: &[i32], window, pier| drawn(treads, window, pier, 1.0).0;
        assert_eq!(upper(&[4, 4, 4], 2, 2), "#==#|#==#|#==#");
        assert_eq!(upper(&[5; 4], 1, 4), "##=##|##=##|##=##|##=##");
        // Two wide has no room on the diagonal, where every second or third column is glass.
        let diagonal = drawn(&[1; 16], 2, 1, 1.41).0.replace('|', "");
        assert_eq!(diagonal.matches('=').count(), 5, "{diagonal}");
        assert!(!diagonal.contains("=="), "{diagonal}");
        // Too short for a tread of its own: a window beside the step, not a blind wall.
        assert!(upper(&[2, 2], 2, 1).contains('='));
        // The shop opens wider about the same axes.
        assert_eq!(drawn(&[6, 6, 6], 2, 4, 1.0).1, "#====#|#====#|#====#");
    }

    /// A slanted wall as long as three bays has two windows at least, and no two stand farther
    /// apart than a window left out would leave them.
    #[test]
    fn a_long_wall_is_not_left_blank() {
        for (window, pier) in [(1, 2), (2, 1), (2, 2), (2, 3), (3, 2)] {
            for len in 3 * (window + pier)..50 {
                for rise in 2..=len {
                    let mut treads = vec![1];
                    for w in bresenham_line(0, 0, 0, len, 0, rise).windows(2) {
                        if w[0].2 == w[1].2 {
                            *treads.last_mut().unwrap() += 1;
                        } else {
                            treads.push(1);
                        }
                    }
                    let steps = climbing(&treads);
                    let asked = Asked {
                        window,
                        pier,
                        stretch: f64::from(len).hypot(f64::from(rise)) / f64::from(len),
                    };
                    let (starts, width) = grid(&steps, asked).expect("a window");
                    let bays = f64::from(len).hypot(f64::from(rise)) / f64::from(window + pier);
                    assert!(
                        starts.len() >= 2 && starts.len() as f64 >= bays * 0.35,
                        "{window}+{pier} {treads:?}: {starts:?}"
                    );
                    let widest = starts.windows(2).map(|w| w[1] - w[0] - width).max();
                    assert!(
                        widest <= Some((2 * pier + window + 2).max(6)),
                        "{window}+{pier} {treads:?}: {starts:?}"
                    );
                }
            }
        }
    }

    /// Walls at every slope and of many lengths: one width of window on each, never over a
    /// step, and gaps that differ by little.
    #[test]
    fn a_slanted_wall_has_an_even_row_of_like_windows() {
        let (mut spread, mut walls) = (0.0, 0);
        for (window, pier) in [(1, 2), (2, 1), (2, 2), (3, 2)] {
            for len in 12..60 {
                for rise in 2..=len {
                    let mut treads = vec![1];
                    let line = bresenham_line(0, 0, 0, len, 0, rise);
                    for w in line.windows(2) {
                        if w[0].2 == w[1].2 {
                            *treads.last_mut().unwrap() += 1;
                        } else {
                            treads.push(1);
                        }
                    }
                    let steps = climbing(&treads);
                    let stretch = f64::from(len).hypot(f64::from(rise)) / f64::from(len);
                    let asked = Asked {
                        window,
                        pier,
                        stretch,
                    };
                    let (starts, width) = grid(&steps, asked).expect("a window");
                    let gaps: Vec<i32> = starts.windows(2).map(|w| w[1] - w[0] - width).collect();
                    assert!(starts.iter().all(|&p| steps.holds(p, width)));
                    assert!(gaps.iter().all(|&g| g >= 1), "{treads:?} {starts:?}");
                    if gaps.len() >= 2 {
                        let mean = f64::from(gaps.iter().sum::<i32>()) / gaps.len() as f64;
                        let var = gaps
                            .iter()
                            .map(|&g| (f64::from(g) - mean).powi(2))
                            .sum::<f64>();
                        spread += (var / gaps.len() as f64).sqrt() / mean;
                        walls += 1;
                    }
                }
            }
        }
        let spread = spread / f64::from(walls);
        assert!(spread < 0.15, "spread {spread}");
    }

    /// Walls at every angle, laid out as the generator does: no window over a step.
    #[test]
    fn no_window_folds_over_a_step() {
        for archetype in [
            WindowArchetype::Portrait,
            WindowArchetype::Wide,
            WindowArchetype::Ribbon,
        ] {
            let mut config = BuildingConfig {
                whole_bays: true,
                ..test_config(14, false, false)
            };
            config.window_archetype = archetype;
            config.bays = archetype.rhythm();
            walls_at_every_angle(&config);
        }
    }

    fn walls_at_every_angle(config: &BuildingConfig) {
        let mut windows = 0;
        for (dx, dz) in (0..=24).flat_map(|d| [(24, d), (d, 24)]) {
            let ring: Vec<ProcessedNode> =
                [(0, 0), (dx, dz), (dx - dz, dz + dx), (-dz, dx), (0, 0)]
                    .iter()
                    .enumerate()
                    .map(|(i, &(x, z))| ProcessedNode {
                        id: i as u64 % 4,
                        tags: Default::default(),
                        x,
                        z,
                    })
                    .collect();
            let columns = facade_columns(&ring, config);
            // A doubled point on the wall leaves no column out.
            if (dx % 2, dz % 2) == (0, 0) {
                let mid = ProcessedNode {
                    id: 9,
                    tags: Default::default(),
                    x: dx / 2,
                    z: dz / 2,
                };
                let mut doubled = ring.clone();
                doubled.splice(1..1, [mid.clone(), mid]);
                let doubled = facade_columns(&doubled, config);
                let laid = |c: &[WallColumn]| c.iter().filter(|c| c.treads.is_some()).count();
                assert!(
                    laid(&doubled) >= laid(&columns),
                    "a point twice at {dx}, {dz}"
                );
            }
            for c in columns.iter().filter(|c| c.treads.is_some()) {
                let next = columns
                    .iter()
                    .find(|o| o.run == c.run && o.pos == c.pos + 1);
                if let Some(o) = next {
                    assert_eq!(o.slot(), c.slot_at(1));
                    let off = (o.x - c.x) * c.normal.0 + (o.z - c.z) * c.normal.1;
                    let glass = c.slot().is_window() && o.slot().is_window();
                    assert!(off == 0 || !glass, "windows meet at a step at {dx}, {dz}");
                }
                windows += i32::from(c.slot().is_window());
            }
        }
        assert!(windows > 1000, "{windows}");
    }

    /// Round towers, mapped with few points or many: windows of one width all round.
    #[test]
    fn a_round_tower_has_like_windows_all_round() {
        let config = BuildingConfig {
            whole_bays: true,
            ..test_config(14, false, false)
        };
        for radius in [6, 9, 12, 16, 24] {
            for points in [12, 24, 48] {
                let mut ring: Vec<ProcessedNode> = (0..points)
                    .map(|i| {
                        let turn = std::f64::consts::TAU * f64::from(i) / f64::from(points);
                        ProcessedNode {
                            id: i as u64,
                            tags: Default::default(),
                            x: (f64::from(radius) * turn.cos()).round() as i32,
                            z: (f64::from(radius) * turn.sin()).round() as i32,
                        }
                    })
                    .collect();
                ring.push(ring[0].clone());
                let columns = facade_columns(&ring, &config);
                let mut widths = [0; 6];
                for c in columns.iter() {
                    if let BaySlot::Window { k: 0, width, .. } = c.slot() {
                        widths[width.min(5) as usize] += 1;
                    }
                }
                let all: i32 = widths.iter().sum();
                let most = widths.iter().max().copied().unwrap_or(0);
                assert!(all >= 4 && most * 2 > all, "{radius} {points}: {widths:?}");
            }
        }
    }

    #[test]
    fn without_the_option_nothing_is_laid_by_the_tread() {
        let ring: Vec<ProcessedNode> = [(0, 0), (20, 10), (10, 30), (-10, 20), (0, 0)]
            .iter()
            .enumerate()
            .map(|(i, &(x, z))| ProcessedNode {
                id: i as u64,
                tags: Default::default(),
                x,
                z,
            })
            .collect();
        let columns = facade_columns(&ring, &test_config(14, false, false));
        assert!(columns.iter().all(|c| c.treads.is_none()));
    }

    /// A wall stepped in on treads of its own hangs its balconies on its own windows.
    #[test]
    fn balconies_follow_the_wall_that_is_built() {
        let ring = |points: &[(i32, i32)]| -> Vec<ProcessedNode> {
            let node = |(i, &(x, z)): (usize, &(i32, i32))| ProcessedNode {
                id: i as u64,
                tags: Default::default(),
                x,
                z,
            };
            points.iter().enumerate().map(node).collect()
        };
        let config = BuildingConfig {
            whole_bays: true,
            ..test_config(14, false, false)
        };
        let outline = ring(&[(0, 0), (60, 10), (57, 30), (-3, 20), (0, 0)]);
        let walls = ring(&[(1, 1), (59, 11), (56, 29), (-2, 19), (1, 1)]);
        let (outline, wall) = (
            facade_columns(&outline, &config),
            facade_columns(&walls, &config),
        );
        let on_treads = wall.iter().filter(|c| c.treads.is_some()).count();
        assert!(on_treads > 20, "{on_treads}");
        let planned = balcony_columns(&outline, &wall, true);
        assert_eq!(planned.iter().filter(|(_, own)| *own).count(), on_treads);
        for (c, _) in planned.iter().filter(|(_, own)| *own) {
            let built = wall
                .iter()
                .any(|w| (w.x, w.z, w.slot()) == (c.x, c.z, c.slot()));
            assert!(built, "{} {}", c.x, c.z);
        }
        assert!(balcony_columns(&outline, &wall, false)
            .iter()
            .all(|(_, own)| !own));
    }
}
