package arnis.live;

import java.io.ByteArrayInputStream;
import java.io.File;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.nio.file.StandardOpenOption;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.Semaphore;
import java.util.concurrent.atomic.AtomicBoolean;

import net.kyori.adventure.text.Component;
import org.bukkit.Bukkit;
import org.bukkit.Location;
import org.bukkit.Material;
import org.bukkit.NamespacedKey;
import org.bukkit.Registry;
import org.bukkit.World;
import org.bukkit.block.BlockState;
import org.bukkit.block.Biome;
import org.bukkit.block.data.BlockData;
import org.bukkit.block.structure.Mirror;
import org.bukkit.block.structure.StructureRotation;
import org.bukkit.configuration.file.YamlConfiguration;
import org.bukkit.entity.Entity;
import org.bukkit.entity.Player;
import org.bukkit.event.EventHandler;
import org.bukkit.event.Listener;
import org.bukkit.event.player.PlayerJoinEvent;
import org.bukkit.event.player.PlayerMoveEvent;
import org.bukkit.event.player.PlayerTeleportEvent;
import org.bukkit.event.vehicle.VehicleMoveEvent;
import org.bukkit.generator.BiomeProvider;
import org.bukkit.generator.BlockPopulator;
import org.bukkit.generator.ChunkGenerator;
import org.bukkit.generator.LimitedRegion;
import org.bukkit.generator.WorldInfo;
import org.bukkit.plugin.java.JavaPlugin;
import org.bukkit.structure.Structure;
import org.bukkit.util.BlockVector;
import org.bukkit.util.Vector;

/**
 * Makes a world from the tiles Arnis builds, and holds players back from land that has none yet.
 *
 * A chunk asked for before its tile is here waits a moment, and at most two threads at once. After
 * that it becomes a marked placeholder that is filled in as soon as the tile arrives, so no chunk
 * stays empty for good.
 */
public final class ArnisLive extends JavaPlugin implements Listener {
    private static final int WAIT_SECONDS = 20;
    private final Semaphore waiting = new Semaphore(2);
    private final AtomicBoolean stateBusy = new AtomicBoolean();
    /** When the server thread last ticked; 0 before the first tick. */
    private volatile long ticked;
    /** Regions with a tile, or whose tile the server has saved. */
    private final Set<Long> ready = ConcurrentHashMap.newKeySet();
    /** Regions something waits for. */
    private final Set<Long> need = ConcurrentHashMap.newKeySet();
    /** Chunks that were given a placeholder, kept until the server is seen to have saved them filled. */
    private final Set<Long> holes = ConcurrentHashMap.newKeySet();
    /** Those filled in during this run. */
    private final Set<Long> filled = ConcurrentHashMap.newKeySet();
    private final Set<Long> saved = ConcurrentHashMap.newKeySet();
    private final Map<Long, Loaded> tiles = new LinkedHashMap<>(32, 0.75f, true) {
        @Override
        protected boolean removeEldestEntry(Map.Entry<Long, Loaded> e) {
            return size() > 24;
        }
    };
    private Path folder;
    private String worldName;
    private long jumped;
    private long reloaded;
    private int[] spawn;
    private volatile boolean unfit;

    private record Loaded(Tile tile, BlockData[] palette, Biome[] biomes) {
    }

    private static long key(int x, int z) {
        return ((long) x << 32) | (z & 0xFFFFFFFFL);
    }

    private static int keyX(long k) {
        return (int) (k >> 32);
    }

    private static int keyZ(long k) {
        return (int) k;
    }

    // ---------------------------------------------------------------- setup

    private synchronized void open(String world) {
        if (folder != null) {
            return;
        }
        worldName = world;
        String set = getConfig().getString("folder", "");
        folder = set.isBlank()
                ? Bukkit.getWorldContainer().toPath().resolve(world).resolve("arnis_live")
                : Path.of(set);
        try {
            Files.createDirectories(folder.resolve("tiles"));
            // Asked of an earlier server.
            Files.deleteIfExists(folder.resolve("stop"));
            Path list = folder.resolve("holes.txt");
            if (Files.exists(list)) {
                for (String line : Files.readAllLines(list)) {
                    String[] p = line.trim().split(" ");
                    if (p.length == 2) {
                        holes.add(key(Integer.parseInt(p[0]), Integer.parseInt(p[1])));
                    }
                }
            }
        } catch (IOException | NumberFormatException e) {
            getLogger().severe("Cannot use " + folder + ": " + e.getMessage());
        }
        readHost();
        getLogger().info("World " + world + " is made from the tiles in " + folder);
    }

