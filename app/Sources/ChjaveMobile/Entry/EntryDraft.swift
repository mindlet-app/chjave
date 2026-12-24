import ChjaveCore
import Foundation

/// An entry being written: what the form holds before it is saved. What the
/// form does not show (the variable and the expiry of a developer secret)
/// is kept as it was.
struct EntryDraft: Equatable {
    var folder: String
    var name: String
    var username: String
    var password: String
    var url: String
    var otpUri: String?
    var notes: String
    private var env: String?
    private var expires: String?

    /// A new entry, in `folder`.
    init(folder: String = "") {
        self.folder = folder
        name = ""
        username = ""
        password = ""
        url = ""
        otpUri = nil
        notes = ""
    }

    /// An entry as it is today.
    init(path: String, secret: SecretData) {
        let split = Self.split(path)
        folder = split.folder
        name = split.name
        username = secret.username ?? ""
        password = secret.password
        url = secret.url ?? ""
        otpUri = secret.otpUri
        notes = secret.notes
        env = secret.env
        expires = secret.expires
    }

    /// "mindlet/github": the folder and the name, without stray slashes or
    /// spaces at either end.
    var path: String {
        let folder = Self.clean(folder)
        let name = Self.clean(name)
        return folder.isEmpty ? name : "\(folder)/\(name)"
    }

    var isNamed: Bool { !Self.clean(name).isEmpty }

    var secret: SecretData {
        SecretData(
            password: password,
            username: Self.optional(username),
            url: Self.optional(url),
            otpUri: otpUri,
            env: env,
            expires: expires,
            notes: notes.trimmingCharacters(in: .whitespacesAndNewlines)
        )
    }

    static func split(_ path: String) -> (folder: String, name: String) {
        guard let slash = path.lastIndex(of: "/") else { return ("", path) }
        return (String(path[..<slash]), String(path[path.index(after: slash)...]))
    }

    private static func clean(_ part: String) -> String {
        part.trimmingCharacters(in: .whitespacesAndNewlines)
            .split(separator: "/", omittingEmptySubsequences: true)
            .map { $0.trimmingCharacters(in: .whitespaces) }
            .filter { !$0.isEmpty }
            .joined(separator: "/")
    }

    private static func optional(_ text: String) -> String? {
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        return trimmed.isEmpty ? nil : trimmed
    }
}
