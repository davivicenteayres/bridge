extension Words {
    public enum WhereAgentsAre {
        public static var both: String { Language.now == .pt ? "Seus agentes estão nos dois computadores" : "Your agents are on both computers" }
        public static func many(count: Int) -> String {
            if count == 1 {
                Language.now == .pt ? "Seus agentes estão em \(count) computador" : "Your agents are on \(count) computer"
            } else {
                Language.now == .pt ? "Seus agentes estão em \(count) computadores" : "Your agents are on \(count) computers"
            }
        }
        public static func only(computer: String) -> String { Language.now == .pt ? "Seus agentes estão em \(computer)" : "Your agents are on \(computer)" }
        public static func here(computer: String) -> String {
            Language.now == .pt ? "Seus agentes estão aqui, no \(computer)" : "Your agents are here, on \(computer)"
        }
        public static func there(computer: String) -> String { Language.now == .pt ? "Seus agentes estão no \(computer)" : "Your agents are on \(computer)" }
    }
}
