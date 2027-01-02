extension Words {
    public enum WhereAgentsAre {
        public static var both: String { Language.now == .pt ? "Seus agentes estão nos dois computadores" : "Your agents are on both computers" }
        public static func many(count: Int) -> String {
            if count == 1 {
                Language.now == .pt ? "Seus agentes estão em \(count) computador" : "Your agents are on \(count) computer"
            } else {
                Language.now == .pt ? "Seus agentes estão em \(count) computadores" : "Your agents are on \(count) computers"
            }
        }
        public static func only(computer: String) -> String { Language.now == .pt ? "Seus agentes estão em \(computer)" : "Your agents are on \(computer)" }
        public static func here(computer: String) -> String {
            Language.now == .pt ? "Seus agentes estão aqui, no \(computer)" : "Your agents are here, on \(computer)"
        }
        public static func there(computer: String) -> String { Language.now == .pt ? "Seus agentes estão no \(computer)" : "Your agents are on \(computer)" }
    }
}

extension Words {
    public enum Ponte {
        public static var looking: String { Language.now == .pt ? "Procurando o Windows…" : "Looking for Windows…" }
        public static var lookingMac: String { Language.now == .pt ? "Procurando o Mac…" : "Looking for your Mac…" }
        public static var waiting: String { Language.now == .pt ? "Esperando ele responder." : "Waiting for it to answer." }
        public static var away: String { Language.now == .pt ? "O Windows não responde" : "Windows isn't responding" }
        public static var awayLine: String {
            Language.now == .pt
                ? "Ele pode estar desligado, dormindo ou fora da rede. Os agentes de lá continuam de onde pararam quando ele voltar."
                : "It may be off, asleep or off the network. Its agents pick up where they left off when it comes back."
        }
        public static var nobody: String { Language.now == .pt ? "Nenhum agente no Windows" : "No agents on Windows" }
        public static var nobodyLine: String {
            Language.now == .pt
                ? "Ligue um agente lá pela aba Agentes, ou libere o Windows." : "Start an agent there from the Agents tab, or pause all on Windows."
        }
        public static var nobodyOnMac: String { Language.now == .pt ? "Nenhum agente no Mac" : "No agents on your Mac" }
        public static var nobodyOnMacLine: String {
            Language.now == .pt ? "Ligue um agente pela aba Agentes, ou libere o Windows." : "Start an agent from the Agents tab, or pause all on Windows."
        }
        public static var free: String { Language.now == .pt ? "O Windows está livre" : "Everything on Windows is paused" }
        public static var freeThere: String {
            Language.now == .pt
                ? "Os agentes de lá estão estacionados e continuam de onde pararam quando ele voltar ao trabalho."
                : "The agents there are paused and pick up where they left off when you resume."
        }
        public static var freeHere: String {
            Language.now == .pt
                ? "Os agentes daqui estão estacionados e continuam de onde pararam quando ele voltar ao trabalho."
                : "The agents here are paused and pick up where they left off when you resume."
        }
        public static var needWindows: String {
            Language.now == .pt
                ? "Precisa do Windows livre? Traga o trabalho pro Mac e deixe o computador só pra você."
                : "Need Windows for yourself? Move the work to your Mac and keep that computer free."
        }
        public static var bringWindows: String {
            Language.now == .pt ? "Traga pra cá os do Windows, ou deixe cada um onde está." : "Move the ones on Windows here, or leave each where it is."
        }
        public static var noneFromWindows: String {
            Language.now == .pt ? "Nenhum dos que estão no Windows pode vir agora." : "None of the ones on Windows can move now."
        }
        public static var bringMac: String {
            Language.now == .pt ? "Traga pra cá os do Mac, ou deixe cada um onde está." : "Move the ones on your Mac here, or leave each where it is."
        }
        public static var noneFromMac: String {
            Language.now == .pt
                ? "Nenhum dos que estão no Mac pode vir agora: estão num terminal ou parados."
                : "None of the ones on your Mac can move now: they are in a terminal or stopped."
        }
        public static var noneOfThem: String {
            Language.now == .pt
                ? "Nenhum deles pode vir agora: estão num terminal ou parados." : "None of them can move now: they are in a terminal or stopped."
        }
        public static var backOnWindows: String {
            Language.now == .pt ? "Voltou pro Windows? Traga o trabalho pra cá." : "Back on Windows? Move the work here."
        }
        public static var needComputer: String {
            Language.now == .pt
                ? "Precisa do computador livre? Libere o Windows: quem está aqui fica estacionado."
                : "Need this computer for yourself? Pause all on Windows: the agents here are paused."
        }
        public static var windowsGetsFree: String {
            Language.now == .pt
                ? "Cada um continua de onde parou assim que chega. O Windows vai ficando livre."
                : "Each one picks up where it left off as soon as it arrives. Windows gets lighter as they leave."
        }
        public static var macGetsFree: String {
            Language.now == .pt
                ? "Cada um continua de onde parou assim que chega. O Mac vai ficando livre."
                : "Each one picks up where it left off as soon as it arrives. Your Mac gets lighter as they leave."
        }
        public static var sendBack: String {
            Language.now == .pt
                ? "O Windows está livre. Quando quiser, mande o trabalho de volta pra lá."
                : "Everything on Windows is paused. Move the work back there whenever you like."
        }
        public static var goesOnHere: String {
            Language.now == .pt ? "Quem veio do Windows continua trabalhando aqui." : "The agents that came from Windows keep working here."
        }
        public static var cancelling: String { Language.now == .pt ? "Cancelando a travessia…" : "Canceling the move…" }
        public static func bringing(count: Int, computer: String) -> String {
            if count == 1 {
                Language.now == .pt ? "Trazendo \(count) agente pro \(computer)…" : "Moving \(count) agent to \(computer)…"
            } else {
                Language.now == .pt ? "Trazendo \(count) agentes pro \(computer)…" : "Moving \(count) agents to \(computer)…"
            }
        }
        public static func sending(count: Int, computer: String) -> String {
            if count == 1 {
                Language.now == .pt ? "Mandando \(count) agente pro \(computer)…" : "Moving \(count) agent to \(computer)…"
            } else {
                Language.now == .pt ? "Mandando \(count) agentes pro \(computer)…" : "Moving \(count) agents to \(computer)…"
            }
        }
        public static func whoStays(to: String, from: String) -> String {
            Language.now == .pt
                ? "Quem já chegou fica no \(to). Quem está na ponte volta pro \(from)."
                : "Whoever arrived stays on \(to). Whoever is on the way goes back to \(from)."
        }
        public static var macByInternet: String { Language.now == .pt ? "O Mac está ligado pela internet" : "Your Mac is linked over the internet" }
        public static var macByInternetLine: String {
            Language.now == .pt
                ? "Ele não responde pela rede de casa. Os agentes dele aparecem aqui embaixo." : "It isn't answering over SSH. Its agents are shown below."
        }
        public static var macNoAnswer: String { Language.now == .pt ? "O Mac não respondeu" : "Your Mac didn't answer" }
        public static var macNoAnswerLine: String { Language.now == .pt ? "A Bridge de lá pode estar desatualizada." : "Bridge there may be out of date." }
        public static var macAway: String { Language.now == .pt ? "O Mac não responde" : "Your Mac isn't responding" }
        public static var macAwayLine: String {
            Language.now == .pt
                ? "Os agentes de lá continuam de onde pararam quando o elo voltar." : "Its agents pick up where they left off when the link comes back."
        }
    }
}

