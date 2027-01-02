export type StepTime = {
  step: string;
  ms: number;
  scriptMs: number;
  settledMs: number;
  droppedFrames: number;
};

export type SlowFrame = {
  step: string;
  ms: number;
  blockingMs: number;
  beforeRenderMs: number;
  callbacksMs: number;
  layoutPaintMs: number;
};

export type LongTask = { ms: number; startMs: number; step: string | null };

export type WarmMark = {
  fromMs: number;
  commitMs: number;
  toMs: number;
  step: string | null;
};

export type WarmUps = {
  presets: WarmMark | null;
  sheet: WarmMark | null;
  ponte: WarmMark | null;
  routeFromMs: number;
  routeToMs: number;
  firstFrameMs: number | null;
};

export type Report = {
  steps: StepTime[];
  slowFrames: SlowFrame[];
  longTasks: LongTask[];
  frames: number;
  droppedFrames: number;
  idleSeconds: number;
  idleAnimationFrames: number;
  idleAnimations: number;
  reducedMotion: boolean;
  windowGlass: "mica" | "acrylic" | "nenhum";
  warmUps: WarmUps;
};

export type Limits = {
  clickToFrameMs: number;
  settledMs: number;
  longTasks: number;
  droppedFrames: number;
  idleAnimationFrames: number;
  idleAnimations: number;
  warmReadyMs: number;
  warmTaskMs: number;
};

export const PREFIX = "Fluidez: ";

export const LIMITS: Limits = {
  clickToFrameMs: 50,
  settledMs: 500,
  longTasks: 1,
  droppedFrames: 16,
  idleAnimationFrames: 0,
  idleAnimations: 0,
  warmReadyMs: 3000,
  warmTaskMs: 100,
};

export const WARM_UP_LIMITS: Limits = {
  ...LIMITS,
  clickToFrameMs: Infinity,
  settledMs: Infinity,
  longTasks: Infinity,
  droppedFrames: Infinity,
  warmReadyMs: Infinity,
  warmTaskMs: Infinity,
};

export function warmUpSummary(report: Report): string {
  const over = judge(report, LIMITS);
  return [
    "### Trace de aquecimento: a primeira passagem nesta máquina",
    "",
    "Não reprova por tempo; os três que contam vêm depois, com os tetos de sempre.",
    "",
    "| Passo | Do clique ao quadro (ms) | Até o fim da animação (ms) |",
    "|---|---|---|",
    ...report.steps.map((each) => `| ${each.step} | ${each.ms} | ${each.settledMs} |`),
    "",
    over.length === 0 ? "Nenhum número passou do teto." : `Passaria do teto em: ${over.join(" ")}`,
    "",
  ].join("\n");
}

const SHEET_STEPS = ["abrir a folha Novo agente", "fechar a folha", "apertar Parar", "Cancelar"];

export function springSummary(report: Report): string {
  const sheets = report.steps.filter((each) => SHEET_STEPS.includes(each.step));
  return [
    "### As folhas com a mola, forçada nesta máquina sem placa gráfica",
    "",
    "| Passo | Quadros tarde | Até o fim da animação (ms) |",
    "|---|---|---|",
    ...sheets.map((each) => `| ${each.step} | ${each.droppedFrames} | ${each.settledMs} |`),
    "",
    "Não reprova: a mola não foi medida numa placa gráfica. Sem placa, a Bridge abre as folhas logo.",
    "",
  ].join("\n");
}

