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
    defaultFolder: null,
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

const said = "Confere o teste";
const filled: StartForm = { ...firstForm(live), message: said };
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
      settings: {
        windowsHello: null,
        defaultFolder: null,
        liveCrossing: true,
        stayHere: [],
        projectFolders: [],
      },
    }),
  ).toBe(false);
});

test("the sheet starts on the first preset and project, with the name automatic", () => {
  expect(firstForm(live)).toEqual({
    preset: "builder",
    project: "side-project",
    name: "",
    message: "",
  });
  const html = plain(card(firstForm(live)));
  for (const words of [startTexts.title, "Builder", "work/web-server", startTexts.messageNote])
    expect(html).toContain(words);
  expect(html).not.toMatch(/canal|convite/i);
  expect(card(firstForm(live))).toContain('placeholder="automático"');
});

test("the sheet never shows a Mac path, only the project", () => {
  const withPath: MacView = {
    ...live,
    settings: {
      windowsHello: null,
      defaultFolder: null,
      liveCrossing: true,
      stayHere: [],
      projectFolders: [{ project: "side-project", folder: "side-project" }],
    },
  };
  expect(card(filled, idle, withPath)).not.toContain("/Users");
  expect(card(filled)).not.toContain("folder");
});

test("Abrir waits for a good name, and the message may stay empty", () => {
  const disabled = (form: StartForm) =>
    /<button[^>]*disabled=""[^>]*>Abrir<\/button>/.test(card(form));
  expect(disabled(firstForm(live))).toBe(false);
  expect(disabled(filled)).toBe(false);
  expect(disabled({ ...filled, name: "-rf" })).toBe(true);
  expect(disabled({ ...filled, name: ".hidden" })).toBe(true);
  expect(disabled({ ...filled, name: "a/b" })).toBe(true);
  expect(disabled({ ...filled, name: "b1-side-project" })).toBe(false);
  expect(disabled({ ...filled, preset: "plan" })).toBe(true);
  expect(disabled({ ...filled, project: "elsewhere" })).toBe(true);
  expect(card(filled, { opening: true, problem: null })).toMatch(/disabled=""[^>]*>Abrir</);
});

test("each problem is said in the sheet, the core's one first", () => {
  expect(formProblem(firstForm(live))).toBeNull();
  expect(formProblem({ ...filled, name: "a b" })).toBe(startTexts.badName);
  expect(plain(card({ ...filled, name: "a b" }))).toContain(startTexts.badName);
  const core = "A mensagem inicial passou de 4000 caracteres.";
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

test("the Mac card has + Agente only when the Mac can open one", () => {
  const button =
    /<button[^>]*class="capsule add"[^>]*><svg class="symbol-icon plus"[^>]*>.*?<\/svg> (?:<!-- -->)?Agente<\/button>/;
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
    /<button[^>]*disabled=""[^>]*><svg class="symbol-icon plus"[^>]*>.*?<\/svg> (?:<!-- -->)?Agente<\/button>/,
  );
});

test("after it opens, the card says so in the Mac's words", () => {
  const html = renderToStaticMarkup(
    <AwayCard computer="mac" mac={live} start={starting({ note: "O agente abriu." })} />,
  );
  expect(html).toContain('<p class="done-line small" role="status">O agente abriu.</p>');
});

const answering = (answer: Awaited<ReturnType<StartSource["start"]>>): StartSource => ({
  start: () => Promise.resolve(answer),
});

test("opening closes the sheet; a refusal or a failure keeps it open with the reason", async () => {
  expect(await startOutcome(filled, answering({ opened: true, note: "O agente abriu." }))).toEqual({
    sheet: false,
    problem: null,
    note: "O agente abriu.",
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
  expect(await startOutcome({ ...filled, name: "-rf" }, counting)).toEqual({
    sheet: true,
    problem: startTexts.badName,
    note: null,
  });
  expect(asked).toBe(0);
  expect((await startOutcome({ ...filled, message: " " }, counting)).sheet).toBe(false);
  expect(asked).toBe(1);
});

test("the standard folder of the Mac comes first, and an old Mac does not offer it", () => {
  const mac: MacView = {
    ...live,
    settings: live.settings && { ...live.settings, projectFolders: [], defaultFolder: "Bridge" },
  };
  expect(canStart(mac)).toBe(true);
  const form = firstForm(mac);
  expect(form.project).toBe("");
  expect(offered(mac, form)).toBe(true);
  expect(plain(card(form, idle, mac))).toContain("Pasta padrão (Bridge)");
  expect(offered(live, form)).toBe(false);
  expect(plain(card(firstForm(live)))).not.toContain("Pasta padrão");
});
