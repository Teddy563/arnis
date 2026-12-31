//! Small things on roofs: eyelids, roof windows, ridge caps, finials, snow guards, stacks,
//! chimney walls, panels and aerials. All of it only with the regional style on.

use std::io::Write;
use std::sync::{LazyLock, Mutex};

use super::*;
use crate::element_processing::connected_blocks::place_connected;
use crate::element_processing::rooftops::{
    bottom_slab, place, place_props, RoofDeck, RooftopBrief,
};
use crate::regional_style::{Place, Regional, Use};

/// With `ARNIS_ROOF_TALLY=FILE` set, every detail laid is written there as `kind x z`; the same
/// cell written twice is one detail (`sort -u`).
pub(crate) fn tally(kind: &str, x: i32, z: i32) {
    static OUT: LazyLock<Option<Mutex<std::fs::File>>> = LazyLock::new(|| {
        let path = std::env::var_os("ARNIS_ROOF_TALLY")?;
        let mut how = std::fs::OpenOptions::new();
        how.create(true)
            .append(true)
            .open(path)
            .ok()
            .map(Mutex::new)
    });
    if let Some(out) = OUT.as_ref() {
        let line = format!("{kind} {x} {z}\n");
        let _ = out.lock().map(|mut f| f.write_all(line.as_bytes()));
    }
}

/// What is known about one roof beyond its shape and storeys, which `roof:shape`, `roof:levels`
/// and `building:levels:roof` already set. Map tags fill it now; a building data set (Dutch
/// 3DBAG: roof kind, slope, ridge count) enters here.
struct RoofFacts {
    solar: bool,
}

impl RoofFacts {
    fn of(element: &ProcessedWay) -> Self {
        let is = |k: &str, v: &str| element.tags.get(k).is_some_and(|t| t == v);
        Self {
            solar: is("generator:source", "solar") || is("roof:solar", "yes"),
        }
    }
}

/// The look of an everyday building standing as built: no church, landmark, own model or ruin.
fn look(config: &BuildingConfig) -> Option<Regional> {
    config.regional.filter(|l| {
        regional::ordinary(config.category)
            && config.condition == BuildingCondition::Normal
            && config.is_ground_level
            && !matches!(l.usage, Use::Hall | Use::Farm)
    })
}

fn pitched_shape(roof: RoofType) -> bool {
    matches!(
        roof,
        RoofType::Gabled | RoofType::Hipped | RoofType::HalfHipped | RoofType::DutchGabled
    )
}

fn old(config: &BuildingConfig) -> bool {
    matches!(
        config.era,
        ArchEra::HistoricOrnate | ArchEra::TraditionalPreWar
    )
}

fn roll(config: &BuildingConfig, salt: u64, share: f64) -> bool {
    element_rng(config.style_seed ^ salt).random_bool(share)
}

/// The coordinate that runs along a slope facing `n`.
fn along((nx, nz): (i32, i32), x: i32, z: i32) -> i32 {
    x * nz.abs() + z * nx.abs()
}

/// The cells of each course of the slope facing `n`: a course's next one down lies a whole block
/// lower, and no roof lies across a court in front of it. By height, in order along the slope.
fn courses(
    surface: &RoofSurface,
    n: (i32, i32),
) -> std::collections::BTreeMap<i32, Vec<(i32, i32)>> {
    let (nx, nz) = n;
    let open = |x: i32, z: i32| {
        let below = (1..60).map(|i| surface.get(&(x + i * nx, z + i * nz)));
        !below.skip_while(Option::is_some).any(|c| c.is_some())
    };
    let low = surface.values().copied().min().unwrap_or(0);
    let high = surface.values().copied().max().unwrap_or(0);
    let mut rows: std::collections::BTreeMap<i32, Vec<(i32, i32)>> = Default::default();
    for (&(x, z), &y) in surface {
        let nosing = surface.get(&(x + nx, z + nz)) == Some(&(y - 1))
            && surface.get(&(x - nx, z - nz)).is_some_and(|&up| up >= y);
        if y > low && y < high && nosing && open(x, z) {
            rows.entry(y).or_default().push((x, z));
        }
    }
    for cells in rows.values_mut() {
        cells.sort_unstable_by_key(|&(x, z)| (along(n, x, z), x, z));
    }
    rows
}

