import { now } from "./language.ts";

export const settingsPage = {
  subtitle: (): string =>
    now() === "pt"
      ? "Como a Bridge trabalha, e o que nunca sai deste Mac"
      : "How Bridge works, and what never leaves this Mac",
  worksOnMac: (): string =>
    now() === "pt" ? "Como a Bridge trabalha neste Mac." : "How Bridge works on this Mac.",
  worksOnWindows: (): string =>
    now() === "pt"
      ? "Como a Bridge trabalha neste Windows."
      : "How Bridge works on this Windows computer.",
  works: (): string => (now() === "pt" ? "Como a Bridge trabalha." : "How Bridge works."),
  accept: (): string =>
    now() === "pt"
      ? "Aceitar sozinha os avisos do Claude Code"
      : "Accept Claude Code's prompts automatically",
  acceptSays: (): string =>
    now() === "pt"
      ? "A Bridge responde sim por você quando o Claude Code pergunta se confia numa pasta nova ou mostra o aviso do ⚡."
      : "Bridge answers yes for you when Claude Code asks whether you trust a new folder or shows the ⚡ warning.",
  learnMore: (): string => (now() === "pt" ? "Saiba mais" : "Learn more"),
  live: (): string => (now() === "pt" ? "Ponte ao vivo (em teste)" : "Live moves (in testing)"),
  liveSays: (): string =>
    now() === "pt"
      ? 'Liga de verdade o "Trazer pra cá" e o "Mandar pro Windows". "Só liberar o Windows" e "Desligar tudo" funcionam dos dois jeitos.'
      : "Makes “Move here” and “Move to Windows” work for real. “Just pause all on Windows” and “Pause all” work either way.",
  liveDemo: (): string =>
    now() === "pt"
      ? "Na demonstração a Ponte funciona sempre, com um motor falso: nada sai de nenhum computador."
      : "In the demo, moving always works, with a pretend engine: nothing leaves any computer.",
  others: (): string => (now() === "pt" ? "Os seus outros computadores" : "Your other computers"),
  leavesOthers: (): string =>
    now() === "pt"
      ? "Ao sair da Bridge, este computador deixa de responder aos outros."
      : "When you quit Bridge, this computer stops answering the others.",
  connection: (): string => (now() === "pt" ? "Conexão com o Windows" : "Connection to Windows"),
  connectionSays: (): string =>
    now() === "pt" ? "Como a Bridge chega no Windows." : "How Bridge reaches Windows.",
  connectionMac: (): string => (now() === "pt" ? "Conexão com o Mac" : "Connection to your Mac"),
  terminal: (): string => (now() === "pt" ? "No terminal" : "In the terminal"),
  terminalSays: (): string =>
    now() === "pt"
      ? "Os agentes em segundo plano também aparecem no `claude agents`, e uma conversa parada volta com `claude --resume`."
      : "Background agents also show in `claude agents`, and a stopped conversation comes back with `claude --resume`.",
  log: (): string => (now() === "pt" ? "Log" : "Log"),
  logSays: (): string =>
    now() === "pt"
      ? "O que a Bridge fez, comando a comando: cada passo da Ponte, os erros e por que ela fechou."
      : "What Bridge did, command by command: every step of a move, the errors and why it closed.",
  noText: (): string => (now() === "pt" ? "erro sem texto" : "error with no text"),
  strange: (): string =>
    now() === "pt"
      ? "O núcleo mandou ajustes numa forma que a tela não conhece."
      : "Bridge's core sent settings in a format this screen doesn't know.",
};

