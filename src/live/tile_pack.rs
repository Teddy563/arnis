//! A generated region as the Arnis Live plugin reads it, one file per region.
//!
//! Big endian: "ALVT", u16 format, i32 data version, i32 rx, i32 rz; i32 length and a gzip
//! structure NBT holding one block per palette entry at (index, 0, 0), so the server upgrades
//! old block names itself; u16 count and the biome names (u16 length, UTF-8); 1024 (u32
//! offset, u32 length) for the chunks in z*32+x order; then per chunk a zlib stream:
//! u8 sections, each i8 y, u16 runs, (u16 length, u16 palette id) over 4096 blocks in y,z,x
//! order, 64 u16 biome ids; u32 length and, when it is not 0, i32 base height and a gzip
//! structure NBT with the chunk's block entities and entities, placed at the chunk's corner
//! at that height.

use super::region::{self, Slot};
use fastnbt::Value;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::Path;

pub const MAGIC: &[u8; 4] = b"ALVT";
pub const FORMAT: u16 = 1;

type Compound = HashMap<String, Value>;

fn compound(v: Option<&Value>) -> Option<&Compound> {
    match v {
        Some(Value::Compound(c)) => Some(c),
        _ => None,
    }
}

fn list(v: Option<&Value>) -> &[Value] {
    match v {
        Some(Value::List(l)) => l,
        _ => &[],
    }
}

fn int(v: Option<&Value>) -> Option<i64> {
    match v? {
        Value::Byte(n) => Some((*n).into()),
        Value::Short(n) => Some((*n).into()),
        Value::Int(n) => Some((*n).into()),
        Value::Long(n) => Some(*n),
        _ => None,
    }
}

fn ints(v: [i32; 3]) -> Value {
    Value::List(v.into_iter().map(Value::Int).collect())
}

fn gzip(data: &[u8]) -> Result<Vec<u8>, String> {
    let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    e.write_all(data).map_err(|e| e.to_string())?;
    e.finish().map_err(|e| e.to_string())
}

fn structure(
    data_version: i32,
    size: [i32; 3],
    palette: Vec<Value>,
    blocks: Vec<Value>,
    entities: Vec<Value>,
) -> Result<Vec<u8>, String> {
    let root = Value::Compound(HashMap::from([
        ("DataVersion".to_string(), Value::Int(data_version)),
        ("size".to_string(), ints(size)),
        ("palette".to_string(), Value::List(palette)),
        ("blocks".to_string(), Value::List(blocks)),
        ("entities".to_string(), Value::List(entities)),
    ]));
    gzip(&fastnbt::to_bytes(&root).map_err(|e| e.to_string())?)
}

fn entry(pos: [i32; 3], state: usize, nbt: Option<Value>) -> Value {
    let mut c = HashMap::from([
        ("pos".to_string(), ints(pos)),
        ("state".to_string(), Value::Int(state as i32)),
    ]);
    if let Some(nbt) = nbt {
        c.insert("nbt".to_string(), nbt);
    }
    Value::Compound(c)
}

/// The packed indices of a paletted container, `min_bits` wide at least, none crossing a long.
fn unpack(data: Option<&Value>, palette: usize, count: usize, min_bits: u32) -> Vec<usize> {
    let Some(Value::LongArray(longs)) = data else {
        return vec![0; count];
    };
    let bits = (usize::BITS - palette.saturating_sub(1).leading_zeros()).max(min_bits);
    let per = (64 / bits) as usize;
    (0..count)
        .map(|i| {
            let long = longs.get(i / per).copied().unwrap_or(0) as u64;
            ((long >> ((i % per) as u32 * bits)) & ((1 << bits) - 1)) as usize
        })
        .collect()
}

#[derive(Default)]
struct Names {
    states: Vec<Value>,
    state_ids: HashMap<Vec<u8>, u16>,
    biomes: Vec<String>,
}

