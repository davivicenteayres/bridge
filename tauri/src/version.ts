import { locale } from "./words/language.ts";
import { hereNow } from "./words/speaking.ts";

declare const BRIDGE_VERSION: string | undefined;

export const ours = typeof BRIDGE_VERSION === "string" ? BRIDGE_VERSION : "0.1.0";

const first = Date.UTC(2026, 0, 1);
const aDay = 86_400_000;
const dayOf = (at: number): string =>
  new Intl.DateTimeFormat(locale(), { dateStyle: "long", timeZone: "UTC" }).format(at);

export function versionLine(version: string): string {
  const [, day, minute] = /^0\.(\d{1,5})\.(\d{1,4})$/.exec(version) ?? [];
  if (day === undefined || Number(minute) >= 1440) return hereNow.version({ version });
  return hereNow.versionOf({ day: dayOf(first + Number(day) * aDay), version });
}
