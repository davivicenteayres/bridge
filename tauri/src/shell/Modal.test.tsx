import { expect, test } from "bun:test";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { renderToStaticMarkup } from "react-dom/server";
import { Modal } from "./Modal.tsx";

function screens(folder: string): string[] {
  return readdirSync(folder, { withFileTypes: true }).flatMap((entry) => {
    const path = join(folder, entry.name);
    if (entry.isDirectory()) return screens(path);
    return entry.name.endsWith(".tsx") && !entry.name.includes(".test.") ? [path] : [];
  });
}

test("every confirmation and sheet opens through the Modal, which goes to the body, so no glass card can trap it", () => {
  const source = fileURLToPath(new URL("..", import.meta.url));
  const outside = screens(source).filter(
    (path) =>
      !path.endsWith(join("shell", "Modal.tsx")) && readFileSync(path, "utf8").includes("<dialog"),
  );
  expect(outside).toEqual([]);
  const modal = readFileSync(new URL("./Modal.tsx", import.meta.url), "utf8");
  expect(modal).toContain("createPortal(element, document.body)");
  expect(modal).toContain("showModal()");
});

test("with no page around, the Modal draws the dialog in place, with the class it was given", () => {
  const html = renderToStaticMarkup(
    <Modal className="ask-dialog sheet-dialog" onCancel={() => undefined}>
      <p>Parar a sessão side-project-b1?</p>
    </Modal>,
  );
  expect(html).toBe(
    '<dialog class="ask-dialog sheet-dialog"><p>Parar a sessão side-project-b1?</p></dialog>',
  );
  expect(renderToStaticMarkup(<Modal onCancel={() => undefined}>x</Modal>)).toBe(
    '<dialog class="ask-dialog">x</dialog>',
  );
});
