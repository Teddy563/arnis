//! Hedges and fences round the grounds of schools, libraries and other large buildings.
//!
//! The line runs just inside the mapped grounds, or a few blocks round a building that has none,
//! and one block back from any street, so the pavement stays free. It is worked out once from the
//! whole element list and shared masks, so a job in pieces draws the same cells.

use super::yards::YardLand;
use crate::block_definitions::*;
use crate::coordinate_system::cartesian::XZBBox;
use crate::element_processing::connected_blocks::place_connected;
use crate::element_processing::landuse::area_spans;
use crate::floodfill_cache::CoordinateBitmap;
use crate::osm_parser::ProcessedElement;
use crate::world_editor::WorldEditor;
use fnv::FnvHashSet;
use std::collections::{HashMap, VecDeque};

/// What kind of place the grounds belong to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    School,
    Kindergarten,
    Campus,
    /// Library, town hall, court, museum.
    Civic,
    Health,
    Church,
    /// Embassy and barracks.
    Secure,
    /// Large offices and hotels.
    Business,
}

/// The line round a place.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Line {
    None,
    /// A hedge so high.
    Hedge(u8),
    /// Metal railing or mesh so high.
    Bars(u8),
    /// A low wall with a railing on it.
    WallBars,
    /// A low wall with a hedge on it.
    WallHedge,
    /// A metal fence with a hedge behind.
    BarsHedge,
    /// A solid wall so high.
    Wall(u8),
}

/// The line by country and kind; the reason stands with each group.
fn line_for(country: Option<&str>, kind: Kind) -> Line {
    use Kind as K;
    use Line as L;
    let c = country.unwrap_or("");
    let is = |list: &str| !c.is_empty() && list.split(' ').any(|x| x == c);
    if is("US CA") {
        // Chain link with a hedge behind at schools, open lawns before churches and offices.
        return match kind {
            K::School | K::Kindergarten => L::BarsHedge,
            K::Secure => L::Bars(2),
            K::Health | K::Campus | K::Civic => L::Hedge(1),
            K::Church | K::Business => L::None,
        };
    }
    if is("AU NZ GB IE") {
        // Steel railings round schools with a hedge behind, low walls and hedges round the rest.
        return match kind {
            K::School | K::Kindergarten => L::BarsHedge,
            K::Secure => L::Bars(2),
            K::Church => L::WallHedge,
            K::Health => L::Hedge(1),
            K::Civic | K::Campus => L::Hedge(1),
            K::Business => L::None,
        };
    }
    if is("DE AT CH LI LU NL BE DK SE NO FI IS EE LV LT PL CZ SK HU SI HR") {
        // Clipped hedges, with mesh behind where children must stay in.
        return match kind {
            K::Kindergarten => L::BarsHedge,
            K::School => L::Hedge(2),
            K::Secure => L::Bars(2),
            K::Church => L::WallHedge,
            K::Health | K::Campus | K::Civic | K::Business => L::Hedge(1),
        };
    }
    if is("JP KR CN TW HK MO") {
        // Mesh fences and clipped rows.
        return match kind {
            K::School | K::Kindergarten => L::BarsHedge,
            K::Secure => L::Bars(2),
            K::Church => L::None,
            K::Health | K::Campus | K::Civic | K::Business => L::Hedge(1),
        };
    }
    if is("MA DZ TN LY EG SA AE QA KW OM BH YE JO LB SY IQ IR IL PS IN PK BD LK NP AF") {
        // High walls round schools and the like.
        return match kind {
            K::School | K::Kindergarten | K::Secure | K::Campus => L::Wall(2),
            K::Church | K::Health => L::WallBars,
            K::Civic | K::Business => L::Hedge(1),
        };
    }
    if is("FR IT ES PT GR CY MT") {
        // Low wall and grille, planted behind at schools.
        return match kind {
            K::School | K::Kindergarten => L::BarsHedge,
            K::Health | K::Secure | K::Campus => L::WallBars,
            K::Church | K::Civic | K::Business => L::Hedge(1),
        };
    }
    // Eastern Europe, Latin America, Africa and the rest: a metal fence with a hedge behind
    // round children, metal on a low wall round what has a gate, a low hedge at libraries and
    // town halls.
    match kind {
        K::School | K::Kindergarten => L::BarsHedge,
        K::Health | K::Secure | K::Church => L::WallBars,
        K::Campus | K::Civic | K::Business => L::Hedge(1),
    }
}

