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
            await show(Self.id, Words.Waits.title, Words.Waits.body)
        }
    }

    @discardableResult func show(_ id: String, _ title: String, _ body: String) async -> Bool {
        let content = UNMutableNotificationContent()
        content.title = title
        content.body = body
        content.sound = .default
        do {
            try await center.add(UNNotificationRequest(identifier: id, content: content, trigger: nil))
            return true
        } catch {
            BridgeLog.write(.error, .app, "não deu para avisar (\(id.prefix(10))): \(error.localizedDescription)")
            return false
        }
    }

    func isAllowed() async -> Bool {
        do {
            return try await center.requestAuthorization(options: [.alert, .sound])
        } catch {
            BridgeLog.write(.info, .app, "o macOS não deixou a Bridge avisar: \(error.localizedDescription)")
            return false
        }
    }

    nonisolated func userNotificationCenter(_ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse) async {
        if let machine = UseNotice.machine(of: response.notification.request.identifier) { await UseNotice.shared.opens?(machine) }
        _ = try? await NSWorkspace.shared.openApplication(at: Bundle.main.bundleURL, configuration: .init())
    }

    nonisolated func userNotificationCenter(
        _ center: UNUserNotificationCenter, willPresent notification: UNNotification
    ) async -> UNNotificationPresentationOptions {
        UseNotice.machine(of: notification.request.identifier) == nil ? [] : [.banner, .list, .sound]
    }
}
