import Foundation
import Synchronization
import Testing
@testable import BridgeCore

private let notTrusted = CommandResult(
    exitCode: 1, stderr: "Workspace not trusted. Run `claude` in /Users/dev/code/side-project once and accept the trust prompt, then retry.")

private let homeNotTrusted = CommandResult(
    exitCode: 1, stderr: "Workspace not trusted. The home directory is trusted one session at a time.")

private let request = SessionStart(name: "side-project-b1", folder: "/Users/dev/code/side-project", prompt: "Entre no canal: convite de exemplo")

private func sessions(_ device: SessionDevice, trusting: Bool, runner: CallRunner) -> BackgroundSessions {
    var config = BackgroundSessionsConfig()
    config.macClaudePath = "/Users/dev/.local/bin/claude"
    config.trustFolders = trusting
    return BackgroundSessions(device: device, config: config, runner: runner)
}

private func isTrust(_ call: CallRunner.Call) -> Bool {
    call.executable == FolderTrust.shellPath && call.arguments.count > 2 && call.arguments[2] == FolderTrust.script
}

private func steps(_ runner: CallRunner) -> [String] {
    runner.recorded.map { isTrust($0) ? "trust" : $0.executable }
}

private func script(in call: CallRunner.Call) throws -> String {
    let line = try #require(call.arguments.last)
    let encoded = try #require(line.split(separator: " ").last)
    let data = try #require(Data(base64Encoded: String(encoded)))
    return try #require(String(data: data, encoding: .utf16LittleEndian))
}

