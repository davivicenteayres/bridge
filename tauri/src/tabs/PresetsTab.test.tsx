import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { demo } from "../demo.ts";
import { PresetsTab } from "./PresetsTab.tsx";

test("the demo presets mark the ones that act alone with the bolt symbol, named for the screen reader", () => {
  const page = renderToStaticMarkup(<PresetsTab demo={demo} />);
  expect(page).toContain(
    '<span class="pill orange" role="img" title="Age sem pedir confirmação" aria-label="Age sem pedir confirmação"><svg class="symbol-icon boltFill"',
  );
  expect(page).not.toMatch(/[⚡🔒＋]/u);
});
