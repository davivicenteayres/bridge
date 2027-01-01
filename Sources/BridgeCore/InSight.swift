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

    public enum AtLogin: Sendable, Equatable {
        case nothing, asks, waitsForTheSystem
    }

    public static func atLogin(_ computers: [HostComputer], isOn: Bool, waits: Bool, wasAsked: Bool) -> AtLogin {
        guard !wasAsked, computers.contains(where: { !$0.waiting }) else { return .nothing }
        return waits ? .waitsForTheSystem : isOn ? .nothing : .asks
    }
}

public struct WhyItLeaves: Sendable, Equatable {
    public private(set) var why: String?

    public init() {}

    public mutating func theSystemTurnsOff() { why = "o sistema (o Mac vai desligar, reiniciar ou encerrar a conta)" }

    public mutating func goesOn() { self = Self() }

    public mutating func leaves(_ said: String, byThePerson: Bool) { why = byThePerson ? said : why ?? said }
}

public enum Leaving: Sendable, Equatable {
    case atOnce, asksAboutTheMove, tellsTheOthers

    public static func of(byThePerson: Bool, isMoving: Bool, answersOthers: Bool, wasTold: Bool) -> Self {
        guard byThePerson else { return .atOnce }
        if isMoving { return .asksAboutTheMove }
        return answersOthers && !wasTold ? .tellsTheOthers : .atOnce
    }
}
