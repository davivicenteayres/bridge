import BridgeCore
import SwiftUI

enum AppTab: String, CaseIterable, Identifiable {
    case agents, bridge, presets, history, settings, profile
    var id: Self { self }

    var title: String {
        switch self {
        case .agents: Words.Tabs.agents
        case .bridge: Words.Tabs.ponte
        case .presets: Words.Tabs.presets
        case .history: Words.Tabs.history
        case .settings: Words.Tabs.settings
        case .profile: Words.Tabs.profile
        }
    }

    static func shown(hasProfile: Bool) -> [AppTab] { allCases.filter { hasProfile || $0 != .profile } }

    init?(argument: String) {
        switch argument {
        case "overview", "ponte": self = .bridge
        default: self.init(rawValue: argument)
        }
    }

    static var fromArguments: AppTab {
        let args = CommandLine.arguments
        if ProfileDemo.asked != nil { return .profile }
        guard let i = args.firstIndex(of: "--section"), i + 1 < args.count, let tab = AppTab(argument: args[i + 1]) else { return .agents }
        return tab == .profile ? .agents : tab
    }
}

struct RootView: View {
    @Environment(AppModel.self) private var model
    @Environment(HostModel.self) private var host: HostModel?
    @State private var tab = AppTab.fromArguments
    @State private var leavingTo: AppTab?
    @State private var quietFooter = false
    @AppStorage(AutoAccept.key) private var acceptsAlone: Bool?
    @State private var askedInDemo = !CommandLine.arguments.contains("--demo-ask")
    @State private var scroll = ScrollPosition(edge: .top)

    private var asking: Bool { model.isDemo ? !askedInDemo : acceptsAlone == nil }

    @State private var isIntroduced = false
    @AppStorage(FirstAccount.owed) private var owesFilm = false
    @State private var firstOpen = KiwiBridgeApp.firstOpen
    @AppStorage(LanguageChoice.key) private var language: String?

    var body: some View {
        page.themed(demo: KiwiBridgeApp.demoColors)
    }

    private var page: some View {
        Group {
            if let firstOpen {
                FirstOpenView(asked: firstOpen, linked: model.status?.windows == .reachable, door: .current, choice: KiwiBridgeApp.demoColors) {
                    self.firstOpen = nil
                }
            } else if let account = host?.account,
                FirstAccount.isWanted(
                    isDemo: model.isDemo, hasAnswered: acceptsAlone != nil, isIntroduced: isIntroduced, isOwed: owesFilm, isIn: account.isIn == true)
            {
                FirstOpenView(
                    asked: FirstOpenAsked(part: .login), linked: model.status?.windows == .reachable, door: nil,
                    account: FirstAccount(
                        model: account, onProfile: { (isIntroduced, owesFilm, tab) = (true, true, .profile) },
                        onLater: { (isIntroduced, owesFilm) = (true, true) })
                ) { (isIntroduced, owesFilm) = (true, false) }
                .task { account.look() }
            } else {
                tabs
            }
        }
    }

