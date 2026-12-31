//! Balconies, loggias, bay windows and galleries (`balconies.*`).

use super::*;
use crate::element_processing::connected_blocks::{
    connected_fence, connected_wall, joins, whole_block,
};
use std::collections::{BTreeMap, BTreeSet};

/// The kit's balconies on a block of flats: the band, what they are built of, and whether the
/// windows get French railings.
pub(in super::super) fn pick(
    look: Option<Regional>,
    category: BuildingCategory,
    storeys: i32,
    tall: bool,
    front: bool,
    trim: Block,
) -> Option<(BalconyBand, Option<BalconyKit>, bool)> {
    let look = look.filter(|_| {
        front
            && storeys >= 2
            && matches!(
                category,
                BuildingCategory::Residential | BuildingCategory::House
            )
    })?;
    let word = look.word(Field::BalconiesBalcony)?;
    let band = match word {
        // Hung by `build`.
        _ if hung_here(&look, tall).is_some() => BalconyBand::Bare,
        "none" | "juliet" => BalconyBand::Bare,
        "every_bay" => BalconyBand::EveryBay,
        "stacked" => BalconyBand::Alternating,
        "run" if !tall => BalconyBand::Run,
        "run" => BalconyBand::EveryBay,
        // Singles over a dozen storeys read as noise.
        _ if tall => BalconyBand::Alternating,
        _ => BalconyBand::Scattered,
    };
    let stacked = matches!(band, BalconyBand::EveryBay | BalconyBand::Alternating);
    let solid = |glazed| BalconyKit::Parapet {
        block: trim,
        glazed,
    };
    let kit = if stacked && look.is(Field::BalconiesGlazed) == Some(true) {
        Some(solid(true))
    } else {
        match look.word(Field::BalconiesRail) {
            Some("glass") => Some(BalconyKit::Glass),
            Some("metal_panel") => Some(BalconyKit::Panels(IRON_TRAPDOOR)),
            Some("timber_panel") => Some(BalconyKit::Panels(SPRUCE_TRAPDOOR)),
            Some("solid") => Some(solid(false)),
            Some("wrought" | "balustrade") => Some(BalconyKit::Wrought),
            _ => None,
        }
    };
    let french = word == "juliet" || hung_here(&look, tall) == Some(HAUSSMANN);
    Some((band, kit, french))
}

/// A running balcony on the second floor and on the top one, the fifth of most Paris houses, and
/// French railings between. French town houses of before the wars take it for a plain `run`; the
/// kits' ages have no cut at 1914.
const HAUSSMANN: &str = "run_second_fifth";

/// Of the floor rows over the ground floor, those with a running balcony.
fn second_and_top(rows: &[i32]) -> Vec<i32> {
    match rows {
        [_, second, _, .., top] => vec![*second, *top],
        [_, second, ..] => vec![*second],
        _ => rows.to_vec(),
    }
}

fn haussmann(look: &Regional) -> bool {
    matches!(look.age, Age::Pre1900 | Age::To1945)
        && look.place != Place::Village
        && look.word(Field::BalconiesRail) != Some("timber_panel")
        && crate::regional_style::style_name(look.style).starts_with("fr-")
}

/// The kit's word where `build` hangs the balconies.
fn hung_here(look: &Regional, tall: bool) -> Option<&'static str> {
    let word = look.word(Field::BalconiesBalcony)?;
    match word {
        "stacked" | "every_bay" | "scattered" | "corner" | HAUSSMANN => Some(word),
        "run" if haussmann(look) => Some(HAUSSMANN),
        // A dozen storeys of them from end to end read as a grille.
        "run" if tall => Some("every_bay"),
        "run" if look.share(Field::BalconiesGlazed) > Some(0.25) => Some(word),
        _ => None,
    }
}

/// Changes the plan before a block is set.
pub(super) fn plan(
    config: &mut BuildingConfig,
    _element: &ProcessedWay,
    _facade: &FacadePlan,
    look: &Regional,
) {
    if config.balcony_band == BalconyBand::Bare
        && hung_here(look, config.is_tall_building).is_some()
    {
        // Or the balconies the region had before come back.
        config.balconies_before = None;
    }
}

