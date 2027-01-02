import AppKit
import Vision

func stop(_ why: String) -> Never {
    FileHandle.standardError.write(Data("read-picture: \(why)\n".utf8))
    exit(1)
}

func plant(_ words: String, on picture: CGImage) -> CGImage? {
    let space = CGColorSpaceCreateDeviceRGB()
    let info = CGImageAlphaInfo.premultipliedLast.rawValue
    guard let page = CGContext(data: nil, width: picture.width, height: picture.height, bitsPerComponent: 8, bytesPerRow: 0, space: space, bitmapInfo: info)
    else { return nil }
    page.draw(picture, in: CGRect(x: 0, y: 0, width: picture.width, height: picture.height))
    let box = NSRect(x: picture.width / 2 - 90, y: picture.height / 2, width: 180, height: 24)
    let style = NSMutableParagraphStyle()
    style.lineBreakMode = .byTruncatingTail
    NSGraphicsContext.current = NSGraphicsContext(cgContext: page, flipped: false)
    NSColor.white.setFill()
    NSRect(x: 0, y: box.minY - 24, width: CGFloat(picture.width), height: box.height + 48).fill()
    (words as NSString).draw(in: box, withAttributes: [.font: NSFont.systemFont(ofSize: 13), .foregroundColor: NSColor.black, .paragraphStyle: style])
    return page.makeImage()
}

let arguments = CommandLine.arguments
guard arguments.count == 2 || arguments.count == 3 else { stop("uso: read-picture IMAGEM [FRASE A PÔR CORTADA NA IMAGEM]") }
guard let picture = NSImage(contentsOfFile: arguments[1])?.cgImage(forProposedRect: nil, context: nil, hints: nil) else {
    stop("não li a imagem \(arguments[1]).")
}
let asked = arguments.count == 3 ? plant(arguments[2], on: picture) : picture
guard let asked else { stop("não consegui pôr a frase na imagem.") }
let request = VNRecognizeTextRequest()
request.recognitionLevel = .accurate
request.usesLanguageCorrection = false
request.recognitionLanguages = ["en-US"]
do { try VNImageRequestHandler(cgImage: asked).perform([request]) } catch { stop("o macOS não leu o texto da imagem: \(error.localizedDescription)") }
let lines = (request.results ?? []).compactMap { $0.topCandidates(1).first?.string }
guard lines.count >= 5 else { stop("só li \(lines.count) linha(s) em \(arguments[1]): assim não provo nada.") }
for line in lines where line.contains("…") || line.contains("..") { print(line) }
