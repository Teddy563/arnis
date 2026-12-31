//! Which country a place lies in, from Natural Earth's borders (`assets/borders`).
//! `country_at` reads the 1:110m ones: a few kilometres off, without small islands.
//! `of_place` reads the 1:50m ones and a table of what those still miss.

use once_cell::sync::Lazy;

struct Country {
    code: String,
    /// Outer rings as (longitude, latitude) in degrees.
    rings: Vec<Vec<(f64, f64)>>,
    /// Bounding box of all rings: min lon, min lat, max lon, max lat.
    bbox: (f64, f64, f64, f64),
}

static COUNTRIES: Lazy<Vec<Country>> = Lazy::new(|| {
    parse(include_bytes!("../assets/borders/countries_110m.bin")).unwrap_or_else(|e| {
        eprintln!("Warning: the bundled country borders do not read ({e})");
        Vec::new()
    })
});

fn parse(bytes: &[u8]) -> Result<Vec<Country>, String> {
    let mut at = 0usize;
    let mut take = |n: usize| -> Result<&[u8], String> {
        let s = bytes.get(at..at + n).ok_or("truncated")?;
        at += n;
        Ok(s)
    };
    if take(4)? != b"CTRY" {
        return Err("bad magic".to_string());
    }
    let u16_at = |b: &[u8]| u16::from_le_bytes([b[0], b[1]]) as usize;
    let count = u16_at(take(2)?);
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let code = String::from_utf8(take(2)?.to_vec()).map_err(|e| e.to_string())?;
        let ring_count = u16_at(take(2)?);
        let mut rings = Vec::with_capacity(ring_count);
        let mut bbox = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for _ in 0..ring_count {
            let points = u16_at(take(2)?);
            let raw = take(points * 4)?;
            let ring: Vec<(f64, f64)> = raw
                .as_chunks::<4>()
                .0
                .iter()
                .map(|c| {
                    let lon = i16::from_le_bytes([c[0], c[1]]) as f64 / 100.0;
                    let lat = i16::from_le_bytes([c[2], c[3]]) as f64 / 100.0;
                    (lon, lat)
                })
                .collect();
            for &(lon, lat) in &ring {
                bbox = (
                    bbox.0.min(lon),
                    bbox.1.min(lat),
                    bbox.2.max(lon),
                    bbox.3.max(lat),
                );
            }
            rings.push(ring);
        }
        out.push(Country { code, rings, bbox });
    }
    Ok(out)
}

/// Even-odd point in ring.
pub fn inside(ring: &[(f64, f64)], lon: f64, lat: f64) -> bool {
    let mut hit = false;
    let mut j = ring.len() - 1;
    for i in 0..ring.len() {
        let (xi, yi) = ring[i];
        let (xj, yj) = ring[j];
        if (yi > lat) != (yj > lat) && lon < (xj - xi) * (lat - yi) / (yj - yi) + xi {
            hit = !hit;
        }
        j = i;
    }
    hit
}

/// Farthest a place off every border (a coast, or a country too small for the 1:110m map)
/// is still given the nearest country, in degrees.
const NEAREST_REACH: f64 = 1.5;

/// ISO 3166-1 alpha-2 code of the country at a place, or of the nearest one within
/// `NEAREST_REACH` degrees; None out at sea.
pub fn country_at(lat: f64, lon: f64) -> Option<&'static str> {
    let countries: &'static [Country] = &COUNTRIES;
    for c in countries {
        let (x0, y0, x1, y1) = c.bbox;
        if lon < x0 || lon > x1 || lat < y0 || lat > y1 {
            continue;
        }
        if c.rings.iter().any(|r| r.len() >= 3 && inside(r, lon, lat)) {
            return Some(&c.code);
        }
    }
    // Off every outline: the country with the nearest border point, east-west distances
    // shrunk with the latitude.
    let k = lat.to_radians().cos().max(0.1);
    countries
        .iter()
        .flat_map(|c| {
            c.rings
                .iter()
                .flatten()
                .map(move |&(x, y)| (((x - lon) * k).hypot(y - lat), c))
        })
        .filter(|(d, _)| *d <= NEAREST_REACH)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, c)| c.code.as_str())
}

