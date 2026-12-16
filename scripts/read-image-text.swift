import AppKit
import Foundation
import Vision

func fail(_ message: String) -> Never {
    FileHandle.standardError.write(Data((message + "\n").utf8))
    exit(1)
}

guard CommandLine.arguments.count == 2 else {
    fail("uso: swift scripts/read-image-text.swift imagem.png")
}
let path = CommandLine.arguments[1]
guard let image = NSImage(contentsOfFile: path),
    let picture = image.cgImage(forProposedRect: nil, context: nil, hints: nil)
else {
    fail("não consegui abrir a imagem \(path)")
}

let request = VNRecognizeTextRequest()
request.recognitionLevel = .accurate
request.recognitionLanguages = ["pt-BR", "en-US"]
request.usesLanguageCorrection = false

do {
    try VNImageRequestHandler(cgImage: picture, options: [:]).perform([request])
} catch {
    fail("não consegui ler o texto de \(path): \(error.localizedDescription)")
}

for observation in request.results ?? [] {
    if let best = observation.topCandidates(1).first {
        print(best.string)
    }
}
