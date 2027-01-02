extension Words {
    public enum LinkLines {
        public static var sessionsUnread: String { Language.now == .pt ? "Não consegui ler os agentes do Mac." : "The agents on your Mac couldn't be read." }
        public static var historyUnread: String {
            Language.now == .pt ? "Não consegui ler parte do histórico do Mac." : "Part of the history on your Mac couldn't be read."
        }
        public static var warningsOnMac: String {
            Language.now == .pt ? "Ficaram avisos no Mac: abra a Ponte lá." : "There are notices on your Mac: open Computers there."
        }
        public static var tooLong: String { Language.now == .pt ? "A linha passou de 64 KiB." : "The line is over 64 KiB." }
        public static var notALine: String { Language.now == .pt ? "A linha não é uma mensagem do elo." : "The line isn't a message of this link." }
        public static var badID: String {
            Language.now == .pt ? "O id do pedido não tem uma forma que o Mac aceite." : "The request's ID isn't in a form your Mac accepts."
        }
        public static var badArgs: String {
            Language.now == .pt ? "Os dados do pedido não têm a forma dessa ação." : "The request's data doesn't fit this action."
        }
        public static var unknown: String { Language.now == .pt ? "Essa ação não existe no elo." : "This action doesn't exist on this link." }
        public static var notServed: String { Language.now == .pt ? "Este Mac ainda não atende essa ação." : "This Mac can't do this action yet." }
        public static var noApproval: String {
            Language.now == .pt
                ? "Essa ação muda o Mac e precisa da aprovação pelo Windows Hello." : "This action changes your Mac and needs approval with Windows Hello."
        }
        public static var approvalOnRead: String { Language.now == .pt ? "Uma leitura não leva aprovação." : "A read takes no approval." }
        public static var notGreeted: String { Language.now == .pt ? "Falta a apresentação do Windows." : "Windows hasn't introduced itself yet." }
        public static var tooMany: String {
            Language.now == .pt
                ? "O Mac já tem 8 pedidos na fila. Tente de novo daqui a pouco." : "Your Mac already has 8 requests waiting. Try again in a moment."
        }
        public static var noKey: String {
            Language.now == .pt ? "Nenhuma chave do Windows Hello está registrada neste Mac." : "No Windows Hello key is registered on this Mac."
        }
        public static var badApproval: String {
            Language.now == .pt
                ? "A aprovação não confere: assinatura, chave ou nonce (vencido, já usado ou de outro pedido)."
                : "The approval doesn't check out: signature, key or nonce (expired, already used or from another request)."
        }
        public static var badKey: String {
            Language.now == .pt ? "A chave tem que ser RSA de 2048 a 4096 bits, em SPKI DER." : "The key has to be RSA, 2048 to 4096 bits, in SPKI DER."
        }
        public static var pairClash: String {
            Language.now == .pt
                ? "Chegaram dois pedidos de registro ao mesmo tempo. Nenhum foi aceito: peça de novo na Bridge do Windows."
                : "Two registration requests arrived at the same time. Neither was approved: ask again in Bridge on Windows."
        }
        public static func keyNotSaved(why: String) -> String {
            Language.now == .pt ? "Não consegui gravar a chave (\(why))." : "Bridge couldn't save the key (\(why))."
        }
        public static var oldWindows: String {
            Language.now == .pt
                ? "A Bridge do Windows está desatualizada. Atualize lá pra abrir um agente neste Mac."
                : "Bridge on Windows is out of date. Update it there to start an agent on this Mac."
        }
    }
}

