import Foundation
import Testing
@testable import BridgeCore

@Suite struct TerminalFocusTests {
    static let rexCLI = "/Users/dev/Library/Application Support/com.superlogical.rex/RexServer/Versions/Current/Rex Server.app/Contents/MacOS/rex"
    static let rexSession = "session:01a26518-5d0b-71f4-8480-63fe175aa3ad"
    static let otherSession = "session:01a274e4-dcca-78a6-acc4-065f13ef5b14"
    static let rexBlock = "block:01a280f9-c90c-7ac9-8f73-be7345a872ce"
    static let rexWindow = "window:01a280f9-c8d1-7e55-b0a3-5f0c2d9e7b14"
    static let otherBlock = "block:01a26af3-9725-7b9c-9b4f-7e10151ba773"

    static func ps(_ terminal: String, tty: String = "ttys009") -> String {
        """
          PID  PPID TTY      COMMAND
            1     0 ??       /sbin/launchd
          700     1 ??       \(terminal)
          710   700 \(tty)  /usr/bin/login
          711   710 \(tty)  -zsh
          712   711 \(tty)  claude
          713   712 \(tty)  caffeinate
          900     1 ??       /usr/sbin/cfprefsd
        """
    }

    static let terminalApp = "/System/Applications/Utilities/Terminal.app/Contents/MacOS/Terminal"
    static let iTermServer = "/Users/dev/Library/Application Support/iTerm2/iTermServer-3.5.14"

    static func runner(ps: String, osascript: CommandResult = CommandResult(exitCode: 0, stdout: "ok\n")) -> CallRunner {
        CallRunner { call in
            switch call.executable {
            case "/bin/ps": CommandResult(exitCode: 0, stdout: ps)
            case "/usr/bin/osascript": osascript
            default: CommandResult(exitCode: 0)
            }
        }
    }

    static func focuser(_ runner: CallRunner, real: String) -> TerminalFocuser {
        TerminalFocuser(runner: runner) { $0 == 700 ? real : nil }
    }

    static func commands(_ runner: CallRunner) -> [String] {
        runner.recorded.map { ([$0.executable.split(separator: "/").last.map(String.init) ?? ""] + $0.arguments).joined(separator: " ") }
    }

    @Test func readsTheProcessTableWithPathsThatHaveSpaces() {
        let rows = TerminalFocus.rows(fromPS: Self.ps(Self.rexCLI))
        #expect(rows[700]?.command == Self.rexCLI)
        #expect(rows[712] == TerminalFocus.Row(pid: 712, ppid: 711, tty: "ttys009", command: "claude"))
        #expect(rows[0] == nil)
    }

    @Test func walksUpFromTheSessionToTheTerminalApp() {
        let rows = TerminalFocus.rows(fromPS: Self.ps(Self.terminalApp))
        #expect(TerminalFocus.lookup(pid: 712, in: rows) == .found(.init(app: .terminal, tty: "ttys009", chain: [712, 711, 710, 700])))
    }

