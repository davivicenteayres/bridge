extension Words {
    public enum AgentList {
        public static var title: String { Language.now == .pt ? "Agentes" : "Agents" }
        public static var looking: String { Language.now == .pt ? "Procurando os agentes…" : "Looking for the agents…" }
        public static var lookingShort: String { Language.now == .pt ? "procurando…" : "looking…" }
        public static func agents(count: Int) -> String {
            if count == 1 { Language.now == .pt ? "\(count) agente" : "\(count) agent" } else { Language.now == .pt ? "\(count) agentes" : "\(count) agents" }
        }
        public static var noAgents: String { Language.now == .pt ? "nenhum agente" : "no agents" }
        public static func agentsOn(count: Int, there: String) -> String {
            if count == 1 {
                Language.now == .pt ? "\(count) agente no \(there)." : "\(count) agent on \(there)."
            } else {
                Language.now == .pt ? "\(count) agentes no \(there)." : "\(count) agents on \(there)."
            }
        }
        public static func agentsOnBoth(count: Int, here: String, others: String, there: String) -> String {
            if count == 1 {
                Language.now == .pt ? "\(count) agente no \(here), \(others) no \(there)." : "\(count) agent on \(here), \(others) on \(there)."
            } else {
                Language.now == .pt ? "\(count) agentes no \(here), \(others) no \(there)." : "\(count) agents on \(here), \(others) on \(there)."
            }
        }
        public static func withTerminal(agents: String, open: String) -> String {
            Language.now == .pt ? "\(agents) · \(open) num terminal" : "\(agents) · \(open) in a terminal"
        }
        public static var newAgent: String { Language.now == .pt ? "Agente" : "Agent" }
        public static var background: String { Language.now == .pt ? "Em segundo plano" : "In the background" }
        public static var inTerminal: String { Language.now == .pt ? "Abertos num terminal" : "Open in a terminal" }
        public static var close: String { Language.now == .pt ? "Fechar" : "Close" }
        public static var cancel: String { Language.now == .pt ? "Cancelar" : "Cancel" }
        public static var openInTerminal: String { Language.now == .pt ? "Abrir no terminal" : "Open in terminal" }
        public static var goToTerminal: String { Language.now == .pt ? "Ir pro terminal" : "Go to terminal" }
        public static var copyFolder: String { Language.now == .pt ? "Copiar a pasta" : "Copy the folder" }
        public static var copyConversation: String { Language.now == .pt ? "Copiar o id da conversa" : "Copy the conversation ID" }
        public static var copyResume: String { Language.now == .pt ? "Copiar comando de retomar" : "Copy the resume command" }
        public static var runningFor: String { Language.now == .pt ? "Há quanto tempo este agente está rodando" : "How long this agent has been running" }
        public static var noKnownId: String {
            Language.now == .pt ? "Este agente não tem um id que a Bridge reconheça." : "This agent has no ID that Bridge recognizes."
        }
    }
}

extension Words {
    public enum AgentStates {
        public static var ready: String { Language.now == .pt ? "pronto" : "ready" }
        public static var working: String { Language.now == .pt ? "trabalhando" : "working" }
        public static var waiting: String { Language.now == .pt ? "esperando" : "waiting" }
        public static var needsYou: String { Language.now == .pt ? "precisa de você" : "needs you" }
        public static var leftWaiting: String { Language.now == .pt ? "precisa de você · não está rodando" : "needs you · not running" }
        public static var asleep: String { Language.now == .pt ? "dormindo" : "asleep" }
        public static var stopped: String { Language.now == .pt ? "parado" : "stopped" }
        public static var failed: String { Language.now == .pt ? "falhou" : "failed" }
        public static var unknown: String { Language.now == .pt ? "sem estado" : "no status" }
        public static var readyHint: String { Language.now == .pt ? "Aberto, esperando a primeira mensagem." : "Open, waiting for the first message." }
        public static var leftWaitingHint: String {
            Language.now == .pt
                ? "Esperava uma resposta sua, e o processo dele já não está rodando. Retome para continuar a mesma conversa."
                : "It was waiting for your answer, and its process is no longer running. Resume it to continue the same conversation."
        }
    }
}

