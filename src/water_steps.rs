//! Flowing water on the run-up to a one-block drop in a water surface, so it reads as a slope,
//! and with `--regional-style on` falling water in front of every higher drop.

use std::collections::VecDeque;

use fastnbt::Value;
use fnv::{FnvHashMap, FnvHashSet};
use rayon::prelude::*;

use crate::block_definitions::{
    Block, BlockWithProperties, BRAIN_CORAL, BRAIN_CORAL_FAN, BUBBLE_CORAL, BUBBLE_CORAL_FAN,
    CALCITE, FIRE_CORAL, FIRE_CORAL_FAN, HORN_CORAL, HORN_CORAL_FAN, KELP, KELP_PLANT, SEAGRASS,
    SEA_PICKLE, TALL_SEAGRASS_BOTTOM, TALL_SEAGRASS_TOP, TUBE_CORAL, TUBE_CORAL_FAN, WATER,
    WHITE_CONCRETE,
};
use crate::element_processing::structure_kit::with_prop;
use crate::water_depth::bed::noise;
use crate::world_editor::common::{ChunkToModify, SectionToModify};
use crate::world_editor::WorldEditor;

/// Furthest vanilla water spreads from a source, so the longest run-up.
const MAX_LEVEL: u8 = 7;
/// Columns a decision reads around it: fill 7, run-up check 1, run-up 7, drop 1, plus slack.
const MARGIN: i32 = 20;
/// Top water this far under the water level is a cave pool, not a surface.
const CAVE_DEPTH: i32 = 5;
/// Wet blocks counted under a top; a deeper run only has to read as wet.
const DEPTH_CAP: u8 = 16;
const REGION: i32 = 512;

/// Air on top of the column's water.
const OPEN: u8 = 1;
/// Open, plain, floored water that may flow.
const FREE: u8 = 2;

/// Unassigned run-up cell during the level fill.
const PENDING: u8 = u8::MAX;

/// The topmost wet run of a column.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Col {
    top: i16,
    depth: u8,
    flags: u8,
}

impl Col {
    const DRY: Col = Col {
        top: i16::MIN,
        depth: 0,
        flags: 0,
    };

    #[inline]
    fn wet_at(self, y: i16) -> bool {
        y <= self.top && i32::from(self.top) - i32::from(y) < i32::from(self.depth)
    }

    #[inline]
    fn free(self) -> bool {
        self.flags & FREE != 0
    }
}

/// Water, and what stands in it: sea plants, corals and anything waterlogged.
#[inline]
fn is_wet(section: &SectionToModify, idx: usize) -> bool {
    matches!(
        section.storage.get(idx),
        WATER
            | SEAGRASS
            | TALL_SEAGRASS_BOTTOM
            | TALL_SEAGRASS_TOP
            | KELP
            | KELP_PLANT
            | SEA_PICKLE
            | TUBE_CORAL
            | BRAIN_CORAL
            | BUBBLE_CORAL
            | FIRE_CORAL
            | HORN_CORAL
            | TUBE_CORAL_FAN
            | BRAIN_CORAL_FAN
            | BUBBLE_CORAL_FAN
            | FIRE_CORAL_FAN
            | HORN_CORAL_FAN
    ) || (!section.properties.is_empty()
        && section.properties.get(&idx).is_some_and(|p| {
            matches!(p.as_ref(), Value::Compound(m)
                if matches!(m.get("waterlogged"), Some(Value::String(v)) if v == "true"))
        }))
}

/// Whether the block at `y` in a column holds water.
fn wet_at(chunk: &ChunkToModify, lx: u8, y: i32, lz: u8) -> bool {
    let Some(section) = i8::try_from(y >> 4)
        .ok()
        .and_then(|sy| chunk.sections.get(sy))
    else {
        return false;
    };
    is_wet(section, SectionToModify::index(lx, (y & 15) as u8, lz))
}

/// Inclusive block rectangle.
#[derive(Clone, Copy)]
struct Rect {
    x0: i32,
    z0: i32,
    x1: i32,
    z1: i32,
}

impl Rect {
    fn grow(self, by: i32) -> Rect {
        Rect {
            x0: self.x0 - by,
            z0: self.z0 - by,
            x1: self.x1 + by,
            z1: self.z1 + by,
        }
    }

    fn clip(self, o: Rect) -> Option<Rect> {
        let r = Rect {
            x0: self.x0.max(o.x0),
            z0: self.z0.max(o.z0),
            x1: self.x1.min(o.x1),
            z1: self.z1.min(o.z1),
        };
        (r.x0 <= r.x1 && r.z0 <= r.z1).then_some(r)
    }

    fn width(self) -> usize {
        (self.x1 - self.x0 + 1) as usize
    }

    fn height(self) -> usize {
        (self.z1 - self.z0 + 1) as usize
    }
}

/// Pre-shaping border columns of shaped regions, for neighbours shaped after they are written out.
#[derive(Default)]
pub(crate) struct Borders {
    saved: FnvHashMap<(i32, i32), Border>,
    shaped: FnvHashSet<(i32, i32)>,
}

/// Shapes every region of the editor's area, all resident and untouched since ground generation.
pub fn shape_all(editor: &mut WorldEditor, caves: bool, run_ups: bool) {
    let area = area(editor);
    let mut regions = Vec::new();
    for rz in (area.z0 >> 9)..=(area.z1 >> 9) {
        for rx in (area.x0 >> 9)..=(area.x1 >> 9) {
            regions.push((rx, rz));
        }
    }
    let plans: Vec<(Writes, Falling)> = {
        let editor = &*editor;
        regions
            .par_iter()
            .map(|&(rx, rz)| {
                let (writes, falling, _) = plan(editor, rx, rz, caves, run_ups, None);
                (writes, falling)
            })
            .collect()
    };
    for (writes, falling) in &plans {
        hang(editor, falling);
        apply(editor, writes.iter());
    }
}

