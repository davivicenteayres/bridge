import AppKit
@testable import BridgeCore
import SwiftUI
import Testing

@testable import KiwiBridge

private final class QuietDesk: HostDesk {
    let events: AsyncStream<HostEvent>
    init() { (events, _) = AsyncStream.makeStream() }
    func start() async {}
    func stop() async {}
    func resume() async {}
    func number() async -> UInt64 { 1 }
    func ask(_ request: HostRequest, as errand: UInt64) async throws(HostUnasked) { throw .notOpen }
    func cancel(_ errand: UInt64) async {}
    func typed(_ number: String, for errand: UInt64) async -> Bool { false }
    func goesOn(_ errand: UInt64) {}
    func watch(_ isWatched: Bool) async {}
}

private actor CountingDesk: HostDesk {
    nonisolated let events: AsyncStream<HostEvent>
    private(set) var asked: [UInt64] = []
    private var last: UInt64 = 0
    init() { (events, _) = AsyncStream.makeStream() }
    func start() {}
    func stop() {}
    func resume() {}
    func number() -> UInt64 {
        last += 1
        return last
    }
    private(set) var looks: [UInt64] = []
    func ask(_ request: HostRequest, as errand: UInt64) {
        asked.append(errand)
        if case .agents = request { looks.append(errand) }
    }
    func cancel(_ errand: UInt64) {}
    func typed(_ number: String, for errand: UInt64) -> Bool { false }
    private(set) var watched: [Bool] = []
    func goesOn(_ errand: UInt64) {}
    func watch(_ isWatched: Bool) { watched.append(isWatched) }
}

