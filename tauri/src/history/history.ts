import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState } from "react";
import { strange, why } from "../presets/presets.ts";

export type ReturnState = "returned" | "notSeen" | "pending";

export type HistoryLine = {
  id: string;
  name: string;
  project: string;
  sessionId: string;
  state: ReturnState;
};

export type HistoryCard = {
  id: string;
  startedAt: Date;
  endedAt: Date | null;
  open: boolean;
  agents: HistoryLine[];
};

export type HistoryData = { sessions: HistoryCard[]; problems: string[] };

export type HistoryState =
  | { state: "looking" }
  | { state: "seen"; history: HistoryData; now: Date }
  | { state: "failed"; why: string };

const states: readonly ReturnState[] = ["returned", "notSeen", "pending"];

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function text(value: unknown): string | null {
  return typeof value === "string" ? value : null;
}

function date(value: unknown): Date | null {
  if (typeof value !== "string") return null;
  const parsed = new Date(value);
  return Number.isNaN(parsed.getTime()) ? null : parsed;
}

function parseLine(raw: unknown): HistoryLine | null {
  if (!isRecord(raw)) return null;
  const id = text(raw["id"]);
  const name = text(raw["name"]);
  const project = text(raw["project"]);
  const sessionId = text(raw["sessionId"]);
  const state = states.find((known) => known === raw["state"]);
  if (id === null || name === null || project === null || sessionId === null || !state) {
    return null;
  }
  return { id, name, project, sessionId, state };
}

function parseCard(raw: unknown): HistoryCard | null {
  if (!isRecord(raw) || !Array.isArray(raw["agents"])) return null;
  const id = text(raw["id"]);
  const startedAt = date(raw["startedAt"]);
  const endedAt = raw["endedAt"] === undefined ? null : date(raw["endedAt"]);
  const open = raw["open"];
  if (id === null || startedAt === null || typeof open !== "boolean") return null;
  if (raw["endedAt"] !== undefined && endedAt === null) return null;
  const agents = raw["agents"].map(parseLine);
  if (agents.some((line) => line === null)) return null;
  return { id, startedAt, endedAt, open, agents: agents.filter((line) => line !== null) };
}

export function parseHistory(raw: unknown): HistoryData | null {
  if (!isRecord(raw) || !Array.isArray(raw["sessions"]) || !Array.isArray(raw["problems"])) {
    return null;
  }
  const problems = raw["problems"];
  if (!problems.every((problem) => typeof problem === "string")) return null;
  const sessions = raw["sessions"].map(parseCard);
  if (sessions.some((card) => card === null)) return null;
  return { sessions: sessions.filter((card) => card !== null), problems };
}

const two = (n: number) => String(n).padStart(2, "0");

function sameDay(a: Date, b: Date): boolean {
  return (
    a.getFullYear() === b.getFullYear() &&
    a.getMonth() === b.getMonth() &&
    a.getDate() === b.getDate()
  );
}

export function day(when: Date, now: Date): string {
  const time = `${two(when.getHours())}:${two(when.getMinutes())}`;
  if (sameDay(when, now)) return `hoje ${time}`;
  const yesterday = new Date(now);
  yesterday.setDate(now.getDate() - 1);
  if (sameDay(when, yesterday)) return `ontem ${time}`;
  const shown = new Intl.DateTimeFormat("pt-BR", {
    weekday: "short",
    day: "numeric",
    month: "short",
  }).format(when);
  return `${shown} ${time}`;
}

export function running(seconds: number): string {
  if (seconds < 60) return "agora";
  if (seconds < 3600) return `${Math.floor(seconds / 60)} min`;
  if (seconds < 86400) {
    const hours = Math.floor(seconds / 3600);
    const minutes = Math.floor((seconds % 3600) / 60);
    return minutes === 0 ? `${hours} h` : `${hours} h ${minutes} min`;
  }
  return `${Math.floor(seconds / 86400)} d ${Math.floor((seconds % 86400) / 3600)} h`;
}

export function plural(n: number, one: string, many: string): string {
  return `${n} ${n === 1 ? one : many}`;
}

export function titleOf(card: HistoryCard, now: Date): string {
  if (card.endedAt === null) {
    if (card.open) return `Desde ${day(card.startedAt, now)} · o Windows ainda está livre`;
    return `${day(card.startedAt, now)} · terminou sem retomar`;
  }
  const seconds = Math.floor((card.endedAt.getTime() - card.startedAt.getTime()) / 1000);
  return `${day(card.startedAt, now)} → ${day(card.endedAt, now)} · ${running(seconds)}`;
}

export function returnedCount(card: HistoryCard): number {
  return card.agents.filter((line) => line.state === "returned").length;
}

export function summaryOf(card: HistoryCard): string {
  if (card.agents.length === 0) return "";
  if (card.open) return `${plural(card.agents.length, "agente", "agentes")} esperando`;
  return `${returnedCount(card)} de ${card.agents.length} voltaram`;
}

export function summaryTint(card: HistoryCard): "green" | "orange" | "secondary" {
  if (card.open) return "secondary";
  return returnedCount(card) === card.agents.length ? "green" : "orange";
}

export const stateWords: Record<
  ReturnState,
  { label: string; tint: "green" | "orange" | "secondary"; mark: string }
> = {
  returned: { label: "voltou", tint: "green", mark: "✓" },
  notSeen: { label: "sem sinal", tint: "orange", mark: "?" },
  pending: { label: "esperando", tint: "secondary", mark: "⌛" },
};

export type HistoryCalls = { read: () => Promise<unknown> };

export const coreHistory: HistoryCalls = { read: () => invoke("game_history") };

export function useHistory(calls: HistoryCalls = coreHistory): HistoryState {
  const [history, setHistory] = useState<HistoryState>({ state: "looking" });

  const look = useCallback(async () => {
    try {
      const parsed = parseHistory(await calls.read());
      setHistory(
        parsed
          ? { state: "seen", history: parsed, now: new Date() }
          : { state: "failed", why: strange },
      );
    } catch (error) {
      setHistory({ state: "failed", why: why(error) });
    }
  }, [calls]);

  useEffect(() => {
    const first = window.setTimeout(() => void look(), 0);
    return () => window.clearTimeout(first);
  }, [look]);

  return history;
}
