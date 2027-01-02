import Foundation
import TestSupport
import Testing

@testable import BridgeCore

@Suite("Consultar arquivos fora: a versão do Claude Code") struct ReadOutsideGateTests {
    static let id = "7c5dcf5d-38d0-483b-94c0-0f58eb87dc79"

    static func options(reads: Bool, on device: SessionDevice) -> [String] {
        SessionLaunch.options(for: ReadOutsideTests.preset(reads: reads), mcpConfig: nil, models: .inCode, on: device)
    }

    static func sessions(_ version: CommandResult, on device: SessionDevice) -> (BackgroundSessions, CallRunner) {
        let runner = CallRunner { call in
            let words = Self.words(call, on: device)
            if words == ["--version"] { return version }
            if words.first == "agents" { return Sample.list() }
            return CommandResult(exitCode: 0, stdout: "backgrounded · 7c5dcf5d · b1\n")
        }
        return (BackgroundSessions(device: device, config: BackgroundSessionsConfig.lookingOnce, runner: runner), runner)
    }

    static func words(_ call: CallRunner.Call, on device: SessionDevice) -> [String] {
        guard device == .windows else {
            return call.arguments.dropFirst(6).map { word in
                guard word.hasPrefix("kb64:"), let data = Data(base64Encoded: String(word.dropFirst(5))) else { return word }
                return String(decoding: data, as: UTF8.self)
            }
        }
        return (try? windowsJob(call)).map { windowsArgv($0.cmdline) } ?? []
    }

    static func opened(_ runner: CallRunner, on device: SessionDevice) throws -> [String] {
        try #require(runner.recorded.map { words($0, on: device) }.first { $0.contains("--bg") })
    }

    static func folder(on device: SessionDevice) -> String { device == .mac ? "/Users/dev/code/a" : "C:\\Users\\dev\\code\\a" }

    static func start(_ bg: BackgroundSessions, reads: Bool, on device: SessionDevice) async throws -> StartedSession {
        try await bg.start(SessionStart(name: "b1", folder: folder(on: device), prompt: nil, options: options(reads: reads, on: device))).get()
    }

    @Test(arguments: [SessionDevice.mac, .windows], ["2.1.295 (Claude Code)", "2.1.358 (Claude Code)\n", "3.0.0"])
    func aClaudeCodeThatKnowsTheHookGetsIt(device: SessionDevice, says: String) async throws {
        let (bg, runner) = Self.sessions(CommandResult(exitCode: 0, stdout: says), on: device)
        #expect(try await Self.start(bg, reads: true, on: device).withoutReading == nil)
        #expect(try Self.opened(runner, on: device) == ["--bg", "--name", "b1"] + Self.options(reads: true, on: device))
    }

    @Test(
        arguments: [SessionDevice.mac, .windows],
        [
            (CommandResult(exitCode: 0, stdout: "2.1.294 (Claude Code)"), "é o 2.1.294"), (CommandResult(exitCode: 0, stdout: "1.9.999"), "é o 1.9.999"),
            (CommandResult(exitCode: 0, stdout: "Claude Code"), "Não deu pra saber a versão"),
            (CommandResult(exitCode: 1, stdout: "2.1.358"), "Não deu pra saber a versão"),
        ])
    func anOldOrUnknownOneOpensWithoutItAndSaysWhy(device: SessionDevice, answer: (CommandResult, String)) async throws {
        let (bg, runner) = Self.sessions(answer.0, on: device)
        let why = try #require(try await Self.start(bg, reads: true, on: device).withoutReading)
        #expect(why.contains(answer.1) && why.contains(device.label))
        #expect(try Self.opened(runner, on: device) == ["--bg", "--name", "b1"] + Self.options(reads: false, on: device))
    }

    @Test(arguments: [SessionDevice.mac, .windows], [("2.1.358", true), ("2.1.200", false)])
    func aResumedAgentPassesTheSameCheck(device: SessionDevice, version: (String, Bool)) async throws {
        let (bg, runner) = Self.sessions(CommandResult(exitCode: 0, stdout: version.0), on: device)
        let request = SessionResume(
            sessionID: Self.id, folder: Self.folder(on: device), message: "oi", options: Self.options(reads: true, on: device), name: "a")
        let started = try await bg.resume(request).get()
        #expect((started.withoutReading == nil) == version.1)
        #expect(ReadOutsideGate.asks(try Self.opened(runner, on: device), on: device) == version.1)
    }

    @Test func withTheOptionOffNobodyAsksTheVersion() async throws {
        let (bg, runner) = Self.sessions(CommandResult(exitCode: 0, stdout: "2.1.200"), on: .mac)
        #expect(try await Self.start(bg, reads: false, on: .mac).withoutReading == nil)
        #expect(!runner.recorded.contains { Self.words($0, on: .mac) == ["--version"] })
    }

    @Test func onlyAWholeVersionCounts() {
        #expect(ReadOutsideGate.version(in: "2.1.358 (Claude Code)") == [2, 1, 358])
        for odd in ["", "2.1", "2.1.3.4", "v2.1.358", "2.1.x", "2..358"] { #expect(ReadOutsideGate.version(in: odd) == nil) }
    }
}
