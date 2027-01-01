import { now } from "./language.ts";

export const whereAgentsAre = {
  both: (): string =>
    now() === "pt"
      ? "Seus agentes estão nos dois computadores"
      : "Your agents are on both computers",
  many: ({ count }: { count: number }): string =>
    count === 1
      ? now() === "pt"
        ? `Seus agentes estão em ${count} computador`
        : `Your agents are on ${count} computer`
      : now() === "pt"
        ? `Seus agentes estão em ${count} computadores`
        : `Your agents are on ${count} computers`,
  only: ({ computer }: { computer: string }): string =>
    now() === "pt" ? `Seus agentes estão em ${computer}` : `Your agents are on ${computer}`,
  here: ({ computer }: { computer: string }): string =>
    now() === "pt"
      ? `Seus agentes estão aqui, no ${computer}`
      : `Your agents are here, on ${computer}`,
  there: ({ computer }: { computer: string }): string =>
    now() === "pt" ? `Seus agentes estão no ${computer}` : `Your agents are on ${computer}`,
};

export const ponte = {
  looking: (): string => (now() === "pt" ? "Procurando o Windows…" : "Looking for Windows…"),
  lookingMac: (): string => (now() === "pt" ? "Procurando o Mac…" : "Looking for your Mac…"),
  waiting: (): string =>
    now() === "pt" ? "Esperando ele responder." : "Waiting for it to answer.",
  away: (): string => (now() === "pt" ? "O Windows não responde" : "Windows isn't responding"),
  awayLine: (): string =>
    now() === "pt"
      ? "Ele pode estar desligado, dormindo ou fora da rede. Os agentes de lá continuam de onde pararam quando ele voltar."
      : "It may be off, asleep or off the network. Its agents pick up where they left off when it comes back.",
  nobody: (): string => (now() === "pt" ? "Nenhum agente no Windows" : "No agents on Windows"),
  nobodyLine: (): string =>
    now() === "pt"
      ? "Ligue um agente lá pela aba Agentes, ou libere o Windows."
      : "Start an agent there from the Agents tab, or pause all on Windows.",
  nobodyOnMac: (): string => (now() === "pt" ? "Nenhum agente no Mac" : "No agents on your Mac"),
  nobodyOnMacLine: (): string =>
    now() === "pt"
      ? "Ligue um agente pela aba Agentes, ou libere o Windows."
      : "Start an agent from the Agents tab, or pause all on Windows.",
  free: (): string => (now() === "pt" ? "O Windows está livre" : "Everything on Windows is paused"),
  freeThere: (): string =>
    now() === "pt"
      ? "Os agentes de lá estão estacionados e continuam de onde pararam quando ele voltar ao trabalho."
      : "The agents there are paused and pick up where they left off when you resume.",
  freeHere: (): string =>
    now() === "pt"
      ? "Os agentes daqui estão estacionados e continuam de onde pararam quando ele voltar ao trabalho."
      : "The agents here are paused and pick up where they left off when you resume.",
  needWindows: (): string =>
    now() === "pt"
      ? "Precisa do Windows livre? Traga o trabalho pro Mac e deixe o computador só pra você."
      : "Need Windows for yourself? Move the work to your Mac and keep that computer free.",
  bringWindows: (): string =>
    now() === "pt"
      ? "Traga pra cá os do Windows, ou deixe cada um onde está."
      : "Move the ones on Windows here, or leave each where it is.",
  noneFromWindows: (): string =>
    now() === "pt"
      ? "Nenhum dos que estão no Windows pode vir agora."
      : "None of the ones on Windows can move now.",
  bringMac: (): string =>
    now() === "pt"
      ? "Traga pra cá os do Mac, ou deixe cada um onde está."
      : "Move the ones on your Mac here, or leave each where it is.",
  noneFromMac: (): string =>
    now() === "pt"
      ? "Nenhum dos que estão no Mac pode vir agora: estão num terminal ou parados."
      : "None of the ones on your Mac can move now: they are in a terminal or stopped.",
  noneOfThem: (): string =>
    now() === "pt"
      ? "Nenhum deles pode vir agora: estão num terminal ou parados."
      : "None of them can move now: they are in a terminal or stopped.",
  backOnWindows: (): string =>
    now() === "pt"
      ? "Voltou pro Windows? Traga o trabalho pra cá."
      : "Back on Windows? Move the work here.",
  needComputer: (): string =>
    now() === "pt"
      ? "Precisa do computador livre? Libere o Windows: quem está aqui fica estacionado."
      : "Need this computer for yourself? Pause all on Windows: the agents here are paused.",
  windowsGetsFree: (): string =>
    now() === "pt"
      ? "Cada um continua de onde parou assim que chega. O Windows vai ficando livre."
      : "Each one picks up where it left off as soon as it arrives. Windows gets lighter as they leave.",
  macGetsFree: (): string =>
    now() === "pt"
      ? "Cada um continua de onde parou assim que chega. O Mac vai ficando livre."
      : "Each one picks up where it left off as soon as it arrives. Your Mac gets lighter as they leave.",
  sendBack: (): string =>
    now() === "pt"
      ? "O Windows está livre. Quando quiser, mande o trabalho de volta pra lá."
      : "Everything on Windows is paused. Move the work back there whenever you like.",
  goesOnHere: (): string =>
    now() === "pt"
      ? "Quem veio do Windows continua trabalhando aqui."
      : "The agents that came from Windows keep working here.",
  cancelling: (): string => (now() === "pt" ? "Cancelando a travessia…" : "Canceling the move…"),
  bringing: ({ count, computer }: { count: number; computer: string }): string =>
    count === 1
      ? now() === "pt"
        ? `Trazendo ${count} agente pro ${computer}…`
        : `Moving ${count} agent to ${computer}…`
      : now() === "pt"
        ? `Trazendo ${count} agentes pro ${computer}…`
        : `Moving ${count} agents to ${computer}…`,
  sending: ({ count, computer }: { count: number; computer: string }): string =>
    count === 1
      ? now() === "pt"
        ? `Mandando ${count} agente pro ${computer}…`
        : `Moving ${count} agent to ${computer}…`
      : now() === "pt"
        ? `Mandando ${count} agentes pro ${computer}…`
        : `Moving ${count} agents to ${computer}…`,
  whoStays: ({ to, from }: { to: string; from: string }): string =>
    now() === "pt"
      ? `Quem já chegou fica no ${to}. Quem está na ponte volta pro ${from}.`
      : `Whoever arrived stays on ${to}. Whoever is on the way goes back to ${from}.`,
  macByInternet: (): string =>
    now() === "pt" ? "O Mac está ligado pela internet" : "Your Mac is linked over the internet",
  macByInternetLine: (): string =>
    now() === "pt"
      ? "Ele não responde pela rede de casa. Os agentes dele aparecem aqui embaixo."
      : "It isn't answering over SSH. Its agents are shown below.",
  macNoAnswer: (): string => (now() === "pt" ? "O Mac não respondeu" : "Your Mac didn't answer"),
  macNoAnswerLine: (): string =>
    now() === "pt"
      ? "A Bridge de lá pode estar desatualizada."
      : "Bridge there may be out of date.",
  macAway: (): string => (now() === "pt" ? "O Mac não responde" : "Your Mac isn't responding"),
  macAwayLine: (): string =>
    now() === "pt"
      ? "Os agentes de lá continuam de onde pararam quando o elo voltar."
      : "Its agents pick up where they left off when the link comes back.",
};