/// Builds on the finished house. Returns the cells before the wall that bays and balconies
/// stand on, each with its cost in points of `walls::relief_budget`.
pub(super) fn build(
    editor: &mut WorldEditor,
    site: &Site,
    look: &Regional,
) -> FnvHashMap<(i32, i32), i32> {
    let config = site.config;
    let homes = config.balcony_housing()
        || (matches!(look.usage, Use::Flats | Use::House)
            && matches!(
                config.category,
                BuildingCategory::Default | BuildingCategory::TallBuilding
            ));
    if !homes
        || config.fire_escape
        || !config.punched_windows()
        || config.storey_rows() < 2 * config.floor_cycle
    {
        return FnvHashMap::default();
    }
    let mut walls = Walls::of(site);
    if config.row.is_none_or(|r| r.bays.is_none())
        && look.is(Field::BalconiesBayWindow) == Some(true)
    {
        walls.bay_windows(editor, look);
    }
    let mut built: FnvHashMap<(i32, i32), i32> = walls.taken.iter().map(|&c| (c, 2)).collect();
    if config.balcony_band != BalconyBand::Bare || balcony_label(&site.element.tags).is_some() {
        return built;
    }
    let word = if look.is(Field::BalconiesGallery) == Some(true) {
        Some("gallery")
    } else {
        hung_here(look, config.is_tall_building)
    };
    if let Some(word) = word {
        let hung = walls.balconies(editor, look, word);
        built.extend(hung.into_iter().map(|c| (c, 1)));
    }
    // The generator hangs no railings on a front it leaves bare.
    if config.french_windows {
        generate_french_railings(
            editor,
            config,
            &facade_columns(&site.element.nodes, config),
            site.passages,
            site.facade,
            &BalconySite {
                config,
                facade: site.facade,
                passages: site.passages,
                footprints: Some(site.footprints),
                eave_strip: None,
                wall: WallRuns::default(),
                taken: FnvHashSet::default(),
            },
        );
    }
    built
}

/// What closes the open sides of a balcony.
#[derive(Clone, Copy)]
enum Side {
    /// Bars, panes, fence or balusters.
    Rail(Block),
    Parapet(Block),
    /// Closed by the owner: `rows` of parapet over the floor, then panes up to the next floor.
    Glazed {
        parapet: Block,
        rows: i32,
        pane: Block,
    },
}

/// One flat's balcony on one storey.
struct Balcony {
    /// Its cells, and whether each is at an end of it.
    cells: BTreeMap<(i32, i32), bool>,
    side: Side,
}

/// One straight wall, its columns in order, and the first and last column of each window.
struct Front {
    cols: Vec<WallColumn>,
    bays: Vec<(usize, usize)>,
}

struct Walls<'a> {
    site: &'a Site<'a>,
    fronts: Vec<Front>,
    /// The building's cells, walls included.
    inside: FnvHashSet<(i32, i32)>,
    /// Cells before the walls already built on.
    taken: FnvHashSet<(i32, i32)>,
}

const NEXT: [(i32, i32); 4] = [(0, -1), (0, 1), (1, 0), (-1, 0)];

/// A seed for one spot of the building, the same in every piece of the world.
fn spot(config: &BuildingConfig, (x, z): (i32, i32), n: i32) -> u64 {
    coord_rng(
        x,
        z,
        config.style_seed ^ (n as u64) << 32 ^ 0xBA1C_0000_0000_0077,
    )
    .random()
}

/// Whether a balcony may take the place of a block: free air, or against the wall its dressing.
fn yields(editor: &WorldEditor, x: i32, y: i32, z: i32, at_wall: bool) -> bool {
    editor.get_block_absolute(x, y, z).is_none_or(|b| {
        let grown = |b: Block| {
            ["_log", "_leaves", "_wood", "ladder"]
                .iter()
                .any(|end| b.name().ends_with(end))
        };
        b == AIR || (at_wall && !grown(b))
    })
}

impl<'a> Walls<'a> {
    fn of(site: &'a Site<'a>) -> Self {
        let columns = facade_columns(&site.element.nodes, site.config);
        let mut runs: BTreeMap<usize, Vec<WallColumn>> = BTreeMap::new();
        for wc in columns.iter() {
            runs.entry(wc.run).or_default().push(*wc);
        }
        let inside = site
            .floor
            .iter()
            .copied()
            .chain(columns.iter().map(|wc| (wc.x, wc.z)))
            .collect();
        let fronts = runs
            .into_values()
            .map(|mut cols| {
                cols.sort_by_key(|wc| wc.pos);
                cols.dedup_by_key(|wc| wc.pos);
                let mut bays: Vec<(usize, usize)> = Vec::new();
                let mut last = None;
                for (i, wc) in cols.iter().enumerate() {
                    let BaySlot::Window { bay, .. } = wc.slot() else {
                        continue;
                    };
                    if last == Some(bay) {
                        bays.last_mut().unwrap().1 = i;
                    } else {
                        bays.push((i, i));
                    }
                    last = Some(bay);
                }
                Front { cols, bays }
            })
            .collect();
        Self {
            site,
            fronts,
            inside,
            taken: FnvHashSet::default(),
        }
    }

    /// First row of the first storey over the ground, and one past the top.
    fn rows(&self) -> (i32, i32) {
        let c = self.site.config;
        (
            c.start_y_offset + c.grammar_anchor() + c.floor_cycle,
            c.end_row(),
        )
    }

