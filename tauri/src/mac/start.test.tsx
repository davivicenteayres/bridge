import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { unlinked, type MacView } from "./macView.ts";
import { StartCard, type StartState } from "./StartSheet.tsx";
import { canStart, firstForm, formProblem, offered, startTexts, type StartForm } from "./start.ts";

const builder = { id: "builder", name: "Builder", shortcut: "b", channelsRole: "builder" };

const live: MacView = {
  ...unlinked,
  link: "live",
  seen: "agora",
  settings: {
    liveCrossing: true,
    stayHere: [],
    projectFolders: [
      { project: "side-project", folder: "side-project" },
      { project: "work/web-server", folder: "web-server" },
    ],
  },
  starts: [builder],
};

const pasted = "kiwi join kc-abc-def --nick b1 --invite eyJyb29tIjoieCJ9";
const filled: StartForm = { ...firstForm(live), invite: pasted };
const idle: StartState = { opening: false, problem: null };
const plain = (html: string) => html.replace(/<[^>]+>/g, " ").replace(/\s+/g, " ");

const card = (form: StartForm, state = idle, mac = live) =>
  renderToStaticMarkup(
    <StartCard
      mac={mac}
      form={form}
      state={state}
      onChange={() => {}}
      onOpen={() => {}}
      onCancel={() => {}}
    />,
  );

test("the button shows only with a live link, a preset the Mac opens from outside and a project", () => {
  expect(canStart(live)).toBe(true);
  expect(canStart(null)).toBe(false);
  expect(canStart({ ...live, link: "stale" })).toBe(false);
  expect(canStart({ ...live, link: "notLinked" })).toBe(false);
  expect(canStart({ ...live, starts: [] })).toBe(false);
  expect(canStart({ ...live, settings: null })).toBe(false);
  expect(
    canStart({ ...live, settings: { liveCrossing: true, stayHere: [], projectFolders: [] } }),
  ).toBe(false);
});

test("the sheet starts on the first preset and project, with the name automatic", () => {
  expect(firstForm(live)).toEqual({
    preset: "builder",
    project: "side-project",
    name: "",
    nick: "",
    invite: "",
  });
  const html = plain(card(firstForm(live)));
  for (const words of [startTexts.title, "Builder", "work/web-server", startTexts.inviteNote])
    expect(html).toContain(words);
  expect(card(firstForm(live))).toContain('placeholder="automático"');
});

test("the sheet never shows a Mac path, only the project", () => {
  const withPath: MacView = {
    ...live,
    settings: {
      liveCrossing: true,
      stayHere: [],
      projectFolders: [{ project: "side-project", folder: "side-project" }],
    },
  };
  expect(card(filled, idle, withPath)).not.toContain("/Users");
  expect(card(filled)).not.toContain("folder");
});

test("Abrir waits for the invite and a good name and nick", () => {
  const disabled = (form: StartForm) =>
    /<button[^>]*disabled=""[^>]*>Abrir<\/button>/.test(card(form));
  expect(disabled(firstForm(live))).toBe(true);
  expect(disabled(filled)).toBe(false);
  expect(disabled({ ...filled, name: "-rf" })).toBe(true);
  expect(disabled({ ...filled, name: ".hidden" })).toBe(true);
  expect(disabled({ ...filled, name: "a/b" })).toBe(true);
  expect(disabled({ ...filled, name: "b1-side-project" })).toBe(false);
  expect(disabled({ ...filled, nick: "B1" })).toBe(true);
  expect(disabled({ ...filled, preset: "plan" })).toBe(true);
  expect(disabled({ ...filled, project: "elsewhere" })).toBe(true);
  expect(card(filled, { opening: true, problem: null })).toMatch(/disabled=""[^>]*>Abrir</);
});

test("each problem is said in the sheet, the core's one first", () => {
  expect(formProblem(firstForm(live))).toBe(startTexts.noInvite);
  expect(plain(card(firstForm(live)))).not.toContain(startTexts.noInvite);
  expect(formProblem({ ...filled, name: "a b" })).toBe(startTexts.badName);
  expect(plain(card({ ...filled, name: "a b" }))).toContain(startTexts.badName);
  expect(formProblem({ ...filled, nick: "b_1" })).toBe(startTexts.badNick);
  const core = "O código do canal no convite não está certo.";
  expect(plain(card(filled, { opening: false, problem: core }))).toContain(core);
});

test("only a preset and a project the Mac offered can be sent", () => {
  expect(offered(live, filled)).toBe(true);
  expect(offered(live, { ...filled, preset: "lead" })).toBe(false);
  expect(offered(live, { ...filled, project: "/Users/dev/code/x" })).toBe(false);
});
