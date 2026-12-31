//! Entrances: kind, door, steps and what is over the door (`entrance.*`).
//!
//! `lift` raises a house above level ground, `place` moves and doubles its doors, `doors` picks
//! leaf, hood and lamp, and `build` lays the way in: steps down to the ground, or a stair in the
//! wall where the pavement leaves no room, then porch, portal or hood.

use super::*;

pub(in super::super) mod front;
pub(in super::super) mod mains;

/// One step of a front stair, in metres: the kits count real steps.
const STEP_M: f64 = 0.17;
/// Most stairs before a door, a block each.
const MAX_STAIRS: i32 = 6;
/// Smallest house that stands above the ground, in square metres.
const MIN_LIFTED_M2: f64 = 40.0;
/// Widest reach of a veranda to each side of its door, in metres.
const VERANDA_REACH_M: i32 = 7;

type Cell = (i32, i32);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Kind {
    Flush,
    Hood,
    Recessed,
    Steps,
    Stoop,
    Raised,
    Porch,
    Veranda,
    SideYard,
    Portal,
}

fn kind(look: &Regional) -> Option<Kind> {
    #[cfg(test)]
    if let Some(kind) = tests::KIND.get() {
        return Some(kind);
    }
    let home = matches!(look.usage, Use::House | Use::Farm);
    Some(match look.word(Field::EntranceType)? {
        "hood" => Kind::Hood,
        "recessed" => Kind::Recessed,
        "steps" => Kind::Steps,
        "stoop" => Kind::Stoop,
        "raised_floor" => Kind::Raised,
        "porch" if home => Kind::Porch,
        "porch" => Kind::Hood,
        "veranda" if home => Kind::Veranda,
        "side_yard" if home => Kind::SideYard,
        // The gate of an open passage nobody mapped stands closed, a door in its leaf.
        "portal" | "passage" => Kind::Portal,
        // shortcut: arcades and doors onto an inner yard need another ground floor.
        _ => Kind::Flush,
    })
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Hood {
    /// Trapdoors, as the engine hangs them.
    Thin,
    /// A stone slab.
    Slab,
    /// A lean-to in the material of the roof.
    Tiled,
    /// The concrete roof of a stair section, on side walls or posts.
    Estate,
}

fn roll(config: &BuildingConfig, salt: u64) -> f64 {
    element_rng(config.style_seed ^ 0xE57A_0CE5_0000_0000 ^ salt).random_range(0.0..1.0)
}

/// Whether the doors take the kit's kind of entrance: shop fronts and lobbies have their own,
/// and `build` never comes to a building that is unfinished or out of use.
fn styled(config: &BuildingConfig) -> bool {
    config.condition == BuildingCondition::Normal
        && ordinary(config.category)
        && config.ground == GroundFloor::Plain
        && config.axis.is_none()
}

/// What hangs over the doors, the same for all of a building.
fn hood(config: &BuildingConfig, look: &Regional) -> Option<Hood> {
    if !styled(config) {
        return None;
    }
    match kind(look) {
        Some(Kind::Hood) => {}
        Some(Kind::Porch | Kind::Veranda | Kind::Recessed | Kind::Portal) => return None,
        _ if look.word(Field::EntranceOverDoor) == Some("canopy") => {}
        _ => return None,
    }
    let r = roll(config, 1);
    Some(match (look.place, look.usage) {
        (Place::Estate, _) | (_, Use::Flats) if config.building_height > 9 => {
            if r < 0.8 || look.place == Place::Estate {
                Hood::Estate
            } else {
                Hood::Slab
            }
        }
        (_, Use::House | Use::Farm) if r < 0.4 => Hood::Thin,
        (_, Use::House | Use::Farm) if r < 0.75 => Hood::Tiled,
        _ => Hood::Slab,
    })
}

/// How many blocks a home stands above level ground, the steps before its door among them.
pub(in super::super) fn lift(
    look: &Regional,
    editor: &WorldEditor,
    element: &ProcessedWay,
    ctx: &BuildingContext,
    floor: &[Cell],
    scale: f64,
) -> i32 {
    let tags = &element.tags;
    let kind = kind(look);
    let steps = look.count(Field::EntranceSteps).unwrap_or(match kind {
        Some(Kind::Stoop | Kind::Raised) => 4,
        Some(Kind::Steps) => 3,
        _ => 0,
    });
    let home = matches!(look.usage, Use::House | Use::Flats)
        && matches!(
            tags.get("building").map(String::as_str),
            Some(
                "yes"
                    | "house"
                    | "detached"
                    | "semidetached_house"
                    | "terrace"
                    | "bungalow"
                    | "villa"
                    | "apartments"
                    | "residential"
                    | "dormitory"
            )
        );
    // A shop, a portal and a door on the pavement's level have none. An old public building
    // with room before it stands a block up, whatever the kit says of homes.
    let stately = mains::stately(look, tags);
    let a_home = steps > 0
        && home
        && !matches!(kind, None | Some(Kind::Flush | Kind::Portal))
        && !["shop", "amenity", "office"]
            .iter()
            .any(|k| tags.contains_key(*k));
    if !(a_home || stately)
        || BuildingCondition::from_tags(tags) != BuildingCondition::Normal
        || (floor.len() as f64) < MIN_LIFTED_M2 * scale * scale
        || tags.contains_key("building:min_level")
        || element
            .nodes
            .iter()
            .any(|n| n.tags.get("wheelchair").is_some_and(|v| v == "yes"))
        || crate::models_3d::whole_footprint(tags).is_some()
        || crate::mapillary::facades::has_building(element.id)
    {
        return 0;
    }
    let ring: FnvHashSet<Cell> = building_inset::ring_cells(&element.nodes).collect();
    let inside: FnvHashSet<Cell> = floor.iter().copied().chain(ring.iter().copied()).collect();
    let near = |reach: i32, hit: &dyn Fn(i32, i32) -> bool| {
        ring.iter().any(|&(x, z)| {
            (-reach..=reach).any(|dx| (-reach..=reach).any(|dz| hit(x + dx, z + dz)))
        })
    };
    let n = &element.nodes[0];
    let level = editor.terrain_level(n.x, n.z);
    if level.is_none()
        // On a slope the drop before the door is the stair already.
        || near(2, &|x, z| editor.terrain_level(x, z) != level)
        || inside.iter().any(|&(x, z)| {
            ctx.building_passages.contains(x, z)
                || ctx.road_mask.contains(x, z)
                || editor.is_mapped_water(x, z)
        })
    {
        return 0;
    }
    let attached = near(1, &|x, z| {
        ctx.building_footprints.contains(x, z) && !inside.contains(&(x, z))
    });
    // Houses in a row were built together: one height for a stretch of 64 m.
    let seed = if attached {
        crate::regional_style::cell_seed((n.x >> 6, n.z >> 6))
    } else {
        element.id
    };
    if stately {
        // Room for the landing, the step and a free block of pavement.
        return i32::from(!near(3, &|x, z| ctx.road_mask.contains(x, z)));
    }
    let chance = f64::from(steps) * STEP_M * scale;
    match kind {
        Some(Kind::Stoop | Kind::Raised)
            if steps >= 4 && !near(2, &|x, z| ctx.road_mask.contains(x, z)) =>
        {
            2
        }
        Some(Kind::Stoop | Kind::Raised) => 1,
        _ => i32::from(
            element_rng(seed ^ 0x11F7_0000_0000_0001).random_range(0.0..1.0) < chance.min(1.0),
        ),
    }
}

/// The kit's porch: `Some(None)` for a house without, `None` where the kit is silent.
pub(in super::super) fn porch(
    look: Option<Regional>,
    inputs: &porches::PorchInputs,
) -> Option<Option<porches::Porch>> {
    use porches::PorchKind;
    let kind = match kind(&look?)? {
        Kind::Porch => PorchKind::Porch,
        Kind::Veranda => PorchKind::Veranda,
        _ => return Some(None),
    };
    Some(porches::fit(inputs, kind, 1.0))
}

/// Deck slab and posts of a porch, after the leaf of its door.
pub(in super::super) fn porch_timber(config: &BuildingConfig) -> Option<(Block, Block)> {
    let look = config.regional?;
    kind(&look)?;
    Some(timber(config, &look))
}

fn timber(config: &BuildingConfig, look: &Regional) -> (Block, Block) {
    let old = matches!(look.age, Age::Pre1900 | Age::To1945);
    match (style(config, look), roll(config, 2)) {
        (_, r) if r < 0.3 => (SPRUCE_SLAB, BIRCH_FENCE),
        (Some(DoorStyle::DarkOak), _) => (DARK_OAK_SLAB, DARK_OAK_FENCE),
        (Some(DoorStyle::Oak | DoorStyle::Birch), _) => (OAK_SLAB, OAK_FENCE),
        (_, r) if r > 0.75 && !old => (SMOOTH_STONE_SLAB, BIRCH_FENCE),
        _ => (SPRUCE_SLAB, SPRUCE_FENCE),
    }
}

/// Stands in for a painted steel door or gate, as iron does not open by hand; the same for
/// the doors and gates of a house.
pub(super) fn steel(config: &BuildingConfig, look: &Regional) -> DoorStyle {
    if look.usage == Use::House && look.age == Age::Pre1900 {
        return DoorStyle::DarkOak;
    }
    match roll(config, 7) {
        r if r < 0.5 => DoorStyle::DarkOak,
        r if r < 0.63 => DoorStyle::Spruce,
        r if r < 0.94 => DoorStyle::PaleOak,
        _ => DoorStyle::ExposedCopper,
    }
}

/// The kit's leaf, the same for every door of a building.
fn style(config: &BuildingConfig, look: &Regional) -> Option<DoorStyle> {
    Some(match look.word(Field::EntranceDoor)? {
        "oak_door" => DoorStyle::Oak,
        "spruce_door" => DoorStyle::Spruce,
        "birch_door" => DoorStyle::Birch,
        "dark_oak_door" => DoorStyle::DarkOak,
        "crimson_door" => DoorStyle::Crimson,
        "iron_door" => steel(config, look),
        word => return painted(word),
    })
}

/// A leaf whose colour the kit names itself.
pub(super) fn painted(word: &str) -> Option<DoorStyle> {
    Some(match word {
        "waxed_copper_door" => DoorStyle::Copper,
        "waxed_exposed_copper_door" => DoorStyle::ExposedCopper,
        "waxed_oxidized_copper_door" => DoorStyle::OxidizedCopper,
        _ => return None,
    })
}

/// Gives a house whose way in is through the side yard a door there too, and doors the second
/// leaf the kit asks for.
#[allow(clippy::too_many_arguments)]
pub(in super::super) fn place(
    element: &ProcessedWay,
    config: &BuildingConfig,
    facade: &FacadePlan,
    passages: &CoordinateBitmap,
    foreign: &dyn Fn(i32, i32) -> bool,
    plans: &mut Vec<EntrancePlan>,
    placed: Option<usize>,
) {
    let Some(look) = config
        .regional
        .filter(|_| styled(config) && !config.has_garage_door)
    else {
        return;
    };
    if let Some(plan) = placed
        .filter(|_| kind(&look) == Some(Kind::SideYard))
        .and_then(|i| plans.get(i))
    {
        // The street keeps its door; the one the household uses comes second.
        if let Some(side) = side_door(element, config, facade, passages, foreign, plan) {
            plans.push(side);
        }
    }
    if look.is(Field::EntranceDouble) != Some(true) {
        return;
    }
    let columns = facade_columns(&element.nodes, config);
    for i in 0..plans.len() {
        let p = &plans[i];
        let (normal, tangent) = (p.normal, (p.normal.1.abs(), p.normal.0.abs()));
        let found = columns
            .iter()
            .find(|c| (c.x, c.z) == (p.x, p.z) && c.normal == normal);
        let Some(own) = found.filter(|c| !p.double && !c.stepped) else {
            continue;
        };
        let second = [1, -1]
            .into_iter()
            .filter_map(|t| {
                let cell = (p.x + tangent.0 * t, p.z + tangent.1 * t);
                let c = columns
                    .iter()
                    .find(|c| (c.x, c.z) == cell && c.run == own.run && c.normal == normal)?;
                let free = !c.corner()
                    && !own.corner()
                    && !facade.is_party(c.x, c.z)
                    && !passages.contains(c.x, c.z)
                    && !plans.iter().any(|q| (q.x, q.z) == cell);
                let bay = |c: &WallColumn| match c.slot() {
                    BaySlot::Window { bay, .. } => Some(bay),
                    _ => None,
                };
                free.then_some((t, bay(c).is_some() && bay(c) == bay(own)))
            })
            .max_by_key(|&(t, same_bay)| (same_bay, t));
        if let Some((t, _)) = second {
            let p = &mut plans[i];
            if t < 0 {
                (p.x, p.z) = (p.x - tangent.0, p.z - tangent.1);
            }
            p.tangent = tangent;
            p.double = true;
        }
    }
}

/// The door on a side wall that a yard two blocks wide joins to the street.
fn side_door(
    element: &ProcessedWay,
    config: &BuildingConfig,
    facade: &FacadePlan,
    passages: &CoordinateBitmap,
    foreign: &dyn Fn(i32, i32) -> bool,
    front: &EntrancePlan,
) -> Option<EntrancePlan> {
    let f = front.normal;
    let along = |(x, z): Cell| x * f.0 + z * f.1;
    let edge = element.nodes.iter().map(|n| along((n.x, n.z))).max()?;
    let open = |p: &EntrancePlan| {
        (0..=edge - along((p.x, p.z)) + 2).all(|k| {
            (1..=2).all(|d| {
                !foreign(
                    p.x + p.normal.0 * d + f.0 * k,
                    p.z + p.normal.1 * d + f.1 * k,
                )
            })
        })
    };
    facade
        .segments
        .iter()
        .enumerate()
        .filter_map(|(i, s)| s.as_ref().map(|s| (i, s)))
        .filter(|(_, s)| {
            s.normal.0 * f.0 + s.normal.1 * f.1 == 0
                && matches!(s.class, FacadeClass::Open | FacadeClass::Rear)
        })
        .filter_map(|(i, s)| {
            let p = entrance_on_segment(
                element,
                config,
                facade,
                passages,
                config.style_seed,
                i,
                None,
            )?;
            open(&p).then_some((s.len, p))
        })
        .max_by_key(|(len, _)| *len)
        .map(|(_, p)| p)
}

/// Gives the planned doors the kit's leaf, and the engine's hood or lamp where it asks for one.
pub(in super::super) fn doors(config: &BuildingConfig, plans: &mut [EntrancePlan]) {
    let Some(look) = config
        .regional
        .filter(|_| config.condition == BuildingCondition::Normal)
    else {
        return;
    };
    // Half a block before a door at floor height leaves too little headroom to walk in.
    for plan in plans.iter_mut() {
        plan.stoop = false;
        if plan.style == DoorStyle::Iron {
            plan.style = steel(config, &look);
        }
    }
    if !ordinary(config.category) {
        return;
    }
    let over = look.word(Field::EntranceOverDoor);
    let known = kind(&look).is_some();
    let hood = hood(config, &look);
    for plan in plans {
        if let Some(style) = style(config, &look) {
            plan.style = style;
        }
        if known || over.is_some() {
            plan.canopy = hood == Some(Hood::Thin);
            plan.lantern = over == Some("lamp") && hood.is_none();
        }
    }
}

/// Changes the plan before a block is set.
pub(super) fn plan(
    _config: &mut BuildingConfig,
    _element: &ProcessedWay,
    _facade: &FacadePlan,
    _look: &Regional,
) {
}

/// Builds on the finished house.
///
/// Churches, stations and the like get only a way in that is walked: proper stairs. Returns the
/// doors [`hoods`] has still to look at.
pub(super) fn build<'a>(
    editor: &mut WorldEditor,
    site: &Site<'a>,
    look: &Regional,
) -> Vec<&'a EntrancePlan> {
    let mut bare = Vec::new();
    // A mapped door sets leaves of its own on the ground, below the floor of a raised house.
    for n in &site.outline.nodes {
        let floor = site.config.start_y_offset + site.config.abs_terrain_offset;
        let raised = editor.terrain_level(n.x, n.z).is_some_and(|g| g < floor);
        if raised && (n.tags.contains_key("door") || n.tags.contains_key("entrance")) {
            editor.claim_building_door(n.x, n.z);
            foot(editor, site.config, (n.x, n.z));
        }
    }
    let main = mains::group(site);
    for (i, plan) in site.entrances.iter().enumerate() {
        let lead = main.as_ref().filter(|m| m.first == i);
        if lead.is_none() && main.as_ref().is_some_and(|m| m.members.contains(&i)) {
            continue;
        }
        let mut door = Door::new(site, plan);
        door.leaves = lead.map_or(door.leaves, |m| m.leaves);
        if !door.stands(editor) {
            continue;
        }
        // A kerb half a block high right before a door leaves too little headroom to walk in.
        for u in 0..door.leaves {
            let (x, z) = door.cell(u, 0);
            editor.mark_crossing(x, z);
            foot(editor, site.config, (x, z));
        }
        door.open_way(editor);
        if lead.is_some() {
            mains::dress(&door, editor, look);
        } else if !door.on_deck(editor) && door.dress(editor, look) {
            bare.push(plan);
        }
    }
    bare
}

