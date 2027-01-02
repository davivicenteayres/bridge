import { now } from "./language.ts";

export const modeStep = {
  reach: (): string => (now() === "pt" ? "Alcançar o Windows" : "Reach Windows"),
  list: (): string => (now() === "pt" ? "Ver os agentes abertos" : "Look at the running agents"),
  wait: (): string =>
    now() === "pt"
      ? "Esperar os turnos acabarem"
      : "Wait for the agents to finish what they are doing",
  stop: (): string => (now() === "pt" ? "Parar os agentes" : "Pause the agents"),
  free: (): string =>
    now() === "pt" ? "Liberar a memória do Windows" : "Free the memory on Windows",
  resume: (): string => (now() === "pt" ? "Retomar os agentes" : "Resume the agents"),
};

export const modeRun = {
  canceled: (): string =>
    now() === "pt" ? "Cancelado: nenhum agente foi parado" : "Canceled: no agent was paused",
  isBack: (): string =>
    now() === "pt" ? "O Windows voltou ao trabalho." : "Windows is back at work.",
  back: (): string => (now() === "pt" ? "O Windows voltou ao trabalho" : "Windows resumed"),
  notReached: (): string =>
    now() === "pt" ? "Não alcancei o Windows" : "Bridge couldn't reach Windows",
  noStore: (): string =>
    now() === "pt"
      ? "Esta Bridge não tem onde guardar os agentes estacionados"
      : "Bridge has nowhere to keep the paused agents",
  nobodyParked: (): string =>
    now() === "pt" ? "Nenhum agente estava estacionado" : "No agents were paused",
  already: ({ agent }: { agent: string }): string =>
    now() === "pt" ? `já estava rodando: ${agent}` : `was already running: ${agent}`,
  resumed: ({ agent }: { agent: string }): string =>
    now() === "pt" ? `retomado: ${agent}` : `resumed: ${agent}`,
  justCanceled: (): string => (now() === "pt" ? "Cancelado" : "Canceled"),
  of: ({ back, total }: { back: string; total: string }): string =>
    now() === "pt" ? `${back} de ${total}` : `${back} of ${total}`,
  counts: ({ running, sleeping }: { running: string; sleeping: string }): string =>
    now() === "pt"
      ? `${running} rodando, ${sleeping} dormindo`
      : `${running} running, ${sleeping} sleeping`,
  unchecked: ({ why }: { why: string }): string =>
    now() === "pt"
      ? `Parei os agentes, mas não consegui conferir se ficaram parados: ${why}`
      : `The agents were paused, but Bridge couldn't check that they stayed that way: ${why}`,
  wokenBy: ({ agents }: { agents: string }): string =>
    now() === "pt"
      ? `O Windows não ficou livre: outro programa voltou a ligar ${agents}`
      : `Not everything on Windows is paused: another program started ${agents} again`,
  memory: ({ free, total }: { free: string; total: string }): string =>
    now() === "pt" ? ` · ${free} livres de ${total}` : ` · ${free} free of ${total}`,
  now: (): string =>
    now() === "pt" ? "Desligando agora, sem esperar" : "Pausing now, without waiting",
  nobodyRuns: (): string => (now() === "pt" ? "Nenhum agente rodando" : "No agents running"),
  busy: ({ agents }: { agents: string }): string =>
    now() === "pt" ? `ainda trabalhando: ${agents}` : `still working: ${agents}`,
  nobodyStopped: (): string => (now() === "pt" ? "Ninguém foi parado" : "No agent was paused"),
  nobodyOpen: (): string => (now() === "pt" ? "Nenhum agente aberto" : "No agents running"),
  mayWake: ({ agents }: { agents: string }): string =>
    now() === "pt"
      ? `${agents} na lista do Claude: outro programa ainda pode acordar`
      : `${agents}: still in Claude Code's list, so another program could wake them`,
  stopped: ({ total }: { total: string }): string =>
    now() === "pt" ? `${total} parados` : `${total} paused`,
  unreachable: (): string =>
    now() === "pt"
      ? "Não alcancei o Windows. Ele está ligado e na mesma rede de casa?"
      : "Bridge couldn't reach Windows. Is it on and on the same network?",
  tookLong: ({ what }: { what: string }): string =>
    now() === "pt" ? `${what} passou do tempo` : `${what} took too long`,
  exited: ({ what, code }: { what: string; code: string }): string =>
    now() === "pt" ? `${what} saiu com erro ${code}` : `${what} ended with error ${code}`,
  notBack: ({ total }: { total: string }): string =>
    now() === "pt"
      ? `${total} agente(s) não voltaram; ficam guardados pra tentar de novo`
      : `${total} agent(s) didn't resume; they are kept so you can try again`,
  backWith: ({ total }: { total: string }): string =>
    now() === "pt"
      ? `O Windows voltou ao trabalho: ${total} agente(s) retomados`
      : `Windows resumed: ${total} agent(s) back`,
  freeWith: ({ total }: { total: string }): string =>
    now() === "pt"
      ? `O Windows está livre · ${total} agente(s) guardados`
      : `Everything on Windows is paused · ${total} agent(s) kept`,
  noHistory: ({ why }: { why: string }): string =>
    now() === "pt" ? `não gravei o histórico: ${why}` : `the history wasn't saved: ${why}`,
};

