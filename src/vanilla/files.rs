//! Minecraft's own structure files (`--structure-data`): a folder made earlier, or unpacked from a
//! jar the user already has into a cache outside the repo. Nothing is downloaded and nothing of
//! Mojang's ever goes into the repo or a world as a file.

use std::io::{Cursor, Read, Seek};
use std::path::{Path, PathBuf};

/// What the structures read from a jar.
const WANT: [&str; 7] = [
    "data/minecraft/structure/",
    "data/minecraft/worldgen/template_pool/",
    "data/minecraft/worldgen/processor_list/",
    "data/minecraft/worldgen/structure/",
    "data/minecraft/worldgen/structure_set/",
    "data/minecraft/tags/worldgen/biome/",
    "data/minecraft/tags/block/",
];

fn has_files(dir: &Path) -> bool {
    dir.join("data/minecraft/structure").is_dir()
}

/// "26.3" before "26.1" before "1.21.4"; snapshots and mod loaders' folders last.
fn version_key(name: &str) -> Vec<u32> {
    name.split('.').map(|p| p.parse().unwrap_or(0)).collect()
}

fn newest(mut v: Vec<(String, PathBuf)>) -> Vec<PathBuf> {
    v.sort_by(|a, b| {
        version_key(&b.0)
            .cmp(&version_key(&a.0))
            .then_with(|| a.0.cmp(&b.0))
    });
    v.into_iter().map(|(_, p)| p).collect()
}

fn subdirs(dir: &Path) -> impl Iterator<Item = (String, PathBuf)> {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| Some((e.file_name().into_string().ok()?, e.path())))
}

/// `versions/<v>/<name>.jar` under a Minecraft folder, newest version first.
fn jars_in(minecraft: &Path, name: Option<&str>) -> Vec<PathBuf> {
    newest(
        subdirs(&minecraft.join("versions"))
            .map(|(v, d)| {
                let jar = d.join(format!("{}.jar", name.unwrap_or(&v)));
                (v, jar)
            })
            .filter(|(_, j)| j.is_file())
            .collect(),
    )
}

/// The user's installation and the server Live mode fetched.
fn known_jars() -> Vec<PathBuf> {
    let minecraft = if cfg!(target_os = "windows") {
        dirs::data_dir().map(|d| d.join(".minecraft"))
    } else if cfg!(target_os = "macos") {
        dirs::data_dir().map(|d| d.join("minecraft"))
    } else {
        dirs::home_dir().map(|d| d.join(".minecraft"))
    };
    let live = std::env::var_os("ARNIS_LIVE_SERVER_DIR")
        .map(PathBuf::from)
        .or_else(|| dirs::data_local_dir().map(|d| d.join("arnis").join("live-server")));
    let mut jars = minecraft.map_or_else(Vec::new, |m| jars_in(&m, None));
    jars.extend(live.map_or_else(Vec::new, |l| jars_in(&l, Some("server"))));
    jars
}

fn cache() -> PathBuf {
    crate::elevation::cache::user_cache_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("arnis")
        .join("structure-data")
}

/// Copies the wanted entries of `jar` under `out`; returns how many templates there were.
fn unpack<R: Read + Seek>(jar: R, out: &Path) -> Result<usize, String> {
    let mut zip = zip::ZipArchive::new(jar).map_err(|e| e.to_string())?;
    // The server jar is a jar in a jar.
    let inner = zip
        .file_names()
        .filter_map(Result::ok)
        .find(|n| n.starts_with("META-INF/versions/") && n.ends_with(".jar"))
        .map(|n| n.into_owned());
    if let Some(name) = inner {
        let mut bytes = Vec::new();
        zip.by_name(&name)
            .map_err(|e| e.to_string())?
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        return unpack(Cursor::new(bytes), out);
    }
    let mut templates = 0;
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(|e| e.to_string())?;
        // `enclosed_name` refuses paths that leave the folder.
        let Some(path) = f.enclosed_name() else {
            continue;
        };
        if f.is_dir() || !WANT.iter().any(|w| path.starts_with(w)) {
            continue;
        }
        templates += usize::from(path.starts_with(WANT[0]));
        let to = out.join(&path);
        std::fs::create_dir_all(to.parent().unwrap_or(out)).map_err(|e| e.to_string())?;
        let mut file = std::fs::File::create(&to).map_err(|e| format!("{}: {e}", to.display()))?;
        std::io::copy(&mut f, &mut file).map_err(|e| format!("{}: {e}", to.display()))?;
    }
    Ok(templates)
}

