import { now } from "./language.ts";

export const agentList = {
  title: (): string => (now() === "pt" ? "Agentes" : "Agents"),
  looking: (): string => (now() === "pt" ? "Procurando os agentes…" : "Looking for the agents…"),
  lookingShort: (): string => (now() === "pt" ? "procurando…" : "looking…"),
  agents: ({ count }: { count: number }): string =>
    count === 1
      ? now() === "pt"
        ? `${count} agente`
        : `${count} agent`
      : now() === "pt"
        ? `${count} agentes`
        : `${count} agents`,
  noAgents: (): string => (now() === "pt" ? "nenhum agente" : "no agents"),
  agentsOn: ({ count, there }: { count: number; there: string }): string =>
    count === 1
      ? now() === "pt"
        ? `${count} agente no ${there}.`
        : `${count} agent on ${there}.`
      : now() === "pt"
        ? `${count} agentes no ${there}.`
        : `${count} agents on ${there}.`,
  agentsOnBoth: ({
    count,
    here,
    others,
    there,
  }: {
    count: number;
    here: string;
    others: string;
    there: string;
  }): string =>
    count === 1
      ? now() === "pt"
        ? `${count} agente no ${here}, ${others} no ${there}.`
        : `${count} agent on ${here}, ${others} on ${there}.`
      : now() === "pt"
        ? `${count} agentes no ${here}, ${others} no ${there}.`
        : `${count} agents on ${here}, ${others} on ${there}.`,
  withTerminal: ({ agents, open }: { agents: string; open: string }): string =>
    now() === "pt" ? `${agents} · ${open} num terminal` : `${agents} · ${open} in a terminal`,
  newAgent: (): string => (now() === "pt" ? "Agente" : "Agent"),
  background: (): string => (now() === "pt" ? "Em segundo plano" : "In the background"),
  inTerminal: (): string => (now() === "pt" ? "Abertos num terminal" : "Open in a terminal"),
  close: (): string => (now() === "pt" ? "Fechar" : "Close"),
  cancel: (): string => (now() === "pt" ? "Cancelar" : "Cancel"),
  openInTerminal: (): string => (now() === "pt" ? "Abrir no terminal" : "Open in terminal"),
  goToTerminal: (): string => (now() === "pt" ? "Ir pro terminal" : "Go to terminal"),
  copyFolder: (): string => (now() === "pt" ? "Copiar a pasta" : "Copy the folder"),
  copyConversation: (): string =>
    now() === "pt" ? "Copiar o id da conversa" : "Copy the conversation ID",
  copyResume: (): string =>
    now() === "pt" ? "Copiar comando de retomar" : "Copy the resume command",
  runningFor: (): string =>
    now() === "pt"
      ? "Há quanto tempo este agente está rodando"
      : "How long this agent has been running",
  noKnownId: (): string =>
    now() === "pt"
      ? "Este agente não tem um id que a Bridge reconheça."
      : "This agent has no ID that Bridge recognizes.",
};

export const agentStates = {
  ready: (): string => (now() === "pt" ? "pronto" : "ready"),
  working: (): string => (now() === "pt" ? "trabalhando" : "working"),
  waiting: (): string => (now() === "pt" ? "esperando" : "waiting"),
  needsYou: (): string => (now() === "pt" ? "precisa de você" : "needs you"),
  leftWaiting: (): string =>
    now() === "pt" ? "precisa de você · não está rodando" : "needs you · not running",
  asleep: (): string => (now() === "pt" ? "dormindo" : "asleep"),
  stopped: (): string => (now() === "pt" ? "parado" : "stopped"),
  failed: (): string => (now() === "pt" ? "falhou" : "failed"),
  unknown: (): string => (now() === "pt" ? "sem estado" : "no status"),
  readyHint: (): string =>
    now() === "pt"
      ? "Aberto, esperando a primeira mensagem."
      : "Open, waiting for the first message.",
  leftWaitingHint: (): string =>
    now() === "pt"
      ? "Esperava uma resposta sua, e o processo dele já não está rodando. Retome para continuar a mesma conversa."
      : "It was waiting for your answer, and its process is no longer running. Resume it to continue the same conversation.",
};

