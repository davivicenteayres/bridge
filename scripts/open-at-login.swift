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
guard words.count == 3, ["login", "person"].contains(words[1]) else { exit(64) }
let setup = NSWorkspace.OpenConfiguration()
if let language = ProcessInfo.processInfo.environment["BRIDGE_LANGUAGE"] {
    setup.environment = ["BRIDGE_LANGUAGE": language]
}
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
