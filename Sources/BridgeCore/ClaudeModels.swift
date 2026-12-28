import Foundation
import Synchronization

public struct ClaudeModel: Sendable, Codable, Equatable, Identifiable {
    public var family: PresetModel
    public var id: String
    public var label: String
    public var efforts: [PresetEffort]

    public init(family: PresetModel, id: String, label: String, efforts: [PresetEffort] = PresetEffort.allCases) {
        self.family = family
        self.id = id
        self.label = label
        self.efforts = efforts
    }

    var isSound: Bool {
        id.wholeMatch(of: /[A-Za-z0-9][A-Za-z0-9._:\[\]-]{0,99}/) != nil && !label.isEmpty && label.count <= 40
            && !label.unicodeScalars.contains { CharacterSet.controlCharacters.contains($0) }
    }

    var version: [Int] { id.split(whereSeparator: { !$0.isNumber }).compactMap { Int($0) } }
}

public struct ModelList: Sendable, Equatable {
    public let models: [ClaudeModel]
    private let byFamily: Bool

    init(_ models: [ClaudeModel], byFamily: Bool = false) {
        self.models = models
        self.byFamily = byFamily
    }

    static let namedByFamily = ModelList([], byFamily: true)

    public func opening(on device: SessionDevice) -> ModelList { device == .mac ? self : .namedByFamily }

    public static let inCode = ModelList([
        ClaudeModel(family: .opus, id: "claude-opus-5-6", label: "Opus 5.6"),
        ClaudeModel(family: .sonnet, id: "claude-sonnet-5-6", label: "Sonnet 5.6"),
        ClaudeModel(family: .haiku, id: "claude-haiku-5-5", label: "Haiku 5.5"),
        ClaudeModel(family: .fable, id: "claude-fable-5-2", label: "Fable 5.2"),
    ])

    public func current(_ family: PresetModel) -> ClaudeModel? { models.first { $0.family == family } }

    public func label(_ family: PresetModel) -> String { current(family)?.label ?? family.family.capitalized }

    func argument(_ family: PresetModel) -> String { current(family)?.id ?? family.family }

    public func efforts(_ family: PresetModel, keeping chosen: PresetEffort) -> [PresetEffort] {
        let known = current(family)?.efforts ?? []
        return known.isEmpty ? PresetEffort.allCases : PresetEffort.allCases.filter { known.contains($0) || $0 == chosen }
    }

    public func problem(_ family: PresetModel) -> String? {
        guard !byFamily, current(family) == nil else { return nil }
        return "O modelo \(label(family)) não está na lista do Claude Code deste computador. Escolha outro modelo no preset."
    }

    func neverBelow(_ floor: ModelList) -> ModelList {
        let raised = models.map { saved in
            guard let ours = floor.current(saved.family), saved.version.lexicographicallyPrecedes(ours.version) else { return saved }
            return ours
        }
        return ModelList(raised)
    }

    static let requestID = "kiwibridge-models"
    static let question = Data(#"{"type":"control_request","request_id":"\#(requestID)","request":{"subtype":"initialize"}}"#.utf8 + [10])
    static let arguments = [
        "-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose",
        "--strict-mcp-config", "--setting-sources", "", "--no-session-persistence",
    ]

    static func answer(in stdout: String) -> ModelList? {
        struct Entry: Decodable {
            let value: String
            let resolvedModel: String
            let displayName: String
            let overflow: Bool?
            let supportedEffortLevels: [String]?
        }
        struct Models: Decodable { let models: [Lenient<Entry>] }
        struct Response: Decodable {
            let subtype: String
            let request_id: String
            let response: Models
        }
        struct Line: Decodable {
            let type: String
            let response: Response
        }
        for text in stdout.split(whereSeparator: \.isNewline) {
            guard let line = try? JSONDecoder().decode(Line.self, from: Data(text.utf8)), line.type == "control_response",
                line.response.subtype == "success", line.response.request_id == requestID
            else { continue }
            var models: [ClaudeModel] = []
            for entry in line.response.response.models.compactMap(\.value) where entry.overflow != true && entry.value != "default" {
                guard let family = PresetModel(family: entry.value) else { continue }
                let model = ClaudeModel(
                    family: family, id: entry.resolvedModel, label: entry.displayName,
                    efforts: (entry.supportedEffortLevels ?? []).compactMap(PresetEffort.init))
                if model.isSound, !models.contains(where: { $0.family == family }) { models.append(model) }
            }
            return models.isEmpty ? nil : ModelList(models)
        }
        return nil
    }
}

public final class ClaudeModels: Sendable {
    struct File: Codable {
        var version: Int
        var models: [ClaudeModel]
    }

    private struct State {
        var list = ModelList.inCode
        var answered: Date?
        var failed: Date?
        var asking = false
    }

    public static let shared = ClaudeModels()
    public static let freshFor: TimeInterval = 3600
    public static let restAfterFailure: TimeInterval = 600

    public enum Asker: Sendable { case person, link }

    static let timeout: Duration = .seconds(15)

    public static var defaultURL: URL { URL.applicationSupportDirectory.appending(path: "KiwiBridge/models.json") }

    private let state = Mutex(State())
    private let url: URL

    public init(url: URL = ClaudeModels.defaultURL) { self.url = url }

    public var list: ModelList { state.withLock { $0.list } }

    public func restore() {
        guard let data = try? Data(contentsOf: url), let file = try? JSONDecoder().decode(File.self, from: data) else { return }
        let models = file.models.filter(\.isSound)
        guard !models.isEmpty else { return }
        let saved = ModelList(models).neverBelow(.inCode)
        state.withLock { if $0.answered == nil { $0.list = saved } }
    }

    @discardableResult
    public func refresh(from sessions: BackgroundSessions, for asker: Asker = .person, now: Date = Date()) async -> ModelList {
        let mayAsk = state.withLock { s in
            if s.asking { return false }
            if let answered = s.answered, now.timeIntervalSince(answered) < Self.freshFor { return false }
            if asker == .link, let failed = s.failed, now.timeIntervalSince(failed) < Self.restAfterFailure { return false }
            s.asking = true
            return true
        }
        guard mayAsk else { return list }
        let answer = await sessions.models(timeout: Self.timeout)
        state.withLock { s in
            s.asking = false
            s.failed = answer == nil ? now : nil
            guard let answer else { return }
            s.list = answer
            s.answered = now
        }
        if let answer { save(answer) }
        return list
    }

    private func save(_ list: ModelList) {
        do {
            try FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
            let encoder = JSONEncoder()
            encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
            try encoder.encode(File(version: 1, models: list.models)).write(to: url, options: .atomic)
        } catch {
            // Sem a cópia no disco, a lista desta vez continua valendo na memória e a próxima abertura pergunta de novo.
        }
    }
}

extension BackgroundSessions {
    func models(timeout: Duration) async -> ModelList? {
        guard device == .mac else { return nil }
        let line = LogText.command("claude", ModelList.arguments, home: NSHomeDirectory()) + " no \(device.label)"
        let result = await BridgeLog.doing(.sessoes, line) {
            await bridge.runner.run(
                "/bin/zsh", ["-l", "-c", Self.macScript, "kb-claude", "~", config.macClaudePath] + ModelList.arguments,
                stdin: ModelList.question, timeout: timeout, onLine: nil)
        }
        return result.succeeded ? ModelList.answer(in: result.stdout) : nil
    }
}
