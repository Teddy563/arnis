//! The live map's own drawing of the area: calm flat colours from the game's map palette,
//! streets light, main streets wider, buildings with an edge, and a few street names.
//! Mini Earth keeps the block colours of the land under its streets and names its places.
//! Without street or building data there is no sketch and the maps show the block colours.

use crate::coordinate_system::cartesian::XZBBox;
use crate::map_item_palette::nearest_map_color;
use crate::osm_parser::{ProcessedElement, ProcessedMemberRole, ProcessedWay};
use crate::villages::MapName;
use std::collections::{BTreeMap, HashMap};

const EMPTY: u8 = 0;
const SQUARE: u8 = 1;
const BUILDING: u8 = 2;
const STREET: u8 = 3;
const MAIN: u8 = 4;

/// Cells of the sketch each way at most; past it a cell is several blocks.
const MOST_CELLS: i32 = 4096;
/// A street is named once in each square of this many blocks.
const NAME_EVERY: i32 = 128;
/// Names on one picture of 128 x 128 pixels at most.
const NAMES_A_MAP: usize = 5;
/// Places of a Mini Earth are sparser than streets and each is worth knowing.
const PLACES_A_MAP: usize = 9;

// Exact shades of the game's map palette.
const LAND: (u8, u8, u8) = (180, 177, 172);
const GREEN: (u8, u8, u8) = (127, 178, 56);
const WATER: (u8, u8, u8) = (64, 110, 220);
const PATH_C: (u8, u8, u8) = (220, 217, 211);
const BUILDING_C: (u8, u8, u8) = (209, 177, 161);
const EDGE_C: (u8, u8, u8) = (147, 124, 113);
const STREET_C: (u8, u8, u8) = (255, 252, 245);
const MAIN_C: (u8, u8, u8) = (247, 233, 163);
const MAIN_EDGE_C: (u8, u8, u8) = (186, 133, 36);
const INK: (u8, u8, u8) = (25, 25, 25);
const PAPER: (u8, u8, u8) = (255, 255, 255);

pub struct Sketch {
    area: XZBBox,
    cell: i32,
    w: i32,
    h: i32,
    cells: Vec<u8>,
    /// Open ground keeps its own block colour, not just water or green.
    natural: bool,
    /// (rank, name, x, z): where each name may be written, best first.
    names: Vec<(u8, String, i32, i32)>,
}

/// Blocks across, and whether it counts as a main street.
fn street(kind: &str) -> Option<(f64, u8)> {
    Some(match kind {
        "motorway" | "trunk" | "primary" => (14.0, MAIN),
        "secondary" => (11.0, MAIN),
        "tertiary" => (8.0, MAIN),
        "residential" | "unclassified" | "living_street" | "road" | "busway" => (6.0, STREET),
        "pedestrian" => (6.0, SQUARE),
        "service" | "motorway_link" | "trunk_link" | "primary_link" | "secondary_link"
        | "tertiary_link" => (3.0, STREET),
        "footway" | "path" | "cycleway" | "steps" => (2.0, SQUARE),
        _ => return None,
    })
}

fn rank(kind: &str) -> u8 {
    match kind {
        "motorway" | "trunk" | "primary" => 0,
        "secondary" => 1,
        "tertiary" | "pedestrian" => 2,
        _ => 3,
    }
}

fn hidden(tags: &HashMap<String, String>) -> bool {
    tags.get("tunnel").is_some_and(|v| v != "no")
        || tags.get("location").is_some_and(|v| v == "underground")
        || tags.get("layer").is_some_and(|v| v.starts_with('-'))
}

fn points(way: &ProcessedWay) -> Vec<(i32, i32)> {
    way.nodes.iter().map(|n| (n.x, n.z)).collect()
}

