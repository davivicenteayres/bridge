extension Words {
    public enum ToTerminal {
        public static var gone: String { Language.now == .pt ? "Esse agente fechou." : "That agent has closed." }
        public static func brought(name: String) -> String { Language.now == .pt ? "Trouxe o terminal de \(name)." : "The terminal of \(name) is in front." }
    }
}

extension Words {
    public enum ToTerminalOnMac {
        public static func cannotPickTab(app: String) -> String {
            Language.now == .pt ? "Trouxe o \(app) pra frente. Nele eu não sei escolher a aba." : "\(app) is in front. Bridge can't choose the tab in it."
        }
        public static func noPermission(app: String) -> String {
            Language.now == .pt
                ? "Trouxe o \(app) pra frente. Pra ir na aba, a Bridge precisa da permissão de Automação (Ajustes do Sistema › Privacidade e Segurança › Automação)."
                : "\(app) is in front. To go to the tab, Bridge needs the Automation permission (System Settings › Privacy & Security › Automation)."
        }
        public static func tabNotFound(app: String) -> String {
            Language.now == .pt
                ? "Trouxe o \(app) pra frente, mas não achei a aba desse agente." : "\(app) is in front, but Bridge couldn't find this agent's tab."
        }
        public static func sessionNotShown(app: String) -> String {
            Language.now == .pt
                ? "Trouxe o \(app) pra frente, mas ele não aceitou mudar de aba. Pra isso, ligue o Remote Control nos ajustes do app do \(app)."
                : "\(app) is in front, but it didn't accept changing tabs. For that, turn on Remote Control in the \(app) app's settings."
        }
        public static var noApp: String {
            Language.now == .pt ? "Não achei a janela de terminal desse agente." : "Bridge couldn't find this agent's terminal window."
        }
        public static var invalid: String {
            Language.now == .pt ? "Esse agente não tem um processo que a Bridge reconheça." : "This agent has no process that Bridge recognizes."
        }
        public static var notASession: String {
            Language.now == .pt
                ? "Esse agente não tem um id que a Bridge reconheça, então não dá pra abrir."
                : "This agent has no ID that Bridge recognizes, so it can't be opened."
        }
        public static func notWritten(why: String) -> String {
            Language.now == .pt ? "Não consegui gravar o arquivo que abre o terminal: \(why)" : "Bridge couldn't save the file that opens the terminal: \(why)"
        }
        public static var allow: String {
            Language.now == .pt ? "Pra levar você até a aba do terminal onde um agente roda." : "To take you to the terminal tab where an agent is running."
        }
    }
}

extension Words {
    public enum ToTerminalOnWindows {
        public static var opensOnlyOnWindows: String {
            Language.now == .pt
                ? "Abrir no terminal pela Bridge é só no Windows. No Mac, copie o comando."
                : "Opening in the terminal from Bridge is only on Windows. On your Mac, copy the command."
        }
        public static var goesOnlyOnWindows: String {
            Language.now == .pt ? "Ir pro terminal por aqui é só no Windows." : "Going to the terminal from here is only on Windows."
        }
        public static var noClaude: String { Language.now == .pt ? "Não achei o Claude Code neste computador." : "Claude Code isn't on this computer." }
        public static var alreadyOpen: String {
            Language.now == .pt
                ? "O terminal desse agente já está aberto, mas não achei a janela dele. Se acabou de abrir, espere um instante."
                : "This agent's terminal is already open, but Bridge couldn't find its window. If it has just opened, wait a moment."
        }
        public static func notOpened(why: String) -> String {
            Language.now == .pt ? "Não consegui abrir o terminal: \(why)" : "Bridge couldn't open the terminal: \(why)"
        }
        public static func opened(name: String) -> String {
            Language.now == .pt ? "Abri o agente \(name) no terminal do Windows." : "Agent \(name) is open in the terminal on Windows."
        }
        public static var notFound: String {
            Language.now == .pt ? "Não achei a janela do terminal desse agente." : "Bridge couldn't find this agent's terminal window."
        }
        public static var notInFront: String {
            Language.now == .pt
                ? "O Windows não deixou o terminal vir pra frente: ele está piscando na barra de tarefas."
                : "Windows didn't let the terminal come to the front: it is flashing in the taskbar."
        }
    }
}
