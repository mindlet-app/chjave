import UserNotifications

/// What the system lets Chjave do.
public enum Permission: Sendable {
    /// The question was never asked. Only `ask` asks it.
    case notAsked
    case granted
    case denied
}

/// Who shows the notices.
@MainActor
public protocol NoticeCenter: AnyObject {
    /// Called with the target of a notice the person clicked.
    var onOpen: ((String) -> Void)? { get set }
    /// Where things stand. Asks the person nothing.
    func permission() async -> Permission
    /// Asks the person, with the dialog of the system. The system shows it
    /// once: after that it answers by itself.
    func ask() async -> Permission
    /// `thread` keeps the notices of a subject together.
    func post(_ notice: Notice, thread: String) async throws
}

/// The notifications of macOS or iOS.
///
/// To create while the app starts: a click on a notice can be what starts
/// it, and the system then looks for a delegate at once. Needs an app: a
/// bare program has no notification center, and stops.
@MainActor
public final class SystemNoticeCenter: NSObject, NoticeCenter, UNUserNotificationCenterDelegate {
    public var onOpen: ((String) -> Void)?
    private let center = UNUserNotificationCenter.current()
    private nonisolated static let target = "target"

    public override init() {
        super.init()
        center.delegate = self
    }

    public func permission() async -> Permission {
        switch await center.notificationSettings().authorizationStatus {
        case .notDetermined: .notAsked
        case .denied: .denied
        default: .granted
        }
    }

    public func ask() async -> Permission {
        // An error means no, too: the status says which.
        _ = try? await center.requestAuthorization(options: [.alert, .sound])
        return await permission()
    }

    public func post(_ notice: Notice, thread: String) async throws {
        let content = UNMutableNotificationContent()
        content.title = notice.title
        content.body = notice.body
        content.threadIdentifier = thread
        if let target = notice.target { content.userInfo = [Self.target: target] }
        try await center.add(UNNotificationRequest(identifier: notice.id, content: content, trigger: nil))
    }

    // MARK: UNUserNotificationCenterDelegate

    /// Shown even while Chjave is in front: by default the system hides it.
    public nonisolated func userNotificationCenter(
        _ center: UNUserNotificationCenter, willPresent notification: UNNotification,
        withCompletionHandler completionHandler: @escaping (UNNotificationPresentationOptions) -> Void
    ) {
        completionHandler([.banner, .list])
    }

    public nonisolated func userNotificationCenter(
        _ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse,
        withCompletionHandler completionHandler: @escaping () -> Void
    ) {
        // Dismissing it is not opening it.
        if response.actionIdentifier == UNNotificationDefaultActionIdentifier,
            let target = response.notification.request.content.userInfo[Self.target] as? String
        {
            Task { @MainActor in self.onOpen?(target) }
        }
        completionHandler()
    }
}

/// Keeps the notices in a list and shows none: for tests, and for the app
/// when a script drives it. The system is never asked anything.
@MainActor
public final class RecordingNoticeCenter: NoticeCenter {
    public var onOpen: ((String) -> Void)?
    /// What the person would answer.
    public var answer: Permission
    public private(set) var current: Permission
    public private(set) var timesAsked = 0
    public private(set) var posted: [Notice] = []
    /// Thrown by the next `post`, once.
    public var failure: (any Error)?

    public init(permission: Permission = .notAsked, answer: Permission = .granted) {
        current = permission
        self.answer = answer
    }

    /// As if the person changed their mind in System Settings.
    public func change(to permission: Permission) { current = permission }

    public func permission() async -> Permission { current }

    public func ask() async -> Permission {
        timesAsked += 1
        if current == .notAsked { current = answer }
        return current
    }

    public func post(_ notice: Notice, thread: String) async throws {
        if let failure {
            self.failure = nil
            throw failure
        }
        posted.append(notice)
    }
}
