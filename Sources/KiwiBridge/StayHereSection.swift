import AppKit
import BridgeCore
import SwiftUI

/// Ajustes → "Nunca sai daqui" (T962): the folders on this Mac whose agents never go to another
/// computer. The Ponte reads the same list and refuses to move those agents, saying why.
struct StayHereSection: View {
    @Environment(AppModel.self) private var model
    @State private var list = StayHereList()
    @State private var problem: String?
    @State private var note: String?
    @State private var removing: StayHereList.Entry?

    /// The demo marks folders in a copy that lives as long as the app, never in the Mac's list.
    private var store: StayHereStore { model.isDemo ? Self.demoStore : StayHereStore() }
    private static let demoStore = StayHereStore(
        url: FileManager.default.temporaryDirectory
            .appending(path: "kiwibridge-demo-\(ProcessInfo.processInfo.processIdentifier)/stay-here.json"))

    var body: some View {
        Section {
            if let problem {
                Label(problem, systemImage: "exclamationmark.triangle.fill")
                    .foregroundStyle(.orange)
                    .fixedSize(horizontal: false, vertical: true)
            }
            if list.entries.isEmpty, problem == nil {
                Text("Nenhum projeto marcado. Os agentes de qualquer pasta podem ir pro Windows.")
                    .foregroundStyle(.secondary)
            }
            ForEach(list.entries) { entry in
                HStack(spacing: 10) {
                    Image(systemName: "lock.fill").foregroundStyle(.orange).accessibilityHidden(true)
                    VStack(alignment: .leading, spacing: 1) {
                        Text(StayHereList.displayPath(entry.path)).font(.body.monospaced())
                        Text("marcado \(entry.addedAt.formatted(date: .abbreviated, time: .omitted))")
                            .font(.caption).foregroundStyle(.secondary)
                    }
                    Spacer()
                    Button("Tirar a marca") { removing = entry }
                        .buttonStyle(.borderless)
                        .accessibilityLabel("Tirar a marca de \(StayHereList.displayPath(entry.path))")
                }
            }
            HStack {
                Button("Marcar pasta…", action: choose).disabled(problem != nil)
                if let note { Text(note).font(.callout).foregroundStyle(.secondary) }
            }
        } header: {
            Text("Nunca sai daqui")
        } footer: {
            Text(
                "Nem os arquivos nem a conversa dos agentes dessas pastas (e das pastas dentro delas) vão pra outro computador. A Ponte não move esses agentes e diz por quê."
            )
            .foregroundStyle(.secondary)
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