extension Words {
    public enum LinkMoves {
        public static var nobodyToPause: String {
            Language.now == .pt ? "Não há agente rodando no Mac pra desligar." : "No agent is running on your Mac to pause."
        }
        public static var nobodyToResume: String {
            Language.now == .pt ? "Não há agente desligado no Mac pra religar." : "No agent is paused on your Mac to resume."
        }
        public static func locked(why: String) -> String { Language.now == .pt ? "A Ponte está travada: \(why)." : "Moving is locked: \(why)." }
        public static var untested: String {
            Language.now == .pt ? "a travessia ainda não foi testada com o Windows de verdade" : "moving hasn't been tested with the real Windows yet"
        }
        public static func goesToWindows(agent: String, project: String) -> String {
            Language.now == .pt ? "\(agent) (\(project)) vai do Mac pro Windows." : "\(agent) (\(project)) moves from your Mac to Windows."
        }
        public static func goesToMac(agent: String, project: String) -> String {
            Language.now == .pt ? "\(agent) (\(project)) vai do Windows pro Mac." : "\(agent) (\(project)) moves from Windows to your Mac."
        }
        public static var filesOnMac: String {
            Language.now == .pt ? " Só a conversa: os arquivos ficam no Mac." : " Only the conversation: the files stay on your Mac."
        }
        public static var filesOnWindows: String {
            Language.now == .pt ? " Só a conversa: os arquivos ficam no Windows." : " Only the conversation: the files stay on Windows."
        }
        public static func inBatch(at: String, all: String, why: String) -> String {
            Language.now == .pt ? "Agente \(at) de \(all): \(why)" : "Agent \(at) of \(all): \(why)"
        }
        public static var stayUnread: String {
            Language.now == .pt
                ? "Não consegui ler a lista \"nunca sai daqui\": ninguém muda de computador até ela voltar."
                : "The “Never leaves this computer” list couldn't be read: no agent moves until it's back."
        }
        public static func staysThere(agent: String) -> String {
            Language.now == .pt
                ? "O \(agent) trabalha numa pasta marcada como \"nunca sai daqui\" no Mac: nem os arquivos nem a conversa dele vão pro Windows."
                : "\(agent) works in a folder marked “Never leaves this computer” on your Mac: neither its files nor its conversation go to Windows."
        }
        public static var notOnWindows: String { Language.now == .pt ? "Esse agente não está no Windows agora." : "That agent isn't on Windows now." }
        public static var notOnMac: String { Language.now == .pt ? "Esse agente não está no Mac agora." : "That agent isn't on your Mac now." }
        public static func notBack(agent: String) -> String { Language.now == .pt ? "\(agent) não voltou." : "\(agent) didn't come back." }
        public static var notAllBack: String { Language.now == .pt ? "Não consegui religar tudo no Mac." : "Not everything on your Mac could be resumed." }
        public static var holdMoving: String {
            Language.now == .pt
                ? "os agentes estão mudando de computador, desligando ou religando. Espera terminar e manda de novo."
                : "the agents are moving, pausing or resuming. Wait for that to finish and send it again."
        }
        public static func holdUnread(button: String) -> String {
            Language.now == .pt ? "não consegui ler quem o \"\(button)\" guardou." : "Bridge couldn't read which agents “\(button)” kept."
        }
        public static func holdKept(button: String) -> String {
            Language.now == .pt ? "o \"\(button)\" guardou esse agente. Religa antes de mandar." : "“\(button)” paused this agent. Resume it before sending."
        }
        public static var windowsPauses: String {
            Language.now == .pt
                ? "O Windows está estacionando os agentes do Mac. Os botões voltam quando ele terminar."
                : "Windows is pausing the agents on this Mac. The buttons come back when it finishes."
        }
        public static var windowsResumes: String {
            Language.now == .pt
                ? "O Windows está retomando os agentes do Mac. Os botões voltam quando ele terminar."
                : "Windows is resuming the agents on this Mac. The buttons come back when it finishes."
        }
        public static var windowsTakes: String {
            Language.now == .pt
                ? "O Windows está levando um agente do Mac pra lá. Os botões voltam quando ele terminar."
                : "Windows is moving an agent there from this Mac. The buttons come back when it finishes."
        }
        public static var windowsSends: String {
            Language.now == .pt
                ? "O Windows está mandando um agente pra cá. Os botões voltam quando ele terminar."
                : "Windows is moving an agent here. The buttons come back when it finishes."
        }
        public static var working: String { Language.now == .pt ? "trabalhando" : "working" }
        public static var pausing: String { Language.now == .pt ? "desligando os agentes" : "pausing the agents" }
        public static func waitsFor(agent: String) -> String {
            Language.now == .pt ? "esperando o turno de \(agent)" : "waiting for \(agent) to finish its turn"
        }
        public static func waitsForMany(total: String) -> String {
            Language.now == .pt ? "esperando o turno de \(total) agentes" : "waiting for \(total) agents to finish their turns"
        }
        public static func stopped(agent: String) -> String { Language.now == .pt ? "\(agent) parou" : "\(agent) stopped" }
        public static func stillRuns(agent: String) -> String {
            Language.now == .pt ? "\(agent) continua rodando no Mac." : "\(agent) is still running on your Mac."
        }
        public static func refused(look: String) -> String {
            Language.now == .pt ? "O Mac não deixou essa travessia. \(look)" : "Your Mac didn't allow this move. \(look)"
        }
        public static var untrusted: String {
            Language.now == .pt
                ? "O Claude do Mac ainda não confia na pasta padrão do Mac. No Mac, abra um agente nela uma vez e diga que confia."
                : "Claude Code on your Mac doesn't trust the default folder there yet. On your Mac, start an agent in it once and say you trust it."
        }
        public static var untrustedOr: String {
            Language.now == .pt
                ? "O Claude do Mac ainda não confia na pasta padrão do Mac. No Mac, abra um agente nela uma vez e diga que confia, ou traga este pela Bridge do Mac."
                : "Claude Code on your Mac doesn't trust the default folder there yet. On your Mac, start an agent in it once and say you trust it, or move this one from Bridge on your Mac."
        }
        public static func stepFailed(step: String, look: String) -> String {
            Language.now == .pt ? "\(step): não deu certo no Mac. \(look)" : "\(step): it didn't work on your Mac. \(look)"
        }
        public static var canceled: String { Language.now == .pt ? "A travessia foi cancelada." : "The move was canceled." }
        public static func pausesNow(count: Int) -> String {
            if count == 1 {
                Language.now == .pt
                    ? "Desligar agora no Mac: \(count) agente param já, sem esperar um ponto seguro."
                    : "Pause all on your Mac now: \(count) agent stops right away, without waiting for a safe point."
            } else {
                Language.now == .pt
                    ? "Desligar agora no Mac: \(count) agentes param já, sem esperar um ponto seguro."
                    : "Pause all on your Mac now: \(count) agents stop right away, without waiting for a safe point."
            }
        }
        public static func pauses(count: Int) -> String {
            if count == 1 {
                Language.now == .pt
                    ? "Desligar tudo no Mac: \(count) agente param num ponto seguro." : "Pause all on your Mac: \(count) agent stops at a safe point."
            } else {
                Language.now == .pt
                    ? "Desligar tudo no Mac: \(count) agentes param num ponto seguro." : "Pause all on your Mac: \(count) agents stop at a safe point."
            }
        }
        public static func resumes(count: Int) -> String {
            if count == 1 {
                Language.now == .pt
                    ? "Religar o Mac: \(count) agente voltam de onde pararam." : "Resume all on your Mac: \(count) agent picks up where it left off."
            } else {
                Language.now == .pt
                    ? "Religar o Mac: \(count) agentes voltam de onde pararam." : "Resume all on your Mac: \(count) agents pick up where they left off."
            }
        }
    }
}

