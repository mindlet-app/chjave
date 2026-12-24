import Foundation
import Observation

/// The notices of the app: which subjects are on, what was sent and when.
///
/// Every subject is off at first. Turning one on is the only thing that
/// asks the system for permission: never a launch, never a notice.
///
///     let notices = Notices(center: SystemNoticeCenter(), defaults: .standard)
///     notices.onOpen = { path in … }
///     await notices.set(.changes, on: true)          // from a switch
///     await notices.send(notice, about: .changes)    // nothing if it is off
@MainActor
@Observable
public final class Notices {
    /// What the system allows, as last read. `refresh` reads it again.
    public private(set) var permission = Permission.notAsked
    private var on: Set<String>

    /// What to do with the target of a clicked notice.
    @ObservationIgnored public var onOpen: (String) -> Void = { _ in }

    @ObservationIgnored private let center: any NoticeCenter
    @ObservationIgnored private let defaults: UserDefaults
    @ObservationIgnored private let calendar: Calendar
    /// When each notice was last sent, by id.
    @ObservationIgnored private var sent: [String: Date]

    private enum Key {
        static let on = "notices.on"
        static let sent = "notices.sent"
    }

    /// What was sent longer ago than this is forgotten.
    private static let memory: TimeInterval = 400 * 24 * 3600

    public init(center: any NoticeCenter, defaults: UserDefaults, calendar: Calendar = .current) {
        self.center = center
        self.defaults = defaults
        self.calendar = calendar
        on = Set(defaults.stringArray(forKey: Key.on) ?? [])
        sent = (defaults.dictionary(forKey: Key.sent) as? [String: Double] ?? [:])
            .mapValues(Date.init(timeIntervalSince1970:))
        center.onOpen = { [weak self] target in self?.onOpen(target) }
    }

    // MARK: Turning a subject on

    public func isOn(_ topic: Topic) -> Bool { on.contains(topic.name) }

    /// True when the system refuses: only System Settings can change it.
    public var isBlocked: Bool { permission == .denied }

    /// Turns a subject on or off. The first time one is turned on, the
    /// system asks the person. If the answer is no, it stays off.
    public func set(_ topic: Topic, on wanted: Bool) async {
        if wanted {
            var answer = await center.permission()
            if answer == .notAsked { answer = await center.ask() }
            permission = answer
            guard answer == .granted else { return }
            on.insert(topic.name)
        } else {
            on.remove(topic.name)
        }
        defaults.set(on.sorted(), forKey: Key.on)
    }

    /// Reads the permission again, which can change in System Settings.
    /// Asks the person nothing.
    public func refresh() async {
        permission = await center.permission()
    }

    // MARK: Sending

    /// Shows a notice, if its subject is on and the system allows it.
    /// `oncePerDay` leaves out one already sent today with the same id.
    /// True when it was sent.
    @discardableResult
    public func send(_ notice: Notice, about topic: Topic, oncePerDay: Bool = false, now: Date = .now) async -> Bool {
        guard isOn(topic) else { return false }
        let before = sent[notice.id]
        if oncePerDay, let before, calendar.isDate(before, inSameDayAs: now) { return false }
        // Noted before the first wait: two calls at once send one notice.
        sent[notice.id] = now
        do {
            permission = await center.permission()
            guard permission == .granted else { throw CancellationError() }
            try await center.post(notice, thread: topic.name)
        } catch {
            sent[notice.id] = before
            return false
        }
        sent = sent.filter { now.timeIntervalSince($0.value) < Self.memory }
        defaults.set(sent.mapValues(\.timeIntervalSince1970), forKey: Key.sent)
        return true
    }

    /// When a notice with this id was last sent.
    public func lastSent(_ id: String) -> Date? { sent[id] }
}
