import CryptoKit
import Foundation

public struct SideFile: Sendable, Codable, Equatable {
    public var path: String
    public var size: Int
    public var sha: String
}

public struct SideTree: Sendable, Equatable {
    public var files: [SideFile] = []
    public var skipped: [String] = []
    var rootLength: Int?

    static let longestPath = 259
    static let longestFolder = 247

    func has(_ path: String) -> Bool { files.contains { $0.path.lowercased() == path.lowercased() } }

    func fits(_ path: String) -> Bool {
        guard let rootLength else { return true }
        let folder = (path as NSString).deletingLastPathComponent
        return rootLength + 1 + path.utf16.count <= Self.longestPath && rootLength + 1 + folder.utf16.count <= Self.longestFolder
    }

    func missing(from other: SideTree, replacing: Bool) -> [SideFile] {
        let there = Dictionary(other.files.map { ($0.path.lowercased(), $0.sha) }, uniquingKeysWith: { first, _ in first })
        return files.filter { file in
            guard other.fits(file.path) else { return false }
            guard let sha = there[file.path.lowercased()] else { return true }
            return replacing && sha != file.sha
        }
    }
}

enum SideFolder {
    struct Problem: Error, CustomStringConvertible {
        var description: String
    }

    static func isValid(_ path: String) -> Bool {
        guard !path.isEmpty, path.utf8.count <= 400 else { return false }
        return path.split(separator: "/", omittingEmptySubsequences: false).allSatisfy { part in
            !part.isEmpty && part != "." && part != ".." && !part.hasSuffix(".") && !part.hasSuffix(" ") && !isReserved(part)
                && part.unicodeScalars.allSatisfy { $0.value >= 32 && !"\\:*?\"<>|".unicodeScalars.contains($0) }
        }
    }

    static func isReserved(_ name: Substring) -> Bool {
        let base = name.prefix { $0 != "." }.uppercased()
        if ["CON", "PRN", "AUX", "NUL"].contains(base) { return true }
        return base.count == 4 && (base.hasPrefix("COM") || base.hasPrefix("LPT")) && base.last?.isNumber == true
    }

    static func kind(_ path: String) -> FileAttributeType? {
        (try? FileManager.default.attributesOfItem(atPath: path))?[.type] as? FileAttributeType
    }

    static func tree(_ root: String) throws -> SideTree {
        var found = SideTree()
        switch kind(root) {
        case nil: return found
        case .typeDirectory?: try walk(root, "", &found)
        default: found.skipped.append(".")
        }
        return found
    }

    private static func walk(_ root: String, _ inside: String, _ found: inout SideTree) throws {
        for name in try FileManager.default.contentsOfDirectory(atPath: "\(root)/\(inside)").sorted() {
            let path = inside.isEmpty ? name : "\(inside)/\(name)"
            let full = "\(root)/\(path)"
            switch kind(full) {
            case .typeDirectory? where isValid(path): try walk(root, path, &found)
            case .typeRegular? where isValid(path):
                guard let size = try FileManager.default.attributesOfItem(atPath: full)[.size] as? Int, let sha = WindowsFiles.sha256(ofFile: full)
                else { throw Problem(description: "não consegui ler \(path)") }
                found.files.append(SideFile(path: path, size: size, sha: sha))
            default: found.skipped.append(path)
            }
        }
    }

    static func pack(_ root: String, _ files: [SideFile], to archive: String) throws {
        let fm = FileManager.default
        try? fm.removeItem(atPath: archive)
        guard fm.createFile(atPath: archive, contents: nil, attributes: [.posixPermissions: 0o600]) else {
            throw Problem(description: "não consegui criar \(archive)")
        }
        let out = try FileHandle(forWritingTo: URL(filePath: archive))
        defer { try? out.close() }
        for file in files {
            let from = try FileHandle(forReadingFrom: URL(filePath: "\(root)/\(file.path)"))
            defer { try? from.close() }
            while let chunk = try from.read(upToCount: 1 << 20), !chunk.isEmpty { try out.write(contentsOf: chunk) }
        }
    }

