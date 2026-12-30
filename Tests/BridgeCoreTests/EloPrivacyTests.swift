import Foundation
import Testing
@testable import BridgeCore

struct PathyMac: EloMac {
    static let folder = "/Users/dev/work/hidden-project"
    static let sessionID = "5af853de-38d0-483b-94c0-0f58eb87dc79"

    var bridgeVersion = "0.1.0"
    var parkWait: Duration = .seconds(180)

    func host() async -> MacHostState {
        MacHostState(
            onPower: true, lidOpen: true, externalDisplay: false, memory: Memory(usedBytes: 6_000, totalBytes: 16_000), availableBytes: 10_000)
    }

    func sessions() async -> BackgroundSessionList {
        BackgroundSessionList(
            device: .mac,
            sessions: [
                BackgroundSession(
                    shortID: "5af853de", sessionID: Self.sessionID, name: "hidden-project-b1", cwd: Self.folder,
                    kind: .background, state: .working, pid: 4242, status: .busy, startedAt: Date(timeIntervalSince1970: 1_797_268_338))
            ],
            problem: "claude agents falhou em \(Self.folder)/.claude")
    }

    func seats() async -> ChannelSeats? {
        ChannelSeats(seats: [
            ChannelSeat(
                channel: "hidden-project", handle: "warm-koala", folder: Self.folder, pid: 4242, session: Self.sessionID, role: "builder",
                state: .waiting, task: .init(id: "T7", title: "Exportar em PDF"))
        ])
    }

    func settings() async -> MacSettings {
        MacSettings(liveCrossing: true, stayHere: [Self.folder + "/secret"], projectFolders: ["hidden-project": Self.folder])
    }

    func history() async -> GameHistory {
        let agent = Agent(pid: 4242, block: "b1", claudeSessionID: Self.sessionID, cwd: Self.folder, args: "claude")
        return GameHistory(
            sessions: [
                GameModeSession(
                    id: "g1", startedAt: Date(timeIntervalSince1970: 1_797_268_000), endedAt: nil, agents: [GameModeAgent(agent: agent, state: .pending)])
            ],
            problems: ["Não consegui ler \(Self.folder)/history.json"])
    }

