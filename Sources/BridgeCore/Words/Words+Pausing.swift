extension Words {
    public enum ModeStep {
        public static var reach: String { Language.now == .pt ? "Alcançar o Windows" : "Reach Windows" }
        public static var list: String { Language.now == .pt ? "Ver os agentes abertos" : "Look at the running agents" }
        public static var wait: String { Language.now == .pt ? "Esperar os turnos acabarem" : "Wait for the agents to finish what they are doing" }
        public static var stop: String { Language.now == .pt ? "Parar os agentes" : "Pause the agents" }
        public static var free: String { Language.now == .pt ? "Liberar a memória do Windows" : "Free the memory on Windows" }
        public static var resume: String { Language.now == .pt ? "Retomar os agentes" : "Resume the agents" }
    }
}

extension Words {
    public enum ModeRun {
        public static var canceled: String { Language.now == .pt ? "Cancelado: nenhum agente foi parado" : "Canceled: no agent was paused" }
        public static var isBack: String { Language.now == .pt ? "O Windows voltou ao trabalho." : "Windows is back at work." }
        public static var back: String { Language.now == .pt ? "O Windows voltou ao trabalho" : "Windows resumed" }
        public static var notReached: String { Language.now == .pt ? "Não alcancei o Windows" : "Bridge couldn't reach Windows" }
        public static var noStore: String {
            Language.now == .pt ? "Esta Bridge não tem onde guardar os agentes estacionados" : "Bridge has nowhere to keep the paused agents"
        }
        public static var nobodyParked: String { Language.now == .pt ? "Nenhum agente estava estacionado" : "No agents were paused" }
        public static func already(agent: String) -> String { Language.now == .pt ? "já estava rodando: \(agent)" : "was already running: \(agent)" }
        public static func resumed(agent: String) -> String { Language.now == .pt ? "retomado: \(agent)" : "resumed: \(agent)" }
        public static var justCanceled: String { Language.now == .pt ? "Cancelado" : "Canceled" }
        public static func of(back: String, total: String) -> String { Language.now == .pt ? "\(back) de \(total)" : "\(back) of \(total)" }
        public static func counts(running: String, sleeping: String) -> String {
            Language.now == .pt ? "\(running) rodando, \(sleeping) dormindo" : "\(running) running, \(sleeping) sleeping"
        }
        public static func unchecked(why: String) -> String {
            Language.now == .pt
                ? "Parei os agentes, mas não consegui conferir se ficaram parados: \(why)"
                : "The agents were paused, but Bridge couldn't check that they stayed that way: \(why)"
        }
        public static func wokenBy(agents: String) -> String {
            Language.now == .pt
                ? "O Windows não ficou livre: outro programa voltou a ligar \(agents)"
                : "Not everything on Windows is paused: another program started \(agents) again"
        }
        public static func memory(free: String, total: String) -> String {
            Language.now == .pt ? " · \(free) livres de \(total)" : " · \(free) free of \(total)"
        }
        public static var now: String { Language.now == .pt ? "Desligando agora, sem esperar" : "Pausing now, without waiting" }
        public static var nobodyRuns: String { Language.now == .pt ? "Nenhum agente rodando" : "No agents running" }
        public static func busy(agents: String) -> String { Language.now == .pt ? "ainda trabalhando: \(agents)" : "still working: \(agents)" }
        public static var nobodyStopped: String { Language.now == .pt ? "Ninguém foi parado" : "No agent was paused" }
        public static var nobodyOpen: String { Language.now == .pt ? "Nenhum agente aberto" : "No agents running" }
        public static func mayWake(agents: String) -> String {
            Language.now == .pt
                ? "\(agents) na lista do Claude: outro programa ainda pode acordar"
                : "\(agents): still in Claude Code's list, so another program could wake them"
        }
        public static func stopped(total: String) -> String { Language.now == .pt ? "\(total) parados" : "\(total) paused" }
        public static var unreachable: String {
            Language.now == .pt
                ? "Não alcancei o Windows. Ele está ligado e na mesma rede de casa?" : "Bridge couldn't reach Windows. Is it on and on the same network?"
        }
        public static func tookLong(what: String) -> String { Language.now == .pt ? "\(what) passou do tempo" : "\(what) took too long" }
        public static func exited(what: String, code: String) -> String {
            Language.now == .pt ? "\(what) saiu com erro \(code)" : "\(what) ended with error \(code)"
        }
        public static func notBack(total: String) -> String {
            Language.now == .pt
                ? "\(total) agente(s) não voltaram; ficam guardados pra tentar de novo" : "\(total) agent(s) didn't resume; they are kept so you can try again"
        }
        public static func backWith(total: String) -> String {
            Language.now == .pt ? "O Windows voltou ao trabalho: \(total) agente(s) retomados" : "Windows resumed: \(total) agent(s) back"
        }
        public static func freeWith(total: String) -> String {
            Language.now == .pt ? "O Windows está livre · \(total) agente(s) guardados" : "Everything on Windows is paused · \(total) agent(s) kept"
        }
        public static func noHistory(why: String) -> String { Language.now == .pt ? "não gravei o histórico: \(why)" : "the history wasn't saved: \(why)" }
    }
}

