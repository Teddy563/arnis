# Changelog

## 3.7.0 beta 3

Compared with the main version of Arnis from 31 December 2026 (6343e5f29).

### Added
- Regional Style: houses, roofs, windows, balconies and shops by country and kind of quarter. On in the app, off on the command line
- Road edges of stairs or slabs, or flat
- A choice of block for asphalt roads
- Half steps where a road climbs a block, in a grey close to the road
- Estimated heights for 124.7 million buildings that have none on the map, in 651 cities. On by default, loaded from tiles.mineplus.net
- Cycle paths in the usual colour of the country
- Settings for trees: amount, kinds, height, extra big trees
- Settings for rocks, flowers and grass
- A new sea floor with slopes, plants and coral
- Waterfalls
- Field crops by climate, and water that keeps fields wet
- Minecraft structures: mineshafts, dungeons, trial chambers, ruined portals, shipwrecks, ocean ruins, buried treasure, pyramids, temples, igloos, swamp huts, desert wells and fossils
- Strongholds under cities of your choice
- Villages with villagers, beds and work (Java, off by default)
- 55 landmark models of our own, each used only where Arnis has no published one
- Mini Earth at 1:1000, 1:500 and 1:100
- Arnis Infinite
- Live world: play while Arnis builds the land, with a Vanilla, Paper or Leaf server
- Live Map: a wall of maps and a map in hand that show every player (Java 1.21.4 or newer, off by default)
- Start Book for each player
- Points: save places on the map and find them again in the world
- Decay look for Mini Earth, and on the command line for any world
- Save your world settings to a file and load them again
- Android app, and an iPhone and iPad app you sign yourself
- `/trigger arnis.go` opens a list of the places in the world
- More than 100 new command line options

### Changed
- Published buildings and Christmas decoration have a switch in the settings
- A One World keeps the season it began in
- Without internet, Arnis builds the world without published buildings and says so
- The settings are sorted into sections, with 268 new texts in all languages of the app

### Fixed in Arnis
- A house next to an L-shaped building went missing
- Overhead wires and power lines were cut into single blocks
- Walls of two or more blocks had a slit between the rows

### Fixed since beta 2
- Stairs along lowered streets broke up in curves, above all in Bedrock
- The top row of a roof floated half a block above it
- Rows of a roof had gaps between them
- Low houses lost the windows of their upper floor
- Shipwrecks and ocean ruins stood in rivers and canals
- The sea floor was almost only sand; it now has gravel, dirt and clay further down
- Slim garden trees like cypresses were bare trunks
- Steps on roads were dark tiles that looked black

### Known problems
- The Windows file has not been tried on a Windows PC, and the Android app of this beta not on a phone
- In southern Italy, Regional Style brings little, and Ostuni looks worse than in 3.6.0
- The iPhone and iPad file has no signature, and has only been started in Apple's simulator
- The live world ignores `--crust` in land it builds while you play, so the ground there is solid
- The live world cannot use Regional Style yet
- In the live world, a teleport far into unbuilt land is refused at first. Wait a few seconds and try again
- The 3D view of the map is not in this version
