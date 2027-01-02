export type Language = "pt" | "en";

export const SYSTEM = "system";

const isLanguage = (value: unknown): value is Language => value === "pt" || value === "en";

export function speaks(
  saved: string | null,
  hadBridge: boolean,
  preferred: readonly string[],
): Language {
  if (isLanguage(saved)) return saved;
  if (hadBridge && saved !== SYSTEM) return "pt";
  return preferred.map((tag) => tag.toLowerCase().split(/[-_]/)[0]).find(isLanguage) ?? "en";
}

let spoken: Language = "pt";

const watching = new Set<() => void>();

export const now = (): Language => spoken;
export const speak = (language: Language): void => {
  if (language === spoken) return;
  spoken = language;
  for (const tell of watching) tell();
};

export const watch = (tell: () => void): (() => void) => {
  watching.add(tell);
  return () => {
    watching.delete(tell);
  };
};

export const firstLanguage = (from: object): Language => {
  const told: unknown = Reflect.get(from, "bridgeLanguage");
  return isLanguage(told) ? told : "pt";
};

export const locale = (): string => (spoken === "pt" ? "pt-BR" : "en-US");

export const clock = (at: Date): string =>
  new Intl.DateTimeFormat("pt-BR", {
    hour: "2-digit",
    minute: "2-digit",
    hourCycle: "h23",
  }).format(at);

export const day = (at: Date, timeZone?: string): string =>
  new Intl.DateTimeFormat(locale(), {
    day: "numeric",
    month: "long",
    ...(timeZone === undefined ? {} : { timeZone }),
  }).format(at);

export type Spoken<Words> = Words extends { pt: string; en: string }
  ? string
  : { readonly [Key in keyof Words]: Spoken<Words[Key]> };

type Leaf = { pt: string; en: string };
const isLeaf = (value: object): value is Leaf => "pt" in value && "en" in value;

export function spokenOf<Words extends object>(words: Words): Spoken<Words> {
  const said = {};
  for (const [key, value] of Object.entries(words) as [string, object][]) {
    const inner = isLeaf(value) ? null : spokenOf(value);
    Object.defineProperty(said, key, {
      enumerable: true,
      get: () => (isLeaf(value) ? value[spoken] : inner),
    });
  }
  return said as Spoken<Words>;
}
