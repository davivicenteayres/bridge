import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import {
  EVENT_TIMING_FLOOR_MS,
  LIMITS,
  animationFrames,
  clickToFrame,
  droppedFrames,
  idleLine,
  judge,
  longTasks,
  parseTraceEvents,
  rendererTasks,
  runLine,
  type EventTiming,
  type IdleNumbers,
  type RunNumbers,
  type StepTime,
  type TraceEvent,
} from "./analyze.ts";
import { Cdp, field } from "./cdp.ts";

type Step = { step: string; target: string; done: string };

const CATEGORIES = [
  "toplevel",
  "devtools.timeline",
  "disabled-by-default-devtools.timeline",
  "disabled-by-default-devtools.timeline.frame",
  "benchmark",
  "blink.user_timing",
];

const openDialog = "document.querySelector('dialog[open]')";

function byText(scope: string, selector: string, texts: string[]): string {
  return `[...(${scope}?.querySelectorAll(${JSON.stringify(selector)}) ?? [])].find((each) => ${JSON.stringify(texts)}.includes(each.textContent.trim()) && !each.disabled) ?? null`;
}

function tab(title: string): Step {
  const target = byText("document", "[role=tab]", [title]);
  return {
    step: `aba ${title}`,
    target,
    done: `(${target})?.getAttribute('aria-selected') === 'true'`,
  };
}

const ROUTE: Step[] = [
  tab("Ponte"),
  tab("Agentes"),
  {
    step: "abrir a folha Nova sessão",
    target: "document.querySelector('button.capsule.add:not(:disabled)')",
    done: "document.querySelector('dialog.sheet-dialog[open]') !== null",
  },
  {
    step: "fechar a folha",
    target: byText(openDialog, "button", ["Cancelar"]),
    done: `${openDialog} === null`,
  },
  {
    step: "apertar Parar",
    target: byText("document", ".session-buttons button", ["Parar", "Tirar da lista"]),
    done: "document.querySelector('dialog.ask-dialog[open]:not(.sheet-dialog)') !== null",
  },
  {
    step: "Cancelar",
    target: byText(openDialog, "button", ["Cancelar"]),
    done: `${openDialog} === null`,
  },
];

const READY = `document.querySelector('[role=tab][aria-selected=true]')?.textContent.trim() === 'Agentes' && document.querySelector('.session-row') !== null`;

const WATCH_INPUT = `(() => {
  if (globalThis.bridgeTrace) return true;
  const seen = [];
  globalThis.bridgeTrace = seen;
  new PerformanceObserver((list) => {
    for (const entry of list.getEntries()) seen.push({ name: entry.name, duration: entry.duration });
  }).observe({ type: "event", durationThreshold: ${EVENT_TIMING_FLOOR_MS} });
  return true;
})()`;

function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

function option(name: string): string {
  const at = process.argv.indexOf(`--${name}`);
  const value = at < 0 ? undefined : process.argv[at + 1];
  if (value === undefined) throw new Error(`falta o --${name}.`);
  return value;
}

async function pageSocket(port: number, seconds: number): Promise<string> {
  const deadline = Date.now() + seconds * 1000;
  let last = "a porta nunca respondeu";
  while (Date.now() < deadline) {
    try {
      const answer = await fetch(`http://127.0.0.1:${port}/json/list`);
      const targets: unknown = await answer.json();
      last = `a porta respondeu ${JSON.stringify(targets).slice(0, 400)}`;
      if (Array.isArray(targets)) {
        for (const target of targets) {
          const url = field(target, "webSocketDebuggerUrl");
          if (field(target, "type") === "page" && typeof url === "string") return url;
        }
      }
    } catch (error) {
      // O WebView2 ainda está subindo: a porta só responde depois que a página abre.
      last = `a porta não respondeu: ${error instanceof Error ? error.message : String(error)}`;
    }
    await sleep(250);
  }
  throw new Error(`a página da Bridge não apareceu na porta ${port} em ${seconds} s; ${last}.`);
}

async function evaluate(cdp: Cdp, expression: string): Promise<unknown> {
  const answer = await cdp.send("Runtime.evaluate", {
    expression,
    returnByValue: true,
    awaitPromise: true,
  });
  const problem = field(answer, "exceptionDetails", "exception", "description");
  if (problem !== undefined) throw new Error(`a página recusou o script: ${String(problem)}`);
  return field(answer, "result", "value");
}

async function waitFor(cdp: Cdp, expression: string, what: string, seconds = 5): Promise<void> {
  const deadline = Date.now() + seconds * 1000;
  while (Date.now() < deadline) {
    if ((await evaluate(cdp, expression)) === true) return;
    await sleep(50);
  }
  throw new Error(`${what}: a tela não chegou lá em ${seconds} s.`);
}

