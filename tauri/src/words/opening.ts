import { now } from "./language.ts";

export const newAgent = {
  title: ({ there }: { there: string }): string =>
    now() === "pt" ? `Novo agente no ${there}` : `New agent on ${there}`,
  about: (): string =>
    now() === "pt"
      ? "Abre em segundo plano, sem janela. Depois dá pra ver no terminal pela lista."
      : "Starts in the background, with no window. You can see it in the terminal later, from the list.",
  preset: (): string => (now() === "pt" ? "Preset" : "Preset"),
  startsWith: (): string => (now() === "pt" ? "Começa com" : "Starts with"),
  startsWithLine: ({
    model,
    effort,
    window,
  }: {
    model: string;
    effort: string;
    window: string;
  }): string =>
    now() === "pt"
      ? `${model} · esforço ${effort} · janela ${window}`
      : `${model} · effort ${effort} · window ${window}`,
  noConfirmation: (): string =>
    now() === "pt" ? "Age sem pedir confirmação" : "Works without asking for confirmation",
  folder: (): string => (now() === "pt" ? "Pasta" : "Folder"),
  standard: (): string => (now() === "pt" ? "Pasta padrão" : "Default folder"),
  standardAt: ({ path }: { path: string }): string =>
    now() === "pt" ? `Pasta padrão (${path})` : `Default folder (${path})`,
  used: ({ there }: { there: string }): string =>
    now() === "pt" ? `Já usadas no ${there}` : `Already used on ${there}`,
  other: (): string => (now() === "pt" ? "Outra pasta…" : "Another folder…"),
  path: (): string => (now() === "pt" ? "Caminho da pasta" : "Folder path"),
  pathOnMac: (): string => (now() === "pt" ? "/caminho/do/projeto" : "/path/to/project"),
  pathOnWindows: (): string =>
    now() === "pt" ? "C:\\caminho\\do\\projeto" : "C:\\path\\to\\project",
  name: (): string => (now() === "pt" ? "Nome" : "Name"),
  automatic: (): string => (now() === "pt" ? "automático" : "automatic"),
  automaticAs: ({ name }: { name: string }): string =>
    now() === "pt" ? `automático (${name})` : `automatic (${name})`,
  message: (): string => (now() === "pt" ? "Mensagem inicial" : "First message"),
  messageNote: (): string =>
    now() === "pt"
      ? "Opcional. Vazia, o agente abre e espera."
      : "Optional. If empty, the agent starts and waits.",
  open: (): string => (now() === "pt" ? "Abrir" : "Start"),
  again: (): string => (now() === "pt" ? "Tentar de novo" : "Try again"),
  noFolder: (): string => (now() === "pt" ? "Escolha uma pasta." : "Choose a folder."),
};

export const newAgentOnMac = {
  choose: (): string => (now() === "pt" ? "Escolher…" : "Choose…"),
  chooseThis: (): string => (now() === "pt" ? "Escolher" : "Choose"),
  messageOptional: (): string =>
    now() === "pt" ? "Mensagem inicial, opcional" : "First message, optional",
  openTerminal: (): string =>
    now() === "pt" ? "Abrir no terminal pra aceitar" : "Open the terminal to accept",
  copyForWindows: (): string =>
    now() === "pt"
      ? "Copiar o comando pra colar no PowerShell do Windows"
      : "Copy the command to paste in PowerShell on Windows",
  trustCopied: (): string =>
    now() === "pt"
      ? "Copiei o comando. Cole no PowerShell do Windows, aceite a pasta no Claude Code e volte aqui pra abrir o agente."
      : "Command copied. Paste it in PowerShell on Windows, accept the folder in Claude Code and come back here to start the agent.",
  bypassCopied: (): string =>
    now() === "pt"
      ? "Copiei o comando. Cole no PowerShell do Windows, aceite o aviso do Claude Code (e a pasta, se ele perguntar), saia com /exit e volte aqui pra abrir o agente."
      : "Command copied. Paste it in PowerShell on Windows, accept Claude Code's warning (and the folder, if it asks), leave with /exit and come back here to start the agent.",
  trustOpened: (): string =>
    now() === "pt"
      ? "Abri o Claude Code nessa pasta no terminal. Aceite a pasta lá, feche a janela e volte aqui pra abrir o agente."
      : "Claude Code is open in this folder in the terminal. Accept the folder there, close the window and come back here to start the agent.",
  bypassOpened: (): string =>
    now() === "pt"
      ? "Abri o Claude Code no terminal. Aceite o aviso lá (e a pasta, se ele perguntar), saia com /exit e volte aqui pra abrir o agente."
      : "Claude Code is open in the terminal. Accept the warning there (and the folder, if it asks), leave with /exit and come back here to start the agent.",
  badFolder: (): string =>
    now() === "pt"
      ? "Essa pasta tem um caractere que a Bridge não põe num comando. Confira o caminho."
      : "This folder has a character that Bridge doesn't put in a command. Check the path.",
};