extension Words {
    public enum Parking {
        public static var parkingMac: String { Language.now == .pt ? "Estacionando os agentes do Mac…" : "Pausing the agents on your Mac…" }
        public static var nobodyOnMac: String { Language.now == .pt ? "Nenhum agente rodando no Mac." : "No agents running on your Mac." }
        public static var resumingMac: String { Language.now == .pt ? "Retomando os agentes do Mac…" : "Resuming the agents on your Mac…" }
        public static func someBack(done: String, total: String, left: String) -> String {
            Language.now == .pt ? "\(done) de \(total) voltaram; \(left) não." : "\(done) of \(total) resumed; \(left) didn't."
        }
        public static var endOfDay: String { Language.now == .pt ? "FIM DO DIA" : "END OF THE DAY" }
        public static var endOfDayPlain: String { Language.now == .pt ? "Fim do dia" : "End of the day" }
        public static var resume: String { Language.now == .pt ? "Retomar" : "Resume" }
        public static var onlyMac: String { Language.now == .pt ? "Desligar só o Mac" : "Pause only your Mac" }
        public static var all: String { Language.now == .pt ? "Desligar tudo" : "Pause all" }
        public static var askOnlyMac: String { Language.now == .pt ? "Desligar só os agentes deste Mac?" : "Pause only the agents on this Mac?" }
        public static var askAll: String { Language.now == .pt ? "Desligar todos os agentes?" : "Pause all agents?" }
        public static var now: String { Language.now == .pt ? "Desligar agora, sem esperar" : "Pause now, without waiting" }
        public static func runningOnMac(running: String) -> String { Language.now == .pt ? "\(running) neste Mac" : "\(running) on this Mac" }
        public static func runningOnWindows(running: String) -> String {
            Language.now == .pt ? "\(running) neste Windows" : "\(running) on this Windows computer"
        }
        public static var nobody: String { Language.now == .pt ? "Nenhum agente rodando" : "No agents running" }
        public static var onlyMacKeeps: String {
            Language.now == .pt
                ? "\"Desligar só o Mac\" desliga só os daqui. Os do Windows continuam."
                : "“Pause only your Mac” pauses only the agents here. The ones on Windows keep running."
        }
        public static var onlyMacAway: String {
            Language.now == .pt
                ? "O Windows está ligado pela internet: \"Desligar só o Mac\" desliga só os daqui, e os do Windows continuam."
                : "Windows is linked over the internet: “Pause only your Mac” pauses only the agents here, and the ones on Windows keep running."
        }
        public static var windowsFree: String { Language.now == .pt ? "Windows livre" : "Windows: all paused" }
        public static var windowsSilent: String { Language.now == .pt ? "Windows sem resposta" : "Windows: no answer" }
        public static var macSilent: String { Language.now == .pt ? "Mac sem resposta" : "Mac: no answer" }
        public static var how: String {
            Language.now == .pt
                ? "\"Desligar tudo\" estaciona cada um num ponto seguro, e \"Retomar\" traz de volta."
                : "“Pause all” pauses each one at a safe point, and “Resume” brings them back."
        }
        public static func onMac(agents: String) -> String { Language.now == .pt ? "No Mac: \(agents)." : "On your Mac: \(agents)." }
        public static func onWindows(agents: String) -> String {
            Language.now == .pt ? "No Windows: \(agents), e o Windows fica livre." : "On Windows: \(agents). Everything there is paused."
        }
        public static var windowsGoesOn: String { Language.now == .pt ? "Os agentes do Windows continuam." : "The agents on Windows keep running." }
        public static var windowsAway: String {
            Language.now == .pt
                ? "O Windows está ligado pela internet, e os agentes de lá continuam." : "Windows is linked over the internet, and its agents keep running."
        }
        public static var macAway: String {
            Language.now == .pt
                ? "O Mac está ligado pela internet, e os agentes de lá continuam." : "Your Mac is linked over the internet, and its agents keep running."
        }
        public static var macQuiet: String {
            Language.now == .pt ? "O Mac não responde, então ele fica como está." : "Your Mac isn't responding, so it stays as it is."
        }
        public static var inBackground: String {
            Language.now == .pt ? "São os agentes em segundo plano (claude --bg)." : "These are the background agents (claude --bg)."
        }
        public static func terminals(agents: String) -> String {
            Language.now == .pt ? "Ficam ligados os abertos num terminal: \(agents)." : "The ones open in a terminal keep running: \(agents)."
        }
        public static var picksUp: String {
            Language.now == .pt ? "O \"Retomar\" traz cada um de volta de onde parou." : "“Resume” brings each one back where it left off."
        }
        public static var finishing: String { Language.now == .pt ? "terminando o turno" : "finishing its task" }
        public static var returning: String { Language.now == .pt ? "voltando…" : "resuming…" }
        public static var stopping: String { Language.now == .pt ? "parando…" : "pausing…" }
        public static var parked: String { Language.now == .pt ? "estacionado" : "paused" }
        public static var mayWake: String {
            Language.now == .pt ? "estacionado, mas outro programa ainda pode acordar" : "paused, but another program could still wake it"
        }
        public static var isBack: String { Language.now == .pt ? "voltou" : "resumed" }
        public static var macIsBack: String { Language.now == .pt ? "O Mac voltou do \"Desligar tudo\"." : "The Mac is back from “Pause all”." }
        public static var stillWorking: String { Language.now == .pt ? "Ainda está trabalhando. Ficou ligado." : "It is still working. It keeps running." }
        public static var leftOn: String { Language.now == .pt ? "Ficou ligado." : "It keeps running." }
        public static var goneMeanwhile: String {
            Language.now == .pt ? "Já não estava aberto quando a espera acabou." : "It was no longer running when the wait ended."
        }
        public static var canceled: String { Language.now == .pt ? "Cancelado. Ficou ligado." : "Canceled. It keeps running." }
        public static func openedOne(agent: String) -> String {
            Language.now == .pt ? "\(agent) abriu enquanto isso e continua ligado." : "\(agent) started in the meantime and keeps running."
        }
        public static func openedMany(agents: String) -> String {
            Language.now == .pt ? "\(agents) abriram enquanto isso e continuam ligados." : "\(agents) started in the meantime and keep running."
        }
        public static var notFound: String {
            Language.now == .pt ? "Não achei o agente em segundo plano dele. Ficou como estava." : "Its background agent wasn't found. It stays as it was."
        }
        public static func notStopped(why: String) -> String {
            Language.now == .pt ? "Não consegui parar (\(why)). Ficou ligado." : "Bridge couldn't pause it (\(why)). It keeps running."
        }
        public static func unchecked(why: String) -> String {
            Language.now == .pt
                ? "Parei, mas não consegui conferir se ficou parado: \(why)" : "It was paused, but Bridge couldn't check that it stayed that way: \(why)"
        }
        public static var woken: String {
            Language.now == .pt ? "Outro programa voltou a ligar. Ficou ligado." : "Another program started it again. It keeps running."
        }
        public static func it(what: String) -> String { Language.now == .pt ? "Ele \(what)." : "It \(what)." }
        public static var withoutOptions: String {
            Language.now == .pt
                ? "voltou sem as opções dele: confira o modelo e as permissões" : "came back without its options: check the model and the permissions"
        }
        public static func safePoint(opening: String) -> String {
            Language.now == .pt
                ? "\(opening) Você foi parado num ponto seguro e voltou de onde estava: confira se ficou algo pela metade."
                : "\(opening) You were paused at a safe point and are back where you were: check if anything was left half done."
        }
        public static func windowsUnknown(why: String) -> String {
            Language.now == .pt
                ? "O Windows não respondeu, então não sei quem está estacionado lá (\(why))."
                : "Windows didn't answer, so it isn't known which agents are paused there (\(why))."
        }
        public static func recordUnread(path: String) -> String {
            Language.now == .pt
                ? "Não consegui ler o diário de quem está estacionado (\(path)); nada foi retomado."
                : "Bridge couldn't read the record of paused agents (\(path)), so nothing was resumed."
        }
        public static func recordUnwritten(path: String) -> String {
            Language.now == .pt
                ? "Não consegui gravar o diário de quem está estacionado (\(path))." : "Bridge couldn't save the record of paused agents (\(path))."
        }
        public static var recordPlace: String {
            Language.now == .pt ? "o diário de quem está estacionado no Windows" : "the record of paused agents on Windows"
        }
        public static var noConnection: String { Language.now == .pt ? "sem conexão" : "no connection" }
        public static var tookLong: String { Language.now == .pt ? "passou do tempo" : "it took too long" }
        public static var agent: String { Language.now == .pt ? "agente" : "agent" }
        public static func parkedMac(count: Int) -> String {
            if count == 1 {
                Language.now == .pt ? "\(count) agente estacionado no Mac" : "\(count) agent paused on your Mac"
            } else {
                Language.now == .pt ? "\(count) agentes estacionados no Mac" : "\(count) agents paused on your Mac"
            }
        }
        public static func parkedWindows(count: Int) -> String {
            if count == 1 {
                Language.now == .pt ? "\(count) agente estacionado no Windows" : "\(count) agent paused on Windows"
            } else {
                Language.now == .pt ? "\(count) agentes estacionados no Windows" : "\(count) agents paused on Windows"
            }
        }
        public static func someParked(done: String, total: String, left: String) -> String {
            Language.now == .pt ? "\(done) de \(total) estacionados no Mac; \(left)." : "\(done) of \(total) paused on your Mac; \(left)."
        }
        public static func left(count: Int) -> String {
            if count == 1 {
                Language.now == .pt ? "\(count) ficou ligado" : "\(count) keeps running"
            } else {
                Language.now == .pt ? "\(count) ficaram ligados" : "\(count) keep running"
            }
        }
        public static func backOnMac(count: Int) -> String {
            if count == 1 {
                Language.now == .pt ? "\(count) agente voltou no Mac." : "\(count) agent resumed on your Mac."
            } else {
                Language.now == .pt ? "\(count) agentes voltaram no Mac." : "\(count) agents resumed on your Mac."
            }
        }
        public static func running(count: Int) -> String {
            if count == 1 {
                Language.now == .pt ? "\(count) agente rodando" : "\(count) agent running"
            } else {
                Language.now == .pt ? "\(count) agentes rodando" : "\(count) agents running"
            }
        }
        public static func openStay(count: Int) -> String {
            if count == 1 {
                Language.now == .pt ? "O que está aberto num terminal fica como está." : "The one open in a terminal stays as it is."
            } else {
                Language.now == .pt ? "Os \(count) abertos num terminal ficam como estão." : "The \(count) open in a terminal stay as they are."
            }
        }
        public static var oneOpenStays: String { Language.now == .pt ? "O aberto num terminal fica como está." : "The one open in a terminal stays as it is." }
        public static func terminalLeft(count: Int) -> String {
            if count == 1 {
                Language.now == .pt ? "\(count) agente aberto num terminal ficou ligado." : "\(count) agent open in a terminal keeps running."
            } else {
                Language.now == .pt ? "\(count) agentes abertos num terminal ficaram ligados." : "\(count) agents open in a terminal keep running."
            }
        }
        public static var othersGoOn: String {
            Language.now == .pt ? "Os agentes dos seus outros computadores continuam." : "The agents on your other computers keep running."
        }
    }
}