/// Hangs what goes over the doors, once the balconies stand and it is known what else the front
/// carries. The roof of a stair section is no ornament and always comes.
pub(super) fn hoods(
    editor: &mut WorldEditor,
    site: &Site,
    look: &Regional,
    doors: &[&EntrancePlan],
    mut purse: Option<&mut walls::Purse>,
) {
    let hood = hood(site.config, look);
    for &plan in doors {
        let door = Door::new(site, plan);
        let may = purse
            .as_deref()
            .is_none_or(|p| p.hangs_door(site, door.cell(0, 0)));
        let over = look
            .word(Field::EntranceOverDoor)
            .filter(|_| styled(site.config));
        match (hood, over) {
            (Some(Hood::Estate), _) => door.estate_roof(editor),
            (Some(Hood::Slab | Hood::Tiled), _) if !may => continue,
            (Some(h @ (Hood::Slab | Hood::Tiled)), _) => door.hang(editor, h),
            (_, Some("pediment")) if may => door.pediment(editor),
            (_, Some("niche")) => door.niche(editor),
            (_, Some("sign")) => door.board(editor),
            _ => {}
        }
        // A front door in the USA has its porch light.
        if walls::country(look) == "us" && styled(site.config) && over != Some("lamp") {
            door.light(editor);
        }
        if hood.is_some() || (may && over == Some("pediment")) {
            if let Some(p) = purse.as_deref_mut() {
                p.door_hooded();
            }
        }
    }
}

