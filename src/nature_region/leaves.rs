//! The leaves of the mapped woods. A mapped leaf type shifts the mix of the belt and leaves it
//! mixed; only a mapped genus or a plantation is pure. Where two woods meet, trees of each
//! stand among the other's, fewer the further in.

use super::roll;
use crate::ground_generation::patch_noise;
use crate::osm_parser::ProcessedElement;
use crate::trees::mapped::{is_conifer_genus, MappedTree};
use fnv::FnvHashMap;

/// Side of a cell in blocks.
const CELL: i32 = 8;
/// Blocks from the border of two woods to where the last tree of the other stands.
const REACH: f64 = 28.0;
/// Of what a belt has of the other leaves, the part a mapped leaf type keeps.
const KEPT: f64 = 0.35;

const SALT: i32 = 0x1EAF;

/// What the map says about the trees of a wood.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Leaves {
    /// `None` where it names no leaf type, or both.
    needles: Option<bool>,
    pure: bool,
    pub genus: Option<&'static str>,
}

impl Leaves {
    fn of(e: &ProcessedElement) -> Option<Leaves> {
        let tags = e.tags();
        let is = |k: &str, v: &str| tags.get(k).is_some_and(|t| t == v);
        if !is("natural", "wood") && !is("landuse", "forest") {
            return None;
        }
        // A list of kinds is a mix.
        let list = |k| tags.get(k).is_some_and(|t| t.contains(';'));
        let one = !["genus", "species", "taxon"].into_iter().any(list);
        let genus = MappedTree::from_tags(tags, 0).genus.filter(|_| one);
        let named = genus.as_deref().map(is_conifer_genus);
        let tagged = match tags.get("leaf_type").map(String::as_str) {
            Some("needleleaved") => Some(true),
            Some("broadleaved") => Some(false),
            _ => None,
        };
        Some(Leaves {
            needles: named.or(tagged),
            pure: named.is_some() || is("forest", "plantation") || is("plantation", "yes"),
            genus: genus.and_then(|g| super::forests::genus(&g)),
        })
    }

    /// A wood with a mapped leaf type.
    #[cfg(test)]
    pub fn typed(needles: bool) -> Leaves {
        Leaves {
            needles: Some(needles),
            ..Default::default()
        }
    }

    /// The share of conifers in a stand that has `natural` of them by its height.
    pub fn conifers(self, natural: f64) -> f64 {
        match self.needles {
            None => natural,
            Some(needles) if self.pure => f64::from(u8::from(needles)),
            Some(false) => (KEPT * natural).min(0.2),
            Some(true) => 1.0 - (KEPT * (1.0 - natural)).clamp(0.05, 0.15),
        }
    }
}

#[derive(Default)]
pub struct Woods {
    /// The wood over the middle of each cell; of several the one that says most, then the
    /// one with the lower number.
    cells: FnvHashMap<(i32, i32), (Leaves, u64)>,
}

impl Woods {
    /// `area` is the job's box: least x and z, then greatest.
    pub fn build(elements: &[ProcessedElement], area: [i32; 4]) -> Woods {
        let mut woods = Woods::default();
        for e in elements {
            if let Some(leaves) = Leaves::of(e) {
                woods.add(e, leaves, area);
            }
        }
        // Where no wood says anything, the belts alone decide.
        if woods.cells.values().all(|c| c.0.needles.is_none()) {
            woods.cells.clear();
        }
        woods
    }

    #[allow(clippy::chunks_exact_to_as_chunks)]
    fn add(&mut self, e: &ProcessedElement, leaves: Leaves, area: [i32; 4]) {
        let mut edges: Vec<[f64; 4]> = Vec::new();
        let mut line = |nodes: &[crate::osm_parser::ProcessedNode], close: bool| {
            let at = |n: &crate::osm_parser::ProcessedNode| (f64::from(n.x), f64::from(n.z));
            let last = nodes.last().filter(|_| close).zip(nodes.first());
            let pairs = nodes.windows(2).map(|w| (&w[0], &w[1])).chain(last);
            edges.extend(pairs.map(|(a, b)| {
                let (a, b) = (at(a), at(b));
                [a.0, a.1, b.0, b.1]
            }));
        };
        match e {
            ProcessedElement::Way(w) => line(&w.nodes, true),
            // The parts of a ring close each other.
            ProcessedElement::Relation(r) => {
                for m in &r.members {
                    line(&m.way.nodes, false);
                }
            }
            ProcessedElement::Node(_) => return,
        }
        let ends = edges.iter().flat_map(|e| [e[1], e[3]]);
        let (lo, hi) = ends.fold((f64::MAX, f64::MIN), |(l, h), v| (l.min(v), h.max(v)));
        let cell = |v: f64| (v as i32).div_euclid(CELL);
        let middle = |c: i32| f64::from(c * CELL) + f64::from(CELL) / 2.0 - 0.25;
        let [x0, z0, x1, z1] = area.map(|v| v.div_euclid(CELL));
        let mut cross: Vec<f64> = Vec::new();
        for cz in cell(lo).max(z0)..=cell(hi).min(z1) {
            let z = middle(cz);
            cross.clear();
            cross.extend(
                edges
                    .iter()
                    .filter(|e| (e[1] <= z) != (e[3] <= z))
                    .map(|e| e[0] + (z - e[1]) / (e[3] - e[1]) * (e[2] - e[0])),
            );
            cross.sort_unstable_by(f64::total_cmp);
            for span in cross.chunks_exact(2) {
                for cx in cell(span[0]).max(x0)..=cell(span[1]).min(x1) {
                    if (span[0]..span[1]).contains(&middle(cx)) {
                        let says = |l: Leaves| (l.genus.is_some(), l.pure, l.needles.is_some());
                        let new = (leaves, e.id());
                        let old = self.cells.entry((cx, cz)).or_insert(new);
                        if (says(new.0), old.1) > (says(old.0), new.1) {
                            *old = new;
                        }
                    }
                }
            }
        }
    }

