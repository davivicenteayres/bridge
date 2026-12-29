import Foundation

extension NativeCrossingOps {
    enum SeatLookup: Equatable {
        case seats([ChannelSeat])
        case unknown(String)
    }

    static func joinedLate(_ handle: String) -> String {
        "O \(handle) acabou de entrar num canal do Channels. Espere a tela atualizar e tente de novo."
    }

    static func manyChannels(_ handle: String) -> String {
        "O \(handle) está em mais de um canal do Channels no Mac, e a Bridge só sabe levar um. Deixe ele em um só antes de mandar."
    }

    static func unknownChannel(_ handle: String) -> String {
        "Não achei no kiwi do Mac a sala do canal do \(handle), então não sei levar esse lugar pro Windows."
    }

    static func lostKiwi(on device: SessionDevice) -> String {
        "Não achei o kiwi do \(device.label), mas esse computador já usou o Channels. Se ele está sendo atualizado, espere um pouco e tente de novo."
    }

    static func unreadSeats(on device: SessionDevice, _ why: String) -> String {
        "Não consegui ler os assentos do \(device.label) (\(why)), então não sei se esse agente está num canal. Tente de novo daqui a pouco."
    }

    func seats(on device: SessionDevice) async -> SeatLookup {
        let r =
            device == .windows
            ? await windows.kiwi(ChannelSeats.arguments, in: nil, token: nil) : await macSide.local(macSide.mac.kiwi, ChannelSeats.arguments)
        if let listed = ChannelSeats.parse(r) { return .seats(listed.seats) }
        let missing =
            device == .windows
            ? r.exitCode == WindowsCommands.programMissing : !r.succeeded && !FileManager.default.fileExists(atPath: macSide.mac.kiwi)
        guard missing else { return .unknown(Self.unreadSeats(on: device, r.succeeded ? "formato que não conheço" : MacCrossingSide.why(r))) }
        switch device == .windows ? await windows.usedKiwi() : FileManager.default.fileExists(atPath: macSide.onMac(".kiwi/identities")) {
        case false?: return .seats([])
        case true?: return .unknown(Self.lostKiwi(on: device))
        case nil: return .unknown(Self.unreadSeats(on: device, "o Windows não respondeu"))
        }
    }

    public func seatProblem(_ a: CrossingAgent) async -> String? {
        switch await seats(on: .windows) {
        case .unknown(let why): why
        case .seats(let seats): seats.contains { $0.session == a.sessionID || ($0.running && $0.pid == a.pid) } ? Self.joinedLate(a.handle) : nil
        }
    }

    public func seatBoundOnWindows(_ a: CrossingAgent) async -> Bool {
        guard case .seats(let seats) = await seats(on: .windows) else { return false }
        return seats.contains { $0.handle == a.handle && $0.session == a.sessionID && !$0.stale }
    }

    public func joinedSeat(_ a: CrossingAgent) async throws(CrossingError) -> JoinedSeat? {
        let mine: [ChannelSeat]
        switch await seats(on: .mac) {
        case .unknown(let why): throw .refused(why, twin: false)
        case .seats(let seats): mine = seats.filter { $0.session == a.sessionID }
        }
        guard let first = mine.first else { return nil }
        guard mine.count == 1 else { throw .refused(Self.manyChannels(a.handle), twin: false) }
        guard let room = Self.room(first.channel, config: FileManager.default.contents(atPath: macSide.onMac(".kiwi/config.json"))) else {
            throw .refused(Self.unknownChannel(a.handle), twin: false)
        }
        let there: WindowsCommands.Channel?
        switch await windows.channel(first.channel) {
        case .failure(let problem): throw .refused("Não consegui olhar o canal no Windows: \(problem)", twin: false)
        case .success(let found): there = found
        }
        let windowsAlias = CrossingSeat.freeAlias(first.channel, roomId: room.roomId, takenBy: there?.roomId)
        let seat = CrossingSeat(channelCode: room.code, roomId: room.roomId, windowsAlias: windowsAlias, macAlias: first.channel)
        var traveller = a
        traveller.handle = first.handle
        traveller.seat = seat
        if let problem = traveller.problem { throw .refused(problem, twin: false) }
        let key = macSide.keyPath(traveller, seat)
        let cursor = macSide.cursorPath(windowsAlias, traveller), macCursor = macSide.onMac(macSide.cursorPath(first.channel, traveller))
        let files = [
            CrossingFile(kind: .key, windowsPath: key, macPath: macSide.onMac(key)),
            CrossingFile(kind: .cursor, windowsPath: cursor, macPath: macCursor, optional: true),
            CrossingFile(kind: .seen, windowsPath: cursor + ".seen", macPath: macCursor + ".seen", optional: true),
        ]
        return JoinedSeat(handle: first.handle, seat: seat, files: files)
    }

    public func freeOldSeatOnMac(_ a: CrossingAgent) async {
        guard let seat = a.seat else { return }
        let held = await seats(on: .mac)
        guard case .seats(let seats) = held, !seats.contains(where: { $0.handle == a.handle && $0.channel == seat.macAlias && $0.running }) else { return }
        _ = await BridgeLog.probe(BridgeLog.noSuchObject) {
            await macSide.local(
                macSide.mac.kiwi, ["-c", seat.macAlias, "--as", a.handle, "seat", "release", "--stale", "--force"], timeout: .seconds(15))
        }
    }

    static func room(_ alias: String, config: Data?) -> WindowsCommands.Channel? {
        struct Channel: Decodable { var roomId: String?; var code: String? }
        struct Root: Decodable { var channels: [String: Lenient<Channel>] }
        guard let config, let root = JSONDecoder.lenient(Root.self, from: config), let found = root.channels[alias]?.value,
            let code = found.code, let roomId = found.roomId
        else { return nil }
        return WindowsCommands.Channel(code: code, roomId: roomId)
    }
}
