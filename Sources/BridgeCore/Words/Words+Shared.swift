extension Words {
    public enum People {
        public static var nameless: String { Language.now == .pt ? "sem nome" : "unnamed" }
        public static var someAgent: String { Language.now == .pt ? "um agente" : "an agent" }
        public static var another: String { Language.now == .pt ? "outro computador" : "another computer" }
    }
}

extension Words {
    public enum Places {
        public static var mac: String { Language.now == .pt ? "Mac" : "your Mac" }
        public static var windows: String { Language.now == .pt ? "Windows" : "Windows" }
    }
}

extension Words {
    public enum Lists {
        public static func and(head: String, last: String) -> String { Language.now == .pt ? "\(head) e \(last)" : "\(head) and \(last)" }
        public static func theFirst(name: String) -> String { Language.now == .pt ? "O \(name)" : "\(name)" }
        public static func the(name: String) -> String { Language.now == .pt ? "o \(name)" : "\(name)" }
        public static func ofThe(name: String) -> String { Language.now == .pt ? "do \(name)" : "\(name)" }
    }
}