/// The cache folder of `jar`, unpacked on first use. Jars without templates give an error.
fn from_jar(jar: &Path, cache: &Path) -> Result<PathBuf, String> {
    // The folder a jar stands in names its version (`versions/26.3/26.3.jar` or `server.jar`).
    let version = jar
        .parent()
        .and_then(Path::file_name)
        .and_then(|n| n.to_str())
        .unwrap_or("jar");
    let size = std::fs::metadata(jar).map_err(|e| e.to_string())?.len();
    let dir = cache.join(format!("{version}-{size}"));
    if has_files(&dir) {
        if dir.join("data/minecraft/tags/block").is_dir() {
            return Ok(dir);
        }
        // Unpacked before block tags were read: once more.
        let _ = std::fs::remove_dir_all(&dir);
    }
    let part = cache.join(format!(".{version}-{size}.{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&part);
    let file = std::fs::File::open(jar).map_err(|e| format!("{}: {e}", jar.display()))?;
    let found = unpack(std::io::BufReader::new(file), &part);
    let done = match found {
        Ok(0) => Err(format!("{}: no structure files in it", jar.display())),
        Ok(_) => std::fs::rename(&part, &dir).or_else(|e| {
            // Another run was faster.
            has_files(&dir).then_some(()).ok_or_else(|| e.to_string())
        }),
        Err(e) => Err(format!("{}: {e}", jar.display())),
    };
    let _ = std::fs::remove_dir_all(&part);
    done.map(|()| dir)
}

fn first_jar(jars: &[PathBuf], cache: &Path) -> Option<PathBuf> {
    jars.iter().find_map(|j| {
        from_jar(j, cache)
            .map_err(|e| eprintln!("structures: {e}"))
            .ok()
    })
}

/// `--structure-data`: `auto`, a folder of files, a Minecraft folder, or a jar.
pub fn resolve(given: &Path) -> Option<PathBuf> {
    resolve_in(given, &cache(), known_jars)
}

fn resolve_in(given: &Path, cache: &Path, known: impl Fn() -> Vec<PathBuf>) -> Option<PathBuf> {
    if given == Path::new("auto") {
        // The installed games first (an unpacked one costs nothing), then what was kept.
        return first_jar(&known(), cache).or_else(|| {
            let kept = subdirs(cache)
                .filter(|(n, d)| !n.starts_with('.') && has_files(d))
                .map(|(n, d)| (n.rsplit_once('-').map_or(n.clone(), |v| v.0.into()), d));
            newest(kept.collect()).into_iter().next()
        });
    }
    if has_files(given) {
        return Some(given.to_path_buf());
    }
    if given.is_file() {
        return first_jar(&[given.to_path_buf()], cache);
    }
    first_jar(&jars_in(given, None), cache)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn zip_of(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, data) in files {
            z.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(data).unwrap();
        }
        z.finish().unwrap().into_inner()
    }

    #[test]
    fn jar_in_a_jar_is_unpacked_once() {
        let t = tempfile::tempdir().unwrap();
        let inner = zip_of(&[
            ("data/minecraft/structure/shipwreck/a.nbt", b"a"),
            ("data/minecraft/recipe/x.json", b"{}"),
        ]);
        let outer = zip_of(&[("META-INF/versions/9.9/server-9.9.jar", &inner)]);
        let mc = t.path().join("mc");
        std::fs::create_dir_all(mc.join("versions/9.9")).unwrap();
        std::fs::write(mc.join("versions/9.9/9.9.jar"), outer).unwrap();
        let cache = t.path().join("cache");
        let none = Vec::new;
        let dir = resolve_in(&mc, &cache, none).unwrap();
        assert!(dir
            .join("data/minecraft/structure/shipwreck/a.nbt")
            .is_file());
        assert!(!dir.join("data/minecraft/recipe").exists());
        assert_eq!(resolve_in(&dir, &cache, none), Some(dir.clone()));
        assert_eq!(resolve_in(Path::new("auto"), &cache, none), Some(dir));
        assert_eq!(resolve_in(&t.path().join("nothing"), &cache, none), None);
        assert_eq!(
            resolve_in(Path::new("auto"), &t.path().join("empty"), none),
            None
        );
    }

    #[test]
    fn auto_takes_the_newest_kept_version_and_an_installed_game_before_it() {
        let t = tempfile::tempdir().unwrap();
        for v in ["26.1-900", "26.3-100"] {
            std::fs::create_dir_all(t.path().join(v).join("data/minecraft/structure")).unwrap();
        }
        let auto = Path::new("auto");
        let got = resolve_in(auto, t.path(), Vec::new);
        assert_eq!(got, Some(t.path().join("26.3-100")));
        let jar = t.path().join("versions/27.0/27.0.jar");
        std::fs::create_dir_all(jar.parent().unwrap()).unwrap();
        std::fs::write(&jar, zip_of(&[("data/minecraft/structure/a.nbt", b"a")])).unwrap();
        let got = resolve_in(auto, t.path(), || vec![jar.clone()]).unwrap();
        assert!(got
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .starts_with("27.0-"));
    }

    #[test]
    fn newest_version_first() {
        let v =
            ["1.21.4", "26.1", "26.3", "fabric-loader"].map(|n| (n.to_string(), PathBuf::from(n)));
        assert_eq!(
            newest(v.to_vec())[..2],
            [PathBuf::from("26.3"), PathBuf::from("26.1")]
        );
    }
}
