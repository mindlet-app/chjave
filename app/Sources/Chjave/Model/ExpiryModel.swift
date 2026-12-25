import ChjaveCore
import ChjaveKit
import ChjaveNotices
import Foundation
import Observation

extension Topic {
    /// A key that is about to stop working.
    static let expiry = Topic("expiry")
}

/// The secrets that expire, for whoever is not looking at the window: the
/// line of the menu bar, the mark on its icon, and the reminders.
///
/// The dates are those the core noted when each entry was last opened on
/// this Mac. Nothing is decrypted here, locked or not.
@MainActor
@Observable
final class ExpiryModel {
    /// This close to its expiry, a secret marks the icon.
    static let pressingDays = 7

    private let vault: VaultModel
    private let notices: Notices
    /// Read again every hour: the app stays open for weeks, and a date
    /// comes nearer without anything else changing.
    private var now = Date.now
    @ObservationIgnored private var clock: Timer?

    init(vault: VaultModel, notices: Notices) {
        self.vault = vault
        self.notices = notices
    }

    /// Those expired, or due within 30 days: the soonest first, in the
    /// order of the Dev secrets of the window.
    var due: [(entry: Entry, expiry: Expiry)] { vault.entries.due(at: now) }

    /// True when one expired, or will within 7 days.
    var isPressing: Bool { due.first.map { $0.expiry.daysLeft <= Self.pressingDays } ?? false }

    /// "2 keys expire soon". Nil when nothing is due. The last day still
    /// works: it is not called expired yet.
    var summary: LocalizedStringResource? {
        let due = due
        let past = due.count { $0.expiry.daysLeft < 0 }
        if due.isEmpty { return nil }
        if past == 0 { return .menuExpirySoon(count: due.count) }
        return past == due.count ? .menuExpiryPast(count: past) : .menuExpiryMixed(count: due.count)
    }

    // MARK: Reminders

    func start() {
        let clock = Timer(timeInterval: 3600, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated { self?.now = .now }
        }
        clock.tolerance = 300
        RunLoop.main.add(clock, forMode: .common)
        self.clock = clock
        // A reminder may be to send each time something changes: the
        // entries, the hour, the switch in the settings.
        follow(self) {
            _ = $0.due
            _ = $0.notices.isOn(.expiry)
        } change: { model in
            Task { await model.remind() }
        }
        Task { await remind() }
    }

    /// One notice per secret, at most once a day, during its last week. The
    /// core says when. It holds the name of the entry and its date.
    private func remind() async {
        guard notices.isOn(.expiry) else { return }
        for (entry, expiry) in due {
            guard let expires = entry.expires else { continue }
            let id = "expiry/" + entry.path
            let last = notices.lastSent(id)?.unixSeconds
            guard remindsOfExpiry(expires: expires, last: last, unixSeconds: Date.now.unixSeconds)
            else { continue }
            let title: LocalizedStringResource = expiry.daysLeft < 0 ? .noticeExpiryPast : .noticeExpirySoon
            await notices.send(
                Notice(
                    id: id, title: String(localized: title),
                    body: entry.path + " · " + String(localized: expiry.words), target: entry.path),
                about: .expiry, oncePerDay: true)
        }
    }
}