/// Closes the gaps and stray doors in a wall cell between the ground and the floor.
fn foot(editor: &mut WorldEditor, config: &BuildingConfig, (x, z): Cell) {
    let floor = config.start_y_offset + config.abs_terrain_offset;
    let Some(ground) = editor.terrain_level(x, z) else {
        return;
    };
    for y in ground + 1..=floor {
        let b = editor.get_block_absolute(x, y, z).unwrap_or(AIR);
        if b == AIR || b.name().ends_with("_door") {
            editor.set_block_absolute(config.plinth, x, y, z, None, Some(&[]));
        }
    }
}

/// Blocks to set and the way they face, a stair with its high side that way.
type Pieces = Vec<(Cell, i32, Option<Cell>)>;

/// A door in the finished wall. Its cells are told by `u` along the wall, the first leaf at 0,
/// and `d` out of it, the wall at 0.
struct Door<'a> {
    site: &'a Site<'a>,
    plan: &'a EntrancePlan,
    /// Along the wall, towards the second leaf.
    t: Cell,
    leaves: i32,
    /// Row of the floor, which the leaves stand on.
    f: i32,
}

impl<'a> Door<'a> {
    fn new(site: &'a Site<'a>, plan: &'a EntrancePlan) -> Self {
        let n = plan.normal;
        let ahead = plan.tangent.0 * n.1.abs() + plan.tangent.1 * n.0.abs();
        let t = (n.1.abs() * ahead.signum(), n.0.abs() * ahead.signum());
        Self {
            site,
            plan,
            t: if t == (0, 0) {
                (n.1.abs(), n.0.abs())
            } else {
                t
            },
            leaves: if plan.double { 2 } else { 1 },
            f: site.config.start_y_offset + site.config.abs_terrain_offset,
        }
    }

    fn cell(&self, u: i32, d: i32) -> Cell {
        let n = self.plan.normal;
        (
            self.plan.x + self.t.0 * u + n.0 * d,
            self.plan.z + self.t.1 * u + n.1 * d,
        )
    }

    fn inward(&self) -> Cell {
        (-self.plan.normal.0, -self.plan.normal.1)
    }

    fn at(&self, editor: &WorldEditor, u: i32, d: i32, y: i32) -> Block {
        let (x, z) = self.cell(u, d);
        editor.get_block_absolute(x, y, z).unwrap_or(AIR)
    }

    /// Row of the ground's topmost block.
    fn ground(&self, editor: &WorldEditor, (x, z): Cell) -> i32 {
        editor.terrain_level(x, z).unwrap_or(self.f)
    }

    fn stands(&self, editor: &WorldEditor) -> bool {
        (0..self.leaves).all(|u| self.at(editor, u, 0, self.f + 1).name().ends_with("_door"))
    }

    /// Opens a neighbour's yard wall or fence that stands across the way out, coping and all.
    /// Yards built later keep off these cells.
    fn open_way(&self, editor: &mut WorldEditor) {
        let barrier = |b: Block| {
            let name = b.name();
            name.ends_with("_fence") || name.ends_with("_wall") || name == "iron_bars"
        };
        for u in 0..self.leaves {
            for d in 1..=3 {
                let (x, z) = self.cell(u, d);
                if self.site.on_road(x, z) {
                    break;
                }
                editor.keep_door_way(x, z);
                let ground = self.ground(editor, (x, z));
                if !(ground + 1..=ground + 2).any(|y| barrier(self.at(editor, u, d, y))) {
                    continue;
                }
                for y in ground + 1..=ground + 3 {
                    let b = self.at(editor, u, d, y);
                    if b != AIR && (barrier(b) || b.name().ends_with("_slab") || soft(b)) {
                        editor.set_block_absolute(AIR, x, y, z, None, Some(&[]));
                    }
                }
            }
        }
    }

    /// Behind a porch of the engine's own, which has its steps.
    fn on_deck(&self, editor: &WorldEditor) -> bool {
        self.at(editor, 0, 1, self.f).name().ends_with("_slab")
    }

    /// Wall over a column's lowest two rows.
    fn wall(&self, editor: &WorldEditor, u: i32) -> bool {
        (1..=2).all(|k| self.at(editor, u, 0, self.f + k) != AIR)
    }

    /// Nothing in the way of a player from the ground up to row `top`.
    fn clear(&self, editor: &WorldEditor, cell: Cell, top: i32) -> bool {
        let threshold = self.site.config.base_course_block.unwrap_or(STONE_BRICKS);
        (self.ground(editor, cell) + 1..=top).all(|y| {
            let b = editor.get_block_absolute(cell.0, y, cell.1).unwrap_or(AIR);
            // The engine's own threshold and stairs make room.
            soft(b) || (y <= self.f && (b == threshold || b.name().ends_with("_stairs")))
        })
    }

    /// Free ground of the house's own, nothing over it up to row `top`.
    fn free(&self, editor: &WorldEditor, cell: Cell, top: i32) -> bool {
        let (x, z) = cell;
        !self.site.on_road(x, z)
            && !self.site.foreign(x, z)
            && !self.site.passages.contains(x, z)
            && !editor.on_sunk_street(x, z)
            && !editor.is_mapped_water(x, z)
            && self.clear(editor, cell, top)
    }

    /// A landing at floor height and stairs from it down to the ground: straight out of the
    /// door, or along the wall to one side. `None` where they find no room; empty where the
    /// ground lies level with the floor.
    fn flight(
        &self,
        editor: &WorldEditor,
        us: std::ops::RangeInclusive<i32>,
        from: i32,
        landing: i32,
        side: Option<i32>,
    ) -> Option<Pieces> {
        let mut out = Pieces::new();
        for d in from..from + landing {
            for u in us.clone() {
                let cell = self.cell(u, d);
                if !self.free(editor, cell, self.f + 2) {
                    return None;
                }
                out.push((cell, self.f, None));
            }
        }
        for k in 1..=MAX_STAIRS + 1 {
            let y = self.f - k + 1;
            let (cells, up): (Vec<Cell>, Cell) = match side {
                None => (
                    us.clone()
                        .map(|u| self.cell(u, from + landing + k - 1))
                        .collect(),
                    self.inward(),
                ),
                Some(s) => {
                    let end = if s > 0 { *us.end() } else { *us.start() };
                    (
                        vec![self.cell(end + s * k, from)],
                        (-self.t.0 * s, -self.t.1 * s),
                    )
                }
            };
            let sunk = |&(x, z): &Cell| editor.on_sunk_street(x, z);
            let level = |c: &Cell| self.ground(editor, *c) - i32::from(sunk(c)) >= y;
            // A stair in the wall itself stands on the footing.
            let in_wall = from == 0 && k == 1 && side.is_none();
            if !in_wall && cells.iter().all(level) {
                let open = cells.iter().all(|&c| {
                    !self.site.foreign(c.0, c.1) && self.clear(editor, c, self.f - k + 3)
                });
                return open.then_some(out);
            }
            if k > MAX_STAIRS {
                return None;
            }
            for c in cells {
                if !in_wall {
                    if !self.free(editor, c, self.f - k + 3) {
                        return None;
                    }
                    if level(&c) {
                        continue;
                    }
                }
                out.push((c, y, Some(up)));
            }
        }
        None
    }

