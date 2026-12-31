//! Repack Overture's planet `buildings.pmtiles` into the small archive Arnis reads
//! (`--overture-pmtiles` / `--local-data`), keeping exactly what the tile reader in
//! `src/overture/tiles.rs` uses, so a world made from either file is the same block for block.
//!
//! Per z14 tile (the only zoom the reader asks for), per `building` feature, in the original
//! order, tile buffers included:
//! - non-OSM footprint: its largest exterior ring (the one the reader picks, same integer
//!   coordinates: the z14 lattice of 4096 steps is already 0.4 to 0.6 m, about half a block)
//!   plus `id` and the attributes the reader copies (height, min_height, num_floors, subtype,
//!   class, roof_*, facade_*), values unchanged;
//! - OSM-sourced footprint: only what the height backfill uses, an `osm` ref (way/relation id),
//!   height and num_floors (when the generator would use them) and the bounding rectangle of
//!   its ring (the reader keeps a hint only when that box reaches the area asked for);
//!   rows that would give no usable hint are dropped.
//!
//! Everything else goes: lower zooms, the building_part layer, sources JSON, names, ids of
//! OSM rows. Tiles whose whole neighbourhood is far sea or Antarctica on the world mask are
//! dropped. Tiles are zstd compressed, directories gzip (PMTiles v3, clustered).
//!
//! usage: overture_repack IN.pmtiles OUT.pmtiles [--mask MASK.bin] [--level N] [--limit N]

#[allow(dead_code)]
#[path = "../overture/mvt.rs"]
mod mvt;

use rayon::prelude::*;
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};

const Z: u8 = 14;
const LAYER: &str = "building";
const SKIP_IDS: &[&str] = &[
    "f8c0757e-c059-49e4-9757-7e278751926f",
    "300e8ad6-8834-4704-9f3c-f0f082439da5",
    "e1286a9a-92bb-4d99-9f66-61d383c399f4",
];
const HINT_MIN_HEIGHT_M: f64 = 2.5;
const HINT_MAX_HEIGHT_M: f64 = 500.0;
/// The attributes `feature_to_building` copies for a kept footprint, besides `id`.
const KEEP: &[&str] = &[
    "height",
    "min_height",
    "num_floors",
    "subtype",
    "class",
    "roof_shape",
    "roof_material",
    "roof_orientation",
    "facade_color",
    "roof_color",
    "roof_height",
    "facade_material",
];

// ─── PMTiles reading/writing ─────────────────────────────────────────────

#[derive(Clone, Copy, Debug)]
struct Entry {
    tile_id: u64,
    run_length: u32,
    length: u32,
    offset: u64,
}

fn varint(buf: &[u8], pos: &mut usize) -> u64 {
    let (mut v, mut s) = (0u64, 0);
    loop {
        let b = buf[*pos];
        *pos += 1;
        v |= u64::from(b & 0x7f) << s;
        if b < 0x80 {
            return v;
        }
        s += 7;
    }
}

