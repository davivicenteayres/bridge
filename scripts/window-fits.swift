import CoreGraphics
import Foundation

let arguments = CommandLine.arguments
guard arguments.count == 2, let pid = Int32(arguments[1]) else {
    FileHandle.standardError.write(Data("uso: window-fits PID\n".utf8))
    exit(2)
}
let screen = CGDisplayBounds(CGMainDisplayID())
guard let windows = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [NSDictionary] else {
    FileHandle.standardError.write(Data("a lista de janelas do macOS não veio.\n".utf8))
    exit(2)
}
let frames: [CGRect] = windows.compactMap { window in
    guard (window[kCGWindowOwnerPID] as? NSNumber)?.int32Value == pid,
        (window[kCGWindowLayer] as? NSNumber)?.intValue == 0,
        let bounds = window[kCGWindowBounds] as? NSDictionary
    else { return nil }
    return CGRect(dictionaryRepresentation: bounds as CFDictionary)
}
guard let frame = frames.max(by: { $0.width * $0.height < $1.width * $1.height }) else {
    FileHandle.standardError.write(Data("o pid \(pid) não tem janela na tela.\n".utf8))
    exit(1)
}
let shown = "a janela (\(Int(frame.minX)), \(Int(frame.minY)), \(Int(frame.width))×\(Int(frame.height)))"
let room = "tela (\(Int(screen.width))×\(Int(screen.height)))"
if screen.contains(frame) {
    print("\(shown) cabe na \(room).")
} else {
    FileHandle.standardError.write(Data("\(shown) passa da borda da \(room).\n".utf8))
    exit(1)
}
