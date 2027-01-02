import { now } from "./language.ts";

export const usedLines = {
  usedAgo: ({ when }: { when: string }): string =>
    now() === "pt" ? `Usou este computador ${when}` : `Used this computer ${when}`,
  triedAgo: ({ when }: { when: string }): string =>
    now() === "pt" ? `Tentou usar este computador ${when}` : `Tried to use this computer ${when}`,
  see: (): string => (now() === "pt" ? "Ver o que fez" : "See what it did"),
  noLonger: (): string =>
    now() === "pt"
      ? "Não está mais na sua lista de computadores."
      : "It's no longer in your list of computers.",
  didHere: ({ name }: { name: string }): string =>
    now() === "pt" ? `O que ${name} fez neste computador` : `What ${name} did on this computer`,
  aComputer: (): string => (now() === "pt" ? "um computador" : "a computer"),
  nobody: (): string =>
    now() === "pt"
      ? "Nenhum outro computador usou este nos últimos 90 dias."
      : "No other computer used this one in the last 90 days.",
  staysHere: (): string =>
    now() === "pt"
      ? "Esta lista fica só neste computador, por 90 dias."
      : "This list stays only on this computer, for 90 days.",
  times: ({ count }: { count: number }): string =>
    count === 1
      ? now() === "pt"
        ? `${count} vez`
        : `${count} time`
      : now() === "pt"
        ? `${count} vezes`
        : `${count} times`,
  direct: (): string => (now() === "pt" ? "direto" : "directly"),
  internet: (): string => (now() === "pt" ? "pela internet" : "over the internet"),
};

export const usedWhat = {
  opened: (): string => (now() === "pt" ? "Abriu um agente" : "Started an agent"),
  stopped: (): string => (now() === "pt" ? "Parou um agente" : "Stopped an agent"),
  wrote: (): string => (now() === "pt" ? "Enviou uma mensagem" : "Sent a message"),
  took: (): string => (now() === "pt" ? "Levou um agente daqui" : "Moved an agent from here"),
  brought: (): string => (now() === "pt" ? "Trouxe um agente para cá" : "Moved an agent here"),
  sawCode: (): string =>
    now() === "pt" ? "Viu o código de uma pasta" : "Looked at the code in a folder",
};

export const usedWent = {
  done: (): string => (now() === "pt" ? "feito" : "done"),
  notDone: (): string => (now() === "pt" ? "não deu certo" : "didn't work"),
  refused: (): string => (now() === "pt" ? "recusado" : "refused"),
  unknown: (): string =>
    now() === "pt"
      ? "a Bridge fechou antes de saber como acabou"
      : "Bridge closed before it knew how this ended",
};

export const usedHoles = {
  cut: (): string =>
    now() === "pt"
      ? "Falta o mais antigo: foram pedidos demais para guardar todos."
      : "The oldest requests are missing: there were too many to keep.",
  lost: ({ when }: { when: string }): string =>
    now() === "pt"
      ? `Pode faltar algum pedido: a Bridge não conseguiu gravar ${when}.`
      : `Some requests may be missing: Bridge couldn't save them ${when}.`,
  unread: ({ when }: { when: string }): string =>
    now() === "pt"
      ? `Falta o que havia antes: a Bridge não conseguiu ler a lista ${when}, e começou outra.`
      : `What came before is missing: Bridge couldn't read the list ${when} and started a new one.`,
};

export const usedNotice = {
  title: ({ name }: { name: string }): string =>
    now() === "pt" ? `${name} usou este computador` : `${name} used this computer`,
  someone: (): string =>
    now() === "pt" ? "Outro computador usou este" : "Another computer used this one",
  body: (): string =>
    now() === "pt"
      ? "Se não foi você, abra a Bridge e esqueça esse computador."
      : "If this wasn't you, open Bridge and forget that computer.",
};
