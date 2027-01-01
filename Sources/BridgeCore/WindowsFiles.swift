import CryptoKit
import Foundation

public struct WindowsFiles: Sendable {
    public struct RemoteFile: Sendable, Equatable {
        public var sha256: String
        public var size: Int

        public init(sha256: String, size: Int) {
            self.sha256 = sha256
            self.size = size
        }
    }

    public enum Problem: Error, Sendable, Equatable, CustomStringConvertible {
        case invalidPath(String)
        case unreachable
        case timedOut
        case exists(String)
        case missing(String)
        case changed(String)
        case failed(String)

        public var description: String {
            switch self {
            case .invalidPath(let path): Words.WindowsFiles.invalidPath(path: path)
            case .unreachable: Words.WindowsFiles.noAnswer
            case .timedOut: Words.WindowsFiles.tooLong
            case .exists(let path): Words.WindowsFiles.exists(path: path)
            case .missing(let path): Words.WindowsFiles.missing(path: path)
            case .changed(let path): Words.WindowsFiles.changed(path: path)
            case .failed(let why): why
            }
        }
    }

    let bridge: WindowsBridge
    var timeout: Duration = .seconds(30)
    var copyTimeout: Duration = .seconds(600)

    public init(bridge: WindowsBridge) {
        self.bridge = bridge
    }

    static let alreadyThere: Int32 = 5
    static let hashDiffers: Int32 = 6
    static let stillThere: Int32 = 7
    static let notThere: Int32 = 8

    public func info(_ path: String) async -> Result<RemoteFile?, Problem> {
        guard Self.isValid(path) else { return .failure(.invalidPath(path)) }
        let r = await script(["op": "info", "path": path])
        if let problem = Self.problem(r, path: path) { return .failure(problem) }
        let fields = PowerShell.keyValues(r.stdout)
        if fields["state"] == "none" { return .success(nil) }
        guard fields["state"] == "file", let sha = fields["sha"].map({ $0.lowercased() }), Self.isSHA256(sha),
            let size = fields["size"].flatMap(Int.init), size >= 0
        else { return .failure(.failed(Words.WindowsFiles.unknownAnswer)) }
        return .success(RemoteFile(sha256: sha, size: size))
    }

    public func download(_ path: String, to local: String, replace: Bool) async -> Result<RemoteFile?, Problem> {
        guard Self.isValid(path) else { return .failure(.invalidPath(path)) }
        guard local.hasPrefix("/") else { return .failure(.failed(Words.WindowsFiles.invalidMacPath(path: local))) }
        let remote: RemoteFile
        switch await info(path) {
        case .failure(let problem): return .failure(problem)
        case .success(nil): return .success(nil)
        case .success(let found?): remote = found
        }
        let fm = FileManager.default
        let dir = (local as NSString).deletingLastPathComponent
        do {
            try fm.createDirectory(atPath: dir, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
        } catch {
            return .failure(.failed(Words.WindowsFiles.notCreated(path: dir, why: error.localizedDescription)))
        }
        let tmp = "\(local).kb-\(Self.tag())"
        let copied = await scp(from: "\(bridge.config.windowsHost):\(path)", to: tmp)
        if let problem = Self.problem(copied, path: path) {
            try? fm.removeItem(atPath: tmp)
            return .failure(problem)
        }
        guard Self.sha256(ofFile: tmp) == remote.sha256 else {
            try? fm.removeItem(atPath: tmp)
            return .failure(.changed(path))
        }
        guard chmod(tmp, 0o600) == 0, (replace ? rename(tmp, local) : renamex_np(tmp, local, UInt32(RENAME_EXCL))) == 0 else {
            let exists = errno == EEXIST
            let why = String(cString: strerror(errno))
            try? fm.removeItem(atPath: tmp)
            return .failure(exists ? .exists(local) : .failed(Words.WindowsFiles.notWritten(path: local, why: why)))
        }
        return .success(remote)
    }

    public func upload(_ local: String, to path: String, replace: Bool) async -> Problem? {
        guard Self.isValid(path) else { return .invalidPath(path) }
        guard local.hasPrefix("/") else { return .failed(Words.WindowsFiles.invalidMacPath(path: local)) }
        guard let sha = Self.sha256(ofFile: local) else { return .missing(local) }
        let tmp = "\(path).kb-\(Self.tag())"
        let made = await script(["op": "folder", "path": path])
        if let problem = Self.problem(made, path: path) { return problem }
        let copied = await scp(from: local, to: "\(bridge.config.windowsHost):\(tmp)")
        if let problem = Self.problem(copied, path: path) {
            _ = await script(["op": "remove", "path": tmp])
            return problem
        }
        let placed = await script(["op": "place", "path": path, "tmp": tmp, "sha": sha, "replace": replace ? "1" : "0"])
        if let problem = Self.problem(placed, path: path) {
            _ = await script(["op": "remove", "path": tmp])
            return problem
        }
        return PowerShell.keyValues(placed.stdout)["sha"]?.lowercased() == sha ? nil : .changed(path)
    }

    public func remove(_ path: String) async -> Problem? {
        guard Self.isValid(path) else { return .invalidPath(path) }
        return Self.problem(await script(["op": "remove", "path": path]), path: path)
    }

    public func removeFolder(_ path: String) async -> Problem? {
        guard Self.isValid(path) else { return .invalidPath(path) }
        return Self.problem(await script(["op": "removeFolder", "path": path]), path: path)
    }

    public func removeJob(_ shortID: String) async -> Problem? {
        guard BackgroundSessions.isValidShortID(shortID) else { return .invalidPath(shortID) }
        return await removeFolder(".claude/jobs/\(shortID)")
    }

    func script(_ job: [String: String]) async -> CommandResult {
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.sortedKeys]
        guard let json = try? encoder.encode(job) else { return CommandResult(exitCode: -1, stderr: "não consegui montar o pedido pro Windows") }
        let path = job["path"].map { LogText.homeRelative($0, home: NSHomeDirectory()) } ?? ""
        return await BridgeLog.doing(.ponte, "arquivo no Windows: \(job["op"] ?? "?") \(path)") {
            await bridge.ssh(
                bridge.config.windowsHost, Self.command, stdin: Data((json.base64EncodedString() + "\n").utf8), timeout: timeout)
        }
    }

