import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { documentPage, lookWhileShown } from "../shell/looking.ts";
import { staysAwake } from "../words/agents.ts";

const LOOKS_EVERY = 20_000;
const sources = ["noBattery", "pluggedIn", "onBattery"] as const;
export type PowerHere = (typeof sources)[number];
export type AwakeNote = { line: string; details: string };

export const readPower = (said: unknown): PowerHere =>
  sources.find((one) => one === said) ?? "noBattery";

export function awakeNote(guests: number, power: PowerHere): AwakeNote | null {
  if (guests <= 0) return null;
  const say = power === "onBattery" ? staysAwake.onBattery : staysAwake.line;
  const lid = power === "noBattery" ? [] : [staysAwake.lid()];
  return { line: say({ count: guests }), details: [staysAwake.windows(), ...lid].join(" ") };
}

export function useAwakeNote(guests: number): AwakeNote | null {
  const [power, setPower] = useState<PowerHere>("noBattery");
  const hasGuests = guests > 0;
  useEffect(() => {
    if (!hasGuests) return;
    const look = () => {
      void invoke("power_here")
        .then((said) => setPower(readPower(said)))
        .catch(() => {});
    };
    return lookWhileShown(look, documentPage, LOOKS_EVERY);
  }, [hasGuests]);
  return awakeNote(guests, power);
}
