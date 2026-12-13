import Foundation

public struct WindowsChannelSeat: Sendable, Equatable, Decodable {
    public var alias: String
    public var handle: String
    public var code: String
    public var roomId: String
}

public struct CrossingAgentProblem: Error, Sendable, Equatable, CustomStringConvertible {
    public enum Kind: Sendable, Equatable {
        case noMacFolder(project: String)
        case notMovable
        case windows
    }

    public var kind: Kind
    public var description: String

    public init(_ kind: Kind, _ description: String) {
        self.kind = kind
        self.description = description
    }
}

public struct ProjectFoldersStore: Sendable {
    public let url: URL

    public init(url: URL = ProjectFoldersStore.defaultURL) { self.url = url }

    public static var defaultURL: URL {
        URL.applicationSupportDirectory.appending(path: "KiwiBridge/project-folders.json")
    }

    public func load() -> [String: String] {
        guard let data = try? Data(contentsOf: url),
            let map = try? JSONDecoder().decode([String: String].self, from: data)
        else { return [:] }
        return map
    }

    public func set(_ project: String, macFolder: String?) throws {
        var map = load()
        map[project] = macFolder
        try FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        try encoder.encode(map).write(to: url, options: .atomic)
    }

    public static func guess(project: String, macAgents: [Agent]) -> String? {
        let name = project.split(separator: "/").last.map(String.init) ?? project
        return macAgents.map(\.cwd).first { URL(fileURLWithPath: $0).lastPathComponent == name }
    }
}

public struct CrossingAgentBuilder: Sendable {
    let windows: WindowsBridge
    var macKiwiConfig: URL
    var folders: ProjectFoldersStore

    public init(
        windows: WindowsBridge, folders: ProjectFoldersStore = ProjectFoldersStore(),
        macKiwiConfig: URL = FileManager.default.homeDirectoryForCurrentUser.appending(path: ".kiwi/config.json")
    ) {
        self.windows = windows
        self.folders = folders
        self.macKiwiConfig = macKiwiConfig
    }

