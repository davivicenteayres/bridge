import CryptoKit
import Foundation

public struct WindowsParkedJournal: ParkedJournal {
    enum Remote: Equatable {
        case none
        case file(Data)
    }

    public static let place = "o diário de quem está estacionado no Windows"
    static let stillThere: Int32 = 7

    let bridge: WindowsBridge
    let legacy: ParkedSessionsStore?
    var timeout: Duration = .seconds(30)

    public init(bridge: WindowsBridge, legacy: ParkedSessionsStore? = nil) {
        self.bridge = bridge
        self.legacy = legacy
    }

    public func presence() async -> Bool? {
        let result = await script(["op": "exists"])
        guard Self.problem(result, reading: true) == nil else { return nil }
        switch PowerShell.keyValues(result.stdout)["state"] {
        case "file": return true
        case "none": return legacy?.exists == true
        default: return nil
        }
    }

    public func load() async throws(ParkedSessionsError) -> ParkedSessions? {
        switch await read() {
        case .failure(let problem):
            throw problem
        case .success(.file(let data)):
            guard let parked = ParkedSessions.decoded(data) else { throw .unreadable(Self.place) }
            return parked
        case .success(.none):
            guard let legacy, legacy.exists, let parked = try legacy.load() else { return nil }
            await migrate(parked, from: legacy)
            return parked
        }
    }

    public func save(_ parked: ParkedSessions) async throws(ParkedSessionsError) {
        guard let data = parked.encoded() else { throw .unwritable(Self.place) }
        if let problem = await write(data) { throw problem }
    }

    public func clear() async throws(ParkedSessionsError) {
        if let problem = Self.problem(await script(["op": "clear"]), reading: false) { throw problem }
        if let legacy { try legacy.clear() }
    }

    @discardableResult
    func migrate(_ parked: ParkedSessions, from legacy: ParkedSessionsStore) async -> Bool {
        guard let data = parked.encoded() else { return false }
        if let problem = await write(data) {
            BridgeLog.write(.error, .ponte, "O diário de quem está estacionado ficou no Mac: \(problem.description)")
            return false
        }
        guard case .success(.file(let back)) = await read(), ParkedSessions.decoded(back) == parked else {
            BridgeLog.write(.error, .ponte, "O diário de quem está estacionado ficou no Mac: a cópia no Windows não confere.")
            return false
        }
        do {
            try legacy.clear()
        } catch {
            // The copy on the Windows is already right; the Mac file only goes stale and is ignored while the Windows one exists.
            BridgeLog.write(.error, .ponte, "O diário de quem está estacionado já está no Windows, mas o do Mac não saiu: \(error.description)")
        }
        return true
    }

    func read() async -> Result<Remote, ParkedSessionsError> {
        let result = await script(["op": "read"])
        if let problem = Self.problem(result, reading: true) { return .failure(problem) }
        let fields = PowerShell.keyValues(result.stdout)
        if fields["state"] == "none" { return .success(.none) }
        guard fields["state"] == "file", let body = fields["body"].flatMap({ Data(base64Encoded: $0) }) else {
            return .failure(.unreadable(Self.place))
        }
        return .success(.file(body))
    }

    func write(_ data: Data) async -> ParkedSessionsError? {
        let result = await script(["op": "write", "body": data.base64EncodedString()])
        if let problem = Self.problem(result, reading: false) { return problem }
        guard PowerShell.keyValues(result.stdout)["sha"]?.lowercased() == Self.sha256(data) else { return .unwritable(Self.place) }
        return nil
    }

