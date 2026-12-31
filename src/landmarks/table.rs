//! Landmarks as files: `assets/structures/landmarks/models` holds one Sponge `.schem` per
//! model and `models.tsv`, a row of placement data each. A file is read when its place is
//! generated, never before.

use super::*;
use crate::structures::schematic::load_exact;
use include_dir::{include_dir, Dir};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::LazyLock;

static DIR: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/assets/structures/landmarks/models");

/// Festive lights and dressing: set by the prescan for a run with `--christmas`.
pub(crate) static SEASON: AtomicBool = AtomicBool::new(false);

/// The columns of `models.tsv`, in order. Lengths are in model blocks or metres; `terrain` marks
/// a model that sits in sloping ground (`Source::SchemOnTerrain`).
pub(super) const COLUMNS: &str = "name\tlocal\tcountry\tqid\tfile\tvariants\tlat\tlon\tanchor_x\t\
anchor_z\tground_y\tground_offset\tground_overlap\tinterior\tsuppress_x\tsuppress_z\treach\theight\t\
terrain\tosm_ids";

struct Row {
    landmark: &'static Landmark,
    plain: &'static [u8],
    /// The christmas dressing and the one with snow on it.
    variants: [Option<&'static [u8]>; 2],
}

fn file(name: &str) -> &'static [u8] {
    DIR.get_file(format!("{name}.schem"))
        .unwrap_or_else(|| panic!("no landmark file {name}.schem"))
        .contents()
}

static ROWS: LazyLock<Vec<Row>> = LazyLock::new(|| {
    let table = DIR.get_file("models.tsv").and_then(|f| f.contents_utf8());
    let mut lines = table.expect("models.tsv").lines();
    assert_eq!(lines.next(), Some(COLUMNS), "models.tsv: columns");
    lines
        .map(|line| read(line).unwrap_or_else(|e| panic!("models.tsv: {e}: {line}")))
        .collect()
});

fn read(line: &'static str) -> Result<Row, String> {
    let c: Vec<&'static str> = line.split('\t').collect();
    let [name, _local, _country, qid, stem, variants, lat, lon, anchor_x, anchor_z, ground_y, ground_offset, ground_overlap, interior, suppress_x, suppress_z, reach, height, terrain, osm_ids] =
        c[..]
    else {
        return Err(format!("{} columns", c.len()));
    };
    fn num<T: std::str::FromStr>(s: &str) -> Result<T, String> {
        s.parse().map_err(|_| format!("not a number: {s}"))
    }
    let ids = osm_ids
        .split_whitespace()
        .map(|id| {
            let kind = match id.as_bytes()[0] {
                b'n' => "node",
                b'w' => "way",
                b'r' => "relation",
                _ => return Err(format!("not an OSM id: {id}")),
            };
            Ok((kind, num(&id[1..])?))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let marker = interior
        .split_whitespace()
        .map(|n| Block::named(n).ok_or_else(|| format!("unknown block {n}")))
        .collect::<Result<Vec<_>, _>>()?;
    let mut seasonal = variants.split(',').filter(|v| !v.is_empty()).map(file);
    let plain = file(stem);
    let landmark = Box::leak(Box::new(Landmark {
        name,
        qid,
        osm_ids: ids.leak(),
        model: match terrain {
            "" => Source::Schem(plain),
            "terrain" => Source::SchemOnTerrain(plain),
            other => return Err(format!("terrain: {other}")),
        },
        lat: num(lat)?,
        lon: num(lon)?,
        anchor_x: num(anchor_x)?,
        anchor_z: num(anchor_z)?,
        ground_y: num(ground_y)?,
        ground_offset: num(ground_offset)?,
        interior_marker: marker.leak(),
        ground_overlap: num(ground_overlap)?,
        suppress_half_x: num(suppress_x)?,
        suppress_half_z: num(suppress_z)?,
        ground_ring_m: 0.0,
        reach_m: num(reach)?,
        height: num(height)?,
        shared_walls: None,
        turn: None,
    }));
    Ok(Row {
        landmark,
        plain,
        variants: [seasonal.next(), seasonal.next()],
    })
}

/// The files' landmarks, in the order of the table.
pub(super) fn rows() -> impl Iterator<Item = &'static Landmark> {
    ROWS.iter().map(|r| r.landmark)
}

fn row(bytes: &[u8]) -> Option<&'static Row> {
    ROWS.iter().find(|r| std::ptr::eq(r.plain, bytes))
}

/// Whether this is a model of the table, read block for block.
pub(super) fn is_ours(landmark: &Landmark) -> bool {
    matches!(landmark.model, Source::Schem(b) | Source::SchemOnTerrain(b) if row(b).is_some())
}

/// The blocks of one of the table's models as this run dresses it; `None` for any other file.
pub(super) fn load(bytes: &[u8]) -> Option<Result<PalettizedSchematic, String>> {
    let row = row(bytes)?;
    let [christmas, snow] = row.variants;
    let dressed = match (christmas, snow) {
        // The one house with more than the christmas lights.
        (Some(christmas), Some(snow)) => {
            match std::env::var("ARNIS_LANDMARK_SEASON")
                .as_deref()
                .map(str::trim)
            {
                Ok("christmas") => christmas,
                Ok("christmas-snow") | Ok("winter") => snow,
                _ => row.plain,
            }
        }
        (Some(festive), None)
            if SEASON.load(Ordering::Relaxed) || std::env::var_os("LANDMARK_SEASON").is_some() =>
        {
            festive
        }
        _ => row.plain,
    };
    Some(load_exact(dressed))
}