extension Words {
    public enum Card {
        public static var lookingAround: String { Language.now == .pt ? "olhando…" : "looking…" }
        public static var gettingFree: String { Language.now == .pt ? "ficando livre" : "getting lighter" }
        public static var receiving: String { Language.now == .pt ? "recebendo os agentes" : "receiving the agents" }
        public static var onBattery: String { Language.now == .pt ? "na bateria" : "on battery" }
        public static var pluggedIn: String { Language.now == .pt ? "na tomada" : "plugged in" }
        public static var lidOpen: String { Language.now == .pt ? "tampa aberta" : "lid open" }
        public static var lidClosed: String { Language.now == .pt ? "tampa fechada" : "lid closed" }
        public static func seen(when: String) -> String { Language.now == .pt ? "visto \(when)" : "last seen \(when)" }
        public static var staysAwake: String { Language.now == .pt ? "não dorme sozinho" : "won't sleep by itself" }
        public static var searching: String { Language.now == .pt ? "procurando…" : "searching…" }
        public static var silent: String { Language.now == .pt ? "sem resposta" : "no answer" }
        public static var isFree: String { Language.now == .pt ? "livre" : "all paused" }
        public static var none: String { Language.now == .pt ? "nenhum agente" : "no agents" }
        public static var noneHere: String { Language.now == .pt ? "nenhum agente aqui" : "no agents here" }
        public static var allParked: String {
            Language.now == .pt ? "ninguém rodando: os agentes de lá estão estacionados" : "nothing running: the agents there are paused"
        }
        public static func agents(count: Int) -> String {
            if count == 1 { Language.now == .pt ? "\(count) agente" : "\(count) agent" } else { Language.now == .pt ? "\(count) agentes" : "\(count) agents" }
        }
        public static func cameFromWindows(count: Int) -> String {
            if count == 1 {
                Language.now == .pt ? "\(count) agente veio do Windows" : "\(count) agent came from Windows"
            } else {
                Language.now == .pt ? "\(count) agentes vieram do Windows" : "\(count) agents came from Windows"
            }
        }
        public static func gbFree(size: String) -> String { Language.now == .pt ? "\(size) livres" : "\(size) free" }
        public static func gbOfMemory(size: String) -> String { Language.now == .pt ? "\(size) de memória livre" : "\(size) of memory free" }
        public static var crossing: String { Language.now == .pt ? "atravessando…" : "moving…" }
        public static var returning: String { Language.now == .pt ? "voltando…" : "coming back…" }
        public static var arriving: String { Language.now == .pt ? "chegando" : "arriving" }
        public static var inTerminal: String { Language.now == .pt ? "no terminal" : "in a terminal" }
        public static var otherComputer: String { Language.now == .pt ? "o outro computador" : "the other computer" }
        public static func terminals(total: String) -> String { Language.now == .pt ? "\(total) no terminal" : "\(total) in a terminal" }
        public static func staysInTerminal(who: String) -> String {
            Language.now == .pt ? "\(who) fica no Mac: está aberto num terminal." : "\(who) stays on your Mac: it is open in a terminal."
        }
        public static func stayInTerminal(who: String) -> String {
            Language.now == .pt ? "\(who) ficam no Mac: estão abertos num terminal." : "\(who) stay on your Mac: they are open in a terminal."
        }
        public static func manyStay(count: Int) -> String {
            if count == 1 {
                Language.now == .pt ? "\(count) agente fica no Mac: está aberto num terminal." : "\(count) agent stays on your Mac: it is open in a terminal."
            } else {
                Language.now == .pt
                    ? "\(count) agentes ficam no Mac: estão abertos num terminal." : "\(count) agents stay on your Mac: they are open in a terminal."
            }
        }
        public static var youAreHere: String { Language.now == .pt ? "você está aqui" : "you are here" }
        public static var staysHere: String {
            Language.now == .pt
                ? "Aberto numa janela de terminal deste Mac: fica aqui e não atravessa a Ponte"
                : "Open in a terminal window on this Mac: it stays here and can't be moved"
        }
        public static var turnOnWindows: String { Language.now == .pt ? "Ligue o Windows na rede de casa" : "Turn on Windows on your network" }
        public static var waitingWindows: String { Language.now == .pt ? "Esperando o Windows responder" : "Waiting for Windows to answer" }
        public static var yours: String { Language.now == .pt ? "Seus computadores" : "Your computers" }
        public static var addOne: String { Language.now == .pt ? "+ Juntar computador" : "+ Add computer" }
        public static var add: String { Language.now == .pt ? "Juntar" : "Add" }
        public static var looksAgents: String { Language.now == .pt ? "Olhando os agentes…" : "Looking at the agents…" }
    }
}

