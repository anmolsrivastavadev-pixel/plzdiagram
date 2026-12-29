import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

test("file and history buttons sit outside the JSON panel, which can be hidden", async () => {
  const source = await readFile(new URL("../src/main.ts", import.meta.url), "utf8");
  const start = source.indexOf('<section class="editor-panel"');
  assert.notEqual(start, -1);
  const panel = source.slice(start, source.indexOf("</section>", start));
  for (const id of ["new", "open", "save", "save-as", "revert", "undo", "redo"]) {
    const button = `<button id="${id}-button"`;
    assert.equal(source.split(button).length, 2, `${id}-button must exist once`);
    assert.ok(!panel.includes(button), `${id}-button must stay visible when the JSON panel is hidden`);
  }
});
