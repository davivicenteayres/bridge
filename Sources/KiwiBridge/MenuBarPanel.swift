import BridgeCore
import SwiftUI

/// What drops from the menu bar icon: the mode, the RAM, the agents and the mode buttons.
struct MenuBarPanel: View {
    @Environment(AppModel.self) private var model
    @Environment(\.openWindow) private var openWindow
    @State private var confirmGame: ModeTarget?

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack(spacing: 8) {
                Circle().fill(model.mode == .code ? .green : model.mode == .game ? .purple : .gray).frame(width: 10, height: 10)
                Text(modeTitle).font(.headline)
                Spacer()
                if model.isRefreshing || model.isSwitching { ProgressView().controlSize(.mini) }
            }

            if let m = model.status?.windowsMemory {
                LabeledContent("RAM livre", value: "\(Format.gb(m.freeBytes)) de \(Format.gbWhole(m.totalBytes))")
            }
            if model.mode == .code, let list = model.agents {
                LabeledContent("Agentes", value: "\(list.agents.count) em \(Format.plural(list.groups.count, "sessão", "sessões"))")
            }

            if let run = model.modeRun {
                ModeRunPanel(run: run, compact: true)
            } else if let confirm = confirmGame {
                VStack(alignment: .leading, spacing: 8) {
                    Text(confirm == .game(now: true) ? "Desligar o WSL agora, sem avisar os agentes?" : "Avisar os agentes e desligar o WSL em 20 s?")
                        .font(.callout)
                    HStack {
                        Button("Cancelar") { confirmGame = nil }.buttonStyle(.glass)
                        Button("Confirmar") { model.switchMode(to: confirm); confirmGame = nil }
                            .buttonStyle(.glassProminent).tint(.red)
                    }
                }
            } else {
                ModeButtons(confirmGame: $confirmGame, compact: true)
            }

            Divider()
            HStack {
                Button("Abrir o Kiwi Bridge") {
                    openWindow(id: "main")
                    NSApp.activate()
                }
                Spacer()
                Button("Sair") { NSApp.terminate(nil) }
            }
            .buttonStyle(.borderless)
        }
        .padding(16)
        .frame(width: 320)
    }

    private var modeTitle: String {
        switch model.mode {
        case .code: "Modo código"
        case .game: "Modo jogo"
        case .offline: "Windows fora do ar"
        case .unknown: "Estado desconhecido"
        case nil: "Procurando o Windows…"
        }
    }
}