export const newAgentOnWindows = {
  opening: (): string => (now() === "pt" ? "Abrindo…" : "Starting…"),
  loading: (): string => (now() === "pt" ? "Lendo os presets…" : "Reading the presets…"),
  copy: (): string => (now() === "pt" ? "Copiar o comando" : "Copy the command"),
  opened: ({ name, there }: { name: string; there: string }): string =>
    now() === "pt"
      ? `O agente ${name} abriu em segundo plano no ${there}.`
      : `Agent ${name} started in the background on ${there}.`,
  trustCopied: (): string =>
    now() === "pt"
      ? "Copiei o comando. Cole no PowerShell, aceite a pasta no Claude Code e volte aqui pra abrir o agente."
      : "Command copied. Paste it in PowerShell, accept the folder in Claude Code and come back here to start the agent.",
  bypassCopied: (): string =>
    now() === "pt"
      ? "Copiei o comando. Cole no PowerShell, aceite o aviso do Claude Code (e a pasta, se ele perguntar), saia com /exit e volte aqui pra abrir o agente."
      : "Command copied. Paste it in PowerShell, accept Claude Code's warning (and the folder, if it asks), leave with /exit and come back here to start the agent.",
  notCopied: (): string =>
    now() === "pt"
      ? "Não consegui copiar. Selecione o comando acima, copie e cole no PowerShell."
      : "Bridge couldn't copy it. Select the command above, copy it and paste it in PowerShell.",
};

export const claudeAsks = {
  trustWhy: ({ there }: { there: string }): string =>
    now() === "pt"
      ? `O Claude Code ainda não conhece essa pasta no ${there}. Confiar libera, sem perguntar de novo, as permissões e os comandos que a própria pasta traz (em .claude e .mcp.json). Só confie em pasta sua ou de quem você conhece.`
      : `Claude Code doesn't know this folder on ${there} yet. Trusting it allows, without asking again, the permissions and commands the folder itself brings (in .claude and .mcp.json). Only trust a folder that is yours or from someone you know.`,
  bypassWhy: ({ there }: { there: string }): string =>
    now() === "pt"
      ? `Esse preset age sem pedir confirmação (⚡), e o Claude Code do ${there} ainda não teve o aviso desse modo aceito. Aceitar vale pra todos os agentes sem confirmação desse computador: eles rodam comandos e mexem em arquivos sem perguntar. Se não quiser, escolha um preset sem o ⚡.`
      : `This preset works without asking for confirmation (⚡), and the warning for that mode hasn't been accepted in Claude Code on ${there} yet. Accepting covers every agent without confirmation on that computer: they run commands and change files without asking. If you don't want that, choose a preset without the ⚡.`,
  trustButton: (): string =>
    now() === "pt" ? "Confiar na pasta e abrir" : "Trust the folder and start",
  bypassButton: (): string =>
    now() === "pt"
      ? "Aceitar o modo sem confirmação e abrir"
      : "Accept the mode without confirmation and start",
  trustFailed: ({ there }: { there: string }): string =>
    now() === "pt"
      ? `A Bridge tentou aceitar a pasta por você no ${there} e não conseguiu.`
      : `Bridge tried to accept the folder for you on ${there} and couldn't.`,
  bypassFailed: ({ there }: { there: string }): string =>
    now() === "pt"
      ? `A Bridge tentou aceitar o aviso por você no ${there} e não conseguiu.`
      : `Bridge tried to accept the warning for you on ${there} and couldn't.`,
  trustByHand: ({ there }: { there: string }): string =>
    now() === "pt"
      ? `O Claude Code ainda não conhece essa pasta no ${there}. Ele só abre em segundo plano depois que você aceitar a pasta uma vez.`
      : `Claude Code doesn't know this folder on ${there} yet. It only starts agents in the background there after you accept the folder once.`,
  bypassByHand: ({ there }: { there: string }): string =>
    now() === "pt"
      ? `Esse preset age sem pedir confirmação (⚡), e o Claude Code do ${there} só abre assim em segundo plano depois que você aceitar o aviso dele uma vez, no terminal. Aceitar vale pra todos os agentes sem confirmação desse computador: eles rodam comandos e mexem em arquivos sem perguntar. Se não quiser, escolha um preset sem o ⚡.`
      : `This preset works without asking for confirmation (⚡), and Claude Code on ${there} only starts agents that way in the background after you accept its warning once, in the terminal. Accepting covers every agent without confirmation on that computer: they run commands and change files without asking. If you don't want that, choose a preset without the ⚡.`,
  homeFolder: ({ there }: { there: string }): string =>
    now() === "pt"
      ? `O Claude Code não guarda confiança pra pasta pessoal do ${there}, então não abre agente em segundo plano nela. Escolha a pasta de um projeto.`
      : `Claude Code doesn't remember trust for the home folder on ${there}, so it doesn't start background agents in it. Choose a project folder.`,
};