extension Words {
    public enum DayEnd {
        public static var hello: String { Language.now == .pt ? "Esperando o Windows Hello pro pedido ao Mac…" : "Waiting for Windows Hello to ask your Mac…" }
        public static var macAccepted: String { Language.now == .pt ? "O Mac aceitou." : "Your Mac accepted." }
        public static var onlyWindows: String { Language.now == .pt ? "Liberar só o Windows" : "Pause only Windows" }
        public static var askOnlyWindows: String { Language.now == .pt ? "Liberar só o Windows?" : "Pause only Windows?" }
        public static var freeNow: String { Language.now == .pt ? "Liberar agora" : "Pause now" }
        public static var awayHow: String {
            Language.now == .pt
                ? "O Mac está ligado pela internet: \"Liberar só o Windows\" desliga só os daqui, e os do Mac continuam."
                : "Your Mac is linked over the internet: “Pause only Windows” pauses only the agents here, and the ones on your Mac keep running."
        }
        public static var silentHow: String {
            Language.now == .pt
                ? "O Mac não responde: \"Liberar só o Windows\" desliga só os daqui, e o Mac fica como está."
                : "Your Mac isn't responding: “Pause only Windows” pauses only the agents here, and your Mac stays as it is."
        }
        public static var macFirst: String {
            Language.now == .pt
                ? "Primeiro o Mac pede o Windows Hello. Se você recusar, ou se o Mac disser não, nada muda em lado nenhum."
                : "Your Mac asks for Windows Hello first. If you decline, or your Mac says no, nothing changes anywhere."
        }
        public static var unknown: String {
            Language.now == .pt ? "A Bridge respondeu num formato que a tela não conhece." : "Bridge got an answer this screen can't read."
        }
        public static var resumesWindows: String { Language.now == .pt ? "Retomando os do Windows…" : "Resuming the agents on Windows…" }
        public static var freesWindows: String { Language.now == .pt ? "Liberando só o Windows…" : "Pausing only Windows…" }
        public static var resumesBoth: String {
            Language.now == .pt ? "Retomando: o Mac primeiro, depois o Windows…" : "Resuming: your Mac first, then Windows…"
        }
        public static var pausesBoth: String {
            Language.now == .pt ? "Desligando: o Mac primeiro, depois o Windows…" : "Pausing: your Mac first, then Windows…"
        }
        public static var unseen: String {
            Language.now == .pt
                ? "Não consegui ver os agentes deste Windows. Liberar mesmo assim?" : "Bridge couldn't see the agents on this computer. Pause anyway?"
        }
        public static var isFree: String { Language.now == .pt ? "O Windows está livre." : "Everything on Windows is paused." }
        public static var noText: String { Language.now == .pt ? "erro sem texto" : "an error without details" }
        public static var oddState: String {
            Language.now == .pt
                ? "O núcleo mandou o estado do Windows numa forma que a tela não conhece." : "Bridge got the state of Windows in a form this screen can't read."
        }
        public static var counting: String { Language.now == .pt ? "Contando os agentes daqui antes de liberar." : "Counting the agents here before pausing." }
        public static func freeKept(count: Int) -> String {
            if count == 1 {
                Language.now == .pt ? "O Windows está livre · \(count) agente guardado." : "Everything on Windows is paused · \(count) agent kept."
            } else {
                Language.now == .pt ? "O Windows está livre · \(count) agentes guardados." : "Everything on Windows is paused · \(count) agents kept."
            }
        }
        public static var seeing: String { Language.now == .pt ? "Vendo se o Windows está livre…" : "Checking if Windows is paused…" }
    }
}

