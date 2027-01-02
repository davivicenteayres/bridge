import Foundation
import Testing

@testable import BridgeCore

@Suite struct DemoStoryTests {
    static let file = URL(filePath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        .appending(path: "Resources/\(DemoStory.fileName).json")

    let story = DemoStory.load(Self.file)
    let now = Date(timeIntervalSince1970: 1_800_000_000)

    @Test func theSwiftReadsTheSameStoryAsTheTauri() {
        #expect(story.windows.map(\.name) == ["side-project-b1", "side-project-b2", "web-server-rev", "web-server-exp", "docs-b3"])
        #expect(story.mac.map(\.name) == ["web-server-exp", "notes", "docs-b1", "docs-b2"])
        #expect(story.told(on: .mac).map(\.name) == ["web-server-exp", "notes"])
    }

    @Test func theMacSettingsAreTheOnesTheTauriShowsForTheMac() {
        #expect(story.liveCrossing)
        #expect(story.stayHere(at: now).entries.map(\.path) == ["/Users/dev/code/personal-notes"])
        #expect(story.stayHere(at: now).entries.map(\.addedAt) == [now])
        #expect(story.projectFolders == ["side-project": "/Users/dev/code/side-project", "work/web-server": "/Users/dev/code/web-server"])
        let sent = EloOut.Settings(
            MacSettings(
                liveCrossing: story.liveCrossing, stayHere: story.stayHere(at: now).entries.map(\.path), projectFolders: story.projectFolders))
        #expect(sent.liveCrossing)
        #expect(sent.stayHere == story.macSettings?.stayHere)
        #expect(sent.projectFolders.map { [$0.project, $0.folder] } == [["side-project", "side-project"], ["work/web-server", "web-server"]])
    }

    @Test func anAgentKeepsTheStateOfItsSession() {
        let sessions = story.sessions(on: .mac, now: now)
        let notes = sessions.first { $0.name == "notes" }.flatMap { Agent(terminalSession: $0) }
        #expect(notes?.isInTerminal == true)
        #expect(notes?.shown == .working)
        #expect(story.agents(on: .windows, now: now).map(\.shown) == [.working, .needsYou])
    }

    @Test func aStoryWithoutMacSettingsShowsNothingMarked() {
        let empty = DemoStory()
        #expect(!empty.liveCrossing)
        #expect(empty.stayHere(at: now).entries.isEmpty)
        #expect(empty.projectFolders.isEmpty)
    }

    @Test func theWindowsSessionsAreTheFourTheTauriShowsByDefault() {
        let sessions = story.sessions(on: .windows, now: now)
        #expect(sessions.map(\.name) == ["side-project-b1", "side-project-b2", "web-server-rev", "web-server-exp"])
        #expect(sessions.map(\.shown) == [.working, .needsYou, .asleep, .waiting])
        #expect(sessions[0].cwd == #"C:\Users\dev\code\side-project"#)
        #expect(sessions[0].startedAt == now.addingTimeInterval(-42 * 60))
        #expect(sessions[3].kind == .interactive)
    }

    @Test func onlyTheFailedFlagTurnsTheSleepingSessionIntoAFailedOne() {
        #expect(story.told(by: ["KiwiBridge", "--demo"]) == story)
        let failed = story.told(by: ["KiwiBridge", "--demo", "--demo-failed"])
        #expect(failed.sessions(on: .windows, now: now).map(\.shown) == [.working, .needsYou, .failed, .waiting])
        #expect(failed.mac == story.mac)
    }

    @Test func theReadyFlagShowsAnAgentWaitingForItsFirstMessage() {
        let ready = story.told(by: ["KiwiBridge", "--demo", "--demo-ready"])
        #expect(ready.sessions(on: .windows, now: now).map(\.shown) == [.working, .ready, .asleep, .waiting])
        #expect(ready.mac == story.mac)
    }

    @Test func theLeftFlagTakesTheProcessOfWhoWaitsForThePerson() {
        let left = story.told(by: ["KiwiBridge", "--demo", "--demo-left"])
        #expect(left.sessions(on: .windows, now: now).map(\.shown) == [.working, .leftWaiting, .asleep, .waiting])
        #expect(left.mac == story.mac)
    }

    @Test func theNamesFlagGivesTheWindowsAgentsNamesThatOnlyDifferAtTheEnd() {
        let alike = story.told(by: ["KiwiBridge", "--demo", "--demo-names"])
        #expect(alike.agents(on: .windows, now: now).map(\.name) == ["1", "2", "5"].map { "loja-de-bicicletas-painel-novo-b" + $0 })
        #expect(alike.mac == story.mac)
    }

    @Test func theSharedFolderFlagPutsTheTerminalInTheFolderOfWhoMoves() {
        let shared = story.told(by: ["KiwiBridge", "--demo", "--demo-shared-folder"])
        #expect(shared.told(on: .windows).map(\.project) == ["side-project", "side-project", "web-server", "side-project"])
        #expect(shared.told(on: .mac).map(\.project) == ["web-server", "web-server"])
    }

    @Test func theMacSessionsShowAsTheEloSendsThem() {
        let sessions = story.sessions(on: .mac, now: now)
        #expect(sessions.map(\.shown) == [.waiting, .working])
        #expect(sessions.map(\.kind) == [.background, .interactive])
        #expect(sessions[0].cwd == "/Users/dev/code/web-server")
    }

    @Test func theAgentsAreTheLiveBackgroundSessions() {
        let agents = story.agents(on: .windows, now: now)
        #expect(agents.map(\.sessionName) == ["side-project-b1", "side-project-b2"])
        #expect(agents.map(\.pid) == [4101, 4102])
        #expect(agents.map(\.role) == [.builder, .builder])
        #expect(agents.map(\.needsPerson) == [false, true])
        #expect(story.agents(on: .mac, now: now).map(\.role) == [.explorer])
    }

    @Test func theFreeingsAreTheOnesTheTauriKeeps() {
        let freeings = story.freeings(now: now)
        #expect(freeings.map(\.id) == ["parked-demo-1", "parked-demo-2", "parked-demo-3", "parked-demo-4"])
        #expect(freeings.map(\.isOpen) == [true, false, false, false])
        #expect(freeings[2].endedWithoutRestore)
        #expect(freeings[1].agents.map(\.state) == [.returned, .returned, .notSeen])
        #expect(freeings[1].agents.map(\.agent.sessionName) == ["side-project-b1", "web-server-rev", "docs-exp"])
        #expect(freeings[1].endedAt == now.addingTimeInterval(-1440 * 60))
    }

    @Test func aMissingOrBrokenFileTellsNoStory() throws {
        #expect(DemoStory.load(nil) == DemoStory())
        let broken = FileManager.default.temporaryDirectory.appending(path: "demo-story-\(UUID().uuidString).json")
        try Data("{\"mac\": 1}".utf8).write(to: broken)
        defer { try? FileManager.default.removeItem(at: broken) }
        #expect(DemoStory.load(broken) == DemoStory())
    }
}