export const card = {
  lookingAround: (): string => (now() === "pt" ? "olhando…" : "looking…"),
  gettingFree: (): string => (now() === "pt" ? "ficando livre" : "getting lighter"),
  receiving: (): string => (now() === "pt" ? "recebendo os agentes" : "receiving the agents"),
  onBattery: (): string => (now() === "pt" ? "na bateria" : "on battery"),
  pluggedIn: (): string => (now() === "pt" ? "na tomada" : "plugged in"),
  staysAwake: (): string => (now() === "pt" ? "não dorme sozinho" : "won't sleep by itself"),
  searching: (): string => (now() === "pt" ? "procurando…" : "searching…"),
  silent: (): string => (now() === "pt" ? "sem resposta" : "no answer"),
  isFree: (): string => (now() === "pt" ? "livre" : "all paused"),
  none: (): string => (now() === "pt" ? "nenhum agente" : "no agents"),
  noneHere: (): string => (now() === "pt" ? "nenhum agente aqui" : "no agents here"),
  allParked: (): string =>
    now() === "pt"
      ? "ninguém rodando: os agentes de lá estão estacionados"
      : "nothing running: the agents there are paused",
  agents: ({ count }: { count: number }): string =>
    count === 1
      ? now() === "pt"
        ? `${count} agente`
        : `${count} agent`
      : now() === "pt"
        ? `${count} agentes`
        : `${count} agents`,
  cameFromWindows: ({ count }: { count: number }): string =>
    count === 1
      ? now() === "pt"
        ? `${count} agente veio do Windows`
        : `${count} agent came from Windows`
      : now() === "pt"
        ? `${count} agentes vieram do Windows`
        : `${count} agents came from Windows`,
  gbFree: ({ size }: { size: string }): string =>
    now() === "pt" ? `${size} livres` : `${size} free`,
  gbOfMemory: ({ size }: { size: string }): string =>
    now() === "pt" ? `${size} de memória livre` : `${size} of memory free`,
  crossing: (): string => (now() === "pt" ? "atravessando…" : "moving…"),
  returning: (): string => (now() === "pt" ? "voltando…" : "coming back…"),
  arriving: (): string => (now() === "pt" ? "chegando" : "arriving"),
  inTerminal: (): string => (now() === "pt" ? "no terminal" : "in a terminal"),
  otherComputer: (): string => (now() === "pt" ? "o outro computador" : "the other computer"),
  terminals: ({ total }: { total: string }): string =>
    now() === "pt" ? `${total} no terminal` : `${total} in a terminal`,
  staysInTerminal: ({ who }: { who: string }): string =>
    now() === "pt"
      ? `${who} fica no Mac: está aberto num terminal.`
      : `${who} stays on your Mac: it is open in a terminal.`,
  stayInTerminal: ({ who }: { who: string }): string =>
    now() === "pt"
      ? `${who} ficam no Mac: estão abertos num terminal.`
      : `${who} stay on your Mac: they are open in a terminal.`,
  manyStay: ({ count }: { count: number }): string =>
    count === 1
      ? now() === "pt"
        ? `${count} agente fica no Mac: está aberto num terminal.`
        : `${count} agent stays on your Mac: it is open in a terminal.`
      : now() === "pt"
        ? `${count} agentes ficam no Mac: estão abertos num terminal.`
        : `${count} agents stay on your Mac: they are open in a terminal.`,
};

