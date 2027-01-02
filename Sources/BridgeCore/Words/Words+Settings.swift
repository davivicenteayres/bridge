extension Words {
    public enum SettingsPage {
        public static var subtitle: String {
            Language.now == .pt ? "Como a Bridge trabalha, e o que nunca sai deste Mac" : "How Bridge works, and what never leaves this Mac"
        }
        public static var worksOnMac: String { Language.now == .pt ? "Como a Bridge trabalha neste Mac." : "How Bridge works on this Mac." }
        public static var worksOnWindows: String {
            Language.now == .pt ? "Como a Bridge trabalha neste Windows." : "How Bridge works on this Windows computer."
        }
        public static var works: String { Language.now == .pt ? "Como a Bridge trabalha." : "How Bridge works." }
        public static var accept: String { Language.now == .pt ? "Aceitar sozinha os avisos do Claude Code" : "Accept Claude Code's prompts automatically" }
        public static var acceptSays: String {
            Language.now == .pt
                ? "A Bridge responde sim por você quando o Claude Code pergunta se confia numa pasta nova ou mostra o aviso do ⚡."
                : "Bridge answers yes for you when Claude Code asks whether you trust a new folder or shows the ⚡ warning."
        }
        public static var learnMore: String { Language.now == .pt ? "Saiba mais" : "Learn more" }
        public static var live: String { Language.now == .pt ? "Ponte ao vivo (em teste)" : "Live moves (in testing)" }
        public static var liveSays: String {
            Language.now == .pt
                ? "Liga de verdade o \"Trazer pra cá\" e o \"Mandar pro Windows\". \"Só liberar o Windows\" e \"Desligar tudo\" funcionam dos dois jeitos."
                : "Makes “Move here” and “Move to Windows” work for real. “Just pause all on Windows” and “Pause all” work either way."
        }
        public static var liveDemo: String {
            Language.now == .pt
                ? "Na demonstração a Ponte funciona sempre, com um motor falso: nada sai de nenhum computador."
                : "In the demo, moving always works, with a pretend engine: nothing leaves any computer."
        }
        public static var others: String { Language.now == .pt ? "Os seus outros computadores" : "Your other computers" }
        public static var leavesOthers: String {
            Language.now == .pt
                ? "Ao sair da Bridge, este computador deixa de responder aos outros." : "When you quit Bridge, this computer stops answering the others."
        }
        public static var connection: String { Language.now == .pt ? "Conexão com o Windows" : "Connection to Windows" }
        public static var connectionSays: String { Language.now == .pt ? "Como a Bridge chega no Windows." : "How Bridge reaches Windows." }
        public static var connectionMac: String { Language.now == .pt ? "Conexão com o Mac" : "Connection to your Mac" }
        public static var terminal: String { Language.now == .pt ? "No terminal" : "In the terminal" }
        public static var terminalSays: String {
            Language.now == .pt
                ? "Os agentes em segundo plano também aparecem no `claude agents`, e uma conversa parada volta com `claude --resume`."
                : "Background agents also show in `claude agents`, and a stopped conversation comes back with `claude --resume`."
        }
        public static var log: String { Language.now == .pt ? "Log" : "Log" }
        public static var logSays: String {
            Language.now == .pt
                ? "O que a Bridge fez, comando a comando: cada passo da Ponte, os erros e por que ela fechou."
                : "What Bridge did, command by command: every step of a move, the errors and why it closed."
        }
        public static var noText: String { Language.now == .pt ? "erro sem texto" : "error with no text" }
        public static var strange: String {
            Language.now == .pt
                ? "O núcleo mandou ajustes numa forma que a tela não conhece." : "Bridge's core sent settings in a format this screen doesn't know."
        }
    }
}