    @Test func knowsEachTerminalByItsProgram() {
        #expect(TerminalFocus.app(for: Self.terminalApp) == .terminal)
        #expect(TerminalFocus.app(for: "/Applications/iTerm.app/Contents/MacOS/iTerm2") == .iTerm)
        #expect(TerminalFocus.app(for: Self.iTermServer) == .iTerm)
        #expect(TerminalFocus.app(for: Self.rexCLI) == .rex(cli: Self.rexCLI))
        #expect(TerminalFocus.app(for: "/Applications/Ghostty.app/Contents/MacOS/ghostty") == .other(name: "Ghostty", bundle: "/Applications/Ghostty.app"))
        #expect(
            TerminalFocus.app(for: "/Applications/Visual Studio Code.app/Contents/Frameworks/Code Helper.app/Contents/MacOS/Code Helper")
                == .other(name: "Visual Studio Code", bundle: "/Applications/Visual Studio Code.app"))
        #expect(TerminalFocus.app(for: "/usr/bin/login") == nil)
        #expect(TerminalFocus.app(for: "tmux") == nil)
        #expect(TerminalFocus.app(for: "-zsh") == nil)
    }

    @Test func aSessionWhoseProcessIsGoneSaysItClosed() async {
        let runner = Self.runner(ps: Self.ps(Self.terminalApp))
        let outcome = await Self.focuser(runner, real: Self.terminalApp).focus(pid: 4242)
        #expect(outcome == .gone)
        #expect(outcome.says == "Esse agente fechou.")
        #expect(Self.commands(runner) == ["ps -axo pid=,ppid=,tty=,comm="])
    }

    @Test func aProcessWithoutATerminalCountsAsClosed() {
        let rows = TerminalFocus.rows(fromPS: Self.ps(Self.terminalApp))
        #expect(TerminalFocus.lookup(pid: 900, in: rows) == .gone)
    }

    @Test func aSessionUnderTmuxHasNoAppToBringForward() async {
        let ps = "  1 0 ?? /sbin/launchd\n 50 1 ?? tmux\n 51 50 ttys004 -zsh\n 52 51 ttys004 claude\n"
        let runner = Self.runner(ps: ps)
        #expect(await Self.focuser(runner, real: Self.terminalApp).focus(pid: 52) == .noApp)
        #expect(Self.commands(runner).count == 1)
    }

    @Test func pidsThatAreNotAProcessNeverReachPS() async {
        let runner = Self.runner(ps: "")
        #expect(await Self.focuser(runner, real: Self.terminalApp).focus(pid: 0) == .invalid)
        #expect(await Self.focuser(runner, real: Self.terminalApp).focus(pid: 1) == .invalid)
        #expect(runner.recorded.isEmpty)
    }

    @Test func theTerminalScriptPicksTheTabByItsTTY() async throws {
        let runner = Self.runner(ps: Self.ps(Self.terminalApp))
        #expect(await Self.focuser(runner, real: Self.terminalApp).focus(pid: 712) == .focused(.terminal))
        let call = try #require(runner.recorded.last)
        #expect(call.executable == "/usr/bin/osascript")
        #expect(call.arguments.first == "-e")
        let script = try #require(call.arguments.last)
        #expect(script.contains(#"tell application id "com.apple.Terminal""#))
        #expect(script.contains(#"if tty of t is "/dev/ttys009" then"#))
        #expect(script.contains("set selected tab of w to t"))
        #expect(runner.recorded.count == 2)
    }

    @Test func theITermScriptPicksTheSessionByItsTTY() async throws {
        let runner = Self.runner(ps: Self.ps(Self.iTermServer, tty: "ttys012"))
        #expect(await Self.focuser(runner, real: Self.iTermServer).focus(pid: 712) == .focused(.iTerm))
        let script = try #require(runner.recorded.last?.arguments.last)
        #expect(script.contains(#"tell application id "com.googlecode.iterm2""#))
        #expect(script.contains(#"if tty of s is "/dev/ttys012" then"#))
    }

    @Test func onlyAPlainTTYNameEntersTheScript() {
        #expect(TerminalFocus.terminalScript(tty: "ttys009") != nil)
        for bad in ["ttys009\" then do shell script \"x", "/dev/ttys009", "tty", "ttys", "ttys12345", "??", "ttys0 9"] {
            #expect(TerminalFocus.terminalScript(tty: bad) == nil)
            #expect(TerminalFocus.iTermScript(tty: bad) == nil)
        }
    }

    @Test func aTabThatIsNotThereStillBringsTheAppForward() async {
        let runner = Self.runner(ps: Self.ps(Self.terminalApp), osascript: CommandResult(exitCode: 0, stdout: "none\n"))
        let outcome = await Self.focuser(runner, real: Self.terminalApp).focus(pid: 712)
        #expect(outcome == .appOnly(.terminal, .tabNotFound))
        #expect(outcome.says == "Trouxe o Terminal pra frente, mas não achei a aba desse agente.")
    }

    @Test func withoutAutomationPermissionTheAppStillComesForward() async {
        let denied = CommandResult(exitCode: 1, stderr: "execution error: Not authorized to send Apple events to Terminal. (-1743)")
        let runner = Self.runner(ps: Self.ps(Self.terminalApp), osascript: denied)
        let outcome = await Self.focuser(runner, real: Self.terminalApp).focus(pid: 712)
        #expect(outcome == .appOnly(.terminal, .noPermission))
        #expect(outcome.says?.contains("Automação") == true)
        #expect(Self.commands(runner).last == "open -b com.apple.Terminal")
    }

    @Test func thePersonHasTimeToAnswerTheMacAndSilenceIsNotALostTab() async {
        let silent = CommandResult(exitCode: -1, timedOut: true)
        let runner = Self.runner(ps: Self.ps(Self.terminalApp), osascript: silent)
        #expect(await Self.focuser(runner, real: Self.terminalApp).focus(pid: 712) == .appOnly(.terminal, .noPermission))
        #expect(runner.recorded.map(\.timeout) == [.seconds(5), .seconds(120), .seconds(5)])
    }

    @Test func anotherTerminalOnlyComesForward() async {
        let runner = Self.runner(ps: Self.ps("/Applications/Ghostty.app/Contents/MacOS/ghostty"))
        let outcome = await Self.focuser(runner, real: "/Applications/Ghostty.app/Contents/MacOS/ghostty").focus(pid: 712)
        #expect(outcome == .appOnly(.other(name: "Ghostty", bundle: "/Applications/Ghostty.app"), .cannotPickTab))
        #expect(outcome.says == "Trouxe o Ghostty pra frente. Nele eu não sei escolher a aba.")
        #expect(Self.commands(runner) == ["ps -axo pid=,ppid=,tty=,comm=", "open -a /Applications/Ghostty.app"])
    }

    static func rexRunner(holder: String, process: String, selects: Bool = true, window: String = rexWindow) -> CallRunner {
        CallRunner { call in
            let args = call.arguments
            switch (call.executable, args.first) {
            case (rexCLI, "do"): return CommandResult(exitCode: selects ? 0 : 1, stderr: selects ? "" : "Error: remote control is off")
            case ("/bin/ps", _): return CommandResult(exitCode: 0, stdout: ps(rexCLI))
            case (rexCLI, "ls"):
                return CommandResult(
                    exitCode: 0, stdout: #"{"sessions":[{"session_id":"\#(otherSession)","label":"x"},{"session_id":"\#(rexSession)","label":"y"}]}"#)
            case (rexCLI, "block") where args.starts(with: ["block", "ls"]):
                let session = args[3]
                let block = session == holder ? rexBlock : otherBlock
                let shell = "com.superlogical.terminal.shell"
                return CommandResult(
                    exitCode: 0,
                    stdout: #"{"blocks":[{"block_id":"\#(block)","flavor":"\#(shell)","window_id":"\#(window)"},{"block_id":"block:x","flavor":"\#(shell)"}]}"#)
            case (rexCLI, "block"):
                let block = args[3]
                return CommandResult(exitCode: 0, stdout: block == rexBlock ? process : #"{"child":{"pid":5},"foreground":{"pid":6}}"#)
            default: return CommandResult(exitCode: 0)
            }
        }
    }

    @Test func inRexTheSessionAndTheBlockThatHoldTheProcessAreShown() async {
        let process = #"{"last_exit":null,"child":{"pid":710,"name":"login"},"foreground":{"pid":712,"name":"2.1.348"},"ancestors":[]}"#
        let runner = Self.rexRunner(holder: Self.rexSession, process: process)
        #expect(await Self.focuser(runner, real: Self.rexCLI).focus(pid: 712) == .focused(.rex(cli: Self.rexCLI)))
        #expect(
            Self.commands(runner) == [
                "ps -axo pid=,ppid=,tty=,comm=",
                "rex ls --json --short=false",
                "rex block ls -s \(Self.otherSession) --json --short=false",
                "rex block call -b \(Self.otherBlock) process",
                "rex block ls -s \(Self.rexSession) --json --short=false",
                "rex block call -b \(Self.rexBlock) process",
                "rex focus -s \(Self.rexSession) \(Self.rexBlock)",
                "rex do session.select session_id=\(Self.rexSession) window_id=\(Self.rexWindow)",
                "open -b com.superlogical.rex",
            ])
    }

    @Test func inRexAnOddWindowNeverGoesOnTheCommandLine() async {
        let runner = Self.rexRunner(holder: Self.rexSession, process: #"{"child":{"pid":710}}"#, window: "window:x --all")
        #expect(await Self.focuser(runner, real: Self.rexCLI).focus(pid: 712) == .focused(.rex(cli: Self.rexCLI)))
        #expect(Self.commands(runner).contains("rex do session.select session_id=\(Self.rexSession)"))
    }

    @Test func inRexABusyShellStillMatchesByItsLogin() async {
        let process = #"{"child":{"pid":710},"foreground":{"pid":713}}"#
        let runner = Self.rexRunner(holder: Self.rexSession, process: process)
        #expect(await Self.focuser(runner, real: Self.rexCLI).focus(pid: 712) == .focused(.rex(cli: Self.rexCLI)))
    }

    @Test func inRexWithoutTheBlockTheAppStillComesForward() async {
        let runner = Self.rexRunner(holder: "session:none", process: "{}")
        let outcome = await Self.focuser(runner, real: Self.rexCLI).focus(pid: 712)
        #expect(outcome == .appOnly(.rex(cli: Self.rexCLI), .tabNotFound))
        #expect(Self.commands(runner).last == "open -b com.superlogical.rex")
        #expect(!Self.commands(runner).contains { $0.hasPrefix("rex focus") })
    }

    @Test func onlyRexIDsGoOnTheCommandLine() {
        #expect(TerminalFocus.isRexID(Self.rexSession, kind: "session"))
        #expect(TerminalFocus.isRexID(Self.rexBlock, kind: "block"))
        #expect(!TerminalFocus.isRexID(Self.rexBlock, kind: "session"))
        #expect(!TerminalFocus.isRexID("block:x", kind: "block"))
        #expect(!TerminalFocus.isRexID("--json", kind: "block"))
    }

    @Test func whenTheRexAppRefusesToShowTheSessionTheRowSaysWhatIsMissing() async {
        let process = #"{"child":{"pid":710},"foreground":{"pid":712}}"#
        let runner = Self.rexRunner(holder: Self.rexSession, process: process, selects: false)
        let outcome = await Self.focuser(runner, real: Self.rexCLI).focus(pid: 712)
        #expect(outcome == .appOnly(.rex(cli: Self.rexCLI), .sessionNotShown))
        #expect(outcome.says?.contains("Remote Control") == true)
        #expect(Self.commands(runner).last == "open -b com.superlogical.rex")
    }

    @Test func theTerminalIsTheRealProgramNotWhatItsNameClaims() async {
        let runner = Self.rexRunner(holder: Self.rexSession, process: "{}")
        let outcome = await Self.focuser(runner, real: "/Users/dev/tmp/not-rex").focus(pid: 712)
        #expect(outcome == .noApp)
        #expect(Self.commands(runner) == ["ps -axo pid=,ppid=,tty=,comm="])
    }

    @Test func theRexThatRunsIsTheOneAtTheRealPath() async {
        let real = "/Users/dev/Library/Application Support/com.superlogical.rex/RexServer/Versions/2275/Rex Server.app/Contents/MacOS/rex"
        let runner = Self.rexRunner(holder: Self.rexSession, process: "{}")
        #expect(await Self.focuser(runner, real: real).focus(pid: 712) == .appOnly(.rex(cli: real), .tabNotFound))
        #expect(runner.recorded.dropFirst().first?.executable == real)
    }

    @Test func readsTheRealPathOfARunningProgram() {
        #expect(TerminalFocus.executablePath(of: Int(getpid())) != nil)
        #expect(TerminalFocus.executablePath(of: 1) == nil)
        #expect(TerminalFocus.executablePath(of: 0) == nil)
    }
}
