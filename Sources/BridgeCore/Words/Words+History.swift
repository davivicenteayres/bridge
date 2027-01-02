extension Words {
    public enum PastPauses {
        public static var title: String { Language.now == .pt ? "Histórico" : "History" }
        public static var about: String {
            Language.now == .pt
                ? "Cada vez que o Windows foi liberado, quem estava rodando e quem voltou"
                : "Each time everything on Windows was paused, which agents were running and which came back"
        }
        public static var reading: String { Language.now == .pt ? "Lendo o histórico…" : "Reading the history…" }
        public static var none: String { Language.now == .pt ? "O Windows ainda não foi liberado nenhuma vez" : "Windows hasn't been paused yet" }
        public static var showsHere: String { Language.now == .pt ? "Aparece aqui cada vez que ele for liberado." : "Each pause shows here." }
        public static var showsHereByBridge: String {
            Language.now == .pt ? "Aparece aqui cada vez que ele for liberado pela Bridge." : "Each pause made from Bridge shows here."
        }
        public static var noneRan: String { Language.now == .pt ? "Nenhum agente rodava" : "No agents were running" }
        public static func stillOpen(since: String) -> String {
            Language.now == .pt ? "Desde \(since) · o Windows ainda está livre" : "Since \(since) · Windows is still paused"
        }
        public static func neverResumed(since: String) -> String {
            Language.now == .pt ? "\(since) · terminou sem retomar" : "\(since) · ended without resuming"
        }
        public static func waiting(count: Int) -> String {
            if count == 1 {
                Language.now == .pt ? "\(count) agente esperando" : "\(count) agent waiting"
            } else {
                Language.now == .pt ? "\(count) agentes esperando" : "\(count) agents waiting"
            }
        }
        public static func cameBack(back: String, all: String) -> String { Language.now == .pt ? "\(back) de \(all) voltaram" : "\(back) of \(all) came back" }
        public static var returned: String { Language.now == .pt ? "voltou" : "came back" }
        public static var notSeen: String { Language.now == .pt ? "sem sinal" : "not seen" }
        public static var pending: String { Language.now == .pt ? "esperando" : "waiting" }
        public static func notClosed(why: String) -> String {
            Language.now == .pt
                ? "Não consegui fechar as entradas abertas do histórico: \(why)" : "Bridge couldn't close the open entries in the history: \(why)"
        }
    }
}

extension Words {
    public enum Times {
        public static var justNow: String { Language.now == .pt ? "agora" : "now" }
        public static var underMinute: String { Language.now == .pt ? "menos de 1 min" : "less than 1 min" }
        public static func today(time: String) -> String { Language.now == .pt ? "hoje \(time)" : "today \(time)" }
        public static func ago(time: String) -> String { Language.now == .pt ? "há \(time)" : "\(time) ago" }
        public static func yesterday(time: String) -> String { Language.now == .pt ? "ontem \(time)" : "yesterday \(time)" }
    }
}

extension Words {
    public enum PastPausesFile {
        public static func notWritten(why: String) -> String {
            Language.now == .pt ? "Não consegui gravar o histórico: \(why)" : "Bridge couldn't save the history: \(why)"
        }
        public static var noFolder: String { Language.now == .pt ? "o caminho do histórico não tem pasta" : "the path of the history has no folder" }
    }
}
