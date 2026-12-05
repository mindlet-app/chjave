import ChjaveCore
import Foundation

/// Secrets for developers: an API key, a token. An entry like any other,
/// with two more lines the core reads, `env:` and `expires:`. The core
/// remembers both once an entry was decrypted on this Mac: the list knows
/// them without decrypting the store again.

/// Where a secret stands with its expiry.
enum Expiry: Equatable {
    /// Past, or today (0 days).
    case expired(days: Int)
    /// Within `soonDays`.
    case soon(days: Int)
    case later(days: Int)

    /// How long before its expiry a secret is shown as due. The same as
    /// the command line.
    static let soonDays = 30

    /// Nil when there is no expiry, or a date written another way: it is
    /// then shown as written, never counted wrong.
    init?(_ expires: String?, now: Date = .now) {
        guard let expires = expires?.nonBlank,
            let left = daysUntil(expires: expires, unixSeconds: UInt64(max(now.timeIntervalSince1970, 0)))
        else { return nil }
        let days = Int(left)
        if days <= 0 {
            self = .expired(days: -days)
        } else if days <= Self.soonDays {
            self = .soon(days: days)
        } else {
            self = .later(days: days)
        }
    }

    /// True when it needs looking at: expired, or soon.
    var isDue: Bool {
        if case .later = self { false } else { true }
    }

    var isOverdue: Bool {
        if case .expired = self { true } else { false }
    }

    /// Days before the expiry, negative once past: what sorts the list.
    var daysLeft: Int {
        switch self {
        case .expired(let days): -days
        case .soon(let days), .later(let days): days
        }
    }

    /// "in 86 days", "expired 4 days ago".
    var words: LocalizedStringResource {
        switch self {
        case .expired(0): .expiryToday
        case .expired(let days): .expiryAgo(days: days)
        case .soon(1): .expiryTomorrow
        case .soon(let days), .later(let days): .expiryIn(days: days)
        }
    }

    /// The short word of a line in the list. Nil when nothing is due.
    var tag: LocalizedStringResource? {
        switch self {
        case .expired: .tagExpired
        case .soon(let days): .tagDaysLeft(days: days)
        case .later: nil
        }
    }
}

extension Entry {
    /// True for a secret for developers: it has a variable or an expiry,
    /// or it sits in a folder named `dev` (known before it is decrypted).
    var isDevSecret: Bool {
        env != nil || expires != nil || path.split(separator: "/").dropLast().contains("dev")
    }

    var expiry: Expiry? { Expiry(expires) }
}

extension SecretData {
    var isDevSecret: Bool { env?.nonBlank != nil || expires?.nonBlank != nil }
}

extension Formats {
    /// "1 March 2027" for "2027-03-01"; the text as is if it is not a date.
    static func expiryDay(_ text: String) -> String {
        let reader = DateFormatter()
        reader.locale = Locale(identifier: "en_US_POSIX")
        reader.timeZone = TimeZone(identifier: "UTC")
        reader.dateFormat = "yyyy-MM-dd"
        guard let date = reader.date(from: text.trimmingCharacters(in: .whitespaces)) else { return text }
        var style = Date.FormatStyle(date: .long, time: .omitted)
        style.timeZone = TimeZone(identifier: "UTC")!
        return date.formatted(style)
    }

    /// The line of a project's `.env.chjave` that names an entry:
    /// `STRIPE_SECRET_KEY=chjave://mindlet/dev/stripe-test`.
    static func reference(variable: String, path: String) -> String {
        let escaped = path.addingPercentEncoding(withAllowedCharacters: .urlPathAllowed) ?? path
        return variable + "=chjave://" + escaped
    }
}