    func stuck() async -> [CrossingRecord] {
        let agent = CrossingAgent(
            handle: "b2",
            seat: CrossingSeat(channelCode: "mc2-demo", roomId: "demo0room", windowsAlias: "hidden-project", macAlias: "hidden-project"),
            sessionID: Self.sessionID, pid: 4242, project: "hidden-project", macFolder: Self.folder, tab: "b2")
        var record = CrossingRecord(agent: agent, startedAt: Date(timeIntervalSince1970: 1_797_268_000))
        record.done = [.preflight, .holdSeat, .stopAgent, .commitWork, .bringCode, .moveConversation]
        record.undone = [.moveConversation]
        record.files = [CrossingFile(kind: .conversation, windowsPath: #"C:\Users\dev\.claude\c.jsonl"#, macPath: Self.folder + "/.claude/c.jsonl")]
        record.warnings = ["O código ficou em \(Self.folder)/wip"]
        return [record]
    }
}

@Suite struct EloPrivacyTests {
    static let folder = PathyMac.folder

    static func clean(_ text: String) -> Bool { !text.contains("/Users/") }

    @Test func theReadsSendFolderNamesAndFixedProblemsNeverAPathOfTheMac() async {
        let talk = EloConversation(mac: PathyMac())
        _ = await talk.receive(EloConversationTests.hello)
        var lines: [String] = []
        for action in ["mac.status", "mac.sessions", "mac.seats", "mac.history", "mac.settings", "mac.stuck"] {
            lines += await talk.receive(EloProtocolTests.request(action, "{}")).lines
        }
        #expect(lines.count == 6)
        for line in lines { #expect(Self.clean(line), "\(line)") }
        #expect(lines[1].contains(#""folder":"hidden-project""#), "\(lines[1])")
        #expect(lines[1].contains(#""problem":"\#(Elo.sessionsUnread)""#), "\(lines[1])")
        #expect(lines[3].contains(#""problems":["\#(Elo.historyUnread)"]"#), "\(lines[3])")
        #expect(lines[3].contains(#""project":"hidden-project""#), "\(lines[3])")
        #expect(lines[4].contains(#""folder":"hidden-project""#) && lines[4].contains(#""secret""#), "\(lines[4])")
        #expect(lines[5].contains(#""lastStep":"Trazendo a conversa""#) && !lines[5].contains("hidden-project"), "\(lines[5])")
    }

    @Test func theFolderNameIsTheLastPieceOfAnyPath() {
        #expect(Elo.folderName("/Users/dev/work/hidden-project") == "hidden-project")
        #expect(Elo.folderName("/Users/dev/work/hidden-project/") == "hidden-project")
        #expect(Elo.folderName(#"C:\Users\dev\code\side-project"#) == "side-project")
        #expect(Elo.folderName("side-project") == "side-project")
        #expect(Elo.folderName("/") == "")
    }

    static func facts(problem: String? = nil) -> EloSessionFacts {
        let session = BackgroundSession(
            shortID: "5af853de", sessionID: PathyMac.sessionID, name: "hidden-project-b1", cwd: folder,
            kind: .background, state: .working, pid: 4242, status: .busy, startedAt: Date(timeIntervalSince1970: 1_797_268_338))
        return EloSessionFacts(
            presets: [], projects: [:],
            sessions: BackgroundSessionList(device: .mac, sessions: problem == nil ? [session] : [], problem: problem))
    }

    @Test func stoppingSaysTheFolderNameAndNeverWhyTheEndWentWrong() throws {
        let (session, checked) = try EloSessionRules.stop(session: PathyMac.sessionID, facts: Self.facts()).get()
        #expect(checked.summary == ["Parar o agente hidden-project-b1 no Mac", "Pasta: hidden-project"])
        let outcomes: [SessionEnd.Outcome] = [
            .init(.removed, freedSeat: "warm-koala"),
            .init(.stoppedButListed("o claude rm falhou em \(Self.folder)")),
            .init(.failed(.failed("fatal: \(Self.folder)/.git is locked")), seatProblem: "rode /Users/dev/.kiwi/bin/kiwi seat release"),
            .init(.failed(.folderMissing(Self.folder))),
        ]
        let notes = outcomes.map { EloSessionRules.stopNote($0, session: session) }
        for note in notes { #expect(Self.clean(note), "\(note)") }
        #expect(notes[0] == "O agente hidden-project-b1 saiu da lista do Mac. O assento de @warm-koala ficou livre.")
        #expect(notes[1] == "O agente hidden-project-b1 parou, mas continua na lista do Mac.")
        #expect(notes[2] == "Não parei o agente hidden-project-b1 no Mac. O assento do Channels ficou segurado: veja na Bridge do Mac.")
    }

    @Test func sessionErrorsAreFixedPhrases() {
        var failures = [
            EloSessionRules.failure(.listUnread("ps falhou em \(Self.folder)")),
            EloSessionRules.failure(.failed("fatal: \(Self.folder) is not a git repository"), project: "hidden-project"),
            EloSessionRules.failure(.folderMissing(Self.folder), project: "hidden-project"),
            EloSessionRules.failure(.invalid("argumento ruim: \(Self.folder)"), project: "hidden-project"),
        ]
        if case .failure(let failure) = EloSessionRules.stop(session: PathyMac.sessionID, facts: Self.facts(problem: "ps falhou em \(Self.folder)")) {
            failures.append(failure)
        }
        #expect(failures.count == 5)
        for failure in failures { #expect(Self.clean(failure.message), "\(failure.message)") }
    }

    @Test func aStayHereRefusalOnTheEloDoesNotNameTheFolder() {
        var list = StayHereList()
        list.add(Self.folder)
        let refusal = list.eloRefusal(handle: "b1", macFolder: Self.folder + "/src")
        #expect(refusal == #"O b1 trabalha numa pasta marcada como "nunca sai daqui" no Mac: nem os arquivos nem a conversa dele vão pro Windows."#)
        #expect(list.eloRefusal(handle: "b1", macFolder: "/Users/dev/work/other") == nil)
        #expect(list.refusal(handle: "b1", macFolder: Self.folder)?.contains("hidden-project") == true)
    }

    @Test func parkAndResumeProblemsAreFixedPhrases() {
        var park = EloParkProgress(of: 1)
        let agent = Agent(pid: 4101, block: "b1", claudeSessionID: PathyMac.sessionID, cwd: Self.folder, args: "claude", sessionName: "hidden-project-b1")
        _ = park.apply(.found([agent]))
        _ = park.apply(.done(agent, .leftRunning("git stash falhou em \(Self.folder)")))
        #expect(park.moved.problems == ["hidden-project-b1 continua rodando no Mac."])
        let parked = [ParkedSession(sessionID: PathyMac.sessionID, shortID: "5af853de", name: "b1", cwd: Self.folder)]
        let resumed = EloMoved.resumed(parked, failures: [PathyMac.sessionID: "claude --resume falhou em \(Self.folder)", "": "\(Self.folder)/journal.json"])
        #expect(resumed.problems == ["b1 não voltou.", "Não consegui religar tudo no Mac."])
    }

    @Test func aCrossingSaysOnlyThatTheMacKeptWarnings() {
        #expect(EloMoved.crossed("b1", warnings: []) == EloMoved(done: ["b1"]))
        #expect(
            EloMoved.crossed("b1", warnings: ["A conversa ficou também no Mac: apague \(Self.folder)/x.jsonl."])
                == EloMoved(done: ["b1"], problems: [Elo.warningsOnMac]))
        let stopped = [
            EloMoves.crossingStopped(.refused("O b1 trabalha em \(Self.folder)", twin: false)),
            EloMoves.crossingStopped(.failed(.commitWork, "fatal: \(Self.folder)/.git/index.lock exists")),
            EloMoves.crossingStopped(.failedBack(.preflight, "ssh: \(Self.folder)")),
            EloMoves.crossingStopped(.cancelled),
        ]
        for failure in stopped { #expect(Self.clean(failure.message), "\(failure.message)") }
        #expect(stopped[0] == EloMoves.crossingRefused)
        #expect(stopped[1].message == "\(CrossingStep.commitWork.title): não deu certo no Mac. \(Elo.warningsOnMac)")
    }
}
