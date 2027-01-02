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
        SettingsCard(Words.SettingsFolders.projects, note: Words.SettingsFolders.projectsMac) {
            if let problem {
                Label(problem, systemImage: "exclamationmark.triangle.fill").foregroundStyle(.decideText)
            }
            if projects.isEmpty, !isUnread {
                Text(Words.SettingsFolders.noProjectsMac)
                    .foregroundStyle(.quietText)
            }
            if !isUnread { ForEach(projects, id: \.self) { row($0) } }
            if isUnread {
                EmptyView()
            } else if adding == nil {
                GrowingButton(Words.SettingsFolders.add) { pickNew() }.buttonStyle(.glass).controlSize(.small)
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
        .alert(
            Words.SettingsFolders.forgetAsk(project: forgetting ?? ""), isPresented: Binding(get: { forgetting != nil }, set: { if !$0 { forgetting = nil } })
        ) {
            Button(Words.SettingsFolders.forget, role: .destructive) { if let forgetting { set(forgetting, nil) } }
            Button(Words.Buttons.cancel, role: .cancel) {}
        } message: {
            Text(Words.SettingsFolders.stays)
        }
    }

    @ViewBuilder private func row(_ project: String) -> some View {
        let folder = folders[project]
        let guess = folder == nil ? ProjectFoldersStore.guess(project: project, macAgents: model.macAgents?.agents ?? []) : nil
        HStack(spacing: 10) {
            Image(systemName: "pc").foregroundStyle(.blue).accessibilityHidden(true)
            Text(project).scaledFont(.body) { $0.monospaced() }
            Image(systemName: "arrow.right").foregroundStyle(.quietText).accessibilityHidden(true)
            if let folder {
                Text(Format.homeRelative(folder)).scaledFont(.body) { $0.monospaced() }.lineLimit(1).truncationMode(.middle)
            } else if let guess {
                Text("\(Format.homeRelative(guess))?").scaledFont(.body) { $0.monospaced() }.foregroundStyle(.quietText).lineLimit(1)
            } else {
                Text(Words.SettingsFolders.noFolder).foregroundStyle(.quietText)
            }
            Spacer()
            if let guess {
                Button(Words.SettingsFolders.useThis) { set(project, guess) }.buttonStyle(.borderless)
            }
            Button(folder == nil ? Words.SettingsFolders.choose : Words.SettingsFolders.change) { choose(project) }.buttonStyle(.borderless)
            if folder != nil {
                Button(Words.SettingsFolders.forget) { forgetting = project }.buttonStyle(.borderless)
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Words.SettingsFolders.onMac(project: project, folder: folder.map(Format.homeRelative) ?? Words.SettingsFolders.noFolder))
    }

    @ViewBuilder private var form: some View {
        if let folder = adding?.folder {
            VStack(alignment: .leading, spacing: 8) {
                Text(Format.homeRelative(folder)).scaledFont(.body) { $0.monospaced() }
                TextField(Words.SettingsFolders.projectName, text: Binding(get: { adding?.name ?? "" }, set: { adding?.name = $0 }))
                    .textFieldStyle(.roundedBorder).onSubmit(add)
                Text(Words.SettingsFolders.sameName).foregroundStyle(.quietText)
                HStack(spacing: 8) {
                    GrowingButton(Words.Buttons.cancel, role: .cancel) { (adding, problem) = (nil, nil) }.buttonStyle(.glass)
                    GrowingButton(Words.SettingsFolders.keep, action: add).buttonStyle(.filled(.accent))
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
        panel.prompt = Words.SettingsFolders.pick
        panel.message = Words.SettingsFolders.whichFolder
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
        panel.prompt = Words.SettingsFolders.pick
        panel.message = Words.SettingsFolders.whereIs(project: project)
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
            problem = Words.SettingsFolders.notSaved(why: error.localizedDescription)
        }
    }
}