export const parking = {
  parkingMac: (): string =>
    now() === "pt" ? "Estacionando os agentes do Mac…" : "Pausing the agents on your Mac…",
  nobodyOnMac: (): string =>
    now() === "pt" ? "Nenhum agente rodando no Mac." : "No agents running on your Mac.",
  resumingMac: (): string =>
    now() === "pt" ? "Retomando os agentes do Mac…" : "Resuming the agents on your Mac…",
  someBack: ({ done, total, left }: { done: string; total: string; left: string }): string =>
    now() === "pt"
      ? `${done} de ${total} voltaram; ${left} não.`
      : `${done} of ${total} resumed; ${left} didn't.`,
  endOfDay: (): string => (now() === "pt" ? "FIM DO DIA" : "END OF THE DAY"),
  endOfDayPlain: (): string => (now() === "pt" ? "Fim do dia" : "End of the day"),
  resume: (): string => (now() === "pt" ? "Retomar" : "Resume"),
  onlyMac: (): string => (now() === "pt" ? "Desligar só o Mac" : "Pause only your Mac"),
  all: (): string => (now() === "pt" ? "Desligar tudo" : "Pause all"),
  askOnlyMac: (): string =>
    now() === "pt" ? "Desligar só os agentes deste Mac?" : "Pause only the agents on this Mac?",
  askAll: (): string => (now() === "pt" ? "Desligar todos os agentes?" : "Pause all agents?"),
  now: (): string =>
    now() === "pt" ? "Desligar agora, sem esperar" : "Pause now, without waiting",
  runningOnMac: ({ running }: { running: string }): string =>
    now() === "pt" ? `${running} neste Mac` : `${running} on this Mac`,
  runningOnWindows: ({ running }: { running: string }): string =>
    now() === "pt" ? `${running} neste Windows` : `${running} on this Windows computer`,
  nobody: (): string => (now() === "pt" ? "Nenhum agente rodando" : "No agents running"),
  onlyMacKeeps: (): string =>
    now() === "pt"
      ? '"Desligar só o Mac" desliga só os daqui. Os do Windows continuam.'
      : "“Pause only your Mac” pauses only the agents here. The ones on Windows keep running.",
  onlyMacAway: (): string =>
    now() === "pt"
      ? 'O Windows está ligado pela internet: "Desligar só o Mac" desliga só os daqui, e os do Windows continuam.'
      : "Windows is linked over the internet: “Pause only your Mac” pauses only the agents here, and the ones on Windows keep running.",
  windowsFree: (): string => (now() === "pt" ? "Windows livre" : "Windows: all paused"),
  windowsSilent: (): string => (now() === "pt" ? "Windows sem resposta" : "Windows: no answer"),
  macSilent: (): string => (now() === "pt" ? "Mac sem resposta" : "Mac: no answer"),
  how: (): string =>
    now() === "pt"
      ? '"Desligar tudo" estaciona cada um num ponto seguro, e "Retomar" traz de volta.'
      : "“Pause all” pauses each one at a safe point, and “Resume” brings them back.",
  onMac: ({ agents }: { agents: string }): string =>
    now() === "pt" ? `No Mac: ${agents}.` : `On your Mac: ${agents}.`,
  onWindows: ({ agents }: { agents: string }): string =>
    now() === "pt"
      ? `No Windows: ${agents}, e o Windows fica livre.`
      : `On Windows: ${agents}. Everything there is paused.`,
  windowsGoesOn: (): string =>
    now() === "pt" ? "Os agentes do Windows continuam." : "The agents on Windows keep running.",
  windowsAway: (): string =>
    now() === "pt"
      ? "O Windows está ligado pela internet, e os agentes de lá continuam."
      : "Windows is linked over the internet, and its agents keep running.",
  macAway: (): string =>
    now() === "pt"
      ? "O Mac está ligado pela internet, e os agentes de lá continuam."
      : "Your Mac is linked over the internet, and its agents keep running.",
  macQuiet: (): string =>
    now() === "pt"
      ? "O Mac não responde, então ele fica como está."
      : "Your Mac isn't responding, so it stays as it is.",
  inBackground: (): string =>
    now() === "pt"
      ? "São os agentes em segundo plano (claude --bg)."
      : "These are the background agents (claude --bg).",
  terminals: ({ agents }: { agents: string }): string =>
    now() === "pt"
      ? `Ficam ligados os abertos num terminal: ${agents}.`
      : `The ones open in a terminal keep running: ${agents}.`,
  picksUp: (): string =>
    now() === "pt"
      ? 'O "Retomar" traz cada um de volta de onde parou.'
      : "“Resume” brings each one back where it left off.",
  finishing: (): string => (now() === "pt" ? "terminando o turno" : "finishing its task"),
  returning: (): string => (now() === "pt" ? "voltando…" : "resuming…"),
  stopping: (): string => (now() === "pt" ? "parando…" : "pausing…"),
  parked: (): string => (now() === "pt" ? "estacionado" : "paused"),
  mayWake: (): string =>
    now() === "pt"
      ? "estacionado, mas outro programa ainda pode acordar"
      : "paused, but another program could still wake it",
  isBack: (): string => (now() === "pt" ? "voltou" : "resumed"),
  macIsBack: (): string =>
    now() === "pt" ? 'O Mac voltou do "Desligar tudo".' : "The Mac is back from “Pause all”.",
  stillWorking: (): string =>
    now() === "pt"
      ? "Ainda está trabalhando. Ficou ligado."
      : "It is still working. It keeps running.",
  leftOn: (): string => (now() === "pt" ? "Ficou ligado." : "It keeps running."),
  goneMeanwhile: (): string =>
    now() === "pt"
      ? "Já não estava aberto quando a espera acabou."
      : "It was no longer running when the wait ended.",
  canceled: (): string =>
    now() === "pt" ? "Cancelado. Ficou ligado." : "Canceled. It keeps running.",
  openedOne: ({ agent }: { agent: string }): string =>
    now() === "pt"
      ? `${agent} abriu enquanto isso e continua ligado.`
      : `${agent} started in the meantime and keeps running.`,
  openedMany: ({ agents }: { agents: string }): string =>
    now() === "pt"
      ? `${agents} abriram enquanto isso e continuam ligados.`
      : `${agents} started in the meantime and keep running.`,
  notFound: (): string =>
    now() === "pt"
      ? "Não achei o agente em segundo plano dele. Ficou como estava."
      : "Its background agent wasn't found. It stays as it was.",
  notStopped: ({ why }: { why: string }): string =>
    now() === "pt"
      ? `Não consegui parar (${why}). Ficou ligado.`
      : `Bridge couldn't pause it (${why}). It keeps running.`,
  unchecked: ({ why }: { why: string }): string =>
    now() === "pt"
      ? `Parei, mas não consegui conferir se ficou parado: ${why}`
      : `It was paused, but Bridge couldn't check that it stayed that way: ${why}`,
  woken: (): string =>
    now() === "pt"
      ? "Outro programa voltou a ligar. Ficou ligado."
      : "Another program started it again. It keeps running.",
  it: ({ what }: { what: string }): string => (now() === "pt" ? `Ele ${what}.` : `It ${what}.`),
  withoutOptions: (): string =>
    now() === "pt"
      ? "voltou sem as opções dele: confira o modelo e as permissões"
      : "came back without its options: check the model and the permissions",
  safePoint: ({ opening }: { opening: string }): string =>
    now() === "pt"
      ? `${opening} Você foi parado num ponto seguro e voltou de onde estava: confira se ficou algo pela metade.`
      : `${opening} You were paused at a safe point and are back where you were: check if anything was left half done.`,
  windowsUnknown: ({ why }: { why: string }): string =>
    now() === "pt"
      ? `O Windows não respondeu, então não sei quem está estacionado lá (${why}).`
      : `Windows didn't answer, so it isn't known which agents are paused there (${why}).`,
  recordUnread: ({ path }: { path: string }): string =>
    now() === "pt"
      ? `Não consegui ler o diário de quem está estacionado (${path}); nada foi retomado.`
      : `Bridge couldn't read the record of paused agents (${path}), so nothing was resumed.`,
  recordUnwritten: ({ path }: { path: string }): string =>
    now() === "pt"
      ? `Não consegui gravar o diário de quem está estacionado (${path}).`
      : `Bridge couldn't save the record of paused agents (${path}).`,
  recordPlace: (): string =>
    now() === "pt"
      ? "o diário de quem está estacionado no Windows"
      : "the record of paused agents on Windows",
  noConnection: (): string => (now() === "pt" ? "sem conexão" : "no connection"),
  tookLong: (): string => (now() === "pt" ? "passou do tempo" : "it took too long"),
  agent: (): string => (now() === "pt" ? "agente" : "agent"),
  parkedMac: ({ count }: { count: number }): string =>
    count === 1
      ? now() === "pt"
        ? `${count} agente estacionado no Mac`
        : `${count} agent paused on your Mac`
      : now() === "pt"
        ? `${count} agentes estacionados no Mac`
        : `${count} agents paused on your Mac`,
  parkedWindows: ({ count }: { count: number }): string =>
    count === 1
      ? now() === "pt"
        ? `${count} agente estacionado no Windows`
        : `${count} agent paused on Windows`
      : now() === "pt"
        ? `${count} agentes estacionados no Windows`
        : `${count} agents paused on Windows`,
  someParked: ({ done, total, left }: { done: string; total: string; left: string }): string =>
    now() === "pt"
      ? `${done} de ${total} estacionados no Mac; ${left}.`
      : `${done} of ${total} paused on your Mac; ${left}.`,
  left: ({ count }: { count: number }): string =>
    count === 1
      ? now() === "pt"
        ? `${count} ficou ligado`
        : `${count} keeps running`
      : now() === "pt"
        ? `${count} ficaram ligados`
        : `${count} keep running`,
  backOnMac: ({ count }: { count: number }): string =>
    count === 1
      ? now() === "pt"
        ? `${count} agente voltou no Mac.`
        : `${count} agent resumed on your Mac.`
      : now() === "pt"
        ? `${count} agentes voltaram no Mac.`
        : `${count} agents resumed on your Mac.`,
  running: ({ count }: { count: number }): string =>
    count === 1
      ? now() === "pt"
        ? `${count} agente rodando`
        : `${count} agent running`
      : now() === "pt"
        ? `${count} agentes rodando`
        : `${count} agents running`,
  openStay: ({ count }: { count: number }): string =>
    count === 1
      ? now() === "pt"
        ? `O que está aberto num terminal fica como está.`
        : `The one open in a terminal stays as it is.`
      : now() === "pt"
        ? `Os ${count} abertos num terminal ficam como estão.`
        : `The ${count} open in a terminal stay as they are.`,
  oneOpenStays: (): string =>
    now() === "pt"
      ? "O aberto num terminal fica como está."
      : "The one open in a terminal stays as it is.",
  terminalLeft: ({ count }: { count: number }): string =>
    count === 1
      ? now() === "pt"
        ? `${count} agente aberto num terminal ficou ligado.`
        : `${count} agent open in a terminal keeps running.`
      : now() === "pt"
        ? `${count} agentes abertos num terminal ficaram ligados.`
        : `${count} agents open in a terminal keep running.`,
  othersGoOn: (): string =>
    now() === "pt"
      ? "Os agentes dos seus outros computadores continuam."
      : "The agents on your other computers keep running.",
};

