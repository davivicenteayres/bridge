import Foundation
import Testing
@testable import BridgeCore

private struct Place {
    let root = FileManager.default.temporaryDirectory.appending(path: "kb-default-\(UUID().uuidString)").resolvingSymlinksInPath()
    var home: URL { root.appending(path: "home") }
    var store: DefaultFolderStore { DefaultFolderStore(url: root.appending(path: "data/default-folder.json"), home: home) }
    var claude: URL { root.appending(path: "claude.json") }
    var known: ClaudeTrust { ClaudeTrust(url: claude) }

    init() throws { try FileManager.default.createDirectory(at: home, withIntermediateDirectories: true) }

    func make(_ name: String) throws -> String {
        let folder = home.appending(path: name)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        return folder.path
    }

    func remove() { try? FileManager.default.removeItem(at: root) }
}

private let device = SessionDevice.windows

@Suite struct DefaultFolderTests {
    @Test func theFactoryFolderIsMadeOnceAndKeepsItsMark() throws {
        let place = try Place()
        defer { place.remove() }
        let first = try place.store.ready()
        #expect(first == place.home.path + "/Bridge")
        #expect(FileManager.default.fileExists(atPath: first))
        #expect(try place.store.saved().made == DefaultFolderStore.Identity(of: first))
        #expect(try place.store.ready() == first)
        #expect(try place.store.chosen() == nil)
    }

    @Test func aChosenFolderThatIsGoneIsNotMadeAgain() throws {
        let place = try Place()
        defer { place.remove() }
        let chosen = try place.make("agentes")
        try place.store.choose(chosen)
        #expect(try place.store.ready() == chosen)
        try FileManager.default.removeItem(atPath: chosen)
        #expect(throws: DefaultFolderProblem.gone(chosen, .mac)) { try place.store.ready() }
        #expect(!FileManager.default.fileExists(atPath: chosen))
        try place.store.choose(nil)
        #expect(try place.store.folder() == place.store.factory)
    }

    @Test func aFileNobodyCanReadIsNotTakenForTheFactoryFolder() throws {
        let place = try Place()
        defer { place.remove() }
        try FileManager.default.createDirectory(at: place.store.url.deletingLastPathComponent(), withIntermediateDirectories: true)
        for text in ["{", #"{"folder":"Bridge"}"#, #"{"folder":7}"#] {
            try Data(text.utf8).write(to: place.store.url)
            #expect(throws: DefaultFolderProblem.unreadable(.mac)) { try place.store.ready() }
            #expect(!place.store.trustable(known: place.known))
        }
    }

    @Test func theWholeHomeAndTheWholeDiskAreRefused() throws {
        let place = try Place()
        defer { place.remove() }
        let store = place.store
        #expect(store.refusal(place.home.path) == DefaultFolderStore.wholeHome)
        #expect(store.refusal(place.root.path) == DefaultFolderStore.wholeHome)
        #expect(store.refusal("/") == DefaultFolderStore.wholeDisk)
        #expect(store.refusal("/Volumes/Disco") == DefaultFolderStore.wholeDisk)
        #expect(store.refusal("Bridge") != nil)
        let link = place.home.appending(path: "atalho")
        try FileManager.default.createSymbolicLink(at: link, withDestinationURL: place.home)
        #expect(store.refusal(link.path) == DefaultFolderStore.wholeHome)
        #expect(store.refusal(try place.make("agentes")) == nil)
    }

