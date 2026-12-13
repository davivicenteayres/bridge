import Foundation
import Testing
@testable import BridgeCore

/// What `kiwi seat list --json` prints (the format of the T965 task), with generic names.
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

        #expect(seats.seats.map(\.handle) == ["wren", "owl", "finch"])  // the one that isn't running is left out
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

    /// Waiting on a check, a lease or another agent takes nobody's time.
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
        #expect(seats.seats[1].agentRole == nil)  // a role of the channel's own
    }

    /// Anything but the format it knows means "no Channels", never a problem on screen.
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
        #expect(seats.seat(of: agent(pid: 9999, session: "sess-c"))?.handle == "finch")  // the pid changed, the session didn't
        #expect(seats.seat(of: agent(pid: 295, session: "sess-c"))?.handle == "wren")  // the process wins
        #expect(seats.seat(of: agent(pid: 9999)) == nil)  // no session known: no guess
        #expect(seats.seat(of: agent(pid: 9999, session: "other")) == nil)
    }
}

@Suite struct ChannelsReadersTests {
    @Test func theMacAsksItsOwnKiwi() async {
        let runner = ScriptedRunner([.init(target: "/x/kiwi", prefix: "seat list --json", answers: [CommandResult(exitCode: 0, stdout: seatsOutput)])])
        let seats = await LocalChannels(kiwiPath: "/x/kiwi", runner: runner).seats()
        #expect(seats?.seats.count == 3)
        #expect(runner.calls == ["/x/kiwi: seat list --json"])
    }

    @Test func withoutKiwiNothingRuns() async {
        let runner = ScriptedRunner([])
        #expect(await LocalChannels(kiwiPath: nil, runner: runner).seats() == nil)
        #expect(runner.calls.isEmpty)
    }

    @Test func theWindowsSideAsksTheKiwiOfTheWSL() async {
        let runner = ScriptedRunner([.init(target: "win", prefix: "PATH=", answers: [CommandResult(exitCode: 0, stdout: seatsOutput)])])
        let seats = await WindowsBridge(runner: runner).channelSeats()
        #expect(seats?.seats.map(\.handle) == ["wren", "owl", "finch"])
        #expect(runner.calls.count == 1)
        #expect(runner.calls[0].hasSuffix("kiwi seat list --json"))
    }

    @Test func aWindowsThatDoesNotAnswerIsNoChannels() async {
        let runner = ScriptedRunner([.init(target: "win", prefix: "PATH=", answers: [CommandResult(exitCode: 255, stderr: "Connection refused")])])
        #expect(await WindowsBridge(runner: runner).channelSeats() == nil)
    }
}

/// Asks a real `kiwi` that has `seat list` (KIWIBRIDGE_KIWI=/path/to/kiwi), on a Mac with agents in a
/// channel: the seats must be the processes the Bridge lists.
@Suite(.enabled(if: ProcessInfo.processInfo.environment["KIWIBRIDGE_KIWI"] != nil))
struct ChannelsLiveTests {
    @Test func everySeatIsAnAgentTheBridgeLists() async throws {
        let kiwi = try #require(ProcessInfo.processInfo.environment["KIWIBRIDGE_KIWI"])
        let seats = try #require(await LocalChannels(kiwiPath: kiwi).seats())
        let agents = await LocalAgents().agents().agents

        #expect(!seats.seats.isEmpty)
        for seat in seats.seats {
            #expect(agents.contains { $0.pid == seat.pid }, "\(seat.handle) (pid \(seat.pid ?? 0)) isn't in the Bridge's list")
        }
        for agent in agents {
            if let seat = seats.seat(of: agent) {
                #expect(seat.pid == agent.pid)
            }
        }
    }
}