    /// Lays a flight in `stone`, filled down to the ground, in place of what the engine laid.
    fn lay(&self, editor: &mut WorldEditor, pieces: &Pieces, stone: Block) {
        let threshold = self.site.config.base_course_block.unwrap_or(STONE_BRICKS);
        for u in 0..self.leaves {
            for d in 1..=DOORSTEP_MAX_STEPS {
                for y in [self.f, self.f - d + 1] {
                    let (x, z) = self.cell(u, d);
                    let b = editor.get_block_absolute(x, y, z).unwrap_or(AIR);
                    if y > self.ground(editor, (x, z))
                        && (b == threshold || b.name().ends_with("_stairs"))
                    {
                        editor.set_block_absolute(AIR, x, y, z, None, Some(&[]));
                    }
                }
            }
        }
        for &((x, z), y, up) in pieces {
            for fill in self.ground(editor, (x, z)) + 1..y {
                editor.set_block_absolute(stone, x, fill, z, None, Some(&[]));
            }
            match up {
                Some(up) => put(editor, (x, z), y, stairs(stairs_true_colour(stone), up)),
                None => put(editor, (x, z), y, BlockWithProperties::simple(stone)),
            }
            for above in y + 1..=self.f + 2 {
                let b = editor.get_block_absolute(x, above, z).unwrap_or(AIR);
                if b != AIR && soft(b) {
                    editor.set_block_absolute(AIR, x, above, z, None, Some(&[]));
                }
            }
            editor.keep_door_way(x, z);
        }
    }

    /// Stone of the steps: the plinth's, or the trim's for a share of the houses.
    fn stone(&self) -> Block {
        let config = self.site.config;
        let plinth = config.base_course_block.unwrap_or(config.plinth);
        if roll(config, 3) < 0.35 && !is_glass_wall(config.trim_block) {
            config.trim_block
        } else {
            plinth
        }
    }

    /// The way in; whether something may still hang over the door.
    #[allow(clippy::some_filter)]
    fn dress(&self, editor: &mut WorldEditor, look: &Regional) -> bool {
        let config = self.site.config;
        let kind = Some(look)
            .filter(|_| styled(config))
            .and_then(kind)
            .unwrap_or(Kind::Flush);
        let hood = hood(config, look);
        if matches!(kind, Kind::Porch | Kind::Veranda) && self.porch(editor, look, kind) {
            return false;
        }
        let mut in_wall = false;
        if self.drops(editor) {
            if let Some(pieces) = self.way_down(editor, kind, hood) {
                self.lay(editor, &pieces, self.stone());
                if kind == Kind::Stoop {
                    self.cheeks(editor, &pieces);
                }
            } else {
                in_wall = self.set_back(editor, true);
                if !in_wall {
                    self.cut_threshold(editor);
                }
            }
        } else if self.by_curb(editor) {
            self.cut_threshold(editor);
        } else if kind == Kind::Recessed {
            in_wall = self.set_back(editor, false);
        }
        !(kind == Kind::Portal && !in_wall && self.portal(editor, look))
    }

    /// Whether the ground before a leaf lies below the floor.
    fn drops(&self, editor: &WorldEditor) -> bool {
        (0..self.leaves).any(|u| {
            let c = self.cell(u, 1);
            self.ground(editor, c) - i32::from(editor.on_sunk_street(c.0, c.1)) < self.f
        })
    }

    /// Whether the ground falls away just past the doorstep, or a street runs by it, which may
    /// come to lie a row lower than the terrain and take the step's own cell down with it.
    fn by_curb(&self, editor: &WorldEditor) -> bool {
        (-1..=self.leaves).any(|u| {
            (1..=2).any(|d| {
                let cell = self.cell(u, d);
                editor.on_sunk_street(cell.0, cell.1)
                    || editor.on_carriageway(cell.0, cell.1)
                    || self.ground(editor, cell) < self.f
            })
        })
    }

    /// The first flight that finds room, the grandest first.
    fn way_down(&self, editor: &WorldEditor, kind: Kind, hood: Option<Hood>) -> Option<Pieces> {
        let last = self.leaves - 1;
        let grand = matches!(kind, Kind::Stoop | Kind::Steps | Kind::Raised);
        let wide = roll(self.site.config, 4) < if grand { 0.7 } else { 0.35 };
        let deep = if hood == Some(Hood::Estate) { 2 } else { 1 };
        let sides = if roll(self.site.config, 5) < 0.5 {
            [1, -1]
        } else {
            [-1, 1]
        };
        let straight = |wide: bool, landing| {
            let us = if wide { -1..=last + 1 } else { 0..=last };
            if wide && !(self.wall(editor, -1) && self.wall(editor, last + 1)) {
                return None;
            }
            self.flight(editor, us, 1, landing, None)
        };
        let beside = || {
            sides
                .into_iter()
                .find_map(|s| self.flight(editor, 0..=last, 1, 1, Some(s)))
        };
        // A stoop along the wall, as on narrow canal streets, for some of the short flights.
        let turned = kind == Kind::Stoop && roll(self.site.config, 6) < 0.25;
        turned
            .then(beside)
            .flatten()
            .or_else(|| wide.then(|| straight(true, deep)).flatten())
            .or_else(|| straight(false, deep))
            .or_else(|| straight(false, 1))
            .or_else(|| straight(false, 0))
            .or_else(beside)
    }

    /// Makes a stair of the engine's threshold, a full block no one walks up.
    fn cut_threshold(&self, editor: &mut WorldEditor) {
        let threshold = self.site.config.base_course_block.unwrap_or(STONE_BRICKS);
        for u in 0..self.leaves {
            let (cell, y) = (self.cell(u, 1), self.f);
            if (self.ground(editor, cell) < y || self.by_curb(editor))
                && self.at(editor, u, 1, y) == threshold
            {
                let stair = stairs_true_colour(threshold);
                put(editor, cell, y, stairs(stair, self.inward()));
                editor.keep_door_way(cell.0, cell.1);
                for fill in self.ground(editor, cell) + 1..y {
                    editor.set_block_absolute(threshold, cell.0, fill, cell.1, None, None);
                }
            }
        }
    }

    /// Low walls with a rail on both sides of a straight flight.
    fn cheeks(&self, editor: &mut WorldEditor, pieces: &Pieces) {
        let stone = self.stone();
        let cells: FnvHashSet<Cell> = pieces.iter().map(|p| p.0).collect();
        for s in [1, -1] {
            let beside: Vec<(Cell, i32)> = pieces
                .iter()
                .map(|&((x, z), y, _)| ((x + self.t.0 * s, z + self.t.1 * s), y))
                .filter(|(c, _)| !cells.contains(c))
                .collect();
            let straight = pieces
                .iter()
                .all(|p| p.2.is_none_or(|up| up == self.inward()));
            if !straight
                || !beside
                    .iter()
                    .all(|&(c, _)| self.free(editor, c, self.f + 2))
            {
                continue;
            }
            for (c, y) in beside {
                for fill in self.ground(editor, c) + 1..=y {
                    editor.set_block_absolute(stone, c.0, fill, c.1, None, Some(&[]));
                }
                crate::element_processing::connected_blocks::place_connected(
                    editor,
                    IRON_BARS,
                    c.0,
                    y + 1,
                    c.1,
                );
            }
        }
    }