export const moving = {
  here: ({ agent }: { agent: string }): string =>
    now() === "pt" ? `Trazer o ${agent} pra cá` : `Move ${agent} here`,
  manyHere: ({ total }: { total: string }): string =>
    now() === "pt" ? `Trazer ${total} pra cá` : `Move ${total} here`,
  toWindows: ({ agent }: { agent: string }): string =>
    now() === "pt" ? `Mandar o ${agent} pro Windows` : `Move ${agent} to Windows`,
  manyToWindows: ({ total }: { total: string }): string =>
    now() === "pt" ? `Mandar ${total} pro Windows` : `Move ${total} to Windows`,
  timeOne: (): string =>
    now() === "pt" ? "Costuma levar menos de 1 minuto." : "It usually takes less than 1 minute.",
  timeMany: (): string =>
    now() === "pt"
      ? "Um de cada vez, cerca de 1 minuto cada um."
      : "One at a time, about 1 minute each.",
  nothingLost: (): string =>
    now() === "pt" ? "Ninguém perde o que estava fazendo." : "No agent loses what it was doing.",
  picksUp: (): string =>
    now() === "pt" ? "Cada um continua de onde parou." : "Each one picks up where it left off.",
  stays: ({ agent, computer, why }: { agent: string; computer: string; why: string }): string =>
    now() === "pt"
      ? `O ${agent} fica no ${computer}: ${why}`
      : `${agent} stays on ${computer}: ${why}`,
  filesStayCome: ({ owners, computer }: { owners: string; computer: string }): string =>
    now() === "pt"
      ? `Os arquivos ${owners} ficam no ${computer}. Só a conversa vem.`
      : `The files of ${owners} stay on ${computer}. Only the conversation comes.`,
  filesStayGo: ({ owners, computer }: { owners: string; computer: string }): string =>
    now() === "pt"
      ? `Os arquivos ${owners} ficam no ${computer}. Só a conversa vai.`
      : `The files of ${owners} stay on ${computer}. Only the conversation goes.`,
  nothingToBring: (): string =>
    now() === "pt"
      ? "ainda não recebeu nenhuma mensagem, então não tem o que levar"
      : "it hasn't received any message yet, so there is nothing to move",
  goingBack: ({ computer }: { computer: string }): string =>
    now() === "pt" ? `Voltando pro ${computer}…` : `Going back to ${computer}…`,
  arrivedOf: ({ count, total }: { count: number; total: string }): string =>
    count === 1
      ? now() === "pt"
        ? `${count} de ${total} já chegou`
        : `${count} of ${total} arrived`
      : now() === "pt"
        ? `${count} de ${total} já chegaram`
        : `${count} of ${total} arrived`,
  cancel: (): string => (now() === "pt" ? "Cancelar" : "Cancel"),
  ok: (): string => (now() === "pt" ? "Ok" : "OK"),
  ifCanceled: ({ computer }: { computer: string }): string =>
    now() === "pt"
      ? `Se cancelar: quem chegou fica no ${computer}, quem está na ponte volta.`
      : `If you cancel: whoever arrived stays on ${computer}, whoever is on the way goes back.`,
  hideDetails: (): string => (now() === "pt" ? "Esconder detalhes" : "Hide details"),
  showDetails: (): string => (now() === "pt" ? "Ver detalhes" : "Show details"),
  canceled: ({ title }: { title: string }): string =>
    now() === "pt" ? `Cancelado. ${title}` : `Canceled. ${title}`,
  windowsNotFreed: (): string =>
    now() === "pt" ? "O Windows não foi liberado." : "Windows was not paused.",
  arrivedAt: ({ count, computer }: { count: number; computer: string }): string =>
    count === 1
      ? now() === "pt"
        ? `${count} agente chegou no ${computer}.`
        : `${count} agent arrived on ${computer}.`
      : now() === "pt"
        ? `${count} agentes chegaram no ${computer}.`
        : `${count} agents arrived on ${computer}.`,
  freeingWindows: (): string =>
    now() === "pt"
      ? "Liberando o Windows: quem ficou lá é estacionado."
      : "Pausing all on Windows: whoever stayed there is paused.",
  queued: (): string => (now() === "pt" ? "na fila" : "in line"),
  goesBack: ({ computer }: { computer: string }): string =>
    now() === "pt" ? `voltando pro ${computer}…` : `going back to ${computer}…`,
  arrived: (): string => (now() === "pt" ? "chegou" : "arrived"),
  didNotArrive: (): string => (now() === "pt" ? "não chegou" : "didn't arrive"),
  didNotLeave: ({ computer }: { computer: string }): string =>
    now() === "pt" ? `não saiu do ${computer}` : `didn't leave ${computer}`,
  again: (): string => (now() === "pt" ? "Tentar de novo" : "Try again"),
  homeComesBack: (): string =>
    now() === "pt"
      ? "A ponte de casa volta sozinha quando os dois estiverem na mesma rede."
      : "The link over SSH comes back by itself when both are on the same network.",
  cannotBring: (): string =>
    now() === "pt"
      ? "Não dá pra trazer os agentes agora. Eles continuam de onde pararam quando o Windows voltar."
      : "The agents can't move now. They pick up where they left off when Windows comes back.",
  bringHelp: (): string =>
    now() === "pt"
      ? "Pede o Touch ID uma vez, traz esses agentes pro Mac, um de cada vez, e libera o Windows se todos chegarem"
      : "Asks for Touch ID once, moves these agents to your Mac one at a time, and pauses all on Windows if they all arrive",
  sendHelp: (): string =>
    now() === "pt"
      ? "Põe o Windows de volta ao trabalho, se ele estiver livre, e devolve esses agentes pra lá, um de cada vez"
      : "Resumes Windows if it is paused, and moves these agents back there one at a time",
  switchedOff: ({ why }: { why: string }): string =>
    now() === "pt"
      ? `Desligado: ${why}. Liga em Ajustes → Ponte ao vivo (em teste).`
      : `Off: ${why}. Turn it on in Settings → Live link (in testing).`,
};

