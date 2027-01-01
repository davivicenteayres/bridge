import type { Computer } from "../computer.ts";
import type { Machine } from "../firstOpen/shapes.ts";
import type { LoginFailure, Refused } from "../host/accountStore.ts";
import type { Account, AccountMachine, AccountWhy, Provider } from "../host/people.ts";
import type { HostListed } from "../host/words.ts";
import { aSystem, drawnAs, enteredAt, nameOf } from "../ponte/hub.ts";

export type ProfileRow = {
  number: number;
  name: string;
  line: string;
  tag: { words: string; isGood: boolean };
  drawn: Machine;
  isYou: boolean;
  mayRemove: boolean;
};

export const providerName: Record<Provider, string> = { github: "GitHub", google: "Google" };

export const providersOf = (known: Provider | null): readonly Provider[] =>
  known === null ? ["github", "google"] : [known];

export const closedLine = (
  entered: Provider | null,
  logins: readonly Provider[] | null,
): string | null =>
  entered === null || logins === null || logins.includes(entered)
    ? null
    : `Da última vez você entrou com ${providerName[entered]}, e o servidor já não o aceita. Entrar de outra forma abre outra conta.`;

export const sitesOf = (known: Provider | null, link: "do" | "no") =>
  providersOf(known)
    .map((one) => `${link} ${providerName[one]}`)
    .join(" ou ");

export const mineIs: Record<Computer, string> = { mac: "Este Mac", windows: "Este Windows" };

const NOBODY = "Outro computador";

const capital = (words: string) => `${words.charAt(0).toUpperCase()}${words.slice(1)}`;

const known = (machine: AccountMachine, computers: readonly HostListed[]) =>
  computers.find((one) => one.machine === machine.machine);

function nameIn(
  machine: AccountMachine,
  computers: readonly HostListed[],
  here: Computer,
): string | null {
  if (machine.isYou) return mineIs[here];
  const listed = known(machine, computers);
  return listed ? nameOf(listed) : null;
}

function tagOf(machine: AccountMachine, hasBridge: boolean): ProfileRow["tag"] {
  if (machine.isYou) return { words: "você está aqui", isGood: true };
  if (machine.isForgotten) return { words: "esquecido", isGood: false };
  if (hasBridge) return { words: "com ponte", isGood: true };
  return { words: machine.isLinkedToYou ? "ligado a outro seu" : "sem ponte", isGood: false };
}

export function rowsOf(
  account: Account,
  computers: readonly HostListed[],
  here: Computer,
  now: Date,
): ProfileRow[] {
  const me = account.machines.find(({ isYou }) => isYou);
  const mayRemove = !account.hasNoOwner && me !== undefined && !me.isLoose && !me.isForgotten;
  return account.machines.map((machine) => {
    const name = nameIn(machine, computers, here);
    const entered = enteredAt(machine.since, now);
    const how = machine.enteredByCode
      ? entered.replace("entrou", "entrou por código, no terminal,")
      : entered;
    const says =
      name === null && machine.saysItIs !== "unknown"
        ? `Diz ser ${aSystem[machine.saysItIs]()
            .toLowerCase()
            .replace(/(mac|windows|linux)/, capital)}. `
        : "";
    return {
      number: machine.number,
      name: name ?? NOBODY,
      line:
        machine.isForgotten && !machine.isYou
          ? "Esquecido por outro computador"
          : `${says}${capital(how)}`,
      tag: tagOf(machine, known(machine, computers) !== undefined),
      drawn: drawnAs(machine.saysItIs),
      isYou: machine.isYou,
      mayRemove: mayRemove && !machine.isYou && !machine.isLinkedToYou && !machine.isForgotten,
    };
  });
}

const day = new Intl.DateTimeFormat("pt-BR", { day: "numeric", month: "long" });
const hour = new Intl.DateTimeFormat("pt-BR", { hour: "2-digit", minute: "2-digit" });

const called = (
  machine: AccountMachine,
  computers: readonly HostListed[],
  here: Computer,
  now: Date,
): string => {
  const name = nameIn(machine, computers, here);
  return name === null ? `no computador que ${enteredAt(machine.since, now)}` : `em “${name}”`;
};

export type Marked = { title: string; who: string; cancel: string | null };

export function markedOf(
  account: Account,
  computers: readonly HostListed[],
  here: Computer,
  provider: Provider | null,
  now: Date,
): Marked | null {
  const { deletion, machines } = account;
  if (deletion === null) return null;
  const at = new Date(deletion.at * 1000);
  const asked = machines.find(({ number }) => number === deletion.askedBy);
  const name = asked ? nameIn(asked, computers, here) : null;
  const notYou = ` Se não foi você, cancele e troque a senha ${sitesOf(provider, "do")}.`;
  const who = asked?.isYou
    ? "Você pediu neste computador."
    : name !== null
      ? `Quem pediu foi “${name}”.${notYou}`
      : asked
        ? `Quem pediu foi o computador que ${enteredAt(asked.since, now)}.${notYou}`
        : `Quem pediu foi outro computador.${notYou}`;
  const [oldest] = machines
    .filter((one) => !one.isYou && !one.isForgotten && !one.isLoose)
    .filter((one) => !one.enteredByCode && known(one, computers)?.controls !== false)
    .toSorted((a, b) => a.since - b.since);
  return {
    title: `A conta será apagada em ${day.format(at)}, ${hour.format(at)}`,
    who: account.hasNoOwner ? who.replace(notYou, "") : who,
    cancel:
      account.mayCancel || account.hasNoOwner
        ? null
        : !oldest
          ? "Daqui não dá para cancelar."
          : `Para cancelar, abra a Bridge ${called(oldest, computers, here, now)}.`,
  };
}

