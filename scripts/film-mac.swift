import AppKit
import ApplicationServices

struct Spoken: Decodable {
    let en: String
    let pt: String

    init(from decoder: Decoder) throws {
        if let one = try? decoder.singleValueContainer().decode(String.self) {
            (en, pt) = (one, one)
        } else {
            let both = try decoder.container(keyedBy: Key.self)
            (en, pt) = (try both.decode(String.self, forKey: .en), try both.decode(String.self, forKey: .pt))
        }
    }

    enum Key: CodingKey { case en, pt }

    func callAsFunction(_ language: String) -> String { language == "pt" ? pt : en }
}

struct Step: Decodable {
    let scene: String?
    let hold: Double?
    let press: Spoken?
    let choose: Spoken?
    let option: String?
    let type: Spoken?
    let into: Spoken?
}

struct Mark: Encodable {
    let scene: String
    let from: Double
}

struct Film: Encodable {
    let marks: [Mark]
    let end: Double
    let window: [Int]
}

func stop(_ why: String) -> Never {
    FileHandle.standardError.write(Data("film-mac: \(why)\n".utf8))
    exit(1)
}

let arguments = CommandLine.arguments
guard ProcessInfo.processInfo.environment["GITHUB_ACTIONS"] == "true" else { stop("mexe no rato e no teclado de quem estiver aqui: só corre no CI.") }
guard arguments.count == 6, let pid = Int32(arguments[1]), ["en", "pt"].contains(arguments[3]) else {
    stop("uso: film-mac PID CENAS.json en|pt place|film SAIDA.json")
}
guard AXIsProcessTrusted() else { stop("este processo não tem a permissão de Acessibilidade.") }
let (language, verb) = (arguments[3], arguments[4])
let app = AXUIElementCreateApplication(pid)
AXUIElementSetMessagingTimeout(app, 1)

func read(_ element: AXUIElement, _ name: String) -> CFTypeRef? {
    var value: CFTypeRef?
    return AXUIElementCopyAttributeValue(element, name as CFString, &value) == .success ? value : nil
}

func all(_ element: AXUIElement, _ depth: Int = 0) -> [AXUIElement] {
    let below = read(element, kAXChildrenAttribute) as? [AXUIElement] ?? []
    return depth < 50 ? [element] + below.flatMap { all($0, depth + 1) } : [element]
}

func role(_ element: AXUIElement) -> String { read(element, kAXRoleAttribute) as? String ?? "" }

func words(_ element: AXUIElement) -> [String] {
    [kAXTitleAttribute, kAXDescriptionAttribute, kAXHelpAttribute].compactMap { read(element, $0) as? String }.filter { !$0.isEmpty }
}

func box(_ element: AXUIElement) -> CGRect? {
    guard let at = read(element, kAXPositionAttribute), let size = read(element, kAXSizeAttribute), CFGetTypeID(at) == AXValueGetTypeID(),
        CFGetTypeID(size) == AXValueGetTypeID()
    else { return nil }
    var box = CGRect.zero
    AXValueGetValue(unsafeDowncast(at, to: AXValue.self), .cgPoint, &box.origin)
    AXValueGetValue(unsafeDowncast(size, to: AXValue.self), .cgSize, &box.size)
    return box.isEmpty ? nil : box
}

func window() -> AXUIElement {
    guard let found = (read(app, kAXWindowsAttribute) as? [AXUIElement])?.first(where: { read($0, kAXSubroleAttribute) as? String == kAXStandardWindowSubrole })
    else { stop("a Bridge não tem janela.") }
    return found
}

let wantedSize = CGSize(width: 1280, height: 800)
let pressable = [kAXButtonRole, kAXRadioButtonRole, kAXPopUpButtonRole, kAXMenuButtonRole]
let writable = [kAXTextAreaRole, kAXTextFieldRole]

func find(_ name: String, among roles: [String]) -> AXUIElement? {
    let tree = all(app)
    let over = tree.last { [kAXSheetRole, kAXPopoverRole].contains(role($0)) }
    let those = (over.map { all($0) } ?? tree).filter { roles.contains(role($0)) && (read($0, kAXEnabledAttribute) as? Bool ?? true) && box($0) != nil }
    return those.first { words($0).contains(name) } ?? those.first { words($0).contains { $0.hasPrefix(name) } }
}

func seen() -> String { all(app).filter { !words($0).isEmpty }.map { "  \(role($0)) \(words($0).joined(separator: " | "))" }.joined(separator: "\n") }

