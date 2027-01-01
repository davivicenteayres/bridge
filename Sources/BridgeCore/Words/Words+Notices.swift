extension Words {
    public enum Waits {
        public static var title: String { Language.now == .pt ? "Um computador espera a sua autorização" : "A computer is waiting for your approval" }
        public static var body: String {
            Language.now == .pt
                ? "Abra a Bridge para responder. O pedido acaba em poucos minutos." : "Open Bridge to answer. The request ends in a few minutes."
        }
    }
}

extension Words {
    public enum Tray {
        public static var waiting: String {
            Language.now == .pt ? "Bridge: um computador espera a sua autorização" : "Bridge: a computer is waiting for your approval"
        }
        public static var openWaiting: String {
            Language.now == .pt ? "Abrir a Bridge (um computador espera a sua autorização)" : "Open Bridge (a computer is waiting for your approval)"
        }
    }
}
