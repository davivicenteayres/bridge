import ApplicationServices
import Foundation

func stop(_ why: String) -> Never {
    FileHandle.standardError.write(Data("read-window: \(why)\n".utf8))
    exit(1)
}

func read(_ element: AXUIElement, _ name: String) -> CFTypeRef? {
    var value: CFTypeRef?
    return AXUIElementCopyAttributeValue(element, name as CFString, &value) == .success ? value : nil
}

func texts(_ element: AXUIElement, _ depth: Int = 0) -> [String] {
    let names = [kAXTitleAttribute, kAXValueAttribute, kAXDescriptionAttribute, kAXHelpAttribute, kAXPlaceholderValueAttribute]
    let own = names.compactMap { read(element, $0) as? String }
    guard depth < 60 else { return own }
    let children = read(element, kAXChildrenAttribute) as? [AXUIElement] ?? []
    return own + children.flatMap { texts($0, depth + 1) }
}

guard CommandLine.arguments.count == 2, let pid = Int32(CommandLine.arguments[1]) else { stop("uso: read-window PID") }
guard AXIsProcessTrusted() else { stop("este processo não tem a permissão de Acessibilidade.") }
let app = AXUIElementCreateApplication(pid)
let windows = read(app, kAXWindowsAttribute) as? [AXUIElement] ?? []
guard !windows.isEmpty else { stop("o app \(pid) não mostra janela nenhuma.") }
let menus = (read(app, kAXChildrenAttribute) as? [AXUIElement] ?? []).filter { read($0, kAXRoleAttribute) as? String == kAXMenuBarRole }
guard !menus.isEmpty else { stop("o app \(pid) não mostra os menus dele.") }
for text in (windows + menus).flatMap({ texts($0) }) {
    let line = text.split(whereSeparator: \.isWhitespace).joined(separator: " ")
    if !line.isEmpty { print(line) }
}
