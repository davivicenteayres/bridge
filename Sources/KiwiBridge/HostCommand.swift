import AppKit
import BridgeCore
import SwiftUI

struct WithCommand: View {
    let line: String
    let also: String?

    init(_ line: String, also: String? = nil) { (self.line, self.also) = (line, also) }

    var body: some View {
        guard let command = HostCommand.within(line, also: also), let found = line.range(of: command, options: .backwards) else { return Text(verbatim: line) }
        let shown = Text(verbatim: command).monospaced()
        return Text("\(Text(verbatim: String(line[..<found.lowerBound])))\(shown)\(Text(verbatim: String(line[found.upperBound...])))")
    }
}

struct CopyCommand: View {
    let line: String
    let also: String?
    @State private var isCopied = false

    init(_ line: String, also: String? = nil) { (self.line, self.also) = (line, also) }

    var body: some View {
        if let command = HostCommand.within(line, also: also) {
            GrowingButton(isCopied ? "Copiado" : "Copiar") {
                NSPasteboard.general.clearContents()
                isCopied = NSPasteboard.general.setString(command, forType: .string)
            }
            .buttonStyle(.glass)
            .help("Copiar \(command)")
        }
    }
}