extension Words {
    public enum SettingsMac {
        public static var atStart: String { Language.now == .pt ? "Ao ligar o Mac" : "When your Mac starts" }
        public static var open: String { Language.now == .pt ? "Abrir a Bridge com o Mac" : "Open Bridge with your Mac" }
        public static var openSays: String {
            Language.now == .pt
                ? "Quando você entra na sua conta do Mac, a Bridge abre sozinha, e os seus outros computadores voltam a ver este. Com a tampa fechada, o Mac dorme e ninguém o alcança."
                : "When you log in to your Mac, Bridge opens by itself and your other computers see this one again. With the lid closed, your Mac sleeps and nothing can reach it."
        }
        public static var openWaits: String {
            Language.now == .pt
                ? "Falta o seu sim: ligue a Bridge em Ajustes do Sistema, Geral, Itens de Início."
                : "Your approval is missing: turn on Bridge in System Settings, General, Login Items."
        }
        public static var openFailed: String {
            Language.now == .pt ? "O macOS não deixou mudar isto agora. Tente de novo." : "macOS didn't allow this change right now. Try again."
        }
        public static var systemSettings: String { Language.now == .pt ? "Abrir os Ajustes do Sistema" : "Open System Settings" }
        public static var link: String { Language.now == .pt ? "Elo com o Windows" : "Link with Windows" }
        public static var linkOn: String {
            Language.now == .pt ? "A Bridge do Windows pode pedir coisas a este Mac" : "Bridge on Windows can ask this Mac for things"
        }
        public static var linkSays: String {
            Language.now == .pt
                ? "A Bridge do Windows vê este Mac e pede coisas pela conexão que o Mac abre. O que muda algo aqui pede o Windows Hello."
                : "Bridge on Windows sees this Mac and asks for things over the connection your Mac opens. Anything that changes something here needs Windows Hello."
        }
        public static var noKeys: String {
            Language.now == .pt
                ? "Nenhuma chave do Windows Hello registrada: a Bridge do Windows só lê. Ela pede o registro, e você aceita aqui."
                : "No Windows Hello key registered: Bridge on Windows can only read. It asks to register, and you approve here."
        }
        public static func keyAdded(ago: String) -> String {
            Language.now == .pt ? "chave do Windows Hello, registrada \(ago)" : "Windows Hello key, registered \(ago)"
        }
        public static var remove: String { Language.now == .pt ? "Tirar" : "Remove" }
        public static func removeKey(name: String) -> String { Language.now == .pt ? "Tirar a chave \(name)" : "Remove the key \(name)" }
        public static func removeAsk(name: String) -> String { Language.now == .pt ? "Tirar a chave \"\(name)\"?" : "Remove the key “\(name)”?" }
        public static var removeSays: String {
            Language.now == .pt
                ? "A Bridge do Windows deixa de mudar coisas neste Mac até registrar uma chave de novo."
                : "Bridge on Windows can't change anything on this Mac until it registers a key again."
        }
        public static var pairTitle: String {
            Language.now == .pt ? "A Bridge do Windows quer controlar este Mac" : "Bridge on Windows wants to control this Mac"
        }
        public static var pairSays: String {
            Language.now == .pt
                ? "Com essa chave, o Windows pode abrir e parar agentes, desligar tudo e mover agentes deste Mac, sempre com o Windows Hello."
                : "With this key, Windows can start and stop agents, pause all and move agents on this Mac, always with Windows Hello."
        }
        public static var pairCheck: String {
            Language.now == .pt
                ? "Confira se o Windows mostra o mesmo código. Se não for igual, recuse."
                : "Check that Windows shows the same code. If it's different, don't approve it."
        }
        public static var pairClash: String {
            Language.now == .pt
                ? "Chegaram dois pedidos de registro ao mesmo tempo. Nenhum foi aceito: peça de novo na Bridge do Windows."
                : "Two requests to register came at the same time. Neither was approved: ask again from Bridge on Windows."
        }
    }
}

