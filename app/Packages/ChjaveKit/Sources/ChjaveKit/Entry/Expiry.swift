import ChjaveCore
import Foundation

/// Where a secret for developers stands with its expiry. Such a secret, an
/// API key or a token, is an entry with two more lines the core reads:
/// `env:` and `expires:`. The core remembers both once the entry was
/// decrypted here: a list knows them without decrypting anything.
public enum Expiry: Equatable, Sendable {
    /// Past, or today (0 days).
    case expired(days: Int)
    /// Within `soonDays`.
    case soon(days: Int)
    case later(days: Int)

    /// How long before its expiry a secret is shown as due. The same as the
    /// command line.
    public static let soonDays = 30

    /// Nil when there is no expiry, or a date written another way: it is then
    /// shown as written, never counted wrong.
    public init?(_ expires: String?, now: Date = .now) {
        guard let expires = expires?.nonBlank, let left = daysUntil(expires: expires, unixSeconds: now.unixSeconds)
        else { return nil }
        let days = Int(left)
        self = days <= 0 ? .expired(days: -days) : days <= Self.soonDays ? .soon(days: days) : .later(days: days)
    }

    /// True when it needs looking at: expired, or soon.
    public var isDue: Bool {
        if case .later = self { false } else { true }
    }

    public var isOverdue: Bool {
        if case .expired = self { true } else { false }
    }

    /// Days before the expiry, negative once past: what sorts a list.
    public var daysLeft: Int {
        switch self {
        case .expired(let days): -days
        case .soon(let days), .later(let days): days
        }
    }
}

extension Entry {
    /// True for a secret for developers: it has a variable or an expiry, or it
    /// sits in a folder named `dev` (known before it is decrypted).
    public var isDevSecret: Bool {
        env != nil || expires != nil || folder.split(separator: "/").contains("dev")
    }

    public var expiry: Expiry? { Expiry(expires) }
}

extension SecretData {
    public var isDevSecret: Bool { env?.nonBlank != nil || expires?.nonBlank != nil }
}

extension [Entry] {
    /// Those expired, or due within 30 days, the soonest first.
    public func due(at now: Date = .now) -> [(entry: Entry, expiry: Expiry)] {
        compactMap { entry in Expiry(entry.expires, now: now).map { (entry, $0) } }
            .filter(\.1.isDue)
            .sorted { $0.1.daysLeft < $1.1.daysLeft }
    }
}
