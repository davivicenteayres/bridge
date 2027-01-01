extension Words {
    public enum PresetsPage {
        public static var line: String {
            Language.now == .pt
                ? "Um preset diz como o agente nasce. Vale em todos os seus computadores."
                : "A preset sets how an agent starts. It applies on all your computers."
        }
        public static var tabLine: String {
            Language.now == .pt
                ? "Como cada agente liga: modelo, esforço, ferramentas e permissões." : "How each agent starts: model, effort, tools and permissions."
        }
        public static var newOne: String { Language.now == .pt ? "Novo preset" : "New preset" }
        public static var none: String { Language.now == .pt ? "Nenhum preset." : "No presets." }
        public static var reading: String { Language.now == .pt ? "Lendo os presets…" : "Loading presets…" }
        public static var unnamed: String { Language.now == .pt ? "Sem nome" : "Untitled" }
        public static var unsaved: String { Language.now == .pt ? "não salvo" : "not saved" }
        public static func label(name: String) -> String { Language.now == .pt ? "Preset \(name)" : "Preset \(name)" }
        public static var skips: String { Language.now == .pt ? "Age sem pedir confirmação" : "Works without asking for confirmation" }
        public static var skipsToo: String { Language.now == .pt ? "age sem pedir confirmação" : "works without asking for confirmation" }
        public static func effortOf(effort: String) -> String { Language.now == .pt ? "esforço \(effort)" : "\(effort) effort" }
        public static var oneLead: String { Language.now == .pt ? "o lead é um só" : "there is only one lead" }
        public static func turnInto(name: String) -> String {
            Language.now == .pt ? "os agentes viram \(name)-1, \(name)-2, \(name)-3…" : "agents become \(name)-1, \(name)-2, \(name)-3…"
        }
        public static var toolsLead: String { Language.now == .pt ? "Ferramentas do preset" : "Preset tools" }
        public static var butNot: String { Language.now == .pt ? ", fora" : ", except" }
    }
}

extension Words {
    public enum PresetButtons {
        public static var discard: String { Language.now == .pt ? "Descartar" : "Discard" }
        public static var keepEditing: String { Language.now == .pt ? "Continuar editando" : "Keep editing" }
        public static var turnOn: String { Language.now == .pt ? "Ligar" : "Turn on" }
        public static var reset: String { Language.now == .pt ? "Voltar ao ccd" : "Reset to ccd" }
        public static var resetHint: String { Language.now == .pt ? "Põe os valores do ccd de volta" : "Puts the ccd values back" }
        public static var delete: String { Language.now == .pt ? "Apagar" : "Delete" }
        public static var duplicate: String { Language.now == .pt ? "Duplicar" : "Duplicate" }
        public static var saveFirst: String { Language.now == .pt ? "Salve antes de duplicar" : "Save before duplicating" }
        public static var copyHint: String {
            Language.now == .pt ? "Uma cópia, que nasce pedindo confirmação" : "A copy, which starts out asking for confirmation"
        }
        public static var save: String { Language.now == .pt ? "Salvar" : "Save" }
    }
}

