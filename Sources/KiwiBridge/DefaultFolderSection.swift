import AppKit
import BridgeCore
import SwiftUI

struct DefaultFolderSection: View {
    @Environment(AppModel.self) private var model
    @State private var folder: String?
    @State private var isFactory = true
    @State private var problem: String?
    @State private var note: String?
    @State private var asking: String?
    @State private var working = false

    private var store: DefaultFolderStore { model.isDemo ? Self.demoStore : DefaultFolderStore() }
    private static let demoStore = DefaultFolderStore(
        url: FileManager.default.temporaryDirectory
            .appending(path: "kiwibridge-demo-\(ProcessInfo.processInfo.processIdentifier)/default-folder.json"),
        home: URL(fileURLWithPath: "/Users/dev"))

    var body: some View {
        SettingsCard(Words.SettingsFolders.standard, note: Words.SettingsFolders.standardMac) {
            if let problem {
                Label(problem, systemImage: "exclamationmark.triangle.fill")
                    .foregroundStyle(.decideText)
                    .fixedSize(horizontal: false, vertical: true)
            }
            HStack(spacing: 10) {
                Image(systemName: "folder.fill").foregroundStyle(.tint).accessibilityHidden(true)
                Text(folder.map(shown) ?? Words.SettingsFolders.unknown)
                    .scaledFont(.body) { $0.monospaced() }
                    .lineLimit(1).truncationMode(.middle)
                Spacer()
                if working { ProgressView().controlSize(.small) }
                if !isFactory {
                    Button(Words.SettingsFolders.backTo(folder: shown(store.factory))) { save(nil) }.buttonStyle(.borderless).disabled(working)
                }
                Button(Words.SettingsFolders.change, action: choose).buttonStyle(.borderless).disabled(working)
            }
            if let note {
                Text(note).scaledFont(.callout).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            }
        }
        .task { load() }
        .alert(
            Words.SettingsFolders.useAsk(folder: asking.map(shown) ?? ""),
            isPresented: Binding(get: { asking != nil }, set: { if !$0 { asking = nil } })
        ) {
            Button(Words.SettingsFolders.trustAndUse) {
                if let asking { use(asking) }
                asking = nil
            }
            Button(Words.Buttons.cancel, role: .cancel) { asking = nil }
        } message: {
            Text(Words.SettingsFolders.trust)
        }
    }

    private func shown(_ path: String) -> String { model.isDemo ? path.replacing("/Users/dev", with: "~") : Format.homeRelative(path) }

    private func load() {
        do {
            folder = try store.folder()
            isFactory = try store.chosen() == nil
            problem = nil
        } catch {
            folder = nil
            isFactory = false
            problem = error.description
        }
    }

    private func choose() {
        let panel = NSOpenPanel()
        panel.canChooseDirectories = true
        panel.canChooseFiles = false
        panel.canCreateDirectories = true
        panel.allowsMultipleSelection = false
        panel.prompt = Words.SettingsFolders.pick
        panel.message = Words.SettingsFolders.whereStart
        guard panel.runModal() == .OK, let url = panel.url else { return }
        if let refusal = store.refusal(url.path) {
            problem = refusal
            return
        }
        problem = nil
        asking = url.path
    }

    private func use(_ path: String) {
        guard save(path), !model.isDemo else { return }
        working = true
        Task {
            let trusted = await store.trustNow(path)
            working = false
            note = trusted ? nil : Words.SettingsFolders.asksLater
        }
    }

    @discardableResult
    private func save(_ path: String?) -> Bool {
        note = nil
        do {
            try store.choose(path)
        } catch {
            problem = Words.SettingsFolders.notSaved(why: error.localizedDescription)
            return false
        }
        load()
        return true
    }
}