extension Words {
    public enum SettingsWindows {
        public static var here: String { Language.now == .pt ? "Neste Windows" : "On this Windows computer" }
        public static var hereSays: String {
            Language.now == .pt
                ? "O que é da própria Bridge neste Windows, e não muda nada no Mac: quando ela abre e o fundo da janela."
                : "What belongs to Bridge on this Windows computer and changes nothing on your Mac: when it opens and the window background."
        }
        public static var open: String { Language.now == .pt ? "Abrir com o Windows" : "Open with Windows" }
        public static var openSays: String {
            Language.now == .pt
                ? "A Bridge abre sozinha quando você entra no Windows e fica na bandeja, sem janela. É ela que o Mac procura pra ligar o elo."
                : "Bridge opens by itself when you sign in to Windows and stays in the tray, with no window. Your Mac looks for it to start the link."
        }
        public static var openOff: String {
            Language.now == .pt
                ? "Desligado, o Mac perde o elo quando o Windows reinicia, até você abrir a Bridge. Vale ligar."
                : "When this is off, your Mac loses the link when Windows restarts, until you open Bridge. It's worth turning on."
        }
        public static var notAnswered: String {
            Language.now == .pt
                ? "Você ainda não respondeu. Até lá, a Bridge pergunta a cada aviso." : "You haven't answered yet. Until then, Bridge asks at every prompt."
        }
        public static var reading: String { Language.now == .pt ? "Lendo os ajustes…" : "Loading settings…" }
        public static var onMac: String { Language.now == .pt ? "Esse ajuste fica na Bridge do Mac." : "This setting is in Bridge on your Mac." }
        public static var changesOnMac: String { Language.now == .pt ? "Muda no Mac" : "Change it on your Mac" }
        public static var agentsSays: String {
            Language.now == .pt ? "O que a Bridge faz quando abre um agente do Claude Code." : "What Bridge does when it starts a Claude Code agent."
        }
        public static var moves: String { Language.now == .pt ? "Ponte ao vivo" : "Live moves" }
        public static var movesSays: String {
            Language.now == .pt
                ? "Liga de verdade a travessia dos agentes entre o Mac e o Windows, pelos botões da Ponte nas duas Bridges."
                : "Makes moving agents between your Mac and Windows work for real, from the buttons in Computers on both."
        }
        public static var movesOn: String {
            Language.now == .pt ? "Ligada no Mac: os agentes atravessam pela Ponte." : "On, on your Mac: agents can move between computers."
        }
        public static var movesOff: String {
            Language.now == .pt ? "Desligada no Mac: nenhum agente atravessa pela Ponte." : "Off, on your Mac: no agent moves between computers."
        }
        public static var list: String { Language.now == .pt ? "Lista" : "List" }
        public static var noStayHere: String { Language.now == .pt ? "Nenhuma pasta marcada no Mac." : "No folders marked on your Mac." }
        public static var stayHereUnread: String {
            Language.now == .pt
                ? "O Mac não conseguiu ler essa lista. Enquanto isso, nenhum agente muda de computador."
                : "Your Mac couldn't read this list. Until it can, no agent moves between computers."
        }
        public static var macStandard: String { Language.now == .pt ? "Pasta padrão dos agentes no Mac" : "Default folder for agents on your Mac" }
        public static var macProjects: String { Language.now == .pt ? "Pastas no Mac" : "Folders on your Mac" }
        public static var macProjectsSay: String {
            Language.now == .pt
                ? "Onde fica, no Mac, o repo de cada projeto do Windows. Sem pasta lá, o agente não vem."
                : "Where the repo of each Windows project is on your Mac. Without a folder there, the agent can't move."
        }
        public static var noMacProjects: String {
            Language.now == .pt ? "Nenhum projeto com pasta escolhida no Mac." : "No project has a folder chosen on your Mac."
        }
        public static var macOpens: String {
            Language.now == .pt
                ? "Quem abre a conexão é o Mac: o elo liga nos Ajustes da Bridge de lá."
                : "Your Mac opens the connection: turn on the link in Bridge's Settings there."
        }
        public static var noLog: String {
            Language.now == .pt ? "A Bridge não achou onde gravar o log neste computador." : "Bridge couldn't find where to save the log on this computer."
        }
        public static var noticesOff: String {
            Language.now == .pt ? "As notificações da Bridge estão desligadas no Windows" : "Bridge notifications are turned off in Windows"
        }
        public static var noticesSay: String {
            Language.now == .pt
                ? "Quando um computador espera a sua autorização, só o ícone da bandeja e a janela dizem. O pedido acaba em poucos minutos."
                : "When a computer is waiting for your approval, only the tray icon and the window show it. The request ends in a few minutes."
        }
        public static var noticesOpen: String { Language.now == .pt ? "Abrir as Configurações" : "Open Windows Settings" }
        public static var noticesFailed: String {
            Language.now == .pt ? "Não deu pra abrir as Configurações do Windows." : "Windows Settings couldn't be opened."
        }
        public static func openNotSet(why: String) -> String {
            Language.now == .pt ? "Não deu pra registrar a Bridge pra abrir com o Windows: \(why)" : "Bridge couldn't be set to open with Windows: \(why)"
        }
        public static func openNotUnset(why: String) -> String {
            Language.now == .pt ? "Não deu pra tirar a Bridge do abrir com o Windows: \(why)" : "Bridge couldn't be stopped from opening with Windows: \(why)"
        }
        public static var openNoReason: String { Language.now == .pt ? "sem mensagem de erro" : "no error message" }
        public static var openOnlyWindows: String {
            Language.now == .pt ? "Abrir com o sistema só existe na Bridge do Windows." : "Opening with the system only exists in Bridge for Windows."
        }
        public static var openNoProgram: String {
            Language.now == .pt ? "Não achei o caminho do programa da Bridge." : "Bridge couldn't find where its own program is."
        }
        public static var openQuotes: String {
            Language.now == .pt
                ? "O caminho do programa da Bridge tem aspas: não dá pra registrar."
                : "The path to Bridge's program has quotation marks, so it can't be set to open with Windows."
        }
        public static func noticesNotOpened(why: String) -> String {
            Language.now == .pt ? "Não deu pra abrir as Configurações do Windows: \(why)" : "Windows Settings couldn't be opened: \(why)"
        }
        public static var noticesOnlyWindows: String { Language.now == .pt ? "Isto é das Configurações do Windows." : "This is in Windows Settings." }
        public static var logNotMade: String {
            Language.now == .pt
                ? "Não deu para criar a pasta do log. Veja se há espaço no disco e tente de novo."
                : "Bridge couldn't create the log folder. Make sure the disk has free space and try again."
        }
        public static var logNotOpened: String {
            Language.now == .pt
                ? "Não deu para abrir a pasta do log. Abra-a pelo Explorador de Arquivos: o caminho está aqui em cima."
                : "Bridge couldn't open the log folder. Open it in File Explorer: the path is shown above."
        }
    }
}

