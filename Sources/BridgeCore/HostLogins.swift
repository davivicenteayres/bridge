import Foundation

public enum HostLogins {
    static let limit = Duration.seconds(30)

    private struct Told: Decodable {
        let logins: [String]
    }

    public static func read(_ line: String) -> [HostProvider]? {
        guard let told = try? JSONDecoder().decode(Told.self, from: Data(line.utf8)) else { return nil }
        let known = [HostProvider.github, .google].filter { told.logins.contains($0.rawValue) }
        return known.isEmpty ? nil : known
    }

    public static func ask(_ program: URL, runner: any CommandRunner = ProcessRunner()) -> AsyncStream<[HostProvider]> {
        AsyncStream { told in
            let asking = Task {
                _ = await runner.run(program.path, ["--logins"], timeout: limit) { line in
                    if let logins = read(line) { told.yield(logins) }
                }
                told.finish()
            }
            told.onTermination = { _ in asking.cancel() }
        }
    }
}