export const settingsMac = {
  atStart: (): string => (now() === "pt" ? "Ao ligar o Mac" : "When your Mac starts"),
  open: (): string => (now() === "pt" ? "Abrir a Bridge com o Mac" : "Open Bridge with your Mac"),
  openSays: (): string =>
    now() === "pt"
      ? "Quando você entra na sua conta do Mac, a Bridge abre sozinha, e os seus outros computadores voltam a ver este. Com a tampa fechada, o Mac dorme e ninguém o alcança."
      : "When you log in to your Mac, Bridge opens by itself and your other computers see this one again. With the lid closed, your Mac sleeps and nothing can reach it.",
  openWaits: (): string =>
    now() === "pt"
      ? "Falta o seu sim: ligue a Bridge em Ajustes do Sistema, Geral, Itens de Início."
      : "Your approval is missing: turn on Bridge in System Settings, General, Login Items.",
  openFailed: (): string =>
    now() === "pt"
      ? "O macOS não deixou mudar isto agora. Tente de novo."
      : "macOS didn't allow this change right now. Try again.",
  systemSettings: (): string =>
    now() === "pt" ? "Abrir os Ajustes do Sistema" : "Open System Settings",
  link: (): string => (now() === "pt" ? "Elo com o Windows" : "Link with Windows"),
  linkOn: (): string =>
    now() === "pt"
      ? "A Bridge do Windows pode pedir coisas a este Mac"
      : "Bridge on Windows can ask this Mac for things",
  linkSays: (): string =>
    now() === "pt"
      ? "A Bridge do Windows vê este Mac e pede coisas pela conexão que o Mac abre. O que muda algo aqui pede o Windows Hello."
      : "Bridge on Windows sees this Mac and asks for things over the connection your Mac opens. Anything that changes something here needs Windows Hello.",
  noKeys: (): string =>
    now() === "pt"
      ? "Nenhuma chave do Windows Hello registrada: a Bridge do Windows só lê. Ela pede o registro, e você aceita aqui."
      : "No Windows Hello key registered: Bridge on Windows can only read. It asks to register, and you approve here.",
  keyAdded: ({ ago }: { ago: string }): string =>
    now() === "pt"
      ? `chave do Windows Hello, registrada ${ago}`
      : `Windows Hello key, registered ${ago}`,
  remove: (): string => (now() === "pt" ? "Tirar" : "Remove"),
  removeKey: ({ name }: { name: string }): string =>
    now() === "pt" ? `Tirar a chave ${name}` : `Remove the key ${name}`,
  removeAsk: ({ name }: { name: string }): string =>
    now() === "pt" ? `Tirar a chave "${name}"?` : `Remove the key “${name}”?`,
  removeSays: (): string =>
    now() === "pt"
      ? "A Bridge do Windows deixa de mudar coisas neste Mac até registrar uma chave de novo."
      : "Bridge on Windows can't change anything on this Mac until it registers a key again.",
  pairTitle: (): string =>
    now() === "pt"
      ? "A Bridge do Windows quer controlar este Mac"
      : "Bridge on Windows wants to control this Mac",
  pairSays: (): string =>
    now() === "pt"
      ? "Com essa chave, o Windows pode abrir e parar agentes, desligar tudo e mover agentes deste Mac, sempre com o Windows Hello."
      : "With this key, Windows can start and stop agents, pause all and move agents on this Mac, always with Windows Hello.",
  pairCheck: (): string =>
    now() === "pt"
      ? "Confira se o Windows mostra o mesmo código. Se não for igual, recuse."
      : "Check that Windows shows the same code. If it's different, don't approve it.",
  pairClash: (): string =>
    now() === "pt"
      ? "Chegaram dois pedidos de registro ao mesmo tempo. Nenhum foi aceito: peça de novo na Bridge do Windows."
      : "Two requests to register came at the same time. Neither was approved: ask again from Bridge on Windows.",
};

