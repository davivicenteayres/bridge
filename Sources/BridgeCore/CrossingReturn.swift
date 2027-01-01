import Foundation

public enum ReturnStep: String, Sendable, Codable, CaseIterable {
    case preflight
    case stopOnMac
    case commitWork
    case sendCode
    case moveConversation
    case startOnWindows
    case cleanUp

    var needsFiles: Bool { [.commitWork, .sendCode].contains(self) }

    func applies(to agent: CrossingAgent) -> Bool { !(agent.filesStay && needsFiles) }

    public static func steps(of agent: CrossingAgent) -> [ReturnStep] { allCases.filter { $0.applies(to: agent) } }

    public var title: String {
        switch self {
        case .preflight: "Conferindo os dois computadores"
        case .stopOnMac: "Pausando o agente no Mac"
        case .commitWork: "Guardando o código como está"
        case .sendCode: "Levando o código"
        case .moveConversation: "Levando a conversa"
        case .startOnWindows: "Retomando no Windows"
        case .cleanUp: "Arrumando o Mac"
        }
    }
}

struct OldJoin: Sendable, Codable, Equatable {
    var handle: String
    var seat: OldSeat
    var files: [CrossingFile]
}

public struct WayBack: Sendable, Codable, Equatable {
    var joined: OldJoin?
    public var done: [ReturnStep] = []
    public var code: CodeSnapshot?
    public var windowsCheckout: MacCheckout?
    public var moved: [CrossingFile.Kind] = []
    public var macSeatToken: String?
    var pauseAsked: Bool?
    public var startedAt: Date

    var options: [String]?
    var mayWake: Bool?

    public init(startedAt: Date = Date()) { self.startedAt = startedAt }

    public init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        joined = try c.decodeIfPresent(OldJoin.self, forKey: .joined)
        done = try c.decode([Lenient<ReturnStep>].self, forKey: .done).values()
        code = try c.decodeIfPresent(CodeSnapshot.self, forKey: .code)
        windowsCheckout = try c.decodeIfPresent(MacCheckout.self, forKey: .windowsCheckout)
        moved = try c.decode([CrossingFile.Kind].self, forKey: .moved)
        macSeatToken = try c.decodeIfPresent(String.self, forKey: .macSeatToken)
        pauseAsked = try c.decodeIfPresent(Bool.self, forKey: .pauseAsked)
        startedAt = try c.decode(Date.self, forKey: .startedAt)
        options = try c.decodeIfPresent([String].self, forKey: .options)
        mayWake = try c.decodeIfPresent(Bool.self, forKey: .mayWake)
    }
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
                feitos no Mac ficaram lá, em \(macFolder), e os daqui estão como você deixou. Continue de onde parou, e se precisar \
                de um arquivo de lá, avise.
                """
        }
        return """
            A Bridge te levou de volta do Mac pro Windows. Tua pasta agora é \(windowsFolder ?? "~/code/\(project)") (no Mac era \(macFolder)). \
            O código chegou como estava, com as mudanças ainda sem commit. Continue de onde parou; caminhos do Mac nas mensagens \
            recentes agora ficam nesta pasta.
            """
    }

    public var stayedPrompt: String {
        """
        A Bridge tentou te levar de volta pro Windows, mas não deu e desfez tudo: você continua no Mac, em \(macFolder), \
        com o código como estava. Continue de onde parou.
        """
    }
}
