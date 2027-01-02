import Foundation
import Testing

@testable import BridgeCore

private enum Kept: Decodable, Equatable {
    case fields([String: Kept]), list([Kept]), text(String), number(Double), flag(Bool), nothing

    static let renamed = ["channelsRole": "role"]

    init(from decoder: any Decoder) throws {
        let one = try decoder.singleValueContainer()
        if one.decodeNil() {
            self = .nothing
        } else if let flag = try? one.decode(Bool.self) {
            self = .flag(flag)
        } else if let number = try? one.decode(Double.self) {
            self = .number(number)
        } else if let text = try? one.decode(String.self) {
            self = .text(text)
        } else if let list = try? one.decode([Kept].self) {
            self = .list(list)
        } else {
            self = .fields(try one.decode([String: Kept].self))
        }
    }

    func lost(in read: Kept, at: String) -> [String] {
        switch (self, read) {
        case (.fields(let old), .fields(let new)):
            old.flatMap { key, value in
                let key = Self.renamed[key] ?? key
                return new[key].map { value.lost(in: $0, at: "\(at).\(key)") } ?? ["\(at).\(key)"]
            }
        case (.list(let old), .list(let new)) where old.count == new.count: zip(old, new).flatMap { $0.lost(in: $1, at: at) }
        default: self == read ? [] : [at]
        }
    }
}

