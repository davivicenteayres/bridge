import AppKit
import BridgeCore
import SwiftUI

struct StayHereSection: View {
    @Environment(AppModel.self) private var model
    @State private var list = StayHereList()
    @State private var problem: String?
    @State private var note: String?
    @State private var removing: StayHereList.Entry?

    private var store: StayHereStore { model.isDemo ? Self.demoStore : StayHereStore() }
    private static let demoStore = StayHereStore(
        url: FileManager.default.temporaryDirectory
            .appending(path: "kiwibridge-demo-\(ProcessInfo.processInfo.processIdentifier)/stay-here.json"))

    var body: some View {
        SettingsCard("Nunca sai daqui", note: SettingsTexts.stayHere) {
            if let problem {
                Label(problem, systemImage: "exclamationmark.triangle.fill")
                    .foregroundStyle(.decideText)
                    .fixedSize(horizontal: false, vertical: true)
            }
            if list.entries.isEmpty, problem == nil {
                Text(SettingsTexts.stayHereEmpty)
                    .foregroundStyle(.secondary)
            }
            ForEach(list.entries) { entry in
                HStack(spacing: 10) {
                    Image(systemName: "lock.fill").foregroundStyle(.decide).accessibilityHidden(true)
                    VStack(alignment: .leading, spacing: 1) {
                        Text(StayHereList.displayPath(entry.path)).scaledFont(.body) { $0.monospaced() }
                        Text("marcado \(entry.addedAt.formatted(date: .abbreviated, time: .omitted))")
                            .scaledFont(.caption).foregroundStyle(.secondary)
                    }
                    Spacer()
                    Button("Tirar a marca") { removing = entry }
                        .buttonStyle(.borderless)
                        .accessibilityLabel("Tirar a marca de \(StayHereList.displayPath(entry.path))")
                }
            }
            HStack {
                Button("Marcar pasta…", action: choose).buttonStyle(.glass).disabled(problem != nil)
                if let note { Text(note).scaledFont(.callout).foregroundStyle(.secondary) }
            }
        }
        .task { load() }
        .alert(
            "Tirar a marca de \(removing.map { StayHereList.displayPath($0.path) } ?? "")?",
            isPresented: Binding(
                get: { removing != nil }, set: { if !$0 { removing = nil } })
        ) {
            Button("Tirar a marca", role: .destructive) {
                if let entry = removing { remove(entry) }
                removing = nil
            }
            Button("Cancelar", role: .cancel) { removing = nil }
        } message: {
            Text("Os agentes dessa pasta vão poder mudar de computador, levando os arquivos e a conversa.")
        }
    }

    private func load() {
        if model.isDemo, !FileManager.default.fileExists(atPath: store.url.path) {
            try? store.save(DemoService.story.stayHere(at: Date()))
        }
        do {
            list = try store.load()
            problem = nil
        } catch {
            problem = error.description
        }
    }

    private func choose() {
        let panel = NSOpenPanel()
        panel.canChooseDirectories = true
        panel.canChooseFiles = false
        panel.allowsMultipleSelection = true
        panel.prompt = "Marcar"
        panel.message = "Escolha as pastas cujos agentes nunca saem deste Mac"
        guard panel.runModal() == .OK else { return }
        var updated = list
        let added = panel.urls.filter { updated.add($0.path) }.count
        let skipped = panel.urls.count - added
        save(updated)
        note = skipped > 0 ? "\(skipped == 1 ? "Uma pasta já estava" : "\(skipped) pastas já estavam") dentro de uma marca." : nil
    }

    private func remove(_ entry: StayHereList.Entry) {
        var updated = list
        updated.remove(entry.path)
        save(updated)
        note = nil
    }

    private func save(_ updated: StayHereList) {
        do {
            try store.save(updated)
            withAnimation(.smooth(duration: 0.2)) { list = updated }
            problem = nil
        } catch {
            problem = "Não consegui gravar a lista: \(error.localizedDescription)"
        }
    }
}