extension Words {
    public enum Moving {
        public static func here(agent: String) -> String { Language.now == .pt ? "Trazer o \(agent) pra cá" : "Move \(agent) here" }
        public static func manyHere(total: String) -> String { Language.now == .pt ? "Trazer \(total) pra cá" : "Move \(total) here" }
        public static func toWindows(agent: String) -> String { Language.now == .pt ? "Mandar o \(agent) pro Windows" : "Move \(agent) to Windows" }
        public static func manyToWindows(total: String) -> String { Language.now == .pt ? "Mandar \(total) pro Windows" : "Move \(total) to Windows" }
        public static var timeOne: String { Language.now == .pt ? "Costuma levar menos de 1 minuto." : "It usually takes less than 1 minute." }
        public static var timeMany: String { Language.now == .pt ? "Um de cada vez, cerca de 1 minuto cada um." : "One at a time, about 1 minute each." }
        public static var nothingLost: String { Language.now == .pt ? "Ninguém perde o que estava fazendo." : "No agent loses what it was doing." }
        public static var picksUp: String { Language.now == .pt ? "Cada um continua de onde parou." : "Each one picks up where it left off." }
        public static func stays(agent: String, computer: String, why: String) -> String {
            Language.now == .pt ? "O \(agent) fica no \(computer): \(why)" : "\(agent) stays on \(computer): \(why)"
        }
        public static func filesStayCome(owners: String, computer: String) -> String {
            Language.now == .pt
                ? "Os arquivos \(owners) ficam no \(computer). Só a conversa vem." : "The files of \(owners) stay on \(computer). Only the conversation comes."
        }
        public static func filesStayGo(owners: String, computer: String) -> String {
            Language.now == .pt
                ? "Os arquivos \(owners) ficam no \(computer). Só a conversa vai." : "The files of \(owners) stay on \(computer). Only the conversation goes."
        }
        public static var nothingToBring: String {
            Language.now == .pt
                ? "ainda não recebeu nenhuma mensagem, então não tem o que levar" : "it hasn't received any message yet, so there is nothing to move"
        }
        public static func goingBack(computer: String) -> String { Language.now == .pt ? "Voltando pro \(computer)…" : "Going back to \(computer)…" }
        public static func arrivedOf(count: Int, total: String) -> String {
            if count == 1 {
                Language.now == .pt ? "\(count) de \(total) já chegou" : "\(count) of \(total) arrived"
            } else {
                Language.now == .pt ? "\(count) de \(total) já chegaram" : "\(count) of \(total) arrived"
            }
        }
        public static func ifCanceled(computer: String) -> String {
            Language.now == .pt
                ? "Se cancelar: quem chegou fica no \(computer), quem está na ponte volta."
                : "If you cancel: whoever arrived stays on \(computer), whoever is on the way goes back."
        }
        public static var hideDetails: String { Language.now == .pt ? "Esconder detalhes" : "Hide details" }
        public static var showDetails: String { Language.now == .pt ? "Ver detalhes" : "Show details" }
        public static func canceled(title: String) -> String { Language.now == .pt ? "Cancelado. \(title)" : "Canceled. \(title)" }
        public static var windowsNotFreed: String { Language.now == .pt ? "O Windows não foi liberado." : "Windows was not paused." }
        public static func arrivedAt(count: Int, computer: String) -> String {
            if count == 1 {
                Language.now == .pt ? "\(count) agente chegou no \(computer)." : "\(count) agent arrived on \(computer)."
            } else {
                Language.now == .pt ? "\(count) agentes chegaram no \(computer)." : "\(count) agents arrived on \(computer)."
            }
        }
        public static var freeingWindows: String {
            Language.now == .pt ? "Liberando o Windows: quem ficou lá é estacionado." : "Pausing all on Windows: whoever stayed there is paused."
        }
        public static var queued: String { Language.now == .pt ? "na fila" : "in line" }
        public static func goesBack(computer: String) -> String { Language.now == .pt ? "voltando pro \(computer)…" : "going back to \(computer)…" }
        public static var arrived: String { Language.now == .pt ? "chegou" : "arrived" }
        public static var didNotArrive: String { Language.now == .pt ? "não chegou" : "didn't arrive" }
        public static func didNotLeave(computer: String) -> String { Language.now == .pt ? "não saiu do \(computer)" : "didn't leave \(computer)" }
        public static var homeComesBack: String {
            Language.now == .pt
                ? "A ponte de casa volta sozinha quando os dois estiverem na mesma rede."
                : "The link over SSH comes back by itself when both are on the same network."
        }
        public static var cannotBring: String {
            Language.now == .pt
                ? "Não dá pra trazer os agentes agora. Eles continuam de onde pararam quando o Windows voltar."
                : "The agents can't move now. They pick up where they left off when Windows comes back."
        }
        public static var bringHelp: String {
            Language.now == .pt
                ? "Pede o Touch ID uma vez, traz esses agentes pro Mac, um de cada vez, e libera o Windows se todos chegarem"
                : "Asks for Touch ID once, moves these agents to your Mac one at a time, and pauses all on Windows if they all arrive"
        }
        public static var sendHelp: String {
            Language.now == .pt
                ? "Põe o Windows de volta ao trabalho, se ele estiver livre, e devolve esses agentes pra lá, um de cada vez"
                : "Resumes Windows if it is paused, and moves these agents back there one at a time"
        }
        public static func switchedOff(why: String) -> String {
            Language.now == .pt
                ? "Desligado: \(why). Liga em Ajustes → Ponte ao vivo (em teste)." : "Off: \(why). Turn it on in Settings → Live moves (in testing)."
        }
        public static var backToWindows: String { Language.now == .pt ? "Devolver ao Windows" : "Move back to Windows" }
        public static func askBack(agent: String) -> String { Language.now == .pt ? "Devolver o \(agent) ao Windows?" : "Move \(agent) back to Windows?" }
        public static func eitherWay(computer: String) -> String {
            Language.now == .pt
                ? "Traga os agentes do \(computer) pra cá, ou mande os daqui pra lá." : "Move the agents on \(computer) here, or move the ones here there."
        }
    }
}

