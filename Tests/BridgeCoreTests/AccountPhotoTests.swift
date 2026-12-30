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

    private func dot(_ photo: HostPhoto, _ x: Int, _ y: Int) -> [Int] {
        let at = (y * HostPhoto.side + x) * 3
        return photo.pixels[at..<at + 3].map { $0 > 127 ? 1 : 0 }
    }

    private func paint(_ pen: CGContext, _ red: Double, _ green: Double, _ blue: Double, _ box: CGRect) {
        pen.setFillColor(CGColor(srgbRed: red, green: green, blue: blue, alpha: 1))
        pen.fill(box)
    }

    @Test("fica o meio, de cima pra baixo", arguments: [UTType.png, .jpeg, .heic])
    func theMiddleStays(type: UTType) throws {
        let photo = try HostPhoto(
            data: picture(600, 200, as: type) { pen in
                paint(pen, 0, 0, 1, CGRect(x: 0, y: 0, width: 600, height: 200))
                paint(pen, 1, 0, 0, CGRect(x: 200, y: 100, width: 200, height: 100))
                paint(pen, 0, 1, 0, CGRect(x: 200, y: 0, width: 200, height: 100))
            })
        #expect(dot(photo, 5, 5) == [1, 0, 0] && dot(photo, 122, 5) == [1, 0, 0])
        #expect(dot(photo, 5, 122) == [0, 1, 0] && dot(photo, 122, 122) == [0, 1, 0])
        #expect(photo.image != nil)
    }

    @Test("a foto guardada de lado aparece direita, e o transparente vira branco")
    func turnedAndClear() throws {
        let turned = try HostPhoto(
            data: picture(400, 400, as: .jpeg, turned: 6) { pen in
                paint(pen, 0, 0, 1, CGRect(x: 0, y: 0, width: 400, height: 400))
                paint(pen, 1, 0, 0, CGRect(x: 0, y: 0, width: 200, height: 400))
            })
        #expect(dot(turned, 64, 5) == [1, 0, 0] && dot(turned, 64, 122) == [0, 0, 1])
        #expect(dot(try HostPhoto(data: picture(200, 200) { _ in }), 64, 64) == [1, 1, 1])
    }

    @Test("o que não é imagem, ou é grande demais, diz porquê")
    func refused() throws {
        #expect(throws: HostPhoto.Problem.notOpened) { try HostPhoto(data: Data("olá".utf8)) }
        var huge = try picture(10, 10) { _ in }
        huge.replaceSubrange(16..<24, with: [0, 0, 0x4e, 0x20, 0, 0, 0x4e, 0x20])
        #expect(throws: (any Error).self) { try HostPhoto(data: huge) }
    }

    @Test("a foto que vem da internet só abre pequena, e sendo o que o anfitrião disse")
    func ofTheAccount() throws {
        let blue = { (pen: CGContext) in paint(pen, 0, 0, 1, CGRect(x: 0, y: 0, width: 600, height: 600)) }
        #expect(HostPhoto(ofAccount: try picture(128, 128, draw: blue), .png).map { dot($0, 64, 64) } == [0, 0, 1])
        #expect(HostPhoto(ofAccount: try picture(512, 512, as: .jpeg, draw: blue), .jpeg) != nil)
        #expect(HostPhoto(ofAccount: try picture(128, 128, draw: blue), .jpeg) == nil)
        #expect(HostPhoto(ofAccount: try picture(513, 100, draw: blue), .png) == nil)
        #expect(HostPhoto(ofAccount: try picture(128, 128, as: .heic, draw: blue), .jpeg) == nil)
        #expect(HostPhoto(ofAccount: try picture(128, 128, as: .gif, draw: blue), .png) == nil)
        #expect(HostPhoto(ofAccount: Data("<svg xmlns='http://www.w3.org/2000/svg'/>".utf8), .png) == nil)
        let long = try picture(128, 128, draw: blue) + Data(count: HostPhoto.accountBytes)
        #expect(HostPhoto(ofAccount: long, .png) == nil)
        let turned = try picture(200, 200, as: .jpeg, turned: 6) { pen in
            paint(pen, 0, 0, 1, CGRect(x: 0, y: 0, width: 200, height: 200))
            paint(pen, 1, 0, 0, CGRect(x: 0, y: 0, width: 100, height: 200))
        }
        #expect(HostPhoto(ofAccount: turned, .jpeg).map { dot($0, 64, 5) } == [1, 0, 0])
    }
}
