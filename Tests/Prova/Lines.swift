import Foundation
import TestSupport

struct ProofFailure: Error, CustomStringConvertible {
    var description: String
    init(_ description: String) { self.description = description }
}

func check(_ passed: Bool, _ otherwise: @autoclosure () -> String) throws {
    if !passed { throw ProofFailure(otherwise()) }
}

final class Lines {
    private(set) var failed = false
    private var all: Duration = .zero

    static func seconds(_ time: Duration) -> String {
        "\((Double(time.components.seconds) + Double(time.components.attoseconds) / 1e18).formatted(.number.precision(.fractionLength(1)).locale(Locale(identifier: "en_US")))) s"
    }

    func note(_ text: String) { print("       \(text)") }

    @discardableResult func step(_ what: String, when ready: Bool = true, _ work: () async throws -> Void) async -> Bool {
        guard ready else {
            print("não    \(what): dependia de um passo que falhou")
            return false
        }
        let (result, took) = await WallClock.time { () async -> Result<Void, any Error> in
            do { return .success(try await work()) } catch { return .failure(error) }
        }
        all += took
        switch result {
        case .success:
            print("ok     \(what) (\(Self.seconds(took)))")
            return true
        case .failure(let error):
            failed = true
            print("FALHOU \(what) (\(Self.seconds(took))): \(error)")
            return false
        }
    }

    func end() -> Bool {
        print("\(Self.seconds(all)) ao todo")
        return !failed
    }
}

func wait(_ limit: Duration, for what: String, or why: () -> String = { "" }, until done: () async throws -> Bool) async throws {
    var waited: Duration = .zero
    while true {
        let (isDone, took) = try await WallClock.time { try await done() }
        if isDone { return }
        waited += took + .milliseconds(500)
        try check(waited < limit, "esperei \(Lines.seconds(limit)) e não chegou a \(what)\(why())")
        try await Task.sleep(for: .milliseconds(500))
    }
}
