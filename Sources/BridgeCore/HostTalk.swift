import Foundation

public enum HostConfirmed: Sendable, Equatable {
    case signed(Data)
    case refused, failed
}

public protocol HostKeys: Sendable {
    func orderPoint(of machine: HostMachine) throws -> Data?
    func makeOrderKey(of machine: HostMachine) throws -> Data
    func deleteOrderKey(of machine: HostMachine) throws
    func signOrder(_ text: String, by machine: HostMachine) throws -> Data?
    func confirmPoint(of bridge: BridgeName) throws -> Data?
    func makeConfirmKey(for bridge: BridgeName) throws -> Data
    func keepConfirmKey(of bridge: BridgeName) throws
    func deleteConfirmKey(of bridge: BridgeName) throws
    func confirm(_ box: HostBox) async -> HostConfirmed
}

public enum HostEvent: Sendable, Equatable {
    case ready
    case news(errand: UInt64, HostNews)
    case crosses(errand: UInt64, crossing: String)
    case answered(errand: UInt64)
    case opens(errand: UInt64, URL)
    case pageRefused(errand: UInt64)
    case settled(crossing: String, HostMoved)
    case computers([HostComputer])
    case toldNames([HostToldName])
    case forgotten([HostForgotten])
    case forgotYou(by: [HostForgotYou])
    case gone([HostGone])
    case path(HostPath)
    case reach(HostReach)
    case standing(HostStanding)
    case vouchAsked([HostVouchAsked])
    case guests(Int)
    case used(HostUsed)
    case you(HostYou)
    case accountPhoto(HostUnopenedPhoto)
    case closed(HostClosing, left: Set<UInt64> = [])
}

public enum HostUnasked: Error, Equatable {
    case notOpen
    case nothingKept
    case tooLong
    case alreadyAsked
}

public enum HostClosing: Sendable, Equatable {
    case hostGone
    case nothingToDo
    case notUnderstood
}

struct HostAsk: Decodable {
    enum What: Decodable {
        case signOrder(HostOrder)
        case confirm(BridgeName, HostToConfirm)
        case acceptJoin(BridgeName, HostJoining)
        case vouch(BridgeName, by: HostMachine, HostJoining)
        case makeConfirmKey(BridgeName)
        case keepConfirmKey(BridgeName)
        case orderKey(HostMachine)
        case makeOrderKey(HostMachine)
        case deleteOrderKey(HostMachine)
        case signList(String, by: HostMachine)
        case confirmKey(BridgeName)
        case deleteConfirmKey(BridgeName)

        private struct Confirm: Decodable {
            let bridge: BridgeName
            let what: HostToConfirm
        }

        private struct Accept: Decodable {
            let bridge: BridgeName
            let joining: HostJoining
        }

        private struct Vouch: Decodable {
            let bridge: BridgeName
            let by: HostMachine
            let joining: HostJoining
        }

        private struct Owner: Decodable {
            let of: HostMachine
        }

        private struct List: Decodable {
            let of: HostMachine
            let text: String
        }

        private struct Bridge: Decodable {
            let bridge: BridgeName
        }

        init(from decoder: any Decoder) throws {
            let one = try HostCase(decoder)
            switch one.name {
            case "signOrder": self = .signOrder(try one.read())
            case "confirm":
                let confirm: Confirm = try one.read()
                self = .confirm(confirm.bridge, confirm.what)
            case "orderKey": self = .orderKey(try one.read(Owner.self).of)
            case "makeOrderKey": self = .makeOrderKey(try one.read(Owner.self).of)
            case "deleteOrderKey": self = .deleteOrderKey(try one.read(Owner.self).of)
            case "acceptJoin":
                let accept: Accept = try one.read()
                self = .acceptJoin(accept.bridge, accept.joining)
            case "vouch":
                let vouch: Vouch = try one.read()
                self = .vouch(vouch.bridge, by: vouch.by, vouch.joining)
            case "signList":
                let list: List = try one.read()
                self = .signList(list.text, by: list.of)
            case "makeConfirmKey": self = .makeConfirmKey(try one.read(Bridge.self).bridge)
            case "keepConfirmKey": self = .keepConfirmKey(try one.read(Bridge.self).bridge)
            case "confirmKey": self = .confirmKey(try one.read(Bridge.self).bridge)
            case "deleteConfirmKey": self = .deleteConfirmKey(try one.read(Bridge.self).bridge)
            default: throw one.unknown
            }
        }
    }

    let number: UInt64
    let errand: UInt64?
    let what: What
}

extension BridgeName: Decodable {
    public init(from decoder: any Decoder) throws {
        let container = try decoder.singleValueContainer()
        guard let name = BridgeName(try container.decode(String.self)) else {
            throw DecodingError.dataCorruptedError(in: container, debugDescription: "not a bridge")
        }
        self = name
    }
}