export const acceptsAlone = {
  question: (): string =>
    now() === "pt"
      ? "A Bridge pode aceitar sozinha os avisos do Claude Code?"
      : "Can Bridge accept Claude Code's warnings by itself?",
  twoQuestions: (): string =>
    now() === "pt"
      ? "O Claude Code faz duas perguntas antes de abrir certos agentes em segundo plano, e a Bridge pode responder sim por você."
      : "Claude Code asks two questions before starting some agents in the background, and Bridge can answer yes for you.",
  newFolder: (): string =>
    now() === "pt"
      ? "Pasta nova: ele pergunta se você confia nela. Confiar libera, sem perguntar de novo, as permissões e os comandos que a própria pasta traz (em .claude e .mcp.json)."
      : "New folder: it asks whether you trust it. Trusting it allows, without asking again, the permissions and commands the folder itself brings (in .claude and .mcp.json).",
  bypass: (): string =>
    now() === "pt"
      ? "Preset com ⚡: na primeira vez em cada computador, ele mostra o aviso do modo sem confirmação. Aceitar vale pra todos os agentes ⚡ daquele computador: eles rodam comandos e mexem em arquivos sem perguntar. O próprio aviso diz que esse modo é pra um ambiente isolado."
      : "Preset with ⚡: the first time on each computer, it shows the warning for the mode without confirmation. Accepting covers every ⚡ agent on that computer: they run commands and change files without asking. The warning itself says this mode is for an isolated environment.",
  choice: (): string =>
    now() === "pt"
      ? "Com o sim, a Bridge aceita os dois sozinha, no Mac e no Windows. Com o não, ela mostra um botão a cada vez, e você decide na hora."
      : "With yes, Bridge accepts both by itself, on your Mac and on Windows. With no, it shows a button each time, and you decide then.",
  changeLater: (): string =>
    now() === "pt" ? "Dá pra trocar depois em Ajustes." : "You can change this later in Settings.",
  no: (): string => (now() === "pt" ? "Não, eu decido a cada vez" : "No, let me decide each time"),
  yes: (): string => (now() === "pt" ? "Sim, pode aceitar sozinha" : "Yes, accept them"),
};

export const openingRefused = {
  listUnread: ({ why }: { why: string }): string =>
    now() === "pt"
      ? `Não consegui conferir os agentes que já rodam nesse computador, então não abri nada: ${why}`
      : `Bridge couldn't check the agents already running on that computer, so it started nothing: ${why}`,
  nameTaken: ({ name }: { name: string }): string =>
    now() === "pt"
      ? `Já existe um agente rodando com o nome ${name} nesse computador. Escolha outro nome.`
      : `An agent named ${name} is already running on that computer. Choose another name.`,
  nameless: (): string => (now() === "pt" ? "agente" : "agent"),
};

