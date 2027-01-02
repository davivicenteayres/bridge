import BridgeCore
import SwiftUI

struct ChosenColors: DynamicProperty {
    @AppStorage(ThemeChoice.modeKey) private var mode: String?
    @AppStorage(ThemeChoice.darkKey) private var dark: String?
    @AppStorage(ThemeChoice.lightKey) private var light: String?
    @Environment(\.colorScheme) private var scheme

    func colors(_ choice: ThemeChoice?, book: FirstOpenBook = FirstOpenColors.book) -> FirstOpenColors {
        let chosen = choice ?? ThemeChoice(mode: mode, dark: dark, light: light)
        let side: ThemeSide = scheme == .dark ? .dark : .light
        return FirstOpenColors(side: side, theme: chosen.theme(in: Palette.book, side: side), book: book)
    }
}

struct HubAround {
    let host: HostModel
    let computers: [HostComputer]
    var account: [HostAccount.Computer] = []
    var links: [HostAccount.Link] = []
    var toldNames: [UInt64: String] = [:]
    var book = FirstOpenColors.book
    @Binding var chosen: String
    var notices: [String] = []
    var forget: ((HostMachine) -> Void)?
    var asksToForget = false
    var twin: HostMachine?
    var isDemoAway = false
    var showsAllStuck = false
    var standing = HostStanding.fine
    var demoGuests = 0
    var opensUse = false
    var names: [HostMachine: String] = [:]
    var enter: () -> Void = {}
    let join: () -> Void

    @MainActor func other(_ home: ComputerHub.Home) -> HostComputer? {
        let at = place(home)
        return computers.first { !$0.waiting && $0.machine.text == at }
    }

    @MainActor func same(_ home: ComputerHub.Home) -> HostComputer? {
        isAway(home) || other(home) != nil ? nil : computers.first { $0.machine == twin && !$0.waiting }
    }

    @MainActor func place(_ home: ComputerHub.Home) -> String { ComputerHub.place(chosen, twin: twin, isAway: isAway(home)) }

    @MainActor func showsAway(_ home: ComputerHub.Home) -> Bool { isAway(home) && place(home) == twin?.text }

    @MainActor private func isAway(_ home: ComputerHub.Home) -> Bool {
        isDemoAway || ComputerHub.opensInstead(all(home), twin: twin, home: home.reach)
    }

    @MainActor func spokes(_ home: ComputerHub.Home, isHomeClosed: Bool = false) -> [ComputerHub.Spoke] {
        let shown = isHomeClosed ? all(nil) : ComputerHub.asOne(all(home), twin: twin, isAway: isAway(home))
        return ComputerHub.withTies(shown, links: links, account: account, twin: twin)
    }

    @MainActor var others: [WhereAgentsAre.Place] { WhereAgentsAre.others(all(nil), lists: host.lists, besides: twin) }

    @MainActor private func all(_ home: ComputerHub.Home?) -> [ComputerHub.Spoke] {
        ComputerHub.spokes(
            home: home, computers: computers, lists: host.lists, problems: Set(host.lookProblems.keys), withoutClaude: host.withoutClaude, paths: host.paths,
            account: account, toldNames: toldNames, standing: standing)
    }

    func leaves(_ one: HostComputer) -> [String] {
        Vouching.leavesToo(one.vouched, names: names, on: ComputerHub.name(of: one)) + Vouching.confirms(one.machine, controls: one.controls, among: computers)
    }

    var cut: String? { ComputerHub.cutWord(standing) }
}

extension PonteScene {
    var reach: ComputerHub.Reach {
        switch kind {
        case .looking: .looking
        case .offline: .silent
        default: .answers(agents: model.windowsPonteAgents.count)
        }
    }

    var asSpoke: ComputerHub.Home { .init(name: "Windows", drawn: .desk, reach: reach) }
}

struct HubNotices: View {
    let lines: [String]
    var enterWord: String?
    var enter: () -> Void = {}

