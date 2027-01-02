extension Words {
    public enum DemoNames {
        public static var server: String { Language.now == .pt ? "Servidor" : "Server" }
        public static var cloud: String { Language.now == .pt ? "Nuvem" : "Cloud" }
        public static var meetingRoom: String { Language.now == .pt ? "Computador da sala de reuniões" : "Meeting room computer" }
        public static var shop: String { Language.now == .pt ? "Loja" : "Shop" }
        public static var tower: String { Language.now == .pt ? "Torre" : "Tower" }
        public static var workMac: String { Language.now == .pt ? "Mac do trabalho" : "Work Mac" }
        public static var livingRoomMac: String { Language.now == .pt ? "Mac da sala" : "Living room Mac" }
        public static var bikeShop: String { Language.now == .pt ? "loja-de-bicicletas-painel-novo-b" : "bike-shop-new-dashboard-b" }
    }
}

extension Words {
    public enum DemoSays {
        public static var notNow: String { Language.now == .pt ? "Não responde agora" : "Not responding now" }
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
        public static var nobodyStopped: String { Language.now == .pt ? "Ninguém foi parado" : "No one was paused" }
        public static var back: String { Language.now == .pt ? "O Windows voltou ao trabalho: agentes retomados" : "Windows is back to work: agents resumed" }
        public static var free: String {
            Language.now == .pt ? "O Windows está livre · 26,6 GB livres de 31,8 GB" : "Everything on Windows is paused · 26.6 GB free of 31.8 GB"
        }
        public static var neverLeaves: String { Language.now == .pt ? "nunca sai daqui" : "it never leaves this computer" }
        public static var dirtyOnWindows: String {
            Language.now == .pt ? "A pasta docs no Windows tem mudanças sem commit." : "The docs folder on Windows has uncommitted changes."
        }
        public static var checking: String { Language.now == .pt ? "conferindo" : "checking" }
        public static var moving: String { Language.now == .pt ? "mudando" : "moving" }
        public static var ready: String { Language.now == .pt ? "pronto" : "done" }
    }
}

extension Words {
    public enum DemoAsks {
        public static var toWindows: String { Language.now == .pt ? "O agente sai do Mac e abre no Windows." : "The agent moves from your Mac to Windows." }
        public static var severalToWindows: String {
            Language.now == .pt ? "Os agentes saem do Mac e abrem no Windows." : "The agents move from your Mac to Windows."
        }
        public static var toMac: String { Language.now == .pt ? "O agente sai do Windows e abre no Mac." : "The agent moves from Windows to your Mac." }
        public static var stops: String { Language.now == .pt ? "O agente para no Mac." : "The agent stops on your Mac." }
        public static var message: String { Language.now == .pt ? "O agente do Mac recebe a mensagem." : "The agent on your Mac gets the message." }
        public static var parkNow: String {
            Language.now == .pt
                ? "Os agentes do Mac param já, sem esperar um ponto seguro, e ficam guardados pra religar."
                : "The agents on your Mac are paused right away, without waiting for a safe point, and kept to resume."
        }
        public static var park: String {
            Language.now == .pt ? "Os agentes do Mac param e ficam guardados pra religar." : "The agents on your Mac are paused and kept to resume."
        }
        public static var start: String {
            Language.now == .pt ? "Um agente novo abre em segundo plano no Mac." : "A new agent starts in the background on your Mac."
        }
        public static var resume: String { Language.now == .pt ? "Os agentes guardados voltam a rodar no Mac." : "The paused agents resume on your Mac." }
        public static var nothingChanges: String { Language.now == .pt ? "Demonstração: nada muda no Mac." : "Demo: nothing changes on your Mac." }
    }
}

extension Words {
    public enum DemoCards {
        public static func parks(names: String) -> String { Language.now == .pt ? "Estaciona 2 agentes: \(names)." : "Pauses 2 agents: \(names)." }
        public static var staysFree: String {
            Language.now == .pt ? "O Mac fica livre até você religar." : "Everything on your Mac stays paused until you resume."
        }
        public static func toAgent(name: String) -> String {
            Language.now == .pt ? "Enviar uma mensagem ao agente \(name) no Mac" : "Send a message to agent \(name) on your Mac"
        }
        public static func folder(folder: String) -> String { Language.now == .pt ? "Pasta: \(folder)" : "Folder: \(folder)" }
        public static func skips(name: String) -> String {
            Language.now == .pt ? "Preset: \(name) (age sem pedir confirmação)" : "Preset: \(name) (works without asking for confirmation)"
        }
        public static func size(total: String) -> String { Language.now == .pt ? "Mensagem de \(total) caracteres" : "Message of \(total) characters" }
        public static func named(name: String) -> String { Language.now == .pt ? "Nome: \(name)" : "Name: \(name)" }
        public static func firstMessage(total: String) -> String {
            Language.now == .pt ? "Com mensagem inicial, de \(total) caracteres" : "With a first message of \(total) characters"
        }
        public static var review: String {
            Language.now == .pt ? "Oi! Revisa o projeto e me diz o que falta." : "Hi! Review the project and tell me what's missing."
        }
        public static func reviewStep(step: String) -> String {
            Language.now == .pt ? "\(step). Confere a parte \(step) e anota o que achar." : "\(step). Check part \(step) and write down what you find."
        }
        public static var messageEnd: String { Language.now == .pt ? "Fim da mensagem." : "End of the message." }
        public static var lastStep: String { Language.now == .pt ? "Retomando no Mac" : "Resuming on your Mac" }
    }
}