    func script(_ job: [String: String]) async -> CommandResult {
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.sortedKeys]
        guard let json = try? encoder.encode(job) else { return CommandResult(exitCode: -1, stderr: "não consegui montar o pedido pro Windows") }
        return await BridgeLog.doing(.ponte, "diário de quem está estacionado no Windows: \(job["op"] ?? "?")") {
            await bridge.ssh(bridge.config.windowsHost, Self.command, stdin: Data((json.base64EncodedString() + "\n").utf8), timeout: timeout)
        }
    }

    static func problem(_ result: CommandResult, reading: Bool) -> ParkedSessionsError? {
        if result.timedOut { return .windowsSilent("passou do tempo") }
        switch result.exitCode {
        case 0: return nil
        case WindowsBridge.sshConnectionFailed: return .windowsSilent("sem conexão")
        case stillThere: return .unwritable(place)
        default:
            let detail = WindowsBridge.firstLine(result.stderr).map { ": \(String($0.prefix(200)))" } ?? ""
            return reading ? .unreadable(place + detail) : .unwritable(place + detail)
        }
    }

    static func sha256(_ data: Data) -> String {
        SHA256.hash(data: data).map { String(format: "%02x", $0) }.joined()
    }

    static let command = PowerShell.commandLine(script)

    static let script = """
        $ErrorActionPreference = 'Stop'
        $job = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String([Console]::In.ReadLine().Trim())) | ConvertFrom-Json
        if (-not $env:APPDATA) { [Console]::Error.WriteLine('sem APPDATA'); exit 3 }
        $dir = Join-Path $env:APPDATA 'KiwiBridge\\game-mode'
        $p = Join-Path $dir 'windows-parked.json'
        function Leftovers {
          Get-ChildItem -LiteralPath $dir -Force -File -ErrorAction SilentlyContinue |
            Where-Object { $_.Name -cmatch '^\\.windows-parked\\.json\\.[0-9a-f]{32}$' }
        }
        function Recover {
          if (Test-Path -LiteralPath $p -PathType Leaf) { return }
          $all = @(Leftovers | Sort-Object LastWriteTimeUtc -Descending)
          if ($all.Count -eq 0) { return }
          Move-Item -LiteralPath $all[0].FullName -Destination $p
          $all | Select-Object -Skip 1 | Remove-Item -Force
        }
        switch ($job.op) {
          'exists' {
            Recover
            if (Test-Path -LiteralPath $p -PathType Leaf) { 'state=file' } else { 'state=none' }
          }
          'read' {
            Recover
            if (-not (Test-Path -LiteralPath $p -PathType Leaf)) { 'state=none'; exit 0 }
            'state=file'
            'body=' + [Convert]::ToBase64String([IO.File]::ReadAllBytes($p))
          }
          'write' {
            $bytes = [Convert]::FromBase64String($job.body)
            New-Item -ItemType Directory -Force -Path $dir | Out-Null
            $sid = [Security.Principal.WindowsIdentity]::GetCurrent().User
            $sec = New-Object Security.AccessControl.FileSecurity
            $sec.SetOwner($sid)
            $sec.SetAccessRuleProtection($true, $false)
            $sec.AddAccessRule((New-Object Security.AccessControl.FileSystemAccessRule($sid, 'FullControl', 'Allow')))
            $t = Join-Path $dir ('.windows-parked.json.' + [Guid]::NewGuid().ToString('N'))
            $written = $false
            try {
              $f = New-Object IO.FileStream($t, [IO.FileMode]::CreateNew, [Security.AccessControl.FileSystemRights]::FullControl, [IO.FileShare]::None, 4096, [IO.FileOptions]::None, $sec)
              try { $f.Write($bytes, 0, $bytes.Length) } finally { $f.Close() }
              $written = $true
              Move-Item -LiteralPath $t -Destination $p -Force
            } catch {
              if ((Test-Path -LiteralPath $t) -and (-not $written -or (Test-Path -LiteralPath $p))) { Remove-Item -LiteralPath $t -Force }
              throw
            }
            'sha=' + (Get-FileHash -LiteralPath $p -Algorithm SHA256).Hash.ToLowerInvariant()
          }
          'clear' {
            if (Test-Path -LiteralPath $p) { Remove-Item -LiteralPath $p -Force }
            Leftovers | Remove-Item -Force
            if ((Test-Path -LiteralPath $p) -or (Leftovers)) { exit 7 }
          }
          default { [Console]::Error.WriteLine('pedido desconhecido'); exit 2 }
        }
        exit 0
        """
}

extension ParkedSessions {
    func encoded() -> Data? {
        let encoder = JSONEncoder()
        encoder.dateEncodingStrategy = .iso8601
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        return try? encoder.encode(self)
    }

    static func decoded(_ data: Data) -> ParkedSessions? {
        let decoder = JSONDecoder()
        decoder.dateDecodingStrategy = .iso8601
        guard let parked = try? decoder.decode(ParkedSessions.self, from: data), parked.version == currentVersion else { return nil }
        return parked
    }
}