export const macAgentStates = {
  working: (): string =>
    now() === "pt" ? "Está no meio de um turno." : "In the middle of a turn.",
  waiting: (): string =>
    now() === "pt"
      ? "Terminou o turno e espera a próxima mensagem."
      : "Finished its turn and is waiting for the next message.",
  needsYou: (): string =>
    now() === "pt"
      ? "Parou numa pergunta ou num pedido de permissão. Abra o agente pra responder."
      : "Stopped at a question or a permission request. Open the agent to answer.",
  asleep: (): string =>
    now() === "pt"
      ? "Ficou parado e o Claude Code encerrou o processo pra poupar o computador. Ele volta de onde parou quando alguém abre ou responde."
      : "It was idle, so Claude Code ended the process to save resources. It picks up where it left off when someone opens it or answers.",
  stopped: (): string =>
    now() === "pt"
      ? "Foi parado. A conversa está guardada."
      : "It was stopped. The conversation is saved.",
  failed: (): string =>
    now() === "pt"
      ? "O processo caiu. A conversa está guardada."
      : "The process crashed. The conversation is saved.",
  unknown: (): string =>
    now() === "pt"
      ? "O Claude Code não disse o estado deste agente."
      : "Claude Code didn't give this agent's status.",
};

export const macAgentList = {
  lookingHere: (): string =>
    now() === "pt" ? "Procurando os agentes deste Mac…" : "Looking for the agents on this Mac…",
  noneHere: (): string =>
    now() === "pt" ? "Nenhum agente em segundo plano aqui." : "No agents in the background here.",
  noneOnWindows: (): string =>
    now() === "pt"
      ? "Nenhum agente em segundo plano no Windows."
      : "No agents in the background on Windows.",
  windowsFree: (): string => (now() === "pt" ? "livre pra você" : "all paused"),
  windowsSilent: (): string => (now() === "pt" ? "sem resposta" : "not responding"),
  windowsIsFree: (): string =>
    now() === "pt"
      ? "O Windows está livre. Os agentes de lá estão estacionados e continuam de onde pararam quando ele voltar ao trabalho."
      : "Everything on Windows is paused. Its agents pick up where they left off when you resume it.",
  windowsIsSilent: (): string =>
    now() === "pt"
      ? "O Windows não responde. Ele pode estar desligado, dormindo ou fora da rede."
      : "Windows isn't responding. It may be off, asleep or off the network.",
  windowsNotYet: (): string =>
    now() === "pt" ? "Esperando o Windows responder…" : "Waiting for Windows to respond…",
  youAreHere: (): string => (now() === "pt" ? "você está aqui" : "you are here"),
  newOn: ({ there }: { there: string }): string =>
    now() === "pt" ? `Novo agente no ${there}` : `New agent on ${there}`,
  newOnHelp: ({ there }: { there: string }): string =>
    now() === "pt"
      ? `Abre um agente em segundo plano no ${there}, a partir de um preset, sem janela`
      : `Starts an agent in the background on ${there}, from a preset, with no window`,
  inTerminalHelp: (): string =>
    now() === "pt"
      ? 'Agentes abertos numa janela de terminal. O botão de terminal leva até a aba deles. O "Desligar tudo" não mexe neles.'
      : "Agents open in a terminal window. The terminal button takes you to their tab. “Pause all” leaves them alone.",
  others: (): string => (now() === "pt" ? "Outros agentes" : "Other agents"),
  copyCommand: (): string => (now() === "pt" ? "Copiar comando" : "Copy command"),
  copyOpenCommand: (): string =>
    now() === "pt" ? "Copiar o comando que abre o agente" : "Copy the command that opens the agent",
  opensHelp: (): string =>
    now() === "pt"
      ? "Abre o agente no terminal padrão. Fechar o terminal não fecha o agente."
      : "Opens the agent in the default terminal. Closing the terminal doesn't close the agent.",
  copiesHelp: (): string =>
    now() === "pt"
      ? "Copia o claude attach pra colar no terminal do Windows"
      : "Copies claude attach to paste in the terminal on Windows",
  goesHelp: (): string =>
    now() === "pt"
      ? "Traz pra frente a janela e a aba do terminal onde esse agente roda"
      : "Brings forward the terminal window and tab where this agent runs",
  agentId: ({ id }: { id: string }): string => (now() === "pt" ? `Agente ${id}` : `Agent ${id}`),
  openOne: ({ name }: { name: string }): string =>
    now() === "pt" ? `Abrir o agente ${name} no terminal` : `Open agent ${name} in the terminal`,
  copyOne: ({ name }: { name: string }): string =>
    now() === "pt"
      ? `Copiar o comando que abre o agente ${name} no Windows`
      : `Copy the command that opens agent ${name} on Windows`,
  opensOneHelp: ({ id }: { id: string }): string =>
    now() === "pt"
      ? `Abre o agente no terminal padrão deste Mac (claude attach ${id}). Fechar a janela não fecha o agente.`
      : `Opens the agent in this Mac's default terminal (claude attach ${id}). Closing the window doesn't close the agent.`,
  copiesOneHelp: ({ id }: { id: string }): string =>
    now() === "pt"
      ? `Copia o comando claude attach ${id}, pra você colar no terminal do Windows.`
      : `Copies the command claude attach ${id}, for you to paste in the terminal on Windows.`,
  stopHelp: (): string =>
    now() === "pt"
      ? "Para o agente e tira da lista. A conversa fica guardada."
      : "Stops the agent and removes it from the list. The conversation stays saved.",
  removeHelp: (): string =>
    now() === "pt"
      ? "Tira da lista o agente que não roda mais. A conversa fica guardada."
      : "Removes from the list an agent that no longer runs. The conversation stays saved.",
};

