import ChjaveCore
import ChjaveKit
import Foundation
import Observation

/// One screen that answers "is everything fine?": a list of points to look
/// at, the most serious first, each with the button that settles it. No
/// score out of 100: a list that empties.
///
/// What needs no decryption (the key backup, the sync, the secrets that
/// expire) is known at once. The rest comes from an analysis that decrypts
/// every entry in memory: it runs when the screen is opened, never alone.
@MainActor
@Observable
final class HealthModel {
    enum Severity: Int, Comparable {
        case critical, todo, tip

        static func < (lhs: Self, rhs: Self) -> Bool { lhs.rawValue < rhs.rawValue }
    }

    /// What the button of a point does.
    enum Action: Equatable {
        case backupKey
        case sync
        case settleConflict
        /// Lists these entries, under this title.
        case show(title: String, paths: [String])
        case showDev
    }

    struct Point: Identifiable, Equatable {
        let id: String
        let severity: Severity
        let title: String
        let detail: String
        let button: LocalizedStringResource?
        let action: Action?
    }

    /// A line of what is fine, or of what was not checked.
    struct Fact: Identifiable, Equatable {
        enum Kind { case fine, notChecked, problem }
        let id: String
        let kind: Kind
        let title: String
        let detail: String
    }

    private(set) var audit: Audit?
    private(set) var analyzedAt: Date?
    /// The points to look at, the most serious first.
    private(set) var points: [Point] = []
    private let analysis = Work()
    /// The entries changed since the analysis: it runs again when the
    /// screen is opened.
    private(set) var isStale = false
    /// The index of the point the keys act on.
    private(set) var selection = 0

    private let services: Services
    private let setup: SetupModel
    private var vault: VaultModel { services.vault }

    init(services: Services, setup: SetupModel) {
        self.services = services
        self.setup = setup
        // The sidebar counts them at each redraw: worked out once, when what
        // they say changes.
        follow(self) { $0.updatePoints() } change: { _ in }
    }

    var isAnalyzing: Bool { analysis.isRunning }
    var failure: Failure? { analysis.failure }

    /// Decrypts every entry in memory and reads what deserves a look.
    func analyze() async {
        guard let fresh = await analysis.run({ try await services.unlocked { try await vault.audit() } }) else { return }
        audit = fresh
        analyzedAt = .now
        isStale = false
        updatePoints()
    }

    private func updatePoints() {
        let fresh = makePoints()
        if fresh != points { points = fresh }
        if selection >= fresh.count { selection = max(fresh.count - 1, 0) }
    }

    func markStale() {
        if audit != nil { isStale = true }
    }

    /// Forgets the analysis: on lock, nothing of the store stays in memory.
    func forget() {
        audit = nil
        analyzedAt = nil
        selection = 0
    }

    // MARK: The points

