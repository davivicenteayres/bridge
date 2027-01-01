extension Words {
    public enum People {
        public static var nameless: String { Language.now == .pt ? "sem nome" : "unnamed" }
        public static var someAgent: String { Language.now == .pt ? "um agente" : "an agent" }
        public static var another: String { Language.now == .pt ? "outro computador" : "another computer" }
    }
}
