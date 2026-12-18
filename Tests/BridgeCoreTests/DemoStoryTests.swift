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
        #expect(story.mac.map(\.name) == ["web-server-exp", "notas"])
    }

    @Test func theWindowsSessionsAreTheFourTheTauriShowsByDefault() {
        let sessions = story.sessions(on: .windows, now: now)
        #expect(sessions.map(\.name) == ["side-project-b1", "side-project-b2", "web-server-rev", "web-server-exp"])
        #expect(sessions.map(\.shown) == [.working, .needsYou, .asleep, .waiting])
        #expect(sessions[0].cwd == #"C:\Users\dev\code\side-project"#)
        #expect(sessions[0].startedAt == now.addingTimeInterval(-42 * 60))
        #expect(sessions[3].kind == .interactive)
    }

    @Test func theMacSessionsShowAsTheEloSendsThem() {
        let sessions = story.sessions(on: .mac, now: now)
        #expect(sessions.map(\.shown) == [.waiting, .working])
        #expect(sessions.map(\.kind) == [.background, .interactive])
        #expect(sessions[0].cwd == "/Users/dev/code/web-server")
    }

    @Test func theSeatsComeFromTheLiveSessionsWithOne() {
        let windows = story.seats(on: .windows)
        #expect(windows.map(\.handle) == ["b1", "b2"])
        #expect(windows[1].needsPerson)
        #expect(windows[1].gate?.ask == 31)
        #expect(windows[0].task == ChannelSeat.Task(id: "T7", title: "Lista de sessões"))
        let mac = story.seats(on: .mac)
        #expect(mac.map(\.handle) == ["exp"])
        #expect(mac[0].role == "explorer")
    }

    @Test func theAgentsAreTheLiveBackgroundSessions() {
        let agents = story.agents(on: .windows, now: now)
        #expect(agents.map(\.sessionName) == ["side-project-b1", "side-project-b2"])
        #expect(agents.map(\.pid) == [4101, 4102])
    }

    @Test func aMissingOrBrokenFileTellsNoStory() throws {
        #expect(DemoStory.load(nil) == DemoStory())
        let broken = FileManager.default.temporaryDirectory.appending(path: "demo-story-\(UUID().uuidString).json")
        try Data("{\"mac\": 1}".utf8).write(to: broken)
        defer { try? FileManager.default.removeItem(at: broken) }
        #expect(DemoStory.load(broken) == DemoStory())
    }
}
