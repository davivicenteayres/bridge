import AppKit

func windows(of pid: pid_t) -> Int {
    let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] ?? []
    return all.filter { one in
        let bounds = one[kCGWindowBounds as String] as? [String: Double]
        return one[kCGWindowOwnerPID as String] as? pid_t == pid && one[kCGWindowLayer as String] as? Int == 0 && (bounds?["Height"] ?? 0) > 200
    }.count
}

let words = CommandLine.arguments
if words.count == 3, words[1] == "windows", let pid = pid_t(words[2]) {
    print(windows(of: pid))
    exit(0)
}
if words.count == 3, words[1] == "close", let pid = pid_t(words[2]) {
    var all: CFTypeRef?
    AXUIElementCopyAttributeValue(AXUIElementCreateApplication(pid), kAXWindowsAttribute as CFString, &all)
    for window in all as? [AXUIElement] ?? [] {
        var button: CFTypeRef?
        guard AXUIElementCopyAttributeValue(window, kAXCloseButtonAttribute as CFString, &button) == .success, let button else { continue }
        if AXUIElementPerformAction(button as! AXUIElement, kAXPressAction as CFString) == .success { exit(0) }
    }
    exit(1)
}
if words.count == 4, ["says", "press"].contains(words[1]), let pid = pid_t(words[2]) {
    func read(_ element: AXUIElement, _ name: String) -> CFTypeRef? {
        var value: CFTypeRef?
        return AXUIElementCopyAttributeValue(element, name as CFString, &value) == .success ? value : nil
    }
    func find(_ element: AXUIElement, _ depth: Int = 0) -> AXUIElement? {
        let isButton = read(element, kAXRoleAttribute) as? String == kAXButtonRole
        let shown = read(element, isButton ? kAXTitleAttribute : kAXValueAttribute) as? String
        if isButton == (words[1] == "press"), shown == words[3] { return element }
        guard depth < 20 else { return nil }
        return (read(element, kAXChildrenAttribute) as? [AXUIElement] ?? []).lazy.compactMap { find($0, depth + 1) }.first
    }
    guard let found = find(AXUIElementCreateApplication(pid)) else { exit(1) }
    exit(words[1] == "says" || AXUIElementPerformAction(found, kAXPressAction as CFString) == .success ? 0 : 1)
}
guard words.count == 3, ["login", "person"].contains(words[1]) else { exit(64) }
let setup = NSWorkspace.OpenConfiguration()
if words[1] == "login" {
    let event = NSAppleEventDescriptor(
        eventClass: AEEventClass(kCoreEventClass), eventID: AEEventID(kAEOpenApplication), targetDescriptor: nil,
        returnID: AEReturnID(kAutoGenerateReturnID), transactionID: AETransactionID(kAnyTransactionID))
    event.setParam(NSAppleEventDescriptor(enumCode: OSType(keyAELaunchedAsLogInItem)), forKeyword: AEKeyword(keyAEPropData))
    setup.appleEvent = event
}
NSWorkspace.shared.openApplication(at: URL(filePath: words[2]), configuration: setup) { app, _ in
    guard let app else { exit(1) }
    print(app.processIdentifier)
    exit(0)
}
RunLoop.main.run(until: .now + 30)
exit(1)