extension Words {
    public enum MacAgentStates {
        public static var working: String { Language.now == .pt ? "Está no meio de um turno." : "In the middle of a turn." }
        public static var waiting: String {
            Language.now == .pt ? "Terminou o turno e espera a próxima mensagem." : "Finished its turn and is waiting for the next message."
        }
        public static var needsYou: String {
            Language.now == .pt
                ? "Parou numa pergunta ou num pedido de permissão. Abra o agente pra responder."
                : "Stopped at a question or a permission request. Open the agent to answer."
        }
        public static var asleep: String {
            Language.now == .pt
                ? "Ficou parado e o Claude Code encerrou o processo pra poupar o computador. Ele volta de onde parou quando alguém abre ou responde."
                : "It was idle, so Claude Code ended the process to save resources. It picks up where it left off when someone opens it or answers."
        }
        public static var stopped: String { Language.now == .pt ? "Foi parado. A conversa está guardada." : "It was stopped. The conversation is saved." }
        public static var failed: String {
            Language.now == .pt ? "O processo caiu. A conversa está guardada." : "The process crashed. The conversation is saved."
        }
        public static var unknown: String {
            Language.now == .pt ? "O Claude Code não disse o estado deste agente." : "Claude Code didn't give this agent's status."
        }
    }
}

extension Words {
    public enum MacAgentList {
        public static var lookingHere: String { Language.now == .pt ? "Procurando os agentes deste Mac…" : "Looking for the agents on this Mac…" }
        public static var noneHere: String { Language.now == .pt ? "Nenhum agente em segundo plano aqui." : "No agents in the background here." }
        public static var noneOnWindows: String {
            Language.now == .pt ? "Nenhum agente em segundo plano no Windows." : "No agents in the background on Windows."
        }
        public static var windowsFree: String { Language.now == .pt ? "livre pra você" : "all paused" }
        public static var windowsSilent: String { Language.now == .pt ? "sem resposta" : "not responding" }
        public static var windowsIsFree: String {
            Language.now == .pt
                ? "O Windows está livre. Os agentes de lá estão estacionados e continuam de onde pararam quando ele voltar ao trabalho."
                : "Everything on Windows is paused. Its agents pick up where they left off when you resume it."
        }
        public static var windowsIsSilent: String {
            Language.now == .pt
                ? "O Windows não responde. Ele pode estar desligado, dormindo ou fora da rede."
                : "Windows isn't responding. It may be off, asleep or off the network."
        }
        public static var windowsNotYet: String { Language.now == .pt ? "Esperando o Windows responder…" : "Waiting for Windows to respond…" }
        public static var youAreHere: String { Language.now == .pt ? "você está aqui" : "you are here" }
        public static func newOn(there: String) -> String { Language.now == .pt ? "Novo agente no \(there)" : "New agent on \(there)" }
        public static func newOnHelp(there: String) -> String {
            Language.now == .pt
                ? "Abre um agente em segundo plano no \(there), a partir de um preset, sem janela"
                : "Starts an agent in the background on \(there), from a preset, with no window"
        }
        public static var inTerminalHelp: String {
            Language.now == .pt
                ? "Agentes abertos numa janela de terminal. O botão de terminal leva até a aba deles. O \"Desligar tudo\" não mexe neles."
                : "Agents open in a terminal window. The terminal button takes you to their tab. “Pause all” leaves them alone."
        }
        public static var others: String { Language.now == .pt ? "Outros agentes" : "Other agents" }
        public static var copyCommand: String { Language.now == .pt ? "Copiar comando" : "Copy command" }
        public static var copyOpenCommand: String { Language.now == .pt ? "Copiar o comando que abre o agente" : "Copy the command that opens the agent" }
        public static var opensHelp: String {
            Language.now == .pt
                ? "Abre o agente no terminal padrão. Fechar o terminal não fecha o agente."
                : "Opens the agent in the default terminal. Closing the terminal doesn't close the agent."
        }
        public static var copiesHelp: String {
            Language.now == .pt ? "Copia o claude attach pra colar no terminal do Windows" : "Copies claude attach to paste in the terminal on Windows"
        }
        public static var goesHelp: String {
            Language.now == .pt
                ? "Traz pra frente a janela e a aba do terminal onde esse agente roda" : "Brings forward the terminal window and tab where this agent runs"
        }
        public static func agentId(id: String) -> String { Language.now == .pt ? "Agente \(id)" : "Agent \(id)" }
        public static func openOne(name: String) -> String { Language.now == .pt ? "Abrir o agente \(name) no terminal" : "Open agent \(name) in the terminal" }
        public static func copyOne(name: String) -> String {
            Language.now == .pt ? "Copiar o comando que abre o agente \(name) no Windows" : "Copy the command that opens agent \(name) on Windows"
        }
        public static func opensOneHelp(id: String) -> String {
            Language.now == .pt
                ? "Abre o agente no terminal padrão deste Mac (claude attach \(id)). Fechar a janela não fecha o agente."
                : "Opens the agent in this Mac's default terminal (claude attach \(id)). Closing the window doesn't close the agent."
        }
        public static func copiesOneHelp(id: String) -> String {
            Language.now == .pt
                ? "Copia o comando claude attach \(id), pra você colar no terminal do Windows."
                : "Copies the command claude attach \(id), for you to paste in the terminal on Windows."
        }
        public static var stopHelp: String {
            Language.now == .pt
                ? "Para o agente e tira da lista. A conversa fica guardada." : "Stops the agent and removes it from the list. The conversation stays saved."
        }
        public static var removeHelp: String {
            Language.now == .pt
                ? "Tira da lista o agente que não roda mais. A conversa fica guardada."
                : "Removes from the list an agent that no longer runs. The conversation stays saved."
        }
    }
}

