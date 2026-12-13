import BridgeCore
import SwiftUI

/// The tabs at the top of the window, in the order of the design (`docs/design/bridge2/README.md`).
enum AppTab: String, CaseIterable, Identifiable {
    case agents, bridge, presets, requests, history, settings
    var id: Self { self }

    var title: String {
        switch self {
        case .agents: "Agentes"
        case .bridge: "Ponte"
        case .presets: "Presets"
        case .requests: "Pedidos"
        case .history: "Histórico"
        case .settings: "Ajustes"
        }
    }

    /// `--section NAME` opens on that tab (handy for screenshots). `overview` is what the Ponte tab
    /// was called while the app had a sidebar.
    init?(argument: String) {
        switch argument {
        case "overview", "ponte": self = .bridge
        default: self.init(rawValue: argument)
        }
    }

    static var fromArguments: AppTab {
        let args = CommandLine.arguments
        guard let i = args.firstIndex(of: "--section"), i + 1 < args.count else { return .agents }
        return AppTab(argument: args[i + 1]) ?? .agents
    }
}

struct RootView: View {
    @Environment(AppModel.self) private var model
    @Environment(GateModel.self) private var gate
    @State private var tab = AppTab.fromArguments

    var body: some View {
        ScrollView {
            Group {
                switch tab {
                case .agents: AgentsView()
                case .bridge: BridgeView()
                case .presets: PresetsView()
                case .requests: RequestsView()
                case .history: HistoryView()
                case .settings: SettingsView()
                }
            }
            .padding(.horizontal, 32)
            .padding(.vertical, 24)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .safeAreaInset(edge: .bottom, spacing: 0) {
            // Opaque enough that what scrolls under it doesn't show through the line.
            StatusFooter()
                .padding(.horizontal, 32)
                .padding(.vertical, 10)
                .background(.ultraThinMaterial)
        }
        .background { Backdrop() }
        .onChange(of: gate.attention) {
            withAnimation(.smooth) { tab = .requests }
        }
        .toolbar(removing: .title)
        .toolbar {
            ToolbarItem(placement: .principal) {
                TabStrip(selection: $tab, badge: badge)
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

    /// Only what waits for the person gets a number: a build request being answered.
    private func badge(_ tab: AppTab) -> Int {
        tab == .requests ? gate.activity.activeCount : 0
    }
}

/// The tabs in the window's title bar. The toolbar gives the capsule; this draws what goes in it.
struct TabStrip: View {
    @Binding var selection: AppTab
    let badge: (AppTab) -> Int

    var body: some View {
        HStack(spacing: 2) {
            ForEach(Array(AppTab.allCases.enumerated()), id: \.element) { index, tab in
                Button {
                    withAnimation(.smooth(duration: 0.2)) { selection = tab }
                } label: {
                    HStack(spacing: 6) {
                        Text(tab.title)
                        if badge(tab) > 0 {
                            Text("\(badge(tab))")
                                .font(.caption2.bold())
                                .monospacedDigit()
                                .foregroundStyle(.white)
                                .padding(.horizontal, 6)
                                .padding(.vertical, 1)
                                .background(.red, in: .capsule)
                        }
                    }
                    .font(.callout.weight(selection == tab ? .semibold : .regular))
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
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Abas")
    }
}

struct PageHeader: View {
    let title: String
    let subtitle: String

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(title).font(.largeTitle.bold())
            Text(subtitle).foregroundStyle(.secondary)
        }
    }
}

/// The line at the bottom of every tab: whether the Windows answers and when it was last seen.
struct StatusFooter: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        HStack(spacing: 8) {
            if model.isDemo {
                Label("Demonstração", systemImage: "theatermasks").font(.caption.bold()).foregroundStyle(.orange)
            }
            Text(line).font(.caption).foregroundStyle(.secondary)
            if let status = model.status {
                Text("· visto \(Format.ago(status.checkedAt))").font(.caption).foregroundStyle(.tertiary)
            }
            Spacer(minLength: 0)
            if model.channelsConnected {
                Label("Channels conectado", systemImage: "circle.fill")
                    .font(.caption.bold())
                    .imageScale(.small)
                    .padding(.horizontal, 9)
                    .padding(.vertical, 3)
                    .foregroundStyle(Color(hex: 0xC4B5FD))
                    .background(Color(hex: 0xC4B5FD).opacity(0.14), in: .capsule)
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

/// A soft wash of color behind the content, so the glass has something to bend (like the design's wallpaper).
struct Backdrop: View {
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        let o = scheme == .dark ? 0.22 : 0.30
        ZStack {
            Rectangle().fill(.background)
            LinearGradient(
                colors: [.blue.opacity(o), .purple.opacity(o), .pink.opacity(o * 0.8)],
                startPoint: .topLeading, endPoint: .bottomTrailing)
            RadialGradient(colors: [.green.opacity(o * 0.7), .clear], center: .bottomTrailing, startRadius: 40, endRadius: 520)
        }
        .ignoresSafeArea()
    }
}
