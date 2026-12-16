import Foundation

public enum MacCard {
    public static func agents(background: [Agent], inTerminal: [Agent]) -> [Agent] {
        var seen = Set<String>()
        let ordered = background.filter { !$0.isInTerminal } + inTerminal.filter(\.isInTerminal)
        return ordered.filter { seen.insert($0.id).inserted }
    }

    public static func count(background: Int, inTerminal: Int) -> String? {
        var parts: [String] = []
        if background > 0 { parts.append("\(background) \(background == 1 ? "agente" : "agentes")") }
        if inTerminal > 0 { parts.append("\(inTerminal) no terminal") }
        return parts.isEmpty ? nil : parts.joined(separator: " · ")
    }

    public static let namesInStayLine = 3

    public static func stayLine(_ names: [String]) -> String? {
        switch names.count {
        case 0: return nil
        case 1: return "\(CrossingPlan.subject(names)) fica no Mac: está aberto num terminal."
        case ...namesInStayLine: return "\(CrossingPlan.subject(names)) ficam no Mac: estão abertos num terminal."
        default: return "\(names.count) agentes ficam no Mac: estão abertos num terminal."
        }
    }
}
