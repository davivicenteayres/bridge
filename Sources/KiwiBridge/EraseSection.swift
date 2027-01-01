import AppKit
import BridgeCore
import SwiftUI

struct EraseSection: View {
    @Environment(AppModel.self) private var model
    @Environment(HostModel.self) private var host: HostModel?
    @Environment(OpensWithMac.self) private var opensWithMac: OpensWithMac?
    @State private var isAsking = false

    var body: some View {
        SettingsCard(EraseTexts.title, note: EraseTexts.about) {
            Button(EraseTexts.button, role: .destructive) { isAsking = true }
                .buttonStyle(.glass)
        }
        .sheet(isPresented: $isAsking) { EraseSheet(erase: erase) }
        .task { if model.isDemo, CommandLine.arguments.contains("--demo-erase") { isAsking = true } }
    }

    private func erase() async -> [String] {
        guard let host, !model.isDemo else { return [EraseTexts.failed] }
        model.setElo(false)
        switch await host.eraseHere() {
        case .stayed(let lines):
            model.setElo(EloSwitch.isOn())
            return lines
        case .erased(let lines):
            await leave(lines + (opensWithMac?.turnOff() ?? []) + [EraseTexts.closes], host)
            return []
        }
    }

    private func leave(_ lines: [String], _ host: HostModel) async {
        forgetsTheSettings()
        let told = NSAlert()
        told.messageText = "Bridge"
        told.informativeText = lines.joined(separator: "\n\n")
        told.runModal()
        _ = await host.eraseHere()
        forgetsTheSettings()
        exit(0)
    }

    private func forgetsTheSettings() {
        guard let ours = Bundle.main.bundleIdentifier else { return }
        UserDefaults.standard.removePersistentDomain(forName: ours)
    }
}

struct EraseSheet: View {
    @Environment(\.dismiss) private var dismiss
    let erase: () async -> [String]
    @State var isBusy = false
    @State var refused: [String] = []

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text(EraseTexts.question).scaledFont(.title2) { $0.bold() }
            if refused.isEmpty {
                list(EraseTexts.goesTitle, EraseTexts.goes)
                list(EraseTexts.staysTitle, EraseTexts.stays)
                Text(EraseTexts.warning)
                    .padding(12)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .background(Tone.decide.opacity(0.15), in: .rect(cornerRadius: 10))
            } else {
                ForEach(refused, id: \.self) { Text($0).foregroundStyle(.decideText).textSelection(.enabled) }
            }
            HStack(spacing: 8) {
                Spacer(minLength: 0)
                GrowingButton(refused.isEmpty ? EraseTexts.cancel : EraseTexts.close, role: .cancel) { dismiss() }.keyboardShortcut(.cancelAction)
                GrowingButton(isBusy ? EraseTexts.busy : refused.isEmpty ? EraseTexts.confirm : EraseTexts.again, role: .destructive) {
                    isBusy = true
                    Task {
                        refused = await erase()
                        isBusy = false
                    }
                }
                .buttonStyle(.borderedProminent)
                .tint(Tone.alert)
            }
            .disabled(isBusy)
        }
        .fixedSize(horizontal: false, vertical: true)
        .padding(24)
        .frame(width: 480)
        .interactiveDismissDisabled(isBusy)
    }

    private func list(_ title: String, _ lines: [String]) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(title).bold()
            ForEach(lines, id: \.self) { Text("• \($0)") }
        }
    }
}
