extension Words {
    public enum UsedLines {
        public static func usedAgo(when: String) -> String { Language.now == .pt ? "Usou este computador \(when)" : "Used this computer \(when)" }
        public static func triedAgo(when: String) -> String {
            Language.now == .pt ? "Tentou usar este computador \(when)" : "Tried to use this computer \(when)"
        }
        public static var see: String { Language.now == .pt ? "Ver o que fez" : "See what it did" }
        public static var noLonger: String { Language.now == .pt ? "Não está mais na sua lista de computadores." : "It's no longer in your list of computers." }
        public static func didHere(name: String) -> String { Language.now == .pt ? "O que \(name) fez neste computador" : "What \(name) did on this computer" }
        public static var aComputer: String { Language.now == .pt ? "um computador" : "a computer" }
        public static var nobody: String {
            Language.now == .pt ? "Nenhum outro computador usou este nos últimos 90 dias." : "No other computer used this one in the last 90 days."
        }
        public static var staysHere: String {
            Language.now == .pt ? "Esta lista fica só neste computador, por 90 dias." : "This list stays only on this computer, for 90 days."
        }
        public static func times(count: Int) -> String {
            if count == 1 { Language.now == .pt ? "\(count) vez" : "\(count) time" } else { Language.now == .pt ? "\(count) vezes" : "\(count) times" }
        }
        public static var direct: String { Language.now == .pt ? "direto" : "directly" }
        public static var internet: String { Language.now == .pt ? "pela internet" : "over the internet" }
    }
}

extension Words {
    public enum UsedWhat {
        public static var opened: String { Language.now == .pt ? "Abriu um agente" : "Started an agent" }
        public static var stopped: String { Language.now == .pt ? "Parou um agente" : "Stopped an agent" }
        public static var wrote: String { Language.now == .pt ? "Enviou uma mensagem" : "Sent a message" }
        public static var took: String { Language.now == .pt ? "Levou um agente daqui" : "Moved an agent from here" }
        public static var brought: String { Language.now == .pt ? "Trouxe um agente para cá" : "Moved an agent here" }
        public static var sawCode: String { Language.now == .pt ? "Viu o código de uma pasta" : "Looked at the code in a folder" }
    }
}

extension Words {
    public enum UsedWent {
        public static var done: String { Language.now == .pt ? "feito" : "done" }
        public static var notDone: String { Language.now == .pt ? "não deu certo" : "didn't work" }
        public static var refused: String { Language.now == .pt ? "recusado" : "refused" }
        public static var unknown: String { Language.now == .pt ? "a Bridge fechou antes de saber como acabou" : "Bridge closed before it knew how this ended" }
    }
}

extension Words {
    public enum UsedHoles {
        public static var cut: String {
            Language.now == .pt
                ? "Falta o mais antigo: foram pedidos demais para guardar todos." : "The oldest requests are missing: there were too many to keep."
        }
        public static func lost(when: String) -> String {
            Language.now == .pt
                ? "Pode faltar algum pedido: a Bridge não conseguiu gravar \(when)." : "Some requests may be missing: Bridge couldn't save them \(when)."
        }
        public static func unread(when: String) -> String {
            Language.now == .pt
                ? "Falta o que havia antes: a Bridge não conseguiu ler a lista \(when), e começou outra."
                : "What came before is missing: Bridge couldn't read the list \(when) and started a new one."
        }
    }
}

extension Words {
    public enum UsedNotice {
        public static func title(name: String) -> String { Language.now == .pt ? "\(name) usou este computador" : "\(name) used this computer" }
        public static var someone: String { Language.now == .pt ? "Outro computador usou este" : "Another computer used this one" }
        public static var body: String {
            Language.now == .pt ? "Se não foi você, abra a Bridge e esqueça esse computador." : "If this wasn't you, open Bridge and forget that computer."
        }
    }
}
