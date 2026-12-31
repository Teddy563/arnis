//! What grows on Romanian field blocks and how they are divided. Crop and fruit shares are
//! Eurostat's (apro_cpshr 2023-2025, ef_lus_allcrops 2020) by development region. How potatoes,
//! vegetables and watermelons spread inside a region, the field sizes and the rates of trees,
//! bushes and hay are estimates.

use super::{Land, Rules};
use crate::element_processing::field_texture::Crop;
use crate::nature_region::fields::Sown;

const CROPS: [Crop; 14] = [
    Crop::Wheat,
    Crop::Wheat, // barley
    Crop::Regional(Sown::Maize),
    Crop::Sunflowers,
    Crop::Regional(Sown::Rapeseed),
    Crop::Potatoes, // soy
    Crop::Beetroots,
    Crop::Regional(Sown::Clover),
    Crop::Regional(Sown::Idle),
    Crop::Potatoes,
    super::MARKET_GARDEN,
    Crop::Wheat, // oats, rye, triticale
    Crop::Regional(Sown::Watermelons),
    Crop::Regional(Sown::Pumpkins),
];

/// Communes (SIRUTA codes) on the Danube sands round Dabuleni, where the watermelons grow.
const SANDS: [u64; 10] = [
    70637, 70879, 71607, 71956, 72007, 74883, 127224, 127251, 129282, 129629,
];

const FRUIT: [&str; 7] = [
    "apple_trees",
    "pear_trees",
    "plum_trees",
    "cherry_trees",
    "fruit_trees", // apricot and peach
    "walnut_trees",
    "nut_trees",
];

struct Region {
    counties: &'static [&'static str],
    /// Shares of orchard land in ten thousandths, in `FRUIT` order.
    fruit: [u32; 7],
}

#[rustfmt::skip]
const REGIONS: [Region; 8] = [
    Region { counties: &["BH", "BN", "CJ", "MM", "SM", "SJ"],
        fruit: [3700, 221, 4437, 434, 221, 619, 368] },
    Region { counties: &["AB", "BV", "CV", "HR", "MS", "SB"],
        fruit: [5512, 329, 2541, 249, 127, 779, 464] },
    Region { counties: &["BC", "BT", "IS", "NT", "SV", "VS"],
        fruit: [4388, 262, 3372, 330, 168, 928, 552] },
    Region { counties: &["BR", "BZ", "CT", "GL", "TL", "VN"],
        fruit: [2001, 119, 5581, 546, 278, 924, 550] },
    Region { counties: &["AG", "CL", "DB", "GR", "IL", "PH", "TR"],
        fruit: [3757, 224, 5022, 491, 250, 160, 95] },
    Region { counties: &["B", "IF"],
        fruit: [2230, 133, 5703, 558, 284, 684, 407] },
    Region { counties: &["DJ", "GJ", "MH", "OT", "VL"],
        fruit: [2139, 128, 6306, 617, 314, 312, 185] },
    Region { counties: &["AR", "CS", "HD", "TM"],
        fruit: [2284, 136, 4930, 482, 246, 1205, 717] },
];

