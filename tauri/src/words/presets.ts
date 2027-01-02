import { now } from "./language.ts";

export const presetsPage = {
  line: (): string =>
    now() === "pt"
      ? "Um preset diz como o agente nasce. Vale em todos os seus computadores."
      : "A preset sets how an agent starts. It applies on all your computers.",
  tabLine: (): string =>
    now() === "pt"
      ? "Como cada agente liga: modelo, esforço, ferramentas e permissões."
      : "How each agent starts: model, effort, tools and permissions.",
  newOne: (): string => (now() === "pt" ? "Novo preset" : "New preset"),
  none: (): string => (now() === "pt" ? "Nenhum preset." : "No presets."),
  reading: (): string => (now() === "pt" ? "Lendo os presets…" : "Loading presets…"),
  unnamed: (): string => (now() === "pt" ? "Sem nome" : "Untitled"),
  unsaved: (): string => (now() === "pt" ? "não salvo" : "not saved"),
  label: ({ name }: { name: string }): string =>
    now() === "pt" ? `Preset ${name}` : `Preset ${name}`,
  skips: (): string =>
    now() === "pt" ? "Age sem pedir confirmação" : "Works without asking for confirmation",
  skipsToo: (): string =>
    now() === "pt" ? "age sem pedir confirmação" : "works without asking for confirmation",
  effortOf: ({ effort }: { effort: string }): string =>
    now() === "pt" ? `esforço ${effort}` : `${effort} effort`,
  oneLead: (): string => (now() === "pt" ? "o lead é um só" : "there is only one lead"),
  turnInto: ({ name }: { name: string }): string =>
    now() === "pt"
      ? `os agentes viram ${name}-1, ${name}-2, ${name}-3…`
      : `agents become ${name}-1, ${name}-2, ${name}-3…`,
  toolsLead: (): string => (now() === "pt" ? "Ferramentas do preset" : "Preset tools"),
  butNot: (): string => (now() === "pt" ? ", fora" : ", except"),
};

export const presetButtons = {
  discard: (): string => (now() === "pt" ? "Descartar" : "Discard"),
  keepEditing: (): string => (now() === "pt" ? "Continuar editando" : "Keep editing"),
  turnOn: (): string => (now() === "pt" ? "Ligar" : "Turn on"),
  reset: (): string => (now() === "pt" ? "Voltar ao ccd" : "Reset to ccd"),
  resetHint: (): string =>
    now() === "pt" ? "Põe os valores do ccd de volta" : "Puts the ccd values back",
  delete: (): string => (now() === "pt" ? "Apagar" : "Delete"),
  duplicate: (): string => (now() === "pt" ? "Duplicar" : "Duplicate"),
  saveFirst: (): string => (now() === "pt" ? "Salve antes de duplicar" : "Save before duplicating"),
  copyHint: (): string =>
    now() === "pt"
      ? "Uma cópia, que nasce pedindo confirmação"
      : "A copy, which starts out asking for confirmation",
  save: (): string => (now() === "pt" ? "Salvar" : "Save"),
};

export const presetAsks = {
  discardIn: ({ name }: { name: string }): string =>
    now() === "pt" ? `Descartar as alterações em ${name}?` : `Discard the changes to ${name}?`,
  discardYours: (): string =>
    now() === "pt" ? "Descartar o que você mudou?" : "Discard your changes?",
  discardSays: (): string =>
    now() === "pt"
      ? "O que você mudou e não salvou se perde."
      : "Anything you changed and didn't save is lost.",
  skip: ({ name }: { name: string }): string =>
    now() === "pt"
      ? `Deixar o ${name} agir sem pedir confirmação?`
      : `Let ${name} work without asking for confirmation?`,
  skipSays: (): string =>
    now() === "pt"
      ? "Os agentes deste preset vão rodar comandos, mudar arquivos e usar a rede sem perguntar antes. Ligue só num preset em que você confia."
      : "Agents with this preset will run commands, change files and use the network without asking first. Turn it on only for a preset you trust.",
  reset: ({ name }: { name: string }): string =>
    now() === "pt" ? `Voltar o ${name} aos valores do ccd?` : `Reset ${name} to the ccd values?`,
  resetSays: (): string =>
    now() === "pt"
      ? "Modelo, esforço, janela, ferramentas, permissões e instruções voltam a ser os do ccd."
      : "Model, effort, window, tools, permissions and instructions go back to the ones from ccd.",
  delete: ({ name }: { name: string }): string =>
    now() === "pt" ? `Apagar o preset ${name}?` : `Delete the preset ${name}?`,
  deleteSays: (): string =>
    now() === "pt"
      ? "Os agentes que já estão ligados com ele continuam rodando."
      : "Agents already running with it keep running.",
};

