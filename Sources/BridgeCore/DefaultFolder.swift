import Foundation

public enum DefaultFolderProblem: Error, Sendable, Equatable, CustomStringConvertible {
    case unreadable(SessionDevice)
    case gone(String?, SessionDevice)
    case notMade(String?, SessionDevice)
    case silent

    public var description: String {
        switch self {
        case .unreadable(let device): Words.SettingsFolderNot.unreadOn(place: device.place)
        case .gone(let folder?, let device): Words.SettingsFolderNot.goneOn(place: device.place, folder: folder)
        case .gone(nil, let device): Words.SettingsFolderNot.goneSomewhereOn(place: device.place)
        case .notMade(let folder?, let device): Words.SettingsFolderNot.notMadeOn(place: device.place, folder: folder)
        case .notMade(nil, let device): Words.SettingsFolderNot.notMadeSomewhereOn(place: device.place)
        case .silent: SessionError.unreachable.description
        }
    }
}

extension SessionDevice {
    var place: String { self == .mac ? Words.Places.mac : Words.Places.windows }
}

public struct DefaultFolderStore: Sendable {
    struct Saved: Codable {
        var folder: String?
        var made: Identity?
    }

    struct Identity: Codable, Equatable {
        var volume: String
        var inode: UInt64
        var created: Double

        init?(of folder: String) {
            guard let found = try? FileManager.default.attributesOfItem(atPath: folder), found[.type] as? FileAttributeType == .typeDirectory,
                let inode = (found[.systemFileNumber] as? NSNumber)?.uint64Value, let created = found[.creationDate] as? Date,
                let volume = try? URL(fileURLWithPath: folder).resourceValues(forKeys: [.volumeUUIDStringKey]).volumeUUIDString
            else { return nil }
            self.volume = volume
            self.inode = inode
            self.created = created.timeIntervalSince1970
        }
    }

    public static let factoryName = "Bridge"

    public let url: URL
    let home: URL

    public init(url: URL = DefaultFolderStore.defaultURL, home: URL = FileManager.default.homeDirectoryForCurrentUser) {
        self.url = url
        self.home = home
    }

    public static var defaultURL: URL {
        URL.applicationSupportDirectory.appending(path: "KiwiBridge/default-folder.json")
    }

    public var factory: String { home.appending(path: Self.factoryName).path }

    func saved() throws(DefaultFolderProblem) -> Saved {
        guard FileManager.default.fileExists(atPath: url.path) else { return Saved() }
        guard let data = try? Data(contentsOf: url), let saved = try? JSONDecoder().decode(Saved.self, from: data),
            saved.folder?.hasPrefix("/") ?? true
        else { throw .unreadable(.mac) }
        return saved
    }

    func write(_ saved: Saved) throws {
        try FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
        try JSONEncoder().encode(saved).write(to: url, options: .atomic)
    }

    public func chosen() throws(DefaultFolderProblem) -> String? { try saved().folder }

    public func folder() throws(DefaultFolderProblem) -> String { try chosen() ?? factory }

    public func ready() throws(DefaultFolderProblem) -> String {
        var saved = try saved()
        let folder = saved.folder ?? factory
        var isFolder: ObjCBool = false
        if FileManager.default.fileExists(atPath: folder, isDirectory: &isFolder), isFolder.boolValue { return folder }
        guard saved.folder == nil else { throw .gone(folder, .mac) }
        do {
            try FileManager.default.createDirectory(atPath: folder, withIntermediateDirectories: false)
        } catch {
            throw .notMade(folder, .mac)
        }
        saved.made = Identity(of: folder)
        do { try write(saved) } catch {
            // The folder is there; without the mark, only the first trust asks for the person on this Mac.
            BridgeLog.write(.error, .sessoes, "Criei a pasta padrão, mas não anotei que fui eu.")
        }
        return folder
    }

    public func choose(_ folder: String?) throws {
        let made = (try? saved())?.made
        try write(Saved(folder: folder == factory ? nil : folder, made: made))
    }

    public static var wholeHome: String { Words.SettingsFolderNot.wholeHome }
    public static var wholeDisk: String { Words.SettingsFolderNot.wholeDisk }

    public func refusal(_ folder: String) -> String? {
        if let problem = BackgroundSessions.folderProblem(folder, on: .mac) { return problem }
        let real = URL(fileURLWithPath: folder).resolvingSymlinksInPath().standardizedFileURL.pathComponents
        let own = home.resolvingSymlinksInPath().standardizedFileURL.pathComponents
        if real.count <= 1 || (real.count <= 3 && real[1] == "Volumes") { return Self.wholeDisk }
        return own.starts(with: real) ? Self.wholeHome : nil
    }

