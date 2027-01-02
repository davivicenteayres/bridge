import AppKit
import Vision

let words = Array(CommandLine.arguments.dropFirst())
guard words.count == 2, let data = NSImage(contentsOfFile: words[0])?.tiffRepresentation, let image = NSBitmapImageRep(data: data),
    let picture = image.cgImage
else {
    print("measure-button: uso: measure-button IMAGEM PALAVRAS")
    exit(2)
}
let least = 4.5

func plain(_ text: String) -> String {
    text.folding(options: [.caseInsensitive, .diacriticInsensitive], locale: nil).filter { $0.isLetter || $0.isNumber }
}

struct Dot: Hashable {
    let red: Int
    let green: Int
    let blue: Int

    var light: Double {
        func linear(_ part: Int) -> Double {
            let value = Double(part) / 255
            return value <= 0.04045 ? value / 12.92 : pow((value + 0.055) / 1.055, 2.4)
        }
        return 0.2126 * linear(red) + 0.7152 * linear(green) + 0.0722 * linear(blue)
    }

    var isColored: Bool { max(red, green, blue) - min(red, green, blue) > 60 }

    func against(_ other: Dot) -> Double { (max(light, other.light) + 0.05) / (min(light, other.light) + 0.05) }
}

func dots(in box: CGRect) -> [Dot: Int] {
    let (wide, high) = (Double(image.pixelsWide), Double(image.pixelsHigh))
    var found: [Dot: Int] = [:]
    for y in Int((1 - box.maxY) * high)..<Int((1 - box.minY) * high) {
        for x in Int(box.minX * wide)..<Int(box.maxX * wide) {
            guard let color = image.colorAt(x: x, y: y) else { continue }
            let dot = Dot(
                red: Int((color.redComponent * 255).rounded()), green: Int((color.greenComponent * 255).rounded()),
                blue: Int((color.blueComponent * 255).rounded()))
            found[dot, default: 0] += 1
        }
    }
    return found
}

let asks = VNRecognizeTextRequest()
asks.recognitionLevel = .accurate
asks.recognitionLanguages = ["pt-BR", "en-US"]
asks.usesLanguageCorrection = false
try VNImageRequestHandler(cgImage: picture).perform([asks])
let name = URL(filePath: words[0]).lastPathComponent
var measured: [Double] = []
for seen in asks.results ?? [] {
    guard let read = seen.topCandidates(1).first, plain(read.string) == plain(words[1]) else { continue }
    let found = dots(in: seen.boundingBox)
    guard let back = found.max(by: { $0.value < $1.value })?.key, back.isColored else { continue }
    let strong = found.filter { $0.value > 1 }.keys.map { $0.against(back) }
    guard let best = strong.max() else { continue }
    measured.append(best)
}
guard let worst = measured.min() else {
    print("measure-button: em \(name) não achei um botão colorido que diga '\(words[1])'.")
    exit(1)
}
let shown = String(format: "%.2f", worst)
guard worst >= least else {
    print("measure-button: em \(name), '\(words[1])' tem \(shown) de contraste, abaixo de \(least).")
    exit(1)
}
print("measure-button: em \(name), '\(words[1])' tem \(shown) de contraste.")
