//! The trees of the wild forests of `nature_region::forests`: which kind a slot grows and
//! how high it stands among the others.

use super::*;
use crate::nature_region::forests::{Kind, Wood};
use crate::nature_region::leaves::Leaves;

const SALT_WILD: i32 = 0x0711_D001;
/// Blocks across a patch of one kind; half the trees follow the patches, half stand singly.
const PATCH: i32 = 40;
/// Percent of a kind's trees taken from the vanilla-plus trees of its genus.
const LOOK_SHARE: u64 = 30;

/// The look-alike of a kind, and whether it also takes `LOOK_SHARE` of the kind's trees;
/// the others only stand in at heights the kind has no model for.
fn look_of(name: &str) -> Option<(&'static str, bool)> {
    let genus = name.split('_').next().unwrap_or(name);
    let look = match genus {
        "Picea" => ("Picea_generica", true),
        "Betula" => ("Betula_generica", true),
        "Quercus" => ("Quercus_generica", true),
        "Salix" => ("Salix_generica", true),
        "Abies" | "Callitropsis" | "Chamaecyparis" | "Pseudotsuga" | "Thuja" | "Tsuga" => {
            ("Picea_generica", false)
        }
        "Cryptomeria" | "Cunninghamia" => ("Sciadopitys_verticillata", false),
        "Agathis" | "Dacrycarpus" | "Dacrydium" | "Libocedrus" | "Podocarpus" | "Prumnopitys" => {
            ("Podocarpus_milanjianus", false)
        }
        "Larix" => ("Larix_decidua", false),
        "Pinus" => ("Pinus_sylvestris", false),
        "Liriodendron" => ("Liquidambar_styraciflua", false),
        "Ulmus" | "Carya" | "Juglans" | "Nyssa" => ("Ulmus_americana", false),
        "Carpinus" | "Castanea" | "Fagus" | "Nothofagus" => ("Fagus_sylvatica", false),
        "Populus" => ("Populus_fremontii", false),
        "Corymbia" | "Eucalyptus" => ("Eucalyptus_camaldulensis", false),
        "Archontophoenix" | "Ceroxylon" | "Euterpe" => ("Socratea_exorrhiza", false),
        "Adansonia" => ("Adansonia_za", false),
        "Araucaria" => ("Araucaria_bidwilli", false),
        "Borassus" | "Mauritia" => ("Sabal_palmetto", false),
        "Fitzroya" => ("Podocarpus_milanjianus", false),
        "Senegalia" => ("Senegalia_catechu", false),
        "Tilia" => ("Tilia_cordata", false),
        // The tall trees of the tropics come small or full grown, with nothing in between.
        "Alstonia" | "Argyrodendron" | "Bombax" | "Castanopsis" | "Dipterocarpus" | "Durio"
        | "Epicharis" | "Hopea" | "Intsia" | "Pterocarpus" | "Shorea" | "Tectona" | "Toona" => {
            ("Terminalia_elliptica", false)
        }
        "Afzelia" | "Diospyros" | "Khaya" | "Milicia" | "Pericopsis" => {
            ("Diospyros_crassiflora", false)
        }
        "Aleurites" | "Atherosperma" | "Calophyllum" | "Caropa" | "Cedrela" | "Ceiba"
        | "Dalbergia" | "Enterolobium" | "Ficus" | "Hevea" | "Lagerstroemia" | "Laurelia"
        | "Metrosideros" | "Parapiptadenia" | "Pentaclethra" | "Pterophylla" | "Schefflera"
        | "Schizolobium" | "Sterculia" | "Swietenia" => ("Swietenia_generica", false),
        _ => return None,
    };
    (look.0 != name).then_some(look)
}