export const pausing = {
  ask: (): string => (now() === "pt" ? "Liberar o Windows?" : "Pause all on Windows?"),
  now: (): string => (now() === "pt" ? "Liberar agora" : "Pause now"),
  all: (): string => (now() === "pt" ? "Liberar o Windows" : "Pause all on Windows"),
  only: (): string => (now() === "pt" ? "Só liberar o Windows" : "Just pause all on Windows"),
  safely: (): string =>
    now() === "pt" ? "Estacionar quem está lá e liberar" : "Pause each one when it finishes",
  midway: (): string =>
    now() === "pt" ? "Liberar agora, parando no meio" : "Pause now, even mid-task",
  resume: (): string => (now() === "pt" ? "Religar o Windows" : "Resume all on Windows"),
  short: (): string => (now() === "pt" ? "Agora" : "Now"),
  help: (): string =>
    now() === "pt"
      ? "Estaciona os agentes do Windows onde estão, sem trazer ninguém, e deixa a memória dele livre"
      : "Pauses the agents on Windows where they are, without moving any, and frees its memory",
  resumeHelp: (): string =>
    now() === "pt"
      ? "Põe o Windows de volta ao trabalho: os agentes estacionados lá retomam de onde pararam"
      : "Resumes Windows: the agents paused there pick up where they left off",
  nowHelp: (): string =>
    now() === "pt"
      ? "Libera o Windows já: os agentes param no meio do que estiverem fazendo"
      : "Pauses all on Windows now: the agents stop in the middle of what they are doing",
  nobody: (): string =>
    now() === "pt"
      ? "Nenhum agente está rodando lá. A memória do Windows fica livre."
      : "No agent is running there. The memory on Windows is freed.",
  stopsNow: ({ count }: { count: number }): string =>
    count === 1
      ? now() === "pt"
        ? `${count} agente fica estacionado agora: eles param no meio do que estiverem fazendo, e a memória do Windows fica livre já.`
        : `${count} agent is paused now: it stops in the middle of what it is doing, and the memory on Windows is freed right away.`
      : now() === "pt"
        ? `${count} agentes ficam estacionados agora: eles param no meio do que estiverem fazendo, e a memória do Windows fica livre já.`
        : `${count} agents are paused now: they stop in the middle of what they are doing, and the memory on Windows is freed right away.`,
  waitsFirst: ({ count, minutes }: { count: number; minutes: string }): string =>
    count === 1
      ? now() === "pt"
        ? `${count} agente fica estacionado: eles esperam terminar o que estão fazendo (até ${minutes} min) e retomam quando o Windows voltar ao trabalho. Se alguém não terminar, a Bridge pergunta antes de parar.`
        : `${count} agent is paused: it finishes what it is doing first (up to ${minutes} min) and picks up when you resume Windows. If it doesn't finish, Bridge asks before stopping it.`
      : now() === "pt"
        ? `${count} agentes ficam estacionados: eles esperam terminar o que estão fazendo (até ${minutes} min) e retomam quando o Windows voltar ao trabalho. Se alguém não terminar, a Bridge pergunta antes de parar.`
        : `${count} agents are paused: they finish what they are doing first (up to ${minutes} min) and pick up when you resume Windows. If one doesn't finish, Bridge asks before stopping it.`,
};

