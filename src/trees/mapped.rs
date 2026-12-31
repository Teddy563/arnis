//! Trees OSM maps one by one: `natural=tree` nodes and the trees of a `natural=tree_row`.

use std::collections::HashMap;

use rand::prelude::IndexedRandom;

use crate::deterministic_rng::element_rng;
use crate::element_processing::tree::TreeType;
use crate::osm_parser::{ProcessedElement, ProcessedNode};

const ROW_SPACING_M: f64 = 8.0;
const CROWN_RADIUS_M: f64 = 5.0;
/// Seen mapped trees needed before their median stands in for the unseen ones.
const TYPICAL_MIN_SEEN: usize = 10;
/// Side in blocks of the world cells of the local median. An area built in pieces reads the
/// same trees for a column as one built whole while the halo is wider than a cell.
const TYPICAL_CELL: i32 = 64;
const TYPICAL_CELL_MIN_SEEN: usize = 3;

pub struct MappedTree {
    pub kind: TreeType,
    pub genus: Option<String>,
    pub conifer: Option<bool>,
    pub height_m: Option<f64>,
}

impl MappedTree {
    pub fn from_tags(tags: &HashMap<String, String>, id: u64) -> Self {
        use TreeType::*;
        let genus = genus_from_tags(tags);
        let leaf_type = tags.get("leaf_type").map(String::as_str);
        let known = genus.as_deref().and_then(genus_pool);
        let pool: &[TreeType] = match (known, leaf_type) {
            (Some(pool), _) => pool,
            (None, Some("broadleaved")) => &[Oak, Birch, TallOak],
            (None, Some("needleleaved")) => &[Spruce, Pine],
            // Any named genus not known as a conifer is a broadleaf.
            (None, _) if genus.is_some() => &[Oak, TallOak],
            (None, Some(_)) => &[Oak, Spruce, Birch, TallOak, Pine],
            (None, None) => &[Oak, Spruce, Birch, TallOak],
        };
        let conifer = match (genus.as_deref(), leaf_type) {
            (_, Some("needleleaved")) => Some(true),
            (_, Some("broadleaved")) => Some(false),
            (Some(g), _) => Some(is_conifer_genus(g)),
            (None, _) => None,
        };
        let kind = *pool.choose(&mut element_rng(id)).unwrap_or(&Oak);
        let height_m = tags
            .get("height")
            .and_then(|h| crate::mapillary::geometry::parse_length_m(h))
            .filter(|h| (1.0..=120.0).contains(h));
        MappedTree {
            kind,
            genus,
            conifer,
            height_m,
        }
    }
}

fn genus_from_tags(tags: &HashMap<String, String>) -> Option<String> {
    for key in ["genus", "species", "taxon"] {
        let word = tags.get(key).and_then(|v| {
            v.split(|c: char| !c.is_alphabetic())
                .find(|w| !w.is_empty())
        });
        if let Some(word) = word {
            let mut chars = word.chars();
            let first = chars.next()?.to_uppercase();
            return Some(first.chain(chars.flat_map(char::to_lowercase)).collect());
        }
    }
    let genus = match tags.get("genus:wikidata").map(String::as_str) {
        Some("Q12004") => "Betula",
        Some("Q26782") => "Quercus",
        Some("Q25243") => "Picea",
        _ => return None,
    };
    Some(genus.to_string())
}

pub fn is_conifer_genus(genus: &str) -> bool {
    matches!(
        genus,
        "Abies"
            | "Agathis"
            | "Araucaria"
            | "Athrotaxis"
            | "Callitris"
            | "Callitropsis"
            | "Calocedrus"
            | "Cedrus"
            | "Cephalotaxus"
            | "Chamaecyparis"
            | "Cryptomeria"
            | "Cunninghamia"
            | "Cupressocyparis"
            | "Cupressus"
            | "Dacrycarpus"
            | "Dacrydium"
            | "Fitzroya"
            | "Glyptostrobus"
            | "Juniperus"
            | "Keteleeria"
            | "Larix"
            | "Libocedrus"
            | "Metasequoia"
            | "Phyllocladus"
            | "Picea"
            | "Pilgerodendron"
            | "Pinus"
            | "Platycladus"
            | "Podocarpus"
            | "Prumnopitys"
            | "Pseudolarix"
            | "Pseudotsuga"
            // The pack spells it Saxegothea.
            | "Saxegothaea"
            | "Saxegothea"
            | "Sciadopitys"
            | "Sequoia"
            | "Sequoiadendron"
            | "Taxodium"
            | "Taxus"
            | "Tetraclinis"
            | "Thuja"
            | "Thujopsis"
            | "Torreya"
            | "Tsuga"
            | "Wollemia"
            | "Xanthocyparis"
    )
}