    /// Whether something may stand out from a wall column.
    fn free(&self, wc: &WallColumn) -> bool {
        let site = self.site;
        let (a, b) = (&site.element.nodes[wc.seg], &site.element.nodes[wc.seg + 1]);
        !front_blocked(
            wc,
            site.config,
            site.passages,
            site.facade,
            Some((site.footprints, site.own_cells)),
        ) && !site.facade.is_stair(wc.x, wc.z)
            && !too_steep_for_a_run(a.x, a.z, b.x, b.z)
    }

    /// Cells out from the columns to one straight edge, `depth` before the foremost of them, each
    /// with whether it is at an end. None where the building itself, a neighbour or something
    /// already built is in the way.
    fn cells(&self, cols: &[WallColumn], depth: i32) -> Option<BTreeMap<(i32, i32), bool>> {
        let out = |wc: &WallColumn| wc.x * wc.normal.0 + wc.z * wc.normal.1;
        let edge = depth + cols.iter().map(out).max()?;
        let mut cells = BTreeMap::new();
        for (i, wc) in cols.iter().enumerate() {
            let reach = edge - out(wc);
            if !self.free(wc) || reach > depth + 2 {
                return None;
            }
            let at = |d: i32| (wc.x + wc.normal.0 * d, wc.z + wc.normal.1 * d);
            for d in 1..=reach {
                let c = at(d);
                if self.inside.contains(&c) || self.taken.contains(&c) {
                    return None;
                }
                let end = i == 0 || i == cols.len() - 1;
                *cells.entry(c).or_insert(true) &= end;
            }
            // Nor into the slot between two houses.
            if [reach, reach + 1].map(at).iter().any(|&(x, z)| {
                self.site.foreign(x, z)
                    || !self.site.footprints.in_bounds(x, z)
                    || self.inside.contains(&(x, z))
            }) {
                return None;
            }
        }
        Some(cells)
    }

    /// Whether the cells are free from floor row `h` up `rows` rows, high enough over the street.
    fn clear(
        &self,
        editor: &WorldEditor,
        cells: &BTreeMap<(i32, i32), bool>,
        h: i32,
        rows: i32,
    ) -> bool {
        let y = h + self.site.config.abs_terrain_offset;
        cells.keys().all(|&(x, z)| {
            let at_wall = NEXT
                .iter()
                .any(|&(dx, dz)| self.inside.contains(&(x + dx, z + dz)));
            let road = self.site.on_road(x, z) || editor.on_carriageway(x, z);
            y - editor.get_ground_level(x, z) >= if road { 5 } else { 4 }
                && (y..y + rows).all(|y| yields(editor, x, y, z, at_wall))
        })
    }

    /// Whether the wall stands behind all of a balcony on floor row `h`. Another piece of the
    /// world may not see the far end of a long wall: no stack may go by what this says of another.
    fn walled(&self, editor: &WorldEditor, cols: &[WallColumn], h: i32) -> bool {
        let y = h + self.site.config.abs_terrain_offset;
        cols.iter().all(|wc| {
            editor
                .get_block_absolute(wc.x, y, wc.z)
                .is_some_and(|b| b != AIR)
        })
    }

    /// Whether the wall has a window here on the storey over floor row `h`.
    fn window(&self, wc: &WallColumn, h: i32) -> bool {
        let col = wc.facade(self.site.facade);
        (h + 1..h + self.site.config.floor_cycle).any(|h| glazed_at(h, self.site.config, col))
    }

