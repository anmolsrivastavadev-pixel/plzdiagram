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

test("electrical inputs require typed components and explicit pins", () => {
  const accepts = new Ajv2020().compile(read("schemas/spec.schema.json"));
  const spec = read("examples/electrical/meters.json");
  assert.ok(accepts(spec));
  spec.edges[0].from = "B1";
  assert.ok(!accepts(spec));
  spec.edges[0].from = "B1.pos";
  spec.nodes[4].props.across = ["R1"];
  assert.ok(accepts(spec)); // Only Rust traces the actual path.
  delete spec.nodes[4].props.across;
  assert.ok(!accepts(spec));
});
