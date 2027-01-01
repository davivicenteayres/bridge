import Foundation
import Synchronization
import Testing
@testable import BridgeCore

private let sessionID = "3f2a9c1e-0b4d-4f6a-9b8c-9d0e1f2a3b4c"

private func agent(
    session: String = sessionID, cwd: String = #"C:\Users\dev\code\work\web-server"#, args: String = "", tab: String? = "b1-web-server",
    pid: Int = 0
) -> Agent {
    Agent(pid: pid, block: "win-bg:3f2a9c1e", claudeSessionID: session, cwd: cwd, args: args, sessionName: tab)
}

private func tempURL(_ name: String) -> URL {
    FileManager.default.temporaryDirectory.appending(path: "kb-t1068-\(UUID().uuidString)-\(name)")
}

@Suite struct CrossingAgentBuilderTests {
    @Test func windowsFoldersGiveTheSameProjectAsLinux() {
        #expect(agent(cwd: #"C:\Users\dev\code\work\web-server"#).project == "work/web-server")
        #expect(agent(cwd: #"c:\users\Dev\Code\side-project"#).project == "side-project")
        #expect(agent(cwd: #"D:\src\web-server"#).project == "web-server")
        #expect(agent(cwd: #"C:\Users\dev"#).project == "dev")
        #expect(agent(cwd: "/home/dev/code/work/web-server").project == "work/web-server")
        #expect(agent(cwd: #"C:\Users\dev\code\x"#).isWindowsPath && !agent(cwd: "/home/dev/code/x").isWindowsPath)
    }

    @Test func anAgentPerBackgroundSessionOfTheWindows() throws {
        func session(_ kind: BackgroundSession.Kind = .background, id: String? = sessionID, state: BackgroundSession.State = .done, pid: Int? = nil)
            -> BackgroundSession
        {
            BackgroundSession(
                shortID: "3f2a9c1e", sessionID: id, name: "b1-web-server", cwd: #"C:\Users\dev\code\web-server"#, kind: kind, state: state,
                pid: pid, startedAt: Date())
        }
        let asleep = try #require(Agent(session: session(), on: .windows))
        #expect(asleep.pid == 0 && asleep.claudeSessionID == sessionID && asleep.block == "win-bg:3f2a9c1e")
        #expect(asleep.sessionName == "b1-web-server" && asleep.project == "web-server")
        #expect(Agent(session: session(pid: 4242), on: .windows)?.pid == 4242)
        #expect(Agent(session: session(.interactive), on: .windows) == nil)
        #expect(Agent(session: session(id: nil), on: .windows) == nil)
        #expect(Agent(session: session(state: .failed), on: .windows) == nil)
        #expect(Agent(session: session(state: .stopped), on: .windows) == nil)
    }

    @Test func anAgentPerBackgroundSessionOfTheMacWithItsTimeOnlyWhileAlive() throws {
        let started = Date(timeIntervalSinceNow: -125)
        let alive = BackgroundSession(
            shortID: "5af853de", sessionID: sessionID, name: "b2-side-project", cwd: "/Users/dev/code/side-project", kind: .background,
            state: .working, pid: 915, startedAt: started)
        let agent = try #require(Agent(session: alive, on: .mac))
        #expect(agent.block == "mac-bg:5af853de" && agent.pid == 915 && agent.project == "side-project")
        #expect((125...130).contains(agent.runningSeconds ?? 0))
        var asleep = alive
        asleep.pid = nil
        #expect(Agent(session: asleep, on: .mac)?.runningSeconds == nil)
    }

    @Test func presetFromTheShortcut() {
        #expect(CrossingAgentBuilder.preset(for: agent(), among: Preset.builtIns, opened: [:])?.id == "builder")
        #expect(CrossingAgentBuilder.preset(for: agent(tab: "rev-web-server"), among: Preset.builtIns, opened: [:])?.id == "reviewer")
        #expect(CrossingAgentBuilder.preset(for: agent(tab: "b-web-server"), among: Preset.builtIns, opened: [:])?.id == "builder")
        #expect(CrossingAgentBuilder.preset(for: agent(tab: "REV2-web-server"), among: Preset.builtIns, opened: [:])?.id == "reviewer")
        var mine = Preset.builtIns[1]
        mine.id = "mine"
        mine.shortcut = "zz"
        #expect(CrossingAgentBuilder.preset(for: agent(tab: "zz-web-server"), among: Preset.builtIns + [mine], opened: [:])?.id == "mine")
        #expect(CrossingAgentBuilder.preset(for: agent(tab: "web-server"), among: Preset.builtIns, opened: [:]) == nil)
        #expect(CrossingAgentBuilder.preset(for: agent(tab: nil), among: Preset.builtIns, opened: [:]) == nil)
    }

