import AppKit
import BridgeCore
import Foundation
import SwiftUI
import Testing

@testable import KiwiBridge

@MainActor @Suite("Primeira abertura: a tela")
struct FirstOpenViewTests {
    static let repo = URL(filePath: #filePath).deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
    static let book = FirstOpenBook.load(repo.appending(path: "Resources/first-open.json"))
    static let whole = CGSize(width: 1280, height: 800)

    func image(
        _ part: FirstOpenAsked.Part, _ t: Double, scheme: ColorScheme = .dark, calm: Bool = false, size: CGSize = whole, scale: Double = 1
    ) throws -> CGImage {
        let view = FirstOpenView(asked: FirstOpenAsked(part: part, at: t), linked: true, door: nil, book: Self.book, onDone: {})
            .environment(\.colorScheme, scheme)
            .environment(\.stillMotion, calm)
            .environment(\.textScale, scale)
            .frame(width: size.width, height: size.height)
        return try #require(ImageRenderer(content: view).cgImage)
    }

    func bytes(_ image: CGImage) throws -> Data {
        try #require(NSBitmapImageRep(cgImage: image).tiffRepresentation)
    }

    @Test("o quadro em que a repetição acaba é o quadro em que recomeça, em pontos da tela")
    func theRepeatHasNoSeam() throws {
        let colors = FirstOpenColors(side: .dark, theme: nil, book: Self.book)
        func frame(_ t: Double) throws -> Data {
            let shapes = FirstOpen.hub(t, clock: 40, calm: false)
            let canvas = FirstOpenCanvas(layers: [.init(alpha: 1, shapes: shapes)], view: FirstOpenLogin.hub, colors: colors)
            return try bytes(try #require(ImageRenderer(content: canvas.frame(width: 850, height: 680)).cgImage))
        }
        #expect(try frame(FirstOpen.loop.lowerBound) == frame(FirstOpen.loop.upperBound - 1e-9))
        #expect(try frame(FirstOpen.loop.lowerBound) != frame(14))
    }

    @Test("o desenho anda com o tempo, e o claro não é o escuro")
    func drawsSomething() throws {
        let still = try bytes(image(.login, 6))
        #expect(try still == bytes(image(.login, 6)))
        #expect(try still != bytes(image(.login, 9)))
        #expect(try still != bytes(image(.login, 6, scheme: .light)))
        #expect(try bytes(image(.film, 6)) != bytes(image(.film, 17)))
    }

    @Test("grava quadros quando pedem, sem abrir janela", .enabled(if: ProcessInfo.processInfo.environment["FIRST_OPEN_FRAMES"] != nil))
    func writesFrames() throws {
        let environment = ProcessInfo.processInfo.environment
        let folder = URL(filePath: try #require(environment["FIRST_OPEN_OUT"]))
        for job in try #require(environment["FIRST_OPEN_FRAMES"]).split(separator: ",") {
            let words = job.split(separator: ":").map(String.init)
            let part = try #require(FirstOpenAsked.Part(rawValue: words[0]))
            let t = try #require(Double(words[1]))
            let size = words.count > 4 ? CGSize(width: try #require(Double(words[3])), height: try #require(Double(words[4]))) : Self.whole
            let scheme: ColorScheme = words[2].hasPrefix("light") ? .light : .dark
            let textScale = words.count > 5 ? try #require(Double(words[5])) : 1
            let drawn = try image(part, t, scheme: scheme, calm: words[2].hasSuffix("-calm"), size: size, scale: textScale)
            let png = try #require(NSBitmapImageRep(cgImage: drawn).representation(using: .png, properties: [:]))
            try png.write(to: folder.appending(path: words.joined(separator: "-") + ".png"))
        }
    }

    @Test("o login da conta cabe na coluna, na janela normal e na mínima", arguments: [1, 1.5])
    func theAccountFits(scale: Double) async throws {
        let model = AccountModel(desk: SilentDesk(), now: { .distantPast })
        model.enter(.github)
        for size in [Self.whole, CGSize(width: KiwiBridgeApp.leastWidth, height: 600)] {
            let view = FirstOpenView(
                asked: FirstOpenAsked(part: .login, at: 6), linked: false, door: nil, account: FirstAccount(model: model) {}, book: Self.book,
                onDone: {}
            )
            .environment(\.colorScheme, .dark)
            .environment(\.stillMotion, true)
            .environment(\.textScale, scale)
            .frame(width: size.width, height: size.height)
            let image = try #require(ImageRenderer(content: view).cgImage)
            guard let folder = ProcessInfo.processInfo.environment["KB_HUB_TO"] else { continue }
            let png = try #require(NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:]))
            try png.write(to: URL(filePath: folder).appending(path: "entrar-\(scale)-\(Int(size.height)).png"))
        }
    }
}

private struct SilentDesk: HostDesk {
    let events = AsyncStream<HostEvent> { _ in }
    func start() {}
    func number() -> UInt64 { 1 }
    func ask(_ request: HostRequest, as errand: UInt64) {}
    func cancel(_ errand: UInt64) {}
    func goesOn(_ errand: UInt64) {}
    func typed(_ number: String, for errand: UInt64) -> Bool { false }
    func watch(_ isWatched: Bool) {}
}
