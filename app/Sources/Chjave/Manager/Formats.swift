import ChjaveCore
import Foundation

/// How the window writes dates, keys and codes. One place, so a date reads
/// the same in the detail, the journal and the first launch.
enum Formats {
    /// "today at 11:15", "12 Nov 2026 at 09:14", in the system's language.
    static func moment(_ date: Date) -> String {
        let formatter = DateFormatter()
        formatter.dateStyle = .medium
        formatter.timeStyle = .short
        formatter.doesRelativeDateFormatting = true
        return formatter.string(from: date)
    }

    static func moment(_ unixSeconds: UInt64) -> String {
        moment(Date(timeIntervalSince1970: TimeInterval(unixSeconds)))
    }

    /// "2 min. ago", in the system's language.
    static func ago(_ unixSeconds: UInt64) -> String {
        let date = Date(timeIntervalSince1970: TimeInterval(unixSeconds))
        // Under a minute, a count of seconds would only flicker.
        guard Date.now.timeIntervalSince(date) >= 60 else { return String(localized: .timeJustNow) }
        let formatter = RelativeDateTimeFormatter()
        // `.short` reads "2 min. ago"; the abbreviated style gives "-2 min" in French.
        formatter.unitsStyle = .short
        return formatter.localizedString(for: date, relativeTo: .now)
    }

    /// A delay in full words: "10 minutes", "1 hour".
    static func duration(_ seconds: TimeInterval) -> String {
        let formatter = DateComponentsFormatter()
        formatter.unitsStyle = .full
        formatter.allowedUnits = [.hour, .minute, .second]
        return formatter.string(from: seconds) ?? ""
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
        Date(timeIntervalSince1970: TimeInterval(unixSeconds)).formatted(date: .long, time: .omitted)
    }

    /// The same where there is little room: "24 Dec 2026".
    static func shortDay(_ unixSeconds: UInt64) -> String {
        Date(timeIntervalSince1970: TimeInterval(unixSeconds)).formatted(date: .abbreviated, time: .omitted)
    }

    /// The title of a day in the journal: "today · Friday 4 December".
    static func journalDay(_ date: Date) -> String {
        let full = date.formatted(.dateTime.weekday(.wide).day().month(.wide))
        let calendar = Calendar.current
        guard calendar.isDateInToday(date) || calendar.isDateInYesterday(date) else { return full }
        let formatter = DateFormatter()
        formatter.dateStyle = .medium
        formatter.timeStyle = .none
        formatter.doesRelativeDateFormatting = true
        return formatter.string(from: date) + " · " + full
    }

    /// The end of a fingerprint, as people compare keys: "A828 3691 723D CDD4".
    static func fingerprint(_ fingerprint: String) -> String {
        let end = Array(fingerprint.suffix(16))
        return stride(from: 0, to: end.count, by: 4).map { String(end[$0..<min($0 + 4, end.count)]) }
            .joined(separator: " ")
    }

    /// A whole fingerprint, in groups of four, as its owner reads it aloud:
    /// two lines of five groups.
    static func fingerprintLines(_ fingerprint: String) -> [String] {
        let characters = Array(fingerprint.uppercased().filter { !$0.isWhitespace })
        let groups = stride(from: 0, to: characters.count, by: 4).map {
            String(characters[$0..<min($0 + 4, characters.count)])
        }
        return stride(from: 0, to: groups.count, by: 5).map { groups[$0..<min($0 + 5, groups.count)].joined(separator: " ") }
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
        var parts = [email(of: key.userId), fingerprint(key.fingerprint)].compactMap(\.self)
        if let created = key.created { parts.append(String(localized: .setupKeyCreated(day: day(created)))) }
        parts.append(expiry(of: key))
        return parts.joined(separator: " · ")
    }

    /// "no expiry", or the day the key stops being valid.
    static func expiry(of key: KeyInfo) -> String {
        key.expires.map { String(localized: .setupKeyExpires(day: day($0))) } ?? String(localized: .setupKeyNoExpiry)
    }

    /// The name in "Ada Example <ada@example.com>".
    static func name(of userID: String) -> String {
        let name = userID.split(separator: "<").first.map(String.init)?.trimmingCharacters(in: .whitespaces) ?? ""
        return name.isEmpty ? userID : name
    }

    /// The address in "Ada Example <ada@example.com>".
    static func email(of userID: String) -> String? {
        guard let start = userID.firstIndex(of: "<"), let end = userID.lastIndex(of: ">"), start < end else {
            return nil
        }
        return String(userID[userID.index(after: start)..<end])
    }

    /// A two-factor code in two halves, easier to read and type: "482 913".
    static func code(_ code: String) -> String {
        let half = code.count / 2
        guard code.count >= 6 else { return code }
        return code.prefix(half) + " " + code.suffix(code.count - half)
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