@MainActor @Suite("O painel de outro computador", .serialized)
struct HostPanelTests {
    private static let resources = URL(filePath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent().appending(path: "Resources")
    private let phrases: HostPhrases
    private let computer: HostComputer

    init() throws {
        phrases = try #require(HostPhrases.load(Self.resources.appending(path: "\(HostPhrases.folder)/\(HostPhrases.fileName).json")))
        computer = try #require(HostComputer.demo)
    }

    private func until(_ isTrue: () -> Bool) async throws {
        for _ in 0..<1000 where !isTrue() { try await Task.sleep(for: .milliseconds(5)) }
        #expect(isTrue())
    }

    private var landing: HostLanding { HostLanding(name: "x", preset: "builder") }

    @Test("pedir, acompanhar e ver a lista mudar")
    func aRequestChangesTheList() async throws {
        let model = HostModel(desk: DemoHostDesk { _ in await Task.yield() }, phrases: phrases)
        let following = Task { await model.follow() }
        defer { following.cancel() }
        let watching = Task { await model.watch(computer, every: .seconds(600)) }
        defer { watching.cancel() }
        try await until { model.lists[computer.machine]?.agents.count == 4 }
        #expect(model.errands.inSight.isEmpty)
        model.ask(.bringHere(from: computer.machine, agent: "2", landing), HostShown(agent: "web-server-rev", there: "Servidor"))
        try await until { model.lists[computer.machine]?.agents.count == 3 }
        let errand = try #require(model.errands(with: computer.machine).first)
        #expect(errand.isGood && model.line(errand) == "“web-server-rev” chegou aqui e já está ligado.")
        model.dismiss(errand)
        #expect(model.errands(with: computer.machine).isEmpty)
    }

    @Test("um pedido que nem sai diz porquê, e a lista também")
    func whatNeverLeavesSaysWhy() async throws {
        let model = HostModel(desk: QuietDesk(), phrases: phrases)
        model.look(at: computer)
        try await until { model.lookProblems[computer.machine] != nil }
        #expect(model.errands.inSight.isEmpty)
        model.ask(.stop(on: computer.machine, agent: "1"), HostShown(agent: "a", there: "b"))
        try await until { model.errands(with: computer.machine).first?.isOver == true }
        #expect(model.errands(with: computer.machine).first.map(model.line)?.hasSuffix("Nada mudou.") == true)
    }

    @Test("a caixa que falha deixa tentar de novo, com o mesmo pedido; quem disse que não fica por ali")
    func aFailedBoxMayBeTriedAgain() async throws {
        let send = HostRequest.sendAway(to: computer.machine, agent: "1", landing)
        let stop = HostRequest.stop(on: computer.machine, agent: "1")
        let say = HostRequest.say(on: computer.machine, agent: "1", text: "olá")
        for (request, ended, may) in [
            (send, HostEnded.moved(.stayed(.boxFailed)), true), (stop, .boxFailed, true), (say, .boxFailed, false),
            (send, .moved(.stayed(.notConfirmed)), false), (stop, .notConfirmed, false),
        ] {
            let desk = CountingDesk()
            let model = HostModel(desk: desk, phrases: phrases)
            model.ask(request, HostShown(agent: "a", there: "b"))
            try await until { !model.errands(with: computer.machine).isEmpty }
            let first = try #require(model.errands(with: computer.machine).first)
            model.hear(.news(errand: first.number, .ended(ended)))
            let over = try #require(model.errands(with: computer.machine).first)
            #expect(over.isOver && over.mayTryAgain == may, "\(ended)")
            guard may else { continue }
            model.tryAgain(over)
            try await until { model.errands(with: computer.machine).first.map { $0.number != first.number } == true }
            let again = model.errands(with: computer.machine)
            #expect(again.count == 1 && again[0].request == request && !again[0].isOver)
        }
    }

    private func asked(_ desk: CountingDesk, _ count: Int) async throws {
        for _ in 0..<1000 where await desk.asked.count < count { try await Task.sleep(for: .milliseconds(5)) }
        #expect(await desk.asked.count == count)
    }

    private func looked(_ desk: CountingDesk, _ count: Int) async throws -> UInt64 {
        for _ in 0..<1000 where await desk.looks.count < count { try await Task.sleep(for: .milliseconds(5)) }
        #expect(await desk.looks.count == count)
        return try #require(await desk.looks.last)
    }

    @Test("a lista é pedida de novo quando o anfitrião volta e quando algo se resolve, nunca duas ao mesmo tempo")
    func theListIsAskedAgain() async throws {
        let desk = CountingDesk()
        let model = HostModel(desk: desk, phrases: phrases)
        let watching = Task { await model.watch(computer, every: .seconds(600)) }
        defer { watching.cancel() }
        let first = try await looked(desk, 1)
        model.look(at: computer)
        model.hear(.settled(crossing: "x", .arrived(.awake)))
        model.hear(.settled(crossing: "y", .arrived(.awake)))
        try await Task.sleep(for: .milliseconds(50))
        #expect(try await looked(desk, 1) == first)
        model.hear(.news(errand: first, .ended(.noRoad)))
        #expect(model.lookProblems[computer.machine] != nil)
        let second = try await looked(desk, 2)
        model.hear(.closed(.hostGone, left: [second]))
        try await Task.sleep(for: .milliseconds(50))
        #expect(try await looked(desk, 2) == second)
        model.hear(.ready)
        _ = try await looked(desk, 3)
    }

    @Test("quem foi esquecido deixa de ser destino, mesmo que estivesse escolhido")
    func aForgottenOneIsNoDestination() throws {
        let model = HostModel(desk: QuietDesk(), phrases: phrases)
        let machine = try #require(HostMachine(String(repeating: "09", count: 32)))
        let gone = HostComputer(machine: machine, name: "Loja", system: .windows, controls: false, waiting: false)
        func seen() -> (shown: [String], other: HostMachine?) {
            let hub = HubAround(host: model, computers: model.computers, chosen: .constant(machine.text), join: {})
            let home = ComputerHub.Home(name: "Windows", drawn: .desk, reach: .silent)
            return (hub.spokes(home).map(\.id), hub.other(home)?.machine)
        }
        model.hear(.computers([computer, gone]))
        #expect(seen().shown == [ComputerHub.home, computer.machine.text, machine.text] && seen().other == machine)
        model.hear(.computers([computer]))
        #expect(seen().shown == [ComputerHub.home, computer.machine.text] && seen().other == nil)
    }

    @Test("o caminho de cada um fica guardado até o anfitrião cair, e o anfitrião sabe, por ordem, se a Ponte está à vista")
    func theWayIsKept() async throws {
        let desk = CountingDesk()
        let model = HostModel(desk: desk, phrases: phrases)
        model.hear(.path(HostPath(machine: computer.machine, how: .direct)))
        model.hear(.reach(HostReach(server: .noAnswer)))
        #expect(model.paths[computer.machine]?.how == .direct && model.reach?.server == .noAnswer)
        let spoke = ComputerHub.spokes(home: nil, computers: [computer], lists: [:], problems: [], paths: model.paths).first
        #expect(spoke?.line == "Ligado direto" && spoke?.isLinked == true)
        model.hear(.closed(.hostGone, left: []))
        #expect(model.paths.isEmpty && model.reach == nil)
        for isWatched in [true, false, true] { model.watchAll(isWatched) }
        for _ in 0..<100 where await desk.watched.count < 3 { try await Task.sleep(for: .milliseconds(10)) }
        #expect(await desk.watched == [true, false, true])
    }

    @Test("com o painel à vista a lista renova-se, e com o anfitrião em baixo não")
    func theListIsRenewed() async throws {
        let desk = CountingDesk()
        let model = HostModel(desk: desk, phrases: phrases)
        let watching = Task { await model.watch(computer, every: .milliseconds(10)) }
        defer { watching.cancel() }
        try await asked(desk, 1)
        model.hear(.news(errand: 1, .ended(.noRoad)))
        try await asked(desk, 2)
        model.hear(.closed(.hostGone, left: [2]))
        try await Task.sleep(for: .milliseconds(100))
        try await asked(desk, 2)
    }

    @Test("uma falha não esconde a lista que já havia, nem perde o que se escrevia")
    func aFailureKeepsTheList() async throws {
        let desk = CountingDesk()
        let model = HostModel(desk: desk, phrases: phrases)
        let agent = HostAgentList.Agent(
            kind: .claude, id: "1", name: "docs-1", project: "docs", shown: .waiting, inTerminal: false, canStop: true, runningSinceMs: nil,
            messagesWaiting: 0, isMoving: false)
        let list = HostAgentList(agents: [agent], leftOut: 0, presets: [], projects: [], lastMessages: [])
        func panel() -> HostPanel { HostPanel(computer: computer, model: model, mine: [], presetsHere: [], projectsHere: []) }
        func height() -> Double { NSHostingView(rootView: panel().frame(width: 836)).fittingSize.height }
        model.look(at: computer)
        try await asked(desk, 1)
        #expect(model.looking.contains(computer.machine))
        model.hear(.news(errand: 1, .ended(.done(.agents(list)))))
        #expect(!model.looking.contains(computer.machine))
        let before = height()
        model.keepDraft("olá", to: "1", on: computer.machine)
        model.look(at: computer)
        try await asked(desk, 2)
        model.hear(.news(errand: 2, .ended(.noRoad)))
        #expect(model.lists[computer.machine] == list && model.lookProblems[computer.machine] != nil)
        #expect(height() > before + 20)
        #expect(panel().isOld && panel().warning == nil)
        let listed = try #require(model.listedAt[computer.machine])
        model.look(at: computer)
        try await asked(desk, 3)
        model.hear(.news(errand: 3, .ended(.noRoad)))
        #expect(model.listedAt[computer.machine] == listed)
        #expect(HostPanel.old(listed, now: listed + 59) == "Vistos há menos de 1 minuto. Podem ter mudado.")
        #expect(HostPanel.old(listed, now: listed + 185) == "Vistos há 3 minutos. Podem ter mudado.")
        #expect(model.draft(to: "1", on: computer.machine) == "olá")
        model.look(at: computer)
        try await asked(desk, 4)
        model.hear(.news(errand: 4, .ended(.done(.agents(list)))))
        #expect(model.lookProblems[computer.machine] == nil && height() == before && !panel().isOld)
        model.look(at: computer)
        try await asked(desk, 5)
        model.hear(.news(errand: 5, .ended(.done(.notDone(.noClaudeOnServer)))))
        #expect(panel().isOld && panel().warning == model.lookProblems[computer.machine] && panel().warning != nil)
        model.look(at: computer)
        try await asked(desk, 6)
        model.hear(.news(errand: 6, .ended(.notSent)))
        #expect(panel().isOld && panel().warning == nil)
        model.ask(.stop(on: computer.machine, agent: "1"), HostShown(agent: "docs-1", there: "Servidor"))
        try await asked(desk, 7)
        model.hear(.news(errand: 7, .ended(.notSent)))
        #expect(model.errands(with: computer.machine).first.map(model.line) == "Não consegui mandar o pedido a Servidor. Nada mudou.")
        model.hear(.path(HostPath(machine: computer.machine, how: .noAnswer, lastSeen: nil)))
        #expect(panel().isOld)
    }

    @Test("sem agentes, só diz que está ligada quando o outro respondeu")
    func aQuietComputerSaysItIsOn() {
        #expect(HostPanel.nobody(isListed: true, answers: true) == "Ligada. Nenhum agente aberto.")
        #expect(HostPanel.nobody(isListed: true, answers: false) == "Nenhum agente aberto.")
        #expect(HostPanel.nobody(isListed: false, answers: true) == "Procurando os agentes…")
    }

    @Test("sem o Claude no outro, não se abre nem se leva nada, mesmo com a lista antiga à vista")
    func nothingOpensWithoutClaude() async throws {
        let desk = CountingDesk()
        let model = HostModel(desk: desk, phrases: phrases)
        let presets = [HostAgentList.Preset(id: "docs", name: "Docs", skipsPermissions: false)]
        let list = HostAgentList(agents: [], leftOut: 0, presets: presets, projects: [], lastMessages: [])
        let panel = HostPanel(computer: computer, model: model, mine: [], presetsHere: [], projectsHere: [])
        #expect(!panel.canOpen)
        for (at, (ended, opens)) in [
            (HostEnded.done(.agents(list)), true), (.done(.notDone(.noClaudeOnServer)), false), (.done(.agents(list)), true), (.noRoad, true),
        ].enumerated() {
            model.look(at: computer)
            try await asked(desk, at + 1)
            model.hear(.news(errand: UInt64(at + 1), .ended(ended)))
            #expect(model.lists[computer.machine] == list && panel.canOpen == opens)
        }
    }

    @Test("depois de reabrir, o aviso vai buscar os nomes às mudanças guardadas, uma de cada vez")
    func theWarningLearnsItsNames() async throws {
        let desk = CountingDesk()
        let model = HostModel(desk: desk, phrases: phrases)
        model.hear(.settled(crossing: "x", .unsettled(.twoAwake)))
        #expect(model.warnings.first?.text.contains("um agente") == true)
        try await asked(desk, 1)
        let landing = #"{"kind":"claude","name":"docs-1","preset":"builder"}"#
        let left = #"{"skipsPermissions":false,"readsOutside":false}"#
        let one = #"{"id":"x","with":"\#(computer.id)","agent":"1","phase":"paused","since":1,"landing":\#(landing),"leftOut":\#(left)}"#
        let kept = #"{"crossings":{"known":[\#(one)],"unreadable":0,"kept":[],"stuck":[]}}"#
        let ended = try JSONDecoder().decode(HostEnded.self, from: Data(kept.utf8))
        model.hear(.news(errand: 1, .ended(ended)))
        #expect(model.warnings.first?.text == "“docs-1” está ligado aqui e em outro computador. Pare um dos dois.")
        model.hear(.computers([computer]))
        #expect(model.computers == [computer] && model.name(of: computer.machine) == "Servidor")
        #expect(model.warnings.first?.text == "“docs-1” está ligado aqui e em Servidor. Pare um dos dois.")
        #expect(model.withoutComputer.isEmpty)
        model.hear(.settled(crossing: "x", .unsettled(.twoAwake)))
        model.hear(.settled(crossing: "x", .unsettled(.twoAwake)))
        try await asked(desk, 2)
    }

    @Test("um agente parado tem botão, que some enquanto se pede e volta a perguntar no fim")
    func aStuckAgentHasItsButton() async throws {
        let desk = CountingDesk()
        let model = HostModel(desk: desk, phrases: phrases)
        model.hear(.ready)
        try await asked(desk, 1)
        func one(_ may: String, _ id: String) -> String {
            #"{"crossing":"\#(id)","with":"\#(computer.id)","agent":"\#(id)","name":"docs-1","may":"\#(may)"}"#
        }
        let all = [one("turnOn", "a"), one("turnOnAnyway", "b"), one("cancel", "c")].joined(separator: ",")
        let kept = #"{"crossings":{"known":[],"unreadable":2,"kept":[],"stuck":[\#(all)]}}"#
        model.hear(.news(errand: 1, .ended(try JSONDecoder().decode(HostEnded.self, from: Data(kept.utf8)))))
        #expect(model.stuck.map(\.may) == [.turnOn, .turnOnAnyway, .cancel] && model.unreadable == 2)
        #expect(
            model.stuck.map(\.request) == [
                .turnOnHere(crossing: "a", may: .turnOn), .turnOnHere(crossing: "b", may: .turnOnAnyway), .cancelComing(crossing: "c"),
            ])
        model.unstick(model.stuck[0])
        try await asked(desk, 2)
        #expect(model.stuck.map(\.may) == [.turnOnAnyway, .cancel])
        model.hear(.news(errand: 2, .ended(.here(.back))))
        #expect(model.withoutComputer.map(\.isGood) == [true])
        try await asked(desk, 3)
    }

