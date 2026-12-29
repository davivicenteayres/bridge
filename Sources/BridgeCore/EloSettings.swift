import CryptoKit
import Foundation

public struct MacSettings: Sendable, Equatable {
    public var liveCrossing: Bool
    public var stayHere: [String]?
    public var projectFolders: [String: String]
    public var defaultFolder: String?

    public init(liveCrossing: Bool, stayHere: [String]?, projectFolders: [String: String], defaultFolder: String? = nil) {
        self.liveCrossing = liveCrossing
        self.stayHere = stayHere
        self.projectFolders = projectFolders
        self.defaultFolder = defaultFolder
    }
}

extension EloOut {
    public struct ProjectFolder: Sendable, Equatable, Encodable {
        public var project: String
        public var folder: String
    }

    public struct WindowsHello: Sendable, Equatable, Encodable {
        public static let keyName = "windows-hello"

        public var registered: Bool
        public var sha256: String?

        public init(_ key: EloKey?) {
            registered = key != nil
            sha256 = key.flatMap { Data(base64Encoded: $0.publicKey) }.map(Self.digest)
        }

        public static func digest(_ spki: Data) -> String {
            SHA256.hash(data: spki).map { String(format: "%02x", $0) }.joined()
        }
    }

    public struct Settings: Sendable, Equatable, Encodable {
        public var liveCrossing: Bool
        public var stayHere: [String]?
        public var projectFolders: [ProjectFolder]
        public var defaultFolder: String?
        public var windowsHello: WindowsHello

        public init(_ settings: MacSettings, windowsHello: EloKey? = nil) {
            self.windowsHello = WindowsHello(windowsHello)
            liveCrossing = settings.liveCrossing
            stayHere = settings.stayHere.map { paths in paths.map(Self.name).sorted(by: Self.shown) }
            defaultFolder = settings.defaultFolder.map(Self.name)
            projectFolders = settings.projectFolders
                .map { ProjectFolder(project: $0.key, folder: Self.name($0.value)) }
                .sorted { Self.shown($0.project, $1.project) }
        }

        static func name(_ path: String) -> String {
            URL(fileURLWithPath: path).lastPathComponent
        }

        static func shown(_ a: String, _ b: String) -> Bool {
            a.localizedStandardCompare(b) == .orderedAscending
        }
    }
}
