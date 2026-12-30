import BridgeCore
import SwiftUI

struct MenuBarPanel: View {
    @Environment(\.palette) private var palette
    @Environment(AppModel.self) private var model
    @Environment(GateModel.self) private var gate
    @Environment(HostModel.self) private var host: HostModel?
    @Environment(\.openWindow) private var openWindow
    @State private var confirmGame: ModeTarget?

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack(spacing: 8) {
                Circle().fill(model.mode == .code ? palette[.live] : model.mode == .game ? .purple : .gray).frame(width: 10, height: 10)
                Text(modeTitle).scaledFont(.headline)
                Spacer()
                if model.isRefreshing || model.isSwitching { ProgressView().controlSize(.mini) }
            }

            if let m = model.status?.windowsMemory {
                LabeledContent("RAM livre", value: "\(Format.gb(m.freeBytes)) de \(Format.gbWhole(m.totalBytes))")
            }
            if model.mode == .code, model.windowsSessions != nil {
                LabeledContent("Agentes", value: "\(model.windowsAgents.count) em segundo plano")
            }

            if let request = gate.current {
                Button {
                    gate.focus()
                } label: {
                    HStack(spacing: 10) {
                        PhaseBadge(phase: request.phase, size: 24)
                        VStack(alignment: .leading, spacing: 1) {
                            Text("\(request.commandLine) · \(request.request?.repo ?? request.channel)").bold().lineLimit(1)
                            Text("@\(request.from) · \(RequestStyle.short(request))").scaledFont(.caption).foregroundStyle(.secondary)
                        }
                        Spacer(minLength: 0)
                        Image(systemName: "chevron.right").scaledFont(.caption).foregroundStyle(.tertiary)
                    }
                    .padding(10)
                    .contentShape(.rect)
                }
                .buttonStyle(.plain)
                .glassEffect(.regular.tint(RequestStyle.color(request.phase, palette).opacity(0.15)), in: .rect(cornerRadius: 14))
                .transition(.opacity.combined(with: .scale(scale: 0.95)))
            }

            if let run = model.modeRun {
                ModeRunPanel(run: run, compact: true)
            } else if let confirm = confirmGame {
                VStack(alignment: .leading, spacing: 8) {
                    Text(confirmText(confirm))
                        .scaledFont(.callout)
                    HStack {
                        Button("Cancelar") { confirmGame = nil }.buttonStyle(.glass)
                        Button("Confirmar") {
                            model.switchMode(to: confirm); confirmGame = nil
                        }
                        .buttonStyle(.glassProminent).tint(Tone.alert)
                    }
                }
            } else {
                ModeButtons(confirmGame: $confirmGame, compact: true)
            }

            ThemeLine()
            if host?.answersOthers == true {
                Text(SettingsTexts.leavesOthers)
                    .scaledFont(.caption)
                    .foregroundStyle(.secondary)
                    .fixedSize(horizontal: false, vertical: true)
            }
            HStack {
                Button("Abrir a Bridge") {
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
        .moving(.smooth, value: gate.current)
    }

    private func confirmText(_ target: ModeTarget) -> String {
        target == .game(now: true)
            ? "Liberar o Windows agora? Os agentes param no meio do que estiverem fazendo."
            : "Liberar o Windows? Os agentes esperam terminar o que estão fazendo (até \(BridgeConfig().turnWaitMinutes) min)."
    }

    private var modeTitle: String {
        switch model.mode {
        case .code: "Windows trabalhando"
        case .game: "Windows livre"
        case .offline: "Windows fora do ar"
        case .unknown: "Estado desconhecido"
        case nil: "Procurando o Windows…"
        }
    }
}
