extension Words {
    public enum DemoNames {
        public static var server: String { Language.now == .pt ? "Servidor" : "Server" }
        public static var cloud: String { Language.now == .pt ? "Nuvem" : "Cloud" }
        public static var meetingRoom: String { Language.now == .pt ? "Computador da sala de reuniões" : "Meeting room computer" }
        public static var shop: String { Language.now == .pt ? "Loja" : "Shop" }
        public static var tower: String { Language.now == .pt ? "Torre" : "Tower" }
        public static var workMac: String { Language.now == .pt ? "Mac do trabalho" : "Work Mac" }
        public static var livingRoomMac: String { Language.now == .pt ? "Mac da sala" : "Living room Mac" }
    }
}

extension Words {
    public enum DemoSays {
        public static var notNow: String { Language.now == .pt ? "Não responde agora" : "Not answering right now" }
        public static func high(model: String) -> String { Language.now == .pt ? "\(model) · esforço alto" : "\(model) · high effort" }
        public static func medium(model: String) -> String { Language.now == .pt ? "\(model) · esforço médio" : "\(model) · medium effort" }
        public static func low(model: String) -> String { Language.now == .pt ? "\(model) · esforço baixo" : "\(model) · low effort" }
        public static var checkTheTest: String { Language.now == .pt ? "Confere o teste e me diz se passou." : "Check the test and tell me if it passed." }
        public static var dirtyRepo: String {
            Language.now == .pt
                ? "o repo no Mac tem mudanças sem commit em ~/code/side-project; o código que vem do Windows precisa de um checkout limpo"
                : "the repo on your Mac has uncommitted changes in ~/code/side-project; the code coming from Windows needs a clean checkout"
        }
        public static var stillWorking: String { Language.now == .pt ? "ainda trabalhando: side-project-b1" : "still working: side-project-b1" }
        public static var nobodyStopped: String { Language.now == .pt ? "Ninguém foi parado" : "No one was stopped" }
        public static var back: String { Language.now == .pt ? "O Windows voltou ao trabalho: agentes retomados" : "Windows is back to work: agents resumed" }
        public static var free: String {
            Language.now == .pt ? "O Windows está livre · 26,6 GB livres de 31,8 GB" : "Windows is free · 26.6 GB free of 31.8 GB"
        }
    }
}

extension Words {
    public enum DemoAsks {
        public static var toWindows: String {
            Language.now == .pt ? "O agente sai do Mac e abre no Windows." : "The agent leaves your Mac and opens on Windows."
        }
        public static var severalToWindows: String {
            Language.now == .pt ? "Os agentes saem do Mac e abrem no Windows." : "The agents leave your Mac and open on Windows."
        }
        public static var toMac: String { Language.now == .pt ? "O agente sai do Windows e abre no Mac." : "The agent leaves Windows and opens on your Mac." }
        public static var stops: String { Language.now == .pt ? "O agente para no Mac." : "The agent stops on your Mac." }
        public static var message: String { Language.now == .pt ? "O agente do Mac recebe a mensagem." : "The agent on your Mac gets the message." }
        public static var parkNow: String {
            Language.now == .pt
                ? "Os agentes do Mac param já, sem esperar um ponto seguro, e ficam guardados pra religar."
                : "The agents on your Mac stop right away, without waiting for a safe point, and are kept to resume."
        }
        public static var park: String {
            Language.now == .pt ? "Os agentes do Mac param e ficam guardados pra religar." : "The agents on your Mac stop and are kept to resume."
        }
        public static var start: String {
            Language.now == .pt ? "Um agente novo abre em segundo plano no Mac." : "A new agent starts in the background on your Mac."
        }
        public static var resume: String { Language.now == .pt ? "Os agentes guardados voltam a rodar no Mac." : "The kept agents resume on your Mac." }
        public static var nothingChanges: String { Language.now == .pt ? "Demonstração: nada muda no Mac." : "Demo: nothing changes on your Mac." }
    }
}
