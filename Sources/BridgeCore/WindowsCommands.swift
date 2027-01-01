import Foundation

public struct WindowsCommands: Sendable {
    public enum Program: String, Sendable, Codable {
        case git
        case kiwi
    }

    let bridge: WindowsBridge
    var timeout: Duration = .seconds(60)
    var bundleTimeout: Duration = .seconds(600)

    public init(bridge: WindowsBridge) {
        self.bridge = bridge
    }

    static let programMissing: Int32 = 127
    static let folderMissing: Int32 = 126
    static let noBranch: Int32 = 4
    static let bundleFailed: Int32 = 5
    static let noChannel: Int32 = 3
    public static let notARepo: Int32 = 7
    public static let nothingNew: Int32 = 9

    public func run(_ program: Program, _ arguments: [String], in folder: String?, token: String? = nil, timeout: Duration? = nil) async
        -> CommandResult
    {
        struct Job: Encodable {
            var op = "run"
            var exe: String
            var argline: String
            var dir: String?
            var token: String?
        }
        if let folder, Self.folderProblem(folder) != nil { return CommandResult(exitCode: Self.folderMissing, stderr: "pasta inválida") }
        guard !arguments.contains(where: Self.hasControl) else { return CommandResult(exitCode: 2, stderr: "argumento inválido") }
        let job = Job(exe: program.rawValue, argline: BackgroundSessions.windowsCommandLine(arguments), dir: folder, token: token)
        let area: LogArea = program == .kiwi ? .assentos : .ponte
        return await BridgeLog.doing(area, LogText.command(program.rawValue, arguments, home: NSHomeDirectory()) + " no Windows") {
            await send(job, timeout: timeout ?? self.timeout)
        }
    }

    public func bundle(folder: String, branch: String, haves: [String], to path: String) async -> CommandResult {
        struct Job: Encodable {
            var op = "bundle"
            var dir: String
            var branch: String
            var haves: [String]
            var out: String
        }
        guard Self.folderProblem(folder) == nil, MacCrossingSide.isBranch(branch), haves.allSatisfy(MacCrossingSide.isSHA), WindowsFiles.isValid(path)
        else { return CommandResult(exitCode: 2, stderr: "pedido de bundle inválido") }
        return await BridgeLog.doing(.ponte, "git bundle \(branch) no Windows") {
            await send(Job(dir: folder, branch: branch, haves: Array(haves.prefix(50)), out: path), timeout: bundleTimeout)
        }
    }

    public func fetchBundle(folder: String, bundle path: String, branch: String, into ref: String) async -> CommandResult {
        struct Job: Encodable {
            var op = "fetch"
            var dir: String
            var bundle: String
            var branch: String
            var ref: String
        }
        guard Self.folderProblem(folder) == nil, MacCrossingSide.isBranch(branch), MacCrossingSide.isBranch(ref), ref.hasPrefix("refs/kiwibridge/"),
            WindowsFiles.isValid(path)
        else { return CommandResult(exitCode: 2, stderr: "pedido de fetch inválido") }
        return await BridgeLog.doing(.ponte, "git fetch do bundle \(branch) no Windows") {
            await send(Job(dir: folder, bundle: path, branch: branch, ref: ref), timeout: bundleTimeout)
        }
    }

    public func mirrorBundle(source: String, haves: [String], to path: String) async -> CommandResult {
        struct Job: Encodable {
            var op = "mirror"
            var src: String
            var haves: [String]
            var out: String
        }
        guard WindowsFiles.isValid(source), haves.allSatisfy(MacCrossingSide.isSHA), WindowsFiles.isValid(path)
        else { return CommandResult(exitCode: 2, stderr: "pedido de espelho inválido") }
        return await send(Job(src: source, haves: Array(haves.prefix(100)), out: path), timeout: bundleTimeout)
    }

    public static func mirrorBranches(_ output: String) -> [String: String] {
        var branches: [String: String] = [:]
        for line in PowerShell.lines(output) where line.hasPrefix("branch=") {
            let parts = line.dropFirst("branch=".count).split(separator: " ", omittingEmptySubsequences: true)
            guard parts.count == 2, parts[1].hasPrefix("refs/heads/") else { continue }
            let sha = String(parts[0])
            let name = String(parts[1].dropFirst("refs/heads/".count))
            guard MacCrossingSide.isSHA(sha), MacCrossingSide.isBranch(name) else { continue }
            branches[name] = sha
        }
        return branches
    }

