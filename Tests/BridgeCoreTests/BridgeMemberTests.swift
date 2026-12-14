import Foundation
import Testing
@testable import BridgeCore

private let ok = CommandResult(exitCode: 0, stdout: "sent #12\n")

private func member(_ runner: CallRunner, kiwi: String? = "/Users/dev/.kiwi/bin/kiwi") -> BridgeMember {
    BridgeMember(kiwiPath: kiwi, runner: runner)
}

private func said(_ call: CallRunner.Call) -> String {
    String(decoding: call.stdin ?? Data(), as: UTF8.self)
}

@Suite struct BridgeMemberTests {
    @Test func oneMessagePerChannelGoesToItsAgentsAsTheBridge() async {
        let runner = CallRunner { _ in ok }
        let seats = [
            WarnedSeat(channel: "side-project", handle: "calm-otter"),
            WarnedSeat(channel: "web-server", handle: "bold-finch"),
            WarnedSeat(channel: "side-project", handle: "keen-wren"),
            WarnedSeat(channel: "side-project", handle: "calm-otter"),
        ]

        let problems = await member(runner).warn(seats, text: "  O Windows vai entrar em modo jogo em instantes.\n")

        #expect(problems.isEmpty)
        #expect(runner.recorded.map(\.executable) == ["/Users/dev/.kiwi/bin/kiwi", "/Users/dev/.kiwi/bin/kiwi"])
        #expect(
            runner.recorded.map(\.arguments) == [
                ["-c", "side-project", "--as", "bridge", "send", "--to", "calm-otter,keen-wren"],
                ["-c", "web-server", "--as", "bridge", "send", "--to", "bold-finch"],
            ])
        #expect(runner.recorded.map(said) == Array(repeating: "**Aviso automático da Kiwi Bridge.** O Windows vai entrar em modo jogo em instantes.", count: 2))
    }

    @Test func theTextGoesOnStdinSoNothingInItBecomesAnOption() async {
        let runner = CallRunner { _ in ok }
        let text = "--to all\n`$(id)` e 'aspas'"

        #expect(await member(runner).warn([WarnedSeat(channel: "side-project", handle: "calm-otter")], text: text).isEmpty)

        #expect(runner.recorded.count == 1)
        #expect(!runner.recorded[0].arguments.contains { $0.contains("aspas") || $0.contains("all") })
        #expect(said(runner.recorded[0]) == BridgeMember.signature + text)
    }

    @Test(arguments: [
        ("side project", "calm-otter"), ("side-project", "calm otter"), ("-c", "calm-otter"), ("side-project", "--as"),
        ("side-project", "a,b"), ("side-project", "@calm-otter"), ("side-project", "#general"), ("side-project", "T7"),
        ("side-project", "all;id"), ("", "calm-otter"), ("side-project", ""), (String(repeating: "a", count: 33), "calm-otter"),
    ])
    func aNameFromOutsideThatDoesNotFitIsNotSent(channel: String, handle: String) async {
        let runner = CallRunner { _ in ok }

        let problems = await member(runner).warn([WarnedSeat(channel: channel, handle: handle)], text: "aviso")

        #expect(problems.count == 1)
        #expect(runner.recorded.isEmpty)
    }

    @Test func aBadSeatDoesNotStopTheOthers() async {
        let runner = CallRunner { _ in ok }
        let seats = [WarnedSeat(channel: "side-project", handle: "a,b"), WarnedSeat(channel: "side-project", handle: "calm-otter")]

        let problems = await member(runner).warn(seats, text: "aviso")

        #expect(problems.count == 1)
        #expect(runner.recorded.map(\.arguments) == [["-c", "side-project", "--as", "bridge", "send", "--to", "calm-otter"]])
    }

    @Test func aChannelThatFailsBecomesAProblemAndTheNextStillGoes() async {
        let runner = CallRunner { call in
            call.arguments[1] == "side-project"
                ? CommandResult(exitCode: 1, stderr: "\nkiwi: no agent named bridge in side-project\nmore\n") : ok
        }
        let seats = [WarnedSeat(channel: "side-project", handle: "calm-otter"), WarnedSeat(channel: "web-server", handle: "bold-finch")]

        let problems = await member(runner).warn(seats, text: "aviso")

        #expect(problems == ["Não consegui avisar @calm-otter no canal side-project: kiwi: no agent named bridge in side-project"])
        #expect(runner.recorded.count == 2)
    }

    @Test func aTimeoutAndASilentErrorAreSaidInWords() {
        let late = CommandResult(exitCode: -1, timedOut: true)
        #expect(
            BridgeMember.problem(late, channel: "side-project", handles: ["calm-otter", "keen-wren"])
                == "Não consegui avisar @calm-otter, @keen-wren no canal side-project: o kiwi não respondeu a tempo.")
        #expect(
            BridgeMember.problem(CommandResult(exitCode: 3), channel: "side-project", handles: ["calm-otter"])
                == "Não consegui avisar @calm-otter no canal side-project: o kiwi saiu com erro 3.")
        #expect(BridgeMember.problem(ok, channel: "side-project", handles: ["calm-otter"]) == nil)
    }

    @Test func withoutKiwiOrWithoutTextNobodyIsWarned() async {
        let runner = CallRunner { _ in ok }
        let seats = [WarnedSeat(channel: "side-project", handle: "calm-otter")]

        #expect(await member(runner, kiwi: nil).warn(seats, text: "aviso") == ["Não achei o kiwi neste Mac, então nenhum agente foi avisado."])
        #expect(await member(runner).warn(seats, text: " \n ") == ["O aviso está vazio, então nenhum agente foi avisado."])
        #expect(await member(runner).warn(seats, text: String(repeating: "a", count: 2001)).count == 1)
        #expect(await member(runner).warn(seats, text: "a\u{1B}[2Jb").count == 1)
        #expect(runner.recorded.isEmpty)
    }

    @Test func noSeatsAndTheBridgeItselfSendNothing() async {
        let runner = CallRunner { _ in ok }

        #expect(await member(runner).warn([], text: "aviso").isEmpty)
        #expect(await member(runner).warn([WarnedSeat(channel: "side-project", handle: "bridge")], text: "aviso").isEmpty)
        #expect(runner.recorded.isEmpty)
    }
}
