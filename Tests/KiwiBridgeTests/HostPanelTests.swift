import AppKit
@testable import BridgeCore
import SwiftUI
import Testing

@testable import KiwiBridge

private final class QuietDesk: HostDesk {
    let events: AsyncStream<HostEvent>
    init() { (events, _) = AsyncStream.makeStream() }
    func start() async {}
    func number() async -> UInt64 { 1 }
    func ask(_ request: HostRequest, as errand: UInt64) async throws(HostUnasked) { throw .notOpen }
    func cancel(_ errand: UInt64) async {}
}

@MainActor @Suite("O painel de outro computador", .serialized)
struct HostPanelTests {
    private let phrases: HostPhrases
    private let computer: HostComputer

    init() throws {
        let file = URL(filePath: #filePath).deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
            .appending(path: "Resources/host-phrases.json")
        phrases = try #require(HostPhrases.load(file))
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
        model.look(at: computer)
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
        model.hear(.news(errand: 1, .ended(.cancelled)))
        #expect(model.reason(box) == nil)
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
        if let folder = ProcessInfo.processInfo.environment["KB_PANEL_TO"] {
            let bitmap = try #require(host.bitmapImageRepForCachingDisplay(in: host.bounds))
            host.cacheDisplay(in: host.bounds, to: bitmap)
            try bitmap.representation(using: .png, properties: [:])?.write(to: URL(filePath: folder).appending(path: "painel-\(scale).png"))
        }
    }
}
