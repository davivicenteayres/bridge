import Foundation
import Testing
@testable import BridgeCore

private let sessionID = "3f2a9c1e-0b4d-4f6a-9b8c-9d0e1f2a3b4c"

/// A kiwi config like the real one: channels with their keys, and bindings by folder.
private let kiwiConfig = """
    {
      "channels": {
        "team": {"code": "mc2-CODE_1", "roomId": "room0123", "as": "b1", "epoch": 3,
                 "keys": ["SECRET-KEY-A", "SECRET-KEY-B"], "signedKeys": ["SECRET-SIGNED"], "ownerPk": "PK"},
        "other": {"code": "mc2-OTHER", "roomId": "room9999", "keys": ["SECRET-KEY-C"]}
      },
      "bindings": {
        "/home/dev/code/web-server": [
          {"alias": "other", "as": "rev", "session": "aaaa", "pid": 4242},
          {"alias": "team", "as": "b1", "session": "\(sessionID)", "pid": 4242, "harness": "claude"}
        ],
        "/home/dev/code/side": {"alias": "team", "as": "exp", "session": "held", "pid": 7, "hold": "x"}
      }
    }
    """

private func agent(session: String = sessionID, cwd: String = "/home/dev/code/work/web-server", args: String = "b1", tab: String? = "b1") -> Agent {
    Agent(pid: 4242, block: "block:w1", claudeSessionID: session, cwd: cwd, args: args, rexWindow: tab)
}

private func tempURL(_ name: String) -> URL {
    FileManager.default.temporaryDirectory.appending(path: "kb-t1068-\(UUID().uuidString)-\(name)")
}

@Suite struct CrossingAgentBuilderTests {
    @Test func theScriptOnlyLetsCodeAndRoomOut() throws {
        // Runs the real script with bash and jq, on a home with a config full of keys.
        let home = tempURL("home")
        try FileManager.default.createDirectory(at: home.appending(path: ".kiwi"), withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: home) }
        try Data(kiwiConfig.utf8).write(to: home.appending(path: ".kiwi/config.json"))

        func run(_ script: String) throws -> String {
            let p = Process()
            p.executableURL = URL(fileURLWithPath: "/bin/bash")
            p.arguments = ["-c", script]
            p.environment = ["HOME": home.path, "PATH": "/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin"]
            let out = Pipe()
            p.standardOutput = out
            try p.run()
            p.waitUntilExit()
            return String(decoding: out.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self)
        }