export const dayEnd = {
  hello: (): string =>
    now() === "pt"
      ? "Esperando o Windows Hello pro pedido ao Mac…"
      : "Waiting for Windows Hello to ask your Mac…",
  macAccepted: (): string => (now() === "pt" ? "O Mac aceitou." : "Your Mac accepted."),
  onlyWindows: (): string => (now() === "pt" ? "Liberar só o Windows" : "Pause only Windows"),
  askOnlyWindows: (): string => (now() === "pt" ? "Liberar só o Windows?" : "Pause only Windows?"),
  freeNow: (): string => (now() === "pt" ? "Liberar agora" : "Pause now"),
  awayHow: (): string =>
    now() === "pt"
      ? 'O Mac está ligado pela internet: "Liberar só o Windows" desliga só os daqui, e os do Mac continuam.'
      : "Your Mac is linked over the internet: “Pause only Windows” pauses only the agents here, and the ones on your Mac keep running.",
  silentHow: (): string =>
    now() === "pt"
      ? 'O Mac não responde: "Liberar só o Windows" desliga só os daqui, e o Mac fica como está.'
      : "Your Mac isn't responding: “Pause only Windows” pauses only the agents here, and your Mac stays as it is.",
  macFirst: (): string =>
    now() === "pt"
      ? "Primeiro o Mac pede o Windows Hello. Se você recusar, ou se o Mac disser não, nada muda em lado nenhum."
      : "Your Mac asks for Windows Hello first. If you decline, or your Mac says no, nothing changes anywhere.",
  unknown: (): string =>
    now() === "pt"
      ? "A Bridge respondeu num formato que a tela não conhece."
      : "Bridge got an answer this screen can't read.",
  resumesWindows: (): string =>
    now() === "pt" ? "Retomando os do Windows…" : "Resuming the agents on Windows…",
  freesWindows: (): string =>
    now() === "pt" ? "Liberando só o Windows…" : "Pausing only Windows…",
  resumesBoth: (): string =>
    now() === "pt"
      ? "Retomando: o Mac primeiro, depois o Windows…"
      : "Resuming: your Mac first, then Windows…",
  pausesBoth: (): string =>
    now() === "pt"
      ? "Desligando: o Mac primeiro, depois o Windows…"
      : "Pausing: your Mac first, then Windows…",
  unseen: (): string =>
    now() === "pt"
      ? "Não consegui ver os agentes deste Windows. Liberar mesmo assim?"
      : "Bridge couldn't see the agents on this computer. Pause anyway?",
  isFree: (): string =>
    now() === "pt" ? "O Windows está livre." : "Everything on Windows is paused.",
  noText: (): string => (now() === "pt" ? "erro sem texto" : "an error without details"),
  oddState: (): string =>
    now() === "pt"
      ? "O núcleo mandou o estado do Windows numa forma que a tela não conhece."
      : "Bridge got the state of Windows in a form this screen can't read.",
  counting: (): string =>
    now() === "pt"
      ? "Contando os agentes daqui antes de liberar."
      : "Counting the agents here before pausing.",
  freeKept: ({ count }: { count: number }): string =>
    count === 1
      ? now() === "pt"
        ? `O Windows está livre · ${count} agente guardado.`
        : `Everything on Windows is paused · ${count} agent kept.`
      : now() === "pt"
        ? `O Windows está livre · ${count} agentes guardados.`
        : `Everything on Windows is paused · ${count} agents kept.`,
  seeing: (): string =>
    now() === "pt" ? "Vendo se o Windows está livre…" : "Checking if Windows is paused…",
};