/// How often each kind of a stand grows in a wood the map says something about.
fn weights(stand: &[Kind], leaves: Option<Leaves>) -> impl Fn(&Kind) -> f64 {
    let sum = |hit: &dyn Fn(&Kind) -> bool| -> f64 {
        stand.iter().filter(|k| hit(k)).map(|k| k.share).sum()
    };
    let natural = sum(&|k| k.conifer) / sum(&|_| true);
    let of = |g: &'static str| move |k: &Kind| k.name.split('_').next() == Some(g);
    let genus = leaves
        .and_then(|l| l.genus)
        .filter(|g| stand.iter().any(of(g)));
    let conifers = leaves.map_or(natural, |l| l.conifers(natural));
    // A stand without a tree of the leaves asked for has none to give.
    let none = (natural == 0.0 && conifers > 0.5) || (natural == 1.0 && conifers < 0.5);
    move |k| match genus {
        Some(g) => k.share * f64::from(u8::from(of(g)(k))),
        None if none => 0.0,
        None if k.conifer => k.share * conifers / natural,
        None if natural == 1.0 => 0.0,
        None => k.share * (1.0 - conifers) / (1.0 - natural),
    }
}

/// Usual height in metres of a tree nothing measured, as a share of its kind's: one in
/// seven is young.
fn spread(x: i32, z: i32) -> f64 {
    let t = crate::nature_args::roll(x, z, SALT_WILD ^ 2);
    if coord_hash(x + 101, z + 233).is_multiple_of(7) {
        0.3 + 0.35 * t
    } else {
        0.75 + 0.4 * t
    }
}

impl RegionLibrary {
    /// Loads every bundled model of the kinds `names`. Crown sizes, and so how thick trees
    /// stand, stay those of the local models.
    pub fn attach_wild(&mut self, names: &[&'static str]) {
        if self.mixed.is_some()
            || self.scale < crate::element_processing::tree::MICRO_TREE_MAX_SCALE
        {
            return;
        }
        let mut kinds: Vec<&'static str> = names.to_vec();
        kinds.extend(names.iter().filter_map(|n| Some(look_of(n)?.0)));
        kinds.sort_unstable();
        kinds.dedup();
        let files: Vec<(&'static str, &'static str)> = kinds::table()
            .map(|(path, _)| (path, kinds::two_names(path)))
            .filter(|(_, name)| kinds.binary_search(name).is_ok())
            .collect();
        let missing: Vec<&str> = files
            .iter()
            .map(|f| f.0)
            .filter(|path| !self.loaded.contains_key(*path))
            .collect();
        let parsed: Vec<Option<Schematic>> = missing
            .par_iter()
            .map(|path| {
                let bytes = crate::trees::tree_pack::embedded_read(path)?;
                load_schem(&bytes).ok().filter(Schematic::has_leaves)
            })
            .collect();
        for (path, schem) in missing.into_iter().zip(parsed) {
            let entry = schem.map(|mut schem| {
                true_look(path, &mut schem);
                let size = size_for_height(schem.height);
                self.entries.push((schem, size, 1));
                self.entries.len() - 1
            });
            self.loaded.insert(path.to_string(), entry);
        }
        self.palm.resize(self.entries.len(), false);
        for name in kinds {
            let models: Vec<usize> = files
                .iter()
                .filter(|f| f.1 == name)
                .filter_map(|f| *self.loaded.get(f.0)?)
                .collect();
            if models.is_empty() {
                continue;
            }
            let community = Community {
                name: name.to_string(),
                habitat: Habitat::Lowland,
                species: vec![models],
                names: vec![name.to_string()],
                genera: vec![name.split('_').next().unwrap_or(name).to_string()],
                density: default_density(),
            };
            self.wild.insert(name, community);
        }
    }

    /// The genus a gap in the wood at (x, z) is closed with.
    pub fn wild_genus(&self, wood: Wood, x: i32, z: i32) -> Option<&'static str> {
        let stand = wood.stands().next()?;
        let weigh = weights(stand, wood.leaves);
        let all: f64 = stand.iter().map(&weigh).sum();
        let mut at = crate::nature_args::roll(x, z, SALT_WILD ^ 3) * all;
        let kind = stand.iter().find(|k| {
            at -= weigh(k);
            at < 0.0
        })?;
        kind.name.split('_').next()
    }