/// The longest unbroken run of a course, one cell for each place along it.
fn run(cells: &[(i32, i32)], n: (i32, i32)) -> Vec<(i32, i32)> {
    let mut best: Vec<(i32, i32)> = Vec::new();
    let mut now: Vec<(i32, i32)> = Vec::new();
    for &(x, z) in cells {
        if let Some(&(lx, lz)) = now.last() {
            let step = along(n, x, z) - along(n, lx, lz);
            if step == 0 {
                continue;
            }
            if step != 1 || (x - lx).abs().max((z - lz).abs()) > 1 {
                now.clear();
            }
        }
        now.push((x, z));
        if now.len() > best.len() {
            best.clone_from(&now);
        }
    }
    best
}

/// Where in a run of `len` cells a row of `most` or fewer things stands: evenly spaced, centred,
/// two tiles clear of each end and at least `gap` apart. Empty when not even `least` fit.
fn spaced(len: usize, least: usize, most: usize, gap: usize) -> Vec<usize> {
    let Some(inner) = len.checked_sub(5) else {
        return Vec::new();
    };
    let count = (inner / gap + 1).min(most);
    if count < least {
        return Vec::new();
    }
    if count == 1 {
        return vec![len / 2];
    }
    let step = inner / (count - 1);
    let first = 2 + (inner - step * (count - 1)) / 2;
    (0..count).map(|i| first + i * step).collect()
}

fn facing(dx: i32, dz: i32) -> StairFacing {
    match (dx.signum(), dz.signum()) {
        (1, _) => StairFacing::East,
        (-1, _) => StairFacing::West,
        (_, 1) => StairFacing::South,
        _ => StairFacing::North,
    }
}

fn force(editor: &mut WorldEditor, block: BlockWithProperties, x: i32, y: i32, z: i32) {
    editor.set_block_with_properties_absolute(block, x, y, z, None, Some(&[]));
}

fn force_block(editor: &mut WorldEditor, block: Block, x: i32, y: i32, z: i32) {
    editor.set_block_absolute(block, x, y, z, None, Some(&[]));
}

/// Fewest cells from one slit to the next.
const EYE_GAP: usize = 4;
/// Rise of a roof in blocks from which it has a second row of eyelids.
const TWO_ROWS: i32 = 7;

/// The rows of eyelids on the slope facing `n`: two to five slits two fifths up the roof, and on a
/// tall roof a shorter row above them.
#[allow(clippy::type_complexity)]
fn eye_rows(surface: &RoofSurface, n: (i32, i32)) -> Vec<(i32, Vec<[(i32, i32); 3]>)> {
    let (Some(&low), Some(&high)) = (surface.values().min(), surface.values().max()) else {
        return Vec::new();
    };
    let rows = courses(surface, n);
    let row = |y: i32, most: usize| -> Vec<[(i32, i32); 3]> {
        let Some(cells) = rows.get(&y) else {
            return Vec::new();
        };
        let cells = run(cells, n);
        spaced(cells.len(), 2, most, EYE_GAP)
            .into_iter()
            .map(|i| [cells[i - 1], cells[i], cells[i + 1]])
            .collect()
    };
    let middle = low + (high - low) * 2 / 5;
    let Some((y, first)) = rows
        .keys()
        .map(|&y| (y, row(y, 5)))
        .filter(|r| !r.1.is_empty())
        .max_by_key(|(y, eyes)| (eyes.len(), -(y - middle).abs()))
    else {
        return Vec::new();
    };
    let count = first.len();
    let mut out = vec![(y, first)];
    if high - low >= TWO_ROWS && count > 2 {
        let upper = (y + 3..high - 1).map(|y| (y, row(y, count - 1)));
        out.extend(upper.filter(|r| !r.1.is_empty()).take(1));
    }
    out
}

