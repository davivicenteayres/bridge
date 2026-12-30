import { useCallback, useEffect, useState } from "react";
import type { MacView } from "../mac/macView.ts";

const KEY = "bridge.homeComputer";

export type Kept = Pick<Storage, "getItem" | "setItem" | "removeItem">;
type Seen = Pick<MacView, "link" | "computer"> | null;

const isIdentity = (text: string | null | undefined): text is string =>
  typeof text === "string" && /^[0-9a-f]{64}$/.test(text);

export function heardAtHome(mac: Seen, kept: Kept): string | null {
  const isSaid = mac?.link === "live" && mac.computer !== undefined;
  const heard = isSaid ? mac.computer : kept.getItem(KEY);
  return isIdentity(heard) ? heard : null;
}

export function keepHome(mac: Seen, kept: Kept): void {
  if (mac?.link !== "live" || mac.computer === undefined) return;
  const heard = heardAtHome(mac, kept);
  if (heard === null) kept.removeItem(KEY);
  else kept.setItem(KEY, heard);
}

export const forgetHome = (kept: Pick<Kept, "getItem" | "setItem" | "removeItem">): void =>
  kept.removeItem(KEY);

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

export const holdsNext = (held: boolean, showsAway: boolean, isBusy: boolean): boolean =>
  showsAway || (held && isBusy);

export type Asks = (by: 1 | -1) => void;

export function useHeld(showsAway: boolean, isDoing: boolean) {
  const [asks, setAsks] = useState(0);
  const [held, setHeld] = useState(false);
  const isBusy = isDoing || asks > 0;
  const next = holdsNext(held, showsAway, isBusy);
  if (next !== held) setHeld(next);
  const onAsk: Asks = useCallback((by) => setAsks((before) => before + by), []);
  return {
    isHeld: !showsAway && next,
    letGo: () => setHeld(false),
    showAgain: () => setHeld(true),
    onAsk,
  };
}

export function useAsking(isAsking: boolean, onAsk: Asks | undefined): void {
  useEffect(() => {
    if (!isAsking || onAsk === undefined) return;
    onAsk(1);
    return () => onAsk(-1);
  }, [isAsking, onAsk]);
}