export const settingsWindows = {
  here: (): string => (now() === "pt" ? "Neste Windows" : "On this Windows computer"),
  hereSays: (): string =>
    now() === "pt"
      ? "O que é da própria Bridge neste Windows, e não muda nada no Mac: quando ela abre e o fundo da janela."
      : "What belongs to Bridge on this Windows computer and changes nothing on your Mac: when it opens and the window background.",
  open: (): string => (now() === "pt" ? "Abrir com o Windows" : "Open with Windows"),
  openSays: (): string =>
    now() === "pt"
      ? "A Bridge abre sozinha quando você entra no Windows e fica na bandeja, sem janela. É ela que o Mac procura pra ligar o elo."
      : "Bridge opens by itself when you sign in to Windows and stays in the tray, with no window. Your Mac looks for it to start the link.",
  openOff: (): string =>
    now() === "pt"
      ? "Desligado, o Mac perde o elo quando o Windows reinicia, até você abrir a Bridge. Vale ligar."
      : "When this is off, your Mac loses the link when Windows restarts, until you open Bridge. It's worth turning on.",
  notAnswered: (): string =>
    now() === "pt"
      ? "Você ainda não respondeu. Até lá, a Bridge pergunta a cada aviso."
      : "You haven't answered yet. Until then, Bridge asks at every prompt.",
  reading: (): string => (now() === "pt" ? "Lendo os ajustes…" : "Loading settings…"),
  onMac: (): string =>
    now() === "pt"
      ? "Esse ajuste fica na Bridge do Mac."
      : "This setting is in Bridge on your Mac.",
  changesOnMac: (): string => (now() === "pt" ? "Muda no Mac" : "Change it on your Mac"),
  agentsSays: (): string =>
    now() === "pt"
      ? "O que a Bridge faz quando abre um agente do Claude Code."
      : "What Bridge does when it starts a Claude Code agent.",
  moves: (): string => (now() === "pt" ? "Ponte ao vivo" : "Live moves"),
  movesSays: (): string =>
    now() === "pt"
      ? "Liga de verdade a travessia dos agentes entre o Mac e o Windows, pelos botões da Ponte nas duas Bridges."
      : "Makes moving agents between your Mac and Windows work for real, from the buttons in Computers on both.",
  movesOn: (): string =>
    now() === "pt"
      ? "Ligada no Mac: os agentes atravessam pela Ponte."
      : "On, on your Mac: agents can move between computers.",
  movesOff: (): string =>
    now() === "pt"
      ? "Desligada no Mac: nenhum agente atravessa pela Ponte."
      : "Off, on your Mac: no agent moves between computers.",
  list: (): string => (now() === "pt" ? "Lista" : "List"),
  noStayHere: (): string =>
    now() === "pt" ? "Nenhuma pasta marcada no Mac." : "No folders marked on your Mac.",
  stayHereUnread: (): string =>
    now() === "pt"
      ? "O Mac não conseguiu ler essa lista. Enquanto isso, nenhum agente muda de computador."
      : "Your Mac couldn't read this list. Until it can, no agent moves between computers.",
  macStandard: (): string =>
    now() === "pt" ? "Pasta padrão dos agentes no Mac" : "Default folder for agents on your Mac",
  macProjects: (): string => (now() === "pt" ? "Pastas no Mac" : "Folders on your Mac"),
  macProjectsSay: (): string =>
    now() === "pt"
      ? "Onde fica, no Mac, o repo de cada projeto do Windows. Sem pasta lá, o agente não vem."
      : "Where the repo of each Windows project is on your Mac. Without a folder there, the agent can't move.",
  noMacProjects: (): string =>
    now() === "pt"
      ? "Nenhum projeto com pasta escolhida no Mac."
      : "No project has a folder chosen on your Mac.",
  macOpens: (): string =>
    now() === "pt"
      ? "Quem abre a conexão é o Mac: o elo liga nos Ajustes da Bridge de lá."
      : "Your Mac opens the connection: turn on the link in Bridge's Settings there.",
  noLog: (): string =>
    now() === "pt"
      ? "A Bridge não achou onde gravar o log neste computador."
      : "Bridge couldn't find where to save the log on this computer.",
  noticesOff: (): string =>
    now() === "pt"
      ? "As notificações da Bridge estão desligadas no Windows"
      : "Bridge notifications are turned off in Windows",
  noticesSay: (): string =>
    now() === "pt"
      ? "Quando um computador espera a sua autorização, só o ícone da bandeja e a janela dizem. O pedido acaba em poucos minutos."
      : "When a computer is waiting for your approval, only the tray icon and the window show it. The request ends in a few minutes.",
  noticesOpen: (): string => (now() === "pt" ? "Abrir as Configurações" : "Open Windows Settings"),
  noticesFailed: (): string =>
    now() === "pt"
      ? "Não deu pra abrir as Configurações do Windows."
      : "Windows Settings couldn't be opened.",
  openNotSet: ({ why }: { why: string }): string =>
    now() === "pt"
      ? `Não deu pra registrar a Bridge pra abrir com o Windows: ${why}`
      : `Bridge couldn't be set to open with Windows: ${why}`,
  openNotUnset: ({ why }: { why: string }): string =>
    now() === "pt"
      ? `Não deu pra tirar a Bridge do abrir com o Windows: ${why}`
      : `Bridge couldn't be stopped from opening with Windows: ${why}`,
  openNoReason: (): string => (now() === "pt" ? "sem mensagem de erro" : "no error message"),
  openOnlyWindows: (): string =>
    now() === "pt"
      ? "Abrir com o sistema só existe na Bridge do Windows."
      : "Opening with the system only exists in Bridge for Windows.",
  openNoProgram: (): string =>
    now() === "pt"
      ? "Não achei o caminho do programa da Bridge."
      : "Bridge couldn't find where its own program is.",
  openQuotes: (): string =>
    now() === "pt"
      ? "O caminho do programa da Bridge tem aspas: não dá pra registrar."
      : "The path to Bridge's program has quotation marks, so it can't be set to open with Windows.",
  noticesNotOpened: ({ why }: { why: string }): string =>
    now() === "pt"
      ? `Não deu pra abrir as Configurações do Windows: ${why}`
      : `Windows Settings couldn't be opened: ${why}`,
  noticesOnlyWindows: (): string =>
    now() === "pt" ? "Isto é das Configurações do Windows." : "This is in Windows Settings.",
  logNotMade: (): string =>
    now() === "pt"
      ? "Não deu para criar a pasta do log. Veja se há espaço no disco e tente de novo."
      : "Bridge couldn't create the log folder. Make sure the disk has free space and try again.",
  logNotOpened: (): string =>
    now() === "pt"
      ? "Não deu para abrir a pasta do log. Abra-a pelo Explorador de Arquivos: o caminho está aqui em cima."
      : "Bridge couldn't open the log folder. Open it in File Explorer: the path is shown above.",
};

