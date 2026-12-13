import Foundation

final class ScratchRepo: Sendable {

    static func script(_ name: String) -> String {
        URL(fileURLWithPath: #filePath).deletingLastPathComponent().appending(path: "../../scripts/\(name)").standardized.path
    }

    let dir: String

    private static let base = Task { try await ScratchRepo(building: NSTemporaryDirectory() + "kb-repo-base-\(UUID().uuidString)") }

    init() async throws {
        let base = try await Self.base.value
        dir = NSTemporaryDirectory() + "kb-repo-\(UUID().uuidString)"
        try FileManager.default.copyItem(atPath: base.dir, toPath: dir)
    }

    private init(building dir: String) async throws {
        self.dir = dir
        try FileManager.default.createDirectory(atPath: dir, withIntermediateDirectories: true)
        try await git("init", "-q", "-b", "main")
        try await commit("old history", file: "a")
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
    func run(_ exe: String, _ args: [String], env extra: [String: String] = [:]) async throws -> Ran {
        try await TestProcess.run(exe, args, in: dir, environment: ScratchRepo.env.merging(extra) { $1 })
    }

    @discardableResult
    func git(_ args: String...) async throws -> String {
        let r = try await run("/usr/bin/git", args)
        guard r.status == 0 else { throw NSError(domain: "git", code: Int(r.status), userInfo: [NSLocalizedDescriptionKey: r.err]) }
        return r.out.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    func commit(_ subject: String, file: String = "f", _ body: String...) async throws {
        let path = dir + "/" + file
        let old = (try? String(contentsOfFile: path, encoding: .utf8)) ?? ""
        try (old + subject + "\n").write(toFile: path, atomically: true, encoding: .utf8)
        try await git("add", file)
        try await run("/usr/bin/git", ["commit", "-q", "-m", subject] + body.flatMap { ["-m", $0] })
    }

    func head() async throws -> String { try await git("rev-parse", "HEAD") }
}
