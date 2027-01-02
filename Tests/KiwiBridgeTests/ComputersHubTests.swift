import AppKit
import SwiftUI
import Testing

@testable import BridgeCore
@testable import KiwiBridge

private actor PatientDesk: HostDesk {
    nonisolated let events: AsyncStream<HostEvent>
    private var last: UInt64 = 0
    init() { (events, _) = AsyncStream.makeStream() }
    func start() {}
    func stop() {}
    func resume() {}
    func number() -> UInt64 {
        last += 1
        return last
    }
    func ask(_ request: HostRequest, as errand: UInt64) {}
    func cancel(_ errand: UInt64) {}
    func goesOn(_ errand: UInt64) {}
    func typed(_ number: String, for errand: UInt64) -> Bool { false }
    func watch(_ isWatched: Bool) {}
}

@MainActor @Observable private final class Road {
    var isAway = true
    var chosen = ComputerHub.home
}

private struct PonteOnTheRoad: View {
    @Bindable var road: Road
    let host: HostModel
    let computer: HostComputer

    var body: some View {
        BridgeView(
            hub: HubAround(
                host: host, computers: [computer], book: FirstOpenViewTests.book, chosen: $road.chosen, forget: { _ in }, twin: computer.machine,
                isDemoAway: road.isAway
            ) {})
    }
}

