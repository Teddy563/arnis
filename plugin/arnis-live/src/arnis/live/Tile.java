package arnis.live;

import java.io.BufferedInputStream;
import java.io.ByteArrayInputStream;
import java.io.DataInputStream;
import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import java.util.zip.InflaterInputStream;

/** One region's tile file, as written by Arnis (src/live/tile_pack.rs). No server classes here. */
public final class Tile {
    public static final int FORMAT = 1;

    /** A file this plugin cannot use; the message says why. */
    public static final class Unfit extends IOException {
        Unfit(String message) {
            super(message);
        }
    }

    public final int dataVersion;
    public final int rx;
    public final int rz;
    /** A structure holding one block per palette entry at (index, 0, 0). */
    public final byte[] palette;
    public final List<String> biomes = new ArrayList<>();
    private final byte[] file;
    private final int[] offset = new int[1024];
    private final int[] length = new int[1024];

    /** Runs of one section: (length, palette id) pairs over 4096 blocks in y, z, x order. */
    public record Section(int y, char[] runs, char[] biomes) {
    }

    public record Chunk(List<Section> sections, int base, byte[] structure) {
    }

    public Tile(byte[] file, int serverDataVersion) throws IOException {
        this.file = file;
        DataInputStream in = new DataInputStream(new ByteArrayInputStream(file));
        if (in.readInt() != 0x414C5654) {
            throw new Unfit("not an Arnis tile");
        }
        int format = in.readUnsignedShort();
        if (format != FORMAT) {
            throw new Unfit("tile format " + format + ", this plugin reads " + FORMAT
                    + ": use the plugin that came with this Arnis");
        }
        dataVersion = in.readInt();
        if (serverDataVersion > 0 && dataVersion > serverDataVersion) {
            throw new Unfit("tiles are Minecraft data version " + dataVersion + ", newer than this server's "
                    + serverDataVersion + ": update the server");
        }
        rx = in.readInt();
        rz = in.readInt();
        palette = new byte[in.readInt()];
        in.readFully(palette);
        int n = in.readUnsignedShort();
        for (int i = 0; i < n; i++) {
            biomes.add(in.readUTF());
        }
        for (int i = 0; i < 1024; i++) {
            offset[i] = in.readInt();
            length[i] = in.readInt();
        }
    }

    /** The chunk at (x, z) within the region, 0 to 31 each. */
    public Chunk chunk(int x, int z) throws IOException {
        int i = z * 32 + x;
        DataInputStream in = new DataInputStream(new BufferedInputStream(
                new InflaterInputStream(new ByteArrayInputStream(file, offset[i], length[i]))));
        int count = in.readUnsignedByte();
        List<Section> sections = new ArrayList<>(count);
        for (int s = 0; s < count; s++) {
            int y = in.readByte();
            char[] runs = new char[in.readUnsignedShort() * 2];
            for (int r = 0; r < runs.length; r++) {
                runs[r] = in.readChar();
            }
            char[] b = new char[64];
            for (int k = 0; k < 64; k++) {
                b[k] = in.readChar();
            }
            sections.add(new Section(y, runs, b));
        }
        int len = in.readInt();
        int base = 0;
        byte[] structure = null;
        if (len > 0) {
            base = in.readInt();
            structure = new byte[len];
            in.readFully(structure);
        }
        return new Chunk(sections, base, structure);
    }

    public interface Fill {
        /** A row of equal blocks along x, at section coordinates. */
        void row(int x0, int x1, int y, int z, int id);
    }

    /** Calls fill for every row of blocks that is not air (id 0). */
    public static void rows(char[] runs, Fill fill) {
        int at = 0;
        for (int r = 0; r < runs.length; r += 2) {
            int n = runs[r];
            int id = runs[r + 1];
            if (id == 0) {
                at += n;
                continue;
            }
            while (n > 0) {
                int x = at & 15;
                int step = Math.min(n, 16 - x);
                fill.row(x, x + step, at >> 8, (at >> 4) & 15, id);
                at += step;
                n -= step;
            }
        }
    }
}