/// Territories the 1:50m outlines miss, and towns they put on the wrong side of a border
/// (south, west, north, east). The first box that holds a place counts.
#[rustfmt::skip]
const SMALL: &[(&str, [f64; 4])] = &[
    ("MO", [22.18, 113.528, 22.2165, 113.562]),
    ("MO", [22.108, 113.548, 22.183, 113.62]),
    ("MO", [22.195, 113.562, 22.2165, 113.585]),
    ("CN", [22.0, 113.3, 22.45, 113.7]),
    ("CN", [22.43, 113.75, 22.518, 113.95]),
    ("CN", [22.518, 113.75, 22.9, 114.1]),
    ("CN", [22.537, 114.1, 22.9, 114.2]),
    ("CN", [22.552, 114.2, 22.9, 114.7]),
    ("CN", [22.42, 114.45, 22.7, 114.7]),
    ("HK", [22.13, 113.82, 22.57, 114.45]),
    ("CX", [-10.6, 105.5, -10.4, 105.8]),
    ("CC", [-12.3, 96.7, -11.8, 97.0]),
    ("TK", [-9.6, -172.7, -8.4, -171.0]),
    ("PN", [-25.2, -130.3, -23.8, -124.7]),
    ("SH", [-37.5, -12.8, -36.9, -12.1]),
    ("GG", [49.69, -2.27, 49.75, -2.14]),
    ("GI", [36.1, -5.37, 36.155, -5.33]),
    ("VA", [41.9, 12.4455, 41.9075, 12.4585]),
    ("MU", [-19.9, 63.2, -19.5, 63.7]),
    ("AU", [-32.0, 158.8, -31.3, 159.4]),
    ("NZ", [-31.6, -179.1, -29.0, -177.6]),
    ("CO", [12.4, -81.8, 13.5, -81.2]),
    ("ES", [35.87, -5.39, 35.92, -5.27]),
    ("ES", [35.26, -2.97, 35.325, -2.92]),
    ("TH", [17.32, 104.65, 17.43, 104.795]),
    ("TH", [20.3, 99.8, 20.4445, 99.95]),
    ("MM", [16.6, 98.4, 16.75, 98.52]),
    ("LA", [16.5, 104.743, 16.65, 104.9]),
    ("RW", [-1.6, 29.95, -1.4265, 30.06]),
    ("RW", [-2.38, 30.7, -2.28, 30.783]),
    ("SR", [5.4, -54.2, 5.6, -54.045]),
    ("UG", [3.5, 32.0, 3.583, 32.15]),
    ("NP", [27.85, 85.85, 27.9735, 85.965]),
    ("CD", [0.0, 29.6, 0.1, 29.715]),
    ("IN", [24.225, 94.2, 24.3, 94.306]),
    ("KE", [3.45, 38.98, 3.525, 39.1]),
    ("KE", [3.85, 41.78, 3.955, 41.868]),
    ("AO", [-17.389, 14.25, -17.25, 18.35]),
    ("AO", [-17.9, 19.72, -17.8, 19.82]),
    ("AO", [-18.03, 21.38, -17.97, 21.44]),
    ("ZW", [-18.0, 25.75, -17.926, 25.855]),
    ("US", [27.502, -99.52, 27.6, -99.4]),
    ("US", [28.66, -100.5, 28.78, -100.4]),
    ("US", [48.5, -93.45, 48.605, -93.35]),
    ("US", [31.755, -106.495, 31.9, -106.4]),
    ("US", [25.905, -97.52, 25.99, -97.42]),
    ("CA", [42.22, -83.07, 42.3185, -82.95]),
    ("EE", [59.34, 28.1, 59.42, 28.2]),
    ("HR", [42.62, 18.0, 42.69, 18.12]),
    ("TR", [37.066, 41.15, 37.12, 41.3]),
    ("CL", [-54.96, -67.8, -54.915, -67.4]),
    ("BO", [-11.1, -68.85, -11.018, -68.75]),
    ("CO", [7.0, -70.83, 7.0925, -70.7]),
    ("CR", [9.512, -82.66, 9.56, -82.6]),
];

