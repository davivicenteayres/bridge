import Foundation

public enum ReturnStep: String, Sendable, Codable, CaseIterable {
    case preflight
    case stopOnMac
    case commitWork
    case sendCode
    case moveConversation
    case moveKey
    case moveCursor
    case bindSeat
    case startOnWindows
    case cleanUp

    var needsSeat: Bool { [.moveKey, .moveCursor, .bindSeat].contains(self) }

    var needsFiles: Bool { [.commitWork, .sendCode].contains(self) }

    func applies(to agent: CrossingAgent) -> Bool {
        (agent.seat != nil || !needsSeat) && !(agent.filesStay && needsFiles) && !(self == .bindSeat && agent.joinedOnMac)
    }

    public static func steps(of agent: CrossingAgent) -> [ReturnStep] { allCases.filter { $0.applies(to: agent) } }

    public var title: String {
        switch self {
        case .preflight: "Conferindo os dois computadores"
        case .stopOnMac: "Pausando o agente no Mac"
        case .commitWork: "Guardando o código como está"
        case .sendCode: "Levando o código"
        case .moveConversation: "Levando a conversa"
        case .moveKey: "Levando a identidade no canal"
        case .moveCursor: "Levando o que ele já leu"
        case .bindSeat: "Devolvendo o assento no Windows"
        case .startOnWindows: "Retomando no Windows"
        case .cleanUp: "Arrumando o Mac"
        }
    }

    var kinds: [CrossingFile.Kind] {
        switch self {
        case .moveConversation: [.conversation]
        case .moveKey: [.key]
        case .moveCursor: [.cursor, .seen]
        default: []
        }
    }
}

public struct JoinedSeat: Sendable, Codable, Equatable {
    public var handle: String
    public var seat: CrossingSeat
    public var files: [CrossingFile]

    public init(handle: String, seat: CrossingSeat, files: [CrossingFile]) {
        self.handle = handle
        self.seat = seat
        self.files = files
    }
}

public struct WayBack: Sendable, Codable, Equatable {
    public var joined: JoinedSeat?
    public var done: [ReturnStep] = []
    public var code: CodeSnapshot?
    public var windowsCheckout: MacCheckout?
    public var moved: [CrossingFile.Kind] = []
    public var macSeatToken: String?
    var pauseAsked: Bool?
    public var startedAt: Date

    public init(startedAt: Date = Date()) { self.startedAt = startedAt }
}

public enum ReturnEvent: Sendable, Equatable {
    case step(ReturnStep)
    case stepDone(ReturnStep)
    case undoing(ReturnStep)
    case back(CrossingRecord, warnings: [String])
    case stayed(CrossingError, undoProblems: [String])
}

extension CrossingAgent {
    public var returnPrompt: String {
        if filesStay {
            return """
                A Bridge te levou de volta do Mac pro Windows. Tua pasta agora é \(windowsFolder ?? project). Só a conversa voltou: os arquivos \
                feitos no Mac ficaram lá, em \(macFolder), e os daqui estão como você deixou. \(seatIsBack)Continue de onde parou, e se precisar \
                de um arquivo de lá, avise.
                """
        }
        return """
            A Bridge te levou de volta do Mac pro Windows. Tua pasta agora é \(windowsFolder ?? "~/code/\(project)") (no Mac era \(macFolder)). \
            O código chegou como estava, com as mudanças ainda sem commit. \(seatIsBack)Continue de onde parou; caminhos do Mac nas mensagens \
            recentes agora ficam nesta pasta.
            """
    }

    public var stayedPrompt: String {
        """
        A Bridge tentou te levar de volta pro Windows, mas não deu e desfez tudo: você continua no Mac, em \(macFolder), \
        com o código como estava. \(rejoinFirst)Continue de onde parou.
        """
    }

    private var seatIsBack: String {
        if joinedOnMac { return rejoinFirst(\.windowsAlias) }
        return seat == nil ? "" : "Teu assento no canal já está ligado a este agente, como \(handle): não precisa de `kiwi join`. "
    }

    var rejoinFirst: String { rejoinFirst(\.macAlias) }

    private func rejoinFirst(_ alias: KeyPath<CrossingSeat, String>) -> String {
        rejoinCommand(alias).map { "Rode daqui `\($0)` pra retomar teu assento no canal como \(handle), exatamente assim, sem `--invite`. " } ?? ""
    }
}
