import CoreGraphics
import CoreText
import Foundation
import ImageIO
import UniformTypeIdentifiers

let sections = ["agents", "bridge", "presets", "requests", "history", "settings"]
let themes = ["light", "dark"]
let glasses = ["mica", "acrylic"]
let glassSections = ["agents", "settings"]
let themed = [
    ("agents", "dark", "nocturne-rose"), ("agents", "light", "sunlit-parchment"), ("settings", "dark", "nocturne-rose"),
    ("agents", "dark", "cathode-amber"), ("agents", "dark", "ember-hollow"), ("agents", "light", "silver-point-light"),
]
let height = 800
let gap = 24
let header = 56

struct Look {
    let mean: Double
    let spread: Double
}

func fail(_ text: String) -> Never {
    FileHandle.standardError.write(Data("side-by-side: \(text)\n".utf8))
    exit(2)
}

func load(_ path: String) -> CGImage? {
    guard let source = CGImageSourceCreateWithURL(URL(fileURLWithPath: path) as CFURL, nil) else { return nil }
    return CGImageSourceCreateImageAtIndex(source, 0, nil)
}

func look(_ image: CGImage) -> Look? {
    let side = 32
    var pixels = [UInt8](repeating: 0, count: side * side)
    let drawn = pixels.withUnsafeMutableBytes { buffer -> Bool in
        guard
            let context = CGContext(
                data: buffer.baseAddress, width: side, height: side, bitsPerComponent: 8, bytesPerRow: side,
                space: CGColorSpaceCreateDeviceGray(), bitmapInfo: CGImageAlphaInfo.none.rawValue)
        else { return false }
        context.interpolationQuality = .medium
        context.draw(image, in: CGRect(x: 0, y: 0, width: side, height: side))
        return true
    }
    guard drawn else { return nil }
    let values = pixels.map { Double($0) / 255 }
    let mean = values.reduce(0, +) / Double(values.count)
    let spread = (values.map { ($0 - mean) * ($0 - mean) }.reduce(0, +) / Double(values.count)).squareRoot()
    return Look(mean: mean, spread: spread)
}

func label(_ text: String, in context: CGContext, at point: CGPoint, size: CGFloat) {
    let font = CTFontCreateWithName("Helvetica-Bold" as CFString, size, nil)
    let color = CGColor(gray: 0.1, alpha: 1)
    let attributes = [kCTFontAttributeName: font, kCTForegroundColorAttributeName: color] as CFDictionary
    guard let string = CFAttributedStringCreate(nil, text as CFString, attributes) else { return }
    let line = CTLineCreateWithAttributedString(string)
    context.textPosition = point
    CTLineDraw(line, context)
}