    static func unpack(_ archive: String, _ files: [SideFile], into root: String) throws {
        let fm = FileManager.default
        guard files.allSatisfy({ isValid($0.path) && $0.size >= 0 }) else { throw Problem(description: "a lista dos resultados tem um caminho inválido") }
        let stage = "\(archive).d"
        try? fm.removeItem(atPath: stage)
        try fm.createDirectory(atPath: stage, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
        defer { try? fm.removeItem(atPath: stage) }
        let from = try FileHandle(forReadingFrom: URL(filePath: archive))
        defer { try? from.close() }
        for (i, file) in files.enumerated() {
            try split(from, file, to: "\(stage)/\(i)")
        }
        for (i, file) in files.enumerated() {
            let full = "\(root)/\(file.path)"
            try makeFolders(root, for: file.path)
            guard rename("\(stage)/\(i)", full) == 0 else {
                throw Problem(description: "não consegui gravar \(file.path): \(String(cString: strerror(errno)))")
            }
        }
    }

    private static func split(_ from: FileHandle, _ file: SideFile, to path: String) throws {
        guard FileManager.default.createFile(atPath: path, contents: nil, attributes: [.posixPermissions: 0o600]) else {
            throw Problem(description: "não consegui criar \(path)")
        }
        let out = try FileHandle(forWritingTo: URL(filePath: path))
        defer { try? out.close() }
        var hasher = SHA256()
        var left = file.size
        while left > 0, let chunk = try from.read(upToCount: min(left, 1 << 20)), !chunk.isEmpty {
            hasher.update(data: chunk)
            try out.write(contentsOf: chunk)
            left -= chunk.count
        }
        guard left == 0, hasher.finalize().map({ String(format: "%02x", $0) }).joined() == file.sha else {
            throw Problem(description: "\(file.path) chegou diferente do que saiu")
        }
    }

    private static func makeFolders(_ root: String, for path: String) throws {
        var folder = root
        for part in [""] + path.split(separator: "/").dropLast().map(String.init) {
            if !part.isEmpty { folder += "/\(part)" }
            switch kind(folder) {
            case nil:
                try FileManager.default.createDirectory(atPath: folder, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
            case .typeDirectory?: continue
            default: throw Problem(description: "\(folder) é um atalho ou um arquivo, e não uma pasta")
            }
        }
    }

    static func clear(_ root: String, _ files: [SideFile]) throws {
        guard kind(root) == .typeDirectory else { return }
        for file in files where isValid(file.path) {
            let full = "\(root)/\(file.path)"
            guard kind(full) == .typeRegular, WindowsFiles.sha256(ofFile: full) == file.sha else { continue }
            guard unlink(full) == 0 else { throw Problem(description: "não consegui apagar \(file.path)") }
        }
        try prune(root)
    }

    private static func prune(_ folder: String) throws {
        for name in try FileManager.default.contentsOfDirectory(atPath: folder) where kind("\(folder)/\(name)") == .typeDirectory {
            try prune("\(folder)/\(name)")
        }
        rmdir(folder)
    }
}

public struct WindowsSideFolder: Sendable {
    let files: WindowsFiles

    init(files: WindowsFiles) {
        var files = files
        files.timeout = .seconds(300)
        self.files = files
    }

    struct Job: Encodable {
        var op: String
        var path: String
        var archive: String?
        var files: [SideFile]?
    }

    static let linkInTheWay: Int32 = 9

    public func tree(_ folder: String) async -> Result<SideTree, WindowsFiles.Problem> {
        let r = await run(Job(op: "tree", path: folder))
        if let problem = Self.problem(r, folder) { return .failure(problem) }
        guard let tree = Self.parse(r.stdout) else { return .failure(.failed("O Windows respondeu num formato que não conheço.")) }
        return .success(tree)
    }

    public func pack(_ folder: String, _ list: [SideFile], to archive: String) async -> WindowsFiles.Problem? {
        Self.problem(await run(Job(op: "pack", path: folder, archive: archive, files: list)), folder)
    }

    public func unpack(_ archive: String, _ list: [SideFile], into folder: String) async -> WindowsFiles.Problem? {
        Self.problem(await run(Job(op: "unpack", path: folder, archive: archive, files: list)), folder)
    }

    public func clear(_ folder: String, _ list: [SideFile]) async -> WindowsFiles.Problem? {
        Self.problem(await run(Job(op: "clear", path: folder, files: list)), folder)
    }

    func run(_ job: Job) async -> CommandResult {
        guard WindowsFiles.isValid(job.path), job.archive.map(WindowsFiles.isValid) ?? true,
            (job.files ?? []).allSatisfy({ SideFolder.isValid($0.path) })
        else { return CommandResult(exitCode: -1, stderr: "caminho inválido pro Windows") }
        guard let json = try? JSONEncoder().encode(job) else { return CommandResult(exitCode: -1, stderr: "não consegui montar o pedido pro Windows") }
        return await BridgeLog.doing(.ponte, "resultados no Windows: \(job.op)") {
            await files.bridge.ssh(
                files.bridge.config.windowsHost, Self.command, stdin: Data((json.base64EncodedString() + "\n").utf8), timeout: files.timeout)
        }
    }

    static func problem(_ r: CommandResult, _ folder: String) -> WindowsFiles.Problem? {
        if !r.timedOut, r.exitCode == linkInTheWay { return .failed("Há um atalho no lugar de uma pasta dos resultados no Windows.") }
        return WindowsFiles.problem(r, path: folder)
    }

    static func parse(_ output: String) -> SideTree? {
        var tree = SideTree()
        for line in PowerShell.lines(output) {
            let words = line.split(separator: " ").map(String.init)
            if words.count == 2, words[0] == "root", let length = Int(words[1]) {
                tree.rootLength = length
                continue
            }
            guard let last = words.last, let data = Data(base64Encoded: last) else { return nil }
            let path = String(decoding: data, as: UTF8.self)
            if words.count == 4, words[0] == "file", let size = Int(words[2]), size >= 0, WindowsFiles.isSHA256(words[1]) {
                if SideFolder.isValid(path) { tree.files.append(SideFile(path: path, size: size, sha: words[1])) } else { tree.skipped.append(path) }
            } else if words.count == 2, words[0] == "skip" {
                tree.skipped.append(path)
            } else {
                return nil
            }
        }
        return tree
    }

    static let command = PowerShell.commandLine(script)

    static let script = #"""
        $ErrorActionPreference = 'Stop'
        $job = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String([Console]::In.ReadLine().Trim())) | ConvertFrom-Json
        function Full($rel) { Join-Path $env:USERPROFILE ($rel -replace '/', '\') }
        function Hash($p) { (Get-FileHash -LiteralPath $p -Algorithm SHA256).Hash.ToLowerInvariant() }
        function Is-Link($p) { ([IO.File]::GetAttributes($p) -band [IO.FileAttributes]::ReparsePoint) -ne 0 }
        function Coded($text) { [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($text)) }
        function Walk($dir, $rel) {
          foreach ($item in @(Get-ChildItem -LiteralPath $dir -Force)) {
            $name = if ($rel) { "$rel/$($item.Name)" } else { $item.Name }
            $long = $item.FullName.Length -gt 259 -or ($item.PSIsContainer -and $item.FullName.Length -gt 247)
            if ($long -or (Is-Link $item.FullName)) { 'skip ' + (Coded $name) }
            elseif ($item.PSIsContainer) { Walk $item.FullName $name }
            else { 'file ' + (Hash $item.FullName) + ' ' + $item.Length + ' ' + (Coded $name) }
          }
        }
        function Prune($dir) {
          foreach ($item in @(Get-ChildItem -LiteralPath $dir -Force)) {
            if ($item.PSIsContainer -and -not (Is-Link $item.FullName)) { Prune $item.FullName }
          }
          if (@(Get-ChildItem -LiteralPath $dir -Force).Count -eq 0) { [IO.Directory]::Delete($dir) }
        }
        function Ready($rel) {
          $dir = $root
          foreach ($part in @('') + @($rel -split '/' | Select-Object -SkipLast 1)) {
            if ($part) { $dir = Join-Path $dir $part }
            if (-not (Test-Path -LiteralPath $dir)) { [void][IO.Directory]::CreateDirectory($dir) }
            if ((Is-Link $dir) -or -not (Test-Path -LiteralPath $dir -PathType Container)) { return $false }
          }
          return $true
        }
        $root = Full $job.path
        $list = @($job.files | Where-Object { $_ })
        if ($job.archive) { $archive = Full $job.archive }
        $buffer = New-Object byte[] 1048576
        switch ($job.op) {
          'tree' {
            'root ' + $root.Length
            if (Test-Path -LiteralPath $root) {
              if ((Is-Link $root) -or -not (Test-Path -LiteralPath $root -PathType Container)) { 'skip ' + (Coded '.') } else { Walk $root '' }
            }
          }
          'pack' {
            [void][IO.Directory]::CreateDirectory((Split-Path -Parent $archive))
            $out = [IO.File]::Create($archive)
            try {
              foreach ($file in $list) {
                $from = [IO.File]::OpenRead((Join-Path $root ($file.path -replace '/', '\')))
                try { $from.CopyTo($out) } finally { $from.Dispose() }
              }
            } finally { $out.Dispose() }
          }
          'unpack' {
            $stage = "$archive.d"
            [void][IO.Directory]::CreateDirectory($stage)
            $code = 0
            $from = $null
            try {
              $from = [IO.File]::OpenRead($archive)
              for ($i = 0; $i -lt $list.Count; $i++) {
                $piece = Join-Path $stage "$i"
                $left = [long]$list[$i].size
                $out = [IO.File]::Create($piece)
                try {
                  while ($left -gt 0) {
                    $read = $from.Read($buffer, 0, [int][Math]::Min($left, $buffer.Length))
                    if ($read -le 0) { break }
                    $out.Write($buffer, 0, $read)
                    $left -= $read
                  }
                } finally { $out.Dispose() }
                if ($left -ne 0 -or (Hash $piece) -ne $list[$i].sha) { $code = 6; break }
              }
              if ($code -eq 0) {
                for ($i = 0; $i -lt $list.Count; $i++) {
                  if (-not (Ready $list[$i].path)) { $code = 9; break }
                  Move-Item -LiteralPath (Join-Path $stage "$i") -Destination (Join-Path $root ($list[$i].path -replace '/', '\')) -Force
                }
              }
            } finally {
              if ($from) { $from.Dispose() }
              foreach ($piece in [IO.Directory]::GetFiles($stage)) { [IO.File]::Delete($piece) }
              [IO.Directory]::Delete($stage)
            }
            exit $code
          }
          'clear' {
            if ((Test-Path -LiteralPath $root -PathType Container) -and -not (Is-Link $root)) {
              foreach ($file in $list) {
                $p = Join-Path $root ($file.path -replace '/', '\')
                if ((Test-Path -LiteralPath $p -PathType Leaf) -and -not (Is-Link $p) -and (Hash $p) -eq $file.sha) { Remove-Item -LiteralPath $p -Force }
              }
              Prune $root
            }
          }
          default { [Console]::Error.WriteLine('pedido desconhecido'); exit 2 }
        }
        exit 0
        """#
}