    @Override
    public ChunkGenerator getDefaultWorldGenerator(String world, String id) {
        open(world);
        return new Generator();
    }

    @Override
    public void onEnable() {
        saveDefaultConfig();
        getServer().getPluginManager().registerEvents(this, this);
        getServer().getScheduler().runTaskTimer(this, () -> ticked = System.nanoTime(), 1, 1);
        if (Boolean.getBoolean("arnis.trace")) {
            trace(Thread.currentThread());
        }
        getServer().getScheduler().runTaskTimer(this, this::report, 10, 10);
        getServer().getScheduler().runTaskTimer(this, this::repair, 20, 20);
        getServer().getScheduler().runTaskTimer(this, this::tidy, 1200, 5);
    }

    /** For finding slow ticks: -Darnis.trace=true logs where the server thread is while one runs. */
    private void trace(Thread server) {
        Thread t = new Thread(() -> {
            while (server.isAlive()) {
                long late = ticked == 0 ? 0 : (System.nanoTime() - ticked) / 1_000_000;
                if (late > 120) {
                    StringBuilder out = new StringBuilder("tick " + late + " ms in:");
                    StackTraceElement[] at = server.getStackTrace();
                    for (int i = 0; i < Math.min(at.length, 24); i++) {
                        out.append("\n    ").append(at[i]);
                    }
                    getLogger().info(out.toString());
                }
                try {
                    Thread.sleep(60);
                } catch (InterruptedException e) {
                    return;
                }
            }
        }, "arnis-trace");
        t.setDaemon(true);
        t.start();
    }

    // ---------------------------------------------------------------- tiles

    private Path file(int rx, int rz, String ext) {
        return folder.resolve("tiles").resolve("r." + rx + "." + rz + "." + ext);
    }

    private boolean isReady(int rx, int rz) {
        long k = key(rx, rz);
        if (ready.contains(k)) {
            return true;
        }
        if (Files.exists(file(rx, rz, "alt")) || Files.exists(file(rx, rz, "done"))) {
            ready.add(k);
            need.remove(k);
            return true;
        }
        return false;
    }

    /** The region's tile, or null when there is none that can be used. */
    private Loaded tile(int rx, int rz) {
        long k = key(rx, rz);
        synchronized (tiles) {
            Loaded have = tiles.get(k);
            if (have != null) {
                return have;
            }
        }
        Path path = file(rx, rz, "alt");
        if (unfit || !Files.exists(path)) {
            return null;
        }
        try {
            @SuppressWarnings("deprecation")
            int version = Bukkit.getUnsafe().getDataVersion();
            Tile tile = new Tile(Files.readAllBytes(path), version);
            Structure s = Bukkit.getStructureManager().loadStructure(new ByteArrayInputStream(tile.palette));
            // The server upgraded the names while loading; each block says which entry it is.
            BlockData[] palette = new BlockData[s.getPalettes().get(0).getBlockCount()];
            for (BlockState b : s.getPalettes().get(0).getBlocks()) {
                palette[b.getX()] = b.getBlockData();
            }
            Biome[] biomes = new Biome[tile.biomes.size()];
            for (int i = 0; i < biomes.length; i++) {
                NamespacedKey name = NamespacedKey.fromString(tile.biomes.get(i));
                Biome b = name == null ? null : Registry.BIOME.get(name);
                biomes[i] = b == null ? Biome.PLAINS : b;
            }
            Loaded loaded = new Loaded(tile, palette, biomes);
            synchronized (tiles) {
                tiles.put(k, loaded);
            }
            return loaded;
        } catch (Tile.Unfit e) {
            unfit = true;
            getLogger().severe("Stopping the server, so no land is made wrong: " + e.getMessage());
            getServer().getScheduler().runTask(this, () -> getServer().shutdown());
        } catch (IOException | RuntimeException e) {
            getLogger().warning("Tile " + path.getFileName() + " cannot be read: " + e);
        }
        return null;
    }

    /** The tile, waiting a while for it where that holds up nothing that matters. */
    private Loaded await(int rx, int rz) {
        Loaded t = tile(rx, rz);
        if (t != null || unfit) {
            return t;
        }
        need.add(key(rx, rz));
        if (Bukkit.isPrimaryThread() || !waiting.tryAcquire()) {
            return null;
        }
        try {
            for (int i = 0; i < WAIT_SECONDS * 5 && t == null && isEnabledOrStarting() && !stalled(); i++) {
                Thread.sleep(200);
                t = tile(rx, rz);
            }
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        } finally {
            waiting.release();
        }
        return t;
    }

