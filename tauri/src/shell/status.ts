import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { answerKey, changeWatcher } from "../changes.ts";
import { documentPage, lookWhileShown, type Page } from "./looking.ts";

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
