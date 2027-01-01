import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { choosing, DefaultFolderRowView, firstRow, type RowState } from "./DefaultFolderRow.tsx";
import { parseFolderChosen, parseFolderView, type FolderSource } from "./defaultFolder.ts";
import { settingsFolders } from "../words/settings.ts";

const factory = "C:\\Users\\dev\\Bridge";
const view = { folder: factory, factory, chosen: false, problem: null };
const other = { ...view, folder: "D:\\agentes", chosen: true };

const page = (over: Partial<RowState>) =>
  renderToStaticMarkup(
    <DefaultFolderRowView
      state={{ ...firstRow, view, ...over }}
      onEdit={() => {}}
      onType={() => {}}
      onChoose={() => {}}
    />,
  );

test("the row shows the folder, and the way back only when another was chosen", () => {
  expect(page({})).toContain(factory);
  expect(page({})).toContain(settingsFolders.change());
  expect(page({})).not.toContain(settingsFolders.backTo({ folder: factory }));
  expect(page({ view: other })).toContain(settingsFolders.backTo({ folder: factory }));
  expect(page({ view: null })).toContain(settingsFolders.reading());
});

test("changing says what trusting means, and an empty path cannot be used", () => {
  const use = (typed: string) =>
    /<button[^>]*disabled=""[^>]*>Confiar e usar<\/button>/.test(page({ editing: true, typed }));
  expect(page({ editing: true })).toContain(settingsFolders.trust());
  expect(use("  ")).toBe(true);
  expect(use("D:\\agentes")).toBe(false);
});

test("a refusal keeps the typed path, and a trust that did not come is said", async () => {
  const typed: RowState = { ...firstRow, view, editing: true, typed: "C:\\", working: true };
  const refuses: FolderSource = {
    read: () => Promise.resolve(view),
    choose: () => Promise.reject("Essa pasta é o disco inteiro."),
  };
  expect(await choosing(typed, "C:\\", refuses)).toEqual({
    ...typed,
    working: false,
    problem: "Essa pasta é o disco inteiro.",
  });
  const answers = (trusted: boolean): FolderSource => ({
    ...refuses,
    choose: () => Promise.resolve({ view: other, trusted }),
  });
  expect((await choosing(typed, "D:\\agentes", answers(false))).note).toBe(
    settingsFolders.asksIfNeeded(),
  );
  expect(await choosing(typed, "D:\\agentes", answers(true))).toEqual({ ...firstRow, view: other });
});

test("the core's answer is read whole, or not at all", () => {
  expect(parseFolderView(view)).toEqual(view);
  expect(parseFolderChosen({ view: other, trusted: true })).toEqual({ view: other, trusted: true });
  for (const wrong of [null, [], {}, { ...view, folder: 1 }, { ...view, chosen: null }])
    expect(parseFolderView(wrong)).toBeNull();
  expect(parseFolderChosen({ view })).toBeNull();
});