    var body: some View {
        HStack(spacing: 16) {
            VStack(alignment: .leading, spacing: 6) {
                ForEach(lines, id: \.self) { Text($0).fixedSize(horizontal: false, vertical: true) }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            if let enterWord { GrowingButton(enterWord, action: enter).buttonStyle(.bordered) }
        }
        .padding(14)
        .cardGlass(in: .rect(cornerRadius: 14))
    }
}

struct ComputersHub: View {
    static let least = 170.0
    static let most = 260.0
    static let leastToDraw = 440.0
    static let leastWithNotices = 640.0

    let around: ComputerHub.Around
    let chosen: String
    var book = FirstOpenColors.book
    var hasNotices = false
    let choose: (String) -> Void
    let join: () -> Void
    @Environment(\.textScale) private var scale
    @State private var room: CGFloat?
    private var chosenColors = ChosenColors()

    private var isRowOnly: Bool { room.map { $0 < (hasNotices ? Self.leastWithNotices : Self.leastToDraw) } ?? false }

    init(
        spokes: [ComputerHub.Spoke], chosen: String, book: FirstOpenBook, hasNotices: Bool = false, choose: @escaping (String) -> Void,
        join: @escaping () -> Void
    ) {
        around = ComputerHub.Around(spokes)
        self.chosen = chosen
        self.book = book
        self.hasNotices = hasNotices
        self.choose = choose
        self.join = join
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            if !isRowOnly {
                GeometryReader { room in scene(room.size) }
                    .containerRelativeFrame(.vertical) { height, _ in min(Self.most, max(Self.least, height * 0.37)) }
            }
            if isRowOnly || around.isFull {
                HubRow(spacing: 6) {
                    if isRowOnly, hasOthers { here(inRow: true) }
                    ForEach(isRowOnly ? around.seen + around.rest : around.rest) { button($0, inRow: true) }
                    empty
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .onGeometryChange(for: CGFloat?.self) {
            $0.bounds(of: .scrollView)?.height
        } action: {
            room = $0
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Words.Card.yours)
    }

    private func scene(_ size: CGSize) -> some View {
        let beside = min(size.width * 0.296, size.height * 1.026)
        let isShort = size.height < 180 * scale
        return ZStack {
            FirstOpenCanvas(
                layers: ComputerHub.layers(here: .note, around, chosen: chosen), view: ComputerHub.view,
                colors: chosenColors.colors(KiwiBridgeApp.demoColors, book: book))
            here(inRow: false).frame(maxHeight: .infinity, alignment: .bottom)
            ForEach(0..<around.places, id: \.self) { at in
                let isLeft = at % 2 == 0
                Group {
                    if at < around.seen.count { button(around.seen[at], isLeft: isLeft, isShort: isShort) } else { empty }
                }
                .frame(width: max(0, size.width / 2 - beside), alignment: isLeft ? .trailing : .leading)
                .position(
                    x: isLeft ? (size.width / 2 - beside) / 2 : size.width - (size.width / 2 - beside) / 2,
                    y: size.height * (at < 2 ? 0.29 : 0.71))
            }
        }
    }

    private var hasOthers: Bool { !(around.seen + around.rest).isEmpty }

    private var isHere: Bool { chosen == ComputerHub.home && !(around.seen + around.rest).contains { $0.id == ComputerHub.home } }

    @ViewBuilder private func here(inRow: Bool) -> some View {
        let layout = inRow ? AnyLayout(HStackLayout(alignment: .firstTextBaseline, spacing: 8)) : AnyLayout(VStackLayout(spacing: 1))
        let words = layout {
            Text("Mac").bold()
            Text(Words.Card.youAreHere).scaledFont(.callout).foregroundStyle(.quietText)
        }
        if hasOthers {
            Button {
                choose(ComputerHub.home)
            } label: {
                words
            }
            .buttonStyle(HubButton(isChosen: isHere))
            .accessibilityAddTraits(isHere ? .isSelected : [])
        } else {
            words.accessibilityElement(children: .combine)
        }
    }

    private var empty: some View {
        Button(action: join) { Text(Words.Card.addOne).scaledFont(.callout).foregroundStyle(.quietText) }
            .buttonStyle(HubButton(isChosen: false))
    }

    private func button(_ spoke: ComputerHub.Spoke, isLeft: Bool = false, isShort: Bool = false, inRow: Bool = false) -> some View {
        let isChosen = spoke.id == chosen
        let layout =
            inRow
            ? AnyLayout(HStackLayout(alignment: .firstTextBaseline, spacing: 8)) : AnyLayout(VStackLayout(alignment: isLeft ? .trailing : .leading, spacing: 1))
        return Button {
            if spoke.opens == .join { join() } else { choose(spoke.id) }
        } label: {
            layout {
                Text(spoke.name).bold().lineLimit(1)
                Text(spoke.line)
                    .scaledFont(.callout)
                    .foregroundStyle(spoke.isWell ? AnyShapeStyle(.quietText) : AnyShapeStyle(.decideText))
                    .fixedSize(horizontal: false, vertical: true)
                if let entered = spoke.entered {
                    Text(entered).scaledFont(.callout).foregroundStyle(.quietText).fixedSize(horizontal: false, vertical: true)
                }
                if let under = spoke.under, spoke.isWell || !(isShort || inRow) {
                    Text(under).scaledFont(.callout).foregroundStyle(.quietText).fixedSize(horizontal: false, vertical: true)
                }
                if let tied = spoke.tied, spoke.opens != .join, inRow {
                    Text(tied).scaledFont(.callout).foregroundStyle(.quietText).fixedSize(horizontal: false, vertical: true)
                }
                if spoke.opens == .join {
                    Text(Words.Card.add).underline().scaledFont(.callout) { $0.bold() }.foregroundStyle(.primary)
                }
            }
            .multilineTextAlignment(isLeft ? .trailing : .leading)
        }
        .buttonStyle(HubButton(isChosen: isChosen, warns: !spoke.isWell))
        .help(spoke.name)
        .accessibilityHint(inRow || spoke.opens == .join ? "" : spoke.tied ?? "")
        .accessibilityAddTraits(isChosen ? .isSelected : [])
    }
}

private struct HubButton: ButtonStyle {
    let isChosen: Bool
    var warns = false
    @State private var isOver = false
    @Environment(\.palette) private var palette

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .padding(.horizontal, 10)
            .padding(.vertical, 6)
            .background(isChosen || isOver || configuration.isPressed ? AnyShapeStyle(.quaternary) : AnyShapeStyle(.clear), in: .rect(cornerRadius: 10))
            .background(warns ? palette.base : AnyShapeStyle(.clear), in: .rect(cornerRadius: 10))
            .contentShape(.rect(cornerRadius: 10))
            .onHover { isOver = $0 }
    }
}

private struct HubRow: Layout {
    let spacing: Double