    public func trustNow(_ folder: String, known: ClaudeTrust = ClaudeTrust(), with sessions: BackgroundSessions = BackgroundSessions(device: .mac)) async
        -> Bool
    {
        if known.trusts(folder) { return true }
        return await sessions.accept(.trustFolder, in: folder) == .accepted
    }

    public func trustable(known: ClaudeTrust = ClaudeTrust()) -> Bool {
        guard let saved = try? saved(), saved.folder == nil, !known.trusts(factory) else { return false }
        guard let found = try? FileManager.default.attributesOfItem(atPath: factory) else {
            return !FileManager.default.fileExists(atPath: factory)
        }
        guard let made = saved.made, made == Identity(of: factory),
            (found[.ownerAccountID] as? NSNumber)?.uint32Value == getuid(),
            let inside = try? FileManager.default.contentsOfDirectory(atPath: factory)
        else { return false }
        return inside.allSatisfy { $0 == ".DS_Store" }
    }
}

public struct ClaudeTrust: Sendable {
    let url: URL

    public init(url: URL = FileManager.default.homeDirectoryForCurrentUser.appending(path: ".claude.json")) { self.url = url }

    func trusts(_ folder: String) -> Bool {
        struct Project: Decodable { var hasTrustDialogAccepted: Bool? }
        struct Root: Decodable { var projects: [String: Lenient<Project>]? }
        guard let data = try? Data(contentsOf: url), let root = JSONDecoder.lenient(Root.self, from: data) else { return false }
        return root.projects?[folder]?.value?.hasTrustDialogAccepted == true
    }
}

public struct OpenedFolders: Sendable {
    static let kept = 20

    public let url: URL

    public init(url: URL = OpenedFolders.defaultURL) { self.url = url }

    public static var defaultURL: URL {
        URL.applicationSupportDirectory.appending(path: "KiwiBridge/opened-folders.json")
    }

    public func load(_ device: SessionDevice) -> [String] { all()[device.rawValue] ?? [] }

    func all() -> [String: [String]] { (try? Data(contentsOf: url)).map(Self.decoded) ?? [:] }

    static func decoded(_ data: Data) -> [String: [String]] {
        (try? JSONDecoder().decode([String: [String]].self, from: data)) ?? [:]
    }

    @discardableResult
    public func remember(_ folder: String, on device: SessionDevice) -> Bool {
        var map = all()
        map[device.rawValue] = Array(Self.distinct([folder] + (map[device.rawValue] ?? []), on: device).prefix(Self.kept))
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        do {
            try FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
            try encoder.encode(map).write(to: url, options: .atomic)
            return true
        } catch {
            // The agent is already open: without the record, its folder only misses from the list next time.
            return false
        }
    }

    static func key(_ folder: String, on device: SessionDevice) -> String {
        let bare = folder.count > 1 && (folder.hasSuffix("/") || folder.hasSuffix("\\")) ? String(folder.dropLast()) : folder
        return device == .windows ? bare.replacing("/", with: "\\").lowercased() : bare
    }

    static func distinct(_ folders: [String], on device: SessionDevice) -> [String] {
        var seen: Set<String> = []
        return folders.filter { !$0.isEmpty && seen.insert(key($0, on: device)).inserted }
    }

    public static func offered(
        remembered: [String], sessions: [BackgroundSession], standard: String?, home: String?, on device: SessionDevice
    ) -> [String] {
        let running = sessions.filter { $0.kind == .background }.sorted { ($0.startedAt ?? .distantPast) > ($1.startedAt ?? .distantPast) }.map(\.cwd)
        let hidden = Set([standard, home].compactMap { $0 }.map { key($0, on: device) })
        return Array(distinct(remembered + running, on: device).filter { !hidden.contains(key($0, on: device)) }.prefix(kept))
    }
}

public struct FolderChoices: Sendable, Equatable {
    public var standard: String?
    public var used: [String]
    public var problem: String?

    public init(standard: String? = nil, used: [String] = [], problem: String? = nil) {
        self.standard = standard
        self.used = used
        self.problem = problem
    }

    public func keeping(_ chosen: String?) -> FolderChoices {
        guard let chosen, !used.contains(chosen) else { return self }
        var kept = self
        kept.used.append(chosen)
        return kept
    }

    public static func onTheMac(remembered: [String], sessions: [BackgroundSession], store: DefaultFolderStore = DefaultFolderStore()) -> FolderChoices {
        var choices = FolderChoices()
        do { choices.standard = try store.folder() } catch { choices.problem = error.description }
        choices.used = OpenedFolders.offered(
            remembered: remembered, sessions: sessions, standard: choices.standard, home: store.home.path, on: .mac)
        return choices
    }
}

