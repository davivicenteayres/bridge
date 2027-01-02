import BridgeCore
import SwiftUI

struct MenuBarPanel: View {
    @Environment(\.palette) private var palette
    @Environment(AppModel.self) private var model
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
                LabeledContent(Words.MenuBar.memory, value: Words.MenuBar.freeOf(free: Format.gb(m.freeBytes), total: Format.gbWhole(m.totalBytes)))
            }
            if model.mode == .code, model.windowsSessions != nil {
                LabeledContent(Words.Tabs.agents, value: Words.MenuBar.background(total: "\(model.windowsAgents.count)"))
            }

            if let run = model.modeRun {
                ModeRunPanel(run: run, compact: true)
            } else if let confirm = confirmGame {
                VStack(alignment: .leading, spacing: 8) {
                    Text(confirmText(confirm))
                        .scaledFont(.callout)
                    HStack {
                        Button(Words.MenuBar.cancel) { confirmGame = nil }.buttonStyle(.glass)
                        Button(Words.MenuBar.confirm) {
                            model.switchMode(to: confirm); confirmGame = nil
                        }
                        .buttonStyle(.glassProminent).tint(Tone.alert)
                    }
                }
            } else if !model.isHomeNew {
                ModeButtons(confirmGame: $confirmGame, compact: true)
            }

            ThemeLine()
            if let inSight = host?.inSight { Text(inSight).scaledFont(.callout).fixedSize(horizontal: false, vertical: true) }
            if let awake = ComputerHub.awakeNote(guests: (host?.guests ?? 0) + model.homeGuests, on: model.macPlace?.state) {
                AwakeLine(note: awake)
            }
            if let asked = host?.account?.vouching, !asked.isOver {
                Button(Words.Waits.title) {
                    openWindow(id: "main")
                    NSApp.activate()
                }
                .buttonStyle(.glassProminent)
            }
            if host?.answersOthers == true {
                Text(Words.SettingsPage.leavesOthers)
                    .scaledFont(.caption)
                    .foregroundStyle(.secondary)
                    .fixedSize(horizontal: false, vertical: true)
            }
            HStack {
                Button(Words.MenuBar.open) {
                    openWindow(id: "main")
                    NSApp.activate()
                }
                Spacer()
                Button(Words.MenuBar.quit) { NSApp.terminate(nil) }
            }
            .buttonStyle(.borderless)
        }
        .padding(16)
        .frame(width: 320)
    }

    private func confirmText(_ target: ModeTarget) -> String {
        target == .game(now: true)
            ? Words.MenuBar.askNow
            : Words.MenuBar.ask(minutes: "\(BridgeConfig().turnWaitMinutes)")
    }

    private var modeTitle: String {
        if model.isHomeNew { return Words.FirstJoin.onThisMac(agents: Words.AgentList.agents(count: model.macAgents?.agents.count ?? 0)) }
        return switch model.mode {
        case .code: Words.MenuBar.working
        case .game: Words.MenuBar.free
        case .offline: Words.MenuBar.away
        case .unknown: Words.MenuBar.unknown
        case nil: Words.MenuBar.looking
        }
    }
}