export const settingsFolders = {
  standard: (): string =>
    now() === "pt" ? "Pasta padrão dos agentes" : "Default folder for agents",
  standardShort: (): string => (now() === "pt" ? "Pasta padrão" : "Default folder"),
  standardMac: (): string =>
    now() === "pt"
      ? "Onde um agente abre neste Mac quando ninguém escolhe outra pasta. A Bridge cria a pasta na primeira vez."
      : "Where an agent starts on this Mac when nobody chooses another folder. Bridge creates the folder the first time.",
  standardHere: (): string =>
    now() === "pt"
      ? "Onde um agente abre neste computador quando ninguém escolhe outra pasta. A Bridge cria a pasta na primeira vez."
      : "Where an agent starts on this computer when nobody chooses another folder. Bridge creates the folder the first time.",
  trust: (): string =>
    now() === "pt"
      ? "Confiar libera, daqui em diante, as permissões e os comandos que a própria pasta traz (.claude e .mcp.json). Só confie em pasta sua."
      : "Trusting it allows, from now on, the permissions and commands the folder itself brings (.claude and .mcp.json). Only trust a folder of yours.",
  asksLater: (): string =>
    now() === "pt"
      ? "A pasta mudou. A confiança vai ser pedida quando o primeiro agente abrir nela."
      : "The folder changed. You'll be asked to trust it when the first agent starts in it.",
  asksIfNeeded: (): string =>
    now() === "pt"
      ? "A pasta mudou. Se faltar a confiança, ela é pedida quando o primeiro agente abrir nela."
      : "The folder changed. If it isn't trusted yet, you'll be asked when the first agent starts in it.",
  unknown: (): string => (now() === "pt" ? "não sei qual é" : "unknown"),
  backTo: ({ folder }: { folder: string }): string =>
    now() === "pt" ? `Voltar pra ${folder}` : `Back to ${folder}`,
  change: (): string => (now() === "pt" ? "Trocar…" : "Change…"),
  useAsk: ({ folder }: { folder: string }): string =>
    now() === "pt" ? `Usar ${folder} como pasta padrão?` : `Use ${folder} as the default folder?`,
  trustAndUse: (): string => (now() === "pt" ? "Confiar e usar" : "Trust and use"),
  using: (): string => (now() === "pt" ? "Trocando…" : "Changing…"),
  pick: (): string => (now() === "pt" ? "Usar" : "Use"),
  whereStart: (): string =>
    now() === "pt"
      ? "Onde os agentes abrem quando ninguém escolhe outra pasta?"
      : "Where should agents start when nobody chooses another folder?",
  notSaved: ({ why }: { why: string }): string =>
    now() === "pt" ? `Não consegui gravar: ${why}` : `Bridge couldn't save it: ${why}`,
  reading: (): string => (now() === "pt" ? "Lendo a pasta padrão…" : "Loading the default folder…"),
  strange: (): string =>
    now() === "pt"
      ? "O núcleo mandou a pasta padrão numa forma que a tela não conhece."
      : "Bridge's core sent the default folder in a format this screen doesn't know.",
  newPath: (): string =>
    now() === "pt" ? "Caminho da nova pasta padrão" : "Path of the new default folder",
  projects: (): string => (now() === "pt" ? "Pastas dos projetos" : "Project folders"),
  projectsMac: (): string =>
    now() === "pt"
      ? "Onde fica, neste Mac, cada projeto dos outros computadores. Sem pasta aqui, o agente desse projeto não vem."
      : "Where each project from your other computers is on this Mac. Without a folder here, that project's agents can't move here.",
  projectsWindows: (): string =>
    now() === "pt"
      ? "Onde fica, neste Windows, cada projeto dos outros computadores. Sem pasta aqui, o agente desse projeto não vem."
      : "Where each project from your other computers is on this Windows computer. Without a folder here, that project's agents can't move here.",
  noProjectsMac: (): string =>
    now() === "pt"
      ? "Nenhuma pasta ainda. Os projetos do Windows de casa aparecem aqui sozinhos, quando há agentes rodando lá."
      : "No folders yet. Projects from the Windows computer linked over SSH show up here by themselves when agents are running there.",
  noProjects: (): string => (now() === "pt" ? "Nenhuma pasta ainda." : "No folders yet."),
  readingProjects: (): string =>
    now() === "pt" ? "Lendo as pastas dos projetos…" : "Loading project folders…",
  strangeProjects: (): string =>
    now() === "pt"
      ? "O núcleo mandou as pastas dos projetos numa forma que a tela não conhece."
      : "Bridge's core sent the project folders in a format this screen doesn't know.",
  add: (): string => (now() === "pt" ? "Adicionar pasta…" : "Add folder…"),
  choose: (): string => (now() === "pt" ? "Escolher…" : "Choose…"),
  useThis: (): string => (now() === "pt" ? "Usar esta" : "Use this one"),
  forget: (): string => (now() === "pt" ? "Esquecer" : "Forget"),
  forgetAsk: ({ project }: { project: string }): string =>
    now() === "pt" ? `Esquecer ${project}?` : `Forget ${project}?`,
  stays: (): string =>
    now() === "pt"
      ? "A pasta e os arquivos continuam no computador."
      : "The folder and its files stay on the computer.",
  keep: (): string => (now() === "pt" ? "Guardar" : "Save"),
  keeping: (): string => (now() === "pt" ? "Guardando…" : "Saving…"),
  path: (): string => (now() === "pt" ? "Caminho da pasta" : "Folder path"),
  projectName: (): string => (now() === "pt" ? "Nome do projeto" : "Project name"),
  sameName: (): string =>
    now() === "pt"
      ? "Use o mesmo nome que o projeto tem no outro computador."
      : "Use the same name the project has on the other computer.",
  whichFolder: (): string =>
    now() === "pt"
      ? "Qual é a pasta do projeto neste Mac?"
      : "Which folder is the project in on this Mac?",
  whereIs: ({ project }: { project: string }): string =>
    now() === "pt"
      ? `Onde fica o projeto ${project} neste Mac?`
      : `Where is the project ${project} on this Mac?`,
  noFolder: (): string => (now() === "pt" ? "sem pasta" : "no folder"),
  onMac: ({ project, folder }: { project: string; folder: string }): string =>
    now() === "pt" ? `${project} no Mac: ${folder}` : `${project} on your Mac: ${folder}`,
  stayHere: (): string => (now() === "pt" ? "Nunca sai daqui" : "Never leaves this computer"),
  stayHereSays: (): string =>
    now() === "pt"
      ? "Os agentes dessas pastas, e das pastas dentro delas, não vão pra outro computador: nem os arquivos nem a conversa."
      : "Agents in these folders, and in the folders inside them, don't move to another computer: neither the files nor the conversation.",
  stayHereNone: (): string =>
    now() === "pt"
      ? "Nenhuma pasta marcada. Os agentes de qualquer pasta podem ir pro Windows."
      : "No folders marked. Agents in any folder can move to Windows.",
  marked: ({ day }: { day: string }): string =>
    now() === "pt" ? `marcado ${day}` : `marked ${day}`,
  unmark: (): string => (now() === "pt" ? "Tirar a marca" : "Unmark"),
  unmarkOf: ({ folder }: { folder: string }): string =>
    now() === "pt" ? `Tirar a marca de ${folder}` : `Unmark ${folder}`,
  unmarkAsk: ({ folder }: { folder: string }): string =>
    now() === "pt" ? `Tirar a marca de ${folder}?` : `Unmark ${folder}?`,
  unmarkSays: (): string =>
    now() === "pt"
      ? "Os agentes dessa pasta vão poder mudar de computador, levando os arquivos e a conversa."
      : "Agents in this folder will be able to move to another computer, taking the files and the conversation with them.",
  mark: (): string => (now() === "pt" ? "Marcar" : "Mark"),
  markFolder: (): string => (now() === "pt" ? "Marcar pasta…" : "Mark folder…"),
  markWhich: (): string =>
    now() === "pt"
      ? "Escolha as pastas cujos agentes nunca saem deste Mac"
      : "Choose the folders whose agents never leave this Mac",
  alreadyMarked: ({ count }: { count: number }): string =>
    count === 1
      ? now() === "pt"
        ? `Uma pasta já estava dentro de uma marca.`
        : `One folder was already inside a marked one.`
      : now() === "pt"
        ? `${count} pastas já estavam dentro de uma marca.`
        : `${count} folders were already inside a marked one.`,
  listNotSaved: ({ why }: { why: string }): string =>
    now() === "pt"
      ? `Não consegui gravar a lista: ${why}`
      : `Bridge couldn't save the list: ${why}`,
  listUnread: ({ why }: { why: string }): string =>
    now() === "pt"
      ? `Não consegui ler a lista de projetos que nunca saem daqui (${why}). Por segurança, nenhum agente muda de computador até isso ser resolvido.`
      : `Bridge couldn't read the list of projects that never leave this computer (${why}). To be safe, no agent moves between computers until this is fixed.`,
  neverLeaves: ({
    agent,
    folder,
    there,
  }: {
    agent: string;
    folder: string;
    there: string;
  }): string =>
    now() === "pt"
      ? `O ${agent} trabalha em ${folder}, marcado como "nunca sai daqui": nem os arquivos nem a conversa dele vão pro ${there}. Ele fica neste Mac.`
      : `${agent} works in ${folder}, marked “Never leaves this computer”: neither its files nor its conversation go to ${there}. It stays on this Mac.`,
};