    /// Sets the leaves a block into the house, so that the door stands in a niche. `stair`
    /// puts the last step into the niche, for a door right on the pavement.
    fn set_back(&self, editor: &mut WorldEditor, stair: bool) -> bool {
        let f = self.f;
        let us = 0..self.leaves;
        let empty = |editor: &WorldEditor, u: i32, d: i32| {
            self.site.floor.contains(&self.cell(u, d))
                && (1..=2).all(|k| passable(self.at(editor, u, d, f + k)))
        };
        if !self.wall(editor, -1)
            || !self.wall(editor, self.leaves)
            || us.clone().any(|u| {
                !empty(editor, u, -1)
                    || !empty(editor, u, -2)
                    || passable(self.at(editor, u, 0, f + 3))
            })
        {
            return false;
        }
        let pieces = if stair {
            match self.flight(editor, 0..=self.leaves - 1, 0, 0, None) {
                Some(pieces) => pieces,
                None => return false,
            }
        } else {
            Pieces::new()
        };
        let config = self.site.config;
        let facing = facing_for_normal(self.plan.normal.0, self.plan.normal.1);
        for u in us {
            let hinge = if u == 0 { "left" } else { "right" };
            for (k, half) in [(1, "lower"), (2, "upper")] {
                let (x, z) = self.cell(u, 0);
                editor.set_block_absolute(AIR, x, f + k, z, None, Some(&[]));
                let leaf = cached_prop_block(
                    self.plan.style.base_block(),
                    &[("half", half), ("facing", facing), ("hinge", hinge)],
                );
                put(editor, self.cell(u, -1), f + k, leaf);
            }
            if passable(self.at(editor, u, -1, f + 3)) {
                let (x, z) = self.cell(u, -1);
                editor.set_block_absolute(config.wall_block, x, f + 3, z, None, Some(&[]));
            }
        }
        // Cheeks inside, where a way round them stays open.
        for u in [-1, self.leaves] {
            if empty(editor, u, -1) && empty(editor, u, -2) {
                let (x, z) = self.cell(u, -1);
                for y in f + 1..=f + 3 {
                    if passable(self.at(editor, u, -1, y)) {
                        editor.set_block_absolute(config.wall_block, x, y, z, None, Some(&[]));
                    }
                }
            }
        }
        if stair {
            self.lay(editor, &pieces, self.stone());
        }
        true
    }

    /// Row over the door for a hood: over the fanlight, if it has one, and under the eave.
    fn head(&self, editor: &WorldEditor) -> Option<i32> {
        let config = self.site.config;
        let lit = self.at(editor, 0, 0, self.f + 3).name().contains("glass");
        let y = self.f + 3 + i32::from(lit);
        (y <= self.f + config.building_height).then_some(y)
    }

    /// Whether row `y` one block out can carry something on the wall behind it.
    fn hangs(&self, editor: &WorldEditor, u: i32, d: i32, y: i32) -> bool {
        let (x, z) = self.cell(u, d);
        !self.site.foreign(x, z)
            && !editor.on_carriageway(x, z)
            && self.at(editor, u, d, y) == AIR
            && self.at(editor, u, 0, y) != AIR
            && !self
                .site
                .facade
                .is_party(self.cell(u, 0).0, self.cell(u, 0).1)
    }

    fn hang(&self, editor: &mut WorldEditor, hood: Hood) {
        let Some(y) = self.head(editor) else { return };
        let config = self.site.config;
        let piece = if hood == Hood::Tiled {
            let roof = config.roof_block.unwrap_or(SPRUCE_PLANKS);
            stairs(stairs_true_colour(roof), self.inward())
        } else {
            make_top_slab(slab_true_colour(config.trim_block))
        };
        let us = -1..=self.leaves;
        if (0..self.leaves).all(|u| self.hangs(editor, u, 1, y)) {
            for u in us
                .filter(|&u| self.hangs(editor, u, 1, y))
                .collect::<Vec<_>>()
            {
                put(editor, self.cell(u, 1), y, piece.clone());
            }
        }
    }

    /// A torch on the wall beside the door.
    fn light(&self, editor: &mut WorldEditor) {
        let facing = match self.plan.normal {
            (0, -1) => "north",
            (0, 1) => "south",
            (-1, 0) => "west",
            _ => "east",
        };
        let y = self.f + 2;
        if let Some(u) = [-1, self.leaves]
            .into_iter()
            .find(|&u| self.hangs(editor, u, 1, y))
        {
            let torch = make_prop_block(WALL_TORCH, &[("facing", facing)]);
            put(editor, self.cell(u, 1), y, torch);
        }
    }

    /// A carved stone in the wall over the leaves.
    fn niche(&self, editor: &mut WorldEditor) {
        let Some(y) = self.head(editor) else { return };
        let carved = match self.site.config.wall_block {
            SANDSTONE | SMOOTH_SANDSTONE | CUT_SANDSTONE => CHISELED_SANDSTONE,
            QUARTZ_BLOCK | WHITE_CONCRETE | WHITE_TERRACOTTA => CHISELED_QUARTZ_BLOCK,
            _ => CHISELED_STONE_BRICKS,
        };
        for u in 0..self.leaves {
            if self.hangs(editor, u, 1, y) {
                put(
                    editor,
                    self.cell(u, 0),
                    y,
                    BlockWithProperties::simple(carved),
                );
            }
        }
    }

    /// A board without words; a mapped name or number gets a sign of its own later.
    fn board(&self, editor: &mut WorldEditor) {
        let tags = &self.site.outline.tags;
        let Some(y) = self.head(editor) else { return };
        if tags.contains_key("name") || tags.contains_key("addr:housenumber") {
            return;
        }
        let facing = match self.plan.normal {
            (0, -1) => 2,
            (0, 1) => 3,
            (-1, 0) => 4,
            _ => 5,
        };
        let (x, z) = self.cell(0, 0);
        if self.hangs(editor, 0, 1, y) {
            editor.place_wall_sign(x, y, z, facing, &[]);
        }
    }

    /// Two raking stones and a block between them.
    fn pediment(&self, editor: &mut WorldEditor) {
        let Some(y) = self.head(editor) else { return };
        if !(-1..=self.leaves).all(|u| self.hangs(editor, u, 1, y)) {
            return;
        }
        let trim = self.site.config.trim_block;
        let stair = stairs_true_colour(trim);
        put(editor, self.cell(-1, 1), y, stairs(stair, self.t));
        put(
            editor,
            self.cell(self.leaves, 1),
            y,
            stairs(stair, (-self.t.0, -self.t.1)),
        );
        for u in 0..self.leaves {
            put(
                editor,
                self.cell(u, 1),
                y,
                BlockWithProperties::simple(trim),
            );
        }
    }

    /// The concrete roof over a stair section's door: two deep, on a side wall or posts.
    fn estate_roof(&self, editor: &mut WorldEditor) {
        let Some(y) = self.head(editor) else { return };
        let config = self.site.config;
        let us = -1..=self.leaves;
        if !us.clone().all(|u| self.hangs(editor, u, 1, y)) {
            return self.hang(editor, Hood::Slab);
        }
        let deep = us.clone().all(|u| {
            self.hangs(editor, u, 2, y) && !self.site.on_road(self.cell(u, 2).0, self.cell(u, 2).1)
        });
        let slab = if roll(config, 7) < 0.7 {
            SMOOTH_STONE_SLAB
        } else {
            POLISHED_ANDESITE_SLAB
        };
        for d in 1..=if deep { 2 } else { 1 } {
            for u in us.clone() {
                put(editor, self.cell(u, d), y, make_top_slab(slab));
            }
        }
        if !deep {
            return;
        }
        let r = roll(config, 8);
        let walled: &[i32] = match r {
            r if r < 0.25 => &[-1],
            r if r < 0.45 => &[self.leaves],
            r if r < 0.6 => &[-1, self.leaves],
            _ => &[],
        };
        let post = (0.6..0.85).contains(&r);
        for u in [-1, self.leaves] {
            for d in 1..=2 {
                let c = self.cell(u, d);
                let wall = walled.contains(&u);
                if !(wall || (post && d == 2)) || !self.free(editor, c, y - 1) {
                    continue;
                }
                for row in self.ground(editor, c) + 1..y {
                    let block = if wall {
                        config.wall_block
                    } else {
                        ANDESITE_WALL
                    };
                    editor.set_block_absolute(block, c.0, row, c.1, None, Some(&[]));
                }
            }
        }
    }