extension Words {
    public enum StillWorking {
        public static var wait: String { Language.now == .pt ? "Esperar mais" : "Keep waiting" }
        public static var stop: String { Language.now == .pt ? "Parar mesmo assim" : "Pause anyway" }
        public static var keep: String { Language.now == .pt ? "Deixar ligado" : "Keep running" }
        public static func cost(button: String) -> String {
            Language.now == .pt
                ? "\"\(button)\" para todos agora, e o que estiver no meio se perde." : "“\(button)” pauses them all now, and whatever is half done is lost."
        }
        public static func macNot(reason: String) -> String {
            Language.now == .pt
                ? "O Mac ainda não desligou: \(reason). Nenhum agente do Mac foi parado."
                : "Your Mac isn't paused yet: \(reason). No agent on your Mac was paused."
        }
        public static func windowsNot(reason: String) -> String {
            Language.now == .pt
                ? "O Windows ainda não está livre: \(reason). Nenhum agente do Windows foi parado."
                : "Windows isn't paused yet: \(reason). No agent on Windows was paused."
        }
        public static func slowOne(agents: String, time: String) -> String {
            Language.now == .pt ? "\(agents) continua trabalhando depois de \(time)" : "\(agents) is still working after \(time)"
        }
        public static func slowMany(agents: String, time: String) -> String {
            Language.now == .pt ? "\(agents) continuam trabalhando depois de \(time)" : "\(agents) are still working after \(time)"
        }
        public static func unread(time: String) -> String {
            Language.now == .pt
                ? "passaram \(time) e não consegui ver se os agentes terminaram" : "\(time) passed and Bridge couldn't see if the agents finished"
        }
        public static func changedOne(agents: String) -> String {
            Language.now == .pt ? "\(agents) começou a trabalhar depois da pergunta" : "\(agents) started working after the question"
        }
        public static func changedMany(agents: String) -> String {
            Language.now == .pt ? "\(agents) começaram a trabalhar depois da pergunta" : "\(agents) started working after the question"
        }
        public static func andSeconds(minutes: String, seconds: String) -> String {
            Language.now == .pt ? "\(minutes) min e \(seconds) s" : "\(minutes) min \(seconds) s"
        }
        public static func and(head: String, last: String) -> String { Language.now == .pt ? "\(head) e \(last)" : "\(head) and \(last)" }
    }
}

