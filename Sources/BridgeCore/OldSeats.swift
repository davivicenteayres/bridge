import Foundation

extension CrossingEngine {
    func giveOldSeatBack(_ r: CrossingRecord) async {
        for file in r.files where file.kind != .conversation && r.moved.contains(file.kind) {
            do { _ = try await ops.moveToWindows(file) } catch { note(r, error.description) }
        }
        guard let seat = r.agent.oldSeat, let token = r.seatToken else { return }
        let place = ParkedSeat(channel: seat.windowsAlias, handle: r.agent.handle, token: token)
        if let error = await ops.giveOldSeatBack(place, r.agent, on: .windows) { note(r, error.description) }
    }

    func giveOldMacSeatBack(_ r: CrossingRecord) async {
        guard let back = r.back else { return }
        for file in r.files + (back.joined?.files ?? []) where file.kind != .conversation && back.moved.contains(file.kind) {
            do { _ = try await ops.moveToMac(file) } catch { note(r, error.description) }
        }
        guard let seat = back.joined?.seat ?? r.agent.oldSeat, let token = back.macSeatToken else { return }
        let place = ParkedSeat(channel: seat.macAlias, handle: back.joined?.handle ?? r.agent.handle, token: token)
        if let error = await ops.giveOldSeatBack(place, r.agent, on: .mac) { note(r, error.description) }
    }

    private func note(_ r: CrossingRecord, _ why: String) {
        BridgeLog.write(.error, .ponte, "\(r.agent.handle) · o lugar de um diário antigo não voltou: \(why)")
    }
}

enum OldKiwi {
    static func find() -> String? {
        let home = FileManager.default.homeDirectoryForCurrentUser.path
        return ["\(home)/.kiwi/bin/kiwi", "/opt/homebrew/bin/kiwi", "/usr/local/bin/kiwi"]
            .first { FileManager.default.isExecutableFile(atPath: $0) }
    }
}
