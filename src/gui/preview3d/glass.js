// One draw call for the glass and water of 4 x 4 squares instead of one a square (in a town nearly every square has
// windows). Done once everything is built; the picture is the same. The squares' own meshes go to a layer no camera sees.
import { BufferGeometry, BufferAttribute, Mesh } from './engine/vendor/three.module.min.js';
import { quadIndex } from './engine/explore/lod.js';

const HIDDEN = 30, SIZE = [3, 4, 1, 4], NAMES = ['position', 'aCol', 'aLay', 'aLit'], NORM = [false, true, false, false];
const groups = new Map();   // 'gx,gz' -> {of: the squares' meshes it holds, mesh}

const drop = (scene, key) => { const g = groups.get(key); scene.remove(g.mesh); g.mesh.geometry.dispose(); for (const m of g.of) m.layers.set(0); groups.delete(key); };

/** true when something changed (draw again) */
export function mergeGlass(lod, scene) {
  const by = new Map();
  for (const t of lod.tiles.values()) {
    if (t.d !== 0 || !t.wmesh || t.old || !t.wmesh.userData.a) continue;
    const key = (t.tx >> 2) + ',' + (t.tz >> 2);
    (by.get(key) || by.set(key, []).get(key)).push(t);
  }
  let changed = false;
  for (const [key, g] of groups) { const now = by.get(key); if (!now || now.length !== g.of.length || now.some((t, i) => t.wmesh !== g.of[i])) { drop(scene, key); changed = true; } }
  for (const [key, list] of by) {
    if (groups.has(key) || list.length < 2) continue;
    const nv = list.reduce((n, t) => n + t.wmesh.userData.a[0].length / 3, 0), geo = new BufferGeometry();
    const all = list[0].wmesh.userData.a.map((x, i) => new x.constructor(nv * SIZE[i]));
    let at = 0;
    for (const t of list) {
      const a = t.wmesh.userData.a, n = a[0].length / 3, dx = (t.tx & 3) * 1024, dz = (t.tz & 3) * 1024;   // 1/16 blocks
      a.forEach((x, i) => all[i].set(x, at * SIZE[i]));
      for (let v = at; v < at + n; v++) { all[0][v * 3] += dx; all[0][v * 3 + 2] += dz; }
      at += n;
    }
    all.forEach((x, i) => geo.setAttribute(NAMES[i], new BufferAttribute(x, SIZE[i], NORM[i])));
    quadIndex(geo, nv);
    const first = list[0].wmesh, mesh = new Mesh(geo, first.material);
    mesh.position.copy(first.position); mesh.position.x -= (list[0].tx & 3) * 64; mesh.position.z -= (list[0].tz & 3) * 64;
    mesh.frustumCulled = false; mesh.renderOrder = first.renderOrder;
    mesh.onBeforeRender = (r, sc, c, g, mat) => { mat.uniforms.uFade.value = 1; mat.uniformsNeedUpdate = true; };
    for (const t of list) t.wmesh.layers.set(HIDDEN);
    scene.add(mesh); groups.set(key, { of: list.map((t) => t.wmesh), mesh }); changed = true;
  }
  return changed;
}
