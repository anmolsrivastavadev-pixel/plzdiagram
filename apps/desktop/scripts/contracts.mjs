import { mkdir, writeFile } from "node:fs/promises";
import { compileFromFile } from "json-schema-to-typescript";

const tupleBounds = /^ *\/\*\*\n +\* @minItems (\d+)\n +\* @maxItems \1\n +\*\/\n/gm;

await mkdir("src/generated", { recursive: true });
for (const name of ["spec", "layout"]) {
  const types = await compileFromFile(`../../schemas/${name}.schema.json`, {
    unknownAny: true,
    bannerComment: "",
  });
  await writeFile(`src/generated/${name}.ts`, types.replace(tupleBounds, ""));
}