    static func seatScript(sessionID: String, pid: Int) -> String {
        #"""
        PATH="$HOME/.local/bin:/usr/local/bin:/usr/bin:/bin:$PATH"
        command -v jq >/dev/null || { echo '{"found":false,"nojq":true}'; exit 0; }
        jq -c --arg s "\#(sessionID)" --argjson p \#(pid) '
          [ (.bindings // {}) | to_entries[] | .value | (if type == "array" then .[] else . end) | select(.hold == null) ] as $all
          | ([ $all[] | select(.session == $s) ] + [ $all[] | select(.pid == $p) ]) as $b
          | if ($b | length) == 0 then {found: false}
            else ($b[0]) as $one | (.channels[$one.alias] // {}) as $c
              | {found: true, alias: $one.alias, handle: ($one.as // $c.as), code: $c.code, roomId: $c.roomId}
            end' "$HOME/.kiwi/config.json"
        """#
    }

    func windowsSeat(sessionID: String, pid: Int) async throws(CrossingAgentProblem) -> WindowsChannelSeat? {
        let r = await windows.ssh(windows.config.linuxHost, Self.seatScript(sessionID: sessionID, pid: pid), timeout: .seconds(15))
        guard r.succeeded else {
            throw CrossingAgentProblem(.windows, "não consegui ler o Channels do Windows (\(LiveCrossingOps.why(r)))")
        }
        return try Self.parseSeat(r.stdout)
    }

    static func parseSeat(_ json: String) throws(CrossingAgentProblem) -> WindowsChannelSeat? {
        struct Answer: Decodable {
            var found: Bool
            var nojq: Bool?
            var alias: String?, handle: String?, code: String?, roomId: String?
        }
        guard let answer = try? JSONDecoder().decode(Answer.self, from: Data(json.utf8)) else {
            throw CrossingAgentProblem(.windows, "o Channels do Windows respondeu algo que eu não entendo")
        }
        if answer.nojq == true {
            throw CrossingAgentProblem(.windows, "falta o jq no Linux do Windows (sudo apt install jq)")
        }
        guard answer.found else { return nil }
        guard let alias = answer.alias, let handle = answer.handle, let code = answer.code, let roomId = answer.roomId else {
            throw CrossingAgentProblem(.windows, "o canal dele no Windows está sem código ou sala")
        }
        return WindowsChannelSeat(alias: alias, handle: handle, code: code, roomId: roomId)
    }

    static func macAlias(roomId: String, config: Data?) -> String? {
        struct Channel: Decodable { let roomId: String? }
        struct Root: Decodable { let channels: [String: Lenient<Channel>] }
        guard let config, let root = JSONDecoder.lenient(Root.self, from: config) else { return nil }
        return root.channels.first { $0.value.value?.roomId == roomId }?.key
    }

    static func preset(for agent: Agent, among presets: [Preset]) -> Preset? {
        guard let role = AgentRole.of(args: agent.args, tab: agent.rexWindow) else { return nil }
        let builtIn = Preset.builtIns.first { $0.channelsRole == role.rawValue }
        return presets.first { $0.id == builtIn?.id } ?? builtIn
    }

    public func build(_ agent: Agent, presets: [Preset], stayHere: StayHereList) async -> Result<CrossingAgent, CrossingAgentProblem> {
        guard !agent.claudeSessionID.isEmpty, WindowsBridge.isValidSessionID(agent.claudeSessionID) else {
            return .failure(CrossingAgentProblem(.notMovable, "não sei qual é a conversa dele"))
        }
        guard let macFolder = folders.load()[agent.project] else {
            return .failure(
                CrossingAgentProblem(
                    .noMacFolder(project: agent.project), "o projeto \(agent.project) ainda não tem pasta no Mac (escolha em Ajustes)"))
        }
        let seat: WindowsChannelSeat?
        do { seat = try await windowsSeat(sessionID: agent.claudeSessionID, pid: agent.pid) } catch { return .failure(error) }
        guard let seat else {
            return .failure(CrossingAgentProblem(.notMovable, "ele não está num canal do Channels"))
        }
        let macAlias = Self.macAlias(roomId: seat.roomId, config: try? Data(contentsOf: macKiwiConfig)) ?? seat.alias
        let crossing = CrossingAgent(
            handle: seat.handle, channelCode: seat.code, roomId: seat.roomId, windowsAlias: seat.alias, macAlias: macAlias,
            sessionID: agent.claudeSessionID, pid: agent.pid, project: agent.project, macFolder: macFolder,
            tab: agent.rexWindow ?? agent.name, preset: Self.preset(for: agent, among: presets),
            neverLeaves: stayHere.covering(macPath: macFolder) != nil)
        if let problem = crossing.problem { return .failure(CrossingAgentProblem(.windows, problem)) }
        if crossing.preset == nil {
            return .failure(
                CrossingAgentProblem(.notMovable, "não sei com que preset ele foi ligado, então não daria pra reabrir no Windows se a travessia desfizer"))
        }
        return .success(crossing)
    }
}

public struct LiveCrossingResolver: CrossingResolver {
    let builder: CrossingAgentBuilder
    let presets: @Sendable () -> [Preset]
    let stayHere: @Sendable () throws(StayHereStore.LoadError) -> StayHereList

    public init(
        builder: CrossingAgentBuilder,
        presets: @escaping @Sendable () -> [Preset] = { (try? PresetStore().load()) ?? Preset.builtIns },
        stayHere: @escaping @Sendable () throws(StayHereStore.LoadError) -> StayHereList = { () throws(StayHereStore.LoadError) in try StayHereStore().load() }
    ) {
        self.builder = builder
        self.presets = presets
        self.stayHere = stayHere
    }

    public func resolve(_ agent: Agent, seat: ChannelSeat?) async -> Result<CrossingAgent, CrossingRefusal> {
        let list: StayHereList
        do { list = try stayHere() } catch {
            // Can't tell which projects are protected: nobody moves (T962).
            return .failure(CrossingRefusal("não consegui ler a lista de projetos que nunca saem daqui, então ninguém muda de computador"))
        }
        switch await builder.build(agent, presets: presets(), stayHere: list) {
        case .failure(let problem):
            return .failure(CrossingRefusal(problem.description))
        case .success(let crossing):
            if crossing.neverLeaves {
                return .failure(CrossingRefusal("a pasta dele no Mac (\(StayHereList.displayPath(crossing.macFolder))) está marcada \"nunca sai daqui\""))
            }
            return .success(crossing)
        }
    }
}
