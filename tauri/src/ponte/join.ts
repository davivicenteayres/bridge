import type { Computer } from "../computer.ts";
import type { AccountEnded, AccountNews, Met } from "../host/people.ts";

export type Joining =
  | { at: "calling" }
  | { at: "waiting" }
  | { at: "numbers"; met: Met; endsAt: number }
  | { at: "confirming"; met: Met; endsAt: number; typed: string }
  | { at: "theirs"; met: Met; endsAt: number }
  | { at: "vouch"; met: Met; endsAt: number; by: string[] }
  | { at: "joined"; machine: string }
  | { at: "unsure" }
  | { at: "failed"; why: Failure; step: number };

export const STEPS = [
  "Achou o computador",
  "Trocou as chaves",
  "Conferiu os números",
  "Abriu a ponte",
] as const;

export type After = "again" | "account" | "close";
export type Failure = { title: string; lines: string[]; first: After; second: After | null };

export const calling: Joining = { at: "calling" };
export const waiting: Joining = { at: "waiting" };

const again = (title: string, line: string): Failure => ({
  title,
  lines: [line],
  first: "again",
  second: null,
});
const account = (title: string, line: string): Failure => ({
  title,
  lines: [line],
  first: "account",
  second: null,
});
const inBoth = "Comece de novo nos dois.";

const FORGOTTEN = "Este computador foi esquecido";

export function failureOf(ended: AccountEnded, here: Computer): Failure {
  const why = typeof ended === "object" && "notDone" in ended ? ended.notDone : null;
  switch (why) {
    case "wrongNumber":
      return {
        title: "Os números não são iguais. Nada foi ligado.",
        lines: [
          "Se você digitou certo, pare: alguém pode estar no meio da ligação.",
          "Se foi engano, comece de novo nos dois. Os números mudam.",
        ],
        first: "close",
        second: "again",
      };
    case "wrongNumberThere":
      return {
        title: "O número digitado no outro não é este. Nada foi ligado.",
        lines: [
          "Se foi digitado certo, pare: alguém pode estar no meio da ligação.",
          "Se foi engano, comece de novo nos dois. Os números mudam.",
        ],
        first: "close",
        second: "again",
      };
    case "notVouched":
      return {
        title: "Você disse que não no outro computador",
        lines: ["Nada foi ligado."],
        first: "close",
        second: "again",
      };
    case "otherStopped":
      return again("O outro computador parou", inBoth);
    case "expired":
      return again("Passaram os 5 minutos", `Os números venceram. ${inBoth}`);
    case "notAccepted":
      return again(
        "Você não confirmou",
        `O ${here === "mac" ? "Touch ID" : "Windows Hello"} foi cancelado. ${inBoth}`,
      );
    case "needsUpdate":
      return {
        title: "A Bridge daqui é antiga",
        lines: ["Nada foi ligado. Atualize a Bridge e tente de novo."],
        first: "close",
        second: null,
      };
    case "twoOthers":
      return account(
        "Há outros dois se juntando agora",
        "Só dá um par de cada vez nesta conta. Se não é você, veja os computadores da conta.",
      );
    case "tooManyTries":
    case "tooManyToday":
      return {
        title: "Chega por hoje",
        lines: ["Foram muitas tentativas neste computador. Tente amanhã."],
        first: "close",
        second: null,
      };
    case "noServer":
    case "noAnswer":
      return again(
        "Sem ligação com o servidor",
        "Quem já está ligado continua ligado. Confira a internet.",
      );
    case "moving":
      return again(
        "Há um agente mudando de computador",
        "Nada foi ligado. Espere ele chegar e junte de novo.",
      );
    case "noKey":
      return again(
        `O ${here === "mac" ? "Touch ID" : "Windows Hello"} não respondeu`,
        `Nada foi ligado. Confira se ele está ativo neste computador e ${inBoth.toLowerCase()}`,
      );
    case "forgottenHere":
      return {
        title: FORGOTTEN,
        lines: ["Outro computador seu esqueceu este. Nada foi ligado."],
        first: "close",
        second: null,
      };
    case "needsAVouch":
      return {
        title: "Falta o sim de um computador seu",
        lines: ["Os dois já têm pontes diferentes. Nada foi ligado."],
        first: "close",
        second: null,
      };
    case "anotherAccount":
      return account(
        "As pontes daqui são de outra conta",
        "Entre nela de novo, ou use “Trocar de conta…” para começar com esta. Nada foi ligado.",
      );
    case "notInAnAccount":
      return account("Entre na conta primeiro", "Os dois computadores precisam da mesma conta.");
    default:
      return again("Não deu para juntar", `Nada foi ligado. ${inBoth}`);
  }
}

