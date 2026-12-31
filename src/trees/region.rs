//! Region-aware tree library: loads a realm pack + vanilla-plus and picks a schematic per cell. Seam-safe.

mod planted;
mod wild;

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use rayon::prelude::*;
use serde::Deserialize;

use crate::ecoregion::{EcoBiome, Ecoregion};
use crate::land_cover::coord_hash;
use crate::trees::kinds::{self, TreeMix, KINDS};
use crate::trees::schematic::{load_schem, true_look, Schematic};
use crate::trees::size_weights::SizeWeights;
use crate::trees::tree_library::{size_for_height, SizeFilter, TreeSize};
use crate::trees::tree_pack::TreePackSource;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Habitat {
    Conifer,
    Wet,
    Lowland,
    Dry,
    Tropical,
}

impl Habitat {
    fn parse(s: &str) -> Habitat {
        match s {
            "conifer" => Habitat::Conifer,
            "wet" => Habitat::Wet,
            "dry" => Habitat::Dry,
            "tropical" => Habitat::Tropical,
            _ => Habitat::Lowland,
        }
    }
}

// region.json manifest (serde). Variants are split by trunk-width class: w1 thin .. w3 wide.
#[derive(Deserialize)]
struct MSpecies {
    #[serde(default)]
    name: String,
    #[serde(default)]
    w1: Vec<String>,
    #[serde(default)]
    w2: Vec<String>,
    #[serde(default)]
    w3: Vec<String>,
}

/// Palm genera in the packs, gated by `ecoregion::palms_belong`.
const PALM_GENERA: &[&str] = &[
    "Acrocomia",
    "Archontophoenix",
    "Areca",
    "Astrocarym",
    "Astrocaryum",
    "Attalea",
    "Bactris",
    "Beccariophoenix",
    "Bismarckia",
    "Borassus",
    "Calyptronoma",
    "Ceroxylon",
    "Cocos",
    "Cyrtostachys",
    "Elaeis",
    "Euterpe",
    "Hyphaene",
    "Jubaea",
    "Leopoldinia",
    "Livistona",
    "Mauritia",
    "Nypa",
    "Phoenix",
    "Raphia",
    "Rhopalostylis",
    "Roystonea",
    "Sabal",
    "Serenoa",
    "Socratea",
    "Washingtonia",
];

pub(crate) fn is_palm(name: &str) -> bool {
    let genus = name.split('_').next().unwrap_or(name);
    PALM_GENERA.iter().any(|g| g.eq_ignore_ascii_case(genus))
}

// Cumulative width-class weights (percent): W1=78, then to 96 for W2, rest (4) for W3.
const WIDTH_W1: u64 = 78;
const WIDTH_W2: u64 = 96;
fn default_density() -> u32 {
    20
}
#[derive(Deserialize)]
struct MCommunity {
    name: String,
    habitat: String,
    species: Vec<MSpecies>,
    #[serde(default = "default_density")]
    density: u32,
}
#[derive(Deserialize)]
struct MRegion {
    realm: String,
    default_community: String,
    communities: Vec<MCommunity>,
}

#[derive(Clone)]
struct Community {
    name: String,
    habitat: Habitat,
    species: Vec<Vec<usize>>,
    /// Name and genus of each entry in `species`.
    names: Vec<String>,
    genera: Vec<String>,
    density: u32,
}

struct Pack {
    communities: Vec<Community>,
    /// The manifest's own communities; ecoregion mixes append theirs after them.
    own: usize,
    default_idx: usize,
    by_habitat: HashMap<Habitat, Vec<usize>>,
}

impl Pack {
    fn is_empty(&self) -> bool {
        self.communities.is_empty()
    }
}

/// Where in an ecoregion a mix entry grows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Niche {
    Any,
    Montane,
    Wet,
}

const PLAIN: usize = 0;
const MONTANE: usize = 1;
const WET: usize = 2;
const UNTAGGED: usize = 0;
const CONIFER: usize = 1;
const BROADLEAF: usize = 2;

/// A resolved mix entry: community, weight, niche.
type MixItem = (usize, u32, Niche);

/// Weighted communities by [plain, montane, wet] x [untagged, conifer, broadleaf].
type Pools = [[Vec<(usize, u32)>; 3]; 3];

/// One ecoregion's pools, resolved at load so a slot pick allocates nothing.
struct EcoMix {
    pools: Pools,
    vanilla: Pools,
    /// Every community in the mix, for a mapped tree's genus.
    communities: Vec<usize>,
    /// The mix's palms, for trees along a sand beach where palms belong.
    beach: Option<usize>,
    palms: bool,
}

/// What the slot asks of a mix, beyond its ecoregion.
#[derive(Clone, Copy)]
struct Want {
    /// Leaf type or wetland the tags asked for; `None` leaves it to the mix.
    tagged: Option<Habitat>,
    wet: bool,
    montane: bool,
}

impl Want {
    fn pool(self) -> (usize, usize) {
        let place = if self.montane {
            MONTANE
        } else if self.wet {
            WET
        } else {
            PLAIN
        };
        let tag = match self.tagged {
            Some(Habitat::Conifer) => CONIFER,
            Some(Habitat::Lowland) => BROADLEAF,
            _ => UNTAGGED,
        };
        (place, tag)
    }
}

/// Pools from mix entries: niche entries first, then the mix's conifer or wet trees, then all.
fn build_pools(
    entries: &[MixItem],
    communities: &[Community],
    palm: &[bool],
    palms: bool,
) -> Pools {
    type Pool = Vec<(usize, u32)>;
    let habitat = |c: usize| communities[c].habitat;
    let conifer = |c: usize| habitat(c) == Habitat::Conifer;
    let all_palm = |c: usize| communities[c].species.iter().flatten().all(|&i| palm[i]);
    let with = |keep: &dyn Fn(&MixItem) -> bool| -> Pool {
        entries
            .iter()
            .filter(|e| keep(e))
            .map(|&(c, w, _)| (c, w))
            .collect()
    };
    let only = |pool: &Pool, keep: &dyn Fn(usize) -> bool| -> Pool {
        pool.iter().copied().filter(|&(c, _)| keep(c)).collect()
    };
    let or = |a: Pool, b: Pool| if a.is_empty() { b } else { a };
    let plain = or(with(&|e| e.2 == Niche::Any), with(&|_| true));
    let montane = or(
        with(&|e| e.2 == Niche::Montane),
        or(only(&plain, &conifer), plain.clone()),
    );
    let wet = or(
        with(&|e| e.2 == Niche::Wet),
        or(only(&plain, &|c| habitat(c) == Habitat::Wet), plain.clone()),
    );
    // Tags go by species, so a stone pine in a Mediterranean mix answers a conifer tag.
    let grows = |c: usize, conifer: bool| {
        communities[c]
            .genera
            .iter()
            .any(|g| crate::trees::mapped::is_conifer_genus(g) == conifer)
    };
    let all_conifers = or(with(&|e| conifer(e.0)), with(&|e| grows(e.0, true)));
    [plain, montane, wet].map(|pool| {
        let pool = if palms {
            pool
        } else {
            or(only(&pool, &|c| !all_palm(c)), pool)
        };
        let conifers = or(
            or(only(&pool, &conifer), only(&pool, &|c| grows(c, true))),
            all_conifers.clone(),
        );
        let broadleaf = or(
            only(&pool, &|c| !conifer(c) && grows(c, false)),
            or(only(&pool, &|c| grows(c, false)), pool.clone()),
        );
        [pool, conifers, broadleaf]
    })
}

/// What the height sliders ask of the models. The default asks nothing.
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    /// Times the measured or usual height.
    pub height: f64,
    /// Lowest and highest model in blocks; wins over the size cap.
    pub range: Option<(i32, i32)>,
    /// Share of slots that ask for a tree of 20 to 32 m.
    pub big: f64,
    /// What each kind of `--tree-mix` asks on top of these.
    pub mix: Option<TreeMix>,
}

impl Default for Shape {
    fn default() -> Self {
        Shape {
            height: 1.0,
            range: None,
            big: 0.0,
            mix: None,
        }
    }
}

/// Which models a pick may take.
#[derive(Clone, Copy, Default)]
struct Allow {
    no_palms: bool,
    /// Heights in blocks; takes the place of the size tiers.
    range: Option<(i32, i32)>,
}

const SALT_BIG: i32 = 0x0B16_7EE5;
const SALT_KIND: u32 = 0x3C0_C33D;

/// The models of the kinds a `--tree-mix` asks for, one community per kind.
struct Mixed {
    mix: TreeMix,
    /// Among each ecoregion's communities; `None` where no ecoregion has a mix.
    near: HashMap<(Option<u16>, usize), Community>,
    /// From every pack.
    all: Vec<Option<Community>>,
}

/// Whether a model, turned a number of quarter turns, fits where it is asked for.
pub type Fits<'a> = &'a dyn Fn(usize, u8) -> bool;

/// What a caller already knows about the slot it is asking for.
#[derive(Clone, Copy, Default)]
pub struct SlotRequest<'a> {
    /// Model height in blocks the slot asks for, when anything measured it.
    pub want_height: Option<i32>,
    /// The caller fixed the density itself, so skip the pack's grove noise.
    pub density_decided: bool,
    /// Ecoregion at the slot; its mix picks the community instead of the hint.
    pub eco: Option<Ecoregion>,
    /// The hint comes from tags (leaf type, wetland), not a random species roll.
    pub tagged: bool,
    /// Wetland or mangrove ground, where the mix's swamp and riparian trees grow.
    pub wet_ground: bool,
    /// Beside a sand beach, where the mix's palms line the shore.
    pub beach: bool,
    /// Which models fit the ground, as beside a road; `None` takes any.
    pub fits: Option<Fits<'a>>,
    /// The wild forest the slot stands in.
    pub wood: Option<crate::nature_region::forests::Wood>,
}

/// What OSM says about a mapped tree.
#[derive(Clone, Copy, Default)]
pub struct MappedRequest<'a> {
    pub genus: Option<&'a str>,
    pub conifer: Option<bool>,
    /// Model height in blocks, from the tags or the canopy map.
    pub want_height: Option<i32>,
    pub eco: Option<Ecoregion>,
    pub beach: bool,
    /// The height sliders act on this tree too (`--keep-mapped-trees false`).
    pub sliders: bool,
}

/// What a mapped tree grows as: its own pool, which is its genus, its leaf type or else
/// its habitat's community, and the model picked from it.
pub struct MappedPick<'a> {
    lib: &'a RegionLibrary,
    own: Cow<'a, Community>,
    own_allow: Allow,
    choice: Choice,
    /// The habitat's community, where it is not the own pool already.
    community: Option<&'a Community>,
    allow: Allow,
    x: i32,
    z: i32,
    height: i32,
    /// The model picked for the tree.
    pub model: usize,
    /// Quarter turns the model is tried in first.
    pub rot: u8,
}

impl MappedPick<'_> {
    /// The model picked, then the rest of its species, then the rest of its pool,
    /// nearest height and slimmest trunk first.
    pub fn own_models(&self) -> Vec<usize> {
        let mut models = vec![self.model];
        models.extend(self.lib.stand_ins(&self.own, &self.choice, self.own_allow));
        models
    }

    /// On paving, prefer a tree that fits a single planting hole. Keep the
    /// requested pool and height tolerance. A tagged genus with no slim
    /// variant keeps its original model, as does a tree already moved to a
    /// different pool to clear a road.
    pub fn street_variant(&self, fits: Fits) -> Option<(usize, u8)> {
        let distance = |i: usize| (self.lib.schem(i).height - self.choice.want).abs();
        let limit = distance(self.model).max(height_slack(self.choice.want));
        if let Some(rot) = turn_to_fit(self.model, self.rot, fits) {
            return Some((self.model, rot));
        }
        self.lib
            .stand_ins(&self.own, &self.choice, self.own_allow)
            .into_iter()
            .filter(|&i| distance(i) <= limit)
            .find_map(|i| turn_to_fit(i, self.rot, fits).map(|r| (i, r)))
    }

    /// The habitat community's models in the same order, for where nothing of its own fits.
    pub fn community_models(&self) -> Vec<usize> {
        let Some(c) = self.community else {
            return Vec::new();
        };
        let Some(choice) = self
            .lib
            .choose_in_community(c, self.x, self.z, self.height, self.allow)
        else {
            return Vec::new();
        };
        let mut models = vec![choice.picked];
        models.extend(self.lib.stand_ins(c, &choice, self.allow));
        models
    }
}

