import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { asksToOpen, OpensQuestion } from "./OpensAtLogin.tsx";

test("the question comes once, with a computer joined and nothing chosen before", () => {
  const joined = [{ waiting: false }];
  const never = { opensWithWindows: null };
  expect(asksToOpen(joined, never, false)).toBe(true);
  expect(asksToOpen(joined, { opensWithWindows: true }, false)).toBe(false);
  expect(asksToOpen(joined, { opensWithWindows: false }, false)).toBe(false);
  expect(asksToOpen(joined, null, false)).toBe(false);
  expect(asksToOpen(joined, never, true)).toBe(false);
  expect(asksToOpen([{ waiting: true }], never, false)).toBe(false);
  expect(asksToOpen([], never, false)).toBe(false);
});

test("a refusal by Windows is told next to the two answers", () => {
  const drawn = renderToStaticMarkup(
    <OpensQuestion problem="Não deu." isSaving={false} onYes={() => {}} onNo={() => {}} />,
  );
  expect(drawn).toContain("Não deu.");
  expect(drawn).toContain("Abrir com o Windows");
  expect(drawn).toContain("Agora não");
});