    /// A closed carriage gate round the door: a leaf of planks in a frame of trim stone.
    fn portal(&self, editor: &mut WorldEditor, look: &Regional) -> bool {
        let config = self.site.config;
        // The lintel stays below the floor above.
        let lintel = (config.band_row() + config.abs_terrain_offset).min(self.f + 5);
        if lintel < self.f + 3 {
            return false;
        }
        let glass = |b: Block| b.name().contains("glass");
        let fits = |editor: &WorldEditor, lo: i32, hi: i32| {
            (lo..=hi).all(|u| {
                let (x, z) = self.cell(u, 0);
                !self.site.facade.is_party(x, z)
                    && !self.site.passages.contains(x, z)
                    && (self.f + 1..=lintel).all(|y| {
                        let own = (0..self.leaves).contains(&u) && y <= self.f + 2;
                        let b = self.at(editor, u, 0, y);
                        own || (b != AIR && !b.name().ends_with("_door"))
                    })
                    && (self.f + 1..=lintel).all(|y| soft(self.at(editor, u, 1, y)))
            }) && (self.f + 1..=lintel).all(|y| {
                // No window cut in two.
                [(lo, lo - 1), (hi, hi + 1)].iter().all(|&(e, o)| {
                    !(glass(self.at(editor, e, 0, y)) && glass(self.at(editor, o, 0, y)))
                })
            })
        };
        let last = self.leaves - 1;
        // The leaf a block wider than the door each side, else the frame alone.
        let Some(wing) = [1, 0]
            .into_iter()
            .find(|w| fits(editor, -1 - w, last + 1 + w))
        else {
            return false;
        };
        let planks = match self.plan.style {
            DoorStyle::Oak | DoorStyle::Birch => OAK_PLANKS,
            DoorStyle::Spruce => SPRUCE_PLANKS,
            DoorStyle::Crimson => CRIMSON_PLANKS,
            DoorStyle::PaleOak => PALE_OAK_PLANKS,
            _ => DARK_OAK_PLANKS,
        };
        let lit = look.word(Field::EntranceOverDoor) == Some("fanlight");
        let arched = matches!(look.age, Age::Pre1900 | Age::To1945) && roll(config, 9) < 0.6;
        let (lo, hi) = (-1 - wing, last + 1 + wing);
        for u in lo..=hi {
            for y in self.f + 1..=lintel {
                if (0..=last).contains(&u) && y <= self.f + 2 {
                    continue;
                }
                let frame = u == lo || u == hi || y == lintel;
                let corner = arched && wing > 0 && y == lintel - 1 && (u == lo + 1 || u == hi - 1);
                let block = if frame || corner {
                    config.trim_block
                } else if lit && y > self.f + 2 {
                    config.window_block
                } else {
                    planks
                };
                let (x, z) = self.cell(u, 0);
                editor.set_block_absolute(block, x, y, z, None, Some(&[]));
            }
        }
        true
    }

    /// A roof two deep on posts before the door, or a veranda along the wall, on a deck where
    /// the house stands above the ground.
    fn porch(&self, editor: &mut WorldEditor, look: &Regional, kind: Kind) -> bool {
        let config = self.site.config;
        let f = self.f;
        let last = self.leaves - 1;
        let drop = f - self.ground(editor, self.cell(0, 1));
        let top = (config.ground_floor_top() + 1)
            .min(config.start_y_offset + config.building_height)
            + config.abs_terrain_offset;
        // Under the eave the porch roof goes on where the eave ends, a row lower.
        let over = |editor: &WorldEditor, u: i32, d: i32| {
            (f + 3..=top).find(|&y| self.at(editor, u, d, y) != AIR)
        };
        let (inner, outer) = match over(editor, 0, 1) {
            Some(y) => (None, y - 1),
            None => (Some(top), if top > f + 3 { top - 1 } else { top }),
        };
        if outer < f + 3 {
            return false;
        }
        let ok = |editor: &WorldEditor, u: i32| {
            self.wall(editor, u)
                && over(editor, u, 1) == over(editor, 0, 1)
                && over(editor, u, 2).is_none_or(|y| y > outer)
                && (1..=2).all(|d| {
                    let c = self.cell(u, d);
                    self.free(editor, c, f + 2) && f - self.ground(editor, c) == drop
                })
        };
        if !(-1..=last + 1).all(|u| ok(editor, u)) {
            return false;
        }
        let reach = if kind == Kind::Veranda {
            multiply_scale(VERANDA_REACH_M, self.site.scale)
        } else {
            1 + i32::from(roll(config, 10) < 0.4)
        };
        let run = |s: i32, from: i32| {
            (1..=reach)
                .take_while(|&k| ok(editor, from + s * k))
                .last()
                .unwrap_or(0)
        };
        let (lo, hi) = (-run(-1, 0), last + run(1, last));
        let flight = if drop > 0 {
            match self.flight(editor, 0..=last, 3, 0, None) {
                Some(pieces) => pieces,
                None => return false,
            }
        } else if drop == 0 {
            Pieces::new()
        } else {
            return false;
        };
        let (deck, fence) = timber(config, look);
        let floor = match deck {
            DARK_OAK_SLAB => DARK_OAK_PLANKS,
            OAK_SLAB => OAK_PLANKS,
            SMOOTH_STONE_SLAB => SMOOTH_STONE,
            _ => SPRUCE_PLANKS,
        };
        self.lay(editor, &flight, self.stone());
        for u in lo..=hi {
            for d in 1..=2 {
                let c = self.cell(u, d);
                let ground = self.ground(editor, c);
                for y in ground + 1..f {
                    editor.set_block_absolute(config.plinth, c.0, y, c.1, None, Some(&[]));
                }
                editor.set_block_absolute(floor, c.0, f, c.1, None, Some(&[]));
                for y in f + 1..=f + 2 {
                    if soft(self.at(editor, u, d, y)) {
                        editor.set_block_absolute(AIR, c.0, y, c.1, None, Some(&[]));
                    }
                }
                editor.keep_door_way(c.0, c.1);
            }
        }
        let railed = drop > 0 || roll(config, 11) < 0.4;
        let spans = ((hi - lo) / 3).max(1);
        let posts: Vec<i32> = (0..=spans)
            .map(|i| lo + (hi - lo) * i / spans)
            .filter(|u| !(0..=last).contains(u))
            .collect();
        let mut fences: Vec<(Cell, i32)> = Vec::new();
        for u in lo..=hi {
            if posts.contains(&u) {
                fences.extend((f + 1..outer).map(|y| (self.cell(u, 2), y)));
            } else if railed && !(0..=last).contains(&u) {
                fences.push((self.cell(u, 2), f + 1));
            }
        }
        if railed {
            fences.extend([lo, hi].map(|u| (self.cell(u, 1), f + 1)));
        }
        for ((x, z), y) in fences {
            crate::element_processing::connected_blocks::place_connected(editor, fence, x, y, z);
        }
        let roof = config.roof_block.unwrap_or(floor);
        let stair = stairs(stairs_true_colour(roof), self.inward());
        for u in lo..=hi {
            if let Some(y) = inner {
                let piece = if y == outer {
                    make_top_slab(slab_true_colour(roof))
                } else {
                    stair.clone()
                };
                put(editor, self.cell(u, 1), y, piece);
            }
            put(editor, self.cell(u, 2), outer, stair.clone());
        }
        true
    }
}

/// Air and what gives way to a step: grass, flowers, a garden's bushes.
pub(super) fn soft(b: Block) -> bool {
    b == AIR
        || crate::ground_decoration::is_undergrowth(b)
        || matches!(b, AZALEA_LEAVES | FLOWERING_AZALEA_LEAVES)
}

fn passable(b: Block) -> bool {
    b == AIR || b.name().ends_with("_carpet")
}

pub(super) fn put(editor: &mut WorldEditor, (x, z): Cell, y: i32, block: BlockWithProperties) {
    editor.set_block_with_properties_absolute(block, x, y, z, None, Some(&[]));
}