    @Test("com a janela à vista, os agentes parados são perguntados outra vez sozinhos")
    func theStuckOnesAreAskedAgain() async throws {
        let desk = CountingDesk()
        let model = HostModel(desk: desk, phrases: phrases)
        model.hear(.computers([computer]))
        model.watchAll(true, every: .milliseconds(20))
        try await asked(desk, 1)
        model.hear(.news(errand: 1, .ended(.noRoad)))
        try await asked(desk, 2)
        model.watchAll(false)
        model.hear(.news(errand: 2, .ended(.noRoad)))
        try await Task.sleep(for: .milliseconds(100))
        try await asked(desk, 2)
    }

    @Test("sem computadores juntados, o bridge-host nunca abre")
    func nothingOpensWithoutAList() async throws {
        let folder = FileManager.default.temporaryDirectory.appending(path: "kb-host-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        let mark = folder.appending(path: "aberto")
        let program = folder.appending(path: "bridge-host")
        try Data("#!/bin/sh\n/usr/bin/touch '\(mark.path)'\n".utf8).write(to: program)
        try FileManager.default.setAttributes([.posixPermissions: 0o755], ofItemAtPath: program.path)
        #expect(HostModel.here(in: folder, program: nil, phrases: phrases) == nil)
        let without = try #require(HostModel.here(in: folder, program: program, phrases: phrases))
        without.start()
        try await Task.sleep(for: .milliseconds(400))
        #expect(!FileManager.default.fileExists(atPath: mark.path))
        try Data("{}".utf8).write(to: folder.appending(path: "computers.json"))
        let within = try #require(HostModel.here(in: folder, program: program, phrases: phrases))
        within.start()
        try await until { FileManager.default.fileExists(atPath: mark.path) }
    }

    @Test("uma mensagem que de certeza não saiu volta ao balão; a que pode ter saído não")
    func theTextComesBack() async throws {
        let say = HostRequest.say(on: computer.machine, agent: "1", text: "olá")
        let shown = HostShown(agent: "docs-1", there: "Servidor")
        let ends: [(HostEnded, String)] = [
            (.noRoad, "olá"), (.notSent, "olá"), (.cancelled, "olá"), (.refused(.badMessage), "olá"), (.done(.notDone(.badMessage)), "olá"),
            (.unsure, ""), (.refused(.unsure), ""), (.done(.notDone(.unsure)), ""), (.done(.said(.delivered)), ""),
        ]
        for (end, back) in ends {
            let desk = CountingDesk()
            let model = HostModel(desk: desk, phrases: phrases)
            model.ask(say, shown)
            try await asked(desk, 1)
            model.hear(.news(errand: 1, .ended(end)))
            #expect(model.draft(to: "1", on: computer.machine) == back, "\(end)")
        }
        let closed = HostModel(desk: QuietDesk(), phrases: phrases)
        closed.ask(say, shown)
        try await until { closed.draft(to: "1", on: computer.machine) == "olá" }
        let desk = CountingDesk()
        let writing = HostModel(desk: desk, phrases: phrases)
        writing.ask(say, shown)
        try await asked(desk, 1)
        writing.keepDraft("outra", to: "1", on: computer.machine)
        writing.hear(.news(errand: 1, .ended(.noRoad)))
        #expect(writing.draft(to: "1", on: computer.machine) == "outra")
    }

    private func ponte(_ app: AppModel, _ host: HostModel?) throws -> (size: CGSize, picture: Data) {
        let page = BridgeView().environment(app).environment(host)
            .frame(width: PresetsWidthTests.room)
        let view = NSHostingView(rootView: page.background(.white))
        view.appearance = NSAppearance(named: .aqua)
        let neverShown = NSWindow(contentRect: .zero, styleMask: .borderless, backing: .buffered, defer: true)
        neverShown.isReleasedWhenClosed = false
        neverShown.contentView = view
        view.frame = NSRect(origin: .zero, size: view.fittingSize)
        view.layoutSubtreeIfNeeded()
        let drawn = try draw(view, "ponte-\(host == nil ? "antes" : "depois")")
        return (view.fittingSize, try #require(drawn.tiffRepresentation))
    }

    @Test("sem computadores juntados, a aba Ponte fica igual")
    func thePonteIsAsItWas() async throws {
        let folder = FileManager.default.temporaryDirectory.appending(path: "kb-sem-lista-\(UUID().uuidString)")
        let app = AppModel(demo: true)
        let host = try #require(HostModel.here(in: folder, program: URL(filePath: "/usr/bin/false"), phrases: phrases))
        host.start()
        try await Task.sleep(for: .milliseconds(200))
        let before = try ponte(app, nil)
        let after = try ponte(app, host)
        #expect(before.size.height > 200 && before.size == after.size && before.picture == after.picture)
        host.hear(.settled(crossing: "x", .unsettled(.twoAwake)))
        #expect(try ponte(app, host).size.height > before.size.height)
    }

    @Test("um fim que deixa algo por resolver não leva visto verde")
    func onlyACleanEndIsGood() {
        func isGood(_ ended: HostEnded) -> Bool {
            var errands = HostErrands()
            errands.add(1, .stop(on: computer.machine, agent: "1"), HostShown(agent: "a", there: "b"))
            errands.hear(.news(errand: 1, .ended(ended)))
            return errands.inSight.first?.isGood == true
        }
        #expect(isGood(.done(.stopped(.init(stillListed: false)))))
        #expect(!isGood(.done(.stopped(.init(stillListed: true)))))
        #expect(isGood(.done(.opened(.init(name: "a", withoutReading: false)))))
        #expect(!isGood(.done(.opened(.init(name: "a", withoutReading: true)))))
    }

    @Test("a folha diz logo que um nome não serve, e só escolhe o preset quando é o único")
    func theFormSaysWhatIsWrong() {
        #expect(HostLanding.nameProblem("o meu agente") == nil && HostLanding.nameProblem(String(repeating: "é", count: 80)) == nil)
        #expect(["-x", String(repeating: "a", count: 81), "a\u{7}b"].allSatisfy { HostLanding.nameProblem($0) != nil })
        #expect(HostOpening.nameProblem("docs-1") == nil && HostOpening.nameProblem("o meu agente") != nil)
        let one = HostAgentList.Preset(id: "a", name: "A", skipsPermissions: true)
        let two = HostAgentList.Preset(id: "b", name: "B", skipsPermissions: false)
        #expect(HostFormSheet.firstChoice(of: [one, two]) == "" && HostFormSheet.firstChoice(of: [one]) == "a")
    }

    @Test("dois ligados avisa mesmo sem computador escolhido")
    func theWarningNeedsNoComputer() {
        let model = HostModel(desk: QuietDesk(), phrases: phrases)
        model.hear(.settled(crossing: "x", .unsettled(.twoAwake)))
        model.hear(.settled(crossing: "y", .unsettled(.twoAwake)))
        #expect(model.warnings.map(\.id) == ["x", "y"])
        model.hear(.settled(crossing: "x", .arrived(.awake)))
        model.hear(.settled(crossing: "y", .arrived(.awake)))
        #expect(model.warnings.isEmpty)
    }

    @Test("a caixa só tem frase com o pedido à vista")
    func theBoxNeedsTheRequest() async throws {
        let model = HostModel(desk: DemoHostDesk { _ in try? await Task.sleep(for: .seconds(60)) }, phrases: phrases)
        let bridge = try #require(BridgeName(String(repeating: "ab", count: 16)))
        let request = HostRequest.sendAway(to: computer.machine, agent: "1", landing)
        let box = HostBox(errand: 1, request: request, shows: .request, bridge: bridge, text: "")
        #expect(model.reason(box) == nil)
        model.ask(request, HostShown(agent: "docs", there: "Servidor"))
        try await until { model.errands.inSight.count == 1 }
        #expect(model.reason(box) == "levar o agente “docs” para o computador “Servidor”")
        #expect(model.errands.inSight.first?.step == .confirming)
        model.hear(.answered(errand: 1))
        #expect(model.errands.inSight.first?.step == .asking)
        model.hear(.news(errand: 1, .ended(.cancelled)))
        #expect(model.reason(box) == nil)
    }

    @Test("um tipo de agente que esta Bridge não conhece fica à vista, sem botões, e pede para atualizar")
    func anUnknownKindIsSeenAndLeftAlone() async throws {
        let desk = CountingDesk()
        let model = HostModel(desk: desk, phrases: phrases)
        let known = HostAgentList.Preset(id: "docs", name: "Docs", skipsPermissions: false)
        let newer = HostAgentList.Preset(kind: .unknown, id: "novo", name: "Novo", skipsPermissions: false)
        let panel = HostPanel(computer: computer, model: model, mine: [], presetsHere: [], projectsHere: [])
        for (at, (presets, opens)) in [([known, newer], true), ([newer], false), ([known], true)].enumerated() {
            let list = HostAgentList(agents: [], leftOut: 0, presets: presets, projects: [], lastMessages: [])
            model.look(at: computer)
            try await asked(desk, at + 1)
            model.hear(.news(errand: UInt64(at + 1), .ended(.done(.agents(list)))))
            #expect(panel.canOpen == opens && panel.presets(for: .open) == presets.filter { $0 == known })
            #expect(panel.noPresets?.contains("Atualize a Bridge daqui") == (presets == [known] ? nil : true))
        }
    }

    @Test("a folha desenha-se, e na demonstração há um agente daqui para levar", arguments: ["open", "bring", "send"])
    func theFormIsDrawn(name: String) async throws {
        let story = DemoStory.load(Self.resources.appending(path: "\(DemoStory.fileName).json"))
        let mine = HostPanel.movable(story.sessions(on: .mac, now: Date()))
        let session = try #require(mine.first)
        let model = HostModel(desk: DemoHostDesk(), phrases: phrases)
        let agent = HostAgentList.Agent(
            kind: .claude, id: "1", name: "docs-1", project: "docs", shown: .waiting, inTerminal: false, canStop: true, runningSinceMs: nil,
            messagesWaiting: 0, isMoving: false)
        let presets = [HostAgentList.Preset(id: "builder", name: "Builder", skipsPermissions: true)]
        #expect(["open", "bring", "send"].allSatisfy { HostPanel.form(named: $0, theirs: [], mine: mine)?.id == nil })
        let form = try #require(HostPanel.form(named: name, theirs: [agent], mine: [session]))
        let sheet = HostFormSheet(form: form, computer: computer, model: model, presets: presets, projects: ["docs"], chosen: "builder")
        let host = NSHostingView(rootView: sheet.background(.white))
        host.appearance = NSAppearance(named: .aqua)
        let neverShown = NSWindow(contentRect: .zero, styleMask: .borderless, backing: .buffered, defer: true)
        neverShown.isReleasedWhenClosed = false
        neverShown.contentView = host
        host.frame = NSRect(origin: .zero, size: host.fittingSize)
        host.layoutSubtreeIfNeeded()
        try await Task.sleep(for: .milliseconds(100))
        host.frame.size = host.fittingSize
        host.layoutSubtreeIfNeeded()
        #expect(host.fittingSize.width == 480)
        let controls = PresetsWidthTests().controls(in: host)
        #expect(!controls.isEmpty)
        for control in controls {
            let frame = control.convert(control.bounds, to: host)
            #expect(frame.minX >= 0 && frame.maxX <= 480)
        }
        let drawn = try draw(host, "folha-\(name)")
        #expect(!neverShown.isVisible && drawn.colorAt(x: 4, y: 4)?.alphaComponent == 1)
    }

    @discardableResult private func draw(_ host: NSView, _ name: String) throws -> NSBitmapImageRep {
        let bitmap = try #require(host.bitmapImageRepForCachingDisplay(in: host.bounds))
        host.cacheDisplay(in: host.bounds, to: bitmap)
        if let folder = ProcessInfo.processInfo.environment["KB_PANEL_TO"] {
            try bitmap.representation(using: .png, properties: [:])?.write(to: URL(filePath: folder).appending(path: "\(name).png"))
        }
        return bitmap
    }

    @Test("cabe na janela mínima", arguments: [1, 1.5])
    func itFits(scale: Double) async throws {
        let model = HostModel(desk: DemoHostDesk { _ in try? await Task.sleep(for: .seconds(60)) }, phrases: phrases)
        let following = Task { await model.follow() }
        defer { following.cancel() }
        model.look(at: computer)
        model.ask(.bringHere(from: computer.machine, agent: "2", landing), HostShown(agent: "web-server-rev", there: "Servidor"))
        try await until { model.lists[computer.machine] != nil && model.errands(with: computer.machine).count == 1 }
        let width = PresetsWidthTests.room
        let page = HostPanel(computer: computer, model: model, mine: [], presetsHere: Preset.builtIns, projectsHere: [])
            .environment(\.textScale, scale).modifier(DefaultFont(scale: scale)).frame(width: width)
        let host = NSHostingView(rootView: page)
        host.frame = NSRect(x: 0, y: 0, width: width, height: 600)
        host.layoutSubtreeIfNeeded()
        let controls = PresetsWidthTests().controls(in: host)
        for control in controls {
            let frame = control.convert(control.bounds, to: host)
            #expect(frame.minX >= 0 && frame.maxX <= width)
        }
        try draw(host, "painel-\(scale)")
    }

    @Test("a folha vê o código uma vez, e o que não dá para levar diz porquê")
    func theSheetLooksAtTheCode() async throws {
        let model = HostModel(desk: DemoHostDesk { _ in }, phrases: phrases)
        let tree = try #require(HostTree(String(repeating: "ab", count: 20)))
        let key = HostCodeKey(machine: computer.machine, agent: "2")
        model.lookAtCode(key, there: "Servidor")
        #expect(model.codes[key] == .looking)
        try await until { model.errands.inSight.count == 1 }
        #expect(model.errands(with: computer.machine).isEmpty)
        let code = HostCode(folder: "side-project", branch: "work", seen: tree, new: ["docs/new.md"], moreNew: 3, others: 2, someoneElse: true)
        model.hear(.news(errand: 1, .ended(.code(code))))
        #expect(model.codes[key] == .seen(code))
        #expect(
            phrases.code(code, isComing: true) == [
                "Vem a branch “work”, com o que ainda não tem commit.", "Arquivos mudados: 2.", "Arquivos novos: docs/new.md e mais 3.",
                "Outro agente trabalha nessa pasta. O trabalho dele também vem.", "O que o .gitignore esconde, como .env, não vem.",
                "Os arquivos ficam também na pasta de onde saem. Se você mudar os dois lados, vai ter de escolher.",
            ])
        model.lookAtCode(key, there: "Servidor")
        try await until { model.errands.inSight.count == 1 }
        model.hear(.news(errand: 2, .ended(.refused(.codeNotThere))))
        #expect(model.codes[key] == .not("Só a conversa vem: a pasta desse projeto não tem Git nesse computador."))
        #expect(model.lookProblems.isEmpty)
    }

    @Test("o projeto que falta é oferecido, e o que já existe é escolhido sozinho")
    func theProjectThatIsMissing() throws {
        let tree = try #require(HostTree(String(repeating: "ab", count: 20)))
        let seen = HostCodeSeen.seen(HostCode(folder: "docs", branch: "work", seen: tree))
        #expect(HostProject.first(for: seen, named: nil, among: ["outro"]) == .new("docs"))
        #expect(HostProject.first(for: seen, named: nil, among: ["Docs"]) == .listed("Docs"))
        #expect(HostProject.first(for: seen, named: "outro", among: ["outro"]) == .listed("outro"))
        #expect(HostProject.first(for: .looking, named: nil, among: ["docs"]) == .standard)
        #expect(HostProject.toMake(seen, among: ["Docs"]) == nil && HostProject.toMake(seen, among: []) == "docs")
        #expect(phrases.makes("docs", "Servidor", isComing: false).hasPrefix("“docs” ainda não existe em Servidor."))
        let made = HostLanding(name: "x", preset: "builder", project: "docs", creates: true)
        let text = try JSONEncoder().encode(made)
        #expect(try JSONDecoder().decode(HostLanding.self, from: text) == made)
        #expect(String(decoding: text, as: UTF8.self).contains(#""creates":true"#))
        #expect(!String(decoding: try JSONEncoder().encode(landing), as: UTF8.self).contains("creates"))
    }

    @Test("as ordens do Claude mostram tudo, mesmo o que não se vê")
    func nothingIsHiddenInTheOrders() {
        #expect(HostOrdersSheet.visible("a\u{202E}b\n\tc") == "a⟨U+202E⟩b\n\tc")
        let asked = HostOrdersAsked(changes: [], secondsLeft: 600)
        #expect(HostOrdersSheet.lastMinute(asked, Date(timeIntervalSince1970: 0)) == Date(timeIntervalSince1970: 540))
        let same = HostClaudeChange(path: ".mcp.json", kind: .edited, lines: [], come: 0, go: 0)
        #expect(phrases.counts(same) == "O texto é o mesmo. Muda só a permissão de executar o arquivo.")
        let machine = computer.machine
        let shown = HostShown(agent: "docs", there: "Servidor")
        #expect(phrases.orders(of: .bringHere(from: machine, agent: "a", landing), shown) == "Estas mudanças vêm de Servidor.")
        #expect(phrases.orders(of: .sendAway(to: machine, agent: "a", landing), shown).hasPrefix("Estas mudanças saem deste computador"))
    }
}