        // The session wins over a stale binding whose pid the Linux reused (listed first here).
        let found = try run(CrossingAgentBuilder.seatScript(sessionID: sessionID, pid: 4242))
        #expect(!found.contains("SECRET"))
        #expect(try CrossingAgentBuilder.parseSeat(found) == WindowsChannelSeat(alias: "team", handle: "b1", code: "mc2-CODE_1", roomId: "room0123"))
        // By pid too, when the session isn't known there.
        let byPid = try run(CrossingAgentBuilder.seatScript(sessionID: "nope", pid: 4242))
        #expect(try CrossingAgentBuilder.parseSeat(byPid)?.handle == "rev")
        // A held seat (the agent is away) doesn't count.
        #expect(try CrossingAgentBuilder.parseSeat(try run(CrossingAgentBuilder.seatScript(sessionID: "held", pid: 1))) == nil)
        #expect(try CrossingAgentBuilder.parseSeat(try run(CrossingAgentBuilder.seatScript(sessionID: "zzz", pid: 1))) == nil)
    }

    @Test func saysWhenJqIsMissing() {
        #expect(throws: CrossingAgentProblem(.windows, "falta o jq no Linux do Windows (sudo apt install jq)")) {
            try CrossingAgentBuilder.parseSeat(#"{"found":false,"nojq":true}"#)
        }
    }

    @Test func parseRefusesWhatItDoesntKnow() {
        #expect(throws: CrossingAgentProblem.self) { try CrossingAgentBuilder.parseSeat("not json") }
        #expect(throws: CrossingAgentProblem.self) { try CrossingAgentBuilder.parseSeat(#"{"found":true,"alias":"team","handle":"b1"}"#) }
    }

    @Test func macAliasBySameRoom() {
        let mac = Data(#"{"channels":{"equipe":{"roomId":"room0123","code":"x"}}}"#.utf8)
        #expect(CrossingAgentBuilder.macAlias(roomId: "room0123", config: mac) == "equipe")
        #expect(CrossingAgentBuilder.macAlias(roomId: "room9999", config: mac) == nil)
        #expect(CrossingAgentBuilder.macAlias(roomId: "room0123", config: nil) == nil)
    }

    @Test func presetFromTheRole() {
        #expect(CrossingAgentBuilder.preset(for: agent(args: "b1"), among: Preset.builtIns)?.id == "builder")
        #expect(CrossingAgentBuilder.preset(for: agent(args: "", tab: "rev2"), among: Preset.builtIns)?.id == "reviewer")
        // The person's edited built-in wins over the ccd default.
        var edited = Preset.builtIns[1]
        edited.effort = .max
        #expect(CrossingAgentBuilder.preset(for: agent(), among: [edited])?.effort == .max)
        #expect(CrossingAgentBuilder.preset(for: agent(args: "", tab: "foo"), among: Preset.builtIns) == nil)
    }

    @Test func guessesBySameFolderName() {
        let mac = [Agent(pid: 1, block: "b", claudeSessionID: "", cwd: "/Users/dev/src/web-server", args: "")]
        #expect(ProjectFoldersStore.guess(project: "work/web-server", macAgents: mac) == "/Users/dev/src/web-server")
        #expect(ProjectFoldersStore.guess(project: "side-project", macAgents: mac) == nil)
    }

    // MARK: - build

    let seatAnswer = CommandResult(exitCode: 0, stdout: #"{"found":true,"alias":"team","handle":"b1","code":"mc2-CODE_1","roomId":"room0123"}"#)

    func builder(_ answer: CommandResult, folders: [String: String]) throws -> (CrossingAgentBuilder, FakeRunner) {
        let store = ProjectFoldersStore(url: tempURL("folders.json"))
        for (k, v) in folders { try store.set(k, macFolder: v) }
        let macConfig = tempURL("config.json")
        try Data(#"{"channels":{"equipe":{"roomId":"room0123"}}}"#.utf8).write(to: macConfig)
        let fake = FakeRunner(["win": answer])
        return (CrossingAgentBuilder(windows: WindowsBridge(runner: fake), folders: store, macKiwiConfig: macConfig), fake)
    }

    @Test func buildsEverythingTheEngineNeeds() async throws {
        let (b, fake) = try builder(seatAnswer, folders: ["work/web-server": "/Users/dev/src/web-server"])
        let crossing = try await b.build(agent(), presets: Preset.builtIns, stayHere: StayHereList()).get()
        #expect(
            crossing
                == CrossingAgent(
                    handle: "b1", channelCode: "mc2-CODE_1", roomId: "room0123", windowsAlias: "team", macAlias: "equipe",
                    sessionID: sessionID, pid: 4242, project: "work/web-server", macFolder: "/Users/dev/src/web-server",
                    tab: "b1", preset: Preset.builtIns[1], neverLeaves: false))
        #expect(fake.recorded.count == 1)
    }

    @Test func aMarkedFolderNeverLeaves() async throws {
        let (b, _) = try builder(seatAnswer, folders: ["work/web-server": "/Users/dev/src/web-server"])
        var stay = StayHereList()
        stay.add("/Users/dev/src")
        #expect(try await b.build(agent(), presets: Preset.builtIns, stayHere: stay).get().neverLeaves)
    }

    @Test func saysWhyItCantMove() async throws {
        let (noFolder, fake) = try builder(seatAnswer, folders: [:])
        let missing = await noFolder.build(agent(), presets: [], stayHere: StayHereList())
        #expect(
            missing
                == .failure(
                    CrossingAgentProblem(
                        .noMacFolder(project: "work/web-server"), "o projeto work/web-server ainda não tem pasta no Mac (escolha em Ajustes)")))
        #expect(fake.recorded.isEmpty)  // asks the Windows nothing before it can use the answer

        let (b, _) = try builder(CommandResult(exitCode: 0, stdout: #"{"found":false}"#), folders: ["work/web-server": "/x/web-server"])
        #expect(
            await b.build(agent(), presets: [], stayHere: StayHereList())
                == .failure(CrossingAgentProblem(.notMovable, "ele não está num canal do Channels")))
        #expect(
            await b.build(agent(session: ""), presets: [], stayHere: StayHereList())
                == .failure(CrossingAgentProblem(.notMovable, "não sei qual é a conversa dele")))

        let (inChannel, _) = try builder(seatAnswer, folders: ["work/web-server": "/x/web-server"])
        #expect(
            await inChannel.build(agent(args: "", tab: "foo"), presets: Preset.builtIns, stayHere: StayHereList())
                == .failure(
                    CrossingAgentProblem(.notMovable, "não sei com que preset ele foi ligado, então não daria pra reabrir no Windows se a travessia desfizer")))

        let (down, _) = try builder(
            CommandResult(exitCode: 255, stderr: "ssh: connect to host x port 22: Operation timed out"), folders: ["work/web-server": "/x/web-server"])
        guard case .failure(let p) = await down.build(agent(), presets: [], stayHere: StayHereList()) else { Issue.record("should fail"); return }
        #expect(p.kind == .windows)
        #expect(p.description.hasPrefix("não consegui ler o Channels do Windows"))
    }

    @Test func foldersStoreSetsAndForgets() throws {
        let store = ProjectFoldersStore(url: tempURL("f.json"))
        defer { try? FileManager.default.removeItem(at: store.url) }
        try store.set("a", macFolder: "/x/a")
        try store.set("b/c", macFolder: "/x/c")
        try store.set("a", macFolder: nil)
        #expect(store.load() == ["b/c": "/x/c"])
    }

    // MARK: - LiveCrossingResolver

    @Test func resolverMovesWhoCanAndRefusesTheRest() async throws {
        let (b, _) = try builder(seatAnswer, folders: ["work/web-server": "/Users/dev/src/web-server"])
        let ok = LiveCrossingResolver(builder: b, presets: { Preset.builtIns }, stayHere: { StayHereList() })
        #expect(try await ok.resolve(agent(), seat: nil).get().handle == "b1")

        var marked = StayHereList()
        marked.add("/Users/dev/src/web-server")
        let list = marked
        let protected = LiveCrossingResolver(builder: b, presets: { Preset.builtIns }, stayHere: { list })
        #expect(
            await protected.resolve(agent(), seat: nil)
                == .failure(CrossingRefusal("a pasta dele no Mac (/Users/dev/src/web-server) está marcada \"nunca sai daqui\"")))

        let unreadable = LiveCrossingResolver(
            builder: b, presets: { Preset.builtIns },
            stayHere: { () throws(StayHereStore.LoadError) in
                throw StayHereStore.LoadError(why: "corrompido")
            })
        #expect(
            await unreadable.resolve(agent(), seat: nil)
                == .failure(CrossingRefusal("não consegui ler a lista de projetos que nunca saem daqui, então ninguém muda de computador")))
    }
}
