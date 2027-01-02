import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import type { AgentLine, AgentsState } from "../agents.ts";
import { BridgeTab } from "../tabs/BridgeTab.tsx";
import { demo } from "../demo.ts";
import type { Here } from "../here.ts";
import {
  act,
  closeFreeMenu,
  closedUi,
  decide,
  ConfirmFree,
  ModeButtons,
  ModeControls,
  countingAgents,
  trayAction,
  type Action,
  type ModeView,
} from "./ModeButtons.tsx";
import {
  advance,
  startProgress,
  unseenAgents,
  type AgentCount,
  type ModeEvent,
  type Progress,
  type ModeSource,
  type Target,
  type WindowsMode,
} from "./windowsMode.ts";

const working: WindowsMode = { free: false, parked: 0, problem: null, turnWaitMinutes: 3 };
const free: WindowsMode = { free: true, parked: 3, problem: null, turnWaitMinutes: 3 };
const known = (mode: WindowsMode): ModeView => ({ state: "known", mode });
const nothing = () => {};
const marked = (agents: AgentCount, prominent: boolean) => (
  <i data-mode-buttons={`${agents}-${prominent}`} />
);

function controls(
  view: ModeView,
  extra: Partial<{
    agents: AgentCount;
    prominent: boolean;
    menuOpen: boolean;
    running: boolean;
    progress: Progress | null;
  }> = {},
): string {
  return renderToStaticMarkup(
    <ModeControls
      view={view}
      agents={extra.agents ?? 2}
      prominent={extra.prominent ?? true}
      progress={extra.progress ?? null}
      running={extra.running ?? false}
      asking={null}
      menuOpen={extra.menuOpen ?? false}
      onMenu={nothing}
      onCloseMenu={nothing}
      onAsk={nothing}
      onConfirm={nothing}
      onCancelAsk={nothing}
      onWake={nothing}
      onCancelRun={nothing}
      onAnswer={nothing}
    />,
  );
}

function buttons(html: string): string[] {
  return [...html.matchAll(/<button[^>]*>(.*?)<\/button>/g)].map((match) =>
    (match[1] ?? "").replaceAll(/<[^>]+>/g, ""),
  );
}

function disabledButton(html: string, text: string): boolean {
  return [...html.matchAll(/<button([^>]*)>(.*?)<\/button>/g)].some(
    (match) =>
      (match[1] ?? "").includes('disabled=""') &&
      (match[2] ?? "").replaceAll(/<[^>]+>/g, "") === text,
  );
}

test("with the Windows working, there is one way to free it, big when nobody comes over", () => {
  const big = controls(known(working));
  expect(buttons(big)).toEqual(["Liberar o Windows"]);
  expect(big).toContain('class="capsule big free-menu"');
  const small = controls(known(working), { prominent: false });
  expect(buttons(small)).toEqual(["Só liberar o Windows"]);
  expect(small).toContain('class="capsule small free-menu"');
  for (const button of [big, small]) {
    expect(button).toContain('<svg class="button-icon"');
    expect(button).toContain('<svg class="menu-arrow"');
    expect(button).not.toContain("capsule primary");
  }
  expect(small).not.toContain("Religar");
});

test("freeing asks how: park and free, or free now", () => {
  const closed = controls(known(working));
  expect(closed).toContain('aria-expanded="false"');
  expect(closed).not.toContain('role="menu"');
  const open = controls(known(working), { menuOpen: true });
  expect(open).toContain('aria-expanded="true"');
  expect(buttons(open)).toEqual([
    "Liberar o Windows",
    "Estacionar quem está lá e liberar",
    "Liberar agora, parando no meio",
  ]);
});

test("with the Windows free, the only button brings it back to work", () => {
  const html = controls(known(free));
  expect(buttons(html)).toEqual(["Religar o Windows"]);
  expect(html).toContain("O Windows está livre · 3 agentes guardados.");
  expect(html).not.toContain("Liberar");
});