extension Words {
    public enum WindowsAgentList {
        public static var lookingHere: String { Language.now == .pt ? "Olhando os agentes…" : "Checking the agents…" }
        public static var noneHere: String { Language.now == .pt ? "Nenhum agente aqui." : "No agents here." }
        public static func noneOn(there: String) -> String { Language.now == .pt ? "Nenhum agente no \(there)." : "No agents on \(there)." }
        public static func showsWhenLinked(there: String) -> String {
            Language.now == .pt
                ? "Os agentes do \(there) aparecem aqui quando as duas Bridges estiverem ligadas."
                : "The agents on \(there) show here when the two computers are linked."
        }
        public static func moreFor(name: String) -> String { Language.now == .pt ? "Mais opções do agente \(name)" : "More options for agent \(name)" }
        public static var inTerminal: String { Language.now == .pt ? "no terminal" : "in terminal" }
        public static var parked: String { Language.now == .pt ? "estacionado" : "paused" }
        public static var resume: String { Language.now == .pt ? "Retomar" : "Resume" }
        public static func resumeOne(name: String) -> String { Language.now == .pt ? "Retomar o agente \(name)" : "Resume agent \(name)" }
        public static func openOne(name: String, there: String) -> String {
            Language.now == .pt ? "Abrir o agente \(name) no terminal do \(there)" : "Open agent \(name) in the terminal on \(there)"
        }
        public static func goToOne(name: String, there: String) -> String {
            Language.now == .pt ? "Ir pro terminal do agente \(name) no \(there)" : "Go to the terminal of agent \(name) on \(there)"
        }
        public static func sendToMac(name: String) -> String { Language.now == .pt ? "Mandar o agente \(name) pro Mac" : "Move agent \(name) to your Mac" }
        public static func stopOn(name: String, there: String) -> String {
            Language.now == .pt ? "Parar o agente \(name) no \(there)" : "Stop agent \(name) on \(there)"
        }
        public static var copyOpen: String { Language.now == .pt ? "Copiar comando de abrir" : "Copy the open command" }
        public static var resumed: String { Language.now == .pt ? "Retomado." : "Resumed." }
        public static func copied(text: String) -> String { Language.now == .pt ? "Copiado: \(text)" : "Copied: \(text)" }
        public static var notCopied: String { Language.now == .pt ? "Não consegui copiar." : "Bridge couldn't copy it." }
        public static var noCore: String {
            Language.now == .pt
                ? "A Bridge não conseguiu falar com o núcleo. Feche e abra de novo." : "Bridge couldn't reach its core. Close it and open it again."
        }
        public static var strangeCore: String {
            Language.now == .pt ? "O núcleo respondeu num formato que a tela não conhece." : "The core answered in a format this screen doesn't know."
        }
        public static var noRole: String { Language.now == .pt ? "Sem papel" : "No role" }
        public static var resting: String { Language.now == .pt ? "descansando" : "resting" }
        public static var crossing: String { Language.now == .pt ? "atravessando…" : "moving…" }
    }
}

