import Foundation

/// The names of a store, to propose a tidier order. Only names leave the
/// Mac: the paths of the entries and which folders are shared. Passwords,
/// usernames, notes and the people a folder is shared with never do.
public struct TidyRequest: Sendable, Equatable {
    /// Every entry of the store, by path.
    public var entries: [String]
    /// The folders whose `.gpg-id` lists more than one key: moving an entry
    /// in or out changes who can read it.
    public var sharedFolders: [String]
    /// The language the reasons are written in: "fr", "en".
    public var language: String

    public init(entries: [String], sharedFolders: [String], language: String) {
        self.entries = entries
        self.sharedFolders = sharedFolders
        self.language = language
    }
}

/// One entry to move, and why.
public struct Move: Sendable, Equatable, Hashable {
    public var from: String
    public var to: String
    public var reason: String

    public init(from: String, to: String, reason: String) {
        self.from = from
        self.to = to
        self.reason = reason
    }
}

/// What the model proposes: a few moves, each accepted or skipped by the
/// person, one at a time.
public struct TidyPlan: Sendable, Equatable {
    /// One or two sentences on the order proposed.
    public var summary: String
    /// Checked on the Mac: every `from` exists, no `to` is taken.
    public var moves: [Move]
}

/// The task: propose a tidier order for a store. The same for every provider.
public enum Tidier {
    /// No plan is longer: beyond that, nobody reads each line.
    public static let maxMoves = 30

    public static func plan(
        _ request: TidyRequest, provider: any AssistantProvider, model: String, apiKey: String
    ) async throws -> TidyPlan {
        let completion = CompletionRequest(
            model: model, instructions: instructions, prompt: prompt(for: request), schema: schema,
            maxTokens: 16000, effort: .medium)
        let answer = try await provider.complete(completion, apiKey: apiKey)
        return try plan(from: answer, for: request)
    }

    static let instructions = """
        You tidy a password store kept with pass, the standard Unix password manager. An entry is an \
        encrypted file and its path is its name; folders are separated by "/". You see only the names. \
        Propose a short plan of moves that makes the store easier to find one's way in. The person \
        accepts or skips each move, one at a time, so every move must stand on its own.

        The order to aim for:
        - The first folder says who can read the entry: perso for personal accounts, the name of the \
        company or team for shared ones. Keep the folders that exist; create a new one only when \
        several entries need it.
        - The last part of a path is the domain of the site, in lower case: github.com, qonto.com, \
        impots.gouv.fr. Without a site (a Wi-Fi network, a door code, a server), a short lower-case \
        name with dashes.
        - Two accounts on the same site: the domain becomes a folder, e.g. google.com/contact.
        - Secrets for developers (API keys, tokens, webhook secrets, database URLs) go in a dev folder \
        under the folder of who can read them, named after the service: mindlet/dev/stripe-test.
        - At most three levels. No spaces, no accents.
        - Follow the habits the store already has when most entries share them, rather than imposing new ones.

        What not to do:
        - Never move an entry into or out of a folder listed as shared: that would change who can read it.
        - Do not move an entry only to change its case or a separator if the rest of the store does the same.
        - Do not move an entry whose name does not tell enough to know where it belongs.
        - Never give two moves the same destination, nor a destination that is already an entry.
        - At most 30 moves, the most useful first. An already tidy store gets an empty plan.

        The fields:
        - summary: one or two short sentences, in the language asked for, on the order proposed. \
        For an empty plan, say the store is already in order.
        - moves: each with from (an existing entry), to (the new path, without a leading or trailing \
        slash) and reason (one short sentence, in the language asked for).
        """

    static let schema: JSONValue = [
        "type": "object",
        "properties": [
            "summary": ["type": "string"],
            "moves": [
                "type": "array",
                "items": [
                    "type": "object",
                    "properties": [
                        "from": ["type": "string"],
                        "to": ["type": "string"],
                        "reason": ["type": "string"],
                    ],
                    "required": ["from", "to", "reason"],
                    "additionalProperties": false,
                ],
            ],
        ],
        "required": ["summary", "moves"],
        "additionalProperties": false,
    ]

    /// The question: the names, and which folders are shared.
    static func prompt(for request: TidyRequest) -> String {
        var parts = [
            request.entries.isEmpty
                ? "The store is empty."
                : "The entries of the store, one per line:\n<entries>\n\(request.entries.sorted().joined(separator: "\n"))\n</entries>"
        ]
        parts.append(
            request.sharedFolders.isEmpty
                ? "No folder is shared."
                : "The folders shared with other people, one per line; their subfolders are shared too:\n<shared>\n\(request.sharedFolders.sorted().joined(separator: "\n"))\n</shared>"
        )
        let language = Locale(identifier: "en").localizedString(forLanguageCode: request.language) ?? request.language
        parts.append("Write the summary and the reasons in \(language).")
        return parts.joined(separator: "\n\n")
    }

    /// Reads the answer, and keeps only the moves that can be made: the
    /// entry exists, the destination is free, nothing is moved twice.
    static func plan(from answer: JSONValue, for request: TidyRequest) throws -> TidyPlan {
        guard let proposed = answer["moves"]?.array else { throw AssistantError.unreadable("no moves") }
        var taken = Set(request.entries)
        var moved = Set<String>()
        var moves: [Move] = []
        for item in proposed {
            let from = Filer.clean(item["from"]?.string ?? "")
            let to = Filer.clean(item["to"]?.string ?? "")
            let reason = (item["reason"]?.string ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
            // A destination inside an entry's own name ("a/b" when "a" is an entry) cannot be made either.
            let isUnderEntry = to.split(separator: "/").dropLast().indices.contains { index in
                taken.contains(to.split(separator: "/")[...index].joined(separator: "/"))
            }
            guard request.entries.contains(from), !moved.contains(from), !to.isEmpty, from != to,
                !taken.contains(to), !isUnderEntry
            else { continue }
            moves.append(Move(from: from, to: to, reason: reason))
            moved.insert(from)
            taken.insert(to)
            if moves.count == maxMoves { break }
        }
        let summary = (answer["summary"]?.string ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        return TidyPlan(summary: summary, moves: moves)
    }
}
