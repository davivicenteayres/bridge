import { now } from "./language.ts";

export const demoNames = {
  server: (): string => (now() === "pt" ? "Servidor" : "Server"),
  cloud: (): string => (now() === "pt" ? "Nuvem" : "Cloud"),
  meetingRoom: (): string =>
    now() === "pt" ? "Computador da sala de reuniões" : "Meeting room computer",
  shop: (): string => (now() === "pt" ? "Loja" : "Shop"),
  tower: (): string => (now() === "pt" ? "Torre" : "Tower"),
  workMac: (): string => (now() === "pt" ? "Mac do trabalho" : "Work Mac"),
  livingRoomMac: (): string => (now() === "pt" ? "Mac da sala" : "Living room Mac"),
};

export const demoSays = {
  notNow: (): string => (now() === "pt" ? "Não responde agora" : "Not answering right now"),
  high: ({ model }: { model: string }): string =>
    now() === "pt" ? `${model} · esforço alto` : `${model} · high effort`,
  medium: ({ model }: { model: string }): string =>
    now() === "pt" ? `${model} · esforço médio` : `${model} · medium effort`,
  low: ({ model }: { model: string }): string =>
    now() === "pt" ? `${model} · esforço baixo` : `${model} · low effort`,
  checkTheTest: (): string =>
    now() === "pt"
      ? "Confere o teste e me diz se passou."
      : "Check the test and tell me if it passed.",
  dirtyRepo: (): string =>
    now() === "pt"
      ? "o repo no Mac tem mudanças sem commit em ~/code/side-project; o código que vem do Windows precisa de um checkout limpo"
      : "the repo on your Mac has uncommitted changes in ~/code/side-project; the code coming from Windows needs a clean checkout",
  stillWorking: (): string =>
    now() === "pt" ? "ainda trabalhando: side-project-b1" : "still working: side-project-b1",
  nobodyStopped: (): string => (now() === "pt" ? "Ninguém foi parado" : "No one was stopped"),
  back: (): string =>
    now() === "pt"
      ? "O Windows voltou ao trabalho: agentes retomados"
      : "Windows is back to work: agents resumed",
  free: (): string =>
    now() === "pt"
      ? "O Windows está livre · 26,6 GB livres de 31,8 GB"
      : "Windows is free · 26.6 GB free of 31.8 GB",
};

export const demoAsks = {
  toWindows: (): string =>
    now() === "pt"
      ? "O agente sai do Mac e abre no Windows."
      : "The agent leaves your Mac and opens on Windows.",
  severalToWindows: (): string =>
    now() === "pt"
      ? "Os agentes saem do Mac e abrem no Windows."
      : "The agents leave your Mac and open on Windows.",
  toMac: (): string =>
    now() === "pt"
      ? "O agente sai do Windows e abre no Mac."
      : "The agent leaves Windows and opens on your Mac.",
  stops: (): string => (now() === "pt" ? "O agente para no Mac." : "The agent stops on your Mac."),
  message: (): string =>
    now() === "pt"
      ? "O agente do Mac recebe a mensagem."
      : "The agent on your Mac gets the message.",
  parkNow: (): string =>
    now() === "pt"
      ? "Os agentes do Mac param já, sem esperar um ponto seguro, e ficam guardados pra religar."
      : "The agents on your Mac stop right away, without waiting for a safe point, and are kept to resume.",
  park: (): string =>
    now() === "pt"
      ? "Os agentes do Mac param e ficam guardados pra religar."
      : "The agents on your Mac stop and are kept to resume.",
  start: (): string =>
    now() === "pt"
      ? "Um agente novo abre em segundo plano no Mac."
      : "A new agent starts in the background on your Mac.",
  resume: (): string =>
    now() === "pt"
      ? "Os agentes guardados voltam a rodar no Mac."
      : "The kept agents resume on your Mac.",
  nothingChanges: (): string =>
    now() === "pt" ? "Demonstração: nada muda no Mac." : "Demo: nothing changes on your Mac.",
};