/// Eyelid dormers on the street slope of old Saxon houses and thatch: a dark slit one block wide
/// under a curved brow of the roof's own tile. Their cells leave the `surface`, so no chimney or
/// window lands on one.
fn eyelids(
    editor: &mut WorldEditor,
    config: &BuildingConfig,
    facade: &FacadePlan,
    surface: &mut RoofSurface,
) -> bool {
    let wanted = |look: Regional| {
        let least = if regional::roofs::saxon(&look) {
            regional::roofs::EYES_SHARE
        } else {
            0.0
        };
        let share = look.share(Field::RoofDormers).unwrap_or(0.0).max(least);
        roll(config, 0xE7E1_1D00_0000_0001, share)
    };
    if !regional::roofs::has_eyes(config) || !config.regional.is_some_and(wanted) {
        return false;
    }
    let front = facade
        .front_segment
        .and_then(|i| facade.segments.get(i)?.as_ref())
        .map(|s| s.normal);
    let sides = front.map_or(ROOF_SIDES.to_vec(), |n| vec![n]);
    let Some((n, rows)) = sides
        .into_iter()
        .map(|n| (n, eye_rows(surface, n)))
        .max_by_key(|(_, rows)| rows.iter().map(|r| r.1.len()).sum::<usize>())
    else {
        return false;
    };
    let mut placed = false;
    for (y, eyes) in rows {
        let y = y + config.abs_terrain_offset;
        for eye in eyes {
            let (mx, mz) = eye[1];
            let tile = |editor: &WorldEditor, (x, z): (i32, i32)| {
                let block = editor.get_block_absolute(x, y, z)?;
                Some((block, regional::roofs::slab_of(block)?))
            };
            let Some((block, slab)) = tile(editor, eye[1]) else {
                continue;
            };
            let stair = block.name().ends_with("_stairs").then_some(block);
            force_block(editor, POLISHED_BLACKSTONE, mx, y, mz);
            force(editor, bottom_slab(slab), mx, y + 1, mz);
            // The course beside the slit turns up to the brow.
            for (x, z) in [eye[0], eye[2]] {
                // Along the slope, not down it.
                let (dx, dz) = ((mx - x) * n.1.abs(), (mz - z) * n.0.abs());
                if let Some(stair) = stair {
                    let turned =
                        create_stair_with_properties(stair, facing(dx, dz), StairShape::Straight);
                    force(editor, turned, x, y, z);
                }
                surface.remove(&(x, z));
            }
            surface.remove(&(mx, mz));
            tally("eye", mx, mz);
            placed = true;
        }
    }
    placed
}

/// One row of two or three panes lying in the slope away from the street, over the roof rooms of
/// newer and done-up houses.
fn roof_windows(
    editor: &mut WorldEditor,
    config: &BuildingConfig,
    facade: &FacadePlan,
    surface: &mut RoofSurface,
) {
    let share = if old(config) { 0.12 } else { 0.3 };
    if !matches!(
        config.region,
        BuildingRegion::Europe | BuildingRegion::NorthAmerica
    ) || !roll(config, 0x5C11_1647_0000_0001, share)
    {
        return;
    }
    let back = facade
        .front_segment
        .and_then(|i| facade.segments.get(i)?.as_ref())
        .map(|s| (-s.normal.0, -s.normal.1));
    let sides = back.map_or(ROOF_SIDES.to_vec(), |n| vec![n]);
    let Some((_, cells)) = sides
        .into_iter()
        .flat_map(|n| {
            let rows = courses(surface, n);
            let middle = rows.len() / 2;
            rows.into_values()
                .enumerate()
                .map(move |(i, cells)| (i.abs_diff(middle), run(&cells, n)))
        })
        .filter(|(_, cells)| cells.len() >= 7)
        .min_by_key(|(off, cells)| (*off, usize::MAX - cells.len()))
    else {
        return;
    };
    let Some(&y) = surface.get(&cells[0]) else {
        return;
    };
    let y = y + config.abs_terrain_offset;
    for i in spaced(cells.len(), 1, 3, 4) {
        let (x, z) = cells[i];
        if editor
            .get_block_absolute(x, y, z)
            .and_then(regional::roofs::slab_of)
            .is_some()
        {
            force_block(editor, GRAY_STAINED_GLASS, x, y, z);
            surface.remove(&(x, z));
            tally("skylight", x, z);
        }
    }
}

/// The cells of a ridge one row wide.
#[allow(clippy::type_complexity)]
fn thin_ridge(surface: &RoofSurface) -> Option<(i32, Vec<(i32, i32)>, (i32, i32))> {
    let (ridge, crest, step, _) = gable_ridge(surface)?;
    let thin = crest.iter().all(|&(x, z)| {
        [1, -1]
            .iter()
            .all(|s| surface.get(&(x + s * step.1.abs(), z + s * step.0.abs())) != Some(&ridge))
    });
    thin.then_some((ridge, crest, step))
}

