import Foundation
import Synchronization
import Testing
@testable import BridgeCore

private let notTrusted = CommandResult(
    exitCode: 1, stderr: "Workspace not trusted. Run `claude` in /Users/dev/code/side-project once and accept the trust prompt, then retry.")

private let homeNotTrusted = CommandResult(
    exitCode: 1, stderr: "Workspace not trusted. The home directory is trusted one session at a time.")

private let request = SessionStart(name: "side-project-b1", folder: "/Users/dev/code/side-project", prompt: "Entre no canal: convite de exemplo")

private let needsDisclaimer = CommandResult(
    exitCode: 1,
    stderr: "--bg with bypassPermissions requires accepting the disclaimer first. Run claude --dangerously-skip-permissions once interactively.")

private func sessions(_ device: SessionDevice, accepting: Set<SessionLaunch.PersonStep>, runner: CallRunner) -> BackgroundSessions {
    var config = BackgroundSessionsConfig.lookingOnce
    config.macClaudePath = "/Users/dev/.local/bin/claude"
    config.accepts = accepting
    return BackgroundSessions(device: device, config: config, runner: runner)
}

private func sessions(_ device: SessionDevice, trusting: Bool, runner: CallRunner) -> BackgroundSessions {
    sessions(device, accepting: trusting ? [.trustFolder] : [], runner: runner)
}

private func isAccept(_ call: CallRunner.Call) -> Bool {
    call.executable == AutoAccept.shellPath && call.arguments.count > 6 && call.arguments[2] == AutoAccept.script
}

private func isTrust(_ call: CallRunner.Call) -> Bool {
    isAccept(call) && call.arguments[6] == "Yes, I trust"
}

