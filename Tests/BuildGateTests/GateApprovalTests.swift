import BridgeCore
import Foundation
import KiwiBridgeGate
import Synchronization
import TestSupport
import Testing
@testable import BuildGate

final class WaitingFinger: Authenticator {
    private let state = Mutex<(asked: Int, closed: Bool)>((0, false))
    let says: AuthResult?

    init(says: AuthResult? = nil) { self.says = says }

    var asked: Int { state.withLock { $0.asked } }
    var closed: Bool { state.withLock { $0.closed } }

    func authenticate(reason: String, policy: AuthPolicy, timeout: Duration) async -> AuthResult {
        state.withLock { $0.asked += 1 }
        if let says { return says }
        while !Task.isCancelled { try? await Task.sleep(for: .milliseconds(5)) }
        state.withLock { $0.closed = true }
        return .denied(.canceledBySystem)
    }
}

@Suite struct GateApprovalTests {
    static func pending(_ builds: BuildApprovals) async -> PendingBuild? {
        let tries = Int(WallClock.slowRunner / .milliseconds(5))
        for _ in 0..<tries where builds.pending.isEmpty { try? await Task.sleep(for: .milliseconds(5)) }
        return builds.pending.first
    }

    @Test func aYesFromWindowsRunsTheBuildAndClosesTheTouchID() async throws {
        let finger = WaitingFinger()
        let builds = BuildApprovals()
        let h = try Harness(finger: finger, builds: builds)
        defer { h.cleanup() }
        let handled = Task { await h.service.handle(message(), in: channel) }
        let build = try #require(await Self.pending(builds))
        #expect(build.repo == "kiwinotes" && build.commit == sha && build.command == "test")
        #expect(build.from == "merry-dolphin" && build.channel == "kiwinotes" && build.task == "T12")
        #expect(build.until == now.addingTimeInterval(120))
        #expect(build.run == "swift test" && build.branch == nil && build.asked == now)
        #expect(build.subject == "Fix sync evil", "the subject goes out clean, without the bidi override")
        #expect(builds.answer(build.id, .approved))
        #expect(await handled.value == .built(passed: true))
        #expect(finger.asked == 1 && finger.closed)
        #expect(h.transport.replies.first?.text.hasPrefix("Aprovado pelo Windows. Rodando `swift test`") == true)
        #expect(h.executor.received.count == 1)
    }

    @Test func aNoFromWindowsRunsNothing() async throws {
        let finger = WaitingFinger()
        let builds = BuildApprovals()
        let h = try Harness(finger: finger, builds: builds)
        defer { h.cleanup() }
        let handled = Task { await h.service.handle(message(), in: channel) }
        let build = try #require(await Self.pending(builds))
        #expect(builds.answer(build.id, .denied))
        #expect(await handled.value == .refused("denied"))
        #expect(finger.closed)
        #expect(h.transport.replies.map(\.text) == ["Negado pelo Windows. Nada foi rodado."])
        #expect(h.executor.received.isEmpty)
    }

    @Test func theTouchIDFirstTakesTheRequestOffWindows() async throws {
        let builds = BuildApprovals()
        let h = try Harness(builds: builds)
        defer { h.cleanup() }
        #expect(await h.service.handle(message(), in: channel) == .built(passed: true))
        #expect(builds.pending.isEmpty)
        #expect(h.transport.replies.first?.text.hasPrefix("Aprovado no Mac.") == true)
    }

    @Test func aNoOnTheMacAlsoTakesTheRequestOffWindows() async throws {
        let builds = BuildApprovals()
        let h = try Harness(fingers: [.denied(.canceledByUser)], builds: builds)
        defer { h.cleanup() }
        #expect(await h.service.handle(message(), in: channel) == .refused("denied"))
        #expect(builds.pending.isEmpty)
        #expect(h.executor.received.isEmpty)
    }

    @Test func aTouchIDThatCannotAskLeavesWindowsToAnswer() async throws {
        let builds = BuildApprovals()
        let h = try Harness(finger: WaitingFinger(says: .denied(.unavailable("tampa fechada"))), builds: builds)
        defer { h.cleanup() }
        let handled = Task { await h.service.handle(message(), in: channel) }
        let build = try #require(await Self.pending(builds))
        #expect(builds.answer(build.id, .approved))
        #expect(await handled.value == .built(passed: true))
    }

    static func settled(_ arriving: [BuildGateService.Approval]) -> BuildGateService.Approval? {
        var settling = BuildGateService.Settling()
        return arriving.lazy.compactMap { settling.take($0) }.first
    }

    @Test func withNobodyAnsweringTheMacSaysWhyItsTouchIDCouldNotAsk() async {
        let timer = BuildGateService.Approval.finger(.denied(.timedOut))
        #expect(Self.settled([.finger(.denied(.lockedOut)), timer]) == .finger(.denied(.lockedOut)))
        #expect(Self.settled([timer]) == timer)
        #expect(Self.settled([.finger(.denied(.lockedOut)), .windows(.approved)]) == .windows(.approved))
        #expect(Self.settled([.finger(.denied(.notInteractive)), .windows(.denied)]) == .windows(.denied))
        #expect(Self.settled([.finger(.approved), .windows(.denied)]) == .finger(.approved))
        #expect(Self.settled([.windows(.denied), .finger(.approved)]) == .windows(.denied))
        let alone = await BuildGateService.approval(finger: { .denied(.lockedOut) }, windows: nil, timeout: .milliseconds(50))
        #expect(alone == .finger(.denied(.lockedOut)))
    }

    @Test func onlyAPersonDecidesOnTheMac() {
        let decide: [AuthResult] = [.approved, .denied(.canceledByUser), .denied(.failed), .denied(.timedOut)]
        let cannot: [AuthResult] = [
            .denied(.canceledBySystem), .denied(.lockedOut), .denied(.notInteractive), .denied(.unavailable("x")), .denied(.other("x")),
        ]
        #expect(decide.allSatisfy(BuildGateService.decides))
        #expect(!cannot.contains(where: BuildGateService.decides))
    }
}
