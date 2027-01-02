import Foundation
import Testing

@testable import BridgeCore

@Suite("A roda dos computadores")
struct ComputerHubTests {
    private let list = HostAgentList(agents: [], leftOut: 0, presets: [], projects: [], lastMessages: [])

    private func one(_ at: Int, _ name: String? = "Torre", _ system: HostAccount.System? = .linux, waiting: Bool = false) throws -> HostComputer {
        let machine = try #require(HostMachine(String(repeating: "0\(at)", count: 32)))
        return HostComputer(machine: machine, name: name, system: system, controls: false, waiting: waiting)
    }

    private func entered(
        _ number: UInt64, _ since: UInt64 = 0, machine: HostMachine? = nil, isYou: Bool = false, isLinked: Bool = false, isForgotten: Bool = false
    ) -> HostAccount.Computer {
        HostAccount.Computer(
            number: number, since: since, saysItIs: .mac, machine: machine, isYou: isYou, isLinkedToYou: isLinked, isLoose: false,
            isForgotten: isForgotten, enteredByCode: false)
    }

    private func spokes(
        _ computers: [HostComputer], answers: Bool = false, silent: Bool = false, account: [HostAccount.Computer] = []
    ) -> [ComputerHub.Spoke] {
        ComputerHub.spokes(
            home: nil, computers: computers, lists: answers ? Dictionary(uniqueKeysWithValues: computers.map { ($0.machine, list) }) : [:],
            problems: silent ? Set(computers.map(\.machine)) : [], account: account)
    }

    private func bridges(_ spokes: [ComputerHub.Spoke]) -> Set<String> {
        var drawn: Set<String> = []
        for layer in ComputerHub.layers(here: .note, .init(spokes), chosen: "") {
            for shape in layer.shapes {
                if case .line(_, _, let start, _, _) = shape.stroke { drawn.insert("\(layer.alpha) \(start)") }
            }
        }
        return drawn
    }

    @Test func theNoteOfStayingAwakeIsShortAndSpeaksOfTheLidOnlyWhenThereIsOne() {
        func mac(lidOpen: Bool?, screen: Bool? = nil) -> MacHostState {
            MacHostState(onPower: true, lidOpen: lidOpen, externalDisplay: screen, memory: Memory(usedBytes: 1, totalBytes: 2), availableBytes: 1)
        }
        #expect(ComputerHub.awakeNote(guests: 0, on: mac(lidOpen: true)) == nil)
        #expect(ComputerHub.awakeNote(guests: 2, on: nil)?.line == "Não dorme enquanto 2 agentes de fora estão aqui.")
        #expect(ComputerHub.awakeNote(guests: 1, on: mac(lidOpen: true))?.details.contains("tampa") == true)
        #expect(ComputerHub.awakeNote(guests: 1, on: mac(lidOpen: nil))?.details.contains("tampa") == false)
        #expect(ComputerHub.awakeNote(guests: 1, on: mac(lidOpen: true, screen: true))?.details.contains("tampa") == false)
    }

    @Test("a ponte só acende com o outro a responder; juntado e calado, fica cinzenta; sem ponte, não se desenha")
    func onlyAnswersLightTheBridge() throws {
        let torre = try one(1)
        #expect(bridges(spokes([torre], answers: true)) == ["1.0 live"])
        #expect(bridges(spokes([torre])) == ["0.5 ring"])
        #expect(bridges(spokes([torre], answers: true, silent: true)) == ["0.5 ring"])
        #expect(bridges(spokes([try one(1, waiting: true)], answers: true)) == ["0.5 ring"])
        #expect(bridges(spokes([], account: [entered(4)])).isEmpty)
        #expect(bridges([]).isEmpty)
        #expect(spokes([torre]).map(\.line) == ["Procurando…"])
        #expect(spokes([torre], answers: true, silent: true).map(\.line) == ["Não responde agora"])
        #expect(spokes([torre], answers: true).map(\.line) == ["nenhum agente"])
        func lacking(_ how: HostPath.How) -> ComputerHub.Spoke? {
            ComputerHub.spokes(
                home: nil, computers: [torre], lists: [:], problems: [torre.machine], withoutClaude: [torre.machine],
                paths: [torre.machine: HostPath(machine: torre.machine, how: how, lastSeen: nil)]
            ).first
        }
        let lacks = try #require(lacking(.direct))
        #expect(lacks.line == "Falta o Claude" && lacks.under == "Ligado direto" && lacks.isLinked && !lacks.isWell)
        #expect(lacking(.noAnswer)?.line == "Não responde agora")
    }

