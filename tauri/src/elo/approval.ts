import { Channel, invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";

export type Approval = {
  id: number;
  action: string;
  what: string;
  summary: string[];
  confirms: string[];
  message: string | null;
  secondsLeft: number;
  signing: boolean;
};

export const approvalTexts = {
  why: "Pedido pelo elo. Aprove só se foi você que pediu.",
  confirms: "Você também aprova:",
  macSays: "O que o Mac diz que vai acontecer:",
  message: (action: string, characters: number) =>
    `${action === "session.start" ? "Mensagem inicial" : "Mensagem"}, ${characters === 1 ? "1 caractere" : `${characters} caracteres`}:`,
  signing: "Esperando o Windows Hello…",
  approve: "Aprovar com o Windows Hello",
  refuse: "Recusar",
} as const;

export function parseApproval(value: unknown): Approval | null {
  if (typeof value !== "object" || value === null || Array.isArray(value)) return null;
  const id: unknown = Reflect.get(value, "id");
  const action: unknown = Reflect.get(value, "action");
  const what: unknown = Reflect.get(value, "what");
  const summary: unknown = Reflect.get(value, "summary");
  const confirms: unknown = Reflect.get(value, "confirms");
  const message: unknown = Reflect.get(value, "message");
  const secondsLeft: unknown = Reflect.get(value, "secondsLeft");
  const signing: unknown = Reflect.get(value, "signing");
  if (
    typeof id !== "number" ||
    typeof action !== "string" ||
    typeof what !== "string" ||
    what === "" ||
    !Array.isArray(summary) ||
    !summary.every((line): line is string => typeof line === "string") ||
    !Array.isArray(confirms) ||
    !confirms.every((line): line is string => typeof line === "string") ||
    (message !== null && typeof message !== "string") ||
    typeof secondsLeft !== "number" ||
    typeof signing !== "boolean"
  ) {
    return null;
  }
  return { id, action, what, summary, confirms, message, secondsLeft, signing };
}

export function leftLine(seconds: number): string {
  const whole = Math.max(0, Math.floor(seconds));
  const minutes = Math.floor(whole / 60);
  const rest = String(whole % 60).padStart(2, "0");
  return `Vence em ${minutes}:${rest}`;
}

export type ApprovalSource = {
  watch: (on: (card: Approval | null) => void) => Promise<void>;
  answer: (id: number, yes: boolean) => Promise<boolean>;
};

export const coreApprovals: ApprovalSource = {
  watch: async (on) => {
    const onCard = new Channel<unknown>((message) => on(parseApproval(message)));
    await invoke("elo_approvals", { onCard });
  },
  answer: async (id, yes) => (await invoke("elo_answer", { id, yes })) === true,
};

export function useApproval(source: ApprovalSource = coreApprovals): Approval | null {
  const [card, setCard] = useState<Approval | null>(null);
  useEffect(() => {
    let current = true;
    source
      .watch((next) => {
        if (current) setCard(next);
      })
      .catch(() => {
        // Sem o canal, a tela fica sem cartão, e o executor recebe o fim do prazo.
      });
    return () => {
      current = false;
    };
  }, [source]);
  return card;
}