/// What a building or grounds is, by its tags.
fn kind_of(tags: &HashMap<String, String>) -> Option<Kind> {
    let get = |k: &str| tags.get(k).map_or("", String::as_str);
    let found = match get("amenity") {
        "school" | "college" => Some(Kind::School),
        "kindergarten" => Some(Kind::Kindergarten),
        "university" => Some(Kind::Campus),
        "library" | "townhall" | "courthouse" | "arts_centre" => Some(Kind::Civic),
        "hospital" | "clinic" => Some(Kind::Health),
        "place_of_worship" if matches!(get("religion"), "" | "christian") => Some(Kind::Church),
        "embassy" | "barracks" => Some(Kind::Secure),
        _ => None,
    };
    found.or_else(|| {
        match (get("tourism"), get("office"), get("military")) {
            ("museum", ..) => Some(Kind::Civic),
            ("hotel", ..) => Some(Kind::Business),
            (_, "diplomatic", _) | (_, _, "barracks") => Some(Kind::Secure),
            (_, "government", _) => Some(Kind::Civic),
            _ => None,
        }
        .or_else(|| match get("building") {
            "school" => Some(Kind::School),
            "kindergarten" => Some(Kind::Kindergarten),
            "university" | "college" => Some(Kind::Campus),
            "library" | "museum" | "government" | "civic" | "townhall" => Some(Kind::Civic),
            "hospital" => Some(Kind::Health),
            "church" | "cathedral" => Some(Kind::Church),
            "office" | "hotel" => Some(Kind::Business),
            _ => None,
        })
    })
}

/// Offices and hotels below this, in m², are no large building.
const LARGE_M2: usize = 500;
/// Churches below this, in m², are chapels and stand open.
const CHAPEL_M2: usize = 80;
/// The box round a site that is still worth working through, in cells.
const MAX_CELLS: usize = 1_000_000;
/// No line this near a mapped fence, wall or hedge.
const MAPPED_REACH: i32 = 3;
/// Fewer cells in a row than this is not a line.
const SHORTEST: usize = 6;

/// One cell of a line.
#[derive(Clone, Copy)]
struct Piece {
    cell: (i32, i32),
    line: Line,
    /// Way or relation, for the hedge's leaf.
    key: u64,
    /// The end of a run, beside a gate or a wall.
    end: bool,
}

/// What the grounds stand among.
pub(crate) struct Around<'a> {
    pub footprints: &'a CoordinateBitmap,
    /// Every road, path and track.
    pub roads: &'a CoordinateBitmap,
    /// Streets and squares, not footways.
    pub streets: &'a CoordinateBitmap,
    pub sealed: &'a CoordinateBitmap,
    pub water: &'a CoordinateBitmap,
    /// Mapped fences, and land that is built on.
    pub yards: &'a YardLand,
}

pub(crate) struct Grounds {
    pieces: Vec<Piece>,
}

/// Cells of the box round one site.
struct Grid {
    x0: i32,
    z0: i32,
    w: i32,
    h: i32,
}

impl Grid {
    fn len(&self) -> usize {
        (self.w * self.h) as usize
    }

    fn at(&self, x: i32, z: i32) -> Option<usize> {
        let (dx, dz) = (x - self.x0, z - self.z0);
        ((0..self.w).contains(&dx) && (0..self.h).contains(&dz))
            .then(|| (dz * self.w + dx) as usize)
    }

    fn cell(&self, i: usize) -> (i32, i32) {
        (self.x0 + i as i32 % self.w, self.z0 + i as i32 / self.w)
    }

    fn mask(&self, of: impl Fn(i32, i32) -> bool) -> Vec<bool> {
        (0..self.len())
            .map(|i| {
                let (x, z) = self.cell(i);
                of(x, z)
            })
            .collect()
    }