fn genus_pool(genus: &str) -> Option<&'static [TreeType]> {
    use TreeType::*;
    Some(match genus {
        "Betula" => &[Birch],
        "Quercus" => &[Oak],
        "Salix" => &[Willow],
        "Pinus" | "Larix" | "Cedrus" => &[Pine],
        "Prunus" | "Malus" | "Pyrus" | "Magnolia" | "Cercis" | "Crataegus" | "Sorbus"
        | "Amelanchier" | "Jacaranda" | "Lagerstroemia" => &[FloweringOak],
        "Acacia" | "Vachellia" | "Senegalia" | "Albizia" | "Prosopis" | "Parkinsonia"
        | "Delonix" => &[Acacia],
        "Phoenix" | "Washingtonia" | "Cocos" | "Trachycarpus" | "Sabal" | "Roystonea"
        | "Syagrus" | "Butia" | "Livistona" | "Chamaerops" | "Elaeis" | "Archontophoenix" => {
            &[Jungle]
        }
        "Rhizophora" | "Avicennia" | "Laguncularia" | "Bruguiera" | "Sonneratia" => &[Mangrove],
        g if is_conifer_genus(g) => &[Spruce],
        _ => return None,
    })
}

/// Mirrors the dispatch in `process_element`.
pub fn is_tree_row(tags: &HashMap<String, String>) -> bool {
    tags.get("natural").map(String::as_str) == Some("tree_row")
        && !["building", "building:part", "highway", "landuse"]
            .iter()
            .any(|k| tags.contains_key(*k))
}

