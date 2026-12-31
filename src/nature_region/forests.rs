//! What a wild forest is made of: belts of stands by height above the sea, per ecoregion,
//! country and box, from `assets/regional/forests.tsv`, which also names the sources.
//! The belts blend into each other over 100 to 150 m, reach higher on slopes that face the
//! noon sun, and everything follows from the position alone.

use super::{in_box, roll, CELL};
use crate::ground_generation::patch_noise;
use crate::trees::mapped::is_conifer_genus;
use crate::world_editor::WorldEditor;
use once_cell::sync::Lazy;

/// One kind of tree in a stand: its share of the trees and its usual height there.
pub struct Kind {
    pub name: &'static str,
    pub share: f64,
    pub metres: f64,
    pub conifer: bool,
}

struct Stand {
    name: &'static str,
    kinds: Vec<Kind>,
}

/// Where one belt gives way to the next.
#[derive(Clone, Copy, Debug)]
enum Limit {
    Sea(f64),
    /// Metres above the climatic tree line of the place, mostly negative.
    TreeLine(f64),
}

const SITES: [&str; 3] = ["any", "wet", "river"];
const WET: usize = 1;
const RIVER: usize = 2;

/// One line of the table: the stands from the valley up and the limits between them.
pub struct Belts {
    ecoregions: Vec<u16>,
    countries: Vec<&'static str>,
    boxes: Vec<[f64; 4]>,
    site: usize,
    /// Metres the belts lie higher on a steep slope facing the noon sun and lower on one facing away.
    shade: f64,
    stands: Vec<&'static Stand>,
    limits: Vec<Limit>,
}

static STANDS: Lazy<Vec<Stand>> = Lazy::new(|| lines('=').map(parse_stand).collect());
static BELTS: Lazy<Vec<Belts>> = Lazy::new(|| lines('+').map(parse_belts).collect());

fn lines(mark: char) -> impl Iterator<Item = &'static str> {
    include_str!("../../assets/regional/forests.tsv")
        .lines()
        .filter_map(move |l| l.strip_prefix(mark))
}

// The table is part of the program, so a line that does not read is a bug the test finds.
fn parse_stand(line: &'static str) -> Stand {
    let mut fields = line.split('\t');
    let name = fields.next().expect("a stand has a name");
    let kinds = fields.next().expect("a stand has kinds");
    let from = fields
        .next()
        .expect("a stand says where its shares are from");
    assert!(from == "est." || from.starts_with('['), "{line}");
    let kinds = kinds
        .split(' ')
        .map(|w| {
            let mut f = w.split(':');
            let name = f.next().expect("a kind has a name");
            let mut number = || -> f64 { f.next().expect(line).parse().expect(line) };
            Kind {
                name,
                share: number(),
                metres: number(),
                conifer: is_conifer_genus(name.split('_').next().unwrap_or(name)),
            }
        })
        .collect();
    Stand { name, kinds }
}

fn parse_belts(line: &'static str) -> Belts {
    let f: Vec<&'static str> = line.split('\t').collect();
    let list = |s: &'static str| s.split(' ').filter(|&v| v != "-");
    let mut belts = Belts {
        ecoregions: list(f[0]).map(|v| v.parse::<u16>().expect(line)).collect(),
        countries: list(f[1]).collect(),
        boxes: f[2]
            .split(';')
            .filter(|&b| b != "-")
            .map(|b| {
                let v: Vec<f64> = b.split(' ').map(|v| v.parse().expect(line)).collect();
                v.try_into().expect(line)
            })
            .collect(),
        site: SITES.iter().position(|&s| s == f[3]).expect(line),
        shade: f[4].parse().expect(line),
        stands: Vec::new(),
        limits: Vec::new(),
    };
    for (i, word) in f[5].split(' ').enumerate() {
        if i % 2 == 0 {
            belts
                .stands
                .push(STANDS.iter().find(|s| s.name == word).expect(line));
        } else {
            belts.limits.push(match word.strip_prefix('T') {
                Some(m) => Limit::TreeLine(m.parse().expect(line)),
                None => Limit::Sea(word.parse().expect(line)),
            });
        }
    }
    belts
}