extension Words {
    public enum Pausing {
        public static var ask: String { Language.now == .pt ? "Liberar o Windows?" : "Pause all on Windows?" }
        public static var now: String { Language.now == .pt ? "Liberar agora" : "Pause now" }
        public static var all: String { Language.now == .pt ? "Liberar o Windows" : "Pause all on Windows" }
        public static var only: String { Language.now == .pt ? "Só liberar o Windows" : "Just pause all on Windows" }
        public static var safely: String { Language.now == .pt ? "Estacionar quem está lá e liberar" : "Pause each one when it finishes" }
        public static var midway: String { Language.now == .pt ? "Liberar agora, parando no meio" : "Pause now, even mid-task" }
        public static var resume: String { Language.now == .pt ? "Religar o Windows" : "Resume all on Windows" }
        public static var short: String { Language.now == .pt ? "Agora" : "Now" }
        public static var help: String {
            Language.now == .pt
                ? "Estaciona os agentes do Windows onde estão, sem trazer ninguém, e deixa a memória dele livre"
                : "Pauses the agents on Windows where they are, without moving any, and frees its memory"
        }
        public static var resumeHelp: String {
            Language.now == .pt
                ? "Põe o Windows de volta ao trabalho: os agentes estacionados lá retomam de onde pararam"
                : "Resumes Windows: the agents paused there pick up where they left off"
        }
        public static var nowHelp: String {
            Language.now == .pt
                ? "Libera o Windows já: os agentes param no meio do que estiverem fazendo"
                : "Pauses all on Windows now: the agents stop in the middle of what they are doing"
        }
        public static var nobody: String {
            Language.now == .pt
                ? "Nenhum agente está rodando lá. A memória do Windows fica livre." : "No agent is running there. The memory on Windows is freed."
        }
        public static func stopsNow(count: Int) -> String {
            if count == 1 {
                Language.now == .pt
                    ? "\(count) agente fica estacionado agora: eles param no meio do que estiverem fazendo, e a memória do Windows fica livre já."
                    : "\(count) agent is paused now: it stops in the middle of what it is doing, and the memory on Windows is freed right away."
            } else {
                Language.now == .pt
                    ? "\(count) agentes ficam estacionados agora: eles param no meio do que estiverem fazendo, e a memória do Windows fica livre já."
                    : "\(count) agents are paused now: they stop in the middle of what they are doing, and the memory on Windows is freed right away."
            }
        }
        public static func waitsFirst(count: Int, minutes: String) -> String {
            if count == 1 {
                Language.now == .pt
                    ? "\(count) agente fica estacionado: eles esperam terminar o que estão fazendo (até \(minutes) min) e retomam quando o Windows voltar ao trabalho. Se alguém não terminar, a Bridge pergunta antes de parar."
                    : "\(count) agent is paused: it finishes what it is doing first (up to \(minutes) min) and picks up when you resume Windows. If it doesn't finish, Bridge asks before stopping it."
            } else {
                Language.now == .pt
                    ? "\(count) agentes ficam estacionados: eles esperam terminar o que estão fazendo (até \(minutes) min) e retomam quando o Windows voltar ao trabalho. Se alguém não terminar, a Bridge pergunta antes de parar."
                    : "\(count) agents are paused: they finish what they are doing first (up to \(minutes) min) and pick up when you resume Windows. If one doesn't finish, Bridge asks before stopping it."
            }
        }
    }
}

