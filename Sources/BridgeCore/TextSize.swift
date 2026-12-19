import Foundation

public struct TextSizeBook: Decodable, Equatable, Sendable {
    public struct Size: Decodable, Equatable, Sendable {
        public let id: String
        public let name: String
        public let scale: Double
    }

    public static let fileName = "text-sizes"
    public static let scales: ClosedRange<Double> = 0.5...2

    public let `default`: String
    public let sizes: [Size]

    public init(default: String = "padrao", sizes: [Size] = []) {
        self.default = `default`
        self.sizes = sizes
    }

    public static func load(_ url: URL?) -> TextSizeBook {
        guard let url, let data = try? Data(contentsOf: url) else { return TextSizeBook() }
        return read(data) ?? TextSizeBook()
    }

    public static func read(_ data: Data) -> TextSizeBook? {
        guard let book = try? JSONDecoder().decode(TextSizeBook.self, from: data), book.problem == nil else { return nil }
        return book
    }

    var problem: String? {
        let ids = sizes.map(\.id)
        if Set(ids).count != ids.count { return "um tamanho se repete" }
        if !ids.contains(self.default) { return "o padrão não está na lista" }
        if let size = sizes.first(where: { !ThemeBook.isThemeID($0.id) }) { return "\(size.id): id fora da forma" }
        if let size = sizes.first(where: { !Self.scales.contains($0.scale) }) { return "\(size.id): escala fora de \(Self.scales)" }
        if let size = sizes.first(where: { $0.name.trimmingCharacters(in: .whitespaces).isEmpty }) { return "\(size.id): sem nome" }
        return nil
    }

    public func scale(_ id: String?) -> Double {
        sizes.first { $0.id == id }?.scale ?? sizes.first { $0.id == self.default }?.scale ?? 1
    }
}

public enum Motion: String, CaseIterable, Sendable {
    case completo
    case reduzido
}

public struct TextChoice: Equatable, Sendable {
    public static let sizeKey = "appearance.textSize"
    public static let motionKey = "appearance.motion"

    public var size: String
    public var motion: Motion

    public init(size: String? = nil, motion: String? = nil, book: TextSizeBook) {
        self.size = size.flatMap { id in book.sizes.contains { $0.id == id } ? id : nil } ?? book.default
        self.motion = motion.flatMap(Motion.init(rawValue:)) ?? .completo
    }

    public static let demoFlag = "--demo-text-size"
    public static let demoMotionFlag = "--demo-motion"

    public static func demo(_ arguments: [String], book: TextSizeBook) -> TextChoice {
        func value(_ flag: String) -> String? {
            guard let index = arguments.lastIndex(of: flag), arguments.indices.contains(index + 1) else { return nil }
            return arguments[index + 1]
        }
        return TextChoice(size: value(demoFlag), motion: value(demoMotionFlag), book: book)
    }

    public static func read(_ defaults: UserDefaults = .standard, book: TextSizeBook) -> TextChoice {
        TextChoice(size: defaults.string(forKey: sizeKey), motion: defaults.string(forKey: motionKey), book: book)
    }

    public func reducesMotion(system: Bool) -> Bool {
        system || motion == .reduzido
    }
}
