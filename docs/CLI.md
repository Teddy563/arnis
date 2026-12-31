# Command line: what this fork adds

Every option in `arnis --help` of this build that upstream main (6343e5f29) does not have: 102. No option of main was removed. Values and defaults are taken from `--help`.

## Defaults that differ from main

A plain run differs from main in these two points. Each has a switch.

| Option | Here | Main | To get the other |
| --- | --- | --- | --- |
| `--start-book` (new) | on: one book per player on first join | no such book | `--start-book=false` |
| `--mineplus-heights` (new) | on: asks tiles.mineplus.net for the height of buildings the map gives none | no such request | `--mineplus-heights=false`, or `ARNIS_MINEPLUS_HEIGHTS=false` |

## Notes

- `--christmas` is as in main: `auto` (the default, 20 November to 6 January by the date of the run in UTC), `on`, `off`. New here: a One World keeps the season it began in when the choice is `auto`.
- `--live` builds with the standard settings only; `--threads` and other build settings are refused.
- `--stronghold-places` needs `--strongholds` (`list` for those places alone).
- `--structures`: without Minecraft's own files (`--structure-data`) the kinds that need them are left out and the run says which.

## One World, shared

Mode: Java, --one-world.

| Option | Values | Default | What it does |
| --- | --- | --- | --- |
| `--halo-blocks` | N | 0 | Blocks a single --one-world run builds past every side of its area without writing them, so trees and other features rooted in a neighbouring area, built by ... |
| `--published-models` | true, false | true, as main; false with `--one-world` and `--server-earth` unless given (the window passes its switch in One World too) | Building entries: single buildings read from a list published online, so two runs on different days can differ |

## Server Earth, cells, shell worlds

Mode: Java, --one-world.