impl Names {
    fn state(&mut self, v: &Value) -> Result<u16, String> {
        // Properties sorted, so equal states get one id.
        let c = compound(Some(v)).ok_or("a palette entry is not a compound")?;
        let mut key = match c.get("Name") {
            Some(Value::String(s)) => s.clone(),
            _ => return Err("a palette entry has no name".to_string()),
        };
        if let Some(p) = compound(c.get("Properties")) {
            let mut p: Vec<String> = p.iter().map(|(k, v)| format!("{k}={v:?}")).collect();
            p.sort();
            key.push_str(&p.join(","));
        }
        if let Some(&id) = self.state_ids.get(key.as_bytes()) {
            return Ok(id);
        }
        let id = u16::try_from(self.states.len()).map_err(|_| "too many block states")?;
        self.states.push(v.clone());
        self.state_ids.insert(key.into_bytes(), id);
        Ok(id)
    }

    fn biome(&mut self, name: &str) -> u16 {
        if let Some(i) = self.biomes.iter().position(|b| b == name) {
            return i as u16;
        }
        self.biomes.push(name.to_string());
        (self.biomes.len() - 1) as u16
    }
}

/// One chunk's record, uncompressed, and its DataVersion.
fn chunk(nbt: &[u8], cx: i32, cz: i32, names: &mut Names) -> Result<(Vec<u8>, i32), String> {
    let root: Value = fastnbt::from_bytes(nbt).map_err(|e| e.to_string())?;
    let root = compound(Some(&root)).ok_or("a chunk is not a compound")?;
    let version = int(root.get("DataVersion")).ok_or("a chunk has no DataVersion")? as i32;
    let mut sections: Vec<(i8, Vec<u16>, Vec<u16>)> = Vec::new();
    for s in list(root.get("sections")) {
        let Some(s) = compound(Some(s)) else { continue };
        let Some(y) = int(s.get("Y")) else { continue };
        let states = compound(s.get("block_states"));
        let palette = list(states.and_then(|c| c.get("palette")));
        let ids = palette
            .iter()
            .map(|v| names.state(v))
            .collect::<Result<Vec<_>, _>>()?;
        let blocks: Vec<u16> = unpack(states.and_then(|c| c.get("data")), ids.len(), 4096, 4)
            .into_iter()
            .map(|i| ids.get(i).copied().unwrap_or(0))
            .collect();
        let biomes = compound(s.get("biomes"));
        let bids: Vec<u16> = list(biomes.and_then(|c| c.get("palette")))
            .iter()
            .map(|v| match v {
                Value::String(name) => names.biome(name),
                _ => names.biome("minecraft:plains"),
            })
            .collect();
        let biomes: Vec<u16> = if bids.is_empty() {
            vec![names.biome("minecraft:plains"); 64]
        } else {
            unpack(biomes.and_then(|c| c.get("data")), bids.len(), 64, 1)
                .into_iter()
                .map(|i| bids.get(i).copied().unwrap_or(bids[0]))
                .collect()
        };
        let plain = names.biome("minecraft:plains");
        if blocks.iter().all(|&b| b == 0) && biomes.iter().all(|&b| b == plain) {
            continue;
        }
        sections.push((y as i8, blocks, biomes));
    }

    let mut out = vec![sections.len() as u8];
    for (y, blocks, biomes) in &sections {
        out.push(*y as u8);
        let mut runs: Vec<(u16, u16)> = Vec::new();
        for &b in blocks {
            match runs.last_mut() {
                Some((n, id)) if *id == b => *n += 1,
                _ => runs.push((1, b)),
            }
        }
        out.extend((runs.len() as u16).to_be_bytes());
        for (n, id) in runs {
            out.extend(n.to_be_bytes());
            out.extend(id.to_be_bytes());
        }
        for b in biomes {
            out.extend(b.to_be_bytes());
        }
    }

    // What carries data goes the server's structure way, which reads and upgrades it.
    let state_at = |x: i32, y: i32, z: i32| -> u16 {
        sections
            .iter()
            .find(|s| i32::from(s.0) == y >> 4)
            .map_or(0, |s| {
                s.1[(((y & 15) << 8) | ((z & 15) << 4) | (x & 15)) as usize]
            })
    };
    let (bx, bz) = (cx * 16, cz * 16);
    let mut palette: Vec<Value> = Vec::new();
    let mut used: Vec<u16> = Vec::new();
    let mut blocks = Vec::new();
    for be in list(root.get("block_entities")) {
        let Some(c) = compound(Some(be)) else {
            continue;
        };
        let (Some(x), Some(y), Some(z)) = (int(c.get("x")), int(c.get("y")), int(c.get("z")))
        else {
            continue;
        };
        let (x, y, z) = (x as i32, y as i32, z as i32);
        let id = state_at(x, y, z);
        if id == 0 || x >> 4 != cx || z >> 4 != cz {
            continue;
        }
        let at = used.iter().position(|&u| u == id).unwrap_or_else(|| {
            used.push(id);
            palette.push(names.states[id as usize].clone());
            used.len() - 1
        });
        blocks.push(([x - bx, y, z - bz], at, be.clone()));
    }
    let mut entities = Vec::new();
    for e in list(root.get("entities")) {
        let Some(c) = compound(Some(e)) else { continue };
        let pos: Vec<f64> = list(c.get("Pos"))
            .iter()
            .filter_map(|v| match v {
                Value::Double(d) => Some(*d),
                _ => None,
            })
            .collect();
        let [x, y, z] = pos[..] else { continue };
        let rel = [x - f64::from(bx), y, z - f64::from(bz)];
        entities.push((rel, e.clone()));
    }
    if blocks.is_empty() && entities.is_empty() {
        out.extend(0u32.to_be_bytes());
        return Ok((out, version));
    }
    let heights = blocks.iter().map(|b| b.0[1]);
    let base = heights
        .chain(entities.iter().map(|e| e.0[1].floor() as i32))
        .min()
        .unwrap_or(0);
    let top = blocks
        .iter()
        .map(|b| b.0[1])
        .chain(entities.iter().map(|e| e.0[1].floor() as i32))
        .max()
        .unwrap_or(0);
    let blocks = blocks
        .into_iter()
        .map(|([x, y, z], at, nbt)| entry([x, y - base, z], at, Some(nbt)))
        .collect();
    let entities = entities
        .into_iter()
        .map(|(mut rel, nbt)| {
            rel[1] -= f64::from(base);
            Value::Compound(HashMap::from([
                (
                    "pos".to_string(),
                    Value::List(rel.into_iter().map(Value::Double).collect()),
                ),
                ("blockPos".to_string(), ints(rel.map(|v| v.floor() as i32))),
                ("nbt".to_string(), nbt),
            ]))
        })
        .collect();
    let s = structure(version, [16, top - base + 1, 16], palette, blocks, entities)?;
    out.extend((s.len() as u32).to_be_bytes());
    out.extend(base.to_be_bytes());
    out.extend(s);
    Ok((out, version))
}

