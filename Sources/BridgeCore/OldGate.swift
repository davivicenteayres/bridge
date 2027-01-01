import Foundation

public enum OldGate {
    public static let names = ["gate.json", "gate.lock", "gate-cursors.json", "build-agents.json"]

    public static func clear(in folder: URL = URL.applicationSupportDirectory.appending(path: "KiwiBridge")) {
        for name in names {
            do {
                try FileManager.default.removeItem(at: folder.appending(path: name))
                BridgeLog.write(.info, .app, "\(name) apagado: a Bridge já não atende pedidos de build")
            } catch CocoaError.fileNoSuchFile {
                continue
            } catch {
                BridgeLog.write(.error, .app, "não apaguei o \(name): \(error.localizedDescription)")
            }
        }
    }
}