enum HostLine: Decodable {
    struct Ready: Decodable {
        let version: Int
    }

    struct Number: Decodable {
        let number: UInt64
    }

    struct News: Decodable {
        let errand: UInt64
        let what: HostNews
    }

    struct Settled: Decodable {
        let crossing: String
        let how: HostMoved
    }

    case ready(Ready)
    case asks(HostAsk)
    case neverMind(Number)
    case news(News)
    case settled(Settled)
    case computers([HostComputer])
    case toldNames([HostToldName])
    case forgotten([HostForgotten])
    case forgotYou([HostForgotYou])
    case gone([HostGone])
    case path(HostPath)
    case reach(HostReach)
    case standing(HostStanding)
    case vouchAsked([HostVouchAsked])
    case guests(Int)
    case used(HostUsed)
    case you(HostYou)
    case accountPhoto(HostUnopenedPhoto)

    init(from decoder: any Decoder) throws {
        let one = try HostCase(decoder)
        self =
            switch one.name {
            case "ready": .ready(try one.read())
            case "asks": .asks(try one.read())
            case "neverMind": .neverMind(try one.read())
            case "news": .news(try one.read())
            case "settled": .settled(try one.read())
            case "computers": .computers(try one.read())
            case "toldNames": .toldNames(try one.read())
            case "forgotten": .forgotten(try one.read())
            case "forgotYou": .forgotYou(try one.read())
            case "gone": .gone(try one.read())
            case "path": .path(try one.read())
            case "reach": .reach(try one.read())
            case "standing": .standing(try one.read())
            case "vouchAsked": .vouchAsked(try one.read())
            case "guests": .guests(try one.read())
            case "used": .used(try one.read())
            case "you": .you(try one.read())
            case "accountPhoto": .accountPhoto(try one.read())
            default: throw one.unknown
            }
    }
}

private struct HostSays: Encodable {
    struct Answers: Encodable {
        let number: UInt64
        let answer: HostAnswer
    }

    struct Wants: Encodable {
        let errand: UInt64
        let what: HostRequest
    }

    struct GivesUp: Encodable {
        let errand: UInt64
    }

    struct Typed: Encodable {
        let errand: UInt64
        let number: String
    }

    struct OpenedPhoto: Encodable {
        let number: UInt64
        let pixels: HostPhoto?
    }

    var answers: Answers?
    var wants: Wants?
    var givesUp: GivesUp?
    var goesOn: GivesUp?
    var watch: Bool?
    var inSight: Bool?
    var typed: Typed?
    var openedPhoto: OpenedPhoto?
    var toldOfUse: HostMachine?
}

private enum HostAnswer: Encodable {
    case bytes(Data)
    case done, nothing, failed

    func encode(to encoder: any Encoder) throws {
        if case .bytes(let data) = self {
            var container = encoder.container(keyedBy: HostName.self)
            try container.encode(data.base64EncodedString(), forKey: HostName("bytes"))
            return
        }
        var container = encoder.singleValueContainer()
        try container.encode(self.word)
    }

    private var word: String {
        switch self {
        case .bytes: "bytes"
        case .done: "done"
        case .nothing: "nothing"
        case .failed: "failed"
        }
    }
}