export const settingsFolderNot = {
  wholeHome: (): string =>
    now() === "pt"
      ? "Essa pasta alcança a tua pasta pessoal inteira. Escolha uma pasta de dentro dela."
      : "This folder covers your whole home folder. Choose a folder inside it.",
  wholeDisk: (): string =>
    now() === "pt"
      ? "Essa pasta é o disco inteiro. Escolha uma pasta de dentro dele."
      : "This folder is the whole disk. Choose a folder inside it.",
  notThere: (): string =>
    now() === "pt"
      ? "Essa pasta não existe neste computador."
      : "This folder doesn't exist on this computer.",
  unread: (): string =>
    now() === "pt"
      ? "Não consegui ler qual é a pasta padrão deste computador. Escolha de novo nos Ajustes."
      : "Bridge couldn't read which folder is the default on this computer. Choose it again in Settings.",
  gone: ({ folder }: { folder: string }): string =>
    now() === "pt"
      ? `A pasta padrão, ${folder}, não existe mais. Troque nos Ajustes.`
      : `The default folder, ${folder}, no longer exists. Change it in Settings.`,
  notMade: ({ folder }: { folder: string }): string =>
    now() === "pt"
      ? `Não consegui criar a pasta padrão, ${folder}.`
      : `Bridge couldn't create the default folder, ${folder}.`,
  unreadOn: ({ place }: { place: string }): string =>
    now() === "pt"
      ? `Não consegui ler qual é a pasta padrão do ${place}. Escolha de novo nos Ajustes de lá.`
      : `Bridge couldn't read the default folder on ${place}. Choose it again in Settings there.`,
  goneOn: ({ place, folder }: { place: string; folder: string }): string =>
    now() === "pt"
      ? `A pasta padrão do ${place}, ${folder}, não existe mais. Troque nos Ajustes de lá.`
      : `The default folder on ${place}, ${folder}, no longer exists. Change it in Settings there.`,
  goneSomewhereOn: ({ place }: { place: string }): string =>
    now() === "pt"
      ? `A pasta padrão do ${place} não existe mais. Troque nos Ajustes de lá.`
      : `The default folder on ${place} no longer exists. Change it in Settings there.`,
  notMadeOn: ({ place, folder }: { place: string; folder: string }): string =>
    now() === "pt"
      ? `Não consegui criar a pasta padrão do ${place}, ${folder}.`
      : `Bridge couldn't create the default folder on ${place}, ${folder}.`,
  notMadeSomewhereOn: ({ place }: { place: string }): string =>
    now() === "pt"
      ? `Não consegui criar a pasta padrão do ${place}.`
      : `Bridge couldn't create the default folder on ${place}.`,
  nameTaken: (): string =>
    now() === "pt"
      ? "Já existe um projeto com esse nome. Dê outro nome a este."
      : "There is already a project with that name. Give this one another name.",
  nameBad: (): string =>
    now() === "pt"
      ? "Escreva um nome curto para o projeto, numa linha só."
      : "Type a short name for the project, on a single line.",
  projectsUnread: (): string =>
    now() === "pt"
      ? "Não consegui ler a lista das pastas dos projetos, e por isso não mexi nela."
      : "Bridge couldn't read the list of project folders, so it didn't change it.",
  projectGone: (): string =>
    now() === "pt"
      ? "Esse projeto já não está na lista."
      : "This project is no longer in the list.",
};

