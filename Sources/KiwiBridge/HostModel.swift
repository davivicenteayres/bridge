import BridgeCore
import Foundation
import Observation

struct HostComputer: Equatable, Identifiable {
    let machine: HostMachine
    let name: String
    let symbol: String
    var id: String { machine.text }

    static let demo = HostMachine(String(repeating: "02", count: 32)).map { HostComputer(machine: $0, name: "Servidor", symbol: "server.rack") }
}

@MainActor @Observable final class HostModel {
    let phrases: HostPhrases
    private(set) var errands = HostErrands()
    private(set) var lists: [HostMachine: HostAgentList] = [:]
    private(set) var lookProblems: [HostMachine: String] = [:]
    private let desk: any HostDesk

    init(desk: any HostDesk, phrases: HostPhrases) {
        self.desk = desk
        self.phrases = phrases
    }

    func follow() async {
        await desk.start()
        for await event in desk.events { hear(event) }
    }

    func errands(with machine: HostMachine) -> [HostErrand] {
        errands.inSight.filter { $0.request.machine == machine && !isLook($0) }
    }

    func look(at computer: HostComputer) {
        ask(.agents(on: computer.machine), HostShown(agent: "", there: computer.name))
    }

    func ask(_ request: HostRequest, _ shown: HostShown) {
        Task {
            let number = await desk.number()
            errands.add(number, request, shown)
            do throws(HostUnasked) {
                try await desk.ask(request, as: number)
            } catch {
                errands.notAsked(number, error)
                closeLooks()
            }
        }
    }

    func cancel(_ errand: HostErrand) {
        Task { await desk.cancel(errand.number) }
    }

    func dismiss(_ errand: HostErrand) { errands.dismiss(errand.number) }

    func reason(_ box: HostBox) -> String? {
        guard let errand = errands.inSight.first(where: { $0.number == box.errand && !$0.isOver }) else { return nil }
        errands.confirming(box.errand, true)
        return phrases.reason(box, errand.shown)
    }

    func line(_ errand: HostErrand) -> String {
        if let why = errand.notAsked { return phrases.notAsked(why, errand.shown) }
        guard let ended = errand.ended else { return phrases.step(errand.step, of: errand.request, errand.shown) }
        return phrases.end(ended, of: errand.request, errand.shown) ?? ""
    }

    func hear(_ event: HostEvent) {
        errands.hear(event)
        closeLooks()
        guard case .news(let number, .ended) = event, let errand = errands.inSight.first(where: { $0.number == number }),
            let machine = errand.request.machine
        else { return }
        ask(.agents(on: machine), HostShown(agent: "", there: errand.shown.there))
    }

    private func closeLooks() {
        for errand in errands.inSight where isLook(errand) && errand.isOver {
            if let machine = errand.request.machine {
                if case .done(.agents(let list)) = errand.ended {
                    lists[machine] = list
                    lookProblems[machine] = nil
                } else {
                    lookProblems[machine] = line(errand)
                }
            }
            errands.dismiss(errand.number)
        }
    }

    private func isLook(_ errand: HostErrand) -> Bool {
        if case .agents = errand.request { true } else { false }
    }
}
