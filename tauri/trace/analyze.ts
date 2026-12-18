export type StepTime = { step: string; ms: number; settledMs: number; droppedFrames: number };

export type Report = {
  steps: StepTime[];
  longTasks: number[];
  frames: number;
  droppedFrames: number;
  idleSeconds: number;
  idleAnimationFrames: number;
  idleAnimations: number;
  reducedMotion: boolean;
  windowGlass: "mica" | "acrylic" | "nenhum";
};

export type Limits = {
  clickToFrameMs: number;
  settledMs: number;
  longTasks: number;
  droppedFrames: number;
  idleAnimationFrames: number;
  idleAnimations: number;
};

export const PREFIX = "Fluidez: ";

export const LIMITS: Limits = {
  clickToFrameMs: 50,
  settledMs: 500,
  longTasks: 1,
  droppedFrames: 16,
  idleAnimationFrames: 0,
  idleAnimations: 0,
};

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function count(value: unknown): number | null {
  return typeof value === "number" && Number.isInteger(value) && value >= 0 ? value : null;
}

function step(value: unknown): StepTime | null {
  if (!isRecord(value)) return null;
  const ms = count(value["ms"]);
  const settledMs = count(value["settledMs"]);
  const droppedFrames = count(value["droppedFrames"]);
  const name = value["step"];
  return typeof name === "string" &&
    ms !== null &&
    settledMs !== null &&
    droppedFrames !== null &&
    settledMs >= ms
    ? { step: name, ms, settledMs, droppedFrames }
    : null;
}

export function parseReport(value: unknown): Report | null {
  if (!isRecord(value)) return null;
  const { steps, longTasks, reducedMotion, windowGlass } = value;
  if (!Array.isArray(steps) || !Array.isArray(longTasks) || typeof reducedMotion !== "boolean")
    return null;
  if (windowGlass !== "mica" && windowGlass !== "acrylic" && windowGlass !== "nenhum") return null;
  const read = steps.map(step);
  const long = longTasks.map(count);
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
    longTasks: long.filter((each) => each !== null),
    frames,
    droppedFrames,
    idleSeconds,
    idleAnimationFrames,
    idleAnimations,
    reducedMotion,
    windowGlass,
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

export function summary(report: Report): string[] {
  const long =
    report.longTasks.length === 0
      ? "nenhuma"
      : `${report.longTasks.length} (${report.longTasks.join(", ")} ms)`;
  return [
    `do clique ao quadro: ${report.steps.map((each) => `${each.step} ${each.ms} ms`).join(" · ")}.`,
    `do clique ao fim da animação: ${report.steps.map((each) => `${each.step} ${each.settledMs} ms`).join(" · ")}.`,
    `quadros perdidos em cada passo, até o fim da animação: ${report.steps.map((each) => `${each.step} ${each.droppedFrames}`).join(" · ")}.`,
    `no roteiro: ${report.frames} quadros, ${report.droppedFrames} com mais de 25 ms de intervalo; tarefas acima de 50 ms: ${long}.`,
    `parada por ${report.idleSeconds} s: ${report.idleAnimationFrames} requestAnimationFrame e ${report.idleAnimations} animações rodando.`,
    report.reducedMotion
      ? "o sistema ou o Movimento da Bridge pediu menos movimento: nenhuma animação rodou."
      : "as animações rodaram: nem o sistema nem o Movimento da Bridge pediram menos movimento.",
    report.windowGlass === "nenhum"
      ? "vidro da janela: Nenhum, com o desfoque dos cartões em CSS (o caso mais caro)."
      : `vidro da janela: ${GLASS_NAMES[report.windowGlass]}, sem o desfoque dos cartões em CSS.`,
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
  if (report.longTasks.length > limits.longTasks)
    problems.push(
      `${report.longTasks.length} tarefas acima de 50 ms, o teto é ${limits.longTasks}.`,
    );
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
  return problems;
}