export const presetFields = {
  nameAndShortcut: (): string => (now() === "pt" ? "Nome e atalho" : "Name and shortcut"),
  name: (): string => (now() === "pt" ? "Nome" : "Name"),
  shortcut: (): string => (now() === "pt" ? "Atalho" : "Shortcut"),
  program: (): string => (now() === "pt" ? "Programa" : "Program"),
  othersLater: (): string => (now() === "pt" ? "os outros entram depois" : "the others come later"),
  model: (): string => (now() === "pt" ? "Modelo" : "Model"),
  effort: (): string => (now() === "pt" ? "Esforço" : "Effort"),
  window: (): string => (now() === "pt" ? "Janela de contexto" : "Context window"),
  tools: (): string => (now() === "pt" ? "Ferramentas" : "Tools"),
  lean: (): string => (now() === "pt" ? "Enxuto" : "Lean"),
  leanHint: (): string =>
    now() === "pt" ? "menos ferramentas, mais rápido e barato" : "fewer tools, faster and cheaper",
  full: (): string => (now() === "pt" ? "Completo" : "Full"),
  fullHint: (): string =>
    now() === "pt" ? "tudo que o Claude Code tem" : "everything Claude Code has",
  otherMcps: (): string => (now() === "pt" ? "outros MCPs" : "other MCPs"),
  allMcps: (): string => (now() === "pt" ? "todos os MCPs" : "all MCPs"),
  permissions: (): string => (now() === "pt" ? "Permissões" : "Permissions"),
  outside: (): string => (now() === "pt" ? "Arquivos de fora" : "Files outside the folder"),
  outsideHint: (): string =>
    now() === "pt" ? "o resto da sua pasta de usuário" : "the rest of your user folder",
  instructions: (): string => (now() === "pt" ? "Instruções extras" : "Extra instructions"),
  character: (): string => (now() === "pt" ? "Personagem" : "Character"),
  characterHint: (): string =>
    now() === "pt"
      ? "o desenho que os agentes deste preset levam na tela"
      : "the drawing agents with this preset show on screen",
  noCharacter: (): string => (now() === "pt" ? "Nenhum" : "None"),
  keys: (): string =>
    now() === "pt"
      ? "O preset vai junto quando o agente muda de computador. Chaves e senhas nunca são copiadas: cada computador usa as suas."
      : "The preset goes along when the agent moves to another computer. Keys and passwords are never copied: each computer uses its own.",
};

export const presetSkip = {
  name: (): string =>
    now() === "pt" ? "Agir sem pedir confirmação" : "Work without asking for confirmation",
  on: (): string =>
    now() === "pt"
      ? "O agente roda comandos sozinho. Em preset novo, isso nasce desligado."
      : "The agent runs commands on its own. In a new preset, this starts out off.",
  off: (): string =>
    now() === "pt"
      ? "Vale o modo de permissão do Claude Code: no manual, o agente pergunta antes de rodar comandos e mudar arquivos; no automático, o Claude Code decide."
      : "Claude Code's permission mode applies: in manual, the agent asks before running commands and changing files; in automatic, Claude Code decides.",
};

export const presetReads = {
  name: (): string =>
    now() === "pt" ? "Pode consultar arquivos fora da pasta" : "Can read files outside the folder",
  on: (): string =>
    now() === "pt"
      ? "Ele abre qualquer arquivo da sua pasta de usuário, chaves também. Procurar ou mudar algo de fora segue o modo de permissão do Claude Code. Pra proteger uma pasta, ponha uma regra pra ela nas permissões do Claude Code: um hook sozinho não vê atalhos. Mudar aqui vale pros agentes abertos daqui em diante."
      : "It can open any file in your user folder, keys included. Searching or changing anything outside follows Claude Code's permission mode. To protect a folder, add a rule for it in Claude Code's permissions: a hook alone doesn't see shortcuts. Changes here apply to agents started from now on.",
  off: (): string =>
    now() === "pt"
      ? "Vale o modo de permissão do Claude Code: no manual, o agente pede antes de ler algo de fora; no automático, já lê sem pedir. A resposta vale enquanto o agente estiver aberto. Para abrir arquivos sem perguntar, ligue a caixinha. Mudar aqui vale pros agentes abertos daqui em diante."
      : "Claude Code's permission mode applies: in manual, the agent asks before reading anything outside; in automatic, it reads without asking. Your answer lasts while the agent is running. To open files without being asked, tick the box. Changes here apply to agents started from now on.",
  locked: (): string =>
    now() === "pt"
      ? 'Com "Agir sem pedir confirmação" ligado, o agente já lê e muda arquivos de fora sem perguntar.'
      : 'With "Work without asking for confirmation" on, the agent already reads and changes files outside without asking.',
};

export const presetElsewhere = {
  name: (): string =>
    now() === "pt" ? "Pode abrir de outro computador" : "Can be started from another computer",
  on: (): string =>
    now() === "pt"
      ? "Os seus outros computadores podem abrir um agente com este preset aqui, na pasta padrão ou numa das Pastas dos projetos, depois de você confirmar lá."
      : "Your other computers can start an agent with this preset here, in the default folder or one of the Project folders, after you confirm there.",
  off: (): string => (now() === "pt" ? "Só abre por aqui." : "Starts only from here."),
  onlyHome: (): string =>
    now() === "pt"
      ? "Hoje, só o Windows de casa."
      : "Today, only the Windows computer linked over SSH.",
  alsoOthers: (): string =>
    now() === "pt" ? "Permitir também os outros computadores" : "Allow the other computers too",
};

