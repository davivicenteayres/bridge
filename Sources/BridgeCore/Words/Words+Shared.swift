extension Words {
    public enum People {
        public static var nameless: String { Language.now == .pt ? "sem nome" : "unnamed" }
        public static var someAgent: String { Language.now == .pt ? "um agente" : "an agent" }
        public static var another: String { Language.now == .pt ? "outro computador" : "another computer" }
        public static var yours: String { Language.now == .pt ? "um computador seu" : "one of your computers" }
    }
}

extension Words {
    public enum Places {
        public static var mac: String { Language.now == .pt ? "Mac" : "your Mac" }
        public static var windows: String { Language.now == .pt ? "Windows" : "Windows" }
        public static var thisMac: String { Language.now == .pt ? "este Mac" : "this Mac" }
        public static var thisWindows: String { Language.now == .pt ? "este Windows" : "this Windows computer" }
    }
}

extension Words {
    public enum Lists {
        public static func and(head: String, last: String) -> String { Language.now == .pt ? "\(head) e \(last)" : "\(head) and \(last)" }
        public static func theFirst(name: String) -> String { Language.now == .pt ? "O \(name)" : "\(name)" }
        public static func the(name: String) -> String { Language.now == .pt ? "o \(name)" : "\(name)" }
        public static func ofThe(name: String) -> String { Language.now == .pt ? "do \(name)" : "\(name)" }
        public static func or(head: String, last: String) -> String { Language.now == .pt ? "\(head) ou \(last)" : "\(head) or \(last)" }
    }
}

extension Words {
    public enum Buttons {
        public static var cancel: String { Language.now == .pt ? "Cancelar" : "Cancel" }
        public static var ok: String { Language.now == .pt ? "Ok" : "OK" }
        public static var again: String { Language.now == .pt ? "Tentar de novo" : "Try again" }
        public static var close: String { Language.now == .pt ? "Fechar" : "Close" }
        public static var goOn: String { Language.now == .pt ? "Continuar" : "Continue" }
        public static var copy: String { Language.now == .pt ? "Copiar" : "Copy" }
        public static var copied: String { Language.now == .pt ? "Copiado" : "Copied" }
        public static var notCopied: String { Language.now == .pt ? "Não consegui copiar" : "Bridge couldn't copy it" }
        public static func copyThis(command: String) -> String { Language.now == .pt ? "Copiar \(command)" : "Copy \(command)" }
    }
}

extension Words {
    public enum Tabs {
        public static var ponte: String { Language.now == .pt ? "Ponte" : "Computers" }
        public static var agents: String { Language.now == .pt ? "Agentes" : "Agents" }
        public static var presets: String { Language.now == .pt ? "Presets" : "Presets" }
        public static var history: String { Language.now == .pt ? "Histórico" : "History" }
        public static var settings: String { Language.now == .pt ? "Ajustes" : "Settings" }
        public static var profile: String { Language.now == .pt ? "Perfil" : "Profile" }
    }
}