/// Half a block of the roof's tile along the ridge of an old European house.
fn ridge_cap(editor: &mut WorldEditor, config: &BuildingConfig, surface: &RoofSurface) {
    if config.region != BuildingRegion::Europe || !old(config) {
        return;
    }
    let Some(slab) = config.roof_block.and_then(regional::roofs::slab_of) else {
        return;
    };
    let Some((ridge, crest, _)) = thin_ridge(surface) else {
        return;
    };
    let y = ridge + config.abs_terrain_offset + 1;
    for (x, z) in crest {
        // Over a crest that ends in a bottom slab or a stair the cap would float half a block up.
        let half = editor.get_block_absolute(x, y - 1, z).is_some_and(|b| {
            let top = editor
                .block_properties_absolute(x, y - 1, z)
                .is_some_and(|p| is_top_slab(&p));
            b.name().ends_with("_stairs") || (b.name().ends_with("_slab") && !top)
        });
        if half {
            continue;
        }
        place_props(editor, bottom_slab(slab), x, y, z);
        tally("ridgecap", x, z);
    }
}

/// A rod on the point of a turret or at both ends of an old villa's hipped ridge.
fn finials(
    editor: &mut WorldEditor,
    config: &BuildingConfig,
    roof: RoofType,
    surface: &RoofSurface,
) {
    let turret = matches!(roof, RoofType::Pyramidal | RoofType::Cone);
    let villa = roof == RoofType::Hipped
        && config.category == BuildingCategory::House
        && config.era == ArchEra::HistoricOrnate;
    if !(turret || villa) {
        return;
    }
    let Some(&top) = surface.values().max() else {
        return;
    };
    let mut peak: Vec<(i32, i32)> = surface
        .iter()
        .filter(|(_, &y)| y == top)
        .map(|(&c, _)| c)
        .collect();
    peak.sort_unstable();
    let ends = match (turret, peak.len()) {
        (true, 1) => vec![peak[0]],
        (false, 3..) => vec![peak[0], peak[peak.len() - 1]],
        _ => return,
    };
    for (x, z) in ends {
        place(
            editor,
            LIGHTNING_ROD,
            x,
            top + config.abs_terrain_offset + 1,
            z,
        );
        tally("finial", x, z);
    }
}

/// Whether snow slides off roofs here onto people: the Alps and their like.
fn mountains(look: &Regional) -> bool {
    let style = crate::regional_style::style_name(look.style);
    style.starts_with("at-") || style.starts_with("ch-") || style.contains("alp")
}

/// A guard rail on the second course over the eave.
fn snow_guards(editor: &mut WorldEditor, config: &BuildingConfig, surface: &RoofSurface) {
    for n in ROOF_SIDES {
        let Some(cells) = courses(surface, n).into_values().next() else {
            continue;
        };
        let cells = run(&cells, n);
        if cells.len() < 5 {
            continue;
        }
        for &(x, z) in &cells[1..cells.len() - 1] {
            let y = surface[&(x, z)] + config.abs_terrain_offset + 1;
            place_connected(editor, IRON_BARS, x, y, z);
        }
        tally("snowguard", cells[0].0, cells[0].1);
    }
}

/// Whether the house is old or protected enough that panels stand on it only where mapped.
fn listed(config: &BuildingConfig, element: &ProcessedWay) -> bool {
    config.era == ArchEra::HistoricOrnate
        || config.regional.is_some_and(|l| l.place == Place::OldTown)
        || ["heritage", "historic"]
            .iter()
            .any(|k| element.tags.contains_key(*k))
}

/// Share of houses with panels on their pitched roof, by where they stand.
fn panel_share((lat, lon): (f64, f64)) -> f64 {
    let within = |a: f64, b: f64, c: f64, d: f64| (a..=b).contains(&lat) && (c..=d).contains(&lon);
    // Germany and the Low Countries, Italy, Spain, Australia.
    let sunny = within(47.0, 55.0, 2.5, 15.0)
        || within(36.0, 47.0, 7.0, 18.5)
        || within(36.0, 43.8, -9.5, 3.3)
        || within(-44.0, -10.0, 113.0, 154.0);
    if sunny {
        0.22
    } else {
        0.07
    }
}