extension Words {
    public enum PresetAsks {
        public static func discardIn(name: String) -> String { Language.now == .pt ? "Descartar as alterações em \(name)?" : "Discard the changes to \(name)?" }
        public static var discardYours: String { Language.now == .pt ? "Descartar o que você mudou?" : "Discard your changes?" }
        public static var discardSays: String {
            Language.now == .pt ? "O que você mudou e não salvou se perde." : "Anything you changed and didn't save is lost."
        }
        public static func skip(name: String) -> String {
            Language.now == .pt ? "Deixar o \(name) agir sem pedir confirmação?" : "Let \(name) work without asking for confirmation?"
        }
        public static var skipSays: String {
            Language.now == .pt
                ? "Os agentes deste preset vão rodar comandos, mudar arquivos e usar a rede sem perguntar antes. Ligue só num preset em que você confia."
                : "Agents with this preset will run commands, change files and use the network without asking first. Turn it on only for a preset you trust."
        }
        public static func reset(name: String) -> String { Language.now == .pt ? "Voltar o \(name) aos valores do ccd?" : "Reset \(name) to the ccd values?" }
        public static var resetSays: String {
            Language.now == .pt
                ? "Modelo, esforço, janela, ferramentas, permissões e instruções voltam a ser os do ccd."
                : "Model, effort, window, tools, permissions and instructions go back to the ones from ccd."
        }
        public static func delete(name: String) -> String { Language.now == .pt ? "Apagar o preset \(name)?" : "Delete the preset \(name)?" }
        public static var deleteSays: String {
            Language.now == .pt ? "Os agentes que já estão ligados com ele continuam rodando." : "Agents already running with it keep running."
        }
    }
}

extension Words {
    public enum PresetFields {
        public static var nameAndShortcut: String { Language.now == .pt ? "Nome e atalho" : "Name and shortcut" }
        public static var name: String { Language.now == .pt ? "Nome" : "Name" }
        public static var shortcut: String { Language.now == .pt ? "Atalho" : "Shortcut" }
        public static var program: String { Language.now == .pt ? "Programa" : "Program" }
        public static var othersLater: String { Language.now == .pt ? "os outros entram depois" : "the others come later" }
        public static var model: String { Language.now == .pt ? "Modelo" : "Model" }
        public static var effort: String { Language.now == .pt ? "Esforço" : "Effort" }
        public static var window: String { Language.now == .pt ? "Janela de contexto" : "Context window" }
        public static var tools: String { Language.now == .pt ? "Ferramentas" : "Tools" }
        public static var lean: String { Language.now == .pt ? "Enxuto" : "Lean" }
        public static var leanHint: String { Language.now == .pt ? "menos ferramentas, mais rápido e barato" : "fewer tools, faster and cheaper" }
        public static var full: String { Language.now == .pt ? "Completo" : "Full" }
        public static var fullHint: String { Language.now == .pt ? "tudo que o Claude Code tem" : "everything Claude Code has" }
        public static var otherMcps: String { Language.now == .pt ? "outros MCPs" : "other MCPs" }
        public static var allMcps: String { Language.now == .pt ? "todos os MCPs" : "all MCPs" }
        public static var permissions: String { Language.now == .pt ? "Permissões" : "Permissions" }
        public static var outside: String { Language.now == .pt ? "Arquivos de fora" : "Files outside the folder" }
        public static var outsideHint: String { Language.now == .pt ? "o resto da sua pasta de usuário" : "the rest of your user folder" }
        public static var instructions: String { Language.now == .pt ? "Instruções extras" : "Extra instructions" }
        public static var character: String { Language.now == .pt ? "Personagem" : "Character" }
        public static var characterHint: String {
            Language.now == .pt ? "o desenho que os agentes deste preset levam na tela" : "the drawing agents with this preset show on screen"
        }
        public static var noCharacter: String { Language.now == .pt ? "Nenhum" : "None" }
        public static var keys: String {
            Language.now == .pt
                ? "O preset vai junto quando o agente muda de computador. Chaves e senhas nunca são copiadas: cada computador usa as suas."
                : "The preset goes along when the agent moves to another computer. Keys and passwords are never copied: each computer uses its own."
        }
    }
}

extension Words {
    public enum PresetSkip {
        public static var name: String { Language.now == .pt ? "Agir sem pedir confirmação" : "Work without asking for confirmation" }
        public static var on: String {
            Language.now == .pt
                ? "O agente roda comandos sozinho. Em preset novo, isso nasce desligado."
                : "The agent runs commands on its own. In a new preset, this starts out off."
        }
        public static var off: String {
            Language.now == .pt
                ? "Vale o modo de permissão do Claude Code: no manual, o agente pergunta antes de rodar comandos e mudar arquivos; no automático, o Claude Code decide."
                : "Claude Code's permission mode applies: in manual, the agent asks before running commands and changing files; in automatic, Claude Code decides."
        }
    }
}

