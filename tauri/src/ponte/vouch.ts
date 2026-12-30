import type { Computer } from "../computer.ts";
import type { AccountEnded, AccountMachine, VouchAsked } from "../host/people.ts";
import { aSystem } from "./hub.ts";

export type Asked = VouchAsked & { endsAt: number };

export type Vouching = { asked: Asked } & (
  | { at: "asking" }
  | { at: "confirming"; typed: string }
  | { at: "over"; said: Said }
);

export type Said = { title: string; lines: string[]; isGood: boolean };

const bad = (title: string, ...lines: string[]): Said => ({ title, lines, isGood: false });
const there = "Comece de novo no computador novo.";
const elsewhere = bad("Já foi respondido em outro computador.");

export function saidOf(ended: AccountEnded, here: Computer, on: string): Said | null {
  if (ended === "vouched")
    return {
      title: "Autorizado",
      lines: [`O computador novo já pode abrir agentes em ${on}.`],
      isGood: true,
    };
  if (ended === "givenUp" || ended === "cancelled") return null;
  if (typeof ended !== "object" || !("notDone" in ended))
    return bad(
      "Não sei se a autorização chegou",
      "Veja no computador novo se ele ficou ligado. Se não ficou, comece de novo nele.",
    );
  switch (ended.notDone) {
    case "wrongNumber":
      return bad(
        "Os números não são iguais. Nada foi ligado.",
        "Se você digitou certo, pare: alguém pode estar no meio da ligação.",
        `Se foi engano, ${there.toLowerCase()} O número muda.`,
      );
    case "expired":
      return bad("O tempo acabou", `Nada foi ligado. ${there}`);
    case "tooManyTries":
    case "tooManyToday":
      return bad("Chega por hoje", "Foram muitas tentativas neste computador. Tente amanhã.");
    case "answeredElsewhere":
      return elsewhere;
    case "notThere":
      return bad("Este pedido já acabou", "Daqui, nada foi ligado.");
    case "notAccepted":
      return bad(
        "Você não confirmou",
        `O ${here === "mac" ? "Touch ID" : "Windows Hello"} foi cancelado. Nada foi ligado. ${there}`,
      );
    default:
      return bad("Não deu para autorizar", `Nada foi ligado. ${there}`);
  }
}

export const timed = (all: readonly VouchAsked[], before: readonly Asked[], now: number): Asked[] =>
  all.map((one) => ({
    ...one,
    endsAt:
      before.find(({ request }) => request === one.request)?.endsAt ?? now + one.secondsLeft * 1000,
  }));

const openIn = (all: readonly Asked[], replied: ReadonlySet<number>): Vouching | null => {
  const asked = all.find((one) => !one.answered && !replied.has(one.request));
  return asked ? { asked, at: "asking" } : null;
};

export function nextOf(
  now: Vouching | null,
  all: readonly Asked[],
  replied: ReadonlySet<number>,
): Vouching | null {
  if (now === null) return openIn(all, replied);
  if (now.at !== "asking") return now;
  const same = all.find(({ request }) => request === now.asked.request);
  if (same === undefined) return openIn(all, replied);
  return same.answered ? { asked: same, at: "over", said: elsewhere } : now;
}

const either = new Intl.ListFormat("pt-BR", { type: "disjunction" });
const systems = { mac: "no Mac", windows: "no Windows", linux: "no Linux" } as const;

export function whereToVouch(
  by: readonly string[],
  names: Readonly<Record<string, string>>,
  machines: readonly Pick<AccountMachine, "machine" | "saysItIs">[],
): string {
  const unnamed: readonly string[] = [...Object.values(aSystem), "Outro computador"];
  const places = by.map((machine) => {
    const name = names[machine];
    if (name !== undefined && !unnamed.includes(name)) return `em “${name}”`;
    const seen = machines.find((one) => one.machine === machine);
    return seen ? systems[seen.saysItIs] : "em outro computador seu";
  });
  const all = [...new Set(places)];
  const where = all.length === 0 ? "em outro computador seu" : either.format(all);
  return `Agora abra a Bridge ${where} e digite lá este número.`;
}

export function leavesToo(
  vouched: readonly string[],
  names: Readonly<Record<string, string>>,
  on: string,
): string[] {
  const called = vouched.map((machine) =>
    names[machine] === undefined ? "Outro computador seu" : `“${names[machine]}”`,
  );
  return [...new Set(called)].map(
    (one) => `${one} também perde a ligação com “${on}”: entrou nele com o sim deste computador.`,
  );
}