extension Words {
    public enum SameFolder {
        public static var title: String { Language.now == .pt ? "Há outro agente na mesma pasta" : "Another agent is in the same folder" }
        public static var sendAnyway: String { Language.now == .pt ? "Mandar mesmo assim" : "Move anyway" }
        public static var bringAnyway: String { Language.now == .pt ? "Trazer mesmo assim" : "Move anyway" }
        public static func staysOne(who: String, owners: String, computer: String) -> String {
            Language.now == .pt
                ? "\(who) também trabalha na pasta \(owners) e fica no \(computer)." : "\(who) also works in the folder of \(owners) and stays on \(computer)."
        }
        public static func staysMany(who: String, owners: String, computer: String) -> String {
            Language.now == .pt
                ? "\(who) também trabalham na pasta \(owners) e ficam no \(computer)." : "\(who) also work in the folder of \(owners) and stay on \(computer)."
        }
        public static func bothCome(agent: String) -> String {
            Language.now == .pt ? "As mudanças sem commit dos dois vêm com o \(agent)." : "The uncommitted changes of both come with \(agent)."
        }
        public static func allCome(agent: String) -> String {
            Language.now == .pt ? "As mudanças sem commit de todos vêm com o \(agent)." : "The uncommitted changes of all of them come with \(agent)."
        }
        public static func bothGo(agent: String) -> String {
            Language.now == .pt ? "As mudanças sem commit dos dois vão com o \(agent)." : "The uncommitted changes of both go with \(agent)."
        }
        public static func allGo(agent: String) -> String {
            Language.now == .pt ? "As mudanças sem commit de todos vão com o \(agent)." : "The uncommitted changes of all of them go with \(agent)."
        }
    }
}

