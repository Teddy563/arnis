#!/usr/bin/env python3
"""The map under the 3D preview lies on the ground, under the blocks, and the compass turns it north.

  tools/preview3d_serve.py PACKS_DIR 8937 &
  tools/preview3d_test_map.py [URL]            needs playwright (chromium) and pillow; CHROME_ARGS for a graphics card,
                                               DATA_URL to read the packs from elsewhere than the server's /data/

Three street crossings of Sibiu: where the map picture's sheet puts each on screen and where the block land does,
at yaw 0 and 90, straight down and tilted to 40; and the map beside the blocks must change when the view turns.
"""
import asyncio, io, math, os, sys
from PIL import Image, ImageChops, ImageStat
from playwright.async_api import async_playwright

URL = sys.argv[1] if len(sys.argv) > 1 else "http://127.0.0.1:8937"
CROSSINGS = [(45.796999, 24.150096), (45.796745, 24.153062), (45.795985, 24.151308)]
MIDDLE, RECT = (45.7967, 24.1520), "[[45.7956,24.1504],[45.7978,24.1536]]"
INIT = "try{for(const [k,v] of [['arnis-tour','done'],['selectedTileTheme','osm'],['arnis-globe-start','1'],['telemetry-consent','false']])localStorage.setItem(k,v)}catch(e){}"
# screen distance, in pixels, between a point of the drawn map sheet and the same point of the block land
ERRORS = """(points) => points.map(([lat, lon]) => {
  const p = window.__preview, cv = document.querySelector('canvas');
  const screen = (x, y, z) => { const v = p.camera.position.clone().set(x - p.anchor.x, y, z - p.anchor.z).applyMatrix4(p.camera.matrixWorldInverse).applyMatrix4(p.camera.projectionMatrix); return [(v.x + 1) / 2 * cv.clientWidth, (1 - v.y) / 2 * cv.clientHeight]; };
  let best = null;
  for (const [url, m] of p.map || []) {
    const [z, tx, ty] = url.match(/(\\d+)\\/(\\d+)\\/(\\d+)\\.png/).slice(1).map(Number), n = 2 ** z;
    const u = (lon + 180) / 360 * n - tx, v = (1 - Math.asinh(Math.tan(lat * Math.PI / 180)) / Math.PI) / 2 * n - ty;
    if (u >= 0 && u < 1 && v >= 0 && v < 1 && m.parent && m.visible && m.material.map && (!best || z > best.z)) best = { z, m, u, v };
  }
  if (!best) return 1e9;   // no map picture drawn there at all
  const a = best.m.geometry.attributes.position, G = Math.round(Math.sqrt(a.count)) - 1;
  const i = Math.floor(best.u * G), j = Math.floor(best.v * G), fu = best.u * G - i, fv = best.v * G - j;
  const at = (k, f) => [[0, 0], [1, 0], [0, 1], [1, 1]].reduce((s, [di, dj]) => s + f((j + dj) * (G + 1) + i + di) * (di ? fu : 1 - fu) * (dj ? fv : 1 - fv), 0);
  const map = screen(at(0, (n) => a.getX(n)) + p.anchor.x, at(0, (n) => a.getY(n)), at(0, (n) => a.getZ(n)) + p.anchor.z);
  const [x, z] = p.toBlock(lat, lon), street = p.lod.street(x, z), land = screen(x, street === null ? p.level : street + 1, z);
  return Math.hypot(map[0] - land[0], map[1] - land[1]);
})"""


