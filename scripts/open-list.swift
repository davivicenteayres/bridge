import ApplicationServices
import Foundation

func stop(_ why: String) -> Never {
    FileHandle.standardError.write(Data("open-list: \(why)\n".utf8))
    exit(1)
}

func read(_ element: AXUIElement, _ name: String) -> CFTypeRef? {
    var value: CFTypeRef?
    return AXUIElementCopyAttributeValue(element, name as CFString, &value) == .success ? value : nil
}

func children(_ element: AXUIElement) -> [AXUIElement] { read(element, kAXChildrenAttribute) as? [AXUIElement] ?? [] }

func find(_ element: AXUIElement, _ depth: Int = 0, _ wanted: (AXUIElement) -> Bool) -> AXUIElement? {
    if wanted(element) { return element }
    guard depth < 40 else { return nil }
    for child in children(element) {
        if let found = find(child, depth + 1, wanted) { return found }
    }
    return nil
}

func role(_ element: AXUIElement) -> String { read(element, kAXRoleAttribute) as? String ?? "" }

func frame(_ element: AXUIElement) -> CGRect? {
    guard let place = read(element, kAXPositionAttribute), let size = read(element, kAXSizeAttribute),
        CFGetTypeID(place) == AXValueGetTypeID(), CFGetTypeID(size) == AXValueGetTypeID()
    else { return nil }
    var origin = CGPoint.zero
    var extent = CGSize.zero
    AXValueGetValue(unsafeDowncast(place, to: AXValue.self), .cgPoint, &origin)
    AXValueGetValue(unsafeDowncast(size, to: AXValue.self), .cgSize, &extent)
    return CGRect(origin: origin, size: extent)
}

let arguments = CommandLine.arguments
guard arguments.count == 3, let pid = Int32(arguments[1]) else { stop("uso: open-list PID COMEÇO-DO-VALOR") }
guard AXIsProcessTrusted() else { stop("este processo não tem a permissão de Acessibilidade.") }
let app = AXUIElementCreateApplication(pid)
let popup = find(app) { role($0) == kAXPopUpButtonRole && (read($0, kAXValueAttribute) as? String)?.hasPrefix(arguments[2]) == true }
guard let popup, let box = frame(popup) else { stop("não achei uma lista que comece com '\(arguments[2])'.") }
let point = CGPoint(x: box.midX, y: box.midY)
for type in [CGEventType.mouseMoved, .leftMouseDown, .leftMouseUp] {
    CGEvent(mouseEventSource: nil, mouseType: type, mouseCursorPosition: point, mouseButton: .left)?.post(tap: .cghidEventTap)
    Thread.sleep(forTimeInterval: 0.1)
}
for _ in 0..<30 {
    if let menu = find(app, 0, { role($0) == kAXMenuRole && read($0, kAXParentAttribute).map { CFEqual($0, popup) } == true }), let open = frame(menu),
        open.height > 40
    {
        print("a lista abriu com \(children(menu).count) linhas.")
        exit(0)
    }
    Thread.sleep(forTimeInterval: 0.1)
}
stop("cliquei na lista em (\(Int(point.x)), \(Int(point.y))) e ela não abriu em 3 s.")
