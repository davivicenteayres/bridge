import Foundation

public enum ConversationRelation: Sendable, Equatable {
    case same
    case macAhead
    case windowsAhead
    case diverged

    public init(mac: Data, windows: Data) {
        if mac == windows {
            self = .same
        } else if mac.count > windows.count, mac.starts(with: windows) {
            self = .macAhead
        } else if windows.count > mac.count, windows.starts(with: mac) {
            self = .windowsAhead
        } else {
            self = .diverged
        }
    }
}

public struct LeftOnWindows: Sendable, Equatable {
    public var kept: String?
    public var problems: [String]

    public init(kept: String?, problems: [String]) {
        self.kept = kept
        self.problems = problems
    }

    public var notice: String {
        if !problems.isEmpty { return "A travessia continua presa: \(problems.joined(separator: " "))" }
        guard let kept else { return "Pronto: ficou como está no Windows. Não havia conversa sobrando no Mac." }
        return "Pronto: ficou como está no Windows. A conversa que sobrou no Mac está em \(kept)."
    }
}

public struct StuckCrossing: Sendable, Equatable, Identifiable {
    public var record: CrossingRecord
    public var problems: [String]

    public init(record: CrossingRecord, problems: [String]) {
        self.record = record
        self.problems = problems
    }

    public var id: String { record.agent.sessionID }

    public var title: String { "A travessia do \(record.agent.handle) ficou no meio" }

    public var reached: String {
        let last = record.done.last(where: { $0 != .preflight }).map { "O último passo feito foi \"\($0.title)\"." } ?? "Nenhum passo tinha sido feito."
        let undone = (record.undone ?? []).filter { $0 != .preflight }
        return undone.isEmpty ? last : "\(last) A Bridge já desfez parte dela."
    }

    public static func leaveNote(leftovers: String) -> String {
        "\"Deixar como está no Windows\" para o que sobrou dele no Mac, devolve ao Windows a identidade e o que ele já leu, guarda a conversa do Mac em \(leftovers) e apaga o diário da travessia. O Windows e o código ficam como estão agora."
    }
}