extension Words {
    public enum MovedTogether {
        public static func onlyOne(agent: String, computer: String) -> String {
            Language.now == .pt ? "O \(agent) não chegou no \(computer)." : "\(agent) didn't arrive on \(computer)."
        }
        public static func nobody(computer: String) -> String { Language.now == .pt ? "Ninguém chegou no \(computer)." : "No agent arrived on \(computer)." }
        public static func some(count: Int, total: String, computer: String) -> String {
            if count == 1 {
                Language.now == .pt ? "Chegou \(count) de \(total) no \(computer)." : "\(count) of \(total) arrived on \(computer)."
            } else {
                Language.now == .pt ? "Chegaram \(count) de \(total) no \(computer)." : "\(count) of \(total) arrived on \(computer)."
            }
        }
        public static func already(computer: String, who: String) -> String {
            Language.now == .pt ? "Já no \(computer): \(who)." : "Already on \(computer): \(who)."
        }
        public static func failed(agent: String, why: String) -> String {
            Language.now == .pt ? "O \(agent) não chegou: \(why)" : "\(agent) didn't arrive: \(why)"
        }
        public static func stayedOne(who: String, computer: String) -> String {
            Language.now == .pt ? "\(who) não saiu do \(computer)." : "\(who) didn't leave \(computer)."
        }
        public static func stayedMany(who: String, computer: String) -> String {
            Language.now == .pt ? "\(who) não saíram do \(computer)." : "\(who) didn't leave \(computer)."
        }
    }
}