func now() -> Double { ProcessInfo.processInfo.systemUptime }

func rest(_ seconds: Double) { Thread.sleep(forTimeInterval: seconds) }

var mouse = CGPoint.zero

func post(_ kind: CGEventType, _ at: CGPoint) {
    CGEvent(mouseEventSource: nil, mouseType: kind, mouseCursorPosition: at, mouseButton: .left)?.post(tap: .cghidEventTap)
}

func wait(for name: String, among roles: [String]) -> AXUIElement {
    let end = now() + 10
    repeat {
        if let one = find(name, among: roles) { return one }
        rest(0.05)
    } while now() < end
    stop("não há '\(name)'. O que se vê:\n\(seen())")
}

func goTo(_ element: AXUIElement, _ name: String) {
    let frame = box(window()) ?? .zero
    if let at = box(element), at.maxY > frame.maxY - 40 {
        AXUIElementPerformAction(element, "AXScrollToVisible" as CFString)
        rest(0.3)
    }
    guard let to = box(element) else { stop("'\(name)' saiu do ecrã.") }
    let (from, end) = (mouse, CGPoint(x: to.minX + min(to.width / 2, 400), y: to.midY))
    let lasts = min(0.9, 0.35 + hypot(end.x - from.x, end.y - from.y) / 1600)
    let start = now()
    while true {
        let t = min(1, (now() - start) / lasts)
        let eased = t * t * t * (t * (t * 6 - 15) + 10)
        mouse = CGPoint(x: from.x + (end.x - from.x) * eased, y: from.y + (end.y - from.y) * eased)
        post(.mouseMoved, mouse)
        if t == 1 { return }
        rest(1.0 / 120)
    }
}

func click() {
    post(.leftMouseDown, mouse)
    rest(0.1)
    post(.leftMouseUp, mouse)
}

func write(_ text: String) {
    for letter in text {
        let units = Array(String(letter).utf16)
        for isDown in [true, false] {
            let event = CGEvent(keyboardEventSource: nil, virtualKey: 0, keyDown: isDown)
            event?.keyboardSetUnicodeString(stringLength: units.count, unicodeString: units)
            event?.flags = []
            event?.post(tap: .cghidEventTap)
        }
        rest(0.05)
    }
}

func place() {
    let one = window()
    var (at, size) = (CGPoint(x: 160, y: 50), wantedSize)
    if let value = AXValueCreate(.cgPoint, &at) { AXUIElementSetAttributeValue(one, kAXPositionAttribute as CFString, value) }
    if let value = AXValueCreate(.cgSize, &size) { AXUIElementSetAttributeValue(one, kAXSizeAttribute as CFString, value) }
    NSRunningApplication(processIdentifier: pid)?.activate()
    rest(1)
    guard let got = box(one) else { stop("a janela não diz onde está.") }
    mouse = CGPoint(x: got.minX + 640, y: got.minY + 720)
    post(.mouseMoved, mouse)
    print("\(Int(got.width)):\(Int(got.height)):\(Int(got.minX)):\(Int(got.minY))")
}

func film() throws {
    let steps = try JSONDecoder().decode([Step].self, from: Data(contentsOf: URL(filePath: arguments[2])))
    guard let frame = box(window()) else { stop("a janela não diz onde está.") }
    mouse = CGEvent(source: nil)?.location ?? CGPoint(x: frame.minX + 640, y: frame.minY + 720)
    var marks: [Mark] = []
    for step in steps {
        if let scene = step.scene { marks.append(Mark(scene: scene, from: now())) }
        if let name = step.press?(language) {
            goTo(wait(for: name, among: pressable), name)
            click()
        }
        if let name = step.choose?(language), let option = step.option {
            goTo(wait(for: name, among: [kAXPopUpButtonRole]), name)
            click()
            rest(0.5)
            goTo(wait(for: option, among: [kAXMenuItemRole]), option)
            click()
        }
        if let text = step.type?(language) {
            if let field = step.into?(language) {
                goTo(wait(for: field, among: writable), field)
                click()
                rest(0.2)
            }
            write(text)
        }
        if let seconds = step.hold { rest(seconds) }
    }
    let film = Film(marks: marks, end: now(), window: [frame.width, frame.height, frame.minX, frame.minY].map { Int($0) })
    try JSONEncoder().encode(film).write(to: URL(filePath: arguments[5]))
}

switch verb {
case "place": place()
case "film": try film()
default: stop("não conheço '\(verb)'.")
}