export const windowsAgentList = {
  lookingHere: (): string => (now() === "pt" ? "Olhando os agentes…" : "Checking the agents…"),
  noneHere: (): string => (now() === "pt" ? "Nenhum agente aqui." : "No agents here."),
  noneOn: ({ there }: { there: string }): string =>
    now() === "pt" ? `Nenhum agente no ${there}.` : `No agents on ${there}.`,
  showsWhenLinked: ({ there }: { there: string }): string =>
    now() === "pt"
      ? `Os agentes do ${there} aparecem aqui quando as duas Bridges estiverem ligadas.`
      : `The agents on ${there} show here when the two computers are linked.`,
  moreFor: ({ name }: { name: string }): string =>
    now() === "pt" ? `Mais opções do agente ${name}` : `More options for agent ${name}`,
  inTerminal: (): string => (now() === "pt" ? "no terminal" : "in terminal"),
  parked: (): string => (now() === "pt" ? "estacionado" : "paused"),
  resume: (): string => (now() === "pt" ? "Retomar" : "Resume"),
  resumeOne: ({ name }: { name: string }): string =>
    now() === "pt" ? `Retomar o agente ${name}` : `Resume agent ${name}`,
  openOne: ({ name, there }: { name: string; there: string }): string =>
    now() === "pt"
      ? `Abrir o agente ${name} no terminal do ${there}`
      : `Open agent ${name} in the terminal on ${there}`,
  goToOne: ({ name, there }: { name: string; there: string }): string =>
    now() === "pt"
      ? `Ir pro terminal do agente ${name} no ${there}`
      : `Go to the terminal of agent ${name} on ${there}`,
  sendToMac: ({ name }: { name: string }): string =>
    now() === "pt" ? `Mandar o agente ${name} pro Mac` : `Move agent ${name} to your Mac`,
  stopOn: ({ name, there }: { name: string; there: string }): string =>
    now() === "pt" ? `Parar o agente ${name} no ${there}` : `Stop agent ${name} on ${there}`,
  copyOpen: (): string => (now() === "pt" ? "Copiar comando de abrir" : "Copy the open command"),
  resumed: (): string => (now() === "pt" ? "Retomado." : "Resumed."),
  copied: ({ text }: { text: string }): string =>
    now() === "pt" ? `Copiado: ${text}` : `Copied: ${text}`,
  notCopied: (): string => (now() === "pt" ? "Não consegui copiar." : "Bridge couldn't copy it."),
  noCore: (): string =>
    now() === "pt"
      ? "A Bridge não conseguiu falar com o núcleo. Feche e abra de novo."
      : "Bridge couldn't reach its core. Close it and open it again.",
  strangeCore: (): string =>
    now() === "pt"
      ? "O núcleo respondeu num formato que a tela não conhece."
      : "The core answered in a format this screen doesn't know.",
  noRole: (): string => (now() === "pt" ? "Sem papel" : "No role"),
  resting: (): string => (now() === "pt" ? "descansando" : "resting"),
  crossing: (): string => (now() === "pt" ? "atravessando…" : "moving…"),
};

