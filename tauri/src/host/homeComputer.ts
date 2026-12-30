import { useEffect } from "react";
import type { MacView } from "../mac/macView.ts";

const KEY = "bridge.homeComputer";

export type Kept = Pick<Storage, "getItem" | "setItem" | "removeItem">;
type Seen = Pick<MacView, "link" | "computer"> | null;

const isIdentity = (text: string | null | undefined): text is string =>
  typeof text === "string" && /^[0-9a-f]{64}$/.test(text);

export function heardAtHome(mac: Seen, kept: Kept): string | null {
  const heard = mac?.link === "live" ? mac.computer : kept.getItem(KEY);
  return isIdentity(heard) ? heard : null;
}

export function keepHome(mac: Seen, kept: Kept): void {
  if (mac?.link !== "live") return;
  const heard = heardAtHome(mac, kept);
  if (heard === null) kept.removeItem(KEY);
  else kept.setItem(KEY, heard);
}

export function useHomeComputer(mac: Seen): string | null {
  useEffect(() => keepHome(mac, localStorage), [mac]);
  return heardAtHome(mac, localStorage);
}

export function useAway(isAway: boolean, onAway: (isAway: boolean) => void): void {
  useEffect(() => {
    onAway(isAway);
    return () => onAway(false);
  }, [isAway, onAway]);
}
