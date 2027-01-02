import ApplicationServices
import Foundation

func stop(_ why: String) -> Never {
    FileHandle.standardError.write(Data("choose-photo: \(why)\n".utf8))
    exit(1)
}

func read(_ element: AXUIElement, _ name: String) -> CFTypeRef? {
    var value: CFTypeRef?
    return AXUIElementCopyAttributeValue(element, name as CFString, &value) == .success ? value : nil
}

func find(_ element: AXUIElement, _ depth: Int = 0, _ wanted: (AXUIElement) -> Bool) -> AXUIElement? {
    if wanted(element) { return element }
    guard depth < 40 else { return nil }
    for child in read(element, kAXChildrenAttribute) as? [AXUIElement] ?? [] {
        if let found = find(child, depth + 1, wanted) { return found }
    }
    return nil
}

func role(_ element: AXUIElement) -> String { read(element, kAXRoleAttribute) as? String ?? "" }

func wait(_ seconds: Double, _ ready: () -> Bool) -> Bool {
    let end = Date(timeIntervalSinceNow: seconds)
    while Date.now < end {
        if ready() { return true }
        Thread.sleep(forTimeInterval: 0.2)
    }
    return ready()
}

func press(_ key: CGKeyCode, _ flags: CGEventFlags = [], typing text: String? = nil) {
    for isDown in [true, false] {
        guard let event = CGEvent(keyboardEventSource: nil, virtualKey: key, keyDown: isDown) else { continue }
        event.flags = flags
        if let text {
            let letters = Array(text.utf16)
            event.keyboardSetUnicodeString(stringLength: letters.count, unicodeString: letters)
        }
        event.post(tap: .cghidEventTap)
        Thread.sleep(forTimeInterval: 0.03)
    }
}

let arguments = CommandLine.arguments
guard arguments.count == 3, let pid = Int32(arguments[1]) else { stop("uso: choose-photo PID ARQUIVO") }
guard ProcessInfo.processInfo.environment["GITHUB_ACTIONS"] == "true" else { stop("escreve no teclado de quem estiver aqui: só corre no CI.") }
guard AXIsProcessTrusted() else { stop("este processo não tem a permissão de Acessibilidade.") }
let app = AXUIElementCreateApplication(pid)
func button(_ names: [String]) -> AXUIElement? {
    find(app) { element in
        role(element) == kAXButtonRole && [kAXTitleAttribute, kAXDescriptionAttribute].contains { (read(element, $0) as? String).map(names.contains) == true }
    }
}
func panel() -> AXUIElement? { find(app) { role($0) == kAXSheetRole || read($0, kAXSubroleAttribute) as? String == kAXDialogSubrole } }

let (change, remove) = (["Trocar foto…", "Change photo…"], ["Tirar a foto", "Remove photo"])
guard button(remove) == nil else { stop("a demonstração já começou com uma foto, e assim a prova não prova nada.") }
guard let swap = button(change) else { stop("não achei o botão 'Trocar foto…'.") }
let pressed = AXUIElementPerformAction(swap, kAXPressAction as CFString)
guard pressed == .success || pressed == .cannotComplete else { stop("o 'Trocar foto…' não se deixou apertar (\(pressed.rawValue)).") }
guard wait(20, { panel() != nil }) else { stop("o 'Trocar foto…' devia abrir a janela de escolher um arquivo, e em 20 s não abriu.") }
Thread.sleep(forTimeInterval: 2)
press(5, [.maskCommand, .maskShift])
Thread.sleep(forTimeInterval: 1.5)
for letter in arguments[2] { press(0, typing: String(letter)) }
Thread.sleep(forTimeInterval: 1)
press(36)
Thread.sleep(forTimeInterval: 2)
press(36)
guard wait(20, { button(remove) != nil && panel() == nil }) else {
    stop("a foto escolhida não apareceu no Perfil em 20 s (janela de escolher aberta: \(panel() != nil)).")
}
print("a foto escolhida na janela do Mac está no Perfil.")