export const stillWorking = {
  wait: (): string => (now() === "pt" ? "Esperar mais" : "Keep waiting"),
  stop: (): string => (now() === "pt" ? "Parar mesmo assim" : "Pause anyway"),
  keep: (): string => (now() === "pt" ? "Deixar ligado" : "Keep running"),
  cost: ({ button }: { button: string }): string =>
    now() === "pt"
      ? `"${button}" para todos agora, e o que estiver no meio se perde.`
      : `“${button}” pauses them all now, and whatever is half done is lost.`,
  macNot: ({ reason }: { reason: string }): string =>
    now() === "pt"
      ? `O Mac ainda não desligou: ${reason}. Nenhum agente do Mac foi parado.`
      : `Your Mac isn't paused yet: ${reason}. No agent on your Mac was paused.`,
  windowsNot: ({ reason }: { reason: string }): string =>
    now() === "pt"
      ? `O Windows ainda não está livre: ${reason}. Nenhum agente do Windows foi parado.`
      : `Windows isn't paused yet: ${reason}. No agent on Windows was paused.`,
  slowOne: ({ agents, time }: { agents: string; time: string }): string =>
    now() === "pt"
      ? `${agents} continua trabalhando depois de ${time}`
      : `${agents} is still working after ${time}`,
  slowMany: ({ agents, time }: { agents: string; time: string }): string =>
    now() === "pt"
      ? `${agents} continuam trabalhando depois de ${time}`
      : `${agents} are still working after ${time}`,
  unread: ({ time }: { time: string }): string =>
    now() === "pt"
      ? `passaram ${time} e não consegui ver se os agentes terminaram`
      : `${time} passed and Bridge couldn't see if the agents finished`,
  changedOne: ({ agents }: { agents: string }): string =>
    now() === "pt"
      ? `${agents} começou a trabalhar depois da pergunta`
      : `${agents} started working after the question`,
  changedMany: ({ agents }: { agents: string }): string =>
    now() === "pt"
      ? `${agents} começaram a trabalhar depois da pergunta`
      : `${agents} started working after the question`,
  andSeconds: ({ minutes, seconds }: { minutes: string; seconds: string }): string =>
    now() === "pt" ? `${minutes} min e ${seconds} s` : `${minutes} min ${seconds} s`,
  and: ({ head, last }: { head: string; last: string }): string =>
    now() === "pt" ? `${head} e ${last}` : `${head} and ${last}`,
};