pub(super) fn stairs(stair: Block, up: Cell) -> BlockWithProperties {
    let facing = match facing_for_normal(up.0, up.1) {
        "north" => StairFacing::North,
        "south" => StairFacing::South,
        "east" => StairFacing::East,
        _ => StairFacing::West,
    };
    create_stair_with_properties(stair, facing, StairShape::Straight)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::coordinate_system::cartesian::XZBBox;
    use crate::element_processing::building_test_support::{
        bitmap_with_rect, rect_way, test_editor,
    };
    use clap::Parser as _;
    use std::sync::Arc;

    thread_local! {
        /// The kind of entrance every house of a test gets, in place of the kit's.
        pub(super) static KIND: std::cell::Cell<Option<Kind>> =
            const { std::cell::Cell::new(None) };
        /// Where on the map the test's ground begins.
        pub(in super::super) static AT: std::cell::Cell<Cell> =
            const { std::cell::Cell::new((0, 0)) };
    }

    const SIDE: i32 = 70;
    /// North wall of the house, towards the street.
    const WALL: i32 = 30;
    pub(in super::super) const KINDS: [Kind; 10] = [
        Kind::Flush,
        Kind::Hood,
        Kind::Recessed,
        Kind::Steps,
        Kind::Stoop,
        Kind::Raised,
        Kind::Porch,
        Kind::Veranda,
        Kind::SideYard,
        Kind::Portal,
    ];

    #[derive(Clone, Copy, Debug)]
    pub(in super::super) struct Case {
        pub id: u64,
        pub kind: Kind,
        /// How far the ground before the house lies below the ground under it.
        pub drop: i32,
        /// Free cells between the wall and the pavement.
        pub yard: i32,
        /// Length and depth of the house.
        pub size: (i32, i32),
        pub building: &'static str,
        pub interior: bool,
        /// Of the example kits: 0 leaves most to the generator, 1 names yards.
        pub style: u16,
    }

    pub(in super::super) struct Built {
        pub editor: WorldEditor<'static>,
        road: CoordinateBitmap,
        case: Case,
        /// Door cells with the way they look, and the row of the leaf.
        pub doors: Vec<(Cell, Cell, i32)>,
    }

    fn built(case: Case) -> Built {
        built_on(case, &[], false)
    }

    /// The house of a case, with more tags, and with a yard round it where the map's yard land
    /// is given.
    pub(in super::super) fn built_on(case: Case, more: &[(&str, &str)], yards: bool) -> Built {
        KIND.set(Some(case.kind));
        let (ax, az) = AT.get();
        let (x0, z0) = (ax + 20, az + WALL);
        let xz: &'static XZBBox = Box::leak(Box::new(
            XZBBox::rect_from_min_max(ax, az, ax + SIDE, az + SIDE).unwrap(),
        ));
        let street = az + WALL - 1 - case.yard;
        let road = bitmap_with_rect(xz, ax, street - 8, ax + SIDE, street);
        let (l, d) = case.size;
        // A suburb, 1945 to 1990, a house or flats.
        let usage = if case.building == "apartments" {
            Use::Flats
        } else {
            Use::House
        };
        let mark = format!(
            "{} {} {} {}",
            case.style,
            Place::Suburb as u8,
            Age::To1990 as u8,
            usage as u8
        );
        let mut tags = vec![("building", case.building), (TAG, mark.as_str())];
        tags.extend(more);
        let way = rect_way(case.id, x0, z0, x0 + l, z0 + d, &tags);
        let mut editor = test_editor(xz);
        let size = SIDE as usize + 1;
        let heights = (0..=SIDE)
            .map(|z| vec![if z < WALL { 10 - case.drop } else { 10 } as f32; size])
            .collect();
        editor.set_ground(Arc::new(crate::ground::Ground::new_elevation_test(
            heights, size, size,
        )));
        if yards {
            let ends = [(ax, street - 4), (ax + SIDE, street - 4)];
            let mut middle = rect_way(way.id + 1, ax, 0, ax, 0, &[("highway", "residential")]);
            middle.nodes.truncate(2);
            for (node, (x, z)) in middle.nodes.iter_mut().zip(ends) {
                (node.x, node.z) = (x, z);
            }
            let all = [way.clone(), middle].map(ProcessedElement::Way);
            let land = super::super::yards::YardLand::collect(&all, xz, 1.0);
            editor.set_yard_land(Arc::new(land));
        }
        let mut args = vec!["arnis", "--bbox", "1,2,3,4", "--ground-level", "0"];
        if case.interior {
            args.push("--interior");
        }
        let args = Args::parse_from(args);
        // A run's footprints leave the outline out, and yards go by that.
        let rim = i32::from(case.style > 0);
        let none = CoordinateBitmap::new_empty();
        let ctx = BuildingContext {
            flood_fill_cache: &FloodFillCache::new(),
            building_passages: &none,
            rail_passages: crate::element_processing::railways::RailPassages::none(),
            road_mask: &road,
            building_footprints: &bitmap_with_rect(
                xz,
                x0 + rim,
                z0 + rim,
                x0 + l - rim,
                z0 + d - rim,
            ),
            group_members: &Default::default(),
            relation_part_groups: &Default::default(),
            neighbour_heights: no_neighbour_heights(),
            party_tops: no_party_tops(),
            inset_plan: no_inset_plan(),
            row_runs: no_row_runs(),
            interior_uses:
                crate::element_processing::subprocessor::interior::InteriorUseIndex::empty(),
            streets: None,
            eras: None,
            bridge_decks: None,
        };
        generate_buildings(&mut editor, &way, &args, None, None, &ctx, way.id);
        KIND.set(None);

        let mut doors = Vec::new();
        for x in x0 - 2..=x0 + 2 + l {
            for z in z0 - 2..=z0 + d + 2 {
                for y in 5..14 {
                    let Some(block) = editor.get_block_absolute(x, y, z) else {
                        continue;
                    };
                    let state = editor.block_properties_absolute(x, y, z);
                    let word = |k: &str| match state.as_ref()? {
                        Value::Compound(c) => match c.get(k)? {
                            Value::String(s) => Some(s.as_str()),
                            _ => None,
                        },
                        _ => None,
                    };
                    if !block.name().ends_with("_door") || word("half") != Some("lower") {
                        continue;
                    }
                    let n = way_of(word("facing").unwrap());
                    // A room's door has walls of the house on both sides.
                    let out = (x + 4 * n.0, z + 4 * n.1);
                    let indoors =
                        |(x, z): Cell| (x0..=x0 + l).contains(&x) && (z0..=z0 + d).contains(&z);
                    let near = (x + 2 * n.0, z + 2 * n.1);
                    if !indoors(out) && !indoors(near) {
                        doors.push(((x, z), n, y));
                    }
                }
            }
        }
        Built {
            editor,
            road,
            case,
            doors,
        }
    }

    fn way_of(facing: &str) -> Cell {
        match facing {
            "north" => (0, -1),
            "south" => (0, 1),
            "east" => (1, 0),
            _ => (-1, 0),
        }
    }

    impl Built {
        fn block(&self, x: i32, y: i32, z: i32) -> Block {
            match self.editor.get_block_absolute(x, y, z) {
                Some(b) if b != AIR => b,
                _ if self.editor.terrain_level(x, z).is_some_and(|g| y <= g) => DIRT,
                _ => AIR,
            }
        }

        /// Bottom and top of what a player bumps into, for one quarter of a block.
        fn solid(&self, (hx, hz): Cell, y: i32) -> Option<(f64, f64)> {
            let (x, z) = (hx >> 1, hz >> 1);
            let block = self.block(x, y, z);
            let name = block.name();
            if soft(block)
                || block == LIGHT
                || ["_door", "_fence_gate", "_carpet", "_sign"]
                    .iter()
                    .any(|e| name.ends_with(e))
                || matches!(
                    block,
                    CARROTS
                        | POTATOES
                        | BEETROOTS
                        | WHEAT
                        | WHEAT_YOUNG
                        | CARROTS_YOUNG
                        | PUMPKIN_STEM
                        | MELON_STEM
                )
            {
                return None;
            }
            let state = self.editor.block_properties_absolute(x, y, z);
            let is = |k: &str, v: &str| match state.as_ref() {
                Some(Value::Compound(c)) => {
                    matches!(c.get(k), Some(Value::String(s)) if s == v)
                }
                _ => false,
            };
            let base = f64::from(y);
            let (lo, hi) = if name.ends_with("_slab") {
                if is("type", "top") {
                    (0.5, 1.0)
                } else {
                    (0.0, 0.5)
                }
            } else if name.ends_with("_stairs") {
                let up = match state.as_ref() {
                    Some(Value::Compound(c)) => match c.get("facing") {
                        Some(Value::String(s)) => way_of(s),
                        _ => (0, 0),
                    },
                    _ => (0, 0),
                };
                let ((a, b), top) = ((hx & 1, hz & 1), is("half", "top"));
                let high = (up.0 > 0 && a == 1)
                    || (up.0 < 0 && a == 0)
                    || (up.1 > 0 && b == 1)
                    || (up.1 < 0 && b == 0);
                match (high, top) {
                    (true, _) => (0.0, 1.0),
                    (_, true) => (0.5, 1.0),
                    _ => (0.0, 0.5),
                }
            } else if name.ends_with("_trapdoor") {
                if is("open", "true") {
                    return None;
                }
                if is("half", "top") {
                    (0.8, 1.0)
                } else {
                    (0.0, 0.2)
                }
            } else if name.ends_with("_fence") {
                (0.0, 1.5)
            } else {
                (0.0, 1.0)
            };
            Some((base + lo, base + hi))
        }

        fn indoors(&self, (hx, hz): Cell) -> bool {
            let (l, d) = self.case.size;
            (20..=20 + l).contains(&(hx >> 1)) && (WALL..=WALL + d).contains(&(hz >> 1))
        }

        fn fits(&self, cell: Cell, h: f64) -> bool {
            (h as i32 - 2..=h as i32 + 2).all(|y| {
                self.solid(cell, y)
                    .is_none_or(|(lo, hi)| hi <= h + 1e-6 || lo >= h + 1.8 - 1e-6)
            })
        }

        /// Whether a player walks from the open ground to the door without a jump.
        fn reachable(&self, door: &(Cell, Cell, i32)) -> bool {
            self.walk(door, false)
        }

        /// The same from the street, round the house if need be.
        #[allow(clippy::wrong_self_convention)]
        pub(in super::super) fn from_street(&self, door: &(Cell, Cell, i32)) -> bool {
            self.walk(door, true)
        }

        fn walk(&self, &((x, z), n, y): &(Cell, Cell, i32), street: bool) -> bool {
            let mut todo: Vec<(Cell, i32)> = (0..4)
                .map(|i| ((2 * x + (i & 1), 2 * z + (i >> 1)), y * 10))
                .filter(|&(c, h)| self.fits(c, f64::from(h) / 10.0))
                .collect();
            let mut seen: FnvHashSet<(Cell, i32)> = todo.iter().copied().collect();
            while let Some(((hx, hz), h)) = todo.pop() {
                let (dx, dz) = ((hx >> 1) - x, (hz >> 1) - z);
                let there = if street {
                    self.road.contains(hx >> 1, hz >> 1)
                } else {
                    dx * n.0 + dz * n.1 >= 6
                };
                if there {
                    return true;
                }
                for (ax, az) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let c = (hx + ax, hz + az);
                    let (dx, dz) = ((c.0 >> 1) - x, (c.1 >> 1) - z);
                    let far = if street { 60 } else { 8 };
                    let inside = (dx, dz) != (0, 0) && dx * n.0 + dz * n.1 < 1;
                    if dx.abs().max(dz.abs()) > far || (inside && (!street || self.indoors(c))) {
                        continue;
                    }
                    let from = f64::from(h) / 10.0;
                    for row in h / 10 - 3..=h / 10 + 1 {
                        let Some((_, top)) = self.solid(c, row) else {
                            continue;
                        };
                        let at = ((top * 10.0).round() as i32, top.max(from));
                        // The way in climbs `from - top`.
                        if (-0.6..=0.6).contains(&(from - top))
                            && self.fits(c, top)
                            && self.fits(c, at.1)
                            && self.fits((hx, hz), at.1)
                            && seen.insert((c, at.0))
                        {
                            todo.push((c, at.0));
                        }
                    }
                }
            }
            false
        }

        /// Blocks before a door that hang in the air, and those a walker on the pavement meets.
        fn faults(&self, &((x, z), n, row): &(Cell, Cell, i32)) -> Vec<(i32, i32, i32)> {
            let mut out = Vec::new();
            for u in -4..=5 {
                for d in 1..=8 {
                    let (x, z) = (x + n.1.abs() * u + n.0 * d, z + n.0.abs() * u + n.1 * d);
                    // Past the corners the engine hangs its own pipes and boxes.
                    if !(20..=20 + self.case.size.0).contains(&x) {
                        continue;
                    }
                    let ground = self.editor.terrain_level(x, z).unwrap();
                    for y in ground + 1..=row {
                        let full = self.block(x, y, z) != AIR;
                        let road = self.road.contains(x, z) && y <= ground + 2;
                        if full && (road || (y < row && self.block(x, y - 1, z) == AIR)) {
                            out.push((x, y, z));
                        }
                    }
                }
            }
            out
        }
    }

    #[test]
    fn a_door_is_reached_on_foot_over_steps_on_the_ground_and_off_the_road() {
        let sizes = [
            ((9, 8), "house"),
            ((16, 10), "house"),
            ((36, 12), "apartments"),
        ];
        let (mut doors, mut shut, mut faulty) = (0, Vec::new(), Vec::new());
        let mut id = 700_001;
        for kind in KINDS {
            for drop in 0..=2 {
                for yard in [0, 1, 2, 5] {
                    for (size, building) in sizes {
                        id += 7;
                        let case = Case {
                            id,
                            kind,
                            drop,
                            yard,
                            size,
                            building,
                            interior: crate::deterministic_rng::seeded_v2(id).is_multiple_of(2),
                            style: 0,
                        };
                        let b = built(case);
                        for d in &b.doors {
                            doors += 1;
                            if !b.reachable(d) {
                                shut.push((case, *d));
                            }
                            let mut faults = b.faults(d);
                            // A drop of two right on the pavement keeps the engine's stair there.
                            if drop == 2 && yard < 2 {
                                faults.retain(|&(x, _, z)| !b.road.contains(x, z));
                            }
                            if !faults.is_empty() {
                                faulty.push((case, *d, faults));
                            }
                        }
                    }
                }
            }
        }
        assert!(doors > 300, "{doors} doors");
        assert!(
            shut.is_empty() && faulty.is_empty(),
            "of {doors} doors {} shut, {} with faults\n{shut:?}\n{faulty:?}",
            shut.len(),
            faulty.len()
        );
    }

    #[test]
    fn the_kinds_show() {
        let shows = |kind, test: &dyn Fn(&Built) -> bool| {
            (0..12)
                .filter(|i| {
                    test(&built(Case {
                        id: 900 + i,
                        kind,
                        drop: 0,
                        yard: 6,
                        size: (16, 10),
                        building: "house",
                        interior: false,
                        style: 0,
                    }))
                })
                .count()
        };
        let row = |b: &Built| b.doors.first().map_or(0, |d| d.2);
        assert!(shows(Kind::Stoop, &|b| row(b) == 13) >= 10);
        let raised = shows(Kind::Steps, &|b| row(b) > 11);
        assert!((2..11).contains(&raised), "{raised} of 12 stand higher");
        assert!(
            shows(Kind::Recessed, &|b| b
                .doors
                .iter()
                .any(|d| d.0 .1 == WALL + 1))
                >= 8
        );
        assert!(shows(Kind::SideYard, &|b| b.doors.iter().any(|d| d.1 .0 != 0)) >= 8);
        let posts = |b: &Built| {
            (15..45).any(|x| (WALL - 4..WALL).any(|z| b.block(x, 12, z).name().ends_with("_fence")))
        };
        assert!(shows(Kind::Porch, &posts) >= 8);
        assert!(shows(Kind::Veranda, &posts) >= 8);
    }

    #[test]
    fn a_house_out_of_use_or_unfinished_is_not_raised() {
        let rows = |more: &[(&str, &str)]| -> Vec<i32> {
            (0..12)
                .flat_map(|i| {
                    let case = Case {
                        id: 900 + i,
                        kind: Kind::Stoop,
                        drop: 0,
                        yard: 6,
                        size: (16, 10),
                        building: "house",
                        interior: false,
                        style: 0,
                    };
                    let b = built_on(case, more, false);
                    b.doors.iter().map(|d| d.2).collect::<Vec<_>>()
                })
                .collect()
        };
        assert!(rows(&[]).iter().any(|&y| y > 11));
        let conditions = [
            ("disused:building", BuildingCondition::Disused),
            ("abandoned:building", BuildingCondition::Abandoned),
            ("ruins:building", BuildingCondition::Ruined),
            ("construction:building", BuildingCondition::Construction),
        ];
        for (key, condition) in conditions {
            let tags = HashMap::from([(key.to_string(), "house".to_string())]);
            assert_eq!(BuildingCondition::from_tags(&tags), condition);
            let rows = rows(&[(key, "house")]);
            assert!(rows.iter().all(|&y| y == 11), "{key}: {rows:?}");
        }
    }
}
