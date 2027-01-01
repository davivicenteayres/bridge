import Foundation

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

public struct ProjectFolderRefusal: Error, Sendable, Equatable, CustomStringConvertible {
    public var description: String

    init(_ description: String) { self.description = description }
}

public struct ProjectFoldersStore: Sendable {
    public let url: URL

    public init(url: URL = ProjectFoldersStore.defaultURL) { self.url = url }

    public static var defaultURL: URL {
        URL.applicationSupportDirectory.appending(path: "KiwiBridge/project-folders.json")
    }

    public func load() -> [String: String] { (try? read()) ?? [:] }

    public func read() throws(ProjectFolderRefusal) -> [String: String] {
        do { return try JSONDecoder().decode([String: String].self, from: Data(contentsOf: url)) } catch {
            guard FileManager.default.fileExists(atPath: url.path) else { return [:] }
            throw ProjectFolderRefusal(Self.unread)
        }
    }

    public func set(_ project: String, macFolder: String?) throws {
        var map = try read()
        map[project] = macFolder
        try FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        try encoder.encode(map).write(to: url, options: .atomic)
    }

    public static let nameTaken = "Já existe um projeto com esse nome. Dê outro nome a este."
    public static let nameBad = "Escreva um nome curto para o projeto, numa linha só."
    public static let unread = "Não consegui ler a lista das pastas dos projetos, e por isso não mexi nela."

    public func add(_ name: String, macFolder: String, standard: DefaultFolderStore = DefaultFolderStore()) throws(ProjectFolderRefusal) {
        let name = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !name.isEmpty, name.count <= 120, !name.unicodeScalars.contains(where: { $0.properties.generalCategory == .control }) else {
            throw ProjectFolderRefusal(Self.nameBad)
        }
        if let why = standard.refusal(macFolder) { throw ProjectFolderRefusal(why) }
        guard try !read().keys.contains(where: { $0.lowercased() == name.lowercased() }) else { throw ProjectFolderRefusal(Self.nameTaken) }
        do { try set(name, macFolder: macFolder) } catch { throw ProjectFolderRefusal("Não consegui gravar: \(error.localizedDescription)") }
    }

    public static func guess(project: String, macAgents: [Agent]) -> String? {
        let name = project.split(separator: "/").last.map(String.init) ?? project
        return macAgents.map(\.cwd).first { URL(fileURLWithPath: $0).lastPathComponent == name }
    }
}

public struct CrossingAgentBuilder: Sendable {
    let windows: WindowsBridge
    var folders: ProjectFoldersStore
    var opened: OpenedPresets
    var standard: DefaultFolderStore

    public init(
        windows: WindowsBridge, folders: ProjectFoldersStore = ProjectFoldersStore(), opened: OpenedPresets = OpenedPresets(),
        standard: DefaultFolderStore = DefaultFolderStore()
    ) {
        self.windows = windows
        self.folders = folders
        self.opened = opened
        self.standard = standard
    }

    static let noPreset = CrossingAgentProblem(
        .notMovable, "não sei com que preset ele foi ligado, então não daria pra reabrir no Windows se a travessia desfizer")

    public static func preset(for agent: Agent, among presets: [Preset], opened: [String: String]) -> Preset? {
        if let id = OpenedPresets.preset(of: agent.claudeSessionID, in: opened), let preset = presets.first(where: { $0.id == id }) { return preset }
        if let first = agent.sessionName?.split(separator: "-").first.map({ $0.lowercased() }) {
            let bare = String(first.reversed().drop(while: { $0.isASCII && $0.isNumber }).reversed())
            for word in [first, bare] where !word.isEmpty {
                if let byShortcut = presets.first(where: { !$0.shortcut.isEmpty && $0.shortcut.lowercased() == word }) { return byShortcut }
            }
        }
        guard let role = AgentRole.of(args: agent.args, tab: agent.sessionName) else { return nil }
        let builtIn = Preset.builtIns.first { $0.channelsRole == role.rawValue }
        return presets.first { $0.id == builtIn?.id } ?? builtIn
    }

    private func standardFolder(of agent: Agent) async throws(CrossingAgentProblem) -> String {
        guard case .success(let seen) = await WindowsDefaultFolder(config: windows.config, runner: windows.runner).ask(.look),
            NativeCrossingOps.sameFolder(seen.folder, agent.cwd)
        else {
            throw CrossingAgentProblem(
                .noMacFolder(project: agent.project), "o projeto \(agent.project) ainda não tem pasta no Mac (escolha em Ajustes)")
        }
        do { return try standard.folder() } catch { throw CrossingAgentProblem(.notMovable, error.description) }
    }

    public func build(_ agent: Agent, presets: [Preset], stayHere: StayHereList) async -> Result<CrossingAgent, CrossingAgentProblem> {
        guard !agent.claudeSessionID.isEmpty, WindowsBridge.isValidSessionID(agent.claudeSessionID) else {
            return .failure(CrossingAgentProblem(.notMovable, "não sei qual é a conversa dele"))
        }
        let mapped = folders.load()[agent.project]
        let macFolder: String
        if let mapped {
            macFolder = mapped
        } else {
            do { macFolder = try await standardFolder(of: agent) } catch { return .failure(error) }
        }
        guard let preset = Self.preset(for: agent, among: presets, opened: opened.load()) else { return .failure(Self.noPreset) }
        let crossing = CrossingAgent(
            handle: agent.sessionName ?? agent.name, sessionID: agent.claudeSessionID, pid: agent.pid, project: agent.project, macFolder: macFolder,
            tab: agent.sessionName ?? agent.name, preset: preset,
            neverLeaves: stayHere.covering(macPath: macFolder) != nil, windowsFolder: agent.isWindowsPath ? agent.cwd : nil,
            filesStay: mapped == nil)
        if let problem = crossing.problem { return .failure(CrossingAgentProblem(.windows, problem)) }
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

    public func resolve(_ agent: Agent) async -> Result<CrossingAgent, CrossingRefusal> {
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
