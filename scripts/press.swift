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

func above(_ element: AXUIElement) -> AXUIElement? {
    guard let parent = read(element, kAXParentAttribute), CFGetTypeID(parent) == AXUIElementGetTypeID() else { return nil }
    return unsafeDowncast(parent, to: AXUIElement.self)
}

func role(_ element: AXUIElement) -> String { read(element, kAXRoleAttribute) as? String ?? "" }

func words(_ element: AXUIElement) -> [String] {
    [kAXTitleAttribute, kAXDescriptionAttribute, kAXValueAttribute, kAXPlaceholderValueAttribute].compactMap { read(element, $0) as? String }.filter {
        !$0.isEmpty
    }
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
        event?.flags = []
        event?.post(tap: .cghidEventTap)
        Thread.sleep(forTimeInterval: 0.02)
    }
}

func stroke(_ code: CGKeyCode, _ flags: CGEventFlags = []) {
    for isDown in [true, false] {
        let event = CGEvent(keyboardEventSource: nil, virtualKey: code, keyDown: isDown)
        event?.flags = flags
        event?.post(tap: .cghidEventTap)
        Thread.sleep(forTimeInterval: 0.05)
    }
}

let arguments = CommandLine.arguments
let usage =
    "uso: press PID click NOME [JANELA] | below NOME TITULO | chosen NOME | says TEXTO | both TEXTO TEXTO | gone TEXTO | type CAMPO TEXTO | keeps CAMPO TEXTO | menu BOTÃO OPÇÃO | folder BOTÃO PASTA | escape | write TEXTO | turn NOME on|off | slide TEXTO | pick CAMPO OPCAO"
guard ProcessInfo.processInfo.environment["GITHUB_ACTIONS"] == "true" else {
    stop("carrega em botões e escreve no teclado de quem estiver aqui: só corre no CI.")
}
guard arguments.count >= 4 || arguments.dropFirst(2).first == "escape", let pid = Int32(arguments[1]) else { stop(usage) }
guard AXIsProcessTrusted() else { stop("este processo não tem a permissão de Acessibilidade.") }
guard arguments[2] != "below" || arguments.count == 5 else { stop(usage) }
let app = AXUIElementCreateApplication(pid)
let (verb, name) = (arguments[2], arguments.dropFirst(3).first ?? "")
let patience = 30.0

func shown() -> [AXUIElement] {
    var tree = all(app)
    guard let focused = read(app, kAXFocusedUIElementAttribute), CFGetTypeID(focused) == AXUIElementGetTypeID() else { return tree }
    var top = unsafeDowncast(focused, to: AXUIElement.self)
    while let next = above(top), role(next) != kAXApplicationRole { top = next }
    if !tree.contains(where: { CFEqual($0, top) }) { tree += all(top) }
    return tree
}

func isNamed(_ element: AXUIElement, _ name: String) -> Bool {
    words(element).contains { name.hasSuffix("*") ? $0.hasPrefix(name.dropLast()) : $0 == name }
}

func windows(saying text: String) -> [AXUIElement] {
    shown().filter { role($0) == kAXWindowRole }.map { all($0) }.filter { $0.contains { words($0).contains { $0.contains(text) } } }.flatMap { $0 }
}

func inFront() -> [AXUIElement] {
    if arguments.count == 5 { return windows(saying: arguments[4]) }
    let tree = shown()
    if let box = tree.last(where: { role($0) == kAXWindowRole && read($0, kAXSubroleAttribute) as? String == kAXDialogSubrole }) { return all(box) }
    return tree.last { role($0) == kAXSheetRole }.map { all($0) } ?? tree
}

func field(_ name: String) -> AXUIElement? {
    shown().first { [kAXTextAreaRole, kAXTextFieldRole].contains(role($0)) && words($0).contains(name) }
}

func seen() -> String {
    let menus = [kAXMenuItemRole, kAXMenuBarItemRole]
    let lines = shown().filter { !menus.contains(role($0)) }.map { (role($0), words($0), isOn($0)) }.filter { !$0.1.isEmpty }
    return lines.map { "  \($0.0) \($0.1.joined(separator: " | "))\($0.2 ? "" : " (apagado)")" }.joined(separator: "\n")
}

func isOpen() -> Bool {
    kill(pid, 0) == 0 && shown().contains { role($0) == kAXWindowRole } && shown().contains { role($0) == kAXButtonRole && !words($0).isEmpty }
}

