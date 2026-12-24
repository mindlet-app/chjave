import ChjaveCore
import Foundation

/// A field of an entry, by the name the history and the core give it:
/// "password", "username", "url", "otp", "env", "expires", "notes".
enum Field: String, CaseIterable, Identifiable {
    case password, username, url, otp, env, expires, notes

    var id: Self { self }

    var title: String {
        switch self {
        case .password: String(localized: "Password")
        case .username: String(localized: "Username")
        case .url: String(localized: "Address")
        case .otp: String(localized: "2FA code")
        case .env: String(localized: "Variable")
        case .expires: String(localized: "Expires")
        case .notes: String(localized: "Notes")
        }
    }

    /// The value as written. A trailing new line is not a difference.
    func value(in secret: SecretData) -> String {
        let raw = switch self {
        case .password: secret.password
        case .username: secret.username ?? ""
        case .url: secret.url ?? ""
        case .otp: secret.otpUri ?? ""
        case .env: secret.env ?? ""
        case .expires: secret.expires ?? ""
        case .notes: secret.notes
        }
        return raw.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    /// Takes this field of `source` into `target`.
    func copy(from source: SecretData, to target: inout SecretData) {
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

    /// A value that may be shown on screen: the password is never shown
    /// without asking, and a 2FA setup is named, not written.
    func display(in secret: SecretData, revealed: Bool) -> String {
        let value = value(in: secret)
        guard !value.isEmpty else { return "—" }
        switch self {
        case .password:
            return revealed ? value : String(repeating: "•", count: min(max(value.count, 8), 16))
        case .otp:
            return Self.otpName(value)
        default:
            return value
        }
    }

    /// The fields where two versions of an entry differ.
    static func differences(_ one: SecretData, _ other: SecretData) -> [Field] {
        allCases.filter { $0.value(in: one) != $0.value(in: other) }
    }

    /// "GitHub · ada@example.com", from an `otpauth://` address.
    static func otpName(_ uri: String) -> String {
        let code = try? otpCode(uri: uri, unixSeconds: VaultModel.now)
        var parts = [code?.issuer, code?.account].compactMap { $0 }.filter { !$0.isEmpty }
        // A key typed alone is named after its site twice: say it once.
        if parts.count == 2, parts[0] == parts[1] { parts.removeLast() }
        return parts.isEmpty ? "TOTP" : parts.joined(separator: " · ")
    }
}

/// Fields ticked in a list, one toggle each: `$set[field]` is the binding
/// of a toggle.
struct FieldSet: Equatable {
    private var fields: Set<Field> = []

    subscript(field: Field) -> Bool {
        get { fields.contains(field) }
        set {
            if newValue { fields.insert(field) } else { fields.remove(field) }
        }
    }

    var isEmpty: Bool { fields.isEmpty }
}