export const settingsLook = {
  title: (): string => (now() === "pt" ? "Aparência" : "Appearance"),
  onMac: (): string =>
    now() === "pt"
      ? "Como a Bridge fica neste Mac. Cada computador guarda a sua escolha."
      : "How Bridge looks on this Mac. Each computer keeps its own choice.",
  onWindows: (): string =>
    now() === "pt"
      ? "Como a Bridge fica neste Windows."
      : "How Bridge looks on this Windows computer.",
  keeps: (): string =>
    now() === "pt"
      ? "Cada computador guarda a sua escolha."
      : "Each computer keeps its own choice.",
  usual: (): string => (now() === "pt" ? "o visual de sempre" : "the usual look"),
  search: (): string => (now() === "pt" ? "Buscar tema" : "Search themes"),
  searchIn: ({ side }: { side: string }): string =>
    now() === "pt" ? `Buscar tema: ${side}` : `Search themes: ${side}`,
  mode: (): string => (now() === "pt" ? "Modo" : "Mode"),
  system: (): string => (now() === "pt" ? "Sistema" : "System"),
  dark: (): string => (now() === "pt" ? "Escuro" : "Dark"),
  light: (): string => (now() === "pt" ? "Claro" : "Light"),
  textSize: (): string => (now() === "pt" ? "Tamanho do texto" : "Text size"),
  small: (): string => (now() === "pt" ? "Pequeno" : "Small"),
  normal: (): string => (now() === "pt" ? "Padrão" : "Default"),
  large: (): string => (now() === "pt" ? "Grande" : "Large"),
  larger: (): string => (now() === "pt" ? "Maior" : "Larger"),
  largest: (): string => (now() === "pt" ? "Máximo" : "Largest"),
  motion: (): string => (now() === "pt" ? "Movimento" : "Motion"),
  full: (): string => (now() === "pt" ? "Completo" : "Full"),
  reduced: (): string => (now() === "pt" ? "Reduzido" : "Reduced"),
  motionMac: (): string =>
    now() === "pt"
      ? "O Reduzir movimento do Mac vale sempre."
      : "Reduce motion on your Mac always applies.",
  motionWindows: (): string =>
    now() === "pt"
      ? "Os Efeitos de animação desligados no Windows valem sempre."
      : "Animation effects turned off in Windows always apply.",
  darkTheme: (): string => (now() === "pt" ? "Tema escuro" : "Dark theme"),
  lightTheme: (): string => (now() === "pt" ? "Tema claro" : "Light theme"),
  noTheme: (): string =>
    now() === "pt" ? "Nenhum tema com esse nome." : "No theme with that name.",
  reading: (): string => (now() === "pt" ? "Lendo a aparência…" : "Loading appearance…"),
  strange: (): string =>
    now() === "pt"
      ? "O núcleo mandou a aparência numa forma que a tela não conhece."
      : "Bridge's core sent the appearance in a format this screen doesn't know.",
  themeNotHere: (): string =>
    now() === "pt" ? "Esse tema não existe deste lado." : "This theme doesn't exist on this side.",
  notASide: ({ word }: { word: string }): string =>
    now() === "pt"
      ? `"${word}" não é um lado: só dark ou light.`
      : `“${word}” isn't a side: only dark or light.`,
  notAMode: ({ word }: { word: string }): string =>
    now() === "pt"
      ? `"${word}" não é um modo: só Sistema, Escuro ou Claro.`
      : `“${word}” isn't a mode: only System, Dark or Light.`,
  notASize: ({ word }: { word: string }): string =>
    now() === "pt"
      ? `"${word}" não é um tamanho: só Pequeno, Padrão, Grande, Maior ou Máximo.`
      : `“${word}” isn't a size: only Small, Default, Large, Larger or Largest.`,
  notAMotion: ({ word }: { word: string }): string =>
    now() === "pt"
      ? `"${word}" não é um movimento: só Completo ou Reduzido.`
      : `“${word}” isn't a motion: only Full or Reduced.`,
  modeNotSet: ({ why }: { why: string }): string =>
    now() === "pt"
      ? `A janela não trocou de modo: ${why}`
      : `The window didn't change mode: ${why}`,
  modeStuck: ({ why, stuck }: { why: string; stuck: string }): string =>
    now() === "pt"
      ? `${why} E a janela não voltou ao modo de antes: ${stuck}`
      : `${why} And the window didn't go back to the earlier mode: ${stuck}`,
  unreadable: ({ why }: { why: string }): string =>
    now() === "pt"
      ? `Não consegui ler os ajustes: ${why}`
      : `Bridge couldn't read the settings: ${why}`,
  unwritable: ({ why }: { why: string }): string =>
    now() === "pt"
      ? `Não consegui gravar os ajustes: ${why}`
      : `Bridge couldn't save the settings: ${why}`,
};