    /// Hangs them; the cells they take.
    fn balconies(
        &self,
        editor: &mut WorldEditor,
        look: &Regional,
        word: &'static str,
    ) -> Vec<(i32, i32)> {
        let config = self.site.config;
        let cycle = config.floor_cycle;
        let mut kit = Kit::of(config, look);
        let gallery = word == "gallery";
        let paris = word == HAUSSMANN;
        if paris {
            (kit.depth, kit.brackets, kit.fins) = (1, true, false);
        }
        let estate = look.place == Place::Estate && !paris;
        let street = |front: &Front| {
            let mut cols = front.cols.iter();
            cols.any(|wc| self.site.facade.is_balcony_front(wc.x, wc.z))
        };
        // The narrow ends of a slab are blind; an old corner house has balconies round the corner.
        let slab = estate || matches!(look.age, Age::To1990 | Age::Since1990);
        let sides = self.fronts.iter().filter(|f| estate || street(f));
        let longest = sides.map(|f| f.cols.len()).max().unwrap_or(0);
        let (first_h, top_h) = self.rows();
        let whole = gallery || paris || word == "run";
        let mut rows: Vec<i32> = (first_h..top_h).step_by(cycle as usize).collect();
        if paris {
            rows = second_and_top(&rows);
        }
        // Singles up a high front read as noise.
        let singles = word == "scattered" && rows.len() <= 4;
        // Which of a wall's windows carry a stack.
        let pattern: &[bool] = match word {
            "stacked" => [
                &[true, false][..],
                &[true, true, false],
                &[false, true, true, false],
                &[true, false, false],
            ][(spot(config, (0, 0), 1) % 4) as usize],
            "scattered" => &[false, true, false],
            // A pair, then a bay without: a front of nothing but balconies hides its wall.
            // The small ones of an old front hang at every window.
            "every_bay" if kit.depth > 1 => &[true, true, false],
            _ => &[true],
        };
        let mut storeys: BTreeMap<i32, Vec<Balcony>> = BTreeMap::new();
        for front in &self.fronts {
            // A slab stands in a green with balconies on both its long sides.
            if !(estate || street(front)) || (slab && front.cols.len() * 2 < longest) {
                continue;
            }
            let chosen: Vec<(usize, usize)> = front
                .bays
                .iter()
                .enumerate()
                .filter(|&(n, _)| match word {
                    "corner" => n == 0 || n + 1 == front.bays.len(),
                    _ => singles || pattern[n % pattern.len()],
                })
                .map(|(_, &bay)| bay)
                .collect();
            // Each stack: its first window column, its cells and the storeys it can hang on.
            let mut stacks = Vec::new();
            for (n, &(a, b)) in chosen.iter().enumerate() {
                // Neighbours a pier or two apart share it, the others end a column past the window.
                let shared = |gap: usize| {
                    !singles
                        && gap
                            <= match kit.depth {
                                _ if whole => 7,
                                1 => 2,
                                _ => 3,
                            }
                };
                let lo = match n.checked_sub(1).map(|p| a - chosen[p].1 - 1) {
                    Some(gap) if shared(gap) => a - gap / 2,
                    _ if gallery => 0,
                    _ => a.saturating_sub(1),
                };
                let hi = match chosen.get(n + 1).map(|next| next.0 - b - 1) {
                    Some(gap) if shared(gap) => b + gap.div_ceil(2),
                    _ if gallery => front.cols.len() - 1,
                    _ => (b + 1).min(front.cols.len() - 1),
                };
                let cols = &front.cols[lo..=hi];
                let Some(cells) = self.cells(cols, kit.depth).filter(|_| cols.len() >= 3) else {
                    continue;
                };
                let fits = |&h: &i32| {
                    self.window(&front.cols[a], h)
                        && self.walled(editor, cols, h)
                        && self.clear(editor, &cells, h, cycle)
                };
                let on: Vec<i32> = rows.iter().copied().filter(fits).collect();
                let whole_stack = on.windows(2).all(|p| p[1] - p[0] == cycle);
                if singles || paris || (whole_stack && on.len() + 2 >= rows.len()) {
                    stacks.push((&front.cols[a], cells, on));
                }
            }
            for (wc, cells, on) in stacks {
                for h in on {
                    let seed = spot(config, (wc.x, wc.z), h);
                    if singles && seed % 100 >= 38 {
                        continue;
                    }
                    let storey = storeys.entry(h).or_default();
                    // Two walls meet in an inner corner.
                    if cells
                        .keys()
                        .all(|c| storey.iter().all(|o| !o.cells.contains_key(c)))
                    {
                        storey.push(Balcony {
                            cells: cells.clone(),
                            side: match seed % 8 {
                                _ if gallery || paris => kit.open,
                                0 => kit.odd,
                                _ => kit.main,
                            },
                        });
                    }
                }
            }
        }
        let mut below: BTreeMap<(i32, i32), bool> = BTreeMap::new();
        for (&h, on) in &storeys {
            below = self.storey(editor, &kit, h, on, &below, word);
            // What is closed has a roof where nothing hangs over it.
            let over = storeys.get(&(h + cycle));
            for (&(x, z), _) in below.iter().filter(|(_, &closed)| closed) {
                if over.is_none_or(|o| o.iter().all(|b| !b.cells.contains_key(&(x, z)))) {
                    editor.set_block_with_properties_absolute(
                        rooftops::bottom_slab(kit.floor),
                        x,
                        h + cycle + config.abs_terrain_offset,
                        z,
                        Some(&[AIR]),
                        None,
                    );
                }
            }
        }
        let hung = storeys.values().flatten();
        hung.flat_map(|b| b.cells.keys().copied()).collect()
    }