extension Words {
    public enum OnMac {
        public static var send: String { Language.now == .pt ? "Mandar pro Mac" : "Move to your Mac" }
        public static var stop: String { Language.now == .pt ? "Parar" : "Stop" }
        public static var pause: String { Language.now == .pt ? "Desligar tudo" : "Pause all" }
        public static var pauseNow: String { Language.now == .pt ? "Desligar agora, sem esperar" : "Pause now, without waiting" }
        public static var pauseAsk: String { Language.now == .pt ? "Desligar todos os agentes do Mac?" : "Pause all the agents on your Mac?" }
        public static var resume: String { Language.now == .pt ? "Religar o Mac" : "Resume all on your Mac" }
        public static var failed: String { Language.now == .pt ? "A ação no Mac não andou." : "The action on your Mac didn't go through." }
        public static var unknown: String {
            Language.now == .pt ? "O núcleo respondeu num formato que a tela não conhece." : "Bridge got an answer this screen can't read."
        }
        public static var refused: String {
            Language.now == .pt ? "Você recusou o pedido: nada mudou no Mac." : "You declined the request. Nothing changed on your Mac."
        }
        public static var expired: String {
            Language.now == .pt
                ? "O pedido venceu antes da aprovação: nada mudou no Mac." : "The request expired before it was approved. Nothing changed on your Mac."
        }
        public static var notOffered: String { Language.now == .pt ? "O Mac não oferece essa ação." : "Your Mac doesn't offer that action." }
        public static var unread: String {
            Language.now == .pt
                ? "O Mac respondeu num formato que esta Bridge não conhece, então não deu pra saber quem veio pra cá. Confira na aba Agentes."
                : "Your Mac answered in a format this Bridge can't read, so it's not clear which agents came here. Check the Agents tab."
        }
        public static func came(count: Int) -> String {
            if count == 1 {
                Language.now == .pt ? "Veio pra cá." : "It moved here."
            } else {
                Language.now == .pt ? "Os \(count) vieram pra cá." : "All \(count) moved here."
            }
        }
        public static var went: String { Language.now == .pt ? "Foi pro Mac." : "It moved to your Mac." }
        public static var stopped: String { Language.now == .pt ? "Parou no Mac." : "Stopped on your Mac." }
        public static var sent: String { Language.now == .pt ? "Mensagem enviada." : "Message sent." }
        public static var paused: String { Language.now == .pt ? "O Mac desligou tudo." : "Everything on your Mac is paused." }
        public static var pausedNow: String { Language.now == .pt ? "O Mac desligou tudo, sem esperar." : "Everything on your Mac was paused without waiting." }
        public static var resumed: String { Language.now == .pt ? "O Mac religou." : "Your Mac's agents resumed." }
        public static func andSeconds(minutes: String, seconds: String) -> String {
            Language.now == .pt ? "\(minutes) min e \(seconds) s" : "\(minutes) min \(seconds) s"
        }
        public static func background(count: Int) -> String {
            if count == 1 {
                Language.now == .pt
                    ? "O agente em segundo plano do Mac para, e volta de onde parou quando você religar."
                    : "The background agent on your Mac pauses, and picks up where it left off when you resume."
            } else {
                Language.now == .pt
                    ? "Os \(count) agentes em segundo plano do Mac param, e cada um volta de onde parou quando você religar."
                    : "The \(count) background agents on your Mac pause, and each one picks up where it left off when you resume."
            }
        }
        public static func inTerminal(count: Int) -> String {
            if count == 1 {
                Language.now == .pt ? "O aberto num terminal fica ligado." : "The one open in a terminal keeps running."
            } else {
                Language.now == .pt ? "Os \(count) abertos num terminal ficam ligados." : "The \(count) open in a terminal keep running."
            }
        }
        public static var someTime: String { Language.now == .pt ? "um tempo" : "some time" }
        public static func upTo(time: String) -> String { Language.now == .pt ? "até \(time)" : "up to \(time)" }
        public static func midTask(time: String) -> String {
            Language.now == .pt
                ? "Quem está no meio de um turno tem \(time) pra terminar; se alguém não terminar, ninguém para, e a Bridge pergunta o que fazer. Com \"agora\", todos param na hora."
                : "An agent in the middle of a task gets \(time) to finish. If one doesn't finish, none of them pauses, and Bridge asks what to do. With “now”, they all pause right away."
        }
        public static func notTried(count: Int) -> String {
            if count == 1 {
                Language.now == .pt ? "\(count) não foi tentado e continua no Mac." : "\(count) wasn't tried and is still on your Mac."
            } else {
                Language.now == .pt ? "\(count) não foram tentados e continuam no Mac." : "\(count) weren't tried and are still on your Mac."
            }
        }
        public static func someCame(done: String, asked: String) -> String {
            Language.now == .pt ? "\(done) de \(asked) vieram pra cá." : "\(done) of \(asked) moved here."
        }
        public static func place(at: String, total: String) -> String { Language.now == .pt ? "\(at) de \(total)" : "\(at) of \(total)" }
        public static var notLinked: String {
            Language.now == .pt
                ? "Os agentes do Mac aparecem aqui quando as duas Bridges estiverem ligadas."
                : "Your Mac's agents show up here once the two computers are linked."
        }
    }
}

