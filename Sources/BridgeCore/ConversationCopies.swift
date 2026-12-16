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
    public var warnings: [String]

    public init(kept: String?, problems: [String], warnings: [String] = []) {
        self.kept = kept
        self.problems = problems
        self.warnings = warnings
    }

    public var notice: String {
        if !problems.isEmpty { return "A travessia continua presa: \(problems.joined(separator: " "))" }
        let done =
            kept.map { "Pronto: ele está rodando no Windows com a conversa de lá. A do Mac, que também tinha mudado, ficou guardada em \($0)." }
            ?? "Pronto: ele está rodando no Windows, com a conversa mais nova."
        return ([done] + warnings).joined(separator: " ")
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
        "\"Devolver ao Windows\" desfaz a travessia: para o que sobrou dele no Mac, leva de volta a conversa (a mais nova das duas), a identidade e o que ele já leu, põe o código como estava, devolve o assento e religa ele no Windows. Se ele já roda lá, continua rodando. Se a conversa mudou nos dois lados, fica a do Windows e a do Mac é guardada em \(leftovers); se o código do Windows andou depois da travessia, o trabalho novo fica e o commit da travessia fica no histórico."
    }
}