    public func isRunning(pid: Int) async -> Bool? {
        struct Job: Encodable {
            var op = "alive"
            var pid: Int
        }
        guard pid > 1 else { return nil }
        let r = await send(Job(pid: pid), timeout: timeout)
        guard r.succeeded else { return nil }
        switch PowerShell.keyValues(r.stdout)["alive"] {
        case "1": return true
        case "0": return false
        default: return nil
        }
    }

    public func usedKiwi() async -> Bool? {
        struct Job: Encodable { var op = "identities" }
        let r = await send(Job(), timeout: timeout)
        guard r.succeeded else { return nil }
        switch PowerShell.keyValues(r.stdout)["identities"] {
        case "1": return true
        case "0": return false
        default: return nil
        }
    }

    public struct Channel: Sendable, Equatable {
        public var code: String
        public var roomId: String
    }

    public func channel(_ alias: String) async -> Result<Channel?, CrossingAgentProblem> {
        struct Job: Encodable {
            var op = "channel"
            var alias: String
        }
        guard CrossingAgent.isToken(alias) else { return .failure(CrossingAgentProblem(.windows, "o canal dele no Windows tem um nome inválido")) }
        let r = await send(Job(alias: alias), timeout: timeout)
        if r.exitCode == Self.noChannel { return .success(nil) }
        guard r.succeeded else {
            return .failure(CrossingAgentProblem(.windows, "não consegui ler o Channels do Windows (\(MacCrossingSide.why(r)))"))
        }
        let values = PowerShell.keyValues(r.stdout)
        guard let code = values["code"], let roomId = values["room"], CrossingAgent.isToken(code), CrossingAgent.isToken(roomId) else {
            return .failure(CrossingAgentProblem(.windows, "o canal dele no Windows está sem código ou sala"))
        }
        return .success(Channel(code: code, roomId: roomId))
    }

    public func alias(ofRoom room: String, or alias: String) async -> Result<String, CrossingAgentProblem> {
        struct Job: Encodable {
            var op = "alias"
            var room: String
            var alias: String
        }
        guard CrossingAgent.isToken(room), CrossingAgent.isName(alias) else {
            return .failure(CrossingAgentProblem(.windows, "o canal dele no Mac tem um nome ou uma sala inválida"))
        }
        let r = await send(Job(room: room, alias: alias), timeout: timeout)
        if r.exitCode == Self.noChannel { return .success(alias) }
        guard r.succeeded else {
            return .failure(CrossingAgentProblem(.windows, "não consegui ler o Channels do Windows (\(MacCrossingSide.why(r)))"))
        }
        let values = PowerShell.keyValues(r.stdout)
        if let known = values["known"] {
            guard CrossingAgent.isName(known) else { return .failure(CrossingAgentProblem(.windows, "o canal dele no Windows tem um nome inválido")) }
            return .success(known)
        }
        guard let taken = values["taken"] else {
            return .failure(CrossingAgentProblem(.windows, "o Channels do Windows respondeu num formato que não conheço"))
        }
        return .success(CrossingSeat.alias(of: room, or: alias, among: [alias: taken]))
    }