extension Words {
    public enum EndAgent {
        public static var stop: String { Language.now == .pt ? "Parar" : "Stop" }
        public static var remove: String { Language.now == .pt ? "Tirar da lista" : "Remove from list" }
        public static func stopOne(name: String) -> String { Language.now == .pt ? "Parar o agente \(name)" : "Stop agent \(name)" }
        public static func removeOne(name: String) -> String { Language.now == .pt ? "Tirar da lista o agente \(name)" : "Remove agent \(name) from the list" }
        public static func asksStop(name: String) -> String { Language.now == .pt ? "Parar o agente \(name)?" : "Stop agent \(name)?" }
        public static func asksRemove(name: String) -> String {
            Language.now == .pt ? "Tirar da lista o agente \(name)?" : "Remove agent \(name) from the list?"
        }
        public static func stops(there: String) -> String {
            Language.now == .pt ? "O agente para no \(there) e sai da lista." : "The agent stops on \(there) and leaves the list."
        }
        public static func notRunning(there: String) -> String {
            Language.now == .pt
                ? "O agente não está mais rodando no \(there). Ele sai da lista." : "The agent is no longer running on \(there). It leaves the list."
        }
        public static var conversationKept: String {
            Language.now == .pt
                ? "A conversa fica guardada: dá pra voltar a ela com claude --resume."
                : "The conversation stays saved: you can return to it with claude --resume."
        }
        public static var worktreeStays: String {
            Language.now == .pt
                ? "Se ele trabalha num worktree do Claude, continua na lista, parado, pra não perder o que está lá."
                : "If it works in a Claude Code worktree, it stays in the list, stopped, so nothing there is lost."
        }
        public static func left(name: String, there: String) -> String {
            Language.now == .pt ? "O agente \(name) saiu da lista do \(there)." : "Agent \(name) left the list on \(there)."
        }
        public static func stoppedButListed(name: String, why: String) -> String {
            Language.now == .pt ? "O agente \(name) parou, mas continua na lista: \(why)" : "Agent \(name) stopped, but is still in the list: \(why)"
        }
        public static func notStopped(name: String, why: String) -> String {
            Language.now == .pt ? "Não parei o agente \(name): \(why)" : "Bridge didn't stop agent \(name): \(why)"
        }
        public static var noKnownId: String {
            Language.now == .pt ? "Esse agente não tem um id que a Bridge reconheça." : "That agent has no ID that Bridge recognizes."
        }
    }
}

extension Words {
    public enum EndAgentOnMac {
        public static var noId: String { Language.now == .pt ? "sem id" : "no ID" }
        public static var removing: String { Language.now == .pt ? "Tirar o agente da lista" : "Removing the agent from the list" }
    }
}

extension Words {
    public enum EndAgentOnWindows {
        public static func notRemoved(name: String, why: String) -> String {
            Language.now == .pt ? "Não tirei o agente \(name) da lista: \(why)" : "Bridge didn't remove agent \(name) from the list: \(why)"
        }
    }
}

extension Words {
    public enum Sending {
        public static var send: String { Language.now == .pt ? "Enviar mensagem" : "Send message" }
        public static func sendTo(name: String) -> String { Language.now == .pt ? "Enviar mensagem ao agente \(name)" : "Send a message to agent \(name)" }
        public static func messageFor(name: String) -> String { Language.now == .pt ? "Mensagem pra \(name)" : "Message to \(name)" }
        public static var message: String { Language.now == .pt ? "Mensagem" : "Message" }
        public static var sendIt: String { Language.now == .pt ? "Enviar" : "Send" }
        public static var sendingNow: String { Language.now == .pt ? "Enviando…" : "Sending…" }
        public static var sendHelp: String {
            Language.now == .pt ? "Escreve uma mensagem pra este agente, sem abrir o terminal" : "Write a message to this agent without opening the terminal"
        }
        public static var sendKeys: String { Language.now == .pt ? "Envia a mensagem (⌘↩)" : "Sends the message (⌘↩)" }
        public static var copyOpenCommand: String { Language.now == .pt ? "Copiar o comando que abre o agente" : "Copy the command that opens the agent" }
        public static var writeThere: String {
            Language.now == .pt ? "Este agente está aberto num terminal: escreve pra ele lá." : "This agent is open in a terminal: write to it there."
        }
    }
}

