#!/usr/bin/env python3
"""Writes latest.json, the index of the Mini Earth data, from ROOT/v*/<size>/data/manifest.json.

  tools/mini_index.py ROOT --changes "v2: new shores" [--min-generator 3.6.0] [--maps v1]

Keeps what an older latest.json said about versions already listed. Uploads nothing.
"""
import argparse, hashlib, json, pathlib, re

p = argparse.ArgumentParser(description=__doc__.split("\n")[0])
p.add_argument("root", type=pathlib.Path)
p.add_argument("--changes", default="First version.", help="what changed in the newest version")
p.add_argument("--min-generator", default="3.6.0", help="least generator for the newest version")
p.add_argument("--maps", help="version folder that holds the window's maps, if not the data's own")
a = p.parse_args()

out = a.root / "latest.json"
old = json.loads(out.read_text()) if out.exists() else {}
old = old.get("versions", {}) if old.get("index") == 1 else {}
folders = sorted((d for d in a.root.iterdir() if re.fullmatch(r"v\d+", d.name)), key=lambda d: int(d.name[1:]))
assert folders, f"no v1, v2 ... folder in {a.root}"
versions = {}
for folder in folders:
    newest = folder == folders[-1]
    sizes, dates = {}, []
    for size in ("1000", "500", "100"):
        path = folder / size / "data" / "manifest.json"
        if not path.exists():
            continue
        raw = path.read_bytes()
        m = json.loads(raw)
        assert m["scale"] == int(size) and f"v{m['version']}" == folder.name, f"{path}: says 1:{m['scale']} v{m['version']}"
        dates.append(m["date"])
        sizes[size] = {
            "data": f"{folder.name}/{size}/data/",
            "map": f"{(a.maps if newest and a.maps else folder.name)}/{size}/map/",
            "bytes": sum(f["bytes"] for f in m["files"].values()),
            "manifest_sha256": hashlib.sha256(raw).hexdigest(),
            "heights": ["normal", "tall"] if "heights-vanilla.pmtiles" in m["files"] else ["tall"],
        }
    kept = old.get(folder.name, {})
    versions[folder.name] = {
        "date": max(dates),
        "min_generator": a.min_generator if newest else kept.get("min_generator", a.min_generator),
        "changes": a.changes if newest else kept.get("changes", ""),
        "sizes": sizes,
    }
out.write_text(json.dumps({"index": 1, "latest": folders[-1].name, "versions": versions}, indent=1) + "\n")
print(f"{out}: {', '.join(versions)}, newest {folders[-1].name}")
