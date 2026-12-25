import ChjaveCore
import ChjaveKit
import Foundation

/// How the window writes dates, keys and codes. One place, so a date reads
/// the same in the detail, the journal and the first launch.
enum Formats {
    // Slow to make and safe to share: one of each, not one per line drawn.
    private static let momentWriter = make(DateFormatter()) {
        $0.dateStyle = .medium
        $0.timeStyle = .short
        $0.doesRelativeDateFormatting = true
    }
    private static let relativeDayWriter = make(DateFormatter()) {
        $0.dateStyle = .medium
        $0.timeStyle = .none
        $0.doesRelativeDateFormatting = true
    }
    /// A day written in a file has no hour: read and written in UTC, it
    /// stays the same day everywhere.
    private static let utcDay: Date.FormatStyle = {
        var style = Date.FormatStyle(date: .long, time: .omitted)
        style.timeZone = .gmt
        return style
    }()

    private static func make<Writer>(_ writer: Writer, _ setUp: (Writer) -> Void) -> Writer {
        setUp(writer)
        return writer
    }

    /// "today at 11:15", "12 Nov 2026 at 09:14", in the system's language.
    static func moment(_ date: Date) -> String {
        momentWriter.string(from: date)
    }

    static func moment(_ unixSeconds: UInt64) -> String {
        moment(Date(unixSeconds: unixSeconds))
    }

    /// "2 min. ago", in the system's language.
    static func ago(_ unixSeconds: UInt64) -> String {
        let date = Date(unixSeconds: unixSeconds)
        // Under a minute, a count of seconds would only flicker.
        guard Date.now.timeIntervalSince(date) >= 60 else { return String(localized: .timeJustNow) }
        // `.abbreviated` reads "2 min. ago"; the narrow style gives "-2 min" in French.
        return date.formatted(.relative(presentation: .numeric, unitsStyle: .abbreviated))
    }

    /// A delay in full words: "10 minutes", "1 hour".
    static func duration(_ seconds: TimeInterval) -> String {
        Duration.seconds(seconds).formatted(.units(allowed: [.hours, .minutes, .seconds], width: .wide))
    }

    /// "13:38".
    static func time(_ date: Date) -> String {
        date.formatted(date: .omitted, time: .shortened)
    }

    /// "4 Dec".
    static func shortDay(_ date: Date) -> String {
        date.formatted(.dateTime.day().month(.abbreviated))
    }

    /// "14 March 2025".
    static func day(_ unixSeconds: UInt64) -> String {
        Date(unixSeconds: unixSeconds).formatted(date: .long, time: .omitted)
    }

    /// The same where there is little room: "24 Dec 2026".
    static func shortDay(_ unixSeconds: UInt64) -> String {
        Date(unixSeconds: unixSeconds).formatted(date: .abbreviated, time: .omitted)
    }

    /// The title of a day in the journal: "today · Friday 4 December".
    static func journalDay(_ date: Date) -> String {
        let full = date.formatted(.dateTime.weekday(.wide).day().month(.wide))
        let calendar = Calendar.current
        guard calendar.isDateInToday(date) || calendar.isDateInYesterday(date) else { return full }
        return relativeDayWriter.string(from: date) + " · " + full
    }

    /// The website of an address, as people say it: "github.com".
    static func host(_ address: String) -> String {
        let text = address.contains("://") ? address : "https://" + address
        guard let host = URL(string: text)?.host() else { return address }
        return host.hasPrefix("www.") ? String(host.dropFirst(4)) : host
    }

    /// A key in one line: "ada@example.com · A828 3691 723D CDD4 · created
    /// on 14 March 2025 · no expiry".
    static func key(_ key: KeyInfo) -> String {
        var parts = [Identity.email(of: key.userId), Fingerprint.short(key.fingerprint)].compactMap(\.self)
        if let created = key.created { parts.append(String(localized: .setupKeyCreated(day: day(created)))) }
        parts.append(expiry(of: key))
        return parts.joined(separator: " · ")
    }

    /// "no expiry", or the day the key stops being valid.
    static func expiry(of key: KeyInfo) -> String {
        key.expires.map { String(localized: .setupKeyExpires(day: day($0))) } ?? String(localized: .setupKeyNoExpiry)
    }

    /// Whose code an `otpauth://` address gives: "GitHub · ada@example.com".
    static func otpName(_ address: String) -> String {
        let items = URLComponents(string: address)?.queryItems ?? []
        let issuer = items.first { $0.name == "issuer" }?.value?.nonBlank
        let digits = items.first { $0.name == "digits" }?.value.flatMap(Int.init) ?? 6
        return issuer.map { String(localized: .historyOtpNamed(issuer: $0, digits: digits)) }
            ?? String(localized: .historyOtpDigits(digits: digits))
    }

    /// "1 March 2027" for "2027-03-01"; the text as is if it is not a date.
    static func expiryDay(_ expires: String) -> String {
        guard let day = expires.nonBlank, let date = try? Date(day, strategy: .iso8601.year().month().day()) else {
            return expires
        }
        return date.formatted(utcDay)
    }

    /// The line of a project's `.env.chjave` that names an entry:
    /// `STRIPE_SECRET_KEY=chjave://mindlet/dev/stripe-test`.
    static func reference(variable: String, path: String) -> String {
        let escaped = path.addingPercentEncoding(withAllowedCharacters: .urlPathAllowed) ?? path
        return variable + "=chjave://" + escaped
    }

    /// A Git address as people say it: "https://github.com/example/store.git"
    /// reads better as "github.com/example/store".
    static func remote(_ address: String) -> String {
        var text = address
        if let scheme = text.range(of: "://") { text = String(text[scheme.upperBound...]) }
        if let user = text.firstIndex(of: "@"), !text[..<user].contains("/") {
            text = String(text[text.index(after: user)...])
        }
        if text.hasSuffix(".git") { text.removeLast(4) }
        return tilde(text)
    }

    /// The weight of a file: "2.1 MB".
    static func size(_ bytes: UInt64) -> String {
        Int64(clamping: bytes).formatted(.byteCount(style: .file))
    }

    /// A path with `~` for the home folder.
    static func tilde(_ path: String) -> String {
        (path as NSString).abbreviatingWithTildeInPath
    }
}