/// The belts of one map cell for each kind of site, as index + 1, and its tree line.
#[derive(Clone, Copy, Default)]
pub(super) struct Place {
    belts: [u16; SITES.len()],
    tree_line: f32,
}

pub(super) fn place_at(lat: f64, lon: f64, ecoregion: Option<u16>) -> Place {
    let mut place = Place::default();
    let Some(eco) = ecoregion else {
        return place;
    };
    let country = crate::country::of_place(lat, lon);
    for (i, b) in BELTS.iter().enumerate() {
        if place.belts[b.site] == 0
            && b.ecoregions.contains(&eco)
            && (b.countries.is_empty() || country.is_some_and(|c| b.countries.contains(&c)))
            && (b.boxes.is_empty() || b.boxes.iter().any(|x| in_box(x, lat, lon)))
        {
            place.belts[b.site] = i as u16 + 1;
        }
    }
    place.tree_line = crate::climate::tree_line_m(lat, lon).unwrap_or(f64::from(f32::MAX)) as f32;
    place
}

/// Every kind of tree the places may ask for.
pub fn names(map: &super::NatureMap) -> Vec<&'static str> {
    let mut used: Vec<u16> = map.forests.iter().flat_map(|p| p.belts).collect();
    used.sort_unstable();
    used.dedup();
    let mut names: Vec<&str> = used
        .into_iter()
        .filter(|&i| i != 0)
        .flat_map(|i| &BELTS[i as usize - 1].stands)
        .flat_map(|s| s.kinds.iter().map(|k| k.name))
        .collect();
    names.sort_unstable();
    names.dedup();
    names
}

/// The genus of the table that goes by a name.
pub fn genus(name: &str) -> Option<&'static str> {
    let of = |k: &Kind| k.name.split('_').next().unwrap_or(k.name);
    STANDS
        .iter()
        .flat_map(|s| &s.kinds)
        .map(of)
        .find(|g| *g == name)
}

/// The stand a tree belongs to.
#[derive(Clone, Copy)]
pub struct Wood {
    belts: &'static Belts,
    belt: usize,
    /// What the map says of the wood, where it has one there.
    pub leaves: Option<super::leaves::Leaves>,
}

impl Wood {
    /// Its own kinds, then those of the belts round it, the lower one first.
    pub fn stands(self) -> impl Iterator<Item = &'static [Kind]> {
        let (n, at) = (self.belts.stands.len(), self.belt);
        let near = (1..n).flat_map(move |d| [at.checked_sub(d), Some(at + d)]);
        std::iter::once(Some(at))
            .chain(near)
            .flatten()
            .filter(move |&i| i < n)
            .map(move |i| self.belts.stands[i].kinds.as_slice())
    }
}

/// Blocks on either side the slope is read over.
const SLOPE_REACH: i32 = 24;
/// Blocks from mapped water its bank woods reach.
const BANK: i32 = 14;

const SALT_BORDER: u32 = 0x00F0_7E51;
const SALT_WIDE: u32 = 0x00F0_7E52;
const SALT_PATCH: u32 = 0x00F0_7E53;
const SALT_TREE: i32 = 0x00F0_7E54;

fn belt_of(belts: &Belts, metres: f64, tree_line: f64) -> usize {
    let above = |l: &Limit| {
        metres
            >= match *l {
                Limit::Sea(m) => m,
                Limit::TreeLine(m) => tree_line + m,
            }
    };
    belts.limits.iter().take_while(|l| above(l)).count()
}

