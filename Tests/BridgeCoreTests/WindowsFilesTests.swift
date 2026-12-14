import CryptoKit
import Foundation
import Synchronization
import Testing
@testable import BridgeCore

final class FakeWindowsDisk: CommandRunner {
    let home: String
    private let calls = Mutex<[[String]]>([])
    private let tamper = Mutex<Bool>(false)
    private let offline = Mutex<Bool>(false)

    init() throws {
        home = NSTemporaryDirectory() + "kb-windisk-\(UUID().uuidString)"
        try FileManager.default.createDirectory(atPath: home, withIntermediateDirectories: true)
    }

    deinit { try? FileManager.default.removeItem(atPath: home) }

    var recorded: [[String]] { calls.withLock { $0 } }
    func tamperNextCopy() { tamper.withLock { $0 = true } }
    func goOffline() { offline.withLock { $0 = true } }

    func path(_ relative: String) -> String { "\(home)/\(relative)" }

    func run(
        _ executable: String, _ arguments: [String], stdin: Data?, timeout: Duration,
        onLine: (@Sendable (String) -> Void)?
    ) async -> CommandResult {
        calls.withLock { $0.append([executable] + arguments) }
        if offline.withLock({ $0 }) { return CommandResult(exitCode: 255, stderr: "ssh: connect to host windows port 22: Operation timed out") }
        if executable.hasSuffix("/scp") { return copy(arguments.suffix(2).map { $0 }) }
        guard arguments.last == WindowsFiles.command, let stdin,
            let line = String(data: stdin, encoding: .utf8)?.trimmingCharacters(in: .whitespacesAndNewlines),
            let json = Data(base64Encoded: line), let job = try? JSONDecoder().decode([String: String].self, from: json)
        else { return CommandResult(exitCode: 2, stderr: "pedido estranho") }
        return perform(job)
    }

    func copy(_ ends: [String]) -> CommandResult {
        guard ends.count == 2 else { return CommandResult(exitCode: 1) }
        let resolve: (String) -> String = { $0.hasPrefix("windows:") ? self.path(String($0.dropFirst("windows:".count))) : $0 }
        let from = resolve(ends[0]), to = resolve(ends[1])
        guard var data = FileManager.default.contents(atPath: from) else { return CommandResult(exitCode: 1, stderr: "scp: \(ends[0]): No such file") }
        if tamper.withLock({ was in
            defer { was = false }; return was
        }), !data.isEmpty {
            data[0] ^= 0xff
        }
        return FileManager.default.createFile(atPath: to, contents: data)
            ? CommandResult(exitCode: 0) : CommandResult(exitCode: 1, stderr: "scp: \(ends[1]): No such file or directory")
    }

    func perform(_ job: [String: String]) -> CommandResult {
        let fm = FileManager.default
        guard let rel = job["path"] else { return CommandResult(exitCode: 2) }
        let p = path(rel)
        switch job["op"] {
        case "info":
            guard let data = fm.contents(atPath: p) else { return CommandResult(exitCode: 0, stdout: "state=none\r\n") }
            return CommandResult(exitCode: 0, stdout: "state=file\r\nsha=\(Self.sha(data).uppercased())\r\nsize=\(data.count)\r\n")
        case "folder":
            try? fm.createDirectory(atPath: (p as NSString).deletingLastPathComponent, withIntermediateDirectories: true)
            return CommandResult(exitCode: 0)
        case "place":
            guard let tmpRel = job["tmp"], let data = fm.contents(atPath: path(tmpRel)) else { return CommandResult(exitCode: 8) }
            if Self.sha(data) != job["sha"] {
                try? fm.removeItem(atPath: path(tmpRel))
                return CommandResult(exitCode: 6)
            }
            if fm.fileExists(atPath: p), job["replace"] != "1" {
                try? fm.removeItem(atPath: path(tmpRel))
                return CommandResult(exitCode: 5)
            }
            try? fm.removeItem(atPath: p)
            try? fm.moveItem(atPath: path(tmpRel), toPath: p)
            return CommandResult(exitCode: 0, stdout: "sha=\(Self.sha(data).uppercased())\r\n")
        case "remove", "removeFolder":
            try? fm.removeItem(atPath: p)
            return CommandResult(exitCode: fm.fileExists(atPath: p) ? 7 : 0)
        default:
            return CommandResult(exitCode: 2)
        }
    }

