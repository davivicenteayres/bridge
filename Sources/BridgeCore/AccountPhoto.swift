import CoreGraphics
import Foundation
import ImageIO

extension HostPhoto {
    public enum Problem: Error, Equatable {
        case notOpened, tooBig

        public var line: String {
            switch self {
            case .notOpened: "Não consegui abrir essa imagem. Escolha outra."
            case .tooBig: "Essa imagem é grande demais."
            }
        }
    }

    public enum Kind: String, Sendable, Decodable {
        case png, jpeg

        fileprivate var start: [UInt8] {
            switch self {
            case .png: [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]
            case .jpeg: [0xff, 0xd8, 0xff]
            }
        }

        fileprivate var type: String {
            switch self {
            case .png: "public.png"
            case .jpeg: "public.jpeg"
            }
        }
    }

    static let accountBytes = 128 * 1024
    static let accountSide = 512
    static let mostBytes = 50 * 1024 * 1024
    static let mostDots = 50_000_000

    public init(file: URL) throws(Problem) {
        guard let bytes = try? file.resourceValues(forKeys: [.fileSizeKey]).fileSize else { throw .notOpened }
        guard bytes <= Self.mostBytes else { throw .tooBig }
        guard let data = try? Data(contentsOf: file) else { throw .notOpened }
        try self.init(data: data)
    }

    public init?(ofAccount data: Data, _ kind: Kind) {
        guard data.count <= Self.accountBytes, data.starts(with: kind.start) else { return nil }
        guard let photo = try? Self(data: data, only: kind, mostSide: Self.accountSide) else { return nil }
        self = photo
    }

    init(data: Data, only kind: Kind? = nil, mostSide: Int = .max) throws(Problem) {
        guard let source = CGImageSourceCreateWithData(data as CFData, [kCGImageSourceShouldCache: false] as CFDictionary),
            kind == nil || CGImageSourceGetType(source) as String? == kind?.type,
            let about = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as NSDictionary?,
            let width = about[kCGImagePropertyPixelWidth] as? Int, let height = about[kCGImagePropertyPixelHeight] as? Int, width > 0, height > 0
        else { throw .notOpened }
        let (all, isHuge) = width.multipliedReportingOverflow(by: height)
        guard !isHuge, all <= Self.mostDots, max(width, height) <= mostSide else { throw .tooBig }
        let longest = min(max(width, height), (2 * Self.side * max(width, height) + min(width, height) - 1) / min(width, height))
        let small: [CFString: CFTypeRef] = [
            kCGImageSourceCreateThumbnailFromImageAlways: kCFBooleanTrue, kCGImageSourceCreateThumbnailWithTransform: kCFBooleanTrue,
            kCGImageSourceThumbnailMaxPixelSize: longest as CFNumber,
        ]
        guard let image = CGImageSourceCreateThumbnailAtIndex(source, 0, small as CFDictionary), let photo = Self.middle(of: image).flatMap(Self.init(pixels:))
        else {
            throw .notOpened
        }
        self = photo
    }

    private static func middle(of image: CGImage) -> Data? {
        guard let space = CGColorSpace(name: CGColorSpace.sRGB),
            let pen = CGContext(
                data: nil, width: side, height: side, bitsPerComponent: 8, bytesPerRow: side * 4, space: space,
                bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)
        else { return nil }
        let square = CGRect(x: 0, y: 0, width: side, height: side)
        let scale = Double(side) / Double(min(image.width, image.height))
        let size = CGSize(width: Double(image.width) * scale, height: Double(image.height) * scale)
        pen.setFillColor(CGColor(srgbRed: 1, green: 1, blue: 1, alpha: 1))
        pen.fill(square)
        pen.interpolationQuality = .high
        pen.draw(image, in: CGRect(origin: CGPoint(x: (square.width - size.width) / 2, y: (square.height - size.height) / 2), size: size))
        guard let drawn = pen.data else { return nil }
        let bytes = UnsafeRawBufferPointer(start: drawn, count: side * side * 4)
        var dots = Data(capacity: side * side * 3)
        for at in stride(from: 0, to: bytes.count, by: 4) { dots.append(contentsOf: bytes[at..<at + 3]) }
        return dots
    }

    public var image: CGImage? {
        guard let from = CGDataProvider(data: pixels as CFData), let space = CGColorSpace(name: CGColorSpace.sRGB) else { return nil }
        return CGImage(
            width: Self.side, height: Self.side, bitsPerComponent: 8, bitsPerPixel: 24, bytesPerRow: Self.side * 3, space: space,
            bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.none.rawValue), provider: from, decode: nil, shouldInterpolate: true,
            intent: .defaultIntent)
    }
}