/// Shapes region (rx, rz) once its 3x3 neighbourhood has merged, before anything is placed on it.
pub fn shape_region(
    editor: &mut WorldEditor,
    (rx, rz): (i32, i32),
    caves: bool,
    run_ups: bool,
    borders: &mut Borders,
    exists: impl Fn((i32, i32)) -> bool,
) {
    let (writes, falling, border) = plan(editor, rx, rz, caves, run_ups, Some(&borders.saved));
    hang(editor, &falling);
    apply(editor, writes.iter());
    borders.shaped.insert((rx, rz));
    borders.saved.insert((rx, rz), border);
    // A region's border is read only by neighbours still to be shaped.
    for dz in -1..=1 {
        for dx in -1..=1 {
            let r = (rx + dx, rz + dz);
            if !borders.saved.contains_key(&r) {
                continue;
            }
            let settled = (-1..=1).all(|nz| {
                (-1..=1).all(|nx| {
                    let n = (r.0 + nx, r.1 + nz);
                    n == r || !exists(n) || borders.shaped.contains(&n)
                })
            });
            if settled {
                borders.saved.remove(&r);
            }
        }
    }
}

fn area(editor: &WorldEditor) -> Rect {
    let (x0, z0) = editor.get_min_coords();
    let (x1, z1) = editor.get_max_coords();
    Rect { x0, z0, x1, z1 }
}

type Writes = Vec<(i32, i32, i32, u8)>;
/// Wet columns within `MARGIN` of a region's edges, keyed by their index in the region.
type Border = Vec<(u32, Col)>;

/// The flowing blocks of one region, and its border columns for later neighbours.
fn plan(
    editor: &WorldEditor,
    rx: i32,
    rz: i32,
    caves: bool,
    run_ups: bool,
    saved: Option<&FnvHashMap<(i32, i32), Border>>,
) -> (Writes, Falling, Border) {
    let area = area(editor);
    let region = Rect {
        x0: rx * REGION,
        z0: rz * REGION,
        x1: rx * REGION + REGION - 1,
        z1: rz * REGION + REGION - 1,
    };
    let Some(rect) = region.clip(area) else {
        return (Writes::new(), Falling::new(), Border::new());
    };
    let win = rect.grow(MARGIN).clip(area).expect("window holds its rect");
    let (w, h) = (win.width(), win.height());
    let mut cols = scan(editor, win, area, caves, |r| {
        r != (rx, rz) && saved.is_some_and(|s| s.contains_key(&r))
    });
    let neighbours = (-1..=1).flat_map(|dz| (-1..=1).map(move |dx| (rx + dx, rz + dz)));
    for r in neighbours.filter(|&r| r != (rx, rz)) {
        let Some(border) = saved.and_then(|s| s.get(&r)) else {
            continue;
        };
        let (ox, oz) = (r.0 * REGION, r.1 * REGION);
        for &(idx, col) in border {
            let x = ox + (idx % REGION as u32) as i32;
            let z = oz + (idx / REGION as u32) as i32;
            if x >= win.x0 && x <= win.x1 && z >= win.z0 && z <= win.z1 {
                cols[(z - win.z0) as usize * w + (x - win.x0) as usize] = col;
            }
        }
    }

    // Neighbours shaped later read the columns as they were, and come to the same falls.
    let found = saved.is_some().then(|| cols.clone());
    let falling = if editor.streets().is_some() {
        falls(&mut cols, w, h, (win.x0, win.z0), rect, |x, z| {
            editor.white_water(x, z)
        })
    } else {
        Falling::new()
    };
    let mut writes = Writes::new();
    let flowing = if run_ups {
        levels(&cols, w, h)
    } else {
        Vec::new()
    };
    for (i, level) in flowing {
        let (x, z) = (win.x0 + (i % w) as i32, win.z0 + (i / w) as i32);
        if x >= rect.x0 && x <= rect.x1 && z >= rect.z0 && z <= rect.z1 {
            writes.push((x, i32::from(cols[i].top), z, level));
        }
    }
    let mut border = Border::new();
    if let Some(cols) = found {
        for z in rect.z0..=rect.z1 {
            let row = (z - win.z0) as usize * w;
            let edge_z = z - region.z0 < MARGIN || region.z1 - z < MARGIN;
            for x in rect.x0..=rect.x1 {
                let col = cols[row + (x - win.x0) as usize];
                if col.depth > 0 && (edge_z || x - region.x0 < MARGIN || region.x1 - x < MARGIN) {
                    border.push((((z - region.z0) * REGION + x - region.x0) as u32, col));
                }
            }
        }
        border.shrink_to_fit();
    }
    (writes, falling, border)
}

/// One block of a fall.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Part {
    /// Water of this level, where the column is empty.
    Water(u8),
    /// A column of falling water with this many blocks under its top.
    Curtain(i32),
    /// The rock behind falling water, from the block down over this many, with one block of
    /// clear water on it.
    Face(i32),
    /// Rock that holds the water in, from the block down to the ground.
    Rim,
    /// White water: a light block just under the surface, bright or, at its edges, faint.
    Churn(bool),
}

type Falling = Vec<(i32, i32, i32, Part)>;

/// Passes that raise a column between two waters a block over it.
const RAISES: usize = 6;
/// How far around a lip the banks are made good. Less than `MARGIN`, as every region sees it.
const BANK: i32 = 12;
/// Most columns around a fall's foot with white water, where `falls::gather` knows of none.
const FOAM_REACH: i32 = 4;

