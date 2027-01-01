import AppKit
import BridgeCore
import UserNotifications

@MainActor final class WaitingNotice: NSObject, UNUserNotificationCenterDelegate {
    static let shared = WaitingNotice()
    private nonisolated static let id = "waits-for-authorization"
    private var told: UInt64?
    private var center: UNUserNotificationCenter { .current() }

    func begin() { center.delegate = self }

    func askPermission() {
        guard !KiwiBridgeApp.isDemo else { return }
        Task { _ = await isAllowed() }
    }

    func tell(_ waiting: UInt64?) {
        guard waiting != told else { return }
        told = waiting
        center.removeDeliveredNotifications(withIdentifiers: [Self.id])
        guard let waiting, !NSApp.isActive else { return }
        Task {
            guard await isAllowed(), told == waiting else { return }
            let content = UNMutableNotificationContent()
            content.title = "Um computador espera a sua autorização"
            content.body = "Abra a Bridge para responder. O pedido acaba em poucos minutos."
            content.sound = .default
            do {
                try await center.add(UNNotificationRequest(identifier: Self.id, content: content, trigger: nil))
            } catch {
                BridgeLog.write(.error, .app, "não deu para avisar que um computador espera autorização: \(error.localizedDescription)")
            }
        }
    }

    private func isAllowed() async -> Bool {
        do {
            return try await center.requestAuthorization(options: [.alert, .sound])
        } catch {
            BridgeLog.write(.info, .app, "o macOS não deixou a Bridge avisar: \(error.localizedDescription)")
            return false
        }
    }

    nonisolated func userNotificationCenter(_ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse) async {
        _ = try? await NSWorkspace.shared.openApplication(at: Bundle.main.bundleURL, configuration: .init())
    }
}
