import Foundation

extension NativeCrossingOps {
    enum SeatLookup: Equatable {
        case seats([ChannelSeat])
        case unknown(String)
    }

    static func joinedLate(_ handle: String) -> String {
        "O \(handle) acabou de entrar num canal do Channels. Espere a tela atualizar e tente de novo."
    }

    static func manyChannels(_ handle: String, on device: SessionDevice) -> String {
        "O \(handle) está em mais de um canal do Channels no \(device.label), e a Bridge só sabe levar um. Deixe ele em um só e tente de novo."
    }

    static func otherChannel(_ handle: String) -> String {
        "O \(handle) entrou no Mac num canal diferente do que trouxe do Windows, e a Bridge só sabe levar um. Deixe ele só no canal que trouxe e tente de novo."
    }

    static func inManyChannels(_ seats: [ChannelSeat], _ session: String) -> Bool {
        Set(seats.filter { $0.session == session }.map(\.channel)).count > 1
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
        case .seats(let seats) where a.seat != nil: Self.inManyChannels(seats, a.sessionID) ? Self.manyChannels(a.handle, on: .windows) : nil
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
        if Self.inManyChannels(mine, a.sessionID) { throw .refused(Self.manyChannels(a.handle, on: .mac), twin: false) }
        let found = Self.room(first.channel, config: FileManager.default.contents(atPath: macSide.onMac(".kiwi/config.json")))
        if let brought = a.seat {
            if let found, found.roomId != brought.roomId { throw .refused(Self.otherChannel(a.handle), twin: false) }
            return nil
        }
        guard let room = found else {
            throw .refused(Self.unknownChannel(a.handle), twin: false)
        }
        let windowsAlias: String
        switch await windows.alias(ofRoom: room.roomId, or: first.channel) {
        case .failure(let problem): throw .refused("Não consegui olhar o canal no Windows: \(problem)", twin: false)
        case .success(let alias): windowsAlias = alias
        }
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
