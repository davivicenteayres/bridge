import Foundation
import Testing
@testable import BridgeCore

private func session(
    id: String? = "1a2b3c4d", name: String? = "b1-side-project", cwd: String = "/Users/dev/code/side-project",
    kind: BackgroundSession.Kind = .background, state: BackgroundSession.State? = .done, pid: Int? = 4242
) -> BackgroundSession {
    BackgroundSession(shortID: id, name: name, cwd: cwd, kind: kind, state: state, pid: pid, startedAt: Date(timeIntervalSince1970: 0))
}

@Suite struct SessionAttachTests {
    @Test(arguments: [
        (BackgroundSession.State.working, 4242 as Int?, BackgroundSession.Shown.working, "trabalhando"),
        (.done, 4242, .waiting, "esperando"),
        (.blocked, 4242, .needsYou, "precisa de você"),
        (.done, nil, .asleep, "dormindo"),
        (.blocked, nil, .leftWaiting, "precisa de você · não está rodando"),
        (.fresh, nil, .asleep, "dormindo"),
        (.working, nil, .asleep, "dormindo"),
        (.stopped, nil, .stopped, "parado"),
        (.failed, nil, .failed, "falhou"),
        (.other("novo"), 4242, .unknown, "sem estado"),
    ])
    func theListSaysWhatASessionIsDoing(state: BackgroundSession.State, pid: Int?, shown: BackgroundSession.Shown, title: String) {
        let one = session(state: state, pid: pid)
        #expect(one.shown == shown)
        #expect(one.shown.title == title)
    }

    @Test func aSessionShowsItsNameAndTheLastFolderOfItsPath() {
        #expect(session().label == "b1-side-project")
        #expect(session(name: nil).label == "1a2b3c4d")
        #expect(session(name: "").label == "1a2b3c4d")
        #expect(session(id: nil, name: nil).label == "agente")
        #expect(session().folderName == "side-project")
        #expect(session(cwd: #"C:\Users\dev\code\web-server"#).folderName == "web-server")
        #expect(session(cwd: "/").folderName == "/")
    }

    @Test func onlyABackgroundSessionWithAnEightHexIdCanBeOpened() {
        #expect(session().attachID == "1a2b3c4d")
        #expect(session(kind: .interactive).attachID == nil)
        #expect(session(id: nil).attachID == nil)
        #expect(SessionAttach.command(id: "1a2b3c4d") == "claude attach 1a2b3c4d")
    }

    @Test(arguments: [
        "", "1a2b3c4", "1a2b3c4d5", "1A2B3C4D", "1a2b3c4g", "1a2b 3c4", "1a2b3c4d; open /Applications", "$(id)", "../../etc",
        "1a2b3c4d\nrm -rf ~",
    ])
    func anIdThatIsNotEightHexNeverReachesAShellLine(id: String) {
        #expect(!SessionAttach.isShortID(id))
        #expect(SessionAttach.command(id: id) == nil)
        #expect(SessionAttach.macScript(claudePath: "/usr/local/bin/claude", id: id) == nil)
        #expect(session(id: id).attachID == nil)
        let folder = FileManager.default.temporaryDirectory.appending(path: "kb-attach-\(UUID().uuidString)")
        #expect(SessionAttach.write(claudePath: "/usr/local/bin/claude", id: id, in: folder) == .failure(.notASession))
        #expect(!FileManager.default.fileExists(atPath: folder.path))
    }

    @Test func theScriptAttachesWithTheClaudeOfThisMacQuoted() {
        #expect(
            SessionAttach.macScript(claudePath: "/Users/dev/.local/bin/claude", id: "1a2b3c4d")
                == "#!/bin/zsh\nexec '/Users/dev/.local/bin/claude' attach 1a2b3c4d\n")
        #expect(
            SessionAttach.macScript(claudePath: "/Users/dev/it's here/claude", id: "1a2b3c4d")
                == "#!/bin/zsh\nexec '/Users/dev/it'\\''s here/claude' attach 1a2b3c4d\n")
    }

    @Test func theFileIsWrittenForTheOwnerOnlyAndOldOnesGo() throws {
        let folder = FileManager.default.temporaryDirectory.appending(path: "kb-attach-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: folder) }
        let now = Date()
        let old = try SessionAttach.write(claudePath: "/usr/local/bin/claude", id: "0000aaaa", in: folder, now: now).get()
        try FileManager.default.setAttributes([.modificationDate: now.addingTimeInterval(-2 * 24 * 60 * 60)], ofItemAtPath: old.path)

        let file = try SessionAttach.write(claudePath: "/usr/local/bin/claude", id: "1a2b3c4d", in: folder, now: now).get()

        #expect(file.lastPathComponent == "1a2b3c4d.command")
        #expect(try String(contentsOf: file, encoding: .utf8) == "#!/bin/zsh\nexec '/usr/local/bin/claude' attach 1a2b3c4d\n")
        let mode = try #require(try FileManager.default.attributesOfItem(atPath: file.path)[.posixPermissions] as? NSNumber)
        #expect(mode.intValue == 0o700)
        let folderMode = try #require(try FileManager.default.attributesOfItem(atPath: folder.path)[.posixPermissions] as? NSNumber)
        #expect(folderMode.intValue == 0o700)
        #expect(!FileManager.default.fileExists(atPath: old.path))
    }
}
