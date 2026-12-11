import BridgeCore
import SwiftUI

struct AgentsView: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        VStack(alignment: .leading, spacing: 24) {
            PageHeader(title: "Agentes", subtitle: "O que roda no WSL agora, por sessão do Rex")
            if let problems = model.agents?.problems, !problems.isEmpty {
                ProblemsBox(problems: problems)
            }
            AgentsTable(showOpenButton: true)
        }
    }
}

/// The agents grouped by Rex session, with the columns of the design.
struct AgentsTable: View {
    @Environment(AppModel.self) private var model
    var showOpenButton = true

    var body: some View {
        if let list = model.agents, !list.agents.isEmpty {
            Grid(alignment: .leading, horizontalSpacing: 18, verticalSpacing: 0) {
                GridRow {
                    header("Agente"); header("Sessão do Rex"); header("Pasta"); header("ccd"); header("Tempo")
                    if showOpenButton { header("") }
                }
                .padding(.bottom, 8)
                ForEach(list.groups) { group in
                    Divider().gridCellUnsizedAxes(.horizontal)
                    GridRow {
                        Text(group.name.uppercased())
                            .font(.caption.weight(.bold))
                            .tracking(0.6)
                            .foregroundStyle(.secondary)
                            .gridCellColumns(showOpenButton ? 6 : 5)
                    }
                    .padding(.top, 14)
                    .padding(.bottom, 6)
                    ForEach(group.agents) { agent in
                        Divider().gridCellUnsizedAxes(.horizontal)
                        AgentRow(agent: agent, showOpenButton: showOpenButton)
                    }
                }
            }
            .padding(.horizontal, 4)
        } else {
            ContentUnavailableView(emptyTitle, systemImage: emptySymbol, description: Text(emptyDetail))
                .frame(maxWidth: .infinity, minHeight: 200)
        }
    }

    private func header(_ text: String) -> some View {
        Text(text).font(.caption.weight(.semibold)).foregroundStyle(.secondary)
    }

    private var emptyTitle: String { model.mode == .game ? "WSL desligado" : "Nenhum agente rodando" }
    private var emptySymbol: String { model.mode == .game ? "gamecontroller" : "asterisk" }
    private var emptyDetail: String {
        switch model.mode {
        case .game: "Os agentes voltam quando você entrar no modo código."
        case .code: "Abra agentes com win agente PROJETO PAPEL."
        default: "Esperando o Windows responder."
        }
    }
}

struct AgentRow: View {
    @Environment(AppModel.self) private var model
    let agent: Agent
    let showOpenButton: Bool

    var body: some View {
        GridRow {
            Label {
                Text(agent.rexWindow ?? agent.args).bold()
            } icon: {
                Image(systemName: "asterisk").foregroundStyle(.orange)
            }
            Text(agent.rexSession ?? "–")
            Text(agent.displayCwd).font(.callout.monospaced()).foregroundStyle(.secondary)
                .frame(maxWidth: .infinity, alignment: .leading)
            Text("ccd \(agent.args)").font(.callout.monospaced())
            Text(Format.running(agent.runningSeconds)).monospacedDigit()
            if showOpenButton {
                Button("Abrir no Rex", systemImage: "arrow.up.forward.app") { model.openInRex(agent) }
                    .buttonStyle(.glass)
                    .controlSize(.small)
                    .disabled(agent.rexSessionID == nil)
                    .help("Mostra a aba \(agent.rexWindow ?? "") da sessão \(agent.rexSession ?? "") no Rex")
            }
        }
        .padding(.vertical, 10)
        .contextMenu {
            Button("Copiar sessão do Claude") { copy(agent.claudeSessionID) }
            Button("Copiar comando de retomar") { copy("ccd \(agent.args) --resume \(agent.claudeSessionID)") }
        }
    }

    private func copy(_ text: String) {
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(text, forType: .string)
    }
}