    /**
     * The server thread has not ticked for a second: it may be waiting for this very chunk (a
     * command or plugin loading it there and then), so the placeholder goes out now.
     */
    private boolean stalled() {
        return ticked != 0 && System.nanoTime() - ticked > 1_000_000_000L;
    }

    private boolean isEnabledOrStarting() {
        return !unfit && !Bukkit.isStopping();
    }

    private synchronized void addHole(int cx, int cz) {
        filled.remove(key(cx, cz));
        if (!holes.add(key(cx, cz))) {
            return;
        }
        try {
            Files.writeString(folder.resolve("holes.txt"), cx + " " + cz + "\n", StandardCharsets.UTF_8,
                    StandardOpenOption.CREATE, StandardOpenOption.APPEND);
        } catch (IOException e) {
            getLogger().severe("Cannot note a placeholder chunk: " + e.getMessage());
        }
    }

    private synchronized void writeHoles() {
        StringBuilder out = new StringBuilder();
        for (long k : holes) {
            out.append(keyX(k)).append(' ').append(keyZ(k)).append('\n');
        }
        replace(folder.resolve("holes.txt"), out.toString());
    }

    private void replace(Path path, String text) {
        try {
            Path tmp = path.resolveSibling(path.getFileName() + ".tmp");
            Files.writeString(tmp, text, StandardCharsets.UTF_8);
            Files.move(tmp, path, StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE);
        } catch (IOException e) {
            getLogger().warning("Cannot write " + path.getFileName() + ": " + e.getMessage());
        }
    }

    // ---------------------------------------------------------------- generation

    private final class Generator extends ChunkGenerator {
        @Override
        public void generateNoise(WorldInfo info, Random random, int cx, int cz, ChunkData data) {
            Loaded t = await(cx >> 5, cz >> 5);
            Tile.Chunk chunk = null;
            if (t != null) {
                try {
                    chunk = t.tile().chunk(cx & 31, cz & 31);
                } catch (IOException e) {
                    getLogger().warning("Chunk " + cx + " " + cz + " cannot be read: " + e);
                }
            }
            if (chunk == null) {
                addHole(cx, cz);
                // Something to stand on until the land arrives.
                // The barrier layer is also the marker that says it still has to be filled.
                data.setRegion(0, data.getMinHeight(), 0, 16, data.getMinHeight() + 1, 16, Material.BARRIER);
                return;
            }
            int min = data.getMinHeight();
            int max = data.getMaxHeight();
            for (Tile.Section s : chunk.sections()) {
                int base = s.y() * 16;
                if (base < min || base >= max) {
                    continue;
                }
                Tile.rows(s.runs(), (x0, x1, y, z, id) ->
                        data.setRegion(x0, base + y, z, x1, base + y + 1, z + 1, t.palette()[id]));
            }
        }

        @Override
        public BiomeProvider getDefaultBiomeProvider(WorldInfo info) {
            // Asked for chunks far ahead of their tiles; the populator sets the real ones.
            return new BiomeProvider() {
                @Override
                public Biome getBiome(WorldInfo w, int x, int y, int z) {
                    return Biome.PLAINS;
                }

                @Override
                public List<Biome> getBiomes(WorldInfo w) {
                    return List.of(Biome.PLAINS);
                }
            };
        }

        @Override
        public List<BlockPopulator> getDefaultPopulators(World world) {
            return List.of(new BlockPopulator() {
                @Override
                public void populate(WorldInfo info, Random random, int cx, int cz, LimitedRegion region) {
                    if (holes.contains(key(cx, cz))) {
                        return;
                    }
                    Loaded t = tile(cx >> 5, cz >> 5);
                    if (t == null) {
                        return;
                    }
                    try {
                        Tile.Chunk chunk = t.tile().chunk(cx & 31, cz & 31);
                        for (Tile.Section s : chunk.sections()) {
                            biomes(t, s, cx, cz, info.getMinHeight(), info.getMaxHeight(), region::setBiome);
                        }
                        if (chunk.structure() != null) {
                            structure(chunk).place(region, new BlockVector(cx * 16, chunk.base(), cz * 16), true,
                                    StructureRotation.NONE, Mirror.NONE, 0, 1f, random);
                        }
                    } catch (IOException e) {
                        getLogger().warning("Chunk " + cx + " " + cz + " lacks its contents: " + e);
                    }
                }
            });
        }