    static func sha(_ data: Data) -> String { SHA256.hash(data: data).map { String(format: "%02x", $0) }.joined() }
}

struct WindowsFilesTests {
    static func bytes(_ count: Int) -> Data {
        var data = Data((0..<count).map { UInt8(truncatingIfNeeded: $0 &* 31 &+ 7) })
        data.append(contentsOf: Array("linha\r\noutra\n".utf8))
        return data
    }

    func files(_ disk: FakeWindowsDisk) -> WindowsFiles { WindowsFiles(bridge: WindowsBridge(runner: disk)) }

    func scratch() throws -> String {
        let dir = NSTemporaryDirectory() + "kb-winfiles-mac-\(UUID().uuidString)"
        try FileManager.default.createDirectory(atPath: dir, withIntermediateDirectories: true)
        return dir
    }

    @Test func aFileGoesToTheMacByteForByteAndOnlyAfterItsHashMatches() async throws {
        let disk = try FakeWindowsDisk()
        let mac = try scratch()
        defer { try? FileManager.default.removeItem(atPath: mac) }
        let data = Self.bytes(3 << 20)
        let rel = ".claude/projects/C--Users-dev-code-side-project/4c86d518-b982-4015-a022-6f47f914e501.jsonl"
        try FileManager.default.createDirectory(atPath: (disk.path(rel) as NSString).deletingLastPathComponent, withIntermediateDirectories: true)
        #expect(FileManager.default.createFile(atPath: disk.path(rel), contents: data))

        let got = try await files(disk).download(rel, to: "\(mac)/projects/x.jsonl", replace: false).get()
        #expect(got == WindowsFiles.RemoteFile(sha256: FakeWindowsDisk.sha(data), size: data.count))
        #expect(FileManager.default.contents(atPath: "\(mac)/projects/x.jsonl") == data)
        let mode = try FileManager.default.attributesOfItem(atPath: "\(mac)/projects/x.jsonl")[.posixPermissions] as? Int
        #expect(mode == 0o600)
        #expect(FileManager.default.fileExists(atPath: disk.path(rel)))
        let leftovers = try FileManager.default.contentsOfDirectory(atPath: "\(mac)/projects").filter { $0.contains(".kb-") }
        #expect(leftovers.isEmpty)
    }

    @Test func aCopyThatArrivesChangedIsThrownAwayOnTheMac() async throws {
        let disk = try FakeWindowsDisk()
        let mac = try scratch()
        defer { try? FileManager.default.removeItem(atPath: mac) }
        #expect(FileManager.default.createFile(atPath: disk.path("a.jsonl"), contents: Self.bytes(4096)))
        disk.tamperNextCopy()
        let result = await files(disk).download("a.jsonl", to: "\(mac)/a.jsonl", replace: false)
        #expect(result == .failure(.changed("a.jsonl")))
        #expect(try FileManager.default.contentsOfDirectory(atPath: mac).isEmpty)
    }

    @Test func aDownloadNeverOverwritesOnTheMacUnlessAsked() async throws {
        let disk = try FakeWindowsDisk()
        let mac = try scratch()
        defer { try? FileManager.default.removeItem(atPath: mac) }
        let old = Self.bytes(1000)
        #expect(FileManager.default.createFile(atPath: disk.path("c.jsonl"), contents: Self.bytes(5000)))
        #expect(FileManager.default.createFile(atPath: "\(mac)/c.jsonl", contents: old))

        #expect(await files(disk).download("c.jsonl", to: "\(mac)/c.jsonl", replace: false) == .failure(.exists("\(mac)/c.jsonl")))
        #expect(FileManager.default.contents(atPath: "\(mac)/c.jsonl") == old)
        #expect(try FileManager.default.contentsOfDirectory(atPath: mac) == ["c.jsonl"])

        #expect(try await files(disk).download("c.jsonl", to: "\(mac)/c.jsonl", replace: true).get() != nil)
        #expect(FileManager.default.contents(atPath: "\(mac)/c.jsonl") == Self.bytes(5000))
    }

