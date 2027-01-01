import AppKit
import BridgeCore
import SwiftUI

struct WithCommand: View {
    let line: String

    init(_ line: String) { self.line = line }

    var body: some View {
        guard let command = HostCommand.within(line), let found = line.range(of: command, options: .backwards) else { return Text(verbatim: line) }
        let shown = Text(verbatim: command).monospaced()
        return Text("\(Text(verbatim: String(line[..<found.lowerBound])))\(shown)\(Text(verbatim: String(line[found.upperBound...])))")
    }
}

extension HostCommand {
    static func marked(_ line: String) -> Text {
        line.split(separator: "`", omittingEmptySubsequences: false).enumerated().reduce(Text(verbatim: "")) { said, piece in
            let words = Text(verbatim: String(piece.element))
            return Text("\(said)\(piece.offset.isMultiple(of: 2) ? words : words.monospaced())")
        }
    }
}

struct CopyCommand: View {
    let line: String
    @State private var isCopied = false

    init(_ line: String) { self.line = line }

    var body: some View {
        if let command = HostCommand.within(line) {
            GrowingButton(isCopied ? "Copiado" : "Copiar") {
                NSPasteboard.general.clearContents()
                isCopied = NSPasteboard.general.setString(command, forType: .string)
            }
            .buttonStyle(.glass)
            .help("Copiar \(command)")
        }
    }
}