    /// Cells within `r` of a set one, corners included.
    fn grown(&self, set: &[bool], r: i32) -> Vec<bool> {
        let (w, h, r) = (self.w as usize, self.h as usize, r as usize);
        let mut row = vec![false; set.len()];
        for i in (0..set.len()).filter(|&i| set[i]) {
            let x = i % w;
            row[i - x.min(r)..=i + (w - 1 - x).min(r)].fill(true);
        }
        let mut out = vec![false; set.len()];
        for i in (0..row.len()).filter(|&i| row[i]) {
            for z in (i / w).saturating_sub(r)..=(i / w + r).min(h - 1) {
                out[z * w + i % w] = true;
            }
        }
        out
    }

    /// The cells beside one, straight only.
    fn beside(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        let (x, z) = self.cell(i);
        [(1, 0), (0, 1), (-1, 0), (0, -1)]
            .into_iter()
            .filter_map(move |(a, b)| self.at(x + a, z + b))
    }

    /// Steps from the `start` cells over those not `blocked`, and the cell each was reached from.
    fn walk(&self, start: &[bool], blocked: &[bool]) -> Vec<Option<usize>> {
        let mut from = vec![None; self.len()];
        let mut queue = VecDeque::new();
        for i in (0..self.len()).filter(|&i| start[i] && !blocked[i]) {
            from[i] = Some(i);
            queue.push_back(i);
        }
        while let Some(i) = queue.pop_front() {
            for n in self.beside(i) {
                if from[n].is_none() && !blocked[n] {
                    from[n] = Some(i);
                    queue.push_back(n);
                }
            }
        }
        from
    }
}

struct Site<'a> {
    element: &'a ProcessedElement,
    kind: Kind,
    /// Its building alone is mapped.
    alone: bool,
}

/// The cells of an area element, its outline among them.
fn cells_of(element: &ProcessedElement, bbox: &XZBBox) -> Vec<(i32, i32)> {
    let mut cells = Vec::new();
    area_spans(
        std::slice::from_ref(element),
        bbox,
        |_, _| true,
        |x0, x1, z| cells.extend((x0..=x1).map(|x| (x, z))),
    );
    cells
}

/// The kind of a point inside a plain public building; flats and shops stay as they are.
fn hosted(
    element: &ProcessedElement,
    points: &[((i32, i32), Kind)],
    bbox: &XZBBox,
) -> Option<Kind> {
    let plain = element.tags().get("building")?;
    let ProcessedElement::Way(way) = element else {
        return None;
    };
    if !matches!(plain.as_str(), "yes" | "public") || way.tags.contains_key("shop") {
        return None;
    }
    let xs = way.nodes.iter().map(|n| n.x);
    let zs = way.nodes.iter().map(|n| n.z);
    let (x0, x1) = (xs.clone().min()?, xs.max()?);
    let (z0, z1) = (zs.clone().min()?, zs.max()?);
    let near: Vec<_> = points
        .iter()
        .filter(|((x, z), _)| (x0..=x1).contains(x) && (z0..=z1).contains(z))
        .collect();
    if near.is_empty() {
        return None;
    }
    let cells: FnvHashSet<(i32, i32)> = cells_of(element, bbox).into_iter().collect();
    near.iter()
        .find(|(c, _)| cells.contains(c))
        .map(|&&(_, k)| k)
}