public actor HostTalk {
    public static let version = 1
    public static let maxLineBytes = 256 * 1024
    public static let maxOrderBytes = 32 * 1024

    public nonisolated let events: AsyncStream<HostEvent>
    private let told: AsyncStream<HostEvent>.Continuation
    private let pipe: any EloPipe
    private let keys: any HostKeys
    private let accounts: HostAccounts?
    private let hadNothingToDo: @Sendable () async -> Bool
    private var mayOpen: Set<UInt64> = []
    private var kept = HostGuard()
    private var going: Set<UInt64> = []
    private var boxes: [UInt64: (errand: UInt64, task: Task<Void, Never>)] = [:]
    private var isReady = false
    private var isClosed = false

    public init(
        pipe: any EloPipe, keys: any HostKeys, accounts: HostAccounts? = nil, hadNothingToDo: @escaping @Sendable () async -> Bool = { false }
    ) {
        self.accounts = accounts
        self.hadNothingToDo = hadNothingToDo
        self.pipe = pipe
        self.keys = keys
        (events, told) = AsyncStream.makeStream()
    }

    public func run() async {
        for await event in pipe.incoming {
            guard case .line(let line) = event, hear(line) else {
                close(.notUnderstood)
                return
            }
        }
        guard !isClosed else { return }
        close(await hadNothingToDo() ? .nothingToDo : .hostGone)
    }

    public func ask(_ request: HostRequest, as errand: UInt64) throws(HostUnasked) {
        guard isReady, !isClosed else { throw .notOpen }
        guard request.orderBytes <= Self.maxOrderBytes, let line = line(HostSays(wants: .init(errand: errand, what: request))),
            EloRelay.asciiOnly(line).utf8.count < Self.maxLineBytes
        else { throw .tooLong }
        guard !going.contains(errand), kept.keep(request, as: errand) else { throw .alreadyAsked }
        going.insert(errand)
        if request.opensAPage { mayOpen.insert(errand) }
        pipe.send(line)
    }

    public func cancel(_ errand: UInt64) {
        guard going.contains(errand), kept.isKept(errand) else { return }
        forget(errand)
        say(HostSays(givesUp: .init(errand: errand)))
    }

    public func goesOn(_ errand: UInt64) {
        guard isReady, !isClosed, going.contains(errand), kept.isKept(errand) else { return }
        say(HostSays(goesOn: .init(errand: errand)))
    }

    public func watch(_ isWatched: Bool) {
        guard isReady, !isClosed else { return }
        say(HostSays(watch: isWatched))
    }

    public func inSight(_ isInSight: Bool) {
        guard isReady, !isClosed else { return }
        say(HostSays(inSight: isInSight))
    }

    public func openedPhoto(_ number: UInt64, _ pixels: HostPhoto?) {
        guard isReady, !isClosed else { return }
        say(HostSays(openedPhoto: .init(number: number, pixels: pixels)))
    }

    public func toldOfUse(_ machine: HostMachine) {
        guard isReady, !isClosed else { return }
        say(HostSays(toldOfUse: machine))
    }

    public func typed(_ number: String, for errand: UInt64) -> Bool {
        let isNumber = number.utf8.count == 6 && number.utf8.allSatisfy { (48...57).contains($0) }
        guard isReady, !isClosed, isNumber, kept.types(number, for: errand) else { return false }
        say(HostSays(typed: .init(errand: errand, number: number)))
        return true
    }

    public func stop() {
        close(.hostGone)
    }

    private func hear(_ line: String) -> Bool {
        guard !isClosed, let line = try? JSONDecoder().decode(HostLine.self, from: Data(line.utf8)) else { return false }
        if case .ready(let ready) = line {
            guard !isReady, ready.version == Self.version else { return false }
            isReady = true
            told.yield(.ready)
            return true
        }
        guard isReady else { return false }
        switch line {
        case .ready: return false
        case .asks(let ask): answer(ask)
        case .neverMind(let given): boxes.removeValue(forKey: given.number)?.task.cancel()
        case .news(let news):
            guard going.contains(news.errand) else { return false }
            if case .openPage(let text) = news.what {
                open(text, for: news.errand)
                return true
            }
            if case .ended = news.what {
                going.remove(news.errand)
                forget(news.errand)
            }
            told.yield(.news(errand: news.errand, news.what))
        case .settled(let settled):
            told.yield(.settled(crossing: settled.crossing, settled.how))
        case .computers(let all): told.yield(.computers(all))
        case .toldNames(let all): told.yield(.toldNames(all))
        case .forgotten(let all): told.yield(.forgotten(all))
        case .forgotYou(let by): told.yield(.forgotYou(by: by))
        case .gone(let all): told.yield(.gone(all))
        case .path(let path): told.yield(.path(path))
        case .reach(let reach): told.yield(.reach(reach))
        case .standing(let standing): told.yield(.standing(standing))
        case .vouchAsked(let asked): told.yield(.vouchAsked(asked))
        case .guests(let count): told.yield(.guests(count))
        case .used(let used): told.yield(.used(used))
        case .you(let you): told.yield(.you(you))
        case .accountPhoto(let photo): told.yield(.accountPhoto(photo))
        }
        return true
    }

    private func open(_ text: String, for errand: UInt64) {
        guard mayOpen.remove(errand) != nil, kept.isKept(errand), let page = accounts?.page(text) else {
            told.yield(.pageRefused(errand: errand))
            return cancel(errand)
        }
        told.yield(.opens(errand: errand, page))
    }

    private func answer(_ ask: HostAsk) {
        let answer: HostAnswer
        do {
            switch ask.what {
            case .signOrder(let order):
                guard case .sign(let text) = kept.judge(signing: order, for: ask.errand) else {
                    return reply(.failed, to: ask.number)
                }
                if let errand = ask.errand, let crossing = order.crossing { told.yield(.crosses(errand: errand, crossing: crossing)) }
                answer = try keys.signOrder(text, by: order.from).map(HostAnswer.bytes) ?? .nothing
            case .confirm(let bridge, let what):
                guard try keys.orderPoint(of: what.asker) != nil,
                    case .ask(let box) = kept.judge(confirming: what, with: bridge, for: ask.errand)
                else { return reply(.failed, to: ask.number) }
                return open(box, as: ask.number)
            case .signList(let text, let machine):
                guard OrderChipKey.isList(text) else { return reply(.failed, to: ask.number) }
                answer = try keys.signOrder(text, by: machine).map(HostAnswer.bytes) ?? .nothing
            case .orderKey(let machine): answer = try keys.orderPoint(of: machine).map(HostAnswer.bytes) ?? .nothing
            case .makeOrderKey(let machine): answer = .bytes(try keys.makeOrderKey(of: machine))
            case .deleteOrderKey(let machine):
                try keys.deleteOrderKey(of: machine)
                answer = .done
            case .confirmKey(let bridge): answer = try keys.confirmPoint(of: bridge).map(HostAnswer.bytes) ?? .nothing
            case .makeConfirmKey(let bridge):
                guard kept.mayMakeKey(for: ask.errand) else { return reply(.failed, to: ask.number) }
                let point = try keys.makeConfirmKey(for: bridge)
                kept.made(point, of: bridge, for: ask.errand)
                answer = .bytes(point)
            case .vouch(let bridge, let machine, let joining):
                guard try keys.orderPoint(of: machine) != nil,
                    case .ask(let box) = kept.judge(vouching: joining, by: machine, with: bridge, for: ask.errand)
                else { return reply(.failed, to: ask.number) }
                return open(box, as: ask.number)
            case .acceptJoin(let bridge, let joining):
                guard let orders = try keys.orderPoint(of: joining.ours.identity),
                    case .ask(let box) = kept.judge(accepting: joining, with: bridge, orders: orders, for: ask.errand)
                else { return reply(.failed, to: ask.number) }
                return open(box, as: ask.number)
            case .keepConfirmKey(let bridge):
                guard kept.mayKeepKey(of: bridge, for: ask.errand) else { return reply(.failed, to: ask.number) }
                try keys.keepConfirmKey(of: bridge)
                answer = .done
            case .deleteConfirmKey(let bridge):
                try keys.deleteConfirmKey(of: bridge)
                answer = .done
            }
        } catch {
            return reply(.failed, to: ask.number)
        }
        reply(answer, to: ask.number)
    }

    private func open(_ box: HostBox, as number: UInt64) {
        let keys = keys
        let task = Task { [weak self] in
            let confirmed = await keys.confirm(box)
            await self?.shut(number, confirmed)
        }
        boxes[number] = (box.errand, task)
    }

    private func shut(_ number: UInt64, _ confirmed: HostConfirmed) {
        guard let box = boxes.removeValue(forKey: number) else { return }
        told.yield(.answered(errand: box.errand))
        guard kept.isKept(box.errand) else { return reply(.nothing, to: number) }
        switch confirmed {
        case .refused: reply(.nothing, to: number)
        case .failed: reply(.failed, to: number)
        case .signed(let signature):
            kept.accepted(box.errand)
            reply(.bytes(signature), to: number)
        }
    }

    private func forget(_ errand: UInt64) {
        kept.drop(errand)
        mayOpen.remove(errand)
        for box in boxes.values where box.errand == errand { box.task.cancel() }
    }

    private func reply(_ answer: HostAnswer, to number: UInt64) {
        say(HostSays(answers: .init(number: number, answer: answer)))
    }

    private func say(_ what: HostSays) {
        guard !isClosed, let line = line(what) else { return }
        pipe.send(line)
    }

    private func line(_ what: HostSays) -> String? {
        (try? JSONEncoder().encode(what)).map { String(decoding: $0, as: UTF8.self) }
    }

    private func close(_ how: HostClosing) {
        guard !isClosed else { return }
        isClosed = true
        for box in boxes.values { box.task.cancel() }
        boxes = [:]
        kept = HostGuard()
        pipe.close()
        told.yield(.closed(how, left: going))
        told.finish()
    }
}

extension HostTalk {
    static var spoken: [String: String] { ["BRIDGE_LANGUAGE": Language.now.rawValue] }

    public static func open(
        _ program: URL, joining: Bool = false, keys: any HostKeys, accounts: HostAccounts? = nil, says: @escaping @Sendable (String) -> Void
    ) -> HostTalk? {
        let pipe = ProcessEloPipe.start(program.path, joining ? ["--join"] : [], limit: maxLineBytes, telling: spoken, says: says)
        return pipe.map { pipe in HostTalk(pipe: pipe, keys: keys, accounts: accounts) { await pipe.leftWell() } }
    }
}
