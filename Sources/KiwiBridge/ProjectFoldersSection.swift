import AppKit
import BridgeCore
import SwiftUI

struct ProjectFoldersSection: View {
    @Environment(AppModel.self) private var model
    @State private var folders: [String: String] = [:]
    @State private var problem: String?

    private var store: ProjectFoldersStore { model.isDemo ? Self.demoStore : ProjectFoldersStore() }
    private static let demoStore = ProjectFoldersStore(
        url: FileManager.default.temporaryDirectory
            .appending(path: "kiwibridge-demo-\(ProcessInfo.processInfo.processIdentifier)/project-folders.json"))

    private var projects: [String] {
        let live = model.windowsAgents.map(\.project)
        return Set(live + folders.keys).sorted { $0.localizedStandardCompare($1) == .orderedAscending }
    }

    var body: some View {
        SettingsCard("Pastas dos projetos", note: SettingsTexts.projectFolders) {
            if let problem {
                Label(problem, systemImage: "exclamationmark.triangle.fill").foregroundStyle(.decide)
            }
            if projects.isEmpty {
                Text(SettingsTexts.projectFoldersEmpty)
                    .foregroundStyle(.secondary)
            }
            ForEach(projects, id: \.self) { project in
                row(project)
            }
        }
        .task {
            if model.isDemo, !FileManager.default.fileExists(atPath: store.url.path) {
                for (project, folder) in DemoService.story.projectFolders { try? store.set(project, macFolder: folder) }
            }
            folders = store.load()
        }
    }

    @ViewBuilder private func row(_ project: String) -> some View {
        let folder = folders[project]
        let guess = folder == nil ? ProjectFoldersStore.guess(project: project, macAgents: model.macAgents?.agents ?? []) : nil
        HStack(spacing: 10) {
            Image(systemName: "pc").foregroundStyle(.blue).accessibilityHidden(true)
            Text(project).scaledFont(.body) { $0.monospaced() }
            Image(systemName: "arrow.right").foregroundStyle(.secondary).accessibilityHidden(true)
            if let folder {
                Text(Format.homeRelative(folder)).scaledFont(.body) { $0.monospaced() }.lineLimit(1).truncationMode(.middle)
            } else if let guess {
                Text("\(Format.homeRelative(guess))?").scaledFont(.body) { $0.monospaced() }.foregroundStyle(.secondary).lineLimit(1)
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
