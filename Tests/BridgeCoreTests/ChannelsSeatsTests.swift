import Foundation
import Testing
@testable import BridgeCore

let seatsOutput = """
    {"version":1,"seats":[
     {"channel":"app","handle":"wren","folder":"/home/dev/code/app","harness":"claude","model":"claude-opus-5-5","pid":295,"session":"sess-a","running":true,"role":"builder","state":"working","task":{"id":"T7","title":"Ship the list"},"gate":null,"stale":false},
     {"channel":"app","handle":"owl","folder":"/home/dev/code/app","harness":"claude","model":null,"pid":297,"session":"sess-b","running":true,"role":"reviewer","state":"waiting","task":{"id":"T9","title":"Pick a name"},"gate":{"kind":"decision","ask":31,"by":"owner","text":"a decision from owner (#31)"},"stale":false},
     {"channel":"site","handle":"finch","folder":"/home/dev/code/side-project","harness":"claude","model":null,"pid":301,"session":"sess-c","running":true,"role":"bug-hunter","state":"idle","task":null,"gate":null,"stale":false},
     {"channel":"site","handle":"heron","folder":"/home/dev/code/side-project","harness":"codex","model":null,"pid":null,"session":null,"running":false,"role":null,"state":null,"task":null,"gate":null,"stale":false}
    ]}
    """

private func agent(pid: Int, session: String = "") -> Agent {
    Agent(pid: pid, block: "block:\(pid)", claudeSessionID: session, cwd: "/home/dev/code/app", args: "b1")
}