    @Test func theRecordedPresetWinsOverTheName() throws {
        let store = OpenedPresets(url: tempURL("opened.json"))
        #expect(store.load().isEmpty)
        let short = String(sessionID.prefix(8))
        #expect(store.remember(short, preset: "reviewer"))
        #expect(!store.remember("../x", preset: "reviewer"))
        #expect(CrossingAgentBuilder.preset(for: agent(), among: Preset.builtIns, opened: store.load())?.id == "reviewer")
        store.remember(short, preset: "gone")
        #expect(CrossingAgentBuilder.preset(for: agent(), among: Preset.builtIns, opened: store.load())?.id == "builder")
        for n in 0..<(OpenedPresets.kept + 3) {
            store.remember(String(format: "%08x", n), preset: "lead", at: Date(timeIntervalSinceNow: Double(n)))
        }
        #expect(store.load().count == OpenedPresets.kept)
        #expect(store.load()[short] == nil)
    }

    @Test func guessesBySameFolderName() {
        let mac = [Agent(pid: 1, block: "b", claudeSessionID: "", cwd: "/Users/dev/src/web-server", args: "")]
        #expect(ProjectFoldersStore.guess(project: "work/web-server", macAgents: mac) == "/Users/dev/src/web-server")
        #expect(ProjectFoldersStore.guess(project: "side-project", macAgents: mac) == nil)
    }

