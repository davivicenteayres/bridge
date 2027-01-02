import AppKit
import BridgeCore
import Foundation
import SwiftUI
import Testing
import Vision

@testable import KiwiBridge

@MainActor @Suite("Nomes na lista de agentes")
struct AgentNameTests {
    static let listAtLeast = KiwiBridgeApp.leastWidth - 64

    func session(_ name: String) -> BackgroundSession {
        BackgroundSession(
            shortID: "0a1b2c3d", sessionID: "0a1b2c3d-0000-4000-8000-000000000000", name: name, cwd: "/Users/dev/code/side-project",
            kind: .background, state: .working, pid: 42, status: .busy, startedAt: Date(timeIntervalSince1970: 0))
    }

    func drawn(_ name: String, among names: [String], scale: Double = 1, width: Double = listAtLeast) throws -> Data {
        let column = NameColumn.width(of: names, scale: scale)
        let row = SessionRow(session: session(name), computer: .mac, nameWidth: column)
            .environment(AppModel(demo: true))
            .environment(\.textScale, scale)
            .modifier(DefaultFont(scale: scale))
            .frame(width: width)
        let image = try #require(ImageRenderer(content: row).cgImage)
        let name = try #require(image.cropping(to: CGRect(x: 64, y: 0, width: Int(column), height: image.height)))
        return try #require(NSBitmapImageRep(cgImage: name).tiffRepresentation)
    }

    @Test("dois nomes que só mudam no fim se distinguem na janela mínima", arguments: [1, 1.5])
    func endsStayVisible(scale: Double) throws {
        let names = ["side-project-b1", "side-project-b2"]
        #expect(try drawn(names[0], among: names, scale: scale) == drawn(names[0], among: names, scale: scale))
        #expect(try drawn(names[0], among: names, scale: scale) != drawn(names[1], among: names, scale: scale))
    }

    @Test("os botões da linha dizem o que fazem, ou ficam só com o símbolo: nunca com as palavras cortadas")
    func buttonsAreWholeOrJustTheSymbol() throws {
        let some = (1...2).map { at in
            BackgroundSession(
                shortID: "0a1b2c3\(at)", sessionID: "0a1b2c3\(at)-0000-4000-8000-000000000000", name: "side-project-b\(at)",
                cwd: "/Users/dev/code/side-project", kind: .background, state: .working, pid: 40 + at, status: .busy,
                startedAt: Date(timeIntervalSinceNow: -2400))
        }
        func read(room: Double) throws -> [String] {
            let list = BackgroundSessionList(device: .mac, sessions: some)
            let page = ComputerSection(computer: .mac, isHere: true, subtitle: "", empty: "", presets: [], sessions: list)
                .environment(AppModel(demo: true)).environment(\.textScale, 1.5).modifier(DefaultFont(scale: 1.5))
                .frame(width: room, height: 240).background(.white).environment(\.colorScheme, .light)
            let host = NSHostingView(rootView: page)
            host.frame = NSRect(x: 0, y: 0, width: room, height: 240)
            for _ in 0..<4 {
                host.layoutSubtreeIfNeeded()
                RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.05))
            }
            let bitmap = try #require(host.bitmapImageRepForCachingDisplay(in: host.bounds))
            host.cacheDisplay(in: host.bounds, to: bitmap)
            if let folder = ProcessInfo.processInfo.environment["KB_HUB_TO"] {
                try bitmap.representation(using: .png, properties: [:])?.write(to: URL(filePath: folder).appending(path: "linhas-\(Int(room)).png"))
            }
            let request = VNRecognizeTextRequest()
            request.usesLanguageCorrection = false
            try VNImageRequestHandler(cgImage: #require(bitmap.cgImage)).perform([request])
            return (request.results ?? []).compactMap { $0.topCandidates(1).first?.string }
        }
        let whole = try read(room: 1600)
        #expect(whole.filter { $0.contains("Abrir no terminal") }.count == 2, "\(whole)")
        let tight = try read(room: Self.listAtLeast)
        #expect(tight.contains { $0.contains("trabalhando") } && !tight.contains { $0.contains("Ab") }, "\(tight)")
    }

    @Test("um nome comprido corta no meio, e o fim continua à vista")
    func longNamesKeepTheEnd() throws {
        let long = String(repeating: "projeto-comprido-", count: 6)
        let names = [long + "b1", long + "b2"]
        #expect(NameColumn.width(of: names, scale: 1) == NameColumn.most)
        #expect(try drawn(names[0], among: names) != drawn(names[1], among: names))
    }

    @Test("na aba Ponte, nomes compridos que só mudam no fim se distinguem")
    func ponteKeepsTheEnd() throws {
        func drawn(_ name: String) throws -> Data {
            let token = AgentToken(token: PonteScene.Token(id: "a", name: name, role: .builder, caption: "sem tarefa")).frame(width: 110)
            let image = try #require(ImageRenderer(content: token).cgImage)
            return try #require(NSBitmapImageRep(cgImage: image).tiffRepresentation)
        }
        let names = (1...3).map { "\(DemoStory.alikeName)\($0)" }
        #expect(try drawn(names[0]) == drawn(names[0]))
        #expect(try Set(names.map(drawn)).count == 3)
    }

    @Test("a coluna cabe o nome mais comprido, e nunca fica menor que o mínimo")
    func columnFitsTheLongest() {
        #expect(NameColumn.width(of: [], scale: 1) == NameColumn.least)
        #expect(NameColumn.width(of: ["b1"], scale: 1) == NameColumn.least)
        let wide = NameColumn.width(of: ["b1", "side-project-b1"], scale: 1)
        #expect(wide > NameColumn.least && wide < NameColumn.most)
    }
}
