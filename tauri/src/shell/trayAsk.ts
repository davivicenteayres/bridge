import { Channel, invoke } from "@tauri-apps/api/core";
import { useEffect } from "react";

export type TrayAsk = { id: number; ask: "free" | "wake" };

export function parseTrayAsk(value: unknown): TrayAsk | null {
  if (typeof value !== "object" || value === null || Array.isArray(value)) return null;
  const id: unknown = Reflect.get(value, "id");
  const ask: unknown = Reflect.get(value, "ask");
  if (typeof id !== "number" || (ask !== "free" && ask !== "wake")) return null;
  return { id, ask };
}

export type TrayAsks = {
  push: (ask: TrayAsk) => void;
  take: () => TrayAsk | null;
  subscribe: (on: () => void) => () => void;
};

export function trayAsks(): TrayAsks {
  let pending: TrayAsk | null = null;
  const listeners = new Set<() => void>();
  return {
    push(ask) {
      pending = ask;
      for (const on of listeners) on();
    },
    take() {
      const ask = pending;
      pending = null;
      return ask;
    },
    subscribe(on) {
      listeners.add(on);
      return () => {
        listeners.delete(on);
      };
    },
  };
}

export const noTrayAsks: TrayAsks = trayAsks();

export type TrayAskSource = (on: (ask: TrayAsk) => void) => Promise<void>;

export const coreTrayAsks: TrayAskSource = async (on) => {
  const onAsk = new Channel<unknown>((message) => {
    const ask = parseTrayAsk(message);
    if (ask) on(ask);
  });
  await invoke("tray_asks", { onAsk });
};

export function useTrayAsks(asks: TrayAsks, source: TrayAskSource = coreTrayAsks) {
  useEffect(() => {
    let current = true;
    source((ask) => {
      if (current) asks.push(ask);
    }).catch(() => {
      // Sem o canal, a tela segue sem os pedidos da bandeja; os botões da Ponte continuam valendo.
    });
    return () => {
      current = false;
    };
  }, [asks, source]);
}
