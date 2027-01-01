import Foundation

public enum InSight {
    public static func line(_ computers: [HostComputer], paths: [HostMachine: HostPath], standing: HostStanding) -> String? {
        let joined = computers.filter { !$0.waiting }
        guard !joined.isEmpty else { return nil }
        if ComputerHub.cutWord(standing) != nil { return "Os seus outros computadores não veem este. Confira a conta no Perfil." }
        let seeing = joined.filter { one in paths[one.machine].map { $0.how != .noAnswer } == true }
        switch seeing.count {
        case 0: return "Nenhum dos seus outros computadores está vendo este agora."
        case 1: return "À vista de “\(ComputerHub.name(of: seeing[0]))”"
        default: return "À vista de \(seeing.count) computadores"
        }
    }

    public static func asksToOpenAtLogin(_ computers: [HostComputer], isOn: Bool, wasAsked: Bool) -> Bool {
        !isOn && !wasAsked && computers.contains { !$0.waiting }
    }
}

public enum Leaving: Sendable, Equatable {
    case atOnce, asksAboutTheMove, tellsTheOthers

    public static func of(byThePerson: Bool, isMoving: Bool, answersOthers: Bool, wasTold: Bool) -> Self {
        guard byThePerson else { return .atOnce }
        if isMoving { return .asksAboutTheMove }
        return answersOthers && !wasTold ? .tellsTheOthers : .atOnce
    }
}
