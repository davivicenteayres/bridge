import Foundation

final class ScratchRepo {
    struct Run { var status: Int32; var out: String; var err: String }

    static func script(_ name: String) -> String {
        URL(fileURLWithPath: #filePath).deletingLastPathComponent().appending(path: "../../scripts/\(name)").standardized.path
    }

    let dir: String

    init() throws {
        dir = NSTemporaryDirectory() + "kb-repo-\(UUID().uuidString)"
        try FileManager.default.createDirectory(atPath: dir, withIntermediateDirectories: true)
        try git("init", "-q", "-b", "main")
        try commit("old history", file: "a")
    }

    deinit { try? FileManager.default.removeItem(atPath: dir) }

    static var env: [String: String] {
        var e = ProcessInfo.processInfo.environment
        e["GIT_CONFIG_GLOBAL"] = "/dev/null"
        e["GIT_CONFIG_NOSYSTEM"] = "1"
        e["GIT_AUTHOR_NAME"] = "Test"
        e["GIT_AUTHOR_EMAIL"] = "test@example.invalid"
        e["GIT_COMMITTER_NAME"] = "Test"
        e["GIT_COMMITTER_EMAIL"] = "test@example.invalid"
        e.removeValue(forKey: "AGENT_TRAILER_PERSON")
        return e
    }

    @discardableResult
    func run(_ exe: String, _ args: [String], env extra: [String: String] = [:]) throws -> Run {
        let p = Process()
        p.executableURL = URL(fileURLWithPath: exe)
        p.arguments = args
        p.currentDirectoryURL = URL(fileURLWithPath: dir)
        p.environment = ScratchRepo.env.merging(extra) { $1 }
        let out = Pipe(), err = Pipe()
        p.standardOutput = out
        p.standardError = err
        try p.run()
        let o = out.fileHandleForReading.readDataToEndOfFile()
        let e = err.fileHandleForReading.readDataToEndOfFile()
        p.waitUntilExit()
        return Run(status: p.terminationStatus, out: String(decoding: o, as: UTF8.self), err: String(decoding: e, as: UTF8.self))
    }

    @discardableResult
    func git(_ args: String...) throws -> String {
        let r = try run("/usr/bin/git", args)
        guard r.status == 0 else { throw NSError(domain: "git", code: Int(r.status), userInfo: [NSLocalizedDescriptionKey: r.err]) }
        return r.out.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    func commit(_ subject: String, file: String = "f", _ body: String...) throws {
        let path = dir + "/" + file
        let old = (try? String(contentsOfFile: path, encoding: .utf8)) ?? ""
        try (old + subject + "\n").write(toFile: path, atomically: true, encoding: .utf8)
        try git("add", file)
        try run("/usr/bin/git", ["commit", "-q", "-m", subject] + body.flatMap { ["-m", $0] })
    }

    func head() throws -> String { try git("rev-parse", "HEAD") }
}