impl Sketch {
    /// `places` to write in place of street names, in the order given, where the world is a
    /// small model of the land (Mini Earth).
    pub fn from_elements(
        elements: &[ProcessedElement],
        area: &XZBBox,
        places: Option<&[MapName]>,
    ) -> Option<Self> {
        let (bw, bh) = (
            area.max_x() - area.min_x() + 1,
            area.max_z() - area.min_z() + 1,
        );
        let cell = (bw.max(bh) + MOST_CELLS - 1) / MOST_CELLS;
        let (w, h) = ((bw + cell - 1) / cell, (bh + cell - 1) / cell);
        let mut sketch = Self {
            area: area.clone(),
            cell,
            w,
            h,
            cells: vec![EMPTY; (w * h) as usize],
            natural: places.is_some(),
            names: Vec::new(),
        };
        // Points where streets of two names meet: a name there is hard to read.
        let mut meeting: HashMap<(i32, i32), &str> = HashMap::new();
        let mut crossings: Vec<(i32, i32)> = Vec::new();
        for element in elements {
            let ProcessedElement::Way(way) = element else {
                continue;
            };
            if let (Some(_), Some(n)) = (way.tags.get("highway"), way.tags.get("name")) {
                for p in points(way) {
                    if *meeting.entry(p).or_insert(n) != n {
                        crossings.push(p);
                    }
                }
            }
        }
        let crowded = |x: i32, z: i32| {
            crossings
                .iter()
                .any(|&(cx, cz)| (cx - x).abs() < 20 && (cz - z).abs() < 12)
        };
        // (name, rank) -> per square of the world, the named point nearest its middle.
        #[allow(clippy::type_complexity)]
        let mut named: BTreeMap<(u8, String), BTreeMap<(i32, i32), (i32, i32)>> = BTreeMap::new();
        let mut name = |rank: u8, name: &str, line: &[(i32, i32)]| {
            let squares = named.entry((rank, name.to_string())).or_default();
            for pair in line.windows(2) {
                let ((ax, az), (bx, bz)) = (pair[0], pair[1]);
                let steps = ((bx - ax).abs().max((bz - az).abs()) / 8).max(1);
                for s in 0..=steps {
                    let (x, z) = (ax + (bx - ax) * s / steps, az + (bz - az) * s / steps);
                    if x < area.min_x() || x > area.max_x() || z < area.min_z() || z > area.max_z()
                    {
                        continue;
                    }
                    let square = (x.div_euclid(NAME_EVERY), z.div_euclid(NAME_EVERY));
                    let off = |(px, pz): (i32, i32)| {
                        i32::from(crowded(px, pz)) * 10_000
                            + (px - square.0 * NAME_EVERY - NAME_EVERY / 2).abs()
                            + (pz - square.1 * NAME_EVERY - NAME_EVERY / 2).abs()
                    };
                    let best = squares.entry(square).or_insert((x, z));
                    if off((x, z)) < off(*best) {
                        *best = (x, z);
                    }
                }
            }
        };
        let mut drawn = false;
        for element in elements {
            match element {
                ProcessedElement::Way(way) => {
                    let line = points(way);
                    let tags = &way.tags;
                    if hidden(tags) {
                        continue;
                    }
                    if tags.contains_key("building") || tags.contains_key("building:part") {
                        sketch.fill(&line, BUILDING);
                        drawn = true;
                    } else if let Some(kind) = tags.get("highway") {
                        let Some((width, class)) = street(kind) else {
                            continue;
                        };
                        // The pavement beside a street is part of it.
                        if tags
                            .get("footway")
                            .is_some_and(|v| v == "sidewalk" || v == "crossing")
                        {
                            continue;
                        }
                        drawn = true;
                        if tags.get("area").is_some_and(|v| v == "yes") {
                            sketch.fill(&line, SQUARE);
                        } else {
                            sketch.line(&line, width, class);
                        }
                        if let Some(n) = tags.get("name") {
                            name(rank(kind), n, &line);
                        }
                    } else if tags.get("waterway").is_some_and(|v| v == "river") {
                        if let Some(n) = tags.get("name") {
                            name(1, n, &line);
                        }
                    } else if tags.get("place").is_some_and(|v| v == "square") {
                        sketch.fill(&line, SQUARE);
                        if let Some(n) = tags.get("name") {
                            name(1, n, &line);
                        }
                    }
                }
                ProcessedElement::Relation(r) => {
                    if !hidden(&r.tags)
                        && (r.tags.contains_key("building") || r.tags.contains_key("building:part"))
                    {
                        for m in &r.members {
                            if m.role == ProcessedMemberRole::Outer {
                                sketch.fill(&points(&m.way), BUILDING);
                                drawn = true;
                            }
                        }
                    }
                }
                ProcessedElement::Node(_) => {}
            }
        }
        sketch.names = named
            .into_iter()
            .flat_map(|((rank, name), at)| {
                at.into_values()
                    .map(move |(x, z)| (rank, name.clone(), x, z))
            })
            .collect();
        // Main streets first, and of one street the places away from a crossing first.
        sketch
            .names
            .sort_by_cached_key(|n| (n.0, crowded(n.2, n.3)));
        if let Some(places) = places {
            sketch.names = places
                .iter()
                .map(|p| (u8::from(!p.capital), p.name.clone(), p.x, p.z))
                .collect();
        }
        (drawn || places.is_some()).then_some(sketch)
    }