    private var tabs: some View {
        ScrollViewReader { proxy in
            ScrollView {
                Group {
                    switch tab {
                    case .agents: AgentsView(join: join)
                    case .bridge:
                        if model.isDemo, let hub = ComputersHubDemo.asked {
                            ComputersHubDemo(hub)
                        } else if model.isDemo, HostPanelDemo.isWanted {
                            HostPanelDemo()
                        } else if let host, let account = host.account {
                            LivePonte(host: host, account: account) { choose(.profile) }
                        } else {
                            BridgeView()
                        }
                    case .presets: PresetsView(model: model)
                    case .history: HistoryView()
                    case .settings: SettingsView()
                    case .profile:
                        if let demo = ProfileDemo.asked {
                            ProfileDemo(demo: demo)
                        } else if let host, let account = host.account {
                            LiveProfile(host: host, account: account)
                        }
                    }
                }
                .id(language)
                .padding(.horizontal, 32)
                .padding(.vertical, 24)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .scrollPosition($scroll)
            .task {
                guard model.isDemo else { return }
                if CommandLine.arguments.contains("--demo-leave-presets") {
                    try? await Task.sleep(for: .seconds(2))
                    model.presetEditor.draft.name += " 2"
                    choose(.agents)
                }
                if let reads = Self.demoReading {
                    try? await Task.sleep(for: .seconds(1))
                    model.presetEditor.draft.skipPermissions = false
                    model.presetEditor.draft.readOutside = reads
                }
                if let target = Self.demoScrollTarget {
                    try? await Task.sleep(for: .seconds(1))
                    proxy.scrollTo(target, anchor: .top)
                } else if let y = Self.demoScroll {
                    try? await Task.sleep(for: .seconds(1))
                    scroll.scrollTo(y: y)
                }
            }
            .scrollEdgeEffectHidden()
            .onPreferenceChange(QuietFooter.self) { [$quietFooter] in $quietFooter.wrappedValue = $0 }
            .mask { EdgeFade() }
        }
        .safeAreaInset(edge: .bottom, spacing: 0) {
            StatusFooter(isQuiet: quietFooter)
                .id(language)
                .padding(.horizontal, 32)
                .padding(.vertical, 10)
                .contentShape(.rect)
        }
        .overlay(alignment: .bottomTrailing) {
            if model.isDemo, let demo = VouchDemo.asked {
                VouchDemo(demo)
            } else if let host, let account = host.account {
                LiveVouch(host: host, account: account)
            }
        }
        .background { Backdrop() }
        .sheet(isPresented: .constant(asking)) {
            AutoAcceptSheet { yes in
                if model.isDemo { askedInDemo = true } else { acceptsAlone = yes }
            }
            .interactiveDismissDisabled()
        }
        .sheet(isPresented: Binding(get: { !asking && model.pairCard != nil }, set: { _ in })) {
            EloPairCardView()
                .interactiveDismissDisabled()
        }
        .alert(
            Words.Frame.discardAsk(what: model.presetEditor.saved.name),
            isPresented: Binding(get: { leavingTo != nil }, set: { if !$0 { leavingTo = nil } })
        ) {
            Button(Words.Frame.discard, role: .destructive) {
                model.presetEditor.discard()
                if let next = leavingTo { withAnimation(.smooth(duration: 0.2)) { tab = next } }
                leavingTo = nil
            }
            Button(Words.Frame.keepEditing, role: .cancel) { leavingTo = nil }
        } message: {
            Text(Words.Frame.lost)
        }
        .onChange(of: host?.asksToShow, initial: true) { _, machine in if machine != nil, tab != .bridge { choose(.bridge) } }
        .toolbar(removing: .title)
        .toolbarBackgroundVisibility(.hidden, for: .windowToolbar)
        .toolbar {
            ToolbarItem(placement: .principal) {
                TabStrip(selection: Binding(get: { tab }, set: choose), owner: owner).id(language)
            }
            ToolbarItem {
                Button {
                    Task {
                        await model.refreshAfterMove()
                        await model.refreshPonte(force: true)
                    }
                } label: {
                    Label(Words.Frame.refresh, systemImage: "arrow.clockwise")
                }
                .disabled(model.isRefreshing)
                .help(Words.Frame.refreshHelp)
            }
        }
    }

    private var owner: AccountOwner? {
        ProfileDemo.asked?.owner ?? host?.account.map { $0.isIn == false ? .nobody : $0.owner }
    }

    private var join: (() -> Void)? {
        guard let account = host?.account else { return model.isDemo ? { choose(.bridge) } : nil }
        return {
            guard account.isIn == true else { return choose(.profile) }
            choose(.bridge)
            if account.forgotYou.isEmpty { account.join() }
        }
    }

    private func choose(_ next: AppTab) {
        if tab == .presets, next != .presets, model.presetEditor.hasChanges {
            leavingTo = next
        } else {
            tab = next
        }
    }

    private static var demoReading: Bool? {
        let args = CommandLine.arguments
        guard let i = args.firstIndex(of: "--demo-reading"), i + 1 < args.count else { return nil }
        return args[i + 1] == "on"
    }

    private static var demoScrollTarget: String? {
        let args = CommandLine.arguments
        guard let i = args.firstIndex(of: "--demo-scroll-to"), i + 1 < args.count else { return nil }
        return args[i + 1]
    }

    private static var demoScroll: CGFloat? {
        let args = CommandLine.arguments
        guard let i = args.firstIndex(of: "--demo-scroll"), i + 1 < args.count, let y = Double(args[i + 1]) else { return nil }
        return CGFloat(y)
    }
}

struct TabStrip: View {
    @Binding var selection: AppTab
    var owner: AccountOwner?