extension Words {
    public enum PresetReads {
        public static var name: String { Language.now == .pt ? "Pode consultar arquivos fora da pasta" : "Can read files outside the folder" }
        public static var on: String {
            Language.now == .pt
                ? "Ele abre qualquer arquivo da sua pasta de usuário, chaves também. Procurar ou mudar algo de fora segue o modo de permissão do Claude Code. Pra proteger uma pasta, ponha uma regra pra ela nas permissões do Claude Code: um hook sozinho não vê atalhos. Mudar aqui vale pros agentes abertos daqui em diante."
                : "It can open any file in your user folder, keys included. Searching or changing anything outside follows Claude Code's permission mode. To protect a folder, add a rule for it in Claude Code's permissions: a hook alone doesn't see shortcuts. Changes here apply to agents started from now on."
        }
        public static var off: String {
            Language.now == .pt
                ? "Vale o modo de permissão do Claude Code: no manual, o agente pede antes de ler algo de fora; no automático, já lê sem pedir. A resposta vale enquanto o agente estiver aberto. Para abrir arquivos sem perguntar, ligue a caixinha. Mudar aqui vale pros agentes abertos daqui em diante."
                : "Claude Code's permission mode applies: in manual, the agent asks before reading anything outside; in automatic, it reads without asking. Your answer lasts while the agent is running. To open files without being asked, tick the box. Changes here apply to agents started from now on."
        }
        public static var locked: String {
            Language.now == .pt
                ? "Com \"Agir sem pedir confirmação\" ligado, o agente já lê e muda arquivos de fora sem perguntar."
                : "With \"Work without asking for confirmation\" on, the agent already reads and changes files outside without asking."
        }
    }
}

extension Words {
    public enum PresetElsewhere {
        public static var name: String { Language.now == .pt ? "Pode abrir de outro computador" : "Can be started from another computer" }
        public static var on: String {
            Language.now == .pt
                ? "Os seus outros computadores podem abrir um agente com este preset aqui, na pasta padrão ou numa das Pastas dos projetos, depois de você confirmar lá."
                : "Your other computers can start an agent with this preset here, in the default folder or one of the Project folders, after you confirm there."
        }
        public static var off: String { Language.now == .pt ? "Só abre por aqui." : "Starts only from here." }
        public static var onlyHome: String { Language.now == .pt ? "Hoje, só o Windows de casa." : "Today, only the Windows computer linked over SSH." }
        public static var alsoOthers: String { Language.now == .pt ? "Permitir também os outros computadores" : "Allow the other computers too" }
    }
}

extension Words {
    public enum PresetEfforts {
        public static var low: String { Language.now == .pt ? "baixo" : "low" }
        public static var medium: String { Language.now == .pt ? "médio" : "medium" }
        public static var high: String { Language.now == .pt ? "alto" : "high" }
        public static var xhigh: String { Language.now == .pt ? "extra alto" : "extra high" }
        public static var extra: String { Language.now == .pt ? "extra" : "extra" }
        public static var max: String { Language.now == .pt ? "máximo" : "maximum" }
    }
}

extension Words {
    public enum PresetRoles {
        public static var yours: String { Language.now == .pt ? "Criado por você" : "Created by you" }
        public static var lead: String { Language.now == .pt ? "Coordena a equipe e cuida do quadro" : "Coordinates the team and looks after the board" }
        public static var builder: String { Language.now == .pt ? "Escreve código e roda testes" : "Writes code and runs tests" }
        public static var reviewer: String { Language.now == .pt ? "Revisa o que os outros fizeram" : "Reviews what the others did" }
        public static var bugHunter: String { Language.now == .pt ? "Caça bugs e reproduz falhas" : "Hunts bugs and reproduces failures" }
        public static var explorer: String { Language.now == .pt ? "Pesquisa e testa ideias" : "Researches and tries out ideas" }
        public static var releaser: String { Language.now == .pt ? "Prepara e publica versões" : "Prepares and publishes releases" }
    }
}