export const sessionSteps = {
  listing: (): string => (now() === "pt" ? "A lista de agentes" : "Listing the agents"),
  opening: (): string => (now() === "pt" ? "Abrir o agente" : "Starting the agent"),
  resuming: (): string => (now() === "pt" ? "Retomar o agente" : "Resuming the agent"),
  stopping: (): string => (now() === "pt" ? "Parar o agente" : "Stopping the agent"),
  turningOff: (): string => (now() === "pt" ? "Desligar os agentes" : "Turning the agents off"),
  timedOut: ({ what }: { what: string }): string =>
    now() === "pt" ? `${what} passou do tempo.` : `${what} timed out.`,
  timedOutUnseen: ({ what }: { what: string }): string =>
    now() === "pt"
      ? `${what} passou do tempo e o agente não apareceu na lista. Confira a lista antes de tentar de novo.`
      : `${what} timed out and the agent didn't show in the list. Check the list before trying again.`,
  whichOpened: ({ what }: { what: string }): string =>
    now() === "pt"
      ? `${what}: o Claude Code não disse qual agente abriu.`
      : `${what}: Claude Code didn't say which agent it started.`,
  failed: ({ what, code }: { what: string; code: string }): string =>
    now() === "pt" ? `${what} saiu com erro ${code}` : `${what} ended with error ${code}`,
  strangeList: ({ there }: { there: string }): string =>
    now() === "pt"
      ? `O Claude Code do ${there} respondeu num formato que não conheço.`
      : `Claude Code on ${there} answered in a format Bridge doesn't know.`,
};

export const sessionErrors = {
  claudeMissing: (): string =>
    now() === "pt"
      ? "Não achei o Claude Code nesse computador."
      : "Claude Code isn't on that computer.",
  folderMissing: ({ folder }: { folder: string }): string =>
    now() === "pt"
      ? `A pasta ${folder} não existe nesse computador.`
      : `The folder ${folder} doesn't exist on that computer.`,
  stillRunning: ({ id }: { id: string }): string =>
    now() === "pt"
      ? `O agente ${id} ainda está rodando: retomar agora criaria uma cópia.`
      : `Agent ${id} is still running: resuming now would create a copy.`,
  notFound: ({ id }: { id: string }): string =>
    now() === "pt" ? `Não achei o agente ${id}.` : `Agent ${id} wasn't found.`,
  invalidAgent: ({ id }: { id: string }): string =>
    now() === "pt" ? `Agente inválido: ${id}` : `Invalid agent: ${id}`,
  invalidName: (): string =>
    now() === "pt"
      ? "Nome de agente inválido: use letras, números, ponto, - e _ (até 64), começando com letra ou número."
      : "Invalid agent name: use letters, numbers, period, - and _ (up to 64), starting with a letter or number.",
  invalidKeptName: (): string =>
    now() === "pt" ? "Nome de agente inválido." : "Invalid agent name.",
  invalidFolder: ({ folder }: { folder: string }): string =>
    now() === "pt" ? `Pasta inválida: ${folder}` : `Invalid folder: ${folder}`,
  emptyPrompt: (): string =>
    now() === "pt" ? "O recado do agente está vazio." : "The agent's message is empty.",
  longPrompt: ({ most }: { most: string }): string =>
    now() === "pt"
      ? `O recado do agente passou de ${most} caracteres.`
      : `The agent's message is over ${most} characters.`,
  dashPrompt: (): string =>
    now() === "pt"
      ? "O recado do agente não pode começar com -."
      : "The agent's message can't start with -.",
  controlPrompt: (): string =>
    now() === "pt"
      ? "O recado do agente tem um caractere de controle."
      : "The agent's message has a control character.",
  ownOption: ({ option }: { option: string }): string =>
    now() === "pt"
      ? `A opção ${option} é da Bridge, não do preset.`
      : `The option ${option} belongs to Bridge, not to the preset.`,
  badOption: (): string =>
    now() === "pt"
      ? "Uma opção do preset é longa demais ou tem caractere de controle."
      : "An option in the preset is too long or has a control character.",
  longCommand: (): string =>
    now() === "pt"
      ? "O comando ficou grande demais pro Windows; encurte o prompt ou as opções."
      : "The command is too long for Windows; shorten the prompt or the options.",
  inWorktree: (): string =>
    now() === "pt"
      ? "ele trabalha num worktree do Claude, e tirá-lo da lista podia apagar o que está lá"
      : "it works in a Claude Code worktree, and removing it from the list could delete what is there",
  nameDash: (): string =>
    now() === "pt" ? "O nome não pode começar com “-”." : "The name can't start with “-”.",
  nameLong: (): string =>
    now() === "pt"
      ? "O nome pode ter até 80 caracteres."
      : "The name can have up to 80 characters.",
  nameControl: (): string =>
    now() === "pt"
      ? "O nome tem um caractere que não dá pra usar."
      : "The name has a character that can't be used.",
  notBack: ({ why }: { why: string }): string =>
    now() === "pt" ? `O agente não voltou: ${why}.` : `The agent didn't come back: ${why}.`,
  backUnasked: ({ agent }: { agent: string }): string =>
    now() === "pt"
      ? `O agente ${agent} voltou a rodar, mas o Claude Code não repete a pergunta. Mande uma mensagem pra ele continuar.`
      : `Agent ${agent} is running again, but Claude Code won't repeat its question. Send a message to let it continue.`,
  backUnsure: ({ agent }: { agent: string }): string =>
    now() === "pt"
      ? `O agente ${agent} voltou a rodar. Não deu pra saber se ele tinha uma pergunta pra você. Mande uma mensagem pra ele continuar.`
      : `Agent ${agent} is running again. Bridge couldn't tell whether the agent had a question for you. Send a message to let it continue.`,
  copyOpened: ({ agent, id }: { agent: string; id: string }): string =>
    now() === "pt"
      ? `O Claude Code abriu uma cópia de ${agent} (${id}) em vez de o retomar, e o original continua na lista, sem rodar. Continue na cópia e tire o original da lista.`
      : `Claude Code started a copy of ${agent} (${id}) instead of resuming it, and the original is still in the list, not running. Continue in the copy and remove the original from the list.`,
  listUnchecked: ({ why }: { why: string }): string =>
    now() === "pt"
      ? `não deu pra conferir na lista (${why})`
      : `Bridge couldn't check the list (${why})`,
  markedFailed: (): string =>
    now() === "pt"
      ? "o Claude Code marcou o agente como falha"
      : "Claude Code marked the agent as failed",
  notUp: (): string =>
    now() === "pt" ? "ele não ficou de pé depois de retomar" : "it didn't stay up after resuming",
  notListed: (): string =>
    now() === "pt"
      ? "ele não apareceu na lista depois de retomar"
      : "it didn't show in the list after resuming",
};

