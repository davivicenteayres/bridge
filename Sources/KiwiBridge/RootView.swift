import BridgeCore
import SwiftUI

enum AppTab: String, CaseIterable, Identifiable {
    case agents, bridge, presets, requests, history, settings, profile
    var id: Self { self }

    var title: String {
        switch self {
        case .agents: "Agentes"
        case .bridge: "Ponte"
        case .presets: "Presets"
        case .requests: "Pedidos"
        case .history: "Histórico"
        case .settings: "Ajustes"
        case .profile: "Perfil"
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
    @Environment(GateModel.self) private var gate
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
                    case .agents: AgentsView()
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
                    case .requests: RequestsView()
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
            "Descartar as alterações em \(model.presetEditor.saved.name)?",
            isPresented: Binding(get: { leavingTo != nil }, set: { if !$0 { leavingTo = nil } })
        ) {
            Button("Descartar", role: .destructive) {
                model.presetEditor.discard()
                if let next = leavingTo { withAnimation(.smooth(duration: 0.2)) { tab = next } }
                leavingTo = nil
            }
            Button("Continuar editando", role: .cancel) { leavingTo = nil }
        } message: {
            Text("O que você mudou e não salvou se perde.")
        }
        .onChange(of: gate.attention) {
            leavingTo = nil
            withAnimation(.smooth) { tab = .requests }
        }
        .toolbar(removing: .title)
        .toolbarBackgroundVisibility(.hidden, for: .windowToolbar)
        .toolbar {
            ToolbarItem(placement: .principal) {
                TabStrip(selection: Binding(get: { tab }, set: choose), badge: badge, owner: owner)
            }
            ToolbarItem {
                Button {
                    Task {
                        await model.refresh()
                        await model.refreshPonte(force: true)
                    }
                } label: {
                    Label("Atualizar", systemImage: "arrow.clockwise")
                }
                .disabled(model.isRefreshing)
                .help("Olhar os computadores agora")
            }
        }
    }

    private var owner: AccountOwner? {
        ProfileDemo.asked?.owner ?? host?.account.map { $0.isIn == false ? .nobody : $0.owner }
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

    private func badge(_ tab: AppTab) -> Int {
        tab == .requests ? gate.activity.activeCount : 0
    }
}

struct TabStrip: View {
    @Binding var selection: AppTab
    let badge: (AppTab) -> Int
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
                        if badge(tab) > 0 {
                            Text("\(badge(tab))")
                                .scaledFont(.caption2) { $0.bold() }
                                .monospacedDigit()
                                .foregroundStyle(.white)
                                .padding(.horizontal, 6)
                                .padding(.vertical, 1)
                                .background(.alert, in: .capsule)
                        }
                    }
                    .scaledFont(.callout)
                    .lineLimit(1)
                    .foregroundStyle(selection == tab ? .primary : .secondary)
                    .padding(.horizontal, 14)
                    .padding(.vertical, 5)
                    .background(selection == tab ? AnyShapeStyle(.primary.opacity(0.12)) : AnyShapeStyle(.clear), in: .capsule)
                    .contentShape(.capsule)
                }
                .buttonStyle(.plain)
                .keyboardShortcut(KeyEquivalent(Character("\(index + 1)")), modifiers: .command)
                .accessibilityAddTraits(selection == tab ? .isSelected : [])
                .accessibilityLabel(badge(tab) > 0 ? "\(tab.title), \(badge(tab))" : tab.title)
            }
        }
        .padding(.horizontal, 3)
        .fixedSize()
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Abas")
    }
}

struct PageHeader: View {
    let title: String
    let subtitle: String

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(title).scaledFont(.largeTitle) { $0.bold() }
            Text(subtitle).foregroundStyle(.secondary)
        }
    }
}

struct StatusFooter: View {
    @Environment(AppModel.self) private var model
    var isQuiet = false

    var body: some View {
        HStack(spacing: 8) {
            if model.isDemo {
                Label("Demonstração", systemImage: "theatermasks").scaledFont(.caption) { $0.bold() }.foregroundStyle(.decideText)
            }
            if !isQuiet { Text(line).scaledFont(.caption).foregroundStyle(.secondary) }
            if !isQuiet, let status = model.status {
                Text("· visto \(Format.ago(status.checkedAt))").scaledFont(.caption).foregroundStyle(.tertiary)
            }
            Spacer(minLength: 0)
            if model.channelsConnected {
                Label("Channels conectado", systemImage: "circle.fill")
                    .scaledFont(.caption) { $0.bold() }
                    .imageScale(.small)
                    .padding(.horizontal, 9)
                    .padding(.vertical, 3)
                    .foregroundStyle(.channels)
                    .background(.channels.opacity(0.14), in: .capsule)
                    .help("O Kiwi Channels diz a tarefa e o estado de cada agente. Sem ele, a Bridge funciona igual, só sem essas colunas.")
            }
        }
    }

    private var line: String {
        switch model.status?.windows {
        case .reachable: "Windows · conectado"
        case .unreachable: "Windows · fora do ar"
        case nil: "Windows · procurando…"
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