    /// Sets the cell holding block (x, z), unless something drawn above it is there.
    fn set(&mut self, i: i32, j: i32, class: u8) {
        if (0..self.w).contains(&i) && (0..self.h).contains(&j) {
            let c = &mut self.cells[(j * self.w + i) as usize];
            *c = (*c).max(class);
        }
    }

    fn line(&mut self, line: &[(i32, i32)], width: f64, class: u8) {
        let cell = f64::from(self.cell);
        let r = width / 2.0 / cell;
        let at = |(x, z): (i32, i32)| {
            (
                f64::from(x - self.area.min_x()) / cell,
                f64::from(z - self.area.min_z()) / cell,
            )
        };
        let line: Vec<(f64, f64)> = line.iter().map(|&p| at(p)).collect();
        for pair in line.windows(2) {
            let ((ax, az), (bx, bz)) = (pair[0], pair[1]);
            let (dx, dz) = (bx - ax, bz - az);
            let len = dx * dx + dz * dz;
            let lo = |v: f64| (v - r).floor() as i32;
            let hi = |v: f64| (v + r).ceil() as i32;
            for j in lo(az.min(bz)).max(0)..=hi(az.max(bz)).min(self.h - 1) {
                for i in lo(ax.min(bx)).max(0)..=hi(ax.max(bx)).min(self.w - 1) {
                    let (px, pz) = (f64::from(i) - ax, f64::from(j) - az);
                    let t = if len > 0.0 {
                        ((px * dx + pz * dz) / len).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    if (px - t * dx).powi(2) + (pz - t * dz).powi(2) <= r * r {
                        self.set(i, j, class);
                    }
                }
            }
        }
    }

    /// Fills a ring of block coordinates, row by row.
    fn fill(&mut self, ring: &[(i32, i32)], class: u8) {
        if ring.len() < 3 {
            return;
        }
        let cell = f64::from(self.cell);
        let ring: Vec<(f64, f64)> = ring
            .iter()
            .map(|&(x, z)| {
                (
                    f64::from(x - self.area.min_x()) / cell,
                    f64::from(z - self.area.min_z()) / cell,
                )
            })
            .collect();
        let top = ring.iter().map(|p| p.1).fold(f64::MAX, f64::min);
        let bottom = ring.iter().map(|p| p.1).fold(f64::MIN, f64::max);
        let mut cross = Vec::new();
        for j in (top.floor() as i32).max(0)..=(bottom.ceil() as i32).min(self.h - 1) {
            let z = f64::from(j) + 0.01;
            cross.clear();
            for (k, &(ax, az)) in ring.iter().enumerate() {
                let (bx, bz) = ring[(k + 1) % ring.len()];
                if (az <= z) != (bz <= z) {
                    cross.push(ax + (z - az) / (bz - az) * (bx - ax));
                }
            }
            cross.sort_by(f64::total_cmp);
            for span in cross.as_chunks::<2>().0 {
                for i in span[0].round() as i32..span[1].round() as i32 {
                    self.set(i, j, class);
                }
            }
        }
    }

    /// The class seen on a pixel of `bpp` blocks from (x, z): a street through it keeps it
    /// unbroken, a building needs half of it.
    fn class(&self, x: i32, z: i32, bpp: f64) -> u8 {
        let n = ((bpp / f64::from(self.cell)).round() as i32).max(1);
        let (i0, j0) = (
            (x - self.area.min_x()).div_euclid(self.cell),
            (z - self.area.min_z()).div_euclid(self.cell),
        );
        let mut count = [0i32; 5];
        for j in j0..j0 + n {
            for i in i0..i0 + n {
                if (0..self.w).contains(&i) && (0..self.h).contains(&j) {
                    count[usize::from(self.cells[(j * self.w + i) as usize])] += 1;
                }
            }
        }
        let half = (n * n + 1) / 2;
        if count[4] >= half {
            MAIN
        } else if count[3] + count[4] >= half {
            STREET
        } else if count[2] >= half {
            BUILDING
        } else if count[1] >= half {
            SQUARE
        } else {
            EMPTY
        }
    }

    /// `w` x `h` map pixels of `bpp` blocks from the block (x0, z0), as map palette ids.
    /// `text` is the size of the letters, 2 where the maps are read from a few blocks away.
    /// `ground` gives the block colour there, which says where water and green are.
    pub fn draw(
        &self,
        (x0, z0): (i32, i32),
        (w, h): (i32, i32),
        bpp: f64,
        text: i32,
        keep: &[(i32, i32)],
        ground: &dyn Fn(i32, i32) -> Option<(u8, u8, u8)>,
    ) -> Vec<i8> {
        let block = |origin: i32, n: f64| origin + (n * bpp) as i32;
        let classes: Vec<u8> = (0..h)
            .flat_map(|j| (0..w).map(move |i| (i, j)))
            .map(|(i, j)| self.class(block(x0, i.into()), block(z0, j.into()), bpp))
            .collect();
        let id = |c: (u8, u8, u8)| nearest_map_color(c.0, c.1, c.2) as i8;
        // Whether the pixels on all four sides are `class` too; past the picture they are.
        let within = |i: i32, j: i32, class: u8| {
            [(i - 1, j), (i + 1, j), (i, j - 1), (i, j + 1)]
                .iter()
                .all(|&(i, j)| {
                    !(0..w).contains(&i)
                        || !(0..h).contains(&j)
                        || classes[(j * w + i) as usize] == class
                })
        };
        let mut out = Vec::with_capacity(classes.len());
        for j in 0..h {
            for i in 0..w {
                let (x, z) = (block(x0, f64::from(i) + 0.5), block(z0, f64::from(j) + 0.5));
                let inside = (self.area.min_x()..=self.area.max_x()).contains(&x)
                    && (self.area.min_z()..=self.area.max_z()).contains(&z);
                out.push(id(match classes[(j * w + i) as usize] {
                    _ if !inside => LAND,
                    MAIN if within(i, j, MAIN) => MAIN_C,
                    MAIN => MAIN_EDGE_C,
                    STREET => STREET_C,
                    SQUARE => PATH_C,
                    BUILDING if within(i, j, BUILDING) => BUILDING_C,
                    BUILDING => EDGE_C,
                    _ => match ground(x, z) {
                        Some(colour) if self.natural => colour,
                        Some((r, g, b)) if b > r.saturating_add(30) && b > g => WATER,
                        Some((r, g, b)) if g > r.saturating_add(8) && g > b.saturating_add(8) => {
                            GREEN
                        }
                        _ => LAND,
                    },
                }));
            }
        }
        // Where a player's head and name show on the wall, so none covers a street name.
        let heads: Vec<(i32, i32, i32, i32)> = keep
            .iter()
            .map(|&(x, z)| {
                let at = |block: i32| (f64::from(block) / bpp) as i32;
                let px = at(x - x0).clamp(25, (w - 25).max(25));
                let py = at(z - z0).clamp(58, (h - 25).max(58));
                (px - 40, py - 70, px + 40, py + 30)
            })
            .collect();
        self.write_names(
            &mut out,
            (x0, z0),
            (w, h),
            bpp,
            text,
            heads,
            (id(INK), id(PAPER)),
        );
        out
    }

    /// The names whose place is on the picture, main streets first, none over another.
    #[allow(clippy::too_many_arguments)]
    fn write_names(
        &self,
        out: &mut [i8],
        (x0, z0): (i32, i32),
        (w, h): (i32, i32),
        bpp: f64,
        size: i32,
        mut taken: Vec<(i32, i32, i32, i32)>,
        (ink, paper): (i8, i8),
    ) {
        let each = if self.natural {
            PLACES_A_MAP
        } else {
            NAMES_A_MAP
        };
        let most = each * ((w * h) as usize / (128 * 128 * (size * size) as usize)).max(1);
        let kept = taken.len();
        let mut written: Vec<&str> = Vec::new();
        for (rank, name, x, z) in &self.names {
            // A capital is always written: beside its place if something is there.
            let capital = self.natural && *rank == 0;
            if !capital && taken.len() - kept >= most {
                continue;
            }
            if written.contains(&name.as_str()) {
                continue;
            }
            let Some(brief) = short(name) else {
                continue;
            };
            let glyphs: Vec<(u16, u8)> = brief.chars().map(glyph).collect();
            let width = (glyphs.len() as i32 * 4 - 1) * size;
            let at = |block: i32| (f64::from(block) / bpp).floor() as i32;
            let (px, pz) = (at(x - x0), at(z - z0));
            // A name whose place is on the picture is moved in from its sides.
            // No name at the very edge.
            let margin = 4 * size;
            if !(0..w).contains(&px) || !(0..h).contains(&pz) || width + 2 * margin > w {
                continue;
            }
            let left = (px - width / 2).clamp(margin, w - width - margin);
            let moves: &[i32] = if capital {
                &[0, 14, -14, 28, -28, 42, -42]
            } else {
                &[0]
            };
            // Room for the accent above, the comma below and the dark edge around.
            let free = moves.iter().find_map(|&m| {
                let mut top = pz - 2 * size + m * size;
                if capital {
                    top = top.clamp(5 * size, h - 10 * size - 1);
                }
                let spot = (
                    left - size,
                    top - 4 * size,
                    left + width + size,
                    top + 9 * size,
                );
                let clear = spot.1 >= size
                    && spot.3 < h - size
                    && !taken
                        .iter()
                        .any(|t| spot.0 <= t.2 && t.0 <= spot.2 && spot.1 <= t.3 && t.1 <= spot.3);
                clear.then_some((top, spot))
            });
            let Some((top, spot)) = free else {
                continue;
            };
            taken.push(spot);
            written.push(name);
            let mut letters = Vec::new();
            for (n, &(bits, mark)) in glyphs.iter().enumerate() {
                let gx = left + n as i32 * 4 * size;
                let lit = (0..15)
                    .filter(|i| bits >> (14 - i) & 1 == 1)
                    .map(|i| (i % 3, i / 3))
                    .chain(accent(mark).iter().copied());
                for (col, row) in lit {
                    for (a, b) in (0..size).flat_map(|a| (0..size).map(move |b| (a, b))) {
                        letters.push((gx + col * size + a, top + row * size + b));
                    }
                }
            }
            for &(px, py) in &letters {
                for (dx, dy) in [
                    (-1, 0),
                    (1, 0),
                    (0, -1),
                    (0, 1),
                    (-1, -1),
                    (1, 1),
                    (-1, 1),
                    (1, -1),
                ] {
                    out[((py + dy) * w + px + dx) as usize] = ink;
                }
            }
            for (px, py) in letters {
                out[(py * w + px) as usize] = paper;
            }
        }
    }
}

/// A name in at most 24 letters by the usual short forms; a longer one is left out, not cut.
fn short(name: &str) -> Option<String> {
    const SHORT: [(&str, &str); 13] = [
        ("Général ", "Gal "),
        ("Avenue ", "Av. "),
        ("Boulevard ", "Bd. "),
        ("Bulevardul ", "Bd. "),
        ("Strada ", "Str. "),
        ("Calea ", "Cal. "),
        ("Place ", "Pl. "),
        ("Piața ", "Pța. "),
        (" Street", " St"),
        (" Road", " Rd"),
        (" Avenue", " Ave"),
        ("straße", "str."),
        (" de la ", " "),
    ];
    let mut out = name.to_string();
    for (long, brief) in SHORT {
        if out.chars().count() <= 23 {
            break;
        }
        out = out.replace(long, brief);
    }
    (out.chars().count() <= 24).then_some(out)
}

/// The marks of `accent`.
const NONE: u8 = 0;
const ACUTE: u8 = 1;
const GRAVE: u8 = 2;
const HAT: u8 = 3;
const DOTS: u8 = 4;
const CUP: u8 = 5;
const BELOW: u8 = 6;

/// Pixels of a mark, from the letter's top left corner.
fn accent(mark: u8) -> &'static [(i32, i32)] {
    match mark {
        ACUTE => &[(2, -3), (1, -2)],
        GRAVE => &[(0, -3), (1, -2)],
        HAT => &[(1, -3), (0, -2), (2, -2)],
        DOTS => &[(0, -2), (2, -2)],
        CUP => &[(0, -3), (2, -3), (1, -2)],
        BELOW => &[(1, 6), (0, 7)],
        _ => &[],
    }
}

