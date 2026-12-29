import Foundation

extension EloConversation {
    public static let sessionsServed: [Elo.Action] = [.macPresets, .sessionStart, .sessionStop, .sessionMessage]

    func sessionsCheck(_ command: Elo.Command) async -> Result<Elo.Checked, Elo.Failure> {
        guard let sessions else { return .failure(.notServed) }
        return await sessions.check(command)
    }

    func sessionsAnswer(_ request: Elo.Request, approved: Elo.Checked?) async -> String {
        guard let sessions else { return EloOut.failure(request.id, .notServed) }
        if case .macPresets = request.command {
            return EloOut.ok(request.id, EloOut.Presets(presets: await sessions.presets().map { EloOut.Preset($0) }))
        }
        guard let approved else { return EloOut.failure(request.id, .noApproval) }
        switch await sessions.run(request.command, approved: approved) {
        case .success(let done): return EloOut.ok(request.id, done)
        case .failure(let failure): return EloOut.failure(request.id, failure)
        }
    }
}
