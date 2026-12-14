import Foundation

public struct WarnedSeat: Sendable, Equatable, Hashable {
    public var channel: String
    public var handle: String

    public init(channel: String, handle: String) {
        self.channel = channel
        self.handle = handle
    }

    public init(_ seat: ChannelSeat) {
        self.init(channel: seat.channel, handle: seat.handle)
    }
}

public struct BridgeMember: Sendable {
    public static let handle = "bridge"
    public static let signature = "**Aviso automático da Kiwi Bridge.** "
    static let maxText = 2000

    public var kiwiPath: String?
    public var timeout: Duration
    let runner: any CommandRunner

    public init(kiwiPath: String? = LocalChannels.findKiwi(), timeout: Duration = .seconds(8), runner: any CommandRunner = ProcessRunner()) {
        self.kiwiPath = kiwiPath
        self.timeout = timeout
        self.runner = runner
    }

    public func warn(_ seats: [WarnedSeat], text: String) async -> [String] {
        let said = text.trimmingCharacters(in: .whitespacesAndNewlines)
        if let problem = Self.textProblem(said) { return [problem] }
        guard !seats.isEmpty else { return [] }
        guard let kiwi = kiwiPath else { return ["Não achei o kiwi neste Mac, então nenhum agente foi avisado."] }

        var problems: [String] = []
        var order: [String] = []
        var handles: [String: [String]] = [:]
        for seat in seats where seat.handle != Self.handle {
            guard Self.isName(seat.channel), Self.isHandle(seat.handle) else {
                problems.append("Não avisei um assento com nome que a Bridge não reconhece (canal ou agente fora do padrão).")
                continue
            }
            if handles[seat.channel] == nil { order.append(seat.channel) }
            if handles[seat.channel]?.contains(seat.handle) != true { handles[seat.channel, default: []].append(seat.handle) }
        }

        let message = Data((Self.signature + said).utf8)
        for channel in order {
            let names = handles[channel] ?? []
            let result = await runner.run(
                kiwi, Self.arguments(channel: channel, handles: names), stdin: message, timeout: timeout, onLine: nil)
            if let problem = Self.problem(result, channel: channel, handles: names) { problems.append(problem) }
        }
        return problems
    }

    static func arguments(channel: String, handles: [String]) -> [String] {
        ["-c", channel, "--as", handle, "send", "--to", handles.joined(separator: ",")]
    }

    static func problem(_ result: CommandResult, channel: String, handles: [String]) -> String? {
        guard !result.succeeded else { return nil }
        let who = handles.map { "@\($0)" }.joined(separator: ", ")
        let base = "Não consegui avisar \(who) no canal \(channel)"
        if result.timedOut { return "\(base): o kiwi não respondeu a tempo." }
        guard let detail = WindowsBridge.firstLine(result.stderr) ?? WindowsBridge.firstLine(result.stdout) else {
            return "\(base): o kiwi saiu com erro \(result.exitCode)."
        }
        return "\(base): \(detail)"
    }

    static func textProblem(_ text: String) -> String? {
        if text.isEmpty { return "O aviso está vazio, então nenhum agente foi avisado." }
        if text.count > maxText { return "O aviso passou de \(maxText) caracteres, então nenhum agente foi avisado." }
        let control = text.unicodeScalars.contains { CharacterSet.controlCharacters.contains($0) && $0 != "\n" }
        return control ? "O aviso tem um caractere de controle, então nenhum agente foi avisado." : nil
    }

    static func isName(_ text: String) -> Bool {
        text.wholeMatch(of: /[A-Za-z0-9_][A-Za-z0-9_.\-]{0,31}/) != nil
    }

    static func isHandle(_ text: String) -> Bool {
        isName(text) && text.wholeMatch(of: /[Tt][0-9]+/) == nil
    }
}
