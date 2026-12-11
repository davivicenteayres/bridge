import BridgeCore
import SwiftUI

enum SidebarItem: String, CaseIterable, Identifiable {
    case overview, agents, history, requests, settings
    var id: Self { self }

    var title: String {
        switch self {
        case .overview: "Visão geral"
        case .agents: "Agentes"
        case .history: "Histórico"
        case .requests: "Pedidos"
        case .settings: "Ajustes"
        }
    }

    var symbol: String {
        switch self {
        case .overview: "house"
        case .agents: "asterisk"
        case .history: "clock.arrow.circlepath"
        case .requests: "touchid"
        case .settings: "gearshape"
        }
    }
}

struct RootView: View {
    @Environment(AppModel.self) private var model
    /// `--section history` opens on that screen (handy for screenshots).
    @State private var section: SidebarItem? = {
        let args = CommandLine.arguments
        guard let i = args.firstIndex(of: "--section"), i + 1 < args.count else { return .overview }
        return SidebarItem(rawValue: args[i + 1]) ?? .overview
    }()

    var body: some View {
        NavigationSplitView {
            List(selection: $section) {
                ForEach(SidebarItem.allCases) { s in
                    Label(s.title, systemImage: s.symbol)
                        .badge(s == .agents ? model.agents?.agents.count ?? 0 : 0)
                        .tag(s)
                }
            }
            .navigationSplitViewColumnWidth(min: 200, ideal: 220)
            .safeAreaInset(edge: .bottom) { SidebarFooter().padding(16) }
        } detail: {
            ScrollView {
                Group {
                    switch section ?? .overview {
                    case .overview: OverviewView()
                    case .agents: AgentsView()
                    case .history: HistoryView()
                    case .requests: ComingSoonView(title: "Pedidos", subtitle: "Builds que os agentes do Windows pedem pro Mac, com Touch ID",
                                                   symbol: "touchid", task: "T356")
                    case .settings: SettingsView()
                    }
                }
                .padding(.horizontal, 32)
                .padding(.vertical, 24)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .background { Backdrop() }
            .toolbar {
                ToolbarItem {
                    Button {
                        Task { await model.refresh() }
                    } label: {
                        Label("Atualizar", systemImage: "arrow.clockwise")
                    }
                    .disabled(model.isRefreshing)
                    .help("Olhar o Windows agora")
                }
            }
        }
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

struct SidebarFooter: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            if model.isDemo {
                Label("Demonstração", systemImage: "theatermasks").font(.caption.bold()).foregroundStyle(.orange)
            }
            Text(line).font(.caption).foregroundStyle(.secondary)
            if let status = model.status {
                Text("visto \(Format.ago(status.checkedAt))").font(.caption2).foregroundStyle(.tertiary)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private var line: String {
        switch model.status?.windows {
        case .reachable: "Windows · conectado"
        case .unreachable: "Windows · fora do ar"
        case nil: "Windows · procurando…"
        }
    }
}

struct ComingSoonView: View {
    let title: String
    let subtitle: String
    let symbol: String
    let task: String

    var body: some View {
        VStack(alignment: .leading, spacing: 24) {
            PageHeader(title: title, subtitle: subtitle)
            ContentUnavailableView("Em construção", systemImage: symbol, description: Text("Chega com a tarefa \(task)."))
                .frame(maxWidth: .infinity, minHeight: 280)
                .glassEffect(in: .rect(cornerRadius: 20))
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
            LinearGradient(colors: [.blue.opacity(o), .purple.opacity(o), .pink.opacity(o * 0.8)],
                           startPoint: .topLeading, endPoint: .bottomTrailing)
            RadialGradient(colors: [.green.opacity(o * 0.7), .clear], center: .bottomTrailing, startRadius: 40, endRadius: 520)
        }
        .ignoresSafeArea()
    }
}
