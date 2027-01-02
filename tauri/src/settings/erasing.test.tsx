import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { SettingsTab } from "../tabs/SettingsTab.tsx";
import { EraseAsk } from "./EraseCard.tsx";
import { eraseAsk, eraseTold } from "../words/erasing.ts";
import { buttons } from "../words/shared.ts";
import { goes, refusedLines, stays } from "./erasing.ts";

const nothing = () => undefined;

test("the question says what goes, what stays and that there is no way back", () => {
  const page = renderToStaticMarkup(
    <EraseAsk busy={false} refused={[]} onCancel={nothing} onErase={nothing} />,
  );
  for (const line of [...goes(), ...stays(), eraseAsk.warning()]) {
    expect(page).toContain(line);
  }
});

test("a refusal takes the place of the list, with every line of it", () => {
  const refused = ["O agente docs está mudando para: Mac.", "Nada foi apagado."];
  const page = renderToStaticMarkup(
    <EraseAsk busy={false} refused={refused} onCancel={nothing} onErase={nothing} />,
  );
  for (const line of refused) expect(page).toContain(line);
  expect(page).not.toContain(eraseAsk.warning());
  expect(page).toContain(buttons.again());
  expect(page).toContain(buttons.close());
  expect(page).not.toContain(buttons.cancel());
});

test("while it erases nobody presses anything again", () => {
  const page = renderToStaticMarkup(
    <EraseAsk busy refused={[]} onCancel={nothing} onErase={nothing} />,
  );
  expect(page.match(/disabled=""/g)?.length).toBe(2);
  expect(page).toContain(eraseAsk.busy());
});

test("an answer without words is still told", () => {
  expect(refusedLines(["a", 3, ""])).toEqual(["a"]);
  for (const odd of [undefined, "texto", [], [1]]) {
    expect(refusedLines(odd)).toEqual([eraseTold.notOpened()]);
  }
});

test("the card is the last one of the settings", () => {
  const page = renderToStaticMarkup(<SettingsTab here={{ state: "known", computer: "windows" }} />);
  const cards = [...page.matchAll(/aria-label="([^"]+)"/g)].map((it) => it[1]);
  expect(cards.at(-1)).toBe(eraseAsk.title());
  expect(page).toContain('id="erase"');
});