extension Words {
    public enum SettingsFolders {
        public static var standard: String { Language.now == .pt ? "Pasta padrão dos agentes" : "Default folder for agents" }
        public static var standardShort: String { Language.now == .pt ? "Pasta padrão" : "Default folder" }
        public static var standardMac: String {
            Language.now == .pt
                ? "Onde um agente abre neste Mac quando ninguém escolhe outra pasta. A Bridge cria a pasta na primeira vez."
                : "Where an agent starts on this Mac when nobody chooses another folder. Bridge creates the folder the first time."
        }
        public static var standardHere: String {
            Language.now == .pt
                ? "Onde um agente abre neste computador quando ninguém escolhe outra pasta. A Bridge cria a pasta na primeira vez."
                : "Where an agent starts on this computer when nobody chooses another folder. Bridge creates the folder the first time."
        }
        public static var trust: String {
            Language.now == .pt
                ? "Confiar libera, daqui em diante, as permissões e os comandos que a própria pasta traz (.claude e .mcp.json). Só confie em pasta sua."
                : "Trusting it allows, from now on, the permissions and commands the folder itself brings (.claude and .mcp.json). Only trust a folder of yours."
        }
        public static var asksLater: String {
            Language.now == .pt
                ? "A pasta mudou. A confiança vai ser pedida quando o primeiro agente abrir nela."
                : "The folder changed. You'll be asked to trust it when the first agent starts in it."
        }
        public static var asksIfNeeded: String {
            Language.now == .pt
                ? "A pasta mudou. Se faltar a confiança, ela é pedida quando o primeiro agente abrir nela."
                : "The folder changed. If it isn't trusted yet, you'll be asked when the first agent starts in it."
        }
        public static var unknown: String { Language.now == .pt ? "não sei qual é" : "unknown" }
        public static func backTo(folder: String) -> String { Language.now == .pt ? "Voltar pra \(folder)" : "Back to \(folder)" }
        public static var change: String { Language.now == .pt ? "Trocar…" : "Change…" }
        public static func useAsk(folder: String) -> String {
            Language.now == .pt ? "Usar \(folder) como pasta padrão?" : "Use \(folder) as the default folder?"
        }
        public static var trustAndUse: String { Language.now == .pt ? "Confiar e usar" : "Trust and use" }
        public static var using: String { Language.now == .pt ? "Trocando…" : "Changing…" }
        public static var pick: String { Language.now == .pt ? "Usar" : "Use" }
        public static var whereStart: String {
            Language.now == .pt ? "Onde os agentes abrem quando ninguém escolhe outra pasta?" : "Where should agents start when nobody chooses another folder?"
        }
        public static func notSaved(why: String) -> String { Language.now == .pt ? "Não consegui gravar: \(why)" : "Bridge couldn't save it: \(why)" }
        public static var reading: String { Language.now == .pt ? "Lendo a pasta padrão…" : "Loading the default folder…" }
        public static var strange: String {
            Language.now == .pt
                ? "O núcleo mandou a pasta padrão numa forma que a tela não conhece."
                : "Bridge's core sent the default folder in a format this screen doesn't know."
        }
        public static var newPath: String { Language.now == .pt ? "Caminho da nova pasta padrão" : "Path of the new default folder" }
        public static var projects: String { Language.now == .pt ? "Pastas dos projetos" : "Project folders" }
        public static var projectsMac: String {
            Language.now == .pt
                ? "Onde fica, neste Mac, cada projeto dos outros computadores. Sem pasta aqui, o agente desse projeto não vem."
                : "Where each project from your other computers is on this Mac. Without a folder here, that project's agents can't move here."
        }
        public static var projectsWindows: String {
            Language.now == .pt
                ? "Onde fica, neste Windows, cada projeto dos outros computadores. Sem pasta aqui, o agente desse projeto não vem."
                : "Where each project from your other computers is on this Windows computer. Without a folder here, that project's agents can't move here."
        }
        public static var noProjectsMac: String {
            Language.now == .pt
                ? "Nenhuma pasta ainda. Os projetos do Windows de casa aparecem aqui sozinhos, quando há agentes rodando lá."
                : "No folders yet. Projects from the Windows computer linked over SSH show up here by themselves when agents are running there."
        }
        public static var noProjects: String { Language.now == .pt ? "Nenhuma pasta ainda." : "No folders yet." }
        public static var readingProjects: String { Language.now == .pt ? "Lendo as pastas dos projetos…" : "Loading project folders…" }
        public static var strangeProjects: String {
            Language.now == .pt
                ? "O núcleo mandou as pastas dos projetos numa forma que a tela não conhece."
                : "Bridge's core sent the project folders in a format this screen doesn't know."
        }
        public static var add: String { Language.now == .pt ? "Adicionar pasta…" : "Add folder…" }
        public static var choose: String { Language.now == .pt ? "Escolher…" : "Choose…" }
        public static var useThis: String { Language.now == .pt ? "Usar esta" : "Use this one" }
        public static var forget: String { Language.now == .pt ? "Esquecer" : "Forget" }
        public static func forgetAsk(project: String) -> String { Language.now == .pt ? "Esquecer \(project)?" : "Forget \(project)?" }
        public static var stays: String {
            Language.now == .pt ? "A pasta e os arquivos continuam no computador." : "The folder and its files stay on the computer."
        }
        public static var keep: String { Language.now == .pt ? "Guardar" : "Save" }
        public static var keeping: String { Language.now == .pt ? "Guardando…" : "Saving…" }
        public static var path: String { Language.now == .pt ? "Caminho da pasta" : "Folder path" }
        public static var projectName: String { Language.now == .pt ? "Nome do projeto" : "Project name" }
        public static var sameName: String {
            Language.now == .pt ? "Use o mesmo nome que o projeto tem no outro computador." : "Use the same name the project has on the other computer."
        }
        public static var whichFolder: String { Language.now == .pt ? "Qual é a pasta do projeto neste Mac?" : "Which folder is the project in on this Mac?" }
        public static func whereIs(project: String) -> String {
            Language.now == .pt ? "Onde fica o projeto \(project) neste Mac?" : "Where is the project \(project) on this Mac?"
        }
        public static var noFolder: String { Language.now == .pt ? "sem pasta" : "no folder" }
        public static func onMac(project: String, folder: String) -> String {
            Language.now == .pt ? "\(project) no Mac: \(folder)" : "\(project) on your Mac: \(folder)"
        }
        public static var stayHere: String { Language.now == .pt ? "Nunca sai daqui" : "Never leaves this computer" }
        public static var stayHereSays: String {
            Language.now == .pt
                ? "Os agentes dessas pastas, e das pastas dentro delas, não vão pra outro computador: nem os arquivos nem a conversa."
                : "Agents in these folders, and in the folders inside them, don't move to another computer: neither the files nor the conversation."
        }
        public static var stayHereNone: String {
            Language.now == .pt
                ? "Nenhuma pasta marcada. Os agentes de qualquer pasta podem ir pro Windows." : "No folders marked. Agents in any folder can move to Windows."
        }
        public static func marked(day: String) -> String { Language.now == .pt ? "marcado \(day)" : "marked \(day)" }
        public static var unmark: String { Language.now == .pt ? "Tirar a marca" : "Unmark" }
        public static func unmarkOf(folder: String) -> String { Language.now == .pt ? "Tirar a marca de \(folder)" : "Unmark \(folder)" }
        public static func unmarkAsk(folder: String) -> String { Language.now == .pt ? "Tirar a marca de \(folder)?" : "Unmark \(folder)?" }
        public static var unmarkSays: String {
            Language.now == .pt
                ? "Os agentes dessa pasta vão poder mudar de computador, levando os arquivos e a conversa."
                : "Agents in this folder will be able to move to another computer, taking the files and the conversation with them."
        }
        public static var mark: String { Language.now == .pt ? "Marcar" : "Mark" }
        public static var markFolder: String { Language.now == .pt ? "Marcar pasta…" : "Mark folder…" }
        public static var markWhich: String {
            Language.now == .pt ? "Escolha as pastas cujos agentes nunca saem deste Mac" : "Choose the folders whose agents never leave this Mac"
        }
        public static func alreadyMarked(count: Int) -> String {
            if count == 1 {
                Language.now == .pt ? "Uma pasta já estava dentro de uma marca." : "One folder was already inside a marked one."
            } else {
                Language.now == .pt ? "\(count) pastas já estavam dentro de uma marca." : "\(count) folders were already inside a marked one."
            }
        }
        public static func listNotSaved(why: String) -> String {
            Language.now == .pt ? "Não consegui gravar a lista: \(why)" : "Bridge couldn't save the list: \(why)"
        }
        public static func listUnread(why: String) -> String {
            Language.now == .pt
                ? "Não consegui ler a lista de projetos que nunca saem daqui (\(why)). Por segurança, nenhum agente muda de computador até isso ser resolvido."
                : "Bridge couldn't read the list of projects that never leave this computer (\(why)). To be safe, no agent moves between computers until this is fixed."
        }
        public static func neverLeaves(agent: String, folder: String, there: String) -> String {
            Language.now == .pt
                ? "O \(agent) trabalha em \(folder), marcado como \"nunca sai daqui\": nem os arquivos nem a conversa dele vão pro \(there). Ele fica neste Mac."
                : "\(agent) works in \(folder), marked “Never leaves this computer”: neither its files nor its conversation go to \(there). It stays on this Mac."
        }
    }
}