public struct WindowsDefaultFolder: Sendable {
    struct Seen: Equatable {
        var folder: String
        var home: String
        var used: [String]
    }

    enum Op: String {
        case look, ready
    }

    static let unreadable: Int32 = 4
    static let gone: Int32 = 5
    static let notMade: Int32 = 6

    let bridge: WindowsBridge
    var timeout: Duration = .seconds(20)

    public init(config: BridgeConfig = BridgeConfig(), runner: any CommandRunner = ProcessRunner()) {
        bridge = WindowsBridge(config: config, runner: runner)
    }

    public func ready() async -> Result<String, DefaultFolderProblem> { await ask(.ready).map(\.folder) }

    public func choices(remembered: [String], sessions: [BackgroundSession]) async -> FolderChoices {
        switch await ask(.look) {
        case .success(let seen):
            return FolderChoices(
                standard: seen.folder,
                used: OpenedFolders.offered(
                    remembered: remembered + seen.used, sessions: sessions, standard: seen.folder, home: seen.home, on: .windows))
        case .failure(let problem):
            return FolderChoices(
                used: OpenedFolders.offered(remembered: remembered, sessions: sessions, standard: nil, home: nil, on: .windows),
                problem: problem.description)
        }
    }

    func ask(_ op: Op) async -> Result<Seen, DefaultFolderProblem> {
        let result = await BridgeLog.doing(.sessoes, "pasta padrão do Windows: \(op.rawValue)") {
            await bridge.ssh(bridge.config.windowsHost, Self.command, stdin: Data("\(op.rawValue)\n".utf8), timeout: timeout)
        }
        return Self.seen(result)
    }

    static func seen(_ result: CommandResult) -> Result<Seen, DefaultFolderProblem> {
        let fields = PowerShell.keyValues(result.stdout)
        let text = { (name: String) -> String? in
            fields[name].flatMap { Data(base64Encoded: $0) }.flatMap { String(data: $0, encoding: .utf8) }
        }
        let folder = text("folder")
        if result.timedOut || result.exitCode == WindowsBridge.sshConnectionFailed { return .failure(.silent) }
        switch result.exitCode {
        case 0: break
        case gone: return .failure(.gone(folder.flatMap { isShowable($0) ? $0 : nil }, .windows))
        case notMade: return .failure(.notMade(folder.flatMap { isShowable($0) ? $0 : nil }, .windows))
        default: return .failure(.unreadable(.windows))
        }
        guard let folder, isShowable(folder), let home = text("home") else { return .failure(.unreadable(.windows)) }
        let used = fields["used"].flatMap { Data(base64Encoded: $0) }.map(OpenedFolders.decoded) ?? [:]
        return .success(Seen(folder: folder, home: home, used: (used[SessionDevice.windows.rawValue] ?? []).filter(isShowable)))
    }

    static func isShowable(_ folder: String) -> Bool {
        BackgroundSessions.folderProblem(folder, on: .windows) == nil
            && !folder.unicodeScalars.contains { $0.properties.generalCategory == .format }
    }

    static let command = PowerShell.commandLine(script)

    static let script = """
        $ErrorActionPreference = 'Stop'
        function Say($name, $text) { $name + '=' + [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($text)) }
        $op = [Console]::In.ReadLine()
        if (-not $env:APPDATA) { [Console]::Error.WriteLine('sem APPDATA'); exit 3 }
        $dir = Join-Path $env:APPDATA 'KiwiBridge'
        $folder = Join-Path $env:USERPROFILE 'Bridge'
        $chosen = $false
        $p = Join-Path $dir 'default-folder.json'
        if (Test-Path -LiteralPath $p -PathType Leaf) {
          try { $json = [IO.File]::ReadAllText($p) | ConvertFrom-Json } catch { exit 4 }
          if ($null -eq $json -or $json.GetType().Name -ne 'PSCustomObject') { exit 4 }
          $saved = $json.folder
          if ($null -ne $saved) {
            if ($saved -isnot [string] -or $saved -notmatch '^[A-Za-z]:[\\\\/]') { exit 4 }
            $folder = $saved
            $chosen = $true
          }
        }
        Say 'folder' $folder
        Say 'home' $env:USERPROFILE
        if ($op -eq 'ready' -and -not (Test-Path -LiteralPath $folder -PathType Container)) {
          if ($chosen) { exit 5 }
          try { [IO.Directory]::CreateDirectory($folder) | Out-Null } catch { exit 6 }
        }
        $used = Join-Path $dir 'opened-folders.json'
        if (Test-Path -LiteralPath $used -PathType Leaf) { 'used=' + [Convert]::ToBase64String([IO.File]::ReadAllBytes($used)) }
        exit 0
        """
}
