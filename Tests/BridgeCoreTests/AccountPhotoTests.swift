import CoreGraphics
import Foundation
import ImageIO
import Testing
import UniformTypeIdentifiers

@testable import BridgeCore

@Suite("A foto da conta")
struct AccountPhotoTests {
    private func picture(_ width: Int, _ height: Int, as type: UTType = .png, turned: Int = 1, draw: (CGContext) -> Void) throws -> Data {
        let space = try #require(CGColorSpace(name: CGColorSpace.sRGB))
        let pen = try #require(
            CGContext(
                data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: 0, space: space,
                bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue))
        draw(pen)
        let data = NSMutableData()
        let into = try #require(CGImageDestinationCreateWithData(data, type.identifier as CFString, 1, nil))
        CGImageDestinationAddImage(into, try #require(pen.makeImage()), [kCGImagePropertyOrientation: turned] as CFDictionary)
        #expect(CGImageDestinationFinalize(into))
        return data as Data
    }

    private func dot(_ photo: AccountPhoto, _ x: Int, _ y: Int) -> [Int] {
        let at = (y * AccountPhoto.side + x) * 3
        return photo.dots[at..<at + 3].map { $0 > 127 ? 1 : 0 }
    }

    private func paint(_ pen: CGContext, _ red: Double, _ green: Double, _ blue: Double, _ box: CGRect) {
        pen.setFillColor(CGColor(srgbRed: red, green: green, blue: blue, alpha: 1))
        pen.fill(box)
    }

    @Test("fica o meio, de cima pra baixo, e volta igual do texto", arguments: [UTType.png, .jpeg, .heic])
    func theMiddleStays(type: UTType) throws {
        let photo = try AccountPhoto(
            data: picture(600, 200, as: type) { pen in
                paint(pen, 0, 0, 1, CGRect(x: 0, y: 0, width: 600, height: 200))
                paint(pen, 1, 0, 0, CGRect(x: 200, y: 100, width: 200, height: 100))
                paint(pen, 0, 1, 0, CGRect(x: 200, y: 0, width: 200, height: 100))
            })
        #expect(dot(photo, 5, 5) == [1, 0, 0] && dot(photo, 122, 5) == [1, 0, 0])
        #expect(dot(photo, 5, 122) == [0, 1, 0] && dot(photo, 122, 122) == [0, 1, 0])
        #expect(photo.packed.utf8.count == 65_536 && AccountPhoto(packed: photo.packed) == photo && photo.image != nil)
    }

    @Test("a foto guardada de lado aparece direita, e o transparente vira branco")
    func turnedAndClear() throws {
        let turned = try AccountPhoto(
            data: picture(400, 400, as: .jpeg, turned: 6) { pen in
                paint(pen, 0, 0, 1, CGRect(x: 0, y: 0, width: 400, height: 400))
                paint(pen, 1, 0, 0, CGRect(x: 0, y: 0, width: 200, height: 400))
            })
        #expect(dot(turned, 64, 5) == [1, 0, 0] && dot(turned, 64, 122) == [0, 0, 1])
        #expect(dot(try AccountPhoto(data: picture(200, 200) { _ in }), 64, 64) == [1, 1, 1])
    }

    @Test("o que não é imagem, ou é grande demais, diz porquê")
    func refused() throws {
        #expect(throws: AccountPhoto.Problem.notOpened) { try AccountPhoto(data: Data("olá".utf8)) }
        var huge = try picture(10, 10) { _ in }
        huge.replaceSubrange(16..<24, with: [0, 0, 0x4e, 0x20, 0, 0, 0x4e, 0x20])
        #expect(throws: (any Error).self) { try AccountPhoto(data: huge) }
        #expect(AccountPhoto(packed: "abcd") == nil && AccountPhoto(packed: String(repeating: "<", count: 65_536)) == nil)
    }
}
