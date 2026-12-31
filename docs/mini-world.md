# Mini Earth as a choice of world

## Command line

    arnis --mini-world 1000 --output-dir SAVES                 # whole world
    arnis --mini-world 500 --output-dir SAVES --bbox=S,W,N,E   # a part
    arnis --mini-world 100 --output-dir SAVES --mini-estimate  # size, disk, time; nothing built
    arnis --mini-world 1000 --output-dir SAVES --mini-update   # newer data for that world

`--mini-height normal|tall`, `--mini-names mini|real|both`, `--mini-data DIR` (a data folder, no
server), `--mini-source URL` or `ARNIS_MINI_SOURCE`, `--mini-version vN`, `--mini-whole`.
The window offers a world look: Normal, Decay (`--style-decay2`) or Post-Apocalyptic
(`--post-apocalyptic`). A world keeps the look it was made with when it is added to, played live or
updated.
`--caves`, `--structures`, `--villages --interior` work as in any world. For Leaf servers only,
`--region-format blinear` writes smaller region files (about half with caves, 30 % less without);
the game cannot open them and `--mini-update` refuses such a world. The default is the normal
format. Everything is free to use: no account or login is asked for.

The world keeps its size, heights and data version (`dataset` in `arnis_one_world.json`); a later
run into it uses them. Downloads are kept in the cache folder, `arnis/mini-world/<vN>/<size>/`.

The window: a switch "Real Earth | Mini Earth" over the map (`gui/mini.html`).

`--villages` needs `villages.tsv` (the `--village-table` format) among the data set's files; data
without it is refused, and the window greys the switch.

## Index file, `<source>/latest.json` (proposal)

Written by `tools/mini_index.py` from `v*/<size>/data/manifest.json`.

    {
     "index": 1,                      format of this file
     "latest": "v2",
     "versions": {
      "v2": {
       "date": "2027-03-01",
       "min_generator": "3.6.0",
       "changes": "New shores.",
       "sizes": {
        "1000": {
         "data": "v2/1000/data/",     holds manifest.json and the files it names
         "map": "v2/1000/map/",       picture tiles for the window
         "bytes": 42104605,
         "manifest_sha256": "…",      manifest.json carries sha256 and bytes of each file
         "heights": ["normal", "tall"]
        }
       }
      }
     }
    }

A published version never changes; a change is the next version. `manifest.json` may add
`min_generator` and `"heights": {"normal": {"file": "heights-vanilla.pmtiles",
"ground_level": -32}, "tall": {…}}`; without it normal is that file with the sea at Y -32 and
tall is `heights.pmtiles` with the sea at Y -62.

## What an update knows

A region file is built anew only if every chunk in it has `InhabitedTime` 0 and `LastUpdate` 0,
as the generator wrote it. A player nearby raises the first; any save by a game or server (also
after a command or an in-game editor) sets the second. So a region merely loaded and saved once
is kept too. It cannot know of an outside editor that changes blocks and leaves both at 0.
Kept land stays in the old data: roads and shores may not meet at its edges. Replaced files are
moved to `mini-backup/<old version>/` (`-2`, `-3` if that folder is taken).

## Estimate

16.4 MB and 15 worker-seconds per km², measured on the whole 1:1000 world (12 GB, 46 minutes,
4 workers, no caves). With caves 2.25 times that (whole worlds: 12 / 27, 48 / 106 and
1,200 / 2,700 GB without and with). Rough; the time with caves is scaled the same way.
