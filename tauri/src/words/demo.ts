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
  bikeShop: (): string =>
    now() === "pt" ? "loja-de-bicicletas-painel-novo-b" : "bike-shop-new-dashboard-b",
};

export const demoSays = {
  notNow: (): string => (now() === "pt" ? "Não responde agora" : "Not responding now"),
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
  nobodyStopped: (): string => (now() === "pt" ? "Ninguém foi parado" : "No one was paused"),
  back: (): string =>
    now() === "pt"
      ? "O Windows voltou ao trabalho: agentes retomados"
      : "Windows is back to work: agents resumed",
  free: (): string =>
    now() === "pt"
      ? "O Windows está livre · 26,6 GB livres de 31,8 GB"
      : "Everything on Windows is paused · 26.6 GB free of 31.8 GB",
  neverLeaves: (): string => (now() === "pt" ? "nunca sai daqui" : "it never leaves this computer"),
  dirtyOnWindows: (): string =>
    now() === "pt"
      ? "A pasta docs no Windows tem mudanças sem commit."
      : "The docs folder on Windows has uncommitted changes.",
  checking: (): string => (now() === "pt" ? "conferindo" : "checking"),
  moving: (): string => (now() === "pt" ? "mudando" : "moving"),
  ready: (): string => (now() === "pt" ? "pronto" : "done"),
};

export const demoAsks = {
  toWindows: (): string =>
    now() === "pt"
      ? "O agente sai do Mac e abre no Windows."
      : "The agent moves from your Mac to Windows.",
  severalToWindows: (): string =>
    now() === "pt"
      ? "Os agentes saem do Mac e abrem no Windows."
      : "The agents move from your Mac to Windows.",
  toMac: (): string =>
    now() === "pt"
      ? "O agente sai do Windows e abre no Mac."
      : "The agent moves from Windows to your Mac.",
  stops: (): string => (now() === "pt" ? "O agente para no Mac." : "The agent stops on your Mac."),
  message: (): string =>
    now() === "pt"
      ? "O agente do Mac recebe a mensagem."
      : "The agent on your Mac gets the message.",
  parkNow: (): string =>
    now() === "pt"
      ? "Os agentes do Mac param já, sem esperar um ponto seguro, e ficam guardados pra religar."
      : "The agents on your Mac are paused right away, without waiting for a safe point, and kept to resume.",
  park: (): string =>
    now() === "pt"
      ? "Os agentes do Mac param e ficam guardados pra religar."
      : "The agents on your Mac are paused and kept to resume.",
  start: (): string =>
    now() === "pt"
      ? "Um agente novo abre em segundo plano no Mac."
      : "A new agent starts in the background on your Mac.",
  resume: (): string =>
    now() === "pt"
      ? "Os agentes guardados voltam a rodar no Mac."
      : "The paused agents resume on your Mac.",
  nothingChanges: (): string =>
    now() === "pt" ? "Demonstração: nada muda no Mac." : "Demo: nothing changes on your Mac.",
};

export const demoCards = {
  parks: ({ names }: { names: string }): string =>
    now() === "pt" ? `Estaciona 2 agentes: ${names}.` : `Pauses 2 agents: ${names}.`,
  staysFree: (): string =>
    now() === "pt"
      ? "O Mac fica livre até você religar."
      : "Everything on your Mac stays paused until you resume.",
  toAgent: ({ name }: { name: string }): string =>
    now() === "pt"
      ? `Enviar uma mensagem ao agente ${name} no Mac`
      : `Send a message to agent ${name} on your Mac`,
  folder: ({ folder }: { folder: string }): string =>
    now() === "pt" ? `Pasta: ${folder}` : `Folder: ${folder}`,
  skips: ({ name }: { name: string }): string =>
    now() === "pt"
      ? `Preset: ${name} (age sem pedir confirmação)`
      : `Preset: ${name} (works without asking for confirmation)`,
  size: ({ total }: { total: string }): string =>
    now() === "pt" ? `Mensagem de ${total} caracteres` : `Message of ${total} characters`,
  named: ({ name }: { name: string }): string =>
    now() === "pt" ? `Nome: ${name}` : `Name: ${name}`,
  firstMessage: ({ total }: { total: string }): string =>
    now() === "pt"
      ? `Com mensagem inicial, de ${total} caracteres`
      : `With a first message of ${total} characters`,
  review: (): string =>
    now() === "pt"
      ? "Oi! Revisa o projeto e me diz o que falta."
      : "Hi! Review the project and tell me what's missing.",
  reviewStep: ({ step }: { step: string }): string =>
    now() === "pt"
      ? `${step}. Confere a parte ${step} e anota o que achar.`
      : `${step}. Check part ${step} and write down what you find.`,
  messageEnd: (): string => (now() === "pt" ? "Fim da mensagem." : "End of the message."),
  lastStep: (): string => (now() === "pt" ? "Retomando no Mac" : "Resuming on your Mac"),
};
