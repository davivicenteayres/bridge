import type { Computer } from "../computer.ts";
import type { AccountEnded, AccountMachine, VouchAsked } from "../host/people.ts";
import type { HostListed } from "../host/words.ts";
import { aSystem, nameOf } from "./hub.ts";

export type Asked = VouchAsked & { endsAt: number };

export type Vouching = { asked: Asked } & (
  | { at: "asking" }
  | { at: "confirming"; typed: string }
  | { at: "over"; said: Said; mayRetry?: boolean }
);

export type Said = { title: string; lines: string[]; isGood: boolean };

const bad = (title: string, ...lines: string[]): Said => ({ title, lines, isGood: false });
const there = "Comece de novo no computador novo.";
const elsewhere = bad("Já foi respondido em outro computador.");
const tooLate = bad("O tempo acabou", `Nada foi ligado. ${there}`);
const gone = bad("Este pedido já acabou", "Daqui, nada foi ligado.");
const notOpened = bad("Não deu para abrir a confirmação", "Nada foi ligado.");
const lookThere = "Veja no computador novo se ele ficou ligado. Se não ficou, comece de novo nele.";
const unsure = bad("Não sei se a autorização chegou", lookThere);

export function saidOf(ended: AccountEnded, here: Computer, on: string): Said | null {
  if (ended === "vouched")
    return {
      title: "Autorizado",
      lines: [`O computador novo já pode abrir agentes em ${on}.`],
      isGood: true,
    };
  if (ended === "givenUp" || ended === "cancelled") return null;
  if (typeof ended !== "object" || !("notDone" in ended)) return unsure;
  switch (ended.notDone) {
    case "noAnswer":
      return unsure;
    case "wrongNumber":
      return bad(
        "Os números não são iguais. Nada foi ligado.",
        "Se você digitou certo, pare: alguém pode estar no meio da ligação.",
        `Se foi engano, ${there.toLowerCase()} O número muda.`,
      );
    case "expired":
      return tooLate;
    case "tooManyTries":
    case "tooManyToday":
      return bad("Chega por hoje", "Foram muitas tentativas neste computador. Tente amanhã.");
    case "answeredElsewhere":
      return elsewhere;
    case "notThere":
      return gone;
    case "notAccepted":
      return bad(
        "Você não confirmou",
        `O ${here === "mac" ? "Touch ID" : "Windows Hello"} foi cancelado. Nada foi ligado. ${there}`,
      );
    case "failed":
      return bad("Não deu para autorizar", `Nada foi ligado. ${there}`);
    default:
      return bad("Não deu para autorizar", lookThere);
  }
}

const SOON = 3000;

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

const isOpen = (request: number, all: readonly Asked[]): boolean =>
  all.some((one) => one.request === request && !one.answered);

export function afterAnswer(
  asked: Asked,
  ended: AccountEnded,
  all: readonly Asked[],
  here: Computer,
  on: string,
): Vouching | null {
  const hasFailed = typeof ended === "object" && "notDone" in ended && ended.notDone === "failed";
  if (hasFailed && isOpen(asked.request, all))
    return { asked, at: "over", said: notOpened, mayRetry: true };
  const said = saidOf(ended, here, on);
  return said === null ? null : { asked, at: "over", said };
}

export function nextOf(
  now: Vouching | null,
  all: readonly Asked[],
  replied: ReadonlySet<number>,
  isTyping = false,
  at = 0,
): Vouching | null {
  if (now === null) return openIn(all, replied);
  if (now.at === "over" && now.mayRetry && !isOpen(now.asked.request, all))
    return { asked: now.asked, at: "over", said: now.said };
  if (now.at !== "asking") return now;
  const same = all.find(({ request }) => request === now.asked.request);
  if (same === undefined) {
    if (!isTyping) return openIn(all, replied);
    const isLate = at >= now.asked.endsAt - SOON;
    return { asked: now.asked, at: "over", said: isLate ? tooLate : gone };
  }
  return same.answered ? { asked: same, at: "over", said: elsewhere } : now;
}

const either = new Intl.ListFormat("pt-BR", { type: "disjunction" });
const systems = {
  mac: "no Mac",
  windows: "no Windows",
  linux: "no Linux",
  unknown: "em outro computador seu",
} as const;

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

export const confirms = (
  one: Pick<HostListed, "machine" | "controls">,
  all: readonly HostListed[],
): string[] =>
  one.controls
    ? all
        .filter((it) => !it.controls && !it.waiting && it.machine !== one.machine)
        .map(
          (it) =>
            `Para o tirar de “${nameOf(it)}”, você confirma a seguir. Saem também os que ele deixou entrar lá.`,
        )
    : [];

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