/// The first turn, from `rot` on, in which model `i` fits.
pub fn turn_to_fit(i: usize, rot: u8, fits: Fits) -> Option<u8> {
    (0..4).map(|k| (rot + k) % 4).find(|&r| fits(i, r))
}

/// What `choose_in_community` settled on, for finding its stand-ins.
struct Choice {
    picked: usize,
    /// Index of the picked model's species in the community.
    species: usize,
    /// Height the pick was judged by.
    want: i32,
    /// Whether the community had a model the size cap allows.
    any_capped: bool,
}

pub struct RegionLibrary {
    realm: String,
    /// Pack directory, as ecoregion mixes name it.
    code: String,
    entries: Vec<(Schematic, TreeSize, u8)>,
    /// Whether each entry is a palm.
    palm: Vec<bool>,
    realm_pack: Pack,
    vanilla_pack: Pack,
    scale: f64,
    ground_level: i32,
    /// One World: the floor montane is measured from, per world block (the lowest land
    /// around it), so every run picks the same trees there. `None`: `ground_level`.
    floor_at: Option<std::sync::Arc<dyn Fn(i32, i32) -> i32 + Send + Sync>>,
    blocks_per_meter: f64,
    sizes: SizeFilter,
    size_weights: Option<SizeWeights>,
    shape: Shape,
    mixed: Option<Mixed>,
    total_realm: usize,
    total_vanilla: usize,
    /// Palms were left out at load, so mixes leave them out too.
    palms_stripped: bool,
    /// Palms where no ecoregion says otherwise, by the area's latitude.
    palms_default: bool,
    mixes: HashMap<u16, EcoMix>,
    /// The user tree folder, for communities ecoregion mixes load from other packs.
    pack_dir: Option<std::sync::Arc<crate::trees::pack_dir::PackDir>>,
    /// Mean leaf columns of the models by height, index = height in blocks.
    crowns: Vec<f64>,
    /// Model files parsed so far, for the communities mixes borrow from other packs.
    loaded: Loaded,
    /// Models of genera planted here that neither pack grows (`attach_planted`).
    planted: HashMap<String, Community>,
    /// Models of the kinds in the wild forests of the area (`attach_wild`).
    wild: HashMap<&'static str, Community>,
}

// Metres above the selection's lowest point at which a cell counts as montane.
const MONTANE_METRES: f64 = 450.0;
/// Blocks across one grove of an ecoregion's community.
const GROVE_BLOCKS: i32 = 48;
/// Percent of beach-side trees that are palms, where the mix has any.
const BEACH_PALMS: u64 = 70;
const SALT_MIX: u32 = 0x3C0_A11E;
const SALT_VANILLA: u32 = 0x3C0_B22F;
/// Tallest model height the crown table covers.
const CROWN_TABLE_MAX: usize = 64;

/// How far a model may miss the wanted height and still count as a match.
fn height_tolerance(want: i32) -> i32 {
    ((f64::from(want) * 0.15).round() as i32).max(2)
}

/// How far past the nearest model a pick may still go, so a crowd of
/// slightly smaller models does not pull every pick below the wanted height.
fn height_slack(want: i32) -> i32 {
    ((f64::from(want) * 0.08).round() as i32).max(1)
}

/// Crown top in metres for a slot nothing measured: typical of mixed woodland
/// and parks, where most trees stand 7 to 18 m and few pass 25 m.
fn default_height_m(x: i32, z: i32, weights: Option<&SizeWeights>) -> f64 {
    // (cumulative per mille, low m, high m)
    const BANDS: [(u64, f64, f64); 5] = [
        (150, 4.0, 7.0),
        (500, 7.0, 12.0),
        (830, 12.0, 18.0),
        (965, 18.0, 25.0),
        (1000, 25.0, 32.0),
    ];
    let roll = coord_hash(x + 101, z + 233) % 1000;
    let t = (coord_hash(x ^ 0x2C61, z ^ 0x5E0B) % 1000) as f64 / 1000.0;
    let (lo, hi) = match weights {
        // One band per size tier.
        Some(w) => {
            let band = crate::trees::size_weights::band(roll, w);
            (BANDS[band].1, BANDS[band].2)
        }
        None => BANDS
            .iter()
            .find(|b| roll < b.0)
            .map_or((7.0, 12.0), |b| (b.1, b.2)),
    };
    lo + (hi - lo) * t
}

/// Reads one model file of a pack.
type ReadFile<'a> = dyn Fn(&str) -> Option<Cow<'static, [u8]>> + Sync + 'a;

/// Where each parsed model file sits in `entries`, by `pack/rel`; `None` for one
/// that is missing or has no leaves. A model many communities list is parsed once.
type Loaded = HashMap<String, Option<usize>>;

fn species_skipped(sp: &MSpecies, exclude_palms: bool, excluded: &[&str]) -> bool {
    let genus = sp.name.split('_').next().unwrap_or_default();
    (exclude_palms && is_palm(&sp.name)) || excluded.iter().any(|&x| x == sp.name || x == genus)
}

/// Parses every file `communities` list that is not loaded yet, in parallel.
fn preload<'a>(
    pack: &str,
    communities: impl IntoIterator<Item = &'a MCommunity>,
    read_file: &ReadFile,
    entries: &mut Vec<(Schematic, TreeSize, u8)>,
    loaded: &mut Loaded,
    exclude_palms: bool,
    excluded: &[&str],
) {
    let mut todo: Vec<(String, u8)> = Vec::new();
    let mut queued: HashSet<&str> = HashSet::new();
    for mc in communities {
        for sp in &mc.species {
            if species_skipped(sp, exclude_palms, excluded) {
                continue;
            }
            for (rels, wclass) in [(&sp.w1, 1u8), (&sp.w2, 2u8), (&sp.w3, 3u8)] {
                for rel in rels {
                    if !loaded.contains_key(&format!("{pack}/{rel}")) && queued.insert(rel) {
                        todo.push((rel.clone(), wclass));
                    }
                }
            }
        }
    }
    let parsed: Vec<Option<Schematic>> = todo
        .par_iter()
        .map(|(rel, _)| {
            read_file(rel)
                .and_then(|bytes| {
                    // A user file is held to the limits its scan checked.
                    if rel.starts_with(crate::trees::pack_dir::USER) {
                        crate::trees::pack_dir::load_user(&bytes).ok()
                    } else {
                        load_schem(&bytes).ok()
                    }
                })
                .filter(Schematic::has_leaves)
        })
        .collect();
    for ((rel, wclass), schem) in todo.into_iter().zip(parsed) {
        let idx = schem.map(|mut schem| {
            true_look(&rel, &mut schem);
            // A user file in a size folder takes that size.
            let size = crate::trees::pack_dir::tier_of(&rel)
                .unwrap_or_else(|| size_for_height(schem.height));
            entries.push((schem, size, wclass));
            entries.len() - 1
        });
        loaded.insert(format!("{pack}/{rel}"), idx);
    }
}

/// One manifest community's trees, minus `excluded` species or genera. Its files
/// must have gone through `preload`.
fn build_community(
    mc: &MCommunity,
    pack: &str,
    loaded: &Loaded,
    exclude_palms: bool,
    excluded: &[&str],
) -> Option<Community> {
    let mut species: Vec<Vec<usize>> = Vec::new();
    let mut names: Vec<String> = Vec::new();
    let mut genera: Vec<String> = Vec::new();
    for sp in &mc.species {
        if species_skipped(sp, exclude_palms, excluded) {
            continue;
        }
        let genus = sp.name.split('_').next().unwrap_or_default();
        let idxs: Vec<usize> = [&sp.w1, &sp.w2, &sp.w3]
            .into_iter()
            .flatten()
            .filter_map(|rel| loaded.get(&format!("{pack}/{rel}")).copied().flatten())
            .collect();
        if !idxs.is_empty() {
            species.push(idxs);
            names.push(sp.name.clone());
            genera.push(genus.to_string());
        }
    }
    (!species.is_empty()).then(|| Community {
        name: mc.name.clone(),
        habitat: Habitat::parse(&mc.habitat),
        species,
        names,
        genera,
        density: mc.density,
    })
}

/// Load a manifest's files into `entries` via `read_file`, returning the built `Pack`.
fn load_pack(
    m: &MRegion,
    pack: &str,
    read_file: &ReadFile,
    entries: &mut Vec<(Schematic, TreeSize, u8)>,
    loaded: &mut Loaded,
    exclude_palms: bool,
) -> Pack {
    preload(
        pack,
        &m.communities,
        read_file,
        entries,
        loaded,
        exclude_palms,
        &[],
    );
    let communities: Vec<Community> = m
        .communities
        .iter()
        .filter_map(|mc| build_community(mc, pack, loaded, exclude_palms, &[]))
        .collect();
    let default_idx = communities
        .iter()
        .position(|c| c.name == m.default_community)
        .or_else(|| {
            communities
                .iter()
                .position(|c| c.habitat == Habitat::Lowland)
        })
        .unwrap_or(0);
    let mut by_habitat: HashMap<Habitat, Vec<usize>> = HashMap::new();
    for (i, c) in communities.iter().enumerate() {
        by_habitat.entry(c.habitat).or_default().push(i);
    }
    Pack {
        own: communities.len(),
        communities,
        default_idx,
        by_habitat,
    }
}

/// Index lists of the species whose genus passes `keep`.
fn species_where<'a>(
    communities: impl IntoIterator<Item = &'a Community>,
    keep: impl Fn(&str) -> bool,
) -> Vec<Vec<usize>> {
    communities
        .into_iter()
        .flat_map(|c| c.species.iter().zip(&c.genera))
        .filter(|(_, genus)| keep(genus))
        .map(|(sp, _)| sp.clone())
        .collect()
}

/// One entry of an ecoregion's tree mix: `[^~]pack:Community[!Species...]*weight`.
struct MixSpec<'a> {
    niche: Niche,
    pack: &'a str,
    community: &'a str,
    excluded: Vec<&'a str>,
    weight: u32,
    /// Entry without niche and weight; keys the resolved community.
    key: &'a str,
}

fn parse_mix(mix: &str) -> impl Iterator<Item = MixSpec<'_>> {
    mix.split(';').filter_map(|raw| {
        let (niche, rest) = match raw.chars().next()? {
            '^' => (Niche::Montane, &raw[1..]),
            '~' => (Niche::Wet, &raw[1..]),
            _ => (Niche::Any, raw),
        };
        let (key, weight) = rest.rsplit_once('*')?;
        let (pack, body) = key.split_once(':')?;
        let mut parts = body.split('!');
        let community = parts.next()?;
        Some(MixSpec {
            niche,
            pack,
            community,
            excluded: parts.collect(),
            weight: weight.parse().ok().filter(|&w| w > 0)?,
            key,
        })
    })
}

/// Weighted pick of `items` by a roll in `[0, 1]`.
fn weighted<T: Copy>(items: &[(T, u32)], roll: f64) -> Option<T> {
    let total: u32 = items.iter().map(|&(_, w)| w).sum();
    if total == 0 {
        return None;
    }
    let mut r = ((roll.clamp(0.0, 0.999_999) * f64::from(total)) as u32).min(total - 1);
    for &(item, w) in items {
        if r < w {
            return Some(item);
        }
        r -= w;
    }
    None
}

