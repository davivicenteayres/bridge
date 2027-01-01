import Foundation

public enum AutoAccept {
    public static let key = "aceitaAvisos"

    public static var question: String { Words.AcceptsAlone.question }

    public static var explanation: [String] {
        [Words.AcceptsAlone.twoQuestions, Words.AcceptsAlone.newFolder, Words.AcceptsAlone.bypass, Words.AcceptsAlone.choice]
    }

    public static var changeLater: String { Words.AcceptsAlone.changeLater }

    public static func answer(in defaults: UserDefaults = .standard) -> Bool? {
        defaults.object(forKey: key) as? Bool
    }

    public static func isOn(in defaults: UserDefaults = .standard) -> Bool {
        defaults.bool(forKey: key)
    }

    public static func set(_ on: Bool, in defaults: UserDefaults = .standard) {
        defaults.set(on, forKey: key)
    }

    public static func steps(in defaults: UserDefaults = .standard) -> Set<SessionLaunch.PersonStep> {
        isOn(in: defaults) ? Set(SessionLaunch.PersonStep.allCases) : []
    }

    public enum Outcome: Sendable, Equatable {
        case accepted
        case notAccepted
        case noPrompt
        case closed
        case invalid
        case failed(Int32)
    }

    static let shellPath = "/bin/zsh"
    static let settleSeconds = "1.5"
    static let moveWaits = "20"
    static let timeout: Duration = .seconds(90)
    static let claudeOptions = ["--settings", #"{"disableAllHooks":true}"#]

    static let notAcceptedCode: Int32 = 3
    static let noPromptCode: Int32 = 4
    static let closedEarlyCode: Int32 = 5
    static let closedLateCode: Int32 = 6

    static let script = #"""
        settle=$1
        waits=$2
        yes=$3
        shift 3
        [[ $waits == <-> ]] || exit 2
        screen=/usr/bin/screen
        name=kb-accept-$$-$RANDOM
        dump=$(/usr/bin/mktemp -t kb-accept) || exit 5
        pidfile=$(/usr/bin/mktemp -t kb-accept) || exit 5
        finish() {
          local n=0 pid=$(<$pidfile)
          while [[ $pid != <-> ]] && (( ++n <= 10 )); do
            /bin/sleep 0.1
            pid=$(<$pidfile)
          done
          n=0
          $screen -S $name -p 0 -X stuff $'\003' >/dev/null 2>&1
          /bin/sleep 0.2
          $screen -S $name -p 0 -X stuff $'\003' >/dev/null 2>&1
          while $screen -S $name -p 0 -X hardcopy $dump >/dev/null 2>&1 && (( ++n <= 15 )); do /bin/sleep 0.2; done
          $screen -S $name -X quit >/dev/null 2>&1
          if [[ $pid == <-> ]] && kill -0 $pid 2>/dev/null; then
            kill $pid 2>/dev/null
            /bin/sleep 1
            kill -9 $pid 2>/dev/null
          fi
          /bin/rm -f $dump $pidfile
        }
        trap finish EXIT
        trap 'exit 7' TERM INT HUP
        $screen -c /dev/null -U -dmS $name -- /bin/sh -c 'echo $$ > "$0"; exec "$@"' $pidfile "$@" || exit 5
        up=0
        until $screen -S $name -p 0 -X hardcopy $dump >/dev/null 2>&1; do
          pid=$(<$pidfile)
          [[ $pid == <-> ]] && ! kill -0 $pid 2>/dev/null && exit 5
          (( ++up > 50 )) && exit 5
          /bin/sleep 0.1
        done
        look() {
          : > $dump
          if ! $screen -S $name -p 0 -X hardcopy $dump >/dev/null 2>&1; then
            at=gone
            return
          fi
          local n=0
          while [[ ! -s $dump ]] && (( ++n <= 10 )); do /bin/sleep 0.1; done
          local yl=$(/usr/bin/grep -a -m 1 -F -- "$yes" $dump)
          if [[ -z $yl ]]; then
            at=none
            return
          fi
          local nl=$(/usr/bin/grep -a -m 1 -F -- "No, exit" $dump)
          local yp=${yl%%$yes*} np=${nl%%No, exit*}
          yp=${yp//[[:space:]]/}
          np=${np//[[:space:]]/}
          if (( ${#yp} > ${#np} )); then
            at=yes
          elif (( ${#np} > ${#yp} )); then
            at=no
          else
            at=unsure
          fi
        }
        tries=0
        while true; do
          look
          [[ $at == gone ]] && exit 5
          [[ $at == yes || $at == no ]] && break
          (( ++tries > 50 )) && exit 4
          /bin/sleep 0.5
        done
        moves=0
        rounds=0
        while true; do
          (( ++rounds > 12 )) && exit 3
          look
          before=$at
          /bin/sleep $settle
          look
          [[ $at == gone ]] && exit 5
          [[ $at == none || $at == unsure ]] && exit 3
          [[ $at != $before ]] && continue
          [[ $at == yes ]] && break
          (( ++moves > 3 )) && exit 3
          $screen -S $name -p 0 -X stuff $'\033[B'
          waited=0
          while true; do
            /bin/sleep 0.3
            look
            [[ $at != no ]] && break
            (( ++waited >= waits )) && break
          done
        done
        $screen -S $name -p 0 -X stuff $'\r'
        waited=0
        while true; do
          /bin/sleep 0.5
          look
          [[ $at == gone ]] && exit 6
          [[ $at == none ]] && exit 0
          (( ++waited > 10 )) && exit 3
        done

        """#

    static let windowsScript = #"""
        $ErrorActionPreference = 'Stop'
        $exe = Get-Command claude.exe -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty Path
        if (-not $exe) { $exe = Join-Path $env:USERPROFILE '.local\bin\claude.exe' }
        Set-Location -LiteralPath FOLDER
        & $exe OPTIONS --settings '{\"disableAllHooks\":true}'
        """#

    static func arguments(
        for step: SessionLaunch.PersonStep, settle: String = settleSeconds, moveWaits: String = moveWaits, command: [String]
    ) -> [String] {
        ["-f", "-c", script, "kb-accept", settle, moveWaits, step.yesText] + command
    }

    static func macCommand(for step: SessionLaunch.PersonStep, folder: String, claudePath: String) -> [String] {
        ["/bin/zsh", "-l", "-c", BackgroundSessions.macScript, "kb-accept", folder, claudePath] + step.claudeArguments + claudeOptions
    }

    static func windowsCommand(for step: SessionLaunch.PersonStep, folder: String, bridge: BridgeConfig) -> [String] {
        let script =
            windowsScript
            .replacingOccurrences(of: " OPTIONS", with: step.claudeArguments.map { " \($0)" }.joined())
            .replacingOccurrences(of: "FOLDER", with: PowerShell.singleQuoted(folder))
        return [
            bridge.sshPath, "-tt", "-o", "BatchMode=yes", "-o", "ConnectTimeout=\(bridge.connectTimeoutSeconds)", bridge.windowsHost,
            "powershell -NoProfile -EncodedCommand \(PowerShell.encode(script))",
        ]
    }

    static func outcome(_ result: CommandResult) -> Outcome {
        if result.timedOut { return .failed(-1) }
        switch result.exitCode {
        case 0: return .accepted
        case notAcceptedCode: return .notAccepted
        case noPromptCode: return .noPrompt
        case closedEarlyCode, closedLateCode: return .closed
        default: return .failed(result.exitCode)
        }
    }
}

extension BackgroundSessions {
    public func accept(_ step: SessionLaunch.PersonStep, in folder: String) async -> AutoAccept.Outcome {
        guard folderProblem(folder) == nil else { return .invalid }
        let command: [String]
        switch device {
        case .mac: command = AutoAccept.macCommand(for: step, folder: folder, claudePath: config.macClaudePath)
        case .windows: command = AutoAccept.windowsCommand(for: step, folder: folder, bridge: bridge.config)
        }
        let result = await bridge.runner.run(AutoAccept.shellPath, AutoAccept.arguments(for: step, command: command), timeout: AutoAccept.timeout)
        return AutoAccept.outcome(result)
    }
}