test("the confirmation explains what happens, and Cancelar is the one that takes the focus", () => {
  const html = renderToStaticMarkup(
    <ConfirmFree target="free" agents={2} minutes={3} onConfirm={nothing} onCancel={nothing} />,
  );
  expect(html).toContain("<dialog");
  expect(html).toContain("Liberar o Windows?");
  expect(html).toContain("2 agentes ficam estacionados: eles esperam terminar");
  expect(buttons(html)).toEqual(["Cancelar", "Liberar o Windows"]);
  expect(html).toMatch(/<button[^>]*autofocus=""[^>]*>Cancelar<\/button>/);
  expect(html).not.toMatch(/autofocus=""[^>]*>Liberar/);
  const now = renderToStaticMarkup(
    <ConfirmFree target="freeNow" agents={1} minutes={3} onConfirm={nothing} onCancel={nothing} />,
  );
  expect(buttons(now)).toEqual(["Cancelar", "Liberar agora"]);
  expect(now).toContain("param no meio do que estiverem fazendo");
});

test("while it runs, each step shows its state, and only Cancelar is offered", () => {
  const events: ModeEvent[] = [
    { kind: "plan", steps: ["resumeSessions", "waitTurns"] },
    { kind: "step", step: "resumeSessions", state: { is: "running", text: null } },
    { kind: "output", step: "resumeSessions", text: "retomado: side-project-b1" },
  ];
  const html = controls(known(free), {
    running: true,
    progress: events.reduce(advance, startProgress),
  });
  expect(buttons(html)).toEqual(["Cancelar"]);
  expect(html).toContain("Retomar os agentes");
  expect(html).toContain('data-state="running"');
  expect(html).toContain('data-state="waiting"');
  expect(html).toContain("retomado: side-project-b1");
});

test("the end says how it went, and a problem is said in red", () => {
  const ok = advance(startProgress, {
    kind: "finished",
    ok: true,
    message: "O Windows voltou ao trabalho: 2 agentes retomados",
  });
  expect(controls(known(working), { progress: ok })).toContain(
    '<p class="done-line" role="status">O Windows voltou ao trabalho: 2 agentes retomados</p>',
  );
  const bad = advance(startProgress, {
    kind: "finished",
    ok: false,
    message: "Cancelado: nenhum agente foi parado",
  });
  expect(controls(known(working), { progress: bad })).toContain(
    '<p class="problem" role="status">Cancelado',
  );
  expect(
    controls({
      state: "unreadable",
      problem: "Não consegui ler o diário de quem está estacionado (x).",
    }),
  ).toContain('<p class="problem">Não consegui ler o diário de quem está estacionado (x).</p>');
  expect(controls({ state: "reading" })).toContain("Vendo se o Windows está livre…");
});

function running(name: string): AgentLine {
  return {
    id: name,
    label: `side-project-${name}`,
    folder: "C:\\Users\\dev\\code\\side-project",
    folderName: "side-project",
    shortId: null,
    sessionId: null,
    shown: "working",
    inTerminal: false,
    canResume: false,
    endAction: null,
    attachCommand: null,
    resumeCommand: null,
    opensTerminal: false,
    goesToTerminal: false,
    parked: null,
    role: null,
    runningSinceMs: null,
  };
}

test("while the agents here are being counted, freeing is off and religar is not", () => {
  const notCounted = controls(known(working), { agents: "counting" });
  expect(disabledButton(notCounted, "Liberar o Windows")).toBe(true);
  expect(notCounted).toContain(`title="${countingAgents()}"`);
  const small = controls(known(working), { agents: "counting", prominent: false });
  expect(disabledButton(small, "Só liberar o Windows")).toBe(true);
  const counted = controls(known(working), { agents: 0 });
  expect(counted).not.toContain('disabled=""');
  expect(counted).not.toContain(countingAgents());
  const wake = controls(known(free), { agents: "counting" });
  expect(wake).toContain("Religar o Windows");
  expect(wake).not.toContain('disabled=""');
});