private func steps(_ runner: CallRunner) -> [String] {
    runner.recorded.map { call in
        guard isAccept(call) else { return call.executable }
        return isTrust(call) ? "trust" : "bypass"
    }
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
    yes=$3
    stty raw -echo
    sel=no
    open=0
    stops=0
    moved=0
    bounced=0
    row() {
      local mark='  '
      [[ $sel == $1 ]] && mark='\xe2\x9d\xaf '
      [[ $mode == numbered ]] && mark="$mark$2. "
      printf " $mark%s\r\n" $3
    }
    draw() {
      printf '\033[H\033[2J'
      row no 1 'No, exit'
      row yes 2 $yes
    }
    draw
    [[ $mode == lag ]] && /bin/sleep 2.5
    while true; do
      key=''
      read -r -k 1 -t 0.1 key
      now=$EPOCHREALTIME
      if (( !open && !bounced )) && [[ ($mode == once || $mode == lag) && $sel == yes ]] && (( now - moved > 0.3 )); then
        bounced=1
        sel=no
        draw
      fi
      case $key in
        $'\033')
          read -r -k 2 rest
          if (( !open )) && [[ $mode != stuck && $rest == '[B' ]]; then
            if [[ $sel == no ]]; then sel=yes; else sel=no; fi
            moved=$now
            draw
          fi ;;
        $'\r'|$'\n')
          (( open )) && continue
          [[ $sel == yes ]] || exit 1
          print -n yes > $marker
          open=1
          printf '\033[H\033[2J'
          if [[ $mode == chain ]]; then
            printf ' \xe2\x9d\xaf No, exit\r\n   Yes, I trust this folder\r\n'
          else
            printf '\xe2\x9d\xaf Try "refactor"\r\n'
          fi ;;
        $'\003')
          (( ++stops >= 2 )) && exit 0 ;;
      esac
    done

    """#

private func runScript(
    for step: SessionLaunch.PersonStep = .trustFolder, prompt mode: String, saying yes: String = "Yes, I trust this folder",
    moveWaits: String = AutoAccept.moveWaits, deafFor deaf: Int = 0
) async throws -> (outcome: AutoAccept.Outcome, marked: Bool) {
    let folder = FileManager.default.temporaryDirectory.appending(path: "kb-accept-\(UUID().uuidString)")
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: folder) }
    let prompt = folder.appending(path: "prompt.zsh")
    let marker = folder.appending(path: "accepted")
    try Data(fakePrompt.utf8).write(to: prompt)
    var arguments = AutoAccept.arguments(
        for: step, settle: "0.6", moveWaits: moveWaits, command: ["/bin/zsh", "-f", prompt.path, marker.path, mode, yes])
    if deaf > 0 {
        let screen = folder.appending(path: "screen")
        let lines = """
            #!/bin/sh
            case "$*" in *hardcopy*)
              echo x >> '\(folder.path)/asked'
              [ "$(wc -l < '\(folder.path)/asked')" -gt \(deaf) ] || exit 1 ;;
            esac
            exec /usr/bin/screen "$@"

            """
        try Data(lines.utf8).write(to: screen)
        try FileManager.default.setAttributes([.posixPermissions: 0o755], ofItemAtPath: screen.path)
        arguments[2] = arguments[2].replacingOccurrences(of: "screen=/usr/bin/screen", with: "screen='\(screen.path)'")
    }
    let result = await ProcessRunner().run(AutoAccept.shellPath, arguments, timeout: .seconds(60))
    return (AutoAccept.outcome(result), FileManager.default.fileExists(atPath: marker.path))
}

@Suite struct AutoAcceptTests {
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
        #expect(steps(opening) == ["/bin/zsh", "trust", "/bin/zsh", "/bin/zsh"])
        #expect(calls[0].arguments == calls[2].arguments)
        #expect(calls[1].stdin == nil)
        #expect(
            calls[1].arguments == [
                "-f", "-c", AutoAccept.script, "kb-accept", "1.5", "20", "Yes, I trust", "/bin/zsh", "-l", "-c", BackgroundSessions.macScript, "kb-accept",
                "/Users/dev/code/side-project", "/Users/dev/.local/bin/claude", "--settings", #"{"disableAllHooks":true}"#,
            ])
        #expect(!calls[1].arguments.contains { $0.contains("convite") })
    }

    @Test func aTerminalThatTakesAMomentToAnswerIsWaitedForInsteadOfReadAsClosed() async throws {
        let run = try await runScript(prompt: "plain", deafFor: 3)
        #expect(run.outcome == .accepted && run.marked)
    }

    @Test func withoutTheYesNothingIsAcceptedAndTheErrorComesBack() async {
        let runner = CallRunner { _ in notTrusted }

        let result = await sessions(.mac, trusting: false, runner: runner).start(request)

        #expect(result.isFailure)
        #expect(steps(runner) == ["/bin/zsh"])
        if case .failure(let error) = result { #expect(SessionLaunch.needsTrust(error)) }
    }

    @Test func whenTheAcceptFailsTheSessionIsNotTriedAgainAndThePersonStepStillApplies() async {
        for code: Int32 in [AutoAccept.notAcceptedCode, AutoAccept.noPromptCode, AutoAccept.closedEarlyCode, AutoAccept.closedLateCode, 1] {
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
            return attempts.next() == 1 ? notTrusted : CommandResult(exitCode: 0, stdout: "backgrounded · 5af853de · side-project-b1\n")
        }

        let resumed = try await sessions(.mac, trusting: true, runner: runner).resume(
            SessionResume(sessionID: id, folder: "/Users/dev/code/side-project", message: "continue")
        )
        .get()

        #expect(resumed.shortID == "5af853de" && !resumed.isCopy)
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
        #expect(steps(runner) == ["/usr/bin/ssh", "trust", "/usr/bin/ssh", "/usr/bin/ssh"])
        #expect(
            Array(calls[1].arguments.dropFirst(7).prefix(7)) == ["/usr/bin/ssh", "-tt", "-o", "BatchMode=yes", "-o", "ConnectTimeout=4", "windows"])
        #expect(calls[1].arguments.count == 15)
        #expect(calls[1].arguments[14].hasPrefix("powershell -NoProfile -EncodedCommand "))
        let remote = try script(in: calls[1])
        #expect(remote.contains(#"Set-Location -LiteralPath 'C:\Users\dev\code\it''s ’’ours’’'"#))
        #expect(remote.contains("$ErrorActionPreference = 'Stop'"))
        #expect(remote.contains(#"& $exe --settings '{\"disableAllHooks\":true}'"#))
        #expect(!remote.contains("convite"))
    }

    @Test func aFolderTheBridgeWouldNotOpenNeverReachesTheTerminal() async {
        let runner = CallRunner { _ in CommandResult(exitCode: 0) }

        #expect(await sessions(.mac, trusting: true, runner: runner).accept(.trustFolder, in: "relativa/pasta") == .invalid)
        #expect(await sessions(.mac, trusting: true, runner: runner).accept(.trustFolder, in: "/Users/dev/../outra") == .invalid)
        #expect(await sessions(.windows, trusting: true, runner: runner).accept(.trustFolder, in: "/Users/dev/code") == .invalid)
        #expect(await sessions(.windows, trusting: true, runner: runner).accept(.trustFolder, in: "C:\\Users\\dev\\a\nb") == .invalid)
        #expect(runner.recorded.isEmpty)
    }

    @Test func theExitCodeOfTheScriptSaysWhatHappened() {
        #expect(AutoAccept.outcome(CommandResult(exitCode: 0)) == .accepted)
        #expect(AutoAccept.outcome(CommandResult(exitCode: 3)) == .notAccepted)
        #expect(AutoAccept.outcome(CommandResult(exitCode: 4)) == .noPrompt)
        #expect(AutoAccept.outcome(CommandResult(exitCode: 5)) == .closed)
        #expect(AutoAccept.outcome(CommandResult(exitCode: 6)) == .closed)
        #expect(AutoAccept.outcome(CommandResult(exitCode: 127)) == .failed(127))
        #expect(AutoAccept.outcome(CommandResult(exitCode: 0, timedOut: true)) == .failed(-1))
    }

    @Test func aSkipPermissionsPresetInANewFolderGetsBothAnswersAndOpensOnTheThirdTry() async throws {
        let attempts = Counter()
        let runner = CallRunner { call in
            if isAccept(call) { return CommandResult(exitCode: 0) }
            switch attempts.next() {
            case 1: return needsDisclaimer
            case 2: return notTrusted
            default: return Sample.started
            }
        }

        let started = try await sessions(.mac, accepting: [.trustFolder, .acceptBypass], runner: runner).start(request).get()

        #expect(started.shortID == "7c5dcf5d")
        #expect(steps(runner) == ["/bin/zsh", "bypass", "/bin/zsh", "trust", "/bin/zsh", "/bin/zsh"])
        let bypass = runner.recorded[1].arguments
        #expect(bypass[6] == "Yes, I accept")
        #expect(
            Array(bypass.suffix(4)) == ["/Users/dev/.local/bin/claude", "--dangerously-skip-permissions", "--settings", #"{"disableAllHooks":true}"#])
        #expect(!bypass.contains { $0.contains("convite") })
    }

    @Test func eachAnswerIsGivenOnlyWhenItWasAllowedAndOnlyOnce() async {
        let onlyTrust = CallRunner { call in isAccept(call) ? CommandResult(exitCode: 0) : needsDisclaimer }
        let refused = await sessions(.mac, accepting: [.trustFolder], runner: onlyTrust).start(request)
        #expect(steps(onlyTrust) == ["/bin/zsh"])
        if case .failure(let error) = refused { #expect(SessionLaunch.personStep(for: error) == .acceptBypass) }

        let stillAsking = CallRunner { call in isAccept(call) ? CommandResult(exitCode: 0) : needsDisclaimer }
        let again = await sessions(.windows, accepting: [.trustFolder, .acceptBypass], runner: stillAsking).start(
            SessionStart(name: "side-project-b1", folder: #"C:\Users\dev\code\side-project"#, prompt: "Entre no canal: convite de exemplo"))
        #expect(steps(stillAsking) == ["/usr/bin/ssh", "bypass", "/usr/bin/ssh"])
        #expect(again.isFailure)
        let remote = try? script(in: stillAsking.recorded[1])
        #expect(remote?.contains(#"& $exe --dangerously-skip-permissions --settings '{\"disableAllHooks\":true}'"#) == true)
    }

    @Test func theSavedAnswerTurnsBothStepsOnOrNeither() throws {
        let name = "kb-auto-accept-\(UUID().uuidString)"
        let defaults = try #require(UserDefaults(suiteName: name))
        defer { defaults.removePersistentDomain(forName: name) }

        #expect(AutoAccept.steps(in: defaults).isEmpty)
        AutoAccept.set(true, in: defaults)
        #expect(AutoAccept.steps(in: defaults) == [.trustFolder, .acceptBypass])
        AutoAccept.set(false, in: defaults)
        #expect(AutoAccept.steps(in: defaults).isEmpty)
    }

    @Test func theScriptConfirmsOnlyAfterYesStaysSelectedEvenWhenThePromptJumpsBackOnce() async throws {
        let ran = try await runScript(prompt: "once")

        #expect(ran.outcome == .accepted)
        #expect(ran.marked)
    }

    @Test func aSlowPromptNeverGetsASecondArrowBeforeTheFirstLands() async throws {
        let ran = try await runScript(prompt: "lag")

        #expect(ran.outcome == .accepted)
        #expect(ran.marked)
    }

    @Test func aCountThatIsNotANumberStopsTheScriptBeforeAnythingRuns() async throws {
        let proof = FileManager.default.temporaryDirectory.appending(path: "kb-accept-proof-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: proof) }

        let ran = try await runScript(prompt: "once", moveWaits: "x[$(/usr/bin/touch \(proof.path))]")

        #expect(ran.outcome == .failed(2))
        #expect(!ran.marked)
        #expect(!FileManager.default.fileExists(atPath: proof.path))
    }

    @Test func aPromptWhereTheMarkNeverMovesIsGivenUpWithoutConfirmingAnything() async throws {
        let ran = try await runScript(prompt: "stuck", moveWaits: "3")

        #expect(ran.outcome == .notAccepted)
        #expect(!ran.marked)
    }

    @Test func numberedOptionsDoNotFoolTheScriptAboutWhichOneIsMarked() async throws {
        let ran = try await runScript(prompt: "numbered")

        #expect(ran.outcome == .accepted)
        #expect(ran.marked)
    }

    @Test func theSkipPermissionsWarningIsAcceptedEvenWhenTheFolderQuestionComesRightAfter() async throws {
        let ran = try await runScript(for: .acceptBypass, prompt: "chain", saying: "Yes, I accept")

        #expect(ran.outcome == .accepted)
        #expect(ran.marked)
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

@Suite struct TrustFromTheWindowsTests {
    struct Mac {
        let root = FileManager.default.temporaryDirectory.appending(path: "kb-trust-\(UUID().uuidString)").resolvingSymlinksInPath()
        let standard: DefaultFolderStore
        let presets: PresetStore
        let runner: CallRunner
        let elo: LiveEloSessions

        init(bypassToo: Bool = false) throws {
            try FileManager.default.createDirectory(at: root.appending(path: "home"), withIntermediateDirectories: true)
            standard = DefaultFolderStore(url: root.appending(path: "default-folder.json"), home: root.appending(path: "home"))
            presets = PresetStore(url: root.appending(path: "presets.json"))
            var open = Preset.builtIns[1]
            open.openFromOutside = true
            try presets.save(open)
            let attempts = Counter()
            let runner = CallRunner { call in
                if isAccept(call) { return CommandResult(exitCode: 0) }
                if call.arguments.contains("agents") { return CommandResult(exitCode: 0, stdout: "[]") }
                if attempts.next() == 1 { return notTrusted }
                return bypassToo ? needsDisclaimer : Sample.started
            }
            self.runner = runner
            elo = LiveEloSessions(
                presetStore: presets, folders: ProjectFoldersStore(url: root.appending(path: "projects.json")),
                opened: OpenedPresets(url: root.appending(path: "opened.json")), standard: standard,
                used: OpenedFolders(url: root.appending(path: "folders.json")), trust: ClaudeTrust(url: root.appending(path: "claude.json")),
                background: { sessions(.mac, trusting: false, runner: runner) })
        }

        var accepts: Int { runner.recorded.filter(isAccept).count }
        func remove() { try? FileManager.default.removeItem(at: root) }
    }

    static let start = Elo.Command.sessionStart(Elo.Start(preset: "builder"))

    @Test func theSignedLineTrustsTheFolderTheBridgeMakes() async throws {
        let mac = try Mac()
        defer { mac.remove() }
        let checked = try await mac.elo.check(Self.start).get()
        #expect(checked.signed.contains(EloSessionRules.trust))
        #expect(!FileManager.default.fileExists(atPath: mac.standard.factory))
        _ = try await mac.elo.run(Self.start, approved: checked).get()
        #expect(FileManager.default.fileExists(atPath: mac.standard.factory))
        #expect(mac.accepts == 1)
    }

    @Test func withoutTheSignedLineNothingIsTrusted() async throws {
        let mac = try Mac()
        defer { mac.remove() }
        var checked = try await mac.elo.check(Self.start).get()
        checked.signed.removeAll { $0 == EloSessionRules.trust }
        #expect(await mac.elo.run(Self.start, approved: checked) == .failure(EloSessionRules.needsPerson))
        #expect(mac.accepts == 0)
    }

    @Test func aFolderThatGainedClaudeFilesAfterTheYesIsNotTrusted() async throws {
        let mac = try Mac()
        defer { mac.remove() }
        let checked = try await mac.elo.check(Self.start).get()
        let folder = try mac.standard.ready()
        try Data("{}".utf8).write(to: URL(fileURLWithPath: folder + "/.mcp.json"))
        #expect(await mac.elo.run(Self.start, approved: checked) == .failure(EloSessionRules.needsPerson))
        #expect(mac.accepts == 0)
    }

    @Test func theWarningOfTheBypassModeStillNeedsThePerson() async throws {
        let mac = try Mac(bypassToo: true)
        defer { mac.remove() }
        let checked = try await mac.elo.check(Self.start).get()
        #expect(await mac.elo.run(Self.start, approved: checked) == .failure(EloSessionRules.needsPerson))
        #expect(mac.accepts == 1)
    }

    @Test func aStandardFolderChangedAfterTheYesOpensNothing() async throws {
        let mac = try Mac()
        defer { mac.remove() }
        let checked = try await mac.elo.check(Self.start).get()
        let other = mac.root.appending(path: "home/outra")
        try FileManager.default.createDirectory(at: other, withIntermediateDirectories: true)
        try mac.standard.choose(other.path)
        #expect(await mac.elo.run(Self.start, approved: checked) == .failure(EloSessionRules.standardMoved))
        #expect(mac.accepts == 0)
    }

    @Test func aPresetThatGainedPowerAfterTheYesOpensNothing() async throws {
        for change in [{ $0.readOutside = true }, { $0.skipPermissions.toggle() }] as [(inout Preset) -> Void] {
            let mac = try Mac()
            defer { mac.remove() }
            var preset = try #require(try mac.presets.load().first { $0.id == "builder" })
            preset.skipPermissions = false
            try mac.presets.save(preset)
            let checked = try await mac.elo.check(Self.start).get()
            change(&preset)
            try mac.presets.save(preset)
            #expect(await mac.elo.run(Self.start, approved: checked) == .failure(EloSessionRules.agentChanged))
            #expect(!mac.runner.recorded.contains { $0.arguments.contains("--bg") })
        }
    }
}