    func scp(from source: String, to destination: String) async -> CommandResult {
        guard bridge.config.road.isUsable else { return bridge.config.road.refusal }
        return await bridge.runner.run(
            bridge.config.scpPath,
            ["-q", "-o", "BatchMode=yes", "-o", "ConnectTimeout=\(bridge.config.connectTimeoutSeconds)", source, destination],
            timeout: copyTimeout)
    }

    static func problem(_ r: CommandResult, path: String) -> Problem? {
        if r.timedOut { return .timedOut }
        switch r.exitCode {
        case 0: return nil
        case WindowsBridge.sshConnectionFailed: return .unreachable
        case alreadyThere: return .exists(path)
        case hashDiffers: return .changed(path)
        case notThere: return .missing(path)
        case stillThere: return .failed(Words.WindowsFiles.notErased(path: path))
        default:
            let detail = WindowsBridge.firstLine(r.stderr) ?? WindowsBridge.firstLine(r.stdout)
            return .failed(Words.WindowsFiles.exited(code: "\(r.exitCode)") + (detail.map { ": \(String($0.prefix(200)))" } ?? ""))
        }
    }

    static func isValid(_ path: String) -> Bool {
        let parts = path.split(separator: "/", omittingEmptySubsequences: false)
        guard !path.isEmpty, path.count <= 400, !parts.isEmpty else { return false }
        return parts.allSatisfy { part in
            !part.isEmpty && part != "." && part != ".." && !part.hasPrefix("-") && !part.hasPrefix("~")
                && part.allSatisfy { $0.isASCII && ($0.isLetter || $0.isNumber || "._-~+@".contains($0)) }
        }
    }

    static func isSHA256(_ s: String) -> Bool {
        s.utf8.count == 64 && s.utf8.allSatisfy { (48...57).contains($0) || (97...102).contains($0) }
    }

    static func tag() -> String { String(UUID().uuidString.prefix(8)).lowercased() }

    static func sha256(ofFile path: String) -> String? {
        guard let handle = FileHandle(forReadingAtPath: path) else { return nil }
        defer { try? handle.close() }
        var hasher = SHA256()
        while true {
            let chunk: Data?
            do { chunk = try handle.read(upToCount: 1 << 20) } catch { return nil }
            guard let chunk, !chunk.isEmpty else { break }
            hasher.update(data: chunk)
        }
        return hasher.finalize().map { String(format: "%02x", $0) }.joined()
    }

    static let command = PowerShell.commandLine(script)

    static let script = """
        $ErrorActionPreference = 'Stop'
        $job = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String([Console]::In.ReadLine().Trim())) | ConvertFrom-Json
        function Full($rel) { Join-Path $env:USERPROFILE ($rel -replace '/', '\\') }
        function Hash($p) { (Get-FileHash -LiteralPath $p -Algorithm SHA256).Hash.ToLowerInvariant() }
        $p = Full $job.path
        switch ($job.op) {
          'info' {
            if (-not (Test-Path -LiteralPath $p -PathType Leaf)) { 'state=none'; exit 0 }
            'state=file'
            'sha=' + (Hash $p)
            'size=' + (Get-Item -LiteralPath $p).Length
          }
          'folder' {
            New-Item -ItemType Directory -Force -Path (Split-Path -Parent $p) | Out-Null
          }
          'place' {
            $t = Full $job.tmp
            if (-not (Test-Path -LiteralPath $t -PathType Leaf)) { exit 8 }
            if ((Hash $t) -ne $job.sha) { Remove-Item -LiteralPath $t -Force; exit 6 }
            if ((Test-Path -LiteralPath $p) -and $job.replace -ne '1') { Remove-Item -LiteralPath $t -Force; exit 5 }
            Move-Item -LiteralPath $t -Destination $p -Force
            'sha=' + (Hash $p)
          }
          'remove' {
            if (Test-Path -LiteralPath $p) { Remove-Item -LiteralPath $p -Force }
            if (Test-Path -LiteralPath $p) { exit 7 }
          }
          'removeFolder' {
            if (Test-Path -LiteralPath $p) { Remove-Item -LiteralPath $p -Recurse -Force }
            if (Test-Path -LiteralPath $p) { exit 7 }
          }
          default { [Console]::Error.WriteLine('pedido desconhecido'); exit 2 }
        }
        exit 0
        """
}
