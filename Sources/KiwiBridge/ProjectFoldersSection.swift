import AppKit
import BridgeCore
import SwiftUI

struct ProjectFoldersSection: View {
    @Environment(AppModel.self) private var model
    @State private var folders: [String: String] = [:]
    @State private var problem: String?
    @State private var adding: Adding?
    @State private var forgetting: String?
    @State private var isUnread = false

    private struct Adding {
        var folder: String
        var name: String
    }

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
                Label(problem, systemImage: "exclamationmark.triangle.fill").foregroundStyle(.decideText)
            }
            if projects.isEmpty, !isUnread {
                Text(SettingsTexts.projectFoldersEmpty)
                    .foregroundStyle(.secondary)
            }
            if !isUnread { ForEach(projects, id: \.self) { row($0) } }
            if isUnread {
                EmptyView()
            } else if adding == nil {
                GrowingButton("Adicionar pasta…") { pickNew() }.buttonStyle(.glass).controlSize(.small)
            } else {
                form
            }
        }
        .task {
            if model.isDemo, !FileManager.default.fileExists(atPath: store.url.path) {
                for (project, folder) in DemoService.story.projectFolders { try? store.set(project, macFolder: folder) }
            }
            read()
        }
        .alert("Esquecer \(forgetting ?? "")?", isPresented: Binding(get: { forgetting != nil }, set: { if !$0 { forgetting = nil } })) {
            Button("Esquecer", role: .destructive) { if let forgetting { set(forgetting, nil) } }
            Button("Cancelar", role: .cancel) {}
        } message: {
            Text(SettingsTexts.projectForgetStays)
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
                Button("Esquecer") { forgetting = project }.buttonStyle(.borderless)
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel("\(project) no Mac: \(folder.map(Format.homeRelative) ?? "sem pasta")")
    }

    @ViewBuilder private var form: some View {
        if let folder = adding?.folder {
            VStack(alignment: .leading, spacing: 8) {
                Text(Format.homeRelative(folder)).scaledFont(.body) { $0.monospaced() }
                TextField("Nome do projeto", text: Binding(get: { adding?.name ?? "" }, set: { adding?.name = $0 }))
                    .textFieldStyle(.roundedBorder).onSubmit(add)
                Text(SettingsTexts.projectSameName).foregroundStyle(.secondary)
                HStack(spacing: 8) {
                    GrowingButton("Cancelar", role: .cancel) { (adding, problem) = (nil, nil) }.buttonStyle(.glass)
                    GrowingButton("Guardar", action: add).buttonStyle(.glassProminent)
                }
                .controlSize(.small)
            }
        }
    }

    private func read() {
        do { (folders, isUnread, problem) = (try store.read(), false, nil) } catch { (isUnread, problem) = (true, error.description) }
    }

    private func pickNew() {
        let panel = NSOpenPanel()
        panel.canChooseDirectories = true
        panel.canChooseFiles = false
        panel.allowsMultipleSelection = false
        panel.prompt = "Usar"
        panel.message = "Qual é a pasta do projeto neste Mac?"
        guard panel.runModal() == .OK, let url = panel.url else { return }
        (adding, problem) = (Adding(folder: url.path, name: url.lastPathComponent), nil)
    }

    private func add() {
        guard let new = adding else { return }
        do {
            try store.add(new.name, macFolder: new.folder)
            read()
            adding = nil
        } catch {
            problem = error.description
        }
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
            read()
        } catch let refused as ProjectFolderRefusal {
            problem = refused.description
        } catch {
            problem = "Não consegui gravar: \(error.localizedDescription)"
        }
    }
}