export const menuBar = {
  memory: (): string => (now() === "pt" ? "RAM livre" : "Free memory"),
  cancel: (): string => (now() === "pt" ? "Cancelar" : "Cancel"),
  confirm: (): string => (now() === "pt" ? "Confirmar" : "Confirm"),
  open: (): string => (now() === "pt" ? "Abrir a Bridge" : "Open Bridge"),
  quit: (): string => (now() === "pt" ? "Sair" : "Quit"),
  background: ({ total }: { total: string }): string =>
    now() === "pt" ? `${total} em segundo plano` : `${total} in the background`,
  askNow: (): string =>
    now() === "pt"
      ? "Liberar o Windows agora? Os agentes param no meio do que estiverem fazendo."
      : "Pause all on Windows now? The agents stop in the middle of what they are doing.",
  ask: ({ minutes }: { minutes: string }): string =>
    now() === "pt"
      ? `Liberar o Windows? Os agentes esperam terminar o que estão fazendo (até ${minutes} min). Se alguém não terminar, a Bridge pergunta antes de parar.`
      : `Pause all on Windows? The agents finish what they are doing first (up to ${minutes} min). If one doesn't finish, Bridge asks before stopping it.`,
  working: (): string => (now() === "pt" ? "Windows trabalhando" : "Windows is working"),
  free: (): string => (now() === "pt" ? "Windows livre" : "Windows: all paused"),
  away: (): string => (now() === "pt" ? "Windows fora do ar" : "Windows is offline"),
  unknown: (): string => (now() === "pt" ? "Estado desconhecido" : "Unknown state"),
  looking: (): string => (now() === "pt" ? "Procurando o Windows…" : "Looking for Windows…"),
  resuming: (): string => (now() === "pt" ? "Religando o Windows" : "Resuming Windows"),
  freeing: (): string => (now() === "pt" ? "Liberando o Windows" : "Pausing all on Windows"),
  freeOf: ({ free, total }: { free: string; total: string }): string =>
    now() === "pt" ? `${free} de ${total}` : `${free} of ${total}`,
};