/// A character as a 3 x 5 capital, a bit a pixel row by row, and its mark.
fn glyph(c: char) -> (u16, u8) {
    let up = c.to_uppercase().next().unwrap_or(c);
    let (base, mark) = match up {
        'Á' | 'É' | 'Í' | 'Ó' | 'Ú' | 'Ć' | 'Ń' | 'Ś' | 'Ź' | 'Ý' => (plain(up), ACUTE),
        'À' | 'È' | 'Ì' | 'Ò' | 'Ù' => (plain(up), GRAVE),
        'Â' | 'Ê' | 'Î' | 'Ô' | 'Û' | 'Č' | 'Š' | 'Ž' | 'Ř' | 'Ě' => (plain(up), HAT),
        'Ä' | 'Ë' | 'Ï' | 'Ö' | 'Ü' => (plain(up), DOTS),
        'Ă' | 'Ğ' => (plain(up), CUP),
        'Ș' | 'Ş' | 'Ț' | 'Ţ' | 'Ç' => (plain(up), BELOW),
        'Ñ' | 'Ã' | 'Õ' => (plain(up), HAT),
        _ => (up, NONE),
    };
    const LETTERS: [u16; 26] = [
        0b010_101_111_101_101,
        0b110_101_110_101_110,
        0b011_100_100_100_011,
        0b110_101_101_101_110,
        0b111_100_110_100_111,
        0b111_100_110_100_100,
        0b011_100_101_101_011,
        0b101_101_111_101_101,
        0b111_010_010_010_111,
        0b001_001_001_101_010,
        0b101_101_110_101_101,
        0b100_100_100_100_111,
        0b101_111_111_101_101,
        0b110_101_101_101_101,
        0b010_101_101_101_010,
        0b110_101_110_100_100,
        0b010_101_101_111_011,
        0b110_101_110_101_101,
        0b011_100_010_001_110,
        0b111_010_010_010_010,
        0b101_101_101_101_111,
        0b101_101_101_101_010,
        0b101_101_111_111_101,
        0b101_101_010_101_101,
        0b101_101_010_010_010,
        0b111_001_010_100_111,
    ];
    const DIGITS: [u16; 10] = [
        0b111_101_101_101_111,
        0b010_110_010_010_111,
        0b111_001_111_100_111,
        0b111_001_111_001_111,
        0b101_101_111_001_001,
        0b111_100_111_001_111,
        0b111_100_111_101_111,
        0b111_001_010_010_010,
        0b111_101_111_101_111,
        0b111_101_111_001_111,
    ];
    let bits = match base {
        'A'..='Z' => LETTERS[base as usize - 'A' as usize],
        '0'..='9' => DIGITS[base as usize - '0' as usize],
        '-' | '–' => 0b000_000_111_000_000,
        '\'' | '’' => 0b010_010_000_000_000,
        '.' => 0b000_000_000_000_010,
        _ => 0,
    };
    (bits, mark)
}