export const endAgent = {
  stop: (): string => (now() === "pt" ? "Parar" : "Stop"),
  remove: (): string => (now() === "pt" ? "Tirar da lista" : "Remove from list"),
  stopOne: ({ name }: { name: string }): string =>
    now() === "pt" ? `Parar o agente ${name}` : `Stop agent ${name}`,
  removeOne: ({ name }: { name: string }): string =>
    now() === "pt" ? `Tirar da lista o agente ${name}` : `Remove agent ${name} from the list`,
  asksStop: ({ name }: { name: string }): string =>
    now() === "pt" ? `Parar o agente ${name}?` : `Stop agent ${name}?`,
  asksRemove: ({ name }: { name: string }): string =>
    now() === "pt" ? `Tirar da lista o agente ${name}?` : `Remove agent ${name} from the list?`,
  stops: ({ there }: { there: string }): string =>
    now() === "pt"
      ? `O agente para no ${there} e sai da lista.`
      : `The agent stops on ${there} and leaves the list.`,
  notRunning: ({ there }: { there: string }): string =>
    now() === "pt"
      ? `O agente não está mais rodando no ${there}. Ele sai da lista.`
      : `The agent is no longer running on ${there}. It leaves the list.`,
  conversationKept: (): string =>
    now() === "pt"
      ? "A conversa fica guardada: dá pra voltar a ela com claude --resume."
      : "The conversation stays saved: you can return to it with claude --resume.",
  worktreeStays: (): string =>
    now() === "pt"
      ? "Se ele trabalha num worktree do Claude, continua na lista, parado, pra não perder o que está lá."
      : "If it works in a Claude Code worktree, it stays in the list, stopped, so nothing there is lost.",
  left: ({ name, there }: { name: string; there: string }): string =>
    now() === "pt"
      ? `O agente ${name} saiu da lista do ${there}.`
      : `Agent ${name} left the list on ${there}.`,
  stoppedButListed: ({ name, why }: { name: string; why: string }): string =>
    now() === "pt"
      ? `O agente ${name} parou, mas continua na lista: ${why}`
      : `Agent ${name} stopped, but is still in the list: ${why}`,
  notStopped: ({ name, why }: { name: string; why: string }): string =>
    now() === "pt"
      ? `Não parei o agente ${name}: ${why}`
      : `Bridge didn't stop agent ${name}: ${why}`,
  noKnownId: (): string =>
    now() === "pt"
      ? "Esse agente não tem um id que a Bridge reconheça."
      : "That agent has no ID that Bridge recognizes.",
};

export const endAgentOnMac = {
  noId: (): string => (now() === "pt" ? "sem id" : "no ID"),
  removing: (): string =>
    now() === "pt" ? "Tirar o agente da lista" : "Removing the agent from the list",
};

export const endAgentOnWindows = {
  notRemoved: ({ name, why }: { name: string; why: string }): string =>
    now() === "pt"
      ? `Não tirei o agente ${name} da lista: ${why}`
      : `Bridge didn't remove agent ${name} from the list: ${why}`,
};

export const sending = {
  send: (): string => (now() === "pt" ? "Enviar mensagem" : "Send message"),
  sendTo: ({ name }: { name: string }): string =>
    now() === "pt" ? `Enviar mensagem ao agente ${name}` : `Send a message to agent ${name}`,
  messageFor: ({ name }: { name: string }): string =>
    now() === "pt" ? `Mensagem pra ${name}` : `Message to ${name}`,
  message: (): string => (now() === "pt" ? "Mensagem" : "Message"),
  sendIt: (): string => (now() === "pt" ? "Enviar" : "Send"),
  sendingNow: (): string => (now() === "pt" ? "Enviando…" : "Sending…"),
  sendHelp: (): string =>
    now() === "pt"
      ? "Escreve uma mensagem pra este agente, sem abrir o terminal"
      : "Write a message to this agent without opening the terminal",
  sendKeys: (): string => (now() === "pt" ? "Envia a mensagem (⌘↩)" : "Sends the message (⌘↩)"),
  copyOpenCommand: (): string =>
    now() === "pt" ? "Copiar o comando que abre o agente" : "Copy the command that opens the agent",
  writeThere: (): string =>
    now() === "pt"
      ? "Este agente está aberto num terminal: escreve pra ele lá."
      : "This agent is open in a terminal: write to it there.",
};