    fn cell(&self, x: f64, z: f64) -> Option<Leaves> {
        let c = |v: f64| (v.floor() as i32).div_euclid(CELL);
        self.cells.get(&(c(x), c(z))).map(|c| c.0)
    }

    /// The wood the tree at (x, z) belongs to: its own, or near a border the next one. Some
    /// trees choose alone, others in patches of two sizes.
    pub fn at(&self, x: i32, z: i32) -> Option<Leaves> {
        if self.cells.is_empty() {
            return None;
        }
        let r = roll(x, z, SALT);
        let aside = |axis: u32| match r % 4 {
            0 | 1 => (r >> (8 + 20 * axis)) as f64 % 1000.0 / 1000.0,
            2 => patch_noise(x, z, 24, SALT as u32 ^ axis),
            _ => patch_noise(x, z, 70, SALT as u32 ^ (2 + axis)),
        };
        let from = |v: i32, axis| f64::from(v) + (aside(axis) * 2.0 - 1.0) * REACH;
        self.cell(from(x, 0), from(z, 1))
            .or_else(|| self.cell(f64::from(x), f64::from(z)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::osm_parser::{ProcessedNode, ProcessedWay};

    fn wood(id: u64, x: [i32; 2], tags: &[(&str, &str)]) -> ProcessedElement {
        let corners = [(x[0], 0), (x[1], 0), (x[1], 400), (x[0], 400), (x[0], 0)];
        let tags = tags.iter().map(|t| (t.0.to_string(), t.1.to_string()));
        ProcessedElement::Way(ProcessedWay {
            id,
            nodes: corners
                .iter()
                .enumerate()
                .map(|(i, &(x, z))| ProcessedNode {
                    id: id * 10 + i as u64 % 4,
                    tags: Default::default(),
                    x,
                    z,
                })
                .collect(),
            tags: tags
                .chain([("natural".to_string(), "wood".to_string())])
                .collect(),
        })
    }

    const BROAD: (&str, &str) = ("leaf_type", "broadleaved");
    const NEEDLES: (&str, &str) = ("leaf_type", "needleleaved");

    // Share of the trees at a column that follow the needle wood east of x = 200.
    #[test]
    fn two_woods_cross_over_in_a_band() {
        let both = [wood(1, [0, 200], &[BROAD]), wood(2, [200, 400], &[NEEDLES])];
        let woods = Woods::build(&both, [0, 0, 400, 400]);
        let needles = |x: i32| {
            let all: Vec<_> = (0..16)
                .flat_map(|dx| (40..360).map(move |z| (x + dx, z)))
                .filter_map(|(x, z)| woods.at(x, z)?.needles)
                .collect();
            all.iter().filter(|&&n| n).count() as f64 / all.len() as f64
        };
        assert_eq!((needles(100), needles(300)), (0.0, 1.0));
        let (west, middle, east) = (needles(178), needles(192), needles(206));
        assert!((0.1..0.4).contains(&west), "{west}");
        assert!((0.35..0.65).contains(&middle), "{middle}");
        assert!((0.6..0.9).contains(&east), "{east}");
    }

    // A piece of the area says the same as the whole.
    #[test]
    fn a_smaller_job_reads_the_same_woods() {
        let both = [wood(1, [0, 200], &[BROAD]), wood(2, [150, 400], &[NEEDLES])];
        let whole = Woods::build(&both, [0, 0, 400, 400]);
        let turned = [both[1].clone(), both[0].clone()];
        let part = Woods::build(&turned, [100, 100, 300, 300]);
        for x in 140..260 {
            for z in 140..260 {
                assert_eq!(whole.at(x, z), part.at(x, z));
            }
        }
    }

    #[test]
    fn a_leaf_type_shifts_the_mix_and_a_genus_makes_it_pure() {
        let of = |tags: &[(&str, &str)]| Leaves::of(&wood(1, [0, 9], tags)).unwrap();
        assert!((of(&[BROAD]).conifers(0.5) - 0.175).abs() < 1e-9);
        assert_eq!(of(&[BROAD]).conifers(0.96), 0.2);
        assert_eq!(of(&[NEEDLES]).conifers(0.2), 0.85);
        assert_eq!(of(&[NEEDLES]).conifers(0.98), 0.95);
        assert_eq!(of(&[]).conifers(0.4), 0.4);
        let beech = of(&[("genus", "Fagus")]);
        assert_eq!((beech.conifers(0.5), beech.genus), (0.0, Some("Fagus")));
        assert_eq!(of(&[NEEDLES, ("plantation", "yes")]).conifers(0.5), 1.0);
    }
}