extension Words {
    public enum MessageAnswers {
        public static var delivered: String { Language.now == .pt ? "Entregue." : "Delivered." }
        public static var queued: String { Language.now == .pt ? "Na fila: ele lê quando terminar." : "Queued: the agent reads it when it finishes." }
        public static var queuedBehindPermission: String {
            Language.now == .pt
                ? "Na fila: ele está esperando resposta a um pedido de permissão. Abra o agente para responder."
                : "Queued: the agent is waiting for an answer to a permission request. Open it to answer."
        }
        public static var queuedOnTheMac: String {
            Language.now == .pt
                ? "Na fila: ele está esperando resposta a um pedido de permissão. Abra o agente no Mac para responder."
                : "Queued: the agent is waiting for an answer to a permission request. Open it on your Mac to answer."
        }
        public static var needsAnswer: String {
            Language.now == .pt ? "Não entregue. Ele está esperando uma resposta tua." : "Not delivered. The agent is waiting for an answer from you."
        }
        public static func notDelivered(why: String) -> String { Language.now == .pt ? "Não entregue: \(why)" : "Not delivered: \(why)" }
        public static func unsure(why: String) -> String {
            Language.now == .pt
                ? "Não sei se chegou: \(why) Confere no agente antes de mandar de novo."
                : "It's not clear whether it arrived: \(why) Check the agent before sending again."
        }
        public static var strangeCore: String {
            Language.now == .pt ? "o núcleo respondeu num formato que a tela não conhece." : "the core answered in a format this screen doesn't know."
        }
        public static var silentCore: String { Language.now == .pt ? "o núcleo não respondeu." : "the core didn't answer." }
    }
}

extension Words {
    public enum MessageReasons {
        public static var asCommand: String {
            Language.now == .pt ? "o Claude Code leria essa mensagem como um comando." : "Claude Code would read this message as a command."
        }
        public static var claudeRefused: String { Language.now == .pt ? "o Claude Code recusou a mensagem." : "Claude Code refused the message." }
        public static var noConversation: String {
            Language.now == .pt ? "o Claude Code não achou mais essa conversa." : "Claude Code can no longer find this conversation."
        }
        public static var noTerminal: String {
            Language.now == .pt ? "não consegui abrir o terminal invisível." : "Bridge couldn't open the invisible terminal."
        }
        public static var notConfirmed: String { Language.now == .pt ? "o Claude Code não confirmou." : "Claude Code didn't confirm." }
        public static var agentGone: String { Language.now == .pt ? "não achei mais esse agente." : "this agent is no longer there." }
        public static var inTerminal: String { Language.now == .pt ? "esse agente está aberto num terminal." : "this agent is open in a terminal." }
        public static var timedOut: String { Language.now == .pt ? "o Claude Code passou do tempo." : "Claude Code timed out." }
        public static var whoWoke: String {
            Language.now == .pt ? "o Claude Code não disse qual agente acordou." : "Claude Code didn't say which agent it woke."
        }
        public static var copyStopped: String {
            Language.now == .pt
                ? "o Claude Code abriu uma cópia do agente em vez de acordar ele. Parei a cópia."
                : "Claude Code opened a copy of the agent instead of waking it. Bridge stopped the copy."
        }
        public static var toldOnTheMac: String {
            Language.now == .pt ? "o motivo está na Bridge do Mac: tenta por lá." : "the reason is in Bridge on your Mac: try from there."
        }
        public static var unclear: String { Language.now == .pt ? "a resposta do Claude Code não foi clara." : "Claude Code's answer wasn't clear." }
    }
}

extension Words {
    public enum MessageFailures {
        public static var badAgent: String { Language.now == .pt ? "agente inválido." : "invalid agent." }
        public static var tooBig: String { Language.now == .pt ? "a mensagem ficou grande demais pro Windows." : "the message is too long for Windows." }
        public static func notWoken(code: String) -> String {
            Language.now == .pt ? "o Claude Code não acordou o agente (erro \(code))." : "Claude Code didn't wake the agent (error \(code))."
        }
        public static func copyStayed(id: String, why: String) -> String {
            Language.now == .pt
                ? "o Claude Code abriu uma cópia (\(id)), e ela não parou: \(why)" : "Claude Code opened a copy (\(id)), and it didn't stop: \(why)"
        }
        public static var waking: String { Language.now == .pt ? "Acordar o agente" : "Waking the agent" }
    }
}

extension Words {
    public enum MessageFailuresOnMac {
        public static var windowsDropped: String { Language.now == .pt ? "a conexão com o Windows caiu." : "the connection to Windows dropped." }
    }
}

