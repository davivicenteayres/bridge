import { now } from "./language.ts";

export const languageCard = {
  title: (): string => (now() === "pt" ? "Língua" : "Language"),
  system: (): string => (now() === "pt" ? "Sistema" : "System"),
  portuguese: (): string => (now() === "pt" ? "Português" : "Português"),
  english: (): string => (now() === "pt" ? "English" : "English"),
  notSaved: (): string =>
    now() === "pt" ? "Não consegui guardar a língua." : "Bridge couldn't save the language.",
};

export const opens = {
  noAnswer: (): string =>
    now() === "pt"
      ? "A Bridge que já está aberta não respondeu, por isso esta não abriu. Espere um pouco e abra de novo. Se continuar assim, reinicie o Windows."
      : "The Bridge that is already open didn't answer, so this one didn't open. Wait a moment and open it again. If it keeps happening, restart Windows.",
  stillClosing: (): string =>
    now() === "pt"
      ? "A Bridge que você fechou ainda não terminou de sair, por isso esta não abriu. Espere um pouco e abra de novo. Se continuar assim, reinicie o Windows."
      : "The Bridge you closed hasn't finished quitting, so this one didn't open. Wait a moment and open it again. If it keeps happening, restart Windows.",
  noScreen: (): string =>
    now() === "pt"
      ? "A Bridge não conseguiu abrir a tela. Use o Sair do ícone da Bridge na bandeja e abra a Bridge de novo."
      : "Bridge couldn't open its screen. Use Quit on the Bridge icon in the tray, then open Bridge again.",
};

export const hereNow = {
  youAreOn: ({ computer }: { computer: string }): string =>
    now() === "pt" ? `Você está no ${computer}.` : `You're on ${computer}.`,
  unknown: (): string =>
    now() === "pt"
      ? "A Bridge não conseguiu saber em que computador está. Feche e abra de novo."
      : "Bridge couldn't tell which computer it's on. Close it and open it again.",
  version: ({ version }: { version: string }): string =>
    now() === "pt" ? `Versão ${version}` : `Version ${version}`,
  versionOf: ({ day, version }: { day: string; version: string }): string =>
    now() === "pt" ? `Versão de ${day} (${version})` : `Version from ${day} (${version})`,
};

export const inSight = {
  cut: (): string =>
    now() === "pt"
      ? "Os seus outros computadores não veem este. Confira a conta no Perfil."
      : "Your other computers can't see this one. Check your account in Profile.",
  noOne: (): string =>
    now() === "pt"
      ? "Nenhum dos seus outros computadores está vendo este agora."
      : "None of your other computers can see this one right now.",
  byOne: ({ name }: { name: string }): string =>
    now() === "pt" ? `À vista de “${name}”` : `Visible to “${name}”`,
  bySeveral: ({ seeing }: { seeing: string }): string =>
    now() === "pt" ? `À vista de ${seeing} computadores` : `Visible to ${seeing} computers`,
};

export const macReady = {
  onBattery: (): string =>
    now() === "pt"
      ? "O Mac está na bateria. Ligue na tomada pra trazer agentes."
      : "Your Mac is on battery. Plug it in to move agents here.",
  lidSleeps: (): string =>
    now() === "pt"
      ? "Sem monitor externo, fechar a tampa faz o Mac dormir, e os agentes param até abrir de novo."
      : "Without an external display, closing the lid puts your Mac to sleep, and the agents stop until you open it again.",
};

export const doingElsewhere = {
  waits: (): string =>
    now() === "pt"
      ? "Um pedido no Windows espera a sua resposta."
      : "A request on Windows is waiting for your answer.",
  going: (): string =>
    now() === "pt"
      ? "Um pedido no Windows ainda está em andamento."
      : "A request on Windows is still running.",
  over: (): string =>
    now() === "pt"
      ? "Um pedido no Windows terminou. Veja o resultado."
      : "A request on Windows has finished. See the result.",
  draft: (): string =>
    now() === "pt"
      ? "Você começou uma mensagem para um agente do Windows."
      : "You started a message to an agent on Windows.",
};