    @Test("a de casa vem primeiro e abre a ponte de hoje")
    func homeComesFirst() throws {
        let home = ComputerHub.Home(name: "Windows", drawn: .desk, reach: .answers(agents: 1))
        let all = ComputerHub.spokes(home: home, computers: [try one(1)], lists: [:], problems: [])
        #expect(all.map(\.opens) == [.home, .panel])
        #expect(all.first?.line == "1 agente")
    }

    @Test("dois sem nome distinguem-se por quando entraram")
    func namelessAreToldApart() throws {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = try #require(TimeZone(identifier: "America/Sao_Paulo"))
        func at(_ day: Int, _ hour: Int, _ minute: Int) throws -> Date {
            try #require(calendar.date(from: DateComponents(year: 2026, month: 12, day: day, hour: hour, minute: minute)))
        }
        let unnamed = try one(1, "\u{202e}", .mac)
        let today = UInt64(try at(30, 14, 20).timeIntervalSince1970)
        let before = UInt64(try at(12, 9, 0).timeIntervalSince1970)
        let all = ComputerHub.spokes(
            home: nil, computers: [unnamed, try one(2)], lists: [:], problems: [],
            account: [entered(1, before, machine: unnamed.machine, isLinked: true), entered(3, today)], now: try at(30, 15, 0), calendar: calendar)
        #expect(all.map(\.name) == ["Um Mac", "Torre", "Um Mac"])
        #expect(all.map(\.under) == ["entrou em 12 de dezembro", nil, "entrou hoje, 14:20"])
        #expect(ComputerHub.name(of: try one(1, nil, nil)) == "Outro computador")
    }

    @Test("só oferece juntar quem está na conta e ainda não tem ponte")
    func onlyTheLooseOnesOfferToJoin() throws {
        let near = try one(1)
        let all = spokes(
            [near],
            account: [
                entered(1, isYou: true), entered(2, machine: near.machine, isLinked: true), entered(3, isForgotten: true), entered(4),
                entered(5, isLinked: true),
            ])
        #expect(all.map(\.id) == [near.machine.text, "account:4", "account:5"])
        #expect(all.map(\.opens) == [.panel, .join, .join])
    }

    @Test("quatro à volta, os outros por baixo, e há sempre onde juntar")
    func fourGoAround() throws {
        for (many, places, isFull) in [(0, 1, false), (1, 2, false), (3, 4, false), (4, 4, true), (6, 4, true)] {
            let around = ComputerHub.Around(spokes(try (0..<many).map { try one($0) }))
            #expect(around.places == places && around.isFull == isFull)
            #expect(around.seen.count + around.rest.count == many)
        }
    }

    @Test("o acesso antigo de casa diz-se de qualquer Windows, se estiver configurado")
    func theOldAccessAtHome() throws {
        func one(_ at: Int, _ system: HostAccount.System) throws -> HostComputer {
            let machine = try #require(HostMachine(String(repeating: "0\(at)", count: 32)))
            return HostComputer(machine: machine, name: nil, system: system, controls: false, waiting: false)
        }
        let (tower, server) = (try one(2, .windows), try one(3, .linux))
        #expect(ComputerHub.mayBeHome(tower, hasHome: true) && !ComputerHub.mayBeHome(tower, hasHome: false))
        #expect(!ComputerHub.mayBeHome(server, hasHome: true))
    }

    @Test("quem não tem nome diz quando entrou; quem tem, não")
    func theUnnamedSayWhenTheyEntered() throws {
        let (torre, now) = (try one(1), Date(timeIntervalSince1970: 1_798_639_200))
        func said(_ name: String) -> [String] {
            ComputerHub.forgottenLines(
                [], names: [torre.machine: name], just: torre.machine, since: [torre.machine: 1_797_066_000], now: now)
        }
        #expect(said("Torre") == ["“Torre” foi esquecido."])
        #expect(try #require(said("Um Mac").first).hasPrefix("“Um Mac” (entrou em "))
    }

