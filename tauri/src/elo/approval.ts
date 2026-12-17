import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";

export type Approval = {
  id: number;
  action: string;
  what: string;
  summary: string[];
  secondsLeft: number;
  signing: boolean;
};

export const approvalTexts = {
  why: "Pedido pelo elo. Aprove só se foi você que pediu.",
  macSays: "O que o Mac diz que vai acontecer:",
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
  const secondsLeft: unknown = Reflect.get(value, "secondsLeft");
  const signing: unknown = Reflect.get(value, "signing");
  if (
    typeof id !== "number" ||
    typeof action !== "string" ||
    typeof what !== "string" ||
    what === "" ||
    !Array.isArray(summary) ||
    !summary.every((line): line is string => typeof line === "string") ||
    typeof secondsLeft !== "number" ||
    typeof signing !== "boolean"
  ) {
    return null;
  }
  return { id, action, what, summary, secondsLeft, signing };
}

export function leftLine(seconds: number): string {
  const whole = Math.max(0, Math.floor(seconds));
  const minutes = Math.floor(whole / 60);
  const rest = String(whole % 60).padStart(2, "0");
  return `Vence em ${minutes}:${rest}`;
}

export type ApprovalSource = {
  read: () => Promise<Approval | null>;
  watch: (on: (card: Approval | null) => void) => Promise<() => void>;
  answer: (id: number, yes: boolean) => Promise<boolean>;
};

export const coreApprovals: ApprovalSource = {
  read: async () => parseApproval(await invoke("elo_approval")),
  watch: (on) => listen<unknown>("elo-approval", (event) => on(parseApproval(event.payload))),
  answer: async (id, yes) => (await invoke("elo_answer", { id, yes })) === true,
};

export function useApproval(source: ApprovalSource = coreApprovals): Approval | null {
  const [card, setCard] = useState<Approval | null>(null);
  useEffect(() => {
    let current = true;
    let stop: (() => void) | null = null;
    source.read().then(
      (read) => {
        if (current) setCard(read);
      },
      () => {
        if (current) setCard(null);
      },
    );
    source
      .watch((next) => {
        if (current) setCard(next);
      })
      .then(
        (unlisten) => {
          if (current) stop = unlisten;
          else unlisten();
        },
        () => {
          if (current) setCard(null);
        },
      );
    return () => {
      current = false;
      stop?.();
    };
  }, [source]);
  return card;
}
