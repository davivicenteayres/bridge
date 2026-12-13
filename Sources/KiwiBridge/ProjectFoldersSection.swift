import AppKit
import BridgeCore
import SwiftUI

/// Ajustes → "Pastas no Mac" (T1068): where each Windows project lives on this Mac, so the Ponte
/// knows where an agent continues when it comes here. Lists the projects of the Windows agents and
/// the ones already set; a project with no folder shows a guess (a Mac agent in a folder of the same
/// name) that the person confirms.
struct ProjectFoldersSection: View {
    @Environment(AppModel.self) private var model
    @State private var folders: [String: String] = [:]
    @State private var problem: String?

    /// The demo sets folders in a copy that lives as long as the app, never in the Mac's file.
    private var store: ProjectFoldersStore { model.isDemo ? Self.demoStore : ProjectFoldersStore() }
    private static let demoStore = ProjectFoldersStore(
        url: FileManager.default.temporaryDirectory
            .appending(path: "kiwibridge-demo-\(ProcessInfo.processInfo.processIdentifier)/project-folders.json"))

    /// The Windows projects with agents now, and the ones already set, by name.
    private var projects: [String] {
        let live = (model.agents?.agents ?? []).map(\.project)
        return Set(live + folders.keys).sorted { $0.localizedStandardCompare($1) == .orderedAscending }
    }

    var body: some View {
        Section {
            if let problem {
                Label(problem, systemImage: "exclamationmark.triangle.fill").foregroundStyle(.orange)
            }
            if projects.isEmpty {
                Text("Nenhum projeto do Windows ainda. Eles aparecem aqui quando houver agentes rodando lá.")
                    .foregroundStyle(.secondary)
            }
            ForEach(projects, id: \.self) { project in
                row(project)
            }
        } header: {
            Text("Pastas no Mac")
        } footer: {
            Text("Onde fica, neste Mac, o mesmo repo de cada projeto do Windows. Um agente só vem pra cá quando o projeto dele tem pasta aqui.")
                .foregroundStyle(.secondary)
        }
        .task { folders = store.load() }
    }

    @ViewBuilder private func row(_ project: String) -> some View {
        let folder = folders[project]
        let guess = folder == nil ? ProjectFoldersStore.guess(project: project, macAgents: model.macAgents?.agents ?? []) : nil
        HStack(spacing: 10) {
            Image(systemName: "pc").foregroundStyle(.blue).accessibilityHidden(true)
            Text(project).font(.body.monospaced())
            Image(systemName: "arrow.right").foregroundStyle(.secondary).accessibilityHidden(true)
            if let folder {
                Text(Format.homeRelative(folder)).font(.body.monospaced()).lineLimit(1).truncationMode(.middle)
            } else if let guess {
                Text("\(Format.homeRelative(guess))?").font(.body.monospaced()).foregroundStyle(.secondary).lineLimit(1)
            } else {
                Text("sem pasta").foregroundStyle(.secondary)
            }
            Spacer()
            if let guess {
                Button("Usar esta") { set(project, guess) }.buttonStyle(.borderless)
            }
            Button(folder == nil ? "Escolher…" : "Trocar…") { choose(project) }.buttonStyle(.borderless)
            if folder != nil {
                Button("Esquecer") { set(project, nil) }.buttonStyle(.borderless)
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel("\(project) no Mac: \(folder.map(Format.homeRelative) ?? "sem pasta")")
    }

    private func choose(_ project: String) {
        let panel = NSOpenPanel()
        panel.canChooseDirectories = true
        panel.canChooseFiles = false
        panel.allowsMultipleSelection = false
        panel.prompt = "Usar"
        panel.message = "Onde fica o projeto \(project) neste Mac?"
        if let current = folders[project] { panel.directoryURL = URL(fileURLWithPath: current) }
        guard panel.runModal() == .OK, let url = panel.url else { return }
        set(project, url.path)
    }

    private func set(_ project: String, _ folder: String?) {
        do {
            try store.set(project, macFolder: folder)
            folders = store.load()
            problem = nil
        } catch {
            problem = "Não consegui gravar: \(error.localizedDescription)"
        }
    }
}