export const leaving = {
  moving: (): string =>
    now() === "pt" ? "Um agente está mudando de computador" : "An agent is moving right now",
  movingWhy: (): string =>
    now() === "pt"
      ? "Se você sair agora, a mudança para no meio, e a Bridge só a resolve quando abrir de novo."
      : "If you quit now, the move stops halfway, and Bridge only sorts it out when you open it again.",
  wait: (): string => (now() === "pt" ? "Esperar" : "Wait"),
  anyway: (): string => (now() === "pt" ? "Sair mesmo assim" : "Quit anyway"),
  unseen: (): string =>
    now() === "pt"
      ? "Os seus outros computadores deixam de ver este"
      : "Your other computers will stop seeing this one",
  unseenWhy: (): string =>
    now() === "pt"
      ? "Eles voltam a vê-lo quando a Bridge abrir. Para continuar à vista, feche só a janela: a Bridge fica na barra de menus."
      : "They see it again when you open Bridge. To stay visible, just close the window: Bridge stays in the menu bar.",
  toApplications: (): string =>
    now() === "pt" ? "Arraste a Bridge para Aplicativos" : "Drag Bridge to Applications",
  toApplicationsWhy: (): string =>
    now() === "pt"
      ? "Aberta daqui, ela não consegue se atualizar nem abrir com o Mac. Arraste o ícone para a pasta Aplicativos e abra a Bridge de lá."
      : "From here, Bridge can't update itself or open with your Mac. Drag its icon to the Applications folder and open it from there.",
};