    private func makePoints() -> [Point] {
        var points: [Point] = []
        if setup.exportedAt == nil, setup.backupKey != nil {
            points.append(
                Point(
                    id: "backup", severity: .critical, title: String(localized: .healthBackupTitle),
                    detail: String(localized: .healthBackupDetail(count: vault.entries.count)),
                    button: .healthBackupButton, action: .backupKey))
        }
        if let audit, !audit.unreadable.isEmpty {
            points.append(
                Point(
                    id: "unreadable", severity: .critical,
                    title: String(localized: .healthUnreadableTitle(count: audit.unreadable.count)),
                    detail: String(localized: .healthUnreadableDetail(names: Self.names(audit.unreadable))),
                    button: .healthShow(count: audit.unreadable.count),
                    action: .show(title: String(localized: .healthUnreadableList), paths: audit.unreadable)))
        }
        if vault.syncBadge == .conflict {
            points.append(
                Point(
                    id: "conflict", severity: .todo, title: String(localized: .healthConflictTitle),
                    detail: String(localized: .healthConflictDetail), button: .syncViewSettle,
                    action: .settleConflict))
        }
        if let waiting = vault.syncStatus?.ahead, waiting > 0, vault.syncBadge != .localOnly, vault.syncBadge != .syncing {
            let last = vault.syncStatus?.lastSync.map { Formats.moment($0) }
            points.append(
                Point(
                    id: "unsent", severity: .todo, title: String(localized: .healthUnsentTitle(count: Int(waiting))),
                    detail: last.map { String(localized: .healthUnsentDetail(when: $0)) }
                        ?? String(localized: .healthUnsentDetailNever),
                    button: .healthUnsentButton, action: .sync))
        }
        if let audit {
            // Someone taken off a folder still reads what was there: one point per person.
            let byPerson = Dictionary(grouping: audit.toChange, by: \.person)
            for person in byPerson.keys.sorted() {
                let paths = (byPerson[person] ?? []).map(\.path)
                points.append(
                    Point(
                        id: "unshared-\(person)", severity: .todo,
                        title: String(localized: .healthToChangeTitle(count: paths.count)),
                        detail: String(localized: .healthToChangeDetail(person: person, names: Self.names(paths))),
                        button: .healthShow(count: paths.count),
                        action: .show(title: String(localized: .healthToChangeList(person: person)), paths: paths)))
            }
            for check in audit.keys {
                if let point = Self.keyPoint(check) { points.append(point) }
            }
            for (index, group) in audit.reused.enumerated() {
                points.append(
                    Point(
                        id: "reused-\(index)", severity: .todo,
                        title: String(localized: .healthReusedTitle(count: group.count)),
                        detail: String(localized: .healthReusedDetail(names: Self.names(group, all: true))),
                        button: .healthShow(count: group.count),
                        action: .show(title: String(localized: .healthReusedList), paths: group)))
            }
            if !audit.weak.isEmpty {
                let described = audit.weak.prefix(3).map { "\($0.path) (\(Self.reason($0.weakness)))" }
                let names =
                    audit.weak.count > 3
                    ? String(localized: .healthAndMore(names: described.joined(separator: ", "), count: audit.weak.count - 3))
                    : ListFormatter.localizedString(byJoining: described)
                points.append(
                    Point(
                        id: "weak", severity: .todo, title: String(localized: .healthWeakTitle(count: audit.weak.count)),
                        detail: names + ".", button: .healthShow(count: audit.weak.count),
                        action: .show(title: String(localized: .healthWeakList), paths: audit.weak.map(\.path))))
            }
        }
        if let audit, !audit.orphans.isEmpty {
            points.append(
                Point(
                    id: "orphans", severity: .todo, title: String(localized: .healthOrphansTitle(count: audit.orphans.count)),
                    detail: String(localized: .healthOrphansDetail(names: Self.names(audit.orphans))),
                    button: .healthShow(count: audit.orphans.count),
                    action: .show(title: String(localized: .healthOrphansList), paths: audit.orphans)))
        }
        let due = vault.entries.due().map(\.entry)
        if !due.isEmpty {
            points.append(
                Point(
                    id: "due", severity: .todo, title: String(localized: .healthDueTitle(count: due.count)),
                    detail: String(localized: .healthDueDetail(names: Self.names(due.map(\.path)))),
                    button: .healthShow(count: due.count), action: .showDev))
        }
        if let audit {
            if !audit.withoutOtp.isEmpty {
                points.append(
                    Point(
                        id: "otp", severity: .tip, title: String(localized: .healthOtpTitle(count: audit.withoutOtp.count)),
                        detail: String(localized: .healthOtpDetail(names: Self.names(audit.withoutOtp))),
                        button: .healthShow(count: audit.withoutOtp.count),
                        action: .show(title: String(localized: .healthOtpList), paths: audit.withoutOtp)))
            }
            if let oldest = audit.old.first {
                let since = Date(unixSeconds: oldest.since).formatted(.dateTime.month(.wide).year())
                points.append(
                    Point(
                        id: "old", severity: .tip, title: String(localized: .healthOldTitle(count: audit.old.count)),
                        detail: String(localized: .healthOldDetail(path: oldest.path, since: since)),
                        button: .healthShow(count: audit.old.count),
                        action: .show(title: String(localized: .healthOldList), paths: audit.old.map(\.path))))
            }
        }
        return points.enumerated().sorted { a, b in
            a.element.severity != b.element.severity ? a.element.severity < b.element.severity : a.offset < b.offset
        }
        .map(\.element)
    }