| Option | Values | Default | What it does |
| --- | --- | --- | --- |
| `--cells` | FILE | not set | Cells world type: the catalogue (JSON, `tools/out/cells.json`) of a Mineplus world |
| `--cell` | ID | not set | The id of the cell to build from --cells |
| `--server-earth` | FILE | not set | Server Earth: the preset (earth.json) of the storeys world |
| `--storey` | N or auto | auto | The storey to build from --server-earth: a number (-2..37), or `auto` for every storey the --bbox has a chunk to write in |
| `--edge-blocks` | EDGE_BLOCKS | 32 | Width in blocks of the edge a storey run with --halo-blocks writes beside its own area (`edge/storey_<k>/`, the neighbours' first chunks) |
| `--crust` | N | not set | Shell world |
| `--crust-bedrock` | CRUST_BEDROCK | 5 | Shape of the --crust floor, see --help |
| `--crust-skirt` | CRUST_SKIRT | 0 | With --crust: along every 512-block piece border (8 columns each side) the solid bedrock hangs D blocks further down into the void |
| `--crust-skirt-skip-interior` | true, false | false | No skirt on a piece border whose two sides this job writes (one floor grid, so the two sides agree to the block) |
| `--crust-ragged` | true, false | true | Vanilla-style ragged bedrock (80/60/40/20 %) over the solid floor; false = a clean floor |
| `--crust-slope` | CRUST_SLOPE | 2 | Shape of the --crust floor, see --help |
| `--crust-reach` | CRUST_REACH | 64 | Shape of the --crust floor, see --help |
| `--crust-perp` | true, false | true | Ignored since the floor follows the land (kept so old command lines still parse) |
| `--cave-squeeze` | CAVE_SQUEEZE | 1 | With --crust: how many of vanilla's cave blocks one block of crust stands for, measured down from the land |

## Live play

Mode: Java, --one-world.

| Option | Values | Default | What it does |
| --- | --- | --- | --- |
| `--live-server` | vanilla, paper, leaf, external | not set | The server live mode runs: vanilla (default), the newest paper or leaf, or external for your own Paper or Leaf server with the Arnis Live plugin |
| `--live-download` | switch | off | Download the newest Paper or Leaf server if it is not here yet |
| `--live-stop-leftover` | switch | off | Stop the Paper or Leaf server an earlier Arnis left running on this world |
| `--live-map` | true, false | false | A wall of maps near the start with every player's head and name on it, moving as they walk, and a map in each player's hand (Java 1.21.4+) |

## Ruins

Mode: Java and Bedrock.

| Option | Values | Default | What it does |
| --- | --- | --- | --- |
| `--style-decay` | true, false | false | A milder ruin where every building still stands: about half only weathered, a third damaged (broken windows, small holes in walls, roofs and floors), a tenth ... |
| `--style-decay2` | true, false | false | --style-decay plus small holes in walls and roofs, street rubble beside buildings, moss and grass patches on streets, lawns and flat roofs, and areas more or ... |
| `--decay-clean` | DECAY_CLEAN | not set | Land already made without the decay, as world blocks `MIN_X,MIN_Z,MAX_X,MAX_Z` (repeatable): --style-decay fades out over 48 blocks toward it instead of a hard ... |

## Mini Earth

Mode: --mini-world (Java; Bedrock where noted in --help).

| Option | Values | Default | What it does |
| --- | --- | --- | --- |
| `--mini-world` | SIZE | not set | Build a Mini Earth world, 1 to 1000, 500 or 100 |
| `--mini-height` | normal, tall | not set | Mini Earth heights: normal (no data pack, default for 1000 and 500) or tall (extended build height, default for 100) |
| `--mini-data` | DIR | not set | A Mini Earth data folder on this machine (with manifest.json); nothing is fetched |
| `--mini-offline` | switch | off | Download the whole data set of this size first (several GB at 1:100), so that every area can be built without a connection |
| `--mini-source` | URL | https://tiles.mineplus.net/mini/ | Where the Mini Earth index and data are |
| `--mini-version` | vN | not set | Data version for a new world (v1, v2 ...); default the newest |
| `--mini-estimate` | switch | off | Print size, disk space and time, then stop |
| `--mini-whole` | switch | off | Agree to build the whole 1:100 world (about 1.2 TB and several days) |
| `--mini-update` | switch | off | Move an existing Mini Earth world to newer data: builds anew only the region files no player or server has opened, and keeps the old ones in mini-backup/ |
| `--mini-earth` | DIR | not set | A made-up, compressed world |
| `--mini-names` | mini, real, both | mini | Which names --mini-earth letters on signs and towns: the invented ones (mini), the real ones (name:real) or both |
| `--road-grading` | true, false | true | Carry roads at even grades where the Mini Earth has a grade.bin (cuts, fills, viaducts and tunnels) |
| `--adventure` | FILE | not set | A mini world's places file: cave and rare surface biomes, pale garden caverns, a mushroom island and the stronghold places |
| `--cave-coast` | BLOCKS | not set | With --mini-earth: how far under the sea, in blocks from the coast, --caves and the underground structures reach |

## Arnis Infinite

Mode: --infinite-city (Java).

| Option | Values | Default | What it does |
| --- | --- | --- | --- |
| `--infinite-city` | switch | off | Infinite City: a made-up city with no end, built from --seed alone, without map data or downloads |
| `--city-spawn` | X,Z | not set | Where the player starts in the Infinite City, as X,Z in blocks: moved to the nearest free place on a street or pavement, also in a world that already exists |
| `--city-share` | SHARE | 0.6 | How much of the Arnis Infinite is city, 0 to 1; the rest is parks, forests, lakes, pools, fields and other open land |
| `--anomalies` | off, low, normal | normal | How often the Infinite City holds something wrong: a tower upside down, water standing in the air, a room without a door, stairs past bedrock, tunnels under ... |
| `--sky` | fog, haze | haze | The sky of the Infinite City: a hazy day, or thick fog |
| `--city-area` | X0,Z0,X1,Z1 | not set | The blocks to build with --infinite-city, as X0,Z0,X1,Z1 |

## Structures

Mode: Java.

| Option | Values | Default | What it does |
| --- | --- | --- | --- |
| `--structures` | LIST | not set | Vanilla structures, `name=percent,...`: 100 is Minecraft's own rate, 0 off, up to 300, a bare name is 100; `all` or `none` |
| `--strongholds` | MODE | not set | Strongholds under chosen cities: off (default), one, capitals, largest:N, random:N, list |
| `--stronghold-places` | LAT,LON;... | not set | Own stronghold places, "lat,lon;lat,lon", added to any other choice |
| `--city-table` | FILE | not set | An own city table in place of the built-in one: tab separated `name lat lon people capital(0\|1)` |
| `--structure-data` | DIR | not set | Minecraft's own structure files: `auto` (your installation), your Minecraft folder, a jar, or a folder made by tools/vanilla_extract.py |
| `--structure-min-distance` | BLOCKS | not set | Blocks kept between a structure on land or at sea and the nearest building, in place of each kind's own distance |
| `--cave-structures` | LIST | not set | Vanilla underground structures in --caves land, 16 to 55 blocks under the ground and never through the surface: `mineshaft`, `dungeon` (together the bare flag) ... |
| `--surface-structures` | LIST | not set | Vanilla surface structures in wild land: `ruinedportal` (the bare flag) |

## Villages and fields

Mode: Java.

| Option | Values | Default | What it does |
| --- | --- | --- | --- |
| `--villages` | true, false | false | Java only: villagers, bells and work blocks in villages and hamlets, never in towns or cities |
| `--village-places` | village, hamlet, dwelling | village,hamlet | Which mapped places count as villages |
| `--village-max-people` | VILLAGE_MAX_PEOPLE | 2000 | A village mapped with more people than this counts as a town |
| `--village-table` | FILE | not set | Server land: the world's places, one `id lat lon kind people radius_m houses` per line |
| `--villagers` | VILLAGERS | 100 | Villagers in percent of 4 for every 64x64 blocks of a village; 0 builds the beds, bells and work blocks only |
| `--village-farms` | true, false | true | Farmers, composters and animals in fenced yards |
| `--village-dimension` | ID | not set | Dimension the villagers' memories name, where it is not the one Arnis writes |
| `--field-water` | off, open, hidden | off | Water on farmland: enclosed source blocks that keep the fields wet and cannot spill |
| `--field-water-where` | all, villages | all | Which fields `--field-water` waters |
| `--field-crops` | classic, climate | classic | What the fields grow (not with `--fields classic`) |
| `--field-parcels` | FILE | not set | Field blocks of a public farm register, a PMTiles file as `src/parcels` describes it (overrides ROOT/field-parcels.pmtiles of --local-data; "off" for none) |

## Water

Mode: all modes with water.

| Option | Values | Default | What it does |
| --- | --- | --- | --- |
| `--water-bed` | vanilla, classic | vanilla | Underwater look |
| `--water-max-depth` | WATER_MAX_DEPTH | 30 | The deepest water bed, in blocks under the surface block (3 to 30) |
| `--water-holes` | WATER_HOLES | 100 | Vanilla bed: holes and cracks, in percent of the game's (0 to 200) |
| `--water-plants` | WATER_PLANTS | 100 | Vanilla bed: seagrass, kelp, pickles and lily pads, in percent (0 to 200) |
| `--coral` | CORAL | 100 | Vanilla bed: coral reefs in warm seas, in percent (0 to 200) |

## Trees, rocks, plants

Mode: all map modes.

| Option | Values | Default | What it does |
| --- | --- | --- | --- |
| `--trees` | true, false | true | Plant trees at all, mapped ones too (--trees false for bare land) |
| `--tree-density` | TREE_DENSITY | 100 | Amount of trees in percent, 0 to 200 |
| `--tree-mix` | NAME=SHARE:HEIGHT:BIG,... | not set | Kinds of trees as name=share, such as local=50,cherry=50 |
| `--tree-height` | TREE_HEIGHT | 100 | Tree height in percent of the real or usual height, 50 to 200 |
| `--tree-height-range` | MIN-MAX | not set | Lowest and highest tree in blocks, as MIN-MAX (2 to 82), applied after --tree-height |
| `--big-trees` | BIG_TREES | 0 | Share of trees in percent, 0 to 50, that grow 20 to 32 m tall instead |
| `--keep-mapped-trees` | true, false | true | Single trees and tree rows mapped in OpenStreetMap keep their place, kind and tagged height whatever the other tree options say (--keep-mapped-trees false to ... |
| `--big-rocks` | BIG_ROCKS | 9 | Share of the scattered rocks that are large (8 blocks or more across), in percent |
| `--rock-size` | ROCK_SIZE | 100 | Rock size in percent, 50 to 150 |
| `--rock-stone` | ROCK_STONE | classic | Kind of stone of the rocks: classic (andesite and tuff), local (by climate), or a list of andesite, tuff, granite, diorite, sandstone, redsandstone, basalt and ... |
| `--rock-places` | ROCK_PLACES | grassland,cropland,woods | Where scattered rocks lie, a list of grassland, cropland, woods, bare and shore |
| `--ground-plants` | GROUND_PLANTS | 100 | Flowers, ferns, tall grass, mushrooms, berries and cactus in percent, 0 to 200 |

## Streets, buildings, models

Mode: all map modes.

| Option | Values | Default | What it does |
| --- | --- | --- | --- |
| `--regional-style` | off, on | off | Build houses the way their region does, from bundled style kits: walls, roofs, windows, storeys, balconies and shops by country, kind of quarter and age, ... |
| `--street-room` | on or off | not set | Keep houses out of the lanes and a block of pavement free between road and wall, by narrowing the road there and, where that is not enough, stepping the wall ... |
| `--own-models` | on or off | not set | Put our own finished models of famous buildings on the map, instead of the generator's house or our older model there |
| `--own-use-models` | FOLDER | not set | Also place the models in this folder, one folder each with model.json and model.schem: for models that may stand in our own worlds but are never handed on |
| `--regional-animals` | switch | off | Put farm animals of the country on pastures and in villages |
| `--no-parked-cars` | switch | off | Park no cars anywhere |
| `--road-surface` | arnis, concrete, powder, terracotta | arnis | What asphalt roads are made of: arnis (gray concrete powder and cyan terracotta mixed), concrete (gray concrete only), powder (gray concrete powder only) or ... |
| `--road-edge` | stairs, slabs, flat | stairs | The kerb where a sidewalk sits a block above a lowered street: stairs where the edge runs straight (the default), slabs (a half step everywhere) or flat (a full block). |
| `--fit-road-slabs` | true, false | true | Half steps in the colour of the road, its lines and bike lanes wherever it climbs a block, with or without --regional-style |
| `--bike-lanes` | realistic, red, arnis | realistic | Cycle paths and lanes: realistic (with --regional-style on, the country's paint; a mapped colour wins), red (all red) or arnis (as before: paths red, no lanes ... |
| `--mineplus-heights` | true, false | true | "Mineplus building heights": heights for buildings the map gives none, from the tiles of --height-tiles |
| `--height-tiles` | PATH or URL | not set | Folder or web address of the height tiles; Mineplus's own by default, "" for none |
| `--vanilla-props` | true, false | false | Build every prop from plain blocks instead of display entities (street lights, statues, hydrants, ropes, crossings, traffic lights, cars, trains, facade photos) |
| `--map-items` | true, false | true | Map items, item frames, signs, banners and every other entity in the world |
| `--branding-map` | true, false | false | Hang the arnismc.com map beside the world's own map at spawn (Java and Bedrock) |
| `--start-book` | true, false | true | Give each player a book about the world on their first join (Java) |
| `--points` | FILE | not set | Places to put into the world's "Arnis Go" list: a file like `arnis_points.json` |

## Local data and settings

Mode: all map modes.

| Option | Values | Default | What it does |
| --- | --- | --- | --- |
| `--local-data` | ROOT | not set | Read OSM, Overture buildings and Mapterhorn elevation from files on this machine |
| `--overture-pmtiles` | FILE | not set | A local Overture buildings archive (overrides ROOT/overture.pmtiles) |
| `--elevation-pmtiles` | FILE | not set | A local Mapterhorn planet archive, zoom 0-12 (overrides ROOT/mapterhorn.pmtiles) |
| `--elevation-online-hires` | switch | off | With a local elevation archive: where Mapterhorn has laser levels finer than zoom 12 (ROOT/mapterhorn-coverage.json, its download_urls.json), fetch those ... |
| `--seed-version` | N | not set | Which choices --seed changes |
| `--settings` | FILE | not set | Read world settings from a file written by --save-settings or the app |
| `--save-settings` | FILE | not set | Write the world settings this command line asks for to FILE and exit |