/// The top of the roof at a cell in half blocks, where it is roofing and not something on it.
fn roof_top(
    editor: &WorldEditor,
    config: &BuildingConfig,
    surface: &RoofSurface,
    c: (i32, i32),
) -> Option<i32> {
    let y = surface.get(&c)? + config.abs_terrain_offset;
    let block = editor.get_block_absolute(c.0, y, c.1)?;
    let name = block.name();
    if name.ends_with("_slab") {
        let low = match editor.block_properties_absolute(c.0, y, c.1) {
            Some(fastnbt::Value::Compound(p)) => p
                .get("type")
                .is_none_or(|t| *t == fastnbt::Value::String("bottom".into())),
            _ => true,
        };
        return Some(2 * y + i32::from(!low));
    }
    (name.ends_with("_stairs") || Some(block) == config.roof_block).then_some(2 * y + 1)
}

/// A clean rectangle on the slope facing `n`, 3 to 8 wide and 2 to 4 up, level along its rows,
/// climbing evenly, with a cell of the same slope all round it.
fn panel_spot(
    top: &impl Fn((i32, i32)) -> Option<i32>,
    cells: &[(i32, i32)],
    n: (i32, i32),
) -> Option<Vec<(i32, i32)>> {
    let a = (n.1.abs(), n.0.abs());
    let at = |(x, z): (i32, i32), i: i32, j: i32| (x + a.0 * j - n.0 * i, z + a.1 * j - n.1 * i);
    let fits = |o: (i32, i32), depth: i32, width: i32| {
        let mut below = top(at(o, -1, 0))?;
        let first = below;
        for i in 0..=depth {
            let row = top(at(o, i, 0))?;
            if !(0..=2).contains(&(row - below))
                || (-1..=width).any(|j| top(at(o, i, j)) != Some(row))
            {
                return None;
            }
            below = row;
        }
        (below - first >= depth).then_some(())
    };
    [(4, 8), (3, 6), (3, 4), (2, 4), (2, 3)]
        .into_iter()
        .find_map(|(depth, width)| {
            let o = *cells.iter().find(|&&c| fits(c, depth, width).is_some())?;
            Some(
                (0..depth)
                    .flat_map(|i| (0..width).map(move |j| at(o, i, j)))
                    .collect(),
            )
        })
}

/// Panels lying in the sunny slope: the south one north of the equator, else east or west. Their
/// cells leave the `surface`, so no chimney stands among them.
fn panels(
    editor: &mut WorldEditor,
    config: &BuildingConfig,
    element: &ProcessedWay,
    surface: &mut RoofSurface,
) {
    let anchor = editor.geo_anchor();
    let wanted = RoofFacts::of(element).solar
        || !listed(config, element) && roll(config, 0x50A2_0000_0000_0002, panel_share(anchor));
    if !wanted
        || !regional::ordinary(config.category)
        || config.condition != BuildingCondition::Normal
        || !config.is_ground_level
    {
        return;
    }
    let mut cells: Vec<(i32, i32)> = surface.keys().copied().collect();
    cells.sort_unstable();
    let sun = if anchor.0 >= 0.0 { (0, 1) } else { (0, -1) };
    let top = |c| roof_top(editor, config, surface, c);
    let Some(spot) = [sun, (1, 0), (-1, 0)]
        .into_iter()
        .find_map(|n| panel_spot(&top, &cells, n))
    else {
        return;
    };
    for &(x, z) in &spot {
        let y = surface[&(x, z)] + config.abs_terrain_offset;
        let Some(old) = editor.get_block_absolute(x, y, z) else {
            continue;
        };
        let new = if old.name().ends_with("_slab") {
            BLACK_CONCRETE_SLAB
        } else if old.name().ends_with("_stairs") {
            BLACK_CONCRETE_STAIRS
        } else {
            BLACK_CONCRETE
        };
        // Same shape as the tile it replaces.
        let shape = editor.block_properties_absolute(x, y, z);
        force(editor, BlockWithProperties::new(new, shape), x, y, z);
        surface.remove(&(x, z));
    }
    tally("solar", spot[0].0, spot[0].1);
}