test("when the agents could not be seen, freeing stays on and the question says so, with no number", () => {
  const unseen = controls(known(working), { agents: "unseen" });
  expect(unseen).toContain("Liberar o Windows");
  expect(unseen).not.toContain('disabled=""');
  expect(unseen).not.toContain(countingAgents());
  for (const target of ["free", "freeNow"] as const) {
    const asked = renderToStaticMarkup(
      <ConfirmFree
        target={target}
        agents="unseen"
        minutes={3}
        onConfirm={nothing}
        onCancel={nothing}
      />,
    );
    expect(asked).toContain(`<p class="ask-message">${unseenAgents()}</p>`);
    expect(asked).not.toMatch(/\d+ agente|Nenhum agente/);
  }
});

test("the buttons sit in the Windows card only, when this Bridge is the Windows", () => {
  const windows: Here = { state: "known", computer: "windows" };
  const mac: Here = { state: "known", computer: "mac" };
  const three: AgentsState = {
    state: "seen",
    view: {
      computer: "windows",
      background: ["b1", "b2", "rev"].map(running),
      inTerminal: [],
      problem: null,
    },
    now: 0,
  };
  const onWindows = renderToStaticMarkup(
    <BridgeTab here={windows} demo={demo} sessions={three} modeButtons={marked} />,
  );
  expect(onWindows.match(/data-mode-buttons/g)?.length).toBe(1);
  expect(onWindows).toMatch(/aria-label="Windows"[\s\S]*data-mode-buttons="3-true"/);
  const onMac = renderToStaticMarkup(
    <BridgeTab here={mac} demo={demo} sessions={three} modeButtons={marked} />,
  );
  expect(onMac).not.toContain("data-mode-buttons");
});

test("the real buttons start by reading the state of the Windows", () => {
  const never = new Promise<never>(() => {});
  const html = renderToStaticMarkup(
    <ModeButtons
      agents={0}
      prominent
      source={{ read: () => never, run: () => never, cancel: () => never }}
    />,
  );
  expect(html).toContain("Vendo se o Windows está livre…");
});

function counting(): { source: ModeSource; runs: Target[] } {
  const runs: Target[] = [];
  const never = new Promise<never>(() => {});
  return {
    runs,
    source: {
      read: () => never,
      run: (target) => {
        runs.push(target);
        return never;
      },
      cancel: () => never,
    },
  };
}

function clicks(actions: Action[], source: ModeSource): void {
  actions.reduce(
    (ui, action) => act(ui, action, (target) => void source.run(target, nothing)),
    closedUi,
  );
}

test("nothing runs before the confirmation: opening, choosing, Esc and Cancelar never call the core", () => {
  const { source, runs } = counting();
  clicks(
    [
      { kind: "menu" },
      { kind: "choose", target: "free" },
      { kind: "dismiss" },
      { kind: "menu" },
      { kind: "choose", target: "freeNow" },
      { kind: "dismiss" },
      { kind: "menu" },
      { kind: "menu" },
    ],
    source,
  );
  expect(runs).toEqual([]);
});

test("only Liberar in the confirmation frees the Windows, with the chosen way", () => {
  const { source, runs } = counting();
  clicks([{ kind: "menu" }, { kind: "choose", target: "freeNow" }, { kind: "confirm" }], source);
  expect(runs).toEqual(["freeNow"]);
  clicks([{ kind: "menu" }, { kind: "choose", target: "free" }, { kind: "confirm" }], source);
  expect(runs).toEqual(["freeNow", "free"]);
  clicks([{ kind: "confirm" }], source);
  expect(runs).toEqual(["freeNow", "free"]);
});

