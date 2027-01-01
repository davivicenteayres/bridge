import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";

export type ShellStatus = { demo: boolean };

export const unknownStatus: ShellStatus = { demo: false };

export function parseShellStatus(value: unknown): ShellStatus | null {
  if (typeof value !== "object" || value === null || Array.isArray(value)) return null;
  const { demo } = value as Record<string, unknown>;
  return typeof demo === "boolean" ? { demo } : null;
}

export type StatusSource = { read: () => Promise<unknown> };

export const coreStatus: StatusSource = { read: () => invoke("shell_status") };

export async function readStatus(source: StatusSource): Promise<ShellStatus> {
  try {
    return parseShellStatus(await source.read()) ?? unknownStatus;
  } catch {
    return unknownStatus;
  }
}

export function useShellStatus(source: StatusSource = coreStatus): ShellStatus {
  const [status, setStatus] = useState<ShellStatus>(unknownStatus);
  useEffect(() => {
    let current = true;
    void readStatus(source).then((read) => {
      if (current) setStatus(read);
    });
    return () => {
      current = false;
    };
  }, [source]);
  return status;
}