extension Words {
    public enum PresetProblems {
        public static var needsName: String { Language.now == .pt ? "O preset precisa de um nome." : "The preset needs a name." }
        public static var badShortcut: String {
            Language.now == .pt
                ? "O atalho só pode ter letras minúsculas e hífen, sem número no fim (o número é da aba: b1, b2)."
                : "The shortcut can only have lowercase letters and hyphens, with no number at the end (the number belongs to the tab: b1, b2)."
        }
        public static var onlyClaude: String { Language.now == .pt ? "Por enquanto o único programa é o claude." : "For now, claude is the only program." }
        public static var windowSize: String { Language.now == .pt ? "A janela vai de 50k a 1M tokens." : "The window goes from 50k to 1M tokens." }
        public static func shortcutTaken(shortcut: String) -> String {
            Language.now == .pt ? "O atalho \"\(shortcut)\" já é de outro preset." : "The shortcut \"\(shortcut)\" already belongs to another preset."
        }
        public static func notFound(id: String) -> String { Language.now == .pt ? "Não achei o preset \(id)." : "Bridge couldn't find the preset \(id)." }
        public static func builtIn(name: String) -> String {
            Language.now == .pt
                ? "O \(name) vem do ccd e não pode ser apagado; dá pra voltar aos valores dele."
                : "\(name) comes from ccd and can't be deleted; you can reset it to its values."
        }
        public static func unreadable(why: String) -> String {
            Language.now == .pt ? "Não consegui ler os presets: \(why)" : "Bridge couldn't read the presets: \(why)"
        }
        public static func unwritable(why: String) -> String {
            Language.now == .pt ? "Não consegui gravar os presets: \(why)" : "Bridge couldn't save the presets: \(why)"
        }
        public static func unknownModel(model: String) -> String { Language.now == .pt ? "modelo desconhecido: \(model)" : "unknown model: \(model)" }
        public static func modelNotListed(model: String) -> String {
            Language.now == .pt
                ? "O modelo \(model) não está na lista do Claude Code deste computador. Escolha outro modelo no preset."
                : "The model \(model) isn't on this computer's Claude Code list. Choose another model in the preset."
        }
    }
}

extension Words {
    public enum PresetHints {
        public static var program: String { Language.now == .pt ? "quem roda o agente" : "what runs the agent" }
        public static var effort: String { Language.now == .pt ? "o quanto ele pensa" : "how much it thinks" }
        public static var window: String { Language.now == .pt ? "quando resumir a conversa" : "when to summarize the conversation" }
        public static var instructions: String { Language.now == .pt ? "o que ele ouve ao nascer" : "what it is told when it starts" }
        public static var optional: String { Language.now == .pt ? "opcional" : "optional" }
        public static var allTools: String { Language.now == .pt ? "todas as ferramentas" : "all tools" }
    }
}

extension Words {
    public enum PresetBits {
        public static var shortcutHint: String { Language.now == .pt ? "atalho" : "shortcut" }
        public static var noShortcut: String { Language.now == .pt ? "sem atalho" : "no shortcut" }
        public static var others: String { Language.now == .pt ? "os seus outros computadores" : "your other computers" }
        public static var fromOutside: String { Language.now == .pt ? "De fora" : "Remote start" }
        public static var fromOutsideTag: String { Language.now == .pt ? "de fora" : "remote" }
        public static var million: String { Language.now == .pt ? "1 milhão" : "1 million" }
        public static func thousands(tokens: String) -> String { Language.now == .pt ? "\(tokens) mil" : "\(tokens)k" }
        public static func copied(name: String) -> String { Language.now == .pt ? "\(name) (cópia)" : "\(name) (copy)" }
    }
}
