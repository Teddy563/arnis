use std::fs;
use std::path::Path;
use std::process::Command;

fn main() {
    // The landmark files are read into the program by include_dir!, which cargo does not watch.
    println!("cargo:rerun-if-changed=assets/structures/landmarks/models");
    emit_build_hash();
    pack_assets();

    #[cfg(feature = "gui")]
    check_preview3d();
    #[cfg(feature = "gui")]
    tauri_build::build()
}

/// The 3D preview's generator: two files kept out of git (src/gui/preview3d/WASM.md). With both in
/// place `cfg(preview3d)` is set and the app shows the 3D button. Without them, or with other bytes,
/// the build warns and there is no 3D; with `ARNIS_REQUIRE_3D=1` (our own release builds) it stops.
#[cfg(feature = "gui")]
fn check_preview3d() {
    use sha2::{Digest, Sha256};
    println!("cargo:rustc-check-cfg=cfg(preview3d)");
    // the folder, not the files: watching a missing file would rebuild every time
    println!("cargo:rerun-if-changed=src/gui/preview3d");
    println!("cargo:rerun-if-env-changed=ARNIS_REQUIRE_3D");
    let found = [
        (
            "arnis_lite.wasm",
            "451a6fa5ad4316666b68abea6d727cd3b4460725688b9f24249ad240c7684cc9",
        ),
        (
            "arnis_lite.data",
            "ed7639ba13eebc6fe9bca40b30956aa9ebb01d667dd90b56640546cd413f4402",
        ),
    ]
    .iter()
    .all(|(name, sha)| {
        fs::read(Path::new("src/gui/preview3d/engine/wasm").join(name))
            .is_ok_and(|bytes| format!("{:x}", Sha256::digest(&bytes)) == *sha)
    });
    if found {
        println!("cargo:rustc-cfg=preview3d");
        return;
    }
    let missing =
        "The 3D preview's files are missing or wrong: put arnis_lite.wasm and arnis_lite.data \
                   into src/gui/preview3d/engine/wasm/ (see src/gui/preview3d/WASM.md).";
    assert!(
        std::env::var("ARNIS_REQUIRE_3D").as_deref() != Ok("1"),
        "{missing}"
    );
    println!("cargo:warning={missing} This build has no 3D button.");
}

/// Exposes the commit the binary was built from as `ARNIS_BUILD_HASH`, so a
/// custom build is distinguishable from an official release. Falls back to
/// "unknown" when git is unavailable, e.g. building from a source tarball.
fn emit_build_hash() {
    let hash = match git(&["rev-parse", "--short=7", "HEAD"]) {
        Some(hash) => {
            // Untracked files are ignored so stray local files don't mark an
            // otherwise pristine checkout as modified.
            let dirty = git(&["status", "--porcelain", "--untracked-files=no"])
                .is_some_and(|status| !status.is_empty());
            if dirty {
                format!("{hash}-dirty")
            } else {
                hash
            }
        }
        None => "unknown".to_string(),
    };

    println!("cargo:rustc-env=ARNIS_BUILD_HASH={hash}");

    // Rebuild when the checked-out commit or the staged tree changes.
    for path in [".git/HEAD", ".git/index"] {
        if std::path::Path::new(path).exists() {
            println!("cargo:rerun-if-changed={path}");
        }
    }
}

/// zstd level of the packed assets. Build scripts compile without optimisation, so a higher
/// level would cost seconds for a few kilobytes.
const PACK_LEVEL: i32 = 9;

/// Packs the embedded assets that compress well into `OUT_DIR`, for the code to include
/// from there and unpack on first use: the region template and the JSON of the vehicle
/// models, some 8 MB that pack into about 0.4 MB.
fn pack_assets() {
    let out_dir = std::env::var("OUT_DIR").expect("cargo sets OUT_DIR");
    let out = Path::new(&out_dir);

    let template = "assets/minecraft/region.template";
    println!("cargo:rerun-if-changed={template}");
    pack(Path::new(template), &out.join("region.template.zst"));

    // The Mini and Infinite world icons show game textures: they stay outside git, in the
    // ignored assets/local, and a build without them uses the committed ones.
    for (local, usual) in [
        ("mini_icon.png", "icon.png"),
        ("mini_world_icon.jpeg", "world_icon.jpeg"),
        ("infinite_icon.png", "icon.png"),
        ("infinite_world_icon.jpeg", "world_icon.jpeg"),
    ] {
        let own = Path::new("assets/local").join(local);
        println!("cargo:rerun-if-changed={}", own.display());
        let from = if own.is_file() {
            own
        } else {
            Path::new("assets/minecraft").join(usual)
        };
        fs::copy(from, out.join(local)).expect("copy a world icon");
    }

    // The Live plugin is built from plugin/arnis-live (build.sh), not kept in git.
    let jar = Path::new("assets/arnis-live.jar");
    println!("cargo:rerun-if-changed={}", jar.display());
    println!("cargo:rerun-if-env-changed=ARNIS_REQUIRE_LIVE");
    // Release builds set this, so none leaves without the plugin.
    assert!(
        std::env::var_os("ARNIS_REQUIRE_LIVE").is_none() || jar.is_file(),
        "assets/arnis-live.jar is missing: run plugin/arnis-live/build.sh first"
    );
    fs::write(
        out.join("arnis-live.jar"),
        fs::read(jar).unwrap_or_default(),
    )
    .expect("copy the Live plugin");

    let models = Path::new("assets/vehicles/out");
    println!("cargo:rerun-if-changed={}", models.display());
    let packed = out.join("vehicles");
    fs::create_dir_all(&packed).expect("create the packed vehicle folder");
    for entry in fs::read_dir(models).expect("read assets/vehicles/out") {
        let path = entry.expect("read assets/vehicles/out").path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name.ends_with(".json") {
            pack(&path, &packed.join(format!("{name}.zst")));
        }
    }
}

/// Writes `src` compressed to `dst`.
fn pack(src: &Path, dst: &Path) {
    let raw = fs::read(src).unwrap_or_else(|e| panic!("read {}: {e}", src.display()));
    let packed = zstd::encode_all(&raw[..], PACK_LEVEL)
        .unwrap_or_else(|e| panic!("pack {}: {e}", src.display()));
    fs::write(dst, packed).unwrap_or_else(|e| panic!("write {}: {e}", dst.display()));
}

fn git(args: &[&str]) -> Option<String> {
    let output = Command::new("git").args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8(output.stdout).ok()?.trim().to_string())
}
