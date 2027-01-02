import Foundation

enum CodeBundle {
    static let longestHeader = 1 << 20
    static var refused: String { Words.OwnFailures.codeDamaged }

    static func pack(in bundle: Data) -> Data? {
        let start = bundle.prefix(longestHeader)
        guard start.starts(with: Data("# v2 git bundle\n".utf8)), let blank = start.range(of: Data("\n\n".utf8)) else { return nil }
        let pack = bundle[blank.upperBound...]
        return pack.starts(with: Data("PACK".utf8)) ? pack : nil
    }

    static func check(_ bundle: String, git: ([String], Data) async -> CommandResult) async -> CommandResult {
        guard let bytes = try? Data(contentsOf: URL(fileURLWithPath: bundle), options: .mappedIfSafe), let pack = pack(in: bytes) else {
            return CommandResult(exitCode: 1, stderr: refused)
        }
        let aside = URL(fileURLWithPath: "\(bundle).checked")
        defer { try? FileManager.default.removeItem(at: aside) }
        do {
            try? FileManager.default.removeItem(at: aside)
            try FileManager.default.createDirectory(at: aside, withIntermediateDirectories: false, attributes: [.posixPermissions: 0o700])
        } catch {
            BridgeLog.write(.error, .ponte, "não consegui conferir o pacote do código: \(error.localizedDescription)")
            return CommandResult(exitCode: 1, stderr: Words.OwnFailures.codeUnchecked)
        }
        return await git(["index-pack", "--stdin", "--fix-thin", "--fsck-objects", aside.appending(path: "code.pack").path], pack)
    }
}