export const sessionErrorsOnMac = {
  unreachable: (): string =>
    now() === "pt"
      ? "Não alcancei o Windows. Ele está ligado e na mesma rede de casa?"
      : "Bridge couldn't reach Windows. Is it on and on the same network?",
  copyNotStopped: ({ id, why }: { id: string; why: string }): string =>
    now() === "pt"
      ? `o Claude abriu uma cópia (${id}) em vez de retomar o agente, e a cópia não parou: ${why}`
      : `Claude Code opened a copy (${id}) instead of resuming the agent, and the copy didn't stop: ${why}`,
  tokenOnlyForKiwi: (): string =>
    now() === "pt" ? "o token do assento só vai pro kiwi" : "the token only goes to kiwi",
  inTime: (): string => (now() === "pt" ? "sem resposta em tempo" : "no answer in time"),
  powerShell: ({ code }: { code: string }): string =>
    now() === "pt"
      ? `O PowerShell do Windows saiu com erro ${code}`
      : `PowerShell on Windows ended with error ${code}`,
};

export const sessionErrorsOnWindows = {
  stopFirst: ({ id }: { id: string }): string =>
    now() === "pt"
      ? `O agente ${id} ainda está rodando: ele só sai da lista depois de parar.`
      : `Agent ${id} is still running: it only leaves the list after it stops.`,
  notInList: ({ id }: { id: string }): string =>
    now() === "pt" ? `Não achei o agente ${id} na lista.` : `Agent ${id} isn't in the list.`,
  copyNotStopped: ({ id, why }: { id: string; why: string }): string =>
    now() === "pt"
      ? `O agente já estava rodando, e a cópia ${id} que abriu não parou: ${why}`
      : `The agent was already running, and the copy ${id} that opened didn't stop: ${why}`,
  noTerminal: ({ why }: { why: string }): string =>
    now() === "pt"
      ? `não consegui abrir um terminal: ${why}`
      : `Bridge couldn't open a terminal: ${why}`,
  notRun: ({ program, why }: { program: string; why: string }): string =>
    now() === "pt"
      ? `não consegui rodar ${program}: ${why}`
      : `Bridge couldn't run ${program}: ${why}`,
  terminalUnread: ({ why }: { why: string }): string =>
    now() === "pt"
      ? `não consegui ler o terminal: ${why}`
      : `Bridge couldn't read the terminal: ${why}`,
  terminalUnwritten: ({ why }: { why: string }): string =>
    now() === "pt"
      ? `não consegui escrever no terminal: ${why}`
      : `Bridge couldn't write to the terminal: ${why}`,
  versionUnknown: ({ there }: { there: string }): string =>
    now() === "pt"
      ? `Não deu pra saber a versão do Claude Code do ${there}, então ele abriu sem poder consultar arquivos fora da pasta.`
      : `Bridge couldn't tell the version of Claude Code on ${there}, so the agent started without being able to read files outside the folder.`,
  versionOld: ({ needs, there, has }: { needs: string; there: string; has: string }): string =>
    now() === "pt"
      ? `Ele abriu sem poder consultar arquivos fora da pasta: isso pede o Claude Code ${needs} ou mais novo, e o do ${there} é o ${has}.`
      : `The agent started without being able to read files outside the folder: that needs Claude Code ${needs} or newer, and the one on ${there} is ${has}.`,
};