@Suite struct ChannelSeatsTests {
    @Test func readsWhatTheCommandPrints() throws {
        let seats = try #require(ChannelSeats.parse(CommandResult(exitCode: 0, stdout: seatsOutput)))

        #expect(seats.seats.map(\.handle) == ["wren", "owl", "finch", "heron"])
        #expect(!seats.seats[3].running)
        let wren = seats.seats[0]
        #expect(
            wren
                == ChannelSeat(
                    channel: "app", handle: "wren", folder: "/home/dev/code/app", pid: 295, session: "sess-a", running: true,
                    role: "builder", state: .working, task: .init(id: "T7", title: "Ship the list")))
        #expect(wren.agentRole == .builder)
        #expect(!wren.needsPerson)
        #expect(seats.seats[2].agentRole == .bugHunter)
        #expect(seats.seats[2].state == .idle)
    }

    @Test func waitingOnAPersonNeedsYou() throws {
        let seats = try #require(ChannelSeats.parse(CommandResult(exitCode: 0, stdout: seatsOutput)))
        let owl = seats.seats[1]
        #expect(owl.needsPerson)
        #expect(owl.gate == .init(kind: "decision", ask: 31, by: "owner", text: "a decision from owner (#31)"))
        #expect(owl.task?.id == "T9")
    }

    @Test func aSeatWithALinkOpensItsAskOrItsTask() throws {
        let tag = "0a1b2c3d4e5f60718293a4b5c6d7e8f9"
        let out =
            #"{"version":1,"seats":["#
            + #"{"channel":"app","handle":"wren","pid":1,"running":true,"state":"working","task":{"id":"T7","title":"Ship"},"gate":null,"link":"kiwi://open/\#(tag)?task=T7","stale":false},"#
            + #"{"channel":"app","handle":"owl","pid":2,"running":true,"state":"waiting","task":{"id":"T9","title":"Pick"},"gate":{"kind":"decision","ask":31,"by":"owner"},"link":"kiwi://open/\#(tag)?ask=31","stale":false},"#
            + #"{"channel":"app","handle":"finch","pid":3,"running":true,"state":"idle","task":null,"gate":null,"link":null,"stale":false}]}"#
        let seats = try #require(ChannelSeats.parse(CommandResult(exitCode: 0, stdout: out))).seats

        #expect(seats[0].opens?.target == .task("T7"))
        #expect(seats[0].opens?.url.absoluteString == "kiwi://open/\(tag)?task=T7")
        #expect(seats[0].opens?.says == "Abrir a tarefa T7 no Channels")
        #expect(seats[1].opens?.target == .ask(31))
        #expect(seats[1].opens?.says == "Abrir a pergunta #31 no Channels")
        #expect(seats[2].link == nil)
        #expect(seats[2].opens == nil)
        #expect(ChannelsLink("kiwi://open/\(tag)")?.target == .channel)
    }

    @Test func theHintOfASeatThatNeedsYouSaysWhatItsLinkOpens() throws {
        let tag = "0a1b2c3d4e5f60718293a4b5c6d7e8f9"
        let waits = ChannelSeat.Gate(kind: "decision", by: "owner")
        let onTask = ChannelSeat(channel: "app", handle: "owl", folder: "", state: .waiting, gate: waits, link: "kiwi://open/\(tag)?task=T7")
        let onChannel = ChannelSeat(channel: "app", handle: "owl", folder: "", state: .waiting, gate: waits, link: "kiwi://open/\(tag)")
        let onAsk = ChannelSeat(
            channel: "app", handle: "owl", folder: "", state: .waiting, gate: .init(kind: "decision", ask: 31, by: "owner"),
            link: "kiwi://open/\(tag)?ask=31")
        let noLink = ChannelSeat(channel: "app", handle: "owl", folder: "", state: .waiting, gate: .init(kind: "decision", ask: 31, by: "owner"))

        #expect(onTask.needsPerson)
        #expect(onTask.needsPersonHint == "Espera uma resposta sua no canal app. Clique pra abrir a tarefa T7 no Channels.")
        #expect(onTask.opens?.says == "Abrir a tarefa T7 no Channels")
        #expect(onChannel.needsPersonHint == "Espera uma resposta sua no canal app. Clique pra abrir o canal no Channels.")
        #expect(onAsk.needsPersonHint == "Espera uma resposta sua no canal app (pergunta #31). Clique pra abrir a pergunta #31 no Channels.")
        #expect(noLink.needsPersonHint == "Espera uma resposta sua no canal app (pergunta #31). Clique pra abrir o Channels.")
    }

    @Test func aKiwiWithoutTheLinkOpensNothing() throws {
        let seats = try #require(ChannelSeats.parse(CommandResult(exitCode: 0, stdout: seatsOutput))).seats

        #expect(seats.allSatisfy { $0.link == nil && $0.opens == nil })
    }

    @Test(arguments: [
        "https://example.com/open/0a1b2c3d4e5f60718293a4b5c6d7e8f9?ask=31",
        "kiwi://join/mc2-4u2dwIeijB9T9jh4JERA4Q-62qozsSxRQzg3q6a",
        "kiwi://open/mc2-4u2dwIeijB9T9jh4JERA4Q-62qozsSxRQzg3q6a?ask=31",
        "kiwi://open/0A1B2C3D4E5F60718293A4B5C6D7E8F9?ask=31",
        "kiwi://open/0a1b2c3d4e5f60718293a4b5c6d7e8f?ask=31",
        "kiwi://open/0a1b2c3d4e5f60718293a4b5c6d7e8f9?ask=0",
        "kiwi://open/0a1b2c3d4e5f60718293a4b5c6d7e8f9?ask=31&task=T7",
        "kiwi://open/0a1b2c3d4e5f60718293a4b5c6d7e8f9?task=7",
        "kiwi://open/0a1b2c3d4e5f60718293a4b5c6d7e8f9?ask=31#x",
        "kiwi://open/0a1b2c3d4e5f60718293a4b5c6d7e8f9/../x",
        "kiwi://open/0a1b2c3d4e5f60718293a4b5c6d7e8f9?ask=31 ; open /Applications",
        "file:///etc/hosts",
        "",
    ])
    func aLinkThatIsNotExactlyAnOpenLinkIsRefused(text: String) throws {
        #expect(ChannelsLink(text) == nil)
        let out =
            #"{"version":1,"seats":[{"channel":"app","handle":"wren","pid":1,"running":true,"state":"working","task":{"id":"T7","title":"Ship"},"gate":null,"stale":false,"link":"#
            + String(decoding: try JSONEncoder().encode(text), as: UTF8.self) + "}]}"
        let seat = try #require(ChannelSeats.parse(CommandResult(exitCode: 0, stdout: out))?.seats.first)
        #expect(seat.link == text)
        #expect(seat.opens == nil)
    }

    @Test func waitingOnSomethingElseDoesNot() throws {
        let out =
            #"{"version":1,"seats":[{"channel":"app","handle":"wren","folder":"/home/dev/code/app","pid":1,"session":"s","running":true,"role":"builder","state":"waiting","task":{"id":"T7","title":"Ship"},"gate":{"kind":"check","step":"gate ci","left":120,"text":"a run, step gate ci (2m left)"},"stale":false}]}"#
        let seat = try #require(ChannelSeats.parse(CommandResult(exitCode: 0, stdout: out))?.seats.first)
        #expect(seat.state == .waiting)
        #expect(!seat.needsPerson)
    }

    @Test func aStaleSeatOrAStateItDoesNotKnowHasNoState() throws {
        let out =
            #"{"version":1,"seats":[{"channel":"app","handle":"wren","folder":"/home/dev/code/app","pid":1,"session":"s","running":true,"role":null,"state":null,"task":null,"gate":null,"stale":true},{"channel":"app","handle":"owl","folder":"/home/dev/code/app","pid":2,"session":"t","running":true,"role":"scribe","state":"dreaming","task":null,"gate":null,"stale":false}]}"#
        let seats = try #require(ChannelSeats.parse(CommandResult(exitCode: 0, stdout: out)))
        #expect(seats.seats[0].stale)
        #expect(seats.seats[0].state == nil)
        #expect(seats.seats[1].state == nil)
        #expect(seats.seats[1].agentRole == nil)
    }

    @Test(arguments: [
        CommandResult(exitCode: 0, stdout: #"{"version":2,"seats":[]}"#),
        CommandResult(exitCode: 0, stdout: "usage: kiwi seat hold | bind"),
        CommandResult(exitCode: 0, stdout: ""),
        CommandResult(exitCode: 1, stdout: seatsOutput, stderr: "kiwi: unknown command"),
        CommandResult(exitCode: 127, stderr: "bash: kiwi: command not found"),
        CommandResult(exitCode: 0, stdout: seatsOutput, timedOut: true),
        CommandResult(exitCode: 255, stderr: "ssh: connect to host win port 2222: Connection refused"),
    ])
    func anythingElseIsNoChannels(result: CommandResult) {
        #expect(ChannelSeats.parse(result) == nil)
    }

    @Test func anAgentIsItsProcessOrElseItsSession() throws {
        let seats = try #require(ChannelSeats.parse(CommandResult(exitCode: 0, stdout: seatsOutput)))
        #expect(seats.seat(of: agent(pid: 297))?.handle == "owl")
        #expect(seats.seat(of: agent(pid: 9999, session: "sess-c"))?.handle == "finch")
        #expect(seats.seat(of: agent(pid: 295, session: "sess-c"))?.handle == "wren")
        #expect(seats.seat(of: agent(pid: 9999)) == nil)
        #expect(seats.seat(of: agent(pid: 9999, session: "other")) == nil)
    }
}