    @Test func onlyTheFolderTheBridgeMadeCanBeTrustedFromTheWindows() throws {
        let place = try Place()
        defer { place.remove() }
        let store = place.store
        #expect(store.trustable(known: place.known))
        let folder = try store.ready()
        #expect(store.trustable(known: place.known))

        try Data("x".utf8).write(to: URL(fileURLWithPath: folder + "/.DS_Store"))
        #expect(store.trustable(known: place.known))
        for name in [".claude", ".mcp.json", "CLAUDE.md", ".git", "notas.txt"] {
            let file = URL(fileURLWithPath: "\(folder)/\(name)")
            try Data("x".utf8).write(to: file)
            #expect(!store.trustable(known: place.known), "\(name)")
            try FileManager.default.removeItem(at: file)
        }

        try Data(#"{"projects":{"\#(folder)":{"hasTrustDialogAccepted":true}}}"#.utf8).write(to: place.claude)
        #expect(!store.trustable(known: place.known))
        try FileManager.default.removeItem(at: place.claude)

        try FileManager.default.removeItem(atPath: folder)
        try FileManager.default.createDirectory(atPath: folder, withIntermediateDirectories: false)
        #expect(!store.trustable(known: place.known))
    }

    @Test func aFolderThatWasAlreadyThereOrIsALinkOrWasChosenIsNotTrusted() throws {
        let there = try Place()
        defer { there.remove() }
        _ = try there.make("Bridge")
        _ = try there.store.ready()
        #expect(!there.store.trustable(known: there.known))

        let link = try Place()
        defer { link.remove() }
        let target = try link.make("outra")
        try FileManager.default.createSymbolicLink(atPath: link.store.factory, withDestinationPath: target)
        #expect(!link.store.trustable(known: link.known))

        let chosen = try Place()
        defer { chosen.remove() }
        _ = try chosen.store.ready()
        try chosen.store.choose(try chosen.make("agentes"))
        #expect(!chosen.store.trustable(known: chosen.known))
    }

    @Test func theUsedFoldersKeepTheNewestAndForgetTheRepeated() throws {
        let place = try Place()
        defer { place.remove() }
        let used = OpenedFolders(url: place.root.appending(path: "data/opened-folders.json"))
        #expect(used.load(.windows) == [])
        for number in 1...25 { used.remember(#"C:\p\"# + "\(number)", on: .windows) }
        used.remember(#"c:/P/24/"#, on: .windows)
        #expect(used.load(.windows).prefix(3) == [#"c:/P/24/"#, #"C:\p\25"#, #"C:\p\23"#])
        #expect(used.load(.windows).count == OpenedFolders.kept)
        #expect(used.load(.mac) == [])
    }

    @Test func theListMixesTheRememberedAndTheAgentsWithoutTheStandardOne() {
        let agent = { (cwd: String, at: Double, kind: BackgroundSession.Kind) in
            BackgroundSession(cwd: cwd, kind: kind, startedAt: Date(timeIntervalSince1970: at))
        }
        let offered = OpenedFolders.offered(
            remembered: ["/Users/dev/code/a"],
            sessions: [
                agent("/Users/dev/code/b", 1, .background), agent("/Users/dev/code/c", 2, .background), agent("/Users/dev/code/a", 3, .background),
                agent("/Users/dev/Bridge", 4, .background), agent("/Users/dev", 5, .background), agent("/Users/dev/code/d", 6, .interactive),
            ], standard: "/Users/dev/Bridge", home: "/Users/dev", on: .mac)
        #expect(offered == ["/Users/dev/code/a", "/Users/dev/code/c", "/Users/dev/code/b"])
    }
}

@Suite struct WindowsDefaultFolderTests {
    private func said(_ fields: [String: String], raw: [String: String] = [:], exit: Int32 = 0) -> CommandResult {
        let lines = fields.map { "\($0.key)=\(Data($0.value.utf8).base64EncodedString())" }
        return CommandResult(exitCode: exit, stdout: lines.joined(separator: "\r\n"))
    }

    @Test func theAnswerBringsTheFolderAndOnlyThePathsThatPass() throws {
        let used = #"{"windows":["C:\\code\\web","..\\x","C:\\a\\..\\b","C:\\x\u202Ey","\\\\server\\share","C:\\ok"],"mac":["/Users/dev"]}"#
        let seen = try WindowsDefaultFolder.seen(said(["folder": #"C:\Users\dev\Bridge"#, "home": #"C:\Users\dev"#, "used": used])).get()
        #expect(seen == .init(folder: #"C:\Users\dev\Bridge"#, home: #"C:\Users\dev"#, used: [#"C:\code\web"#, #"C:\ok"#]))
    }

    @Test func everyFailureSaysWhatHappened() {
        let folder = #"D:\agentes"#
        let cases: [(CommandResult, DefaultFolderProblem)] = [
            (CommandResult(exitCode: 255), .silent), (CommandResult(exitCode: -1, timedOut: true), .silent),
            (said(["folder": folder], exit: 5), .gone(folder, .windows)), (said(["folder": folder], exit: 6), .notMade(folder, .windows)),
            (said(["folder": "C:\\x\u{202E}y"], exit: 5), .gone(nil, .windows)), (said([:], exit: 6), .notMade(nil, .windows)),
            (CommandResult(exitCode: 4), .unreadable(.windows)), (said(["folder": "Bridge", "home": #"C:\Users\dev"#]), .unreadable(.windows)),
            (CommandResult(exitCode: 0), .unreadable(.windows)),
        ]
        for (result, problem) in cases { #expect(WindowsDefaultFolder.seen(result) == .failure(problem)) }
        #expect(DefaultFolderProblem.gone(nil, .windows).description == "A pasta padrão do Windows não existe mais. Troque nos Ajustes de lá.")
        #expect(DefaultFolderProblem.gone(folder, .windows).description.hasPrefix(#"A pasta padrão do Windows, D:\agentes, não existe"#))
    }
}