extension Words {
    public enum MenuBar {
        public static var memory: String { Language.now == .pt ? "RAM livre" : "Free memory" }
        public static var cancel: String { Language.now == .pt ? "Cancelar" : "Cancel" }
        public static var confirm: String { Language.now == .pt ? "Confirmar" : "Confirm" }
        public static var open: String { Language.now == .pt ? "Abrir a Bridge" : "Open Bridge" }
        public static var quit: String { Language.now == .pt ? "Sair" : "Quit" }
        public static func background(total: String) -> String { Language.now == .pt ? "\(total) em segundo plano" : "\(total) in the background" }
        public static var askNow: String {
            Language.now == .pt
                ? "Liberar o Windows agora? Os agentes param no meio do que estiverem fazendo."
                : "Pause all on Windows now? The agents stop in the middle of what they are doing."
        }
        public static func ask(minutes: String) -> String {
            Language.now == .pt
                ? "Liberar o Windows? Os agentes esperam terminar o que estão fazendo (até \(minutes) min). Se alguém não terminar, a Bridge pergunta antes de parar."
                : "Pause all on Windows? The agents finish what they are doing first (up to \(minutes) min). If one doesn't finish, Bridge asks before stopping it."
        }
        public static var working: String { Language.now == .pt ? "Windows trabalhando" : "Windows is working" }
        public static var free: String { Language.now == .pt ? "Windows livre" : "Windows: all paused" }
        public static var away: String { Language.now == .pt ? "Windows fora do ar" : "Windows is offline" }
        public static var unknown: String { Language.now == .pt ? "Estado desconhecido" : "Unknown state" }
        public static var looking: String { Language.now == .pt ? "Procurando o Windows…" : "Looking for Windows…" }
        public static var resuming: String { Language.now == .pt ? "Religando o Windows" : "Resuming Windows" }
        public static var freeing: String { Language.now == .pt ? "Liberando o Windows" : "Pausing all on Windows" }
        public static func freeOf(free: String, total: String) -> String { Language.now == .pt ? "\(free) de \(total)" : "\(free) of \(total)" }
    }
}