export const wasForgotten = (joining: Joining): boolean =>
  joining.at === "failed" && joining.why.title === FORGOTTEN;

const reached: Record<Joining["at"], number> = {
  calling: 0,
  waiting: 0,
  numbers: 2,
  confirming: 3,
  theirs: 3,
  vouch: 3,
  joined: STEPS.length,
  unsure: 3,
  failed: 0,
};

export const stepOf = (joining: Joining): number =>
  joining.at === "failed" ? joining.step : reached[joining.at];

const isEarly = (joining: Joining): joining is Extract<Joining, { at: "calling" | "waiting" }> =>
  joining.at === "calling" || joining.at === "waiting";

const isUnsure = (ended: AccountEnded) =>
  ended === "unknown" ||
  ended === "unsure" ||
  (typeof ended === "object" && "notDone" in ended && ended.notDone === "incomplete");

export function hear(joining: Joining, news: AccountNews, now: number, here: Computer): Joining {
  if (joining.at === "joined" || joining.at === "unsure" || joining.at === "failed") return joining;
  if (news === "waitsForOther") return joining.at === "waiting" ? joining : waiting;
  if (news === "waitsForTheirYes") {
    return isEarly(joining) ? joining : { at: "theirs", met: joining.met, endsAt: joining.endsAt };
  }
  if (typeof news === "object" && "waitsForAVouch" in news) {
    const { secondsLeft, by } = news.waitsForAVouch;
    return isEarly(joining)
      ? joining
      : { at: "vouch", met: joining.met, endsAt: now + secondsLeft * 1000, by };
  }
  if ("met" in news) {
    return isEarly(joining)
      ? { at: "numbers", met: news.met, endsAt: now + news.met.secondsLeft * 1000 }
      : joining;
  }
  const { ended } = news;
  if (typeof ended === "object" && "joined" in ended) {
    return { at: "joined", machine: ended.joined.machine };
  }
  if (isUnsure(ended)) return { at: "unsure" };
  const isWrong =
    typeof ended === "object" &&
    "notDone" in ended &&
    (ended.notDone === "wrongNumber" || ended.notDone === "wrongNumberThere");
  return {
    at: "failed",
    why: failureOf(ended, here),
    step: isWrong ? Math.min(reached.numbers, stepOf(joining)) : stepOf(joining),
  };
}

export const onlyDigits = (typed: string): string => typed.replaceAll(/[^0-9]/g, "").slice(0, 6);

export function send(joining: Joining, typed: string): Joining {
  return joining.at === "numbers" && /^[0-9]{6}$/.test(typed) && !isOwn(typed, joining.met)
    ? { ...joining, at: "confirming", typed }
    : joining;
}

export const isOwn = (typed: string, met: Met): boolean => typed === met.number;

export const spaced = (number: string): string => `${number.slice(0, 3)} ${number.slice(3)}`;

export function leftOf(endsAt: number, now: number): string {
  const seconds = Math.max(0, Math.ceil((endsAt - now) / 1000));
  return `Acaba em ${Math.floor(seconds / 60)}:${`${seconds % 60}`.padStart(2, "0")}`;
}
