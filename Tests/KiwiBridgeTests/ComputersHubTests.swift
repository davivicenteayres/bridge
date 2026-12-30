import AppKit
import SwiftUI
import Testing

@testable import BridgeCore
@testable import KiwiBridge

@MainActor @Suite("A roda na aba Ponte", .serialized)
struct ComputersHubTests {
    static let bars = 90.0
    static let resources = FirstOpenViewTests.repo.appending(path: "Resources")

    private func laidOut(_ page: some View, scale: Double, height: Double, isDark: Bool = true) async throws -> NSView {
        let page = ScrollView { page.padding(.horizontal, 32).frame(maxWidth: .infinity, alignment: .leading) }
            .environment(\.textScale, scale)
            .modifier(DefaultFont(scale: scale))
            .frame(width: KiwiBridgeApp.leastWidth, height: height - Self.bars)
            .background(isDark ? Color(white: 0.12) : .white)
        let view = NSHostingView(rootView: page)
        view.appearance = NSAppearance(named: isDark ? .darkAqua : .aqua)
        let neverShown = NSWindow(contentRect: .zero, styleMask: .borderless, backing: .buffered, defer: true)
        neverShown.isReleasedWhenClosed = false
        neverShown.contentView = view
        view.frame = NSRect(x: 0, y: 0, width: KiwiBridgeApp.leastWidth, height: height - Self.bars)
        for _ in 0..<6 {
            view.layoutSubtreeIfNeeded()
            try await Task.sleep(for: .milliseconds(100))
        }
        return view
    }

    private func shown(_ word: String, scale: Double, height: Double = 600, isDark: Bool = true) async throws -> NSView {
        let demo = try #require(DemoHub(word: word))
        let phrases = try #require(HostPhrases.load(Self.resources.appending(path: "\(HostPhrases.fileName).json")))
        let app = AppModel(demo: true)
        await app.refresh()
        let page = ComputersHubDemo(demo, book: FirstOpenViewTests.book, phrases: phrases)
            .padding(.vertical, 24)
            .environment(app)
            .environment(GateModel(demo: true, builds: BuildApprovals()))
        return try await laidOut(page, scale: scale, height: height, isDark: isDark)
    }

    private func scrolled(in view: NSView) -> NSScrollView? {
        (view as? NSScrollView) ?? view.subviews.lazy.compactMap { scrolled(in: $0) }.first
    }

    private func save(_ view: NSView, _ name: String) throws {
        let bitmap = try #require(view.bitmapImageRepForCachingDisplay(in: view.bounds))
        view.cacheDisplay(in: view.bounds, to: bitmap)
        guard let folder = ProcessInfo.processInfo.environment["KB_HUB_TO"] else { return }
        try bitmap.representation(using: .png, properties: [:])?.write(to: URL(filePath: folder).appending(path: "\(name).png"))
    }

    @Test("a roda nunca passa de metade do que se vê, e deixa a ação principal à vista", arguments: ["hub", "hubFull"], [1, 1.5])
    func theMainActionStaysInSight(word: String, scale: Double) async throws {
        let demo = try #require(DemoHub(word: word))
        let home = ComputerHub.Home(name: "Windows", drawn: .desk, reach: .answers(agents: 3))
        let spokes = ComputerHub.spokes(home: home, computers: demo.computers, lists: [:], problems: [], account: demo.account)
        for height in [600.0, KiwiBridgeApp.leastHeight] {
            let hub = ComputersHub(spokes: spokes, chosen: ComputerHub.home, book: FirstOpenViewTests.book, choose: { _ in }, join: {})
            let page = try #require(scrolled(in: try await laidOut(hub, scale: scale, height: height))?.documentView)
            #expect(page.frame.height > 20 && page.frame.height <= (height - Self.bars) / 2, "\(page.frame.height) em \(height)")
            try save(try await shown(word, scale: scale, height: height), "\(word)-\(scale)-\(Int(height))")
        }
    }

    @Test("com dois avisos, a roda vira lista na janela baixa, e os botões continuam à vista", arguments: [1, 1.5])
    func noticesLeaveRoom(scale: Double) async throws {
        let demo = try #require(DemoHub(word: "hubFull"))
        let home = ComputerHub.Home(name: "Windows", drawn: .desk, reach: .answers(agents: 3))
        let spokes = ComputerHub.spokes(home: home, computers: demo.computers, lists: [:], problems: [], account: demo.account)
        let clocks = HostReach(server: .noAnswer, wrongClocks: demo.computers.suffix(1).map(\.machine))
        let both = VStack(alignment: .leading, spacing: 16) {
            HubNotices(lines: ComputerHub.reachLines(clocks, among: demo.computers))
            ComputersHub(
                spokes: spokes, chosen: ComputerHub.home, book: FirstOpenViewTests.book, hasNotices: true, choose: { _ in }, join: {})
        }
        let page = try #require(scrolled(in: try await laidOut(both, scale: scale, height: 600))?.documentView)
        #expect(page.frame.height > 60 && page.frame.height <= (600 - Self.bars) * 0.6, "\(page.frame.height)")
    }

    @Test("outro computador escolhido mostra o painel dele, no escuro e no claro", arguments: [true, false])
    func anotherIsChosen(isDark: Bool) async throws {
        for scale in [1, 1.5] { try save(try await shown("hubOther", scale: scale, isDark: isDark), "outro-\(scale)-\(isDark ? "escuro" : "claro")") }
    }

    @Test("o Windows de casa que também está na conta é um só na roda", arguments: ["hubOne", "hubAway"])
    func homeIsAlsoInTheAccount(word: String) async throws {
        for scale in [1, 1.5] { try save(try await shown(word, scale: scale, height: 900), "\(word)-\(scale)") }
    }

    @Test("juntar cabe na janela mínima, em cada passo", arguments: DemoJoin.allCases, [1, 1.5])
    func joiningFits(demo: DemoJoin, scale: Double) async throws {
        let isDark = demo != .joinNumbers && demo != .joinWrong
        let view = try await laidOut(JoinDemo(demo) {}.padding(.vertical, 24), scale: scale, height: 600, isDark: isDark)
        try save(view, "\(demo.rawValue)-\(scale)")
        let page = try #require(scrolled(in: view)?.documentView)
        #expect(page.frame.width <= KiwiBridgeApp.leastWidth && page.frame.height <= 600 - Self.bars, "\(page.frame)")
    }
}
