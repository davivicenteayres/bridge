import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";

const script = readFileSync(new URL("../../core/src/frame/own-frame.js", import.meta.url), "utf8");

type Root = { dataset: Record<string, string> };

function run(root: Root | null) {
  const doc = {
    documentElement: root,
    waiting: [] as Array<() => unknown>,
    addEventListener(name: string, step: () => unknown) {
      if (name === "readystatechange") this.waiting.push(step);
    },
  };
  new Function("document", script)(doc);
  return doc;
}

test("the app's script marks the page for its own title bar", () => {
  const root: Root = { dataset: {} };
  run(root);
  expect(root.dataset.frame).toBe("own");
});

test("before the HTML is parsed there is no root yet, and the mark waits for it", () => {
  const doc = run(null);
  expect(doc.waiting.length).toBe(1);
  const root: Root = { dataset: {} };
  doc.documentElement = root;
  doc.waiting[0]?.();
  expect(root.dataset.frame).toBe("own");
});
