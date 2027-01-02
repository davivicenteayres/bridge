import { now } from "./language.ts";

export const pastPauses = {
  title: (): string => (now() === "pt" ? "Histórico" : "History"),
  about: (): string =>
    now() === "pt"
      ? "Cada vez que o Windows foi liberado, quem estava rodando e quem voltou"
      : "Each time everything on Windows was paused, which agents were running and which came back",
  reading: (): string => (now() === "pt" ? "Lendo o histórico…" : "Reading the history…"),
  none: (): string =>
    now() === "pt"
      ? "O Windows ainda não foi liberado nenhuma vez"
      : "Windows hasn't been paused yet",
  showsHere: (): string =>
    now() === "pt" ? "Aparece aqui cada vez que ele for liberado." : "Each pause shows here.",
  showsHereByBridge: (): string =>
    now() === "pt"
      ? "Aparece aqui cada vez que ele for liberado pela Bridge."
      : "Each pause made from Bridge shows here.",
  noneRan: (): string => (now() === "pt" ? "Nenhum agente rodava" : "No agents were running"),
  stillOpen: ({ since }: { since: string }): string =>
    now() === "pt"
      ? `Desde ${since} · o Windows ainda está livre`
      : `Since ${since} · Windows is still paused`,
  neverResumed: ({ since }: { since: string }): string =>
    now() === "pt" ? `${since} · terminou sem retomar` : `${since} · ended without resuming`,
  waiting: ({ count }: { count: number }): string =>
    count === 1
      ? now() === "pt"
        ? `${count} agente esperando`
        : `${count} agent waiting`
      : now() === "pt"
        ? `${count} agentes esperando`
        : `${count} agents waiting`,
  cameBack: ({ back, all }: { back: string; all: string }): string =>
    now() === "pt" ? `${back} de ${all} voltaram` : `${back} of ${all} came back`,
  returned: (): string => (now() === "pt" ? "voltou" : "came back"),
  notSeen: (): string => (now() === "pt" ? "sem sinal" : "not seen"),
  pending: (): string => (now() === "pt" ? "esperando" : "waiting"),
  notClosed: ({ why }: { why: string }): string =>
    now() === "pt"
      ? `Não consegui fechar as entradas abertas do histórico: ${why}`
      : `Bridge couldn't close the open entries in the history: ${why}`,
};

export const times = {
  justNow: (): string => (now() === "pt" ? "agora" : "now"),
  underMinute: (): string => (now() === "pt" ? "menos de 1 min" : "less than 1 min"),
  today: ({ time }: { time: string }): string =>
    now() === "pt" ? `hoje ${time}` : `today ${time}`,
  ago: ({ time }: { time: string }): string => (now() === "pt" ? `há ${time}` : `${time} ago`),
  yesterday: ({ time }: { time: string }): string =>
    now() === "pt" ? `ontem ${time}` : `yesterday ${time}`,
};

export const pastPausesFile = {
  notWritten: ({ why }: { why: string }): string =>
    now() === "pt"
      ? `Não consegui gravar o histórico: ${why}`
      : `Bridge couldn't save the history: ${why}`,
  noFolder: (): string =>
    now() === "pt"
      ? "o caminho do histórico não tem pasta"
      : "the path of the history has no folder",
};
