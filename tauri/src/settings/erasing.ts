import { invoke } from "@tauri-apps/api/core";

export const eraseTexts = {
  title: "Apagar os dados da Bridge neste computador",
  about:
    "Para vender, dar ou começar de novo. O que é seu fica: os agentes, as conversas e o código.",
  button: "Apagar…",
  question: "Apagar os dados da Bridge neste computador?",
  goesTitle: "O que sai",
  goes: [
    "As ligações com os seus outros computadores. Este sai da sua conta.",
    "As chaves, os presets, os ajustes, o histórico e o log.",
    "Abrir a Bridge com o computador.",
  ],
  staysTitle: "O que fica",
  stays: ["Os agentes abertos, as conversas e o código.", "O programa. Ele fecha no fim."],
  warning: "Não dá para desfazer.",
  cancel: "Cancelar",
  confirm: "Apagar",
  busy: "Apagando…",
  close: "Fechar",
  again: "Tentar de novo",
  failed: "Não consegui abrir o programa que apaga os dados. Nada foi apagado.",
  closes: "A Bridge fecha agora.",
} as const;

export type ErasingSource = { erase: () => Promise<readonly string[]> };

export function refusedLines(error: unknown): readonly string[] {
  const lines = Array.isArray(error)
    ? error.filter((line): line is string => typeof line === "string" && line !== "")
    : [];
  return lines.length > 0 ? lines : [eraseTexts.failed];
}

export const coreErasing: ErasingSource = {
  erase: () => invoke("erase_here").then(() => [], refusedLines),
};