/// A row is drawn from its first tree to its last, so both ends get one.
pub fn tree_row_positions(nodes: &[ProcessedNode], scale: f64) -> Vec<(i32, i32)> {
    let pts: Vec<(f64, f64)> = nodes.iter().map(|n| (n.x as f64, n.z as f64)).collect();
    let Some(&first) = pts.first() else {
        return Vec::new();
    };
    let dist = |a: (f64, f64), b: (f64, f64)| (b.0 - a.0).hypot(b.1 - a.1);
    let total: f64 = pts.windows(2).map(|w| dist(w[0], w[1])).sum();
    if total < 1.0 {
        return vec![(first.0.round() as i32, first.1.round() as i32)];
    }
    let spacing = (ROW_SPACING_M * scale).max(1.0);
    let intervals = (total / spacing).round().max(1.0) as usize;
    let step = total / intervals as f64;
    let closed =
        pts.len() > 2 && nodes.first().map(|n| (n.x, n.z)) == nodes.last().map(|n| (n.x, n.z));
    let count = if closed { intervals } else { intervals + 1 };

    let mut out: Vec<(i32, i32)> = Vec::with_capacity(count);
    let (mut seg, mut seg_start) = (0usize, 0.0f64);
    for k in 0..count {
        let target = k as f64 * step;
        while seg + 2 < pts.len() && seg_start + dist(pts[seg], pts[seg + 1]) < target {
            seg_start += dist(pts[seg], pts[seg + 1]);
            seg += 1;
        }
        let (a, b) = (pts[seg], pts[seg + 1]);
        let len = dist(a, b);
        let t = if len > 0.0 {
            ((target - seg_start) / len).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let cell = (
            (a.0 + (b.0 - a.0) * t).round() as i32,
            (a.1 + (b.1 - a.1) * t).round() as i32,
        );
        if out.last() != Some(&cell) {
            out.push(cell);
        }
    }
    out
}

/// Mapped trunks, so canopy data does not plant their crowns a second time.
pub struct MappedTrunks {
    /// (cell x, cell z, x, z), sorted by cell.
    trunks: Vec<(i32, i32, i32, i32)>,
    radius: i32,
    /// Median crown top in metres of the mapped trees the canopy map sees.
    typical_height_m: Option<f64>,
    cell_height_m: HashMap<(i32, i32), u8>,
}

impl MappedTrunks {
    pub fn collect(elements: &[ProcessedElement], scale: f64) -> Self {
        let radius = ((CROWN_RADIUS_M * scale).round() as i32).max(1);
        let mut trunks = Vec::new();
        let mut add = |x: i32, z: i32| {
            trunks.push((x.div_euclid(radius), z.div_euclid(radius), x, z));
        };
        for element in elements {
            match element {
                ProcessedElement::Node(node)
                    if node.tags.get("natural").map(String::as_str) == Some("tree") =>
                {
                    add(node.x, node.z);
                }
                ProcessedElement::Way(way) if is_tree_row(&way.tags) => {
                    for (x, z) in tree_row_positions(&way.nodes, scale) {
                        add(x, z);
                    }
                }
                _ => {}
            }
        }
        trunks.sort_unstable();
        trunks.shrink_to_fit();
        MappedTrunks {
            trunks,
            radius,
            typical_height_m: None,
            cell_height_m: HashMap::new(),
        }
    }

    /// Records the median crown top `crown` reads around the trunks it sees. The
    /// map misses many street trees (half of Berlin's, most of Tokyo's), so the
    /// unseen ones take the height of their seen neighbours, not a random one.
    /// One median for the whole job, and one per world cell (`height_near_m`).
    pub fn measure_typical_height(&mut self, crown: impl Fn(i32, i32) -> Option<u8>) {
        let median = |seen: &mut Vec<u8>, min: usize| {
            (seen.len() >= min).then(|| {
                let mid = seen.len() / 2;
                *seen.select_nth_unstable(mid).1
            })
        };
        let mut seen = Vec::new();
        let mut cells: HashMap<(i32, i32), Vec<u8>> = HashMap::new();
        for &(_, _, x, z) in &self.trunks {
            if let Some(h) = crown(x, z) {
                seen.push(h);
                let cell = (x.div_euclid(TYPICAL_CELL), z.div_euclid(TYPICAL_CELL));
                cells.entry(cell).or_default().push(h);
            }
        }
        self.typical_height_m = median(&mut seen, TYPICAL_MIN_SEEN).map(f64::from);
        self.cell_height_m = cells
            .into_iter()
            .filter_map(|(c, mut v)| Some((c, median(&mut v, TYPICAL_CELL_MIN_SEEN)?)))
            .collect();
    }

    /// The median of the seen trees in the world cell of (x, z): it does not depend on the
    /// extent of the job, as `typical_height_m` does.
    pub fn height_near_m(&self, x: i32, z: i32) -> Option<f64> {
        let cell = (x.div_euclid(TYPICAL_CELL), z.div_euclid(TYPICAL_CELL));
        self.cell_height_m.get(&cell).map(|&h| f64::from(h))
    }

    pub fn typical_height_m(&self) -> Option<f64> {
        self.typical_height_m
    }

    /// Whether a trunk that `stands` says will stand lies within `reach` blocks of (x, z)
    /// along both axes; `reach` is at most the crown radius.
    pub fn trunk_within(
        &self,
        x: i32,
        z: i32,
        reach: i32,
        stands: impl Fn(i32, i32) -> bool,
    ) -> bool {
        let r = self.radius;
        let (cx, cz) = (x.div_euclid(r), z.div_euclid(r));
        (cx - 1..=cx + 1).any(|gx| {
            let start = self.trunks.partition_point(|t| (t.0, t.1) < (gx, cz - 1));
            self.trunks[start..]
                .iter()
                .take_while(|t| (t.0, t.1) <= (gx, cz + 1))
                .any(|&(_, _, tx, tz)| {
                    (tx - x).abs() <= reach && (tz - z).abs() <= reach && stands(tx, tz)
                })
        })
    }

    /// Blocks from the mapped tree at (x, z) to the next one, where that is at most `reach`.
    pub fn gap_to_next(&self, x: i32, z: i32, reach: i32) -> Option<i32> {
        let r = self.radius;
        let cells = |v: i32| (v - reach).div_euclid(r)..=(v + reach).div_euclid(r);
        let (from, to) = (*cells(z).start(), *cells(z).end());
        let near = cells(x).flat_map(|gx| {
            let start = self.trunks.partition_point(|t| (t.0, t.1) < (gx, from));
            self.trunks[start..]
                .iter()
                .take_while(move |t| (t.0, t.1) <= (gx, to))
        });
        // A trunk a block off is the same tree mapped twice, or this one moved.
        near.map(|&(_, _, tx, tz)| f64::from(tx - x).hypot(f64::from(tz - z)))
            .filter(|&d| d >= 2.0)
            .map(|d| d.round() as i32)
            .min()
            .filter(|&d| d <= reach)
    }

    /// Where each mapped trunk stands.
    pub fn positions(&self) -> impl Iterator<Item = (i32, i32)> + '_ {
        self.trunks.iter().map(|&(_, _, x, z)| (x, z))
    }

    pub fn under_crown(&self, x: i32, z: i32) -> bool {
        if self.trunks.is_empty() {
            return false;
        }
        let r = self.radius;
        let (cx, cz) = (x.div_euclid(r), z.div_euclid(r));
        for gx in cx - 1..=cx + 1 {
            let start = self.trunks.partition_point(|t| (t.0, t.1) < (gx, cz - 1));
            for &(tgx, tgz, tx, tz) in &self.trunks[start..] {
                if (tgx, tgz) > (gx, cz + 1) {
                    break;
                }
                if (tx - x).pow(2) + (tz - z).pow(2) <= r * r {
                    return true;
                }
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tags(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    fn node(x: i32, z: i32) -> ProcessedNode {
        ProcessedNode {
            id: 0,
            tags: Default::default(),
            x,
            z,
        }
    }

    #[test]
    fn an_unlisted_broadleaf_species_never_becomes_a_conifer() {
        for id in 0..200 {
            let t = MappedTree::from_tags(&tags(&[("species", "Robinia pseudoacacia")]), id);
            assert!(matches!(t.kind, TreeType::Oak | TreeType::TallOak));
            assert_eq!(t.genus.as_deref(), Some("Robinia"));
            assert_eq!(t.conifer, Some(false));
        }
    }

    #[test]
    fn genus_comes_from_species_genus_or_wikidata() {
        let g = |pairs: &[(&str, &str)]| MappedTree::from_tags(&tags(pairs), 1).genus;
        assert_eq!(g(&[("genus", "Tilia")]).as_deref(), Some("Tilia"));
        assert_eq!(
            g(&[("species", "tilia cordata 'Greenspire'")]).as_deref(),
            Some("Tilia")
        );
        assert_eq!(
            g(&[("genus:wikidata", "Q12004")]).as_deref(),
            Some("Betula")
        );
        assert_eq!(g(&[("leaf_type", "broadleaved")]), None);
    }

    #[test]
    fn conifers_and_leaf_type_are_recognised() {
        let t = MappedTree::from_tags(&tags(&[("species", "Taxus baccata")]), 1);
        assert!(matches!(t.kind, TreeType::Spruce));
        assert_eq!(t.conifer, Some(true));
        let t = MappedTree::from_tags(&tags(&[("species", "Pinus nigra")]), 1);
        assert!(matches!(t.kind, TreeType::Pine));
        // An explicit leaf type outranks the guess for an unknown genus.
        let t = MappedTree::from_tags(
            &tags(&[("species", "Foo bar"), ("leaf_type", "needleleaved")]),
            1,
        );
        assert!(matches!(t.kind, TreeType::Spruce | TreeType::Pine));
        assert_eq!(t.conifer, Some(true));
        assert_eq!(MappedTree::from_tags(&tags(&[]), 1).conifer, None);
    }

    #[test]
    fn height_is_read_in_metres() {
        let h = |v: &str| MappedTree::from_tags(&tags(&[("height", v)]), 1).height_m;
        assert_eq!(h("12"), Some(12.0));
        assert_eq!(h("12.5 m"), Some(12.5));
        assert_eq!(h("0"), None);
        assert_eq!(h("tall"), None);
    }

    #[test]
    fn a_tree_row_gets_a_tree_at_each_end_and_evenly_between() {
        let row = [node(0, 0), node(40, 0)];
        let trunks = tree_row_positions(&row, 1.0);
        assert_eq!(
            trunks,
            vec![(0, 0), (8, 0), (16, 0), (24, 0), (32, 0), (40, 0)]
        );

        // Around a corner the spacing follows the line, not the chord.
        let bent = [node(0, 0), node(12, 0), node(12, 12)];
        let trunks = tree_row_positions(&bent, 1.0);
        assert_eq!(trunks.first(), Some(&(0, 0)));
        assert_eq!(trunks.last(), Some(&(12, 12)));
        assert_eq!(trunks.len(), 4);

        // Half the scale, half the blocks between trees.
        assert_eq!(tree_row_positions(&row, 0.5).len(), 11);
        assert_eq!(tree_row_positions(&[node(3, 4)], 1.0), vec![(3, 4)]);
    }

    #[test]
    fn unseen_mapped_trees_take_the_median_of_the_seen_ones() {
        let trees: Vec<ProcessedElement> = (0..30)
            .map(|i| {
                ProcessedElement::Node(ProcessedNode {
                    id: i,
                    tags: tags(&[("natural", "tree")]).into(),
                    x: i as i32 * 10,
                    z: 0,
                })
            })
            .collect();
        let mut trunks = MappedTrunks::collect(&trees, 1.0);
        // Every other tree seen, at 4..=18 m; the rest the map misses.
        trunks.measure_typical_height(|x, _| (x % 20 == 0).then(|| 4 + (x / 20) as u8));
        assert_eq!(trunks.typical_height_m(), Some(11.0));

        // Too few seen to stand for the rest.
        let mut sparse = MappedTrunks::collect(&trees, 1.0);
        sparse.measure_typical_height(|x, _| (x < 50).then_some(15));
        assert_eq!(sparse.typical_height_m(), None);
    }

    #[test]
    fn a_cells_height_is_the_same_whatever_else_the_job_holds() {
        let node = |i: i32| {
            ProcessedElement::Node(ProcessedNode {
                id: i as u64,
                tags: tags(&[("natural", "tree")]).into(),
                x: i * 10,
                z: 0,
            })
        };
        let crown = |x: i32, _| Some(if x < 64 { 7 } else { 20 });
        let height = |n: i32| {
            let mut t = MappedTrunks::collect(&(0..n).map(node).collect::<Vec<_>>(), 1.0);
            t.measure_typical_height(crown);
            (t.height_near_m(5, 5), t.height_near_m(300, 5))
        };
        assert_eq!(height(7).0, Some(7.0));
        assert_eq!(height(40), (Some(7.0), Some(20.0)));
        assert_eq!(height(7).1, None);
    }

    #[test]
    fn crowns_cover_the_ground_around_mapped_trunks_only() {
        let tree = ProcessedElement::Node(ProcessedNode {
            id: 1,
            tags: tags(&[("natural", "tree")]).into(),
            x: 100,
            z: 100,
        });
        let row = ProcessedElement::Way(crate::osm_parser::ProcessedWay {
            id: 2,
            tags: tags(&[("natural", "tree_row")]),
            nodes: vec![node(-50, 0), node(-10, 0)],
        });
        let trunks = MappedTrunks::collect(&[tree, row], 1.0);
        assert!(trunks.under_crown(100, 100));
        assert!(trunks.under_crown(104, 102));
        assert!(!trunks.under_crown(107, 100));
        assert!(trunks.under_crown(-30, 3));
        assert!(!trunks.under_crown(-30, 9));
        assert!(!trunks.under_crown(0, 100));
    }
}