private let fakePrompt = #"""
    #!/bin/zsh -f
    zmodload zsh/datetime
    marker=$1
    mode=$2
    stty raw -echo
    sel=no
    open=0
    stops=0
    moved=0
    bounced=0
    draw() {
      if [[ $sel == no ]]; then
        printf '\033[H\033[2J\033[2G\xe2\x9d\xaf\033[4GNo,\033[8Gexit\r\n\033[4GYes,\033[9GI trust this folder\r\n'
      else
        printf '\033[H\033[2J\033[4GNo, exit\r\n\033[2G\xe2\x9d\xaf\033[4GYes, I trust this folder\r\n'
      fi
    }
    draw
    while true; do
      key=''
      read -r -k 1 -t 0.1 key
      now=$EPOCHREALTIME
      if (( !open )) && [[ $sel == yes ]] && (( now - moved > 0.3 )); then
        if [[ $mode == never ]] || (( !bounced )); then
          bounced=1
          sel=no
          draw
        fi
      fi
      case $key in
        $'\033')
          read -r -k 2 rest
          if (( !open )) && [[ $rest == '[B' ]]; then
            if [[ $sel == no ]]; then sel=yes; else sel=no; fi
            moved=$now
            draw
          fi ;;
        $'\r'|$'\n')
          (( open )) && continue
          [[ $sel == yes ]] || exit 1
          print -n yes > $marker
          open=1
          printf '\033[H\033[2J\xe2\x9d\xaf Try "refactor"\r\n' ;;
        $'\003')
          (( ++stops >= 2 )) && exit 0 ;;
      esac
    done

    """#

private func runScript(prompt mode: String) async throws -> (outcome: FolderTrust.Outcome, marked: Bool) {
    let folder = FileManager.default.temporaryDirectory.appending(path: "kb-trust-\(UUID().uuidString)")
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: folder) }
    let prompt = folder.appending(path: "prompt.zsh")
    let marker = folder.appending(path: "accepted")
    try Data(fakePrompt.utf8).write(to: prompt)
    let result = await ProcessRunner().run(
        FolderTrust.shellPath, FolderTrust.arguments(settle: "0.6", command: ["/bin/zsh", "-f", prompt.path, marker.path, mode]),
        timeout: .seconds(60))
    return (FolderTrust.outcome(result), FileManager.default.fileExists(atPath: marker.path))
}

@Suite struct FolderTrustTests {
    @Test func theAnswerIsUnsetUntilThePersonGivesOne() throws {
        let name = "kb-auto-accept-\(UUID().uuidString)"
        let defaults = try #require(UserDefaults(suiteName: name))
        defer { defaults.removePersistentDomain(forName: name) }

        #expect(AutoAccept.answer(in: defaults) == nil)
        #expect(!AutoAccept.isOn(in: defaults))
        AutoAccept.set(false, in: defaults)
        #expect(AutoAccept.answer(in: defaults) == false)
        AutoAccept.set(true, in: defaults)
        #expect(AutoAccept.answer(in: defaults) == true)
        #expect(AutoAccept.isOn(in: defaults))
    }

    @Test func withTheYesAnUntrustedFolderIsAcceptedAndTheSessionOpensOnTheSecondTry() async throws {
        let stillUntrusted = CallRunner { call in
            isTrust(call) ? CommandResult(exitCode: 0) : notTrusted
        }
        #expect(await sessions(.mac, trusting: true, runner: stillUntrusted).start(request).isFailure)
        #expect(steps(stillUntrusted) == ["/bin/zsh", "trust", "/bin/zsh"])

        let attempts = Counter()
        let opening = CallRunner { call in
            if isTrust(call) { return CommandResult(exitCode: 0) }
            return attempts.next() == 1 ? notTrusted : Sample.started
        }
        let started = try await sessions(.mac, trusting: true, runner: opening).start(request).get()

        #expect(started.shortID == "7c5dcf5d")
        let calls = opening.recorded
        #expect(steps(opening) == ["/bin/zsh", "trust", "/bin/zsh"])
        #expect(calls[0].arguments == calls[2].arguments)
        #expect(calls[1].stdin == nil)
        #expect(
            calls[1].arguments == [
                "-f", "-c", FolderTrust.script, "kb-trust", "1.5", "/bin/zsh", "-l", "-c", BackgroundSessions.macScript, "kb-trust",
                "/Users/dev/code/side-project", "/Users/dev/.local/bin/claude", "--settings", #"{"disableAllHooks":true}"#,
            ])
        #expect(!calls[1].arguments.contains { $0.contains("convite") })
    }

    @Test func withoutTheYesNothingIsAcceptedAndTheErrorComesBack() async {
        let runner = CallRunner { _ in notTrusted }

        let result = await sessions(.mac, trusting: false, runner: runner).start(request)

        #expect(result.isFailure)
        #expect(steps(runner) == ["/bin/zsh"])
        if case .failure(let error) = result { #expect(SessionLaunch.needsTrust(error)) }
    }

    @Test func whenTheAcceptFailsTheSessionIsNotTriedAgainAndThePersonStepStillApplies() async {
        for code: Int32 in [FolderTrust.notAcceptedCode, FolderTrust.noPromptCode, FolderTrust.closedEarlyCode, FolderTrust.closedLateCode, 1] {
            let runner = CallRunner { call in
                isTrust(call) ? CommandResult(exitCode: code) : notTrusted
            }

            let result = await sessions(.mac, trusting: true, runner: runner).start(request)

            #expect(steps(runner) == ["/bin/zsh", "trust"])
            guard case .failure(let error) = result else {
                Issue.record("abriu sem confiança")
                continue
            }
            #expect(SessionLaunch.personStep(for: error) == .trustFolder)
        }
    }

    @Test func theHomeFolderIsNeverAcceptedBecauseClaudeCodeDoesNotSaveIt() async {
        let runner = CallRunner { _ in homeNotTrusted }

        let result = await sessions(.mac, trusting: true, runner: runner).start(request)

        #expect(steps(runner) == ["/bin/zsh"])
        guard case .failure(let error) = result else {
            Issue.record("abriu na pasta pessoal")
            return
        }
        #expect(SessionLaunch.isHomeFolder(error))
        #expect(!SessionLaunch.needsTrust(error))
        #expect(SessionLaunch.personStep(for: error) == nil)
        #expect(SessionLaunch.explain(error, on: .windows) == SessionLaunch.homeFolder(on: .windows))
        #expect(SessionLaunch.explain(.claudeMissing, on: .mac) == SessionError.claudeMissing.description)
    }

    @Test func resumingInAFolderNewToTheComputerIsAcceptedTheSameWay() async throws {
        let id = "5af853de-38d0-483b-94c0-0f58eb87dc79"
        let attempts = Counter()
        let runner = CallRunner { call in
            if isTrust(call) { return CommandResult(exitCode: 0) }
            if call.arguments.contains("agents") { return Sample.list(Sample.macStopped) }
            return attempts.next() == 1 ? notTrusted : Sample.started
        }

        let resumed = try await sessions(.mac, trusting: true, runner: runner).resume(
            SessionResume(sessionID: id, folder: "/Users/dev/code/side-project", message: "continue")
        )
        .get()

        #expect(resumed.shortID == "7c5dcf5d")
        #expect(steps(runner) == ["/bin/zsh", "/bin/zsh", "trust", "/bin/zsh"])
        #expect(runner.recorded[3].arguments.contains("--resume"))
    }

    @Test func onWindowsTheAcceptGoesThroughSshWithATerminalAndOnlyTheFolderTravels() async throws {
        let folder = #"C:\Users\dev\code\it's ’ours’"#
        let attempts = Counter()
        let runner = CallRunner { call in
            if isTrust(call) { return CommandResult(exitCode: 0) }
            return attempts.next() == 1 ? notTrusted : Sample.started
        }
        var start = request
        start.folder = folder

        _ = try await sessions(.windows, trusting: true, runner: runner).start(start).get()

        let calls = runner.recorded
        #expect(steps(runner) == ["/usr/bin/ssh", "trust", "/usr/bin/ssh"])
        #expect(
            Array(calls[1].arguments.dropFirst(5).prefix(7)) == ["/usr/bin/ssh", "-tt", "-o", "BatchMode=yes", "-o", "ConnectTimeout=4", "windows"])
        #expect(calls[1].arguments.count == 13)
        #expect(calls[1].arguments[12].hasPrefix("powershell -NoProfile -EncodedCommand "))
        let remote = try script(in: calls[1])
        #expect(remote.contains(#"Set-Location -LiteralPath 'C:\Users\dev\code\it''s ’’ours’’'"#))
        #expect(remote.contains("$ErrorActionPreference = 'Stop'"))
        #expect(remote.contains(#"& $exe --settings '{\"disableAllHooks\":true}'"#))
        #expect(!remote.contains("convite"))
    }

    @Test func aFolderTheBridgeWouldNotOpenNeverReachesTheTerminal() async {
        let runner = CallRunner { _ in CommandResult(exitCode: 0) }

        #expect(await sessions(.mac, trusting: true, runner: runner).trust("relativa/pasta") == .invalid)
        #expect(await sessions(.mac, trusting: true, runner: runner).trust("/Users/dev/../outra") == .invalid)
        #expect(await sessions(.windows, trusting: true, runner: runner).trust("/Users/dev/code") == .invalid)
        #expect(await sessions(.windows, trusting: true, runner: runner).trust("C:\\Users\\dev\\a\nb") == .invalid)
        #expect(runner.recorded.isEmpty)
    }

    @Test func theExitCodeOfTheScriptSaysWhatHappened() {
        #expect(FolderTrust.outcome(CommandResult(exitCode: 0)) == .accepted)
        #expect(FolderTrust.outcome(CommandResult(exitCode: 3)) == .notAccepted)
        #expect(FolderTrust.outcome(CommandResult(exitCode: 4)) == .noPrompt)
        #expect(FolderTrust.outcome(CommandResult(exitCode: 5)) == .closed)
        #expect(FolderTrust.outcome(CommandResult(exitCode: 6)) == .closed)
        #expect(FolderTrust.outcome(CommandResult(exitCode: 127)) == .failed(127))
        #expect(FolderTrust.outcome(CommandResult(exitCode: 0, timedOut: true)) == .failed(-1))
    }

    @Test func theScriptConfirmsOnlyAfterYesStaysSelectedEvenWhenThePromptJumpsBackOnce() async throws {
        let ran = try await runScript(prompt: "once")

        #expect(ran.outcome == .accepted)
        #expect(ran.marked)
    }

    @Test func aPromptThatNeverKeepsYesIsGivenUpWithoutConfirmingAnything() async throws {
        let ran = try await runScript(prompt: "never")

        #expect(ran.outcome == .notAccepted)
        #expect(!ran.marked)
    }
}

private final class Counter: Sendable {
    private let value = Mutex(0)

    func next() -> Int {
        value.withLock {
            $0 += 1
            return $0
        }
    }
}

extension Result {
    fileprivate var isFailure: Bool {
        if case .failure = self { return true }
        return false
    }
}