/// Territories that follow another country where a table has no row for them.
const LIKE: &[(&str, &str)] = &[
    ("AD", "ES"),
    ("AS", "US"),
    ("AX", "FI"),
    ("BL", "FR"),
    ("FO", "DK"),
    ("GF", "FR"),
    ("GG", "GB"),
    ("GI", "GB"),
    ("GP", "FR"),
    ("GU", "US"),
    ("IM", "GB"),
    ("JE", "GB"),
    ("LI", "CH"),
    ("MC", "FR"),
    ("MF", "FR"),
    ("MP", "US"),
    ("MQ", "FR"),
    ("PM", "FR"),
    ("RE", "FR"),
    ("SJ", "NO"),
    ("SM", "IT"),
    ("VA", "IT"),
    ("VI", "US"),
    ("YT", "FR"),
];

/// The country a territory follows where a table has no row for `code`.
pub fn like(code: &str) -> Option<&'static str> {
    LIKE.iter().find(|l| l.0 == code).map(|l| l.1)
}

/// One ring of a country, with the box round it as in `Country`.
struct Outline {
    code: &'static str,
    bbox: (f64, f64, f64, f64),
    ring: Vec<(f64, f64)>,
}

/// The smallest country first, so one that lies inside another is met before it.
static OUTLINES: Lazy<Vec<Outline>> = Lazy::new(|| {
    parse_outlines(include_bytes!("../assets/borders/countries_50m.bin")).unwrap_or_else(|| {
        eprintln!("Warning: the bundled country outlines do not read");
        Vec::new()
    })
});

fn parse_outlines(mut bytes: &'static [u8]) -> Option<Vec<Outline>> {
    let mut take = |n: usize| -> Option<&'static [u8]> {
        let (head, rest) = bytes.split_at_checked(n)?;
        bytes = rest;
        Some(head)
    };
    let word = |b: &[u8]| u16::from_le_bytes([b[0], b[1]]);
    if take(4)? != b"CTR2" {
        return None;
    }
    let mut out = Vec::new();
    for _ in 0..word(take(2)?) {
        let code = std::str::from_utf8(take(2)?).ok()?;
        for _ in 0..word(take(2)?) {
            let mut lon = i32::from(word(take(2)?) as i16);
            let mut lat = i32::from(word(take(2)?) as i16);
            let steps = usize::from(word(take(2)?));
            let degrees = |v: i32| f64::from(v) / 100.0;
            let mut ring = vec![(degrees(lon), degrees(lat))];
            for step in take(steps * 2)?.as_chunks::<2>().0 {
                lon += i32::from(step[0] as i8);
                lat += i32::from(step[1] as i8);
                ring.push((degrees(lon), degrees(lat)));
            }
            let bbox = ring
                .iter()
                .fold((f64::MAX, f64::MAX, f64::MIN, f64::MIN), |b, &(x, y)| {
                    (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y))
                });
            out.push(Outline { code, bbox, ring });
        }
    }
    Some(out)
}