const listing = new Intl.ListFormat("pt-BR", { type: "conjunction" });

export function notToldLine(
  account: Account,
  computers: readonly HostListed[],
  here: Computer,
): string | null {
  const names = account.machines
    .filter((one) => !one.isYou && account.notDelivered.includes(one.number))
    .map((one) => nameIn(one, computers, here));
  if (names.length === 0) return null;
  const said = names.map((name) => (name === null ? "outro computador" : `“${name}”`));
  const [knows, was] =
    names.length === 1 ? ["soube", "foi esquecido"] : ["souberam", "foram esquecidos"];
  return `${capital(listing.format(said))} ainda não ${knows} que ${was}. Se apagar agora, só vai saber ao entrar de novo na mesma conta.`.replace(
    "só vai saber ao entrar",
    names.length === 1 ? "só vai saber ao entrar" : "só vão saber ao entrar",
  );
}

export const deletingWords = (account: Account) =>
  account.deletesNow
    ? {
        first: "Daqui, apaga na hora.",
        rest: "Não dá para desfazer.",
        yes: "Entrar de novo e apagar",
      }
    : {
        first: "Daqui, leva 7 dias.",
        rest: account.hasNoOwner
          ? "Depois disso, ela recomeça limpa."
          : "Todos os seus computadores são avisados, e os mais antigos da conta podem cancelar.",
        yes: "Entrar de novo e marcar",
      };

const refusals: Partial<Record<AccountWhy, string>> = {
  sameGroup: "Ele tem ponte com um computador ligado a este. Para o tirar, esqueça-o na Ponte.",
  notNewer:
    "Ele está na conta há mais tempo do que este. Tire-o a partir de um computador mais antigo.",
  noPower:
    "Este computador não pode tirar outros: entrou por código, ou ainda não está ligado a um dos seus. Tire-o a partir de outro.",
  notThere: "Ele não está mais na conta.",
  forgotten: "Ele já foi esquecido.",
  needsUpdate: "Atualize a Bridge e tente de novo.",
  mayNotCancel: "Só um dos computadores mais antigos da conta pode cancelar.",
  noServer: "Sem ligação com o servidor. Confira a internet e tente de novo.",
  noAnswer: "O servidor não respondeu. Tente de novo.",
  moving:
    "Há um agente mudando de computador. Espere ele chegar. Se ele parou, resolva no cartão dele. Se não há cartão, ligue o outro computador, ou esqueça-o aqui se já não o tem, e tente de novo.",
  busy: "Outro pedido está em andamento. Espere ele acabar.",
};

export const refusalLine = ({ kind, why }: Refused): string =>
  why === "unsure"
    ? "Não sei se deu certo. Confira aqui como ficou."
    : why === "notConfirmed"
      ? "Não foi confirmado. Ninguém foi esquecido."
      : why === "boxFailed"
        ? "Não deu para abrir a confirmação, e ninguém foi esquecido. Tente de novo."
        : kind === "useAccountPhoto" && why === "notThere"
          ? "A foto da sua conta não está mais guardada aqui. Escolha outra."
          : (refusals[why] ?? "Não deu certo, e nada mudou. Tente de novo.");

const loginWhys: Partial<Record<LoginFailure["why"], string>> = {
  needsUpdate: "Atualize a Bridge e tente de novo.",
  notOpenYet: "A Bridge ainda não está aberta a novas contas.",
  expired: "O login passou do tempo. Tente de novo.",
  inAnotherAccount:
    "Este computador ainda está ligado a outra conta. Entre com ela, ou troque de conta.",
  noServer: "Sem ligação com o servidor. Confira a internet e tente de novo.",
  noAnswer: "O servidor não respondeu. Tente de novo.",
  tooManyMachines: "Esta conta já tem computadores demais.",
  tooManyToday: "Foram muitas tentativas. Tente amanhã.",
  busy: "Outro pedido está em andamento. Espere ele acabar.",
};

export function loginLines({ why, times }: LoginFailure, provider: Provider): string[] {
  const site = providerName[provider];
  if (why === "saidNo" || why === "notAllowed") return [`O ${site} não autorizou a entrada.`];
  if (why === "providerBusy" || why === "providerNoAnswer")
    return [`O ${site} não respondeu. Tente de novo daqui a pouco.`];
  if (why === "providerClosed")
    return [`A entrada com o ${site} ainda não está disponível. Use a outra opção.`];
  const said = loginWhys[why];
  if (said !== undefined) return [said];
  const again = ["A Bridge não conseguiu abrir o login. Tente de novo."];
  return times > 1 ? [...again, "Se continuar, feche a Bridge e abra de novo."] : again;
}