/// Vanilla-plus trees sprinkled into each biome, by community name.
fn vanilla_sprinkle(biome: EcoBiome) -> &'static [(&'static str, u32)] {
    use EcoBiome::*;
    match biome {
        MoistTropical => &[("VN+ Jungle Tall", 3), ("VN+ Jungle Sparse", 2)],
        DryTropical => &[("VN+ Jungle Sparse", 2), ("VN+ Acacia", 2)],
        TropicalConifer => &[("VN+ Pine", 2), ("VN+ Oaks", 1), ("VN+ Jungle Sparse", 1)],
        TemperateBroadleaf => &[
            ("VN+ Oaks", 4),
            ("VN+ Birches", 2),
            ("VN+ Dark Oaks", 1),
            ("VN+ Old Growth Birches", 1),
            ("VN+ Swamp Oaks", 1),
        ],
        TemperateConifer => &[
            ("VN+ Spruce", 2),
            ("VN+ Pine", 2),
            ("VN+ Old Growth Spruces", 1),
            ("VN+ Old Growth Pines", 1),
            ("VN+ Oaks", 1),
        ],
        Boreal => &[
            ("VN+ Spruce", 3),
            ("VN+ Pine", 2),
            ("VN+ Birches", 2),
            ("VN+ Old Growth Spruces", 1),
        ],
        TropicalGrassland => &[("VN+ Acacia", 4), ("VN+ Jungle Sparse", 1)],
        TemperateGrassland => &[("VN+ Oaks", 3), ("VN+ Birches", 1), ("VN+ Swamp Oaks", 1)],
        Flooded => &[("VN+ Swamp Oaks", 2), ("VN+ Oaks", 1)],
        MontaneGrassland => &[
            ("VN+ Spruce", 1),
            ("VN+ Pine", 1),
            ("VN+ Birches", 1),
            ("VN+ Oaks", 1),
        ],
        Tundra => &[("VN+ Spruce", 2), ("VN+ Birches", 2)],
        Mediterranean => &[("VN+ Oaks", 3), ("VN+ Pine", 2), ("VN+ Acacia", 1)],
        Desert => &[("VN+ Acacia", 3), ("VN+ Oaks", 1)],
        Mangroves => &[("VN+ Swamp Oaks", 1), ("VN+ Jungle Sparse", 1)],
    }
}

impl RegionLibrary {
    /// Load the realm pack from `source` (its `region.json`) plus the vanilla-plus sprinkle.
    pub fn load(
        source: &TreePackSource,
        scale: f64,
        ground_level: i32,
        blocks_per_meter: f64,
        sizes: SizeFilter,
        exclude_palms: bool,
    ) -> Result<RegionLibrary, String> {
        let mbytes = source
            .realm_manifest()
            .ok_or_else(|| "region: missing region.json".to_string())?;
        let m: MRegion = serde_json::from_slice(&mbytes)
            .map_err(|e| format!("region: parse region.json: {e}"))?;

        let mut entries: Vec<(Schematic, TreeSize, u8)> = Vec::new();
        let mut loaded = Loaded::new();
        let realm_read = |rel: &str| source.realm_file(rel);
        let realm_pack = load_pack(
            &m,
            source.code(),
            &realm_read,
            &mut entries,
            &mut loaded,
            exclude_palms,
        );
        if realm_pack.is_empty() {
            return Err("region: no usable trees in realm pack".to_string());
        }
        let total_realm = entries.len();

        let mut vanilla_pack = Pack {
            communities: Vec::new(),
            own: 0,
            default_idx: 0,
            by_habitat: HashMap::new(),
        };
        if m.realm != "vnplus" {
            if let Some(vbytes) = source.vanilla_manifest() {
                if let Ok(vm) = serde_json::from_slice::<MRegion>(&vbytes) {
                    let vanilla_read = |rel: &str| source.vanilla_file(rel);
                    vanilla_pack = load_pack(
                        &vm,
                        "vanilla-plus",
                        &vanilla_read,
                        &mut entries,
                        &mut loaded,
                        exclude_palms,
                    );
                }
            }
        }
        let total_vanilla = entries.len() - total_realm;

        let mut lib = RegionLibrary {
            realm: m.realm,
            code: source.code().to_string(),
            entries,
            palm: Vec::new(),
            realm_pack,
            vanilla_pack,
            scale,
            ground_level,
            floor_at: None,
            blocks_per_meter,
            sizes,
            size_weights: None,
            shape: Shape::default(),
            mixed: None,
            total_realm,
            total_vanilla,
            palms_stripped: exclude_palms,
            palms_default: true,
            mixes: HashMap::new(),
            pack_dir: source.dir(),
            crowns: Vec::new(),
            loaded,
            planted: HashMap::new(),
            wild: HashMap::new(),
        };
        lib.mark_palms();
        lib.build_crowns();
        Ok(lib)
    }

    /// Mean leaf columns by model height, filled over gaps from the nearest
    /// heights so every height up to the table's end has an answer.
    fn build_crowns(&mut self) {
        let mut sum = vec![0.0f64; CROWN_TABLE_MAX + 1];
        let mut n = vec![0u32; CROWN_TABLE_MAX + 1];
        for (schem, _, _) in &self.entries {
            let h = (schem.height.max(1) as usize).min(CROWN_TABLE_MAX);
            sum[h] += f64::from(schem.leaf_columns);
            n[h] += 1;
        }
        self.crowns = (0..=CROWN_TABLE_MAX)
            .map(|h| {
                // Widen the window until it holds a few models.
                for w in 0..=CROWN_TABLE_MAX {
                    let lo = h.saturating_sub(w).max(1);
                    let hi = (h + w).min(CROWN_TABLE_MAX);
                    let cnt: u32 = n[lo..=hi].iter().sum();
                    if cnt >= 3 || (lo == 1 && hi == CROWN_TABLE_MAX) {
                        let s: f64 = sum[lo..=hi].iter().sum();
                        return if cnt > 0 { s / f64::from(cnt) } else { 50.0 };
                    }
                }
                50.0
            })
            .collect();
    }

    /// Leaf columns a tree of `height` blocks covers in this pack, on average,
    /// held to the size cap the picker obeys.
    pub fn crown_columns(&self, height: i32) -> f64 {
        let h = (self.capped_height(height, self.shape.range).max(1) as usize).min(CROWN_TABLE_MAX);
        self.crowns.get(h).copied().unwrap_or(50.0).max(4.0)
    }

    fn mark_palms(&mut self) {
        let mut palm = vec![false; self.entries.len()];
        for c in self
            .realm_pack
            .communities
            .iter()
            .chain(&self.vanilla_pack.communities)
        {
            for (sp, name) in c.species.iter().zip(&c.names) {
                if is_palm(name) {
                    sp.iter().for_each(|&i| palm[i] = true);
                }
            }
        }
        self.palm = palm;
    }

    /// Resolves the area's ecoregion mixes, loading communities from other packs as needed.
    pub fn attach_ecoregions(&mut self, ids: &[u16], abs_lat: f64) {
        self.palms_default = abs_lat <= 35.0;
        let mut manifests: HashMap<String, Option<MRegion>> = HashMap::new();
        let mut resolved: HashMap<String, Option<usize>> = HashMap::new();
        let mut found: Vec<(u16, Ecoregion, Vec<MixItem>)> = Vec::new();
        for &id in ids {
            let (Some(eco), Some((_, mix))) =
                (crate::ecoregion::lookup(id), crate::ecoregion::tree_mix(id))
            else {
                continue;
            };
            let mut entries = Vec::new();
            for spec in parse_mix(mix) {
                let community = match resolved.get(spec.key) {
                    Some(&c) => c,
                    None => {
                        let c = self.resolve_community(&spec, &mut manifests);
                        resolved.insert(spec.key.to_string(), c);
                        c
                    }
                };
                if let Some(c) = community {
                    entries.push((c, spec.weight, spec.niche));
                }
            }
            if !entries.is_empty() {
                found.push((id, eco, entries));
            }
        }
        self.mark_palms();
        let mut typed: HashMap<(usize, bool), usize> = HashMap::new();
        for (id, eco, entries) in found {
            let palms = crate::ecoregion::palms_belong(eco, abs_lat);
            let mut pools = build_pools(&entries, &self.realm_pack.communities, &self.palm, palms);
            // Tagged forests get the species of their leaf type where a community mixes both.
            for place in &mut pools {
                for (tag, conifer) in [(CONIFER, true), (BROADLEAF, false)] {
                    for item in &mut place[tag] {
                        item.0 = *typed
                            .entry((item.0, conifer))
                            .or_insert_with(|| self.leaf_type_variant(item.0, conifer));
                    }
                }
            }
            let sprinkle: Vec<MixItem> = vanilla_sprinkle(eco.biome)
                .iter()
                .filter_map(|&(name, w)| {
                    let pos = self
                        .vanilla_pack
                        .communities
                        .iter()
                        .position(|c| c.name == name);
                    pos.map(|i| (i, w, Niche::Any))
                })
                .collect();
            let vanilla = build_pools(&sprinkle, &self.vanilla_pack.communities, &self.palm, palms);
            let mut communities: Vec<usize> = entries.iter().map(|e| e.0).collect();
            communities.sort_unstable();
            communities.dedup();
            let beach = palms.then(|| self.palm_grove(&communities)).flatten();
            self.mixes.insert(
                id,
                EcoMix {
                    pools,
                    vanilla,
                    communities,
                    beach,
                    palms,
                },
            );
        }
        // Mixes load models from other packs. A Mini Earth keeps the crowns of the home realm:
        // how thick trees stand must not depend on what else a job holds.
        if !crate::mini_earth::on() {
            self.build_crowns();
        }
    }

    /// The palm species of `communities` as one appended community, if there are any.
    fn palm_grove(&mut self, communities: &[usize]) -> Option<usize> {
        let mut grove = Community {
            name: String::new(),
            habitat: Habitat::Wet,
            species: Vec::new(),
            names: Vec::new(),
            genera: Vec::new(),
            density: default_density(),
        };
        for &c in communities {
            let c = &self.realm_pack.communities[c];
            for ((sp, name), genus) in c.species.iter().zip(&c.names).zip(&c.genera) {
                if is_palm(name) && !grove.names.contains(name) {
                    grove.species.push(sp.clone());
                    grove.names.push(name.clone());
                    grove.genera.push(genus.clone());
                }
            }
        }
        if grove.species.is_empty() {
            return None;
        }
        self.realm_pack.communities.push(grove);
        Some(self.realm_pack.communities.len() - 1)
    }

    /// The mix's palms for a beach-side slot, most of the time.
    fn beach_palms(&self, mix: &EcoMix, x: i32, z: i32) -> Option<&Community> {
        let idx = mix.beach?;
        (coord_hash(x ^ 0x0BEA, z ^ 0x0C11) % 100 < BEACH_PALMS)
            .then(|| &self.realm_pack.communities[idx])
    }

    /// `community` with only its conifers (or broadleaves), appended when it mixes both.
    fn leaf_type_variant(&mut self, community: usize, conifer: bool) -> usize {
        let base = &self.realm_pack.communities[community];
        let keep: Vec<usize> = (0..base.genera.len())
            .filter(|&s| crate::trees::mapped::is_conifer_genus(&base.genera[s]) == conifer)
            .collect();
        if keep.is_empty() || keep.len() == base.genera.len() {
            return community;
        }
        let variant = Community {
            species: keep.iter().map(|&s| base.species[s].clone()).collect(),
            names: keep.iter().map(|&s| base.names[s].clone()).collect(),
            genera: keep.iter().map(|&s| base.genera[s].clone()).collect(),
            ..base.clone()
        };
        self.realm_pack.communities.push(variant);
        self.realm_pack.communities.len() - 1
    }

    fn resolve_community(
        &mut self,
        spec: &MixSpec,
        manifests: &mut HashMap<String, Option<MRegion>>,
    ) -> Option<usize> {
        let own = &self.realm_pack.communities[..self.realm_pack.own];
        if spec.pack == self.code {
            let i = own.iter().position(|c| c.name == spec.community)?;
            if spec.excluded.is_empty() {
                return Some(i);
            }
            let base = &own[i];
            let keep: Vec<usize> = (0..base.species.len())
                .filter(|&s| {
                    !spec
                        .excluded
                        .iter()
                        .any(|&x| x == base.names[s] || x == base.genera[s])
                })
                .collect();
            if keep.is_empty() {
                return None;
            }
            let derived = Community {
                species: keep.iter().map(|&s| base.species[s].clone()).collect(),
                names: keep.iter().map(|&s| base.names[s].clone()).collect(),
                genera: keep.iter().map(|&s| base.genera[s].clone()).collect(),
                ..base.clone()
            };
            self.realm_pack.communities.push(derived);
            return Some(self.realm_pack.communities.len() - 1);
        }
        let source = TreePackSource::with_dir(spec.pack, self.pack_dir.clone());
        let manifest = manifests.entry(spec.pack.to_string()).or_insert_with(|| {
            source
                .realm_manifest()
                .and_then(|b| serde_json::from_slice::<MRegion>(&b).ok())
        });
        let mc = manifest
            .as_ref()?
            .communities
            .iter()
            .find(|c| c.name == spec.community)?;
        let read = |rel: &str| source.realm_file(rel);
        preload(
            spec.pack,
            [mc],
            &read,
            &mut self.entries,
            &mut self.loaded,
            self.palms_stripped,
            &spec.excluded,
        );
        let community = build_community(
            mc,
            spec.pack,
            &self.loaded,
            self.palms_stripped,
            &spec.excluded,
        )?;
        self.realm_pack.communities.push(community);
        Some(self.realm_pack.communities.len() - 1)
    }

