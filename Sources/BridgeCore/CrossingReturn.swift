import Foundation

// The way back (T1041, spec #689 "Mandar pro Windows"): the T960 crossing the other way, for an agent
// that came from the Windows and runs on the Mac now. Same rules: moved, never copied; all or nothing;
// a journal so a crash halfway is undone on the next launch.
//
//   - the agent's own Claude on the Mac is closed first, so nothing writes the conversation while it moves;
//   - the code goes as a WIP commit on the Mac's branch, pushed by the Mac straight to the WSL (never
//     GitHub), checked out there and the WIP undone, leaving the files as they were;
//   - the conversation, the key and the cursor go back to where they were on the Windows;
//   - the Windows' kiwi gets its seat back with the token kept since the hold (`kiwi seat bind`), so
//     the agent doesn't have to `kiwi join` there, and Claude reopens with `--resume` in its Rex tab;
//   - after it runs there: the WIP leaves the Mac's branch (parked in a ref), the ref the crossing
//     parked on the Windows is deleted, and the journal with the token goes.
//
// A folder marked "nunca sai daqui" (T962) never leaves, and a list that can't be read stops every move.

/// The steps of the way back, in the order they run.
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

    /// The files each moving step takes.
    var kinds: [CrossingFile.Kind] {
        switch self {
        case .moveConversation: [.conversation]
        case .moveKey: [.key]
        case .moveCursor: [.cursor, .seen]
        default: []
        }
    }
}

/// The way back while it runs, inside the crossing's journal.
public struct WayBack: Sendable, Codable, Equatable {
    public var done: [ReturnStep] = []
    /// The Mac's code when it left (its WIP commit, if there were changes).
    public var code: CodeSnapshot?
    /// The Windows' checkout before the code arrived, to put it back.
    public var windowsCheckout: MacCheckout?
    /// Files already on the Windows and gone from the Mac.
    public var moved: [CrossingFile.Kind] = []
    public var startedAt: Date

    public init(startedAt: Date = Date()) { self.startedAt = startedAt }
}

/// What the screen hears while an agent goes back.
public enum ReturnEvent: Sendable, Equatable {
    case step(ReturnStep)
    case stepDone(ReturnStep)
    case undoing(ReturnStep)
    /// It runs on the Windows again; the journal is gone. `warnings` need a look, nothing more.
    case back(CrossingRecord, warnings: [String])
    /// It stays on the Mac (or never left). `undoProblems` lists undos that didn't work.
    case stayed(CrossingError, undoProblems: [String])
}

extension CrossingAgent {
    /// What the agent reads first when it runs on the Windows again. Its seat is already bound there.
    public var returnPrompt: String {
        """
        A Kiwi Bridge te levou de volta do Mac pro Windows. Tua pasta agora é ~/code/\(project) (no Mac era \(macFolder)). \
        O código chegou como estava, com as mudanças ainda sem commit. Teu assento no canal já está ligado a esta sessão, \
        como \(handle): não precisa de `kiwi join`. Siga a tua tarefa de onde parou; caminhos do Mac nas mensagens \
        recentes agora ficam nesta pasta.
        """
    }

    /// When the way back is undone after the agent was closed on the Mac: it opens there again.
    public var stayedPrompt: String {
        """
        A Kiwi Bridge tentou te levar de volta pro Windows, mas não deu e desfez tudo: você continua no Mac, em \(macFolder), \
        com o código como estava. Rode daqui `kiwi join \(channelCode)` pra retomar teu assento no canal como \(handle) \
        e siga a tua tarefa de onde parou.
        """
    }
}