/// Falling water in front of every drop of two blocks or more, in the states the game keeps:
/// the lip is one source deep over rock, so no source stands beside the falling blocks, which
/// end on the water below, over which falling water never spreads. Lips and falls stay out of
/// the run-ups.
fn falls(
    cols: &mut [Col],
    w: usize,
    h: usize,
    (ox, oz): (i32, i32),
    own: Rect,
    white: impl Fn(i32, i32) -> f32,
) -> Falling {
    let mut out = Falling::new();
    let place = |i: usize| (ox + (i % w) as i32, oz + (i / w) as i32);
    let ours =
        |(x, z): (i32, i32)| (own.x0..=own.x1).contains(&x) && (own.z0..=own.z1).contains(&z);
    // The lowest column decides how far the highest neighbour stands over it.
    let over = |cols: &[Col], i: usize| {
        let tops = neighbours(i, w, h)
            .filter(|&j| cols[j].depth > 0)
            .map(|j| cols[j].top);
        tops.max().unwrap_or(i16::MIN)
    };
    let drops = |cols: &[Col], i: usize| {
        cols[i].depth > 0
            && cols[i].flags & OPEN != 0
            && over(cols, i) >= cols[i].top.saturating_add(2)
    };
    let mut feet: Vec<usize> = (0..w * h).filter(|&i| drops(cols, i)).collect();
    if feet.is_empty() {
        return out;
    }
    // Two sources over the foot would turn the falling water between them into a source.
    for _ in 0..RAISES {
        let raise: Vec<usize> = feet
            .iter()
            .copied()
            .filter(|&i| {
                drops(cols, i)
                    && neighbours(i, w, h)
                        .filter(|&j| cols[j].depth > 0 && cols[j].top == cols[i].top + 1)
                        .count()
                        >= 2
            })
            .collect();
        if raise.is_empty() {
            break;
        }
        for i in raise {
            cols[i].top += 1;
            cols[i].depth = cols[i].depth.saturating_add(1).min(DEPTH_CAP);
            let (x, z) = place(i);
            if ours((x, z)) {
                out.push((x, i32::from(cols[i].top), z, Part::Water(0)));
            }
            feet.extend(neighbours(i, w, h).filter(|&j| drops(cols, j)));
        }
        feet.sort_unstable();
        feet.dedup();
    }
    feet.retain(|&i| drops(cols, i));
    let tops: Vec<i16> = feet.iter().map(|&i| over(cols, i)).collect();

    // Bits per column: a lip, a fall.
    let mut role = vec![0u8; w * h];
    for (&i, &top) in feet.iter().zip(&tops) {
        role[i] |= 2;
        for j in neighbours(i, w, h) {
            if cols[j].depth > 0 && cols[j].top >= cols[i].top + 2 {
                role[j] |= 1;
            }
        }
        let (x, z) = place(i);
        if ours((x, z)) {
            let (top, foot) = (i32::from(top), i32::from(cols[i].top));
            out.push((x, top, z, Part::Curtain(top - foot - 1)));
        }
    }
    let mut rims: FnvHashMap<usize, i16> = FnvHashMap::default();
    for i in 0..w * h {
        if role[i] & 1 == 0 {
            continue;
        }
        let lowest = neighbours(i, w, h)
            .filter(|&j| cols[j].depth > 0)
            .map(|j| cols[j].top)
            .min();
        let down = i32::from(cols[i].top) - i32::from(lowest.unwrap_or(cols[i].top));
        let at = place(i);
        if ours(at) {
            let (top, deep) = (i32::from(cols[i].top), down.max(i32::from(cols[i].depth)));
            out.push((at.0, top - 1, at.1, Part::Face(deep)));
        }
        cols[i].depth = 1;
        // Rock holds the water in on both sides.
        for dz in -BANK..=BANK {
            for dx in -BANK..=BANK {
                let (x, z) = ((i % w) as i32 + dx, (i / w) as i32 + dz);
                if x < 0 || z < 0 || x >= w as i32 || z >= h as i32 {
                    continue;
                }
                let j = z as usize * w + x as usize;
                // The water that comes to the lip needs its banks as well.
                let holds = |k: usize| cols[k].depth > 0 && cols[k].top >= cols[i].top;
                if cols[j].depth == 0 {
                    let top = neighbours(j, w, h)
                        .filter(|&k| holds(k))
                        .map(|k| cols[k].top)
                        .max();
                    if let Some(top) = top {
                        let rim = rims.entry(j).or_insert(top);
                        *rim = (*rim).max(top);
                    }
                }
            }
        }
    }
    for (j, top) in rims {
        let at = place(j);
        if ours(at) {
            out.push((at.0, i32::from(top), at.1, Part::Rim));
        }
    }
    // White water by the way from the falling water.
    let mut foam: FnvHashMap<usize, f32> = FnvHashMap::default();
    for (&i, &top) in feet.iter().zip(&tops) {
        let run = (1 + i32::from(top - cols[i].top) / 2).min(FOAM_REACH);
        for dz in -run..=run {
            for dx in -run..=run {
                let (x, z) = ((i % w) as i32 + dx, (i / w) as i32 + dz);
                if x < 0 || z < 0 || x >= w as i32 || z >= h as i32 {
                    continue;
                }
                let j = z as usize * w + x as usize;
                if role[j] == 0 && cols[j].free() && cols[j].top == cols[i].top {
                    let far = ((dx * dx + dz * dz) as f32).sqrt();
                    let best = foam.entry(j).or_default();
                    *best = best.max(1.0 - (far - 1.0) / run as f32);
                }
            }
        }
    }
    for j in 0..w * h {
        if role[j] != 0 || !cols[j].free() {
            continue;
        }
        let at = place(j);
        let near = foam.get(&j).copied().unwrap_or(0.0);
        let v = near.max(white(at.0, at.1));
        if v <= 0.0 && near <= 0.0 {
            continue;
        }
        let (x, z) = (f64::from(at.0), f64::from(at.1));
        let swirl = noise(x, z, 9.0, 0xf0) + noise(x, z, 4.0, 0xf1) * 0.6;
        let v = v.max(near + swirl as f32 * 0.5);
        if v <= 0.35 {
            continue;
        }
        let part = Part::Churn(v > 0.6);
        if ours(at) {
            out.push((at.0, i32::from(cols[j].top), at.1, part));
        }
    }
    for (col, role) in cols.iter_mut().zip(role) {
        if role != 0 {
            col.flags &= !FREE;
        }
        // Falling water stands over the foot, so no run-up starts for it.
        if role & 2 != 0 {
            col.flags &= !OPEN;
        }
    }
    out.sort_unstable_by_key(|&(x, y, z, _)| (x, z, y));
    out
}