export const messageAnswers = {
  delivered: (): string => (now() === "pt" ? "Entregue." : "Delivered."),
  queued: (): string =>
    now() === "pt"
      ? "Na fila: ele lê quando terminar."
      : "Queued: the agent reads it when it finishes.",
  queuedBehindPermission: (): string =>
    now() === "pt"
      ? "Na fila: ele está esperando resposta a um pedido de permissão. Abra o agente para responder."
      : "Queued: the agent is waiting for an answer to a permission request. Open it to answer.",
  queuedOnTheMac: (): string =>
    now() === "pt"
      ? "Na fila: ele está esperando resposta a um pedido de permissão. Abra o agente no Mac para responder."
      : "Queued: the agent is waiting for an answer to a permission request. Open it on your Mac to answer.",
  needsAnswer: (): string =>
    now() === "pt"
      ? "Não entregue. Ele está esperando uma resposta tua."
      : "Not delivered. The agent is waiting for an answer from you.",
  notDelivered: ({ why }: { why: string }): string =>
    now() === "pt" ? `Não entregue: ${why}` : `Not delivered: ${why}`,
  unsure: ({ why }: { why: string }): string =>
    now() === "pt"
      ? `Não sei se chegou: ${why} Confere no agente antes de mandar de novo.`
      : `It's not clear whether it arrived: ${why} Check the agent before sending again.`,
  strangeCore: (): string =>
    now() === "pt"
      ? "o núcleo respondeu num formato que a tela não conhece."
      : "the core answered in a format this screen doesn't know.",
  silentCore: (): string =>
    now() === "pt" ? "o núcleo não respondeu." : "the core didn't answer.",
};

export const messageReasons = {
  asCommand: (): string =>
    now() === "pt"
      ? "o Claude Code leria essa mensagem como um comando."
      : "Claude Code would read this message as a command.",
  claudeRefused: (): string =>
    now() === "pt" ? "o Claude Code recusou a mensagem." : "Claude Code refused the message.",
  noConversation: (): string =>
    now() === "pt"
      ? "o Claude Code não achou mais essa conversa."
      : "Claude Code can no longer find this conversation.",
  noTerminal: (): string =>
    now() === "pt"
      ? "não consegui abrir o terminal invisível."
      : "Bridge couldn't open the invisible terminal.",
  notConfirmed: (): string =>
    now() === "pt" ? "o Claude Code não confirmou." : "Claude Code didn't confirm.",
  agentGone: (): string =>
    now() === "pt" ? "não achei mais esse agente." : "this agent is no longer there.",
  inTerminal: (): string =>
    now() === "pt" ? "esse agente está aberto num terminal." : "this agent is open in a terminal.",
  timedOut: (): string =>
    now() === "pt" ? "o Claude Code passou do tempo." : "Claude Code timed out.",
  whoWoke: (): string =>
    now() === "pt"
      ? "o Claude Code não disse qual agente acordou."
      : "Claude Code didn't say which agent it woke.",
  copyStopped: (): string =>
    now() === "pt"
      ? "o Claude Code abriu uma cópia do agente em vez de acordar ele. Parei a cópia."
      : "Claude Code opened a copy of the agent instead of waking it. Bridge stopped the copy.",
  toldOnTheMac: (): string =>
    now() === "pt"
      ? "o motivo está na Bridge do Mac: tenta por lá."
      : "the reason is in Bridge on your Mac: try from there.",
  unclear: (): string =>
    now() === "pt"
      ? "a resposta do Claude Code não foi clara."
      : "Claude Code's answer wasn't clear.",
};

export const messageFailures = {
  badAgent: (): string => (now() === "pt" ? "agente inválido." : "invalid agent."),
  tooBig: (): string =>
    now() === "pt"
      ? "a mensagem ficou grande demais pro Windows."
      : "the message is too long for Windows.",
  notWoken: ({ code }: { code: string }): string =>
    now() === "pt"
      ? `o Claude Code não acordou o agente (erro ${code}).`
      : `Claude Code didn't wake the agent (error ${code}).`,
  copyStayed: ({ id, why }: { id: string; why: string }): string =>
    now() === "pt"
      ? `o Claude Code abriu uma cópia (${id}), e ela não parou: ${why}`
      : `Claude Code opened a copy (${id}), and it didn't stop: ${why}`,
  waking: (): string => (now() === "pt" ? "Acordar o agente" : "Waking the agent"),
};