    /// Measures montane from `floor` at each world block instead of the area's floor.
    pub fn set_floor_at(&mut self, floor: std::sync::Arc<dyn Fn(i32, i32) -> i32 + Send + Sync>) {
        self.floor_at = Some(floor);
    }

    fn is_montane(&self, x: i32, z: i32, elev_y: i32) -> bool {
        let floor = self
            .floor_at
            .as_ref()
            .map_or(self.ground_level, |f| f(x, z));
        // Inverting the metre->Y affine needs the vertical blocks per metre, which compression
        // pulls well below the horizontal scale; fall back to the scale only if it is missing.
        let per_metre = if self.blocks_per_meter > 0.0 {
            self.blocks_per_meter
        } else {
            self.scale
        };
        f64::from(elev_y - floor) / per_metre.max(0.001) > MONTANE_METRES
    }

    /// Reweight the height bands per size tier (`--tree-size-weights`).
    pub fn set_size_weights(&mut self, weights: SizeWeights) {
        self.size_weights = Some(weights);
    }

    /// Loads what `mix` asks for, from every pack. Call after `attach_ecoregions`: crown
    /// sizes, and so how thick trees stand, stay those of the local models.
    pub fn set_mix(&mut self, mix: TreeMix) {
        if mix.is_local() {
            return;
        }
        let wanted: Vec<usize> = (1..KINDS.len()).filter(|&k| mix.share[k] > 0).collect();
        let mut kind_at: HashMap<usize, usize> = HashMap::new();
        let mut species_at: HashMap<usize, String> = HashMap::new();
        // Bundled models already loaded, the user's own among them by their leaves.
        let table: HashMap<&str, usize> = kinds::table().collect();
        for (key, idx) in &self.loaded {
            let Some(i) = *idx else { continue };
            let kind = table
                .get(key.as_str())
                .copied()
                .unwrap_or_else(|| kinds::kind_of(&self.entries[i].0));
            kind_at.insert(i, kind);
            species_at.insert(i, kinds::species_of(key).to_string());
        }
        let missing: Vec<(&str, usize)> = kinds::table()
            .filter(|(path, kind)| wanted.contains(kind) && !self.loaded.contains_key(*path))
            .collect();
        let parsed: Vec<Option<Schematic>> = missing
            .par_iter()
            .map(|(path, _)| {
                crate::trees::tree_pack::embedded_read(path).and_then(|b| load_schem(&b).ok())
            })
            .collect();
        for ((path, kind), schem) in missing.into_iter().zip(parsed) {
            let Some(mut schem) = schem else { continue };
            true_look(path, &mut schem);
            let size = size_for_height(schem.height);
            // Trunk width as the manifests class it, unknown here: all the thinnest.
            self.entries.push((schem, size, 1));
            let i = self.entries.len() - 1;
            self.loaded.insert(path.to_string(), Some(i));
            kind_at.insert(i, kind);
            species_at.insert(i, kinds::species_of(path).to_string());
        }
        self.palm.resize(self.entries.len(), false);
        for (&i, &kind) in &kind_at {
            self.palm[i] |= kind == kinds::PALM;
        }

        let community = |models: &mut Vec<usize>, kind: usize| {
            models.sort_unstable_by(|a, b| (&species_at[a], a).cmp(&(&species_at[b], b)));
            models.dedup();
            let mut species: Vec<Vec<usize>> = Vec::new();
            let mut names: Vec<String> = Vec::new();
            for &i in models.iter().filter(|&i| kind_at.get(i) == Some(&kind)) {
                if names.last() != Some(&species_at[&i]) {
                    names.push(species_at[&i].clone());
                    species.push(Vec::new());
                }
                if let Some(last) = species.last_mut() {
                    last.push(i);
                }
            }
            (!species.is_empty()).then(|| Community {
                name: String::new(),
                habitat: Habitat::Lowland,
                genera: names.clone(),
                species,
                names,
                density: default_density(),
            })
        };
        // Sorted by path first, so the order of the pool is the same in every run.
        let mut every: Vec<(&String, usize)> = self
            .loaded
            .iter()
            .filter_map(|(key, idx)| Some((key, (*idx)?)))
            .collect();
        every.sort_unstable();
        let mut all: Vec<Option<Community>> = vec![None; KINDS.len()];
        for &kind in &wanted {
            all[kind] = community(&mut every.iter().map(|e| e.1).collect(), kind);
        }
        let models = |communities: &mut dyn Iterator<Item = &Community>| -> Vec<usize> {
            communities
                .flat_map(|c| c.species.iter().flatten().copied())
                .collect()
        };
        let mut near = HashMap::new();
        let own = models(
            &mut self.realm_pack.communities[..self.realm_pack.own]
                .iter()
                .chain(&self.vanilla_pack.communities),
        );
        let areas = self.mixes.iter().map(|(&id, eco)| {
            let list = eco
                .communities
                .iter()
                .map(|&c| &self.realm_pack.communities[c]);
            (Some(id), models(&mut { list }))
        });
        for (area, list) in areas.chain(std::iter::once((None, own))) {
            for &kind in &wanted {
                if let Some(c) = community(&mut list.clone(), kind) {
                    near.insert((area, kind), c);
                }
            }
        }
        self.mixed = Some(Mixed { mix, near, all });
    }

    /// The community of the kind the mix rolls for the slot at (x, z); `None` for local
    /// trees. Woods tagged needleleaved keep their own while the mix has local ones.
    fn mixed_community(
        &self,
        x: i32,
        z: i32,
        eco: Option<u16>,
        height: i32,
        conifer_tagged: bool,
        allow: Allow,
    ) -> Option<&Community> {
        let mixed = self.mixed.as_ref()?;
        if conifer_tagged && mixed.mix.share[kinds::LOCAL] > 0 {
            return None;
        }
        let kind = mixed.mix.pick(Self::grove_roll(x, z, SALT_KIND));
        if kind == kinds::LOCAL {
            return None;
        }
        let area = eco.filter(|id| self.mixes.contains_key(id));
        let tol = height_tolerance(height);
        let near = mixed.near.get(&(area, kind)).filter(|c| {
            c.species
                .iter()
                .flatten()
                .filter(|&&i| {
                    self.sized(i, allow.range) && (self.entries[i].0.height - height).abs() <= tol
                })
                .count()
                >= 3
        });
        near.or(mixed.all[kind].as_ref())
    }

    pub fn set_shape(&mut self, shape: Shape) {
        self.shape = shape;
    }

    /// Height factor and share of big trees of the slot at (x, z): the general ones, with
    /// those of the kind the mix rolls there.
    fn asked(&self, x: i32, z: i32, conifer_tagged: bool) -> (f64, f64) {
        let shape = self.shape;
        let Some(mix) = shape.mix else {
            return (shape.height, shape.big);
        };
        let kind = if conifer_tagged && mix.share[kinds::LOCAL] > 0 {
            kinds::LOCAL
        } else {
            mix.pick(Self::grove_roll(x, z, SALT_KIND))
        };
        (
            shape.height * f64::from(mix.height[kind]) / 100.0,
            mix.big[kind].map_or(shape.big, |b| f64::from(b) / 100.0),
        )
    }

    /// Whether the slot at (x, z) asks for a big tree.
    pub fn big_slot(&self, x: i32, z: i32, conifer_tagged: bool) -> bool {
        let big = self.asked(x, z, conifer_tagged).1;
        big > 0.0 && crate::nature_args::roll(x, z, SALT_BIG) < big
    }

    fn shaped(&self, height: i32, x: i32, z: i32, conifer_tagged: bool, big: bool) -> i32 {
        let mut h = height;
        if big && self.big_slot(x, z, conifer_tagged) {
            let t = crate::nature_args::roll(x, z, SALT_BIG ^ 1);
            h = ((20.0 + t * 12.0) * self.scale).round() as i32;
        }
        let factor = self.asked(x, z, conifer_tagged).0;
        if factor != 1.0 {
            h = (f64::from(h) * factor).round() as i32;
        }
        match self.shape.range {
            Some((lo, hi)) => h.clamp(lo, hi),
            None => h.max(1),
        }
    }

    /// The model height in blocks the sliders make of `height` for the slot at (x, z).
    #[cfg(test)]
    pub fn shaped_height(&self, height: i32, x: i32, z: i32) -> i32 {
        self.shaped(height, x, z, false, true)
    }

    /// The height that sets how thick trees stand: big trees are a share of the trees,
    /// so their wide crowns must not make them rarer.
    pub fn crown_height(&self, height: i32, x: i32, z: i32) -> i32 {
        self.shaped(height, x, z, false, false)
    }

    pub fn schem(&self, idx: usize) -> &Schematic {
        &self.entries[idx].0
    }

    pub fn is_palm(&self, idx: usize) -> bool {
        self.palm.get(idx) == Some(&true)
    }

    /// Model height in blocks for a slot nothing measured.
    fn default_height(&self, x: i32, z: i32) -> i32 {
        ((default_height_m(x, z, self.size_weights.as_ref()) * self.scale).round() as i32).max(1)
    }

    /// `want` held under the size cap and the 1:1 giant gate, so communities are
    /// judged by what they can grow within it.
    fn capped_height(&self, want: i32, range: Option<(i32, i32)>) -> i32 {
        let gate = if self.scale >= 1.0 {
            i32::MAX
        } else {
            crate::trees::tree_library::size_cap_height(TreeSize::Tall)
        };
        match range {
            Some((lo, hi)) => want.clamp(lo, hi).min(gate),
            None => want.min(self.sizes.max_height()).min(gate),
        }
    }

    /// Whether a size may appear: the UI tier toggle AND a scale gate (Giant only at 1:1).
    fn size_allowed(&self, size: TreeSize) -> bool {
        if !self.sizes.allows(size) {
            return false;
        }
        match size {
            TreeSize::Giant => self.scale >= 1.0,
            _ => true,
        }
    }

    /// Whether model `i` is of a size asked for: within the height range where one is set,
    /// else of an allowed tier.
    fn sized(&self, i: usize, range: Option<(i32, i32)>) -> bool {
        let (schem, size, _) = &self.entries[i];
        match range {
            Some((lo, hi)) => {
                (lo..=hi).contains(&schem.height) && (*size != TreeSize::Giant || self.scale >= 1.0)
            }
            None => self.size_allowed(*size),
        }
    }

    /// Whether palms may grow in a cell with this mix.
    fn palms_at(&self, mix: Option<&EcoMix>) -> bool {
        mix.map_or(self.palms_default, |m| m.palms)
    }

    /// Whether `c` has a model within reach of `want` blocks.
    fn fits(&self, c: &Community, want: i32, allow: Allow) -> bool {
        let tol = height_tolerance(want);
        c.species.iter().flatten().any(|&i| {
            !(allow.no_palms && self.palm[i])
                && self.sized(i, allow.range)
                && (self.entries[i].0.height - want).abs() <= tol
        })
    }

    /// Whether model `i` may be picked: no palm where they are kept out, and within the
    /// size cap unless nothing of the community is.
    fn candidate(&self, i: usize, allow: Allow, any_capped: bool) -> bool {
        !(allow.no_palms && self.palm[i]) && (!any_capped || self.sized(i, allow.range))
    }