test("Religar o Windows asks nothing, as on the Mac", () => {
  const { source, runs } = counting();
  clicks([{ kind: "wake" }], source);
  expect(runs).toEqual(["code"]);
});

test("Liberar from the tray opens the two ways of the Ponte and frees nothing by itself", () => {
  expect(trayAction(working, false, { id: 1, ask: "free" })).toEqual({ kind: "open" });
  const { source, runs } = counting();
  const opened = act(closedUi, { kind: "open" }, (target) => void source.run(target, nothing));
  expect(opened).toEqual({ menuOpen: true, asking: null });
  expect(runs).toEqual([]);
  expect(buttons(controls(known(working), { menuOpen: opened.menuOpen }))).toEqual([
    "Liberar o Windows",
    "Estacionar quem está lá e liberar",
    "Liberar agora, parando no meio",
  ]);
});

test("Religar from the tray starts like the Ponte button, and an ask that no longer fits does nothing", () => {
  expect(trayAction(free, false, { id: 2, ask: "wake" })).toEqual({ kind: "wake" });
  expect(trayAction(free, false, { id: 3, ask: "free" })).toBeNull();
  expect(trayAction(working, false, { id: 4, ask: "wake" })).toBeNull();
  expect(trayAction(working, true, { id: 5, ask: "free" })).toBeNull();
  expect(trayAction(free, true, { id: 6, ask: "wake" })).toBeNull();
});

test("the two ways close on a click outside them or on Esc, hand the focus back to the button and free nothing", () => {
  const page = new EventTarget();
  const said: string[] = [];
  let clickInside = false;
  const stop = closeFreeMenu(
    page,
    () => clickInside,
    () => said.push("focus"),
    () => said.push("close"),
  );
  clickInside = true;
  page.dispatchEvent(new Event("pointerdown"));
  expect(said).toEqual([]);
  clickInside = false;
  page.dispatchEvent(new Event("pointerdown"));
  expect(said).toEqual(["focus", "close"]);
  page.dispatchEvent(Object.assign(new Event("keydown"), { key: "Escape" }));
  expect(said).toEqual(["focus", "close", "focus", "close"]);
  stop();
  page.dispatchEvent(new Event("pointerdown"));
  expect(said).toEqual(["focus", "close", "focus", "close"]);

  const { source, runs } = counting();
  const opened = act(closedUi, { kind: "open" }, (target) => void source.run(target, nothing));
  const closed = act(opened, { kind: "closeMenu" }, (target) => void source.run(target, nothing));
  expect(closed).toEqual(closedUi);
  expect(runs).toEqual([]);
});

test("closing the menu leaves an open confirmation alone", () => {
  const asking = { menuOpen: false, asking: "free" as const };
  expect(decide(asking, { kind: "closeMenu" })).toEqual({ ui: asking, run: null });
});

test("choosing in the Liberar menu closes the menu before asking, because the confirmation opens in a portal in the body and a menu left open would close on the first click inside it", () => {
  const open = decide(closedUi, { kind: "open" }).ui;
  expect(open.menuOpen).toBe(true);
  for (const target of ["free", "freeNow"] as const) {
    const asked = decide(open, { kind: "choose", target });
    expect(asked.ui).toEqual({ menuOpen: false, asking: target });
    expect(asked.run).toBeNull();
  }
});

test("a quiet button on the only computer names it, with nothing to choose between", () => {
  const html = renderToStaticMarkup(
    <ModeControls
      view={known(working)}
      agents={2}
      prominent={false}
      isAlone
      progress={null}
      running={false}
      asking={null}
      menuOpen={false}
      onMenu={nothing}
      onCloseMenu={nothing}
      onAsk={nothing}
      onConfirm={nothing}
      onCancelAsk={nothing}
      onWake={nothing}
      onCancelRun={nothing}
      onAnswer={nothing}
    />,
  );
  expect(html).toContain("capsule small free-menu");
  expect(html).toContain("Liberar o Windows");
});