export function springProblems(report: Report): string[] {
  const moved = report.steps.filter(
    (each) => SHEET_STEPS.includes(each.step) && each.settledMs >= 250,
  );
  return moved.length === SHEET_STEPS.length
    ? []
    : [`a mola devia andar nas ${SHEET_STEPS.length} vezes, e andou em ${moved.length}.`];
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function count(value: unknown): number | null {
  return typeof value === "number" && Number.isInteger(value) && value >= 0 ? value : null;
}

function step(value: unknown): StepTime | null {
  if (!isRecord(value)) return null;
  const ms = count(value["ms"]);
  const scriptMs = count(value["scriptMs"]);
  const settledMs = count(value["settledMs"]);
  const droppedFrames = count(value["droppedFrames"]);
  const name = value["step"];
  return typeof name === "string" &&
    ms !== null &&
    scriptMs !== null &&
    settledMs !== null &&
    droppedFrames !== null &&
    settledMs >= ms
    ? { step: name, ms, scriptMs, settledMs, droppedFrames }
    : null;
}

function slowFrame(value: unknown): SlowFrame | null {
  if (!isRecord(value) || typeof value["step"] !== "string") return null;
  const [ms, blockingMs, beforeRenderMs, callbacksMs, layoutPaintMs] = [
    "ms",
    "blockingMs",
    "beforeRenderMs",
    "callbacksMs",
    "layoutPaintMs",
  ].map((key) => count(value[key]));
  if (
    ms === null ||
    ms === undefined ||
    blockingMs === null ||
    blockingMs === undefined ||
    beforeRenderMs === null ||
    beforeRenderMs === undefined ||
    callbacksMs === null ||
    callbacksMs === undefined ||
    layoutPaintMs === null ||
    layoutPaintMs === undefined
  )
    return null;
  return { step: value["step"], ms, blockingMs, beforeRenderMs, callbacksMs, layoutPaintMs };
}

function longTask(value: unknown): LongTask | null {
  if (!isRecord(value)) return null;
  const ms = count(value["ms"]);
  const startMs = count(value["startMs"]);
  const during = value["step"];
  if (ms === null || startMs === null) return null;
  if (during !== null && typeof during !== "string") return null;
  return { ms, startMs, step: during };
}

function warmMark(value: unknown): WarmMark | null | undefined {
  if (value === null) return null;
  if (!isRecord(value)) return undefined;
  const fromMs = count(value["fromMs"]);
  const commitMs = count(value["commitMs"]);
  const toMs = count(value["toMs"]);
  const during = value["step"];
  if (fromMs === null || commitMs === null || toMs === null) return undefined;
  if (commitMs < fromMs || toMs < commitMs) return undefined;
  if (during !== null && typeof during !== "string") return undefined;
  return { fromMs, commitMs, toMs, step: during };
}

function warmUps(value: unknown): WarmUps | null {
  if (!isRecord(value)) return null;
  const presets = warmMark(value["presets"]);
  const sheet = warmMark(value["sheet"]);
  const ponte = warmMark(value["ponte"]);
  const routeFromMs = count(value["routeFromMs"]);
  const routeToMs = count(value["routeToMs"]);
  if (presets === undefined || sheet === undefined || ponte === undefined) return null;
  if (routeFromMs === null || routeToMs === null || routeToMs < routeFromMs) return null;
  const firstFrame = value["firstFrameMs"];
  const firstFrameMs = firstFrame === null ? null : count(firstFrame);
  if (firstFrame !== null && firstFrameMs === null) return null;
  return { presets, sheet, ponte, routeFromMs, routeToMs, firstFrameMs };
}

export function parseReport(value: unknown): Report | null {
  if (!isRecord(value)) return null;
  const { steps, longTasks, slowFrames, reducedMotion, windowGlass } = value;
  if (
    !Array.isArray(steps) ||
    !Array.isArray(longTasks) ||
    !Array.isArray(slowFrames) ||
    typeof reducedMotion !== "boolean"
  )
    return null;
  if (windowGlass !== "mica" && windowGlass !== "acrylic" && windowGlass !== "nenhum") return null;
  const slow = slowFrames.map(slowFrame);
  if (slow.some((each) => each === null)) return null;
  const warm = warmUps(value["warmUps"]);
  if (warm === null) return null;
  const read = steps.map(step);
  const long = longTasks.map(longTask);
  const numbers = [
    "frames",
    "droppedFrames",
    "idleSeconds",
    "idleAnimationFrames",
    "idleAnimations",
  ].map((key) => count(value[key]));
  const [frames, droppedFrames, idleSeconds, idleAnimationFrames, idleAnimations] = numbers;
  if (read.some((each) => each === null) || long.some((each) => each === null)) return null;
  if (
    frames === null ||
    frames === undefined ||
    droppedFrames === null ||
    droppedFrames === undefined ||
    idleSeconds === null ||
    idleSeconds === undefined ||
    idleAnimationFrames === null ||
    idleAnimationFrames === undefined ||
    idleAnimations === null ||
    idleAnimations === undefined
  )
    return null;
  return {
    steps: read.filter((each) => each !== null),
    slowFrames: slow.filter((each) => each !== null),
    longTasks: long.filter((each) => each !== null),
    frames,
    droppedFrames,
    idleSeconds,
    idleAnimationFrames,
    idleAnimations,
    reducedMotion,
    windowGlass,
    warmUps: warm,
  };
}

export function reportFromLog(text: string): Report | null {
  const line = text
    .split(/\r?\n/)
    .filter((each) => each.includes(PREFIX))
    .at(-1);
  if (line === undefined) return null;
  try {
    return parseReport(JSON.parse(line.slice(line.indexOf(PREFIX) + PREFIX.length)));
  } catch {
    // Uma linha que não é JSON não é um relatório: o judge diz que não achou nenhum.
    return null;
  }
}

const WARM_NAMES = {
  presets: "a Presets",
  sheet: "a folha Novo agente",
  ponte: "a Ponte",
} as const;

const WARM = ["presets", "sheet", "ponte"] as const;

function warmWords(name: keyof typeof WARM_NAMES, mark: WarmMark | null, warm: WarmUps): string {
  if (mark === null) return `${WARM_NAMES[name]} não aqueceu`;
  const inside = mark.fromMs < warm.routeToMs && mark.toMs > warm.routeFromMs;
  const where =
    mark.step !== null
      ? `dentro do roteiro, no passo ${mark.step}`
      : inside
        ? "dentro do roteiro, numa pausa entre passos"
        : "fora do roteiro";
  return `${WARM_NAMES[name]} de ${mark.fromMs} a ${mark.toMs} ms (${mark.toMs - mark.fromMs} ms: ${mark.commitMs - mark.fromMs} até o commit e ${mark.toMs - mark.commitMs} dele aos 2 quadros), ${where}`;
}

export function warmLine(warm: WarmUps): string {
  const firstFrame =
    warm.firstFrameMs === null
      ? "a página não disse quando fez o 1º quadro"
      : `o 1º quadro da página foi aos ${warm.firstFrameMs} ms`;
  return `aquecimento, em ms desde a abertura: ${firstFrame}; ${WARM.map((name) => warmWords(name, warm[name], warm)).join("; ")}; o roteiro foi de ${warm.routeFromMs} a ${warm.routeToMs} ms.`;
}

function within(task: LongTask, mark: WarmMark | null): boolean {
  return mark !== null && task.startMs < mark.toMs && task.startMs + task.ms > mark.fromMs;
}

export function taskPlace(task: LongTask, warm: WarmUps): string {
  if (task.step !== null) return `no passo ${task.step}`;
  const warming = WARM.find((name) => within(task, warm[name]));
  if (warming) return `no aquecimento d${WARM_NAMES[warming]}`;
  if (warm.firstFrameMs !== null && task.startMs < warm.firstFrameMs)
    return "antes do 1º quadro da página";
  if (task.startMs < warm.routeFromMs) return "antes do roteiro";
  if (task.startMs >= warm.routeToMs) return "depois do roteiro, na parada";
  return "no roteiro, entre passos";
}

export function summary(report: Report): string[] {
  const long =
    report.longTasks.length === 0
      ? "nenhuma"
      : `${report.longTasks.length} (${report.longTasks
          .map((task) => `${task.ms} ms aos ${task.startMs} ms, ${taskPlace(task, report.warmUps)}`)
          .join("; ")})`;
  return [
    `do clique ao quadro: ${report.steps.map((each) => `${each.step} ${each.ms} ms (script ${each.scriptMs})`).join(" · ")}.`,
    `do clique ao fim da animação: ${report.steps.map((each) => `${each.step} ${each.settledMs} ms`).join(" · ")}.`,
    `quadros perdidos em cada passo, até o fim da animação: ${report.steps.map((each) => `${each.step} ${each.droppedFrames}`).join(" · ")}.`,
    `no roteiro: ${report.frames} quadros, ${report.droppedFrames} com mais de 25 ms de intervalo.`,
    `tarefas acima de 50 ms, da abertura ao fim da parada: ${long}.`,
    `quadros acima de 50 ms: ${
      report.slowFrames.length === 0
        ? "nenhum"
        : report.slowFrames
            .map(
              (each) =>
                `${each.step} ${each.ms} ms (antes da pintura ${each.beforeRenderMs}, callbacks ${each.callbacksMs}, estilo, layout e pintura ${each.layoutPaintMs}, bloqueando ${each.blockingMs})`,
            )
            .join(" · ")
    }.`,
    `parada por ${report.idleSeconds} s: ${report.idleAnimationFrames} requestAnimationFrame e ${report.idleAnimations} animações rodando.`,
    report.reducedMotion
      ? "o sistema ou o Movimento da Bridge pediu menos movimento: nenhuma animação rodou."
      : "as animações rodaram: nem o sistema nem o Movimento da Bridge pediram menos movimento.",
    report.windowGlass === "nenhum"
      ? "vidro da janela: Nenhum, com o desfoque dos cartões em CSS (o caso mais caro)."
      : `vidro da janela: ${GLASS_NAMES[report.windowGlass]}, sem o desfoque dos cartões em CSS.`,
    warmLine(report.warmUps),
  ];
}

export type Expected = { motion: "required" | "noted"; glass: Report["windowGlass"] | null };

export const NOTHING_EXPECTED: Expected = { motion: "noted", glass: null };

const GLASS_NAMES: Record<Report["windowGlass"], string> = {
  mica: "Mica",
  acrylic: "Acrylic",
  nenhum: "Nenhum",
};

export function parseGlass(word: string | undefined): Report["windowGlass"] | null {
  return word === "mica" || word === "acrylic" || word === "nenhum" ? word : null;
}

export function judge(
  report: Report,
  limits: Limits = LIMITS,
  expected: Expected = NOTHING_EXPECTED,
): string[] {
  const problems: string[] = [];
  if (report.steps.length === 0 || report.frames === 0)
    problems.push("o roteiro não trouxe nenhum passo ou nenhum quadro.");
  for (const each of report.steps) {
    if (each.ms > limits.clickToFrameMs)
      problems.push(
        `${each.step} levou ${each.ms} ms do clique ao quadro, o teto é ${limits.clickToFrameMs} ms.`,
      );
    if (each.settledMs > limits.settledMs)
      problems.push(
        `${each.step} levou ${each.settledMs} ms do clique ao fim da animação, o teto é ${limits.settledMs} ms.`,
      );
  }
  const warming = (task: LongTask) => WARM.some((name) => within(task, report.warmUps[name]));
  const counted = report.longTasks.filter((task) => !warming(task));
  if (counted.length > limits.longTasks)
    problems.push(
      `${counted.length} tarefas acima de 50 ms fora dos aquecimentos, o teto é ${limits.longTasks}.`,
    );
  for (const task of report.longTasks) {
    if (warming(task) && task.ms > limits.warmTaskMs)
      problems.push(
        `uma tarefa de ${task.ms} ms ${taskPlace(task, report.warmUps)}, o teto do aquecimento é ${limits.warmTaskMs}.`,
      );
  }
  if (report.droppedFrames > limits.droppedFrames)
    problems.push(`${report.droppedFrames} quadros perdidos, o teto é ${limits.droppedFrames}.`);
  if (report.idleAnimationFrames > limits.idleAnimationFrames)
    problems.push(
      `parada, a página pediu ${report.idleAnimationFrames} requestAnimationFrame, o teto é ${limits.idleAnimationFrames}.`,
    );
  if (report.reducedMotion && expected.motion === "required")
    problems.push(
      "o sistema ou o Movimento da Bridge pediu menos movimento, então o trace não mediu as animações, e o -TurnOnMotion devia tê-las ligado.",
    );
  if (expected.glass !== null && report.windowGlass !== expected.glass)
    problems.push(
      `o trace rodou com o vidro da janela ${GLASS_NAMES[report.windowGlass]}, e o pedido era ${GLASS_NAMES[expected.glass]}.`,
    );
  if (report.idleAnimations > limits.idleAnimations)
    problems.push(
      `parada, ${report.idleAnimations} animações seguiam rodando, o teto é ${limits.idleAnimations}.`,
    );
  for (const name of WARM) {
    const mark = report.warmUps[name];
    if (mark === null) problems.push(`${WARM_NAMES[name]} não aqueceu.`);
    else if (mark.toMs - (report.warmUps.firstFrameMs ?? 0) > limits.warmReadyMs)
      problems.push(
        `${WARM_NAMES[name]} terminou de aquecer ${mark.toMs - (report.warmUps.firstFrameMs ?? 0)} ms depois do 1º quadro da página (aos ${mark.toMs} ms da abertura), o teto é ${limits.warmReadyMs}.`,
      );
  }
  return problems;
}
