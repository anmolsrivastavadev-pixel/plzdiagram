import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import Ajv2020 from "ajv/dist/2020.js";

const read = (path) => JSON.parse(readFileSync(`../../${path}`, "utf8"));

test("input shape is separate from connectivity checks", () => {
  const accepts = new Ajv2020().compile(read("schemas/spec.schema.json"));
  assert.ok(accepts(read("examples/hello.json")));
  assert.ok(accepts(read("tests/contracts/issues.json")));
  assert.ok(!accepts({ domain: "flowchart" }));
});

test("2D and 3D layouts require consistent coordinate dimensions", () => {
  const accepts = new Ajv2020().compile(read("schemas/layout.schema.json"));
  assert.ok(accepts(read("tests/contracts/plane.json")));
  assert.ok(accepts(read("tests/contracts/space.json")));
  assert.ok(!accepts(read("tests/contracts/invalid.json")));
});

test("generated layouts keep tuple dimensions without copying schema docs", () => {
  const layout = readFileSync("src/generated/layout.ts", "utf8");
  const scene = read("schemas/layout.schema.json").$defs.Scene;
  assert.ok(scene.description && !layout.includes(scene.description));
  assert.doesNotMatch(layout, /@(?:min|max)Items/);
  assert.match(layout, /min: \[number, number\];/);
  assert.match(layout, /min: \[number, number, number\];/);
});