/// Writes the chunks of the region file `mca` as a tile at `dst`, which appears complete.
pub fn write(mca: &Path, rx: i32, rz: i32, dst: &Path) -> Result<(), String> {
    let slots = region::read_slots(mca).map_err(|e| format!("{}: {e}", mca.display()))?;
    let mut names = Names::default();
    names.state(&Value::Compound(HashMap::from([(
        "Name".to_string(),
        Value::String("minecraft:air".to_string()),
    )])))?;
    let mut version = 0;
    let mut records: Vec<Vec<u8>> = Vec::with_capacity(slots.len());
    for (i, slot) in slots.iter().enumerate() {
        let Slot::Inline {
            version: kind,
            data,
        } = slot
        else {
            // A tile holds all of its region, or it is not used.
            return Err(format!("chunk {i} of region {rx},{rz} is missing"));
        };
        if *kind != 2 {
            return Err(format!("unknown chunk compression {kind}"));
        }
        let mut nbt = Vec::new();
        flate2::read::ZlibDecoder::new(data.as_slice())
            .read_to_end(&mut nbt)
            .map_err(|e| e.to_string())?;
        let (cx, cz) = (rx * 32 + (i % 32) as i32, rz * 32 + (i / 32) as i32);
        let (record, v) = chunk(&nbt, cx, cz, &mut names)?;
        version = v;
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
        z.write_all(&record).map_err(|e| e.to_string())?;
        records.push(z.finish().map_err(|e| e.to_string())?);
    }

    let entries = (0..names.states.len())
        .map(|i| entry([i as i32, 0, 0], i, None))
        .collect();
    let pal = structure(
        version,
        [names.states.len() as i32, 1, 1],
        names.states.clone(),
        entries,
        Vec::new(),
    )?;
    let mut out = MAGIC.to_vec();
    out.extend(FORMAT.to_be_bytes());
    for n in [version, rx, rz, pal.len() as i32] {
        out.extend(n.to_be_bytes());
    }
    out.extend(pal);
    out.extend((names.biomes.len() as u16).to_be_bytes());
    for b in &names.biomes {
        out.extend((b.len() as u16).to_be_bytes());
        out.extend(b.as_bytes());
    }
    let mut offset = out.len() + records.len() * 8;
    for r in &records {
        out.extend((offset as u32).to_be_bytes());
        out.extend((r.len() as u32).to_be_bytes());
        offset += r.len();
    }
    for r in records {
        out.extend(r);
    }
    let tmp = dst.with_extension("tmp");
    std::fs::write(&tmp, out).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, dst).map_err(|e| format!("{}: {e}", dst.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packed_indices_do_not_cross_longs() {
        // 17 entries need 5 bits, 12 to a long.
        let longs = fastnbt::LongArray::new(vec![1 | (2 << 5), 3]);
        let got = unpack(Some(&Value::LongArray(longs)), 17, 14, 4);
        assert_eq!(&got[..3], [1, 2, 0]);
        assert_eq!(got[12], 3);
    }

    #[test]
    fn a_region_keeps_its_blocks_and_its_chest() {
        let nbt = fastnbt::nbt!({
            "DataVersion": 3955,
            "sections": [{
                "Y": 0_i8,
                "block_states": {
                    "palette": [{"Name": "minecraft:stone"}, {"Name": "minecraft:chest", "Properties": {"facing": "east"}}],
                    // Block 1 (x = 1) is the chest, all others stone.
                    "data": fastnbt::LongArray::new({
                        let mut longs = vec![0_i64; 256];
                        longs[0] = 1 << 4;
                        longs
                    }),
                },
                "biomes": {"palette": ["minecraft:plains"]},
            }],
            "block_entities": [{"id": "minecraft:chest", "x": 1, "y": 0, "z": 0}],
        });
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
        z.write_all(&fastnbt::to_bytes(&nbt).unwrap()).unwrap();
        let data = z.finish().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let (mca, tile) = (dir.path().join("r.0.0.mca"), dir.path().join("r.0.0.alt"));
        // Every chunk the same; only chunk 0 holds the chest's own position.
        region::write_slots(&mca, &vec![Slot::Inline { version: 2, data }; 1024]).unwrap();
        write(&mca, 0, 0, &tile).unwrap();

        let bytes = std::fs::read(&tile).unwrap();
        let int = |at: usize| u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
        assert_eq!((&bytes[..4], bytes[5], int(6)), (&MAGIC[..], 1, 3955));
        let mut at = 22 + int(18);
        let biomes = u16::from_be_bytes([bytes[at], bytes[at + 1]]);
        at += 2;
        for _ in 0..biomes {
            at += 2 + usize::from(u16::from_be_bytes([bytes[at], bytes[at + 1]]));
        }
        let mut record = Vec::new();
        flate2::read::ZlibDecoder::new(&bytes[int(at)..int(at) + int(at + 4)])
            .read_to_end(&mut record)
            .unwrap();
        // One section at height 0 in three runs: stone, chest, stone.
        assert_eq!(&record[..4], [1, 0, 0, 3]);
        assert_eq!(&record[4..16], [0, 1, 0, 1, 0, 1, 0, 2, 0x0f, 0xfe, 0, 1]);
        // The chest's data follows the 64 biomes.
        let len_at = 16 + 128;
        assert!(u32::from_be_bytes(record[len_at..len_at + 4].try_into().unwrap()) > 0);
    }

    #[test]
    fn a_tile_with_a_missing_chunk_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let mca = dir.path().join("r.0.0.mca");
        region::write_slots(&mca, &vec![Slot::Empty; 1024]).unwrap();
        assert!(write(&mca, 0, 0, &dir.path().join("t")).is_err());
    }
}
