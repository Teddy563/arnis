# Live map

`--live-map` (Java 1.21.4 or later, new worlds of a fixed size) writes a wall of maps near the
start and gives every player a map to carry. The carried map keeps its holder near the middle by
changing to the next of many maps as they walk. Other players show as green pointers, and a line
above the hotbar names the nearest three.

In the window it is Settings, Gameplay, Live Map (off at first), beside Start Book (on at first).

## Mini Earth

A new Mini Earth area (`--mini-world` with `--bbox`, up to 100 km² of blocks) gets the same wall
and map. It is then built in one run instead of pieces. The maps keep the colours of the land and
name towns and cities instead of streets. Larger areas, the whole Mini Earth and areas added
later get no live map, and the Infinite city has none.

## The hand when the map changes

The game dips the hand whenever the map in it changes. The world's `resources.zip` turns that off.
It holds only Arnis's own two small JSON files, nothing from the game.

The game loads it for singleplayer and for the host of a LAN game. Guests of a LAN game and
players on a server do not get it, so their hand dips. They get half as many changes: their map
moves in steps of 64 blocks instead of 32. The host is the first player who entered the new world.

A server can give everyone the pack: put `resources.zip` where players can download it, set
`resource-pack=` in `server.properties`, and have an operator run

    /function arnis_map:every_map

`/function arnis_map:fewer_changes` gives everyone the wider steps.
