//! The land behind and beside a house: its ground in straight bands from the house to the back
//! border, trees, shrubs and a shed (`yard.back` and what goes with it).

use super::*;
use crate::element_processing::tree::Tree;
use crate::ground_generation::ground_noise;
use crate::nature_region::trees;

/// Ground one crown of a garden covers, in square metres.
const CROWN_M2: f64 = 26.0;
/// The tallest tree of a garden, in metres: a wider crown would cover the house next door and the
/// street.
const GARDEN_TREE_M: f64 = 9.0;

/// Degrees of latitude the tropics reach, and from where gardens have birches.
const TROPIC: f64 = 23.5;
const BIRCHES: f64 = 40.0;

/// Kinds of ground from the house outwards.
const ORDER: [&str; 8] = [
    "paved",
    "gravel",
    "swept_earth",
    "flowers",
    "lawn",
    "vegetables",
    "trees",
    "meadow",
];

/// The usual shares where a kit gives none.
fn usual_back(place: Place) -> &'static [(&'static str, u8)] {
    match place {
        Place::OldTown => &[("paved", 50), ("flowers", 10), ("lawn", 15), ("trees", 25)],
        Place::InnerCity => &[("paved", 35), ("flowers", 10), ("lawn", 30), ("trees", 25)],
        Place::Village => &[
            ("swept_earth", 18),
            ("vegetables", 40),
            ("trees", 27),
            ("meadow", 15),
        ],
        Place::Informal => &[("swept_earth", 90), ("vegetables", 10)],
        Place::Business | Place::Industrial => &[("gravel", 60), ("meadow", 40)],
        Place::Suburb | Place::Estate => {
            &[("paved", 10), ("flowers", 10), ("lawn", 60), ("trees", 20)]
        }
    }
}

/// Trees on 200 m² besides those of an orchard band.
fn usual_trees(place: Place) -> (i32, i32) {
    match place {
        Place::OldTown | Place::InnerCity | Place::Informal => (0, 2),
        Place::Business | Place::Industrial => (0, 1),
        Place::Village | Place::Suburb | Place::Estate => (1, 3),
    }
}

