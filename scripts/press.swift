import ApplicationServices
import Foundation

func stop(_ why: String) -> Never {
    FileHandle.standardError.write(Data("press: \(why)\n".utf8))
    exit(1)
}

func read(_ element: AXUIElement, _ name: String) -> CFTypeRef? {
    var value: CFTypeRef?
    return AXUIElementCopyAttributeValue(element, name as CFString, &value) == .success ? value : nil
}

func children(_ element: AXUIElement) -> [AXUIElement] { read(element, kAXChildrenAttribute) as? [AXUIElement] ?? [] }

func all(_ element: AXUIElement, _ depth: Int = 0) -> [AXUIElement] {
    depth < 50 ? [element] + children(element).flatMap { all($0, depth + 1) } : [element]
}

func role(_ element: AXUIElement) -> String { read(element, kAXRoleAttribute) as? String ?? "" }

func words(_ element: AXUIElement) -> [String] {
    [kAXTitleAttribute, kAXDescriptionAttribute, kAXValueAttribute].compactMap { read(element, $0) as? String }.filter { !$0.isEmpty }
}

func isOn(_ element: AXUIElement) -> Bool { read(element, kAXEnabledAttribute) as? Bool ?? true }

func wait<T>(_ seconds: Double, _ ready: () -> T?) -> T? {
    let end = Date(timeIntervalSinceNow: seconds)
    repeat {
        if let found = ready() { return found }
        Thread.sleep(forTimeInterval: 0.2)
    } while Date.now < end
    return ready()
}

func key(_ code: CGKeyCode, typing text: String) {
    let letters = Array(text.utf16)
    for isDown in [true, false] {
        let event = CGEvent(keyboardEventSource: nil, virtualKey: code, keyDown: isDown)
        event?.keyboardSetUnicodeString(stringLength: letters.count, unicodeString: letters)
        event?.post(tap: .cghidEventTap)
        Thread.sleep(forTimeInterval: 0.02)
    }
}

let arguments = CommandLine.arguments
let usage = "uso: press PID click NOME | says TEXTO | gone TEXTO | type CAMPO TEXTO"
guard ProcessInfo.processInfo.environment["GITHUB_ACTIONS"] == "true" else {
    stop("carrega em botões e escreve no teclado de quem estiver aqui: só corre no CI.")
}
guard arguments.count >= 4, let pid = Int32(arguments[1]) else { stop(usage) }
guard AXIsProcessTrusted() else { stop("este processo não tem a permissão de Acessibilidade.") }
let app = AXUIElementCreateApplication(pid)
let (verb, name) = (arguments[2], arguments[3])
let patience = 30.0

func seen() -> String {
    let lines = all(app).map { (role($0), words($0), isOn($0)) }.filter { !$0.1.isEmpty }
    return lines.map { "  \($0.0) \($0.1.joined(separator: " | "))\($0.2 ? "" : " (apagado)")" }.joined(separator: "\n")
}

func has(_ text: String) -> Bool { all(app).contains { words($0).contains { $0.contains(text) } } }

switch verb {
case "click":
    let buttons = { all(app).filter { role($0) == kAXButtonRole && words($0).contains(name) } }
    let found = wait(patience) {
        let on = buttons().filter(isOn)
        return on.count == 1 ? on[0] : nil
    }
    guard let found else {
        stop("devia haver um só botão '\(name)' aceso, e há \(buttons().filter(isOn).count) de \(buttons().count). O que se vê:\n\(seen())")
    }
    let pressed = AXUIElementPerformAction(found, kAXPressAction as CFString)
    guard pressed == .success || pressed == .cannotComplete else { stop("o botão '\(name)' não se deixou carregar (\(pressed.rawValue)).") }
case "says":
    guard wait(patience, { has(name) ? true : nil }) != nil else { stop("a janela devia dizer '\(name)'. O que se vê:\n\(seen())") }
case "gone":
    guard wait(patience, { has(name) ? nil : true }) != nil else { stop("'\(name)' devia ter saído da janela. O que se vê:\n\(seen())") }
case "type":
    guard arguments.count == 5 else { stop(usage) }
    let field = wait(patience) {
        all(app).first { [kAXTextAreaRole, kAXTextFieldRole].contains(role($0)) && words($0).contains(name) }
    }
    guard let field else { stop("não achei o campo '\(name)'. O que se vê:\n\(seen())") }
    AXUIElementSetAttributeValue(field, kAXFocusedAttribute as CFString, kCFBooleanTrue)
    guard wait(5, { read(field, kAXFocusedAttribute) as? Bool == true ? true : nil }) != nil else { stop("o campo '\(name)' não aceitou o cursor.") }
    for letter in arguments[4] { key(0, typing: String(letter)) }
    guard wait(5, { read(field, kAXValueAttribute) as? String == arguments[4] ? true : nil }) != nil else {
        stop("o campo '\(name)' ficou com '\(read(field, kAXValueAttribute) as? String ?? "")'.")
    }
default: stop(usage)
}
