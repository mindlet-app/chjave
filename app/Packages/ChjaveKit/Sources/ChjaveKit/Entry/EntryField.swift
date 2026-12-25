import ChjaveCore

/// A field of an entry, by the name the core gives it in the history. In the
/// order the forms show them.
public enum EntryField: String, CaseIterable, Identifiable, Sendable {
    case password, username, url, otp, env, expires, notes

    public var id: Self { self }

    /// The value as written, "" when there is none.
    public func text(in secret: SecretData) -> String {
        switch self {
        case .password: secret.password
        case .username: secret.username ?? ""
        case .url: secret.url ?? ""
        case .otp: secret.otpUri ?? ""
        case .env: secret.env ?? ""
        case .expires: secret.expires ?? ""
        case .notes: secret.notes
        }
    }

    /// The value to compare: a trailing new line is not a difference.
    public func value(in secret: SecretData) -> String { text(in: secret).nonBlank ?? "" }

    /// Takes this field of `source` into `target`.
    public func copy(from source: SecretData, to target: inout SecretData) {
        switch self {
        case .password: target.password = source.password
        case .username: target.username = source.username
        case .url: target.url = source.url
        case .otp: target.otpUri = source.otpUri
        case .env: target.env = source.env
        case .expires: target.expires = source.expires
        case .notes: target.notes = source.notes
        }
    }

    /// The fields where two versions of an entry differ.
    public static func differences(_ one: SecretData, _ other: SecretData) -> [EntryField] {
        allCases.filter { $0.value(in: one) != $0.value(in: other) }
    }
}
