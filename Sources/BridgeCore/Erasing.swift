import Foundation

public enum Erasing {
    public enum Told: Sendable, Equatable {
        case erased([String])
        case stayed([String])
    }

    static let limit = Duration.seconds(90)
    private static let withANote: Int32 = 6
    private static let stayed: Int32 = 7
    private static let rest = ["KiwiBridge.a-conferir", "KiwiBridge.apagando-"]

    public static func run(_ program: URL, runner: any CommandRunner = ProcessRunner()) async -> Told {
        let result = await runner.run("/usr/bin/env", HostTalk.spoken.map { "\($0)=\($1)" } + [program.path, "erase", "--yes"], timeout: limit)
        if result.timedOut { return .stayed([Words.EraseTold.notSure]) }
        let lines = result.stdout.split(whereSeparator: \.isNewline).map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }
        switch result.exitCode {
        case 0 where !lines.isEmpty, withANote where !lines.isEmpty: return .erased(lines)
        case stayed where !lines.isEmpty: return .stayed(lines)
        default: return .stayed([Words.EraseTold.notOpened])
        }
    }

    public static func hasRest(in data: URL) -> Bool {
        let names = (try? FileManager.default.contentsOfDirectory(atPath: data.path)) ?? []
        return names.contains { name in rest.contains { name.hasPrefix($0) } }
    }

    public static func endTheRest(_ program: URL, runner: any CommandRunner = ProcessRunner()) async {
        _ = await runner.run(program.path, ["erase", "--rest"], timeout: limit)
    }
}
