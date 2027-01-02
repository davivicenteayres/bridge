import { useEffect, useState } from "react";
import { corePairing, type KeyView, type PairSource } from "../elo/pairing.ts";
import { heardAtHome, type Kept } from "../host/homeComputer.ts";
import type { MacView } from "./macView.ts";

type Seen = Pick<MacView, "link" | "computer" | "problem"> | null;

export const MAC_WAS_HERE = "bridge.macWasHere";

export function rememberMac(mac: Seen, kept: Kept): void {
  if (mac !== null && mac.link !== "notLinked") kept.setItem(MAC_WAS_HERE, "1");
}

export function neverHadMac(mac: Seen, kept: Kept, key: KeyView): boolean {
  if (mac === null || mac.link !== "notLinked" || mac.problem !== null) return false;
  if (key.state !== "read" || key.hasKey) return false;
  if (kept.getItem(MAC_WAS_HERE) !== null) return false;
  return heardAtHome(mac, kept) === null;
}

export function useNeverHadMac(
  mac: Seen,
  source: Pick<PairSource, "keyState"> = corePairing,
): boolean {
  const [key, setKey] = useState<KeyView>({ state: "reading" });
  const link = mac?.link ?? null;
  useEffect(() => {
    if (link !== "notLinked") return;
    let isHere = true;
    source.keyState().then(
      (read) => {
        if (isHere) setKey(read);
      },
      () => false,
    );
    return () => {
      isHere = false;
    };
  }, [source, link]);
  useEffect(() => rememberMac(mac, localStorage), [mac]);
  return typeof localStorage !== "undefined" && neverHadMac(mac, localStorage, key);
}