    @Test func anUploadNeedsAnAbsoluteMacPath() async throws {
        let disk = try FakeWindowsDisk()
        #expect(await files(disk).upload("host:file", to: "a.jsonl", replace: false) == .failed("Caminho do Mac inválido: host:file"))
        #expect(disk.recorded.isEmpty)
    }

    @Test func aMissingFileIsNilNotAnError() async throws {
        let disk = try FakeWindowsDisk()
        let mac = try scratch()
        defer { try? FileManager.default.removeItem(atPath: mac) }
        #expect(try await files(disk).download(".kiwi/cursors/kb-teste/b1", to: "\(mac)/b1", replace: false).get() == nil)
        #expect(try await files(disk).info(".kiwi/cursors/kb-teste/b1").get() == nil)
    }

    @Test func aFileGoesToWindowsThroughATemporaryNameAndIsCheckedThere() async throws {
        let disk = try FakeWindowsDisk()
        let mac = try scratch()
        defer { try? FileManager.default.removeItem(atPath: mac) }
        let data = Self.bytes(2 << 20)
        #expect(FileManager.default.createFile(atPath: "\(mac)/b.jsonl", contents: data))
        let rel = ".claude/projects/C--Users-dev-code-side-project/b.jsonl"

        #expect(await files(disk).upload("\(mac)/b.jsonl", to: rel, replace: false) == nil)
        #expect(FileManager.default.contents(atPath: disk.path(rel)) == data)
        let folder = (disk.path(rel) as NSString).deletingLastPathComponent
        #expect(try FileManager.default.contentsOfDirectory(atPath: folder) == ["b.jsonl"])
        let copies = disk.recorded.filter { $0[0].hasSuffix("/scp") }
        #expect(copies.count == 1)
        #expect(copies.first?.last?.hasPrefix("windows:\(rel).kb-") == true)
        #expect(FileManager.default.fileExists(atPath: "\(mac)/b.jsonl"))
    }

    @Test func anUploadNeverOverwritesUnlessAsked() async throws {
        let disk = try FakeWindowsDisk()
        let mac = try scratch()
        defer { try? FileManager.default.removeItem(atPath: mac) }
        #expect(FileManager.default.createFile(atPath: disk.path("key.json"), contents: Data("old".utf8)))
        #expect(FileManager.default.createFile(atPath: "\(mac)/key.json", contents: Data("new".utf8)))

        #expect(await files(disk).upload("\(mac)/key.json", to: "key.json", replace: false) == .exists("key.json"))
        #expect(FileManager.default.contents(atPath: disk.path("key.json")) == Data("old".utf8))
        #expect(try FileManager.default.contentsOfDirectory(atPath: disk.home) == ["key.json"])

        #expect(await files(disk).upload("\(mac)/key.json", to: "key.json", replace: true) == nil)
        #expect(FileManager.default.contents(atPath: disk.path("key.json")) == Data("new".utf8))
    }

    @Test func anUploadThatArrivesChangedLeavesNothingOnWindows() async throws {
        let disk = try FakeWindowsDisk()
        let mac = try scratch()
        defer { try? FileManager.default.removeItem(atPath: mac) }
        #expect(FileManager.default.createFile(atPath: "\(mac)/c.bundle", contents: Self.bytes(8192)))
        disk.tamperNextCopy()
        #expect(await files(disk).upload("\(mac)/c.bundle", to: ".kiwibridge/c.bundle", replace: false) == .changed(".kiwibridge/c.bundle"))
        #expect(try FileManager.default.contentsOfDirectory(atPath: disk.path(".kiwibridge")).isEmpty)
    }

