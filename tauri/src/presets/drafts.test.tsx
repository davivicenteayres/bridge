import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { asksBefore, draftKeeper } from "./drafts.ts";
import { choices, preset } from "./fixtures.ts";
import { LeaveDrafts } from "./LeaveDrafts.tsx";
import { PresetsBoard } from "./PresetsScreen.tsx";
import { restingActions } from "./warmScreen.tsx";

const builder = preset();

test("leaving Presets asks only when something is not saved", () => {
  const keeper = draftKeeper();
  expect(asksBefore("presets", "agents", keeper)).toBe(false);
  keeper.keep({ ...builder, shortcut: "kb" });
  expect(asksBefore("presets", "agents", keeper)).toBe(true);
  expect(asksBefore("presets", "presets", keeper)).toBe(false);
  expect(asksBefore("agents", "bridge", keeper)).toBe(false);
});

test("a draft kept while the app changed the tab by itself is still there on the way back", () => {
  const keeper = draftKeeper();
  const second = { ...builder, id: "mine", name: "Teste", builtIn: false };
  keeper.keep({ ...second, shortcut: "kb" });
  const html = renderToStaticMarkup(
    <PresetsBoard
      presets={[builder, second]}
      choices={choices}
      actions={restingActions}
      onMac={false}
      channels={true}
      keeper={keeper}
    />,
  );
  expect(html).toContain('value="kb"');
  expect(html).toContain('value="Teste"');
  expect(html).toContain("não salvo");
});

test("the question says what is lost and offers to stay", () => {
  const html = renderToStaticMarkup(
    <LeaveDrafts name="Teste" onLeave={() => {}} onStay={() => {}} />,
  );
  for (const words of [
    "Descartar o que você mudou?",
    "se perde",
    "Continuar editando",
    "Descartar",
  ])
    expect(html).toContain(words);
});