    /// The points the sidebar counts: those worth doing, not the tips.
    var openCount: Int { points.count { $0.severity != .tip } }

    /// What is fine, and what was not checked.
    var facts: [Fact] {
        guard let audit else { return [] }
        var facts: [Fact] = []
        if audit.unreadable.isEmpty {
            facts.append(
                Fact(
                    id: "readable", kind: .fine, title: String(localized: .healthReadable(count: Int(audit.checked))),
                    detail: String(localized: .healthCheckedAt(time: analyzedAt.map(Formats.time) ?? ""))))
        }
        for check in audit.keys where Self.keyPoint(check) == nil {
            guard let key = check.key else { continue }
            facts.append(
                Fact(
                    id: "key-\(check.recipient)", kind: .fine,
                    title: String(localized: .healthKeyValid(name: Identity.name(of: key.userId))),
                    detail: key.expires.map { String(localized: .healthKeyUntil(day: Formats.day($0))) }
                        ?? String(localized: .healthKeyNoExpiry)))
        }
        facts.append(
            Fact(
                id: "leaks", kind: .notChecked, title: String(localized: .healthLeaksTitle),
                detail: String(localized: .healthLeaksDetail)))
        return facts
    }

    // MARK: The keys

    func select(_ index: Int) {
        guard points.indices.contains(index) else { return }
        selection = index
    }

    func moveSelection(by offset: Int) {
        let count = points.count
        guard count > 0 else { return }
        selection = min(max(selection + offset, 0), count - 1)
    }

    var selectedPoint: Point? {
        points.indices.contains(selection) ? points[selection] : nil
    }

    // MARK: Words

    /// A key that expired, expires within 30 days, or that GnuPG does not
    /// know: the folders encrypted for it are at stake.
    private static func keyPoint(_ check: KeyCheck) -> Point? {
        let folders = check.folders.map { $0.isEmpty ? String(localized: .healthRoot) : $0 }
        let where_ = ListFormatter.localizedString(byJoining: folders)
        guard let key = check.key else {
            return Point(
                id: "key-\(check.recipient)", severity: .todo,
                title: String(localized: .healthKeyUnknownTitle(key: Self.shortKey(check.recipient))),
                detail: String(localized: .healthKeyUnknownDetail(folders: where_)), button: nil, action: nil)
        }
        guard let expires = key.expires else { return nil }
        let left = Date(unixSeconds: expires).timeIntervalSinceNow
        let name = Identity.name(of: key.userId)
        if left < 0 {
            return Point(
                id: "key-\(check.recipient)", severity: .todo, title: String(localized: .healthKeyExpiredTitle(name: name)),
                detail: String(localized: .healthKeyExpiredDetail(day: Formats.day(expires), folders: where_)),
                button: nil, action: nil)
        }
        if left < 30 * 24 * 3600 {
            return Point(
                id: "key-\(check.recipient)", severity: .todo, title: String(localized: .healthKeyExpiringTitle(name: name)),
                detail: String(localized: .healthKeyExpiringDetail(day: Formats.day(expires), folders: where_)),
                button: nil, action: nil)
        }
        return nil
    }

    /// A fingerprint is too long for a title: its last 16 characters, the
    /// key id. An email stays as it is.
    private static func shortKey(_ recipient: String) -> String {
        let isFingerprint = recipient.count > 16 && recipient.allSatisfy(\.isHexDigit)
        return isFingerprint ? String(recipient.suffix(16)) : recipient
    }

    private static func reason(_ weakness: Weakness) -> String {
        switch weakness {
        case .common: String(localized: .healthWeakCommon)
        case .short(let length): String(localized: .healthWeakShort(count: Int(length)))
        case .simple: String(localized: .healthWeakSimple)
        }
    }

    /// "a, b and c", or "a, b and 4 others".
    private static func names(_ paths: [String], all: Bool = false) -> String {
        if all || paths.count <= 3 { return ListFormatter.localizedString(byJoining: paths) }
        return String(localized: .healthAndMore(names: paths.prefix(2).joined(separator: ", "), count: paths.count - 2))
    }
}