    @Test func removingIsConfirmedAndAJobFolderGoesWhole() async throws {
        let disk = try FakeWindowsDisk()
        try FileManager.default.createDirectory(atPath: disk.path(".claude/jobs/4c86d518/tmp"), withIntermediateDirectories: true)
        #expect(FileManager.default.createFile(atPath: disk.path(".claude/jobs/4c86d518/state.json"), contents: Data("{}".utf8)))
        #expect(FileManager.default.createFile(atPath: disk.path("gone.txt"), contents: Data("x".utf8)))

        #expect(await files(disk).remove("gone.txt") == nil)
        #expect(!FileManager.default.fileExists(atPath: disk.path("gone.txt")))
        #expect(await files(disk).removeJob("4c86d518") == nil)
        #expect(!FileManager.default.fileExists(atPath: disk.path(".claude/jobs/4c86d518")))
        #expect(FileManager.default.fileExists(atPath: disk.path(".claude/jobs")))
        #expect(await files(disk).removeJob("../projects") == .invalidPath("../projects"))
    }

    @Test(arguments: [
        "", "/etc/passwd", "C:/Windows", "a/../b", "./a", "a//b", "-rf", "a/-x", "a b", "a\\b", "a;b", "a*", "a?", "a[1]", "$HOME/a", "a\"b", "a\nb", "~/x",
        "a/~/b", "~", "a/~x",
    ])
    func pathsThatCouldLeaveTheProfileOrConfuseScpAreRefused(path: String) async throws {
        let disk = try FakeWindowsDisk()
        #expect(await files(disk).remove(path) == .invalidPath(path))
        #expect(disk.recorded.isEmpty)
    }

    @Test func realPathsFromTheCrossingAreAccepted() {
        for path in [
            ".claude/projects/C--Users-dev-code-side-project/4c86d518-b982-4015-a022-6f47f914e501.jsonl",
            ".kiwi/identities/0123456789abcdef0123456789abcdef/b1.json",
            ".kiwi/cursors/kb-teste/b1.seen",
            ".kiwi/cursors/kb-teste/b~40~x",
            ".kiwibridge/tmp/T1810.bundle",
        ] {
            #expect(WindowsFiles.isValid(path), "\(path)")
        }
    }

    @Test func anOfflineWindowsSaysSo() async throws {
        let disk = try FakeWindowsDisk()
        disk.goOffline()
        #expect(await files(disk).info("a.jsonl") == .failure(.unreachable))
    }

    @Test func theExitCodeSurvivesTheShellThatSshOpensOnWindows() {
        let line = PowerShell.commandLine("exit 5")
        #expect(
            line
                == "powershell -NoProfile -NonInteractive -OutputFormat Text -EncodedCommand \(PowerShell.encode("exit 5")); if ($LASTEXITCODE -eq 255) { exit 254 }; exit $LASTEXITCODE"
        )
        #expect(WindowsFiles.command.hasSuffix("; if ($LASTEXITCODE -eq 255) { exit 254 }; exit $LASTEXITCODE"))
        #expect(BackgroundSessions.windowsCommand.hasSuffix("; if ($LASTEXITCODE -eq 255) { exit 254 }; exit $LASTEXITCODE"))
    }

    @Test func a255FromWindowsIsNotMistakenForSshFailing() {
        #expect(WindowsFiles.problem(CommandResult(exitCode: 254), path: "a") == .failed("O Windows saiu com erro 254"))
        #expect(WindowsFiles.problem(CommandResult(exitCode: 255), path: "a") == .unreachable)
    }

    @Test func theScriptReadsAndWritesBytesNeverText() {
        let script = WindowsFiles.script
        for textCmdlet in ["Get-Content", "Set-Content", "Out-File", "Add-Content"] {
            #expect(!script.contains(textCmdlet), "\(textCmdlet)")
        }
        #expect(script.contains("Get-FileHash -LiteralPath"))
        #expect(!script.contains("-Path $p"))
    }
}