    var body: some View {
        HStack(spacing: 2) {
            ForEach(Array(AppTab.shown(hasProfile: owner != nil).enumerated()), id: \.element) { index, tab in
                Button {
                    withAnimation(.smooth(duration: 0.2)) { selection = tab }
                } label: {
                    HStack(spacing: 6) {
                        if tab == .profile, let owner { Face(letter: owner.letter, photo: owner.photo) }
                        Text(tab.title)
                            .fontWeight(.semibold)
                            .hidden()
                            .overlay {
                                Text(tab.title).fontWeight(selection == tab ? .semibold : .regular)
                            }
                    }
                    .scaledFont(.callout)
                    .lineLimit(1)
                    .foregroundStyle(selection == tab ? AnyShapeStyle(.primary) : AnyShapeStyle(.quietText))
                    .padding(.horizontal, 14)
                    .padding(.vertical, 5)
                    .background(selection == tab ? AnyShapeStyle(.primary.opacity(0.12)) : AnyShapeStyle(.clear), in: .capsule)
                    .contentShape(.capsule)
                }
                .buttonStyle(.plain)
                .keyboardShortcut(KeyEquivalent(Character("\(index + 1)")), modifiers: .command)
                .accessibilityAddTraits(selection == tab ? .isSelected : [])
                .accessibilityLabel(tab.title)
            }
        }
        .padding(.horizontal, 3)
        .fixedSize()
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Words.Frame.tabs)
    }
}

struct PageHeader: View {
    let title: String
    let subtitle: String

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(title).scaledFont(.largeTitle) { $0.bold() }
            Text(subtitle).foregroundStyle(.pageText)
        }
    }
}

struct StatusFooter: View {
    @Environment(AppModel.self) private var model
    var isQuiet = false

    var body: some View {
        HStack(spacing: 8) {
            if model.isDemo {
                Label(Words.Frame.demo, systemImage: "theatermasks").scaledFont(.caption) { $0.bold() }.foregroundStyle(.decideText)
            }
            if showsWindows { Text(line).scaledFont(.caption).foregroundStyle(.pageText) }
            if showsWindows, let status = model.status {
                Text("· \(Words.Card.seen(when: Format.ago(status.checkedAt)))").scaledFont(.caption).foregroundStyle(.pageText)
            }
            Spacer(minLength: 0)
        }
    }

    private var showsWindows: Bool { !isQuiet && !model.isHomeClosed && !model.isHomeNew }

    private var line: String {
        switch model.status?.windows {
        case .reachable: Words.Frame.connected
        case .unreachable: Words.Frame.offline
        case nil: Words.Frame.searching
        }
    }
}

struct EdgeFade: View {
    var fade: CGFloat = 24

    var body: some View {
        GeometryReader { proxy in
            VStack(spacing: 0) {
                Color.clear.frame(height: proxy.safeAreaInsets.top)
                LinearGradient(colors: [.clear, .black], startPoint: .top, endPoint: .bottom).frame(height: fade)
                Color.black
                LinearGradient(colors: [.black, .clear], startPoint: .top, endPoint: .bottom).frame(height: fade)
                Color.clear.frame(height: proxy.safeAreaInsets.bottom)
            }
            .ignoresSafeArea()
        }
    }
}

struct Backdrop: View {
    @Environment(\.colorScheme) private var scheme
    @Environment(\.palette) private var palette

    var body: some View {
        let o = scheme == .dark ? 0.22 : 0.30
        let colors = palette.backdrop
        ZStack {
            Rectangle().fill(palette.base)
            LinearGradient(
                colors: [colors[0].opacity(o), colors[1].opacity(o), colors[2].opacity(o * 0.8)],
                startPoint: .topLeading, endPoint: .bottomTrailing)
            RadialGradient(colors: [palette.glow.opacity(o * 0.7), .clear], center: .bottomTrailing, startRadius: 40, endRadius: 520)
        }
        .ignoresSafeArea()
    }
}