/// An accented capital without its mark.
fn plain(c: char) -> char {
    match c {
        'Á' | 'À' | 'Â' | 'Ä' | 'Ă' | 'Ã' => 'A',
        'É' | 'È' | 'Ê' | 'Ë' | 'Ě' => 'E',
        'Í' | 'Ì' | 'Î' | 'Ï' => 'I',
        'Ó' | 'Ò' | 'Ô' | 'Ö' | 'Õ' => 'O',
        'Ú' | 'Ù' | 'Û' | 'Ü' => 'U',
        'Ć' | 'Č' | 'Ç' => 'C',
        'Ń' | 'Ñ' => 'N',
        'Ś' | 'Š' | 'Ș' | 'Ş' => 'S',
        'Ź' | 'Ž' => 'Z',
        'Ț' | 'Ţ' => 'T',
        'Ý' => 'Y',
        'Ř' => 'R',
        'Ğ' => 'G',
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_names_are_shortened_or_left_out() {
        let is = |name: &str, brief: &str| assert_eq!(short(name).as_deref(), Some(brief));
        is("Rue Dupleix", "Rue Dupleix");
        is("Avenue de la Motte-Picquet", "Av. de la Motte-Picquet");
        is("Rue du Général de Larminat", "Rue du Gal de Larminat");
        assert_eq!(
            short("Rue du Général de Division Jean Baptiste de Larminat"),
            None
        );
    }

    #[test]
    fn a_mini_earth_area_names_its_places_without_any_street() {
        let area = XZBBox::rect_from_min_max(0, 0, 511, 511).unwrap();
        let place = |capital, name: &str, x| MapName {
            capital,
            name: name.to_string(),
            x,
            z: 250,
        };
        let places = [place(true, "Bucurelia", 250)];
        assert!(Sketch::from_elements(&[], &area, None).is_none());
        let sketch = Sketch::from_elements(&[], &area, Some(&places)).unwrap();
        let drawn = sketch.draw((0, 0), (128, 128), 4.0, 1, &[], &|_, _| {
            Some((247, 233, 163))
        });
        let sand = nearest_map_color(247, 233, 163) as i8;
        assert_eq!(drawn[0], sand);
        assert!(drawn.contains(&(nearest_map_color(INK.0, INK.1, INK.2) as i8)));
    }

    #[test]
    fn a_second_capital_moves_and_a_village_under_a_city_is_left_out() {
        let area = XZBBox::rect_from_min_max(0, 0, 511, 511).unwrap();
        let place = |capital, name: &str| MapName {
            capital,
            name: name.to_string(),
            x: 256,
            z: 256,
        };
        let drawn = |places: &[MapName]| {
            let sketch = Sketch::from_elements(&[], &area, Some(places)).unwrap();
            sketch.draw((0, 0), (128, 128), 4.0, 1, &[], &|_, _| None)
        };
        let one = drawn(&[place(true, "Viennora")]);
        assert_eq!(drawn(&[place(true, "Viennora"), place(false, "Satu")]), one);
        assert_ne!(drawn(&[place(true, "Viennora"), place(true, "Satu")]), one);
    }

    #[test]
    fn every_letter_of_a_name_has_a_shape() {
        for c in "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-'ăâîșțşţéèöüäçñ".chars() {
            assert_ne!(glyph(c).0, 0, "{c}");
        }
    }
}
