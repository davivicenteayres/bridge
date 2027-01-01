import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import shared from "../../../Tests/shared/erasing.json" with { type: "json" };
import { SettingsTab } from "../tabs/SettingsTab.tsx";
import { EraseAsk } from "./EraseCard.tsx";
import { eraseTexts, refusedLines } from "./erasing.ts";

const nothing = () => undefined;

test("the words are the ones of the Mac", () => {
  expect(JSON.parse(JSON.stringify(eraseTexts))).toEqual(shared);
});

test("the question says what goes, what stays and that there is no way back", () => {
  const page = renderToStaticMarkup(
    <EraseAsk busy={false} refused={[]} onCancel={nothing} onErase={nothing} />,
  );
  for (const line of [...eraseTexts.goes, ...eraseTexts.stays, eraseTexts.warning]) {
    expect(page).toContain(line);
  }
});

test("a refusal takes the place of the list, with every line of it", () => {
  const refused = ["O agente docs está mudando para: Mac.", "Nada foi apagado."];
  const page = renderToStaticMarkup(
    <EraseAsk busy={false} refused={refused} onCancel={nothing} onErase={nothing} />,
  );
  for (const line of refused) expect(page).toContain(line);
  expect(page).not.toContain(eraseTexts.warning);
  expect(page).toContain(eraseTexts.again);
  expect(page).toContain(eraseTexts.close);
  expect(page).not.toContain(eraseTexts.cancel);
});

test("while it erases nobody presses anything again", () => {
  const page = renderToStaticMarkup(
    <EraseAsk busy refused={[]} onCancel={nothing} onErase={nothing} />,
  );
  expect(page.match(/disabled=""/g)?.length).toBe(2);
  expect(page).toContain(eraseTexts.busy);
});

test("an answer without words is still told", () => {
  expect(refusedLines(["a", 3, ""])).toEqual(["a"]);
  for (const odd of [undefined, "texto", [], [1]]) {
    expect(refusedLines(odd)).toEqual([eraseTexts.failed]);
  }
});

test("the card is the last one of the settings", () => {
  const page = renderToStaticMarkup(<SettingsTab here={{ state: "known", computer: "windows" }} />);
  const cards = [...page.matchAll(/aria-label="([^"]+)"/g)].map((it) => it[1]);
  expect(cards.at(-1)).toBe(eraseTexts.title);
  expect(page).toContain('id="erase"');
});