/// The stand at a world block, where the table has one.
pub fn wood(editor: &WorldEditor, x: i32, z: i32, wet: bool) -> Option<Wood> {
    let map = editor.nature()?;
    // The cells are square and 64 wide; the noise hides their edges.
    let shift = |salt| ((patch_noise(x, z, 40, salt) - 0.5) * f64::from(CELL)) as i32;
    let place = map.forests[map.cell(x + shift(SALT_BORDER), z + shift(SALT_BORDER ^ 1))];
    let bank = || {
        editor
            .tree_keep_clear()
            .is_some_and(|w| w.any_in(x - BANK, z - BANK, x + BANK, z + BANK))
    };
    let site = |s: usize| place.belts[s].checked_sub(1);
    let row = site(WET)
        .filter(|_| wet)
        .or_else(|| site(RIVER).filter(|_| bank()))
        .or(site(0))?;
    let belts = &BELTS[row as usize];
    let leaves = map.woods.at(x, z);
    if belts.limits.is_empty() {
        return Some(Wood {
            belts,
            belt: 0,
            leaves,
        });
    }
    let metres = editor.metres_above_sea(x, z)?;
    let mut height = metres
        + crate::mini_earth::alt_at(x, z)
        + (patch_noise(x, z, 220, SALT_WIDE) - 0.5) * 120.0
        + (patch_noise(x, z, 48, SALT_PATCH) - 0.5) * 60.0
        + (roll(x, z, SALT_TREE) % 1000) as f64 / 20.0
        - 25.0;
    if belts.shade != 0.0 {
        let side = |dz| editor.metres_above_sea(x, z + dz).unwrap_or(metres);
        let falls_south = (side(-SLOPE_REACH) - side(SLOPE_REACH))
            / (f64::from(2 * SLOPE_REACH) * map.metres[map.cell(x, z)]);
        let sun = if map.centres[map.cell(x, z)].0 < 0.0 {
            -1.0
        } else {
            1.0
        };
        height -= belts.shade * (sun * falls_south / 0.5).clamp(-1.0, 1.0);
    }
    Some(Wood {
        belts,
        belt: belt_of(belts, height, f64::from(place.tree_line)),
        leaves,
    })
}

/// The wood of a place at a height above the sea, without the noise and the slope.
#[cfg(test)]
pub fn wood_at(lat: f64, lon: f64, ecoregion: u16, metres: f64) -> Wood {
    let place = place_at(lat, lon, Some(ecoregion));
    let belts = &BELTS[place.belts[0] as usize - 1];
    let belt = belt_of(belts, metres, f64::from(place.tree_line));
    Wood {
        belts,
        belt,
        leaves: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn main_kind(lat: f64, lon: f64, eco: u16, metres: f64) -> &'static str {
        let stand = wood_at(lat, lon, eco, metres).stands().next().unwrap();
        let most = stand.iter().max_by(|a, b| a.share.total_cmp(&b.share));
        most.unwrap().name
    }

    #[test]
    fn every_line_reads_and_every_kind_has_a_model() {
        let models: std::collections::HashSet<&str> = crate::trees::kinds::table()
            .map(|(path, _)| crate::trees::kinds::two_names(path))
            .collect();
        for s in STANDS.iter() {
            for k in &s.kinds {
                assert!(models.contains(k.name), "{}: {}", s.name, k.name);
                assert!(
                    k.share > 0.0 && (1.0..=90.0).contains(&k.metres),
                    "{}",
                    s.name
                );
            }
            assert!(BELTS
                .iter()
                .any(|b| b.stands.iter().any(|t| t.name == s.name)));
        }
        for b in BELTS.iter() {
            assert_eq!(b.stands.len(), b.limits.len() + 1);
            assert!(b.countries.iter().all(|c| c.len() == 2));
        }
    }

    #[test]
    fn the_carpathians_climb_from_beech_to_spruce_to_dwarf_pine() {
        let at = |m| main_kind(45.4, 25.48, 692, m);
        assert_eq!(at(800.0), "Fagus_sylvatica");
        assert_eq!(at(1150.0), "Picea_abies");
        assert_eq!(at(1600.0), "Picea_abies");
        assert_eq!(at(2050.0), "Pinus_mugo");
    }
}