/// What goes on a pitched roof before its chimneys, which keep off the cells taken here.
pub(super) fn pitched(
    editor: &mut WorldEditor,
    config: &BuildingConfig,
    roof: RoofType,
    facade: &FacadePlan,
    element: &ProcessedWay,
    surface: &mut RoofSurface,
) {
    if pitched_shape(roof) {
        panels(editor, config, element, surface);
    }
    let Some(look) = look(config) else {
        return;
    };
    finials(editor, config, roof, surface);
    if !pitched_shape(roof) {
        return;
    }
    if mountains(&look) {
        snow_guards(editor, config, surface);
    }
    ridge_cap(editor, config, surface);
    if !eyelids(editor, config, facade, surface) {
        roof_windows(editor, config, facade, surface);
    }
}

/// Whether stacks here are the tall ones of the Low Countries.
fn tall_stacks((lat, lon): (f64, f64)) -> bool {
    (49.4..=53.7).contains(&lat) && (2.5..=7.3).contains(&lon)
}

/// Regional stacks and the chimney walls of Paris. `stacks` are the shaft tops just built.
pub(super) fn chimneys(
    editor: &mut WorldEditor,
    config: &BuildingConfig,
    roof: RoofType,
    party: &FnvHashSet<(i32, i32)>,
    surface: &RoofSurface,
    stacks: &[(i32, i32, i32)],
    shaft: Block,
) {
    let Some(look) = look(config) else {
        return;
    };
    let tall = tall_stacks(editor.geo_anchor()) && old(config);
    let wide = regional::roofs::saxon(&look) && old(config);
    // Brick on a brick roof does not show: the old Transylvanian stack is plastered like its house.
    let plaster = wide && !is_glass_wall(config.wall_block);
    for &(x, top, z) in stacks {
        if plaster {
            let base = surface
                .get(&(x, z))
                .map_or(top, |&y| y + config.abs_terrain_offset);
            for y in base + 1..=top {
                force_block(editor, config.wall_block, x, y, z);
            }
        }
        if tall {
            let cap = editor.get_block_absolute(x, top + 1, z);
            force_block(editor, shaft, x, top + 1, z);
            if let Some(cap) = cap {
                force_block(editor, cap, x, top + 2, z);
            }
        } else if wide && coord_rng(x, z, 0xB20A_D000).random_bool(0.3) {
            // The old broad stack: two along the ridge under a brick lid.
            let here = surface.get(&(x, z));
            let Some((ox, oz)) = [(x + 1, z), (x, z + 1)]
                .into_iter()
                .find(|c| surface.get(c).is_some() && surface.get(c) == here)
            else {
                continue;
            };
            // A stack already two wide stays as it is.
            if stacks
                .iter()
                .any(|s| (s.0 - x).abs() + (s.2 - z).abs() == 1)
            {
                continue;
            }
            let base = here.map_or(top, |&y| y + config.abs_terrain_offset);
            for y in base..=top {
                let body = if plaster { config.wall_block } else { shaft };
                force_block(editor, body, ox, y, oz);
            }
            for (cx, cz) in [(x, z), (ox, oz)] {
                force_block(editor, BRICK_SLAB, cx, top + 1, cz);
            }
        }
    }
    let city = matches!(look.place, Place::InnerCity | Place::OldTown);
    let paris = (48.80..=48.92).contains(&editor.geo_anchor().0)
        && (2.22..=2.47).contains(&editor.geo_anchor().1);
    if paris && city && (pitched_shape(roof) || roof == RoofType::Mansard) {
        chimney_wall(editor, config, party, surface, shaft);
    }
}

/// Longest chimney wall in blocks.
const WALL_CELLS: usize = 5;