    @Test("o caminho diz-se por baixo; sem caminho, diz há quanto tempo foi visto")
    func theWayIsSaid() throws {
        let now = Date(timeIntervalSince1970: 1_000_000)
        let torre = try one(1)
        func spoke(_ how: HostPath.How, answers: Bool, seen: UInt64? = nil) -> ComputerHub.Spoke? {
            ComputerHub.spokes(
                home: nil, computers: [torre], lists: answers ? [torre.machine: list] : [:], problems: [],
                paths: [torre.machine: HostPath(machine: torre.machine, how: how, lastSeen: seen)], now: now
            ).first
        }
        let direct = try #require(spoke(.direct, answers: true))
        #expect(direct.line == "nenhum agente" && direct.under == "Ligado direto" && direct.isLinked)
        let soon = try #require(spoke(.internet, answers: false))
        #expect(soon.line == "Ligado pela internet" && soon.under == nil && soon.isLinked)
        let lost = try #require(spoke(.noAnswer, answers: true, seen: 1_000_000 - 3 * 3600))
        #expect(lost.line == "Não responde agora" && lost.under == "Visto há 3 horas" && !lost.isLinked)
        #expect(
            [0, 60, 86_400].map { ComputerHub.seenAgo(1_000_000 - $0, now: now) } == ["Visto há menos de 1 minuto", "Visto há 1 minuto", "Visto há 1 dia"])
        let clocks = ComputerHub.reachLines(HostReach(server: .noAnswer, wrongClocks: [torre.machine]), among: [torre])
        let nameless = HostComputer(machine: torre.machine, name: nil, system: .mac, controls: false, waiting: false)
        let unseen = ComputerHub.spokes(
            home: nil, computers: [nameless], lists: [:], problems: [torre.machine], account: [entered(2, 0, machine: torre.machine)], now: now
        ).first
        #expect(unseen?.under == nil && unseen?.entered?.hasPrefix("entrou") == true)
        #expect(clocks.count == 2 && clocks[1].hasPrefix("A hora deste computador e a de “Torre” não batem."))
        #expect(ComputerHub.reachLines(HostReach(server: .ok), among: [torre]).isEmpty)
    }

    private struct Stand: Decodable {
        let standing: HostStanding
        let line: String?
        let word: String?
        let enter: String?
    }

    @Test("sem conta, a roda e o aviso dizem-no, com as mesmas palavras nos dois apps")
    func whoIsWithoutTheAccountSaysSo() throws {
        let file = URL(filePath: #filePath).deletingLastPathComponent().deletingLastPathComponent().appending(path: "shared/standing.json")
        let all = try JSONDecoder().decode([Stand].self, from: Data(contentsOf: file))
        let torre = try one(1)
        #expect(all.count == 4)
        for said in all {
            #expect(ComputerHub.standingLine(said.standing) == said.line)
            let seen = ComputerHub.spokes(
                home: nil, computers: [torre], lists: [torre.machine: list], problems: [torre.machine],
                paths: [torre.machine: HostPath(machine: torre.machine, how: .noAnswer, lastSeen: 0)], standing: said.standing
            ).first
            #expect(seen?.line == said.word ?? "Não responde agora" && seen?.isLinked == false)
            #expect(said.word == nil || seen?.under == nil)
            let about = ComputerHub.pontesLines(said.standing, HostReach(server: .noAnswer), among: [torre])
            #expect(about.count == (said.line == nil ? 0 : 1) + (said.word == nil ? 1 : 0) && (said.line.map(about.contains) ?? true))
            #expect(ComputerHub.pontesLines(said.standing, nil, among: []).isEmpty)
            #expect(ComputerHub.enterWord(said.standing, among: [torre]) == said.enter && ComputerHub.enterWord(said.standing, among: []) == nil)
        }
    }

    private struct Stop: Decodable {
        let stopped: HostStopped
        let word: String
        let line: String
        let next: String?
        let tries: Bool
    }

    @Test("uma ponte parada diz porquê na roda e no cartão, com as mesmas palavras nos dois apps")
    func aStoppedBridgeSaysWhy() throws {
        let file = URL(filePath: #filePath).deletingLastPathComponent().deletingLastPathComponent().appending(path: "shared/stopped.json")
        let all = try JSONDecoder().decode([Stop].self, from: Data(contentsOf: file))
        #expect(all.map(\.stopped) == HostStopped.allCases)
        let server = try one(1, "Servidor")
        for said in all {
            let it = said.stopped
            #expect(it.word == said.word && it.line("Servidor") == said.line && it.next == said.next && it.triesAgain == said.tries)
            let stopped = HostComputer(machine: server.machine, name: "Servidor", system: .linux, controls: false, waiting: false, stopped: it)
            let seen = ComputerHub.spokes(
                home: nil, computers: [stopped], lists: [server.machine: list], problems: [],
                paths: [server.machine: HostPath(machine: server.machine, how: .direct)]
            ).first
            #expect(seen?.line == said.word && seen?.under == nil && seen?.isLinked == false && seen?.isWell == false)
        }
    }

    private func five(_ links: [HostAccount.Link]) throws -> [ComputerHub.Spoke] {
        let all = [try one(1, "Torre"), try one(2, "Servidor"), try one(3, "Nuvem")]
        let account = [entered(1, machine: all[0].machine), entered(2, machine: all[1].machine), entered(3, machine: all[2].machine), entered(4)]
        return ComputerHub.withTies(spokes(all, answers: true, account: account), links: links, account: account)
    }

    private func linksDrawn(_ spokes: [ComputerHub.Spoke]) -> [[SVGPoint]] {
        ComputerHub.layers(here: .note, .init(spokes), chosen: "").flatMap(\.shapes).compactMap { shape in
            if case .poly(let points, _) = shape.form, shape.dash.first == 1 { points } else { nil }
        }
    }

    @Test("o que se desenha entre os outros é o que se escreve deles")
    func linksAreDrawnAndWritten() throws {
        let spokes = try five([.init(1, 2), .init(1, 4), .init(2, 4)])
        #expect(spokes.map(\.tied) == ["Ligado a Servidor e um Mac", "Ligado a Torre e um Mac", nil, "Ligado a Torre e Servidor"])
        #expect(spokes[3].line == "Ligado a Torre e Servidor" && spokes[3].opens == .join && !spokes[3].isLinked)
        #expect(linksDrawn(spokes).count * 2 == spokes.map(\.tiedTo.count).reduce(0, +))
    }

    @Test("uma ligação dos outros nunca faz uma ponte nossa")
    func linksOfOthersAreNotOurs() throws {
        let without = try five([])
        #expect(try five([.init(4, 8), .init(1, 9), .init(3, 3)]) == without)
        #expect(without[3].line == "Sem ponte")
        #expect(bridges(try five([.init(1, 4)])) == bridges(without))
    }

    @Test("a linha dos outros passa à volta deste computador")
    func linksGoAround() throws {
        let drawn = linksDrawn(try five([.init(1, 2), .init(1, 3), .init(1, 4), .init(2, 3), .init(2, 4), .init(3, 4)]))
        #expect(drawn.count == 6)
        #expect(drawn.joined().allSatisfy { hypot(($0.x - 590) / 78, ($0.y - 178) / 44) > 1 })
    }

    @Test("o Windows de casa é um só nas ligações também")
    func homeIsOneInTheLinks() throws {
        let (windows, server) = (try one(7, "Windows", .windows), try one(2, "Servidor"))
        let account = [entered(7, machine: windows.machine), entered(2, machine: server.machine)]
        let home = ComputerHub.Home(name: "Windows", drawn: .desk, reach: .answers(agents: 1))
        let all = ComputerHub.spokes(home: home, computers: [windows, server], lists: [:], problems: [], account: account)
        let shown = ComputerHub.withTies(
            ComputerHub.asOne(all, twin: windows.machine, isAway: false), links: [.init(2, 7)], account: account, twin: windows.machine)
        #expect(shown.map(\.tiedTo) == [[server.machine.text], [ComputerHub.home]])
    }

    @Test("um nome contado por outro é só o rótulo de quem não tem ponte aqui")
    func toldNamesAreOnlyLabels() throws {
        let torre = try one(1)
        let account = [entered(1, machine: torre.machine), entered(4)]
        func names(_ told: [UInt64: String]) -> [String] {
            ComputerHub.spokes(home: nil, computers: [torre], lists: [:], problems: [], account: account, toldNames: told).map(\.name)
        }
        #expect(names([1: "Falso", 4: "Port\u{200B}átil"]) == ["Torre", "Portátil"])
        #expect(names([4: " "]) == ["Torre", "Um Mac"])
    }

    private struct Tied: Decodable {
        let names: [String]
        let says: String?
    }

    @Test("os dois apps escrevem as ligações com as mesmas palavras")
    func sameWords() throws {
        let file = URL(filePath: #filePath).deletingLastPathComponent().deletingLastPathComponent().appending(path: "shared/tied-lines.json")
        for tied in try JSONDecoder().decode([Tied].self, from: Data(contentsOf: file)) { #expect(ComputerHub.tiedLine(tied.names) == tied.says) }
    }
}