export const presetEfforts = {
  low: (): string => (now() === "pt" ? "baixo" : "low"),
  medium: (): string => (now() === "pt" ? "médio" : "medium"),
  high: (): string => (now() === "pt" ? "alto" : "high"),
  xhigh: (): string => (now() === "pt" ? "extra alto" : "extra high"),
  extra: (): string => (now() === "pt" ? "extra" : "extra"),
  max: (): string => (now() === "pt" ? "máximo" : "maximum"),
};

export const presetRoles = {
  yours: (): string => (now() === "pt" ? "Criado por você" : "Created by you"),
  lead: (): string =>
    now() === "pt"
      ? "Coordena a equipe e cuida do quadro"
      : "Coordinates the team and looks after the board",
  builder: (): string =>
    now() === "pt" ? "Escreve código e roda testes" : "Writes code and runs tests",
  reviewer: (): string =>
    now() === "pt" ? "Revisa o que os outros fizeram" : "Reviews what the others did",
  bugHunter: (): string =>
    now() === "pt" ? "Caça bugs e reproduz falhas" : "Hunts bugs and reproduces failures",
  explorer: (): string =>
    now() === "pt" ? "Pesquisa e testa ideias" : "Researches and tries out ideas",
  releaser: (): string =>
    now() === "pt" ? "Prepara e publica versões" : "Prepares and publishes releases",
};

export const presetProblems = {
  needsName: (): string =>
    now() === "pt" ? "O preset precisa de um nome." : "The preset needs a name.",
  badShortcut: (): string =>
    now() === "pt"
      ? "O atalho só pode ter letras minúsculas e hífen, sem número no fim (o número é da aba: b1, b2)."
      : "The shortcut can only have lowercase letters and hyphens, with no number at the end (the number belongs to the tab: b1, b2).",
  onlyClaude: (): string =>
    now() === "pt"
      ? "Por enquanto o único programa é o claude."
      : "For now, claude is the only program.",
  windowSize: (): string =>
    now() === "pt" ? "A janela vai de 50k a 1M tokens." : "The window goes from 50k to 1M tokens.",
  shortcutTaken: ({ shortcut }: { shortcut: string }): string =>
    now() === "pt"
      ? `O atalho "${shortcut}" já é de outro preset.`
      : `The shortcut "${shortcut}" already belongs to another preset.`,
  notFound: ({ id }: { id: string }): string =>
    now() === "pt" ? `Não achei o preset ${id}.` : `Bridge couldn't find the preset ${id}.`,
  builtIn: ({ name }: { name: string }): string =>
    now() === "pt"
      ? `O ${name} vem do ccd e não pode ser apagado; dá pra voltar aos valores dele.`
      : `${name} comes from ccd and can't be deleted; you can reset it to its values.`,
  unreadable: ({ why }: { why: string }): string =>
    now() === "pt"
      ? `Não consegui ler os presets: ${why}`
      : `Bridge couldn't read the presets: ${why}`,
  unwritable: ({ why }: { why: string }): string =>
    now() === "pt"
      ? `Não consegui gravar os presets: ${why}`
      : `Bridge couldn't save the presets: ${why}`,
  unknownModel: ({ model }: { model: string }): string =>
    now() === "pt" ? `modelo desconhecido: ${model}` : `unknown model: ${model}`,
  modelNotListed: ({ model }: { model: string }): string =>
    now() === "pt"
      ? `O modelo ${model} não está na lista do Claude Code deste computador. Escolha outro modelo no preset.`
      : `The model ${model} isn't on this computer's Claude Code list. Choose another model in the preset.`,
};

export const presetHints = {
  program: (): string => (now() === "pt" ? "quem roda o agente" : "what runs the agent"),
  effort: (): string => (now() === "pt" ? "o quanto ele pensa" : "how much it thinks"),
  window: (): string =>
    now() === "pt" ? "quando resumir a conversa" : "when to summarize the conversation",
  instructions: (): string =>
    now() === "pt" ? "o que ele ouve ao nascer" : "what it is told when it starts",
  optional: (): string => (now() === "pt" ? "opcional" : "optional"),
  allTools: (): string => (now() === "pt" ? "todas as ferramentas" : "all tools"),
};

export const presetBits = {
  shortcutHint: (): string => (now() === "pt" ? "atalho" : "shortcut"),
  noShortcut: (): string => (now() === "pt" ? "sem atalho" : "no shortcut"),
  others: (): string => (now() === "pt" ? "os seus outros computadores" : "your other computers"),
  fromOutside: (): string => (now() === "pt" ? "De fora" : "Remote start"),
  fromOutsideTag: (): string => (now() === "pt" ? "de fora" : "remote"),
  million: (): string => (now() === "pt" ? "1 milhão" : "1 million"),
  thousands: ({ tokens }: { tokens: string }): string =>
    now() === "pt" ? `${tokens} mil` : `${tokens}k`,
  copied: ({ name }: { name: string }): string =>
    now() === "pt" ? `${name} (cópia)` : `${name} (copy)`,
};