/// Builds the falls. What stands there already, as a bridge, stays.
fn hang(editor: &mut WorldEditor, falling: &Falling) {
    let level = |l: u8| with_prop(WATER, "level", &l.to_string());
    let put = |e: &mut WorldEditor, b: BlockWithProperties, x, y, z| {
        e.set_block_with_properties_absolute(b, x, y, z, None, Some(&[]));
    };
    for &(x, y, z, part) in falling {
        match part {
            Part::Water(l) => put(editor, level(l), x, y, z),
            Part::Curtain(under) => {
                // Something built in the way: rock around it holds the water back instead.
                if !(y - under..=y).all(|y| free(editor, x, y, z)) {
                    for y in y - under..=y {
                        if free(editor, x, y, z) {
                            let rock = crate::falls::wet_rock(x, y, z);
                            editor.set_block_absolute(rock, x, y, z, None, Some(&[]));
                        }
                    }
                    continue;
                }
                put(editor, level(1), x, y, z);
                for y in y - under..y {
                    put(editor, level(8), x, y, z);
                }
            }
            Part::Face(deep) => {
                editor.fall_faces.insert((x, z));
                let plants = [
                    SEAGRASS,
                    TALL_SEAGRASS_BOTTOM,
                    TALL_SEAGRASS_TOP,
                    KELP,
                    KELP_PLANT,
                ];
                editor.set_block_absolute(WATER, x, y + 1, z, Some(&plants), None);
                let top = y;
                for y in top - deep + 1..=top {
                    // A low fall is white all over.
                    let down = (top - y) as f32 / deep as f32 + if deep < 8 { 0.25 } else { 0.0 };
                    let rock = crate::falls::behind_water(x, y, z, down);
                    editor.set_block_absolute(rock, x, y, z, Some(crate::falls::SOFT), None);
                    editor.set_block_absolute(rock, x, y, z, Some(&plants), None);
                }
            }
            Part::Rim => dam_up(editor, x, y, z),
            // Light ground under a block of water, or two where it fades.
            Part::Churn(bright) => {
                let bed = Some(crate::falls::SOFT);
                if bright {
                    editor.set_block_absolute(WHITE_CONCRETE, x, y - 1, z, bed, None);
                } else {
                    let deep = editor.check_for_block_absolute(x, y - 1, z, Some(&[WATER]), None);
                    let y = if deep { y - 2 } else { y - 1 };
                    editor.set_block_absolute(CALCITE, x, y, z, bed, None);
                }
            }
        }
    }
    // What no water hangs in front of after all is bare rock.
    for &(x, y, z, part) in falling {
        let Part::Face(deep) = part else { continue };
        let lip = y + 1;
        for y in y - deep + 1..=y {
            let pale = editor.check_for_block_absolute(x, y, z, Some(crate::falls::PALE), None);
            // Not the hollow under the ground.
            let bare = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dz)| {
                let (x1, z1) = (x + dx, z + dz);
                (x1 >> 9, z1 >> 9) == (x >> 9, z >> 9)
                    && free(editor, x1, y, z1)
                    && (editor.get_ground_level(x1, z1) < y
                        || (y..=lip).all(|y| free(editor, x1, y, z1)))
            });
            if pale && bare {
                let rock = crate::falls::wet_rock(x, y, z);
                editor.set_block_absolute(rock, x, y, z, None, Some(&[]));
            }
        }
    }
}

fn free(editor: &WorldEditor, x: i32, y: i32, z: i32) -> bool {
    editor.get_block_absolute(x, y, z).is_none_or(is_loose)
}

/// Rock from (x, y, z) down to the first firm block.
fn dam_up(editor: &mut WorldEditor, x: i32, y: i32, z: i32) {
    for y in (y - 400..=y).rev() {
        if !free(editor, x, y, z) {
            break;
        }
        editor.set_block_absolute(crate::falls::wet_rock(x, y, z), x, y, z, None, Some(&[]));
    }
}

/// Air and small plants, which water runs through.
fn is_loose(block: Block) -> bool {
    use crate::block_definitions as b;
    [
        b::AIR,
        b::GRASS,
        b::FERN,
        b::TALL_GRASS_BOTTOM,
        b::TALL_GRASS_TOP,
        b::LARGE_FERN_LOWER,
        b::LARGE_FERN_UPPER,
        b::SNOW_LAYER,
        b::DEAD_BUSH,
        b::MOSS_CARPET,
    ]
    .contains(&block)
}

fn apply<'a>(editor: &mut WorldEditor, writes: impl Iterator<Item = &'a (i32, i32, i32, u8)>) {
    let flowing: Vec<BlockWithProperties> = (0..=MAX_LEVEL)
        .map(|level| with_prop(WATER, "level", &level.to_string()))
        .collect();
    for &(x, y, z, level) in writes {
        editor.set_block_with_properties_absolute(
            flowing[usize::from(level)].clone(),
            x,
            y,
            z,
            Some(&[WATER]),
            None,
        );
    }
}

