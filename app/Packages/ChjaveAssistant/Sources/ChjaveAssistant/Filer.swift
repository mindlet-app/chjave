import Foundation

/// What the person lets leave the Mac with their sentence. Passwords, 2FA
/// codes, notes and the encrypted files never leave, whatever the choice.
public enum Sharing: String, CaseIterable, Sendable {
    /// The sentence typed, and nothing else.
    case sentence
    /// The sentence and the names of the folders: enough to follow them.
    case folders
    /// The sentence and the name of every entry: the model sees the habits
    /// of the store, and the accounts that may already be there.
    case names
}

/// A sentence that describes an account, and what to send with it.
public struct FilingRequest: Sendable, Equatable {
    public var description: String
    /// Every entry of the store, by path. Read here; sent only as `sharing` allows.
    public var entries: [String]
    public var sharing: Sharing
    /// The language the reason is written in: "fr", "en".
    public var language: String

    public init(description: String, entries: [String], sharing: Sharing, language: String) {
        self.description = description
        self.entries = entries
        self.sharing = sharing
        self.language = language
    }
}

/// Where to file the entry, and what to fill in. The person checks it
/// before anything is created.
public struct FilingSuggestion: Sendable, Equatable {
    /// "mindlet/qonto.com".
    public var path: String
    public var username: String
    public var url: String
    public var notes: String
    /// Why there, in one sentence.
    public var reason: String
    /// Entries of the store that may be the same account. Checked on the
    /// Mac: only paths that really exist.
    public var similar: [String]
    /// True when `path` is already an entry.
    public var exists: Bool
}

/// The task: file an entry from a sentence. The same for every provider.
public enum Filer {
    /// Asks `provider` where the account goes.
    public static func suggest(
        _ request: FilingRequest, provider: any AssistantProvider, model: String, apiKey: String
    ) async throws -> FilingSuggestion {
        let completion = CompletionRequest(
            model: model, instructions: instructions, prompt: prompt(for: request), schema: schema)
        let answer = try await provider.complete(completion, apiKey: apiKey)
        return try suggestion(from: answer, for: request)
    }

    static let instructions = """
        You file entries in a password store kept with pass, the standard Unix password manager. \
        An entry is an encrypted file and its path is its name; folders are separated by "/". \
        From a short description of an account, propose where to file it and what to fill in.

        How to name:
        - The last part of the path is the domain of the site, in lower case: github.com, qonto.com, \
        impots.gouv.fr. Without a site (a Wi-Fi network, a door code, a device), use a short lower-case \
        name with dashes: wifi-home.
        - The first folder says who can read the entry: perso for personal accounts, the name of the \
        company or team for shared ones. Prefer a folder that already exists; create a new top folder \
        only when none fits.
        - Two accounts on the same site: the domain becomes a folder, e.g. google.com/contact.
        - At most three levels. No spaces, no accents, nothing secret: names are not encrypted.
        - When existing names are given, follow their habits: case, separators, depth, language.

        The fields:
        - path: the full path, without a leading or trailing slash.
        - username: the login or email address if the description gives one, else "".
        - url: the address of the sign-in page if you know it with confidence, else "https://" and \
        the domain, else "".
        - notes: only facts from the description worth keeping, such as what the account is for; else "".
        - reason: one short sentence, in the language asked for, saying why this place.
        - similar: paths from the list of entries that may be the same account; [] when no list is given.

        Never write a password, a code or any secret, even if the description contains one.
        """

    static let schema: JSONValue = [
        "type": "object",
        "properties": [
            "path": ["type": "string"],
            "username": ["type": "string"],
            "url": ["type": "string"],
            "notes": ["type": "string"],
            "reason": ["type": "string"],
            "similar": ["type": "array", "items": ["type": "string"]],
        ],
        "required": ["path", "username", "url", "notes", "reason", "similar"],
        "additionalProperties": false,
    ]

    /// The question, with only what `sharing` lets go.
    static func prompt(for request: FilingRequest) -> String {
        var parts = ["The account, as the person describes it:\n<description>\n\(request.description)\n</description>"]
        switch request.sharing {
        case .sentence:
            parts.append("The person chose not to share the names in their store.")
        case .folders:
            let folders = folders(of: request.entries)
            parts.append(
                folders.isEmpty
                    ? "The store has no folder yet."
                    : "The folders of the store, one per line:\n<folders>\n\(folders.joined(separator: "\n"))\n</folders>")
        case .names:
            let names = request.entries.sorted()
            parts.append(
                names.isEmpty
                    ? "The store is empty."
                    : "The entries of the store, one per line:\n<entries>\n\(names.joined(separator: "\n"))\n</entries>")
        }
        let language = Locale(identifier: "en").localizedString(forLanguageCode: request.language) ?? request.language
        parts.append("Write the reason in \(language).")
        return parts.joined(separator: "\n\n")
    }

    /// Every folder that holds an entry, at any depth: "a", "a/b" for "a/b/c".
    static func folders(of entries: [String]) -> [String] {
        var folders = Set<String>()
        for entry in entries {
            var parts = entry.split(separator: "/").dropLast()
            while !parts.isEmpty {
                folders.insert(parts.joined(separator: "/"))
                parts = parts.dropLast()
            }
        }
        return folders.sorted()
    }

    /// Reads the answer, and does not take its word for anything that can
    /// be checked here.
    static func suggestion(from answer: JSONValue, for request: FilingRequest) throws -> FilingSuggestion {
        func text(_ key: String) -> String {
            (answer[key]?.string ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        }
        let path = clean(text("path"))
        guard !path.isEmpty else { throw AssistantError.unreadable("no path") }
        let existing = Set(request.entries)
        let named = (answer["similar"]?.array ?? []).compactMap(\.string).filter { existing.contains($0) }
        let similar = (named + lookalikes(of: path, in: request.entries)).filter { $0 != path }
        return FilingSuggestion(
            path: path, username: text("username"), url: text("url"), notes: text("notes"), reason: text("reason"),
            similar: similar.reduce(into: []) { if !$0.contains($1) { $0.append($1) } },
            exists: existing.contains(path))
    }

    /// A path pass accepts: no empty part, no "." or "..", no spaces around.
    static func clean(_ path: String) -> String {
        path.split(separator: "/")
            .map { $0.trimmingCharacters(in: .whitespaces) }
            .filter { !$0.isEmpty && $0 != "." && $0 != ".." }
            .joined(separator: "/")
    }

    /// Entries that name the same site as `path`: "perso/qonto.com" or
    /// "banque/qonto" for "mindlet/qonto.com". Works whatever was shared,
    /// since it runs here.
    static func lookalikes(of path: String, in entries: [String]) -> [String] {
        let sites = Set(path.lowercased().split(separator: "/").filter { $0.contains(".") }.compactMap(site(of:)))
        guard !sites.isEmpty else { return [] }
        return entries.filter { entry in
            entry.lowercased().split(separator: "/").contains { sites.contains(site(of: $0) ?? String($0)) }
        }
        .sorted()
    }

    /// The name of a site without its "www." and its ending: "qonto" for
    /// "www.qonto.com", "impots" for "impots.gouv.fr". Nil for a part too
    /// short to mean anything.
    private static func site(of part: Substring) -> String? {
        var labels = part.split(separator: ".")
        if labels.first == "www" { labels.removeFirst() }
        guard let name = labels.first, name.count >= 3 else { return nil }
        return String(name)
    }
}
