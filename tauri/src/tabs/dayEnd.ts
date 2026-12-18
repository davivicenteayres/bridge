import { Channel, invoke } from "@tauri-apps/api/core";
import { useCallback, useState } from "react";
import { advance, parseEvent, startProgress, type Progress } from "../bridge/windowsMode.ts";
import { plural } from "../history/history.ts";
import { parseStep, stepLine } from "../mac/moves.ts";

export type DayEndAsk = "park" | "parkNow" | "resume";

export type DayEndFacts = {
  mac: string[];
  macTerminal: string[];
  windows: string[];
  windowsFree: boolean;
  windowsParked: number;
  withMac: boolean;
};

export type DayEndResult = { windows: boolean | null; message: string };

export type DayEndProgress = { mac: string | null; windows: Progress };

export type DayEndSource = {
  run: (ask: DayEndAsk, withMac: boolean, onStep: (step: unknown) => void) => Promise<unknown>;
};

export const coreDayEnd: DayEndSource = {
  run: (ask, withMac, onStep) =>
    invoke("end_the_day_on_both", { ask, withMac, onStep: new Channel<unknown>(onStep) }),
};

export const helloLine = "Esperando o Windows Hello pro pedido ao Mac…";

export function startDayEnd(withMac: boolean): DayEndProgress {
  return { mac: withMac ? helloLine : null, windows: startProgress };
}

export function advanceDayEnd(progress: DayEndProgress, value: unknown): DayEndProgress {
  if (typeof value !== "object" || value === null) return progress;
  const side: unknown = Reflect.get(value, "side");
  const event: unknown = Reflect.get(value, "event");
  if (side === "mac") {
    const step = parseStep(event);
    return step ? { ...progress, mac: stepLine(step) } : progress;
  }
  if (side === "windows") {
    const mode = parseEvent(event);
    if (!mode) return progress;
    const windows = advance(progress.windows, mode);
    return {
      mac: progress.mac === helloLine ? "O Mac aceitou." : progress.mac,
      windows: { ...windows, finished: null },
    };
  }
  return progress;
}

export const dayEndLabel = "Fim do dia";

export function dayEndHeadline(facts: DayEndFacts): string {
  if (facts.windowsFree && facts.windowsParked > 0) {
    return `${plural(facts.windowsParked, "agente estacionado", "agentes estacionados")} no Windows`;
  }
  const running = facts.mac.length + facts.windows.length;
  if (running === 0) return "Nenhum agente rodando";
  return plural(running, "agente rodando", "agentes rodando");
}

export function dayEndDetail(facts: DayEndFacts): string {
  const mac = facts.withMac ? `Mac: ${facts.mac.length}` : "Mac sem resposta";
  const windows = facts.windowsFree ? "Windows livre" : `Windows: ${facts.windows.length}`;
  const open = facts.macTerminal.length;
  const terminal =
    open === 0 || !facts.withMac
      ? ""
      : ` ${open === 1 ? "A aberta" : `As ${open} abertas`} num terminal ${open === 1 ? "fica como está" : "ficam como estão"}.`;
  const how = facts.withMac
    ? `"Desligar tudo" estaciona cada um num ponto seguro, e "Retomar" traz de volta.`
    : `O Mac não responde: "Liberar só o Windows" desliga só os daqui, e o Mac fica como está.`;
  return `${mac} · ${windows}. ${how}${terminal}`;
}

export function offButton(facts: DayEndFacts): string {
  return facts.withMac ? "Desligar tudo" : "Liberar só o Windows";
}

export function offNowButton(facts: DayEndFacts): string {
  return facts.withMac ? "Desligar agora, sem esperar" : "Liberar agora";
}

export function confirmTitle(facts: DayEndFacts): string {
  return facts.withMac ? "Desligar todos os agentes?" : "Liberar só o Windows?";
}

export function confirmMessage(facts: DayEndFacts): string {
  const parts: string[] = [];
  if (facts.withMac && facts.mac.length > 0) parts.push(`No Mac: ${facts.mac.join(", ")}.`);
  if (facts.windows.length > 0) {
    parts.push(`No Windows: ${facts.windows.join(", ")}, e o Windows fica livre.`);
  }
  parts.push("São as sessões em segundo plano (claude --bg), inclusive as do Channels.");
  if (facts.withMac && facts.macTerminal.length > 0) {
    parts.push(`Ficam ligadas as abertas num terminal: ${facts.macTerminal.join(", ")}.`);
  }
  parts.push(`O assento de cada uma no canal fica guardado e volta no "Retomar".`);
  parts.push(
    facts.withMac
      ? "Primeiro o Mac pede o Windows Hello. Se você recusar, ou se o Mac disser não, nada muda em lado nenhum."
      : "O Mac não responde, então ele fica como está.",
  );
  return parts.join("\n\n");
}

export function canTurnOff(facts: DayEndFacts): boolean {
  return !facts.windowsFree && facts.mac.length + facts.windows.length > 0;
}

export function parseDayEnd(value: unknown): DayEndResult | null {
  if (typeof value !== "object" || value === null) return null;
  const message: unknown = Reflect.get(value, "message");
  const windows: unknown = Reflect.get(value, "windows");
  if (typeof message !== "string") return null;
  if (windows !== null && typeof windows !== "boolean") return null;
  return { windows, message };
}

const unknownAnswer = "A Bridge respondeu num formato que a tela não conhece.";

export type DayEnd = {
  running: DayEndAsk | null;
  progress: DayEndProgress | null;
  message: string | null;
  ok: boolean;
  run: (ask: DayEndAsk, withMac: boolean) => void;
};

export function useDayEnd(source: DayEndSource = coreDayEnd, after: () => void = () => {}): DayEnd {
  const [running, setRunning] = useState<DayEndAsk | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const [ok, setOk] = useState(false);
  const [progress, setProgress] = useState<DayEndProgress | null>(null);
  const run = useCallback(
    (ask: DayEndAsk, withMac: boolean) => {
      setRunning(ask);
      setMessage(null);
      setProgress(startDayEnd(withMac));
      source
        .run(ask, withMac, (step) =>
          setProgress((before) => advanceDayEnd(before ?? startDayEnd(withMac), step)),
        )
        .then(
          (answer) => {
            const result = parseDayEnd(answer);
            setOk(result?.windows === true);
            setMessage(result?.message ?? unknownAnswer);
          },
          (error: unknown) => {
            setOk(false);
            setMessage(error instanceof Error ? error.message : String(error));
          },
        )
        .finally(() => {
          setRunning(null);
          after();
        });
    },
    [source, after],
  );
  return { running, progress, message, ok, run };
}

export function runningLine(ask: DayEndAsk): string {
  return ask === "resume"
    ? "Retomando: o Mac primeiro, depois o Windows…"
    : "Desligando: o Mac primeiro, depois o Windows…";
}
