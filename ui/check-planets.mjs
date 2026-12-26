// Checks the planet generator (src/planet/geometry.ts) without a window: every
// family and seed gives bounded ground, dry landmarks that keep apart, and the
// same world each time. Run by `npm run build`.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { createServer } from "vite";

const vite = await createServer({ root: import.meta.dirname, configFile: false, appType: "custom", logLevel: "error", server: { middlewareMode: true, ws: false, watch: null }, optimizeDeps: { noDiscovery: true } });
try {
  const { makeLand, painter, direction, angle, STAGES, LANDMARKS, SITE } = await vite.ssrLoadModule("/src/planet/geometry.ts");
  const { FAMILIES, ROCK } = await vite.ssrLoadModule("/src/planet/families.ts");
  const { stream } = await vite.ssrLoadModule("/src/planet/seed.ts");
  const seeds = Array.from({ length: 12 }, (_, i) => createHash("sha256").update(`check ${i}`).digest("hex").slice(0, 16));
  assert.equal(Object.keys(FAMILIES).length, 7);
  const drawn = new Set();
  for (const family of Object.keys(FAMILIES))
    for (const seed of seeds) {
      const [land, again] = [makeLand(seed, family), makeLand(seed, family)];
      const at = `${family} ${seed}`;
      assert.equal(land.sites.length, LANDMARKS.length);
      land.sites.forEach((s, i) => {
        assert.deepEqual(s, again.sites[i], `${at}: a landmark moved`);
        assert.ok(land.height(s) > land.sea + 0.01, `${at}: ${LANDMARKS[i]} is under water`);
        for (const t of land.sites.slice(i + 1)) assert.ok(angle(s, t) > SITE * 4, `${at}: landmarks too close`);
      });
      const paint = painter(land, ROCK, [0.5, 0.4, 0.3]);
      const r = stream(seed, "check");
      const heights = [];
      for (let i = 0; i < 250; i++) {
        const d = direction(r);
        const h = land.height(d);
        assert.ok(Number.isFinite(h) && Math.abs(h) < 0.12, `${at}: height ${h}`);
        assert.equal(h, again.height(d));
        assert.ok(Math.abs(land.crater(d)) <= 1.0001);
        for (const { life } of Object.values(STAGES)) for (const c of paint(d, h, life)) assert.ok(c >= 0 && c < 1.6, `${at}: color ${c}`);
        heights.push(h.toFixed(6));
      }
      drawn.add(heights.join());
    }
  assert.equal(drawn.size, 7 * seeds.length, "two seeds gave the same land");
  // Later stages take nothing away.
  const order = ["undiscovered", "explored", "developing", "mastered"].map((s) => STAGES[s]);
  for (let i = 1; i < 4; i++) for (const k of ["life", "towns", "plants", "roads", "lights"]) assert.ok(order[i][k] >= order[i - 1][k], k);
  // Another number here redraws every reader's worlds: raise GENERATOR_VERSION in planet.rs with it.
  const land = makeLand("0123456789abcdef", "organic");
  const print = createHash("sha256").update(JSON.stringify(land.sites.flat().map((x) => x.toFixed(6)))).digest("hex").slice(0, 12);
  assert.equal(print, "201883fac4a6", "generator version 1 draws another world than before");
  console.log("planets ok");
} finally {
  await vite.close();
}
