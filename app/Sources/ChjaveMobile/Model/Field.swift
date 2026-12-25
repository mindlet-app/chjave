import ChjaveCore
import ChjaveKit
import Foundation

/// The words of the iPhone for the fields of an entry.
extension EntryField {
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

    /// A value that may be shown on screen: the password is never shown
    /// without asking, and a 2FA setup is named, not written.
    func display(in secret: SecretData, revealed: Bool = false) -> String {
        let value = value(in: secret)
        guard !value.isEmpty else { return "—" }
        return switch self {
        case .password: revealed ? value : String(repeating: "•", count: min(max(value.count, 8), 16))
        case .otp: Self.otpName(value)
        default: value
        }
    }

    /// "GitHub · ada@example.com", from an `otpauth://` address.
    static func otpName(_ address: String) -> String {
        let code = OtpCode.from(address)
        var parts = [code?.issuer, code?.account].compactMap { $0?.nonBlank }
        // A key typed alone is named after its site twice: say it once.
        if parts.count == 2, parts[0] == parts[1] { parts.removeLast() }
        return parts.isEmpty ? "TOTP" : parts.joined(separator: " · ")
    }
}

extension Set<EntryField> {
    /// Fields ticked in a list: `$set[ticks: field]` is the binding of a
    /// toggle.
    subscript(ticks field: EntryField) -> Bool {
        get { contains(field) }
        set { if newValue { insert(field) } else { remove(field) } }
    }
}