    /// Builds the balconies of one storey; its cells, and whether each is closed to the next floor.
    fn storey(
        &self,
        editor: &mut WorldEditor,
        kit: &Kit,
        h: i32,
        on: &[Balcony],
        below: &BTreeMap<(i32, i32), bool>,
        word: &str,
    ) -> BTreeMap<(i32, i32), bool> {
        let gallery = word == "gallery";
        // Else a rail parts each flat's piece from the next.
        let one = gallery || word == HAUSSMANN;
        let config = self.site.config;
        let y = h + config.abs_terrain_offset;
        let top = y + config.floor_cycle;
        let owner: BTreeMap<(i32, i32), usize> = on
            .iter()
            .enumerate()
            .flat_map(|(i, b)| b.cells.keys().map(move |&c| (c, i)))
            .collect();
        let open_air = |c: (i32, i32)| !owner.contains_key(&c) && !self.inside.contains(&c);
        let mut closed = BTreeMap::new();
        let mut rails: Vec<(i32, i32, i32, Block)> = Vec::new();
        for (i, b) in on.iter().enumerate() {
            let rim = |&(x, z): &(i32, i32)| {
                (-1..=1).any(|dx| (-1..=1).any(|dz| open_air((x + dx, z + dz))))
                    || !one
                        && NEXT
                            .iter()
                            .any(|&(dx, dz)| owner.get(&(x + dx, z + dz)).is_some_and(|&o| o < i))
            };
            let edge: BTreeSet<(i32, i32)> = b.cells.keys().copied().filter(rim).collect();
            for (n, (&(x, z), &end)) in b.cells.iter().enumerate() {
                let mut set = |block: Block, y: i32| {
                    editor.set_block_absolute(block, x, y, z, None, Some(&[]));
                };
                let rim = edge.contains(&(x, z));
                let fin = kit.fins && end;
                closed.insert((x, z), fin || matches!(b.side, Side::Glazed { .. }));
                // Dressing of the wall that is now indoors.
                for y in y + 1..top {
                    set(AIR, y);
                }
                if fin {
                    for y in y..top {
                        set(config.wall_block, y);
                    }
                    continue;
                }
                let post = gallery && rim && (end || n % 5 == 0);
                match b.side {
                    Side::Glazed {
                        parapet,
                        rows,
                        pane,
                    } if rim => {
                        for y in y..=y + rows {
                            set(parapet, y);
                        }
                        rails.extend((y + rows + 1..top).map(|y| (x, y, z, pane)));
                        continue;
                    }
                    Side::Rail(rail) if rim => {
                        let up = if post { top } else { y + 2 };
                        rails.extend((y + 1..up).map(|y| (x, y, z, rail)));
                    }
                    Side::Parapet(parapet) if rim => set(parapet, y + 1),
                    _ => {}
                }
                // Over panes a floor with no gap.
                if below.get(&(x, z)) == Some(&true) {
                    set(kit.floor_block, y);
                } else {
                    editor.set_block_with_properties_absolute(
                        make_top_slab(kit.floor),
                        x,
                        y,
                        z,
                        None,
                        Some(&[]),
                    );
                }
            }
            if kit.brackets {
                self.brackets(editor, b, y - 1);
            }
        }
        self.join(editor, &rails, &owner);
        closed
    }

    /// Consoles under the ends of a balcony, where the wall behind is solid.
    fn brackets(&self, editor: &mut WorldEditor, b: &Balcony, y: i32) {
        for (&(x, z), _) in b.cells.iter().filter(|(_, &end)| end) {
            for (dx, dz) in NEXT {
                let wall = (x + dx, z + dz);
                if self.inside.contains(&wall)
                    && editor
                        .get_block_absolute(wall.0, y, wall.1)
                        .is_some_and(whole_block)
                {
                    editor.set_block_with_properties_absolute(
                        upside_down_stair(
                            stairs_true_colour(self.site.config.trim_block),
                            facing_for_normal(-dx, -dz),
                        ),
                        x,
                        y,
                        z,
                        Some(&[AIR]),
                        None,
                    );
                    break;
                }
            }
        }
    }

    /// Sets rails and panes joined to each other, to a parapet beside them, and at their ends to the wall.
    fn join(
        &self,
        editor: &mut WorldEditor,
        rails: &[(i32, i32, i32, Block)],
        owner: &BTreeMap<(i32, i32), usize>,
    ) {
        for &(x, y, z, block) in rails {
            editor.set_block_absolute(block, x, y, z, None, Some(&[]));
        }
        for &(x, y, z, block) in rails {
            let mut sides = NEXT.map(|(dx, dz)| {
                owner.contains_key(&(x + dx, z + dz))
                    && editor
                        .get_block_absolute(x + dx, y, z + dz)
                        .is_some_and(|b| joins(block, b) || whole_block(b))
            });
            if sides.iter().filter(|&&s| s).count() < 2 {
                for (side, (dx, dz)) in sides.iter_mut().zip(NEXT) {
                    *side |= self.inside.contains(&(x + dx, z + dz));
                }
            }
            let [n, s, e, w] = sides;
            let state = if block.name().ends_with("_wall") {
                connected_wall(block, n, s, e, w)
            } else {
                connected_fence(block, n, s, e, w)
            };
            editor.set_block_with_properties_absolute(state, x, y, z, None, Some(&[]));
        }
    }