extension Words {
    public enum Leaving {
        public static var moving: String { Language.now == .pt ? "Um agente está mudando de computador" : "An agent is moving right now" }
        public static var movingWhy: String {
            Language.now == .pt
                ? "Se você sair agora, a mudança para no meio, e a Bridge só a resolve quando abrir de novo."
                : "If you quit now, the move stops halfway, and Bridge only sorts it out when you open it again."
        }
        public static var wait: String { Language.now == .pt ? "Esperar" : "Wait" }
        public static var anyway: String { Language.now == .pt ? "Sair mesmo assim" : "Quit anyway" }
        public static var unseen: String {
            Language.now == .pt ? "Os seus outros computadores deixam de ver este" : "Your other computers will stop seeing this one"
        }
        public static var unseenWhy: String {
            Language.now == .pt
                ? "Eles voltam a vê-lo quando a Bridge abrir. Para continuar à vista, feche só a janela: a Bridge fica na barra de menus."
                : "They see it again when you open Bridge. To stay visible, just close the window: Bridge stays in the menu bar."
        }
        public static var toApplications: String { Language.now == .pt ? "Arraste a Bridge para Aplicativos" : "Drag Bridge to Applications" }
        public static var toApplicationsWhy: String {
            Language.now == .pt
                ? "Aberta daqui, ela não consegue se atualizar nem abrir com o Mac. Arraste o ícone para a pasta Aplicativos e abra a Bridge de lá."
                : "From here, Bridge can't update itself or open with your Mac. Drag its icon to the Applications folder and open it from there."
        }
    }
}