/// The window's columns, row-major. Regions `skip` accepts are left dry for the caller to fill.
fn scan(
    editor: &WorldEditor,
    win: Rect,
    area: Rect,
    caves: bool,
    skip: impl Fn((i32, i32)) -> bool + Sync,
) -> Vec<Col> {
    let w = win.width();
    let mut cols = vec![Col::DRY; w * win.height()];
    let mut bands: Vec<(i32, &mut [Col])> = Vec::new();
    let mut rest = cols.as_mut_slice();
    for cz in (win.z0 >> 4)..=(win.z1 >> 4) {
        let rows = ((cz << 4) + 15).min(win.z1) - (cz << 4).max(win.z0) + 1;
        let (band, tail) = rest.split_at_mut(rows as usize * w);
        bands.push((cz, band));
        rest = tail;
    }
    bands.into_par_iter().for_each(|(cz, band)| {
        let z0 = (cz << 4).max(win.z0);
        let mut wet_sections: Vec<i8> = Vec::new();
        for cx in (win.x0 >> 4)..=(win.x1 >> 4) {
            if skip((cx >> 5, cz >> 5)) {
                continue;
            }
            let Some(chunk) = editor.chunk(cx, cz) else {
                continue;
            };
            wet_sections.clear();
            wet_sections.extend(
                chunk
                    .sections
                    .iter()
                    .filter(|(_, s)| s.storage.may_contain(WATER))
                    .map(|(y, _)| y),
            );
            if wet_sections.is_empty() {
                continue;
            }
            let x0 = (cx << 4).max(win.x0);
            let x1 = ((cx << 4) + 15).min(win.x1);
            for z in z0..z0 + (band.len() / w) as i32 {
                for x in x0..=x1 {
                    let mut col = column(chunk, &wet_sections, (x & 15) as u8, (z & 15) as u8);
                    if col.depth == 0 {
                        continue;
                    }
                    // Caves keep below the terrain, so only they put a top that low.
                    if caves && i32::from(col.top) < editor.get_water_level(x, z) - CAVE_DEPTH {
                        continue;
                    }
                    // Water beyond the area is unknown, so its edge columns stay sources.
                    if x <= area.x0 || x >= area.x1 || z <= area.z0 || z >= area.z1 {
                        col.flags &= !FREE;
                    }
                    band[(z - z0) as usize * w + (x - win.x0) as usize] = col;
                }
            }
        }
    });
    cols
}

/// Topmost wet run in one column, searched through the sections that hold water.
fn column(chunk: &ChunkToModify, wet_sections: &[i8], lx: u8, lz: u8) -> Col {
    for &sy in wet_sections.iter().rev() {
        let Some(section) = chunk.sections.get(sy) else {
            continue;
        };
        for ly in (0..16u8).rev() {
            let idx = SectionToModify::index(lx, ly, lz);
            if !is_wet(section, idx) {
                continue;
            }
            let top = i32::from(sy) * 16 + i32::from(ly);
            let mut depth = 1u8;
            while depth < DEPTH_CAP && wet_at(chunk, lx, top - i32::from(depth), lz) {
                depth += 1;
            }
            let floored =
                depth == DEPTH_CAP || chunk.get_block(lx, top - i32::from(depth), lz).is_some();
            let open = chunk.get_block(lx, top + 1, lz).is_none();
            let plain = section.storage.get(idx) == WATER && !section.properties.contains_key(&idx);
            let mut flags = 0;
            if open {
                flags |= OPEN;
                if plain && floored {
                    flags |= FREE;
                }
            }
            return Col {
                top: top as i16,
                depth,
                flags,
            };
        }
    }
    Col::DRY
}

#[inline]
fn neighbours(i: usize, w: usize, h: usize) -> impl Iterator<Item = usize> {
    let (x, z) = (i % w, i / w);
    [
        (x > 0).then(|| i - 1),
        (x + 1 < w).then(|| i + 1),
        (z > 0).then(|| i - w),
        (z + 1 < h).then(|| i + w),
    ]
    .into_iter()
    .flatten()
}