export const sameFolder = {
  title: (): string =>
    now() === "pt" ? "Há outro agente na mesma pasta" : "Another agent is in the same folder",
  sendAnyway: (): string => (now() === "pt" ? "Mandar mesmo assim" : "Move anyway"),
  bringAnyway: (): string => (now() === "pt" ? "Trazer mesmo assim" : "Move anyway"),
  staysOne: ({
    who,
    owners,
    computer,
  }: {
    who: string;
    owners: string;
    computer: string;
  }): string =>
    now() === "pt"
      ? `${who} também trabalha na pasta ${owners} e fica no ${computer}.`
      : `${who} also works in the folder of ${owners} and stays on ${computer}.`,
  staysMany: ({
    who,
    owners,
    computer,
  }: {
    who: string;
    owners: string;
    computer: string;
  }): string =>
    now() === "pt"
      ? `${who} também trabalham na pasta ${owners} e ficam no ${computer}.`
      : `${who} also work in the folder of ${owners} and stay on ${computer}.`,
  bothCome: ({ agent }: { agent: string }): string =>
    now() === "pt"
      ? `As mudanças sem commit dos dois vêm com o ${agent}.`
      : `The uncommitted changes of both come with ${agent}.`,
  allCome: ({ agent }: { agent: string }): string =>
    now() === "pt"
      ? `As mudanças sem commit de todos vêm com o ${agent}.`
      : `The uncommitted changes of all of them come with ${agent}.`,
  bothGo: ({ agent }: { agent: string }): string =>
    now() === "pt"
      ? `As mudanças sem commit dos dois vão com o ${agent}.`
      : `The uncommitted changes of both go with ${agent}.`,
  allGo: ({ agent }: { agent: string }): string =>
    now() === "pt"
      ? `As mudanças sem commit de todos vão com o ${agent}.`
      : `The uncommitted changes of all of them go with ${agent}.`,
};