async def main():
    bad = []
    async with async_playwright() as p:
        b = await p.chromium.launch(args=os.environ.get("CHROME_ARGS", "").split())
        page = await b.new_page(viewport={"width": 1280, "height": 720})
        if os.environ.get("DATA_URL"):   # no local copy of the packs: read them from here (CHROME_ARGS=--disable-web-security)
            body = f"export const DATA = '{os.environ['DATA_URL']}'; export const ONLINE = '';"
            await page.context.route("**/preview3d/config.js", lambda route: route.fulfill(body=body, content_type="text/javascript"))
        await page.add_init_script(INIT)
        await page.goto(URL + "/index.html")
        await page.wait_for_timeout(3500)
        frame = next(f for f in page.frames if "maps.html" in f.url)
        for q in (page.get_by_text("No thanks"), frame.get_by_text("No thanks")):
            if await q.count() and await q.first.is_visible():
                await q.first.click()
        await frame.evaluate(f"map.setView([{MIDDLE[0]},{MIDDLE[1]}],17,{{animate:false}})")
        await page.wait_for_timeout(600)
        await frame.evaluate(f"map.fire('draw:created',{{layer:L.rectangle({RECT}),layerType:'rectangle'}})")
        await page.wait_for_timeout(1500)
        await frame.locator(".leaflet-draw-draw-preview3d").click()
        await frame.wait_for_function("map.getContainer().classList.contains('preview3d-on')", timeout=120000)
        view = next(f for f in page.frames if "preview3d/index.html" in f.url)
        await view.wait_for_function("__preview.core().every(t => __preview.arrived().includes(t.tx + ',' + t.tz)) && __preview.pool.idle && __preview.groundReady", timeout=150000)
        await page.wait_for_timeout(2000)
        if await frame.evaluate("getComputedStyle(document.querySelector('.leaflet-tile-pane')).visibility") != "hidden":
            bad.append("the flat map still shows behind the 3D one")
        here = await frame.evaluate("({lat: map.getCenter().lat, lon: map.getCenter().lng, zoom: map.getZoom()})")
        for pitch in (90, 40):
            shots = []
            for yaw in (0, 90):
                await view.evaluate("(o) => __preview.set(o)", {**here, "yaw": yaw, "pitch": pitch, "shift": [0, 0]})
                await page.wait_for_timeout(2500)
                errors = await view.evaluate(ERRORS, CROSSINGS)
                print(f"yaw {yaw} pitch {pitch}: crossings off by", [round(e, 2) for e in errors], "px")
                if max(errors) >= 3:
                    bad.append(f"yaw {yaw} pitch {pitch}: {max(errors):.1f} px")
                # the lower right corner: map only, no blocks
                shots.append(Image.open(io.BytesIO(await page.screenshot(clip={"x": 980, "y": 520, "width": 240, "height": 140}))).convert("RGB"))
            change = sum(ImageStat.Stat(ImageChops.difference(*shots)).mean) / 3
            print(f"pitch {pitch}: the map beside the blocks changed by {change:.1f} between yaw 0 and 90")
            if change < 3:
                bad.append(f"pitch {pitch}: a still map behind a turning view")

        # the compass: from yaw 90, one press to north (tilt, middle, zoom kept), a second straight down
        state = "({yaw: __preview.view.yaw, pitch: __preview.view.pitch, zoom: __preview.view.zoom, x: __preview.view.x, z: __preview.view.z})"
        for _ in range(6):
            await frame.evaluate("document.dispatchEvent(new KeyboardEvent('keydown', {key: 'e'}))")
        await page.wait_for_timeout(800)
        a = await view.evaluate(state)
        compass = frame.locator(".leaflet-draw-draw-compass")
        await compass.click()
        await page.wait_for_timeout(1200)
        n = await view.evaluate(state)
        kept = abs(n["pitch"] - a["pitch"]) < 0.1 and abs(n["zoom"] - a["zoom"]) < 0.01 and math.hypot(n["x"] - a["x"], n["z"] - a["z"]) < 1
        if not (round(a["yaw"]) % 360 == 90 and abs(n["yaw"]) < 0.5 and kept and await compass.is_visible()):
            bad.append(f"compass to north: {a} -> {n}")
        await compass.press("Enter")
        await page.wait_for_timeout(1200)
        d = await view.evaluate(state)
        if not (abs(d["pitch"] - 90) < 0.1 and abs(d["yaw"]) < 0.5):
            bad.append(f"compass, second press: {d}")
        await b.close()
    print("FAIL: " + "; ".join(bad) if bad else "OK")
    sys.exit(bool(bad))


asyncio.run(main())