extension Words {
    public enum Frame {
        public static func discardAsk(what: String) -> String {
            Language.now == .pt ? "Descartar as alterações em \(what)?" : "Discard the changes in \(what)?"
        }
        public static var discard: String { Language.now == .pt ? "Descartar" : "Discard" }
        public static var keepEditing: String { Language.now == .pt ? "Continuar editando" : "Keep editing" }
        public static var lost: String { Language.now == .pt ? "O que você mudou e não salvou se perde." : "Anything you changed and didn't save is lost." }
        public static var refresh: String { Language.now == .pt ? "Atualizar" : "Refresh" }
        public static var refreshHelp: String { Language.now == .pt ? "Olhar os computadores agora" : "Check the computers now" }
        public static var tabs: String { Language.now == .pt ? "Abas" : "Tabs" }
        public static var demo: String { Language.now == .pt ? "Demonstração" : "Demo" }
        public static var connected: String { Language.now == .pt ? "Windows · conectado" : "Windows · connected" }
        public static var offline: String { Language.now == .pt ? "Windows · fora do ar" : "Windows · offline" }
        public static var searching: String { Language.now == .pt ? "Windows · procurando…" : "Windows · searching…" }
        public static var minimize: String { Language.now == .pt ? "Minimizar a janela" : "Minimize the window" }
        public static var maximize: String { Language.now == .pt ? "Maximizar a janela" : "Maximize the window" }
        public static var restore: String { Language.now == .pt ? "Restaurar a janela" : "Restore the window" }
        public static var close: String { Language.now == .pt ? "Fechar a janela" : "Close the window" }
        public static func youAreHere(computer: String) -> String { Language.now == .pt ? "\(computer): você está aqui" : "\(computer): you are here" }
        public static func copied(command: String, agent: String) -> String {
            Language.now == .pt
                ? "Copiei o comando \(command). Cole no terminal do Windows pra ver o agente \(agent)."
                : "The command \(command) was copied. Paste it in the Windows terminal to see the agent \(agent)."
        }
        public static func demoOpens(agent: String) -> String {
            Language.now == .pt
                ? "Na demonstração nada abre. No app de verdade, o agente \(agent) abriria no terminal padrão."
                : "Nothing opens in the demo. In the real app, the agent \(agent) would open in the default terminal."
        }
        public static var demoFocus: String {
            Language.now == .pt
                ? "Na demonstração nenhuma janela muda. No app de verdade, o terminal desse agente viria pra frente."
                : "No window changes in the demo. In the real app, this agent's terminal would come to the front."
        }
        public static func started(agent: String, computer: String) -> String {
            Language.now == .pt ? "O agente \(agent) abriu em segundo plano no \(computer)." : "The agent \(agent) started in the background on \(computer)."
        }
        public static func resumed(agent: String, computer: String) -> String {
            Language.now == .pt
                ? "O agente \(agent) voltou a rodar no \(computer), na mesma conversa."
                : "Agent \(agent) is running again on \(computer), in the same conversation."
        }
        public static var demoNothing: String { Language.now == .pt ? "Na demonstração nada abre." : "Nothing opens in the demo." }
    }
}
