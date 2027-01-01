# Arnis 3.7.0 beta 3

This is a test version of a fork of [Arnis](https://github.com/louis-e/arnis) by Louis Erbkamm. It is not an official Arnis release. You get the official one at [arnismc.com](https://arnismc.com).

Arnis builds real places as Minecraft worlds. You pick an area on the map and press Start Generation. This beta changes how towns, water and nature look, and adds Mini Earth, Arnis Infinite and an Android app.

![Paris, Arnis 3.6.0 on the left and this beta on the right](docs/beta3/paris.jpg)

The pictures on this page are rendered from generated worlds. They are not screenshots from the game, and the underwater ones have added fog.

## Towns

Houses get the walls, roofs, windows and shops of their region. Regional Style is on in the app. On the command line you turn it on with `--regional-style on`.

![A street corner in Patras, Greece](docs/beta3/patras.jpg)

The edge of a lowered street can be made of stairs or slabs, or left flat. Where a road climbs, the step is a grey slab close to the colour of the road.

### Region by region

In each picture, Arnis 3.6.0 is on the left and this beta on the right. Both use the same map data.

| | |
|---|---|
| ![Colmar, France](docs/beta3/regions/colmar.jpg)<br>Colmar, France | ![Bergen, Norway](docs/beta3/regions/bergen.jpg)<br>Bergen, Norway |
| ![Zermatt, Switzerland](docs/beta3/regions/zermatt.jpg)<br>Zermatt, Switzerland | ![London, United Kingdom](docs/beta3/regions/london.jpg)<br>London, United Kingdom |
| ![Suzdal, Russia](docs/beta3/regions/suzdal.jpg)<br>Suzdal, Russia | ![Safranbolu, Turkey](docs/beta3/regions/safranbolu.jpg)<br>Safranbolu, Turkey |
| ![Sidi Bou Said, Tunisia](docs/beta3/regions/sidi-bou-said.jpg)<br>Sidi Bou Said, Tunisia | ![Sanaa, Yemen](docs/beta3/regions/sanaa.jpg)<br>Sanaa, Yemen |
| ![Jodhpur, India](docs/beta3/regions/jodhpur.jpg)<br>Jodhpur, India | ![Hoi An, Vietnam](docs/beta3/regions/hoi-an.jpg)<br>Hoi An, Vietnam |
| ![Beijing, China](docs/beta3/regions/beijing.jpg)<br>Beijing, China | ![Seoul, South Korea](docs/beta3/regions/seoul.jpg)<br>Seoul, South Korea |
| ![Olinda, Brazil](docs/beta3/regions/olinda.jpg)<br>Olinda, Brazil | ![Levittown, United States](docs/beta3/regions/levittown.jpg)<br>Levittown, United States |
| ![Boston, United States](docs/beta3/regions/boston.jpg)<br>Boston, United States | ![Sydney, Australia](docs/beta3/regions/sydney.jpg)<br>Sydney, Australia |

Not every region is better yet. In southern Italy the new style brings little, and in Ostuni it looks worse than 3.6.0.

## Building heights

Many buildings on the map have no height. For 124.7 million of them, in 651 cities in 76 countries, this beta uses an estimate made from Google Open Buildings 2.5D Temporal.

![Where buildings get an estimated height](docs/beta3/heights-map.png)

![A street in Cairo, without and with estimated heights](docs/beta3/cairo.jpg)

## Famous buildings

Arnis has a list of published buildings, and this beta loads them as Arnis does. Where that list has none, one of our 55 models can stand in. When both exist, only the published one is built.

## Water

The sea floor gets slopes, plants, patches of gravel and dirt and, in warm seas, coral reefs. Waterfalls marked on the map are built as falling water.

![Victoria Falls](docs/beta3/victoria-falls.jpg)

![Niagara Falls](docs/beta3/niagara.jpg)

![A reef in the Maldives](docs/beta3/reef.jpg)

![Kelp off the south coast of England](docs/beta3/kelp.jpg)

## Other kinds of worlds

- Mini Earth: the whole Earth made small, at 1:1000 (about 12 GB), 1:500 (about 48 GB) or 1:100 (about 1.2 TB). You can also build just a part of it.
- Arnis Infinite: a made-up city with no end, built without map data
- Live world: you play while Arnis builds the land, on a server on your computer. It always has the tall build height, up to Y 2031, and it uses the standard settings, so Regional Style is not in it yet.
- Decay: weathered and damaged towns. In the app it is a look for Mini Earth, on the command line it works anywhere with `--style-decay`.

## Structures and villages

You can add Minecraft's own structures, from dungeons and shipwrecks to strongholds under cities. Villagers can live in real villages. Both are off until you turn them on, and need Java Edition. Some structures need the files of your own Minecraft installation.

## Files

| System | File | Tested |
|---|---|---|
| Windows | zip, not signed, so Windows may warn | not yet on a Windows PC |
| Linux | program | yes |
| Android | APK for 64-bit phones | beta 2 on one phone |
| iPhone and iPad | IPA without a signature, iOS 14 or newer. You sign it with your own Apple account, for example with AltStore | starts in Apple's simulator, not yet on an iPhone |

Back up a world before you open it with a new version.

## What this beta asks the internet for

Buildings without a height on the map get one from tiles.mineplus.net. The server sees which map tiles your area needs. You can turn this off with `--mineplus-heights=false`.

The live world downloads the Minecraft server and, if it is missing, the matching Java from Mojang. Together that can be more than 150 MB. Arnis asks you to accept the Minecraft EULA first.

Each player gets a book about the world on the first join. `--start-book=false` turns it off.

All new commands are in [docs/CLI.md](docs/CLI.md).

## Credits and licence

Arnis is made by Louis Erbkamm and its contributors. Advanced features by Teddy563 from the Mineplus project. Code and landmark models are under the Apache License 2.0. Map data © OpenStreetMap contributors. The other sources are listed in the app under Credits.