/// Shares of arable land in ten thousandths, in `CROPS` order. They add up to the regions'
/// measured ones; "DJs" and "OTs" are the sands of Dolj and Olt.
#[rustfmt::skip]
const SHARES: [(&str, [u32; 14]); 44] = [
    ("AB", [1535, 364, 3032, 355, 271, 180, 120, 2800, 631, 143, 53, 501, 0, 15]),
    ("AG", [3320, 887, 2198, 1299, 1248, 119, 0, 470, 108, 35, 71, 228, 2, 15]),
    ("AR", [2925, 358, 2340, 824, 997, 248, 2, 1087, 707, 69, 70, 354, 5, 15]),
    ("B", [3216, 864, 1430, 1605, 1711, 4, 0, 381, 108, 3, 90, 564, 10, 15]),
    ("BC", [1823, 248, 3337, 1624, 513, 207, 74, 1551, 45, 102, 43, 414, 4, 15]),
    ("BH", [1909, 272, 2911, 992, 542, 234, 8, 1981, 493, 132, 92, 416, 3, 15]),
    ("BN", [1909, 272, 2911, 992, 542, 234, 8, 1981, 493, 132, 92, 416, 3, 15]),
    ("BR", [3004, 1118, 2154, 1706, 739, 159, 2, 626, 44, 5, 67, 328, 33, 15]),
    ("BT", [1828, 248, 3345, 1628, 514, 208, 74, 1555, 45, 77, 43, 415, 4, 15]),
    ("BV", [1428, 339, 2821, 330, 252, 167, 112, 2605, 587, 829, 50, 466, 0, 14]),
    ("BZ", [3006, 1119, 2155, 1707, 739, 159, 2, 626, 44, 5, 68, 328, 27, 15]),
    ("CJ", [1909, 272, 2911, 992, 542, 234, 8, 1981, 493, 132, 92, 416, 3, 15]),
    ("CL", [3307, 884, 2189, 1294, 1243, 118, 0, 468, 107, 35, 71, 227, 40, 15]),
    ("CS", [2930, 358, 2344, 825, 999, 248, 2, 1089, 708, 69, 54, 354, 5, 15]),
    ("CT", [3008, 1119, 2156, 1708, 740, 159, 2, 627, 44, 5, 68, 328, 22, 15]),
    ("CV", [1405, 333, 2775, 325, 248, 165, 110, 2563, 577, 978, 49, 458, 0, 14]),
    ("DB", [3299, 882, 2183, 1291, 1240, 118, 0, 467, 107, 35, 127, 227, 10, 15]),
    ("DJ", [3749, 600, 2141, 1835, 573, 19, 0, 441, 127, 26, 92, 334, 46, 15]),
    ("DJs", [2831, 453, 1617, 1386, 433, 14, 0, 333, 96, 20, 99, 252, 2452, 11]),
    ("GJ", [3774, 605, 2156, 1848, 577, 19, 0, 444, 128, 26, 66, 336, 5, 15]),
    ("GL", [2994, 1114, 2146, 1700, 736, 158, 2, 624, 44, 5, 108, 327, 27, 15]),
    ("GR", [3289, 879, 2177, 1287, 1236, 117, 0, 466, 107, 35, 127, 226, 40, 15]),
    ("HD", [2930, 358, 2344, 825, 999, 248, 2, 1089, 708, 69, 54, 354, 5, 15]),
    ("HR", [1405, 333, 2775, 325, 248, 165, 110, 2563, 577, 978, 49, 458, 0, 14]),
    ("IF", [3216, 864, 1430, 1605, 1711, 4, 0, 381, 108, 3, 90, 564, 10, 15]),
    ("IL", [3311, 885, 2191, 1296, 1245, 118, 0, 469, 107, 35, 71, 227, 30, 15]),
    ("IS", [1825, 248, 3341, 1626, 514, 208, 74, 1553, 45, 77, 55, 414, 4, 15]),
    ("MH", [3764, 603, 2150, 1843, 575, 19, 0, 443, 128, 26, 66, 335, 33, 15]),
    ("MM", [1884, 268, 2873, 979, 535, 231, 8, 1955, 487, 261, 91, 411, 3, 15]),
    ("MS", [1529, 363, 3022, 354, 270, 179, 120, 2790, 628, 178, 53, 499, 0, 15]),
    ("NT", [1814, 246, 3320, 1615, 511, 206, 74, 1544, 45, 153, 42, 412, 4, 15]),
    ("OT", [3746, 600, 2140, 1834, 573, 19, 0, 441, 127, 26, 99, 334, 46, 15]),
    ("OTs", [2831, 453, 1617, 1386, 433, 14, 0, 333, 96, 20, 99, 252, 2452, 11]),
    ("PH", [3319, 887, 2197, 1299, 1248, 119, 0, 470, 107, 35, 71, 228, 6, 15]),
    ("SB", [1529, 363, 3022, 354, 270, 179, 120, 2790, 628, 178, 53, 499, 0, 15]),
    ("SJ", [1909, 272, 2911, 992, 542, 234, 8, 1981, 493, 132, 92, 416, 3, 15]),
    ("SM", [1896, 270, 2892, 985, 539, 232, 8, 1968, 490, 197, 92, 413, 3, 15]),
    ("SV", [1773, 241, 3245, 1579, 499, 202, 72, 1509, 44, 373, 41, 403, 4, 15]),
    ("TL", [3008, 1119, 2156, 1708, 740, 159, 2, 627, 44, 5, 68, 328, 22, 15]),
    ("TM", [2930, 358, 2344, 825, 999, 248, 2, 1089, 708, 69, 54, 354, 5, 15]),
    ("TR", [3296, 881, 2182, 1290, 1239, 118, 0, 467, 107, 35, 85, 226, 60, 15]),
    ("VL", [3774, 605, 2156, 1848, 577, 19, 0, 444, 128, 26, 66, 336, 5, 15]),
    ("VN", [3011, 1120, 2158, 1709, 741, 159, 2, 627, 44, 5, 68, 329, 11, 15]),
    ("VS", [1832, 249, 3354, 1632, 516, 209, 75, 1559, 45, 51, 43, 416, 4, 15]),
];

