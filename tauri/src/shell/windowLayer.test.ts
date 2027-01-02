import { expect, test } from "bun:test";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { layerStack } from "./windowLayer.ts";

function screens(folder: string): string[] {
  return readdirSync(folder, { withFileTypes: true }).flatMap((entry) => {
    const path = join(folder, entry.name);
    if (entry.isDirectory()) return screens(path);
    return /\.tsx?$/.test(entry.name) && !entry.name.includes(".test.") ? [path] : [];
  });
}

test("the window buttons go to the newest open layer, and back to the tabs row when all close", () => {
  const layers = layerStack<string>();
  let told = 0;
  layers.subscribe(() => {
    told += 1;
  });
  expect(layers.top()).toBeNull();
  const closeCover = layers.cover("cover");
  const closeSheet = layers.cover("sheet");
  expect(layers.top()).toBe("sheet");
  closeCover();
  expect(layers.top()).toBe("sheet");
  closeSheet();
  expect(layers.top()).toBeNull();
  expect(told).toBe(4);
});

test("every layer that makes the rest of the page inert gives the window buttons a place", () => {
  const source = fileURLToPath(new URL("..", import.meta.url));
  const inerting = screens(source).filter((path) => {
    const code = readFileSync(path, "utf8");
    return code.includes("showModal(") || code.includes("inert={") || code.includes(".inert =");
  });
  expect(inerting.length).toBeGreaterThanOrEqual(2);
  // Elements that make only themselves inert, covering nothing: they need no window buttons.
  const selfOnly: Record<string, string> = {
    [join("presets", "warmScreen.tsx")]: "the hidden warm-up box under the body, never on screen",
    [join("design", "sheetMotion.ts")]: "the copy of a sheet already closed, which slides away",
  };
  const proof: Record<string, string> = {
    [join("presets", "warmScreen.tsx")]: "box.inert = true;",
    [join("design", "sheetMotion.ts")]: "ghost.inert = true;",
  };
  for (const file of Object.keys(selfOnly)) {
    expect(readFileSync(join(source, file), "utf8")).toContain(proof[file] ?? "");
  }
  const forgetful = inerting
    .filter((path) => !(path.slice(source.length) in selfOnly))
    .filter((path) => !readFileSync(path, "utf8").includes("coverLayer("));
  expect(forgetful).toEqual([]);
});

test("one place puts the window buttons on the page", () => {
  const source = fileURLToPath(new URL("..", import.meta.url));
  const drawing = screens(source).filter((path) =>
    readFileSync(path, "utf8").includes("<WindowButtons"),
  );
  expect(drawing.map((path) => path.slice(source.length))).toEqual([
    join("shell", "WindowButtons.tsx"),
  ]);
  const corner = readFileSync(new URL("./WindowButtons.tsx", import.meta.url), "utf8");
  expect(corner).toContain("createPortal(buttons, layer)");
});

test("a card over everything goes through the Modal, the only one that stays above an open sheet (T21912)", () => {
  const source = fileURLToPath(new URL("..", import.meta.url));
  const cover = readFileSync(new URL("./Cover.tsx", import.meta.url), "utf8");
  expect(cover).toContain('<Modal className="over"');
  const covering = screens(source).filter((path) =>
    readFileSync(path, "utf8").includes('className="over"'),
  );
  expect(covering.map((path) => path.slice(source.length))).toEqual([join("shell", "Cover.tsx")]);
});