@MainActor @Suite("A roda na aba Ponte", .serialized)
struct ComputersHubTests {
    static let bars = 90.0
    private static var window: NSWindow?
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
        Self.window = neverShown
        view.frame = NSRect(x: 0, y: 0, width: KiwiBridgeApp.leastWidth, height: height - Self.bars)
        for _ in 0..<6 {
            view.layoutSubtreeIfNeeded()
            try await Task.sleep(for: .milliseconds(100))
        }
        return view
    }

    private final class NotYet: LoginItem {
        var state = LoginItemState.off
        var refuses = false
        var becomes = LoginItemState.on
        func register() throws {
            if refuses { throw CancellationError() }
            state = becomes
        }
        func unregister() { state = .off }
    }

    @Test("com um computador juntado, a página da conta pergunta uma vez se a Bridge abre com o Mac")
    func asksToOpenWithTheMac() async throws {
        UserDefaults.standard.removeObject(forKey: OpensAtLoginQuestion.asked)
        defer { UserDefaults.standard.removeObject(forKey: OpensAtLoginQuestion.asked) }
        let phrases = try #require(HostPhrases.load(Self.resources.appending(path: "\(HostPhrases.folder)/\(HostPhrases.fileName).json")))
        let host = HostModel(desk: PatientDesk(), phrases: phrases)
        let computer = try #require(HostComputer.demo)
        host.hear(.computers([computer]))
        let app = AppModel(demo: true)
        func height(_ opens: OpensWithMac) async throws -> CGFloat {
            let page = PonteOnTheRoad(road: Road(), host: host, computer: computer).environment(app).environment(opens)
            return scrolled(in: try await laidOut(page, scale: 1, height: 600))?.documentView?.frame.height ?? 0
        }
        let (item, already) = (NotYet(), NotYet())
        try already.register()
        let quiet = try await height(OpensWithMac(nil))
        let asks = OpensWithMac(item)
        let asking = try await height(asks)
        #expect(quiet > 0 && asking > quiet)
        item.refuses = true
        asks.set(true)
        #expect(try await height(asks) > asking)
        (item.refuses, item.becomes) = (false, .waitsForThePerson)
        asks.set(true)
        #expect(try await height(asks) > asking)
        item.state = .on
        asks.read()
        #expect(try await height(asks) == quiet)
        asks.set(false)
        #expect(try await height(asks) == quiet, "quem desligou já escolheu")
        UserDefaults.standard.removeObject(forKey: OpensAtLoginQuestion.asked)
        #expect(try await height(OpensWithMac(already)) == quiet)
    }

    private func shown(_ word: String, scale: Double, height: Double = 600, isDark: Bool = true) async throws -> NSView {
        let demo = try #require(DemoHub(word: word))
        let phrases = try #require(HostPhrases.load(Self.resources.appending(path: "\(HostPhrases.folder)/\(HostPhrases.fileName).json")))
        let app = AppModel(demo: true)
        app.isDemoNew = word == "hubNew" || word == "film"
        await app.refresh()
        let page = ComputersHubDemo(demo, book: FirstOpenViewTests.book, phrases: phrases)
            .padding(.vertical, 24)
            .environment(app)
        return try await laidOut(page, scale: scale, height: height, isDark: isDark)
    }

    @Test func theFilmShowsNoHomeRoadAndWhoeverIsMovedArrivesHere() async throws {
        let demo = try #require(DemoHub(word: "film"))
        #expect(demo.twin == nil && demo.computers.count == 2)
        #expect(demo.computers.map(\.name) == [Words.DemoNames.tower, Words.DemoNames.server])
        #expect(!demo.news.isEmpty)
        let phrases = try #require(HostPhrases.load(Self.resources.appending(path: "\(HostPhrases.folder)/\(HostPhrases.fileName).json")))
        let host = HostModel(desk: DemoHostDesk(pause: { _ in await Task.yield() }, arrived: { DemoService.join($0, $1) }), phrases: phrases)
        let following = Task { await host.follow() }
        defer { following.cancel() }
        let server = try #require(demo.computers.last)
        func shown(_ id: String) -> HostAgentList.Shown? { host.lists[server.machine]?.agents.first { $0.id == id }?.shown }
        func wait(_ what: String, _ isSo: () async -> Bool) async throws {
            for _ in 0..<200 {
                if await isSo() { return }
                try await Task.sleep(for: .milliseconds(20))
            }
            Issue.record("não aconteceu: \(what)")
        }
        host.look(at: server)
        try await wait("a lista chegar") { shown("2") == .waiting }
        host.ask(.say(on: server.machine, agent: "2", text: "oi"), HostShown(agent: "web-server-rev", there: "Servidor"))
        try await wait("o agente pôr-se a trabalhar") {
            host.look(at: server); return shown("2") == .working
        }
        host.ask(
            .bringHere(from: server.machine, agent: "2", HostLanding(name: "trazido-do-filme", preset: "reviewer")),
            HostShown(agent: "web-server-rev", there: "Servidor"))
        try await wait("o agente sair de lá") {
            host.look(at: server); return shown("2") == nil
        }
        let far = try #require(demo.computers.first)
        let itsOwn = HostModel(desk: DemoHostDesk(shows: demo.shows), phrases: phrases)
        let hearing = Task { await itsOwn.follow() }
        defer { hearing.cancel() }
        itsOwn.look(at: far)
        try await wait("a lista do outro") { itsOwn.lists[far.machine]?.agents.map(\.name) == ["docs-b1", "side-project-rev"] }
        let here = await DemoService().backgroundSessions(on: .mac).sessions.map(\.name)
        #expect(here.contains("trazido-do-filme"))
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

    @Test func leavingSaysItOnlyWhileThisComputerStillAnswersSomeone() throws {
        let phrases = try #require(HostPhrases.load(Self.resources.appending(path: "\(HostPhrases.folder)/\(HostPhrases.fileName).json")))
        let model = HostModel(desk: PatientDesk(), phrases: phrases)
        model.hasAccounts()
        let machine = try #require(HostMachine(String(repeating: "02", count: 32)))
        let listed = { HostComputer(machine: machine, name: "Servidor", system: .linux, controls: false, waiting: $0) }
        model.hear(.computers([listed(true)]))
        #expect(!model.answersOthers)
        model.hear(.computers([listed(false)]))
        #expect(model.answersOthers)
        for (standing, answers) in [(HostStanding.cut, false), (.fine, true), (.anotherAccount, false), (.loosens(at: 9), true)] {
            model.hear(.standing(standing))
            #expect(model.answersOthers == answers)
        }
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

    @Test("um nome escrito como link aparece como foi escrito", arguments: ["[Torre](https://a.example)", "**Torre**", "https://a.example"])
    func aNameIsNeverALink(name: String) async throws {
        let server = try #require(DemoVouch.server)
        let vouching = try #require(DemoVouch.vouch.opening())
        let place = Vouching.place([server], names: [server: name], among: [])
        #expect(place == "Agora abra a Bridge em “\(name)” e digite lá este número.")
        #expect(try drawn(Text("\(name)")) == drawn(Text(verbatim: name)))
        #expect(try drawn(Text(LocalizedStringResource(stringLiteral: name))) != drawn(Text(verbatim: name)))
        let view = try await laidOut(VouchView(vouching: vouching, names: [server: name], answer: { _ in }, close: {}), scale: 1, height: 600)
        try save(view, "vouch-name-\(name.count)")
    }

    private func drawn(_ text: Text) throws -> Data {
        let picture = ImageRenderer(content: text.padding())
        return try #require(picture.nsImage?.tiffRepresentation)
    }

    @Test("a caixa do sim cabe na janela, por cima da aba", arguments: DemoVouch.allCases)
    func theBoxOfTheYes(demo: DemoVouch) async throws {
        for scale in [1, 1.5] {
            let view = try await laidOut(VouchDemo(demo), scale: scale, height: 600)
            let page = try #require(scrolled(in: view)?.documentView)
            #expect(page.frame.height > 100 && page.frame.height < 600)
            try save(view, "\(demo.rawValue)-\(scale)")
        }
    }

    @Test("fora de casa, nada por baixo do painel usa a ponte de casa")
    func awayBringsNobody() {
        for kind in PonteScene.Kind.allCases {
            #expect([.offline, .looking].contains(BridgeColumn.shown(kind, isAway: true)))
            #expect(BridgeColumn.shown(kind, isAway: false) == kind)
        }
    }

    @Test("outro computador escolhido mostra o painel dele, no escuro e no claro", arguments: [true, false])
    func anotherIsChosen(isDark: Bool) async throws {
        for scale in [1, 1.5] { try save(try await shown("hubOther", scale: scale, isDark: isDark), "outro-\(scale)-\(isDark ? "escuro" : "claro")") }
    }

    @Test("os agentes parados no meio de uma mudança desenham-se, cada um com os seus botões")
    func theStuckOnes() async throws {
        for scale in [1, 1.5] { try save(try await shown("hubStuckAll", scale: scale, height: 900), "hubStuckAll-\(scale)") }
    }

    @Test("o Windows de casa que também está na conta é um só na roda", arguments: ["hubOne", "hubAway", "hubCut", "hubHomeOff"])
    func homeIsAlsoInTheAccount(word: String) async throws {
        for scale in [1, 1.5] { try save(try await shown(word, scale: scale, height: 900), "\(word)-\(scale)") }
    }

    @Test("um Mac novo convida a juntar outro, nas abas Ponte e Agentes", arguments: [1, 1.5])
    func aNewMacInvites(scale: Double) async throws {
        for isDark in [true, false] {
            let look = isDark ? "escuro" : "claro"
            try save(try await shown("hubNew", scale: scale, height: 900, isDark: isDark), "hubNew-\(scale)-\(look)")
            let app = AppModel(demo: true)
            app.isDemoNew = true
            await app.refresh()
            let agents = AgentsView(join: {}).padding(.vertical, 24).environment(app)
            try save(try await laidOut(agents, scale: scale, height: 600, isDark: isDark), "hubNew-agents-\(scale)-\(look)")
        }
    }

    @Test("a folha de esquecer o Windows de casa cabe, com tudo o que tem a dizer", arguments: [1, 1.5])
    func forgettingHomeFits(scale: Double) async throws {
        let facts = [
            HomeFarewell.Facts(isFreed: true, answers: true), .init(answers: true, stuck: ["docs-1"]),
            .init(stuck: ["docs-1", "web-server-b1"]),
        ]
        for (at, one) in facts.enumerated() {
            let sheet = ForgetSheet(name: "Windows", home: .home(one), forget: {}, showsDetails: at == 2).environment(AppModel(demo: true))
            try save(try await laidOut(sheet, scale: scale, height: 900, isDark: false), "hubHomeForget-\(at)-\(scale)")
        }
    }

    @Test(
        "um agente parado, uma conversa grande a falta do Claude e ninguém aberto cabem na janela",
        arguments: ["hubStuck", "hubStuckAll", "hubBig", "hubBox", "hubOrders", "hubNoClaude", "hubNobody", "hubStopped", "hubForgot"], [1, 1.5])
    func whatWaitsForThePersonFits(word: String, scale: Double) async throws {
        for isDark in [true, false] {
            let view = try await shown(word, scale: scale, height: 900, isDark: isDark)
            try await Task.sleep(for: .milliseconds(1_500))
            view.layoutSubtreeIfNeeded()
            try save(view, "\(word)-\(scale)-\(isDark ? "escuro" : "claro")")
        }
    }

    @Test("a lista do que outro computador fez aqui cabe na folha, com o que lhe falta", arguments: [1, 1.5])
    func whatItDidHereFits(scale: Double) async throws {
        let demo = try #require(DemoHub(word: "hubUsed"))
        let used = try #require(demo.news.compactMap { if case .used(let used) = $0 { used } else { nil } }.first)
        for isDark in [true, false] {
            let view = try await laidOut(UsedSheet(used: used, name: "Servidor"), scale: scale, height: 700, isDark: isDark)
            try save(view, "hubUsed-folha-\(scale)-\(isDark ? "escuro" : "claro")")
        }
    }

    @Test("quem já foi esquecido fica à parte, e o toque no aviso sabe para onde ir")
    func theForgottenStayApart() async throws {
        let phrases = try #require(HostPhrases.load(Self.resources.appending(path: "\(HostPhrases.folder)/\(HostPhrases.fileName).json")))
        let host = HostModel(desk: PatientDesk(), phrases: phrases)
        let demo = try #require(DemoHub(word: "hubUsed"))
        let used = try #require(demo.news.compactMap { if case .used(let used) = $0 { used } else { nil } }.first)
        var told: [String] = []
        host.tellsUse = { used, title, _ in told.append("\(title) \(used.times.count)") }
        #expect(!host.isGone(used.machine))
        for event in [.computers(demo.computers)] + demo.news { host.hear(event) }
        #expect(told == ["\(Words.UsedNotice.title(name: Words.DemoNames.server)) 5"] && host.usedByGone.isEmpty && !host.isGone(used.machine))
        host.hear(.computers([try #require(DemoHub.laptop.map { HostComputer(machine: $0, name: nil, system: .mac, controls: false, waiting: false) })]))
        #expect(host.usedByGone == [used] && host.isGone(used.machine))
        host.hear(.used(HostUsed(machine: used.machine, name: nil, times: [])))
        #expect(host.uses.isEmpty)
        #expect(UseNotice.machine(of: UseNotice.id + used.machine.text) == used.machine && UseNotice.machine(of: "waits-for-authorization") == nil)
    }

    @Test("com o servidor calado, o Perfil cabe na janela", arguments: [1, 1.5])
    func theProfileWithASilentServerFits(scale: Double) async throws {
        for isDark in [true, false] {
            let page = ProfileDemo(demo: .profileAway).padding(.vertical, 24)
            let view = try await laidOut(page, scale: scale, height: 400, isDark: isDark)
            let content = try #require(scrolled(in: view)?.documentView)
            #expect(content.frame.width <= KiwiBridgeApp.leastWidth && content.frame.height < 400 - Self.bars)
            try save(view, "profileAway-\(scale)-\(isDark ? "escuro" : "claro")")
        }
    }

    @Test("a folha das ordens do Claude mostra cada linha que muda", arguments: [1, 1.5])
    func theOrdersFitTheSheet(scale: Double) async throws {
        let phrases = try #require(HostPhrases.load(Self.resources.appending(path: "\(HostPhrases.folder)/\(HostPhrases.fileName).json")))
        for isDark in [true, false] {
            let sheet = HostOrdersSheet(
                asked: DemoHostDesk.orders, since: .now, from: "Vem de Servidor.", phrases: phrases, accept: {}, refuse: {})
            let view = try await laidOut(sheet, scale: scale, height: 900, isDark: isDark)
            try save(view, "ordens-\(scale)-\(isDark ? "escuro" : "claro")")
        }
    }

    @Test("a casa volta a meio de uma mudança: o painel fica até a pessoa fechar o resultado")
    func thePanelWaitsForTheMove() async throws {
        let phrases = try #require(HostPhrases.load(Self.resources.appending(path: "\(HostPhrases.folder)/\(HostPhrases.fileName).json")))
        let machine = try #require(HostMachine(String(repeating: "07", count: 32)))
        let computer = HostComputer(machine: machine, name: "Windows", system: .windows, controls: false, waiting: false)
        let host = HostModel(desk: PatientDesk(), phrases: phrases)
        let road = Road()
        let app = AppModel(demo: true)
        await app.refresh()
        let page = PonteOnTheRoad(road: road, host: host, computer: computer)
            .environment(app)
        let view = try await laidOut(page, scale: 1, height: 900)
        func settle() async throws {
            for _ in 0..<6 {
                view.layoutSubtreeIfNeeded()
                try await Task.sleep(for: .milliseconds(100))
            }
        }
        #expect(host.watched?.machine == machine)

        host.ask(
            .sendAway(to: machine, agent: "1", HostLanding(name: "x", preset: "builder")), HostShown(agent: "x", there: "Windows"))
        try await settle()
        let move = try #require(host.errands(with: machine).first)
        #expect(host.doing(with: machine) == .going)
        let bridge = try #require(BridgeName(String(repeating: "a1", count: 16)))
        _ = host.reason(HostBox(errand: move.number, request: move.request, shows: .request, bridge: bridge, text: "x"))
        #expect(host.doing(with: machine) == .waits)
        host.hear(.answered(errand: move.number))
        #expect(host.doing(with: machine) == .going)
        host.hear(.news(errand: move.number, .isBig(HostBig(bytes: 94_371_840))))
        #expect(host.doing(with: machine) == .waits)
        host.goesOn(move)
        road.isAway = false
        try await settle()
        #expect(host.watched?.machine == machine)

        host.hear(.news(errand: move.number, .ended(.moved(.arrived(.awake)))))
        try await settle()
        #expect(host.watched?.machine == machine && host.errands(with: machine).first?.isOver == true)
        #expect(host.doing(with: machine) == .over)
        host.keepDraft("olá", to: "1", on: machine)

        host.errands(with: machine).forEach(host.dismiss)
        try await settle()
        #expect(host.watched?.machine == machine && host.doing(with: machine) == .draft)

        host.keepDraft("", to: "1", on: machine)
        try await settle()
        #expect(host.watched == nil && host.doing(with: machine) == nil)
    }

    @Test("juntar cabe na janela mínima, em cada passo", arguments: DemoJoin.allCases, [1, 1.5])
    func joiningFits(demo: DemoJoin, scale: Double) async throws {
        let isDark = demo != .joinNumbers && demo != .joinWrong
        let view = try await laidOut(JoinDemo(demo, name: Words.DemoNames.tower) {}.padding(.vertical, 24), scale: scale, height: 600, isDark: isDark)
        try save(view, "\(demo.rawValue)-\(scale)")
        let page = try #require(scrolled(in: view)?.documentView)
        #expect(page.frame.width <= KiwiBridgeApp.leastWidth && page.frame.height <= 600 - Self.bars, "\(page.frame)")
    }

    @Test("com agentes nos dois computadores, a Ponte não diz que estão todos no Windows")
    func agentsOnBothSides() {
        #expect(PonteScene.withAgentsThere(here: 0, mayCome: true).title == "Seus agentes estão no Windows")
        let both = PonteScene.withAgentsThere(here: 1, mayCome: true)
        #expect(both.title == "Seus agentes estão nos dois computadores")
        #expect(both.line == "Traga pra cá os do Windows, ou deixe cada um onde está.")
        #expect(PonteScene.withAgentsThere(here: 1, mayCome: false).line == "Nenhum dos que estão no Windows pode vir agora.")
    }

    @Test("o título conta os outros computadores que têm agentes")
    func agentsInThree() {
        let others = [WhereAgentsAre.Place(name: "Servidor", agents: 2), .init(name: "Nuvem", agents: 0)]
        #expect(PonteScene.withAgentsThere(here: 1, mayCome: true, others: others).title == "Seus agentes estão em 3 computadores")
    }

    @Test("desligar só o Mac nunca libera o Windows, mesmo que ele volte a responder", arguments: [true, false])
    func onlyTheMac(onlyMac: Bool) async throws {
        let model = AppModel(demo: true)
        await model.refresh()
        try #require(model.mode == .code)
        model.shutdownAll(.now, onlyMac: onlyMac)
        #expect(model.parkRun != nil)
        for _ in 0..<400 where model.modeRun == nil && !onlyMac { try await Task.sleep(for: .milliseconds(5)) }
        try await Task.sleep(for: .milliseconds(50))
        #expect((model.modeRun == nil) == onlyMac)
    }
}