    private func places(_ subviews: Subviews, width: Double) -> (all: [CGRect], size: CGSize) {
        var all: [CGRect] = []
        var x = 0.0, y = 0.0, line = 0.0, widest = 0.0
        for subview in subviews {
            let size = subview.sizeThatFits(ProposedViewSize(width: width, height: nil))
            if x > 0, x + size.width > width { (x, y, line) = (0, y + line + 4, 0) }
            all.append(CGRect(origin: CGPoint(x: x, y: y), size: size))
            x += size.width + spacing
            line = max(line, size.height)
            widest = max(widest, x - spacing)
        }
        return (all, CGSize(width: widest, height: y + line))
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        places(subviews, width: proposal.width ?? .infinity).size
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        for (subview, place) in zip(subviews, places(subviews, width: bounds.width).all) {
            subview.place(at: CGPoint(x: bounds.minX + place.minX, y: bounds.minY + place.minY), proposal: ProposedViewSize(place.size))
        }
    }
}

struct ComputersHubDemo: View {
    let demo: DemoHub
    var book = FirstOpenColors.book
    @Environment(AppModel.self) private var app: AppModel?
    @State private var host: HostModel?
    @State private var chosen: String
    @State private var joins: DemoJoin?
    @State private var forgets: Bool
    @State private var starts: Bool