extension Words {
    public enum SettingsFolderNot {
        public static var wholeHome: String {
            Language.now == .pt
                ? "Essa pasta alcança a tua pasta pessoal inteira. Escolha uma pasta de dentro dela."
                : "This folder covers your whole home folder. Choose a folder inside it."
        }
        public static var wholeDisk: String {
            Language.now == .pt
                ? "Essa pasta é o disco inteiro. Escolha uma pasta de dentro dele." : "This folder is the whole disk. Choose a folder inside it."
        }
        public static var notThere: String { Language.now == .pt ? "Essa pasta não existe neste computador." : "This folder doesn't exist on this computer." }
        public static var unread: String {
            Language.now == .pt
                ? "Não consegui ler qual é a pasta padrão deste computador. Escolha de novo nos Ajustes."
                : "Bridge couldn't read which folder is the default on this computer. Choose it again in Settings."
        }
        public static func gone(folder: String) -> String {
            Language.now == .pt
                ? "A pasta padrão, \(folder), não existe mais. Troque nos Ajustes." : "The default folder, \(folder), no longer exists. Change it in Settings."
        }
        public static func notMade(folder: String) -> String {
            Language.now == .pt ? "Não consegui criar a pasta padrão, \(folder)." : "Bridge couldn't create the default folder, \(folder)."
        }
        public static func unreadOn(place: String) -> String {
            Language.now == .pt
                ? "Não consegui ler qual é a pasta padrão do \(place). Escolha de novo nos Ajustes de lá."
                : "Bridge couldn't read the default folder on \(place). Choose it again in Settings there."
        }
        public static func goneOn(place: String, folder: String) -> String {
            Language.now == .pt
                ? "A pasta padrão do \(place), \(folder), não existe mais. Troque nos Ajustes de lá."
                : "The default folder on \(place), \(folder), no longer exists. Change it in Settings there."
        }
        public static func goneSomewhereOn(place: String) -> String {
            Language.now == .pt
                ? "A pasta padrão do \(place) não existe mais. Troque nos Ajustes de lá."
                : "The default folder on \(place) no longer exists. Change it in Settings there."
        }
        public static func notMadeOn(place: String, folder: String) -> String {
            Language.now == .pt
                ? "Não consegui criar a pasta padrão do \(place), \(folder)." : "Bridge couldn't create the default folder on \(place), \(folder)."
        }
        public static func notMadeSomewhereOn(place: String) -> String {
            Language.now == .pt ? "Não consegui criar a pasta padrão do \(place)." : "Bridge couldn't create the default folder on \(place)."
        }
        public static var nameTaken: String {
            Language.now == .pt
                ? "Já existe um projeto com esse nome. Dê outro nome a este." : "There is already a project with that name. Give this one another name."
        }
        public static var nameBad: String {
            Language.now == .pt ? "Escreva um nome curto para o projeto, numa linha só." : "Type a short name for the project, on a single line."
        }
        public static var projectsUnread: String {
            Language.now == .pt
                ? "Não consegui ler a lista das pastas dos projetos, e por isso não mexi nela."
                : "Bridge couldn't read the list of project folders, so it didn't change it."
        }
        public static var projectGone: String { Language.now == .pt ? "Esse projeto já não está na lista." : "This project is no longer in the list." }
    }
}

