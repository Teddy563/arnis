# Live servers: vanilla, Paper, Leaf

Arnis builds the world around the players, for the One World (real places) and for Arnis Infinite.

## From the app

Settings has **Server** (Vanilla, Paper, Leaf) and **Region files** (Normal, B_Linear; B_Linear selects
Leaf). Play Live, or "Play live" on the Infinite card. Arnis shows the Paper or Leaf file name and size
before it downloads it, checks its SHA-256, and asks you to accept the Minecraft EULA as before.

## From the command line

    # real places
    arnis --one-world --live --live-server leaf --live-download --region-format blinear \
          --output-dir SAVES --world-name W --bbox LAT1,LNG1,LAT2,LNG2
    # an endless city
    arnis --one-world --live --infinite --seed 7 --live-server paper --live-download --output-dir SAVES

`--live-server vanilla` is the default. `--accept-eula` agrees to the Minecraft EULA.

Paper and Leaf run the newest version both have as a stable build, so a world can move between them.
A newer Paper beta runs only when asked for (`--live-version 26.4.1`, marked "Beta" in the app). A world
played on a newer version does not open on an older one.

If Arnis is killed, the Paper or Leaf server it started keeps running. The next start names it; the
app asks, the command line takes `--live-stop-leftover`. The server saves and stops through the plugin.
Arnis never touches a server it did not start.

## With your own Paper or Leaf server

1. Stop the server. Copy `assets/arnis-live.jar` to its `plugins/`.
2. In its `bukkit.yml`:

       worlds:
         world:
           generator: ArnisLive

3. Start Arnis first, so it makes the (empty) world, and leave it running:

       arnis --one-world --live --infinite --seed 7 --live-server external \
             --output-dir SERVER_FOLDER --world-name world

   For real places give `--bbox` for the start instead of `--infinite --seed`. The world folder must
   not exist yet (or be one Arnis made). Delete nothing by hand: remove or rename your old world yourself.
4. When Arnis says it is building, start the server. For B_Linear set `misc.region-format.format-name:
   B_LINEAR` in Leaf's `config/leaf-global.yml` before the first start.

If the hand-over folder is not `<world container>/<world>/arnis_live`, set `folder:` in
`plugins/ArnisLive/config.yml` to the path Arnis prints.

## How it works

The plugin and Arnis talk only through files in `<world>/arnis_live` (no ports). `state.json` (plugin):
players and regions waited for. `host.json` (Arnis): spawn, teleport. `tiles/r.X.Z.alt`: one 512 x 512
region, see `src/live/tile_pack.rs`. A tile is renamed to `.done` once the server has saved all its chunks.

Players are stopped before land that is not built (walking, flying, boats, teleports). If a chunk is
asked for too early anyway, at most two server threads wait up to 20 s for its tile; otherwise it
becomes a marked placeholder that the plugin fills when the tile arrives (`holes.txt`).

Arnis builds what is within `(view distance + 5) * 16 + 512` blocks of each player, plus where they
will be in 15 s. At view distance 10 that is 752 blocks; players are held at 208, leaving about 540
blocks. At about 4 s a region and 4 regions across, one row of 512 blocks takes 16 s with one worker
and 8 s with two. Sprinting (5.6 blocks/s) is well covered; fast elytra flight (30 blocks/s and more)
can reach the wall on a slow machine. Measured without a server (Infinite, seed 7, a mock player
going east at 30 blocks/s for 40 s, one busy machine): the land within 208 blocks ahead was never
unbuilt, with 632 to 1854 blocks built ahead; the start area (9 regions) took 16 s, one region
asked for by name 3.4 s, and tiles are 1.2 to 2.3 MB a region. The server's own cost of placing
and lighting the chunks is not measured.

## Testing on real servers

`scripts/live_server_test.py --arnis ARNIS --download` runs Paper 26.3, Leaf 26.3 with B_Linear and
vanilla on 127.0.0.1 under its own test folder. It stops until the owner has written the EULA yes
into the file it names.

## Mini Earth live

`--mini-world 1000` (or 500, 100) works with `--live`, without a drawn area: the start point is
`--spawn-lat/--spawn-lng` in the Mini Earth's own coordinates, then land grows region by region.

    arnis --one-world --live --mini-world 500 --spawn-lat 0.068 --spawn-lng 0.0272 \
          --live-server leaf --accept-eula --output-dir ~/.minecraft/saves

Not Bedrock. The app sends `miniSize` and the Mini page's choices to the same live start.

Region by region, against one build of the same area (6 regions near Bucharest; at 1:500, 4):

| Scale | Blocks that differ | Of them trees |
|---|---|---|
| 1:1000 | 7,609 | 5,759 |
| 1:500 | 1,062 | 119 |
| 1:100 | 7,835 | 5,299 |

At region borders, height steps, roads and water are as continuous as in the one build. A road
near a border may lie one block higher or lower than in one build (about 170 blocks at 1:1000,
700 at 1:100): each region holds it to the ground at its own edge, so both sides meet.
Strongholds and other structures the game itself
places, and the game's caves, are not made: the world is made from Arnis tiles only.

## Building the plugin

`API_CP=<Paper or Leaf API and libraries> plugin/arnis-live/build.sh`