/// A thin wall with a row of pots on one party line, over the two highest courses there.
fn chimney_wall(
    editor: &mut WorldEditor,
    config: &BuildingConfig,
    party: &FnvHashSet<(i32, i32)>,
    surface: &RoofSurface,
    shaft: Block,
) {
    let Some(&top) = surface.values().max() else {
        return;
    };
    // The edge cells with a neighbouring house beyond, by the way out.
    let line = |(dx, dz): (i32, i32)| -> Vec<(i32, i32)> {
        let mut cells: Vec<(i32, i32)> = surface
            .iter()
            .filter(|(&(x, z), _)| {
                !surface.contains_key(&(x + dx, z + dz))
                    && (0..=2).any(|k| party.contains(&(x + dx * k, z + dz * k)))
            })
            .map(|(&c, _)| c)
            .collect();
        cells.sort_unstable();
        cells
    };
    // One side only, the same way round for every house of a row.
    let Some(cells) = [(1, 0), (0, 1), (-1, 0), (0, -1)]
        .into_iter()
        .map(line)
        .find(|c| c.len() >= 3)
    else {
        return;
    };
    // The highest stretch of that edge; a low roof need not come near its ridge there.
    let len = cells.len().min(WALL_CELLS);
    let Some(run) = cells
        .windows(len)
        .max_by_key(|w| w.iter().map(|c| surface[c]).min())
    else {
        return;
    };
    let top = run.iter().map(|c| surface[c]).max().unwrap_or(top);
    let abs = config.abs_terrain_offset;
    for (i, &(x, z)) in run.iter().enumerate() {
        for y in surface[&(x, z)] + 1..=top + 1 {
            force_block(editor, shaft, x, y + abs, z);
        }
        let cap = if i % 2 == 0 {
            EMPTY_FLOWER_POT
        } else {
            BRICK_SLAB
        };
        force_block(editor, cap, x, top + 2 + abs, z);
    }
    tally("chimneywall", run[0].0, run[0].1);
}

/// Sparse panels and aerials on a flat roof, after its plant.
pub(super) fn flat(
    editor: &mut WorldEditor,
    deck: &mut RoofDeck,
    brief: &RooftopBrief,
    config: &BuildingConfig,
    element: &ProcessedWay,
) {
    let facts = RoofFacts::of(element);
    let Some(look) = look(config) else {
        return;
    };
    if brief.green || brief.car_deck {
        return;
    }
    let y = deck.surface_y + 1;
    let [x0, z0, x1, z1] = deck.bounds();
    let free = deck.free_cells();
    let reach = (x1 - x0).max(z1 - z0) / 2;
    let heart = deck.heart();
    let northern = editor.geo_anchor().0 >= 0.0;
    let share = match config.region {
        BuildingRegion::Europe | BuildingRegion::NorthAmerica => 0.12,
        BuildingRegion::Other => 0.0,
    };
    if facts.solar || (!brief.own_solar && free >= 48 && roll(config, 0x50A2_0000_0000_0001, share))
    {
        // Two short rows tilted to the sun, a walk between them.
        if let Some((x, z)) = deck.find_near(heart, 4, 3, 2, reach) {
            let uphill = if northern { "north" } else { "south" };
            let panel = cached_prop_block(
                DEEPSLATE_TILE_STAIRS,
                &[
                    ("facing", uphill),
                    ("half", "bottom"),
                    ("shape", "straight"),
                ],
            );
            for dz in [0, 2] {
                for dx in 0..4 {
                    place_props(editor, panel.clone(), x + dx, y, z + dz);
                }
            }
            deck.reserve(x, z, 4, 3);
            tally("solar", x, z);
        }
    }
    // Few homes show an aerial or a dish from the air.
    if (brief.residential || look.usage == Use::House || look.usage == Use::Flats)
        && roll(config, 0xAE21_A100_0000_0001, 0.2)
    {
        let corner = (x0 + (x1 - x0) / 4, z0 + (z1 - z0) / 4);
        if let Some((x, z)) = deck.find_near(corner, 1, 1, 2, reach) {
            place(editor, COBBLESTONE_WALL, x, y, z);
            if roll(config, 0xD154_0000_0000_0001, 0.5) {
                let dish = cached_prop_block(
                    IRON_TRAPDOOR,
                    &[("facing", "south"), ("half", "bottom"), ("open", "true")],
                );
                place_props(editor, dish, x, y + 1, z);
                tally("dish", x, z);
            } else {
                place(editor, LIGHTNING_ROD, x, y + 1, z);
                tally("antenna", x, z);
            }
            deck.reserve(x, z, 1, 1);
        }
    }
}

/// How a dormer is roofed.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Dormer {
    Gabled,
    Shed,
    Hipped,
}

/// The same for all dormers of one house.
pub(super) fn dormer_kind(element_id: u64) -> Dormer {
    match element_rng(element_id ^ 0xD02E_0000_0000_0001).random_range(0..10) {
        0..=5 => Dormer::Gabled,
        6..=7 => Dormer::Shed,
        _ => Dormer::Hipped,
    }
}

#[cfg(test)]
#[path = "roof_details_tests.rs"]
mod tests;