export const keyRegistered = {
  reason: ({ code }: { code: string }): string =>
    now() === "pt"
      ? `registrar a chave do Windows Hello com o código ${code}`
      : `register the Windows Hello key with the code ${code}`,
  notConfirmed: (): string =>
    now() === "pt"
      ? "O Mac não confirmou que é você. A chave não foi registrada."
      : "The Mac didn't confirm it's you. The key wasn't registered.",
  canceled: (): string =>
    now() === "pt"
      ? "A confirmação foi cancelada. A chave não foi registrada."
      : "The confirmation was canceled. The key wasn't registered.",
  noLock: (): string =>
    now() === "pt"
      ? "Este Mac não tem senha nem Touch ID para confirmar que é você. A chave não foi registrada."
      : "This Mac has no password and no Touch ID to confirm it's you. The key wasn't registered.",
  added: ({ key }: { key: string }): string =>
    now() === "pt" ? `Chave "${key}" registrada.` : `Key “${key}” registered.`,
  expired: (): string =>
    now() === "pt"
      ? "O pedido venceu. Peça o registro de novo na Bridge do Windows."
      : "The request expired. Ask to register again in Bridge on Windows.",
  notRemoved: ({ why }: { why: string }): string =>
    now() === "pt"
      ? `Não consegui tirar a chave (${why}).`
      : `Bridge couldn't remove the key (${why}).`,
};

export const windowsFiles = {
  invalidPath: ({ path }: { path: string }): string =>
    now() === "pt"
      ? `Caminho inválido pro Windows: ${path}`
      : `Not a valid path on Windows: ${path}`,
  noAnswer: (): string => (now() === "pt" ? "O Windows não respondeu." : "Windows didn't answer."),
  tooLong: (): string => (now() === "pt" ? "O Windows demorou demais." : "Windows took too long."),
  exists: ({ path }: { path: string }): string =>
    now() === "pt" ? `Já existe: ${path}` : `Already exists: ${path}`,
  missing: ({ path }: { path: string }): string =>
    now() === "pt" ? `Não achei: ${path}` : `Not found: ${path}`,
  changed: ({ path }: { path: string }): string =>
    now() === "pt"
      ? `${path} chegou diferente do que saiu (o hash não confere).`
      : `${path} arrived different from what was sent (the hash doesn't match).`,
  unknownAnswer: (): string =>
    now() === "pt"
      ? "O Windows respondeu num formato que não conheço."
      : "Windows answered in a format Bridge doesn't know.",
  invalidMacPath: ({ path }: { path: string }): string =>
    now() === "pt" ? `Caminho do Mac inválido: ${path}` : `Not a valid path on your Mac: ${path}`,
  notCreated: ({ path, why }: { path: string; why: string }): string =>
    now() === "pt"
      ? `Não consegui criar ${path} no Mac: ${why}`
      : `Bridge couldn't create ${path} on your Mac: ${why}`,
  notWritten: ({ path, why }: { path: string; why: string }): string =>
    now() === "pt"
      ? `Não consegui gravar ${path} no Mac: ${why}`
      : `Bridge couldn't save ${path} on your Mac: ${why}`,
  notErased: ({ path }: { path: string }): string =>
    now() === "pt"
      ? `Não consegui apagar ${path} no Windows.`
      : `Bridge couldn't delete ${path} on Windows.`,
  exited: ({ code }: { code: string }): string =>
    now() === "pt" ? `O Windows saiu com erro ${code}` : `Windows exited with error ${code}`,
  homeClosed: (): string =>
    now() === "pt"
      ? "A Bridge não usa o acesso de casa ao Windows."
      : "Bridge isn't using the SSH link to Windows.",
};