    /// Bay windows from the first storey up, a block out, over every second window of the street front.
    fn bay_windows(&mut self, editor: &mut WorldEditor, look: &Regional) {
        let config = self.site.config;
        let cycle = config.floor_cycle;
        let (first_h, top_h) = self.rows();
        let seed = spot(config, (0, 0), 2);
        let timber = look
            .block(Field::WindowsShutter)
            .and_then(planks)
            .filter(|_| matches!(look.age, Age::Pre1900 | Age::To1945) && !seed.is_multiple_of(3));
        let frame = timber.unwrap_or(if seed.is_multiple_of(5) {
            config.trim_block
        } else {
            config.wall_block
        });
        // Whole storeys only, under the wall's top row.
        let storeys = (top_h - first_h) / cycle;
        if storeys < 1 {
            return;
        }
        let end_h = first_h + storeys * cycle;
        let mut built: Vec<(i32, i32)> = Vec::new();
        for front in &self.fronts {
            let n = front.bays.len();
            for (i, &(a, b)) in front.bays.iter().enumerate() {
                let turn = if n > 2 {
                    i % 2 == 1
                } else {
                    i == seed as usize % n
                };
                let wc = &front.cols[a];
                if !turn
                    || a == 0
                    || b + 1 >= front.cols.len()
                    || !self.site.facade.is_street(wc.x, wc.z)
                {
                    continue;
                }
                let cols = &front.cols[a - 1..=b + 1];
                // No wider than three fifths of the front, or it is the front.
                let Some(cells) = self
                    .cells(cols, 1)
                    .filter(|_| cols.len() <= 7 && cols.len() * 5 <= front.cols.len() * 3)
                    .filter(|c| self.clear(editor, c, first_h, end_h - first_h))
                else {
                    continue;
                };
                let y0 = config.abs_terrain_offset;
                let slab = rooftops::bottom_slab(slab_true_colour(config.trim_block));
                for (i, wc) in cols.iter().enumerate() {
                    let col = wc.facade(self.site.facade);
                    let end = i == 0 || i == cols.len() - 1;
                    for d in 1..=2 {
                        let (x, z) = (wc.x + wc.normal.0 * d, wc.z + wc.normal.1 * d);
                        if !cells.contains_key(&(x, z)) {
                            continue;
                        }
                        built.push((x, z));
                        for h in first_h..end_h {
                            let glass = !end && glazed_at(h, config, col);
                            let block = if glass { config.window_block } else { frame };
                            editor.set_block_absolute(block, x, h + y0, z, None, Some(&[]));
                        }
                        editor.set_block_with_properties_absolute(
                            slab.clone(),
                            x,
                            end_h + y0,
                            z,
                            Some(&[AIR]),
                            None,
                        );
                        editor.set_block_with_properties_absolute(
                            upside_down_stair(
                                stairs_true_colour(frame),
                                facing_for_normal(wc.normal.0, wc.normal.1),
                            ),
                            x,
                            first_h - 1 + y0,
                            z,
                            Some(&[AIR]),
                            None,
                        );
                    }
                }
            }
        }
        self.taken.extend(built);
    }
}

/// The planks a shutter is made of.
fn planks(shutter: Block) -> Option<Block> {
    Some(match shutter {
        SPRUCE_TRAPDOOR => SPRUCE_PLANKS,
        DARK_OAK_TRAPDOOR => DARK_OAK_PLANKS,
        OAK_TRAPDOOR => OAK_PLANKS,
        BIRCH_TRAPDOOR => BIRCH_PLANKS,
        PALE_OAK_TRAPDOOR => PALE_OAK_PLANKS,
        _ => return None,
    })
}

/// What all balconies of a building share.
struct Kit {
    depth: i32,
    /// Side walls from floor to floor, as those of loggias.
    fins: bool,
    brackets: bool,
    floor: Block,
    floor_block: Block,
    /// As built, before anybody closed one.
    open: Side,
    /// What nearly all of them look like, and the few that differ.
    main: Side,
    odd: Side,
}

