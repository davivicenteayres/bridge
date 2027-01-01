declare const BRIDGE_VERSION: string | undefined;

export const ours = typeof BRIDGE_VERSION === "string" ? BRIDGE_VERSION : "0.1.0";

const first = Date.UTC(2026, 0, 1);
const aDay = 86_400_000;
const words = new Intl.DateTimeFormat("pt-BR", { dateStyle: "long", timeZone: "UTC" });

export function versionLine(version: string): string {
  const [, day, minute] = /^0\.(\d{1,5})\.(\d{1,4})$/.exec(version) ?? [];
  if (day === undefined || Number(minute) >= 1440) return `Versão ${version}`;
  return `Versão de ${words.format(first + Number(day) * aDay)} (${version})`;
}
