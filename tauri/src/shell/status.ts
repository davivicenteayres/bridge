import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";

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

export function useShellStatus(
  source: StatusSource = coreStatus,
  every: number = statusEvery,
): ShellStatus {
  const [status, setStatus] = useState<ShellStatus>(unknownStatus);
  useEffect(() => {
    let current = true;
    async function look() {
      try {
        const read = parseShellStatus(await source.read());
        if (current && read) setStatus(read);
      } catch {
        // Sem resposta do núcleo, o rodapé fica com o que já sabia: um selo que some por um erro passageiro piscaria à toa.
      }
    }
    const first = window.setTimeout(() => void look(), 0);
    const again = window.setInterval(() => void look(), every);
    return () => {
      current = false;
      window.clearTimeout(first);
      window.clearInterval(again);
    };
  }, [source, every]);
  return status;
}