impl Kit {
    fn of(config: &BuildingConfig, look: &Regional) -> Self {
        let mut rng = element_rng(config.style_seed ^ 0xBA1C_0000_0000_0078);
        let town = matches!(look.place, Place::OldTown | Place::InnerCity);
        let old = matches!(look.age, Age::Pre1900 | Age::To1945);
        let depth = if old && town { 1 } else { 2 };
        let colours = [
            SMOOTH_STONE,
            config.wall_block,
            config.wall_block,
            WHITE_CONCRETE,
            LIGHT_GRAY_TERRACOTTA,
        ];
        let parapet = colours[rng.random_range(0..colours.len())];
        let wood = [SPRUCE_PLANKS, DARK_OAK_PLANKS, OAK_PLANKS][rng.random_range(0..3)];
        let open = match look.word(Field::BalconiesRail) {
            Some("glass") => Side::Rail(GLASS_PANE),
            Some("solid") => Side::Parapet(parapet),
            // Trapdoors round the floor read as splinters where the wall steps.
            Some("metal_panel") if depth > 1 => Side::Parapet(SMOOTH_STONE),
            Some("timber_panel") if depth > 1 => Side::Parapet(wood),
            Some("timber_panel") => Side::Rail(SPRUCE_FENCE),
            Some("balustrade") => Side::Rail(wall_true_colour(config.trim_block)),
            _ => Side::Rail(IRON_BARS),
        };
        let glazed = look.share(Field::BalconiesGlazed).unwrap_or(0.0);
        let closed = look.is(Field::BalconiesGlazed) == Some(true);
        // Every parapet of a building ends at one height. Low storeys closed throughout keep two
        // rows of glass over the edge of the floor.
        let rows = i32::from(!closed || config.floor_cycle > 3);
        let pane = [
            GLASS_PANE,
            GLASS_PANE,
            LIGHT_GRAY_STAINED_GLASS_PANE,
            GRAY_STAINED_GLASS_PANE,
        ][rng.random_range(0..4)];
        let glass = |parapet, pane| Side::Glazed {
            parapet,
            rows,
            pane,
        };
        let main = if closed { glass(parapet, pane) } else { open };
        let odd = match rng.random_range(0..10) {
            // A new block is of one piece, and so is one where nobody closes them.
            _ if look.age == Age::Since1990 || glazed < 0.05 => main,
            0..6 => glass(WHITE_CONCRETE, LIGHT_GRAY_STAINED_GLASS_PANE),
            6..8 => glass(SPRUCE_PLANKS, GLASS_PANE),
            _ if closed => open,
            _ => glass(parapet, GLASS_PANE),
        };
        let floor_block = if old { config.trim_block } else { SMOOTH_STONE };
        Self {
            depth,
            fins: depth > 1 && look.is(Field::BalconiesLoggia) == Some(true),
            brackets: depth == 1,
            floor: slab_true_colour(floor_block),
            floor_block,
            open,
            main,
            odd,
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::coordinate_system::cartesian::XZBBox;
    use crate::coordinate_system::geographic::LLBBox;
    use crate::element_processing::building_test_support::{
        bitmap_with_rect, rect_way, test_editor_at,
    };
    use clap::Parser as _;

    pub(in super::super) type World = HashMap<(i32, i32, i32), Block>;
    type Rect = (i32, i32, i32, i32);

    /// A block of flats or houses in Bucharest on x 12..=51, z 20..=32, its street to the north,
    /// its look the example kit's for `look` (place, age and use as numbers).
    pub(in super::super) fn world(
        id: u64,
        look: &str,
        tags: &[(&str, &str)],
        road: Rect,
        neighbour: Option<Rect>,
    ) -> World {
        piece(id, look, tags, road, neighbour, 51, 0..70)
    }

    /// The same as far as the job of `view` sees it, on a wall up to `x1`.
    fn piece(
        id: u64,
        look: &str,
        tags: &[(&str, &str)],
        road: Rect,
        neighbour: Option<Rect>,
        x1: i32,
        view: std::ops::Range<i32>,
    ) -> World {
        let xz = XZBBox::rect_from_min_max(view.start, 0, view.end - 1, 59).unwrap();
        let (x0, z0, z1) = (12, 20, 32);
        let style = style::style_at(44.43, 26.10).unwrap();
        let tag = format!("{style} {look}");
        let mut tags = tags.to_vec();
        tags.push((TAG, &tag));
        let mut footprints = bitmap_with_rect(&xz, x0, z0, x1, z1);
        if let Some((a, b, c, d)) = neighbour {
            for x in a..=c {
                for z in b..=d {
                    footprints.set(x, z);
                }
            }
        }
        let way = rect_way(id, x0, z0, x1, z1, &tags);
        let mut editor = test_editor_at(&xz, LLBBox::new(44.43, 26.10, 44.44, 26.11).unwrap());
        // A tree in the way of the top storey, at the far end of the long wall.
        for x in 190..=200 {
            editor.set_block_absolute(OAK_LOG, x, 18, 18, None, None);
        }
        let cache = FloodFillCache::new();
        let passages = CoordinateBitmap::new_empty();
        let groups: FnvHashMap<u64, Vec<u64>> = FnvHashMap::default();
        let ctx = BuildingContext {
            flood_fill_cache: &cache,
            building_passages: &passages,
            rail_passages: crate::element_processing::railways::RailPassages::none(),
            road_mask: &bitmap_with_rect(&xz, road.0, road.1, road.2, road.3),
            building_footprints: &footprints,
            group_members: &groups,
            relation_part_groups: &Default::default(),
            neighbour_heights: no_neighbour_heights(),
            party_tops: no_party_tops(),
            inset_plan: no_inset_plan(),
            interior_uses:
                crate::element_processing::subprocessor::interior::InteriorUseIndex::empty(),
            row_runs: crate::element_processing::buildings::no_row_runs(),
            streets: None,
            eras: None,
            bridge_decks: None,
        };
        let args = Args::parse_from([
            "arnis",
            "--bbox",
            "1,2,3,4",
            "--mode",
            "geo-only",
            "--ground-level",
            "0",
        ]);
        generate_buildings(&mut editor, &way, &args, None, None, &ctx, way.id);
        let mut out = HashMap::new();
        for x in view {
            for z in 0..60 {
                for y in -2..90 {
                    if let Some(b) = editor.get_block_absolute(x, y, z).filter(|&b| b != AIR) {
                        out.insert((x, y, z), b);
                    }
                }
            }
        }
        out
    }

    const FLATS: &[(&str, &str)] = &[("building", "apartments"), ("building:levels", "6")];
    /// An estate block of flats of 1945-1990.
    const ESTATE: &str = "2 2 1";

    fn panes(world: &World) -> usize {
        world
            .iter()
            .filter(|&(&(_, _, z), b)| z == 18 && b.name().ends_with("_pane"))
            .count()
    }

    #[test]
    fn a_block_of_flats_has_one_front_and_few_that_differ() {
        let (mut glazed, mut all, mut same) = (0, 0, 0);
        for id in 1..13 {
            let w = world(id, ESTATE, FLATS, (0, 8, 69, 13), None);
            glazed += usize::from(panes(&w) > 0);
            // Straight up: a column has something on every storey or on none, the top one aside.
            let edge = |x: i32, y: i32| w.contains_key(&(x, y, 18));
            for x in 13..=50 {
                let storeys = (5..17).step_by(3).filter(|&y| edge(x, y)).count();
                assert!(storeys == 0 || storeys >= 3, "way {id}: {storeys} at {x}");
            }
            let blind = |&(x, y, z): &(i32, i32, i32)| y > 4 && (22..=30).contains(&z) && x == 10;
            assert!(
                !w.keys().any(blind),
                "way {id}: balconies on the narrow end"
            );
            // Each column of the front looks the same on nearly every storey.
            for x in 13..=50 {
                let mut looks: HashMap<Vec<&str>, usize> = HashMap::new();
                for y in (5..17).step_by(3).filter(|&y| edge(x, y)) {
                    let part = |y| w.get(&(x, y, 18)).map_or("", |b| b.name());
                    *looks.entry((y..y + 3).map(part).collect()).or_default() += 1;
                }
                all += looks.values().sum::<usize>();
                same += looks.values().max().unwrap_or(&0);
            }
        }
        assert!(glazed >= 9, "{glazed} of 12 blocks with closed balconies");
        assert!(same * 5 >= all * 4, "a patchwork, {same} of {all} alike");
    }

    #[test]
    fn nothing_hangs_low_over_a_road_or_near_a_neighbour() {
        for id in 1..13 {
            // The road runs along the wall.
            let w = world(id, ESTATE, FLATS, (0, 14, 69, 19), None);
            let low = w.keys().filter(|&&(_, y, z)| z < 19 && (1..5).contains(&y));
            assert_eq!(low.count(), 0, "way {id}");
            // A neighbour stands three blocks off the front's west half.
            let w = world(id, ESTATE, FLATS, (0, 6, 69, 10), Some((5, 12, 30, 17)));
            let near = w.keys().filter(|&&(x, y, z)| x <= 30 && z < 19 && y > 4);
            assert_eq!(near.count(), 0, "way {id}");
        }
    }

    #[test]
    fn a_label_and_a_missing_look_keep_the_building_as_it_was() {
        let mut bare = FLATS.to_vec();
        bare.push((crate::building_values::BALCONIES, "none"));
        for id in 1..7 {
            assert_eq!(panes(&world(id, ESTATE, &bare, (0, 8, 69, 13), None)), 0);
        }
    }

    #[test]
    fn a_paris_front_has_balconies_on_the_second_and_the_fifth_floor() {
        assert_eq!(second_and_top(&[5, 9, 13, 17, 21]), [9, 21]);
        assert_eq!(second_and_top(&[5, 9, 13, 17]), [9, 17]);
        assert_eq!(second_and_top(&[5, 9, 13]), [9]);
        assert_eq!(second_and_top(&[5]), [5]);
    }

    #[test]
    fn a_long_wall_is_the_same_on_both_sides_of_a_seam() {
        let road = (0, 8, 229, 13);
        let mut front = 0;
        for id in 1..9 {
            let whole = piece(id, ESTATE, FLATS, road, None, 211, 0..230);
            // A job sees 64 blocks past the seam.
            for (view, own) in [(0..128, 0..64), (100..230, 164..230)] {
                let cut = piece(id, ESTATE, FLATS, road, None, 211, view);
                let part = |w: &World| -> BTreeMap<(i32, i32, i32), Block> {
                    w.iter()
                        .filter(|(c, _)| own.contains(&c.0) && c.2 < 20)
                        .map(|(&c, &b)| (c, b))
                        .collect()
                };
                front += part(&cut).keys().filter(|c| c.2 == 18).count();
                assert!(part(&whole) == part(&cut), "way {id}, {own:?}");
            }
        }
        assert!(front > 1000, "{front}");
    }
}
