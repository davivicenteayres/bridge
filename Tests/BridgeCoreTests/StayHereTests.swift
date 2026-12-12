import Foundation
import Testing
@testable import BridgeCore

@Suite struct StayHereListTests {
    let list = StayHereList(entries: [.init(path: "/Users/dev/work/web-server")])

    @Test(arguments: [
        "/Users/dev/work/web-server",
        "/Users/dev/work/web-server/",
        "/Users/dev/work/web-server/api/src",
        "/users/DEV/Work/Web-Server/api",          // APFS ignores case: so do we
        "/Users/dev/work/other/../web-server/x",
    ])
    func coveredPaths(path: String) {
        #expect(list.covering(macPath: path)?.path == "/Users/dev/work/web-server")
    }

    @Test(arguments: ["/Users/dev/work/web-server2", "/Users/dev/work/web", "/Users/dev/side-project", "/", "relative/web-server"])
    func freePaths(path: String) {
        #expect(list.covering(macPath: path) == nil)
    }

    @Test func symlinkIntoAMarkedFolderIsCaught() throws {
        let dir = FileManager.default.temporaryDirectory.appending(path: "kiwibridge-stay-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: dir) }
        let real = dir.appending(path: "real/project")
        try FileManager.default.createDirectory(at: real, withIntermediateDirectories: true)
        try FileManager.default.createSymbolicLink(at: dir.appending(path: "link"), withDestinationURL: dir.appending(path: "real"))
        // Marked by its real path, the agent's cwd comes through the link…
        let byReal = StayHereList(entries: [.init(path: real.path)])
        #expect(byReal.covering(macPath: dir.appending(path: "link/project/src").path) != nil)
        // …and marked through the link, the agent's cwd is the real path.
        let byLink = StayHereList(entries: [.init(path: dir.appending(path: "link/project").path)])
        #expect(byLink.covering(macPath: real.path) != nil)
    }

    @Test func refusalSaysWhoWhereAndWhy() {
        let text = list.refusal(handle: "b1", macFolder: "/Users/dev/work/web-server/api")
        #expect(text?.contains("O b1 trabalha em") == true)
        #expect(text?.contains("\"nunca sai daqui\"") == true)
        #expect(text?.contains("vão pro Windows") == true)
        #expect(list.refusal(handle: "b1", macFolder: "/Users/dev/side-project") == nil)
    }

    @Test func addKeepsOnlyTheWidest() {
        var l = StayHereList()
        let added = [
            l.add("/Users/dev/work/a/b"),
            l.add("/Users/dev/work/c"),
            l.add("/Users/dev/work/a/b/c"),   // already inside a mark
            l.add("/Users/dev/work/c/"),      // the same one
            l.add("/Users/dev/work"),         // a parent replaces both
        ]
        #expect(added == [true, true, false, false, true])
        #expect(l.entries.map(\.path) == ["/Users/dev/work"])
        l.remove("/Users/dev/work")
        #expect(l.entries.isEmpty)
    }

    @Test func displayPathUsesTilde() {
        let home = FileManager.default.homeDirectoryForCurrentUser.path
        #expect(StayHereList.displayPath("\(home)/work/x") == "~/work/x")
        #expect(StayHereList.displayPath(home) == "~")
        #expect(StayHereList.displayPath("/opt/x") == "/opt/x")
    }
}

@Suite struct StayHereStoreTests {
    func tempStore() -> StayHereStore {
        StayHereStore(url: FileManager.default.temporaryDirectory.appending(path: "kiwibridge-tests-\(UUID().uuidString)/stay-here.json"))
    }

    @Test func noFileMeansNothingMarked() throws {
        #expect(try tempStore().load().entries.isEmpty)
    }

    @Test func roundTrip() throws {
        let store = tempStore()
        var list = StayHereList()
        list.add("/Users/dev/work/web-server", at: Date(timeIntervalSince1970: 1_800_000_000))
        try store.save(list)
        #expect(try store.load() == list)
    }

    /// Fails closed: a broken file is an error, never an empty list that would let everything move.
    @Test func brokenFileIsAnError() throws {
        let store = tempStore()
        try FileManager.default.createDirectory(at: store.url.deletingLastPathComponent(), withIntermediateDirectories: true)
        try "{ not json".write(to: store.url, atomically: true, encoding: .utf8)
        #expect(throws: StayHereStore.LoadError.self) { try store.load() }
        do { _ = try store.load() } catch {
            #expect(error.description.contains("nenhum agente muda de computador"))
        }
    }
}
