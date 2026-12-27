import UserNotifications

struct Upcoming: Decodable {
    let id: Int
    let title, body: String
    /// Milliseconds since 1970.
    let at: Double
}

/// Programme reminders, left with iOS: it suspends the page behind other apps.
/// tauri-plugin-notification would read their time in the wrong zone, and crash on the ones scheduled before a relaunch.
final class Reminders: NSObject, UNUserNotificationCenterDelegate {
    private static let prefix = "reminder."
    /// iOS drops what goes over 64 pending notifications.
    private static let most = 60
    private let center = UNUserNotificationCenter.current()
    private weak var others: UNUserNotificationCenterDelegate?

    func attach() {
        guard center.delegate !== self else { return }
        others = center.delegate
        center.delegate = self
    }

    private static func owns(_ request: UNNotificationRequest) -> Bool { request.identifier.hasPrefix(prefix) }

    /// These, and no other.
    func hold(_ reminders: [Upcoming], done: @escaping () -> Void) {
        attach()
        let center = self.center
        center.getDeliveredNotifications { shown in
            center.removeDeliveredNotifications(withIdentifiers: shown.map(\.request).filter(Self.owns).map(\.identifier))
        }
        center.getPendingNotificationRequests { pending in
            center.removePendingNotificationRequests(withIdentifiers: pending.filter(Self.owns).map(\.identifier))
            for reminder in reminders.sorted(by: { $0.at < $1.at }).prefix(Self.most) {
                let wait = reminder.at / 1000 - Date().timeIntervalSince1970
                guard wait > 0 else { continue }
                let content = UNMutableNotificationContent()
                content.title = reminder.title
                content.body = reminder.body
                content.sound = .default
                center.add(UNNotificationRequest(
                    identifier: Self.prefix + String(reminder.id), content: content,
                    trigger: UNTimeIntervalNotificationTrigger(timeInterval: wait, repeats: false)))
            }
            done()
        }
    }

    func userNotificationCenter(_ center: UNUserNotificationCenter, willPresent notification: UNNotification,
                                withCompletionHandler completion: @escaping (UNNotificationPresentationOptions) -> Void) {
        // The page in view has its own banner.
        if Self.owns(notification.request) { return completion([]) }
        guard let next = others?.userNotificationCenter(_:willPresent:withCompletionHandler:) else { return completion([]) }
        next(center, notification, completion)
    }

    func userNotificationCenter(_ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse,
                                withCompletionHandler completion: @escaping () -> Void) {
        guard !Self.owns(response.notification.request),
              let next = others?.userNotificationCenter(_:didReceive:withCompletionHandler:) else { return completion() }
        next(center, response, completion)
    }
}