export const messageFailuresOnMac = {
  windowsDropped: (): string =>
    now() === "pt" ? "a conexão com o Windows caiu." : "the connection to Windows dropped.",
};

export const messageFailuresOnWindows = {
  ranAgain: (): string =>
    now() === "pt"
      ? "o agente voltou a rodar antes da mensagem."
      : "the agent started running again before the message.",
  sending: (): string => (now() === "pt" ? "Enviar a mensagem" : "Sending the message"),
  noClaude: (): string =>
    now() === "pt" ? "não consegui chamar o Claude Code." : "Bridge couldn't run Claude Code.",
};

export const messageToMac = {
  oldBridge: (): string =>
    now() === "pt"
      ? "a Bridge do Mac ainda não recebe mensagens daqui. Atualiza a Bridge de lá."
      : "Bridge on your Mac can't receive messages from here yet. Update Bridge there.",
  notThere: (): string =>
    now() === "pt"
      ? "não achei esse agente em segundo plano no Mac."
      : "that background agent wasn't found on your Mac.",
  refused: (): string => (now() === "pt" ? "você recusou o pedido." : "you declined the request."),
  expired: (): string =>
    now() === "pt"
      ? "o pedido venceu antes da aprovação."
      : "the request expired before it was approved.",
  strange: (): string =>
    now() === "pt"
      ? "o Mac respondeu num formato que esta Bridge não conhece."
      : "your Mac answered in a format this Bridge can't read.",
  waitsThere: (): string =>
    now() === "pt"
      ? "ele está esperando uma resposta tua. Responde no Mac."
      : "it is waiting for your answer. Answer on your Mac.",
  noReason: (): string =>
    now() === "pt" ? "o Mac não disse o motivo." : "your Mac didn't say why.",
};

export const messageChecks = {
  hidden: ({ code }: { code: string }): string =>
    now() === "pt"
      ? `A mensagem tem um caractere que não aparece na tela (U+${code}). Tire e tente de novo.`
      : `The message has a character that doesn't show on screen (U+${code}). Remove it and try again.`,
  blank: (): string => (now() === "pt" ? "A mensagem está em branco." : "The message is empty."),
  tooLong: ({ most }: { most: string }): string =>
    now() === "pt"
      ? `A mensagem passou de ${most} caracteres.`
      : `The message is over ${most} characters.`,
  startsLikeCommand: (): string =>
    now() === "pt"
      ? "A mensagem não pode começar com -, / nem !: o Claude Code pode ler como comando."
      : "The message can't start with -, / or !, because Claude Code may read it as a command.",
};

export const staysAwake = {
  reason: ({ count }: { count: number }): string =>
    count === 1
      ? now() === "pt"
        ? `Bridge: 1 agente veio de outro computador`
        : `Bridge: 1 agent came from another computer`
      : now() === "pt"
        ? `Bridge: ${count} agentes vieram de outro computador`
        : `Bridge: ${count} agents came from another computer`,
  line: ({ count }: { count: number }): string =>
    count === 1
      ? now() === "pt"
        ? `Não dorme enquanto 1 agente de fora está aqui.`
        : `Won't sleep by itself while 1 agent from another computer is here.`
      : now() === "pt"
        ? `Não dorme enquanto ${count} agentes de fora estão aqui.`
        : `Won't sleep by itself while ${count} agents from another computer are here.`,
  onBattery: ({ count }: { count: number }): string =>
    count === 1
      ? now() === "pt"
        ? `Na bateria, pode dormir mesmo com 1 agente de fora aqui.`
        : `On battery, it can still go to sleep with 1 agent from another computer here.`
      : now() === "pt"
        ? `Na bateria, pode dormir mesmo com ${count} agentes de fora aqui.`
        : `On battery, it can still go to sleep with ${count} agents from another computer here.`,
  mac: (): string =>
    now() === "pt"
      ? "Com a Bridge aberta, o Mac não dorme sozinho."
      : "While Bridge is open, your Mac won't sleep by itself.",
  windows: (): string =>
    now() === "pt"
      ? "Na tomada e com a Bridge aberta, o Windows não dorme sozinho."
      : "While it's plugged in and Bridge is open, Windows won't sleep by itself.",
  lid: (): string =>
    now() === "pt"
      ? "Se você fechar a tampa, ele dorme."
      : "Closing the lid still puts it to sleep.",
};