impl Grounds {
    pub(crate) fn collect(
        elements: &[ProcessedElement],
        bbox: &XZBBox,
        scale: f64,
        around: &Around,
        country: &dyn Fn(i32, i32) -> Option<&'static str>,
    ) -> Self {
        let mut pieces = Vec::new();
        if scale < 0.7 {
            return Self { pieces };
        }
        // A school or kindergarten is often only a point in a building nobody called one.
        let points: Vec<((i32, i32), Kind)> = elements
            .iter()
            .filter_map(|e| match e {
                ProcessedElement::Node(n) => Some(((n.x, n.z), kind_of(e.tags())?)),
                _ => None,
            })
            .filter(|(_, k)| matches!(k, Kind::School | Kind::Kindergarten))
            .collect();
        let mut sites: Vec<Site> = elements
            .iter()
            .filter(|e| !matches!(e, ProcessedElement::Node(_)))
            .filter(|e| !e.tags().contains_key("building:part"))
            .filter_map(|element| {
                let tags = element.tags();
                let kind = kind_of(tags).or_else(|| hosted(element, &points, bbox))?;
                Some(Site {
                    element,
                    kind,
                    alone: tags.contains_key("building"),
                })
            })
            .collect();
        // Grounds first, then by id: what an earlier site drew, a later one leaves alone.
        sites.sort_by_key(|s| (s.alone, s.element.id()));
        // Land inside mapped grounds; a building there needs no line of its own.
        let mut grounds = FnvHashSet::default();
        let mut drawn: FnvHashSet<(i32, i32)> = FnvHashSet::default();
        for site in &sites {
            let cells = cells_of(site.element, bbox);
            let Some(&first) = cells.first() else {
                continue;
            };
            if site.alone {
                let large = match site.kind {
                    Kind::Business => LARGE_M2,
                    Kind::Church => CHAPEL_M2,
                    _ => 0,
                };
                if (cells.len() as f64) < large as f64 * scale * scale
                    || cells.iter().any(|c| grounds.contains(c))
                {
                    continue;
                }
            } else {
                grounds.extend(cells.iter().copied());
            }
            let line = line_for(country(first.0, first.1), site.kind);
            if line == Line::None {
                continue;
            }
            lay_out(site, &cells, line, bbox, around, &mut drawn, &mut pieces);
        }
        pieces.retain(|p| drawn.contains(&p.cell));
        Self { pieces }
    }

    /// Draws the cells of this piece of the world.
    pub(crate) fn draw(&self, editor: &mut WorldEditor, (x0, x1, z0, z1): (i32, i32, i32, i32)) {
        let desert = matches!(
            editor.climate(),
            crate::climate::Climate::HotDesert | crate::climate::Climate::ColdDesert
        );
        // A yard's fence, and any other that stood before these lines, wins like a mapped one.
        // The gap it leaves also keeps the two from shutting a way between them.
        let beside = |(x, z): (i32, i32)| {
            let r = MAPPED_REACH;
            (-r..=r).any(|a| (-r..=r).any(|b| editor.is_barrier(x + a, z + b)))
        };
        let left: FnvHashSet<(i32, i32)> = self
            .pieces
            .iter()
            .map(|p| p.cell)
            .filter(|c| (x0 - 8..=x1 + 8).contains(&c.0) && (z0 - 8..=z1 + 8).contains(&c.1))
            .filter(|&c| !beside(c))
            .collect();
        // What a standing fence leaves of a line must still read as one, not as stubs.
        let long = |from: (i32, i32)| {
            let mut run = vec![from];
            let mut i = 0;
            while i < run.len() && run.len() < SHORTEST {
                let (x, z) = run[i];
                for n in (-1..=1).flat_map(|a| (-1..=1).map(move |b| (x + a, z + b))) {
                    if left.contains(&n) && !run.contains(&n) {
                        run.push(n);
                    }
                }
                i += 1;
            }
            run.len() >= SHORTEST
        };
        let here: Vec<&Piece> = self
            .pieces
            .iter()
            .filter(|p| (x0..=x1).contains(&p.cell.0) && (z0..=z1).contains(&p.cell.1))
            .filter(|p| left.contains(&p.cell) && long(p.cell))
            .collect();
        let at: FnvHashSet<(i32, i32)> = self.pieces.iter().map(|p| p.cell).collect();
        for piece in here {
            let (x, z) = piece.cell;
            let ground = editor.get_absolute_y(x, 0, z);
            if editor.surface_is_sealed(x, z)
                || editor.water_at(x, z)
                || editor.is_lc_water(x, z)
                || editor.in_door_way(x, z)
                || editor.block_exists_absolute(x, ground + 1, z)
            {
                continue;
            }
            // Where there are no hedges, what is left is wall or railing.
            let leaf = match editor.nature() {
                _ if desert => None,
                Some(_) => crate::nature_region::plants::hedge(editor, x, z, piece.key),
                None => Some(OAK_LEAVES),
            };
            let rows = rows(piece.line, leaf, piece.end);
            if rows.is_empty() {
                continue;
            }
            // At a step in the ground the line reaches up to its neighbour, or a gap shows.
            let step = [(1, 0), (0, 1), (-1, 0), (0, -1)]
                .iter()
                .map(|d| (x + d.0, z + d.1))
                .filter(|n| at.contains(n))
                .map(|n| editor.get_absolute_y(n.0, 0, n.1) - ground)
                .max()
                .unwrap_or(0)
                .clamp(0, 1);
            if Some(rows[0]) == leaf {
                editor.set_block_absolute(GRASS_BLOCK, x, ground, z, None, None);
            }
            if leaf.is_some_and(|l| rows.contains(&l)) {
                editor.register_hedge(x, z);
            }
            editor.register_barrier(x, z);
            let column = std::iter::repeat_n(rows[0], step as usize).chain(rows.iter().copied());
            for (y, block) in (ground + 1..).zip(column) {
                if Some(block) == leaf {
                    editor.set_block_absolute(block, x, y, z, None, None);
                } else {
                    place_connected(editor, block, x, y, z);
                }
            }
        }
    }
}