    /// The model of `c` closest to `want` blocks. The species is rolled among
    /// those with a model that close, then the trunk width roll picks within it.
    /// Past the size cap only where nothing under it is left: a tree beats a hole.
    fn choose_in_community(
        &self,
        c: &Community,
        x: i32,
        z: i32,
        want: i32,
        allow: Allow,
    ) -> Option<Choice> {
        let usable = |i: usize| !(allow.no_palms && self.palm[i]);
        let any_capped = c
            .species
            .iter()
            .flatten()
            .any(|&i| usable(i) && self.sized(i, allow.range));
        let cand = |i: usize| self.candidate(i, allow, any_capped);
        // Nothing under the cap: the community's smallest come closest to it.
        let want = if any_capped || allow.range.is_some() {
            want
        } else {
            c.species
                .iter()
                .flatten()
                .copied()
                .filter(|&i| usable(i))
                .map(|i| self.entries[i].0.height)
                .min()?
        };
        let dist = |i: usize| (self.entries[i].0.height - want).abs();
        let best = c
            .species
            .iter()
            .flatten()
            .copied()
            .filter(|&i| cand(i))
            .map(dist)
            .min()?;
        let tol = best + height_slack(want);
        let close = |i: usize| cand(i) && dist(i) <= tol;
        let counts: Vec<usize> = c
            .species
            .iter()
            .map(|sp| sp.iter().filter(|&&i| close(i)).count())
            .collect();
        let total: usize = counts.iter().sum();
        let mut r = (coord_hash(x + 31, z + 57) % total as u64) as usize;
        let mut chosen = 0;
        for (k, &n) in counts.iter().enumerate() {
            if r < n {
                chosen = k;
                break;
            }
            r -= n;
        }
        let pool: Vec<usize> = c.species[chosen]
            .iter()
            .copied()
            .filter(|&i| close(i))
            .collect();
        let roll = coord_hash(x + 5, z + 11) % 100;
        let target_wc: u8 = if roll < WIDTH_W1 {
            1
        } else if roll < WIDTH_W2 {
            2
        } else {
            3
        };
        let mut group: Vec<usize> = Vec::new();
        for wc in (1..=target_wc).rev() {
            group = pool
                .iter()
                .copied()
                .filter(|&i| self.entries[i].2 == wc)
                .collect();
            if !group.is_empty() {
                break;
            }
        }
        if group.is_empty() {
            group = pool;
        }
        let h = coord_hash(x + 313, z + 727) as usize;
        Some(Choice {
            picked: group[h % group.len()],
            species: chosen,
            want,
            any_capped,
        })
    }

    /// What stands in for a pick that does not fit, as beside a road: the rest of its
    /// species, then the community's other species, nearest height and slimmest trunk first.
    fn stand_ins(&self, c: &Community, choice: &Choice, allow: Allow) -> Vec<usize> {
        let cand = |i: usize| i != choice.picked && self.candidate(i, allow, choice.any_capped);
        let order = |i: &usize| {
            (
                (self.entries[*i].0.height - choice.want).abs(),
                self.entries[*i].2,
                *i,
            )
        };
        let mut own: Vec<usize> = c.species[choice.species]
            .iter()
            .copied()
            .filter(|&i| cand(i))
            .collect();
        own.sort_unstable_by_key(order);
        let mut rest: Vec<usize> = c
            .species
            .iter()
            .enumerate()
            .filter(|&(k, _)| k != choice.species)
            .flat_map(|(_, sp)| sp.iter().copied())
            .filter(|&i| cand(i))
            .collect();
        rest.sort_unstable_by_key(order);
        own.extend(rest);
        own
    }

    /// The model `choose_in_community` picks, and how it is turned. Where it fits in no
    /// turn, its stand-ins are tried in order.
    #[allow(clippy::too_many_arguments)]
    fn pick_in_community(
        &self,
        c: &Community,
        x: i32,
        z: i32,
        want: i32,
        allow: Allow,
        rot: u8,
        fits: Option<Fits>,
    ) -> Option<(usize, u8)> {
        let choice = self.choose_in_community(c, x, z, want, allow)?;
        let Some(fits) = fits else {
            return Some((choice.picked, rot));
        };
        if let Some(r) = turn_to_fit(choice.picked, rot, fits) {
            return Some((choice.picked, r));
        }
        self.stand_ins(c, &choice, allow)
            .into_iter()
            .find_map(|i| turn_to_fit(i, rot, fits).map(|r| (i, r)))
    }

