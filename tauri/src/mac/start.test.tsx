import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { unlinked, type MacView } from "./macView.ts";
import { StartCard, type StartState } from "./StartSheet.tsx";
import { AwayCard } from "../tabs/AgentsTab.tsx";
import {
  canStart,
  firstForm,
  formProblem,
  offered,
  startOutcome,
  startTexts,
  type MacStarting,
  type StartForm,
  type StartSource,
} from "./start.ts";

const builder = { id: "builder", name: "Builder", shortcut: "b", channelsRole: "builder" };

const live: MacView = {
  ...unlinked,
  link: "live",
  seen: "agora",
  settings: {
    windowsHello: null,
    liveCrossing: true,
    stayHere: [],
    projectFolders: [
      { project: "side-project", folder: "side-project" },
      { project: "work/web-server", folder: "web-server" },
    ],
  },
  starts: [builder],
  stuck: [],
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
    canStart({
      ...live,
      settings: { windowsHello: null, liveCrossing: true, stayHere: [], projectFolders: [] },
    }),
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
      windowsHello: null,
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

const starting = (over: Partial<MacStarting> = {}): MacStarting => ({
  sheet: false,
  opening: false,
  problem: null,
  note: null,
  open: () => {},
  close: () => {},
  send: () => {},
  ...over,
});

test("the Mac card has + Sessão only when the Mac can open one", () => {
  const button =
    /<button[^>]*class="capsule add"[^>]*><svg class="symbol-icon plus"[^>]*>.*?<\/svg> (?:<!-- -->)?Sessão<\/button>/;
  const open = renderToStaticMarkup(<AwayCard computer="mac" mac={live} start={starting()} />);
  expect(open).toMatch(button);
  expect(open).not.toMatch(/[⚡🔒＋]/u);
  expect(renderToStaticMarkup(<AwayCard computer="mac" mac={live} />)).not.toMatch(button);
  expect(
    renderToStaticMarkup(
      <AwayCard computer="mac" mac={{ ...live, starts: [] }} start={starting()} />,
    ),
  ).not.toMatch(button);
  expect(
    renderToStaticMarkup(
      <AwayCard computer="mac" mac={{ ...live, link: "stale" }} start={starting()} />,
    ),
  ).not.toMatch(button);
  expect(
    renderToStaticMarkup(
      <AwayCard computer="mac" mac={live} start={starting({ opening: true })} />,
    ),
  ).toMatch(
    /<button[^>]*disabled=""[^>]*><svg class="symbol-icon plus"[^>]*>.*?<\/svg> (?:<!-- -->)?Sessão<\/button>/,
  );
});

test("after it opens, the card says so in the Mac's words", () => {
  const html = renderToStaticMarkup(
    <AwayCard computer="mac" mac={live} start={starting({ note: "A sessão abriu." })} />,
  );
  expect(html).toContain('<p class="done-line small" role="status">A sessão abriu.</p>');
});

const answering = (answer: Awaited<ReturnType<StartSource["start"]>>): StartSource => ({
  start: () => Promise.resolve(answer),
});

test("opening closes the sheet; a refusal or a failure keeps it open with the reason", async () => {
  expect(await startOutcome(filled, answering({ opened: true, note: "A sessão abriu." }))).toEqual({
    sheet: false,
    problem: null,
    note: "A sessão abriu.",
  });
  expect(
    await startOutcome(filled, answering({ opened: false, note: "Recusado no Mac." })),
  ).toEqual({ sheet: true, problem: "Recusado no Mac.", note: null });
  const failing: StartSource = { start: () => Promise.reject(new Error("O elo caiu.")) };
  expect(await startOutcome(filled, failing)).toEqual({
    sheet: true,
    problem: "O elo caiu.",
    note: null,
  });
  const silent: StartSource = { start: () => Promise.reject(new Error("")) };
  expect((await startOutcome(filled, silent)).problem).toBe(startTexts.failed);
});

test("a form with a problem never reaches the Mac", async () => {
  let asked = 0;
  const counting: StartSource = {
    start: () => {
      asked += 1;
      return Promise.resolve({ opened: true, note: "" });
    },
  };
  expect(await startOutcome({ ...filled, invite: " " }, counting)).toEqual({
    sheet: true,
    problem: startTexts.noInvite,
    note: null,
  });
  expect(await startOutcome({ ...filled, name: "-rf" }, counting)).toEqual({
    sheet: true,
    problem: startTexts.badName,
    note: null,
  });
  expect(asked).toBe(0);
});
