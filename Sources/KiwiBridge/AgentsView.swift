import BridgeCore
import SwiftUI

/// The two places an agent can run in.
enum Computer: String, CaseIterable, Identifiable {
    case mac, windows
    var id: Self { self }

    var name: String {
        switch self {
        case .mac: "Mac"
        case .windows: "Windows"
        }
    }

    var symbol: String {
        switch self {
        case .mac: "laptopcomputer"
        case .windows: "pc"
        }
    }

    var tint: Color {
        switch self {
        case .mac: .secondary
        case .windows: .blue
        }
    }
}

/// The screen the app opens on: every agent, by the computer it runs in (`docs/design/bridge2/agentes.html`).
struct AgentsView: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        VStack(alignment: .leading, spacing: 20) {
            PageHeader(title: "Agentes", subtitle: summary)
            let problems = (model.macAgents?.problems ?? []) + (model.agents?.problems ?? [])
            if !problems.isEmpty {
                ProblemsBox(problems: problems)
            }
            ComputerSection(computer: .mac, isHere: true, subtitle: macSubtitle, agents: model.macAgents?.agents ?? [], empty: macEmpty)
            ComputerSection(computer: .windows, isHere: false, subtitle: windowsSubtitle, agents: model.agents?.agents ?? [], empty: windowsEmpty)
        }
    }

    private var summary: String {
        guard let mac = model.macAgents else { return "Procurando os agentes…" }
        let here = Format.plural(mac.agents.count, "agente", "agentes")
        guard let windows = model.agents, model.mode == .code else { return "\(here) no Mac." }
        return "\(Format.plural(windows.agents.count, "agente", "agentes")) no Windows, \(mac.agents.count) no Mac."
    }

    private var macSubtitle: String {
        guard let list = model.macAgents else { return "procurando…" }
        return list.agents.isEmpty ? "nenhum agente" : Format.plural(list.agents.count, "agente", "agentes")
    }

    private var macEmpty: String {
        model.macAgents == nil ? "Procurando os agentes deste Mac…" : "Nenhum agente aqui."
    }

    private var windowsSubtitle: String {
        switch model.mode {
        case .code:
            let count = model.agents?.agents.count ?? 0
            return count == 0 ? "nenhum agente" : Format.plural(count, "agente", "agentes")
        case .game: return "livre pra você"
        case .offline: return "sem resposta"
        case .unknown, nil: return "procurando…"
        }
    }

    private var windowsEmpty: String {
        switch model.mode {
        case .code: "Nenhum agente no Windows."
        case .game: "O Windows está livre. Os agentes de lá estão estacionados e continuam de onde pararam quando ele voltar ao trabalho."
        case .offline: "O Windows não responde. Ele pode estar desligado, dormindo ou fora da rede."
        case .unknown, nil: "Esperando o Windows responder…"
        }
    }
}

/// One computer and the agents running in it.
struct ComputerSection: View {
    let computer: Computer
    let isHere: Bool
    let subtitle: String
    let agents: [Agent]
    let empty: String

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 12) {
                Image(systemName: computer.symbol)
                    .font(.title2)
                    .foregroundStyle(computer.tint)
                    .frame(width: 32)
                Text(computer.name).font(.title3.bold())
                Text("· \(subtitle)").foregroundStyle(.secondary)
                if isHere {
                    Label("você está aqui", systemImage: "mappin")
                        .font(.caption.bold())
                        .padding(.horizontal, 9)
                        .padding(.vertical, 3)
                        .foregroundStyle(.green)
                        .background(.green.opacity(0.14), in: .capsule)
                }
                Spacer(minLength: 0)
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 12)

            if agents.isEmpty {
                Divider()
                Text(empty)
                    .foregroundStyle(.secondary)
                    .padding(16)
                    .frame(maxWidth: .infinity, alignment: .leading)
            } else {
                ForEach(sorted) { agent in
                    Divider()
                    AgentRow(agent: agent, computer: computer)
                }
            }
        }
        .glassEffect(in: .rect(cornerRadius: 18))
    }

    /// By project, then by name, so the agents of one project stay together.
    private var sorted: [Agent] {
        agents.sorted {
            ($0.project.localizedLowercase, $0.name.localizedLowercase, $0.pid) < ($1.project.localizedLowercase, $1.name.localizedLowercase, $1.pid)
        }
    }
}

struct AgentRow: View {
    @Environment(AppModel.self) private var model
    let agent: Agent
    let computer: Computer

    var body: some View {
        HStack(spacing: 14) {
            AgentAvatar(role: agent.role)
            Text(agent.name).bold().lineLimit(1)
                .frame(width: 90, alignment: .leading)
            Text(agent.role?.presetName ?? "–").foregroundStyle(.secondary)
                .frame(width: 100, alignment: .leading)
            Text(agent.project).font(.callout.monospaced()).foregroundStyle(.secondary).lineLimit(1)
                .frame(maxWidth: .infinity, alignment: .leading)
                .help(agent.displayCwd)
            Label(Format.running(agent.runningSeconds), systemImage: "clock")
                .font(.callout).monospacedDigit().foregroundStyle(.secondary)
                .help("Há quanto tempo este agente está rodando")
            Button("Abrir no Rex", systemImage: "arrow.up.forward.app") { model.openInRex(agent, on: computer) }
                .buttonStyle(.glass)
                .controlSize(.small)
                .disabled(agent.rexSessionID == nil)
                .help("Mostra a aba \(agent.rexWindow ?? "") da sessão \(agent.rexSession ?? "") no Rex")
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 9)
        .contextMenu {
            Button("Copiar a pasta") { copy(agent.cwd) }
            if !agent.claudeSessionID.isEmpty {
                Button("Copiar sessão do Claude") { copy(agent.claudeSessionID) }
                Button("Copiar comando de retomar") { copy("ccd \(agent.args) --resume \(agent.claudeSessionID)") }
            }
        }
    }

    private func copy(_ text: String) {
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(text, forType: .string)
    }
}
