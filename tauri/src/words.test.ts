import { expect, test } from "bun:test";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

const root = join(import.meta.dir, "..");
const places = [
  { folder: "src", files: /(?<!\.test)\.tsx?$/ },
  { folder: "core/src", files: /\.rs$/ },
  { folder: "src-tauri/src", files: /\.rs$/ },
];

test("no screen of the app says sessão or speaks of games", () => {
  const read: string[] = [];
  const said: string[] = [];
  for (const { folder, files } of places) {
    for (const name of readdirSync(join(root, folder), { recursive: true, encoding: "utf8" })) {
      if (!files.test(name)) continue;
      read.push(name);
      const text = readFileSync(join(root, folder, name), "utf8");
      if (
        /sess(ão|ões)|nenhumo|agentes? inválidas?|modo (jogo|código)|\bjog(o|os|a|ar|ando)\b|gamecontroller/iu.test(
          text,
        )
      )
        said.push(join(folder, name));
    }
  }
  expect(read.length).toBeGreaterThan(80);
  expect(said).toEqual([]);
});