/// ISO 3166-1 alpha-2 code of the country or territory at a place, or of the nearest one within
/// `NEAREST_REACH` degrees; None out at sea. The one answer for whatever goes by country with
/// `--regional-style on`; without it the engine keeps to `country_at`.
pub fn of_place(lat: f64, lon: f64) -> Option<&'static str> {
    let small = SMALL
        .iter()
        .find(|(_, [s, w, n, e])| (*s..=*n).contains(&lat) && (*w..=*e).contains(&lon));
    if let Some(small) = small {
        return Some(small.0);
    }
    // East-west distances shrink with the latitude.
    let k = lat.to_radians().cos().max(0.1);
    let within = |o: &Outline, reach: f64| {
        let (x0, y0, x1, y1) = o.bbox;
        (y0 - reach..=y1 + reach).contains(&lat) && (x0 - reach / k..=x1 + reach / k).contains(&lon)
    };
    let holds = |o: &&Outline| within(o, 0.0) && inside(&o.ring, lon, lat);
    if let Some(o) = OUTLINES.iter().find(holds) {
        return Some(o.code);
    }
    OUTLINES
        .iter()
        .filter(|o| within(o, NEAREST_REACH))
        .flat_map(|o| o.ring.iter().map(move |p| (o.code, p)))
        .map(|(code, &(x, y))| (((x - lon) * k).hypot(y - lat), code))
        .filter(|(d, _)| *d <= NEAREST_REACH)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, code)| code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_countries_round_the_world() {
        let cases = [
            ((52.52, 13.40), "DE"),
            ((48.85, 2.35), "FR"),
            ((41.90, 12.50), "IT"),
            ((46.95, 7.45), "CH"),
            ((48.21, 16.37), "AT"),
            ((52.37, 4.90), "NL"),
            ((50.85, 4.35), "BE"),
            ((40.42, -3.70), "ES"),
            ((38.72, -9.14), "PT"),
            ((51.51, -0.13), "GB"),
            ((53.35, -6.26), "IE"),
            ((52.23, 21.01), "PL"),
            ((50.08, 14.44), "CZ"),
            ((59.33, 18.07), "SE"),
            ((55.68, 12.57), "DK"),
            ((55.75, 37.62), "RU"),
            ((41.01, 28.98), "TR"),
            ((40.71, -74.0), "US"),
            ((34.05, -118.24), "US"),
            ((43.65, -79.38), "CA"),
            ((19.43, -99.13), "MX"),
            ((-23.55, -46.63), "BR"),
            ((35.68, 139.69), "JP"),
            ((39.90, 116.40), "CN"),
            ((37.57, 126.98), "KR"),
            ((-33.87, 151.21), "AU"),
            ((-36.85, 174.76), "NZ"),
            ((-26.20, 28.05), "ZA"),
            ((28.61, 77.21), "IN"),
            ((25.20, 55.27), "AE"),
        ];
        for ((lat, lon), want) in cases {
            assert_eq!(country_at(lat, lon), Some(want), "{lat}, {lon}");
        }
    }

    #[test]
    fn coasts_get_the_nearest_country_and_the_open_sea_none() {
        // Singapore is too small for the 1:110m map; Malaysia lies next to it.
        assert!(country_at(1.29, 103.85).is_some());
        // The middle of the Atlantic.
        assert_eq!(country_at(30.0, -40.0), None);
    }

    #[test]
    fn islands_and_border_towns_get_their_own_country() {
        let mut wrong = Vec::new();
        for line in include_str!("../tests/regional/places.txt").lines() {
            let f: Vec<&str> = line.split(' ').collect();
            let (lat, lon): (f64, f64) = (f[2].parse().unwrap(), f[3].parse().unwrap());
            let got = of_place(lat, lon);
            if got != Some(f[0]) {
                wrong.push(format!("{} {}: {got:?}", f[0], f[1]));
            }
        }
        assert!(wrong.is_empty(), "{wrong:?}");
        assert_eq!(of_place(30.0, -40.0), None);
    }

    #[test]
    fn a_damaged_outline_file_does_not_read() {
        let whole: &'static [u8] = include_bytes!("../assets/borders/countries_50m.bin");
        assert!(parse_outlines(whole).is_some());
        assert!(parse_outlines(&whole[..whole.len() - 1]).is_none());
        assert!(parse_outlines(b"CTRY\0\0").is_none());
    }
}