    /// Choose a community for `habitat_hint`; on a montane cell lowland/wet swap to conifer.
    fn pick_community<'a>(
        &self,
        pack: &'a Pack,
        hint: Habitat,
        x: i32,
        z: i32,
        montane: bool,
    ) -> &'a Community {
        let eff_hint = if montane && matches!(hint, Habitat::Lowland | Habitat::Wet) {
            Habitat::Conifer
        } else {
            hint
        };
        let cand = pack
            .by_habitat
            .get(&eff_hint)
            .filter(|v| !v.is_empty())
            .or_else(|| pack.by_habitat.get(&hint).filter(|v| !v.is_empty()));
        let idx = match cand {
            Some(v) => {
                let n = crate::ground_generation::value_noise_01(x, z, 160);
                let k = ((n * v.len() as f64) as usize).min(v.len() - 1);
                v[k]
            }
            None => pack.default_idx,
        };
        &pack.communities[idx]
    }

    /// Weighted-pick roll: groves of one community, a fifth of the slots mixed at random.
    fn grove_roll(x: i32, z: i32, salt: u32) -> f64 {
        let h = coord_hash(x ^ salt as i32, z ^ 0x5A17);
        if h.is_multiple_of(5) {
            ((h >> 8) % 10_000) as f64 / 10_000.0
        } else {
            crate::ground_generation::patch_noise(x, z, GROVE_BLOCKS, salt)
        }
    }

    /// Community from an ecoregion's mix; `None` for a tagged conifer the mix lacks.
    /// One without a model near `height` gives way to one of the mix that has,
    /// then to the biome's sprinkle, before settling for the nearest it grows.
    fn pick_from_mix(
        &self,
        mix: &EcoMix,
        want: Want,
        x: i32,
        z: i32,
        height: i32,
        allow: Allow,
    ) -> Option<&Community> {
        let (place, tag) = want.pool();
        let pool = &mix.pools[place][tag];
        let roll = Self::grove_roll(x, z, SALT_MIX);
        let c = &self.realm_pack.communities[weighted(pool, roll)?];
        if self.fits(c, height, allow) {
            return Some(c);
        }
        let fitting = |pack: &Pack, pool: &[(usize, u32)]| -> Vec<(usize, u32)> {
            pool.iter()
                .copied()
                .filter(|&(i, _)| self.fits(&pack.communities[i], height, allow))
                .collect()
        };
        if let Some(i) = weighted(&fitting(&self.realm_pack, pool), roll) {
            return Some(&self.realm_pack.communities[i]);
        }
        let sprinkle = fitting(&self.vanilla_pack, &mix.vanilla[place][tag]);
        Some(
            weighted(&sprinkle, Self::grove_roll(x, z, SALT_VANILLA))
                .map_or(c, |i| &self.vanilla_pack.communities[i]),
        )
    }

    /// Vanilla sprinkle for the mix's biome; the pack's own conifers where it has none.
    fn pick_vanilla(&self, mix: &EcoMix, want: Want, x: i32, z: i32) -> &Community {
        let (place, tag) = want.pool();
        match weighted(
            &mix.vanilla[place][tag],
            Self::grove_roll(x, z, SALT_VANILLA),
        ) {
            Some(i) => &self.vanilla_pack.communities[i],
            None => self.pick_community(&self.vanilla_pack, Habitat::Conifer, x, z, want.montane),
        }
    }

    /// Side of the lattice cell that holds at most one trunk.
    pub fn base_spacing(&self) -> i32 {
        // Wider schem-pack canopies need more spacing to avoid overcrowded forests.
        if self.scale < 0.3 {
            7
        } else if self.scale < 0.7 {
            6
        } else {
            5
        }
    }

    /// Lattice for slots whose density the canopy map decided. Their odds already
    /// keep big crowns apart, so below 1:1 it can be fine enough for the small
    /// crowns a scaled-down forest needs.
    pub fn slot_spacing(&self, density_decided: bool) -> i32 {
        let micro = self.scale < crate::element_processing::tree::MICRO_TREE_MAX_SCALE;
        if density_decided && !micro && self.scale < 0.7 {
            4
        } else {
            self.base_spacing()
        }
    }

    /// WorldPainter community density (~10..150) -> fraction of slots that keep a tree.
    fn keep_prob(density: u32) -> f64 {
        (0.34 + density as f64 / 90.0).clamp(0.30, 1.0)
    }

    const GROVE_PERIOD: i32 = 22;

    /// Pick the trunk slot + schematic for a candidate cell, or `None` for a clearing.
    pub fn pick_slot(
        &self,
        x: i32,
        z: i32,
        hint: Habitat,
        elev_y: i32,
        req: SlotRequest,
    ) -> Option<(i32, i32, usize, u8)> {
        let s = self.slot_spacing(req.density_decided);
        let (sx, sz) = crate::trees::schematic::trunk_slot_s(x, z, s);
        let montane = self.is_montane(sx, sz, elev_y)
            && crate::ground_generation::value_noise_01(sx, sz, 64) < 0.6;
        let blend = coord_hash(sx + 7, sz + 13) % 100;
        let mix = req.eco.and_then(|e| self.mixes.get(&e.id));
        let allow = Allow {
            no_palms: !self.palms_at(mix),
            range: self.shape.range,
        };
        let height = req
            .want_height
            .unwrap_or_else(|| self.default_height(sx, sz));
        let conifer = req.tagged && hint == Habitat::Conifer;
        let height = self.capped_height(self.shaped(height, sx, sz, conifer, true), allow.range);
        let from_mix = mix.and_then(|mix| {
            let want = Want {
                tagged: req.tagged.then_some(hint),
                wet: req.wet_ground || (req.tagged && hint == Habitat::Wet),
                montane,
            };
            let vanilla = !self.vanilla_pack.is_empty();
            // Palms line a dry shore; conifer tags and wet ground keep their own trees.
            let shore = req.beach && !want.wet && want.tagged != Some(Habitat::Conifer);
            if let Some(c) = shore.then(|| self.beach_palms(mix, sx, sz)).flatten() {
                Some(c)
            } else if vanilla && (67..97).contains(&blend) {
                // The sprinkle only stands in for trees its models can reach.
                let sprinkle = self.pick_vanilla(mix, want, sx, sz);
                if self.fits(sprinkle, height, allow) {
                    Some(sprinkle)
                } else {
                    self.pick_from_mix(mix, want, sx, sz, height, allow)
                        .or(Some(sprinkle))
                }
            } else {
                self.pick_from_mix(mix, want, sx, sz, height, allow)
                    .or_else(|| vanilla.then(|| self.pick_vanilla(mix, want, sx, sz)))
            }
        });
        let community: &Community = if let Some(c) = from_mix {
            c
        } else if blend >= 97 {
            let n = self.realm_pack.own;
            if n == 0 {
                return None;
            }
            let ci = (coord_hash(sx + 5, sz + 9) % n as u64) as usize;
            let c = &self.realm_pack.communities[ci];
            if self.fits(c, height, allow) {
                c
            } else {
                self.pick_community(&self.realm_pack, hint, sx, sz, montane)
            }
        } else {
            let sprinkle = (blend >= 67 && !self.vanilla_pack.is_empty())
                .then(|| self.pick_community(&self.vanilla_pack, hint, sx, sz, montane))
                .filter(|c| self.fits(c, height, allow));
            sprinkle.unwrap_or_else(|| self.pick_community(&self.realm_pack, hint, sx, sz, montane))
        };
        // The grove noise invents clearings, which would thin the same trees
        // twice when the caller already measured the density.
        if !req.density_decided {
            let grove = crate::ground_generation::value_noise_01(sx, sz, Self::GROVE_PERIOD);
            let jitter = (coord_hash(sx ^ 0x71c3, sz ^ 0x2d9b) % 1000) as f64 / 1000.0;
            if grove * 0.82 + jitter * 0.18 >= Self::keep_prob(community.density) {
                return None;
            }
        }
        // The mix picks the kind after the clearings, so it changes which trees, not how many.
        let eco = req.eco.map(|e| e.id);
        let (community, allow) = match self.mixed_community(sx, sz, eco, height, conifer, allow) {
            Some(c) => (
                c,
                Allow {
                    no_palms: false,
                    ..allow
                },
            ),
            None => (community, allow),
        };
        let rot = (coord_hash(sx ^ 0x5bd1, sz ^ 0x9e37) % 4) as u8;
        // So does the wild forest of the place, which gives way to a mix asked for.
        let wild = req.wood.filter(|_| self.mixed.is_none()).and_then(|wood| {
            let tag = req.tagged.then_some(hint);
            let (c, want) = self.wild_tree(wood, tag, sx, sz, req.want_height, allow)?;
            self.pick_in_community(c, sx, sz, want, allow, rot, req.fits)
        });
        if let Some((idx, rot)) = wild {
            return Some((sx, sz, idx, rot));
        }
        let (idx, rot) = self.pick_in_community(community, sx, sz, height, allow, rot, req.fits)?;
        Some((sx, sz, idx, rot))
    }

    /// A mapped tree keeps its position and is never thinned. Its genus comes first,
    /// then the community's species of its leaf type.
    #[cfg(test)]
    pub fn pick_mapped(
        &self,
        x: i32,
        z: i32,
        hint: Habitat,
        elev_y: i32,
        req: MappedRequest,
    ) -> Option<(i32, i32, usize, u8)> {
        self.mapped_pick(x, z, hint, elev_y, req)
            .map(|p| (x, z, p.model, p.rot))
    }

    /// What a mapped tree grows as. Its genus comes first, then the community's species
    /// of its leaf type, then the community.
    pub fn mapped_pick<'a>(
        &'a self,
        x: i32,
        z: i32,
        hint: Habitat,
        elev_y: i32,
        req: MappedRequest,
    ) -> Option<MappedPick<'a>> {
        let rot = (coord_hash(x ^ 0x5bd1, z ^ 0x9e37) % 4) as u8;
        let mix = req.eco.and_then(|e| self.mixes.get(&e.id));
        let allow = Allow {
            no_palms: !self.palms_at(mix),
            range: self.shape.range.filter(|_| req.sliders),
        };
        let height = req.want_height.unwrap_or_else(|| self.default_height(x, z));
        let height = if req.sliders {
            self.shaped(height, x, z, req.conifer == Some(true), true)
        } else {
            height
        };
        let height = self.capped_height(height, allow.range);
        let montane = self.is_montane(x, z, elev_y)
            && crate::ground_generation::value_noise_01(x, z, 64) < 0.6;
        let want = Want {
            tagged: req.conifer.map(|c| {
                if c {
                    Habitat::Conifer
                } else {
                    Habitat::Lowland
                }
            }),
            wet: hint == Habitat::Wet,
            montane,
        };
        let beach = mix
            .filter(|_| req.beach && !want.wet && req.conifer != Some(true))
            .and_then(|m| self.beach_palms(m, x, z));
        let community = beach
            .or_else(|| mix.and_then(|m| self.pick_from_mix(m, want, x, z, height, allow)))
            .unwrap_or_else(|| self.pick_community(&self.realm_pack, hint, x, z, montane));
        let pick = |own: Cow<'a, Community>, own_no_palms: bool, fallback: bool| {
            let own_allow = Allow {
                no_palms: own_no_palms,
                ..allow
            };
            let choice = self.choose_in_community(&own, x, z, height, own_allow)?;
            Some(MappedPick {
                lib: self,
                model: choice.picked,
                own,
                own_allow,
                choice,
                community: fallback.then_some(community),
                allow,
                x,
                z,
                height,
                rot,
            })
        };
        let pool = |species: Vec<Vec<usize>>| {
            (!species.is_empty()).then(|| {
                Cow::Owned(Community {
                    name: String::new(),
                    habitat: hint,
                    species,
                    names: Vec::new(),
                    genera: Vec::new(),
                    density: 0,
                })
            })
        };
        // With the sliders on mapped trees too, the mix takes the place of the genus.
        if let Some(c) = req
            .sliders
            .then(|| {
                let eco = req.eco.map(|e| e.id);
                self.mixed_community(x, z, eco, height, req.conifer == Some(true), allow)
            })
            .flatten()
        {
            return pick(Cow::Borrowed(c), false, false);
        }
        let mix_communities = || {
            mix.into_iter()
                .flat_map(|m| &m.communities)
                .map(|&c| &self.realm_pack.communities[c])
        };
        // A mapped genus is what stands there, planted palm or not.
        if let Some(genus) = req.genus {
            let same = |g: &str| g.eq_ignore_ascii_case(genus);
            let green = genus == crate::nature_region::trees::GREEN_PLUM;
            let stand_in = self.planted.get(genus).filter(|_| green);
            let found = stand_in
                .and_then(|c| pick(Cow::Borrowed(c), false, true))
                .or_else(|| {
                    pool(species_where(mix_communities(), same)).and_then(|p| pick(p, false, true))
                })
                .or_else(|| {
                    [&self.realm_pack, &self.vanilla_pack]
                        .into_iter()
                        .find_map(|pack| {
                            pool(species_where(&pack.communities, same))
                                .and_then(|p| pick(p, false, true))
                        })
                })
                .or_else(|| pick(Cow::Borrowed(self.planted.get(genus)?), false, true));
            if found.is_some() {
                return found;
            }
        }
        let of_type = req.conifer.and_then(|conifer| {
            let of_type = |g: &str| crate::trees::mapped::is_conifer_genus(g) == conifer;
            pool(species_where([community], of_type))
                .and_then(|p| pick(p, allow.no_palms, true))
                .or_else(|| {
                    pool(species_where(mix_communities(), of_type))
                        .and_then(|p| pick(p, allow.no_palms, true))
                })
                .or_else(|| {
                    pool(species_where(&self.realm_pack.communities, of_type))
                        .and_then(|p| pick(p, allow.no_palms, true))
                })
        });
        of_type
            .or_else(|| pick(Cow::Borrowed(community), allow.no_palms, false))
            // A mapped tree always stands, even if only a palm is left to stand for it.
            .or_else(|| pick(Cow::Borrowed(community), false, false))
    }

    pub fn report(&self) {
        let (mut s, mut m, mut b, mut t, mut g) = (0u32, 0u32, 0u32, 0u32, 0u32);
        for (_, size, _) in &self.entries {
            match size {
                TreeSize::Small => s += 1,
                TreeSize::Medium => m += 1,
                TreeSize::Big => b += 1,
                TreeSize::Tall => t += 1,
                TreeSize::Giant => g += 1,
            }
        }
        let on = |v: bool| if v { "on" } else { "off" };
        println!(
            "Region tree pack loaded: realm {} - {} regional trees ({} communities) + {} vanilla sprinkle trees ({} communities)",
            self.realm,
            self.total_realm,
            self.realm_pack.own,
            self.total_vanilla,
            self.vanilla_pack.communities.len(),
        );
        let borrowed = self.realm_pack.communities.len() - self.realm_pack.own;
        if !self.mixes.is_empty() {
            println!(
                "  ecoregions: {} mapped, {} extra communities ({} trees)",
                self.mixes.len(),
                borrowed,
                self.entries.len() - self.total_realm - self.total_vanilla,
            );
        }
        println!(
            "  size tiers [schems]: small {} [{}], medium {} [{}], big {} [{}], tall {} [{}], giant {} [{}]",
            s, on(self.sizes.small),
            m, on(self.sizes.medium),
            b, on(self.sizes.big),
            t, on(self.sizes.tall),
            g, on(self.sizes.giant),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_height_sliders_shape_what_a_slot_asks_for() {
        let source = TreePackSource::embedded("eur");
        let mut lib =
            RegionLibrary::load(&source, 1.0, 0, 1.0, SizeFilter::default(), false).unwrap();
        assert_eq!(
            lib.shaped_height(14, 3, 4),
            14,
            "the default changes nothing"
        );
        lib.set_shape(Shape {
            height: 1.5,
            ..Shape::default()
        });
        assert_eq!(lib.shaped_height(14, 3, 4), 21);
        lib.set_shape(Shape {
            height: 1.5,
            range: Some((6, 12)),
            big: 0.0,
            mix: None,
        });
        assert_eq!(lib.shaped_height(14, 3, 4), 12);
        // Every slot of a wood picks a model inside the range.
        let mut out = 0;
        for x in (0..400).step_by(5) {
            let req = SlotRequest {
                want_height: Some(30),
                density_decided: true,
                ..SlotRequest::default()
            };
            let (_, _, idx, _) = lib.pick_slot(x, 7, Habitat::Lowland, 0, req).unwrap();
            out += u32::from(!(6..=12).contains(&lib.schem(idx).height));
        }
        assert_eq!(out, 0);
        lib.set_shape(Shape {
            big: 0.5,
            ..Shape::default()
        });
        let big = (0..1000)
            .filter(|&x| (20..=32).contains(&lib.shaped_height(8, x, 0)))
            .count();
        assert!((430..570).contains(&big), "{big}");
    }

    #[test]
    fn a_mix_gives_its_shares_of_kinds() {
        let source = TreePackSource::embedded("eur");
        let load = |mix: &str| {
            let mut lib =
                RegionLibrary::load(&source, 1.0, 0, 1.0, SizeFilter::default(), false).unwrap();
            lib.set_mix(mix.parse().unwrap());
            lib
        };
        let shares = |lib: &RegionLibrary, hint: Habitat, tagged: bool| {
            let mut n = [0u32; 3];
            let req = SlotRequest {
                density_decided: true,
                tagged,
                ..SlotRequest::default()
            };
            for x in (0..600).step_by(5) {
                for z in (0..600).step_by(5) {
                    let (_, _, idx, _) = lib.pick_slot(x, z, hint, 0, req).unwrap();
                    let kind = kinds::kind_of(lib.schem(idx));
                    n[match kind {
                        3 => 0,
                        8 => 1,
                        _ => 2,
                    }] += 1;
                }
            }
            n.map(|c| f64::from(c) / 144.0)
        };
        let [spruce, cherry, other] = shares(&load("spruce=30,cherry=70"), Habitat::Lowland, false);
        assert!((spruce - 30.0).abs() < 3.0, "spruce {spruce} other {other}");
        assert!((cherry - 70.0).abs() < 3.0, "cherry {cherry}");
        // Needleleaved woods keep conifers while the mix has local trees, and only then.
        let half = load("local=50,cherry=50");
        let [_, cherry, _] = shares(&half, Habitat::Conifer, true);
        assert!(cherry < 1.0, "{cherry}");
        let [_, cherry, _] = shares(&half, Habitat::Lowland, false);
        assert!((44.0..58.0).contains(&cherry), "{cherry}");
        let [_, cherry, _] = shares(&load("cherry=1"), Habitat::Conifer, true);
        assert!(cherry > 99.0, "{cherry}");
    }

    #[test]
    fn habitat_parse() {
        assert_eq!(Habitat::parse("conifer"), Habitat::Conifer);
        assert_eq!(Habitat::parse("anything"), Habitat::Lowland);
    }

    #[test]
    fn palm_detection() {
        assert!(is_palm("Cocos_nucifera"));
        assert!(is_palm("Roystonea_regia"));
        assert!(is_palm("Areca_catechu"));
        assert!(!is_palm("Quercus_alba"));
        // A Japanese maple is no palm.
        assert!(!is_palm("Acer_palmatum"));
    }

    #[test]
    fn montane_starts_at_the_same_real_height_whatever_the_compression() {
        let src = TreePackSource::embedded("eur");
        let base = -62;
        let lib = |bpm: f64| {
            RegionLibrary::load(&src, 1.0, base, bpm, SizeFilter::default(), false)
                .expect("load eur")
        };

        let uncompressed = lib(1.0);
        assert!(!uncompressed.is_montane(0, 0, base + 450));
        assert!(uncompressed.is_montane(0, 0, base + 451));

        // Alps at scale 1 with the vanilla ceiling: 4441 m squeezed into 366 blocks,
        // so 450 m above the base lands 37.1 blocks up.
        let compressed = lib(366.0 / 4441.0);
        assert!(!compressed.is_montane(0, 0, base + 37));
        assert!(compressed.is_montane(0, 0, base + 38));
    }

    #[test]
    fn ena_palm_gate_removes_trees() {
        let src = TreePackSource::embedded("ena");
        let incl = RegionLibrary::load(&src, 1.0, -62, 1.0, SizeFilter::default(), false).unwrap();
        let excl = RegionLibrary::load(&src, 1.0, -62, 1.0, SizeFilter::default(), true).unwrap();
        assert!(
            excl.total_realm < incl.total_realm,
            "palm gate should drop ena palm trees ({} vs {})",
            excl.total_realm,
            incl.total_realm
        );
    }

    #[test]
    fn embedded_eur_loads_and_picks() {
        let src = TreePackSource::embedded("eur");
        let lib = RegionLibrary::load(&src, 1.0, -62, 1.0, SizeFilter::default(), false)
            .expect("load eur");
        assert!(lib.total_realm > 0);
        for k in 0..200 {
            if let Some((_, _, idx, _)) =
                lib.pick_slot(k * 3, k * 7, Habitat::Lowland, 0, SlotRequest::default())
            {
                assert!(idx < lib.entries.len());
            }
        }
    }

    /// A fit check that takes every model changes no pick. One that refuses the turn
    /// picked turns the model; one that refuses the model gets a stand-in, the same
    /// species first, and only one that refuses everything leaves the slot empty.
    #[test]
    fn a_model_that_does_not_fit_gives_way_to_one_that_does() {
        let src = TreePackSource::embedded("eur");
        let lib = RegionLibrary::load(&src, 1.0, -62, 1.0, SizeFilter::default(), false)
            .expect("load eur");
        let species_of = |idx: usize| {
            [&lib.realm_pack, &lib.vanilla_pack]
                .iter()
                .flat_map(|p| &p.communities)
                .flat_map(|c| &c.species)
                .find(|sp| sp.contains(&idx))
                .cloned()
                .unwrap_or_default()
        };
        let (mut picks, mut same_species) = (0, 0);
        for k in 0..300 {
            let (x, z) = (k * 11 % 997 * 5, k * 7 % 991 * 5);
            let req = SlotRequest {
                density_decided: true,
                ..Default::default()
            };
            let Some((sx, sz, idx, rot)) = lib.pick_slot(x, z, Habitat::Lowland, 0, req) else {
                continue;
            };
            picks += 1;
            let any = |_: usize, _: u8| true;
            let all = SlotRequest {
                fits: Some(&any),
                ..req
            };
            assert_eq!(
                lib.pick_slot(x, z, Habitat::Lowland, 0, all),
                Some((sx, sz, idx, rot))
            );
            let other_turn = |i: usize, r: u8| !(i == idx && r == rot);
            let turned = SlotRequest {
                fits: Some(&other_turn),
                ..req
            };
            assert_eq!(
                lib.pick_slot(x, z, Habitat::Lowland, 0, turned),
                Some((sx, sz, idx, (rot + 1) % 4))
            );
            let other_model = |i: usize, _: u8| i != idx;
            let stand_in = SlotRequest {
                fits: Some(&other_model),
                ..req
            };
            if let Some((_, _, i, _)) = lib.pick_slot(x, z, Habitat::Lowland, 0, stand_in) {
                assert_ne!(i, idx);
                if species_of(idx).contains(&i) {
                    same_species += 1;
                }
            }
            let none = |_: usize, _: u8| false;
            let nothing = SlotRequest {
                fits: Some(&none),
                ..req
            };
            assert_eq!(lib.pick_slot(x, z, Habitat::Lowland, 0, nothing), None);
        }
        assert!(picks > 100, "{picks} picks");
        assert!(
            same_species * 2 > picks,
            "a species' own models stand in first: {same_species} of {picks}"
        );
    }

    /// Entry indices of every pack species whose genus passes `keep`.
    fn entries_where(lib: &RegionLibrary, keep: impl Fn(&str) -> bool) -> Vec<usize> {
        [&lib.realm_pack, &lib.vanilla_pack]
            .iter()
            .flat_map(|p| &p.communities)
            .flat_map(|c| c.species.iter().zip(&c.genera))
            .filter(|(_, g)| keep(g))
            .flat_map(|(sp, _)| sp.iter().copied())
            .collect()
    }

    // A mapped tree is a tree for sure: it is never thinned out and stays where it was mapped.
    #[test]
    fn mapped_trees_are_never_dropped_or_moved() {
        let src = TreePackSource::embedded("eur");
        let lib = RegionLibrary::load(&src, 1.0, -62, 1.0, SizeFilter::default(), false).unwrap();
        for k in 0..2000 {
            let (x, z) = (k * 37 % 3001 - 1500, k * 91 % 2999 - 1500);
            let picked = lib.pick_mapped(x, z, Habitat::Lowland, 0, MappedRequest::default());
            let (sx, sz, idx, _) = picked.expect("a mapped tree always gets a model");
            assert_eq!((sx, sz), (x, z));
            assert!(idx < lib.entries.len());
        }
    }

    #[test]
    fn mapped_trees_stand_in_every_mix() {
        for (pack, eco, lat) in [("eur", 795, 41.9), ("ena", 330, 35.8), ("sam", 576, 34.6)] {
            let lib = with_ecoregions(pack, &[eco], lat);
            for conifer in [None, Some(true), Some(false)] {
                for k in 0..500 {
                    let (x, z) = (k * 37 % 3001 - 1500, k * 91 % 2999 - 1500);
                    let req = MappedRequest {
                        conifer,
                        eco: crate::ecoregion::lookup(eco),
                        ..Default::default()
                    };
                    let picked = lib.pick_mapped(x, z, Habitat::Lowland, 0, req);
                    assert!(picked.is_some(), "{pack} {eco} {conifer:?}");
                }
            }
        }
    }

    #[test]
    fn mapped_genus_and_leaf_type_steer_the_model() {
        let src = TreePackSource::embedded("eur");
        let lib = RegionLibrary::load(&src, 1.0, -62, 1.0, SizeFilter::default(), false).unwrap();
        let tilia = entries_where(&lib, |g| g == "Tilia");
        let conifers = entries_where(&lib, crate::trees::mapped::is_conifer_genus);
        assert!(!tilia.is_empty() && !conifers.is_empty());
        for k in 0..500 {
            let (x, z) = (k * 13, k * 29);
            let lime = MappedRequest {
                genus: Some("Tilia"),
                conifer: Some(false),
                ..Default::default()
            };
            let (_, _, idx, _) = lib.pick_mapped(x, z, Habitat::Lowland, 0, lime).unwrap();
            assert!(tilia.contains(&idx), "a mapped lime gets a lime");

            // No Robinia in the pack: any broadleaf, but never a conifer.
            let robinia = MappedRequest {
                genus: Some("Robinia"),
                conifer: Some(false),
                ..Default::default()
            };
            let (_, _, idx, _) = lib.pick_mapped(x, z, Habitat::Lowland, 0, robinia).unwrap();
            assert!(
                !conifers.contains(&idx),
                "a broadleaf never becomes a conifer"
            );
        }
    }

    /// Where a mapped lime's model does not fit, every model it may move as is a lime, the
    /// one picked first; only after those come the community's, and an untagged tree,
    /// whose own pool is its community, has nothing further to fall back on.
    #[test]
    fn a_mapped_tree_keeps_its_genus_before_its_community() {
        let src = TreePackSource::embedded("eur");
        let lib = RegionLibrary::load(&src, 1.0, -62, 1.0, SizeFilter::default(), false).unwrap();
        let tilia = entries_where(&lib, |g| g == "Tilia");
        for k in 0..200 {
            let (x, z) = (k * 13, k * 29);
            let lime = MappedRequest {
                genus: Some("Tilia"),
                ..Default::default()
            };
            let pick = lib.mapped_pick(x, z, Habitat::Lowland, 0, lime).unwrap();
            let own = pick.own_models();
            assert_eq!(own[0], pick.model);
            assert!(
                own.iter().all(|i| tilia.contains(i)),
                "only limes of its own"
            );
            assert!(!pick.community_models().is_empty());

            let untagged = lib
                .mapped_pick(x, z, Habitat::Lowland, 0, MappedRequest::default())
                .unwrap();
            assert!(untagged.own_models().len() > 1);
            assert!(untagged.community_models().is_empty());
        }
    }

    #[test]
    fn street_trees_try_turning_before_changing_shape_and_keep_their_genus_and_height() {
        let src = TreePackSource::embedded("eur");
        let lib = RegionLibrary::load(&src, 1.0, -62, 1.0, SizeFilter::default(), false).unwrap();
        let tilia = entries_where(&lib, |g| g == "Tilia");
        let mut alternatives = 0;
        for height in 5..=22 {
            let lime = MappedRequest {
                genus: Some("Tilia"),
                want_height: Some(height),
                ..Default::default()
            };
            let pick = lib.mapped_pick(11, 12, Habitat::Lowland, 0, lime).unwrap();
            let turn = (pick.rot + 1) % 4;
            assert_eq!(
                pick.street_variant(&|_, r| r == turn),
                Some((pick.model, turn))
            );
            assert_eq!(pick.street_variant(&|i, _| !tilia.contains(&i)), None);
            if let Some((i, _)) = pick.street_variant(&|i, _| i != pick.model) {
                alternatives += 1;
                let error = |i| (lib.schem(i).height - height).abs();
                assert!(tilia.contains(&i));
                assert!(error(i) <= error(pick.model).max(height_slack(height)));
            }
        }
        assert!(alternatives > 0);
    }

    /// Heights of the models a run of slots plants for `want` blocks.
    fn heights_for(lib: &RegionLibrary, want: Option<i32>) -> Vec<i32> {
        let req = SlotRequest {
            want_height: want,
            density_decided: true,
            ..Default::default()
        };
        (0..2000)
            .filter_map(|k| lib.pick_slot(k * 3, k * 7, Habitat::Lowland, 0, req))
            .map(|(_, _, idx, _)| lib.entries[idx].0.height)
            .collect()
    }

    fn median(v: &mut [i32]) -> i32 {
        v.sort_unstable();
        v[v.len() / 2]
    }

    // The slot asks for a height, and the model it gets is the nearest one: a
    // 20 m crown is no longer a uniform roll over every tree of 13 to 20 blocks.
    #[test]
    fn picks_the_model_nearest_the_wanted_height() {
        let src = TreePackSource::embedded("eur");
        let lib = RegionLibrary::load(&src, 1.0, -62, 1.0, SizeFilter::default(), false)
            .expect("load eur");
        let mut last = 0;
        for want in [5, 10, 15, 20, 25] {
            let mut got = heights_for(&lib, Some(want));
            assert!(got.len() > 1000, "every slot still gets a tree");
            let close = got
                .iter()
                .filter(|&&h| (h - want).abs() <= height_tolerance(want))
                .count();
            assert!(close * 10 > got.len() * 8, "want {want}: {got:?}");
            let m = median(&mut got);
            assert!(m > last, "medians must rise with the wanted height");
            last = m;
        }
        // The height does not change how many trees stand, only which.
        let plain = heights_for(&lib, None).len();
        assert_eq!(plain, heights_for(&lib, Some(5)).len());
        assert_eq!(plain, heights_for(&lib, Some(25)).len());
    }

    // The user's cap outranks the canopy: asking for a 30 m crown under a Small
    // cap picks the tallest small models, never anything past the cap where the
    // community has something under it.
    #[test]
    fn max_tree_size_clamps_the_wanted_height() {
        let src = TreePackSource::embedded("eur");
        let lib = RegionLibrary::load(
            &src,
            1.0,
            -62,
            1.0,
            SizeFilter::up_to(TreeSize::Small),
            false,
        )
        .expect("load eur");
        let got = heights_for(&lib, Some(30));
        assert!(got.len() > 1000, "the cap must not empty the pack");
        // Communities with nothing that small stand in their own smallest.
        let small = got.iter().filter(|&&h| h <= 6).count();
        assert!(small * 2 > got.len(), "{got:?}");
        assert!(got.iter().all(|&h| h <= 12), "{got:?}");
    }

    #[test]
    fn crowns_grow_with_the_model() {
        let src = TreePackSource::embedded("eur");
        let lib = RegionLibrary::load(&src, 1.0, -62, 1.0, SizeFilter::default(), false)
            .expect("load eur");
        let (small, mid, tall) = (
            lib.crown_columns(5),
            lib.crown_columns(15),
            lib.crown_columns(30),
        );
        assert!(small < mid && mid < tall, "{small} {mid} {tall}");
        assert!((10.0..80.0).contains(&small), "{small}");
        assert!((60.0..400.0).contains(&tall), "{tall}");
        // Past the table it holds the tallest models' crown.
        assert_eq!(
            lib.crown_columns(500),
            lib.crown_columns(CROWN_TABLE_MAX as i32)
        );
    }

    #[test]
    fn crowns_follow_the_size_cap() {
        let src = TreePackSource::embedded("eur");
        let load = |sizes| RegionLibrary::load(&src, 1.0, -62, 1.0, sizes, false).expect("eur");
        let capped = load(SizeFilter::up_to(TreeSize::Small));
        let full = load(SizeFilter::default());
        assert_eq!(capped.crown_columns(25), capped.crown_columns(6));
        assert!(full.crown_columns(25) > full.crown_columns(6));
    }

    #[test]
    fn yellow_cedar_grows_in_needleleaved_stands_only() {
        let lib = with_ecoregions("wna", &[364], 47.6);
        let req = SlotRequest {
            tagged: true,
            ..Default::default()
        };
        let conifers = planted(&lib, 364, req, Habitat::Conifer, 0);
        let broadleaves = planted(&lib, 364, req, Habitat::Lowland, 0);
        assert!(
            conifers.contains_key("Callitropsis_nootkatensis"),
            "{conifers:?}"
        );
        assert!(
            !broadleaves.contains_key("Callitropsis_nootkatensis"),
            "{broadleaves:?}"
        );
    }

    #[test]
    fn unmeasured_slots_get_plausible_heights() {
        let mut hs: Vec<f64> = (0..5000)
            .map(|k| default_height_m(k * 13, k * 7, None))
            .collect();
        assert!(hs.iter().all(|h| (4.0..=32.0).contains(h)));
        hs.sort_by(f64::total_cmp);
        let (med, p95) = (hs[hs.len() / 2], hs[hs.len() * 95 / 100]);
        assert!((9.0..15.0).contains(&med), "median {med}");
        assert!((18.0..27.0).contains(&p95), "p95 {p95}");
    }

    // In Berlin's mixed forest a 25 m crown must not land on the sprinkle's
    // 10-block oaks or a hazel thicket: those give way to a community that
    // grows trees that tall.
    #[test]
    fn a_tall_crown_finds_a_community_that_grows_it() {
        let lib = with_ecoregions("eur", &[654], 52.5);
        for (want, lo, hi) in [(25, 19, 31), (6, 2, 9)] {
            let req = SlotRequest {
                want_height: Some(want),
                eco: crate::ecoregion::lookup(654),
                density_decided: true,
                ..Default::default()
            };
            let mut got: Vec<i32> = (0..3000)
                .filter_map(|k| {
                    lib.pick_slot(k * 11 % 997 * 5, k * 7 % 991 * 5, Habitat::Lowland, 0, req)
                })
                .map(|(_, _, idx, _)| lib.entries[idx].0.height)
                .collect();
            assert!(got.len() > 1000);
            let close = got.iter().filter(|&&h| (lo..=hi).contains(&h)).count();
            assert!(
                close * 10 > got.len() * 8,
                "want {want}: median {}",
                median(&mut got)
            );
        }
    }

    #[test]
    fn a_crown_the_mix_cannot_reach_borrows_the_sprinkle() {
        // The Puget mix grows nothing under 4 blocks; the sprinkle's shrubs do.
        let lib = with_ecoregions("wna", &[364], 47.6);
        let req = SlotRequest {
            want_height: Some(1),
            eco: crate::ecoregion::lookup(364),
            density_decided: true,
            ..Default::default()
        };
        let mut got: Vec<i32> = (0..3000)
            .filter_map(|k| {
                lib.pick_slot(k * 11 % 997 * 5, k * 7 % 991 * 5, Habitat::Lowland, 0, req)
            })
            .map(|(_, _, idx, _)| lib.entries[idx].0.height)
            .collect();
        assert!(got.len() > 1000);
        let close = got.iter().filter(|&&h| h <= 3).count();
        assert!(close * 10 > got.len() * 8, "median {}", median(&mut got));
    }

    #[test]
    fn every_ecoregion_has_small_and_medium_trees() {
        let mut by_pack: HashMap<&str, Vec<u16>> = HashMap::new();
        for id in 0..2000u16 {
            if let Some((pack, _)) = crate::ecoregion::tree_mix(id) {
                by_pack.entry(pack).or_default().push(id);
            }
        }
        assert!(by_pack.values().map(Vec::len).sum::<usize>() > 800);
        for (pack, ids) in by_pack {
            let src = TreePackSource::embedded(pack);
            let mut lib = RegionLibrary::load(&src, 1.0, -62, 1.0, SizeFilter::default(), false)
                .expect("load pack");
            lib.attach_ecoregions(&ids, 30.0);
            for id in ids {
                let mix = &lib.mixes[&id];
                let mut small: HashSet<&str> = HashSet::new();
                let mut medium: HashSet<&str> = HashSet::new();
                let pools = [
                    (&lib.realm_pack, &mix.pools[PLAIN][UNTAGGED]),
                    (&lib.vanilla_pack, &mix.vanilla[PLAIN][UNTAGGED]),
                ];
                for (pack, pool) in pools {
                    for &(c, _) in pool {
                        let c = &pack.communities[c];
                        for (models, name) in c.species.iter().zip(&c.names) {
                            for &i in models {
                                let h = lib.entries[i].0.height;
                                if h <= 6 {
                                    small.insert(name);
                                } else if h <= 12 {
                                    medium.insert(name);
                                }
                            }
                        }
                    }
                }
                assert!(small.len() >= 3, "ecoregion {id}: small {small:?}");
                assert!(medium.len() >= 2, "ecoregion {id}: medium {medium:?}");
            }
        }
    }

    /// A library for `pack` with the given ecoregions attached.
    fn with_ecoregions(pack: &str, ids: &[u16], abs_lat: f64) -> RegionLibrary {
        let src = TreePackSource::embedded(pack);
        let mut lib = RegionLibrary::load(&src, 1.0, -62, 1.0, SizeFilter::default(), false)
            .expect("load pack");
        lib.attach_ecoregions(ids, abs_lat);
        lib
    }

    /// Names of the species a run of slots in `eco` plants, with how often.
    fn planted(
        lib: &RegionLibrary,
        eco: u16,
        req: SlotRequest,
        hint: Habitat,
        elev: i32,
    ) -> HashMap<String, u32> {
        let names: HashMap<usize, String> = lib
            .realm_pack
            .communities
            .iter()
            .chain(&lib.vanilla_pack.communities)
            .flat_map(|c| c.species.iter().zip(&c.names))
            .flat_map(|(sp, n)| sp.iter().map(move |&i| (i, n.clone())))
            .collect();
        let req = SlotRequest {
            eco: crate::ecoregion::lookup(eco),
            density_decided: true,
            ..req
        };
        let mut out: HashMap<String, u32> = HashMap::new();
        for k in 0..3000 {
            if let Some((_, _, idx, _)) =
                lib.pick_slot(k * 11 % 997 * 5, k * 7 % 991 * 5, hint, elev, req)
            {
                *out.entry(names[&idx].clone()).or_default() += 1;
            }
        }
        out
    }

    #[test]
    fn every_ecoregion_mix_resolves() {
        let mut by_pack: HashMap<&str, Vec<u16>> = HashMap::new();
        for id in 0..900u16 {
            if let Some((pack, _)) = crate::ecoregion::tree_mix(id) {
                by_pack.entry(pack).or_default().push(id);
            }
        }
        assert!(by_pack.values().map(Vec::len).sum::<usize>() > 800);
        for (pack, ids) in by_pack {
            let mut lib = with_ecoregions(pack, &ids, 30.0);
            let mut manifests = HashMap::new();
            for &id in &ids {
                let mix = lib
                    .mixes
                    .get(&id)
                    .unwrap_or_else(|| panic!("ecoregion {id} in {pack}"));
                assert!(!mix.vanilla[PLAIN][UNTAGGED].is_empty(), "vanilla for {id}");
                let (_, mix) = crate::ecoregion::tree_mix(id).unwrap();
                for spec in parse_mix(mix) {
                    let resolved = lib.resolve_community(&spec, &mut manifests);
                    assert!(resolved.is_some(), "ecoregion {id}: {}", spec.key);
                }
            }
        }
    }

    #[test]
    fn humid_pampas_grows_pampas_trees() {
        let lib = with_ecoregions("sam", &[576], 34.6);
        let got = planted(&lib, 576, SlotRequest::default(), Habitat::Conifer, 0);
        assert!(got.values().sum::<u32>() > 1000);
        for rainforest in [
            "Hevea_brasiliensis",
            "Nothofagus_betuloides",
            "Araucaria_araucana",
        ] {
            assert!(
                !got.contains_key(rainforest),
                "{rainforest} in the Pampas: {got:?}"
            );
        }
        assert!(got.contains_key("Phytolacca_dioica"), "{got:?}");
        // The eucalyptus windbreaks come from the Australian pack.
        assert!(got.keys().any(|n| n.starts_with("Eucalyptus")), "{got:?}");
    }

    #[test]
    fn montane_and_wet_ground_take_their_niche() {
        let lib = with_ecoregions("eur", &[689], 46.0);
        let vanilla: Vec<&String> = lib
            .vanilla_pack
            .communities
            .iter()
            .flat_map(|c| &c.names)
            .collect();
        let regional = |got: &HashMap<String, u32>| -> u32 {
            got.iter()
                .filter(|(n, _)| !vanilla.contains(n))
                .map(|(_, &c)| c)
                .sum()
        };
        let wet_req = SlotRequest {
            wet_ground: true,
            ..Default::default()
        };
        let wet = planted(&lib, 689, wet_req, Habitat::Lowland, 0);
        let riparian: u32 = [
            "Alnus_glutinosa",
            "Populus_nigra",
            "Salix_alba",
            "Ulmus_minor",
        ]
        .iter()
        .filter_map(|n| wet.get(*n))
        .sum();
        assert!(
            riparian > 0 && riparian == regional(&wet),
            "wet ground: {wet:?}"
        );

        // Up the mountain the beech thins out and the alpine conifers take over.
        let low = planted(&lib, 689, SlotRequest::default(), Habitat::Lowland, 0);
        let high = planted(
            &lib,
            689,
            SlotRequest::default(),
            Habitat::Lowland,
            -62 + 2000,
        );
        let beech = |got: &HashMap<String, u32>| got.get("Fagus_sylvatica").copied().unwrap_or(0);
        assert!(beech(&high) * 2 < beech(&low), "low {low:?} high {high:?}");
        assert!(high.contains_key("Pinus_cembra"), "{high:?}");
    }

    #[test]
    fn palms_follow_the_ecoregion() {
        // Rome plants Canary palms; the Piedmont above 35 degrees keeps its palmetto out.
        let rome = with_ecoregions("eur", &[795], 41.9);
        let got = planted(&rome, 795, SlotRequest::default(), Habitat::Lowland, 0);
        assert!(got.contains_key("Phoenix_canariensis"), "{got:?}");
        assert!(got.contains_key("Pinus_pinea"), "{got:?}");

        let piedmont = with_ecoregions("ena", &[330], 35.8);
        let got = planted(&piedmont, 330, SlotRequest::default(), Habitat::Lowland, 0);
        assert!(got.contains_key("Liquidambar_styraciflua"), "{got:?}");
        assert!(!got.keys().any(|n| is_palm(n)), "{got:?}");
    }

    #[test]
    fn palms_line_the_beach_where_they_belong() {
        let beach = SlotRequest {
            beach: true,
            ..Default::default()
        };
        // Miami: the Everglades mix grows coconut, royal and sabal palms on the shore.
        let miami = with_ecoregions("fl", &[581], 25.8);
        let got = planted(&miami, 581, beach, Habitat::Lowland, 0);
        let palms: u32 = got
            .iter()
            .filter(|(n, _)| is_palm(n))
            .map(|(_, &c)| c)
            .sum();
        assert!(palms * 2 > got.values().sum::<u32>(), "{got:?}");
        let inland = planted(&miami, 581, SlotRequest::default(), Habitat::Lowland, 0);
        let inland_palms: u32 = inland
            .iter()
            .filter(|(n, _)| is_palm(n))
            .map(|(_, &c)| c)
            .sum();
        assert!(inland_palms * 3 < palms, "{inland:?}");

        // A Baltic beach has no palms to line it.
        let baltic = with_ecoregions("eur", &[647], 54.5);
        let got = planted(&baltic, 647, beach, Habitat::Lowland, 0);
        assert!(
            !got.is_empty() && !got.keys().any(|n| is_palm(n)),
            "{got:?}"
        );
    }

    #[test]
    fn a_needleleaved_forest_in_rome_is_stone_pine_and_cypress() {
        let lib = with_ecoregions("eur", &[795], 41.9);
        let req = SlotRequest {
            tagged: true,
            ..Default::default()
        };
        let got = planted(&lib, 795, req, Habitat::Conifer, 0);
        assert!(got.contains_key("Pinus_pinea"), "{got:?}");
        assert!(got.contains_key("Cupressus_sempervirens"), "{got:?}");
        assert!(!got.contains_key("Picea_generica"), "{got:?}");
    }

    #[test]
    fn tags_still_decide_the_leaf_type() {
        let lib = with_ecoregions("eur", &[654], 52.5);
        let req = SlotRequest {
            tagged: true,
            ..Default::default()
        };
        let got = planted(&lib, 654, req, Habitat::Conifer, 0);
        assert!(!got.is_empty());
        for name in got.keys() {
            let genus = name.split('_').next().unwrap();
            assert!(
                crate::trees::mapped::is_conifer_genus(genus),
                "{name} in {got:?}"
            );
        }
    }
}
