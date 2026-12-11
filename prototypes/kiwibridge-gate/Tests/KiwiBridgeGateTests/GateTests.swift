import Foundation
import Synchronization
import Testing
@testable import KiwiBridgeGate

/// Autenticador de mentira: devolve o resultado combinado e guarda o que recebeu.
final class FakeAuthenticator: Authenticator {
    struct Call: Sendable {
        let reason: String
        let policy: AuthPolicy
        let timeout: Duration
    }

    let result: AuthResult
    private let calls = Mutex<[Call]>([])

    init(_ result: AuthResult) { self.result = result }

    var received: [Call] { calls.withLock { $0 } }

    func authenticate(reason: String, policy: AuthPolicy, timeout: Duration) async -> AuthResult {
        calls.withLock { $0.append(Call(reason: reason, policy: policy, timeout: timeout)) }
        return result
    }
}

@Suite struct ArgumentParserTests {
    @Test func textArgument() throws {
        #expect(try ArgumentParser.parse(["repo kiwinotes · T12"]) == .run(Options(text: "repo kiwinotes · T12")))
    }

    @Test func unquotedWordsAreJoined() throws {
        #expect(try ArgumentParser.parse(["build", "kiwinotes"]) == .run(Options(text: "build kiwinotes")))
    }

    @Test func allOptions() throws {
        let command = try ArgumentParser.parse(["--timeout", "30", "--biometrics-only", "--json", "x"])
        #expect(command == .run(Options(text: "x", timeoutSeconds: 30, biometricsOnly: true, json: true)))
        #expect(try ArgumentParser.parse(["--timeout=45", "x"]) == .run(Options(text: "x", timeoutSeconds: 45)))
    }

    @Test func dashReadsStdin() throws {
        #expect(try ArgumentParser.parse(["-"]) == .run(Options(text: nil)))
    }

    @Test func doubleDashAllowsTextStartingWithDash() throws {
        #expect(try ArgumentParser.parse(["--", "--json"]) == .run(Options(text: "--json")))
    }

    @Test func help() throws {
        #expect(try ArgumentParser.parse(["-h"]) == .help)
        #expect(try ArgumentParser.parse(["x", "--help"]) == .help)
    }

    @Test(arguments: [
        [],
        ["--json"],
        ["--timeout"],
        ["--timeout", "0", "x"],
        ["--timeout", "601", "x"],
        ["--timeout", "abc", "x"],
        ["--nope", "x"],
        ["-", "x"],
    ])
    func usageErrors(arguments: [String]) {
        #expect(throws: UsageError.self) { try ArgumentParser.parse(arguments) }
    }
}

@Suite struct RequestTextTests {
    @Test func keepsNormalText() {
        let text = "repo: kiwinotes\nbranch: t12-fix\ncomando: xcodebuild -scheme KiwiNotes build"
        #expect(RequestText.sanitize(text) == text)
    }

    @Test func stripsBidiOverrideAndZeroWidth() {
        // U+202E inverte o texto na tela; U+200B não aparece. Os dois servem pra enganar.
        let sanitized = RequestText.sanitize("rm\u{202E}-rf\u{200B} /")
        #expect(!sanitized.unicodeScalars.contains { $0.value == 0x202E || $0.value == 0x200B })
        #expect(sanitized == "rm -rf /")
    }

    @Test func stripsControlCharactersAndEscapes() {
        #expect(RequestText.sanitize("a\u{1B}[31mb\u{0}c\td") == "a [31mb c d")
    }

    @Test func normalizesLineBreaksAndBlankLines() {
        #expect(RequestText.sanitize("\n\n  a  \r\n\r\n\r\n b\u{2028}c \n\n") == "a\n\nb c")
    }

    @Test func truncatesLongText() {
        let many = (1...50).map { "linha \($0)" }.joined(separator: "\n")
        let sanitized = RequestText.sanitize(many)
        #expect(sanitized.split(separator: "\n").count == RequestText.maxLines)
        #expect(sanitized.hasSuffix("…"))

        let wide = String(repeating: "x", count: 5_000)
        #expect(RequestText.sanitize(wide).count == RequestText.maxCharacters + 1)
    }

    @Test func emptyAfterCleaning() {
        #expect(RequestText.sanitize(" \u{200B}\n\t\n ") == "")
    }

    @Test func reasonStartsWithVerb() {
        #expect(RequestText.reason(for: "x") == "aprovar este pedido de build:\n\nx")
    }
}