extension Words {
    public enum SettingsLook {
        public static var title: String { Language.now == .pt ? "Aparência" : "Appearance" }
        public static var onMac: String {
            Language.now == .pt
                ? "Como a Bridge fica neste Mac. Cada computador guarda a sua escolha." : "How Bridge looks on this Mac. Each computer keeps its own choice."
        }
        public static var onWindows: String { Language.now == .pt ? "Como a Bridge fica neste Windows." : "How Bridge looks on this Windows computer." }
        public static var keeps: String { Language.now == .pt ? "Cada computador guarda a sua escolha." : "Each computer keeps its own choice." }
        public static var usual: String { Language.now == .pt ? "o visual de sempre" : "the usual look" }
        public static var search: String { Language.now == .pt ? "Buscar tema" : "Search themes" }
        public static func searchIn(side: String) -> String { Language.now == .pt ? "Buscar tema: \(side)" : "Search themes: \(side)" }
        public static var mode: String { Language.now == .pt ? "Modo" : "Mode" }
        public static var system: String { Language.now == .pt ? "Sistema" : "System" }
        public static var dark: String { Language.now == .pt ? "Escuro" : "Dark" }
        public static var light: String { Language.now == .pt ? "Claro" : "Light" }
        public static var textSize: String { Language.now == .pt ? "Tamanho do texto" : "Text size" }
        public static var small: String { Language.now == .pt ? "Pequeno" : "Small" }
        public static var normal: String { Language.now == .pt ? "Padrão" : "Default" }
        public static var large: String { Language.now == .pt ? "Grande" : "Large" }
        public static var larger: String { Language.now == .pt ? "Maior" : "Larger" }
        public static var largest: String { Language.now == .pt ? "Máximo" : "Largest" }
        public static var motion: String { Language.now == .pt ? "Movimento" : "Motion" }
        public static var full: String { Language.now == .pt ? "Completo" : "Full" }
        public static var reduced: String { Language.now == .pt ? "Reduzido" : "Reduced" }
        public static var motionMac: String { Language.now == .pt ? "O Reduzir movimento do Mac vale sempre." : "Reduce motion on your Mac always applies." }
        public static var motionWindows: String {
            Language.now == .pt ? "Os Efeitos de animação desligados no Windows valem sempre." : "Animation effects turned off in Windows always apply."
        }
        public static var darkTheme: String { Language.now == .pt ? "Tema escuro" : "Dark theme" }
        public static var lightTheme: String { Language.now == .pt ? "Tema claro" : "Light theme" }
        public static var noTheme: String { Language.now == .pt ? "Nenhum tema com esse nome." : "No theme with that name." }
        public static var reading: String { Language.now == .pt ? "Lendo a aparência…" : "Loading appearance…" }
        public static var strange: String {
            Language.now == .pt
                ? "O núcleo mandou a aparência numa forma que a tela não conhece." : "Bridge's core sent the appearance in a format this screen doesn't know."
        }
        public static var themeNotHere: String { Language.now == .pt ? "Esse tema não existe deste lado." : "This theme doesn't exist on this side." }
        public static func notASide(word: String) -> String {
            Language.now == .pt ? "\"\(word)\" não é um lado: só dark ou light." : "“\(word)” isn't a side: only dark or light."
        }
        public static func notAMode(word: String) -> String {
            Language.now == .pt ? "\"\(word)\" não é um modo: só Sistema, Escuro ou Claro." : "“\(word)” isn't a mode: only System, Dark or Light."
        }
        public static func notASize(word: String) -> String {
            Language.now == .pt
                ? "\"\(word)\" não é um tamanho: só Pequeno, Padrão, Grande, Maior ou Máximo."
                : "“\(word)” isn't a size: only Small, Default, Large, Larger or Largest."
        }
        public static func notAMotion(word: String) -> String {
            Language.now == .pt ? "\"\(word)\" não é um movimento: só Completo ou Reduzido." : "“\(word)” isn't a motion: only Full or Reduced."
        }
        public static func modeNotSet(why: String) -> String {
            Language.now == .pt ? "A janela não trocou de modo: \(why)" : "The window didn't change mode: \(why)"
        }
        public static func modeStuck(why: String, stuck: String) -> String {
            Language.now == .pt
                ? "\(why) E a janela não voltou ao modo de antes: \(stuck)" : "\(why) And the window didn't go back to the earlier mode: \(stuck)"
        }
        public static func unreadable(why: String) -> String {
            Language.now == .pt ? "Não consegui ler os ajustes: \(why)" : "Bridge couldn't read the settings: \(why)"
        }
        public static func unwritable(why: String) -> String {
            Language.now == .pt ? "Não consegui gravar os ajustes: \(why)" : "Bridge couldn't save the settings: \(why)"
        }
    }
}