func pair(_ mac: CGImage, _ windows: CGImage, title: String, glass: String?) -> CGImage? {
    func width(_ image: CGImage) -> Int { image.width * height / max(image.height, 1) }
    let left = width(mac)
    let right = width(windows)
    let total = left + right + gap * 3
    let tall = height + header + gap
    guard
        let context = CGContext(
            data: nil, width: total, height: tall, bitsPerComponent: 8, bytesPerRow: 0,
            space: CGColorSpace(name: CGColorSpace.sRGB) ?? CGColorSpaceCreateDeviceRGB(),
            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
    else { return nil }
    context.setFillColor(CGColor(gray: 0.86, alpha: 1))
    context.fill(CGRect(x: 0, y: 0, width: total, height: tall))
    context.interpolationQuality = .high
    context.draw(mac, in: CGRect(x: gap, y: gap, width: left, height: height))
    context.draw(windows, in: CGRect(x: gap * 2 + left, y: gap, width: right, height: height))
    let baseline = gap + height + 18
    label("Mac · \(title)", in: context, at: CGPoint(x: gap, y: baseline), size: 22)
    label("Windows · \(title)\(glass.map { " · \($0)" } ?? "")", in: context, at: CGPoint(x: gap * 2 + left, y: baseline), size: 22)
    return context.makeImage()
}

func save(_ image: CGImage, to path: String) -> Bool {
    guard
        let destination = CGImageDestinationCreateWithURL(
            URL(fileURLWithPath: path) as CFURL, UTType.png.identifier as CFString, 1, nil)
    else { return false }
    CGImageDestinationAddImage(destination, image, nil)
    return CGImageDestinationFinalize(destination)
}

let arguments = CommandLine.arguments
guard arguments.count == 5 else {
    fail("uso: swift scripts/side-by-side.swift <prints do Mac> <prints do Windows> <saída> <sha de 7>")
}
let (macFolder, windowsFolder, out, sha) = (arguments[1], arguments[2], arguments[3], arguments[4])
guard sha.range(of: "^[0-9a-f]{7}$", options: .regularExpression) != nil else { fail("o sha devia ter 7 letras de hexa, e é '\(sha)'.") }
do {
    try FileManager.default.createDirectory(atPath: out, withIntermediateDirectories: true)
} catch {
    fail("não criei \(out): \(error.localizedDescription)")
}

var problems: [String] = []
var looks: [String: Look] = [:]
var made: [String] = []
func makePair(
    section: String, theme: String, palette: String? = nil, windows: String, label: String, name: String, title: String, glass: String? = nil
) {
    let colors = palette.map { "-\($0)" } ?? ""
    let sides = [("Mac", "\(macFolder)/bridge-mac-\(section)-\(theme)\(colors)-\(sha).png"), (label, "\(windowsFolder)/\(windows)")]
    var images: [CGImage] = []
    for (side, path) in sides {
        guard let image = load(path) else {
            problems.append("falta o print do \(side) da aba \(section) no \(theme): \(path)")
            continue
        }
        guard let seen = look(image) else {
            problems.append("não li o print do \(side) da aba \(section) no \(theme)")
            continue
        }
        if seen.spread < 0.02 {
            problems.append(
                "o print do \(side) da aba \(section) no \(theme) é de uma cor só (média \(String(format: "%.2f", seen.mean))): a tela não foi gravada?")
        }
        looks["\(side) \(section) \(theme)\(colors)"] = seen
        images.append(image)
    }
    guard images.count == 2 else { return }
    if let joined = pair(images[0], images[1], title: title, glass: glass), save(joined, to: "\(out)/\(name)") {
        made.append(name)
    } else {
        problems.append("não montei \(name)")
    }
}

for theme in themes {
    let themeWord = theme == "dark" ? "escuro" : "claro"
    for section in sections {
        makePair(
            section: section, theme: theme, windows: "bridge-windows-\(section)-\(theme)-\(sha).png", label: "Windows",
            name: "pair-\(section)-\(theme)-\(sha).png", title: "\(section) · \(themeWord)")
    }
    makePair(
        section: "appearance", theme: theme, windows: "bridge-windows-appearance-\(theme)-\(sha).png", label: "Windows",
        name: "pair-appearance-\(theme)-\(sha).png", title: "aparência, os temas \(theme == "dark" ? "escuros" : "claros")")
    for glass in glasses {
        for section in glassSections {
            makePair(
                section: section, theme: theme, windows: "bridge-windows-glass-\(glass)-\(section)-\(theme)-\(sha).png",
                label: "Windows \(glass)", name: "pair-glass-\(glass)-\(section)-\(theme)-\(sha).png",
                title: "\(section) · \(themeWord)", glass: glass == "mica" ? "Mica" : "Acrylic")
        }
    }
}
for (section, theme, palette) in themed {
    makePair(
        section: section, theme: theme, palette: palette, windows: "bridge-windows-\(section)-\(theme)-\(palette)-\(sha).png",
        label: "Windows", name: "pair-\(section)-\(theme)-\(palette)-\(sha).png", title: "\(section) · \(palette)")
}
for side in ["Mac", "Windows"] + glasses.map({ "Windows \($0)" }) {
    for section in sections {
        guard let light = looks["\(side) \(section) light"], let dark = looks["\(side) \(section) dark"] else { continue }
        if dark.mean > light.mean - 0.05 {
            problems.append(
                "no \(side), a aba \(section) no escuro (média \(String(format: "%.2f", dark.mean))) devia ser mais escura que no claro (\(String(format: "%.2f", light.mean))): o tema não pegou?"
            )
        }
    }
}
print("side-by-side: \(made.count) pares em \(out)")
for name in made { print("  \(name)") }
if !problems.isEmpty {
    for problem in problems { FileHandle.standardError.write(Data("side-by-side: \(problem)\n".utf8)) }
    exit(1)
}
