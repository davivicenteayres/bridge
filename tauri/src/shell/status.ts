import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { answerKey, changeWatcher } from "../changes.ts";

export type ShellStatus = { demo: boolean; channels: boolean };

export const unknownStatus: ShellStatus = { demo: false, channels: false };

export const statusEvery = 15_000;

export function parseShellStatus(value: unknown): ShellStatus | null {
  if (typeof value !== "object" || value === null || Array.isArray(value)) return null;
  const { demo, channels } = value as Record<string, unknown>;
  if (typeof demo !== "boolean" || typeof channels !== "boolean") return null;
  return { demo, channels };
}

export type StatusSource = { read: () => Promise<unknown> };

export const coreStatus: StatusSource = { read: () => invoke("shell_status") };

export type Page = {
  hidden: () => boolean;
  onChange: (then: () => void) => () => void;
};

export const documentPage: Page = {
  hidden: () => document.visibilityState === "hidden",
  onChange: (then) => {
    document.addEventListener("visibilitychange", then);
    return () => document.removeEventListener("visibilitychange", then);
  },
};

export type Timers = {
  soon: (then: () => void) => () => void;
  every: (ms: number, then: () => void) => () => void;
};

export const windowTimers: Timers = {
  soon: (then) => {
    const id = window.setTimeout(then, 0);
    return () => window.clearTimeout(id);
  },
  every: (ms, then) => {
    const id = window.setInterval(then, ms);
    return () => window.clearInterval(id);
  },
};

export function lookWhileShown(
  look: () => void,
  page: Page,
  every: number,
  timers: Timers = windowTimers,
): () => void {
  let stopLooking: (() => void) | null = null;
  function show() {
    if (stopLooking !== null) return;
    const stopSoon = timers.soon(look);
    const stopEvery = timers.every(every, look);
    stopLooking = () => {
      stopSoon();
      stopEvery();
    };
  }
  function hide() {
    stopLooking?.();
    stopLooking = null;
  }
  function follow() {
    if (page.hidden()) hide();
    else show();
  }
  follow();
  const stopFollowing = page.onChange(follow);
  return () => {
    stopFollowing();
    hide();
  };
}

export function statusLook(
  source: StatusSource,
  keep: (status: ShellStatus) => void,
  alive: () => boolean = () => true,
): () => Promise<void> {
  const changed = changeWatcher();
  return async () => {
    try {
      const read = parseShellStatus(await source.read());
      if (alive() && read && changed(answerKey(read))) keep(read);
    } catch {
      // Sem resposta do núcleo, o rodapé fica com o que já sabia: um selo que some por um erro passageiro piscaria à toa.
    }
  };
}

export function useShellStatus(
  source: StatusSource = coreStatus,
  every: number = statusEvery,
  page: Page = documentPage,
): ShellStatus {
  const [status, setStatus] = useState<ShellStatus>(unknownStatus);
  useEffect(() => {
    let current = true;
    const look = statusLook(source, setStatus, () => current);
    const stop = lookWhileShown(() => void look(), page, every);
    return () => {
      current = false;
      stop();
    };
  }, [source, every, page]);
  return status;
}