/// How one house has its garden.
pub(super) struct Garden {
    /// Where each band ends, in blocks behind the house, and its ground.
    bands: Vec<(f64, &'static str)>,
    beside: &'static str,
    /// Depth of the paved place at the back wall.
    terrace: f64,
    /// Where across the plot a path leads back.
    walk: Option<f64>,
    /// How far behind the house a fence parts the working yard from the beds, with a gate at
    /// the path.
    cross: Option<f64>,
    beds: Beds,
    trees: f64,
    /// Share of the paved cells along walls and borders with a potted plant, in percent.
    pots: u64,
    shed: Option<(i32, i32)>,
    look: Regional,
    scale: f64,
}

impl Garden {
    pub fn of(
        look: &Regional,
        climate: Climate,
        plot: &Plot,
        id: u64,
        scale: f64,
        m2: f64,
    ) -> Self {
        let mut rng = element_rng(id ^ 0x7A2D_0000_0000_0021);
        let deep = (0..plot.g.len())
            .filter(|&i| plot.yard[i])
            .map(|i| plot.behind(i))
            .fold(1.0, f64::max);
        let words = match look.words(Field::YardBack) {
            [] => usual_back(look.place),
            words => words,
        };
        let mut own: Vec<(&'static str, u8)> = Vec::new();
        for w in words {
            let word = by_wealth(look, m2, w.0);
            match own.iter_mut().find(|o| o.0 == word) {
                Some(o) => o.1 = o.1.saturating_add(w.1),
                None => own.push((word, w.1)),
            }
        }
        let words = own;
        let total: f64 = words.iter().map(|w| f64::from(w.1)).sum();
        let hard = |w: &str| matches!(w, "paved" | "gravel" | "swept_earth");
        // Every house weighs them its own way; what is rare is there in full or not at all.
        let mut bands: Vec<(f64, &'static str)> = Vec::new();
        for kind in ORDER {
            let given = words.iter().find(|w| w.0 == kind);
            let share = given.map_or(0.0, |w| f64::from(w.1) / total);
            let own = share * rng.random_range(0.6..1.4);
            let there = rng.random_range(0.0..0.15) < share;
            if there {
                bands.push((own.max(0.12), kind));
            }
        }
        // In a short garden there is room for one or two.
        let most = (deep / 5.0).ceil() as usize;
        while bands.len() > most.max(1) {
            let least = (0..bands.len()).min_by(|&a, &b| bands[a].0.total_cmp(&bands[b].0));
            bands.remove(least.unwrap_or(0));
        }
        let sum: f64 = bands.iter().map(|b| b.0).sum();
        let mut end = 0.0;
        for b in &mut bands {
            // A yard is as deep as its work needs, however long the plot.
            let cap = if hard(b.1) { 9.0 * scale } else { f64::MAX };
            end += (b.0 / sum * deep).min(cap);
            b.0 = end;
        }
        // Never paved to the back of a deep plot.
        if bands
            .last()
            .is_some_and(|b| b.1 == "paved" && b.0 + 1.0 < deep)
        {
            let earth = words.iter().any(|w| w.0 == "swept_earth");
            bands.push((deep, if earth { "swept_earth" } else { "lawn" }));
        }
        if let Some(last) = bands.last_mut() {
            last.0 = f64::MAX;
        }
        // The land beside the house is worked harder than the garden behind, but paved no oftener.
        let mut draw = rng.random_range(0.0..1.0);
        let beside = words
            .iter()
            .filter(|w| hard(w.0))
            .find(|w| {
                let often = if w.0 == "paved" { 1.0 } else { 2.0 };
                draw -= often * f64::from(w.1) / total;
                draw < 0.0
            })
            .map_or("lawn", |w| w.0);
        let terrace = look.share(Field::YardTerrace).unwrap_or(0.3);
        let terrace = if deep >= 7.0 && rng.random_bool(terrace) {
            f64::from(rng.random_range(2..=4))
        } else {
            0.0
        };
        let (lo, hi) = look
            .range(Field::YardTrees)
            .unwrap_or(usual_trees(look.place));
        // Where people keep animals the beds are fenced off.
        let parted = match look.place {
            Place::Village => 0.7,
            Place::Suburb if words.iter().any(|w| w.0 == "vegetables") => 0.25,
            _ => 0.0,
        };
        let cross = bands
            .iter()
            .zip(bands.iter().skip(1))
            .find(|(a, b)| hard(a.1) && !hard(b.1))
            .map(|(a, _)| a.0)
            .filter(|&at| at >= 4.0 && deep - at >= 8.0 && rng.random_bool(parted));
        let walk = (cross.is_some() || deep >= 13.0 && rng.random_bool(0.6)).then(|| {
            let (a, b) = plot.frame.u;
            a + (b - a) * rng.random_range(0.15..0.85)
        });
        let trees = f64::from(lo) + f64::from(hi - lo) * rng.random_range(0.0..1.0);
        let shed = look.share(Field::YardShed).unwrap_or(0.4);
        let (small, large) = look.range(Field::YardShedSize).unwrap_or((3, 5));
        let shed = (deep >= 9.0 && rng.random_bool(shed)).then(|| {
            let mut side = |most: i32| {
                let hi = large.min(most).max(3);
                rng.random_range(small.clamp(3, hi)..=hi)
            };
            let (a, b) = (side(7), side(5));
            (a.max(b), a.min(b))
        });
        Self {
            bands,
            beside,
            terrace,
            walk,
            cross,
            beds: Beds::of(look, climate, id),
            trees,
            pots: pot_share(look),
            shed,
            look: look.reseeded(id ^ 0x7A2D_0000_0000_0022),
            scale,
        }
    }

    /// The ground of a cell of the yard that does not lie before the house.
    fn ground(&self, plot: &Plot, i: usize) -> &'static str {
        let back = plot.behind(i);
        let across = plot.frame.across(plot.g.cell(i));
        let (a, b) = plot.frame.u;
        if back <= 0.0 {
            return self.beside;
        }
        if back <= self.terrace && (a..=b).contains(&across) {
            return "paved";
        }
        let band = self.bands.iter().find(|b| back <= b.0);
        band.map_or("lawn", |b| b.1)
    }

    /// Whether a cell carries the fence between the working yard and the beds.
    fn on_cross(&self, plot: &Plot, i: usize) -> bool {
        // As thick as keeps a slanting line joined side to side.
        let thick = plot.frame.out.0.abs() + plot.frame.out.1.abs();
        self.cross
            .is_some_and(|at| (0.0..thick).contains(&(plot.behind(i) - at)))
    }

    fn on_walk(&self, plot: &Plot, i: usize) -> bool {
        self.walk.is_some_and(|w| {
            let deep = self.bands.len() >= 2;
            deep && plot.behind(i) > 0.0 && (plot.frame.across(plot.g.cell(i)) - w).abs() <= 0.6
        })
    }

    /// Lays the ground of everything not before the house.
    pub fn lay(
        &self,
        editor: &mut WorldEditor,
        site: &Site,
        plot: &Plot,
        paving: Block,
        dry: bool,
    ) {
        let walk = if paving == DIRT_PATH || self.look.place == Place::Village {
            DIRT_PATH
        } else {
            paving
        };
        for i in 0..plot.g.len() {
            if !plot.yard[i] || plot.in_front(i) {
                continue;
            }
            let (x, z) = plot.g.cell(i);
            if site.passages.contains(x, z) {
                continue;
            }
            let word = self.ground(plot, i);
            let top = match word {
                "vegetables" if !self.on_walk(plot, i) => {
                    let (across, deep) = bed_cell(plot, i);
                    self.beds.ground(across, deep)
                }
                "paved" => paving,
                "gravel" => GRAVEL,
                "swept_earth" => swept(x, z),
                _ if self.on_walk(plot, i) => walk,
                "meadow" | "trees" if dry => COARSE_DIRT,
                _ => GRASS_BLOCK,
            };
            editor.set_block(top, x, 0, z, None, None);
        }
    }

    /// Sets the shed, then trees, shrubs and what grows on the ground.
    pub fn plant(
        &self,
        editor: &mut WorldEditor,
        site: &Site,
        plot: &Plot,
        roll: u64,
        used: &mut FnvHashSet<(i32, i32)>,
    ) {
        let g = plot.g;
        let salt = roll as i32;
        let hash = |(x, z): (i32, i32)| coord_hash(x ^ salt, z);
        let back: Vec<usize> = (0..g.len())
            .filter(|&i| plot.yard[i] && !plot.in_front(i))
            .collect();
        // Where the map of crowns reaches, trees stand where it saw one, and as many.
        let seen = |i: &usize| {
            let (x, z) = g.cell(*i);
            editor.canopy_top_m(x, z, 0)
        };
        let crowns: Option<FnvHashSet<usize>> = back.iter().any(|i| seen(i).is_some()).then(|| {
            let covered = back.iter().filter(|i| seen(i).flatten().is_some());
            covered.copied().collect()
        });
        // One tree after another in an order of no pattern, each clear of the last.
        // One to three stand by the house, most others line the borders.
        let mut by_house = 1 + (roll >> 40) % 3;
        let near_house = |i: usize| plot.house[i] <= sq(8.0);
        let mut order: Vec<(u8, u64, usize)> = back
            .iter()
            .map(|&i| (i, hash(g.cell(i))))
            .map(|(i, h)| {
                let lined = h % 10 >= 7 || near_side(plot, g.cell(i), 2);
                let rank = match (&crowns, lined) {
                    _ if near_house(i) => 0,
                    (Some(seen), _) if seen.contains(&i) => 1,
                    (None, true) => 1,
                    (Some(_), false) => 3,
                    _ => 2,
                };
                (rank, h, i)
            })
            .collect();
        order.sort_unstable();
        // Beds are kept in the sun: they count for little.
        let room: f64 = back
            .iter()
            .map(|&i| match self.ground(plot, i) {
                "vegetables" | "trees" | "paved" => 0.15,
                _ => 1.0,
            })
            .sum();
        let area = self.scale * self.scale;
        // That map misses small fruit trees: never fewer than people plant there.
        let usual = (self.trees * room / (200.0 * area)).round();
        let mut left = crowns.as_ref().map_or(usual, |seen| {
            (seen.len() as f64 / (CROWN_M2 * area))
                .round()
                .max(1.0)
                .max(usual)
        });
        // A yard all paved still has a tree in a hole in the paving, where its kit gives it one.
        let hard = |i: &&usize| self.ground(plot, **i) == "paved";
        let court = self.trees >= 0.5 && back.iter().filter(hard).count() * 5 > back.len() * 4;
        let mut stand: Vec<(i32, i32)> = Vec::new();
        for (rank, _, i) in order {
            if rank == 0 && by_house == 0 {
                continue;
            }
            let c = g.cell(i);
            let word = self.ground(plot, i);
            let orchard = word == "trees";
            let by_border = near_side(plot, c, 2);
            let in_court = court && stand.is_empty();
            if used.contains(&c)
                || (word == "paved" && !in_court)
                || (word == "vegetables" && !by_border && (crowns.is_none() || rank > 1))
                || (!orchard && rank > 0 && left < 1.0 && !in_court)
                || self.on_walk(plot, i)
                || editor.in_door_way(c.0, c.1)
            {
                continue;
            }
            let kind = self.look.reseeded(hash(c)).word(Field::YardTreeKind);
            // Orchards stand in rows square to the house.
            let (across, deep) = bed_cell(plot, i);
            let on_row = across.rem_euclid(5) == 2 && deep.rem_euclid(6) == 3;
            // Small fruit trees are missing from that map, but bare land has fewer.
            let sparse = rank > 1 && crowns.is_some() && hash(c) >> 9 & 1 == 0;
            if orchard && rank > 0 && (!on_row || sparse) {
                continue;
            }
            let gap = if orchard { 4 } else { 6 };
            let apart = |s: &(i32, i32)| (s.0 - c.0).abs().max((s.1 - c.1).abs()) >= gap;
            // Its crown hangs at the height of a head, on a stair of a foot.
            let mut round = (-2..=2).flat_map(|a| (-2..=2).map(move |b| (c.0 + a, c.1 + b)));
            if round.any(|(x, z)| editor.in_door_way(x, z)) {
                continue;
            }
            if !stand.iter().all(apart) || !clear_of_walls(site, c, 3) || !clear_of_ways(plot, c, 2)
            {
                continue;
            }
            if rank == 0 {
                by_house -= 1;
            }
            if !orchard {
                left -= 1.0;
            }
            let tall = editor.canopy_top_m(c.0, c.1, 2).flatten().unwrap_or(0);
            if tall >= 7 && clear_of_walls(site, c, 4) && clear_of_ways(plot, c, 4) {
                let at = (c.0, 1, c.1);
                let tree = trees::of_height(editor, c.0, c.1, f64::from(tall).min(GARDEN_TREE_M));
                Tree::create_planted(editor, at, &tree, Some(site.footprints), None);
            } else {
                grow_tree(editor, c, kind);
            }
            if word == "paved" {
                editor.set_block(COARSE_DIRT, c.0, 0, c.1, None, Some(&[]));
            }
            stand.push(c);
            used.insert(c);
        }
        for i in back {
            let c @ (x, z) = g.cell(i);
            if used.contains(&c) || self.on_walk(plot, i) || editor.in_door_way(x, z) {
                continue;
            }
            let word = self.ground(plot, i);
            let roll_here = hash((x + 7919, z)) % 100;
            let at_border = SIDES.iter().any(|d| {
                let n = g.at((x + d.0, z + d.1));
                n.is_some_and(|n| plot.line[n] == Line::Side)
            });
            // A passage beside the house stays wide enough to walk past its grilles.
            let off_walls = || clear_of_walls(site, c, 3);
            // Low, so that no window is behind it. Some walls stand a block outside their house.
            let own = |d: i32, (a, b): (i32, i32)| site.own_cells.contains(&(x + a * d, z + b * d));
            let at_wall = SIDES
                .iter()
                .any(|&d| own(1, d) || (own(2, d) && editor.block_at(x + d.0, 1, z + d.1)));
            let soil = |editor: &WorldEditor| {
                editor.check_for_block(x, 0, z, Some(&[GRASS_BLOCK, COARSE_DIRT, DIRT, PODZOL]))
            };
            match word {
                // Where all is paved, what is green stands in pots along the walls.
                "paved" | "gravel" => {
                    if (at_wall || at_border) && roll_here < self.pots {
                        editor.set_block(pot(hash(c) >> 9), x, 1, z, None, None);
                    }
                }
                _ if at_wall && word != "vegetables" => match roll_here {
                    0..=21 if soil(editor) => place_low_flower(editor, x, z),
                    22..=39 if !near_side(plot, c, 2) => bush(editor, c, hash(c) >> 8, 1),
                    _ => {}
                },
                "swept_earth" => {}
                _ if at_border && roll_here < 30 && word == "vegetables" && off_walls() => {
                    shrub(editor, c, hash(c) >> 8);
                }
                "vegetables" => {
                    let (across, deep) = bed_cell(plot, i);
                    self.beds.sow(editor, c, across, deep);
                }
                _ if at_border && roll_here < 38 && off_walls() => {
                    shrub(editor, c, hash(c) >> 8);
                }
                "flowers" if roll_here < 50 && clear_of_walls(site, c, 2) => {
                    place_bed_flower(editor, x, z)
                }
                "flowers" if roll_here < 50 => place_low_flower(editor, x, z),
                "flowers" if roll_here < 60 => shrub(editor, c, hash(c) >> 8),
                "meadow" if roll_here < 34 => editor.set_block(GRASS, x, 1, z, None, None),
                "trees" if roll_here < 16 => editor.set_block(GRASS, x, 1, z, None, None),
                "lawn" | "trees" | "meadow" if roll_here == 50 => {
                    shrub(editor, c, hash(c) >> 8);
                }
                "lawn" if roll_here < 5 => editor.set_block(GRASS, x, 1, z, None, None),
                _ => {}
            }
        }
    }

    /// Fences the beds off from the working yard, a gap at the path.
    pub fn part(&self, editor: &mut WorldEditor, plot: &Plot, fence: Option<Fence>) {
        let cells: Vec<(i32, i32)> = (0..plot.g.len())
            .filter(|&i| plot.yard[i] && !plot.in_front(i))
            .filter(|&i| self.on_cross(plot, i) && !self.on_walk(plot, i))
            .map(|i| plot.g.cell(i))
            .filter(|c| !plot.ways.contains(c) && !editor.is_barrier(c.0, c.1))
            .collect();
        // A wall round the plot does not part a garden.
        let block = fence.map(|f| f.field[0]);
        let block = block.filter(|b| b.name().ends_with("_fence"));
        let block = block.unwrap_or(SPRUCE_FENCE);
        for &(x, z) in &cells {
            let y = editor.get_absolute_y(x, 1, z);
            editor.set_block_absolute(block, x, y, z, None, None);
            editor.register_barrier(x, z);
        }
        for &(x, z) in &cells {
            let y = editor.get_absolute_y(x, 1, z);
            knit(editor, x, y, z);
            for (dx, dz) in SIDES {
                knit(editor, x + dx, y, z + dz);
            }
        }
    }

    /// A small shed in the corner farthest from the street, unless the map has one.
    pub fn put_up_shed(
        &self,
        editor: &mut WorldEditor,
        plot: &Plot,
        map: &YardLand,
        used: &mut FnvHashSet<(i32, i32)>,
    ) {
        let Some(size) = self.shed else { return };
        let mapped = (0..plot.g.len()).any(|i| {
            let (x, z) = plot.g.cell(i);
            plot.whose[i] == plot.me && map.sheds.contains(x, z)
        });
        if mapped {
            return;
        }
        let Some(spot) = plot.room_for(editor, size, false, true, used) else {
            return;
        };
        used.extend(spot.cells());
        let (l, d) = size;
        let roll = coord_hash(spot.at.0, spot.at.1);
        let pick = |of: &[Block], n: u32| of[(roll >> n) as usize % of.len()];
        let wall = self
            .look
            .block(Field::YardShedWall)
            .filter(|b| whole_block(*b))
            .unwrap_or_else(|| pick(&[SPRUCE_PLANKS, OAK_PLANKS, DARK_OAK_PLANKS, BRICK], 4));
        let (stairs, slab) = if self.look.place == Place::Informal {
            (STONE_BRICK_STAIRS, STONE_BRICK_SLAB)
        } else {
            [
                (DARK_OAK_STAIRS, DARK_OAK_SLAB),
                (SPRUCE_STAIRS, SPRUCE_SLAB),
                (BRICK_STAIRS, BRICK_SLAB),
            ][(roll >> 9) as usize % 3]
        };
        let house = |v: i32| {
            let c = spot.cell(l / 2, v);
            plot.g.at(c).map_or(FAR, |i| plot.house[i])
        };
        // The door looks to the house.
        let door_side = if house(0) <= house(d - 1) { 0 } else { d - 1 };
        let base = editor.get_absolute_y(spot.at.0, 0, spot.at.1);
        // Out of the shed on the side of row 0.
        let out = if spot.turned { (-1, 0) } else { (0, -1) };
        for v in 0..d {
            // The roof rises from both long sides.
            let rise = v.min(d - 1 - v);
            for u in 0..l {
                let (x, z) = spot.cell(u, v);
                let rim = u == 0 || u == l - 1 || v == 0 || v == d - 1;
                let gable = u == 0 || u == l - 1;
                editor.set_block_absolute(COARSE_DIRT, x, base, z, Some(&[GRASS_BLOCK]), None);
                let top = if gable { 2 + rise } else { 2 };
                for y in (1..=top).filter(|_| rim) {
                    editor.set_block_absolute(wall, x, base + y, z, None, None);
                }
                let y = base + 3 + rise;
                if d % 2 == 1 && v == d / 2 {
                    editor.set_block_absolute(slab, x, y, z, None, None);
                } else {
                    let up = if v < d - 1 - v { (-out.0, -out.1) } else { out };
                    let facing = stair_facing(facing_for_normal(up.0, up.1));
                    let stair = create_stair_with_properties(stairs, facing, StairShape::Straight);
                    editor.set_block_with_properties_absolute(stair, x, y, z, None, None);
                }
            }
        }
        let (x, z) = spot.cell(l / 2, door_side);
        let way = if door_side == 0 {
            out
        } else {
            (-out.0, -out.1)
        };
        let facing = facing_for_normal(-way.0, -way.1);
        for (dy, half) in [(1, "lower"), (2, "upper")] {
            let props = [("half", half), ("facing", facing), ("hinge", "left")];
            let leaf = cached_prop_block(SPRUCE_DOOR_LOWER, &props);
            editor.set_block_with_properties_absolute(leaf, x, base + dy, z, Some(&[wall]), None);
        }
        (1..=2).for_each(|k| {
            used.insert((x + way.0 * k, z + way.1 * k));
        });
    }
}

/// Where a cell lies in the beds: along the house and away from it.
fn bed_cell(plot: &Plot, i: usize) -> (i32, i32) {
    let across = plot.frame.across(plot.g.cell(i));
    (across.floor() as i32, plot.behind(i).floor() as i32)
}

/// Whether no way to a door runs within `r` blocks of a cell.
fn clear_of_ways(plot: &Plot, c: (i32, i32), r: i32) -> bool {
    plot.ways
        .iter()
        .all(|w| (w.0 - c.0).abs().max((w.1 - c.1).abs()) > r)
}

/// Whether a border with a neighbour runs within `r` blocks of a cell.
fn near_side(plot: &Plot, (x, z): (i32, i32), r: i32) -> bool {
    (-r..=r).any(|dx| {
        (-r..=r).any(|dz| {
            let n = plot.g.at((x + dx, z + dz));
            n.is_some_and(|n| plot.line[n] == Line::Side)
        })
    })
}

/// Earth swept bare, trodden hard in places.
pub(in super::super) fn swept(x: i32, z: i32) -> Block {
    if ground_noise(x, z, 7, 0x5E47) < 0.3 {
        DIRT_PATH
    } else {
        COARSE_DIRT
    }
}

/// Whether nothing built or driven on lies within `r` blocks.
pub(super) fn clear_of_walls(site: &Site, (x, z): (i32, i32), r: i32) -> bool {
    let own = |d: i32| (-r..=r).any(|t| site.own_cells.contains(&(x + d, z + t)));
    !site.footprints.any_in(x - r, z - r, x + r, z + r)
        && !site.road_mask.any_in(x - r, z - r, x + r, z + r)
        && !(-r..=r).any(own)
}

fn shrub(editor: &mut WorldEditor, c: (i32, i32), roll: u64) {
    bush(editor, c, roll, 1 + i32::from(roll % 7 < 2));
}

pub(in super::super) fn bush(editor: &mut WorldEditor, (x, z): (i32, i32), roll: u64, high: i32) {
    let leaves = [
        OAK_LEAVES,
        AZALEA_LEAVES,
        OAK_LEAVES,
        FLOWERING_AZALEA_LEAVES,
        SPRUCE_LEAVES,
    ][(roll % 5) as usize];
    for y in 1..=high {
        editor.set_block(leaves, x, y, z, None, None);
    }
}

/// A tree of the size a garden has, seldom over 7 blocks high and 5 or 6 wide.
pub(super) fn grow_tree(editor: &mut WorldEditor, (x, z): (i32, i32), kind: Option<&str>) {
    let h = coord_hash(x, z);
    let small = |n: u32| (h >> n) as f64 % 5.0;
    let climate = editor
        .local_climate(x, z)
        .unwrap_or_else(|| editor.climate());
    let warm = sandy(climate);
    // By latitude too: a highland like Nairobi's has a temperate climate and no birches.
    let lat = editor.geo_at(x, z).0.abs();
    let hot = !warm && (lat < TROPIC || climate == Climate::TropicalSavanna);
    let (trunk, radius, log, leaves, accent) = match kind {
        Some("conifer" | "cypress") => return grow_cone(editor, (x, z), kind == Some("cypress")),
        Some("broadleaf") => {
            let (log, leaves) = match h % 5 {
                0 if hot => (ACACIA_LOG, ACACIA_LEAVES),   // acacia
                1 if hot => (DARK_OAK_LOG, CHERRY_LEAVES), // jacaranda in flower
                _ if hot => (JUNGLE_LOG, MANGROVE_LEAVES), // mango, avocado
                0 if lat > BIRCHES => (BIRCH_LOG, BIRCH_LEAVES),
                _ => (OAK_LOG, OAK_LEAVES),
            };
            (
                3 + small(8) as i32 % 2,
                2.1 + small(16) * 0.2,
                log,
                leaves,
                None,
            )
        }
        Some("palm" | "tropical") => {
            let accent = Some(AZALEA_LEAVES);
            (4, 1.9 + small(16) * 0.2, JUNGLE_LOG, JUNGLE_LEAVES, accent)
        }
        Some("olive" | "acacia") => (2, 1.8 + small(16) * 0.2, ACACIA_LOG, ACACIA_LEAVES, None),
        Some("citrus") => (2, 1.6, OAK_LOG, AZALEA_LEAVES, None),
        _ => {
            let (log, leaves, accent) = match editor.climate() {
                _ if hot => (JUNGLE_LOG, JUNGLE_LEAVES, Some(AZALEA_LEAVES)),
                _ if warm => (OAK_LOG, AZALEA_LEAVES, None),
                Climate::Boreal | Climate::Tundra => (BIRCH_LOG, BIRCH_LEAVES, None),
                _ => match h % 9 {
                    // In blossom, one in eighty.
                    0 if (h / 9).is_multiple_of(9) => (CHERRY_LOG, CHERRY_LEAVES, None),
                    1..=3 => (OAK_LOG, OAK_LEAVES, Some(FLOWERING_AZALEA_LEAVES)),
                    _ => (OAK_LOG, OAK_LEAVES, None),
                },
            };
            let trunk = 2 + ((h >> 8) % 2) as i32;
            (trunk, 1.6 + small(16) * 0.2, log, leaves, accent)
        }
    };
    let tree = Fruit {
        trunk,
        radius,
        log,
        leaves,
        accent,
    };
    for dx in -4..=4 {
        for dz in -4..=4 {
            tree.grow(editor, (x, z), x + dx, z + dz);
        }
    }
}

/// A young fir, or a slim cypress.
fn grow_cone(editor: &mut WorldEditor, (x, z): (i32, i32), slim: bool) {
    if editor.in_drawn(x, z) {
        return;
    }
    let high = 5 + (coord_hash(x, z) % 4) as i32;
    let base = editor.get_absolute_y(x, 0, z);
    let wide = if slim { 1.0 } else { 2.2 };
    for y in 1..=high + 1 {
        // At least a ring round the log up to its end, then two single leaves above it.
        let r = if y < high {
            (wide * f64::from(high - y + 1) / f64::from(high)).max(1.0)
        } else {
            0.0
        };
        for dx in -2..=2 {
            for dz in -2..=2 {
                let block = match (dx, dz) {
                    (0, 0) if y < high => SPRUCE_LOG,
                    _ if y > 1 && f64::from(dx * dx + dz * dz).sqrt() <= r => SPRUCE_LEAVES,
                    _ => continue,
                };
                editor.set_block_absolute(block, x + dx, base + y, z + dz, None, None);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coordinate_system::cartesian::XZBBox;
    use crate::coordinate_system::geographic::LLBBox;
    use crate::element_processing::building_test_support::test_editor_at;

    /// No bare pole: every log above the foot has leaves on its four sides, a leaf sits on
    /// top, and the crown stays within its reach.
    #[test]
    fn cones_are_leafy_all_the_way_up() {
        let bbox = XZBBox::rect_from_xz_lengths(200.0, 200.0).unwrap();
        let at = LLBBox::new(43.77, 11.25, 43.772, 11.252).unwrap();
        let mut editor = test_editor_at(&bbox, at);
        let leaf = Some(&[SPRUCE_LEAVES][..]);
        for (kind, reach) in [("cypress", 1), ("conifer", 2)] {
            for i in 0..50 {
                let z0 = if reach == 1 { 10 } else { 100 };
                let (x, z) = (10 + i % 10 * 9, z0 + i / 10 * 9);
                grow_tree(&mut editor, (x, z), Some(kind));
                let logs = (1..12)
                    .take_while(|&y| editor.check_for_block(x, y, z, Some(&[SPRUCE_LOG])))
                    .count() as i32;
                assert!(logs >= 4, "{kind} at {x},{z}: {logs} logs");
                for y in 2..=logs {
                    for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                        assert!(
                            editor.check_for_block(x + dx, y, z + dz, leaf),
                            "{kind} of {logs}: log {y} is bare"
                        );
                    }
                }
                assert!(
                    editor.check_for_block(x, logs + 1, z, leaf),
                    "{kind}: no top"
                );
                for y in 1..12 {
                    for d in -4..=4i32 {
                        let out = d.abs() > reach;
                        assert!(!(out && editor.check_for_block(x + d, y, z, leaf)));
                        assert!(!(out && editor.check_for_block(x, y, z + d, leaf)));
                    }
                }
            }
        }
    }

    #[test]
    fn birches_stand_in_cool_gardens_only() {
        let bbox = XZBBox::rect_from_xz_lengths(200.0, 200.0).unwrap();
        for (what, (lat, lon), birch) in [
            ("Nairobi", (-1.28, 36.82), false),
            ("Los Angeles", (34.07, -118.32), false),
            ("Hamburg", (53.55, 9.99), true),
        ] {
            let at = LLBBox::new(lat, lon, lat + 0.002, lon + 0.002).unwrap();
            let mut editor = test_editor_at(&bbox, at);
            let spots: Vec<_> = (0..200)
                .map(|i| (10 + i % 20 * 9, 10 + i / 20 * 9))
                .collect();
            for kind in [Some("broadleaf"), Some("fruit")] {
                spots.iter().for_each(|&c| grow_tree(&mut editor, c, kind));
            }
            let found = spots
                .iter()
                .any(|&(x, z)| editor.check_for_block(x, 1, z, Some(&[BIRCH_LOG])));
            assert_eq!(found, birch, "{what}");
        }
    }
}
