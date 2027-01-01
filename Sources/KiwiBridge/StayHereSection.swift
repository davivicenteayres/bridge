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
        SettingsCard(Words.SettingsFolders.stayHere, note: Words.SettingsFolders.stayHereSays) {
            if let problem {
                Label(problem, systemImage: "exclamationmark.triangle.fill")
                    .foregroundStyle(.decideText)
                    .fixedSize(horizontal: false, vertical: true)
            }
            if list.entries.isEmpty, problem == nil {
                Text(Words.SettingsFolders.stayHereNone)
                    .foregroundStyle(.secondary)
            }
            ForEach(list.entries) { entry in
                HStack(spacing: 10) {
                    Image(systemName: "lock.fill").foregroundStyle(.decide).accessibilityHidden(true)
                    VStack(alignment: .leading, spacing: 1) {
                        Text(StayHereList.displayPath(entry.path)).scaledFont(.body) { $0.monospaced() }
                        Text(
                            Words.SettingsFolders.marked(
                                day: entry.addedAt.formatted(Date.FormatStyle(date: .abbreviated, time: .omitted, locale: Language.now.locale)))
                        )
                        .scaledFont(.caption).foregroundStyle(.secondary)
                    }
                    Spacer()
                    Button(Words.SettingsFolders.unmark) { removing = entry }
                        .buttonStyle(.borderless)
                        .accessibilityLabel(Words.SettingsFolders.unmarkOf(folder: StayHereList.displayPath(entry.path)))
                }
            }
            HStack {
                Button(Words.SettingsFolders.markFolder, action: choose).buttonStyle(.glass).disabled(problem != nil)
                if let note { Text(note).scaledFont(.callout).foregroundStyle(.secondary) }
            }
        }
        .task { load() }
        .alert(
            Words.SettingsFolders.unmarkAsk(folder: removing.map { StayHereList.displayPath($0.path) } ?? ""),
            isPresented: Binding(
                get: { removing != nil }, set: { if !$0 { removing = nil } })
        ) {
            Button(Words.SettingsFolders.unmark, role: .destructive) {
                if let entry = removing { remove(entry) }
                removing = nil
            }
            Button(Words.Buttons.cancel, role: .cancel) { removing = nil }
        } message: {
            Text(Words.SettingsFolders.unmarkSays)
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
        panel.prompt = Words.SettingsFolders.mark
        panel.message = Words.SettingsFolders.markWhich
        guard panel.runModal() == .OK else { return }
        var updated = list
        let added = panel.urls.filter { updated.add($0.path) }.count
        let skipped = panel.urls.count - added
        save(updated)
        note = skipped > 0 ? Words.SettingsFolders.alreadyMarked(count: skipped) : nil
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
            problem = Words.SettingsFolders.listNotSaved(why: error.localizedDescription)
        }
    }
}
