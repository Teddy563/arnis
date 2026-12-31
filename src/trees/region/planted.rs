//! Models of planted trees from any pack, for street trees far from where they grow wild.

use super::*;
use crate::nature_region::trees::GREEN_PLUM;

/// Order the packs are searched in for a genus.
const PACKS: [&str; 9] = ["eur", "asn", "ena", "ind", "sam", "afr", "aus", "wna", "fl"];

impl RegionLibrary {
    /// Loads a model community for each of `genera` this library has none of: the species
    /// `stand_ins` names as "pack:Species", else the genus from the first pack that has it.
    pub fn attach_planted(&mut self, genera: &[String], stand_ins: &[(&str, &str)]) {
        let manifests: Vec<(&str, TreePackSource, MRegion)> = PACKS
            .iter()
            .filter_map(|&pack| {
                let source = TreePackSource::with_dir(pack, self.pack_dir.clone());
                let m = serde_json::from_slice(&source.realm_manifest()?).ok()?;
                Some((pack, source, m))
            })
            .collect();
        for genus in genera {
            let own = [&self.realm_pack, &self.vanilla_pack];
            let stand_in = stand_ins.iter().find(|s| s.0 == genus);
            // East Asia's pack has the cherries that are planted there for their blossom.
            let better = genus == GREEN_PLUM && self.code != "asn";
            if !better
                && own
                    .iter()
                    .any(|p| p.communities.iter().any(|c| c.genera.contains(genus)))
            {
                continue;
            }
            let wanted = |pack: &str, name: &str| match stand_in {
                Some((_, model)) => model.split_once(':') == Some((pack, name)),
                None => name.split('_').next() == Some(genus.as_str()),
            };
            let found = manifests.iter().find_map(|(pack, source, m)| {
                let mc = m
                    .communities
                    .iter()
                    .find(|c| c.species.iter().any(|s| wanted(pack, &s.name)))?;
                let other = mc.species.iter().map(|s| s.name.as_str());
                let excluded: Vec<&str> = other.filter(|n| !wanted(pack, n)).collect();
                Some((*pack, source, mc, excluded))
            });
            let Some((pack, source, mc, excluded)) = found else {
                continue;
            };
            let read = |rel: &str| source.realm_file(rel);
            let (entries, loaded) = (&mut self.entries, &mut self.loaded);
            preload(pack, [mc], &read, entries, loaded, false, &excluded);
            if let Some(c) = build_community(mc, pack, &self.loaded, false, &excluded) {
                self.planted.insert(genus.clone(), c);
            }
        }
        // The new entries need their palm marks.
        self.palm.resize(self.entries.len(), false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nature_region::{trees::STAND_INS, Feature};

    #[test]
    fn every_planted_tree_of_the_tables_has_a_model() {
        let source = TreePackSource::embedded("eur");
        let mut lib =
            RegionLibrary::load(&source, 1.0, -62, 1.0, SizeFilter::default(), true).unwrap();
        let mut genera: Vec<String> = crate::nature_region::every_name(Feature::Street)
            .into_iter()
            .chain(crate::nature_region::every_name(Feature::Home))
            .chain(crate::nature_region::every_name(Feature::Grave))
            .map(String::from)
            .collect();
        genera.extend(STAND_INS.iter().map(|s| s.0.to_string()));
        lib.attach_planted(&genera, STAND_INS);
        for genus in &genera {
            let req = MappedRequest {
                genus: Some(genus),
                want_height: Some(9),
                ..Default::default()
            };
            let pick = lib.mapped_pick(40, 60, Habitat::Lowland, 0, req).unwrap();
            // The pool of a genus has no habitat community beside it only when it fell back.
            let own = lib.planted.contains_key(genus)
                || lib
                    .realm_pack
                    .communities
                    .iter()
                    .any(|c| c.genera.contains(genus))
                || lib
                    .vanilla_pack
                    .communities
                    .iter()
                    .any(|c| c.genera.contains(genus));
            assert!(own, "{genus} has no model");
            assert!(pick.model < lib.entries.len());
        }
        assert_eq!(lib.palm.len(), lib.entries.len());
    }

    // The pack of Europe has the genus too, but only in blossom.
    #[test]
    fn a_plum_in_europe_is_the_green_one() {
        let source = TreePackSource::embedded("eur");
        let mut lib =
            RegionLibrary::load(&source, 1.0, -62, 1.0, SizeFilter::default(), true).unwrap();
        lib.attach_planted(&["Prunus".to_string()], STAND_INS);
        let green: Vec<usize> = lib.planted["Prunus"].species.concat();
        for i in 0..40 {
            let req = MappedRequest {
                genus: Some("Prunus"),
                want_height: Some(6),
                ..Default::default()
            };
            let pick = lib
                .mapped_pick(i * 9, 60, Habitat::Lowland, 0, req)
                .unwrap();
            assert!(green.contains(&pick.model), "{i}");
        }
    }
}