    func send<J: Encodable>(_ job: J, timeout: Duration) async -> CommandResult {
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.sortedKeys]
        guard let json = try? encoder.encode(job) else { return CommandResult(exitCode: -1, stderr: "não consegui montar o pedido pro Windows") }
        return await bridge.ssh(bridge.config.windowsHost, Self.command, stdin: Data((json.base64EncodedString() + "\n").utf8), timeout: timeout)
    }

    static func folderProblem(_ folder: String) -> String? {
        let chars = Array(folder)
        guard folder.count <= 1024, chars.count >= 3, chars[0].isASCII, chars[0].isLetter, chars[1] == ":", chars[2] == "\\",
            !folder.contains("\""), !hasControl(folder),
            !folder.split(whereSeparator: { $0 == "\\" || $0 == "/" }).contains("..")
        else { return "Pasta inválida no Windows: \(folder)" }
        return nil
    }

    static func hasControl(_ text: String) -> Bool {
        text.unicodeScalars.contains { $0.properties.generalCategory == .control }
    }

    static let command = PowerShell.commandLine(script)

    static let script = """
        $ErrorActionPreference = 'Stop'
        [Console]::OutputEncoding = [Text.Encoding]::UTF8
        $job = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String([Console]::In.ReadLine().Trim())) | ConvertFrom-Json
        function Find($name) {
          if ($name -eq 'kiwi') {
            $own = Join-Path $env:USERPROFILE '.kiwi\\bin\\kiwi.exe'
            if (Test-Path -LiteralPath $own -PathType Leaf) { return $own }
          }
          Get-Command "$name.exe" -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty Path
        }
        function Run($exe, $argline, $dir, $token, $from) {
          $psi = New-Object System.Diagnostics.ProcessStartInfo
          $psi.FileName = $exe
          $psi.Arguments = $argline
          $psi.WorkingDirectory = $dir
          $psi.UseShellExecute = $false
          $psi.RedirectStandardInput = $true
          $psi.RedirectStandardOutput = $true
          $psi.RedirectStandardError = $true
          $psi.StandardOutputEncoding = [Text.Encoding]::UTF8
          $psi.StandardErrorEncoding = [Text.Encoding]::UTF8
          $psi.EnvironmentVariables['GIT_TERMINAL_PROMPT'] = '0'
          if ($token) { $psi.EnvironmentVariables['KIWI_SEAT_TOKEN'] = $token }
          $p = [System.Diagnostics.Process]::Start($psi)
          $err = $p.StandardError.ReadToEndAsync()
          if ($from) { try { $from.CopyTo($p.StandardInput.BaseStream) } catch { } }
          try { $p.StandardInput.BaseStream.Close() } catch { }
          $out = $p.StandardOutput.ReadToEnd()
          $p.WaitForExit()
          @{ code = $p.ExitCode; out = $out; err = $err.Result }
        }
        function Check($git, $bundle, $dir) {
          $aside = "$bundle.checked"
          $in = [IO.File]::Open($bundle, 'Open', 'Read', 'Read')
          try {
            $start = New-Object byte[] ([int][Math]::Min(1048576, $in.Length))
            $got = 0
            while ($got -lt $start.Length) {
              $n = $in.Read($start, $got, $start.Length - $got)
              if ($n -le 0) { break }
              $got += $n
            }
            $text = [Text.Encoding]::GetEncoding(28591).GetString($start, 0, $got)
            $blank = $text.IndexOf("`n`n", [StringComparison]::Ordinal)
            if (-not $text.StartsWith("# v2 git bundle`n", [StringComparison]::Ordinal) -or $blank -lt 0 -or
              [string]::CompareOrdinal($text, $blank + 2, 'PACK', 0, 4) -ne 0) { return 'o pacote do código não é um que a Bridge faça' }
            if (Test-Path -LiteralPath $aside) { Remove-Item -LiteralPath $aside -Recurse -Force }
            New-Item -ItemType Directory -Path $aside | Out-Null
            [Console]::InputEncoding = New-Object Text.UTF8Encoding $false
            $null = $in.Seek($blank + 2, 'Begin')
            $r = Run $git "index-pack --stdin --fix-thin --fsck-objects `"$aside\\code.pack`"" $dir $null $in
            if ($r.code -ne 0) { return 'o git recusou o pacote do código: ' + $r.err }
          } catch { return "não consegui conferir o pacote do código: $_" } finally {
            $in.Close()
            if (Test-Path -LiteralPath $aside) { Remove-Item -LiteralPath $aside -Recurse -Force }
          }
        }
        $dir = $env:USERPROFILE
        if ($job.dir) {
          if (-not (Test-Path -LiteralPath $job.dir -PathType Container)) { [Console]::Error.WriteLine('pasta não existe'); exit 126 }
          $dir = $job.dir
        }
        switch ($job.op) {
          'run' {
            $exe = Find $job.exe
            if (-not $exe) { [Console]::Error.WriteLine("$($job.exe).exe não encontrado"); exit 127 }
            $r = Run $exe $job.argline $dir $job.token
            [Console]::Out.Write($r.out)
            [Console]::Error.Write($r.err)
            exit $r.code
          }
          'bundle' {
            $git = Find 'git'
            if (-not $git) { [Console]::Error.WriteLine('git.exe não encontrado'); exit 127 }
            $not = @()
            foreach ($h in $job.haves) {
              if ((Run $git "cat-file -e $h^{commit}" $dir $null).code -eq 0) { $not += "^$h" }
            }
            $tip = Run $git "rev-parse --verify refs/heads/$($job.branch)" $dir $null
            if ($tip.code -ne 0) { [Console]::Error.Write($tip.err); exit 4 }
            $out = Join-Path $env:USERPROFILE ($job.out -replace '/', '\\')
            New-Item -ItemType Directory -Force -Path (Split-Path -Parent $out) | Out-Null
            $r = Run $git ("bundle create `"$out`" refs/heads/$($job.branch) " + ($not -join ' ')) $dir $null
            [Console]::Error.Write($r.err)
            if ($r.code -ne 0) { exit 5 }
            'tip=' + $tip.out.Trim()
            'excluded=' + $not.Count
          }
          { $_ -in 'channel', 'alias' } {
            $path = Join-Path $env:USERPROFILE '.kiwi\\config.json'
            if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { exit 3 }
            try {
              Add-Type -AssemblyName System.Web.Extensions
              $json = New-Object System.Web.Script.Serialization.JavaScriptSerializer
              $json.MaxJsonLength = [int]::MaxValue
              $cfg = $json.DeserializeObject([IO.File]::ReadAllText($path, [Text.Encoding]::UTF8))
            } catch {
              [Console]::Error.WriteLine('config.json do kiwi ilegível')
              exit 6
            }
            if (-not ($cfg -is [Collections.IDictionary])) { [Console]::Error.WriteLine('config.json do kiwi ilegível'); exit 6 }
            $channels = $cfg['channels']
            if (-not ($channels -is [Collections.IDictionary])) { exit 3 }
            if ($job.op -eq 'alias') {
              foreach ($name in ($channels.Keys | Sort-Object)) {
                $c = $channels[$name]
                if ($c -is [Collections.IDictionary] -and $c['roomId'] -ceq $job.room) { 'known=' + $name; exit 0 }
              }
              if (-not $channels.ContainsKey($job.alias)) { exit 3 }
              $c = $channels[$job.alias]
              'taken=' + $(if ($c -is [Collections.IDictionary]) { $c['roomId'] } else { '?' })
              exit 0
            }
            if (-not $channels.ContainsKey($job.alias)) { exit 3 }
            $c = $channels[$job.alias]
            if (-not ($c -is [Collections.IDictionary])) { exit 3 }
            'code=' + $c['code']
            'room=' + $c['roomId']
          }
          'fetch' {
            $git = Find 'git'
            if (-not $git) { [Console]::Error.WriteLine('git.exe não encontrado'); exit 127 }
            $b = Join-Path $env:USERPROFILE ($job.bundle -replace '/', '\\')
            if (-not (Test-Path -LiteralPath $b -PathType Leaf)) { [Console]::Error.WriteLine('o pacote do código não está no Windows'); exit 8 }
            $why = Check $git $b $dir
            if ($why) { [Console]::Error.Write($why); exit 5 }
            $r = Run $git ("-c transfer.fsckObjects=true fetch --quiet --no-tags `"$b`" +refs/heads/$($job.branch):$($job.ref)") $dir $null
            [Console]::Error.Write($r.err)
            if ($r.code -ne 0) { exit 5 }
          }
          'mirror' {
            $git = Find 'git'
            if (-not $git) { [Console]::Error.WriteLine('git.exe não encontrado'); exit 127 }
            $src = Join-Path $env:USERPROFILE ($job.src -replace '/', '\\')
            if (-not (Test-Path -LiteralPath $src -PathType Container)) { [Console]::Error.WriteLine('a pasta do repo não existe no Windows'); exit 126 }
            $refs = Run $git 'for-each-ref "--format=%(objectname) %(refname)" refs/heads/' $src $null
            if ($refs.code -ne 0) { [Console]::Error.Write($refs.err); exit 7 }
            foreach ($line in ($refs.out -split "`n")) {
              $l = $line.Trim()
              if ($l) { [Console]::Out.WriteLine('branch=' + $l) }
            }
            $not = @()
            foreach ($h in $job.haves) {
              if ((Run $git "cat-file -e $h^{commit}" $src $null).code -eq 0) { $not += "^$h" }
            }
            $count = Run $git ('rev-list --count --branches ' + ($not -join ' ')) $src $null
            if ($count.code -ne 0) { [Console]::Error.Write($count.err); exit 5 }
            if ($count.out.Trim() -eq '0') { exit 9 }
            $out = Join-Path $env:USERPROFILE ($job.out -replace '/', '\\')
            New-Item -ItemType Directory -Force -Path (Split-Path -Parent $out) | Out-Null
            $r = Run $git ("bundle create `"$out`" --branches " + ($not -join ' ')) $src $null
            [Console]::Error.Write($r.err)
            if ($r.code -ne 0) { exit 5 }
          }
          'alive' {
            if (Get-Process -Id ([int]$job.pid) -ErrorAction SilentlyContinue) { 'alive=1' } else { 'alive=0' }
          }
          'identities' {
            $kept = Join-Path $env:USERPROFILE '.kiwi\\identities'
            if (Test-Path -LiteralPath $kept) { 'identities=1' } else { 'identities=0' }
          }
          default { [Console]::Error.WriteLine('pedido desconhecido'); exit 2 }
        }
        exit 0
        """
}