async function click(cdp: Cdp, step: Step): Promise<void> {
  const point = await evaluate(
    cdp,
    `(() => { const each = ${step.target}; if (!each) return null; each.scrollIntoView({ block: "center" }); const box = each.getBoundingClientRect(); return { x: box.x + box.width / 2, y: box.y + box.height / 2 }; })()`,
  );
  const x = field(point, "x");
  const y = field(point, "y");
  if (typeof x !== "number" || typeof y !== "number")
    throw new Error(`${step.step}: não achei o botão na tela.`);
  await cdp.send("Input.dispatchMouseEvent", { type: "mouseMoved", x, y });
  await cdp.send("Input.dispatchMouseEvent", {
    type: "mousePressed",
    x,
    y,
    button: "left",
    clickCount: 1,
  });
  await cdp.send("Input.dispatchMouseEvent", {
    type: "mouseReleased",
    x,
    y,
    button: "left",
    clickCount: 1,
  });
}

function timings(value: unknown): EventTiming[] {
  if (!Array.isArray(value)) return [];
  return value.flatMap((each) => {
    const name = field(each, "name");
    const duration = field(each, "duration");
    return typeof name === "string" && typeof duration === "number" ? [{ name, duration }] : [];
  });
}

async function traced(cdp: Cdp, during: () => Promise<void>): Promise<TraceEvent[]> {
  const collected: unknown[] = [];
  const stopCollecting = cdp.on("Tracing.dataCollected", (params) => {
    const value = field(params, "value");
    if (Array.isArray(value)) collected.push(...value);
  });
  const complete = new Promise<void>((resolve) => {
    const stop = cdp.on("Tracing.tracingComplete", () => {
      stop();
      resolve();
    });
  });
  await cdp.send("Tracing.start", {
    transferMode: "ReportEvents",
    traceConfig: { recordMode: "recordAsMuchAsPossible", includedCategories: CATEGORIES },
  });
  try {
    await during();
  } finally {
    await cdp.send("Tracing.end");
    await complete;
    stopCollecting();
  }
  return parseTraceEvents(collected);
}

async function runRoute(cdp: Cdp, cpu: number, out: string): Promise<RunNumbers> {
  await cdp.send("Emulation.setCPUThrottlingRate", { rate: cpu });
  const steps: StepTime[] = [];
  const events = await traced(cdp, async () => {
    for (const step of ROUTE) {
      await evaluate(cdp, "globalThis.bridgeTrace.splice(0).length");
      await click(cdp, step);
      await waitFor(cdp, step.done, step.step);
      await sleep(300);
      steps.push({
        step: step.step,
        ms: clickToFrame(timings(await evaluate(cdp, "globalThis.bridgeTrace.splice(0)"))),
      });
      await sleep(200);
    }
  });
  await cdp.send("Emulation.setCPUThrottlingRate", { rate: 1 });
  writeFileSync(join(out, `trace-cpu${cpu}.json`), JSON.stringify({ traceEvents: events }));
  return {
    cpu,
    tasks: rendererTasks(events).length,
    droppedFrames: droppedFrames(events),
    longTasks: longTasks(events),
    steps,
  };
}

async function idle(cdp: Cdp, seconds: number, out: string): Promise<IdleNumbers> {
  await sleep(2000);
  let animations = 0;
  const events = await traced(cdp, async () => {
    for (let second = 0; second < seconds; second++) {
      const running = await evaluate(
        cdp,
        "document.getAnimations().filter((each) => each.playState === 'running').length",
      );
      if (typeof running === "number") animations = Math.max(animations, running);
      await sleep(1000);
    }
  });
  writeFileSync(join(out, "trace-parada.json"), JSON.stringify({ traceEvents: events }));
  return {
    seconds,
    tasks: rendererTasks(events).length,
    animationFrames: animationFrames(events),
    animations,
  };
}

async function main(): Promise<number> {
  const port = Number(option("port"));
  const out = option("out");
  const wait = Number(option("wait"));
  mkdirSync(out, { recursive: true });
  const cdp = await Cdp.open(await pageSocket(port, wait));
  try {
    await waitFor(cdp, READY, "a demonstração na aba Agentes, com sessões", wait);
    await evaluate(cdp, WATCH_INPUT);
    const runs: RunNumbers[] = [];
    for (const limit of LIMITS.runs) runs.push(await runRoute(cdp, limit.cpu, out));
    const still = await idle(cdp, 5, out);
    for (const run of runs) console.log(runLine(run));
    console.log(idleLine(still));
    writeFileSync(
      join(out, "numeros.json"),
      JSON.stringify({ runs, idle: still, limits: LIMITS }, null, 2),
    );
    const problems = judge(runs, still);
    for (const problem of problems) console.error(problem);
    return problems.length === 0 ? 0 : 1;
  } finally {
    cdp.close();
  }
}

main().then(
  (code) => process.exit(code),
  (error: unknown) => {
    console.error(error instanceof Error ? error.message : String(error));
    process.exit(1);
  },
);