        @Override
        public Location getFixedSpawnLocation(World world, Random random) {
            if (spawn == null) {
                return null;
            }
            Loaded t = await(spawn[0] >> 9, spawn[1] >> 9);
            return t == null ? null : new Location(world, spawn[0] + 0.5, top(t, spawn[0], spawn[1]) + 1, spawn[1] + 0.5);
        }
    }

    private interface SetBiome {
        void set(int x, int y, int z, Biome biome);
    }

    private static void biomes(Loaded t, Tile.Section s, int cx, int cz, int min, int max, SetBiome set) {
        for (int i = 0; i < 64; i++) {
            Biome b = t.biomes()[s.biomes()[i]];
            int y = s.y() * 16 + (i >> 4) * 4;
            if (b != Biome.PLAINS && y >= min && y < max) {
                set.set(cx * 16 + (i & 3) * 4, y, cz * 16 + ((i >> 2) & 3) * 4, b);
            }
        }
    }

    private static Structure structure(Tile.Chunk chunk) throws IOException {
        return Bukkit.getStructureManager().loadStructure(new ByteArrayInputStream(chunk.structure()));
    }

    /** The highest block of a column in the tile. */
    private int top(Loaded t, int x, int z) {
        int[] best = {0};
        try {
            for (Tile.Section s : t.tile().chunk((x >> 4) & 31, (z >> 4) & 31).sections()) {
                Tile.rows(s.runs(), (x0, x1, y, zz, id) -> {
                    if (zz == (z & 15) && x0 <= (x & 15) && (x & 15) < x1 && t.palette()[id].getMaterial().isSolid()) {
                        best[0] = Math.max(best[0], s.y() * 16 + y);
                    }
                });
            }
        } catch (IOException e) {
            getLogger().warning("Cannot find the ground at " + x + " " + z + ": " + e);
        }
        return best[0];
    }

    // ---------------------------------------------------------------- holding players

    private boolean ours(World world) {
        return world != null && world.getName().equals(worldName);
    }

    /** Whether everything the server would make around this place has its land. */
    private boolean safe(World world, Location at) {
        int reach = world.getViewDistance() + 3;
        int cx = at.getBlockX() >> 4;
        int cz = at.getBlockZ() >> 4;
        boolean safe = true;
        for (int rx = (cx - reach) >> 5; rx <= (cx + reach) >> 5; rx++) {
            for (int rz = (cz - reach) >> 5; rz <= (cz + reach) >> 5; rz++) {
                if (isReady(rx, rz)) {
                    continue;
                }
                need.add(key(rx, rz));
                // Land the server saved before needs no tile.
                for (int x = Math.max(cx - reach, rx << 5); safe && x <= Math.min(cx + reach, (rx << 5) + 31); x++) {
                    for (int z = Math.max(cz - reach, rz << 5); safe && z <= Math.min(cz + reach, (rz << 5) + 31); z++) {
                        safe = isSaved(world, x, z);
                    }
                }
            }
        }
        return safe;
    }

    private boolean isSaved(World world, int cx, int cz) {
        long k = key(cx, cz);
        if (holes.contains(k) && !filled.contains(k)) {
            return false;
        }
        if (saved.contains(k)) {
            return true;
        }
        if (!world.isChunkGenerated(cx, cz)) {
            return false;
        }
        saved.add(k);
        return true;
    }

    private void tell(Player player) {
        player.sendActionBar(Component.text("Arnis is still generating this way"));
    }

    @EventHandler(ignoreCancelled = true)
    public void onMove(PlayerMoveEvent e) {
        Location from = e.getFrom();
        Location to = e.getTo();
        if (e instanceof PlayerTeleportEvent || !ours(to.getWorld())
                || (from.getBlockX() >> 4 == to.getBlockX() >> 4 && from.getBlockZ() >> 4 == to.getBlockZ() >> 4)
                || safe(to.getWorld(), to)) {
            return;
        }
        Location back = from.clone();
        back.setYaw(to.getYaw());
        back.setPitch(to.getPitch());
        e.setTo(back);
        e.getPlayer().setVelocity(new Vector());
        tell(e.getPlayer());
    }