export const movedTogether = {
  onlyOne: ({ agent, computer }: { agent: string; computer: string }): string =>
    now() === "pt"
      ? `O ${agent} não chegou no ${computer}.`
      : `${agent} didn't arrive on ${computer}.`,
  nobody: ({ computer }: { computer: string }): string =>
    now() === "pt" ? `Ninguém chegou no ${computer}.` : `No agent arrived on ${computer}.`,
  some: ({ count, total, computer }: { count: number; total: string; computer: string }): string =>
    count === 1
      ? now() === "pt"
        ? `Chegou ${count} de ${total} no ${computer}.`
        : `${count} of ${total} arrived on ${computer}.`
      : now() === "pt"
        ? `Chegaram ${count} de ${total} no ${computer}.`
        : `${count} of ${total} arrived on ${computer}.`,
  already: ({ computer, who }: { computer: string; who: string }): string =>
    now() === "pt" ? `Já no ${computer}: ${who}.` : `Already on ${computer}: ${who}.`,
  failed: ({ agent, why }: { agent: string; why: string }): string =>
    now() === "pt" ? `O ${agent} não chegou: ${why}` : `${agent} didn't arrive: ${why}`,
  stayedOne: ({ who, computer }: { who: string; computer: string }): string =>
    now() === "pt" ? `${who} não saiu do ${computer}.` : `${who} didn't leave ${computer}.`,
  stayedMany: ({ who, computer }: { who: string; computer: string }): string =>
    now() === "pt" ? `${who} não saíram do ${computer}.` : `${who} didn't leave ${computer}.`,
};