extension Words {
    public enum LinkSessions {
        public static var unknownPreset: String { Language.now == .pt ? "Esse preset não existe neste Mac." : "This preset doesn't exist on this Mac." }
        public static var presetClosed: String {
            Language.now == .pt ? "Esse preset não pode ser aberto pelo Windows." : "This preset can't be started from Windows."
        }
        public static var projectOutside: String {
            Language.now == .pt ? "Esse projeto não está nas Pastas dos projetos do Mac." : "This project isn't in the Project folders on your Mac."
        }
        public static var standardMoved: String {
            Language.now == .pt
                ? "A pasta padrão do Mac mudou depois do pedido. Peça de novo." : "The default folder on your Mac changed after the request. Ask again."
        }
        public static var standardGone: String {
            Language.now == .pt
                ? "A pasta padrão do Mac não existe mais. Troque nos Ajustes de lá."
                : "The default folder on your Mac no longer exists. Change it in Settings there."
        }
        public static var standardUnread: String {
            Language.now == .pt
                ? "O Mac não conseguiu ler ou criar a pasta padrão dele. Veja nos Ajustes de lá."
                : "Your Mac couldn't read or create its default folder. Check Settings there."
        }
        public static var noSession: String { Language.now == .pt ? "Esse agente não está na lista do Mac." : "This agent isn't in the list on your Mac." }
        public static var notBackground: String {
            Language.now == .pt ? "Pelo Windows só dá pra parar um agente em segundo plano." : "From Windows, only a background agent can be stopped."
        }
        public static var needsPerson: String {
            Language.now == .pt ? "Esse agente precisa de você no Mac pra aceitar o aviso." : "This agent needs you on your Mac to accept the warning."
        }
        public static var listUnread: String {
            Language.now == .pt
                ? "Não consegui conferir os agentes que já rodam no Mac, então não abri nada."
                : "The agents already running on your Mac couldn't be checked, so nothing was started."
        }
        public static func nameTaken(name: String) -> String {
            Language.now == .pt ? "Já existe um agente rodando com o nome \(name) no Mac." : "An agent named \(name) is already running on your Mac."
        }
        public static var start: String { Language.now == .pt ? "Abrir um agente no Mac" : "Start an agent on your Mac" }
        public static func preset(name: String) -> String { Language.now == .pt ? "Preset: \(name)" : "Preset: \(name)" }
        public static func named(name: String) -> String { Language.now == .pt ? "Nome: \(name)" : "Name: \(name)" }
        public static func withMessage(total: String) -> String {
            Language.now == .pt ? "Com mensagem inicial, de \(total) caracteres" : "With a first message of \(total) characters"
        }
        public static var withoutMessage: String {
            Language.now == .pt ? "Sem mensagem inicial: o agente abre e espera" : "Without a first message: the agent starts and waits"
        }
        public static func standardFolder(folder: String) -> String {
            Language.now == .pt ? "Pasta padrão do Mac: \(folder)" : "Default folder on your Mac: \(folder)"
        }
        public static func projectFolder(project: String) -> String { Language.now == .pt ? "Pasta do projeto: \(project)" : "Project folder: \(project)" }
        public static func stop(name: String) -> String { Language.now == .pt ? "Parar o agente \(name) no Mac" : "Stop agent \(name) on your Mac" }
        public static func remove(name: String) -> String {
            Language.now == .pt ? "Tirar da lista o agente \(name) no Mac" : "Remove agent \(name) from the list on your Mac"
        }
        public static func folder(folder: String) -> String { Language.now == .pt ? "Pasta: \(folder)" : "Folder: \(folder)" }
        public static var agentChanged: String {
            Language.now == .pt ? "O agente mudou depois do pedido. Peça de novo." : "The agent changed after the request. Ask again."
        }
        public static var notForMessages: String {
            Language.now == .pt
                ? "Pelo Windows só dá pra mandar mensagem a um agente em segundo plano." : "From Windows, only a background agent can get a message."
        }
        public static var skips: String { Language.now == .pt ? " (age sem pedir confirmação)" : " (works without asking for confirmation)" }
        public static var reads: String {
            Language.now == .pt
                ? " (abre sem pedir qualquer arquivo da sua pasta de usuário no Mac, chaves também)"
                : " (opens any file in your home folder on your Mac without asking, keys too)"
        }
        public static var skipsAlone: String { Language.now == .pt ? "Age sem pedir confirmação" : "Works without asking for confirmation" }
        public static var asksAlone: String { Language.now == .pt ? "Abriu sem o ⚡" : "Started without ⚡" }
        public static var unknownPower: String {
            Language.now == .pt ? "Não sei se ele pede confirmação antes de agir" : "It isn't known whether it asks for confirmation before acting"
        }
        public static func notNow(why: String) -> String { Language.now == .pt ? "Agora não dá: \(why)" : "Not possible now: \(why)" }
        public static func message(name: String) -> String {
            Language.now == .pt ? "Enviar uma mensagem ao agente \(name) no Mac" : "Send a message to agent \(name) on your Mac"
        }
        public static func messageSize(total: String) -> String { Language.now == .pt ? "Mensagem de \(total) caracteres" : "Message of \(total) characters" }
        public static var notStarted: String {
            Language.now == .pt ? "O Claude Code não abriu o agente no Mac." : "Claude Code didn't start the agent on your Mac."
        }
        public static func removed(name: String) -> String {
            Language.now == .pt ? "O agente \(name) saiu da lista do Mac." : "Agent \(name) is off the list on your Mac."
        }
        public static func stoppedButListed(name: String) -> String {
            Language.now == .pt ? "O agente \(name) parou, mas continua na lista do Mac." : "Agent \(name) stopped, but it's still in the list on your Mac."
        }
        public static func notStopped(name: String) -> String {
            Language.now == .pt ? "Não parei o agente \(name) no Mac." : "Agent \(name) wasn't stopped on your Mac."
        }
        public static func projectGone(project: String) -> String {
            Language.now == .pt ? "A pasta do projeto \(project) não existe no Mac." : "The folder of project \(project) doesn't exist on your Mac."
        }
        public static func startedNote(name: String, note: String) -> String {
            Language.now == .pt ? "O agente \(name) abriu no Mac. \(note)" : "Agent \(name) started on your Mac. \(note)"
        }
    }
}

extension Words {
    public enum LinkState {
        public static var off: String { Language.now == .pt ? "Desligado: o Mac não abre a conexão." : "Off: your Mac doesn't open the connection." }
        public static var connecting: String { Language.now == .pt ? "Abrindo a conexão com o Windows…" : "Opening the connection to Windows…" }
        public static var waiting: String {
            Language.now == .pt ? "Conectado ao Windows. Esperando a Bridge de lá abrir." : "Connected to Windows. Waiting for Bridge to open there."
        }
        public static func linked(version: String) -> String {
            Language.now == .pt ? "Ligado à Bridge do Windows (\(version))." : "Linked to Bridge on Windows (\(version))."
        }
        public static func retrying(seconds: String) -> String {
            Language.now == .pt ? "O Windows não respondeu. Tento de novo em \(seconds) s." : "Windows didn't answer. Trying again in \(seconds) s."
        }
    }
}