fn land(county: &str) -> Land {
    let plain = Land {
        trees: 0.04,
        bushes: 0.4,
        hay: 0.05,
        stacks: false,
        worn: 0.10,
        edge_woods: 0.03,
        wild: 0.0,
    };
    match county {
        "BR" | "CL" | "CT" | "IL" | "TL" => plain,
        "B" | "DJ" | "GR" | "IF" | "OT" | "TR" => Land {
            trees: 0.1,
            worn: 0.07,
            ..plain
        },
        "AR" | "BH" | "SM" | "TM" => Land {
            trees: 0.15,
            bushes: 0.8,
            hay: 0.2,
            worn: 0.04,
            ..plain
        },
        "BC" | "BT" | "GL" | "IS" | "VS" => Land {
            trees: 0.3,
            bushes: 2.0,
            hay: 0.2,
            worn: 0.06,
            edge_woods: 0.08,
            wild: 8.0,
            ..plain
        },
        "AG" | "BZ" | "DB" | "GJ" | "MH" | "PH" | "VL" | "VN" => Land {
            trees: 0.8,
            bushes: 4.0,
            hay: 0.4,
            stacks: true,
            worn: 0.03,
            edge_woods: 0.14,
            wild: 25.0,
        },
        "BN" | "BV" | "CS" | "HD" | "HR" | "MM" | "NT" | "SV" => Land {
            trees: 0.8,
            bushes: 3.0,
            hay: 1.0,
            stacks: true,
            worn: 0.02,
            edge_woods: 0.18,
            wild: 35.0,
        },
        _ => Land {
            trees: 0.6,
            bushes: 4.0,
            hay: 0.4,
            stacks: true,
            worn: 0.03,
            edge_woods: 0.12,
            wild: 25.0,
        },
    }
}

/// Whether block `id` lies in a commune of the melon sands.
pub(super) fn on_sands(id: u64) -> bool {
    SANDS.contains(&(id / 100_000))
}

pub(super) fn rules(county: &str, sands: bool) -> Option<Rules> {
    let region = REGIONS.iter().find(|r| r.counties.contains(&county))?;
    let row = if sands {
        format!("{county}s")
    } else {
        county.to_string()
    };
    let shares = SHARES
        .iter()
        .find(|s| s.0 == row)
        .or_else(|| SHARES.iter().find(|s| s.0 == county))?;
    let (width, length, joined, baulks) = match county {
        "BR" | "CL" | "CT" | "IL" | "TM" | "TR" => ((100.0, 300.0), (600.0, 1500.0), 0, 0),
        "AR" | "B" | "BH" | "BZ" | "DJ" | "GL" | "GR" | "IF" | "MH" | "OT" | "SM" | "TL" => {
            ((20.0, 150.0), (300.0, 1000.0), 0, 5)
        }
        "AB" | "BN" | "CS" | "GJ" | "HD" | "MM" | "NT" | "SJ" | "SV" | "VL" => {
            ((5.0, 20.0), (50.0, 250.0), 15, 35)
        }
        _ => ((8.0, 40.0), (100.0, 400.0), 25, 25),
    };
    Some(Rules {
        country: Some("RO"),
        width,
        length,
        joined,
        baulks,
        crops: CROPS.into_iter().zip(shares.1).collect(),
        fruit: FRUIT.into_iter().zip(region.fruit).collect(),
        land: land(county),
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_county_has_rules_and_its_shares_add_up() {
        let counties: Vec<&str> = super::REGIONS
            .iter()
            .flat_map(|r| r.counties)
            .copied()
            .collect();
        assert_eq!(counties.len(), 42);
        for c in counties {
            let r = super::rules(c, false).unwrap();
            for total in [
                r.crops.iter().map(|c| c.1).sum::<u32>(),
                r.fruit.iter().map(|f| f.1).sum(),
            ] {
                assert!((9950..=10050).contains(&total), "{c}: {total}");
            }
        }
        let melons = |sands| super::rules("DJ", sands).unwrap().crops[12].1;
        assert!(melons(true) > 20 * melons(false));
        assert!(super::on_sands(7_200_700_001) && !super::on_sands(6_501_101_265));
        assert!(super::rules("XX", false).is_none());
    }
}