extension Words {
    public enum MessageFailuresOnWindows {
        public static var ranAgain: String {
            Language.now == .pt ? "o agente voltou a rodar antes da mensagem." : "the agent started running again before the message."
        }
        public static var sending: String { Language.now == .pt ? "Enviar a mensagem" : "Sending the message" }
        public static var noClaude: String { Language.now == .pt ? "não consegui chamar o Claude Code." : "Bridge couldn't run Claude Code." }
    }
}

extension Words {
    public enum MessageToMac {
        public static var oldBridge: String {
            Language.now == .pt
                ? "a Bridge do Mac ainda não recebe mensagens daqui. Atualiza a Bridge de lá."
                : "Bridge on your Mac can't receive messages from here yet. Update Bridge there."
        }
        public static var notThere: String {
            Language.now == .pt ? "não achei esse agente em segundo plano no Mac." : "that background agent wasn't found on your Mac."
        }
        public static var refused: String { Language.now == .pt ? "você recusou o pedido." : "you declined the request." }
        public static var expired: String { Language.now == .pt ? "o pedido venceu antes da aprovação." : "the request expired before it was approved." }
        public static var strange: String {
            Language.now == .pt ? "o Mac respondeu num formato que esta Bridge não conhece." : "your Mac answered in a format this Bridge can't read."
        }
        public static var waitsThere: String {
            Language.now == .pt ? "ele está esperando uma resposta tua. Responde no Mac." : "it is waiting for your answer. Answer on your Mac."
        }
        public static var noReason: String { Language.now == .pt ? "o Mac não disse o motivo." : "your Mac didn't say why." }
    }
}

extension Words {
    public enum MessageChecks {
        public static func hidden(code: String) -> String {
            Language.now == .pt
                ? "A mensagem tem um caractere que não aparece na tela (U+\(code)). Tire e tente de novo."
                : "The message has a character that doesn't show on screen (U+\(code)). Remove it and try again."
        }
        public static var blank: String { Language.now == .pt ? "A mensagem está em branco." : "The message is empty." }
        public static func tooLong(most: String) -> String {
            Language.now == .pt ? "A mensagem passou de \(most) caracteres." : "The message is over \(most) characters."
        }
        public static var startsLikeCommand: String {
            Language.now == .pt
                ? "A mensagem não pode começar com -, / nem !: o Claude Code pode ler como comando."
                : "The message can't start with -, / or !, because Claude Code may read it as a command."
        }
    }
}

extension Words {
    public enum StaysAwake {
        public static func reason(count: Int) -> String {
            if count == 1 {
                Language.now == .pt ? "Bridge: 1 agente veio de outro computador" : "Bridge: 1 agent came from another computer"
            } else {
                Language.now == .pt ? "Bridge: \(count) agentes vieram de outro computador" : "Bridge: \(count) agents came from another computer"
            }
        }
        public static func line(count: Int) -> String {
            if count == 1 {
                Language.now == .pt ? "Não dorme enquanto 1 agente de fora está aqui." : "Won't sleep by itself while 1 agent from another computer is here."
            } else {
                Language.now == .pt
                    ? "Não dorme enquanto \(count) agentes de fora estão aqui." : "Won't sleep by itself while \(count) agents from another computer are here."
            }
        }
        public static func onBattery(count: Int) -> String {
            if count == 1 {
                Language.now == .pt
                    ? "Na bateria, pode dormir mesmo com 1 agente de fora aqui."
                    : "On battery, it can still go to sleep with 1 agent from another computer here."
            } else {
                Language.now == .pt
                    ? "Na bateria, pode dormir mesmo com \(count) agentes de fora aqui."
                    : "On battery, it can still go to sleep with \(count) agents from another computer here."
            }
        }
        public static var mac: String {
            Language.now == .pt ? "Com a Bridge aberta, o Mac não dorme sozinho." : "While Bridge is open, your Mac won't sleep by itself."
        }
        public static var windows: String {
            Language.now == .pt
                ? "Na tomada e com a Bridge aberta, o Windows não dorme sozinho." : "While it's plugged in and Bridge is open, Windows won't sleep by itself."
        }
        public static var lid: String { Language.now == .pt ? "Se você fechar a tampa, ele dorme." : "Closing the lid still puts it to sleep." }
    }
}