export const pausedAgents = {
  note: (): string =>
    now() === "pt"
      ? 'Estacionado enquanto o Windows está livre. Volta de onde parou quando você tocar em "Religar o Windows", na Ponte.'
      : "Paused with everything on Windows. It picks up where it left off when you press “Resume all on Windows”, in Computers.",
  unknown: (): string =>
    now() === "pt"
      ? 'Não consegui ver quem está estacionado no Windows, então o "Retomar" e o "Parar" ficam desligados até eu conseguir.'
      : 'Bridge couldn\'t see which agents are paused on Windows, so "Resume" and "Stop" stay off until it can.',
  resumeMessage: (): string =>
    now() === "pt"
      ? "A pessoa te religou pela Bridge. Continue de onde parou e confira se ficou algo pela metade."
      : "The person resumed you from Bridge. Continue where you left off and check whether anything was left half done.",
};

export const ownFailures = {
  notOpened: ({ program }: { program: string }): string =>
    now() === "pt"
      ? `a Bridge não conseguiu abrir o ${program}. Confira se ele está instalado neste computador`
      : `Bridge couldn't open ${program}. Check that it's installed on this computer`,
  inputUnread: (): string =>
    now() === "pt"
      ? "a Bridge não conseguiu ler o que ia enviar. Tente de novo"
      : "Bridge couldn't read what it was about to send. Try again",
  notPrepared: (): string =>
    now() === "pt"
      ? "a Bridge não conseguiu preparar o pedido. Atualize a Bridge nos dois computadores e tente de novo"
      : "Bridge couldn't prepare the request. Update Bridge on both computers and try again",
  codeDamaged: (): string =>
    now() === "pt"
      ? "o código chegou incompleto ou estragado. Tente de novo"
      : "the code arrived incomplete or damaged. Try again",
  codeUnchecked: (): string =>
    now() === "pt"
      ? "a Bridge não conseguiu conferir o código que chegou. Veja se há espaço no disco e tente de novo"
      : "Bridge couldn't check the code that arrived. Make sure the disk has free space and try again",
  workNotKept: ({ why }: { why: string }): string =>
    now() === "pt"
      ? `não deu para guardar as mudanças sem commit: ${why}`
      : `the uncommitted changes couldn't be saved: ${why}`,
  macNotAnswering: (): string =>
    now() === "pt"
      ? "O Mac não conseguiu responder. Atualize a Bridge no Mac e tente de novo."
      : "Your Mac couldn't answer. Update Bridge on your Mac and try again.",
};

export const afterOpening = {
  notYet: ({ name, there }: { name: string; there: string }): string =>
    now() === "pt"
      ? `O agente ${name} está na lista do ${there}, mas ainda não começou a rodar. Se continuar assim, use Retomar na linha dele.`
      : `Agent ${name} is in the list on ${there}, but it isn't running yet. If it stays that way, use Resume on its row.`,
  failed: ({ name, there }: { name: string; there: string }): string =>
    now() === "pt"
      ? `O agente ${name} está na lista do ${there}, mas o Claude Code o marcou como falha. Tire-o da lista antes de abrir outro.`
      : `Agent ${name} is in the list on ${there}, but Claude Code marked it as failed. Remove it from the list before starting another one.`,
  unseen: ({ name, there }: { name: string; there: string }): string =>
    now() === "pt"
      ? `O Claude Code disse que abriu o agente ${name}, mas a Bridge não conseguiu confirmar na lista do ${there}. Veja a lista antes de abrir outro.`
      : `Claude Code said it started agent ${name}, but Bridge couldn't confirm it in the list on ${there}. Check the list before starting another one.`,
};
