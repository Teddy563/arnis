# The 3D preview's generator: two files that are not in git

**This source does not carry `engine/` or `data/speed.bin`** (copies from another viewer; licence and source not
settled). Without them the app shows no 3D button.

The preview needs these in `src/gui/preview3d/engine/wasm/`; whoever builds copies them there. `src/build.rs` checks
both hashes. Without them (or with other bytes) a build of the app, debug or release, gives a cargo warning and the app
has no 3D button. With `ARNIS_REQUIRE_3D=1` in the environment (set it for our own release builds) it stops with one
sentence instead. Builds without the `gui` feature do not look.

| File | Bytes | SHA-256 |
|---|---|---|
| `arnis_lite.wasm` | 17750533 | `451a6fa5ad4316666b68abea6d727cd3b4460725688b9f24249ad240c7684cc9` |
| `arnis_lite.data` | 8261798 | `ed7639ba13eebc6fe9bca40b30956aa9ebb01d667dd90b56640546cd413f4402` |

## Source and commands

Arnis-lite 1.9.3 (engine_version 10903), branch `mineplus-lite-3.7`, commit `2738f50f9`, built 29 Dec 2026 with
rustc 1.100.1 (target wasm32-unknown-unknown) and wasm-opt 134. From that checkout:

    OPT=2 RUSTFLAGS="-C llvm-args=-inline-threshold=100" bash lite/tools/build-wasm.sh OUT ext-trees
    TREES=trees-mit.atpk bash lite/tools/release-wasm.sh OUT/raw.wasm REL

`REL/arnis_lite.wasm` and `REL/arnis_lite.data` are the two files (the copies used now: `rel/m1` of that build).
`trees-mit.atpk` holds only the MIT tree models. A rebuild was not tried, so a byte-equal result is not promised.

## What is inside `arnis_lite.data` (looked up by content, 30 Dec)

- Tree models: `trees-mit.atpk` whole (50 worldpainter-trees models, MIT) and no other tree pack.
- Block models (`.schem`): landmarks, planes, boat, cars, rocks, tombstones, playground and the other
  `assets/structures` files outside `own`. All of these are also in the main Arnis repository (Apache 2.0).
- **Not in this source:** our own building models (`--own-use-models` reads them from a folder).
- No vehicle model (`assets/vehicles`): 0 of 222 files found.
- The rest are tables, maps and pictures from `assets/` (Natural Earth, climate grids, regional style tables,
  sign pictograms and posters, Bedrock add-on files).
- The procedural landmarks of `src/structures/lm` are code in the `.wasm`, not in the main repository's `main`
  (they are in release-370): original code, `assets/structures/landmarks/ATTRIBUTION-lm.md`.

## Licences

- `arnis_lite.wasm`: built from Arnis, Apache License 2.0.
- `arnis_lite.data`: Arnis data tables (Apache 2.0) and the tree models of
  [worldpainter-trees](https://github.com/sijmenvb/worldpainter-trees), MIT License, Copyright (c) 2023 sijmen_v_b
  (the licence text is inside the pack). A release that ships the file has to keep that notice.