    @Test func aNewProjectNeverTakesThePlaceOfAnotherNorOfAListItCannotRead() throws {
        let store = ProjectFoldersStore(url: tempURL("folders.json"))
        let home = FileManager.default.temporaryDirectory.appending(path: "kb-home-\(UUID().uuidString)")
        let standard = DefaultFolderStore(url: tempURL("default.json"), home: home)
        let docs = home.appending(path: "code/docs").path
        try store.add(" docs ", macFolder: docs, standard: standard)
        #expect(store.load() == ["docs": docs])
        func refused(_ name: String, _ folder: String) -> String? {
            do { try store.add(name, macFolder: folder, standard: standard) } catch { return error.description }
            return nil
        }
        #expect(refused("Docs", home.appending(path: "other/docs").path) == ProjectFoldersStore.nameTaken)
        #expect(refused("home", home.path) == DefaultFolderStore.wholeHome)
        for name in ["", " ", "a\nb", String(repeating: "a", count: 121)] { #expect(refused(name, docs) == ProjectFoldersStore.nameBad) }
        #expect(store.load() == ["docs": docs])
        try Data("{".utf8).write(to: store.url)
        #expect(refused("site", docs) == ProjectFoldersStore.unread)
        #expect(throws: ProjectFolderRefusal(ProjectFoldersStore.unread)) { try store.set("docs", macFolder: home.path) }
        #expect(throws: ProjectFolderRefusal(ProjectFoldersStore.unread)) { try store.set("docs", macFolder: nil) }
        #expect(try String(contentsOf: store.url, encoding: .utf8) == "{")
    }

    let silent = CommandResult(exitCode: 255)

    func builder(_ answer: CommandResult, folders: [String: String]) throws -> (CrossingAgentBuilder, FakeRunner) {
        let store = ProjectFoldersStore(url: tempURL("folders.json"))
        for (k, v) in folders { try store.set(k, macFolder: v) }
        let fake = FakeRunner(["windows": answer])
        return (
            CrossingAgentBuilder(
                windows: WindowsBridge(runner: fake), folders: store, opened: OpenedPresets(url: tempURL("opened.json"))), fake
        )
    }

    @Test func buildsEverythingTheEngineNeeds() async throws {
        let (b, fake) = try builder(silent, folders: ["work/web-server": "/Users/dev/src/web-server"])
        let crossing = try await b.build(agent(), presets: Preset.builtIns, stayHere: StayHereList()).get()
        #expect(
            crossing
                == CrossingAgent(
                    handle: "b1-web-server", sessionID: sessionID, pid: 0, project: "work/web-server", macFolder: "/Users/dev/src/web-server",
                    tab: "b1-web-server", preset: Preset.builtIns[1], neverLeaves: false, windowsFolder: #"C:\Users\dev\code\work\web-server"#))
        #expect(crossing.problem == nil)
        #expect(fake.recorded.isEmpty)
    }

    @Test func aMarkedFolderNeverLeaves() async throws {
        let (b, _) = try builder(silent, folders: ["work/web-server": "/Users/dev/src/web-server"])
        var stay = StayHereList()
        stay.add("/Users/dev/src")
        #expect(try await b.build(agent(), presets: Preset.builtIns, stayHere: stay).get().neverLeaves)
    }

    @Test func whoLivesInTheDefaultFolderGoesToTheOneOnTheMacWithNothingSetUp() async throws {
        func b64(_ text: String) -> String { Data(text.utf8).base64EncodedString() }
        let answer = CommandResult(exitCode: 0, stdout: "folder=\(b64(#"C:\Users\dev\Bridge"#))\r\nhome=\(b64(#"C:\Users\dev"#))\r\n")
        var (b, _) = try builder(answer, folders: [:])
        b.standard = DefaultFolderStore(url: tempURL("default-folder.json"), home: URL(fileURLWithPath: "/Users/dev"))
        let crossing = try await b.build(
            agent(cwd: #"C:\Users\dev\Bridge"#), presets: Preset.builtIns, stayHere: StayHereList()
        ).get()
        #expect(crossing.filesStay && crossing.macFolder == "/Users/dev/Bridge" && crossing.problem == nil)
        #expect(crossing.windowsFolder == #"C:\Users\dev\Bridge"#)

        for elsewhere in [#"C:\Users\dev\Bridge\dentro"#, #"C:\Users\dev\code\web-server"#] {
            let result = await b.build(agent(cwd: elsewhere), presets: Preset.builtIns, stayHere: StayHereList())
            guard case .failure(let why) = result, case .noMacFolder = why.kind else { Issue.record("\(result)"); continue }
        }

        var stay = StayHereList()
        stay.add("/Users/dev/Bridge")
        #expect(
            try await b.build(agent(cwd: #"C:\Users\dev\Bridge"#), presets: Preset.builtIns, stayHere: stay).get().neverLeaves)

        try b.folders.set("Bridge", macFolder: "/Users/dev/src/Bridge")
        let mapped = try await b.build(agent(cwd: #"C:\Users\dev\Bridge"#), presets: Preset.builtIns, stayHere: StayHereList()).get()
        #expect(!mapped.filesStay && mapped.macFolder == "/Users/dev/src/Bridge", "a pasta escolhida em Ajustes vence")
    }

    @Test func saysWhyItCantMove() async throws {
        let (noFolder, fake) = try builder(silent, folders: [:])
        let missing = await noFolder.build(agent(), presets: [], stayHere: StayHereList())
        #expect(
            missing
                == .failure(
                    CrossingAgentProblem(
                        .noMacFolder(project: "work/web-server"), "o projeto work/web-server ainda não tem pasta no Mac (escolha em Ajustes)")))
        #expect(fake.recorded.count == 1, "só olha se é a pasta padrão")

        let (b, unnamedFake) = try builder(silent, folders: ["work/web-server": "/x/web-server"])
        #expect(
            await b.build(agent(tab: "foo"), presets: [], stayHere: StayHereList())
                == .failure(CrossingAgentBuilder.noPreset))
        #expect(unnamedFake.recorded.isEmpty)
        #expect(
            await b.build(agent(session: ""), presets: [], stayHere: StayHereList())
                == .failure(CrossingAgentProblem(.notMovable, "não sei qual é a conversa dele")))
    }

    @Test func foldersStoreSetsAndForgets() throws {
        let store = ProjectFoldersStore(url: tempURL("f.json"))
        defer { try? FileManager.default.removeItem(at: store.url) }
        try store.set("a", macFolder: "/x/a")
        try store.set("b/c", macFolder: "/x/c")
        try store.set("a", macFolder: nil)
        #expect(store.load() == ["b/c": "/x/c"])
    }

    @Test func resolverMovesWhoCanAndRefusesTheRest() async throws {
        let (b, _) = try builder(silent, folders: ["work/web-server": "/Users/dev/src/web-server"])
        let ok = LiveCrossingResolver(builder: b, presets: { Preset.builtIns }, stayHere: { StayHereList() })
        #expect(try await ok.resolve(agent()).get().handle == "b1-web-server")

        var marked = StayHereList()
        marked.add("/Users/dev/src/web-server")
        let list = marked
        let protected = LiveCrossingResolver(builder: b, presets: { Preset.builtIns }, stayHere: { list })
        #expect(
            await protected.resolve(agent())
                == .failure(CrossingRefusal("a pasta dele no Mac (/Users/dev/src/web-server) está marcada \"nunca sai daqui\"")))

        let unreadable = LiveCrossingResolver(
            builder: b, presets: { Preset.builtIns },
            stayHere: { () throws(StayHereStore.LoadError) in
                throw StayHereStore.LoadError(why: "corrompido")
            })
        #expect(
            await unreadable.resolve(agent())
                == .failure(CrossingRefusal("não consegui ler a lista de projetos que nunca saem daqui, então ninguém muda de computador")))
    }
}