@Suite struct GateTests {
    @Test func approvedExitsZero() async {
        let fake = FakeAuthenticator(.approved)
        let outcome = await Gate(authenticator: fake).run(arguments: ["repo kiwinotes"]) { nil }
        #expect(outcome == GateOutcome(exitCode: .approved, stdout: "aprovado\n", stderr: ""))
        #expect(fake.received.count == 1)
        #expect(fake.received.first?.reason == "aprovar este pedido de build:\n\nrepo kiwinotes")
        #expect(fake.received.first?.policy == .biometricsOrPassword)
        #expect(fake.received.first?.timeout == .seconds(120))
    }

    @Test(arguments: [
        Denial.canceledByUser, .failed, .timedOut, .canceledBySystem, .lockedOut,
        .notInteractive, .unavailable("sem sensor"), .other("x"),
    ])
    func everyDenialExitsOne(denial: Denial) async {
        let outcome = await Gate(authenticator: FakeAuthenticator(.denied(denial))).run(arguments: ["x"]) { nil }
        #expect(outcome.exitCode == .denied)
        #expect(outcome.stdout == "negado: \(denial.message)\n")
    }

    @Test func optionsReachAuthenticator() async {
        let fake = FakeAuthenticator(.approved)
        _ = await Gate(authenticator: fake).run(arguments: ["--biometrics-only", "--timeout", "7", "x"]) { nil }
        #expect(fake.received.first?.policy == .biometricsOnly)
        #expect(fake.received.first?.timeout == .seconds(7))
    }

    @Test func readsStdin() async {
        let fake = FakeAuthenticator(.approved)
        let outcome = await Gate(authenticator: fake).run(arguments: ["-"]) { "do stdin\n" }
        #expect(outcome.exitCode == .approved)
        #expect(fake.received.first?.reason.hasSuffix("do stdin") == true)
    }

    @Test func usageErrorNeverAsksTouchID() async {
        let fake = FakeAuthenticator(.approved)
        let outcome = await Gate(authenticator: fake).run(arguments: []) { nil }
        #expect(outcome.exitCode == .usage)
        #expect(outcome.stderr.contains("falta o texto do pedido"))
        #expect(fake.received.isEmpty)
    }

    @Test func emptyTextNeverAsksTouchID() async {
        let fake = FakeAuthenticator(.approved)
        let outcome = await Gate(authenticator: fake).run(arguments: ["-"]) { "\u{200B}\n " }
        #expect(outcome.exitCode == .usage)
        #expect(fake.received.isEmpty)
    }

    @Test func unreadableStdinIsUsageError() async {
        let outcome = await Gate(authenticator: FakeAuthenticator(.approved)).run(arguments: ["-"]) { nil }
        #expect(outcome.exitCode == .usage)
    }

    @Test func helpExitsZeroWithoutTouchID() async {
        let fake = FakeAuthenticator(.approved)
        let outcome = await Gate(authenticator: fake).run(arguments: ["--help"]) { nil }
        #expect(outcome.exitCode == .approved)
        #expect(outcome.stdout.contains("uso: kiwibridge-gate"))
        #expect(fake.received.isEmpty)
    }

    @Test func jsonOutput() throws {
        let approved = Gate.outcome(for: .approved, json: true)
        #expect(approved.stdout == "{\"approved\":true,\"result\":\"approved\"}\n")

        let denied = Gate.outcome(for: .denied(.timedOut), json: true)
        let object = try #require(
            JSONSerialization.jsonObject(with: Data(denied.stdout.utf8)) as? [String: Any]
        )
        #expect(object["approved"] as? Bool == false)
        #expect(object["reason"] as? String == "timeout")
        #expect(denied.exitCode == .denied)
    }
}

@Suite struct LAErrorMappingTests {
    @Test func mapsCodes() {
        #expect(LocalAuthenticator.denial(for: .userCancel, detail: "") == .canceledByUser)
        #expect(LocalAuthenticator.denial(for: .userFallback, detail: "") == .canceledByUser)
        #expect(LocalAuthenticator.denial(for: .authenticationFailed, detail: "") == .failed)
        #expect(LocalAuthenticator.denial(for: .biometryLockout, detail: "") == .lockedOut)
        #expect(LocalAuthenticator.denial(for: .notInteractive, detail: "") == .notInteractive)
        #expect(LocalAuthenticator.denial(for: .biometryNotEnrolled, detail: "d") == .unavailable("d"))
    }
}
