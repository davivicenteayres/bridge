import Foundation

public enum HostStopped: String, Sendable, Equatable, Decodable, CaseIterable {
    case twoOfIt, oneWentBack, unreadable, olderThere, noDiskThere, noDiskHere

    private static let runs = "A Bridge parou de falar com ele. Os agentes que estão lá continuam rodando."
    private static let joins = "este computador aqui. Nele, rode `bridge-host start-over` e, em seguida, `bridge-host join`."

    public var triesAgain: Bool {
        switch self {
        case .twoOfIt, .oneWentBack, .unreadable: false
        case .olderThere, .noDiskThere, .noDiskHere: true
        }
    }

    public var word: String {
        switch self {
        case .twoOfIt, .oneWentBack, .unreadable: "Ponte parada"
        case .olderThere: "Precisa de atualização"
        case .noDiskThere: "Disco cheio"
        case .noDiskHere: "Disco cheio aqui"
        }
    }

    public func line(_ there: String) -> String {
        switch self {
        case .twoOfIt: "Há duas cópias deste computador, ou ele voltou a uma versão antiga. \(Self.runs)"
        case .oneWentBack: "Este computador ou “\(there)” voltou a uma versão antiga. \(Self.runs)"
        case .unreadable: "Não dá para ler o que os dois guardaram sobre esta ponte. \(Self.runs)"
        case .olderThere: "A Bridge de “\(there)” está em uma versão antiga. Atualize a Bridge dele para voltar a usar."
        case .noDiskThere: "O disco de “\(there)” não deixa gravar. Libere espaço nele."
        case .noDiskHere: "O disco deste computador não deixa gravar. Libere espaço nele."
        }
    }

    public var next: String? {
        switch self {
        case .twoOfIt, .oneWentBack: "Se você fez uma cópia, desligue a que não quer antes de juntar outra vez. Depois esqueça \(Self.joins)"
        case .unreadable: "Para voltar a usar: esqueça \(Self.joins)"
        case .olderThere, .noDiskThere, .noDiskHere: nil
        }
    }
}