export const settingsGlass = {
  name: (): string => (now() === "pt" ? "Vidro da janela" : "Window glass"),
  reading: (): string => (now() === "pt" ? "Lendo o vidro da janela…" : "Loading window glass…"),
  nextOpening: (): string =>
    now() === "pt" ? "Vale quando a Bridge abrir de novo." : "Applies the next time Bridge opens.",
  none: (): string => (now() === "pt" ? "Nenhum" : "None"),
  mica: (): string =>
    now() === "pt"
      ? "O material das janelas do Windows 11: a cor do papel de parede, bem de leve."
      : "The Windows 11 window material: a light touch of your wallpaper's color.",
  acrylic: (): string =>
    now() === "pt"
      ? "Um vidro fosco: o que está atrás da janela aparece desfocado."
      : "Frosted glass: what is behind the window shows blurred.",
  plain: (): string =>
    now() === "pt"
      ? "O fundo de sempre da Bridge, sem efeito do Windows."
      : "Bridge's usual background, with no Windows effect.",
  strange: (): string =>
    now() === "pt"
      ? "O núcleo mandou o vidro da janela numa forma que a tela não conhece."
      : "Bridge's core sent the window glass in a format this screen doesn't know.",
  effectsOff: (): string =>
    now() === "pt"
      ? "Os efeitos de transparência estão desligados no Windows (Personalização › Cores)."
      : "Transparency effects are turned off in Windows (Personalization › Colors).",
  versionUnknown: (): string =>
    now() === "pt"
      ? "Não deu pra saber a versão deste Windows."
      : "This computer's Windows version couldn't be found.",
  onlyEleven: (): string =>
    now() === "pt" ? "O Mica só existe no Windows 11." : "Mica only exists in Windows 11.",
  tooOld: (): string =>
    now() === "pt"
      ? "Este Windows é antigo demais pro Acrylic."
      : "This version of Windows is too old for Acrylic.",
  notAGlass: ({ word }: { word: string }): string =>
    now() === "pt"
      ? `"${word}" não é um vidro da janela: só Mica, Acrylic ou Nenhum.`
      : `“${word}” isn't a window glass: only Mica, Acrylic or None.`,
};

export const settingsPair = {
  code: ({ code }: { code: string }): string =>
    now() === "pt" ? `Código ${code}` : `Code ${code}`,
  key: ({ name }: { name: string }): string =>
    now() === "pt" ? `chave "${name}"` : `key “${name}”`,
  replaces: ({ name, day, clock }: { name: string; day: string; clock: string }): string =>
    now() === "pt"
      ? `Substitui a chave "${name}" registrada em ${day} às ${clock}.`
      : `Replaces the key “${name}” registered on ${day}, ${clock}.`,
  lasts: (): string => (now() === "pt" ? "Vale por 5 minutos." : "It lasts 5 minutes."),
  refuse: (): string => (now() === "pt" ? "Recusar" : "Don't approve"),
  accept: (): string =>
    now() === "pt" ? "Aceitar no aviso do macOS" : "Approve in the macOS prompt",
};
