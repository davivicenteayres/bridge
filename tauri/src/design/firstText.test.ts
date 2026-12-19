import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { firstText } from "./firstText.ts";

class FakeStyle {
  private readonly values = new Map<string, string>();
  setProperty(name: string, value: string): void {
    this.values.set(name, value);
  }
  removeProperty(name: string): void {
    this.values.delete(name);
  }
  getPropertyValue(name: string): string {
    return this.values.get(name) ?? "";
  }
  *[Symbol.iterator](): Iterator<string> {
    yield* this.values.keys();
  }
}

type FakeRoot = { style: FakeStyle; dataset: Record<string, string> };

function paint(sides: object, root: FakeRoot): void {
  const script = readFileSync(
    new URL("../../core/src/themes/first-paint.js", import.meta.url),
    "utf8",
  ).replace("__THEMES__", JSON.stringify(sides));
  const window = {
    matchMedia: () => ({ matches: false, addEventListener: () => undefined }),
  };
  const document = { documentElement: root, addEventListener: () => undefined };
  new Function("window", "document", script)(window, document);
}

function fakeRoot(): FakeRoot {
  return { style: new FakeStyle(), dataset: {} };
}

test("the first paint puts the text scale and the reduced motion on the page before React", () => {
  const root = fakeRoot();
  paint({ dark: null, light: null, scale: 1.45, motion: "reduzido" }, root);
  expect(root.style.getPropertyValue("--text-scale")).toBe("1.45");
  expect(root.dataset["motion"]).toBe("reduzido");
  expect(firstText(root)).toEqual({ scale: 1.45, motion: "reduzido" });
});

test("the default size and full motion leave the page as the tokens draw it", () => {
  const root = fakeRoot();
  root.style.setProperty("--text-scale", "1.27");
  root.dataset["motion"] = "reduzido";
  paint({ dark: null, light: null, scale: 1, motion: "completo" }, root);
  expect(root.style.getPropertyValue("--text-scale")).toBe("");
  expect(root.dataset["motion"]).toBeUndefined();
  expect(firstText(root)).toEqual({ scale: 1, motion: null });
});

test("a scale the page cannot read is said as 0, which the core calls unknown", () => {
  const root = fakeRoot();
  root.style.setProperty("--text-scale", "grande");
  expect(firstText(root)).toEqual({ scale: 0, motion: null });
});

test("the page says its first text right after its first theme", () => {
  const main = readFileSync(new URL("../main.tsx", import.meta.url), "utf8");
  const body = main.split("\n").filter((line) => line !== "" && !line.startsWith("import "));
  expect(body[1]).toBe("sayFirstText(firstText(document.documentElement));");
});
