import Foundation

/// Who a key or a change belongs to, as GnuPG and Git write it:
/// "Ada Example <ada@example.com>".
public enum Identity {
    /// "Ada Example"; the address when there is no name.
    public static func name(of userId: String) -> String {
        userId.split(separator: "<", omittingEmptySubsequences: false).first.map(String.init)?.nonBlank
            ?? email(of: userId) ?? userId
    }

    public static func email(of userId: String) -> String? {
        guard let start = userId.firstIndex(of: "<"), let end = userId.lastIndex(of: ">"), start < end else { return nil }
        return String(userId[userId.index(after: start)..<end]).nonBlank
    }
}

/// The fingerprint of a key, in groups of four, as people compare it.
public enum Fingerprint {
    /// Its end, enough to tell keys apart: "A828 3691 723D CDD4".
    public static func short(_ fingerprint: String) -> String {
        groups(fingerprint.suffix(16)).joined(separator: " ")
    }

    /// The whole of it, as its owner reads it aloud: two lines of five groups.
    /// The same shape on every device: both people look at the same thing.
    public static func lines(_ fingerprint: String) -> [String] {
        let groups = groups(fingerprint.uppercased().filter { !$0.isWhitespace })
        return stride(from: 0, to: groups.count, by: 5).map {
            groups[$0..<min($0 + 5, groups.count)].joined(separator: " ")
        }
    }

    private static func groups(_ text: some StringProtocol) -> [String] {
        let characters = Array(text)
        return stride(from: 0, to: characters.count, by: 4).map {
            String(characters[$0..<min($0 + 4, characters.count)])
        }
    }
}