extension Words {
    public enum SettingsGlass {
        public static var name: String { Language.now == .pt ? "Vidro da janela" : "Window glass" }
        public static var reading: String { Language.now == .pt ? "Lendo o vidro da janela…" : "Loading window glass…" }
        public static var nextOpening: String { Language.now == .pt ? "Vale quando a Bridge abrir de novo." : "Applies the next time Bridge opens." }
        public static var none: String { Language.now == .pt ? "Nenhum" : "None" }
        public static var mica: String {
            Language.now == .pt
                ? "O material das janelas do Windows 11: a cor do papel de parede, bem de leve."
                : "The Windows 11 window material: a light touch of your wallpaper's color."
        }
        public static var acrylic: String {
            Language.now == .pt ? "Um vidro fosco: o que está atrás da janela aparece desfocado." : "Frosted glass: what is behind the window shows blurred."
        }
        public static var plain: String {
            Language.now == .pt ? "O fundo de sempre da Bridge, sem efeito do Windows." : "Bridge's usual background, with no Windows effect."
        }
        public static var strange: String {
            Language.now == .pt
                ? "O núcleo mandou o vidro da janela numa forma que a tela não conhece."
                : "Bridge's core sent the window glass in a format this screen doesn't know."
        }
        public static var effectsOff: String {
            Language.now == .pt
                ? "Os efeitos de transparência estão desligados no Windows (Personalização › Cores)."
                : "Transparency effects are turned off in Windows (Personalization › Colors)."
        }
        public static var versionUnknown: String {
            Language.now == .pt ? "Não deu pra saber a versão deste Windows." : "This computer's Windows version couldn't be found."
        }
        public static var onlyEleven: String { Language.now == .pt ? "O Mica só existe no Windows 11." : "Mica only exists in Windows 11." }
        public static var tooOld: String {
            Language.now == .pt ? "Este Windows é antigo demais pro Acrylic." : "This version of Windows is too old for Acrylic."
        }
        public static func notAGlass(word: String) -> String {
            Language.now == .pt
                ? "\"\(word)\" não é um vidro da janela: só Mica, Acrylic ou Nenhum." : "“\(word)” isn't a window glass: only Mica, Acrylic or None."
        }
    }
}

extension Words {
    public enum SettingsPair {
        public static func code(code: String) -> String { Language.now == .pt ? "Código \(code)" : "Code \(code)" }
        public static func key(name: String) -> String { Language.now == .pt ? "chave \"\(name)\"" : "key “\(name)”" }
        public static func replaces(name: String, day: String, clock: String) -> String {
            Language.now == .pt
                ? "Substitui a chave \"\(name)\" registrada em \(day) às \(clock)." : "Replaces the key “\(name)” registered on \(day), \(clock)."
        }
        public static var lasts: String { Language.now == .pt ? "Vale por 5 minutos." : "It lasts 5 minutes." }
        public static var refuse: String { Language.now == .pt ? "Recusar" : "Don't approve" }
        public static var accept: String { Language.now == .pt ? "Aceitar no aviso do macOS" : "Approve in the macOS prompt" }
    }
}