/// Flowing columns and levels: run-ups of at most `MAX_LEVEL` back from a drop, fed from their far end.
fn levels(cols: &[Col], w: usize, h: usize) -> Vec<(usize, u8)> {
    // Distances are stored one up, so zeroed memory reads as unreached.
    let mut dist = vec![0u8; w * h];
    let mut reached: Vec<usize> = Vec::new();
    for (i, c) in cols.iter().enumerate() {
        if c.free()
            && neighbours(i, w, h).any(|j| {
                i32::from(cols[j].top) == i32::from(c.top) - 1 && cols[j].flags & OPEN != 0
            })
        {
            dist[i] = 1;
            reached.push(i);
        }
    }
    if reached.is_empty() {
        return Vec::new();
    }
    let mut head = 0;
    while head < reached.len() {
        let i = reached[head];
        head += 1;
        if dist[i] > MAX_LEVEL {
            continue;
        }
        for j in neighbours(i, w, h) {
            if dist[j] == 0 && cols[j].free() && cols[j].top == cols[i].top {
                dist[j] = dist[i] + 1;
                reached.push(j);
            }
        }
    }

    let mut level = vec![0u8; w * h];
    let run_up: Vec<usize> = reached
        .into_iter()
        .filter(|&i| {
            dist[i] <= MAX_LEVEL
                && neighbours(i, w, h).any(|j| dist[j] == dist[i] + 1 && cols[j].top == cols[i].top)
        })
        .collect();
    for &i in &run_up {
        level[i] = PENDING;
    }
    let mut queue: VecDeque<usize> = run_up
        .iter()
        .copied()
        .filter(|&i| {
            let y = cols[i].top;
            neighbours(i, w, h)
                .any(|j| cols[j].wet_at(y) && (cols[j].top != y || level[j] != PENDING))
        })
        .collect();
    for &i in &queue {
        level[i] = 1;
    }
    while let Some(i) = queue.pop_front() {
        for j in neighbours(i, w, h) {
            if level[j] == PENDING && cols[j].top == cols[i].top {
                level[j] = level[i] + 1;
                queue.push_back(j);
            }
        }
    }
    // Each run-up reaches its source within MAX_LEVEL, so none is left unfed.
    debug_assert!(run_up.iter().all(|&i| level[i] <= MAX_LEVEL));
    run_up
        .into_iter()
        .filter(|&i| level[i] <= MAX_LEVEL)
        .map(|i| (i, level[i]))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block_definitions::{LILY_PAD, STONE};
    use crate::coordinate_system::cartesian::XZBBox;
    use crate::coordinate_system::geographic::LLBBox;
    use crate::deterministic_rng::coord_rng;
    use rand::RngExt;
    use std::sync::Arc;

    /// `levels` as one level per column.
    fn dense(cols: &[Col], w: usize, h: usize) -> Vec<u8> {
        let mut out = vec![0u8; w * h];
        for (i, level) in levels(cols, w, h) {
            out[i] = level;
        }
        out
    }

    fn open_water(top: i16, depth: u8) -> Col {
        Col {
            top,
            depth,
            flags: OPEN | FREE,
        }
    }

    #[test]
    fn a_step_gets_a_run_up_of_seven_levels() {
        let (w, h) = (30, 5);
        let cols: Vec<Col> = (0..w * h)
            .map(|i| open_water(if i % w < 20 { 10 } else { 9 }, 3))
            .collect();
        let levels = dense(&cols, w, h);
        for z in 0..h {
            let row: Vec<u8> = (0..w).map(|x| levels[z * w + x]).collect();
            assert_eq!(&row[11..21], &[0, 0, 1, 2, 3, 4, 5, 6, 7, 0], "row {z}");
            assert!(row[..11].iter().all(|&l| l == 0));
            assert!(row[21..].iter().all(|&l| l == 0));
        }
    }

    #[test]
    fn a_short_pool_flows_from_its_upstream_end() {
        let w = 20;
        let cols: Vec<Col> = (0..w)
            .map(|x| {
                open_water(
                    if x < 10 {
                        10
                    } else if x < 13 {
                        9
                    } else {
                        8
                    },
                    3,
                )
            })
            .collect();
        let levels = dense(&cols, w, 1);
        assert_eq!(&levels[2..13], &[0, 1, 2, 3, 4, 5, 6, 7, 0, 1, 2]);
        assert_eq!(levels[10], 0, "the short pool's upstream end feeds it");
    }

    #[test]
    fn only_one_block_drops_get_a_run_up() {
        let w = 20;
        for (lower, flows) in [(9, true), (8, false), (11, false)] {
            let cols: Vec<Col> = (0..w)
                .map(|x| open_water(if x < 10 { 10 } else { lower }, 4))
                .collect();
            assert_eq!(dense(&cols, w, 1)[9] > 0, flows, "lower surface at {lower}");
        }
        // Dry ground a block lower is a bank, not a drop.
        let cols: Vec<Col> = (0..w)
            .map(|x| if x < 10 { open_water(10, 3) } else { Col::DRY })
            .collect();
        assert!(levels(&cols, w, 1).is_empty());
    }

    #[test]
    fn covered_or_planted_water_stays_a_source() {
        let w = 20;
        let mut cols: Vec<Col> = (0..w)
            .map(|x| open_water(if x < 10 { 10 } else { 9 }, 3))
            .collect();
        cols[9].flags = 0;
        let levels = dense(&cols, w, 1);
        assert_eq!(levels[9], 0);
        assert_eq!(levels[8], 0, "the lip is gone, so nothing runs up to it");
    }

    #[test]
    fn levels_are_what_vanilla_spreading_settles_on() {
        let mut rng = coord_rng(0, 0, 0x9E37_79B9_7F4A_7C15);
        for _ in 0..200 {
            let (w, h) = (24, 24);
            let tilt = 3 + rng.random_range(0..6usize);
            let cols: Vec<Col> = (0..w * h)
                .map(|i| {
                    let (x, z) = (i % w, i / w);
                    match rng.random_range(0..20) {
                        0 => Col::DRY,
                        1 => Col {
                            top: (12 - ((x + z / 3) / tilt) as i16),
                            depth: 2,
                            flags: 0,
                        },
                        _ => open_water(
                            12 - ((x + z / 3 + rng.random_range(0..2usize)) / tilt) as i16,
                            1 + rng.random_range(0..4u8),
                        ),
                    }
                })
                .collect();
            let levels = dense(&cols, w, h);
            for i in 0..w * h {
                let level = levels[i];
                if level == 0 {
                    continue;
                }
                let y = cols[i].top;
                assert!(cols[i].free() && level <= MAX_LEVEL);
                // Vanilla: one below the highest horizontal neighbour, sources counting as level 0.
                let fed = neighbours(i, w, h)
                    .filter(|&j| cols[j].wet_at(y))
                    .map(|j| if cols[j].top == y { levels[j] } else { 0 })
                    .min();
                assert_eq!(Some(level - 1), fed, "column {i}");
            }
        }
    }

    fn editor_with<'a>(bbox: &'a XZBBox, top: impl Fn(i32, i32) -> Option<i32>) -> WorldEditor<'a> {
        let llbbox = LLBBox::new(54.6, 9.9, 54.61, 9.91).unwrap();
        let mut editor =
            WorldEditor::new(std::path::PathBuf::from("/dev/null/unused"), bbox, llbbox);
        for x in bbox.min_x()..=bbox.max_x() {
            for z in bbox.min_z()..=bbox.max_z() {
                let Some(t) = top(x, z) else {
                    continue;
                };
                editor.set_block_absolute(STONE, x, t - 3, z, None, None);
                for y in t - 2..=t {
                    editor.set_block_absolute(WATER, x, y, z, None, None);
                }
            }
        }
        editor
    }

    fn level_at(editor: &WorldEditor, x: i32, y: i32, z: i32) -> u8 {
        assert!(editor.check_for_block_absolute(x, y, z, Some(&[WATER]), None));
        match editor.block_properties_absolute(x, y, z) {
            Some(Value::Compound(props)) => match props.get("level") {
                Some(Value::String(l)) => l.parse().unwrap(),
                other => panic!("level {other:?}"),
            },
            None => 0,
            other => panic!("properties {other:?}"),
        }
    }

    /// The game's own rule for one block of flowing water: what it turns to beside `side` and
    /// under `above`. Water is its level, 0 a source, 8 falling; None is dry.
    fn settles(side: [Option<u8>; 4], above: Option<u8>, below_holds: bool) -> Option<u8> {
        if side.iter().filter(|&&s| s == Some(0)).count() >= 2 && below_holds {
            return Some(0);
        }
        if above.is_some() {
            return Some(8);
        }
        let amount = |l: u8| if l == 0 || l == 8 { 8 } else { 8 - l };
        let best = side.iter().flatten().map(|&l| amount(l)).max().unwrap_or(0);
        (best > 1).then(|| 8 - (best - 1))
    }

    #[test]
    fn falling_water_stays_as_it_was_hung() {
        let mut rng = coord_rng(3, 5, 0x9E37_79B9_7F4A_7C15);
        for round in 0..150 {
            let (w, h) = (40usize, 40usize);
            // Terraces of ragged edges, two to nine blocks high, with banks and islands.
            let rise = 2 + round % 8;
            let mut cols: Vec<Col> = (0..w * h)
                .map(|i| {
                    let (x, z) = (i % w, i / w);
                    if rng.random_range(0..25) == 0 {
                        return Col::DRY;
                    }
                    let edge = (x + (z * 7 % 5) + z / 4) / 13 * rise;
                    let ripple = usize::from(rng.random_range(0..12) == 0);
                    open_water(60 - (edge + ripple) as i16, 1 + rng.random_range(0..5u8))
                })
                .collect();
            let win = Rect {
                x0: 0,
                z0: 0,
                x1: w as i32 - 1,
                z1: h as i32 - 1,
            };
            let parts = falls(&mut cols, w, h, (0, 0), win, |_, _| 0.0);
            assert!(!parts.is_empty());
            // Water by level; rims and rock are the blocks that hold it.
            let mut water: FnvHashMap<(i32, i32, i32), u8> = FnvHashMap::default();
            for (i, c) in cols.iter().enumerate().filter(|(_, c)| c.depth > 0) {
                for y in i32::from(c.top) - i32::from(c.depth) + 1..=i32::from(c.top) {
                    water.insert(((i % w) as i32, y, (i / w) as i32), 0);
                }
            }
            let mut rims: FnvHashMap<(i32, i32), i32> = FnvHashMap::default();
            for &(x, y, z, part) in &parts {
                match part {
                    Part::Curtain(under) => {
                        water.insert((x, y, z), 1);
                        for y in y - under..y {
                            water.insert((x, y, z), 8);
                        }
                    }
                    Part::Rim => drop(rims.insert((x, z), y)),
                    _ => {}
                }
            }
            let bed = |x: i32, z: i32| {
                let c = cols[z as usize * w + x as usize];
                if c.depth > 0 {
                    i32::from(c.top) - i32::from(c.depth)
                } else {
                    rims.get(&(x, z)).copied().unwrap_or(i32::MIN)
                }
            };
            let around = [(1, 0), (-1, 0), (0, 1), (0, -1)];
            for (&(x, y, z), &level) in &water {
                if x == 0 || z == 0 || x == w as i32 - 1 || z == h as i32 - 1 {
                    continue;
                }
                let side = around.map(|(dx, dz)| water.get(&(x + dx, y, z + dz)).copied());
                let below = water.get(&(x, y - 1, z)).copied();
                if level > 0 {
                    let above = water.get(&(x, y + 1, z)).copied();
                    let holds = below == Some(0) || (below.is_none() && y - 1 <= bed(x, z));
                    let want = settles(side, above, holds);
                    assert_eq!(want, Some(level), "round {round}: ({x}, {y}, {z})");
                    assert!(
                        below.is_some(),
                        "round {round}: falls on water ({x}, {y}, {z})"
                    );
                } else if parts.iter().any(|p| {
                    (p.0 - x).abs() + (p.2 - z).abs() <= 1
                        && matches!(p.3, Part::Curtain(_))
                        && p.1 == y
                }) {
                    // A lip runs nowhere but over its brink.
                    for (k, (dx, dz)) in around.into_iter().enumerate() {
                        // A step of one block is no fall.
                        let (bx, bz) = (x + dx, z + dz);
                        let step = cols[bz as usize * w + bx as usize].top == y as i16 - 1;
                        let dry = side[k].is_none() && bed(bx, bz) < y && !step;
                        assert!(!dry, "round {round}: the lip ({x}, {y}, {z}) runs out");
                    }
                }
            }
        }
    }

    #[test]
    fn falls_are_the_same_from_either_side_of_a_region_line() {
        let (w, h) = (60usize, 20usize);
        let make = || -> Vec<Col> {
            (0..w * h)
                .map(|i| open_water(if i % w + i / w % 3 < 30 { 40 } else { 33 }, 3))
                .collect()
        };
        let rect = |x0, x1| Rect {
            x0,
            z0: 0,
            x1,
            z1: h as i32 - 1,
        };
        let whole = falls(&mut make(), w, h, (0, 0), rect(0, 59), |_, _| 0.0);
        let mut both = falls(&mut make(), w, h, (0, 0), rect(0, 29), |_, _| 0.0);
        both.extend(falls(&mut make(), w, h, (0, 0), rect(30, 59), |_, _| 0.0));
        assert_eq!(whole, both);
    }

    #[test]
    fn the_editor_gets_flowing_water_at_the_lip() {
        let bbox = XZBBox::rect_from_min_max(0, 0, 40, 30).unwrap();
        let mut editor = editor_with(&bbox, |x, _| Some(if x < 20 { 30 } else { 29 }));
        editor.set_block_absolute(LILY_PAD, 15, 31, 25, None, None);
        shape_all(&mut editor, true, true);
        assert_eq!(level_at(&editor, 19, 30, 10), 7);
        assert_eq!(level_at(&editor, 13, 30, 10), 1);
        assert_eq!(level_at(&editor, 12, 30, 10), 0);
        assert_eq!(level_at(&editor, 19, 29, 10), 0, "below the top");
        assert_eq!(level_at(&editor, 20, 29, 10), 0, "the lower pool");
        assert_eq!(level_at(&editor, 15, 30, 25), 0, "under a lily pad");
        assert_eq!(
            level_at(&editor, 17, 30, 25),
            1,
            "a run-up starts afresh past it"
        );
        assert_eq!(level_at(&editor, 19, 30, 0), 0, "the edge of the area");
        assert_eq!(level_at(&editor, 19, 30, 1), 1, "fed by the edge");
    }

    #[test]
    fn cave_pools_are_left_alone() {
        use crate::ground::test_support::ground_with_land_cover_and_heights;
        use crate::land_cover::LandCoverData;
        let side = 41;
        let lc = LandCoverData {
            grid: vec![vec![0u8; side]; side],
            water_distance: vec![vec![0u8; side]; side],
            water_blend_cache: once_cell::sync::OnceCell::new(),
            beach_tiles: once_cell::sync::OnceCell::new(),
            inland_water: Default::default(),
            width: side,
            height: side,
            cells_per_meter: 1.0,
        };
        let ground =
            ground_with_land_cover_and_heights(lc, vec![vec![60.0; side]; side], side, side);
        let bbox = XZBBox::rect_from_min_max(0, 0, 40, 40).unwrap();
        let mut editor = editor_with(&bbox, |x, z| match z {
            0..=16 => Some(if x < 20 { 60 } else { 59 }),
            20..=30 => Some(if x < 20 { 20 } else { 19 }),
            _ => None,
        });
        editor.set_ground(Arc::new(ground));
        shape_all(&mut editor, true, true);
        assert_eq!(level_at(&editor, 19, 60, 8), 7);
        assert_eq!(
            level_at(&editor, 19, 20, 25),
            0,
            "a pool deep under the terrain"
        );
    }

    #[test]
    fn streamed_regions_match_one_pass_across_their_seams() {
        let bbox = XZBBox::rect_from_min_max(0, 0, 1023, 40).unwrap();
        // Drops on both sides of the seam at x = 512, the run-ups crossing it.
        let top = |x: i32, z: i32| -> Option<i32> {
            if z > 30 {
                return None;
            }
            Some(
                match x {
                    ..=505 => 40,
                    506..=515 => 39,
                    516..=540 => 38,
                    _ => 37,
                } - i32::from(z > 20 && x > 520),
            )
        };
        let probe = |editor: &WorldEditor, xs: std::ops::RangeInclusive<i32>| -> Vec<u8> {
            xs.flat_map(|x| (0..=30).map(move |z| (x, z)))
                .map(|(x, z)| level_at(editor, x, top(x, z).unwrap(), z))
                .collect()
        };
        let mut whole = editor_with(&bbox, top);
        shape_all(&mut whole, false, true);
        let (left, right) = (probe(&whole, 460..=511), probe(&whole, 512..=580));
        assert!(left.iter().any(|&l| l > 0) && right.iter().any(|&l| l > 0));

        for order in [[(0, 0), (1, 0)], [(1, 0), (0, 0)]] {
            let mut streamed = editor_with(&bbox, top);
            let mut borders = Borders::default();
            // A placement after shaping must not reach the neighbour's run-ups.
            streamed.set_block_absolute(STONE, 505, 40, 10, Some(&[WATER]), None);
            for (rx, rz) in order {
                if rx == 1 {
                    shape_region(&mut streamed, (1, 0), false, true, &mut borders, |r| {
                        r.1 == 0 && (0..=1).contains(&r.0)
                    });
                    assert_eq!(probe(&streamed, 512..=580), right, "order {order:?}");
                } else {
                    streamed.set_block_absolute(WATER, 505, 40, 10, Some(&[STONE]), None);
                    shape_region(&mut streamed, (0, 0), false, true, &mut borders, |r| {
                        r.1 == 0 && (0..=1).contains(&r.0)
                    });
                    assert_eq!(probe(&streamed, 460..=511), left, "order {order:?}");
                    streamed.set_block_absolute(STONE, 510, 39, 15, Some(&[WATER]), None);
                }
                streamed.evict_region(rx, rz);
            }
            assert!(borders.saved.is_empty(), "both borders are released");
        }
    }
}
