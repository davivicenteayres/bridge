import Foundation

/// The hook of "Pode consultar arquivos fora da pasta" only goes to a Claude Code that knows its
/// `if`: one that ignored that field would open every file of the computer.
enum ReadOutsideGate {
    static let oldest = [2, 1, 295]

    static func version(in output: String) -> [Int]? {
        guard let word = output.split(whereSeparator: \.isWhitespace).first else { return nil }
        let parts = word.split(separator: ".", omittingEmptySubsequences: false).map { Int($0) }
        guard parts.count == 3, parts.allSatisfy({ $0 != nil }) else { return nil }
        return parts.compactMap { $0 }
    }

    static func hook(on device: SessionDevice) -> String { ",\"hooks\":\(Preset.readHook(on: device))" }

    static func asks(_ arguments: [String], on device: SessionDevice) -> Bool {
        zip(arguments, arguments.dropFirst()).contains { $0 == "--settings" && $1.contains(hook(on: device)) }
    }

    static func without(_ arguments: [String], on device: SessionDevice) -> [String] {
        arguments.enumerated().map { at, word in
            at > 0 && arguments[at - 1] == "--settings" ? word.replacingOccurrences(of: hook(on: device), with: "") : word
        }
    }

    static func problem(_ version: [Int]?, on device: SessionDevice) -> String? {
        guard let version else {
            return "Não deu pra saber a versão do Claude Code do \(device.label), então ele abriu sem poder consultar arquivos fora da pasta."
        }
        guard version.lexicographicallyPrecedes(oldest) else { return nil }
        let has = version.map(String.init).joined(separator: ".")
        let needs = oldest.map(String.init).joined(separator: ".")
        return
            "Ele abriu sem poder consultar arquivos fora da pasta: isso pede o Claude Code \(needs) ou mais novo, e o do \(device.label) é o \(has)."
    }
}

extension BackgroundSessions {
    func readingChecked(_ arguments: [String]) async -> (arguments: [String], problem: String?) {
        guard ReadOutsideGate.asks(arguments, on: device) else { return (arguments, nil) }
        let result = await claude(["--version"], in: nil, timeout: config.listTimeout)
        let version = result.succeeded ? ReadOutsideGate.version(in: result.stdout) : nil
        guard let problem = ReadOutsideGate.problem(version, on: device) else { return (arguments, nil) }
        BridgeLog.write(.error, .sessoes, problem)
        return (ReadOutsideGate.without(arguments, on: device), problem)
    }
}
