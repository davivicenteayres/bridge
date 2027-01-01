import Testing

@testable import BridgeCore

struct InSightTests {
    private let one = HostMachine(String(repeating: "01", count: 32))!
    private let two = HostMachine(String(repeating: "02", count: 32))!

    private func computer(_ machine: HostMachine, _ name: String, waiting: Bool = false) -> HostComputer {
        HostComputer(machine: machine, name: name, system: .linux, controls: false, waiting: waiting)
    }

    @Test func itOnlySaysItIsSeenByWhoReallySeesIt() {
        let both = [computer(one, "Casa"), computer(two, "Servidor")]
        let paths = { (here: HostPath.How, there: HostPath.How) in
            [one: HostPath(machine: one, how: here), two: HostPath(machine: two, how: there)]
        }
        #expect(InSight.line([], paths: [:], standing: .fine) == nil)
        #expect(InSight.line([computer(one, "Casa", waiting: true)], paths: paths(.direct, .direct), standing: .fine) == nil)
        #expect(InSight.line(both, paths: paths(.direct, .internet), standing: .fine) == "À vista de 2 computadores")
        #expect(InSight.line(both, paths: paths(.noAnswer, .internet), standing: .loosens(at: 9)) == "À vista de “Servidor”")
        for none in [paths(.noAnswer, .noAnswer), [:]] {
            #expect(InSight.line(both, paths: none, standing: .fine)?.hasPrefix("Nenhum") == true)
        }
        for standing in [HostStanding.cut, .anotherAccount] {
            #expect(InSight.line(both, paths: paths(.direct, .direct), standing: standing)?.contains("conta") == true)
        }
    }

    @Test func theQuestionComesOnceAndOnlyWithAComputerJoined() {
        let joined = [computer(one, "Casa")]
        #expect(InSight.asksToOpenAtLogin(joined, isOn: false, wasAsked: false))
        #expect(!InSight.asksToOpenAtLogin(joined, isOn: true, wasAsked: false))
        #expect(!InSight.asksToOpenAtLogin(joined, isOn: false, wasAsked: true))
        #expect(!InSight.asksToOpenAtLogin([computer(one, "Casa", waiting: true)], isOn: false, wasAsked: false))
    }

    @Test func onlyAPersonIsAskedBeforeLeaving() {
        for (moving, answers, told) in [(true, true, false), (false, true, false), (true, false, true)] {
            #expect(Leaving.of(byThePerson: false, isMoving: moving, answersOthers: answers, wasTold: told) == .atOnce)
        }
        #expect(Leaving.of(byThePerson: true, isMoving: true, answersOthers: true, wasTold: false) == .asksAboutTheMove)
        #expect(Leaving.of(byThePerson: true, isMoving: false, answersOthers: true, wasTold: false) == .tellsTheOthers)
        #expect(Leaving.of(byThePerson: true, isMoving: false, answersOthers: true, wasTold: true) == .atOnce)
        #expect(Leaving.of(byThePerson: true, isMoving: false, answersOthers: false, wasTold: false) == .atOnce)
    }
}
