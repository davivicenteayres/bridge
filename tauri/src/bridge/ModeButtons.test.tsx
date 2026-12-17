import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { BridgeTab } from "../tabs/BridgeTab.tsx";
import { demo } from "../demo.ts";
import type { Here } from "../here.ts";
import { ConfirmFree, ModeButtons, ModeControls, type ModeView } from "./ModeButtons.tsx";
import {
  advance,
  startProgress,
  type ModeEvent,
  type Progress,
  type WindowsMode,
} from "./windowsMode.ts";

const working: WindowsMode = { free: false, parked: 0, problem: null };
const free: WindowsMode = { free: true, parked: 3, problem: null };
const known = (mode: WindowsMode): ModeView => ({ state: "known", mode });
const nothing = () => {};
const marked = (agents: number, prominent: boolean) => (
  <i data-mode-buttons={`${agents}-${prominent}`} />
);

function controls(
  view: ModeView,
  extra: Partial<{
    prominent: boolean;
    menuOpen: boolean;
    running: boolean;
    progress: Progress | null;
  }> = {},
): string {
  return renderToStaticMarkup(
    <ModeControls
      view={view}
      agents={2}
      prominent={extra.prominent ?? true}
      progress={extra.progress ?? null}
      running={extra.running ?? false}
      asking={null}
      menuOpen={extra.menuOpen ?? false}
      onMenu={nothing}
      onAsk={nothing}
      onConfirm={nothing}
      onCancelAsk={nothing}
      onWake={nothing}
      onCancelRun={nothing}
    />,
  );
}

function buttons(html: string): string[] {
  return [...html.matchAll(/<button[^>]*>([^<]+)<\/button>/g)].map((match) => match[1] ?? "");
}

test("with the Windows working, there is one way to free it, big when nobody comes over", () => {
  expect(buttons(controls(known(working)))).toEqual(["Liberar o Windows"]);
  expect(controls(known(working))).toContain('class="capsule primary big"');
  const small = controls(known(working), { prominent: false });
  expect(buttons(small)).toEqual(["Só liberar o Windows"]);
  expect(small).toContain('class="capsule small"');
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
  expect(html).toContain("O Windows está livre · 3 sessões guardadas.");
  expect(html).not.toContain("Liberar");
});

test("the confirmation explains what happens, and Cancelar is the one that takes the focus", () => {
  const html = renderToStaticMarkup(
    <ConfirmFree target="free" agents={2} onConfirm={nothing} onCancel={nothing} />,
  );
  expect(html).toContain("<dialog");
  expect(html).toContain("Liberar o Windows?");
  expect(html).toContain("2 agentes ficam estacionados: eles esperam terminar");
  expect(buttons(html)).toEqual(["Cancelar", "Liberar o Windows"]);
  expect(html).toMatch(/<button[^>]*autofocus=""[^>]*>Cancelar<\/button>/);
  expect(html).not.toMatch(/autofocus=""[^>]*>Liberar/);
  const now = renderToStaticMarkup(
    <ConfirmFree target="freeNow" agents={1} onConfirm={nothing} onCancel={nothing} />,
  );
  expect(buttons(now)).toEqual(["Cancelar", "Liberar agora"]);
  expect(now).toContain("param no meio do que estiverem fazendo");
});

test("while it runs, each step shows its state, and only Cancelar is offered", () => {
  const events: ModeEvent[] = [
    { kind: "plan", steps: ["resumeSessions", "releaseSeats"] },
    { kind: "step", step: "resumeSessions", state: { is: "running", text: null } },
    { kind: "output", step: "resumeSessions", text: "retomada: side-project-b1" },
  ];
  const html = controls(known(free), {
    running: true,
    progress: events.reduce(advance, startProgress),
  });
  expect(buttons(html)).toEqual(["Cancelar"]);
  expect(html).toContain("Retomar as sessões");
  expect(html).toContain('data-state="running"');
  expect(html).toContain('data-state="waiting"');
  expect(html).toContain("retomada: side-project-b1");
});

test("the end says how it went, and a problem is said in red", () => {
  const ok = advance(startProgress, {
    kind: "finished",
    ok: true,
    message: "O Windows voltou ao trabalho: 2 sessões retomadas",
  });
  expect(controls(known(working), { progress: ok })).toContain(
    '<p class="done-line" role="status">O Windows voltou ao trabalho: 2 sessões retomadas</p>',
  );
  const bad = advance(startProgress, {
    kind: "finished",
    ok: false,
    message: "Cancelado: nenhuma sessão foi parada",
  });
  expect(controls(known(working), { progress: bad })).toContain(
    '<p class="problem" role="status">Cancelado',
  );
  expect(
    controls({ state: "unreadable", problem: "Não consegui ler o diário do modo jogo (x)." }),
  ).toContain('<p class="problem">Não consegui ler o diário do modo jogo (x).</p>');
  expect(controls({ state: "reading" })).toContain("Vendo se o Windows está livre…");
});

test("the buttons sit in the Windows card only, when this Bridge is the Windows", () => {
  const windows: Here = { state: "known", computer: "windows" };
  const mac: Here = { state: "known", computer: "mac" };
  const onWindows = renderToStaticMarkup(
    <BridgeTab here={windows} demo={demo} modeButtons={marked} />,
  );
  expect(onWindows.match(/data-mode-buttons/g)?.length).toBe(1);
  expect(onWindows).toMatch(/aria-label="Windows"[\s\S]*data-mode-buttons="3-false"/);
  const onMac = renderToStaticMarkup(<BridgeTab here={mac} demo={demo} modeButtons={marked} />);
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
