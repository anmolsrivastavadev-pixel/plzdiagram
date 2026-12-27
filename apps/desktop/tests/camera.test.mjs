import assert from "node:assert/strict";
import test from "node:test";
import { contains, fit, lookAt, visible, zoom } from "../src/camera.ts";

const sheet = { x: -30, y: -44, width: 420, height: 150 };
const wide = { width: 840, height: 615 };
const narrow = { width: 440, height: 250 };
const near = (a, b) => assert.ok(Math.abs(a - b) < 1e-9, `${a} is not ${b}`);

test("fit shows the whole sheet with equal opposite margins", () => {
  for (const view of [wide, narrow, { width: 200, height: 900 }]) {
    const camera = fit(sheet, view);
    const box = visible(camera, view);
    assert.ok(contains(box, sheet));
    near(sheet.x - box.x, box.x + box.width - (sheet.x + sheet.width));
    near(sheet.y - box.y, box.y + box.height - (sheet.y + sheet.height));
    const margins = [(sheet.x - box.x) * camera.scale, (sheet.y - box.y) * camera.scale];
    near(Math.min(...margins), 24);
  }
});

test("zoom keeps the point under the pointer in place", () => {
  const before = fit(sheet, wide);
  const [dx, dy] = [90, -40];
  const after = zoom(before, sheet, before.scale * 3, dx, dy);
  near(after.x + dx / after.scale, before.x + dx / before.scale);
  near(after.y + dy / after.scale, before.y + dy / before.scale);
});

test("panning and zooming never lose the sheet", () => {
  const camera = lookAt(fit(sheet, wide), sheet, 1e6, -1e6);
  assert.deepEqual([camera.x, camera.y], [390, -44]);
  const zoomed = zoom(camera, sheet, camera.scale / 9, 5000, 5000);
  assert.ok(zoomed.x >= -30 && zoomed.x <= 390 && zoomed.y >= -44 && zoomed.y <= 106);
});

test("contains needs every edge inside", () => {
  assert.ok(contains(sheet, sheet));
  assert.ok(!contains(sheet, { ...sheet, x: -31 }));
  assert.ok(!contains(sheet, { ...sheet, height: 151 }));
});
