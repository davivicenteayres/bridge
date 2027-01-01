import Foundation

public enum Erasing {
    public enum Told: Sendable, Equatable {
        case erased([String])
        case stayed([String])
    }

    static let limit = Duration.seconds(90)
    private static let withANote: Int32 = 6
    private static let stayed: Int32 = 7
    private static let rest = ["KiwiBridge.a-conferir", "KiwiBridge.apagando-"]
    static let notSure = "Não sei se os dados foram todos apagados. Feche a Bridge, abra de novo e confira."

    public static func run(_ program: URL, runner: any CommandRunner = ProcessRunner()) async -> Told {
        let result = await runner.run(program.path, ["erase", "--yes"], timeout: limit)
        if result.timedOut { return .stayed([notSure]) }
        let lines = result.stdout.split(whereSeparator: \.isNewline).map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }
        switch result.exitCode {
        case 0 where !lines.isEmpty, withANote where !lines.isEmpty: return .erased(lines)
        case stayed where !lines.isEmpty: return .stayed(lines)
        default: return .stayed([EraseTexts.failed])
        }
    }

    public static func hasRest(in data: URL) -> Bool {
        let names = (try? FileManager.default.contentsOfDirectory(atPath: data.path)) ?? []
        return names.contains { name in rest.contains { name.hasPrefix($0) } }
    }

    public static func endTheRest(_ program: URL, runner: any CommandRunner = ProcessRunner()) async {
        _ = await runner.run(program.path, ["erase", "--rest"], timeout: limit)
    }
}

public enum EraseTexts {
    public static let title = "Apagar os dados da Bridge neste computador"
    public static let about = "Para vender, dar ou começar de novo. O que é seu fica: os agentes, as conversas e o código."
    public static let button = "Apagar…"
    public static let question = "Apagar os dados da Bridge neste computador?"
    public static let goesTitle = "O que sai"
    public static let goes = [
        "As ligações com os seus outros computadores. Este sai da sua conta.",
        "As chaves, os presets, os ajustes, o histórico e o log.",
        "Abrir a Bridge com o computador.",
    ]
    public static let staysTitle = "O que fica"
    public static let stays = ["Os agentes abertos, as conversas e o código.", "O programa. Ele fecha no fim."]
    public static let warning = "Não dá para desfazer."
    public static let cancel = "Cancelar"
    public static let confirm = "Apagar"
    public static let busy = "Apagando…"
    public static let close = "Fechar"
    public static let again = "Tentar de novo"
    public static let failed = "Não consegui abrir o programa que apaga os dados. Nada foi apagado."
    public static let stillOpens = "O Mac ainda abre a Bridge sozinho. Tire-a em Ajustes do Sistema, Geral, Itens de Início."
    public static let closes = "A Bridge fecha agora."
}