fn put_varint(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push((v as u8) | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

fn gunzip(b: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    flate2::read::GzDecoder::new(b)
        .read_to_end(&mut out)
        .expect("gzip");
    out
}

fn gzip(b: &[u8]) -> Vec<u8> {
    let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    e.write_all(b).unwrap();
    e.finish().unwrap()
}

fn decode_dir(buf: &[u8]) -> Vec<Entry> {
    let mut p = 0;
    let n = varint(buf, &mut p) as usize;
    let mut e = vec![
        Entry {
            tile_id: 0,
            run_length: 0,
            length: 0,
            offset: 0
        };
        n
    ];
    let mut id = 0;
    for x in e.iter_mut() {
        id += varint(buf, &mut p);
        x.tile_id = id;
    }
    for x in e.iter_mut() {
        x.run_length = varint(buf, &mut p) as u32;
    }
    for x in e.iter_mut() {
        x.length = varint(buf, &mut p) as u32;
    }
    for i in 0..n {
        let v = varint(buf, &mut p);
        e[i].offset = if v == 0 {
            e[i - 1].offset + u64::from(e[i - 1].length)
        } else {
            v - 1
        };
    }
    e
}

fn encode_dir(e: &[Entry]) -> Vec<u8> {
    let mut out = Vec::new();
    put_varint(&mut out, e.len() as u64);
    let mut last = 0;
    for x in e {
        put_varint(&mut out, x.tile_id - last);
        last = x.tile_id;
    }
    for x in e {
        put_varint(&mut out, u64::from(x.run_length));
    }
    for x in e {
        put_varint(&mut out, u64::from(x.length));
    }
    for (i, x) in e.iter().enumerate() {
        if i > 0 && x.offset == e[i - 1].offset + u64::from(e[i - 1].length) {
            put_varint(&mut out, 0);
        } else {
            put_varint(&mut out, x.offset + 1);
        }
    }
    out
}

fn u64_at(b: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(b[at..at + 8].try_into().unwrap())
}

fn read_at(f: &File, off: u64, len: usize) -> Vec<u8> {
    let mut b = vec![0u8; len];
    #[cfg(unix)]
    std::os::unix::fs::FileExt::read_exact_at(f, &mut b, off).expect("read");
    // Windows has no read_exact_at; seek_read takes the offset too, so threads can share the file.
    #[cfg(windows)]
    {
        let mut done = 0;
        while done < len {
            let n = std::os::windows::fs::FileExt::seek_read(f, &mut b[done..], off + done as u64);
            let n = n.expect("read");
            assert!(n > 0, "read past the end of the file");
            done += n;
        }
    }
    b
}

fn zxy_to_id(z: u8, x: u32, y: u32) -> u64 {
    let n = 1u64 << z;
    let mut id = ((1u64 << (2 * u32::from(z))) - 1) / 3;
    let (mut tx, mut ty) = (u64::from(x), u64::from(y));
    let mut side = n >> 1;
    while side > 0 {
        let rx = u64::from(tx & side != 0);
        let ry = u64::from(ty & side != 0);
        id += side * side * ((3 * rx) ^ ry);
        if ry == 0 {
            if rx == 1 {
                tx = side.wrapping_sub(1).wrapping_sub(tx);
                ty = side.wrapping_sub(1).wrapping_sub(ty);
            }
            std::mem::swap(&mut tx, &mut ty);
        }
        side >>= 1;
    }
    id
}

fn id_to_xy(z: u8, id: u64) -> (u32, u32) {
    let base = ((1u64 << (2 * u32::from(z))) - 1) / 3;
    let n = 1u64 << z;
    let mut t = id - base;
    let (mut x, mut y) = (0u64, 0u64);
    let mut s = 1u64;
    while s < n {
        let rx = 1 & (t / 2);
        let ry = 1 & (t ^ rx);
        if ry == 0 {
            if rx == 1 {
                x = s - 1 - x;
                y = s - 1 - y;
            }
            std::mem::swap(&mut x, &mut y);
        }
        x += s * rx;
        y += s * ry;
        t /= 4;
        s *= 2;
    }
    (x as u32, y as u32)
}

// ─── The reader's rules (copies of src/overture/{tiles,mod}.rs) ──────────

fn parse_record_id(record_id: &str) -> Option<(bool, u64)> {
    let mut chars = record_id.trim().chars();
    let rel = match chars.next()? {
        'w' | 'W' => false,
        'r' | 'R' => true,
        _ => return None,
    };
    let id: u64 = chars.as_str().split('@').next()?.parse().ok()?;
    Some((rel, id))
}

fn parse_sources(sources: &str) -> Option<(bool, u64)> {
    let parsed: serde_json::Value = serde_json::from_str(sources).ok()?;
    for entry in parsed.as_array()? {
        let Some(dataset) = entry.get("dataset").and_then(|v| v.as_str()) else {
            continue;
        };
        if !dataset.eq_ignore_ascii_case("OpenStreetMap") {
            continue;
        }
        if let Some(r) = entry
            .get("record_id")
            .and_then(|v| v.as_str())
            .and_then(parse_record_id)
        {
            return Some(r);
        }
    }
    None
}

fn geometry_is_osm(sources: &str) -> bool {
    let Ok(serde_json::Value::Array(entries)) = serde_json::from_str(sources) else {
        return false;
    };
    let dataset =
        |e: &serde_json::Value| e.get("dataset").and_then(|v| v.as_str()).map(str::to_owned);
    let covers = |e: &serde_json::Value| {
        e.get("property")
            .and_then(|v| v.as_str())
            .is_none_or(str::is_empty)
    };
    entries
        .iter()
        .filter(|e| dataset(e).is_some())
        .find(|e| covers(e))
        .or_else(|| entries.iter().find(|e| dataset(e).is_some()))
        .and_then(dataset)
        .is_some_and(|d| d.eq_ignore_ascii_case("OpenStreetMap"))
}

// ─── MVT writing ─────────────────────────────────────────────────────────

fn key(out: &mut Vec<u8>, field: u32, wire: u8) {
    put_varint(out, u64::from(field << 3 | u32::from(wire)));
}

fn len_field(out: &mut Vec<u8>, field: u32, body: &[u8]) {
    key(out, field, 2);
    put_varint(out, body.len() as u64);
    out.extend_from_slice(body);
}

fn zz(v: i32) -> u32 {
    ((v << 1) ^ (v >> 31)) as u32
}

#[derive(PartialEq, Eq, Hash, Clone)]
enum VKey {
    S(String),
    F(u64),
    I(i64),
    U(u64),
    B(bool),
}

fn vkey(v: &mvt::Value) -> VKey {
    match v {
        mvt::Value::Str(s) => VKey::S(s.clone()),
        mvt::Value::F64(f) => VKey::F(f.to_bits()),
        mvt::Value::I64(i) => VKey::I(*i),
        mvt::Value::U64(u) => VKey::U(*u),
        mvt::Value::Bool(b) => VKey::B(*b),
    }
}

fn encode_value(v: &VKey) -> Vec<u8> {
    let mut o = Vec::new();
    match v {
        VKey::S(s) => len_field(&mut o, 1, s.as_bytes()),
        VKey::F(bits) => {
            key(&mut o, 3, 1);
            o.extend_from_slice(&bits.to_le_bytes());
        }
        VKey::I(i) => {
            key(&mut o, 6, 0);
            put_varint(&mut o, ((i << 1) ^ (i >> 63)) as u64);
        }
        VKey::U(u) => {
            key(&mut o, 5, 0);
            put_varint(&mut o, *u);
        }
        VKey::B(b) => {
            key(&mut o, 7, 0);
            put_varint(&mut o, u64::from(*b));
        }
    }
    o
}

struct LayerOut {
    extent: u32,
    keys: Vec<String>,
    kidx: HashMap<String, u32>,
    values: Vec<VKey>,
    vidx: HashMap<VKey, u32>,
    features: Vec<Vec<u8>>,
}

impl LayerOut {
    fn new(extent: u32) -> Self {
        LayerOut {
            extent,
            keys: vec![],
            kidx: HashMap::new(),
            values: vec![],
            vidx: HashMap::new(),
            features: vec![],
        }
    }
    fn k(&mut self, name: &str) -> u32 {
        if let Some(&i) = self.kidx.get(name) {
            return i;
        }
        let i = self.keys.len() as u32;
        self.keys.push(name.to_owned());
        self.kidx.insert(name.to_owned(), i);
        i
    }
    fn v(&mut self, v: VKey) -> u32 {
        if let Some(&i) = self.vidx.get(&v) {
            return i;
        }
        let i = self.values.len() as u32;
        self.values.push(v.clone());
        self.vidx.insert(v, i);
        i
    }
    fn feature(&mut self, tags: &[(u32, u32)], ring: &[(i32, i32)]) {
        let mut f = Vec::new();
        let mut t = Vec::new();
        for &(k, v) in tags {
            put_varint(&mut t, u64::from(k));
            put_varint(&mut t, u64::from(v));
        }
        len_field(&mut f, 2, &t);
        key(&mut f, 3, 0);
        put_varint(&mut f, 3);
        let mut g = Vec::new();
        let (mut cx, mut cy) = (0i32, 0i32);
        put_varint(&mut g, 1 | (1 << 3));
        put_varint(&mut g, u64::from(zz(ring[0].0 - cx)));
        put_varint(&mut g, u64::from(zz(ring[0].1 - cy)));
        (cx, cy) = ring[0];
        put_varint(&mut g, 2 | ((ring.len() as u64 - 1) << 3));
        for &(x, y) in &ring[1..] {
            put_varint(&mut g, u64::from(zz(x - cx)));
            put_varint(&mut g, u64::from(zz(y - cy)));
            (cx, cy) = (x, y);
        }
        put_varint(&mut g, 7 | (1 << 3));
        len_field(&mut f, 4, &g);
        self.features.push(f);
    }
    fn encode(&self, out: &mut Vec<u8>) {
        let mut l = Vec::new();
        key(&mut l, 15, 0);
        put_varint(&mut l, 2);
        len_field(&mut l, 1, LAYER.as_bytes());
        for f in &self.features {
            len_field(&mut l, 2, f);
        }
        for k in &self.keys {
            len_field(&mut l, 3, k.as_bytes());
        }
        for v in &self.values {
            len_field(&mut l, 4, &encode_value(v));
        }
        key(&mut l, 5, 0);
        put_varint(&mut l, u64::from(self.extent));
        len_field(out, 3, &l);
    }
}

#[derive(Default, Clone, Copy)]
struct Counts {
    kept: u64,
    hints: u64,
    osm_dropped: u64,
    other_dropped: u64,
}

/// One tile's MVT in, the lite MVT out (empty vec = no building rows left).
fn repack_tile(raw: &[u8], c: &mut Counts) -> Vec<u8> {
    let layers = mvt::decode_tile(raw).expect("mvt");
    let mut out = Vec::new();
    for layer in layers.iter().filter(|l| l.name == LAYER) {
        let mut lo = LayerOut::new(layer.extent);
        for f in &layer.features {
            if f.geom_type != mvt::GEOM_POLYGON {
                c.other_dropped += 1;
                continue;
            }
            let Some(id) = layer.attr_str(f, "id") else {
                c.other_dropped += 1;
                continue;
            };
            let Some(ring) = f
                .rings
                .iter()
                .filter(|r| r.exterior() && r.points.len() >= 3)
                .max_by_key(|r| r.area2_abs())
            else {
                c.other_dropped += 1;
                continue;
            };
            if SKIP_IDS.contains(&id) {
                c.other_dropped += 1;
                continue;
            }
            let sources = layer.attr_str(f, "sources");
            let is_osm = match layer.attr_str(f, "@geometry_source") {
                Some(s) => s.eq_ignore_ascii_case("OpenStreetMap"),
                None => sources.is_some_and(geometry_is_osm),
            };
            if is_osm {
                let Some((rel, oid)) = sources.and_then(parse_sources) else {
                    c.osm_dropped += 1;
                    continue;
                };
                let h = layer.attr(f, "height").filter(|v| {
                    v.as_f64()
                        .is_some_and(|h| (HINT_MIN_HEIGHT_M..=HINT_MAX_HEIGHT_M).contains(&h))
                });
                let n = layer.attr(f, "num_floors").filter(|v| {
                    v.as_f64()
                        .filter(|x| {
                            x.is_finite() && (i32::MIN as f64..=i32::MAX as f64).contains(x)
                        })
                        .is_some_and(|x| (2..200).contains(&(x as i32)))
                });
                if h.is_none() && n.is_none() {
                    c.osm_dropped += 1;
                    continue;
                }
                let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
                for &(x, y) in &ring.points {
                    (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
                }
                let mut tags = vec![
                    (
                        lo.k("@geometry_source"),
                        lo.v(VKey::S("OpenStreetMap".into())),
                    ),
                    (lo.k("osm"), lo.v(VKey::U(oid << 1 | u64::from(rel)))),
                ];
                if let Some(v) = h {
                    tags.push((lo.k("height"), lo.v(vkey(v))));
                }
                if let Some(v) = n {
                    tags.push((lo.k("num_floors"), lo.v(vkey(v))));
                }
                lo.feature(&tags, &[(x0, y0), (x1, y0), (x1, y1), (x0, y1)]);
                c.hints += 1;
            } else {
                let mut tags = vec![(lo.k("id"), lo.v(VKey::S(id.to_owned())))];
                for &name in KEEP {
                    if let Some(v) = layer.attr(f, name) {
                        tags.push((lo.k(name), lo.v(vkey(v))));
                    }
                }
                lo.feature(&tags, &ring.points);
                c.kept += 1;
            }
        }
        if !lo.features.is_empty() {
            lo.encode(&mut out);
        }
    }
    out
}

// ─── World mask: far sea / Antarctica ────────────────────────────────────

/// `mask.bin`: u32 width, u32 height, then one byte per 8192-block cell, 1 = droppable
/// (far sea or Antarctica, and so is every neighbour). One World projection, scale 1.
struct Mask {
    w: i64,
    h: i64,
    cells: Vec<u8>,
}

const X0: f64 = -12255232.0;
const Z0: f64 = -7372800.0;
const CELL: f64 = 8192.0;

impl Mask {
    fn load(path: &str) -> Mask {
        let b = std::fs::read(path).expect("mask");
        let w = u32::from_le_bytes(b[0..4].try_into().unwrap()) as i64;
        let h = u32::from_le_bytes(b[4..8].try_into().unwrap()) as i64;
        assert_eq!(b.len() as i64, 8 + w * h);
        Mask {
            w,
            h,
            cells: b[8..].to_vec(),
        }
    }
    /// Whether every cell the tile touches is droppable.
    fn drops(&self, x: u32, y: u32) -> bool {
        let rk = 6371000.0 * 54.633f64.to_radians().cos();
        let m0 = (std::f64::consts::FRAC_PI_4 + 54.633f64.to_radians() / 2.0)
            .tan()
            .ln();
        let n = f64::from(1u32 << Z);
        let bx = |tx: f64| rk * ((tx / n * 360.0 - 180.0) - 9.933).to_radians();
        let bz = |ty: f64| -rk * (std::f64::consts::PI * (1.0 - 2.0 * ty / n) - m0);
        let (xa, xb) = (bx(f64::from(x)), bx(f64::from(x) + 1.0));
        let (za, zb) = (bz(f64::from(y)), bz(f64::from(y) + 1.0));
        let i0 = ((xa - X0) / CELL).floor() as i64;
        let i1 = ((xb - X0) / CELL).floor() as i64;
        let j0 = ((za - Z0) / CELL).floor() as i64;
        let j1 = ((zb - Z0) / CELL).floor() as i64;
        for j in j0..=j1 {
            for i in i0..=i1 {
                if i < 0
                    || j < 0
                    || i >= self.w
                    || j >= self.h
                    || self.cells[(j * self.w + i) as usize] == 0
                {
                    return false;
                }
            }
        }
        true
    }
}

// ─── Main ────────────────────────────────────────────────────────────────

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (inp, outp) = (&args[1], &args[2]);
    let opt = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .map(|i| args[i + 1].clone())
    };
    let mask = opt("--mask").map(|p| Mask::load(&p));
    let level: i32 = opt("--level").map_or(19, |v| v.parse().unwrap());
    let limit: usize = opt("--limit").map_or(usize::MAX, |v| v.parse().unwrap());
    let progress = opt("--progress");

    for &(x, y) in &[(0u32, 0u32), (8848, 5524), (16383, 16383), (12345, 777)] {
        assert_eq!(id_to_xy(Z, zxy_to_id(Z, x, y)), (x, y));
    }

    let f = File::open(inp).expect("open input");
    let h = read_at(&f, 0, 127);
    assert_eq!(&h[0..7], b"PMTiles");
    assert_eq!(
        (h[97], h[98], h[99]),
        (2, 2, 1),
        "expected gzip directories, gzip MVT tiles"
    );
    let (root_off, root_len, leaf_off, data_off) = (
        u64_at(&h, 8),
        u64_at(&h, 16),
        u64_at(&h, 40),
        u64_at(&h, 56),
    );

    // Every z14 entry, in tile id order.
    let (zlo, zhi) = (((1u64 << 28) - 1) / 3, ((1u64 << 30) - 1) / 3);
    let mut entries: Vec<Entry> = Vec::new();
    let root = decode_dir(&gunzip(&read_at(&f, root_off, root_len as usize)));
    fn walk(f: &File, leaf_off: u64, dir: &[Entry], lo: u64, hi: u64, out: &mut Vec<Entry>) {
        for (i, e) in dir.iter().enumerate() {
            let next = dir.get(i + 1).map_or(u64::MAX, |n| n.tile_id);
            if next <= lo || e.tile_id >= hi {
                continue;
            }
            if e.run_length == 0 {
                let leaf = decode_dir(&gunzip(&read_at(f, leaf_off + e.offset, e.length as usize)));
                walk(f, leaf_off, &leaf, lo, hi, out);
            } else if e.tile_id >= lo && e.tile_id < hi {
                out.push(*e);
            }
        }
    }
    walk(&f, leaf_off, &root, zlo, zhi, &mut entries);
    // --bbox minlon,minlat,maxlon,maxlat (repeatable): only tiles touching one of them (tests).
    let boxes: Vec<(u32, u32, u32, u32)> = args
        .iter()
        .enumerate()
        .filter(|(_, a)| *a == "--bbox")
        .map(|(i, _)| {
            let v: Vec<f64> = args[i + 1].split(',').map(|x| x.parse().unwrap()).collect();
            let t = |lon: f64, lat: f64| {
                let n = f64::from(1u32 << Z);
                let y = (1.0
                    - (lat.to_radians().tan() + 1.0 / lat.to_radians().cos()).ln()
                        / std::f64::consts::PI)
                    / 2.0
                    * n;
                (((lon + 180.0) / 360.0 * n) as u32, y as u32)
            };
            let (x0, y0) = t(v[0], v[3]);
            let (x1, y1) = t(v[2], v[1]);
            (x0, y0, x1, y1)
        })
        .collect();
    if !boxes.is_empty() {
        entries.retain(|e| {
            let (x, y) = id_to_xy(Z, e.tile_id);
            e.run_length == 1
                && boxes
                    .iter()
                    .any(|b| x >= b.0 && x <= b.2 && y >= b.1 && y <= b.3)
        });
    }
    entries.truncate(limit);
    let src_bytes: u64 = entries.iter().map(|e| u64::from(e.length)).sum();
    eprintln!(
        "z14 entries {} ({:.1} GB of tiles)",
        entries.len(),
        src_bytes as f64 / 1e9
    );

    let mut out = File::create(outp).expect("create output");
    const DATA_OFF: u64 = 16384;
    out.set_len(DATA_OFF).unwrap();
    out.seek(SeekFrom::Start(DATA_OFF)).unwrap();
    let mut w = std::io::BufWriter::with_capacity(8 << 20, out);

    let mut dedup: HashMap<[u8; 32], (u64, u32)> = HashMap::new();
    let mut out_entries: Vec<Entry> = Vec::new();
    let mut data_len = 0u64;
    let mut totals = Counts::default();
    let (mut dropped_mask, mut n_contents) = (0u64, 0u64);
    let started = std::time::Instant::now();
    let mut done_src = 0u64;
    let (mut bbox_x0, mut bbox_y0, mut bbox_x1, mut bbox_y1) = (u32::MAX, u32::MAX, 0u32, 0u32);

    for (ci, chunk) in entries.chunks(4096).enumerate() {
        #[allow(clippy::type_complexity)]
        let results: Vec<(Entry, Option<(Vec<u8>, Counts)>)> = chunk
            .par_iter()
            .map(|e| {
                let (x, y) = id_to_xy(Z, e.tile_id);
                if mask.as_ref().is_some_and(|m| m.drops(x, y)) {
                    return (*e, None);
                }
                let raw = gunzip(&read_at(&f, data_off + e.offset, e.length as usize));
                let mut c = Counts::default();
                let lite = repack_tile(&raw, &mut c);
                let z = zstd::bulk::compress(&lite, level).expect("zstd");
                (*e, Some((z, c)))
            })
            .collect();
        for (e, r) in results {
            done_src += u64::from(e.length);
            let Some((z, c)) = r else {
                dropped_mask += u64::from(e.run_length);
                continue;
            };
            totals.kept += c.kept;
            totals.hints += c.hints;
            totals.osm_dropped += c.osm_dropped;
            totals.other_dropped += c.other_dropped;
            let (x, y) = id_to_xy(Z, e.tile_id);
            (bbox_x0, bbox_y0, bbox_x1, bbox_y1) = (
                bbox_x0.min(x),
                bbox_y0.min(y),
                bbox_x1.max(x),
                bbox_y1.max(y),
            );
            let hash: [u8; 32] = {
                use sha2::Digest;
                sha2::Sha256::digest(&z).into()
            };
            let (off, len) = *dedup.entry(hash).or_insert_with(|| {
                let at = data_len;
                w.write_all(&z).unwrap();
                data_len += z.len() as u64;
                n_contents += 1;
                (at, z.len() as u32)
            });
            // A run of identical tiles with consecutive ids is one entry.
            if let Some(last) = out_entries.last_mut() {
                if last.offset == off
                    && last.length == len
                    && last.tile_id + u64::from(last.run_length) == e.tile_id
                {
                    last.run_length += e.run_length;
                    continue;
                }
            }
            out_entries.push(Entry {
                tile_id: e.tile_id,
                run_length: e.run_length,
                length: len,
                offset: off,
            });
        }
        if ci % 64 == 0 {
            let secs = started.elapsed().as_secs_f64();
            let line = format!(
                "{{\"t\":{:.0},\"src_gb\":{:.2},\"of_gb\":{:.2},\"out_gb\":{:.3},\"kept\":{},\"hints\":{},\"osm_dropped\":{},\"mask_dropped\":{}}}",
                secs,
                done_src as f64 / 1e9,
                src_bytes as f64 / 1e9,
                data_len as f64 / 1e9,
                totals.kept,
                totals.hints,
                totals.osm_dropped,
                dropped_mask
            );
            eprintln!("{line}");
            if let Some(p) = &progress {
                let _ = std::fs::write(p, line + "\n");
            }
        }
    }
    w.flush().unwrap();
    let mut out = w.into_inner().map_err(|e| e.to_string()).unwrap();

    // Directories: leaves of `per` entries until the gzip root fits in the first 16 KiB.
    let mut per = 4096usize;
    let (root_bytes, leaves) = loop {
        let mut leaves = Vec::new();
        let mut root_entries = Vec::new();
        for c in out_entries.chunks(per) {
            let z = gzip(&encode_dir(c));
            root_entries.push(Entry {
                tile_id: c[0].tile_id,
                run_length: 0,
                length: z.len() as u32,
                offset: leaves.len() as u64,
            });
            leaves.extend_from_slice(&z);
        }
        let r = gzip(&encode_dir(&root_entries));
        if r.len() as u64 <= DATA_OFF - 127 {
            break (r, leaves);
        }
        per *= 2;
    };
    let meta = gzip(
        format!(
            "{{\"name\":\"Overture buildings, Arnis lite\",\"type\":\"overlay\",\"description\":\"z14 only; building layer; non-OSM footprints with id and the attributes Arnis reads; OSM-sourced rows as osm ref + height/num_floors + ring bbox. Repacked from {} by overture_repack\",\"vector_layers\":[{{\"id\":\"building\",\"minzoom\":14,\"maxzoom\":14,\"fields\":{{}}}}]}}",
            inp.rsplit('/').nth(1).unwrap_or("?")
        )
        .as_bytes(),
    );
    let leaf_off_out = DATA_OFF + data_len;
    out.seek(SeekFrom::Start(leaf_off_out)).unwrap();
    out.write_all(&leaves).unwrap();
    let meta_off = leaf_off_out + leaves.len() as u64;
    out.write_all(&meta).unwrap();

    let n = f64::from(1u32 << Z);
    let lon = |x: u32| f64::from(x) / n * 360.0 - 180.0;
    let lat = |y: u32| {
        let t = std::f64::consts::PI * (1.0 - 2.0 * f64::from(y) / n);
        t.sinh().atan().to_degrees()
    };
    let e7 = |v: f64| ((v * 1e7).round() as i32).to_le_bytes();
    let addressed: u64 = out_entries.iter().map(|e| u64::from(e.run_length)).sum();
    let mut hd = Vec::with_capacity(127);
    hd.extend_from_slice(b"PMTiles");
    hd.push(3);
    for v in [
        127,
        root_bytes.len() as u64,
        meta_off,
        meta.len() as u64,
        leaf_off_out,
        leaves.len() as u64,
        DATA_OFF,
        data_len,
        addressed,
        out_entries.len() as u64,
        n_contents,
    ] {
        hd.extend_from_slice(&v.to_le_bytes());
    }
    hd.extend_from_slice(&[1, 2, 4, 1, Z, Z]);
    hd.extend_from_slice(&e7(lon(bbox_x0)));
    hd.extend_from_slice(&e7(lat(bbox_y1 + 1)));
    hd.extend_from_slice(&e7(lon(bbox_x1 + 1)));
    hd.extend_from_slice(&e7(lat(bbox_y0)));
    hd.push(Z);
    hd.extend_from_slice(&e7(9.933));
    hd.extend_from_slice(&e7(54.633));
    assert_eq!(hd.len(), 127);
    out.seek(SeekFrom::Start(0)).unwrap();
    out.write_all(&hd).unwrap();
    out.write_all(&root_bytes).unwrap();
    out.sync_all().unwrap();
    let total = meta_off + meta.len() as u64;
    let summary = format!(
        "{{\"done\":true,\"secs\":{:.0},\"z14_src_tiles\":{},\"src_tile_gb\":{:.2},\"out_bytes\":{},\"tiles_out\":{},\"entries\":{},\"contents\":{},\"mask_dropped\":{},\"kept\":{},\"hints\":{},\"osm_dropped\":{},\"other_dropped\":{},\"leaf_entries\":{},\"level\":{}}}",
        started.elapsed().as_secs_f64(),
        entries.len(),
        src_bytes as f64 / 1e9,
        total,
        addressed,
        out_entries.len(),
        n_contents,
        dropped_mask,
        totals.kept,
        totals.hints,
        totals.osm_dropped,
        totals.other_dropped,
        per,
        level
    );
    println!("{summary}");
    if let Some(p) = &progress {
        let _ = std::fs::write(p, summary + "\n");
    }
}