    @EventHandler(ignoreCancelled = true)
    public void onTeleport(PlayerTeleportEvent e) {
        Location to = e.getTo();
        if (ours(to.getWorld()) && !safe(to.getWorld(), to)) {
            e.setCancelled(true);
            tell(e.getPlayer());
        }
    }

    @EventHandler
    public void onVehicle(VehicleMoveEvent e) {
        Location to = e.getTo();
        Location from = e.getFrom();
        if (!ours(to.getWorld()) || (from.getBlockX() >> 4 == to.getBlockX() >> 4
                && from.getBlockZ() >> 4 == to.getBlockZ() >> 4) || safe(to.getWorld(), to)) {
            return;
        }
        List<Entity> riders = new ArrayList<>(e.getVehicle().getPassengers());
        if (riders.stream().noneMatch(r -> r instanceof Player)) {
            return;
        }
        e.getVehicle().eject();
        e.getVehicle().teleport(from);
        e.getVehicle().setVelocity(new Vector());
        for (Entity rider : riders) {
            e.getVehicle().addPassenger(rider);
            if (rider instanceof Player p) {
                tell(p);
            }
        }
    }

    @EventHandler
    public void onJoin(PlayerJoinEvent e) {
        Player p = e.getPlayer();
        if (!p.hasPlayedBefore() && spawn != null && ours(p.getWorld())) {
            jump(p, spawn[0], spawn[1]);
        }
    }

    private void jump(Player p, int x, int z) {
        World world = p.getWorld();
        world.getChunkAtAsync(x >> 4, z >> 4).thenAccept(chunk -> {
            if (p.isOnline()) {
                p.teleportAsync(new Location(world, x + 0.5, world.getHighestBlockYAt(x, z) + 1, z + 0.5,
                        p.getLocation().getYaw(), p.getLocation().getPitch()));
            }
        });
    }

    // ---------------------------------------------------------------- hand-over

    private void readHost() {
        File file = folder.resolve("host.json").toFile();
        if (!file.isFile()) {
            return;
        }
        // JSON is YAML, which the server can read.
        YamlConfiguration host = YamlConfiguration.loadConfiguration(file);
        List<Integer> at = host.getIntegerList("spawn");
        if (at.size() == 2) {
            spawn = new int[] {at.get(0), at.get(1)};
        }
        long packs = host.getLong("reload");
        if (packs != reloaded) {
            reloaded = packs;
            // New places for "Arnis Go".
            if (packs > 0) {
                Bukkit.reloadData();
            }
        }
        long id = host.getLong("teleport.id");
        if (id != jumped) {
            jumped = id;
            if (id > 0) {
                int x = (int) Math.floor(host.getDouble("teleport.x"));
                int z = (int) Math.floor(host.getDouble("teleport.z"));
                for (Player p : Bukkit.getOnlinePlayers()) {
                    if (ours(p.getWorld())) {
                        jump(p, x, z);
                    }
                }
            }
        }
    }

    /** Writes where the players are and which regions are waited for. */
    private void report() {
        if (folder == null) {
            return;
        }
        // Arnis asks a server it lost track of to save and stop.
        File stop = folder.resolve("stop").toFile();
        if (stop.isFile() && stop.delete()) {
            getLogger().info("Arnis asked this server to stop.");
            getServer().shutdown();
            return;
        }
        readHost();
        World world = Bukkit.getWorld(worldName);
        StringBuilder out = new StringBuilder("{\"view\":")
                .append(world == null ? 10 : world.getViewDistance()).append(",\"players\":[");
        String comma = "";
        for (Player p : Bukkit.getOnlinePlayers()) {
            Location at = p.getLocation();
            out.append(comma).append("{\"name\":\"").append(p.getName().replace("\\", "").replace("\"", ""))
                    .append("\",\"x\":").append(at.getX()).append(",\"z\":").append(at.getZ())
                    .append(",\"here\":").append(ours(at.getWorld())).append('}');
            comma = ",";
        }
        out.append("],\"need\":[");
        comma = "";
        for (long k : need) {
            if (isReady(keyX(k), keyZ(k))) {
                continue;
            }
            out.append(comma).append('[').append(keyX(k)).append(',').append(keyZ(k)).append(']');
            comma = ",";
        }
        // Off the server thread: on a busy disk the rename alone can take seconds.
        if (stateBusy.compareAndSet(false, true)) {
            Path file = folder.resolve("state.json");
            String text = out.append("]}").toString();
            Bukkit.getScheduler().runTaskAsynchronously(this, () -> {
                replace(file, text);
                stateBusy.set(false);
            });
        }
    }