extension Words {
    public enum Starting {
        public static var button: String { Language.now == .pt ? "Agente" : "Agent" }
        public static var title: String { Language.now == .pt ? "Novo agente no Mac" : "New agent on your Mac" }
        public static var lead: String {
            Language.now == .pt
                ? "Abre em segundo plano no Mac, com um preset que o Mac deixa abrir de fora."
                : "Starts in the background on your Mac, with a preset your Mac allows from another computer."
        }
        public static var preset: String { Language.now == .pt ? "Preset" : "Preset" }
        public static var folder: String { Language.now == .pt ? "Pasta" : "Folder" }
        public static func standard(folder: String) -> String { Language.now == .pt ? "Pasta padrão (\(folder))" : "Default folder (\(folder))" }
        public static var name: String { Language.now == .pt ? "Nome" : "Name" }
        public static var nameHint: String { Language.now == .pt ? "automático" : "automatic" }
        public static var message: String { Language.now == .pt ? "Mensagem inicial" : "First message" }
        public static var messageNote: String {
            Language.now == .pt ? "Opcional. Vazia, o agente abre e espera." : "Optional. If empty, the agent starts and waits."
        }
        public static var open: String { Language.now == .pt ? "Abrir" : "Start" }
        public static var badName: String {
            Language.now == .pt
                ? "O nome usa só letras, números, ponto, hífen e sublinhado, até 64, e não começa com - nem com ponto."
                : "Use only letters, numbers, dots, hyphens and underscores, up to 64, and don't start with - or a dot."
        }
        public static var failed: String {
            Language.now == .pt ? "A Bridge não conseguiu pedir o agente ao Mac." : "Bridge couldn't ask your Mac for the agent."
        }
    }
}