@Suite struct LiveSeatsTests {
    static let kite = "aaaa1111-1111-4222-8333-444455556666"
    static let nap = "bbbb2222-1111-4222-8333-444455556666"

    static let all = ChannelSeats.parse(
        CommandResult(
            exitCode: 0,
            stdout: #"{"version":1,"seats":["#
                + #"{"channel":"app","handle":"old","pid":4242,"session":"cccc3333-1111-4222-8333-444455556666","running":false},"#
                + #"{"channel":"app","handle":"wren","pid":295,"session":"sess-a","running":true},"#
                + #"{"channel":"app","handle":"kite","pid":4242,"session":"\#(kite)","running":false},"#
                + #"{"channel":"app","handle":"nap","pid":77,"session":"\#(nap)","running":false}]}"#))

    static func session(_ id: String, pid: Int?) -> BackgroundSession {
        BackgroundSession(
            shortID: String(id.prefix(8)), sessionID: id, name: "app", cwd: "/home/dev/code/app", kind: .background,
            state: pid == nil ? .done : .working, pid: pid, status: pid == nil ? nil : .idle, startedAt: Date())
    }

    static let sessions = [session(kite, pid: 4242), session(nap, pid: nil)]

    @Test func aSeatIsLiveWhenKiwiSaysSoOrWhenItsSessionIsAlive() throws {
        let live = try #require(Self.all).live(among: Self.sessions)
        #expect(live.seats.map(\.handle) == ["wren", "kite"])
    }

    @Test func theSameProcessIdIsNotEnoughForASeatKiwiCallsStopped() throws {
        let all = try #require(Self.all)
        #expect(all.seat(of: Self.sessions[0])?.handle == "kite")
        #expect(
            all.live(among: Self.sessions).seat(of: Agent(pid: 4242, block: "b", claudeSessionID: Self.kite, cwd: "/home/dev/code/app", args: ""))?.handle
                == "kite")
        #expect(all.seat(of: Agent(pid: 4242, block: "b", claudeSessionID: "", cwd: "/home/dev/code/app", args: "")) == nil)
        #expect(all.seat(of: Agent(pid: 295, block: "b", claudeSessionID: "", cwd: "/home/dev/code/app", args: ""))?.handle == "wren")
    }

    @Test func theWindowsListKeepsOnlyTheLiveSeats() throws {
        let read = WindowsSeatsRead.read(try #require(Self.all)).live(among: Self.sessions)
        #expect(read.seats?.seats.map(\.handle) == ["wren", "kite"])
        #expect(WindowsSeatsRead.unreadable("down").live(among: Self.sessions) == .unreadable("down"))
        #expect(WindowsSeatsRead.off.live(among: Self.sessions) == .off)
    }
}

@Suite struct ChannelsReadersTests {
    @Test func theMacAsksItsOwnKiwi() async {
        let runner = ScriptedRunner([
            .init(target: "/x/kiwi", prefix: "seat list --all --json", answers: [CommandResult(exitCode: 0, stdout: seatsOutput)])
        ])
        let seats = await LocalChannels(kiwiPath: "/x/kiwi", runner: runner).seats()
        #expect(seats?.seats.count == 4)
        #expect(runner.calls == ["/x/kiwi: seat list --all --json"])
    }

    @Test func withoutKiwiNothingRuns() async {
        let runner = ScriptedRunner([])
        #expect(await LocalChannels(kiwiPath: nil, runner: runner).seats() == nil)
        #expect(runner.calls.isEmpty)
    }
}

@Suite(.enabled(if: ProcessInfo.processInfo.environment["KIWIBRIDGE_KIWI"] != nil))
struct ChannelsLiveTests {
    @Test func aSeatOfAMacSessionHasThatSessionsPid() async throws {
        let kiwi = try #require(ProcessInfo.processInfo.environment["KIWIBRIDGE_KIWI"])
        let sessions = await BackgroundSessions(device: .mac).list().sessions
        let seats = try #require(await LocalChannels(kiwiPath: kiwi).seats()).live(among: sessions)
        let agents = sessions.compactMap { Agent(session: $0, on: .mac) }

        for agent in agents {
            if let seat = seats.seat(of: agent) {
                #expect(seat.pid == agent.pid)
            }
        }
    }
}