    /** Fills loaded placeholder chunks whose tile has arrived, one at a time. */
    private void repair() {
        World world = worldName == null ? null : Bukkit.getWorld(worldName);
        if (world == null) {
            return;
        }
        for (long k : holes) {
            if (filled.contains(k)) {
                continue;
            }
            int cx = keyX(k);
            int cz = keyZ(k);
            if (!world.isChunkLoaded(cx, cz)) {
                if (!isReady(cx >> 5, cz >> 5)) {
                    need.add(key(cx >> 5, cz >> 5));
                }
                continue;
            }
            // No marker: an earlier run filled it and the server saved that.
            if (world.getBlockAt(cx * 16, world.getMinHeight(), cz * 16).getType() != Material.BARRIER) {
                holes.remove(k);
                writeHoles();
                return;
            }
            Loaded t = tile(cx >> 5, cz >> 5);
            if (t == null) {
                need.add(key(cx >> 5, cz >> 5));
                continue;
            }
            try {
                // The list on disk keeps it: a crash before the next save leaves the marker.
                fill(world, t, cx, cz);
                filled.add(k);
            } catch (IOException e) {
                getLogger().warning("Chunk " + cx + " " + cz + " cannot be filled in: " + e);
            }
            return;
        }
    }

    private void fill(World world, Loaded t, int cx, int cz) throws IOException {
        int min = world.getMinHeight();
        int max = world.getMaxHeight();
        for (int x = 0; x < 16; x++) {
            for (int z = 0; z < 16; z++) {
                world.getBlockAt(cx * 16 + x, min, cz * 16 + z).setType(Material.AIR, false);
            }
        }
        Tile.Chunk chunk = t.tile().chunk(cx & 31, cz & 31);
        for (Tile.Section s : chunk.sections()) {
            int base = s.y() * 16;
            if (base < min || base >= max) {
                continue;
            }
            Tile.rows(s.runs(), (x0, x1, y, z, id) -> {
                for (int x = x0; x < x1; x++) {
                    world.getBlockAt(cx * 16 + x, base + y, cz * 16 + z).setBlockData(t.palette()[id], false);
                }
            });
            biomes(t, s, cx, cz, min, max, world::setBiome);
        }
        if (chunk.structure() != null) {
            structure(chunk).place(new Location(world, cx * 16, chunk.base(), cz * 16), true,
                    StructureRotation.NONE, Mirror.NONE, 0, 1f, new Random());
        }
        world.refreshChunk(cx, cz);
    }

    private int tidyAt;
    private int tidied;

    /**
     * Removes the tile of a region the server has saved all of. Asking whether a chunk was made
     * can read it from disk on this thread, so a region is looked at a few chunks at a time.
     */
    private void tidy() {
        World world = worldName == null ? null : Bukkit.getWorld(worldName);
        if (world == null) {
            return;
        }
        String[] names = folder.resolve("tiles").toFile().list((dir, n) -> n.endsWith(".alt"));
        if (names == null || names.length == 0) {
            return;
        }
        Arrays.sort(names);
        String[] p = names[Math.floorMod(tidyAt, names.length)].split("\\.");
        int rx = Integer.parseInt(p[1]);
        int rz = Integer.parseInt(p[2]);
        // With none of it loaded, what counts as made is what is on disk.
        for (int n = 0; n < 16 && tidied < 1024; n++, tidied++) {
            int x = (rx << 5) + (tidied >> 5);
            int z = (rz << 5) + (tidied & 31);
            if (world.isChunkLoaded(x, z) || holes.contains(key(x, z)) || !world.isChunkGenerated(x, z)) {
                tidyAt++;
                tidied = 0;
                return;
            }
        }
        if (tidied < 1024) {
            return;
        }
        tidyAt++;
        tidied = 0;
        // Loaded again while the rest was looked at.
        for (int i = 0; i < 1024; i++) {
            if (world.isChunkLoaded((rx << 5) + (i >> 5), (rz << 5) + (i & 31))) {
                return;
            }
        }
        try {
            Files.writeString(file(rx, rz, "done"), "");
            Files.delete(file(rx, rz, "alt"));
            synchronized (tiles) {
                tiles.remove(key(rx, rz));
            }
        } catch (IOException e) {
            getLogger().warning("Cannot remove the saved tile " + rx + " " + rz + ": " + e.getMessage());
        }
    }
}
