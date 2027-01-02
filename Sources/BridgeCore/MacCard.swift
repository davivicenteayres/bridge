import Foundation

public enum MacCard {
    public static func agents(background: [Agent], inTerminal: [Agent]) -> [Agent] {
        var seen = Set<String>()
        let ordered = background.filter { !$0.isInTerminal } + inTerminal.filter(\.isInTerminal)
        return ordered.filter { seen.insert($0.id).inserted }
    }

    public static func count(background: Int, inTerminal: Int) -> String? {
        var parts: [String] = []
        if background > 0 { parts.append(Words.Card.agents(count: background)) }
        if inTerminal > 0 { parts.append(Words.Card.terminals(total: String(inTerminal))) }
        return parts.isEmpty ? nil : parts.joined(separator: " · ")
    }

    public static let namesInStayLine = 3

    public static func stayLine(_ names: [String]) -> String? {
        switch names.count {
        case 0: return nil
        case 1: return Words.Card.staysInTerminal(who: Words.subject(names))
        case ...namesInStayLine: return Words.Card.stayInTerminal(who: Words.subject(names))
        default: return Words.Card.manyStay(count: names.count)
        }
    }
}