    static var asked: DemoHub? {
        let args = CommandLine.arguments
        return args.firstIndex(of: "--demo-computer").flatMap { args.dropFirst($0 + 1).first }.flatMap {
            DemoHub(word: JoinDemo.asked == nil && VouchDemo.asked == nil ? $0 : "hub")
        }
    }

    init(
        _ demo: DemoHub, book: FirstOpenBook = FirstOpenColors.book,
        phrases: HostPhrases? = HostPhrases.load(Bundle.main.url(forResource: HostPhrases.fileName, withExtension: "json", subdirectory: HostPhrases.folder))
    ) {
        self.demo = demo
        self.book = book
        _host = State(initialValue: phrases.map { HostModel(desk: DemoHostDesk(shows: demo.shows, arrived: { DemoService.join($0, $1) }), phrases: $0) })
        _joins = State(initialValue: JoinDemo.asked)
        _forgets = State(initialValue: demo.forgets)
        _starts = State(initialValue: demo.startsAgain)
        _chosen = State(initialValue: demo.choosesAnother ? demo.computers.first?.machine.text ?? ComputerHub.home : ComputerHub.home)
    }

    private var notices: [String] {
        guard let server = demo.computers.first, let laptop = DemoHub.laptop else { return [] }
        return ComputerHub.forgottenLines(
            [HostForgotten(machine: server.machine, notTold: [laptop])], names: [server.machine: Words.DemoNames.server, laptop: Words.DemoNames.workMac])
    }

    var body: some View {
        if starts {
            StartAgainView(
                name: demo.wasForgottenByServer ? Words.DemoNames.server : Words.DemoNames.tower, isAll: demo.wasForgottenByAll,
                mayStart: !demo.wasForgottenByServer,
                by: demo.wasForgottenByServer ? "Windows" : nil,
                forget: { starts = false }, start: { starts = false }, close: { starts = false })
        } else if let joins {
            JoinDemo(joins, name: demo.shows == .film ? Words.DemoNames.meetingRoom : Words.DemoNames.tower) { self.joins = nil }
        } else if let host {
            BridgeView(
                hub: HubAround(
                    host: host, computers: forgets ? [] : demo.computers, account: demo.account, links: demo.links, book: book,
                    chosen: $chosen,
                    notices: (forgets ? notices : [])
                        + ComputerHub.pontesLines(
                            demo.standing, host.reach, among: demo.computers, since: ComputerHub.since(demo.account)),
                    forget: { _ in forgets = true },
                    asksToForget: demo.asksToForget, twin: forgets ? nil : demo.twin, isDemoAway: demo.isAway, showsAllStuck: demo.showsAllStuck,
                    standing: demo.standing, demoGuests: demo.guests, opensUse: demo.opensUse
                ) { joins = .join }
            )
            .task { await host.follow() }
            .task(id: host.lists.values.map(\.agents.count)) { await app?.refresh() }
            .task {
                guard demo.isHomeOff else { return }
                app?.showHome(isClosed: true, kept: HomeRoad.Kept(isClosed: true, name: Words.DemoNames.tower, by: .them, tells: true))
            }
            .task {
                for event in [.computers(demo.computers), .ready] + demo.news { host.hear(event) }
                guard let shows = demo.shows, ![.stuck, .noClaude, .nobody, .film].contains(shows), let server = demo.computers.first else { return }
                host.ask(
                    .sendAway(to: server.machine, agent: "9", HostLanding(name: "side-project-b1", preset: "builder")),
                    HostShown(agent: "side-project-b1", there: Words.DemoNames.server))
            }
            .task { for computer in demo.computers where !computer.waiting { host.look(at: computer) } }
        }
    }
}
