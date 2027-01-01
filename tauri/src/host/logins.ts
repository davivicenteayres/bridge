import { Channel, invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import type { Provider } from "./people.ts";

export type AskLogins = (onTold: (told: unknown) => void) => Promise<unknown>;

export const offeredUntold: readonly Provider[] = ["github"];

export const coreLogins: AskLogins = (onTold) =>
  invoke("host_logins", { onTold: new Channel<unknown>(onTold) });

export function parseLogins(told: unknown): readonly Provider[] | null {
  if (!Array.isArray(told)) return null;
  const known = (["github", "google"] as const).filter((one) => told.includes(one));
  return known.length > 0 ? known : null;
}

export function askLogins(
  isOffering: boolean,
  ask: AskLogins,
  put: (logins: readonly Provider[]) => void,
): () => void {
  if (!isOffering) return () => {};
  let isCurrent = true;
  ask((told) => {
    const logins = parseLogins(told);
    if (isCurrent && logins) put(logins);
  }).catch(() => {});
  return () => {
    isCurrent = false;
  };
}

export function useLogins(
  isOffering: boolean,
  ask: AskLogins = coreLogins,
): readonly Provider[] | null {
  const [logins, setLogins] = useState<readonly Provider[] | null>(null);
  useEffect(() => askLogins(isOffering, ask, setLogins), [isOffering, ask]);
  return logins;
}