/// The blocks of one cell from the ground up. `end` makes a pier of a fence's last cell.
fn rows(line: Line, leaf: Option<Block>, end: bool) -> Vec<Block> {
    let pier = [STONE_BRICK_WALL, STONE_BRICK_WALL];
    match line {
        Line::None => Vec::new(),
        Line::Hedge(h) => leaf.map_or_else(Vec::new, |l| vec![l; h as usize]),
        Line::Bars(_) | Line::WallBars if end => pier.to_vec(),
        Line::Bars(h) => vec![IRON_BARS; h as usize],
        Line::WallBars => vec![STONE_BRICK_WALL, IRON_BARS],
        Line::WallHedge => std::iter::once(STONE_BRICK_WALL).chain(leaf).collect(),
        // The fence of the two rows; the hedge behind is its own piece.
        Line::BarsHedge => vec![IRON_BARS, IRON_BARS],
        Line::Wall(h) => vec![STONE_BRICKS; h as usize],
    }
}

/// Works out one site's cells and leaves them in `pieces`.
#[allow(clippy::needless_range_loop)]
fn lay_out(
    site: &Site,
    cells: &[(i32, i32)],
    line: Line,
    bbox: &XZBBox,
    around: &Around,
    drawn: &mut FnvHashSet<(i32, i32)>,
    pieces: &mut Vec<Piece>,
) {
    // How far out a lone building's line runs: 4 to 6 blocks.
    let out = 4 + (crate::deterministic_rng::seeded_v2(site.element.id()) % 3) as i32;
    // Room round the site, or a way that leads far round would not count.
    let pad = 32;
    let (mut lo, mut hi) = (cells[0], cells[0]);
    for &(x, z) in cells {
        lo = (lo.0.min(x), lo.1.min(z));
        hi = (hi.0.max(x), hi.1.max(z));
    }
    let g = Grid {
        x0: lo.0 - pad,
        z0: lo.1 - pad,
        w: hi.0 - lo.0 + 2 * pad + 1,
        h: hi.1 - lo.1 + 2 * pad + 1,
    };
    if g.len() > MAX_CELLS {
        return;
    }
    let footprint = g.mask(|x, z| around.footprints.contains(x, z));
    let road = g.mask(|x, z| around.roads.contains(x, z));
    let street = g.mask(|x, z| around.streets.contains(x, z));
    let water = g.mask(|x, z| around.water.contains(x, z));
    let mapped = g.mask(|x, z| around.yards.barriers.contains(x, z));
    let mut own = vec![false; g.len()];
    for &(x, z) in cells {
        if let Some(i) = g.at(x, z) {
            own[i] = true;
        }
    }
    let inside = if site.alone {
        // The land round the building that is nearer to it than to any other.
        let mut label = vec![0u8; g.len()];
        let mut queue = VecDeque::new();
        for (is, mark) in [(false, 2u8), (true, 1)] {
            for i in (0..g.len()).filter(|&i| footprint[i] && own[i] == is) {
                label[i] = mark;
                queue.push_back((i, 0));
            }
        }
        while let Some((i, d)) = queue.pop_front() {
            if d == out {
                continue;
            }
            let (x, z) = g.cell(i);
            for (a, b) in [-1, 0, 1].iter().flat_map(|&a| [-1, 0, 1].map(|b| (a, b))) {
                if let Some(n) = g.at(x + a, z + b).filter(|&n| label[n] == 0) {
                    label[n] = label[i];
                    queue.push_back((n, d + 1));
                }
            }
        }
        (0..g.len()).map(|i| label[i] == 1).collect()
    } else {
        own.clone()
    };
    // What the line stands back from: the land outside, streets, and roads along the edge.
    let outside: Vec<bool> = inside.iter().map(|&i| !i).collect();
    let near_edge = g.grown(&outside, 3);
    let edge_road: Vec<bool> = (0..g.len()).map(|i| road[i] && near_edge[i]).collect();
    let back: Vec<bool> = (0..g.len()).map(|i| street[i] || edge_road[i]).collect();
    let back = g.grown(&back, 1);
    let core: Vec<bool> = (0..g.len()).map(|i| inside[i] && !back[i]).collect();
    let not_core: Vec<bool> = core.iter().map(|&c| !c).collect();
    let ring = g.grown(&not_core, 1);

    let walls_near = g.grown(&footprint, 1);
    let roads_near = g.grown(&road, 1);
    let mapped_near = g.grown(&mapped, MAPPED_REACH);
    let free = |i: usize| {
        let (x, z) = g.cell(i);
        !walls_near[i]
            && !roads_near[i]
            && !mapped_near[i]
            && !water[i]
            && !around.sealed.contains(x, z)
            && !around.yards.taken.contains(x, z)
            && x > bbox.min_x() + 1
            && x < bbox.max_x() - 1
            && z > bbox.min_z() + 1
            && z < bbox.max_z() - 1
            && !(-2..=2).any(|a| (-2..=2).any(|b| drawn.contains(&(x + a, z + b))))
    };
    let mut fence: Vec<bool> = (0..g.len())
        .map(|i| core[i] && ring[i] && free(i))
        .collect();
    // The hedge behind a fence stands one cell further in.
    let mut behind: Vec<bool> = (0..g.len())
        .map(|i| {
            line == Line::BarsHedge
                && core[i]
                && !ring[i]
                && g.beside(i).any(|n| fence[n])
                && free(i)
        })
        .collect();

    // Gates: on the way from the street to every building here.
    let solid: Vec<bool> = (0..g.len())
        .map(|i| footprint[i] || water[i] || mapped[i])
        .collect();
    let mut start: Vec<bool> = street.clone();
    if !start.contains(&true) {
        start = road.clone();
    }
    // Without a road in the box its border stands for the street.
    if !start.contains(&true) {
        start = (0..g.len())
            .map(|i| {
                let (x, z) = g.cell(i);
                x == g.x0 || z == g.z0 || x == g.x0 + g.w - 1 || z == g.z0 + g.h - 1
            })
            .collect();
    }
    let from = g.walk(&start, &solid);
    let mut open = vec![false; g.len()];
    let mut seen = vec![false; g.len()];
    for first in 0..g.len() {
        if seen[first] || !footprint[first] || !inside[first] {
            continue;
        }
        // One building, and the free cells along its walls.
        let mut stack = vec![first];
        let mut beside = Vec::new();
        seen[first] = true;
        while let Some(i) = stack.pop() {
            for n in g.beside(i) {
                if !footprint[n] {
                    beside.push(n);
                } else if !seen[n] {
                    seen[n] = true;
                    stack.push(n);
                }
            }
        }
        // The side nearest the street, where a main door is taken to be.
        let steps = |mut i: usize| {
            let mut n = 0;
            while let Some(p) = from[i].filter(|&p| p != i) {
                i = p;
                n += 1;
            }
            n
        };
        let Some(&near) = beside
            .iter()
            .filter(|&&i| from[i].is_some())
            .min_by_key(|&&i| (steps(i), i))
        else {
            continue;
        };
        let mut i = near;
        while let Some(p) = from[i].filter(|&p| p != i) {
            open[i] = true;
            i = p;
        }
    }
    let gates = g.grown(&open, 1);
    // Lines of earlier sites close ways too, and open like this one's.
    let mut prior = g.mask(|x, z| drawn.contains(&(x, z)));
    for i in 0..g.len() {
        fence[i] &= !gates[i];
        behind[i] &= !gates[i];
        prior[i] &= !gates[i];
    }
    // Whatever could be walked to before must still be: open where the line shuts it off.
    loop {
        let blocked: Vec<bool> = (0..g.len())
            .map(|i| solid[i] || fence[i] || behind[i] || prior[i])
            .collect();
        let now = g.walk(&start, &blocked);
        // Only the cells along walls matter, where the doors are.
        let shut = |&i: &usize| {
            from[i].is_some()
                && !blocked[i]
                && now[i].is_none()
                && g.beside(i).any(|n| footprint[n])
        };
        let Some(mut i) = (0..g.len()).find(shut) else {
            break;
        };
        let mut hole = vec![false; g.len()];
        while let Some(p) = from[i].filter(|&p| p != i) {
            hole[i] = true;
            i = p;
        }
        let hole = g.grown(&hole, 1);
        let mut any = false;
        for i in 0..g.len() {
            any |= hole[i] && (fence[i] || behind[i] || prior[i]);
            fence[i] &= !hole[i];
            behind[i] &= !hole[i];
            prior[i] &= !hole[i];
        }
        if !any {
            break;
        }
    }
    for i in 0..g.len() {
        let (x, z) = g.cell(i);
        if !prior[i] {
            drawn.remove(&(x, z));
        }
    }
    // A short stub on its own is no fence.
    let mut seen = vec![false; g.len()];
    for first in 0..g.len() {
        if seen[first] || !fence[first] {
            continue;
        }
        let mut run = vec![first];
        seen[first] = true;
        let mut k = 0;
        while k < run.len() {
            let (x, z) = g.cell(run[k]);
            k += 1;
            for (a, b) in [-1, 0, 1].iter().flat_map(|&a| [-1, 0, 1].map(|b| (a, b))) {
                if let Some(n) = g.at(x + a, z + b).filter(|&n| fence[n] && !seen[n]) {
                    seen[n] = true;
                    run.push(n);
                }
            }
        }
        if run.len() < SHORTEST {
            run.iter().for_each(|&i| fence[i] = false);
        }
    }
    let key = site.element.id();
    for i in 0..g.len() {
        let line = match (fence[i], behind[i]) {
            (true, _) => line,
            (_, true) => Line::Hedge(2),
            _ => continue,
        };
        let cell = g.cell(i);
        let end = fence[i] && g.beside(i).filter(|&n| fence[n]).count() < 2;
        drawn.insert(cell);
        pieces.push(Piece {
            cell,
            line,
            key,
            end,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::osm_parser::{ProcessedNode, ProcessedWay};

    fn square(
        id: u64,
        tags: &[(&str, &str)],
        (x0, z0): (i32, i32),
        (x1, z1): (i32, i32),
    ) -> ProcessedElement {
        let nodes = [(x0, z0), (x1, z0), (x1, z1), (x0, z1), (x0, z0)]
            .iter()
            .enumerate()
            .map(|(i, &(x, z))| ProcessedNode {
                id: id * 10 + (i % 4) as u64,
                tags: Default::default(),
                x,
                z,
            })
            .collect();
        ProcessedElement::Way(ProcessedWay {
            id,
            nodes,
            tags: tags
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        })
    }

    /// The map of a test: a street along z = 90, the buildings' cells as footprints.
    struct Town {
        bbox: XZBBox,
        footprints: CoordinateBitmap,
        roads: CoordinateBitmap,
        streets: CoordinateBitmap,
        none: CoordinateBitmap,
        yards: YardLand,
        elements: Vec<ProcessedElement>,
    }

    fn town(elements: Vec<ProcessedElement>) -> Town {
        let bbox = XZBBox::rect_from_min_max(0, 0, 127, 127).unwrap();
        let mut footprints = CoordinateBitmap::new(&bbox);
        for e in elements
            .iter()
            .filter(|e| e.tags().contains_key("building"))
        {
            for (x, z) in cells_of(e, &bbox) {
                footprints.set(x, z);
            }
        }
        let mut streets = CoordinateBitmap::new(&bbox);
        for x in 0..128 {
            (88..=92).for_each(|z| streets.set(x, z));
        }
        Town {
            footprints,
            roads: streets.clone(),
            streets,
            none: CoordinateBitmap::new(&bbox),
            yards: YardLand::collect(&elements, &bbox, 1.0),
            elements,
            bbox,
        }
    }

    impl Town {
        fn lines(&self, country: &'static str) -> Grounds {
            let around = Around {
                footprints: &self.footprints,
                roads: &self.roads,
                streets: &self.streets,
                sealed: &self.roads,
                water: &self.none,
                yards: &self.yards,
            };
            Grounds::collect(&self.elements, &self.bbox, 1.0, &around, &|_, _| {
                Some(country)
            })
        }

        /// Cells along walls that cannot be walked to from the street.
        fn shut(&self, grounds: &Grounds) -> usize {
            let line: FnvHashSet<(i32, i32)> = grounds.pieces.iter().map(|p| p.cell).collect();
            let g = Grid {
                x0: 0,
                z0: 0,
                w: 128,
                h: 128,
            };
            let solid = g.mask(|x, z| self.footprints.contains(x, z) || line.contains(&(x, z)));
            let from = g.walk(&g.mask(|x, z| self.streets.contains(x, z)), &solid);
            let wall = g.mask(|x, z| self.footprints.contains(x, z));
            (0..g.len())
                .filter(|&i| !solid[i] && from[i].is_none() && g.beside(i).any(|n| wall[n]))
                .count()
        }
    }

    fn school() -> Town {
        town(vec![
            square(1, &[("amenity", "school")], (20, 20), (90, 87)),
            square(2, &[("building", "school")], (35, 35), (70, 55)),
        ])
    }

    #[test]
    fn a_school_is_fenced_off_the_pavement_with_a_way_to_every_wall() {
        let town = school();
        let grounds = town.lines("RO");
        assert!(grounds.pieces.len() > 150, "{}", grounds.pieces.len());
        for p in &grounds.pieces {
            let (x, z) = p.cell;
            assert!((20..=90).contains(&x) && (20..=87).contains(&z), "{x} {z}");
            // The street starts at 88: one block of pavement and no more lies between.
            assert!(z <= 86, "{x} {z}");
            assert!(
                !(34..=71).contains(&x) || !(34..=56).contains(&z),
                "{x} {z} at the wall"
            );
        }
        assert_eq!(town.shut(&grounds), 0);
        // A gate toward the street: the south side is not whole.
        let south = grounds.pieces.iter().filter(|p| p.cell.1 == 86).count();
        assert!((40..=68).contains(&south), "{south}");
    }

    #[test]
    fn a_lone_library_gets_a_line_round_it() {
        let town = town(vec![
            square(
                1,
                &[("building", "yes"), ("amenity", "library")],
                (40, 40),
                (60, 60),
            ),
            square(2, &[("building", "house")], (70, 40), (80, 60)),
        ]);
        let grounds = town.lines("RO");
        assert!(!grounds.pieces.is_empty());
        for p in &grounds.pieces {
            let (x, z) = p.cell;
            assert!(
                !(39..=61).contains(&x) || !(39..=61).contains(&z),
                "{x} {z} at the wall"
            );
            assert!(x <= 65, "{x} {z} is the neighbour's");
        }
        assert_eq!(town.shut(&grounds), 0);
    }

    #[test]
    fn no_second_line_beside_a_mapped_fence() {
        let mut elements = school().elements;
        elements.push(square(3, &[("barrier", "fence")], (21, 21), (89, 86)));
        assert!(town(elements).lines("RO").pieces.is_empty());
    }

    #[test]
    fn schools_and_libraries_have_hedges_and_hedges_need_leaves() {
        for c in "RO US GB DE JP FR BR ZA AU".split(' ') {
            for k in [Kind::Kindergarten, Kind::School] {
                let line = line_for(Some(c), k);
                assert!(matches!(line, Line::BarsHedge | Line::Hedge(2)), "{c}");
            }
            assert_eq!(line_for(Some(c), Kind::Civic), Line::Hedge(1), "{c}");
        }
        assert_eq!(line_for(Some("EG"), Kind::School), Line::Wall(2));
        assert!(rows(Line::Hedge(2), None, false).is_empty());
        assert_eq!(
            rows(Line::Hedge(2), Some(OAK_LEAVES), false),
            [OAK_LEAVES; 2]
        );
    }
}