    /// The kind of tree of the slot at (x, z) and its height in blocks. `measured` is the
    /// height the canopy map gives there: the taller kinds of the stand stand above it and
    /// the lower ones below, so the forest keeps its measured height on average. `None`
    /// where the table has no kind of the leaf type the tags name. What the map says of the
    /// wood (`Wood::leaves`) goes before the tag of the one that asked.
    pub(super) fn wild_tree(
        &self,
        wood: Wood,
        tag: Option<Habitat>,
        x: i32,
        z: i32,
        measured: Option<i32>,
        allow: Allow,
    ) -> Option<(&Community, i32)> {
        let asked = |k: &&Kind| match tag {
            Some(Habitat::Conifer) => k.conifer,
            Some(Habitat::Lowland) => !k.conifer,
            _ => true,
        };
        let single = coord_hash(x ^ SALT_WILD, z ^ 0x2B7);
        let share = if single.is_multiple_of(2) {
            ((single >> 8) % 10_000) as f64 / 10_000.0
        } else {
            crate::ground_generation::patch_noise(x, z, PATCH, SALT_WILD as u32)
        };
        let conifer = tag == Some(Habitat::Conifer);
        let height = |k: &Kind, mean: f64| {
            let blocks = match measured {
                Some(h) => f64::from(h) * k.metres / mean,
                None if self.size_weights.is_some() => {
                    f64::from(self.default_height(x, z)) * k.metres / mean
                }
                None => k.metres * spread(x, z) * self.scale,
            };
            let blocks = (blocks.round() as i32).max(2);
            self.capped_height(self.shaped(blocks, x, z, conifer, true), allow.range)
        };
        let model = |k: &Kind, want: i32| {
            let own = self.wild.get(k.name);
            let alike = look_of(k.name);
            let look = alike.and_then(|l| self.wild.get(l.0));
            let look_first =
                alike.is_some_and(|l| l.1) && coord_hash(x + 7, z ^ SALT_WILD) % 100 < LOOK_SHARE;
            let (a, b) = if look_first { (look, own) } else { (own, look) };
            [a, b]
                .into_iter()
                .flatten()
                .find(|c| self.fits(c, want, allow))
        };
        let mut nearest = None;
        for stand in wood.stands() {
            let weigh = weights(stand, wood.leaves);
            let kinds = || {
                let weighed = stand.iter().map(|k| (k, weigh(k)));
                weighed.filter(|k| k.1 > 0.0 && (wood.leaves.is_some() || asked(&k.0)))
            };
            let all: f64 = kinds().map(|k| k.1).sum();
            if all == 0.0 {
                continue;
            }
            let mean = kinds().map(|(k, w)| w * k.metres).sum::<f64>() / all;
            let mut at = share * all;
            let (rolled, _) = kinds()
                .find(|k| {
                    at -= k.1;
                    at < 0.0
                })
                .or_else(|| kinds().next_back())?;
            let want = height(rolled, mean);
            if let Some(c) = model(rolled, want) {
                return Some((c, want));
            }
            // No model of it comes near that height: another kind of the stand has one.
            let others = || {
                kinds().filter_map(|(k, w)| {
                    let want = height(k, mean);
                    Some((w, model(k, want)?, want))
                })
            };
            let all: f64 = others().map(|o| o.0).sum();
            let mut at = share * all;
            let other = others()
                .find(|o| {
                    at -= o.0;
                    at < 0.0
                })
                .or_else(|| others().next_back());
            if let Some((_, c, want)) = other {
                return Some((c, want));
            }
            nearest = nearest.or_else(|| Some((self.wild.get(rolled.name)?, want)));
        }
        nearest
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nature_region::forests::wood_at;

    /// Name and height in blocks of the tree on each slot of a mountain side.
    fn trees(metres: f64, tag: Option<Habitat>, measured: Option<i32>) -> Vec<(String, i32)> {
        trees_of(metres, tag, None, measured)
    }

    fn trees_of(
        metres: f64,
        tag: Option<Habitat>,
        leaves: Option<Leaves>,
        measured: Option<i32>,
    ) -> Vec<(String, i32)> {
        let source = TreePackSource::embedded("eur");
        let mut lib =
            RegionLibrary::load(&source, 1.0, -62, 1.0, SizeFilter::default(), true).unwrap();
        let mut wood = wood_at(45.4, 25.48, 692, metres);
        wood.leaves = leaves;
        let names: Vec<&str> = wood.stands().flatten().map(|k| k.name).collect();
        lib.attach_wild(&names);
        let req = SlotRequest {
            want_height: measured,
            density_decided: true,
            tagged: tag.is_some(),
            wood: Some(wood),
            ..Default::default()
        };
        let hint = tag.unwrap_or(Habitat::Lowland);
        (0..60)
            .flat_map(|x| (0..60).map(move |z| (x * 5, z * 5)))
            .filter_map(|(x, z)| {
                let i = lib.pick_slot(x, z, hint, 0, req)?.2;
                let of = lib.wild.iter().find(|w| w.1.species[0].contains(&i))?;
                Some((of.0.to_string(), lib.entries[i].0.height))
            })
            .collect()
    }

    fn part(all: &[(String, i32)], genera: &[&str]) -> (f64, f64) {
        let of = all
            .iter()
            .filter(|t| genera.iter().any(|g| t.0.starts_with(g)));
        let h: Vec<i32> = of.map(|t| t.1).collect();
        let n = h.len() as f64;
        (n / all.len() as f64, f64::from(h.iter().sum::<i32>()) / n)
    }

    const CONIFERS: [&str; 4] = ["Picea", "Abies", "Pinus", "Larix"];

    #[test]
    fn half_the_middle_belt_is_conifers_that_stand_above_the_beeches() {
        let all = trees(1150.0, None, Some(24));
        let (share, high) = part(&all, &CONIFERS);
        let (_, low) = part(&all, &["Fagus", "Acer"]);
        assert!((0.45..0.65).contains(&share), "{share} conifers");
        assert!(high > low * 1.25, "conifers {high}, broadleaf {low}");
        // The forest is as high as it was measured.
        let mean = part(&all, &[""]).1;
        assert!((mean - 24.0).abs() < 1.5, "{mean}");
    }

    #[test]
    fn belts_and_tags_choose_the_kinds() {
        assert!(part(&trees(1650.0, None, None), &["Picea"]).0 > 0.8);
        assert!(part(&trees(700.0, None, None), &CONIFERS).0 < 0.3);
        assert!(part(&trees(2050.0, None, None), &["Pinus_mugo"]).0 > 0.7);
        let needles = trees(700.0, Some(Habitat::Conifer), None);
        assert_eq!(part(&needles, &CONIFERS).0, 1.0);
        let leaves = trees(1650.0, Some(Habitat::Lowland), None);
        assert_eq!(part(&leaves, &["Fagus", "Sorbus", "Acer", "Betula"]).0, 1.0);
    }

    #[test]
    fn a_mapped_wood_keeps_some_of_the_other_leaves() {
        let conifers = |metres, tag, needles| {
            let all = trees_of(metres, Some(tag), Some(Leaves::typed(needles)), None);
            part(&all, &CONIFERS).0
        };
        for metres in [700.0, 1150.0, 1650.0] {
            let broad = conifers(metres, Habitat::Lowland, false);
            assert!((0.02..0.24).contains(&broad), "{metres} m: {broad}");
            let needles = conifers(metres, Habitat::Conifer, true);
            assert!((0.81..0.98).contains(&needles), "{metres} m: {needles}");
        }
    }
}
