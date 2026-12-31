#!/usr/bin/env python3
"""Keeps the Infinite City ahead of the players on a server.

A region of the city depends only on the seed, so it is built in a staging world of its own
and its file moved into the server's world, which never sees a half-written one. Only regions
the server does not have yet are added; keep them further off than the server's view distance.

  follow:  infinite_city_follow.py --arnis ARNIS --seed N --region-dir SERVER/world/region
             --staging DIR --rcon-port 25575 --rcon-password-file FILE
  dry run: ... --walk 3000   (no server: a player sprints that far east from 0, 0 in real time)
"""
import argparse, math, os, pathlib, shutil, socket, struct, subprocess, sys, time

SPRINT = 5.612  # blocks a second

def wanted(x, z, radius):
    """Region numbers within `radius` blocks of x, z, nearest first."""
    span = lambda v: range(math.floor((v - radius) / 512), math.floor((v + radius) / 512) + 1)
    near = lambda r, v: max(r * 512 - v, 0, v - (r * 512 + 511))
    cells = [(near(rx, x) ** 2 + near(rz, z) ** 2, rx, rz) for rx in span(x) for rz in span(z)]
    return [(rx, rz) for d, rx, rz in sorted(cells) if d <= radius * radius]

def build(a, rx, rz):
    name = f"r.{rx}.{rz}.mca"
    target = pathlib.Path(a.region_dir) / name
    if target.exists():
        return None
    started = time.time()
    x, z = rx * 512, rz * 512
    subprocess.run([a.arnis, "--infinite-city", f"--seed={a.seed}", f"--anomalies={a.anomalies}", f"--sky={a.sky}",
                    f"--output-dir={a.staging}", "--world-name=staging", f"--threads={a.threads}",
                    f"--city-area={x},{z},{x + 511},{z + 511}"], check=True, stdout=subprocess.DEVNULL)
    # Should a version keep entities in files of their own, they go first; the region marks it done.
    for kind, dest in (("entities", pathlib.Path(a.region_dir).parent / "entities"), ("region", target.parent)):
        source = pathlib.Path(a.staging) / "staging" / kind / name
        if source.exists():
            os.makedirs(dest, exist_ok=True)
            part = (dest / name).with_suffix(".part")
            shutil.copyfile(source, part)
            os.replace(part, dest / name)
    return time.time() - started

class Rcon:
    def __init__(self, port, password):
        self.s = socket.create_connection(("127.0.0.1", port), 10)
        if self.send(3, password)[0] == -1:
            raise SystemExit("RCON refused the password")

    def send(self, kind, text):
        body = struct.pack("<ii", 1, kind) + text.encode() + b"\0\0"
        self.s.sendall(struct.pack("<i", len(body)) + body)
        head = self.s.recv(4, socket.MSG_WAITALL)
        data = self.s.recv(struct.unpack("<i", head)[0], socket.MSG_WAITALL)
        return struct.unpack("<i", data[:4])[0], data[8:-2].decode(errors="replace")

    def positions(self):
        """(x, z) of every player online."""
        names = self.send(2, "list")[1].partition(":")[2]
        for name in filter(None, (n.strip() for n in names.split(","))):
            pos = self.send(2, f"data get entity {name} Pos")[1]
            if "[" in pos:
                x, _, z = (float(v.strip(" d")) for v in pos[pos.index("[") + 1:pos.index("]")].split(","))
                yield x, z

def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    p.add_argument("--arnis", required=True)
    p.add_argument("--seed", type=int, required=True)
    p.add_argument("--region-dir", required=True)
    p.add_argument("--staging", required=True)
    p.add_argument("--anomalies", default="normal")
    p.add_argument("--sky", default="haze")
    p.add_argument("--threads", type=int, default=4)
    p.add_argument("--radius", type=int, default=768, help="blocks around each player kept ready")
    p.add_argument("--rcon-port", type=int, default=25575)
    p.add_argument("--rcon-password-file")
    p.add_argument("--walk", type=int, help="simulate a sprinting player for this many blocks")
    a = p.parse_args()
    os.makedirs(a.region_dir, exist_ok=True)
    os.makedirs(a.staging, exist_ok=True)

    if a.walk:
        for rx, rz in wanted(0, 0, a.radius):
            build(a, rx, rz)
        start, times, gaps, margin = time.time(), [], 0, math.inf
        while (x := (time.time() - start) * SPRINT) <= a.walk:
            missing = [r for r in wanted(x, 0, a.radius) if not (pathlib.Path(a.region_dir) / f"r.{r[0]}.{r[1]}.mca").exists()]
            # how far the nearest unbuilt region is from the player
            for rx, rz in missing:
                margin = min(margin, math.hypot(max(rx * 512 - x, 0, x - rx * 512 - 511), max(rz * 512, 0, -rz * 512 - 511)))
            gaps += any(rx * 512 <= x <= rx * 512 + 511 and rz == 0 for rx, rz in missing)
            if missing:
                took = build(a, *missing[0])
                if took:
                    times.append(took)
                    print(f"x={x:.0f}: region {missing[0]} in {took:.1f} s", flush=True)
            else:
                time.sleep(1)
        print(f"walked {a.walk} blocks: {len(times)} regions, mean {sum(times) / max(1, len(times)):.1f} s, "
              f"slowest {max(times, default=0):.1f} s, times inside an unbuilt region {gaps}, "
              f"nearest unbuilt ground ever {margin:.0f} blocks")
        return

    if not a.rcon_password_file:
        sys.exit("--rcon-password-file or --walk")
    rcon = Rcon(a.rcon_port, pathlib.Path(a.rcon_password_file).read_text().strip())
    while True:
        for x, z in list(rcon.positions()):
            for r in wanted(x, z, a.radius):
                took = build(a, *r)
                if took:
                    print(f"region {r} in {took:.1f} s", flush=True)
                    break  # look where the players are now before the next one
        time.sleep(1)

if __name__ == "__main__":
    main()