func has(_ text: String) -> Bool { shown().contains { words($0).contains { $0.contains(text) } } }

switch verb {
case "click", "below":
    let buttons = {
        let isButton = { [kAXButtonRole, kAXRadioButtonRole].contains(role($0)) && isNamed($0, name) }
        guard verb == "below" else { return inFront().filter(isButton) }
        let below = shown().drop { !(role($0) == kAXStaticTextRole && isNamed($0, arguments[4])) }
        return below.first(where: isButton).map { [$0] } ?? []
    }
    let found = wait(patience) {
        let on = buttons().filter(isOn)
        return on.count == 1 ? on[0] : nil
    }
    guard let found else {
        stop("devia haver um só botão '\(name)' aceso, e há \(buttons().filter(isOn).count) de \(buttons().count). O que se vê:\n\(seen())")
    }
    let pressed = AXUIElementPerformAction(found, kAXPressAction as CFString)
    print("press: '\(name)' carregado (\(pressed.rawValue)); quem diz se fez alguma coisa é o passo a seguir.")
case "says":
    guard wait(patience, { has(name) ? true : nil }) != nil else { stop("a janela devia dizer '\(name)'. O que se vê:\n\(seen())") }
case "both":
    guard arguments.count == 5 else { stop(usage) }
    let both = { shown().contains { Set([name, arguments[4]]).isSubset(of: words($0)) } }
    guard wait(patience, { both() ? true : nil }) != nil else { stop("'\(name)' devia dizer também '\(arguments[4])'. O que se vê:\n\(seen())") }
case "gone":
    guard wait(patience, { isOpen() && !has(name) && isOpen() ? true : nil }) != nil else {
        stop(isOpen() ? "'\(name)' devia ter saído da janela. O que se vê:\n\(seen())" : "não há janela da Bridge para dizer se '\(name)' saiu.")
    }
case "type":
    guard arguments.count == 5 else { stop(usage) }
    guard let field = wait(patience, { field(name) }) else { stop("não achei o campo '\(name)'. O que se vê:\n\(seen())") }
    AXUIElementSetAttributeValue(field, kAXFocusedAttribute as CFString, kCFBooleanTrue)
    guard wait(5, { read(field, kAXFocusedAttribute) as? Bool == true ? true : nil }) != nil else { stop("o campo '\(name)' não aceitou o cursor.") }
    var whole = CFRange(location: 0, length: (read(field, kAXValueAttribute) as? String ?? "").utf16.count)
    if let range = AXValueCreate(.cfRange, &whole) { AXUIElementSetAttributeValue(field, kAXSelectedTextRangeAttribute as CFString, range) }
    for letter in arguments[4] { key(0, typing: String(letter)) }
    guard wait(5, { read(field, kAXValueAttribute) as? String == arguments[4] ? true : nil }) != nil else {
        stop("o campo '\(name)' ficou com '\(read(field, kAXValueAttribute) as? String ?? "")'.")
    }
case "keeps":
    guard arguments.count == 5 else { stop(usage) }
    guard wait(patience, { field(name).flatMap { read($0, kAXValueAttribute) as? String } == arguments[4] ? true : nil }) != nil else {
        stop("o campo '\(name)' devia ter '\(arguments[4])'. O que se vê:\n\(seen())")
    }
case "chosen":
    let isChosen = { shown().contains { role($0) == kAXRadioButtonRole && words($0).contains(name) && read($0, kAXValueAttribute) as? Int == 1 } }
    guard wait(patience, { isChosen() ? true : nil }) != nil else { stop("'\(name)' devia estar escolhido. O que se vê:\n\(seen())") }
case "escape": stroke(53)
case "menu":
    guard arguments.count == 5 else { stop(usage) }
    let openers = [kAXMenuButtonRole, kAXPopUpButtonRole, kAXButtonRole]
    guard let opener = wait(patience, { shown().first { openers.contains(role($0)) && isNamed($0, name) && isOn($0) } }) else {
        stop("não achei o menu '\(name)'. O que se vê:\n\(seen())")
    }
    AXUIElementSetMessagingTimeout(opener, 1)
    AXUIElementPerformAction(opener, kAXPressAction as CFString)
    let item = {
        all(opener).first { role($0) == kAXMenuItemRole && isNamed($0, arguments[4]) }
            ?? shown().first { role($0) == kAXMenuItemRole && isNamed($0, arguments[4]) }
    }
    guard let item = wait(patience, item) else { stop("o menu '\(name)' não tem '\(arguments[4])'. O que se vê:\n\(seen())") }
    AXUIElementPerformAction(item, kAXPressAction as CFString)
case "folder":
    guard arguments.count == 5 else { stop(usage) }
    let chooses = { shown().contains { role($0) == kAXButtonRole && isNamed($0, name) } }
    guard wait(patience, { chooses() ? true : nil }) != nil else { stop("a escolha de pasta não abriu. O que se vê:\n\(seen())") }
    Thread.sleep(forTimeInterval: 1)
    stroke(5, [.maskCommand, .maskShift])
    Thread.sleep(forTimeInterval: 1)
    for letter in arguments[4] { key(0, typing: String(letter)) }
    let isWritten = { shown().contains { words($0).contains { $0.hasPrefix(arguments[4]) } } }
    guard wait(patience, { isWritten() ? true : nil }) != nil else { stop("o caminho não ficou escrito. O que se vê:\n\(seen())") }
    Thread.sleep(forTimeInterval: 1)
    stroke(36)
    Thread.sleep(forTimeInterval: 1)
    let lit = { shown().first { role($0) == kAXButtonRole && isNamed($0, name) && isOn($0) } }
    guard let accept = wait(patience, lit) else { stop("'\(name)' não acende. O que se vê:\n\(seen())") }
    AXUIElementSetMessagingTimeout(accept, 1)
    AXUIElementPerformAction(accept, kAXPressAction as CFString)
    guard wait(patience, { chooses() ? nil : true }) != nil else { stop("a escolha de pasta não fechou. O que se vê:\n\(seen())") }
case "turn":
    guard arguments.count == 5, ["on", "off"].contains(arguments[4]) else { stop(usage) }
    let wanted = arguments[4] == "on" ? 1 : 0
    let find = { shown().filter { role($0) == kAXCheckBoxRole && words($0).contains(name) } }
    guard let one = wait(patience, { find().count == 1 ? find()[0] : nil }) else { stop("devia haver um interruptor '\(name)'. O que se vê:\n\(seen())") }
    if read(one, kAXValueAttribute) as? Int != wanted { AXUIElementPerformAction(one, kAXPressAction as CFString) }
    guard wait(5, { find().first.flatMap { read($0, kAXValueAttribute) as? Int } == wanted ? true : nil }) != nil else {
        stop("'\(name)' não ficou \(arguments[4]). O que se vê:\n\(seen())")
    }
case "slide":
    guard let bar = wait(patience, { shown().first { role($0) == kAXSliderRole } }) else { stop("não há barra. O que se vê:\n\(seen())") }
    let now = { [kAXValueDescriptionAttribute, kAXValueAttribute].compactMap { read(bar, $0) }.map { "\($0)" } }
    for action in [kAXDecrementAction, kAXIncrementAction] {
        for _ in 0..<20 where !now().contains(name) {
            AXUIElementPerformAction(bar, action as CFString)
            Thread.sleep(forTimeInterval: 0.1)
        }
    }
    guard now().contains(name) else { stop("a barra não chegou a '\(name)': \(now())") }
case "pick":
    guard arguments.count == 5 else { stop(usage) }
    guard let list = wait(patience, { shown().first { role($0) == kAXPopUpButtonRole && words($0).contains(name) } }) else {
        stop("não há lista '\(name)'. O que se vê:\n\(seen())")
    }
    AXUIElementPerformAction(list, kAXPressAction as CFString)
    guard let option = wait(5, { all(list).first { role($0) == kAXMenuItemRole && words($0).contains(arguments[4]) } }) else {
        stop("a lista '\(name)' não tem '\(arguments[4])': \(all(list).map(words))")
    }
    AXUIElementPerformAction(option, kAXPressAction as CFString)
    guard wait(5, { read(list, kAXValueAttribute) as? String == arguments[4] ? true : nil }) != nil else {
        stop("a lista '\(name)' ficou em '\(read(list, kAXValueAttribute) as? String ?? "")'.")
    }
case "write":
    for letter in name { key(0, typing: String(letter)) }
    key(36, typing: "\r")
default: stop(usage)
}
