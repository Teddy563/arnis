# Phone apps: notes for the maintainer

## Processor limit
On Android and iOS the generation uses at most half of the cores, at least one (heat and battery).
`src/phone.rs` (`half_of_cores`, `cap`) is the one place: every thread pool and worker count goes
through it, `--threads`, settings and `RAYON_NUM_THREADS` cannot raise it, and the time estimate is
given the same number. A new pool must use `phone::cap`. Android also binds the process to that many
cores (`limit_cpus`), which covers several pools working at once; iOS has no such call, so there
only the thread counts limit and several pools at once can together use more than half.
The page's own web workers are limited in `infinite-map.js`, `preview3d/view.js` and
`preview3d/engine/lite/tier.js`. Test: `cargo test --lib half_of_the_cores`.

## Android
- Build: `cargo tauri android init --ci`, `python3 -I mobile/android/prepare.py`, the engine
  (`cargo build --release --no-default-features --target aarch64-linux-android --bin arnis`, copied
  to `jniLibs/arm64-v8a/libarnis_engine.so`), put `crate-type = ["staticlib", "cdylib", "rlib"]`
  under `name = "arnis_lib"` in Cargo.toml for the app build, `cargo tauri android build --apk
  --target aarch64`, sign.
- Versions used: Tauri CLI 2.11.4, Gradle 8.14.3, Android Gradle plugin 8.11.0, Kotlin 1.9.25,
  platform 36, build-tools 36.0.0, NDK 27.3.13750724, platform-tools 37.0.3, Temurin JDK 21.0.13.
- While a world is made: screen kept on, foreground service with wake lock
  (`GenerationService.kt`). Android 15 stops that kind of service after six hours a day. The app
  does not ask for notification permission, so from Android 13 the notification may not show.
- Worlds: Download/Arnis, else the app's own folder. A finished .mcworld has "Open in Minecraft"
  and "Share". Java worlds are folders and stay in place (no zip yet).
- Icons: `mobile/android/icons.py` makes `res/` from `assets/icons/icon.png`.

## iOS (not built, not tried)
`.github/workflows/ios.yml` (fork only, started by hand) builds an unsigned .ipa for sideloading on a
macOS runner. It has never run. No 3D preview (its two files are not in git). No background
generation: iOS suspends the app, so it has to stay open; no screen wake lock yet; Mini and
Infinite do not work.
