import Foundation

public enum CrossingLog {
    public static func line(_ event: CrossingEvent) -> (LogLevel, String) {
        switch event {
        case .step(let step): (.info, "começa \(step.rawValue): \(step.title)")
        case .stepDone(let step): (.info, "terminou \(step.rawValue)")
        case .undoing(let step): (.info, "desfaz \(step.rawValue)")
        case .arrived(let record): (.info, "chegou no Mac\(warnings(record.warnings))")
        case .returned(let error, let problems): (.error, "não atravessou: \(error.description)\(undo(problems))")
        }
    }

    public static func line(_ event: ReturnEvent) -> (LogLevel, String) {
        switch event {
        case .step(let step): (.info, "volta, começa \(step.rawValue): \(step.title)")
        case .stepDone(let step): (.info, "volta, terminou \(step.rawValue)")
        case .undoing(let step): (.info, "volta, desfaz \(step.rawValue)")
        case .back(_, let list): (.info, "voltou pro Windows\(warnings(list))")
        case .stayed(let error, let problems): (.error, "não voltou: \(error.description)\(undo(problems))")
        }
    }

    static func logged(
        _ handle: String, _ onEvent: (@Sendable (CrossingEvent) -> Void)?
    ) -> (@Sendable (CrossingEvent) -> Void)? {
        { event in
            let (level, text) = line(event)
            BridgeLog.write(level, .ponte, "\(handle) · \(text)")
            onEvent?(event)
        }
    }

    static func loggedReturn(
        _ handle: String, _ onEvent: (@Sendable (ReturnEvent) -> Void)? = nil
    ) -> (@Sendable (ReturnEvent) -> Void)? {
        { event in
            let (level, text) = line(event)
            BridgeLog.write(level, .ponte, "\(handle) · \(text)")
            onEvent?(event)
        }
    }

    private static func warnings(_ list: [String]) -> String {
        list.isEmpty ? "" : ", com avisos: " + list.joined(separator: "; ")
    }

    private static func undo(_ problems: [String]) -> String {
        problems.isEmpty ? "" : " · o desfazer deixou: " + problems.joined(separator: "; ")
    }
}