export const frame = {
  discardAsk: ({ what }: { what: string }): string =>
    now() === "pt" ? `Descartar as alterações em ${what}?` : `Discard the changes in ${what}?`,
  discard: (): string => (now() === "pt" ? "Descartar" : "Discard"),
  keepEditing: (): string => (now() === "pt" ? "Continuar editando" : "Keep editing"),
  lost: (): string =>
    now() === "pt"
      ? "O que você mudou e não salvou se perde."
      : "Anything you changed and didn't save is lost.",
  refresh: (): string => (now() === "pt" ? "Atualizar" : "Refresh"),
  refreshHelp: (): string =>
    now() === "pt" ? "Olhar os computadores agora" : "Check the computers now",
  tabs: (): string => (now() === "pt" ? "Abas" : "Tabs"),
  demo: (): string => (now() === "pt" ? "Demonstração" : "Demo"),
  connected: (): string => (now() === "pt" ? "Windows · conectado" : "Windows · connected"),
  offline: (): string => (now() === "pt" ? "Windows · fora do ar" : "Windows · offline"),
  searching: (): string => (now() === "pt" ? "Windows · procurando…" : "Windows · searching…"),
  minimize: (): string => (now() === "pt" ? "Minimizar a janela" : "Minimize the window"),
  maximize: (): string => (now() === "pt" ? "Maximizar a janela" : "Maximize the window"),
  restore: (): string => (now() === "pt" ? "Restaurar a janela" : "Restore the window"),
  close: (): string => (now() === "pt" ? "Fechar a janela" : "Close the window"),
  youAreHere: ({ computer }: { computer: string }): string =>
    now() === "pt" ? `${computer}: você está aqui` : `${computer}: you are here`,
  copied: ({ command, agent }: { command: string; agent: string }): string =>
    now() === "pt"
      ? `Copiei o comando ${command}. Cole no terminal do Windows pra ver o agente ${agent}.`
      : `The command ${command} was copied. Paste it in the Windows terminal to see the agent ${agent}.`,
  demoOpens: ({ agent }: { agent: string }): string =>
    now() === "pt"
      ? `Na demonstração nada abre. No app de verdade, o agente ${agent} abriria no terminal padrão.`
      : `Nothing opens in the demo. In the real app, the agent ${agent} would open in the default terminal.`,
  demoFocus: (): string =>
    now() === "pt"
      ? "Na demonstração nenhuma janela muda. No app de verdade, o terminal desse agente viria pra frente."
      : "No window changes in the demo. In the real app, this agent's terminal would come to the front.",
  started: ({ agent, computer }: { agent: string; computer: string }): string =>
    now() === "pt"
      ? `O agente ${agent} abriu em segundo plano no ${computer}.`
      : `The agent ${agent} started in the background on ${computer}.`,
  resumed: ({ agent, computer }: { agent: string; computer: string }): string =>
    now() === "pt"
      ? `O agente ${agent} voltou a rodar no ${computer}, na mesma conversa.`
      : `Agent ${agent} is running again on ${computer}, in the same conversation.`,
  demoNothing: (): string =>
    now() === "pt" ? "Na demonstração nada abre." : "Nothing opens in the demo.",
};
