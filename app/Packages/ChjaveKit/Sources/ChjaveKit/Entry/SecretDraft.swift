import ChjaveCore

/// The fields of an entry while a form edits them: what is typed, as it is
/// typed. Nothing is trimmed or built before it is saved.
public struct SecretDraft: Equatable, Sendable {
    public var password = ""
    public var username = ""
    public var url = ""
    /// The `otpauth://` address a site gives, or its secret alone. Empty: no
    /// two-factor code.
    public var otp = ""
    /// The variable of a secret for developers. Empty: none.
    public var env = ""
    /// The day it stops working, "2027-03-01". Empty: none.
    public var expires = ""
    public var notes = ""

    public init() {}

    public init(_ secret: SecretData) {
        password = secret.password
        username = secret.username ?? ""
        url = secret.url ?? ""
        otp = secret.otpUri ?? ""
        env = secret.env ?? ""
        expires = secret.expires ?? ""
        notes = secret.notes
    }

    /// The address the codes come from: as pasted, or built from the secret
    /// alone, named after the entry at `path`. Nil when empty or not valid.
    public func otpAddress(for path: String) -> String? {
        Self.otpAddress(otp, for: path)
    }

    public static func otpAddress(_ text: String, for path: String) -> String? {
        text.nonBlank.flatMap { try? ChjaveCore.otpAddress(text: $0, issuer: FolderTree.name(of: path)) }
    }

    public func otpIsInvalid(for path: String) -> Bool { otp.nonBlank != nil && otpAddress(for: path) == nil }
    public var envIsInvalid: Bool { env.nonBlank.map { !isVariableName(name: $0) } ?? false }
    public var expiresIsInvalid: Bool { expires.nonBlank.map { !isDay(text: $0) } ?? false }

    /// What is written for the entry at `path`.
    public func secret(for path: String) -> SecretData {
        SecretData(
            password: password, username: username.nonBlank, url: url.nonBlank, otpUri: otpAddress(for: path),
            env: env.nonBlank, expires: expires.nonBlank, notes: notes)
    }
}