@Suite("O que as versões anteriores guardaram")
struct KeptByEarlierTests {
    private static let place = URL(filePath: #filePath).deletingLastPathComponent().deletingLastPathComponent()
        .appending(path: "shared/kept/mac")
    private static func fromTheOnePeopleUse(_ name: String) -> [URL] {
        ["home-road", "home-road-by"].contains(name)
            ? [] : [place.deletingLastPathComponent().appending(path: "4f2ea1d4/mac/\(name)/1.json")]
    }
    private let when = Date(timeIntervalSince1970: 1_000_000)
    private let session = "4c86d518-b982-4015-a022-6f47f914e501"
    private let folder = "/Users/dev/code/side-project"

    private static func empty(in mirror: Mirror, at path: String) -> [String] {
        if mirror.displayStyle == .optional, mirror.children.isEmpty { return [path] }
        return mirror.children.flatMap { empty(in: Mirror(reflecting: $0.value), at: "\(path).\($0.label ?? "_")") }
    }

    private func stillReads<T: Codable>(_ name: String, _ now: T) throws {
        #expect(Self.empty(in: Mirror(reflecting: now), at: name) == [], "a amostra tem de ter todos os campos")
        let encoder = JSONEncoder()
        encoder.dateEncodingStrategy = .iso8601
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        let decoder = JSONDecoder()
        decoder.dateDecodingStrategy = .iso8601
        let text = try encoder.encode(now) + Data("\n".utf8)
        let folder = Self.place.appending(path: name)
        func file(_ number: Int) -> URL { folder.appending(path: "\(number).json") }
        var last = 0
        while FileManager.default.fileExists(atPath: file(last + 1).path) { last += 1 }
        if try last == 0 || Data(contentsOf: file(last)) != text {
            guard ProcessInfo.processInfo.environment["KB_FREEZE"] != nil else {
                Issue.record("\(name): o que se guarda mudou. Corra este teste com KB_FREEZE=1 e nunca mexa nas amostras que já lá estão.")
                return
            }
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            last += 1
            try text.write(to: file(last))
        }
        for old in try (1...last).map(file) + Self.fromTheOnePeopleUse(name) {
            let old = try Data(contentsOf: old)
            let read = try encoder.encode(try decoder.decode(T.self, from: old))
            let (was, now) = (try JSONDecoder().decode(Kept.self, from: old), try JSONDecoder().decode(Kept.self, from: read))
            #expect(was.lost(in: now, at: name) == [], "perdeu-se")
        }
    }

    private func stillSays<E: CaseIterable & RawRepresentable<String>>(_ name: String, _: E.Type, gone: Set<String> = []) throws {
        let now = Set(E.allCases.map(\.rawValue))
        try stillReads(name, now.sorted())
        let ours = (1...).lazy.map { Self.place.appending(path: "\(name)/\($0).json") }
        let all = ours.prefix { FileManager.default.fileExists(atPath: $0.path) } + Self.fromTheOnePeopleUse(name)
        for old in all {
            let words = try JSONDecoder().decode(Set<String>.self, from: Data(contentsOf: old))
            #expect(words.subtracting(gone).isSubset(of: now), "\(old.path)")
        }
    }

    private var preset: Preset {
        Preset(
            id: "docs", name: "Docs", shortcut: "d", model: .opus, effort: .xhigh, contextWindow: 500_000, tools: .lean,
            extraInstructions: "Seja breve.", skipPermissions: true, role: "builder", builtIn: false, openFromOutside: true,
            openFromOthers: true, readOutside: true)
    }

    @Test func presets() throws {
        try stillReads("presets", PresetStore.File(version: 1, presets: [preset]))
        try stillSays("presets-effort", PresetEffort.self)
        try stillSays("presets-tools", PresetTools.self)
        try stillReads("opened-presets", ["4c86d518": OpenedPresets.Entry(preset: "docs", openedAt: 1_000_000.5, skipPermissions: true, readOutside: true)])
    }

    @Test func aMoveHalfway() throws {
        let seat = OldSeat(channelCode: "abc", roomId: "sala-1", windowsAlias: "docs", macAlias: "docs")
        var agent = CrossingAgent(
            handle: "b1", sessionID: session, pid: 4242, project: "side-project", macFolder: folder, tab: "docs-1", preset: preset,
            neverLeaves: true, windowsFolder: "C:\\Users\\dev\\code\\side-project", filesStay: true)
        agent.oldSeat = seat
        let options = ["--model", "haiku"]
        let code = CodeSnapshot(branch: "main", base: String(repeating: "ab", count: 20), wip: String(repeating: "cd", count: 20))
        var checkout = MacCheckout(head: "main", branchWas: String(repeating: "ab", count: 20))
        checkout.isUntouched = true
        let file = CrossingFile(kind: .conversation, windowsPath: ".claude/a.jsonl", macPath: "/Users/dev/.claude/a.jsonl", optional: true)
        var back = WayBack(startedAt: when)
        back.joined = OldJoin(handle: "b1", seat: seat, files: [file])
        (back.done, back.code, back.windowsCheckout, back.moved) = ([.preflight], code, checkout, [.conversation])
        (back.macSeatToken, back.pauseAsked, back.options, back.mayWake) = ("token-inventado", true, options, true)
        var record = CrossingRecord(agent: agent, startedAt: when)
        (record.phase, record.done, record.undone) = (.returning, [.preflight, .stopAgent], [.stopAgent])
        (record.seatToken, record.code, record.macCheckout) = ("token-inventado", code, checkout)
        (record.files, record.moved, record.macHandle) = ([file], [.conversation], "4c86d518")
        (record.arrivedAt, record.warnings, record.back) = (when, ["aviso"], back)
        (record.options, record.stopAsked, record.mayWake) = (options, true, true)
        try stillReads("crossing", record)
        try stillSays("crossing-phase", CrossingRecord.Phase.self)
        try stillSays("crossing-step", CrossingStep.self, gone: ["holdSeat", "moveKey", "moveCursor"])
        try stillSays("crossing-return", ReturnStep.self, gone: ["bindSeat", "moveKey", "moveCursor"])
        try stillSays("crossing-kind", CrossingFile.Kind.self)
    }

    @Test func aMoveThatDoesNotReadIsSaidAndStays() throws {
        let folder = FileManager.default.temporaryDirectory.appending(path: "kb-kept-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: folder) }
        let store = CrossingStore(folder: folder)
        #expect(store.unreadLine == nil)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let newer = Data(#"{"phase":"doFuturo"}"#.utf8)
        for (name, line) in [("a", "uma mudança"), ("b", "2 mudanças")] {
            try newer.write(to: folder.appending(path: "\(name).json"))
            #expect(store.all().isEmpty && store.unreadLine?.contains(line) == true)
        }
        #expect(try Data(contentsOf: folder.appending(path: "a.json")) == newer)
    }

    @Test func whoWasParked() throws {
        let one = ParkedSession(
            sessionID: session, shortID: "4c86d518", name: "docs-1", cwd: folder, seat: ParkedSeat(channel: "docs", handle: "b1", token: "token-inventado"),
            options: ["--model", "haiku"], left: .asking)
        try stillReads("parked", ParkedSessions(parkedAt: when, sessions: [one]))
    }

    @Test func settingsOfThisMac() throws {
        var road = HomeRoad.Kept(isClosed: true, machine: String(repeating: "02", count: 32), name: "Windows", by: .them, tells: true)
        (road.isBack, road.isWaiting) = (true, true)
        try stillReads("home-road", road)
        try stillSays("home-road-by", HomeRoad.By.self)
        try stillReads("stay-here", StayHereList(entries: [.init(path: folder, addedAt: when)]))
        try stillReads("elo-keys", [EloKey(name: "Windows", publicKey: "chave-inventada", addedAt: when)])
        try stillReads("project-folders", ["side-project": folder])
        let made = Data(#"{"volume":"A1","inode":7,"created":1000000}"#.utf8)
        let identity = try JSONDecoder().decode(DefaultFolderStore.Identity.self, from: made)
        try stillReads("default-folder", DefaultFolderStore.Saved(folder: folder, made: identity))
    }

    @Test func history() throws {
        var agent = Agent(
            pid: 4242, block: "win:4c86d518", claudeSessionID: session, cwd: folder, args: "--resume", source: "windows", runningSeconds: 60,
            sessionName: "docs-1")
        agent.shown = .waiting
        let game = GameModeSession(
            id: "a1", startedAt: when, endedAt: when, endedWithoutRestore: true, agents: [GameModeAgent(agent: agent, state: .pending)])
        try stillReads("history", [game])
        try stillSays("history-state", ReturnState.self)
    }
}
